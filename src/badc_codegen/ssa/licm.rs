//! Hoisting loop-invariant materializations out of loop bodies.
//!
//! An operand-free instruction -- a file-scope object's address, a
//! function address, a TLS base, a wide integer constant, on AArch64 a
//! frame object's address or a floating constant -- yields a link-time,
//! compile-time or per-call constant, so a copy of it inside a loop
//! recomputes the same value every iteration. This pass places one copy
//! in a block outside the loop that dominates the body and points the
//! body's uses at it. No memory analysis is involved: the instructions
//! have no operands and read no memory, so invariance is a property of
//! the opcode rather than of the loop.
//!
//! A `BinopI` whose immediate the target builds into a register at the
//! site (an AArch64 reciprocal-multiply constant, an x86-64 immediate
//! wider than imm32) is the same materialization with the operand
//! folded in. Such a site is rewritten to the register form of the
//! binop over a hoisted `Inst::Imm`, which puts it on the path above --
//! one mechanism covers both shapes.
//!
//! Destination: the nearest dominator of the site that lies on no cycle
//! of the control flow graph. It dominates every site and every
//! predecessor an edge use of a site sits on, and runs once per entry
//! into the outermost cycle holding the site: a natural loop, whose
//! header's immediate dominator it is after `passes::split_crit_edges`,
//! or a cycle with several entries, such as a computed-goto dispatch.
//!
//! Placement is measured, not assumed: a hoist lengthens a live range
//! across the whole loop, so the function is allocated a second time
//! and the plan is kept only when the loop-weighted spill traffic plus
//! the prologue's save / restore pairs does not grow. A hoist that
//! takes a register the loop needed shows up there as extra traffic,
//! and one that buys its register out of the callee-saved bank as an
//! extra save; either restores the tape, so the pass cannot leave a
//! function worse than the un-hoisted baseline. The number of values
//! hoisted into one destination is also capped against the register
//! file, so one loop cannot force the whole plan out.
//!
//! A second phase moves loads. In a loop whose every write is a store
//! that cannot reach the loaded bytes -- no call, atomic, volatile access,
//! inline asm or other write of unknown extent ([`super::alias`]) -- a load
//! of an invariant address reads the same value every iteration. The copy
//! executes even when the loop runs no iteration, so only a load that
//! cannot fault moves: one of a frame slot, one of the unit's data image
//! within its bounds, or one inside a file-scope object for every value
//! its index takes there. It goes before the outermost such loop. The
//! copies before a loop are kept when the spill traffic they add to it
//! does not exceed the loads they remove from it less their own
//! executions, and a copy the allocation spills leaves the plan: its
//! reloads would stand where the loads stood, its store and slot added.
//! A load x86-64 folds into its reader's memory operand moves too: the
//! loop still issues it.
//!
//! A third phase moves integer arithmetic whose operands are all defined
//! outside a loop, or moved out of it, before the outermost such loop,
//! under the same measure. Only an instruction that cannot trap moves, as
//! the copy executes even when the loop runs no iteration; a comparison
//! stays with the branch or select that fuses it. One destination takes
//! no more copies than the register share, and a copy the allocation
//! spills whose store and reloads cost no less than the instructions it
//! removes leaves the plan, with every copy reading it, before the plan
//! is measured: its reloads would stand where the instructions stood, and
//! its slot would grow the frame.

use crate::hash::HashMap;
use alloc::vec;
use alloc::vec::Vec;

use super::super::ir::{
    BinOp, Block, BlockId, FpCastKind, FunctionSsa, Inst, LoadKind, NO_VALUE, StoreKind,
    Terminator, ValueId,
};
use super::FixedRegs;
use super::alias::{Access, Alias, CallSummaries, Effect};
use super::mem2reg::{Preds, SuccGraph, dominators};
use super::reg_alloc::{Allocation, Place};
use super::tape::{At, Insertion, Undo};
use crate::badc_codegen::passes::drop_redundant_extend::{
    compute_high_clear, compute_high_observed,
};
use crate::badc_codegen::passes::layout::{natural_loops, on_cycles, rpo_numbers};
use crate::badc_codegen::target::Target;

const NO_BLOCK: BlockId = BlockId::MAX;
/// Writes a loop may make for a load to still be checked against each.
const MAX_LOOP_WRITES: usize = 64;
/// `extern_*_refs` sentinel for an instruction with no bound symbol.
const NO_SYM: u32 = u32::MAX;

/// Identity of a materialization: two sites with the same key produce
/// the same value, so one hoisted copy serves both. The extern-symbol
/// binding is part of the key -- an `ImmData` bound to a cross-TU
/// symbol names that symbol's address, not a writer-layout offset --
/// and so is the `f32_values` flag of an `Imm`, which decides the width
/// an FP reader transfers the constant at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Key {
    Imm(i64, bool),
    Data(i64, u32),
    Code(usize, u32),
    ExtCode(i64),
    Tls(i64, u32),
    Local(i64),
}

impl Key {
    fn inst(self) -> Inst {
        match self {
            Key::Imm(k, _) => Inst::Imm(k),
            Key::Data(k, _) => Inst::ImmData(k),
            Key::Code(t, _) => Inst::ImmCode(t),
            Key::ExtCode(b) => Inst::ImmExtCode(b),
            Key::Tls(o, _) => Inst::TlsAddr(o),
            Key::Local(o) => Inst::LocalAddr(o),
        }
    }

    /// `f32_values` entry the copy inherits from the site.
    fn is_f32(self) -> bool {
        matches!(self, Key::Imm(_, true))
    }

    /// Bound symbol and the `FunctionSsa` table it rides, so the copy
    /// inherits the site's binding.
    fn binding(self) -> (u32, SymTable) {
        match self {
            Key::Data(_, s) => (s, SymTable::Data),
            Key::Code(_, s) => (s, SymTable::Code),
            Key::Tls(_, s) => (s, SymTable::Tls),
            _ => (NO_SYM, SymTable::None),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SymTable {
    None,
    Data,
    Code,
    Tls,
}

/// One materialization placed outside a loop, with the sites it serves.
#[derive(Clone)]
struct Hoist {
    key: Key,
    /// Tape index the copy goes ahead of; inside the destination block.
    at: ValueId,
    /// Loop-weighted instruction count the sites stop paying.
    profit: u64,
    /// Materializations whose uses move to the copy. Each is left in
    /// place with no reader, where the emit's dead-pure skip drops it.
    redirect: Vec<ValueId>,
    /// `BinopI` sites rewritten to the register form over the copy.
    unfold: Vec<ValueId>,
    /// No call in the loops the copy is live across, so it never takes a
    /// callee-saved register.
    call_free: bool,
    /// The copy is a constant every reader takes in an FP register.
    fp: bool,
}

/// The size from which each transformation takes one trial allocation, with
/// no retry of a smaller plan: a trial allocates the whole function, at a
/// cost that grows faster than the function.
const ONE_TRIAL: usize = 8000;

fn one_trial(func: &FunctionSsa) -> bool {
    func.insts.len() >= ONE_TRIAL
}

/// Native instructions the target spends materializing `k`. On x86-64 a
/// constant that takes the 10-byte `movabs` cannot fold into an ALU
/// immediate either, so it weighs above a single-word constant.
fn imm_cost(target: Target, k: i64) -> u32 {
    if target.is_aarch64() {
        crate::badc_codegen::aarch64::encode::imm64_insts(k as u64)
    } else if crate::badc_codegen::x86_64::encode::imm_needs_movabs(k) {
        2
    } else {
        1
    }
}

/// Native instructions the target spends materializing an address that
/// a relocation supplies: an `adrp` + `add` pair on AArch64, one
/// RIP-relative `lea` on x86-64.
fn addr_cost(target: Target) -> u32 {
    if target.is_aarch64() { 2 } else { 1 }
}

/// Whether the target builds a `BinopI` immediate into a register at
/// the site rather than into the instruction's own immediate field;
/// `high_dead` when no consumer reads the result above bit 31.
/// The copy a hoist places is an integer `Inst::Imm`, so a float op --
/// which has no immediate form to unfold on either target -- is not one.
pub(super) fn binop_imm_materializes(target: Target, op: BinOp, imm: i64, high_dead: bool) -> bool {
    if crate::badc_codegen::ir::is_fp_op(op) {
        return false;
    }
    if target.is_aarch64() {
        crate::badc_codegen::aarch64::emit::binop_imm_materializes(op, imm, high_dead)
    } else {
        crate::badc_codegen::x86_64::emit::binop_imm_materializes(op, imm, high_dead)
    }
}

/// Where a copy goes inside `b`: as late as the block allows, so the
/// hoisted value's range covers no more of the destination than it has
/// to. That is ahead of the last instruction, or ahead of the compare a
/// conditional terminator reads -- the emit may fuse that compare into
/// the branch, which no unrelated instruction may come between. `None`
/// when the position that leaves is a phi or a register read, neither
/// of which a copy may precede: a phi belongs to the block's leading run,
/// a `ParamRef`, a `ParamPart` or a `RetPart` reads an argument or result
/// register live until it, and an `AsmOut` its statement's output register.
pub(super) fn insert_point(func: &FunctionSsa, b: BlockId) -> Option<ValueId> {
    let range = func.blocks[b as usize].inst_range.clone();
    if range.is_empty() {
        return None;
    }
    let mut at = range.end - 1;
    let mut cond = NO_VALUE;
    func.blocks[b as usize]
        .terminator
        .for_each_operand(|v| cond = v);
    if range.contains(&cond) {
        at = at.min(cond);
    }
    may_precede(func, b, at).then_some(at)
}

/// Whether a copy may go ahead of `at` in block `b`, by the rules of
/// [`insert_point`].
fn may_precede(func: &FunctionSsa, b: BlockId, at: ValueId) -> bool {
    !(at..func.blocks[b as usize].inst_range.end).any(|i| {
        matches!(
            func.insts[i as usize],
            Inst::Phi { .. }
                | Inst::ParamRef { .. }
                | Inst::ParamPart { .. }
                | Inst::RetPart { .. }
                | Inst::AsmOut { .. }
        )
    })
}

/// Shared CFG, dominator, natural-loop, and hoist-destination tables for one
/// function while its block graph is unchanged across the LICM phases.
struct CfgInfo {
    graph: alloc::sync::Arc<SuccGraph>,
    idom: alloc::sync::Arc<Vec<BlockId>>,
    preds: Preds,
    loops: Vec<crate::badc_codegen::passes::layout::NaturalLoop>,
    nests: Vec<Vec<usize>>,
    dest: Vec<BlockId>,
}

impl CfgInfo {
    fn build(func: &FunctionSsa, cyclic: &[bool]) -> Self {
        let graph = SuccGraph::current(func);
        let idom = dominators(func);
        let preds = graph.preds();
        let rpo = rpo_numbers(func);
        let loops = natural_loops(func, &idom, &preds, &rpo);
        let nests = loop_nests(&loops, func.blocks.len());
        let dest = destinations_from(func, cyclic, &idom);
        CfgInfo {
            graph,
            idom,
            preds,
            loops,
            nests,
            dest,
        }
    }
}

fn destinations_from(func: &FunctionSsa, cyclic: &[bool], idom: &[BlockId]) -> Vec<BlockId> {
    let mut dest = vec![NO_BLOCK; func.blocks.len()];
    for (b, slot) in dest.iter_mut().enumerate() {
        let mut t = b as BlockId;
        while cyclic[t as usize] {
            let up = idom[t as usize];
            if up == NO_BLOCK || up == t {
                break;
            }
            t = up;
        }
        if t != b as BlockId && !cyclic[t as usize] {
            *slot = t;
        }
    }
    debug_assert!(
        dest.iter()
            .enumerate()
            .all(|(b, &d)| d == NO_BLOCK || dominates(idom, d, b as BlockId)),
        "hoist destination does not dominate the site"
    );
    dest
}

/// Destination block per block: where a materialization in it hoists
/// to, or [`NO_BLOCK`] when it is on no cycle or no destination exists.
#[cfg(test)]
fn destinations(func: &FunctionSsa) -> Vec<BlockId> {
    let n = func.blocks.len();
    if n < 2 {
        return vec![NO_BLOCK; n];
    }
    let cyclic = on_cycles(func);
    if !cyclic.contains(&true) {
        return vec![NO_BLOCK; n];
    }
    let idom = dominators(func);
    destinations_from(func, &cyclic, &idom)
}

/// Whether `a` dominates `b`, by walking `b` up the dominator tree.
/// The placement rests on this and nothing downstream would catch a
/// destination that misses it, so the plan checks it in debug builds.
fn dominates(idom: &[BlockId], a: BlockId, b: BlockId) -> bool {
    let mut t = b;
    for _ in 0..=idom.len() {
        if t == a {
            return true;
        }
        let up = idom[t as usize];
        if up == NO_BLOCK || up == t {
            return false;
        }
        t = up;
    }
    false
}

/// Symbol bound to each instruction in one of the extern-ref tables.
pub(super) fn sym_of(refs: &[(u32, u32)]) -> HashMap<u32, u32> {
    refs.iter().copied().collect()
}

/// The block weights the plans of one function share, computed when the
/// first asks. They read the blocks, their branches and their predicted
/// arms, which hoisting leaves as they are.
type Weights = core::cell::OnceCell<Vec<u64>>;

fn weights_of<'w>(func: &FunctionSsa, weights: &'w Weights) -> &'w [u64] {
    weights.get_or_init(|| super::reg_alloc::block_weights(func))
}

/// Materializations worth hoisting, one entry per destination and key.
#[cfg(test)]
fn plan(func: &FunctionSsa, target: Target, fixed: FixedRegs, weights: &Weights) -> Vec<Hoist> {
    let dest = destinations(func);
    plan_of(func, target, fixed, false, &dest, weights)
}

/// Materializations worth hoisting, one entry per destination and key:
/// with `frame`, only the following, and otherwise all others: on AArch64
/// a frame address, which takes an instruction at each site where x86-64
/// folds it into the address that reads it, and a one-instruction constant
/// the allocation places in the FP file.
fn plan_of(
    func: &FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    frame: bool,
    dest: &[BlockId],
    weights: &Weights,
) -> Vec<Hoist> {
    // A longjmp restores the callee-saved registers and the stack
    // pointer only, so a value the allocator leaves in a caller-saved
    // register does not survive the second return from a setjmp
    // (C99 7.13.2.1p3 requires an unchanged automatic object to). The
    // allocator does not model that edge, so a range this pass would
    // lengthen across one stays where the walker put it.
    if func.has_returns_twice_call {
        return Vec::new();
    }
    if dest.iter().all(|&d| d == NO_BLOCK) {
        return Vec::new();
    }
    let weights = weights_of(func, weights);
    let uses = super::operands::compute_use_counts(func);
    let fp_imm =
        super::reg_alloc::fp_constants(func, target, &super::operands::operands_read(func, &uses));
    let fp_literal = if !frame && target.is_x86_64() {
        super::reg_alloc::fp_literal_operands(func, &uses)
    } else {
        alloc::collections::BTreeSet::new()
    };
    let mut mul_add_imm = vec![false; func.insts.len()];
    if !frame && target.is_aarch64() {
        for inst in &func.insts {
            if let Inst::MulAdd { a, b, .. } = *inst {
                for op in [a, b] {
                    if let Some(Inst::Imm(_)) = func.insts.get(op as usize) {
                        mul_add_imm[op as usize] = true;
                    }
                }
            }
        }
    }
    let data_sym = sym_of(&func.extern_imm_data_refs);
    let code_sym = sym_of(&func.extern_imm_code_refs);
    let tls_sym = sym_of(&func.extern_tls_refs);
    let mut high: Option<Vec<bool>> = None;
    let mut clear: Option<Vec<bool>> = None;
    let mut materializes = |v: ValueId, op: BinOp, imm: i64| {
        if super::emit_common::tests_decrement(func, v) {
            return false;
        }
        let imm = if target.is_aarch64() {
            let word = crate::badc_codegen::passes::narrow::is_cmp32(&func.cmp32, v);
            crate::badc_codegen::aarch64::emit::cmp_imm_value(imm, word)
        } else {
            imm
        };
        if !binop_imm_materializes(target, op, imm, false) {
            return false;
        }
        if binop_imm_materializes(target, op, imm, true) {
            return true;
        }
        let observed = high.get_or_insert_with(|| compute_high_observed(func))[v as usize];
        let operand_clear = target.is_aarch64()
            && (imm as u64) >> 32 == 0
            && match func.insts[v as usize] {
                Inst::BinopI { lhs, .. } => clear
                    .get_or_insert_with(|| compute_high_clear(func))
                    .get(lhs as usize)
                    .copied()
                    .unwrap_or(false),
                _ => false,
            };
        observed && !operand_clear
    };
    let mut at_of: Vec<Option<ValueId>> = vec![None; func.blocks.len()];
    let tls_call = super::reg_alloc::tls_addr_is_call(target, func);
    let mut calls = vec![false; func.blocks.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        if dest[b] != NO_BLOCK
            && (block.inst_range.clone())
                .any(|v| super::reg_alloc::is_call_site(&func.insts[v as usize], tls_call))
        {
            calls[dest[b] as usize] = true;
        }
    }
    let mut out: Vec<Hoist> = Vec::new();
    let mut slot_of: HashMap<(BlockId, Key), usize> = HashMap::default();
    for (b, block) in func.blocks.iter().enumerate() {
        let to = dest[b];
        if to == NO_BLOCK {
            continue;
        }
        let at = match at_of[to as usize] {
            Some(at) => Some(at),
            None => {
                let p = insert_point(func, to);
                at_of[to as usize] = p;
                p
            }
        };
        let Some(at) = at else { continue };
        let wb = weights[b];
        for v in block.inst_range.clone() {
            if uses.get(v as usize).copied().unwrap_or(0) == 0 {
                continue;
            }
            let sym = |m: &HashMap<u32, u32>| m.get(&v).copied().unwrap_or(NO_SYM);
            let f32 = || func.is_f32(v);
            let (key, cost, unfold) = match func.insts[v as usize] {
                Inst::LocalAddr(o) if frame => (Key::Local(o), 1, false),
                Inst::Imm(k) if frame && fp_imm.get(v as usize).copied().unwrap_or(false) => {
                    (Key::Imm(k, f32()), imm_cost(target, k), false)
                }
                _ if frame => continue,
                Inst::ImmData(k) => (Key::Data(k, sym(&data_sym)), addr_cost(target), false),
                Inst::ImmCode(t) => (Key::Code(t, sym(&code_sym)), addr_cost(target), false),
                Inst::ImmExtCode(import) => (Key::ExtCode(import), addr_cost(target), false),
                Inst::TlsAddr(o) => (Key::Tls(o, sym(&tls_sym)), addr_cost(target), false),
                // An x86-64 floating constant other than +0.0 is a load from
                // its RIP-relative literal at each site where a reader holds
                // it in a register; one every reader takes as its memory
                // operand costs no instruction of its own.
                Inst::Imm(k) if target.is_x86_64() && fp_imm.get(v as usize) == Some(&true) => {
                    if k == 0 || fp_literal.contains(&v) {
                        continue;
                    }
                    (Key::Imm(k, f32()), 1, false)
                }
                // An unsigned word above INT32_MAX needs a `mov` at each x86-64 reader.
                Inst::Imm(k)
                    if target.is_x86_64()
                        && k > i32::MAX as i64
                        && u32::try_from(k).is_ok()
                        && uses[v as usize] >= 2 =>
                {
                    (Key::Imm(k, f32()), 1, false)
                }
                // A one-instruction integer constant costs no more at the
                // site than the register it would occupy across the loop,
                // except a `MulAdd` multiplier contracted from `BinopI(Mul)`.
                Inst::Imm(k) if imm_cost(target, k) > 1 || mul_add_imm[v as usize] => {
                    (Key::Imm(k, f32()), imm_cost(target, k), false)
                }
                Inst::BinopI { op, rhs_imm, .. } if materializes(v, op, rhs_imm) => {
                    (Key::Imm(rhs_imm, false), imm_cost(target, rhs_imm), true)
                }
                _ => continue,
            };
            let fp = matches!(key, Key::Imm(..)) && fp_imm.get(v as usize) == Some(&true);
            let slot = *slot_of.entry((to, key)).or_insert_with(|| {
                out.push(Hoist {
                    key,
                    at,
                    profit: 0,
                    redirect: Vec::new(),
                    unfold: Vec::new(),
                    call_free: !calls[to as usize],
                    fp,
                });
                out.len() - 1
            });
            out[slot].fp &= fp;
            out[slot].profit = out[slot]
                .profit
                .saturating_add(wb.saturating_mul(cost as u64));
            if unfold {
                out[slot].unfold.push(v);
            } else {
                out[slot].redirect.push(v);
            }
        }
    }
    // A site of the same value in the destination itself, up to the
    // insertion point, would set it twice: the copy goes ahead of the
    // first such site and serves it too, unless a call lies between, which
    // the copy's range would then cross.
    let block_of = block_of(func);
    for h in &mut out {
        let to = block_of[h.at as usize];
        let first = (func.blocks[to as usize].inst_range.start..=h.at).find(|&v| {
            uses.get(v as usize).copied().unwrap_or(0) != 0
                && plain_key(func, v, &data_sym, &code_sym, &tls_sym) == Some(h.key)
        });
        let call_free = |v: ValueId| {
            !(v..h.at).any(|i| super::reg_alloc::is_call_site(&func.insts[i as usize], tls_call))
        };
        if let Some(v) = first.filter(|&v| may_precede(func, to, v) && call_free(v)) {
            h.at = v;
            h.redirect.push(v);
        }
    }
    cap_per_destination(func, target, fixed, out)
}

/// The key of a materialization at `v` that sets its value alone, not
/// folded into a binop.
fn plain_key(
    func: &FunctionSsa,
    v: ValueId,
    data_sym: &HashMap<u32, u32>,
    code_sym: &HashMap<u32, u32>,
    tls_sym: &HashMap<u32, u32>,
) -> Option<Key> {
    let sym = |m: &HashMap<u32, u32>| m.get(&v).copied().unwrap_or(NO_SYM);
    Some(match func.insts[v as usize] {
        Inst::ImmData(k) => Key::Data(k, sym(data_sym)),
        Inst::ImmCode(t) => Key::Code(t, sym(code_sym)),
        Inst::ImmExtCode(import) => Key::ExtCode(import),
        Inst::TlsAddr(o) => Key::Tls(o, sym(tls_sym)),
        Inst::Imm(k) => Key::Imm(k, func.is_f32(v)),
        _ => return None,
    })
}

/// Keep the most profitable hoists per destination, bounded by a share
/// of each register bank. Every hoist adds a value live across the whole
/// loop; past that bound the allocation retry would reject the plan
/// wholesale and the profitable entries would go with it.
fn cap_per_destination(
    func: &FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    mut hoists: Vec<Hoist>,
) -> Vec<Hoist> {
    let fp_regs = super::reg_alloc::bank_capacity(target, fixed).total[1] as usize;
    let caps = [register_share(target, fixed), (fp_regs / 2).max(1)];
    // Destination block per hoist, read back off the insertion point.
    let block_of = block_of(func);
    hoists.sort_by(|a, b| {
        b.profit
            .cmp(&a.profit)
            .then((a.at, a.key).cmp(&(b.at, b.key)))
    });
    let mut taken: HashMap<(BlockId, bool), usize> = HashMap::default();
    hoists.retain(|h| {
        let slot = taken.entry((block_of[h.at as usize], h.fp)).or_insert(0);
        if *slot >= caps[usize::from(h.fp)] {
            return false;
        }
        *slot += 1;
        true
    });
    hoists.sort_by_key(|h| (h.at, h.key));
    hoists
}

/// How many copies one destination takes: half the register file.
fn register_share(target: Target, fixed: FixedRegs) -> usize {
    (super::reg_alloc::usable_gpr_count(target, fixed) / 2).max(1)
}

/// The block holding each instruction.
pub(crate) fn block_of(func: &FunctionSsa) -> Vec<BlockId> {
    let mut block_of = vec![NO_BLOCK; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            block_of[v as usize] = b as BlockId;
        }
    }
    block_of
}

