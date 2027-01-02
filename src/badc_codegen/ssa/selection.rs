//! Lowering choices that depend on both SSA operands and register placement.
pub mod aarch64;
pub(crate) mod x86_64;
use super::reg_alloc::{
    LoopSaveCode, Place, X86_SCRATCH_PAIR, is_call_site, produces_value, tls_addr_is_call,
    x86_implicit_writes,
};
use crate::badc_codegen::ir::{
    BinOp, FpCastKind, FunctionSsa, Inst, LoadKind, NO_VALUE, Terminator, ValueId,
};
use crate::badc_codegen::target::Target;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
pub(crate) use x86_64::{asm_flag_output_nibble, x86_mask_takes_bt};

/// All speculative allocations must use the final target options.
#[derive(Clone, Copy)]
pub(crate) struct Context<'a> {
    pub target: Target,
    pub fixed: super::FixedRegs,
    pub native: Option<&'a super::NativeOptions>,
}

impl<'a> Context<'a> {
    pub(crate) fn new(target: Target, native: &'a super::NativeOptions) -> Self {
        Self {
            target,
            fixed: native.fixed_regs,
            native: Some(native),
        }
    }

    #[cfg(test)]
    pub(crate) fn conservative(target: Target, fixed: super::FixedRegs) -> Self {
        Self {
            target,
            fixed,
            native: None,
        }
    }
}

/// What the emitter selects from a coloring rather than reads off it: the
/// sign-narrowing shifts it folds, the increments an aarch64 select alone
/// reads, the comparisons fused into their branch, and the mask tests.
#[derive(Debug, Clone)]
pub struct SelectionPlan {
    /// For `BinopI(Shr, X, K)` insts the allocator recognized as
    /// the upper half of a sign-narrow `Shl K; Shr K` pair (K in
    /// {32, 48, 56}), the original pre-narrow value (the Shl's
    /// lhs). NO_VALUE for any other inst. The emit pass collapses
    /// the pair into a single sxtw / sxth / sxtb (aarch64) or
    /// movsxd / movsx (x86_64); the upstream Shl loses its only
    /// consumer through the matching use_count decrement, so DCE
    /// kills it.
    pub sxtw_source: Vec<ValueId>,
    /// Parallel to `sxtw_source`. When `sxtw_source[i] != NO_VALUE`
    /// this holds the matching K (32 / 48 / 56) so the emit pass
    /// can pick the right sign-extend width without re-walking the
    /// inst's operands.
    pub sxtw_k: Vec<i64>,
    /// True for `Binop` / `BinopI` comparison insts (integer and FP),
    /// and on x86-64 for integer loads ([`x86_64::zero_testable_load`]),
    /// that the allocator recognized as the source of a `Bz` / `Bnz`
    /// terminator's cond, with cond consumed only by that terminator
    /// and every instruction between the compare and the block's end
    /// leaving the host flags untouched; also a comparison only selects
    /// after it in its block read, under the same window. The emit pass
    /// skips the `cset` / `setcc` materialization and the terminator
    /// emits `b.cond` (aarch64) or `j.cond` (x86_64), a select `csel` or
    /// `cmov`, directly off the flags the compare set. The compare's
    /// value has no place on aarch64 then. On x86_64 it keeps its own: the
    /// destination register doubles as the operand-staging scratch.
    pub branch_fused: Vec<bool>,
    /// Per value: a mask in `branch_fused` that selects read, which sets
    /// the flags with aarch64 `tst` where a branch's mask is its `tbz`.
    pub mask_tests: Vec<bool>,
    /// Per value: an aarch64 select one of whose arms is the other plus
    /// one, which its `csinc` forms; that increment, read by nothing else,
    /// is never materialized.
    pub select_inc: Vec<bool>,
    /// x64 increments keyed by the comparison whose carry they read.
    pub carry_inc: BTreeMap<ValueId, x86_64::CarryIncrement>,
    pub vector_memory: BTreeMap<ValueId, x86_64::VectorMemory>,
    /// AArch64: branch-fused bit tests lowered as `tbz` / `tbnz`, mapping the
    /// condition value to `(tested_value, bit_index, invert)`.
    pub a64_bit_test: BTreeMap<ValueId, (ValueId, u8, bool)>,
    /// Bitwise-not folds (`bic` / `orn` / `eon` on AArch64, BMI1 `andn` on
    /// x86-64), mapping the binop to `(lhs, unnegated_rhs)`.
    pub bit_not: BTreeMap<ValueId, (ValueId, ValueId)>,
}

/// The condition usable after a selected instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlagEffect {
    Preserve,
    Define(ValueId),
    Clobber,
}

