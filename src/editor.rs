//! Editor adapters built on the same checkpoints as whole-buffer highlighting.
use crate::{Change, Highlighter, Kind, Language, Token, highlight, lexer::State};
use std::ops::Range;

/// Lexer checkpoints for an externally owned line store, such as a rope.
///
/// No source text or byte offsets are retained. The caller supplies complete
/// logical lines without LF, and includes the final empty line after a
/// trailing LF. Use `&str` for contiguous lines and `Cow<str>` for split ones.
#[derive(Clone, Debug)]
pub struct LineIndex {
    initial: Highlighter,
    after: Vec<State>,
}

impl LineIndex {
    /// Index the initial snapshot. A zero-line buffer is also accepted.
    pub fn new<S: AsRef<str>>(language: Language, lines: impl IntoIterator<Item = S>) -> Self {
        Self::from_cursor(Highlighter::new(language), lines)
    }

    /// Start with a checkpoint from another document, or a customized cursor.
    pub fn from_cursor<S: AsRef<str>>(
        initial: Highlighter,
        lines: impl IntoIterator<Item = S>,
    ) -> Self {
        let mut cursor = initial;
        let after = lines
            .into_iter()
            .map(|line| {
                cursor.feed(line.as_ref(), |_, _, _| {});
                cursor.state
            })
            .collect();
        Self { initial, after }
    }

    /// Number of indexed logical rows.
    pub fn line_count(&self) -> usize {
        self.after.len()
    }

    /// Resume at a row boundary, including the boundary after the final row.
    pub fn highlighter_at(&self, row: usize) -> Option<Highlighter> {
        let mut cursor = self.initial;
        if row != 0 {
            cursor.state = *self.after.get(row - 1)?;
        }
        Some(cursor)
    }

    /// Update after replacing `old` with `inserted` complete rows. The callback
    /// reads the **new** snapshot. Report all touched rows, including both
    /// halves of a split line. Unchanged rows must remain identical.
    ///
    /// The return value includes any subsequent lines affected by a change
    /// to lexer state. Invalid old ranges or overflowing lengths return None
    /// without mutation. Same-row edits allocate no checkpoint storage.
    pub fn update<S: AsRef<str>>(
        &mut self,
        old: Range<usize>,
        inserted: usize,
        mut line: impl FnMut(usize) -> S,
    ) -> Option<Change> {
        if old.start > old.end || old.end > self.after.len() {
            return None;
        }
        let count = (self.after.len() - old.len()).checked_add(inserted)?;
        if count > (isize::MAX as usize) / std::mem::size_of::<State>() {
            return None;
        }
        let mut cursor = self.highlighter_at(old.start)?;
        let outgoing = self.highlighter_at(old.end)?;
        let end = old.start + inserted;
        if old.len() != inserted {
            self.after
                .splice(old.clone(), std::iter::repeat_n(State::default(), inserted));
        }
        for (row, slot) in self.after.iter_mut().enumerate().take(end).skip(old.start) {
            cursor.feed(line(row).as_ref(), |_, _, _| {});
            *slot = cursor.state;
        }
        let mut propagated = 0;
        if cursor != outgoing {
            for (row, slot) in self.after.iter_mut().enumerate().skip(end) {
                cursor.feed(line(row).as_ref(), |_, _, _| {});
                propagated += 1;
                if cursor.state == *slot {
                    break;
                }
                *slot = cursor.state;
            }
        }
        Some(Change {
            old: old.start..old.end + propagated,
            new: old.start..end + propagated,
        })
    }
}

/// Index of the first invalid semantic token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidToken(pub usize);

impl std::fmt::Display for InvalidToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid semantic token at index {}", self.0)
    }
}
impl std::error::Error for InvalidToken {}

/// Merge lexical highlighting with a semantic layer in linear time and
/// constant extra space. The semantic roles take precedence, including
/// across lexical token boundaries and unstyled gaps.
///
/// Supply sorted, disjoint, nonempty **byte** ranges in this snapshot.
/// Convert language server positions to byte offsets before calling this
/// function. Spans crossing line breaks are rejected. The entire input is
/// validated before any output is emitted.
pub fn highlight_with_semantics(
    language: Language,
    source: &str,
    semantic: &[Token],
    mut emit: impl FnMut(Token),
) -> Result<(), InvalidToken> {
    let mut end = 0;
    for (index, token) in semantic.iter().enumerate() {
        let range = &token.range;
        if range.start < end
            || range.is_empty()
            || source
                .get(range.clone())
                .is_none_or(|s| s.contains(['\n', '\r']))
        {
            return Err(InvalidToken(index));
        }
        end = range.end;
    }
    let mut overlay = semantic.iter().peekable();
    let mut covered = 0;
    highlight(language, source, |token| {
        let mut start = token.range.start.max(covered);
        let end = token.range.end;
        while let Some(next) = overlay.next_if(|next| next.range.start < end) {
            if start < next.range.start {
                emit(Token {
                    kind: token.kind,
                    range: start..next.range.start,
                });
            }
            emit(next.clone());
            covered = next.range.end;
            start = start.max(covered);
        }
        if start < end {
            emit(Token {
                kind: token.kind,
                range: start..end,
            });
        }
    });
    overlay.cloned().for_each(emit);
    Ok(())
}

/// A matched pair of code delimiters. Both positions are zero-based byte
/// offsets of the delimiter itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketPair {
    pub open: usize,
    pub close: usize,
}

/// A foldable region. `rows` includes the first row and excludes the row
/// after the closing delimiter. Editors usually keep the first row visible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    pub kind: Kind,
    pub rows: Range<usize>,
}

/// Visit matched `()`, `[]`, `{}`, and multiline folds in closing order.
/// Strings, comments and regex literals don't contribute bracket pairs.
/// Markdown fences form separate scopes. A mismatched closer clears pending
/// opens to avoid fabricating pairs across malformed syntax.
///
/// Space is proportional to the maximum open bracket depth. Use a single
/// scan to populate both a match table and folding markers.
pub fn structure(
    language: Language,
    source: &str,
    mut pair: impl FnMut(BracketPair),
    mut fold: impl FnMut(Fold),
) {
    let mut cursor = Highlighter::new(language);
    let mut stack: Vec<(u8, usize, usize)> = Vec::new();
    let mut fence = None;
    let mut base = 0;
    for (row, line) in source.split('\n').enumerate() {
        let prior = cursor.state.fence;
        cursor.line(line, |token| {
            if token.kind != Kind::Punctuation {
                return;
            }
            for (i, c) in line[token.range.clone()].bytes().enumerate() {
                let at = base + token.range.start + i;
                let opener = match c {
                    b'(' | b'[' | b'{' => {
                        stack.push((c, at, row));
                        continue;
                    }
                    b')' => b'(',
                    b']' => b'[',
                    b'}' => b'{',
                    _ => continue,
                };
                if let Some((expected, open, first)) = stack.pop() {
                    if expected != opener {
                        stack.clear();
                        continue;
                    }
                    pair(BracketPair { open, close: at });
                    if first < row {
                        fold(Fold {
                            kind: Kind::Punctuation,
                            rows: first..row + 1,
                        });
                    }
                }
            }
        });
        if prior != cursor.state.fence {
            stack.clear();
            if let Some(first) = fence.take() {
                fold(Fold {
                    kind: Kind::Code,
                    rows: first..row + 1,
                });
            } else {
                fence = Some(row);
            }
        }
        base += line.len() + 1;
    }
}