/// A load placed before the loops that re-read it, with its sites.
#[derive(Clone)]
struct LoadHoist {
    /// Where the copy goes in the destination block.
    at: At,
    inst: Inst,
    /// The data offset of an address defined inside the loop, which a
    /// copy of its own `ImmData` gives the moved load.
    remat: Option<i64>,
    is_f32: bool,
    /// Loop-weighted loads the sites stop issuing, less the copy's.
    profit: u64,
    redirect: Vec<ValueId>,
    /// The header of the loop the copy goes before.
    header: BlockId,
}

/// Loads worth placing before the loops that hold them: a non-volatile
/// `LoadLocal`, a `Load` of an address an unbound `ImmData` gives within
/// `data_len`, the unit's data image, or a `Load` whose bytes lie in one of
/// `objects` for every value its address takes before the loop. The
/// destination precedes the outermost loop of the site's nest that defines
/// no part of the address and whose writes are all known and none reaches
/// the loaded bytes ([`Alias`]), and the copy reads where the loop's reads
/// would: past the destination's last write, with no write on a way from
/// there into the loop that does not run the copy again.
fn non_trapping_prefix_inst(func: &FunctionSsa, v: ValueId) -> bool {
    match func.insts[v as usize] {
        Inst::Phi { .. }
        | Inst::Imm(_)
        | Inst::Undef
        | Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::BlockAddr(_)
        | Inst::LocalAddr(_)
        | Inst::TlsAddr(_)
        | Inst::Copy { .. }
        | Inst::Extend { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. }
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::Select { .. }
        | Inst::FpCast { .. }
        | Inst::LoadLocal {
            volatile: false, ..
        }
        | Inst::ParamRef { .. }
        | Inst::ParamPart { .. }
        | Inst::RetPart { .. } => true,
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            !matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
                && (!func.fenv_access || !crate::badc_codegen::ir::is_fp_arith_op(op))
        }
        _ => false,
    }
}

