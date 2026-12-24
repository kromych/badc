//! Rust type, generic parameter/argument, trait bound, and where-clause parsing.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{GenericArgList, Parser};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{FragGroup, Kw, Token, TokenKind};

impl<'a> Parser<'a> {
    /// Parse a Rust type expression.
    pub(crate) fn parse_type_no_bare_plus(&mut self) -> Result<TypeExpr, RustError> {
        let prev = self.no_bare_plus_type;
        self.no_bare_plus_type = true;
        let res = self.parse_type();
        self.no_bare_plus_type = prev;
        res
    }

    pub(crate) fn parse_type(&mut self) -> Result<TypeExpr, RustError> {
        let start = self.cur().span;
        self.enter_nesting(start)?;
        let res = self.parse_type_inner();
        self.leave_nesting();
        res
    }

    fn parse_type_inner(&mut self) -> Result<TypeExpr, RustError> {
        let start = self.cur().span;
        // Handle synthetic invisible fragment wrapper from macro expansion.
        if self.eat(&TokenKind::FragOpen(FragGroup::Ty)) {
            let mut ty = self.parse_type()?;
            self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
            while self.at(&TokenKind::ColonColon)
                && matches!(self.peek(1).kind, TokenKind::Ident(_))
            {
                self.bump();
                let (assoc, mut end) = self.expect_ident()?;
                let mut args = Vec::new();
                if self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    self.bump();
                }
                if self.at_opening_angle() {
                    args = self.parse_type_generic_args()?;
                    end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                ty = TypeExpr {
                    kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                        is_implied: false,
                        self_ty: Box::new(ty),
                        trait_path: None,
                        trait_args: Vec::new(),
                        assoc,
                        args,
                    })),
                    span: start.merge(end),
                };
            }
            return Ok(ty);
        }

        // Skip higher-ranked lifetime binders `for<'a, ...>` before `fn(...)`, `dyn ...`, or trait paths.
        if self.at_kw(Kw::For) && self.peek(1).kind == TokenKind::Lt {
            self.bump();
            let _ = self.parse_generic_params()?;
        }

        // Qualified associated type: `<Self as Trait>::Assoc` or `<<A as B>::C as D>::E`.
        if self.eat_opening_angle() {
            let self_ty = self.parse_type()?;
            let (trait_path, trait_args) = if self.eat_kw(Kw::As) {
                let wrapped_ty = self.eat(&TokenKind::FragOpen(FragGroup::Ty));
                let (segs, _) = self.parse_simple_path()?;
                if self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    self.bump();
                }
                let targs = if self.at_opening_angle() {
                    self.parse_type_generic_args()?
                } else {
                    Vec::new()
                };
                if wrapped_ty {
                    self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
                }
                (Some(segs), targs)
            } else {
                (None, Vec::new())
            };
            self.expect_closing_angle()?;
            self.expect(&TokenKind::ColonColon)?;
            let (assoc, mut end) = self.expect_ident()?;
            let mut args = Vec::new();
            if self.at_opening_angle() {
                args = self.parse_type_generic_args()?;
                end = self.tokens[self.pos.saturating_sub(1)].span;
            }
            let mut ty = TypeExpr {
                kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                    is_implied: false,
                    self_ty: Box::new(self_ty),
                    trait_path,
                    trait_args,
                    assoc,
                    args,
                })),
                span: start.merge(end),
            };
            while self.at(&TokenKind::ColonColon)
                && matches!(self.peek(1).kind, TokenKind::Ident(_))
            {
                self.bump();
                let (next_assoc, nend) = self.expect_ident()?;
                end = nend;
                let mut next_args = Vec::new();
                if self.at_opening_angle() {
                    next_args = self.parse_type_generic_args()?;
                    end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                ty = TypeExpr {
                    kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                        is_implied: false,
                        self_ty: Box::new(ty),
                        trait_path: None,
                        trait_args: Vec::new(),
                        assoc: next_assoc,
                        args: next_args,
                    })),
                    span: start.merge(end),
                };
            }
            return Ok(ty);
        }

        // `!` never type.
        if self.eat(&TokenKind::Bang) {
            return Ok(TypeExpr {
                kind: TypeExprKind::Never,
                span: start,
            });
        }

        // `_` inferred type.
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "_") {
            self.bump();
            return Ok(TypeExpr {
                kind: TypeExprKind::Infer,
                span: start,
            });
        }

        // `()` or `(T)` or `(T1, T2, ...)`.
        if self.eat(&TokenKind::LParen) {
            if self.at(&TokenKind::RParen) {
                let end = self.bump().span;
                return Ok(TypeExpr {
                    kind: TypeExprKind::Tuple(Vec::new()),
                    span: start.merge(end),
                });
            }
            let prev_no_plus = self.no_bare_plus_type;
            self.no_bare_plus_type = false;
            let first = self.parse_type();
            let first = match first {
                Ok(t) => t,
                Err(e) => {
                    self.no_bare_plus_type = prev_no_plus;
                    return Err(e);
                }
            };
            if self.eat(&TokenKind::Comma) {
                let mut elems = vec![first];
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    match self.parse_type() {
                        Ok(t) => elems.push(t),
                        Err(e) => {
                            self.no_bare_plus_type = prev_no_plus;
                            return Err(e);
                        }
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.no_bare_plus_type = prev_no_plus;
                let end = self.expect(&TokenKind::RParen)?;
                return Ok(TypeExpr {
                    kind: TypeExprKind::Tuple(elems),
                    span: start.merge(end),
                });
            }
            self.no_bare_plus_type = prev_no_plus;
            if self.eat(&TokenKind::Plus) {
                let _ = self.parse_bounds(&first)?;
            }
            let end = self.expect(&TokenKind::RParen)?;
            return Ok(TypeExpr {
                kind: first.kind,
                span: start.merge(end),
            });
        }

        // `[T]` slice or `[T; N]` array.
        if self.eat(&TokenKind::LBracket) {
            let elem = self.parse_type()?;
            if self.eat(&TokenKind::Semi) {
                let len = self.parse_expr()?;
                let end = self.expect(&TokenKind::RBracket)?;
                return Ok(TypeExpr {
                    kind: TypeExprKind::Array(Box::new(elem), Box::new(len)),
                    span: start.merge(end),
                });
            }
            let end = self.expect(&TokenKind::RBracket)?;
            return Ok(TypeExpr {
                kind: TypeExprKind::Slice(Box::new(elem)),
                span: start.merge(end),
            });
        }

        // `*const T` or `*mut T`.
        if self.eat(&TokenKind::Star) {
            let mutable = if self.eat_kw(Kw::Mut) {
                true
            } else if self.eat_kw(Kw::Const) {
                false
            } else {
                return Err(RustError::new(
                    Phase::Parse,
                    self.cur().span,
                    "expected `const` or `mut` after `*` in pointer type",
                ));
            };
            let inner = self.parse_type()?;
            let span = start.merge(inner.span);
            return Ok(TypeExpr {
                kind: TypeExprKind::Ptr {
                    mutable,
                    inner: Box::new(inner),
                },
                span,
            });
        }

        // `&['a] [mut] T` or `&&[mut] T`.
        if self.eat(&TokenKind::And) {
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
            }
            let mutable = self.eat_kw(Kw::Mut);
            let inner = self.parse_type()?;
            let span = start.merge(inner.span);
            return Ok(TypeExpr {
                kind: TypeExprKind::Ref {
                    mutable,
                    inner: Box::new(inner),
                },
                span,
            });
        }
        if self.eat(&TokenKind::AndAnd) {
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
            }
            let mutable = self.eat_kw(Kw::Mut);
            let inner = self.parse_type()?;
            let span = start.merge(inner.span);
            let inner_ref = TypeExpr {
                kind: TypeExprKind::Ref {
                    mutable,
                    inner: Box::new(inner),
                },
                span,
            };
            return Ok(TypeExpr {
                kind: TypeExprKind::Ref {
                    mutable: false,
                    inner: Box::new(inner_ref),
                },
                span,
            });
        }

        // `[unsafe] [extern ["C"]] fn(...) [-> Ret]`.
        if self.at_kw(Kw::Fn)
            || (self.at_kw(Kw::Extern)
                && (self.peek(1).kind == TokenKind::Kw(Kw::Fn)
                    || matches!(
                        self.peek(1).kind,
                        TokenKind::StrLit(_) | TokenKind::RawStrLit(_, _)
                    )))
            || (self.at_kw(Kw::Unsafe)
                && matches!(self.peek(1).kind, TokenKind::Kw(Kw::Fn | Kw::Extern)))
        {
            let _is_unsafe = self.eat_kw(Kw::Unsafe);
            let abi = if self.eat_kw(Kw::Extern) {
                if let TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) = &self.cur().kind {
                    let a = s.clone();
                    self.bump();
                    Some(a)
                } else {
                    Some(String::from("C"))
                }
            } else {
                None
            };
            self.expect_kw(Kw::Fn)?;
            self.expect(&TokenKind::LParen)?;
            let mut params = Vec::new();
            let mut is_variadic = false;
            while !self.at(&TokenKind::RParen) && !self.at_eof() {
                let pattrs = self.parse_outer_attrs()?;
                let param_enabled = self.cfg.attrs_enabled(&pattrs);
                let prev_skip = self.skip_macros;
                if !param_enabled {
                    self.skip_macros = true;
                }
                if self.eat(&TokenKind::DotDotDot) {
                    self.skip_macros = prev_skip;
                    if param_enabled {
                        is_variadic = true;
                    }
                    break;
                }
                // Optional parameter name `x: T` or `_: T` in fn pointer types.
                if matches!(self.cur().kind, TokenKind::Ident(_))
                    && self.peek(1).kind == TokenKind::Colon
                {
                    self.bump();
                    self.bump();
                }
                let pty = self.parse_type();
                self.skip_macros = prev_skip;
                let pty = pty?;
                if param_enabled {
                    params.push(pty);
                }
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let mut end = self.expect(&TokenKind::RParen)?;
            let ret = if self.eat(&TokenKind::Arrow) {
                let r = self.parse_type()?;
                end = r.span;
                Some(Box::new(r))
            } else {
                None
            };
            return Ok(TypeExpr {
                kind: TypeExprKind::FnPtr(Box::new(FnPtrTypeExpr {
                    params,
                    ret,
                    abi,
                    is_variadic,
                })),
                span: start.merge(end),
            });
        }

        // `impl Fn(...) [-> Ret]` or general `impl Trait + ...`.
        if self.eat_kw(Kw::Impl) {
            let outer = core::mem::take(&mut self.implied_bounds);
            let bounds = self.parse_bounds(&TypeExpr::ident(OPAQUE_SELF, start));
            let where_bounds = core::mem::replace(&mut self.implied_bounds, outer);
            let bounds = bounds?;
            let end = self.tokens[self.pos.saturating_sub(1)].span;
            if let Some(bound) = bounds.fn_bound {
                return Ok(TypeExpr {
                    kind: TypeExprKind::ImplFn(Box::new(bound)),
                    span: start.merge(end),
                });
            }
            if !bounds.traits.is_empty() {
                return Ok(TypeExpr {
                    kind: TypeExprKind::ImplTrait(Box::new(ImplTraitTypeExpr {
                        bounds: bounds.traits,
                        bound_args: bounds.trait_args,
                        assoc_bounds: bounds.assocs,
                        where_bounds,
                    })),
                    span: start.merge(end),
                });
            }
            return Err(RustError::new(
                Phase::Parse,
                start.merge(end),
                "expected trait bound after `impl`",
            ));
        }

        // `dyn Trait + ...` trait object type (including `dyn ::crate::Trait`).
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "dyn")
            && !matches!(
                self.peek(1).kind,
                TokenKind::Comma
                    | TokenKind::Gt
                    | TokenKind::Shr
                    | TokenKind::RParen
                    | TokenKind::Semi
                    | TokenKind::LBrace
                    | TokenKind::Eq
            )
        {
            self.bump();
            return self.parse_dyn_bounds(start);
        }

        // Named path or macro invocation in type position.
        if self.is_path_start() {
            let save_start = self.pos;
            let (segs, mut span) = self.parse_simple_path()?;
            if self.at(&TokenKind::LParen)
                && segs.last().is_some_and(|s| {
                    matches!(
                        s.as_str(),
                        "Fn" | "FnMut" | "FnOnce" | "AsyncFn" | "AsyncFnMut" | "AsyncFnOnce"
                    )
                })
            {
                // Bare Edition 2015/2018 trait object without `dyn`: e.g. `Fn() + Send + Sync`.
                self.pos = save_start;
                return self.parse_dyn_bounds(start);
            }
            if self.at(&TokenKind::Bang) {
                self.bump();
                let (_delim, arg_toks, grp_span) = self.parse_delim_group()?;
                let full_span = span.merge(grp_span);
                if self.skip_macros {
                    return Ok(TypeExpr {
                        kind: TypeExprKind::Infer,
                        span: full_span,
                    });
                }
                if Self::is_builtin_macro_path(&segs)
                    && segs.last().map(String::as_str) == Some("compile_error")
                {
                    let _ = self.eval_builtin_macro_expr("compile_error", arg_toks, full_span)?;
                    return Ok(TypeExpr {
                        kind: TypeExprKind::Never,
                        span: full_span,
                    });
                }
                if Self::is_builtin_macro_path(&segs)
                    && segs.last().map(String::as_str) == Some("cfg_select")
                {
                    let selected = self.eval_cfg_select_tokens(arg_toks, full_span)?;
                    let mut sub = self.sub_parser(selected, self.macro_depth + 1);
                    return sub.parse_type();
                }
                if segs.last().map(String::as_str) == Some("pattern_type") {
                    // `#![feature(pattern_types)]`: `pattern_type!(BaseTy is pat)` -> `BaseTy`.
                    let mut sub = self.sub_parser(arg_toks, self.macro_depth + 1);
                    return sub.parse_type();
                }
                if let Some(def) = self.lookup_macro_path_ex(&segs, false) {
                    let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                    let mut sub = self.sub_parser_for_macro(expanded, &def);
                    return sub.parse_type();
                }
                if let Some(expanded) =
                    self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                {
                    let mut sub = self.sub_parser_for_proc_macro(expanded);
                    return sub.parse_type();
                }
                if let Some(def) = self.lookup_macro_path_ex(&segs, true) {
                    let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                    let mut sub = self.sub_parser_for_macro(expanded, &def);
                    return sub.parse_type();
                }
                return Err(RustError::new(
                    Phase::Macro,
                    full_span,
                    format!("unknown macro `{}!` in type position", segs.join("::")),
                ));
            }
            if self.at(&TokenKind::ColonColon)
                && (self.peek(1).kind == TokenKind::Lt
                    || (!self.in_cast_type && self.peek(1).kind == TokenKind::Shl))
            {
                self.bump();
            }
            let (args, assoc_bindings) =
                if self.at(&TokenKind::Lt) || (!self.in_cast_type && self.at(&TokenKind::Shl)) {
                    let prev_cast = self.in_cast_type;
                    self.in_cast_type = false;
                    let a = self.parse_path_args_with_assoc();
                    self.in_cast_type = prev_cast;
                    let a = a?;
                    let end = self.tokens[self.pos.saturating_sub(1)].span;
                    span = span.merge(end);
                    a
                } else {
                    (Vec::new(), Vec::new())
                };
            if !self.in_cast_type
                && !self.no_bare_plus_type
                && self.at(&TokenKind::Plus)
                && matches!(
                    self.peek(1).kind,
                    TokenKind::Lifetime(_)
                        | TokenKind::Ident(_)
                        | TokenKind::ColonColon
                        | TokenKind::Kw(Kw::For | Kw::Crate | Kw::Super | Kw::SelfLower)
                        | TokenKind::Question
                        | TokenKind::LParen
                )
            {
                // Bare Edition 2015/2018 trait object without `dyn`: e.g. `Box<Any + 'static>`.
                self.pos = save_start;
                return self.parse_dyn_bounds(start);
            }
            if !assoc_bindings.is_empty() && !self.at(&TokenKind::ColonColon) {
                // Bare Edition 2015/2018 trait object with associated type bindings
                // (e.g. `Box<Iterator<Item = PathBuf>>`).
                return Ok(TypeExpr {
                    kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                        path: segs,
                        args,
                        assoc_bindings,
                        fn_bound: None,
                    })),
                    span,
                });
            }
            let mut ty = TypeExpr {
                kind: TypeExprKind::Path {
                    segs,
                    args: args.into(),
                },
                span,
            };
            while self.at(&TokenKind::ColonColon)
                && matches!(self.peek(1).kind, TokenKind::Ident(_))
            {
                self.bump();
                let (assoc, aend) = self.expect_ident()?;
                let mut end = aend;
                let mut qargs = Vec::new();
                if self.at(&TokenKind::ColonColon)
                    && (self.peek(1).kind == TokenKind::Lt
                        || (!self.in_cast_type && self.peek(1).kind == TokenKind::Shl))
                {
                    self.bump();
                }
                if self.at(&TokenKind::Lt) || (!self.in_cast_type && self.at(&TokenKind::Shl)) {
                    let prev_cast = self.in_cast_type;
                    self.in_cast_type = false;
                    let res = self.parse_type_generic_args();
                    self.in_cast_type = prev_cast;
                    qargs = res?;
                    end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                ty = TypeExpr {
                    kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                        is_implied: false,
                        self_ty: Box::new(ty),
                        trait_path: None,
                        trait_args: Vec::new(),
                        assoc,
                        args: qargs,
                    })),
                    span: start.merge(end),
                };
            }
            return Ok(ty);
        }

        Err(RustError::new(
            Phase::Parse,
            self.cur().span,
            format!(
                "expected type, found `{}`",
                self.cur().kind.to_source_string()
            ),
        ))
    }

    pub(crate) fn at_opening_angle(&self) -> bool {
        matches!(self.cur().kind, TokenKind::Lt | TokenKind::Shl)
    }

    pub(crate) fn eat_opening_angle(&mut self) -> bool {
        if self.at(&TokenKind::Lt) {
            self.bump();
            true
        } else if self.at(&TokenKind::Shl) {
            let sp = self.cur().span;
            self.tokens.to_mut()[self.pos] = Token::new(TokenKind::Lt, sp);
            true
        } else {
            false
        }
    }

    pub(crate) fn expect_closing_angle(&mut self) -> Result<Span, RustError> {
        if self.at(&TokenKind::Shr) {
            let sp = self.cur().span;
            self.tokens.to_mut()[self.pos] = Token::new(TokenKind::Gt, sp);
            Ok(sp)
        } else {
            self.expect(&TokenKind::Gt)
        }
    }

    pub(crate) fn parse_generic_params(&mut self) -> Result<Vec<GenericParam>, RustError> {
        if !self.eat(&TokenKind::Lt) {
            return Ok(Vec::new());
        }
        let mut params = Vec::new();
        while !self.at(&TokenKind::Gt) && !self.at(&TokenKind::Shr) && !self.at_eof() {
            let _ = self.parse_outer_attrs()?;
            let pstart = self.cur().span;
            // Skip lifetime parameters `'a` (and optional `: 'b + 'c` bounds).
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
                if self.eat(&TokenKind::Colon) {
                    while matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                        self.bump();
                        if !self.eat(&TokenKind::Plus) {
                            break;
                        }
                    }
                }
            } else if self.eat_kw(Kw::Const) {
                let (name, _) = self.expect_ident()?;
                self.expect(&TokenKind::Colon)?;
                let ty = self.parse_type()?;
                let mut end = ty.span;
                let default = if self.eat(&TokenKind::Eq) {
                    let e = self.parse_const_generic_arg()?;
                    end = e.span;
                    Some(e)
                } else {
                    None
                };
                params.push(GenericParam::Const(Box::new(ConstGenericParam {
                    name,
                    ty,
                    default,
                    span: pstart.merge(end),
                })));
            } else {
                let (name, mut end) = self.expect_ident()?;
                let mut bounds = Bounds::default();
                if self.eat(&TokenKind::Colon) {
                    bounds = self.parse_bounds(&TypeExpr::ident(&name, end))?;
                    end = self.tokens[self.pos.saturating_sub(1)].span;
                }
                let default = if self.eat(&TokenKind::Eq) {
                    let t = self.parse_type()?;
                    end = t.span;
                    Some(t)
                } else {
                    None
                };
                params.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name,
                    fn_bound: bounds.fn_bound,
                    trait_bounds: bounds.traits,
                    trait_bound_args: bounds.trait_args,
                    assoc_bounds: bounds.assocs,
                    default,
                    span: pstart.merge(end),
                })));
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_closing_angle()?;
        Ok(params)
    }

    /// Parses an optional where clause. The bounds of a parameter in `generics` join it. The
    /// others are returned, with those that the bounds of associated types written before imply.
    pub(crate) fn parse_where_clause(
        &mut self,
        generics: &mut [GenericParam],
    ) -> Result<WhereBounds, RustError> {
        if self.eat_kw(Kw::Where) {
            while !self.at(&TokenKind::LBrace)
                && !self.at(&TokenKind::Semi)
                && !self.at(&TokenKind::Eq)
                && !self.at_eof()
            {
                if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                    self.bump();
                    self.expect(&TokenKind::Colon)?;
                    while matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                        self.bump();
                        if !self.eat(&TokenKind::Plus) {
                            break;
                        }
                    }
                } else {
                    if self.at_kw(Kw::For) && self.peek(1).kind == TokenKind::Lt {
                        self.bump();
                        let _ = self.parse_generic_params()?;
                    }
                    let ty = self.parse_type()?;
                    self.expect(&TokenKind::Colon)?;
                    let bounds = self.parse_bounds(&ty)?;
                    let param = generics.iter_mut().find_map(|gp| match gp {
                        GenericParam::Type(tp) if ty.as_ident() == Some(&tp.name) => Some(tp),
                        _ => None,
                    });
                    match param {
                        Some(tp) => {
                            if tp.fn_bound.is_none() {
                                tp.fn_bound = bounds.fn_bound;
                            }
                            tp.trait_bounds.extend(bounds.traits);
                            tp.trait_bound_args.extend(bounds.trait_args);
                            tp.assoc_bounds.extend(bounds.assocs);
                        }
                        None => self.implied_bounds.add(&ty, bounds),
                    }
                }
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        Ok(core::mem::take(&mut self.implied_bounds))
    }

    /// Parses the bounds of a trait object. Its principal trait is the one that is not an auto
    /// trait.
    fn parse_dyn_bounds(&mut self, start: Span) -> Result<TypeExpr, RustError> {
        let outer = core::mem::take(&mut self.implied_bounds);
        let bounds = self.parse_bounds(&TypeExpr::ident(OPAQUE_SELF, start));
        self.implied_bounds = outer;
        let Bounds {
            fn_bound,
            traits,
            trait_args,
            assocs,
        } = bounds?;
        let end = self.tokens[self.pos.saturating_sub(1)].span;
        let is_auto = |p: &[String]| {
            let name = p.last().map(String::as_str);
            matches!(name, Some("Send" | "Sync" | "Unpin" | "Sized" | "?Sized"))
        };
        let dyn_ty = match fn_bound {
            Some(fb) => DynTraitTypeExpr {
                path: vec![String::from(fb.kind.trait_name())],
                args: Vec::new(),
                assoc_bindings: Vec::new(),
                fn_bound: Some(fb),
            },
            None => {
                let principal = traits.iter().find(|p| !is_auto(p)).or(traits.first());
                let Some(path) = principal.cloned() else {
                    return Err(RustError::new(
                        Phase::Parse,
                        start.merge(end),
                        "at least one trait is required for an object type",
                    ));
                };
                let of_path = |p: &Vec<String>| *p == path;
                let args = trait_args.into_iter().find(|(p, _)| of_path(p));
                let assocs = assocs.into_iter().filter(|(p, ..)| of_path(p));
                DynTraitTypeExpr {
                    args: args.map(|(_, a)| a).unwrap_or_default(),
                    assoc_bindings: assocs.map(|(_, name, ty)| (name, ty)).collect(),
                    path,
                    fn_bound: None,
                }
            }
        };
        Ok(TypeExpr {
            kind: TypeExprKind::DynTrait(Box::new(dyn_ty)),
            span: start.merge(end),
        })
    }

    /// Parses `<Args, Name = Type, Name: Bounds>` of the trait `path` in a bound of `subject`.
    /// The bounds of an associated type are those of `<subject as path<Args>>::Name`.
    fn parse_trait_args(
        &mut self,
        subject: &TypeExpr,
        path: &[String],
    ) -> Result<GenericArgList, RustError> {
        let prev_no_plus = core::mem::replace(&mut self.no_bare_plus_type, false);
        let res = self.parse_trait_args_inner(subject, path);
        self.no_bare_plus_type = prev_no_plus;
        res
    }

    fn parse_trait_args_inner(
        &mut self,
        subject: &TypeExpr,
        path: &[String],
    ) -> Result<GenericArgList, RustError> {
        if !self.eat_opening_angle() {
            self.expect(&TokenKind::Lt)?;
        }
        let mut args = Vec::new();
        let mut assocs = Vec::new();
        while !self.at(&TokenKind::Gt) && !self.at(&TokenKind::Shr) && !self.at_eof() {
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
            } else if matches!(
                self.cur().kind,
                TokenKind::LBrace
                    | TokenKind::FragOpen(FragGroup::Expr)
                    | TokenKind::IntLit { .. }
                    | TokenKind::Minus
                    | TokenKind::CharLit(_)
                    | TokenKind::ByteLit(_)
                    | TokenKind::Kw(Kw::True | Kw::False)
            ) {
                args.push(GenericArg::Const(self.parse_const_generic_arg()?));
            } else {
                let ty = self.parse_type()?;
                let assoc = match &ty.kind {
                    TypeExprKind::Path { segs, .. } if segs.len() == 1 => Some(segs[0].clone()),
                    _ => None,
                };
                match assoc {
                    Some(name) if self.eat(&TokenKind::Eq) => {
                        assocs.push((name, self.parse_type()?));
                    }
                    Some(assoc) if self.eat(&TokenKind::Colon) => {
                        let projection = TypeExpr {
                            kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                                is_implied: true,
                                self_ty: Box::new(subject.clone()),
                                trait_path: Some(path.to_vec()),
                                trait_args: args.clone(),
                                assoc,
                                args: Vec::new(),
                            })),
                            span: ty.span,
                        };
                        let bounds = self.parse_bounds(&projection)?;
                        self.implied_bounds.add(&projection, bounds);
                    }
                    _ => args.push(GenericArg::Type(ty)),
                }
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_closing_angle()?;
        Ok((args, assocs))
    }

    /// Parses the bounds after `subject:`. Those of associated types join the implied ones.
    pub(crate) fn parse_bounds(&mut self, subject: &TypeExpr) -> Result<Bounds, RustError> {
        let mut out = Bounds::default();
        loop {
            if self.at_kw(Kw::For) && self.peek(1).kind == TokenKind::Lt {
                self.bump();
                let _ = self.parse_generic_params()?;
            }
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
            } else if self.eat_kw(Kw::Use) {
                if self.at_opening_angle() {
                    let _ = self.parse_type_generic_args()?;
                }
            } else if self.eat(&TokenKind::LParen) {
                let sub = self.parse_bounds(subject)?;
                self.expect(&TokenKind::RParen)?;
                out.fn_bound = out.fn_bound.or(sub.fn_bound);
                out.traits.extend(sub.traits);
                out.trait_args.extend(sub.trait_args);
                out.assocs.extend(sub.assocs);
            } else {
                let is_maybe = self.eat(&TokenKind::Question);
                if self.eat(&TokenKind::FragOpen(FragGroup::Ty)) {
                    let bty = self.parse_type()?;
                    self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
                    if !is_maybe && let TypeExprKind::Path { segs, args } = bty.kind {
                        if !args.is_empty() {
                            out.trait_args.push((segs.clone(), args.into_vec()));
                        }
                        out.traits.push(segs);
                    }
                } else if !self.is_path_start() {
                    break;
                } else {
                    let (segs, _) = self.parse_simple_path()?;
                    if let Some(bound) = self.parse_fn_bound(&segs)? {
                        out.fn_bound.get_or_insert(bound);
                    } else {
                        let (args, assocs) = if self.at_opening_angle() {
                            self.parse_trait_args(subject, &segs)?
                        } else {
                            (Vec::new(), Vec::new())
                        };
                        if !is_maybe {
                            if !args.is_empty() {
                                out.trait_args.push((segs.clone(), args));
                            }
                            for (name, ty) in assocs {
                                out.assocs.push((segs.clone(), name, ty));
                            }
                            out.traits.push(segs);
                        } else if segs.last().is_some_and(|s| s == "Sized") {
                            out.traits.push(vec![String::from("?Sized")]);
                        }
                    }
                }
            }
            if !self.eat(&TokenKind::Plus) {
                break;
            }
        }
        Ok(out)
    }

    /// Parses `(Params) -> Ret` after the path of one of the function traits.
    fn parse_fn_bound(&mut self, path: &[String]) -> Result<Option<FnBound>, RustError> {
        let (kind, is_async) = match path.last().map_or("", String::as_str) {
            "Fn" => (FnKind::Fn, false),
            "FnMut" => (FnKind::FnMut, false),
            "FnOnce" => (FnKind::FnOnce, false),
            "AsyncFn" => (FnKind::Fn, true),
            "AsyncFnMut" => (FnKind::FnMut, true),
            "AsyncFnOnce" => (FnKind::FnOnce, true),
            _ => return Ok(None),
        };
        if self.at(&TokenKind::ColonColon) && self.peek(1).kind == TokenKind::LParen {
            self.bump();
        }
        if !self.eat(&TokenKind::LParen) {
            return Ok(None);
        }
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at_eof() {
            params.push(self.parse_type()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen)?;
        let ret = if self.eat(&TokenKind::Arrow) {
            Some(Box::new(self.parse_type_no_bare_plus()?))
        } else {
            None
        };
        Ok(Some(FnBound {
            kind,
            params,
            ret,
            is_async,
        }))
    }

    /// Parses the generic arguments of a path that names no trait bound.
    pub(crate) fn parse_type_generic_args(&mut self) -> Result<Vec<GenericArg>, RustError> {
        Ok(self.parse_path_args_with_assoc()?.0)
    }

    /// As [`Self::parse_type_generic_args`], with the associated types that it fixes.
    pub(crate) fn parse_path_args_with_assoc(&mut self) -> Result<GenericArgList, RustError> {
        let outer = core::mem::take(&mut self.implied_bounds);
        let subject = TypeExpr::ident(OPAQUE_SELF, self.cur().span);
        let res = self.parse_trait_args(&subject, &[]);
        self.implied_bounds = outer;
        res
    }

    fn parse_const_generic_arg(&mut self) -> Result<Expr, RustError> {
        let start = self.cur().span;
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            let e = self.parse_expr()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(e);
        }
        if self.at(&TokenKind::LBrace) {
            let block = self.parse_block()?;
            let sp = block.span;
            return Ok(Expr {
                kind: ExprKind::Block {
                    label: None,
                    is_unsafe: false,
                    block: Box::new(block),
                },
                span: sp,
            });
        }
        if self.eat(&TokenKind::Minus) {
            let inner = self.parse_const_generic_arg()?;
            let sp = start.merge(inner.span);
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(inner),
                },
                span: sp,
            });
        }
        match self.cur().kind.clone() {
            TokenKind::IntLit { value, suffix, .. } => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::IntLit {
                        value: IntLitVal::new(value),
                        suffix,
                    },
                    span: start,
                })
            }
            TokenKind::Kw(Kw::True) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::BoolLit(true),
                    span: start,
                })
            }
            TokenKind::Kw(Kw::False) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::BoolLit(false),
                    span: start,
                })
            }
            TokenKind::CharLit(c) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::CharLit(c),
                    span: start,
                })
            }
            TokenKind::ByteLit(b) => {
                self.bump();
                Ok(Expr {
                    kind: ExprKind::ByteLit(b),
                    span: start,
                })
            }
            TokenKind::Ident(_)
            | TokenKind::ColonColon
            | TokenKind::Kw(Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate) => {
                let (segs, end) = self.parse_simple_path()?;
                Ok(Expr {
                    kind: ExprKind::Path {
                        segs,
                        args: PathArgs::EMPTY,
                    },
                    span: start.merge(end),
                })
            }
            _ => self.parse_expr(),
        }
    }
}
