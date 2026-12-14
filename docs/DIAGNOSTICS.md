# SwarmIt Diagnostics Index & JSON Schemas

Diagnostics are meant to be acted on directly, by a person or by an automated fix loop. Every compiler error has a stable error code defined in [`src/diagnostic.rs`](../src/diagnostic.rs), and every CLI subcommand supports `--json`.

---

## 1. Error Code Index

### Lexer Errors (`E0xx`)

| Code   | Constant               | Cause                                                                           |
| ------ | ---------------------- | ------------------------------------------------------------------------------- |
| `E001` | `UNTERMINATED_STRING`  | String literal reached newline or EOF without a closing `"`                     |
| `E002` | `UNEXPECTED_SEMICOLON` | Semicolon `;` encountered (SwarmIt does not use semicolons)                      |
| `E003` | `UNKNOWN_ESCAPE`       | Unrecognized escape sequence inside a string literal                            |
| `E004` | `INVALID_NUMBER`       | Integer literal exceeds 64-bit signed range or invalid float literal            |
| `E005` | `UNEXPECTED_OPERATOR`  | C-style boolean operator (`&&`, `\|\|`, `!`) used instead of `and`, `or`, `not` |
| `E006` | `UNEXPECTED_CHAR`      | Unrecognized character in source input                                          |

### Parser Errors (`E1xx`)

| Code   | Constant              | Cause                                                                 |
| ------ | --------------------- | --------------------------------------------------------------------- |
| `E100` | `MISSING_MODULE`      | Source file does not begin with `module <name>`                       |
| `E101` | `UNEXPECTED_TOKEN`    | Token did not match the expected grammatical construct                |
| `E102` | `INVALID_VISIBILITY`  | `pub` modifier placed on a `test` block                               |
| `E103` | `EXPECTED_TOP_LEVEL`  | Invalid token at top-level (expected `pub`, `data`, `def`, or `test`) |
| `E104` | `UNKNOWN_CAPABILITY`  | Unknown capability name inside `uses [...]`                           |
| `E105` | `INVALID_CALL_TARGET` | Invalid callee expression in a function call                          |
| `E106` | `EXPECTED_EXPRESSION` | Missing or malformed expression                                       |

### Semantic & Type Errors (`E2xx`)

| Code   | Constant                 | Cause                                                                                           |
| ------ | ------------------------ | ----------------------------------------------------------------------------------------------- |
| `E200` | `DUPLICATE_DEFINITION`   | Duplicate `data` type, duplicate `def` function, duplicate field, or duplicate parameter name   |
| `E201` | `UNKNOWN_TYPE`           | Reference to an undefined type name (includes fuzzy suggestions)                                |
| `E202` | `TYPE_MISMATCH`          | Expression type does not match expected type (includes `expected`/`found` and conversion hints) |
| `E203` | `IMMUTABLE_ASSIGNMENT`   | Assignment to an immutable `val` binding, function parameter, or `for` variable                 |
| `E204` | `INVALID_LOOP_CONTROL`   | `break` or `continue` used outside a loop                                                       |
| `E205` | `INVALID_RESULT_IDENT`   | `result` used outside an `ensures` clause or inside a `void` function's `ensures`               |
| `E206` | `MISSING_RETURN`         | Non-void function does not definitely return on all control-flow paths                          |
| `E207` | `INVALID_STRUCT_LITERAL` | Missing, duplicate, or unknown field in a `data` record literal                                 |
| `E208` | `UNDEFINED_VARIABLE`     | Reference to an undefined identifier (includes fuzzy suggestions)                               |
| `E209` | `INVALID_FIELD_ACCESS`   | Field access on a non-`data` value or unknown field name (includes fuzzy suggestions)           |
| `E210` | `UNDEFINED_FUNCTION`     | Call to an undefined function or built-in (includes fuzzy suggestions)                          |
| `E211` | `ARITY_MISMATCH`         | Wrong number of arguments passed to a function or built-in                                      |

### Capability & Contract Errors (`E3xx`)

