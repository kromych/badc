//! Dominator-scoped common-subexpression elimination for pure
//! arithmetic and address values, gated on register pressure.
//!
//! The builder's value cache (`ssa/build.rs`) merges duplicates inside a
//! block and resets at block boundaries, so a computation repeated in a
//! dominated block survives to emit; the inliner's splices add more.
//! This pass numbers pure values over the dominator tree and redirects a
//! duplicate's consumers to the dominating leader. A data, code or TLS
//! address is keyed with the cross-unit symbol it binds to, if any: two
//! such with one layout key and different symbols are different values.
//!
//! A merge trades a recomputation for a live range covering the region
//! between leader and duplicate -- the blocks backward-reachable from
//! the duplicate up to the leader's block, so the whole loop body when
//! the duplicate sits in a loop the leader is outside of. It is taken
//! only when the region's peak live-value count plus the leader and a
//! headroom fits the register bank, the count at any call in the region
//! fits the callee-saved bank (where a range spanning a call must go),
//! and no block of the region nests deeper in a loop than the duplicate.
//! The headroom widens as what the merge removes gets cheaper to
//! recompute -- the duplicate and the values that only it reads -- and is
//! widest for the operand-free values, which rematerialize anywhere. The
//! last duplicate is taken first, so an expression comes ahead of its
//! parts.
//!
//! Inside a block the region ends sooner if an operand of what the merge
//! removes was alive to its last use there: from the last use that is left
//! on, the leader has the operand's place.
//!
//! A region holding a call is taken only from inside a loop. The
//! callee-saved register such a range needs is saved by the prologue and
//! restored by every return, so the merge bills every call of the
//! function -- including the calls whose path never reaches the
//! duplicate -- for a recomputation it removes once. Only a duplicate
//! that runs per iteration repays that.
//!
//! A call whose arguments determine its value (`determined`) goes wherever
//! an equal one is ahead of it: keeping the value costs less than a call.
//!
//! Not numbered: values with no consumers, comparisons a branch consumes
//! alone (a second use costs them the flag-branch fusion), memory reads
//! (no aliasing analysis here), and phis.
//!
//! Determinism: a fixed dominator-tree DFS fills the leader map and a
//! tape-order rewrite consumes it, so no hash order reaches the output.

use super::determined::Determined;
use crate::badc_codegen::ir::{
    BinOp, BitCountOp, Block, BlockId, FpCastKind, FunctionSsa, Inst, LoadKind, Marks, NO_VALUE,
    Terminator, ValueId, VecBits, is_comparison_op,
};
use crate::badc_codegen::ssa::operands::{
    compute_use_counts, follow_redirects, for_each_operand, operands_read, reads_operands,
};
use crate::badc_codegen::ssa::pressure::{FP, GPR, Regions, pressure};
use crate::badc_codegen::ssa::reg_alloc::{BankCapacity, produces_fp_result};
use crate::hash::HashMap;
use alloc::vec::Vec;
use core::ops::Range;

const NO_BLOCK: BlockId = BlockId::MAX;
/// Value-number key over leader-resolved operands: equal keys, equal
/// values. Every variant but the addresses, which carry their bound
/// symbol, carries the value's [`Marks`], which are part of its identity
/// and which the operands do not fix. A division marked 32-bit keys as
/// `NarrowDiv` instead, over the sources its operands renormalize.
#[derive(PartialEq, Eq, Hash, Clone, Copy)]
pub(crate) enum Key {
    Imm(i64, Marks),
    LocalAddr(i64, Marks),
    ImmData(i64, u32),
    ImmCode(usize, u32),
    TlsAddr(i64, u32),
    Binop(BinOp, ValueId, ValueId, Marks),
    BinopI(BinOp, ValueId, i64, Marks),
    NarrowDiv(BinOp, ValueId, ValueId),
    NarrowDivI(BinOp, ValueId, i64),
    Extend(ValueId, LoadKind, Marks),
    Bswap(ValueId, u8, Marks),
    BitCount(BitCountOp, ValueId, u8, Marks),
    Neg(ValueId, Marks),
    Fneg(ValueId, Marks),
    FpCast(FpCastKind, ValueId, Marks),
    /// [`Inst::is_fp_unary`], by its kind.
    FpUnary(i64, ValueId, Marks),
    Fma(ValueId, ValueId, ValueId, bool, bool, Marks),
    MulAdd(ValueId, ValueId, ValueId, bool, Marks),
    ShiftOp(BinOp, ValueId, ValueId, BinOp, u8, Marks),
    BitField(ValueId, u8, u8, bool, Marks),
    Udiv128(ValueId, ValueId, ValueId, Marks),
    // A splat of a value by its lane width and vector width.
    VecSplat(ValueId, u8, u8),
    VecConst(VecBits, u8),
    PureAsm(u32, [ValueId; 4], u8, Marks),
    /// The entry of the callee and the arguments, by their low words where
    /// the callee reads no more.
    Call(u32, [ValueId; 4], u8),
}

/// What a function's keys read besides each instruction and its marks.
pub(crate) struct KeyInputs {
    /// The symbol an address-materializing value is bound to.
    bound: HashMap<ValueId, u32>,
    /// Per value, the source a renormalization keeps the low word of and
    /// whether it zero-extends: a 32-bit division keys on either.
    bare: Vec<(ValueId, bool)>,
    /// Interned pure-inline-asm descriptor id for eligible `Inst::InlineAsm`.
    pure_asm: HashMap<ValueId, u32>,
    /// The entries of the callees whose arguments determine the value.
    calls: HashMap<ValueId, usize>,
}

impl KeyInputs {
    pub(crate) fn new(func: &FunctionSsa, calls: Vec<(ValueId, usize)>) -> Self {
        let bound = (func.extern_imm_data_refs.iter())
            .chain(&func.extern_imm_code_refs)
            .chain(&func.extern_tls_refs)
            .copied()
            .collect();
        let zext = |k: i64| k == u32::MAX as i64;
        let mut pure_asm: HashMap<ValueId, u32> = HashMap::default();
        let mut asm_specs: HashMap<&crate::badc_codegen::ir::AsmBlock, u32> = HashMap::default();
        for (i, inst) in func.insts.iter().enumerate() {
            if let Inst::InlineAsm { asm, args } = inst
                && asm.is_pure_value()
                && args.len() <= 4
                && !asm.operands.iter().any(|o| {
                    matches!(
                        o.constraint,
                        crate::badc_codegen::ir::AsmConstraint::Flags(_)
                    )
                })
            {
                let next = asm_specs.len() as u32;
                let id = *asm_specs.entry(asm.as_ref()).or_insert(next);
                pure_asm.insert(i as ValueId, id);
            }
        }
        let bare = (func.insts.iter().enumerate())
            .map(|(i, inst)| {
                let strip = match inst {
                    Inst::BinopI {
                        op: BinOp::And,
                        lhs,
                        rhs_imm,
                    } => (*rhs_imm as u32 == u32::MAX).then_some((*lhs, zext(*rhs_imm))),
                    Inst::Binop {
                        op: BinOp::And,
                        lhs,
                        rhs,
                    } => match (&func.insts[*lhs as usize], &func.insts[*rhs as usize]) {
                        (Inst::Imm(k), _) if *k as u32 == u32::MAX => Some((*rhs, zext(*k))),
                        (_, Inst::Imm(k)) if *k as u32 == u32::MAX => Some((*lhs, zext(*k))),
                        _ => None,
                    },
                    Inst::Extend {
                        value,
                        kind: LoadKind::I32,
                        ..
                    } => Some((*value, false)),
                    _ => None,
                };
                strip.unwrap_or((i as ValueId, false))
            })
            .collect();
        KeyInputs {
            bound,
            bare,
            pure_asm,
            calls: calls.into_iter().collect(),
        }
    }

