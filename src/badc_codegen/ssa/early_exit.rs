//! A return taken ahead of the frame: the entry block, or the loop header it
//! jumps into with its phis at their entry values, ends in a test with one
//! arm that only returns. Where both need no more than the argument
//! registers, the backends evaluate the test from them ahead of the prologue
//! and the returned value in a return placed after the body, the frame path
//! following the test. A return `__builtin_expect` predicts follows the test
//! instead, and the test branches to the frame path.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::mem2reg::predecessors;
use super::reg_alloc::incoming_reg;
use crate::badc_codegen::ArgPlacement;
use crate::badc_codegen::ir::{
    Arm, BinOp, BlockId, FunctionSsa, Inst, LoadKind, Terminator, ValueId, is_int_comparison_op,
};
use crate::badc_codegen::passes::constfold::mirror;
use crate::badc_codegen::passes::narrow::is_cmp32;

/// Expression nodes the test chain and the returned value may take together.
const MAX_NODES: usize = 16;
/// Maximum chained pure test blocks evaluated ahead of the prologue.
const MAX_CHAIN: usize = 3;

/// An integer value computed from the argument registers (and, on the early
/// return path, non-volatile loads from outside the frame).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShadowExpr {
    /// A parameter's argument register, converted to `kind` (C99 6.5.2.2p4).
    Param {
        reg: u8,
        kind: LoadKind,
    },
    Imm(i64),
    /// Address of a static or external data symbol (`Inst::ImmData`).
    ImmData {
        val: ValueId,
        offset: i64,
    },
    /// Single-use non-volatile integer load in the early-return block.
    Load {
        addr: Box<ShadowExpr>,
        disp: i32,
        kind: LoadKind,
        pc_rel: bool,
    },
    Neg(Box<ShadowExpr>),
    Extend {
        value: Box<ShadowExpr>,
        kind: LoadKind,
    },
    Binop {
        op: BinOp,
        lhs: Box<ShadowExpr>,
        rhs: Box<ShadowExpr>,
    },
}

impl ShadowExpr {
    fn reads_param(&self) -> bool {
        match self {
            ShadowExpr::Param { .. } => true,
            ShadowExpr::Imm(_) | ShadowExpr::ImmData { .. } => false,
            ShadowExpr::Extend { value, .. } | ShadowExpr::Neg(value) => value.reads_param(),
            ShadowExpr::Load { addr, .. } => addr.reads_param(),
            ShadowExpr::Binop { lhs, rhs, .. } => lhs.reads_param() || rhs.reads_param(),
        }
    }

    pub(crate) fn has_load(&self) -> bool {
        match self {
            ShadowExpr::Load { .. } => true,
            ShadowExpr::Param { .. } | ShadowExpr::Imm(_) | ShadowExpr::ImmData { .. } => false,
            ShadowExpr::Extend { value, .. } | ShadowExpr::Neg(value) => value.has_load(),
            ShadowExpr::Binop { lhs, rhs, .. } => lhs.has_load() || rhs.has_load(),
        }
    }
}

/// The condition the test block branches on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShadowTest {
    /// An integer comparison, in the 32-bit form where the emit issues one.
    Cmp {
        op: BinOp,
        lhs: ShadowExpr,
        rhs: ShadowExpr,
        narrow: bool,
    },
    /// A value's truth, over its low word where the emit tests that.
    Value { value: ShadowExpr, low_word: bool },
}

/// One step of an entry test chain evaluated ahead of the frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EarlyStep {
    pub test: ShadowTest,
    /// When `exit_when` holds: jump to the early return if `to_exit` is true,
    /// else jump directly past the remaining tests to the prologue.
    pub to_exit: bool,
    pub exit_when: bool,
}

