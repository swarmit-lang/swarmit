use super::{Builtin, CheckContext, Checker, ResolvedCall, Type, suggest::closest_matches};
use crate::ast::*;
use crate::diagnostic::{Diagnostic, codes};
use crate::span::Span;
use std::collections::{HashMap, HashSet};

struct CallSite<'a> {
    expr_id: ExprId,
    span: Span,
    args: &'a [Expr],
    arg_types: &'a [Type],
}

impl<'a> Checker<'a> {
    pub(super) fn check_expr(&mut self, expr: &Expr, ctx: &mut CheckContext) -> Type {
        let ty = match &expr.kind {
            ExprKind::IntLit(_) => Type::I64,
            ExprKind::FloatLit(_) => Type::F64,
            ExprKind::BoolLit(_) => Type::Bool,
            ExprKind::StrLit(_) => Type::Str,
            ExprKind::ResultIdent => self.check_result_ident(expr.span, ctx),
            ExprKind::Ident(name) => self.check_ident(name, expr.span, ctx),
            ExprKind::Unary { op, expr: inner } => self.check_unary(*op, inner, expr.span, ctx),
            ExprKind::Binary { op, left, right } => {
                let lt = self.check_expr(left, ctx);
                let rt = self.check_expr(right, ctx);
                if lt == Type::Error || rt == Type::Error {
                    Type::Error
                } else {
                    self.check_binary(*op, &lt, &rt, expr.span, right.span)
                }
            }
            ExprKind::Call { callee, args } => {
                self.check_call(expr.id, callee, args, expr.span, ctx)
            }
            ExprKind::StructLit { name, fields } => {
                self.check_struct_lit(expr.id, name, fields, expr.span, ctx)
            }
            ExprKind::FieldAccess {
                target,
                field,
                field_span,
            } => self.check_field_access(expr.id, target, field, *field_span, ctx),
        };
        self.expr_types.insert(expr.id, ty.clone());
        ty
    }

