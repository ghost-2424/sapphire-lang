use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

impl Span {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }

    pub fn zero() -> Self {
        Self { line: 1, col: 1 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    LexError,
    ParseError,
    TypeError,
    RuntimeError,
    IoError,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::LexError => write!(f, "LexError"),
            ErrorKind::ParseError => write!(f, "ParseError"),
            ErrorKind::TypeError => write!(f, "TypeError"),
            ErrorKind::RuntimeError => write!(f, "RuntimeError"),
            ErrorKind::IoError => write!(f, "IoError"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapphireError {
    pub kind: ErrorKind,
    pub message: String,
    pub span: Span,
}

impl SapphireError {
    pub fn new(kind: ErrorKind, message: impl Into<String>, span: Span) -> Self {
        Self {
            kind,
            message: message.into(),
            span,
        }
    }

    pub fn lex(message: impl Into<String>, span: Span) -> Self {
        Self::new(ErrorKind::LexError, message, span)
    }

    pub fn parse(message: impl Into<String>, span: Span) -> Self {
        Self::new(ErrorKind::ParseError, message, span)
    }

    pub fn type_err(message: impl Into<String>, span: Span) -> Self {
        Self::new(ErrorKind::TypeError, message, span)
    }

    pub fn runtime(message: impl Into<String>, span: Span) -> Self {
        Self::new(ErrorKind::RuntimeError, message, span)
    }

    pub fn format_with_source(&self, source: &str, filename: &str) -> String {
        let mut out = format!(
            "{}: {}
  --> {}:{}:{}
",
            self.kind, self.message, filename, self.span.line, self.span.col
        );
        if self.span.line > 0 {
            if let Some(src_line) = source.lines().nth(self.span.line - 1) {
                let line_num = self.span.line.to_string();
                let pad = " ".repeat(line_num.len());
                let caret_offset = self.span.col.saturating_sub(1);
                let caret_pad = " ".repeat(caret_offset);
                out.push_str(&format!(
                    "{} |
{} | {}
{} | {}^
",
                    pad, line_num, src_line, pad, caret_pad
                ));
            }
        }
        out
    }
}

impl fmt::Display for SapphireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at {}:{}: {}",
            self.kind, self.span.line, self.span.col, self.message
        )
    }
}

impl std::error::Error for SapphireError {}
