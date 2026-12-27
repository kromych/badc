//! Type-expression parsing for the C3 frontend.

use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

use super::Parser;
use crate::c3::ast::{GenericArg, PrimType, TypeExpr, TypeExprKind};
use crate::c3::token::TokenKind;

impl Parser {
    pub(crate) fn token_to_prim(kind: &TokenKind) -> Option<PrimType> {
        Some(match kind {
            TokenKind::Void => PrimType::Void,
            TokenKind::Bool => PrimType::Bool,
            TokenKind::Char => PrimType::Char,
            TokenKind::Ichar => PrimType::Ichar,
            TokenKind::Short => PrimType::Short,
            TokenKind::Ushort => PrimType::Ushort,
            TokenKind::Int => PrimType::Int,
            TokenKind::Uint => PrimType::Uint,
            TokenKind::Long => PrimType::Long,
            TokenKind::Ulong => PrimType::Ulong,
            TokenKind::Int128 => PrimType::Int128,
            TokenKind::Uint128 => PrimType::Uint128,
            TokenKind::Isz => PrimType::Isz,
            TokenKind::Usz => PrimType::Usz,
            TokenKind::Iptr => PrimType::Iptr,
            TokenKind::Uptr => PrimType::Uptr,
            TokenKind::Float16 => PrimType::Float16,
            TokenKind::BFloat => PrimType::BFloat,
            TokenKind::Float => PrimType::Float,
            TokenKind::Double => PrimType::Double,
            TokenKind::Any => PrimType::Any,
            TokenKind::Fault => PrimType::Fault,
            TokenKind::Typeid => PrimType::Typeid,
            _ => return None,
        })
    }

    /// True if the current token stream can begin a type expression.
    pub(crate) fn starts_type(&self) -> bool {
        if self.peek_kind().is_primitive_type() {
            return true;
        }
        match self.peek_kind() {
            TokenKind::TypeIdent(_)
            | TokenKind::CtTypeIdent(_)
            | TokenKind::CtTypeof
            | TokenKind::CtTypefrom => true,
            TokenKind::Ident(_) => self.looks_like_qualified_type(),
            _ => false,
        }
    }

    pub(crate) fn looks_like_qualified_type(&self) -> bool {
        let mut idx = 0usize;
        while matches!(self.peek_at(idx), TokenKind::Ident(_))
            && *self.peek_at(idx + 1) == TokenKind::Scope
        {
            idx += 2;
        }
        idx > 0 && matches!(self.peek_at(idx), TokenKind::TypeIdent(_))
    }

    pub(crate) fn parse_type(&mut self) -> TypeExpr {
        if !self.enter_depth() {
            return TypeExpr {
                kind: TypeExprKind::Prim(PrimType::Int),
                span: self.peek().span,
            };
        }
        let base = self.parse_base_type();
        let res = self.parse_type_suffixes(base);
        self.leave_depth();
        res
    }

    pub(crate) fn parse_base_type(&mut self) -> TypeExpr {
        let start = self.peek().span;
        // A reserved compile-time type, represented by its name in the AST.
        if self.eat(&TokenKind::UntypedList) {
            return TypeExpr {
                kind: TypeExprKind::Named {
                    path: alloc::vec!["untypedlist".into()],
                    generic_args: Vec::new(),
                },
                span: start,
            };
        }
        if let Some(prim) = Self::token_to_prim(self.peek_kind()) {
            self.bump();
            return TypeExpr {
                kind: TypeExprKind::Prim(prim),
                span: start,
            };
        }
        if self.eat(&TokenKind::CtTypeof) {
            self.expect(&TokenKind::LParen, "`(`");
            let e = self.parse_expr();
            let end = self.expect(&TokenKind::RParen, "`)`");
            return TypeExpr {
                kind: TypeExprKind::Typeof(Box::new(e)),
                span: start.merge(end),
            };
        }
        if self.eat(&TokenKind::CtTypefrom) {
            self.expect(&TokenKind::LParen, "`(`");
            let e = self.parse_expr();
            let end = self.expect(&TokenKind::RParen, "`)`");
            return TypeExpr {
                kind: TypeExprKind::CtTypefrom(Box::new(e)),
                span: start.merge(end),
            };
        }
        if self.eat(&TokenKind::Fn) {
            return self.parse_fn_ptr_type(start);
        }
        if matches!(
            self.peek_kind(),
            TokenKind::TypeIdent(_) | TokenKind::CtTypeIdent(_) | TokenKind::Ident(_)
        ) {
            let mut path = Vec::new();
            let mut span = self.peek().span;
            while matches!(self.peek_kind(), TokenKind::Ident(_))
                && *self.peek_at(1) == TokenKind::Scope
            {
                let (seg, seg_sp) = self.expect_any_ident("module segment");
                self.bump(); // `::`
                path.push(seg);
                span = span.merge(seg_sp);
            }
            let is_ct_ty = matches!(self.peek_kind(), TokenKind::CtTypeIdent(_));
            let (tname, tsp) = self.expect_any_ident("type name");
            if path.is_empty() && tname == "isz" {
                self.err(
                    tsp,
                    "Expected a type here. Use 'sz' for the signed size type.",
                );
            }
            path.push(if is_ct_ty { format!("${tname}") } else { tname });
            span = span.merge(tsp);
            let mut generic_args = Vec::new();
            if *self.peek_kind() == TokenKind::LBrace && self.looks_like_generic_args() {
                let (args, end) = self.parse_generic_args();
                generic_args = args;
                span = span.merge(end);
            }
            return TypeExpr {
                kind: TypeExprKind::Named { path, generic_args },
                span,
            };
        }
        let sp = self.peek().span;
        self.err(sp, format!("expected type, found `{:?}`", self.peek_kind()));
        TypeExpr {
            kind: TypeExprKind::Prim(PrimType::Void),
            span: sp,
        }
    }

