//! Per-function HIR -> SSA lowering onto `badc`'s `SsaBuilder`.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{
    ArgWidths, AsmBlock, AsmConstraint, AsmOperand, AsmSeg, BinOp, BitCountOp, BlockId, FpCastKind,
    FpMask, FunctionSsa, InstSrc, LoadKind, StoreKind, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::ssa::float_bits::BinFormat;
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::{ArgAgg, ArgPlacement, plan_param_regs_aggs, return_rides_low_word};

use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::Format;
use crate::zig::ast::{ContainerLayout, PtrSize};
use crate::zig::hir::*;
use crate::zig::sema::comptime_val::{ComptimeVal, int_value, tag_value};
use crate::zig::types::*;

use super::abi::ZigReturnAbi;
use super::float_image;
use super::panic::{PANIC_ARGS, SIGNED_OPERAND, STR_OPERAND};
use super::wide_int::*;

mod atomic;
mod lanes;
mod soft_float;
mod var_args;
use super::{AbiSig, ModuleIrGen, compute_abi_sig, load_kind_for, store_kind_for};
use lanes::BitAt;

#[derive(Debug, Clone, Copy)]
enum IrVal {
    Void,
    Scalar(ValueId),
    Addr(ValueId),
}

struct ControlTarget {
    break_bb: BlockId,
    continue_bb: Option<BlockId>,
    result_slot: Option<(i64, TypeId)>,
}

struct FnIrGen<'a, 'b> {
    m: &'a mut ModuleIrGen<'b>,
    f: &'a HirFn,
    b: SsaBuilder,
    local_slots: Vec<i64>,
    ret_out_slot: Option<i64>,
    incoming: Vec<Option<ValueId>>,
    ret_abi: ZigReturnAbi,
    ret_ty: TypeId,
    targets: BTreeMap<u32, ControlTarget>,
    terminated: bool,
    /// Whether run-time safety checks are emitted here.
    safety: bool,
    /// `callconv(.naked)`: no frame to call the panic handler from.
    naked: bool,
    /// The file the statements being lowered are from.
    file: u32,
    /// The expression being lowered, where a refused check is reported.
    at: crate::zig::span::Span,
    /// An operation's own check is being emitted.
    in_op_check: bool,
}

pub(crate) fn lower_fn(m: &mut ModuleIrGen<'_>, f: &HirFn) -> FunctionSsa {
    let ent_pc = m.fn_ent_pcs[&f.id];
    let abi = m.fn_abis[&f.id].clone();
    let param_tys: Vec<TypeId> = f.params.iter().map(|&(_, t)| t).collect();

    let naked = f.callconv == CallConvKind::Naked;
    let conv = abi.conv;
    let mut b = SsaBuilder::new(ent_pc, abi.params.len(), f.is_varargs);
    b.set_name(f.link_name.clone());
    b.set_param_widths(abi.widths);
    if !abi.extra_widths.is_empty() {
        b.set_extra_param_widths(abi.extra_widths.clone());
    }
    let int_only = f.is_varargs && m.target.abi_for(conv).variadic_int_only;
    for (i, ap) in abi.params.iter().enumerate() {
        if ap.is_fp && !int_only {
            b.mark_param_fp(i);
        }
    }
    if let Some(desc) = abi.ret_abi.agg_desc() {
        let idx = b.intern_agg_desc(desc.clone());
        b.set_ret_agg(idx);
    }
    if abi.ret_abi.is_indirect() {
        let slot = b.alloc_synthetic_local();
        b.set_indirect_result_slot(slot);
    }
    b.set_ret_is_fp(abi.ret_is_fp);
    if let Some(tag) = abi.ret_c5_tag {
        b.set_ret_type_tag(tag, m.target);
    }
    let _ = b.alloca_init(0);

    // Allocate stack slots for all locals (including parameters).
    let mut local_slots = Vec::with_capacity(f.locals.len());
    for loc in &f.locals {
        if m.hir.types.is_zero_sized(loc.ty) {
            local_slots.push(0);
        } else if m.hir.types.is_aggregate(loc.ty) || loc.align.is_some_and(|a| a > 8) {
            // A scalar slot is 8-byte aligned; a stricter `align` needs the over-aligned region.
            let sz = m.hir.types.size_of(loc.ty).max(1) as i64;
            let al = loc
                .align
                .unwrap_or_else(|| m.hir.types.align_of(loc.ty))
                .max(1) as i64;
            local_slots.push(b.alloc_synthetic_struct(sz, al));
        } else {
            local_slots.push(b.alloc_synthetic_local());
        }
    }

    let shift = usize::from(abi.ret_abi.is_out_ptr());
    let ret_out_slot = if abi.ret_abi.is_out_ptr() {
        Some(b.alloc_synthetic_local())
    } else {
        None
    };

    // Map non-zero-sized parameters to ABI positions.
    let mut param_agg_indices: Vec<Option<u32>> = vec![None; abi.params.len()];
    let mut param_local_slots: Vec<i64> = vec![0; abi.params.len()];
    let mut arg_aggs_for_plan: Vec<Option<ArgAgg>> = vec![None; abi.params.len()];
    let mut non_zst_params: Vec<(LocalId, TypeId, usize)> = Vec::new();
    let mut abi_idx = shift;
    for &(lid, pty) in &f.params {
        if m.hir.types.is_zero_sized(pty) {
            continue;
        }
        let pslot = local_slots[lid.0 as usize];
        if let Some(desc) = &abi.param_agg_descs[abi_idx] {
            arg_aggs_for_plan[abi_idx] = Some(ArgAgg::new(desc, m.target.abi_for(abi.conv)));
            param_agg_indices[abi_idx] = Some(b.intern_agg_desc(desc.clone()));
            param_local_slots[abi_idx] = pslot;
        }
        non_zst_params.push((lid, pty, abi_idx));
        abi_idx += 1;
    }
    // A naked function has no frame to home its parameters in.
    if naked {
        non_zst_params.clear();
    } else if param_agg_indices.iter().any(Option::is_some) {
        b.set_param_aggs(param_agg_indices.clone(), param_local_slots);
    }
    let homed = if naked { 0 } else { abi.params.len() };

    let plan = plan_param_regs_aggs(
        abi.params.len(),
        b.param_fp_mask(),
        m.target.abi_for(abi.conv),
        &arg_aggs_for_plan,
        abi.widths,
    );
    let mut incoming: Vec<Option<ValueId>> = Vec::with_capacity(homed);
    for (i, ap) in abi.params.iter().enumerate().take(homed) {
        if param_agg_indices[i].is_some() {
            incoming.push(None);
            continue;
        }
        let val = if f.is_varargs {
            // The variadic prologue has already saved the incoming
            // registers into the parameter slots.
            let v = b.load_local(2 + i as i64, ap.load);
            if ap.is_f32 { b.mark_f32(v) } else { v }
        } else if m.target.is_wasm() {
            let v = b.param_ref(i as u32, ap.load);
            if ap.is_f32 { b.mark_f32(v) } else { v }
        } else {
            match plan.placements.get(i) {
                Some(ArgPlacement::IntReg(_)) => {
                    let rk = match ap.load {
                        k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                        _ => LoadKind::I64,
                    };
                    b.param_ref(i as u32, rk)
                }
                Some(ArgPlacement::FpReg(_)) => {
                    let v = b.param_ref(i as u32, ap.load);
                    if ap.is_f32 { b.mark_f32(v) } else { v }
                }
                _ => {
                    let v = b.load_local(2 + i as i64, ap.load);
                    if ap.is_f32 { b.mark_f32(v) } else { v }
                }
            }
        };
        incoming.push(Some(val));
    }
    if let Some(ro_slot) = ret_out_slot
        && let Some(&Some(val)) = incoming.first()
    {
        b.store_local(ro_slot, val, m.ptr_store_kind());
    }
    for (lid, pty, aidx) in non_zst_params {
        if param_agg_indices[aidx].is_some() {
            continue;
        }
        let val = incoming[aidx].expect("incoming param");
        let slot = local_slots[lid.0 as usize];
        if m.hir.types.is_aggregate(pty) {
            let dst = b.local_addr(slot);
            let sz = m.hir.types.size_of(pty) as i64;
            let al = m.hir.types.align_of(pty).max(1) as u32;
            if sz > 0 {
                b.mcpy(dst, val, sz, al);
            }
        } else if m.hir.types.float_bits(pty) == Some(16) {
            let tmp = b.alloc_synthetic_struct(4, 4);
            let addr = b.local_addr(tmp);
            b.store(addr, val, StoreKind::F32);
            let bits = b.load(addr, LoadKind::U16);
            b.store_local(slot, bits, StoreKind::I16);
        } else {
            b.store_local(slot, val, abi.params[aidx].store);
        }
    }
    let _ = param_tys;

    // Record DWARF local/parameter variable metadata for `-g`.
    let file_idx = f.file.0;
    let line_map = m.line_maps.get(f.file.0 as usize);
    m.dwarf.record_fn_variables(
        &m.hir.types,
        f,
        ent_pc,
        &local_slots,
        file_idx,
        line_map,
        &mut m.variables,
    );

    let safety = m.hir.runtime_safety;
    let mut ir = FnIrGen {
        incoming,
        m,
        f,
        b,
        local_slots,
        ret_out_slot,
        ret_abi: abi.ret_abi,
        ret_ty: f.ret,
        targets: BTreeMap::new(),
        terminated: false,
        safety,
        naked,
        file: f.file.0,
        at: f.span,
        in_op_check: false,
    };

    ir.set_src_from_span(f.span);
    ir.lower_block(&f.body);
    if !ir.terminated {
        ir.emit_default_return();
    }
    ir.b.close_dead_blocks();
    ir.b.place_region_members();
    ir.b.set_end_pc(ent_pc + 1);
    let mut func = ir.b.finish();
    func.is_noinline = f.is_noinline;
    func.is_weak = f.sym.weak;
    func.section = f.sym.section.clone();
    func.is_naked = naked;
    func.conv = conv;
    func
}

impl<'a, 'b> FnIrGen<'a, 'b> {
    fn types(&self) -> &TypeTable {
        &self.m.hir.types
    }

    fn set_src_from_span(&mut self, span: crate::zig::span::Span) {
        if span.start == 0 && span.end == 0 {
            return;
        }
        self.set_src_at(span.start);
    }

    /// Attributes the next instructions to source offset `at`.
    fn set_src_at(&mut self, at: u32) {
        let file = self.file;
        if let Some(lm) = self.m.line_maps.get(file as usize) {
            let lc = lm.line_col(at);
            if lc.line > 0 {
                self.b.set_src(InstSrc {
                    line: lc.line,
                    col: lc.col,
                    file,
                    offset: at,
                });
            }
        }
    }

    fn alloc_temp_slot(&mut self, ty: TypeId) -> i64 {
        let sz = self.types().size_of(ty).max(1) as i64;
        let al = self.types().align_of(ty).max(1) as i64;
        if self.types().is_aggregate(ty) {
            self.b.alloc_synthetic_struct(sz, al)
        } else {
            self.b.alloc_synthetic_local()
        }
    }

    fn alloc_temp_addr(&mut self, ty: TypeId) -> ValueId {
        let slot = self.alloc_temp_slot(ty);
        self.b.local_addr(slot)
    }

    /// The value of the operand `e` of an operation whose operands `later`
    /// are evaluated after it. An operand held in memory is copied unless
    /// evaluating `later` is known to leave memory unchanged.
    fn lower_operand(&mut self, e: &HirExpr, later: &[&HirExpr]) -> IrVal {
        let v = self.lower_expr(e);
        match v {
            IrVal::Addr(_) if !self.terminated && !later.iter().all(|l| self.writes_nothing(l)) => {
                let tmp = self.alloc_temp_addr(e.ty);
                self.copy_val_to_addr(v, tmp, e.ty);
                IrVal::Addr(tmp)
            }
            _ => v,
        }
    }

    /// The values of the operands `es`, evaluated in order.
    fn lower_operands(&mut self, es: &[&HirExpr]) -> Vec<IrVal> {
        (0..es.len())
            .map(|i| self.lower_operand(es[i], &es[i + 1..]))
            .collect()
    }

    /// Whether evaluating `e` writes no memory: a constant, a read of a
    /// variable, of a field or element, or through a pointer that is not
    /// volatile, or arithmetic of those. A safety check counts as writing
    /// nothing: when it fails it does not return, so no operand is read after.
    fn writes_nothing(&self, e: &HirExpr) -> bool {
        use HirExprKind as K;
        match &e.kind {
            K::Void | K::Comptime(_) | K::Undef | K::Null | K::Bool(_) | K::Int(_) => true,
            K::WideInt(_) | K::Float(_) | K::ErrorCode(_) | K::EnumLiteral(_) => true,
            K::ConstData { .. } | K::ConstAggregate { .. } | K::FnAddr(_) => true,
            K::ExternFnAddr(_) | K::Local(_) | K::Global(_) => true,
            K::Deref(p) => {
                let volatile =
                    matches!(self.types().get(p.ty), TypeKind::Pointer(i) if i.is_volatile);
                !volatile && self.writes_nothing(p)
            }
            K::AddrOf(x) | K::SlicePtr(x) | K::SliceLen(x) | K::OptionalIsSome(x) => {
                self.writes_nothing(x)
            }
            K::ErrorUnionOk(x) | K::ErrorUnionErr(x) | K::ErrorUnionCode(x) => {
                self.writes_nothing(x)
            }
            K::ErrorUnionPayload(x) | K::UnionTag(x) => self.writes_nothing(x),
            K::Field { base, .. } | K::PtrByteOffset { base, .. } => self.writes_nothing(base),
            K::OptionalUnwrap { base, .. } | K::UnionPayload { base, .. } => {
                self.writes_nothing(base)
            }
            K::Unary { operand, .. } | K::Cast { operand, .. } => self.writes_nothing(operand),
            K::Index { base: a, index: b }
            | K::Binary { lhs: a, rhs: b, .. }
            | K::OverflowOp { lhs: a, rhs: b, .. } => {
                self.writes_nothing(a) && self.writes_nothing(b)
            }
            _ => false,
        }
    }

    fn copy_val_to_addr(&mut self, val: IrVal, dst_addr: ValueId, ty: TypeId) {
        let sz = self.types().size_of(ty);
        if sz == 0 {
            return;
        }
        let al = self.types().align_of(ty).max(1) as u32;
        match val {
            IrVal::Void => {
                self.b.mzero(dst_addr, sz as i64, al);
            }
            IrVal::Scalar(v) => self.store_scalar(dst_addr, v, ty),
            IrVal::Addr(src) => {
                self.b.mcpy(dst_addr, src, sz as i64, al);
            }
        }
    }

    fn load_val_from_addr(&mut self, addr: ValueId, ty: TypeId) -> IrVal {
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().is_aggregate(ty) {
            return IrVal::Addr(addr);
        }
        let lk = load_kind_for(self.types(), ty);
        let v = self.b.load(addr, lk);
        let v = if self.types().float_bits(ty) == Some(32) {
            self.b.mark_f32(v)
        } else if let Some((signed, bits)) = self.types().int_info(ty) {
            normalize_int(&mut self.b, v, signed, bits)
        } else {
            v
        };
        IrVal::Scalar(v)
    }

    /// The limbs of the integer wider than 64 bits of type `ty` at `addr`,
    /// extended from the type's width as a scalar load is.
    fn load_int_limbs(&mut self, addr: ValueId, ty: TypeId) -> Limbs {
        let n = self.limb_count(ty);
        let v = load_limbs(&mut self.b, addr, n);
        match self.int_bits(ty) {
            Some((signed, bits)) => normalize_limbs(&mut self.b, &v, signed, bits),
            None => v,
        }
    }

    /// The constant `v`, reduced to the integer type `ty` wider than 64 bits,
    /// in a new temporary.
    /// Stores the value `v` of the tag type `ty` at `addr`.
    fn store_tag(&mut self, addr: ValueId, v: &ComptimeVal, ty: TypeId) {
        let n = tag_value(self.types(), ty, v);
        if self.types().wide_int_signed(ty).is_none() {
            let tv = self.b.imm(n.low_u128() as i64);
            self.b.store(addr, tv, store_kind_for(self.types(), ty));
            return;
        }
        let bytes = n.to_le_bytes(8 * self.limb_count(ty));
        let limbs: Limbs = (bytes.chunks(8))
            .map(|c| {
                self.b
                    .imm(i64::from_le_bytes(c.try_into().unwrap_or([0; 8])))
            })
            .collect();
        store_limbs(&mut self.b, addr, &limbs);
    }

    fn store_big_int(&mut self, v: &BigInt, ty: TypeId) -> IrVal {
        let bytes = v.to_le_bytes(8 * self.limb_count(ty));
        let v: Limbs = (bytes.chunks(8))
            .map(|c| {
                self.b
                    .imm(i64::from_le_bytes(c.try_into().unwrap_or([0; 8])))
            })
            .collect();
        self.store_int_limbs(&v, ty)
    }

    /// `v` in `n` limbs: cut, or extended with its sign when `signed`, else
    /// with zeros.
    fn extend_limbs(&mut self, v: &[ValueId], signed: bool, n: usize) -> Limbs {
        let fill = match signed {
            true => self.b.binop_imm(BinOp::Shr, v[v.len() - 1], 63),
            false => self.b.imm(0),
        };
        (0..n).map(|i| v.get(i).copied().unwrap_or(fill)).collect()
    }

    /// The number of 64-bit limbs of an integer type wider than 64 bits.
    fn limb_count(&self, ty: TypeId) -> usize {
        (self.types().size_of(ty) / 8).max(2) as usize
    }

    /// The signedness and width of an integer, or of an enum's backing one.
    fn int_bits(&self, ty: TypeId) -> Option<(bool, u16)> {
        match self.types().get(ty) {
            TypeKind::Enum(e) => self.types().int_info(e.backing_ty),
            _ => self.types().int_info(ty),
        }
    }

    /// Stores the limbs `v` of a value of type `ty`, reduced to its width,
    /// in a new temporary.
    fn store_int_limbs(&mut self, v: &[ValueId], ty: TypeId) -> IrVal {
        let v = match self.int_bits(ty) {
            Some((signed, bits)) => normalize_limbs(&mut self.b, v, signed, bits),
            None => v.to_vec(),
        };
        let dst = self.alloc_temp_addr(ty);
        store_limbs(&mut self.b, dst, &v);
        IrVal::Addr(dst)
    }

    /// Store the scalar `v` of type `ty` at `addr`, an `f80` or `f128` as
    /// its storage image.
    fn store_scalar(&mut self, addr: ValueId, v: ValueId, ty: TypeId) {
        if let Some(bits) = self.types().wide_float_bits(ty) {
            float_image::store(&mut self.b, self.m.target, addr, v, bits);
        } else {
            let sk = store_kind_for(self.types(), ty);
            self.b.store(addr, v, sk);
        }
    }

    fn as_scalar(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        let wide = self.types().wide_float_bits(ty);
        match val {
            IrVal::Scalar(v) => v,
            IrVal::Addr(a) if let Some(bits) = wide => {
                float_image::load(&mut self.b, self.m.target, a, bits)
            }
            IrVal::Addr(a) => match self.load_val_from_addr(a, ty) {
                IrVal::Scalar(v) => v,
                IrVal::Void => self.zero_sized_operand(ty),
                IrVal::Addr(_) => {
                    let name = self.types().type_name(ty);
                    let msg = format!("a value of the type `{name}` taken as one register");
                    self.m.internal_error(self.file, self.at, msg);
                    self.b.imm(0)
                }
            },
            IrVal::Void => self.zero_sized_operand(ty),
        }
    }

    /// The run-time operand of a zero-sized `ty`, 0.
    fn zero_sized_operand(&mut self, ty: TypeId) -> ValueId {
        self.check_run_time_type(ty);
        self.b.imm(0)
    }

    /// Reports a value of `ty` lowered without a run-time representation
    /// when `ty` is comptime-only: the analysis left such a value to run
    /// time.
    fn check_run_time_type(&mut self, ty: TypeId) {
        if self.types().is_comptime_only(ty) {
            let name = self.types().type_name(ty);
            let msg = format!("a value of the comptime-only type `{name}` reached run-time code");
            self.m.internal_error(self.file, self.at, msg);
        }
    }

    /// The operand `v` of type `ty` of an atomic operation or an asm statement
    /// as one register: a packed struct, union or short vector is read from
    /// its storage as the integer its bytes hold.
    fn bits_operand(&mut self, v: IrVal, ty: TypeId) -> ValueId {
        match v {
            IrVal::Addr(a) if self.types().is_aggregate(ty) => {
                let w = self.types().size_of(ty).clamp(1, 8) as u8;
                self.b.load(a, LoadKind::int_of_width(w))
            }
            v => self.as_scalar(v, ty),
        }
    }

    /// Whether the packed struct or union `ty` at `a` and `b` hold equal
    /// bits (`eq`) or differ; the bits past its bit size are not compared.
    fn packed_eq(&mut self, a: ValueId, b: ValueId, ty: TypeId, eq: bool) -> ValueId {
        let (size, bits) = (self.types().size_of(ty), self.types().bit_size_of(ty));
        let mut diff = self.b.imm(0);
        let mut off = 0;
        while off < size {
            let w = [8, 4, 2, 1]
                .into_iter()
                .find(|&w| w <= size - off)
                .unwrap_or(1);
            let lk = LoadKind::int_of_width(w as u8);
            let pa = self.b.binop_imm(BinOp::Add, a, off as i64);
            let pb = self.b.binop_imm(BinOp::Add, b, off as i64);
            let (x, y) = (self.b.load(pa, lk), self.b.load(pb, lk));
            let mut d = self.b.binop(BinOp::Xor, x, y);
            let live = bits.saturating_sub(off * 8);
            if live < w * 8 {
                d = self.b.binop_imm(BinOp::And, d, (1i64 << live) - 1);
            }
            diff = self.b.binop(BinOp::Or, diff, d);
            off += w;
        }
        let cmp = if eq { BinOp::Eq } else { BinOp::Ne };
        self.b.binop_imm(cmp, diff, 0)
    }

    fn as_addr(&mut self, val: IrVal, ty: TypeId) -> ValueId {
        match val {
            IrVal::Addr(a) => a,
            IrVal::Scalar(v) => {
                let a = self.alloc_temp_addr(ty);
                self.store_scalar(a, v, ty);
                a
            }
            IrVal::Void => {
                self.check_run_time_type(ty);
                self.alloc_temp_addr(TypeId::U8)
            }
        }
    }

    fn emit_f64_imm(&mut self, v: f64) -> ValueId {
        let bits = self.b.imm(v.to_bits() as i64);
        self.b.fp_cast(FpCastKind::BitsFp, bits)
    }

    fn emit_f32_imm(&mut self, v: f32) -> ValueId {
        self.b.imm_f32(v.to_bits())
    }

    fn lower_block(&mut self, blk: &HirBlock) -> IrVal {
        let (safety, file) = (self.safety, self.file);
        let v = self.lower_block_scope(blk);
        (self.safety, self.file) = (safety, file);
        v
    }

    fn lower_block_scope(&mut self, blk: &HirBlock) -> IrVal {
        let res_slot = if blk.label.is_some() && !self.types().is_zero_sized(blk.ty) {
            Some((self.alloc_temp_slot(blk.ty), blk.ty))
        } else {
            None
        };
        let end_bb = blk.label.map(|_| self.b.new_block());
        if let (Some(lid), Some(ebb)) = (blk.label, end_bb) {
            self.targets.insert(
                lid,
                ControlTarget {
                    break_bb: ebb,
                    continue_bb: None,
                    result_slot: res_slot,
                },
            );
        }

        for s in &blk.stmts {
            if self.terminated {
                break;
            }
            self.lower_stmt(s);
        }

        let mut res_val = IrVal::Void;
        if !self.terminated
            && let Some(ref re) = blk.result
        {
            res_val = self.lower_expr(re);
            if !self.terminated
                && let Some((slot, rty)) = res_slot
            {
                let dst = self.b.local_addr(slot);
                self.copy_val_to_addr(res_val, dst, rty);
            }
        }

        if let (Some(lid), Some(ebb)) = (blk.label, end_bb) {
            if !self.terminated {
                self.b.jmp(ebb);
            }
            self.targets.remove(&lid);
            self.b.switch_to(ebb);
            self.terminated = false;
            if let Some((slot, rty)) = res_slot {
                let addr = self.b.local_addr(slot);
                return self.load_val_from_addr(addr, rty);
            }
            return IrVal::Void;
        }
        res_val
    }

    fn lower_stmt(&mut self, stmt: &HirStmt) {
        let span = match stmt {
            HirStmt::InitLocal { span, .. } | HirStmt::Assign { span, .. } => *span,
            HirStmt::Expr(e) => e.span,
            HirStmt::SourceFile(f) => {
                // An inlined body starts with the module's safety, as Zig's.
                (self.file, self.safety) = (f.0, self.m.hir.runtime_safety);
                return;
            }
        };
        self.set_src_from_span(span);
        match stmt {
            HirStmt::InitLocal { local, value, .. } => {
                let ty = self.f.locals[local.0 as usize].ty;
                let slot = self.local_slots[local.0 as usize];
                if self.types().is_zero_sized(ty) {
                    if let Some(v) = value {
                        let _ = self.lower_expr(v);
                    }
                    return;
                }
                if let Some(v) = value {
                    if matches!(v.kind, HirExprKind::Undef) && !self.safety {
                        return;
                    }
                    if self.types().is_aggregate(ty) {
                        let dst = self.b.local_addr(slot);
                        self.lower_into(v, dst, ty);
                        return;
                    }
                    let rv = self.lower_expr(v);
                    if self.terminated {
                        return;
                    }
                    let sv = self.as_scalar(rv, ty);
                    let sk = store_kind_for(self.types(), ty);
                    self.b.store_local(slot, sv, sk);
                }
            }
            // As AstGen's `assign`, the place is evaluated before the value.
            HirStmt::Assign { lhs, rhs, .. } => {
                let ty = lhs.ty;
                if self.types().is_zero_sized(ty) {
                    if !matches!(lhs.kind, HirExprKind::Local(_) | HirExprKind::Global(_)) {
                        let _ = self.lower_lvalue(lhs);
                    }
                    if !self.terminated {
                        let _ = self.lower_expr(rhs);
                    }
                    return;
                }
                if let Some((host, bit)) = self.packed_bits(lhs) {
                    let host_addr = self.lower_lvalue(lhs);
                    if self.terminated {
                        return;
                    }
                    let rv = self.lower_expr(rhs);
                    if self.terminated {
                        return;
                    }
                    let sv = self.irval_to_packed_bits(rv, ty);
                    let width = self.types().bit_size_of(ty) as u32;
                    self.store_packed_field(host_addr, host, bit, width, sv);
                    return;
                }
                // Direct local store optimization for scalars:
                if let HirExprKind::Local(lid) = lhs.kind
                    && !self.types().is_aggregate(ty)
                {
                    let rv = self.lower_expr(rhs);
                    if self.terminated {
                        return;
                    }
                    let sv = self.as_scalar(rv, ty);
                    let slot = self.local_slots[lid.0 as usize];
                    let sk = store_kind_for(self.types(), ty);
                    self.b.store_local(slot, sv, sk);
                    return;
                }
                let dst = self.lower_lvalue(lhs);
                if self.terminated {
                    return;
                }
                // An aggregate literal is built in the destination, which its
                // initializers can read, as Zig's assignment result location.
                if matches!(rhs.kind, HirExprKind::Undef) || builds_in_place(rhs) {
                    self.lower_into(rhs, dst, ty);
                    return;
                }
                let rv = self.lower_expr(rhs);
                if self.terminated {
                    return;
                }
                // The value read through a pointer may overlap the destination,
                // which a memory copy does not allow: it is read whole first.
                let rv = match rv {
                    IrVal::Addr(src) if reads_through_pointer(rhs) => {
                        let tmp = self.alloc_temp_addr(ty);
                        self.copy_val_to_addr(IrVal::Addr(src), tmp, ty);
                        IrVal::Addr(tmp)
                    }
                    other => other,
                };
                self.copy_val_to_addr(rv, dst, ty);
            }
            HirStmt::Expr(e) => {
                let _ = self.lower_expr(e);
            }
            HirStmt::SourceFile(_) => {}
        }
    }

