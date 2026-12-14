<div align="center">

<img src="assets/swarmx.svg" alt="The SwarmX Programming Language Logo" width="160" height="160" />

# The SwarmX Programming Language

**An AI-native, statically typed, capability-safe programming language compiled directly to WebAssembly.**

[![Version](https://img.shields.io/badge/version-0.1.0-ff4f00?style=flat-square)](CHANGELOG.md)
[![Target](https://img.shields.io/badge/target-WebAssembly-654ff0?style=flat-square)](docs/ABI.md)
[![Rust](https://img.shields.io/badge/rust-edition%202024-dea584?style=flat-square)](Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square)](#license)

[Language Specification](SPEC.md) · [Compiler Architecture](docs/ARCHITECTURE.md) · [WASM ABI](docs/ABI.md) · [Diagnostics Index](docs/DIAGNOSTICS.md) · [Contributing](CONTRIBUTING.md)

</div>

---

This is the main source code repository for **SwarmX** (`swarmx`). It contains the compiler frontend, static type and capability checker, WebAssembly code generator, sandboxed `wasmi` runtime, inline test runner, and the `swarmx` command-line toolchain.

## Why SwarmX?

A lot of code is now written by AI agents and reviewed by people, or the other way round. SwarmX is built for that loop: each construct has one syntax, side effects must be declared, and compiler output is easy for both people and tools to act on.

In practice:

- One way to write things. No semicolons, no macros, no implicit type conversions, and mutability is explicit (`val` vs `var`).
- Pure by default. A function can't do I/O, read the clock, or use randomness unless it declares `uses [...]`, and the runtime must be started with a matching `--allow`. A module with no effects compiles to a `.wasm` file with no host I/O imports.
- Contracts and tests are part of the language. `requires`, `ensures` (with `result`), and inline `test "..."` blocks compile to WebAssembly traps and separate test exports.
- Diagnostics you can parse. `--json` output has stable error codes (`E001`–`E900`), source spans, expected/found types, typo suggestions, and repair hints. `swarmx interface` prints a short API summary, and `swarmx spec` prints a compact language reference you can paste into a prompt.
- Sandboxed execution. Code compiles to validated WebAssembly and runs in an embedded `wasmi` sandbox with capability checks (`--allow`) and a fuel limit (`--fuel`) that stops runaway loops.

## A Quick Taste

```swarmx
module math

pub def clamp(x, lo, hi: int) -> int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if x < lo {
        return lo
    }
    if x > hi {
        return hi
    }
    return x
}

pub def factorial(n: int) -> int
    requires n >= 0 and n <= 20
    ensures result >= 1
{
    var acc = 1
    for i in 2..=n {
        acc *= i
    }
    return acc
}

test "factorial computes correctly" {
    assert factorial(0) == 1
    assert factorial(5) == 120
    assert factorial(10) == 3628800
}
```

More complete examples live in [`examples/`](examples/):

- [`examples/math.sw`](examples/math.sw): pure functions, contracts, loops, and inline tests
- [`examples/geometry.sw`](examples/geometry.sw): immutable `data` records, nested field access, and contracts
- [`examples/hello_effects.sw`](examples/hello_effects.sw): capability-gated `io` and `clock` effects with pure helpers

## Quick Start

### Prerequisites

- [Rust toolchain](https://rustup.rs/) supporting **Rust Edition 2024** (`rustc` 1.85+)

### Install from Source

```bash
git clone https://github.com/swarmx-lang/swarmx.git
cd swarmx
cargo install --path .
```

This installs the `swarmx` binary.

### Core CLI Workflow

```bash
# 1. Type-check, capability-check, and validate WebAssembly codegen
swarmx check examples/math.sw
swarmx check examples/math.sw --json

# 2. Execute inline tests and runtime contracts in isolated WASM sandboxes
swarmx test examples/math.sw
swarmx test examples/geometry.sw --json

# 3. Run exported functions (with explicit capability grants and fuel limits)
swarmx run examples/math.sw --fn factorial 10
swarmx run examples/geometry.sw --fn make_rect 2 3 10 5
swarmx run examples/hello_effects.sw --allow io,clock --fuel 1000000

# 4. Compile to a standalone, validated WebAssembly binary
swarmx build examples/math.sw -o math.wasm

# 5. Extract a token-efficient module interface summary (for humans or LLMs)
swarmx interface examples/math.sw

# 6. Print the compact language reference prompt for LLM system prompts
swarmx spec
```

### Example: module interface

`swarmx interface` prints a module's public types, signatures, and contracts without the function bodies. Every subcommand also accepts `--json` if you want to feed the output to an editor, CI job, or coding agent.

```bash
$ swarmx interface examples/geometry.sw
module geometry
pub data Point { x: int, y: int }
pub data Rect { origin: Point, width: int, height: int }
pub def make_rect(x: int, y: int, w: int, h: int) -> Rect
  requires w >= 0 and h >= 0
pub def area(r: Rect) -> int
  requires r.width >= 0 and r.height >= 0
  ensures result >= 0
pub def manhattan_distance(a: Point, b: Point) -> int
  ensures result >= 0
// 2 inline test(s)
```

## Building & Testing from Source

```bash
# Build debug binary
cargo build

# Build optimized release binary
cargo build --release

# Run the full unit and integration test suite
cargo test

# Run the CLI directly without installing
cargo run -- test examples/math.sw
```

## Documentation

| Document                                          | Description                                                                                       |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| [Language Specification](SPEC.md)                 | Formal definition of SwarmX v0.1 syntax, types, capabilities, contracts, built-ins, and grammar   |
| [Compiler Architecture](docs/ARCHITECTURE.md)     | End-to-end compiler pipeline, AST/resolution design, codegen, and repository map                  |
| [WebAssembly ABI & Runtime](docs/ABI.md)          | Linear memory layout, string/struct representations, `swarmx_rt` imports, exports, and trap table |
| [Diagnostics & JSON Schemas](docs/DIAGNOSTICS.md) | Complete error code index (`E001`–`E900`) and CLI `--json` output contracts                       |
| [Changelog](CHANGELOG.md)                         | Release history and language evolution                                                            |
| [Security Policy](SECURITY.md)                    | Sandbox security model and vulnerability reporting                                                |

## Repository Layout

```text
swarmx/
├── assets/               # Logo (swarmx.svg)
├── docs/                 # Compiler architecture, WASM ABI, and diagnostic reference
├── examples/             # Runnable SwarmX (.sw) example modules
├── src/
│   ├── abi.rs            # WASM ABI and memory layout constants
│   ├── ast.rs            # Abstract syntax tree definitions and Effect enum
│   ├── checker/          # Static type checker, capability verifier, built-ins, fuzzy suggestions
│   ├── cli.rs            # `swarmx` CLI frontend and JSON output formatting
│   ├── codegen/          # WebAssembly emitter, runtime intrinsics, and wasmparser validation
│   ├── diagnostic.rs     # Error code registry (E001–E900) and human/JSON rendering
│   ├── interface.rs      # Token-efficient module interface extraction
│   ├── lexer.rs          # Tokenizer with newline tracking and C-style operator hints
│   ├── parser/           # Recursive-descent + Pratt expression parser with error recovery
│   ├── runtime/          # Sandboxed `wasmi` execution engine, fuel metering, and value codec
│   ├── span.rs           # Source file byte spans and line/column mapping
│   └── spec.rs           # Embedded compact specification for `swarmx spec`
├── tests/                # End-to-end compiler and runtime integration tests
├── SPEC.md               # Formal SwarmX Language Specification
└── Cargo.toml            # Crate manifest (`swarmx` library + `swarmx` binary)
```

## Stability & Roadmap

SwarmX is at **v0.1.0** and is experimental. The compiler, capability system, contracts, and WebAssembly sandbox work and have tests. A standard library, multi-file imports, collections, and `fs`/`net` host bindings don't exist yet. Syntax and the ABI may change before `1.0.0`; changes will be listed in [CHANGELOG.md](CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to build, test, propose language changes, and send pull requests. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

SwarmX is dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT License ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
