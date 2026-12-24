//! Types of the values and places that path, field, index, and dereference expressions name.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::types::*;

use super::super::generics::GenericTypeKind;
use super::env::Env;
use super::solve_expr::LocalConstraintSolver;
use super::solve_path::Site;
use super::{InferArg, InferSubst, InferTy, InferTyId};

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    /// The type of the value a path names, given its explicit type arguments in `args`.
    pub(super) fn infer_path(
        &mut self,
        segs: &[String],
        args: &PathArgs,
        env: &Env,
        site: Site<'_>,
    ) -> Option<InferTyId> {
        if let [name] = segs
            && args.is_empty()
        {
            if let Some(t) = env.get(name) {
                return Some(t);
            }
            if let Some((_, t)) = self.bc.lookup_local(name) {
                return Some(self.lower_local_var(name, t));
            }
        }
        if args.is_empty() {
            let (mod_id, self_ty) = (self.bc.mod_id, self.bc.self_ty);
            let sema = &self.bc.sema;
            let ty = match sema.resolve_const_path(segs, mod_id, self_ty) {
                Some((_, ty)) => Some(ty),
                None => sema.resolve_static_path(segs, mod_id).map(|(_, ty)| ty),
            };
            if let Some(ty) = ty {
                return Some(self.cx.concrete(ty));
            }
        }
        if let Some(t) = self.fn_item_ty(segs, args.parent_ty_args(), site) {
            return Some(t);
        }
        let explicit = if args.ty_args().is_empty() {
            args.parent_ty_args()
        } else {
            args.ty_args()
        };
        if let Some(t) = self.unit_value_ty(segs, explicit) {
            return Some(t);
        }
        let (name, owner) = segs.split_last().filter(|(_, o)| !o.is_empty())?;
        let self_ty = self.lower_path_type(owner, args.parent_ty_args())?;
        self.assoc_const_ty(self_ty, name)
    }

    /// The type of the value `<T>::item` or `<T as Trait>::item` names.
    pub(super) fn infer_qualified(
        &mut self,
        qp: &QualifiedPathExpr,
        site: Site<'_>,
    ) -> Option<InferTyId> {
        let self_ty = self.lower_local_type(&qp.self_ty);
        let item = match &qp.trait_path {
            Some(path) => {
                let tid = self.bc.sema.resolve_trait_path(path, self.bc.mod_id)?;
                self.supertrait_item(tid, &qp.trait_args, &qp.item, self_ty)
            }
            None => self.assoc_item(self_ty, &qp.item),
        };
        match item {
            Some(item) => {
                let (params, ret) = self.item_sig(item, site);
                Some(self.fn_sig_ty(params, ret))
            }
            None => self.assoc_const_ty(self_ty, &qp.item),
        }
    }

    /// The type of a unit struct or unit variant.
    fn unit_value_ty(&mut self, segs: &[String], explicit: &[GenericArg]) -> Option<InferTyId> {
        let adt = self.resolve_pat_adt(segs)?;
        if Self::pat_adt_arity(&adt) != 0 {
            return None;
        }
        self.apply_explicit_args(adt.ty, explicit);
        Some(adt.ty)
    }

    /// Equates the arguments of `ty` with those a path spells out.
    pub(super) fn apply_explicit_args(&mut self, ty: InferTyId, explicit: &[GenericArg]) {
        let InferTy::Adt { args, .. } = self.cx.node(ty).clone() else {
            return;
        };
        for (ga, arg) in explicit.iter().zip(args) {
            match (ga, arg) {
                (GenericArg::Type(te), InferArg::Type(v)) => {
                    let t = self.lower_local_type(te);
                    self.try_unify(v, t);
                }
                (_, InferArg::Const(v)) => {
                    let mod_id = self.bc.mod_id;
                    let none = InferSubst::default();
                    let c = self
                        .cx
                        .lower_generic_const_arg(self.bc.sema, ga, mod_id, &none);
                    let _ = self.cx.unify_const(v, c);
                }
                _ => {}
            }
        }
    }

    /// The type of the associated constant `name` of `self_ty`.
    fn assoc_const_ty(&mut self, self_ty: InferTyId, name: &str) -> Option<InferTyId> {
        if let Some(ct) = self.concrete_of(self_ty)
            && let Some(&(_, ty)) = self.bc.sema.get_inherent_const(ct, name)
        {
            return Some(self.cx.concrete(ty));
        }
        if let InferTy::Adt { gid, .. } = *self.cx.node(self.cx.resolve_shallow(self_ty)) {
            let gid = self.bc.sema.unwrap_generic_type_alias(gid);
            self.bc.sema.sync_generic_impl_index();
            let impls = self.bc.sema.generic_impls_by_gid.get(&gid).cloned();
            for idx in impls.unwrap_or_default() {
                let imp = self.bc.sema.generic_impls[idx].clone();
                let Some(te) = imp.block.items.iter().find_map(|it| match &it.kind {
                    ItemKind::Const(c) if c.name == name => Some(&c.ty),
                    _ => None,
                }) else {
                    continue;
                };
                let snap = self.cx.snapshot_light();
                let mut subst = InferSubst::default();
                self.instantiate_generics(&imp.block.generics, &[], &[], &mut subst);
                let target = &imp.block.target;
                let imp_self =
                    self.cx
                        .lower_type_expr(self.bc.sema, target, imp.mod_id, None, &subst);
                if self.try_unify(imp_self, self_ty) {
                    return Some(self.cx.lower_type_expr(
                        self.bc.sema,
                        te,
                        imp.mod_id,
                        Some(imp_self),
                        &subst,
                    ));
                }
                self.cx.rollback_light(snap);
            }
        }
        self.bc.sema.sync_traits_method_index();
        let tids = self.bc.sema.traits_by_const_name.get(name).cloned();
        for tid in tids.unwrap_or_default() {
            if !self.may_implement(self_ty, tid) {
                continue;
            }
            let tr = self.bc.sema.traits[tid.0 as usize].clone();
            let te = tr.decl.items.iter().find_map(|it| match it {
                TraitItem::Const { name: n, ty, .. } if n == name => Some(ty),
                _ => None,
            })?;
            let mut subst = InferSubst {
                self_trait_id: Some(tid),
                ..Default::default()
            };
            subst.self_trait_args =
                self.instantiate_generics(&tr.decl.generics, &[], &[], &mut subst.clone());
            return Some(self.cx.lower_type_expr(
                self.bc.sema,
                te,
                tr.mod_id,
                Some(self_ty),
                &subst,
            ));
        }
        None
    }

    /// One dereference of `ty`: the referent, or the target of its `Deref` impl.
    pub(super) fn deref_step(&mut self, ty: InferTyId) -> Option<InferTyId> {
        let ty = self.cx.resolve_shallow(ty);
        match *self.cx.node(ty) {
            InferTy::Ref { inner, .. } => Some(inner),
            InferTy::Adt { .. } => self.step_infer_deref(ty),
            _ => {
                let ct = self.concrete_of(ty)?;
                if matches!(self.bc.sema.types.get(ct), TypeKind::Ptr { .. }) {
                    return None;
                }
                self.step_concrete_deref(ct)
            }
        }
    }

    /// The type of `*e` for an `e` of type `ty`.
    pub(super) fn deref_ty(&mut self, ty: InferTyId) -> Option<InferTyId> {
        match self.pointee(ty) {
            Some(inner) => Some(inner),
            None => self.deref_step(ty),
        }
    }

    /// The type of `field` in `ty` or in what `ty` dereferences to.
    pub(super) fn field_ty(&mut self, ty: InferTyId, field: &FieldName) -> Option<InferTyId> {
        if matches!(field, FieldName::Named(f) if f == "await") {
            return Some(self.project_await_output(ty));
        }
        self.autoderef_steps(ty)
            .into_iter()
            .find_map(|step| self.own_field_ty(step, field))
    }

    fn own_field_ty(&mut self, ty: InferTyId, field: &FieldName) -> Option<InferTyId> {
        if let Some(elems) = self.tuple_elem_tys(ty) {
            return match field {
                FieldName::Index(i) => elems.get(*i as usize).copied(),
                FieldName::Named(_) => None,
            };
        }
        if let Some(ct) = self.concrete_of(ty) {
            let fields = match self.bc.sema.types.get(ct) {
                TypeKind::Struct(st) => &st.fields,
                TypeKind::Union(ut) => &ut.fields,
                _ => return None,
            };
            let f = match field {
                FieldName::Named(n) => fields.iter().find(|f| f.name == *n),
                FieldName::Index(i) => fields.get(*i as usize),
            }?;
            let ty = f.ty;
            return Some(self.cx.concrete(ty));
        }
        let InferTy::Adt { gid, args } = self.cx.node(ty).clone() else {
            return None;
        };
        let gid = self.bc.sema.unwrap_generic_type_alias(gid);
        let tpl = self.bc.sema.generic_types[gid.0 as usize].clone();
        let named =
            |fs: &[FieldDecl], n: &str| fs.iter().find(|f| f.name == n).map(|f| f.ty.clone());
        let te = match (&tpl.kind, field) {
            (GenericTypeKind::Struct(sd), _) => match (&sd.kind, field) {
                (StructKind::Named(fs), FieldName::Named(n)) => named(fs, n),
                (StructKind::Tuple(fs), FieldName::Index(i)) => {
                    fs.get(*i as usize).map(|f| f.ty.clone())
                }
                _ => None,
            },
            (GenericTypeKind::Union(ud), FieldName::Named(n)) => named(&ud.fields, n),
            _ => None,
        }?;
        let subst = InferSubst::of_params(&tpl.generics, &args);
        Some(
            self.cx
                .lower_type_expr(self.bc.sema, &te, tpl.mod_id, Some(ty), &subst),
        )
    }

    /// The type of `base[index]`: an element of an array or slice, or the output of the first
    /// `Index` impl that a dereference of `base` has.
    pub(super) fn index_ty(&mut self, base: InferTyId, index: InferTyId) -> Option<InferTyId> {
        let index_trait = self.bc.sema.core_trait_id("ops", "Index");
        let is_int = self.is_int_var(index) || self.concrete_of(index) == Some(TY_USIZE);
        for step in self.autoderef_steps(base) {
            if is_int && let Some(elem) = self.expected_elem(Some(step)) {
                let usize_ty = self.cx.concrete(TY_USIZE);
                self.try_unify(index, usize_ty);
                return Some(elem);
            }
            if index_trait.is_some_and(|tid| self.may_implement(step, tid)) {
                let out = self.cx.fresh_ty_var();
                let args = vec![InferArg::Type(index)];
                self.push_projection("ops", "Index", "Output", step, args, out);
                self.cx.solve_obligations(self.bc.sema);
                return Some(out);
            }
        }
        None
    }

    /// The type of the items that `for` takes from a value of type `ty`.
    pub(super) fn for_item_ty(&mut self, ty: InferTyId) -> InferTyId {
        let item = self.cx.fresh_ty_var();
        self.push_projection("iter", "IntoIterator", "Item", ty, Vec::new(), item);
        self.cx.solve_obligations(self.bc.sema);
        item
    }
}
