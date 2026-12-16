//! A small declaration grammar for named functions, generic type parameters,
//! and nested argument lists. Track only what is needed to classify names.
use crate::Kind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Signature {
    #[default]
    Idle,
    Name,
    Arguments,
    Generic(u8),
    Params {
        depth: u8,
        name: bool,
    },
}

impl Signature {
    #[inline]
    pub fn identifier(
        &mut self,
        word: &str,
        next: Option<u8>,
        fallback: impl FnOnce() -> Kind,
    ) -> Kind {
        let mut kind = fallback();
        match self {
            Self::Name => {
                *self = Self::Arguments;
                return Kind::Function;
            }
            Self::Params { depth: 1, name } if *name => {
                if kind == Kind::Keyword
                    && matches!(
                        word,
                        "mut" | "ref" | "public" | "readonly" | "private" | "protected"
                    )
                {
                    return kind;
                }
                if matches!(
                    kind,
                    Kind::Variable | Kind::Function | Kind::Type | Kind::Constant | Kind::Builtin
                ) {
                    kind = Kind::Parameter;
                }
                *name = false;
            }
            Self::Arguments => *self = Self::Idle,
            _ => {}
        }
        if *self == Self::Idle
            && kind == Kind::Keyword
            && matches!(word, "fn" | "def" | "function" | "func" | "fun" | "sub")
        {
            *self = if next == Some(b'(') {
                Self::Arguments
            } else {
                Self::Name
            };
        }
        kind
    }
    #[inline]
    pub fn delimiter(&mut self, c: u8, typed: bool) {
        match self {
            Self::Idle => {}
            Self::Name | Self::Arguments if c == b'(' => {
                *self = Self::Params {
                    depth: 1,
                    name: true,
                }
            }
            Self::Arguments if typed && c == b'<' => *self = Self::Generic(1),
            Self::Name if c == b'*' => {}
            Self::Arguments | Self::Name => *self = Self::Idle,
            Self::Generic(depth) => match c {
                b'<' => *depth = depth.saturating_add(1),
                b'>' if *depth == 1 => *self = Self::Arguments,
                b'>' => *depth -= 1,
                b';' | b'{' => *self = Self::Idle,
                _ => {}
            },
            Self::Params { depth, name } => match c {
                b'(' | b'[' | b'{' => *depth = depth.saturating_add(1),
                b'<' if typed => *depth = depth.saturating_add(1),
                b'>' if typed && *depth > 1 => *depth -= 1,
                b')' | b']' | b'}' if *depth == 1 => *self = Self::Idle,
                b')' | b']' | b'}' => *depth -= 1,
                b',' if *depth == 1 => *name = true,
                b';' if *depth == 1 => *self = Self::Idle,
                _ => {}
            },
        }
    }
}