/// The value returned by an early exit, in the integer or FP return register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShadowRet {
    Int(ShadowExpr),
    /// IEEE-754 bit pattern materialized directly into `xmm0` / `d0`.
    FpImm(u64),
    /// Incoming FP argument register moved into `xmm0` / `d0`.
    FpParam(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EarlyExit {
    /// The block whose terminator opens the test: the entry or the header it enters.
    pub test_block: BlockId,
    /// The arm that returns, and the one the frame path takes.
    pub exit_block: BlockId,
    pub frame_block: BlockId,
    /// Blocks that become unreachable once the entry jumps to `frame_block`
    /// (`exit_block` plus any intermediate chained test blocks).
    pub dead_blocks: Vec<BlockId>,
    /// Ordered entry tests evaluated ahead of the prologue.
    pub steps: Vec<EarlyStep>,
    /// The returned value; `None` for a `Return` naming none.
    pub ret: Option<ShadowRet>,
    /// `__builtin_expect` predicts the single-step return: it follows the
    /// test, and the frame path is the branch target.
    pub predicted: bool,
}

/// Instructions that neither trap nor touch memory, a register the frame
/// saves or the stack; skipping one on the early return changes nothing.
/// Under FENV_ACCESS a floating operation also sets the exception flags
/// the program may test (C17 7.6.1p2).
fn pure(func: &FunctionSsa, inst: &Inst) -> bool {
    let sets_flags = match *inst {
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } | Inst::VecBinop { op, .. } => {
            crate::badc_codegen::ir::is_fp_op(op)
        }
        Inst::Fma { .. } => true,
        _ => false,
    };
    if func.fenv_access && sets_flags {
        return false;
    }
    match inst {
        Inst::AllocaInit(slot) => *slot == 0,
        Inst::ParamRef { .. }
        | Inst::ParamPart { .. }
        | Inst::Imm(_)
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::BlockAddr(_)
        | Inst::Undef
        | Inst::Extend { .. }
        | Inst::Copy { .. }
        | Inst::NonZero(_)
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::Fma { .. }
        | Inst::Phi { .. }
        | Inst::LifetimeEnd(_)
        | Inst::ParentLocalAddr { .. }
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. }
        | Inst::SimdVal { .. }
        | Inst::VecBinop { .. }
        | Inst::VecInsert { .. }
        | Inst::VecSplat { .. }
        | Inst::VecConst { .. }
        | Inst::VecExtract { .. }
        | Inst::Select { .. } => true,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            !matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
        }
        Inst::ExceptionCode
        | Inst::LocalAddr(_)
        | Inst::TlsAddr(_)
        | Inst::Load { .. }
        | Inst::Store { .. }
        | Inst::LoadLocal { .. }
        | Inst::StoreLocal { .. }
        | Inst::LoadIndexed { .. }
        | Inst::StoreIndexed { .. }
        | Inst::SegLoad { .. }
        | Inst::SegStore { .. }
        | Inst::Udiv128 { .. }
        | Inst::FpCast { .. }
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
        | Inst::InlineAsm { .. }
        | Inst::RetPart { .. }
        | Inst::AsmOut { .. }
        | Inst::AggParts { .. } => false,
    }
}

