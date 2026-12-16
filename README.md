# lipan-syntax

Highlight UTF-8 code, Markdown and diffs in Rust. Render a file in one pass,
resume at a visible line, or preview incomplete lines from a streaming
assistant. The library uses safe Rust and has no dependencies outside the
standard library. It requires Rust 1.96 or newer.

```toml
[dependencies]
lipan-syntax = "0.2"
```

## Color a buffer

```rust
use lipan_syntax::{Kind, Language, highlight};

let source = "fn greet(name: &str) {}";
let lang = Language::detect("src/main.rs", source);
highlight(lang, source, |token| {
    let text = &source[token.range];
    if token.kind == Kind::Function {
        assert_eq!(text, "greet");
    }
});
```

A token pairs a semantic role with a nonempty, half-open byte range. Ranges
are sorted, nonoverlapping and safe to slice. Render gaps in the original
source using the default style, including line endings. Map roles to your
own colors and use a fallback arm for future roles. No token list is allocated.

## Update an editor

```rust
use lipan_syntax::{Document, Kind, Language};
use std::sync::Arc;

let mut doc = Document::new(Language::Rust, "first\nopen\ninside\n*/\nlast");
let next: Arc<str> = "first\n/* open\ninside\n*/\nlast".into();
let change = doc.update(next);
assert_eq!(change.old, 1..4);
assert_eq!(change.new, 1..4);
doc.highlight(2..3, |row, token| {
    assert_eq!(row, 2);
    assert_eq!(token.kind, Kind::Comment);
    assert_eq!(&doc.source()[token.range], "inside");
});
```

Pass an existing `Arc<str>` to share a text snapshot. `Document` stores a
line index and lexer checkpoints. It compares common bytes and relexes from
the first changed line until the unchanged suffix has the same incoming
lexer state. An edit that opens a block comment can affect the entire tail.
Byte length changes shift subsequent line offsets. Splice `change.new` in
place of `change.old` in a row cache, or just request a visible range.
Rows are zero-based, including an empty final row after a trailing LF.

For a rope or custom line index, copy a `Highlighter` at line boundaries.
Its `line` method takes a complete line without the newline and emits
line-relative offsets. Use `Document::highlighter_at` to resume from an index.

## Ropes and editor services

`LineIndex` retains lexer checkpoints while your rope or line store owns all
text and byte offsets. Supply only changed rows and any continuation rows
it requests. A same-line edit that preserves lexer state reads just that row.
Changing the line count moves the affected suffix of the checkpoint vector.

```rust
use lipan_syntax::{Kind, Language, LineIndex, Token, highlight_with_semantics, structure};
let mut rows = ["fn f() {", "    work();", "}"];
let mut index = LineIndex::new(Language::Rust, rows);
rows[1] = "    run();";
let change = index.update(1..2, 1, |i| rows[i]).unwrap();
assert_eq!(change.new, 1..2);
let mut visible = index.highlighter_at(1).unwrap();
visible.line(rows[1], |t| assert!(t.range.end <= rows[1].len()));

let text = rows.join("\n");
structure(Language::Rust, &text, |_| {}, |fold| assert_eq!(fold.rows, 0..3));
let roles = [Token { kind: Kind::Builtin, range: 13..16 }];
highlight_with_semantics(Language::Rust, &text, &roles, |t| {
    if t.kind == Kind::Builtin { assert_eq!(&text[t.range], "run"); }
}).unwrap();
```

`structure` uses lexical punctuation to report bracket pairs and multiline
folds, including Markdown code fences. For semantic overlays, convert
language server positions to byte offsets for the current text version
and supply sorted, disjoint, single-line tokens. Reject stale responses
before applying any overlay. Semantic spans override lexical roles.

## Preview a stream

```rust
use lipan_syntax::{Kind, Language, Stream};

let mut stream = Stream::new(Language::Markdown);
let mut committed = Vec::new();
stream.push("```rust\nle", |t| committed.push(t));
assert_eq!(stream.pending(), "le");
stream.preview(|t| assert_eq!(t.range, 8..10));
stream.push("t π = 3;\n```", |t| committed.push(t));
stream.finish(|t| committed.push(t));
assert!(committed.iter().any(|t| t.kind == Kind::Keyword && t.range == (8..11)));
```

Feed decoded UTF-8 chunks. `push` commits complete lines once. Replace any
preview when new text arrives and call `finish` at EOF. Offsets count
bytes from the beginning of the stream. Memory depends on the longest
incomplete line. Previewing a growing line rescans it, so preview once per
paint for very long lines.

## Language extensions

Build a dialect from a built-in code language or `Plain`. A static definition
can override keyword roles and comment markers without editing the registry.
Share its cursor with `LineIndex::from_cursor` or `Stream::from_cursor`.

```rust
use lipan_syntax::{Dialect, Kind, Language};

static MODEL: Dialect = Dialect::new(Language::Plain)
    .words(&[("model", Kind::Keyword), ("Vector", Kind::Type)])
    .line_comments(&["%%"])
    .block_comment(Some(("(*", "*)")), true);
let mut lexer = MODEL.highlighter().unwrap();
let mut roles = Vec::new();
lexer.line("model Vector %% a vector", |t| roles.push(t.kind));
assert_eq!(roles, [Kind::Keyword, Kind::Type, Kind::Comment]);
```

## Language coverage

`Language::ALL` enumerates 100 language and file-format profiles plus plain
text. Use `from_name` for names and fence aliases, `from_path` for filenames
and `detect` for interpreter lines, paths and distinctive headers. Unknown
input falls back to plain text. The [registry](https://github.com/tui-lipan/lipan-syntax/blob/main/src/language.rs)
lists extensions and aliases.

A small signature grammar tracks function declarations across lines, including
generic type arguments and nested parameter lists. Profiles share lexical
rules, with extra handling for constructs such as
nested Rust comments, Python triple quotes, Lua long brackets, JavaScript
templates and regexes, Markdown fences, HTML script and style blocks, and
unified diffs. JSX and TSX support nested tags and expressions. Vue and
Svelte recognize template expressions, common script and style language
attributes, and embedded JavaScript SQL queries tagged with `sql`. The
same scanners run inside Markdown fences. Sixteen nested web contexts fit
inline in a checkpoint. Deeper expressions may lose their surrounding
context until a later delimiter or fence.

Coverage varies by profile. Identifiers, declaration roles and
regex boundaries are heuristic. Complex interpolation, nested Markdown,
JSX markup and language-specific extensions can differ from a grammar.
For symbol resolution, diagnostics or structural edits, use a parser or
language server alongside the highlighter.

See [benchmarks](https://github.com/tui-lipan/lipan-syntax/blob/main/BENCHMARKS.md)
for full-buffer, edit, viewport and allocation measurements, and for role
agreement on a pinned Rust, Python and JavaScript corpus.

## License

Available under MIT or Apache-2.0 at your option.
