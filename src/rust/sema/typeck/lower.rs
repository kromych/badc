//! Lowering of type expressions to the types of the checker.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::scope::{Space, TypeName};
use super::super::{Sema, TraitId};
use super::defs::*;
use super::infer::Infer;
use super::select::{ASYNC_FN_MUT, ASYNC_FN_ONCE, FN_ONCE};
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;
use crate::rust::types::{TY_USIZE, TypeId, int_type};

pub(crate) struct Lower<'a> {
    pub sema: &'a mut Sema,
    pub scope: Rc<Scope>,
    /// Makes the variables for `_` and for omitted arguments, in a body.
    pub holes: Option<&'a mut Infer>,
    /// The function whose return type is lowered: each `impl Trait` in it is an opaque type.
    pub opaque_of: Option<DefId>,
    pub opaques: Vec<Rc<[Pred]>>,
    /// The arguments that the types of the library ignore.
    pub allocators: Vec<Ty>,
    /// The next path is part of an expression: if it has no arguments, all are variables, also
    /// those with defaults.
    pub in_expr: bool,
}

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
            Name::Trait(FN_ONCE) => String::from("FnOnce"),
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

    /// The name of the type of a closure or a coroutine: what it is, and where.
    pub(crate) fn unnamed_name(&self, id: u32) -> String {
        let Unnamed { kind, span } = self.defs.unnamed[id as usize];
        let what = match kind {
            UnnamedKind::AsyncFn(Some(def)) => {
                return alloc::format!(
                    "{{async fn body of {}()}}",
                    self.item_name(self.def(def)).0
                );
            }
            UnnamedKind::AsyncFn(None) => "async fn body",
            UnnamedKind::Closure => "closure",
            UnnamedKind::AsyncClosure => "async closure",
            UnnamedKind::AsyncBlock => "async block",
            UnnamedKind::AsyncBody => "async closure body",
        };
        let place = self.sources.place(span).unwrap_or_default();
        let name = place.rsplit(['/', '\\']).next().unwrap_or_default();
        alloc::format!("{{{what}@{name}}}")
    }

    /// The `impl Trait` type with these bounds.
    fn show_opaque(&self, bounds: &[Pred]) -> String {
        let sized = self.defs.lang.as_ref().and_then(|l| l.sized);
        let of_itself = |ty: Ty| matches!(self.tys.kind(ty), TyKind::Opaque(..));
        let mut shown = Vec::new();
        let mut is_sized = false;
        for p in bounds {
            match p {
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
        let bound = match bound {
            1 => String::from("1 generic argument"),
            n => alloc::format!("{n} generic arguments"),
        };
        let given = match given {
            1 => String::from("1 generic argument was"),
            n => alloc::format!("{n} generic arguments were"),
        };
        Some(alloc::format!(
            "{kind} takes {quantifier}{bound} but {given} supplied"
        ))
    }
}

pub(super) const MISPLACED_HOLE: &str =
    "in expressions, `_` can only be used on the left-hand side of an assignment";

impl<'a> Lower<'a> {
    pub fn new(sema: &'a mut Sema, scope: &Rc<Scope>) -> Self {
        Self {
            sema,
            scope: Rc::clone(scope),
            holes: None,
            opaque_of: None,
            opaques: Vec::new(),
            allocators: Vec::new(),
            in_expr: false,
        }
    }

    fn err<T>(&self, span: Span, msg: String) -> Res<T> {
        Err(RustError::new(Phase::Sema, span, msg))
    }

    pub fn self_ty(&self, span: Span) -> Res<Ty> {
        match self.scope.self_ty {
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
        let params = &self.scope.generics.params;
        let Some(i) = params.iter().rposition(|p| p.name == name) else {
            return Ok(None);
        };
        if let Some(why) = self.scope.barred {
            return self.err(span, String::from(why));
        }
        Ok(Some(params[i].as_arg(i as u32, &mut self.sema.tys)))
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
            TypeExprKind::Ref { mutable, inner } => TyKind::Ref(*mutable, self.ty(inner)?),
            TypeExprKind::FnPtr(f) => TyKind::FnPtr(Rc::new(FnPtrTy {
                params: self.list(&f.params)?,
                ret: self.ret(f.ret.as_deref())?,
                call: f.call,
            })),
            TypeExprKind::Impl(bounds) => return self.opaque(te.span, bounds),
            TypeExprKind::Dyn(bounds) => self.dyn_ty(bounds, te.span)?,
            TypeExprKind::Qualified(q) => {
                let Some(path) = &q.trait_path else {
                    return self.assoc_ty(&q.self_ty, &q.assoc, &q.args, te.span);
                };
                let self_ty = self.ty(&q.self_ty)?;
                let trait_id = self.trait_id(path, te.span)?;
                let args = self.trait_args(trait_id, self_ty, &q.trait_args)?;
                if !self.sema.declares_assoc_type(trait_id, &q.assoc) {
                    let (name, path) = (&q.assoc, names::path(path));
                    let msg = "cannot find associated type";
                    return self.err(te.span, alloc::format!("{msg} `{name}` in trait `{path}`"));
                }
                let tr = TraitRef { trait_id, args };
                return self.projection(&tr, &q.assoc, &q.args);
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

    /// The type of the next `impl Trait` in the item.
    fn opaque(&mut self, span: Span, bounds: &[Bound]) -> Res<Ty> {
        let Some(def) = self.opaque_of else {
            return self.err(span, String::from("`impl Trait` is not allowed here"));
        };
        let index = self.opaques.len();
        self.opaques.push(Rc::new([]));
        let args = self.scope.generics.identity(&mut self.sema.tys);
        let kind = TyKind::Opaque(def, index as u32, args.into());
        let ty = self.sema.tys.mk(kind);
        let mut out = Vec::new();
        let is_sized = self.sema.is_sized_by_default(bounds, self.scope.mod_id);
        out.extend(self.sema.sized_bound(ty).filter(|_| is_sized));
        self.bounds(ty, bounds, &mut out)?;
        self.opaques[index] = out.into();
        Ok(ty)
    }

    /// The type of trait objects with these bounds.
    fn dyn_ty(&mut self, bounds: &[Bound], span: Span) -> Res<TyKind> {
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
            };
            if principal.replace(bound).is_some() {
                let msg = "only auto traits can be used as additional traits in a trait object";
                return self.err(at, String::from(msg));
            }
        }
        let (principal, mut assocs) = match principal {
            Some(Bound::Fn(fb)) => {
                if fb.family == Family::Async {
                    let name = fb.family.trait_name(fb.kind);
                    let msg = alloc::format!("the trait `{name}` is not dyn compatible");
                    return self.err(fb.span, msg);
                }
                let params = self.list(&fb.params)?;
                let ret = self.ret(fb.ret.as_deref())?;
                (Principal::Fn(fb.kind, params, ret), Vec::new())
            }
            Some(Bound::Trait(t)) => self.principal(t)?,
            _ => (Principal::None, Vec::new()),
        };
        let tys = &self.sema.tys;
        assocs.sort_by(|a, b| tys.name(a.0).cmp(tys.name(b.0)));
        autos.sort_unstable_by_key(|t| t.0);
        autos.dedup();
        Ok(TyKind::Dyn(Rc::new(DynTy {
            principal,
            assocs,
            autos,
        })))
    }

    /// The principal trait of a trait object, and the associated types that it fixes.
    fn principal(&mut self, t: &TraitBound) -> Res<(Principal, Vec<(Symbol, Ty)>)> {
        let tid = self.trait_id(&t.path, t.span)?;
        // The arguments cannot mention `Self`, for which the object has no name.
        let error = self.sema.tys.error;
        let args = self.trait_args(tid, error, &t.args);
        let args = args.map_err(|e| e.or_at(t.span))?;
        let mut assocs = Vec::new();
        for a in &t.assocs {
            let AssocConstraintKind::Is(te) = &a.kind else {
                let msg = "associated type bounds are not allowed in `dyn` types";
                return self.err(a.span, String::from(msg));
            };
            assocs.push((self.sema.tys.symbol(&a.name), self.ty(te)?));
        }
        let supers = self.sema.trait_info(tid)?.supers.clone();
        for p in supers.iter() {
            let Pred::Proj(proj, ty) = p else {
                continue;
            };
            let TyKind::Proj(_, name, _) = *self.sema.tys.kind(*proj) else {
                continue;
            };
            if !assocs.iter().any(|(n, _)| *n == name) {
                assocs.push((name, self.sema.tys.subst(*ty, &args)));
            }
        }
        Ok((Principal::Trait(tid, args[1..].to_vec()), assocs))
    }

    pub fn trait_id(&self, path: &[String], span: Span) -> Res<TraitId> {
        let shown = || names::path(path);
        match self.sema.meaning(path, self.scope.mod_id, span)? {
            Some(TypeName::Trait(t)) => Ok(t),
            Some(other) => {
                let kind = other.kind(self.sema);
                self.err(
                    span,
                    alloc::format!("expected trait, found {kind} `{}`", shown()),
                )
            }
            None => self.err(
                span,
                alloc::format!("cannot find trait `{}` in this scope", shown()),
            ),
        }
    }

    /// The arguments of the trait `tid` for `self_ty`, with defaults for those that `given` omits.
    pub fn trait_args(&mut self, tid: TraitId, self_ty: Ty, given: &[GenericArg]) -> Res<Args> {
        let decl = Rc::clone(&self.sema.traits[tid.0 as usize].decl);
        let args = alloc::vec![Arg::Ty(self_ty)];
        let of = Generic {
            kind: "trait",
            name: &decl.name,
        };
        let args = self.args((of, &decl.generics), given, args, |s| {
            Ok(Rc::clone(&s.trait_info(tid)?.scope))
        })?;
        Ok(args.into())
    }

    /// Completes `args`, those of what encloses the item, with `given` for its parameters
    /// `params`. An omitted argument is the default, lowered in `scope`, or a variable.
    pub(super) fn args(
        &mut self,
        (of, params): (Generic<'_>, &[GenericParam]),
        given: &[GenericArg],
        mut args: Vec<Arg>,
        scope: impl Fn(&mut Sema) -> Res<Rc<Scope>>,
    ) -> Res<Vec<Arg>> {
        let all_open = core::mem::take(&mut self.in_expr) && given.is_empty();
        if !all_open {
            let has_default = |p: &&GenericParam| match p {
                GenericParam::Type(p) => p.default.is_some(),
                GenericParam::Const(p) => p.default.is_some(),
            };
            let least = params.len() - params.iter().filter(has_default).count();
            if let Some(message) = of.wrong_count(least, params.len(), given.len()) {
                let sources = &self.sema.sources;
                let at = given.first().map(|a| sources.name_of_args(a.span()));
                return self.err(at.unwrap_or(Span::DUMMY), message);
            }
        }
        for (i, gp) in params.iter().enumerate() {
            let arg = match (gp, given.get(i)) {
                (GenericParam::Type(_), None) if all_open => Arg::Ty(self.hole()?),
                (GenericParam::Const(_), None) if all_open => Arg::Const(self.const_hole()?),
                (GenericParam::Type(_), Some(GenericArg::Type(te))) => Arg::Ty(self.ty(te)?),
                (GenericParam::Const(p), Some(ga)) => {
                    let ty = self.const_param_ty(p, &scope)?;
                    Arg::Const(self.const_arg(ga, ty)?)
                }
                (GenericParam::Type(p), _) if let Some(te) = &p.default => {
                    let scope = scope(self.sema)?;
                    let ty = Lower::new(self.sema, &scope).ty(te)?;
                    Arg::Ty(self.sema.tys.subst(ty, &args))
                }
                (GenericParam::Const(p), None) if let Some(e) = &p.default => {
                    let ty = self.const_param_ty(p, &scope)?;
                    let scope = scope(self.sema)?;
                    let c = Lower::new(self.sema, &scope).konst(e, ty)?;
                    let c: Args = self.sema.tys.subst_args(&[Arg::Const(c)], &args);
                    c[0]
                }
                (GenericParam::Type(_), _) => Arg::Ty(self.hole()?),
                (GenericParam::Const(_), None) => Arg::Const(self.const_hole()?),
            };
            args.push(arg);
        }
        Ok(args)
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

    fn const_param_ty(
        &mut self,
        p: &ConstGenericParam,
        scope: &impl Fn(&mut Sema) -> Res<Rc<Scope>>,
    ) -> Res<TypeId> {
        let scope = scope(self.sema)?;
        let ty = Lower::new(self.sema, &scope).ty(&p.ty)?;
        self.sema.type_id_of(ty)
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

    pub fn konst(&mut self, e: &Expr, ty: TypeId) -> Res<Const> {
        match &e.kind {
            ExprKind::Path { segs, .. } if segs.len() == 1 => {
                if let Some(Arg::Const(c)) = self.find_param(&segs[0], e.span)? {
                    return Ok(c);
                }
                if let (true, Some(infer)) = (segs[0] == "_", &mut self.holes) {
                    return Ok(infer.fresh_const());
                }
            }
            ExprKind::Block { block, .. } if block.stmts.is_empty() && block.items.is_none() => {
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

    fn path(&mut self, segs: &[String], args: &[GenericArg], span: Span) -> Res<Ty> {
        let mod_id = self.scope.mod_id;
        if let [name] = segs {
            let parameter = match self.find_param(name, span)? {
                _ if name == "Self" => Some((self.self_ty(span)?, String::from("self type"))),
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
                return self.nominal(gid, args).map_err(|e| e.or_at(last));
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
                return match (Generic { kind, name }).wrong_count(0, 0, args.len()) {
                    Some(message) => self.err(last, message),
                    None => Ok(self.sema.ty_of(id)),
                };
            }
            Some(TypeName::Trait(_)) => {
                let bound = Bound::Trait(TraitBound {
                    path: segs.to_vec(),
                    args: args.to_vec(),
                    assocs: Vec::new(),
                    span,
                });
                let kind = self.dyn_ty(&[bound], span)?;
                return Ok(self.sema.tys.mk(kind));
            }
            Some(TypeName::Module(_)) => "expected type, found module",
            Some(TypeName::Variant(..)) => "expected type, found variant",
            None => {
                let path = names::path(segs);
                return self.err(
                    span,
                    alloc::format!("cannot find type `{path}` in this scope"),
                );
            }
        };
        self.err(span, alloc::format!("{what} `{}`", names::path(segs)))
    }

    /// `ty`, for which a path can have no arguments.
    fn without_args(&self, ty: Ty, args: &[GenericArg], what: &str) -> Res<Ty> {
        let kind = match args.first() {
            None => return Ok(ty),
            Some(GenericArg::Type(_)) => "type",
            Some(GenericArg::Const(_)) => "const",
        };
        let message = alloc::format!("{kind} arguments are not allowed on {what}");
        self.err(args[0].span(), message)
    }

    /// The generic struct, enum, union, or alias `gid` with the arguments `given`.
    pub fn nominal(&mut self, gid: GenericTypeId, given: &[GenericArg]) -> Res<Ty> {
        let tpl = Rc::clone(&self.sema.generic_types[gid.0 as usize]);
        let given = match given {
            [rest @ .., GenericArg::Type(allocator)]
                if rest.len() == tpl.generics.len() && self.sema.allocating.contains(&gid) =>
            {
                let allocator = self.ty(allocator)?;
                self.allocators.push(allocator);
                rest
            }
            _ => given,
        };
        let kind = tpl.kind.name();
        let name = &tpl.name;
        let of = Generic { kind, name };
        let args = self.args((of, &tpl.generics), given, Vec::new(), |s| {
            s.type_scope(gid)
        })?;
        match &tpl.kind {
            GenericTypeKind::Alias(_) => {
                let ty = self.sema.alias(gid)?;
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
        args: &[GenericArg],
        span: Span,
    ) -> Res<Ty> {
        let ty = self.ty(owner)?;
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
            found = self.declaring(&tr, name)?;
        }
        // In an impl, `Self::Name` is that of the trait which it implements.
        let is_impl = of == "Self" && !self.scope.self_is_param(&self.sema.tys);
        let bounds = if is_impl {
            Vec::new()
        } else {
            self.scope.bounds.clone()
        };
        for decls in &bounds {
            for bound in decls.bounds_of(of) {
                let b = match bound {
                    Bound::Trait(b) => b,
                    Bound::Fn(fb) if name == "Output" => return self.ret(fb.ret.as_deref()),
                    _ => continue,
                };
                // `trait_id` reports the traits that do not exist.
                let Some(trait_id) = self.sema.resolve_trait_path(&b.path, decls.mod_id) else {
                    continue;
                };
                let mut supers = self.sema.collect_supertraits(trait_id).into_iter();
                if !supers.any(|t| self.sema.declares_assoc_type(t, name)) {
                    continue;
                }
                let targs = self.trait_args(trait_id, ty, &b.args);
                let targs = targs.map_err(|e| e.or_at(b.span))?;
                let tr = TraitRef {
                    trait_id,
                    args: targs,
                };
                for tr in self.declaring(&tr, name)? {
                    if !found.contains(&tr) {
                        found.push(tr);
                    }
                }
            }
        }
        match &found[..] {
            [tr] => self.projection(tr, name, args),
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

    /// `tr` and those of its supertraits that declare the associated type `name`.
    pub fn declaring(&mut self, tr: &TraitRef, name: &str) -> Res<Vec<TraitRef>> {
        let mut found = Vec::new();
        if self.sema.declares_assoc_type(tr.trait_id, name) {
            found.push(tr.clone());
        }
        let name = self.sema.tys.symbol(name);
        for sup in self.sema.supers_with(tr.trait_id, name)?.iter() {
            let sup = TraitRef {
                trait_id: sup.trait_id,
                args: self.sema.tys.subst_args(&sup.args, &tr.args),
            };
            if !found.contains(&sup) {
                found.push(sup);
            }
        }
        Ok(found)
    }

    /// The trait whose associated type the constraint `name` of a bound with `tr` means: `tr`
    /// itself or its only supertrait that declares it.
    fn constrained(&mut self, tr: &TraitRef, name: &str, span: Span) -> Res<TraitRef> {
        let found = self.declaring(tr, name)?;
        match &found[..] {
            [first, rest @ ..] if rest.is_empty() || first.trait_id == tr.trait_id => {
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

    /// The associated type `name` of `tr`, with its own arguments.
    pub fn projection(&mut self, tr: &TraitRef, name: &str, given: &[GenericArg]) -> Res<Ty> {
        let decl = Rc::clone(&self.sema.traits[tr.trait_id.0 as usize].decl);
        let generics = decl.items.iter().find_map(|it| match it {
            TraitItem::Type {
                name: n, generics, ..
            } if n == name => Some(generics),
            _ => None,
        });
        let args = match generics {
            Some(g) if !g.is_empty() => {
                let tid = tr.trait_id;
                let args = tr.args.to_vec();
                let of = Generic {
                    kind: "associated type",
                    name,
                };
                let scope = |s: &mut Sema| Ok(Rc::clone(&s.trait_info(tid)?.scope));
                self.args((of, g), given, args, scope)?.into()
            }
            _ => Rc::clone(&tr.args),
        };
        let name = self.sema.tys.symbol(name);
        Ok(self.sema.tys.mk(TyKind::Proj(tr.trait_id, name, args)))
    }

    /// Adds what the bounds of `ty` demand.
    pub fn bounds<'b>(
        &mut self,
        ty: Ty,
        bounds: impl IntoIterator<Item = &'b Bound>,
        out: &mut Vec<Pred>,
    ) -> Res<()> {
        for bound in bounds {
            let b = match bound {
                Bound::Trait(b) => b,
                Bound::Fn(fb) => {
                    self.fn_bound(ty, fb, out)?;
                    continue;
                }
                Bound::Relaxed(b) => {
                    if Some(self.trait_id(&b.path, b.span)?) != self.sema.lang().sized {
                        return self.err(b.span, String::from(Bound::WRONGLY_RELAXED));
                    }
                    continue;
                }
            };
            let trait_id = self.trait_id(&b.path, b.span)?;
            let args = self.trait_args(trait_id, ty, &b.args);
            let args = args.map_err(|e| e.or_at(b.span))?;
            let tr = TraitRef { trait_id, args };
            for a in &b.assocs {
                let of = self.constrained(&tr, &a.name, a.span)?;
                let proj = self.projection(&of, &a.name, &a.args)?;
                match &a.kind {
                    AssocConstraintKind::Is(te) => match &te.kind {
                        // A type of the caller's choice.
                        TypeExprKind::Impl(list) if self.opaque_of.is_none() => {
                            self.bounds(proj, list, out)?;
                        }
                        _ => out.push(Pred::Proj(proj, self.ty(te)?)),
                    },
                    AssocConstraintKind::Bounds(list) => self.bounds(proj, list, out)?,
                }
            }
            out.push(Pred::Trait(tr));
        }
        Ok(())
    }

    fn fn_bound(&mut self, callee: Ty, fb: &FnBound, out: &mut Vec<Pred>) -> Res<()> {
        let params = self.list(&fb.params)?;
        let ret = self.ret(fb.ret.as_deref())?;
        let (family, kind) = (fb.family, fb.kind);
        out.push(
            FnPred {
                family,
                kind,
                callee,
                params,
                ret,
            }
            .into_pred(),
        );
        Ok(())
    }
}
