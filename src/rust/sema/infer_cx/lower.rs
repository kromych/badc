//! Lowering of type expressions, and of the bounds of generic parameters, to inference types.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::super::{Sema, SubstEnv, TraitId};
use super::traits::{Obligation, TraitPredicate};
use super::{
    FnPtrAbi, InferArg, InferConst, InferCx, InferSubst, InferTy, InferTyId, resolve_prim_name,
};

/// The nesting of type expressions, aliases included, that is followed.
const MAX_DEPTH: u32 = 64;

pub(crate) type WhereTraitBound = (TypeExpr, Vec<String>, Vec<GenericArg>);

/// Generic parameters and their where clauses, as declared.
#[derive(Debug, Clone)]
pub(crate) enum ParamDecl {
    Impl(Rc<ImplBlock>),
    Own(Rc<(Vec<GenericParam>, Vec<WhereTraitBound>)>),
}

/// What is being lowered and can refer to itself only by mistake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Open {
    Alias(GenericTypeId),
    Assoc(Option<TraitId>, String, String),
}

/// Where a type expression is written: its module, the type that `Self` names, and the
/// arguments of the generic parameters. An empty substitution stands for the body being
/// checked, whose parameters `Sema` knows.
#[derive(Clone, Copy)]
pub(crate) struct Scope<'s> {
    pub mod_id: usize,
    pub self_ty: Option<InferTyId>,
    pub subst: &'s InferSubst,
    depth: u32,
}

impl<'s> Scope<'s> {
    pub(crate) fn new(mod_id: usize, self_ty: Option<InferTyId>, subst: &'s InferSubst) -> Self {
        Scope {
            mod_id,
            self_ty,
            subst,
            depth: 0,
        }
    }
}

impl InferSubst {
    /// The arguments `args` of the parameters `generics`.
    pub(super) fn of_params(generics: &[GenericParam], args: &[InferArg]) -> Self {
        let mut subst = InferSubst::default();
        for (gp, &arg) in generics.iter().zip(args) {
            subst.bind(gp, arg);
        }
        subst.declare(generics, &[]);
        subst
    }

    pub(super) fn bind(&mut self, gp: &GenericParam, arg: InferArg) {
        match (gp, arg) {
            (GenericParam::Type(tp), InferArg::Type(ty)) => {
                self.types.insert(tp.name.clone(), ty);
            }
            (GenericParam::Const(cp), InferArg::Const(c)) => {
                self.consts.insert(cp.name.clone(), c);
            }
            _ => {}
        }
    }

    /// Records the declaration of parameters: their bounds decide which trait `T::Assoc` names.
    pub(super) fn declare(&mut self, generics: &[GenericParam], bounds: &[WhereTraitBound]) {
        let matters = |gp: &GenericParam| match gp {
            GenericParam::Type(tp) => !tp.trait_bounds.is_empty(),
            GenericParam::Const(_) => true,
        };
        if !bounds.is_empty() || generics.iter().any(matters) {
            let decl = Rc::new((generics.to_vec(), bounds.to_vec()));
            self.decls.push(ParamDecl::Own(decl));
        }
    }

    fn is_empty(&self) -> bool {
        self.types.is_empty() && self.consts.is_empty() && self.self_trait_id.is_none()
    }

    fn declarations(&self) -> impl Iterator<Item = (&[GenericParam], &[WhereTraitBound])> {
        self.decls.iter().map(|decl| match decl {
            ParamDecl::Impl(b) => (&b.generics[..], &b.where_trait_bounds[..]),
            ParamDecl::Own(d) => (&d.0[..], &d.1[..]),
        })
    }

    /// The bounds declared on the type parameter `param`, or on `Self` in a where clause.
    fn bounds_of(&self, param: &str) -> Vec<(Vec<String>, Vec<GenericArg>)> {
        let mut found = Vec::new();
        for (generics, bounds) in self.declarations() {
            for gp in generics {
                if let GenericParam::Type(tp) = gp
                    && tp.name == param
                {
                    let declared = tp.declared_bounds();
                    found.extend(declared.map(|(path, args)| (path.clone(), args.to_vec())));
                }
            }
            for (ty, path, args) in bounds {
                if ty.as_ident() == Some(param) {
                    found.push((path.clone(), args.clone()));
                }
            }
        }
        found
    }