/// True when hoisting `v` (an invariant pointer `Inst::Load` in block `b` of
/// natural loop `lp`) into `dest` at `pos` cannot introduce a fault that did
/// not already occur on entry to `lp`.
fn fault_safe_ptr_load(
    func: &FunctionSsa,
    lp: &crate::badc_codegen::passes::layout::NaturalLoop,
    dest: BlockId,
    pos: ValueId,
    b: BlockId,
    v: ValueId,
) -> bool {
    let Inst::Load {
        addr,
        disp,
        kind,
        volatile: false,
        pc_rel,
        ..
    } = func.insts[v as usize]
    else {
        return false;
    };
    let dest_range = func.blocks[dest as usize].inst_range.clone();
    // 1. Non-speculative: `dest` unconditionally jumps to `lp.header`, no
    // instruction after `pos` in `dest` can trap, and `v` executes in
    // `lp.header` before any trapping or side-effecting instruction.
    if b == lp.header
        && matches!(func.blocks[dest as usize].terminator, Terminator::Jmp(t) if t == lp.header)
        && (pos..dest_range.end).all(|u| non_trapping_prefix_inst(func, u))
        && (func.blocks[b as usize].inst_range.start..v).all(|u| non_trapping_prefix_inst(func, u))
    {
        return true;
    }
    // 2. Already dereferenced at the same `(addr, disp)` in `dest` before `pos`
    // with no intervening call or inline asm that could unmap/free it.
    let width = kind.bytes();
    for u in (dest_range.start..pos.min(dest_range.end)).rev() {
        match func.insts[u as usize] {
            Inst::Call { .. }
            | Inst::CallExt { .. }
            | Inst::CallIndirect { .. }
            | Inst::InlineAsm { .. } => break,
            Inst::Load {
                addr: a2,
                disp: d2,
                kind: k2,
                volatile: false,
                pc_rel: p2,
                ..
            } if a2 == addr && d2 == disp && p2 == pc_rel && k2.bytes() >= width => {
                return true;
            }
            Inst::Store {
                addr: a2,
                disp: d2,
                kind: k2,
                volatile: false,
                pc_rel: p2,
                ..
            } if a2 == addr && d2 == disp && p2 == pc_rel && k2.bytes() >= width => {
                return true;
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
fn plan_loads(
    func: &FunctionSsa,
    data_len: usize,
    objects: &[(i64, i64)],
    weights: &Weights,
) -> Vec<LoadHoist> {
    if func.has_returns_twice_call || func.blocks.len() < 2 {
        return Vec::new();
    }
    let cyclic = on_cycles(func);
    if !cyclic.contains(&true) {
        return Vec::new();
    }
    let cfg = CfgInfo::build(func, &cyclic);
    plan_loads_with(
        func,
        data_len,
        objects,
        &CallSummaries::empty(),
        &cfg,
        weights,
    )
}

fn plan_loads_with(
    func: &FunctionSsa,
    data_len: usize,
    objects: &[(i64, i64)],
    summaries: &CallSummaries,
    cfg: &CfgInfo,
    weights: &Weights,
) -> Vec<LoadHoist> {
    if func.has_returns_twice_call || cfg.loops.is_empty() {
        return Vec::new();
    }
    let succ = &cfg.graph;
    let idom = &cfg.idom;
    let preds = &cfg.preds;
    let loops = &cfg.loops;
    let mut block_of = vec![NO_BLOCK; func.insts.len()];
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            block_of[v as usize] = b as BlockId;
        }
    }
    let mut alias = Alias::with_summaries(func, objects, summaries);
    // Per loop, the writes/calls its body makes, or `None` when one is unknown
    // or there are more than a load is checked against.
    let writes: Vec<Option<Vec<Effect>>> = (loops.iter())
        .map(|l| {
            let mut out = Vec::new();
            for &b in &l.body {
                for v in func.blocks[b as usize].inst_range.clone() {
                    match alias.effect(func, v, b) {
                        Effect::None => {}
                        eff @ (Effect::Write(_) | Effect::Call(..)) => out.push(eff),
                        Effect::Unknown => return None,
                    }
                }
            }
            (out.len() <= MAX_LOOP_WRITES).then_some(out)
        })
        .collect();
    let bound = sym_of(&func.extern_imm_data_refs);
    let weights = weights_of(func, weights);
    let uses = super::operands::compute_use_counts(func);
    let block_writes = |b: BlockId| {
        (func.blocks[b as usize].inst_range.clone())
            .any(|v| !matches!(alias.effect(func, v, b), Effect::None))
    };
    // Per loop, where a copy before it goes, or `None` when a write reaches
    // the loop past every place in its destination.
    let entries: Vec<Option<At>> = (loops.iter())
        .map(|l| {
            let dest = idom[l.header as usize];
            if dest == NO_BLOCK || dest == l.header {
                return None;
            }
            let at = insert_point(func, dest)?;
            let range = func.blocks[dest as usize].inst_range.clone();
            let at = match (at..range.end)
                .rev()
                .find(|&v| !matches!(alias.effect(func, v, dest), Effect::None))
            {
                // Nothing goes behind a call that a panic can leave.
                Some(w) if w + 1 == range.end => match func.blocks[dest as usize].terminator {
                    Terminator::Invoke { .. } => return None,
                    _ => At::After(w),
                },
                Some(w) => At::Before(w + 1),
                None => At::Before(at),
            };
            // The loop's own writes are each checked against the load.
            let between = blocks_between(succ, preds, dest, l.header);
            (!between
                .into_iter()
                .any(|b| !l.contains(b) && block_writes(b)))
            .then_some(at)
        })
        .collect();
    let mut out: Vec<LoadHoist> = Vec::new();
    let nests = &cfg.nests;
    for (b, block) in func.blocks.iter().enumerate() {
        let b = b as BlockId;
        let nest = &nests[b as usize];
        if nest.is_empty() {
            continue;
        }
        for v in block.inst_range.clone() {
            if uses.get(v as usize).copied().unwrap_or(0) == 0 {
                continue;
            }
            // The data offset a `Load`'s address names, a constant, so the
            // address is invariant wherever it is defined; or the values the
            // address is formed of, invariant in a loop they are defined
            // outside of.
            let (data, addr) = match func.insts[v as usize] {
                Inst::LoadLocal {
                    volatile: false, ..
                } => (None, None),
                Inst::LoadIndexed { base, index, .. } => (None, Some([base, index])),
                Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    ..
                } => match func.insts[addr as usize] {
                    Inst::ImmData(k)
                        if !bound.contains_key(&addr)
                            && k.checked_add(disp as i64).is_some_and(|a| {
                                a >= 0 && a as u64 + kind.bytes() as u64 <= data_len as u64
                            }) =>
                    {
                        (Some((addr, k)), None)
                    }
                    _ => (None, Some([addr, addr])),
                },
                _ => continue,
            };
            let Some(access) = alias.access(func, v, b) else {
                continue;
            };
            // The outermost loop the address is invariant in and no write
            // of which reaches the bytes; an address value must also keep
            // the copy inside its object or be non-speculative/pre-dereferenced.
            let Some(&l) = nest.iter().find(|&&l| {
                let dest = idom[loops[l].header as usize];
                let Some(ws) = writes[l].as_ref().filter(|_| dest != NO_BLOCK) else {
                    return false;
                };
                let Some(at) = entries[l] else {
                    return false;
                };
                let pos = match at {
                    At::Before(p) => p,
                    _ => func.blocks[dest as usize].inst_range.end,
                };
                let access = access.clone().at(dest);
                if let Some(ops) = addr {
                    if ops.iter().any(|&a| {
                        loops[l].contains(block_of[a as usize])
                            || (block_of[a as usize] == dest && a >= pos)
                    }) {
                        return false;
                    }
                    if !alias.in_object(func, &access)
                        && !fault_safe_ptr_load(func, &loops[l], dest, pos, b, v)
                    {
                        return false;
                    }
                }
                ws.iter().all(|w| alias.effect_disjoint(func, &access, w))
            }) else {
                continue;
            };
            let Some(at) = entries[l] else {
                continue;
            };
            let dest = idom[loops[l].header as usize];
            let pos = match at {
                At::Before(p) => p,
                _ => func.blocks[dest as usize].inst_range.end,
            };
            // The address is reused where it precedes the copy outside the
            // loop, and rematerialized beside the copy otherwise.
            let remat = data.and_then(|(a, k)| {
                let b = block_of[a as usize];
                (loops[l].contains(b) || (b == dest && a >= pos)).then_some(k)
            });
            let inst = func.insts[v as usize].clone();
            let key = (load_key(&inst), remat);
            // The sites' executions the copy saves, less its own.
            match (out.iter_mut()).find(|h| h.at == at && (load_key(&h.inst), h.remat) == key) {
                Some(h) => {
                    h.profit = h.profit.saturating_add(weights[b as usize]);
                    h.redirect.push(v);
                }
                None => out.push(LoadHoist {
                    at,
                    remat,
                    is_f32: func.is_f32(v),
                    inst,
                    profit: weights[b as usize].saturating_sub(weights[dest as usize]),
                    redirect: alloc::vec![v],
                    header: loops[l].header,
                }),
            }
        }
    }
    out.retain(|h| h.profit > 0);
    out.sort_by_key(|h| h.at.order(&func.blocks));
    out
}

/// The loops holding each block, outermost first, from one walk of the
/// loops' bodies.
fn loop_nests(
    loops: &[crate::badc_codegen::passes::layout::NaturalLoop],
    nblocks: usize,
) -> Vec<Vec<usize>> {
    let mut nests: Vec<Vec<usize>> = vec![Vec::new(); nblocks];
    for (l, lp) in loops.iter().enumerate() {
        for &b in &lp.body {
            nests[b as usize].push(l);
        }
    }
    for nest in &mut nests {
        nest.sort_by_key(|&l| core::cmp::Reverse(loops[l].body.len()));
    }
    nests
}

/// The blocks on a way from the end of `dest` into `header` that does not
/// pass `dest` again: reached from its successors and reaching `header`,
/// neither walk entering `dest`. A block on such a way reaches `header`
/// itself, so the walk back from `header` bounds the walk ahead, which
/// then stays in the loop's region and not the rest of the function.
fn blocks_between(
    succ: &super::mem2reg::SuccGraph,
    preds: &Preds,
    dest: BlockId,
    header: BlockId,
) -> Vec<BlockId> {
    let mut behind: crate::hash::HashSet<BlockId> = crate::hash::HashSet::default();
    let mut work: Vec<BlockId> = Vec::new();
    if header != dest {
        work.push(header);
    }
    while let Some(b) = work.pop() {
        if behind.insert(b) {
            work.extend(preds[b as usize].iter().copied().filter(|&p| p != dest));
        }
    }
    let mut between: Vec<BlockId> = Vec::new();
    let mut seen: crate::hash::HashSet<BlockId> = crate::hash::HashSet::default();
    let within = |b: &BlockId| *b != dest && behind.contains(b);
    work.extend(succ.of(dest).iter().copied().filter(within));
    while let Some(b) = work.pop() {
        if seen.insert(b) {
            between.push(b);
            work.extend(succ.of(b).iter().copied().filter(within));
        }
    }
    #[cfg(test)]
    super::thread_state::count(|w| w.licm_between_visits += (behind.len() + seen.len()) as u64);
    between.sort_unstable();
    between
}

/// Identity of a load: two with the same key read the same bytes the
/// same way, so one copy serves both.
fn load_key(inst: &Inst) -> Option<(i64, ValueId, ValueId, i32, LoadKind, u8, bool)> {
    match *inst {
        Inst::LoadLocal {
            off, disp, kind, ..
        } => Some((off, NO_VALUE, NO_VALUE, disp, kind, 0, false)),
        Inst::Load {
            addr,
            disp,
            kind,
            align,
            pc_rel,
            ..
        } => Some((0, addr, NO_VALUE, disp, kind, align, pc_rel)),
        Inst::LoadIndexed {
            base,
            index,
            index_ext,
            scale,
            disp,
            kind,
            abs_base,
        } => {
            let how = scale as i64 | (index_ext as i64) << 8 | (abs_base as i64) << 16;
            Some((how, base, index, disp, kind, 0, false))
        }
        _ => None,
    }
}

/// A pure instruction moved before the loops that hold it.
struct PureHoist {
    /// Tape index the copy goes ahead of; inside the destination block.
    at: ValueId,
    /// The sites computing the same value there; the first is copied.
    sites: Vec<ValueId>,
    /// Loop-weighted instructions the site stops issuing, less the copy's.
    profit: u64,
}

/// Arithmetic whose value depends on its operands alone and which does not
/// trap: integer arithmetic -- division by a register can trap, by a
/// constant only `MIN / -1`, which a divisor other than 0 and -1 rules out
/// -- a bit move between the register files, and, with `FENV_ACCESS` off,
/// floating arithmetic and every conversion: their flags and the rounding
/// mode they read are then not the program's to observe (C17 7.6.1p2).
fn invariant_op(func: &FunctionSsa, v: ValueId) -> bool {
    let inst = &func.insts[v as usize];
    let plain = |op: BinOp| {
        matches!(
            op,
            BinOp::Or
                | BinOp::Xor
                | BinOp::And
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::Shru
                | BinOp::Ror
                | BinOp::Ror32
                | BinOp::Add
                | BinOp::Sub
                | BinOp::Mul
                | BinOp::Mulh
                | BinOp::Mulhu
        )
    };
    match *inst {
        Inst::Binop { op, .. } => {
            plain(op) || (!func.fenv_access && crate::badc_codegen::ir::is_fp_arith_op(op))
        }
        Inst::BinopI { op, rhs_imm, .. } => {
            plain(op)
                || (matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
                    && rhs_imm != 0
                    && rhs_imm != -1)
        }
        Inst::Extend { .. }
        | Inst::Neg(_)
        | Inst::Fneg(_)
        | Inst::MulAdd { .. }
        | Inst::ShiftOp { .. }
        | Inst::BitField { .. }
        | Inst::Bswap { .. }
        | Inst::BitCount { .. }
        | Inst::VecSplat { .. }
        | Inst::VecConst { .. } => true,
        Inst::Fma { .. } if !func.fenv_access => true,
        Inst::FpCast {
            kind: FpCastKind::FpBits | FpCastKind::BitsFp,
            ..
        } => true,
        Inst::FpCast { .. } if !func.fenv_access => true,
        Inst::Intrinsic { .. } => inst.is_fp_unary() && func.is_pure(inst),
        Inst::InlineAsm { ref asm, .. }
            if asm.is_pure_value()
                && !asm.operands.iter().any(|o| {
                    matches!(
                        o.constraint,
                        crate::badc_codegen::ir::AsmConstraint::Flags(_)
                    )
                }) =>
        {
            true
        }
        _ => false,
    }
}

/// The instructions of [`invariant_op`] whose operands are defined outside
/// a loop holding them, each with the destination before the outermost
/// such loop, in an order where a moved operand precedes its readers, as
/// linux-x64 plans them.
#[cfg(test)]
fn plan_pure(func: &FunctionSsa, weights: &Weights) -> Vec<PureHoist> {
    if func.has_returns_twice_call || func.blocks.len() < 2 {
        return Vec::new();
    }
    let cyclic = on_cycles(func);
    if !cyclic.contains(&true) {
        return Vec::new();
    }
    let cfg = CfgInfo::build(func, &cyclic);
    plan_pure_with(func, Target::LinuxX64, &cfg, weights)
}

fn plan_pure_with(
    func: &FunctionSsa,
    target: Target,
    cfg: &CfgInfo,
    weights: &Weights,
) -> Vec<PureHoist> {
    if func.has_returns_twice_call || cfg.loops.is_empty() {
        return Vec::new();
    }
    let idom = &cfg.idom;
    let loops = &cfg.loops;
    let loop_has_impure_asm: Vec<bool> = loops
        .iter()
        .map(|l| {
            l.body.iter().any(|&b| {
                func.blocks[b as usize].inst_range.clone().any(|v| {
                    matches!(&func.insts[v as usize], Inst::InlineAsm { asm, .. } if !asm.is_pure_value())
                })
            })
        })
        .collect();
    let tls_call = super::reg_alloc::tls_addr_is_call(target, func);
    let loop_calls: Vec<bool> = (loops.iter())
        .map(|l| {
            (l.body.iter()).any(|&b| {
                (func.blocks[b as usize].inst_range.clone())
                    .any(|v| super::reg_alloc::is_call_site(&func.insts[v as usize], tls_call))
            })
        })
        .collect();
    let block_of = block_of(func);
    let weights = weights_of(func, weights);
    let uses = super::operands::compute_use_counts(func);
    // Where each value is available once the plan stands: its block, or
    // the destination it moves to, with its position there; and whether
    // it moves, its copy then preceding any later one at that position.
    let mut home: Vec<(BlockId, ValueId)> = (0..func.insts.len())
        .map(|v| (block_of[v], v as ValueId))
        .collect();
    let mut moved = vec![false; func.insts.len()];
    // The site whose copy a moved value reads as, for the identity of a
    // later site's operands.
    let mut canon: Vec<ValueId> = (0..func.insts.len() as ValueId).collect();
    let inputs = crate::badc_codegen::passes::cse::KeyInputs::new(func);
    let mut group: HashMap<(ValueId, crate::badc_codegen::passes::cse::Key), usize> =
        HashMap::default();
    let mut out: Vec<PureHoist> = Vec::new();
    let nests = &cfg.nests;
    loop {
        let mut grew = false;
        for (b, block) in func.blocks.iter().enumerate() {
            let b = b as BlockId;
            let nest = &nests[b as usize];
            if nest.is_empty() {
                continue;
            }
            for v in block.inst_range.clone() {
                let inst = &func.insts[v as usize];
                if moved[v as usize]
                    || uses.get(v as usize).copied().unwrap_or(0) == 0
                    || !invariant_op(func, v)
                {
                    continue;
                }
                let is_pure_asm = matches!(inst, Inst::InlineAsm { .. });
                let reloaded = reloaded_across_calls(func, target, inst);
                let mut ops: Vec<ValueId> = Vec::new();
                inst.for_each_operand(|o| ops.push(o));
                let placed = nest.iter().find_map(|&l| {
                    if (is_pure_asm && loop_has_impure_asm[l]) || (reloaded && loop_calls[l]) {
                        return None;
                    }
                    let dest = idom[loops[l].header as usize];
                    if dest == NO_BLOCK || dest == loops[l].header {
                        return None;
                    }
                    let at = insert_point(func, dest)?;
                    // An operand is available ahead of the copy: in a block
                    // dominating the destination, in the destination before
                    // the insertion point, or an operand-free materialization
                    // (`apply_pure` clones it ahead of the hoisted copy).
                    let ready = ops.iter().all(|&o| {
                        let (ob, oat) = home[o as usize];
                        let dom_ready = ob != NO_BLOCK
                            && !loops[l].contains(ob)
                            && dominates(idom, ob, dest)
                            && (ob != dest || oat < at || (oat == at && moved[o as usize]))
                            && (!moved[o as usize] || oat <= at);
                        dom_ready || cloneable_pure_operand(&func.insts[o as usize])
                    });
                    ready.then_some((dest, at))
                });
                if let Some((dest, at)) = placed {
                    home[v as usize] = (dest, at);
                    moved[v as usize] = true;
                    grew = true;
                    let profit = weights[b as usize].saturating_sub(weights[dest as usize]);
                    // One copy serves the sites of one value number.
                    let key = inputs.key(func, v, &canon);
                    match key.and_then(|key| group.get(&(at, key)).copied()) {
                        Some(k) => {
                            out[k].sites.push(v);
                            out[k].profit = out[k].profit.saturating_add(profit);
                            canon[v as usize] = out[k].sites[0];
                        }
                        None => {
                            if let Some(key) = key {
                                group.insert((at, key), out.len());
                            }
                            out.push(PureHoist {
                                at,
                                sites: alloc::vec![v],
                                profit,
                            });
                        }
                    }
                }
            }
        }
        if !grew {
            break;
        }
    }
    // The tape takes insertions in position order; one position keeps the
    // order found, where a moved operand precedes its readers.
    out.sort_by_key(|h| h.at);
    out
}

/// Whether `inst` sets a vector from encodings alone that no callee-saved
/// register keeps across a call: moved out of a loop that makes a call, it
/// is reloaded after each call, which costs as much as setting it.
fn reloaded_across_calls(func: &FunctionSsa, target: Target, inst: &Inst) -> bool {
    let bytes = match *inst {
        Inst::VecConst { bytes, .. } => bytes,
        Inst::VecSplat { value, bytes, .. }
            if cloneable_pure_operand(&func.insts[value as usize]) =>
        {
            bytes
        }
        _ => return false,
    };
    let width = super::reg_alloc::VecWidth::of_bytes(bytes);
    !super::reg_alloc::callee_saved_keeps(target, width)
}

/// Whether an operand of a hoisted pure instruction is operand-free and
/// can be cloned ahead of the hoisted copy when its own definition does not
/// dominate the destination.
fn cloneable_pure_operand(inst: &Inst) -> bool {
    matches!(inst, Inst::Imm(_) | Inst::LocalAddr(_) | Inst::ImmData(_))
}

/// Place each pure instruction's copy, reading the copies of moved
/// operands, and point its readers at it. Returns the copies' ids.
#[cfg(test)]
fn apply_pure(func: &mut FunctionSsa, hoists: &[PureHoist]) -> (Undo, Vec<ValueId>) {
    let idom = dominators(func);
    apply_pure_with(func, hoists, &idom)
}

fn apply_pure_with(
    func: &mut FunctionSsa,
    hoists: &[PureHoist],
    idom: &[BlockId],
) -> (Undo, Vec<ValueId>) {
    let n_old = func.insts.len() as ValueId;
    let bof = block_of(func);
    let data_sym = sym_of(&func.extern_imm_data_refs);
    let mut copy_of = vec![NO_VALUE; func.insts.len()];
    let mut ins: Vec<Insertion> = Vec::with_capacity(hoists.len());
    let mut hoist_ins_idx: Vec<usize> = Vec::with_capacity(hoists.len());
    let mut cloned_mat: HashMap<(ValueId, ValueId), ValueId> = HashMap::default();
    let mut cloned_data_syms: Vec<(usize, u32)> = Vec::new();
    // Emit each hoisted instruction; if an operand is a loop-local
    // operand-free materialization that does not already dominate `h.at`,
    // clone it immediately ahead of `h`.
    for h in hoists {
        let site = h.sites[0];
        let dest_blk = bof[h.at as usize];
        let mut inst = func.insts[site as usize].clone();
        if let Inst::Extend { nsw, .. } = &mut inst {
            *nsw = (h.sites.iter())
                .all(|&s| matches!(func.insts[s as usize], Inst::Extend { nsw: true, .. }));
        }
        inst.for_each_operand_mut(|o| {
            if copy_of[*o as usize] != NO_VALUE {
                *o = copy_of[*o as usize];
            } else if cloneable_pure_operand(&func.insts[*o as usize]) {
                let ob = bof[*o as usize];
                let dom_ready = ob != NO_BLOCK
                    && dominates(idom, ob, dest_blk)
                    && (ob != dest_blk || *o < h.at);
                if !dom_ready {
                    let mat_id = *cloned_mat.entry((h.at, *o)).or_insert_with(|| {
                        let ins_idx = ins.len();
                        if matches!(func.insts[*o as usize], Inst::ImmData(_))
                            && let Some(&sym) = data_sym.get(o)
                        {
                            cloned_data_syms.push((ins_idx, sym));
                        }
                        ins.push(Insertion {
                            at: At::Before(h.at),
                            inst: func.insts[*o as usize].clone(),
                            is_f32: func.is_f32(*o),
                            copy_of: Some(*o),
                        });
                        n_old + ins_idx as ValueId
                    });
                    *o = mat_id;
                }
            }
        });
        let my_idx = ins.len();
        let my_id = n_old + my_idx as ValueId;
        hoist_ins_idx.push(my_idx);
        for &s in &h.sites {
            copy_of[s as usize] = my_id;
        }
        ins.push(Insertion {
            at: At::Before(h.at),
            inst,
            is_f32: func.is_f32(site),
            copy_of: Some(site),
        });
    }
    let (rewrite, undo) = super::tape::insert_undoable(func, &ins);
    for (idx, sym) in cloned_data_syms {
        func.extern_imm_data_refs.push((rewrite.ids[idx], sym));
    }
    let mut redirect: Vec<ValueId> = vec![NO_VALUE; func.insts.len()];
    let mut hoist_ids: Vec<ValueId> = Vec::with_capacity(hoists.len());
    for (k, h) in hoists.iter().enumerate() {
        let id = rewrite.ids[hoist_ins_idx[k]];
        hoist_ids.push(id);
        for &s in &h.sites {
            let remapped = rewrite.remap[s as usize] as usize;
            redirect[remapped] = id;
            if matches!(func.insts[remapped], Inst::InlineAsm { .. }) {
                func.insts[remapped] = Inst::Undef;
            }
        }
    }
    // The copies read each other by their new ids already; only the sites'
    // readers move.
    redirect_uses(func, &redirect);
    (undo, hoist_ids)
}

/// Move the pure instructions of [`plan_pure_with`] when the spill traffic the
/// longer ranges add stays below the instructions removed, as a reload
/// costs no less than the instruction it replaces; `alloc` is `func`'s
/// allocation as it stands. A destination takes the most profitable
/// copies up to [`register_share`], and below [`ONE_TRIAL`] instructions
/// the plan is allocated again without the copies [`losing_copies`] names
/// until it names none.
fn hoist_pure(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    alloc: Allocation,
    cfg: &CfgInfo,
    preplanned: Option<Vec<PureHoist>>,
    weights: &Weights,
) -> Allocation {
    let target = cx.target;
    let hoists = preplanned.unwrap_or_else(|| plan_pure_with(func, target, cfg, weights));
    if hoists.is_empty() {
        return alloc;
    }
    let fixed = super::emit_common::fixed_for_function(func, target, cx.fixed);
    let mut hoists = within_share(func, hoists, register_share(target, fixed));
    let cost = placement_cost(func, &alloc, target);
    let max_rounds = if one_trial(func) { 1 } else { 6 };
    for _ in 0..max_rounds {
        if hoists.is_empty() {
            break;
        }
        let removed: u64 = hoists.iter().map(|h| h.profit).sum();
        let (undo, copies) = apply_pure_with(func, &hoists, &cfg.idom);
        let alt = super::reg_alloc::allocate_in(func, cx);
        let losing = losing_copies(func, &alt, &hoists, &copies);
        if !losing.contains(&true) {
            if placement_cost(func, &alt, target) < cost.saturating_add(removed) {
                return alt;
            }
            undo.restore(func);
            break;
        }
        undo.restore(func);
        hoists = without(func, hoists, &losing);
    }
    alloc
}

/// The `cap` most profitable of `hoists` per destination block.
fn within_share(func: &FunctionSsa, hoists: Vec<PureHoist>, cap: usize) -> Vec<PureHoist> {
    let block_of = block_of(func);
    let dest = |k: usize| block_of[hoists[k].at as usize];
    let mut order: Vec<usize> = (0..hoists.len()).collect();
    order.sort_by_key(|&k| (dest(k), core::cmp::Reverse(hoists[k].profit), k));
    let mut over = vec![false; hoists.len()];
    let mut run = (NO_BLOCK, 0);
    for k in order {
        run = if run.0 == dest(k) {
            (run.0, run.1 + 1)
        } else {
            (dest(k), 1)
        };
        over[k] = run.1 > cap;
    }
    without(func, hoists, &over)
}

/// The copies `alloc` spills whose store and reloads cost no less than
/// the loop-weighted instructions they remove: their sites', and those of
/// the copies only they read. `func` carries the copies `copies` names.
fn losing_copies(
    func: &FunctionSsa,
    alloc: &Allocation,
    hoists: &[PureHoist],
    copies: &[ValueId],
) -> Vec<bool> {
    let weights = &alloc.block_weights;
    let mut hoist_of = vec![usize::MAX; func.insts.len()];
    for (k, &c) in copies.iter().enumerate() {
        hoist_of[c as usize] = k;
    }
    let mut traffic = vec![0u64; copies.len()];
    let mut charge = |v: ValueId, w: u64| {
        if let Some(&k) = hoist_of.get(v as usize).filter(|&&k| k != usize::MAX) {
            traffic[k] = traffic[k].saturating_add(w);
        }
    };
    for (b, block) in func.blocks.iter().enumerate() {
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if super::emit_common::is_dead_pure_counts(func, inst, v, &alloc.use_counts) {
                continue;
            }
            charge(v, weights[b]);
            super::operands::for_each_operand(inst, |o| charge(o, weights[b]));
        }
        block.terminator.for_each_operand(|o| charge(o, weights[b]));
    }
    let mut gain: Vec<u64> = hoists.iter().map(|h| h.profit).collect();
    for (k, &c) in copies.iter().enumerate() {
        let mut fed = 0u64;
        func.insts[c as usize].for_each_operand(|o| {
            let j = hoist_of[o as usize];
            if j != usize::MAX && alloc.use_counts[o as usize] == 1 {
                fed = fed.saturating_add(gain[j]);
            }
        });
        gain[k] = gain[k].saturating_add(fed);
    }
    (copies.iter().enumerate())
        .map(|(k, &c)| matches!(alloc.places[c as usize], Place::Spill(_)) && traffic[k] >= gain[k])
        .collect()
}

