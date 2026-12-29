//! Per-function HIR -> SSA lowering onto `badc`'s `SsaBuilder`.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{
    AsmBlock, AsmConstraint, AsmOperand, AsmSeg, BinOp, BlockId, FpCastKind, FpMask, FunctionSsa,
    InstSrc, LoadKind, StoreKind, ValueId,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::{ArgAgg, ArgPlacement, plan_param_regs_aggs};

use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::Format;
use crate::zig::ast::ContainerLayout;
use crate::zig::hir::*;
use crate::zig::sema::comptime_val::{ComptimeVal, tag_value};
use crate::zig::types::*;

use super::abi::ZigReturnAbi;
use super::addr::Addr;
use super::float_image;
use super::wide_int::*;

mod atomic;
mod builtins;
mod calls;
mod casts;
mod control;
mod lanes;
mod operators;
mod places;
mod safety;
mod soft_float;
mod var_args;
use super::{AbiSig, ModuleIrGen, compute_abi_sig, load_kind_for, store_kind_for};
use lanes::BitAt;

#[derive(Debug, Clone, Copy)]
enum IrVal {
    Void,
    Scalar(ValueId),
    /// The value is in memory.
    Addr(Addr),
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
    /// `locals_with_address` of `f`, once asked for.
    shared_locals: Option<BTreeSet<LocalId>>,
}

/// A cast can introduce a volatile pointer without giving it a local.
/// Slices are pointers too. Keep the original frame until lowering marks
/// all accesses through them, including aggregate and packed places.
fn uses_volatile_pointer(types: &TypeTable, f: &HirFn) -> bool {
    fn in_expr(types: &TypeTable, e: &HirExpr) -> bool {
        let mut found = matches!(types.get(e.ty), TypeKind::Pointer(p) if p.is_volatile);
        if !found {
            e.for_each_child(&mut |child| found = found || in_expr(types, child));
        }
        found
    }

    let mut found = f
        .locals
        .iter()
        .any(|l| matches!(types.get(l.ty), TypeKind::Pointer(p) if p.is_volatile));
    f.body
        .for_each_expr(&mut |e| found = found || in_expr(types, e));
    found
}

