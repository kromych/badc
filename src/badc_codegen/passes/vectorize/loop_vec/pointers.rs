//! Loops that step pointers or several indices, as loops that count.

use super::*;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};

/// A header phi that each iteration adds `step` to, in 64 bits.
struct Stepped {
    phi: ValueId,
    init: ValueId,
    step: i64,
    /// A 32-bit index whose steps do not overflow, and not a pointer.
    is_index: bool,
}

/// The number of steps from a start to an end.
#[derive(Clone, Copy)]
enum Steps {
    Const(i64),
    /// This value, less the bits above the lowest 64 - `n`, which a step of
    /// a multiple of `1 << n` leaves without effect.
    Low(ValueId, u32),
    /// The distance, a multiple of the step `1 << n`.
    Distance(ValueId, u32),
}

/// What tells the iterations of a loop apart.
#[derive(Clone, Copy)]
enum Index {
    /// A count from 0 that the loop does not have yet.
    New,
    /// This phi, which rises by 1 from the given start.
    Own(ValueId, ValueId),
}

/// A loop with stepped values.
struct Loop {
    pre: BlockId,
    header: BlockId,
    latch: BlockId,
    stepped: Vec<Stepped>,
    index: Index,
    /// The comparisons that leave the loop where a stepped value is equal to
    /// an end, and the iteration in which each holds.
    tests: Vec<(ValueId, Steps)>,
}

/// `func` with the stepped values of each innermost loop as functions of one
/// index, and the headers of those loops, out of `only` if given. A loop that
/// ends where a pointer is equal to an end takes a count. It ends with it if
/// `end` is `start + n * step`: the pointer has this value in iteration `n`,
/// modulo `2^64 / (step & -step)`, and not in one ahead of it. Any other test
/// of a pointer stays, as the limit of the vector loop. A loop that ends with
/// an index of its own keeps that one.
pub(super) fn counted(
    func: &FunctionSsa,
    only: Option<&BTreeSet<BlockId>>,
) -> Option<(FunctionSsa, BTreeSet<BlockId>)> {
    let loops = natural_loops(func);
    if loops.is_empty() {
        return None;
    }
    let idom = dominators(func);
    let preds = SuccGraph::current(func).preds();
    let dom = DomOrder::build(&idom);
    let holder = build_inst_holders(func);
    let mut is_header = vec![false; func.blocks.len()];
    for l in loops.iter() {
        is_header[l.header as usize] = true;
    }
    let found: Vec<Loop> = loops
        .iter()
        .filter(|l| only.is_none_or(|only| only.contains(&l.header)))
        .filter(|l| l.body.len() <= MAX_BODY_BLOCKS + 1)
        .filter(|l| !(l.body.iter()).any(|&b| b != l.header && is_header[b as usize]))
        .filter(|l| (l.body.iter()).all(|&b| b == l.header || may_be_taken(func, b)))
        .filter(|l| (l.body.iter()).all(|&b| branches_on_steps(func, l, b, &holder)))
        .filter_map(|l| {
            let is_available = |v, pre| is_available_at_pre(v, pre, &idom, &dom, &holder);
            find(func, l.header, &l.body, &preds, &is_available)
        })
        .collect();
    if found.is_empty() {
        return None;
    }
    let headers = found.iter().map(|l| l.header).collect();
    Some((rewrite(func, &found), headers))
}

/// Whether the branch that ends block `b` of loop `l`, if it has one, reads no
/// memory in the loop: the phis decide it, and what is formed ahead of the loop.
fn branches_on_steps(func: &FunctionSsa, l: &NaturalLoop, b: BlockId, holder: &[BlockId]) -> bool {
    let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) =
        func.blocks[b as usize].terminator
    else {
        return true;
    };
    let is_ahead = |v: ValueId| {
        let at = holder.get(v as usize).copied().unwrap_or(l.header);
        !l.contains(at) || at == l.header && matches!(func.insts[v as usize], Inst::Phi { .. })
    };
    is_pure_down_to(func, cond, &is_ahead)
}

/// Whether [`plan_loop`] can take each instruction of block `b`.
fn may_be_taken(func: &FunctionSsa, b: BlockId) -> bool {
    func.blocks[b as usize].inst_range.clone().all(|v| {
        let inst = &func.insts[v as usize];
        is_pure_body_helper(inst)
            || inst.is_lifetime_marker()
            || is_ignorable_dead_inst(func, inst)
            || matches!(
                inst,
                Inst::Undef
                    | Inst::Load { .. }
                    | Inst::LoadLocal { .. }
                    | Inst::LoadIndexed { .. }
                    | Inst::Store { .. }
                    | Inst::StoreLocal { .. }
                    | Inst::StoreIndexed { .. }
            )
    })
}