    fn const_param_ty(&self, name: &str) -> Option<TypeExpr> {
        self.declarations()
            .flat_map(|(generics, _)| generics)
            .find_map(|gp| match gp {
                GenericParam::Const(cp) if cp.name == name => Some(cp.ty.clone()),
                _ => None,
            })
    }
}

impl InferCx {
    pub(crate) fn lower_type_expr(
        &mut self,
        sema: &mut Sema,
        te: &TypeExpr,
        mod_id: usize,
        self_ty: Option<InferTyId>,
        subst: &InferSubst,
    ) -> InferTyId {
        self.lower_ty(sema, te, Scope::new(mod_id, self_ty, subst))
    }

    pub(super) fn lower_ty(
        &mut self,
        sema: &mut Sema,
        te: &TypeExpr,
        mut scope: Scope<'_>,
    ) -> InferTyId {
        if scope.depth >= MAX_DEPTH {
            return self.fresh_ty_var();
        }
        scope.depth += 1;
        match &te.kind {
            TypeExprKind::Impl(_) | TypeExprKind::Dyn(_) | TypeExprKind::Infer => {
                self.fresh_ty_var()
            }
            TypeExprKind::Never => self.concrete(TY_NEVER),
            TypeExprKind::Tuple(elems) if elems.is_empty() => self.concrete(TY_UNIT),
            TypeExprKind::Tuple(elems) => {
                let elems = elems.iter().map(|e| self.lower_ty(sema, e, scope));
                let elems = elems.collect();
                self.alloc(InferTy::Tuple(elems))
            }
            TypeExprKind::Ref { mutable, inner } => {
                let inner = self.lower_ty(sema, inner, scope);
                self.alloc(InferTy::Ref {
                    mutable: *mutable,
                    inner,
                })
            }
            TypeExprKind::Ptr { mutable, inner } => {
                let inner = self.lower_ty(sema, inner, scope);
                self.alloc(InferTy::Ptr {
                    mutable: *mutable,
                    inner,
                })
            }
            TypeExprKind::Slice(inner) => {
                let inner = self.lower_ty(sema, inner, scope);
                self.alloc(InferTy::Slice(inner))
            }
            TypeExprKind::Array(elem, len) => {
                let elem = self.lower_ty(sema, elem, scope);
                let len = self.lower_const(sema, len, TY_USIZE, scope);
                self.alloc(InferTy::Array { elem, len })
            }
            TypeExprKind::FnPtr(fp) => {
                let (params, ret) = self.lower_sig(sema, &fp.params, fp.ret.as_deref(), scope);
                self.alloc(InferTy::FnSig {
                    params,
                    ret,
                    ptr: Some(FnPtrAbi {
                        is_c_abi: is_c_abi(fp.abi.as_deref()),
                        is_variadic: fp.is_variadic,
                    }),
                })
            }
            TypeExprKind::ImplFn(fb) => {
                let sig = self.lower_sig(sema, &fb.params, fb.ret.as_deref(), scope);
                self.alloc(InferTy::Opaque {
                    bounds: Vec::new(),
                    fn_sig: Some(sig),
                    underlying: None,
                })
            }
            TypeExprKind::ImplTrait(it) => self.lower_impl_trait(sema, it, scope),
            TypeExprKind::DynTrait(dt) => self.lower_dyn_trait(sema, te, dt, scope),
            TypeExprKind::Qualified(q) => self.lower_qualified(sema, q, scope),
            TypeExprKind::Path { segs, args } => self.lower_path(sema, te, segs, args, scope),
        }
    }

    pub(super) fn lower_sig(
        &mut self,
        sema: &mut Sema,
        params: &[TypeExpr],
        ret: Option<&TypeExpr>,
        scope: Scope<'_>,
    ) -> (Vec<InferTyId>, InferTyId) {
        let params = params
            .iter()
            .map(|p| self.lower_ty(sema, p, scope))
            .collect();
        let ret = match ret {
            Some(te) => self.lower_ty(sema, te, scope),
            None => self.concrete(TY_UNIT),
        };
        (params, ret)
    }

