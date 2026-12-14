use clap::{Parser, Subcommand};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use swarmit::ast::Effect;
use swarmit::diagnostic::Diagnostic;
use swarmit::interface::{extract_interface, render_interface_text};
use swarmit::runtime::{RunConfig, RunOutcome, RuntimeError, run_function, run_tests};
use swarmit::span::SourceFile;

#[derive(Parser)]
#[command(
    name = "swarmit",
    version,
    about = "SwarmIt: an AI-native, capability-safe programming language compiled to WebAssembly"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Type-check, effect-check, and verify WASM compilation of a SwarmIt file
    Check {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Run all inline test blocks in a sandboxed WASM runtime
    Test {
        file: PathBuf,
        #[arg(long)]
        json: bool,
        #[arg(long, default_value_t = 10_000_000)]
        fuel: u64,
        /// Comma-separated capabilities to grant (e.g. io,clock,rand)
        #[arg(long, value_delimiter = ',')]
        allow: Vec<String>,
    },
    /// Compile and run a SwarmIt function in the sandboxed WASM runtime
    Run {
        file: PathBuf,
        #[arg(long, default_value = "main")]
        r#fn: String,
        #[arg(long, default_value_t = 10_000_000)]
        fuel: u64,
        /// Comma-separated capabilities to grant (e.g. io,clock,rand)
        #[arg(long, value_delimiter = ',')]
        allow: Vec<String>,
        #[arg(long)]
        json: bool,
        /// Positional arguments passed to the target function
        #[arg(allow_negative_numbers = true)]
        args: Vec<String>,
    },
    /// Compile a SwarmIt file to a standalone WebAssembly (.wasm) binary
    Build {
        file: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Print a token-efficient interface summary of a SwarmIt module
    Interface {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Print the compact SwarmIt language specification prompt for LLMs
    Spec,
}

#[derive(Serialize)]
struct CheckJson<'a> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    module: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wasm_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    uses: Vec<Effect>,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Serialize)]
struct BuildJson<'a> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wasm_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module: Option<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    uses: Vec<Effect>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    diagnostics: Vec<Diagnostic>,
}

#[derive(Serialize)]
struct RunSuccessJson {
    ok: bool,
    #[serde(flatten)]
    outcome: RunOutcome,
}

#[derive(Serialize)]
struct RunErrorJson {
    ok: bool,
    error: RuntimeError,
}

pub fn run() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Spec => {
            print!("{}", swarmit::spec::LLM_SPEC);
            ExitCode::SUCCESS
        }
        Commands::Check { file, json } => cmd_check(&file, json),
        Commands::Build { file, output, json } => cmd_build(&file, output, json),
        Commands::Interface { file, json } => cmd_interface(&file, json),
        Commands::Test {
            file,
            json,
            fuel,
            allow,
        } => cmd_test(&file, json, fuel, &allow),
        Commands::Run {
            file,
            r#fn,
            fuel,
            allow,
            json,
            args,
        } => cmd_run(&file, &r#fn, fuel, &allow, json, &args),
    }
}

fn cmd_check(file: &Path, json: bool) -> ExitCode {
    let Ok(source) = load_source_or_report(file) else {
        return ExitCode::FAILURE;
    };
    match swarmit::check_and_compile(&source) {
        Ok(out) => {
            if json {
                print_json(&CheckJson {
                    ok: true,
                    module: Some(&out.checked.program.module_name),
                    wasm_bytes: Some(out.compiled.wasm.len()),
                    uses: out.compiled.used_effects.iter().copied().collect(),
                    diagnostics: Vec::new(),
                });
            } else {
                let effs: Vec<&str> = out
                    .compiled
                    .used_effects
                    .iter()
                    .map(|e| e.as_str())
                    .collect();
                let eff_note = if effs.is_empty() {
                    "pure".to_string()
                } else {
                    format!("uses [{}]", effs.join(", "))
                };
                println!(
                    "ok: module '{}' verified ({}, {} bytes WASM, {} test(s))",
                    out.checked.program.module_name,
                    eff_note,
                    out.compiled.wasm.len(),
                    out.compiled.tests.len()
                );
            }
            ExitCode::SUCCESS
        }
        Err(diags) => {
            emit_diagnostics(diags, &source, json);
            ExitCode::FAILURE
        }
    }
}