/// `hoists` less those `drop` marks and those reading a dropped copy. A
/// copy's operands precede it in `hoists`, so one pass sees every drop.
fn without(func: &FunctionSsa, hoists: Vec<PureHoist>, drop: &[bool]) -> Vec<PureHoist> {
    let mut gone = vec![false; func.insts.len()];
    let mut kept = Vec::with_capacity(hoists.len());
    for (h, &d) in hoists.into_iter().zip(drop) {
        let mut reads_gone = false;
        func.insts[h.sites[0] as usize].for_each_operand(|o| reads_gone |= gone[o as usize]);
        if d || reads_gone {
            for &s in &h.sites {
                gone[s as usize] = true;
            }
        } else {
            kept.push(h);
        }
    }
    kept
}

/// Allocate `func` with the copies of `loads`, then, below [`ONE_TRIAL`]
/// instructions, without the losing ones -- a copy the allocation spills,
/// the copies before a loop whose spill traffic grows past the loads they
/// remove from it -- while that costs no more net of the loads removed.
/// `held` is the traffic per block of `func` as it stands. Returns the undo, the allocation and whether it
/// costs no more than `base_cost` plus the loads removed.
fn hoist_loads(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    mut loads: Vec<LoadHoist>,
    held: &[u64],
    base_cost: u64,
    bodies: &[crate::badc_codegen::passes::layout::NaturalLoop],
) -> Option<(Undo, Allocation, bool)> {
    let target = cx.target;
    if loads.is_empty() {
        return None;
    }
    let removed = |l: &[LoadHoist], c: &[ValueId], a: &Allocation| {
        l.iter()
            .zip(c)
            .filter(|&(_, &v)| !matches!(a.places[v as usize], Place::Spill(_)))
            .fold(0u64, |s, (h, _)| s.saturating_add(h.profit))
    };
    let (mut undo, mut copies) = apply_loads(func, &loads);
    let mut alt = super::reg_alloc::allocate_in(func, cx);
    let mut cost = placement_cost(func, &alt, target);
    let max_rounds = if one_trial(func) { 0 } else { 6 };
    for _ in 0..max_rounds {
        let losing = losing_loads(func, &alt, &loads, &copies, held, bodies);
        let kept: Vec<LoadHoist> = (loads.iter().zip(&losing))
            .filter(|&(_, &lose)| !lose)
            .map(|(h, _)| h.clone())
            .collect();
        if kept.len() == loads.len() || kept.is_empty() {
            break;
        }
        undo.restore(func);
        let (fewer, fewer_copies) = apply_loads(func, &kept);
        let fewer_alt = super::reg_alloc::allocate_in(func, cx);
        let fewer_cost = placement_cost(func, &fewer_alt, target);
        if fewer_cost.saturating_add(removed(&loads, &copies, &alt))
            > cost.saturating_add(removed(&kept, &fewer_copies, &fewer_alt))
        {
            fewer.restore(func);
            undo = apply_loads(func, &loads).0;
            break;
        }
        (loads, undo, copies, alt, cost) = (kept, fewer, fewer_copies, fewer_alt, fewer_cost);
    }
    let keep = cost <= base_cost.saturating_add(removed(&loads, &copies, &alt));
    Some((undo, alt, keep))
}

/// Per hoist of `loads`, whether it loses under `alloc` by the rules of
/// [`hoist_loads`]; `copies` are their copies' ids in `func`.
fn losing_loads(
    func: &FunctionSsa,
    alloc: &Allocation,
    loads: &[LoadHoist],
    copies: &[ValueId],
    held: &[u64],
    bodies: &[crate::badc_codegen::passes::layout::NaturalLoop],
) -> Vec<bool> {
    let traffic = super::split_ranges::spill_traffic_by_block(func, alloc);
    let mut gain: Vec<(BlockId, u64)> = Vec::new();
    for h in loads {
        match gain.iter_mut().find(|g| g.0 == h.header) {
            Some(g) => g.1 = g.1.saturating_add(h.profit),
            None => gain.push((h.header, h.profit)),
        }
    }
    let losing_loop = |header: BlockId| {
        let body = bodies.iter().find(|l| l.header == header);
        let sum = |t: &[u64]| {
            (body.map_or(&[][..], |l| &l.body[..]).iter())
                .fold(0u64, |s, &b| s.saturating_add(t[b as usize]))
        };
        let removed = gain.iter().find(|g| g.0 == header).map_or(0, |g| g.1);
        sum(&traffic) > sum(held).saturating_add(removed)
    };
    (loads.iter().zip(copies))
        .map(|(h, &c)| matches!(alloc.places[c as usize], Place::Spill(_)) || losing_loop(h.header))
        .collect()
}

