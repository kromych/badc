//! Unroll the outer loop of a contiguous read-modify-write nest by two.
//! The fast path shares one load and store across two ordered updates.
//!
//! Keep the ordinary vector loop for the last outer iteration, possible
//! aliases and rows with a scalar tail. Enter the paired loop only after
//! the inner loop's own trip and alias checks. Its exit advances both
//! outer recurrences directly, bypassing the ordinary inner-loop exit.

use super::*;

pub(super) struct Nest {
    header: BlockId,
    index: ValueId,
    bound: BoundVal,
    prefix: Vec<ValueId>,
    dst: usize,
    src: usize,
}

fn plain(inst: &Inst) -> bool {
    is_pure_body_helper(inst) && !inst.is_lifetime_marker()
}

fn memory_read(inst: &Inst) -> bool {
    matches!(
        inst,
        Inst::Load {
            volatile: false,
            pc_rel: false,
            disp: 0,
            kind: LoadKind::F64 | LoadKind::F32 | LoadKind::I32 | LoadKind::I64,
            ..
        } | Inst::LoadIndexed {
            abs_base: false,
            disp: 0,
            index_ext: IndexExt::None,
            kind: LoadKind::F64 | LoadKind::F32,
            scale: 4 | 8,
            ..
        }
    )
}

impl Nest {
    pub(super) fn find(ec: &EmitCtx<'_>, p: &LoopPlan, opts: &Options) -> Option<Self> {
        if opts.target.is_wasm()
            || !matches!(p.lane, VecLane::F64 | VecLane::F32)
            || unroll_factor(p) != 2
            || !p.dead_phis.is_empty()
            || !p.load_checks.is_empty()
            || p.body_blocks.len() != 1
            || p.accesses.len() != 3
            || !p.ops.iter().all(|s| s.lane == p.lane)
        {
            return None;
        }
        match (p.const_trip, p.bound) {
            (Some(n), _) if n <= i32::MAX as u64 && n.is_multiple_of(2 * u64::from(p.vf)) => (),
            (None, BoundVal::Countdown(_)) => (),
            _ => return None,
        }
        let VecOp::Store { mem_idx: dst, .. } = p.ops.last()?.op else {
            return None;
        };
        let loads: Vec<_> = p
            .ops
            .iter()
            .filter_map(|s| match s.op {
                VecOp::Load { mem_idx } => Some(mem_idx),
                _ => None,
            })
            .collect();
        let [a, b] = loads[..] else { return None };
        let same = |i: usize| {
            p.accesses[i].base.canonical_key() == p.accesses[dst].base.canonical_key()
                && p.accesses[i].disp == p.accesses[dst].disp
        };
        let src = match (same(a), same(b)) {
            (true, false) => b,
            (false, true) => a,
            _ => return None,
        };
        Self::outer(ec, p, src, dst)
    }

    // Only accept a straight path from the outer header to the inner
    // preheader, followed by the inner loop and a single outer latch.
    fn outer(ec: &EmitCtx<'_>, p: &LoopPlan, src: usize, dst: usize) -> Option<Self> {
        let f = &*ec.b.func;
        let latch = p.exit_block;
        let Terminator::Jmp(header) = f.blocks[latch as usize].terminator else {
            return None;
        };
        let preds = SuccGraph::current(f).preds();
        if preds[latch as usize] != [p.header]
            || !ec.dom.dominates(header, p.pre, &ec.idom)
            || !matches!(f.blocks[p.body_blocks[0] as usize].terminator, Terminator::Jmp(h) if h == p.header)
        {
            return None;
        }
        let mut path = vec![p.pre];
        loop {
            let [pred] = preds[*path.last()? as usize][..] else {
                return None;
            };
            if pred == header {
                break;
            }
            if path.len() >= 3 || !matches!(f.blocks[pred as usize].terminator, Terminator::Jmp(_))
            {
                return None;
            }
            path.push(pred);
        }
        let mut blocks = path.clone();
        blocks.extend([header, latch, p.header, p.body_blocks[0]]);
        blocks.sort_unstable();
        let (outer, enter, back) =
            analyze_loop_header(f, header, &blocks, &preds, &ec.idom, &ec.dom, &ec.holder)?;
        if enter != *path.last()?
            || back != latch
            || !outer.header_reds.is_empty()
            || !matches!(
                outer.bound,
                BoundVal::Countdown(_) | BoundVal::Const(2..=0x7fff_ffff)
            )
            || !matches!(f.insts[outer.init as usize], Inst::Imm(0..=0x7fff_ffff))
        {
            return None;
        }
        let mut prefix = Vec::new();
        for id in f.blocks[header as usize].inst_range.clone() {
            match &f.insts[id as usize] {
                Inst::Phi { .. } => (),
                inst if plain(inst) => prefix.push(id),
                _ => return None,
            }
        }
        for &b in path.iter().rev() {
            for id in f.blocks[b as usize].inst_range.clone() {
                let inst = &f.insts[id as usize];
                if !plain(inst) && !memory_read(inst) {
                    return None;
                }
                prefix.push(id);
            }
        }
        if prefix.len() > 128
            || !f.blocks[latch as usize]
                .inst_range
                .clone()
                .all(|id| plain(&f.insts[id as usize]))
        {
            return None;
        }
        // Only the outer induction variables may carry state past the pair.
        let readers = Readers::of_function(f);
        let inner = [p.header, p.body_blocks[0]];
        for &b in &inner {
            for id in f.blocks[b as usize].inst_range.clone() {
                let inst = &f.insts[id as usize];
                if inst.is_lifetime_marker()
                    || (b != p.header
                        && !plain(inst)
                        && !p.accesses.iter().any(|m| m.inst == id)
                        && !(readers.of(id).is_empty() && is_ignorable_dead_inst(f, inst)))
                    || (readers.of(id).iter()).any(|(b, _)| !inner.contains(b))
                {
                    return None;
                }
            }
        }
        Some(Self {
            header,
            index: outer.iv_phi,
            bound: outer.bound,
            prefix,
            dst,
            src,
        })
    }
}

