<h1 align="center">lipan-syntax</h1>

<p align="center">
  Highlight code as you open a file, edit a line or stream a Markdown reply.
</p>

<p align="center">
  <a href="https://crates.io/crates/lipan-syntax">crates.io</a>
  ·
  <a href="https://docs.rs/lipan-syntax/latest/lipan_syntax/">API reference</a>
  ·
  <a href="https://github.com/tui-lipan/lipan-syntax/blob/main/README.md#performance">Performance</a>
  ·
  <a href="https://github.com/tui-lipan/lipan-syntax/actions/workflows/ci.yml">CI</a>
  ·
  <a href="https://github.com/tui-lipan/lipan-syntax/blob/main/README.md#license">MIT or Apache-2.0</a>
</p>

A code block arrives a few characters at a time. Your editor scrolls to the middle
of a file. Someone types `/*` and the next three lines become a comment.
lipan-syntax keeps enough context to highlight each of these cases.

It recognizes **100 language and file-format profiles** plus plain text. The same
safe Rust code runs on native targets and WebAssembly, with no external dependencies.
You choose the colors.

![The highlighter identifies fn as a keyword, greet as a function, name as a parameter and str as a type. The application chooses the colors.](https://raw.githubusercontent.com/tui-lipan/lipan-syntax/a5c61862b009d51ca6c3fe750e219e1730c81d01/docs/figures/example.svg)

## Highlight your first line

Run `cargo add lipan-syntax` with Rust 1.96 or later. Give the highlighter the
filename and source, then use each token's range to read the original text.

```rust
use lipan_syntax::{Kind, Language, highlight};

let source = "fn greet(name: &str) {}";
let language = Language::detect("src/main.rs", source);
let mut functions = Vec::new();

highlight(language, source, |token| {
    if token.kind == Kind::Function {
        functions.push(&source[token.range]);
    }
});
assert_eq!(functions, ["greet"]);
```

In this example, `fn` is a keyword, `greet` a function, `name` a parameter
and `str` a type. Each token has a role and a **UTF-8 byte range**. The ranges
arrive in order and never overlap. Slice the source directly and render gaps
in your default style to preserve whitespace and line endings. The callback
lets you paint as you go without collecting a list.

## Performance

A full pass over 2,861 lines of Rust took **0.55 ms** with lipan-syntax.
This Linux x86-64 benchmark used the same 91,180 bytes for all three libraries.

| Highlighter | Work included | Median time |
|---|---|---:|
| **lipan-syntax 0.2.0** | Classify text and emit token roles | **0.55 ms** |
| tree-sitter-highlight 0.27.3 | Parse Rust and run highlight queries | 13.29 ms |
| Syntect 5.3 with Oniguruma | Match scopes and resolve theme styles | 47.01 ms |

![A pass took 0.55 ms for token roles, 13.29 ms for parsing and queries, and 47.01 ms for scopes and styles.](https://raw.githubusercontent.com/tui-lipan/lipan-syntax/a5c61862b009d51ca6c3fe750e219e1730c81d01/docs/figures/performance.svg)

Choose based on the output you need. A lexical highlighter can color an
unfinished line. A parser can also tell you how an expression fits into
the program. These times exclude setup, file loading and drawing.

Once the file was indexed, highlighting the middle 50 rows took **4.57 µs**.
Updating and restyling a known changed row took **0.52 µs**, excluding the
editor's own text mutation. Opening a multiline comment can require scanning
to the end of the file. The [benchmark guide](https://github.com/tui-lipan/lipan-syntax/blob/main/BENCHMARKS.md) also compares
token classifications on seven real source files.

## Choose where to keep the text

| What you are building | Start with | Token offsets |
|---|---|---|
| A file preview or code block | `highlight` | From the start of the text |
| An editor that supplies complete snapshots | `Document` | From the start of the document |
| An editor that owns a rope or list of rows | `LineIndex` and `Highlighter::line` | From the start of the row |
| A chat or agent that receives chunks | `Stream` | From the start of the stream |

## Preview a stream

The first chunk below ends halfway through the Rust keyword `let`. Show the
pending text immediately. When the rest arrives, replace that preview with
the complete token.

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

Pass decoded UTF-8 chunks. `push` commits each complete line once. Call
`finish` at the end to commit any remaining text. Memory depends on the
longest unfinished line. Each preview scans that line again, so for very
long lines request one preview per frame.

## Update an editor

Inserting a comment opener changes the color of the next line even though
its text stays the same. `Document` reports the rows that need repainting.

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

Replace `change.old` in your row cache with `change.new` from the updated
document. Rows start at zero and include an empty last row after a trailing
LF. Passing an `Arc<str>` lets the editor share the source with the highlighter.

The document remembers how each line starts, including whether it is inside
a comment or string. Scanning stops when the unchanged suffix has the same
incoming state. Changing the byte length also shifts later line offsets.

## Use your own line store

`LineIndex` keeps the highlighting state while your application owns the
text. Make the edit first, then supply the old row range, the number of new
rows and a function that reads from the updated text.

```rust
use lipan_syntax::{Language, LineIndex};

let mut rows = ["fn f() {", "    work();", "}"];
let mut index = LineIndex::new(Language::Rust, rows);
rows[1] = "    run();";
let change = index.update(1..2, 1, |i| rows[i]).unwrap();
assert_eq!(change.new, 1..2);

let mut visible = index.highlighter_at(1).unwrap();
visible.line(rows[1], |t| assert!(t.range.end <= rows[1].len()));
```

A same-line edit that preserves the incoming state of the next row reads
only the edited row. Changing the row count shifts later checkpoints.
Pass complete lines without the newline to `Highlighter::line`. You can
also resume with `Document::highlighter_at`.

## Add folds and semantic colors

`structure` uses punctuation and Markdown fences to find bracket pairs
and multiline folds. If a language server knows that `run` is a built-in
function, its token can override the lexical color.

```rust
use lipan_syntax::{Kind, Language, Token, highlight_with_semantics, structure};

let text = "fn f() {\n    run();\n}";
structure(Language::Rust, text, |_| {}, |fold| assert_eq!(fold.rows, 0..3));
let roles = [Token { kind: Kind::Builtin, range: 13..16 }];
let mut builtins = Vec::new();
highlight_with_semantics(Language::Rust, text, &roles, |token| {
    if token.kind == Kind::Builtin {
        builtins.push(&text[token.range]);
    }
}).unwrap();
assert_eq!(builtins, ["run"]);
```

Check the document version before using a language server response. Convert
its positions to UTF-8 bytes and supply sorted, disjoint, single-line tokens.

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
input falls back to plain text. The registry lists extensions and aliases.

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

## Documentation

- [Language registry](https://github.com/tui-lipan/lipan-syntax/blob/main/src/language.rs) lists file extensions, aliases and fence names.
- [Benchmark guide](https://github.com/tui-lipan/lipan-syntax/blob/main/BENCHMARKS.md) covers speed, allocations and agreement with Tree-sitter queries.
- [Contributing](https://github.com/tui-lipan/lipan-syntax/blob/main/CONTRIBUTING.md) explains how to add a language and test it.

## License

Use lipan-syntax under either the [MIT license](https://github.com/tui-lipan/lipan-syntax/blob/main/LICENSE-MIT)
or the [Apache License 2.0](https://github.com/tui-lipan/lipan-syntax/blob/main/LICENSE-APACHE).
