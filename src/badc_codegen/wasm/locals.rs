//! Local variable typing, `i32` narrowing, expression-tree stackification,
//! local coalescing, parameter promotion, and shadow-stack frame layout for
//! WebAssembly functions.

use alloc::collections::{BTreeMap, BTreeSet, BinaryHeap};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use super::abi::{FuncAbi, ParamLowering, ReturnLowering, call_abi, caller_va_slot_layout};
use super::encode::ValType;
use crate::badc_codegen::ir::{
    BinOp, BlockId, FpCastKind, FunctionSsa, IndexExt, Inst, LoadKind, NO_VALUE, StoreKind,
    Terminator, ValueId, is_fp_arith_op, is_fp_comparison_op, is_int_comparison_op,
};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::passes::layout::rpo_numbers;
use crate::badc_codegen::passes::narrow::{is_cmp32, is_div32};
use crate::badc_codegen::passes::value_range::Ranges;
use crate::badc_codegen::ssa::liveness::BlockLiveness;
use crate::badc_codegen::target::Target;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{is_void_ty, strip_unsigned};

/// How an SSA argument cell (`off >= 2`, i.e. parameter index `pos = off - 2`)
/// is accessed inside the function body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamHome {
    /// Kept in a Wasm local (either the incoming Wasm parameter or a copy).
    Local { idx: u32, ty: ValType },
    /// Stored in the function's shadow-stack frame at `fp + offset`.
    Memory { offset: u32 },
    /// Aggregate parameter written directly into `param_local_slots[pos]`.
    AggSlot { slot: i64 },
    /// Empty aggregate parameter (no storage).
    Empty,
}

/// Known upper-32-bit extension state of an SSA integer value (in 64-bit SSA
/// semantics): `sign` when bits 32..63 equal bit 31, `zero` when bits 32..63
/// are all zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Ext32 {
    pub sign: bool,
    pub zero: bool,
}

impl Ext32 {
    pub(crate) const NONE: Self = Self {
        sign: false,
        zero: false,
    };
    const SIGN: Self = Self {
        sign: true,
        zero: false,
    };
    const ZERO: Self = Self {
        sign: false,
        zero: true,
    };
    const BOTH: Self = Self {
        sign: true,
        zero: true,
    };

    #[inline]
    pub(crate) const fn any(self) -> bool {
        self.sign || self.zero
    }

    #[inline]
    const fn join(self, other: Self) -> Self {
        Self {
            sign: self.sign || other.sign,
            zero: self.zero || other.zero,
        }
    }

    #[inline]
    const fn meet(self, other: Self) -> Self {
        Self {
            sign: self.sign && other.sign,
            zero: self.zero && other.zero,
        }
    }
}

fn imm_ext32(imm: i64) -> Ext32 {
    Ext32 {
        sign: imm == imm as i32 as i64,
        zero: (0..=u32::MAX as i64).contains(&imm),
    }
}

fn load_ext32(kind: LoadKind) -> Ext32 {
    match kind {
        LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => Ext32::SIGN,
        LoadKind::U8 | LoadKind::U16 => Ext32::BOTH,
        LoadKind::U32 => Ext32::ZERO,
        _ => Ext32::NONE,
    }
}

/// True when `v` is provably an integer in `0..32`, so 32-bit and 64-bit
/// shift counts agree without modulo-32 aliasing.
pub(crate) fn is_shift_lt_32(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts.get(v as usize) {
        Some(Inst::Imm(k)) => (0..32).contains(k),
        Some(Inst::BinopI {
            op: BinOp::And,
            rhs_imm,
            ..
        }) => (0..32).contains(rhs_imm),
        _ => false,
    }
}

/// Whether integer comparison instruction `v` produces the same result when
/// evaluated at 32-bit Wasm width as at 64-bit SSA width.
pub(crate) fn is_wasm_cmp32(func: &FunctionSsa, ext: &[Ext32], v: ValueId) -> bool {
    if is_cmp32(&func.cmp32, v) {
        return true;
    }
    let (bop, lhs, rhs_ext) = match func.insts.get(v as usize) {
        Some(&Inst::Binop { op, lhs, rhs }) => (
            op,
            lhs,
            ext.get(rhs as usize).copied().unwrap_or(Ext32::NONE),
        ),
        Some(&Inst::BinopI { op, lhs, rhs_imm }) => (op, lhs, imm_ext32(rhs_imm)),
        _ => return false,
    };
    let lhs_ext = ext.get(lhs as usize).copied().unwrap_or(Ext32::NONE);
    match bop {
        BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge => lhs_ext.sign && rhs_ext.sign,
        BinOp::Ult | BinOp::Ugt | BinOp::Ule | BinOp::Uge => lhs_ext.zero && rhs_ext.zero,
        BinOp::Eq | BinOp::Ne => (lhs_ext.sign && rhs_ext.sign) || (lhs_ext.zero && rhs_ext.zero),
        _ => false,
    }
}

/// Complete local and shadow-stack layout for one Wasm function.
#[derive(Debug)]
pub(crate) struct LocalLayout {
    /// Wasm `ValType` of every SSA instruction (`len == func.insts.len()`).
    pub val_types: Vec<ValType>,
    /// Forward-proven 32-bit sign/zero-extension facts for every SSA value.
    pub ext32: Vec<Ext32>,
    /// Whether each SSA instruction is live (dead pure instructions are skipped).
    pub live: Vec<bool>,
    /// Whether `v` is tree-inlined directly onto the Wasm operand stack at its
    /// single consumer in the same block (skips def-site emission and local).
    pub tree_inline: Vec<bool>,
    /// Whether `ParamRef` instruction `v` reads its incoming Wasm parameter
    /// directly without emitting a copy or allocating a new local.
    pub direct_param_ref: Vec<bool>,
    /// Wasm local index assigned to each SSA instruction (`u32::MAX` if none).
    pub val_locals: Vec<u32>,
    /// Declared non-parameter locals `(count, ValType)` before lazy scratches.
    pub decl_locals: Vec<(u32, ValType)>,
    /// Next free Wasm local index (for on-demand scratch locals during emission).
    pub next_local: u32,
    /// Where each SSA parameter `pos in 0..func.n_params` lives.
    pub param_homes: Vec<ParamHome>,
    /// Shadow-stack frame local `$__fp` (`i32`), present iff `needs_stack`.
    pub fp_local: Option<u32>,
    /// Saved `$__stack_pointer` local (`i32`) for dynamic-SP / over-aligned frames.
    pub saved_sp_local: Option<u32>,
    /// State local (`i32`) for `StructuredCfg::Dispatch`.
    pub state_local: Option<u32>,
    /// Caught `longjmp` `env` pointer local (`i32`/`i64`), present iff `has_setjmp`.
    pub lj_env_local: Option<u32>,
    /// Caught `longjmp` `val` local (`i32`), present iff `has_setjmp`.
    pub lj_val_local: Option<u32>,
    /// Fixed shadow-stack frame size in bytes (16-byte aligned; 0 for leaf fns).
    pub frame_bytes: u32,
    /// Frame alignment requirement (>= 16; > 16 triggers dynamic SP realignment).
    pub frame_align: u32,
    /// Whether `$__stack_pointer` is touched at all (`false` -> zero SP traffic).
    pub needs_stack: bool,
    /// Byte offset from `$__fp` of each negative slot group (`locals_base`).
    pub locals_count: usize,
    pub locals_base: u32,
    /// Byte offset from `$__fp` of the over-aligned region (`over_aligned`).
    pub realign_base: u32,
    /// Byte offset from `$__fp` of the outgoing variadic-args scratch buffer.
    pub va_buf_base: u32,
    /// Byte offset from `$__fp` of escaped parameter shadow-stack cells.
    pub mem_param_offsets: BTreeMap<usize, u32>,
}