    /// The key of `v` over `leaders`, which names for each value the one it
    /// is equal to; `None` for an instruction that has no value number.
    pub(crate) fn key(&self, func: &FunctionSsa, v: ValueId, leaders: &[ValueId]) -> Option<Key> {
        let sym = self.bound.get(&v).copied().unwrap_or(u32::MAX);
        let inst = func.insts.get(v as usize)?;
        if let Inst::InlineAsm { args, .. } = inst {
            let spec = *self.pure_asm.get(&v)?;
            let mut resolved = [NO_VALUE; 4];
            for (slot, &a) in resolved.iter_mut().zip(args.iter()) {
                *slot = if a == NO_VALUE {
                    NO_VALUE
                } else {
                    resolve_vn(leaders, a)
                };
            }
            return Some(Key::PureAsm(
                spec,
                resolved,
                args.len() as u8,
                func.marks(v),
            ));
        }
        if let Inst::Call { call, .. } = inst {
            let entry = *self.calls.get(&v)?;
            let mut args = [NO_VALUE; 4];
            for (i, (slot, &arg)) in args.iter_mut().zip(&call.args).enumerate() {
                let leader = resolve_vn(leaders, arg);
                *slot = match self.bare.get(leader as usize) {
                    Some(&(low, _)) if call.low_word_args >> i & 1 != 0 => low,
                    _ => leader,
                };
            }
            let is_whole = call.args.len() <= args.len();
            return is_whole.then_some(Key::Call(entry as u32, args, call.args.len() as u8));
        }
        key_of(inst, leaders, func.marks(v), sym, &self.bare)
    }

    fn is_numbered(&self, func: &FunctionSsa, v: ValueId) -> bool {
        func.is_pure(&func.insts[v as usize]) || self.calls.contains_key(&v)
    }
}

pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    limits: crate::badc_codegen::ssa::pressure::Limits,
    determined: &Determined,
) {
    // A value extended across a `__try` region boundary would be read where
    // an exception left it unset.
    crate::badc_codegen::ssa::pool::for_each_mut(funcs, |func| {
        if func.has_seh() {
            return;
        }
        run_one(func, limits.of(func), determined.calls(func));
    });
}

/// `a op b == b op a` for integer arithmetic and equality (C99 6.5.5,
/// 6.5.9, 6.5.10-12). The FP kinds keep their operand order.
fn commutative_int(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add | BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Eq | BinOp::Ne
    )
}

fn remat_cost(inst: &Inst) -> u32 {
    match inst {
        Inst::Imm(k) => {
            if (-0x8000..0x10000).contains(k) {
                1
            } else {
                2
            }
        }
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => match op {
            BinOp::Mul => 3,
            BinOp::Div | BinOp::Mod | BinOp::Divu | BinOp::Modu => 12,
            BinOp::Fdiv => 8,
            BinOp::Fadd | BinOp::Fsub | BinOp::Fmul | BinOp::FmulContractible => 3,
            _ => 1,
        },
        Inst::Fma { .. } | Inst::MulAdd { .. } | Inst::FpCast { .. } | Inst::BitCount { .. } => 3,
        Inst::Udiv128 { .. } => 12,
        Inst::Intrinsic { .. } => 8,
        Inst::InlineAsm { .. } => 4,
        _ => 1,
    }
}

/// Free registers a merge must leave, capped so a small bank still merges;
/// `saved` is the [`remat_cost`] of all that the merge leaves without a reader.
fn headroom(inst: &Inst, saved: u32, capacity: u32) -> u32 {
    let want = match saved {
        _ if is_operand_free(inst) => 4,
        0..=2 => 2,
        3..=7 => 1,
        _ => 0,
    };
    want.min(capacity / 3)
}

fn is_operand_free(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Imm(_) | Inst::LocalAddr(_) | Inst::ImmData(_) | Inst::ImmCode(_) | Inst::TlsAddr(_)
    )
}

/// Values a `Bz` / `Bnz` consumes alone, through the zero-test chain
/// `constfold_branch::strip_zero_test_conds` strips: the allocator
/// fuses such a comparison into the branch.
fn branch_pinned(func: &FunctionSsa, use_counts: &[u32]) -> Vec<bool> {
    let n = func.insts.len();
    let mut pinned = alloc::vec![false; n];
    for blk in &func.blocks {
        let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) = blk.terminator else {
            continue;
        };
        let mut v = cond;
        for _ in 0..n {
            if v == NO_VALUE || v as usize >= n || use_counts[v as usize] != 1 {
                break;
            }
            let (op, lhs) = match &func.insts[v as usize] {
                Inst::Binop { op, lhs, rhs }
                    if matches!(func.insts.get(*rhs as usize), Some(Inst::Imm(0))) =>
                {
                    (*op, Some(*lhs))
                }
                Inst::BinopI {
                    op,
                    lhs,
                    rhs_imm: 0,
                } => (*op, Some(*lhs)),
                Inst::Binop { op, .. } | Inst::BinopI { op, .. } => (*op, None),
                _ => break,
            };
            if !is_comparison_op(op) {
                break;
            }
            if blk.inst_range.contains(&v) {
                pinned[v as usize] = true;
            }
            match (op, lhs) {
                (BinOp::Eq | BinOp::Ne, Some(next)) => v = next,
                _ => break,
            }
        }
    }
    pinned
}

