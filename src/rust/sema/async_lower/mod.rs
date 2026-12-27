//! The states of coroutines, which `async` blocks and functions are. A state is a struct with
//! these fields:
//! - the number of the place where the coroutine waits: 0 before it was first resumed, and
//!   `u32::MAX` after its end;
//! - the captured values;
//! - the variables that it needs again after waiting, and the future for which it waits, where
//!   all such futures share their place.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec;

use super::Sema;
use super::generics::GenericTypeId;
use super::reach::Roots;
use super::typeck::defs::Res;
use super::typeck::ty::{AdtId, TyKind};
use crate::rust::ast::*;
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::MonoArg;
use crate::rust::types::*;

mod state;
use state::kept_locals;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FutureFns {
    pub poll: FnId,
    /// Drops the state.
    pub drop: FnId,
}

impl Sema {
    /// A generic type of `core` by the names of its module and of itself.
    fn core_generic(&self, module: &str, name: &str) -> Option<GenericTypeId> {
        match self.core_adt(module, name)? {
            AdtId::Generic(id) => Some(id),
            AdtId::Plain(_) => None,
        }
    }

    pub(crate) fn core_poll_gid(&self) -> Option<GenericTypeId> {
        self.core_generic("task", "Poll")
    }

    pub(crate) fn core_pin_gid(&self) -> Option<GenericTypeId> {
        self.core_generic("pin", "Pin")
    }
    pub(crate) fn core_box_gid(&self) -> Option<GenericTypeId> {
        self.core_generic("boxed", "Box")
    }

    /// The type of the value in a `Box`.
    pub(crate) fn box_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        self.argument_of(ty, self.core_box_gid())
    }

    pub(crate) fn core_context_ty(&mut self) -> Option<TypeId> {
        self.core_plain("task", "Context")
    }

    /// The type of the pointer in a `Pin`.
    pub(crate) fn pin_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        self.argument_of(ty, self.core_pin_gid())
    }

    /// The first argument of the type `ty` if that is an instance of `gid`.
    fn argument_of(&self, ty: TypeId, gid: Option<GenericTypeId>) -> Option<TypeId> {
        let (id, args) = self.mono_type_origin.get(&ty)?;
        match args.first()? {
            MonoArg::Type(inner) if gid == Some(*id) => Some(*inner),
            _ => None,
        }
    }

    /// Extract `(ready_idx, pending_idx, output_ty)` from a concrete `core::task::Poll<T>`.
    pub(crate) fn poll_enum_info(&self, poll_ty: TypeId) -> Option<(u32, u32, TypeId)> {
        let TypeKind::Enum(et) = self.types.get(poll_ty) else {
            return None;
        };
        let mut ready_idx = None;
        let mut pending_idx = None;
        let mut out_ty = None;
        for (i, v) in et.variants.iter().enumerate() {
            if v.name == "Ready" {
                ready_idx = Some(i as u32);
                out_ty = v.fields.first().map(|f| f.ty).or(Some(TY_UNIT));
            } else if v.name == "Pending" {
                pending_idx = Some(i as u32);
            }
        }
        Some((ready_idx?, pending_idx?, out_ty?))
    }

    /// Finds out what the coroutine with the state `state` keeps while it waits.
    pub(super) fn find_frame(&mut self, state: TypeId) -> Res<()> {
        let poll = self.future_fns(state)?.poll;
        self.for_program(|s| {
            s.lower_function(poll)?;
            s.finish(poll)
        })?;
        let f = self.completed_hir_fns.function(poll);
        let Some(meta) = &f.async_meta else {
            return Err(self.needs_own_layout(poll));
        };
        let kept = meta.kept.iter().map(|id| f.locals[id.0 as usize].ty);
        let kept = kept.collect();
        let awaited: BTreeSet<TypeId> = meta.await_points.iter().map(|a| a.fut_ty).collect();
        let awaited = awaited.into_iter().collect();
        self.types.set_frame(state, kept, awaited);
        Ok(())
    }

    /// Where the closure or the `async` block is whose state `ty` is.
    pub(super) fn span_of_state(&self, ty: TypeId) -> Option<Span> {
        let ty = self.defs.from_ids.get(&ty)?;
        match self.tys.kind(*ty) {
            TyKind::Coroutine(id, _) => Some(self.defs.unnamed[*id as usize].span),
            _ => None,
        }
    }

    /// Lays out the states of the coroutines in the program, and the types that contain them.
    pub(super) fn lay_out_futures(&mut self) -> Res<()> {
        loop {
            let count = self.completed_hir_fns.len();
            for i in 0..count {
                if let Some(meta) = &self.completed_hir_fns[i].async_meta {
                    let state = meta.state_ty;
                    self.demand_layout(state, Span::DUMMY)?;
                }
            }
            // The program can have values of a type whose functions it does not use.
            if self.types.lacks_frames() {
                let types = self.reached(Roots::Lowered, &[]).types;
                for ty in types.iter() {
                    self.demand_layout(TypeId(ty), Span::DUMMY)?;
                }
            }
            if self.requests.is_empty() && self.completed_hir_fns.len() == count {
                return Ok(());
            }
            self.elaborate_all_drops()?;
        }
    }

    /// Lists what the coroutine `f` keeps while it waits, and makes the function that drops its
    /// state.
    pub(super) fn finish_coroutine(&mut self, f: &mut HirFn) -> Option<HirFn> {
        let kept = kept_locals(self, f, f.async_meta.as_ref()?);
        if let Some(meta) = &mut f.async_meta {
            meta.kept = kept;
        }
        self.resume_to_drop(f)
    }

    /// The function that drops the state of the coroutine `poll`: it resumes the coroutine
    /// without a context, unless that is finished.
    fn resume_to_drop(&mut self, poll: &HirFn) -> Option<HirFn> {
        let meta = poll.async_meta.as_ref()?;
        let (callee, ret, span, drop_fn) = (poll.id, poll.ret, poll.span, meta.drop_fn);
        let (state, points) = (meta.state_ty, meta.await_points.len());
        let (pinned, context) = (poll.params[0].1, poll.params[1].1);
        let expr = |kind, ty| HirExpr { kind, ty, span };
        let this = self.types.intern_ref(true, state);
        let own = || expr(HirExprKind::Local(LocalId(0)), this);
        let target = HirExprKind::Unary {
            op: UnaryOp::Deref,
            expr: Box::new(own()),
        };
        let number = HirExprKind::Field {
            base: Box::new(expr(target, state)),
            field_idx: 0,
        };
        let cond = HirExprKind::Binary {
            op: BinOpKind::Le,
            lhs: Box::new(expr(number, TY_U32)),
            rhs: Box::new(HirExpr::int(points as i128, TY_U32, span)),
        };
        let pin = HirExprKind::StructInit {
            fields: vec![(0, own())],
        };
        let none = HirExpr::int(0, TY_USIZE, span);
        let args = vec![
            expr(pin, pinned),
            expr(HirExprKind::Transmute(Box::new(none)), context),
        ];
        let resumed = expr(HirExprKind::CallDirect { callee, args }, ret);
        let block = |expr| HirBlock {
            stmts: vec![HirStmt::Expr { expr, span }],
            ..HirBlock::empty(span)
        };
        let test = HirExprKind::If {
            cond: Box::new(expr(cond, TY_BOOL)),
            then_blk: Box::new(block(resumed)),
            else_expr: None,
        };
        let body = block(expr(test, TY_UNIT));
        let own = LocalId(0);
        let locals = vec![HirLocal::param(own, "self", this)];
        Some(self.hir_fn(drop_fn, vec![own], locals, body, Span::DUMMY))
    }
}
