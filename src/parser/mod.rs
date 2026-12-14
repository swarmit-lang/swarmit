mod expr;
mod stmt;

use crate::ast::*;
use crate::diagnostic::{Diagnostic, codes};
use crate::lexer::{Token, TokenKind};
use crate::span::{SourceFile, Span};

pub fn parse(source: &SourceFile, tokens: &[Token]) -> Result<Program, Vec<Diagnostic>> {
    let mut parser = Parser {
        source,
        tokens,
        pos: 0,
        next_expr_id: 0,
        diagnostics: Vec::new(),
    };
    let program = parser.parse_program();
    if parser.diagnostics.is_empty() {
        Ok(program)
    } else {
        Err(parser.diagnostics)
    }
}

pub(super) struct Parser<'a> {
    pub(super) source: &'a SourceFile,
    pub(super) tokens: &'a [Token],
    pub(super) pos: usize,
    next_expr_id: u32,
    pub(super) diagnostics: Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    pub(super) fn make_expr(&mut self, kind: ExprKind, span: Span) -> Expr {
        let id = ExprId(self.next_expr_id);
        self.next_expr_id += 1;
        Expr { id, kind, span }
    }

    pub(super) fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    pub(super) fn peek_at(&self, offset: usize) -> &Token {
        let idx = (self.pos + offset).min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    pub(super) fn prev_span(&self) -> Span {
        self.tokens[self.pos.saturating_sub(1)].span
    }

    pub(super) fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    pub(super) fn check(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    pub(super) fn eat(&mut self, kind: &TokenKind) -> Option<Token> {
        if self.check(kind) {
            Some(self.advance())
        } else {
            None
        }
    }

    pub(super) fn expect(&mut self, kind: &TokenKind, label: &str) -> Option<Token> {
        if self.check(kind) {
            Some(self.advance())
        } else {
            let tok = self.peek().clone();
            let found = tok.kind.describe();
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::UNEXPECTED_TOKEN,
                    tok.span,
                    format!("expected {label}, found {found}"),
                )
                .with_expected_found(label, found),
            );
            None
        }
    }

    pub(super) fn expect_ident(&mut self, label: &str) -> Option<(String, Span)> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Ident(name) => {
                self.advance();
                Some((name, tok.span))
            }
            _ => {
                let found = tok.kind.describe();
                self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::UNEXPECTED_TOKEN,
                        tok.span,
                        format!("expected {label}, found {found}"),
                    )
                    .with_expected_found(label, found),
                );
                None
            }
        }
    }

    fn sync_top_level(&mut self) {
        while !matches!(
            self.peek().kind,
            TokenKind::Pub | TokenKind::Data | TokenKind::Def | TokenKind::Test | TokenKind::Eof
        ) {
            self.advance();
        }
    }

    fn parse_program(&mut self) -> Program {
        let (module_name, module_span) = if let Some(mod_tok) = self.eat(&TokenKind::Module) {
            if let Some((name, name_span)) = self.expect_ident("module name") {
                (name, mod_tok.span.merge(name_span))
            } else {
                ("unknown".to_string(), mod_tok.span)
            }
        } else {
            let span = self.peek().span;
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::MISSING_MODULE,
                    span,
                    "every SwarmIt file must begin with 'module <name>'",
                )
                .with_hint("add 'module main' as the first line of the file"),
            );
            ("unknown".to_string(), span)
        };

        let mut structs = Vec::new();
        let mut functions = Vec::new();
        let mut tests = Vec::new();

        while !self.check(&TokenKind::Eof) {
            let pub_tok = self.eat(&TokenKind::Pub);
            match self.peek().kind {
                TokenKind::Data => {
                    if let Some(s) = self.parse_data(pub_tok.map(|t| t.span)) {
                        structs.push(s);
                    } else {
                        self.sync_top_level();
                    }
                }
                TokenKind::Def => {
                    if let Some(f) = self.parse_def(pub_tok.map(|t| t.span)) {
                        functions.push(f);
                    } else {
                        self.sync_top_level();
                    }
                }
                TokenKind::Test => {
                    if let Some(p) = pub_tok {
                        self.diagnostics.push(
                            Diagnostic::error(
                                self.source,
                                codes::INVALID_VISIBILITY,
                                p.span,
                                "'test' blocks cannot be marked 'pub'",
                            )
                            .with_hint("remove 'pub' before 'test'"),
                        );
                    }
                    if let Some(t) = self.parse_test() {
                        tests.push(t);
                    } else {
                        self.sync_top_level();
                    }
                }
                _ => {
                    let tok = self.peek().clone();
                    self.diagnostics.push(Diagnostic::error(
                        self.source,
                        codes::EXPECTED_TOP_LEVEL,
                        tok.span,
                        format!(
                            "expected top-level item ('def', 'data', 'test', or 'pub'), found {}",
                            tok.kind.describe()
                        ),
                    ));
                    self.advance();
                    self.sync_top_level();
                }
            }
        }

        Program {
            module_name,
            module_span,
            structs,
            functions,
            tests,
        }
    }

    /// `[pub] data Point { x: int, y: int }` (supports newlines or commas, and grouped `x, y: int`)
    fn parse_data(&mut self, pub_span: Option<Span>) -> Option<StructDef> {
        let kw = self.expect(&TokenKind::Data, "'data'")?;
        let start = pub_span.unwrap_or(kw.span);
        let (name, _) = self.expect_ident("data type name")?;
        self.expect(&TokenKind::LBrace, "'{'")?;

        let mut fields = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            let mut names = Vec::new();
            names.push(self.expect_ident("field name")?);
            while self.eat(&TokenKind::Comma).is_some() {
                if self.check(&TokenKind::RBrace) {
                    break;
                }
                names.push(self.expect_ident("field name")?);
            }
            self.expect(&TokenKind::Colon, "':'")?;
            let ty = self.parse_type()?;
            for (fname, fspan) in names {
                fields.push(FieldDef {
                    name: fname,
                    ty: ty.clone(),
                    span: fspan.merge(ty.span),
                });
            }
            let _ = self.eat(&TokenKind::Comma);
        }

        let end = self.expect(&TokenKind::RBrace, "'}'")?;
        Some(StructDef {
            name,
            exported: pub_span.is_some(),
            fields,
            span: start.merge(end.span),
        })
    }

    /// `[pub] def name(x, lo, hi: int) -> int [uses [...]] [requires ...]* [ensures ...]* { ... }`
    fn parse_def(&mut self, pub_span: Option<Span>) -> Option<FnDef> {
        let kw = self.expect(&TokenKind::Def, "'def'")?;
        let start = pub_span.unwrap_or(kw.span);
        let (name, _) = self.expect_ident("function name")?;
        self.expect(&TokenKind::LParen, "'('")?;

        let mut params = Vec::new();
        let mut pending: Vec<(String, Span)> = Vec::new();
        while !self.check(&TokenKind::RParen) && !self.check(&TokenKind::Eof) {
            let (pname, pspan) = self.expect_ident("parameter name")?;
            pending.push((pname, pspan));
            if self.eat(&TokenKind::Comma).is_some() {
                continue;
            }
            self.expect(&TokenKind::Colon, "':'")?;
            let ty = self.parse_type()?;
            for (n, sp) in pending.drain(..) {
                params.push(Param {
                    name: n,
                    ty: ty.clone(),
                    span: sp.merge(ty.span),
                });
            }
            if !self.check(&TokenKind::RParen) {
                self.expect(&TokenKind::Comma, "',' or ')'")?;
            }
        }
        if !pending.is_empty() {
            let span = pending.last().unwrap().1;
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::UNEXPECTED_TOKEN,
                    span,
                    "missing ': Type' annotation for parameter(s)",
                )
                .with_hint("example: def add(a, b: int) -> int"),
            );
            return None;
        }
        let rparen = self.expect(&TokenKind::RParen, "')'")?;

        let return_type = if self.eat(&TokenKind::Arrow).is_some() {
            self.parse_type()?
        } else {
            TypeExpr {
                name: "unit".to_string(),
                span: rparen.span,
            }
        };

        let effects = if self.check(&TokenKind::Uses) {
            self.parse_uses()?
        } else {
            Vec::new()
        };

        let mut contracts = Vec::new();
        loop {
            if let Some(req_tok) = self.eat(&TokenKind::Requires) {
                let expr = self.parse_expr_opts(false)?;
                let span = req_tok.span.merge(expr.span);
                contracts.push(Contract {
                    kind: ContractKind::Requires,
                    expr,
                    span,
                });
            } else if let Some(ens_tok) = self.eat(&TokenKind::Ensures) {
                let expr = self.parse_expr_opts(false)?;
                let span = ens_tok.span.merge(expr.span);
                contracts.push(Contract {
                    kind: ContractKind::Ensures,
                    expr,
                    span,
                });
            } else {
                break;
            }
        }

        let body = self.parse_block()?;
        Some(FnDef {
            name,
            exported: pub_span.is_some(),
            params,
            return_type,
            effects,
            contracts,
            span: start.merge(body.span),
            body,
        })
    }

    fn parse_test(&mut self) -> Option<TestDef> {
        let kw = self.expect(&TokenKind::Test, "'test'")?;
        let tok = self.peek().clone();
        let name = match tok.kind {
            TokenKind::Str(s) => {
                self.advance();
                s
            }
            _ => {
                self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::UNEXPECTED_TOKEN,
                        tok.span,
                        format!("expected test name string, found {}", tok.kind.describe()),
                    )
                    .with_hint("example: test \"addition works\" { assert 1 + 1 == 2 }"),
                );
                return None;
            }
        };

        let effects = if self.check(&TokenKind::Uses) {
            self.parse_uses()?
        } else {
            Vec::new()
        };

        let body = self.parse_block()?;
        Some(TestDef {
            name,
            effects,
            span: kw.span.merge(body.span),
            body,
        })
    }

    fn parse_uses(&mut self) -> Option<Vec<(Effect, Span)>> {
        self.expect(&TokenKind::Uses, "'uses'")?;
        self.expect(&TokenKind::LBracket, "'['")?;
        let mut effects = Vec::new();
        while !self.check(&TokenKind::RBracket) && !self.check(&TokenKind::Eof) {
            let (ename, espan) = self.expect_ident("capability name")?;
            match Effect::from_name(&ename) {
                Some(eff) => effects.push((eff, espan)),
                None => {
                    self.diagnostics.push(
                        Diagnostic::error(
                            self.source,
                            codes::UNKNOWN_CAPABILITY,
                            espan,
                            format!("unknown capability '{ename}'"),
                        )
                        .with_hint(format!(
                            "valid capabilities are: {}",
                            Effect::ALL_NAMES.join(", ")
                        )),
                    );
                }
            }
            if !self.check(&TokenKind::RBracket) {
                self.expect(&TokenKind::Comma, "',' or ']'")?;
            }
        }
        self.expect(&TokenKind::RBracket, "']'")?;
        Some(effects)
    }

    pub(super) fn parse_type(&mut self) -> Option<TypeExpr> {
        let (name, span) = self.expect_ident("type name")?;
        Some(TypeExpr { name, span })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    #[test]
    fn recovers_from_malformed_statement_at_line_start() {
        let sf = SourceFile::new(
            "bad.swt",
            "module m\ndef f() -> int {\n  )\n  return 1\n}\n",
        );
        let tokens = lex(&sf).unwrap();
        let errs = parse(&sf, &tokens).unwrap_err();
        assert!(!errs.is_empty());
        assert_eq!(errs[0].code, codes::EXPECTED_EXPRESSION);
    }

    #[test]
    fn operator_precedence_binds_mul_tighter_than_add() {
        let sf = SourceFile::new(
            "prec.swt",
            "module m\ndef f() -> int {\n  return 1 + 2 * 3\n}\n",
        );
        let tokens = lex(&sf).unwrap();
        let prog = parse(&sf, &tokens).unwrap();
        let StmtKind::Return(Some(expr)) = &prog.functions[0].body.stmts[0].kind else {
            panic!("expected return");
        };
        let ExprKind::Binary {
            op: BinaryOp::Add,
            right,
            ..
        } = &expr.kind
        else {
            panic!("expected top-level addition");
        };
        assert!(matches!(
            right.kind,
            ExprKind::Binary {
                op: BinaryOp::Mul,
                ..
            }
        ));
    }
}