/// Dominator-tree entry / exit stamps, so dominance is a range test.
fn dom_stamps(children: &[Vec<BlockId>]) -> (Vec<u32>, Vec<u32>) {
    let nb = children.len();
    let mut tin = alloc::vec![u32::MAX; nb];
    let mut tout = alloc::vec![0u32; nb];
    let mut clock = 0u32;
    let mut stack: Vec<(BlockId, bool)> = alloc::vec![(0, false)];
    while let Some((b, done)) = stack.pop() {
        if done {
            tout[b as usize] = clock;
            continue;
        }
        if tin[b as usize] != u32::MAX {
            continue;
        }
        tin[b as usize] = clock;
        clock += 1;
        stack.push((b, true));
        for &c in children[b as usize].iter().rev() {
            stack.push((c, false));
        }
    }
    (tin, tout)
}

/// Natural-loop nesting depth per block: a back edge's head dominates
/// its tail, and its body reaches the tail without passing the head.
fn loop_depth(
    preds: &crate::badc_codegen::ssa::mem2reg::Preds,
    tin: &[u32],
    tout: &[u32],
) -> Vec<u32> {
    let nb = preds.len();
    let mut depth = alloc::vec![0u32; nb];
    let mut stamp = alloc::vec![u32::MAX; nb];
    let (mut stamp_gen, mut stack, mut body) = (0u32, Vec::new(), Vec::new());
    for v in 0..nb {
        if tin[v] == u32::MAX {
            continue;
        }
        for &u in &preds[v] {
            let back = tin[u as usize] != u32::MAX
                && tin[v] <= tin[u as usize]
                && tout[u as usize] <= tout[v];
            if !back {
                continue;
            }
            stamp[v] = stamp_gen;
            body.clear();
            body.push(v as BlockId);
            stack.clear();
            stack.push(u);
            while let Some(x) = stack.pop() {
                if stamp[x as usize] == stamp_gen {
                    continue;
                }
                stamp[x as usize] = stamp_gen;
                body.push(x);
                stack.extend_from_slice(&preds[x as usize]);
            }
            for &b in &body {
                depth[b as usize] += 1;
            }
            stamp_gen += 1;
        }
    }
    depth
}

struct Gate<'a> {
    regions: Regions<'a>,
    caps: BankCapacity,
    depth: &'a [u32],
}

impl Gate<'_> {
    /// Whether the leader reaches the duplicate without overrunning a
    /// bank, pinning a register through hotter code, or billing the
    /// function's entry and exit for a recomputation that runs once. It
    /// takes a register more up to `until`, where the region ends.
    /// Charges the region on success, so the next merge sees this one.
    fn pays(
        &mut self,
        func: &FunctionSsa,
        (lb, leader): (BlockId, ValueId),
        (b, dup): (BlockId, ValueId),
        until: ValueId,
        saved: u32,
    ) -> bool {
        let accepted =
            until == leader || self.try_merge(func, (lb, leader), (b, dup), until, saved);
        #[cfg(feature = "codegen_test")]
        if crate::badc_codegen::ssa::pressure::profiling() {
            std::eprintln!("pressure cse {} {leader} {dup} {accepted}", func.name);
        }
        accepted
    }

    fn try_merge(
        &mut self,
        func: &FunctionSsa,
        (lb, leader): (BlockId, ValueId),
        (b, dup): (BlockId, ValueId),
        until: ValueId,
        saved: u32,
    ) -> bool {
        if lb == NO_BLOCK {
            return false;
        }
        let bank = if produces_fp_result(&func.insts[leader as usize]) {
            FP
        } else {
            GPR
        };
        if matches!(func.insts[dup as usize], Inst::Call { .. }) {
            if (self.regions.region_cost(func, lb, b, leader, until)).is_some() {
                self.regions.charge(bank);
            }
            return true;
        }
        let need = 1 + headroom(&func.insts[dup as usize], saved, self.caps.total[bank]);
        let Some(c) = self.regions.region_cost(func, lb, b, leader, until) else {
            return false;
        };
        if c.hottest > self.depth[b as usize] || c.peak[bank] + need > self.caps.total[bank] {
            return false;
        }
        // A range spanning a call takes a callee-saved register, whose
        // save and restore every call of the function pays. A duplicate
        // outside a loop removes one recomputation against that, so it
        // never repays.
        let in_loop = self.depth[b as usize] != 0;
        let callee = self.caps.callee[bank];
        if c.call_peak
            .is_some_and(|peak| !in_loop || peak[bank] + need > callee)
        {
            return false;
        }
        // The block-wide charge for an otherwise empty call can
        // already include scratch away from the call. Enforce the hard
        // bank limit without charging recomputation headroom again.
        if c.empty_call_peak
            .is_some_and(|peak| !in_loop || peak[bank] >= callee)
        {
            return false;
        }
        self.regions.charge(bank);
        true
    }
}

/// `sym` is the cross-unit symbol an address value binds to, `u32::MAX`
/// for none.
/// Bytes a lane of a splat of `kind` holds.
fn lane_bytes(kind: crate::badc_codegen::ir::StoreKind) -> u8 {
    use crate::badc_codegen::ir::StoreKind;
    match kind {
        StoreKind::I8 => 1,
        StoreKind::I16 => 2,
        StoreKind::I32 | StoreKind::F32 => 4,
        _ => 8,
    }
}

