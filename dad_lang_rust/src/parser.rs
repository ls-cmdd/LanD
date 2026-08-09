// المحلل النحوي (Parser) للغة ضاد.
use crate::ast::*;
use crate::lexer::{Token, TokenKind};
use std::rc::Rc;

#[derive(Debug)]
pub struct ParseError {
    pub message: String,
    pub line: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "خطأ نحوي في السطر {}: {}", self.line, self.message)
    }
}

type PResult<T> = Result<T, ParseError>;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn advance(&mut self) -> Token {
        let tok = self.tokens[self.pos.min(self.tokens.len() - 1)].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.current().kind) == std::mem::discriminant(kind)
    }

    fn expect(&mut self, kind: TokenKind, msg: &str) -> PResult<Token> {
        if self.check(&kind) {
            Ok(self.advance())
        } else {
            Err(ParseError {
                message: format!("{} (وُجد: {:?})", msg, self.current().kind),
                line: self.current().line,
            })
        }
    }

    fn expect_ident(&mut self) -> PResult<String> {
        match self.current().kind.clone() {
            TokenKind::Ident(name) => {
                self.advance();
                Ok(name)
            }
            other => Err(ParseError {
                message: format!("كنت أتوقع معرِّفًا (اسمًا) لكن وجدت {:?}", other),
                line: self.current().line,
            }),
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(&TokenKind::Newline) {
            self.advance();
        }
    }

    pub fn parse_program(&mut self) -> PResult<Vec<Stmt>> {
        let mut stmts = Vec::new();
        self.skip_newlines();
        while !self.check(&TokenKind::Eof) {
            stmts.push(self.parse_statement()?);
            self.skip_newlines();
        }
        Ok(stmts)
    }

    fn parse_block(&mut self) -> PResult<Vec<Stmt>> {
        if self.check(&TokenKind::Newline) {
            self.advance();
        }
        self.skip_newlines();
        self.expect(TokenKind::Indent, "كنت أتوقع بداية كتلة مُزاحة (indented block)")?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::Dedent) && !self.check(&TokenKind::Eof) {
            self.skip_newlines();
            if self.check(&TokenKind::Dedent) || self.check(&TokenKind::Eof) {
                break;
            }
            stmts.push(self.parse_statement()?);
            self.skip_newlines();
        }
        self.expect(TokenKind::Dedent, "كنت أتوقع نهاية الكتلة (dedent)")?;
        Ok(stmts)
    }

    fn parse_statement(&mut self) -> PResult<Stmt> {
        match &self.current().kind {
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::For => self.parse_for(),
            TokenKind::Def => self.parse_funcdef(),
            TokenKind::Class => self.parse_classdef(),
            TokenKind::Return => self.parse_return(),
            TokenKind::Break => {
                self.advance();
                self.expect(TokenKind::Newline, "كنت أتوقع نهاية السطر بعد 'توقف'")?;
                Ok(Stmt::Break)
            }
            TokenKind::Continue => {
                self.advance();
                self.expect(TokenKind::Newline, "كنت أتوقع نهاية السطر بعد 'استمر'")?;
                Ok(Stmt::Continue)
            }
            TokenKind::Try => self.parse_try(),
            TokenKind::Raise => self.parse_raise(),
            _ => self.parse_expr_statement(),
        }
    }

    fn parse_if(&mut self) -> PResult<Stmt> {
        self.advance(); // إذا
        let cond = self.parse_expression()?;
        self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد شرط 'إذا'")?;
        let body = self.parse_block()?;
        let mut branches = vec![(cond, body)];
        while self.check(&TokenKind::Elif) {
            self.advance();
            let c = self.parse_expression()?;
            self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد 'وإلا_إذا'")?;
            let b = self.parse_block()?;
            branches.push((c, b));
        }
        let else_body = if self.check(&TokenKind::Else) {
            self.advance();
            self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد 'وإلا'")?;
            Some(self.parse_block()?)
        } else {
            None
        };
        Ok(Stmt::If(branches, else_body))
    }

    fn parse_while(&mut self) -> PResult<Stmt> {
        self.advance();
        let cond = self.parse_expression()?;
        self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد شرط 'طالما'")?;
        let body = self.parse_block()?;
        Ok(Stmt::While(cond, body))
    }

    fn parse_for(&mut self) -> PResult<Stmt> {
        self.advance();
        let name = self.expect_ident()?;
        self.expect(TokenKind::In, "كنت أتوقع 'في' في حلقة 'لكل'")?;
        let iterable = self.parse_expression()?;
        self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد حلقة 'لكل'")?;
        let body = self.parse_block()?;
        Ok(Stmt::For(name, iterable, body))
    }

    fn parse_funcdef(&mut self) -> PResult<Stmt> {
        self.advance();
        let name = self.expect_ident()?;
        self.expect(TokenKind::LParen, "كنت أتوقع '(' بعد اسم الدالة")?;
        let mut params = Vec::new();
        let mut defaults = Vec::new();
        while !self.check(&TokenKind::RParen) {
            let p_name = self.expect_ident()?;
            params.push(p_name);
            if self.check(&TokenKind::Assign) {
                self.advance();
                defaults.push(Some(self.parse_expression()?));
            } else {
                defaults.push(None);
            }
            if self.check(&TokenKind::Comma) {
                self.advance();
            }
        }
        self.expect(TokenKind::RParen, "كنت أتوقع ')' بعد معطيات الدالة")?;
        if self.check(&TokenKind::Arrow) {
            self.advance();
            let _ = self.expect_ident()?; // تلميح النوع المُرجَع: يُقرأ ويُتجاهل
        }
        self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد تعريف الدالة")?;
        let body = self.parse_block()?;
        Ok(Stmt::FuncDef(Rc::new(FuncDecl { name, params, defaults, body })))
    }

    fn parse_classdef(&mut self) -> PResult<Stmt> {
        self.advance();
        let name = self.expect_ident()?;
        let mut base = None;
        if self.check(&TokenKind::LParen) {
            self.advance();
            if !self.check(&TokenKind::RParen) {
                base = Some(self.expect_ident()?);
            }
            self.expect(TokenKind::RParen, "كنت أتوقع ')' بعد اسم الصنف الأب")?;
        }
        self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد تعريف الصنف")?;
        let body = self.parse_block()?;
        Ok(Stmt::ClassDef(name, base, body))
    }

    fn parse_return(&mut self) -> PResult<Stmt> {
        self.advance();
        let value = if self.check(&TokenKind::Newline) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect(TokenKind::Newline, "كنت أتوقع نهاية السطر بعد 'أرجع'")?;
        Ok(Stmt::Return(value))
    }

    fn parse_try(&mut self) -> PResult<Stmt> {
        self.advance();
        self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد 'حاول'")?;
        let try_body = self.parse_block()?;
        let mut except_clauses = Vec::new();
        while self.check(&TokenKind::Except) {
            self.advance();
            let mut exc_name = None;
            let mut as_name = None;
            if !self.check(&TokenKind::Colon) {
                exc_name = Some(self.expect_ident()?);
                if self.check(&TokenKind::As) {
                    self.advance();
                    as_name = Some(self.expect_ident()?);
                }
            }
            self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد 'عدا'")?;
            let body = self.parse_block()?;
            except_clauses.push(ExceptClause { exc_name, as_name, body });
        }
        let finally_body = if self.check(&TokenKind::Finally) {
            self.advance();
            self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد 'أخيرًا'")?;
            Some(self.parse_block()?)
        } else {
            None
        };
        Ok(Stmt::Try(try_body, except_clauses, finally_body))
    }

    fn parse_raise(&mut self) -> PResult<Stmt> {
        self.advance();
        let value = if self.check(&TokenKind::Newline) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect(TokenKind::Newline, "كنت أتوقع نهاية السطر بعد 'ارفع'")?;
        Ok(Stmt::Raise(value))
    }

    fn parse_expr_statement(&mut self) -> PResult<Stmt> {
        let expr = self.parse_expression()?;
        let op = match &self.current().kind {
            TokenKind::Assign => Some("="),
            TokenKind::PlusAssign => Some("+="),
            TokenKind::MinusAssign => Some("-="),
            TokenKind::StarAssign => Some("*="),
            TokenKind::SlashAssign => Some("/="),
            _ => None,
        };
        if let Some(op_str) = op {
            self.advance();
            let value = self.parse_expression()?;
            self.expect(TokenKind::Newline, "كنت أتوقع نهاية السطر بعد الإسناد")?;
            return Ok(Stmt::Assign(expr, op_str.to_string(), value));
        }
        self.expect(TokenKind::Newline, "كنت أتوقع نهاية السطر بعد العبارة")?;
        Ok(Stmt::ExprStmt(expr))
    }

    // ---------- التعابير ----------
    fn parse_expression(&mut self) -> PResult<Expr> {
        self.parse_lambda()
    }

    fn parse_lambda(&mut self) -> PResult<Expr> {
        if self.check(&TokenKind::Lambda) {
            self.advance();
            let mut params = Vec::new();
            while !self.check(&TokenKind::Colon) {
                params.push(self.expect_ident()?);
                if self.check(&TokenKind::Comma) {
                    self.advance();
                }
            }
            self.expect(TokenKind::Colon, "كنت أتوقع ':' بعد معطيات لامدا")?;
            let body = self.parse_or()?;
            return Ok(Expr::Lambda(params, Box::new(body)));
        }
        self.parse_or()
    }

    fn parse_or(&mut self) -> PResult<Expr> {
        let mut left = self.parse_and()?;
        while self.check(&TokenKind::Or) {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::Logical("or".to_string(), Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> PResult<Expr> {
        let mut left = self.parse_not()?;
        while self.check(&TokenKind::And) {
            self.advance();
            let right = self.parse_not()?;
            left = Expr::Logical("and".to_string(), Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> PResult<Expr> {
        if self.check(&TokenKind::Not) {
            self.advance();
            let operand = self.parse_not()?;
            return Ok(Expr::Unary("not".to_string(), Box::new(operand)));
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> PResult<Expr> {
        let mut left = self.parse_add_sub()?;
        loop {
            let op = match &self.current().kind {
                TokenKind::EqEq => Some("=="),
                TokenKind::NotEq => Some("!="),
                TokenKind::Lt => Some("<"),
                TokenKind::Gt => Some(">"),
                TokenKind::Le => Some("<="),
                TokenKind::Ge => Some(">="),
                _ => None,
            };
            match op {
                Some(op_str) => {
                    self.advance();
                    let right = self.parse_add_sub()?;
                    left = Expr::Binary(op_str.to_string(), Box::new(left), Box::new(right));
                }
                None => break,
            }
        }
        Ok(left)
    }

    fn parse_add_sub(&mut self) -> PResult<Expr> {
        let mut left = self.parse_mul_div()?;
        loop {
            let op = match &self.current().kind {
                TokenKind::Plus => Some("+"),
                TokenKind::Minus => Some("-"),
                _ => None,
            };
            match op {
                Some(op_str) => {
                    self.advance();
                    let right = self.parse_mul_div()?;
                    left = Expr::Binary(op_str.to_string(), Box::new(left), Box::new(right));
                }
                None => break,
            }
        }
        Ok(left)
    }

    fn parse_mul_div(&mut self) -> PResult<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match &self.current().kind {
                TokenKind::Star => Some("*"),
                TokenKind::Slash => Some("/"),
                TokenKind::Percent => Some("%"),
                TokenKind::FloorDiv => Some("//"),
                _ => None,
            };
            match op {
                Some(op_str) => {
                    self.advance();
                    let right = self.parse_unary()?;
                    left = Expr::Binary(op_str.to_string(), Box::new(left), Box::new(right));
                }
                None => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> PResult<Expr> {
        match &self.current().kind {
            TokenKind::Minus => {
                self.advance();
                let operand = self.parse_unary()?;
                Ok(Expr::Unary("-".to_string(), Box::new(operand)))
            }
            TokenKind::Plus => {
                self.advance();
                let operand = self.parse_unary()?;
                Ok(Expr::Unary("+".to_string(), Box::new(operand)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> PResult<Expr> {
        let left = self.parse_postfix()?;
        if self.check(&TokenKind::Pow) {
            self.advance();
            let right = self.parse_unary()?; // يمين-ترابطي
            return Ok(Expr::Binary("**".to_string(), Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn parse_postfix(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.check(&TokenKind::LParen) {
                self.advance();
                let mut args = Vec::new();
                while !self.check(&TokenKind::RParen) {
                    args.push(self.parse_expression()?);
                    if self.check(&TokenKind::Comma) {
                        self.advance();
                    }
                }
                self.expect(TokenKind::RParen, "كنت أتوقع ')' بعد معطيات الاستدعاء")?;
                expr = Expr::Call(Box::new(expr), args);
            } else if self.check(&TokenKind::LBracket) {
                self.advance();
                let index = self.parse_expression()?;
                self.expect(TokenKind::RBracket, "كنت أتوقع ']' بعد الفهرس")?;
                expr = Expr::Index(Box::new(expr), Box::new(index));
            } else if self.check(&TokenKind::Dot) {
                self.advance();
                let name = self.expect_ident()?;
                expr = Expr::Attribute(Box::new(expr), name);
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> PResult<Expr> {
        let tok = self.current().clone();
        match tok.kind {
            TokenKind::Number(v) => {
                self.advance();
                Ok(Expr::Number(v))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Str(s))
            }
            TokenKind::TrueLit => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokenKind::FalseLit => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokenKind::NoneLit => {
                self.advance();
                Ok(Expr::NoneLit)
            }
            TokenKind::Ident(name) => {
                self.advance();
                Ok(Expr::Ident(name))
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen, "كنت أتوقع ')' لإغلاق القوس")?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                self.advance();
                let mut elements = Vec::new();
                while !self.check(&TokenKind::RBracket) {
                    elements.push(self.parse_expression()?);
                    if self.check(&TokenKind::Comma) {
                        self.advance();
                    }
                }
                self.expect(TokenKind::RBracket, "كنت أتوقع ']' لإغلاق القائمة")?;
                Ok(Expr::ListLit(elements))
            }
            TokenKind::LBrace => {
                self.advance();
                let mut pairs = Vec::new();
                while !self.check(&TokenKind::RBrace) {
                    let key = self.parse_expression()?;
                    self.expect(TokenKind::Colon, "كنت أتوقع ':' بين مفتاح وقيمة في القاموس")?;
                    let value = self.parse_expression()?;
                    pairs.push((key, value));
                    if self.check(&TokenKind::Comma) {
                        self.advance();
                    }
                }
                self.expect(TokenKind::RBrace, "كنت أتوقع '}' لإغلاق القاموس")?;
                Ok(Expr::DictLit(pairs))
            }
            other => Err(ParseError {
                message: format!("تعبير غير متوقع: {:?}", other),
                line: tok.line,
            }),
        }
    }
}

pub fn parse(source: &str) -> Result<Vec<Stmt>, String> {
    let tokens = crate::lexer::tokenize(source).map_err(|e| e.to_string())?;
    let mut parser = Parser::new(tokens);
    parser.parse_program().map_err(|e| e.to_string())
}
