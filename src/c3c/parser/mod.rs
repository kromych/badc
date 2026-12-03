//! Recursive-descent parser for C3 source files.

mod decl;
mod expr;
mod stmt;
mod ty;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{Attribute, GenericParam, ImportDecl, ModuleFile, ModuleSection};
use super::diag::{C3Error, Phase};
use super::lexer::lex;
use super::span::Span;
use super::token::{Token, TokenKind};

/// Parse a C3 source string into a `ModuleFile`.
pub fn parse(source: &str) -> Result<ModuleFile, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    let file = parser.parse_file();
    if parser.errors.is_empty() {
        Ok(file)
    } else {
        Err(parser.errors)
    }
}

/// Parse a C3 top-level declaration snippet produced by `$expand(...)`.
pub(crate) fn parse_top_decls_snippet(
    source: &str,
) -> Result<Vec<super::ast::TopDecl>, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    let mut decls = Vec::new();
    while !parser.at_eof() {
        let before = parser.pos;
        if !parser.parse_top_decls(&mut decls) && parser.pos == before {
            parser.bump();
        }
    }
    if parser.errors.is_empty() {
        Ok(decls)
    } else {
        Err(parser.errors)
    }
}

/// Parse a C3 statement snippet produced by `$expand(...)`.
pub(crate) fn parse_stmts_snippet(source: &str) -> Result<Vec<super::ast::Stmt>, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    let mut stmts = Vec::new();
    while !parser.at_eof() {
        let before = parser.pos;
        stmts.push(parser.parse_stmt());
        if parser.pos == before {
            parser.bump();
        }
    }
    if parser.errors.is_empty() {
        Ok(stmts)
    } else {
        Err(parser.errors)
    }
}

/// Parse a C3 expression snippet produced by `$expand(...)`.
pub(crate) fn parse_expr_snippet(source: &str) -> Result<super::ast::Expr, Vec<C3Error>> {
    let tokens = lex(source)?;
    let mut parser = Parser::new(tokens);
    let expr = parser.parse_expr();
    if parser.errors.is_empty() {
        Ok(expr)
    } else {
        Err(parser.errors)
    }
}

#[cfg(debug_assertions)]
const MAX_PARSE_DEPTH: u32 = 64;
#[cfg(not(debug_assertions))]
const MAX_PARSE_DEPTH: u32 = 256;

pub(crate) struct Parser {
    pub(crate) tokens: Vec<Token>,
    pub(crate) pos: usize,
    pub(crate) errors: Vec<C3Error>,
    pub(crate) depth: u32,
    pub(crate) depth_exceeded: bool,
}

