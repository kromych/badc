//! Rust type, generic parameter/argument, trait bound, and where-clause parsing.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::expand::{CallSite, Invoked, misplaced_macro};
use super::path::PathStyle;
use super::{GenericArgList, Parser, is_segment};
use crate::rust::ast::*;
use crate::rust::call_kind::CallKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::{Edition, Span};
use crate::rust::token::{FragGroup, Kw, TokenKind};

/// What a `+` after a type is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Plus {
    /// The type can have several bounds.
    OfType,
    /// It would belong to what is around the type.
    Outside,
}

/// The type of the trait objects with these bounds.
fn dyn_type(bounds: Vec<Bound>, span: Span) -> TypeExpr {
    let kind = TypeExprKind::Dyn(bounds);
    TypeExpr { kind, span }
}

impl<'a> Parser<'a> {
    /// Whether an object type starts here. Before the edition of 2018, `dyn` is a keyword only in
    /// front of what can follow it (Reference, `lex.keywords.weak.dyn.edition2018`).
    fn at_dyn(&self) -> bool {
        let token = self.cur();
        if token.is_raw || !matches!(&token.kind, TokenKind::Ident(s) if s == "dyn") {
            return false;
        }
        let next = &self.peek(1).kind;
        token.span.edition() != Edition::E2015
            || is_segment(next)
            || matches!(
                next,
                TokenKind::Lifetime(_)
                    | TokenKind::Question
                    | TokenKind::LParen
                    | TokenKind::Kw(Kw::For)
                    | TokenKind::FragOpen(_)
            )
    }

    pub(crate) fn parse_type(&mut self) -> Result<TypeExpr, RustError> {
        self.nested(|p| p.parse_type_with(Plus::OfType))
    }

    /// Parses a type at a place where one with several bounds needs parentheses (Reference,
    /// `type.name.parenthesized`): `TypeNoBounds` in the grammar.
    pub(crate) fn parse_type_no_bounds(&mut self) -> Result<TypeExpr, RustError> {
        self.nested(|p| p.parse_type_with(Plus::Outside))
    }

    fn parse_type_with(&mut self, plus: Plus) -> Result<TypeExpr, RustError> {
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

        // `for<'a, ...>` before `fn(...)` or before the first trait of an object type.
        let binder = self.parse_binder()?;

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
            self.advance();
            return Ok(TypeExpr {
                kind: TypeExprKind::Infer,
                span: start,
            });
        }