fn key_of(
    inst: &Inst,
    vn: &[ValueId],
    marks: Marks,
    sym: u32,
    bare: &[(ValueId, bool)],
) -> Option<Key> {
    let narrow_div = marks.div32;
    let r = |v: ValueId| resolve_vn(vn, v);
    let low = |v: ValueId| {
        let l = r(v);
        bare.get(l as usize).copied().unwrap_or((l, false))
    };
    match inst {
        Inst::Imm(k) => Some(Key::Imm(*k, marks)),
        Inst::LocalAddr(off) => Some(Key::LocalAddr(*off, marks)),
        Inst::ImmData(k) => Some(Key::ImmData(*k, sym)),
        Inst::ImmCode(t) => Some(Key::ImmCode(*t, sym)),
        Inst::TlsAddr(off) => Some(Key::TlsAddr(*off, sym)),
        Inst::Binop { op, lhs, rhs } => {
            if matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu) {
                let ((a, za), (b, zb)) = (low(*lhs), low(*rhs));
                if narrow_div || (matches!(op, BinOp::Divu | BinOp::Modu) && za && zb) {
                    return Some(Key::NarrowDiv(*op, a, b));
                }
            }
            let (mut a, mut b) = (r(*lhs), r(*rhs));
            if commutative_int(*op) && a > b {
                core::mem::swap(&mut a, &mut b);
            }
            Some(Key::Binop(*op, a, b, marks))
        }
        Inst::BinopI { op, lhs, rhs_imm } => {
            if matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu) {
                let (a, za) = low(*lhs);
                if narrow_div || (matches!(op, BinOp::Divu | BinOp::Modu) && za) {
                    return Some(Key::NarrowDivI(*op, a, *rhs_imm));
                }
            }
            Some(Key::BinopI(*op, r(*lhs), *rhs_imm, marks))
        }
        Inst::Extend { value, kind, .. } => Some(Key::Extend(r(*value), *kind, marks)),
        Inst::Bswap { value, width } => Some(Key::Bswap(r(*value), *width, marks)),
        Inst::BitCount { op, value, width } => Some(Key::BitCount(*op, r(*value), *width, marks)),
        Inst::Neg(v) => Some(Key::Neg(r(*v), marks)),
        Inst::VecSplat { value, kind, bytes } => {
            Some(Key::VecSplat(r(*value), lane_bytes(*kind), *bytes))
        }
        Inst::VecConst { bits, bytes } => Some(Key::VecConst(*bits, *bytes)),
        Inst::Fneg(v) => Some(Key::Fneg(r(*v), marks)),
        Inst::FpCast { kind, value } => Some(Key::FpCast(*kind, r(*value), marks)),
        Inst::Fma {
            a,
            b,
            c,
            neg_product,
            neg_addend,
        } => Some(Key::Fma(
            r(*a),
            r(*b),
            r(*c),
            *neg_product,
            *neg_addend,
            marks,
        )),
        Inst::MulAdd {
            a,
            b,
            c,
            neg_product,
        } => Some(Key::MulAdd(r(*a), r(*b), r(*c), *neg_product, marks)),
        Inst::ShiftOp {
            op,
            lhs,
            rhs,
            shift,
            amount,
        } => Some(Key::ShiftOp(*op, r(*lhs), r(*rhs), *shift, *amount, marks)),
        Inst::BitField {
            value,
            lsb,
            width,
            signed,
        } => Some(Key::BitField(r(*value), *lsb, *width, *signed, marks)),
        Inst::Udiv128 { hi, lo, divisor } => Some(Key::Udiv128(r(*hi), r(*lo), r(*divisor), marks)),
        Inst::Intrinsic { kind, args } if inst.is_fp_unary() => {
            Some(Key::FpUnary(*kind, r(args[0]), marks))
        }
        _ => None,
    }
}

/// Resolve through the leader map. Guarded against a cycle.
fn resolve_vn(vn: &[ValueId], mut v: ValueId) -> ValueId {
    let mut guard = 0u32;
    while (v as usize) < vn.len() && vn[v as usize] != v {
        v = vn[v as usize];
        guard += 1;
        if guard > vn.len() as u32 {
            break;
        }
    }
    v
}

/// Whether two equal values also state the same of their operand: an extension
/// can state that the operand fits its type.
fn states_the_same(func: &FunctionSsa, a: ValueId, b: ValueId) -> bool {
    let states = |v: ValueId| matches!(func.insts[v as usize], Inst::Extend { nsw: true, .. });
    states(a) == states(b)
}

/// Takes the reads that `v` makes out of `uses`, and those of what has no other
/// reader. Returns the cost of all of these values, and the operands read.
fn drop_reads(func: &FunctionSsa, v: ValueId, uses: &mut [u32]) -> (u32, Vec<ValueId>) {
    let (mut cost, mut read) = (0, Vec::new());
    let mut gone = alloc::vec![v];
    while let Some(v) = gone.pop() {
        cost += remat_cost(&func.insts[v as usize]);
        for_each_operand(&func.insts[v as usize], |op| {
            let Some(left) = uses.get_mut(op as usize) else {
                return;
            };
            *left -= 1;
            read.push(op);
            if *left == 0 && func.is_pure(&func.insts[op as usize]) {
                gone.push(op);
            }
        });
    }
    (cost, read)
}

/// The reads that are left of each value, in the order of the code. Phis and
/// terminators read at the end of a block, which counts as behind all code.
struct Readers {
    /// Per value, where its reads are in `by`; `None` once it serves for
    /// another value, too.
    of: Vec<Option<Range<usize>>>,
    by: Vec<ValueId>,
}

impl Readers {
    fn new(func: &FunctionSsa, uses: &[u32]) -> Self {
        let mut reads: Vec<(ValueId, ValueId)> = Vec::new();
        for (i, inst) in func.insts.iter().enumerate() {
            if reads_operands(func, uses, i) {
                let is_phi = matches!(inst, Inst::Phi { .. });
                let at = if is_phi { NO_VALUE } else { i as ValueId };
                for_each_operand(inst, |v| reads.push((v, at)));
            }
        }
        for block in &func.blocks {
            (block.terminator).for_each_operand(|v| reads.push((v, NO_VALUE)));
        }
        reads.sort_unstable();
        let mut of = alloc::vec![Some(0..0); func.insts.len()];
        let mut start = 0;
        for of_one in reads.chunk_by(|a, b| a.0 == b.0) {
            let end = start + of_one.len();
            if let Some(range) = of.get_mut(of_one[0].0 as usize) {
                *range = Some(start..end);
            }
            start = end;
        }
        let by = reads.into_iter().map(|(_, reader)| reader).collect();
        Self { of, by }
    }

    /// Where `leader` ceases to take a register more if it serves for `dup`,
    /// which `is_gone` then, in one `block`: at the end of an operand that was
    /// alive up to `dup` for `dup`, or for what only `dup` needed.
    fn until(
        &self,
        func: &FunctionSsa,
        block: &Block,
        (leader, dup): (ValueId, ValueId),
        operands: &[ValueId],
        is_gone: impl Fn(ValueId) -> bool,
    ) -> ValueId {
        let start = block.inst_range.start;
        let is_fp = |v: ValueId| produces_fp_result(&func.insts[v as usize]);
        let ends = operands.iter().filter_map(|&x| {
            let has_its_kind = (start..leader).contains(&x)
                && is_fp(x) == is_fp(leader)
                && !is_operand_free(&func.insts[x as usize]);
            let reads = self.of[x as usize].clone().filter(|_| has_its_kind)?;
            let left = &self.by[reads];
            match left.iter().rev().find(|&&r| !is_gone(r)) {
                Some(&last) => (left[0] >= start && last < dup).then(|| last.max(leader)),
                None => Some(leader),
            }
        });
        ends.min().unwrap_or(dup)
    }

    /// `leader` serves for another value; what `is_gone` no longer reads its
    /// `operands`.
    fn merge(&mut self, leader: ValueId, operands: &[ValueId], is_gone: impl Fn(ValueId) -> bool) {
        self.of[leader as usize] = None;
        for &x in operands {
            if let Some(reads) = &mut self.of[x as usize] {
                let gone = |&&r: &&ValueId| is_gone(r);
                reads.end -= self.by[reads.clone()].iter().rev().take_while(gone).count();
            }
        }
    }
}

