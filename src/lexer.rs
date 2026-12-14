use crate::diagnostic::{Diagnostic, codes};
use crate::span::{SourceFile, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    Module,
    Pub,
    Data,
    Def,
    Uses,
    Requires,
    Ensures,
    Test,
    Val,
    Var,
    If,
    Else,
    For,
    In,
    While,
    Loop,
    Return,
    Break,
    Continue,
    Assert,
    True,
    False,
    And,
    Or,
    Not,
    ResultKw,

    // Identifiers & Literals
    Ident(String),
    Int(i64),
    Float(f64),
    Str(String),

    // Delimiters
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Dot,
    DotDot,
    DotDotEq,
    Arrow,

    // Operators
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Eq,

    Eof,
}

impl TokenKind {
    pub fn describe(&self) -> String {
        match self {
            Self::Module => "'module'".into(),
            Self::Pub => "'pub'".into(),
            Self::Data => "'data'".into(),
            Self::Def => "'def'".into(),
            Self::Uses => "'uses'".into(),
            Self::Requires => "'requires'".into(),
            Self::Ensures => "'ensures'".into(),
            Self::Test => "'test'".into(),
            Self::Val => "'val'".into(),
            Self::Var => "'var'".into(),
            Self::If => "'if'".into(),
            Self::Else => "'else'".into(),
            Self::For => "'for'".into(),
            Self::In => "'in'".into(),
            Self::While => "'while'".into(),
            Self::Loop => "'loop'".into(),
            Self::Return => "'return'".into(),
            Self::Break => "'break'".into(),
            Self::Continue => "'continue'".into(),
            Self::Assert => "'assert'".into(),
            Self::True => "'true'".into(),
            Self::False => "'false'".into(),
            Self::And => "'and'".into(),
            Self::Or => "'or'".into(),
            Self::Not => "'not'".into(),
            Self::ResultKw => "'result'".into(),
            Self::Ident(s) => format!("identifier '{s}'"),
            Self::Int(n) => format!("integer '{n}'"),
            Self::Float(f) => format!("float '{f}'"),
            Self::Str(_) => "string literal".into(),
            Self::LParen => "'('".into(),
            Self::RParen => "')'".into(),
            Self::LBrace => "'{'".into(),
            Self::RBrace => "'}'".into(),
            Self::LBracket => "'['".into(),
            Self::RBracket => "']'".into(),
            Self::Comma => "','".into(),
            Self::Colon => "':'".into(),
            Self::Dot => "'.'".into(),
            Self::DotDot => "'..'".into(),
            Self::DotDotEq => "'..='".into(),
            Self::Arrow => "'->'".into(),
            Self::PlusEq => "'+='".into(),
            Self::MinusEq => "'-='".into(),
            Self::StarEq => "'*='".into(),
            Self::SlashEq => "'/='".into(),
            Self::Plus => "'+'".into(),
            Self::Minus => "'-'".into(),
            Self::Star => "'*'".into(),
            Self::Slash => "'/'".into(),
            Self::Percent => "'%'".into(),
            Self::EqEq => "'=='".into(),
            Self::BangEq => "'!='".into(),
            Self::Lt => "'<'".into(),
            Self::LtEq => "'<='".into(),
            Self::Gt => "'>'".into(),
            Self::GtEq => "'>='".into(),
            Self::Eq => "'='".into(),
            Self::Eof => "end of file".into(),
        }
    }

    fn from_keyword(text: &str) -> Option<Self> {
        match text {
            "module" => Some(Self::Module),
            "pub" => Some(Self::Pub),
            "data" => Some(Self::Data),
            "def" => Some(Self::Def),
            "uses" => Some(Self::Uses),
            "requires" => Some(Self::Requires),
            "ensures" => Some(Self::Ensures),
            "test" => Some(Self::Test),
            "val" => Some(Self::Val),
            "var" => Some(Self::Var),
            "if" => Some(Self::If),
            "else" => Some(Self::Else),
            "for" => Some(Self::For),
            "in" => Some(Self::In),
            "while" => Some(Self::While),
            "loop" => Some(Self::Loop),
            "return" => Some(Self::Return),
            "break" => Some(Self::Break),
            "continue" => Some(Self::Continue),
            "assert" => Some(Self::Assert),
            "true" => Some(Self::True),
            "false" => Some(Self::False),
            "and" => Some(Self::And),
            "or" => Some(Self::Or),
            "not" => Some(Self::Not),
            "result" => Some(Self::ResultKw),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub newline_before: bool,
}

pub fn lex(source: &SourceFile) -> Result<Vec<Token>, Vec<Diagnostic>> {
    Lexer::new(source).run()
}

struct Lexer<'a> {
    source: &'a SourceFile,
    bytes: &'a [u8],
    pos: usize,
    saw_newline: bool,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a SourceFile) -> Self {
        Self {
            source,
            bytes: source.source.as_bytes(),
            pos: 0,
            saw_newline: false,
            tokens: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn run(mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        while self.pos < self.bytes.len() {
            if self.skip_trivia() {
                continue;
            }
            if self.pos >= self.bytes.len() {
                break;
            }

            let start = self.pos;
            let newline_before = self.saw_newline;
            self.saw_newline = false;

            let b = self.bytes[self.pos];
            if b == b'"' {
                self.lex_string(start, newline_before);
            } else if b.is_ascii_digit() {
                self.lex_number(start, newline_before);
            } else if b.is_ascii_alphabetic() || b == b'_' {
                self.lex_ident_or_keyword(start, newline_before);
            } else {
                self.lex_symbol(start, newline_before);
            }
        }

        let len = self.bytes.len();
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(len, len),
            newline_before: self.saw_newline,
        });

        if self.diagnostics.is_empty() {
            Ok(self.tokens)
        } else {
            Err(self.diagnostics)
        }
    }

