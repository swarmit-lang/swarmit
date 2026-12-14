pub const LLM_SPEC: &str = r#"# SwarmIt v0.2: Compact Language Reference (for LLMs)

SwarmIt is a simple, statically typed, capability-safe programming language compiled to WebAssembly (.wasm).

## File Structure
- Every file begins with: `module <name>`
- Comments start with `//`. No semicolons. Braces `{}` delimit blocks.
- Mark exported items with `pub`. `def main()` is always runnable.
- Top-level declarations:
  - `[pub] data Name { field: Type ... }`
  - `[pub] def name(a, b: Type) [-> ReturnType] [uses [...]] [requires <bool>]* [ensures <bool>]* { ... }`
  - `test "description" [uses [...]] { ... }`

## Types (No Implicit Coercions)
- `int` (64-bit signed int), `float` (64-bit float), `bool` (`true`/`false`), `string` (UTF-8 string)
- Omit `-> Type` for void functions.
- User-defined `data` records (immutable values):
  - Define: `pub data Point { x: int, y: int }` (or one field per line)
  - Construct: `Point { x: 1, y: 2 }` (all fields required)
  - Access: `p.x`

## Statements
- `val x = expr` or `val x: Type = expr` (immutable binding)
- `var x = expr` or `var x: Type = expr` (mutable variable)
- `x = expr`, `x += expr`, `x -= expr`, `x *= expr`, `x /= expr`
- `if cond { ... } else if cond { ... } else { ... }`
- `for i in start..end { ... }` (exclusive) or `for i in start..=end { ... }` (inclusive)
- `while cond { ... }` and `loop { ... }` (`break`, `continue`)
- `return expr` or `return`
- `assert cond` or `assert cond, "message"`

## Operators
- Boolean: `and`, `or`, `not`
- Equality: `==`, `!=` (`int`, `float`, `bool`, `string`)
- Ordering: `<`, `<=`, `>`, `>=` (`int`, `float`)
- Arithmetic: `+`, `-`, `*`, `/`, `%` (`%` is `int` only; `+` also concatenates `string + string`)
- Unary: `-` (`int`, `float`), `not` (`bool`)

## Capabilities (`uses [...]`)
- Functions without `uses [...]` are pure and cannot call capability-gated functions.
- Capabilities: `io`, `clock`, `rand`, `fs`, `net`
- Contracts (`requires` / `ensures`) MUST be pure.
- In `ensures`, `result` refers to the function's return value.

## Built-ins
- Pure:
  - `len(s: string) -> int`
  - `int(x: float) -> int`
  - `float(x: int) -> float`
  - `string(x: int | bool) -> string`
  - `abs(x: int) -> int`
  - `min(a, b: int) -> int`
  - `max(a, b: int) -> int`
- Capability-gated:
  - `print(s: string)` [uses: io]
  - `println(s: string)` [uses: io]
  - `clock.now_ms() -> int` [uses: clock]
  - `rand.next() -> int` [uses: rand]

## Verification Loop
1. `swarmit check file.swt --json`: type, capability, and WASM verification with structured hints
2. `swarmit test file.swt --json`: execute inline `test` blocks and `requires`/`ensures` contracts
3. `swarmit interface file.swt`: compact module signature summary
"#;