/// Place each load's copy and point its sites at it. Returns the copies'
/// ids with the undo.
fn apply_loads(func: &mut FunctionSsa, hoists: &[LoadHoist]) -> (Undo, Vec<ValueId>) {
    // A rematerialized address goes just ahead of its load; an operand
    // past the old tape names an insertion.
    let n_old = func.insts.len() as ValueId;
    let mut ins: Vec<Insertion> = Vec::new();
    let mut copy_at: Vec<usize> = Vec::with_capacity(hoists.len());
    for h in hoists {
        let mut inst = h.inst.clone();
        if let (Some(k), Inst::Load { addr, .. }) = (h.remat, &mut inst) {
            ins.push(Insertion {
                at: h.at,
                inst: Inst::ImmData(k),
                is_f32: false,
                copy_of: None,
            });
            *addr = n_old + ins.len() as ValueId - 1;
        }
        copy_at.push(ins.len());
        ins.push(Insertion {
            at: h.at,
            inst,
            is_f32: h.is_f32,
            copy_of: None,
        });
    }
    let (rewrite, undo) = super::tape::insert_undoable(func, &ins);
    let mut redirect: Vec<ValueId> = vec![NO_VALUE; func.insts.len()];
    for (k, h) in hoists.iter().enumerate() {
        for &site in &h.redirect {
            redirect[rewrite.remap[site as usize] as usize] = rewrite.ids[copy_at[k]];
        }
    }
    redirect_uses(func, &redirect);
    let copies = copy_at.iter().map(|&k| rewrite.ids[k]).collect();
    (undo, copies)
}

/// Point every operand and terminator that names a value
/// with a `redirect` entry at that entry.
fn redirect_uses(func: &mut FunctionSsa, redirect: &[ValueId]) {
    func.map_operands(|v| match redirect.get(v as usize) {
        Some(&to) if v != NO_VALUE && to != NO_VALUE => to,
        _ => v,
    });
}

/// Place each hoist's copy and point its sites at it.
/// [`super::tape::insert`] carries the renumbering the copies force.
#[cfg(test)]
fn apply(func: &mut FunctionSsa, hoists: &[Hoist]) -> Undo {
    apply_with_ids(func, hoists).0
}

fn apply_with_ids(func: &mut FunctionSsa, hoists: &[Hoist]) -> (Undo, Vec<ValueId>) {
    let ins: Vec<Insertion> = hoists
        .iter()
        .map(|h| Insertion {
            at: At::Before(h.at),
            inst: h.key.inst(),
            is_f32: h.key.is_f32(),
            copy_of: None,
        })
        .collect();
    let (rewrite, undo) = super::tape::insert_undoable(func, &ins);
    let copy_id = rewrite.ids;
    // The copy inherits the site's binding: a bound `ImmData` /
    // `ImmCode` / `TlsAddr` names a cross-TU symbol's address, which
    // only the table records.
    for (k, h) in hoists.iter().enumerate() {
        let (sym, table) = h.key.binding();
        if sym == NO_SYM {
            continue;
        }
        match table {
            SymTable::Data => func.extern_imm_data_refs.push((copy_id[k], sym)),
            SymTable::Code => func.extern_imm_code_refs.push((copy_id[k], sym)),
            SymTable::Tls => func.extern_tls_refs.push((copy_id[k], sym)),
            SymTable::None => {}
        }
    }
    for table in [
        &mut func.extern_imm_code_refs,
        &mut func.extern_imm_data_refs,
        &mut func.extern_tls_refs,
    ] {
        table.sort_unstable();
    }
    // Rewrite each folded-immediate site to the register form over the
    // copy, reading the already-remapped lhs back off the tape.
    for (k, h) in hoists.iter().enumerate() {
        for &site in &h.unfold {
            let at = rewrite.remap[site as usize] as usize;
            if let Inst::BinopI { op, lhs, .. } = func.insts[at] {
                func.insts[at] = Inst::Binop {
                    op,
                    lhs,
                    rhs: copy_id[k],
                };
            }
        }
    }
    // Point every reader of a hoisted site at the copy. A site's uses
    // are dominated by its definition, which the destination dominates,
    // so each rewritten use -- including a phi operand, which is a use
    // on the predecessor edge -- stays dominated by the copy.
    let mut redirect: Vec<ValueId> = vec![NO_VALUE; func.insts.len()];
    for (k, h) in hoists.iter().enumerate() {
        for &site in &h.redirect {
            redirect[rewrite.remap[site as usize] as usize] = copy_id[k];
        }
    }
    redirect_uses(func, &redirect);
    (undo, copy_id)
}

/// Hoist the copies of `hoists` that [`Room`] finds registers for in `now`,
/// when the allocation with them spills none and costs no more
/// ([`placement_cost`]); below [`ONE_TRIAL`] instructions a second trial
/// drops the copies the first spilled, or else those [`Room::losing`]
/// names. Then two of the call-free wide immediates that are left (a 10-byte
/// `movabs` in a hot loop) are tried once with callee-saved registers, and
/// kept when their profit outweighs the saves and the spill traffic.
fn try_hoist_materials(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    hoists: &[Hoist],
    now: &Allocation,
    dest: &[BlockId],
) -> Option<(Undo, Allocation, u64)> {
    let fixed = cx.fixed;
    let target = cx.target;
    if hoists.is_empty() {
        return None;
    }
    let base_cost = placement_cost(func, now, target);
    let room = Room::of(func, target, fixed, now, dest, hoists);
    let mut active = room.screen(func, hoists.to_vec(), false);
    let mut spilled_wide: crate::hash::HashSet<(ValueId, Key)> = crate::hash::HashSet::default();
    let (mut held, mut first): (Vec<Hoist>, _) = (Vec::new(), None);
    let rounds = if one_trial(func) { 1 } else { 2 };
    for round in 0..rounds {
        if active.is_empty() {
            break;
        }
        let (undo, copy_ids) = apply_with_ids(func, &active);
        let alt = super::reg_alloc::allocate_in(func, cx);
        let spilled: Vec<bool> = copy_ids
            .iter()
            .map(|&c| matches!(alt.places[c as usize], Place::Spill(_)))
            .collect();
        let cost = placement_cost(func, &alt, target);
        if !spilled.contains(&true) && cost <= base_cost {
            (held, first) = (active, Some((undo, alt, cost)));
            break;
        }
        let losing = if spilled.contains(&true) {
            spilled.clone()
        } else {
            let after = super::split_ranges::spill_traffic_by_block(func, &alt);
            room.losing(func, &alt, &active, &copy_ids, &after)
        };
        undo.restore(func);
        for (h, &s) in active.iter().zip(&spilled) {
            if s && h.call_free {
                spilled_wide.insert((h.at, h.key));
            }
        }
        if round + 1 == rounds || !losing.contains(&true) {
            break;
        }
        active = (active.into_iter().zip(losing))
            .filter_map(|(h, l)| (!l).then_some(h))
            .collect();
    }
    let is_held = |h: &Hoist| held.iter().any(|a| (a.at, a.key) == (h.at, h.key));
    let mut wide: Vec<Hoist> = (hoists.iter())
        .filter(|h| {
            let shared_word = target.is_x86_64() && !h.redirect.is_empty()
                && matches!(h.key, Key::Imm(k, false) if k > i32::MAX as i64 && u32::try_from(k).is_ok());
            let wide = matches!(h.key, Key::Imm(k, false) if imm_cost(target, k) >= 2);
            h.call_free
                && (wide || shared_word)
                && !is_held(h)
                && !spilled_wide.contains(&(h.at, h.key))
        })
        .cloned()
        .collect();
    wide.sort_by(|a, b| {
        b.profit
            .cmp(&a.profit)
            .then((a.at, a.key).cmp(&(b.at, b.key)))
    });
    wide.truncate(2);
    let profit = |of: &[Hoist]| of.iter().map(|h| h.profit).sum::<u64>();
    let more = room.screen(func, held.iter().cloned().chain(wide).collect(), true);
    let gain = profit(&more).saturating_sub(profit(&held));
    if gain == 0 {
        return first;
    }
    let first = first.map(|(undo, alloc, cost)| {
        undo.restore(func);
        (alloc, cost)
    });
    let (undo, copy_ids) = apply_with_ids(func, &more);
    let alt = super::reg_alloc::allocate_in(func, cx);
    let is_spilled = |&c: &ValueId| matches!(alt.places[c as usize], Place::Spill(_));
    let cost = placement_cost(func, &alt, target);
    let before = first.as_ref().map_or(base_cost, |f| f.1);
    if !copy_ids.iter().any(is_spilled) && cost < before.saturating_add(gain) {
        return Some((undo, alt, cost));
    }
    undo.restore(func);
    first.map(|(alloc, cost)| (apply_with_ids(func, &held).0, alloc, cost))
}

/// The registers the allocation `alloc` leaves in each destination's
/// region: the destination past the copies' place and the blocks that
/// hoist to it, across which a copy is live. Per bank, `spare[0]` is the
/// caller-saved and the saved callee-saved registers less the most values
/// the region holds in registers at once, the replaced sites aside;
/// `spare[1]` is the saved callee-saved ones less the most held across a
/// call. Where `alloc` spills in a region, a copy may open a callee-saved
/// register, which then serves every region.
struct Room {
    spare: HashMap<BlockId, [[u32; 2]; 2]>,
    /// Per block, the destination whose region holds it, or `NO_BLOCK`.
    owner: Vec<BlockId>,
    /// Per bank, the callee-saved registers the prologue does not save.
    closed: [u64; 2],
    /// Per block, the spill traffic of `alloc`.
    traffic: Vec<u64>,
    /// The destinations whose regions `alloc` spills in.
    spilling: crate::hash::HashSet<BlockId>,
    unsaved: [u32; 2],
}

impl Room {
    fn of(
        func: &FunctionSsa,
        target: Target,
        fixed: FixedRegs,
        alloc: &Allocation,
        dest: &[BlockId],
        hoists: &[Hoist],
    ) -> Room {
        let mask = |regs: &[u8]| regs.iter().fold(0u64, |m, &r| m | 1u64 << r);
        let fixed = super::emit_common::fixed_for_function(func, target, fixed);
        let banks = super::reg_alloc::function_banks(func, target, fixed);
        let used = [mask(&alloc.gpr_used), mask(&alloc.fp_used)];
        let callee = [mask(&banks.callee_gprs), mask(&banks.callee_fprs)];
        let saved = [0, 1].map(|k| (callee[k] & used[k]).count_ones());
        let unsaved = [0, 1].map(|k| (callee[k] & !used[k]).count_ones());
        let caller = [banks.caller_gprs.len(), banks.caller_fprs.len()].map(|n| n as u32);
        let block_of = block_of(func);
        let mut from: HashMap<BlockId, ValueId> = HashMap::default();
        let mut gone = vec![false; func.insts.len()];
        for h in hoists {
            let at = from.entry(block_of[h.at as usize]).or_insert(h.at);
            *at = (*at).min(h.at);
            h.redirect.iter().for_each(|&v| gone[v as usize] = true);
        }
        let bank_of = |v: ValueId| match alloc.places[v as usize] {
            _ if gone[v as usize] => None,
            Place::IntReg(_) => Some(0),
            Place::FpReg(_) => Some(1),
            _ => None,
        };
        let reads = super::operands::operands_read(func, &alloc.use_counts);
        let live = super::liveness::BlockLiveness::compute_reading(func, &reads);
        let tls_call = super::reg_alloc::tls_addr_is_call(target, func);
        let mut peak: HashMap<BlockId, [[u32; 2]; 2]> = HashMap::default();
        let hold = |v: ValueId, held: &mut [bool], set: &mut Vec<ValueId>, now: &mut [u32; 2]| {
            if let Some(k) = bank_of(v).filter(|_| !held[v as usize]) {
                held[v as usize] = true;
                set.push(v);
                now[k] += 1;
            }
        };
        let mut held = vec![false; func.insts.len()];
        let mut set: Vec<ValueId> = Vec::new();
        let mut owners = vec![NO_BLOCK; func.blocks.len()];
        for (b, block) in func.blocks.iter().enumerate() {
            let b = b as BlockId;
            let (owner, stop) = match from.get(&b) {
                Some(&at) => (b, at),
                None if dest[b as usize] != NO_BLOCK && from.contains_key(&dest[b as usize]) => {
                    (dest[b as usize], block.inst_range.start)
                }
                None => continue,
            };
            owners[b as usize] = owner;
            let mut now = [0u32; 2];
            live.for_each_live_out(b, |v| hold(v, &mut held, &mut set, &mut now));
            let mut top = [[now[0], 0], [now[1], 0]];
            for v in block.inst_range.clone().rev().take_while(|&v| v >= stop) {
                if let Some(k) = bank_of(v).filter(|_| held[v as usize]) {
                    held[v as usize] = false;
                    now[k] -= 1;
                }
                let inst = &func.insts[v as usize];
                if super::reg_alloc::is_call_site(inst, tls_call) {
                    (0..2).for_each(|k| top[k][1] = top[k][1].max(now[k]));
                }
                if reads[v as usize] && !matches!(inst, Inst::Phi { .. }) {
                    super::operands::for_each_operand(inst, |op| {
                        hold(op, &mut held, &mut set, &mut now)
                    });
                }
                (0..2).for_each(|k| top[k][0] = top[k][0].max(now[k]));
            }
            set.drain(..).for_each(|v| held[v as usize] = false);
            let slot = peak.entry(owner).or_default();
            for (k, j) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                slot[k][j] = slot[k][j].max(top[k][j]);
            }
        }
        let spare = (peak.into_iter())
            .map(|(d, p)| {
                let of = |k: usize| {
                    let any = (caller[k] + saved[k]).saturating_sub(p[k][0]);
                    [any, saved[k].saturating_sub(p[k][1])]
                };
                (d, [of(0), of(1)])
            })
            .collect();
        let traffic = super::split_ranges::spill_traffic_by_block(func, alloc);
        let spilling = (owners.iter().zip(&traffic))
            .filter_map(|(&d, &t)| (d != NO_BLOCK && t > 0).then_some(d))
            .collect();
        Room {
            spare,
            owner: owners,
            closed: [0, 1].map(|k| callee[k] & !used[k]),
            traffic,
            spilling,
            unsaved,
        }
    }

    /// Whether `place` is a callee-saved register the prologue did not save.
    fn opens(&self, place: Place) -> bool {
        match place {
            Place::IntReg(r) => self.closed[0] >> r & 1 != 0,
            Place::FpReg(r) => self.closed[1] >> r & 1 != 0,
            _ => false,
        }
    }

    /// The copies `copies` of `hoists` to drop when `alt`, the allocation
    /// with them, spilled none and cost more: those in a register it opened,
    /// and in each region it made dearer ([`Self::grown`]) the least
    /// profitable ones, as many as the registers it opened, one at least.
    fn losing(
        &self,
        func: &FunctionSsa,
        alt: &Allocation,
        hoists: &[Hoist],
        copies: &[ValueId],
        after: &[u64],
    ) -> Vec<bool> {
        let grown = self.grown(func, alt, after);
        let block_of = block_of(func);
        let dest_of = |k: usize| block_of[copies[k] as usize];
        let mut losing: Vec<bool> = (copies.iter())
            .map(|&c| self.opens(alt.places[c as usize]))
            .collect();
        let opened = (alt.gpr_used.iter().map(|&r| Place::IntReg(r)))
            .chain(alt.fp_used.iter().map(|&r| Place::FpReg(r)))
            .filter(|&p| self.opens(p))
            .count()
            .max(1);
        let mut order: Vec<usize> = (0..copies.len())
            .filter(|&k| grown.contains(&dest_of(k)))
            .collect();
        order.sort_by_key(|&k| (dest_of(k), !losing[k], hoists[k].profit, k));
        let mut run = (NO_BLOCK, 0);
        for k in order {
            run = if run.0 == dest_of(k) {
                (run.0, run.1 + 1)
            } else {
                (dest_of(k), 1)
            };
            losing[k] |= run.1 <= opened;
        }
        losing
    }

    /// The destinations whose regions `alt`, the allocation of `func` with
    /// the copies, made dearer: more spill traffic, or a value defined or
    /// read there in a callee-saved register the prologue did not save.
    fn grown(
        &self,
        func: &FunctionSsa,
        alt: &Allocation,
        after: &[u64],
    ) -> crate::hash::HashSet<BlockId> {
        let mut delta: HashMap<BlockId, i128> = HashMap::default();
        let mut out = crate::hash::HashSet::default();
        for (b, &d) in self
            .owner
            .iter()
            .enumerate()
            .filter(|&(_, &d)| d != NO_BLOCK)
        {
            *delta.entry(d).or_default() += i128::from(after[b]) - i128::from(self.traffic[b]);
            let opens = |v: ValueId| self.opens(alt.places[v as usize]);
            if func.blocks[b].inst_range.clone().any(|v| {
                let mut any = opens(v);
                super::operands::for_each_operand(&func.insts[v as usize], |op| any |= opens(op));
                any
            }) {
                out.insert(d);
            }
        }
        out.extend(delta.into_iter().filter_map(|(d, x)| (x > 0).then_some(d)));
        out
    }

    /// `hoists` that find a register, the most profitable first; with `open`,
    /// or where the allocation spills, a copy may open a callee-saved register.
    fn screen(&self, func: &FunctionSsa, mut hoists: Vec<Hoist>, open: bool) -> Vec<Hoist> {
        let block_of = block_of(func);
        hoists.sort_by(|a, b| {
            b.profit
                .cmp(&a.profit)
                .then((a.at, a.key).cmp(&(b.at, b.key)))
        });
        let mut taken: HashMap<BlockId, [[u32; 2]; 2]> = HashMap::default();
        let mut opened = [0u32; 2];
        hoists.retain(|h| {
            let k = usize::from(h.fp);
            let d = block_of[h.at as usize];
            let Some(spare) = self.spare.get(&d) else {
                return false;
            };
            let took = taken.entry(d).or_default();
            let call = !h.call_free;
            let fits = |extra: u32| {
                took[k][0] < spare[k][0] + extra && (!call || took[k][1] < spare[k][1] + extra)
            };
            if !fits(opened[k]) {
                let may_open = open || self.spilling.contains(&d);
                if !may_open || opened[k] >= self.unsaved[k] || !fits(opened[k] + 1) {
                    return false;
                }
                opened[k] += 1;
            }
            took[k][0] += 1;
            took[k][1] += u32::from(call);
            true
        });
        hoists.sort_by_key(|h| (h.at, h.key));
        hoists
    }
}