    fn push_token(&mut self, kind: TokenKind, start: usize, newline_before: bool) {
        self.tokens.push(Token {
            kind,
            span: Span::new(start, self.pos),
            newline_before,
        });
    }

    fn skip_trivia(&mut self) -> bool {
        let b = self.bytes[self.pos];
        if b == b' ' || b == b'\t' || b == b'\r' {
            self.pos += 1;
            return true;
        }
        if b == b'\n' {
            self.saw_newline = true;
            self.pos += 1;
            return true;
        }
        if b == b'/' && self.peek_at(1) == Some(b'/') {
            self.pos += 2;
            while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                self.pos += 1;
            }
            return true;
        }
        false
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn lex_string(&mut self, start: usize, newline_before: bool) {
        self.pos += 1; // opening '"'
        let mut val = String::new();
        let mut terminated = false;

        while self.pos < self.bytes.len() {
            let c = self.bytes[self.pos];
            if c == b'"' {
                self.pos += 1;
                terminated = true;
                break;
            }
            if c == b'\n' {
                break;
            }
            if c == b'\\' {
                self.pos += 1;
                if self.pos >= self.bytes.len() {
                    break;
                }
                match self.bytes[self.pos] {
                    b'n' => val.push('\n'),
                    b'r' => val.push('\r'),
                    b't' => val.push('\t'),
                    b'\\' => val.push('\\'),
                    b'"' => val.push('"'),
                    b'0' => val.push('\0'),
                    other => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                self.source,
                                codes::UNKNOWN_ESCAPE,
                                Span::new(self.pos - 1, self.pos + 1),
                                format!("unknown escape sequence '\\{}'", other as char),
                            )
                            .with_hint("valid escapes are \\n, \\r, \\t, \\\\, \\\", \\0"),
                        );
                    }
                }
                self.pos += 1;
            } else {
                let ch = self.source.source[self.pos..].chars().next().unwrap();
                val.push(ch);
                self.pos += ch.len_utf8();
            }
        }

        if terminated {
            self.push_token(TokenKind::Str(val), start, newline_before);
        } else {
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::UNTERMINATED_STRING,
                    Span::new(start, self.pos),
                    "unterminated string literal",
                )
                .with_hint("add a closing '\"' before the end of the line"),
            );
        }
    }

    fn lex_number(&mut self, start: usize, newline_before: bool) {
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_digit() || self.bytes[self.pos] == b'_')
        {
            self.pos += 1;
        }

        // `0..10` lexes cleanly as Int(0), DotDot, Int(10)
        let is_float =
            self.peek_at(0) == Some(b'.') && self.peek_at(1).is_some_and(|b| b.is_ascii_digit());

        if is_float {
            self.pos += 1;
            while self.pos < self.bytes.len()
                && (self.bytes[self.pos].is_ascii_digit() || self.bytes[self.pos] == b'_')
            {
                self.pos += 1;
            }
            let raw: String = self.source.source[start..self.pos]
                .chars()
                .filter(|&c| c != '_')
                .collect();
            match raw.parse::<f64>() {
                Ok(v) => self.push_token(TokenKind::Float(v), start, newline_before),
                Err(_) => self.diagnostics.push(Diagnostic::error(
                    self.source,
                    codes::INVALID_NUMBER,
                    Span::new(start, self.pos),
                    format!("invalid float literal '{raw}'"),
                )),
            }
        } else {
            let raw: String = self.source.source[start..self.pos]
                .chars()
                .filter(|&c| c != '_')
                .collect();
            match raw.parse::<i64>() {
                Ok(v) => self.push_token(TokenKind::Int(v), start, newline_before),
                Err(_) => self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::INVALID_NUMBER,
                        Span::new(start, self.pos),
                        format!("integer literal '{raw}' out of int (64-bit) range"),
                    )
                    .with_hint("int literals must fit in signed 64-bit integer range"),
                ),
            }
        }
    }

    fn lex_ident_or_keyword(&mut self, start: usize, newline_before: bool) {
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_')
        {
            self.pos += 1;
        }
        let text = &self.source.source[start..self.pos];
        let kind = TokenKind::from_keyword(text).unwrap_or_else(|| TokenKind::Ident(text.into()));
        self.push_token(kind, start, newline_before);
    }

    fn lex_symbol(&mut self, start: usize, newline_before: bool) {
        // Three-character token: `..=`
        if self.peek_at(0) == Some(b'.')
            && self.peek_at(1) == Some(b'.')
            && self.peek_at(2) == Some(b'=')
        {
            self.pos += 3;
            self.push_token(TokenKind::DotDotEq, start, newline_before);
            return;
        }

        // Two-character tokens
        if let (Some(a), Some(b)) = (self.peek_at(0), self.peek_at(1)) {
            let two = match (a, b) {
                (b'.', b'.') => Some(TokenKind::DotDot),
                (b'-', b'>') => Some(TokenKind::Arrow),
                (b'+', b'=') => Some(TokenKind::PlusEq),
                (b'-', b'=') => Some(TokenKind::MinusEq),
                (b'*', b'=') => Some(TokenKind::StarEq),
                (b'/', b'=') => Some(TokenKind::SlashEq),
                (b'=', b'=') => Some(TokenKind::EqEq),
                (b'!', b'=') => Some(TokenKind::BangEq),
                (b'<', b'=') => Some(TokenKind::LtEq),
                (b'>', b'=') => Some(TokenKind::GtEq),
                _ => None,
            };
            if let Some(kind) = two {
                self.pos += 2;
                self.push_token(kind, start, newline_before);
                return;
            }
            if (a, b) == (b'&', b'&') {
                self.pos += 2;
                self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::UNEXPECTED_OPERATOR,
                        Span::new(start, self.pos),
                        "unexpected '&&'",
                    )
                    .with_hint("use 'and' for boolean conjunction"),
                );
                return;
            }
            if (a, b) == (b'|', b'|') {
                self.pos += 2;
                self.diagnostics.push(
                    Diagnostic::error(
                        self.source,
                        codes::UNEXPECTED_OPERATOR,
                        Span::new(start, self.pos),
                        "unexpected '||'",
                    )
                    .with_hint("use 'or' for boolean disjunction"),
                );
                return;
            }
        }

        // Single-character tokens
        let b = self.bytes[self.pos];
        let single = match b {
            b'(' => Some(TokenKind::LParen),
            b')' => Some(TokenKind::RParen),
            b'{' => Some(TokenKind::LBrace),
            b'}' => Some(TokenKind::RBrace),
            b'[' => Some(TokenKind::LBracket),
            b']' => Some(TokenKind::RBracket),
            b',' => Some(TokenKind::Comma),
            b':' => Some(TokenKind::Colon),
            b'.' => Some(TokenKind::Dot),
            b'+' => Some(TokenKind::Plus),
            b'-' => Some(TokenKind::Minus),
            b'*' => Some(TokenKind::Star),
            b'/' => Some(TokenKind::Slash),
            b'%' => Some(TokenKind::Percent),
            b'<' => Some(TokenKind::Lt),
            b'>' => Some(TokenKind::Gt),
            b'=' => Some(TokenKind::Eq),
            _ => None,
        };
        if let Some(kind) = single {
            self.pos += 1;
            self.push_token(kind, start, newline_before);
            return;
        }

        if b == b';' {
            self.pos += 1;
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::UNEXPECTED_SEMICOLON,
                    Span::new(start, self.pos),
                    "unexpected ';'",
                )
                .with_hint("SwarmIt does not use semicolons; remove ';'"),
            );
            return;
        }
        if b == b'!' {
            self.pos += 1;
            self.diagnostics.push(
                Diagnostic::error(
                    self.source,
                    codes::UNEXPECTED_OPERATOR,
                    Span::new(start, self.pos),
                    "unexpected '!'",
                )
                .with_hint("use 'not' for boolean negation"),
            );
            return;
        }

        let ch = self.source.source[self.pos..].chars().next().unwrap();
        self.pos += ch.len_utf8();
        self.diagnostics.push(Diagnostic::error(
            self.source,
            codes::UNEXPECTED_CHAR,
            Span::new(start, self.pos),
            format!("unexpected character '{ch}'"),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_ranges_and_numbers_cleanly() {
        let sf = SourceFile::new("t.swt", "0..10 1..=5 2.5 1_000");
        let toks = lex(&sf).unwrap();
        let kinds: Vec<_> = toks.into_iter().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            vec![
                TokenKind::Int(0),
                TokenKind::DotDot,
                TokenKind::Int(10),
                TokenKind::Int(1),
                TokenKind::DotDotEq,
                TokenKind::Int(5),
                TokenKind::Float(2.5),
                TokenKind::Int(1000),
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn reports_helpful_c_operator_errors() {
        let sf = SourceFile::new("t.swt", "a && b || !c;");
        let errs = lex(&sf).unwrap_err();
        assert_eq!(errs.len(), 4);
        assert_eq!(errs[0].code, codes::UNEXPECTED_OPERATOR);
        assert_eq!(errs[3].code, codes::UNEXPECTED_SEMICOLON);
    }
}