fn run_one(func: &mut FunctionSsa, caps: BankCapacity, calls: Vec<(ValueId, usize)>) {
    let n = func.insts.len();
    let nb = func.blocks.len();
    if n == 0 || nb == 0 {
        return;
    }
    let graph = crate::badc_codegen::ssa::mem2reg::SuccGraph::current(func);
    let idom = crate::badc_codegen::ssa::mem2reg::dominators(func);
    let preds = graph.preds();
    let mut children: Vec<Vec<BlockId>> = alloc::vec![Vec::new(); nb];
    for (b, &id) in idom.iter().enumerate().skip(1) {
        if id != NO_BLOCK {
            children[id as usize].push(b as BlockId);
        }
    }
    let use_counts = compute_use_counts(func);
    let pinned = branch_pinned(func, &use_counts);
    let inputs = KeyInputs::new(func, calls);

    let mut inst_block = alloc::vec![NO_BLOCK; n];
    for (bid, block) in func.blocks.iter().enumerate() {
        for idx in block.inst_range.clone() {
            if let Some(slot) = inst_block.get_mut(idx as usize) {
                *slot = bid as BlockId;
            }
        }
    }

    // For each value the nearest one that dominates and equals it, and the
    // values that have one.
    let mut ahead: Vec<ValueId> = alloc::vec![NO_VALUE; n];
    let mut repeated: Vec<ValueId> = Vec::new();
    let mut vn: Vec<ValueId> = (0..n as ValueId).collect();
    let mut map: HashMap<Key, ValueId> = HashMap::default();
    // Per-subtree shadow stack: `(key, previous)` to restore on exit.
    let mut undo: Vec<(Key, Option<ValueId>)> = Vec::new();

    enum Action {
        Enter(BlockId),
        Exit(usize),
    }
    let mut work: Vec<Action> = alloc::vec![Action::Enter(0)];
    while let Some(act) = work.pop() {
        match act {
            Action::Enter(b) => {
                let marker = undo.len();
                for idx in func.blocks[b as usize].inst_range.clone() {
                    let i = idx as usize;
                    if i >= n {
                        break;
                    }
                    // Nothing reads it, or its branch consumes it alone; or,
                    // under `FENV_ACCESS` on, it reads a control mode a call in
                    // between may set.
                    if use_counts[i] == 0 || pinned[i] || !inputs.is_numbered(func, idx) {
                        continue;
                    }
                    let Some(key) = inputs.key(func, idx, &vn) else {
                        continue;
                    };
                    // The block of a call with a cleanup is also ahead of the
                    // cleanup, where the call has given no value.
                    let held = if super::invokes::cleans_up(&func.insts[i]) {
                        map.get(&key).copied()
                    } else {
                        let held = map.insert(key, idx);
                        undo.push((key, held));
                        held
                    };
                    if let Some(leader) = held.filter(|&l| l < idx) {
                        ahead[i] = leader;
                        repeated.push(idx);
                        if states_the_same(func, leader, idx) {
                            vn[i] = resolve_vn(&vn, leader);
                        }
                    }
                }
                work.push(Action::Exit(marker));
                for &c in children[b as usize].iter().rev() {
                    work.push(Action::Enter(c));
                }
            }
            Action::Exit(marker) => {
                while undo.len() > marker {
                    let (key, prev) = undo.pop().unwrap();
                    match prev {
                        Some(v) => {
                            map.insert(key, v);
                        }
                        None => {
                            map.remove(&key);
                        }
                    }
                }
            }
        }
    }

    if repeated.is_empty() {
        return;
    }
    let (tin, tout) = dom_stamps(&children);
    let depth = loop_depth(&preds, &tin, &tout);
    let p = pressure(func, &operands_read(func, &use_counts));
    let mut gate = Gate {
        regions: Regions::new(&p, &preds, &depth),
        depth: &depth,
        caps,
    };
    // From the last one on: a merge leaves the values that only the duplicate
    // reads without a reader, and none of them needs a merge of its own.
    let mut redirect: Vec<Option<ValueId>> = alloc::vec![None; n];
    let mut uses = (*use_counts).clone();
    let block_of = |v: ValueId| inst_block[v as usize];
    let is_local = |&dup: &ValueId| block_of(ahead[dup as usize]) == block_of(dup);
    let mut readers = (repeated.iter().any(is_local)).then(|| Readers::new(func, &uses));
    let mut any = false;
    for dup in repeated.into_iter().rev() {
        let read = |v: ValueId| v == NO_VALUE || uses[v as usize] != 0;
        let mut leader = ahead[dup as usize];
        while !read(leader) {
            leader = ahead[leader as usize];
        }
        if leader == NO_VALUE || !read(dup) {
            continue;
        }
        let (from, to) = (block_of(leader), block_of(dup));
        let (saved, unread) = drop_reads(func, dup, &mut uses);
        let is_gone =
            |r: ValueId| r == dup || (r != NO_VALUE && !reads_operands(func, &uses, r as usize));
        let until = match &readers {
            Some(readers) if from == to => {
                let block = &func.blocks[to as usize];
                readers.until(func, block, (leader, dup), &unread, is_gone)
            }
            _ => dup,
        };
        if !gate.pays(func, (from, leader), (to, dup), until, saved) {
            for v in unread {
                uses[v as usize] += 1;
            }
            continue;
        }
        if let Some(readers) = &mut readers {
            readers.merge(leader, &unread, is_gone);
        }
        if let Inst::Extend { nsw: false, .. } = func.insts[dup as usize]
            && let Inst::Extend { nsw, .. } = &mut func.insts[leader as usize]
        {
            *nsw = false;
        }
        redirect[dup as usize] = Some(leader);
        uses[leader as usize] += core::mem::take(&mut uses[dup as usize]);
        any = true;
    }

    if !any {
        return;
    }
    follow_redirects(&mut redirect);
    func.map_operands(|v| redirect.get(v as usize).copied().flatten().unwrap_or(v));
    let mut drops_calls = false;
    let merged = redirect.iter().enumerate().filter(|(_, r)| r.is_some());
    for (i, _) in merged {
        match func.insts[i] {
            Inst::InlineAsm { .. } => func.insts[i] = Inst::Undef,
            Inst::Call { .. } => {
                func.blank(i);
                drops_calls = true;
            }
            _ => {}
        }
    }
    if drops_calls {
        super::invokes::run_one(func);
    }
}

#[cfg(test)]
mod tests {
    use super::BankCapacity;
    use crate::badc_codegen::ir::CallOperands;
    use crate::badc_codegen::ir::{
        BinOp, Block, FpCastKind, FunctionSsa, Inst, Terminator, ValueId,
    };
    use alloc::vec::Vec;

    fn run_one(func: &mut FunctionSsa, caps: BankCapacity) {
        super::run_one(func, caps, Vec::new());
    }

