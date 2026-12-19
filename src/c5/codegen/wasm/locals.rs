//! Local variable typing, parameter promotion, and shadow-stack frame layout
//! for WebAssembly functions.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use super::abi::{FuncAbi, ParamLowering, caller_va_slot_layout};
use super::encode::ValType;
use crate::c5::compiler::types::strip_unsigned;
use crate::c5::ir::{FunctionSsa, Inst, LoadKind, StoreKind, is_fp_arith_op};
use crate::c5::op::Intrinsic;
use crate::c5::token::Ty;

/// How an SSA argument cell (`off >= 2`, i.e. parameter index `pos = off - 2`)
/// is accessed inside the function body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamHome {
    /// Kept in a Wasm local (zero linear-memory traffic).
    Local { idx: u32, ty: ValType },
    /// Stored in the function's shadow-stack frame at `fp + offset`.
    Memory { offset: u32 },
    /// Aggregate parameter written directly into `param_local_slots[pos]`.
    AggSlot { slot: i64 },
    /// Empty aggregate parameter (no storage).
    Empty,
}

/// Complete local and shadow-stack layout for one Wasm function.
#[derive(Debug)]
pub(crate) struct LocalLayout {
    /// Wasm `ValType` of every SSA instruction (`len == func.insts.len()`).
    pub val_types: Vec<ValType>,
    /// Whether each SSA instruction is live (dead pure instructions are skipped).
    pub live: Vec<bool>,
    /// Wasm local index assigned to each SSA instruction (`u32::MAX` if no value / dead).
    pub val_locals: Vec<u32>,
    /// Declared non-parameter locals `(count, ValType)` run-length encoded for the
    /// Wasm Code section.
    pub decl_locals: Vec<(u32, ValType)>,
    /// Where each SSA parameter `pos in 0..func.n_params` lives.
    pub param_homes: Vec<ParamHome>,
    /// Shadow-stack frame local `$__fp` (`i32`), present iff `frame_bytes > 0`
    /// or `has_alloca` or `needs_frame_ptr`.
    pub fp_local: Option<u32>,
    /// Saved `$__stack_pointer` local (`i32`) for dynamic-SP / over-aligned frames.
    pub saved_sp_local: Option<u32>,
    /// State local (`i32`) for `StructuredCfg::Dispatch`.
    pub state_local: Option<u32>,
    /// Reusable scratch locals per value type (for parallel phi cycles,
    /// struct copies, atomic RMW/CAS, and memops).
    pub scratch_i32: [u32; 3],
    pub scratch_i64: [u32; 3],
    pub scratch_f32: u32,
    pub scratch_f64: u32,
    pub scratch_v128: Option<u32>,
    /// Fixed shadow-stack frame size in bytes (16-byte aligned; 0 for leaf fns).
    pub frame_bytes: u32,
    /// Frame alignment requirement (>= 16; > 16 triggers dynamic SP realignment).
    pub frame_align: u32,
    /// Whether `$__stack_pointer` is touched at all (`false` -> zero SP traffic).
    pub needs_stack: bool,
    /// Byte offset from `$__fp` of each negative slot group (`locals_base`),
    /// where negative slot `off` (`-locals <= off < 0`) sits at
    /// `locals_base + (locals + off) * 8`.
    pub locals_count: usize,
    pub locals_base: u32,
    /// Byte offset from `$__fp` of the over-aligned region (`over_aligned`).
    pub realign_base: u32,
    /// Byte offset from `$__fp` of the outgoing variadic-args scratch buffer.
    pub va_buf_base: u32,
    /// Byte offset from `$__fp` of the outgoing `ByRef`/return scratch space.
    pub mem_param_offsets: BTreeMap<usize, u32>,
}

impl LocalLayout {
    /// Resolve any SSA frame slot `off` (`off < 0` or `off >= 2`) to its byte
    /// offset relative to `$__fp` (returning `None` for promoted Wasm-local params).
    pub(crate) fn slot_fp_offset(&self, func: &FunctionSsa, off: i64) -> Option<u32> {
        if off < 0 {
            if let Some(m) = func.over_aligned.iter().find(|m| m.slot == off) {
                return Some(self.realign_base + m.off as u32);
            }
            let slot_n = usize::try_from(-off).ok()?;
            if slot_n < 1 || slot_n > self.locals_count {
                return None;
            }
            Some(self.locals_base + ((self.locals_count - slot_n) * 8) as u32)
        } else if off >= 2 {
            let pos = usize::try_from(off - 2).ok()?;
            self.mem_param_offsets.get(&pos).copied()
        } else {
            None
        }
    }

