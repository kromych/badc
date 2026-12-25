//! Lowering of type expressions to the types of the checker.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::scope::{Space, TypeName};
use super::super::{Sema, TraitId};
use super::defs::*;
use super::infer::Infer;
use super::select::FN_ONCE;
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
            Name::Trait(t) => self.traits[t.0 as usize].decl.name.clone(),
            Name::Def(d) => self.item_name(self.def(d)).0,
            Name::Var(_) => String::from("_"),
        }
    }
}

impl<'a> Lower<'a> {
    pub fn new(sema: &'a mut Sema, scope: &Rc<Scope>) -> Self {
        Self {
            sema,
            scope: Rc::clone(scope),
            holes: None,
            opaque_of: None,
            opaques: Vec::new(),
            in_expr: false,
        }
    }

    fn err<T>(&self, span: Span, msg: String) -> Res<T> {
        Err(RustError::new(Phase::Sema, span, msg))
    }

    pub fn self_ty(&self, span: Span) -> Res<Ty> {
        match self.scope.self_ty {
            Some(t) => Ok(t),
            None => self.err(span, String::from("`Self` is not defined here")),
        }
    }

    /// The type parameter `name` of the scope.
    pub fn find_param(&mut self, name: &str) -> Option<Arg> {
        if self.scope.generics.params.is_empty() {
            return None;
        }
        let name = self.sema.tys.symbol(name);
        let params = &self.scope.generics.params;
        let i = params.iter().rposition(|p| p.name == name)?;
        Some(match params[i].konst {
            Some(_) => Arg::Const(Const::Param(i as u32, name)),
            None => Arg::Ty(self.sema.tys.mk(TyKind::Param(i as u32, name))),
        })
    }

