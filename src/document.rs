use crate::{Highlighter, Language, Token, lexer::State};
use std::ops::Range;
use std::sync::Arc;

/// Rows whose styling needs to be replaced after an edit. Both ranges have
/// the same start. Rows after the old range can be moved without restyling.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

#[derive(Clone, Copy, Debug)]
struct Row {
    start: usize,
    after: State,
}

/// An immutable source snapshot with compact per-line checkpoints. Edits
/// rescan from the first modified line to the first unchanged continuation.
/// Tokens are emitted only for requested rows and are never retained.
#[derive(Clone, Debug)]
pub struct Document {
    source: Arc<str>,
    language: Language,
    rows: Vec<Row>,
}

impl Document {
    /// Share the editor's existing snapshot by passing an `Arc<str>`.
    pub fn new(language: Language, source: impl Into<Arc<str>>) -> Self {
        let source = source.into();
        let count = 1 + source.as_bytes().iter().filter(|&&b| b == b'\n').count();
        let mut rows = Vec::with_capacity(count);
        let mut cursor = Highlighter::new(language);
        let mut start = 0;
        for line in source.split('\n') {
            cursor.feed(line, |_, _, _| {});
            rows.push(Row {
                start,
                after: cursor.state,
            });
            start += line.len() + 1;
        }
        Self {
            source,
            language,
            rows,
        }
    }

    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn language(&self) -> Language {
        self.language
    }
    /// Includes the empty final row after a trailing newline.
    pub fn line_count(&self) -> usize {
        self.rows.len()
    }
    /// Bytes reserved for checkpoints, excluding the source and caller output.
    pub fn index_bytes(&self) -> usize {
        self.rows.capacity() * std::mem::size_of::<Row>()
    }

    /// Byte range of a line, excluding LF. A CR before LF remains in the source.
    pub fn line_range(&self, row: usize) -> Option<Range<usize>> {
        let start = self.rows.get(row)?.start;
        let end = self
            .rows
            .get(row + 1)
            .map_or(self.source.len(), |r| r.start - 1);
        Some(start..end)
    }

    pub fn line(&self, row: usize) -> Option<&str> {
        self.line_range(row).map(|range| &self.source[range])
    }

    /// Resume at the start of an existing row, for callers rendering one
    /// logical line at a time with line-relative token positions.
    pub fn highlighter_at(&self, row: usize) -> Option<Highlighter> {
        (row < self.rows.len()).then(|| self.cursor(row))
    }

    fn cursor(&self, row: usize) -> Highlighter {
        let mut cursor = Highlighter::new(self.language);
        if row > 0 {
            cursor.state = self.rows[row - 1].after;
        }
        cursor
    }

    /// Highlight only visible rows. Offsets refer to the full document.
    pub fn highlight(&self, rows: Range<usize>, mut emit: impl FnMut(usize, Token)) {
        let end = rows.end.min(self.rows.len());
        if rows.start >= end {
            return;
        }
        let mut cursor = self.cursor(rows.start);
        for row in rows.start..end {
            let start = self.rows[row].start;
            let line = self.line(row).expect("row in range");
            cursor.feed(line, |kind, a, b| {
                emit(
                    row,
                    Token {
                        kind,
                        range: start + a..start + b,
                    },
                )
            });
        }
    }

    /// Replace the source and report a splice for a caller's styled rows.
    /// Comparing snapshots reads common bytes but avoids tokenizing them.
    pub fn update(&mut self, source: impl Into<Arc<str>>) -> Change {
        let next = source.into();
        if Arc::ptr_eq(&self.source, &next) {
            return Change::default();
        }
        let old = self.source.as_bytes();
        let new = next.as_bytes();
        let prefix = common(old, new, false);
        if prefix == old.len() && prefix == new.len() {
            return Change::default();
        }
        let suffix = common(&old[prefix..], &new[prefix..], true);
        // Only slice at previously recorded LF boundaries. The common byte
        // prefix can itself end in the middle of a Unicode scalar.
        let first = self.rows.partition_point(|r| r.start <= prefix) - 1;
        let start = self.rows[first].start;
        let mut prior = self.rows.partition_point(|r| r.start < old.len() - suffix);
        let mut cursor = self.cursor(first);
        // Keep the first checkpoint inline. Single-row changes, including
        // ordinary typing, need no temporary allocation.
        let mut head = None;
        let mut rest = Vec::new();
        let mut pos = start;
        for line in next[start..].split('\n') {
            if pos >= new.len() - suffix && prior < self.rows.len() {
                let old_pos = old.len() - (new.len() - pos);
                while prior < self.rows.len() && self.rows[prior].start < old_pos {
                    prior += 1;
                }
                if prior < self.rows.len()
                    && self.rows[prior].start == old_pos
                    && self.cursor(prior) == cursor
                {
                    break;
                }
            }
            cursor.feed(line, |_, _, _| {});
            let row = Row {
                start: pos,
                after: cursor.state,
            };
            if head.is_none() {
                head = Some(row);
            } else {
                rest.push(row);
            }
            pos += line.len() + 1;
        }
        if pos > new.len() {
            prior = self.rows.len();
        }
        let end = first + usize::from(head.is_some()) + rest.len();
        let change = Change {
            old: first..prior,
            new: first..end,
        };
        self.rows
            .splice(change.old.clone(), head.into_iter().chain(rest));
        if old.len() != new.len() {
            for row in &mut self.rows[end..] {
                row.start = new.len() - (old.len() - row.start);
            }
        }
        self.source = next;
        change
    }
}

// Let the compiler compare fixed-width chunks before inspecting individual
// bytes. No alignment assumptions. The two tails may have different lengths.
fn common(a: &[u8], b: &[u8], reverse: bool) -> usize {
    let n = a.len().min(b.len());
    let mut i = 0;
    if reverse {
        while i + 64 <= n && a[a.len() - i - 64..a.len() - i] == b[b.len() - i - 64..b.len() - i] {
            i += 64;
        }
        while i < n && a[a.len() - i - 1] == b[b.len() - i - 1] {
            i += 1;
        }
    } else {
        while i + 64 <= n && a[i..i + 64] == b[i..i + 64] {
            i += 64;
        }
        while i < n && a[i] == b[i] {
            i += 1;
        }
    }
    i
}