    fn parse_fn_ptr_type(&mut self, start: crate::c3::span::Span) -> TypeExpr {
        let ret = self.parse_type();
        self.expect(&TokenKind::LParen, "`(`");
        let mut params = Vec::new();
        let mut param_names = Vec::new();
        let mut param_defaults = Vec::new();
        let mut variadic = false;
        while !self.at_eof() && *self.peek_kind() != TokenKind::RParen {
            if self.eat(&TokenKind::Ellipsis) {
                variadic = true;
                break;
            }
            if matches!(self.peek_kind(), TokenKind::Ident(_))
                && *self.peek_at(1) == TokenKind::Ellipsis
            {
                let (pname, nsp) = self.expect_any_ident("parameter name");
                let esp = self.bump().span;
                params.push(TypeExpr {
                    kind: TypeExprKind::Slice(Box::new(TypeExpr {
                        kind: TypeExprKind::Prim(PrimType::Any),
                        span: nsp,
                    })),
                    span: nsp.merge(esp),
                });
                param_names.push(Some(pname));
                param_defaults.push(None);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
                continue;
            }
            let mut pty = self.parse_type();
            if self.eat(&TokenKind::Ellipsis) {
                let sp = pty.span.merge(self.prev_span());
                pty = TypeExpr {
                    kind: TypeExprKind::Slice(Box::new(pty)),
                    span: sp,
                };
            }
            let pname = if let TokenKind::Ident(s) = self.peek_kind().clone() {
                self.bump();
                Some(s)
            } else {
                None
            };
            let pdef = if self.eat(&TokenKind::Eq) {
                Some(self.parse_expr())
            } else {
                None
            };
            params.push(pty);
            param_names.push(pname);
            param_defaults.push(pdef);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RParen, "`)`");
        TypeExpr {
            kind: TypeExprKind::FnPtr {
                ret: Box::new(ret),
                params,
                param_names,
                param_defaults,
                variadic,
            },
            span: start.merge(end),
        }
    }

    pub(crate) fn parse_type_suffixes(&mut self, mut ty: TypeExpr) -> TypeExpr {
        loop {
            match self.peek_kind() {
                TokenKind::Star => {
                    let sp = self.bump().span;
                    let span = ty.span.merge(sp);
                    ty = TypeExpr {
                        kind: TypeExprKind::Ptr(Box::new(ty)),
                        span,
                    };
                }
                TokenKind::LBracket => {
                    self.bump();
                    if self.eat(&TokenKind::RBracket) {
                        let span = ty.span.merge(self.prev_span());
                        ty = TypeExpr {
                            kind: TypeExprKind::Slice(Box::new(ty)),
                            span,
                        };
                    } else if self.eat(&TokenKind::Star) {
                        let end = self.expect(&TokenKind::RBracket, "`]`");
                        let span = ty.span.merge(end);
                        ty = TypeExpr {
                            kind: TypeExprKind::InferredArray(Box::new(ty)),
                            span,
                        };
                    } else {
                        let len = self.parse_expr();
                        let end = self.expect(&TokenKind::RBracket, "`]`");
                        let span = ty.span.merge(end);
                        ty = TypeExpr {
                            kind: TypeExprKind::Array(Box::new(ty), Box::new(len)),
                            span,
                        };
                    }
                }
                TokenKind::LVec => {
                    self.bump();
                    if self.eat(&TokenKind::Star) {
                        let end = self.expect(&TokenKind::RVec, "`>]`");
                        let span = ty.span.merge(end);
                        ty = TypeExpr {
                            kind: TypeExprKind::InferredVector(Box::new(ty)),
                            span,
                        };
                    } else {
                        let len = self.parse_expr();
                        let end = self.expect(&TokenKind::RVec, "`>]`");
                        let span = ty.span.merge(end);
                        ty = TypeExpr {
                            kind: TypeExprKind::Vector(Box::new(ty), Box::new(len)),
                            span,
                        };
                    }
                }
                TokenKind::Question => {
                    let sp = self.bump().span;
                    let span = ty.span.merge(sp);
                    ty = TypeExpr {
                        kind: TypeExprKind::Optional(Box::new(ty)),
                        span,
                    };
                }
                TokenKind::Scope
                    if matches!(
                        self.peek_at(1),
                        TokenKind::Ident(s)
                            if matches!(s.as_str(), "inner" | "returns") && !matches!(ty.kind, TypeExprKind::TypeAssoc { .. })
                    ) =>
                {
                    self.bump(); // `::`
                    let (prop, psp) = self.expect_any_ident("associated type");
                    let span = ty.span.merge(psp);
                    ty = TypeExpr {
                        kind: TypeExprKind::TypeAssoc {
                            ty: Box::new(ty),
                            prop,
                            prop_span: psp,
                        },
                        span,
                    };
                }
                TokenKind::AtIdent(s) if s == "simd" => {
                    let sp = self.bump().span;
                    let span = ty.span.merge(sp);
                    ty = TypeExpr {
                        kind: TypeExprKind::Simd(Box::new(ty)),
                        span,
                    };
                }
                _ => break,
            }
        }
        ty
    }

