use std::collections::BTreeSet;
use swarmit::ast::Effect;
use swarmit::interface::{extract_interface, render_interface_text};
use swarmit::runtime::{RunConfig, run_function, run_tests};
use swarmit::span::SourceFile;

fn compile_ok(src: &str) -> swarmit::CompileOutput {
    let sf = SourceFile::new("test.swt", src);
    swarmit::check_and_compile(&sf).unwrap_or_else(|diags| {
        let rendered: Vec<String> = diags.iter().map(|d| d.render_human(&sf)).collect();
        panic!(
            "expected compilation to succeed, got errors:\n{}",
            rendered.join("\n")
        );
    })
}

fn compile_err(src: &str) -> Vec<swarmit::diagnostic::Diagnostic> {
    let sf = SourceFile::new("test.swt", src);
    match swarmit::check_and_compile(&sf) {
        Ok(_) => panic!("expected compilation to fail, but it succeeded"),
        Err(diags) => diags,
    }
}

#[test]
fn pure_math_loops_and_recursion() {
    let out = compile_ok(
        r#"
module algos

pub def fib(n: int) -> int
    requires n >= 0
    ensures result >= 0
{
    if n <= 1 {
        return n
    }
    return fib(n - 1) + fib(n - 2)
}

pub def sum_odds(limit: int) -> int {
    var total = 0
    for i in 1..=limit {
        if i % 2 == 0 {
            continue
        }
        total += i
    }
    return total
}

pub def count_up(limit: int) -> int {
    var i = 0
    loop {
        if i >= limit {
            break
        }
        i += 1
    }
    return i
}

pub def exclusive_sum(n: int) -> int {
    var s = 0
    for i in 0..n {
        s += i
    }
    return s
}

test "fib, range loops, and loop control flow" {
    assert fib(10) == 55
    assert sum_odds(10) == 25
    assert count_up(7) == 7
    assert exclusive_sum(5) == 10
}
"#,
    );

    assert!(out.compiled.used_effects.is_empty());
    let suite = run_tests(&out.compiled, &RunConfig::default());
    assert!(suite.ok, "tests failed: {suite:?}");
    assert_eq!(suite.passed, 1);

    let res = run_function(
        &out.compiled,
        &out.checked,
        "fib",
        &["12".into()],
        &RunConfig::default(),
    )
    .unwrap();
    assert_eq!(res.value.as_deref(), Some("144"));
}

#[test]
fn strings_data_and_conversions_in_wasm() {
    let out = compile_ok(
        r#"
module data_mod

pub data User {
    name: string
    score: int
    active: bool
}

pub def make_user(score: int) -> User {
    return User {
        name: "agent-" + string(score),
        score: score,
        active: score > 0,
    }
}

test "strings, data records, and explicit conversions" {
    val u = make_user(-7)
    assert u.name == "agent--7"
    assert u.score == -7
    assert not u.active
    assert len(u.name) == 8
    assert string(0) == "0"
    assert string(-9223372036854775807 - 1) == "-9223372036854775808"
    assert string(true) == "true"
    assert string(false) == "false"
    assert int(float(42) + 0.9) == 42
    assert min(3, 9) == 3
    assert max(3, 9) == 9
    assert abs(-12) == 12
}
"#,
    );

    let suite = run_tests(&out.compiled, &RunConfig::default());
    assert!(suite.ok, "tests failed: {suite:?}");

    let res = run_function(
        &out.compiled,
        &out.checked,
        "make_user",
        &["42".into()],
        &RunConfig::default(),
    )
    .unwrap();
    assert_eq!(
        res.value.as_deref(),
        Some("User { name: \"agent-42\", score: 42, active: true }")
    );
}

#[test]
fn contract_precondition_and_postcondition_traps() {
    let out = compile_ok(
        r#"
module contracts

pub def safe_div(a, b: int) -> int
    requires b != 0
{
    return a / b
}

pub def broken_abs(x: int) -> int
    ensures result >= 0
{
    return x
}
"#,
    );

    let err_pre = run_function(
        &out.compiled,
        &out.checked,
        "safe_div",
        &["10".into(), "0".into()],
        &RunConfig::default(),
    )
    .unwrap_err();
    assert_eq!(err_pre.kind, "precondition_failed");
    assert!(err_pre.message.contains("requires b != 0"));

    let err_post = run_function(
        &out.compiled,
        &out.checked,
        "broken_abs",
        &["-5".into()],
        &RunConfig::default(),
    )
    .unwrap_err();
    assert_eq!(err_post.kind, "postcondition_failed");
    assert!(err_post.message.contains("ensures result >= 0"));
}

