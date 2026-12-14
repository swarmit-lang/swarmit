mod host;
mod value;

use crate::abi;
use crate::ast::Effect;
use crate::checker::CheckedProgram;
use crate::codegen::{CompiledModule, TrapInfo};
use host::Sandbox;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fmt;

#[derive(Debug, Clone)]
pub struct RunConfig {
    pub fuel: u64,
    pub allowed_effects: BTreeSet<Effect>,
    pub capture_only: bool,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            fuel: 10_000_000,
            allowed_effects: BTreeSet::new(),
            capture_only: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RunOutcome {
    pub value: Option<String>,
    pub return_type: String,
    pub stdout: String,
    pub fuel_consumed: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeError {
    pub kind: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trap: Option<Box<TrapInfo>>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stdout: String,
}

impl RuntimeError {
    pub(crate) fn new(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
            trap: None,
            stdout: String::new(),
        }
    }

    pub(crate) fn with_stdout(mut self, stdout: String) -> Self {
        self.stdout = stdout;
        self
    }

    pub(crate) fn with_trap(mut self, trap: TrapInfo) -> Self {
        self.trap = Some(Box::new(trap));
        self
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.kind, self.message)
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug, Clone, Serialize)]
pub struct TestCaseResult {
    pub name: String,
    pub passed: bool,
    pub fuel_consumed: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stdout: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RuntimeError>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestSuiteResult {
    pub ok: bool,
    pub passed: usize,
    pub failed: usize,
    pub tests: Vec<TestCaseResult>,
}

pub fn run_function(
    compiled: &CompiledModule,
    checked: &CheckedProgram,
    fn_name: &str,
    raw_args: &[String],
    config: &RunConfig,
) -> Result<RunOutcome, RuntimeError> {
    let Some(&fn_idx) = checked.fn_map.get(fn_name) else {
        return Err(RuntimeError::new(
            "invalid_target",
            format!(
                "function '{fn_name}' does not exist in module '{}'",
                checked.program.module_name
            ),
        ));
    };
    let sig = &checked.functions[fn_idx];
    if !sig.exported && sig.name != "main" {
        return Err(RuntimeError::new(
            "invalid_target",
            format!("function '{fn_name}' is not public; mark it with 'pub def {fn_name}'"),
        ));
    }

    let wasm_args = value::parse_cli_args(sig, raw_args, checked)?;
    let sandbox = Sandbox::new(compiled)?;
    let (mut store, instance) = sandbox.instantiate(compiled, config, config.capture_only)?;

    let func = instance.get_func(&store, fn_name).ok_or_else(|| {
        RuntimeError::new(
            "invalid_target",
            format!("exported WASM function '{fn_name}' not found"),
        )
    })?;

    let mut results = value::default_result_slots(&sig.return_type);
    if let Err(err) = func.call(&mut store, &wasm_args, &mut results) {
        return Err(host::classify_error(err, &store, compiled));
    }

    let fuel_consumed = config.fuel.saturating_sub(store.get_fuel().unwrap_or(0));
    let stdout = store.data().stdout().to_string();

    let formatted_value = if results.is_empty() {
        None
    } else {
        let mem = instance
            .get_memory(&store, abi::EXPORT_MEMORY)
            .ok_or_else(|| {
                RuntimeError::new("runtime_error", "missing exported memory")
                    .with_stdout(stdout.clone())
            })?;
        let text =
            value::format_swarmit_value(&sig.return_type, &results[0], &mem, &store, checked)
                .map_err(|m| RuntimeError::new("runtime_error", m).with_stdout(stdout.clone()))?;
        Some(text)
    };

    Ok(RunOutcome {
        value: formatted_value,
        return_type: checked.type_name(&sig.return_type),
        stdout,
        fuel_consumed,
    })
}

pub fn run_tests(compiled: &CompiledModule, config: &RunConfig) -> TestSuiteResult {
    let sandbox = match Sandbox::new(compiled) {
        Ok(s) => s,
        Err(err) => {
            return TestSuiteResult {
                ok: false,
                passed: 0,
                failed: compiled.tests.len().max(1),
                tests: vec![TestCaseResult {
                    name: "<setup>".into(),
                    passed: false,
                    fuel_consumed: 0,
                    stdout: String::new(),
                    error: Some(err),
                }],
            };
        }
    };

    let mut results = Vec::with_capacity(compiled.tests.len());
    let mut passed = 0;
    let mut failed = 0;

    for test in &compiled.tests {
        let (mut store, outcome) = match sandbox.instantiate(compiled, config, true) {
            Ok((mut store, inst)) => {
                let res = inst
                    .get_typed_func::<(), ()>(&store, &test.wasm_export)
                    .and_then(|func| func.call(&mut store, ()));
                let mapped = res.map_err(|err| host::classify_error(err, &store, compiled));
                (store, mapped)
            }
            Err(err) => {
                failed += 1;
                results.push(TestCaseResult {
                    name: test.name.clone(),
                    passed: false,
                    fuel_consumed: 0,
                    stdout: err.stdout.clone(),
                    error: Some(err),
                });
                continue;
            }
        };

        let fuel_consumed = config.fuel.saturating_sub(store.get_fuel().unwrap_or(0));
        let stdout = store.data_mut().take_stdout();

        match outcome {
            Ok(()) => {
                passed += 1;
                results.push(TestCaseResult {
                    name: test.name.clone(),
                    passed: true,
                    fuel_consumed,
                    stdout,
                    error: None,
                });
            }
            Err(err) => {
                failed += 1;
                results.push(TestCaseResult {
                    name: test.name.clone(),
                    passed: false,
                    fuel_consumed,
                    stdout,
                    error: Some(err),
                });
            }
        }
    }

    TestSuiteResult {
        ok: failed == 0,
        passed,
        failed,
        tests: results,
    }
}
