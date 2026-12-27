//! Automatic destructor (`Drop`) glue synthesis and HIR drop elaboration.

mod glue;
mod moves;
mod parts;
mod scopes;

use super::Sema;
use super::constant::Query;
use super::generics::TraitId;
use super::typeck::defs::Res;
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
        let mut wrappers = [("mem", "ManuallyDrop"), ("marker", "PhantomData")].into_iter();
        wrappers.any(|(module, name)| self.core_adt(module, name) == Some(AdtId::Generic(id)))
    }
    /// Whether the type itself has a destructor, not only its parts.
    pub(crate) fn has_explicit_drop_impl(&mut self, ty: TypeId) -> bool {
        let Some(drop) = self.drop_trait_id() else {
            return false;
        };
        self.types.is_state(ty) || !self.declared_impls(drop, ty).is_empty()
    }

    /// Whether a value of the type has a destructor to run.
    pub(crate) fn type_needs_drop(&mut self, ty: TypeId) -> bool {
        if let Some(&cached) = self.needs_drop_cache.get(&ty) {
            return cached;
        }
        let known = self.demand_parts(ty, Span::DUMMY);
        self.errors.extend(known.err());
        let result = self.needs_drop(ty);
        self.needs_drop_cache.insert(ty, result);
        result
    }

    fn needs_drop(&mut self, ty: TypeId) -> bool {
        if self.is_no_drop_wrapper(ty) {
            return false;
        }
        let of_parts = match self.types.get(ty) {
            TypeKind::DynTrait(_) => return true,
            TypeKind::Array { len: 0, .. } | TypeKind::Union(_) => Vec::new(),
            _ => self.types.parts(ty),
        };
        self.types.is_state(ty)
            || self.declaration(ty).is_some()
                && (self.box_inner_ty(ty).is_some() || self.has_explicit_drop_impl(ty))
            || of_parts.into_iter().any(|ty| self.type_needs_drop(ty))
    }

    /// The destructor that the type itself has.
    pub(super) fn resolve_drop_impl_fn(&mut self, ty: TypeId) -> Res<Option<FnId>> {
        if self.types.is_state(ty) {
            return self.future_fns(ty).map(|fns| Some(fns.drop));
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
        while let Some(f) = self.completed_hir_fns.get(at) {
            self.finish(f.id)?;
            self.lower_requested();
            at += 1;
        }
        Ok(())
    }

    /// Makes the drops of the lowered function `id` explicit, unless that is done. If it is that
    /// of a coroutine, the one that drops the state gets its body.
    pub(crate) fn finish(&mut self, id: FnId) -> Res<()> {
        let finish = |s: &mut Self| {
            let mut f = s.completed_hir_fns.take_out(id);
            let added = s.add_drops(&mut f);
            let of_state = s.finish_coroutine(&mut f);
            s.completed_hir_fns.bring_back(f);
            of_state.into_iter().for_each(|f| s.add_finished(f));
            added
        };
        let cycle = |s: &Self| s.needs_own_layout(id);
        self.query(|s| &mut s.finished, id, cycle, finish)
    }

    /// Adds a function whose drops are explicit.
    pub(super) fn add_finished(&mut self, f: HirFn) {
        self.finished.insert(f.id, Query::Done(Ok(())));
        self.completed_hir_fns.push(f);
    }
}
