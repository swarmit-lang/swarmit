use super::{CheckContext, Checker, Type, VarInfo, suggest::closest_matches};
use crate::ast::*;
use crate::diagnostic::{Diagnostic, codes};

impl<'a> Checker<'a> {
    pub(super) fn check_block(&mut self, block: &Block, ctx: &mut CheckContext) -> bool {
        ctx.push_scope();
        let mut guaranteed_return = false;
        for stmt in &block.stmts {
            if self.check_stmt(stmt, ctx) {
                guaranteed_return = true;
            }
        }
        ctx.pop_scope();
        guaranteed_return
    }

    pub(super) fn check_stmt(&mut self, stmt: &Stmt, ctx: &mut CheckContext) -> bool {
        match &stmt.kind {
            StmtKind::VarDecl {
                mutable,
                name,
                ty,
                value,
                ..
            } => {
                let val_ty = self.check_expr(value, ctx);
                let final_ty = if let Some(annot) = ty {
                    let expected = self.resolve_type(annot);
                    if expected != Type::Error && val_ty != Type::Error && expected != val_ty {
                        self.emit_type_mismatch(value.span, &expected, &val_ty, "in binding");
                    }
                    expected
                } else {
                    if val_ty == Type::Unit {
                        self.diagnostics.push(Diagnostic::error(
                            self.source,
                            codes::TYPE_MISMATCH,
                            value.span,
                            "cannot bind a void expression to a variable",
                        ));
                    }
                    val_ty
                };
                ctx.define(
                    name.clone(),
                    VarInfo {
                        ty: final_ty,
                        mutable: *mutable,
                    },
                );
                false
            }
            StmtKind::Assign {
                name,
                name_span,
                value,
            } => {
                let val_ty = self.check_expr(value, ctx);
                if let Some(info) = ctx.lookup(name).cloned() {
                    if !info.mutable {
                        self.diagnostics.push(
                            Diagnostic::error(
                                self.source,
                                codes::IMMUTABLE_ASSIGNMENT,
                                *name_span,
                                format!("cannot assign to immutable binding '{name}'"),
                            )
                            .with_hint(format!(
                                "declare '{name}' with 'var {name} = ...' instead of 'val' to allow reassignment"
                            )),
                        );
                    }
                    if info.ty != Type::Error && val_ty != Type::Error && info.ty != val_ty {
                        self.emit_type_mismatch(
                            value.span,
                            &info.ty,
                            &val_ty,
                            &format!("in assignment to '{name}'"),
                        );
                    }
                } else {
                    let suggestions = closest_matches(name, &ctx.all_var_names());
                    let mut diag = Diagnostic::error(
                        self.source,
                        codes::UNDEFINED_VARIABLE,
                        *name_span,
                        format!("undefined variable '{name}'"),
                    );
                    if !suggestions.is_empty() {
                        diag = diag.with_suggestions(suggestions);
                    }
                    self.diagnostics.push(diag);
                }
                false
            }
            StmtKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let cty = self.check_expr(cond, ctx);
                if cty != Type::Bool && cty != Type::Error {
                    self.emit_type_mismatch(cond.span, &Type::Bool, &cty, "in 'if' condition");
                }
                let then_ret = self.check_block(then_block, ctx);
                let else_ret = match else_branch {
                    Some(ElseBranch::Block(b)) => self.check_block(b, ctx),
                    Some(ElseBranch::If(nested)) => self.check_stmt(nested, ctx),
                    None => false,
                };
                then_ret && else_ret
            }
            StmtKind::ForRange {
                var_name,
                start,
                end,
                body,
                ..
            } => {
                let st = self.check_expr(start, ctx);
                if st != Type::I64 && st != Type::Error {
                    self.emit_type_mismatch(start.span, &Type::I64, &st, "in 'for' range start");
                }
                let et = self.check_expr(end, ctx);
                if et != Type::I64 && et != Type::Error {
                    self.emit_type_mismatch(end.span, &Type::I64, &et, "in 'for' range end");
                }
                ctx.push_scope();
                ctx.define(
                    var_name.clone(),
                    VarInfo {
                        ty: Type::I64,
                        mutable: false,
                    },
                );
                ctx.loop_depth += 1;
                self.check_block(body, ctx);
                ctx.loop_depth -= 1;
                ctx.pop_scope();
                false
            }
            StmtKind::While { cond, body } => {
                let cty = self.check_expr(cond, ctx);
                if cty != Type::Bool && cty != Type::Error {
                    self.emit_type_mismatch(cond.span, &Type::Bool, &cty, "in 'while' condition");
                }
                ctx.loop_depth += 1;
                self.check_block(body, ctx);
                ctx.loop_depth -= 1;
                false
            }
            StmtKind::Loop { body } => {
                ctx.loop_depth += 1;
                self.check_block(body, ctx);
                ctx.loop_depth -= 1;
                false
            }
            StmtKind::Return(opt_expr) => {
                let expected = ctx.return_type.clone();
                match (opt_expr, &expected) {
                    (Some(expr), expected) => {
                        let actual = self.check_expr(expr, ctx);
                        if *expected != Type::Error && actual != Type::Error && *expected != actual
                        {
                            self.emit_type_mismatch(
                                expr.span,
                                expected,
                                &actual,
                                "in 'return' statement",
                            );
                        }
                    }
                    (None, Type::Unit) | (None, Type::Error) => {}
                    (None, expected) => {
                        let exp_name = self.type_name(expected);
                        self.diagnostics.push(
                            Diagnostic::error(
                                self.source,
                                codes::TYPE_MISMATCH,
                                stmt.span,
                                format!("missing return value; expected '{exp_name}'"),
                            )
                            .with_expected_found(exp_name, "void"),
                        );
                    }
                }
                true
            }
            StmtKind::Break => {
                if ctx.loop_depth == 0 {
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::INVALID_LOOP_CONTROL,
                        stmt.span,
                        "'break' can only be used inside a loop",
                    ));
                }
                false
            }
            StmtKind::Continue => {
                if ctx.loop_depth == 0 {
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::INVALID_LOOP_CONTROL,
                        stmt.span,
                        "'continue' can only be used inside a loop",
                    ));
                }
                false
            }
            StmtKind::Assert { cond, .. } => {
                let cty = self.check_expr(cond, ctx);
                if cty != Type::Bool && cty != Type::Error {
                    self.emit_type_mismatch(cond.span, &Type::Bool, &cty, "in 'assert' condition");
                }
                false
            }
            StmtKind::Expr(expr) => {
                self.check_expr(expr, ctx);
                false
            }
        }
    }
}