/// The early return of `func`, with parameters in the registers `plan`
/// assigns them.
pub(crate) fn early_exit(func: &FunctionSsa, plan: &[ArgPlacement]) -> Option<EarlyExit> {
    if func.is_naked
        || func.is_variadic
        || func.indirect_result_slot != 0
        || func.ret_agg.is_some()
        || func.sve_pcs.is_some()
        || func.has_returns_twice_call
        || func.blocks.is_empty()
    {
        return None;
    }
    // An edge back into the entry would run its test again.
    let preds = predecessors(func);
    let entry = &func.blocks[0];
    if !preds[0].is_empty()
        || !entry
            .inst_range
            .clone()
            .all(|v| pure(func, &func.insts[v as usize]))
    {
        return None;
    }
    let term_arms = |b: BlockId| -> Option<(ValueId, bool, BlockId, BlockId)> {
        match func.blocks[b as usize].terminator {
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } if target != fall_through => Some((cond, true, target, fall_through)),
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } if target != fall_through => Some((cond, false, target, fall_through)),
            _ => None,
        }
    };
    let exit_load = |inst: &Inst| -> bool {
        matches!(
            inst,
            Inst::Load {
                kind,
                volatile: false,
                align: 0,
                ..
            } if int_kind(*kind)
        )
    };
    let is_exit_return = |x: BlockId| -> bool {
        let xb = &func.blocks[x as usize];
        matches!(xb.terminator, Terminator::Return(_))
            && xb
                .inst_range
                .clone()
                .all(|v| pure(func, &func.insts[v as usize]) || exit_load(&func.insts[v as usize]))
    };
    let is_pure_test_blk = |b: BlockId| -> bool {
        let blk = &func.blocks[b as usize];
        blk.inst_range.clone().all(|v| {
            !matches!(func.insts[v as usize], Inst::Phi { .. })
                && pure(func, &func.insts[v as usize])
        })
    };

    // Case 1: entry jumps unconditionally into a loop header whose single
    // test exits directly.
    if let Terminator::Jmp(h) = entry.terminator {
        if h == 0 {
            return None;
        }
        let block = &func.blocks[h as usize];
        let mut bind: BTreeMap<ValueId, ValueId> = BTreeMap::new();
        for v in block.inst_range.clone() {
            match &func.insts[v as usize] {
                Inst::Phi { incoming, .. } => {
                    let &(_, from_entry) = incoming.iter().find(|(p, _)| *p == 0)?;
                    bind.insert(v, from_entry);
                }
                inst if pure(func, inst) => {}
                _ => return None,
            }
        }
        let (cond, taken_on_zero, target, fall_through) = term_arms(h)?;
        let returns = |x: BlockId| x != h && preds[x as usize] == [h] && is_exit_return(x);
        let (exit, frame_block, exit_when) = if returns(target) {
            (target, fall_through, !taken_on_zero)
        } else if returns(fall_through) {
            (fall_through, target, taken_on_zero)
        } else {
            return None;
        };
        let mut cx = Cone {
            func,
            plan,
            bind: &bind,
            nodes: 0,
            load_block: None,
            used_loads: BTreeSet::new(),
        };
        let test = build_shadow_test(func, &mut cx, h, cond)?;
        let ret = build_shadow_ret(func, plan, &mut cx, &bind, exit)?;
        let exit_arm = if exit == target {
            Arm::Target
        } else {
            Arm::FallThrough
        };
        return Some(EarlyExit {
            test_block: h,
            exit_block: exit,
            frame_block,
            dead_blocks: alloc::vec![exit],
            steps: alloc::vec![EarlyStep {
                test,
                to_exit: true,
                exit_when,
            }],
            ret,
            predicted: func.predicted_arm(h) == Some(exit_arm),
        });
    }

    // Case 2: entry block 0 opens a 1..=MAX_CHAIN pure test chain (single test,
    // OR-chain `c0 || c1 || ...`, or AND-chain `c0 && c1 && ...`).
    let (cond0, tz0, tgt0, ft0) = term_arms(0)?;
    let bind = BTreeMap::new();
    let mut cx = Cone {
        func,
        plan,
        bind: &bind,
        nodes: 0,
        load_block: None,
        used_loads: BTreeSet::new(),
    };

    // Subcase 2a: OR-chain (including 1-step single test) where entry branches
    // directly to a returning block `exit` on one arm.
    let or_seed = if tgt0 != 0 && is_exit_return(tgt0) {
        Some((tgt0, ft0, !tz0, Arm::Target))
    } else if ft0 != 0 && is_exit_return(ft0) {
        Some((ft0, tgt0, tz0, Arm::FallThrough))
    } else {
        None
    };
    if let Some((exit, mut next_blk, exit_when0, exit_arm0)) = or_seed {
        let mut chain: Vec<BlockId> = alloc::vec![0];
        let mut raw_steps: Vec<(BlockId, ValueId, bool, bool)> =
            alloc::vec![(0, cond0, true, exit_when0)];
        while chain.len() < MAX_CHAIN
            && next_blk != 0
            && next_blk != exit
            && preds[next_blk as usize] == [*chain.last().unwrap()]
            && is_pure_test_blk(next_blk)
            && let Some((c, tz, t, f)) = term_arms(next_blk)
        {
            if t == exit {
                chain.push(next_blk);
                raw_steps.push((next_blk, c, true, !tz));
                next_blk = f;
            } else if f == exit {
                chain.push(next_blk);
                raw_steps.push((next_blk, c, true, tz));
                next_blk = t;
            } else {
                break;
            }
        }
        // `exit` must be reached only by blocks of this chain.
        if !preds[exit as usize].is_empty()
            && preds[exit as usize].iter().all(|p| chain.contains(p))
            && chain_locals_dead_outside(func, &chain, exit)
        {
            let mut steps = Vec::with_capacity(raw_steps.len());
            for (b, c, to_exit, ew) in raw_steps {
                steps.push(EarlyStep {
                    test: build_shadow_test(func, &mut cx, b, c)?,
                    to_exit,
                    exit_when: ew,
                });
            }
            let ret = build_shadow_ret(func, plan, &mut cx, &bind, exit)?;
            let predicted = steps.len() == 1 && func.predicted_arm(0) == Some(exit_arm0);
            let mut dead_blocks: Vec<BlockId> = chain[1..].to_vec();
            dead_blocks.push(exit);
            return Some(EarlyExit {
                test_block: 0,
                exit_block: exit,
                frame_block: next_blk,
                dead_blocks,
                steps,
                ret,
                predicted,
            });
        }
        return None;
    }

    // Subcase 2b: AND-chain (`if (c0 && c1 [&& c2]) return ret;`) where every
    // step except the last exits straight to a shared `frame_block` when false,
    // and the last step enters `exit_block` when true.
    for (frame_cand, first_next, to_frame_when0) in [(tgt0, ft0, !tz0), (ft0, tgt0, tz0)] {
        if first_next == 0 || frame_cand == 0 || preds[first_next as usize] != [0] {
            continue;
        }
        let mut chain: Vec<BlockId> = alloc::vec![0];
        let mut raw_steps: Vec<(BlockId, ValueId, bool, bool)> =
            alloc::vec![(0, cond0, false, to_frame_when0)];
        let mut cur = first_next;
        let mut found_exit = None;
        while chain.len() < MAX_CHAIN
            && cur != 0
            && cur != frame_cand
            && !chain.contains(&cur)
            && preds[cur as usize] == [*chain.last().unwrap()]
            && is_pure_test_blk(cur)
            && let Some((c, tz, t, f)) = term_arms(cur)
        {
            let (other, to_frame_when) = if t == frame_cand {
                (f, !tz)
            } else if f == frame_cand {
                (t, tz)
            } else {
                break;
            };
            chain.push(cur);
            if other != 0
                && !chain.contains(&other)
                && preds[other as usize] == [cur]
                && is_exit_return(other)
            {
                raw_steps.push((cur, c, true, !to_frame_when));
                found_exit = Some(other);
                break;
            }
            raw_steps.push((cur, c, false, to_frame_when));
            cur = other;
        }
        if let Some(exit) = found_exit
            && chain_locals_dead_outside(func, &chain, exit)
        {
            let mut steps = Vec::with_capacity(raw_steps.len());
            for (b, c, to_exit, ew) in raw_steps {
                steps.push(EarlyStep {
                    test: build_shadow_test(func, &mut cx, b, c)?,
                    to_exit,
                    exit_when: ew,
                });
            }
            let ret = build_shadow_ret(func, plan, &mut cx, &bind, exit)?;
            let mut dead_blocks: Vec<BlockId> = chain[1..].to_vec();
            dead_blocks.push(exit);
            return Some(EarlyExit {
                test_block: 0,
                exit_block: exit,
                frame_block: frame_cand,
                dead_blocks,
                steps,
                ret,
                predicted: false,
            });
        }
    }
    None
}

