//! Copies of a loop whose body branches.
//!
//! A loop over the pairs of a few objects runs its inner loop from `i + 1` on,
//! so that the trip count of that one is constant in each iteration of the
//! outer loop only. The outer loop gives way to a copy of its body for each
//! iteration, inner loops included, and [`super::find_unrollable`] expands
//! those. A loop with an `if` in its body does likewise.
//!
//! A way out of the body that leads to no return, such as the panic of a check, is copied
//! along ([`super::exits`]).
//!
//! The copies share the limits of an expanded loop: what they hold once the
//! inner loops are expanded too is at most `MAX_REGION_INSTS`, and half as much
//! with an `if` alone, of which an iteration runs a part. The arithmetic of the
//! counters, which folds, is not counted.

use super::super::inline::live_inst_mask;
use super::super::layout::NaturalLoop;
use super::*;
use crate::badc_codegen::ir::is_fp_arith_op;
use crate::hash::HashMap;

/// Inner loops that the copies of one loop hold at most.
pub(super) const MAX_LOOPS: usize = 15;
/// The blocks of the copies of a loop with checks, each of which has a block of its own.
const MAX_CHECKED_BLOCKS: usize = 4 * MAX_REGION_BLOCKS;

/// A loop to copy: its blocks in ascending order, and how often it runs.
pub(super) struct Nest {
    header: BlockId,
    counter: Counter,
    body: Vec<BlockId>,
    trips: usize,
    /// The blocks that the ways out of the body lead to, and the values of the body that
    /// they read.
    behind: BTreeSet<BlockId>,
    read: BTreeSet<ValueId>,
}

/// Copies the body of `nest` for each iteration.
pub(super) fn expand(func: &mut FunctionSsa, mut nest: Nest) {
    #[cfg(feature = "codegen_test")]
    if std::env::var("BADC_LOG_UNROLL").is_ok() {
        let (name, h, trips) = (&func.name, nest.header, nest.trips);
        eprintln!("[unroll] {name}: nest header=b{h} trip={trips}");
    }
    exits::drop_dead(func, &nest.behind);
    if !nest.read.is_empty() {
        exits::put_in_slots(func, &nest.body, &nest.behind, &nest.read);
        let preds = SuccGraph::current(func).preds();
        nest.counter = Counter::of(func, nest.header, &nest.body, &preds)
            .expect("the loop counts as before, with other numbers for its values");
    }
    copy(func, &nest);
    if !nest.read.is_empty() {
        mem2reg::run(func);
    }
}

/// A loop inside of the one to copy, with the size of its header and of all of
/// its blocks.
struct Inner {
    counter: Counter,
    header: usize,
    all: usize,
}

