# SwarmIt WebAssembly ABI & Runtime Reference (v0.2)

This document specifies the binary interface between WebAssembly modules emitted by `swarmit` and host runtimes. Every constant documented here is defined in [`src/abi.rs`](../src/abi.rs).

---

## 1. Module Structure

Compiled `.wasm` binaries conform to WebAssembly 1.0 and are verified with `wasmparser::validate`. Sections are emitted in canonical order:

1. `Type` (deduplicated function signatures)
2. `Import` (`swarmit_rt` host imports)
3. `Function` (4 synthesized intrinsics, followed by user functions, followed by inline test functions)
4. `Memory` (1 linear memory: initial `16` pages = 1 MiB, max `256` pages = 16 MiB)
5. `Global` (1 mutable `i32` global at index `0`: bump-allocator heap pointer)
6. `Export` (`memory`, `pub` functions, `main`, and `__swarmit_test_<N>` functions)
7. `Code` (function bodies)
8. `Data` (active segment at offset `16` holding interned static strings)

---

## 2. Value Representations

| SwarmIt Type | WASM `ValType` | Representation                                             |
| ----------- | -------------- | ---------------------------------------------------------- |
| `int`       | `i64`          | Two's-complement signed 64-bit integer                     |
| `float`     | `f64`          | IEEE-754 double-precision float                            |
| `bool`      | `i32`          | `0` (`false`) or `1` (`true`)                              |
| `string`    | `i32`          | Linear memory pointer to `[len: u32 LE][utf8 bytes...]`    |
| `data`      | `i32`          | Linear memory pointer to packed 8-byte-aligned field slots |
| `void`      | _(none)_       | Zero result values                                         |

---

## 3. Linear Memory Layout

```text
Offset 0x0000 ──┬─────────────────────────────────────────────┐
                │ Reserved null guard (16 bytes: 0..16)       │
Offset 0x0010 ──┼─────────────────────────────────────────────┤  DATA_BASE = 16
                │ Static interned string pool (4-byte aligned)│
                │   • "true" and "false" pre-interned first   │
                │   • all string literals in source order     │
heap_start    ──┼─────────────────────────────────────────────┤  align_up(16 + data_len, 8)
                │ Dynamic bump-allocated heap                 │  Global 0 = heap_ptr
                │   • grows via memory.grow (64 KiB pages)    │
                │   • max 256 pages (16 MiB); traps on OOM    │
                └─────────────────────────────────────────────┘
```

### String Layout

Every `string` value (both static and heap-allocated) is an `i32` byte offset pointing to:

```text
+------------------+----------------------------+
| len: u32 (LE)    | utf8_bytes[0 .. len]       |
+------------------+----------------------------+
  bytes 0..4         bytes 4..(4 + len)
```

- Static strings are 4-byte aligned (`STR_ALIGNMENT = 4`).
- Dynamic strings allocated by `__swarmit_str_concat` and `__swarmit_str_from_i64` are 8-byte aligned by `__swarmit_alloc`.
- Strings are immutable; there is no null terminator required by the ABI.

### `data` Record Layout

A `data` record with $N$ fields is allocated with size $\max(N, 1) \times 8$ bytes (`STRUCT_FIELD_STRIDE = 8`, `HEAP_ALIGNMENT = 8`). Field $i$ (0-indexed in declaration order) lives at byte offset `ptr + i * 8`:

| Field Type               | Load / Store Instruction           | Slot Width Used              |
| ------------------------ | ---------------------------------- | ---------------------------- |
| `int`                    | `i64.load` / `i64.store` (align 8) | 8 bytes                      |
| `float`                  | `f64.load` / `f64.store` (align 8) | 8 bytes                      |
| `bool`, `string`, `data` | `i32.load` / `i32.store` (align 4) | lower 4 bytes of 8-byte slot |

---

## 4. Host Imports (`swarmit_rt`)

All host imports live in the module namespace `"swarmit_rt"`.

| Import Name    | Signature     | Emitted When        | Purpose                                               |
| -------------- | ------------- | ------------------- | ----------------------------------------------------- |
| `trap`         | `(i32) -> ()` | Always              | Signals contract, assertion, or OOM trap with trap ID |
| `io_print`     | `(i32) -> ()` | Module uses `io`    | Prints SwarmIt string at `ptr` (no newline)            |
| `io_println`   | `(i32) -> ()` | Module uses `io`    | Prints SwarmIt string at `ptr` followed by `\n`        |
| `clock_now_ms` | `() -> (i64)` | Module uses `clock` | Returns current Unix timestamp in milliseconds        |
| `rand_i64`     | `() -> (i64)` | Module uses `rand`  | Returns next 64-bit pseudo-random integer             |

**Pure-module guarantee:** If no function or test in a module declares `uses [...]`, the compiled `.wasm` binary imports **only** `swarmit_rt.trap`; zero I/O, clock, or randomness imports are emitted.

---

## 5. Module Exports

| Export Name             | Kind               | Emitted When                                             |
| ----------------------- | ------------------ | -------------------------------------------------------- |
| `memory`                | `Memory` (index 0) | Always                                                   |
| `<fn_name>`             | `Func`             | Function is declared `pub def` or named `main`           |
| `__swarmit_test_<index>` | `Func` `() -> ()`  | One export per inline `test "..."` block in source order |

---

## 6. Trap Table Conventions

When a compiled module detects a runtime violation (`requires`, `ensures`, `assert`, or heap out-of-memory), it calls `swarmit_rt.trap(trap_id)` followed by `unreachable`.

- Trap ID `0` is always reserved for `OutOfMemory` (`OOM_TRAP_ID = 0`).
- Trap IDs `1..N` are assigned sequentially during code generation and stored in `CompiledModule.traps` with:
  - `id: i32`
  - `kind`: `requires` (`precondition_failed`), `ensures` (`postcondition_failed`), `assert` (`assertion_failed`), or `out_of_memory` (`out_of_memory`)
  - `owner`: enclosing function name, test name, or `"runtime"`
  - `detail`: contract source slice, assertion message/condition, or OOM message
  - `location`: `Option<Location>` (`file`, `line`, `col`, `end_line`, `end_col`)

---

## 7. Sandbox Execution Limits

When executed through the built-in `wasmi` runtime (`swarmit run` / `swarmit test`):

- **Capability gating:** Every host import checks `allowed_effects` before performing work. Unapproved calls set `denied_effect` and abort with `capability_denied`.
- **Fuel metering:** `wasmi` instruction fuel is enabled on every store (default `10_000_000`, override with `--fuel N`). Running out of fuel terminates cleanly with `out_of_fuel`.
- **Memory cap:** Linear memory cannot grow beyond `256` pages (`16 MiB`).
