//! Bounded, resumable language transitions. Every transition either consumes
//! input or falls through to the ordinary lexer. No recursive markup parsing.
use crate::{
    Kind, Language,
    lexer::{Mode, Sink, State, code},
};

#[repr(u8)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Region {
    #[default]
    Root,
    Template,
    Sql,
    SqlValue,
    SqlSingleValue,
    SqlDoubleValue,
    SqlCommentValue,
    JsxOpen,
    JsxClose,
    JsxText,
    JsxValue,
    Svelte,
    Vue,
    Brace,
}

/// Four bits per context keep sixteen levels inline in each checkpoint.
/// Root is zero. At saturation the additional construct falls back to code.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stack(u64);

impl Stack {
    pub fn top(&self) -> Region {
        use Region::*;
        const VALUES: &[Region] = &[
            Root,
            Template,
            Sql,
            SqlValue,
            SqlSingleValue,
            SqlDoubleValue,
            SqlCommentValue,
            JsxOpen,
            JsxClose,
            JsxText,
            JsxValue,
            Svelte,
            Vue,
            Brace,
        ];
        const _: () = {
            let mut i = 0;
            while i < VALUES.len() {
                assert!(VALUES[i] as usize == i && i < 16);
                i += 1;
            }
        };
        VALUES[(self.0 & 15) as usize]
    }
    pub fn active(&self) -> bool {
        self.0 != 0
    }
    pub fn push(&mut self, region: Region) -> bool {
        if self.0 >> 60 != 0 {
            return false;
        }
        self.0 = (self.0 << 4) | region as u64;
        true
    }
    fn replace(&mut self, region: Region) {
        self.0 = (self.0 & !15) | region as u64;
    }
    fn pop(&mut self) {
        self.0 >>= 4;
    }
}

pub(super) enum Action {
    Code,
    Continue(usize),
    Leave(usize),
}

pub(super) fn step(
    lang: Language,
    line: &str,
    start: usize,
    state: &mut State,
    expression: bool,
    emit: &mut Sink<'_>,
) -> Action {
    use Action::*;
    use Region::*;
    let b = line.as_bytes();
    let c = b[start];
    let region = state.web.top();
    let mut i = start + 1;
    match region {
        Sql => {
            // The outer template owns its delimiters, including when a
            // SQL literal contains a JavaScript interpolation.
            if c == b'`' {
                emit(Kind::String, start, i);
                state.mode = Mode::Normal;
                state.web.pop();
                return Continue(i);
            }
            if b[start..].starts_with(b"${") {
                let resume = match state.mode {
                    Mode::Quote { byte: b'\'', .. } => SqlSingleValue,
                    Mode::Quote { byte: b'"', .. } => SqlDoubleValue,
                    Mode::Block(_) => SqlCommentValue,
                    _ => SqlValue,
                };
                if state.web.push(resume) {
                    state.mode = Mode::Normal;
                    emit(Kind::Punctuation, start, i + 1);
                    return Continue(i + 1);
                }
            }
            i = start;
            while i < b.len() {
                if b[i] == b'\\' && i + 1 < b.len() {
                    i += 2;
                    continue;
                }
                if i > start && (b[i] == b'`' || b[i..].starts_with(b"${")) {
                    break;
                }
                i += 1;
            }
            let mut sql = State {
                mode: state.mode,
                ..State::default()
            };
            code(Language::Sql, &line[start..i], &mut sql, &mut |k, s, e| {
                emit(k, start + s, start + e)
            });
            state.mode = sql.mode;
            return Continue(i);
        }
        JsxOpen | JsxClose => {
            if matches!(c, b'\'' | b'"') {
                return Code;
            }
            if c == b'>' || b[start..].starts_with(b"/>") {
                if c == b'/' {
                    i += 1;
                }
                if c == b'/' || region == JsxClose {
                    state.web.pop();
                } else {
                    state.web.replace(JsxText);
                }
                emit(Kind::Tag, start, i);
            } else if c == b'{' && state.web.push(JsxValue) {
                emit(Kind::Punctuation, start, i);
            } else if c == b'=' {
                emit(Kind::Operator, start, i);
            } else {
                while i < b.len()
                    && !b[i].is_ascii_whitespace()
                    && !matches!(b[i], b'>' | b'/' | b'=' | b'"' | b'\'' | b'{')
                {
                    i += 1;
                }
                emit(Kind::Attribute, start, i);
            }
            return Continue(i);
        }
        JsxText if c == b'{' && state.web.push(JsxValue) => {
            emit(Kind::Punctuation, start, i);
            return Continue(i);
        }
        JsxText if c != b'<' => {
            while i < b.len() && !matches!(b[i], b'<' | b'{') {
                i += 1;
            }
            return Continue(i);
        }
        _ => {}
    }
    if c == b'<'
        && matches!(lang, Language::Jsx | Language::Tsx)
        && (expression || region == JsxText)
    {
        let closing = b.get(i) == Some(&b'/') && region == JsxText;
        i += usize::from(closing);
        let name = i;
        while b.get(i).is_some_and(|&v| {
            v.is_ascii_alphanumeric() || v >= 128 || matches!(v, b'_' | b'.' | b':' | b'$' | b'-')
        }) {
            i += 1;
        }
        if (i == name && b.get(i) != Some(&b'>')) || b.get(i) == Some(&b',') {
            return Code;
        }
        if closing {
            state.web.replace(JsxClose);
        } else if !state.web.push(JsxOpen) {
            return Code;
        }
        emit(Kind::Tag, start, i);
        return Continue(i);
    }
    if c == b'{' && state.web.active() {
        state.web.push(Brace);
    }
    if c == b'}' && state.web.active() {
        if region == Vue {
            if b.get(i) != Some(&b'}') {
                return Code;
            }
            i += 1;
        }
        state.web.pop();
        emit(Kind::Punctuation, start, i);
        match region {
            Template => {
                state.mode = Mode::Quote {
                    byte: b'`',
                    width: 1,
                    verbatim: false,
                }
            }
            SqlCommentValue => state.mode = Mode::Block(1),
            SqlSingleValue | SqlDoubleValue => {
                state.mode = Mode::Quote {
                    byte: if region == SqlSingleValue {
                        b'\''
                    } else {
                        b'"'
                    },
                    width: 1,
                    verbatim: true,
                }
            }
            Svelte | Vue => return Leave(i),
            _ => {}
        }
        return Continue(i);
    }
    Code
}