/// Loop-weighted spill traffic plus the prologue's saves and the
/// restores. The traffic metric charges only what a block executes, so
/// it cannot see a hoist that buys its register out of the callee-saved
/// bank -- paid once per call of the function, and invisible to a loop
/// whose body the hoist did shorten. `Allocation::gpr_used` / `fp_used`
/// are exactly what the prologue saves. An x86-64 save is a push and a
/// pop at every exit; an AArch64 one rides a pair the frame stores.
fn placement_cost(func: &FunctionSsa, alloc: &Allocation, target: Target) -> u64 {
    let saved = (alloc.gpr_used.len() + alloc.fp_used.len()) as u64;
    let each = if target.is_x86_64() {
        let exits = (func.blocks.iter())
            .filter(|b| {
                matches!(
                    b.terminator,
                    crate::badc_codegen::ir::Terminator::Return(_)
                        | crate::badc_codegen::ir::Terminator::TailExt(_)
                )
            })
            .count() as u64;
        1 + exits
    } else {
        2
    };
    super::split_ranges::spill_traffic(func, alloc).saturating_add(each * saved)
}

/// Allocate `func`, then retry with its loop-invariant materializations
/// hoisted out of the loops that hold them. Returns whichever
/// allocation carries the lower [`placement_cost`], leaving `func`
/// matching the returned allocation, and finishes through the
/// live-range split so both retries share one baseline allocation.
#[cfg(test)]
pub(crate) fn allocate_hoisted(
    func: &mut FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    data_len: usize,
    objects: &[(i64, i64)],
) -> Allocation {
    allocate_hoisted_with_summaries(
        func,
        super::selection::Context::conservative(target, fixed),
        data_len,
        objects,
        &CallSummaries::empty(),
    )
}

pub(crate) fn allocate_hoisted_with_summaries(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    data_len: usize,
    objects: &[(i64, i64)],
    summaries: &CallSummaries,
) -> Allocation {
    let target = cx.target;
    if func.has_returns_twice_call || func.blocks.len() < 2 {
        return super::split_ranges::allocate_split(func, cx);
    }
    let cyclic = on_cycles(func);
    if !cyclic.contains(&true) {
        return super::split_ranges::allocate_split(func, cx);
    }
    let cfg = CfgInfo::build(func, &cyclic);
    let weights = Weights::new();
    let fixed = super::emit_common::fixed_for_function(func, target, cx.fixed);
    let hoists = plan_of(func, target, fixed, false, &cfg.dest, &weights);
    // The loads are planned past the materializations, whose copies are
    // what makes an address invariant.
    let early = if hoists.is_empty() {
        plan_loads_with(func, data_len, objects, summaries, &cfg, &weights)
    } else {
        Vec::new()
    };
    if hoists.is_empty() && early.is_empty() {
        let frame_hoists = if target.is_aarch64() {
            plan_of(func, target, fixed, true, &cfg.dest, &weights)
        } else {
            Vec::new()
        };
        let pure_hoists = plan_pure_with(func, target, &cfg, &weights);
        let has_rmw = !cfg.loops.is_empty() && has_rmw_candidate(func);
        if frame_hoists.is_empty() && pure_hoists.is_empty() && !has_rmw {
            return super::split_ranges::allocate_split(func, cx);
        }
        let base = super::reg_alloc::allocate_in(func, cx);
        let (picked, frame_changed) =
            hoist_frame_values(func, cx, base, &cfg, Some(frame_hoists), &weights);
        let pre_pure = (!frame_changed).then_some(pure_hoists);
        let picked = hoist_pure(func, cx, picked, &cfg, pre_pure, &weights);
        let picked = promote_rmw(func, cx, picked, objects, &cfg, &weights);
        return super::split_ranges::allocate_split_with(func, cx, picked);
    }
    let base = super::reg_alloc::allocate_in(func, cx);
    let base_cost = placement_cost(func, &base, target);
    // A hoisted materialization removes work from the loop
    // unconditionally; the only way it can lose is by taking a register
    // the function had another use for, which shows up as extra traffic
    // or an extra save. The loads it makes invariant are judged with it:
    // a moved load stops one load per iteration, and a reload the longer
    // ranges add costs one.
    let mat = try_hoist_materials(func, cx, &hoists, &base, &cfg.dest);
    let loads = if hoists.is_empty() {
        early
    } else {
        plan_loads_with(func, data_len, objects, summaries, &cfg, &weights)
    };
    let both = (!loads.is_empty()).then(|| {
        let now = mat.as_ref().map_or(&base, |(_, alt, _)| alt);
        let held = super::split_ranges::spill_traffic_by_block(func, now);
        hoist_loads(func, cx, loads, &held, base_cost, &cfg.loops)
    });
    let both = both.flatten();
    let picked = match (mat, both) {
        (_, Some((_, alt, true))) => alt,
        (mat, both) => {
            if let Some((undo, _, _)) = both {
                undo.restore(func);
            }
            mat.map_or(base, |(_, alt, _)| alt)
        }
    };
    let (picked, _) = hoist_frame_values(func, cx, picked, &cfg, None, &weights);
    let picked = hoist_pure(func, cx, picked, &cfg, None, &weights);
    let picked = promote_rmw(func, cx, picked, objects, &cfg, &weights);
    super::split_ranges::allocate_split_with(func, cx, picked)
}

/// Fast check: could `func` have any loop-invariant RMW worth inspecting?
fn has_rmw_candidate(func: &FunctionSsa) -> bool {
    if func.has_returns_twice_call
        || func.has_seh()
        || func.blocks.len() < 2
        || !func.computed_goto_targets.is_empty()
    {
        return false;
    }
    func.insts.iter().any(|i| {
        matches!(
            i,
            Inst::Store {
                volatile: false,
                align: 0,
                ..
            } | Inst::StoreLocal {
                volatile: false,
                ..
            }
        )
    })
}

/// Canonical invariant memory location promoted across a loop.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum PromoLoc {
    Ptr {
        addr: ValueId,
        disp: i32,
        pc_rel: bool,
    },
    Local {
        off: i64,
        disp: i32,
    },
}

/// One invariant scalar location promoted in a natural loop (either RMW with
/// writeback, or read-only when a guarded preheader enables hoisting through a
/// pointer parameter that `plan_loads` could not speculate).
#[derive(Clone)]
struct RmwCandidate {
    loc: PromoLoc,
    load_kind: LoadKind,
    store_kind: StoreKind,
    is_f32: bool,
    has_store: bool,
    /// Ordered `(inst_id, is_store)` accesses to `loc` inside `u_blk`.
    accesses: Vec<(ValueId, bool)>,
    profit: u64,
}

/// All promotable invariant locations for one natural loop.
#[derive(Clone)]
struct RmwLoopPlan {
    header: BlockId,
    pre_pred: BlockId,
    latch: BlockId,
    u_blk: BlockId,
    exits: Vec<(BlockId, BlockId)>,
    /// For top-tested loops whose sole exit leaves `header`, `(body_entry, exit_blk)`
    /// describes the header test to peel into `pre_pred` so `b_pre` and `b_wb`
    /// only execute when the loop runs at least one iteration.
    rotate_top: Option<(BlockId, BlockId)>,
    candidates: Vec<RmwCandidate>,
}

fn promo_access(func: &FunctionSsa, v: ValueId) -> Option<(PromoLoc, bool, LoadKind, StoreKind)> {
    match func.insts[v as usize] {
        Inst::Load {
            addr,
            disp,
            kind,
            volatile: false,
            align: 0,
            pc_rel,
        } => {
            let sk = match kind {
                LoadKind::I64 => StoreKind::I64,
                LoadKind::F64 => StoreKind::F64,
                LoadKind::F32 if func.is_f32(v) => StoreKind::F32,
                LoadKind::I32 | LoadKind::U32 => StoreKind::I32,
                _ => return None,
            };
            Some((PromoLoc::Ptr { addr, disp, pc_rel }, false, kind, sk))
        }
        Inst::Store {
            addr,
            disp,
            kind,
            volatile: false,
            align: 0,
            pc_rel,
            ..
        } => {
            let lk = match kind {
                StoreKind::I64 => LoadKind::I64,
                StoreKind::F64 => LoadKind::F64,
                StoreKind::F32 => LoadKind::F32,
                StoreKind::I32 => LoadKind::I32,
                _ => return None,
            };
            Some((PromoLoc::Ptr { addr, disp, pc_rel }, true, lk, kind))
        }
        Inst::LoadLocal {
            off,
            disp,
            kind,
            volatile: false,
        } => {
            let sk = match kind {
                LoadKind::I64 => StoreKind::I64,
                LoadKind::F64 => StoreKind::F64,
                LoadKind::F32 if func.is_f32(v) => StoreKind::F32,
                LoadKind::I32 | LoadKind::U32 => StoreKind::I32,
                _ => return None,
            };
            Some((PromoLoc::Local { off, disp }, false, kind, sk))
        }
        Inst::StoreLocal {
            off,
            disp,
            kind,
            volatile: false,
            ..
        } => {
            let lk = match kind {
                StoreKind::I64 => LoadKind::I64,
                StoreKind::F64 => LoadKind::F64,
                StoreKind::F32 => LoadKind::F32,
                StoreKind::I32 => LoadKind::I32,
                _ => return None,
            };
            Some((PromoLoc::Local { off, disp }, true, lk, kind))
        }
        _ => None,
    }
}

/// Whether `val` is already bit-exact for `load_kind` when forwarded across
/// loop iterations without a round-trip through memory.
fn value_matches_kind(func: &FunctionSsa, val: ValueId, kind: LoadKind) -> bool {
    match kind {
        LoadKind::I64 | LoadKind::F64 => true,
        LoadKind::F32 => func.is_f32(val),
        LoadKind::I32 => matches!(
            func.insts.get(val as usize),
            Some(Inst::Extend {
                kind: LoadKind::I32,
                ..
            }) | Some(Inst::Load {
                kind: LoadKind::I32,
                ..
            }) | Some(Inst::LoadLocal {
                kind: LoadKind::I32,
                ..
            })
        ),
        LoadKind::U32 => matches!(
            func.insts.get(val as usize),
            Some(Inst::BinopI {
                op: BinOp::And,
                rhs_imm: 0xffff_ffff,
                ..
            }) | Some(Inst::Load {
                kind: LoadKind::U32,
                ..
            }) | Some(Inst::LoadLocal {
                kind: LoadKind::U32,
                ..
            })
        ),
        _ => false,
    }
}