impl SelectionPlan {
    /// Whether the branch or select reading `v` takes the flags `v` sets.
    pub(crate) fn sets_flags(&self, v: ValueId) -> bool {
        // A64 TBZ tests the value at the branch and leaves NZCV alone.
        self.branch_fused.get(v as usize) == Some(&true) && !self.a64_bit_test.contains_key(&v)
    }

    /// The flags after `v` as emitted under `strict_align`, the emitter's own.
    pub(crate) fn flags(
        &self,
        func: &FunctionSsa,
        v: ValueId,
        is_x86: bool,
        strict_align: bool,
    ) -> FlagEffect {
        if self.branch_fused.get(v as usize) == Some(&true) {
            return if self.sets_flags(v) {
                FlagEffect::Define(v)
            } else {
                FlagEffect::Preserve
            };
        }
        if preserves_flags(&func.insts[v as usize], is_x86, strict_align) {
            FlagEffect::Preserve
        } else {
            FlagEffect::Clobber
        }
    }

    /// Nothing folded or fused, for `n` values.
    pub(crate) fn unfolded(n: usize) -> Self {
        SelectionPlan {
            sxtw_source: alloc::vec![NO_VALUE; n],
            sxtw_k: alloc::vec![0; n],
            branch_fused: alloc::vec![false; n],
            mask_tests: alloc::vec![false; n],
            select_inc: alloc::vec![false; n],
            carry_inc: BTreeMap::new(),
            vector_memory: BTreeMap::new(),
            a64_bit_test: BTreeMap::new(),
            bit_not: BTreeMap::new(),
        }
    }
}

/// The emitter decomposes a bounded transfer only under strict alignment.
pub(crate) fn narrow_bound(align: u8, strict: bool) -> Option<u32> {
    (strict && align != 0).then_some(u32::from(align))
}

fn single_access(align: u8, disp: i32, width: u8, strict: bool) -> bool {
    let Some(bound) = narrow_bound(align, strict) else {
        return true;
    };
    let width = u32::from(width);
    width.is_power_of_two()
        && width <= 8
        && super::super::access_unit(disp.max(0) as u32, width, bound, true) == width
}

pub(crate) fn flags_survive(inst: &Inst, is_x86: bool) -> bool {
    preserves_flags(inst, is_x86, true)
}

/// Whether `inst`'s lowering leaves the host flags intact. On x86_64
/// every integer ALU op writes them, a zero immediate materializes as
/// `xor r, r`, and the unsigned FP converts test the sign bit with
/// flag-setting arithmetic; scalar SSE and the mov / lea / movzx
/// families do not. On aarch64 only the comparisons reach a
/// flag-setting form (`subs` / `fcmp`).
fn preserves_flags(inst: &Inst, is_x86: bool, strict: bool) -> bool {
    match inst {
        Inst::Imm(k) => !(is_x86 && *k == 0),
        // Under strict alignment a packed access can split into pieces.
        // The x86 shifts and ORs assembling them write the flags.
        Inst::Load {
            align, disp, kind, ..
        } => !is_x86 || single_access(*align, *disp, kind.bytes(), strict),
        Inst::Store {
            align, disp, kind, ..
        } => !is_x86 || single_access(*align, *disp, kind.bytes(), strict),
        Inst::Undef
        | Inst::ExceptionCode
        | Inst::ParentLocalAddr { .. }
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::BlockAddr(_)
        | Inst::LocalAddr(_)
        | Inst::AllocaInit(_)
        | Inst::LifetimeEnd(_)
        | Inst::ParamRef { .. }
        | Inst::ParamPart { .. }
        | Inst::Phi { .. }
        | Inst::LoadLocal { .. }
        | Inst::LoadIndexed { .. }
        | Inst::SegLoad { .. }
        | Inst::StoreLocal { .. }
        | Inst::StoreIndexed { .. }
        | Inst::SegStore { .. }
        | Inst::Extend { .. }
        | Inst::Copy { .. }
        | Inst::NonZero(_)
        | Inst::AsmOut { .. }
        | Inst::Fneg(_)
        | Inst::Fma { .. } => true,
        // 16-bit bswap lowers to `rol` on x86-64 (modifies CF/OF); 32/64-bit
        // `bswap` and all AArch64 `rev` forms leave flags intact.
        Inst::Bswap { width, .. } => !is_x86 || *width != 2,
        Inst::FpCast { kind, .. } => {
            !(is_x86
                && matches!(
                    kind,
                    FpCastKind::UFpToInt
                        | FpCastKind::UIntToFp
                        | FpCastKind::FpToIntSat
                        | FpCastKind::UFpToIntSat
                ))
        }
        // x86-64 `neg` sets the flags; the aarch64 `sub Xd,XZR,Xn` it
        // lowers to does not, nor do MADD, MSUB, SBFM, UBFM and a
        // shifted-register ADD, SUB, AND, ORR or EOR.
        Inst::Neg(_)
        | Inst::BitCount { .. }
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. } => !is_x86,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            if is_x86 {
                crate::badc_codegen::ir::is_fp_arith_op(*op)
            } else {
                !crate::badc_codegen::ir::is_comparison_op(*op)
            }
        }
        Inst::TlsAddr(_)
        | Inst::Udiv128 { .. }
        | Inst::Call { .. }
        | Inst::CallIndirect { .. }
        | Inst::CallExt { .. }
        | Inst::Mzero { .. }
        | Inst::Mcpy { .. }
        | Inst::AtomicRmw { .. }
        | Inst::AtomicCas { .. }
        | Inst::AtomicCas16 { .. }
        | Inst::AtomicLoad { .. }
        | Inst::AtomicStore { .. }
        | Inst::MaskedStore { .. }
        | Inst::Intrinsic { .. }
        | Inst::Simd { .. }
        | Inst::SimdVal { .. }
        | Inst::VecBinop { .. }
        | Inst::VecInsert { .. }
        | Inst::VecSplat { .. }
        | Inst::VecConst { .. }
        | Inst::VecExtract { .. }
        | Inst::Select { .. }
        | Inst::InlineAsm { .. }
        | Inst::RetPart { .. }
        | Inst::AggParts { .. } => false,
    }
}

