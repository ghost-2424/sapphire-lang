use crate::ast::*;
use crate::error::{SapphireError, Span};
use crate::lexer::Lexer;
use crate::token::{InterpSegment, Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    prev_line: usize,
    allow_struct_literal: bool,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            prev_line: 1,
            allow_struct_literal: true,
        }
    }

    pub fn parse_program(&mut self) -> Result<Program, SapphireError> {
        let mut stmts = Vec::new();
        while !self.is_eof() {
            while self.match_kind(&TokenKind::Semicolon) {}
            if self.is_eof() {
                break;
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(Program { stmts })
    }

    pub fn parse_single_expr(&mut self) -> Result<Expr, SapphireError> {
        let expr = self.parse_expr()?;
        if !self.is_eof() {
            return Err(SapphireError::parse(
                format!("unexpected token {:?} in expression", self.peek().kind),
                self.peek().span,
            ));
        }
        Ok(expr)
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("token stream has Eof"))
    }

    fn peek_at(&self, offset: usize) -> &Token {
        self.tokens
            .get(self.pos + offset)
            .unwrap_or_else(|| self.tokens.last().expect("token stream has Eof"))
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if !matches!(tok.kind, TokenKind::Eof) {
            self.prev_line = tok.span.line;
            self.pos += 1;
        }
        tok
    }

    fn match_kind(&mut self, kind: &TokenKind) -> bool {
        if &self.peek().kind == kind {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: TokenKind, desc: &str) -> Result<Token, SapphireError> {
        if self.peek().kind == kind {
            Ok(self.advance())
        } else {
            Err(SapphireError::parse(
                format!("se esperaba {}, pero encontré {:?}", desc, self.peek().kind),
                self.peek().span,
            ))
        }
    }

    fn expect_ident(&mut self, desc: &str) -> Result<(String, Span), SapphireError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Ident(name) => {
                self.advance();
                Ok((name, tok.span))
            }
            _ => Err(SapphireError::parse(
                format!("se esperaba {}, pero encontré {:?}", desc, tok.kind),
                tok.span,
            )),
        }
    }

    fn parse_stmt(&mut self) -> Result<Stmt, SapphireError> {
        match self.peek().kind.clone() {
            TokenKind::Let => self.parse_let_stmt(),
            TokenKind::Fn => Ok(Stmt::FnDef(self.parse_fn_def()?)),
            TokenKind::Struct => self.parse_struct_def(),
            TokenKind::Enum => self.parse_enum_def(),
            TokenKind::Impl => self.parse_impl_block(),
            TokenKind::Return => self.parse_return_stmt(),
            TokenKind::Break => self.parse_break_stmt(),
            TokenKind::Continue => {
                let span = self.advance().span;
                self.match_kind(&TokenKind::Semicolon);
                Ok(Stmt::Continue { span })
            }
            TokenKind::While => self.parse_while_stmt(),
            TokenKind::For => self.parse_for_stmt(),
            TokenKind::Loop => self.parse_loop_stmt(),
            _ => {
                let span = self.peek().span;
                let expr = self.parse_expr()?;
                let has_semi = self.match_kind(&TokenKind::Semicolon);
                Ok(Stmt::Expr {
                    expr,
                    has_semi,
                    span,
                })
            }
        }
    }

    fn parse_let_stmt(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::Let, "'let'")?.span;
        let mutable = self.match_kind(&TokenKind::Mut);
        let (name, _) = self.expect_ident("variable name")?;
        let type_ann = if self.match_kind(&TokenKind::Colon) {
            Some(self.parse_type_ann()?)
        } else {
            None
        };
        self.expect(TokenKind::Eq, "'='")?;
        let value = self.parse_expr()?;
        self.match_kind(&TokenKind::Semicolon);
        Ok(Stmt::Let {
            name,
            mutable,
            type_ann,
            value,
            span,
        })
    }

    fn parse_type_ann(&mut self) -> Result<TypeAnn, SapphireError> {
        let (name, _) = self.expect_ident("type name")?;
        let mut params = Vec::new();
        if self.match_kind(&TokenKind::Lt) {
            loop {
                params.push(self.parse_type_ann()?);
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
                if self.peek().kind == TokenKind::Gt {
                    break;
                }
            }
            self.expect(TokenKind::Gt, "'>'")?;
        }
        Ok(TypeAnn { name, params })
    }

    fn parse_fn_def(&mut self) -> Result<FnDef, SapphireError> {
        let span = self.expect(TokenKind::Fn, "'fn'")?.span;
        let (name, _) = self.expect_ident("function name")?;
        self.expect(TokenKind::LParen, "'('")?;
        let mut params = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RParen | TokenKind::Eof) {
            let (pname, _) = self.expect_ident("parameter name")?;
            let type_ann = if self.match_kind(&TokenKind::Colon) {
                Some(self.parse_type_ann()?)
            } else {
                None
            };
            params.push(Param {
                name: pname,
                type_ann,
            });
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen, "')'")?;
        let return_type = if self.match_kind(&TokenKind::Arrow) {
            Some(self.parse_type_ann()?)
        } else {
            None
        };
        let body = self.parse_block()?;
        Ok(FnDef {
            name,
            params,
            return_type,
            body,
            span,
        })
    }

    fn parse_struct_def(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::Struct, "'struct'")?.span;
        let (name, _) = self.expect_ident("struct name")?;
        self.expect(TokenKind::LBrace, "'{'")?;
        let mut fields = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            let (fname, _) = self.expect_ident("field name")?;
            let ftype = if self.match_kind(&TokenKind::Colon) {
                Some(self.parse_type_ann()?)
            } else {
                None
            };
            fields.push((fname, ftype));
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(Stmt::StructDef { name, fields, span })
    }

    fn parse_enum_def(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::Enum, "'enum'")?.span;
        let (name, _) = self.expect_ident("enum name")?;
        self.expect(TokenKind::LBrace, "'{'")?;
        let mut variants = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            let (vname, _) = self.expect_ident("enum variant name")?;
            let mut fields = Vec::new();
            if self.match_kind(&TokenKind::LParen) {
                while !matches!(self.peek().kind, TokenKind::RParen | TokenKind::Eof) {
                    fields.push(self.parse_type_ann()?);
                    if !self.match_kind(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RParen, "')'")?;
            }
            variants.push(EnumVariantDef {
                name: vname,
                fields,
            });
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(Stmt::EnumDef {
            name,
            variants,
            span,
        })
    }

    fn parse_impl_block(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::Impl, "'impl'")?.span;
        let (type_name, _) = self.expect_ident("type name")?;
        self.expect(TokenKind::LBrace, "'{'")?;
        let mut methods = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            methods.push(self.parse_fn_def()?);
        }
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(Stmt::ImplBlock {
            type_name,
            methods,
            span,
        })
    }

    fn parse_return_stmt(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::Return, "'return'")?.span;
        let value = if matches!(
            self.peek().kind,
            TokenKind::Semicolon | TokenKind::RBrace | TokenKind::Eof
        ) || self.peek().span.line != span.line
        {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.match_kind(&TokenKind::Semicolon);
        Ok(Stmt::Return { value, span })
    }

    fn parse_break_stmt(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::Break, "'break'")?.span;
        let value = if matches!(
            self.peek().kind,
            TokenKind::Semicolon | TokenKind::RBrace | TokenKind::Eof
        ) || self.peek().span.line != span.line
        {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.match_kind(&TokenKind::Semicolon);
        Ok(Stmt::Break { value, span })
    }

    fn parse_while_stmt(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::While, "'while'")?.span;
        let cond = self.parse_expr_no_struct()?;
        let body = self.parse_block()?;
        Ok(Stmt::While { cond, body, span })
    }

    fn parse_for_stmt(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::For, "'for'")?.span;
        let (var, _) = self.expect_ident("loop variable")?;
        self.expect(TokenKind::In, "'in'")?;
        let iter = self.parse_expr_no_struct()?;
        let body = self.parse_block()?;
        Ok(Stmt::For {
            var,
            iter,
            body,
            span,
        })
    }

    fn parse_loop_stmt(&mut self) -> Result<Stmt, SapphireError> {
        let span = self.expect(TokenKind::Loop, "'loop'")?.span;
        let body = self.parse_block()?;
        Ok(Stmt::Loop { body, span })
    }

    fn parse_block(&mut self) -> Result<Block, SapphireError> {
        let span = self.expect(TokenKind::LBrace, "'{'")?.span;
        let mut stmts = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            while self.match_kind(&TokenKind::Semicolon) {}
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            stmts.push(self.parse_stmt()?);
        }
        self.expect(TokenKind::RBrace, "'}'")?;

        let tail = match stmts.last() {
            Some(Stmt::Expr { has_semi: false, .. }) => {
                if let Some(Stmt::Expr { expr, .. }) = stmts.pop() {
                    Some(Box::new(expr))
                } else {
                    None
                }
            }
            _ => None,
        };

        Ok(Block { stmts, tail, span })
    }

    fn parse_expr_no_struct(&mut self) -> Result<Expr, SapphireError> {
        let prev = self.allow_struct_literal;
        self.allow_struct_literal = false;
        let res = self.parse_expr();
        self.allow_struct_literal = prev;
        res
    }

    fn parse_expr(&mut self) -> Result<Expr, SapphireError> {
        self.parse_assignment()
    }

    fn parse_assignment(&mut self) -> Result<Expr, SapphireError> {
        let lhs = self.parse_pipe()?;
        let assign_op = match self.peek().kind {
            TokenKind::Eq => Some(AssignOp::Assign),
            TokenKind::PlusEq => Some(AssignOp::AddAssign),
            TokenKind::MinusEq => Some(AssignOp::SubAssign),
            TokenKind::StarEq => Some(AssignOp::MulAssign),
            TokenKind::SlashEq => Some(AssignOp::DivAssign),
            _ => None,
        };

        if let Some(op) = assign_op {
            let op_span = self.advance().span;
            let rhs = self.parse_assignment()?;
            let target = match lhs.kind {
                ExprKind::Ident(name) => AssignTarget::Ident(name),
                ExprKind::FieldAccess { object, field } => AssignTarget::Field { object, field },
                ExprKind::Index { object, index } => AssignTarget::Index { object, index },
                _ => {
                    return Err(SapphireError::parse(
                        "no se puede asignar un valor ahí (solo puedes asignar a variables, campos o posiciones de una lista)",
                        lhs.span,
                    ));
                }
            };
            return Ok(Expr::new(
                ExprKind::Assign {
                    target,
                    op,
                    value: Box::new(rhs),
                },
                op_span,
            ));
        }
        Ok(lhs)
    }

    fn parse_pipe(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_range()?;
        while self.peek().kind == TokenKind::Pipe {
            let span = self.advance().span;
            let right = self.parse_range()?;
            expr = Expr::new(
                ExprKind::Pipe {
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(expr)
    }

    fn parse_range(&mut self) -> Result<Expr, SapphireError> {
        let left = self.parse_or()?;
        match self.peek().kind {
            TokenKind::DotDot => {
                let span = self.advance().span;
                let right = self.parse_or()?;
                Ok(Expr::new(
                    ExprKind::Range {
                        start: Box::new(left),
                        end: Box::new(right),
                        inclusive: false,
                    },
                    span,
                ))
            }
            TokenKind::DotDotEq => {
                let span = self.advance().span;
                let right = self.parse_or()?;
                Ok(Expr::new(
                    ExprKind::Range {
                        start: Box::new(left),
                        end: Box::new(right),
                        inclusive: true,
                    },
                    span,
                ))
            }
            _ => Ok(left),
        }
    }

    fn parse_or(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_and()?;
        while self.peek().kind == TokenKind::OrOr {
            let span = self.advance().span;
            let right = self.parse_and()?;
            expr = Expr::new(
                ExprKind::Binary {
                    op: BinaryOp::Or,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(expr)
    }

    fn parse_and(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_equality()?;
        while self.peek().kind == TokenKind::AndAnd {
            let span = self.advance().span;
            let right = self.parse_equality()?;
            expr = Expr::new(
                ExprKind::Binary {
                    op: BinaryOp::And,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(expr)
    }

    fn parse_equality(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_comparison()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqEq => BinaryOp::Eq,
                TokenKind::BangEq => BinaryOp::Neq,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_comparison()?;
            expr = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_additive()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::LtEq => BinaryOp::LtEq,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::GtEq => BinaryOp::GtEq,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_additive()?;
            expr = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(expr)
    }

    fn parse_additive(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_multiplicative()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_multiplicative()?;
            expr = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(expr)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Rem,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_unary()?;
            expr = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<Expr, SapphireError> {
        match self.peek().kind {
            TokenKind::Minus => {
                let span = self.advance().span;
                let expr = self.parse_unary()?;
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Neg,
                        expr: Box::new(expr),
                    },
                    span,
                ))
            }
            TokenKind::Bang => {
                let span = self.advance().span;
                let expr = self.parse_unary()?;
                Ok(Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Not,
                        expr: Box::new(expr),
                    },
                    span,
                ))
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, SapphireError> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek().kind {
                TokenKind::LParen if self.peek().span.line == self.prev_line => {
                    let span = self.advance().span;
                    let args = self.parse_arg_list()?;
                    expr = Expr::new(
                        ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                        },
                        span,
                    );
                }
                TokenKind::LBracket if self.peek().span.line == self.prev_line => {
                    let span = self.advance().span;
                    let index = self.parse_expr()?;
                    self.expect(TokenKind::RBracket, "']'")?;
                    expr = Expr::new(
                        ExprKind::Index {
                            object: Box::new(expr),
                            index: Box::new(index),
                        },
                        span,
                    );
                }
                TokenKind::Dot => {
                    let span = self.advance().span;
                    let (member, _) = self.expect_ident("field or method name")?;
                    if self.peek().kind == TokenKind::LParen
                        && self.peek().span.line == self.prev_line
                    {
                        self.advance();
                        let args = self.parse_arg_list()?;
                        expr = Expr::new(
                            ExprKind::MethodCall {
                                receiver: Box::new(expr),
                                method: member,
                                args,
                            },
                            span,
                        );
                    } else {
                        expr = Expr::new(
                            ExprKind::FieldAccess {
                                object: Box::new(expr),
                                field: member,
                            },
                            span,
                        );
                    }
                }
                TokenKind::Question => {
                    let span = self.advance().span;
                    expr = Expr::new(ExprKind::Try(Box::new(expr)), span);
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Expr>, SapphireError> {
        let mut args = Vec::new();
        let prev_allow = self.allow_struct_literal;
        self.allow_struct_literal = true;
        while !matches!(self.peek().kind, TokenKind::RParen | TokenKind::Eof) {
            args.push(self.parse_expr()?);
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.allow_struct_literal = prev_allow;
        self.expect(TokenKind::RParen, "')'")?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, SapphireError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Int(n) => {
                self.advance();
                Ok(Expr::new(ExprKind::Int(n), tok.span))
            }
            TokenKind::Float(n) => {
                self.advance();
                Ok(Expr::new(ExprKind::Float(n), tok.span))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::new(ExprKind::Bool(true), tok.span))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::new(ExprKind::Bool(false), tok.span))
            }
            TokenKind::Nil => {
                self.advance();
                Ok(Expr::new(ExprKind::Nil, tok.span))
            }
            TokenKind::String(s) => {
                self.advance();
                Ok(Expr::new(ExprKind::String(s), tok.span))
            }
            TokenKind::InterpString(segments) => {
                self.advance();
                let mut parts = Vec::new();
                for seg in segments {
                    match seg {
                        InterpSegment::Literal(lit) => parts.push(InterpPart::Literal(lit)),
                        InterpSegment::Expr(src, span) => {
                            let mut sub_lexer = Lexer::with_origin(&src, span.line, span.col);
                            let sub_tokens = sub_lexer.tokenize()?;
                            let mut sub_parser = Parser::new(sub_tokens);
                            let expr = sub_parser.parse_single_expr()?;
                            parts.push(InterpPart::Expr(expr));
                        }
                    }
                }
                Ok(Expr::new(ExprKind::InterpString(parts), tok.span))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.match_kind(&TokenKind::ColonColon) {
                    let (member, mspan) = self.expect_ident("path member")?;
                    return Ok(Expr::new(ExprKind::Path { head: name, member }, mspan));
                }
                if self.allow_struct_literal
                    && self.peek().kind == TokenKind::LBrace
                    && name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                {
                    return self.parse_struct_init(name, tok.span);
                }
                Ok(Expr::new(ExprKind::Ident(name), tok.span))
            }
            TokenKind::LParen => {
                self.advance();
                if self.match_kind(&TokenKind::RParen) {
                    return Ok(Expr::new(ExprKind::Nil, tok.span));
                }
                let prev = self.allow_struct_literal;
                self.allow_struct_literal = true;
                let expr = self.parse_expr()?;
                self.allow_struct_literal = prev;
                self.expect(TokenKind::RParen, "')'")?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                self.advance();
                let mut items = Vec::new();
                let prev = self.allow_struct_literal;
                self.allow_struct_literal = true;
                while !matches!(self.peek().kind, TokenKind::RBracket | TokenKind::Eof) {
                    items.push(self.parse_expr()?);
                    if !self.match_kind(&TokenKind::Comma) {
                        break;
                    }
                }
                self.allow_struct_literal = prev;
                self.expect(TokenKind::RBracket, "']'")?;
                Ok(Expr::new(ExprKind::Array(items), tok.span))
            }
            TokenKind::LBrace => {
                if self.looks_like_map_literal() {
                    self.parse_map_literal()
                } else {
                    let block = self.parse_block()?;
                    Ok(Expr::new(ExprKind::Block(block), tok.span))
                }
            }
            TokenKind::Bar => self.parse_closure(false),
            TokenKind::OrOr => self.parse_closure(true),
            TokenKind::If => self.parse_if_expr(),
            TokenKind::Match => self.parse_match_expr(),
            _ => Err(SapphireError::parse(
                format!("símbolo inesperado {:?}", tok.kind),
                tok.span,
            )),
        }
    }

    fn looks_like_map_literal(&self) -> bool {
        match &self.peek_at(1).kind {
            TokenKind::RBrace => true,
            TokenKind::String(_) | TokenKind::InterpString(_) | TokenKind::Int(_) => {
                self.peek_at(2).kind == TokenKind::Colon
            }
            TokenKind::Ident(_) => self.peek_at(2).kind == TokenKind::Colon,
            _ => false,
        }
    }

    fn parse_map_literal(&mut self) -> Result<Expr, SapphireError> {
        let span = self.expect(TokenKind::LBrace, "'{'")?.span;
        let mut entries = Vec::new();
        let prev = self.allow_struct_literal;
        self.allow_struct_literal = true;
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            let key = match self.peek().kind.clone() {
                TokenKind::Ident(name) if self.peek_at(1).kind == TokenKind::Colon => {
                    let kspan = self.advance().span;
                    Expr::new(ExprKind::String(name), kspan)
                }
                _ => self.parse_expr()?,
            };
            self.expect(TokenKind::Colon, "':'")?;
            let val = self.parse_expr()?;
            entries.push((key, val));
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.allow_struct_literal = prev;
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(Expr::new(ExprKind::Map(entries), span))
    }

    fn parse_struct_init(&mut self, name: String, span: Span) -> Result<Expr, SapphireError> {
        self.expect(TokenKind::LBrace, "'{'")?;
        let mut fields = Vec::new();
        let prev = self.allow_struct_literal;
        self.allow_struct_literal = true;
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            let (fname, fspan) = self.expect_ident("field name")?;
            let value = if self.match_kind(&TokenKind::Colon) {
                self.parse_expr()?
            } else {
                // Shorthand: Player { name, hp }
                Expr::new(ExprKind::Ident(fname.clone()), fspan)
            };
            fields.push((fname, value));
            if !self.match_kind(&TokenKind::Comma) {
                break;
            }
        }
        self.allow_struct_literal = prev;
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(Expr::new(ExprKind::StructInit { name, fields }, span))
    }

    fn parse_closure(&mut self, zero_args: bool) -> Result<Expr, SapphireError> {
        let span = self.advance().span;
        let mut params = Vec::new();
        if !zero_args {
            while !matches!(self.peek().kind, TokenKind::Bar | TokenKind::Eof) {
                let (pname, _) = self.expect_ident("closure parameter")?;
                let type_ann = if self.match_kind(&TokenKind::Colon) {
                    Some(self.parse_type_ann()?)
                } else {
                    None
                };
                params.push(Param {
                    name: pname,
                    type_ann,
                });
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::Bar, "'|'")?;
        }
        let body = if self.peek().kind == TokenKind::LBrace && !self.looks_like_map_literal() {
            let bspan = self.peek().span;
            Expr::new(ExprKind::Block(self.parse_block()?), bspan)
        } else {
            self.parse_expr()?
        };
        Ok(Expr::new(
            ExprKind::Closure {
                params,
                body: Box::new(body),
            },
            span,
        ))
    }

    fn parse_if_expr(&mut self) -> Result<Expr, SapphireError> {
        let span = self.expect(TokenKind::If, "'if'")?.span;
        let cond = self.parse_expr_no_struct()?;
        let then_branch = self.parse_block()?;
        let else_branch = if self.match_kind(&TokenKind::Else) {
            if self.peek().kind == TokenKind::If {
                Some(Box::new(self.parse_if_expr()?))
            } else {
                let espan = self.peek().span;
                Some(Box::new(Expr::new(
                    ExprKind::Block(self.parse_block()?),
                    espan,
                )))
            }
        } else {
            None
        };
        Ok(Expr::new(
            ExprKind::If {
                cond: Box::new(cond),
                then_branch,
                else_branch,
            },
            span,
        ))
    }

    fn parse_match_expr(&mut self) -> Result<Expr, SapphireError> {
        let span = self.expect(TokenKind::Match, "'match'")?.span;
        let scrutinee = self.parse_expr_no_struct()?;
        self.expect(TokenKind::LBrace, "'{'")?;
        let mut arms = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
            let arm_span = self.peek().span;
            let pattern = self.parse_pattern()?;
            let guard = if self.match_kind(&TokenKind::If) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            self.expect(TokenKind::FatArrow, "'=>'")?;
            let body = self.parse_expr()?;
            let is_block = matches!(
                body.kind,
                ExprKind::Block(_) | ExprKind::If { .. } | ExprKind::Match { .. }
            );
            arms.push(MatchArm {
                pattern,
                guard,
                body,
                span: arm_span,
            });
            if !self.match_kind(&TokenKind::Comma)
                && !is_block
                && !matches!(self.peek().kind, TokenKind::RBrace)
            {
                return Err(SapphireError::parse(
                    "expected ',' or '}' after match arm",
                    self.peek().span,
                ));
            }
        }
        self.expect(TokenKind::RBrace, "'}'")?;
        Ok(Expr::new(
            ExprKind::Match {
                scrutinee: Box::new(scrutinee),
                arms,
            },
            span,
        ))
    }

    fn parse_pattern(&mut self) -> Result<Pattern, SapphireError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Minus => {
                self.advance();
                match self.peek().kind {
                    TokenKind::Int(n) => {
                        self.advance();
                        self.maybe_parse_range_pattern(-n)
                    }
                    TokenKind::Float(f) => {
                        self.advance();
                        Ok(Pattern::Float(-f))
                    }
                    _ => Err(SapphireError::parse(
                        "expected numeric literal after '-' in pattern",
                        self.peek().span,
                    )),
                }
            }
            TokenKind::Int(n) => {
                self.advance();
                self.maybe_parse_range_pattern(n)
            }
            TokenKind::Float(f) => {
                self.advance();
                Ok(Pattern::Float(f))
            }
            TokenKind::True => {
                self.advance();
                Ok(Pattern::Bool(true))
            }
            TokenKind::False => {
                self.advance();
                Ok(Pattern::Bool(false))
            }
            TokenKind::String(s) => {
                self.advance();
                Ok(Pattern::String(s))
            }
            TokenKind::Nil => {
                self.advance();
                Ok(Pattern::Nil)
            }
            TokenKind::Ident(name) => {
                self.advance();
                if name == "_" {
                    return Ok(Pattern::Wildcard);
                }
                if self.match_kind(&TokenKind::ColonColon) {
                    let (variant, _) = self.expect_ident("enum variant")?;
                    let bindings = self.parse_pattern_bindings()?;
                    return Ok(Pattern::Variant {
                        enum_name: Some(name),
                        variant,
                        bindings,
                    });
                }
                if self.peek().kind == TokenKind::LParen {
                    let bindings = self.parse_pattern_bindings()?;
                    return Ok(Pattern::Variant {
                        enum_name: None,
                        variant: name,
                        bindings,
                    });
                }
                Ok(Pattern::Ident(name))
            }
            _ => Err(SapphireError::parse(
                format!("unexpected token {:?} in pattern", tok.kind),
                tok.span,
            )),
        }
    }

    fn maybe_parse_range_pattern(&mut self, start: i64) -> Result<Pattern, SapphireError> {
        let inclusive = match self.peek().kind {
            TokenKind::DotDot => false,
            TokenKind::DotDotEq => true,
            _ => return Ok(Pattern::Int(start)),
        };
        self.advance();
        let neg = self.match_kind(&TokenKind::Minus);
        match self.peek().kind {
            TokenKind::Int(n) => {
                self.advance();
                let end = if neg { -n } else { n };
                Ok(Pattern::Range {
                    start,
                    end,
                    inclusive,
                })
            }
            _ => Err(SapphireError::parse(
                "expected integer literal at end of range pattern",
                self.peek().span,
            )),
        }
    }

    fn parse_pattern_bindings(&mut self) -> Result<Vec<Pattern>, SapphireError> {
        let mut bindings = Vec::new();
        if self.match_kind(&TokenKind::LParen) {
            while !matches!(self.peek().kind, TokenKind::RParen | TokenKind::Eof) {
                bindings.push(self.parse_pattern()?);
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen, "')'")?;
        }
        Ok(bindings)
    }
}
