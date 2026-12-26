use crate::error::{SapphireError, Span};
use crate::token::{InterpSegment, Token, TokenKind};

pub struct Lexer<'a> {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    _source: &'a str,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self::with_origin(source, 1, 1)
    }

    pub fn with_origin(source: &'a str, line: usize, col: usize) -> Self {
        Self {
            chars: source.chars().collect(),
            pos: 0,
            line,
            col,
            _source: source,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, SapphireError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace_and_comments()?;
            let span = self.current_span();
            let Some(ch) = self.peek() else {
                tokens.push(Token::new(TokenKind::Eof, span));
                break;
            };

            let kind = match ch {
                '(' => {
                    self.advance();
                    TokenKind::LParen
                }
                ')' => {
                    self.advance();
                    TokenKind::RParen
                }
                '{' => {
                    self.advance();
                    TokenKind::LBrace
                }
                '}' => {
                    self.advance();
                    TokenKind::RBrace
                }
                '[' => {
                    self.advance();
                    TokenKind::LBracket
                }
                ']' => {
                    self.advance();
                    TokenKind::RBracket
                }
                ',' => {
                    self.advance();
                    TokenKind::Comma
                }
                ';' => {
                    self.advance();
                    TokenKind::Semicolon
                }
                '?' => {
                    self.advance();
                    TokenKind::Question
                }
                '%' => {
                    self.advance();
                    TokenKind::Percent
                }
                '+' => {
                    self.advance();
                    if self.match_char('=') {
                        TokenKind::PlusEq
                    } else {
                        TokenKind::Plus
                    }
                }
                '-' => {
                    self.advance();
                    if self.match_char('>') {
                        TokenKind::Arrow
                    } else if self.match_char('=') {
                        TokenKind::MinusEq
                    } else {
                        TokenKind::Minus
                    }
                }
                '*' => {
                    self.advance();
                    if self.match_char('=') {
                        TokenKind::StarEq
                    } else {
                        TokenKind::Star
                    }
                }
                '/' => {
                    self.advance();
                    if self.match_char('=') {
                        TokenKind::SlashEq
                    } else {
                        TokenKind::Slash
                    }
                }
                '=' => {
                    self.advance();
                    if self.match_char('=') {
                        TokenKind::EqEq
                    } else if self.match_char('>') {
                        TokenKind::FatArrow
                    } else {
                        TokenKind::Eq
                    }
                }
                '!' => {
                    self.advance();
                    if self.match_char('=') {
                        TokenKind::BangEq
                    } else {
                        TokenKind::Bang
                    }
                }
                '<' => {
                    self.advance();
                    if self.match_char('=') {
                        TokenKind::LtEq
                    } else {
                        TokenKind::Lt
                    }
                }
                '>' => {
                    self.advance();
                    if self.match_char('=') {
                        TokenKind::GtEq
                    } else {
                        TokenKind::Gt
                    }
                }
                '&' => {
                    self.advance();
                    if self.match_char('&') {
                        TokenKind::AndAnd
                    } else {
                        return Err(SapphireError::lex("se esperaba '&&' después de '&'", span));
                    }
                }
                '|' => {
                    self.advance();
                    if self.match_char('|') {
                        TokenKind::OrOr
                    } else if self.match_char('>') {
                        TokenKind::Pipe
                    } else {
                        TokenKind::Bar
                    }
                }
                ':' => {
                    self.advance();
                    if self.match_char(':') {
                        TokenKind::ColonColon
                    } else {
                        TokenKind::Colon
                    }
                }
                '.' => {
                    self.advance();
                    if self.match_char('.') {
                        if self.match_char('=') {
                            TokenKind::DotDotEq
                        } else {
                            TokenKind::DotDot
                        }
                    } else {
                        TokenKind::Dot
                    }
                }
                '"' => self.lex_string(span)?,
                c if c.is_ascii_digit() => self.lex_number(span)?,
                c if is_ident_start(c) => self.lex_ident_or_keyword(),
                other => {
                    return Err(SapphireError::lex(
                        format!("carácter inesperado '{}'", other),
                        span,
                    ));
                }
            };

            tokens.push(Token::new(kind, span));
        }
        Ok(tokens)
    }

    fn current_span(&self) -> Span {
        Span::new(self.line, self.col)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn match_char(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), SapphireError> {
        loop {
            while let Some(ch) = self.peek() {
                if ch.is_whitespace() {
                    self.advance();
                } else {
                    break;
                }
            }

            if self.peek() == Some('/') && self.peek_next() == Some('/') {
                while let Some(ch) = self.peek() {
                    if ch == '\n' {
                        break;
                    }
                    self.advance();
                }
                continue;
            }

            if self.peek() == Some('/') && self.peek_next() == Some('*') {
                let start_span = self.current_span();
                self.advance();
                self.advance();
                let mut depth = 1usize;
                while depth > 0 {
                    match self.peek() {
                        None => {
                            return Err(SapphireError::lex(
                                "falta cerrar el comentario de bloque con '*/'",
                                start_span,
                            ));
                        }
                        Some('/') if self.peek_next() == Some('*') => {
                            self.advance();
                            self.advance();
                            depth += 1;
                        }
                        Some('*') if self.peek_next() == Some('/') => {
                            self.advance();
                            self.advance();
                            depth -= 1;
                        }
                        _ => {
                            self.advance();
                        }
                    }
                }
                continue;
            }

            break;
        }
        Ok(())
    }

    fn lex_string(&mut self, start_span: Span) -> Result<TokenKind, SapphireError> {
        self.advance(); // consume opening '"'
        let mut segments: Vec<InterpSegment> = Vec::new();
        let mut current = String::new();
        let mut has_interp = false;

        loop {
            let Some(ch) = self.peek() else {
                return Err(SapphireError::lex("falta cerrar las comillas \" del texto", start_span));
            };

            match ch {
                '"' => {
                    self.advance();
                    break;
                }
                '\\' => {
                    let esc_span = self.current_span();
                    self.advance();
                    let Some(esc) = self.advance() else {
                        return Err(SapphireError::lex(
                            "unterminated escape sequence",
                            esc_span,
                        ));
                    };
                    match esc {
                        'n' => current.push('\n'),
                        'r' => current.push('\r'),
                        't' => current.push('\t'),
                        '\\' => current.push('\\'),
                        '"' => current.push('"'),
                        '#' => current.push('#'),
                        '0' => current.push('\0'),
                        other => {
                            return Err(SapphireError::lex(
                                format!("unknown escape sequence '\\{}'", other),
                                esc_span,
                            ));
                        }
                    }
                }
                '#' if self.peek_next() == Some('{') => {
                    has_interp = true;
                    if !current.is_empty() {
                        segments.push(InterpSegment::Literal(std::mem::take(&mut current)));
                    }
                    let interp_open = self.current_span();
                    self.advance(); // '#'
                    self.advance(); // '{'
                    let expr_span = self.current_span();
                    let expr_src = self.read_interpolated_expr(interp_open)?;
                    segments.push(InterpSegment::Expr(expr_src, expr_span));
                }
                _ => {
                    self.advance();
                    current.push(ch);
                }
            }
        }

        if has_interp {
            if !current.is_empty() {
                segments.push(InterpSegment::Literal(current));
            }
            Ok(TokenKind::InterpString(segments))
        } else {
            Ok(TokenKind::String(current))
        }
    }

    fn read_interpolated_expr(&mut self, open_span: Span) -> Result<String, SapphireError> {
        let mut buf = String::new();
        let mut depth = 1usize;
        let mut in_string = false;

        while let Some(ch) = self.peek() {
            if in_string {
                buf.push(ch);
                self.advance();
                if ch == '\\' {
                    if let Some(next) = self.advance() {
                        buf.push(next);
                    }
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }

            match ch {
                '"' => {
                    in_string = true;
                    buf.push(ch);
                    self.advance();
                }
                '{' => {
                    depth += 1;
                    buf.push(ch);
                    self.advance();
                }
                '}' => {
                    depth -= 1;
                    self.advance();
                    if depth == 0 {
                        return Ok(buf);
                    }
                    buf.push('}');
                }
                _ => {
                    buf.push(ch);
                    self.advance();
                }
            }
        }

        Err(SapphireError::lex(
            "falta cerrar '}' en la interpolación '#{...}'",
            open_span,
        ))
    }

    fn lex_number(&mut self, start_span: Span) -> Result<TokenKind, SapphireError> {
        let mut raw = String::new();
        let mut is_float = false;

        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                raw.push(ch);
                self.advance();
            } else if ch == '_' {
                self.advance();
            } else {
                break;
            }
        }

        if self.peek() == Some('.') && self.peek_next().is_some_and(|c| c.is_ascii_digit()) {
            is_float = true;
            raw.push('.');
            self.advance();
            while let Some(ch) = self.peek() {
                if ch.is_ascii_digit() {
                    raw.push(ch);
                    self.advance();
                } else if ch == '_' {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        if is_float {
            raw.parse::<f64>()
                .map(TokenKind::Float)
                .map_err(|_| SapphireError::lex(format!("invalid float literal '{}'", raw), start_span))
        } else {
            raw.parse::<i64>()
                .map(TokenKind::Int)
                .map_err(|_| SapphireError::lex(format!("invalid integer literal '{}'", raw), start_span))
        }
    }

    fn lex_ident_or_keyword(&mut self) -> TokenKind {
        let mut raw = String::new();
        while let Some(ch) = self.peek() {
            if is_ident_continue(ch) {
                raw.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        match raw.as_str() {
            "let" => TokenKind::Let,
            "mut" => TokenKind::Mut,
            "fn" => TokenKind::Fn,
            "struct" => TokenKind::Struct,
            "enum" => TokenKind::Enum,
            "impl" => TokenKind::Impl,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "match" => TokenKind::Match,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "loop" => TokenKind::Loop,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "return" => TokenKind::Return,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "nil" => TokenKind::Nil,
            "and" => TokenKind::AndAnd,
            "or" => TokenKind::OrOr,
            "not" => TokenKind::Bang,
            _ => TokenKind::Ident(raw),
        }
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}
