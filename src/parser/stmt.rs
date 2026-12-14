use super::Parser;
use crate::ast::*;
use crate::diagnostic::{Diagnostic, codes};
use crate::lexer::TokenKind;

impl<'a> Parser<'a> {
    pub(super) fn parse_block(&mut self) -> Option<Block> {
        let open = self.expect(&TokenKind::LBrace, "'{'")?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let start_pos = self.pos;
            if let Some(stmt) = self.parse_stmt() {
                stmts.push(stmt);
            } else {
                // Skip to the next line or closing brace, guaranteeing forward progress.
                if self.pos == start_pos {
                    self.advance();
                }
                while !self.check(&TokenKind::RBrace)
                    && !self.check(&TokenKind::Eof)
                    && !self.peek().newline_before
                {
                    self.advance();
                }
            }
        }
        let close = self.expect(&TokenKind::RBrace, "'}'")?;
        Some(Block {
            stmts,
            span: open.span.merge(close.span),
        })
    }

    fn parse_stmt(&mut self) -> Option<Stmt> {
        match self.peek().kind {
            TokenKind::Val => self.parse_binding(false),
            TokenKind::Var => self.parse_binding(true),
            TokenKind::If => self.parse_if(),
            TokenKind::For => self.parse_for_range(),
            TokenKind::While => self.parse_while(),
            TokenKind::Loop => self.parse_loop(),
            TokenKind::Return => self.parse_return(),
            TokenKind::Break => {
                let tok = self.advance();
                Some(Stmt {
                    kind: StmtKind::Break,
                    span: tok.span,
                })
            }
            TokenKind::Continue => {
                let tok = self.advance();
                Some(Stmt {
                    kind: StmtKind::Continue,
                    span: tok.span,
                })
            }
            TokenKind::Assert => self.parse_assert(),
            TokenKind::Ident(_)
                if matches!(
                    self.peek_at(1).kind,
                    TokenKind::Eq
                        | TokenKind::PlusEq
                        | TokenKind::MinusEq
                        | TokenKind::StarEq
                        | TokenKind::SlashEq
                ) =>
            {
                self.parse_assign()
            }
            _ => {
                let expr = self.parse_expr_opts(true)?;
                let span = expr.span;
                Some(Stmt {
                    kind: StmtKind::Expr(expr),
                    span,
                })
            }
        }
    }

    fn parse_binding(&mut self, mutable: bool) -> Option<Stmt> {
        let kw = if mutable {
            self.expect(&TokenKind::Var, "'var'")?
        } else {
            self.expect(&TokenKind::Val, "'val'")?
        };
        let (name, name_span) = self.expect_ident("variable name")?;
        let ty = if self.eat(&TokenKind::Colon).is_some() {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(&TokenKind::Eq, "'='")?;
        let value = self.parse_expr_opts(true)?;
        let span = kw.span.merge(value.span);
        Some(Stmt {
            kind: StmtKind::VarDecl {
                mutable,
                name,
                name_span,
                ty,
                value,
            },
            span,
        })
    }

    fn parse_assign(&mut self) -> Option<Stmt> {
        let (name, name_span) = self.expect_ident("variable name")?;
        let op_tok = self.advance();
        let rhs = self.parse_expr_opts(true)?;
        let span = name_span.merge(rhs.span);
        let value = match op_tok.kind {
            TokenKind::Eq => rhs,
            TokenKind::PlusEq | TokenKind::MinusEq | TokenKind::StarEq | TokenKind::SlashEq => {
                let bin_op = match op_tok.kind {
                    TokenKind::PlusEq => BinaryOp::Add,
                    TokenKind::MinusEq => BinaryOp::Sub,
                    TokenKind::StarEq => BinaryOp::Mul,
                    TokenKind::SlashEq => BinaryOp::Div,
                    _ => unreachable!(),
                };
                let lhs = self.make_expr(ExprKind::Ident(name.clone()), name_span);
                self.make_expr(
                    ExprKind::Binary {
                        op: bin_op,
                        left: Box::new(lhs),
                        right: Box::new(rhs),
                    },
                    span,
                )
            }
            _ => unreachable!(),
        };
        Some(Stmt {
            kind: StmtKind::Assign {
                name,
                name_span,
                value,
            },
            span,
        })
    }

    fn parse_if(&mut self) -> Option<Stmt> {
        let kw = self.expect(&TokenKind::If, "'if'")?;
        let cond = self.parse_expr_opts(false)?;
        let then_block = self.parse_block()?;
        let mut end_span = then_block.span;

        let else_branch = if self.eat(&TokenKind::Else).is_some() {
            if self.check(&TokenKind::If) {
                let else_if = self.parse_if()?;
                end_span = else_if.span;
                Some(ElseBranch::If(Box::new(else_if)))
            } else {
                let else_block = self.parse_block()?;
                end_span = else_block.span;
                Some(ElseBranch::Block(else_block))
            }
        } else {
            None
        };

        Some(Stmt {
            kind: StmtKind::If {
                cond,
                then_block,
                else_branch,
            },
            span: kw.span.merge(end_span),
        })
    }

    /// `for i in start..end { ... }` or `for i in start..=end { ... }`
    fn parse_for_range(&mut self) -> Option<Stmt> {
        let kw = self.expect(&TokenKind::For, "'for'")?;
        let (var_name, var_span) = self.expect_ident("loop variable")?;
        self.expect(&TokenKind::In, "'in'")?;
        let start = self.parse_expr_opts(false)?;
        let inclusive = if self.eat(&TokenKind::DotDotEq).is_some() {
            true
        } else if self.eat(&TokenKind::DotDot).is_some() {
            false
        } else {
            let tok = self.peek().clone();
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::UNEXPECTED_TOKEN,
                    tok.span,
                    format!("expected '..' or '..=', found {}", tok.kind.describe()),
                )
                .with_hint("example: for i in 0..10 { ... } or for i in 1..=10 { ... }"),
            );
            return None;
        };
        let end = self.parse_expr_opts(false)?;
        let body = self.parse_block()?;
        Some(Stmt {
            span: kw.span.merge(body.span),
            kind: StmtKind::ForRange {
                var_name,
                var_span,
                start,
                end,
                inclusive,
                body,
            },
        })
    }

    fn parse_while(&mut self) -> Option<Stmt> {
        let kw = self.expect(&TokenKind::While, "'while'")?;
        let cond = self.parse_expr_opts(false)?;
        let body = self.parse_block()?;
        Some(Stmt {
            span: kw.span.merge(body.span),
            kind: StmtKind::While { cond, body },
        })
    }

    fn parse_loop(&mut self) -> Option<Stmt> {
        let kw = self.expect(&TokenKind::Loop, "'loop'")?;
        let body = self.parse_block()?;
        Some(Stmt {
            span: kw.span.merge(body.span),
            kind: StmtKind::Loop { body },
        })
    }

    fn parse_return(&mut self) -> Option<Stmt> {
        let kw = self.expect(&TokenKind::Return, "'return'")?;
        if self.check(&TokenKind::RBrace)
            || self.check(&TokenKind::Eof)
            || self.peek().newline_before
        {
            Some(Stmt {
                kind: StmtKind::Return(None),
                span: kw.span,
            })
        } else {
            let expr = self.parse_expr_opts(true)?;
            let span = kw.span.merge(expr.span);
            Some(Stmt {
                kind: StmtKind::Return(Some(expr)),
                span,
            })
        }
    }

    fn parse_assert(&mut self) -> Option<Stmt> {
        let kw = self.expect(&TokenKind::Assert, "'assert'")?;
        let cond = self.parse_expr_opts(true)?;
        let mut end_span = cond.span;
        let message = if self.eat(&TokenKind::Comma).is_some() {
            let tok = self.peek().clone();
            match tok.kind {
                TokenKind::Str(s) => {
                    self.advance();
                    end_span = tok.span;
                    Some(s)
                }
                _ => {
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::UNEXPECTED_TOKEN,
                        tok.span,
                        format!(
                            "expected assertion message string, found {}",
                            tok.kind.describe()
                        ),
                    ));
                    None
                }
            }
        } else {
            None
        };
        Some(Stmt {
            kind: StmtKind::Assert { cond, message },
            span: kw.span.merge(end_span),
        })
    }
}
