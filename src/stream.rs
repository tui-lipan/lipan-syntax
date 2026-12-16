use crate::{Highlighter, Language, Token};

/// An append-only UTF-8 stream. Complete lines are committed once. The last
/// partial line can be previewed repeatedly without mutating lexer state.
/// Memory is bounded by the longest unfinished line, independent of history.
#[derive(Clone, Debug)]
pub struct Stream {
    cursor: Highlighter,
    tail: String,
    offset: usize,
}

impl Stream {
    pub fn new(language: Language) -> Self {
        Self::from_cursor(Highlighter::new(language))
    }

    /// Start with a dialect cursor or an existing lexer checkpoint.
    /// Byte offsets are relative to the beginning of this stream.
    pub fn from_cursor(cursor: Highlighter) -> Self {
        Self {
            cursor,
            tail: String::new(),
            offset: 0,
        }
    }

    /// The uncommitted text, excluding all previously completed lines.
    pub fn pending(&self) -> &str {
        &self.tail
    }

    /// Absolute starting byte of the pending line.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Emit permanent document-relative tokens for all newly completed lines.
    pub fn push(&mut self, chunk: &str, mut emit: impl FnMut(Token)) {
        for part in chunk.split_inclusive('\n') {
            let Some(line) = part.strip_suffix('\n') else {
                self.tail.push_str(part);
                break;
            };
            let full = if self.tail.is_empty() {
                line
            } else {
                self.tail.push_str(line);
                &self.tail
            };
            self.cursor.feed(full, |kind, a, b| {
                emit(Token {
                    kind,
                    range: self.offset + a..self.offset + b,
                })
            });
            self.offset += full.len() + 1;
            self.tail.clear();
        }
    }

    /// Highlight pending text provisionally. Replace these tokens on the next push.
    pub fn preview(&self, mut emit: impl FnMut(Token)) {
        let mut cursor = self.cursor;
        cursor.feed(&self.tail, |kind, a, b| {
            emit(Token {
                kind,
                range: self.offset + a..self.offset + b,
            })
        });
    }

    /// Commit the final line and consume the stream.
    pub fn finish(self, emit: impl FnMut(Token)) {
        self.preview(emit)
    }
}
