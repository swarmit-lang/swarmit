mod builtins;
mod expr;
mod stmt;
mod suggest;
mod types;

pub use builtins::Builtin;
pub use types::{CheckedProgram, FnSig, ResolvedCall, StructInfo, Type};

use crate::ast::*;
use crate::diagnostic::{Diagnostic, codes};
use crate::span::{SourceFile, Span};
use std::collections::{BTreeSet, HashMap, HashSet};
use suggest::closest_matches;
use types::format_type_name;

pub fn check(source: &SourceFile, program: Program) -> Result<CheckedProgram, Vec<Diagnostic>> {
    let mut checker = Checker {
        source,
        structs: Vec::new(),
        struct_map: HashMap::new(),
        functions: Vec::new(),
        fn_map: HashMap::new(),
        expr_types: HashMap::new(),
        resolved_calls: HashMap::new(),
        resolved_structs: HashMap::new(),
        resolved_fields: HashMap::new(),
        used_effects: BTreeSet::new(),
        diagnostics: Vec::new(),
    };

    checker.collect_structs(&program);
    checker.collect_functions(&program);

    for (idx, f) in program.functions.iter().enumerate() {
        checker.check_function(idx, f);
    }
    for t in &program.tests {
        checker.check_test(t);
    }

    if checker.diagnostics.is_empty() {
        Ok(CheckedProgram {
            program,
            structs: checker.structs,
            struct_map: checker.struct_map,
            functions: checker.functions,
            fn_map: checker.fn_map,
            expr_types: checker.expr_types,
            resolved_calls: checker.resolved_calls,
            resolved_structs: checker.resolved_structs,
            resolved_fields: checker.resolved_fields,
            used_effects: checker.used_effects,
        })
    } else {
        Err(checker.diagnostics)
    }
}

#[derive(Debug, Clone)]
pub(super) struct VarInfo {
    pub(super) ty: Type,
    pub(super) mutable: bool,
}

pub(super) struct CheckContext {
    pub(super) owner_name: String,
    pub(super) return_type: Type,
    pub(super) allowed_effects: BTreeSet<Effect>,
    pub(super) in_contract: Option<ContractKind>,
    pub(super) loop_depth: usize,
    scopes: Vec<HashMap<String, VarInfo>>,
}

impl CheckContext {
    fn new(owner_name: String, return_type: Type, allowed_effects: BTreeSet<Effect>) -> Self {
        Self {
            owner_name,
            return_type,
            allowed_effects,
            in_contract: None,
            loop_depth: 0,
            scopes: vec![HashMap::new()],
        }
    }

    pub(super) fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    pub(super) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(super) fn define(&mut self, name: String, info: VarInfo) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, info);
        }
    }

    pub(super) fn lookup(&self, name: &str) -> Option<&VarInfo> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.get(name) {
                return Some(info);
            }
        }
        None
    }

    pub(super) fn all_var_names(&self) -> Vec<String> {
        self.scopes.iter().flat_map(|s| s.keys().cloned()).collect()
    }
}

pub(super) struct Checker<'a> {
    pub(super) source: &'a SourceFile,
    pub(super) structs: Vec<StructInfo>,
    pub(super) struct_map: HashMap<String, usize>,
    pub(super) functions: Vec<FnSig>,
    pub(super) fn_map: HashMap<String, usize>,
    pub(super) expr_types: HashMap<ExprId, Type>,
    pub(super) resolved_calls: HashMap<ExprId, ResolvedCall>,
    pub(super) resolved_structs: HashMap<ExprId, usize>,
    pub(super) resolved_fields: HashMap<ExprId, (usize, usize)>,
    used_effects: BTreeSet<Effect>,
    pub(super) diagnostics: Vec<Diagnostic>,
}

impl<'a> Checker<'a> {
    pub(super) fn type_name(&self, ty: &Type) -> String {
        format_type_name(ty, &self.structs)
    }

