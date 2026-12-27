//! Linear memory, local-slot, bulk-memory, and single-threaded atomic lowering.

use super::FuncEmitter;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{AtomicRmwOp, IndexExt, Inst, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::wasm::encode::{BlockType, MemArg, ValType, atomic_op, op};

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    /// Emit `base_addr + disp` as a pointer-width address plus an unsigned `MemArg`
    /// offset (folding non-negative `disp` and single-use `LocalAddr` frame offsets
    /// directly into `memarg.offset`).
    fn emit_addr_and_offset(&mut self, addr: ValueId, disp: i32) -> u32 {
        if self.layout.tree_inline[addr as usize]
            && let Inst::LocalAddr(off) = self.func.insts[addr as usize]
            && let (Some(fp), Some(base_off)) = (
                self.layout.fp_local,
                self.layout.slot_fp_offset(self.func, off),
            )
        {
            let total = i64::from(base_off) + i64::from(disp);
            if (0..=i64::from(u32::MAX)).contains(&total) {
                if self.emit_debug
                    && let Some(&src) = self.func.inst_src.get(addr as usize)
                {
                    self.record_src(src);
                }
                self.enc.local_get(fp);
                return total as u32;
            }
        }
        self.emit_addr(addr);
        if disp >= 0 {
            disp as u32
        } else {
            self.emit_ptr_const(i64::from(disp) as u64);
            self.emit_ptr_add();
            0
        }
    }

    pub(crate) fn emit_load(
        &mut self,
        v: ValueId,
        addr: ValueId,
        disp: i32,
        kind: LoadKind,
        align: u8,
    ) -> Result<(), C5Error> {
        let offset = self.emit_addr_and_offset(addr, disp);
        self.emit_load_from_top(v, kind, u32::from(align), offset)?;
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_store(
        &mut self,
        v: ValueId,
        addr: ValueId,
        disp: i32,
        value: ValueId,
        kind: StoreKind,
        align: u8,
    ) -> Result<(), C5Error> {
        let offset = self.emit_addr_and_offset(addr, disp);
        self.emit_store_to_top(value, kind, u32::from(align), offset)?;
        self.emit_store_result(v, value);
        Ok(())
    }

    fn emit_store_result(&mut self, v: ValueId, value: ValueId) {
        if self.layout.val_locals[v as usize] != u32::MAX {
            let dst_ty = self.val_type(v);
            self.emit_val_as(value, dst_ty);
            self.store_dst(v);
        }
    }

    fn emit_local_slot_addr(&mut self, off: i64, disp: i32, op_name: &str) -> Result<u32, C5Error> {
        let fp = self
            .layout
            .fp_local
            .expect("local slot op requires fp local");
        let base_off = self.layout.slot_fp_offset(self.func, off).ok_or_else(|| {
            C5Error::internal(alloc::format!(
                "wasm: {op_name}({off}) has no frame offset in `{}`",
                self.func.name
            ))
        })?;
        self.enc.local_get(fp);
        let total = i64::from(base_off) + i64::from(disp);
        if total >= 0 && total <= i64::from(u32::MAX) {
            Ok(total as u32)
        } else {
            self.emit_ptr_const(total as u64);
            self.emit_ptr_add();
            Ok(0)
        }
    }

    pub(crate) fn emit_load_local(
        &mut self,
        v: ValueId,
        off: i64,
        disp: i32,
        kind: LoadKind,
    ) -> Result<(), C5Error> {
        if disp == 0
            && let Some((loc, loc_ty)) = self.layout.promoted_param(off)
        {
            self.enc.local_get(loc);
            let dst_ty = self.val_type(v);
            match (loc_ty, dst_ty) {
                (ValType::I32, ValType::I32) => match kind {
                    LoadKind::I8 => self.enc.op(op::I32_EXTEND8_S),
                    LoadKind::U8 => {
                        self.enc.i32_const(0xFF);
                        self.enc.op(op::I32_AND);
                    }
                    LoadKind::I16 => self.enc.op(op::I32_EXTEND16_S),
                    LoadKind::U16 => {
                        self.enc.i32_const(0xFFFF);
                        self.enc.op(op::I32_AND);
                    }
                    _ => {}
                },
                (ValType::I32, ValType::I64) => match kind {
                    LoadKind::I8 => {
                        self.enc.op(op::I32_EXTEND8_S);
                        self.enc.op(op::I64_EXTEND_I32_S);
                    }
                    LoadKind::U8 => {
                        self.enc.i32_const(0xFF);
                        self.enc.op(op::I32_AND);
                        self.enc.op(op::I64_EXTEND_I32_U);
                    }
                    LoadKind::I16 => {
                        self.enc.op(op::I32_EXTEND16_S);
                        self.enc.op(op::I64_EXTEND_I32_S);
                    }
                    LoadKind::U16 => {
                        self.enc.i32_const(0xFFFF);
                        self.enc.op(op::I32_AND);
                        self.enc.op(op::I64_EXTEND_I32_U);
                    }
                    LoadKind::I32 => self.enc.op(op::I64_EXTEND_I32_S),
                    _ => self.enc.op(op::I64_EXTEND_I32_U),
                },
                (ValType::I64, ValType::I32) => {
                    self.enc.op(op::I32_WRAP_I64);
                    match kind {
                        LoadKind::I8 => self.enc.op(op::I32_EXTEND8_S),
                        LoadKind::U8 => {
                            self.enc.i32_const(0xFF);
                            self.enc.op(op::I32_AND);
                        }
                        LoadKind::I16 => self.enc.op(op::I32_EXTEND16_S),
                        LoadKind::U16 => {
                            self.enc.i32_const(0xFFFF);
                            self.enc.op(op::I32_AND);
                        }
                        _ => {}
                    }
                }
                (ValType::I64, ValType::I64) => match kind {
                    LoadKind::I8 => self.enc.op(op::I64_EXTEND8_S),
                    LoadKind::U8 => {
                        self.enc.i64_const(0xFF);
                        self.enc.op(op::I64_AND);
                    }
                    LoadKind::I16 => self.enc.op(op::I64_EXTEND16_S),
                    LoadKind::U16 => {
                        self.enc.i64_const(0xFFFF);
                        self.enc.op(op::I64_AND);
                    }
                    LoadKind::I32 => self.enc.op(op::I64_EXTEND32_S),
                    LoadKind::U32 => {
                        self.enc.i64_const(0xFFFF_FFFF);
                        self.enc.op(op::I64_AND);
                    }
                    _ => {}
                },
                (ValType::F32, ValType::F64) if kind == LoadKind::F32 => {
                    self.enc.op(op::F64_PROMOTE_F32);
                }
                _ => self.emit_convert(loc_ty, dst_ty),
            }
            self.store_dst(v);
            return Ok(());
        }

        let offset = self.emit_local_slot_addr(off, disp, "LoadLocal")?;
        self.emit_load_from_top(v, kind, 0, offset)?;
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_store_local(
        &mut self,
        v: ValueId,
        off: i64,
        disp: i32,
        value: ValueId,
        kind: StoreKind,
    ) -> Result<(), C5Error> {
        if disp == 0
            && let Some((loc, loc_ty)) = self.layout.promoted_param(off)
        {
            self.emit_val_as(value, loc_ty);
            self.enc.local_set(loc);
            self.emit_store_result(v, value);
            return Ok(());
        }

        let offset = self.emit_local_slot_addr(off, disp, "StoreLocal")?;
        self.emit_store_to_top(value, kind, 0, offset)?;
        self.emit_store_result(v, value);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_load_indexed(
        &mut self,
        v: ValueId,
        base: ValueId,
        index: ValueId,
        index_ext: IndexExt,
        scale: u8,
        disp: i32,
        kind: LoadKind,
    ) -> Result<(), C5Error> {
        let offset = self.emit_indexed_addr(base, index, index_ext, scale, disp);
        self.emit_load_from_top(v, kind, 0, offset)?;
        self.store_dst(v);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_store_indexed(
        &mut self,
        v: ValueId,
        base: ValueId,
        index: ValueId,
        index_ext: IndexExt,
        scale: u8,
        disp: i32,
        value: ValueId,
        kind: StoreKind,
    ) -> Result<(), C5Error> {
        let offset = self.emit_indexed_addr(base, index, index_ext, scale, disp);
        self.emit_store_to_top(value, kind, 0, offset)?;
        self.emit_store_result(v, value);
        Ok(())
    }

    fn emit_indexed_addr(
        &mut self,
        base: ValueId,
        index: ValueId,
        index_ext: IndexExt,
        scale: u8,
        disp: i32,
    ) -> u32 {
        self.emit_addr(base);
        if self.ctx.is_wasm64() {
            match index_ext {
                IndexExt::None => self.emit_i64(index),
                IndexExt::Sxtw => {
                    self.emit_i32(index);
                    self.enc.op(op::I64_EXTEND_I32_S);
                }
                IndexExt::Uxtw => {
                    self.emit_i32(index);
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
            }
            if scale > 1 {
                if scale.is_power_of_two() {
                    self.enc.i64_const(i64::from(scale.trailing_zeros()));
                    self.enc.op(op::I64_SHL);
                } else {
                    self.enc.i64_const(i64::from(scale));
                    self.enc.op(op::I64_MUL);
                }
            }
            self.enc.op(op::I64_ADD);
        } else {
            self.emit_i32(index);
            if scale > 1 {
                if scale.is_power_of_two() {
                    self.enc.i32_const(scale.trailing_zeros() as i32);
                    self.enc.op(op::I32_SHL);
                } else {
                    self.enc.i32_const(i32::from(scale));
                    self.enc.op(op::I32_MUL);
                }
            }
            self.enc.op(op::I32_ADD);
        }
        if disp >= 0 {
            disp as u32
        } else {
            self.emit_ptr_const(i64::from(disp) as u64);
            self.emit_ptr_add();
            0
        }
    }

    fn emit_load_from_top(
        &mut self,
        v: ValueId,
        kind: LoadKind,
        align: u32,
        offset: u32,
    ) -> Result<(), C5Error> {
        let want_i32 = self.val_type(v) == ValType::I32;
        match kind {
            LoadKind::I8 if want_i32 => self.enc.i32_load8_s(MemArg::aligned(align, 1, offset)),
            LoadKind::U8 if want_i32 => self.enc.i32_load8_u(MemArg::aligned(align, 1, offset)),
            LoadKind::I16 if want_i32 => self.enc.i32_load16_s(MemArg::aligned(align, 2, offset)),
            LoadKind::U16 if want_i32 => self.enc.i32_load16_u(MemArg::aligned(align, 2, offset)),
            LoadKind::I32 | LoadKind::U32 if want_i32 => {
                self.enc.i32_load(MemArg::aligned(align, 4, offset))
            }
            LoadKind::I8 => self.enc.i64_load8_s(MemArg::aligned(align, 1, offset)),
            LoadKind::U8 => self.enc.i64_load8_u(MemArg::aligned(align, 1, offset)),
            LoadKind::I16 => self.enc.i64_load16_s(MemArg::aligned(align, 2, offset)),
            LoadKind::U16 => self.enc.i64_load16_u(MemArg::aligned(align, 2, offset)),
            LoadKind::I32 => self.enc.i64_load32_s(MemArg::aligned(align, 4, offset)),
            LoadKind::U32 => self.enc.i64_load32_u(MemArg::aligned(align, 4, offset)),
            LoadKind::I64 => self.enc.i64_load(MemArg::aligned(align, 8, offset)),
            LoadKind::F32 => {
                self.enc.f32_load(MemArg::aligned(align, 4, offset));
                if self.val_type(v) == ValType::F64 {
                    self.enc.op(op::F64_PROMOTE_F32);
                }
            }
            LoadKind::F64 => self.enc.f64_load(MemArg::aligned(align, 8, offset)),
            LoadKind::F80 | LoadKind::F128 => {
                return Err(self.unsupported("narrowed F80/F128 scalar load"));
            }
            LoadKind::V128 => self.enc.v128_load(MemArg::aligned(align, 16, offset)),
            LoadKind::V256 | LoadKind::V512 => {
                return Err(self.unsupported("vector load wider than 128 bits"));
            }
            LoadKind::SveVector | LoadKind::SvePredicate => {
                return Err(self.unsupported("SVE load"));
            }
        }
        Ok(())
    }

    fn emit_store_to_top(
        &mut self,
        value: ValueId,
        kind: StoreKind,
        align: u32,
        offset: u32,
    ) -> Result<(), C5Error> {
        let narrow = self.val_type(value) == ValType::I32
            || matches!(self.func.insts[value as usize], Inst::Imm(_) | Inst::Undef);
        match kind {
            StoreKind::I8 if narrow => {
                self.emit_i32(value);
                self.enc.i32_store8(MemArg::aligned(align, 1, offset));
            }
            StoreKind::I16 if narrow => {
                self.emit_i32(value);
                self.enc.i32_store16(MemArg::aligned(align, 2, offset));
            }
            StoreKind::I32 if narrow => {
                self.emit_i32(value);
                self.enc.i32_store(MemArg::aligned(align, 4, offset));
            }
            StoreKind::I8 => {
                self.emit_i64(value);
                self.enc.i64_store8(MemArg::aligned(align, 1, offset));
            }
            StoreKind::I16 => {
                self.emit_i64(value);
                self.enc.i64_store16(MemArg::aligned(align, 2, offset));
            }
            StoreKind::I32 => {
                self.emit_i64(value);
                self.enc.i64_store32(MemArg::aligned(align, 4, offset));
            }
            StoreKind::I64 => {
                self.emit_i64(value);
                self.enc.i64_store(MemArg::aligned(align, 8, offset));
            }
            StoreKind::F32 => {
                self.emit_val_as(value, ValType::F32);
                self.enc.f32_store(MemArg::aligned(align, 4, offset));
            }
            StoreKind::F64 => {
                self.emit_val_as(value, ValType::F64);
                self.enc.f64_store(MemArg::aligned(align, 8, offset));
            }
            StoreKind::F80 | StoreKind::F128 => {
                return Err(self.unsupported("narrowed F80/F128 scalar store"));
            }
            StoreKind::V128 => {
                self.emit_v128(value);
                self.enc.v128_store(MemArg::aligned(align, 16, offset));
            }
            StoreKind::V256 | StoreKind::V512 => {
                return Err(self.unsupported("vector store wider than 128 bits"));
            }
        }
        Ok(())
    }

    pub(crate) fn emit_mcpy(&mut self, dst: ValueId, src: ValueId, size: i64) {
        if size <= 0 {
            return;
        }
        self.emit_addr(dst);
        self.emit_addr(src);
        self.emit_ptr_const(size as u64);
        self.enc.memory_copy();
    }

    pub(crate) fn emit_mzero(&mut self, dst: ValueId, size: i64) {
        if size <= 0 {
            return;
        }
        self.emit_addr(dst);
        self.enc.i32_const(0);
        self.emit_ptr_const(size as u64);
        self.enc.memory_fill();
    }

    // ---- Single-threaded C11 atomics ----

    fn emit_width_load_u(&mut self, width: u8) {
        match width {
            1 => self.enc.i64_load8_u(MemArg::new(0, 0)),
            2 => self.enc.i64_load16_u(MemArg::new(1, 0)),
            4 => self.enc.i64_load32_u(MemArg::new(2, 0)),
            _ => self.enc.i64_load(MemArg::new(3, 0)),
        }
    }

    fn emit_width_store(&mut self, width: u8) {
        match width {
            1 => self.enc.i64_store8(MemArg::new(0, 0)),
            2 => self.enc.i64_store16(MemArg::new(1, 0)),
            4 => self.enc.i64_store32(MemArg::new(2, 0)),
            _ => self.enc.i64_store(MemArg::new(3, 0)),
        }
    }

    fn mask_width_i64(&mut self, width: u8) {
        match width {
            1 => {
                self.enc.i64_const(0xFF);
                self.enc.op(op::I64_AND);
            }
            2 => {
                self.enc.i64_const(0xFFFF);
                self.enc.op(op::I64_AND);
            }
            4 => {
                self.enc.i64_const(0xFFFF_FFFF);
                self.enc.op(op::I64_AND);
            }
            _ => {}
        }
    }

    pub(crate) fn emit_atomic_load(&mut self, v: ValueId, addr: ValueId, width: u8) {
        self.emit_addr(addr);
        if self.ctx.wasm_atomics {
            let want_i32 = self.val_type(v) == ValType::I32 && width <= 4;
            let (slot, align) = atomic_op::slot(want_i32, width);
            self.enc
                .atomic_mem(atomic_op::LOAD_BASE + slot, MemArg::new(align, 0));
            self.store_dst(v);
            return;
        }
        self.emit_width_load_u(width);
        if self.val_type(v) == ValType::I32 {
            self.enc.op(op::I32_WRAP_I64);
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_atomic_store(&mut self, addr: ValueId, value: ValueId, width: u8) {
        self.emit_addr(addr);
        if self.ctx.wasm_atomics {
            let want_i32 = width <= 4
                && (self.val_type(value) == ValType::I32
                    || matches!(self.func.insts[value as usize], Inst::Imm(_) | Inst::Undef));
            if want_i32 {
                self.emit_i32(value);
            } else {
                self.emit_i64(value);
            }
            let (slot, align) = atomic_op::slot(want_i32, width);
            self.enc
                .atomic_mem(atomic_op::STORE_BASE + slot, MemArg::new(align, 0));
            return;
        }
        self.emit_i64(value);
        self.emit_width_store(width);
    }

    pub(crate) fn emit_atomic_rmw(
        &mut self,
        v: ValueId,
        rop: AtomicRmwOp,
        addr: ValueId,
        value: ValueId,
        width: u8,
    ) -> Result<(), C5Error> {
        if self.ctx.wasm_atomics {
            let want_i32 = self.val_type(v) == ValType::I32 && width <= 4;
            let (slot, align) = atomic_op::slot(want_i32, width);
            let base = match rop {
                AtomicRmwOp::Add => atomic_op::RMW_ADD_BASE,
                AtomicRmwOp::Sub => atomic_op::RMW_SUB_BASE,
                AtomicRmwOp::And => atomic_op::RMW_AND_BASE,
                AtomicRmwOp::Or => atomic_op::RMW_OR_BASE,
                AtomicRmwOp::Xor => atomic_op::RMW_XOR_BASE,
                AtomicRmwOp::Xchg => atomic_op::RMW_XCHG_BASE,
                AtomicRmwOp::Smax | AtomicRmwOp::Smin | AtomicRmwOp::Umax | AtomicRmwOp::Umin => {
                    return Err(self.unsupported("atomic extrema require a compare-exchange retry"));
                }
            };
            self.emit_addr(addr);
            if want_i32 {
                self.emit_i32(value);
            } else {
                self.emit_i64(value);
            }
            self.enc.atomic_mem(base + slot, MemArg::new(align, 0));
            self.store_dst(v);
            return Ok(());
        }
        let ptr = if self.ctx.is_wasm64() {
            self.scratch_i64(2)
        } else {
            self.scratch_i32(0)
        };
        let old = self.scratch_i64(0);
        let val = self.scratch_i64(1);
        // Evaluate operands before writing scratch locals.
        self.emit_addr(addr);
        self.emit_i64(value);
        self.enc.local_set(val);
        self.enc.local_tee(ptr);
        self.emit_width_load_u(width);
        self.enc.local_set(old);

        self.enc.local_get(ptr);
        match rop {
            AtomicRmwOp::Smax | AtomicRmwOp::Smin | AtomicRmwOp::Umax | AtomicRmwOp::Umin => {
                return Err(self.unsupported("atomic extrema require a compare-exchange retry"));
            }
            AtomicRmwOp::Xchg => self.enc.local_get(val),
            AtomicRmwOp::Add => {
                self.enc.local_get(old);
                self.enc.local_get(val);
                self.enc.op(op::I64_ADD);
            }
            AtomicRmwOp::Sub => {
                self.enc.local_get(old);
                self.enc.local_get(val);
                self.enc.op(op::I64_SUB);
            }
            AtomicRmwOp::And => {
                self.enc.local_get(old);
                self.enc.local_get(val);
                self.enc.op(op::I64_AND);
            }
            AtomicRmwOp::Or => {
                self.enc.local_get(old);
                self.enc.local_get(val);
                self.enc.op(op::I64_OR);
            }
            AtomicRmwOp::Xor => {
                self.enc.local_get(old);
                self.enc.local_get(val);
                self.enc.op(op::I64_XOR);
            }
        }
        self.emit_width_store(width);

        self.enc.local_get(old);
        if self.val_type(v) == ValType::I32 {
            self.enc.op(op::I32_WRAP_I64);
        }
        self.store_dst(v);
        Ok(())
    }

    pub(crate) fn emit_atomic_cas(
        &mut self,
        v: ValueId,
        addr: ValueId,
        expected: ValueId,
        desired: ValueId,
        width: u8,
    ) {
        if self.ctx.wasm_atomics {
            let want_i32 = self.val_type(v) == ValType::I32 && width <= 4;
            let (slot, align) = atomic_op::slot(want_i32, width);
            self.emit_addr(addr);
            if want_i32 {
                self.emit_i32(expected);
                self.emit_i32(desired);
            } else {
                self.emit_i64(expected);
                self.emit_i64(desired);
            }
            self.enc
                .atomic_mem(atomic_op::RMW_CMPXCHG_BASE + slot, MemArg::new(align, 0));
            self.store_dst(v);
            return;
        }
        let ptr = if self.ctx.is_wasm64() {
            self.scratch_i64(3)
        } else {
            self.scratch_i32(0)
        };
        let old = self.scratch_i64(0);
        let exp = self.scratch_i64(1);
        let des = self.scratch_i64(2);
        // Evaluate all operands before writing scratch locals.
        self.emit_addr(addr);
        self.emit_i64(expected);
        self.emit_i64(desired);
        self.enc.local_set(des);
        self.enc.local_set(exp);
        self.enc.local_tee(ptr);
        self.emit_width_load_u(width);
        self.enc.local_tee(old);

        self.enc.local_get(exp);
        self.mask_width_i64(width);
        self.enc.op(op::I64_EQ);
        self.enc.if_(BlockType::Empty);
        self.enc.local_get(ptr);
        self.enc.local_get(des);
        self.emit_width_store(width);
        self.enc.end();

        self.enc.local_get(old);
        if self.val_type(v) == ValType::I32 {
            self.enc.op(op::I32_WRAP_I64);
        }
        self.store_dst(v);
    }

    pub(crate) fn emit_atomic_cas16(
        &mut self,
        v: ValueId,
        addr: ValueId,
        expected: ValueId,
        desired: ValueId,
    ) -> Result<(), C5Error> {
        if self.ctx.wasm_atomics {
            return Err(self.unsupported("16-byte atomic compare-exchange under -matomics"));
        }
        let (p_addr, p_exp, p_des) = if self.ctx.is_wasm64() {
            (
                self.scratch_i64(2),
                self.scratch_i64(3),
                self.scratch_i64(4),
            )
        } else {
            (
                self.scratch_i32(0),
                self.scratch_i32(1),
                self.scratch_i32(2),
            )
        };
        let cur_lo = self.scratch_i64(0);
        let cur_hi = self.scratch_i64(1);

        // Evaluate all three pointers before writing scratch locals.
        self.emit_addr(addr);
        self.emit_addr(expected);
        self.emit_addr(desired);
        self.enc.local_set(p_des);
        self.enc.local_set(p_exp);
        self.enc.local_set(p_addr);

        self.enc.local_get(p_addr);
        self.enc.i64_load(MemArg::new(3, 0));
        self.enc.local_set(cur_lo);
        self.enc.local_get(p_addr);
        self.enc.i64_load(MemArg::new(3, 8));
        self.enc.local_set(cur_hi);

        self.enc.local_get(cur_lo);
        self.enc.local_get(p_exp);
        self.enc.i64_load(MemArg::new(3, 0));
        self.enc.op(op::I64_EQ);
        self.enc.local_get(cur_hi);
        self.enc.local_get(p_exp);
        self.enc.i64_load(MemArg::new(3, 8));
        self.enc.op(op::I64_EQ);
        self.enc.op(op::I32_AND);

        self.enc.if_(BlockType::Val(ValType::I64));
        self.enc.local_get(p_addr);
        self.enc.local_get(p_des);
        self.enc.i64_load(MemArg::new(3, 0));
        self.enc.i64_store(MemArg::new(3, 0));
        self.enc.local_get(p_addr);
        self.enc.local_get(p_des);
        self.enc.i64_load(MemArg::new(3, 8));
        self.enc.i64_store(MemArg::new(3, 8));
        self.enc.i64_const(1);
        self.enc.else_();
        self.enc.local_get(p_exp);
        self.enc.local_get(cur_lo);
        self.enc.i64_store(MemArg::new(3, 0));
        self.enc.local_get(p_exp);
        self.enc.local_get(cur_hi);
        self.enc.i64_store(MemArg::new(3, 8));
        self.enc.i64_const(0);
        self.enc.end();
        if self.val_type(v) == ValType::I32 {
            self.enc.op(op::I32_WRAP_I64);
        }
        self.store_dst(v);
        Ok(())
    }
}