    /// Look ahead past `{ ... }` to distinguish generic arguments `List{int}`
    /// from struct/block braces. Generic args never start with `.field =` or
    /// contain `;`, and cannot be empty.
    pub(crate) fn looks_like_generic_args(&self) -> bool {
        if *self.peek_kind() != TokenKind::LBrace {
            return false;
        }
        // Empty `{}` or designated init `{ .x = ... }` is never generic args.
        if matches!(
            self.peek_at(1),
            TokenKind::RBrace | TokenKind::Dot | TokenKind::Semi
        ) {
            return false;
        }
        // Scan balanced braces for a closing `}` without encountering `;`.
        let mut depth = 0usize;
        let mut i = 0usize;
        loop {
            match self.peek_at(i) {
                TokenKind::Eof | TokenKind::Semi => return false,
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        // A type's generic argument list is followed by type suffixes,
                        // variable/param name, `::`, `.`, `(`, `,`, `)`, `;`, `}`, `=`, `{`.
                        return matches!(
                            self.peek_at(i + 1),
                            TokenKind::Star
                                | TokenKind::LBracket
                                | TokenKind::RBracket
                                | TokenKind::LVec
                                | TokenKind::RVec
                                | TokenKind::Question
                                | TokenKind::Ident(_)
                                | TokenKind::TypeIdent(_)
                                | TokenKind::ConstIdent(_)
                                | TokenKind::AtIdent(_)
                                | TokenKind::Scope
                                | TokenKind::Dot
                                | TokenKind::Colon
                                | TokenKind::LParen
                                | TokenKind::RParen
                                | TokenKind::Comma
                                | TokenKind::Semi
                                | TokenKind::RBrace
                                | TokenKind::Eq
                                | TokenKind::EqEq
                                | TokenKind::BangEq
                                | TokenKind::Lt
                                | TokenKind::LtEq
                                | TokenKind::Gt
                                | TokenKind::GtEq
                                | TokenKind::Plus
                                | TokenKind::Minus
                                | TokenKind::Slash
                                | TokenKind::Percent
                                | TokenKind::AmpAmp
                                | TokenKind::PipePipe
                                | TokenKind::LBrace
                                | TokenKind::Bang
                                | TokenKind::BangBang
                                | TokenKind::Tilde
                        );
                    }
                }
                _ => {}
            }
            i += 1;
            if i > 64 {
                return false;
            }
        }
    }

    pub(crate) fn parse_generic_args(&mut self) -> (Vec<GenericArg>, crate::c3::span::Span) {
        self.expect(&TokenKind::LBrace, "`{`");
        let mut args = Vec::new();
        while !self.at_eof() && *self.peek_kind() != TokenKind::RBrace {
            if self.starts_type() && !self.is_const_expr_after_type() {
                args.push(GenericArg::Type(self.parse_type()));
            } else {
                args.push(GenericArg::Expr(self.parse_expr()));
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self.expect(&TokenKind::RBrace, "`}`");
        (args, end)
    }

    /// A constant, or a type path followed by `.` or `::`: `MAX + 1`,
    /// `Type::alignment`, `m::Enum.VAL`, `m::List{int}::cname`.
    fn is_const_expr_after_type(&self) -> bool {
        if matches!(self.peek_kind(), TokenKind::ConstIdent(_)) {
            return true;
        }
        self.type_path_len()
            .is_some_and(|n| matches!(self.peek_at(n), TokenKind::Scope | TokenKind::Dot))
    }

    /// The tokens of the type path at the cursor, `a::b::Type` and its
    /// generic arguments, or None when the cursor is not at one.
    pub(crate) fn type_path_len(&self) -> Option<usize> {
        let mut n = 0usize;
        while matches!(self.peek_at(n), TokenKind::Ident(_))
            && *self.peek_at(n + 1) == TokenKind::Scope
        {
            n += 2;
        }
        if !matches!(
            self.peek_at(n),
            TokenKind::TypeIdent(_) | TokenKind::CtTypeIdent(_)
        ) {
            return None;
        }
        n += 1;
        if *self.peek_at(n) != TokenKind::LBrace {
            return Some(n);
        }
        let mut depth = 0usize;
        loop {
            match self.peek_at(n) {
                TokenKind::LBrace => depth += 1,
                TokenKind::RBrace => depth -= 1,
                TokenKind::Semi | TokenKind::Eof => return None,
                _ => {}
            }
            n += 1;
            if depth == 0 {
                return Some(n);
            }
        }
    }

    /// True if the upcoming tokens form a local/global declaration `Type name ...`
    /// rather than an expression statement.
    pub(crate) fn looks_like_var_decl(&self) -> bool {
        if matches!(
            self.peek_kind(),
            TokenKind::Var | TokenKind::Static | TokenKind::Tlocal | TokenKind::Const
        ) {
            return true;
        }
        // Offer the renamed type when two identifiers start a declaration.
        // An ordinary variable, function, or module named `isz` stays legal.
        if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "isz")
            && matches!(self.peek_at(1), TokenKind::Ident(_))
        {
            return true;
        }
        if !self.starts_type() {
            return false;
        }
        // Speculatively walk past a type expression and see if an identifier follows.
        let save = self.pos;
        let mut idx = save;
        // Base type
        match self.tokens.get(idx).map(|t| &t.kind) {
            Some(k) if k.is_primitive_type() => idx += 1,
            Some(TokenKind::TypeIdent(_)) | Some(TokenKind::CtTypeIdent(_)) => {
                idx += 1;
                while matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::Scope)
                ) {
                    idx += 2;
                }
                if matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::LBrace)
                ) {
                    let mut depth = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && depth > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LBrace => depth += 1,
                            TokenKind::RBrace => depth -= 1,
                            TokenKind::Semi | TokenKind::Eof => return false,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
            }
            Some(TokenKind::Ident(_)) => {
                while matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::Ident(_))
                ) && matches!(
                    self.tokens.get(idx + 1).map(|t| &t.kind),
                    Some(TokenKind::Scope)
                ) {
                    idx += 2;
                }
                if !matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::TypeIdent(_))
                ) {
                    return false;
                }
                idx += 1;
                if matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::LBrace)
                ) {
                    let mut depth = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && depth > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LBrace => depth += 1,
                            TokenKind::RBrace => depth -= 1,
                            TokenKind::Semi | TokenKind::Eof => return false,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
            }
            Some(TokenKind::CtTypeof) | Some(TokenKind::CtTypefrom) => {
                idx += 1;
                if matches!(
                    self.tokens.get(idx).map(|t| &t.kind),
                    Some(TokenKind::LParen)
                ) {
                    let mut depth = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && depth > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LParen => depth += 1,
                            TokenKind::RParen => depth -= 1,
                            TokenKind::Eof => return false,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
            }
            _ => return false,
        }
        // Type suffixes (`*`, `[...]`, `[<...>]`, `?`)
        loop {
            match self.tokens.get(idx).map(|t| &t.kind) {
                Some(TokenKind::Star | TokenKind::Question) => idx += 1,
                Some(TokenKind::LBracket) => {
                    let mut depth = 1usize;
                    idx += 1;
                    while idx < self.tokens.len() && depth > 0 {
                        match self.tokens[idx].kind {
                            TokenKind::LBracket => depth += 1,
                            TokenKind::RBracket => depth -= 1,
                            TokenKind::Eof => return false,
                            _ => {}
                        }
                        idx += 1;
                    }
                }
                Some(TokenKind::LVec) => {
                    idx += 1;
                    while idx < self.tokens.len() && self.tokens[idx].kind != TokenKind::RVec {
                        idx += 1;
                    }
                    if idx < self.tokens.len() {
                        idx += 1;
                    }
                }
                Some(TokenKind::AtIdent(s)) if s == "simd" => {
                    idx += 1;
                }
                _ => break,
            }
        }
        // Leave a repeated type in the name position for the declaration
        // parser, which can diagnose it and consume the rest of the statement.
        self.tokens.get(idx).is_some_and(|t| {
            matches!(t.kind, TokenKind::Ident(_) | TokenKind::CtIdent(_))
                || t.kind.is_primitive_type()
        })
    }
}
