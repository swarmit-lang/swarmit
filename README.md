<div align="center">

<img src="assets/swarmit.svg" alt="SwarmIt logo" width="140" height="140" />

# SwarmIt

**A small, statically typed language for code written by AI and reviewed by humans.**<br/>
Side effects are declared, contracts are checked, and everything compiles to sandboxed WebAssembly.

[![Version](https://img.shields.io/badge/version-0.2.0-ff4f00?style=flat-square)](CHANGELOG.md)
[![Target](https://img.shields.io/badge/target-WebAssembly-654ff0?style=flat-square)](docs/ABI.md)
[![Rust](https://img.shields.io/badge/rust-edition%202024-dea584?style=flat-square)](Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square)](#license)

[Quick start](#quick-start) · [Tour](#a-5-minute-tour) · [Language cheat sheet](#language-cheat-sheet) · [Spec](SPEC.md) · [Contributing](CONTRIBUTING.md)

</div>

---

```swarmit
module hello

def greet(name: string) -> string
    ensures len(result) > 0
{
    return "Hello, " + name + "!"
}

pub def main() uses [io] {
    println(greet("world"))
}

test "greet is polite" {
    assert greet("Ada") == "Hello, Ada!"
}
```

```console
$ swarmit test hello.swt
PASS  greet is polite (fuel: 3206)

1 passed, 0 failed

$ swarmit run hello.swt
runtime error [capability_denied]: sandbox denied effect 'io' (grant with '--allow io')

$ swarmit run hello.swt --allow io
Hello, world!
```

`greet` is pure, so it can't print, read the clock or touch the network. `main` declares that it uses `io`, and it only runs if you grant `io`. The compiler and the sandbox both enforce this.

## Why SwarmIt?

More and more code is written by AI agents and reviewed by people. SwarmIt is designed to make that review easy and safe:

| Problem                                              | What SwarmIt does                                                                                                     |
| ---------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| "What can this code actually *do*?"                  | **Pure by default.** I/O, clock and randomness must be declared with `uses [...]` and granted at runtime with `--allow`. |
| "Is this correct?"                                   | **Contracts and tests are part of the language:** `requires`, `ensures` and inline `test` blocks.                        |
| "There are five ways to write the same thing."       | **One way to write it.** No semicolons, no macros, no implicit conversions, explicit `val` / `var`.                     |
| "The agent can't make sense of the compiler errors." | **Machine-readable diagnostics.** Stable error codes, exact spans, typo suggestions and repair hints, also as `--json`. |
| "What if the generated code loops forever?"          | **Sandboxed execution.** Validated WebAssembly runs in an embedded `wasmi` sandbox with a fuel limit.                  |

## Quick start

You need a [Rust toolchain](https://rustup.rs/) with edition 2024 support (`rustc` 1.85 or newer).

```bash
git clone https://github.com/swarmit-lang/swarmit.git
cd swarmit
cargo install --path .
swarmit --help
```

Source files use the **`.swt`** extension. The repository includes three examples to try:

| Example                                                 | Shows                                             |
| ------------------------------------------------------- | ------------------------------------------------- |
| [`examples/math.swt`](examples/math.swt)                | Pure functions, contracts, loops, inline tests    |
| [`examples/geometry.swt`](examples/geometry.swt)        | Immutable `data` records and nested field access  |
| [`examples/hello_effects.swt`](examples/hello_effects.swt) | `io` and `clock` capabilities with pure helpers |

## A 5-minute tour

**1. Check a file.** This type-checks it, checks its capabilities and validates the generated WebAssembly.

```console
$ swarmit check examples/math.swt
ok: module 'math' verified (pure, 1200 bytes WASM, 3 test(s))
```

**2. Get helpful errors.** Mistakes point at the exact location and usually suggest a fix:

```console
$ swarmit check typo.swt
error[E210]: undefined function 'doubel'
  --> typo.swt:6:12
  |
6 |     return doubel(x)
  |            ^^^^^^
  = did you mean: double?

$ swarmit check effects.swt
error[E301]: calling 'println' requires capability 'io', which is not declared by f
  --> effects.swt:3:5
  |
3 |     println("hi")
  |     ^^^^^^^^^^^^^
  = hint: add 'uses [io]' to f
```

Add `--json` to any command to get the same information in a form that editors, CI and agents can parse.

**3. Run the tests.** Each `test` block runs in its own sandbox:

```console
$ swarmit test examples/math.swt
PASS  clamp enforces bounds (fuel: 1510)
PASS  factorial computes correctly (fuel: 1522)
PASS  gcd computes greatest common divisor (fuel: 1266)

3 passed, 0 failed
```

**4. Run a function.** Contracts are checked at runtime:

```console
$ swarmit run examples/math.swt --fn factorial 10
3628800

$ swarmit run examples/math.swt --fn clamp 5 10 1
runtime error [precondition_failed]: precondition_failed in 'clamp': requires lo <= hi at examples/math.swt:4:5
```

**5. Build a `.wasm` file.** A pure module compiles to WebAssembly with no host I/O imports.

```console
$ swarmit build examples/math.swt -o math.wasm
built 'math.wasm' (1196 bytes WASM)
```

**6. Show an API summary or the language reference.** This is useful for code review or for giving an LLM context.

```console
$ swarmit interface examples/geometry.swt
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

$ swarmit spec        # prints a compact language reference you can paste into a prompt
```

### CLI reference

| Command                        | What it does                                       | Useful flags                       |
| ------------------------------ | -------------------------------------------------- | ---------------------------------- |
| `swarmit check <file>`         | Type, capability and WebAssembly checks            | `--json`                           |
| `swarmit test <file>`          | Runs inline tests and contracts in the sandbox     | `--allow`, `--fuel`, `--json`      |
| `swarmit run <file> [args…]`   | Runs a function (`main` by default)                | `--fn`, `--allow`, `--fuel`, `--json` |
| `swarmit build <file>`         | Writes a validated `.wasm` file                    | `-o`, `--json`                     |
| `swarmit interface <file>`     | Prints public types, signatures and contracts      | `--json`                           |
| `swarmit spec`                 | Prints the compact language reference              |                                    |

## Language cheat sheet

```swarmit
module shapes                          // every file starts with a module name

pub data Point { x: int, y: int }      // immutable record; `pub` = exported

pub def dist2(a, b: Point) -> int      // parameters can share a type
    ensures result >= 0                // postcondition; `result` = return value
{
    val dx = a.x - b.x                 // `val` is immutable
    var total = dx * dx                // `var` is mutable
    total += (a.y - b.y) * (a.y - b.y)
    return total
}

pub def countdown(n: int) uses [io]    // side effects must be declared
    requires n >= 0                    // precondition
{
    for i in 0..n {                    // also: 0..=n, while, loop, break, continue
        println(string(n - i))
    }
}

test "distance is symmetric" {
    val p = Point { x: 1, y: 2 }
    val q = Point { x: 4, y: 6 }
    assert dist2(p, q) == dist2(q, p), "should be symmetric"
}
```

- **Types:** `int` (64-bit), `float` (64-bit), `bool`, `string`, `data` records. Nothing is converted implicitly, so use `int(x)`, `float(x)` and `string(x)`.
- **Operators:** `+ - * / %`, `== != < <= > >=`, `and or not`. `+` also joins strings.
- **Capabilities:** `io`, `clock`, `rand`, `fs`, `net`.
- **Built-ins:** `len`, `abs`, `min`, `max`, `print`, `println`, `clock.now_ms()`, `rand.next()`.

The full grammar and semantics are in [SPEC.md](SPEC.md).

## Project status

SwarmIt is **v0.2.0 and experimental**. Syntax and the ABI may change before 1.0, and every change will be listed in the [changelog](CHANGELOG.md).

**Works today:** the type checker, capability checks, contracts, inline tests, WebAssembly code generation, the sandboxed runtime and JSON diagnostics.

**Next:** arrays, enums with `match`, `Option` / `Result` with `?`, more string built-ins, multi-file modules, WASI, and `fs` / `net` built-ins.

## Documentation

| Document                                          | Contents                                                          |
| ------------------------------------------------- | ----------------------------------------------------------------- |
| [Language specification](SPEC.md)                 | Syntax, types, capabilities, contracts, built-ins, full EBNF      |
| [Compiler architecture](docs/ARCHITECTURE.md)     | The compiler pipeline from source to `.wasm`                      |
| [WebAssembly ABI](docs/ABI.md)                    | Memory layout, value representation, `swarmit_rt` imports, traps  |
| [Diagnostics](docs/DIAGNOSTICS.md)                | Every error code and the `--json` output formats                  |
| [Security policy](SECURITY.md)                    | Sandbox model and how to report vulnerabilities                   |

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to propose language changes and send pull requests. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).

```bash
cargo build                         # debug build
cargo test                          # unit + integration tests
cargo run -- test examples/math.swt # run the CLI without installing
```

<details>
<summary><strong>Repository layout</strong></summary>

```text
├── assets/          Logo
├── docs/            Architecture, ABI and diagnostics reference
├── examples/        Runnable .swt programs
├── src/
│   ├── lexer.rs     Tokenizer (with hints for C-style operators)
│   ├── parser/      Recursive-descent + Pratt parser with error recovery
│   ├── checker/     Types, capabilities, built-ins, typo suggestions
│   ├── codegen/     WebAssembly emitter and validation
│   ├── runtime/     Sandboxed wasmi runner, fuel, capability grants
│   ├── diagnostic.rs  Error codes and human/JSON rendering
│   ├── interface.rs   `swarmit interface`
│   ├── spec.rs        `swarmit spec`
│   └── cli.rs         Command-line frontend
├── tests/           End-to-end tests
└── SPEC.md          Language specification
```

</details>

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option. Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in this project, as defined in the Apache-2.0 license, will be dual-licensed as above, without any additional terms or conditions.
