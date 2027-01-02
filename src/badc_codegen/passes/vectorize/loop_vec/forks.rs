//! A fork in the body of a loop whose arms meet again. The vector loop runs
//! both arms: a phi where they meet is a select, and a store of an arm has the
//! condition of the arm.

use super::*;

/// A block runs when `cond` is nonzero, or where `when` is unset, when it is
/// zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Guard {
    pub(super) cond: ValueId,
    pub(super) when: bool,
}

impl Guard {
    fn opposite(self) -> Self {
        Self {
            when: !self.when,
            ..self
        }
    }
}

/// The blocks of the arms, and the phis behind them as selects.
#[derive(Default)]
pub(super) struct Forks {
    guards: BTreeMap<BlockId, Guard>,
    picks: BTreeMap<ValueId, Inst>,
}

impl Forks {
    pub(super) fn guard_of(&self, b: BlockId) -> Option<Guard> {
        self.guards.get(&b).copied()
    }

    pub(super) fn pick(&self, v: ValueId) -> Option<&Inst> {
        self.picks.get(&v)
    }

    /// The arms of the fork at the end of `at`, in the order of their blocks,
    /// and the block in which they meet, with its two predecessors. An arm is
    /// a straight path, and one of the two may be empty.
    pub(super) fn add(
        &mut self,
        func: &FunctionSsa,
        preds: &Preds,
        at: BlockId,
        is_inside: &dyn Fn(BlockId) -> bool,
    ) -> Option<(Vec<BlockId>, BlockId, [BlockId; 2])> {
        let (cond, yes, no) = match func.blocks[at as usize].terminator {
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => (cond, target, fall_through),
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => (cond, fall_through, target),
            _ => return None,
        };
        let mut arms = Vec::new();
        let mut walk = |from: BlockId, when: bool| {
            let (mut end, mut next) = (at, from);
            while is_inside(next) && preds[next as usize] == [end] && arms.len() < MAX_BODY_BLOCKS {
                let Terminator::Jmp(t) = func.blocks[next as usize].terminator else {
                    return None;
                };
                arms.push((next, Guard { cond, when }));
                (end, next) = (next, t);
            }
            is_inside(next).then_some((end, next))
        };
        let (yes_end, join) = walk(yes, true)?;
        let (no_end, other) = walk(no, false)?;
        let meet = &preds[join as usize];
        if join != other || yes_end == no_end || meet.len() != 2 {
            return None;
        }
        for pc in func.blocks[join as usize].inst_range.clone() {
            let Inst::Phi { incoming, kind } = &func.insts[pc as usize] else {
                continue;
            };
            let from = |end| incoming.iter().find(|i| i.0 == end).map(|i| i.1);
            let (a, b) = (from(yes_end)?, from(no_end)?);
            if [a, b].contains(&NO_VALUE) || kind.is_sve() {
                return None;
            }
            let kind = *kind;
            self.picks.insert(pc, Inst::Select { cond, a, b, kind });
        }
        let blocks = arms.iter().map(|arm| arm.0).collect();
        self.guards.extend(arms);
        Some((blocks, join, [yes_end, no_end]))
    }
}

fn is_same_element(a: &MemAccess, b: &MemAccess) -> bool {
    a.lane == b.lane
        && a.is_strided == b.is_strided
        && a.disp == b.disp
        && a.base.canonical_key() == b.base.canonical_key()
}

/// Whether each load of an arm reads an element that its iteration accesses
/// whatever the condition.
pub(super) fn loads_are_safe(accesses: &[MemAccess]) -> bool {
    let is_sure = |load: &MemAccess| {
        let mut others = accesses.iter().filter(|a| a.guard.is_none());
        others.any(|a| is_same_element(a, load))
    };
    (accesses.iter())
        .filter(|a| a.guard.is_some() && !a.is_store)
        .all(is_sure)
}

impl CondStoreForm {
    pub(super) fn cost(self) -> i32 {
        match self {
            Self::Blend { old, .. } => 1 + i32::from(old.is_none()),
            Self::Masked => 3,
        }
    }
}

/// Whether the lanes that the store `next` of an arm leaves are those that the
/// store `last` has written, so that the two are one store.
fn is_replaced_by(last: &MemAccess, next: &MemAccess) -> bool {
    let opposite = next.guard.map(Guard::opposite);
    last.is_store
        && next.is_store
        && opposite.is_some()
        && (last.guard.is_none() || last.guard == opposite)
}

/// Whether the next access of the element that `accesses[at]` stores is a
/// store that takes its value along.
pub(super) fn is_replaced(accesses: &[MemAccess], at: usize) -> bool {
    let store = &accesses[at];
    let mut behind = accesses[at + 1..].iter();
    (behind.find(|a| is_same_element(a, store))).is_some_and(|next| is_replaced_by(store, next))
}

