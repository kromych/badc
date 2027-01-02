//! Top-level per-instruction dispatch for WebAssembly SSA emission.

use super::FuncEmitter;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{Inst, LoadKind, ValueId};
use crate::badc_codegen::wasm::encode::{ValType, op};

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    pub(crate) fn emit_inst(&mut self, v: ValueId) -> Result<(), C5Error> {
        let vi = v as usize;
        if !self.layout.live[vi] || self.layout.tree_inline[vi] || self.layout.direct_param_ref[vi]
        {
            return Ok(());
        }
        self.emit_inst_body(v)?;
        self.take_deferred_err()
    }

    pub(crate) fn emit_inst_body(&mut self, v: ValueId) -> Result<(), C5Error> {
        match &self.func.insts[v as usize] {
            // Constants, undef, phis, and markers emit no bytecode at def site.
            Inst::Imm(_)
            | Inst::Undef
            | Inst::Phi { .. }
            | Inst::AllocaInit(_)
            | Inst::LifetimeEnd(_) => {}

            Inst::ImmData(off) => {
                let dst_ty = self.val_type(v);
                if let Some(&sym_idx) = self.extern_data_map.get(&v) {
                    self.emit_extern_data_addr(sym_idx, false, dst_ty)?;
                } else {
                    self.emit_local_data_addr(*off as u32, false, dst_ty);
                }
                self.store_dst(v);
            }

            Inst::TlsAddr(off) => {
                let dst_ty = self.val_type(v);
                if let Some(&sym_idx) = self.extern_tls_map.get(&v) {
                    self.emit_extern_data_addr(sym_idx, true, dst_ty)?;
                } else {
                    self.emit_local_data_addr(*off as u32, true, dst_ty);
                }
                self.store_dst(v);
            }

            Inst::ImmCode(ent_pc) => {
                self.emit_code_addr(v, *ent_pc)?;
                self.store_dst(v);
            }

            Inst::ImmExtCode(binding_idx) => {
                let dst_ty = self.val_type(v);
                let wasm_idx = self.resolve_binding_callee(*binding_idx).map(|(i, _)| i);
                match wasm_idx {
                    Some(idx) => self.emit_code_addr_from_wasm_idx(idx, dst_ty),
                    None => {
                        return Err(C5Error::hard(
                            crate::badc_codegen::diag::Code::UNDEFINED_SYMBOL,
                            alloc::format!("undefined imported function binding {binding_idx}"),
                        ));
                    }
                }
                self.store_dst(v);
            }

            Inst::BlockAddr(target_blk) => {
                let id = self
                    .block_to_id
                    .and_then(|m| m.get(target_blk).copied())
                    .unwrap_or(0);
                if self.val_type(v) == ValType::I32 {
                    self.enc.i32_const(id);
                } else {
                    self.enc.i64_const(i64::from(id as u32));
                }
                self.store_dst(v);
            }

            Inst::LocalAddr(off) => {
                let fp = self.layout.fp_local.expect("LocalAddr requires fp local");
                let fp_off = self.layout.slot_fp_offset(self.func, *off).ok_or_else(|| {
                    C5Error::internal(alloc::format!(
                        "wasm: LocalAddr({off}) has no frame offset in `{}`",
                        self.func.name
                    ))
                })?;
                self.enc.local_get(fp);
                if fp_off != 0 {
                    self.emit_ptr_const(u64::from(fp_off));
                    self.emit_ptr_add();
                }
                self.emit_convert(self.ptr_ty(), self.val_type(v));
                self.store_dst(v);
            }

            Inst::Copy { value, .. } | Inst::NonZero(value) => {
                let dst_ty = self.val_type(v);
                if self.is_self_move(v, *value, dst_ty) {
                    return Ok(());
                }
                self.emit_val_as(*value, dst_ty);
                self.store_dst(v);
            }

            Inst::Extend { value, kind, .. } => {
                let dst_ty = self.val_type(v);
                if dst_ty == ValType::I32 {
                    if matches!(kind, LoadKind::I32 | LoadKind::U32)
                        && self.is_self_move(v, *value, ValType::I32)
                    {
                        return Ok(());
                    }
                    self.emit_i32(*value);
                    match kind {
                        LoadKind::I8 => self.enc.op(op::I32_EXTEND8_S),
                        LoadKind::I16 => self.enc.op(op::I32_EXTEND16_S),
                        LoadKind::U8 => {
                            self.enc.i32_const(0xFF);
                            self.enc.op(op::I32_AND);
                        }
                        LoadKind::U16 => {
                            self.enc.i32_const(0xFFFF);
                            self.enc.op(op::I32_AND);
                        }
                        _ => {}
                    }
                } else if self.val_type(*value) == ValType::I32
                    && !matches!(self.func.insts[*value as usize], Inst::Imm(_))
                {
                    self.emit_i32(*value);
                    match kind {
                        LoadKind::I8 => {
                            self.enc.op(op::I32_EXTEND8_S);
                            self.enc.op(op::I64_EXTEND_I32_S);
                        }
                        LoadKind::I16 => {
                            self.enc.op(op::I32_EXTEND16_S);
                            self.enc.op(op::I64_EXTEND_I32_S);
                        }
                        LoadKind::I32 => self.enc.op(op::I64_EXTEND_I32_S),
                        LoadKind::U8 => {
                            self.enc.i32_const(0xFF);
                            self.enc.op(op::I32_AND);
                            self.enc.op(op::I64_EXTEND_I32_U);
                        }
                        LoadKind::U16 => {
                            self.enc.i32_const(0xFFFF);
                            self.enc.op(op::I32_AND);
                            self.enc.op(op::I64_EXTEND_I32_U);
                        }
                        _ => self.enc.op(op::I64_EXTEND_I32_U),
                    }
                } else {
                    self.emit_i64(*value);
                    match kind {
                        LoadKind::I8 => self.enc.op(op::I64_EXTEND8_S),
                        LoadKind::I16 => self.enc.op(op::I64_EXTEND16_S),
                        LoadKind::I32 => self.enc.op(op::I64_EXTEND32_S),
                        LoadKind::U8 => {
                            self.enc.i64_const(0xFF);
                            self.enc.op(op::I64_AND);
                        }
                        LoadKind::U16 => {
                            self.enc.i64_const(0xFFFF);
                            self.enc.op(op::I64_AND);
                        }
                        LoadKind::U32 => {
                            self.enc.i64_const(0xFFFF_FFFF);
                            self.enc.op(op::I64_AND);
                        }
                        _ => {}
                    }
                }
                self.store_dst(v);
            }

            Inst::Select { cond, a, b, .. } => {
                let dst_ty = self.val_type(v);
                self.emit_val_as(*a, dst_ty);
                self.emit_val_as(*b, dst_ty);
                let low_word = self.func.cmp32.get(v as usize).copied().unwrap_or(false)
                    || self.layout.ext32[*cond as usize].any()
                    || self.val_type(*cond) == ValType::I32;
                if low_word {
                    self.emit_i32(*cond);
                } else {
                    self.emit_i64(*cond);
                    self.enc.i64_const(0);
                    self.enc.op(op::I64_NE);
                }
                self.enc.select();
                self.store_dst(v);
            }

            Inst::ParamRef { idx, kind } => {
                let pos = *idx as usize;
                let dst_ty = self.val_type(v);
                match self.abi.params.get(pos).copied() {
                    Some(super::super::abi::ParamLowering::Scalar { wasm_idx, ty }) => {
                        self.enc.local_get(wasm_idx);
                        match (ty, dst_ty) {
                            (ValType::I32, ValType::I64) if *kind == LoadKind::I32 => {
                                self.enc.op(op::I64_EXTEND_I32_S);
                            }
                            (ValType::I32, ValType::I32) => match kind {
                                LoadKind::I8 => self.enc.op(op::I32_EXTEND8_S),
                                LoadKind::I16 => self.enc.op(op::I32_EXTEND16_S),
                                LoadKind::U8 => {
                                    self.enc.i32_const(0xFF);
                                    self.enc.op(op::I32_AND);
                                }
                                LoadKind::U16 => {
                                    self.enc.i32_const(0xFFFF);
                                    self.enc.op(op::I32_AND);
                                }
                                _ => {}
                            },
                            _ => {
                                self.emit_convert(ty, dst_ty);
                                if dst_ty == ValType::I64 {
                                    match kind {
                                        LoadKind::I8 => self.enc.op(op::I64_EXTEND8_S),
                                        LoadKind::I16 => self.enc.op(op::I64_EXTEND16_S),
                                        LoadKind::I32 => self.enc.op(op::I64_EXTEND32_S),
                                        _ => {}
                                    }
                                }
                            }
                        }
                    }
                    _ => self.emit_zero(dst_ty),
                }
                self.store_dst(v);
            }

            // Arithmetic / FP / bitops
            Inst::Binop { op: bop, lhs, rhs } => self.emit_binop(v, *bop, *lhs, *rhs)?,
            Inst::BinopI {
                op: bop,
                lhs,
                rhs_imm,
            } => self.emit_binop_imm(v, *bop, *lhs, *rhs_imm)?,
            Inst::Neg(src) => self.emit_neg(v, *src),
            Inst::Fneg(src) => self.emit_fneg(v, *src),
            Inst::MulAdd {
                a,
                b,
                c,
                neg_product,
            } => self.emit_mul_add(v, *a, *b, *c, *neg_product),
            Inst::ShiftOp {
                op: sop,
                lhs,
                rhs,
                shift,
                amount,
            } => self.emit_shift_op(v, *sop, *lhs, *rhs, *shift, *amount),
            Inst::BitField {
                value,
                lsb,
                width,
                signed,
            } => self.emit_bit_field(v, *value, *lsb, *width, *signed),
            Inst::Udiv128 { hi, lo, divisor } => self.emit_udiv128(v, *hi, *lo, *divisor),
            Inst::Bswap { value, width } => self.emit_bswap(v, *value, *width),
            Inst::BitCount {
                op: cop,
                value,
                width,
            } => self.emit_bit_count(v, *cop, *value, *width),
            Inst::FpCast { kind, value } => self.emit_fp_cast(v, *kind, *value),

            // Memory / atomics
            Inst::Load {
                addr,
                disp,
                kind,
                align,
                ..
            } => self.emit_load(v, *addr, *disp, *kind, *align)?,
            Inst::Store {
                addr,
                disp,
                value,
                kind,
                align,
                ..
            } => self.emit_store(v, *addr, *disp, *value, *kind, *align)?,
            Inst::LoadLocal {
                off, disp, kind, ..
            } => self.emit_load_local(v, *off, *disp, *kind)?,
            Inst::StoreLocal {
                off,
                disp,
                value,
                kind,
                ..
            } => self.emit_store_local(v, *off, *disp, *value, *kind)?,
            Inst::LoadIndexed {
                base,
                index,
                index_ext,
                scale,
                disp,
                kind,
                ..
            } => self.emit_load_indexed(v, *base, *index, *index_ext, *scale, *disp, *kind)?,
            Inst::StoreIndexed {
                base,
                index,
                index_ext,
                scale,
                disp,
                value,
                kind,
                ..
            } => {
                self.emit_store_indexed(v, *base, *index, *index_ext, *scale, *disp, *value, *kind)?
            }
            Inst::Mcpy { dst, src, size, .. } => self.emit_mcpy(*dst, *src, *size),
            Inst::Mzero { dst, size, .. } => self.emit_mzero(*dst, *size),
            Inst::AtomicLoad { addr, width, .. } => self.emit_atomic_load(v, *addr, *width),
            Inst::AtomicStore {
                addr, value, width, ..
            } => self.emit_atomic_store(*addr, *value, *width),
            Inst::AtomicRmw {
                op: rop,
                addr,
                value,
                width,
                ..
            } => self.emit_atomic_rmw(v, *rop, *addr, *value, *width)?,
            Inst::AtomicCas {
                addr,
                expected,
                desired,
                width,
                ..
            } => self.emit_atomic_cas(v, *addr, *expected, *desired, *width),
            Inst::AtomicCas16 {
                addr,
                expected,
                desired,
                ..
            } => self.emit_atomic_cas16(v, *addr, *expected, *desired)?,

            // Calls
            Inst::Call { target_pc, call } => {
                let target_pc = *target_pc;
                let call = call.clone();
                self.emit_direct_call(v, target_pc, &call)?;
            }
            Inst::CallIndirect { target, call } => {
                let target = *target;
                let call = call.clone();
                self.emit_indirect_call(v, target, &call)?;
            }
            Inst::CallExt { binding_idx, call } => {
                let binding_idx = *binding_idx;
                let call = call.clone();
                self.emit_ext_call(v, binding_idx, &call)?;
            }

            // Intrinsics
            Inst::Intrinsic { kind, args } => {
                let kind = *kind;
                let args = args.clone();
                self.emit_intrinsic(v, kind, &args)?;
            }

            // An empty template is a barrier for the compiler, which computes the inputs.
            Inst::InlineAsm { asm, .. } => {
                if !asm.template.iter().all(|b| b.is_ascii_whitespace())
                    || asm.operands.iter().any(|operand| operand.is_output)
                {
                    return Err(self.unsupported("non-empty inline assembly"));
                }
            }

            // Unsupported native-only instructions
            Inst::Fma { .. } => return Err(self.unsupported("fused multiply-add")),
            Inst::MaskedStore { .. } => return Err(self.unsupported("masked store")),
            Inst::SegLoad { .. } | Inst::SegStore { .. } => {
                return Err(self.unsupported("segment-override memory access"));
            }
            Inst::ExceptionCode | Inst::ParentLocalAddr { .. } => {
                return Err(self.unsupported("structured exception handling"));
            }
            // 128-bit WebAssembly SIMD
            Inst::VecConst { bits, bytes } => self.emit_vec_const(v, *bits, *bytes)?,
            Inst::VecSplat { value, kind, bytes } => {
                self.emit_vec_splat(v, *value, *kind, *bytes)?
            }
            Inst::VecInsert {
                vec,
                value,
                off,
                kind,
                bytes,
            } => self.emit_vec_insert(v, *vec, *value, *off, *kind, *bytes)?,
            Inst::VecExtract {
                vec,
                off,
                kind,
                bytes,
            } => self.emit_vec_extract(v, *vec, *off, *kind, *bytes)?,
            Inst::VecBinop {
                op: bop,
                lane,
                bytes,
                lhs,
                rhs,
            } => self.emit_vec_binop(v, *bop, *lane, *bytes, *lhs, *rhs)?,
            Inst::SimdVal {
                op: op_id,
                imm,
                args,
            } => {
                let op_id = *op_id;
                let imm = *imm;
                let args = args.clone();
                self.emit_simd_val(v, op_id, imm, &args)?;
            }
            Inst::Simd {
                op: op_id,
                imm,
                args,
            } => {
                let op_id = *op_id;
                let imm = *imm;
                let args = args.clone();
                self.emit_simd_mem(op_id, imm, &args)?;
            }
            Inst::ParamPart { .. }
            | Inst::RetPart { .. }
            | Inst::AggParts { .. }
            | Inst::AsmOut { .. } => {
                return Err(C5Error::internal(
                    "wasm: unexpected register-part instruction reached Wasm emitter",
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn is_self_move(&self, dst: ValueId, src: ValueId, dst_ty: ValType) -> bool {
        if self.stack_target == Some(dst) || self.layout.tree_inline[src as usize] {
            return false;
        }
        if matches!(self.func.insts[src as usize], Inst::Imm(_) | Inst::Undef) {
            return false;
        }
        let dloc = self.layout.val_locals[dst as usize];
        dloc != u32::MAX
            && dloc == self.layout.val_locals[src as usize]
            && self.val_type(src) == dst_ty
    }

    fn emit_code_addr(&mut self, v: ValueId, ent_pc: usize) -> Result<(), C5Error> {
        let dst_ty = self.val_type(v);
        if let Some(&sym_idx) = self.extern_code_map.get(&v) {
            let sym = &self.ctx.program.symbols[sym_idx as usize];
            let name = sym.link_name();
            let sym_ov = self.ctx.reloc.fn_sym_by_name.get(name).copied();
            if let Some(&(wasm_idx, _)) = self.ctx.func_by_name.get(name) {
                self.emit_code_addr_sym(wasm_idx, sym_ov, dst_ty);
                return Ok(());
            }
            if let Some(&(wasm_idx, _)) = self.ctx.import_by_name.get(name) {
                self.emit_code_addr_sym(wasm_idx, sym_ov, dst_ty);
                return Ok(());
            }
            if sym.is_weak {
                self.emit_zero(dst_ty);
                return Ok(());
            }
            return Err(C5Error::hard(
                crate::badc_codegen::diag::Code::UNDEFINED_SYMBOL,
                alloc::format!("undefined reference to `{name}`"),
            ));
        }
        if let Some(wasm_idx) = self.ctx.resolve_code_pc(ent_pc) {
            let sym = self.ctx.code_pc_symbol(ent_pc);
            self.emit_code_addr_sym(wasm_idx, sym, dst_ty);
            return Ok(());
        }
        Err(C5Error::hard(
            crate::badc_codegen::diag::Code::UNDEFINED_SYMBOL,
            alloc::format!("undefined function reference at pc {ent_pc}"),
        ))
    }
}
