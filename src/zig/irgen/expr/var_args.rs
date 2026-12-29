//! Zig's C variadic builtins use the target's va_list representation.

use super::*;
use crate::badc_codegen::op::VaArgDesc;

impl FnIrGen<'_, '_> {
    /// Initialize fresh storage for @cVaStart or @cVaCopy. The list
    /// itself is a pointer on cursor ABIs and a structure on the others.
    pub(super) fn lower_va_list(&mut self, src: Option<&HirExpr>, ty: TypeId) -> IrVal {
        let addr = self.alloc_temp_addr(ty);
        let (op, operand) = match src {
            Some(e) => {
                let v = self.lower_expr(e);
                (Intrinsic::VaCopy, self.as_scalar(v, e.ty))
            }
            None => {
                let last = self
                    .f
                    .params
                    .iter()
                    .rev()
                    .find(|&&(_, t)| !self.types().is_zero_sized(t));
                let p = match last {
                    Some(&(id, _)) => self.b.local_addr(self.local_slots[id.0 as usize]),
                    None => self.b.imm(0),
                };
                (Intrinsic::VaStart, p)
            }
        };
        self.b.intrinsic(op as i64, vec![addr.ptr, operand]);
        self.load_val_from_addr(addr, ty)
    }

    fn va_arg_desc(&self, ty: TypeId) -> (VaArgDesc, bool) {
        let types = self.types();
        let target = self.m.target;
        if types.is_aggregate(ty) {
            let agg = super::super::abi::build_agg_desc(types, target, ty);
            let by_ref = target.is_wasm()
                && super::super::abi::zig_param_agg_desc(types, target, ty).is_none();
            return VaArgDesc::aggregate(&agg, target, by_ref);
        }
        if types.is_float(ty) {
            return (VaArgDesc::new(8, VaArgDesc::FLOAT, 8), false);
        }
        let size = types.size_of(ty).max(4) as u32;
        (VaArgDesc::new(size, VaArgDesc::INT, 8), false)
    }

    pub(super) fn lower_va_arg(&mut self, ap: &HirExpr, ty: TypeId) -> IrVal {
        let v = self.lower_expr(ap);
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        let ptr = self.as_scalar(v, ap.ty);
        let (desc, needs_temp) = self.va_arg_desc(ty);
        let mut args = vec![ptr, self.b.imm(desc.pack())];
        if needs_temp {
            args.push(self.alloc_temp_addr(ty).ptr);
        }
        let addr = self.b.intrinsic(Intrinsic::VaArg as i64, args);
        match self.types().float_bits(ty) {
            Some(16) => {
                let x = self.b.load(addr, LoadKind::F64);
                IrVal::Scalar(self.emit_f64_to_f16(x))
            }
            Some(32) => {
                let x = self.b.load(addr, LoadKind::F64);
                IrVal::Scalar(self.b.fp_narrow_to_f32(x))
            }
            _ => self.load_val_from_addr(self.natural_addr(addr, ty), ty),
        }
    }
}
