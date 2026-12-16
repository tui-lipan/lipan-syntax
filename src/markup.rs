use crate::{
    Kind, Language,
    language::{DIFF, MARKDOWN, MARKUP},
    lexer::{Mode, Sink, State, Tag, code},
};

pub(super) fn dispatch(lang: Language, line: &str, state: &mut State, emit: &mut Sink<'_>) {
    let flags = lang.profile().flags;
    if flags & MARKDOWN != 0 {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() <= 3
            && let Some(&v @ (b'`' | b'~')) = trimmed.as_bytes().first()
        {
            let width = trimmed.bytes().take_while(|&x| x == v).count();
            let rest = trimmed[width..].trim();
            let change = match state.fence {
                Some((delimiter, min, _)) => {
                    delimiter == v && width >= min as usize && rest.is_empty()
                }
                None => width >= 3 && (v != b'`' || !rest.contains('`')),
            };
            if change {
                let fence = if state.fence.is_some() {
                    None
                } else {
                    let id = rest
                        .split_ascii_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_matches(['{', '.', '}']);
                    let embedded = Language::from_name(id).unwrap_or_default();
                    Some((v, width as u32, embedded))
                };
                *state = State {
                    fence,
                    ..Default::default()
                };
                emit(Kind::Directive, line.len() - trimmed.len(), line.len());
                return;
            }
        }
        if let Some((_, _, child)) = state.fence {
            if child == Language::Plain || child.profile().flags & MARKDOWN != 0 {
                if !line.is_empty() {
                    emit(Kind::Code, 0, line.len());
                }
            } else {
                embedded(child, line, state, emit);
            }
        } else {
            markdown(line, emit);
        }
    } else {
        embedded(lang, line, state, emit);
    }
}

fn embedded(lang: Language, line: &str, state: &mut State, emit: &mut Sink<'_>) {
    let flags = lang.profile().flags;
    if flags & MARKUP != 0 {
        markup(lang, line, state, emit);
    } else if flags & DIFF != 0 {
        let kind = if ["--- ", "+++ ", "diff ", "index "]
            .iter()
            .any(|x| line.starts_with(x))
        {
            Kind::Directive
        } else if line.starts_with("@@") {
            Kind::Heading
        } else if line.starts_with('+') {
            Kind::Inserted
        } else if line.starts_with('-') {
            Kind::Deleted
        } else {
            return;
        };
        emit(kind, 0, line.len());
    } else {
        code(lang, line, state, emit);
    }
}

fn markdown(line: &str, emit: &mut Sink<'_>) {
    let text = line.trim_start();
    if text.is_empty() {
        return;
    }
    let mut i = line.len() - text.len();
    let b = line.as_bytes();
    if text.starts_with('#') && text.trim_start_matches('#').starts_with(' ') {
        emit(Kind::Heading, i, b.len());
        return;
    }
    if text.starts_with('>') || (text.starts_with(['-', '*', '+']) && b.get(i + 1) == Some(&b' ')) {
        emit(Kind::Punctuation, i, i + 1);
        i += 1;
    }
    // A failed closer search scans the rest of the line. Remember failures
    // per marker and width so malformed input cannot force quadratic work.
    // Very long runs share the last bit for that marker.
    let mut exhausted = [0u64; 4];
    while i < b.len() {
        let marker = b[i];
        let slot = match marker {
            b'\\' => {
                i += 2;
                continue;
            }
            b'[' => {
                if let Some(end) = link_end(b, i + 1) {
                    emit(Kind::Link, i, end);
                    i = end;
                } else {
                    i += 1;
                }
                continue;
            }
            b'`' => 0,
            b'*' => 1,
            b'_' => 2,
            b'~' => 3,
            _ => {
                i += 1;
                continue;
            }
        };
        let start = i;
        while b.get(i) == Some(&marker) {
            i += 1;
        }
        let width = i - start;
        let bit = 1 << (width - 1).min(63);
        if exhausted[slot] & bit != 0
            || (marker != b'`' && b.get(i).is_none_or(u8::is_ascii_whitespace))
            || (marker == b'_' && start > 0 && b[start - 1].is_ascii_alphanumeric())
        {
            continue;
        }
        if let Some(end) = span_end(b, i, marker, width) {
            let kind = if marker == b'`' {
                Kind::Code
            } else {
                Kind::Emphasis
            };
            emit(kind, start, end);
            i = end;
        } else {
            exhausted[slot] |= bit;
        }
    }
}

