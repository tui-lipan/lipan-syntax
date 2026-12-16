# Highlighting measurements

Use the [full-buffer comparison](#020-editor-and-scanner-comparison) to estimate
the cost of opening a file. For an editor, look at the 50-row viewport and
single-row edit in the same table. To see which text receives the same
roles across engines, start with the [source comparison](#comparing-roles-on-real-sources).

## Run the benchmark

The independent benchmark package keeps comparison libraries out of the
published library. Use a release build on a quiet machine. It needs a C
compiler for Oniguruma and tree-sitter. From this repository run

```sh
cd benchmarks
cargo run --locked --release
cargo run --locked --release --features stats_alloc
cargo run --locked --release -- /path/to/another.rs
```

The default corpus repeats the crate's Rust lexer four times. Each method
gets a warmup pass, followed by 25 timed samples. Timings are medians,
excluding source loading, grammar configuration and theme initialization.
Each callback or iterator is consumed using `black_box`. No widget rendering
or terminal output is included. The separate instrumented run counts Rust
allocator requests for one warm pass. Its timings include instrumentation.

## 0.2.0 editor and scanner comparison

Linux x86-64 on an Intel Core Ultra 5 338H, Rust 1.96.1, CPU affinity 3.
Values below use the median of three runs of the default benchmark. Both
library versions read the same 91,180 bytes of Rust in 2,861 logical rows.
The executable links 0.1.0 from crates.io and the current checkout.

| Operation | Median | Rust allocations |
|---|---:|---:|
| lipan-syntax 0.1.0 full buffer | 558.77 µs | 0 |
| lipan-syntax 0.2.0 full buffer | 546.62 µs | 0 |
| Syntect 5.3 with Oniguruma | 47,005 µs | 126,665 |
| tree-sitter-highlight 0.27.3 | 13,287 µs | 5 |
| Current middle 50 rows | 4.57 µs | 0 |
| Current snapshot edit and restyle | 3.90 µs | 0 |
| Current explicit row edit and restyle | 0.52 µs | 0 |
| 0.1.0 single 1 MiB raw string | 298.49 µs | 0 |
| 0.2.0 single 1 MiB raw string | 77.04 µs | 0 |

lipan-syntax emits roles, Syntect resolves colors and Tree-sitter builds a
parse tree and applies queries. The timings cover different kinds of output.
Counts include only Rust allocator calls. Native C allocations, including
parser storage, are invisible to this counter.

The row edit measures `LineIndex` with pre-split lines and a known changed
range. It includes fetching changed lines, updating the checkpoints and
emitting their tokens. It excludes text mutation and access costs of a
particular rope implementation. A raw string uses the standard library's
bulk delimiter search, whose implementation depends on the target. No
hardware-specific instructions are required by the library.

The extra syntax contexts have a cost. On this target the snapshot index
uses 40 bytes per line (114,440 bytes total), up from 32 bytes. A
`LineIndex` needs 32 bytes per row because offsets belong to the caller.
The older and newer full-buffer results are close on this Rust workload.
Other languages and shorter inputs may regress. In the corpus below, the
Python release notes file took 104 µs on 0.1.0 and 115 µs on 0.2.0.

## Comparing roles on real sources

Use a [tui-lipan](https://github.com/tui-lipan/tui-lipan) Git checkout
containing commit `03420e7364d32fb5e1cc2bb0816181c69c8c3f40`. From the
`benchmarks` directory run

```sh
cargo run --locked --release -- --corpus /path/to/tui-lipan
```

The program reads pinned Git blobs without checking them out. It compares
the roles produced by lipan-syntax and Syntect scope names with the Rust,
Python and JavaScript tree-sitter highlight queries. Excluding ASCII
whitespace, for each byte it compares one of six coarse roles (comment, string
including escapes, number, keyword, function, type) or an unscored
background. Micro F1 is twice the matching labeled byte count divided by
the sum of candidate and reference labeled byte counts. Unlabeled matches
provide no credit. See [the role mapping](benchmarks/src/corpus.rs).

| File | lipan-syntax F1 | Syntect F1 |
|---|---:|---:|
| src/dnd/stream.rs | 89.31% | 81.28% |
| src/dnd/wire.rs | 90.78% | 85.22% |
| src/widgets/document_view/mod.rs | 93.75% | 87.84% |
| scripts/bump_version.py | 95.80% | 68.77% |
| scripts/release_notes.py | 89.48% | 78.16% |
| examples/control/client.py | 73.01% | 65.49% |
| examples/web/shared/sgr_mouse.js | 100.00% | 96.74% |
| **Combined, 109,997 source bytes** | **92.06%** | **83.66%** |

This measures overlap with a particular set of tree-sitter queries. The
reference is not hand-labeled ground truth. Scores depend on how scopes
map to roles and longer strings and comments carry more weight. The corpus
is mostly Rust and the JavaScript sample is only 617 bytes. It gives no
evidence for the other language profiles or for semantic correctness.

## Historical 0.1.0 run

Linux x86-64 on an Intel Core Ultra 5 338H, Rust 1.96.1, CPU affinity 3,
84,672 bytes and 2,673 logical lines at version 0.1.0.

| Operation | Median | Outputs | Rust allocations |
|---|---:|---:|---:|
| lipan-syntax full buffer | 488 µs | 19,320 tokens | 0 |
| Syntect 5.3 with Oniguruma | 49,726 µs | 28,768 styled spans | 118,321 |
| tree-sitter-highlight 0.27.3 with tree-sitter-rust | 14,521 µs | 12,880 highlight starts | 5 |
| lipan-syntax middle 50 lines | 4.83 µs | 245 tokens | 0 |
| lipan-syntax single edit and restyle | 3.91 µs | 17 tokens | 0 |

These are different highlighter APIs. Syntect resolves styles, tree-sitter
parses Rust and applies queries, and lipan-syntax classifies lexical roles.
The figures describe this workload only. They do not measure semantic
accuracy. The Rust allocator misses native C allocations, including parser
storage. Counts cannot establish total memory usage across these engines.

The viewport and edit cases start with a built index using 85,536 bytes
for checkpoints, 32 bytes per logical line on this target, plus a shared
source snapshot. The edit toggles one extra space after the first `let`
between two prebuilt snapshots. Timing includes comparing the text, shifting
subsequent offsets and emitting new tokens for affected rows. It excludes
allocating editor text and storing output. Multiline changes and edits that
invalidate later lexer states can take longer and allocate additional storage.
