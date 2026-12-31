//! Recursive-descent parser for Zig source files.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::ast::*;
use super::diag::{Phase, ZigError, ZigNote};
use super::lexer::lex;
use super::span::Span;
use super::token::{Token, TokenKind};
use super::types::is_primitive_name;

const MAX_DEPTH: usize = 256;

pub fn parse(source: &str) -> Result<AstFile, Vec<ZigError>> {
    let mut ast = parse_own_module(source)?;
    let mut errors = super::locals::check(&ast);
    ast.astgen_errors.append(&mut errors);
    Ok(ast)
}

/// Parses a module of the compiler's own, whose locals and labels its unit
/// tests check, and not each program that imports it.
pub(super) fn parse_own_module(source: &str) -> Result<AstFile, Vec<ZigError>> {
    let tokens = lex(source)?;
    let mut p = Parser::new(tokens);
    p.parse_file()
}

/// Parses a ZON file, which holds one expression, as Zig's `Ast.parse` in
/// its `zon` mode.
pub fn parse_zon(source: &str) -> Result<AstFile, Vec<ZigError>> {
    let tokens = lex(source)?;
    let mut p = Parser::new(tokens);
    let root = p.parse_expr(true);
    if *p.peek() != TokenKind::Eof {
        p.err_here(format!("expected end of file, found {}", p.peek()));
    }
    p.ast.zon_root = Some(root);
    match p.errors.is_empty() {
        true => Ok(p.ast),
        false => Err(p.errors),
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    ast: AstFile,
    errors: Vec<ZigError>,
    depth: usize,
}

/// Whether an `if` or a loop is a statement or a part of an expression.
#[derive(Clone, Copy)]
enum Position {
    Statement,
    Expression,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            ast: AstFile::default(),
            errors: Vec::new(),
            depth: 0,
        }
    }

    /// Record the `@fieldParentPtr` an `@alignCast` reaches through a chain
    /// of pointer casts, as AstGen folds the chain into one instruction.
    fn mark_align_cast_parent(&mut self, args: &[ExprId]) {
        let mut e = match args {
            [e] => *e,
            _ => return,
        };
        while let ExprKind::BuiltinCall { name, args } = &self.ast.expr(e).kind {
            match (name.as_str(), args.as_slice()) {
                ("fieldParentPtr", [_, field_ptr]) => {
                    self.ast.align_cast_parents.insert(*field_ptr);
                    return;
                }
                ("ptrCast" | "alignCast" | "addrSpaceCast" | "constCast" | "volatileCast", [a]) => {
                    e = *a
                }
                _ => return,
            }
        }
    }

    /// Whether the next token is `_` spelled bare: AstGen tells the
    /// underscore by the token's spelling, so `@"_"` is an identifier.
    fn at_underscore(&self) -> bool {
        (self.tokens.get(self.pos))
            .is_some_and(|t| !t.quoted && matches!(&t.kind, TokenKind::Ident(s) if s == "_"))
    }

    fn peek(&self) -> &TokenKind {
        self.tokens
            .get(self.pos)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn peek_at(&self, delta: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + delta)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn span(&self) -> Span {
        self.tokens
            .get(self.pos)
            .map(|t| t.span)
            .unwrap_or(Span::DUMMY)
    }

    fn prev_span(&self) -> Span {
        if self.pos > 0 {
            self.tokens[self.pos - 1].span
        } else {
            Span::DUMMY
        }
    }

    fn bump(&mut self) -> Token {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            if tok.kind != TokenKind::Eof {
                self.pos += 1;
            }
            tok
        } else {
            Token::new(TokenKind::Eof, Span::DUMMY)
        }
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.peek() == kind {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, what: &str) -> bool {
        if self.eat(kind) {
            true
        } else {
            self.err_here(format!("expected {what}, found {}", self.peek()));
            false
        }
    }

    fn expect_ident(&mut self, what: &str) -> String {
        match self.peek().clone() {
            TokenKind::Ident(s) => {
                self.bump();
                s
            }
            _ => {
                self.err_here(format!("expected {what}, found {}", self.peek()));
                String::new()
            }
        }
    }

    /// A declaration's name, which only `@"..."` may make a primitive's.
    fn expect_decl_name(&mut self, what: &str) -> String {
        let span = self.span();
        let name = self.expect_ident(what);
        self.check_not_primitive(&name, span);
        name
    }

    /// A payload capture's name, after an optional `*`.
    fn capture(&mut self, what: &str) -> Capture {
        let is_ptr = self.eat(&TokenKind::Star);
        let name = self.expect_decl_name(what);
        let span = self.prev_span();
        Capture { name, is_ptr, span }
    }

    fn check_not_primitive(&mut self, name: &str, span: Span) {
        let quoted = (span.end - span.start) as usize != name.len();
        if quoted || !is_primitive_name(name) {
            return;
        }
        let mut e = ZigError::new(
            Phase::Parse,
            span,
            format!("name shadows primitive '{name}'"),
        );
        e.notes.push(ZigNote {
            span,
            file: None,
            message: format!("consider using @\"{name}\" to disambiguate"),
        });
        self.ast.astgen_errors.push(e);
    }

    fn err_here(&mut self, msg: impl Into<String>) {
        self.err_at(self.span(), msg);
    }

    fn err_at(&mut self, span: Span, msg: impl Into<String>) {
        if self.errors.len() < 32 {
            self.errors.push(ZigError::new(Phase::Parse, span, msg));
        }
    }

    /// A container's fields and declarations share one namespace, so a
    /// name two of them take is an error at the later one.
    fn check_member_names(&mut self, members: &[ContainerMember]) {
        let mut seen = BTreeSet::new();
        let mut errors = Vec::new();
        for m in members {
            let (name, span) = match m {
                ContainerMember::Field(f) => (f.name.as_deref(), f.span),
                ContainerMember::Decl(d) => {
                    let decl = self.ast.decl(*d);
                    let name = match &decl.kind {
                        DeclKind::Var(v) => Some(v.name.as_str()),
                        DeclKind::Fn(f) => f.proto.name.as_deref(),
                    };
                    (name, decl.span)
                }
                _ => continue,
            };
            if let Some(name) = name
                && !seen.insert(name)
            {
                let msg = format!("duplicate member name `{name}`");
                errors.push(ZigError::new(Phase::Parse, span, msg));
            }
        }
        self.ast.astgen_errors.append(&mut errors);
    }

    fn enter_depth(&mut self) -> bool {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.err_here("parser recursion limit exceeded");
            false
        } else {
            true
        }
    }

    fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn alloc_expr(&mut self, kind: ExprKind, span: Span) -> ExprId {
        self.ast.alloc_expr(Expr { kind, span })
    }

    fn alloc_stmt(&mut self, kind: StmtKind, span: Span) -> StmtId {
        self.ast.alloc_stmt(Stmt { kind, span })
    }

    fn parse_file(&mut self) -> Result<AstFile, Vec<ZigError>> {
        let mut members = Vec::new();
        while *self.peek() != TokenKind::Eof {
            let before = self.pos;
            if let Some(m) = self.parse_container_member(ContainerKind::Struct) {
                members.push(m);
            }
            if self.pos == before {
                self.err_here(format!("unexpected token {} at top level", self.peek()));
                self.bump();
            }
            if self.errors.len() >= 32 {
                break;
            }
        }
        self.check_member_names(&members);
        self.ast.root_members = members;
        if self.errors.is_empty() {
            Ok(core::mem::take(&mut self.ast))
        } else {
            Err(core::mem::take(&mut self.errors))
        }
    }

    fn is_decl_start(&self) -> bool {
        match self.peek() {
            TokenKind::KwPub
            | TokenKind::KwExport
            | TokenKind::KwExtern
            | TokenKind::KwInline
            | TokenKind::KwNoinline
            | TokenKind::KwThreadlocal
            | TokenKind::KwConst
            | TokenKind::KwVar
            | TokenKind::KwFn
            | TokenKind::KwTest => true,
            TokenKind::KwComptime => *self.peek_at(1) == TokenKind::LBrace,
            _ => false,
        }
    }

    fn parse_container_member(&mut self, ckind: ContainerKind) -> Option<ContainerMember> {
        // Check for test declaration.
        if *self.peek() == TokenKind::KwTest {
            return Some(ContainerMember::Test(self.parse_test_decl()));
        }
        // Check for `comptime { ... }`.
        if *self.peek() == TokenKind::KwComptime && *self.peek_at(1) == TokenKind::LBrace {
            let start = self.span();
            self.bump();
            let body = self.parse_block(None);
            let end = self.prev_span();
            return Some(ContainerMember::ComptimeBlock {
                body,
                span: start.merge(end),
            });
        }
        // Check if this is `extern struct`/`extern union` used as a tuple field type in a struct
        let is_extern_type_field = ckind == ContainerKind::Struct
            && *self.peek() == TokenKind::KwExtern
            && matches!(self.peek_at(1), TokenKind::KwStruct | TokenKind::KwUnion);
        if self.is_decl_start() && !is_extern_type_field {
            let decl = self.parse_decl();
            let id = self.ast.alloc_decl(decl);
            return Some(ContainerMember::Decl(id));
        }
        // Otherwise parse a container field (struct, enum, union).
        match ckind {
            ContainerKind::Enum => {
                let start = self.span();
                let name = self.expect_ident("enum field name");
                let default = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr(true))
                } else {
                    None
                };
                let _ = self.eat(&TokenKind::Comma);
                Some(ContainerMember::Field(FieldDef {
                    is_comptime: false,
                    name: Some(name),
                    ty: None,
                    align: None,
                    default,
                    span: start.merge(self.prev_span()),
                }))
            }
            ContainerKind::Union => {
                let start = self.span();
                let name = self.expect_ident("union field name");
                let ty = if self.eat(&TokenKind::Colon) {
                    Some(self.parse_type_expr())
                } else {
                    None
                };
                let align = if self.eat(&TokenKind::KwAlign) {
                    self.expect(&TokenKind::LParen, "'(' after align");
                    let e = self.parse_expr(true);
                    self.expect(&TokenKind::RParen, "')' after align");
                    Some(e)
                } else {
                    None
                };
                let default = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr(true))
                } else {
                    None
                };
                let _ = self.eat(&TokenKind::Comma);
                Some(ContainerMember::Field(FieldDef {
                    is_comptime: false,
                    name: Some(name),
                    ty,
                    align,
                    default,
                    span: start.merge(self.prev_span()),
                }))
            }
            ContainerKind::Struct => {
                let start = self.span();
                let is_comptime = self.eat(&TokenKind::KwComptime);
                let (name, ty) = if matches!(self.peek(), TokenKind::Ident(_))
                    && *self.peek_at(1) == TokenKind::Colon
                {
                    let n = self.expect_ident("field name");
                    self.bump(); // ':'
                    let t = self.parse_type_expr();
                    (Some(n), Some(t))
                } else {
                    // Tuple struct field: unnamed `Type (= default)?`
                    let t = self.parse_type_expr();
                    (None, Some(t))
                };
                let align = if self.eat(&TokenKind::KwAlign) {
                    self.expect(&TokenKind::LParen, "'(' after align");
                    let e = self.parse_expr(true);
                    self.expect(&TokenKind::RParen, "')' after align");
                    Some(e)
                } else {
                    None
                };
                let default = if self.eat(&TokenKind::Eq) {
                    Some(self.parse_expr(true))
                } else {
                    None
                };
                let _ = self.eat(&TokenKind::Comma);
                Some(ContainerMember::Field(FieldDef {
                    is_comptime,
                    name,
                    ty,
                    align,
                    default,
                    span: start.merge(self.prev_span()),
                }))
            }
            ContainerKind::Opaque => {
                self.err_here("opaque containers cannot have fields");
                self.bump();
                None
            }
        }
    }

    fn parse_test_decl(&mut self) -> TestDecl {
        let start = self.span();
        self.bump(); // 'test'
        let is_decltest = matches!(self.peek(), TokenKind::Ident(_));
        let name = match self.peek().clone() {
            TokenKind::StringLit(bytes) => {
                self.bump();
                Some(String::from_utf8_lossy(&bytes).into_owned())
            }
            TokenKind::Ident(s) => {
                self.bump();
                Some(s)
            }
            _ => None,
        };
        let name_span = self.prev_span();
        let body = self.parse_block(None);
        TestDecl {
            name,
            is_decltest,
            name_span,
            body,
            span: start.merge(self.prev_span()),
        }
    }

    fn parse_decl(&mut self) -> Decl {
        let start = self.span();
        let is_pub = self.eat(&TokenKind::KwPub);
        let mut linkage = LinkageKind::Normal;
        let mut extern_lib = None;
        let mut is_inline = false;
        let mut is_noinline = false;
        let mut is_threadlocal = false;

        loop {
            match self.peek() {
                TokenKind::KwExport => {
                    self.bump();
                    linkage = LinkageKind::Export;
                }
                TokenKind::KwExtern => {
                    self.bump();
                    linkage = LinkageKind::Extern;
                    if let TokenKind::StringLit(bytes) = self.peek().clone() {
                        self.bump();
                        extern_lib = Some(String::from_utf8_lossy(&bytes).into_owned());
                    }
                }
                TokenKind::KwInline => {
                    self.bump();
                    is_inline = true;
                }
                TokenKind::KwNoinline => {
                    self.bump();
                    is_noinline = true;
                }
                TokenKind::KwThreadlocal => {
                    self.bump();
                    is_threadlocal = true;
                }
                _ => break,
            }
        }

        if *self.peek() == TokenKind::KwFn {
            let fn_decl = self.parse_fn_decl(linkage, extern_lib, is_inline, is_noinline);
            let span = start.merge(fn_decl.span);
            Decl {
                is_pub,
                kind: DeclKind::Fn(fn_decl),
                span,
            }
        } else {
            let var_decl = self.parse_var_decl(linkage, extern_lib, is_threadlocal, false);
            self.expect(&TokenKind::Semi, "';' after declaration");
            let span = start.merge(self.prev_span());
            Decl {
                is_pub,
                kind: DeclKind::Var(var_decl),
                span,
            }
        }
    }

    fn parse_var_decl(
        &mut self,
        linkage: LinkageKind,
        extern_lib: Option<String>,
        is_threadlocal: bool,
        is_comptime: bool,
    ) -> VarDecl {
        let start = self.span();
        let is_const = if self.eat(&TokenKind::KwConst) {
            true
        } else if self.eat(&TokenKind::KwVar) {
            false
        } else {
            self.err_here(format!("expected 'const' or 'var', found {}", self.peek()));
            true
        };
        let name = self.expect_decl_name("variable name");
        let name_span = self.prev_span();
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type_expr())
        } else {
            None
        };
        let (align, addrspace, linksection) = self.parse_var_attrs();
        let init = if self.eat(&TokenKind::Eq) {
            Some(self.parse_expr(true))
        } else {
            None
        };
        VarDecl {
            is_const,
            is_threadlocal,
            is_comptime,
            linkage,
            extern_lib,
            name,
            name_span,
            ty,
            align,
            addrspace,
            linksection,
            init,
            span: start.merge(self.prev_span()),
        }
    }

    fn parse_fn_decl(
        &mut self,
        linkage: LinkageKind,
        extern_lib: Option<String>,
        is_inline: bool,
        is_noinline: bool,
    ) -> FnDecl {
        let start = self.span();
        let proto = self.parse_fn_proto(linkage, extern_lib, is_inline, is_noinline, true);
        let body = if *self.peek() == TokenKind::LBrace {
            Some(self.parse_block(None))
        } else {
            self.expect(&TokenKind::Semi, "';' or '{' after function prototype");
            None
        };
        FnDecl {
            proto,
            body,
            span: start.merge(self.prev_span()),
        }
    }

    fn parse_fn_proto(
        &mut self,
        linkage: LinkageKind,
        extern_lib: Option<String>,
        is_inline: bool,
        is_noinline: bool,
        allow_name: bool,
    ) -> FnProto {
        let start = self.span();
        self.expect(&TokenKind::KwFn, "'fn'");
        let mut name_span = start;
        let name = if allow_name {
            if let TokenKind::Ident(s) = self.peek().clone() {
                name_span = self.span();
                self.check_not_primitive(&s, name_span);
                self.bump();
                Some(s)
            } else {
                None
            }
        } else {
            None
        };
        self.expect(&TokenKind::LParen, "'(' in function prototype");
        // An extern function's parameters are named as a function type's.
        let checked_names = allow_name && linkage != LinkageKind::Extern;
        let mut params = Vec::new();
        let mut is_varargs = false;
        while *self.peek() != TokenKind::RParen && *self.peek() != TokenKind::Eof {
            if self.eat(&TokenKind::DotDotDot) {
                is_varargs = true;
                let _ = self.eat(&TokenKind::Comma);
                break;
            }
            let pstart = self.span();
            let mut name_span = pstart;
            let mut is_comptime = false;
            let mut is_noalias = false;
            loop {
                if self.eat(&TokenKind::KwComptime) {
                    is_comptime = true;
                } else if self.eat(&TokenKind::KwNoalias) {
                    is_noalias = true;
                } else {
                    break;
                }
            }
            let (pname, pty) = if matches!(self.peek(), TokenKind::Ident(_))
                && *self.peek_at(1) == TokenKind::Colon
            {
                let n = match checked_names {
                    true => self.expect_decl_name("parameter name"),
                    false => self.expect_ident("parameter name"),
                };
                name_span = self.prev_span();
                self.bump(); // ':'
                let t = if self.eat(&TokenKind::KwAnytype) {
                    ParamType::Anytype
                } else {
                    ParamType::Expr(self.parse_type_expr())
                };
                (Some(n), t)
            } else if self.eat(&TokenKind::KwAnytype) {
                (None, ParamType::Anytype)
            } else {
                let t = self.parse_type_expr();
                (None, ParamType::Expr(t))
            };
            params.push(Param {
                is_comptime,
                is_noalias,
                name: pname,
                name_span,
                ty: pty,
                span: pstart.merge(self.prev_span()),
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "')' after parameters");
        let mut align = None;
        let mut addrspace = None;
        let mut linksection = None;
        let mut callconv = None;
        loop {
            match self.peek() {
                TokenKind::KwAlign => align = Some(self.parse_paren_attr("align")),
                TokenKind::KwAddrspace => addrspace = Some(self.parse_paren_attr("addrspace")),
                TokenKind::KwLinksection => {
                    linksection = Some(self.parse_paren_attr("linksection"));
                }
                TokenKind::KwCallconv => callconv = Some(self.parse_paren_attr("callconv")),
                _ => break,
            }
        }
        let ret_ty = self.parse_return_type();
        FnProto {
            name,
            name_span,
            linkage,
            extern_lib,
            is_inline,
            is_noinline,
            params,
            is_varargs,
            align,
            addrspace,
            linksection,
            callconv,
            ret_ty,
            span: start.merge(self.prev_span()),
        }
    }

    fn parse_return_type(&mut self) -> ExprId {
        if *self.peek() == TokenKind::Bang {
            let start = self.span();
            self.bump();
            let payload = self.parse_type_expr();
            let end = self.ast.expr(payload).span;
            self.alloc_expr(ExprKind::InferredErrorUnion(payload), start.merge(end))
        } else {
            self.parse_type_expr()
        }
    }

    fn parse_block(&mut self, label: Option<Label>) -> ExprId {
        let start = self.span();
        if !self.enter_depth() {
            return self.alloc_expr(
                ExprKind::Block {
                    label,
                    stmts: Vec::new(),
                },
                start,
            );
        }
        self.expect(&TokenKind::LBrace, "'{'");
        let mut stmts = Vec::new();
        while *self.peek() != TokenKind::RBrace && *self.peek() != TokenKind::Eof {
            let before = self.pos;
            let stmt = self.parse_stmt();
            stmts.push(stmt);
            if self.pos == before {
                self.bump();
            }
            if self.errors.len() >= 32 {
                break;
            }
        }
        self.expect(&TokenKind::RBrace, "'}'");
        self.leave_depth();
        self.alloc_expr(
            ExprKind::Block { label, stmts },
            start.merge(self.prev_span()),
        )
    }

    fn expr_needs_semi(&self, id: ExprId) -> bool {
        match &self.ast.expr(id).kind {
            ExprKind::Block { .. } | ExprKind::Switch { .. } => false,
            ExprKind::If {
                then_expr,
                else_expr,
                ..
            } => {
                if let Some(e) = else_expr {
                    self.expr_needs_semi(*e)
                } else {
                    self.expr_needs_semi(*then_expr)
                }
            }
            ExprKind::While {
                body, else_expr, ..
            }
            | ExprKind::For {
                body, else_expr, ..
            } => {
                if let Some(e) = else_expr {
                    self.expr_needs_semi(*e)
                } else {
                    self.expr_needs_semi(*body)
                }
            }
            ExprKind::Comptime(inner) | ExprKind::NoSuspend(inner) => self.expr_needs_semi(*inner),
            _ => true,
        }
    }

    fn parse_stmt(&mut self) -> StmtId {
        let start = self.span();
        match self.peek() {
            TokenKind::KwDefer => {
                self.bump();
                let body = self.parse_expr_or_assign();
                if self.expr_needs_semi(body) {
                    self.expect(&TokenKind::Semi, "';' after defer");
                } else {
                    let _ = self.eat(&TokenKind::Semi);
                }
                return self.alloc_stmt(StmtKind::Defer { body }, start.merge(self.prev_span()));
            }
            TokenKind::KwErrdefer => {
                self.bump();
                let capture = if self.eat(&TokenKind::Pipe) {
                    let name = self.expect_ident("errdefer capture");
                    let span = self.prev_span();
                    self.expect(&TokenKind::Pipe, "'|' after errdefer capture");
                    Some(Capture {
                        name,
                        is_ptr: false,
                        span,
                    })
                } else {
                    None
                };
                let body = self.parse_expr_or_assign();
                if self.expr_needs_semi(body) {
                    self.expect(&TokenKind::Semi, "';' after errdefer");
                } else {
                    let _ = self.eat(&TokenKind::Semi);
                }
                return self.alloc_stmt(
                    StmtKind::ErrDefer { capture, body },
                    start.merge(self.prev_span()),
                );
            }
            TokenKind::KwComptime => {
                if matches!(self.peek_at(1), TokenKind::KwConst | TokenKind::KwVar) {
                    self.bump(); // 'comptime'
                    return self.parse_local_var_or_destructure(start, true, false);
                }
                if *self.peek_at(1) == TokenKind::LBrace {
                    self.bump();
                    let body = self.parse_block(None);
                    let _ = self.eat(&TokenKind::Semi);
                    return self
                        .alloc_stmt(StmtKind::Comptime(body), start.merge(self.prev_span()));
                }
                // `comptime expr;`, `comptime lhs = rhs;` or `comptime a, b = rhs;`
                self.bump();
                return self.parse_stmt_expr_or_assign(start, true);
            }
            TokenKind::KwNosuspend => {
                self.bump();
                let expr = self.parse_expr(true);
                if self.expr_needs_semi(expr) {
                    self.expect(&TokenKind::Semi, "';' after nosuspend");
                } else {
                    let _ = self.eat(&TokenKind::Semi);
                }
                return self.alloc_stmt(StmtKind::NoSuspend(expr), start.merge(self.prev_span()));
            }
            TokenKind::KwThreadlocal if *self.peek_at(1) == TokenKind::KwVar => {
                self.bump();
                return self.parse_local_var_or_destructure(start, false, true);
            }
            TokenKind::KwConst | TokenKind::KwVar => {
                return self.parse_local_var_or_destructure(start, false, false);
            }
            _ => {}
        }
        self.parse_stmt_expr_or_assign(start, false)
    }

    /// `kw(expr)` once its keyword has been seen.
    fn parse_paren_attr(&mut self, kw: &str) -> ExprId {
        self.bump();
        self.expect(&TokenKind::LParen, &format!("'(' after {kw}"));
        let e = self.parse_expr(true);
        self.expect(&TokenKind::RParen, &format!("')' after {kw}"));
        e
    }

    /// A variable's `align`, `addrspace` and `linksection`, in any order.
    fn parse_var_attrs(&mut self) -> (Option<ExprId>, Option<ExprId>, Option<ExprId>) {
        let (mut align, mut addrspace, mut linksection) = (None, None, None);
        loop {
            match self.peek() {
                TokenKind::KwAlign => align = Some(self.parse_paren_attr("align")),
                TokenKind::KwAddrspace => addrspace = Some(self.parse_paren_attr("addrspace")),
                TokenKind::KwLinksection => {
                    linksection = Some(self.parse_paren_attr("linksection"));
                }
                _ => return (align, addrspace, linksection),
            }
        }
    }

    /// Reports an `addrspace` or `linksection` on the local variable `name`:
    /// only a container-level one takes them.
    fn reject_local_attrs(&mut self, name: &str, space: Option<ExprId>, section: Option<ExprId>) {
        for (e, what) in [(space, "address space"), (section, "section")] {
            if let Some(e) = e
                && self.errors.len() < 32
            {
                let span = self.ast.expr(e).span;
                let msg = format!("cannot set {what} of local variable `{name}`");
                self.errors.push(ZigError::new(Phase::Parse, span, msg));
            }
        }
    }

    fn parse_local_var_or_destructure(
        &mut self,
        start: Span,
        is_comptime: bool,
        is_threadlocal: bool,
    ) -> StmtId {
        // Parse first var decl header (without '=' yet) to check for destructuring `,`.
        let is_const = self.eat(&TokenKind::KwConst);
        if !is_const {
            self.expect(&TokenKind::KwVar, "'var'");
        }
        let name = self.expect_decl_name("variable name");
        let name_span = self.prev_span();
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type_expr())
        } else {
            None
        };
        let (align, addrspace, linksection) = self.parse_var_attrs();
        self.reject_local_attrs(&name, addrspace, linksection);
        if *self.peek() == TokenKind::Comma {
            let mut targets = vec![DestructureTarget::VarDecl {
                is_const,
                name,
                name_span,
                ty,
                align,
                span: start.merge(self.prev_span()),
            }];
            while self.eat(&TokenKind::Comma) {
                targets.push(self.parse_destructure_target());
            }
            self.expect(&TokenKind::Eq, "'=' in destructuring declaration");
            let value = self.parse_expr(true);
            self.expect(&TokenKind::Semi, "';' after destructuring declaration");
            return self.alloc_stmt(
                StmtKind::Destructure {
                    targets,
                    value,
                    is_comptime,
                },
                start.merge(self.prev_span()),
            );
        }
        let init = if self.expect(&TokenKind::Eq, "'='") {
            Some(self.parse_expr(true))
        } else {
            None
        };
        self.expect(&TokenKind::Semi, "';' after variable declaration");
        let vd = VarDecl {
            is_const,
            is_threadlocal,
            is_comptime,
            linkage: LinkageKind::Normal,
            extern_lib: None,
            name,
            name_span,
            ty,
            align,
            addrspace,
            linksection,
            init,
            span: start.merge(self.prev_span()),
        };
        self.alloc_stmt(StmtKind::VarDecl(vd), start.merge(self.prev_span()))
    }

    fn parse_destructure_target(&mut self) -> DestructureTarget {
        let start = self.span();
        if *self.peek() == TokenKind::KwConst || *self.peek() == TokenKind::KwVar {
            let is_const = self.eat(&TokenKind::KwConst);
            if !is_const {
                self.bump(); // var
            }
            let name = self.expect_decl_name("variable name");
            let name_span = self.prev_span();
            let ty = if self.eat(&TokenKind::Colon) {
                Some(self.parse_type_expr())
            } else {
                None
            };
            let (align, addrspace, linksection) = self.parse_var_attrs();
            self.reject_local_attrs(&name, addrspace, linksection);
            DestructureTarget::VarDecl {
                is_const,
                name,
                name_span,
                ty,
                align,
                span: start.merge(self.prev_span()),
            }
        } else {
            DestructureTarget::Expr(self.parse_expr(true))
        }
    }

    /// A block, an `if`, a loop, or a `switch` as a statement, which ends at
    /// its last brace or its `;`: what follows is no operator on it.
    fn parse_block_stmt(&mut self) -> Option<ExprId> {
        let start = self.span();
        if let TokenKind::Ident(name) = self.peek().clone()
            && *self.peek_at(1) == TokenKind::Colon
        {
            self.bump();
            self.bump();
            return Some(self.parse_labeled_expr(start, name, Position::Statement));
        }
        let position = Position::Statement;
        Some(match (self.peek(), self.peek_at(1)) {
            (TokenKind::LBrace, _) => self.parse_block(None),
            (TokenKind::KwIf, _) => self.parse_if(start, true, position),
            (TokenKind::KwWhile, _) => self.parse_while(start, None, false, position),
            (TokenKind::KwFor, _) => self.parse_for(start, None, false, position),
            (TokenKind::KwInline, TokenKind::KwWhile) => {
                self.bump();
                self.parse_while(start, None, true, position)
            }
            (TokenKind::KwInline, TokenKind::KwFor) => {
                self.bump();
                self.parse_for(start, None, true, position)
            }
            (TokenKind::KwSwitch, _) => self.parse_switch(start, None),
            _ => return None,
        })
    }

    /// The body of an `else`: as a statement's, it is a statement.
    fn parse_else(&mut self, position: Position) -> ExprId {
        let block = match position {
            Position::Statement => self.parse_block_stmt(),
            Position::Expression => None,
        };
        block.unwrap_or_else(|| self.parse_expr_or_assign())
    }

    fn parse_stmt_expr_or_assign(&mut self, start: Span, is_comptime: bool) -> StmtId {
        if !is_comptime && let Some(e) = self.parse_block_stmt() {
            if self.expr_needs_semi(e) {
                self.expect(&TokenKind::Semi, "';' after statement");
            } else {
                let _ = self.eat(&TokenKind::Semi);
            }
            return self.alloc_stmt(StmtKind::Expr(e), start.merge(self.prev_span()));
        }
        let lhs = self.parse_expr(true);
        if *self.peek() == TokenKind::Comma {
            let mut targets = vec![DestructureTarget::Expr(lhs)];
            while self.eat(&TokenKind::Comma) {
                targets.push(self.parse_destructure_target());
            }
            self.expect(&TokenKind::Eq, "'=' in destructuring assignment");
            let value = self.parse_expr(true);
            self.expect(&TokenKind::Semi, "';' after destructuring assignment");
            return self.alloc_stmt(
                StmtKind::Destructure {
                    targets,
                    value,
                    is_comptime,
                },
                start.merge(self.prev_span()),
            );
        }
        let kind = if let Some(op) = self.try_eat_assign_op() {
            let rhs = self.parse_expr(true);
            self.expect(&TokenKind::Semi, "';' after assignment");
            StmtKind::Assign { lhs, op, rhs }
        } else {
            if self.expr_needs_semi(lhs) {
                self.expect(&TokenKind::Semi, "';' after statement");
            } else {
                let _ = self.eat(&TokenKind::Semi);
            }
            StmtKind::Expr(lhs)
        };
        let span = start.merge(self.prev_span());
        let stmt = self.alloc_stmt(kind, span);
        if !is_comptime {
            return stmt;
        }
        // A `comptime` statement is the comptime block holding it.
        let block = self.alloc_expr(
            ExprKind::Block {
                label: None,
                stmts: vec![stmt],
            },
            span,
        );
        self.alloc_stmt(StmtKind::Comptime(block), span)
    }

    fn try_eat_assign_op(&mut self) -> Option<AssignOp> {
        let op = match self.peek() {
            TokenKind::Eq => AssignOp::Assign,
            TokenKind::PlusEq => AssignOp::Add,
            TokenKind::PlusPercentEq => AssignOp::AddWrap,
            TokenKind::PlusPipeEq => AssignOp::AddSat,
            TokenKind::MinusEq => AssignOp::Sub,
            TokenKind::MinusPercentEq => AssignOp::SubWrap,
            TokenKind::MinusPipeEq => AssignOp::SubSat,
            TokenKind::StarEq => AssignOp::Mul,
            TokenKind::StarPercentEq => AssignOp::MulWrap,
            TokenKind::StarPipeEq => AssignOp::MulSat,
            TokenKind::SlashEq => AssignOp::Div,
            TokenKind::PercentEq => AssignOp::Rem,
            TokenKind::AmpEq => AssignOp::BitAnd,
            TokenKind::PipeEq => AssignOp::BitOr,
            TokenKind::CaretEq => AssignOp::BitXor,
            TokenKind::ShlEq => AssignOp::Shl,
            TokenKind::ShlPipeEq => AssignOp::ShlSat,
            TokenKind::ShrEq => AssignOp::Shr,
            _ => return None,
        };
        self.bump();
        Some(op)
    }

    /// Parse a type expression (disables trailing `T{ ... }` struct init so
    /// `fn foo() Ret { body }` parses `{ body }` as the function body).
    fn parse_type_expr(&mut self) -> ExprId {
        self.parse_expr(false)
    }

    fn parse_expr(&mut self, allow_struct_init: bool) -> ExprId {
        if !self.enter_depth() {
            return self.alloc_expr(ExprKind::Unreachable, self.span());
        }
        let res = self.parse_bool_or(allow_struct_init);
        self.leave_depth();
        res
    }

    fn binary(&mut self, op: BinaryOp, op_at: Span, lhs: ExprId, rhs: ExprId) -> ExprId {
        let span = self.ast.expr(lhs).span.merge(self.ast.expr(rhs).span);
        self.alloc_expr(
            ExprKind::Binary {
                op,
                op_at,
                lhs,
                rhs,
            },
            span,
        )
    }

    fn parse_bool_or(&mut self, allow_init: bool) -> ExprId {
        let mut lhs = self.parse_bool_and(allow_init);
        while self.eat(&TokenKind::KwOr) {
            let op_at = self.prev_span();
            let rhs = self.parse_bool_and(allow_init);
            lhs = self.binary(BinaryOp::Or, op_at, lhs, rhs);
        }
        lhs
    }

    fn parse_bool_and(&mut self, allow_init: bool) -> ExprId {
        let mut lhs = self.parse_compare(allow_init);
        while self.eat(&TokenKind::KwAnd) {
            let op_at = self.prev_span();
            let rhs = self.parse_compare(allow_init);
            lhs = self.binary(BinaryOp::And, op_at, lhs, rhs);
        }
        lhs
    }

    fn parse_compare(&mut self, allow_init: bool) -> ExprId {
        let lhs = self.parse_bitwise(allow_init);
        let op = match self.peek() {
            TokenKind::EqEq => BinaryOp::Eq,
            TokenKind::BangEq => BinaryOp::Ne,
            TokenKind::Lt => BinaryOp::Lt,
            TokenKind::LtEq => BinaryOp::Le,
            TokenKind::Gt => BinaryOp::Gt,
            TokenKind::GtEq => BinaryOp::Ge,
            _ => return lhs,
        };
        let op_at = self.bump().span;
        let rhs = self.parse_bitwise(allow_init);
        self.binary(op, op_at, lhs, rhs)
    }

    fn parse_bitwise(&mut self, allow_init: bool) -> ExprId {
        let mut lhs = self.parse_bit_shift(allow_init);
        loop {
            let op = match self.peek() {
                TokenKind::Amp => BinaryOp::BitAnd,
                TokenKind::Caret => BinaryOp::BitXor,
                TokenKind::Pipe => BinaryOp::BitOr,
                TokenKind::KwOrelse => BinaryOp::Orelse,
                TokenKind::KwCatch => {
                    self.bump();
                    let capture = if self.eat(&TokenKind::Pipe) {
                        let name = self.expect_decl_name("catch capture");
                        let span = self.prev_span();
                        self.expect(&TokenKind::Pipe, "'|' after catch capture");
                        Some(Capture {
                            name,
                            is_ptr: false,
                            span,
                        })
                    } else {
                        None
                    };
                    let rhs = self.parse_bit_shift(allow_init);
                    let span = self.ast.expr(lhs).span.merge(self.ast.expr(rhs).span);
                    lhs = self.alloc_expr(ExprKind::Catch { lhs, capture, rhs }, span);
                    continue;
                }
                _ => break,
            };
            let op_at = self.bump().span;
            let rhs = self.parse_bit_shift(allow_init);
            lhs = self.binary(op, op_at, lhs, rhs);
        }
        lhs
    }

    fn parse_bit_shift(&mut self, allow_init: bool) -> ExprId {
        let mut lhs = self.parse_additive(allow_init);
        loop {
            let op = match self.peek() {
                TokenKind::Shl => BinaryOp::Shl,
                TokenKind::ShlPipe => BinaryOp::ShlSat,
                TokenKind::Shr => BinaryOp::Shr,
                _ => break,
            };
            let op_at = self.bump().span;
            let rhs = self.parse_additive(allow_init);
            lhs = self.binary(op, op_at, lhs, rhs);
        }
        lhs
    }

    fn parse_additive(&mut self, allow_init: bool) -> ExprId {
        let mut lhs = self.parse_multiplicative(allow_init);
        loop {
            let op = match self.peek() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::PlusPercent => BinaryOp::AddWrap,
                TokenKind::PlusPipe => BinaryOp::AddSat,
                TokenKind::Minus => BinaryOp::Sub,
                TokenKind::MinusPercent => BinaryOp::SubWrap,
                TokenKind::MinusPipe => BinaryOp::SubSat,
                TokenKind::PlusPlus => BinaryOp::ArrayCat,
                _ => break,
            };
            let op_at = self.bump().span;
            let rhs = self.parse_multiplicative(allow_init);
            lhs = self.binary(op, op_at, lhs, rhs);
        }
        lhs
    }

    fn parse_multiplicative(&mut self, allow_init: bool) -> ExprId {
        let mut lhs = self.parse_prefix(allow_init);
        loop {
            let op = match self.peek() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::StarPercent => BinaryOp::MulWrap,
                TokenKind::StarPipe => BinaryOp::MulSat,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::Percent => BinaryOp::Rem,
                TokenKind::PipePipe => BinaryOp::ErrorMerge,
                _ => break,
            };
            if op == BinaryOp::Mul
                && let Some(next) = self.tokens.get(self.pos + 1)
            {
                let left = self.prev_span().end != self.span().start;
                let right = self.span().end != next.span.start;
                if left != right {
                    self.err_here(
                        "binary operator '*' has whitespace on one side, but not the other",
                    );
                }
            }
            let op_at = self.bump().span;
            let rhs = self.parse_prefix(allow_init);
            lhs = self.binary(op, op_at, lhs, rhs);
        }
        lhs
    }

    fn parse_prefix(&mut self, allow_init: bool) -> ExprId {
        let start = self.span();
        match self.peek() {
            TokenKind::Bang => {
                self.bump();
                let operand = self.parse_prefix(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(
                    ExprKind::Unary {
                        op: UnaryOp::Not,
                        operand,
                    },
                    start.merge(end),
                )
            }
            TokenKind::Minus => {
                self.bump();
                let operand = self.parse_prefix(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(
                    ExprKind::Unary {
                        op: UnaryOp::Neg,
                        operand,
                    },
                    start.merge(end),
                )
            }
            TokenKind::MinusPercent => {
                self.bump();
                let operand = self.parse_prefix(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(
                    ExprKind::Unary {
                        op: UnaryOp::NegWrap,
                        operand,
                    },
                    start.merge(end),
                )
            }
            TokenKind::Tilde => {
                self.bump();
                let operand = self.parse_prefix(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(
                    ExprKind::Unary {
                        op: UnaryOp::BitNot,
                        operand,
                    },
                    start.merge(end),
                )
            }
            TokenKind::Amp => {
                self.bump();
                let operand = self.parse_prefix(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(
                    ExprKind::Unary {
                        op: UnaryOp::AddrOf,
                        operand,
                    },
                    start.merge(end),
                )
            }
            TokenKind::KwTry => {
                self.bump();
                let operand = self.parse_prefix(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(ExprKind::Try(operand), start.merge(end))
            }
            TokenKind::KwComptime => {
                self.bump();
                let operand = self.parse_expr(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(ExprKind::Comptime(operand), start.merge(end))
            }
            TokenKind::KwNosuspend => {
                self.bump();
                let operand = self.parse_expr(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(ExprKind::NoSuspend(operand), start.merge(end))
            }
            TokenKind::KwResume => {
                self.bump();
                let operand = self.parse_expr(allow_init);
                let end = self.ast.expr(operand).span;
                self.alloc_expr(ExprKind::Resume(operand), start.merge(end))
            }
            TokenKind::KwSuspend => {
                self.bump();
                let body = if *self.peek() == TokenKind::LBrace {
                    Some(self.parse_block(None))
                } else {
                    None
                };
                self.alloc_expr(ExprKind::Suspend(body), start.merge(self.prev_span()))
            }
            TokenKind::Question => {
                self.bump();
                let inner = self.parse_prefix(allow_init);
                let end = self.ast.expr(inner).span;
                self.alloc_expr(ExprKind::OptionalType(inner), start.merge(end))
            }
            TokenKind::Star => {
                self.bump();
                self.parse_ptr_type_rest(start, PtrSize::One, None, allow_init)
            }
            TokenKind::LBracket => self.parse_bracket_type(start, allow_init),
            TokenKind::KwAnyframe => {
                self.bump();
                let child = if self.eat(&TokenKind::Arrow) {
                    Some(self.parse_type_expr())
                } else {
                    None
                };
                self.alloc_expr(ExprKind::AnyFrameType(child), start.merge(self.prev_span()))
            }
            _ => self.parse_error_union_expr(allow_init),
        }
    }

    fn parse_ptr_type_rest(
        &mut self,
        start: Span,
        size: PtrSize,
        sentinel: Option<ExprId>,
        allow_init: bool,
    ) -> ExprId {
        let mut is_const = false;
        let mut is_volatile = false;
        let mut is_allowzero = false;
        let mut align = None;
        let mut align_bit_range = None;
        let mut addrspace = None;
        loop {
            match self.peek() {
                TokenKind::KwConst => {
                    self.bump();
                    is_const = true;
                }
                TokenKind::KwVolatile => {
                    self.bump();
                    is_volatile = true;
                }
                TokenKind::KwAllowzero => {
                    self.bump();
                    is_allowzero = true;
                }
                TokenKind::KwAlign => {
                    self.bump();
                    self.expect(&TokenKind::LParen, "'(' after align");
                    let a = self.parse_expr(true);
                    align = Some(a);
                    if self.eat(&TokenKind::Colon) {
                        let bit_off = self.parse_expr(true);
                        self.expect(&TokenKind::Colon, "':' in packed align");
                        let host_size = self.parse_expr(true);
                        align_bit_range = Some((bit_off, host_size));
                    }
                    self.expect(&TokenKind::RParen, "')' after align");
                }
                TokenKind::KwAddrspace => {
                    self.bump();
                    self.expect(&TokenKind::LParen, "'(' after addrspace");
                    addrspace = Some(self.parse_expr(true));
                    self.expect(&TokenKind::RParen, "')' after addrspace");
                }
                _ => break,
            }
        }
        let child = self.parse_prefix(allow_init);
        let end = self.ast.expr(child).span;

        self.alloc_expr(
            ExprKind::PtrType(Box::new(PtrType {
                size,
                is_const,
                is_volatile,
                is_allowzero,
                align,
                align_bit_range,
                addrspace,
                sentinel,
                child,
            })),
            start.merge(end),
        )
    }

    fn parse_bracket_type(&mut self, start: Span, allow_init: bool) -> ExprId {
        self.bump(); // '['
        // Slice: `[]T` or `[:sentinel]T`
        if self.eat(&TokenKind::RBracket) {
            return self.parse_ptr_type_rest(start, PtrSize::Slice, None, allow_init);
        }
        if self.eat(&TokenKind::Colon) {
            let sentinel = self.parse_expr(true);
            self.expect(&TokenKind::RBracket, "']' after slice sentinel");
            return self.parse_ptr_type_rest(start, PtrSize::Slice, Some(sentinel), allow_init);
        }
        // Many / C pointer: `[*]T`, `[*:sentinel]T`, `[*c]T`
        if self.eat(&TokenKind::Star) {
            if matches!(self.peek(), TokenKind::Ident(s) if s == "c")
                && *self.peek_at(1) == TokenKind::RBracket
            {
                self.bump(); // 'c'
                self.bump(); // ']'
                return self.parse_ptr_type_rest(start, PtrSize::C, None, allow_init);
            }
            let sentinel = if self.eat(&TokenKind::Colon) {
                Some(self.parse_expr(true))
            } else {
                None
            };
            self.expect(&TokenKind::RBracket, "']' after many-pointer");
            return self.parse_ptr_type_rest(start, PtrSize::Many, sentinel, allow_init);
        }
        // Array: `[_]T`, `[_:s]T`, `[N]T`, `[N:s]T`
        let len = if self.at_underscore()
            && matches!(self.peek_at(1), TokenKind::RBracket | TokenKind::Colon)
        {
            self.bump();
            None
        } else {
            Some(self.parse_expr(true))
        };
        let sentinel = if self.eat(&TokenKind::Colon) {
            Some(self.parse_expr(true))
        } else {
            None
        };
        self.expect(&TokenKind::RBracket, "']' after array length");
        // Parse child type without consuming `{ ... }` yet, then let array literal `[N]T{ ... }` bind to the whole array type
        let child = self.parse_prefix(false);
        let arr_ty = self.alloc_expr(
            ExprKind::ArrayType {
                len,
                sentinel,
                child,
            },
            start.merge(self.ast.expr(child).span),
        );
        if allow_init && *self.peek() == TokenKind::LBrace {
            let fields = self.parse_init_list();
            let end = self.prev_span();
            self.alloc_expr(
                ExprKind::Init {
                    ty: Some(arr_ty),
                    fields,
                },
                start.merge(end),
            )
        } else {
            arr_ty
        }
    }

    fn parse_error_union_expr(&mut self, allow_init: bool) -> ExprId {
        let lhs = self.parse_suffix(allow_init);
        if self.eat(&TokenKind::Bang) {
            let payload = self.parse_prefix(allow_init);
            let span = self.ast.expr(lhs).span.merge(self.ast.expr(payload).span);
            return self.alloc_expr(ExprKind::ErrorUnion { err: lhs, payload }, span);
        }
        lhs
    }

    fn parse_suffix(&mut self, allow_init: bool) -> ExprId {
        let is_block = self.at_block();
        let mut base = self.parse_primary(allow_init);
        if is_block {
            return base;
        }
        loop {
            match self.peek() {
                TokenKind::Dot => {
                    self.bump();
                    let name = self.expect_ident("field name after '.'");
                    let name_at = self.prev_span();
                    let span = self.ast.expr(base).span.merge(name_at);
                    base = self.alloc_expr(
                        ExprKind::Field {
                            base,
                            name,
                            name_at,
                        },
                        span,
                    );
                }
                TokenKind::DotStar => {
                    self.bump();
                    let span = self.ast.expr(base).span.merge(self.prev_span());
                    base = self.alloc_expr(ExprKind::Deref(base), span);
                }
                TokenKind::DotQuestion => {
                    self.bump();
                    let span = self.ast.expr(base).span.merge(self.prev_span());
                    base = self.alloc_expr(ExprKind::UnwrapOptional(base), span);
                }
                TokenKind::LBracket => {
                    self.bump();
                    let start_idx = self.parse_expr(true);
                    if self.eat(&TokenKind::DotDot) {
                        let end = if !matches!(self.peek(), TokenKind::RBracket | TokenKind::Colon)
                        {
                            Some(self.parse_expr(true))
                        } else {
                            None
                        };
                        let sentinel = if self.eat(&TokenKind::Colon) {
                            Some(self.parse_expr(true))
                        } else {
                            None
                        };
                        self.expect(&TokenKind::RBracket, "']' after slice");
                        let span = self.ast.expr(base).span.merge(self.prev_span());
                        base = self.alloc_expr(
                            ExprKind::Slice {
                                base,
                                start: start_idx,
                                end,
                                sentinel,
                            },
                            span,
                        );
                    } else {
                        self.expect(&TokenKind::RBracket, "']' after index");
                        let span = self.ast.expr(base).span.merge(self.prev_span());
                        base = self.alloc_expr(
                            ExprKind::Index {
                                base,
                                index: start_idx,
                            },
                            span,
                        );
                    }
                }
                TokenKind::LParen => {
                    let lparen = self.span().start;
                    self.bump();
                    let args = self.parse_arg_list();
                    let span = self.ast.expr(base).span.merge(self.prev_span());
                    let call = ExprKind::Call {
                        callee: base,
                        args,
                        lparen,
                    };
                    base = self.alloc_expr(call, span);
                }
                // The grammar's `CurlySuffixExpr` ends at the `}`.
                TokenKind::LBrace if allow_init && self.can_start_init_on(base) => {
                    let fields = self.parse_init_list();
                    let span = self.ast.expr(base).span.merge(self.prev_span());
                    let ty = Some(base);
                    return self.alloc_expr(ExprKind::Init { ty, fields }, span);
                }
                _ => break,
            }
        }
        base
    }

    fn can_start_init_on(&self, base: ExprId) -> bool {
        !matches!(
            self.ast.expr(base).kind,
            ExprKind::Block { .. }
                | ExprKind::If { .. }
                | ExprKind::While { .. }
                | ExprKind::For { .. }
                | ExprKind::Switch { .. }
                | ExprKind::Return(_)
                | ExprKind::Break { .. }
                | ExprKind::Continue { .. }
                | ExprKind::Init { .. }
                | ExprKind::Unreachable
                | ExprKind::IntLit(_)
                | ExprKind::BigIntLit(_)
                | ExprKind::FloatLit(_)
                | ExprKind::CharLit(_)
                | ExprKind::StringLit(_)
        )
    }

    fn parse_arg_list(&mut self) -> Vec<ExprId> {
        let mut args = Vec::new();
        while *self.peek() != TokenKind::RParen && *self.peek() != TokenKind::Eof {
            args.push(self.parse_expr(true));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "')' after argument list");
        args
    }

    fn parse_init_list(&mut self) -> Vec<InitField> {
        let lbrace = self.span();
        self.expect(&TokenKind::LBrace, "'{' in initializer list");
        let mut fields = Vec::new();
        let mut names: Vec<(String, Vec<Span>)> = Vec::new();
        while *self.peek() != TokenKind::RBrace && *self.peek() != TokenKind::Eof {
            let fstart = self.span();
            let named = *self.peek() == TokenKind::Dot
                && matches!(self.peek_at(1), TokenKind::Ident(_))
                && *self.peek_at(2) == TokenKind::Eq;
            // The grammar's `InitList` holds field initializers or expressions.
            match fields.first() {
                Some(InitField::Named { .. }) if !named => {
                    self.err_here("expected field initializer");
                }
                Some(InitField::Positional(_)) if named => {
                    let eq = self
                        .tokens
                        .get(self.pos + 2)
                        .map_or(Span::DUMMY, |t| t.span);
                    self.err_at(eq, "expected ',' after initializer");
                }
                _ => {}
            }
            if named {
                self.bump(); // '.'
                let name = self.expect_ident("field name");
                match names.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, at)) => at.push(self.prev_span()),
                    None => names.push((name.clone(), vec![self.prev_span()])),
                }
                self.bump(); // '='
                let value = self.parse_expr(true);
                fields.push(InitField::Named {
                    name,
                    value,
                    span: fstart.merge(self.prev_span()),
                });
            } else {
                let value = self.parse_expr(true);
                fields.push(InitField::Positional(value));
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBrace, "'}' after initializer list");
        self.check_init_names(lbrace, names);
        fields
    }

    /// A name an initializer gives twice is an error at its first use, as
    /// Zig's AstGen reports it.
    fn check_init_names(&mut self, lbrace: Span, names: Vec<(String, Vec<Span>)>) {
        for (_, at) in names.into_iter().filter(|(_, at)| at.len() > 1) {
            let mut e = ZigError::new(Phase::Parse, at[0], "duplicate struct field name");
            let later = at[1..].iter().map(|&span| (span, "duplicate name here"));
            for (span, message) in later.chain([(lbrace, "struct declared here")]) {
                e.notes.push(ZigNote {
                    span,
                    file: None,
                    message: message.into(),
                });
            }
            self.ast.astgen_errors.push(e);
        }
    }

    /// Whether the next token ends the optional operand of `return`,
    /// `break` and `continue`: it cannot begin an expression.
    fn at_operand_end(&self) -> bool {
        !matches!(
            self.peek(),
            TokenKind::Ident(_)
                | TokenKind::Builtin(_)
                | TokenKind::IntLit(_)
                | TokenKind::BigIntLit(_)
                | TokenKind::FloatLit(_)
                | TokenKind::CharLit(_)
                | TokenKind::StringLit(_)
                | TokenKind::MultilineStringLine(_)
                | TokenKind::KwAnyframe
                | TokenKind::KwAsm
                | TokenKind::KwBreak
                | TokenKind::KwComptime
                | TokenKind::KwContinue
                | TokenKind::KwEnum
                | TokenKind::KwError
                | TokenKind::KwExtern
                | TokenKind::KwFn
                | TokenKind::KwFor
                | TokenKind::KwIf
                | TokenKind::KwInline
                | TokenKind::KwNosuspend
                | TokenKind::KwOpaque
                | TokenKind::KwPacked
                | TokenKind::KwResume
                | TokenKind::KwReturn
                | TokenKind::KwStruct
                | TokenKind::KwSuspend
                | TokenKind::KwSwitch
                | TokenKind::KwTry
                | TokenKind::KwUnion
                | TokenKind::KwUnreachable
                | TokenKind::KwWhile
                | TokenKind::LParen
                | TokenKind::LBracket
                | TokenKind::LBrace
                | TokenKind::Dot
                | TokenKind::Question
                | TokenKind::Bang
                | TokenKind::Tilde
                | TokenKind::Minus
                | TokenKind::MinusPercent
                | TokenKind::Star
                | TokenKind::Amp
        )
    }

    /// Whether a block, an `if`, or a loop is next, which take no suffix.
    fn at_block(&self) -> bool {
        let labeled =
            matches!(self.peek(), TokenKind::Ident(_)) && *self.peek_at(1) == TokenKind::Colon;
        let first = match labeled {
            true => self.peek_at(2),
            false => self.peek(),
        };
        matches!(
            first,
            TokenKind::LBrace
                | TokenKind::KwIf
                | TokenKind::KwWhile
                | TokenKind::KwFor
                | TokenKind::KwInline
        )
    }

    fn parse_primary(&mut self, allow_init: bool) -> ExprId {
        let start = self.span();
        match self.peek().clone() {
            TokenKind::IntLit(v) => {
                self.bump();
                self.alloc_expr(ExprKind::IntLit(v), start)
            }
            TokenKind::BigIntLit(limbs) => {
                self.bump();
                self.alloc_expr(ExprKind::BigIntLit(limbs), start)
            }
            TokenKind::FloatLit(v) => {
                self.bump();
                self.alloc_expr(ExprKind::FloatLit(v), start)
            }
            TokenKind::CharLit(c) => {
                self.bump();
                self.alloc_expr(ExprKind::CharLit(c), start)
            }
            TokenKind::StringLit(bytes) => {
                self.bump();
                self.alloc_expr(ExprKind::StringLit(bytes), start)
            }
            TokenKind::MultilineStringLine(first) => {
                self.bump();
                let mut buf = first;
                while let TokenKind::MultilineStringLine(line) = self.peek().clone() {
                    self.bump();
                    buf.push(b'\n');
                    buf.extend_from_slice(&line);
                }
                self.alloc_expr(ExprKind::StringLit(buf), start.merge(self.prev_span()))
            }
            TokenKind::KwUnreachable => {
                self.bump();
                self.alloc_expr(ExprKind::Unreachable, start)
            }
            TokenKind::Builtin(name) => {
                self.bump();
                self.expect(&TokenKind::LParen, "'(' after builtin");
                let args = self.parse_arg_list();
                if name == "alignCast" {
                    self.mark_align_cast_parent(&args);
                }
                self.alloc_expr(
                    ExprKind::BuiltinCall { name, args },
                    start.merge(self.prev_span()),
                )
            }
            TokenKind::Dot => {
                self.bump();
                if *self.peek() == TokenKind::LBrace {
                    let fields = self.parse_init_list();
                    self.alloc_expr(
                        ExprKind::Init { ty: None, fields },
                        start.merge(self.prev_span()),
                    )
                } else {
                    let name = self.expect_ident("enum literal name after '.'");
                    self.alloc_expr(ExprKind::EnumLiteral(name), start.merge(self.prev_span()))
                }
            }
            TokenKind::LParen => {
                self.bump();
                let inner = self.parse_expr(true);
                self.expect(&TokenKind::RParen, "')'");
                inner
            }
            TokenKind::LBrace => self.parse_block(None),
            TokenKind::Ident(s) => {
                // Check for labeled block / while / for / switch: `lbl: { ... }`, `lbl: while ...`, etc.
                if *self.peek_at(1) == TokenKind::Colon {
                    let after_colon = self.peek_at(2);
                    if matches!(
                        after_colon,
                        TokenKind::LBrace
                            | TokenKind::KwWhile
                            | TokenKind::KwFor
                            | TokenKind::KwSwitch
                            | TokenKind::KwInline
                    ) {
                        self.bump(); // ident
                        self.bump(); // ':'
                        return self.parse_labeled_expr(start, s, Position::Expression);
                    }
                }
                let quoted = self.bump().quoted;
                let id = self.alloc_expr(ExprKind::Ident(s), start);
                if quoted {
                    self.ast.quoted_idents.insert(id);
                }
                id
            }
            TokenKind::KwIf => self.parse_if(start, allow_init, Position::Expression),
            TokenKind::KwWhile => self.parse_while(start, None, false, Position::Expression),
            TokenKind::KwFor => self.parse_for(start, None, false, Position::Expression),
            TokenKind::KwInline => {
                self.bump();
                match self.peek() {
                    TokenKind::KwWhile => self.parse_while(start, None, true, Position::Expression),
                    TokenKind::KwFor => self.parse_for(start, None, true, Position::Expression),
                    _ => {
                        self.err_here("expected 'while' or 'for' after 'inline'");
                        self.alloc_expr(ExprKind::Unreachable, start)
                    }
                }
            }
            TokenKind::KwSwitch => self.parse_switch(start, None),
            TokenKind::KwReturn => {
                self.bump();
                let val = (!self.at_operand_end()).then(|| self.parse_expr(true));
                self.alloc_expr(ExprKind::Return(val), start.merge(self.prev_span()))
            }
            TokenKind::KwBreak => {
                self.bump();
                let label = if self.eat(&TokenKind::Colon) {
                    Some(self.expect_ident("break label"))
                } else {
                    None
                };
                let value = (!self.at_operand_end()).then(|| self.parse_expr(true));
                self.alloc_expr(
                    ExprKind::Break { label, value },
                    start.merge(self.prev_span()),
                )
            }
            TokenKind::KwContinue => {
                self.bump();
                let label = if self.eat(&TokenKind::Colon) {
                    Some(self.expect_ident("continue label"))
                } else {
                    None
                };
                let value =
                    (label.is_some() && !self.at_operand_end()).then(|| self.parse_expr(true));
                self.alloc_expr(
                    ExprKind::Continue { label, value },
                    start.merge(self.prev_span()),
                )
            }
            TokenKind::KwError => {
                self.bump();
                if self.eat(&TokenKind::Dot) {
                    let name = self.expect_ident("error name");
                    self.alloc_expr(ExprKind::ErrorValue(name), start.merge(self.prev_span()))
                } else if self.eat(&TokenKind::LBrace) {
                    let mut names = Vec::new();
                    while *self.peek() != TokenKind::RBrace && *self.peek() != TokenKind::Eof {
                        names.push(self.expect_ident("error set member"));
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(&TokenKind::RBrace, "'}' after error set");
                    self.alloc_expr(ExprKind::ErrorSet(names), start.merge(self.prev_span()))
                } else {
                    self.err_here("expected '.' or '{' after 'error'");
                    self.alloc_expr(ExprKind::ErrorSet(Vec::new()), start)
                }
            }
            TokenKind::KwExtern => {
                self.bump();
                match self.peek() {
                    TokenKind::KwStruct => {
                        self.parse_container(start, ContainerKind::Struct, ContainerLayout::Extern)
                    }
                    TokenKind::KwUnion => {
                        self.parse_container(start, ContainerKind::Union, ContainerLayout::Extern)
                    }
                    TokenKind::KwFn => {
                        let proto =
                            self.parse_fn_proto(LinkageKind::Extern, None, false, false, false);
                        self.alloc_expr(
                            ExprKind::FnType(Box::new(proto)),
                            start.merge(self.prev_span()),
                        )
                    }
                    _ => {
                        self.err_here("expected 'struct', 'union', or 'fn' after 'extern'");
                        self.alloc_expr(ExprKind::Unreachable, start)
                    }
                }
            }
            TokenKind::KwPacked => {
                self.bump();
                match self.peek() {
                    TokenKind::KwStruct => {
                        self.parse_container(start, ContainerKind::Struct, ContainerLayout::Packed)
                    }
                    TokenKind::KwUnion => {
                        self.parse_container(start, ContainerKind::Union, ContainerLayout::Packed)
                    }
                    _ => {
                        self.err_here("expected 'struct' or 'union' after 'packed'");
                        self.alloc_expr(ExprKind::Unreachable, start)
                    }
                }
            }
            TokenKind::KwStruct => {
                self.parse_container(start, ContainerKind::Struct, ContainerLayout::Auto)
            }
            TokenKind::KwEnum => {
                self.parse_container(start, ContainerKind::Enum, ContainerLayout::Auto)
            }
            TokenKind::KwUnion => {
                self.parse_container(start, ContainerKind::Union, ContainerLayout::Auto)
            }
            TokenKind::KwOpaque => {
                self.parse_container(start, ContainerKind::Opaque, ContainerLayout::Auto)
            }
            TokenKind::KwFn => {
                let proto = self.parse_fn_proto(LinkageKind::Normal, None, false, false, false);
                let _ = allow_init;
                self.alloc_expr(
                    ExprKind::FnType(Box::new(proto)),
                    start.merge(self.prev_span()),
                )
            }
            TokenKind::KwAsm => self.parse_asm(start),
            other => {
                self.err_here(format!("unexpected token {other} in expression"));
                self.bump();
                self.alloc_expr(ExprKind::Unreachable, start)
            }
        }
    }

    fn parse_labeled_expr(&mut self, start: Span, name: String, position: Position) -> ExprId {
        let label = Label { name, span: start };
        match self.peek() {
            TokenKind::LBrace => self.parse_block(Some(label)),
            TokenKind::KwWhile => self.parse_while(start, Some(label), false, position),
            TokenKind::KwFor => self.parse_for(start, Some(label), false, position),
            TokenKind::KwSwitch => self.parse_switch(start, Some(label)),
            TokenKind::KwInline => {
                self.bump();
                match self.peek() {
                    TokenKind::KwWhile => self.parse_while(start, Some(label), true, position),
                    TokenKind::KwFor => self.parse_for(start, Some(label), true, position),
                    _ => {
                        self.err_here("expected 'while' or 'for' after 'inline'");
                        self.alloc_expr(ExprKind::Unreachable, start)
                    }
                }
            }
            _ => {
                self.err_here("expected block, loop, or switch after label");
                self.alloc_expr(ExprKind::Unreachable, start)
            }
        }
    }

    fn parse_capture(&mut self) -> Option<Capture> {
        if !self.eat(&TokenKind::Pipe) {
            return None;
        }
        let cap = self.capture("capture name");
        self.expect(&TokenKind::Pipe, "'|' after capture");
        Some(cap)
    }

    /// An `if` and the `else if` arms after it. An arm's `if` ends its
    /// expression, so the arms are parsed in a loop and a chain does not
    /// count toward the parser's depth; each arm's `else` holds the next.
    fn parse_if(&mut self, start: Span, allow_init: bool, position: Position) -> ExprId {
        let mut arms = Vec::new();
        let mut start = start;
        let mut else_expr = loop {
            self.bump(); // 'if'
            self.expect(&TokenKind::LParen, "'(' after 'if'");
            let cond = self.parse_expr(true);
            self.expect(&TokenKind::RParen, "')' after 'if' condition");
            let capture = self.parse_capture();
            let then_expr = match allow_init {
                true => self.parse_expr_or_assign(),
                false => self.parse_expr(false),
            };
            let else_capture = match self.eat(&TokenKind::KwElse) {
                true => self.parse_capture(),
                false => {
                    arms.push((start, cond, capture, then_expr, None));
                    break None;
                }
            };
            arms.push((start, cond, capture, then_expr, else_capture));
            if *self.peek() != TokenKind::KwIf {
                break Some(match allow_init {
                    true => self.parse_else(position),
                    false => self.parse_expr(false),
                });
            }
            start = self.span();
        };
        let end = self.prev_span();
        for (start, cond, capture, then_expr, else_capture) in arms.into_iter().rev() {
            let kind = ExprKind::If {
                cond,
                capture,
                then_expr,
                else_capture,
                else_expr,
            };
            else_expr = Some(self.alloc_expr(kind, start.merge(end)));
        }
        else_expr.expect("an `if` arm")
    }

    fn parse_while(
        &mut self,
        start: Span,
        label: Option<Label>,
        is_inline: bool,
        position: Position,
    ) -> ExprId {
        self.bump(); // 'while'
        self.expect(&TokenKind::LParen, "'(' after 'while'");
        let cond = self.parse_expr(true);
        self.expect(&TokenKind::RParen, "')' after 'while' condition");
        let capture = self.parse_capture();
        let cont = if self.eat(&TokenKind::Colon) {
            self.expect(&TokenKind::LParen, "'(' in while continue expression");
            let c = self.parse_expr_or_assign();
            self.expect(&TokenKind::RParen, "')' after while continue expression");
            Some(c)
        } else {
            None
        };
        let body = self.parse_expr_or_assign();
        let (else_capture, else_expr) = if self.eat(&TokenKind::KwElse) {
            let ec = self.parse_capture();
            let ee = self.parse_else(position);
            (ec, Some(ee))
        } else {
            (None, None)
        };
        self.alloc_expr(
            ExprKind::While {
                label,
                is_inline,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
            },
            start.merge(self.prev_span()),
        )
    }

    fn parse_expr_or_assign(&mut self) -> ExprId {
        let start = self.span();
        let lhs = self.parse_expr(true);
        let lhs_is_lvalue = matches!(
            self.ast.expr(lhs).kind,
            ExprKind::Ident(_)
                | ExprKind::Field { .. }
                | ExprKind::Index { .. }
                | ExprKind::Deref(_)
        );
        if lhs_is_lvalue && *self.peek() == TokenKind::Comma && self.looks_like_destructure_assign()
        {
            let mut targets = vec![DestructureTarget::Expr(lhs)];
            while self.eat(&TokenKind::Comma) {
                targets.push(self.parse_destructure_target());
            }
            self.expect(&TokenKind::Eq, "'=' in destructuring assignment");
            let value = self.parse_expr(true);
            let span = start.merge(self.prev_span());
            let stmt = self.alloc_stmt(
                StmtKind::Destructure {
                    targets,
                    value,
                    is_comptime: false,
                },
                span,
            );
            return self.alloc_expr(
                ExprKind::Block {
                    label: None,
                    stmts: vec![stmt],
                },
                span,
            );
        }
        if let Some(op) = self.try_eat_assign_op() {
            let rhs = self.parse_expr(true);
            let span = start.merge(self.prev_span());
            let stmt = self.alloc_stmt(StmtKind::Assign { lhs, op, rhs }, span);
            return self.alloc_expr(
                ExprKind::Block {
                    label: None,
                    stmts: vec![stmt],
                },
                span,
            );
        }
        lhs
    }

    /// Look ahead past `, ...` (respecting nesting) to see if `=` follows before a delimiter
    /// like `}` / `;` / `)` / `=>`. This prevents switch prong commas from being misread as
    /// destructuring assignments.
    fn looks_like_destructure_assign(&self) -> bool {
        let mut i = self.pos;
        let mut depth = 0usize;
        let mut expect_target_start = false;
        while i < self.tokens.len() {
            let tk = &self.tokens[i].kind;
            if depth == 0 && expect_target_start {
                match tk {
                    TokenKind::Ident(_)
                    | TokenKind::KwConst
                    | TokenKind::KwVar
                    | TokenKind::KwComptime
                    | TokenKind::KwThreadlocal => {
                        expect_target_start = false;
                    }
                    _ => return false,
                }
            }
            match tk {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                }
                TokenKind::Comma if depth == 0 => {
                    expect_target_start = true;
                }
                TokenKind::Eq if depth == 0 => return true,
                TokenKind::Semi
                | TokenKind::FatArrow
                | TokenKind::KwElse
                | TokenKind::Colon
                | TokenKind::Eof
                    if depth == 0 =>
                {
                    return false;
                }
                _ => {}
            }
            i += 1;
        }
        false
    }

    fn parse_for(
        &mut self,
        start: Span,
        label: Option<Label>,
        is_inline: bool,
        position: Position,
    ) -> ExprId {
        self.bump(); // 'for'
        self.expect(&TokenKind::LParen, "'(' after 'for'");
        let mut inputs = Vec::new();
        while *self.peek() != TokenKind::RParen && *self.peek() != TokenKind::Eof {
            let first = self.parse_expr(true);
            if self.eat(&TokenKind::DotDot) {
                let end = if !matches!(self.peek(), TokenKind::Comma | TokenKind::RParen) {
                    Some(self.parse_expr(true))
                } else {
                    None
                };
                inputs.push(ForInput::Range { start: first, end });
            } else {
                inputs.push(ForInput::Expr(first));
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "')' after 'for' inputs");
        let mut captures = Vec::new();
        if self.eat(&TokenKind::Pipe) {
            while *self.peek() != TokenKind::Pipe && *self.peek() != TokenKind::Eof {
                captures.push(self.capture("for capture"));
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::Pipe, "'|' after for captures");
        }
        let body = self.parse_expr_or_assign();
        let else_expr = if self.eat(&TokenKind::KwElse) {
            Some(self.parse_else(position))
        } else {
            None
        };
        self.alloc_expr(
            ExprKind::For {
                label,
                is_inline,
                inputs,
                captures,
                body,
                else_expr,
            },
            start.merge(self.prev_span()),
        )
    }

    fn parse_switch(&mut self, start: Span, label: Option<Label>) -> ExprId {
        self.bump(); // 'switch'
        self.expect(&TokenKind::LParen, "'(' after 'switch'");
        let cond = self.parse_expr(true);
        self.expect(&TokenKind::RParen, "')' after 'switch' expression");
        self.expect(&TokenKind::LBrace, "'{' after 'switch'");
        let mut prongs = Vec::new();
        while *self.peek() != TokenKind::RBrace && *self.peek() != TokenKind::Eof {
            let pstart = self.span();
            let is_inline = self.eat(&TokenKind::KwInline);
            let mut cases = Vec::new();
            let mut is_else = false;
            if self.eat(&TokenKind::KwElse) {
                is_else = true;
            } else {
                while *self.peek() != TokenKind::FatArrow && *self.peek() != TokenKind::Eof {
                    if self.at_underscore()
                        && matches!(self.peek_at(1), TokenKind::Comma | TokenKind::FatArrow)
                    {
                        self.bump();
                        cases.push(SwitchCase::Unnamed);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                        continue;
                    }
                    let lo = self.parse_expr(true);
                    if self.eat(&TokenKind::DotDotDot) {
                        let hi = self.parse_expr(true);
                        cases.push(SwitchCase::Range(lo, hi));
                    } else {
                        cases.push(SwitchCase::Single(lo));
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
            }
            self.expect(&TokenKind::FatArrow, "'=>' in switch prong");
            let (capture, tag_capture) = if self.eat(&TokenKind::Pipe) {
                let cap = self.capture("switch prong capture");
                let tcap = if self.eat(&TokenKind::Comma) {
                    let name = self.expect_decl_name("switch tag capture");
                    let span = self.prev_span();
                    Some(Capture {
                        name,
                        is_ptr: false,
                        span,
                    })
                } else {
                    None
                };
                self.expect(&TokenKind::Pipe, "'|' after switch capture");
                (Some(cap), tcap)
            } else {
                (None, None)
            };
            let body = self.parse_expr_or_assign();
            let _ = self.eat(&TokenKind::Comma);
            prongs.push(SwitchProng {
                is_inline,
                cases,
                is_else,
                capture,
                tag_capture,
                body,
                span: pstart.merge(self.prev_span()),
            });
        }
        self.expect(&TokenKind::RBrace, "'}' after switch");
        self.alloc_expr(
            ExprKind::Switch {
                label,
                cond,
                prongs,
            },
            start.merge(self.prev_span()),
        )
    }

    fn parse_container(
        &mut self,
        start: Span,
        kind: ContainerKind,
        layout: ContainerLayout,
    ) -> ExprId {
        self.bump(); // struct / enum / union / opaque
        let mut backing_ty = None;
        let mut union_tag = UnionTag::None;

        if self.eat(&TokenKind::LParen) {
            match kind {
                ContainerKind::Union => {
                    if self.eat(&TokenKind::KwEnum) {
                        union_tag = UnionTag::AutoEnum;
                        if self.eat(&TokenKind::LParen) {
                            backing_ty = Some(self.parse_type_expr());
                            self.expect(&TokenKind::RParen, "')' after union(enum(T))");
                        }
                    } else {
                        union_tag = UnionTag::Explicit(self.parse_type_expr());
                    }
                }
                ContainerKind::Enum | ContainerKind::Struct => {
                    backing_ty = Some(self.parse_type_expr());
                }
                ContainerKind::Opaque => {}
            }
            self.expect(&TokenKind::RParen, "')' after container header");
        }

        self.expect(&TokenKind::LBrace, "'{' in container definition");
        let mut members = Vec::new();
        let mut non_exhaustive = false;
        while *self.peek() != TokenKind::RBrace && *self.peek() != TokenKind::Eof {
            // Non-exhaustive enum marker: `_` followed by `,` or `}`.
            if kind == ContainerKind::Enum
                && self.at_underscore()
                && matches!(self.peek_at(1), TokenKind::Comma | TokenKind::RBrace)
            {
                self.bump();
                let _ = self.eat(&TokenKind::Comma);
                non_exhaustive = true;
                continue;
            }
            let before = self.pos;
            if let Some(m) = self.parse_container_member(kind) {
                members.push(m);
            }
            if self.pos == before {
                self.err_here(format!("unexpected token {} in container", self.peek()));
                self.bump();
            }
            if self.errors.len() >= 32 {
                break;
            }
        }
        self.expect(&TokenKind::RBrace, "'}' after container");
        self.check_member_names(&members);
        self.alloc_expr(
            ExprKind::Container {
                kind,
                layout,
                backing_ty,
                union_tag,
                non_exhaustive,
                members,
            },
            start.merge(self.prev_span()),
        )
    }

    fn parse_asm(&mut self, start: Span) -> ExprId {
        self.bump(); // 'asm'
        let is_volatile = self.eat(&TokenKind::KwVolatile);
        self.expect(&TokenKind::LParen, "'(' after asm");
        let template = self.parse_expr(true);
        let mut outputs = Vec::new();
        let mut inputs = Vec::new();
        let mut clobbers = Vec::new();

        if self.eat(&TokenKind::Colon) {
            // Outputs
            while !matches!(
                self.peek(),
                TokenKind::Colon | TokenKind::RParen | TokenKind::Eof
            ) {
                self.expect(&TokenKind::LBracket, "'[' in asm output");
                let name = self.expect_ident("asm output name");
                self.expect(&TokenKind::RBracket, "']' in asm output");
                let constraint = match self.peek().clone() {
                    TokenKind::StringLit(b) => {
                        self.bump();
                        String::from_utf8_lossy(&b).into_owned()
                    }
                    _ => String::new(),
                };
                self.expect(&TokenKind::LParen, "'(' in asm output");
                let (target, ret_ty) = if self.eat(&TokenKind::Arrow) {
                    (None, Some(self.parse_type_expr()))
                } else {
                    (Some(self.parse_expr(true)), None)
                };
                self.expect(&TokenKind::RParen, "')' in asm output");
                outputs.push(AsmOutput {
                    name,
                    constraint,
                    target,
                    ret_ty,
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            if self.eat(&TokenKind::Colon) {
                // Inputs
                while !matches!(
                    self.peek(),
                    TokenKind::Colon | TokenKind::RParen | TokenKind::Eof
                ) {
                    self.expect(&TokenKind::LBracket, "'[' in asm input");
                    let name = self.expect_ident("asm input name");
                    self.expect(&TokenKind::RBracket, "']' in asm input");
                    let constraint = match self.peek().clone() {
                        TokenKind::StringLit(b) => {
                            self.bump();
                            String::from_utf8_lossy(&b).into_owned()
                        }
                        _ => String::new(),
                    };
                    self.expect(&TokenKind::LParen, "'(' in asm input");
                    let expr = self.parse_expr(true);
                    self.expect(&TokenKind::RParen, "')' in asm input");
                    inputs.push(AsmInput {
                        name,
                        constraint,
                        expr,
                    });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                if self.eat(&TokenKind::Colon) {
                    // Clobbers: either `"reg", ...` or Zig 0.15 `.{ .reg = true, ... }`.
                    if *self.peek() == TokenKind::Dot && *self.peek_at(1) == TokenKind::LBrace {
                        self.bump(); // '.'
                        let fields = self.parse_init_list();
                        for f in fields {
                            if let InitField::Named { name, .. } = f {
                                clobbers.push(name);
                            }
                        }
                    } else {
                        while *self.peek() != TokenKind::RParen && *self.peek() != TokenKind::Eof {
                            if let TokenKind::StringLit(b) = self.peek().clone() {
                                self.bump();
                                clobbers.push(String::from_utf8_lossy(&b).into_owned());
                            } else {
                                let _ = self.parse_expr(true);
                            }
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                }
            }
        }
        self.expect(&TokenKind::RParen, "')' after asm");
        self.alloc_expr(
            ExprKind::Asm(Box::new(AsmExpr {
                is_volatile,
                template,
                outputs,
                inputs,
                clobbers,
            })),
            start.merge(self.prev_span()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zig::ast::{ContainerMember, DeclKind};

    /// A file's members in order: a declaration, a function, a test.
    #[test]
    fn a_file_parses_into_its_members() {
        let ast = parse(
            "const S = struct { x: u32 };\npub fn f(s: S) u32 { return s.x; }\ntest \"t\" {}\n",
        )
        .expect("parse");
        let kinds: Vec<&str> = (ast.root_members.iter())
            .map(|m| match m {
                ContainerMember::Decl(d) => match ast.decl(*d).kind {
                    DeclKind::Var(_) => "var",
                    DeclKind::Fn(_) => "fn",
                },
                ContainerMember::Test(_) => "test",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["var", "fn", "test"]);
    }

    /// Fields and declarations of one container take distinct names; the
    /// same name in two containers is no conflict.
    #[test]
    fn a_member_name_taken_twice_is_an_error() {
        for (src, name) in [
            ("const a = 1;\nconst a = 2;", "a"),
            ("const S = struct { x: u32, x: u8 };", "x"),
            ("const S = struct { x: u32, fn x() void {} };", "x"),
        ] {
            assert_eq!(
                astgen_errors(src)[0].message,
                alloc::format!("duplicate member name `{name}`")
            );
        }
        assert!(
            astgen_errors("const S = struct { x: u32 };\nconst T = struct { x: u32 };").is_empty()
        );
    }

    /// The errors AstGen reports, which the file raises when it is analyzed.
    fn astgen_errors(src: &str) -> Vec<ZigError> {
        parse(src).expect(src).astgen_errors
    }

    fn first_error(src: &str) -> alloc::string::String {
        parse(src).unwrap_err()[0].message.clone()
    }

    #[test]
    fn two_stars_form_nested_pointers_but_no_repetition_operator() {
        assert!(parse("const P = **const u8;").is_ok());
        let src = "const a = [_]u8{1, 2} ** 2;";
        let errs = parse(src).expect_err(src);
        assert_eq!(
            errs[0].message,
            "binary operator '*' has whitespace on one side, but not the other"
        );
        assert_eq!(errs[0].span.start, 22);
    }

    #[test]
    fn local_declarations_require_an_initializer() {
        for decl in ["var a: u32", "var a", "const a: u32", "comptime var a: u32"] {
            let src = alloc::format!("fn f() void {{ {decl}; }}");
            assert_eq!(first_error(&src), "expected '=', found ';'");
        }
        assert!(parse("extern var g: u32; fn f() void { var a: u32 = undefined; }").is_ok());
    }

    /// An initializer list holds field initializers or expressions, as the
    /// grammar's `InitList`: an element of the other form is an error.
    #[test]
    fn an_initializer_list_does_not_mix_fields_and_expressions() {
        assert_eq!(
            first_error("const x = .{ .a = 1, 2 };"),
            "expected field initializer"
        );
        assert_eq!(
            first_error("const x = .{ 1, .a = 2 };"),
            "expected ',' after initializer"
        );
        assert!(parse("const x = .{ .a = 1, .b = 2 };\nconst y = .{ 1, .a };").is_ok());
    }

    /// A parse error names the token it met as spelled.
    #[test]
    fn parse_errors_name_the_token_as_spelled() {
        assert_eq!(
            first_error("const x = 1 +;"),
            "unexpected token ';' in expression"
        );
        assert_eq!(
            first_error("const x = 1"),
            "expected ';' after declaration, found end of file"
        );
    }

    /// A declaration, parameter or capture may take a primitive's name only
    /// as `@"name"`; a field, and a parameter of a function type or of an
    /// extern function, may take it as is.
    #[test]
    fn a_declaration_may_not_shadow_a_primitive() {
        let shadows = [
            ("const u100 = 1;", "u100"),
            ("fn f(c_int: u8) void { _ = c_int; }", "c_int"),
            ("fn i7() void {}", "i7"),
            ("fn f() void { var bool = 1; _ = &bool; }", "bool"),
            ("fn f(x: ?u8) void { if (x) |f16| _ = f16; }", "f16"),
            ("fn f(x: []u8) void { for (x) |usize| _ = usize; }", "usize"),
        ];
        for (src, name) in shadows {
            let errs = astgen_errors(src);
            assert_eq!(
                errs[0].message,
                alloc::format!("name shadows primitive '{name}'")
            );
            let note = alloc::format!("consider using @\"{name}\" to disambiguate");
            assert_eq!(errs[0].notes[0].message, note, "{src}");
        }
        for src in [
            "const @\"u8\" = 1;",
            "const S = struct { u8: u8 };",
            "const T = fn (u8: u8) void;",
            "extern fn getauxval(type: c_ulong) c_ulong;",
            "const uint = 1;",
            "const u_8 = 1;",
        ] {
            assert!(astgen_errors(src).is_empty(), "{src}");
        }
    }

    /// An arm's `if` ends its expression, so an `else if` chain longer than
    /// the parser's depth parses, each arm's `else` holding the next arm.
    #[test]
    fn an_else_if_chain_longer_than_the_parser_depth_parses() {
        let arms: String = (0..4 * MAX_DEPTH)
            .map(|i| alloc::format!("if (x == {i}) {i} else "))
            .collect();
        let src = alloc::format!("fn f(x: u32) u32 {{\n    return {arms}0;\n}}\n");
        let ast = parse(&src).expect("the chain parses");
        let at = src.find("if").expect("an `if`") as u32;
        let first = (ast.exprs.iter())
            .position(|e| matches!(e.kind, ExprKind::If { .. }) && e.span.start == at);
        let (mut arm, mut arms) = (first.map(|i| ExprId(i as u32)), 0);
        while let Some(id) = arm {
            let ExprKind::If {
                cond, else_expr, ..
            } = ast.expr(id).kind
            else {
                break;
            };
            let ExprKind::Binary { rhs, .. } = ast.expr(cond).kind else {
                panic!("arm {arms}: the condition is not a comparison");
            };
            assert!(matches!(ast.expr(rhs).kind, ExprKind::IntLit(v) if v == arms as u128));
            (arm, arms) = (else_expr, arms + 1);
        }
        assert_eq!(arms, 4 * MAX_DEPTH);
    }

    /// Nesting past the parser's depth is an error, not a stack the parser
    /// runs out of; the driver's stack is 64 MiB at the least.
    #[test]
    fn nesting_past_the_parser_depth_is_an_error() {
        let deep = alloc::format!("const x = {}1{};", "(".repeat(1000), ")".repeat(1000));
        let run = move || assert_eq!(first_error(&deep), "parser recursion limit exceeded");
        let thread = std::thread::Builder::new().stack_size(64 << 20).spawn(run);
        thread.expect("spawn").join().expect("no overflow");
    }
}