    /// Return the promoted Wasm local for argument slot `off >= 2`, if any.
    pub(crate) fn promoted_param(&self, off: i64) -> Option<(u32, ValType)> {
        if off < 2 {
            return None;
        }
        let pos = usize::try_from(off - 2).ok()?;
        match self.param_homes.get(pos).copied() {
            Some(ParamHome::Local { idx, ty }) => Some((idx, ty)),
            _ => None,
        }
    }

    /// Scratch local for breaking parallel phi-copy cycles of type `ty`.
    pub(crate) fn phi_scratch(&self, ty: ValType) -> u32 {
        match ty {
            ValType::I32 => self.scratch_i32[0],
            ValType::I64 => self.scratch_i64[0],
            ValType::F32 => self.scratch_f32,
            ValType::F64 => self.scratch_f64,
            ValType::V128 | ValType::FuncRef => self.scratch_i64[0],
        }
    }
}

/// Compute the Wasm `ValType` of every SSA instruction in `func`: integers and
/// pointers use `i64`, `f32_values` use `f32`, other floats use `f64`.
pub(crate) fn compute_val_types(func: &FunctionSsa) -> Vec<ValType> {
    let n = func.insts.len();
    let mut types = vec![ValType::I64; n];
    for (i, inst) in func.insts.iter().enumerate() {
        let is_f32 = func.f32_values.get(i).copied().unwrap_or(false);
        types[i] = match inst {
            Inst::Imm(_) => {
                if is_f32 {
                    ValType::F32
                } else {
                    ValType::I64
                }
            }
            Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. }
            | Inst::Phi { kind, .. }
            | Inst::ParamRef { kind, .. }
            | Inst::Select { kind, .. } => load_kind_valtype(*kind, is_f32),
            Inst::Store { kind, .. }
            | Inst::StoreLocal { kind, .. }
            | Inst::StoreIndexed { kind, .. } => store_kind_valtype(*kind, is_f32),
            Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
                if is_fp_arith_op(*op) {
                    if is_f32 { ValType::F32 } else { ValType::F64 }
                } else {
                    ValType::I64
                }
            }
            Inst::Fneg(_) => {
                if is_f32 {
                    ValType::F32
                } else {
                    ValType::F64
                }
            }
            Inst::FpCast { kind, .. } => {
                use crate::c5::ir::FpCastKind as K;
                match kind {
                    K::F64ToF32 => ValType::F32,
                    K::IntToFp | K::UIntToFp => {
                        if is_f32 {
                            ValType::F32
                        } else {
                            ValType::F64
                        }
                    }
                    K::F32ToF64 | K::BitsFp => ValType::F64,
                    K::FpToInt | K::UFpToInt | K::FpBits => ValType::I64,
                }
            }
            Inst::Copy { is_fp, value } => {
                if *is_fp {
                    if is_f32 {
                        ValType::F32
                    } else if (*value as usize) < i {
                        types[*value as usize]
                    } else {
                        ValType::F64
                    }
                } else {
                    ValType::I64
                }
            }
            Inst::Intrinsic { kind, .. } => match Intrinsic::from_i64(*kind) {
                Some(
                    Intrinsic::Sqrtf
                    | Intrinsic::Fabsf
                    | Intrinsic::Floorf
                    | Intrinsic::Ceilf
                    | Intrinsic::Truncf,
                ) => ValType::F32,
                Some(
                    Intrinsic::Sqrt
                    | Intrinsic::Fabs
                    | Intrinsic::Floor
                    | Intrinsic::Ceil
                    | Intrinsic::Trunc,
                ) => ValType::F64,
                _ => ValType::I64,
            },
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                if call.ret_agg.is_some() {
                    ValType::I64
                } else if call.fp_return {
                    let tag_f32 = call
                        .ret_type_tag
                        .is_some_and(|t| strip_unsigned(t) == Ty::Float as i64);
                    if is_f32 || tag_f32 {
                        ValType::F32
                    } else {
                        ValType::F64
                    }
                } else {
                    ValType::I64
                }
            }
            _ => ValType::I64,
        };
    }
    types
}

fn load_kind_valtype(kind: LoadKind, is_f32: bool) -> ValType {
    match kind {
        LoadKind::F32 => {
            if is_f32 {
                ValType::F32
            } else {
                ValType::F64
            }
        }
        LoadKind::F64 | LoadKind::F80 | LoadKind::F128 => ValType::F64,
        LoadKind::V128 => ValType::V128,
        _ => ValType::I64,
    }
}

