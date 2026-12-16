# lipan-syntax

A standalone, safe Rust library for lexical highlighting. Keep the public API
theme-independent and usable on WebAssembly with no runtime or build dependencies.

## Working preferences

- Build the finished solution. Scope follows the contract, even for large changes.
- Breaking changes are welcome unless a compatibility promise applies. Remove obsolete paths and include migration steps.
- Improve related code you touch in a separate checkpoint.
- Fix shared defects upstream. Keep lexical rules here and presentation in consuming applications.
- Commit coherent, verified checkpoints with conventional subjects and DCO sign-off.
- Document user-facing changes briefly in the same commit.

These are defaults. If one conflicts with the task, flag it and ask before departing from it.

## Protect the contracts

- Emit sorted, nonempty, nonoverlapping byte ranges on UTF-8 boundaries. Preserve whitespace and original offsets through CRLF.
- Keep all state needed to resume a line in the checkpoint. Compare incremental edits and stream previews against fresh whole-buffer output in [editing tests](tests/editing.rs).
- Use short token expectations for language rules. Exercise unfinished input and repeated delimiters to catch unbounded lookahead and quadratic scans.
- Keep comparative dependencies in the separate benchmark package. Distinguish lexical roles, resolved styles and parse-based highlights when reporting results.
- Preserve unrelated edits and stage explicit paths. Verify releases with `cargo package --locked`. Publishing requires explicit authorization.

## Verify the change

- Read [Contributing](CONTRIBUTING.md) for setup and [benchmarks](BENCHMARKS.md) for performance work.
- Run `cargo test --locked --test roles` for token rules, `cargo test --locked --test markup` for embedded languages, and `scripts/check` before committing.
- Before editing a file, read every `AGENTS.md` between the repository root and that file.
- Update affected instructions, skills and references in the same commit as the change.
- Report which checks ran, what they demonstrated and what remains unverified.