    fn fresh(insts: Vec<Inst>, blocks: Vec<Block>) -> FunctionSsa {
        FunctionSsa {
            use_counts: Default::default(),
            settled: Default::default(),
            cfg: Default::default(),
            seh_scopes: Default::default(),
            block_seh: Default::default(),
            predicted: Default::default(),
            funclet_slots: Default::default(),
            name: alloc::string::String::new(),
            ent_pc: 0,
            end_pc: 0,
            locals: 0,
            ssp: crate::badc_codegen::ir::SspFacts::default(),
            n_params: 0,
            is_variadic: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            on_frames: Default::default(),
            is_noreturn: false,
            conv: crate::badc_codegen::target::CallConv::Target,
            general_regs_only: false,
            tls_dynamic: false,
            section: None,
            patchable_entry: None,
            type_hash: None,
            no_instrument: false,
            no_stack_protector: false,
            is_weak: false,
            is_internal: false,
            const_params: 0,
            restrict_params: 0,
            param_objects: Default::default(),
            inst_src: alloc::vec![crate::badc_codegen::ir::InstSrc::default(); insts.len()],
            f32_values: alloc::vec![false; insts.len()].into(),
            cmp32: alloc::vec![false; insts.len()].into(),
            div32: alloc::vec![false; insts.len()].into(),
            low_word_tests: Default::default(),
            param_fp_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            param_widths: crate::badc_codegen::ir::ArgWidths::default(),
            agg_descs: Vec::new(),
            param_aggs: Vec::new(),
            param_local_slots: Vec::new(),
            ret_agg: None,
            sve_pcs: None,
            ret_is_fp: false,
            ret_type_tag: None,
            indirect_result_slot: 0,
            computed_goto_targets: Default::default(),
            label_data_relocs: Default::default(),
            jump_tables: Default::default(),
            multi_cell_slots: Vec::new(),
            array_slots: Default::default(),
            vector_objects: Default::default(),
            owned_params: Default::default(),
            synthetic_base: 0,
            unshared: Default::default(),
            result_param: false,
            over_aligned: Default::default(),
            frame_align: 0,
            realign_region_bytes: 0,
            has_returns_twice_call: false,
            did_inline: false,
            frees_rbp: false,
            edges_split: false,
            fenv_access: false,
            ret_low_word: false,
            short_addresses: false,
            insts: insts.into(),
            blocks: blocks.into(),
            extern_call_refs: Default::default(),
            extern_imm_code_refs: Default::default(),
            extern_imm_data_refs: Default::default(),
            extern_tls_refs: Default::default(),
            extra_param_widths: Default::default(),
        }
    }

    /// Registers the gate may hand out, the same count in both banks.
    fn caps(total: u32, callee: u32) -> BankCapacity {
        BankCapacity {
            total: [total, total],
            callee: [callee, callee],
        }
    }

    fn add(l: ValueId, r: ValueId) -> Inst {
        Inst::Binop {
            op: BinOp::Add,
            lhs: l,
            rhs: r,
        }
    }

    fn muli(l: ValueId, k: i64) -> Inst {
        Inst::BinopI {
            op: BinOp::Mul,
            lhs: l,
            rhs_imm: k,
        }
    }

    fn blk(range: core::ops::Range<u32>, term: Terminator) -> Block {
        Block {
            start_pc: 0,
            term_src: Default::default(),
            inst_range: range,
            terminator: term,
        }
    }

    fn bz(cond: ValueId, target: u32, fall_through: u32) -> Terminator {
        Terminator::Bz {
            cond,
            target,
            fall_through,
        }
    }

    fn return_val(f: &FunctionSsa, block: usize) -> ValueId {
        match f.blocks[block].terminator {
            Terminator::Return(Some(v)) => v,
            other => panic!("expected Return, got {other:?}"),
        }
    }