    fn lower_impl_trait(
        &mut self,
        sema: &mut Sema,
        it: &ImplTraitTypeExpr,
        scope: Scope<'_>,
    ) -> InferTyId {
        let self_ty = self.fresh_ty_var();
        let mut bounds = Vec::new();
        for path in &it.bounds {
            let Some(trait_id) = sema.resolve_trait_path(path, scope.mod_id) else {
                continue;
            };
            let args = it.bound_args.iter().find(|(p, _)| p == path);
            let args = args.map_or(&[][..], |(_, a)| a);
            let args = self.lower_trait_args(sema, trait_id, args, self_ty, scope);
            let eqs = it.assoc_bounds.iter().filter(|(p, _, _)| p == path);
            let assoc_eqs = eqs
                .map(|(_, name, te)| (name.clone(), self.lower_ty(sema, te, scope)))
                .collect();
            bounds.push(TraitPredicate {
                self_ty,
                trait_id,
                args,
                assoc_eqs,
            });
        }
        self.alloc(InferTy::Opaque {
            bounds,
            fn_sig: None,
            underlying: None,
        })
    }

    fn lower_dyn_trait(
        &mut self,
        sema: &mut Sema,
        te: &TypeExpr,
        dt: &DynTraitTypeExpr,
        scope: Scope<'_>,
    ) -> InferTyId {
        let known = self.in_scope(sema, scope, |sema, self_ty| {
            sema.resolve_type(te, scope.mod_id, self_ty).ok()
        });
        if let Some(ct) = known {
            return self.concrete(ct);
        }
        let fn_sig = dt
            .fn_bound
            .as_ref()
            .map(|fb| self.lower_sig(sema, &fb.params, fb.ret.as_deref(), scope));
        let mut bounds = Vec::new();
        if let Some(trait_id) = sema.resolve_trait_path(&dt.path, scope.mod_id) {
            let self_ty = self.fresh_ty_var();
            let args = self.lower_trait_args(sema, trait_id, &dt.args, self_ty, scope);
            let eqs = dt.assoc_bindings.iter();
            let assoc_eqs = eqs
                .map(|(name, te)| (name.clone(), self.lower_ty(sema, te, scope)))
                .collect();
            bounds.push(TraitPredicate {
                self_ty,
                trait_id,
                args,
                assoc_eqs,
            });
        }
        if bounds.is_empty() && fn_sig.is_none() {
            return self.fresh_ty_var();
        }
        self.alloc(InferTy::Opaque {
            bounds,
            fn_sig,
            underlying: None,
        })
    }

    fn lower_qualified(
        &mut self,
        sema: &mut Sema,
        q: &QualifiedTypeExpr,
        scope: Scope<'_>,
    ) -> InferTyId {
        let ty = self.lower_ty(sema, &q.self_ty, scope);
        let declared = match &q.trait_path {
            Some(path) => sema.resolve_trait_path(path, scope.mod_id).map(|tid| {
                (
                    tid,
                    self.lower_trait_args(sema, tid, &q.trait_args, ty, scope),
                )
            }),
            None => q
                .self_ty
                .as_ident()
                .and_then(|param| self.assoc_trait(sema, param, ty, &q.assoc, scope)),
        };
        self.lower_projection(sema, ty, declared, &q.assoc, &q.args, scope)
    }