/// Verify that no instruction defined in intermediate chain blocks `chain[1..]`
/// (which will be skipped as dead once the entry jumps straight to
/// `frame_block`) is read by any block outside `chain U {exit}`.
fn chain_locals_dead_outside(func: &FunctionSsa, chain: &[BlockId], exit: BlockId) -> bool {
    if chain.len() <= 1 {
        return true;
    }
    let intermediate = &chain[1..];
    let in_intermediate = |v: ValueId| {
        intermediate
            .iter()
            .any(|&b| func.blocks[b as usize].inst_range.contains(&v))
    };
    for (b, blk) in func.blocks.iter().enumerate() {
        let bid = b as BlockId;
        if bid == exit || chain.contains(&bid) {
            continue;
        }
        let mut escapes = false;
        for v in blk.inst_range.clone() {
            func.insts[v as usize].for_each_operand(|o| {
                if in_intermediate(o) {
                    escapes = true;
                }
            });
        }
        blk.terminator.for_each_operand(|o| {
            if in_intermediate(o) {
                escapes = true;
            }
        });
        if escapes {
            return false;
        }
    }
    true
}

fn build_shadow_test(
    func: &FunctionSsa,
    cx: &mut Cone<'_>,
    block: BlockId,
    cond: ValueId,
) -> Option<ShadowTest> {
    let test = match func.insts.get(cond as usize)? {
        Inst::Binop { op, lhs, rhs } if is_int_comparison_op(*op) => ShadowTest::Cmp {
            op: *op,
            lhs: cx.expr(*lhs)?,
            rhs: cx.expr(*rhs)?,
            narrow: is_cmp32(&func.cmp32, cond),
        },
        Inst::BinopI { op, lhs, rhs_imm } if is_int_comparison_op(*op) => ShadowTest::Cmp {
            op: *op,
            lhs: cx.expr(*lhs)?,
            rhs: ShadowExpr::Imm(*rhs_imm),
            narrow: is_cmp32(&func.cmp32, cond),
        },
        _ => ShadowTest::Value {
            value: cx.expr(cond)?,
            low_word: func
                .low_word_tests
                .get(block as usize)
                .copied()
                .unwrap_or(false),
        },
    };
    // A test no parameter reaches is decided before the call: its early
    // return is taken always or never.
    Some(match test {
        ShadowTest::Cmp {
            op,
            lhs,
            rhs,
            narrow,
        } => {
            let (lhs, rhs) = (simplify(lhs), simplify(rhs));
            if !lhs.reads_param() && !rhs.reads_param() {
                return None;
            }
            if matches!(lhs, ShadowExpr::Imm(_)) {
                ShadowTest::Cmp {
                    op: mirror(op)?,
                    lhs: rhs,
                    rhs: lhs,
                    narrow,
                }
            } else {
                ShadowTest::Cmp {
                    op,
                    lhs,
                    rhs,
                    narrow,
                }
            }
        }
        ShadowTest::Value { value, low_word } => {
            let value = simplify(value);
            if !value.reads_param() {
                return None;
            }
            ShadowTest::Value { value, low_word }
        }
    })
}

