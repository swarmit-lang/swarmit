# The SwarmIt Programming Language Specification

**Version:** 0.2 (`swarmit`)  
**Status:** Experimental (Pre-1.0)  
**Compilation Target:** WebAssembly 1.0 (`.wasm`)

---

## Table of Contents

1. [Introduction](#1-introduction)
2. [Notation](#2-notation)
3. [Source Code Representation](#3-source-code-representation)
4. [Lexical Elements](#4-lexical-elements)
   - [4.1 Comments & Whitespace](#41-comments--whitespace)
   - [4.2 Identifiers](#42-identifiers)
   - [4.3 Keywords](#43-keywords)
   - [4.4 Operators & Punctuation](#44-operators--punctuation)
   - [4.5 Literals](#45-literals)
   - [4.6 Disallowed C-Style Tokens](#46-disallowed-c-style-tokens)
5. [Modules, Declarations & Visibility](#5-modules-declarations--visibility)
   - [5.1 Module Header](#51-module-header)
   - [5.2 Visibility (`pub`) & Entrypoints](#52-visibility-pub--entrypoints)
   - [5.3 Data Record Declarations (`data`)](#53-data-record-declarations-data)
   - [5.4 Function Declarations (`def`)](#54-function-declarations-def)
   - [5.5 Inline Test Declarations (`test`)](#55-inline-test-declarations-test)
   - [5.6 Scope & Shadowing](#56-scope--shadowing)
6. [Type System](#6-type-system)
   - [6.1 Primitive Types](#61-primitive-types)
   - [6.2 Void Return Type](#62-void-return-type)
   - [6.3 User-Defined `data` Types](#63-user-defined-data-types)
   - [6.4 Type Equivalence & No Implicit Coercions](#64-type-equivalence--no-implicit-coercions)
7. [Expressions](#7-expressions)
   - [7.1 Primary Expressions](#71-primary-expressions)
   - [7.2 Record Literals & Field Access](#72-record-literals--field-access)
   - [7.3 Function & Built-in Calls](#73-function--built-in-calls)
   - [7.4 Operators, Precedence & Associativity](#74-operators-precedence--associativity)
   - [7.5 Arithmetic, Logical & Comparison Semantics](#75-arithmetic-logical--comparison-semantics)
8. [Statements & Control Flow](#8-statements--control-flow)
   - [8.1 Bindings (`val` and `var`)](#81-bindings-val-and-var)
   - [8.2 Assignment & Compound Assignment](#82-assignment--compound-assignment)
   - [8.3 Conditionals (`if` / `else`)](#83-conditionals-if--else)
   - [8.4 Range Loops (`for ... in`)](#84-range-loops-for--in)
   - [8.5 Conditional & Infinite Loops (`while`, `loop`)](#85-conditional--infinite-loops-while-loop)
   - [8.6 Loop Control (`break`, `continue`)](#86-loop-control-break-continue)
   - [8.7 Returns & Definite-Return Analysis](#87-returns--definite-return-analysis)
   - [8.8 Assertions (`assert`)](#88-assertions-assert)
9. [Capability System (`uses [...]`)](#9-capability-system-uses-)
   - [9.1 Capability Set](#91-capability-set)
   - [9.2 Static Effect Propagation](#92-static-effect-propagation)
   - [9.3 Contract Purity Invariant](#93-contract-purity-invariant)
   - [9.4 Runtime Sandbox Enforcement](#94-runtime-sandbox-enforcement)
10. [Executable Contracts & Inline Testing](#10-executable-contracts--inline-testing)
    - [10.1 Preconditions (`requires`)](#101-preconditions-requires)
    - [10.2 Postconditions (`ensures` & `result`)](#102-postconditions-ensures--result)
    - [10.3 Inline Test Isolation](#103-inline-test-isolation)
11. [Built-in Functions](#11-built-in-functions)
12. [Compilation & Execution Model](#12-compilation--execution-model)
13. [Complete Formal Grammar (EBNF)](#13-complete-formal-grammar-ebnf)

---

## 1. Introduction

This document is the reference manual for the **SwarmIt** programming language (`swarmit`) version **0.2**.

SwarmIt is a statically typed, capability-safe programming language compiled directly to WebAssembly (`.wasm`). Its main rules:

1. Each construct has one syntax. There are no semicolons, macros, operator overloading, or implicit type conversions.
2. Code is pure by default. A function can't perform host I/O, read the clock, or generate random numbers unless it is annotated with `uses [...]` and the matching capability is granted at runtime.
3. The compiler is the feedback loop. Type checking, effect checking, `requires`/`ensures` contracts, and inline `test` blocks give fast, deterministic results to people and coding agents.
4. Diagnostics are structured. Errors carry stable codes (`E001`–`E900`), source spans, expected/found types, repair hints, and identifier suggestions.
5. Execution is sandboxed. Compiled modules run in a WebAssembly sandbox with capability checks and fuel metering.

For implementation-level details of the WebAssembly ABI, linear memory layout, compiler architecture, and diagnostic JSON schemas, see [docs/ABI.md](docs/ABI.md), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and [docs/DIAGNOSTICS.md](docs/DIAGNOSTICS.md).

---

## 2. Notation

The syntax is specified using Extended Backus–Naur Form (EBNF):

```ebnf
Production  = name ":=" expression .
Alternative = a | b .
Grouping    = ( a | b ) .
Optional    = a? .
Repetition  = a* | a+ .
Terminal    = "keyword" | TOKEN_CLASS .
```

Non-terminals appear in `snake_case`, literal keywords and symbols appear in `"double quotes"`, and lexical token classes appear in `UPPER_CASE`.

---

## 3. Source Code Representation

SwarmIt source files are UTF-8 encoded text files with the `.swt` extension.

- Source bytes outside string literals and comments must be valid ASCII tokens as defined in [Section 4](#4-lexical-elements).
- String literals and line comments may contain arbitrary valid UTF-8 scalar values.
- Both Unix (`\n`) and Windows (`\r\n`) line endings are accepted.
- Statements are terminated by grammar boundaries and newlines rather than semicolons; `;` is rejected with diagnostic `E002`.

---

## 4. Lexical Elements

### 4.1 Comments & Whitespace

Whitespace characters are space (`0x20`), horizontal tab (`0x09`), carriage return (`0x0D`), and newline (`0x0A`). Whitespace separates tokens and is otherwise ignored except that the lexer records whether a newline preceded a token for parser error recovery.

SwarmIt supports single-line comments beginning with `//` and extending to the next newline (`\n`) or end of file:

```swarmit
// This is a line comment.
```

Block comments (`/* ... */`) are not part of SwarmIt v0.2.

### 4.2 Identifiers

Identifiers name modules, `data` types, fields, functions, parameters, and local bindings:

```ebnf
IDENT := [a-zA-Z_][a-zA-Z0-9_]*
```

Identifiers are case-sensitive and may not match any reserved keyword.

### 4.3 Keywords

The following 26 identifiers are reserved keywords and may not be used as user-defined names:

```text
and       assert    break     continue  data      def
else      ensure*   false     for       if        in
loop      module    not       or        pub       requires
result    return    test      true      uses      val
var       while
```

_(Exact keyword list: `module`, `pub`, `data`, `def`, `uses`, `requires`, `ensures`, `test`, `val`, `var`, `if`, `else`, `for`, `in`, `while`, `loop`, `return`, `break`, `continue`, `assert`, `true`, `false`, `and`, `or`, `not`, `result`.)_

The primitive type names `int`, `float`, `bool`, and `string` are built-in type names (and `int`, `float`, `string` are also built-in conversion functions).

### 4.4 Operators & Punctuation

| Category   | Tokens                                   |
| ---------- | ---------------------------------------- |
| Delimiters | `(` `)` `{` `}` `[` `]` `,` `:` `.` `->` |
| Ranges     | `..` (exclusive), `..=` (inclusive)      |
| Assignment | `=` `+=` `-=` `*=` `/=`                  |
| Arithmetic | `+` `-` `*` `/` `%`                      |
| Comparison | `==` `!=` `<` `<=` `>` `>=`              |
| Logical    | `and` `or` `not`                         |

### 4.5 Literals

#### Integer Literals (`INT`)

Signed 64-bit decimal integer literals. Underscores (`_`) may be inserted between digits for readability and are ignored by the lexer.

```ebnf
INT := [0-9][0-9_]*
```

Examples: `0`, `42`, `1_000_000`.  
An integer literal must fit in a signed 64-bit integer (`i64`, maximum positive literal `9_223_372_036_854_775_807`); out-of-range literals emit `E004`. To express `i64::MIN` (`-9223372036854775808`), write `-9223372036854775807 - 1`.

#### Floating-Point Literals (`FLOAT`)

IEEE-754 double-precision (`f64`) decimal literals containing a decimal point followed by at least one digit. Underscores are permitted inside the integer and fractional digit sequences.

```ebnf
FLOAT := [0-9][0-9_]* "." [0-9][0-9_]*
```

Examples: `0.0`, `3.14159`, `1_000.25`.  
Because a decimal point must be followed immediately by an ASCII digit, range expressions such as `0..10` unambiguously lex as `INT(0)`, `..`, `INT(10)`.

#### Boolean Literals

The literals `true` and `false` have type `bool`.

#### String Literals (`STRING`)

Double-quoted, single-line UTF-8 string literals:

```ebnf
STRING := '"' ( escape_seq | any_utf8_except_quote_backslash_newline )* '"'
```

Supported escape sequences:

| Escape | Meaning             | Byte Value |
| ------ | ------------------- | ---------- |
| `\n`   | Line feed (newline) | `0x0A`     |
| `\r`   | Carriage return     | `0x0D`     |
| `\t`   | Horizontal tab      | `0x09`     |
| `\\`   | Backslash           | `0x5C`     |
| `\"`   | Double quote        | `0x22`     |
| `\0`   | Null byte           | `0x00`     |

Unrecognized escape sequences emit `E003`. Unterminated string literals (reaching newline or EOF before closing `"`) emit `E001`.

### 4.6 Disallowed C-Style Tokens

To keep the grammar canonical and give clear repair feedback to humans and LLMs accustomed to C-family languages, the lexer explicitly detects and rejects the following tokens with targeted hints:

| Disallowed Token | Error Code | Canonical SwarmIt Equivalent |
| ---------------- | ---------- | --------------------------- |
| `;`              | `E002`     | Omit semicolons             |
| `&&`             | `E005`     | `and`                       |
| `\|\|`           | `E005`     | `or`                        |
| `!` (unary)      | `E005`     | `not`                       |

Any other unrecognized character emits `E006`.

---

## 5. Modules, Declarations & Visibility

### 5.1 Module Header

Every SwarmIt source file defines a single module and **must** begin with a module declaration:

```swarmit
module geometry
```

Omitting the header produces diagnostic `E100`. Following the module header, a file contains zero or more top-level items: `data` declarations, `def` function declarations, and `test` blocks, in any order. Top-level items may mutually reference one another regardless of declaration order.

### 5.2 Visibility (`pub`) & Entrypoints

- Top-level `data` and `def` declarations are **module-private** by default.
- Prefixing a `data` or `def` declaration with `pub` marks it as **exported**:
  - Exported functions are emitted in the WebAssembly export section and are callable via `swarmit run --fn <name>`.
  - Exported `data` types and functions are highlighted in `swarmit interface`.
- A function named `main` is **always** exported as a runnable entrypoint, even without `pub`.
- `test` blocks may not be marked `pub` (`E102`).

### 5.3 Data Record Declarations (`data`)

`data` declares a named, immutable product type (record):

```swarmit
pub data Point {
    x: int
    y: int
}

pub data Vec2 { x, y: float }
```

- Fields may be separated by newlines or commas; trailing commas are allowed.
- Multiple fields sharing the same type may be grouped (`x, y: float`).
- Duplicate `data` type names or duplicate field names within the same `data` type emit `E200`.
- Field types may reference primitive types or other `data` types defined in the module.

### 5.4 Function Declarations (`def`)

```swarmit
pub def clamp(x, lo, hi: int) -> int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if x < lo { return lo }
    if x > hi { return hi }
    return x
}
```

A function declaration consists of:

1. Optional `pub` visibility modifier.
2. `def` keyword and function name (must be unique within the module; duplicates emit `E200`).
3. Parenthesized parameter list. Parameters may be grouped by shared type (`a, b: int`) and may have a trailing comma. Parameter names must be unique within a function (`E200`).
4. Optional return type `-> Type`. Omitting `-> Type` declares a `void` function.
5. Optional capability clause `uses [cap1, cap2, ...]`.
6. Zero or more contract clauses (`requires <expr>` and/or `ensures <expr>`).
7. A block body `{ ... }`.

### 5.5 Inline Test Declarations (`test`)

```swarmit
test "clamp enforces bounds" {
    assert clamp(5, 0, 10) == 5
    assert clamp(-4, 0, 10) == 0
}

test "prints greeting" uses [io] {
    println("ok")
}
```

- Every `test` block has a string literal description and an optional `uses [...]` clause.
- Tests take no parameters and return `void`.
- `swarmit test` executes each test block in a fresh, isolated, fuel-metered WebAssembly instance.

### 5.6 Scope & Shadowing

- **Module scope:** All `data` types and `def` functions share module-level namespaces (types and functions are resolved separately, and a `data` name cannot be duplicated across `data` declarations).
- **Function & block scopes:** Parameters live in the function's root scope. Every `{ ... }` block and `for` loop introduces a lexical child scope.
- **Shadowing:** Declaring a new `val` or `var` in an inner scope shadows an outer binding of the same name for the remainder of that block.

---

## 6. Type System

SwarmIt is statically and strongly typed. Every expression has a single static type determined at compile time.

### 6.1 Primitive Types

| Type     | Semantics                               | Value Range / Encoding                          | WASM Value Type |
| -------- | --------------------------------------- | ----------------------------------------------- | --------------- |
| `int`    | Signed 64-bit two's-complement integer  | `[-2^63, 2^63 - 1]`                             | `i64`           |
| `float`  | IEEE-754 binary64 floating-point number | Double precision                                | `f64`           |
| `bool`   | Logical truth value                     | `true` (`1`), `false` (`0`)                     | `i32`           |
| `string` | Immutable UTF-8 byte sequence           | Heap or static pointer to `[len: u32][utf8...]` | `i32`           |

### 6.2 Void Return Type

Functions without a `-> Type` annotation return `void` (represented internally as unit with zero WASM result values). `void` is not a first-class type: it cannot be named in annotations, stored in a `val`/`var` binding (`E202`), or used as a `data` field type.

### 6.3 User-Defined `data` Types

Each `data` declaration introduces a distinct nominal type. Record instances are allocated in WebAssembly linear memory with 8-byte-aligned field slots and are **immutable** once constructed: fields can be read (`r.width`) but cannot be mutated in place.

### 6.4 Type Equivalence & No Implicit Coercions

- Two types are equal if and only if they are the same primitive type or refer to the same `data` declaration (nominal typing).
- SwarmIt performs **no implicit conversions** between any types (for example, `int` is never coerced to `float`, and `int` is never treated as `bool`).
- All conversions must be explicit via built-in functions: `float(x)`, `int(x)`, and `string(x)`.

---

## 7. Expressions

### 7.1 Primary Expressions

Primary expressions include literals (`42`, `3.14`, `true`, `"hi"`), identifiers (`x`), parenthesized expressions (`(a + b)`), and `result` (valid exclusively inside `ensures` postconditions of non-void functions; otherwise `E205`).

### 7.2 Record Literals & Field Access

A `data` record is constructed by naming the type followed by `{ field: expr, ... }`:

```swarmit
val r = Rect {
    origin: Point { x: 2, y: 3 },
    width: 10,
    height: 5,
}
```

- Every declared field of the `data` type must be provided exactly once (`E207` on missing, unknown, or duplicate fields).
- Fields may be specified in any order; expressions are evaluated and stored into the target field's slot.
- Struct literals are disallowed directly inside the header condition of `if`, `while`, `for`, `requires`, and `ensures` without parentheses so `{` unambiguously begins a block.

Fields are read with postfix dot notation (`r.origin.x`). Accessing a field on a non-`data` type or a nonexistent field emits `E209` (with fuzzy suggestions when close field names exist).

### 7.3 Function & Built-in Calls

Calls take either a local target (`clamp(x, 0, 10)`) or a qualified capability namespace target (`clock.now_ms()`, `rand.next()`).

- Argument count must match parameter count (`E211`).
- Each argument's static type must exactly match the corresponding parameter type (`E202`).
- Arguments are evaluated left-to-right before the call executes.

### 7.4 Operators, Precedence & Associativity

From **lowest** precedence (1) to **highest** precedence (8):

| Precedence | Operators         | Category                    | Associativity | Operand Types -> Result Type                                |
| ---------: | ----------------- | --------------------------- | ------------- | ----------------------------------------------------------- |
|          1 | `or`              | Logical OR (short-circuit)  | Left          | `bool, bool -> bool`                                        |
|          2 | `and`             | Logical AND (short-circuit) | Left          | `bool, bool -> bool`                                        |
|          3 | `==` `!=`         | Equality                    | Left          | `T, T -> bool` (`T` in `int`, `float`, `bool`, `string`)    |
|          4 | `<` `<=` `>` `>=` | Ordering                    | Left          | `T, T -> bool` (`T` in `int`, `float`)                      |
|          5 | `+` `-`           | Additive                    | Left          | `int`/`float`; `+` also supports `string, string -> string` |
|          6 | `*` `/` `%`       | Multiplicative              | Left          | `*`, `/` on `int`/`float`; `%` on `int` only                |
|          7 | `-` `not`         | Unary prefix                | Right         | `-` on `int`/`float`; `not` on `bool`                       |
|          8 | `f(...)` `x.f`    | Postfix call & field access | Left          | -                                                           |

### 7.5 Arithmetic, Logical & Comparison Semantics

- **Short-circuit logic:** `a and b` evaluates `b` only if `a` is `true`. `a or b` evaluates `b` only if `a` is `false`.
- **Integer arithmetic:** `int` operations map directly to WebAssembly `i64` two's-complement operations (`i64.add`, `i64.sub`, `i64.mul`, `i64.div_s`, `i64.rem_s`). Wrapping occurs on signed overflow for `+`, `-`, `*`; integer division or remainder by `0` (and `i64::MIN / -1`) triggers a WebAssembly runtime trap (`wasm_trap`).
- **Floating-point arithmetic:** `float` operations map directly to IEEE-754 WebAssembly `f64` instructions.
- **String operations:**
  - `a + b` allocates a new immutable UTF-8 string containing the bytes of `a` followed by `b`.
  - `a == b` and `a != b` perform byte-wise content comparison (not pointer identity).
- **Record equality:** `==` and `!=` are not defined on `data` types in v0.2 (`E202`); compare fields explicitly.

---

## 8. Statements & Control Flow

### 8.1 Bindings (`val` and `var`)

```swarmit
val pi = 3.14159          // immutable, type inferred as float
val limit: int = 100      // immutable, explicit type annotation
var total = 0             // mutable, type inferred as int
var acc: int = 1          // mutable, explicit type annotation
```

- `val` introduces an **immutable** binding. Attempting to reassign it emits `E203`.
- `var` introduces a **mutable** variable.
- If a type annotation is omitted, the type is inferred from the initializer expression. Binding a `void` expression is an error (`E202`).
- Function parameters and `for`-loop induction variables are implicitly immutable (`val`).

### 8.2 Assignment & Compound Assignment

```swarmit
x = expr
x += expr    // desugars to: x = x + expr
x -= expr    // desugars to: x = x - expr
x *= expr    // desugars to: x = x * expr
x /= expr    // desugars to: x = x / expr
```

Only `var` bindings may be assigned. Reassigning a `val`, parameter, or `for` variable emits `E203`. Assigning a value of a mismatched type emits `E202`.

### 8.3 Conditionals (`if` / `else`)

```swarmit
if x < 0 {
    return -x
} else if x == 0 {
    return 0
} else {
    return x
}
```

The condition expression must have type `bool` (`E202`). Parentheses around the condition are neither required nor idiomatic; braces `{ ... }` around branch bodies are always required.

### 8.4 Range Loops (`for ... in`)

```swarmit
for i in 0..n {      // exclusive: 0, 1, ..., n - 1
    total += i
}

for i in 1..=n {     // inclusive: 1, 2, ..., n
    acc *= i
}
```

- Both range bounds (`start` and `end`) must have type `int` (`E202`).
- `start` and `end` are evaluated once before the loop begins.
- The loop variable `i` is an immutable `int` scoped to the loop body and increments by `1` on each iteration.
- If `start >= end` (for `..`) or `start > end` (for `..=`), the loop executes zero times.

### 8.5 Conditional & Infinite Loops (`while`, `loop`)

```swarmit
while y != 0 {
    val tmp = x % y
    x = y
    y = tmp
}

loop {
    if done {
        break
    }
    step += 1
}
```

- `while` requires a `bool` condition (`E202`) evaluated before each iteration.
- `loop` repeats unconditionally until terminated by `break`, `return`, a trap, or fuel exhaustion.

### 8.6 Loop Control (`break`, `continue`)

- `break` exits the innermost enclosing `for`, `while`, or `loop`.
- `continue` advances immediately to the next iteration of the innermost enclosing loop (including incrementing the induction variable of a `for` loop).
- Using `break` or `continue` outside a loop emits `E204`.

### 8.7 Returns & Definite-Return Analysis

- `return expr` exits the current function and returns `expr` (after evaluating any `ensures` postconditions).
- `return` with no expression is valid only in `void` functions.
- Every non-`void` function must return a value along all statically reachable control-flow paths; otherwise the checker emits `E206`. An `if`/`else` statement is considered definitely returning if and only if it has an `else` branch and both branches definitely return.

### 8.8 Assertions (`assert`)

```swarmit
assert x > 0
assert x > 0, "x must be positive"
```

- The condition must have type `bool` (`E202`).
- If the condition evaluates to `false` at runtime, execution immediately traps with error kind `assertion_failed`, reporting the enclosing function/test name, the custom message (or source expression text), and the exact `file:line:col` location.

---

## 9. Capability System (`uses [...]`)

SwarmIt enforces **least-privilege capability safety** both statically at compile time and dynamically inside the WebAssembly sandbox.

### 9.1 Capability Set

| Capability | Purpose                                | Built-in Operations | Runtime Host Imports (`swarmit_rt`) |
| ---------- | -------------------------------------- | ------------------- | ---------------------------------- |
| `io`       | Standard output writing                | `print`, `println`  | `io_print`, `io_println`           |
| `clock`    | Wall-clock time queries                | `clock.now_ms`      | `clock_now_ms`                     |
| `rand`     | Pseudo-random numbers                  | `rand.next`         | `rand_i64`                         |
| `fs`       | Filesystem access _(reserved in v0.2)_ | -                   | -                                  |
| `net`      | Network access _(reserved in v0.2)_    | -                   | -                                  |

Declaring an unknown capability name in `uses [...]` emits `E104`.

### 9.2 Static Effect Propagation

Let $\text{Uses}(f) \subseteq \{\texttt{io}, \texttt{clock}, \texttt{rand}, \texttt{fs}, \texttt{net}\}$ denote the declared capability set of a function or test $f$ (empty if `uses [...]` is omitted).

1. A function with no `uses [...]` clause is **pure** ($\text{Uses}(f) = \emptyset$).
2. If function or test $f$ invokes a built-in requiring capability $c$, then $c \in \text{Uses}(f)$ must hold.
3. If function or test $f$ invokes user function $g$, then $\text{Uses}(g) \subseteq \text{Uses}(f)$ must hold.
4. Any violation emits `E301` with a hint naming the missing capability to add to `uses [...]`.

### 9.3 Contract Purity Invariant

All expressions inside `requires` and `ensures` clauses **must be pure**: calling any function or built-in with a non-empty capability set inside a contract is a compile-time error (`E302`), even if the enclosing function declares those capabilities.

### 9.4 Runtime Sandbox Enforcement

1. **Zero-import purity:** The WASM code generator emits host imports for a capability _only_ if at least one function or test in the module declares that capability. Pure modules import only `swarmit_rt.trap` (for contracts, assertions, and OOM).
2. **Explicit grants:** At runtime, the `wasmi` host denies every capability by default unless explicitly listed in `--allow` (e.g., `--allow io,clock`). Invoking an ungranted capability traps immediately with error kind `capability_denied`.

---

## 10. Executable Contracts & Inline Testing

### 10.1 Preconditions (`requires`)

```swarmit
pub def safe_div(a, b: int) -> int
    requires b != 0
{
    return a / b
}
```

- Every `requires` clause must have type `bool` (`E202`) and be pure (`E302`).
- Preconditions are evaluated in declaration order upon function entry, before the function body executes.
- If any precondition evaluates to `false`, the runtime traps with `precondition_failed` and exact source location.

### 10.2 Postconditions (`ensures` & `result`)

```swarmit
pub def abs_val(x: int) -> int
    ensures result >= 0
{
    if x < 0 { return -x }
    return x
}
```

- Every `ensures` clause must have type `bool` (`E202`) and be pure (`E302`).
- In non-`void` functions, the keyword `result` binds to the return value being produced by `return expr`. Using `result` in a `void` function's `ensures`, or anywhere outside `ensures`, emits `E205`.
- Postconditions are evaluated in declaration order immediately before control leaves the function on every `return` statement (and at implicit end-of-body for `void` functions).
- If any postcondition evaluates to `false`, the runtime traps with `postcondition_failed` and exact source location.

### 10.3 Inline Test Isolation

Each `test "name" [uses [...]] { ... }` block compiles to an exported WebAssembly function `__swarmit_test_<index>` taking no arguments and returning nothing.

When executed via `swarmit test`:

- Each test runs in its own fresh WebAssembly store, linear memory, heap pointer, and fuel budget.
- Standard output is captured per test case.
- A trap (`assertion_failed`, `precondition_failed`, `postcondition_failed`, `capability_denied`, `out_of_fuel`, `out_of_memory`, or `wasm_trap`) fails only that test case without corrupting subsequent tests.

---

## 11. Built-in Functions

### Pure Built-ins (No Capabilities Required)

| Signature                   | Description                                                                    |
| --------------------------- | ------------------------------------------------------------------------------ |
| `len(s: string) -> int`     | Returns the UTF-8 byte length of `s`                                           |
| `int(x: float) -> int`      | Truncates `x` toward zero to a 64-bit signed integer (`i64.trunc_f64_s`)       |
| `float(x: int) -> float`    | Converts `x` to a 64-bit IEEE-754 float (`f64.convert_i64_s`)                  |
| `string(x: int) -> string`  | Formats `x` in base-10 decimal (handles full `i64` range including `i64::MIN`) |
| `string(x: bool) -> string` | Returns `"true"` or `"false"`                                                  |
| `abs(x: int) -> int`        | Returns the absolute value of `x`                                              |
| `min(a, b: int) -> int`     | Returns the smaller of `a` and `b`                                             |
| `max(a, b: int) -> int`     | Returns the larger of `a` and `b`                                              |

### Capability-Gated Built-ins

| Signature               | Required Capability | Description                                                                  |
| ----------------------- | ------------------- | ---------------------------------------------------------------------------- |
| `print(s: string)`      | `io`                | Writes `s` to standard output without a trailing newline                     |
| `println(s: string)`    | `io`                | Writes `s` followed by `\n` to standard output                               |
| `clock.now_ms() -> int` | `clock`             | Returns current Unix epoch time in milliseconds                              |
| `rand.next() -> int`    | `rand`              | Returns the next signed 64-bit integer from the sandbox PRNG (`xorshift64*`) |

---

## 12. Compilation & Execution Model

- **Target:** Standard WebAssembly 1.0 binary format, validated at compile time with `wasmparser`.
- **Memory:** Single linear memory starting at `16` pages (1 MiB) with a hard cap of `256` pages (16 MiB). Heap allocations use an 8-byte-aligned bump allocator (`__swarmit_alloc`) that grows memory on demand and traps with `out_of_memory` (trap ID `0`) when the cap is exceeded.
- **Fuel metering:** Every `swarmit run` and `swarmit test` invocation assigns a deterministic instruction fuel budget (default: `10_000_000`, configurable via `--fuel`). Exhausting fuel halts execution cleanly with `out_of_fuel`.
- **CLI arguments:** `swarmit run --fn <name> [args...]` currently accepts positional CLI arguments for `int`, `float`, and `bool` parameters and pretty-prints return values of all types (`int`, `float`, `bool`, `string`, and nested `data` records).

See [docs/ABI.md](docs/ABI.md) for the exact binary layout and host ABI contract.

---

## 13. Complete Formal Grammar (EBNF)

```ebnf
program         := "module" IDENT item* EOF

item            := data_def
                 | fn_def
                 | test_def

data_def        := "pub"? "data" IDENT "{" field_group* "}"
field_group     := IDENT ("," IDENT)* ":" type ","?

fn_def          := "pub"? "def" IDENT "(" param_groups? ")" ("->" type)?
                   uses_clause? contract_clause* block
param_groups    := param_group ("," param_group)* ","?
param_group     := IDENT ("," IDENT)* ":" type

uses_clause     := "uses" "[" (IDENT ("," IDENT)* ","?)? "]"
contract_clause := ("requires" | "ensures") expr_no_struct

test_def        := "test" STRING uses_clause? block

block           := "{" stmt* "}"

stmt            := ("val" | "var") IDENT (":" type)? "=" expr
                 | IDENT ("=" | "+=" | "-=" | "*=" | "/=") expr
                 | if_stmt
                 | "for" IDENT "in" expr_no_struct (".." | "..=") expr_no_struct block
                 | "while" expr_no_struct block
                 | "loop" block
                 | "return" expr?
                 | "break"
                 | "continue"
                 | "assert" expr ("," STRING)?
                 | expr

if_stmt         := "if" expr_no_struct block ("else" (if_stmt | block))?

type            := "int" | "float" | "bool" | "string" | IDENT

expr            := or_expr
or_expr         := and_expr ( "or" and_expr )*
and_expr        := eq_expr ( "and" eq_expr )*
eq_expr         := cmp_expr ( ("==" | "!=") cmp_expr )*
cmp_expr        := add_expr ( ("<" | "<=" | ">" | ">=") add_expr )*
add_expr        := mul_expr ( ("+" | "-") mul_expr )*
mul_expr        := unary_expr ( ("*" | "/" | "%") unary_expr )*
unary_expr      := ("-" | "not") unary_expr
                 | postfix_expr

postfix_expr    := primary_expr ( "(" arg_list? ")" | "." IDENT )*
arg_list        := expr ("," expr)* ","?

primary_expr    := INT
                 | FLOAT
                 | STRING
                 | "true"
                 | "false"
                 | "result"
                 | IDENT "{" struct_fields? "}"       (* disallowed in expr_no_struct *)
                 | IDENT
                 | "(" expr ")"

struct_fields   := struct_field ("," struct_field)* ","?
struct_field    := IDENT ":" expr
```