/// The vector form of the store `accesses[at]` of an arm, in `bytes`.
/// `is_read` tells which loads have a vector.
pub(super) fn cond_store(
    func: &FunctionSsa,
    opts: &Options,
    alias: &Alias<'_>,
    accesses: &[MemAccess],
    at: usize,
    bytes: u8,
    is_read: &dyn Fn(ValueId) -> bool,
) -> Option<CondStoreForm> {
    let store = &accesses[at];
    if may_store_all_lanes(func, alias, accesses, at) {
        let plan = lower_blend(opts.target, opts.x86_features, store.lane, bytes)?;
        let mut before = accesses[..at].iter().rev();
        let old = match before.find(|a| is_same_element(a, store)) {
            Some(last) if is_replaced_by(last, store) => stored_value(func, last.inst),
            Some(last) if !last.is_store && is_read(last.inst) => Some(last.inst),
            _ => None,
        };
        return Some(CondStoreForm::Blend { plan, old });
    }
    let is_maskable = opts.target.is_x86_64() && store.lane.bytes() >= 4 && bytes <= 32;
    is_maskable.then_some(CondStoreForm::Masked)
}

/// Whether the vector loop may store every lane for `accesses[at]`, the store
/// of an arm, those without the condition as they were. The element has to be
/// one that the iteration accesses anyway, and such a store must not race with
/// another thread (C17 5.1.2.4): the iteration stores the element anyway, or
/// no other thread has the address of the object.
fn may_store_all_lanes(
    func: &FunctionSsa,
    alias: &Alias<'_>,
    accesses: &[MemAccess],
    at: usize,
) -> bool {
    let store = &accesses[at];
    let opposite = store.guard.map(Guard::opposite);
    let same = || accesses.iter().filter(|a| is_same_element(a, store));
    let is_stored = same().any(|a| a.is_store && (a.guard.is_none() || a.guard == opposite));
    is_stored
        || (same().any(|a| a.guard.is_none())
            && (store.base.as_value())
                .and_then(|base| peel_local_slot(func, base))
                .is_some_and(|slot| is_private(func, alias, slot)))
}

/// Whether nothing but the loads and stores of `func` has an address in the
/// local object that holds `slot`.
fn is_private(func: &FunctionSsa, alias: &Alias<'_>, slot: i64) -> bool {
    if slot >= 0 {
        return false;
    }
    let object = alias.local_of(slot);
    let is_inside = |off: i64| alias.local_of(off) == object;
    let mut derived = vec![false; func.insts.len()];
    for (v, inst) in func.insts.iter().enumerate() {
        derived[v] = matches!(*inst, Inst::LocalAddr(off) if is_inside(off));
    }
    let mut is_settled = false;
    while !is_settled {
        is_settled = true;
        for (v, inst) in func.insts.iter().enumerate() {
            let is_kept = match inst {
                Inst::Copy { .. }
                | Inst::Extend { .. }
                | Inst::Select { .. }
                | Inst::ShiftOp { .. }
                | Inst::MulAdd { .. }
                | Inst::Neg(_)
                | Inst::Mcpy { .. }
                | Inst::Phi { .. } => true,
                Inst::Binop { op, .. } | Inst::BinopI { op, .. } => !is_int_comparison_op(*op),
                _ => false,
            };
            if is_kept && !derived[v] {
                inst.for_each_operand(|u| {
                    derived[v] |= derived.get(u as usize).copied().unwrap_or(false);
                });
                is_settled &= !derived[v];
            }
        }
    }
    let is_derived = |v: ValueId| derived.get(v as usize).copied().unwrap_or(false);
    let is_harmless = |v: usize, inst: &Inst| match *inst {
        Inst::Load { .. }
        | Inst::LoadIndexed { .. }
        | Inst::LoadLocal { .. }
        | Inst::LifetimeEnd(_)
        | Inst::Mcpy { .. }
        | Inst::Mzero { .. } => true,
        Inst::Store { value, .. }
        | Inst::StoreIndexed { value, .. }
        | Inst::StoreLocal { value, .. }
        | Inst::MaskedStore { value, .. } => !is_derived(value),
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } if is_int_comparison_op(op) => true,
        Inst::Call { .. } | Inst::CallExt { .. } | Inst::CallIndirect { .. }
            if inst.named_local().is_some_and(is_inside) =>
        {
            false
        }
        _ => {
            let mut reads = false;
            inst.for_each_operand(|u| reads |= is_derived(u));
            !reads || derived[v]
        }
    };
    let mut is_returned = false;
    for block in &func.blocks {
        if !matches!(
            block.terminator,
            Terminator::Bz { .. } | Terminator::Bnz { .. }
        ) {
            (block.terminator).for_each_operand(|v| is_returned |= is_derived(v));
        }
    }
    !is_returned && (func.insts.iter().enumerate()).all(|(v, inst)| is_harmless(v, inst))
}
