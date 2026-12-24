//! Integer, floating-point, bit-count, byte-swap, and cast lowering for Wasm.

use super::FuncEmitter;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{
    BinOp, BitCountOp, FpCastKind, ValueId, is_fp_arith_op, is_fp_comparison_op,
    is_int_comparison_op,
};
use crate::badc_codegen::passes::narrow::is_div32;
use crate::badc_codegen::wasm::encode::{ValType, op};
use crate::badc_codegen::wasm::locals::is_shift_lt_32;

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    pub(crate) fn emit_binop(
        &mut self,
        v: ValueId,
        bop: BinOp,
        lhs: ValueId,
        rhs: ValueId,
    ) -> Result<(), C5Error> {
        if is_fp_arith_op(bop) {
            let is_f32 = self.val_type(v) == ValType::F32;
            let ty = if is_f32 { ValType::F32 } else { ValType::F64 };
            self.emit_val_as(lhs, ty);
            self.emit_val_as(rhs, ty);
            self.emit_fp_arith_op(bop, is_f32);
            self.store_dst(v);
            return Ok(());
        }
        if is_fp_comparison_op(bop) {
            let is_f32 = self.val_type(lhs) == ValType::F32 && self.val_type(rhs) == ValType::F32;
            self.emit_fp_cmp(bop, lhs, rhs, is_f32, self.val_type(v));
            self.store_dst(v);
            return Ok(());
        }
        if is_int_comparison_op(bop) {
            if self.layout.is_cmp32(self.func, v) {
                self.emit_i32(lhs);
                self.emit_i32(rhs);
                self.emit_int_cmp_op_i32(bop);
            } else {
                self.emit_i64(lhs);
                self.emit_i64(rhs);
                self.emit_int_cmp_op_i64(bop);
            }
            if self.val_type(v) == ValType::I64 {
                self.enc.op(op::I64_EXTEND_I32_U);
            }
            self.store_dst(v);
            return Ok(());
        }
        if matches!(bop, BinOp::Mulh | BinOp::Mulhu) {
            self.emit_mulh64(lhs, rhs, bop == BinOp::Mulh);
            self.store_dst(v);
            return Ok(());
        }
        if matches!(bop, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
            && is_div32(&self.func.div32, v)
        {
            self.emit_i32(lhs);
            self.emit_i32(rhs);
            self.emit_div32_op(bop, self.val_type(v));
            self.store_dst(v);
            return Ok(());
        }
        if bop == BinOp::Ror32 {
            self.emit_i32(lhs);
            self.emit_i32(rhs);
            self.enc.op(op::I32_ROTR);
            if self.val_type(v) == ValType::I64 {
                self.enc.op(op::I64_EXTEND_I32_U);
            }
            self.store_dst(v);
            return Ok(());
        }
        if self.val_type(v) == ValType::I32 {
            self.emit_i32(lhs);
            self.emit_i32(rhs);
            self.emit_int_arith_op_i32(bop);
        } else if bop == BinOp::Shru
            && self.val_type(lhs) == ValType::I32
            && self.layout.ext32[lhs as usize].zero
            && is_shift_lt_32(self.func, rhs)
        {
            self.emit_i32(lhs);
            self.emit_i32(rhs);
            self.enc.op(op::I32_SHR_U);
            self.enc.op(op::I64_EXTEND_I32_U);
        } else if bop == BinOp::Shr
            && self.val_type(lhs) == ValType::I32
            && self.layout.ext32[lhs as usize].sign
            && is_shift_lt_32(self.func, rhs)
        {
            self.emit_i32(lhs);
            self.emit_i32(rhs);
            self.enc.op(op::I32_SHR_S);
            self.enc.op(op::I64_EXTEND_I32_S);
        } else {
            self.emit_i64(lhs);
            self.emit_i64(rhs);
            self.emit_int_arith_op_i64(bop);
        }
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_binop_imm(
        &mut self,
        v: ValueId,
        bop: BinOp,
        lhs: ValueId,
        rhs_imm: i64,
    ) -> Result<(), C5Error> {
        if is_fp_arith_op(bop) {
            let is_f32 = self.val_type(v) == ValType::F32;
            if is_f32 {
                self.emit_val_as(lhs, ValType::F32);
                self.enc.f32_const_bits(rhs_imm as u32);
            } else {
                self.emit_val_as(lhs, ValType::F64);
                self.enc.f64_const_bits(rhs_imm as u64);
            }
            self.emit_fp_arith_op(bop, is_f32);
            self.store_dst(v);
            return Ok(());
        }
        if is_fp_comparison_op(bop) {
            let is_f32 = self.val_type(lhs) == ValType::F32;
            self.emit_fp_cmp_imm(bop, lhs, rhs_imm, is_f32, self.val_type(v));
            self.store_dst(v);
            return Ok(());
        }
        if is_int_comparison_op(bop) {
            if self.layout.is_cmp32(self.func, v) {
                self.emit_i32(lhs);
                if matches!(bop, BinOp::Eq | BinOp::Ule) && rhs_imm == 0 {
                    self.enc.op(op::I32_EQZ);
                } else {
                    self.enc.i32_const(rhs_imm as i32);
                    self.emit_int_cmp_op_i32(bop);
                }
            } else {
                self.emit_i64(lhs);
                if matches!(bop, BinOp::Eq | BinOp::Ule) && rhs_imm == 0 {
                    self.enc.op(op::I64_EQZ);
                } else {
                    self.enc.i64_const(rhs_imm);
                    self.emit_int_cmp_op_i64(bop);
                }
            }
            if self.val_type(v) == ValType::I64 {
                self.enc.op(op::I64_EXTEND_I32_U);
            }
            self.store_dst(v);
            return Ok(());
        }
        if matches!(bop, BinOp::Mulh | BinOp::Mulhu) {
            self.emit_i64(lhs);
            self.enc.i64_const(rhs_imm);
            self.emit_mulh64_top(bop == BinOp::Mulh);
            self.store_dst(v);
            return Ok(());
        }
        if matches!(bop, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
            && is_div32(&self.func.div32, v)
        {
            self.emit_i32(lhs);
            self.enc.i32_const(rhs_imm as i32);
            self.emit_div32_op(bop, self.val_type(v));
            self.store_dst(v);
            return Ok(());
        }
        if bop == BinOp::Ror32 {
            self.emit_i32(lhs);
            self.enc.i32_const(rhs_imm as i32);
            self.enc.op(op::I32_ROTR);
            if self.val_type(v) == ValType::I64 {
                self.enc.op(op::I64_EXTEND_I32_U);
            }
            self.store_dst(v);
            return Ok(());
        }
        if self.val_type(v) == ValType::I32 {
            if bop == BinOp::And && (rhs_imm as u32) == u32::MAX {
                if self.is_self_move(v, lhs, ValType::I32) {
                    return Ok(());
                }
                self.emit_i32(lhs);
                self.store_dst(v);
                return Ok(());
            }
            self.emit_i32(lhs);
            self.enc.i32_const(rhs_imm as i32);
            self.emit_int_arith_op_i32(bop);
        } else if bop == BinOp::And
            && (rhs_imm as u64) <= 0xFFFF_FFFF
            && self.val_type(lhs) == ValType::I32
        {
            self.emit_i32(lhs);
            if rhs_imm as u64 != 0xFFFF_FFFF {
                self.enc.i32_const(rhs_imm as i32);
                self.enc.op(op::I32_AND);
            }
            self.enc.op(op::I64_EXTEND_I32_U);
        } else if bop == BinOp::Shru
            && (0..32).contains(&rhs_imm)
            && self.val_type(lhs) == ValType::I32
            && self.layout.ext32[lhs as usize].zero
        {
            self.emit_i32(lhs);
            if rhs_imm != 0 {
                self.enc.i32_const(rhs_imm as i32);
                self.enc.op(op::I32_SHR_U);
            }
            self.enc.op(op::I64_EXTEND_I32_U);
        } else if bop == BinOp::Shr
            && (0..32).contains(&rhs_imm)
            && self.val_type(lhs) == ValType::I32
            && self.layout.ext32[lhs as usize].sign
        {
            self.emit_i32(lhs);
            if rhs_imm != 0 {
                self.enc.i32_const(rhs_imm as i32);
                self.enc.op(op::I32_SHR_S);
            }
            self.enc.op(op::I64_EXTEND_I32_S);
        } else {
            self.emit_i64(lhs);
            self.enc.i64_const(rhs_imm);
            self.emit_int_arith_op_i64(bop);
        }
        self.store_dst(v);
        Ok(())
    }

    fn emit_div32_op(&mut self, bop: BinOp, dst_ty: ValType) {
        let opcode = match bop {
            BinOp::Div => op::I32_DIV_S,
            BinOp::Mod => op::I32_REM_S,
            BinOp::Divu => op::I32_DIV_U,
            BinOp::Modu => op::I32_REM_U,
            _ => unreachable!("non-div32 binop {bop:?}"),
        };
        self.enc.op(opcode);
        if dst_ty == ValType::I64 {
            self.enc.op(if matches!(bop, BinOp::Div | BinOp::Mod) {
                op::I64_EXTEND_I32_S
            } else {
                op::I64_EXTEND_I32_U
            });
        }
    }

    fn emit_int_arith_op_i32(&mut self, bop: BinOp) {
        let code = match bop {
            BinOp::Add => op::I32_ADD,
            BinOp::Sub => op::I32_SUB,
            BinOp::Mul => op::I32_MUL,
            BinOp::Div => op::I32_DIV_S,
            BinOp::Mod => op::I32_REM_S,
            BinOp::Divu => op::I32_DIV_U,
            BinOp::Modu => op::I32_REM_U,
            BinOp::And => op::I32_AND,
            BinOp::Or => op::I32_OR,
            BinOp::Xor => op::I32_XOR,
            BinOp::Shl => op::I32_SHL,
            BinOp::Shr => op::I32_SHR_S,
            BinOp::Shru => op::I32_SHR_U,
            BinOp::Ror | BinOp::Ror32 => op::I32_ROTR,
            _ => unreachable!("non-int binop {bop:?}"),
        };
        self.enc.op(code);
    }

    fn emit_int_arith_op_i64(&mut self, bop: BinOp) {
        let code = match bop {
            BinOp::Add => op::I64_ADD,
            BinOp::Sub => op::I64_SUB,
            BinOp::Mul => op::I64_MUL,
            BinOp::Div => op::I64_DIV_S,
            BinOp::Mod => op::I64_REM_S,
            BinOp::Divu => op::I64_DIV_U,
            BinOp::Modu => op::I64_REM_U,
            BinOp::And => op::I64_AND,
            BinOp::Or => op::I64_OR,
            BinOp::Xor => op::I64_XOR,
            BinOp::Shl => op::I64_SHL,
            BinOp::Shr => op::I64_SHR_S,
            BinOp::Shru => op::I64_SHR_U,
            BinOp::Ror => op::I64_ROTR,
            _ => unreachable!("non-int binop {bop:?}"),
        };
        self.enc.op(code);
    }

    pub(crate) fn emit_int_cmp_op_i64(&mut self, bop: BinOp) {
        let code = match bop {
            BinOp::Eq => op::I64_EQ,
            BinOp::Ne => op::I64_NE,
            BinOp::Lt => op::I64_LT_S,
            BinOp::Gt => op::I64_GT_S,
            BinOp::Le => op::I64_LE_S,
            BinOp::Ge => op::I64_GE_S,
            BinOp::Ult => op::I64_LT_U,
            BinOp::Ugt => op::I64_GT_U,
            BinOp::Ule => op::I64_LE_U,
            BinOp::Uge => op::I64_GE_U,
            _ => unreachable!("non-cmp binop {bop:?}"),
        };
        self.enc.op(code);
    }

    pub(crate) fn emit_int_cmp_op_i32(&mut self, bop: BinOp) {
        let code = match bop {
            BinOp::Eq => op::I32_EQ,
            BinOp::Ne => op::I32_NE,
            BinOp::Lt => op::I32_LT_S,
            BinOp::Gt => op::I32_GT_S,
            BinOp::Le => op::I32_LE_S,
            BinOp::Ge => op::I32_GE_S,
            BinOp::Ult => op::I32_LT_U,
            BinOp::Ugt => op::I32_GT_U,
            BinOp::Ule => op::I32_LE_U,
            BinOp::Uge => op::I32_GE_U,
            _ => unreachable!("non-cmp binop {bop:?}"),
        };
        self.enc.op(code);
    }

    fn emit_fp_arith_op(&mut self, bop: BinOp, is_f32: bool) {
        let code = match (bop, is_f32) {
            (BinOp::Fadd, true) => op::F32_ADD,
            (BinOp::Fadd, false) => op::F64_ADD,
            (BinOp::Fsub, true) => op::F32_SUB,
            (BinOp::Fsub, false) => op::F64_SUB,
            (BinOp::Fmul | BinOp::FmulContractible, true) => op::F32_MUL,
            (BinOp::Fmul | BinOp::FmulContractible, false) => op::F64_MUL,
            (BinOp::Fdiv, true) => op::F32_DIV,
            (BinOp::Fdiv, false) => op::F64_DIV,
            _ => unreachable!("non-fp arith {bop:?}"),
        };
        self.enc.op(code);
    }

    fn emit_fp_cmp(
        &mut self,
        bop: BinOp,
        lhs: ValueId,
        rhs: ValueId,
        is_f32: bool,
        dst_ty: ValType,
    ) {
        let ty = if is_f32 { ValType::F32 } else { ValType::F64 };
        match bop {
            BinOp::Fone => {
                self.emit_val_as(lhs, ty);
                self.emit_val_as(rhs, ty);
                self.enc.op(if is_f32 { op::F32_LT } else { op::F64_LT });
                self.emit_val_as(lhs, ty);
                self.emit_val_as(rhs, ty);
                self.enc.op(if is_f32 { op::F32_GT } else { op::F64_GT });
                self.enc.op(op::I32_OR);
            }
            BinOp::Funo => {
                self.emit_val_as(lhs, ty);
                self.emit_val_as(lhs, ty);
                self.enc.op(if is_f32 { op::F32_NE } else { op::F64_NE });
                self.emit_val_as(rhs, ty);
                self.emit_val_as(rhs, ty);
                self.enc.op(if is_f32 { op::F32_NE } else { op::F64_NE });
                self.enc.op(op::I32_OR);
            }
            _ => {
                self.emit_val_as(lhs, ty);
                self.emit_val_as(rhs, ty);
                self.emit_fp_cmp_op(bop, is_f32);
            }
        }
        if dst_ty == ValType::I64 {
            self.enc.op(op::I64_EXTEND_I32_U);
        }
    }

    fn emit_fp_cmp_imm(
        &mut self,
        bop: BinOp,
        lhs: ValueId,
        rhs_imm: i64,
        is_f32: bool,
        dst_ty: ValType,
    ) {
        let ty = if is_f32 { ValType::F32 } else { ValType::F64 };
        let push_rhs = |e: &mut Self| {
            if is_f32 {
                e.enc.f32_const_bits(rhs_imm as u32);
            } else {
                e.enc.f64_const_bits(rhs_imm as u64);
            }
        };
        match bop {
            BinOp::Fone => {
                self.emit_val_as(lhs, ty);
                push_rhs(self);
                self.enc.op(if is_f32 { op::F32_LT } else { op::F64_LT });
                self.emit_val_as(lhs, ty);
                push_rhs(self);
                self.enc.op(if is_f32 { op::F32_GT } else { op::F64_GT });
                self.enc.op(op::I32_OR);
            }
            BinOp::Funo => {
                self.emit_val_as(lhs, ty);
                self.emit_val_as(lhs, ty);
                self.enc.op(if is_f32 { op::F32_NE } else { op::F64_NE });
                push_rhs(self);
                push_rhs(self);
                self.enc.op(if is_f32 { op::F32_NE } else { op::F64_NE });
                self.enc.op(op::I32_OR);
            }
            _ => {
                self.emit_val_as(lhs, ty);
                push_rhs(self);
                self.emit_fp_cmp_op(bop, is_f32);
            }
        }
        if dst_ty == ValType::I64 {
            self.enc.op(op::I64_EXTEND_I32_U);
        }
    }

    fn emit_fp_cmp_op(&mut self, bop: BinOp, is_f32: bool) {
        let code = match (bop, is_f32) {
            (BinOp::Feq, true) => op::F32_EQ,
            (BinOp::Feq, false) => op::F64_EQ,
            (BinOp::Fne, true) => op::F32_NE,
            (BinOp::Fne, false) => op::F64_NE,
            (BinOp::Flt | BinOp::FltQuiet, true) => op::F32_LT,
            (BinOp::Flt | BinOp::FltQuiet, false) => op::F64_LT,
            (BinOp::Fgt | BinOp::FgtQuiet, true) => op::F32_GT,
            (BinOp::Fgt | BinOp::FgtQuiet, false) => op::F64_GT,
            (BinOp::Fle | BinOp::FleQuiet, true) => op::F32_LE,
            (BinOp::Fle | BinOp::FleQuiet, false) => op::F64_LE,
            (BinOp::Fge | BinOp::FgeQuiet, true) => op::F32_GE,
            (BinOp::Fge | BinOp::FgeQuiet, false) => op::F64_GE,
            _ => unreachable!("non-fp cmp {bop:?}"),
        };
        self.enc.op(code);
    }

    pub(crate) fn emit_neg(&mut self, v: ValueId, src: ValueId) {
        if self.val_type(v) == ValType::I32 {
            self.enc.i32_const(0);
            self.emit_i32(src);
            self.enc.op(op::I32_SUB);
        } else {
            self.enc.i64_const(0);
            self.emit_i64(src);
            self.enc.op(op::I64_SUB);
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_fneg(&mut self, v: ValueId, src: ValueId) {
        let is_f32 = self.val_type(v) == ValType::F32;
        if is_f32 {
            self.emit_val_as(src, ValType::F32);
            self.enc.op(op::F32_NEG);
        } else {
            self.emit_val_as(src, ValType::F64);
            self.enc.op(op::F64_NEG);
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_mul_add(
        &mut self,
        v: ValueId,
        a: ValueId,
        b: ValueId,
        c: ValueId,
        neg_product: bool,
    ) {
        if self.val_type(v) == ValType::I32 {
            self.emit_i32(c);
            self.emit_i32(a);
            self.emit_i32(b);
            self.enc.op(op::I32_MUL);
            self.enc.op(if neg_product {
                op::I32_SUB
            } else {
                op::I32_ADD
            });
        } else {
            self.emit_i64(c);
            self.emit_i64(a);
            self.emit_i64(b);
            self.enc.op(op::I64_MUL);
            self.enc.op(if neg_product {
                op::I64_SUB
            } else {
                op::I64_ADD
            });
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_shift_op(
        &mut self,
        v: ValueId,
        sop: BinOp,
        lhs: ValueId,
        rhs: ValueId,
        shift: BinOp,
        amount: u8,
    ) {
        if self.val_type(v) == ValType::I32 {
            self.emit_i32(lhs);
            self.emit_i32(rhs);
            self.enc.i32_const(i32::from(amount));
            self.emit_int_arith_op_i32(shift);
            self.emit_int_arith_op_i32(sop);
        } else {
            self.emit_i64(lhs);
            self.emit_i64(rhs);
            self.enc.i64_const(i64::from(amount));
            self.emit_int_arith_op_i64(shift);
            self.emit_int_arith_op_i64(sop);
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_bit_field(
        &mut self,
        v: ValueId,
        value: ValueId,
        lsb: u8,
        width: u8,
        signed: bool,
    ) {
        let is_i32 = self.val_type(v) == ValType::I32;
        if width == 0 {
            self.emit_zero(if is_i32 { ValType::I32 } else { ValType::I64 });
            self.store_dst(v);
            return;
        }
        if is_i32 {
            self.emit_i32(value);
            if signed {
                let left = 32 - i32::from(lsb) - i32::from(width);
                if left > 0 {
                    self.enc.i32_const(left);
                    self.enc.op(op::I32_SHL);
                }
                let right = 32 - i32::from(width);
                if right > 0 {
                    self.enc.i32_const(right);
                    self.enc.op(op::I32_SHR_S);
                }
            } else {
                if lsb > 0 {
                    self.enc.i32_const(i32::from(lsb));
                    self.enc.op(op::I32_SHR_U);
                }
                if width < 32 {
                    let mask = ((1u32 << width) - 1) as i32;
                    self.enc.i32_const(mask);
                    self.enc.op(op::I32_AND);
                }
            }
            self.store_dst(v);
            return;
        }
        self.emit_i64(value);
        if signed {
            let left = 64 - i64::from(lsb) - i64::from(width);
            if left > 0 {
                self.enc.i64_const(left);
                self.enc.op(op::I64_SHL);
            }
            let right = 64 - i64::from(width);
            if right > 0 {
                self.enc.i64_const(right);
                self.enc.op(op::I64_SHR_S);
            }
        } else {
            if lsb > 0 {
                self.enc.i64_const(i64::from(lsb));
                self.enc.op(op::I64_SHR_U);
            }
            if width < 64 {
                let mask = ((1u64 << width) - 1) as i64;
                self.enc.i64_const(mask);
                self.enc.op(op::I64_AND);
            }
        }
        self.store_dst(v);
    }

    /// 64x64 -> high-64 multiply via 32-bit limbs (fallback if `Mulh`/`Mulhu` appears).
    fn emit_mulh64(&mut self, lhs: ValueId, rhs: ValueId, signed: bool) {
        // Evaluate both operands onto the Wasm operand stack before writing
        // scratch locals so nested tree-inlined subexpressions cannot clobber them.
        self.emit_i64(lhs);
        self.emit_i64(rhs);
        self.emit_mulh64_top(signed);
    }

    fn emit_mulh64_top(&mut self, signed: bool) {
        let a = self.scratch_i64(0);
        let mid = self.scratch_i64(1);
        let b = self.scratch_i64(2);
        self.enc.local_set(b);
        self.enc.local_set(a);

        // Unsigned hi64(a * b) via 32-bit partial products:
        // a = a1*2^32 + a0, b = b1*2^32 + b0
        // t = (a0*b0 >> 32) + a1*b0; lo_mid = t & 0xFFFF_FFFF; hi_mid = t >> 32
        // hi = a1*b1 + hi_mid + ((lo_mid + a0*b1) >> 32)
        // Store `t` in `mid`.
        self.enc.local_get(a);
        self.enc.i64_const(0xFFFF_FFFF);
        self.enc.op(op::I64_AND);
        self.enc.local_get(b);
        self.enc.i64_const(0xFFFF_FFFF);
        self.enc.op(op::I64_AND);
        self.enc.op(op::I64_MUL);
        self.enc.i64_const(32);
        self.enc.op(op::I64_SHR_U);

        self.enc.local_get(a);
        self.enc.i64_const(32);
        self.enc.op(op::I64_SHR_U);
        self.enc.local_get(b);
        self.enc.i64_const(0xFFFF_FFFF);
        self.enc.op(op::I64_AND);
        self.enc.op(op::I64_MUL);
        self.enc.op(op::I64_ADD);
        self.enc.local_set(mid);

        // a1 * b1 + (mid >> 32)
        self.enc.local_get(a);
        self.enc.i64_const(32);
        self.enc.op(op::I64_SHR_U);
        self.enc.local_get(b);
        self.enc.i64_const(32);
        self.enc.op(op::I64_SHR_U);
        self.enc.op(op::I64_MUL);
        self.enc.local_get(mid);
        self.enc.i64_const(32);
        self.enc.op(op::I64_SHR_U);
        self.enc.op(op::I64_ADD);

        // + (((mid & 0xFFFF_FFFF) + a0 * b1) >> 32)
        self.enc.local_get(mid);
        self.enc.i64_const(0xFFFF_FFFF);
        self.enc.op(op::I64_AND);
        self.enc.local_get(a);
        self.enc.i64_const(0xFFFF_FFFF);
        self.enc.op(op::I64_AND);
        self.enc.local_get(b);
        self.enc.i64_const(32);
        self.enc.op(op::I64_SHR_U);
        self.enc.op(op::I64_MUL);
        self.enc.op(op::I64_ADD);
        self.enc.i64_const(32);
        self.enc.op(op::I64_SHR_U);
        self.enc.op(op::I64_ADD);

        if signed {
            // Adjust unsigned product to signed: hi -= ((a >>s 63) & b) + ((b >>s 63) & a).
            self.enc.local_get(a);
            self.enc.i64_const(63);
            self.enc.op(op::I64_SHR_S);
            self.enc.local_get(b);
            self.enc.op(op::I64_AND);
            self.enc.op(op::I64_SUB);

            self.enc.local_get(b);
            self.enc.i64_const(63);
            self.enc.op(op::I64_SHR_S);
            self.enc.local_get(a);
            self.enc.op(op::I64_AND);
            self.enc.op(op::I64_SUB);
        }
    }

    pub(crate) fn emit_udiv128(&mut self, v: ValueId, hi: ValueId, lo: ValueId, divisor: ValueId) {
        // Software restoring 64-step 128/64 -> 64 quotient (`hi < divisor`).
        let rem = self.scratch_i64(0);
        let quo = self.scratch_i64(1);
        let div = self.scratch_i64(2);
        let cnt = self.scratch_i32(0);
        let carry = self.scratch_i32(1);

        // Evaluate all three operands onto the stack before writing scratches.
        self.emit_i64(hi);
        self.emit_i64(lo);
        self.emit_i64(divisor);
        self.enc.local_set(div);
        self.enc.local_set(quo);
        self.enc.local_set(rem);
        self.enc.i32_const(64);
        self.enc.local_set(cnt);

        self.enc
            .loop_(crate::badc_codegen::wasm::encode::BlockType::Empty);
        // carry = (rem >> 63) as i32
        self.enc.local_get(rem);
        self.enc.i64_const(63);
        self.enc.op(op::I64_SHR_U);
        self.enc.op(op::I32_WRAP_I64);
        self.enc.local_set(carry);
        // rem = (rem << 1) | (quo >> 63)
        self.enc.local_get(rem);
        self.enc.i64_const(1);
        self.enc.op(op::I64_SHL);
        self.enc.local_get(quo);
        self.enc.i64_const(63);
        self.enc.op(op::I64_SHR_U);
        self.enc.op(op::I64_OR);
        self.enc.local_set(rem);
        // quo <<= 1
        self.enc.local_get(quo);
        self.enc.i64_const(1);
        self.enc.op(op::I64_SHL);
        self.enc.local_set(quo);
        // if carry != 0 || rem >=u div { rem -= div; quo |= 1; }
        self.enc.local_get(carry);
        self.enc.local_get(rem);
        self.enc.local_get(div);
        self.enc.op(op::I64_GE_U);
        self.enc.op(op::I32_OR);
        self.enc
            .if_(crate::badc_codegen::wasm::encode::BlockType::Empty);
        self.enc.local_get(rem);
        self.enc.local_get(div);
        self.enc.op(op::I64_SUB);
        self.enc.local_set(rem);
        self.enc.local_get(quo);
        self.enc.i64_const(1);
        self.enc.op(op::I64_OR);
        self.enc.local_set(quo);
        self.enc.end();
        // if (--cnt != 0) br 0
        self.enc.local_get(cnt);
        self.enc.i32_const(1);
        self.enc.op(op::I32_SUB);
        self.enc.local_tee(cnt);
        self.enc.br_if(0);
        self.enc.end();

        self.enc.local_get(quo);
        self.store_dst(v);
    }

    pub(crate) fn emit_bit_count(
        &mut self,
        v: ValueId,
        cop: BitCountOp,
        value: ValueId,
        width: u8,
    ) {
        if width <= 4 {
            match cop {
                BitCountOp::Clz => {
                    self.emit_i32(value);
                    self.enc.op(op::I32_CLZ);
                }
                BitCountOp::Ctz => {
                    self.emit_i32(value);
                    self.enc.op(op::I32_CTZ);
                }
                BitCountOp::Popcount => {
                    self.emit_i32(value);
                    self.enc.op(op::I32_POPCNT);
                }
                BitCountOp::Clrsb => {
                    let s = self.scratch_i32(0);
                    self.emit_i32(value);
                    self.enc.local_tee(s);
                    self.enc.local_get(s);
                    self.enc.i32_const(1);
                    self.enc.op(op::I32_SHL);
                    self.enc.op(op::I32_XOR);
                    self.enc.i32_const(1);
                    self.enc.op(op::I32_OR);
                    self.enc.op(op::I32_CLZ);
                }
            }
            if self.val_type(v) == ValType::I64 {
                self.enc.op(op::I64_EXTEND_I32_U);
            }
        } else {
            match cop {
                BitCountOp::Clz => {
                    self.emit_i64(value);
                    self.enc.op(op::I64_CLZ);
                }
                BitCountOp::Ctz => {
                    self.emit_i64(value);
                    self.enc.op(op::I64_CTZ);
                }
                BitCountOp::Popcount => {
                    self.emit_i64(value);
                    self.enc.op(op::I64_POPCNT);
                }
                BitCountOp::Clrsb => {
                    let s = self.scratch_i64(0);
                    self.emit_i64(value);
                    self.enc.local_tee(s);
                    self.enc.local_get(s);
                    self.enc.i64_const(1);
                    self.enc.op(op::I64_SHL);
                    self.enc.op(op::I64_XOR);
                    self.enc.i64_const(1);
                    self.enc.op(op::I64_OR);
                    self.enc.op(op::I64_CLZ);
                }
            }
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_bswap(&mut self, v: ValueId, value: ValueId, width: u8) {
        match width {
            2 => {
                let s = self.scratch_i32(0);
                self.emit_i32(value);
                self.enc.local_tee(s);
                self.enc.i32_const(0xFF);
                self.enc.op(op::I32_AND);
                self.enc.i32_const(8);
                self.enc.op(op::I32_SHL);
                self.enc.local_get(s);
                self.enc.i32_const(8);
                self.enc.op(op::I32_SHR_U);
                self.enc.i32_const(0xFF);
                self.enc.op(op::I32_AND);
                self.enc.op(op::I32_OR);
                if self.val_type(v) == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
            }
            4 => {
                let s = self.scratch_i32(0);
                self.emit_i32(value);
                self.enc.local_tee(s);
                self.enc.i32_const(0x00FF_00FF);
                self.enc.op(op::I32_AND);
                self.enc.i32_const(8);
                self.enc.op(op::I32_ROTR);
                self.enc.local_get(s);
                self.enc.i32_const(0xFF00_FF00u32 as i32);
                self.enc.op(op::I32_AND);
                self.enc.i32_const(8);
                self.enc.op(op::I32_ROTL);
                self.enc.op(op::I32_OR);
                if self.val_type(v) == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
            }
            _ => {
                let s = self.scratch_i64(0);
                // Swap the 32-bit halves,
                self.emit_i64(value);
                self.enc.i64_const(32);
                self.enc.op(op::I64_ROTR);
                self.enc.local_tee(s);
                // then the 16-bit pairs,
                self.enc.i64_const(0x0000_FFFF_0000_FFFFu64 as i64);
                self.enc.op(op::I64_AND);
                self.enc.i64_const(16);
                self.enc.op(op::I64_SHL);
                self.enc.local_get(s);
                self.enc.i64_const(16);
                self.enc.op(op::I64_SHR_U);
                self.enc.i64_const(0x0000_FFFF_0000_FFFFu64 as i64);
                self.enc.op(op::I64_AND);
                self.enc.op(op::I64_OR);
                self.enc.local_tee(s);
                // then adjacent bytes.
                self.enc.i64_const(0x00FF_00FF_00FF_00FFu64 as i64);
                self.enc.op(op::I64_AND);
                self.enc.i64_const(8);
                self.enc.op(op::I64_SHL);
                self.enc.local_get(s);
                self.enc.i64_const(8);
                self.enc.op(op::I64_SHR_U);
                self.enc.i64_const(0x00FF_00FF_00FF_00FFu64 as i64);
                self.enc.op(op::I64_AND);
                self.enc.op(op::I64_OR);
            }
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_fp_cast(&mut self, v: ValueId, kind: FpCastKind, value: ValueId) {
        let src_f32 = self.val_type(value) == ValType::F32;
        match kind {
            FpCastKind::FpToInt | FpCastKind::FpToIntSat => {
                if src_f32 {
                    self.emit_val_as(value, ValType::F32);
                    self.enc.op_fc(op::FC_I64_TRUNC_SAT_F32_S);
                } else {
                    self.emit_val_as(value, ValType::F64);
                    self.enc.op_fc(op::FC_I64_TRUNC_SAT_F64_S);
                }
            }
            FpCastKind::UFpToInt | FpCastKind::UFpToIntSat => {
                if src_f32 {
                    self.emit_val_as(value, ValType::F32);
                    self.enc.op_fc(op::FC_I64_TRUNC_SAT_F32_U);
                } else {
                    self.emit_val_as(value, ValType::F64);
                    self.enc.op_fc(op::FC_I64_TRUNC_SAT_F64_U);
                }
            }
            FpCastKind::IntToFp => {
                if self.layout.ext32[value as usize].sign && self.val_type(value) == ValType::I32 {
                    self.emit_i32(value);
                    if self.val_type(v) == ValType::F32 {
                        self.enc.op(op::F32_CONVERT_I32_S);
                    } else {
                        self.enc.op(op::F64_CONVERT_I32_S);
                    }
                } else {
                    self.emit_i64(value);
                    if self.val_type(v) == ValType::F32 {
                        self.enc.op(op::F32_CONVERT_I64_S);
                    } else {
                        self.enc.op(op::F64_CONVERT_I64_S);
                    }
                }
            }
            FpCastKind::UIntToFp => {
                if self.layout.ext32[value as usize].zero && self.val_type(value) == ValType::I32 {
                    self.emit_i32(value);
                    if self.val_type(v) == ValType::F32 {
                        self.enc.op(op::F32_CONVERT_I32_U);
                    } else {
                        self.enc.op(op::F64_CONVERT_I32_U);
                    }
                } else {
                    self.emit_i64(value);
                    if self.val_type(v) == ValType::F32 {
                        self.enc.op(op::F32_CONVERT_I64_U);
                    } else {
                        self.enc.op(op::F64_CONVERT_I64_U);
                    }
                }
            }
            FpCastKind::F32ToF64 => {
                self.emit_val_as(value, ValType::F32);
                self.enc.op(op::F64_PROMOTE_F32);
            }
            FpCastKind::F64ToF32 => {
                self.emit_val_as(value, ValType::F64);
                self.enc.op(op::F32_DEMOTE_F64);
            }
            FpCastKind::FpBits => {
                self.emit_val_as(value, ValType::F64);
                self.enc.op(op::I64_REINTERPRET_F64);
            }
            FpCastKind::BitsFp => {
                self.emit_i64(value);
                self.enc.op(op::F64_REINTERPRET_I64);
            }
        }
        self.store_dst(v);
    }
}
