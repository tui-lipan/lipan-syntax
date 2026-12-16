//! A resumable lexer. Only the state at a line boundary must survive an edit.
use crate::{
    Kind, Language, Token,
    language::*,
    web::{self, Action, Region},
};

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub(super) enum Mode {
    #[default]
    Normal,
    Block(u32),
    Quote {
        byte: u8,
        width: u8,
        verbatim: bool,
    },
    Raw(u16),
    Lua {
        equals: u16,
        comment: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Tag {
    #[default]
    Outside,
    Inside(Language),
    Embedded(Language),
    Comment,
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub(super) struct State {
    pub mode: Mode,
    pub tag: Tag,
    pub fence: Option<(u8, u32, Language)>,
    pub web: web::Stack,
    pub signature: crate::signature::Signature,
}

/// A reusable cursor for streaming code, one logical line at a time.
/// Cloning a cursor saves a checkpoint, including any open string or code fence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Highlighter {
    language: Language,
    pub(super) state: State,
    pub(super) dialect: Option<&'static crate::Dialect>,
}

impl Highlighter {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            state: State::default(),
            dialect: None,
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// Emit line-relative byte ranges. Pass a complete line without its newline.
    pub fn line(&mut self, line: &str, mut emit: impl FnMut(Token)) {
        self.feed(line, |kind, start, end| {
            emit(Token {
                kind,
                range: start..end,
            })
        });
    }

    pub(super) fn feed(&mut self, line: &str, mut emit: impl FnMut(Kind, usize, usize)) {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(definition) = self.dialect {
            scan::<false>(
                self.language,
                line,
                &mut self.state,
                &mut emit,
                Some(definition),
            );
        } else {
            crate::markup::dispatch(self.language, line, &mut self.state, &mut emit);
        }
    }
}

/// Highlight a whole UTF-8 buffer without allocating token storage. Ranges are
/// document-relative, non-overlapping and ordered. Newlines remain unstyled.
pub fn highlight(language: Language, source: &str, mut emit: impl FnMut(Token)) {
    let mut cursor = Highlighter::new(language);
    let mut base = 0;
    for line in source.split('\n') {
        cursor.feed(line, |kind, start, end| {
            emit(Token {
                kind,
                range: base + start..base + end,
            })
        });
        base += line.len() + 1;
    }
}

pub(super) type Sink<'a> = dyn FnMut(Kind, usize, usize) + 'a;

fn word_end(line: &str, mut i: usize, dash: bool) -> usize {
    let b = line.as_bytes();
    while let Some(&v) = b.get(i) {
        if v.is_ascii_alphanumeric() || v == b'_' || (dash && v == b'-') {
            i += 1;
        } else if v >= 128 {
            let ch = line[i..].chars().next().unwrap();
            if ch.is_whitespace() {
                break;
            }
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    i
}

fn escape_end(line: &str, slash: usize) -> usize {
    let b = line.as_bytes();
    let Some(c) = line[slash + 1..].chars().next() else {
        return slash + 1;
    };
    let end = slash + 1 + c.len_utf8();
    let digits = match c {
        'x' => 2,
        'u' if b.get(end) == Some(&b'{') => {
            let mut j = end + 1;
            while b
                .get(j)
                .is_some_and(|x| x.is_ascii_hexdigit() || *x == b'_')
            {
                j += 1;
            }
            return if j > end + 1 && b.get(j) == Some(&b'}') {
                j + 1
            } else {
                end
            };
        }
        'u' => 4,
        'U' => 8,
        _ => return end,
    };
    if b.get(end..end + digits)
        .is_some_and(|s| s.iter().all(u8::is_ascii_hexdigit))
    {
        end + digits
    } else {
        end
    }
}

fn number_end(b: &[u8], start: usize) -> usize {
    let mut i = start;
    let radix = if b[start] == b'0' {
        match b.get(start + 1) {
            Some(b'x' | b'X') => 16,
            Some(b'b' | b'B') => 2,
            Some(b'o' | b'O') => 8,
            _ => 10,
        }
    } else {
        10
    };
    if radix != 10 {
        i += 2;
    }
    let mut point = false;
    while let Some(&v) = b.get(i) {
        if v == b'_' || v.is_ascii_digit() || (radix == 16 && v.is_ascii_hexdigit()) {
            i += 1;
        } else if v == b'.' && !point && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
            point = true;
            i += 1;
        } else {
            break;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E' | b'p' | b'P')) {
        let j = i + 1 + usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
        if b.get(j).is_some_and(u8::is_ascii_digit) {
            i = j + 1;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
        }
    }
    i
}

fn regex_end(b: &[u8], start: usize) -> Option<usize> {
    let mut class = false;
    let mut i = start + 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'[' => class = true,
            b']' => class = false,
            b'/' if !class => {
                i += 1;
                while b.get(i).is_some_and(u8::is_ascii_alphabetic) {
                    i += 1;
                }
                return Some(i);
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn scan_mode(
    line: &str,
    mut i: usize,
    state: &mut State,
    profile: &Profile,
    emit: &mut Sink<'_>,
    mut start: usize,
) -> usize {
    let b = line.as_bytes();
    let mut kind = Kind::String;
    match state.mode {
        Mode::Normal => return i,
        Mode::Block(mut depth) => {
            kind = Kind::Comment;
            let (open, close) = profile.block.expect("block state has a delimiter");
            let nested = profile.flags & NESTED != 0;
            if !nested {
                if let Some(at) = line[i..].find(close) {
                    i += at + close.len();
                    depth = 0;
                } else {
                    i = b.len();
                }
            }
            while depth != 0 && i < b.len() {
                if b[i..].starts_with(close.as_bytes()) {
                    i += close.len();
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                } else if b[i..].starts_with(open.as_bytes()) {
                    depth = depth.saturating_add(1);
                    i += open.len();
                } else {
                    i += 1
                }
            }
            state.mode = if depth == 0 {
                Mode::Normal
            } else {
                Mode::Block(depth)
            };
        }
        Mode::Lua { equals, comment } => {
            if comment {
                kind = Kind::Comment;
            }
            while i < b.len() {
                let v = b[i];
                i += 1;
                if v == b']' {
                    let end = i + equals as usize;
                    if b.get(end) == Some(&b']') && b[i..end].iter().all(|&x| x == b'=') {
                        i = end + 1;
                        state.mode = Mode::Normal;
                        break;
                    }
                }
            }
        }
        Mode::Raw(hashes) => {
            // The standard library can use a vectorized single-byte search
            // for large raw literals. Only candidate quotes need inspection.
            while let Some(next) = line[i..].find('"') {
                i += next + 1;
                let end = i + hashes as usize;
                if end <= b.len() && b[i..end].iter().all(|&x| x == b'#') {
                    i = end;
                    state.mode = Mode::Normal;
                    break;
                }
            }
            if state.mode != Mode::Normal {
                i = b.len();
            }
        }
        Mode::Quote {
            byte,
            width,
            verbatim,
        } => {
            let mut continued = false;
            while i < b.len() {
                if b[i] == byte {
                    if verbatim && profile.flags & PYTHON == 0 && b.get(i + 1) == Some(&byte) {
                        i += 2;
                        continue;
                    }
                    if width == 1 || b[i..].starts_with(&[byte; 3]) {
                        state.mode = Mode::Normal;
                        i += width as usize;
                        break;
                    }
                }
                if verbatim && profile.flags & PYTHON != 0 && b[i] == b'\\' {
                    i += 1;
                    if let Some(ch) = line[i..].chars().next() {
                        i += ch.len_utf8();
                    } else {
                        continued = true;
                    }
                    continue;
                }
                if !verbatim && b[i] == b'\\' {
                    if i > start {
                        emit(Kind::String, start, i);
                    }
                    let end = escape_end(line, i);
                    continued = i + 1 == b.len();
                    emit(Kind::Escape, i, end);
                    i = end;
                    start = i;
                    continue;
                }
                if byte == b'`'
                    && profile.flags & REGEX != 0
                    && b[i..].starts_with(b"${")
                    && state.web.push(Region::Template)
                {
                    if i > start {
                        emit(Kind::String, start, i);
                    }
                    emit(Kind::Punctuation, i, i + 2);
                    state.mode = Mode::Normal;
                    return i + 2;
                }
                i += 1;
            }
            if width == 1
                && byte != b'`'
                && (!verbatim || profile.flags & PYTHON != 0)
                && profile.flags & MULTILINE == 0
                && !continued
            {
                state.mode = Mode::Normal;
            }
        }
    }
    if i > start {
        emit(kind, start, i);
    }
    i
}

#[inline(always)]
fn opening(line: &str, i: usize, p: &Profile) -> Option<(Mode, usize)> {
    let b = line.as_bytes();
    let v = b[i];
    let flags = p.flags;
    if flags & LUA != 0 && (v == b'[' || v == b'-') {
        let comment = b[i..].starts_with(b"--");
        let j = i + 2 * usize::from(comment);
        if b.get(j) == Some(&b'[') {
            let mut k = j + 1;
            while b.get(k) == Some(&b'=') {
                k += 1
            }
            if b.get(k) == Some(&b'[')
                && let Ok(equals) = u16::try_from(k - j - 1)
            {
                return Some((Mode::Lua { equals, comment }, k + 1));
            }
        }
    }
    if let Some((a, _)) = p.block
        && b[i..].starts_with(a.as_bytes())
    {
        return Some((Mode::Block(1), i + a.len()));
    }
    if flags & RUST != 0 && matches!(v, b'r' | b'b' | b'c') {
        let j = i + usize::from(v != b'r');
        if b.get(j) == Some(&b'r') {
            let mut k = j + 1;
            while b.get(k) == Some(&b'#') {
                k += 1;
            }
            if b.get(k) == Some(&b'"')
                && let Ok(n) = u16::try_from(k - j - 1)
            {
                return Some((Mode::Raw(n), k + 1));
            }
        }
    }
    if flags & PYTHON != 0 && matches!(v, b'r' | b'R' | b'b' | b'B' | b'f' | b'F' | b'u' | b'U') {
        let mut j = i + 1;
        let mut raw = v.eq_ignore_ascii_case(&b'r');
        if (raw && matches!(b.get(j), Some(b'b' | b'B' | b'f' | b'F')))
            || (!raw && matches!(b.get(j), Some(b'r' | b'R')))
        {
            raw = true;
            j += 1;
        }
        if let Some(&byte @ (b'"' | b'\'')) = b.get(j) {
            let width = if b[j..].starts_with(&[byte; 3]) { 3 } else { 1 };
            return Some((
                Mode::Quote {
                    byte,
                    width,
                    verbatim: raw,
                },
                j + width as usize,
            ));
        }
    }
    if flags & CSHARP != 0 && b[i..].starts_with(b"@\"") {
        return Some((
            Mode::Quote {
                byte: b'"',
                width: 1,
                verbatim: true,
            },
            i + 2,
        ));
    }
    if v == b'"' || (v == b'\'' && flags & SINGLE != 0) || (v == b'`' && flags & BACKTICK != 0) {
        if flags & RUST != 0
            && v == b'\''
            && let Some(ch) = line[i + 1..].chars().next()
            && (ch == '_' || ch.is_alphabetic())
            && b.get(i + 1 + ch.len_utf8()) != Some(&b'\'')
        {
            return None;
        }
        let width = if flags & TRIPLE != 0 && b[i..].starts_with(&[v; 3]) {
            3
        } else {
            1
        };
        let verbatim = flags & SQL != 0
            || (v == b'`' && flags & GO != 0)
            || (v == b'\'' && flags & SHELL != 0);
        return Some((
            Mode::Quote {
                byte: v,
                width,
                verbatim,
            },
            i + width as usize,
        ));
    }
    None
}

pub(super) fn code(lang: Language, line: &str, state: &mut State, emit: &mut Sink<'_>) -> usize {
    if lang == Language::Plain {
        return line.len();
    }
    // Give the compiler a constant profile for Rust (raw and byte strings,
    // lifetime syntax and nested comments) without duplicating lexer logic.
    if lang == Language::Rust {
        scan::<true>(lang, line, state, emit, None)
    } else {
        scan::<false>(lang, line, state, emit, None)
    }
}

fn scan<const RUST_PROFILE: bool>(
    lang: Language,
    line: &str,
    state: &mut State,
    emit: &mut Sink<'_>,
    dialect: Option<&crate::Dialect>,
) -> usize {
    let (lang, dialect) = if RUST_PROFILE {
        (Language::Rust, None)
    } else {
        (lang, dialect)
    };
    let p = dialect.map_or_else(|| lang.profile(), |d| d.profile);
    let f = p.flags;
    let typed = matches!(
        lang,
        Language::Rust | Language::TypeScript | Language::Tsx | Language::Kotlin | Language::Swift
    );
    let b = line.as_bytes();
    let mut i = 0;
    let mut expect = None;
    let mut expression = true;
    let mut member = false;
    let mut regex_possible = true;
    let directive_at = if f & HASH_DIRECTIVE != 0 {
        line.len() - line.trim_start().len()
    } else {
        usize::MAX
    };
    let mut sql_tag = false;
    while i < b.len() {
        if state.mode != Mode::Normal && (f & REGEX == 0 || state.web.top() != Region::Sql) {
            i = scan_mode(line, i, state, &p, emit, i);
            expression =
                f & REGEX != 0 && state.web.top() == Region::Template && line[..i].ends_with("${");
            continue;
        }
        let c = b[i];
        if c.is_ascii_whitespace() && state.mode == Mode::Normal {
            i += 1;
            continue;
        }
        let start = i;
        if f & REGEX != 0 {
            if sql_tag && c == b'`' && state.web.push(Region::Sql) {
                emit(Kind::String, i, i + 1);
                i += 1;
                sql_tag = false;
                continue;
            }
            sql_tag = false;
            match web::step(lang, line, i, state, expression, emit) {
                Action::Code => {}
                Action::Continue(end) => {
                    expression = matches!(b[end - 1], b'{');
                    member = false;
                    i = end;
                    continue;
                }
                Action::Leave(end) => return end,
            }
        }
        if let Some((mode, j)) = opening(line, i, &p) {
            state.mode = mode;
            if f & DATA != 0
                && let Mode::Quote { byte, width: 1, .. } = mode
                && let Some(n) = b[j..].iter().position(|&x| x == byte || x == b'\\')
                && b[j + n] == byte
                && line[j + n + 1..].trim_start().starts_with([':', '='])
            {
                i = j + n + 1;
                emit(Kind::Property, start, i);
                state.mode = Mode::Normal;
            } else {
                i = scan_mode(line, j, state, &p, emit, i);
            }
            expression =
                f & REGEX != 0 && state.web.top() == Region::Template && line[..i].ends_with("${");
            member = false;
            continue;
        }
        if p.line.iter().any(|d| b[i..].starts_with(d.as_bytes()))
            && !(c == b'#'
                && f & (SHELL | YAML) != 0
                && i != 0
                && !b[i - 1].is_ascii_whitespace()
                && !matches!(b[i - 1], b';' | b'('))
        {
            emit(Kind::Comment, i, b.len());
            break;
        }
        if c == b'#' && i == directive_at {
            i = word_end(line, i + 1, false);
            emit(Kind::Directive, start, i);
            continue;
        }
        if c == b'/' && expression && f & REGEX != 0 && regex_possible {
            if let Some(end) = regex_end(b, i) {
                emit(Kind::Regex, i, end);
                i = end;
                expression = false;
                continue;
            }
            // An unterminated character class may contain arbitrarily many
            // slashes. Recover at the next line instead of rescanning the tail.
            regex_possible = false;
        }
        if c == b'$' && f & DOLLAR != 0 {
            i = word_end(line, i + 1, false);
            if b.get(i) == Some(&b'{') {
                i = word_end(line, i + 1, false);
                if b.get(i) == Some(&b'}') {
                    i += 1
                }
            }
            emit(Kind::Variable, start, i);
            continue;
        }
        if c == b'@' && f & (PYTHON | CSHARP | REGEX) != 0 {
            i = word_end(line, i + 1, false);
            emit(Kind::Attribute, start, i);
            continue;
        }
        if c == b'\'' && f & RUST != 0 {
            i = word_end(line, i + 1, false);
            emit(Kind::Type, start, i);
            continue;
        }
        if c == b'#' && f & CSS != 0 {
            i = word_end(line, i + 1, true);
            emit(Kind::Constant, start, i);
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            i = number_end(b, i);
            emit(Kind::Number, start, i);
            expression = false;
            member = false;
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' || c >= 128 || (c == b'-' && f & CSS != 0) {
            i = word_end(line, i, f & (DATA | CSS | SHELL) != 0);
            if i == start {
                // word_end stopped at a non-ASCII space.
                i += line[i..].chars().next().unwrap().len_utf8();
                continue;
            }
            let word = &line[start..i];
            sql_tag = f & REGEX != 0 && word.eq_ignore_ascii_case("sql");
            let mut j = i;
            while b.get(j).is_some_and(u8::is_ascii_whitespace) {
                j += 1
            }
            let next = b.get(j).copied();
            let kind = state.signature.identifier(word, next, || {
                if f & (DATA | CSS) != 0 && matches!(next, Some(b':' | b'=')) {
                    Kind::Property
                } else if f & RUST != 0 && next == Some(b'!') && b.get(j + 1) != Some(&b'=') {
                    Kind::Macro
                } else if let Some(k) = expect.take() {
                    k
                } else if member {
                    if next == Some(b'(') {
                        Kind::Function
                    } else {
                        Kind::Property
                    }
                } else if let Some(k) = dialect
                    .and_then(|d| d.classify(word))
                    .or_else(|| lang.classify(word))
                {
                    k
                } else if next == Some(b'(') {
                    Kind::Function
                } else if next == Some(b':') && b.get(j + 1) == Some(&b':') {
                    Kind::Namespace
                } else if c.is_ascii_uppercase() {
                    if word.len() > 1 && word.bytes().all(|x| !x.is_ascii_lowercase()) {
                        Kind::Constant
                    } else {
                        Kind::Type
                    }
                } else {
                    Kind::Variable
                }
            });
            if kind == Kind::Keyword {
                expect = match word {
                    "class" | "struct" | "enum" | "interface" | "trait" | "type" | "record" => {
                        Some(Kind::Type)
                    }
                    "mod" | "namespace" | "package" => Some(Kind::Namespace),
                    _ => None,
                }
            }
            expression = kind == Kind::Keyword
                && matches!(
                    word,
                    "return" | "yield" | "throw" | "case" | "typeof" | "await"
                );
            member = false;
            emit(kind, start, i);
            continue;
        }
        state.signature.delimiter(c, typed);
        expect = None;
        member = c == b'.';
        expression = !matches!(c, b')' | b']' | b'}' | b'.');
        let punctuation = matches!(
            c,
            b'(' | b')' | b'{' | b'}' | b'[' | b']' | b',' | b';' | b'.' | b':'
        );
        i += 1;
        if !punctuation {
            while i < b.len()
                && !(typed
                    && state.signature != crate::signature::Signature::Idle
                    && matches!(b[i], b'<' | b'>'))
                && !(f & REGEX != 0 && b[i] == b'<')
                && matches!(b[i], b'=' | b'>' | b'<' | b'&' | b'|' | b'+' | b'-')
                && !p.line.iter().any(|d| b[i..].starts_with(d.as_bytes()))
            {
                i += 1
            }
        }
        emit(
            if punctuation {
                Kind::Punctuation
            } else {
                Kind::Operator
            },
            start,
            i,
        );
    }
    line.len()
}