/// The comparison that the end of block `b` branches on, the phi that it
/// reads, and the other operand, if it is one for equality.
fn test_of(func: &FunctionSsa, b: BlockId) -> Option<(ValueId, ValueId, ValueId)> {
    let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) =
        func.blocks[b as usize].terminator
    else {
        return None;
    };
    let (test, _) = peel_bool_cond(func, cond)?;
    let Inst::Binop {
        op: BinOp::Eq | BinOp::Ne,
        lhs,
        rhs,
    } = func.insts[test as usize]
    else {
        return None;
    };
    let is_phi = |v: ValueId| matches!(func.insts[v as usize], Inst::Phi { .. });
    match (is_phi(lhs), is_phi(rhs)) {
        _ if is_cmp32(&func.cmp32, test) => None,
        (true, false) => Some((test, lhs, rhs)),
        (false, true) => Some((test, rhs, lhs)),
        _ => None,
    }
}

fn find(
    func: &FunctionSsa,
    header: BlockId,
    body: &[BlockId],
    preds: &Preds,
    is_available: &dyn Fn(ValueId, BlockId) -> bool,
) -> Option<Loop> {
    let in_loop = |b: BlockId| body.binary_search(&b).is_ok();
    let (latch, pre) = match preds[header as usize][..] {
        [a, b] if in_loop(a) && !in_loop(b) => (a, b),
        [a, b] if in_loop(b) && !in_loop(a) => (b, a),
        _ => return None,
    };
    if !matches!(func.blocks[pre as usize].terminator, Terminator::Jmp(h) if h == header) {
        return None;
    }
    let mut stepped = Vec::new();
    let mut unsigned_index = None;
    for phi in func.blocks[header as usize].inst_range.clone() {
        let Inst::Phi {
            incoming,
            kind: LoadKind::I64,
        } = &func.insts[phi as usize]
        else {
            continue;
        };
        let from = |b| incoming.iter().find(|i| i.0 == b).map(|i| i.1);
        let (init, back) = (from(pre)?, from(latch)?);
        if !is_available(init, pre) {
            continue;
        }
        if let Some((step, is_index)) = step_of(func, phi, back) {
            stepped.push(Stepped {
                phi,
                init,
                step,
                is_index,
            });
        } else if match_iv_plus_one(func, back, phi) == Some(StepWidth::U32) {
            unsigned_index = Some((phi, init));
        }
    }
    let (mut tests, mut keeps_a_test) = (Vec::new(), false);
    for &b in body {
        let Some((test, phi, end)) = test_of(func, b) else {
            continue;
        };
        let Some(s) = stepped.iter().find(|s| s.phi == phi && !s.is_index) else {
            continue;
        };
        match steps(func, s, end).filter(|_| is_available(end, pre)) {
            Some(n) => tests.push((test, n)),
            None => keeps_a_test = true,
        }
    }
    let mut index = Index::New;
    if tests.is_empty() && !keeps_a_test {
        // The phi that the header tests is the index if it rises by 1 and is
        // no address. One that falls to 0 is a countdown beside an index.
        let (tested, op) = goes_on_while(func, &func.blocks[header as usize].terminator, &in_loop)?;
        let is_address = |v: ValueId| {
            let insts = |b: &BlockId| func.blocks[*b as usize].inst_range.clone();
            (body.iter().flat_map(insts)).any(|pc| match func.insts[pc as usize] {
                Inst::Load { addr, .. } | Inst::Store { addr, .. } => addr == v,
                _ => false,
            })
        };
        if let Some(at) = stepped.iter().position(|s| s.phi == tested) {
            if stepped[at].step == 1 && !is_address(tested) {
                let own = stepped.swap_remove(at);
                index = Index::Own(own.phi, own.init);
            } else if stepped[at].is_index {
                return None;
            }
        } else if let Some((phi, init)) = unsigned_index.filter(|u| u.0 == tested) {
            // Below a limit it does not wrap.
            if op != BinOp::Ult {
                return None;
            }
            index = Index::Own(phi, init);
        }
    }
    (!stepped.is_empty()).then_some(Loop {
        pre,
        header,
        latch,
        stepped,
        index,
        tests,
    })
}

