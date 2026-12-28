//! Waiting for futures, and the states in which a coroutine goes on.

use super::*;

impl FnIrGen<'_, '_> {
    /// Returns `Poll::Pending`. The coroutine goes on in `state`.
    pub(super) fn emit_async_pending_return(&mut self, state: i64) {
        if self.terminated {
            return;
        }
        let Some(meta) = self.f.async_meta.as_ref() else {
            return;
        };
        if let Some(State { at, places, .. }) = &self.state {
            let number = self.b.imm(state);
            self.b.store(*at, number, store_int(places.number));
        }
        let pending = meta.pending_variant_idx as usize;
        let dst = self.result_memory();
        let value = self.make_variant(meta.poll_enum_ty, pending, &[], dst);
        self.emit_return(value);
    }

    /// Without a context, the coroutine is being dropped: that drops the future that it waits
    /// for, runs `drops`, and is the end of the coroutine.
    pub(super) fn emit_cancel(&mut self, awaited: Option<(ValueId, FnId)>, drops: &HirBlock) {
        let Some(meta) = self.f.async_meta.as_ref() else {
            return;
        };
        let around = self.landings.live;
        let context = meta.cx_local;
        let ty = self.f.locals[context.0 as usize].ty;
        let context = self.load_local_val(context, ty);
        let context = self.as_scalar(context, ty);
        let (bb_drop, bb_resume) = (self.b.new_block(), self.b.new_block());
        self.b.branch_zero(context, bb_drop, bb_resume);
        self.b.switch_to(bb_drop);
        if let Some((future, drop_fn)) = awaited {
            self.emit_drop_at(future, drop_fn);
        }
        let _ = self.eval_block(drops);
        self.emit_async_pending_return(meta.done());
        self.landings.live = around;
        self.terminated = false;
        self.b.switch_to(bb_resume);
    }

    /// Drops the future for which the coroutine waits at the place `at`.
    pub(in crate::rust::irgen) fn drop_awaited(&mut self, at: u32) {
        let Some(meta) = self.f.async_meta.as_ref() else {
            return;
        };
        if let Some(drop_fn) = meta.await_points[at as usize].drop_fn {
            let place = AggDst::AsyncStateOffset(self.state().places.awaited[at as usize]);
            let address = self.agg_dst_addr(place);
            self.emit_drop_at(address, drop_fn);
        }
    }

    /// The output of a future once it is ready. Until then the coroutine returns, and polls the
    /// future again when it is resumed.
    pub(super) fn eval_await(&mut self, aw: &HirAwait, span: Span) -> IrVal {
        let meta = self.f.async_meta.as_ref().expect("a coroutine waits");
        let context = meta.cx_local;
        let context_ty = self.f.locals[context.0 as usize].ty;
        let drop_fn = meta.await_points[aw.await_idx as usize].drop_fn;
        let (ready, pending) = (meta.ready_variant_idx, meta.pending_variant_idx);

        // The state of the coroutine has a place for the future.
        let state = self.state();
        let place = AggDst::AsyncStateOffset(state.places.awaited[aw.await_idx as usize]);
        let bb_poll = state.polls[aw.await_idx as usize];
        let has_size = !self.types().is_zero_sized(aw.fut_ty);
        let in_memory = has_size && self.types().is_aggregate(aw.fut_ty);
        let future = self.eval_expr_into(&aw.into_fut, in_memory.then_some(place));
        if self.terminated {
            return IrVal::Void;
        }
        if has_size && !in_memory {
            let at = self.agg_dst_addr(place);
            self.store_irval_to_addr(at, future, aw.fut_ty, false);
        }

        // The coroutine is resumed here.
        let waiting = i64::from(aw.await_idx) + 1;
        self.b.jmp(bb_poll);
        self.b.switch_to(bb_poll);
        let at = self.agg_dst_addr(place);
        self.emit_cancel(drop_fn.map(|f| (at, f)), &aw.cancel);
        let context = HirExpr {
            kind: HirExprKind::Local(context),
            ty: context_ty,
            span,
        };
        let mut callee = self.callee(aw.poll_fn);
        callee.first = Some(at);
        self.landings.live.awaited = drop_fn.map(|_| aw.await_idx);
        let polled = self.emit_call(callee, &[context], aw.poll_ret_ty, None);
        self.landings.live.awaited = None;

        // The `Poll` of the future has the same variants as that of this coroutine.
        match self.test_variant(polled, None, aw.poll_ret_ty, pending as usize) {
            // A future that never ends.
            Test::Always => {
                self.emit_async_pending_return(waiting);
                return IrVal::Void;
            }
            Test::Never => {}
            Test::If(is_pending) => {
                let (bb_pending, bb_ready) = (self.b.new_block(), self.b.new_block());
                self.b.branch_nonzero(is_pending, bb_pending, bb_ready);
                self.b.switch_to(bb_pending);
                self.emit_async_pending_return(waiting);
                self.terminated = false;
                self.b.switch_to(bb_ready);
            }
        }
        let (output, ..) = self.variant_field(polled, None, aw.poll_ret_ty, ready as usize, 0);
        if let Some(drop_fn) = drop_fn {
            self.emit_drop_at(at, drop_fn);
        }
        output
    }
}
