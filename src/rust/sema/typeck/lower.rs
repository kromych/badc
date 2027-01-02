//! Lowering of type expressions to the types of the checker.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::scope::hints::type_for;
use super::super::scope::{Space, TypeName};
use super::super::{Sema, TraitId};
use super::defs::*;
use super::infer::Infer;
use super::lifetimes::{Found, Lt, Notes};
use super::select::{ASYNC_FN_MUT, ASYNC_FN_ONCE};
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::call_kind::CallKind;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::{Edition, Origin, Span};
use crate::rust::types::{TY_USIZE, TypeId, int_type};
use crate::rust::unstable;

/// Where a type is that cannot be an `impl Trait` type (Reference, `type.impl-trait`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum NotAllowed {
    Here,
    In(&'static str),
}

pub(crate) struct Lower<'a> {
    pub sema: &'a mut Sema,
    pub scope: Rc<Scope>,
    /// Makes the variables for `_` and for omitted arguments, in a body.
    pub holes: Option<&'a mut Infer>,
    /// The function whose return type is lowered: each `impl Trait` in it is an opaque type.
    pub opaque_of: Result<DefId, NotAllowed>,
    pub opaques: Vec<Rc<[Pred]>>,
    /// The arguments that the types of the library ignore.
    pub allocators: Vec<Ty>,
    /// The next path is part of an expression: if it has no arguments, all are variables, also
    /// those with defaults.
    pub in_expr: bool,
    /// The lifetimes, if somebody wants to know them.
    pub notes: Option<Box<Notes>>,
}

/// More supertraits of an object type, each with other arguments, are not looked at.
const MAX_SUPERTRAITS: usize = 1024;

impl Sema {
    pub(crate) fn type_error(&self, what: &str, ty: Ty) -> RustError {
        let msg = alloc::format!("{what}: `{}`", self.show_ty(ty));
        RustError::new(Phase::Sema, Span::DUMMY, msg)
    }

    pub(crate) fn show_ty(&self, ty: Ty) -> String {
        self.tys.show(ty, &|n| self.name_of(n))
    }

    pub(super) fn name_of(&self, name: Name) -> String {
        match name {
            Name::Int(k) => self.types.type_name(int_type(k)),
            Name::Adt(AdtId::Plain(id)) => self.types.type_name(id),
            Name::Adt(AdtId::Generic(g)) => self.generic_types[g.0 as usize].name.clone(),
            Name::Trait(ASYNC_FN_MUT) => String::from("AsyncFnMut"),
            Name::Trait(ASYNC_FN_ONCE) => String::from("AsyncFnOnce"),
            Name::Trait(t) => self.traits[t.0 as usize].decl.name.clone(),
            Name::Fn(d) => {
                let sig = self.defs.known_info(d).map(|info| &info.sig);
                let sig = sig.map_or_else(String::new, |sig| {
                    let params: Vec<String> = sig.params.iter().map(|&p| self.show_ty(p)).collect();
                    let ret = (sig.ret != self.tys.unit).then(|| self.show_ty(sig.ret));
                    sig.call.show(params.join(", "), ret)
                });
                alloc::format!("{sig} {{{}", self.item_name(self.def(d)).0)
            }
            Name::Unnamed(id) => self.unnamed_name(id),
            Name::Opaque(d, i) => {
                let info = self.defs.known_info(d);
                info.map_or_else(
                    || String::from("impl _"),
                    |info| self.show_opaque(&info.opaques[i as usize]),
                )
            }
            Name::Var(_) => String::from("_"),
        }
    }

    /// What makes the closure or coroutine `id`.
    pub(crate) fn kind_of_unnamed(&self, id: u32) -> &'static str {
        match self.defs.unnamed[id as usize].kind {
            UnnamedKind::AsyncFn(_) => "async fn body",
            UnnamedKind::Closure => "closure",
            UnnamedKind::AsyncClosure => "async closure",
            UnnamedKind::AsyncBlock => "async block",
            UnnamedKind::GenBlock => "gen block",
            UnnamedKind::AsyncBody { .. } => "async closure body",
        }
    }

    /// The name of the type of a closure or a coroutine: what it is, and where.
    pub(crate) fn unnamed_name(&self, id: u32) -> String {
        let Unnamed { kind, span, .. } = self.defs.unnamed[id as usize];
        if let UnnamedKind::AsyncFn(Some(def)) = kind {
            return alloc::format!("{{async fn body of {}()}}", self.item_name(self.def(def)).0);
        }
        let what = self.kind_of_unnamed(id);
        let place = self.sources.place(span).unwrap_or_default();
        let name = place.rsplit(['/', '\\']).next().unwrap_or_default();
        alloc::format!("{{{what}@{name}}}")
    }

    /// The `impl Trait` type with these bounds.
    pub(super) fn show_opaque(&self, bounds: &[Pred]) -> String {
        let sized = self.defs.lang.as_ref().and_then(|l| l.sized);
        let of_itself = |ty: Ty| matches!(self.tys.kind(ty), TyKind::Opaque(..));
        let mut shown: Vec<String> = Vec::new();
        let mut is_sized = false;
        for p in bounds {
            match p {
                // It is one of the trait before it.
                Pred::Proj(of, ty)
                    if let TyKind::Proj(_, name, args) = self.tys.kind(*of)
                        && args[0].ty().is_some_and(of_itself)
                        && let Some(last) = shown.last_mut() =>
                {
                    let end = if last.ends_with('>') {
                        last.pop().map(|_| ", ")
                    } else {
                        Some("<")
                    };
                    *last += end.unwrap_or_default();
                    *last += &alloc::format!("{} = {}>", self.tys.name(*name), self.show_ty(*ty));
                }
                Pred::Trait(t) if Some(t.trait_id) == sized => is_sized = true,
                Pred::Trait(t) if of_itself(t.self_ty()) => shown.push(self.show_trait(t)),
                Pred::Fn(f) if of_itself(f.callee) => {
                    let params: Vec<String> = f.params.iter().map(|&p| self.show_ty(p)).collect();
                    let ret = match f.ret == self.tys.unit {
                        true => String::new(),
                        false => alloc::format!(" -> {}", self.show_ty(f.ret)),
                    };
                    shown.push(alloc::format!(
                        "{}({}){ret}",
                        f.family.trait_name(f.kind),
                        params.join(", ")
                    ));
                }
                _ => {}
            }
        }
        if !is_sized {
            shown.push(String::from("?Sized"));
        } else if shown.is_empty() {
            shown.push(String::from("Sized"));
        }
        alloc::format!("impl {}", shown.join(" + "))
    }
}

/// An item with generic parameters, as messages name it.
#[derive(Clone, Copy)]
pub(super) struct Generic<'a> {
    pub kind: &'static str,
    pub name: &'a str,
}

/// The arguments that a path gives. Those of a collection can leave out its allocator.
#[derive(Clone, Copy)]
pub(super) struct Given<'a> {
    pub lifetimes: &'a [Lifetime],
    pub args: &'a [GenericArg],
    /// The place of the name before them.
    pub at: Span,
}

impl<'a> Given<'a> {
    pub fn new(args: &'a GenericArgs, at: Span) -> Self {
        Self {
            lifetimes: args.lifetimes(),
            args,
            at,
        }
    }
}

/// An associated type that the principal trait of an object has.
struct Fixed {
    name: Symbol,
    ty: Ty,
    lts: Vec<Lt>,
}

/// An item whose generic parameters can have defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Defaulted {
    Type(GenericTypeId),
    Trait(TraitId),
}

/// The declared parameters of an item.
#[derive(Clone, Copy)]
pub(super) struct Declared<'a> {
    /// The item, or for an associated type its trait.
    pub item: Defaulted,
    pub generics: &'a GenericParams,
    pub clause: &'a [WherePredicate],
    /// The module of the item.
    pub mod_id: usize,
    /// The lifetimes of the trait around an associated type, with those that it has here.
    pub outer: &'a [(&'a LifetimeName, Found)],
}

