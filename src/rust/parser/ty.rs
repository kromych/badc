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
use crate::rust::attr::feature_of;
use crate::rust::builtin_attrs::Form;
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

/// A parameter in angle brackets.
enum AnyParam {
    Lifetime(LifetimeParam),
    Other(GenericParam),
}

/// One of the arguments of a path (Reference, `paths.expr.argument-order`).
enum PathArg {
    Lifetime(Lifetime),
    Constraint(AssocConstraint),
    Other(GenericArg),
}

impl<'a> Parser<'a> {
    /// Whether an object type starts here. Before the edition of 2018, `dyn` is a keyword only in
    /// front of what can follow it (Reference, `lex.keywords.weak.dyn.edition2018`).
    fn at_dyn(&self) -> bool {
        let token = self.cur();
        if !token.is_word("dyn") {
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
        let has_binder = self.at_kw(Kw::For);
        let binder = self.parse_binder()?;
        if has_binder && (self.at_dyn() || !self.at_fn_pointer() && !self.is_path_start()) {
            let found = self.cur().kind.to_source_string();
            let message = match self.at_dyn() || self.at_kw(Kw::Impl) {
                true => format!("`for<...>` expected after `{found}`, not before"),
                false => format!("expected identifier, found {}", self.cur().description()),
            };
            return Err(RustError::new(Phase::Parse, start, message));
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

        if self.at_fn_pointer() {
            let mut call = CallKind {
                is_unsafe: self.eat_kw(Kw::Unsafe),
                ..CallKind::default()
            };
            if self.eat_kw(Kw::Extern) {
                call.abi = self.parse_abi()?;
            }
            self.expect_kw(Kw::Fn)?;
            let params;
            (params, call.is_variadic) = self.parse_pointer_params()?;
            let mut end = self.prev_span();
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
            if !bounds.iter().any(Bound::is_trait) && !self.is_dry() {
                let msg = "at least one trait must be specified";
                return Err(RustError::new(Phase::Parse, span, msg));
            }
            let kind = TypeExprKind::Impl(bounds);
            return Ok(TypeExpr { kind, span });
        }

        // An object type without `dyn` can begin with a relaxed bound.
        if self.at(&TokenKind::Question) {
            let bounds = self.parse_own_bounds(start, Binder::new(), plus)?;
            return self.object_type(bounds, true, start);
        }

        // `dyn Trait + ...` trait object type (including `dyn ::crate::Trait`).
        if self.at_dyn() {
            self.advance();
            let bounds = self.parse_own_bounds(start, Binder::new(), plus)?;
            return self.object_type(bounds, false, start);
        }

        // Named path or macro invocation in type position.
        if self.is_path_start() {
            let (save_start, context) = (self.cursor.mark(), self.cur().context);
            let (segs, mut span) = self.parse_simple_path()?;
            if self.at(&TokenKind::Bang) && !has_binder {
                let call = self.finish_macro_call(segs, CallSite { span, context })?;
                let span = call.site.span;
                if self.is_dry() {
                    let kind = TypeExprKind::Infer;
                    return Ok(TypeExpr { kind, span });
                }
                return match self.invoke_macro(&call)? {
                    Invoked::Expansion(sub) => {
                        sub.parse_expansion(&call.path, false, Self::parse_type)
                    }
                    Invoked::Std("pattern_type") => {
                        let sub = self.sub_parser(call.args.clone());
                        sub.parse_expansion(&call.path, false, Self::parse_pattern_type)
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
            // An object type without `dyn` (Reference, `type.trait-object.syntax-edition2021`).
            if has_binder
                || self.at(&TokenKind::LParen)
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
                            | TokenKind::Comma
                            | TokenKind::Semi
                            | TokenKind::Eq
                            | TokenKind::LBrace
                            | TokenKind::RBrace
                            | TokenKind::RParen
                    )
            {
                self.cursor.reset(save_start);
                let bounds = self.parse_bounds_after(binder, plus)?;
                return self.object_type(bounds, true, start);
            }
            if !assocs.is_empty() && !self.at(&TokenKind::ColonColon) {
                let path = segs;
                let bound = Bound::Trait(TraitBound {
                    binder,
                    path,
                    args,
                    assocs,
                    span,
                });
                return self.object_type(vec![bound], true, start);
            }
            return self.parse_projections(TypeExpr {
                kind: TypeExprKind::Path { segs, args },
                span,
            });
        }

        Err(RustError::new(
            Phase::Parse,
            self.cur().span,
            format!("expected type, found {}", self.cur().description()),
        ))
    }

    /// Whether generic arguments follow the name of a type.
    pub(crate) fn at_generic_args(&self) -> bool {
        self.cur().kind.opens_args()
    }

    /// Whether generic arguments follow in the path of a type or a trait. Takes the `::` that
    /// may precede them.
    fn enter_generic_args(&mut self) -> bool {
        if self.at(&TokenKind::ColonColon) && self.peek(1).kind.opens_args() {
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
        match error.filter(|_| !self.is_dry()) {
            Some((span, message)) => Err(RustError::new(Phase::Parse, span, message)),
            None => {
                let lifetimes = params.lifetimes.into_vec().into_iter();
                Ok(lifetimes.map(|p| p.lifetime).collect())
            }
        }
    }

    fn parse_generic_param(&mut self, attrs: &[Attr]) -> Result<AnyParam, RustError> {
        let start = self.cur().span;
        let may_dangle = attrs.iter().any(|a| a.path == ["may_dangle"]);
        if let Some(lifetime) = self.parse_lifetime() {
            let bounds = match self.eat(&TokenKind::Colon) {
                true => self.parse_lifetimes(),
                false => Vec::new(),
            };
            return Ok(AnyParam::Lifetime(LifetimeParam {
                lifetime,
                bounds,
                may_dangle,
            }));
        }
        if self.eat_kw(Kw::Const) {
            let (name, _) = self.expect_ident()?;
            self.expect(&TokenKind::Colon)?;
            let ty = self.parse_type()?;
            let default = match self.eat(&TokenKind::Eq) {
                true => Some(self.parse_const_generic_arg()?),
                false => None,
            };
            let span = start.merge(self.prev_span());
            let param = ConstGenericParam {
                name,
                ty,
                default,
                span,
            };
            return Ok(AnyParam::Other(GenericParam::Const(Box::new(param))));
        }
        let (name, _) = self.expect_ident()?;
        let bounds = match self.eat(&TokenKind::Colon) {
            true => self.parse_bounds()?,
            false => Vec::new(),
        };
        let default = match self.eat(&TokenKind::Eq) {
            true => Some(self.parse_type()?),
            false => None,
        };
        let span = start.merge(self.prev_span());
        let param = TypeGenericParam {
            name,
            is_implicit: false,
            bounds,
            default,
            may_dangle,
            unstable: feature_of(attrs, "unstable"),
            span,
        };
        Ok(AnyParam::Other(GenericParam::Type(Box::new(param))))
    }

    pub(crate) fn parse_generic_params(&mut self) -> Result<GenericParams, RustError> {
        let mut out = GenericParams::default();
        if !self.eat(&TokenKind::Lt) {
            return Ok(out);
        }
        let form = |p: &Self| match &p.cur().kind {
            TokenKind::Lifetime(_) => Form::LifetimeParam,
            TokenKind::Kw(Kw::Const) => Form::ConstParam,
            _ => Form::TypeParam,
        };
        let mut has_others = false;
        let params = self.parse_forms(&TokenKind::Gt, form, |p, attrs| {
            let start = p.cur().span;
            let param = p.parse_generic_param(&attrs)?;
            match &param {
                _ if p.is_dry() => {}
                AnyParam::Lifetime(_) if has_others => {
                    let message = "lifetime parameters must be declared prior to type and const \
                                   parameters";
                    return Err(RustError::new(Phase::Parse, start, message));
                }
                AnyParam::Lifetime(_) => {}
                AnyParam::Other(param) => {
                    p.place.text.add_param(param.name());
                    has_others = true;
                }
            }
            Ok(param)
        })?;
        for param in params {
            match param {
                AnyParam::Lifetime(param) => out.lifetimes.push(param),
                AnyParam::Other(param) => out.params.push(param),
            }
        }
        self.expect_first(&TokenKind::Gt)?;
        let has_default = |p: &&GenericParam| p.has_default();
        let last = out.params.iter().rposition(|p| !p.has_default());
        let early = out.params[..last.unwrap_or(0)].iter().find(has_default);
        match early.filter(|_| !self.is_dry()) {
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
        if self.at(&TokenKind::Lt) && !self.at_qualified_type() {
            let message = "generic parameters on `where` clauses are reserved for future use";
            return Err(RustError::new(Phase::Parse, self.cur().span, message));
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
                    && !self.is_dry()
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
    fn object_type(
        &self,
        bounds: Vec<Bound>,
        is_bare: bool,
        start: Span,
    ) -> Result<TypeExpr, RustError> {
        let span = start.merge(self.prev_span());
        let has_trait = bounds.iter().any(Bound::is_trait);
        if !has_trait && !self.is_dry() {
            let msg = "at least one trait is required for an object type";
            return Err(RustError::new(Phase::Parse, span, msg));
        }
        let kind = TypeExprKind::Dyn { bounds, is_bare };
        Ok(TypeExpr { kind, span })
    }

    /// Whether a type like `unsafe extern "C" fn(u8)` begins here, after its binder.
    fn at_fn_pointer(&self) -> bool {
        let next = &self.peek(1).kind;
        match self.cur().kind {
            TokenKind::Kw(Kw::Fn) => true,
            TokenKind::Kw(Kw::Unsafe) => matches!(next, TokenKind::Kw(Kw::Fn | Kw::Extern)),
            TokenKind::Kw(Kw::Extern) => matches!(
                next,
                TokenKind::Kw(Kw::Fn) | TokenKind::StrLit(_) | TokenKind::RawStrLit(..)
            ),
            _ => false,
        }
    }

    /// Parses `<Args, Name = Type, Name: Bounds>` after the path of a type or a trait.
    pub(crate) fn parse_path_args_with_assoc(&mut self) -> Result<GenericArgList, RustError> {
        self.expect_first(&TokenKind::Lt)?;
        let (mut lifetimes, mut args, mut constraints) = (Vec::new(), Vec::new(), Vec::new());
        while !self.at_first(&TokenKind::Gt) && !self.at_eof() {
            let start = self.cur().span;
            match self.parse_path_arg()? {
                PathArg::Constraint(constraint) => constraints.push(constraint),
                _ if !constraints.is_empty() && !self.is_dry() => {
                    let message = "generic arguments must come before the first constraint";
                    return Err(RustError::new(Phase::Parse, start, message));
                }
                PathArg::Lifetime(lifetime) => {
                    if let (Some(first), false) = (args.first(), self.is_dry()) {
                        let kind = match first {
                            GenericArg::Type(_) => "type",
                            GenericArg::Const(_) => "constant",
                        };
                        let message = format!("{kind} provided when a lifetime was expected");
                        return Err(RustError::new(Phase::Parse, first.span(), message));
                    }
                    lifetimes.push(lifetime);
                }
                PathArg::Other(arg) => args.push(arg),
            }
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_first(&TokenKind::Gt)?;
        Ok((GenericArgs::new(lifetimes, args), constraints))
    }

    fn parse_path_arg(&mut self) -> Result<PathArg, RustError> {
        if let Some(lifetime) = self.parse_lifetime() {
            return Ok(PathArg::Lifetime(lifetime));
        }
        let is_const = match &self.cur().kind {
            TokenKind::LBrace
            | TokenKind::FragOpen(FragGroup::Expr)
            | TokenKind::Minus
            | TokenKind::Kw(Kw::True | Kw::False) => true,
            kind => kind.is_literal(),
        };
        if is_const {
            let value = self.parse_const_generic_arg()?;
            return Ok(PathArg::Other(GenericArg::Const(value)));
        }
        let ty = self.parse_type()?;
        let (mut segs, args) = match ty.kind {
            TypeExprKind::Path { segs, args }
                if segs.len() == 1 && (self.at(&TokenKind::Eq) || self.at(&TokenKind::Colon)) =>
            {
                (segs, args)
            }
            _ => return Ok(PathArg::Other(GenericArg::Type(ty))),
        };
        let kind = match self.eat(&TokenKind::Eq) {
            true => AssocConstraintKind::Is(self.parse_type()?),
            false => {
                self.expect(&TokenKind::Colon)?;
                AssocConstraintKind::Bounds(self.parse_bounds()?)
            }
        };
        Ok(PathArg::Constraint(AssocConstraint {
            name: segs.remove(0),
            args,
            kind,
            span: ty.span,
        }))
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
            match self.parse_any_bound(binder)? {
                Some(bound) => out.push(bound),
                None => break,
            }
            if plus == Plus::Outside || !self.cursor.eat_first(&TokenKind::Plus) {
                break;
            }
        }
        Ok(out)
    }

    /// Parses one bound after its binder, if there is one.
    fn parse_any_bound(&mut self, binder: Binder) -> Result<Option<Bound>, RustError> {
        self.skip_constness();
        if let Some(lifetime) = self.parse_lifetime() {
            return Ok(Some(Bound::Outlives(lifetime)));
        }
        let start = self.cur().span;
        if self.eat_kw(Kw::Use) {
            let args = match self.at_generic_args() {
                true => self.parse_type_generic_args()?,
                false => GenericArgs::EMPTY,
            };
            return Ok(Some(Bound::Captures(args, start.merge(self.prev_span()))));
        }
        if self.eat(&TokenKind::LParen) {
            return self.parse_bound_in_parentheses(binder, start).map(Some);
        }
        if self.eat(&TokenKind::Question) {
            return match self.parse_bound(binder)? {
                Bound::Trait(mut b) => {
                    b.span = start.merge(b.span);
                    Ok(Some(Bound::Relaxed(b)))
                }
                _ => {
                    let span = start.merge(self.prev_span());
                    Err(RustError::new(Phase::Parse, span, Bound::WRONGLY_RELAXED))
                }
            };
        }
        if self.at(&TokenKind::FragOpen(FragGroup::Ty)) && !self.is_dry() {
            let message = "expected a trait, found type";
            return Err(RustError::new(Phase::Parse, start, message));
        }
        match self.is_path_start() {
            true => self.parse_bound(binder).map(Some),
            false => Ok(None),
        }
    }

    /// The bound after the parenthesis at `open`. That is one trait, with its binder after the
    /// parenthesis (Reference, `bound.syntax`).
    fn parse_bound_in_parentheses(
        &mut self,
        outer: Binder,
        open: Span,
    ) -> Result<Bound, RustError> {
        let error = |span, message: &str| Err(RustError::new(Phase::Parse, span, message));
        if !outer.is_empty() {
            return error(open, "expected a trait, found type");
        }
        let binder = self.parse_binder()?;
        let start = self.cur().span;
        let bound = match self.parse_any_bound(binder)? {
            Some(Bound::Outlives(_)) => {
                return error(open, "lifetime bounds may not be parenthesized");
            }
            Some(Bound::Captures(..)) => {
                return error(start, "precise capturing lists may not be parenthesized");
            }
            Some(bound) => bound,
            None => return error(start, "expected a trait"),
        };
        if self.at(&TokenKind::Plus) {
            return error(open, "incorrect parentheses around trait bounds");
        }
        self.expect(&TokenKind::RParen)?;
        Ok(bound)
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
        let (args, constraints) = self.parse_path_args_with_assoc()?;
        match constraints.first() {
            Some(first) if !self.is_dry() => {
                let message = "associated item constraints are not allowed here";
                Err(RustError::new(Phase::Sema, first.span, message))
            }
            _ => Ok(args),
        }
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
        match &self.cur().kind {
            kind if kind.is_literal() => self.parse_primary_expr(false),
            TokenKind::Kw(Kw::True | Kw::False) => self.parse_primary_expr(false),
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
            _ => {
                let found = self.cur().description();
                let message = format!("expected a constant, found {found}");
                Err(RustError::new(Phase::Parse, start, message))
            }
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