    fn lower_path(
        &mut self,
        sema: &mut Sema,
        te: &TypeExpr,
        segs: &[String],
        args: &[GenericArg],
        scope: Scope<'_>,
    ) -> InferTyId {
        let param = |name: &String| match name.as_str() {
            "Self" => scope.self_ty,
            name => scope.subst.types.get(name).copied(),
        };
        match segs {
            [name] if args.is_empty() => {
                if let Some(ty) = param(name) {
                    return ty;
                }
                if let Some(ty) = resolve_prim_name(name) {
                    return self.concrete(ty);
                }
            }
            [base, assoc] if let Some(ty) = param(base) => {
                let declared = self.assoc_trait(sema, base, ty, assoc, scope);
                return self.lower_projection(sema, ty, declared, assoc, args, scope);
            }
            _ => {}
        }
        if let Some(gid) = sema.resolve_generic_type_path(segs, scope.mod_id) {
            return self.lower_generic_path(sema, gid, args, scope);
        }
        let resolve = |sema: &mut Sema, self_ty| {
            if args.is_empty()
                && let Some(ct) = sema.resolve_type_path(segs, scope.mod_id, self_ty)
            {
                return Some(ct);
            }
            sema.resolve_type(te, scope.mod_id, self_ty).ok()
        };
        let hides_param = segs
            .first()
            .is_some_and(|s| sema.lookup_subst_type(s).is_some());
        let known = if hides_param {
            self.in_scope(sema, scope, resolve)
        } else {
            let self_ty = scope.self_ty.and_then(|t| self.known_type(sema, t));
            resolve(sema, self_ty)
        };
        match known {
            Some(ct) => self.concrete(ct),
            None => self.fresh_ty_var(),
        }
    }

    /// The instance of the generic type or alias `gid`; the arguments left out take their
    /// defaults, or are open.
    fn lower_generic_path(
        &mut self,
        sema: &mut Sema,
        gid: GenericTypeId,
        args: &[GenericArg],
        scope: Scope<'_>,
    ) -> InferTyId {
        let tpl = &sema.generic_types[gid.0 as usize];
        let (mod_id, generics) = (tpl.mod_id, tpl.generics.clone());
        let alias = match &tpl.kind {
            GenericTypeKind::Alias(te) => Some(te.clone()),
            _ => None,
        };
        let mut args = self.lower_generic_args(sema, args, &generics, scope);
        let mut subst = self.complete_args(sema, &generics, &mut args, mod_id, None, scope.depth);
        let Some(te) = alias else {
            return self.alloc(InferTy::Adt { gid, args });
        };
        let open = Open::Alias(gid);
        if self.open.contains(&open) {
            return self.fresh_ty_var();
        }
        self.open.push(open);
        subst.declare(&generics, &[]);
        let target = Scope {
            mod_id,
            self_ty: None,
            subst: &subst,
            depth: scope.depth,
        };
        let ty = self.lower_ty(sema, &te, target);
        self.open.pop();
        ty
    }

    fn lower_projection(
        &mut self,
        sema: &mut Sema,
        self_ty: InferTyId,
        declared: Option<(TraitId, Vec<InferArg>)>,
        assoc: &str,
        args: &[GenericArg],
        scope: Scope<'_>,
    ) -> InferTyId {
        let target = self.fresh_ty_var();
        let (trait_id, trait_args) = match declared {
            Some((tid, args)) => (Some(tid), args),
            None => (None, Vec::new()),
        };
        let assoc = String::from(assoc);
        let projection = if args.is_empty() {
            Obligation::Projection {
                target,
                self_ty,
                trait_id,
                trait_args,
                assoc,
            }
        } else {
            Obligation::GatProjection {
                target,
                self_ty,
                trait_id,
                trait_args,
                assoc,
                assoc_args: self.lower_generic_args(sema, args, &[], scope),
            }
        };
        self.register(projection);
        target
    }

    /// The trait that `base::assoc` refers to, with its arguments: the one that declares
    /// `assoc` among the trait `Self` belongs to or the bounds of `base`, and their supertraits.
    fn assoc_trait(
        &mut self,
        sema: &mut Sema,
        base: &str,
        ty: InferTyId,
        assoc: &str,
        scope: Scope<'_>,
    ) -> Option<(TraitId, Vec<InferArg>)> {
        let of_self = scope.subst.self_trait_id.filter(|_| base == "Self");
        let open = Open::Assoc(of_self, String::from(base), String::from(assoc));
        if self.open.contains(&open) {
            return None;
        }
        self.open.push(open);
        let found = self.find_assoc_trait(sema, base, ty, assoc, of_self, scope);
        self.open.pop();
        found
    }