fn store_kind_valtype(kind: StoreKind, is_f32: bool) -> ValType {
    match kind {
        StoreKind::F32 => {
            if is_f32 {
                ValType::F32
            } else {
                ValType::F64
            }
        }
        StoreKind::F64 | StoreKind::F80 | StoreKind::F128 => ValType::F64,
        StoreKind::V128 => ValType::V128,
        _ => ValType::I64,
    }
}

/// Compute `(live, has_use)` for the SSA instructions of `func` via backward
/// reachability from side-effecting instructions and reachable block
/// terminators. Pure instructions with `!live[i]` are skipped entirely;
/// side-effecting instructions with `!has_use[i]` need no Wasm local.
pub(crate) fn compute_live_insts(func: &FunctionSsa) -> (Vec<bool>, Vec<bool>) {
    let n_blocks = func.blocks.len();
    let graph = crate::c5::codegen::ssa::mem2reg::SuccGraph::current(func);
    let mut blk_reach = vec![false; n_blocks];
    let mut blk_work = Vec::new();
    let seed_blk = |b: usize, reach: &mut [bool], work: &mut Vec<usize>| {
        if b < reach.len() && !reach[b] {
            reach[b] = true;
            work.push(b);
        }
    };
    if n_blocks > 0 {
        seed_blk(0, &mut blk_reach, &mut blk_work);
    }
    for &b in &func.computed_goto_targets {
        seed_blk(b as usize, &mut blk_reach, &mut blk_work);
    }
    for r in &func.label_data_relocs {
        seed_blk(r.block as usize, &mut blk_reach, &mut blk_work);
    }
    while let Some(b) = blk_work.pop() {
        for v in func.blocks[b].inst_range.clone() {
            if let Inst::BlockAddr(tb) = func.insts[v as usize] {
                seed_blk(tb as usize, &mut blk_reach, &mut blk_work);
            }
        }
        for &tb in graph.of(b as crate::c5::ir::BlockId) {
            seed_blk(tb as usize, &mut blk_reach, &mut blk_work);
        }
    }

    let n = func.insts.len();
    let mut live = vec![false; n];
    let mut has_use = vec![false; n];
    let mut work: Vec<u32> = Vec::new();
    let mark = |v: u32, live: &mut [bool], work: &mut Vec<u32>| {
        let vi = v as usize;
        if vi < live.len() && !live[vi] {
            live[vi] = true;
            work.push(v);
        }
    };
    for (b, block) in func.blocks.iter().enumerate() {
        if !blk_reach[b] {
            continue;
        }
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if !func.is_pure(inst) {
                mark(v, &mut live, &mut work);
            }
        }
        block.terminator.for_each_operand(|u| {
            if (u as usize) < has_use.len() {
                has_use[u as usize] = true;
            }
            mark(u, &mut live, &mut work);
        });
    }
    while let Some(v) = work.pop() {
        func.insts[v as usize].for_each_operand(|u| {
            if (u as usize) < has_use.len() {
                has_use[u as usize] = true;
            }
            mark(u, &mut live, &mut work);
        });
    }
    (live, has_use)
}

/// Whether `inst` produces an SSA value that needs a Wasm local.
pub(crate) fn inst_has_value(inst: &Inst) -> bool {
    !matches!(
        inst,
        Inst::Imm(_)
            | Inst::Mzero { .. }
            | Inst::Mcpy { .. }
            | Inst::AtomicStore { .. }
            | Inst::AllocaInit(_)
            | Inst::LifetimeEnd(_)
            | Inst::InlineAsm { .. }
            | Inst::AggParts { .. }
            | Inst::Undef
    )
}

