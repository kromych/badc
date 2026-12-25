//! Rust type, generic parameter/argument, trait bound, and where-clause parsing.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::expand::{CallSite, Invoked, misplaced_macro};
use super::old_checker::{self, OldBounds};
use super::path::PathStyle;
use super::{GenericArgList, Parser};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{FragGroup, Kw, TokenKind};

/// The type of the trait objects with these bounds.
fn dyn_type(bounds: Vec<Bound>, span: Span) -> TypeExpr {
    let kind = match crate::rust::next() {
        true => TypeExprKind::Dyn(bounds),
        false => old_checker::dyn_type(&bounds, span),
    };
    TypeExpr { kind, span }
}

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
            let ty = self.parse_type()?;
            let end = self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
            if self.at(&TokenKind::ColonColon) {
                let msg = "missing angle brackets in associated item path";
                return Err(RustError::new(Phase::Parse, start.merge(end), msg));
            }
            return Ok(ty);
        }

        // Skip higher-ranked lifetime binders `for<'a, ...>` before `fn(...)`, `dyn ...`, or trait paths.
        if self.at_kw(Kw::For) && self.peek(1).kind == TokenKind::Lt {
            self.bump();
            let _ = self.parse_generic_params()?;
        }

        // Qualified associated type: `<Self as Trait>::Assoc` or `<<A as B>::C as D>::E`.
        if self.at_generic_args() {
            self.eat_first(&TokenKind::Lt);
            let (q, span) = self.parse_qualified(start, PathStyle::Type)?;
            let kind = TypeExprKind::Qualified(Box::new(q));
            return Ok(TypeExpr { kind, span });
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

        // `&['a] [mut] T`
        if self.eat_first(&TokenKind::And) {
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
                let param_enabled = self.env.cfg.attrs_enabled(&pattrs);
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

        if self.eat_kw(Kw::Impl) {
            let bounds = self.parse_bounds()?;
            let span = start.merge(self.prev_span());
            if bounds.is_empty() {
                let msg = "at least one trait must be specified";
                return Err(RustError::new(Phase::Parse, span, msg));
            }
            let kind = match crate::rust::next() {
                true => TypeExprKind::Impl(bounds),
                false => old_checker::impl_type(&bounds, span),
            };
            return Ok(TypeExpr { kind, span });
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
            let (save_start, context) = (self.cursor.mark(), self.cur().context);
            let (segs, mut span) = self.parse_simple_path()?;
            if self.at(&TokenKind::LParen) {
                let is_fn_trait = matches!(
                    segs.last().map_or("", String::as_str),
                    "Fn" | "FnMut" | "FnOnce" | "AsyncFn" | "AsyncFnMut" | "AsyncFnOnce"
                );
                if !is_fn_trait {
                    let message =
                        "parenthesized type parameters may only be used with a `Fn` trait";
                    return Err(RustError::new(Phase::Parse, span, message));
                }
                // Bare Edition 2015/2018 trait object without `dyn`: e.g. `Fn() + Send + Sync`.
                self.cursor.reset(save_start);
                return self.parse_dyn_bounds(start);
            }
            if self.at(&TokenKind::Bang) {
                let call = self.finish_macro_call(segs, CallSite { span, context })?;
                let span = call.site.span;
                if self.skip_macros {
                    let kind = TypeExprKind::Infer;
                    return Ok(TypeExpr { kind, span });
                }
                return match self.invoke_macro(&call)? {
                    Invoked::Expansion(sub) => sub.parse_expansion(&call.path, Self::parse_type),
                    // `pattern_type!(T is pattern)`
                    // TODO: the values that the pattern excludes are niches.
                    Invoked::Std("pattern_type") => self.sub_parser(call.args).parse_type(),
                    Invoked::Std(name) => {
                        self.eval_std_macro(name, call.args.clone(), span)?;
                        Err(misplaced_macro(&call, "a type"))
                    }
                };
            }
            let (mut args, mut assocs) = (Vec::new(), Vec::new());
            if self.enter_generic_args() {
                (args, assocs) = self.parse_path_args_with_assoc()?;
                span = span.merge(self.prev_span());
            }
            if !self.no_bare_plus_type
                && self.at(&TokenKind::Plus)
                && matches!(
                    self.peek(1).kind,
                    TokenKind::Lifetime(_)
                        | TokenKind::Ident(_)
                        | TokenKind::ColonColon
                        | TokenKind::Kw(
                            Kw::For | Kw::Crate | Kw::DollarCrate | Kw::Super | Kw::SelfLower
                        )
                        | TokenKind::Question
                        | TokenKind::LParen
                )
            {
                // Bare Edition 2015/2018 trait object without `dyn`: e.g. `Box<Any + 'static>`.
                self.cursor.reset(save_start);
                return self.parse_dyn_bounds(start);
            }
            if !assocs.is_empty() && !self.at(&TokenKind::ColonColon) {
                // Bare Edition 2015/2018 trait object with associated type bindings
                // (e.g. `Box<Iterator<Item = PathBuf>>`).
                let path = segs;
                let bound = Bound::Trait(TraitBound {
                    path,
                    args,
                    assocs,
                    span,
                });
                return Ok(dyn_type(vec![bound], span));
            }
            let args = args.into();
            return self.parse_projections(TypeExpr {
                kind: TypeExprKind::Path { segs, args },
                span,
            });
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

    /// Whether generic arguments follow the name of a type.
    pub(crate) fn at_generic_args(&self) -> bool {
        matches!(self.cur().kind, TokenKind::Lt | TokenKind::Shl)
    }

    /// Whether generic arguments follow in the path of a type or a trait. Takes the `::` that
    /// may precede them.
    fn enter_generic_args(&mut self) -> bool {
        let next = &self.peek(1).kind;
        if self.at(&TokenKind::ColonColon) && matches!(next, TokenKind::Lt | TokenKind::Shl) {
            self.bump();
        }
        self.at_generic_args()
    }

    pub(crate) fn parse_generic_params(&mut self) -> Result<Vec<GenericParam>, RustError> {
        if !self.eat(&TokenKind::Lt) {
            return Ok(Vec::new());
        }
        let mut params = Vec::new();
        while !self.at_first(&TokenKind::Gt) && !self.at_eof() {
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
                let subject = TypeExpr::ident(&name, end);
                let mut bounds = Vec::new();
                if self.eat(&TokenKind::Colon) {
                    bounds = self.parse_bounds()?;
                    end = self.prev_span();
                }
                let default = if self.eat(&TokenKind::Eq) {
                    let t = self.parse_type()?;
                    end = t.span;
                    Some(t)
                } else {
                    None
                };
                let old = OldBounds::new(&subject, &bounds, &mut self.implied_bounds);
                params.push(old.param(name, bounds, default, pstart.merge(end)));
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_first(&TokenKind::Gt)?;
        Ok(params)
    }

    /// Parses an optional where clause.
    pub(crate) fn parse_where_clause(&mut self) -> Result<Vec<WherePredicate>, RustError> {
        let mut out = Vec::new();
        if !self.eat_kw(Kw::Where) {
            return Ok(out);
        }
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
                self.skip_binder()?;
                let ty = self.parse_type()?;
                self.expect(&TokenKind::Colon)?;
                let bounds = self.parse_bounds()?;
                out.push(WherePredicate { ty, bounds });
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok(out)
    }

    /// The where clause `list` as the old type checker reads it, with the bounds of associated
    /// types that the declaration has before it.
    pub(crate) fn old_where_bounds(
        &mut self,
        list: &[WherePredicate],
        generics: &mut [GenericParam],
    ) -> WhereBounds {
        let implied = core::mem::take(&mut self.implied_bounds);
        old_checker::where_bounds(list, generics, implied)
    }

    /// Parses the bounds of a trait object.
    fn parse_dyn_bounds(&mut self, start: Span) -> Result<TypeExpr, RustError> {
        let bounds = self.parse_bounds()?;
        let span = start.merge(self.prev_span());
        if bounds.iter().all(|b| matches!(b, Bound::MaybeUnsized)) {
            let msg = "at least one trait is required for an object type";
            return Err(RustError::new(Phase::Parse, span, msg));
        }
        Ok(dyn_type(bounds, span))
    }

    /// Parses `for<'a>`, which binds lifetimes.
    fn skip_binder(&mut self) -> Result<(), RustError> {
        if self.at_kw(Kw::For) && self.peek(1).kind == TokenKind::Lt {
            self.bump();
            let _ = self.parse_generic_params()?;
        }
        Ok(())
    }

    /// Parses `<Args, Name = Type, Name: Bounds>` after the path of a type or a trait.
    pub(crate) fn parse_path_args_with_assoc(&mut self) -> Result<GenericArgList, RustError> {
        let prev_no_plus = core::mem::replace(&mut self.no_bare_plus_type, false);
        let res = self.parse_args_and_constraints();
        self.no_bare_plus_type = prev_no_plus;
        res
    }

    fn parse_args_and_constraints(&mut self) -> Result<GenericArgList, RustError> {
        self.expect_first(&TokenKind::Lt)?;
        let mut args = Vec::new();
        let mut assocs = Vec::new();
        while !self.at_first(&TokenKind::Gt) && !self.at_eof() {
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
                let is_name =
                    matches!(&ty.kind, TypeExprKind::Path { segs, .. } if segs.len() == 1);
                let kind = if is_name && self.eat(&TokenKind::Eq) {
                    AssocConstraintKind::Is(self.parse_type()?)
                } else if is_name && self.eat(&TokenKind::Colon) {
                    AssocConstraintKind::Bounds(self.parse_bounds()?)
                } else {
                    args.push(GenericArg::Type(ty));
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                    continue;
                };
                if let TypeExprKind::Path { mut segs, args } = ty.kind {
                    assocs.push(AssocConstraint {
                        name: segs.remove(0),
                        args: args.into_vec(),
                        kind,
                        span: ty.span,
                    });
                }
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_first(&TokenKind::Gt)?;
        Ok((args, assocs))
    }

    /// Parses the bounds after `:`, `impl`, or `dyn`.
    pub(crate) fn parse_bounds(&mut self) -> Result<Vec<Bound>, RustError> {
        let mut out = Vec::new();
        loop {
            self.skip_binder()?;
            self.skip_constness();
            if matches!(self.cur().kind, TokenKind::Lifetime(_)) {
                self.bump();
            } else if self.eat_kw(Kw::Use) {
                if self.at_generic_args() {
                    let _ = self.parse_type_generic_args()?;
                }
            } else if self.eat(&TokenKind::LParen) {
                out.append(&mut self.parse_bounds()?);
                self.expect(&TokenKind::RParen)?;
            } else if self.eat(&TokenKind::Question) {
                let start = self.prev_span();
                let is_sized = |b: &TraitBound| b.path.last().is_some_and(|s| s == "Sized");
                match self.parse_bound()? {
                    Bound::Trait(b) if is_sized(&b) => out.push(Bound::MaybeUnsized),
                    _ => {
                        let msg = "bound modifier `?` can only be applied to `Sized`";
                        let span = start.merge(self.prev_span());
                        return Err(RustError::new(Phase::Parse, span, msg));
                    }
                }
            } else if self.at(&TokenKind::FragOpen(FragGroup::Ty)) || self.is_path_start() {
                out.push(self.parse_bound()?);
            } else {
                break;
            }
            if !self.eat(&TokenKind::Plus) {
                break;
            }
        }
        Ok(out)
    }

    /// Takes `const`, `[const]`, or `~const` before a trait.
    // TODO: check in const contexts that the impl is `const`.
    fn skip_constness(&mut self) {
        let kinds = [0, 1, 2].map(|i| self.peek(i).kind.clone());
        let count = match kinds {
            [TokenKind::Kw(Kw::Const), ..] => 1,
            [TokenKind::Tilde, TokenKind::Kw(Kw::Const), _] => 2,
            [
                TokenKind::LBracket,
                TokenKind::Kw(Kw::Const),
                TokenKind::RBracket,
            ] => 3,
            _ => 0,
        };
        for _ in 0..count {
            self.bump();
        }
    }

    /// Parses one trait with its arguments.
    fn parse_bound(&mut self) -> Result<Bound, RustError> {
        if self.eat(&TokenKind::FragOpen(FragGroup::Ty)) {
            let bound = self.parse_bound()?;
            self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
            return Ok(bound);
        }
        let (path, span) = self.parse_simple_path()?;
        if let Some(bound) = self.parse_fn_bound(&path, span)? {
            return Ok(Bound::Fn(Box::new(bound)));
        }
        let (args, assocs) = match self.enter_generic_args() {
            true => self.parse_path_args_with_assoc()?,
            false => Default::default(),
        };
        Ok(Bound::Trait(TraitBound {
            path,
            args,
            assocs,
            span,
        }))
    }

    /// Parses `(Params) -> Ret` after the path of one of the function traits.
    fn parse_fn_bound(
        &mut self,
        path: &[String],
        span: Span,
    ) -> Result<Option<FnBound>, RustError> {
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
            span,
        }))
    }

    /// Parses the generic arguments of a path that names no trait bound.
    pub(crate) fn parse_type_generic_args(&mut self) -> Result<Vec<GenericArg>, RustError> {
        Ok(self.parse_path_args_with_assoc()?.0)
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
            | TokenKind::Kw(
                Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate | Kw::DollarCrate,
            ) => {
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