/// Whether a branch on `x & imm`, the mask read by that branch alone,
/// tests the bits in place: x86-64 with a `test` whose immediate holds
/// the mask (a byte, a zero-extended word, or a sign-extended word) or
/// with `bt` for one bit, aarch64 with `tbz` / `tbnz` for one bit. A
/// low-word branch reads the mask's low 32 bits, which a mask with a bit
/// above 31 does not give.
pub(crate) fn branch_mask_fuses(imm: i64, low_word: bool, is_x86: bool) -> bool {
    let low = (0..=u32::MAX as i64).contains(&imm);
    let one_bit = (imm as u64).is_power_of_two();
    let in_place = one_bit || (is_x86 && (low || i32::try_from(imm).is_ok()));
    in_place && (low || !low_word)
}

/// Whether `tp` stays intact from `from + 1` through `to` (exclusive) on
/// AArch64, skipping `skip`.
#[allow(clippy::too_many_arguments)]
fn place_survives(
    func: &FunctionSsa,
    target: Target,
    places: &[Place],
    use_counts: &[u32],
    from: ValueId,
    to: ValueId,
    skip: ValueId,
    tp: Place,
    tls: bool,
) -> bool {
    if !matches!(tp, Place::IntReg(_) | Place::Spill(_)) {
        return false;
    }
    let is_x86 = target.is_x86_64();
    let callee_or_spill = match tp {
        Place::Spill(_) => true,
        Place::IntReg(r) if target.is_aarch64() => (20..=28).contains(&r),
        Place::IntReg(r) if matches!(target, Target::ElfX64(_)) => matches!(r, 3 | 5 | 12..=15),
        Place::IntReg(r) if matches!(target, Target::PeX64(_)) => {
            matches!(r, 3 | 5 | 6 | 7 | 12..=15)
        }
        _ => false,
    };
    for p in (from + 1)..to {
        if p == skip {
            continue;
        }
        let inst = &func.insts[p as usize];
        if inst.is_lifetime_marker()
            || matches!(inst, Inst::Phi { .. } | Inst::Undef)
            || super::emit_common::is_dead_pure_counts(func, inst, p, use_counts)
        {
            continue;
        }
        if places[p as usize] == tp {
            return false;
        }
        if let Place::IntReg(r) = tp {
            if matches!(inst, Inst::InlineAsm { .. }) {
                return false;
            }
            if is_x86 {
                if (x86_implicit_writes(inst) >> r) & 1 != 0 {
                    return false;
                }
                if matches!(
                    inst,
                    Inst::Mcpy { .. } | Inst::Mzero { .. } | Inst::AtomicCas16 { .. }
                ) {
                    return false;
                }
            }
        }
        if !callee_or_spill && is_call_site(inst, tls) {
            return false;
        }
    }
    true
}

