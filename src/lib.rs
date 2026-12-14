pub mod abi;
pub mod ast;
pub mod checker;
pub mod codegen;
pub mod diagnostic;
pub mod interface;
pub mod lexer;
pub mod parser;
pub mod runtime;
pub mod span;
pub mod spec;

use crate::ast::Program;
use crate::checker::CheckedProgram;
use crate::codegen::CompiledModule;
use crate::diagnostic::{Diagnostic, codes};
use crate::span::SourceFile;

pub struct CompileOutput {
    pub checked: CheckedProgram,
    pub compiled: CompiledModule,
}

/// Lexes and parses a SwarmIt source file into an AST.
pub fn parse_source(source: &SourceFile) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lexer::lex(source)?;
    parser::parse(source, &tokens)
}

/// Lexes, parses, and performs type and capability checking on a SwarmIt source file.
pub fn check_source(source: &SourceFile) -> Result<CheckedProgram, Vec<Diagnostic>> {
    let program = parse_source(source)?;
    checker::check(source, program)
}

/// Runs the full SwarmIt compiler pipeline (lex -> parse -> check -> WASM codegen & validation).
pub fn check_and_compile(source: &SourceFile) -> Result<CompileOutput, Vec<Diagnostic>> {
    let checked = check_source(source)?;
    let compiled = codegen::compile(&checked, source).map_err(|msg| {
        vec![Diagnostic::error(
            source,
            codes::INTERNAL_CODEGEN,
            span::Span::new(0, 0),
            msg,
        )]
    })?;
    Ok(CompileOutput { checked, compiled })
}