        // `()` or `(T)` or `(T1, T2, ...)`.
        if self.eat(&TokenKind::LParen) {
            if self.at(&TokenKind::RParen) {
                let end = self.advance();
                return Ok(TypeExpr {
                    kind: TypeExprKind::Tuple(Vec::new()),
                    span: start.merge(end),
                });
            }
            let first = self.parse_type()?;
            if self.eat(&TokenKind::Comma) {
                let mut elems = vec![first];
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    elems.push(self.parse_type()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RParen)?;
                return Ok(TypeExpr {
                    kind: TypeExprKind::Tuple(elems),
                    span: start.merge(end),
                });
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
            let inner = self.parse_type_no_bounds()?;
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
            let lifetime = self.parse_lifetime().map(Box::new);
            let mutable = self.eat_kw(Kw::Mut);
            let inner = self.parse_type_no_bounds()?;
            let span = start.merge(inner.span);
            return Ok(TypeExpr {
                kind: TypeExprKind::Ref {
                    lifetime,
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
            let mut call = CallKind {
                is_unsafe: self.eat_kw(Kw::Unsafe),
                ..CallKind::default()
            };
            if self.eat_kw(Kw::Extern) {
                call.abi = self.parse_abi()?;
            }
            self.expect_kw(Kw::Fn)?;
            self.expect(&TokenKind::LParen)?;
            let mut params = Vec::new();
            while !self.at(&TokenKind::RParen) && !self.at_eof() {
                let pattrs = self.parse_outer_attrs()?;
                let param_enabled = self.is_enabled(&pattrs)?;
                let prev_skip = self.skip_macros;
                if !param_enabled {
                    self.skip_macros = true;
                }
                if self.eat(&TokenKind::DotDotDot) {
                    self.skip_macros = prev_skip;
                    if param_enabled {
                        call.is_variadic = true;
                    }
                    break;
                }
                // Optional parameter name `x: T` or `_: T` in fn pointer types.
                if matches!(self.cur().kind, TokenKind::Ident(_))
                    && self.peek(1).kind == TokenKind::Colon
                {
                    self.advance();
                    self.advance();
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
                let r = self.parse_type_no_bounds()?;
                end = r.span;
                Some(Box::new(r))
            } else {
                None
            };
            return Ok(TypeExpr {
                kind: TypeExprKind::FnPtr(Box::new(FnPtrTypeExpr {
                    binder,
                    params,
                    ret,
                    call,
                })),
                span: start.merge(end),
            });
        }

        if self.eat_kw(Kw::Impl) {
            let bounds = self.parse_own_bounds(start, Binder::new(), plus)?;
            let span = start.merge(self.prev_span());
            if !bounds.iter().any(Bound::is_trait) && !self.skip_macros {
                let msg = "at least one trait must be specified";
                return Err(RustError::new(Phase::Parse, span, msg));
            }
            let kind = TypeExprKind::Impl(bounds);
            return Ok(TypeExpr { kind, span });
        }

        // An object type without `dyn` can begin with a relaxed bound.
        if self.at(&TokenKind::Question) {
            let bounds = self.parse_own_bounds(start, Binder::new(), plus)?;
            return self.object_type(bounds, start);
        }

        // `dyn Trait + ...` trait object type (including `dyn ::crate::Trait`).
        if self.at_dyn() {
            self.advance();
            let bounds = self.parse_own_bounds(start, binder, plus)?;
            return self.object_type(bounds, start);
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
                let bounds = self.parse_bounds_after(binder, plus)?;
                return self.object_type(bounds, start);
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
                    Invoked::Std("pattern_type") => {
                        let sub = self.sub_parser(call.args.clone());
                        sub.parse_expansion(&call.path, Self::parse_pattern_type)
                    }
                    Invoked::Std(name) => {
                        self.eval_std_macro(name, call.args.clone(), span)?;
                        Err(misplaced_macro(&call, "a type"))
                    }
                };
            }
            let (mut args, mut assocs) = (GenericArgs::EMPTY, Vec::new());
            if self.enter_generic_args() {
                (args, assocs) = self.parse_path_args_with_assoc()?;
                span = span.merge(self.prev_span());
            }
            let is_object = !binder.is_empty();
            if is_object
                || plus == Plus::OfType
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
                let bounds = self.parse_bounds_after(binder, plus)?;
                return self.object_type(bounds, start);
            }
            if !assocs.is_empty() && !self.at(&TokenKind::ColonColon) {
                // Bare Edition 2015/2018 trait object with associated type bindings
                // (e.g. `Box<Iterator<Item = PathBuf>>`).
                let path = segs;
                let bound = Bound::Trait(TraitBound {
                    binder,
                    path,
                    args,
                    assocs,
                    span,
                });
                return Ok(dyn_type(vec![bound], span));
            }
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
            self.advance();
        }
        self.at_generic_args()
    }

    /// The lifetime that comes next.
    pub(super) fn parse_lifetime(&mut self) -> Option<Lifetime> {
        self.check_lifetime_name("lifetimes");
        let TokenKind::Lifetime(name) = &self.cur().kind else {
            return None;
        };
        let name = match name.as_str() {
            "static" => LifetimeName::Static,
            "_" => LifetimeName::Anonymous,
            name => LifetimeName::Named(String::from(name)),
        };
        let span = self.advance();
        Some(Lifetime { name, span })
    }

    /// `'a + 'b`
    fn parse_lifetimes(&mut self) -> Vec<Lifetime> {
        let mut out = Vec::new();
        while let Some(lifetime) = self.parse_lifetime() {
            out.push(lifetime);
            if !self.eat(&TokenKind::Plus) {
                break;
            }
        }
        out
    }

    /// `for<'a, 'b>`, if it comes next.
    pub(super) fn parse_binder(&mut self) -> Result<Binder, RustError> {
        if !self.at_kw(Kw::For) || self.peek(1).kind != TokenKind::Lt {
            return Ok(Binder::new());
        }
        self.advance();
        let params = self.parse_generic_params()?;
        let bound = params.lifetimes.iter().flat_map(|p| &p.bounds).next();
        let error = match (bound, params.first()) {
            (Some(l), _) => Some((l.span, "bounds cannot be used in this context")),
            (None, Some(p)) => {
                let message = "only lifetime parameters can be used in this context";
                Some((p.span(), message))
            }
            (None, None) => None,
        };
        match error.filter(|_| !self.skip_macros) {
            Some((span, message)) => Err(RustError::new(Phase::Parse, span, message)),
            None => {
                let lifetimes = params.lifetimes.into_vec().into_iter();
                Ok(lifetimes.map(|p| p.lifetime).collect())
            }
        }
    }

    pub(crate) fn parse_generic_params(&mut self) -> Result<GenericParams, RustError> {
        let mut out = GenericParams::default();
        if !self.eat(&TokenKind::Lt) {
            return Ok(out);
        }
        let params = &mut out.params;
        while !self.at_first(&TokenKind::Gt) && !self.at_eof() {
            let attrs = self.parse_outer_attrs()?;
            let may_dangle = attrs.iter().any(|a| a.path == ["may_dangle"]);
            let pstart = self.cur().span;
            if let Some(lifetime) = self.parse_lifetime() {
                if !params.is_empty() && !self.skip_macros {
                    let message = "lifetime parameters must be declared prior to type and const \
                                   parameters";
                    return Err(RustError::new(Phase::Parse, pstart, message));
                }
                let bounds = match self.eat(&TokenKind::Colon) {
                    true => self.parse_lifetimes(),
                    false => Vec::new(),
                };
                out.lifetimes.push(LifetimeParam {
                    lifetime,
                    bounds,
                    may_dangle,
                });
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
                params.push(GenericParam::Type(Box::new(TypeGenericParam {
                    name,
                    is_implicit: false,
                    bounds,
                    default,
                    may_dangle,
                    span: pstart.merge(end),
                })));
            }
            if let Some(param) = params.last() {
                self.place.text.add_param(param.name());
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_first(&TokenKind::Gt)?;
        let has_default = |p: &&GenericParam| p.has_default();
        let last = out.params.iter().rposition(|p| !p.has_default());
        let early = out.params[..last.unwrap_or(0)].iter().find(has_default);
        match early.filter(|_| !self.skip_macros) {
            Some(p) => {
                let message = "generic parameters with a default must be trailing";
                Err(RustError::new(Phase::Parse, p.span(), message))
            }
            None => Ok(out),
        }
    }

    /// Parses an optional where clause.
    pub(crate) fn parse_where_clause(&mut self) -> Result<WhereClause, RustError> {
        let mut out = WhereClause::default();
        if !self.eat_kw(Kw::Where) {
            return Ok(out);
        }
        while !self.at(&TokenKind::LBrace)
            && !self.at(&TokenKind::Semi)
            && !self.at(&TokenKind::Eq)
            && !self.at_eof()
        {
            if let Some(lifetime) = self.parse_lifetime() {
                self.expect(&TokenKind::Colon)?;
                let bounds = self.parse_lifetimes();
                out.lifetimes.push(LifetimePredicate { lifetime, bounds });
            } else {
                let binder = self.parse_binder()?;
                let ty = self.parse_type()?;
                self.expect(&TokenKind::Colon)?;
                let bounds = self.parse_bounds()?;
                let inner = bounds.iter().find_map(|b| b.binder().first());
                if let Some(l) = inner
                    && !binder.is_empty()
                    && !self.skip_macros
                {
                    let message = "nested quantification of lifetimes";
                    return Err(RustError::new(Phase::Parse, l.span, message));
                }
                out.types.push(WherePredicate { binder, ty, bounds });
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        Ok(out)
    }

    /// Parses the bounds after the `impl` or `dyn` at `start`.
    fn parse_own_bounds(
        &mut self,
        start: Span,
        first: Binder,
        plus: Plus,
    ) -> Result<Vec<Bound>, RustError> {
        let bounds = self.parse_bounds_after(first, plus)?;
        if self.eat(&TokenKind::Plus) {
            self.parse_bounds()?;
            let span = start.merge(self.prev_span());
            let message = "ambiguous `+` in a type";
            return Err(RustError::new(Phase::Parse, span, message));
        }
        Ok(bounds)
    }

    /// The type of the trait objects with `bounds`, which begins at `start` and ends here.
    fn object_type(&self, bounds: Vec<Bound>, start: Span) -> Result<TypeExpr, RustError> {
        let span = start.merge(self.prev_span());
        let has_trait = bounds.iter().any(Bound::is_trait);
        if !has_trait && !self.skip_macros {
            let msg = "at least one trait is required for an object type";
            return Err(RustError::new(Phase::Parse, span, msg));
        }
        Ok(dyn_type(bounds, span))
    }

    /// Parses `<Args, Name = Type, Name: Bounds>` after the path of a type or a trait.
    pub(crate) fn parse_path_args_with_assoc(&mut self) -> Result<GenericArgList, RustError> {
        self.expect_first(&TokenKind::Lt)?;
        let mut lifetimes = Vec::new();
        let mut args = Vec::new();
        let mut assocs = Vec::new();
        while !self.at_first(&TokenKind::Gt) && !self.at_eof() {
            if let Some(lifetime) = self.parse_lifetime() {
                if let (Some(first), false) = (args.first(), self.skip_macros) {
                    let kind = match first {
                        GenericArg::Type(_) => "type",
                        GenericArg::Const(_) => "constant",
                    };
                    let message = format!("{kind} provided when a lifetime was expected");
                    return Err(RustError::new(Phase::Parse, first.span(), message));
                }
                lifetimes.push(lifetime);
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
                        args,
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
        Ok((GenericArgs::new(lifetimes, args), assocs))
    }

    /// Parses the bounds after `:`, `impl`, or `dyn`.
    pub(crate) fn parse_bounds(&mut self) -> Result<Vec<Bound>, RustError> {
        self.parse_bounds_after(Binder::new(), Plus::OfType)
    }

    /// Parses bounds of which the first one has the binder `first`: only that one if a `+` after
    /// it does not belong to the type.
    fn parse_bounds_after(&mut self, first: Binder, plus: Plus) -> Result<Vec<Bound>, RustError> {
        let mut out = Vec::new();
        let mut first = Some(first).filter(|b| !b.is_empty());
        loop {
            let binder = match first.take() {
                Some(binder) => binder,
                None => self.parse_binder()?,
            };
            self.skip_constness();
            if let Some(lifetime) = self.parse_lifetime() {
                out.push(Bound::Outlives(lifetime));
            } else if self.eat_kw(Kw::Use) {
                let start = self.prev_span();
                let args = match self.at_generic_args() {
                    true => self.parse_type_generic_args()?,
                    false => GenericArgs::EMPTY,
                };
                out.push(Bound::Captures(args, start.merge(self.prev_span())));
            } else if self.eat(&TokenKind::LParen) {
                if self.at(&TokenKind::Kw(Kw::Use)) {
                    let message = "precise capturing lists may not be parenthesized";
                    return Err(RustError::new(Phase::Parse, self.cur().span, message));
                }
                out.append(&mut self.parse_bounds()?);
                self.expect(&TokenKind::RParen)?;
            } else if self.eat(&TokenKind::Question) {
                let start = self.prev_span();
                match self.parse_bound(binder)? {
                    Bound::Trait(mut b) => {
                        b.span = start.merge(b.span);
                        out.push(Bound::Relaxed(b));
                    }
                    _ => {
                        let span = start.merge(self.prev_span());
                        return Err(RustError::new(Phase::Parse, span, Bound::WRONGLY_RELAXED));
                    }
                }
            } else if self.at(&TokenKind::FragOpen(FragGroup::Ty)) && !self.skip_macros {
                let message = "expected a trait, found type";
                return Err(RustError::new(Phase::Parse, self.cur().span, message));
            } else if self.is_path_start() {
                out.push(self.parse_bound(binder)?);
            } else {
                break;
            }
            if plus == Plus::Outside || !self.cursor.eat_first(&TokenKind::Plus) {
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
            self.advance();
        }
    }

    /// Parses one trait with its arguments, after its binder.
    fn parse_bound(&mut self, binder: Binder) -> Result<Bound, RustError> {
        let (path, span) = self.parse_simple_path()?;
        if self.at(&TokenKind::ColonColon) && self.peek(1).kind == TokenKind::LParen {
            self.advance();
        }
        if self.eat(&TokenKind::LParen) {
            let (params, ret) = self.parse_fn_notation()?;
            return Ok(Bound::Fn(Box::new(FnBound {
                binder,
                path,
                params,
                ret,
                span,
            })));
        }
        let (args, assocs) = match self.enter_generic_args() {
            true => self.parse_path_args_with_assoc()?,
            false => Default::default(),
        };
        Ok(Bound::Trait(TraitBound {
            binder,
            path,
            args,
            assocs,
            span,
        }))
    }

    /// Parses the rest of `(Params) -> Ret` after the path of a trait and the first parenthesis.
    fn parse_fn_notation(&mut self) -> Result<(Vec<TypeExpr>, Option<Box<TypeExpr>>), RustError> {
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at_eof() {
            params.push(self.parse_type()?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen)?;
        let ret = if self.eat(&TokenKind::Arrow) {
            Some(Box::new(self.parse_type_no_bounds()?))
        } else {
            None
        };
        Ok((params, ret))
    }

    /// Parses the generic arguments of a path that names no trait bound.
    pub(crate) fn parse_type_generic_args(&mut self) -> Result<GenericArgs, RustError> {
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
                self.advance();
                Ok(Expr {
                    kind: ExprKind::IntLit {
                        value: IntLitVal::new(value),
                        suffix,
                    },
                    span: start,
                })
            }
            TokenKind::Kw(Kw::True) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::BoolLit(true),
                    span: start,
                })
            }
            TokenKind::Kw(Kw::False) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::BoolLit(false),
                    span: start,
                })
            }
            TokenKind::CharLit(c) => {
                self.advance();
                Ok(Expr {
                    kind: ExprKind::CharLit(c),
                    span: start,
                })
            }
            TokenKind::ByteLit(b) => {
                self.advance();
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

/// The arguments of `pattern_type!`.
impl Parser<'_> {
    /// `T is pattern`: the type of the library for values of `T` in a range, whose arguments
    /// are the first and the last one as `u128`.
    fn parse_pattern_type(&mut self) -> Result<TypeExpr, RustError> {
        let ty = self.parse_type()?;
        self.expect_word("is")?;
        let start = self.cur().span;
        let bounds = if self.eat(&TokenKind::Bang) {
            self.expect_word("null")?;
            ["address", "last_address"].map(|bound| (bound, None))
        } else {
            let pat = self.parse_pat()?;
            let error = || RustError::new(Phase::Parse, pat.span, "expected a range pattern");
            range_bounds(pat.kind).ok_or_else(error)?
        };
        let span = start.merge(self.prev_span());
        let of_library = |name: &str| names::library(&["$pattern", name]);
        let args = bounds.map(|(bound, value)| {
            let ty_args = alloc::vec![GenericArg::Type(ty.clone())];
            let kind = ExprKind::Path {
                segs: of_library(bound),
                args: PathArgs::new(Vec::new(), ty_args),
            };
            let kind = ExprKind::Call {
                callee: Box::new(Expr { kind, span }),
                args: value.into_iter().collect(),
            };
            GenericArg::Const(Expr { kind, span })
        });
        let kind = TypeExprKind::Path {
            segs: of_library("Ranged"),
            args: [GenericArg::Type(ty)].into_iter().chain(args).collect(),
        };
        Ok(TypeExpr { kind, span })
    }

    fn expect_word(&mut self, word: &str) -> Result<(), RustError> {
        let (found, span) = self.expect_ident()?;
        match found == word {
            true => Ok(()),
            false => {
                let message = format!("expected `{word}`, found `{found}`");
                Err(RustError::new(Phase::Parse, span, message))
            }
        }
    }
}

/// The functions of the library that compute the first and the last value of a range pattern,
/// with their arguments. `..a | b..` is the range from `b` to `a`, around the largest number.
fn range_bounds(pat: PatKind) -> Option<[(&'static str, Option<Expr>); 2]> {
    let (lo, hi, inclusive) = match pat {
        PatKind::Range { lo, hi, inclusive } => (lo, hi, inclusive),
        PatKind::Or(pats) => {
            let [a, b] = <[Pat; 2]>::try_from(pats).ok()?.map(|p| p.kind);
            match (a, b) {
                (
                    PatKind::Range {
                        lo: None,
                        hi: hi @ Some(_),
                        inclusive,
                    },
                    PatKind::Range {
                        lo: lo @ Some(_),
                        hi: None,
                        ..
                    },
                ) => (lo, hi, inclusive),
                _ => return None,
            }
        }
        _ => return None,
    };
    let first = match lo {
        Some(lo) => ("at", Some(*lo)),
        None => ("least", None),
    };
    let last = match hi {
        Some(hi) if inclusive => ("at", Some(*hi)),
        Some(hi) => ("before", Some(*hi)),
        None => ("greatest", None),
    };
    Some([first, last])
}
