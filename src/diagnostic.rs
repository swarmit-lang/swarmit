use crate::span::{Location, SourceFile, Span};
use serde::Serialize;

/// Centralized diagnostic error codes across all compiler stages.
pub mod codes {
    // Lexer errors (E0xx)
    pub const UNTERMINATED_STRING: &str = "E001";
    pub const UNEXPECTED_SEMICOLON: &str = "E002";
    pub const UNKNOWN_ESCAPE: &str = "E003";
    pub const INVALID_NUMBER: &str = "E004";
    pub const UNEXPECTED_OPERATOR: &str = "E005";
    pub const UNEXPECTED_CHAR: &str = "E006";

    // Parser errors (E1xx)
    pub const MISSING_MODULE: &str = "E100";
    pub const UNEXPECTED_TOKEN: &str = "E101";
    pub const INVALID_VISIBILITY: &str = "E102";
    pub const EXPECTED_TOP_LEVEL: &str = "E103";
    pub const UNKNOWN_CAPABILITY: &str = "E104";
    pub const INVALID_CALL_TARGET: &str = "E105";
    pub const EXPECTED_EXPRESSION: &str = "E106";

    // Semantic / type errors (E2xx)
    pub const DUPLICATE_DEFINITION: &str = "E200";
    pub const UNKNOWN_TYPE: &str = "E201";
    pub const TYPE_MISMATCH: &str = "E202";
    pub const IMMUTABLE_ASSIGNMENT: &str = "E203";
    pub const INVALID_LOOP_CONTROL: &str = "E204";
    pub const INVALID_RESULT_IDENT: &str = "E205";
    pub const MISSING_RETURN: &str = "E206";
    pub const INVALID_STRUCT_LITERAL: &str = "E207";
    pub const UNDEFINED_VARIABLE: &str = "E208";
    pub const INVALID_FIELD_ACCESS: &str = "E209";
    pub const UNDEFINED_FUNCTION: &str = "E210";
    pub const ARITY_MISMATCH: &str = "E211";

    // Capability / contract errors (E3xx)
    pub const CAPABILITY_UNDECLARED: &str = "E301";
    pub const IMPURE_CONTRACT: &str = "E302";

    // Internal / codegen errors (E9xx)
    pub const INTERNAL_CODEGEN: &str = "E900";
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub span: Location,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<String>,
}

impl Diagnostic {
    pub fn error(
        source: &SourceFile,
        code: impl Into<String>,
        span: Span,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            severity: Severity::Error,
            message: message.into(),
            span: source.locate(span),
            expected: None,
            found: None,
            hint: None,
            suggestions: Vec::new(),
        }
    }

    pub fn with_expected_found(
        mut self,
        expected: impl Into<String>,
        found: impl Into<String>,
    ) -> Self {
        self.expected = Some(expected.into());
        self.found = Some(found.into());
        self
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn with_suggestions(mut self, suggestions: Vec<String>) -> Self {
        self.suggestions = suggestions;
        self
    }

    pub fn render_human(&self, source: &SourceFile) -> String {
        let mut out = format!(
            "error[{}]: {}\n  --> {}:{}:{}\n",
            self.code, self.message, self.span.file, self.span.line, self.span.col
        );
        let line_str = source.line_text(self.span.line);
        let line_num = self.span.line.to_string();
        let pad = " ".repeat(line_num.len());
        out.push_str(&format!("{pad} |\n"));
        out.push_str(&format!("{line_num} | {line_str}\n"));

        let caret_offset = self.span.col.saturating_sub(1);
        let caret_len = if self.span.end_line == self.span.line {
            self.span.end_col.saturating_sub(self.span.col).max(1)
        } else {
            1
        };
        out.push_str(&format!(
            "{pad} | {}{}\n",
            " ".repeat(caret_offset),
            "^".repeat(caret_len)
        ));

        if let (Some(exp), Some(fnd)) = (&self.expected, &self.found) {
            out.push_str(&format!("  = expected: {exp}, found: {fnd}\n"));
        }
        if let Some(hint) = &self.hint {
            out.push_str(&format!("  = hint: {hint}\n"));
        }
        if !self.suggestions.is_empty() {
            out.push_str(&format!(
                "  = did you mean: {}?\n",
                self.suggestions.join(", ")
            ));
        }
        out
    }
}