/// The step from `phi` to `back`, its value for the next iteration, and
/// whether it is one of a 32-bit index.
fn step_of(func: &FunctionSsa, phi: ValueId, back: ValueId) -> Option<(i64, bool)> {
    let is_low = |inst: &Inst| {
        let kind = LoadKind::I32;
        matches!(inst, Inst::Extend { kind: k, nsw: true, .. } if *k == kind)
    };
    let sum = match *func.insts.get(back as usize)? {
        ref inst @ Inst::Extend { value, .. } if is_low(inst) => value,
        _ => back,
    };
    let Inst::BinopI {
        op: BinOp::Add,
        lhs,
        rhs_imm: step @ 1..,
    } = *func.insts.get(sum as usize)?
    else {
        return None;
    };
    let is_index = sum != back;
    // The low word of an index is the index, as each step gives it extended.
    (lhs == phi || is_index && strip_copy_nsw(func, lhs) == phi).then_some((step, is_index))
}

/// The phi, extended or not, on the left side of the comparison that the end
/// of a header branches on, and the comparison that holds where the loop goes
/// on.
fn goes_on_while(
    func: &FunctionSsa,
    end: &Terminator,
    in_loop: &dyn Fn(BlockId) -> bool,
) -> Option<(ValueId, BinOp)> {
    let (cond, taken_if_set) = match *end {
        Terminator::Bnz { cond, target, .. } => (cond, in_loop(target)),
        Terminator::Bz { cond, target, .. } => (cond, !in_loop(target)),
        _ => return None,
    };
    let (test, inverted) = peel_bool_cond(func, cond)?;
    let (op, mut v) = match func.insts[test as usize] {
        Inst::Binop { op, lhs, .. } | Inst::BinopI { op, lhs, .. } => (op, lhs),
        // The countdown itself, down to 0.
        _ => (BinOp::Ne, test),
    };
    let op = match taken_if_set != inverted {
        true => op,
        false => invert_int_cmp(op)?,
    };
    for _ in 0..4 {
        v = match func.insts[v as usize] {
            Inst::Phi { .. } => return Some((v, op)),
            Inst::BinopI {
                op: BinOp::And,
                lhs,
                rhs_imm: 0xffff_ffff,
            } => lhs,
            Inst::Extend { value, .. } | Inst::Copy { value, .. } => value,
            _ => return None,
        };
    }
    None
}

/// The number of steps after which `s` is equal to `end`, if `end` is its
/// start and a multiple of the step.
fn steps(func: &FunctionSsa, s: &Stepped, end: ValueId) -> Option<Steps> {
    let shift = s.step.trailing_zeros();
    let is_power = s.step == 1 << shift;
    if end == s.init {
        return Some(Steps::Const(0));
    }
    let distance = match func.insts[end as usize] {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } if lhs == s.init => {
            let is_multiple = rhs_imm >= 0 && rhs_imm % s.step == 0;
            return is_multiple.then_some(Steps::Const(rhs_imm / s.step));
        }
        Inst::ShiftOp {
            op: BinOp::Add,
            lhs,
            rhs,
            shift: BinOp::Shl,
            amount,
        } if lhs == s.init => {
            let is_step = is_power && u32::from(amount) == shift;
            return is_step.then_some(Steps::Low(rhs, shift));
        }
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } if lhs == s.init => rhs,
        Inst::Binop {
            op: BinOp::Add,
            lhs,
            rhs,
        } if rhs == s.init => lhs,
        _ => return None,
    };
    match func.insts[distance as usize] {
        _ if s.step == 1 => Some(Steps::Low(distance, 0)),
        Inst::BinopI {
            op: BinOp::Shl,
            rhs_imm,
            ..
        } if is_power && (i64::from(shift)..64).contains(&rhs_imm) => {
            Some(Steps::Distance(distance, shift))
        }
        Inst::BinopI {
            op: BinOp::Mul,
            lhs,
            rhs_imm,
        } if rhs_imm == s.step => Some(Steps::Low(lhs, shift)),
        _ => None,
    }
}

