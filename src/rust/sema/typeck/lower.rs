//! Lowering of type expressions to the types of the checker.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::{Sema, TraitId};
use super::defs::*;
use super::infer::Infer;
use super::select::FN_ONCE;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::types::{TY_USIZE, TypeId};

pub(crate) struct Lower<'a> {
    pub sema: &'a mut Sema,
    pub scope: Rc<Scope>,
    /// Makes the variables for `_` and for omitted arguments, in a body.
    pub holes: Option<&'a mut Infer>,
    /// The function whose return type is lowered: each `impl Trait` in it is an opaque type.
    pub opaque_of: Option<DefId>,
    pub opaques: Vec<Rc<[Pred]>>,
    /// The type that [`OPAQUE_SELF`] names.
    opaque_self: Option<Ty>,
    /// The next path is part of an expression: if it has no arguments, all are variables, also
    /// those with defaults.
    pub in_expr: bool,
}

type PathArgs = (Vec<String>, Vec<GenericArg>);
type AssocArg = (Vec<String>, String, TypeExpr);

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
            Name::Int(k) => self.types.type_name(self.types.int_type(k)),
            Name::Adt(AdtId::Plain(id)) => self.types.type_name(id),
            Name::Adt(AdtId::Generic(g)) => self.generic_types[g.0 as usize].name.clone(),
            Name::Trait(FN_ONCE) => String::from("FnOnce"),
            Name::Trait(t) => self.traits[t.0 as usize].decl.name.clone(),
            Name::Def(d) => match self.def(d) {
                Def::Fn(f) => self.fn_sigs[f.0 as usize].name.clone(),
                Def::Extern(e) => self.extern_fns[e.0 as usize].name.clone(),
                Def::Free(g) => self.generic_fns[g.0 as usize].name.clone(),
                Def::Inherent(i, k) => match &self.generic_impls[i].block.items[k as usize].kind {
                    ItemKind::Fn(f) => f.name.clone(),
                    _ => String::new(),
                },
                Def::ImplMethod(i, k) => match &self.trait_impls[i].block.items[k as usize].kind {
                    ItemKind::Fn(f) => f.name.clone(),
                    _ => String::new(),
                },
                Def::Trait(t, k) => match &self.traits[t.0 as usize].decl.items[k as usize] {
                    TraitItem::Fn(f) => f.name.clone(),
                    _ => String::new(),
                },
                Def::Builtin(c, _) => alloc::format!("{c:?}"),
                Def::Ctor(..) => String::from("constructor"),
            },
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
            opaque_self: None,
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
            TypeExprKind::ImplFn(fb) => {
                return self.opaque(te.span, |s, ty, out| s.fn_bound(ty, fb, out));
            }
            TypeExprKind::ImplTrait(it) => {
                return self.opaque(te.span, |s, ty, out| {
                    s.bounds(ty, None, &it.bounds, &it.bound_args, &it.assoc_bounds, out)?;
                    s.where_bounds(&it.where_bounds, out)
                });
            }
            TypeExprKind::DynTrait(d) => self.dyn_ty(d, te.span)?,
            TypeExprKind::Qualified(q) => {
                let Some(path) = &q.trait_path else {
                    return self.assoc_ty(&q.self_ty, &q.assoc, &q.args, te.span);
                };
                let self_ty = self.ty(&q.self_ty)?;
                let trait_id = self.trait_id(path, te.span)?;
                let args = self.trait_args(trait_id, self_ty, &q.trait_args)?;
                let tr = TraitRef { trait_id, args };
                let declares = self.sema.declares_assoc_type(trait_id, &q.assoc);
                let declaring = match declares || !q.is_implied {
                    true => declares.then_some(tr),
                    false => self.declaring_trait(tr, &q.assoc)?,
                };
                let Some(tr) = declaring else {
                    let msg = "cannot find associated type";
                    let (name, path) = (&q.assoc, path.join("::"));
                    return self.err(te.span, alloc::format!("{msg} `{name}` in trait `{path}`"));
                };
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

    fn opaque(
        &mut self,
        span: Span,
        bounds: impl FnOnce(&mut Self, Ty, &mut Vec<Pred>) -> Res<()>,
    ) -> Res<Ty> {
        let Some(def) = self.opaque_of else {
            return self.err(span, String::from("`impl Trait` is not allowed here"));
        };
        let index = self.opaques.len();
        self.opaques.push(Rc::new([]));
        let args = self.scope.generics.identity(&mut self.sema.tys);
        let kind = TyKind::Opaque(def, index as u32, args.into());
        let ty = self.sema.tys.mk(kind);
        let outer = self.opaque_self.replace(ty);
        let mut out = Vec::new();
        bounds(self, ty, &mut out)?;
        self.opaque_self = outer;
        self.opaques[index] = out.into();
        Ok(ty)
    }

    fn dyn_ty(&mut self, d: &DynTraitTypeExpr, span: Span) -> Res<TyKind> {
        let (principal, mut assocs) = if let Some(fb) = &d.fn_bound {
            let params = self.list(&fb.params)?;
            let ret = self.ret(fb.ret.as_deref())?;
            (Principal::Fn(fb.kind, params, ret), Vec::new())
        } else {
            let tid = self.trait_id(&d.path, span)?;
            // The arguments cannot mention `Self`, for which the object has no name.
            let error = self.sema.tys.error;
            let args = self.trait_args(tid, error, &d.args)?;
            let mut assocs = Vec::new();
            for (name, te) in &d.assoc_bindings {
                assocs.push((self.sema.tys.symbol(name), self.ty(te)?));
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
            (Principal::Trait(tid, args[1..].to_vec()), assocs)
        };
        let tys = &self.sema.tys;
        assocs.sort_by(|a, b| tys.name(a.0).cmp(tys.name(b.0)));
        Ok(TyKind::Dyn(Rc::new(DynTy { principal, assocs })))
    }

    pub fn trait_id(&self, path: &[String], span: Span) -> Res<TraitId> {
        match self.sema.resolve_trait_path(path, self.scope.mod_id) {
            Some(t) => Ok(t),
            None => self.err(
                span,
                alloc::format!("cannot find trait `{}`", path.join("::")),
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
                (GenericParam::Const(_), None) => match &mut self.holes {
                    Some(infer) => Arg::Const(infer.fresh_const()),
                    None => return self.missing_generics(),
                },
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
        let self_ty = self.scope.self_ty;
        let self_ty = self_ty.and_then(|t| self.sema.type_id_of(t).ok());
        let mod_id = self.scope.mod_id;
        let (value, _) = self.sema.eval_const_expr(e, Some(ty), mod_id, self_ty)?;
        match value.as_i128() {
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
            if name == OPAQUE_SELF
                && let Some(t) = self.opaque_self
            {
                return Ok(t);
            }
            if let Some(Arg::Ty(t)) = self.find_param(name) {
                return Ok(t);
            }
        } else if let Some((last, owner)) = segs.split_last()
            && (owner.len() == 1 && (owner[0] == "Self" || self.find_param(&owner[0]).is_some()))
        {
            return self.assoc_ty(&TypeExpr::ident(&owner[0], span), last, args, span);
        }
        if args.is_empty()
            && let Some(id) = self.sema.resolve_type_path(segs, mod_id, None)
        {
            return Ok(self.sema.ty_of(id));
        }
        if let Some(gid) = self.sema.resolve_generic_type_path(segs, mod_id) {
            return self.nominal(gid, args);
        }
        if self.sema.resolve_trait_path(segs, mod_id).is_some() {
            let d = DynTraitTypeExpr {
                path: segs.to_vec(),
                args: args.to_vec(),
                assoc_bindings: Vec::new(),
                fn_bound: None,
            };
            let kind = self.dyn_ty(&d, span)?;
            return Ok(self.sema.tys.mk(kind));
        }
        self.err(
            span,
            alloc::format!("cannot find type `{}`", segs.join("::")),
        )
    }

    /// The generic struct, enum, union, or alias `gid` with the arguments `given`.
    pub fn nominal(&mut self, gid: GenericTypeId, given: &[GenericArg]) -> Res<Ty> {
        let tpl = Rc::clone(&self.sema.generic_types[gid.0 as usize]);
        let args = self.args(&tpl.generics, given, Vec::new(), |s| s.type_scope(gid))?;
        match &tpl.kind {
            GenericTypeKind::Alias(te) => {
                let (_, ty) = self.sema.alias(gid, te)?;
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
        if owner.as_ident() == Some("Self")
            && let Some(tr) = self.scope.self_trait.clone()
            && let Some(tr) = self.declaring_trait(tr, name)?
        {
            return self.projection(&tr, name, args);
        }
        for decls in self.scope.bounds.clone().iter().rev() {
            let own = decls.generics.iter().filter_map(|gp| match gp {
                GenericParam::Type(p) if owner.as_ident() == Some(&p.name) => Some(p),
                _ => None,
            });
            for p in own {
                if let (Some(fb), "Output") = (&p.fn_bound, name) {
                    return self.ret(fb.ret.as_deref());
                }
                for (path, targs) in p.declared_bounds() {
                    if let Some(tr) = self.bound_with(ty, path, targs, name, decls.mod_id)? {
                        return self.projection(&tr, name, args);
                    }
                }
            }
            for (lhs, path, targs) in &decls.where_bounds.traits {
                if owner.as_ident().is_some()
                    && lhs.as_ident() == owner.as_ident()
                    && let Some(tr) = self.bound_with(ty, path, targs, name, decls.mod_id)?
                {
                    return self.projection(&tr, name, args);
                }
            }
        }
        let msg = alloc::format!(
            "ambiguous associated type `{}::{name}`",
            self.sema.show_ty(ty)
        );
        self.err(span, msg)
    }

    /// The bound `ty: path<args>` or a supertrait of it, if that declares the type `name`.
    fn bound_with(
        &mut self,
        ty: Ty,
        path: &[String],
        args: &[GenericArg],
        name: &str,
        mod_id: usize,
    ) -> Res<Option<TraitRef>> {
        let Some(trait_id) = self.sema.resolve_trait_path(path, mod_id) else {
            return Ok(None);
        };
        let supers = self.sema.collect_supertraits(trait_id);
        if !supers
            .iter()
            .any(|&t| self.sema.declares_assoc_type(t, name))
        {
            return Ok(None);
        }
        let args = self.trait_args(trait_id, ty, args)?;
        self.declaring_trait(TraitRef { trait_id, args }, name)
    }

    /// `tr` or the supertrait of it that declares the associated type `name`.
    pub fn declaring_trait(&mut self, tr: TraitRef, name: &str) -> Res<Option<TraitRef>> {
        let mut open = alloc::vec![tr];
        let mut seen = 0;
        while seen < open.len() {
            let tr = open[seen].clone();
            seen += 1;
            if self.sema.declares_assoc_type(tr.trait_id, name) {
                return Ok(Some(tr));
            }
            let supers = self.sema.collect_supertraits(tr.trait_id);
            if !supers
                .iter()
                .any(|&t| self.sema.declares_assoc_type(t, name))
            {
                continue;
            }
            let supers = self.sema.trait_info(tr.trait_id)?.supers.clone();
            for p in supers.iter() {
                if let Pred::Trait(_) = p
                    && let Pred::Trait(sup) = p.subst(&mut self.sema.tys, &tr.args)
                    && !open.contains(&sup)
                {
                    open.push(sup);
                }
            }
        }
        Ok(None)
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

    pub fn param_bounds(&mut self, ty: Ty, p: &TypeGenericParam, out: &mut Vec<Pred>) -> Res<()> {
        let (traits, args) = (&p.trait_bounds, &p.trait_bound_args);
        self.bounds(ty, p.fn_bound.as_ref(), traits, args, &p.assoc_bounds, out)
    }

    /// Adds the bounds of `ty` that a declaration lists.
    pub fn bounds(
        &mut self,
        ty: Ty,
        fn_bound: Option<&FnBound>,
        traits: &[Vec<String>],
        with_args: &[PathArgs],
        assocs: &[AssocArg],
        out: &mut Vec<Pred>,
    ) -> Res<()> {
        if let Some(fb) = fn_bound {
            self.fn_bound(ty, fb, out)?;
        }
        let plain = traits
            .iter()
            .filter(|p| with_args.iter().all(|(q, _)| q != *p));
        let plain = plain.map(|p| (p, &[][..]));
        for (path, args) in with_args.iter().map(|(p, a)| (p, &a[..])).chain(plain) {
            if path.last().is_some_and(|s| s == "?Sized") {
                continue;
            }
            let trait_id = self.trait_id(path, Span::DUMMY)?;
            let args = self.trait_args(trait_id, ty, args)?;
            let tr = TraitRef { trait_id, args };
            for (_, name, te) in assocs.iter().filter(|(p, ..)| p == path) {
                let bound = self.ty(te)?;
                let Some(tr) = self.declaring_trait(tr.clone(), name)? else {
                    let msg = alloc::format!("associated type `{name}` not found for the trait");
                    return self.err(te.span, msg);
                };
                let proj = self.projection(&tr, name, &[])?;
                out.push(Pred::Proj(proj, bound));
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

    pub fn where_bounds(&mut self, w: &WhereBounds, out: &mut Vec<Pred>) -> Res<()> {
        for (i, (lhs, path, args)) in w.traits.iter().enumerate() {
            let ty = self.ty(lhs)?;
            if let ([name], [GenericArg::Type(te)]) = (&path[..], &args[..])
                && name == "__fn_bound"
                && let TypeExprKind::ImplFn(fb) = &te.kind
            {
                self.fn_bound(ty, fb, out)?;
                continue;
            }
            let same = |(l, p, _, _): &&(TypeExpr, Vec<String>, String, TypeExpr)| {
                p == path && l.span == lhs.span
            };
            let first = w.traits[..i]
                .iter()
                .all(|(l, p, _)| p != path || l.span != lhs.span);
            let assocs: Vec<AssocArg> = w
                .assocs
                .iter()
                .filter(same)
                .filter(|_| first)
                .map(|(_, p, n, t)| (p.clone(), n.clone(), t.clone()))
                .collect();
            let path = [path.clone()];
            let args: &[PathArgs] = &match args.is_empty() {
                true => Vec::new(),
                false => alloc::vec![(path[0].clone(), args.clone())],
            };
            self.bounds(ty, None, &path, args, &assocs, out)?;
        }
        Ok(())
    }
}
