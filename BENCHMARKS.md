# Highlighting measurements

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

## Sample run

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