fn build_shadow_ret(
    func: &FunctionSsa,
    plan: &[ArgPlacement],
    cx: &mut Cone<'_>,
    bind: &BTreeMap<ValueId, ValueId>,
    exit: BlockId,
) -> Option<Option<ShadowRet>> {
    let xb = &func.blocks[exit as usize];
    let Terminator::Return(r) = xb.terminator else {
        return None;
    };
    let all_pure = || {
        xb.inst_range
            .clone()
            .all(|v| pure(func, &func.insts[v as usize]))
    };
    let Some(mut r) = r else {
        return all_pure().then_some(None);
    };
    if func.ret_is_fp {
        if !all_pure() {
            return None;
        }
        for _ in 0..MAX_NODES {
            if let Some(&from_entry) = bind.get(&r) {
                r = from_entry;
                continue;
            }
            match func.insts.get(r as usize)? {
                Inst::Copy { value, .. } => r = *value,
                Inst::Imm(k) => return Some(Some(ShadowRet::FpImm(*k as u64))),
                inst @ Inst::ParamRef {
                    kind: kind @ (LoadKind::F32 | LoadKind::F64),
                    ..
                } if func.is_f32(r) == (*kind == LoadKind::F32) => {
                    return match incoming_reg(plan, inst)? {
                        (true, reg) => Some(Some(ShadowRet::FpParam(reg))),
                        (false, _) => None,
                    };
                }
                _ => return None,
            }
        }
        return None;
    }
    cx.load_block = Some(exit);
    let expr = simplify(cx.expr(r)?);
    cx.load_block = None;
    if xb
        .inst_range
        .clone()
        .any(|v| !pure(func, &func.insts[v as usize]) && !cx.used_loads.contains(&v))
    {
        return None;
    }
    // A return riding the low word reads no sign extension above it.
    let expr = match expr {
        ShadowExpr::Param {
            reg,
            kind: LoadKind::I32 | LoadKind::U32,
        } if func.ret_low_word => ShadowExpr::Param {
            reg,
            kind: LoadKind::I64,
        },
        ShadowExpr::Extend {
            value,
            kind: LoadKind::I32 | LoadKind::U32,
        } if func.ret_low_word => *value,
        e => e,
    };
    Some(Some(ShadowRet::Int(expr)))
}