    /// The size in bytes of the host integer of the place `expr` and the bit
    /// offset of `expr` in it, when `expr` is a field of a packed struct, a
    /// projection of one, the pointee of a bit pointer, or a lane of packed
    /// lanes at a comptime-known index.
    fn packed_bits(&self, expr: &HirExpr) -> Option<(u64, u32)> {
        let t = self.types();
        match &expr.kind {
            HirExprKind::Index { base, index } => {
                let (w, HirExprKind::Int(k)) = (t.packed_lanes(base.ty)?, &index.kind) else {
                    return None;
                };
                let (host, bit) = (self.packed_bits(base)).unwrap_or((t.size_of(base.ty), 0));
                Some((host, bit + u32::try_from(*k).ok()? * w))
            }
            HirExprKind::Field { base, field_idx } => match t.get(base.ty) {
                TypeKind::Struct(s) if s.layout == ContainerLayout::Packed => {
                    let f = s.fields.get(*field_idx).filter(|f| !f.is_comptime)?;
                    let (host, bit) =
                        (self.packed_bits(base)).unwrap_or((t.bit_size_of(base.ty).div_ceil(8), 0));
                    Some((host, bit + f.bit_offset))
                }
                _ => None,
            },
            HirExprKind::UnionPayload { base, .. } | HirExprKind::OptionalUnwrap { base, .. } => {
                self.packed_bits(base)
            }
            HirExprKind::Deref(inner) => match t.get(inner.ty) {
                TypeKind::Pointer(p) => {
                    (p.packed).map(|b| (u64::from(b.host_size), u32::from(b.bit_offset)))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The host address and size, the run-time bit and the width of a lane
    /// of packed lanes read at an index known only at run time, which it
    /// checks.
    fn packed_lane_place(&mut self, expr: &HirExpr) -> Option<(ValueId, u64, BitAt, u32)> {
        let HirExprKind::Index { base, index } = &expr.kind else {
            return None;
        };
        let w = self.types().packed_lanes(base.ty)?;
        let (host, bit) = (self.packed_bits(base)).unwrap_or((self.types().size_of(base.ty), 0));
        let len = match self.types().get(base.ty) {
            TypeKind::Vector(v) => v.len,
            _ => 0,
        };
        let host_addr = self.lower_lvalue(base);
        let iv = self.lower_expr(index);
        let idx = self.as_scalar(iv, index.ty);
        if self.safety {
            let len = self.b.imm(i64::from(len));
            self.check_index(idx, len, false);
        }
        let at = self.b.binop_imm(BinOp::Mul, idx, i64::from(w));
        let at = self.bit_plus(BitAt::Dyn(at), bit);
        Some((host_addr, host, at, w))
    }

    /// Bits `[bit, bit + width)` of the host integer of `host` bytes at
    /// `host_addr`, in the low bits of a 64-bit value; `width` is at most 64.
    /// A host wider than 8 bytes is read by its 64-bit words.
    fn extract_bits(&mut self, host_addr: ValueId, host: u64, bit: BitAt, width: u32) -> ValueId {
        let bit = match bit {
            BitAt::Const(b) => b,
            BitAt::Dyn(v) => return self.extract_bits_dyn(host_addr, host, v),
        };
        let (addr, lk, off) = match host {
            0..=8 => (host_addr, host_load_kind(host).0, bit),
            _ => (self.word_addr(host_addr, bit), LoadKind::I64, bit % 64),
        };
        let raw = self.b.load(addr, lk);
        let lo = match off {
            0 => raw,
            _ => self.b.binop_imm(BinOp::Shru, raw, i64::from(off)),
        };
        if host <= 8 || off + width <= 64 {
            return lo;
        }
        let next = self.b.binop_imm(BinOp::Add, addr, 8);
        let hi = self.b.load(next, LoadKind::I64);
        let hi = self.b.binop_imm(BinOp::Shl, hi, i64::from(64 - off));
        self.b.binop(BinOp::Or, lo, hi)
    }

    /// Replaces bits `[bit, bit + width)` of the host integer of `host` bytes
    /// at `host_addr` with the low bits of `val`; `width` is at most 64.
    fn insert_bits(&mut self, host_addr: ValueId, host: u64, bit: u32, width: u32, val: ValueId) {
        let (lk, sk) = host_load_kind(host);
        if host <= 8 {
            return self.insert_word_bits(host_addr, lk, sk, bit, width, val);
        }
        let (addr, off) = (self.word_addr(host_addr, bit), bit % 64);
        let low = width.min(64 - off);
        self.insert_word_bits(addr, lk, sk, off, low, val);
        if low < width {
            let next = self.b.binop_imm(BinOp::Add, addr, 8);
            let rest = self.b.binop_imm(BinOp::Shru, val, i64::from(low));
            self.insert_word_bits(next, lk, sk, 0, width - low, rest);
        }
    }

    fn insert_word_bits(
        &mut self,
        addr: ValueId,
        lk: LoadKind,
        sk: StoreKind,
        off: u32,
        width: u32,
        val: ValueId,
    ) {
        let cur = self.b.load(addr, lk);
        let mask = u64::MAX >> (64 - width);
        let cleared = self.b.binop_imm(BinOp::And, cur, !(mask << off) as i64);
        let masked = self.b.binop_imm(BinOp::And, val, mask as i64);
        let shifted = match off {
            0 => masked,
            _ => self.b.binop_imm(BinOp::Shl, masked, i64::from(off)),
        };
        let combined = self.b.binop(BinOp::Or, cleared, shifted);
        self.b.store(addr, combined, sk);
    }

    /// The address of the 64-bit word of a host that holds bit `bit`.
    fn word_addr(&mut self, host_addr: ValueId, bit: u32) -> ValueId {
        match bit / 64 {
            0 => host_addr,
            w => self.b.binop_imm(BinOp::Add, host_addr, i64::from(w) * 8),
        }
    }

    /// Stores the field value `val`, from `irval_to_packed_bits`, in bits
    /// `[bit, bit + width)` of the host integer of `host` bytes at `host_addr`.
    fn store_packed_field(
        &mut self,
        host_addr: ValueId,
        host: u64,
        bit: u32,
        width: u32,
        val: ValueId,
    ) {
        if width == 0 || host == 0 {
            return;
        }
        if width <= 64 {
            return self.insert_bits(host_addr, host, bit, width, val);
        }
        for k in 0..width.div_ceil(64) {
            let src = self.b.binop_imm(BinOp::Add, val, i64::from(k) * 8);
            let word = self.b.load(src, LoadKind::I64);
            let w = (width - 64 * k).min(64);
            self.insert_bits(host_addr, host, bit + 64 * k, w, word);
        }
    }

    /// The bits of `v` of type `ty`, or its address when `ty` is wider than 64 bits.
    fn irval_to_packed_bits(&mut self, v: IrVal, ty: TypeId) -> ValueId {
        if self.types().is_aggregate(ty) {
            let addr = self.as_addr(v, ty);
            let size = self.types().size_of(ty);
            if size > 8 {
                return addr;
            }
            return self.b.load(addr, host_load_kind(size).0);
        }
        match self.types().float_bits(ty) {
            Some(32) => {
                let sv = self.as_scalar(v, ty);
                self.emit_f32_to_u32_bits(sv)
            }
            Some(64) => {
                let sv = self.as_scalar(v, ty);
                let slot = self.b.alloc_synthetic_struct(8, 8);
                let addr = self.b.local_addr(slot);
                self.b.store(addr, sv, StoreKind::F64);
                self.b.load(addr, LoadKind::I64)
            }
            _ => self.as_scalar(v, ty),
        }
    }

    /// The field of type `field_ty` in bits `[bit, bit + width)` of the host
    /// integer of `host` bytes at `host_addr`.
    fn load_packed_field(
        &mut self,
        host_addr: ValueId,
        host: u64,
        bit: BitAt,
        width: u32,
        field_ty: TypeId,
    ) -> IrVal {
        if width == 0 || host == 0 {
            return if self.types().is_aggregate(field_ty) {
                IrVal::Addr(self.alloc_temp_addr(field_ty))
            } else {
                IrVal::Scalar(self.b.imm(0))
            };
        }
        let signed = (self.types().int_info(field_ty)).is_some_and(|(s, _)| s);
        let size = self.types().size_of(field_ty);
        if size > 8 {
            let dst = self.alloc_temp_addr(field_ty);
            for k in 0..size.div_ceil(8) as u32 {
                let w = width.saturating_sub(64 * k).min(64);
                let word = match w {
                    0 => self.b.imm(0),
                    _ => {
                        let at = self.bit_plus(bit, 64 * k);
                        self.extract_bits(host_addr, host, at, w)
                    }
                };
                let word = normalize_int(&mut self.b, word, signed, w as u16);
                let at = self.b.binop_imm(BinOp::Add, dst, i64::from(k) * 8);
                self.b.store(at, word, StoreKind::I64);
            }
            return IrVal::Addr(dst);
        }
        let shifted = self.extract_bits(host_addr, host, bit, width);
        let v = normalize_int(&mut self.b, shifted, signed, width as u16);
        if self.types().is_aggregate(field_ty) {
            let dst = self.alloc_temp_addr(field_ty);
            self.b.store(dst, v, host_load_kind(size).1);
            return IrVal::Addr(dst);
        }
        match self.types().float_bits(field_ty) {
            Some(32) => IrVal::Scalar(self.emit_u32_bits_to_f32(v)),
            Some(64) => {
                let slot = self.b.alloc_synthetic_struct(8, 8);
                let addr = self.b.local_addr(slot);
                self.b.store(addr, v, StoreKind::I64);
                IrVal::Scalar(self.b.load(addr, LoadKind::F64))
            }
            _ => IrVal::Scalar(v),
        }
    }

    fn lower_lvalue(&mut self, expr: &HirExpr) -> ValueId {
        let outer = core::mem::replace(&mut self.at, expr.span);
        let v = self.lower_place(expr);
        self.at = outer;
        v
    }

    fn lower_place(&mut self, expr: &HirExpr) -> ValueId {
        match &expr.kind {
            HirExprKind::Local(lid) => {
                let mut slot = self.local_slots[lid.0 as usize];
                if slot == 0 {
                    // A zero-size local's address still takes its alignment.
                    let loc = &self.f.locals[lid.0 as usize];
                    let al = loc.align.unwrap_or_else(|| self.types().align_of(loc.ty));
                    slot = match al > 8 {
                        true => self.b.alloc_synthetic_struct(1, al as i64),
                        false => self.b.alloc_synthetic_local(),
                    };
                    self.local_slots[lid.0 as usize] = slot;
                }
                self.b.local_addr(slot)
            }
            HirExprKind::Global(gid) => {
                let i = gid.0 as usize;
                let g = &self.m.hir.globals[i];
                if g.is_extern {
                    let sym = self.m.global_sym_indices[i].unwrap_or(0);
                    if g.is_threadlocal {
                        self.b.tls_addr_extern(sym)
                    } else {
                        self.b.imm_data_extern(sym)
                    }
                } else {
                    let off = self.m.global_offsets[i].unwrap_or(0);
                    if self.m.global_is_tls[i] {
                        self.b.tls_addr(off)
                    } else {
                        self.b.imm_data(off)
                    }
                }
            }
            HirExprKind::Deref(inner) => {
                let v = self.lower_expr(inner);
                self.as_scalar(v, inner.ty)
            }
            HirExprKind::SlicePtr(base) => self.lower_lvalue(base),
            HirExprKind::SliceLen(base) => {
                let base_addr = self.lower_lvalue(base);
                self.b
                    .binop_imm(BinOp::Add, base_addr, self.m.ptr_size() as i64)
            }
            // A packed place is addressed by its host integer.
            HirExprKind::Field { base, .. }
            | HirExprKind::UnionPayload { base, .. }
            | HirExprKind::OptionalUnwrap { base, .. }
            | HirExprKind::Index { base, .. }
                if self.packed_bits(expr).is_some() =>
            {
                self.lower_lvalue(base)
            }
            HirExprKind::Field { base, field_idx } => {
                let base_addr = self.lower_lvalue(base);
                let foff = match self.types().get(base.ty) {
                    TypeKind::Struct(s) => s.fields[*field_idx].offset as i64,
                    _ => 0,
                };
                if foff == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, foff)
                }
            }
            HirExprKind::Index { base, index } => {
                let iv = self.lower_expr(index);
                let idx = self.as_scalar(iv, index.ty);
                // The length an index is checked against, and whether a
                // sentinel follows it.
                let mut bound = None;
                let (ptr, elem_ty) = match self.types().get(base.ty).clone() {
                    TypeKind::Array(a) => {
                        bound = Some((Err(a.len), a.sentinel.is_some()));
                        (self.lower_lvalue(base), a.child)
                    }
                    TypeKind::Vector(v) => {
                        bound = Some((Err(u64::from(v.len)), false));
                        (self.lower_lvalue(base), v.child)
                    }
                    TypeKind::Pointer(p) => match p.size {
                        PtrSize::Slice => {
                            let ptr_lk = self.m.ptr_load_kind();
                            let saddr = self.lower_lvalue(base);
                            let ptr = self.b.load(saddr, ptr_lk);
                            if self.safety {
                                let at =
                                    self.b
                                        .binop_imm(BinOp::Add, saddr, self.m.ptr_size() as i64);
                                let len = self.b.load(at, ptr_lk);
                                bound = Some((Ok(len), p.sentinel.is_some()));
                            }
                            (ptr, p.child)
                        }
                        PtrSize::One => {
                            let pv = self.lower_expr(base);
                            let ptr = self.as_scalar(pv, base.ty);
                            let child = match self.types().get(p.child).clone() {
                                TypeKind::Array(a) => {
                                    bound = Some((Err(a.len), a.sentinel.is_some()));
                                    a.child
                                }
                                _ => p.child,
                            };
                            (ptr, child)
                        }
                        PtrSize::Many | PtrSize::C => {
                            let pv = self.lower_expr(base);
                            let ptr = self.as_scalar(pv, base.ty);
                            (ptr, p.child)
                        }
                    },
                    _ => (self.lower_lvalue(base), TypeId::U8),
                };
                if let Some((len, sentinel)) = bound.filter(|_| self.safety) {
                    let len = len.unwrap_or_else(|n| self.b.imm(n as i64));
                    self.check_index(idx, len, sentinel);
                }
                let esz = self.types().size_of(elem_ty) as i64;
                if esz == 0 {
                    return ptr;
                }
                let off = if esz == 1 {
                    idx
                } else {
                    self.b.binop_imm(BinOp::Mul, idx, esz)
                };
                self.b.binop(BinOp::Add, ptr, off)
            }
            HirExprKind::UnionPayload {
                base,
                field_idx,
                checked,
            } => {
                let base_addr = self.lower_lvalue(base);
                if *checked && self.safety {
                    self.check_union_field(base_addr, base.ty, *field_idx);
                }
                let poff = match self.types().get(base.ty) {
                    TypeKind::Union(u) => u.payload_offset as i64,
                    _ => 0,
                };
                if poff == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, poff)
                }
            }
            HirExprKind::OptionalUnwrap { base, checked } => {
                let addr = self.lower_lvalue(base);
                if *checked && self.safety {
                    self.check_non_null(IrVal::Addr(addr), base.ty);
                }
                addr
            }
            HirExprKind::ErrorUnionPayload(inner) => {
                let base_addr = self.lower_lvalue(inner);
                let poff = self.types().error_union_payload_offset(expr.ty) as i64;
                if poff == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, poff)
                }
            }
            _ => {
                let v = self.lower_expr(expr);
                self.as_addr(v, expr.ty)
            }
        }
    }

    fn lower_expr(&mut self, expr: &HirExpr) -> IrVal {
        match self.lower_expr_value(expr) {
            IrVal::Scalar(v) if self.types().wide_float_bits(expr.ty).is_some() => {
                IrVal::Addr(self.as_addr(IrVal::Scalar(v), expr.ty))
            }
            v => v,
        }
    }

    fn lower_expr_value(&mut self, expr: &HirExpr) -> IrVal {
        let outer = core::mem::replace(&mut self.at, expr.span);
        let v = self.lower_expr_kind(expr);
        self.at = outer;
        v
    }

    fn lower_expr_kind(&mut self, expr: &HirExpr) -> IrVal {
        self.set_src_from_span(expr.span);
        let ty = expr.ty;
        if let Some((host, bit)) = self.packed_bits(expr)
            && !self.types().is_zero_sized(ty)
        {
            let host_addr = self.lower_lvalue(expr);
            if self.terminated {
                return IrVal::Void;
            }
            let width = self.types().bit_size_of(ty) as u32;
            return self.load_packed_field(host_addr, host, BitAt::Const(bit), width, ty);
        }
        if let Some((host_addr, host, at, width)) = self.packed_lane_place(expr) {
            if self.terminated {
                return IrVal::Void;
            }
            return self.load_packed_field(host_addr, host, at, width, ty);
        }
        match &expr.kind {
            HirExprKind::Void | HirExprKind::Comptime(_) | HirExprKind::EnumLiteral(_) => {
                IrVal::Void
            }
            HirExprKind::Undef => {
                if self.types().is_zero_sized(ty) {
                    IrVal::Void
                } else if self.safety {
                    // The safe modes store and return `undefined` as 0xaa
                    // bytes, as Zig's `store_safe` and `ret_safe`.
                    let addr = self.alloc_temp_addr(ty);
                    self.fill_undefined(addr, self.types().size_of(ty));
                    match self.types().is_aggregate(ty) {
                        true => IrVal::Addr(addr),
                        false => self.load_val_from_addr(addr, ty),
                    }
                } else if self.types().is_aggregate(ty) {
                    IrVal::Addr(self.alloc_temp_addr(ty))
                } else {
                    IrVal::Scalar(self.b.imm(0))
                }
            }
            HirExprKind::Null => {
                if self.types().is_aggregate(ty) {
                    let a = self.alloc_temp_addr(ty);
                    let sz = self.types().size_of(ty) as i64;
                    let al = self.types().align_of(ty).max(1) as u32;
                    self.b.mzero(a, sz, al);
                    IrVal::Addr(a)
                } else {
                    IrVal::Scalar(self.b.imm(0))
                }
            }
            HirExprKind::Bool(v) => IrVal::Scalar(self.b.imm(i64::from(*v))),
            HirExprKind::Int(v) => {
                if self.types().wide_int_signed(ty).is_some() {
                    let n = self.limb_count(ty);
                    let v = const_limbs(&mut self.b, *v, n);
                    self.store_int_limbs(&v, ty)
                } else {
                    let val = if let Some((signed, bits)) = self.types().int_info(ty) {
                        crate::zig::sema::comptime_val::wrap_int(*v, signed, bits) as i64
                    } else {
                        *v as i64
                    };
                    IrVal::Scalar(self.b.imm(val))
                }
            }
            HirExprKind::WideInt(v) => self.store_big_int(v, ty),
            HirExprKind::Float(v) => match self.types().float_bits(ty) {
                Some(16) => IrVal::Scalar(self.b.imm(v.image(Format::F16) as i64)),
                Some(80 | 128) => self.soft_float_const(*v, ty),
                Some(32) => IrVal::Scalar(self.b.imm_f32(v.image(Format::F32) as u32)),
                _ => IrVal::Scalar(self.emit_f64_imm(v.to_f64())),
            },
            HirExprKind::ErrorCode(code) => IrVal::Scalar(self.b.imm(i64::from(*code))),
            HirExprKind::ConstData {
                bytes,
                align,
                relocs,
            } => {
                let off = self.m.alloc_const_blob(bytes, *align, relocs);
                IrVal::Scalar(self.b.imm_data(off))
            }
            HirExprKind::ConstAggregate {
                bytes,
                align,
                relocs,
            } => {
                let off = self.m.alloc_const_blob(bytes, *align, relocs);
                let src = self.b.imm_data(off);
                if self.types().is_aggregate(ty) {
                    let dst = self.alloc_temp_addr(ty);
                    let sz = self.types().size_of(ty) as i64;
                    let al = self.types().align_of(ty).max(1) as u32;
                    if sz > 0 {
                        self.b.mcpy(dst, src, sz, al);
                    }
                    IrVal::Addr(dst)
                } else {
                    self.load_val_from_addr(src, ty)
                }
            }
            HirExprKind::FnAddr(fid) => {
                let pc = self.m.fn_ent_pcs[fid];
                IrVal::Scalar(self.b.imm_code(pc))
            }
            HirExprKind::ExternFnAddr(eid) => {
                if let Some(&bidx) = self.m.extern_fn_bindings.get(eid) {
                    IrVal::Scalar(self.b.imm_ext_code(bidx))
                } else if let Some(&pc) = self.m.extern_fn_pcs.get(eid) {
                    IrVal::Scalar(self.b.imm_code(pc))
                } else {
                    IrVal::Scalar(self.b.imm(0))
                }
            }
            HirExprKind::Local(lid) => {
                if self.types().is_zero_sized(ty) {
                    return IrVal::Void;
                }
                let slot = self.local_slots[lid.0 as usize];
                if self.types().is_aggregate(ty) {
                    IrVal::Addr(self.b.local_addr(slot))
                } else {
                    let lk = load_kind_for(self.types(), ty);
                    let v = self.b.load_local(slot, lk);
                    let v = if self.types().float_bits(ty) == Some(32) {
                        self.b.mark_f32(v)
                    } else if let Some((signed, bits)) = self.types().int_info(ty) {
                        normalize_int(&mut self.b, v, signed, bits)
                    } else {
                        v
                    };
                    IrVal::Scalar(v)
                }
            }
            HirExprKind::Global(_) => {
                if self.types().is_zero_sized(ty) {
                    return IrVal::Void;
                }
                let addr = self.lower_lvalue(expr);
                self.load_val_from_addr(addr, ty)
            }
            HirExprKind::AddrOf(inner) => {
                let a = self.lower_lvalue(inner);
                IrVal::Scalar(a)
            }
            HirExprKind::Deref(inner) => {
                let pv = self.lower_expr(inner);
                if self.terminated {
                    return IrVal::Void;
                }
                let ptr = self.as_scalar(pv, inner.ty);
                self.load_val_from_addr(ptr, ty)
            }
            HirExprKind::Field { base, field_idx } => self.lower_field(base, *field_idx, ty),
            HirExprKind::PtrByteOffset { base, byte_offset } => {
                let bv = self.lower_expr(base);
                let ptr = self.as_scalar(bv, base.ty);
                if *byte_offset == 0 {
                    IrVal::Scalar(ptr)
                } else {
                    IrVal::Scalar(self.b.binop_imm(BinOp::Add, ptr, *byte_offset))
                }
            }
            // An element of a zero-bit type still evaluates and checks its
            // base and index.
            HirExprKind::Index { .. } => {
                let addr = self.lower_lvalue(expr);
                if self.terminated {
                    return IrVal::Void;
                }
                self.load_val_from_addr(addr, ty)
            }
            HirExprKind::SliceInit { ptr, len } => {
                let pv = self.lower_expr(ptr);
                let lv = self.lower_expr(len);
                let p = self.as_scalar(pv, ptr.ty);
                let l = self.as_scalar(lv, len.ty);
                let dst = self.alloc_temp_addr(ty);
                let ptr_sk = self.m.ptr_store_kind();
                self.b.store(dst, p, ptr_sk);
                let len_addr = self.b.binop_imm(BinOp::Add, dst, self.m.ptr_size() as i64);
                self.b.store(len_addr, l, ptr_sk);
                IrVal::Addr(dst)
            }
            HirExprKind::SlicePtr(inner) => {
                let sv = self.lower_expr(inner);
                let saddr = self.as_addr(sv, inner.ty);
                IrVal::Scalar(self.b.load(saddr, self.m.ptr_load_kind()))
            }
            HirExprKind::SliceLen(inner) => {
                let sv = self.lower_expr(inner);
                let saddr = self.as_addr(sv, inner.ty);
                let laddr = self
                    .b
                    .binop_imm(BinOp::Add, saddr, self.m.ptr_size() as i64);
                IrVal::Scalar(self.b.load(laddr, self.m.ptr_load_kind()))
            }
            HirExprKind::OptionalWrap(inner) => {
                let iv = self.lower_expr(inner);
                if self.terminated {
                    return IrVal::Void;
                }
                let child = match self.types().get(ty) {
                    TypeKind::Optional(c) => *c,
                    _ => inner.ty,
                };
                if self.types().optional_null_is_zero(child) {
                    iv
                } else {
                    let dst = self.alloc_temp_addr(ty);
                    self.copy_val_to_addr(iv, dst, child);
                    let foff = self.types().optional_flag_offset(child) as i64;
                    let faddr = self.b.binop_imm(BinOp::Add, dst, foff);
                    let one = self.b.imm(1);
                    self.b.store(faddr, one, StoreKind::I8);
                    IrVal::Addr(dst)
                }
            }
            HirExprKind::OptionalIsSome(inner) => {
                let ov = self.lower_expr(inner);
                IrVal::Scalar(self.optional_is_some(ov, inner.ty))
            }
            HirExprKind::OptionalUnwrap {
                base: inner,
                checked,
            } => {
                let ov = self.lower_expr(inner);
                if *checked && self.safety {
                    self.check_non_null(ov, inner.ty);
                }
                let child = ty;
                if !self.types().is_aggregate(inner.ty) {
                    IrVal::Scalar(self.as_scalar(ov, inner.ty))
                } else {
                    let addr = self.as_addr(ov, inner.ty);
                    self.load_val_from_addr(addr, child)
                }
            }
            HirExprKind::ErrorUnionOk(inner) => {
                let pv = self.lower_expr(inner);
                if self.terminated {
                    return IrVal::Void;
                }
                let payload = match self.types().get(ty) {
                    TypeKind::ErrorUnion { payload, .. } => *payload,
                    _ => inner.ty,
                };
                if self.types().is_zero_sized(payload) {
                    IrVal::Scalar(self.b.imm(0))
                } else {
                    let dst = self.alloc_temp_addr(ty);
                    let z = self.b.imm(0);
                    self.b.store(dst, z, StoreKind::I16);
                    let poff = self.types().error_union_payload_offset(payload) as i64;
                    let paddr = self.b.binop_imm(BinOp::Add, dst, poff);
                    self.copy_val_to_addr(pv, paddr, payload);
                    IrVal::Addr(dst)
                }
            }
            HirExprKind::ErrorUnionErr(inner) => {
                let ev = self.lower_expr(inner);
                let code = self.as_scalar(ev, inner.ty);
                let payload = match self.types().get(ty) {
                    TypeKind::ErrorUnion { payload, .. } => *payload,
                    _ => TypeId::VOID,
                };
                if self.types().is_zero_sized(payload) {
                    IrVal::Scalar(code)
                } else {
                    let dst = self.alloc_temp_addr(ty);
                    let sz = self.types().size_of(ty) as i64;
                    let al = self.types().align_of(ty).max(1) as u32;
                    self.b.mzero(dst, sz, al);
                    self.b.store(dst, code, StoreKind::I16);
                    IrVal::Addr(dst)
                }
            }
            HirExprKind::ErrorUnionCode(inner) => {
                let euv = self.lower_expr(inner);
                let payload = match self.types().get(inner.ty) {
                    TypeKind::ErrorUnion { payload, .. } => *payload,
                    _ => TypeId::VOID,
                };
                if self.types().is_zero_sized(payload) {
                    IrVal::Scalar(self.as_scalar(euv, inner.ty))
                } else {
                    let addr = self.as_addr(euv, inner.ty);
                    IrVal::Scalar(self.b.load(addr, LoadKind::U16))
                }
            }
            HirExprKind::ErrorUnionPayload(inner) => {
                let euv = self.lower_expr(inner);
                if self.types().is_zero_sized(ty) {
                    return IrVal::Void;
                }
                let addr = self.as_addr(euv, inner.ty);
                let poff = self.types().error_union_payload_offset(ty) as i64;
                let paddr = self.b.binop_imm(BinOp::Add, addr, poff);
                self.load_val_from_addr(paddr, ty)
            }
            HirExprKind::UnionInit { field_idx, payload } => {
                self.lower_union_init(*field_idx, payload.as_deref(), ty)
            }
            HirExprKind::UnionTag(inner) => {
                let uv = self.lower_expr(inner);
                let addr = self.as_addr(uv, inner.ty);
                if let TypeKind::Union(u) = self.types().get(inner.ty).clone()
                    && let Some(tag_ty) = u.tag_ty
                {
                    let taddr = if u.tag_offset == 0 {
                        addr
                    } else {
                        self.b.binop_imm(BinOp::Add, addr, u.tag_offset as i64)
                    };
                    return self.load_val_from_addr(taddr, tag_ty);
                }
                IrVal::Scalar(self.b.imm(0))
            }
            HirExprKind::UnionPayload {
                base,
                field_idx,
                checked,
            } => {
                let check = *checked && self.safety;
                if self.types().is_zero_sized(ty) && !check {
                    let _ = self.lower_expr(base);
                    return IrVal::Void;
                }
                let uv = self.lower_expr(base);
                let addr = self.as_addr(uv, base.ty);
                if check {
                    self.check_union_field(addr, base.ty, *field_idx);
                    if self.types().is_zero_sized(ty) {
                        return IrVal::Void;
                    }
                }
                let poff = match self.types().get(base.ty) {
                    TypeKind::Union(u) => u.payload_offset as i64,
                    _ => 0,
                };
                let paddr = if poff == 0 {
                    addr
                } else {
                    self.b.binop_imm(BinOp::Add, addr, poff)
                };
                self.load_val_from_addr(paddr, ty)
            }
            HirExprKind::StructInit(fields) => self.lower_struct_init(fields, ty),
            HirExprKind::ArrayInit { elems, sentinel } => {
                self.lower_array_init(elems, sentinel.as_deref(), ty)
            }
            HirExprKind::VectorInit(elems) => self.lower_array_init(elems, None, ty),
            HirExprKind::Splat {
                elem: val_expr,
                sentinel,
            } => {
                let v = self.lower_expr(val_expr);
                if let TypeKind::Vector(vi) = self.types().get(ty).clone() {
                    let dst = self.alloc_vector_temp(ty);
                    for i in 0..vi.len {
                        self.store_lane(dst, ty, i, v);
                    }
                    return IrVal::Addr(dst);
                }
                let dst = self.alloc_temp_addr(ty);
                self.splat_at(v, dst, ty, sentinel.as_deref());
                IrVal::Addr(dst)
            }
            HirExprKind::Shuffle { a, b: vb, mask } => self.lower_shuffle(a, vb, mask, ty),
            HirExprKind::Select { pred, a, b: vb } => self.lower_select(pred, a, vb, ty),
            HirExprKind::Reduce { op, val } => self.lower_reduce(*op, val),
            HirExprKind::Unary { op, operand } => self.lower_unary(*op, operand, ty),
            HirExprKind::Binary { op, lhs, rhs } => self.lower_binary(*op, lhs, rhs, ty),
            HirExprKind::Cast { kind, operand } => self.lower_cast(*kind, operand, ty),
            HirExprKind::OverflowOp { op, lhs, rhs } => self.lower_overflow_op(*op, lhs, rhs, ty),
            HirExprKind::Builtin { op, args } => self.lower_builtin(*op, args, ty),
            HirExprKind::VaStart => self.lower_va_list(None, ty),
            HirExprKind::VaCopy(ap) => self.lower_va_list(Some(ap), ty),
            HirExprKind::VaArg(ap) => self.lower_va_arg(ap, ty),
            HirExprKind::VaEnd(ap) => {
                let v = self.lower_expr(ap);
                let ptr = self.as_scalar(v, ap.ty);
                self.b.intrinsic(Intrinsic::VaEnd as i64, vec![ptr]);
                IrVal::Void
            }
            HirExprKind::AtomicLoad { ptr } => self.lower_atomic_load(ptr, ty),
            HirExprKind::AtomicStore { ptr, val } => self.lower_atomic_store(ptr, val),
            HirExprKind::AtomicRmw { op, ptr, val } => self.lower_atomic_rmw(*op, ptr, val, ty),
            HirExprKind::Cmpxchg {
                ptr,
                expected,
                desired,
            } => self.lower_cmpxchg(ptr, expected, desired, ty),
            &HirExprKind::Call {
                must_tail,
                callee,
                ref args,
                at,
            } => {
                let v = self.lower_direct_call(callee, args, ty, at, must_tail);
                self.end_noreturn_call(v, ty, false)
            }
            &HirExprKind::CallExtern {
                must_tail,
                callee,
                ref args,
                at,
            } => {
                let v = self.lower_extern_call(callee, args, ty, at, must_tail);
                self.end_noreturn_call(v, ty, false)
            }
            HirExprKind::CallIndirect {
                must_tail,
                callee,
                args,
                fn_ty,
                at,
            } => {
                let v = self.lower_indirect_call(callee, args, (*fn_ty, ty), *at, *must_tail);
                self.end_noreturn_call(v, ty, true)
            }
            HirExprKind::Block(blk) => self.lower_block(blk),
            HirExprKind::If {
                cond,
                then_expr,
                else_expr,
            } => self.lower_if(cond, then_expr, else_expr.as_deref(), ty),
            HirExprKind::While {
                label,
                cond,
                cont,
                body,
                else_expr,
            } => self.lower_while(
                *label,
                cond,
                cont.as_deref(),
                body,
                else_expr.as_deref(),
                ty,
            ),
            HirExprKind::Switch {
                label,
                cond,
                cases,
                else_expr,
            } => self.lower_switch(*label, cond, cases, else_expr.as_deref(), ty),
            HirExprKind::Return(val_opt) => {
                self.lower_return(val_opt.as_deref());
                IrVal::Void
            }
            HirExprKind::Break { label, value } => {
                let target_info = self.targets.get(label).map(|t| (t.break_bb, t.result_slot));
                if let Some((bb, rslot)) = target_info {
                    if let (Some(ve), Some((slot, rty))) = (value, rslot) {
                        let v = self.lower_expr(ve);
                        if !self.terminated {
                            let dst = self.b.local_addr(slot);
                            self.copy_val_to_addr(v, dst, rty);
                        }
                    } else if let Some(ve) = value {
                        let _ = self.lower_expr(ve);
                    }
                    if !self.terminated {
                        self.b.jmp(bb);
                        self.terminated = true;
                    }
                }
                IrVal::Void
            }
            HirExprKind::Continue { label } => {
                if let Some(cbb) = self.targets.get(label).and_then(|t| t.continue_bb) {
                    self.b.jmp(cbb);
                    self.terminated = true;
                }
                IrVal::Void
            }
            HirExprKind::Asm {
                template,
                outputs,
                inputs,
                clobbers,
                ret_output,
                volatile,
            } => self.lower_asm(template, outputs, inputs, clobbers, *ret_output, *volatile),
            HirExprKind::Unreachable => self.lower_failed_check(PanicFn::ReachedUnreachable),
            HirExprKind::FailedCheck(kind) => self.lower_failed_check(*kind),
            HirExprKind::NakedEnd => {
                match self.safety {
                    true => self.trap(),
                    false => self.b.unreachable(),
                }
                self.terminated = true;
                IrVal::Void
            }
        }
    }

    fn lower_failed_check(&mut self, kind: PanicFn) -> IrVal {
        match self.safety {
            true => self.raise(kind),
            false => self.b.unreachable(),
        }
        self.terminated = true;
        IrVal::Void
    }

    fn lower_field(&mut self, base: &HirExpr, field_idx: usize, ty: TypeId) -> IrVal {
        if self.types().is_zero_sized(ty) {
            let _ = self.lower_expr(base);
            return IrVal::Void;
        }
        if let TypeKind::Struct(s) = self.types().get(base.ty).clone() {
            let foff = s.fields[field_idx].offset as i64;
            let bval = self.lower_expr(base);
            if self.terminated {
                return IrVal::Void;
            }
            let baddr = self.as_addr(bval, base.ty);
            let faddr = if foff == 0 {
                baddr
            } else {
                self.b.binop_imm(BinOp::Add, baddr, foff)
            };
            return self.load_val_from_addr(faddr, ty);
        }
        IrVal::Void
    }

    fn lower_union_init(
        &mut self,
        field_idx: usize,
        payload: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let dst = self.alloc_temp_addr(ty);
        let sz = self.types().size_of(ty) as i64;
        let al = self.types().align_of(ty).max(1) as u32;
        if sz > 0 {
            self.b.mzero(dst, sz, al);
        }
        if let TypeKind::Union(u) = self.types().get(ty).clone() {
            let f = &u.fields[field_idx];
            if let Some(tag_ty) = u.runtime_tag() {
                let taddr = if u.tag_offset == 0 {
                    dst
                } else {
                    self.b.binop_imm(BinOp::Add, dst, u.tag_offset as i64)
                };
                self.store_tag(taddr, f.tag(), tag_ty);
            }
            if let Some(pe) = payload {
                let pv = self.lower_expr(pe);
                let paddr = if u.payload_offset == 0 {
                    dst
                } else {
                    self.b.binop_imm(BinOp::Add, dst, u.payload_offset as i64)
                };
                self.copy_val_to_addr(pv, paddr, f.ty);
            }
        }
        IrVal::Addr(dst)
    }

    fn lower_struct_init(&mut self, fields: &[(usize, HirExpr)], ty: TypeId) -> IrVal {
        if self.types().is_zero_sized(ty) {
            for (_, fe) in fields {
                let _ = self.lower_expr(fe);
            }
            return IrVal::Void;
        }
        let dst = self.alloc_temp_addr(ty);
        self.struct_init_at(fields, ty, dst);
        match self.terminated {
            true => IrVal::Void,
            false => IrVal::Addr(dst),
        }
    }

    /// Builds the struct literal of type `ty` at `dst`.
    fn struct_init_at(&mut self, fields: &[(usize, HirExpr)], ty: TypeId, dst: ValueId) {
        let TypeKind::Struct(sinfo) = self.types().get(ty).clone() else {
            return;
        };
        for (fidx, fe) in fields {
            let f = &sinfo.fields[*fidx];
            if f.is_comptime || self.types().is_zero_sized(f.ty) {
                continue;
            }
            if sinfo.layout == ContainerLayout::Packed {
                let fv = self.lower_expr(fe);
                if self.terminated {
                    return;
                }
                let sv = self.irval_to_packed_bits(fv, f.ty);
                self.store_packed_field(dst, sinfo.size, f.bit_offset, f.bit_width, sv);
                continue;
            }
            let faddr = match f.offset {
                0 => dst,
                off => self.b.binop_imm(BinOp::Add, dst, off as i64),
            };
            self.lower_into(fe, faddr, f.ty);
            if self.terminated {
                return;
            }
        }
    }

    /// Lowers `expr` into the `ty` object at `dst`, as Zig's result
    /// locations: an aggregate `undefined` and struct, array and splat
    /// literals are built in place, another value is lowered and copied.
    fn lower_into(&mut self, expr: &HirExpr, dst: ValueId, ty: TypeId) {
        let t = self.types();
        let in_place = expr.ty == ty && t.is_aggregate(ty) && !t.is_zero_sized(ty);
        let array = matches!(t.get(ty), TypeKind::Array(_));
        match &expr.kind {
            HirExprKind::Undef if in_place => {
                if self.safety {
                    self.fill_undefined(dst, self.types().size_of(ty));
                }
            }
            HirExprKind::StructInit(fields) if in_place => self.struct_init_at(fields, ty, dst),
            HirExprKind::ArrayInit { elems, sentinel } if in_place && array => {
                self.array_init_at(elems, sentinel.as_deref(), ty, dst);
            }
            HirExprKind::Splat { elem: e, sentinel } if in_place && array => {
                let v = self.lower_expr(e);
                if !self.terminated {
                    self.splat_at(v, dst, ty, sentinel.as_deref());
                }
            }
            // As Zig's `opt_eu_base_ptr_init`, the optional is non-null and the
            // error union holds a payload before a literal is built in it.
            HirExprKind::OptionalWrap(inner)
                if in_place
                    && builds_in_place(inner)
                    && !self.types().optional_null_is_zero(inner.ty) =>
            {
                let foff = self.types().optional_flag_offset(inner.ty) as i64;
                let faddr = self.b.binop_imm(BinOp::Add, dst, foff);
                let one = self.b.imm(1);
                self.b.store(faddr, one, StoreKind::I8);
                self.lower_into(inner, dst, inner.ty);
            }
            HirExprKind::ErrorUnionOk(inner) if in_place && builds_in_place(inner) => {
                let z = self.b.imm(0);
                self.b.store(dst, z, StoreKind::I16);
                let poff = self.types().error_union_payload_offset(inner.ty) as i64;
                let paddr = self.b.binop_imm(BinOp::Add, dst, poff);
                self.lower_into(inner, paddr, inner.ty);
            }
            _ => {
                let v = self.lower_expr(expr);
                if !self.terminated {
                    self.copy_val_to_addr(v, dst, ty);
                }
            }
        }
    }

    /// Stores the element value `v` to every element of the array of type
    /// `ty` at `dst`.
    fn splat_at(&mut self, v: IrVal, dst: ValueId, ty: TypeId, sentinel: Option<&HirExpr>) {
        let TypeKind::Array(a) = self.types().get(ty).clone() else {
            return;
        };
        let esz = self.types().size_of(a.child) as i64;
        if a.len as i64 * esz > 64 {
            let count = self.b.imm(a.len as i64);
            self.fill_elems(dst, count, v, a.child);
        } else {
            for i in 0..a.len as i64 {
                let eaddr = match i {
                    0 => dst,
                    _ => self.b.binop_imm(BinOp::Add, dst, i * esz),
                };
                self.copy_val_to_addr(v, eaddr, a.child);
            }
        }
        if let Some(end) = sentinel {
            let at = self.b.binop_imm(BinOp::Add, dst, a.len as i64 * esz);
            self.lower_into(end, at, a.child);
        }
    }

    fn lower_array_init(
        &mut self,
        elems: &[HirExpr],
        sentinel: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        let dst = self.alloc_temp_addr(ty);
        if let TypeKind::Vector(_) = self.types().get(ty) {
            let sz = self.types().size_of(ty) as i64;
            let al = self.types().align_of(ty).max(1) as u32;
            self.b.mzero(dst, sz, al);
            for (i, e) in elems.iter().enumerate() {
                let ev = self.lower_expr(e);
                if self.terminated {
                    return IrVal::Void;
                }
                self.store_lane(dst, ty, i as u32, ev);
            }
            return IrVal::Addr(dst);
        }
        self.array_init_at(elems, sentinel, ty, dst);
        match self.terminated {
            true => IrVal::Void,
            false => IrVal::Addr(dst),
        }
    }

    /// Builds the array literal of type `ty` at `dst`, its sentinel after
    /// the elements.
    fn array_init_at(
        &mut self,
        elems: &[HirExpr],
        sentinel: Option<&HirExpr>,
        ty: TypeId,
        dst: ValueId,
    ) {
        let TypeKind::Array(a) = self.types().get(ty).clone() else {
            return;
        };
        let esz = self.types().size_of(a.child) as i64;
        for (i, e) in elems.iter().chain(sentinel).enumerate() {
            let eaddr = match i {
                0 => dst,
                _ => self.b.binop_imm(BinOp::Add, dst, i as i64 * esz),
            };
            self.lower_into(e, eaddr, a.child);
            if self.terminated {
                return;
            }
        }
    }

    fn lower_shuffle(&mut self, a: &HirExpr, vb: &HirExpr, mask: &[i32], ty: TypeId) -> IrVal {
        let va = self.lower_operand(a, &[vb]);
        let a_addr = self.as_addr(va, a.ty);
        let vb_val = if matches!(vb.kind, HirExprKind::Undef) {
            a_addr
        } else {
            let vv = self.lower_expr(vb);
            self.as_addr(vv, vb.ty)
        };
        let dst = self.alloc_vector_temp(ty);
        let b_ty = if matches!(vb.kind, HirExprKind::Undef) {
            a.ty
        } else {
            vb.ty
        };
        for (i, &m) in mask.iter().enumerate() {
            let ev = match m >= 0 {
                true => self.load_lane(a_addr, a.ty, m as u32),
                false => self.load_lane(vb_val, b_ty, !m as u32),
            };
            self.store_lane(dst, ty, i as u32, ev);
        }
        IrVal::Addr(dst)
    }

    fn lower_select(&mut self, pred: &HirExpr, a: &HirExpr, vb: &HirExpr, ty: TypeId) -> IrVal {
        let v = self.lower_operands(&[pred, a, vb]);
        let (vp, va, vb_v) = (v[0], v[1], v[2]);
        let p_addr = self.as_addr(vp, pred.ty);
        let a_addr = self.as_addr(va, a.ty);
        let b_addr = self.as_addr(vb_v, vb.ty);
        let dst = self.alloc_vector_temp(ty);
        let vlen = match self.types().get(ty) {
            TypeKind::Vector(v) => v.len,
            _ => return IrVal::Addr(dst),
        };
        for i in 0..vlen {
            let cv = self.load_lane(p_addr, pred.ty, i);
            let cond = self.as_scalar(cv, TypeId::BOOL);
            let bb_t = self.b.new_block();
            let bb_f = self.b.new_block();
            let bb_m = self.b.new_block();
            self.b.branch_nonzero(cond, bb_t, bb_f);
            for (bb, src, src_ty) in [(bb_t, a_addr, a.ty), (bb_f, b_addr, vb.ty)] {
                self.b.switch_to(bb);
                let ev = self.load_lane(src, src_ty, i);
                self.store_lane(dst, ty, i, ev);
                self.b.jmp(bb_m);
            }
            self.b.switch_to(bb_m);
        }
        IrVal::Addr(dst)
    }

    fn lower_reduce(&mut self, op: HirReduceOp, val: &HirExpr) -> IrVal {
        let vv = self.lower_expr(val);
        let vaddr = self.as_addr(vv, val.ty);
        let (vlen, elem_ty) = match self.types().get(val.ty) {
            TypeKind::Vector(v) => (v.len, v.child),
            _ => return IrVal::Scalar(self.b.imm(0)),
        };
        if self.is_soft_float(elem_ty) {
            return self.soft_reduce(op, vaddr, val.ty, vlen);
        }
        let mut acc = self.load_lane(vaddr, val.ty, 0);
        for i in 1..vlen {
            let cur = self.load_lane(vaddr, val.ty, i);
            acc = self.reduce_val(op, elem_ty, acc, cur);
        }
        match acc {
            IrVal::Scalar(v) if vlen > 1 => IrVal::Scalar(self.wrap_reduced(op, elem_ty, v)),
            _ => acc,
        }
    }

    /// One step `acc op cur` of a reduction of lanes of type `elem`. Lanes
    /// wider than 64 bits wrap at each step.
    fn reduce_val(&mut self, op: HirReduceOp, elem: TypeId, acc: IrVal, cur: IrVal) -> IrVal {
        if self.types().wide_int_signed(elem).is_some() {
            let args = [(acc, elem), (cur, elem)];
            let bop = match op {
                HirReduceOp::Min => return self.builtin_val(HirBuiltinOp::Min, &args, elem),
                HirReduceOp::Max => return self.builtin_val(HirBuiltinOp::Max, &args, elem),
                HirReduceOp::Add => HirBinOp::AddWrap,
                HirReduceOp::Mul => HirBinOp::MulWrap,
                HirReduceOp::And => HirBinOp::BitAnd,
                HirReduceOp::Or => HirBinOp::BitOr,
                HirReduceOp::Xor => HirBinOp::BitXor,
            };
            return self.binary_val(bop, acc, elem, cur, elem, elem);
        }
        let (a, c) = (self.as_scalar(acc, elem), self.as_scalar(cur, elem));
        IrVal::Scalar(self.emit_scalar_reduce(op, elem, a, c))
    }

    /// A sum or product of integer lanes wraps at the lane width. The low bits
    /// of the fold do not depend on the bits above the lane, so it wraps once.
    fn wrap_reduced(&mut self, op: HirReduceOp, elem: TypeId, acc: ValueId) -> ValueId {
        match self.types().int_info(elem) {
            Some((signed, bits)) if matches!(op, HirReduceOp::Add | HirReduceOp::Mul) => {
                normalize_int(&mut self.b, acc, signed, bits)
            }
            _ => acc,
        }
    }

    fn emit_scalar_reduce(
        &mut self,
        op: HirReduceOp,
        elem_ty: TypeId,
        acc: ValueId,
        cur: ValueId,
    ) -> ValueId {
        if self.types().is_float(elem_ty) {
            let fbits = self.types().float_bits(elem_ty).unwrap_or(64);
            let is_f16 = fbits == 16;
            let is_f32 = fbits == 32 || is_f16;
            let a = if is_f16 {
                self.emit_f16_to_f32(acc)
            } else {
                acc
            };
            let c = if is_f16 {
                self.emit_f16_to_f32(cur)
            } else {
                cur
            };
            let op_ty = if is_f16 { TypeId::F32 } else { elem_ty };
            let res = match op {
                HirReduceOp::Add => self.b.binop(BinOp::Fadd, a, c),
                HirReduceOp::Mul => self.b.binop(BinOp::Fmul, a, c),
                HirReduceOp::Min | HirReduceOp::Max => {
                    let cmp = self.float_min_max_takes(op == HirReduceOp::Min, c, a);
                    self.emit_select_scalar(cmp, c, a, op_ty)
                }
                _ => a,
            };
            let r = if is_f32 { self.b.mark_f32(res) } else { res };
            if is_f16 { self.emit_f32_to_f16(r) } else { r }
        } else {
            let signed = self.types().int_info(elem_ty).is_some_and(|(s, _)| s);
            match op {
                HirReduceOp::Add => self.b.binop(BinOp::Add, acc, cur),
                HirReduceOp::Mul => self.b.binop(BinOp::Mul, acc, cur),
                HirReduceOp::And => self.b.binop(BinOp::And, acc, cur),
                HirReduceOp::Or => self.b.binop(BinOp::Or, acc, cur),
                HirReduceOp::Xor => self.b.binop(BinOp::Xor, acc, cur),
                HirReduceOp::Min => {
                    let cmp = self
                        .b
                        .binop(if signed { BinOp::Lt } else { BinOp::Ult }, cur, acc);
                    self.emit_select_scalar(cmp, cur, acc, elem_ty)
                }
                HirReduceOp::Max => {
                    let cmp = self
                        .b
                        .binop(if signed { BinOp::Gt } else { BinOp::Ugt }, cur, acc);
                    self.emit_select_scalar(cmp, cur, acc, elem_ty)
                }
            }
        }
    }

    /// Whether float `@min`/`@max` replace `acc` by `cur`: when `cur` orders
    /// before (after) it, or when `acc` is NaN, which IEEE 754 `minNum` and
    /// `maxNum` ignore.
    fn float_min_max_takes(&mut self, want_min: bool, cur: ValueId, acc: ValueId) -> ValueId {
        let ord = (self.b).binop(if want_min { BinOp::Flt } else { BinOp::Fgt }, cur, acc);
        let nan = self.b.binop(BinOp::Fne, acc, acc);
        self.b.binop(BinOp::Or, ord, nan)
    }

    fn emit_select_scalar(
        &mut self,
        cond: ValueId,
        a: ValueId,
        b_val: ValueId,
        ty: TypeId,
    ) -> ValueId {
        let slot = self.b.alloc_synthetic_local();
        // An `f80` or `f128` scalar is held as an `f64`.
        let (sk, lk) = match self.types().wide_float_bits(ty) {
            Some(_) => (StoreKind::F64, LoadKind::F64),
            None => (
                store_kind_for(self.types(), ty),
                load_kind_for(self.types(), ty),
            ),
        };
        let bb_t = self.b.new_block();
        let bb_f = self.b.new_block();
        let bb_m = self.b.new_block();
        self.b.branch_nonzero(cond, bb_t, bb_f);
        self.b.switch_to(bb_t);
        self.b.store_local(slot, a, sk);
        self.b.jmp(bb_m);
        self.b.switch_to(bb_f);
        self.b.store_local(slot, b_val, sk);
        self.b.jmp(bb_m);
        self.b.switch_to(bb_m);
        let r = self.b.load_local(slot, lk);
        if self.types().float_bits(ty) == Some(32) {
            self.b.mark_f32(r)
        } else {
            r
        }
    }

    fn lower_unary(&mut self, op: HirUnaryOp, operand: &HirExpr, ty: TypeId) -> IrVal {
        let ov = self.lower_expr(operand);
        if self.terminated {
            return IrVal::Void;
        }
        self.unary_val(op, ov, operand.ty, ty)
    }

    /// `op ov` for the operand's value `ov` of type `oty`, giving a value of
    /// type `ty`.
    fn unary_val(&mut self, op: HirUnaryOp, ov: IrVal, oty: TypeId, ty: TypeId) -> IrVal {
        // Vector unary op
        if let TypeKind::Vector(vi) = self.types().get(ty).clone() {
            let src = self.as_addr(ov, oty);
            let dst = self.alloc_vector_temp(ty);
            let o_child = self.lane_ty(oty);
            for i in 0..vi.len {
                let ev = self.load_lane(src, oty, i);
                let rv = self.unary_val(op, ev, o_child, vi.child);
                self.store_lane(dst, ty, i, rv);
            }
            return IrVal::Addr(dst);
        }
        // 128-bit integer unary op
        if self.types().wide_int_signed(ty).is_some() {
            let src = self.as_addr(ov, oty);
            let a = self.load_int_limbs(src, oty);
            let res = match op {
                HirUnaryOp::Neg if self.safety => {
                    let zero = const_limbs(&mut self.b, 0, a.len());
                    self.wide_overflow_arith(HirOverflowOp::Sub, &zero, &a, ty, false)
                }
                HirUnaryOp::Neg | HirUnaryOp::NegWrap => neg_limbs(&mut self.b, &a),
                HirUnaryOp::BitNot => {
                    let ones = const_limbs(&mut self.b, -1, a.len());
                    bitwise_limbs(&mut self.b, BinOp::Xor, &a, &ones)
                }
                _ => a,
            };
            return self.store_int_limbs(&res, ty);
        }
        if self.is_soft_float(ty) && matches!(op, HirUnaryOp::Neg | HirUnaryOp::NegWrap) {
            return self.soft_sign(ov, ty, false);
        }
        let sv = self.as_scalar(ov, oty);
        IrVal::Scalar(self.emit_scalar_unary(op, sv, ty))
    }

    fn emit_scalar_unary(&mut self, op: HirUnaryOp, sv: ValueId, ty: TypeId) -> ValueId {
        match op {
            HirUnaryOp::Not => self.b.binop_imm(BinOp::Eq, sv, 0),
            HirUnaryOp::Neg | HirUnaryOp::NegWrap => {
                if self.types().is_float(ty) {
                    if self.types().float_bits(ty) == Some(16) {
                        return self.b.binop_imm(BinOp::Xor, sv, 0x8000);
                    }
                    let r = self.b.fneg(sv);
                    if self.types().float_bits(ty) == Some(32) {
                        self.b.mark_f32(r)
                    } else {
                        r
                    }
                } else if let Some((signed, bits)) = self.types().int_info(ty) {
                    if op == HirUnaryOp::Neg && self.safety {
                        let zero = self.b.imm(0);
                        let ov_op = HirOverflowOp::Sub;
                        let (res, ov) =
                            self.lower_int_overflow_scalar(ov_op, zero, sv, signed, bits);
                        self.op_check(|this| this.check_or_panic(ov, PanicFn::IntegerOverflow));
                        return res;
                    }
                    let r = self.b.neg(sv);
                    normalize_int(&mut self.b, r, signed, bits)
                } else {
                    self.b.neg(sv)
                }
            }
            HirUnaryOp::BitNot if ty == TypeId::BOOL => self.b.binop_imm(BinOp::Xor, sv, 1),
            HirUnaryOp::BitNot => {
                let r = self.b.binop_imm(BinOp::Xor, sv, -1);
                if let Some((signed, bits)) = self.types().int_info(ty) {
                    normalize_int(&mut self.b, r, signed, bits)
                } else {
                    r
                }
            }
        }
    }

    fn lower_binary(&mut self, op: HirBinOp, lhs: &HirExpr, rhs: &HirExpr, ty: TypeId) -> IrVal {
        // Short-circuit boolean `and` / `or`.
        if matches!(op, HirBinOp::LogAnd | HirBinOp::LogOr) {
            let slot = self.b.alloc_synthetic_local();
            let lv = self.lower_expr(lhs);
            if self.terminated {
                return IrVal::Void;
            }
            let lc = self.as_scalar(lv, lhs.ty);
            let bb_rhs = self.b.new_block();
            let bb_short = self.b.new_block();
            let bb_done = self.b.new_block();
            if op == HirBinOp::LogAnd {
                self.b.branch_nonzero(lc, bb_rhs, bb_short);
            } else {
                self.b.branch_nonzero(lc, bb_short, bb_rhs);
            }
            self.b.switch_to(bb_short);
            let short_v = self.b.imm(if op == HirBinOp::LogOr { 1 } else { 0 });
            self.b.store_local(slot, short_v, StoreKind::I8);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_rhs);
            let rv = self.lower_expr(rhs);
            if !self.terminated {
                let rc = self.as_scalar(rv, rhs.ty);
                let rb = self.b.binop_imm(BinOp::Ne, rc, 0);
                self.b.store_local(slot, rb, StoreKind::I8);
                self.b.jmp(bb_done);
            }
            self.b.switch_to(bb_done);
            self.terminated = false;
            return IrVal::Scalar(self.b.load_local(slot, LoadKind::U8));
        }

        let lv = self.lower_operand(lhs, &[rhs]);
        if self.terminated {
            return IrVal::Void;
        }
        let rv = self.lower_expr(rhs);
        if self.terminated {
            return IrVal::Void;
        }
        self.binary_val(op, lv, lhs.ty, rv, rhs.ty, ty)
    }

    /// `lv op rv` for the operands' values `lv` of type `lty` and `rv` of
    /// type `rty`, giving a value of type `ty`.
    fn binary_val(
        &mut self,
        op: HirBinOp,
        lv: IrVal,
        lty: TypeId,
        rv: IrVal,
        rty: TypeId,
        ty: TypeId,
    ) -> IrVal {
        if matches!(op, HirBinOp::Eq | HirBinOp::Ne) && self.types().is_packed(lty) {
            let a = self.as_addr(lv, lty);
            let b = self.as_addr(rv, rty);
            return IrVal::Scalar(self.packed_eq(a, b, lty, op == HirBinOp::Eq));
        }

        // Aggregate optional equality (`==` / `!=` on `?T` where `!optional_null_is_zero(T)`).
        if matches!(op, HirBinOp::Eq | HirBinOp::Ne)
            && let TypeKind::Optional(child) = self.types().get(lty).clone()
            && !self.types().optional_null_is_zero(child)
        {
            let a_addr = self.as_addr(lv, lty);
            let b_addr = self.as_addr(rv, rty);
            let foff = self.types().optional_flag_offset(child) as i64;
            let af_addr = self.b.binop_imm(BinOp::Add, a_addr, foff);
            let bf_addr = self.b.binop_imm(BinOp::Add, b_addr, foff);
            let af = self.b.load(af_addr, LoadKind::U8);
            let bf = self.b.load(bf_addr, LoadKind::U8);
            let af_b = self.b.binop_imm(BinOp::Ne, af, 0);
            let bf_b = self.b.binop_imm(BinOp::Ne, bf, 0);
            let flags_eq = self.b.binop(BinOp::Eq, af_b, bf_b);
            let both_some = self.b.binop(BinOp::And, af_b, bf_b);

            let res_slot = self.b.alloc_synthetic_local();
            let bb_check_val = self.b.new_block();
            let bb_no_val = self.b.new_block();
            let bb_done = self.b.new_block();
            self.b.branch_nonzero(both_some, bb_check_val, bb_no_val);

            self.b.switch_to(bb_no_val);
            self.b.store_local(res_slot, flags_eq, StoreKind::I8);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_check_val);
            let eq_val = if self.types().is_zero_sized(child) {
                self.b.imm(1)
            } else if self.types().is_packed(child) {
                self.packed_eq(a_addr, b_addr, child, true)
            } else if let Some(signed) = self.types().wide_int_signed(child) {
                let av = self.load_int_limbs(a_addr, child);
                let bv = self.load_int_limbs(b_addr, child);
                cmp_limbs(&mut self.b, BinOp::Eq, &av, &bv, signed)
            } else if self.is_soft_float(child) {
                let (av, bv) = (IrVal::Addr(a_addr), IrVal::Addr(b_addr));
                self.soft_compare(HirBinOp::Eq, av, bv, child)
            } else {
                let av = self.load_val_from_addr(a_addr, child);
                let bv = self.load_val_from_addr(b_addr, child);
                let sa = self.as_scalar(av, child);
                let sb = self.as_scalar(bv, child);
                self.emit_scalar_binary(HirBinOp::Eq, sa, sb, child, TypeId::BOOL)
            };
            self.b.store_local(res_slot, eq_val, StoreKind::I8);
            self.b.jmp(bb_done);

            self.b.switch_to(bb_done);
            let eq_res = self.b.load_local(res_slot, LoadKind::U8);
            let final_res = if op == HirBinOp::Ne {
                self.b.binop_imm(BinOp::Eq, eq_res, 0)
            } else {
                eq_res
            };
            return IrVal::Scalar(final_res);
        }

        // Vector elementwise binary op
        if let TypeKind::Vector(lvi) = self.types().get(lty).clone() {
            let a_addr = self.as_addr(lv, lty);
            let b_addr = self.as_addr(rv, rty);
            let out_ty = match self.types().get(ty) {
                TypeKind::Vector(_) => ty,
                _ => lty,
            };
            let dst = self.alloc_vector_temp(out_ty);
            let out_elem = self.lane_ty(out_ty);
            // A shift's amount is a vector of `Log2Int(T)`, whose lanes are
            // narrower than the shifted operand's.
            let b_vector = matches!(self.types().get(rty), TypeKind::Vector(_));
            let b_child = self.lane_ty(rty);
            for i in 0..lvi.len {
                let ea = self.load_lane(a_addr, lty, i);
                let eb = match b_vector {
                    true => self.load_lane(b_addr, rty, i),
                    false => self.load_val_from_addr(b_addr, b_child),
                };
                let r = self.binary_val(op, ea, lvi.child, eb, b_child, out_elem);
                self.store_lane(dst, out_ty, i, r);
            }
            return IrVal::Addr(dst);
        }

        // An integer wider than 64 bits, as its limbs.
        if let Some(signed) = self.types().wide_int_signed(lty) {
            let a_addr = self.as_addr(lv, lty);
            let a = self.load_int_limbs(a_addr, lty);
            if matches!(op, HirBinOp::Shl | HirBinOp::ShlSat | HirBinOp::Shr) {
                let amt = self.shift_amount(rv, rty);
                if op != HirBinOp::ShlSat {
                    let bits = self.int_bits(lty).map_or(128, |(_, b)| b);
                    self.check_shift_amount(amt, bits);
                }
                let res = match op {
                    HirBinOp::Shr => shr_limbs(&mut self.b, &a, amt, signed),
                    HirBinOp::ShlSat => {
                        let mut c = const_limbs(&mut self.b, 0, a.len());
                        c[0] = amt;
                        self.wide_overflow_arith(HirOverflowOp::Shl, &a, &c, ty, true)
                    }
                    _ => shl_limbs(&mut self.b, &a, amt),
                };
                return self.store_int_limbs(&res, ty);
            }
            let b_addr = self.as_addr(rv, rty);
            let c = self.load_int_limbs(b_addr, rty);
            if matches!(
                op,
                HirBinOp::Eq
                    | HirBinOp::Ne
                    | HirBinOp::Lt
                    | HirBinOp::Le
                    | HirBinOp::Gt
                    | HirBinOp::Ge
            ) {
                let bop = match op {
                    HirBinOp::Eq => BinOp::Eq,
                    HirBinOp::Ne => BinOp::Ne,
                    HirBinOp::Lt => BinOp::Lt,
                    HirBinOp::Le => BinOp::Le,
                    HirBinOp::Gt => BinOp::Gt,
                    HirBinOp::Ge => BinOp::Ge,
                    _ => BinOp::Eq,
                };
                return IrVal::Scalar(cmp_limbs(&mut self.b, bop, &a, &c, signed));
            }
            if matches!(op, HirBinOp::Div | HirBinOp::Rem) {
                self.check_wide_division(&a, &c, lty, op == HirBinOp::Div);
            }
            let checked = match op {
                HirBinOp::Add | HirBinOp::AddSat => Some(HirOverflowOp::Add),
                HirBinOp::Sub | HirBinOp::SubSat => Some(HirOverflowOp::Sub),
                HirBinOp::Mul | HirBinOp::MulSat => Some(HirOverflowOp::Mul),
                _ => None,
            };
            let sat = matches!(op, HirBinOp::AddSat | HirBinOp::SubSat | HirBinOp::MulSat);
            let res = match checked {
                Some(ov_op) if sat || self.safety => {
                    self.wide_overflow_arith(ov_op, &a, &c, ty, sat)
                }
                _ => match (op, &mut self.b) {
                    (HirBinOp::Add | HirBinOp::AddWrap | HirBinOp::AddSat, b) => {
                        add_limbs(b, &a, &c)
                    }
                    (HirBinOp::Sub | HirBinOp::SubWrap | HirBinOp::SubSat, b) => {
                        sub_limbs(b, &a, &c)
                    }
                    (HirBinOp::Mul | HirBinOp::MulWrap | HirBinOp::MulSat, b) => {
                        mul_limbs(b, &a, &c)
                    }
                    (HirBinOp::Div, b) if signed => sdivmod_limbs(b, &a, &c, false),
                    (HirBinOp::Div, b) => udivmod_limbs(b, &a, &c, false),
                    (HirBinOp::Rem, b) if signed => sdivmod_limbs(b, &a, &c, true),
                    (HirBinOp::Rem, b) => udivmod_limbs(b, &a, &c, true),
                    (HirBinOp::BitAnd, b) => bitwise_limbs(b, BinOp::And, &a, &c),
                    (HirBinOp::BitOr, b) => bitwise_limbs(b, BinOp::Or, &a, &c),
                    (HirBinOp::BitXor, b) => bitwise_limbs(b, BinOp::Xor, &a, &c),
                    _ => a,
                },
            };
            return self.store_int_limbs(&res, ty);
        }

        if self.is_soft_float(lty)
            && let Some(v) = self.soft_binary(op, lv, rv, lty)
        {
            return v;
        }
        let sa = self.as_scalar(lv, lty);
        let sb = match op {
            HirBinOp::ShlSat => self.shift_amount(rv, rty),
            _ => self.as_scalar(rv, rty),
        };
        IrVal::Scalar(self.emit_scalar_binary(op, sa, sb, lty, ty))
    }

    /// The right operand `rv` of type `ty` as a scalar. A saturating shift
    /// amount wider than 64 bits saturates to `u64::MAX`, past every width.
    fn shift_amount(&mut self, rv: IrVal, ty: TypeId) -> ValueId {
        if self.types().wide_int_signed(ty).is_none() {
            return self.as_scalar(rv, ty);
        }
        let addr = self.as_addr(rv, ty);
        let limbs = self.load_int_limbs(addr, ty);
        let mut high = limbs[1];
        for &l in &limbs[2..] {
            high = self.b.binop(BinOp::Or, high, l);
        }
        let past = self.b.binop_imm(BinOp::Ne, high, 0);
        let zero = self.b.imm(0);
        let mask = self.b.binop(BinOp::Sub, zero, past);
        self.b.binop(BinOp::Or, limbs[0], mask)
    }

    fn emit_scalar_binary(
        &mut self,
        op: HirBinOp,
        sa: ValueId,
        sb: ValueId,
        op_ty: TypeId,
        res_ty: TypeId,
    ) -> ValueId {
        if self.types().is_float(op_ty) {
            let fbits = self.types().float_bits(op_ty).unwrap_or(64);
            let is_f16 = fbits == 16;
            let is_f32 = fbits == 32 || is_f16;
            let fa = if is_f16 { self.emit_f16_to_f32(sa) } else { sa };
            let fb = if is_f16 { self.emit_f16_to_f32(sb) } else { sb };
            let bop = match op {
                HirBinOp::Add => BinOp::Fadd,
                HirBinOp::Sub => BinOp::Fsub,
                HirBinOp::Mul => BinOp::Fmul,
                HirBinOp::Div => BinOp::Fdiv,
                HirBinOp::Eq => BinOp::Feq,
                HirBinOp::Ne => BinOp::Fne,
                HirBinOp::Lt => BinOp::Flt,
                HirBinOp::Le => BinOp::Fle,
                HirBinOp::Gt => BinOp::Fgt,
                HirBinOp::Ge => BinOp::Fge,
                HirBinOp::Rem => {
                    let (call_ty, bits) = if is_f32 {
                        (TypeId::F32, 32)
                    } else {
                        (TypeId::F64, 64)
                    };
                    let args = [(IrVal::Scalar(fa), call_ty), (IrVal::Scalar(fb), call_ty)];
                    let r = self.call_routine(&format!("fmod_f{bits}"), &args, call_ty);
                    let r = self.as_scalar(r, call_ty);
                    let r = if is_f32 { self.b.mark_f32(r) } else { r };
                    return if is_f16 { self.emit_f32_to_f16(r) } else { r };
                }
                _ => BinOp::Fadd,
            };
            let is_cmp = matches!(
                op,
                HirBinOp::Eq
                    | HirBinOp::Ne
                    | HirBinOp::Lt
                    | HirBinOp::Le
                    | HirBinOp::Gt
                    | HirBinOp::Ge
            );
            let r = self.b.binop(bop, fa, fb);
            if is_cmp {
                r
            } else if is_f16 {
                let r32 = self.b.mark_f32(r);
                self.emit_f32_to_f16(r32)
            } else if is_f32 {
                self.b.mark_f32(r)
            } else {
                r
            }
        } else {
            if let TypeKind::Pointer(p) = self.types().get(op_ty).clone()
                && matches!(op, HirBinOp::Add | HirBinOp::Sub)
            {
                let esz = self.types().size_of(p.child) as i64;
                let byte_off = if esz == 1 {
                    sb
                } else {
                    self.b.binop_imm(BinOp::Mul, sb, esz)
                };
                let bop = if op == HirBinOp::Add {
                    BinOp::Add
                } else {
                    BinOp::Sub
                };
                return self.b.binop(bop, sa, byte_off);
            }
            let (signed, bits) = if op_ty == TypeId::COMPTIME_INT {
                (true, 64)
            } else {
                self.types().int_info(op_ty).unwrap_or((false, 64))
            };
            if matches!(
                op,
                HirBinOp::AddSat | HirBinOp::SubSat | HirBinOp::MulSat | HirBinOp::ShlSat
            ) {
                let ov_op = match op {
                    HirBinOp::AddSat => HirOverflowOp::Add,
                    HirBinOp::SubSat => HirOverflowOp::Sub,
                    HirBinOp::MulSat => HirOverflowOp::Mul,
                    _ => HirOverflowOp::Shl,
                };
                let (res, ov) = self.lower_int_overflow_scalar(ov_op, sa, sb, signed, bits);
                let sat = if !signed {
                    if op == HirBinOp::SubSat {
                        self.b.imm(0)
                    } else {
                        let max_u = if bits >= 64 {
                            u64::MAX
                        } else {
                            (1u64 << bits) - 1
                        };
                        self.b.imm(max_u as i64)
                    }
                } else {
                    let max_s = if bits >= 64 {
                        i64::MAX
                    } else {
                        ((1u64 << (bits - 1)) - 1) as i64
                    };
                    let min_s = if bits >= 64 {
                        i64::MIN
                    } else {
                        -(1i64 << (bits - 1))
                    };
                    let neg_cond = if op == HirBinOp::MulSat {
                        let x = self.b.binop(BinOp::Xor, sa, sb);
                        self.b.binop_imm(BinOp::Lt, x, 0)
                    } else {
                        self.b.binop_imm(BinOp::Lt, sa, 0)
                    };
                    let max_v = self.b.imm(max_s);
                    let min_v = self.b.imm(min_s);
                    self.select_i64(neg_cond, min_v, max_v)
                };
                return self.select_i64(ov, sat, res);
            }
            let checked = match op {
                HirBinOp::Add => Some(HirOverflowOp::Add),
                HirBinOp::Sub => Some(HirOverflowOp::Sub),
                HirBinOp::Mul => Some(HirOverflowOp::Mul),
                _ => None,
            };
            if let Some(ov_op) =
                checked.filter(|_| self.safety && self.types().int_info(op_ty).is_some())
            {
                let (res, ov) = self.lower_int_overflow_scalar(ov_op, sa, sb, signed, bits);
                self.op_check(|this| this.check_or_panic(ov, PanicFn::IntegerOverflow));
                return res;
            }
            let sb = match op {
                HirBinOp::Div | HirBinOp::Rem if self.types().int_info(op_ty).is_some() => {
                    self.int_divisor(sa, sb, (signed, bits), op == HirBinOp::Div)
                }
                HirBinOp::Shl | HirBinOp::Shr if self.types().int_info(op_ty).is_some() => {
                    self.check_shift_amount(sb, bits);
                    sb
                }
                _ => sb,
            };
            let bop = match op {
                HirBinOp::Add | HirBinOp::AddWrap => BinOp::Add,
                HirBinOp::Sub | HirBinOp::SubWrap => BinOp::Sub,
                HirBinOp::Mul | HirBinOp::MulWrap => BinOp::Mul,
                HirBinOp::Div => {
                    if signed {
                        BinOp::Div
                    } else {
                        BinOp::Divu
                    }
                }
                HirBinOp::Rem => {
                    if signed {
                        BinOp::Mod
                    } else {
                        BinOp::Modu
                    }
                }
                HirBinOp::BitAnd => BinOp::And,
                HirBinOp::BitOr => BinOp::Or,
                HirBinOp::BitXor => BinOp::Xor,
                HirBinOp::Shl => BinOp::Shl,
                HirBinOp::Shr => {
                    if signed {
                        BinOp::Shr
                    } else {
                        BinOp::Shru
                    }
                }
                HirBinOp::Eq => BinOp::Eq,
                HirBinOp::Ne => BinOp::Ne,
                HirBinOp::Lt => {
                    if signed {
                        BinOp::Lt
                    } else {
                        BinOp::Ult
                    }
                }
                HirBinOp::Le => {
                    if signed {
                        BinOp::Le
                    } else {
                        BinOp::Ule
                    }
                }
                HirBinOp::Gt => {
                    if signed {
                        BinOp::Gt
                    } else {
                        BinOp::Ugt
                    }
                }
                HirBinOp::Ge => {
                    if signed {
                        BinOp::Ge
                    } else {
                        BinOp::Uge
                    }
                }
                _ => BinOp::Add,
            };
            let r = self.b.binop(bop, sa, sb);
            if matches!(
                op,
                HirBinOp::Eq
                    | HirBinOp::Ne
                    | HirBinOp::Lt
                    | HirBinOp::Le
                    | HirBinOp::Gt
                    | HirBinOp::Ge
            ) {
                r
            } else if let Some((rs, rb)) = self.types().int_info(res_ty) {
                normalize_int(&mut self.b, r, rs, rb)
            } else {
                normalize_int(&mut self.b, r, signed, bits)
            }
        }
    }

    fn lower_cast(&mut self, kind: HirCastKind, operand: &HirExpr, dst_ty: TypeId) -> IrVal {
        let ov = self.lower_expr(operand);
        if self.terminated {
            return IrVal::Void;
        }
        let src_ty = operand.ty;
        if src_ty == dst_ty {
            return ov;
        }
        let constant = match operand.kind {
            HirExprKind::Int(v) => Some(v),
            _ => None,
        };
        if kind == HirCastKind::BitCast
            && let Some(v) = self.convert_packed_array(ov, src_ty, dst_ty)
        {
            return v;
        }
        let lanes = match (self.types().get(src_ty), self.types().get(dst_ty)) {
            (TypeKind::Vector(s), TypeKind::Vector(d)) if kind != HirCastKind::BitCast => {
                Some((s.len, s.child, d.child))
            }
            _ => None,
        };
        let Some((len, src_elem, dst_elem)) = lanes else {
            return self.cast_val(kind, ov, constant, src_ty, dst_ty);
        };
        // A value cast between vectors converts each element.
        let src = self.as_addr(ov, src_ty);
        let dst = self.alloc_vector_temp(dst_ty);
        for i in 0..len {
            let ev = self.load_lane(src, src_ty, i);
            let cv = self.cast_val(kind, ev, None, src_elem, dst_elem);
            self.store_lane(dst, dst_ty, i, cv);
        }
        IrVal::Addr(dst)
    }

    /// `ov` of type `src_ty` converted to `dst_ty`; `constant` is its value when
    /// it is an integer constant.
    fn cast_val(
        &mut self,
        kind: HirCastKind,
        ov: IrVal,
        constant: Option<i128>,
        src_ty: TypeId,
        dst_ty: TypeId,
    ) -> IrVal {
        // `c_longdouble` shares its representation with the float type of its width.
        let floats = self
            .types()
            .float_bits(src_ty)
            .zip(self.types().float_bits(dst_ty));
        if src_ty == dst_ty || floats.is_some_and(|(s, d)| s == d) {
            return ov;
        }
        match kind {
            HirCastKind::BitCast => {
                // Store source bits into memory and load as destination type
                let sz = self
                    .types()
                    .size_of(src_ty)
                    .max(self.types().size_of(dst_ty))
                    .max(8) as i64;
                let al = self
                    .types()
                    .align_of(src_ty)
                    .max(self.types().align_of(dst_ty))
                    .max(8) as i64;
                let slot = self.b.alloc_synthetic_struct(sz, al);
                let addr = self.b.local_addr(slot);
                self.b.mzero(addr, sz, al as u32);
                self.copy_val_to_addr(ov, addr, src_ty);
                self.load_val_from_addr(addr, dst_ty)
            }
            HirCastKind::IntToInt
            | HirCastKind::Truncate
            | HirCastKind::IntCast
            | HirCastKind::EnumFromInt => {
                match kind {
                    _ if !self.safety || constant.is_some() => {}
                    // Sema checks a cast to a zero-bit type, AIR's `int_cast_safe` the rest.
                    HirCastKind::IntCast if self.types().size_of(dst_ty) == 0 => {
                        let msg = PanicFn::IntegerOutOfBounds;
                        self.check_int_fits(ov, src_ty, dst_ty, msg);
                    }
                    HirCastKind::IntCast => self.op_check(|this| {
                        let msg = PanicFn::IntegerOutOfBounds;
                        this.check_int_fits(ov, src_ty, dst_ty, msg);
                    }),
                    HirCastKind::EnumFromInt => self.check_enum_value(ov, src_ty, dst_ty),
                    _ => {}
                }
                // A constant operand `HirExprKind::Int(v)` keeps every bit.
                if let Some(raw_v) = constant
                    && self.types().wide_int_signed(dst_ty).is_some()
                {
                    let v = int_value(self.types(), &ComptimeVal::Int(raw_v), src_ty);
                    let v = v.unwrap_or_else(|| BigInt::from_i128(raw_v));
                    return self.store_big_int(&v, dst_ty);
                }
                let src_128 = self.types().wide_int_signed(src_ty);
                let dst_128 = self.types().wide_int_signed(dst_ty);
                match (src_128, dst_128) {
                    (Some(ss), Some(_)) => {
                        let saddr = self.as_addr(ov, src_ty);
                        let a = self.load_int_limbs(saddr, src_ty);
                        let v = self.extend_limbs(&a, ss, self.limb_count(dst_ty));
                        self.store_int_limbs(&v, dst_ty)
                    }
                    (Some(_), None) => {
                        let saddr = self.as_addr(ov, src_ty);
                        let a = self.load_int_limbs(saddr, src_ty);
                        let (ds, db) = self.types().int_info(dst_ty).unwrap_or((false, 64));
                        IrVal::Scalar(normalize_int(&mut self.b, a[0], ds, db))
                    }
                    (None, Some(_)) => {
                        let sv = self.as_scalar(ov, src_ty);
                        let src_signed = src_ty == TypeId::COMPTIME_INT
                            || self.types().int_info(src_ty).is_some_and(|(s, _)| s);
                        let v = self.extend_limbs(&[sv], src_signed, self.limb_count(dst_ty));
                        self.store_int_limbs(&v, dst_ty)
                    }
                    (None, None) => {
                        let sv = self.as_scalar(ov, src_ty);
                        if let Some((ds, db)) = self.types().int_info(dst_ty) {
                            IrVal::Scalar(normalize_int(&mut self.b, sv, ds, db))
                        } else {
                            IrVal::Scalar(sv)
                        }
                    }
                }
            }
            HirCastKind::IntToFloat
                if self.is_soft_float(dst_ty) && self.soft_int(src_ty).is_some() =>
            {
                self.soft_from_int(ov, src_ty, dst_ty)
            }
            HirCastKind::FloatToInt
                if self.is_soft_float(src_ty) && self.soft_int(dst_ty).is_some() =>
            {
                self.soft_to_int(ov, src_ty, dst_ty)
            }
            HirCastKind::FloatToFloat if self.rt_converts(src_ty, dst_ty) => {
                self.rt_conversion(ov, src_ty, dst_ty).unwrap_or(ov)
            }
            HirCastKind::FloatToFloat
                if self.is_soft_float(src_ty)
                    && matches!(self.types().float_bits(dst_ty), Some(16 | 32)) =>
            {
                let bits = self.types().float_bits(dst_ty).unwrap_or(32);
                IrVal::Scalar(self.soft_narrow(ov, src_ty, bits))
            }
            HirCastKind::FloatToFloat
                if self.is_soft_float(src_ty)
                    && self.is_soft_float(dst_ty)
                    && self.types().float_bits(src_ty) != self.types().float_bits(dst_ty) =>
            {
                self.soft_convert(ov, src_ty, dst_ty)
            }
            HirCastKind::IntToFloat if self.types().wide_int_signed(src_ty).is_some() => {
                let signed = self.int_bits(src_ty).is_some_and(|(s, _)| s);
                let addr = self.as_addr(ov, src_ty);
                let a = self.load_int_limbs(addr, src_ty);
                let to_f32 = matches!(self.types().float_bits(dst_ty), Some(16 | 32));
                let fv = limbs_to_float(&mut self.b, &a, signed, to_f32);
                match self.types().float_bits(dst_ty) {
                    Some(16) => {
                        let f32v = self.b.fp_narrow_to_f32(fv);
                        IrVal::Scalar(self.emit_f32_to_f16(f32v))
                    }
                    Some(32) => IrVal::Scalar(self.b.fp_narrow_to_f32(fv)),
                    _ => IrVal::Scalar(fv),
                }
            }
            HirCastKind::IntToFloat => {
                let sv = self.as_scalar(ov, src_ty);
                let signed = src_ty == TypeId::COMPTIME_INT
                    || self.types().int_info(src_ty).is_some_and(|(s, _)| s);
                let fk = if signed {
                    FpCastKind::IntToFp
                } else {
                    FpCastKind::UIntToFp
                };
                match self.types().float_bits(dst_ty) {
                    Some(16) => {
                        let f32v = self.b.fp_cast_to_f32(fk, sv);
                        IrVal::Scalar(self.emit_f32_to_f16(f32v))
                    }
                    Some(32) => IrVal::Scalar(self.b.fp_cast_to_f32(fk, sv)),
                    _ => IrVal::Scalar(self.b.fp_cast(fk, sv)),
                }
            }
            HirCastKind::FloatToInt => {
                let mut fv = self.as_scalar(ov, src_ty);
                match self.types().float_bits(src_ty) {
                    Some(16) => {
                        let f32v = self.emit_f16_to_f32(fv);
                        fv = self.b.fp_widen_to_f64(f32v);
                    }
                    Some(32) => {
                        fv = self.b.fp_widen_to_f64(fv);
                    }
                    _ => {}
                }
                let (signed, bits) = self.int_bits(dst_ty).unwrap_or((true, 64));
                if self.safety {
                    self.op_check(|this| this.check_int_part(fv, signed, bits));
                }
                if self.types().wide_int_signed(dst_ty).is_some() {
                    let n = self.limb_count(dst_ty);
                    let v = float_to_limbs(&mut self.b, fv, n);
                    return self.store_int_limbs(&v, dst_ty);
                }
                let fk = if signed {
                    FpCastKind::FpToInt
                } else {
                    FpCastKind::UFpToInt
                };
                let iv = self.b.fp_cast(fk, fv);
                IrVal::Scalar(normalize_int(&mut self.b, iv, signed, bits))
            }
            HirCastKind::FloatToFloat => {
                let fv = self.as_scalar(ov, src_ty);
                // An `f80` or `f128` narrows to binary64 when read as a
                // scalar and widens exactly when stored.
                let sb = self.types().float_bits(src_ty).unwrap_or(64).min(64);
                let db = self.types().float_bits(dst_ty).unwrap_or(64).min(64);
                let out = match (sb, db) {
                    (16, 32) => self.emit_f16_to_f32(fv),
                    (16, 64) => {
                        let f32v = self.emit_f16_to_f32(fv);
                        self.b.fp_widen_to_f64(f32v)
                    }
                    (32, 16) => self.emit_f32_to_f16(fv),
                    (64, 16) => self.emit_f64_to_f16(fv),
                    (32, 64) => self.b.fp_widen_to_f64(fv),
                    (64, 32) => self.b.fp_narrow_to_f32(fv),
                    _ => fv,
                };
                IrVal::Scalar(out)
            }
            HirCastKind::PtrCast | HirCastKind::PtrFromInt => {
                let from_int = kind == HirCastKind::PtrFromInt;
                let checked = self.safety && constant.is_none();
                if checked {
                    self.check_ptr_cast(ov, src_ty, dst_ty, from_int);
                }
                if !from_int && self.types().is_aggregate(src_ty) {
                    return self.cast_slice(ov, src_ty, dst_ty, checked);
                }
                let plain = match from_int {
                    true => HirCastKind::IntToPtr,
                    false => HirCastKind::PtrToPtr,
                };
                self.cast_val(plain, ov, constant, src_ty, dst_ty)
            }
            HirCastKind::PtrToPtr if self.types().is_aggregate(src_ty) => {
                self.cast_slice(ov, src_ty, dst_ty, false)
            }
            HirCastKind::PtrToPtr | HirCastKind::PtrToInt | HirCastKind::IntToPtr => {
                IrVal::Scalar(self.as_scalar(ov, src_ty))
            }
            HirCastKind::BoolToInt => {
                let sv = self.as_scalar(ov, src_ty);
                IrVal::Scalar(self.b.binop_imm(BinOp::Ne, sv, 0))
            }
            HirCastKind::IntToBool => {
                let sv = self.as_scalar(ov, src_ty);
                IrVal::Scalar(self.b.binop_imm(BinOp::Ne, sv, 0))
            }
        }
    }

    /// A pointer cast of the slice, or the optional slice, `ov`: the same
    /// pointer, and between slices of different element sizes the length
    /// that covers the same bytes, as Zig's `@ptrCast` gives; with `checked`,
    /// a panic when the bytes do not divide into whole elements.
    fn cast_slice(&mut self, ov: IrVal, src_ty: TypeId, dst_ty: TypeId, checked: bool) -> IrVal {
        let elem_size = |s: &Self, t: TypeId| match s.types().get(t) {
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => Some(s.types().size_of(p.child)),
            _ => None,
        };
        let (Some(se), Some(de)) = (elem_size(self, src_ty), elem_size(self, dst_ty)) else {
            return ov;
        };
        if se == de || de == 0 {
            return ov;
        }
        let psz = self.m.ptr_size() as i64;
        let ptr_lk = self.m.ptr_load_kind();
        let ptr_sk = self.m.ptr_store_kind();
        let saddr = self.as_addr(ov, src_ty);
        let dst = self.alloc_temp_addr(dst_ty);
        let ptr = self.b.load(saddr, ptr_lk);
        self.b.store(dst, ptr, ptr_sk);
        let laddr = self.b.binop_imm(BinOp::Add, saddr, psz);
        let len = self.b.load(laddr, ptr_lk);
        let bytes = self.b.binop_imm(BinOp::Mul, len, se as i64);
        if checked {
            let rest = self.b.binop_imm(BinOp::Modu, bytes, de as i64);
            self.check_or_panic_with(rest, |this| {
                if !this.call_panic_handler(
                    PanicFn::SliceCastLenRemainder,
                    &[(IrVal::Scalar(len), TypeId::USIZE)],
                    None,
                ) {
                    let text = "' does not divide exactly into destination elements";
                    this.panic_fmt("slice length '", len, text, None);
                }
            });
        }
        let new_len = self.b.binop_imm(BinOp::Divu, bytes, de as i64);
        let dlen = self.b.binop_imm(BinOp::Add, dst, psz);
        self.b.store(dlen, new_len, ptr_sk);
        IrVal::Addr(dst)
    }

    fn emit_u32_bits_to_f32(&mut self, bits: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_struct(4, 4);
        let addr = self.b.local_addr(slot);
        self.b.store(addr, bits, StoreKind::I32);
        let fv = self.b.load(addr, LoadKind::F32);
        self.b.mark_f32(fv)
    }

    fn emit_f32_to_u32_bits(&mut self, val: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_struct(4, 4);
        let addr = self.b.local_addr(slot);
        self.b.store(addr, val, StoreKind::F32);
        self.b.load(addr, LoadKind::U32)
    }

    fn emit_f16_to_f32(&mut self, h_bits: ValueId) -> ValueId {
        let bits = self.b.widen_half_bits(h_bits, BinFormat::F16);
        self.emit_u32_bits_to_f32(bits)
    }

    fn emit_f32_to_f16(&mut self, val: ValueId) -> ValueId {
        let bits = self.emit_f32_to_u32_bits(val);
        self.b
            .narrow_float_bits(bits, BinFormat::F32, BinFormat::F16)
    }

    fn emit_f64_to_f16(&mut self, val: ValueId) -> ValueId {
        let bits = self.b.fp_cast(FpCastKind::FpBits, val);
        self.b
            .narrow_float_bits(bits, BinFormat::F64, BinFormat::F16)
    }

    fn select_i64(&mut self, cond: ValueId, then_v: ValueId, else_v: ValueId) -> ValueId {
        let zero = self.b.imm(0);
        let mask = self.b.binop(BinOp::Sub, zero, cond);
        let diff = self.b.binop(BinOp::Xor, then_v, else_v);
        let masked = self.b.binop(BinOp::And, diff, mask);
        self.b.binop(BinOp::Xor, else_v, masked)
    }

    /// Panics with the `len` bytes at `ptr` as the message.
    fn emit_panic(&mut self, ptr: ValueId, len: ValueId) {
        let zero = self.b.imm(0);
        self.call_panic_fn([ptr, len, zero, zero, zero, zero, zero]);
    }

    /// Panics with `text`, `first`, `between` and `second`, the operands
    /// in decimal as Zig's default handler formats `{d}`.
    fn panic_fmt(&mut self, text: &str, first: ValueId, between: &str, second: Option<ValueId>) {
        self.panic_operands(text, first, between, second, 0);
    }

    /// `panic_fmt` with `strings`, `STR_OPERAND` shifted by the position of
    /// each operand that is the address of a NUL-terminated string.
    fn panic_operands(
        &mut self,
        text: &str,
        first: ValueId,
        between: &str,
        second: Option<ValueId>,
        strings: i64,
    ) {
        let text_arg = |this: &mut Self, t: &str| {
            let off = this.m.intern_bytes(t.as_bytes(), false);
            (this.b.imm_data(off), this.b.imm(t.len() as i64))
        };
        let (p0, l0) = text_arg(self, text);
        let (p1, l1) = text_arg(self, between);
        let n = self.b.imm((1 + i64::from(second.is_some())) | strings);
        let second = second.unwrap_or(n);
        self.call_panic_fn([p0, l0, first, p1, l1, second, n]);
    }

    /// Panics unless the union at `addr` of `union_ty`, tagged or with a
    /// safety tag, has the field
    /// `field_idx` active, naming the active field as Zig's default handler
    /// does.
    fn check_union_field(&mut self, addr: ValueId, union_ty: TypeId, field_idx: usize) {
        let TypeKind::Union(u) = self.types().get(union_ty).clone() else {
            return;
        };
        let (Some(tag_ty), Some(field)) = (u.runtime_tag(), u.fields.get(field_idx)) else {
            return;
        };
        let taddr = self.b.binop_imm(BinOp::Add, addr, u.tag_offset as i64);
        let tv = self.load_val_from_addr(taddr, tag_ty);
        let want = tag_value(self.types(), tag_ty, field.tag());
        let (words, signed) = self.int_words(tv, tag_ty);
        let same = self.words_match(&words, &want, &want, signed);
        let other = self.b.binop_imm(BinOp::Eq, same, 0);
        let tag = match words {
            IntWords::Word(w) => Some(w),
            IntWords::Limbs(_) => None,
        };
        let text = format!("access of union field '{}' while field '", field.name);
        let accessed = match self.types().wide_int_signed(tag_ty) {
            Some(_) => self.store_big_int(&want, tag_ty),
            None => IrVal::Scalar(self.b.imm(want.low_u128() as i64)),
        };
        let args = [(tv, tag_ty), (accessed, tag_ty)];
        self.check_or_panic_with(other, |this| match (tag, this.m.tag_name_table(union_ty)) {
            _ if this.call_panic_handler(PanicFn::InactiveUnionField, &args, Some(tag_ty)) => {}
            (Some(tag), Some((off, lo))) => {
                let psz = this.m.ptr_size() as i64;
                let ptr_lk = this.m.ptr_load_kind();
                let idx = this.b.binop_imm(BinOp::Sub, tag, lo as i64);
                let slot = this.b.binop_imm(BinOp::Mul, idx, psz);
                let table = this.b.imm_data(off);
                let at = this.b.binop(BinOp::Add, table, slot);
                let name = this.b.load(at, ptr_lk);
                this.panic_operands(&text, name, "' is active", None, STR_OPERAND);
            }
            _ => this.panic_with("access of inactive union field"),
        });
    }

    fn call_panic_fn(&mut self, args: [ValueId; PANIC_ARGS]) {
        let pc = self.m.panic_fn_pc();
        let call = (self.b).call(
            pc,
            args.to_vec(),
            PANIC_ARGS,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let mut w = ArgWidths::default();
        for i in 0..PANIC_ARGS {
            w.set(i, 8);
        }
        self.b.set_call_arg_widths(call, w);
        self.b
            .set_call_ret_type_tag(call, Some(crate::badc_codegen::types::void_ty()));
        self.b.unreachable();
    }

    /// Panics as the check `kind` does without operands.
    fn raise(&mut self, kind: PanicFn) {
        if self.naked {
            return self.naked_check(Some(kind));
        }
        if !self.call_panic_handler(kind, &[], None) {
            self.panic_with(kind.message());
        }
    }

    /// Calls the function `kind` of the program's panic namespace with
    /// `args`, the instance for operands of `ty` of a generic one; false
    /// when the program has none.
    fn call_panic_handler(
        &mut self,
        kind: PanicFn,
        args: &[(IrVal, TypeId)],
        ty: Option<TypeId>,
    ) -> bool {
        let handlers = &self.m.hir.panic_handlers;
        let fid = match ty {
            Some(ty) => handlers.generic.get(&(kind, ty)),
            None => handlers.fns.get(&kind),
        };
        let Some(&fid) = fid else {
            return false;
        };
        let (pc, abi) = (self.m.fn_ent_pcs[&fid], self.m.fn_abis[&fid].clone());
        let (mut call_args, mut aggs) = (Vec::new(), Vec::new());
        for (aidx, &(v, t)) in args.iter().enumerate() {
            self.push_call_arg(&abi, aidx, v, t, &mut call_args, &mut aggs);
        }
        let (fp, n) = (abi.fp_mask.clone(), call_args.len());
        let call = (self.b).call(pc, call_args, n, false, fp, CallConv::Target);
        self.b.set_call_arg_widths(call, abi.widths);
        if !abi.extra_widths.is_empty() {
            self.b.set_call_extra_arg_widths(call, abi.extra_widths);
        }
        self.b
            .set_call_ret_type_tag(call, Some(crate::badc_codegen::types::void_ty()));
        if aggs.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call, aggs);
        }
        self.b.unreachable();
        true
    }

    /// Panics as `sentinelMismatch(expected, found)` with `operands`, or
    /// with a message that prints integers of up to 64 bits.
    fn sentinel_mismatch(&mut self, operands: &[HirExpr]) {
        let ty = operands[0].ty;
        let handlers = &self.m.hir.panic_handlers.generic;
        if let Some(&fid) = handlers.get(&(PanicFn::SentinelMismatch, ty)) {
            self.lower_direct_call(
                fid,
                operands,
                TypeId::NORETURN,
                operands[1].span.start,
                false,
            );
            self.b.unreachable();
            return;
        }
        let Some((signed, _)) = self.types().int_info(ty).filter(|i| i.1 <= 64) else {
            return self.panic_with("sentinel mismatch");
        };
        let v = self.lower_expr(&operands[0]);
        let expected = self.as_scalar(v, ty);
        let v = self.lower_expr(&operands[1]);
        let found = self.as_scalar(v, ty);
        let flags = i64::from(signed) * (SIGNED_OPERAND | SIGNED_OPERAND << 1);
        let text = "sentinel mismatch: expected ";
        self.panic_operands(text, expected, ", found ", Some(found), flags);
    }

    /// Panics with `msg`, a safety check's message.
    fn panic_with(&mut self, msg: &str) {
        let off = self.m.intern_bytes(msg.as_bytes(), false);
        let ptr = self.b.imm_data(off);
        let len = self.b.imm(msg.len() as i64);
        self.emit_panic(ptr, len);
    }

    /// Whether the floored remainder adds the divisor to the truncated one:
    /// when that is nonzero and its sign, the sign bit of `r_top`, differs
    /// from the divisor's, the sign bit of `b_top`.
    fn mod_needs_divisor(&mut self, r_nz: ValueId, r_top: ValueId, b_top: ValueId) -> ValueId {
        let x = self.b.binop(BinOp::Xor, r_top, b_top);
        let differs = self.b.binop_imm(BinOp::Lt, x, 0);
        self.b.binop(BinOp::And, r_nz, differs)
    }

    /// The divisor of an integer quotient or remainder of `a` by `b` of up
    /// to 64 bits. The safe modes panic on a zero divisor and on a quotient
    /// of the minimum by -1. A remainder by -1 is 0 and divides by 1, as
    /// x86-64 faults on the minimum of 64 bits by -1.
    fn int_divisor(
        &mut self,
        a: ValueId,
        b: ValueId,
        (signed, bits): (bool, u16),
        quotient: bool,
    ) -> ValueId {
        if self.safety && bits > 0 {
            if signed && quotient {
                let min = i64::MIN >> (64 - bits.min(64));
                let is_min = self.b.binop_imm(BinOp::Eq, a, min);
                let by_minus_one = self.b.binop_imm(BinOp::Eq, b, -1);
                let ov = self.b.binop(BinOp::And, is_min, by_minus_one);
                self.check_or_panic(ov, PanicFn::IntegerOverflow);
            }
            let zero = self.b.binop_imm(BinOp::Eq, b, 0);
            self.check_or_panic(zero, PanicFn::DivideByZero);
        }
        if signed && !quotient && bits >= 64 {
            let by_minus_one = self.b.binop_imm(BinOp::Eq, b, -1);
            let one = self.b.imm(1);
            return self.select_i64(by_minus_one, one, b);
        }
        b
    }

    /// The safe-mode checks of an integer quotient or remainder of `a` by
    /// `c` of the type `ty`, wider than 64 bits.
    fn check_wide_division(&mut self, a: &[ValueId], c: &[ValueId], ty: TypeId, quotient: bool) {
        if !self.safety {
            return;
        }
        let (signed, bits) = self.int_bits(ty).unwrap_or((false, 128));
        let ones = const_limbs(&mut self.b, -1, a.len());
        if signed && quotient {
            let min = self.signed_min_limbs(bits, a.len());
            let is_min = cmp_limbs(&mut self.b, BinOp::Eq, a, &min, false);
            let by_minus_one = cmp_limbs(&mut self.b, BinOp::Eq, c, &ones, false);
            let ov = self.b.binop(BinOp::And, is_min, by_minus_one);
            self.check_or_panic(ov, PanicFn::IntegerOverflow);
        }
        let zeros = const_limbs(&mut self.b, 0, c.len());
        let zero = cmp_limbs(&mut self.b, BinOp::Eq, c, &zeros, false);
        self.check_or_panic(zero, PanicFn::DivideByZero);
    }

    /// Whether the optional `ov` of the type `opt_ty` holds a value.
    fn optional_is_some(&mut self, ov: IrVal, opt_ty: TypeId) -> ValueId {
        let TypeKind::Optional(child) = *self.types().get(opt_ty) else {
            return self.b.imm(1);
        };
        if self.types().optional_null_is_zero(child) {
            let p = if self.types().is_slice(child) {
                let addr = self.as_addr(ov, opt_ty);
                self.b.load(addr, self.m.ptr_load_kind())
            } else {
                self.as_scalar(ov, opt_ty)
            };
            return self.b.binop_imm(BinOp::Ne, p, 0);
        }
        let addr = self.as_addr(ov, opt_ty);
        let foff = self.types().optional_flag_offset(child) as i64;
        let faddr = self.b.binop_imm(BinOp::Add, addr, foff);
        let flag = self.b.load(faddr, LoadKind::U8);
        self.b.binop_imm(BinOp::Ne, flag, 0)
    }

    /// Panics when the optional `ov` of the type `opt_ty` is null.
    fn check_non_null(&mut self, ov: IrVal, opt_ty: TypeId) {
        let some = self.optional_is_some(ov, opt_ty);
        let null = self.b.binop_imm(BinOp::Eq, some, 0);
        self.check_or_panic(null, PanicFn::UnwrapNull);
    }

    /// Panics with `msg` unless the integer `ov` of `src_ty` has a value
    /// `dst_ty` holds.
    fn check_int_fits(&mut self, ov: IrVal, src_ty: TypeId, dst_ty: TypeId, msg: PanicFn) {
        let (Some((ss, sb)), Some((ds, db))) =
            (self.types().int_info(src_ty), self.types().int_info(dst_ty))
        else {
            return;
        };
        if db >= sb + u16::from(ds && !ss) && (ss == ds || ds) {
            return;
        }
        let src_wide = sb > 64;
        let fits = if src_wide {
            let addr = self.as_addr(ov, src_ty);
            let a = self.load_int_limbs(addr, src_ty);
            let n = a.len();
            let width = db.min(64 * n as u16);
            let norm = normalize_limbs(&mut self.b, &a, ds, width);
            let same = cmp_limbs(&mut self.b, BinOp::Eq, &a, &norm, false);
            match (ss, ds) {
                (true, false) => {
                    let nonneg = self.b.binop_imm(BinOp::Ge, a[n - 1], 0);
                    self.b.binop(BinOp::And, same, nonneg)
                }
                (false, true) => {
                    let nonneg = self.b.binop_imm(BinOp::Ge, norm[n - 1], 0);
                    self.b.binop(BinOp::And, same, nonneg)
                }
                _ => same,
            }
        } else {
            let v = self.as_scalar(ov, src_ty);
            let norm = if db > 64 {
                v
            } else {
                normalize_int(&mut self.b, v, ds, db)
            };
            let same = self.b.binop(BinOp::Eq, v, norm);
            let sign = match (ss, ds) {
                (true, false) => Some(v),
                (false, true) => Some(norm),
                _ => None,
            };
            match sign {
                Some(s) => {
                    let nonneg = self.b.binop_imm(BinOp::Ge, s, 0);
                    self.b.binop(BinOp::And, same, nonneg)
                }
                None => same,
            }
        };
        let out = self.b.binop_imm(BinOp::Eq, fits, 0);
        self.check_or_panic(out, msg);
    }

    /// Panics unless the integer `ov` of `src_ty` is a value of the enum
    /// `enum_ty`: one its tag type holds and, unless the enum is
    /// non-exhaustive, the value of one of its fields.
    fn check_enum_value(&mut self, ov: IrVal, src_ty: TypeId, enum_ty: TypeId) {
        self.types().assert_resolved(enum_ty);
        let TypeKind::Enum(e) = self.types().get(enum_ty).clone() else {
            return;
        };
        let msg = PanicFn::InvalidEnumValue;
        self.check_int_fits(ov, src_ty, e.backing_ty, msg);
        if e.non_exhaustive {
            return;
        }
        let narrow = |t: TypeId| self.types().int_info(t).is_some_and(|(_, b)| b <= 64);
        let named = if narrow(src_ty) && narrow(e.backing_ty) {
            let v = self.as_scalar(ov, src_ty);
            self.is_named_enum_value(v, &e)
        } else {
            // A value that fits the tag type converts to it unchanged.
            let tag = self.cast_val(HirCastKind::IntToInt, ov, None, src_ty, e.backing_ty);
            let (words, signed) = self.int_words(tag, e.backing_ty);
            self.names_enum_value(&words, signed, enum_ty, &e)
        };
        let out = self.b.binop_imm(BinOp::Eq, named, 0);
        self.check_or_panic(out, msg);
    }

    /// Whether `words`, a value of the tag type of the enum `enum_ty`, is the
    /// value of one of its fields.
    fn names_enum_value(
        &mut self,
        words: &IntWords,
        signed: bool,
        enum_ty: TypeId,
        e: &EnumInfo,
    ) -> ValueId {
        if let &IntWords::Word(v) = words {
            return self.is_named_enum_value(v, e);
        }
        let mut any = self.b.imm(0);
        for f in &e.fields {
            let v = tag_value(self.types(), enum_ty, f.value());
            let eq = self.words_match(words, &v, &v, signed);
            any = self.b.binop(BinOp::Or, any, eq);
        }
        any
    }

    /// Whether `v` is the value of one of the fields of the enum `e`, whose
    /// tag type has at most 64 bits.
    fn is_named_enum_value(&mut self, v: ValueId, e: &EnumInfo) -> ValueId {
        let mut values: Vec<i128> = (e.fields.iter())
            .filter_map(|f| f.value().as_int())
            .collect();
        values.sort_unstable();
        values.dedup();
        match (values.first(), values.last()) {
            (Some(&lo), Some(&hi)) if hi - lo + 1 == values.len() as i128 => {
                let off = self.b.binop_imm(BinOp::Sub, v, lo as i64);
                self.b.binop_imm(BinOp::Ule, off, (hi - lo) as i64)
            }
            _ => {
                let mut any = self.b.imm(0);
                for value in values {
                    let eq = self.b.binop_imm(BinOp::Eq, v, value as i64);
                    any = self.b.binop(BinOp::Or, any, eq);
                }
                any
            }
        }
    }

    /// Panics unless the binary64 `fv` truncates to an integer of `bits`
    /// bits: Zig's bounds are the minimum less one, rounded down, and the
    /// maximum plus one, rounded up, which a NaN passes.
    fn check_int_part(&mut self, fv: ValueId, signed: bool, bits: u16) {
        let (below, above) = match signed {
            false => (-1.0, crate::math::scalbn(1.0, i32::from(bits))),
            true => {
                let m = crate::math::scalbn(1.0, i32::from(bits.max(1)) - 1);
                match bits <= 53 {
                    true => (-m - 1.0, m),
                    false => (f64::from_bits((-m).to_bits() + 1), m),
                }
            }
        };
        let (lo, hi) = (self.emit_f64_imm(below), self.emit_f64_imm(above));
        let low = self.b.binop(BinOp::Fle, fv, lo);
        let high = self.b.binop(BinOp::Fge, fv, hi);
        let out = self.b.binop(BinOp::Or, low, high);
        self.check_or_panic(out, PanicFn::IntegerPartOutOfBounds);
    }

    /// For a zero-bit operand the only legal shift amount is zero.
    fn check_shift_amount(&mut self, amount: ValueId, bits: u16) {
        if self.safety && bits != 0 && !bits.is_power_of_two() {
            let out = self.b.binop_imm(BinOp::Uge, amount, i64::from(bits));
            self.check_or_panic(out, PanicFn::ShiftRhsTooBig);
        }
    }

    /// The alignment of the address a pointer, optional pointer or slice of
    /// the type `ty` holds, whether it may be null, and whether it is a
    /// slice; `None` for one whose element has no run-time bits.
    fn ptr_facts(&self, ty: TypeId) -> Option<(u64, bool, bool)> {
        let t = self.types();
        let (inner, optional) = match t.get(ty) {
            TypeKind::Optional(c) => (*c, true),
            _ => (ty, false),
        };
        let TypeKind::Pointer(p) = t.get(inner) else {
            return None;
        };
        let is_fn = matches!(t.get(p.child), TypeKind::Fn(_));
        if t.is_zero_sized(p.child) && !is_fn {
            return None;
        }
        let align = p.align.map_or_else(|| t.align_of(p.child), u64::from);
        let may_be_null = optional || p.is_allowzero || p.size == PtrSize::C;
        Some((align, may_be_null, p.size == PtrSize::Slice))
    }

    /// The checks of `@ptrCast` and its kin, or with `from_int` of
    /// `@ptrFromInt`: a null address for a result that cannot be null, and
    /// an address the result's alignment does not divide; a slice of no
    /// elements passes both.
    fn check_ptr_cast(&mut self, ov: IrVal, src_ty: TypeId, dst_ty: TypeId, from_int: bool) {
        let Some((dst_align, dst_null, _)) = self.ptr_facts(dst_ty) else {
            return;
        };
        let (src_align, src_null, src_slice) = match from_int {
            true => (1, true, false),
            false => match self.ptr_facts(src_ty) {
                Some(f) => f,
                None => return,
            },
        };
        let (null_check, align_check) = (src_null && !dst_null, dst_align > src_align);
        if !null_check && !align_check {
            return;
        }
        let (addr, empty) = match src_slice {
            true => {
                let ptr_lk = self.m.ptr_load_kind();
                let at = self.as_addr(ov, src_ty);
                let len_at = self.b.binop_imm(BinOp::Add, at, self.m.ptr_size() as i64);
                let len = self.b.load(len_at, ptr_lk);
                (
                    self.b.load(at, ptr_lk),
                    Some(self.b.binop_imm(BinOp::Eq, len, 0)),
                )
            }
            false => (self.as_scalar(ov, src_ty), None),
        };
        let check = |this: &mut Self, bad: ValueId, msg: PanicFn| {
            let bad = match empty {
                Some(e) => {
                    let nonempty = this.b.binop_imm(BinOp::Eq, e, 0);
                    this.b.binop(BinOp::And, bad, nonempty)
                }
                None => bad,
            };
            this.check_or_panic(bad, msg);
        };
        if null_check {
            let null = self.b.binop_imm(BinOp::Eq, addr, 0);
            check(self, null, PanicFn::CastToNull);
        }
        if align_check {
            let low = self.b.binop_imm(BinOp::And, addr, dst_align as i64 - 1);
            let misaligned = self.b.binop_imm(BinOp::Ne, low, 0);
            check(self, misaligned, PanicFn::IncorrectAlignment);
        }
    }

    /// Panics with `msg` when `fail` is nonzero.
    fn check_or_panic(&mut self, fail: ValueId, kind: PanicFn) {
        self.check_or_panic_with(fail, |this| this.raise(kind));
    }

    /// Runs `panic`, which panics, when `fail` is nonzero; nothing when it
    /// is the constant 0, as Sema decides a comptime-known check.
    fn check_or_panic_with(&mut self, fail: ValueId, panic: impl FnOnce(&mut Self)) {
        if self.b.peek_const(fail, 4) == Some(0) {
            return;
        }
        let (bb_fail, bb_ok) = (self.b.new_block(), self.b.new_block());
        self.b.branch_nonzero(fail, bb_fail, bb_ok);
        self.b.switch_to(bb_fail);
        match self.naked {
            true => self.naked_check(None),
            false => panic(self),
        }
        self.b.switch_to(bb_ok);
    }

    /// Runs `check`, an operation's own check: AIR's `add_safe`,
    /// `int_cast_safe` or `int_from_float_safe`.
    fn op_check(&mut self, check: impl FnOnce(&mut Self)) {
        let outer = core::mem::replace(&mut self.in_op_check, true);
        check(self);
        self.in_op_check = outer;
    }

    /// A failed check in a naked function, which has no frame to call the
    /// panic handler from: an operation's own check traps, another is an
    /// error, as Zig's `analyzeCall` reports it.
    fn naked_check(&mut self, kind: Option<PanicFn>) {
        if !self.in_op_check {
            let unreachable = kind == Some(PanicFn::ReachedUnreachable);
            self.m
                .refuse_naked_check(self.f.id, self.file, self.at, unreachable);
        }
        self.trap();
    }

    fn trap(&mut self) {
        let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.b.unreachable();
    }

    /// Panics unless `index` is below `len`, or at most `len` when
    /// `inclusive`, as Zig's `outOfBounds` reports it.
    fn check_index(&mut self, index: ValueId, len: ValueId, inclusive: bool) {
        let op = if inclusive { BinOp::Ugt } else { BinOp::Uge };
        let out = self.b.binop(op, index, len);
        self.check_or_panic_with(out, |this| {
            let args = [
                (IrVal::Scalar(index), TypeId::USIZE),
                (IrVal::Scalar(len), TypeId::USIZE),
            ];
            if this.call_panic_handler(PanicFn::OutOfBounds, &args, None) {
                return;
            }
            this.panic_fmt("index out of bounds: index ", index, ", len ", Some(len));
        });
    }

    fn lower_int_overflow_scalar(
        &mut self,
        op: HirOverflowOp,
        sa: ValueId,
        sb: ValueId,
        signed: bool,
        bits: u16,
    ) -> (ValueId, ValueId) {
        match op {
            HirOverflowOp::Add => {
                let raw = self.b.binop(BinOp::Add, sa, sb);
                let sum = normalize_int(&mut self.b, raw, signed, bits);
                let ov = if bits < 64 {
                    self.b.binop(BinOp::Ne, raw, sum)
                } else if signed {
                    let xa = self.b.binop(BinOp::Xor, sa, sum);
                    let xb = self.b.binop(BinOp::Xor, sb, sum);
                    let both = self.b.binop(BinOp::And, xa, xb);
                    self.b.binop_imm(BinOp::Lt, both, 0)
                } else {
                    self.b.binop(BinOp::Ult, sum, sa)
                };
                (sum, ov)
            }
            HirOverflowOp::Sub => {
                let raw = self.b.binop(BinOp::Sub, sa, sb);
                let diff = normalize_int(&mut self.b, raw, signed, bits);
                let ov = if bits < 64 {
                    self.b.binop(BinOp::Ne, raw, diff)
                } else if signed {
                    let x1 = self.b.binop(BinOp::Xor, sa, sb);
                    let x2 = self.b.binop(BinOp::Xor, sa, diff);
                    let both = self.b.binop(BinOp::And, x1, x2);
                    self.b.binop_imm(BinOp::Lt, both, 0)
                } else {
                    self.b.binop(BinOp::Ult, sa, sb)
                };
                (diff, ov)
            }
            HirOverflowOp::Mul => {
                let raw = self.b.binop(BinOp::Mul, sa, sb);
                let prod = normalize_int(&mut self.b, raw, signed, bits);
                let ov = if bits <= 32 {
                    self.b.binop(BinOp::Ne, raw, prod)
                } else {
                    let hi = self
                        .b
                        .binop(if signed { BinOp::Mulh } else { BinOp::Mulhu }, sa, sb);
                    let exp_hi = if signed {
                        self.b.binop_imm(BinOp::Shr, prod, 63)
                    } else {
                        self.b.imm(0)
                    };
                    let hi_ov = self.b.binop(BinOp::Ne, hi, exp_hi);
                    if bits < 64 {
                        let lo_ov = self.b.binop(BinOp::Ne, raw, prod);
                        self.b.binop(BinOp::Or, lo_ov, hi_ov)
                    } else {
                        hi_ov
                    }
                };
                (prod, ov)
            }
            HirOverflowOp::Shl => {
                // An amount at or past the width shifts every bit out: the
                // result is 0, and it overflows unless the operand is 0.
                let fits = self.b.binop_imm(BinOp::Ult, sb, i64::from(bits));
                let zero = self.b.imm(0);
                let mask = self.b.binop(BinOp::Sub, zero, fits);
                let amt = self.b.binop(BinOp::And, sb, mask);
                let raw = self.b.binop(BinOp::Shl, sa, amt);
                let sh = normalize_int(&mut self.b, raw, signed, bits);
                let back = self
                    .b
                    .binop(if signed { BinOp::Shr } else { BinOp::Shru }, sh, amt);
                let lost = self.b.binop(BinOp::Ne, back, sa);
                let nonzero = self.b.binop_imm(BinOp::Ne, sa, 0);
                let ov = self.b.binop(BinOp::Xor, lost, nonzero);
                let ov = self.b.binop(BinOp::And, ov, mask);
                let ov = self.b.binop(BinOp::Xor, ov, nonzero);
                (self.b.binop(BinOp::And, sh, mask), ov)
            }
        }
    }

    fn lower_overflow_op(
        &mut self,
        op: HirOverflowOp,
        lhs: &HirExpr,
        rhs: &HirExpr,
        tuple_ty: TypeId,
    ) -> IrVal {
        let TypeKind::Struct(s) = self.types().get(tuple_ty).clone() else {
            return IrVal::Void;
        };
        let (f0, f1) = (&s.fields[0], &s.fields[1]);
        let lv = self.lower_operand(lhs, &[rhs]);
        let rv = self.lower_expr(rhs);
        if let TypeKind::Vector(vi) = self.types().get(lhs.ty).clone() {
            let lane = |this: &Self, t: TypeId| match this.types().get(t) {
                TypeKind::Vector(v) => v.child,
                _ => t,
            };
            let b_child = lane(self, rhs.ty);
            let b_vector = b_child != rhs.ty;
            let (aa, ba) = (self.as_addr(lv, lhs.ty), self.as_addr(rv, rhs.ty));
            let dst = self.alloc_temp_addr(tuple_ty);
            let size = self.types().size_of(tuple_ty) as i64;
            self.b
                .mzero(dst, size, self.types().align_of(tuple_ty).max(1) as u32);
            let [ra, oa] = [f0.offset, f1.offset].map(|off| match off {
                0 => dst,
                off => self.b.binop_imm(BinOp::Add, dst, off as i64),
            });
            for i in 0..vi.len {
                let va = self.load_lane(aa, lhs.ty, i);
                let vb = match b_vector {
                    true => self.load_lane(ba, rhs.ty, i),
                    false => self.load_val_from_addr(ba, b_child),
                };
                let (res, ov) = self.overflow_val(op, va, vi.child, vb, b_child);
                let res = match res[..] {
                    [r] => IrVal::Scalar(r),
                    _ => self.store_int_limbs(&res, vi.child),
                };
                self.store_lane(ra, f0.ty, i, res);
                self.store_lane(oa, f1.ty, i, IrVal::Scalar(ov));
            }
            return IrVal::Addr(dst);
        }
        let (res, ov) = self.overflow_val(op, lv, lhs.ty, rv, rhs.ty);
        let dst = self.alloc_temp_addr(tuple_ty);
        let a0 = self.b.binop_imm(BinOp::Add, dst, f0.offset as i64);
        match res[..] {
            [r] => {
                self.b.store(a0, r, store_kind_for(self.types(), f0.ty));
            }
            _ => store_limbs(&mut self.b, a0, &res),
        }
        let a1 = self.b.binop_imm(BinOp::Add, dst, f1.offset as i64);
        self.b.store(a1, ov, StoreKind::I8);
        IrVal::Addr(dst)
    }

    /// `a op c` and its overflow bit, for the operands' values `a` of type
    /// `aty` and `c` of type `cty`: the result's limbs, one for a type of 64
    /// bits or fewer.
    fn overflow_val(
        &mut self,
        op: HirOverflowOp,
        a: IrVal,
        aty: TypeId,
        c: IrVal,
        cty: TypeId,
    ) -> (Limbs, ValueId) {
        if let Some(signed) = self.types().wide_int_signed(aty) {
            let bits = self.types().int_info(aty).map_or(128, |(_, b)| b);
            let n = self.limb_count(aty);
            let a = self.limbs_of(a, aty, n);
            let c = match op {
                HirOverflowOp::Shl => {
                    let amt = self.as_scalar(c, cty);
                    let mut c = const_limbs(&mut self.b, 0, n);
                    c[0] = amt;
                    c
                }
                _ => self.limbs_of(c, cty, n),
            };
            return overflow_limbs(&mut self.b, op, &a, &c, (signed, bits));
        }
        let sa = self.as_scalar(a, aty);
        let sb = self.as_scalar(c, cty);
        let (signed, bits) = self.types().int_info(aty).unwrap_or((false, 64));
        let (res, ov) = self.lower_int_overflow_scalar(op, sa, sb, signed, bits);
        (vec![res], ov)
    }

    /// `a op c` on the integer type `ty` wider than 64 bits: saturated when
    /// `sat`, else panicking on overflow.
    fn wide_overflow_arith(
        &mut self,
        op: HirOverflowOp,
        a: &[ValueId],
        c: &[ValueId],
        ty: TypeId,
        sat: bool,
    ) -> Limbs {
        let (signed, bits) = self.int_bits(ty).unwrap_or((false, 128));
        let (res, ov) = overflow_limbs(&mut self.b, op, a, c, (signed, bits));
        if !sat {
            self.op_check(|this| this.check_or_panic(ov, PanicFn::IntegerOverflow));
            return res;
        }
        let n = a.len();
        let ones = const_limbs(&mut self.b, -1, n);
        let limit = match (signed, op) {
            (false, HirOverflowOp::Sub) => const_limbs(&mut self.b, 0, n),
            (false, _) => normalize_limbs(&mut self.b, &ones, false, bits),
            (true, _) => {
                let max = normalize_limbs(&mut self.b, &ones, false, bits - 1);
                let min = self.signed_min_limbs(bits, n);
                let sign = match op {
                    HirOverflowOp::Mul => self.b.binop(BinOp::Xor, a[n - 1], c[n - 1]),
                    _ => a[n - 1],
                };
                let neg = self.b.binop_imm(BinOp::Lt, sign, 0);
                (min.iter().zip(&max))
                    .map(|(&lo, &hi)| self.select_i64(neg, lo, hi))
                    .collect()
            }
        };
        (limit.iter().zip(&res))
            .map(|(&l, &r)| self.select_i64(ov, l, r))
            .collect()
    }

    /// The least value of a signed integer of `bits` bits, in `n` limbs.
    fn signed_min_limbs(&mut self, bits: u16, n: usize) -> Limbs {
        let ones = const_limbs(&mut self.b, -1, n);
        let max = normalize_limbs(&mut self.b, &ones, false, bits - 1);
        let min = neg_limbs(&mut self.b, &max);
        add_limbs(&mut self.b, &min, &ones)
    }

    /// The integer value `v` of type `ty` in `n` limbs, extended from its
    /// own width.
    fn limbs_of(&mut self, v: IrVal, ty: TypeId, n: usize) -> Limbs {
        if let Some(signed) = self.types().wide_int_signed(ty) {
            let addr = self.as_addr(v, ty);
            let v = self.load_int_limbs(addr, ty);
            self.extend_limbs(&v, signed, n)
        } else {
            let sv = self.as_scalar(v, ty);
            let signed =
                ty == TypeId::COMPTIME_INT || self.types().int_info(ty).is_some_and(|(s, _)| s);
            self.extend_limbs(&[sv], signed, n)
        }
    }

    fn lower_builtin(&mut self, op: HirBuiltinOp, args: &[HirExpr], ty: TypeId) -> IrVal {
        // Vector math/abs/min/max/mulAdd: lower lane-by-lane
        if let TypeKind::Vector(vi) = self.types().get(ty).clone() {
            // An operand's lanes need not have the result's type (`@popCount`).
            let refs: Vec<&HirExpr> = args.iter().collect();
            let vals = self.lower_operands(&refs);
            let mut arg_lanes = Vec::with_capacity(args.len());
            for (a, v) in args.iter().zip(vals) {
                arg_lanes.push((self.as_addr(v, a.ty), a.ty, self.lane_ty(a.ty)));
            }
            let dst = self.alloc_vector_temp(ty);
            for i in 0..vi.len {
                let lanes: Vec<(IrVal, TypeId)> = (arg_lanes.iter())
                    .map(|&(aa, a_ty, child)| match a_ty == child {
                        true => (self.load_val_from_addr(aa, child), child),
                        false => (self.load_lane(aa, a_ty, i), child),
                    })
                    .collect();
                let rv = self.builtin_val(op, &lanes, vi.child);
                self.store_lane(dst, ty, i, rv);
            }
            return IrVal::Addr(dst);
        }

        match op {
            HirBuiltinOp::Memcpy | HirBuiltinOp::Memmove => {
                let dst_v = self.lower_expr(&args[0]);
                let src_v = self.lower_expr(&args[1]);
                let (dst_ptr, dst_len) = self.extract_ptr_and_len(dst_v, args[0].ty);
                let (src_ptr, src_len) = self.extract_ptr_and_len(src_v, args[1].ty);
                let elem_ty = self.types().memory_elem(args[0].ty).unwrap_or(TypeId::U8);
                let esz = self.types().size_of(elem_ty) as i64;
                if let (Some(d), Some(s)) = (dst_len, src_len)
                    && self.safety
                {
                    let differs = self.b.binop(BinOp::Ne, d, s);
                    let msg = PanicFn::CopyLenMismatch;
                    self.check_or_panic(differs, msg);
                }
                let count = src_len.or(dst_len).unwrap_or_else(|| self.b.imm(0));
                let nbytes = if esz == 1 {
                    count
                } else {
                    self.b.binop_imm(BinOp::Mul, count, esz)
                };
                // Zero-bit elements occupy no memory: there is nothing to copy.
                if esz == 0 {
                    return IrVal::Void;
                }
                if op == HirBuiltinOp::Memcpy && self.safety {
                    let dst_end = self.b.binop(BinOp::Add, dst_ptr, nbytes);
                    let src_end = self.b.binop(BinOp::Add, src_ptr, nbytes);
                    let before = self.b.binop(BinOp::Ule, src_end, dst_ptr);
                    let after = self.b.binop(BinOp::Ule, dst_end, src_ptr);
                    let apart = self.b.binop(BinOp::Or, before, after);
                    let alias = self.b.binop_imm(BinOp::Eq, apart, 0);
                    self.check_or_panic(alias, PanicFn::MemcpyAlias);
                }
                let cname = if op == HirBuiltinOp::Memmove {
                    "memmove"
                } else {
                    "memcpy"
                };
                let _ = self.m.emit_c_call(
                    &mut self.b,
                    cname,
                    &[TypeId::USIZE, TypeId::USIZE, TypeId::USIZE],
                    TypeId::USIZE,
                    vec![dst_ptr, src_ptr, nbytes],
                    FpMask::EMPTY,
                    None,
                );
                IrVal::Void
            }
            HirBuiltinOp::Memset => {
                let dst_v = self.lower_expr(&args[0]);
                let val_v = self.lower_expr(&args[1]);
                let (dst_ptr, dst_len) = self.extract_ptr_and_len(dst_v, args[0].ty);
                let count = dst_len.unwrap_or_else(|| self.b.imm(0));
                self.fill_elems(dst_ptr, count, val_v, args[1].ty);
                IrVal::Void
            }
            HirBuiltinOp::Panic => {
                let ptr_lk = self.m.ptr_load_kind();
                let msg_v = self.lower_expr(&args[0]);
                let maddr = self.as_addr(msg_v, args[0].ty);
                let mptr = self.b.load(maddr, ptr_lk);
                let mlen_addr = self
                    .b
                    .binop_imm(BinOp::Add, maddr, self.m.ptr_size() as i64);
                let mlen = self.b.load(mlen_addr, ptr_lk);
                self.emit_panic(mptr, mlen);
                self.terminated = true;
                IrVal::Void
            }
            HirBuiltinOp::CheckSlice => {
                if self.safety {
                    let v: Vec<ValueId> = (args.iter())
                        .map(|a| {
                            let v = self.lower_expr(a);
                            self.as_scalar(v, a.ty)
                        })
                        .collect();
                    let late = self.b.binop(BinOp::Ugt, v[0], v[1]);
                    self.check_or_panic_with(late, |this| {
                        let kind = PanicFn::StartGreaterThanEnd;
                        let args = [
                            (IrVal::Scalar(v[0]), TypeId::USIZE),
                            (IrVal::Scalar(v[1]), TypeId::USIZE),
                        ];
                        if this.call_panic_handler(kind, &args, None) {
                            return;
                        }
                        let text = " is larger than end index ";
                        this.panic_fmt("start index ", v[0], text, Some(v[1]));
                    });
                    if let Some(&len) = v.get(3) {
                        self.check_index(v[2], len, true);
                    }
                }
                IrVal::Void
            }
            HirBuiltinOp::CheckErrorCode => {
                if self.safety {
                    let v = self.lower_expr(&args[0]);
                    let code = self.as_scalar(v, args[0].ty);
                    let flag = |a: &HirExpr| matches!(a.kind, HirExprKind::Bool(true));
                    let ok = if flag(&args[2]) {
                        let index = self.b.binop_imm(BinOp::Sub, code, 1);
                        let count = self.m.hir.errors.len() as i64;
                        self.b.binop_imm(BinOp::Ult, index, count)
                    } else {
                        let none = self.b.binop_imm(BinOp::Eq, code, 0);
                        let mut ok = match flag(&args[1]) {
                            true => none,
                            false => self.b.imm(0),
                        };
                        for a in &args[3..] {
                            if let HirExprKind::Int(c) = a.kind {
                                let eq = self.b.binop_imm(BinOp::Eq, code, c as i64);
                                ok = self.b.binop(BinOp::Or, ok, eq);
                            }
                        }
                        ok
                    };
                    let bad = self.b.binop_imm(BinOp::Eq, ok, 0);
                    self.check_or_panic(bad, PanicFn::InvalidErrorCode);
                }
                IrVal::Void
            }
            HirBuiltinOp::CheckSentinel => {
                if self.safety {
                    let v = self.lower_expr(&args[0]);
                    let differs = self.as_scalar(v, TypeId::BOOL);
                    self.check_or_panic_with(differs, |this| this.sentinel_mismatch(&args[1..]));
                }
                IrVal::Void
            }
            HirBuiltinOp::CheckForLens => {
                if self.safety {
                    let v = self.lower_expr(&args[0]);
                    let first = self.as_scalar(v, args[0].ty);
                    for a in &args[1..] {
                        let v = self.lower_expr(a);
                        let len = self.as_scalar(v, a.ty);
                        let differs = self.b.binop(BinOp::Ne, first, len);
                        let msg = PanicFn::ForLenMismatch;
                        self.check_or_panic(differs, msg);
                    }
                }
                IrVal::Void
            }
            HirBuiltinOp::SetRuntimeSafety => {
                if let HirExprKind::Bool(on) = args[0].kind {
                    self.safety = on;
                }
                IrVal::Void
            }
            HirBuiltinOp::Trap => {
                let _ = self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
                self.b.unreachable();
                self.terminated = true;
                IrVal::Void
            }
            HirBuiltinOp::Fence => IrVal::Void,
            HirBuiltinOp::ReturnAddress => IrVal::Scalar(if self.m.target.is_wasm() {
                self.b.imm(0)
            } else {
                self.b
                    .intrinsic(Intrinsic::ReturnAddress as i64, Vec::new())
            }),
            HirBuiltinOp::FrameAddress => {
                IrVal::Scalar(self.b.intrinsic(Intrinsic::FrameAddress as i64, Vec::new()))
            }
            HirBuiltinOp::ErrorName => {
                let psz = self.m.ptr_size();
                let stride = (2 * psz) as i64;
                let ev = self.lower_expr(&args[0]);
                let code = self.as_scalar(ev, args[0].ty);
                let (toff, count) = self.m.ensure_error_name_table();
                let clamped_hi = self.b.binop_imm(BinOp::Ult, code, count as i64);
                let zero = self.b.imm(0);
                let idx = self.emit_select_scalar(clamped_hi, code, zero, TypeId::USIZE);
                let off = self.b.binop_imm(BinOp::Mul, idx, stride);
                let base = self.b.imm_data(toff);
                let entry = self.b.binop(BinOp::Add, base, off);
                let dst = self.alloc_temp_addr(ty);
                self.b.mcpy(dst, entry, stride, psz as u32);
                IrVal::Addr(dst)
            }
            HirBuiltinOp::UnwrapErrorPanic => {
                let ev = self.lower_expr(&args[0]);
                let code = self.as_scalar(ev, args[0].ty);
                if !self.safety {
                    self.b.unreachable();
                } else if !self.call_panic_handler(
                    PanicFn::UnwrapError,
                    &[(IrVal::Scalar(code), args[0].ty)],
                    None,
                ) {
                    let stride = (2 * self.m.ptr_size()) as i64;
                    let ptr_lk = self.m.ptr_load_kind();
                    let (toff, count) = self.m.ensure_error_name_table();
                    let known = self.b.binop_imm(BinOp::Ult, code, count as i64);
                    let zero = self.b.imm(0);
                    let idx = self.emit_select_scalar(known, code, zero, TypeId::USIZE);
                    let off = self.b.binop_imm(BinOp::Mul, idx, stride);
                    let table = self.b.imm_data(toff);
                    let entry = self.b.binop(BinOp::Add, table, off);
                    let name = self.b.load(entry, ptr_lk);
                    let text = "attempt to unwrap error: ";
                    self.panic_operands(text, name, "", None, STR_OPERAND);
                }
                self.terminated = true;
                IrVal::Void
            }
            HirBuiltinOp::TagName => {
                let ev = self.lower_expr(&args[0]);
                let (tag, signed) = match self.types().get(args[0].ty).clone() {
                    TypeKind::Union(u) => {
                        let addr = self.as_addr(ev, args[0].ty);
                        let taddr = self.b.binop_imm(BinOp::Add, addr, u.tag_offset as i64);
                        let tt = u.tag_ty.unwrap_or(TypeId::U32);
                        let tv = self.load_val_from_addr(taddr, tt);
                        self.int_words(tv, tt)
                    }
                    _ => self.int_words(ev, args[0].ty),
                };
                self.types().assert_resolved(args[0].ty);
                let ety = args[0].ty;
                let types = self.types();
                let variants: Vec<(BigInt, String)> = match types.get(ety) {
                    TypeKind::Enum(e) => (e.fields.iter())
                        .map(|f| (tag_value(types, ety, f.value()), f.name.clone()))
                        .collect(),
                    TypeKind::Union(u) => match u.tag_ty {
                        Some(t) => (u.fields.iter())
                            .map(|f| (tag_value(types, t, f.tag()), f.name.clone()))
                            .collect(),
                        None => Vec::new(),
                    },
                    _ => Vec::new(),
                };
                let dst = self.alloc_temp_addr(ty);
                let bb_done = self.b.new_block();
                let psz = self.m.ptr_size() as i64;
                let ptr_sk = self.m.ptr_store_kind();
                for (val, name) in variants {
                    let eq = self.words_match(&tag, &val, &val, signed);
                    let bb_hit = self.b.new_block();
                    let bb_next = self.b.new_block();
                    self.b.branch_nonzero(eq, bb_hit, bb_next);
                    self.b.switch_to(bb_hit);
                    let soff = self.m.intern_bytes(name.as_bytes(), true);
                    let sptr = self.b.imm_data(soff);
                    let slen = self.b.imm(name.len() as i64);
                    self.b.store(dst, sptr, ptr_sk);
                    let laddr = self.b.binop_imm(BinOp::Add, dst, psz);
                    self.b.store(laddr, slen, ptr_sk);
                    self.b.jmp(bb_done);
                    self.b.switch_to(bb_next);
                }
                let empty_off = self.m.intern_bytes(b"", true);
                let eptr = self.b.imm_data(empty_off);
                let elen = self.b.imm(0);
                self.b.store(dst, eptr, ptr_sk);
                let laddr = self.b.binop_imm(BinOp::Add, dst, psz);
                self.b.store(laddr, elen, ptr_sk);
                self.b.jmp(bb_done);
                self.b.switch_to(bb_done);
                IrVal::Addr(dst)
            }
            _ => {
                let refs: Vec<&HirExpr> = args.iter().collect();
                let vals = self.lower_operands(&refs);
                let ops: Vec<(IrVal, TypeId)> =
                    vals.into_iter().zip(refs.iter().map(|a| a.ty)).collect();
                self.builtin_val(op, &ops, ty)
            }
        }
    }

    /// `op` on the operands' values `args`, each with its type, giving a
    /// value of type `ty`.
    fn builtin_val(&mut self, op: HirBuiltinOp, args: &[(IrVal, TypeId)], ty: TypeId) -> IrVal {
        // `@shlExact` and `@shrExact` on an integer wider than 64 bits.
        if let Some(in_ty) = args.first().map(|a| a.1)
            && let Some(signed) = self.types().wide_int_signed(in_ty)
            && matches!(op, HirBuiltinOp::ShlExact | HirBuiltinOp::ShrExact)
        {
            let bits = self.types().int_info(in_ty).map_or(128, |(_, b)| b);
            let a = self.limbs_of(args[0].0, in_ty, self.limb_count(in_ty));
            let amt = self.as_scalar(args[1].0, args[1].1);
            self.check_shift_amount(amt, bits);
            let res = if op == HirBuiltinOp::ShlExact {
                let mut c = const_limbs(&mut self.b, 0, a.len());
                c[0] = amt;
                let ov_op = HirOverflowOp::Shl;
                let (res, ov) = overflow_limbs(&mut self.b, ov_op, &a, &c, (signed, bits));
                if self.safety {
                    self.check_or_panic(ov, PanicFn::ShlOverflow);
                }
                res
            } else {
                let res = shr_limbs(&mut self.b, &a, amt, signed);
                if self.safety {
                    let back = shl_limbs(&mut self.b, &res, amt);
                    let lost = cmp_limbs(&mut self.b, BinOp::Ne, &back, &a, false);
                    self.check_or_panic(lost, PanicFn::ShrOverflow);
                }
                res
            };
            return self.store_int_limbs(&res, ty);
        }

        // 128-bit integer builtins (`@divTrunc`, `@divExact`, `@divFloor`, `@rem`, `@mod`, `@abs`, `@min`, `@max`).
        if let Some(in_ty) = args.first().map(|a| a.1)
            && let Some(signed) = self.types().wide_int_signed(in_ty)
            && self.types().wide_int_signed(ty).is_some()
            && matches!(
                op,
                HirBuiltinOp::DivExact
                    | HirBuiltinOp::DivTrunc
                    | HirBuiltinOp::Rem
                    | HirBuiltinOp::DivFloor
                    | HirBuiltinOp::DivCeil
                    | HirBuiltinOp::Mod
                    | HirBuiltinOp::Abs
                    | HirBuiltinOp::Min
                    | HirBuiltinOp::Max
            )
        {
            let n = self.limb_count(in_ty);
            let a = self.limbs_of(args[0].0, in_ty, n);
            let quotient = !matches!(op, HirBuiltinOp::Rem | HirBuiltinOp::Mod);
            let divisor = match op {
                HirBuiltinOp::Abs | HirBuiltinOp::Min | HirBuiltinOp::Max => None,
                _ => Some(self.limbs_of(args[1].0, args[1].1, n)),
            };
            if let Some(c) = &divisor {
                self.check_wide_division(&a, c, in_ty, quotient);
            }
            let b = divisor.unwrap_or_else(|| a.clone());
            let top = |v: &[ValueId]| v[v.len() - 1];
            let res = match op {
                HirBuiltinOp::DivExact | HirBuiltinOp::DivTrunc => {
                    let q = self.divmod_limbs(&a, &b, signed, false);
                    if op == HirBuiltinOp::DivExact && self.safety {
                        let back = mul_limbs(&mut self.b, &q, &b);
                        let inexact = cmp_limbs(&mut self.b, BinOp::Ne, &back, &a, false);
                        self.check_or_panic(inexact, PanicFn::ExactDivisionRemainder);
                    }
                    q
                }
                HirBuiltinOp::Rem => self.divmod_limbs(&a, &b, signed, true),
                HirBuiltinOp::DivFloor if !signed => self.divmod_limbs(&a, &b, false, false),
                HirBuiltinOp::DivFloor => {
                    let q = self.divmod_limbs(&a, &b, true, false);
                    let r = self.divmod_limbs(&a, &b, true, true);
                    let r_nz = self.limbs_nonzero(&r);
                    let sx = self.b.binop(BinOp::Xor, top(&a), top(&b));
                    let diff = self.b.binop_imm(BinOp::Lt, sx, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff);
                    let adj = self.extend_limbs(&[adj], false, n);
                    sub_limbs(&mut self.b, &q, &adj)
                }
                HirBuiltinOp::DivCeil => {
                    let q = self.divmod_limbs(&a, &b, signed, false);
                    let r = self.divmod_limbs(&a, &b, signed, true);
                    let r_nz = self.limbs_nonzero(&r);
                    let adj = if signed {
                        let sx = self.b.binop(BinOp::Xor, top(&a), top(&b));
                        let same = self.b.binop_imm(BinOp::Ge, sx, 0);
                        self.b.binop(BinOp::And, r_nz, same)
                    } else {
                        r_nz
                    };
                    let adj = self.extend_limbs(&[adj], false, n);
                    add_limbs(&mut self.b, &q, &adj)
                }
                HirBuiltinOp::Mod if !signed => self.divmod_limbs(&a, &b, false, true),
                HirBuiltinOp::Mod => {
                    let r = self.divmod_limbs(&a, &b, true, true);
                    let r_nz = self.limbs_nonzero(&r);
                    let fix = self.mod_needs_divisor(r_nz, top(&r), top(&b));
                    let r_plus = add_limbs(&mut self.b, &r, &b);
                    self.select_limbs(fix, &r_plus, &r)
                }
                HirBuiltinOp::Abs if !signed => a,
                HirBuiltinOp::Abs => {
                    let is_neg = self.b.binop_imm(BinOp::Lt, top(&a), 0);
                    let na = neg_limbs(&mut self.b, &a);
                    self.select_limbs(is_neg, &na, &a)
                }
                HirBuiltinOp::Min | HirBuiltinOp::Max => {
                    let mut cur = a;
                    let cmp_op = match (op, signed) {
                        (HirBuiltinOp::Min, true) => BinOp::Lt,
                        (HirBuiltinOp::Min, false) => BinOp::Ult,
                        (HirBuiltinOp::Max, true) => BinOp::Gt,
                        _ => BinOp::Ugt,
                    };
                    for &(v, t) in &args[1..] {
                        let b = self.limbs_of(v, t, n);
                        let take_b = cmp_limbs(&mut self.b, cmp_op, &b, &cur, signed);
                        cur = self.select_limbs(take_b, &b, &cur);
                    }
                    cur
                }
                _ => a,
            };
            return self.store_int_limbs(&res, ty);
        }
        if let Some(in_ty) = args.first().map(|a| a.1)
            && let Some(signed) = self.types().wide_int_signed(in_ty)
            && matches!(
                op,
                HirBuiltinOp::PopCount
                    | HirBuiltinOp::Clz
                    | HirBuiltinOp::Ctz
                    | HirBuiltinOp::ByteSwap
                    | HirBuiltinOp::BitReverse
            )
        {
            let bits = self.types().bit_size_of(in_ty) as u16;
            let a = self.limbs_of(args[0].0, in_ty, self.limb_count(in_ty));
            return self.emit_bits_limbs(op, &a, signed, bits, ty);
        }

        if Self::soft_builtin_covers(op) && args.first().is_some_and(|a| self.is_soft_float(a.1)) {
            let vals: Vec<IrVal> = args.iter().map(|a| a.0).collect();
            return self.soft_builtin(op, &vals, args[0].1);
        }
        let scalars: Vec<ValueId> = args.iter().map(|&(v, t)| self.as_scalar(v, t)).collect();
        let in_ty = args.first().map_or(ty, |a| a.1);
        IrVal::Scalar(self.emit_scalar_builtin(op, &scalars, in_ty, ty))
    }

    fn extract_ptr_and_len(&mut self, val: IrVal, ty: TypeId) -> (ValueId, Option<ValueId>) {
        match self.types().get(ty).clone() {
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                let ptr_lk = self.m.ptr_load_kind();
                let addr = self.as_addr(val, ty);
                let ptr = self.b.load(addr, ptr_lk);
                let laddr = self.b.binop_imm(BinOp::Add, addr, self.m.ptr_size() as i64);
                let len = self.b.load(laddr, ptr_lk);
                (ptr, Some(len))
            }
            TypeKind::Pointer(p) if p.size == PtrSize::One => {
                let ptr = self.as_scalar(val, ty);
                let len = match self.types().get(p.child) {
                    TypeKind::Array(a) => Some(self.b.imm(a.len as i64)),
                    _ => None,
                };
                (ptr, len)
            }
            TypeKind::Array(a) => {
                let ptr = self.as_addr(val, ty);
                (ptr, Some(self.b.imm(a.len as i64)))
            }
            _ => (self.as_scalar(val, ty), None),
        }
    }

    /// `@popCount`, `@clz`, `@ctz`, `@byteSwap` or `@bitReverse` of the
    /// `bits`-bit integer `(lo, hi)`, `64 < bits <= 128`.
    /// `@popCount`, `@clz`, `@ctz`, `@byteSwap` or `@bitReverse` of the
    /// integer `a` of `bits` bits, wider than 64.
    fn emit_bits_limbs(
        &mut self,
        op: HirBuiltinOp,
        a: &[ValueId],
        signed: bool,
        bits: u16,
        ty: TypeId,
    ) -> IrVal {
        let a = normalize_limbs(&mut self.b, a, false, bits);
        let n = a.len();
        let width = 64 * n as i64;
        match op {
            HirBuiltinOp::PopCount => {
                let mut sum = self.b.imm(0);
                for &l in &a {
                    let c = self.b.bit_count(BitCountOp::Popcount, l, 8);
                    sum = self.b.binop(BinOp::Add, sum, c);
                }
                return IrVal::Scalar(sum);
            }
            // The count at the highest nonzero limb, less the limbs' bits
            // above the type's; a count over a zero word is 64.
            HirBuiltinOp::Clz => {
                let res = clz_limbs(&mut self.b, &a);
                let res = self.b.binop_imm(BinOp::Sub, res, width - i64::from(bits));
                return IrVal::Scalar(res);
            }
            HirBuiltinOp::Ctz => {
                let mut res = self.b.imm(i64::from(bits));
                for (i, &l) in a.iter().enumerate().rev() {
                    let c = self.b.bit_count(BitCountOp::Ctz, l, 8);
                    let cand = self.b.binop_imm(BinOp::Add, c, 64 * i as i64);
                    let nz = self.b.binop_imm(BinOp::Ne, l, 0);
                    res = self.select_i64(nz, cand, res);
                }
                return IrVal::Scalar(res);
            }
            _ => {}
        }
        let rev: Limbs = (a.iter().rev())
            .map(|&l| match op {
                HirBuiltinOp::ByteSwap => self.b.bswap(l, 8),
                _ => bit_reverse_64(&mut self.b, l),
            })
            .collect();
        let amt = self.b.imm(width - i64::from(bits));
        let r = shr_limbs(&mut self.b, &rev, amt, false);
        let r = normalize_limbs(&mut self.b, &r, signed, bits);
        let dst = self.alloc_temp_addr(ty);
        store_limbs(&mut self.b, dst, &r);
        IrVal::Addr(dst)
    }

    /// Unsigned or signed division or remainder of `a` by `c`.
    fn divmod_limbs(&mut self, a: &[ValueId], c: &[ValueId], signed: bool, rem: bool) -> Limbs {
        match signed {
            true => sdivmod_limbs(&mut self.b, a, c, rem),
            false => udivmod_limbs(&mut self.b, a, c, rem),
        }
    }

    /// Whether any limb of `v` is nonzero.
    fn limbs_nonzero(&mut self, v: &[ValueId]) -> ValueId {
        let zero = const_limbs(&mut self.b, 0, v.len());
        cmp_limbs(&mut self.b, BinOp::Ne, v, &zero, false)
    }

    /// `t` when `cond` is nonzero, else `f`, limb by limb.
    fn select_limbs(&mut self, cond: ValueId, t: &[ValueId], f: &[ValueId]) -> Limbs {
        (t.iter().zip(f))
            .map(|(&x, &y)| self.select_i64(cond, x, y))
            .collect()
    }

    fn emit_scalar_builtin(
        &mut self,
        op: HirBuiltinOp,
        args: &[ValueId],
        in_ty: TypeId,
        ret_ty: TypeId,
    ) -> ValueId {
        // An `f16` is held as its bits: the operation runs on the operands
        // widened to `f32`, exactly, and its result is rounded back.
        if self.types().float_bits(in_ty) == Some(16) {
            let wide: Vec<ValueId> = args.iter().map(|&a| self.emit_f16_to_f32(a)).collect();
            let half = self.types().float_bits(ret_ty) == Some(16);
            let ret = if half { TypeId::F32 } else { ret_ty };
            let r = self.emit_scalar_builtin(op, &wide, TypeId::F32, ret);
            return if half { self.emit_f32_to_f16(r) } else { r };
        }
        // An `f80` or `f128` scalar is held as an `f64`.
        if self.types().wide_float_bits(in_ty).is_some() {
            let ret = match self.types().wide_float_bits(ret_ty) {
                Some(_) => TypeId::F64,
                None => ret_ty,
            };
            return self.emit_scalar_builtin(op, args, TypeId::F64, ret);
        }
        let is_f32 = self.types().float_bits(in_ty) == Some(32);
        let is_float = self.types().is_float(in_ty);
        let quotient = match op {
            HirBuiltinOp::DivExact
            | HirBuiltinOp::DivTrunc
            | HirBuiltinOp::DivFloor
            | HirBuiltinOp::DivCeil => Some(true),
            HirBuiltinOp::Rem | HirBuiltinOp::Mod => Some(false),
            _ => None,
        };
        let divided;
        let args = match (quotient, self.types().int_info(in_ty)) {
            (Some(quotient), Some(int)) if !is_float => {
                divided = [args[0], self.int_divisor(args[0], args[1], int, quotient)];
                &divided[..]
            }
            _ => args,
        };
        match op {
            _ if is_float && self.builtin_routine(op, in_ty).is_some() => {
                let name = self.builtin_routine(op, in_ty).unwrap_or_default();
                let a: Vec<(IrVal, TypeId)> =
                    args.iter().map(|&v| (IrVal::Scalar(v), in_ty)).collect();
                let r = self.call_routine(&name, &a, in_ty);
                let r = self.as_scalar(r, in_ty);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::WasmMemorySize => self
                .b
                .intrinsic(Intrinsic::WasmMemorySize as i64, args.to_vec()),
            HirBuiltinOp::WasmMemoryGrow => {
                // memory.grow returns all ones on failure, -1 in Zig's isize.
                let pages = self
                    .b
                    .intrinsic(Intrinsic::WasmMemoryGrow as i64, args.to_vec());
                let bits = self.types().bit_size_of(ret_ty) as u16;
                normalize_int(&mut self.b, pages, true, bits)
            }
            HirBuiltinOp::Sqrt | HirBuiltinOp::Floor | HirBuiltinOp::Ceil | HirBuiltinOp::Trunc => {
                let intr = match (op, is_f32) {
                    (HirBuiltinOp::Sqrt, true) => Intrinsic::Sqrtf,
                    (HirBuiltinOp::Sqrt, false) => Intrinsic::Sqrt,
                    (HirBuiltinOp::Floor, true) => Intrinsic::Floorf,
                    (HirBuiltinOp::Floor, false) => Intrinsic::Floor,
                    (HirBuiltinOp::Ceil, true) => Intrinsic::Ceilf,
                    (HirBuiltinOp::Ceil, false) => Intrinsic::Ceil,
                    (HirBuiltinOp::Trunc, true) => Intrinsic::Truncf,
                    _ => Intrinsic::Trunc,
                };
                let r = self.b.intrinsic(intr as i64, vec![args[0]]);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            _ if op.float_routine().is_some() && is_float => {
                let family = op.float_routine().unwrap_or_default();
                let bits = self.types().float_bits(in_ty).unwrap_or(64);
                let arg = [(IrVal::Scalar(args[0]), in_ty)];
                let r = self.call_routine(&format!("{family}_f{bits}"), &arg, in_ty);
                let r = self.as_scalar(r, in_ty);
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::Sin
            | HirBuiltinOp::Cos
            | HirBuiltinOp::Tan
            | HirBuiltinOp::Exp
            | HirBuiltinOp::Exp2
            | HirBuiltinOp::Log
            | HirBuiltinOp::Log2
            | HirBuiltinOp::Log10
            | HirBuiltinOp::Round => {
                let cname = match (op, is_f32) {
                    (HirBuiltinOp::Sin, true) => "sinf",
                    (HirBuiltinOp::Sin, false) => "sin",
                    (HirBuiltinOp::Cos, true) => "cosf",
                    (HirBuiltinOp::Cos, false) => "cos",
                    (HirBuiltinOp::Tan, true) => "tanf",
                    (HirBuiltinOp::Tan, false) => "tan",
                    (HirBuiltinOp::Exp, true) => "expf",
                    (HirBuiltinOp::Exp, false) => "exp",
                    (HirBuiltinOp::Exp2, true) => "exp2f",
                    (HirBuiltinOp::Exp2, false) => "exp2",
                    (HirBuiltinOp::Log, true) => "logf",
                    (HirBuiltinOp::Log, false) => "log",
                    (HirBuiltinOp::Log2, true) => "log2f",
                    (HirBuiltinOp::Log2, false) => "log2",
                    (HirBuiltinOp::Log10, true) => "log10f",
                    (HirBuiltinOp::Log10, false) => "log10",
                    (HirBuiltinOp::Round, true) => "roundf",
                    _ => "round",
                };
                let mut mask = FpMask::EMPTY;
                mask.set(0);
                let mut widths = ArgWidths::default();
                widths.set(0, if is_f32 { 4 } else { 8 });
                let r = self.m.emit_c_call(
                    &mut self.b,
                    cname,
                    &[in_ty],
                    ret_ty,
                    vec![args[0]],
                    mask,
                    Some(widths),
                );
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::MulAdd => {
                let r = if self.m.target.is_wasm() {
                    let prod = self.b.binop(BinOp::Fmul, args[0], args[1]);
                    let prod = if is_f32 { self.b.mark_f32(prod) } else { prod };
                    self.b.binop(BinOp::Fadd, prod, args[2])
                } else {
                    self.b.fma(args[0], args[1], args[2], false, false)
                };
                if is_f32 { self.b.mark_f32(r) } else { r }
            }
            HirBuiltinOp::Abs => {
                if is_float {
                    let intr = if is_f32 {
                        Intrinsic::Fabsf
                    } else {
                        Intrinsic::Fabs
                    };
                    let r = self.b.intrinsic(intr as i64, vec![args[0]]);
                    if is_f32 { self.b.mark_f32(r) } else { r }
                } else if self.types().int_info(in_ty).is_some_and(|(s, _)| !s) {
                    args[0]
                } else {
                    let neg = self.b.neg(args[0]);
                    let is_neg = self.b.binop_imm(BinOp::Lt, args[0], 0);
                    self.emit_select_scalar(is_neg, neg, args[0], ret_ty)
                }
            }
            HirBuiltinOp::Min | HirBuiltinOp::Max => {
                let want_min = op == HirBuiltinOp::Min;
                let mut acc = args[0];
                for &cur in &args[1..] {
                    let cmp = if is_float {
                        self.float_min_max_takes(want_min, cur, acc)
                    } else {
                        let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                        let bop = match (want_min, signed) {
                            (true, true) => BinOp::Lt,
                            (true, false) => BinOp::Ult,
                            (false, true) => BinOp::Gt,
                            (false, false) => BinOp::Ugt,
                        };
                        self.b.binop(bop, cur, acc)
                    };
                    acc = self.emit_select_scalar(cmp, cur, acc, ret_ty);
                }
                acc
            }
            HirBuiltinOp::Clz | HirBuiltinOp::Ctz | HirBuiltinOp::PopCount => {
                let bits = self.types().bit_size_of(in_ty).clamp(1, 64) as u8;
                let masked = if bits < 64 {
                    let mask = ((1u64 << bits) - 1) as i64;
                    self.b.binop_imm(BinOp::And, args[0], mask)
                } else {
                    args[0]
                };
                match op {
                    HirBuiltinOp::PopCount => self.b.bit_count(BitCountOp::Popcount, masked, 8),
                    HirBuiltinOp::Clz => {
                        let raw = self.b.bit_count(BitCountOp::Clz, masked, 8);
                        let extra = i64::from(64 - bits);
                        if extra > 0 {
                            self.b.binop_imm(BinOp::Sub, raw, extra)
                        } else {
                            raw
                        }
                    }
                    HirBuiltinOp::Ctz => {
                        let inp = if bits < 64 {
                            let top = (1u64 << bits) as i64;
                            self.b.binop_imm(BinOp::Or, masked, top)
                        } else {
                            masked
                        };
                        self.b.bit_count(BitCountOp::Ctz, inp, 8)
                    }
                    _ => unreachable!(),
                }
            }
            // The swapped or reversed register keeps the type's bits at its top.
            HirBuiltinOp::ByteSwap | HirBuiltinOp::BitReverse => {
                let bits = self.types().bit_size_of(in_ty).min(64) as u16;
                let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                let (r, width) = match op {
                    _ if bits <= 8 && op == HirBuiltinOp::ByteSwap => return args[0],
                    HirBuiltinOp::ByteSwap => {
                        let w = bits.div_ceil(8).next_power_of_two() as u8;
                        (self.b.bswap(args[0], w), u16::from(w) * 8)
                    }
                    _ => (bit_reverse_64(&mut self.b, args[0]), 64),
                };
                if bits == 0 {
                    return self.b.imm(0);
                }
                let r = if bits < width {
                    self.b.binop_imm(BinOp::Shru, r, i64::from(width - bits))
                } else {
                    r
                };
                normalize_int(&mut self.b, r, signed, bits)
            }
            HirBuiltinOp::DivExact | HirBuiltinOp::DivTrunc => {
                if is_float {
                    let q = self.b.binop(BinOp::Fdiv, args[0], args[1]);
                    let q = if is_f32 { self.b.mark_f32(q) } else { q };
                    self.emit_scalar_builtin(HirBuiltinOp::Trunc, &[q], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    let q = self.b.binop(
                        if signed { BinOp::Div } else { BinOp::Divu },
                        args[0],
                        args[1],
                    );
                    if op == HirBuiltinOp::DivExact && self.safety {
                        let back = self.b.binop(BinOp::Mul, q, args[1]);
                        let inexact = self.b.binop(BinOp::Ne, back, args[0]);
                        self.check_or_panic(inexact, PanicFn::ExactDivisionRemainder);
                    }
                    q
                }
            }
            HirBuiltinOp::Rem => {
                if is_float {
                    self.emit_scalar_binary(HirBinOp::Rem, args[0], args[1], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    self.b.binop(
                        if signed { BinOp::Mod } else { BinOp::Modu },
                        args[0],
                        args[1],
                    )
                }
            }
            HirBuiltinOp::DivFloor => {
                if is_float {
                    let q = self.b.binop(BinOp::Fdiv, args[0], args[1]);
                    let q = if is_f32 { self.b.mark_f32(q) } else { q };
                    self.emit_scalar_builtin(HirBuiltinOp::Floor, &[q], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    if !signed {
                        return self.b.binop(BinOp::Divu, args[0], args[1]);
                    }
                    // Signed floor div: q = a / b; r = a % b; if (r != 0 && (a ^ b) < 0) q -= 1;
                    let q = self.b.binop(BinOp::Div, args[0], args[1]);
                    let r = self.b.binop(BinOp::Mod, args[0], args[1]);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let x = self.b.binop(BinOp::Xor, args[0], args[1]);
                    let diff_sign = self.b.binop_imm(BinOp::Lt, x, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                    self.b.binop(BinOp::Sub, q, adj)
                }
            }
            HirBuiltinOp::DivCeil => {
                if is_float {
                    let q = self.b.binop(BinOp::Fdiv, args[0], args[1]);
                    let q = if is_f32 { self.b.mark_f32(q) } else { q };
                    self.emit_scalar_builtin(HirBuiltinOp::Ceil, &[q], in_ty, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    let (div, rem) = if signed {
                        (BinOp::Div, BinOp::Mod)
                    } else {
                        (BinOp::Divu, BinOp::Modu)
                    };
                    // q = a / b; r = a % b; q += r != 0 && (unsigned || (a ^ b) >= 0).
                    let q = self.b.binop(div, args[0], args[1]);
                    let r = self.b.binop(rem, args[0], args[1]);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let adj = if signed {
                        let x = self.b.binop(BinOp::Xor, args[0], args[1]);
                        let same_sign = self.b.binop_imm(BinOp::Ge, x, 0);
                        self.b.binop(BinOp::And, r_nz, same_sign)
                    } else {
                        r_nz
                    };
                    self.b.binop(BinOp::Add, q, adj)
                }
            }
            HirBuiltinOp::Mod => {
                if is_float {
                    let r = self.emit_scalar_binary(HirBinOp::Rem, args[0], args[1], in_ty, ret_ty);
                    let z = if is_f32 {
                        self.emit_f32_imm(0.0)
                    } else {
                        self.emit_f64_imm(0.0)
                    };
                    let r_neg = self.b.binop(BinOp::Flt, r, z);
                    let r_plus = self.b.binop(BinOp::Fadd, r, args[1]);
                    let r_plus = if is_f32 {
                        self.b.mark_f32(r_plus)
                    } else {
                        r_plus
                    };
                    let r_plus =
                        self.emit_scalar_binary(HirBinOp::Rem, r_plus, args[1], in_ty, ret_ty);
                    self.emit_select_scalar(r_neg, r_plus, r, ret_ty)
                } else {
                    let signed = self.types().int_info(in_ty).is_some_and(|(s, _)| s);
                    if !signed {
                        return self.b.binop(BinOp::Modu, args[0], args[1]);
                    }
                    let r = self.b.binop(BinOp::Mod, args[0], args[1]);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let fix = self.mod_needs_divisor(r_nz, r, args[1]);
                    let r_plus = self.b.binop(BinOp::Add, r, args[1]);
                    self.emit_select_scalar(fix, r_plus, r, ret_ty)
                }
            }
            HirBuiltinOp::ShlExact => {
                let (signed, bits) = self.types().int_info(in_ty).unwrap_or((false, 64));
                if !self.safety {
                    return self.b.binop(BinOp::Shl, args[0], args[1]);
                }
                self.check_shift_amount(args[1], bits);
                let ov_op = HirOverflowOp::Shl;
                let (res, ov) =
                    self.lower_int_overflow_scalar(ov_op, args[0], args[1], signed, bits);
                self.check_or_panic(ov, PanicFn::ShlOverflow);
                res
            }
            HirBuiltinOp::ShrExact => {
                let (signed, bits) = self.types().int_info(in_ty).unwrap_or((false, 64));
                let shr = if signed { BinOp::Shr } else { BinOp::Shru };
                if self.safety {
                    self.check_shift_amount(args[1], bits);
                }
                let res = self.b.binop(shr, args[0], args[1]);
                if self.safety {
                    let back = self.b.binop(BinOp::Shl, res, args[1]);
                    let lost = self.b.binop(BinOp::Ne, back, args[0]);
                    self.check_or_panic(lost, PanicFn::ShrOverflow);
                }
                res
            }
            _ => self.b.imm(0),
        }
    }

    fn prepare_call_args(
        &mut self,
        abi: &AbiSig,
        args: &[HirExpr],
        ret_ty: TypeId,
        must_tail: bool,
    ) -> (Vec<ValueId>, Vec<Option<u32>>, Option<i64>) {
        let mut call_args = Vec::new();
        let mut arg_agg_indices = Vec::new();
        let mut out_slot = None;

        if abi.ret_abi.is_out_ptr() {
            if must_tail {
                call_args.push(self.incoming[0].expect("indirect result pointer"));
            } else {
                let slot = self.alloc_temp_slot(ret_ty);
                call_args.push(self.b.local_addr(slot));
                out_slot = Some(slot);
            }
            arg_agg_indices.push(None);
        }

        let shift = usize::from(abi.ret_abi.is_out_ptr());
        let mut aidx = shift;
        for arg in args {
            if self.types().is_zero_sized(arg.ty) {
                let _ = self.lower_expr(arg);
                continue;
            }
            let v = self.lower_expr(arg);
            self.push_call_arg(abi, aidx, v, arg.ty, &mut call_args, &mut arg_agg_indices);
            aidx += 1;
        }
        if must_tail {
            // A by-reference aggregate must survive the epilogue. Reuse the
            // private copy supplied by our caller, after every argument has
            // been evaluated and copied so even swaps read the old values.
            let mut i = shift;
            for arg in args {
                if self.types().is_zero_sized(arg.ty) {
                    continue;
                }
                if self.types().is_aggregate(arg.ty) && arg_agg_indices[i].is_none() {
                    let dst = self.incoming[i].expect("by-reference parameter");
                    let size = self.types().size_of(arg.ty) as i64;
                    let align = self.types().align_of(arg.ty).max(1) as u32;
                    self.b.mcpy(dst, call_args[i], size, align);
                    call_args[i] = dst;
                }
                i += 1;
            }
        }
        (call_args, arg_agg_indices, out_slot)
    }

    /// Appends `v` of type `ty`, the argument `aidx` of a call with `abi`, to
    /// `call_args`, and its aggregate descriptor to `aggs`.
    fn push_call_arg(
        &mut self,
        abi: &AbiSig,
        aidx: usize,
        v: IrVal,
        ty: TypeId,
        call_args: &mut Vec<ValueId>,
        aggs: &mut Vec<Option<u32>>,
    ) {
        if self.types().is_aggregate(ty) {
            let addr = self.as_addr(v, ty);
            // Copy into fresh temporary so callee mutation or aliasing cannot corrupt caller's buffer.
            let tmp = self.alloc_temp_addr(ty);
            let sz = self.types().size_of(ty) as i64;
            let al = self.types().align_of(ty).max(1) as u32;
            if sz > 0 {
                self.b.mcpy(tmp, addr, sz, al);
            }
            call_args.push(tmp);
            let desc_idx = (abi.param_agg_descs.get(aidx))
                .and_then(|d| d.as_ref())
                .map(|d| self.b.intern_agg_desc(d.clone()));
            aggs.push(desc_idx);
        } else {
            let sv = self.as_scalar(v, ty);
            let half = self.types().float_bits(ty) == Some(16);
            call_args.push(if half {
                self.emit_u32_bits_to_f32(sv)
            } else {
                sv
            });
            aggs.push(None);
        }
    }

    fn finish_call_result(
        &mut self,
        call_v: ValueId,
        abi: &AbiSig,
        arg_agg_indices: Vec<Option<u32>>,
        out_slot: Option<i64>,
        ret_ty: TypeId,
        must_tail: bool,
    ) -> IrVal {
        self.b.set_call_arg_widths(call_v, abi.widths);
        if !abi.extra_widths.is_empty() {
            self.b
                .set_call_extra_arg_widths(call_v, abi.extra_widths.clone());
        }
        if let Some(tag) = abi.ret_c5_tag {
            self.b.set_call_ret_type_tag(call_v, Some(tag));
        }
        if arg_agg_indices.iter().any(Option::is_some) {
            self.b.set_call_arg_aggs(call_v, arg_agg_indices);
        }
        // A required tail call returns the ABI value directly, before
        // conversions from the carrier register into Zig's value representation.
        if must_tail {
            self.b.set_must_tail(call_v);
            if self.types().is_zero_sized(ret_ty) {
                self.b.return_none();
            } else {
                self.b.return_(call_v);
            }
            self.terminated = true;
            return IrVal::Void;
        }
        if let Some(os) = out_slot {
            self.b.set_call_out_slot(call_v, os);
            return IrVal::Addr(self.b.local_addr(os));
        }
        if let Some(desc) = abi.ret_abi.agg_desc() {
            let rslot = self.alloc_temp_slot(ret_ty);
            let idx = self.b.intern_agg_desc(desc.clone());
            self.b.set_call_ret_agg(call_v, idx, rslot);
            return IrVal::Addr(self.b.local_addr(rslot));
        }
        if self.types().is_zero_sized(ret_ty) {
            IrVal::Void
        } else if self.types().float_bits(ret_ty) == Some(32) {
            IrVal::Scalar(self.b.mark_f32(call_v))
        } else if self.types().float_bits(ret_ty) == Some(16) {
            let carrier = self.b.mark_f32(call_v);
            let bits = self.emit_f32_to_u32_bits(carrier);
            IrVal::Scalar(self.b.binop_imm(BinOp::And, bits, 0xffff))
        } else if abi
            .ret_c5_tag
            .is_some_and(|t| return_rides_low_word(t, self.m.target))
        {
            // The register's bits above the value's bytes are unspecified.
            let bits = 8 * self.types().size_of(ret_ty) as u16;
            let signed = self.int_bits(ret_ty).is_some_and(|(s, _)| s);
            IrVal::Scalar(normalize_int(&mut self.b, call_v, signed, bits))
        } else {
            IrVal::Scalar(call_v)
        }
    }

    /// Stores `val` in each of the `count` `elem_ty` elements at `dst`: one
    /// `memset` for a byte element, a loop otherwise.
    fn fill_elems(&mut self, dst: ValueId, count: ValueId, val: IrVal, elem_ty: TypeId) {
        let esz = self.types().size_of(elem_ty) as i64;
        if esz == 1 {
            let sv = if self.types().is_aggregate(elem_ty) {
                let a = self.as_addr(val, elem_ty);
                self.b.load(a, LoadKind::U8)
            } else {
                self.as_scalar(val, elem_ty)
            };
            let _ = self.m.emit_c_call(
                &mut self.b,
                "memset",
                &[TypeId::USIZE, TypeId::I32, TypeId::USIZE],
                TypeId::USIZE,
                vec![dst, sv, count],
                FpMask::EMPTY,
                None,
            );
        } else if esz > 0 {
            let idx = self.b.alloc_synthetic_local();
            let z = self.b.imm(0);
            self.b.store_local(idx, z, StoreKind::I64);
            let bb_h = self.b.new_block();
            let bb_b = self.b.new_block();
            let bb_e = self.b.new_block();
            self.b.jmp(bb_h);
            self.b.switch_to(bb_h);
            let i = self.b.load_local(idx, LoadKind::I64);
            let c = self.b.binop(BinOp::Ult, i, count);
            self.b.branch_nonzero(c, bb_b, bb_e);
            self.b.switch_to(bb_b);
            let off = self.b.binop_imm(BinOp::Mul, i, esz);
            let ea = self.b.binop(BinOp::Add, dst, off);
            self.copy_val_to_addr(val, ea, elem_ty);
            let ni = self.b.binop_imm(BinOp::Add, i, 1);
            self.b.store_local(idx, ni, StoreKind::I64);
            self.b.jmp(bb_h);
            self.b.switch_to(bb_e);
        }
    }

    /// Fills the `size` bytes at `addr` with 0xaa.
    fn fill_undefined(&mut self, addr: ValueId, size: u64) {
        if size > 64 {
            let (byte, len) = (self.b.imm(0xaa), self.b.imm(size as i64));
            let args = vec![addr, byte, len];
            let _ = self.m.emit_c_call(
                &mut self.b,
                "memset",
                &[TypeId::USIZE, TypeId::I32, TypeId::USIZE],
                TypeId::USIZE,
                args,
                FpMask::EMPTY,
                None,
            );
            return;
        }
        let word = self.b.imm(0xaaaa_aaaa_aaaa_aaaa_u64 as i64);
        let mut off = 0;
        while off < size {
            let (kind, step) = match size - off {
                8.. => (StoreKind::I64, 8),
                4.. => (StoreKind::I32, 4),
                2.. => (StoreKind::I16, 2),
                _ => (StoreKind::I8, 1),
            };
            let at = self.b.binop_imm(BinOp::Add, addr, off as i64);
            self.b.store(at, word, kind);
            off += step;
        }
    }

    /// The end of a call of result `ty`: one of a `noreturn` function does
    /// not return, and one through a pointer panics in the safe modes when
    /// it does, as Zig's `noreturn_returned`.
    fn end_noreturn_call(&mut self, v: IrVal, ty: TypeId, indirect: bool) -> IrVal {
        if ty != TypeId::NORETURN || self.terminated {
            return v;
        }
        match indirect && self.safety {
            true => self.raise(PanicFn::NoreturnReturned),
            false => self.b.unreachable(),
        }
        self.terminated = true;
        IrVal::Void
    }

    fn lower_direct_call(
        &mut self,
        callee: FnId,
        args: &[HirExpr],
        ret_ty: TypeId,
        at: u32,
        must_tail: bool,
    ) -> IrVal {
        let target_pc = self.m.fn_ent_pcs[&callee];
        let f = &self.m.hir.fns[callee.0 as usize];
        let sig = &self.m.fn_abis[&callee];
        let (abi, fixed) = if f.is_varargs {
            let params: Vec<_> = f.params.iter().map(|&(_, ty)| ty).collect();
            let abi = self.variadic_call_abi(&params, args, ret_ty, sig.conv);
            let fixed = self.fixed_call_args(&params, &abi);
            (abi, Some(fixed))
        } else {
            (sig.clone(), None)
        };
        let (call_args, agg_indices, out_slot) =
            self.prepare_call_args(&abi, args, ret_ty, must_tail);
        self.set_src_at(at);
        let n = call_args.len();
        let call_v = self.b.call(
            target_pc,
            call_args,
            n,
            abi.ret_is_fp,
            abi.fp_mask.clone(),
            abi.conv,
        );
        if let Some(n) = fixed {
            self.b.set_call_variadic(call_v, n);
        }
        self.finish_call_result(call_v, &abi, agg_indices, out_slot, ret_ty, must_tail)
    }

    fn lower_extern_call(
        &mut self,
        callee: ExternFnId,
        args: &[HirExpr],
        ret_ty: TypeId,
        at: u32,
        must_tail: bool,
    ) -> IrVal {
        let ef = &self.m.hir.extern_fns[callee.0 as usize];
        let conv = super::codegen_conv(ef.callconv);
        let abi = match ef.is_varargs {
            true => self.variadic_call_abi(&ef.params.clone(), args, ret_ty, conv),
            false => self.m.extern_fn_abis[&callee].clone(),
        };
        let (call_args, agg_indices, out_slot) =
            self.prepare_call_args(&abi, args, ret_ty, must_tail);
        self.set_src_at(at);
        let ef = &self.m.hir.extern_fns[callee.0 as usize];
        let variadic = ef.is_varargs;
        let fixed = self.fixed_call_args(&ef.params, &abi);
        let fp_mask = abi.fp_mask.clone();
        let call_v = match self.m.extern_fn_bindings.get(&callee) {
            Some(&bidx) => self.b.call_ext(bidx, call_args, fp_mask, abi.ret_is_fp),
            None => {
                let pc = self.m.extern_fn_pcs[&callee];
                (self.b).call(pc, call_args, fixed, abi.ret_is_fp, fp_mask, abi.conv)
            }
        };
        if variadic {
            self.b.set_call_variadic(call_v, fixed);
        }
        self.finish_call_result(call_v, &abi, agg_indices, out_slot, ret_ty, must_tail)
    }

    /// The count of a call's arguments that its parameters `params` name:
    /// those of a size, and the result's address when it returns through one.
    fn fixed_call_args(&self, params: &[TypeId], abi: &AbiSig) -> usize {
        let sized = params.iter().filter(|&&t| !self.types().is_zero_sized(t));
        sized.count() + usize::from(abi.ret_abi.is_out_ptr())
    }

    /// The ABI of a call to a variadic callee with parameters `params`: the
    /// arguments past them take the classes of their own (promoted) types.
    fn variadic_call_abi(
        &self,
        params: &[TypeId],
        args: &[HirExpr],
        ret_ty: TypeId,
        conv: CallConv,
    ) -> AbiSig {
        let extra = args.get(params.len()..).unwrap_or_default();
        let all: Vec<TypeId> = params
            .iter()
            .copied()
            .chain(extra.iter().map(|a| a.ty))
            .collect();
        let mut abi = compute_abi_sig(self.types(), self.m.target, conv, &all, ret_ty);
        abi.variadic(self.m.target);
        if self.m.target.is_wasm() {
            // Keep by-reference aggregates as pointers. Only narrow scalar
            // slots need widening in the variadic buffer.
            let mut pos = self.fixed_call_args(params, &abi);
            for arg in extra {
                let ty = arg.ty;
                if self.types().is_zero_sized(ty) {
                    continue;
                }
                if !self.types().is_aggregate(ty)
                    && self.types().float_bits(ty).is_none()
                    && self.types().size_of(ty) < 4
                {
                    if pos < 64 {
                        abi.widths.set(pos, 4);
                    } else if let Some(slot) = abi.extra_widths.get_mut(pos - 64) {
                        *slot = 4;
                    }
                }
                pos += 1;
            }
        }
        abi
    }

    fn lower_indirect_call(
        &mut self,
        callee: &HirExpr,
        args: &[HirExpr],
        (fn_ty, ret_ty): (TypeId, TypeId),
        at: u32,
        must_tail: bool,
    ) -> IrVal {
        let cv = self.lower_expr(callee);
        let target = self.as_scalar(cv, callee.ty);
        let (param_tys, is_varargs, cc) = match self.types().get(fn_ty).clone() {
            TypeKind::Fn(fi) => (fi.params, fi.is_varargs, fi.callconv),
            _ => (Vec::new(), false, CallConvKind::Auto),
        };
        let conv = super::codegen_conv(cc);
        let abi = match is_varargs {
            true => self.variadic_call_abi(&param_tys, args, ret_ty, conv),
            false => compute_abi_sig(self.types(), self.m.target, conv, &param_tys, ret_ty),
        };
        let (call_args, agg_indices, out_slot) =
            self.prepare_call_args(&abi, args, ret_ty, must_tail);
        self.set_src_at(at);
        let fixed = self.fixed_call_args(&param_tys, &abi);
        let call_v = self.b.call_indirect(
            target,
            call_args,
            is_varargs,
            fixed,
            abi.ret_is_fp,
            abi.fp_mask.clone(),
            abi.conv,
        );
        if is_varargs {
            self.b.set_call_variadic(call_v, fixed);
        }
        self.finish_call_result(call_v, &abi, agg_indices, out_slot, ret_ty, must_tail)
    }

    fn lower_if(
        &mut self,
        cond: &HirExpr,
        then_expr: &HirExpr,
        else_expr: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let cv = self.lower_expr(cond);
        if self.terminated {
            return IrVal::Void;
        }
        let cond_s = self.as_scalar(cv, cond.ty);
        let need_res = else_expr.is_some() && !self.types().is_zero_sized(ty);
        let res_slot = if need_res {
            Some(self.alloc_temp_slot(ty))
        } else {
            None
        };
        let bb_then = self.b.new_block();
        let bb_else = self.b.new_block();
        let bb_merge = self.b.new_block();

        self.b.branch_nonzero(cond_s, bb_then, bb_else);

        self.b.switch_to(bb_then);
        self.terminated = false;
        let tv = self.lower_expr(then_expr);
        let then_term = self.terminated;
        if !then_term {
            if let Some(slot) = res_slot {
                let dst = self.b.local_addr(slot);
                self.copy_val_to_addr(tv, dst, ty);
            }
            self.b.jmp(bb_merge);
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        let else_term = if let Some(ee) = else_expr {
            let ev = self.lower_expr(ee);
            let et = self.terminated;
            if !et {
                if let Some(slot) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(ev, dst, ty);
                }
                self.b.jmp(bb_merge);
            }
            et
        } else {
            self.b.jmp(bb_merge);
            false
        };

        self.b.switch_to(bb_merge);
        if then_term && else_term {
            self.terminated = true;
            return IrVal::Void;
        }
        self.terminated = false;
        if let Some(slot) = res_slot {
            let addr = self.b.local_addr(slot);
            self.load_val_from_addr(addr, ty)
        } else {
            IrVal::Void
        }
    }

    fn lower_while(
        &mut self,
        label: u32,
        cond: &HirExpr,
        cont: Option<&HirExpr>,
        body: &HirExpr,
        else_expr: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let bb_head = self.b.new_block();
        let bb_body = self.b.new_block();
        let bb_cont = self.b.new_block();
        let bb_else = self.b.new_block();
        let bb_exit = self.b.new_block();

        let res_slot = if !self.types().is_zero_sized(ty) {
            Some((self.alloc_temp_slot(ty), ty))
        } else {
            None
        };
        self.targets.insert(
            label,
            ControlTarget {
                break_bb: bb_exit,
                continue_bb: Some(bb_cont),
                result_slot: res_slot,
            },
        );

        self.b.jmp(bb_head);
        self.b.switch_to(bb_head);
        self.terminated = false;
        let cv = self.lower_expr(cond);
        let cond_s = self.as_scalar(cv, cond.ty);
        self.b.branch_nonzero(cond_s, bb_body, bb_else);

        self.b.switch_to(bb_body);
        self.terminated = false;
        let _ = self.lower_expr(body);
        if !self.terminated {
            self.b.jmp(bb_cont);
        }

        self.b.switch_to(bb_cont);
        self.terminated = false;
        if let Some(ce) = cont {
            let _ = self.lower_expr(ce);
        }
        if !self.terminated {
            self.b.jmp(bb_head);
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        if let Some(ee) = else_expr {
            let ev = self.lower_expr(ee);
            if !self.terminated {
                if let Some((slot, rty)) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(ev, dst, rty);
                }
                self.b.jmp(bb_exit);
            }
        } else {
            self.b.jmp(bb_exit);
        }

        self.targets.remove(&label);
        self.b.switch_to(bb_exit);
        self.terminated = false;
        if let Some((slot, rty)) = res_slot {
            let addr = self.b.local_addr(slot);
            self.load_val_from_addr(addr, rty)
        } else {
            IrVal::Void
        }
    }

    /// The integer or enum `v` of type `ty` as its words, and whether it
    /// is signed.
    fn int_words(&mut self, v: IrVal, ty: TypeId) -> (IntWords, bool) {
        if self.types().is_packed(ty) {
            return self.packed_words(v, ty);
        }
        if let Some(signed) = self.types().wide_int_signed(ty) {
            let addr = self.as_addr(v, ty);
            return (IntWords::Limbs(self.load_int_limbs(addr, ty)), signed);
        }
        let int_ty = match self.types().get(ty) {
            TypeKind::Enum(e) => e.backing_ty,
            _ => ty,
        };
        let signed = self.types().int_info(int_ty).is_some_and(|(s, _)| s);
        (IntWords::Word(self.as_scalar(v, ty)), signed)
    }

    /// The packed struct or union `v` of type `ty` as the words of its
    /// backing integer, and whether that is signed.
    fn packed_words(&mut self, v: IrVal, ty: TypeId) -> (IntWords, bool) {
        let backing = match self.types().get(ty) {
            TypeKind::Struct(s) => s.backing_ty,
            TypeKind::Union(u) => u.backing_ty,
            _ => None,
        };
        let signed = backing
            .and_then(|b| self.types().int_info(b))
            .is_some_and(|(s, _)| s);
        let (size, bits) = (self.types().size_of(ty), self.types().bit_size_of(ty));
        let bits = bits.clamp(1, 65535) as u16;
        let addr = self.as_addr(v, ty);
        if size <= 8 {
            let w = self.b.load(addr, LoadKind::int_of_width(size.max(1) as u8));
            return (
                IntWords::Word(normalize_int(&mut self.b, w, signed, bits)),
                signed,
            );
        }
        let limbs = load_limbs(&mut self.b, addr, size.div_ceil(8) as usize);
        (
            IntWords::Limbs(normalize_limbs(&mut self.b, &limbs, signed, bits)),
            signed,
        )
    }

    /// Whether `disc` lies in `lo..=hi`.
    fn words_match(&mut self, disc: &IntWords, lo: &BigInt, hi: &BigInt, signed: bool) -> ValueId {
        let (lt, gt) = match signed {
            true => (BinOp::Le, BinOp::Ge),
            false => (BinOp::Ule, BinOp::Uge),
        };
        let word = |v: &BigInt| v.low_u128() as i64;
        match disc {
            &IntWords::Word(v) if lo == hi => self.b.binop_imm(BinOp::Eq, v, word(lo)),
            &IntWords::Word(v) => {
                let ge = self.b.binop_imm(gt, v, word(lo));
                let le = self.b.binop_imm(lt, v, word(hi));
                self.b.binop(BinOp::And, ge, le)
            }
            IntWords::Limbs(v) => {
                let lo_w = big_limbs(&mut self.b, lo, v.len());
                if lo == hi {
                    return cmp_limbs(&mut self.b, BinOp::Eq, v, &lo_w, signed);
                }
                let hi_w = big_limbs(&mut self.b, hi, v.len());
                let ge = cmp_limbs(&mut self.b, BinOp::Ge, v, &lo_w, signed);
                let le = cmp_limbs(&mut self.b, BinOp::Le, v, &hi_w, signed);
                self.b.binop(BinOp::And, ge, le)
            }
        }
    }

    fn lower_switch(
        &mut self,
        label: Option<u32>,
        cond: &HirExpr,
        cases: &[HirSwitchCase],
        else_expr: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let disc_ty = cond.ty;
        let bb_dispatch = self.b.new_block();
        let bb_exit = self.b.new_block();
        let res_slot = if !self.types().is_zero_sized(ty) {
            Some((self.alloc_temp_slot(ty), ty))
        } else {
            None
        };

        if let Some(lid) = label {
            self.targets.insert(
                lid,
                ControlTarget {
                    break_bb: bb_exit,
                    continue_bb: Some(bb_dispatch),
                    result_slot: res_slot,
                },
            );
        }

        // The operand is read at each dispatch: a labeled switch's
        // `continue` stores the next operand where `cond` reads it.
        self.b.jmp(bb_dispatch);
        self.b.switch_to(bb_dispatch);
        let cv = self.lower_expr(cond);
        if self.terminated {
            if let Some(lid) = label {
                self.targets.remove(&lid);
            }
            return IrVal::Void;
        }
        let (disc, signed) = self.int_words(cv, disc_ty);

        let mut case_bbs = Vec::with_capacity(cases.len());
        for _ in cases {
            case_bbs.push(self.b.new_block());
        }
        let bb_else = self.b.new_block();

        for (i, c) in cases.iter().enumerate() {
            for (lo, hi) in &c.ranges {
                let matched = self.words_match(&disc, lo, hi, signed);
                let bb_next = self.b.new_block();
                self.b.branch_nonzero(matched, case_bbs[i], bb_next);
                self.b.switch_to(bb_next);
            }
        }
        self.b.jmp(bb_else);

        let mut any_falls_through = false;
        for (i, c) in cases.iter().enumerate() {
            self.b.switch_to(case_bbs[i]);
            self.terminated = false;
            let v = self.lower_expr(&c.body);
            if !self.terminated {
                if let Some((slot, rty)) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(v, dst, rty);
                }
                self.b.jmp(bb_exit);
                any_falls_through = true;
            }
        }

        self.b.switch_to(bb_else);
        self.terminated = false;
        // The safe modes panic on an operand no prong names, as Zig's
        // `corrupt_switch`: one an exhaustive enum does not name, before an
        // `else`, and any, with none.
        let corrupt = PanicFn::CorruptSwitch;
        let exhaustive = match self.types().get(disc_ty).clone() {
            TypeKind::Enum(e) if !e.non_exhaustive => Some(e),
            _ => None,
        };
        if let (Some(_), Some(e), true) = (else_expr, exhaustive, self.safety) {
            let named = self.names_enum_value(&disc, signed, disc_ty, &e);
            let out = self.b.binop_imm(BinOp::Eq, named, 0);
            self.check_or_panic(out, corrupt);
        }
        if let Some(ee) = else_expr {
            let v = self.lower_expr(ee);
            if !self.terminated {
                if let Some((slot, rty)) = res_slot {
                    let dst = self.b.local_addr(slot);
                    self.copy_val_to_addr(v, dst, rty);
                }
                self.b.jmp(bb_exit);
                any_falls_through = true;
            }
        } else if self.safety {
            self.raise(corrupt);
        } else {
            self.b.unreachable();
        }

        if let Some(lid) = label {
            self.targets.remove(&lid);
        }
        self.b.switch_to(bb_exit);
        self.terminated = !any_falls_through && label.is_none();
        if self.terminated {
            return IrVal::Void;
        }
        if let Some((slot, rty)) = res_slot {
            let addr = self.b.local_addr(slot);
            self.load_val_from_addr(addr, rty)
        } else {
            IrVal::Void
        }
    }

    fn lower_return(&mut self, val_opt: Option<&HirExpr>) {
        if self.types().is_zero_sized(self.ret_ty) {
            if let Some(e) = val_opt {
                let _ = self.lower_expr(e);
            }
            if !self.terminated {
                self.b.return_none();
                self.terminated = true;
            }
            return;
        }
        if !matches!(self.ret_abi, ZigReturnAbi::Scalar) {
            let v = match val_opt {
                Some(e) => self.lower_expr(e),
                None => IrVal::Void,
            };
            if self.terminated {
                return;
            }
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, self.m.ptr_load_kind());
                self.copy_val_to_addr(v, out_ptr, self.ret_ty);
                self.b.return_(out_ptr);
            } else {
                let tmp = self.alloc_temp_addr(self.ret_ty);
                self.copy_val_to_addr(v, tmp, self.ret_ty);
                self.b.return_(tmp);
            }
            self.terminated = true;
            return;
        }
        let sv = match val_opt {
            Some(e) => {
                let v = self.lower_expr(e);
                if self.terminated {
                    return;
                }
                self.as_scalar(v, self.ret_ty)
            }
            None => self.b.imm(0),
        };
        let sv = match self.types().float_bits(self.ret_ty) {
            Some(16) => self.emit_u32_bits_to_f32(sv),
            _ => sv,
        };
        self.b.return_(sv);
        self.terminated = true;
    }

    fn emit_default_return(&mut self) {
        if self.types().is_zero_sized(self.ret_ty) {
            self.b.return_none();
        } else if !matches!(self.ret_abi, ZigReturnAbi::Scalar) {
            let sz = self.types().size_of(self.ret_ty) as i64;
            let al = self.types().align_of(self.ret_ty).max(1) as u32;
            if let Some(ro_slot) = self.ret_out_slot {
                let out_ptr = self.b.load_local(ro_slot, self.m.ptr_load_kind());
                self.b.mzero(out_ptr, sz, al);
                self.b.return_(out_ptr);
            } else {
                let tmp = self.alloc_temp_addr(self.ret_ty);
                self.b.mzero(tmp, sz, al);
                self.b.return_(tmp);
            }
        } else {
            let z = self.b.imm(0);
            self.b.return_(z);
        }
        self.terminated = true;
    }

    fn lower_asm(
        &mut self,
        template: &[u8],
        outputs: &[HirAsmOutput],
        inputs: &[HirAsmInput],
        clobbers: &[String],
        ret_output: Option<usize>,
        volatile: bool,
    ) -> IrVal {
        let target = self.m.target;
        let mut names: Vec<&str> = Vec::with_capacity(outputs.len() + inputs.len());
        let mut operands = Vec::with_capacity(outputs.len() + inputs.len());
        let mut args = Vec::with_capacity(outputs.len() + inputs.len());
        let mut ret_slot: Option<(i64, TypeId)> = None;

        for (idx, out) in outputs.iter().enumerate() {
            names.push(out.name.as_str());
            let is_rw = out.constraint.starts_with('+');
            let early_clobber = crate::badc_codegen::asm::asm_early_clobber(&out.constraint);
            let constraint = crate::zig::asm::constraint_class(target, &out.constraint, true, idx)
                .unwrap_or(AsmConstraint::Reg);
            let fp_regs = crate::zig::asm::fp_regs(target, constraint, &out.constraint);
            let addr = if let Some(tgt) = &out.target {
                self.lower_lvalue(tgt)
            } else {
                let slot = self.alloc_temp_slot(out.ty);
                if ret_output == Some(idx) {
                    ret_slot = Some((slot, out.ty));
                }
                self.b.local_addr(slot)
            };
            if self.terminated {
                return IrVal::Void;
            }
            let (width, _) = self.asm_operand_width(&out.constraint, constraint, out.ty);
            operands.push(AsmOperand {
                constraint,
                is_output: true,
                is_rw,
                width,
                seg: AsmSeg::None,
                static_arg: false,
                value: false,
                volatile_object: false,
                early_clobber,
                fp_regs,
            });
            args.push(addr);
        }

        for inp in inputs {
            names.push(inp.name.as_str());
            let constraint =
                crate::zig::asm::constraint_class(target, &inp.constraint, false, outputs.len())
                    .unwrap_or(AsmConstraint::Reg);
            let fp_regs = crate::zig::asm::fp_regs(target, constraint, &inp.constraint);
            let class = crate::badc_codegen::asm::asm_constraint_class(&operands, constraint);
            let (width, scalar_fp) = self.asm_operand_width(&inp.constraint, class, inp.expr.ty);
            let val = if matches!(constraint, AsmConstraint::Mem | AsmConstraint::MemBase) {
                self.lower_lvalue(&inp.expr)
            } else {
                let v = self.lower_expr(&inp.expr);
                // A 16-byte SIMD operand passes the address of its value.
                match width {
                    16 => self.as_addr(v, inp.expr.ty),
                    _ => self.bits_operand(v, inp.expr.ty),
                }
            };
            if self.terminated {
                return IrVal::Void;
            }
            operands.push(AsmOperand {
                constraint,
                is_output: false,
                is_rw: false,
                width,
                seg: AsmSeg::None,
                static_arg: false,
                value: scalar_fp,
                volatile_object: false,
                early_clobber: false,
                fp_regs,
            });
            args.push(val);
        }

        let (mut clobber_regs, clobber_fp_regs, clobber_memory) =
            parse_zig_asm_clobbers(target, clobbers);
        for op in &operands {
            if let AsmConstraint::Fixed(r) | AsmConstraint::RegOrImm { reg: Some(r), .. } =
                op.constraint
            {
                clobber_regs |= 1 << r;
            }
        }
        let expanded = substitute_zig_asm_template(template, &names);
        let basic = outputs.is_empty() && inputs.is_empty() && clobbers.is_empty();
        let block = AsmBlock {
            template: expanded,
            operands,
            clobber_regs,
            clobber_fp_regs,
            clobber_memory,
            basic,
            volatile: volatile || basic || outputs.is_empty(),
        };
        self.b.inline_asm(Box::new(block), args);
        if let Some((slot, rty)) = ret_slot {
            let addr = self.b.local_addr(slot);
            self.load_val_from_addr(addr, rty)
        } else {
            IrVal::Void
        }
    }
}

impl FnIrGen<'_, '_> {
    /// The access width of an asm operand of type `ty` in register class
    /// `class`, and whether it is a floating scalar passed by value, as the
    /// C operand rules give them; sema has reported a type `class` refuses.
    fn asm_operand_width(&self, cstr: &str, class: AsmConstraint, ty: TypeId) -> (u8, bool) {
        let op_ty = crate::zig::asm::operand_type(self.types(), ty);
        crate::badc_codegen::asm::asm_operand_width(self.m.target, cstr, class, op_ty)
            .unwrap_or((op_ty.size.clamp(1, 8) as u8, false))
    }
}

fn substitute_zig_asm_template(template: &[u8], names: &[&str]) -> Vec<u8> {
    let mut out = Vec::with_capacity(template.len());
    let mut i = 0usize;
    while i < template.len() {
        if template[i] == b'%' && i + 1 < template.len() {
            if template[i + 1] == b'%' {
                out.extend_from_slice(b"%%");
                i += 2;
                continue;
            }
            if template[i + 1] == b'['
                && let Some(rel_end) = template[i + 2..].iter().position(|&b| b == b']')
            {
                let inner = core::str::from_utf8(&template[i + 2..i + 2 + rel_end]).unwrap_or("");
                let (name, modifier) = inner.split_once(':').unwrap_or((inner, ""));
                if let Some(idx) = names.iter().position(|&n| n == name) {
                    out.extend_from_slice(format!("%{modifier}{idx}").as_bytes());
                    i += 3 + rel_end;
                    continue;
                }
            }
        }
        out.push(template[i]);
        i += 1;
    }
    out
}

fn parse_zig_asm_clobbers(
    target: crate::badc_codegen::Target,
    clobbers: &[String],
) -> (u32, u32, bool) {
    let mut clobber_regs = 0u32;
    let mut clobber_fp_regs = 0u32;
    let mut clobber_memory = false;
    for raw in clobbers {
        let name = raw
            .strip_prefix('%')
            .or_else(|| raw.strip_prefix('#'))
            .unwrap_or(raw.as_str());
        if name == "memory" {
            clobber_memory = true;
        } else if name != "cc"
            && let Some((gpr, fpr)) = crate::badc_codegen::clobber_registers(target, name)
        {
            clobber_regs |= gpr;
            clobber_fp_regs |= fpr;
        }
    }
    (clobber_regs, clobber_fp_regs, clobber_memory)
}

/// Whether `e` reads memory through a pointer, which may alias any destination.
fn reads_through_pointer(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::Deref(_) => true,
        HirExprKind::Field { base, .. } | HirExprKind::Index { base, .. } => {
            reads_through_pointer(base)
        }
        _ => false,
    }
}

/// The load and store of a host integer of `bytes` bytes, at most 8.
fn host_load_kind(bytes: u64) -> (LoadKind, StoreKind) {
    match bytes {
        1 => (LoadKind::U8, StoreKind::I8),
        2 => (LoadKind::U16, StoreKind::I16),
        3..=4 => (LoadKind::U32, StoreKind::I32),
        _ => (LoadKind::I64, StoreKind::I64),
    }
}

/// An integer as one word, or as the limbs of one wider than 64 bits.
enum IntWords {
    Word(ValueId),
    Limbs(Limbs),
}

/// Whether `e` is a literal Zig builds in its result location: a struct or
/// array literal, a splat, or one in an optional or an error union.
fn builds_in_place(e: &HirExpr) -> bool {
    match &e.kind {
        HirExprKind::StructInit(_) | HirExprKind::ArrayInit { .. } | HirExprKind::Splat { .. } => {
            true
        }
        HirExprKind::OptionalWrap(inner) | HirExprKind::ErrorUnionOk(inner) => {
            builds_in_place(inner)
        }
        _ => false,
    }
}