/// Build the complete local and shadow-stack layout for `func`.
pub(crate) fn build_layout(
    func: &FunctionSsa,
    abi: &FuncAbi,
    needs_dispatch: bool,
    callee_variadic: &impl Fn(&Inst) -> bool,
) -> LocalLayout {
    let val_types = compute_val_types(func);
    let (live, has_use) = compute_live_insts(func);
    let mut alloc = LocalAlloc::new(abi.sig.params.len() as u32);

    // 1. Scan slot usage, frame needs, and outgoing variadic buffer max size.
    let mut max_neg_slot: usize = 0;
    let mut escaped_params: BTreeSet<usize> = BTreeSet::new();
    let mut param_load_max: BTreeMap<usize, u8> = BTreeMap::new();
    let mut param_store_min: BTreeMap<usize, u8> = BTreeMap::new();
    let mut param_bad_bank: BTreeSet<usize> = BTreeSet::new();
    let mut has_alloca = false;
    let mut needs_frame_ptr = false;
    let mut max_va_buf: u32 = 0;

    let mut note_neg = |off: i64| {
        if off < 0 && !func.over_aligned.iter().any(|m| m.slot == off) {
            max_neg_slot = max_neg_slot.max((-off) as usize);
        }
    };

    for &slot in &func.param_local_slots {
        note_neg(slot);
    }
    for &(base, cells) in &func.multi_cell_slots {
        if base < 0 {
            note_neg(base);
            if cells > 0 {
                note_neg(base + cells - 1);
            }
        }
    }

    for (i, inst) in func.insts.iter().enumerate() {
        if !live[i] {
            continue;
        }
        match inst {
            Inst::AllocaInit(s) if *s != 0 => {
                has_alloca = true;
                note_neg(*s);
            }
            Inst::LocalAddr(off) => {
                if *off < 0 {
                    note_neg(*off);
                } else if *off >= 2 {
                    escaped_params.insert((*off - 2) as usize);
                }
            }
            Inst::LoadLocal {
                off,
                disp,
                kind,
                volatile,
            } => {
                if *off < 0 {
                    note_neg(*off);
                } else if *off >= 2 {
                    let pos = (*off - 2) as usize;
                    if *disp != 0 || *volatile {
                        escaped_params.insert(pos);
                    } else if let Some(pl) = abi.params.get(pos) {
                        check_param_access_kind(
                            *pl,
                            kind.int_bytes().is_some(),
                            kind.bytes(),
                            pos,
                            &mut param_bad_bank,
                        );
                        let w = kind.bytes();
                        let e = param_load_max.entry(pos).or_insert(0);
                        *e = (*e).max(w);
                    }
                }
            }
            Inst::StoreLocal {
                off,
                disp,
                kind,
                volatile,
                ..
            } => {
                if *off < 0 {
                    note_neg(*off);
                } else if *off >= 2 {
                    let pos = (*off - 2) as usize;
                    if *disp != 0 || *volatile {
                        escaped_params.insert(pos);
                    } else if let Some(pl) = abi.params.get(pos) {
                        check_param_access_kind(
                            *pl,
                            kind.int_bytes().is_some(),
                            kind.bytes(),
                            pos,
                            &mut param_bad_bank,
                        );
                        let w = kind.bytes();
                        let e = param_store_min.entry(pos).or_insert(u8::MAX);
                        *e = (*e).min(w);
                    }
                }
            }
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                if call.ret_slot_local < 0 {
                    note_neg(call.ret_slot_local);
                }
                if callee_variadic(inst) {
                    let fixed = call.fixed_args.min(call.args.len());
                    let mut cur: u32 = 0;
                    for pos in fixed..call.args.len() {
                        let (align, size) = caller_va_slot_layout(call, pos, &func.agg_descs);
                        if size > 0 {
                            cur = cur.next_multiple_of(align);
                            cur += size;
                        }
                    }
                    max_va_buf = max_va_buf.max(cur.next_multiple_of(16));
                }
            }
            Inst::Intrinsic { kind, .. } => match Intrinsic::from_i64(*kind) {
                Some(Intrinsic::Alloca | Intrinsic::AllocaSave | Intrinsic::AllocaRestore) => {
                    has_alloca = true;
                }
                Some(Intrinsic::FrameAddress) => {
                    needs_frame_ptr = true;
                }
                _ => {}
            },
            _ => {}
        }
    }

    // 2. Decide each parameter's home (promoted Wasm local vs shadow-stack slot).
    let mut param_homes = Vec::with_capacity(func.n_params);
    let mut mem_params = Vec::new();
    for (pos, &pl) in abi.params.iter().enumerate().take(func.n_params) {
        match pl {
            ParamLowering::Empty => param_homes.push(ParamHome::Empty),
            ParamLowering::UnboxedAgg { .. } | ParamLowering::PairI64 { .. } => {
                let slot = func.param_local_slots.get(pos).copied().unwrap_or(0);
                if slot < 0 {
                    note_neg(slot);
                    param_homes.push(ParamHome::AggSlot { slot });
                } else {
                    mem_params.push(pos);
                    param_homes.push(ParamHome::Memory { offset: 0 });
                }
            }
            ParamLowering::Scalar { ty, .. } => {
                let partial_store = param_store_min
                    .get(&pos)
                    .zip(param_load_max.get(&pos))
                    .is_some_and(|(&sw, &lw)| sw < lw);
                let can_promote = !escaped_params.contains(&pos)
                    && !param_bad_bank.contains(&pos)
                    && !partial_store;
                if can_promote {
                    let local_ty = match ty {
                        ValType::I32 | ValType::I64 => ValType::I64,
                        ValType::F32 => ValType::F32,
                        ValType::F64 => ValType::F64,
                        other => other,
                    };
                    let idx = alloc.push(local_ty);
                    param_homes.push(ParamHome::Local { idx, ty: local_ty });
                } else {
                    mem_params.push(pos);
                    param_homes.push(ParamHome::Memory { offset: 0 });
                }
            }
        }
    }

    // 3. Lay out the shadow-stack frame (all offsets >= 0 relative to `$__fp`).
    // Order: [over-aligned region (at offset 0 so `$__fp` alignment guarantees it)]
    //        [outgoing varargs buffer (16-aligned)]
    //        [negative locals (8-aligned)]
    //        [escaped parameter cells (8-aligned)]
    let mut cursor: u32 = 0;
    let realign_base = cursor;
    let realign_bytes = func.realign_region_bytes.max(0) as u32;
    if realign_bytes > 0 {
        cursor += realign_bytes;
    }
    let va_buf_base = cursor.next_multiple_of(16);
    if max_va_buf > 0 {
        cursor = va_buf_base + max_va_buf;
    }
    let locals_base = cursor.next_multiple_of(8);
    if max_neg_slot > 0 {
        cursor = locals_base + (max_neg_slot * 8) as u32;
    }
    let mut mem_param_offsets = BTreeMap::new();
    for pos in mem_params {
        let off = cursor.next_multiple_of(8);
        cursor = off + 8;
        mem_param_offsets.insert(pos, off);
        param_homes[pos] = ParamHome::Memory { offset: off };
    }

    let frame_align = (func.frame_align.max(16) as u32).next_power_of_two();
    let frame_bytes = if cursor == 0 {
        0
    } else {
        cursor.next_multiple_of(16)
    };
    let needs_stack = frame_bytes > 0 || has_alloca || needs_frame_ptr;
    let dynamic_sp = has_alloca || frame_align > 16;

    // 4. Allocate frame/state/scratch locals and per-SSA-value locals.
    let fp_local = needs_stack.then(|| alloc.push(ValType::I32));
    let saved_sp_local = dynamic_sp.then(|| alloc.push(ValType::I32));
    let state_local = needs_dispatch.then(|| alloc.push(ValType::I32));
    let scratch_i32 = [
        alloc.push(ValType::I32),
        alloc.push(ValType::I32),
        alloc.push(ValType::I32),
    ];
    let scratch_i64 = [
        alloc.push(ValType::I64),
        alloc.push(ValType::I64),
        alloc.push(ValType::I64),
    ];
    let scratch_f32 = alloc.push(ValType::F32);
    let scratch_f64 = alloc.push(ValType::F64);
    let needs_v128_scratch = func.agg_descs.iter().any(|d| d.vector && d.size == 16);
    let scratch_v128 = needs_v128_scratch.then(|| alloc.push(ValType::V128));

    let mut val_locals = vec![u32::MAX; func.insts.len()];
    for (i, inst) in func.insts.iter().enumerate() {
        if live[i] && has_use[i] && inst_has_value(inst) {
            val_locals[i] = alloc.push(val_types[i]);
        }
    }

    LocalLayout {
        val_types,
        live,
        val_locals,
        decl_locals: alloc.finish(),
        param_homes,
        fp_local,
        saved_sp_local,
        state_local,
        scratch_i32,
        scratch_i64,
        scratch_f32,
        scratch_f64,
        scratch_v128,
        frame_bytes,
        frame_align,
        needs_stack,
        locals_count: max_neg_slot,
        locals_base,
        realign_base,
        va_buf_base,
        mem_param_offsets,
    }
}

fn check_param_access_kind(
    pl: ParamLowering,
    access_is_int: bool,
    access_bytes: u8,
    pos: usize,
    bad: &mut BTreeSet<usize>,
) {
    if let ParamLowering::Scalar { ty, .. } = pl {
        let ok = match ty {
            ValType::I32 | ValType::I64 => access_is_int,
            ValType::F32 => !access_is_int && access_bytes == 4,
            ValType::F64 => !access_is_int && access_bytes == 8,
            _ => false,
        };
        if !ok {
            bad.insert(pos);
        }
    }
}

struct LocalAlloc {
    next: u32,
    runs: Vec<(u32, ValType)>,
}

impl LocalAlloc {
    fn new(param_count: u32) -> Self {
        Self {
            next: param_count,
            runs: Vec::new(),
        }
    }

    fn push(&mut self, ty: ValType) -> u32 {
        let idx = self.next;
        self.next += 1;
        if let Some(last) = self.runs.last_mut()
            && last.1 == ty
        {
            last.0 += 1;
        } else {
            self.runs.push((1, ty));
        }
        idx
    }

    fn finish(self) -> Vec<(u32, ValType)> {
        self.runs
    }
}