    fn check_result_ident(&mut self, span: Span, ctx: &CheckContext) -> Type {
        match ctx.in_contract {
            Some(ContractKind::Ensures) => {
                if ctx.return_type == Type::Unit {
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::INVALID_RESULT_IDENT,
                        span,
                        "'result' cannot be used in 'ensures' of a void function",
                    ));
                    Type::Error
                } else {
                    ctx.return_type.clone()
                }
            }
            _ => {
                self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::INVALID_RESULT_IDENT,
                        span,
                        "'result' is only valid inside an 'ensures' postcondition",
                    )
                    .with_hint(
                        "rename the variable or move this expression into an 'ensures' clause",
                    ),
                );
                Type::Error
            }
        }
    }

    fn check_ident(&mut self, name: &str, span: Span, ctx: &CheckContext) -> Type {
        if let Some(info) = ctx.lookup(name) {
            info.ty.clone()
        } else {
            let suggestions = closest_matches(name, &ctx.all_var_names());
            let mut diag = Diagnostic::error(
                self.source,
                codes::UNDEFINED_VARIABLE,
                span,
                format!("undefined identifier '{name}'"),
            );
            if !suggestions.is_empty() {
                diag = diag.with_suggestions(suggestions);
            }
            self.diagnostics.push(diag);
            Type::Error
        }
    }

    fn check_unary(
        &mut self,
        op: UnaryOp,
        inner: &Expr,
        span: Span,
        ctx: &mut CheckContext,
    ) -> Type {
        let inner_ty = self.check_expr(inner, ctx);
        match op {
            UnaryOp::Neg => match inner_ty {
                Type::I64 | Type::F64 | Type::Error => inner_ty,
                other => {
                    let found = self.type_name(&other);
                    self.diagnostics.push(
                        Diagnostic::error(
                            self.source,
                            codes::TYPE_MISMATCH,
                            span,
                            format!("unary '-' cannot be applied to '{found}'"),
                        )
                        .with_expected_found("int or float", found),
                    );
                    Type::Error
                }
            },
            UnaryOp::Not => match inner_ty {
                Type::Bool | Type::Error => Type::Bool,
                other => {
                    self.emit_type_mismatch(inner.span, &Type::Bool, &other, "for 'not' operator");
                    Type::Error
                }
            },
        }
    }

    fn check_field_access(
        &mut self,
        expr_id: ExprId,
        target: &Expr,
        field: &str,
        field_span: Span,
        ctx: &mut CheckContext,
    ) -> Type {
        let tty = self.check_expr(target, ctx);
        match tty {
            Type::Struct(idx) => {
                let sinfo = self.structs[idx].clone();
                if let Some(fpos) = sinfo.field_index(field) {
                    self.resolved_fields.insert(expr_id, (idx, fpos));
                    sinfo.fields[fpos].1.clone()
                } else {
                    let names: Vec<String> = sinfo.fields.iter().map(|(n, _)| n.clone()).collect();
                    let suggestions = closest_matches(field, &names);
                    let mut diag = Diagnostic::error(
                        self.source,
                        codes::INVALID_FIELD_ACCESS,
                        field_span,
                        format!("data '{}' has no field '{field}'", sinfo.name),
                    );
                    if !suggestions.is_empty() {
                        diag = diag.with_suggestions(suggestions);
                    }
                    self.diagnostics.push(diag);
                    Type::Error
                }
            }
            Type::Error => Type::Error,
            other => {
                self.diagnostics.push(Diagnostic::error(
                    self.source,
                    codes::INVALID_FIELD_ACCESS,
                    field_span,
                    format!(
                        "cannot access field '{field}' on non-data type '{}'",
                        self.type_name(&other)
                    ),
                ));
                Type::Error
            }
        }
    }

    fn check_binary(
        &mut self,
        op: BinaryOp,
        lt: &Type,
        rt: &Type,
        span: Span,
        right_span: Span,
    ) -> Type {
        match op {
            BinaryOp::And | BinaryOp::Or => {
                if *lt != Type::Bool {
                    self.emit_type_mismatch(
                        span,
                        &Type::Bool,
                        lt,
                        &format!("for '{}' operator", op.as_str()),
                    );
                    return Type::Error;
                }
                if *rt != Type::Bool {
                    self.emit_type_mismatch(
                        right_span,
                        &Type::Bool,
                        rt,
                        &format!("for '{}' operator", op.as_str()),
                    );
                    return Type::Error;
                }
                Type::Bool
            }
            BinaryOp::Eq | BinaryOp::Neq => {
                if lt != rt {
                    self.emit_type_mismatch(
                        right_span,
                        lt,
                        rt,
                        &format!("for '{}' comparison", op.as_str()),
                    );
                    return Type::Error;
                }
                match lt {
                    Type::I64 | Type::F64 | Type::Bool | Type::Str => Type::Bool,
                    other => {
                        self.diagnostics.push(Diagnostic::error(
                            self.source,
                            codes::TYPE_MISMATCH,
                            span,
                            format!(
                                "operator '{}' is not supported for type '{}'",
                                op.as_str(),
                                self.type_name(other)
                            ),
                        ));
                        Type::Error
                    }
                }
            }
            BinaryOp::Lt | BinaryOp::Lte | BinaryOp::Gt | BinaryOp::Gte => {
                if lt != rt {
                    self.emit_type_mismatch(
                        right_span,
                        lt,
                        rt,
                        &format!("for '{}' comparison", op.as_str()),
                    );
                    return Type::Error;
                }
                match lt {
                    Type::I64 | Type::F64 => Type::Bool,
                    other => {
                        let found = self.type_name(other);
                        self.diagnostics.push(
                            Diagnostic::error(
                                self.source,
                                codes::TYPE_MISMATCH,
                                span,
                                format!(
                                    "ordering '{}' requires 'int' or 'float', found '{found}'",
                                    op.as_str()
                                ),
                            )
                            .with_expected_found("int or float", found),
                        );
                        Type::Error
                    }
                }
            }
            BinaryOp::Add => {
                if lt != rt {
                    self.emit_type_mismatch(right_span, lt, rt, "for '+' operator");
                    return Type::Error;
                }
                match lt {
                    Type::I64 | Type::F64 | Type::Str => lt.clone(),
                    other => {
                        self.diagnostics.push(Diagnostic::error(
                            self.source,
                            codes::TYPE_MISMATCH,
                            span,
                            format!(
                                "operator '+' is not supported for '{}'",
                                self.type_name(other)
                            ),
                        ));
                        Type::Error
                    }
                }
            }
            BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                if lt != rt {
                    self.emit_type_mismatch(
                        right_span,
                        lt,
                        rt,
                        &format!("for '{}' operator", op.as_str()),
                    );
                    return Type::Error;
                }
                match lt {
                    Type::I64 | Type::F64 => lt.clone(),
                    other => {
                        self.diagnostics.push(Diagnostic::error(
                            self.source,
                            codes::TYPE_MISMATCH,
                            span,
                            format!(
                                "operator '{}' requires 'int' or 'float', found '{}'",
                                op.as_str(),
                                self.type_name(other)
                            ),
                        ));
                        Type::Error
                    }
                }
            }
            BinaryOp::Mod => {
                if *lt != Type::I64 || *rt != Type::I64 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            self.source,
                            codes::TYPE_MISMATCH,
                            span,
                            format!(
                                "operator '%' requires 'int' operands, found '{}' and '{}'",
                                self.type_name(lt),
                                self.type_name(rt)
                            ),
                        )
                        .with_expected_found(
                            "int",
                            self.type_name(if *lt != Type::I64 { lt } else { rt }),
                        ),
                    );
                    return Type::Error;
                }
                Type::I64
            }
        }
    }

    fn check_builtin_call(
        &mut self,
        builtin: Builtin,
        full_name: &str,
        call: &CallSite<'_>,
        ctx: &CheckContext,
    ) -> Type {
        self.resolved_calls
            .insert(call.expr_id, ResolvedCall::Builtin(builtin));

        // Polymorphic `string(x)` accepts int, bool, or string
        if builtin == Builtin::CastString {
            if call.args.len() != 1 {
                self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::ARITY_MISMATCH,
                        call.span,
                        format!(
                            "built-in 'string' expects 1 argument, found {}",
                            call.args.len()
                        ),
                    )
                    .with_expected_found("1 arg", format!("{} args", call.args.len())),
                );
                return Type::Str;
            }
            match &call.arg_types[0] {
                Type::I64 | Type::Bool | Type::Str | Type::Error => return Type::Str,
                other => {
                    let found = self.type_name(other);
                    self.diagnostics.push(
                        Diagnostic::error(
                            self.source,
                            codes::TYPE_MISMATCH,
                            call.args[0].span,
                            format!("cannot convert '{found}' with 'string(...)'"),
                        )
                        .with_expected_found("int, bool, or string", found),
                    );
                    return Type::Str;
                }
            }
        }

        let sig = builtin
            .fixed_signature()
            .expect("non-polymorphic builtin must have a fixed signature");

        if call.args.len() != sig.params.len() {
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::ARITY_MISMATCH,
                    call.span,
                    format!(
                        "built-in '{full_name}' expects {} argument(s), found {}",
                        sig.params.len(),
                        call.args.len()
                    ),
                )
                .with_expected_found(
                    format!("{} args", sig.params.len()),
                    format!("{} args", call.args.len()),
                ),
            );
        } else {
            for (i, (pty, aty)) in sig.params.iter().zip(call.arg_types.iter()).enumerate() {
                if *aty != Type::Error && pty != aty {
                    self.emit_type_mismatch(
                        call.args[i].span,
                        pty,
                        aty,
                        &format!("for argument {} of '{full_name}'", i + 1),
                    );
                }
            }
        }

        if let Some(eff) = sig.required_effect {
            self.require_effect(eff, call.span, full_name, ctx);
        }

        sig.return_type
    }

    fn check_call(
        &mut self,
        expr_id: ExprId,
        callee: &CallTarget,
        args: &[Expr],
        call_span: Span,
        ctx: &mut CheckContext,
    ) -> Type {
        let arg_types: Vec<Type> = args.iter().map(|a| self.check_expr(a, ctx)).collect();
        let site = CallSite {
            expr_id,
            span: call_span,
            args,
            arg_types: &arg_types,
        };

        match callee {
            CallTarget::Local(name, target_span) => {
                if let Some(builtin) = Builtin::lookup_local(name) {
                    return self.check_builtin_call(builtin, name, &site, ctx);
                }

                let Some(&idx) = self.fn_map.get(name) else {
                    let mut fn_names: Vec<String> = self.fn_map.keys().cloned().collect();
                    fn_names.extend(Builtin::all_local_names().iter().map(|s| s.to_string()));
                    let suggestions = closest_matches(name, &fn_names);
                    let mut diag = Diagnostic::error(
                        self.source,
                        codes::UNDEFINED_FUNCTION,
                        *target_span,
                        format!("undefined function '{name}'"),
                    );
                    if !suggestions.is_empty() {
                        diag = diag.with_suggestions(suggestions);
                    }
                    self.diagnostics.push(diag);
                    return Type::Error;
                };

                self.resolved_calls
                    .insert(expr_id, ResolvedCall::UserFn(idx));

                let sig = self.functions[idx].clone();
                if args.len() != sig.params.len() {
                    self.diagnostics.push(
                        Diagnostic::error(
                            self.source,
                            codes::ARITY_MISMATCH,
                            call_span,
                            format!(
                                "function '{}' expects {} argument(s), found {}",
                                sig.name,
                                sig.params.len(),
                                args.len()
                            ),
                        )
                        .with_expected_found(
                            format!("{} args", sig.params.len()),
                            format!("{} args", args.len()),
                        ),
                    );
                } else {
                    for (i, ((pname, pty), aty)) in
                        sig.params.iter().zip(arg_types.iter()).enumerate()
                    {
                        if *pty != Type::Error && *aty != Type::Error && pty != aty {
                            self.emit_type_mismatch(
                                args[i].span,
                                pty,
                                aty,
                                &format!("for parameter '{pname}' of '{}'", sig.name),
                            );
                        }
                    }
                }

                for eff in &sig.effects {
                    self.require_effect(*eff, call_span, &sig.name, ctx);
                }

                sig.return_type
            }
            CallTarget::Qualified {
                namespace,
                member,
                span,
            } => {
                let full = format!("{namespace}.{member}");
                let Some(builtin) = Builtin::lookup_qualified(namespace, member) else {
                    let all: Vec<String> = Builtin::all_qualified_names()
                        .iter()
                        .map(|s| s.to_string())
                        .collect();
                    let suggestions = closest_matches(&full, &all);
                    let mut diag = Diagnostic::error(
                        self.source,
                        codes::UNDEFINED_FUNCTION,
                        *span,
                        format!("unknown built-in function '{full}'"),
                    );
                    if !suggestions.is_empty() {
                        diag = diag.with_suggestions(suggestions);
                    }
                    self.diagnostics.push(diag);
                    return Type::Error;
                };

                self.check_builtin_call(builtin, &full, &site, ctx)
            }
        }
    }

    fn require_effect(&mut self, eff: Effect, span: Span, callee: &str, ctx: &CheckContext) {
        if let Some(kind) = ctx.in_contract {
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::IMPURE_CONTRACT,
                    span,
                    format!(
                        "contracts must be pure; calling '{callee}' requires capability '{eff}' which is disallowed in '{}'",
                        kind.as_str()
                    ),
                )
                .with_hint("remove capability-gated calls from contract expressions"),
            );
            return;
        }

        if !ctx.allowed_effects.contains(&eff) {
            let hint = if ctx.allowed_effects.is_empty() {
                format!("add 'uses [{eff}]' to {}", ctx.owner_name)
            } else {
                let mut combined = ctx.allowed_effects.clone();
                combined.insert(eff);
                let list: Vec<&str> = combined.iter().map(|e| e.as_str()).collect();
                format!(
                    "update capabilities of {} to 'uses [{}]'",
                    ctx.owner_name,
                    list.join(", ")
                )
            };
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::CAPABILITY_UNDECLARED,
                    span,
                    format!(
                        "calling '{callee}' requires capability '{eff}', which is not declared by {}",
                        ctx.owner_name
                    ),
                )
                .with_hint(hint),
            );
        }
    }

    fn check_struct_lit(
        &mut self,
        expr_id: ExprId,
        name: &str,
        fields: &[(String, Span, Expr)],
        span: Span,
        ctx: &mut CheckContext,
    ) -> Type {
        let Some(&idx) = self.struct_map.get(name) else {
            let names: Vec<String> = self.struct_map.keys().cloned().collect();
            let suggestions = closest_matches(name, &names);
            let mut diag = Diagnostic::error(
                self.source,
                codes::UNKNOWN_TYPE,
                span,
                format!("unknown data type '{name}'"),
            );
            if !suggestions.is_empty() {
                diag = diag.with_suggestions(suggestions);
            }
            self.diagnostics.push(diag);
            return Type::Error;
        };

        self.resolved_structs.insert(expr_id, idx);

        let sinfo = self.structs[idx].clone();
        let expected_map: HashMap<&str, &Type> =
            sinfo.fields.iter().map(|(n, t)| (n.as_str(), t)).collect();
        let mut provided = HashSet::new();

        for (fname, fspan, expr) in fields {
            let val_ty = self.check_expr(expr, ctx);
            if !provided.insert(fname.as_str()) {
                self.diagnostics.push(Diagnostic::error(
                    self.source,
                    codes::INVALID_STRUCT_LITERAL,
                    *fspan,
                    format!("duplicate field '{fname}' in '{name}' literal"),
                ));
                continue;
            }
            if let Some(&expected_ty) = expected_map.get(fname.as_str()) {
                if *expected_ty != Type::Error && val_ty != Type::Error && *expected_ty != val_ty {
                    self.emit_type_mismatch(
                        expr.span,
                        expected_ty,
                        &val_ty,
                        &format!("for field '{fname}' of data '{name}'"),
                    );
                }
            } else {
                let field_names: Vec<String> =
                    sinfo.fields.iter().map(|(n, _)| n.clone()).collect();
                let suggestions = closest_matches(fname, &field_names);
                let mut diag = Diagnostic::error(
                    self.source,
                    codes::INVALID_STRUCT_LITERAL,
                    *fspan,
                    format!("data '{name}' has no field '{fname}'"),
                );
                if !suggestions.is_empty() {
                    diag = diag.with_suggestions(suggestions);
                }
                self.diagnostics.push(diag);
            }
        }

        let missing: Vec<&str> = sinfo
            .fields
            .iter()
            .filter(|(n, _)| !provided.contains(n.as_str()))
            .map(|(n, _)| n.as_str())
            .collect();
        if !missing.is_empty() {
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::INVALID_STRUCT_LITERAL,
                    span,
                    format!(
                        "missing field(s) in '{name}' literal: {}",
                        missing.join(", ")
                    ),
                )
                .with_hint(format!(
                    "provide all fields of '{name}': {}",
                    sinfo
                        .fields
                        .iter()
                        .map(|(n, t)| format!("{n}: {}", self.type_name(t)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )),
            );
        }

        Type::Struct(idx)
    }
}
