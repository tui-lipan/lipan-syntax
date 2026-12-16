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
        markup(line, state, emit);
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
    // Consume each delimiter run once. Unclosed delimiters stay plain.
    while i < b.len() {
        let c = b[i];
        if c == b'\\' {
            i += 2;
            continue;
        }
        if c == b'[' {
            if let Some(close) = line[i + 1..].find("](") {
                let j = i + 1 + close + 2;
                if let Some(end) = line[j..].find(')') {
                    emit(Kind::Link, i, j + end + 1);
                    i = j + end + 1;
                    continue;
                }
            }
            break;
        }
        if matches!(c, b'`' | b'*' | b'_' | b'~') {
            let start = i;
            while b.get(i) == Some(&c) {
                i += 1
            }
            if c == b'_' && start > 0 && b[start - 1].is_ascii_alphanumeric() {
                continue;
            }
            let marker = &line[start..i];
            if let Some(end) = line[i..].find(marker) {
                i += end + marker.len();
                emit(
                    if c == b'`' {
                        Kind::Code
                    } else {
                        Kind::Emphasis
                    },
                    start,
                    i,
                );
            } else {
                break;
            }
        } else {
            i += 1;
        }
    }
}

fn closing(line: &str, lang: Language) -> Option<usize> {
    let needle = if lang == Language::Css {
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
                    .is_none_or(|b| b.is_ascii_whitespace() || *b == b'>'))
            .then_some(i)
        })
}

fn markup(line: &str, state: &mut State, emit: &mut Sink<'_>) {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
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
                state.interpolation = 0;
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
                while b.get(i).is_some_and(|c| {
                    c.is_ascii_alphanumeric()
                        || matches!(c, b':' | b'-' | b'!' | b'?' | b'_')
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
                        && !matches!(b[i], b'=' | b'>' | b'"' | b'\'' | b'/')
                    {
                        i += 1;
                    }
                    emit(Kind::Attribute, start, i);
                }
            }
        }
    }
}