/// The expression tree of a value, read through the header's entry bindings.
struct Cone<'a> {
    func: &'a FunctionSsa,
    plan: &'a [ArgPlacement],
    bind: &'a BTreeMap<ValueId, ValueId>,
    nodes: usize,
    load_block: Option<BlockId>,
    used_loads: BTreeSet<ValueId>,
}

impl Cone<'_> {
    fn expr(&mut self, v: ValueId) -> Option<ShadowExpr> {
        if let Some(&from_entry) = self.bind.get(&v) {
            return self.expr(from_entry);
        }
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return None;
        }
        let inst = self.func.insts.get(v as usize)?;
        Some(match inst {
            Inst::Copy {
                value,
                is_fp: false,
            } => return self.expr(*value),
            Inst::ParamRef { kind, .. } if int_kind(*kind) => {
                match incoming_reg(self.plan, inst)? {
                    (false, reg) => ShadowExpr::Param { reg, kind: *kind },
                    (true, _) => return None,
                }
            }
            Inst::Imm(k) => ShadowExpr::Imm(*k),
            Inst::ImmData(offset) => ShadowExpr::ImmData {
                val: v,
                offset: *offset,
            },
            Inst::Load {
                addr,
                disp,
                kind,
                volatile: false,
                align: 0,
                pc_rel,
            } if int_kind(*kind)
                && self
                    .load_block
                    .is_some_and(|b| self.func.blocks[b as usize].inst_range.contains(&v)) =>
            {
                if !self.used_loads.insert(v) {
                    return None;
                }
                ShadowExpr::Load {
                    addr: Box::new(self.expr(*addr)?),
                    disp: *disp,
                    kind: *kind,
                    pc_rel: *pc_rel,
                }
            }
            Inst::Neg(value) => ShadowExpr::Neg(Box::new(self.expr(*value)?)),
            Inst::Extend { value, kind, .. }
                if matches!(kind, LoadKind::I8 | LoadKind::I16 | LoadKind::I32) =>
            {
                ShadowExpr::Extend {
                    value: Box::new(self.expr(*value)?),
                    kind: *kind,
                }
            }
            Inst::BinopI { op, lhs, rhs_imm } if shadow_op(*op) => ShadowExpr::Binop {
                op: *op,
                lhs: Box::new(self.expr(*lhs)?),
                rhs: Box::new(ShadowExpr::Imm(*rhs_imm)),
            },
            Inst::Binop { op, lhs, rhs } if shadow_op(*op) => ShadowExpr::Binop {
                op: *op,
                lhs: Box::new(self.expr(*lhs)?),
                rhs: Box::new(self.expr(*rhs)?),
            },
            Inst::MulAdd {
                a,
                b,
                c,
                neg_product,
            } => {
                let prod = ShadowExpr::Binop {
                    op: BinOp::Mul,
                    lhs: Box::new(self.expr(*a)?),
                    rhs: Box::new(self.expr(*b)?),
                };
                if *neg_product {
                    ShadowExpr::Binop {
                        op: BinOp::Sub,
                        lhs: Box::new(self.expr(*c)?),
                        rhs: Box::new(prod),
                    }
                } else {
                    ShadowExpr::Binop {
                        op: BinOp::Add,
                        lhs: Box::new(prod),
                        rhs: Box::new(self.expr(*c)?),
                    }
                }
            }
            Inst::ShiftOp {
                op,
                lhs,
                rhs,
                shift,
                amount,
            } if shadow_op(*op) && shadow_op(*shift) => ShadowExpr::Binop {
                op: *op,
                lhs: Box::new(self.expr(*lhs)?),
                rhs: Box::new(ShadowExpr::Binop {
                    op: *shift,
                    lhs: Box::new(self.expr(*rhs)?),
                    rhs: Box::new(ShadowExpr::Imm(i64::from(*amount))),
                }),
            },
            Inst::BitField {
                value,
                lsb,
                width,
                signed,
            } => ShadowExpr::Binop {
                op: if *signed { BinOp::Shr } else { BinOp::Shru },
                lhs: Box::new(ShadowExpr::Binop {
                    op: BinOp::Shl,
                    lhs: Box::new(self.expr(*value)?),
                    rhs: Box::new(ShadowExpr::Imm(i64::from(64 - lsb - width))),
                }),
                rhs: Box::new(ShadowExpr::Imm(i64::from(64 - width))),
            },
            _ => return None,
        })
    }
}