/// Find single-entry natural loops with alias-proven loop-invariant RMW
/// scalars, ordered innermost-first.
fn plan_rmw(
    func: &FunctionSsa,
    target: Target,
    fixed: FixedRegs,
    objects: &[(i64, i64)],
    cfg: Option<&CfgInfo>,
    weights: &Weights,
    skip_headers: &alloc::collections::BTreeSet<BlockId>,
) -> Vec<RmwLoopPlan> {
    if !has_rmw_candidate(func) || func.insts.iter().any(|i| matches!(i, Inst::BlockAddr(_))) {
        return Vec::new();
    }
    let owned_cfg;
    let cfg = match cfg {
        Some(c) => c,
        None => {
            let cyclic = on_cycles(func);
            if !cyclic.contains(&true) {
                return Vec::new();
            }
            owned_cfg = CfgInfo::build(func, &cyclic);
            &owned_cfg
        }
    };
    let graph = &cfg.graph;
    let idom = &cfg.idom;
    let preds = &cfg.preds;
    let loops = &cfg.loops;
    if loops.is_empty() {
        return Vec::new();
    }
    let bof = block_of(func);
    let nests = &cfg.nests;
    let w = weights_of(func, weights);
    let mut alias = Alias::new(func, objects);
    let cap = register_share(target, fixed).min(6);

    let mut order: Vec<usize> = (0..loops.len()).collect();
    order.sort_by_key(|&i| (core::cmp::Reverse(nests[loops[i].header as usize].len()), i));

    let simple_branch = |t: &Terminator| match *t {
        Terminator::Jmp(_) => true,
        Terminator::Bz {
            target,
            fall_through,
            ..
        }
        | Terminator::Bnz {
            target,
            fall_through,
            ..
        } => target != fall_through,
        _ => false,
    };

    let mut plans = Vec::new();
    for li in order {
        let l = &loops[li];
        let h = l.header;
        if h == 0 || skip_headers.contains(&h) {
            continue;
        }
        let mut ext_preds = Vec::new();
        let mut back_preds = Vec::new();
        for &p in &preds[h as usize] {
            if l.contains(p) {
                back_preds.push(p);
            } else {
                ext_preds.push(p);
            }
        }
        if ext_preds.len() != 1 || back_preds.len() != 1 {
            continue;
        }
        let pre_pred = ext_preds[0];
        let latch = back_preds[0];
        if !simple_branch(&func.blocks[pre_pred as usize].terminator) {
            continue;
        }

        // Collect exits and verify every block in the loop has only simple
        // CFG edges and bounded memory effects.
        let mut exits: Vec<(BlockId, BlockId)> = Vec::new();
        let mut ok = true;
        let mut all_accesses: Vec<(BlockId, ValueId, Access)> = Vec::new();
        for &b in &l.body {
            if !simple_branch(&func.blocks[b as usize].terminator) {
                ok = false;
                break;
            }
            for &s in graph.of(b) {
                if !l.contains(s) {
                    exits.push((b, s));
                }
            }
            for v in func.blocks[b as usize].inst_range.clone() {
                if matches!(
                    func.insts[v as usize],
                    Inst::Call { .. }
                        | Inst::CallExt { .. }
                        | Inst::CallIndirect { .. }
                        | Inst::Load { volatile: true, .. }
                        | Inst::LoadLocal { volatile: true, .. }
                        | Inst::SegLoad { .. }
                        | Inst::SegStore { .. }
                ) {
                    ok = false;
                    break;
                }
                match alias.effect(func, v, b) {
                    Effect::Call(..) | Effect::Unknown => {
                        ok = false;
                        break;
                    }
                    Effect::None | Effect::Write(_) => {}
                }
                if let Some(acc) = alias.access(func, v, b) {
                    all_accesses.push((b, v, acc));
                }
            }
            if !ok {
                break;
            }
        }
        if !ok || exits.is_empty() || all_accesses.len() > MAX_LOOP_WRITES * 2 {
            continue;
        }

        // Check whether a top-tested header (`pre_pred -> header -> (exit | body)`)
        // can be rotated so the entry guard peels into `pre_pred`.
        let rotate_top = if exits.len() == 1
            && exits[0].0 == h
            && matches!(
                func.blocks[pre_pred as usize].terminator,
                Terminator::Jmp(t) if t == h
            )
            && !matches!(func.blocks[h as usize].terminator, Terminator::Jmp(_))
        {
            let exit_blk = exits[0].1;
            let body_entry = graph
                .of(h)
                .iter()
                .copied()
                .find(|&s| s != exit_blk && l.contains(s));
            body_entry.and_then(|be| {
                can_rotate_top_header(func, l, h, pre_pred, latch, be, exit_blk, preds)
                    .then_some((be, exit_blk))
            })
        } else {
            None
        };

        // Group candidate accesses by canonical invariant location.
        type PromoAccessEntry = (BlockId, ValueId, bool, LoadKind, StoreKind);
        let mut groups: alloc::collections::BTreeMap<PromoLoc, Vec<PromoAccessEntry>> =
            alloc::collections::BTreeMap::new();
        for &(b, v, _) in &all_accesses {
            let Some((loc, is_store, lk, sk)) = promo_access(func, v) else {
                continue;
            };
            if let PromoLoc::Ptr { addr, .. } = loc {
                let ab = bof[addr as usize];
                if ab == NO_BLOCK || l.contains(ab) || !dominates(idom, ab, h) {
                    continue;
                }
            }
            groups
                .entry(loc)
                .or_default()
                .push((b, v, is_store, lk, sk));
        }

        let mut cands: Vec<RmwCandidate> = Vec::new();
        let mut chosen_u_blk: Option<BlockId> = None;
        for (loc, mut list) in groups {
            let has_store = list.iter().any(|e| e.2);
            let has_load = list.iter().any(|e| !e.2);
            if !has_load {
                continue;
            }
            let u_blk = list[0].0;
            if list.iter().any(|e| e.0 != u_blk) {
                continue;
            }
            if nests[u_blk as usize].len() != nests[h as usize].len() {
                continue;
            }
            let exec_ok = if let Some((be, _)) = rotate_top {
                u_blk != h && dominates(idom, be, u_blk) && dominates(idom, u_blk, latch)
            } else {
                dominates(idom, u_blk, latch)
                    && exits.iter().all(|&(x, _)| dominates(idom, u_blk, x))
            };
            if !exec_ok {
                continue;
            }
            // Consistent load & store kinds across all accesses of `loc`.
            let load_kind = list.iter().find(|e| !e.2).unwrap().3;
            let store_kind = list.iter().find(|e| e.2).map_or(list[0].4, |e| e.4);
            let kinds_ok = list.iter().all(|&(_, v, is_store, lk, sk)| {
                if is_store {
                    let val = match func.insts[v as usize] {
                        Inst::Store { value, .. } | Inst::StoreLocal { value, .. } => value,
                        _ => return false,
                    };
                    sk == store_kind && value_matches_kind(func, val, load_kind)
                } else {
                    lk == load_kind && sk == store_kind
                }
            });
            if !kinds_ok {
                continue;
            }
            // Every other memory access in the loop must be proven disjoint
            // (for read-only candidates, only other writes matter).
            let anchor = list[0].1;
            let Some(cand_acc) = alias.access(func, anchor, u_blk) else {
                continue;
            };
            let my_ids: alloc::collections::BTreeSet<ValueId> = list.iter().map(|e| e.1).collect();
            let disjoint = all_accesses.iter().all(|(ob, ov, oacc)| {
                if my_ids.contains(ov) {
                    return true;
                }
                if !has_store && matches!(alias.effect(func, *ov, *ob), Effect::None) {
                    return true;
                }
                alias.disjoint(func, &cand_acc.clone().at(*ob), oacc)
            });
            if !disjoint {
                continue;
            }
            list.sort_by_key(|e| e.1);
            let wb_weight: u64 = if has_store {
                exits
                    .iter()
                    .map(|&(_, e)| w[e as usize].min(w[pre_pred as usize]))
                    .sum()
            } else {
                0
            };
            let saved = w[u_blk as usize].saturating_mul(list.len() as u64);
            let overhead = w[pre_pred as usize].saturating_add(wb_weight);
            if saved <= overhead {
                continue;
            }
            if let Some(prev_u) = chosen_u_blk
                && prev_u != u_blk
            {
                continue;
            }
            chosen_u_blk = Some(u_blk);
            cands.push(RmwCandidate {
                loc,
                load_kind,
                store_kind,
                is_f32: load_kind == LoadKind::F32,
                has_store,
                accesses: list.into_iter().map(|e| (e.1, e.2)).collect(),
                profit: saved - overhead,
            });
        }
        // Only run when at least one RMW (or guarded pointer load) qualifies.
        if cands.is_empty() || !cands.iter().any(|c| c.has_store) {
            continue;
        }
        cands.sort_by(|a, b| {
            b.has_store
                .cmp(&a.has_store)
                .then(b.profit.cmp(&a.profit))
                .then(a.loc.cmp(&b.loc))
        });
        cands.truncate(cap);
        plans.push(RmwLoopPlan {
            header: h,
            pre_pred,
            latch,
            u_blk: chosen_u_blk.unwrap(),
            exits,
            rotate_top,
            candidates: cands,
        });
    }
    plans
}

/// Whether top-tested header `h` has a pure loop test that can be peeled into
/// `pre_pred` without affecting values live outside the loop. Rotated, `h`
/// runs after the body, so no other block may read a value `h` computes and
/// no phi of `h` may take its back value from `h`.
#[allow(clippy::too_many_arguments)]
fn can_rotate_top_header(
    func: &FunctionSsa,
    l: &crate::badc_codegen::passes::layout::NaturalLoop,
    h: BlockId,
    pre_pred: BlockId,
    latch: BlockId,
    body_entry: BlockId,
    exit_blk: BlockId,
    preds: &Preds,
) -> bool {
    if preds[body_entry as usize].len() != 1 || body_entry == h {
        return false;
    }
    // Keep exit phis untouched.
    for v in func.blocks[exit_blk as usize].inst_range.clone() {
        if let Inst::Phi { incoming, .. } = &func.insts[v as usize]
            && incoming.iter().any(|&(p, _)| p == h)
        {
            return false;
        }
    }
    let h_range = func.blocks[h as usize].inst_range.clone();
    let mut h_phis: alloc::collections::BTreeSet<ValueId> = alloc::collections::BTreeSet::new();
    for v in h_range.clone() {
        match &func.insts[v as usize] {
            Inst::Phi { incoming, .. } => {
                if incoming.len() != 2
                    || !incoming.iter().any(|&(p, _)| p == pre_pred)
                    || !incoming.iter().any(|&(p, _)| p == latch)
                {
                    return false;
                }
                h_phis.insert(v);
            }
            Inst::Imm(_) | Inst::Undef | Inst::Extend { .. } | Inst::Neg(_) | Inst::Copy { .. } => {
            }
            Inst::Binop { op, .. } | Inst::BinopI { op, .. }
                if !matches!(op, BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu)
                    && (!func.fenv_access || !crate::badc_codegen::ir::is_fp_arith_op(*op)) => {}
            _ => return false,
        }
    }
    for &p in &h_phis {
        if let Inst::Phi { incoming, .. } = &func.insts[p as usize]
            && let Some(&(_, back_v)) = incoming.iter().find(|&&(pr, _)| pr == latch)
            && h_range.contains(&back_v)
        {
            return false;
        }
    }
    // A loop block other than `h` reads `h`'s phis, which move to
    // `body_entry`, and nothing else of `h`; a block outside the loop reads
    // nothing of `h`.
    for (b, blk) in func.blocks.iter().enumerate() {
        if b as BlockId == h {
            continue;
        }
        let inside = l.contains(b as BlockId);
        let mut bad_read = false;
        let mut check = |o: ValueId| {
            bad_read |= h_range.contains(&o) && !(inside && h_phis.contains(&o));
        };
        for v in blk.inst_range.clone() {
            func.insts[v as usize].for_each_operand(&mut check);
        }
        blk.terminator.for_each_operand(&mut check);
        if bad_read {
            return false;
        }
    }
    true
}

fn retarget_edge(term: &mut Terminator, from: BlockId, to: BlockId) {
    match term {
        Terminator::Jmp(t) if *t == from => *t = to,
        Terminator::Bz {
            target,
            fall_through,
            ..
        }
        | Terminator::Bnz {
            target,
            fall_through,
            ..
        } => {
            if *target == from {
                *target = to;
            }
            if *fall_through == from {
                *fall_through = to;
            }
        }
        _ => {}
    }
}

fn retarget_phi_pred(func: &mut FunctionSsa, blk: BlockId, old_pred: BlockId, new_pred: BlockId) {
    let range = func.blocks[blk as usize].inst_range.clone();
    for v in range {
        if let Inst::Phi { incoming, .. } = &mut func.insts[v as usize] {
            for (p, _) in incoming.iter_mut() {
                if *p == old_pred {
                    *p = new_pred;
                }
            }
        }
    }
}