fn cmd_build(file: &Path, output: Option<PathBuf>, json: bool) -> ExitCode {
    let Ok(source) = load_source_or_report(file) else {
        return ExitCode::FAILURE;
    };
    match swarmit::check_and_compile(&source) {
        Ok(out) => {
            let out_path = output.unwrap_or_else(|| file.with_extension("wasm"));
            if let Err(e) = fs::write(&out_path, &out.compiled.wasm) {
                eprintln!("error: failed to write '{}': {e}", out_path.display());
                return ExitCode::FAILURE;
            }
            if json {
                print_json(&BuildJson {
                    ok: true,
                    output: Some(out_path.display().to_string()),
                    wasm_bytes: Some(out.compiled.wasm.len()),
                    module: Some(&out.checked.program.module_name),
                    uses: out.compiled.used_effects.iter().copied().collect(),
                    diagnostics: Vec::new(),
                });
            } else {
                println!(
                    "built '{}' ({} bytes WASM)",
                    out_path.display(),
                    out.compiled.wasm.len()
                );
            }
            ExitCode::SUCCESS
        }
        Err(diags) => {
            emit_diagnostics(diags, &source, json);
            ExitCode::FAILURE
        }
    }
}

fn cmd_interface(file: &Path, json: bool) -> ExitCode {
    let Ok(source) = load_source_or_report(file) else {
        return ExitCode::FAILURE;
    };
    match swarmit::check_source(&source) {
        Ok(checked) => {
            let iface = extract_interface(&checked, &source);
            if json {
                print_json(&iface);
            } else {
                print!("{}", render_interface_text(&iface));
            }
            ExitCode::SUCCESS
        }
        Err(diags) => {
            emit_diagnostics(diags, &source, json);
            ExitCode::FAILURE
        }
    }
}