    fn find_assoc_trait(
        &mut self,
        sema: &mut Sema,
        base: &str,
        ty: InferTyId,
        assoc: &str,
        of_self: Option<TraitId>,
        scope: Scope<'_>,
    ) -> Option<(TraitId, Vec<InferArg>)> {
        if let Some(trait_id) = of_self {
            let args = scope.subst.self_trait_args.clone();
            let bound = TraitPredicate::new(ty, trait_id, args);
            if let Some(found) = self.declaring_trait(sema, &bound, assoc) {
                return Some(found);
            }
        }
        for (path, args) in scope.subst.bounds_of(base) {
            let Some(trait_id) = sema.resolve_trait_path(&path, scope.mod_id) else {
                continue;
            };
            let traits = sema.collect_supertraits(trait_id);
            if traits.iter().any(|&t| sema.declares_assoc_type(t, assoc)) {
                let args = self.lower_trait_args(sema, trait_id, &args, ty, scope);
                let bound = TraitPredicate::new(ty, trait_id, args);
                return self.declaring_trait(sema, &bound, assoc);
            }
        }
        None
    }

    /// The trait that declares the associated type `assoc` among that of `bound` and its
    /// supertraits, with its arguments.
    pub(super) fn declaring_trait(
        &mut self,
        sema: &mut Sema,
        bound: &TraitPredicate,
        assoc: &str,
    ) -> Option<(TraitId, Vec<InferArg>)> {
        if sema.declares_assoc_type(bound.trait_id, assoc) {
            return Some((bound.trait_id, bound.args.clone()));
        }
        let mut supers = Vec::new();
        self.expand_bound_supertraits(sema, bound, &mut supers);
        supers
            .into_iter()
            .find(|p| sema.declares_assoc_type(p.trait_id, assoc))
            .map(|p| (p.trait_id, p.args))
    }

    /// Lowers `args`, written for the parameters `generics`. A name given for a constant
    /// parameter is parsed as a type.
    fn lower_generic_args(
        &mut self,
        sema: &mut Sema,
        args: &[GenericArg],
        generics: &[GenericParam],
        scope: Scope<'_>,
    ) -> Vec<InferArg> {
        let mut lowered = Vec::with_capacity(args.len());
        for (i, arg) in args.iter().enumerate() {
            lowered.push(match (arg, generics.get(i)) {
                (_, Some(GenericParam::Const(cp))) => {
                    InferArg::Const(self.lower_const_arg(sema, arg, Some(&cp.ty), scope))
                }
                (GenericArg::Type(te), _) => InferArg::Type(self.lower_ty(sema, te, scope)),
                (GenericArg::Const(_), None) => {
                    InferArg::Const(self.lower_const_arg(sema, arg, None, scope))
                }
                (GenericArg::Const(_), Some(_)) => InferArg::Type(self.fresh_ty_var()),
            });
        }
        lowered
    }

    /// The arguments of `trait_id` in a bound on `bounded`. Those left out take their defaults.
    pub(super) fn lower_trait_args(
        &mut self,
        sema: &mut Sema,
        trait_id: TraitId,
        args: &[GenericArg],
        bounded: InferTyId,
        scope: Scope<'_>,
    ) -> Vec<InferArg> {
        let tr = &sema.traits[trait_id.0 as usize];
        if tr.decl.generics.is_empty() {
            return Vec::new();
        }
        let (mod_id, generics) = (tr.mod_id, tr.decl.generics.clone());
        let mut args = self.lower_generic_args(sema, args, &generics, scope);
        if args.len() < generics.len() {
            self.complete_args(
                sema,
                &generics,
                &mut args,
                mod_id,
                Some(bounded),
                scope.depth,
            );
        }
        args
    }

