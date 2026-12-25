//! Automatic destructor (`Drop`) glue synthesis and HIR drop elaboration.

mod glue;
mod moves;
mod scopes;

use alloc::collections::BTreeSet;

use super::Sema;
use super::generics::TraitId;
use super::scope::ValueName;
use super::typeck::defs::{Def, Res};
use super::typeck::ty::AdtId;
use crate::rust::diag::RustError;
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::{TypeId, TypeKind};

impl Sema {
    pub(crate) fn drop_trait_id(&mut self) -> Option<TraitId> {
        if self.drop_trait_id.is_none() {
            self.drop_trait_id = self.core_trait_id("ops", "Drop");
        }
        self.drop_trait_id
    }

    /// Whether `ty` is a type whose parts are never dropped with it.
    pub(crate) fn is_no_drop_wrapper(&self, ty: TypeId) -> bool {
        let Some(&(id, _)) = self.mono_type_origin.get(&ty) else {
            return false;
        };
        let wrappers = [
            ("mem", "ManuallyDrop"),
            ("mem", "MaybeUninit"),
            ("marker", "PhantomData"),
        ];
        let mut wrappers = wrappers.into_iter();
        wrappers.any(|(module, name)| self.core_adt(module, name) == Some(AdtId::Generic(id)))
    }
    /// Whether the type itself has a destructor, not only its parts.
    pub(crate) fn has_explicit_drop_impl(&mut self, ty: TypeId) -> bool {
        let Some(drop) = self.drop_trait_id() else {
            return false;
        };
        self.async_futures.contains_key(&ty) || !self.declared_impls(drop, ty).is_empty()
    }

    pub(crate) fn type_needs_drop(&mut self, ty: TypeId) -> bool {
        if let Some(&cached) = self.needs_drop_cache.get(&ty) {
            return cached;
        }
        let mut visiting = BTreeSet::new();
        let mut hit_cycle = false;
        let res = self.type_needs_drop_rec(ty, &mut visiting, &mut hit_cycle);
        if !hit_cycle {
            self.needs_drop_cache.insert(ty, res);
        }
        res
    }

    fn type_needs_drop_rec(
        &mut self,
        ty: TypeId,
        visiting: &mut BTreeSet<TypeId>,
        hit_cycle: &mut bool,
    ) -> bool {
        if let Some(&cached) = self.needs_drop_cache.get(&ty) {
            return cached;
        }
        // The answer is not final as long as not all fields are known.
        *hit_cycle |= self.types.is_declared(ty);
        if !visiting.insert(ty) {
            *hit_cycle = true;
            return false;
        }
        let res = if self.is_no_drop_wrapper(ty) {
            false
        } else if self.box_inner_ty(ty).is_some() {
            true
        } else {
            match self.types.get(ty).clone() {
                TypeKind::Unit
                | TypeKind::Never
                | TypeKind::Bool
                | TypeKind::Char
                | TypeKind::Int(_)
                | TypeKind::Float(_)
                | TypeKind::Str
                | TypeKind::Ref { .. }
                | TypeKind::Ptr { .. }
                | TypeKind::FnPtr(_) => false,
                TypeKind::DynTrait(_) => true,
                TypeKind::Slice(elem) => self.type_needs_drop_rec(elem, visiting, hit_cycle),
                TypeKind::Array { elem, len } => {
                    len > 0 && self.type_needs_drop_rec(elem, visiting, hit_cycle)
                }
                TypeKind::Tuple(tt) => tt
                    .elems
                    .iter()
                    .any(|&e| self.type_needs_drop_rec(e, visiting, hit_cycle)),
                TypeKind::Union(_) => self.has_explicit_drop_impl(ty),
                TypeKind::Struct(st) => {
                    self.has_explicit_drop_impl(ty)
                        || st
                            .fields
                            .iter()
                            .any(|f| self.type_needs_drop_rec(f.ty, visiting, hit_cycle))
                }
                TypeKind::Enum(et) => {
                    self.has_explicit_drop_impl(ty)
                        || et.variants.iter().any(|v| {
                            v.fields
                                .iter()
                                .any(|f| self.type_needs_drop_rec(f.ty, visiting, hit_cycle))
                        })
                }
            }
        };
        visiting.remove(&ty);
        if !*hit_cycle {
            self.needs_drop_cache.insert(ty, res);
        }
        res
    }

