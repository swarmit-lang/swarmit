# Contributing to SwarmIt

Bug fixes, better diagnostics, standard library work, and documentation fixes are all welcome.

All contributors are expected to follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Getting Started

### Prerequisites

- Rust toolchain supporting **Edition 2024** (`rustc` 1.85+)
- `cargo fmt` (`rustfmt`) and `cargo clippy`

### Building & Testing

```bash
# Run all unit and integration tests
cargo test

# Verify formatting and lints
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings

# Exercise the CLI against all example programs
cargo run -- test examples/math.swt
cargo run -- test examples/geometry.swt
cargo run -- test examples/hello_effects.swt
cargo run -- run examples/hello_effects.swt --allow io,clock
```

## Finding Your Way Around the Codebase

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for a walkthrough of the compiler pipeline and [docs/ABI.md](docs/ABI.md) for the WebAssembly binary layout.

Quick map of common changes:

| Change                                 | Primary Files                                           |
| -------------------------------------- | ------------------------------------------------------- |
| Lexical tokens or literal rules        | `src/lexer.rs`, `SPEC.md`                               |
| Grammar or AST additions               | `src/ast.rs`, `src/parser/`, `SPEC.md`                  |
| Type rules, capabilities, or built-ins | `src/checker/`, `SPEC.md`                               |
| Diagnostics & error codes              | `src/diagnostic.rs`, `docs/DIAGNOSTICS.md`              |
| WebAssembly codegen or intrinsics      | `src/abi.rs`, `src/codegen/`, `docs/ABI.md`             |
| Sandbox runtime or host imports        | `src/runtime/`, `docs/ABI.md`                           |
| CLI subcommands or `--json` schemas    | `src/cli.rs`, `src/interface.rs`, `docs/DIAGNOSTICS.md` |
| Compact LLM specification              | `src/spec.rs`                                           |

## Language Design Guidelines

Before proposing new syntax or semantics, check it against these rules:

1. Keep one way to write each construct. Avoid redundant syntax or optional punctuation that creates stylistic ambiguity.
2. No ambient authority. Any host interaction must be modeled through `uses [...]` and gated in the sandbox.
3. Keep `SPEC.md` and `src/spec.rs` in sync. Any user-visible language change must update `SPEC.md`, `src/spec.rs`, and `docs/DIAGNOSTICS.md` (if error codes or JSON schemas change).
4. Make diagnostics actionable. Every new error condition should register a code in `src/diagnostic.rs` and include a repair hint or fuzzy suggestion whenever possible.
5. Test both compile-time and runtime behavior. Add unit tests next to the affected module and end-to-end tests in `tests/integration.rs`.

## Pull Request Process

1. Fork the repository and create a focused feature or fix branch from `master`.
2. Ensure `cargo test`, `cargo fmt --all -- --check`, and `cargo clippy --all-targets -- -D warnings` all pass.
3. Update relevant documentation (`SPEC.md`, `docs/`, `CHANGELOG.md`).
4. Open a pull request describing the motivation, design trade-offs, and test coverage.

## Licensing

By submitting a contribution to this repository, you agree that your contribution is dual-licensed under the [MIT License](LICENSE-MIT) and the [Apache License, Version 2.0](LICENSE-APACHE), as described in [README.md](README.md#license).