    /// Adds the defaults of the parameters that `args` leaves out, or open arguments.
    fn complete_args(
        &mut self,
        sema: &mut Sema,
        generics: &[GenericParam],
        args: &mut Vec<InferArg>,
        mod_id: usize,
        self_ty: Option<InferTyId>,
        depth: u32,
    ) -> InferSubst {
        let mut subst = InferSubst::default();
        for (i, gp) in generics.iter().enumerate() {
            if i >= args.len() {
                let scope = Scope {
                    mod_id,
                    self_ty,
                    subst: &subst,
                    depth,
                };
                args.push(match gp {
                    GenericParam::Type(tp) => InferArg::Type(match &tp.default {
                        Some(te) => self.lower_ty(sema, te, scope),
                        None => self.fresh_ty_var(),
                    }),
                    GenericParam::Const(cp) => InferArg::Const(match &cp.default {
                        Some(e) => {
                            let ty = self.const_param_type(sema, Some(&cp.ty), scope);
                            self.lower_const(sema, e, ty, scope)
                        }
                        None => self.fresh_const_var(),
                    }),
                });
            }
            subst.bind(gp, args[i]);
        }
        subst
    }

    /// The parameters of the trait of `bound`, as its declaration sees them.
    pub(super) fn trait_subst(&mut self, sema: &mut Sema, bound: &TraitPredicate) -> InferSubst {
        let generics = sema.traits[bound.trait_id.0 as usize].decl.generics.clone();
        let mut args = bound.args.clone();
        while let Some(gp) = generics.get(args.len()) {
            args.push(match gp {
                GenericParam::Type(_) => InferArg::Type(self.fresh_ty_var()),
                GenericParam::Const(_) => InferArg::Const(self.fresh_const_var()),
            });
        }
        let mut subst = InferSubst::of_params(&generics, &args);
        subst.self_trait_id = Some(bound.trait_id);
        subst.self_trait_args = args;
        subst
    }

    /// Adds the supertraits of `bound` to `out`, with their arguments and the associated types
    /// that `bound` or its trait fixes.
    pub(crate) fn expand_bound_supertraits(
        &mut self,
        sema: &mut Sema,
        bound: &TraitPredicate,
        out: &mut Vec<TraitPredicate>,
    ) {
        self.add_supertraits(sema, bound, &mut Vec::new(), out);
    }

    fn add_supertraits(
        &mut self,
        sema: &mut Sema,
        bound: &TraitPredicate,
        open: &mut Vec<TraitId>,
        out: &mut Vec<TraitPredicate>,
    ) {
        let tr = &sema.traits[bound.trait_id.0 as usize];
        if tr.decl.supertraits.is_empty() || open.contains(&bound.trait_id) {
            return;
        }
        let mod_id = tr.mod_id;
        let with_args = tr.decl.supertrait_bound_args.clone();
        let mut supers = tr.decl.supertraits.clone();
        supers.retain(|p| with_args.iter().all(|(q, _)| q != p));
        let supers = with_args
            .into_iter()
            .chain(supers.into_iter().map(|p| (p, Vec::new())));
        let fixed = tr.decl.supertrait_assocs.clone();
        let subst = self.trait_subst(sema, bound);
        let scope = Scope::new(mod_id, Some(bound.self_ty), &subst);
        open.push(bound.trait_id);
        for (path, args) in supers {
            let Some(trait_id) = sema.resolve_trait_path(&path, mod_id) else {
                continue;
            };
            let args = self.lower_trait_args(sema, trait_id, &args, bound.self_ty, scope);
            if out.iter().any(|p| p.trait_id == trait_id && p.args == args) {
                continue;
            }
            let mut found = TraitPredicate::new(bound.self_ty, trait_id, args);
            for (_, name, te) in &fixed {
                if sema.declares_assoc_type(trait_id, name) {
                    let ty = self.lower_ty(sema, te, scope);
                    found.assoc_eqs.push((name.clone(), ty));
                }
            }
            let inherited = bound.assoc_eqs.iter();
            found.assoc_eqs.extend(
                inherited
                    .filter(|(name, _)| !sema.declares_assoc_type(bound.trait_id, name))
                    .cloned(),
            );
            out.push(found.clone());
            self.add_supertraits(sema, &found, open, out);
        }
        open.pop();
    }

    /// The type `ty` stands for, if no part of it is open.
    pub(super) fn known_type(&mut self, sema: &mut Sema, ty: InferTyId) -> Option<TypeId> {
        let ty = self.resolve_shallow(ty);
        match self.node(ty) {
            InferTy::Concrete(ct)
            | InferTy::Opaque {
                underlying: Some(ct),
                ..
            } => Some(*ct),
            _ if self.has_unresolved_var(ty) => None,
            _ => self.materialize(sema, ty, Span::DUMMY),
        }
    }

