//! Dialect definitions are immutable and can be shared across editor views.
use crate::{
    Highlighter, Kind, Language,
    language::{DIFF, MARKDOWN, MARKUP, NESTED, Profile},
};

/// Extend a code language with a small local vocabulary and comment rules.
///
/// Definitions live in static storage, keeping lexer checkpoints copyable.
/// Markup, Markdown and diff profiles have separate parsers and cannot be
/// bases. Use `Language::Plain` for a neutral scanner with double quotes,
/// decimal and radix numbers, identifiers, punctuation and operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dialect {
    base: Language,
    pub(crate) profile: Profile,
    words: &'static [(&'static str, Kind)],
}

impl Dialect {
    /// Start with the lexing rules and word lists of `base`.
    pub const fn new(base: Language) -> Self {
        Self {
            base,
            profile: base.profile(),
            words: &[],
        }
    }
    /// Override exact identifier roles before looking up built-in keywords.
    /// Checked in order, first match wins. Keep this table small.
    pub const fn words(mut self, words: &'static [(&'static str, Kind)]) -> Self {
        self.words = words;
        self
    }
    /// Replace the line comment markers. An empty slice disables them.
    pub const fn line_comments(mut self, markers: &'static [&'static str]) -> Self {
        self.profile.line = markers;
        self
    }
    /// Replace the block comment delimiters, or disable them with `None`.
    pub const fn block_comment(
        mut self,
        pair: Option<(&'static str, &'static str)>,
        nested: bool,
    ) -> Self {
        self.profile.block = pair;
        if nested {
            self.profile.flags |= NESTED;
        } else {
            self.profile.flags &= !NESTED;
        }
        self
    }
    /// Create a resumable cursor. Returns None for unsupported bases or
    /// empty or multiline delimiters, which could prevent forward progress.
    pub fn highlighter(&'static self) -> Option<Highlighter> {
        let invalid = |s: &str| s.is_empty() || s.contains(['\n', '\r']);
        if self.profile.flags & (DIFF | MARKUP | MARKDOWN) != 0
            || self.profile.line.iter().any(|s| invalid(s))
            || self
                .profile
                .block
                .is_some_and(|(a, b)| invalid(a) || invalid(b))
        {
            return None;
        }
        let mut lexer = Highlighter::new(self.base);
        lexer.dialect = Some(self);
        Some(lexer)
    }
    pub(super) fn classify(&self, word: &str) -> Option<Kind> {
        self.words
            .iter()
            .find_map(|&(w, k)| (word == w).then_some(k))
    }
}