    pub(super) fn resolve_type(&mut self, ty: &TypeExpr) -> Type {
        match ty.name.as_str() {
            "int" => Type::I64,
            "float" => Type::F64,
            "bool" => Type::Bool,
            "string" => Type::Str,
            "unit" => Type::Unit,
            other => {
                if let Some(&idx) = self.struct_map.get(other) {
                    Type::Struct(idx)
                } else {
                    let mut candidates: Vec<String> =
                        vec!["int".into(), "float".into(), "bool".into(), "string".into()];
                    candidates.extend(self.struct_map.keys().cloned());
                    let suggestions = closest_matches(other, &candidates);
                    let mut diag = Diagnostic::error(
                        self.source,
                        codes::UNKNOWN_TYPE,
                        ty.span,
                        format!("unknown type '{other}'"),
                    );
                    if let Some(hint) = canonical_type_hint(other) {
                        diag = diag.with_hint(hint);
                    }
                    if !suggestions.is_empty() {
                        diag = diag.with_suggestions(suggestions);
                    }
                    self.diagnostics.push(diag);
                    Type::Error
                }
            }
        }
    }

    fn collect_structs(&mut self, program: &Program) {
        for s in &program.structs {
            if self.struct_map.contains_key(&s.name) {
                self.diagnostics.push(Diagnostic::error(
                    self.source,
                    codes::DUPLICATE_DEFINITION,
                    s.span,
                    format!("duplicate data definition '{}'", s.name),
                ));
                continue;
            }
            let idx = self.structs.len();
            self.struct_map.insert(s.name.clone(), idx);
            self.structs.push(StructInfo {
                name: s.name.clone(),
                exported: s.exported,
                fields: Vec::new(),
            });
        }

        for s in &program.structs {
            let Some(&idx) = self.struct_map.get(&s.name) else {
                continue;
            };
            let mut seen = HashSet::new();
            let mut resolved_fields = Vec::new();
            for f in &s.fields {
                if !seen.insert(f.name.clone()) {
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::DUPLICATE_DEFINITION,
                        f.span,
                        format!("duplicate field '{}' in data '{}'", f.name, s.name),
                    ));
                    continue;
                }
                let ty = self.resolve_type(&f.ty);
                if ty == Type::Unit {
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::TYPE_MISMATCH,
                        f.ty.span,
                        "data field cannot be void",
                    ));
                }
                resolved_fields.push((f.name.clone(), ty));
            }
            self.structs[idx].fields = resolved_fields;
        }
    }

    fn collect_functions(&mut self, program: &Program) {
        for f in &program.functions {
            if self.fn_map.contains_key(&f.name) {
                self.diagnostics.push(Diagnostic::error(
                    self.source,
                    codes::DUPLICATE_DEFINITION,
                    f.span,
                    format!("duplicate function definition '{}'", f.name),
                ));
                continue;
            }
            let mut seen_params = HashSet::new();
            let mut params = Vec::new();
            for p in &f.params {
                if !seen_params.insert(p.name.clone()) {
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::DUPLICATE_DEFINITION,
                        p.span,
                        format!("duplicate parameter '{}' in function '{}'", p.name, f.name),
                    ));
                }
                let ty = self.resolve_type(&p.ty);
                params.push((p.name.clone(), ty));
            }
            let return_type = self.resolve_type(&f.return_type);
            let effects: BTreeSet<Effect> = f.effects.iter().map(|(e, _)| *e).collect();
            self.used_effects.extend(effects.iter().copied());
            let idx = self.functions.len();
            self.fn_map.insert(f.name.clone(), idx);
            self.functions.push(FnSig {
                name: f.name.clone(),
                exported: f.exported,
                params,
                return_type,
                effects,
            });
        }
    }

    fn check_function(&mut self, fn_idx: usize, f: &FnDef) {
        let sig = self.functions[fn_idx].clone();
        let mut ctx = CheckContext::new(
            sig.name.clone(),
            sig.return_type.clone(),
            sig.effects.clone(),
        );
        for (pname, pty) in &sig.params {
            ctx.define(
                pname.clone(),
                VarInfo {
                    ty: pty.clone(),
                    mutable: false,
                },
            );
        }

        for contract in &f.contracts {
            ctx.in_contract = Some(contract.kind);
            let ty = self.check_expr(&contract.expr, &mut ctx);
            if ty != Type::Bool && ty != Type::Error {
                self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::TYPE_MISMATCH,
                        contract.expr.span,
                        format!(
                            "'{}' contract expression must evaluate to 'bool'",
                            contract.kind.as_str()
                        ),
                    )
                    .with_expected_found("bool", self.type_name(&ty)),
                );
            }
            ctx.in_contract = None;
        }

        let returns_on_all_paths = self.check_block(&f.body, &mut ctx);
        if sig.return_type != Type::Unit && sig.return_type != Type::Error && !returns_on_all_paths
        {
            let ret_name = self.type_name(&sig.return_type);
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::MISSING_RETURN,
                    f.span,
                    format!(
                        "function '{}' returns '{ret_name}' but not all code paths return a value",
                        sig.name
                    ),
                )
                .with_hint(format!(
                    "ensure every branch ends with 'return <{ret_name}>'"
                )),
            );
        }
    }

    fn check_test(&mut self, t: &TestDef) {
        let effects: BTreeSet<Effect> = t.effects.iter().map(|(e, _)| *e).collect();
        self.used_effects.extend(effects.iter().copied());
        let mut ctx = CheckContext::new(format!("test \"{}\"", t.name), Type::Unit, effects);
        self.check_block(&t.body, &mut ctx);
    }

    pub(super) fn emit_type_mismatch(
        &mut self,
        span: Span,
        expected: &Type,
        found: &Type,
        context: &str,
    ) {
        let exp_name = self.type_name(expected);
        let fnd_name = self.type_name(found);
        let mut diag = Diagnostic::error(
            self.source,
            codes::TYPE_MISMATCH,
            span,
            format!("type mismatch {context}: expected '{exp_name}', found '{fnd_name}'"),
        )
        .with_expected_found(exp_name, fnd_name);

        let hint = match (expected, found) {
            (Type::F64, Type::I64) => Some("convert explicitly with 'float(...)'"),
            (Type::I64, Type::F64) => Some("convert explicitly with 'int(...)'"),
            (Type::Str, Type::I64) | (Type::Str, Type::Bool) => {
                Some("convert explicitly with 'string(...)'")
            }
            _ => None,
        };
        if let Some(h) = hint {
            diag = diag.with_hint(h);
        }
        self.diagnostics.push(diag);
    }
}