    /// The destructor that the type itself has.
    pub(super) fn resolve_drop_impl_fn(&mut self, ty: TypeId) -> Res<Option<FnId>> {
        if let Some(future) = self.async_futures.get(&ty) {
            return Ok(Some(future.drop));
        }
        match self.has_explicit_drop_impl(ty) {
            true => self.core_method_of(("ops", "Drop", "drop"), ty).map(Some),
            false => Ok(None),
        }
    }
    /// Finds the functions of the allocator that the program declares, unless that is the one of
    /// the system.
    pub(super) fn resolve_global_allocator(&mut self) -> Res<()> {
        let Some(global) = self.global_allocator_static else {
            return Ok(());
        };
        self.use_static(global)?;
        let ty = self.globals[global.0 as usize].ty;
        if self.core_adt("alloc", "System") == Some(AdtId::Plain(ty)) {
            return Ok(());
        }
        let mut method = |name| self.core_method_of(("alloc", "GlobalAlloc", name), ty);
        let (alloc_fn, dealloc_fn) = (method("alloc")?, method("dealloc")?);
        self.global_allocator = Some(HirGlobalAllocator {
            global,
            alloc_fn,
            dealloc_fn,
        });
        Ok(())
    }

    pub(super) fn resolve_core_alloc_free(&self) -> Option<ExternFnId> {
        match self.library_name("alloc", "free")? {
            ValueName::Fn(Def::Extern(id)) => Some(id),
            _ => None,
        }
    }
    pub(super) fn adjust_free_ptr_expr(
        &mut self,
        ptr_u8: HirExpr,
        elem_ty: TypeId,
        span: Span,
    ) -> HirExpr {
        if self.config.target.is_windows() && self.types.align_of(elem_ty) > 16 {
            let u8_ptr = self.types.intern_ptr(true, crate::rust::types::TY_U8);
            let ptr_to_u8_ptr = self.types.intern_ptr(false, u8_ptr);
            let as_usize = HirExpr {
                kind: HirExprKind::Cast {
                    expr: alloc::boxed::Box::new(ptr_u8),
                },
                ty: crate::rust::types::TY_USIZE,
                span,
            };
            let hdr_addr = HirExpr::wrapping(
                BuiltinIntOp::WrappingSub,
                as_usize,
                HirExpr::int(8, crate::rust::types::TY_USIZE, span),
            );
            let hdr_ptr = HirExpr {
                kind: HirExprKind::Cast {
                    expr: alloc::boxed::Box::new(hdr_addr),
                },
                ty: ptr_to_u8_ptr,
                span,
            };
            HirExpr {
                kind: HirExprKind::Unary {
                    op: crate::rust::ast::UnaryOp::Deref,
                    expr: alloc::boxed::Box::new(hdr_ptr),
                },
                ty: u8_ptr,
                span,
            }
        } else {
            ptr_u8
        }
    }

    /// Adds the destructors to all functions, and those of the values in the vtables.
    pub(crate) fn elaborate_all_drops(&mut self) -> Result<(), RustError> {
        let (mut vtables, mut fns) = (0, 0);
        loop {
            for i in core::mem::replace(&mut vtables, self.vtables.len())..self.vtables.len() {
                let used = self.used_vtables.as_ref();
                // Those that were made later are not among the known ones.
                if used.is_some_and(|(count, used)| i < *count && !used.has(i as u32)) {
                    continue;
                }
                let ty = self.vtables[i].ty;
                if let Some(f) = self.get_or_create_drop_glue(ty, Span::DUMMY)? {
                    self.vtables[i].drop_fn = Some(f);
                }
            }
            self.elaborate_pending_drops_from(fns)?;
            fns = self.completed_hir_fns.len();
            if self.vtables.len() == vtables && self.requests.is_empty() && !self.request_reached()
            {
                return Ok(());
            }
        }
    }

    /// Adds the destructors to the lowered functions from the one with the index `start` on, and
    /// to those that this needs.
    pub(crate) fn elaborate_pending_drops_from(&mut self, start: usize) -> Result<(), RustError> {
        self.lower_requested();
        let mut at = start;
        while at < self.completed_hir_fns.len() {
            if !self
                .drop_glue_fn_ids
                .contains(&self.completed_hir_fns[at].id)
            {
                let mut f = self.completed_hir_fns[at].take();
                let added = self.add_drops(&mut f);
                self.completed_hir_fns[at] = f;
                added?;
                self.lower_requested();
            }
            at += 1;
        }
        Ok(())
    }
}