impl Generic<'_> {
    /// The error for `given` arguments where at least `least` and at most `most` are possible.
    pub fn wrong_count(self, least: usize, most: usize, given: usize) -> Option<String> {
        let Self { kind, name } = self;
        let (bound, quantifier) = match given {
            0 if least > 0 => return Some(alloc::format!("missing generics for {kind} `{name}`")),
            n if n > most => (most, "at most "),
            n if n < least => (least, "at least "),
            _ => return None,
        };
        let quantifier = if least == most { "" } else { quantifier };
        Some(self.wrong_number("generic", quantifier, bound, given))
    }

    /// The error for `given` arguments of the kind `what` instead of `count`.
    pub fn wrong_number(self, what: &str, quantifier: &str, count: usize, given: usize) -> String {
        let kind = self.kind;
        let arguments = |n: usize| match n {
            1 => alloc::format!("1 {what} argument"),
            n => alloc::format!("{n} {what} arguments"),
        };
        let was = if given == 1 { "was" } else { "were" };
        alloc::format!(
            "{kind} takes {quantifier}{} but {} {was} supplied",
            arguments(count),
            arguments(given)
        )
    }
}

pub(super) const MISPLACED_HOLE: &str =
    "in expressions, `_` can only be used on the left-hand side of an assignment";

/// The places of parameters and of a result.
const OF_POINTER: [&str; 2] = ["`fn` pointer parameters", "`fn` pointer return types"];
const OF_BOUND: [&str; 2] = [
    "the parameters of `Fn` trait bounds",
    "the return type of `Fn` trait bounds",
];

/// The error if there are arguments for `what`, which takes none.
pub(super) fn refuse_args(args: &GenericArgs, what: &str) -> Res<()> {
    let (kind, span) = match (args.lifetimes(), args.first()) {
        ([first, ..], _) => ("lifetime", first.span),
        ([], Some(first @ GenericArg::Type(_))) => ("type", first.span()),
        ([], Some(first @ GenericArg::Const(_))) => ("const", first.span()),
        ([], None) => return Ok(()),
    };
    let message = alloc::format!("{kind} arguments are not allowed on {what}");
    Err(RustError::new(Phase::Sema, span, message))
}

impl<'a> Lower<'a> {
    pub fn new(sema: &'a mut Sema, scope: &Rc<Scope>) -> Self {
        Self {
            sema,
            scope: Rc::clone(scope),
            holes: None,
            opaque_of: Err(NotAllowed::Here),
            opaques: Vec::new(),
            allocators: Vec::new(),
            in_expr: false,
            notes: None,
        }
    }

    fn err<T>(&self, span: Span, msg: String) -> Res<T> {
        Err(RustError::new(Phase::Sema, span, msg))
    }

    pub fn self_ty(&self, span: Span) -> Res<Ty> {
        match self.scope.self_ty {
            Some(_) if self.scope.default_of.is_some() && self.scope.self_trait.is_none() => {
                let message = "generic parameters cannot use `Self` in their defaults";
                self.err(span, String::from(message))
            }
            Some(t) if self.scope.barred.is_some() && self.sema.tys.has(t, HAS_PARAM) => {
                let message = "generic `Self` types are currently not permitted in anonymous \
                               constants";
                self.err(span, String::from(message))
            }
            Some(t) => Ok(t),
            None => self.err(span, String::from("`Self` is not defined here")),
        }
    }

    /// The parameter `name` of the scope.
    pub fn find_param(&mut self, name: &str, span: Span) -> Res<Option<Arg>> {
        if self.scope.generics.params.is_empty() {
            return Ok(None);
        }
        let name = self.sema.tys.symbol(name);
        let Some(i) = self.scope.find_param(name) else {
            return Ok(None);
        };
        if let Some(why) = self.scope.bar(i) {
            return self.err(span, String::from(why));
        }
        let param = &self.scope.generics.params[i];
        Ok(Some(param.as_arg(i as u32, &mut self.sema.tys)))
    }

    pub fn param(&mut self, name: &str, span: Span) -> Res<Ty> {
        match self.find_param(name, span)? {
            Some(Arg::Ty(t)) => Ok(t),
            _ => self.err(span, alloc::format!("unknown type parameter `{name}`")),
        }
    }

    pub fn ty(&mut self, te: &TypeExpr) -> Res<Ty> {
        let kind = match &te.kind {
            TypeExprKind::Never => TyKind::Never,
            TypeExprKind::Infer => match &mut self.holes {
                Some(infer) => return Ok(infer.fresh(&mut self.sema.tys)),
                None => {
                    let msg = "`_` is not allowed within types on item signatures";
                    return self.err(te.span, String::from(msg));
                }
            },
            TypeExprKind::Tuple(ts) => TyKind::Tuple(self.list(ts)?.into()),
            TypeExprKind::Slice(t) => TyKind::Slice(self.ty(t)?),
            TypeExprKind::Array(t, len) => TyKind::Array(self.ty(t)?, self.konst(len, TY_USIZE)?),
            TypeExprKind::Ptr { mutable, inner } => TyKind::Ptr(*mutable, self.ty(inner)?),
            TypeExprKind::Ref {
                lifetime,
                mutable,
                inner,
            } => {
                let outside = self.enter_reference(lifetime.as_deref(), te.span);
                let inner = self.ty(inner)?;
                self.restore(outside);
                TyKind::Ref(*mutable, inner)
            }
            TypeExprKind::FnPtr(f) => self.with_notes(|s, mark| {
                s.enter_binder(&f.binder);
                let types = (&f.params[..], f.ret.as_deref());
                let (params, ret) = s.signature(types, OF_POINTER)?;
                if let Some(te) = &f.ret {
                    s.check_result((&params, mark), (ret, None, te.span), &[])?;
                }
                s.leave_binder();
                let parts: Vec<Ty> = params.iter().chain([&ret]).copied().collect();
                let binds = s.sema.binds(0, &parts, &s.noted_copy(mark))?;
                let call = f.call;
                Ok(TyKind::FnPtr(Rc::new(FnPtrTy {
                    params,
                    ret,
                    call,
                    binds,
                })))
            })?,
            TypeExprKind::Impl(bounds) => return self.opaque(te.span, bounds),
            TypeExprKind::Dyn { bounds, is_bare } => {
                if *is_bare {
                    self.check_bare_object(bounds, te.span)?;
                }
                self.with_notes(|s, mark| s.dyn_ty(bounds, te.span, mark))?
            }
            TypeExprKind::Qualified(q) => {
                let Some(path) = &q.trait_path else {
                    return self.assoc_ty(&q.self_ty, &q.assoc, &q.args, te.span);
                };
                let mark = self.mark();
                let in_expr = core::mem::take(&mut self.in_expr);
                let trait_id = self.trait_id(path, te.span)?;
                let outside = self.enter_self(trait_id, &q.trait_args);
                let self_ty = self.without_impls("paths", |s| s.ty(&q.self_ty))?;
                self.restore(outside);
                let self_lts = self.noted(mark);
                self.check_notation(trait_id, te.span)?;
                let at = (self.sema.sources).trait_after(q.self_ty.span, te.span, path.len());
                let given = Given::new(&q.trait_args, at);
                let of = (self_ty, &self_lts[..]);
                let args = self.without_impls("paths", |s| s.trait_args(trait_id, of, given))?;
                if !self.sema.declares_assoc_type(trait_id, &q.assoc) {
                    let (name, path) = (&q.assoc, names::path(path));
                    let msg = "cannot find associated type";
                    return self.err(te.span, alloc::format!("{msg} `{name}` in trait `{path}`"));
                }
                let tr = TraitRef { trait_id, args };
                self.in_expr = in_expr;
                return self.projection(&tr, &q.assoc, &q.args, te.span);
            }
            TypeExprKind::Path { segs, args } => return self.path(segs, args, te.span),
        };
        Ok(self.sema.tys.mk(kind))
    }

    pub fn list(&mut self, ts: &[TypeExpr]) -> Res<Vec<Ty>> {
        ts.iter().map(|t| self.ty(t)).collect()
    }

    fn ret(&mut self, te: Option<&TypeExpr>) -> Res<Ty> {
        te.map_or(Ok(self.sema.tys.unit), |t| self.ty(t))
    }