fn reads(inst: &Inst, set: &BTreeSet<ValueId>) -> bool {
    let mut found = false;
    inst.for_each_operand(|v| found |= set.contains(&v));
    found
}

type Rename = BTreeMap<ValueId, ValueId>;

fn mapped(map: &Rename, id: ValueId) -> ValueId {
    map.get(&id).copied().unwrap_or(id)
}

fn replay(b: &mut Builder<'_>, id: ValueId, map: &mut Rename) {
    let mut inst = b.func.insts[id as usize].clone();
    inst.for_each_operand_mut(|x| *x = mapped(map, *x));
    // The next index can lie outside the original loop on a failed guard.
    if let Inst::Extend { nsw, .. } = &mut inst {
        *nsw = false;
    }
    let new = b.push_inst(inst, b.func.is_f32(id));
    if is_cmp32(&b.func.cmp32, id) {
        b.func.cmp32[new as usize] = true;
    }
    map.insert(id, new);
}

fn op(b: &mut Builder<'_>, op: BinOp, lhs: ValueId, rhs: ValueId) -> ValueId {
    b.push_inst(Inst::Binop { op, lhs, rhs }, false)
}

fn imm(b: &mut Builder<'_>, op: BinOp, lhs: ValueId, rhs_imm: i64) -> ValueId {
    b.push_inst(Inst::BinopI { op, lhs, rhs_imm }, false)
}

// The forbidden offsets src - dst are [1 - len, bytes - 1]. Shift the
// interval to start at zero and test it with a single unsigned compare.
// Trip counts fit i32, so the combined byte length cannot overflow.
fn separate(
    b: &mut Builder<'_>,
    dst: ValueId,
    bytes: ValueId,
    src: ValueId,
    len: ValueId,
) -> ValueId {
    let bias = imm(b, BinOp::Sub, len, 1);
    let diff = op(b, BinOp::Sub, src, dst);
    let offset = op(b, BinOp::Add, diff, bias);
    let limit = op(b, BinOp::Add, bytes, bias);
    op(b, BinOp::Uge, offset, limit)
}

struct Setup {
    src: ValueId,
    dst: ValueId,
    end: ValueId,
    early: Vec<ValueId>,
    loads: Vec<ValueId>,
    after: Vec<ValueId>,
}

