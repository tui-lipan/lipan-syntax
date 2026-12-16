# Contributing to lipan-syntax

Use Rust 1.96 or later with rustfmt and Clippy. In a checkout run

```sh
git config core.hooksPath .githooks
scripts/check
```

The check formats in verification mode, builds and tests the library,
checks documentation, runs Clippy, and verifies that the library stays
dependency-free. CI also checks WebAssembly and the standalone benchmark
package. See [measurements](BENCHMARKS.md) for running it locally.

Add profiles in `src/language.rs` with vocabulary in `src/language/words.rs`.
Keep syntax behavior covered by short token assertions. Exercise edits and
split input for changes that span lines. Keep user-facing changes and their
documentation together.

Contributions use MIT OR Apache-2.0. Use a conventional commit subject and
`git commit -s` to certify the [Developer Certificate of Origin](https://developercertificate.org/).
The hooks add a missing sign-off, flag path overrides in the library lockfile,
and remind authors to document features and fixes.