fn int_kind(kind: LoadKind) -> bool {
    matches!(
        kind,
        LoadKind::I8
            | LoadKind::U8
            | LoadKind::I16
            | LoadKind::U16
            | LoadKind::I32
            | LoadKind::U32
            | LoadKind::I64
    )
}

/// The arithmetic the backends lower in the shadow evaluation.
fn shadow_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::And
            | BinOp::Or
            | BinOp::Xor
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::Shru
    )
}

/// The expression with each `lhs op rhs` whose operand is the identity folded.
fn simplify(e: ShadowExpr) -> ShadowExpr {
    match e {
        ShadowExpr::Binop { op, lhs, rhs } => {
            let (mut lhs, mut rhs) = (simplify(*lhs), simplify(*rhs));
            if matches!(
                op,
                BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor
            ) && matches!(lhs, ShadowExpr::Imm(_))
                && !matches!(rhs, ShadowExpr::Imm(_))
            {
                core::mem::swap(&mut lhs, &mut rhs);
            }
            match (op, &lhs, &rhs) {
                (BinOp::Add | BinOp::Or | BinOp::Xor, ShadowExpr::Imm(0), _) => rhs,
                (
                    BinOp::Add
                    | BinOp::Sub
                    | BinOp::Or
                    | BinOp::Xor
                    | BinOp::Shl
                    | BinOp::Shr
                    | BinOp::Shru,
                    _,
                    ShadowExpr::Imm(0),
                ) => lhs,
                (BinOp::Mul, _, ShadowExpr::Imm(1)) => lhs,
                _ => ShadowExpr::Binop {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
            }
        }
        ShadowExpr::Extend { value, kind } => ShadowExpr::Extend {
            value: Box::new(simplify(*value)),
            kind,
        },
        ShadowExpr::Neg(value) => ShadowExpr::Neg(Box::new(simplify(*value))),
        ShadowExpr::Load {
            addr,
            disp,
            kind,
            pc_rel,
        } => match simplify(*addr) {
            ShadowExpr::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } if let ShadowExpr::Imm(k) = *rhs
                && let Ok(k32) = i32::try_from(k)
                && let Some(total) = disp.checked_add(k32) =>
            {
                ShadowExpr::Load {
                    addr: lhs,
                    disp: total,
                    kind,
                    pc_rel,
                }
            }
            addr => ShadowExpr::Load {
                addr: Box::new(addr),
                disp,
                kind,
                pc_rel,
            },
        },
        other => other,
    }
}
