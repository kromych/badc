//! The states of coroutines, which `async` blocks and functions are. A state is a struct with
//! these fields:
//! - the number of the place where the coroutine waits: 0 before it was first resumed, and
//!   `u32::MAX` after its end;
//! - the captured values;
//! - the variables that it needs again after waiting, and the future for which it waits, where
//!   all such futures share their place.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use super::Sema;
use super::generics::{GenericTypeId, MonoArg};
use super::typeck::defs::Res;
use super::typeck::ty::AdtId;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::types::*;

mod state;
use state::kept_locals;

#[derive(Clone, Debug)]
pub(crate) struct AsyncFutureInfo {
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
        let (id, args) = self.mono_type_origin.get(&ty)?;
        match args.first()? {
            MonoArg::Type(inner) if self.core_box_gid() == Some(*id) => Some(*inner),
            _ => None,
        }
    }

    pub(crate) fn core_context_ty(&self) -> Option<TypeId> {
        match self.core_adt("task", "Context")? {
            AdtId::Plain(ty) => Some(ty),
            AdtId::Generic(_) => None,
        }
    }
    /// If `ty` is `core::pin::Pin<P>`, return `Some(P)`.
    pub(crate) fn pin_inner_ty(&self, ty: TypeId) -> Option<TypeId> {
        if let TypeKind::Struct(st) = self.types.get(ty)
            && st.name.starts_with("Pin<")
            && st.fields.len() == 1
        {
            return Some(st.fields[0].ty);
        }
        None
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

    /// Gives the states of the coroutines with the indices `fns` room for the locals in `kept`
    /// and for the futures that they wait for.
    fn lay_out_states(&mut self, fns: &[usize], kept: &[Vec<bool>]) -> Result<(), RustError> {
        let mut frames = Vec::with_capacity(fns.len());
        for (&f, kept) in fns.iter().zip(kept) {
            let hfn = &self.completed_hir_fns[f];
            let Some(meta) = &hfn.async_meta else {
                continue;
            };
            let has_place = |id: LocalId| {
                let captures = &mut meta.capture_locals.iter();
                id == meta.self_local || id == meta.cx_local || captures.any(|c| c.0 == id)
            };
            let stays = |l: &&HirLocal| {
                kept.get(l.id.0 as usize).copied().unwrap_or(true)
                    && !has_place(l.id)
                    && !self.types.is_zero_sized(l.ty)
            };
            let locals: Vec<_> = hfn.locals.iter().filter(stays).collect();
            let ids: Vec<LocalId> = locals.iter().map(|l| l.id).collect();
            let tys = locals.iter().map(|l| l.ty).collect();
            let awaited = meta.await_points.iter().map(|a| a.fut_ty);
            let awaited = awaited.filter(|&ty| !self.types.is_zero_sized(ty));
            let awaited = awaited.collect();
            self.types.set_frame(meta.state_ty, tys, awaited);
            frames.push((f, ids));
        }
        self.types.lay_out_again();
        let endless = self.types.take_endless().concat();
        let is_endless = |hfn: &&HirFn| {
            let state = hfn.async_meta.as_ref().map(|meta| meta.state_ty);
            state.is_some_and(|ty| endless.contains(&ty))
        };
        let circle = frames.iter().map(|&(f, _)| &self.completed_hir_fns[f]);
        let first = circle.filter(is_endless).min_by_key(|hfn| hfn.span.start);
        if let Some(hfn) = first {
            let msg = "recursion in an async fn requires boxing";
            return Err(RustError::new(Phase::Sema, hfn.span, msg));
        }
        for (f, ids) in frames {
            let hfn = &mut self.completed_hir_fns[f];
            let Some(meta) = &mut hfn.async_meta else {
                continue;
            };
            let mut offsets = vec![None; hfn.locals.len()];
            if let TypeKind::Struct(s) = self.types.get(meta.state_ty) {
                for (&(id, ty), field) in meta.capture_locals.iter().zip(&s.fields[1..]) {
                    let has_size = !self.types.is_zero_sized(ty);
                    offsets[id.0 as usize] = has_size.then_some(field.offset);
                }
            }
            if let Some(frame) = self.types.frame(meta.state_ty) {
                for (id, &offset) in ids.iter().zip(&frame.offsets) {
                    offsets[id.0 as usize] = Some(offset);
                }
                meta.await_storage_offset = frame.awaited_offset;
            }
            meta.local_offsets = offsets;
        }
        Ok(())
    }

    /// The destructor of the coroutine with the index `f`, and its body: it resumes the
    /// coroutine without a context, unless that is finished.
    fn resume_to_drop(&mut self, f: usize) -> Option<(FnId, HirBlock)> {
        let poll = &self.completed_hir_fns[f];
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
        Some((drop_fn, block(expr(test, TY_UNIT))))
    }

    /// Lays out the states of all coroutines, evaluates the constants that waited for that, and
    /// gives the destructors of the states their bodies.
    pub(crate) fn finalize_all_async_fns(&mut self) -> Res<()> {
        let fns = self.completed_hir_fns.iter().enumerate();
        let fns = fns.filter(|(_, f)| f.async_meta.is_some());
        let fns: Vec<usize> = fns.map(|(i, _)| i).collect();
        if fns.is_empty() {
            return Ok(());
        }
        for &f in &fns {
            let hfn = &mut self.completed_hir_fns[f];
            let (span, Some(meta)) = (hfn.span, &mut hfn.async_meta) else {
                continue;
            };
            let mut points = core::mem::take(&mut meta.await_points);
            for point in &mut points {
                point.drop_fn = self.get_or_create_drop_glue(point.fut_ty, span)?;
            }
            if let Some(meta) = &mut self.completed_hir_fns[f].async_meta {
                meta.await_points = points;
            }
        }
        let kept = |&f: &usize| {
            let hfn = &self.completed_hir_fns[f];
            let meta = hfn.async_meta.as_ref();
            meta.map_or(Vec::new(), |meta| kept_locals(self, hfn, meta))
        };
        let kept: Vec<Vec<bool>> = fns.iter().map(kept).collect();
        self.lay_out_states(&fns, &kept)?;
        self.async_layouts_finalized = true;
        self.evaluate_late_constants()?;

        let bodies = fns.into_iter().filter_map(|f| self.resume_to_drop(f));
        let mut bodies: BTreeMap<FnId, HirBlock> = bodies.collect();
        for f in self.completed_hir_fns.iter_mut() {
            if let Some(body) = bodies.remove(&f.id) {
                f.body = body;
            }
        }
        Ok(())
    }
}
