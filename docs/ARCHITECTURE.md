# SwarmIt Compiler & Runtime Architecture

This document describes the internal architecture of the `swarmit` compiler and sandboxed WebAssembly runtime. Read it before working in `src/`.

## Compilation Pipeline

Every SwarmIt source file goes through a pipeline, one pass per stage, defined in [`src/lib.rs`](../src/lib.rs):

```text
  Source (.swt)
       │
       ▼
  ┌──────────┐    src/lexer.rs
  │  Lexer   │───► Vec<Token> (+ newline_before metadata)
  └──────────┘
       │
       ▼
  ┌──────────┐    src/parser/{mod,stmt,expr}.rs
  │  Parser  │───► Program AST (with unique ExprId per expression)
  └──────────┘
       │
       ▼
  ┌──────────┐    src/checker/{mod,stmt,expr,types,builtins,suggest}.rs
  │ Checker  │───► CheckedProgram (type map, call/field/struct resolutions, used_effects)
  └──────────┘
       │
       ▼
  ┌──────────┐    src/codegen/{mod,func,intrinsics}.rs + wasmparser::validate
  │ Codegen  │───► CompiledModule (validated .wasm bytes, trap table, test exports)
  └──────────┘
       │
       ▼
  ┌──────────┐    src/runtime/{mod,host,value}.rs (wasmi)
  │ Sandbox  │───► RunOutcome / TestSuiteResult (fuel-metered, capability-gated)
  └──────────┘
```

The library exposes three public entrypoints in `src/lib.rs`:

- `parse_source(&SourceFile) -> Result<Program, Vec<Diagnostic>>`
- `check_source(&SourceFile) -> Result<CheckedProgram, Vec<Diagnostic>>`
- `check_and_compile(&SourceFile) -> Result<CompileOutput, Vec<Diagnostic>>`

## Module-by-Module Guide

### 1. Source Spans & Diagnostics (`src/span.rs`, `src/diagnostic.rs`)

- `SourceFile` owns the source string and precomputes line-start byte offsets for $O(\log n)$ byte-offset to `(line, col)` translation (`Location`).
- `Diagnostic` carries a centralized error code (`codes::*`), severity, human message, `Location`, optional `expected`/`found`, optional repair `hint`, and optional fuzzy `suggestions`.
- Diagnostics support both human-readable Rust-style caret rendering (`render_human`) and compact JSON serialization for `--json`.

### 2. Lexer (`src/lexer.rs`)

- Scans UTF-8 source bytes into `Vec<Token>`, recording `newline_before` on each token to assist parser error recovery.
- Tells `0..10` apart from `0.5` by requiring a digit immediately after `.` for float literals.
- Explicitly catches common C-family mistakes (`;`, `&&`, `||`, `!`) and emits targeted repair hints pointing to SwarmIt's canonical syntax.

### 3. Parser (`src/parser/`)

- `mod.rs`: Top-level `module`, `data`, `def`, and `test` declarations with top-level synchronization recovery (`sync_top_level`) so multiple syntax errors are reported in one pass.
- `stmt.rs`: Block and statement parsing (`val`/`var`, assignment and compound-assignment desugaring, `if`/`else`, `for`, `while`, `loop`, `return`, `break`, `continue`, `assert`) with line-boundary recovery.
- `expr.rs`: Precedence-climbing expression parser with `allow_struct_lit` gating so `if x { ... }` never misparses `x { ... }` as a record literal.
- Assigns a dense `ExprId(u32)` to every AST expression node so downstream passes can attach side-table resolution metadata without mutating the AST.

### 4. Static Type & Capability Checker (`src/checker/`)

- `mod.rs`: Two-phase checking:
  1. Collects all top-level `data` and `def` signatures first, enabling mutual recursion and declaration-order independence.
  2. Checks function bodies, contract clauses (`requires`/`ensures`), and `test` bodies, verifying definite return paths and collecting module-wide `used_effects`.
- `stmt.rs` & `expr.rs`: Type inference/checking, `val` immutability checks, loop control checks (`break`/`continue`), `result` scoping, capability propagation (`E301`), and contract purity (`E302`).
- `builtins.rs`: Registry of all pure and capability-gated built-ins and their signatures.
- `types.rs`: Internal `Type` enum (`I64`, `F64`, `Bool`, `Str`, `Unit`, `Struct(usize)`, `Error` poison type to suppress cascading errors).
- `suggest.rs`: Levenshtein edit-distance matcher used to populate `"suggestions"` for typos in variable, function, type, and field names.

All type and symbol resolutions are stored in `CheckedProgram` side tables keyed by `ExprId`, keeping codegen completely decoupled from name lookup and type inference.

### 5. WebAssembly Code Generator (`src/codegen/`, `src/abi.rs`)

- `src/abi.rs` holds all shared ABI constants (import names, memory layout, alignment, struct field stride, trap IDs, and test export prefixes).
- `src/codegen/mod.rs`: Emits a canonical WebAssembly 1.0 module via `wasm-encoder`:
  - Deduplicated `TypeSection`
  - Minimal `ImportSection` (`swarmit_rt.trap` plus only the capability host functions actually used by the module)
  - `FunctionSection` (4 runtime intrinsics + user functions + inline test functions)
  - `MemorySection`, mutable heap-pointer `GlobalSection`, `ExportSection`, `CodeSection`, and static string `DataSection`
  - Every generated binary is validated via `wasmparser::validate` before leaving codegen.
- `src/codegen/intrinsics.rs`: Synthesizes 4 WebAssembly helper functions directly into every module:
  - `__swarmit_alloc(size: i32) -> i32` (8-byte aligned bump allocator with `memory.grow` and OOM trap)
  - `__swarmit_str_eq(a: i32, b: i32) -> i32` (byte-wise string equality)
  - `__swarmit_str_concat(a: i32, b: i32) -> i32` (heap-allocated concatenation)
  - `__swarmit_str_from_i64(n: i64) -> i32` (decimal formatting handling full signed 64-bit range including `i64::MIN`)
- `src/codegen/func.rs`: Lowers SwarmIt statements, expressions, short-circuit logic, `for`/`while`/`loop`, `requires` entry checks, `ensures` exit checks (using a dedicated return-value local for `result`), and `assert` traps.

### 6. Sandboxed Runtime (`src/runtime/`)

- `host.rs`: Wraps `wasmi` with fuel consumption enabled (`Config::consume_fuel(true)`). Registers `swarmit_rt` host functions that enforce `allowed_effects` dynamically on every call and capture stdout. Maps traps (`last_trap_id`), capability denials (`denied_effect`), and fuel exhaustion into structured `RuntimeError` values.
- `value.rs`: Parses CLI arguments for `swarmit run`, reads length-prefixed UTF-8 strings from WASM linear memory, and recursively formats `data` records for display.
- `mod.rs`: Public `run_function` and `run_tests` orchestration APIs.

### 7. Tooling Frontends (`src/cli.rs`, `src/interface.rs`, `src/spec.rs`)

- `interface.rs`: Extracts `ModuleInterface` from `CheckedProgram` and renders token-minimal signatures + contracts for human and LLM inspection.
- `spec.rs`: Houses the embedded compact LLM prompt emitted by `swarmit spec`.
- `cli.rs`: `clap`-based CLI wiring `check`, `test`, `run`, `build`, `interface`, and `spec`.
