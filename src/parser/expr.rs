use super::Parser;
use crate::ast::*;
use crate::diagnostic::{Diagnostic, codes};
use crate::lexer::TokenKind;

/// Maps an infix operator token to its AST operator and left-associative binding power.
fn infix_op(kind: &TokenKind) -> Option<(BinaryOp, u8)> {
    match kind {
        TokenKind::Or => Some((BinaryOp::Or, 1)),
        TokenKind::And => Some((BinaryOp::And, 2)),
        TokenKind::EqEq => Some((BinaryOp::Eq, 3)),
        TokenKind::BangEq => Some((BinaryOp::Neq, 3)),
        TokenKind::Lt => Some((BinaryOp::Lt, 4)),
        TokenKind::LtEq => Some((BinaryOp::Lte, 4)),
        TokenKind::Gt => Some((BinaryOp::Gt, 4)),
        TokenKind::GtEq => Some((BinaryOp::Gte, 4)),
        TokenKind::Plus => Some((BinaryOp::Add, 5)),
        TokenKind::Minus => Some((BinaryOp::Sub, 5)),
        TokenKind::Star => Some((BinaryOp::Mul, 6)),
        TokenKind::Slash => Some((BinaryOp::Div, 6)),
        TokenKind::Percent => Some((BinaryOp::Mod, 6)),
        _ => None,
    }
}

impl<'a> Parser<'a> {
    pub(super) fn parse_expr_opts(&mut self, allow_struct_lit: bool) -> Option<Expr> {
        self.parse_binary_prec(1, allow_struct_lit)
    }

    /// Precedence-climbing parser for all left-associative binary operators.
    fn parse_binary_prec(&mut self, min_prec: u8, allow_struct_lit: bool) -> Option<Expr> {
        let mut left = self.parse_unary(allow_struct_lit)?;
        while let Some((op, prec)) = infix_op(&self.peek().kind) {
            if prec < min_prec {
                break;
            }
            self.advance();
            let right = self.parse_binary_prec(prec + 1, allow_struct_lit)?;
            let span = left.span.merge(right.span);
            left = self.make_expr(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
        Some(left)
    }

    fn parse_unary(&mut self, allow_struct_lit: bool) -> Option<Expr> {
        let op = match self.peek().kind {
            TokenKind::Minus => Some(UnaryOp::Neg),
            TokenKind::Not => Some(UnaryOp::Not),
            _ => None,
        };
        if let Some(op) = op {
            let tok = self.advance();
            let expr = self.parse_unary(allow_struct_lit)?;
            let span = tok.span.merge(expr.span);
            Some(self.make_expr(
                ExprKind::Unary {
                    op,
                    expr: Box::new(expr),
                },
                span,
            ))
        } else {
            self.parse_postfix(allow_struct_lit)
        }
    }

    fn parse_postfix(&mut self, allow_struct_lit: bool) -> Option<Expr> {
        let mut expr = self.parse_primary(allow_struct_lit)?;
        loop {
            if self.eat(&TokenKind::Dot).is_some() {
                let (field, field_span) = self.expect_ident("field or member name")?;
                if self.check(&TokenKind::LParen)
                    && let ExprKind::Ident(ns) = expr.kind
                {
                    let args = self.parse_arg_list()?;
                    let end_span = self.prev_span();
                    let target_span = expr.span.merge(field_span);
                    expr = self.make_expr(
                        ExprKind::Call {
                            callee: CallTarget::Qualified {
                                namespace: ns,
                                member: field,
                                span: target_span,
                            },
                            args,
                        },
                        expr.span.merge(end_span),
                    );
                    continue;
                }
                let span = expr.span.merge(field_span);
                expr = self.make_expr(
                    ExprKind::FieldAccess {
                        target: Box::new(expr),
                        field,
                        field_span,
                    },
                    span,
                );
            } else if self.check(&TokenKind::LParen) {
                if let ExprKind::Ident(name) = expr.kind {
                    let args = self.parse_arg_list()?;
                    let end_span = self.prev_span();
                    expr = self.make_expr(
                        ExprKind::Call {
                            callee: CallTarget::Local(name, expr.span),
                            args,
                        },
                        expr.span.merge(end_span),
                    );
                } else {
                    let tok = self.peek().clone();
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::INVALID_CALL_TARGET,
                        tok.span,
                        "cannot call this expression",
                    ));
                    return None;
                }
            } else {
                break;
            }
        }
        Some(expr)
    }

    fn parse_arg_list(&mut self) -> Option<Vec<Expr>> {
        self.expect(&TokenKind::LParen, "'('")?;
        let mut args = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.check(&TokenKind::Eof) {
            args.push(self.parse_expr_opts(true)?);
            if !self.check(&TokenKind::RParen) {
                self.expect(&TokenKind::Comma, "',' or ')'")?;
            }
        }
        self.expect(&TokenKind::RParen, "')'")?;
        Some(args)
    }

    fn looks_like_struct_lit(&self) -> bool {
        if !matches!(self.peek().kind, TokenKind::LBrace) {
            return false;
        }
        matches!(
            (&self.peek_at(1).kind, &self.peek_at(2).kind),
            (TokenKind::RBrace, _) | (TokenKind::Ident(_), TokenKind::Colon)
        )
    }

    fn parse_primary(&mut self, allow_struct_lit: bool) -> Option<Expr> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Int(v) => {
                self.advance();
                Some(self.make_expr(ExprKind::IntLit(v), tok.span))
            }
            TokenKind::Float(v) => {
                self.advance();
                Some(self.make_expr(ExprKind::FloatLit(v), tok.span))
            }
            TokenKind::True => {
                self.advance();
                Some(self.make_expr(ExprKind::BoolLit(true), tok.span))
            }
            TokenKind::False => {
                self.advance();
                Some(self.make_expr(ExprKind::BoolLit(false), tok.span))
            }
            TokenKind::Str(s) => {
                self.advance();
                Some(self.make_expr(ExprKind::StrLit(s), tok.span))
            }
            TokenKind::ResultKw => {
                self.advance();
                Some(self.make_expr(ExprKind::ResultIdent, tok.span))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if allow_struct_lit && self.looks_like_struct_lit() {
                    self.expect(&TokenKind::LBrace, "'{'")?;
                    let mut fields = Vec::new();
                    while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
                        let (fname, fspan) = self.expect_ident("field name")?;
                        self.expect(&TokenKind::Colon, "':'")?;
                        let val = self.parse_expr_opts(true)?;
                        fields.push((fname, fspan, val));
                        if !self.check(&TokenKind::RBrace) {
                            self.expect(&TokenKind::Comma, "',' or '}'")?;
                        }
                    }
                    let close = self.expect(&TokenKind::RBrace, "'}'")?;
                    Some(self.make_expr(
                        ExprKind::StructLit { name, fields },
                        tok.span.merge(close.span),
                    ))
                } else {
                    Some(self.make_expr(ExprKind::Ident(name), tok.span))
                }
            }
            TokenKind::LParen => {
                let open = self.advance();
                let mut inner = self.parse_expr_opts(true)?;
                let close = self.expect(&TokenKind::RParen, "')'")?;
                inner.span = open.span.merge(close.span);
                Some(inner)
            }
            _ => {
                self.diagnostics.push(Diagnostic::error(
                    self.source,
                    codes::EXPECTED_EXPRESSION,
                    tok.span,
                    format!("expected expression, found {}", tok.kind.describe()),
                ));
                None
            }
        }
    }
}