fn rewrite(func: &FunctionSsa, loops: &[Loop]) -> FunctionSsa {
    let mut func = func.clone();
    let n_old = func.insts.len();
    let mut ins: Vec<Insertion> = Vec::new();
    let mut add = |at: At, inst: Inst| {
        ins.push(Insertion {
            at,
            inst,
            is_f32: false,
            copy_of: None,
        });
        (n_old + ins.len() - 1) as ValueId
    };
    let binop_i = |op, lhs, rhs_imm| Inst::BinopI { op, lhs, rhs_imm };
    // The count and its two inputs, which are set once they have their ids.
    let mut counts = Vec::new();
    // What the readers of an old value read instead.
    let mut moved: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut tests = Vec::new();
    for l in loops {
        let range = func.blocks[l.header as usize].inst_range.clone();
        let is_phi = |v: &ValueId| matches!(func.insts[*v as usize], Inst::Phi { .. });
        let last_phi = range.clone().filter(is_phi).max().expect("a stepped phi");
        let after = At::After(last_phi);
        let ahead = tape::at_end(&func, l.pre);
        let (count, start) = match l.index {
            Index::Own(phi, start) => (phi, start),
            Index::New => {
                let phi = Inst::Phi {
                    incoming: Vec::new(),
                    kind: LoadKind::I64,
                };
                (add(At::Before(range.start), phi), NO_VALUE)
            }
        };
        let mut scaled: BTreeMap<i64, ValueId> = BTreeMap::from([(1, count)]);
        for s in &l.stepped {
            let by = *scaled.entry(s.step).or_insert_with(|| {
                let shift = s.step.trailing_zeros();
                let is_power = s.step == 1 << shift;
                add(
                    after,
                    match is_power {
                        true => binop_i(BinOp::Shl, count, i64::from(shift)),
                        false => binop_i(BinOp::Mul, count, s.step),
                    },
                )
            });
            // From where the value is `step` times the index.
            let init = match func.insts.get(start as usize) {
                None | Some(Inst::Imm(0)) => s.init,
                Some(&Inst::Imm(first)) => {
                    let back = first.wrapping_mul(s.step);
                    add(ahead, binop_i(BinOp::Sub, s.init, back))
                }
                Some(_) => {
                    let back = add(ahead, binop_i(BinOp::Mul, start, s.step));
                    let op = BinOp::Sub;
                    let (lhs, rhs) = (s.init, back);
                    add(ahead, Inst::Binop { op, lhs, rhs })
                }
            };
            let value = match func.insts.get(init as usize).unwrap_or(&Inst::Undef) {
                Inst::Imm(0) => by,
                Inst::Imm(c) => add(after, binop_i(BinOp::Add, by, *c)),
                _ => add(
                    after,
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: init,
                        rhs: by,
                    },
                ),
            };
            moved.insert(s.phi, value);
        }
        for &(test, steps) in &l.tests {
            let n = match steps {
                Steps::Const(n) => add(ahead, Inst::Imm(n)),
                Steps::Low(v, 0) => v,
                Steps::Low(v, n) => add(ahead, binop_i(BinOp::And, v, (u64::MAX >> n) as i64)),
                Steps::Distance(v, n) => add(ahead, binop_i(BinOp::Shru, v, i64::from(n))),
            };
            tests.push((test, count, n));
        }
        if let Index::Own(..) = l.index {
            continue;
        }
        let zero = add(ahead, Inst::Imm(0));
        // The latch can precede the header in the tape, so that its operand
        // waits as well.
        let next = add(
            tape::at_end(&func, l.latch),
            binop_i(BinOp::Add, l.stepped[0].phi, 1),
        );
        counts.push((count, next, [(l.pre, zero), (l.latch, next)]));
    }
    let tape::Rewrite { remap, ids } = tape::insert(&mut func, &ins);
    let now = |v: ValueId| match (v as usize).checked_sub(n_old) {
        Some(at) => ids[at],
        None => remap[v as usize],
    };
    for (count, next, from) in counts {
        func.insts[now(count) as usize] = Inst::Phi {
            incoming: from.map(|(b, v)| (b, now(v))).to_vec(),
            kind: LoadKind::I64,
        };
        func.insts[now(next) as usize] = binop_i(BinOp::Add, now(count), 1);
    }
    for (test, count, n) in tests {
        if let Inst::Binop { op, lhs, rhs } = &mut func.insts[now(test) as usize] {
            *op = if *op == BinOp::Eq {
                BinOp::Uge
            } else {
                BinOp::Ult
            };
            (*lhs, *rhs) = (now(count), now(n));
        }
    }
    let moved: BTreeMap<ValueId, ValueId> = (moved.iter())
        .map(|(&from, &to)| (now(from), now(to)))
        .collect();
    func.map_operands(|v| moved.get(&v).copied().unwrap_or(v));
    // The phis that nothing reads any longer go, so that those left still
    // lead the block.
    tape::compact_dead(&mut func, true);
    func
}
