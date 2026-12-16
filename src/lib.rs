#![forbid(unsafe_code)]
//! Fast lexical highlighting. Byte ranges always refer to the unmodified UTF-8 input.
//! Unstyled text, including line endings, is represented by gaps between tokens.

mod language;
pub use language::Language;

/// Theme-independent roles. New roles may be added in minor releases.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Kind {
    Keyword,
    Type,
    Builtin,
    Constant,
    Boolean,
    Function,
    Namespace,
    Operator,
    Number,
    String,
    Escape,
    Regex,
    Comment,
    Variable,
    Parameter,
    Property,
    Punctuation,
    Tag,
    Attribute,
    Macro,
    Directive,
    Heading,
    Link,
    Emphasis,
    Code,
    Inserted,
    Deleted,
}

/// A nonempty span. Offsets count bytes, with an exclusive end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub range: std::ops::Range<usize>,
}

mod lexer;
mod markup;
pub use lexer::{Highlighter, highlight};
mod document;
pub use document::{Change, Document};
mod stream;
pub use stream::Stream;