impl LocalLayout {
    /// Resolve any SSA frame slot `off` (`off < 0` or `off >= 2`) to its byte
    /// offset relative to `$__fp` (returning `None` for promoted Wasm-local params).
    pub(crate) fn slot_fp_offset(&self, func: &FunctionSsa, off: i64) -> Option<u32> {
        if off < 0 {
            if !func.over_aligned.is_empty()
                && let Some(m) = func.over_aligned.iter().find(|m| m.slot == off)
            {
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

    /// Whether integer comparison `v` can run at 32-bit Wasm width.
    #[inline]
    pub(crate) fn is_cmp32(&self, func: &FunctionSsa, v: ValueId) -> bool {
        is_wasm_cmp32(func, &self.ext32, v)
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
            Inst::FpCast { kind, .. } => match kind {
                FpCastKind::F64ToF32 => ValType::F32,
                FpCastKind::IntToFp | FpCastKind::UIntToFp => {
                    if is_f32 {
                        ValType::F32
                    } else {
                        ValType::F64
                    }
                }
                FpCastKind::F32ToF64 | FpCastKind::BitsFp => ValType::F64,
                FpCastKind::FpToInt
                | FpCastKind::UFpToInt
                | FpCastKind::FpToIntSat
                | FpCastKind::UFpToIntSat
                | FpCastKind::FpBits => ValType::I64,
            },
            Inst::Copy { is_fp, value } => {
                if *is_fp {
                    if is_f32 {
                        ValType::F32
                    } else if (*value as usize) < i {
                        types[*value as usize]
                    } else {
                        ValType::F64
                    }
                } else if (*value as usize) < i && types[*value as usize] == ValType::V128 {
                    ValType::V128
                } else {
                    ValType::I64
                }
            }
            Inst::VecConst { bytes: 8, .. } => ValType::F64,
            Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. } => ValType::V128,
            Inst::SimdVal { op, .. } => {
                if crate::badc_codegen::simd::get(*op).form.returns_vector() {
                    ValType::V128
                } else {
                    ValType::I64
                }
            }
            Inst::VecExtract { kind, .. } => load_kind_valtype(*kind, is_f32),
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
    // Resolve forward `Inst::Copy` chains (e.g. a vector copy whose source was
    // appended later in the SSA tape).
    for _ in 0..4 {
        let mut changed = false;
        for (i, inst) in func.insts.iter().enumerate() {
            if let Inst::Copy { value, .. } = *inst
                && (value as usize) < n
                && types[value as usize] == ValType::V128
                && types[i] != ValType::V128
            {
                types[i] = ValType::V128;
                changed = true;
            }
        }
        if !changed {
            break;
        }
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

/// Precomputed block reachability and instruction liveness for a function.
pub(crate) struct FuncLiveness {
    pub blk_reach: Vec<bool>,
    pub live: Vec<bool>,
    pub has_use: Vec<bool>,
}

impl FuncLiveness {
    pub(crate) fn compute(func: &FunctionSsa) -> Self {
        let blk_reach = compute_reachable_blocks(func);
        let (live, has_use) = compute_live_insts_with_reach(func, &blk_reach);
        Self {
            blk_reach,
            live,
            has_use,
        }
    }
}

/// Compute reachable basic blocks of `func`.
fn compute_reachable_blocks(func: &FunctionSsa) -> Vec<bool> {
    let n_blocks = func.blocks.len();
    let graph = crate::badc_codegen::ssa::mem2reg::SuccGraph::current(func);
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
        for &tb in graph.of(b as BlockId) {
            seed_blk(tb as usize, &mut blk_reach, &mut blk_work);
        }
    }
    blk_reach
}

/// Compute `(live, has_use)` given precomputed `blk_reach`.
fn compute_live_insts_with_reach(func: &FunctionSsa, blk_reach: &[bool]) -> (Vec<bool>, Vec<bool>) {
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

/// Compute `(live, has_use)` for the SSA instructions of `func` via backward
/// reachability from side-effecting instructions and reachable block
/// terminators. Pure instructions with `!live[i]` are skipped entirely;
/// side-effecting instructions with `!has_use[i]` need no Wasm local.
pub(crate) fn compute_live_insts(func: &FunctionSsa) -> (Vec<bool>, Vec<bool>) {
    let blk_reach = compute_reachable_blocks(func);
    compute_live_insts_with_reach(func, &blk_reach)
}

/// Forward optimistic fixed-point analysis proving which SSA integer values
/// are guaranteed sign-extended or zero-extended from 32 bits in all 64-bit
/// dynamic executions, optionally enriched with `value_range::Ranges` when
/// unresolved narrowable operations exist.
fn compute_ext32(
    func: &FunctionSsa,
    abi: &FuncAbi,
    target: Target,
    blk_reach: &[bool],
    val_types: &[ValType],
    live: &[bool],
    allow_ranges: bool,
) -> Vec<Ext32> {
    let n = func.insts.len();
    let is_64 = target.is_wasm64();
    let mut ext = vec![Ext32::NONE; n];

    let rpo = rpo_numbers(func);
    let mut order: Vec<usize> = (0..func.blocks.len()).filter(|&b| blk_reach[b]).collect();
    order.sort_by_key(|&b| (rpo.get(b).copied().unwrap_or(usize::MAX), b));

    for &b in &order {
        for v in func.blocks[b].inst_range.clone() {
            let vi = v as usize;
            if matches!(val_types[vi], ValType::I64 | ValType::I32) {
                ext[vi] = Ext32::BOTH;
            }
        }
    }

    let get = |ext: &[Ext32], v: ValueId| -> Ext32 {
        ext.get(v as usize).copied().unwrap_or(Ext32::NONE)
    };

    const MAX_SWEEPS: usize = 16;
    let mut converged = false;
    for _ in 0..MAX_SWEEPS {
        let mut changed = false;
        for &b in &order {
            for v in func.blocks[b].inst_range.clone() {
                let vi = v as usize;
                let cur = ext[vi];
                if !cur.any() {
                    continue;
                }
                let next = eval_ext32_inst(func, abi, is_64, blk_reach, &ext, v, get);
                let updated = cur.meet(next);
                if updated != cur {
                    ext[vi] = updated;
                    changed = true;
                }
            }
        }
        if !changed {
            converged = true;
            break;
        }
    }
    if !converged {
        ext.fill(Ext32::NONE);
    }

    if allow_ranges && order.len() <= 512 && has_unresolved_narrow_cand(func, &order, live, &ext) {
        let ranges = Ranges::compute(func, &[]);
        let mut enriched = false;
        for &b in &order {
            let bid = b as BlockId;
            for v in func.blocks[b].inst_range.clone() {
                let vi = v as usize;
                if !live[vi] || !matches!(val_types[vi], ValType::I64 | ValType::I32) {
                    continue;
                }
                if ext[vi] == Ext32::BOTH {
                    continue;
                }
                let r = ranges.at(bid, v);
                let re = Ext32 {
                    sign: r.fits(LoadKind::I32),
                    zero: r.high_word_clear(),
                };
                let joined = ext[vi].join(re);
                if joined != ext[vi] {
                    ext[vi] = joined;
                    enriched = true;
                }
            }
        }
        if enriched {
            // Propagate newly-proven range facts through bitwise/shift/phi ops.
            for _ in 0..4 {
                let mut changed = false;
                for &b in &order {
                    for v in func.blocks[b].inst_range.clone() {
                        let vi = v as usize;
                        if !live[vi] || ext[vi] == Ext32::BOTH {
                            continue;
                        }
                        let next = eval_ext32_inst(func, abi, is_64, blk_reach, &ext, v, get);
                        let joined = ext[vi].join(next);
                        if joined != ext[vi] {
                            ext[vi] = joined;
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
        }
    }
    ext
}

fn has_unresolved_narrow_cand(
    func: &FunctionSsa,
    order: &[usize],
    live: &[bool],
    ext: &[Ext32],
) -> bool {
    let get = |v: ValueId| ext.get(v as usize).copied().unwrap_or(Ext32::NONE);
    for &b in order {
        let blk = &func.blocks[b];
        for v in blk.inst_range.clone() {
            let vi = v as usize;
            if !live[vi] {
                continue;
            }
            match &func.insts[vi] {
                Inst::BinopI {
                    op: BinOp::Shru,
                    lhs,
                    rhs_imm,
                } if (0..32).contains(rhs_imm) && !get(*lhs).zero => return true,
                Inst::BinopI {
                    op: BinOp::Shr,
                    lhs,
                    rhs_imm,
                } if (0..32).contains(rhs_imm) && !get(*lhs).sign => return true,
                Inst::Binop { op, lhs, rhs }
                    if matches!(op, BinOp::Shru | BinOp::Shr) && is_shift_lt_32(func, *rhs) =>
                {
                    if (*op == BinOp::Shru && !get(*lhs).zero)
                        || (*op == BinOp::Shr && !get(*lhs).sign)
                    {
                        return true;
                    }
                }
                Inst::FpCast {
                    kind: FpCastKind::IntToFp,
                    value,
                } if !get(*value).sign => return true,
                Inst::FpCast {
                    kind: FpCastKind::UIntToFp,
                    value,
                } if !get(*value).zero => return true,
                Inst::Select { cond, .. } if !is_cmp32(&func.cmp32, v) && !get(*cond).any() => {
                    return true;
                }
                Inst::Binop { op, .. } | Inst::BinopI { op, .. }
                    if is_int_comparison_op(*op) && !is_wasm_cmp32(func, ext, v) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        if let Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } = blk.terminator
            && !func.low_word_tests.get(b).copied().unwrap_or(false)
            && !get(cond).any()
        {
            return true;
        }
    }
    false
}

fn eval_ext32_inst(
    func: &FunctionSsa,
    abi: &FuncAbi,
    is_64: bool,
    blk_reach: &[bool],
    ext: &[Ext32],
    v: ValueId,
    get: impl Fn(&[Ext32], ValueId) -> Ext32,
) -> Ext32 {
    match &func.insts[v as usize] {
        Inst::Imm(k) => imm_ext32(*k),
        Inst::ImmData(_)
        | Inst::TlsAddr(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::LocalAddr(_) => {
            if is_64 {
                Ext32::NONE
            } else {
                Ext32::ZERO
            }
        }
        Inst::BlockAddr(_) => Ext32::BOTH,
        Inst::Extend { kind, .. }
        | Inst::Load { kind, .. }
        | Inst::LoadLocal { kind, .. }
        | Inst::LoadIndexed { kind, .. }
        | Inst::SegLoad { kind, .. }
        | Inst::VecExtract { kind, .. } => load_ext32(*kind),
        Inst::ParamRef { idx, kind } => {
            if matches!(
                abi.params.get(*idx as usize),
                Some(ParamLowering::Scalar {
                    ty: ValType::I32,
                    ..
                })
            ) {
                match kind {
                    LoadKind::I8 | LoadKind::I16 | LoadKind::I32 => Ext32::SIGN,
                    LoadKind::U8 | LoadKind::U16 | LoadKind::U32 => Ext32::ZERO,
                    _ => Ext32::NONE,
                }
            } else {
                Ext32::NONE
            }
        }
        Inst::BitCount { .. } => Ext32::BOTH,
        Inst::Bswap { width, .. } => match width {
            2 => Ext32::BOTH,
            4 => Ext32::ZERO,
            _ => Ext32::NONE,
        },
        Inst::BitField { width, signed, .. } => {
            if *width == 0 {
                Ext32::BOTH
            } else if *signed && *width <= 32 {
                Ext32::SIGN
            } else if !*signed && *width < 32 {
                Ext32::BOTH
            } else if !*signed && *width == 32 {
                Ext32::ZERO
            } else {
                Ext32::NONE
            }
        }
        Inst::Copy {
            is_fp: false,
            value,
        } => get(ext, *value),
        Inst::Select { a, b, .. } => get(ext, *a).meet(get(ext, *b)),
        Inst::Phi { incoming, kind } if kind.int_bytes().is_some() => {
            let mut acc = Ext32::BOTH;
            let mut saw_edge = false;
            for &(pred, iv) in incoming {
                if !blk_reach.get(pred as usize).copied().unwrap_or(false) {
                    continue;
                }
                saw_edge = true;
                if iv == NO_VALUE || matches!(func.insts.get(iv as usize), None | Some(Inst::Undef))
                {
                    acc = Ext32::NONE;
                    break;
                }
                acc = acc.meet(get(ext, iv));
                if !acc.any() {
                    break;
                }
            }
            if saw_edge { acc } else { Ext32::NONE }
        }
        Inst::Binop { op, lhs, rhs } => {
            if is_int_comparison_op(*op) || is_fp_comparison_op(*op) {
                Ext32::BOTH
            } else {
                match op {
                    BinOp::Ror32 => Ext32::ZERO,
                    BinOp::Divu | BinOp::Modu if is_div32(&func.div32, v) => Ext32::ZERO,
                    BinOp::Div | BinOp::Mod if is_div32(&func.div32, v) => Ext32::SIGN,
                    BinOp::And => {
                        let a = get(ext, *lhs);
                        let b = get(ext, *rhs);
                        Ext32 {
                            sign: a.sign && b.sign,
                            zero: a.zero || b.zero,
                        }
                    }
                    BinOp::Or | BinOp::Xor => get(ext, *lhs).meet(get(ext, *rhs)),
                    BinOp::Shru if get(ext, *lhs).zero => Ext32::ZERO,
                    BinOp::Shr if get(ext, *lhs).sign => Ext32::SIGN,
                    _ => Ext32::NONE,
                }
            }
        }
        Inst::BinopI { op, lhs, rhs_imm } => {
            if is_int_comparison_op(*op) || is_fp_comparison_op(*op) {
                Ext32::BOTH
            } else {
                match op {
                    BinOp::Ror32 => Ext32::ZERO,
                    BinOp::Divu | BinOp::Modu if is_div32(&func.div32, v) => Ext32::ZERO,
                    BinOp::Div | BinOp::Mod if is_div32(&func.div32, v) => Ext32::SIGN,
                    BinOp::And => {
                        let a = get(ext, *lhs);
                        let b = imm_ext32(*rhs_imm);
                        Ext32 {
                            sign: (a.sign && b.sign)
                                || (b.zero && (*rhs_imm as u64) <= i32::MAX as u64),
                            zero: a.zero || b.zero,
                        }
                    }
                    BinOp::Or | BinOp::Xor => get(ext, *lhs).meet(imm_ext32(*rhs_imm)),
                    BinOp::Shru => {
                        let sh = (*rhs_imm as u64) & 63;
                        let a = get(ext, *lhs);
                        if sh >= 33 || (a.zero && sh >= 1) {
                            Ext32::BOTH
                        } else if sh == 32 {
                            Ext32::ZERO
                        } else if sh == 0 {
                            a
                        } else {
                            Ext32::NONE
                        }
                    }
                    BinOp::Shr => {
                        let sh = (*rhs_imm as u64) & 63;
                        let a = get(ext, *lhs);
                        if a.zero && sh >= 1 {
                            Ext32::BOTH
                        } else if a.sign || sh >= 32 {
                            Ext32::SIGN
                        } else if sh == 0 {
                            a
                        } else {
                            Ext32::NONE
                        }
                    }
                    _ => Ext32::NONE,
                }
            }
        }
        Inst::Intrinsic { kind, .. } if !is_64 => match Intrinsic::from_i64(*kind) {
            Some(
                Intrinsic::Alloca
                | Intrinsic::AllocaSave
                | Intrinsic::VaArg
                | Intrinsic::FrameAddress
                | Intrinsic::StackPointer
                | Intrinsic::WasmMemorySize
                | Intrinsic::WasmMemoryGrow,
            ) => Ext32::ZERO,
            _ => Ext32::NONE,
        },
        _ => Ext32::NONE,
    }
}

/// Whether `inst` produces an SSA value that needs a Wasm local.
pub(crate) fn inst_has_value(inst: &Inst) -> bool {
    !matches!(
        inst,
        Inst::Imm(_)
            | Inst::Mzero { .. }
            | Inst::Mcpy { .. }
            | Inst::AtomicStore { .. }
            | Inst::MaskedStore { .. }
            | Inst::AllocaInit(_)
            | Inst::LifetimeEnd(_)
            | Inst::InlineAsm { .. }
            | Inst::AggParts { .. }
            | Inst::Undef
    )
}

/// Wasm32-aware backward dataflow computing whether any consumer observes bits
/// 32..63 of each SSA integer value. Unlike native 64-bit targets, Wasm32
/// linear memory addresses, table indices, and `size_t` operands only observe
/// the low 32 bits, so pointers and 32-bit integer arithmetic narrow together.
fn compute_wasm_high_observed(
    func: &FunctionSsa,
    abi: &FuncAbi,
    target: Target,
    live: &[bool],
    blk_reach: &[bool],
    ext: &[Ext32],
) -> Vec<bool> {
    let is_64 = target.is_wasm64();
    let n = func.insts.len();
    let mut hi = vec![false; n];
    let mut work: Vec<ValueId> = Vec::new();
    let mark = |v: ValueId, hi: &mut [bool], work: &mut Vec<ValueId>| {
        let vi = v as usize;
        if vi < hi.len() && !hi[vi] {
            hi[vi] = true;
            work.push(v);
        }
    };

    for (b, block) in func.blocks.iter().enumerate() {
        if !blk_reach[b] {
            continue;
        }
        for i in block.inst_range.clone() {
            let idx = i as usize;
            if !live[idx] {
                continue;
            }
            let inst = &func.insts[idx];
            match inst {
                Inst::Load { addr, .. } => {
                    if is_64 {
                        mark(*addr, &mut hi, &mut work);
                    }
                }
                Inst::LoadIndexed {
                    base,
                    index,
                    index_ext,
                    ..
                } => {
                    if is_64 {
                        mark(*base, &mut hi, &mut work);
                        if *index_ext == IndexExt::None {
                            mark(*index, &mut hi, &mut work);
                        }
                    }
                }
                Inst::Store {
                    addr, value, kind, ..
                } => {
                    if is_64 {
                        mark(*addr, &mut hi, &mut work);
                    }
                    if *kind == StoreKind::I64 {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::StoreLocal { value, kind, .. } => {
                    if *kind == StoreKind::I64 {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::StoreIndexed {
                    base,
                    index,
                    index_ext,
                    value,
                    kind,
                    ..
                } => {
                    if is_64 {
                        mark(*base, &mut hi, &mut work);
                        if *index_ext == IndexExt::None {
                            mark(*index, &mut hi, &mut work);
                        }
                    }
                    if *kind == StoreKind::I64 {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::Mcpy { dst, src, .. } => {
                    if is_64 {
                        mark(*dst, &mut hi, &mut work);
                        mark(*src, &mut hi, &mut work);
                    }
                }
                Inst::Mzero { dst, .. } => {
                    if is_64 {
                        mark(*dst, &mut hi, &mut work);
                    }
                }
                Inst::AtomicLoad { addr, .. } => {
                    if is_64 {
                        mark(*addr, &mut hi, &mut work);
                    }
                }
                Inst::AtomicStore {
                    addr, value, width, ..
                }
                | Inst::AtomicRmw {
                    addr, value, width, ..
                } => {
                    if is_64 {
                        mark(*addr, &mut hi, &mut work);
                    }
                    if *width > 4 {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::AtomicCas {
                    addr,
                    expected,
                    desired,
                    width,
                    ..
                } => {
                    if is_64 {
                        mark(*addr, &mut hi, &mut work);
                    }
                    if *width > 4 {
                        mark(*expected, &mut hi, &mut work);
                        mark(*desired, &mut hi, &mut work);
                    }
                }
                Inst::AtomicCas16 {
                    addr,
                    expected,
                    desired,
                    ..
                } => {
                    if is_64 {
                        mark(*addr, &mut hi, &mut work);
                        mark(*expected, &mut hi, &mut work);
                        mark(*desired, &mut hi, &mut work);
                    }
                }
                Inst::Binop { op, lhs, rhs } => {
                    let obs = if is_int_comparison_op(*op) {
                        !is_wasm_cmp32(func, ext, i)
                    } else if matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu) {
                        !is_div32(&func.div32, i)
                    } else if *op == BinOp::Shl {
                        !is_shift_lt_32(func, *rhs)
                    } else if *op == BinOp::Shru {
                        !(ext.get(*lhs as usize).is_some_and(|e| e.zero)
                            && is_shift_lt_32(func, *rhs))
                    } else if *op == BinOp::Shr {
                        !(ext.get(*lhs as usize).is_some_and(|e| e.sign)
                            && is_shift_lt_32(func, *rhs))
                    } else {
                        matches!(op, BinOp::Ror | BinOp::Mulh | BinOp::Mulhu)
                    };
                    if obs {
                        mark(*lhs, &mut hi, &mut work);
                        mark(*rhs, &mut hi, &mut work);
                    }
                }
                Inst::BinopI { op, lhs, rhs_imm } => {
                    let obs = if is_int_comparison_op(*op) {
                        !is_wasm_cmp32(func, ext, i)
                    } else if matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu) {
                        !is_div32(&func.div32, i)
                    } else if *op == BinOp::Shl {
                        !(0..32).contains(rhs_imm)
                    } else if *op == BinOp::Shru {
                        !((0..32).contains(rhs_imm)
                            && ext.get(*lhs as usize).is_some_and(|e| e.zero))
                    } else if *op == BinOp::Shr {
                        !((0..32).contains(rhs_imm)
                            && ext.get(*lhs as usize).is_some_and(|e| e.sign))
                    } else {
                        matches!(op, BinOp::Ror | BinOp::Mulh | BinOp::Mulhu)
                    };
                    if obs {
                        mark(*lhs, &mut hi, &mut work);
                    }
                }
                Inst::ShiftOp {
                    op,
                    lhs,
                    rhs,
                    shift,
                    amount,
                } => {
                    let shift_low = *amount < 32
                        && match *shift {
                            BinOp::Shl => true,
                            BinOp::Shru => ext.get(*rhs as usize).is_some_and(|e| e.zero),
                            BinOp::Shr => ext.get(*rhs as usize).is_some_and(|e| e.sign),
                            _ => false,
                        };
                    let low_only = matches!(
                        op,
                        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
                    ) && shift_low;
                    if !low_only {
                        mark(*lhs, &mut hi, &mut work);
                        mark(*rhs, &mut hi, &mut work);
                    }
                }
                Inst::BitField {
                    value, lsb, width, ..
                } => {
                    if u16::from(*lsb) + u16::from(*width) > 32 {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::Udiv128 { hi: h, lo, divisor } => {
                    mark(*h, &mut hi, &mut work);
                    mark(*lo, &mut hi, &mut work);
                    mark(*divisor, &mut hi, &mut work);
                }
                Inst::BitCount { value, width, .. } | Inst::Bswap { value, width } => {
                    if *width > 4 {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::FpCast { kind, value } => {
                    let obs = match kind {
                        FpCastKind::IntToFp => !ext.get(*value as usize).is_some_and(|e| e.sign),
                        FpCastKind::UIntToFp => !ext.get(*value as usize).is_some_and(|e| e.zero),
                        FpCastKind::BitsFp => true,
                        _ => false,
                    };
                    if obs {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::Select { cond, .. } => {
                    if !is_cmp32(&func.cmp32, i)
                        && !ext.get(*cond as usize).is_some_and(|e| e.any())
                    {
                        mark(*cond, &mut hi, &mut work);
                    }
                }
                Inst::Call { call, .. }
                | Inst::CallIndirect { call, .. }
                | Inst::CallExt { call, .. } => {
                    if is_64 && let Inst::CallIndirect { target: callee, .. } = inst {
                        mark(*callee, &mut hi, &mut work);
                    }
                    let site = call_abi(call, &func.agg_descs, target);
                    for (pos, &pl) in site.fixed_params.iter().enumerate() {
                        let needs_hi = matches!(
                            pl,
                            ParamLowering::Scalar {
                                ty: ValType::I64,
                                ..
                            }
                        ) || (is_64
                            && matches!(
                                pl,
                                ParamLowering::UnboxedAgg { .. } | ParamLowering::PairI64 { .. }
                            ));
                        if needs_hi && let Some(&arg) = call.args.get(pos) {
                            mark(arg, &mut hi, &mut work);
                        }
                    }
                    if call.callee_variadic {
                        let fixed = call.fixed_args.min(call.args.len());
                        for pos in fixed..call.args.len() {
                            if call.arg_aggs.get(pos).copied().flatten().is_some() {
                                if is_64 {
                                    mark(call.args[pos], &mut hi, &mut work);
                                }
                            } else if !call.fp_arg_mask.has(pos) {
                                let (_, size) = caller_va_slot_layout(call, pos, &func.agg_descs);
                                if size >= 8 {
                                    mark(call.args[pos], &mut hi, &mut work);
                                }
                            }
                        }
                    }
                }
                Inst::Intrinsic { kind, args } => {
                    let intr = Intrinsic::from_i64(*kind);
                    let low_only = if is_64 {
                        matches!(
                            intr,
                            Some(
                                Intrinsic::VaEnd
                                    | Intrinsic::Trap
                                    | Intrinsic::Sqrt
                                    | Intrinsic::Sqrtf
                                    | Intrinsic::Fabs
                                    | Intrinsic::Fabsf
                                    | Intrinsic::Floor
                                    | Intrinsic::Floorf
                                    | Intrinsic::Ceil
                                    | Intrinsic::Ceilf
                                    | Intrinsic::Trunc
                                    | Intrinsic::Truncf
                                    | Intrinsic::FrameAddress
                                    | Intrinsic::StackPointer
                                    | Intrinsic::WasmMemorySize
                                    | Intrinsic::CpuRelax
                                    | Intrinsic::AtomicThreadFence
                                    | Intrinsic::AtomicAcquireFence
                                    | Intrinsic::AtomicReleaseFence
                                    | Intrinsic::AtomicSignalFence
                            )
                        )
                    } else {
                        matches!(
                            intr,
                            Some(
                                Intrinsic::Alloca
                                    | Intrinsic::AllocaSave
                                    | Intrinsic::AllocaRestore
                                    | Intrinsic::VaStart
                                    | Intrinsic::VaEnd
                                    | Intrinsic::VaCopy
                                    | Intrinsic::VaArg
                                    | Intrinsic::Trap
                                    | Intrinsic::Sqrt
                                    | Intrinsic::Sqrtf
                                    | Intrinsic::Fabs
                                    | Intrinsic::Fabsf
                                    | Intrinsic::Floor
                                    | Intrinsic::Floorf
                                    | Intrinsic::Ceil
                                    | Intrinsic::Ceilf
                                    | Intrinsic::Trunc
                                    | Intrinsic::Truncf
                                    | Intrinsic::FrameAddress
                                    | Intrinsic::StackPointer
                                    | Intrinsic::WasmMemorySize
                                    | Intrinsic::WasmMemoryGrow
                                    | Intrinsic::WasmMemoryCopy
                                    | Intrinsic::WasmMemoryFill
                                    | Intrinsic::CpuRelax
                                    | Intrinsic::AtomicThreadFence
                                    | Intrinsic::AtomicAcquireFence
                                    | Intrinsic::AtomicReleaseFence
                                    | Intrinsic::AtomicSignalFence
                            )
                        )
                    };
                    if !low_only {
                        for &a in args {
                            mark(a, &mut hi, &mut work);
                        }
                    }
                }
                Inst::VecSplat { kind, value, .. } | Inst::VecInsert { kind, value, .. } => {
                    if *kind == StoreKind::I64 {
                        mark(*value, &mut hi, &mut work);
                    }
                }
                Inst::Simd { args, .. } | Inst::SimdVal { args, .. } => {
                    for &a in args {
                        mark(a, &mut hi, &mut work);
                    }
                }
                _ => {}
            }
        }
        match block.terminator {
            Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } => {
                if !func.low_word_tests.get(b).copied().unwrap_or(false)
                    && !ext.get(cond as usize).is_some_and(|e| e.any())
                {
                    mark(cond, &mut hi, &mut work);
                }
            }
            Terminator::Return(Some(rv))
                if matches!(abi.ret, ReturnLowering::Scalar(ValType::I64))
                    || (is_64 && matches!(abi.ret, ReturnLowering::UnboxedAgg { .. })) =>
            {
                mark(rv, &mut hi, &mut work);
            }
            _ => {}
        }
    }

    // Backward propagation through low-32-transparent instructions.
    while let Some(v) = work.pop() {
        match &func.insts[v as usize] {
            Inst::Binop { op, lhs, rhs } => {
                if matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
                ) || (*op == BinOp::Shl && is_shift_lt_32(func, *rhs))
                {
                    mark(*lhs, &mut hi, &mut work);
                    mark(*rhs, &mut hi, &mut work);
                }
            }
            Inst::BinopI { op, lhs, rhs_imm } => {
                let prop = match op {
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Or | BinOp::Xor => true,
                    BinOp::Shl => (0..32).contains(rhs_imm),
                    BinOp::And => (*rhs_imm as u64) > 0xFFFF_FFFF,
                    _ => false,
                };
                if prop {
                    mark(*lhs, &mut hi, &mut work);
                }
            }
            Inst::Neg(src) => mark(*src, &mut hi, &mut work),
            Inst::MulAdd { a, b, c, .. } => {
                mark(*a, &mut hi, &mut work);
                mark(*b, &mut hi, &mut work);
                mark(*c, &mut hi, &mut work);
            }
            Inst::ShiftOp { lhs, rhs, .. } => {
                mark(*lhs, &mut hi, &mut work);
                mark(*rhs, &mut hi, &mut work);
            }
            Inst::BitField { value, .. } => mark(*value, &mut hi, &mut work),
            Inst::Select { a, b, .. } => {
                mark(*a, &mut hi, &mut work);
                mark(*b, &mut hi, &mut work);
            }
            Inst::Copy {
                is_fp: false,
                value,
            } => mark(*value, &mut hi, &mut work),
            Inst::Phi { incoming, .. } => {
                for &(_, iv) in incoming {
                    if iv != NO_VALUE {
                        mark(iv, &mut hi, &mut work);
                    }
                }
            }
            Inst::Store { value, .. }
            | Inst::StoreLocal { value, .. }
            | Inst::StoreIndexed { value, .. } => mark(*value, &mut hi, &mut work),
            _ => {}
        }
    }
    hi
}

/// Narrow non-high-observed integer/pointer SSA values from `I64` to `I32`,
/// along with inherently unsigned 32-bit producers (comparisons producing 0/1
/// and unsigned-32 incoming `i32` parameters) that zero-extend identically.
fn narrow_val_types_wasm32(
    func: &FunctionSsa,
    abi: &FuncAbi,
    target: Target,
    hi_obs: &[bool],
    ext: &[Ext32],
    val_types: &mut [ValType],
) {
    let is_64 = target.is_wasm64();
    for (i, inst) in func.insts.iter().enumerate() {
        if val_types[i] != ValType::I64 {
            continue;
        }
        let always_u32 = match inst {
            Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
                is_int_comparison_op(*op) || is_fp_comparison_op(*op)
            }
            Inst::ParamRef {
                idx,
                kind: LoadKind::U32,
            } => matches!(
                abi.params.get(*idx as usize),
                Some(ParamLowering::Scalar {
                    ty: ValType::I32,
                    ..
                })
            ),
            _ => false,
        };
        if always_u32 {
            val_types[i] = ValType::I32;
            continue;
        }
        if hi_obs[i] {
            continue;
        }
        let v = i as ValueId;
        let can_narrow = match inst {
            Inst::Imm(_)
            | Inst::BlockAddr(_)
            | Inst::Neg(_)
            | Inst::MulAdd { .. }
            | Inst::Call { .. }
            | Inst::CallIndirect { .. }
            | Inst::CallExt { .. } => true,
            Inst::ImmData(_)
            | Inst::TlsAddr(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::LocalAddr(_) => !is_64,
            Inst::Copy { is_fp: false, .. } => true,
            Inst::Phi { kind, .. } | Inst::Select { kind, .. } | Inst::ParamRef { kind, .. } => {
                kind.int_bytes().is_some()
            }
            Inst::Extend { kind, .. }
            | Inst::Load { kind, .. }
            | Inst::LoadLocal { kind, .. }
            | Inst::LoadIndexed { kind, .. } => {
                kind.int_bytes().is_some() && *kind != LoadKind::I64
            }
            Inst::Store { kind, .. }
            | Inst::StoreLocal { kind, .. }
            | Inst::StoreIndexed { kind, .. } => {
                matches!(kind, StoreKind::I8 | StoreKind::I16 | StoreKind::I32)
            }
            Inst::Binop { op, lhs, rhs } => {
                is_int_comparison_op(*op)
                    || is_fp_comparison_op(*op)
                    || matches!(
                        op,
                        BinOp::Add
                            | BinOp::Sub
                            | BinOp::Mul
                            | BinOp::And
                            | BinOp::Or
                            | BinOp::Xor
                            | BinOp::Ror32
                    )
                    || (*op == BinOp::Shl && is_shift_lt_32(func, *rhs))
                    || (*op == BinOp::Shru
                        && ext.get(*lhs as usize).is_some_and(|e| e.zero)
                        && is_shift_lt_32(func, *rhs))
                    || (*op == BinOp::Shr
                        && ext.get(*lhs as usize).is_some_and(|e| e.sign)
                        && is_shift_lt_32(func, *rhs))
                    || (matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
                        && is_div32(&func.div32, v))
            }
            Inst::BinopI { op, lhs, rhs_imm } => {
                is_int_comparison_op(*op)
                    || is_fp_comparison_op(*op)
                    || matches!(
                        op,
                        BinOp::Add
                            | BinOp::Sub
                            | BinOp::Mul
                            | BinOp::And
                            | BinOp::Or
                            | BinOp::Xor
                            | BinOp::Ror32
                    )
                    || (*op == BinOp::Shl && (0..32).contains(rhs_imm))
                    || (*op == BinOp::Shru
                        && (0..32).contains(rhs_imm)
                        && ext.get(*lhs as usize).is_some_and(|e| e.zero))
                    || (*op == BinOp::Shr
                        && (0..32).contains(rhs_imm)
                        && ext.get(*lhs as usize).is_some_and(|e| e.sign))
                    || (matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
                        && is_div32(&func.div32, v))
            }
            Inst::ShiftOp {
                op,
                rhs,
                shift,
                amount,
                ..
            } => {
                matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
                ) && *amount < 32
                    && match *shift {
                        BinOp::Shl => true,
                        BinOp::Shru => ext.get(*rhs as usize).is_some_and(|e| e.zero),
                        BinOp::Shr => ext.get(*rhs as usize).is_some_and(|e| e.sign),
                        _ => false,
                    }
            }
            Inst::BitField { lsb, width, .. } => u16::from(*lsb) + u16::from(*width) <= 32,
            Inst::BitCount { width, .. } | Inst::Bswap { width, .. } => *width <= 4,
            Inst::VecExtract { kind, .. } => kind.int_bytes().is_some() && *kind != LoadKind::I64,
            Inst::Intrinsic { kind, .. } => {
                !is_64
                    && matches!(
                        Intrinsic::from_i64(*kind),
                        Some(
                            Intrinsic::Alloca
                                | Intrinsic::AllocaSave
                                | Intrinsic::VaArg
                                | Intrinsic::FrameAddress
                                | Intrinsic::StackPointer
                                | Intrinsic::WasmMemorySize
                                | Intrinsic::WasmMemoryGrow
                        )
                    )
            }
            _ => false,
        };
        if can_narrow {
            val_types[i] = ValType::I32;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EffectClass {
    Pure = 0,
    ReadsMem = 1,
    Effect = 2,
    Never = 3,
}

fn inst_effect_class(inst: &Inst, direct_param_ref: bool) -> EffectClass {
    if direct_param_ref {
        return EffectClass::Never;
    }
    match inst {
        Inst::Imm(_)
        | Inst::Undef
        | Inst::Phi { .. }
        | Inst::Store { .. }
        | Inst::StoreLocal { .. }
        | Inst::StoreIndexed { .. }
        | Inst::Mzero { .. }
        | Inst::Mcpy { .. }
        | Inst::AtomicStore { .. }
        | Inst::MaskedStore { .. }
        | Inst::AllocaInit(_)
        | Inst::LifetimeEnd(_)
        | Inst::InlineAsm { .. }
        | Inst::Fma { .. }
        | Inst::SegLoad { .. }
        | Inst::SegStore { .. }
        | Inst::ExceptionCode
        | Inst::ParentLocalAddr { .. }
        | Inst::ParamPart { .. }
        | Inst::RetPart { .. }
        | Inst::AggParts { .. }
        | Inst::AsmOut { .. }
        | Inst::Simd { .. } => EffectClass::Never,

        Inst::ImmData(_)
        | Inst::TlsAddr(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::BlockAddr(_)
        | Inst::LocalAddr(_)
        | Inst::Copy { .. }
        | Inst::NonZero(_)
        | Inst::Extend { .. }
        | Inst::Select { .. }
        | Inst::ParamRef { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. }
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::FpCast { .. }
        | Inst::VecBinop { .. }
        | Inst::VecInsert { .. }
        | Inst::VecSplat { .. }
        | Inst::VecConst { .. }
        | Inst::VecExtract { .. }
        | Inst::SimdVal { .. } => EffectClass::Pure,

        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            if matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu) {
                EffectClass::Effect
            } else {
                EffectClass::Pure
            }
        }
        Inst::Udiv128 { .. } => EffectClass::Effect,

        Inst::Load { volatile, kind, .. } | Inst::LoadLocal { volatile, kind, .. } => {
            if *volatile
                || matches!(
                    kind,
                    LoadKind::F80
                        | LoadKind::F128
                        | LoadKind::V256
                        | LoadKind::V512
                        | LoadKind::SveVector
                        | LoadKind::SvePredicate
                )
            {
                EffectClass::Never
            } else {
                EffectClass::ReadsMem
            }
        }
        Inst::LoadIndexed { kind, .. } => {
            if matches!(
                kind,
                LoadKind::F80
                    | LoadKind::F128
                    | LoadKind::V256
                    | LoadKind::V512
                    | LoadKind::SveVector
                    | LoadKind::SvePredicate
            ) {
                EffectClass::Never
            } else {
                EffectClass::ReadsMem
            }
        }
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            // A nested call must finish using the shared outgoing varargs
            // area before the outer call starts filling it.
            if call.callee_variadic && call.fixed_args < call.args.len()
                || call.ret_agg.is_some()
                || call.ret_type_tag.is_some_and(is_void_ty)
            {
                EffectClass::Never
            } else {
                EffectClass::Effect
            }
        }
        Inst::AtomicLoad { .. }
        | Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. } => EffectClass::Effect,

        Inst::Intrinsic { kind, .. } => match Intrinsic::from_i64(*kind) {
            Some(
                Intrinsic::Sqrt
                | Intrinsic::Sqrtf
                | Intrinsic::Fabs
                | Intrinsic::Fabsf
                | Intrinsic::Floor
                | Intrinsic::Floorf
                | Intrinsic::Ceil
                | Intrinsic::Ceilf
                | Intrinsic::Trunc
                | Intrinsic::Truncf
                | Intrinsic::FrameAddress,
            ) => EffectClass::Pure,
            Some(Intrinsic::StackPointer | Intrinsic::WasmMemorySize) => EffectClass::ReadsMem,
            Some(
                Intrinsic::Alloca
                | Intrinsic::AllocaSave
                | Intrinsic::VaArg
                | Intrinsic::WasmMemoryGrow,
            ) => EffectClass::Effect,
            _ => EffectClass::Never,
        },
    }
}

fn inst_writes_mem_or_traps(inst: &Inst) -> bool {
    match inst {
        Inst::Store { .. }
        | Inst::StoreLocal { .. }
        | Inst::StoreIndexed { .. }
        | Inst::Mzero { .. }
        | Inst::Mcpy { .. }
        | Inst::Call { .. }
        | Inst::CallIndirect { .. }
        | Inst::CallExt { .. }
        | Inst::AtomicLoad { .. }
        | Inst::AtomicStore { .. }
        | Inst::MaskedStore { .. }
        | Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. }
        | Inst::Udiv128 { .. }
        | Inst::InlineAsm { .. } => true,
        Inst::Load { volatile, .. } | Inst::LoadLocal { volatile, .. } => *volatile,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
        }
        Inst::Intrinsic { kind, .. } => !matches!(
            Intrinsic::from_i64(*kind),
            Some(
                Intrinsic::Sqrt
                    | Intrinsic::Sqrtf
                    | Intrinsic::Fabs
                    | Intrinsic::Fabsf
                    | Intrinsic::Floor
                    | Intrinsic::Floorf
                    | Intrinsic::Ceil
                    | Intrinsic::Ceilf
                    | Intrinsic::Trunc
                    | Intrinsic::Truncf
                    | Intrinsic::FrameAddress
                    | Intrinsic::StackPointer
                    | Intrinsic::WasmMemorySize
                    | Intrinsic::VaEnd
                    | Intrinsic::CpuRelax
                    | Intrinsic::AtomicThreadFence
                    | Intrinsic::AtomicAcquireFence
                    | Intrinsic::AtomicReleaseFence
                    | Intrinsic::AtomicSignalFence
            )
        ),
        _ => false,
    }
}

/// Sentinel consumer index representing a block's terminator.
const TERM_USE: u32 = u32::MAX;

/// Identify single-use same-block SSA values that can be emitted directly on
/// the Wasm operand stack at their consumer without allocating a local.
/// Returns `(tree_inline, root_consumer)` where `root_consumer[v]` gives the
/// non-inlined instruction (or `TERM_USE`) in `v`'s block that emits `v`.
fn compute_tree_inline(
    func: &FunctionSsa,
    live: &[bool],
    blk_reach: &[bool],
    direct_param_ref: &[bool],
) -> (Vec<bool>, Vec<u32>) {
    const MAX_TREE_DEPTH: u8 = 16;
    let n = func.insts.len();
    let mut use_count = vec![0u32; n];
    let mut single_use: Vec<Option<(BlockId, u32)>> = vec![None; n];
    let mut blocked = vec![false; n];

    for (b, block) in func.blocks.iter().enumerate() {
        if !blk_reach[b] {
            continue;
        }
        let bid = b as BlockId;
        for i in block.inst_range.clone() {
            if !live[i as usize] {
                continue;
            }
            let inst = &func.insts[i as usize];
            if let Inst::Phi { incoming, .. } = inst {
                for &(_, iv) in incoming {
                    if iv != NO_VALUE && (iv as usize) < n {
                        use_count[iv as usize] += 1;
                        blocked[iv as usize] = true;
                    }
                }
                continue;
            }
            let multi_eval = matches!(
                inst,
                Inst::Binop {
                    op: BinOp::Fone | BinOp::Funo,
                    ..
                } | Inst::BinopI {
                    op: BinOp::Fone | BinOp::Funo,
                    ..
                }
            );
            inst.for_each_operand(|u| {
                if u != NO_VALUE && (u as usize) < n {
                    use_count[u as usize] += 1;
                    if multi_eval {
                        blocked[u as usize] = true;
                    }
                    if single_use[u as usize].is_none() {
                        single_use[u as usize] = Some((bid, i));
                    }
                }
            });
        }
        block.terminator.for_each_operand(|u| {
            if u != NO_VALUE && (u as usize) < n {
                use_count[u as usize] += 1;
                if single_use[u as usize].is_none() {
                    single_use[u as usize] = Some((bid, TERM_USE));
                }
            }
        });
    }

    let mut tree_inline = vec![false; n];
    let mut subtree_eff = vec![EffectClass::Pure; n];
    let mut tree_depth = vec![0u8; n];
    let mut consumer_impure = vec![false; n];
    let mut term_impure = vec![false; func.blocks.len()];
    let mut root_consumer = vec![u32::MAX; n];

    let mut live_prefix: Vec<u32> = Vec::new();
    let mut mem_trap_prefix: Vec<u32> = Vec::new();
    for (b, block) in func.blocks.iter().enumerate() {
        if !blk_reach[b] {
            continue;
        }
        let bid = b as BlockId;
        let start = block.inst_range.start;
        let end = block.inst_range.end;
        let blen = (end - start) as usize;
        live_prefix.clear();
        mem_trap_prefix.clear();
        live_prefix.reserve(blen + 1);
        mem_trap_prefix.reserve(blen + 1);
        live_prefix.push(0);
        mem_trap_prefix.push(0);
        let mut lsum = 0u32;
        let mut msum = 0u32;
        for i in block.inst_range.clone() {
            let wi = i as usize;
            if live[wi] {
                lsum += 1;
                if inst_writes_mem_or_traps(&func.insts[wi]) {
                    msum += 1;
                }
            }
            live_prefix.push(lsum);
            mem_trap_prefix.push(msum);
        }
        for i in block.inst_range.clone() {
            let vi = i as usize;
            if !live[vi] {
                continue;
            }
            let own_eff = inst_effect_class(&func.insts[vi], direct_param_ref[vi]);
            let mut eff = own_eff;
            let mut max_d = 0u8;
            func.insts[vi].for_each_operand(|u| {
                let ui = u as usize;
                if ui < n && tree_inline[ui] {
                    eff = eff.max(subtree_eff[ui]);
                    max_d = max_d.max(tree_depth[ui].saturating_add(1));
                }
            });
            subtree_eff[vi] = eff;
            tree_depth[vi] = max_d;

            if eff == EffectClass::Never
                || max_d >= MAX_TREE_DEPTH
                || blocked[vi]
                || use_count[vi] != 1
            {
                continue;
            }
            let Some((use_blk, use_at)) = single_use[vi] else {
                continue;
            };
            if use_blk != bid {
                continue;
            }
            let scan_end = if use_at == TERM_USE { end } else { use_at };
            if scan_end <= i {
                continue;
            }
            // Enforce at most one non-Pure tree-inlined child per consumer so
            // operand emission order never reorders traps or memory effects.
            let c_impure = if use_at == TERM_USE {
                term_impure[b]
            } else {
                consumer_impure[use_at as usize]
            };
            if eff != EffectClass::Pure && c_impure {
                continue;
            }
            let lo_idx = (i + 1 - start) as usize;
            let hi_idx = (scan_end - start) as usize;
            let ok = match eff {
                EffectClass::Pure => true,
                EffectClass::ReadsMem => mem_trap_prefix[hi_idx] == mem_trap_prefix[lo_idx],
                EffectClass::Effect => live_prefix[hi_idx] == live_prefix[lo_idx],
                EffectClass::Never => false,
            };
            if ok {
                tree_inline[vi] = true;
                if eff != EffectClass::Pure {
                    if use_at == TERM_USE {
                        term_impure[b] = true;
                    } else {
                        consumer_impure[use_at as usize] = true;
                    }
                }
            }
        }
        // Resolve transitive `root_consumer[v]` for liveness extension.
        for i in block.inst_range.clone().rev() {
            let vi = i as usize;
            if !tree_inline[vi] {
                continue;
            }
            if let Some((_, use_at)) = single_use[vi] {
                root_consumer[vi] = if use_at == TERM_USE {
                    TERM_USE
                } else if tree_inline[use_at as usize] {
                    root_consumer[use_at as usize]
                } else {
                    use_at
                };
            }
        }
    }
    (tree_inline, root_consumer)
}

const MAX_COLOR_NODES: usize = 3072;

fn type_slot(ty: ValType) -> usize {
    match ty {
        ValType::I32 => 0,
        ValType::I64 => 1,
        ValType::F32 => 2,
        ValType::F64 => 3,
        ValType::V128 => 4,
        ValType::FuncRef => 5,
    }
}

// Above the coloring limit: a linear scan over live intervals in instruction
// order. Positions are 2i + 1 for instruction i and 2 * start, 2 * end at a
// block's entry and exit; a value's interval is the hull of the positions where
// it is live, so two values live at one point overlap. An inlined read takes
// place at its expression's root, and the edge moves at a predecessor's exit
// write a phi's local and read its incoming value.
#[allow(clippy::too_many_arguments)]
fn allocate_interval_locals(
    func: &FunctionSsa,
    live: &[bool],
    nodes: &[ValueId],
    types: &[ValType],
    inline: &[bool],
    roots: &[u32],
    locals: &mut [u32],
    alloc: &mut LocalAlloc,
) {
    let mut node_of = vec![u32::MAX; func.insts.len()];
    for (k, &v) in nodes.iter().enumerate() {
        node_of[v as usize] = k as u32;
    }
    let mut span = vec![(u32::MAX, 0u32); nodes.len()];
    let mut touch = |v: ValueId, at: u32| {
        if let Some(&k) = node_of.get(v as usize)
            && k != u32::MAX
        {
            let s = &mut span[k as usize];
            *s = (s.0.min(at), s.1.max(at));
        }
    };
    let exit = |b: BlockId| 2 * func.blocks[b as usize].inst_range.end;
    let block_live = BlockLiveness::compute_reading(func, live);
    for (b, block) in func.blocks.iter().enumerate() {
        let range = &block.inst_range;
        block_live.for_each_live_in(b as BlockId, |v| touch(v, 2 * range.start));
        block_live.for_each_live_out(b as BlockId, |v| touch(v, 2 * range.end));
        for i in range.clone() {
            let inst = &func.insts[i as usize];
            touch(i, 2 * i + 1);
            if let Inst::Phi { incoming, .. } = inst {
                for &(p, v) in incoming {
                    touch(i, exit(p));
                    touch(v, exit(p));
                }
                continue;
            }
            let at = match inline.get(i as usize) {
                Some(true) if roots[i as usize] < range.end => 2 * roots[i as usize] + 1,
                Some(true) => 2 * range.end,
                _ => 2 * i + 1,
            };
            inst.for_each_operand(|v| touch(v, at));
        }
        block
            .terminator
            .for_each_operand(|v| touch(v, 2 * range.end));
    }
    let mut order: Vec<u32> = (0..nodes.len() as u32).collect();
    order.sort_unstable_by_key(|&k| span[k as usize].0);
    let mut free: [Vec<u32>; 6] = Default::default();
    let mut active = BinaryHeap::new();
    for k in order {
        let (start, end) = span[k as usize];
        while let Some(&Reverse((e, j))) = active.peek() {
            if e >= start {
                break;
            }
            active.pop();
            let v = nodes[j as usize] as usize;
            free[type_slot(types[v])].push(locals[v]);
        }
        let v = nodes[k as usize] as usize;
        let ty = types[v];
        locals[v] = free[type_slot(ty)].pop().unwrap_or_else(|| alloc.push(ty));
        active.push(Reverse((end, k)));
    }
}

/// Allocate Wasm locals for all materialized SSA values using `BlockLiveness`
/// interference graphs per `ValType` with phi-edge coalescing.
#[allow(clippy::too_many_arguments)]
fn allocate_coalesced_locals(
    func: &FunctionSsa,
    live: &[bool],
    has_use: &[bool],
    blk_reach: &[bool],
    val_types: &[ValType],
    tree_inline: &[bool],
    direct_param_ref: &[bool],
    root_consumer: &[u32],
    val_locals: &mut [u32],
    alloc: &mut LocalAlloc,
) {
    let n = func.insts.len();
    let mut node_of = vec![u32::MAX; n];
    let mut nodes: Vec<ValueId> = Vec::new();
    for (i, inst) in func.insts.iter().enumerate() {
        if live[i] && has_use[i] && inst_has_value(inst) && !tree_inline[i] && !direct_param_ref[i]
        {
            node_of[i] = nodes.len() as u32;
            nodes.push(i as ValueId);
        }
    }
    let m = nodes.len();
    if m == 0 {
        return;
    }
    // Cap quadratic adjacency storage on giant generated functions.
    if m > MAX_COLOR_NODES {
        allocate_interval_locals(
            func,
            live,
            &nodes,
            val_types,
            tree_inline,
            root_consumer,
            val_locals,
            alloc,
        );
        return;
    }

    // Collect effective materialized operands read at each emitted instruction
    // (pulling operands of any tree-inlined subexpressions up to their root).
    let mut extra_uses: BTreeMap<(BlockId, u32), Vec<u32>> = BTreeMap::new();
    for (b, block) in func.blocks.iter().enumerate() {
        if !blk_reach[b] {
            continue;
        }
        let bid = b as BlockId;
        for i in block.inst_range.clone() {
            let vi = i as usize;
            if !tree_inline[vi] {
                continue;
            }
            let root = root_consumer[vi];
            let entry = extra_uses.entry((bid, root)).or_default();
            func.insts[vi].for_each_operand(|u| {
                let ui = u as usize;
                if ui < n && node_of[ui] != u32::MAX {
                    entry.push(node_of[ui]);
                }
            });
        }
    }

    let block_live = BlockLiveness::compute_reading(func, live);
    let words = m.div_ceil(64);
    let mut adj = vec![0u64; m * words];
    let add_edge = |adj: &mut [u64], a: usize, b: usize| {
        if a != b {
            adj[a * words + (b >> 6)] |= 1u64 << (b & 63);
            adj[b * words + (a >> 6)] |= 1u64 << (a & 63);
        }
    };

    let mut live_now: Vec<u32> = Vec::new();
    let mut in_live = vec![false; m];
    let add_live = |nd: u32, live_now: &mut Vec<u32>, in_live: &mut [bool]| {
        if !in_live[nd as usize] {
            in_live[nd as usize] = true;
            live_now.push(nd);
        }
    };

    for (b, block) in func.blocks.iter().enumerate() {
        if !blk_reach[b] {
            continue;
        }
        let bid = b as BlockId;
        for &nd in &live_now {
            in_live[nd as usize] = false;
        }
        live_now.clear();

        block_live.for_each_live_out(bid, |v| {
            let vi = v as usize;
            if vi < n && node_of[vi] != u32::MAX {
                add_live(node_of[vi], &mut live_now, &mut in_live);
            }
        });
        block.terminator.for_each_operand(|u| {
            let ui = u as usize;
            if ui < n && node_of[ui] != u32::MAX {
                add_live(node_of[ui], &mut live_now, &mut in_live);
            }
        });
        if let Some(extras) = extra_uses.get(&(bid, TERM_USE)) {
            for &nd in extras {
                add_live(nd, &mut live_now, &mut in_live);
            }
        }

        let mut block_phis: Vec<u32> = Vec::new();
        for i in block.inst_range.clone().rev() {
            let vi = i as usize;
            if !live[vi] || tree_inline[vi] {
                continue;
            }
            if matches!(func.insts[vi], Inst::Phi { .. }) {
                if node_of[vi] != u32::MAX {
                    block_phis.push(node_of[vi]);
                }
                continue;
            }
            let def_nd = node_of[vi];
            if def_nd != u32::MAX {
                let def_ty = val_types[vi];
                for &other in &live_now {
                    if val_types[nodes[other as usize] as usize] == def_ty {
                        add_edge(&mut adj, def_nd as usize, other as usize);
                    }
                }
                if in_live[def_nd as usize] {
                    in_live[def_nd as usize] = false;
                    if let Some(pos) = live_now.iter().position(|&x| x == def_nd) {
                        live_now.swap_remove(pos);
                    }
                }
            }
            func.insts[vi].for_each_operand(|u| {
                let ui = u as usize;
                if ui < n && node_of[ui] != u32::MAX {
                    add_live(node_of[ui], &mut live_now, &mut in_live);
                }
            });
            if let Some(extras) = extra_uses.get(&(bid, i)) {
                for &nd in extras {
                    add_live(nd, &mut live_now, &mut in_live);
                }
            }
        }

        // All phis at the head of `block` are defined simultaneously and
        // interfere with each other and with every value live into `block`.
        for (pi, &pnd) in block_phis.iter().enumerate() {
            let pty = val_types[nodes[pnd as usize] as usize];
            for &qnd in &block_phis[pi + 1..] {
                if val_types[nodes[qnd as usize] as usize] == pty {
                    add_edge(&mut adj, pnd as usize, qnd as usize);
                }
            }
            for &other in &live_now {
                if other != pnd && val_types[nodes[other as usize] as usize] == pty {
                    add_edge(&mut adj, pnd as usize, other as usize);
                }
            }
        }
    }

    // Union-find coalescing: merge non-interfering `(phi, incoming)` pairs
    // and same-type `(copy/noop-extend, src)` pairs to eliminate move traffic.
    let mut parent: Vec<usize> = (0..m).collect();
    let find = |parent: &mut [usize], mut x: usize| -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    };
    let mut try_coalesce = |a_v: usize, b_v: usize, adj: &mut [u64]| {
        if a_v >= n || b_v >= n || node_of[a_v] == u32::MAX || node_of[b_v] == u32::MAX {
            return;
        }
        if val_types[a_v] != val_types[b_v] {
            return;
        }
        let ra = find(&mut parent, node_of[a_v] as usize);
        let rb = find(&mut parent, node_of[b_v] as usize);
        if ra == rb {
            return;
        }
        if (adj[ra * words + (rb >> 6)] >> (rb & 63)) & 1 != 0 {
            return;
        }
        parent[rb] = ra;
        let ra_word = ra >> 6;
        let ra_bit = 1u64 << (ra & 63);
        for w in 0..words {
            let mut bits = adj[rb * words + w];
            if bits != 0 {
                adj[ra * words + w] |= bits;
                while bits != 0 {
                    let tz = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let u = (w << 6) + tz;
                    if u < m && u != ra {
                        adj[u * words + ra_word] |= ra_bit;
                    }
                }
            }
        }
    };
    for (b, block) in func.blocks.iter().enumerate() {
        if !blk_reach[b] {
            continue;
        }
        for i in block.inst_range.clone() {
            let vi = i as usize;
            if node_of[vi] == u32::MAX {
                continue;
            }
            match &func.insts[vi] {
                Inst::Phi { incoming, .. } => {
                    for &(_, iv) in incoming {
                        if iv != NO_VALUE {
                            try_coalesce(vi, iv as usize, &mut adj);
                        }
                    }
                }
                Inst::Copy { value, .. } => {
                    try_coalesce(vi, *value as usize, &mut adj);
                }
                Inst::Extend { value, kind, .. }
                    if val_types[vi] == ValType::I32
                        && matches!(kind, LoadKind::I32 | LoadKind::U32) =>
                {
                    try_coalesce(vi, *value as usize, &mut adj);
                }
                Inst::BinopI {
                    op: BinOp::And,
                    lhs,
                    rhs_imm,
                } if val_types[vi] == ValType::I32 && (*rhs_imm as u32) == u32::MAX => {
                    try_coalesce(vi, *lhs as usize, &mut adj);
                }
                _ => {}
            }
        }
    }

    // Greedy graph coloring per `ValType` over coalesced equivalence classes.
    let mut class_local: Vec<u32> = vec![u32::MAX; m];
    let mut class_color: Vec<u32> = vec![u32::MAX; m];
    let mut pool_by_type: [Vec<u32>; 6] = Default::default();
    let mut used_color = Vec::new();
    for c in 0..m {
        if find(&mut parent, c) != c {
            continue;
        }
        let ty = val_types[nodes[c] as usize];
        let pool = &mut pool_by_type[type_slot(ty)];
        used_color.clear();
        used_color.resize(pool.len(), false);
        for w in 0..words {
            let mut bits = adj[c * words + w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let nb = (w << 6) + tz;
                if nb < m {
                    let r = find(&mut parent, nb);
                    let col = class_color[r];
                    if col != u32::MAX && (col as usize) < used_color.len() {
                        used_color[col as usize] = true;
                    }
                }
            }
        }
        let (color, chosen) = if let Some(pos) = used_color.iter().position(|&u| !u) {
            (pos as u32, pool[pos])
        } else {
            let loc = alloc.push(ty);
            let pos = pool.len() as u32;
            pool.push(loc);
            (pos, loc)
        };
        class_color[c] = color;
        class_local[c] = chosen;
    }

    for (nd, &v) in nodes.iter().enumerate() {
        let r = find(&mut parent, nd);
        val_locals[v as usize] = class_local[r];
    }
}

/// Build the complete local and shadow-stack layout for `func`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_layout(
    func: &FunctionSsa,
    abi: &FuncAbi,
    target: Target,
    needs_dispatch: bool,
    has_setjmp: bool,
    optimize: bool,
    precomputed: Option<FuncLiveness>,
) -> LocalLayout {
    let mut val_types = compute_val_types(func);
    let FuncLiveness {
        blk_reach,
        live,
        has_use,
    } = precomputed.unwrap_or_else(|| FuncLiveness::compute(func));
    let ext32 = if optimize {
        let ext = compute_ext32(
            func,
            abi,
            target,
            &blk_reach,
            &val_types,
            &live,
            !has_setjmp,
        );
        let hi_obs = compute_wasm_high_observed(func, abi, target, &live, &blk_reach, &ext);
        narrow_val_types_wasm32(func, abi, target, &hi_obs, &ext, &mut val_types);
        ext
    } else {
        vec![Ext32::NONE; func.insts.len()]
    };
    let mut alloc = LocalAlloc::new(abi.sig.params.len() as u32);

    // 1. Scan slot usage, frame needs, and outgoing variadic buffer max size.
    let mut max_neg_slot: usize = 0;
    let mut escaped_params: BTreeSet<usize> = BTreeSet::new();
    let mut param_has_store: BTreeSet<usize> = BTreeSet::new();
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
                    param_has_store.insert(pos);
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
                if call.callee_variadic {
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

    // 2. Decide each parameter's home (incoming Wasm param, local copy, or frame slot).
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
            ParamLowering::Scalar { wasm_idx, ty } => {
                let partial_store = param_store_min
                    .get(&pos)
                    .zip(param_load_max.get(&pos))
                    .is_some_and(|(&sw, &lw)| sw < lw);
                let can_promote = !escaped_params.contains(&pos)
                    && !param_bad_bank.contains(&pos)
                    && !partial_store;
                if can_promote {
                    if optimize && !param_has_store.contains(&pos) {
                        param_homes.push(ParamHome::Local { idx: wasm_idx, ty });
                    } else {
                        let local_ty = match ty {
                            ValType::I32 | ValType::I64 => ValType::I64,
                            other => other,
                        };
                        let idx = alloc.push(local_ty);
                        param_homes.push(ParamHome::Local { idx, ty: local_ty });
                    }
                } else {
                    mem_params.push(pos);
                    param_homes.push(ParamHome::Memory { offset: 0 });
                }
            }
        }
    }

    // 3. Lay out the shadow-stack frame (all offsets >= 0 relative to `$__fp`).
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
    let frame_bytes = if has_setjmp {
        cursor.max(16).next_multiple_of(16)
    } else if cursor == 0 {
        0
    } else {
        cursor.next_multiple_of(16)
    };
    let needs_stack = frame_bytes > 0 || has_alloca || needs_frame_ptr;
    let dynamic_sp = has_alloca || frame_align > 16;

    // 4. Allocate frame/state locals and per-SSA-value locals.
    let ptr_ty = if target.is_wasm64() {
        ValType::I64
    } else {
        ValType::I32
    };
    let fp_local = needs_stack.then(|| alloc.push(ptr_ty));
    let saved_sp_local = dynamic_sp.then(|| alloc.push(ptr_ty));
    let state_local = needs_dispatch.then(|| alloc.push(ValType::I32));
    let lj_env_local = has_setjmp.then(|| alloc.push(ptr_ty));
    let lj_val_local = has_setjmp.then(|| alloc.push(ValType::I32));

    let n = func.insts.len();
    let mut val_locals = vec![u32::MAX; n];
    let mut direct_param_ref = vec![false; n];
    let opt_locals = optimize && !has_setjmp;
    if opt_locals {
        for (i, inst) in func.insts.iter().enumerate() {
            if !live[i] || !has_use[i] {
                continue;
            }
            if let Inst::ParamRef { idx, kind } = *inst {
                let pos = idx as usize;
                if !param_has_store.contains(&pos)
                    && !escaped_params.contains(&pos)
                    && let Some(ParamLowering::Scalar { wasm_idx, ty }) = abi.params.get(pos)
                    && val_types[i] == *ty
                {
                    let exact = match ty {
                        ValType::I32 => {
                            matches!(kind, LoadKind::I32 | LoadKind::U32 | LoadKind::I64)
                        }
                        ValType::I64 => kind == LoadKind::I64,
                        ValType::F32 => kind == LoadKind::F32,
                        ValType::F64 => kind == LoadKind::F64,
                        ValType::V128 => kind == LoadKind::V128,
                        ValType::FuncRef => false,
                    };
                    if exact {
                        direct_param_ref[i] = true;
                        val_locals[i] = *wasm_idx;
                    }
                }
            } else if let Inst::Copy { value, .. } = *inst {
                let sv = value as usize;
                if sv < i && direct_param_ref[sv] && val_types[i] == val_types[sv] {
                    direct_param_ref[i] = true;
                    val_locals[i] = val_locals[sv];
                }
            } else if let Inst::Extend { value, kind, .. } = *inst
                && val_types[i] == ValType::I32
                && matches!(kind, LoadKind::I32 | LoadKind::U32)
            {
                let sv = value as usize;
                if sv < i && direct_param_ref[sv] && val_types[sv] == ValType::I32 {
                    direct_param_ref[i] = true;
                    val_locals[i] = val_locals[sv];
                }
            } else if let Inst::BinopI {
                op: BinOp::And,
                lhs,
                rhs_imm,
            } = *inst
                && val_types[i] == ValType::I32
                && (rhs_imm as u32) == u32::MAX
            {
                let sv = lhs as usize;
                if sv < i && direct_param_ref[sv] && val_types[sv] == ValType::I32 {
                    direct_param_ref[i] = true;
                    val_locals[i] = val_locals[sv];
                }
            }
        }
    }

    let tree_inline = if opt_locals {
        let (ti, root_consumer) = compute_tree_inline(func, &live, &blk_reach, &direct_param_ref);
        allocate_coalesced_locals(
            func,
            &live,
            &has_use,
            &blk_reach,
            &val_types,
            &ti,
            &direct_param_ref,
            &root_consumer,
            &mut val_locals,
            &mut alloc,
        );
        ti
    } else {
        let nodes = func
            .insts
            .iter()
            .enumerate()
            .filter(|(i, inst)| live[*i] && has_use[*i] && inst_has_value(inst))
            .map(|(i, _)| i as ValueId);
        if n > MAX_COLOR_NODES {
            allocate_interval_locals(
                func,
                &live,
                &nodes.collect::<Vec<_>>(),
                &val_types,
                &[],
                &[],
                &mut val_locals,
                &mut alloc,
            );
        } else {
            for v in nodes {
                val_locals[v as usize] = alloc.push(val_types[v as usize]);
            }
        }
        vec![false; n]
    };

    let (next_local, decl_locals) = alloc.finish();
    LocalLayout {
        val_types,
        ext32,
        live,
        tree_inline,
        direct_param_ref,
        val_locals,
        decl_locals,
        next_local,
        param_homes,
        fp_local,
        saved_sp_local,
        state_local,
        lj_env_local,
        lj_val_local,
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
            ValType::V128 => !access_is_int && access_bytes == 16,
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

    fn finish(self) -> (u32, Vec<(u32, ValType)>) {
        (self.next, self.runs)
    }
}