    /// The parameters and the result of a function type or bound, whose places have these names.
    fn signature(
        &mut self,
        (params, ret): (&[TypeExpr], Option<&TypeExpr>),
        [of_params, of_ret]: [&'static str; 2],
    ) -> Res<(Vec<Ty>, Ty)> {
        let outer = self.begin_params();
        let params = self.without_impls(of_params, |s| s.list(params))?;
        self.begin_output();
        let ret = self.without_impls(of_ret, |s| s.ret(ret))?;
        self.end_signature(outer);
        Ok((params, ret))
    }

    /// Reports the lifetimes of the binder that the result of a function names and its parameters
    /// `inputs` do not determine. Theirs are noted from `mark` on, and then those of the result,
    /// which is an associated type of that name if it has one. The callee determines `others`.
    fn check_result(
        &mut self,
        (inputs, mark): (&[Ty], usize),
        (output, name, span): (Ty, Option<&str>, Span),
        others: &[u32],
    ) -> Res<()> {
        if !self.names_bound() {
            return Ok(());
        }
        let list = self.noted_copy(mark);
        let mut first = 0;
        for ty in inputs {
            first += self.sema.places(*ty)?.positions.len();
        }
        let (of_inputs, of_output) = list.split_at(first);
        let mut fixed = self.sema.named(inputs, of_inputs, true)?;
        fixed.extend_from_slice(others);
        let named = self.sema.named(&[output], of_output, false)?;
        self.not_determined((&named, &fixed), name, span);
        Ok(())
    }

    /// The same for the associated type `a` of the trait `of`, which is `ty`. `proj` is the
    /// projection to it with the lifetimes among its own arguments.
    fn check_assoc(
        &mut self,
        (of, of_lts): (&TraitRef, &[Lt]),
        proj: Option<(Ty, &[Lt])>,
        (ty, lts): (Ty, &[Lt]),
        a: &AssocConstraint,
    ) -> Res<()> {
        if !self.names_bound() {
            return Ok(());
        }
        let mut fixed = self.sema.named_by_trait(of, of_lts)?;
        if let Some((proj, lts)) = proj {
            fixed.extend(self.sema.named_by_projection((of, proj), lts)?);
        }
        let named = self.sema.named(&[ty], lts, false)?;
        self.not_determined((&named, &fixed), Some(&a.name), a.span);
        Ok(())
    }

    /// What the supertraits say of the bound `of`, with the lifetimes if they are noted.
    fn super_bounds(&mut self, (tr, lts): &(TraitRef, Vec<Lt>)) -> Res<Vec<(Pred, Vec<Lt>)>> {
        if self.has_notes() {
            return self.sema.super_bounds(tr, lts, self.bound_count());
        }
        let supers = self.sema.trait_info(tr.trait_id)?.supers.clone();
        let of = |p: &Pred| (p.subst(&mut self.sema.tys, &tr.args), Vec::new());
        Ok(supers.iter().map(of).collect())
    }

    /// The same for what the supertraits of the trait of an object type say.
    fn check_supertraits(&mut self, of: &(TraitRef, Vec<Lt>), span: Span) -> Res<()> {
        let count = self.bound_count();
        if count == 0 {
            return Ok(());
        }
        let mut found = alloc::vec![of.clone()];
        let mut next = 0;
        while let Some((tr, lts)) = found.get(next).filter(|_| next < MAX_SUPERTRAITS).cloned() {
            next += 1;
            for (pred, lts) in self.super_bounds(&(tr, lts))? {
                let (mut named, fixed, name) = match pred {
                    Pred::Trait(tr) => {
                        let of = (tr, lts);
                        if !found.contains(&of) {
                            found.push(of);
                        }
                        continue;
                    }
                    Pred::Proj(p, ty) => {
                        let TyKind::Proj(trait_id, name, args) = self.sema.tys.kind(p).clone()
                        else {
                            continue;
                        };
                        let (own, of_type) = lts.split_at(self.sema.places(p)?.positions.len());
                        let fixed = self
                            .sema
                            .named_by_trait(&TraitRef { trait_id, args }, own)?;
                        (self.sema.named(&[ty], of_type, false)?, fixed, name)
                    }
                    Pred::Fn(f) => {
                        let mut first = self.sema.places(f.callee)?.positions.len();
                        let start = first;
                        for ty in &f.params {
                            first += self.sema.places(*ty)?.positions.len();
                        }
                        let fixed = self.sema.named(&f.params, &lts[start..first], true)?;
                        let named = self.sema.named(&[f.ret], &lts[first..], false)?;
                        (named, fixed, self.sema.tys.symbol("Output"))
                    }
                };
                named.retain(|i| (*i as usize) < count);
                let name = String::from(self.sema.tys.name(name));
                self.not_determined((&named, &fixed), Some(&name), span);
            }
        }
        Ok(())
    }

    /// The type of the next `impl Trait` in the item.
    fn opaque(&mut self, span: Span, bounds: &[Bound]) -> Res<Ty> {
        let def = match self.opaque_of {
            Ok(def) => def,
            Err(NotAllowed::Here) => {
                return self.err(span, String::from("`impl Trait` is not allowed here"));
            }
            Err(NotAllowed::In(place)) => {
                let message = alloc::format!("`impl Trait` is not allowed in {place}");
                return self.err(span, message);
            }
        };
        self.no_nested_impl(bounds)?;
        let index = self.opaques.len();
        self.opaques.push(Rc::new([]));
        let args = self.scope.generics.identity(&mut self.sema.tys);
        let kind = TyKind::Opaque(def, index as u32, args.into());
        let ty = self.sema.tys.mk(kind);
        let inside = self.begin_opaque(def, bounds)?;
        if let Err(error) = self.captures(bounds, span)
            && let Some(notes) = &mut self.notes
        {
            notes.errors.push(error);
        }
        let mut out = Vec::new();
        let is_sized = self.sema.is_sized_by_default(bounds, self.scope.mod_id);
        if is_sized {
            self.sized((ty, &inside.own), Span::DUMMY, &mut out);
        }
        let others = bounds.iter().filter(|b| !matches!(b, Bound::Captures(..)));
        let outside = self.enter_bounds();
        self.bounds((ty, &inside.own), others, &mut out)?;
        self.restore(outside);
        self.opaques[index] = out.into();
        self.end_opaque(index, inside, span);
        Ok(ty)
    }

    /// Reports an `impl Trait` type among the arguments of the traits in the bounds of another.
    pub fn no_nested_impl(&self, bounds: &[Bound]) -> Res<()> {
        match bounds.iter().find_map(Bound::nested_impl) {
            Some(span) => self.err(span, String::from("nested `impl Trait` is not allowed")),
            None => Ok(()),
        }
    }

    /// Reports `use<..>` in the bounds of an `impl Trait` type of a parameter.
    pub fn no_captures(&self, bounds: &[Bound]) -> Res<()> {
        let mut found = bounds.iter().filter_map(|b| match b {
            Bound::Captures(_, span) => Some(*span),
            _ => None,
        });
        found.next().map_or(Ok(()), |span| {
            let what = "precise capturing syntax not allowed in argument-position `impl Trait`";
            self.err(span, alloc::format!("`use<...>` {what}"))
        })
    }

    /// Runs `f` for types in `place`, which cannot be `impl Trait` types.
    fn without_impls<R>(&mut self, place: &'static str, f: impl FnOnce(&mut Self) -> R) -> R {
        let outside = core::mem::replace(&mut self.opaque_of, Err(NotAllowed::In(place)));
        let out = f(self);
        self.opaque_of = outside;
        out
    }

    /// The type of trait objects with these bounds.
    fn dyn_ty(&mut self, bounds: &[Bound], span: Span, mark: usize) -> Res<TyKind> {
        let (mut principal, mut autos) = (None, Vec::new());
        for bound in bounds {
            let at = match bound {
                Bound::Fn(f) => f.span,
                Bound::Trait(t) => {
                    let id = self.trait_id(&t.path, t.span)?;
                    if self.sema.traits[id.0 as usize].decl.is_auto {
                        autos.push(id);
                        continue;
                    }
                    t.span
                }
                Bound::Relaxed(_) => {
                    let msg = "`?Trait` is not permitted in trait object types";
                    return self.err(span, String::from(msg));
                }
                Bound::Outlives(_) => continue,
                Bound::Captures(..) => {
                    let msg = "`use<...>` precise capturing syntax not allowed in `dyn` trait \
                               object bounds";
                    return self.err(span, String::from(msg));
                }
            };
            if principal.replace(bound).is_some() {
                let msg = "only auto traits can be used as additional traits in a trait object";
                return self.err(at, String::from(msg));
            }
        }
        let inside = self.enter_object();
        let (principal, mut assocs) = match principal {
            Some(Bound::Fn(fb)) => {
                let (family, kind) = self.fn_trait(fb)?;
                if family == Family::Async {
                    let name = family.trait_name(kind);
                    let msg = alloc::format!("the trait `{name}` is not dyn compatible");
                    return self.err(fb.span, msg);
                }
                self.bind(&fb.binder);
                let types = (&fb.params[..], fb.ret.as_deref());
                let (params, ret) = self.signature(types, OF_BOUND)?;
                if let Some(te) = &fb.ret {
                    let output = (ret, Some("Output"), te.span);
                    self.check_result((&params, mark), output, &[])?;
                }
                (Principal::Fn(kind, params, ret), Vec::new())
            }
            Some(Bound::Trait(t)) => {
                self.bind(&t.binder);
                self.principal(t)?
            }
            _ => (Principal::None, Vec::new()),
        };
        let tys = &self.sema.tys;
        assocs.sort_by(|a, b| tys.name(a.name).cmp(tys.name(b.name)));
        assocs.iter().for_each(|a| self.note(&a.lts));
        self.leave_object(inside, bounds, &principal, span)?;
        let assocs = assocs.into_iter().map(|a| (a.name, a.ty)).collect();
        autos.sort_unstable_by_key(|t| t.0);
        autos.dedup();
        let own = self.sema.own_lifetimes(&principal);
        let binds = OwnLifetimes::default();
        let mut object = DynTy {
            principal,
            assocs,
            autos,
            binds,
        };
        let lts = self.noted_copy(mark);
        object.binds = self.sema.binds(own, &object.parts(), &lts)?;
        Ok(TyKind::Dyn(Rc::new(object)))
    }

    /// The principal trait of a trait object, and the associated types that it fixes.
    fn principal(&mut self, t: &TraitBound) -> Res<(Principal, Vec<Fixed>)> {
        let tid = self.trait_id(&t.path, t.span)?;
        self.check_notation(tid, t.span)?;
        // The arguments cannot mention `Self`, for which the object has no name.
        let error = self.sema.tys.error;
        let mark = self.mark();
        let args = self.trait_args(tid, (error, &[]), self.given(t));
        let args = args.map_err(|e| e.or_at(t.span))?;
        let mut assocs = Vec::new();
        let trait_id = tid;
        let of = (TraitRef { trait_id, args }, self.noted_copy(mark));
        for a in &t.assocs {
            let AssocConstraintKind::Is(te) = &a.kind else {
                let msg = "associated type bounds are not allowed in `dyn` types";
                return self.err(a.span, String::from(msg));
            };
            let name = self.sema.tys.symbol(&a.name);
            if assocs.iter().any(|other: &Fixed| other.name == name) {
                let of = &self.sema.traits[tid.0 as usize].decl.name;
                let message = alloc::format!(
                    "the value of the associated type `{}` in trait `{of}` is already specified",
                    a.name
                );
                return self.err(a.span, message);
            }
            let first = self.mark();
            let ty = self.ty(te)?;
            let lts = self.noted(first);
            let found = self.declaring((&of.0, &of.1), &a.name)?;
            if found.is_empty() {
                let of = &self.sema.traits[tid.0 as usize].decl.name;
                let message = alloc::format!("associated type `{}` not found for `{of}`", a.name);
                return self.err(a.span, message);
            }
            if let Some((tr, own)) = found.first() {
                self.check_assoc((tr, own), None, (ty, &lts), a)?;
                let (generics, _) = self.sema.assoc_scope(tr.trait_id, name)?;
                if !generics.is_empty() || !generics.lifetimes.is_empty() {
                    let name = &self.sema.traits[tid.0 as usize].decl.name;
                    let message = alloc::format!("the trait `{name}` is not dyn compatible");
                    return self.err(t.span, message);
                }
            }
            assocs.push(Fixed { name, ty, lts });
        }
        self.check_supertraits(&of, t.span)?;
        for (pred, mut lts) in self.super_bounds(&of)? {
            let Pred::Proj(proj, ty) = pred else {
                continue;
            };
            let TyKind::Proj(_, name, _) = *self.sema.tys.kind(proj) else {
                continue;
            };
            // The object has no name for `Self`, so another bound has to tell the type.
            let is_told = !self.sema.tys.has(ty, HAS_ERROR);
            if is_told && !assocs.iter().any(|a| a.name == name) {
                if !lts.is_empty() {
                    lts.drain(..self.sema.places(proj)?.positions.len());
                }
                assocs.push(Fixed { name, ty, lts });
            }
        }
        let args = of.0.args;
        Ok((Principal::Trait(tid, args[1..].to_vec()), assocs))
    }

    pub fn trait_id(&mut self, path: &[String], span: Span) -> Res<TraitId> {
        let shown = || names::path(path);
        if let [name] = path
            && let Some(param) = self.find_param(name, span)?
        {
            let kind = match param {
                Arg::Ty(_) => "type",
                _ => "const",
            };
            let message = alloc::format!("expected trait, found {kind} parameter `{}`", shown());
            return self.err(span, message);
        }
        match self.sema.meaning(path, self.scope.mod_id, span)? {
            Some(TypeName::Trait(t)) => Ok(t),
            Some(other) => {
                let kind = other.kind(self.sema);
                self.err(
                    span,
                    alloc::format!("expected trait, found {kind} `{}`", shown()),
                )
            }
            None => {
                let message = alloc::format!("cannot find trait `{}` in this scope", shown());
                Err(self.with_type_hint(RustError::new(Phase::Sema, span, message), path))
            }
        }
    }

    /// Adds to `error`, that `path` is not found, what could be meant if that is a plain name.
    fn with_type_hint(&self, error: RustError, path: &[String]) -> RustError {
        let [name] = path else {
            return error;
        };
        if let Some(own) = type_for(name).filter(|_| !self.in_expr) {
            let help = alloc::format!("perhaps you intended to use this type: `{own}`");
            return error.with_note(Span::DUMMY, help);
        }
        let is_type: fn(TypeName) -> bool =
            |to| !matches!(to, TypeName::Module(_) | TypeName::Trait(_));
        // Before `::`, a path can name a module or a trait, too.
        let fits = if self.in_expr { |_| true } else { is_type };
        let from = self.scope.mod_id;
        (self.sema).with_hint::<TypeName>(error, name, from, (fits, Vec::new()))
    }

    /// The arguments that the bound writes.
    pub(super) fn given<'t>(&self, b: &'t TraitBound) -> Given<'t> {
        let last = b.path.len().saturating_sub(1);
        Given::new(&b.args, self.sema.sources.segment(b.span, last))
    }

    /// The arguments of the trait `tid` for `self_ty`, with defaults for those that `given` omits.
    pub(super) fn trait_args(
        &mut self,
        tid: TraitId,
        (self_ty, lts): (Ty, &[Lt]),
        given: Given<'_>,
    ) -> Res<Args> {
        let decl = Rc::clone(&self.sema.traits[tid.0 as usize].decl);
        let of = Generic {
            kind: "trait",
            name: &decl.name,
        };
        let params = Declared {
            item: Defaulted::Trait(tid),
            generics: &decl.generics,
            clause: &decl.where_clause,
            mod_id: self.sema.traits[tid.0 as usize].mod_id,
            outer: &[],
        };
        self.note(lts);
        let parents = (alloc::vec![Arg::Ty(self_ty)], alloc::vec![lts.to_vec()]);
        Ok(self.args((of, params), given, parents)?.into())
    }

    /// Completes `args`, those of what encloses the item, with `given` for its parameters
    /// `params`. An omitted argument is the default or a variable.
    pub(super) fn args(
        &mut self,
        (of, declared): (Generic<'_>, Declared<'_>),
        written: Given<'_>,
        (mut args, mut lts): (Vec<Arg>, Vec<Vec<Lt>>),
    ) -> Res<Vec<Arg>> {
        let (params, given) = (&declared.generics.params, written.args);
        let lifetimes = self.lifetime_args(of, &declared.generics.lifetimes, written);
        let all_open = core::mem::take(&mut self.in_expr) && given.is_empty();
        if !all_open {
            let least = params.iter().filter(|p| !p.has_default()).count();
            if let Some(message) = of.wrong_count(least, params.len(), given.len()) {
                let sources = &self.sema.sources;
                let at = given.first().map(|a| sources.name_of_args(a.span()));
                return self.err(at.unwrap_or(Span::DUMMY), message);
            }
        }
        for (i, gp) in params.iter().enumerate() {
            let mark = self.mark();
            let arg = match (gp, given.get(i)) {
                (GenericParam::Type(_), None) if all_open => Arg::Ty(self.hole()?),
                (GenericParam::Const(_), None) if all_open => Arg::Const(self.const_hole()?),
                (GenericParam::Type(p), Some(GenericArg::Type(te))) => {
                    self.needs_feature(p.unstable.as_deref(), declared.mod_id, te.span)?;
                    let outside = self.enter_argument(p, declared, &lifetimes);
                    let ty = self.ty(te)?;
                    self.restore(outside);
                    Arg::Ty(ty)
                }
                (GenericParam::Const(p), Some(ga)) => {
                    let ty = self.const_param_ty(p, declared.mod_id)?;
                    Arg::Const(self.const_arg(ga, ty)?)
                }
                (GenericParam::Type(p), _) if let Some(te) = &p.default => {
                    let default = self.default((i, p, te), declared)?;
                    self.note_default(&default, (&args, &lifetimes, &lts))?;
                    Arg::Ty(self.sema.tys.subst(default.ty, &args))
                }
                (GenericParam::Const(p), None) if let Some(e) = &p.default => {
                    let c = self.default_const((i, p, e), declared)?;
                    let c: Args = self.sema.tys.subst_args(&[Arg::Const(c)], &args);
                    c[0]
                }
                (GenericParam::Type(_), _) => Arg::Ty(self.hole()?),
                (GenericParam::Const(_), None) => Arg::Const(self.const_hole()?),
            };
            args.push(arg);
            lts.push(self.noted_copy(mark));
        }
        // Messages leave out an argument that is the default, also if the source has it.
        for (i, gp) in params.iter().enumerate().take(given.len()) {
            let _ = match gp {
                GenericParam::Type(p) if let Some(te) = &p.default => {
                    self.default((i, p, te), declared).map(|_| ())
                }
                GenericParam::Const(p) if let Some(e) = &p.default => {
                    self.default_const((i, p, e), declared).map(|_| ())
                }
                _ => Ok(()),
            };
        }
        Ok(args)
    }

    /// The default `e` of the const parameter `p`, which has the index `i` in `declared`.
    fn default_const(
        &mut self,
        (i, p, e): (usize, &ConstGenericParam, &Expr),
        declared: Declared<'_>,
    ) -> Res<Const> {
        let key = match declared.item {
            Defaulted::Type(gid) => Some((AdtId::Generic(gid), i)),
            Defaulted::Trait(_) => None,
        };
        if let Some(Arg::Const(known)) = key.and_then(|k| self.sema.tys.defaults.get(&k)) {
            return Ok(*known);
        }
        let ty = self.const_param_ty(p, declared.mod_id)?;
        let scope = self.sema.scope_of_defaults(declared.item)?;
        let c = self.of_param((&p.name, p.span), |s| {
            Lower::new(s.sema, &scope).konst(e, ty)
        })?;
        if let Some(key) = key {
            self.sema.tys.defaults.insert(key, Arg::Const(c));
        }
        Ok(c)
    }

    /// Checks that code at `span` can use what the module `owner` marks with `feature`.
    fn needs_feature(&self, feature: Option<&str>, owner: usize, span: Span) -> Res<()> {
        let krate = self.sema.crate_of(self.scope.mod_id);
        let is_missing = |f: &&str| {
            !krate.can_use(f, self.sema.crate_of(owner))
                && !span.allows_unstable()
                && self.sema.sources.origin(span) != Origin::Library
        };
        match feature.filter(is_missing) {
            Some(feature) => self.err(span, unstable::use_of(feature)),
            None => Ok(()),
        }
    }

    fn hole(&mut self) -> Res<Ty> {
        match &mut self.holes {
            Some(infer) => Ok(infer.fresh(&mut self.sema.tys)),
            None => self.missing_generics(),
        }
    }

    fn const_hole(&mut self) -> Res<Const> {
        match &mut self.holes {
            Some(infer) => Ok(infer.fresh_const()),
            None => self.missing_generics(),
        }
    }

    fn missing_generics<T>(&self) -> Res<T> {
        let msg = String::from("missing generics");
        self.err(Span::DUMMY, msg)
    }

    pub fn const_arg(&mut self, ga: &GenericArg, ty: TypeId) -> Res<Const> {
        match ga {
            GenericArg::Const(e) => self.konst(e, ty),
            GenericArg::Type(te) => self.const_of_type(te, ty),
        }
    }

    /// The default `e` of the const parameter `p`.
    pub fn const_default(&mut self, p: &ConstGenericParam, e: &Expr) -> Res<Const> {
        let ty = self.const_param_ty(p, self.scope.mod_id)?;
        self.konst(e, ty)
    }

    /// The type of a parameter that is declared in the module `mod_id`. It depends on no others
    /// (Reference, `items.generics.const.allowed-types`).
    fn const_param_ty(&mut self, p: &ConstGenericParam, mod_id: usize) -> Res<TypeId> {
        let scope = Rc::new(Scope {
            mod_id,
            ..Scope::default()
        });
        let ty = self.of_param((&p.name, p.span), |s| Lower::new(s.sema, &scope).ty(&p.ty))?;
        self.sema.type_id_of(ty)
    }

    /// Runs `lower` on a part of the declaration of a generic parameter, which cannot need itself.
    pub(super) fn of_param<T>(
        &mut self,
        (name, at): (&str, Span),
        lower: impl FnOnce(&mut Self) -> Res<T>,
    ) -> Res<T> {
        if self.sema.defs.open_params.contains(&at) {
            let message = alloc::format!("cycle detected when computing type of `{name}`");
            return self.err(at, message);
        }
        self.sema.defs.open_params.push(at);
        let result = lower(self);
        self.sema.defs.open_params.pop();
        result
    }

    /// A constant argument that reads like a type: `_` or a path.
    fn const_of_type(&mut self, te: &TypeExpr, ty: TypeId) -> Res<Const> {
        match (&te.kind, &mut self.holes) {
            (TypeExprKind::Infer, Some(infer)) => Ok(infer.fresh_const()),
            (TypeExprKind::Path { segs, .. }, _) => {
                // What can be a type is one.
                let is_type = match &segs[..] {
                    [name] => {
                        let mod_id = self.scope.mod_id;
                        matches!(self.find_param(name, te.span)?, Some(Arg::Ty(_)))
                            || self.sema.name_if_usable::<TypeName>(segs, mod_id).is_some()
                    }
                    _ => self.ty(te).map(|_| true)?,
                };
                if is_type {
                    let message = "type provided when a constant was expected";
                    return self.err(te.span, String::from(message));
                }
                let kind = ExprKind::Path {
                    segs: segs.clone(),
                    args: crate::rust::ast::PathArgs::EMPTY,
                };
                self.konst(
                    &Expr {
                        kind,
                        span: te.span,
                    },
                    ty,
                )
            }
            _ => self.err(te.span, String::from("expected a constant")),
        }
    }

    /// Checks that the const parameter `c` has the type `ty`.
    fn is_const_of(&mut self, c: Const, ty: TypeId, span: Span) -> Res<()> {
        let Const::Param(i, name) = c else {
            return Ok(());
        };
        let declared = self.scope.generics.params.get(i as usize);
        let Some(own) = declared.and_then(Param::const_ty) else {
            return Ok(());
        };
        if self.sema.type_id_of(own)? == ty {
            return Ok(());
        }
        let ty = self.sema.ty_of(ty);
        let (name, ty) = (self.sema.tys.name(name), self.sema.show_ty(ty));
        self.err(
            span,
            alloc::format!("the constant `{name}` is not of type `{ty}`"),
        )
    }

    pub fn konst(&mut self, e: &Expr, ty: TypeId) -> Res<Const> {
        match &e.kind {
            ExprKind::Path { segs, .. } if segs.len() == 1 => {
                if let Some(Arg::Const(c)) = self.find_param(&segs[0], e.span)? {
                    self.is_const_of(c, ty, e.span)?;
                    return Ok(c);
                }
                if let (true, Some(infer)) = (segs[0] == "_", &mut self.holes) {
                    return Ok(infer.fresh_const());
                }
            }
            ExprKind::Block {
                is_unsafe: false,
                label: None,
                block,
                ..
            } if block.stmts.is_empty() && block.items.is_none() => {
                if let Some(tail) = &block.tail {
                    if matches!(&tail.kind, ExprKind::Path { segs, .. } if segs[..] == ["_"]) {
                        return self.err(tail.span, String::from(MISPLACED_HOLE));
                    }
                    return self.konst(tail, ty);
                }
            }
            _ => {}
        }
        let mut scope = Rc::clone(&self.scope);
        let krate = self.sema.crate_of(scope.mod_id);
        let is_free = krate.features.contains("generic_const_exprs");
        if !scope.generics.params.is_empty() && !is_free {
            let barred = Some("generic parameters may not be used in const operations");
            Rc::make_mut(&mut scope).barred = barred;
        }
        let c = self.sema.type_const(e, ty, &scope)?;
        match self.holes {
            Some(_) => self.sema.evaluated(c),
            None => Ok(c),
        }
    }

    fn path(&mut self, segs: &[String], args: &GenericArgs, span: Span) -> Res<Ty> {
        let mod_id = self.scope.mod_id;
        if let [name] = segs {
            let parameter = match self.find_param(name, span)? {
                _ if name == "Self" => {
                    let ty = self.self_ty(span)?;
                    self.note_self();
                    Some((ty, String::from("self type")))
                }
                Some(Arg::Ty(t)) => Some((t, alloc::format!("type parameter `{name}`"))),
                _ => None,
            };
            if let Some((ty, what)) = parameter {
                return self.without_args(ty, args, &what);
            }
        } else if let Some((last, owner)) = segs.split_last()
            && owner.len() == 1
            && (owner[0] == "Self" || self.find_param(&owner[0], span)?.is_some())
        {
            return self.assoc_ty(&TypeExpr::ident(&owner[0], span), last, args, span);
        }
        let found = self.sema.meaning::<TypeName>(segs, mod_id, span)?;
        let last = self.sema.sources.segment(span, segs.len() - 1);
        // A module can have the name of a primitive type.
        let primitive = match (found, segs) {
            (Some(TypeName::Module(_)), [name]) => TypeName::primitive(self.sema, name),
            _ => None,
        };
        let what = match primitive.or(found) {
            Some(TypeName::Adt(AdtId::Generic(gid)) | TypeName::Alias(gid)) => {
                let given = Given::new(args, last);
                let ty = self.nominal(gid, given).map_err(|e| e.or_at(last))?;
                // An alias, or a default argument, can stand for something private.
                return match self.sema.private_part(ty, mod_id) {
                    Some(why) => self.err(span, why),
                    None => Ok(ty),
                };
            }
            Some(TypeName::Primitive(id)) => {
                let what = alloc::format!("builtin type `{}`", names::path(segs));
                let ty = self.sema.ty_of(id);
                return self.without_args(ty, args, &what);
            }
            Some(TypeName::Adt(AdtId::Plain(id))) => {
                let decl = self.sema.adt_decl(AdtId::Plain(id))?;
                let kind = decl.kind.name();
                let name = &decl.name;
                let of = Generic { kind, name };
                if let Some(message) = of.wrong_count(0, 0, args.len()) {
                    return self.err(last, message);
                }
                let given = Given::new(args, last);
                self.lifetime_args(of, &decl.generics.lifetimes, given);
                return Ok(self.sema.ty_of(id));
            }
            Some(TypeName::Trait(_)) => {
                let bound = Bound::Trait(TraitBound {
                    binder: Binder::new(),
                    path: segs.to_vec(),
                    args: args.clone(),
                    assocs: Vec::new(),
                    span,
                });
                self.check_bare_object(core::slice::from_ref(&bound), span)?;
                let kind = self.with_notes(|s, mark| s.dyn_ty(&[bound], span, mark))?;
                return Ok(self.sema.tys.mk(kind));
            }
            Some(TypeName::Module(_)) => "expected type, found module",
            Some(TypeName::Variant(..)) => "expected type, found variant",
            None => {
                let path = names::path(segs);
                // By convention, only types begin with a capital letter.
                let is_module = self.in_expr
                    && segs.len() == 1
                    && !path.starts_with(|c: char| c.is_ascii_uppercase());
                let what = if is_module { "module or crate" } else { "type" };
                let message = alloc::format!("cannot find {what} `{path}` in this scope");
                let error = RustError::new(Phase::Sema, span, message);
                return Err(self.with_type_hint(error, segs));
            }
        };
        self.err(span, alloc::format!("{what} `{}`", names::path(segs)))
    }

    /// `ty`, for which a path can have no arguments.
    fn without_args(&self, ty: Ty, args: &GenericArgs, what: &str) -> Res<Ty> {
        refuse_args(args, what).map(|()| ty)
    }

    /// The generic struct, enum, union, or alias `gid` with the arguments `given`.
    pub(super) fn nominal(&mut self, gid: GenericTypeId, mut given: Given<'_>) -> Res<Ty> {
        let tpl = Rc::clone(&self.sema.generic_types[gid.0 as usize]);
        let mark = self.mark();
        if let [rest @ .., GenericArg::Type(allocator)] = given.args
            && rest.len() == tpl.generics.len()
            && self.sema.allocating.contains(&gid)
        {
            self.needs_feature(Some("allocator_ext"), tpl.mod_id, allocator.span)?;
            let allocator = self.ty(allocator)?;
            self.noted(mark);
            self.allocators.push(allocator);
            given.args = rest;
        }
        let kind = tpl.kind.name();
        let name = &tpl.name;
        let of = Generic { kind, name };
        let params = Declared {
            item: Defaulted::Type(gid),
            generics: &tpl.generics,
            clause: match &tpl.kind {
                GenericTypeKind::Adt { where_clause, .. } => where_clause,
                _ => &[],
            },
            mod_id: tpl.mod_id,
            outer: &[],
        };
        let args = self.args((of, params), given, Default::default())?;
        match &tpl.kind {
            GenericTypeKind::Alias { .. } => {
                let ty = self.sema.alias(gid)?;
                self.expand_alias(gid, &args, mark)?;
                Ok(self.sema.tys.subst(ty, &args))
            }
            _ => Ok(self.sema.tys.adt(AdtId::Generic(gid), args)),
        }
    }

    /// `Owner::name`, where a bound of the parameter `Owner` or the trait of `Self` declares it.
    fn assoc_ty(
        &mut self,
        owner: &TypeExpr,
        name: &str,
        args: &GenericArgs,
        span: Span,
    ) -> Res<Ty> {
        let mark = self.mark();
        let in_expr = core::mem::take(&mut self.in_expr);
        // That of the bound which declares it.
        self.enter_binder(&Binder::new());
        let ty = self.ty(owner)?;
        let self_lts = self.noted(mark);
        let Some(of) = owner.as_ident() else {
            return self.err(span, String::from("ambiguous associated type"));
        };
        let at = match args.is_empty() {
            true => span.end_of(name.len()),
            false => span,
        };
        let mut found = Vec::new();
        if of == "Self"
            && let Some(tr) = self.scope.self_trait.clone()
        {
            self.note_trait_of_self();
            let lts = self.noted(mark);
            found = self.declaring((&tr, &lts), name)?;
        }
        // In an impl, `Self::Name` is that of the trait which it implements.
        let is_impl = of == "Self" && !self.scope.self_is_param(&self.sema.tys);
        let bounds = if is_impl {
            Vec::new()
        } else {
            self.scope.bounds.clone()
        };
        for decls in &bounds {
            let outside = self.enter_module(decls.mod_id);
            for (binder, bound) in decls.bounds_of(of) {
                if !self.sema.leads_to(bound, decls.mod_id, name) {
                    continue;
                }
                if let Some(binder) = binder {
                    self.bind(binder);
                }
                let Some((tr, lts)) = self.trait_of_bound((ty, &self_lts), bound)? else {
                    continue;
                };
                self.end_names();
                for tr in self.declaring((&tr, &lts), name)? {
                    if !found.iter().any(|f: &(TraitRef, _)| f.0 == tr.0) {
                        found.push(tr);
                    }
                }
            }
            self.scope = outside;
        }
        self.leave_binder();
        match &found[..] {
            [(tr, lts)] => {
                let lts = self.outside_of_bound(tr, lts, span)?;
                self.note(&lts);
                self.in_expr = in_expr;
                self.projection(tr, name, args, span)
            }
            [] => {
                let msg = alloc::format!("associated type `{name}` not found for `{of}`");
                self.err(at, msg)
            }
            _ => {
                let msg = alloc::format!("ambiguous associated type `{name}` in bounds of `{of}`");
                self.err(span, msg)
            }
        }
    }

    /// Makes `mod_id` the module in which paths begin. The result is the scope until now.
    fn enter_module(&mut self, mod_id: usize) -> Rc<Scope> {
        let outside = Rc::clone(&self.scope);
        if outside.mod_id != mod_id {
            let mut scope = Scope::clone(&outside);
            scope.mod_id = mod_id;
            self.scope = Rc::new(scope);
        }
        outside
    }

    /// Which function trait the bound names.
    fn fn_trait(&mut self, f: &FnBound) -> Res<(Family, FnKind)> {
        let trait_id = self.trait_id(&f.path, f.span)?;
        match self.sema.lang().fn_trait(trait_id) {
            Some(found) => Ok(found),
            None => {
                let message = "parenthetical notation is only stable when used with `Fn`-family \
                               traits";
                self.err(f.span, String::from(message))
            }
        }
    }

    /// Checks an object type without `dyn`, which can also be a type with wrong arguments
    /// (Reference, `type.trait-object.syntax-edition2021`).
    fn check_bare_object(&mut self, bounds: &[Bound], span: Span) -> Res<()> {
        match bounds {
            [Bound::Fn(f)] if self.trait_id(&f.path, f.span).is_err() => {
                self.path(&f.path, &GenericArgs::EMPTY, f.span)?;
                let message = "parenthesized type parameters may only be used with a `Fn` trait";
                return self.err(f.span, String::from(message));
            }
            [Bound::Trait(b), ..] => self.trait_id(&b.path, b.span).map(|_| ())?,
            _ => {}
        }
        match span.edition() >= Edition::E2021 {
            true => self.err(span, String::from("expected a type, found a trait")),
            false => Ok(()),
        }
    }

    /// Checks the use of the trait with arguments in angle brackets.
    pub(super) fn check_notation(&mut self, trait_id: TraitId, span: Span) -> Res<()> {
        if self.sema.lang().fn_trait(trait_id).is_none() {
            return Ok(());
        }
        let owner = self
            .sema
            .crate_of(self.sema.traits[trait_id.0 as usize].mod_id);
        let krate = self.sema.crate_of(self.scope.mod_id);
        if krate.can_use("unboxed_closures", owner) {
            return Ok(());
        }
        let message = "the precise format of `Fn`-family traits' type parameters is subject to \
                       change";
        self.err(span, String::from(message))
    }

    /// The trait that `b` names for the type `ty`, with its lifetimes.
    fn trait_bound(&mut self, of: (Ty, &[Lt]), b: &TraitBound) -> Res<(TraitRef, Vec<Lt>)> {
        let trait_id = self.trait_id(&b.path, b.span)?;
        self.check_notation(trait_id, b.span)?;
        let mark = self.mark();
        let args = self.trait_args(trait_id, of, self.given(b));
        let args = args.map_err(|e| e.or_at(b.span))?;
        Ok((TraitRef { trait_id, args }, self.noted(mark)))
    }

    /// The same for a bound of any kind. What it binds is in the innermost binder from now on.
    pub(super) fn trait_of_bound(
        &mut self,
        (ty, lts): (Ty, &[Lt]),
        bound: &Bound,
    ) -> Res<Option<(TraitRef, Vec<Lt>)>> {
        let f = match bound {
            Bound::Trait(b) => {
                self.bind(&b.binder);
                return self.trait_bound((ty, lts), b).map(Some);
            }
            Bound::Fn(f) => f,
            Bound::Relaxed(_) | Bound::Outlives(_) | Bound::Captures(..) => return Ok(None),
        };
        let trait_id = self.trait_id(&f.path, f.span)?;
        self.fn_trait(f)?;
        self.bind(&f.binder);
        let mark = self.mark();
        self.note(lts);
        let outer = self.begin_params();
        let params = self.list(&f.params)?;
        self.end_signature(outer);
        let params = self.sema.tys.tuple(params);
        let args: Args = Rc::new([Arg::Ty(ty), Arg::Ty(params)]);
        Ok(Some((TraitRef { trait_id, args }, self.noted(mark))))
    }

    /// `tr` and those of its supertraits that declare the associated type `name`. What the
    /// bounds for these bind comes into the innermost binder.
    pub fn declaring(
        &mut self,
        (tr, lts): (&TraitRef, &[Lt]),
        name: &str,
    ) -> Res<Vec<(TraitRef, Vec<Lt>)>> {
        let mut found: Vec<(TraitRef, Vec<Lt>)> = Vec::new();
        if self.sema.declares_assoc_type(tr.trait_id, name) {
            found.push((tr.clone(), lts.to_vec()));
        }
        let name = self.sema.tys.symbol(name);
        let is_noted = self.notes.is_some();
        for (sup, own) in self.sema.supers_with(tr.trait_id, name, is_noted)?.iter() {
            let lts = match is_noted {
                true => {
                    let own = self.bind_those_of(sup, own)?;
                    self.sema.lifetimes_of((sup, &own), (tr, lts))?
                }
                false => Vec::new(),
            };
            let sup = TraitRef {
                trait_id: sup.trait_id,
                args: self.sema.tys.subst_args(&sup.args, &tr.args),
            };
            if !found.iter().any(|f| f.0 == sup) {
                found.push((sup, lts));
            }
        }
        Ok(found)
    }

    /// The trait whose associated type the constraint `name` of a bound with `tr` means: `tr`
    /// itself or its only supertrait that declares it.
    fn constrained(
        &mut self,
        (tr, lts): (&TraitRef, &[Lt]),
        name: &str,
        span: Span,
    ) -> Res<(TraitRef, Vec<Lt>)> {
        let found = self.declaring((tr, lts), name)?;
        match &found[..] {
            [first, rest @ ..] if rest.is_empty() || first.0.trait_id == tr.trait_id => {
                Ok(first.clone())
            }
            found => {
                let of = self.sema.name_of(Name::Trait(tr.trait_id));
                self.err(
                    span,
                    match found.is_empty() {
                        true => alloc::format!("associated type `{name}` not found for `{of}`"),
                        false => {
                            alloc::format!("ambiguous associated type `{name}` in bounds of `{of}`")
                        }
                    },
                )
            }
        }
    }

    /// The associated type `name` of `tr`, whose lifetimes are noted, with its own arguments.
    /// `span` ends with them.
    pub fn projection(
        &mut self,
        tr: &TraitRef,
        name: &str,
        given: &GenericArgs,
        span: Span,
    ) -> Res<Ty> {
        let decl = Rc::clone(&self.sema.traits[tr.trait_id.0 as usize].decl);
        let mut items = decl.items.iter().zip(&decl.item_attrs);
        let declared = items.find_map(|(it, attrs)| match it {
            TraitItem::Type {
                name: n, generics, ..
            } if n == name => Some((generics, attrs)),
            _ => None,
        });
        let owner = self.sema.traits[tr.trait_id.0 as usize].mod_id;
        let feature = declared.and_then(|(_, attrs)| feature_of(attrs, "unstable"));
        self.needs_feature(feature.as_deref(), owner, span)?;
        let generics = declared.map(|(generics, _)| generics);
        let args = match generics {
            Some(generics) if !generics.is_absent() => {
                let tid = tr.trait_id;
                let args = tr.args.to_vec();
                let trait_name = self.sema.name_of(Name::Trait(tid));
                let of = Generic {
                    kind: "associated type",
                    name: &alloc::format!("{trait_name}::{name}"),
                };
                let outer = self.lifetimes_of_trait(tr);
                let names = decl.generics.lifetimes.iter().map(|p| &p.lifetime.name);
                let outer: Vec<(&LifetimeName, Found)> = names.zip(outer).collect();
                let params = Declared {
                    item: Defaulted::Trait(tid),
                    generics,
                    clause: &[],
                    mod_id: owner,
                    outer: &outer,
                };
                let first = given.lifetimes().first().map(|l| l.span);
                let first = first.or_else(|| given.first().map(GenericArg::span));
                let at = match first {
                    Some(first) => self.sema.sources.name_of_args(first),
                    None => span.end_of(name.len()),
                };
                let given = Given::new(given, at);
                let lts = alloc::vec![Vec::new(); args.len()];
                self.args((of, params), given, (args, lts))?.into()
            }
            _ => Rc::clone(&tr.args),
        };
        let name = self.sema.tys.symbol(name);
        Ok(self.sema.tys.mk(TyKind::Proj(tr.trait_id, name, args)))
    }

    /// Adds what the predicate `w` of a where clause demands.
    pub(super) fn predicate(&mut self, w: &WherePredicate, out: &mut Vec<Pred>) -> Res<()> {
        if self.notes.is_none() && !w.binder.is_empty() {
            // A bound with a function trait tells which of these lifetimes it has.
            return self.with_notes(|s, _| s.predicate(w, out));
        }
        self.begin_bounds(&w.binder, false);
        let mark = self.mark();
        let ty = self.ty(&w.ty)?;
        let lts = self.noted(mark);
        self.bounds((ty, &lts), &w.bounds, out)?;
        self.leave_binder();
        Ok(())
    }

    /// Adds what the bounds of `ty` demand, inside of a binder.
    pub fn bounds<'b>(
        &mut self,
        (ty, lts): (Ty, &[Lt]),
        bounds: impl IntoIterator<Item = &'b Bound>,
        out: &mut Vec<Pred>,
    ) -> Res<()> {
        for bound in bounds {
            let b = match bound {
                Bound::Trait(b) => b,
                Bound::Fn(fb) => {
                    self.fn_bound((ty, lts), fb, out)?;
                    continue;
                }
                Bound::Relaxed(b) => {
                    if Some(self.trait_id(&b.path, b.span)?) != self.sema.lang().sized {
                        return self.err(b.span, String::from(Bound::WRONGLY_RELAXED));
                    }
                    let of = Generic {
                        kind: "trait",
                        name: "Sized",
                    };
                    if let Some(message) = of.wrong_count(0, 0, b.args.len()) {
                        let first = b.args.first().map(GenericArg::span);
                        let at = first.map(|first| self.sema.sources.name_of_args(first));
                        return self.err(at.unwrap_or(b.span), message);
                    }
                    continue;
                }
                Bound::Outlives(l) => {
                    self.outlives((ty, lts), l);
                    continue;
                }
                Bound::Captures(_, span) => {
                    let message = "`use<...>` precise capturing syntax not allowed in bounds";
                    return self.err(*span, String::from(message));
                }
            };
            let names = self.bind(&b.binder);
            let mark = self.mark();
            let (tr, own) = self.trait_bound((ty, lts), b)?;
            for a in &b.assocs {
                let (of, of_lts) = self.constrained((&tr, &own), &a.name, a.span)?;
                self.note(&of_lts);
                let first = self.mark();
                let proj = self.projection(&of, &a.name, &a.args, a.span)?;
                let own_lts = self.noted_copy(first);
                let list = match &a.kind {
                    AssocConstraintKind::Bounds(list) => list,
                    AssocConstraintKind::Is(te) => {
                        let first = self.mark();
                        let ty = self.ty(te)?;
                        let own = self.noted_copy(first);
                        let proj_lts = Some((proj, &own_lts[..]));
                        self.check_assoc((&of, &of_lts), proj_lts, (ty, &own), a)?;
                        let lts = self.noted(mark);
                        self.demand(Pred::Proj(proj, ty), lts, a.span, out);
                        continue;
                    }
                };
                let lts = self.noted(mark);
                self.bounds((proj, &lts), list, out)?;
            }
            self.demand(Pred::Trait(tr), own, b.span, out);
            self.unbind(names);
        }
        Ok(())
    }

    /// Adds what the trait `decl` demands of `Self`.
    pub fn self_bounds(&mut self, ty: Ty, decl: &TraitDecl, out: &mut Vec<Pred>) -> Res<()> {
        decl.self_bounds().try_for_each(|(binder, bound)| {
            self.enter_binder(binder);
            self.bounds((ty, &[]), [bound], out)?;
            self.leave_binder();
            Ok(())
        })
    }

    fn fn_bound(
        &mut self,
        (callee, lts): (Ty, &[Lt]),
        fb: &FnBound,
        out: &mut Vec<Pred>,
    ) -> Res<()> {
        let (family, kind) = self.fn_trait(fb)?;
        self.with_notes(|s, mark| {
            let names = s.bind(&fb.binder);
            s.note(lts);
            let first = s.mark();
            let types = (&fb.params[..], fb.ret.as_deref());
            let (params, ret) = s.signature(types, OF_BOUND)?;
            if let Some(te) = &fb.ret {
                let output = (ret, Some("Output"), te.span);
                let of_callee = s.sema.named_by_self((callee, lts))?;
                s.check_result((&params, first), output, &of_callee)?;
            }
            let parts: Vec<Ty> = params.iter().chain([&ret]).copied().collect();
            let binds = s.sema.binds(0, &parts, &s.noted_copy(first))?;
            let pred = FnPred {
                family,
                kind,
                callee,
                params,
                ret,
                binds,
            };
            let lts = s.noted(mark);
            s.demand(pred.into_pred(), lts, fb.span, out);
            s.unbind(names);
            Ok(())
        })
    }

    /// The type of a pointer to a closure with these parameters, except for its result: it binds
    /// each lifetime that the types leave out. One without a type has a variable.
    pub(super) fn pointer_to_closure(&mut self, params: &[ClosureParam]) -> Res<Ty> {
        let kind = self.with_notes(|s, mark| {
            s.enter_binder(&Binder::new());
            let outer = s.begin_params();
            let types = params.iter().map(|p| match &p.ty {
                Some(te) => s.ty(te),
                None => s.hole(),
            });
            let params: Vec<Ty> = types.collect::<Res<_>>()?;
            s.end_signature(outer);
            s.leave_binder();
            let binds = s.sema.binds(0, &params, &s.noted_copy(mark))?;
            let (ret, call) = (s.sema.tys.unit, CallKind::default());
            Ok(TyKind::FnPtr(Rc::new(FnPtrTy {
                params,
                ret,
                call,
                binds,
            })))
        })?;
        Ok(self.sema.tys.mk(kind))
    }

    /// Adds that `ty`, which the source declares at `span`, is `Sized`.
    pub fn sized(&mut self, (ty, lts): (Ty, &[Lt]), span: Span, out: &mut Vec<Pred>) {
        if let Some(pred) = self.sema.sized_bound(ty) {
            self.demand(pred, lts.to_vec(), span, out);
        }
    }
}