/// The first loop of `func` that qualifies and whose copies hold at most
/// `max_loops` inner loops.
pub(super) fn find(
    func: &FunctionSsa,
    Loops { preds, all: loops }: &Loops,
    max_loops: usize,
) -> Option<Nest> {
    let mut live: Option<Vec<bool>> = None;
    loops.iter().find_map(|outer| {
        // The loops are in the order of their headers.
        let headed = |&b: &BlockId| loops.binary_search_by_key(&b, |l| l.header).ok();
        let inner: Vec<&NaturalLoop> = (outer.body.iter().filter_map(headed))
            .map(|i| &loops[i])
            .filter(|l| l.header != outer.header)
            .collect();
        let is_kept = match inner.len() {
            0 => !is_forked(func, outer),
            n => n > max_loops,
        };
        if is_kept || !can_copy(func, outer) {
            return None;
        }
        let counter = Counter::of(func, outer.header, &outer.body, preds)?;
        let is_outside = |v: ValueId| {
            let holds = |&b: &BlockId| func.blocks[b as usize].inst_range.contains(&v);
            !outer.body.iter().any(holds)
        };
        if !counter.phis.iter().all(|&(_, init, _)| is_outside(init)) {
            return None;
        }
        // Each inner loop has the shape that expands, and some of them a trip
        // count that the outer loop decides.
        let mut counters: Vec<Counter> = Vec::new();
        for l in &inner {
            let shape = try_shape(func, l.header, &l.body, preds, |_| Some(0))?;
            if shape.chain_exits.iter().any(Option::is_some) {
                return None;
            }
            counters.push(Counter::of(func, l.header, &l.body, preds)?);
        }
        if !inner.is_empty() && counters.iter().all(|c| c.trips(func).is_some()) {
            return None;
        }
        let live = live.get_or_insert_with(|| live_inst_mask(func));
        let phis = (counters.iter().chain([&counter]))
            .flat_map(|c| (c.phis.iter().map(|p| p.0)).chain(c.merges.iter().map(|m| m.phi)));
        let known = in_copies(func, &outer.body, &phis.collect());
        let is_formed = |v: &ValueId| {
            let emits = live[*v as usize] && !func.insts[*v as usize].is_lifetime_marker();
            emits && known[v] == InCopy::Formed
        };
        let size = |blocks: &[BlockId]| {
            let insts = (blocks.iter()).flat_map(|&b| func.blocks[b as usize].inst_range.clone());
            insts.filter(is_formed).count()
        };
        let sized = |(counter, l): (Counter, &&NaturalLoop)| Inner {
            counter,
            header: size(&[l.header]),
            all: size(&l.body),
        };
        let counters: Vec<Inner> = counters.into_iter().zip(&inner).map(sized).collect();
        let around = size(&outer.body) - counters.iter().map(|c| c.all).sum::<usize>();
        let trips = trips(func, &counter, &counters, around, max_loops)?;
        let max_blocks = match exits::has_way_out(func, outer) {
            true => MAX_CHECKED_BLOCKS,
            false => MAX_REGION_BLOCKS,
        };
        let is_large =
            trips * around > MAX_EXIT_REGION_INSTS || trips * outer.body.len() > max_blocks;
        if is_large && inner.is_empty() {
            return None;
        }
        let behind = exits::dead_ends(func, outer)?;
        let read = exits::read_behind(func, &outer.body, &behind)?;
        Some(Nest {
            header: outer.header,
            counter,
            body: outer.body.clone(),
            trips,
            behind,
            read,
        })
    })
}

/// Whether a block of `l` branches to two of its blocks.
pub(super) fn is_forked(func: &FunctionSsa, l: &NaturalLoop) -> bool {
    l.body.iter().any(|&b| {
        b != l.header
            && matches!(
                func.blocks[b as usize].terminator,
                Terminator::Bz { target, fall_through, .. }
                | Terminator::Bnz { target, fall_through, .. }
                    if l.contains(target) && l.contains(fall_through)
            )
    })
}

/// Whether each block of `l` ends in a branch that goes on in the loop, but for the exit of
/// its header, and none holds anything that has to stay single.
pub(super) fn can_copy(func: &FunctionSsa, l: &NaturalLoop) -> bool {
    l.body.iter().all(|&b| {
        let block = &func.blocks[b as usize];
        let stays = match block.terminator {
            Terminator::Jmp(t) => l.contains(t),
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => b == l.header || l.contains(target) || l.contains(fall_through),
            _ => false,
        };
        let mut insts = block.inst_range.clone();
        stays && insts.all(|v| is_cloneable(&func.insts[v as usize]))
    })
}

/// What a value of the loop is in a copy, where the counters are constants.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum InCopy {
    Constant,
    /// A constant and an address from outside of the loop, which the accesses
    /// take as their displacement and base.
    Displaced,
    Formed,
}

/// What each value of the blocks `body` is in a copy. Which input one of the
/// `phis` takes is known there, so that it is a constant if all of them are,
/// and an address in the same way.
fn in_copies(
    func: &FunctionSsa,
    body: &[BlockId],
    phis: &BTreeSet<ValueId>,
) -> HashMap<ValueId, InCopy> {
    use InCopy::{Constant, Displaced, Formed};
    let outside = |v: ValueId| match func.insts[v as usize] {
        Inst::Imm(_) => Constant,
        _ => Displaced,
    };
    let insts: Vec<ValueId> = (body.iter())
        .flat_map(|&b| func.blocks[b as usize].inst_range.clone())
        .collect();
    let mut known: HashMap<ValueId, InCopy> = insts.iter().map(|&v| (v, Constant)).collect();
    let mut is_settled = false;
    while !is_settled {
        is_settled = true;
        for &v in &insts {
            let of = |v: ValueId| known.get(&v).copied().unwrap_or_else(|| outside(v));
            let new = match func.insts[v as usize] {
                Inst::Imm(_) => Constant,
                Inst::LocalAddr(_) | Inst::ImmData(_) => Displaced,
                Inst::Phi { ref incoming, .. } if phis.contains(&v) => {
                    let inputs = incoming.iter().map(|&(_, v)| of(v));
                    inputs.max().unwrap_or(Formed)
                }
                Inst::NonZero(value) => of(value),
                Inst::Extend { value, .. } if of(value) == Constant => Constant,
                Inst::BinopI { op, lhs, .. } if !is_fp_arith_op(op) => match (op, of(lhs)) {
                    (_, Constant) => Constant,
                    (BinOp::Add | BinOp::Sub, Displaced) => Displaced,
                    _ => Formed,
                },
                Inst::Binop { op, lhs, rhs } if !is_fp_arith_op(op) => {
                    match (op, of(lhs), of(rhs)) {
                        (_, Constant, Constant) => Constant,
                        (BinOp::Add, Constant, Displaced)
                        | (BinOp::Add | BinOp::Sub, Displaced, Constant) => Displaced,
                        _ => Formed,
                    }
                }
                _ => Formed,
            };
            is_settled &= known.insert(v, new) == Some(new);
        }
    }
    known
}

