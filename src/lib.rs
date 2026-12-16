#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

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
mod editor;
pub use editor::{BracketPair, Fold, InvalidToken, LineIndex, highlight_with_semantics, structure};
mod dialect;
mod web;
pub use dialect::Dialect;
mod signature;