| Code   | Constant                | Cause                                                                                      |
| ------ | ----------------------- | ------------------------------------------------------------------------------------------ |
| `E301` | `CAPABILITY_UNDECLARED` | Function or test invokes a capability-gated operation without declaring it in `uses [...]` |
| `E302` | `IMPURE_CONTRACT`       | `requires` or `ensures` expression invokes a function or built-in with capabilities        |

### Internal / Codegen Errors (`E9xx`)

| Code   | Constant           | Cause                                                            |
| ------ | ------------------ | ---------------------------------------------------------------- |
| `E900` | `INTERNAL_CODEGEN` | Internal WebAssembly emission or `wasmparser` validation failure |

---

## 2. Runtime Error Kinds

Errors produced during `swarmit run` or `swarmit test` carry a machine-readable `kind` field:

| `kind`                 | Trigger                                                                 |
| ---------------------- | ----------------------------------------------------------------------- |
| `precondition_failed`  | A `requires` clause evaluated to `false`                                |
| `postcondition_failed` | An `ensures` clause evaluated to `false`                                |
| `assertion_failed`     | An `assert` statement evaluated to `false`                              |
| `capability_denied`    | Executed a host import whose capability was not granted via `--allow`   |
| `out_of_fuel`          | Execution exhausted the configured `--fuel` budget                      |
| `out_of_memory`        | Heap allocation exceeded the 256-page (16 MiB) linear memory limit      |
| `invalid_target`       | Target function does not exist or is private (not `pub` and not `main`) |
| `invalid_args`         | CLI argument count, syntax, or parameter type is invalid/unsupported    |
| `wasm_trap`            | Low-level WebAssembly trap (e.g., integer division by zero)             |

---

## 3. CLI `--json` Output Schemas

### `Diagnostic` Object

```json
{
  "code": "E301",
  "severity": "error",
  "message": "function 'sneaky' uses capability 'io' without declaring it",
  "span": {
    "file": "example.swt",
    "line": 4,
    "col": 5,
    "end_line": 4,
    "end_col": 20
  },
  "expected": null,
  "found": null,
  "hint": "add 'uses [io]' to function 'sneaky'",
  "suggestions": []
}
```

_(Optional fields `expected`, `found`, `hint`, and empty `suggestions` are omitted when absent.)_

### `swarmit check <file.swt> --json`

Success:

```json
{
  "ok": true,
  "module": "math",
  "wasm_bytes": 1245,
  "diagnostics": []
}
```

_(When the module declares capabilities, `"uses": ["io", "clock"]` is included.)_

Failure:

```json
{
  "ok": false,
  "diagnostics": [/* Diagnostic[] */]
}
```

### `swarmit build <file.swt> [-o out.wasm] --json`

```json
{
  "ok": true,
  "output": "math.wasm",
  "wasm_bytes": 1245,
  "module": "math"
}
```

### `swarmit test <file.swt> --json`

```json
{
  "ok": true,
  "passed": 3,
  "failed": 0,
  "tests": [
    {
      "name": "clamp enforces bounds",
      "passed": true,
      "fuel_consumed": 142
    }
  ]
}
```

### `swarmit run <file.swt> [--fn main] --json`

Success:

```json
{
  "ok": true,
  "value": "3628800",
  "return_type": "int",
  "stdout": "",
  "fuel_consumed": 185
}
```

Runtime Error:

```json
{
  "ok": false,
  "error": {
    "kind": "precondition_failed",
    "message": "precondition_failed in 'safe_div': requires b != 0 at example.swt:4:5",
    "trap": {
      "id": 1,
      "kind": "requires",
      "owner": "safe_div",
      "detail": "requires b != 0",
      "location": { "file": "example.swt", "line": 4, "col": 5, "end_line": 4, "end_col": 19 }
    }
  }
}
```

### `swarmit interface <file.swt> --json`

```json
{
  "module": "geometry",
  "data_types": [
    {
      "name": "Point",
      "exported": true,
      "fields": [
        ["x", "int"],
        ["y", "int"]
      ]
    }
  ],
  "functions": [
    {
      "name": "area",
      "exported": true,
      "params": [["r", "Rect"]],
      "return_type": "int",
      "uses": [],
      "requires": ["r.width >= 0 and r.height >= 0"],
      "ensures": ["result >= 0"]
    }
  ],
  "test_count": 2
}
```