    pub fn param(&mut self, name: &str, span: Span) -> Res<Ty> {
        match self.find_param(name) {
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
                is_c_abi: is_c_abi(f.abi.as_deref()),
                is_variadic: f.is_variadic,
            })),
            TypeExprKind::Impl(bounds) => return self.opaque(te.span, bounds),
            TypeExprKind::Dyn(bounds) => self.dyn_ty(bounds, te.span)?,
            TypeExprKind::ImplFn(_) | TypeExprKind::ImplTrait(_) | TypeExprKind::DynTrait(_) => {
                return self.err(te.span, String::from("a type of the old type checker"));
            }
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
                Bound::MaybeUnsized => {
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
        let args = self.trait_args(tid, error, &t.args)?;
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
        let args = self.args(&decl.generics, given, args, |s| {
            Ok(Rc::clone(&s.trait_info(tid)?.scope))
        })?;
        Ok(args.into())
    }

    /// Completes `args`, those of what encloses the item, with `given` for its parameters
    /// `params`. An omitted argument is the default, lowered in `scope`, or a variable.
    pub fn args(
        &mut self,
        params: &[GenericParam],
        given: &[GenericArg],
        mut args: Vec<Arg>,
        scope: impl Fn(&mut Sema) -> Res<Rc<Scope>>,
    ) -> Res<Vec<Arg>> {
        let all_open = core::mem::take(&mut self.in_expr) && given.is_empty();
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
                    self.sema.tys.subst_args(&[Arg::Const(c)], &args)[0]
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
        let msg = String::from("missing generics for the type or trait");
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
                if let Some(Arg::Const(c)) = self.find_param(&segs[0]) {
                    return Ok(c);
                }
                if let (true, Some(infer)) = (segs[0] == "_", &mut self.holes) {
                    return Ok(infer.fresh_const());
                }
            }
            ExprKind::Block { block, .. } if block.stmts.is_empty() && block.items.is_none() => {
                if let Some(tail) = &block.tail {
                    return self.konst(tail, ty);
                }
            }
            _ => {}
        }
        if crate::rust::next() {
            let c = self.sema.type_const(e, ty, &self.scope)?;
            return match self.holes {
                Some(_) => self.sema.evaluated(c),
                None => Ok(c),
            };
        }
        let self_ty = self.scope.self_ty;
        let self_ty = self_ty.and_then(|t| self.sema.type_id_of(t).ok());
        let mod_id = self.scope.mod_id;
        let value = self.sema.eval_const_expr(e, Some(ty), mod_id, self_ty)?;
        match value.0.as_i128() {
            Some(v) => Ok(Const::Value(v)),
            None => self.err(e.span, String::from("the constant is not an integer")),
        }
    }

    fn path(&mut self, segs: &[String], args: &[GenericArg], span: Span) -> Res<Ty> {
        let mod_id = self.scope.mod_id;
        if let [name] = segs {
            if name == "Self" {
                return self.self_ty(span);
            }
            if let Some(Arg::Ty(t)) = self.find_param(name) {
                return Ok(t);
            }
        } else if let Some((last, owner)) = segs.split_last()
            && (owner.len() == 1 && (owner[0] == "Self" || self.find_param(&owner[0]).is_some()))
        {
            return self.assoc_ty(&TypeExpr::ident(&owner[0], span), last, args, span);
        }
        let found = self.sema.meaning::<TypeName>(segs, mod_id, span)?;
        // A module can have the name of a primitive type.
        let primitive = match (found, segs) {
            (Some(TypeName::Module(_)), [name]) => TypeName::primitive(name),
            _ => None,
        };
        let what = match primitive.or(found) {
            Some(TypeName::Adt(AdtId::Generic(gid)) | TypeName::Alias(gid)) => {
                return self.nominal(gid, args);
            }
            Some(TypeName::Adt(AdtId::Plain(id)) | TypeName::Primitive(id)) => {
                if !args.is_empty() {
                    let msg = "the type takes 0 generic arguments but some were supplied";
                    return self.err(span, String::from(msg));
                }
                return Ok(self.sema.ty_of(id));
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

    /// The generic struct, enum, union, or alias `gid` with the arguments `given`.
    pub fn nominal(&mut self, gid: GenericTypeId, given: &[GenericArg]) -> Res<Ty> {
        let tpl = Rc::clone(&self.sema.generic_types[gid.0 as usize]);
        let args = self.args(&tpl.generics, given, Vec::new(), |s| s.type_scope(gid))?;
        match &tpl.kind {
            GenericTypeKind::Alias(_) => {
                let ty = self.sema.alias(gid)?;
                Ok(self.sema.tys.subst(ty, &args))
            }
            GenericTypeKind::OpaqueAlias(te) => self.err(
                te.span,
                String::from("an opaque type alias is not supported here"),
            ),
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
        for decls in self.scope.bounds.clone().iter() {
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
                let targs = self.trait_args(trait_id, ty, &b.args)?;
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
                args: self.sema.tys.subst_args(&sup.args, &tr.args).into(),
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
                self.args(g, given, args, |s| Ok(Rc::clone(&s.trait_info(tid)?.scope)))?
                    .into()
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
                Bound::MaybeUnsized => continue,
            };
            let trait_id = self.trait_id(&b.path, b.span)?;
            let args = self.trait_args(trait_id, ty, &b.args)?;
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
        let mut ret = self.ret(fb.ret.as_deref())?;
        if fb.is_async {
            // The call returns a future of the callee's own, whose output is the return type.
            let Some(trait_id) = self.sema.core_trait_id("future", "Future") else {
                return self.err(Span::DUMMY, String::from("cannot find trait `Future`"));
            };
            let output = self.sema.tys.symbol("Output");
            let args: Args = Rc::new([Arg::Ty(callee)]);
            let future = self.sema.tys.mk(TyKind::Proj(FN_ONCE, output, args));
            let args: Args = Rc::new([Arg::Ty(future)]);
            let proj = TyKind::Proj(trait_id, output, Rc::clone(&args));
            out.push(Pred::Trait(TraitRef { trait_id, args }));
            out.push(Pred::Proj(self.sema.tys.mk(proj), ret));
            ret = future;
        }
        let kind = fb.kind;
        out.push(
            FnPred {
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
