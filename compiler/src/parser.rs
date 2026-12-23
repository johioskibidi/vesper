//! Recursive-descent parser for Vesper.

use crate::ast::*;
use crate::lexer::{lex, TokKind, Token};

#[derive(Debug, Clone)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    allow_struct_lit: bool,
    depth: usize,
}

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Parser { toks, pos: 0, allow_struct_lit: true, depth: 0 }
    }

    fn err<T>(&self, msg: &str) -> Result<T, ParseError> {
        let t = &self.toks[self.pos.min(self.toks.len().saturating_sub(1))];
        Err(ParseError { line: t.line, col: t.col, message: msg.to_string() })
    }

    fn peek(&self) -> &TokKind {
        &self.toks[self.pos.min(self.toks.len() - 1)].kind
    }

    fn peek_at(&self, off: usize) -> &TokKind {
        let idx = (self.pos + off).min(self.toks.len() - 1);
        &self.toks[idx].kind
    }

    fn line(&self) -> usize {
        self.toks[self.pos.min(self.toks.len() - 1)].line
    }

    fn advance(&mut self) -> Token {
        let t = self.toks[self.pos.min(self.toks.len() - 1)].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn at(&self, k: &TokKind) -> bool {
        self.peek() == k
    }

    fn eat(&mut self, k: &TokKind) -> bool {
        if self.at(k) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, k: &TokKind, what: &str) -> Result<Token, ParseError> {
        if self.at(k) {
            Ok(self.advance())
        } else {
            self.err(&format!("expected {}, found {}", what, tok_desc(self.peek())))
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), TokKind::Newline) {
            self.advance();
        }
    }

    fn skip_seps(&mut self) {
        while matches!(self.peek(), TokKind::Newline | TokKind::Semi) {
            self.advance();
        }
    }

    fn skip_body_seps(&mut self) {
        while matches!(self.peek(), TokKind::Newline | TokKind::Semi | TokKind::Comma) {
            self.advance();
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<String, ParseError> {
        match self.peek().clone() {
            TokKind::Ident(s) => {
                self.advance();
                Ok(s)
            }
            _ => self.err(&format!("expected {}, found {}", what, tok_desc(self.peek()))),
        }
    }

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        let mut program = Program { imports: vec![], items: vec![], stmts: vec![] };
        loop {
            self.skip_seps();
            if self.at(&TokKind::Eof) {
                break;
            }
            let line = self.line();
            if self.eat(&TokKind::Import) {
                let path = match self.peek().clone() {
                    TokKind::Str(s) => {
                        self.advance();
                        s
                    }
                    _ => return self.err("expected a quoted module path after import"),
                };
                // Optional trailing `as name` is accepted for readability; modules merge symbols.
                if self.eat(&TokKind::As) {
                    let _ = self.expect_ident("module alias")?;
                }
                program.imports.push((path, line));
                self.skip_seps();
                continue;
            }

            let mut is_pub = false;
            let mut is_async = false;
            loop {
                if self.eat(&TokKind::Pub) {
                    is_pub = true;
                } else if self.at(&TokKind::Async) && matches!(self.peek_at(1), TokKind::Fn) {
                    self.advance();
                    is_async = true;
                } else if self.eat(&TokKind::Static) {
                    // accepted modifier; functions are static by default
                } else {
                    break;
                }
            }

            match self.peek() {
                TokKind::Fn => {
                    let f = self.parse_fn_after_mods(is_async, is_pub)?;
                    program.items.push(Item::Fn(f));
                }
                TokKind::Async if is_async => {
                    return self.err("unexpected async modifier");
                }
                TokKind::Struct => {
                    if is_async || is_pub {
                        return self.err("modifiers are not allowed on struct declarations");
                    }
                    let s = self.parse_struct()?;
                    program.items.push(Item::Struct(s));
                }
                TokKind::Class => {
                    if is_async || is_pub {
                        return self.err("modifiers are not allowed on class declarations");
                    }
                    let c = self.parse_class()?;
                    program.items.push(Item::Class(c));
                }
                TokKind::Interface => {
                    if is_async || is_pub {
                        return self.err("modifiers are not allowed on interface declarations");
                    }
                    let i = self.parse_interface()?;
                    program.items.push(Item::Interface(i));
                }
                TokKind::Enum | TokKind::Match => {
                    return self.err("this form is reserved in Vesper and not implemented in v0.1");
                }
                _ => {
                    if is_async || is_pub {
                        return self.err("expected a function declaration after modifier");
                    }
                    let st = self.parse_stmt()?;
                    program.stmts.push(st);
                }
            }
        }
        Ok(program)
    }

    fn parse_fn_after_mods(&mut self, is_async: bool, is_pub: bool) -> Result<FnDef, ParseError> {
        let line = self.line();
        self.expect(&TokKind::Fn, "'fn'")?;
        let name = match self.peek().clone() {
            TokKind::Ident(s) => {
                self.advance();
                s
            }
            TokKind::SelfKw => {
                self.advance();
                "self".to_string()
            }
            _ => return self.err("expected function name"),
        };
        let type_params = if self.at(&TokKind::Lt) { self.parse_type_param_names()? } else { vec![] };
        let params = self.parse_params()?;
        let ret = if self.eat(&TokKind::Arrow) {
            self.skip_newlines();
            Some(self.parse_type()?)
        } else {
            None
        };
        let body = self.parse_block()?;
        Ok(FnDef { name, type_params, params, ret, body, is_async, is_pub, line })
    }

    fn parse_type_param_names(&mut self) -> Result<Vec<String>, ParseError> {
        self.expect(&TokKind::Lt, "'<'")?;
        let mut names = vec![];
        loop {
            self.skip_newlines();
            if self.eat_gt() {
                break;
            }
            let name = self.expect_ident("type parameter name")?;
            // Optional trait bounds are parsed and checked later; currently ignored as constraints.
            if self.eat(&TokKind::Colon) {
                let _ = self.parse_type()?;
                while self.eat(&TokKind::Plus) {
                    let _ = self.parse_type()?;
                }
            }
            names.push(name);
            self.skip_newlines();
            if self.eat(&TokKind::Comma) {
                continue;
            }
            if self.eat_gt() {
                break;
            }
            return self.err("expected ',' or '>' in type parameter list");
        }
        Ok(names)
    }

    fn eat_gt(&mut self) -> bool {
        match self.peek() {
            TokKind::Gt => {
                self.advance();
                true
            }
            TokKind::Shr => {
                // Split `>>` into a consumed `>` and a remaining `>`.
                let t = self.toks[self.pos].clone();
                self.toks[self.pos] = Token { kind: TokKind::Gt, line: t.line, col: t.col + 1 };
                true
            }
            _ => false,
        }
    }

    fn parse_type_args(&mut self) -> Result<Vec<AstType>, ParseError> {
        self.expect(&TokKind::Lt, "'<'")?;
        let mut args = vec![];
        loop {
            self.skip_newlines();
            if self.eat_gt() {
                break;
            }
            args.push(self.parse_type()?);
            self.skip_newlines();
            if self.eat(&TokKind::Comma) {
                continue;
            }
            if self.eat_gt() {
                break;
            }
            return self.err("expected ',' or '>' in type arguments");
        }
        Ok(args)
    }

    fn parse_type(&mut self) -> Result<AstType, ParseError> {
        if self.eat(&TokKind::Star) {
            return Ok(AstType::Ptr(Box::new(self.parse_type()?)));
        }
        let name = match self.peek().clone() {
            TokKind::Ident(s) => {
                self.advance();
                s
            }
            TokKind::SelfKw => {
                self.advance();
                "Self".to_string()
            }
            _ => return self.err("expected a type name"),
        };
        let mut args = vec![];
        if self.at(&TokKind::Lt) {
            args = self.parse_type_args()?;
        }
        Ok(AstType::Named(name, args))
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, ParseError> {
        self.expect(&TokKind::LParen, "'('")?;
        let mut params = vec![];
        loop {
            self.skip_newlines();
            if self.eat(&TokKind::RParen) {
                break;
            }
            let line = self.line();
            let name = match self.peek().clone() {
                TokKind::Ident(s) => {
                    self.advance();
                    s
                }
                TokKind::SelfKw => {
                    self.advance();
                    "self".to_string()
                }
                _ => return self.err("expected parameter name"),
            };
            let ty = if self.eat(&TokKind::Colon) {
                Some(self.parse_type()?)
            } else {
                None
            };
            let default = if self.eat(&TokKind::Eq) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            params.push(Param { name, ty, default, line });
            self.skip_newlines();
            if self.eat(&TokKind::Comma) {
                continue;
            }
            if self.eat(&TokKind::RParen) {
                break;
            }
            return self.err("expected ',' or ')' in parameter list");
        }
        Ok(params)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, ParseError> {
        self.skip_newlines();
        self.expect(&TokKind::LBrace, "'{'")?;
        let mut stmts = vec![];
        loop {
            self.skip_seps();
            if self.eat(&TokKind::RBrace) {
                break;
            }
            if self.at(&TokKind::Eof) {
                return self.err("expected '}' to close block");
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_struct(&mut self) -> Result<StructDef, ParseError> {
        let line = self.line();
        self.expect(&TokKind::Struct, "'struct'")?;
        let name = self.expect_ident("struct name")?;
        let type_params = if self.at(&TokKind::Lt) { self.parse_type_param_names()? } else { vec![] };
        self.skip_newlines();
        self.expect(&TokKind::LBrace, "'{'")?;
        let fields = self.parse_fields()?;
        Ok(StructDef { name, type_params, fields, line })
    }

    fn parse_fields(&mut self) -> Result<Vec<FieldDef>, ParseError> {
        let mut fields = vec![];
        loop {
            self.skip_body_seps();
            if self.eat(&TokKind::RBrace) {
                break;
            }
            if self.at(&TokKind::Eof) {
                return self.err("expected '}' to close field list");
            }
            let line = self.line();
            let mut _pub = false;
            if self.eat(&TokKind::Pub) {
                _pub = true;
            }
            let name = self.expect_ident("field name")?;
            let ty = if self.eat(&TokKind::Colon) {
                Some(self.parse_type()?)
            } else {
                None
            };
            let default = if self.eat(&TokKind::Eq) {
                Some(self.parse_expr()?)
            } else {
                None
            };
            if ty.is_none() && default.is_none() {
                return self.err("a field needs a type, a default value, or both");
            }
            fields.push(FieldDef { name, ty, default, line });
            self.skip_newlines();
            let _ = self.eat(&TokKind::Comma) || self.eat(&TokKind::Semi);
        }
        Ok(fields)
    }

    fn parse_class(&mut self) -> Result<ClassDef, ParseError> {
        let line = self.line();
        self.expect(&TokKind::Class, "'class'")?;
        let name = self.expect_ident("class name")?;
        let type_params = if self.at(&TokKind::Lt) { self.parse_type_param_names()? } else { vec![] };
        let mut extends = None;
        let mut implements = vec![];
        if self.eat(&TokKind::Extends) {
            extends = Some(self.parse_type()?);
        }
        if self.eat(&TokKind::Implements) {
            loop {
                implements.push(self.expect_ident("interface name")?);
                if !self.eat(&TokKind::Comma) {
                    break;
                }
            }
        }
        self.skip_newlines();
        self.expect(&TokKind::LBrace, "'{'")?;
        let mut fields = vec![];
        let mut methods = vec![];
        loop {
            self.skip_body_seps();
            if self.eat(&TokKind::RBrace) {
                break;
            }
            if self.at(&TokKind::Eof) {
                return self.err("expected '}' to close class body");
            }
            let mut is_pub = false;
            let mut is_async = false;
            loop {
                if self.eat(&TokKind::Pub) {
                    is_pub = true;
                } else if self.eat(&TokKind::Static) {
                    // static marker accepted; methods are namespaced by class
                } else if self.at(&TokKind::Async) && matches!(self.peek_at(1), TokKind::Fn) {
                    self.advance();
                    is_async = true;
                } else {
                    break;
                }
            }
            if self.eat(&TokKind::Fn) {
                let mline = self.line();
                let mname = match self.peek().clone() {
                    TokKind::Ident(s) => {
                        self.advance();
                        s
                    }
                    TokKind::SelfKw => {
                        self.advance();
                        "self".to_string()
                    }
                    _ => return self.err("expected method name"),
                };
                let mtp = if self.at(&TokKind::Lt) { self.parse_type_param_names()? } else { vec![] };
                let params = self.parse_params()?;
                let ret = if self.eat(&TokKind::Arrow) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let body = self.parse_block()?;
                methods.push(MethodDef {
                    name: mname,
                    type_params: mtp,
                    params,
                    ret,
                    body,
                    is_async,
                    line: mline,
                });
            } else {
                if is_async {
                    return self.err("expected method after async");
                }
                let _ = is_pub;
                let fline = self.line();
                let fname = self.expect_ident("field or method name")?;
                let ty = if self.eat(&TokKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let default = if self.eat(&TokKind::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                if ty.is_none() && default.is_none() {
                    return self.err("a field needs a type, a default value, or both");
                }
                fields.push(FieldDef { name: fname, ty, default, line: fline });
                self.skip_newlines();
                let _ = self.eat(&TokKind::Comma) || self.eat(&TokKind::Semi);
            }
        }
        Ok(ClassDef { name, type_params, extends, implements, fields, methods, line })
    }

    fn parse_interface(&mut self) -> Result<InterfaceDef, ParseError> {
        let line = self.line();
        self.expect(&TokKind::Interface, "'interface'")?;
        let name = self.expect_ident("interface name")?;
        self.skip_newlines();
        self.expect(&TokKind::LBrace, "'{'")?;
        let mut methods = vec![];
        loop {
            self.skip_body_seps();
            if self.eat(&TokKind::RBrace) {
                break;
            }
            if self.at(&TokKind::Eof) {
                return self.err("expected '}' to close interface body");
            }
            let _ = self.eat(&TokKind::Pub);
            self.expect(&TokKind::Fn, "'fn'")?;
            let mline = self.line();
            let mname = self.expect_ident("interface method name")?;
            let params = self.parse_params()?;
            if self.eat(&TokKind::Arrow) {
                let _ = self.parse_type()?;
            }
            if self.at(&TokKind::LBrace) {
                let _ = self.parse_block()?;
            } else {
                let _ = self.eat(&TokKind::Semi);
            }
            methods.push((mname, params.len()));
            let _ = mline;
        }
        Ok(InterfaceDef { name, methods, line })
    }

    fn parse_stmt(&mut self) -> Result<Stmt, ParseError> {
        let line = self.line();
        match self.peek() {
            TokKind::Let | TokKind::Var => {
                let mutable = self.at(&TokKind::Var);
                self.advance();
                let name = self.expect_ident("variable name")?;
                let ty = if self.eat(&TokKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let init = if self.eat(&TokKind::Eq) {
                    Some(self.parse_expr()?)
                } else {
                    None
                };
                Ok(Stmt::Let { name, ty, init, mutable, line })
            }
            TokKind::Const => {
                self.advance();
                let name = self.expect_ident("constant name")?;
                let ty = if self.eat(&TokKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                self.expect(&TokKind::Eq, "'='")?;
                let init = self.parse_expr()?;
                Ok(Stmt::Const { name, ty, init, line })
            }
            TokKind::Return => {
                self.advance();
                let value = if matches!(self.peek(), TokKind::Newline | TokKind::Semi | TokKind::RBrace | TokKind::Eof) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                Ok(Stmt::Return { value, line })
            }
            TokKind::If => self.parse_if(),
            TokKind::While => {
                self.advance();
                let cond = self.parse_condition()?;
                let body = self.parse_block()?;
                Ok(Stmt::While { cond, body, line })
            }
            TokKind::Loop => {
                self.advance();
                let body = self.parse_block()?;
                Ok(Stmt::Loop { body, line })
            }
            TokKind::For => {
                self.advance();
                let var = self.expect_ident("loop variable")?;
                self.expect(&TokKind::In, "'in'")?;
                let start = self.parse_expr_no_struct()?;
                let inclusive = if self.eat(&TokKind::DotDotEq) {
                    true
                } else if self.eat(&TokKind::DotDot) {
                    false
                } else {
                    return self.err("expected '..' or '..=' in for range");
                };
                let end = self.parse_expr_no_struct()?;
                let body = self.parse_block()?;
                Ok(Stmt::ForRange { var, start, end, inclusive, body, line })
            }
            TokKind::Break => {
                self.advance();
                Ok(Stmt::Break { line })
            }
            TokKind::Continue => {
                self.advance();
                Ok(Stmt::Continue { line })
            }
            TokKind::Unsafe => {
                self.advance();
                let body = self.parse_block()?;
                Ok(Stmt::Unsafe { body, line })
            }
            TokKind::LBrace => {
                let body = self.parse_block()?;
                Ok(Stmt::Block(body))
            }
            TokKind::Enum | TokKind::Match | TokKind::Try | TokKind::Throw | TokKind::Defer => {
                self.err("this statement is reserved in Vesper and not implemented in v0.1")
            }
            _ => self.parse_simple_stmt(),
        }
    }

    fn parse_condition(&mut self) -> Result<Expr, ParseError> {
        let paren = self.eat(&TokKind::LParen);
        let cond = self.parse_expr_no_struct()?;
        if paren {
            self.skip_newlines();
            self.expect(&TokKind::RParen, "')'")?;
        }
        Ok(cond)
    }

    fn parse_if(&mut self) -> Result<Stmt, ParseError> {
        let line = self.line();
        self.expect(&TokKind::If, "'if'")?;
        let cond = self.parse_condition()?;
        let then = self.parse_block()?;
        self.skip_newlines();
        let els = if self.eat(&TokKind::Else) {
            self.skip_newlines();
            if self.at(&TokKind::If) {
                Some(vec![self.parse_if()?])
            } else {
                Some(self.parse_block()?)
            }
        } else {
            None
        };
        Ok(Stmt::If { cond, then, els, line })
    }

    fn parse_expr_no_struct(&mut self) -> Result<Expr, ParseError> {
        let saved = self.allow_struct_lit;
        self.allow_struct_lit = false;
        let r = self.parse_expr();
        self.allow_struct_lit = saved;
        r
    }

    fn parse_simple_stmt(&mut self) -> Result<Stmt, ParseError> {
        let line = self.line();
        let expr = self.parse_expr()?;
        let op = match self.peek() {
            TokKind::Eq => Some(AssignOp::Set),
            TokKind::PlusEq => Some(AssignOp::Add),
            TokKind::MinusEq => Some(AssignOp::Sub),
            TokKind::StarEq => Some(AssignOp::Mul),
            TokKind::SlashEq => Some(AssignOp::Div),
            TokKind::PercentEq => Some(AssignOp::Mod),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let value = self.parse_expr()?;
            if !is_assignable(&expr) {
                return self.err("left side of assignment is not assignable");
            }
            return Ok(Stmt::Assign { target: expr, op, value, line });
        }
        if self.eat(&TokKind::PlusPlus) {
            if !is_assignable(&expr) {
                return self.err("left side of '++' is not assignable");
            }
            return Ok(Stmt::Assign { target: expr, op: AssignOp::Add, value: Expr::Int(1), line });
        }
        if self.eat(&TokKind::MinusMinus) {
            if !is_assignable(&expr) {
                return self.err("left side of '--' is not assignable");
            }
            return Ok(Stmt::Assign { target: expr, op: AssignOp::Sub, value: Expr::Int(1), line });
        }
        let print = is_bare_print_expr(&expr);
        Ok(Stmt::Expr { expr, print, line })
    }

    pub fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_ternary()
    }

    fn parse_ternary(&mut self) -> Result<Expr, ParseError> {
        let cond = self.parse_binary(1)?;
        if self.eat(&TokKind::Question) {
            let line = self.line();
            self.skip_newlines();
            let then = self.parse_expr()?;
            self.skip_newlines();
            self.expect(&TokKind::Colon, "':' in conditional expression")?;
            self.skip_newlines();
            let els = self.parse_expr()?;
            return Ok(Expr::Ternary { cond: Box::new(cond), then: Box::new(then), els: Box::new(els), line });
        }
        Ok(cond)
    }

    fn bin_op(tok: &TokKind) -> Option<(BinOp, u8, bool)> {
        // (op, precedence, right_assoc)
        Some(match tok {
            TokKind::OrOr => (BinOp::Or, 1, false),
            TokKind::AndAnd => (BinOp::And, 2, false),
            TokKind::Pipe => (BinOp::BitOr, 3, false),
            TokKind::Caret => (BinOp::BitXor, 4, false),
            TokKind::Amp => (BinOp::BitAnd, 5, false),
            TokKind::EqEq => (BinOp::Eq, 6, false),
            TokKind::BangEq => (BinOp::Ne, 6, false),
            TokKind::Lt => (BinOp::Lt, 7, false),
            TokKind::Gt => (BinOp::Gt, 7, false),
            TokKind::LtEq => (BinOp::Le, 7, false),
            TokKind::GtEq => (BinOp::Ge, 7, false),
            TokKind::Shl => (BinOp::Shl, 8, false),
            TokKind::Shr => (BinOp::Shr, 8, false),
            TokKind::Plus => (BinOp::Add, 9, false),
            TokKind::Minus => (BinOp::Sub, 9, false),
            TokKind::Star => (BinOp::Mul, 10, false),
            TokKind::Slash => (BinOp::Div, 10, false),
            TokKind::Percent => (BinOp::Mod, 10, false),
            TokKind::Power => (BinOp::Pow, 11, true),
            _ => return None,
        })
    }

    fn parse_binary(&mut self, min_prec: u8) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_unary()?;
        loop {
            let (op, prec, right_assoc) = match Self::bin_op(self.peek()) {
                Some(v) => v,
                None => break,
            };
            if prec < min_prec {
                break;
            }
            let line = self.line();
            self.advance();
            self.skip_newlines();
            let next_min = if right_assoc { prec } else { prec + 1 };
            let rhs = self.parse_binary(next_min)?;
            lhs = Expr::Binary { op, left: Box::new(lhs), right: Box::new(rhs), line };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        let line = self.line();
        let op = match self.peek() {
            TokKind::Minus => Some(UnOp::Neg),
            TokKind::Bang => Some(UnOp::Not),
            TokKind::Tilde => Some(UnOp::BitNot),
            TokKind::Amp => Some(UnOp::Addr),
            TokKind::Star => Some(UnOp::Deref),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(Expr::Unary { op, expr: Box::new(expr), line });
        }
        if self.eat(&TokKind::Await) {
            let expr = self.parse_unary()?;
            return Ok(Expr::Await { expr: Box::new(expr), line });
        }
        let mut expr = self.parse_postfix()?;
        while self.eat(&TokKind::As) {
            if self.eat(&TokKind::Star) {
                // pointer target resolved by parse_type normally; rebuild `*T`
                let inner = self.parse_type()?;
                let ty = AstType::Ptr(Box::new(inner));
                expr = Expr::Cast { expr: Box::new(expr), ty, line };
            } else {
                let ty = self.parse_type()?;
                expr = Expr::Cast { expr: Box::new(expr), ty, line };
            }
        }
        Ok(expr)
    }

    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_primary()?;
        loop {
            let line = self.line();
            if self.eat(&TokKind::LParen) {
                let args = self.parse_call_args_after_open()?;
                expr = Expr::Call { callee: Box::new(expr), type_args: vec![], args, line };
            } else if self.eat(&TokKind::Dot) {
                let name = self.expect_ident("field or method name")?;
                expr = Expr::Field { obj: Box::new(expr), name, line };
            } else if self.eat(&TokKind::LBracket) {
                self.skip_newlines();
                let index = self.parse_expr()?;
                self.skip_newlines();
                self.expect(&TokKind::RBracket, "']'")?;
                expr = Expr::Index { obj: Box::new(expr), index: Box::new(index), line };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_call_args_after_open(&mut self) -> Result<Vec<CallArg>, ParseError> {
        let mut args = vec![];
        loop {
            self.skip_newlines();
            if self.eat(&TokKind::RParen) {
                break;
            }
            let line = self.line();
            let name = if matches!(self.peek(), TokKind::Ident(_)) && matches!(self.peek_at(1), TokKind::Eq) {
                let n = self.expect_ident("named argument")?;
                self.advance(); // =
                Some(n)
            } else {
                None
            };
            let value = self.parse_expr()?;
            args.push(CallArg { name, value, line });
            self.skip_newlines();
            if self.eat(&TokKind::Comma) {
                continue;
            }
            if self.eat(&TokKind::RParen) {
                break;
            }
            return self.err("expected ',' or ')' in call arguments");
        }
        Ok(args)
    }

    fn try_parse_type_args(&mut self) -> Option<Vec<AstType>> {
        let save = self.pos;
        if !self.at(&TokKind::Lt) {
            return None;
        }
        match self.parse_type_args() {
            Ok(args) if !args.is_empty() => Some(args),
            _ => {
                self.pos = save;
                None
            }
        }
    }

    /// If the current position holds `<...>` ending before `{` or `(`, return true and consume it.
    fn try_consume_type_args(&mut self) -> Option<Vec<AstType>> {
        let save = self.pos;
        if !self.at(&TokKind::Lt) {
            return None;
        }
        let r = self.parse_type_args();
        match r {
            Ok(args) if !args.is_empty() && matches!(self.peek(), TokKind::LParen | TokKind::LBrace) => Some(args),
            _ => {
                self.pos = save;
                None
            }
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let line = self.line();
        let tok = self.peek().clone();
        match tok {
            TokKind::Int(v) => {
                self.advance();
                Ok(Expr::Int(v))
            }
            TokKind::Float(v) => {
                self.advance();
                Ok(Expr::Float(v))
            }
            TokKind::Str(raw) => {
                self.advance();
                self.build_template(&raw, line)
            }
            TokKind::True => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokKind::False => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokKind::Null => {
                self.advance();
                Ok(Expr::Null)
            }
            TokKind::SelfKw => {
                self.advance();
                Ok(Expr::Ident("self".to_string()))
            }
            TokKind::Super => {
                self.advance();
                Ok(Expr::Ident("super".to_string()))
            }
            TokKind::Ident(name) => {
                self.advance();
                // Generic call or generic struct literal
                if let Some(type_args) = self.try_consume_type_args() {
                    if self.eat(&TokKind::LParen) {
                        let args = self.parse_call_args_after_open()?;
                        return Ok(Expr::Call {
                            callee: Box::new(Expr::Ident(name)),
                            type_args,
                            args,
                            line,
                        });
                    }
                    if self.at(&TokKind::LBrace) && self.allow_struct_lit {
                        let fields = self.parse_struct_lit_fields()?;
                        return Ok(Expr::StructLit { name, type_args, fields, line });
                    }
                }
                if self.at(&TokKind::LBrace) && self.allow_struct_lit {
                    // Avoid treating keywords/control conditions as struct literals; uppercase or known pattern.
                    if name.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                        let fields = self.parse_struct_lit_fields()?;
                        return Ok(Expr::StructLit { name, type_args: vec![], fields, line });
                    }
                }
                Ok(Expr::Ident(name))
            }
            TokKind::New => {
                self.advance();
                let class = self.expect_ident("class name after 'new'")?;
                let mut type_args = vec![];
                if self.at(&TokKind::Lt) {
                    // `new List<int>(...)` or `new Box<int>(...)`
                    match self.try_consume_type_args() {
                        Some(t) => type_args = t,
                        None => {
                            type_args = self.parse_type_args()?;
                        }
                    }
                }
                let mut args = vec![];
                if self.eat(&TokKind::LParen) {
                    args = self.parse_call_args_after_open()?;
                }
                Ok(Expr::New { class, type_args, args, line })
            }
            TokKind::Fn => {
                self.advance();
                let params = self.parse_params()?;
                let ret = if self.eat(&TokKind::Arrow) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let body = self.parse_block()?;
                Ok(Expr::Lambda { params, ret, body, is_async: false, line })
            }
            TokKind::Async if matches!(self.peek_at(1), TokKind::Fn) => {
                self.advance();
                self.advance();
                let params = self.parse_params()?;
                let ret = if self.eat(&TokKind::Arrow) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let body = self.parse_block()?;
                Ok(Expr::Lambda { params, ret, body, is_async: true, line })
            }
            TokKind::LParen => {
                self.advance();
                self.skip_newlines();
                let e = self.parse_expr()?;
                self.skip_newlines();
                self.expect(&TokKind::RParen, "')'")?;
                Ok(e)
            }
            TokKind::LBracket => {
                self.advance();
                let mut items = vec![];
                loop {
                    self.skip_newlines();
                    if self.eat(&TokKind::RBracket) {
                        break;
                    }
                    items.push(self.parse_expr()?);
                    self.skip_newlines();
                    if self.eat(&TokKind::Comma) {
                        continue;
                    }
                    if self.eat(&TokKind::RBracket) {
                        break;
                    }
                    return self.err("expected ',' or ']' in array literal");
                }
                Ok(Expr::ArrayLit { items, line })
            }
            _ => self.err(&format!("expected an expression, found {}", tok_desc(&tok))),
        }
    }

    fn parse_struct_lit_fields(&mut self) -> Result<Vec<(String, Expr)>, ParseError> {
        self.expect(&TokKind::LBrace, "'{'")?;
        let mut fields = vec![];
        loop {
            self.skip_newlines();
            if self.eat(&TokKind::RBrace) {
                break;
            }
            let name = self.expect_ident("field name")?;
            if !(self.eat(&TokKind::Eq) || self.eat(&TokKind::Colon)) {
                return self.err("expected '=' or ':' after field name in struct literal");
            }
            let value = self.parse_expr()?;
            fields.push((name, value));
            self.skip_newlines();
            if self.eat(&TokKind::Comma) {
                continue;
            }
            if self.eat(&TokKind::RBrace) {
                break;
            }
            return self.err("expected ',' or '}' in struct literal");
        }
        Ok(fields)
    }

    fn build_template(&mut self, raw: &str, line: usize) -> Result<Expr, ParseError> {
        if !raw.contains("${") {
            return Ok(Expr::Str(raw.to_string()));
        }
        let chars: Vec<char> = raw.chars().collect();
        let mut parts: Vec<TemplatePart> = vec![];
        let mut text = String::new();
        let mut i = 0usize;
        let mut changed = false;
        while i < chars.len() {
            if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '$' && i + 2 < chars.len() && chars[i + 2] == '{' {
                text.push_str("${");
                i += 3;
                continue;
            }
            if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
                changed = true;
                if !text.is_empty() {
                    parts.push(TemplatePart::Text(std::mem::take(&mut text)));
                }
                i += 2;
                let mut depth = 1usize;
                let start = i;
                let mut in_str: Option<char> = None;
                while i < chars.len() {
                    let ch = chars[i];
                    if let Some(q) = in_str {
                        if ch == '\\' {
                            i += 2;
                            continue;
                        }
                        if ch == q {
                            in_str = None;
                        }
                    } else if ch == '"' || ch == '\'' {
                        in_str = Some(ch);
                    } else if ch == '{' {
                        depth += 1;
                    } else if ch == '}' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    i += 1;
                }
                if depth != 0 {
                    return Err(ParseError { line, col: 1, message: "unterminated ${...} in string".to_string() });
                }
                let src: String = chars[start..i].iter().collect();
                i += 1;
                let expr = parse_expression_snippet(&src, line)?;
                parts.push(TemplatePart::Expr(expr));
                continue;
            }
            text.push(chars[i]);
            i += 1;
        }
        if !text.is_empty() {
            parts.push(TemplatePart::Text(text));
        }
        if !changed {
            return Ok(Expr::Str(raw.to_string()));
        }
        Ok(Expr::Template(parts))
    }
}

fn parse_expression_snippet(src: &str, line: usize) -> Result<Expr, ParseError> {
    let toks = lex(src).map_err(|e| ParseError { line, col: e.col, message: e.message })?;
    let mut p = Parser::new(toks);
    p.skip_newlines();
    let e = p.parse_expr()?;
    p.skip_newlines();
    if !matches!(p.peek(), TokKind::Eof) {
        return p.err("unexpected token in string template expression");
    }
    Ok(e)
}

fn is_assignable(e: &Expr) -> bool {
    match e {
        Expr::Ident(_) | Expr::Field { .. } | Expr::Index { .. } => true,
        Expr::Unary { op: UnOp::Deref, .. } => true,
        Expr::Call { callee, args, .. } => {
            if let Expr::Ident(name) = callee.as_ref() {
                name == "fullscreentoggle" && args.len() == 1
            } else {
                false
            }
        }
        _ => false,
    }
}

fn is_bare_print_expr(e: &Expr) -> bool {
    match e {
        Expr::Str(_) | Expr::Int(_) | Expr::Float(_) | Expr::Template(_) => true,
        Expr::Unary { op: UnOp::Neg, expr, .. } => {
            matches!(expr.as_ref(), Expr::Int(_) | Expr::Float(_) | Expr::Binary { .. })
        }
        Expr::Binary { op, left, right, .. } => {
            matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod | BinOp::Pow)
                && (matches!(left.as_ref(), Expr::Int(_) | Expr::Float(_) | Expr::Binary { .. } | Expr::Unary { .. })
                    || matches!(right.as_ref(), Expr::Int(_) | Expr::Float(_)))
        }
        _ => false,
    }
}

fn tok_desc(t: &TokKind) -> String {
    match t {
        TokKind::Ident(s) => format!("'{}'", s),
        TokKind::Int(v) => format!("number {}", v),
        TokKind::Float(v) => format!("number {}", v),
        TokKind::Str(_) => "string".to_string(),
        TokKind::Eof => "end of file".to_string(),
        TokKind::Newline => "end of line".to_string(),
        other => format!("{:?}", other),
    }
}

pub fn parse_source(source: &str) -> Result<Program, ParseError> {
    let toks = lex(source).map_err(|e| ParseError { line: e.line, col: e.col, message: e.message })?;
    let mut p = Parser::new(toks);
    p.parse_program()
}