pub(crate) fn lower_fn(m: &mut ModuleIrGen<'_>, f: &HirFn, check_volatile: bool) -> FunctionSsa {
    let ent_pc = m.fn_ent_pcs[&f.id];
    let abi = m.fn_abis[&f.id].clone();
    let param_tys: Vec<TypeId> = f.params.iter().map(|&(_, t)| t).collect();

    let naked = f.callconv == CallConvKind::Naked;
    let conv = abi.conv;
    let fixed_frame = naked || (check_volatile && uses_volatile_pointer(&m.hir.types, f));
    let mut b = if fixed_frame {
        SsaBuilder::hand_built(ent_pc, abi.params.len(), f.is_varargs)
    } else {
        // The builder allocates every home and temporary, including
        // over-aligned groups. Escaping addresses retain their storage.
        SsaBuilder::with_movable_slots(ent_pc, abi.params.len(), f.is_varargs, 0)
    };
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
        shared_locals: None,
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
    // A spliced body inherits the caller's slot model.
    func.is_noinline = f.is_noinline || fixed_frame;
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

    fn alloc_temp_addr(&mut self, ty: TypeId) -> Addr {
        let slot = self.alloc_temp_slot(ty);
        self.slot_addr(slot, ty)
    }

    /// The address of the slot `slot`, allocated for a `ty`.
    fn slot_addr(&mut self, slot: i64, ty: TypeId) -> Addr {
        let ptr = self.b.local_addr(slot);
        self.natural_addr(ptr, ty)
    }

    /// The address `ptr`, which has the alignment of `ty`.
    fn natural_addr(&self, ptr: ValueId, ty: TypeId) -> Addr {
        Addr::new(ptr, self.types().align_of(ty))
    }

    /// The address of the local `id`.
    fn local_addr(&mut self, id: LocalId) -> Addr {
        let i = id.0 as usize;
        let local = &self.f.locals[i];
        let align = (local.align).unwrap_or_else(|| self.types().align_of(local.ty));
        if self.local_slots[i] == 0 {
            // The address of a zero-size local has its alignment, too.
            self.local_slots[i] = match align > 8 {
                true => self.b.alloc_synthetic_struct(1, align as i64),
                false => self.b.alloc_synthetic_local(),
            };
        }
        Addr::new(self.b.local_addr(self.local_slots[i]), align)
    }

    /// The address that the pointer `ptr` of type `ty` holds.
    fn pointee_addr(&self, ptr: ValueId, ty: TypeId) -> Addr {
        let align = match self.types().get(ty) {
            TypeKind::Pointer(p) => match p.align {
                Some(align) => u64::from(align),
                None => self.types().align_of(p.child),
            },
            _ => 1,
        };
        Addr::new(ptr, align)
    }

    /// The value of the operand `e` of an operation whose operands `later`
    /// are evaluated after it. An operand held in memory is copied unless
    /// evaluating `later` is known to leave memory unchanged.
    fn lower_operand(&mut self, e: &HirExpr, later: &[&HirExpr]) -> IrVal {
        let v = self.lower_expr(e);
        match v {
            IrVal::Addr(_)
                if !self.terminated && !later.iter().all(|l| l.writes_nothing(self.types())) =>
            {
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

    /// Clears the `ty` at `dst`.
    fn clear(&mut self, dst: Addr, ty: TypeId) {
        let size = self.types().size_of(ty);
        if size > 0 {
            dst.clear(&mut self.b, size);
        }
    }

    fn copy_val_to_addr(&mut self, val: IrVal, dst: Addr, ty: TypeId) {
        let sz = self.types().size_of(ty);
        if sz == 0 {
            return;
        }
        match val {
            IrVal::Void => dst.clear(&mut self.b, sz),
            IrVal::Scalar(v) => self.store_scalar(dst, v, ty),
            IrVal::Addr(src) => dst.copy_from(&mut self.b, src, sz),
        }
    }

    fn load_val_from_addr(&mut self, addr: Addr, ty: TypeId) -> IrVal {
        if self.types().is_zero_sized(ty) {
            return IrVal::Void;
        }
        if self.types().is_aggregate(ty) {
            return IrVal::Addr(addr);
        }
        let lk = load_kind_for(self.types(), ty);
        let v = addr.load(&mut self.b, lk);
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
    fn load_int_limbs(&mut self, addr: Addr, ty: TypeId) -> Limbs {
        let n = self.limb_count(ty);
        let v = load_limbs(&mut self.b, addr, n);
        match self.int_bits(ty) {
            Some((signed, bits)) => normalize_limbs(&mut self.b, &v, signed, bits),
            None => v,
        }
    }

    /// Stores the value `v` of the tag type `ty` at `addr`.
    fn store_tag(&mut self, addr: Addr, v: &ComptimeVal, ty: TypeId) {
        let n = tag_value(self.types(), ty, v);
        if self.types().wide_int_signed(ty).is_none() {
            let tv = self.b.imm(n.low_u128() as i64);
            let sk = store_kind_for(self.types(), ty);
            return addr.store(&mut self.b, tv, sk);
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

    /// The constant `v`, reduced to the integer type `ty` wider than 64 bits,
    /// in a new temporary.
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
    fn store_scalar(&mut self, addr: Addr, v: ValueId, ty: TypeId) {
        if let Some(bits) = self.types().wide_float_bits(ty) {
            float_image::store(&mut self.b, self.m.target, addr, v, bits);
        } else {
            let sk = store_kind_for(self.types(), ty);
            addr.store(&mut self.b, v, sk);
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
                a.load(&mut self.b, LoadKind::int_of_width(w))
            }
            v => self.as_scalar(v, ty),
        }
    }

    /// Whether the packed struct or union `ty` at `a` and `b` hold equal
    /// bits (`eq`) or differ; the bits past its bit size are not compared.
    fn packed_eq(&mut self, a: Addr, b: Addr, ty: TypeId, eq: bool) -> ValueId {
        let (size, bits) = (self.types().size_of(ty), self.types().bit_size_of(ty));
        let mut diff = self.b.imm(0);
        let mut off = 0;
        while off < size {
            let w = [8, 4, 2, 1]
                .into_iter()
                .find(|&w| w <= size - off)
                .unwrap_or(1);
            let lk = LoadKind::int_of_width(w as u8);
            let [x, y] = [a, b].map(|p| p.at(&mut self.b, off).load(&mut self.b, lk));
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

    /// The address of `val`, which a scalar gets by a store in a temporary.
    fn as_addr(&mut self, val: IrVal, ty: TypeId) -> Addr {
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

    /// The address of `val`, or of a copy where it can lack the alignment of `ty`: for code
    /// that takes a bare pointer to a `ty`.
    fn as_aligned_addr(&mut self, val: IrVal, ty: TypeId) -> Addr {
        let addr = self.as_addr(val, ty);
        if self.types().is_zero_sized(ty) || addr.is_aligned(self.types().align_of(ty)) {
            return addr;
        }
        let copy = self.alloc_temp_addr(ty);
        self.copy_val_to_addr(IrVal::Addr(addr), copy, ty);
        copy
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
                let dst = self.slot_addr(slot, rty);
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
                let addr = self.slot_addr(slot, rty);
                return self.load_val_from_addr(addr, rty);
            }
            return IrVal::Void;
        }
        res_val
    }

    fn lower_stmt(&mut self, stmt: &HirStmt) {
        let span = match stmt {
            HirStmt::InitLocal { span, .. }
            | HirStmt::Assign { span, .. }
            | HirStmt::Activate { span, .. } => *span,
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
                        let dst = self.local_addr(*local);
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
                    let bits = self.field_bits(rv, ty);
                    let width = self.types().bit_size_of(ty) as u32;
                    self.store_packed_field(host_addr, host, bit, width, bits);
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
                // The value is complete before it is stored, so a literal is
                // built in the destination only when that makes no difference.
                if matches!(rhs.kind, HirExprKind::Undef)
                    || builds_in_place(rhs) && !self.depends(rhs, lhs)
                {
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
            HirStmt::Activate { holder, member, .. } => {
                let at = self.lower_lvalue(holder);
                if !self.terminated {
                    self.activate(at, holder.ty, *member);
                }
            }
            HirStmt::Expr(e) => {
                let _ = self.lower_expr(e);
            }
            HirStmt::SourceFile(_) => {}
        }
    }

    /// Whether the value `e` may depend on what is stored to `dest` before it
    /// is complete.
    fn depends(&mut self, e: &HirExpr, dest: &HirExpr) -> bool {
        let f = self.f;
        let shared = (self.shared_locals).get_or_insert_with(|| locals_with_address(f));
        let overlap = Overlap {
            types: &self.m.hir.types,
            private: &|l| !f.locals[l.0 as usize].is_var || !shared.contains(&l),
        };
        overlap.depends(e, dest)
    }

    /// Makes the object of type `ty` at `at` hold `member`: its flag, error
    /// code, or tag.
    fn activate(&mut self, at: Addr, ty: TypeId, member: Member) {
        match (member, self.types().get(ty).clone()) {
            (Member::Payload, TypeKind::Optional(c)) => {
                if !self.types().optional_null_is_zero(c) {
                    let flag = self.types().optional_flag_offset(c);
                    let flag = at.at(&mut self.b, flag);
                    let one = self.b.imm(1);
                    flag.store(&mut self.b, one, StoreKind::I8);
                }
            }
            (Member::Payload, TypeKind::ErrorUnion { .. }) => {
                let none = self.b.imm(0);
                at.store(&mut self.b, none, StoreKind::I16);
            }
            (Member::Field(i), TypeKind::Union(u)) => {
                if let Some((tag_ty, offset)) = u.stored_tag() {
                    let tag = at.at(&mut self.b, offset);
                    self.store_tag(tag, u.fields[i].tag(), tag_ty);
                }
            }
            _ => {}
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
                    self.clear(a, ty);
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
                let src = Addr::new(self.b.imm_data(off), *align as u64);
                if self.types().is_aggregate(ty) {
                    let dst = self.alloc_temp_addr(ty);
                    self.copy_val_to_addr(IrVal::Addr(src), dst, ty);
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
                if self.types().is_aggregate(ty) {
                    IrVal::Addr(self.local_addr(*lid))
                } else {
                    let slot = self.local_slots[lid.0 as usize];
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
                IrVal::Scalar(a.ptr)
            }
            HirExprKind::Deref(inner) => {
                let pv = self.lower_expr(inner);
                if self.terminated {
                    return IrVal::Void;
                }
                let ptr = self.as_scalar(pv, inner.ty);
                let addr = self.pointee_addr(ptr, inner.ty);
                self.load_val_from_addr(addr, ty)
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
                self.store_slice(dst, p, l);
                IrVal::Addr(dst)
            }
            HirExprKind::SlicePtr(inner) => {
                let sv = self.lower_expr(inner);
                let saddr = self.as_addr(sv, inner.ty);
                IrVal::Scalar(self.load_slice_ptr(saddr))
            }
            HirExprKind::SliceLen(inner) => {
                let sv = self.lower_expr(inner);
                let saddr = self.as_addr(sv, inner.ty);
                IrVal::Scalar(self.load_slice_len(saddr))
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
                    self.activate(dst, ty, Member::Payload);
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
                    self.activate(dst, ty, Member::Payload);
                    let poff = self.types().error_union_payload_offset(payload);
                    let paddr = dst.at(&mut self.b, poff);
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
                    self.clear(dst, ty);
                    dst.store(&mut self.b, code, StoreKind::I16);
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
                    IrVal::Scalar(addr.load(&mut self.b, LoadKind::U16))
                }
            }
            HirExprKind::ErrorUnionPayload(inner) => {
                let euv = self.lower_expr(inner);
                if self.types().is_zero_sized(ty) {
                    return IrVal::Void;
                }
                let addr = self.as_addr(euv, inner.ty);
                let poff = self.types().error_union_payload_offset(ty);
                let paddr = addr.at(&mut self.b, poff);
                self.load_val_from_addr(paddr, ty)
            }
            HirExprKind::UnionInit { field_idx, payload } => {
                self.lower_union_init(*field_idx, payload.as_deref(), ty)
            }
            HirExprKind::UnionTag(inner) => {
                let uv = self.lower_expr(inner);
                let addr = self.as_addr(uv, inner.ty);
                self.union_tag(addr, inner.ty)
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
                    TypeKind::Union(u) => u.payload_offset,
                    _ => 0,
                };
                let paddr = addr.at(&mut self.b, poff);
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
                            let dst = self.slot_addr(slot, rty);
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
            let bval = self.lower_expr(base);
            if self.terminated {
                return IrVal::Void;
            }
            let baddr = self.as_addr(bval, base.ty);
            let faddr = baddr.at(&mut self.b, s.fields[field_idx].offset);
            return self.load_val_from_addr(faddr, ty);
        }
        IrVal::Void
    }

    /// The declared tag of the union of type `ty` at `addr`, which is that of
    /// the only field that can be active when the union stores none.
    fn union_tag(&mut self, addr: Addr, ty: TypeId) -> IrVal {
        let TypeKind::Union(u) = self.types().get(ty).clone() else {
            return IrVal::Scalar(self.b.imm(0));
        };
        if let Some((tag_ty, offset)) = u.stored_tag() {
            let taddr = addr.at(&mut self.b, offset);
            return self.load_val_from_addr(taddr, tag_ty);
        }
        let only = u.possible_fields(self.types()).next();
        match only.zip(u.tag_type()) {
            Some((f, tag_ty)) => {
                let tag = tag_value(self.types(), tag_ty, f.tag());
                self.tag_operand(&tag, tag_ty)
            }
            None => IrVal::Scalar(self.b.imm(0)),
        }
    }

    fn lower_union_init(
        &mut self,
        field_idx: usize,
        payload: Option<&HirExpr>,
        ty: TypeId,
    ) -> IrVal {
        let dst = self.alloc_temp_addr(ty);
        self.clear(dst, ty);
        if let TypeKind::Union(u) = self.types().get(ty).clone() {
            let f = &u.fields[field_idx];
            self.activate(dst, ty, Member::Field(field_idx));
            if let Some(pe) = payload {
                let pv = self.lower_expr(pe);
                if self.terminated {
                    return IrVal::Void;
                }
                let paddr = dst.at(&mut self.b, u.payload_offset);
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
    fn struct_init_at(&mut self, fields: &[(usize, HirExpr)], ty: TypeId, dst: Addr) {
        let TypeKind::Struct(sinfo) = self.types().get(ty).clone() else {
            return;
        };
        for (fidx, fe) in fields {
            let f = &sinfo.fields[*fidx];
            if f.is_comptime || self.types().is_zero_sized(f.ty) {
                let _ = self.lower_expr(fe);
                if self.terminated {
                    return;
                }
                continue;
            }
            if sinfo.layout == ContainerLayout::Packed {
                let fv = self.lower_expr(fe);
                if self.terminated {
                    return;
                }
                let bits = self.field_bits(fv, f.ty);
                self.store_packed_field(dst, sinfo.size, f.bit_offset, f.bit_width, bits);
                continue;
            }
            let faddr = dst.at(&mut self.b, f.offset);
            self.lower_into(fe, faddr, f.ty);
            if self.terminated {
                return;
            }
        }
    }

    /// Lowers `expr` into the `ty` object at `dst`, as Zig's result
    /// locations: an aggregate `undefined` and struct, array and splat
    /// literals are built in place, another value is lowered and copied.
    fn lower_into(&mut self, expr: &HirExpr, dst: Addr, ty: TypeId) {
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
                self.activate(dst, ty, Member::Payload);
                self.lower_into(inner, dst, inner.ty);
            }
            HirExprKind::ErrorUnionOk(inner) if in_place && builds_in_place(inner) => {
                self.activate(dst, ty, Member::Payload);
                let poff = self.types().error_union_payload_offset(inner.ty);
                let paddr = dst.at(&mut self.b, poff);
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
    fn splat_at(&mut self, v: IrVal, dst: Addr, ty: TypeId, sentinel: Option<&HirExpr>) {
        let TypeKind::Array(a) = self.types().get(ty).clone() else {
            return;
        };
        let esz = self.types().size_of(a.child);
        if a.len * esz > 64 {
            let count = self.b.imm(a.len as i64);
            self.fill_elems(dst, count, v, a.child);
        } else {
            for i in 0..a.len {
                let eaddr = dst.at(&mut self.b, i * esz);
                self.copy_val_to_addr(v, eaddr, a.child);
            }
        }
        if let Some(end) = sentinel {
            let at = dst.at(&mut self.b, a.len * esz);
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
            for e in elems {
                let _ = self.lower_expr(e);
            }
            return IrVal::Void;
        }
        let dst = self.alloc_temp_addr(ty);
        if let TypeKind::Vector(_) = self.types().get(ty) {
            self.clear(dst, ty);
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
        dst: Addr,
    ) {
        let TypeKind::Array(a) = self.types().get(ty).clone() else {
            return;
        };
        let esz = self.types().size_of(a.child);
        for (i, e) in elems.iter().chain(sentinel).enumerate() {
            let eaddr = dst.at(&mut self.b, i as u64 * esz);
            self.lower_into(e, eaddr, a.child);
            if self.terminated {
                return;
            }
        }
    }

    /// Stores `val` in each of the `count` `elem_ty` elements at `dst`: one
    /// `memset` for a byte element, a loop otherwise.
    fn fill_elems(&mut self, dst: Addr, count: ValueId, val: IrVal, elem_ty: TypeId) {
        let esz = self.types().size_of(elem_ty);
        if esz == 1 {
            let sv = if self.types().is_aggregate(elem_ty) {
                let a = self.as_addr(val, elem_ty);
                a.load(&mut self.b, LoadKind::U8)
            } else {
                self.as_scalar(val, elem_ty)
            };
            let _ = self.m.emit_c_call(
                &mut self.b,
                "memset",
                &[TypeId::USIZE, TypeId::I32, TypeId::USIZE],
                TypeId::USIZE,
                vec![dst.ptr, sv, count],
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
            let off = self.b.binop_imm(BinOp::Mul, i, esz as i64);
            let ea = dst.at_multiple(&mut self.b, off, esz);
            self.copy_val_to_addr(val, ea, elem_ty);
            let ni = self.b.binop_imm(BinOp::Add, i, 1);
            self.b.store_local(idx, ni, StoreKind::I64);
            self.b.jmp(bb_h);
            self.b.switch_to(bb_e);
        }
    }

    /// Fills the `size` bytes at `addr` with 0xaa.
    fn fill_undefined(&mut self, addr: Addr, size: u64) {
        if size > 64 {
            let (byte, len) = (self.b.imm(0xaa), self.b.imm(size as i64));
            let args = vec![addr.ptr, byte, len];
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
            addr.at(&mut self.b, off).store(&mut self.b, word, kind);
            off += step;
        }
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
        // The places that get the copy of an output.
        let mut copied: Vec<(Addr, Addr, TypeId)> = Vec::new();
        let mut result: Option<(Addr, TypeId)> = None;

        for (idx, out) in outputs.iter().enumerate() {
            names.push(out.name.as_str());
            let is_rw = out.constraint.starts_with('+');
            let early_clobber = crate::badc_codegen::asm::asm_early_clobber(&out.constraint);
            let constraint = crate::zig::asm::constraint_class(target, &out.constraint, true, idx)
                .unwrap_or(AsmConstraint::Reg);
            let regs = crate::zig::asm::regs(target, constraint, &out.constraint);
            let addr = match &out.target {
                Some(tgt) => self.lower_lvalue(tgt),
                None => self.alloc_temp_addr(out.ty),
            };
            if self.terminated {
                return IrVal::Void;
            }
            if ret_output == Some(idx) {
                result = Some((addr, out.ty));
            }
            let (width, _) = self.asm_operand_width(&out.constraint, constraint, out.ty);
            let in_memory = matches!(constraint, AsmConstraint::Mem | AsmConstraint::MemBase);
            let ptr = if in_memory || addr.is_aligned(u64::from(width)) {
                addr.ptr
            } else {
                let copy = self.alloc_temp_addr(out.ty);
                if is_rw {
                    self.copy_val_to_addr(IrVal::Addr(addr), copy, out.ty);
                }
                copied.push((addr, copy, out.ty));
                copy.ptr
            };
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
                regs,
            });
            args.push(ptr);
        }

        for inp in inputs {
            names.push(inp.name.as_str());
            let constraint =
                crate::zig::asm::constraint_class(target, &inp.constraint, false, outputs.len())
                    .unwrap_or(AsmConstraint::Reg);
            let regs = crate::zig::asm::regs(target, constraint, &inp.constraint);
            let class = crate::badc_codegen::asm::asm_constraint_class(&operands, constraint);
            let (width, scalar_fp) = self.asm_operand_width(&inp.constraint, class, inp.expr.ty);
            let val = if matches!(constraint, AsmConstraint::Mem | AsmConstraint::MemBase) {
                self.lower_lvalue(&inp.expr).ptr
            } else {
                let v = self.lower_expr(&inp.expr);
                // A 16-byte SIMD operand passes the address of its value.
                match width {
                    16 => self.as_aligned_addr(v, inp.expr.ty).ptr,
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
                regs,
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
            late_clobbers: (0, 0),
            clobber_memory,
            basic,
            volatile: volatile || basic || outputs.is_empty(),
        };
        self.b.inline_asm(Box::new(block), args);
        for (addr, copy, ty) in copied {
            self.copy_val_to_addr(IrVal::Addr(copy), addr, ty);
        }
        match result {
            Some((addr, ty)) => self.load_val_from_addr(addr, ty),
            None => IrVal::Void,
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

/// The locals of `f` whose address, or that of a part of them, is taken.
fn locals_with_address(f: &HirFn) -> BTreeSet<LocalId> {
    fn visit(e: &HirExpr, out: &mut BTreeSet<LocalId>) {
        if let HirExprKind::AddrOf(place) = &e.kind {
            let mut part = place;
            while let HirExprKind::Field { base, .. }
            | HirExprKind::Index { base, .. }
            | HirExprKind::OptionalUnwrap { base, .. }
            | HirExprKind::UnionPayload { base, .. }
            | HirExprKind::ErrorUnionPayload(base) = &part.kind
            {
                part = base;
            }
            if let HirExprKind::Local(l) = part.kind {
                out.insert(l);
            }
        }
        e.for_each_child(&mut |c| visit(c, out));
    }
    let mut out = BTreeSet::new();
    f.body.for_each_expr(&mut |e| visit(e, &mut out));
    out
}

/// Whether `e` is a literal that can be built in a destination: a struct or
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