impl Setup {
    // The ordinary preheader has already checked the first source when
    // runtime_checks is nonempty. Check the second source and *every*
    // scalar read, even an invariant one that a store could invalidate.
    fn guard(
        self,
        b: &mut Builder<'_>,
        nest: &Nest,
        p: &LoopPlan,
        shape: &VecLoopShape,
    ) -> (ValueId, Rename, Vec<ValueId>) {
        let Self {
            src,
            dst,
            end,
            early,
            loads,
            after,
        } = self;
        let mut next = Rename::new();
        let i1 = imm(b, BinOp::Add, nest.index, 1);
        next.insert(nest.index, i1);
        let mut ok = match nest.bound {
            BoundVal::Countdown(c) => {
                let n1 = imm(b, BinOp::Sub, c.phi, 1);
                next.insert(c.phi, n1);
                let n2 = imm(b, BinOp::Sub, c.phi, 2);
                let enough = imm(b, BinOp::Ule, n2, i64::from(i32::MAX) - 2);
                let room = imm(b, BinOp::Ule, nest.index, i64::from(i32::MAX) - 2);
                op(b, BinOp::And, enough, room)
            }
            BoundVal::Const(n) => imm(b, BinOp::Ult, nest.index, n - 1),
            _ => unreachable!(),
        };
        if p.const_trip.is_none()
            && let BoundVal::Countdown(c) = p.bound
        {
            let tail = imm(b, BinOp::And, c.start, shape.vf_i64 - 1);
            let whole = imm(b, BinOp::Eq, tail, 0);
            ok = op(b, BinOp::And, ok, whole);
        }
        for id in early {
            replay(b, id, &mut next);
        }
        if p.runtime_checks.is_empty() {
            let safe = separate(b, dst, end, src, end);
            ok = op(b, BinOp::And, ok, safe);
        }
        let safe = separate(b, dst, end, mapped(&next, src), end);
        ok = op(b, BinOp::And, ok, safe);
        for id in loads {
            let (addr, kind) = match b.func.insts[id as usize] {
                Inst::Load { addr, kind, .. } => (mapped(&next, addr), kind),
                Inst::LoadIndexed {
                    base,
                    index,
                    scale,
                    kind,
                    ..
                } => {
                    let off = imm(
                        b,
                        BinOp::Shl,
                        mapped(&next, index),
                        i64::from(scale.trailing_zeros()),
                    );
                    (op(b, BinOp::Add, mapped(&next, base), off), kind)
                }
                _ => unreachable!(),
            };
            let len = b.push_inst(Inst::Imm(i64::from(kind.bytes())), false);
            let safe = separate(b, dst, end, addr, len);
            ok = op(b, BinOp::And, ok, safe);
        }
        (ok, next, after)
    }
}

impl Nest {
    // Follow dependences through the prefix and the freshly emitted
    // vector preheader. Compute addresses before the guard, but delay
    // all next-iteration reads and floating-point work until it passes.
    fn setup(
        &self,
        ec: &EmitCtx<'_>,
        p: &LoopPlan,
        shape: &VecLoopShape,
        bases: &[ValueId],
        end: ValueId,
    ) -> Option<Setup> {
        let dst = bases[self.dst];
        let src = bases[self.src];
        let mut varying = BTreeSet::from([self.index]);
        if let BoundVal::Countdown(c) = self.bound {
            varying.insert(c.phi);
        }
        let mut late = BTreeSet::new();
        let mut loads = Vec::new();
        let mut early = Vec::new();
        let mut after = Vec::new();
        let setup_end = ec.b.func.blocks[shape.vec_pre as usize].inst_range.end;
        for id in self
            .prefix
            .iter()
            .copied()
            .chain(ec.holder.len() as ValueId..setup_end)
        {
            let inst = &ec.b.func.insts[id as usize];
            let changes = reads(inst, &varying);
            let depends = reads(inst, &late);
            let load = memory_read(inst);
            if load {
                if depends || loads.len() >= 4 {
                    return None;
                }
                loads.push(id);
            }
            if !load && !plain(inst) && !matches!(inst, Inst::VecSplat { .. }) {
                return None;
            }
            if !changes {
                continue;
            }
            varying.insert(id);
            if load || depends || inst.touches_fenv() {
                late.insert(id);
                after.push(id);
            } else {
                early.push(id);
            }
        }
        if !varying.contains(&src)
            || varying.contains(&dst)
            || late.contains(&src)
            || varying.contains(&p.init)
            || varying.contains(&end)
            || matches!(p.bound, BoundVal::Countdown(c) if varying.contains(&c.start))
        {
            return None;
        }
        Some(Setup {
            src,
            dst,
            end,
            early,
            loads,
            after,
        })
    }