    /// b0: v2 = v0 + v1, branch;  b1: v3 = v0 + v1, return v3.
    /// b0 dominates b1, so v3 is a duplicate of a computation already
    /// available on every path reaching it.
    fn dominated_dup() -> FunctionSsa {
        fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), add(0, 1), add(0, 1)],
            alloc::vec![
                blk(0..3, bz(2, 2, 1)),
                blk(3..4, Terminator::Return(Some(3))),
                blk(4..4, Terminator::Return(Some(0))),
            ],
        )
    }

    #[test]
    fn dominated_duplicate_redirects_to_the_leader() {
        let mut f = dominated_dup();
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 2, "b1 dup must reuse the b0 leader");
    }

    /// The same function with a bank too small to hold the region's live
    /// values plus the leader: the merge would spill, so it is declined.
    #[test]
    fn pressure_gate_declines_a_merge_that_would_spill() {
        let mut f = dominated_dup();
        run_one(&mut f, caps(3, 3));
        assert_eq!(
            return_val(&f, 1),
            3,
            "a merge that overruns the bank must not happen"
        );
    }

    /// `dominated_dup` with a constant that only an unread sum in b1 reads:
    /// no emitter lowers the sum, so the constant holds no register across
    /// the region, and the merge is taken at the bank size that takes the
    /// plain one.
    #[test]
    fn a_read_by_a_skipped_instruction_raises_no_pressure() {
        let plain_merges = |total| {
            let mut f = dominated_dup();
            run_one(&mut f, caps(total, total));
            return_val(&f, 1) == 2
        };
        assert!(!plain_merges(4) && plain_merges(5));
        let mut f = fresh(
            alloc::vec![
                Inst::Imm(3),
                Inst::Imm(5),
                add(0, 1),
                Inst::Imm(9),
                add(0, 1),
                add(3, 3),
            ],
            alloc::vec![
                blk(0..4, bz(2, 2, 1)),
                blk(4..6, Terminator::Return(Some(4))),
                blk(6..6, Terminator::Return(Some(0))),
            ],
        );
        run_one(&mut f, caps(5, 5));
        assert_eq!(return_val(&f, 1), 2);
    }

    /// The address of a local object, which has to leave more registers free
    /// than a sum, is formed again, and the sum with it is not.
    #[test]
    fn a_sum_is_merged_where_its_operand_is_not() {
        const HELD: ValueId = 4;
        let mut insts = alloc::vec![Inst::LocalAddr(-4), Inst::Imm(5), muli(1, 24), add(0, 2)];
        insts.extend((0..HELD).map(|k| Inst::Imm(100 + i64::from(k))));
        let again = insts.len() as ValueId;
        insts.extend([Inst::LocalAddr(-4), add(again, 2)]);
        for v in 4..4 + HELD {
            insts.push(add(insts.len() as ValueId - 1, v));
        }
        let end = insts.len() as ValueId;
        let blocks = alloc::vec![
            blk(0..again, bz(3, 2, 1)),
            blk(again..end, Terminator::Return(Some(end - 1))),
            blk(end..end, Terminator::Return(Some(0))),
        ];
        let mut f = fresh(insts, blocks);
        run_one(&mut f, caps(10, 10));
        let operands = |v: ValueId| match f.insts[v as usize] {
            Inst::Binop { lhs, rhs, .. } => (lhs, rhs),
            _ => panic!("a sum"),
        };
        assert_eq!(operands(again + 1), (again, 2));
        assert_eq!(operands(again + 2), (3, 4));
    }

    /// Room for two values, which the products take: with each goes the sum
    /// that only it reads.
    #[test]
    fn an_expression_is_merged_as_a_whole() {
        let addi = |k| Inst::BinopI {
            op: BinOp::Add,
            lhs: 0,
            rhs_imm: k,
        };
        let mut insts = alloc::vec![Inst::Imm(3), addi(1), muli(1, 24), addi(2), muli(3, 24)];
        insts.extend([addi(1), muli(5, 24), addi(2), muli(7, 24), add(6, 8)]);
        insts.push(add(2, 4));
        let blocks = alloc::vec![
            blk(0..5, bz(0, 2, 1)),
            blk(5..10, Terminator::Return(Some(9))),
            blk(10..11, Terminator::Return(Some(10))),
        ];
        let mut f = fresh(insts, blocks);
        run_one(&mut f, caps(6, 6));
        assert!(matches!(f.insts[9], Inst::Binop { lhs: 2, rhs: 4, .. }));
    }

    /// Two products of a sum, with room for no other value. If only they read
    /// the sum, the first one has its place once the second one is gone; up to
    /// a read between the two both are alive.
    #[test]
    fn a_merge_takes_the_place_of_an_operand_that_ends() {
        let merged = |between: ValueId, last: ValueId, total| {
            let insts = alloc::vec![
                Inst::Imm(3),
                Inst::Imm(5),
                add(0, 1),
                muli(2, 24),
                add(3, between),
                add(4, 0),
                Inst::Imm(9),
                add(5, 6),
                muli(2, 24),
                add(8, 1),
                add(9, 7),
                add(10, 6),
                add(11, last),
            ];
            let returned = Terminator::Return(Some(12));
            let mut f = fresh(insts, alloc::vec![blk(0..13, returned)]);
            run_one(&mut f, caps(total, total));
            matches!(f.insts[9], Inst::Binop { lhs: 3, .. })
        };
        assert_eq!([5, 6, 7].map(|total| merged(0, 0, total)), [true; 3]);
        assert_eq!(
            [5, 6, 7].map(|total| merged(2, 0, total)),
            [false, true, true]
        );
        assert_eq!(
            [5, 6, 7].map(|total| merged(0, 2, total)),
            [false, false, true]
        );
    }

    /// b1 and b2 are siblings, so b1's computation is not available on
    /// the path through b2 and the scoped map must not leak it.
    #[test]
    fn sibling_block_duplicate_is_not_merged() {
        let mut f = fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), muli(0, 7), add(0, 1), add(0, 1)],
            alloc::vec![
                blk(0..3, bz(2, 2, 1)),
                blk(3..4, Terminator::Return(Some(3))),
                blk(4..5, Terminator::Return(Some(4))),
            ],
        );
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 2), 4, "no dominance, no merge");
    }

    /// The leader sits before a loop and the duplicate after it, so the
    /// merge would pin a register through every iteration to save one
    /// instruction outside. The loop-depth rule declines it.
    #[test]
    fn merge_through_a_hotter_loop_is_declined() {
        let mut f = fresh(
            alloc::vec![
                Inst::Imm(3),
                Inst::Imm(5),
                add(0, 1),
                muli(2, 3),
                Inst::Imm(1),
                muli(4, 2),
                add(0, 1)
            ],
            alloc::vec![
                blk(0..4, bz(3, 2, 1)),
                blk(4..6, bz(5, 2, 1)),
                blk(6..7, Terminator::Return(Some(6))),
            ],
        );
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 2), 6, "the loop in the region blocks it");
    }

    /// A comparison whose only consumer is its block's branch fuses into
    /// that branch; a second use would force it to materialize, so it is
    /// neither leader nor duplicate.
    #[test]
    fn branch_fused_comparison_is_not_numbered() {
        let cmp = |l: ValueId, r: ValueId| Inst::Binop {
            op: BinOp::Lt,
            lhs: l,
            rhs: r,
        };
        let mut f = fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), cmp(0, 1), cmp(0, 1)],
            alloc::vec![
                blk(0..3, bz(2, 2, 1)),
                blk(3..4, Terminator::Return(Some(3))),
                blk(4..4, Terminator::Return(Some(0))),
            ],
        );
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 3, "a fused comparison must stay alone");
    }

    fn dup_across_call() -> FunctionSsa {
        let call = Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: Vec::new(),
                fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into(),
        };
        fresh(
            alloc::vec![Inst::Imm(3), Inst::Imm(5), add(0, 1), call, add(0, 1)],
            alloc::vec![
                blk(0..4, bz(2, 2, 1)),
                blk(4..5, Terminator::Return(Some(4))),
                blk(5..5, Terminator::Return(Some(0))),
            ],
        )
    }

    /// A leader whose extended range spans a call must live in a
    /// callee-saved register, which the prologue saves and every return
    /// restores. Outside a loop the merge removes one recomputation
    /// against that, so it is declined however wide the bank is.
    #[test]
    fn merge_across_a_call_outside_a_loop_is_declined() {
        for bank in [caps(16, 0), caps(16, 8), caps(32, 24)] {
            let mut f = dup_across_call();
            run_one(&mut f, bank);
            assert_eq!(return_val(&f, 1), 4, "a straight-line call is not repaid");
        }
    }

    #[test]
    fn empty_interior_call_charges_one_slot_per_merge() {
        let f = fresh(
            alloc::vec![
                Inst::Imm(5),
                Inst::CallIndirect {
                    target: 0,
                    call: Default::default()
                },
                Inst::Imm(5),
            ],
            alloc::vec![
                blk(0..1, Terminator::Jmp(1)),
                blk(1..2, Terminator::Jmp(2)),
                blk(2..3, Terminator::Return(Some(2))),
            ],
        );
        let preds = crate::badc_codegen::ssa::mem2reg::predecessors(&f);
        let p = super::pressure(&f, &[true; 3]);
        let depth = [1; 3];
        let mut gate = super::Gate {
            regions: super::Regions::new(&p, &preds, &depth),
            caps: caps(16, 1),
            depth: &depth,
        };
        // A cheap literal has four registers of headroom. Only the
        // actual extension needs one of the preserved registers.
        assert!(gate.pays(&f, (0, 0), (2, 2), 2, 1));
        assert!(!gate.pays(&f, (0, 0), (2, 2), 2, 1));
        gate.caps = caps(16, 2);
        assert!(gate.pays(&f, (0, 0), (2, 2), 2, 1));
    }

    /// b0 sets up; b1 computes v2, calls, recomputes it as v4 and
    /// branches back to itself on v5; b2 returns the duplicate. The back
    /// edge puts the duplicate at loop depth 1, where the recomputation
    /// runs per iteration and the save/restore runs per call.
    fn dup_across_call_in_loop() -> FunctionSsa {
        let call = Inst::CallExt {
            binding_idx: 0,
            call: CallOperands {
                args: Vec::new(),
                fp_arg_mask: crate::badc_codegen::ir::FpMask::EMPTY,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                fp_return: false,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                ..Default::default()
            }
            .into(),
        };
        fresh(
            alloc::vec![
                Inst::Imm(3),
                Inst::Imm(5),
                add(0, 1),
                call,
                add(0, 1),
                muli(2, 2)
            ],
            alloc::vec![
                blk(0..2, Terminator::Jmp(1)),
                blk(2..6, bz(5, 2, 1)),
                blk(6..6, Terminator::Return(Some(4))),
            ],
        )
    }

    /// In a loop the merge is taken, and only then does the callee-saved
    /// bank decide it: with that bank empty there is nowhere to put the
    /// range and the merge is declined again.
    #[test]
    fn merge_across_a_call_in_a_loop_needs_the_callee_saved_bank() {
        let mut f = dup_across_call_in_loop();
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 2), 2, "a repeated recomputation repays it");
        let mut f = dup_across_call_in_loop();
        run_one(&mut f, caps(16, 0));
        assert_eq!(return_val(&f, 2), 4, "no callee-saved register, no merge");
    }

    /// One conversion shape over one operand at two result widths is two
    /// values: `f32_values` is part of the key.
    #[test]
    fn result_width_separates_two_conversions() {
        let cast = |v: ValueId| Inst::FpCast {
            kind: FpCastKind::IntToFp,
            value: v,
        };
        let mut f = fresh(
            alloc::vec![Inst::Imm(3), cast(0), cast(0)],
            alloc::vec![
                blk(0..2, bz(1, 2, 1)),
                blk(2..3, Terminator::Return(Some(2))),
                blk(3..3, Terminator::Return(Some(0))),
            ],
        );
        f.f32_values[2] = true;
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 2, "a float result is not a double one");
    }

    /// A comparison of two operands' low words and one of the operands are
    /// two values: `cmp32` is part of the key.
    #[test]
    fn operand_width_separates_two_comparisons() {
        let lt = || Inst::Binop {
            op: BinOp::Lt,
            lhs: 0,
            rhs: 1,
        };
        let build = || {
            fresh(
                alloc::vec![Inst::Imm(3), Inst::Imm(5), lt(), lt()],
                alloc::vec![
                    blk(0..3, bz(0, 2, 1)),
                    blk(3..4, Terminator::Return(Some(3))),
                    blk(4..4, Terminator::Return(Some(2))),
                ],
            )
        };
        let mut f = build();
        run_one(&mut f, caps(16, 8));
        assert_eq!(return_val(&f, 1), 2, "two comparisons at one width merge");
        let mut f = build();
        f.cmp32[3] = true;
        run_one(&mut f, caps(16, 8));
        assert_eq!(
            return_val(&f, 1),
            3,
            "a 32-bit comparison is not a 64-bit one"
        );
    }

    /// Two duplicates over one region cost two registers, not one: the
    /// gate charges each merge it takes, so a bank with room for one
    /// admits the first and declines the second.
    #[test]
    fn a_taken_merge_narrows_the_next_one() {
        let build = || {
            fresh(
                alloc::vec![
                    Inst::Imm(3),
                    Inst::Imm(5),
                    Inst::Imm(7),
                    add(0, 1),
                    add(0, 2),
                    add(3, 4),
                    add(0, 1),
                    add(0, 2),
                    Inst::Binop {
                        op: BinOp::Xor,
                        lhs: 6,
                        rhs: 7,
                    },
                ],
                alloc::vec![
                    blk(0..6, bz(5, 2, 1)),
                    blk(6..9, Terminator::Return(Some(8))),
                    blk(9..9, Terminator::Return(Some(0))),
                ],
            )
        };
        let mut f = build();
        run_one(&mut f, caps(8, 4));
        let Inst::Binop { lhs, rhs, .. } = f.insts[8] else {
            panic!("expected a Binop at v8");
        };
        assert_eq!((lhs, rhs), (6, 4), "the first merge takes the last slot");
        let mut wide = build();
        run_one(&mut wide, caps(16, 8));
        let Inst::Binop { lhs, rhs, .. } = wide.insts[8] else {
            panic!("expected a Binop at v8");
        };
        assert_eq!((lhs, rhs), (3, 4), "a wider bank admits both");
    }

    /// b0: v0 = &data+0, branch;  b1: v1 = &data+0, return v1. The key
    /// holds the cross-unit symbol each address binds to.
    #[test]
    fn address_values_merge_only_under_one_symbol() {
        let build = |refs: Vec<(u32, u32)>| {
            let mut f = fresh(
                alloc::vec![Inst::ImmData(0), Inst::ImmData(0)],
                alloc::vec![
                    blk(0..1, bz(0, 2, 1)),
                    blk(1..2, Terminator::Return(Some(1))),
                    blk(2..2, Terminator::Return(Some(0))),
                ],
            );
            f.extern_imm_data_refs = refs.into();
            run_one(&mut f, caps(16, 8));
            return_val(&f, 1)
        };
        assert_eq!(
            build(alloc::vec![(0, 1), (1, 1)]),
            0,
            "one symbol, one value"
        );
        assert_eq!(
            build(alloc::vec![(0, 1), (1, 2)]),
            1,
            "two symbols, two values"
        );
    }

    /// An address rematerializes in one or two instructions, so a merge
    /// that holds it across a straight-line call is declined like any
    /// other.
    #[test]
    fn address_across_a_call_outside_a_loop_is_rematerialized() {
        let mut f = dup_across_call();
        f.insts[2] = Inst::ImmData(8);
        f.insts[4] = Inst::ImmData(8);
        run_one(&mut f, caps(32, 24));
        assert_eq!(return_val(&f, 1), 4, "a straight-line call is not repaid");
    }

    /// Same input, same output: the dominator-tree DFS and the tape-order
    /// rewrite carry no hash iteration order into the result.
    #[test]
    fn output_is_deterministic() {
        let (mut a, mut b) = (dominated_dup(), dominated_dup());
        run_one(&mut a, caps(16, 8));
        run_one(&mut b, caps(16, 8));
        assert_eq!(
            alloc::format!("{:?}{:?}", a.insts, a.blocks),
            alloc::format!("{:?}{:?}", b.insts, b.blocks),
        );
    }
}
