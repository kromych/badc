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
                let _ = self.parse_bounds()?;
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
            let (fb, trait_bounds, trait_bound_args, assoc_bounds) = self.parse_bounds()?;
            let end = self.tokens[self.pos.saturating_sub(1)].span;
            if let Some(bound) = fb {
                return Ok(TypeExpr {
                    kind: TypeExprKind::ImplFn(Box::new(bound)),
                    span: start.merge(end),
                });
            }
            if !trait_bounds.is_empty() {
                return Ok(TypeExpr {
                    kind: TypeExprKind::ImplTrait(Box::new(ImplTraitTypeExpr {
                        bounds: trait_bounds,
                        bound_args: trait_bound_args,
                        assoc_bounds,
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
            let (path, args, assoc_bindings, fn_bound) = self.parse_dyn_trait_bounds()?;
            let end = self.tokens[self.pos.saturating_sub(1)].span;
            return Ok(TypeExpr {
                kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                    path,
                    args,
                    assoc_bindings,
                    fn_bound,
                })),
                span: start.merge(end),
            });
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
                let (path, args, assoc_bindings, fn_bound) = self.parse_dyn_trait_bounds()?;
                let end = self.tokens[self.pos.saturating_sub(1)].span;
                return Ok(TypeExpr {
                    kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                        path,
                        args,
                        assoc_bindings,
                        fn_bound,
                    })),
                    span: start.merge(end),
                });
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
                    let a = self.parse_type_generic_args_with_assoc();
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
                let (path, args, assoc_bindings, fn_bound) = self.parse_dyn_trait_bounds()?;
                let end = self.tokens[self.pos.saturating_sub(1)].span;
                return Ok(TypeExpr {
                    kind: TypeExprKind::DynTrait(Box::new(DynTraitTypeExpr {
                        path,
                        args,
                        assoc_bindings,
                        fn_bound,
                    })),
                    span: start.merge(end),
                });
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
                let (fn_bound, trait_bounds, trait_bound_args, assoc_bounds) =
                    if self.eat(&TokenKind::Colon) {
                        let b = self.parse_bounds()?;
                        end = self.tokens[self.pos.saturating_sub(1)].span;
                        b
                    } else {
                        (None, Vec::new(), Vec::new(), Vec::new())
                    };
                let default = if self.eat(&TokenKind::Eq) {
                    let t = self.parse_type()?;
                    end = t.span;
                    Some(t)
                } else {
                    None
                };
                params.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name,
                    fn_bound,
                    trait_bounds,
                    trait_bound_args,
                    assoc_bounds,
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

    #[allow(clippy::type_complexity)]
    pub(crate) fn parse_where_clause(
        &mut self,
        generics: &mut [GenericParam],
    ) -> Result<
        (
            Vec<(TypeExpr, Vec<String>, String, TypeExpr)>,
            Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)>,
        ),
        RustError,
    > {
        let mut extra_assoc_bounds = Vec::new();
        let mut extra_trait_bounds = Vec::new();
        if !self.eat_kw(Kw::Where) {
            return Ok((extra_assoc_bounds, extra_trait_bounds));
        }
        while !self.at(&TokenKind::LBrace)
            && !self.at(&TokenKind::Semi)
            && !self.at(&TokenKind::Eq)
            && !self.at_eof()
        {
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
                self.expect(&TokenKind::Colon)?;
                let _ = self.parse_bounds()?;
            } else {
                if self.at_kw(Kw::For) && self.peek(1).kind == TokenKind::Lt {
                    self.bump();
                    let _ = self.parse_generic_params()?;
                }
                let ty = self.parse_type()?;
                self.expect(&TokenKind::Colon)?;
                let (fb, tbounds, tbargs, abounds) = self.parse_bounds()?;
                let mut matched_param = false;
                if let TypeExprKind::Path { segs, args } = &ty.kind
                    && segs.len() == 1
                    && args.is_empty()
                {
                    for gp in generics.iter_mut() {
                        if let GenericParam::Type(__tp) = gp
                            && let TypeGenericParam {
                                name,
                                fn_bound,
                                trait_bounds,
                                trait_bound_args,
                                assoc_bounds,
                                ..
                            } = __tp.as_mut()
                            && *name == segs[0]
                        {
                            matched_param = true;
                            if let Some(bound) = &fb
                                && fn_bound.is_none()
                            {
                                *fn_bound = Some(bound.clone());
                            }
                            trait_bounds.extend(tbounds.iter().cloned());
                            trait_bound_args.extend(tbargs.iter().cloned());
                            assoc_bounds.extend(abounds.iter().cloned());
                        }
                    }
                }
                if !matched_param {
                    if let Some(bound) = fb {
                        extra_trait_bounds.push((
                            ty.clone(),
                            vec![String::from("__fn_bound")],
                            vec![GenericArg::Type(TypeExpr {
                                kind: TypeExprKind::ImplFn(Box::new(bound)),
                                span: ty.span,
                            })],
                        ));
                    }
                    for (tpath, aname, ate) in abounds {
                        extra_assoc_bounds.push((ty.clone(), tpath, aname, ate));
                    }
                    for (tpath, targs) in tbargs {
                        extra_trait_bounds.push((ty.clone(), tpath, targs));
                    }
                    for tpath in tbounds {
                        if !extra_trait_bounds
                            .iter()
                            .any(|(lhs, tp, _)| *tp == tpath && lhs.span == ty.span)
                        {
                            extra_trait_bounds.push((ty.clone(), tpath, Vec::new()));
                        }
                    }
                }
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok((extra_assoc_bounds, extra_trait_bounds))
    }

    #[allow(clippy::type_complexity)]
    fn parse_dyn_trait_bounds(
        &mut self,
    ) -> Result<
        (
            Vec<String>,
            Vec<GenericArg>,
            Vec<(String, TypeExpr)>,
            Option<FnBound>,
        ),
        RustError,
    > {
        let mut principal: Option<(Vec<String>, Vec<GenericArg>, Vec<(String, TypeExpr)>)> = None;
        let mut fallback: Option<(Vec<String>, Vec<GenericArg>, Vec<(String, TypeExpr)>)> = None;
        let mut found_fn: Option<(Vec<String>, FnBound)> = None;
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
            } else {
                let in_parens = self.eat(&TokenKind::LParen);
                let is_maybe = self.eat(&TokenKind::Question);
                if self.eat(&TokenKind::FragOpen(FragGroup::Ty)) {
                    let bty = self.parse_type()?;
                    self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
                    if in_parens {
                        self.expect(&TokenKind::RParen)?;
                    }
                    if !is_maybe
                        && let TypeExprKind::Path { segs, args } = bty.kind
                        && principal.is_none()
                    {
                        principal = Some((segs, args.into_vec(), Vec::new()));
                    }
                    if !self.eat(&TokenKind::Plus) {
                        break;
                    }
                    continue;
                }
                if !self.is_path_start() {
                    if in_parens {
                        self.expect(&TokenKind::RParen)?;
                    }
                    break;
                }
                let (segs, _) = self.parse_simple_path()?;
                if let Some(last) = segs.last()
                    && matches!(
                        last.as_str(),
                        "Fn" | "FnMut" | "FnOnce" | "AsyncFn" | "AsyncFnMut" | "AsyncFnOnce"
                    )
                    && (self.eat(&TokenKind::LParen)
                        || (self.at(&TokenKind::ColonColon)
                            && matches!(self.peek(1).kind, TokenKind::LParen)
                            && {
                                self.bump();
                                self.bump();
                                true
                            }))
                {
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
                    if found_fn.is_none() {
                        let is_async = last.starts_with("Async");
                        found_fn = Some((
                            segs,
                            FnBound {
                                params,
                                ret,
                                is_async,
                            },
                        ));
                    }
                } else {
                    let (args, assocs) = if self.at_opening_angle() {
                        self.parse_type_generic_args_with_assoc()?
                    } else {
                        (Vec::new(), Vec::new())
                    };
                    if !is_maybe {
                        let is_auto = segs.last().is_some_and(|s| {
                            matches!(s.as_str(), "Send" | "Sync" | "Unpin" | "Sized")
                        });
                        if !is_auto && principal.is_none() {
                            principal = Some((segs, args, assocs));
                        } else if fallback.is_none() {
                            fallback = Some((segs, args, assocs));
                        }
                    }
                }
                if in_parens {
                    self.expect(&TokenKind::RParen)?;
                }
            }
            if !self.eat(&TokenKind::Plus) {
                break;
            }
        }
        if let Some((path, fb)) = found_fn {
            return Ok((path, Vec::new(), Vec::new(), Some(fb)));
        }
        let (path, args, assocs) = principal
            .or(fallback)
            .unwrap_or_else(|| (vec![String::from("Any")], Vec::new(), Vec::new()));
        Ok((path, args, assocs, None))
    }

    pub(crate) fn parse_type_generic_args_with_assoc(
        &mut self,
    ) -> Result<GenericArgList, RustError> {
        let prev_no_plus = self.no_bare_plus_type;
        self.no_bare_plus_type = false;
        let res = self.parse_type_generic_args_with_assoc_inner();
        self.no_bare_plus_type = prev_no_plus;
        res
    }

    fn parse_type_generic_args_with_assoc_inner(&mut self) -> Result<GenericArgList, RustError> {
        if !self.eat_opening_angle() {
            self.expect(&TokenKind::Lt)?;
        }
        let mut args = Vec::new();
        let mut assocs = Vec::new();
        while !self.at(&TokenKind::Gt) && !self.at(&TokenKind::Shr) && !self.at_eof() {
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
            } else if let TokenKind::Ident(aname) = self.cur().kind.clone()
                && self.peek(1).kind == TokenKind::Eq
            {
                self.bump();
                self.bump();
                let aty = self.parse_type()?;
                assocs.push((aname, aty));
            } else if let TokenKind::Ident(aname) = self.cur().kind.clone()
                && self.peek(1).kind == TokenKind::Colon
            {
                self.bump();
                self.bump();
                let (_, _, tbargs, _) = self.parse_bounds()?;
                for (tpath, targs) in tbargs {
                    if let Some(tlast) = tpath.last() {
                        if let Some(GenericArg::Type(a0)) = targs.first() {
                            assocs.push((format!("{aname}::{tlast}"), a0.clone()));
                        }
                        if let Some(GenericArg::Type(a1)) = targs.get(1) {
                            assocs.push((format!("{aname}::{tlast}::target"), a1.clone()));
                        }
                    }
                }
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
                let e = self.parse_const_generic_arg()?;
                args.push(GenericArg::Const(e));
            } else {
                let ty = self.parse_type()?;
                if let TypeExprKind::Path { ref segs, .. } = ty.kind
                    && segs.len() == 1
                    && self.eat(&TokenKind::Eq)
                {
                    let aty = self.parse_type()?;
                    assocs.push((segs[0].clone(), aty));
                } else if let TypeExprKind::Path { ref segs, .. } = ty.kind
                    && segs.len() == 1
                    && self.eat(&TokenKind::Colon)
                {
                    let (_, _, tbargs, _) = self.parse_bounds()?;
                    for (tpath, targs) in tbargs {
                        if let Some(tlast) = tpath.last() {
                            if let Some(GenericArg::Type(a0)) = targs.first() {
                                assocs.push((format!("{}::{tlast}", segs[0]), a0.clone()));
                            }
                            if let Some(GenericArg::Type(a1)) = targs.get(1) {
                                assocs.push((format!("{}::{tlast}::target", segs[0]), a1.clone()));
                            }
                        }
                    }
                } else {
                    args.push(GenericArg::Type(ty));
                }
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_closing_angle()?;
        Ok((args, assocs))
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn parse_bounds(
        &mut self,
    ) -> Result<
        (
            Option<FnBound>,
            Vec<Vec<String>>,
            Vec<(Vec<String>, Vec<GenericArg>)>,
            Vec<(Vec<String>, String, TypeExpr)>,
        ),
        RustError,
    > {
        let mut found_fn: Option<FnBound> = None;
        let mut traits: Vec<Vec<String>> = Vec::new();
        let mut trait_args: Vec<(Vec<String>, Vec<GenericArg>)> = Vec::new();
        let mut assoc_bounds: Vec<(Vec<String>, String, TypeExpr)> = Vec::new();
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
            } else {
                if self.eat(&TokenKind::LParen) {
                    let (sub_fb, sub_traits, sub_trait_args, sub_assoc_bounds) =
                        self.parse_bounds()?;
                    self.expect(&TokenKind::RParen)?;
                    if found_fn.is_none() {
                        found_fn = sub_fb;
                    }
                    traits.extend(sub_traits);
                    trait_args.extend(sub_trait_args);
                    assoc_bounds.extend(sub_assoc_bounds);
                    if !self.eat(&TokenKind::Plus) {
                        break;
                    }
                    continue;
                }
                let is_maybe = self.eat(&TokenKind::Question);
                if self.eat(&TokenKind::FragOpen(FragGroup::Ty)) {
                    let bty = self.parse_type()?;
                    self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
                    if !is_maybe && let TypeExprKind::Path { segs, args } = bty.kind {
                        if !args.is_empty() {
                            trait_args.push((segs.clone(), args.into_vec()));
                        }
                        traits.push(segs);
                    }
                    if !self.eat(&TokenKind::Plus) {
                        break;
                    }
                    continue;
                }
                if !self.is_path_start() {
                    break;
                }
                let (segs, _) = self.parse_simple_path()?;
                if let Some(last) = segs.last()
                    && matches!(
                        last.as_str(),
                        "Fn" | "FnMut" | "FnOnce" | "AsyncFn" | "AsyncFnMut" | "AsyncFnOnce"
                    )
                    && (self.eat(&TokenKind::LParen)
                        || (self.at(&TokenKind::ColonColon)
                            && matches!(self.peek(1).kind, TokenKind::LParen)
                            && {
                                self.bump();
                                self.bump();
                                true
                            }))
                {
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
                    if found_fn.is_none() {
                        found_fn = Some(FnBound {
                            params,
                            ret,
                            is_async: last.starts_with("Async"),
                        });
                    }
                } else {
                    let (gargs, assocs) = if self.at_opening_angle() {
                        self.parse_type_generic_args_with_assoc()?
                    } else {
                        (Vec::new(), Vec::new())
                    };
                    if !is_maybe {
                        if !gargs.is_empty() {
                            trait_args.push((segs.clone(), gargs));
                        }
                        for (aname, aty) in assocs {
                            assoc_bounds.push((segs.clone(), aname, aty));
                        }
                        traits.push(segs);
                    } else if segs.last().map(String::as_str) == Some("Sized") {
                        traits.push(vec![String::from("?Sized")]);
                    }
                }
            }
            if !self.eat(&TokenKind::Plus) {
                break;
            }
        }
        Ok((found_fn, traits, trait_args, assoc_bounds))
    }

    pub(crate) fn parse_type_generic_args(&mut self) -> Result<Vec<GenericArg>, RustError> {
        let prev_no_plus = self.no_bare_plus_type;
        self.no_bare_plus_type = false;
        let res = self.parse_type_generic_args_inner();
        self.no_bare_plus_type = prev_no_plus;
        res
    }

    fn parse_type_generic_args_inner(&mut self) -> Result<Vec<GenericArg>, RustError> {
        if !self.eat_opening_angle() {
            self.expect(&TokenKind::Lt)?;
        }
        let mut args = Vec::new();
        while !self.at(&TokenKind::Gt) && !self.at(&TokenKind::Shr) && !self.at_eof() {
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
            } else if matches!(self.cur().kind, TokenKind::Ident(_))
                && self.peek(1).kind == TokenKind::Eq
            {
                // Associated type binding `Item = Self`, `Output = T`, etc.
                self.bump();
                self.bump();
                let _ = self.parse_type()?;
            } else if matches!(self.cur().kind, TokenKind::Ident(_))
                && self.peek(1).kind == TokenKind::Colon
            {
                // Associated type bound `Item: Debug`.
                self.bump();
                self.bump();
                let _ = self.parse_bounds()?;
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
                let e = self.parse_const_generic_arg()?;
                args.push(GenericArg::Const(e));
            } else {
                let t = self.parse_type()?;
                if let TypeExprKind::Path { ref segs, .. } = t.kind
                    && segs.len() == 1
                    && self.eat(&TokenKind::Eq)
                {
                    let _ = self.parse_type()?;
                } else if let TypeExprKind::Path { ref segs, .. } = t.kind
                    && segs.len() == 1
                    && self.eat(&TokenKind::Colon)
                {
                    let _ = self.parse_bounds()?;
                } else {
                    args.push(GenericArg::Type(t));
                }
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_closing_angle()?;
        Ok(args)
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