fn canonical_type_hint(name: &str) -> Option<&'static str> {
    match name {
        "i64" | "i32" | "int64" | "usize" => Some("SwarmIt's canonical integer type is 'int'"),
        "f64" | "f32" | "float64" | "double" => Some("SwarmIt's canonical float type is 'float'"),
        "str" | "String" => Some("SwarmIt's canonical string type is 'string'"),
        "void" => Some("omit '-> Type' for void functions"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn populates_typed_resolutions_and_module_effects() {
        let sf = SourceFile::new(
            "res.swt",
            r#"
module res
data Pair { a: int, b: int }
def helper(p: Pair) -> int {
    return p.a + abs(p.b)
}
pub def main() uses [io] {
    val p = Pair { a: 1, b: -2 }
    println(string(helper(p)))
}
"#,
        );
        let checked = crate::check_source(&sf).unwrap();
        assert_eq!(checked.used_effects, BTreeSet::from([Effect::Io]));
        assert_eq!(checked.resolved_structs.len(), 1);
        assert_eq!(checked.resolved_fields.len(), 2);
        // Calls: abs, helper, string, println
        assert_eq!(checked.resolved_calls.len(), 4);
        assert!(
            checked
                .resolved_calls
                .values()
                .any(|c| *c == ResolvedCall::UserFn(0))
        );
        assert!(
            checked
                .resolved_calls
                .values()
                .any(|c| *c == ResolvedCall::Builtin(Builtin::Abs))
        );
    }
}
