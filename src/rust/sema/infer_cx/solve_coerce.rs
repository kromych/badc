//! Coercions, as the reference lists them, between types that may hold inference variables.

use alloc::string::String;
use alloc::vec::Vec;

use crate::rust::types::*;

use super::super::TraitId;
use super::super::generics::{GenericTypeId, MonoArg};
use super::solve_expr::LocalConstraintSolver;
use super::solve_path::MAX_AUTODEREF;
use super::traits::{Obligation, TraitPredicate};
use super::{InferArg, InferTy, InferTyId, VarKind};

/// A pointer type taken apart: values of two of them coerce only within one kind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PtrKind {
    Ref {
        mutable: bool,
    },
    Raw {
        mutable: bool,
    },
    /// A smart pointer whose last type argument is the pointee.
    Smart(GenericTypeId),
}

impl<'a, 'b> LocalConstraintSolver<'a, 'b> {
    /// Requires that a value of type `from` coerces to `to`.
    pub(super) fn coerce(&mut self, from: InferTyId, to: InferTyId) {
        self.cx.solve_obligations(self.bc.sema);
        let from = self.cx.resolve_shallow(from);
        let to = self.cx.resolve_shallow(to);
        if self.is_never(from) {
            return;
        }
        if let InferTy::Opaque {
            bounds,
            fn_sig,
            underlying: None,
        } = self.cx.node(to).clone()
        {
            self.constrain_by_opaque(from, &bounds, fn_sig.as_ref());
            return;
        }
        let open = |this: &Self, t| this.is_general_var(t);
        if !open(self, from)
            && !open(self, to)
            && let (Some((fk, fp)), Some((tk, tp))) =
                (self.pointer_parts(from), self.pointer_parts(to))
            && self.coerce_pointer(from, fk, fp, tk, tp)
        {
            return;
        }
        if !self.try_unify(from, to) {
            self.had_conflict = true;
        }
    }

    /// Coerces between pointer types; returns whether a rule other than equality applied.
    fn coerce_pointer(
        &mut self,
        from: InferTyId,
        from_kind: PtrKind,
        from_pointee: InferTyId,
        to_kind: PtrKind,
        to_pointee: InferTyId,
    ) -> bool {
        use PtrKind::{Raw, Ref, Smart};
        let weakens = |f: bool, t: bool| f || !t;
        let allowed = match (from_kind, to_kind) {
            (Ref { mutable: f }, Ref { mutable: t } | Raw { mutable: t })
            | (Raw { mutable: f }, Raw { mutable: t }) => weakens(f, t),
            (Smart(f), Smart(t)) => f == t,
            _ => false,
        };
        if !allowed {
            return false;
        }
        if self.unsize(from_pointee, to_pointee) {
            return true;
        }
        match to_kind {
            // A nested pointer unsizes inside `Pin`.
            Smart(_) => {
                match (
                    self.pointer_parts(from_pointee),
                    self.pointer_parts(to_pointee),
                ) {
                    (Some((fk, fp)), Some((tk, tp))) if fk == tk => self.unsize(fp, tp),
                    _ => false,
                }
            }
            Raw { .. } => self.try_unify(from_pointee, to_pointee),
            Ref { .. } => {
                // A sized variable cannot stand for an unsized type: what it resolves to
                // dereferences to `to_pointee`.
                if self.is_sized_var(from_pointee) && self.is_unsized(to_pointee) {
                    self.open_coercions.push((from, to_pointee));
                    return true;
                }
                let mut step = Some(from_pointee);
                for _ in 0..MAX_AUTODEREF {
                    let Some(cur) = step else {
                        break;
                    };
                    if self.try_unify(cur, to_pointee) {
                        return true;
                    }
                    step = self.deref_step(cur);
                }
                false
            }
        }
    }

    /// Retries the coercions that waited for the source type. Returns whether one resolved.
    pub(super) fn settle_coercions(&mut self) -> bool {
        let mut progress = false;
        for (from, to_pointee) in core::mem::take(&mut self.open_coercions) {
            match self.pointee(from) {
                Some(p) if self.is_sized_var(p) => self.open_coercions.push((from, to_pointee)),
                Some(p) => {
                    let kind = PtrKind::Ref { mutable: false };
                    self.coerce_pointer(from, PtrKind::Ref { mutable: true }, p, kind, to_pointee);
                    progress = true;
                }
                None => {}
            }
        }
        progress
    }