// Stop at the next unescaped label opener, including in an unfinished
// destination. This bounds lookahead and lets the next link stand alone.
fn link_end(b: &[u8], mut i: usize) -> Option<usize> {
    let mut depth = 0usize;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'[' => return None,
            b']' if depth == 0 => {
                if b.get(i + 1) != Some(&b'(') {
                    return None;
                }
                depth = 1;
                i += 1;
            }
            b'(' if depth != 0 => depth += 1,
            b')' if depth != 0 => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn span_end(b: &[u8], mut i: usize, marker: u8, width: usize) -> Option<usize> {
    while i < b.len() {
        // Backslashes in Markdown code spans are literal.
        if marker != b'`' && b[i] == b'\\' {
            i += 2;
        } else if b[i] == marker {
            let start = i;
            while b.get(i) == Some(&marker) {
                i += 1;
            }
            if i - start == width
                && (marker == b'`' || !b[start - 1].is_ascii_whitespace())
                && !(marker == b'_' && b.get(i).is_some_and(u8::is_ascii_alphanumeric))
            {
                return Some(i);
            }
        } else {
            i += 1;
        }
    }
    None
}

fn closing(line: &str, lang: Language) -> Option<usize> {
    let needle = if matches!(
        lang,
        Language::Css | Language::Scss | Language::Sass | Language::Less
    ) {
        "</style"
    } else {
        "</script"
    };
    line.as_bytes()
        .windows(needle.len())
        .enumerate()
        .find_map(|(i, w)| {
            (w.eq_ignore_ascii_case(needle.as_bytes())
                && line
                    .as_bytes()
                    .get(i + needle.len())
                    .is_none_or(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/')))
            .then_some(i)
        })
}

fn markup(lang: Language, line: &str, state: &mut State, emit: &mut Sink<'_>) {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if matches!(lang, Language::Svelte | Language::Vue)
            && !matches!(state.tag, Tag::Comment | Tag::Embedded(_))
        {
            let vue = lang == Language::Vue;
            if !state.web.active()
                && state.mode == Mode::Normal
                && b[i] == b'{'
                && (!vue || b.get(i + 1) == Some(&b'{'))
            {
                state.web.push(if vue {
                    crate::web::Region::Vue
                } else {
                    crate::web::Region::Svelte
                });
                let end = i + 1 + usize::from(vue);
                emit(Kind::Punctuation, i, end);
                i = end;
            }
            if state.web.active() {
                let script = if vue {
                    Language::TypeScript
                } else {
                    Language::JavaScript
                };
                i += code(script, &line[i..], state, &mut |k, s, e| {
                    emit(k, i + s, i + e)
                });
                continue;
            }
        }
        match state.tag {
            Tag::Embedded(child) => {
                let end = closing(&line[i..], child).map_or(b.len(), |x| x + i);
                code(child, &line[i..end], state, &mut |k, s, e| {
                    emit(k, i + s, i + e)
                });
                if end == b.len() {
                    return;
                }
                i = end;
                state.tag = Tag::Outside;
                state.mode = Mode::Normal;
                state.web = Default::default();
                state.signature = Default::default();
            }
            Tag::Outside if !b[i..].starts_with(b"<!--") => {
                if b[i] != b'<' {
                    i += 1;
                    continue;
                }
                let close = b.get(i + 1) == Some(&b'/');
                let start = i;
                i += 1 + usize::from(close);
                let name = i;
                // A comparison or a lone '<' at end of line is text.
                if !b.get(i).is_some_and(|c| {
                    c.is_ascii_alphabetic() || matches!(c, b':' | b'!' | b'?' | b'_') || *c >= 128
                }) {
                    continue;
                }
                while b.get(i).is_some_and(|c| {
                    c.is_ascii_alphanumeric()
                        || matches!(c, b':' | b'-' | b'!' | b'?' | b'_' | b'.')
                        || *c >= 128
                }) {
                    i += 1
                }
                let tag = &line[name..i];
                let child = if !close && tag.eq_ignore_ascii_case("script") {
                    Language::JavaScript
                } else if !close && tag.eq_ignore_ascii_case("style") {
                    Language::Css
                } else {
                    Language::Plain
                };
                emit(Kind::Tag, start, i);
                state.tag = Tag::Inside(child);
            }
            Tag::Outside | Tag::Comment => {
                let start = i;
                if state.tag == Tag::Outside {
                    i += 4;
                }
                if let Some(end) = line[i..].find("-->") {
                    i += end + 3;
                    state.tag = Tag::Outside;
                } else {
                    i = b.len();
                    state.tag = Tag::Comment
                }
                emit(Kind::Comment, start, i);
            }
            Tag::Inside(child) => {
                let start = i;
                if !matches!(state.mode, Mode::Normal) || matches!(b[i], b'\'' | b'"') {
                    let quote = if let Mode::Quote { byte, .. } = state.mode {
                        byte
                    } else {
                        i += 1;
                        b[start]
                    };
                    while i < b.len() && b[i] != quote {
                        i += 1;
                    }
                    if i < b.len() {
                        i += 1;
                        state.mode = Mode::Normal
                    } else {
                        state.mode = Mode::Quote {
                            byte: quote,
                            width: 1,
                            verbatim: false,
                        };
                    }
                    emit(Kind::String, start, i);
                } else if b[i] == b'<' {
                    // Recover from a partial tag as the next one is typed.
                    state.tag = Tag::Outside;
                } else if b[i] == b'>' || b[i..].starts_with(b"/>") {
                    let empty = b[i] == b'/';
                    i += 1 + usize::from(empty);
                    emit(Kind::Tag, start, i);
                    state.tag = if empty || child == Language::Plain {
                        Tag::Outside
                    } else {
                        Tag::Embedded(child)
                    };
                } else if b[i] == b'=' {
                    i += 1;
                    emit(Kind::Operator, start, i);
                } else if b[i].is_ascii_whitespace() {
                    i += 1;
                } else {
                    i += 1;
                    while i < b.len()
                        && !b[i].is_ascii_whitespace()
                        && !matches!(b[i], b'{' | b'=' | b'<' | b'>' | b'"' | b'\'' | b'/')
                    {
                        i += 1;
                    }
                    if child != Language::Plain && matches!(&line[start..i], "lang" | "type") {
                        let after = line[i..].trim_start();
                        if let Some(value) = after.strip_prefix('=') {
                            let name = value
                                .trim_start()
                                .trim_start_matches(['\'', '"'])
                                .split(['\'', '"', ' ', '>'])
                                .next()
                                .unwrap_or("");
                            let profile = match (child, name) {
                                (Language::JavaScript, "ts" | "text/typescript") => {
                                    Language::TypeScript
                                }
                                (Language::JavaScript, "tsx") => Language::Tsx,
                                (Language::JavaScript, "jsx") => Language::Jsx,
                                (
                                    Language::JavaScript,
                                    "application/json" | "application/ld+json",
                                ) => Language::Json,
                                (Language::Css, "scss") => Language::Scss,
                                (Language::Css, "sass") => Language::Sass,
                                (Language::Css, "less") => Language::Less,
                                _ => child,
                            };
                            state.tag = Tag::Inside(profile);
                        }
                    }
                    emit(Kind::Attribute, start, i);
                }
            }
        }
    }
}