/// The trip count of the outer loop, if its copies with the `inner` loops
/// expanded fit the limits. `around` is the size of the rest.
fn trips(
    func: &FunctionSsa,
    outer: &Counter,
    inner: &[Inner],
    around: usize,
    max_loops: usize,
) -> Option<usize> {
    let count = outer.trips(func).filter(|&n| n <= MAX_TRIP)?;
    let mut steps = Steps::start(func, outer, &BTreeMap::new());
    let mut size = 0;
    for k in 1..=count {
        size += around;
        for l in inner {
            let trips = Steps::start(func, &l.counter, &steps.state).count();
            let trips = trips.or_else(|| way(func, &l.counter)?.trips(|v| steps.value(v)))?;
            size += trips * l.all + l.header;
        }
        if size > MAX_REGION_INSTS || k * inner.len() > max_loops {
            return None;
        }
        steps.step();
    }
    Some(count)
}

/// Puts `trips` copies of the loop of `nest` in its place, and one more of its
/// header, whose values are those that the code after the loop reads.
fn copy(func: &mut FunctionSsa, nest: &Nest) {
    let (n_blocks, stride) = (func.blocks.len(), nest.body.len());
    let place = |b: BlockId| nest.body.binary_search(&b).ok();
    // The id of block `b` in copy `k`, until the blocks are numbered. The last
    // copy has the header alone.
    let copied = |k: usize, b: BlockId| match place(b) {
        Some(i) => (n_blocks + k * stride + if k == nest.trips { 0 } else { i }) as BlockId,
        None => b,
    };
    let mut new_bid: Vec<BlockId> = vec![BlockId::MAX; n_blocks + nest.trips * stride + 1];
    // The old block that each new one is, and the copy it belongs to.
    let mut order: Vec<(BlockId, Option<usize>)> = Vec::new();
    for b in 0..n_blocks as BlockId {
        if b == nest.header {
            let first = order.len() as BlockId;
            for k in 0..nest.trips {
                order.extend(nest.body.iter().map(|&b| (b, Some(k))));
            }
            order.push((nest.header, Some(nest.trips)));
            for (id, new) in new_bid[n_blocks..].iter_mut().zip(first..) {
                *id = new;
            }
            // The rest of the function enters the first copy.
            let entry = new_bid[copied(0, nest.header) as usize];
            for &old in &nest.body {
                new_bid[old as usize] = entry;
            }
        } else if place(b).is_none() {
            new_bid[b as usize] = order.len() as BlockId;
            order.push((b, None));
        }
    }

    // First the instructions as they are, so that each has its new id: by copy,
    // and for the rest of the function.
    let mut is_inside: Vec<bool> = vec![false; func.insts.len()];
    for &b in &nest.body {
        for v in func.blocks[b as usize].inst_range.clone() {
            is_inside[v as usize] = true;
        }
    }
    let taken = taken(func, &nest.body, live_inst_mask(func));
    let mut within: Vec<BTreeMap<ValueId, ValueId>> = vec![BTreeMap::new(); nest.trips + 1];
    let mut outside: Vec<ValueId> = vec![NO_VALUE; func.insts.len()];
    let mut tape = Rebuild::with_capacity(func.insts.len());
    let mut ranges: Vec<core::ops::Range<ValueId>> = Vec::new();
    for &(b, k) in &order {
        let start = tape.next();
        for v in func.blocks[b as usize].inst_range.clone() {
            let inst = &func.insts[v as usize];
            match k {
                None => outside[v as usize] = tape.keep(func, v, inst.clone()),
                // A copy has the values of the header's phis from the one before.
                Some(_) if b == nest.header && matches!(inst, Inst::Phi { .. }) => {}
                Some(k) if taken[v as usize] => {
                    within[k].insert(v, tape.keep(func, v, inst.clone()));
                }
                Some(_) => {}
            }
        }
        ranges.push(start..tape.next());
    }
    let value = |within: &[BTreeMap<ValueId, ValueId>], k: usize, v: ValueId| {
        if is_inside.get(v as usize) == Some(&true) {
            within[k].get(&v).copied().unwrap_or(NO_VALUE)
        } else {
            map_v(v, &outside)
        }
    };
    for k in 0..=nest.trips {
        let bound = nest.counter.phis.iter().map(|&(phi, init, back)| match k {
            0 => (phi, value(&within, 0, init)),
            _ => (phi, value(&within, k - 1, back)),
        });
        let bound: Vec<(ValueId, ValueId)> = bound.collect();
        within[k].extend(bound);
    }

    // Then the operands and the branches. What follows the loop comes from the
    // last copy.
    let mut blocks: Vec<Block> = Vec::with_capacity(order.len());
    for (&(b, k), range) in order.iter().zip(&ranges) {
        let view = k.unwrap_or(nest.trips);
        for v in range.clone() {
            let inst = &mut tape.insts_mut()[v as usize];
            if let Inst::Phi { incoming, .. } = inst {
                // Behind a way out of the body there is one from each copy.
                let from_each = |b: BlockId| k.is_none() && b != nest.header && place(b).is_some();
                let ways = incoming
                    .iter()
                    .flat_map(|&(from, v)| match from_each(from) {
                        true => (0..nest.trips).map(|k| (k, from, v)).collect(),
                        false => vec![(view, from, v)],
                    });
                let ways = ways.map(|(k, from, v)| (copied(k, from), value(&within, k, v)));
                *incoming = ways.collect();
            } else {
                inst.for_each_operand_mut(|v| *v = value(&within, view, *v));
            }
        }
        let old = &func.blocks[b as usize];
        let mut terminator = old.terminator;
        let next = |to: BlockId| match k {
            Some(k) if to == nest.header => copied(k + 1, to),
            Some(k) => copied(k, to),
            None => to,
        };
        match &mut terminator {
            _ if b == nest.header => {
                terminator = Terminator::Jmp(if view == nest.trips {
                    nest.counter.exit
                } else {
                    copied(view, nest.counter.enter)
                });
            }
            Terminator::Jmp(t) => *t = next(*t),
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => (*target, *fall_through) = (next(*target), next(*fall_through)),
            _ => {}
        }
        terminator.for_each_operand_mut(|v| *v = value(&within, view, *v));
        blocks.push(Block {
            start_pc: old.start_pc,
            term_src: old.term_src,
            inst_range: range.clone(),
            terminator,
        });
    }
    tape.install(func);
    func.blocks = blocks.into();
    super::super::remap_blocks::remap_block_ids(func, &new_bid);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::passes::constfold;
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    use crate::badc_codegen::target::Target;
    use crate::{CompileOptions, Compiler};

    /// The loops that are left of those of function `f`.
    fn loops_left(src: &str) -> usize {
        natural_loops(&expanded(src)).len()
    }

    /// Function `f` as the pass leaves it.
    fn expanded(src: &str) -> FunctionSsa {
        let target = Target::LinuxAarch64;
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = Compiler::with_options(src.into(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{e}: {src}"));
        let mut funcs = produce_ssa_funcs(&program, target, true, true).expect(src);
        let f = funcs.iter_mut().find(|f| f.name == "f").expect("f");
        mem2reg::run(f);
        constfold::run_one(f);
        run_one(f);
        crate::badc_codegen::ssa::verify::after_pass(core::slice::from_ref(f), src);
        f.clone()
    }

    /// The inner loop has a constant trip count in each iteration of the outer
    /// one, and neither has one of its own.
    #[test]
    fn a_loop_around_one_that_counts_from_its_index_expands() {
        for src in [
            "double f(double *p) {
               double s = 0;
               for (int i = 0; i < 5; i++)
                 for (int j = i + 1; j < 5; j++) s += __builtin_sqrt(p[i] * p[j]);
               return s;
             }",
            "long f(long *p) {
               long i, j = 9;
               for (i = 6; i > 0; i -= 2)
                 for (j = 0; j < i; j++) p[j] += i;
               return i * 100 + j;
             }",
            // The count is one of two values, which the outer loop decides.
            "double f(double *p) {
               double s = 0;
               for (int i = 0; i < 6; i++) {
                 int j = i + 1, n = 0;
                 if (j <= 4) n = 5 - j;
                 for (; n != 0; n--, j++) s += p[i] * p[j];
               }
               return s;
             }",
            // The inner loop steps an address, up to an end that depends on
            // the outer one.
            "void f(double *p) {
               for (unsigned long n = 5; n != 0;) {
                 double *a = p++;
                 n--;
                 for (double *b = p; b != p + n; b++) *a += *b;
               }
             }",
            // The outer one steps an address, too.
            "void f(double *p) {
               long i = 1;
               for (double *a = p; a != p + 5; a++, i++) {
                 double *b = p + i;
                 for (double *e = b + (5 - i); b != e; b++) *a += *b;
               }
             }",
            // Two inner loops, and values that change places.
            "long f(long *p, long a, long b) {
               for (int i = 0; i < 3; i++) {
                 for (int j = 0; j < i; j++) p[j] = a;
                 for (int j = i; j < 3; j++) p[j] += b;
                 long t = a; a = b; b = t;
               }
               return a - b;
             }",
        ] {
            assert_eq!(loops_left(src), 0, "{src}");
        }
    }

    /// Two arrays of one length are read together, and each has an end. The one
    /// that is tested second is not reached: the loop is copied as one with a
    /// single end, or keeps one test. An end that is or may be nearer stays.
    #[test]
    fn an_end_that_the_first_one_comes_ahead_of_goes() {
        let sized = |second: &str| {
            format!(
                "long h(long *, long *);
                 long f(void) {{
                   long a[4], b[8], s = h(a, b), *x = a, *y = b;
                   for (; x != a + 4; x++, y++) {{
                     if (y == b + {second}) return -1;
                     if (*x - *y > s) s = *x - *y;
                   }}
                   return s;
                 }}"
            )
        };
        assert_eq!(loops_left(&sized("4")), 0);
        assert_eq!(loops_left(&sized("7")), 0);
        assert_eq!(loops_left(&sized("3")), 1);
        let ends = |second: &str, body: &str| {
            let f = expanded(&format!(
                "void f(double *p, double *q, long n, long m) {{
                   for (double *e = p + n, *g = q + {second}; p != e; p++) {{ {body} }}
                 }}"
            ));
            let is_fork =
                |b: &&Block| matches!(b.terminator, Terminator::Bz { .. } | Terminator::Bnz { .. });
            f.blocks.iter().filter(is_fork).count()
        };
        let ahead = "if (q == g) return; *p += *q++;";
        assert_eq!(ends("n", ahead), 1);
        assert_eq!(ends("m", ahead), 2);
        assert_eq!(ends("n - 1", ahead), 2);
        assert_eq!(ends("n", "*p += *q++; if (q == g) return;"), 2);
    }

    /// A function has as many loops as it has operations on whole arrays.
    #[test]
    fn every_loop_of_a_function_with_many_expands() {
        let one = "for (int i = 0; i < 4; i++) p[i] = p[i] * k + p[3 - i];\n";
        let src = format!("void f(double *p, double k) {{ {} }}", one.repeat(20));
        assert_eq!(loops_left(&src), 0);
    }

    /// 10 copies of 60 instructions, of which 16 form the addresses of two
    /// elements: a displacement in each copy, also of an address that is
    /// stepped. The end of an object's lifetime is no code either.
    #[test]
    fn the_addresses_of_the_elements_of_a_pair_have_no_size() {
        let objects = "{ double t[2]; (void)t; }".repeat(16);
        for pairs in [
            "for (int i = 0; i < 5; i++)
               for (int j = i + 1; j < 5; j++) { struct b *a = p + i, *b = p + j;",
            "for (unsigned long n = 5; n != 0;) {
               struct b *a = p++;
               n--;
               for (struct b *b = p; b != p + n; b++) {",
        ] {
            let ends = "}".repeat(pairs.matches('{').count());
            let src = format!(
                "struct b {{ double x, y, z, u, v, w, m; }};
                 void f(struct b *p, double t) {{
                   {pairs}
                     {objects}
                     double x = a->x - b->x, y = a->y - b->y, z = a->z - b->z;
                     double d = x * x + y * y + z * z, g = t / (d * __builtin_sqrt(d));
                     double k = a->m * g, c = b->m * g;
                     a->u -= x * c, a->v -= y * c, a->w -= z * c;
                     b->u += x * k, b->v += y * k, b->w += z * k;
                   {ends}
                 }}"
            );
            assert_eq!(loops_left(&src), 0, "{src}");
        }
    }

    #[test]
    fn a_loop_with_an_if_in_its_body_expands() {
        let greatest = |n: usize, body: &str| {
            format!(
                "double f(double *p, double *q) {{
                   double m = 0;
                   for (int i = 0; i < {n}; i++) {{ double d = p[i] - q[i]; {body} q[i] = p[i]; }}
                   return m;
                 }}"
            )
        };
        assert_eq!(loops_left(&greatest(4, "if (d > m) m = d;")), 0);
        // 24 blocks, and 300 instructions, are the most.
        assert_eq!(loops_left(&greatest(16, "if (d > m) m = d;")), 1);
        let long = "if (d > m) m = d * p[i] + d * d + p[i] * q[i] + d * m;".repeat(3);
        assert_eq!(loops_left(&greatest(5, &long)), 1);
    }

    /// A `continue` leads back to the header as well as the end of the body, and a check
    /// leads out of it, to a call that does not return and reads what it was about.
    #[test]
    fn a_loop_with_checks_and_a_continue_expands() {
        let checked = |n: usize, check: &str| {
            format!(
                "_Noreturn void fail(long, long);
                 int stop(long);
                 long f(long *p, long *q, long n) {{
                   long s = 0;
                   for (long i = 0; i < {n}; i++) {{
                     if (p[i] == 0) continue;
                     long k = i + p[i];
                     {check}
                     s += q[k] / p[i];
                   }}
                   return s;
                 }}"
            )
        };
        let fails = "if (k >= n) fail(k, s);";
        assert_eq!(loops_left(&checked(3, fails)), 0);
        assert_eq!(loops_left(&checked(16, fails)), 0);
        assert_eq!(loops_left(&checked(17, fails)), 1);
        // One call for all copies, which merges what they pass.
        let f = expanded(&checked(3, fails));
        let calls = f
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Call { .. } | Inst::CallExt { .. }));
        assert_eq!(calls.count(), 1);
        let merges = f
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Phi { incoming, .. } if incoming.len() == 3));
        assert!(merges.count() >= 2, "{:?}", f.insts);
        // From the way out one gets to the return, or back.
        assert_eq!(loops_left(&checked(3, "if (k >= n) break;")), 1);
        assert_eq!(
            loops_left(&checked(3, "if (k >= n && stop(k)) return k;")),
            1
        );
    }

    #[test]
    fn a_nest_past_the_limits_or_of_another_shape_stays() {
        for src in [
            // Nothing says how often the inner loop runs.
            "void f(long *p, int n) {
               for (int i = 0; i < 5; i++) for (int j = i; j < n; j++) p[j] += i;
             }",
            "void f(long *p, int a) {
               for (int i = 0; i < 5; i++) {
                 int n = 0;
                 if (i < a) n = 5 - i;
                 for (int j = i; n != 0; n--, j++) p[j] += i;
               }
             }",
            // 120 copies of a body of more than 5 instructions.
            "void f(long *p) {
               for (int i = 0; i < 16; i++)
                 for (int j = i + 1; j < 16; j++) p[j] = p[i] * 3 + (p[j] ^ i) * 5;
             }",
            // A way out of the outer loop, and an access that stays single.
            "int f(long *p) {
               for (int i = 0; i < 5; i++) {
                 if (p[i]) return i;
                 for (int j = i + 1; j < 5; j++) p[j] += i;
               }
               return 9;
             }",
            "void f(volatile long *p) {
               for (int i = 0; i < 5; i++) for (int j = i + 1; j < 5; j++) p[j] = i;
             }",
            "void f(long *p, void **q) {
               for (int i = 0; i < 5; i++) {
                 for (int j = i + 1; j < 5; j++) p[j] += i;
               next: *q = &&next;
               }
             }",
        ] {
            assert_eq!(loops_left(src), 2, "{src}");
        }
    }
}