    fn is_sized_var(&self, ty: InferTyId) -> bool {
        matches!(
            self.cx.node(self.cx.resolve_shallow(ty)),
            InferTy::Var(v) if self.cx.var_kind(*v) == VarKind::General
        )
    }

    fn pointer_parts(&mut self, ty: InferTyId) -> Option<(PtrKind, InferTyId)> {
        let ty = self.cx.resolve_shallow(ty);
        match self.cx.node(ty).clone() {
            InferTy::Ref { mutable, inner } => return Some((PtrKind::Ref { mutable }, inner)),
            InferTy::Ptr { mutable, inner } => return Some((PtrKind::Raw { mutable }, inner)),
            InferTy::Adt { gid, args } => {
                let gid = self.bc.sema.unwrap_generic_type_alias(gid);
                let pointee = args.iter().rev().find_map(|a| match a {
                    InferArg::Type(t) => Some(*t),
                    InferArg::Const(_) => None,
                })?;
                return self
                    .bc
                    .sema
                    .is_unsizing_pointer(gid)
                    .then_some((PtrKind::Smart(gid), pointee));
            }
            _ => {}
        }
        let ct = self.concrete_of(ty)?;
        match *self.bc.sema.types.get(ct) {
            TypeKind::Ref { mutable, inner } => {
                return Some((PtrKind::Ref { mutable }, self.cx.concrete(inner)));
            }
            TypeKind::Ptr { mutable, inner } => {
                return Some((PtrKind::Raw { mutable }, self.cx.concrete(inner)));
            }
            _ => {}
        }
        let (gid, args) = self.bc.sema.mono_type_origin.get(&ct)?.clone();
        let gid = self.bc.sema.unwrap_generic_type_alias(gid);
        let pointee = args.iter().rev().find_map(|a| match a {
            MonoArg::Type(t) => Some(*t),
            MonoArg::Const(_) => None,
        })?;
        self.bc
            .sema
            .is_unsizing_pointer(gid)
            .then(|| (PtrKind::Smart(gid), self.cx.concrete(pointee)))
    }

    /// Unsizes a pointee: an array to a slice, or a sized type to a trait object it implements.
    fn unsize(&mut self, from: InferTyId, to: InferTyId) -> bool {
        let from = self.cx.resolve_shallow(from);
        let to = self.cx.resolve_shallow(to);
        if let Some(to_ct) = self.concrete_of(to)
            && let TypeKind::DynTrait(dt) = self.bc.sema.types.get(to_ct).clone()
        {
            // A variable that may be unsized is the trait object itself.
            if self.is_unsized(from) || self.is_general_var(from) && !self.is_sized_var(from) {
                return false;
            }
            self.require_object_bounds(from, &dt);
            return true;
        }
        let is_array = match self.cx.node(from) {
            InferTy::Array { .. } => true,
            InferTy::Concrete(ct) => {
                matches!(self.bc.sema.types.get(*ct), TypeKind::Array { .. })
            }
            _ => false,
        };
        if !is_array || !self.is_unsized(to) {
            return false;
        }
        match (self.expected_elem(Some(from)), self.expected_elem(Some(to))) {
            (Some(f), Some(t)) => self.try_unify(f, t),
            _ => false,
        }
    }

    /// Requires that `ty` implements the trait of `dt` with its arguments and bindings.
    fn require_object_bounds(&mut self, ty: InferTyId, dt: &DynTraitType) {
        if let Some((params, ret)) = &dt.fn_sig {
            let params = params.iter().map(|&t| self.cx.concrete(t)).collect();
            let ret = self.cx.concrete(*ret);
            let sig = self.fn_sig_ty(params, ret);
            self.try_unify(ty, sig);
        } else if dt.trait_id < self.bc.sema.traits.len() {
            let args = dt
                .type_args
                .iter()
                .map(|&t| InferArg::Type(self.cx.concrete(t)))
                .collect();
            let assoc_eqs: Vec<(String, InferTyId)> = dt
                .assoc_bindings
                .iter()
                .map(|(n, t)| (n.clone(), self.cx.concrete(*t)))
                .collect();
            self.cx.register(Obligation::Trait(TraitPredicate {
                self_ty: ty,
                trait_id: TraitId(dt.trait_id as u32),
                args,
                assoc_eqs,
            }));
        }
    }
}
