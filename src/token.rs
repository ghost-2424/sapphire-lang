use crate::error::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum InterpSegment {
    Literal(String),
    Expr(String, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literals
    Int(i64),
    Float(f64),
    String(String),
    InterpString(Vec<InterpSegment>),
    Ident(String),

    // Keywords
    Let,
    Mut,
    Fn,
    Struct,
    Enum,
    Impl,
    If,
    Else,
    Match,
    While,
    For,
    In,
    Loop,
    Break,
    Continue,
    Return,
    True,
    False,
    Nil,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,

    Eq,
    EqEq,
    Bang,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AndAnd,
    OrOr,

    Arrow,      // ->
    FatArrow,   // =>
    Pipe,       // |>
    Bar,        // |
    Dot,        // .
    DotDot,     // ..
    DotDotEq,   // ..=
    Colon,      // :
    ColonColon, // ::
    Comma,      // ,
    Semicolon,  // ;
    Question,   // ?

    // Delimiters
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,

    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}
