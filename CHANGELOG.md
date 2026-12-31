# Changelog

All notable changes to the SwarmIt programming language (`swarmit`) will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (pre-1.0).

## [Unreleased]

### Fixed

- Evaluate `ensures` clauses using the function's parameters when a local binding shadows a parameter at a return statement.

## [0.2.0] - 2026-12-14

### Changed

- **Breaking:** The language is renamed from **SwarmX** to **SwarmIt**. The crate and binary are now `swarmit` (was `swarmx`), and the logo file is now `assets/swarmit.svg`.
- **Breaking:** Source files now use the `.swt` extension instead of `.sw`, and the examples were renamed to match.
- **Breaking (ABI):** The host import module and generated WebAssembly symbols were renamed from `swarmx_*` to `swarmit_*` (`swarmit_rt`, `swarmit_alloc`, `swarmit_test_*`, and so on).
- Rewrote the README: a runnable first example, a 5-minute tour with real output, a CLI reference, a language cheat sheet and the project status.

## [0.1.0] - 2026-12-14

First public release.

### Added

- Lexer and parser: UTF-8 lexer with newline tracking and C-style operator repair hints; recursive-descent and precedence-climbing parser with error recovery.
- Type and capability checker: Static typing for `int`, `float`, `bool`, `string`, `void`, and immutable `data` records; explicit `val`/`var` mutability; Levenshtein typo suggestions; static capability verification (`uses [io, clock, rand, fs, net]`); pure-contract enforcement; definite-return analysis.
- Contracts and tests: Executable `requires` preconditions, `ensures` postconditions with `result`, `assert` statements with source locations, and inline `test "..."` blocks.
- WebAssembly code generator: Direct `.wasm` emission via `wasm-encoder`, validated with `wasmparser`, including 4 synthesized runtime intrinsics (`alloc`, `str_eq`, `str_concat`, `str_from_i64`) and minimal capability-driven `swarmx_rt` imports.
- Sandboxed runtime: Built-in `wasmi` runner enforcing `--allow` capability grants, `--fuel` deterministic metering, and 16 MiB linear memory cap.
- CLI: `check`, `test`, `run`, `build`, `interface`, and `spec` commands with structured `--json` output.
- Examples and tests: `examples/math.sw`, `examples/geometry.sw`, `examples/hello_effects.sw`, plus unit and end-to-end integration tests.

### Documentation

- Logo (`assets/swarmx.svg`).
- Language specification (`SPEC.md`) with the full EBNF grammar.
- Architecture, ABI, and diagnostics docs in `docs/`.
- Contributing guide, security policy, code of conduct, licenses, and GitHub CI and issue/PR templates.