    /// Evaluates `f`, which receives the type of `Self`, with the known parameters of `scope`
    /// in place of those of the body being checked.
    fn in_scope<T>(
        &mut self,
        sema: &mut Sema,
        scope: Scope<'_>,
        f: impl FnOnce(&mut Sema, Option<TypeId>) -> T,
    ) -> T {
        let self_ty = scope.self_ty.and_then(|t| self.known_type(sema, t));
        if scope.subst.is_empty() {
            return f(sema, self_ty);
        }
        let mut env = SubstEnv::default();
        for (name, &ty) in &scope.subst.types {
            if let Some(ct) = self.known_type(sema, ty) {
                env.types.insert(name.clone(), ct);
            }
        }
        for (name, &c) in &scope.subst.consts {
            if let InferConst::Concrete(v) = self.resolve_const(c) {
                let te = scope.subst.const_param_ty(name);
                let ty = te.and_then(|te| sema.resolve_type(&te, scope.mod_id, None).ok());
                env.consts.insert(name.clone(), (v, ty.unwrap_or(TY_USIZE)));
            }
        }
        sema.push_subst(env);
        let result = f(sema, self_ty);
        sema.pop_subst();
        result
    }

    fn const_param_type(
        &mut self,
        sema: &mut Sema,
        declared: Option<&TypeExpr>,
        scope: Scope<'_>,
    ) -> TypeId {
        declared
            .and_then(|te| sema.resolve_type(te, scope.mod_id, None).ok())
            .unwrap_or(TY_USIZE)
    }

    fn lower_const_arg(
        &mut self,
        sema: &mut Sema,
        arg: &GenericArg,
        declared: Option<&TypeExpr>,
        scope: Scope<'_>,
    ) -> InferConst {
        let ty = self.const_param_type(sema, declared, scope);
        match arg {
            GenericArg::Const(e) => self.lower_const(sema, e, ty, scope),
            GenericArg::Type(TypeExpr {
                kind: TypeExprKind::Path { segs, args },
                span,
            }) if args.is_empty() => {
                let name = Expr {
                    kind: ExprKind::Path {
                        segs: segs.clone(),
                        args: PathArgs::EMPTY,
                    },
                    span: *span,
                };
                self.lower_const(sema, &name, ty, scope)
            }
            GenericArg::Type(_) => self.fresh_const_var(),
        }
    }

    /// Lowers an argument given for a constant parameter.
    pub(crate) fn lower_generic_const_arg(
        &mut self,
        sema: &mut Sema,
        arg: &GenericArg,
        mod_id: usize,
        subst: &InferSubst,
    ) -> InferConst {
        self.lower_const_arg(sema, arg, None, Scope::new(mod_id, None, subst))
    }

    pub(crate) fn lower_const_expr(
        &mut self,
        sema: &mut Sema,
        e: &Expr,
        mod_id: usize,
        subst: &InferSubst,
    ) -> InferConst {
        self.lower_const(sema, e, TY_USIZE, Scope::new(mod_id, None, subst))
    }

    fn lower_const(
        &mut self,
        sema: &mut Sema,
        e: &Expr,
        ty: TypeId,
        scope: Scope<'_>,
    ) -> InferConst {
        if let ExprKind::Path { segs, args } = &e.kind
            && let [name] = &segs[..]
            && args.parent_ty_args().is_empty()
            && args.ty_args().is_empty()
            && let Some(&c) = scope.subst.consts.get(name)
        {
            return c;
        }
        if let ExprKind::Block { block, .. } = &e.kind
            && block.stmts.is_empty()
            && let Some(tail) = &block.tail
        {
            return self.lower_const(sema, tail, ty, scope);
        }
        let value = self.in_scope(sema, scope, |sema, self_ty| {
            sema.eval_const_expr(e, Some(ty), scope.mod_id, self_ty)
        });
        match value.ok().and_then(|(v, _)| v.as_i128()) {
            Some(v) => InferConst::Concrete(v),
            None => self.fresh_const_var(),
        }
    }
}