/// Apply one loop's RMW promotions, returning `(phi_ids, total_profit)`.
fn apply_rmw_loop(func: &mut FunctionSsa, plan: &RmwLoopPlan) -> (Vec<ValueId>, u64) {
    let old_n = func.blocks.len();
    let mut id_map: Vec<ValueId> = (0..func.insts.len() as ValueId).collect();
    let apply_remap = |id_map: &mut [ValueId], remap: &[ValueId]| {
        for slot in id_map.iter_mut() {
            if *slot != NO_VALUE {
                *slot = remap[*slot as usize];
            }
        }
    };

    // 1. Preheader & exit blocks (plus top-test rotation when `rotate_top` is set).
    let (rot_header, rot_latch, pre_blk, new_pre, wb_targets, new_wbs) =
        if let Some((body_entry, exit_blk)) = plan.rotate_top {
            let h = plan.header;
            let b_pre = func.blocks.len() as BlockId;
            let end = func.insts.len() as u32;
            func.push_block_in_scope_of(
                Block {
                    start_pc: 0,
                    inst_range: end..end,
                    terminator: Terminator::Jmp(body_entry),
                    term_src: Default::default(),
                },
                plan.pre_pred,
            );
            let b_wb = func.blocks.len() as BlockId;
            func.push_block_in_scope_of(
                Block {
                    start_pc: 0,
                    inst_range: end..end,
                    terminator: Terminator::Jmp(exit_blk),
                    term_src: Default::default(),
                },
                h,
            );

            // Collect `h`'s phis and non-phi test instructions.
            let h_range = func.blocks[h as usize].inst_range.clone();
            let mut h_phis: Vec<(ValueId, ValueId, ValueId, LoadKind, bool)> = Vec::new();
            let mut h_non_phis: Vec<ValueId> = Vec::new();
            for v in h_range.clone() {
                if let Inst::Phi { incoming, kind } = &func.insts[v as usize] {
                    let init_v = incoming
                        .iter()
                        .find(|&&(p, _)| p == plan.pre_pred)
                        .unwrap()
                        .1;
                    let back_v = incoming.iter().find(|&&(p, _)| p == plan.latch).unwrap().1;
                    h_phis.push((v, init_v, back_v, *kind, func.is_f32(v)));
                } else {
                    h_non_phis.push(v);
                }
            }

            // Clone `h`'s non-phi test into `pre_pred`, substituting each `h` phi
            // with its `pre_pred` incoming value.
            let mut sub_pre: HashMap<ValueId, ValueId> =
                h_phis.iter().map(|&(p, init_v, ..)| (p, init_v)).collect();
            let pre_pred_at = {
                let r = &func.blocks[plan.pre_pred as usize].inst_range;
                if r.is_empty() {
                    At::Empty(plan.pre_pred)
                } else {
                    At::After(r.end - 1)
                }
            };
            let n_before = func.insts.len() as ValueId;
            let mut guard_ins: Vec<Insertion> = Vec::with_capacity(h_non_phis.len());
            for &v in &h_non_phis {
                let mut inst = func.insts[v as usize].clone();
                inst.for_each_operand_mut(|o| {
                    if let Some(&r) = sub_pre.get(o) {
                        *o = r;
                    }
                });
                let new_prov = n_before + guard_ins.len() as ValueId;
                sub_pre.insert(v, new_prov);
                guard_ins.push(Insertion {
                    at: pre_pred_at,
                    inst,
                    is_f32: func.is_f32(v),
                    copy_of: Some(v),
                });
            }
            let orig_h_term = func.blocks[h as usize].terminator;
            let rw_guard = super::tape::insert(func, &guard_ins);
            apply_remap(&mut id_map, &rw_guard.remap);
            let mut guard_term = orig_h_term;
            // Remap guard terminator condition to the cloned instruction in `pre_pred`.
            let resolve_guard = |old_v: ValueId| -> ValueId {
                if let Some(&mapped) = sub_pre.get(&old_v) {
                    if mapped >= n_before {
                        rw_guard.ids[(mapped - n_before) as usize]
                    } else {
                        rw_guard.remap[mapped as usize]
                    }
                } else {
                    rw_guard.remap[old_v as usize]
                }
            };
            match &mut guard_term {
                Terminator::Bz {
                    cond,
                    target,
                    fall_through,
                }
                | Terminator::Bnz {
                    cond,
                    target,
                    fall_through,
                } => {
                    *cond = resolve_guard(*cond);
                    if *target == body_entry {
                        *target = b_pre;
                    }
                    if *fall_through == body_entry {
                        *fall_through = b_pre;
                    }
                }
                _ => unreachable!(),
            }
            func.blocks[plan.pre_pred as usize].terminator = guard_term;
            retarget_edge(&mut func.blocks[h as usize].terminator, exit_blk, b_wb);

            // Move `h`'s phis into `body_entry` as `Phi [b_pre: init, h: back]`,
            // redirect `h`'s own test to `back`, and retire the old phis in `h`.
            let be_at = {
                let r = &func.blocks[body_entry as usize].inst_range;
                if r.is_empty() {
                    At::Empty(body_entry)
                } else {
                    At::Before(r.start)
                }
            };
            let move_ins: Vec<Insertion> = h_phis
                .iter()
                .map(|&(_, init_v, back_v, kind, is_f32)| Insertion {
                    at: be_at,
                    inst: Inst::Phi {
                        incoming: alloc::vec![
                            (b_pre, id_map[init_v as usize]),
                            (h, id_map[back_v as usize]),
                        ],
                        kind,
                    },
                    is_f32,
                    copy_of: None,
                })
                .collect();
            let rw_move = super::tape::insert(func, &move_ins);
            apply_remap(&mut id_map, &rw_move.remap);

            // Inside `h`, old phis resolve to `back_v`; elsewhere they resolve to `new_be_phi`.
            let h_now = func.blocks[h as usize].inst_range.clone();
            let mut h_sub: HashMap<ValueId, ValueId> = HashMap::default();
            let mut body_redirect = vec![NO_VALUE; func.insts.len()];
            for (k, &(old_p, _, back_v, ..)) in h_phis.iter().enumerate() {
                let cur_p = id_map[old_p as usize];
                let cur_back = id_map[back_v as usize];
                h_sub.insert(cur_p, cur_back);
                body_redirect[cur_p as usize] = rw_move.ids[k];
            }
            for v in h_now.clone() {
                func.insts[v as usize].for_each_operand_mut(|o| {
                    if let Some(&b) = h_sub.get(o) {
                        *o = b;
                    }
                });
            }
            func.blocks[h as usize]
                .terminator
                .for_each_operand_mut(|o| {
                    if let Some(&b) = h_sub.get(o) {
                        *o = b;
                    }
                });
            redirect_uses(func, &body_redirect);
            for &(old_p, ..) in &h_phis {
                func.insts[id_map[old_p as usize] as usize] = Inst::Undef;
            }

            (
                body_entry,
                h,
                b_pre,
                Some((body_entry, b_pre)),
                alloc::vec![b_wb],
                alloc::vec![(h, b_wb)],
            )
        } else {
            let graph = SuccGraph::current(func);
            let preds = graph.preds();
            let (pre_blk, new_pre) = if matches!(
                func.blocks[plan.pre_pred as usize].terminator,
                Terminator::Jmp(t) if t == plan.header
            ) {
                (plan.pre_pred, None)
            } else {
                let b_pre = func.blocks.len() as BlockId;
                let end = func.insts.len() as u32;
                func.push_block_in_scope_of(
                    Block {
                        start_pc: 0,
                        inst_range: end..end,
                        terminator: Terminator::Jmp(plan.header),
                        term_src: Default::default(),
                    },
                    plan.pre_pred,
                );
                retarget_edge(
                    &mut func.blocks[plan.pre_pred as usize].terminator,
                    plan.header,
                    b_pre,
                );
                retarget_phi_pred(func, plan.header, plan.pre_pred, b_pre);
                (b_pre, Some((plan.header, b_pre)))
            };
            let mut wb_targets: Vec<BlockId> = Vec::with_capacity(plan.exits.len());
            let mut new_wbs: Vec<(BlockId, BlockId)> = Vec::new();
            for &(x, e) in &plan.exits {
                if preds[e as usize].len() == 1 {
                    wb_targets.push(e);
                } else {
                    let b_wb = func.blocks.len() as BlockId;
                    let end = func.insts.len() as u32;
                    func.push_block_in_scope_of(
                        Block {
                            start_pc: 0,
                            inst_range: end..end,
                            terminator: Terminator::Jmp(e),
                            term_src: Default::default(),
                        },
                        x,
                    );
                    retarget_edge(&mut func.blocks[x as usize].terminator, e, b_wb);
                    retarget_phi_pred(func, e, x, b_wb);
                    wb_targets.push(b_wb);
                    new_wbs.push((x, b_wb));
                }
            }
            (
                plan.header,
                plan.latch,
                pre_blk,
                new_pre,
                wb_targets,
                new_wbs,
            )
        };

    // 2. Insert initial loads in `pre_blk`.
    let pre_at = {
        let r = &func.blocks[pre_blk as usize].inst_range;
        if r.is_empty() {
            At::Empty(pre_blk)
        } else {
            At::After(r.end - 1)
        }
    };
    let pre_ins: Vec<Insertion> = plan
        .candidates
        .iter()
        .map(|c| {
            let needs_init = !c.accesses[0].1;
            let inst = if !needs_init {
                Inst::Imm(0)
            } else {
                match c.loc {
                    PromoLoc::Ptr { addr, disp, pc_rel } => Inst::Load {
                        addr: id_map[addr as usize],
                        disp,
                        kind: c.load_kind,
                        volatile: false,
                        align: 0,
                        pc_rel,
                    },
                    PromoLoc::Local { off, disp } => Inst::LoadLocal {
                        off,
                        disp,
                        kind: c.load_kind,
                        volatile: false,
                    },
                }
            };
            Insertion {
                at: pre_at,
                inst,
                is_f32: c.is_f32,
                copy_of: None,
            }
        })
        .collect();
    let rw_pre = super::tape::insert(func, &pre_ins);
    apply_remap(&mut id_map, &rw_pre.remap);

    // 3. Insert header `Phi`s at the top of `rot_header` for RMW candidates.
    let phi_at = {
        let r = &func.blocks[rot_header as usize].inst_range;
        if r.is_empty() {
            At::Empty(rot_header)
        } else {
            At::Before(r.start)
        }
    };
    let mut rmw_phi_pos: Vec<Option<usize>> = Vec::with_capacity(plan.candidates.len());
    let mut phi_ins: Vec<Insertion> = Vec::new();
    for (k, c) in plan.candidates.iter().enumerate() {
        if c.has_store {
            rmw_phi_pos.push(Some(phi_ins.len()));
            phi_ins.push(Insertion {
                at: phi_at,
                inst: Inst::Phi {
                    incoming: alloc::vec![(pre_blk, rw_pre.ids[k]), (rot_latch, NO_VALUE)],
                    kind: c.load_kind,
                },
                is_f32: c.is_f32,
                copy_of: None,
            });
        } else {
            rmw_phi_pos.push(None);
        }
    }
    let rw_phi = super::tape::insert(func, &phi_ins);
    apply_remap(&mut id_map, &rw_phi.remap);

    // 4. Walk `u_blk` accesses in tape order: forward loads to current value,
    // update current value on stores, and retire the original memory ops.
    let mut cur: Vec<ValueId> = (0..plan.candidates.len())
        .map(|k| match rmw_phi_pos[k] {
            Some(pos) => rw_phi.ids[pos],
            None => rw_phi.remap[rw_pre.ids[k] as usize],
        })
        .collect();
    let mut access_map: HashMap<ValueId, (usize, bool)> = HashMap::default();
    for (k, c) in plan.candidates.iter().enumerate() {
        for &(old_v, is_store) in &c.accesses {
            access_map.insert(id_map[old_v as usize], (k, is_store));
        }
    }
    let mut redirect = vec![NO_VALUE; func.insts.len()];
    let mut to_undef: Vec<ValueId> = Vec::new();
    let u_range = func.blocks[plan.u_blk as usize].inst_range.clone();
    for v in u_range {
        let Some(&(k, is_store)) = access_map.get(&v) else {
            continue;
        };
        if !is_store {
            redirect[v as usize] = cur[k];
            to_undef.push(v);
        } else {
            let mut val = match func.insts[v as usize] {
                Inst::Store { value, .. } | Inst::StoreLocal { value, .. } => value,
                _ => unreachable!(),
            };
            while redirect[val as usize] != NO_VALUE {
                val = redirect[val as usize];
            }
            redirect[v as usize] = val;
            cur[k] = val;
            to_undef.push(v);
        }
    }
    for (k, pos) in rmw_phi_pos.iter().enumerate() {
        if let Some(pos) = *pos
            && let Inst::Phi { incoming, .. } = &mut func.insts[rw_phi.ids[pos] as usize]
        {
            incoming[1].1 = cur[k];
        }
    }
    redirect_uses(func, &redirect);
    for v in to_undef {
        func.insts[v as usize] = Inst::Undef;
    }

    // 5. Emit writeback stores on every exit edge for RMW candidates.
    let mut wb_ins: Vec<Insertion> = Vec::new();
    for &wb in &wb_targets {
        let r = func.blocks[wb as usize].inst_range.clone();
        let at = if r.is_empty() {
            At::Empty(wb)
        } else {
            match r
                .clone()
                .find(|&v| !matches!(func.insts[v as usize], Inst::Phi { .. }))
            {
                Some(first) => At::Before(first),
                None => At::After(r.end - 1),
            }
        };
        for (k, c) in plan.candidates.iter().enumerate() {
            if !c.has_store {
                continue;
            }
            let inst = match c.loc {
                PromoLoc::Ptr { addr, disp, pc_rel } => Inst::Store {
                    addr: id_map[addr as usize],
                    disp,
                    value: cur[k],
                    kind: c.store_kind,
                    volatile: false,
                    align: 0,
                    pc_rel,
                },
                PromoLoc::Local { off, disp } => Inst::StoreLocal {
                    off,
                    disp,
                    value: cur[k],
                    kind: c.store_kind,
                    volatile: false,
                    nsw: false,
                },
            };
            wb_ins.push(Insertion {
                at,
                inst,
                is_f32: c.is_f32,
                copy_of: None,
            });
        }
    }
    wb_ins.sort_by_key(|i| i.at.order(&func.blocks));
    let rw_wb = super::tape::insert(func, &wb_ins);
    let tracked_vals: Vec<ValueId> = (0..plan.candidates.len())
        .map(|k| {
            let v = match rmw_phi_pos[k] {
                Some(pos) => rw_phi.ids[pos],
                None => rw_phi.remap[rw_pre.ids[k] as usize],
            };
            rw_wb.remap[v as usize]
        })
        .collect();

    // 6. The header's new phis make a conditional latch edge critical: split
    // it. Splice the new blocks next to `rot_header`, the latch and the exit
    // blocks so fallthrough chains stay branch-free.
    let split = crate::badc_codegen::passes::split_crit_edges::split(func);
    if new_pre.is_some() || !new_wbs.is_empty() || !split.is_empty() {
        let mut order: Vec<BlockId> = Vec::with_capacity(func.blocks.len());
        let mut place = |b: BlockId| {
            order.push(b);
            order.extend(split.iter().filter(|e| e.0 == b).map(|e| e.1));
        };
        for b in 0..old_n as BlockId {
            if let Some((h, b_pre)) = new_pre
                && b == h
            {
                place(b_pre);
            }
            place(b);
            for &(x, b_wb) in &new_wbs {
                if b == x {
                    place(b_wb);
                }
            }
        }
        debug_assert_eq!(order.len(), func.blocks.len());
        debug_assert_eq!(order[0], 0);
        crate::badc_codegen::passes::remap_blocks::permute_blocks(func, &order);
    }

    let profit: u64 = plan.candidates.iter().map(|c| c.profit).sum();
    (tracked_vals, profit)
}

/// Promote alias-proven loop-invariant RMW scalars into header `Phi`s with
/// guarded preheader loads and exit-edge writebacks, gated on allocation cost.
fn promote_rmw(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    mut alloc: Allocation,
    objects: &[(i64, i64)],
    initial_cfg: &CfgInfo,
    weights: &Weights,
) -> Allocation {
    let target = cx.target;
    if initial_cfg.loops.is_empty() || !has_rmw_candidate(func) {
        return alloc;
    }
    let fixed = super::emit_common::fixed_for_function(func, target, cx.fixed);
    let mut skip_headers = alloc::collections::BTreeSet::new();
    // An accepted plan adds blocks, after which neither the caller's CFG
    // analysis nor its block weights describe the function.
    let mut rebuilt: Option<Weights> = None;
    'outer: for _ in 0..8 {
        let plans = plan_rmw(
            func,
            target,
            fixed,
            objects,
            rebuilt.is_none().then_some(initial_cfg),
            rebuilt.as_ref().unwrap_or(weights),
            &skip_headers,
        );
        if plans.is_empty() {
            break;
        }
        for mut plan in plans {
            let cur_cost = placement_cost(func, &alloc, target);
            let mut accepted = false;
            let attempts = if one_trial(func) { 1 } else { 3 };
            for _ in 0..attempts {
                if plan.candidates.is_empty() {
                    break;
                }
                let saved = func.clone();
                let (phi_ids, profit) = apply_rmw_loop(func, &plan);
                let alt = super::reg_alloc::allocate_in(func, cx);
                let spilled: Vec<bool> = phi_ids
                    .iter()
                    .map(|&p| matches!(alt.places[p as usize], Place::Spill(_)))
                    .collect();
                if !spilled.contains(&true)
                    && placement_cost(func, &alt, target) < cur_cost.saturating_add(profit)
                {
                    alloc = alt;
                    accepted = true;
                    rebuilt = Some(Weights::new());
                    break;
                }
                *func = saved;
                if spilled.contains(&true) && spilled.contains(&false) {
                    let mut keep = spilled.into_iter();
                    plan.candidates.retain(|_| !keep.next().unwrap_or(true));
                } else {
                    break;
                }
            }
            if accepted {
                continue 'outer;
            }
            skip_headers.insert(plan.header);
        }
        break;
    }
    alloc
}

/// On AArch64, the copies [`plan_of`] places for frame addresses and
/// floating constants, past the plans above and kept when the allocation
/// costs no more than `alloc`: a plan of their own, so they never cost the
/// others their place, and one the operands of the arithmetic
/// [`hoist_pure`] moves may then be defined ahead of.
fn hoist_frame_values(
    func: &mut FunctionSsa,
    cx: super::selection::Context<'_>,
    alloc: Allocation,
    cfg: &CfgInfo,
    preplanned: Option<Vec<Hoist>>,
    weights: &Weights,
) -> (Allocation, bool) {
    let target = cx.target;
    if !target.is_aarch64() {
        return (alloc, false);
    }
    let fixed = super::emit_common::fixed_for_function(func, target, cx.fixed);
    let hoists =
        preplanned.unwrap_or_else(|| plan_of(func, target, fixed, true, &cfg.dest, weights));
    if hoists.is_empty() {
        return (alloc, false);
    }
    match try_hoist_materials(func, cx, &hoists, &alloc, &cfg.dest) {
        Some((_, alt, _)) => (alt, true),
        None => (alloc, false),
    }
}

#[cfg(test)]
mod tests;