fn cmd_test(file: &Path, json: bool, fuel: u64, allow: &[String]) -> ExitCode {
    let Ok(source) = load_source_or_report(file) else {
        return ExitCode::FAILURE;
    };
    let Ok(allowed_effects) = parse_effects_or_report(allow) else {
        return ExitCode::FAILURE;
    };
    match swarmit::check_and_compile(&source) {
        Ok(out) => {
            let cfg = RunConfig {
                fuel,
                allowed_effects,
                capture_only: true,
            };
            let suite = run_tests(&out.compiled, &cfg);
            if json {
                print_json(&suite);
            } else {
                for tc in &suite.tests {
                    if tc.passed {
                        println!("PASS  {} (fuel: {})", tc.name, tc.fuel_consumed);
                    } else {
                        println!("FAIL  {} (fuel: {})", tc.name, tc.fuel_consumed);
                        if let Some(err) = &tc.error {
                            println!("      [{}] {}", err.kind, err.message);
                        }
                    }
                }
                println!("\n{} passed, {} failed", suite.passed, suite.failed);
            }
            if suite.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(diags) => {
            emit_diagnostics(diags, &source, json);
            ExitCode::FAILURE
        }
    }
}

fn cmd_run(
    file: &Path,
    fn_name: &str,
    fuel: u64,
    allow: &[String],
    json: bool,
    args: &[String],
) -> ExitCode {
    let Ok(source) = load_source_or_report(file) else {
        return ExitCode::FAILURE;
    };
    let Ok(allowed_effects) = parse_effects_or_report(allow) else {
        return ExitCode::FAILURE;
    };
    match swarmit::check_and_compile(&source) {
        Ok(out) => {
            let cfg = RunConfig {
                fuel,
                allowed_effects,
                capture_only: json,
            };
            match run_function(&out.compiled, &out.checked, fn_name, args, &cfg) {
                Ok(outcome) => {
                    if json {
                        print_json(&RunSuccessJson { ok: true, outcome });
                    } else if let Some(val) = outcome.value {
                        println!("{val}");
                    }
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    if json {
                        print_json(&RunErrorJson { ok: false, error });
                    } else {
                        eprintln!("runtime error [{}]: {}", error.kind, error.message);
                    }
                    ExitCode::FAILURE
                }
            }
        }
        Err(diags) => {
            emit_diagnostics(diags, &source, json);
            ExitCode::FAILURE
        }
    }
}

fn load_source_or_report(path: &Path) -> Result<SourceFile, ()> {
    fs::read_to_string(path)
        .map(|text| SourceFile::new(path.display().to_string(), text))
        .map_err(|e| eprintln!("error: failed to read '{}': {e}", path.display()))
}

fn parse_effects_or_report(raw: &[String]) -> Result<BTreeSet<Effect>, ()> {
    let mut set = BTreeSet::new();
    for item in raw {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        match Effect::from_name(trimmed) {
            Some(eff) => {
                set.insert(eff);
            }
            None => {
                eprintln!(
                    "error: unknown capability '{trimmed}'; valid capabilities: {}",
                    Effect::ALL_NAMES.join(", ")
                );
                return Err(());
            }
        }
    }
    Ok(set)
}

fn emit_diagnostics(diags: Vec<Diagnostic>, source: &SourceFile, json: bool) {
    if json {
        print_json(&CheckJson {
            ok: false,
            module: None,
            wasm_bytes: None,
            uses: Vec::new(),
            diagnostics: diags,
        });
    } else {
        for d in &diags {
            eprint!("{}", d.render_human(source));
        }
    }
}

fn print_json<T: Serialize>(value: &T) {
    println!("{}", serde_json::to_string_pretty(value).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_parses_flags_after_positional_args() {
        let cli = Cli::try_parse_from([
            "swarmit",
            "run",
            "examples/hello_effects.swt",
            "--fn",
            "f",
            "3",
            "--allow",
            "io,clock",
            "--fuel",
            "50000",
            "--json",
        ])
        .expect("flags after positional arguments should parse");

        match cli.command {
            Commands::Run {
                file,
                r#fn,
                fuel,
                allow,
                json,
                args,
            } => {
                assert_eq!(file, PathBuf::from("examples/hello_effects.swt"));
                assert_eq!(r#fn, "f");
                assert_eq!(fuel, 50_000);
                assert_eq!(allow, vec!["io", "clock"]);
                assert!(json);
                assert_eq!(args, vec!["3"]);
            }
            _ => panic!("expected Run subcommand"),
        }
    }

    #[test]
    fn run_accepts_negative_numeric_args_and_rejects_unknown_flags() {
        let cli = Cli::try_parse_from([
            "swarmit",
            "run",
            "examples/math.swt",
            "--fn",
            "clamp",
            "-5",
            "-1.5",
            "10",
            "--allow",
            "io",
        ])
        .expect("negative numeric arguments should parse without '--'");

        match cli.command {
            Commands::Run { allow, args, .. } => {
                assert_eq!(allow, vec!["io"]);
                assert_eq!(args, vec!["-5", "-1.5", "10"]);
            }
            _ => panic!("expected Run subcommand"),
        }

        let escaped = Cli::try_parse_from([
            "swarmit",
            "run",
            "examples/math.swt",
            "--fn",
            "f",
            "--",
            "--literal",
        ])
        .expect("explicit '--' should escape arbitrary hyphenated args");

        match escaped.command {
            Commands::Run { args, .. } => assert_eq!(args, vec!["--literal"]),
            _ => panic!("expected Run subcommand"),
        }

        assert!(
            Cli::try_parse_from([
                "swarmit",
                "run",
                "examples/math.swt",
                "--fn",
                "clamp",
                "3",
                "--unknown-flag",
            ])
            .is_err(),
            "unknown flags after positional args must be rejected"
        );
    }
}
