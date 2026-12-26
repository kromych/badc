//! The functions that drop the values of a type.

use alloc::vec::Vec;

use super::Res;
use super::parts::Value;
use super::scopes::Drops;
use crate::rust::ast::UnaryOp;
use crate::rust::hir::*;
use crate::rust::sema::lower::{local, unary};
use crate::rust::sema::{FnSig, Sema};
use crate::rust::span::Span;
use crate::rust::types::*;

impl Sema {
    /// The function that drops a value of the type `ty`, if that does something.
    pub(crate) fn get_or_create_drop_glue(&mut self, ty: TypeId, span: Span) -> Res<Option<FnId>> {
        self.demand_layout(ty, span)?;
        if !self.type_needs_drop(ty) {
            return Ok(None);
        }
        if let Some(&id) = self.drop_glue_cache.get(&ty) {
            return Ok(Some(id));
        }
        let id = FnId(self.fn_sigs.len() as u32);
        let ptr_ty = self.types.intern_ptr(true, ty);
        let sig = FnSig::internal("drop_in_place", alloc::vec![ptr_ty], TY_UNIT);
        self.fn_sigs.push(sig);
        self.drop_glue_cache.insert(ty, id);
        self.drop_glue_fn_ids.insert(id);

        let ptr = LocalId(0);
        let param = HirLocal {
            id: ptr,
            name: LocalName::temp("ptr"),
            ty: ptr_ty,
            is_mut: false,
            is_param: true,
            lives: Lives::Block,
            span,
        };
        let mut drops = Drops::new(self, alloc::vec![param]);
        let place = unary(UnaryOp::Deref, local(ptr, ptr_ty, span), ty);
        let mut stmts = Vec::new();
        drops.drop_by_steps(&Value::whole(ty), &place, None, &mut stmts)?;
        let (locals, cleanups) = (drops.locals, drops.cleanups.list);
        let body = HirBlock {
            stmts,
            ..HirBlock::empty(span)
        };
        let f = self.hir_fn(id, alloc::vec![ptr], locals, body, span);
        self.completed_hir_fns.push(HirFn { cleanups, ..f });
        Ok(Some(id))
    }
}
