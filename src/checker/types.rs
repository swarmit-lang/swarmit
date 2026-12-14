use super::Builtin;
use crate::ast::{Effect, ExprId, Program};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    I64,
    F64,
    Bool,
    Str,
    Unit,
    Struct(usize),
    Error,
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub name: String,
    pub exported: bool,
    pub fields: Vec<(String, Type)>,
}

impl StructInfo {
    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|(n, _)| n == name)
    }
}

#[derive(Debug, Clone)]
pub struct FnSig {
    pub name: String,
    pub exported: bool,
    pub params: Vec<(String, Type)>,
    pub return_type: Type,
    pub effects: BTreeSet<Effect>,
}

/// Resolution produced by semantic analysis for every call expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedCall {
    UserFn(usize),
    Builtin(Builtin),
}

/// Output of semantic analysis: AST paired with resolved symbol tables,
/// expression types, call/struct/field resolutions, and aggregated module effects.
#[derive(Debug, Clone)]
pub struct CheckedProgram {
    pub program: Program,
    pub structs: Vec<StructInfo>,
    pub struct_map: HashMap<String, usize>,
    pub functions: Vec<FnSig>,
    pub fn_map: HashMap<String, usize>,
    pub expr_types: HashMap<ExprId, Type>,
    pub resolved_calls: HashMap<ExprId, ResolvedCall>,
    pub resolved_structs: HashMap<ExprId, usize>,
    pub resolved_fields: HashMap<ExprId, (usize, usize)>,
    pub used_effects: BTreeSet<Effect>,
}

impl CheckedProgram {
    pub fn type_name(&self, ty: &Type) -> String {
        format_type_name(ty, &self.structs)
    }
}

pub(crate) fn format_type_name(ty: &Type, structs: &[StructInfo]) -> String {
    match ty {
        Type::I64 => "int".into(),
        Type::F64 => "float".into(),
        Type::Bool => "bool".into(),
        Type::Str => "string".into(),
        Type::Unit => "void".into(),
        Type::Struct(idx) => structs[*idx].name.clone(),
        Type::Error => "<error>".into(),
    }
}
