//! Instructions on vectors.

use alloc::vec::Vec;

use super::{AggDst, FnIrGen, IrVal};
use crate::badc_codegen::ir::{LoadKind, ValueId};
use crate::badc_codegen::simd::{self, Ret};
use crate::rust::hir::{HirExpr, HirSimd};
use crate::rust::types::{TY_U64, TypeId};

impl FnIrGen<'_, '_> {
    /// Vectors are operands by their addresses, and the result goes to `dst` or to memory of its
    /// own. `passes::simd_values` keeps them in registers.
    pub(super) fn eval_simd(&mut self, s: &HirSimd, ty: TypeId, dst: Option<AggDst>) -> IrVal {
        let row = simd::get(s.op);
        let mut values: Vec<ValueId> = Vec::with_capacity(s.args.len());
        let last_write = s.args.iter().rposition(HirExpr::may_write).unwrap_or(0);
        for (i, arg) in s.args.iter().enumerate() {
            let value = self.eval_operand(arg, i < last_write);
            if self.terminated {
                return IrVal::Void;
            }
            values.push(match self.types().is_aggregate(arg.ty) {
                true => self.materialize_addr(value, arg.ty),
                false => self.as_scalar(value, arg.ty),
            });
        }
        let mut args: Vec<ValueId> = s.order.iter().map(|&i| values[usize::from(i)]).collect();
        if row.ret == Ret::Void {
            self.b.simd(s.op, s.imm, args);
            return IrVal::Void;
        }
        let is_vector = row.form.returns_vector();
        let to = match dst.filter(|_| is_vector) {
            Some(dst) => self.agg_dst_addr(dst),
            None if is_vector => self.alloc_temp_addr(ty),
            None => self.alloc_temp_addr(TY_U64),
        };
        args.insert(0, to);
        self.b.simd(s.op, s.imm, args);
        if is_vector {
            return IrVal::Addr(to);
        }
        let is_wide = row.ret == Ret::Int64;
        let kind = if is_wide {
            LoadKind::I64
        } else {
            LoadKind::I32
        };
        let value = self.b.load(to, kind);
        IrVal::Scalar(self.normalize_int(value, ty))
    }
}
