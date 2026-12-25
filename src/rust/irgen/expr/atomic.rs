//! Atomic operations.

use super::*;

impl FnIrGen<'_, '_> {
    pub(super) fn atomic(&mut self, a: &HirAtomic, order: MemOrder) -> IrVal {
        // Nothing follows an operand whose evaluation does not end.
        self.atomic_value(a, order).unwrap_or(IrVal::Void)
    }

    fn atomic_value(&mut self, a: &HirAtomic, order: MemOrder) -> Option<IrVal> {
        let ptr = match a {
            HirAtomic::Load { ptr }
            | HirAtomic::Store { ptr, .. }
            | HirAtomic::Update { ptr, .. }
            | HirAtomic::CompareExchange { ptr, .. } => ptr,
            HirAtomic::Fence => {
                self.fence(order);
                return Some(IrVal::Void);
            }
        };
        let ty = self.types().deref_inner(ptr.ty)?;
        let width = self.types().size_of(ty) as u8;
        let at = self.operand(ptr)?;
        let found = match a {
            HirAtomic::Load { .. } | HirAtomic::Fence => self.b.atomic_load(at, width, order),
            HirAtomic::Store { value, .. } => {
                let value = self.operand(value)?;
                self.b.atomic_store(at, value, width, order);
                return Some(IrVal::Void);
            }
            HirAtomic::Update { op, value, .. } => {
                let value = self.operand(value)?;
                self.b.atomic_rmw(*op, at, value, width, order)
            }
            HirAtomic::CompareExchange { old, new, .. } => {
                let old = self.operand(old)?;
                let new = self.operand(new)?;
                self.b.atomic_cas(at, old, new, width, order)
            }
        };
        Some(IrVal::Scalar(self.normalize_int(found, ty)))
    }

    fn operand(&mut self, e: &HirExpr) -> Option<ValueId> {
        let value = self.eval_expr(e);
        (!self.terminated).then(|| self.as_scalar(value, e.ty))
    }

    fn fence(&mut self, order: MemOrder) {
        let fence = match order {
            MemOrder::Relaxed => return,
            MemOrder::Acquire => Intrinsic::AtomicAcquireFence,
            MemOrder::Release => Intrinsic::AtomicReleaseFence,
            MemOrder::AcqRel | MemOrder::SeqCst => Intrinsic::AtomicThreadFence,
        };
        self.b.intrinsic(fence as i64, Vec::new());
    }
}
