//! WebAssembly 2.0 128-bit SIMD (`v128`, `0xFD`) SSA instruction lowering.

use super::FuncEmitter;
use crate::c5::codegen::wasm::encode::{MemArg, ValType, op, simd_op};
use crate::c5::error::C5Error;
use crate::c5::ir::{BinOp, LoadKind, StoreKind, ValueId, VecLane};
use crate::c5::simd::{self, Cvt, Sem};

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    pub(crate) fn emit_vec_const(
        &mut self,
        v: ValueId,
        imm: i64,
        kind: StoreKind,
        bytes: u8,
    ) -> Result<(), C5Error> {
        if bytes != 8 && bytes != 16 {
            return Err(self.unsupported("unsupported vector constant width"));
        }
        let mut raw = [0u8; 16];
        match kind {
            StoreKind::I8 => raw.fill(imm as u8),
            StoreKind::I16 => {
                let le = (imm as u16).to_le_bytes();
                for chunk in raw.as_chunks_mut::<2>().0 {
                    *chunk = le;
                }
            }
            StoreKind::I32 | StoreKind::F32 => {
                let le = (imm as u32).to_le_bytes();
                for chunk in raw.as_chunks_mut::<4>().0 {
                    *chunk = le;
                }
            }
            StoreKind::I64 | StoreKind::F64 => {
                let le = (imm as u64).to_le_bytes();
                for chunk in raw.as_chunks_mut::<8>().0 {
                    *chunk = le;
                }
            }
            _ => return Err(self.unsupported("unsupported vector constant lane kind")),
        }
        if bytes == 8 {
            let mut lo = [0u8; 8];
            lo.copy_from_slice(&raw[..8]);
            self.enc.f64_const_bits(u64::from_le_bytes(lo));
        } else {
            self.enc.v128_const(raw);
        }
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_vec_splat(
        &mut self,
        v: ValueId,
        value: ValueId,
        kind: StoreKind,
        bytes: u8,
    ) -> Result<(), C5Error> {
        if bytes != 16 {
            return Err(self.unsupported("non-128-bit vector splat"));
        }
        match kind {
            StoreKind::I8 => {
                self.emit_i32(value);
                self.enc.op_fd(simd_op::I8X16_SPLAT);
            }
            StoreKind::I16 => {
                self.emit_i32(value);
                self.enc.op_fd(simd_op::I16X8_SPLAT);
            }
            StoreKind::I32 => {
                self.emit_i32(value);
                self.enc.op_fd(simd_op::I32X4_SPLAT);
            }
            StoreKind::I64 => {
                self.emit_i64(value);
                self.enc.op_fd(simd_op::I64X2_SPLAT);
            }
            StoreKind::F32 => {
                self.emit_val_as(value, ValType::F32);
                self.enc.op_fd(simd_op::F32X4_SPLAT);
            }
            StoreKind::F64 => {
                self.emit_val_as(value, ValType::F64);
                self.enc.op_fd(simd_op::F64X2_SPLAT);
            }
            _ => return Err(self.unsupported("unsupported vector splat lane kind")),
        }
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_vec_insert(
        &mut self,
        v: ValueId,
        vec_val: ValueId,
        value: ValueId,
        off: u8,
        kind: StoreKind,
        bytes: u8,
    ) -> Result<(), C5Error> {
        if bytes != 16 {
            return Err(self.unsupported("non-128-bit vector lane insert"));
        }
        let width = kind.bytes();
        if width == 0 || !off.is_multiple_of(width) || u16::from(off) + u16::from(width) > 16 {
            return Err(C5Error::internal(alloc::format!(
                "wasm: out-of-range VecInsert off={off} width={width}"
            )));
        }
        let lane = off / width;
        self.emit_v128(vec_val);
        match kind {
            StoreKind::I8 => {
                self.emit_i32(value);
                self.enc.op_fd_lane(simd_op::I8X16_REPLACE_LANE, lane);
            }
            StoreKind::I16 => {
                self.emit_i32(value);
                self.enc.op_fd_lane(simd_op::I16X8_REPLACE_LANE, lane);
            }
            StoreKind::I32 => {
                self.emit_i32(value);
                self.enc.op_fd_lane(simd_op::I32X4_REPLACE_LANE, lane);
            }
            StoreKind::I64 => {
                self.emit_i64(value);
                self.enc.op_fd_lane(simd_op::I64X2_REPLACE_LANE, lane);
            }
            StoreKind::F32 => {
                self.emit_val_as(value, ValType::F32);
                self.enc.op_fd_lane(simd_op::F32X4_REPLACE_LANE, lane);
            }
            StoreKind::F64 => {
                self.emit_val_as(value, ValType::F64);
                self.enc.op_fd_lane(simd_op::F64X2_REPLACE_LANE, lane);
            }
            _ => return Err(self.unsupported("unsupported vector lane insert kind")),
        }
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_vec_extract(
        &mut self,
        v: ValueId,
        vec_val: ValueId,
        off: u8,
        kind: LoadKind,
        bytes: u8,
    ) -> Result<(), C5Error> {
        if bytes != 16 {
            return Err(self.unsupported("non-128-bit vector lane extract"));
        }
        let width = kind.bytes();
        if width == 0 || !off.is_multiple_of(width) || u16::from(off) + u16::from(width) > 16 {
            return Err(C5Error::internal(alloc::format!(
                "wasm: out-of-range VecExtract off={off} width={width}"
            )));
        }
        let lane = off / width;
        let dst_ty = self.val_type(v);
        self.emit_v128(vec_val);
        match kind {
            LoadKind::I8 => {
                self.enc.op_fd_lane(simd_op::I8X16_EXTRACT_LANE_S, lane);
                if dst_ty == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_S);
                }
            }
            LoadKind::U8 => {
                self.enc.op_fd_lane(simd_op::I8X16_EXTRACT_LANE_U, lane);
                if dst_ty == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
            }
            LoadKind::I16 => {
                self.enc.op_fd_lane(simd_op::I16X8_EXTRACT_LANE_S, lane);
                if dst_ty == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_S);
                }
            }
            LoadKind::U16 => {
                self.enc.op_fd_lane(simd_op::I16X8_EXTRACT_LANE_U, lane);
                if dst_ty == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
            }
            LoadKind::I32 => {
                self.enc.op_fd_lane(simd_op::I32X4_EXTRACT_LANE, lane);
                if dst_ty == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_S);
                }
            }
            LoadKind::U32 => {
                self.enc.op_fd_lane(simd_op::I32X4_EXTRACT_LANE, lane);
                if dst_ty == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
            }
            LoadKind::I64 => {
                self.enc.op_fd_lane(simd_op::I64X2_EXTRACT_LANE, lane);
                if dst_ty == ValType::I32 {
                    self.enc.op(op::I32_WRAP_I64);
                }
            }
            LoadKind::F32 => {
                self.enc.op_fd_lane(simd_op::F32X4_EXTRACT_LANE, lane);
                if dst_ty == ValType::F64 {
                    self.enc.op(op::F64_PROMOTE_F32);
                }
            }
            LoadKind::F64 => {
                self.enc.op_fd_lane(simd_op::F64X2_EXTRACT_LANE, lane);
            }
            _ => return Err(self.unsupported("unsupported vector lane extract kind")),
        }
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_vec_binop(
        &mut self,
        v: ValueId,
        bop: BinOp,
        lane: VecLane,
        bytes: u8,
        lhs: ValueId,
        rhs: ValueId,
    ) -> Result<(), C5Error> {
        if bytes != 16 {
            return Err(self.unsupported("non-128-bit vector binary operation"));
        }
        if bop == BinOp::Mul && lane == VecLane::I8 {
            // Evaluate both operands before touching scratch locals so nested
            // tree-inlined `i8x16` multiplies cannot collide on scratch slots.
            self.emit_v128(lhs);
            self.emit_v128(rhs);
            let s0 = self.scratch_v128(0);
            let s1 = self.scratch_v128(1);
            self.enc.local_set(s1);
            self.enc.local_set(s0);
            self.enc.local_get(s0);
            self.enc.local_get(s1);
            self.enc.op_fd(simd_op::I16X8_EXTMUL_LOW_I8X16_U);
            self.enc.local_get(s0);
            self.enc.local_get(s1);
            self.enc.op_fd(simd_op::I16X8_EXTMUL_HIGH_I8X16_U);
            self.enc.i8x16_shuffle([
                0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30,
            ]);
            self.store_dst(v);
            return Ok(());
        }
        let sub = match (bop, lane) {
            (BinOp::And, _) => simd_op::V128_AND,
            (BinOp::Or, _) => simd_op::V128_OR,
            (BinOp::Xor, _) => simd_op::V128_XOR,
            (BinOp::Add, VecLane::I8) => simd_op::I8X16_ADD,
            (BinOp::Add, VecLane::I16) => simd_op::I16X8_ADD,
            (BinOp::Add, VecLane::I32) => simd_op::I32X4_ADD,
            (BinOp::Add, VecLane::I64) => simd_op::I64X2_ADD,
            (BinOp::Sub, VecLane::I8) => simd_op::I8X16_SUB,
            (BinOp::Sub, VecLane::I16) => simd_op::I16X8_SUB,
            (BinOp::Sub, VecLane::I32) => simd_op::I32X4_SUB,
            (BinOp::Sub, VecLane::I64) => simd_op::I64X2_SUB,
            (BinOp::Mul, VecLane::I16) => simd_op::I16X8_MUL,
            (BinOp::Mul, VecLane::I32) => simd_op::I32X4_MUL,
            (BinOp::Mul, VecLane::I64) => simd_op::I64X2_MUL,
            (BinOp::Fadd, VecLane::F32) => simd_op::F32X4_ADD,
            (BinOp::Fadd, VecLane::F64) => simd_op::F64X2_ADD,
            (BinOp::Fsub, VecLane::F32) => simd_op::F32X4_SUB,
            (BinOp::Fsub, VecLane::F64) => simd_op::F64X2_SUB,
            (BinOp::Fmul | BinOp::FmulContractible, VecLane::F32) => simd_op::F32X4_MUL,
            (BinOp::Fmul | BinOp::FmulContractible, VecLane::F64) => simd_op::F64X2_MUL,
            (BinOp::Fdiv, VecLane::F32) => simd_op::F32X4_DIV,
            (BinOp::Fdiv, VecLane::F64) => simd_op::F64X2_DIV,
            _ => return Err(self.unsupported("unsupported vector binary operation")),
        };
        self.emit_v128(lhs);
        self.emit_v128(rhs);
        self.enc.op_fd(sub);
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_simd_val(
        &mut self,
        v: ValueId,
        op_id: u32,
        imm: Option<u8>,
        args: &[ValueId],
    ) -> Result<(), C5Error> {
        self.emit_simd_core(op_id, imm, args, false)?;
        self.store_dst(v);
        Ok(())
    }

    /// Lower memory-addressed `Inst::Simd` (emitted at `-O0` for GNU vector
    /// ops before `passes::simd_values` runs): `args[0]` is the destination
    /// slot address, `args[1..]` are source vector addresses (or scalar shift).
    pub(crate) fn emit_simd_mem(
        &mut self,
        op_id: u32,
        imm: Option<u8>,
        args: &[ValueId],
    ) -> Result<(), C5Error> {
        if args.is_empty() {
            return Err(self.unsupported("empty memory SIMD instruction"));
        }
        self.emit_addr(args[0]);
        self.emit_simd_core(op_id, imm, &args[1..], true)?;
        self.enc.v128_store(MemArg::new(0, 0));
        Ok(())
    }

    fn emit_simd_vec_arg(&mut self, arg: ValueId, from_mem: bool) {
        if from_mem {
            self.emit_addr(arg);
            self.enc.v128_load(MemArg::new(0, 0));
        } else {
            self.emit_v128(arg);
        }
    }

    fn emit_simd_core(
        &mut self,
        op_id: u32,
        imm: Option<u8>,
        args: &[ValueId],
        from_mem: bool,
    ) -> Result<(), C5Error> {
        let row = simd::get(op_id);
        if !simd::on_target(op_id, self.ctx.target) || row.bytes != 16 {
            return Err(self.unsupported("non-WebAssembly SIMD operation"));
        }
        match row.sem {
            Sem::Shl(w) | Sem::Sar(w) | Sem::Shr(w) => {
                let sub = match (row.sem, w) {
                    (Sem::Shl(_), 1) => simd_op::I8X16_SHL,
                    (Sem::Shl(_), 2) => simd_op::I16X8_SHL,
                    (Sem::Shl(_), 4) => simd_op::I32X4_SHL,
                    (Sem::Shl(_), 8) => simd_op::I64X2_SHL,
                    (Sem::Sar(_), 1) => simd_op::I8X16_SHR_S,
                    (Sem::Sar(_), 2) => simd_op::I16X8_SHR_S,
                    (Sem::Sar(_), 4) => simd_op::I32X4_SHR_S,
                    (Sem::Sar(_), 8) => simd_op::I64X2_SHR_S,
                    (Sem::Shr(_), 1) => simd_op::I8X16_SHR_U,
                    (Sem::Shr(_), 2) => simd_op::I16X8_SHR_U,
                    (Sem::Shr(_), 4) => simd_op::I32X4_SHR_U,
                    (Sem::Shr(_), 8) => simd_op::I64X2_SHR_U,
                    _ => return Err(self.unsupported("unsupported SIMD shift width")),
                };
                let bits = 8 * w;
                if let Some(c) = imm {
                    if c >= bits {
                        if matches!(row.sem, Sem::Sar(_)) {
                            self.emit_simd_vec_arg(args[0], from_mem);
                            self.enc.i32_const(i32::from(bits - 1));
                            self.enc.op_fd(sub);
                        } else {
                            self.enc.v128_const_zero();
                        }
                    } else {
                        self.emit_simd_vec_arg(args[0], from_mem);
                        self.enc.i32_const(i32::from(c));
                        self.enc.op_fd(sub);
                    }
                } else {
                    self.emit_simd_vec_arg(args[0], from_mem);
                    self.emit_i32(args[1]);
                    self.enc.op_fd(sub);
                }
            }
            Sem::ShrBytes => {
                let n = usize::from(imm.unwrap_or(0)).min(16);
                let mut lanes = [16u8; 16];
                for (i, slot) in lanes.iter_mut().enumerate() {
                    if i + n < 16 {
                        *slot = (i + n) as u8;
                    }
                }
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.v128_const_zero();
                self.enc.i8x16_shuffle(lanes);
            }
            Sem::BitSelect => {
                // Sem::BitSelect args = [mask, v_true, v_false];
                // Wasm v128.bitselect takes stack order (v_true, v_false, mask).
                self.emit_simd_vec_arg(args[1], from_mem);
                self.emit_simd_vec_arg(args[2], from_mem);
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(simd_op::V128_BITSELECT);
            }
            Sem::PairAddLongAcc(4, false) => {
                // Evaluate both operands before touching scratch local.
                self.emit_simd_vec_arg(args[0], from_mem);
                self.emit_simd_vec_arg(args[1], from_mem);
                let s0 = self.scratch_v128(0);
                self.enc.local_set(s0);
                // Even u32 lanes [0, 2] -> low two u32 lanes -> u64x2
                self.enc.local_get(s0);
                self.enc.local_get(s0);
                self.enc.i8x16_shuffle([
                    0, 1, 2, 3, 8, 9, 10, 11, 0, 0, 0, 0, 0, 0, 0, 0,
                ]);
                self.enc.op_fd(simd_op::I64X2_EXTEND_LOW_I32X4_U);
                // Odd u32 lanes [1, 3] -> low two u32 lanes -> u64x2
                self.enc.local_get(s0);
                self.enc.local_get(s0);
                self.enc.i8x16_shuffle([
                    4, 5, 6, 7, 12, 13, 14, 15, 0, 0, 0, 0, 0, 0, 0, 0,
                ]);
                self.enc.op_fd(simd_op::I64X2_EXTEND_LOW_I32X4_U);
                self.enc.op_fd(simd_op::I64X2_ADD);
                self.enc.op_fd(simd_op::I64X2_ADD);
            }
            Sem::Neg(w) => {
                let sub = match w {
                    1 => simd_op::I8X16_NEG,
                    2 => simd_op::I16X8_NEG,
                    4 => simd_op::I32X4_NEG,
                    8 => simd_op::I64X2_NEG,
                    _ => return Err(self.unsupported("unsupported SIMD neg width")),
                };
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(sub);
            }
            Sem::FNeg(w) => {
                let sub = match w {
                    4 => simd_op::F32X4_NEG,
                    8 => simd_op::F64X2_NEG,
                    _ => return Err(self.unsupported("unsupported SIMD fneg width")),
                };
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(sub);
            }
            Sem::Not => {
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(simd_op::V128_NOT);
            }
            Sem::Convert(Cvt::IntToSingle) => {
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(simd_op::F32X4_CONVERT_I32X4_S);
            }
            Sem::Convert(Cvt::IntToDouble) => {
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(simd_op::F64X2_CONVERT_LOW_I32X4_S);
            }
            Sem::PairAddLong(1, false) => {
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(simd_op::I16X8_EXTADD_PAIRWISE_I8X16_U);
            }
            Sem::PairAddLong(2, false) => {
                self.emit_simd_vec_arg(args[0], from_mem);
                self.enc.op_fd(simd_op::I32X4_EXTADD_PAIRWISE_I16X8_U);
            }
            Sem::MulLo(8) => {
                self.emit_simd_vec_arg(args[0], from_mem);
                self.emit_simd_vec_arg(args[1], from_mem);
                self.enc.op_fd(simd_op::I64X2_MUL);
            }
            Sem::CmpEq(w)
            | Sem::CmpGt(w)
            | Sem::CmpGe(w)
            | Sem::CmpHi(w)
            | Sem::CmpHs(w) => {
                let sub = match (row.sem, w) {
                    (Sem::CmpEq(_), 1) => simd_op::I8X16_EQ,
                    (Sem::CmpEq(_), 2) => simd_op::I16X8_EQ,
                    (Sem::CmpEq(_), 4) => simd_op::I32X4_EQ,
                    (Sem::CmpEq(_), 8) => simd_op::I64X2_EQ,
                    (Sem::CmpGt(_), 1) => simd_op::I8X16_GT_S,
                    (Sem::CmpGt(_), 2) => simd_op::I16X8_GT_S,
                    (Sem::CmpGt(_), 4) => simd_op::I32X4_GT_S,
                    (Sem::CmpGt(_), 8) => simd_op::I64X2_GT_S,
                    (Sem::CmpGe(_), 1) => simd_op::I8X16_GE_S,
                    (Sem::CmpGe(_), 2) => simd_op::I16X8_GE_S,
                    (Sem::CmpGe(_), 4) => simd_op::I32X4_GE_S,
                    (Sem::CmpGe(_), 8) => simd_op::I64X2_GE_S,
                    (Sem::CmpHi(_), 1) => simd_op::I8X16_GT_U,
                    (Sem::CmpHi(_), 2) => simd_op::I16X8_GT_U,
                    (Sem::CmpHi(_), 4) => simd_op::I32X4_GT_U,
                    (Sem::CmpHs(_), 1) => simd_op::I8X16_GE_U,
                    (Sem::CmpHs(_), 2) => simd_op::I16X8_GE_U,
                    (Sem::CmpHs(_), 4) => simd_op::I32X4_GE_U,
                    _ => return Err(self.unsupported("unsupported SIMD integer comparison")),
                };
                self.emit_simd_vec_arg(args[0], from_mem);
                self.emit_simd_vec_arg(args[1], from_mem);
                self.enc.op_fd(sub);
            }
            Sem::FloatRel(w, pred) => {
                let sub = match (w, pred) {
                    (4, 0) => simd_op::F32X4_EQ,
                    (4, 13) => simd_op::F32X4_GE,
                    (4, 14) => simd_op::F32X4_GT,
                    (8, 0) => simd_op::F64X2_EQ,
                    (8, 13) => simd_op::F64X2_GE,
                    (8, 14) => simd_op::F64X2_GT,
                    _ => return Err(self.unsupported("unsupported SIMD float comparison")),
                };
                self.emit_simd_vec_arg(args[0], from_mem);
                self.emit_simd_vec_arg(args[1], from_mem);
                self.enc.op_fd(sub);
            }
            _ => return Err(self.unsupported("unsupported WebAssembly SIMD operation")),
        }
        Ok(())
    }
}