#[test]
fn postconditions_use_parameters_when_the_body_shadows_them() {
    let out = compile_ok(
        r#"
module contracts

pub def preserve(x, offset: int) -> int
    ensures result == x
{
    val x = x - offset
    if offset == 2 {
        return x + 2
    }
    return x
}
"#,
    );

    let config = RunConfig::default();
    let result = run_function(
        &out.compiled,
        &out.checked,
        "preserve",
        &["42".into(), "2".into()],
        &config,
    )
    .unwrap();
    assert_eq!(result.value.as_deref(), Some("42"));

    let error = run_function(
        &out.compiled,
        &out.checked,
        "preserve",
        &["42".into(), "1".into()],
        &config,
    )
    .unwrap_err();
    assert_eq!(error.kind, "postcondition_failed");
    assert!(error.message.contains("ensures result == x"));
}

#[test]
fn static_capability_checking_and_contract_purity() {
    let diags = compile_err(
        r#"
module cap

def sneaky() {
    println("nope")
}
"#,
    );
    assert!(diags.iter().any(|d| d.code == "E301"));
    assert!(diags[0].hint.as_deref().unwrap_or("").contains("uses [io]"));

    let diags2 = compile_err(
        r#"
module cap2

def bad_contract(x: int) -> int
    uses [clock]
    requires clock.now_ms() > 0
{
    return x
}
"#,
    );
    assert!(diags2.iter().any(|d| d.code == "E302"));
}

#[test]
fn runtime_capability_sandbox_and_fuel_metering() {
    let out = compile_ok(
        r#"
module sandbox

pub def greet() uses [io] {
    println("hi")
}

pub def spin() {
    loop {
    }
}
"#,
    );

    let denied = run_function(
        &out.compiled,
        &out.checked,
        "greet",
        &[],
        &RunConfig {
            fuel: 1_000_000,
            allowed_effects: BTreeSet::new(),
            capture_only: true,
        },
    )
    .unwrap_err();
    assert_eq!(denied.kind, "capability_denied");

    let mut allowed = BTreeSet::new();
    allowed.insert(Effect::Io);
    let ok = run_function(
        &out.compiled,
        &out.checked,
        "greet",
        &[],
        &RunConfig {
            fuel: 1_000_000,
            allowed_effects: allowed,
            capture_only: true,
        },
    )
    .unwrap();
    assert_eq!(ok.stdout, "hi\n");

    let oom_fuel = run_function(
        &out.compiled,
        &out.checked,
        "spin",
        &[],
        &RunConfig {
            fuel: 5_000,
            allowed_effects: BTreeSet::new(),
            capture_only: true,
        },
    )
    .unwrap_err();
    assert_eq!(oom_fuel.kind, "out_of_fuel");
}

#[test]
fn llm_first_diagnostics_immutability_and_interface_extraction() {
    // Helpful hints for &&, !, and ;
    let diags = compile_err(
        r#"
module bad
def f(a, b: bool) -> bool {
    return a && !b;
}
"#,
    );
    assert!(
        diags
            .iter()
            .any(|d| d.code == "E005" && d.hint.as_deref().unwrap_or("").contains("and"))
    );
    assert!(
        diags
            .iter()
            .any(|d| d.code == "E005" && d.hint.as_deref().unwrap_or("").contains("not"))
    );
    assert!(diags.iter().any(|d| d.code == "E002"));

    // Val immutability check + fuzzy typo suggestion
    let diags2 = compile_err(
        r#"
module bad2
def f(count: int) -> float {
    val limit = 10
    limit = 20
    val x: float = cont
    return x
}
"#,
    );
    assert!(diags2.iter().any(|d| d.code == "E203"));
    assert!(
        diags2
            .iter()
            .any(|d| d.suggestions.contains(&"count".to_string()))
    );

    // Compact interface extraction
    let sf = SourceFile::new(
        "iface.swt",
        r#"
module iface

pub data Vec2 {
    x, y: float
}

pub def scale(v: Vec2, k: float) -> Vec2
    requires k >= 0.0
{
    return Vec2 { x: v.x * k, y: v.y * k }
}
"#,
    );
    let out = swarmit::check_and_compile(&sf).unwrap();
    let iface = extract_interface(&out.checked, &sf);
    let text = render_interface_text(&iface);
    assert!(text.contains("pub data Vec2 { x: float, y: float }"));
    assert!(text.contains("pub def scale(v: Vec2, k: float) -> Vec2"));
    assert!(text.contains("requires k >= 0.0"));
}