/// [`SelectionPlan`] of a round's coloring. A folded shift or a fused
/// comparison no longer reads its operands, so their use counts and places
/// change with it.
pub(super) fn plan_selection(
    func: &FunctionSsa,
    cx: Context<'_>,
    use_counts: &mut [u32],
    places: &mut [Place],
    loop_saves: &LoopSaveCode,
) -> SelectionPlan {
    let target = cx.target;
    let strict_align = cx.native.is_none_or(|n| n.strict_align);
    let (sxtw_source, sxtw_k) = plan_sign_narrow(func, target, use_counts, places);
    // Likewise the increment an aarch64 select alone reads, of its other arm.
    let mut select_inc = Vec::new();
    if target.is_aarch64() {
        select_inc.resize(func.insts.len(), false);
        for (s, inst) in func.insts.iter().enumerate() {
            let Inst::Select {
                a,
                b,
                kind: LoadKind::I64,
                ..
            } = *inst
            else {
                continue;
            };
            if use_counts[s] == 0 {
                continue;
            }
            for (inc, x) in [(a, b), (b, a)] {
                if use_counts[inc as usize] == 1
                    && matches!(func.insts[inc as usize],
                Inst::BinopI { op: BinOp::Add, lhs, rhs_imm: 1 } if lhs == x)
                {
                    use_counts[inc as usize] = 0;
                    use_counts[x as usize] -= 1;
                    select_inc[s] = true;
                    break;
                }
            }
        }
    }
    // Recognize comparison-feeding-branch sites. The terminator's cond
    // must be a Binop / BinopI comparison defined in the same block
    // with the terminator as its single consumer (except for selects
    // sharing x86 asm flags, below), and every following
    // instruction the emit produces code for must leave the host flags
    // untouched, so the branch reads the flags the comparison set. The
    // emit drops the `cset` / `setcc` materialization and the
    // terminator branches on the condition directly (`b.cond` / `jcc`,
    // with the per-arch FP forms covering the unordered cases). The
    // phi predecessor moves emitted between the body and the
    // terminator use only flag-transparent instructions (mov / xchg /
    // spill load / store / movz / fmov) except the case guarded below.
    let is_compare_op = crate::badc_codegen::ir::is_comparison_op;
    let is_x86 = target.is_x86_64();
    let tls = tls_addr_is_call(target, func);
    let bit_not = plan_bit_not(func, target, places, use_counts, tls);
    let flags_survive = |inst: &Inst| preserves_flags(inst, is_x86, strict_align);
    // Whether the edge `pred -> succ` carries an FP-classed phi income
    // that is the integer constant zero: its predecessor-exit move
    // re-materializes the bits through the integer scratch, which on
    // x86_64 is a flag-writing `xor`.
    let fp_zero_phi_income =
        |succ: super::super::ir::BlockId, pred: super::super::ir::BlockId| -> bool {
            let Some(block) = func.blocks.get(succ as usize) else {
                return false;
            };
            for i in block.inst_range.clone() {
                let Some(Inst::Phi { incoming, kind }) = func.insts.get(i as usize) else {
                    break;
                };
                if !matches!(kind, LoadKind::F32 | LoadKind::F64) {
                    continue;
                }
                if incoming.iter().any(|&(p, s)| {
                    p == pred && matches!(func.insts.get(s as usize), Some(Inst::Imm(0)))
                }) {
                    return true;
                }
            }
            false
        };
    let mut branch_fused: Vec<bool> = vec![false; func.insts.len()];
    let mut a64_bit_test: BTreeMap<ValueId, (ValueId, u8, bool)> = BTreeMap::new();
    let mut preds = None;
    for (bidx, block) in func.blocks.iter().enumerate() {
        let (cond, target_blk, fall_through) = match block.terminator {
            super::super::ir::Terminator::Bz {
                cond,
                target,
                fall_through,
            }
            | super::super::ir::Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => (cond, target, fall_through),
            _ => continue,
        };
        let Some(&readers) = use_counts.get(cond as usize) else {
            continue;
        };
        let local = block.inst_range.contains(&cond);
        // An x86 asm flag output read by a cmov and a jcc may cross one jump
        // into a block with a single predecessor and no phi moves.
        let mut before = 0..0;
        let mut after = block.inst_range.clone();
        if !local || readers != 1 {
            if !is_x86 || asm_flag_output_nibble(func, cond).is_none() {
                continue;
            }
            if !local {
                let preds = preds.get_or_insert_with(|| super::mem2reg::predecessors(func));
                let Some(&[pred]) = preds.get(bidx) else {
                    continue;
                };
                let parent = &func.blocks[pred as usize];
                if bidx == 0
                    || !matches!(parent.terminator, Terminator::Jmp(to) if to as usize == bidx)
                    || !parent.inst_range.contains(&cond)
                    || after
                        .clone()
                        .any(|p| matches!(func.insts[p as usize], Inst::Phi { .. }))
                {
                    continue;
                }
                before = cond + 1..parent.inst_range.end;
            }
        }
        if local {
            after.start = cond + 1;
        }
        let low_word = func.low_word_tests.get(bidx).copied().unwrap_or(false);
        // AArch64: test a single bit with `tbz` / `tbnz` without clobbering
        // NZCV, allowing intervening instructions that keep the tested value.
        if !is_x86 {
            let bit_cand = match func.insts.get(cond as usize) {
                Some(&Inst::BinopI {
                    op: BinOp::And,
                    lhs,
                    rhs_imm,
                }) if branch_mask_fuses(rhs_imm, low_word, false) => {
                    Some((lhs, (rhs_imm as u64).trailing_zeros() as u8, false, None))
                }
                Some(&Inst::BitField {
                    value,
                    lsb,
                    width: 1,
                    ..
                }) if lsb < 64 => Some((value, lsb, false, None)),
                Some(&Inst::BinopI {
                    op: BinOp::Lt,
                    lhs,
                    rhs_imm: 0,
                }) => {
                    let bit = if crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, cond) {
                        31
                    } else {
                        63
                    };
                    Some((lhs, bit, false, None))
                }
                Some(&Inst::BinopI {
                    op: BinOp::Ge,
                    lhs,
                    rhs_imm: 0,
                }) => {
                    let bit = if crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, cond) {
                        31
                    } else {
                        63
                    };
                    Some((lhs, bit, true, None))
                }
                Some(&Inst::BinopI {
                    op: op @ (BinOp::Eq | BinOp::Ne),
                    lhs: and_v,
                    rhs_imm,
                }) if block.inst_range.contains(&and_v)
                    && and_v < cond
                    && use_counts[and_v as usize] == 1
                    && branch_mask_fuses(rhs_imm, low_word, false) =>
                {
                    match func.insts[and_v as usize] {
                        Inst::BinopI {
                            op: BinOp::And,
                            lhs,
                            rhs_imm: m,
                        } if m == rhs_imm => Some((
                            lhs,
                            (m as u64).trailing_zeros() as u8,
                            op == BinOp::Ne,
                            Some(and_v),
                        )),
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some((tested, bit, invert, extra_dead)) = bit_cand {
                let tp = places[tested as usize];
                let from = extra_dead.unwrap_or(cond);
                let pred = bidx as super::super::ir::BlockId;
                let phi_clobbers = [target_blk, fall_through].into_iter().any(|succ| {
                    func.blocks.get(succ as usize).is_some_and(|sb| {
                        sb.inst_range.clone().any(|p| {
                            let Inst::Phi { incoming, .. } = &func.insts[p as usize] else {
                                return false;
                            };
                            use_counts[p as usize] > 0
                                && places[p as usize] == tp
                                && incoming
                                    .iter()
                                    .find(|&&(b, _)| b == pred)
                                    .is_some_and(|&(_, s)| places[s as usize] != tp)
                        })
                    })
                });
                let save_clobbers = loop_saves
                    .loads_at_end_of(pred)
                    .iter()
                    .any(|s| !s.is_fp && Place::IntReg(s.reg) == tp);
                if !phi_clobbers
                    && !save_clobbers
                    && place_survives(
                        func,
                        target,
                        places,
                        use_counts,
                        from,
                        block.inst_range.end,
                        cond,
                        tp,
                        tls,
                    )
                {
                    if let Some(dead) = extra_dead {
                        use_counts[dead as usize] = 0;
                    }
                    branch_fused[cond as usize] = true;
                    a64_bit_test.insert(cond, (tested, bit, invert));
                    continue;
                }
            }
        }
        let sets_flags = if is_x86 {
            x86_64::condition(func, cond, low_word).is_some()
        } else {
            matches!(func.insts.get(cond as usize),
                Some(Inst::Binop {op,..} | Inst::BinopI {op,..}) if is_compare_op(*op)
                    && crate::badc_codegen::aarch64::emit::branch_fuses(*op))
        };
        if !sets_flags {
            continue;
        }
        let mut accounted = 1; // the terminator
        let window_ok = before.chain(after).all(|p| {
            let inst = &func.insts[p as usize];
            if matches!(*inst, Inst::Select { cond: c, .. } if c == cond)
                && use_counts[p as usize] != 0
            {
                accounted += 1;
                return true;
            }
            // A dead pure inst and a lifetime marker emit no code.
            inst.is_lifetime_marker()
                || (func.is_pure(inst) && use_counts[p as usize] == 0)
                || flags_survive(inst)
        });
        if !window_ok || accounted != readers {
            continue;
        }
        if is_x86
            && (fp_zero_phi_income(target_blk, bidx as super::super::ir::BlockId)
                || fp_zero_phi_income(fall_through, bidx as super::super::ir::BlockId))
        {
            continue;
        }
        branch_fused[cond as usize] = true;
    }
    // Likewise a comparison, a mask one `test` / `bt` or aarch64 `tst`
    // holds, or an x86-64 load compared with zero in memory, that only later
    // selects in its block read.
    let mut mask_tests: Vec<bool> = vec![false; func.insts.len()];
    // Per condition later selects in its block read: their count, the last, any low-word test.
    #[derive(Default)]
    struct SelectUses {
        count: u32,
        last: ValueId,
        low_word: bool,
    }
    let mut vector_memory = BTreeMap::new();
    let mut selects_of = BTreeMap::<ValueId, SelectUses>::new();
    for block in &func.blocks {
        for p in block.inst_range.clone() {
            if is_x86
                && matches!(
                    func.insts[p as usize],
                    Inst::VecBinop { .. } | Inst::SimdVal { .. }
                )
                && let Some(mem) = x86_64::vector_memory(
                    func,
                    block.inst_range.start,
                    p,
                    use_counts,
                    places,
                    strict_align,
                )
            {
                vector_memory.insert(p, mem);
            }
            if let Inst::Select { cond, .. } = func.insts[p as usize]
                && block.inst_range.contains(&cond)
                && cond < p
            {
                let uses = selects_of.entry(cond).or_default();
                uses.count += 1;
                uses.last = p;
                uses.low_word |= super::super::passes::narrow::is_cmp32(&func.cmp32, p);
            }
        }
    }
    let mut carry_inc = BTreeMap::new();
    for (c, uses) in selects_of {
        if branch_fused[c as usize] || use_counts[c as usize] != uses.count {
            continue;
        }
        let tests = if is_x86 {
            if x86_64::condition(func, c, uses.low_word).is_none() {
                continue;
            }
            false
        } else {
            match func.insts[c as usize] {
                Inst::BinopI {
                    op: BinOp::And,
                    rhs_imm,
                    ..
                } if crate::badc_codegen::aarch64::encode::encode_logical_imm(
                    rhs_imm as u64,
                    true,
                )
                .is_some()
                    && (!uses.low_word || u32::try_from(rhs_imm).is_ok()) =>
                {
                    true
                }
                Inst::Binop { op, .. } | Inst::BinopI { op, .. }
                    if is_compare_op(op)
                        && crate::badc_codegen::aarch64::emit::compare_fuses(op) =>
                {
                    false
                }
                _ => continue,
            }
        };
        let reads =
            |p: ValueId| matches!(func.insts[p as usize], Inst::Select { cond, .. } if cond == c);
        let window_ok = ((c + 1)..uses.last).all(|p| {
            let inst = &func.insts[p as usize];
            reads(p)
                || inst.is_lifetime_marker()
                || (func.is_pure(inst) && use_counts[p as usize] == 0)
                || flags_survive(inst)
        });
        if window_ok {
            branch_fused[c as usize] = true;
            mask_tests[c as usize] = tests;
            if is_x86
                && uses.count == 1
                && use_counts[uses.last as usize] != 0
                && let Some(fold) = x86_64::carry_increment(func, use_counts, places, uses.last)
            {
                carry_inc.insert(c, fold);
            }
        }
    }
    // Drop the "value-also-in-acc" propagate slot for stores and copies
    // whose defined value is unread. c5 store ops leave the stored value
    // in the accumulator and a copy yields its destination; if nothing
    // downstream reads it, the emit path's mov-to-dst is dead work.
    // Setting the Place to None makes the propagate skip. An atomic's
    // unread prior contents take no register either, which lets a bitwise
    // read-modify-write keep none. A phi nothing reads has no reader to
    // place either: None drops its predecessor-exit moves in
    // `edge_moves`.
    for (v, inst) in func.insts.iter().enumerate() {
        if use_counts[v] == 0
            && matches!(
                inst,
                Inst::Store { .. }
                    | Inst::StoreLocal { .. }
                    | Inst::StoreIndexed { .. }
                    | Inst::SegStore { .. }
                    | Inst::Mcpy { .. }
                    | Inst::AtomicRmw { .. }
                    | Inst::AtomicCas { .. }
                    | Inst::AtomicCas16 { .. }
                    | Inst::Phi { .. }
            )
        {
            places[v] = Place::None;
        }
        if !is_x86 && branch_fused[v] {
            places[v] = Place::None;
        }
    }
    SelectionPlan {
        sxtw_source,
        sxtw_k,
        select_inc,
        carry_inc,
        vector_memory,
        branch_fused,
        mask_tests,
        a64_bit_test,
        bit_not,
    }
}

/// The sign-narrow shift pairs the emit folds into one sign extension, as
/// [`SelectionPlan::sxtw_source`] and [`SelectionPlan::sxtw_k`].
fn plan_sign_narrow(
    func: &FunctionSsa,
    target: Target,
    use_counts: &mut [u32],
    places: &[Place],
) -> (Vec<ValueId>, Vec<i64>) {
    // Recognize the c5 sign-narrow shape:
    //   Shl(X, K) ; Shr(_, K)   with K in {32, 48, 56}
    // The shift's rhs may arrive either as a `BinopI` (with the
    // immediate folded into the inst) or as a `Binop` whose `rhs`
    // names an `Imm(K)` value -- the walker produces the latter
    // because the parser emits the narrow as wrapping `Expr::Binary`
    // nodes carrying an `IntLit(K)` rhs. Decrement the producer
    // counts so DCE removes the Shl, the Shr, and the Imm(s);
    // the emit pass picks sxtw / sxth / sxtb via `sxtw_source`.
    let mut sxtw_source: Vec<ValueId> = vec![NO_VALUE; func.insts.len()];
    let mut sxtw_k: Vec<i64> = vec![0; func.insts.len()];
    let shift_shape = |inst: &Inst| -> Option<(BinOp, ValueId, i64, Option<ValueId>)> {
        match inst {
            Inst::BinopI { op, lhs, rhs_imm } => Some((*op, *lhs, *rhs_imm, None)),
            Inst::Binop { op, lhs, rhs } => {
                if let Some(Inst::Imm(k)) = func.insts.get(*rhs as usize) {
                    Some((*op, *lhs, *k, Some(*rhs)))
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    // The fold reads `places[shl_src]` when the Shr is emitted, past the
    // source's coloring-visible live range (its last use is the Shl). It
    // is sound only when nothing between the pair can change that place:
    // both insts in one block, every intervening inst free of fixed
    // emit-level clobbers (calls, div/mod, register-count shifts,
    // atomics, mcpy), and no intervening definition colored onto the
    // same place.
    let mut block_of: Vec<u32> = vec![0; func.insts.len()];
    for (b, blk) in func.blocks.iter().enumerate() {
        for v in blk.inst_range.clone() {
            block_of[v as usize] = b as u32;
        }
    }
    let clobber_free = |inst: &Inst| -> bool {
        match inst {
            Inst::Imm(_)
            | Inst::Undef
            | Inst::ExceptionCode
            | Inst::ParentLocalAddr { .. }
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::BlockAddr(_)
            | Inst::LocalAddr(_)
            | Inst::Extend { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Copy { .. }
            | Inst::NonZero(_)
            | Inst::FpCast { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Load { .. }
            | Inst::LoadLocal { .. }
            | Inst::LoadIndexed { .. }
            | Inst::Store { .. }
            | Inst::StoreLocal { .. }
            | Inst::StoreIndexed { .. }
            | Inst::MaskedStore { .. }
            | Inst::SegLoad { .. }
            | Inst::SegStore { .. }
            | Inst::SimdVal { .. }
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::Select { .. } => true,
            // AArch64 `madd` / `msub` write only the result; the x86-64
            // lowering may form the product in a multiplicand's register.
            Inst::MulAdd { .. } => !target.is_x86_64(),
            Inst::BinopI { op, .. } => {
                !matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu)
            }
            // Mulh / Mulhu join the divides: on x86_64 all six hijack
            // rdx:rax and push / pop around the sequence.
            Inst::Binop { op, .. } => !matches!(
                op,
                BinOp::Div
                    | BinOp::Divu
                    | BinOp::Mod
                    | BinOp::Modu
                    | BinOp::Mulh
                    | BinOp::Mulhu
                    | BinOp::Shl
                    | BinOp::Shr
                    | BinOp::Shru
            ),
            Inst::TlsAddr(_)
            | Inst::Udiv128 { .. }
            | Inst::Call { .. }
            | Inst::CallIndirect { .. }
            | Inst::CallExt { .. }
            | Inst::Mzero { .. }
            | Inst::Mcpy { .. }
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. }
            | Inst::AtomicLoad { .. }
            | Inst::AtomicStore { .. }
            | Inst::Intrinsic { .. }
            | Inst::Simd { .. }
            | Inst::InlineAsm { .. }
            | Inst::AllocaInit(_)
            | Inst::LifetimeEnd(_)
            | Inst::ParamRef { .. }
            | Inst::ParamPart { .. }
            | Inst::RetPart { .. }
            | Inst::AsmOut { .. }
            | Inst::AggParts { .. }
            | Inst::Phi { .. } => false,
        }
    };
    let fold_preserves_source = |shl_pc: ValueId, shr_pc: ValueId| -> bool {
        if block_of[shl_pc as usize] != block_of[shr_pc as usize] {
            return false;
        }
        let src_place = match func.insts.get(shl_pc as usize) {
            Some(inst) => match shift_shape(inst) {
                Some((_, src, _, _)) => places.get(src as usize).copied().unwrap_or(Place::None),
                None => return false,
            },
            None => return false,
        };
        for p in (shl_pc + 1)..shr_pc {
            let inst_p = &func.insts[p as usize];
            if !clobber_free(inst_p) {
                return false;
            }
            if produces_value(inst_p)
                && places.get(p as usize).copied().unwrap_or(Place::None) == src_place
            {
                return false;
            }
        }
        true
    };
    for (i, inst) in func.insts.iter().enumerate() {
        let Some((shr_op, shr_lhs, shr_k, shr_imm_v)) = shift_shape(inst) else {
            continue;
        };
        // An unread `Shr` is not emitted; the one reader the `Shl`'s count
        // then holds is another instruction.
        if shr_op != BinOp::Shr || !matches!(shr_k, 32 | 48 | 56) || use_counts[i] == 0 {
            continue;
        }
        let Some(shl_inst) = func.insts.get(shr_lhs as usize) else {
            continue;
        };
        let Some((shl_op, shl_src, shl_k, shl_imm_v)) = shift_shape(shl_inst) else {
            continue;
        };
        if shl_op != BinOp::Shl || shl_k != shr_k {
            continue;
        }
        if use_counts.get(shr_lhs as usize).copied().unwrap_or(0) != 1 {
            continue;
        }
        if !fold_preserves_source(shr_lhs, i as ValueId) {
            continue;
        }
        sxtw_source[i] = shl_src;
        sxtw_k[i] = shr_k;
        use_counts[shr_lhs as usize] = 0;
        if let Some(v) = shl_imm_v {
            let slot = &mut use_counts[v as usize];
            *slot = slot.saturating_sub(1);
        }
        if let Some(v) = shr_imm_v {
            let slot = &mut use_counts[v as usize];
            *slot = slot.saturating_sub(1);
        }
    }
    (sxtw_source, sxtw_k)
}

/// The single-use `y ^ -1` operands folded into `bic` / `orn` / `eon` (AArch64)
/// or `andn` (x86-64), as [`SelectionPlan::bit_not`]; a folded not's use count
/// drops to zero.
fn plan_bit_not(
    func: &FunctionSsa,
    target: Target,
    places: &[Place],
    use_counts: &mut [u32],
    tls: bool,
) -> BTreeMap<ValueId, (ValueId, ValueId)> {
    let is_x86 = target.is_x86_64();
    let mut bit_not = BTreeMap::new();
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            if use_counts[v as usize] == 0 {
                continue;
            }
            let Inst::Binop { op, lhs, rhs } = func.insts[v as usize] else {
                continue;
            };
            let eligible = if is_x86 {
                op == BinOp::And
            } else {
                matches!(op, BinOp::And | BinOp::Or | BinOp::Xor)
            };
            if !eligible || lhs == rhs {
                continue;
            }
            for (not_v, other) in [(rhs, lhs), (lhs, rhs)] {
                if !block.inst_range.contains(&not_v)
                    || not_v >= v
                    || use_counts[not_v as usize] != 1
                {
                    continue;
                }
                let Inst::BinopI {
                    op: BinOp::Xor,
                    lhs: y,
                    rhs_imm: -1,
                } = func.insts[not_v as usize]
                else {
                    continue;
                };
                let tp = places[y as usize];
                if is_x86 {
                    let Place::IntReg(r) = tp else {
                        continue;
                    };
                    if X86_SCRATCH_PAIR.contains(&r) {
                        continue;
                    }
                }
                if place_survives(
                    func, target, places, use_counts, not_v, v, NO_VALUE, tp, tls,
                ) {
                    use_counts[not_v as usize] = 0;
                    bit_not.insert(v, (other, y));
                    break;
                }
            }
        }
    }
    bit_not
}