impl Parser {
    pub(crate) fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            errors: Vec::new(),
            depth: 0,
            depth_exceeded: false,
        }
    }

    pub(crate) fn enter_depth(&mut self) -> bool {
        if self.depth >= MAX_PARSE_DEPTH || self.depth_exceeded {
            if !self.depth_exceeded {
                self.depth_exceeded = true;
                self.err(self.peek().span, "nesting depth limit exceeded");
            }
            return false;
        }
        self.depth += 1;
        true
    }

    pub(crate) fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub(crate) fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("non-empty token stream"))
    }

    pub(crate) fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    pub(crate) fn peek_at(&self, offset: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + offset)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    pub(crate) fn at_eof(&self) -> bool {
        matches!(self.peek_kind(), TokenKind::Eof)
    }

    pub(crate) fn bump(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    pub(crate) fn prev_span(&self) -> Span {
        if self.pos > 0 {
            self.tokens[self.pos - 1].span
        } else {
            Span::DUMMY
        }
    }

    pub(crate) fn eat(&mut self, expected: &TokenKind) -> bool {
        if self.peek_kind() == expected {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn expect(&mut self, expected: &TokenKind, label: &str) -> Span {
        if self.peek_kind() == expected {
            self.bump().span
        } else {
            let span = self.peek().span;
            self.err(
                span,
                format!("expected {label}, found `{:?}`", self.peek_kind()),
            );
            span
        }
    }

    pub(crate) fn err(&mut self, span: Span, msg: impl Into<String>) {
        self.errors.push(C3Error::new(Phase::Parse, span, msg));
    }

    pub(crate) fn expect_any_ident(&mut self, label: &str) -> (String, Span) {
        let tok = self.peek().clone();
        if let Some(s) = tok.kind.as_ident_str() {
            let name = String::from(s);
            self.bump();
            (name, tok.span)
        } else {
            self.err(
                tok.span,
                format!("expected {label}, found `{:?}`", tok.kind),
            );
            (String::from("<error>"), tok.span)
        }
    }

    pub(crate) fn parse_path(&mut self) -> (Vec<String>, Span) {
        let first_at = matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
        );
        let (first, first_span) = self.expect_any_ident("identifier");
        let first = if first_at { format!("@{first}") } else { first };
        let mut segs = alloc::vec![first];
        let mut span = first_span;
        while self.eat(&TokenKind::Scope) {
            let seg_at = matches!(
                self.peek_kind(),
                TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
            );
            let (seg, seg_span) = self.expect_any_ident("path segment");
            let seg = if seg_at { format!("@{seg}") } else { seg };
            segs.push(seg);
            span = span.merge(seg_span);
        }
        (segs, span)
    }

    pub(crate) fn parse_attributes(&mut self) -> Vec<Attribute> {
        let mut attrs = Vec::new();
        while matches!(
            self.peek_kind(),
            TokenKind::AtIdent(_) | TokenKind::AtTypeIdent(_) | TokenKind::AtConstIdent(_)
        ) {
            let tok = self.bump();
            let name = String::from(tok.kind.as_ident_str().unwrap_or(""));
            let mut span = tok.span;
            let mut args = Vec::new();
            if self.eat(&TokenKind::LParen) {
                if matches!(name.as_str(), "operator" | "operator_s" | "operator_r") {
                    let op_start = self.peek().span;
                    if let Some(op_str) = self.parse_operator_attr_arg() {
                        args.push(crate::c3c::ast::Expr {
                            kind: crate::c3c::ast::ExprKind::StringLit(op_str.into_bytes()),
                            span: op_start.merge(self.prev_span()),
                        });
                    }
                } else {
                    while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
                        args.push(self.parse_expr());
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                let end = self.expect(&TokenKind::RParen, "`)`");
                span = span.merge(end);
            }
            attrs.push(Attribute { name, args, span });
        }
        attrs
    }

    fn parse_operator_attr_arg(&mut self) -> Option<String> {
        let s = match self.peek_kind() {
            TokenKind::LBracket => {
                self.bump();
                self.expect(&TokenKind::RBracket, "`]`");
                if self.eat(&TokenKind::Eq) {
                    "[]="
                } else {
                    "[]"
                }
            }
            TokenKind::Amp => {
                self.bump();
                if self.eat(&TokenKind::LBracket) {
                    self.expect(&TokenKind::RBracket, "`]`");
                    "&[]"
                } else {
                    "&"
                }
            }
            TokenKind::Ident(n) if n == "len" => {
                self.bump();
                "len"
            }
            TokenKind::Plus => {
                self.bump();
                "+"
            }
            TokenKind::Minus => {
                self.bump();
                "-"
            }
            TokenKind::Star => {
                self.bump();
                "*"
            }
            TokenKind::Slash => {
                self.bump();
                "/"
            }
            TokenKind::Percent => {
                self.bump();
                "%"
            }
            TokenKind::Pipe => {
                self.bump();
                "|"
            }
            TokenKind::Caret => {
                self.bump();
                "^"
            }
            TokenKind::Tilde => {
                self.bump();
                "~"
            }
            TokenKind::Shl => {
                self.bump();
                "<<"
            }
            TokenKind::Shr => {
                self.bump();
                ">>"
            }
            TokenKind::EqEq => {
                self.bump();
                "=="
            }
            TokenKind::BangEq => {
                self.bump();
                "!="
            }
            TokenKind::Lt => {
                self.bump();
                "<"
            }
            TokenKind::LtEq => {
                self.bump();
                "<="
            }
            TokenKind::Gt => {
                self.bump();
                ">"
            }
            TokenKind::GtEq => {
                self.bump();
                ">="
            }
            TokenKind::PlusEq => {
                self.bump();
                "+="
            }
            TokenKind::MinusEq => {
                self.bump();
                "-="
            }
            TokenKind::StarEq => {
                self.bump();
                "*="
            }
            TokenKind::SlashEq => {
                self.bump();
                "/="
            }
            TokenKind::PercentEq => {
                self.bump();
                "%="
            }
            TokenKind::AmpEq => {
                self.bump();
                "&="
            }
            TokenKind::PipeEq => {
                self.bump();
                "|="
            }
            TokenKind::CaretEq => {
                self.bump();
                "^="
            }
            TokenKind::ShlEq => {
                self.bump();
                "<<="
            }
            TokenKind::ShrEq => {
                self.bump();
                ">>="
            }
            _ => return None,
        };
        Some(String::from(s))
    }

    pub(crate) fn synchronize_top(&mut self) {
        while !self.at_eof() {
            if matches!(
                self.peek_kind(),
                TokenKind::Module
                    | TokenKind::Import
                    | TokenKind::Fn
                    | TokenKind::Extern
                    | TokenKind::Macro
                    | TokenKind::Struct
                    | TokenKind::Union
                    | TokenKind::Enum
                    | TokenKind::Bitstruct
                    | TokenKind::Faultdef
                    | TokenKind::Alias
                    | TokenKind::Typedef
                    | TokenKind::Interface
                    | TokenKind::Const
                    | TokenKind::Tlocal
                    | TokenKind::CtIf
            ) {
                return;
            }
            if self.eat(&TokenKind::Semi) || self.eat(&TokenKind::RBrace) {
                return;
            }
            self.bump();
        }
    }

    fn parse_file(&mut self) -> ModuleFile {
        let mut sections = Vec::new();
        while !self.at_eof() {
            let before = self.pos;
            sections.push(self.parse_section());
            if self.pos == before {
                self.bump();
            }
        }
        ModuleFile { sections }
    }

    fn parse_section(&mut self) -> ModuleSection {
        let start = self.peek().span;
        let mut name = Vec::new();
        let mut generic_params = Vec::new();
        let mut attrs = Vec::new();

        while matches!(self.peek_kind(), TokenKind::DocComment(_))
            && matches!(self.peek_at(1), TokenKind::Module)
        {
            self.bump();
        }
        if self.eat(&TokenKind::Module) {
            let (segs, _) = self.parse_path();
            name = segs;
            generic_params = self.parse_optional_generic_params();
            attrs = self.parse_attributes();
            self.expect(&TokenKind::Semi, "`;`");
        }

        let mut imports = Vec::new();
        let mut decls = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::Module {
            if self.eat(&TokenKind::Import) {
                self.parse_import_list(&mut imports);
            } else {
                let before = self.pos;
                if self.parse_top_decls(&mut decls) {
                    // parsed one or more declarations
                } else if self.pos == before {
                    let sp = self.peek().span;
                    self.err(
                        sp,
                        format!("unexpected token at top level: `{:?}`", self.peek_kind()),
                    );
                    self.bump();
                    self.synchronize_top();
                }
            }
        }
        let end = self.prev_span();
        ModuleSection {
            name,
            generic_params,
            attrs,
            imports,
            decls,
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_optional_generic_params(&mut self) -> Vec<GenericParam> {
        let close = if self.eat(&TokenKind::Lt) {
            TokenKind::Gt
        } else if self.eat(&TokenKind::LBrace) {
            TokenKind::RBrace
        } else {
            return Vec::new();
        };
        let mut generic_params = Vec::new();
        while !self.at_eof() && *self.peek_kind() != close {
            let before = self.pos;
            let is_type = matches!(self.peek_kind(), TokenKind::TypeIdent(_));
            let (pname, pspan) = self.expect_any_ident("generic parameter");
            generic_params.push(GenericParam {
                name: pname,
                is_type,
                span: pspan,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
            if self.pos == before {
                self.bump();
            }
        }
        let label = if close == TokenKind::Gt { "`>`" } else { "`}`" };
        self.expect(&close, label);
        generic_params
    }

    fn parse_import_list(&mut self, out: &mut Vec<ImportDecl>) {
        let mut pending = Vec::new();
        loop {
            let (mut path, mut span) = self.parse_path();
            let mut is_recursive = true;
            if self.eat(&TokenKind::Scope) {
                if self.eat(&TokenKind::Star) {
                    is_recursive = true;
                } else {
                    let (seg, sp) = self.expect_any_ident("module segment");
                    path.push(seg);
                    span = span.merge(sp);
                }
            }
            let item_attrs = self.parse_attributes();
            let item_public = item_attrs.iter().any(|a| a.name == "public");
            if item_attrs.iter().any(|a| a.name == "norecurse") {
                is_recursive = false;
            }
            pending.push((path, is_recursive, item_public, span));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let attrs = self.parse_attributes();
        let trailing_public = attrs.iter().any(|a| a.name == "public");
        let trailing_norecurse = attrs.iter().any(|a| a.name == "norecurse");
        self.expect(&TokenKind::Semi, "`;`");
        for (path, is_recursive, item_public, span) in pending {
            out.push(ImportDecl {
                path,
                is_public: item_public || trailing_public,
                is_recursive: is_recursive && !trailing_norecurse,
                span,
            });
        }
    }
}