    pub(super) fn emit(
        self,
        ec: &mut EmitCtx<'_>,
        p: &LoopPlan,
        shape: &VecLoopShape,
        bases: &[ValueId],
        end: ValueId,
    ) -> Option<()> {
        let setup = self.setup(ec, p, shape, bases, end)?;
        let b = &mut ec.b;
        let entry = shape.vec_pre;
        let first_body = shape.vec_body;
        let (iv, groups) = groups(b.func, first_body, shape.unroll)?;
        let guard = b.new_block();
        let prepare = b.new_block();
        let body = b.new_block();
        let latch = b.new_block();
        let done = b.new_block();
        let start = b.func.insts.len() as u32;
        let (ok, mut next, after) = setup.guard(b, &self, p, shape);
        b.seal_block(
            guard,
            start,
            Terminator::Bz {
                cond: ok,
                target: first_body,
                fall_through: prepare,
            },
        );
        let start = b.func.insts.len() as u32;
        for id in after {
            replay(b, id, &mut next);
        }
        let zero = b.push_inst(Inst::Imm(0), false);
        b.seal_block(prepare, start, Terminator::Jmp(body));
        let start = b.func.insts.len() as u32;
        let offset = b.push_inst(
            Inst::Phi {
                incoming: vec![(prepare, zero)],
                kind: LoadKind::I64,
            },
            false,
        );
        let mut first = Rename::from([(iv, offset)]);
        next.insert(iv, offset);
        for group in groups {
            group.emit(b, &mut first, &mut next);
        }
        let advance = imm(
            b,
            BinOp::Add,
            offset,
            i64::from(p.bytes) * i64::from(shape.unroll),
        );
        if let Inst::Phi { incoming, .. } = &mut b.func.insts[offset as usize] {
            incoming.push((latch, advance));
        }
        b.seal_block(body, start, Terminator::Jmp(latch));
        let start = b.func.insts.len() as u32;
        let more = op(b, BinOp::Ne, advance, end);
        b.seal_block(
            latch,
            start,
            Terminator::Bnz {
                cond: more,
                target: body,
                fall_through: done,
            },
        );
        let start = b.func.insts.len() as u32;
        let i2 = imm(b, BinOp::Add, self.index, 2);
        if let Inst::Phi { incoming, .. } = &mut b.func.insts[self.index as usize] {
            incoming.push((done, i2));
        }
        if let BoundVal::Countdown(c) = self.bound {
            let n2 = imm(b, BinOp::Sub, c.phi, 2);
            if let Inst::Phi { incoming, .. } = &mut b.func.insts[c.phi as usize] {
                incoming.push((done, n2));
            }
        }
        b.seal_block(done, start, Terminator::Jmp(self.header));
        b.func.blocks[entry as usize].terminator = Terminator::Jmp(guard);
        if let Inst::Phi { incoming, .. } = &mut b.func.insts[iv as usize] {
            for (from, _) in incoming {
                if *from == entry {
                    *from = guard;
                }
            }
        }
        Some(())
    }
}

// Each unrolled vector group ends with its only store. Verify the load
// we forward reads exactly that location before changing any control flow.
struct Group {
    start: ValueId,
    addr: ValueId,
    load: ValueId,
    value: ValueId,
    store: ValueId,
}

fn groups(f: &FunctionSsa, body: BlockId, unroll: u8) -> Option<(ValueId, Vec<Group>)> {
    let mut ids = f.blocks[body as usize].inst_range.clone();
    let iv = ids.next()?;
    if !matches!(
        f.insts[iv as usize],
        Inst::Phi {
            kind: LoadKind::I64,
            ..
        }
    ) {
        return None;
    }
    let mut groups = Vec::new();
    for _ in 0..unroll {
        let start = ids.start;
        let store = ids.find(|&id| matches!(f.insts[id as usize], Inst::Store { .. }))?;
        let Inst::Store {
            addr, value, disp, ..
        } = f.insts[store as usize]
        else {
            return None;
        };
        if !(start..store).contains(&value)
            || !(iv + 1..store).contains(&addr)
            || (start..store).any(|id| matches!(f.insts[id as usize], Inst::Phi { .. }))
        {
            return None;
        }
        let load = (start..store).find(|&id| {
            matches!(f.insts[id as usize],
                Inst::Load { addr: a, disp: d, .. } if a == addr && d == disp)
        })?;
        groups.push(Group {
            start,
            addr,
            load,
            value,
            store,
        });
    }
    Some((iv, groups))
}

impl Group {
    // Preserve both rounding points. Reuse the first result as the
    // second destination load and write back only after both updates.
    fn emit(self, b: &mut Builder<'_>, first: &mut Rename, next: &mut Rename) {
        for id in self.start..self.store {
            replay(b, id, first);
        }
        next.insert(self.load, first[&self.value]);
        next.insert(self.addr, first[&self.addr]);
        for id in self.start..=self.store {
            if id != self.load && id != self.addr {
                replay(b, id, next);
            }
        }
    }
}
