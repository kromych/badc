//! Build the vector loop and scalar tail from a checked loop plan.

use super::super::super::index_fold::{DispMode, displacement_reaches};
use super::*;
use crate::badc_codegen::target::Target;

mod jam;
mod reuse;

struct Builder<'a> {
    func: &'a mut FunctionSsa,
    scope_block: BlockId,
}

impl<'a> Builder<'a> {
    fn push_inst(&mut self, inst: Inst, is_f32: bool) -> ValueId {
        let id = self.func.insts.len() as ValueId;
        self.func.insts.push(inst);
        if !self.func.inst_src.is_empty() {
            self.func.inst_src.push(InstSrc::default());
        }
        if !self.func.f32_values.is_empty() || is_f32 {
            if self.func.f32_values.len() < id as usize {
                self.func.f32_values.resize(id as usize, false);
            }
            self.func.f32_values.push(is_f32);
        }
        if !self.func.cmp32.is_empty() {
            self.func.cmp32.push(false);
        }
        if !self.func.div32.is_empty() {
            self.func.div32.push(false);
        }
        id
    }

    fn new_block(&mut self) -> BlockId {
        let pos = self.func.insts.len() as u32;
        let bid = self.func.blocks.len() as BlockId;
        self.func.push_block_in_scope_of(
            Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: pos..pos,
                terminator: Terminator::Unreachable,
            },
            self.scope_block,
        );
        bid
    }

    fn seal_block(&mut self, bid: BlockId, start: u32, term: Terminator) {
        let end = self.func.insts.len() as u32;
        self.func.blocks[bid as usize].inst_range = start..end;
        self.func.blocks[bid as usize].terminator = term;
    }
}

struct EmitCtx<'a> {
    pre: BlockId,
    idom: alloc::sync::Arc<Vec<BlockId>>,
    dom: DomOrder,
    holder: Vec<BlockId>,
    body_op_set: BTreeSet<ValueId>,
    /// Values of the loop, as computed ahead of it for the first iteration.
    dom_scalar_cache: BTreeMap<ValueId, ValueId>,
    splat_cache: BTreeMap<(ValueId, VecLane, u8), ValueId>,
    const_cache: BTreeMap<(u8, u8, i64), ValueId>,
    /// The vectors of one iteration are formed one after the other, as the
    /// iterations of a loop around this one take them.
    is_joined: bool,
    b: Builder<'a>,
}

impl<'a> EmitCtx<'a> {
    /// The iterations out of the first `n`, if given, that pass every limit.
    /// With `first` the value of the first one, iteration `k` passes
    /// `first + (k << s) < end` if `first <= end` and
    /// `k < (end - first) >> s`, and `first + (k << s) != end` if
    /// `k < (end - first) >> s`, modulo 2^64.
    fn within_limits(&mut self, plan: &LoopPlan, n: Option<ValueId>) -> ValueId {
        let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let select = |cond, a, b| Inst::Select {
            cond,
            a,
            b,
            kind: LoadKind::I64,
        };
        let mut n = n;
        for limit in &plan.limits {
            let &Limit {
                order,
                first,
                shift,
                end,
            } = limit;
            let start = match (first, &self.b.func.insts[plan.init as usize]) {
                (First::Index(offset), Inst::Imm(c)) => Some(c.wrapping_add(offset)),
                _ => None,
            };
            let first = match (start, first) {
                (Some(c), _) => self.b.push_inst(Inst::Imm(c), false),
                (None, First::Index(offset)) => {
                    let sum = Inst::BinopI {
                        op: BinOp::Add,
                        lhs: plan.init,
                        rhs_imm: offset,
                    };
                    self.b.push_inst(sum, false)
                }
                (None, First::Value(v)) => self.ensure_scalar(v),
            };
            let end = match end {
                End::Const(c) => self.b.push_inst(Inst::Imm(c), false),
                End::Value(v) => self.ensure_scalar(v),
            };
            let mut passes = self.b.push_inst(binop(BinOp::Sub, end, first), false);
            let ahead = match order {
                Order::Below => Some(BinOp::Le),
                Order::BelowUnsigned if start != Some(0) => Some(BinOp::Ule),
                Order::BelowUnsigned | Order::Unequal => None,
            };
            if let Some(op) = ahead {
                let none = self.b.push_inst(Inst::Imm(0), false);
                let is_ahead = self.b.push_inst(binop(op, first, end), false);
                passes = self.b.push_inst(select(is_ahead, passes, none), false);
            }
            if shift > 0 {
                let steps = Inst::BinopI {
                    op: BinOp::Shru,
                    lhs: passes,
                    rhs_imm: i64::from(shift),
                };
                passes = self.b.push_inst(steps, false);
            }
            if let Some(n) = n {
                let is_less = self.b.push_inst(binop(BinOp::Ult, passes, n), false);
                passes = self.b.push_inst(select(is_less, passes, n), false);
            }
            n = Some(passes);
        }
        n.expect("a count or a limit")
    }

    /// Whether `all` holds, if given, and two spans of bytes, each a start and
    /// an end, are apart.
    fn also_apart(
        &mut self,
        all: Option<ValueId>,
        (start, end): (ValueId, ValueId),
        (other, other_end): (ValueId, ValueId),
    ) -> ValueId {
        let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let ahead = self.b.push_inst(binop(BinOp::Ule, end, other), false);
        let behind = self.b.push_inst(binop(BinOp::Ule, other_end, start), false);
        let apart = self.b.push_inst(binop(BinOp::Or, ahead, behind), false);
        match all {
            None => apart,
            Some(all) => self.b.push_inst(binop(BinOp::And, all, apart), false),
        }
    }

    fn ensure_scalar(&mut self, v: ValueId) -> ValueId {
        if is_available_at_pre(v, self.pre, &self.idom, &self.dom, &self.holder) {
            return v;
        }
        if let Some(&cached) = self.dom_scalar_cache.get(&v) {
            return cached;
        }
        let mut inst = self.b.func.insts[v as usize].clone();
        assert!(
            !matches!(inst, Inst::Phi { .. }),
            "cannot clone phi into preheader"
        );
        let is_f32 = self.b.func.is_f32(v);
        inst.for_each_operand_mut(|op| {
            if *op != NO_VALUE {
                *op = self.ensure_scalar(*op);
            }
        });
        let new_id = self.b.push_inst(inst, is_f32);
        if let Some(&(_, sym)) = self
            .b
            .func
            .extern_imm_data_refs
            .iter()
            .find(|&&(id, _)| id == v)
        {
            self.b.func.extern_imm_data_refs.push((new_id, sym));
            self.b
                .func
                .extern_imm_data_refs
                .as_mut_slice()
                .sort_unstable();
        }
        self.dom_scalar_cache.insert(v, new_id);
        new_id
    }

    fn const_vec(&mut self, bytes: u8, sk: StoreKind, imm: i64) -> ValueId {
        let key = (sk.bytes(), bytes, imm);
        if let Some(&cv) = self.const_cache.get(&key) {
            return cv;
        }
        let cv = self.b.push_inst(
            Inst::VecConst {
                bits: VecBits::splat(imm, sk.bytes()),
                bytes,
            },
            false,
        );
        self.const_cache.insert(key, cv);
        cv
    }

    fn prep_invariant(&mut self, u: ValueId, lane: VecLane, bytes: u8) {
        if u == NO_VALUE
            || self.body_op_set.contains(&u)
            || self.splat_cache.contains_key(&(u, lane, bytes))
        {
            return;
        }
        if let Some((sk, imm)) = const_splat_imm(&self.b.func.insts[u as usize], lane) {
            let cv = self.const_vec(bytes, sk, imm);
            self.splat_cache.insert((u, lane, bytes), cv);
            return;
        }
        let dom_u = self.ensure_scalar(u);
        let sv = self.b.push_inst(
            Inst::VecSplat {
                value: dom_u,
                kind: lane.store_kind(),
                bytes,
            },
            false,
        );
        self.splat_cache.insert((u, lane, bytes), sv);
    }

    fn resolve_vec(
        &self,
        u: ValueId,
        lane: VecLane,
        bytes: u8,
        vec_val: &BTreeMap<ValueId, ValueId>,
    ) -> ValueId {
        vec_val
            .get(&u)
            .or_else(|| self.splat_cache.get(&(u, lane, bytes)))
            .copied()
            .expect("vector operand materialized")
    }

    fn prep_cmp_mask(&mut self, cmp: LaneCmp, bytes: u8) {
        self.prep_invariant(cmp.lhs, cmp.lane, bytes);
        self.prep_invariant(cmp.rhs, cmp.lane, bytes);
        if let Some(imm) = cmp.rhs_imm {
            self.const_vec(bytes, cmp.lane.store_kind(), imm);
        }
        if cmp.plan.invert {
            self.const_vec(bytes, StoreKind::I32, -1);
        }
        if cmp.plan.xor_sign_bias {
            let sb = 1i64 << (8 * u32::from(cmp.lane.bytes()) - 1);
            self.const_vec(bytes, cmp.lane.store_kind(), sb);
        }
    }

    fn emit_cmp_mask(
        &mut self,
        cmp: LaneCmp,
        bytes: u8,
        vec_val: &BTreeMap<ValueId, ValueId>,
    ) -> ValueId {
        let (cmp_lane, cmp_plan) = (cmp.lane, cmp.plan);
        let mut cl = self.resolve_vec(cmp.lhs, cmp_lane, bytes, vec_val);
        let mut cr = match cmp.rhs_imm {
            Some(imm) => self.const_cache[&(cmp_lane.bytes(), bytes, imm)],
            None => self.resolve_vec(cmp.rhs, cmp_lane, bytes, vec_val),
        };
        if cmp_plan.xor_sign_bias {
            let sb = 1i64 << (8 * u32::from(cmp_lane.bytes()) - 1);
            let bias_v = self.const_cache[&(cmp_lane.bytes(), bytes, sb)];
            cl = self.b.push_inst(
                Inst::VecBinop {
                    op: BinOp::Xor,
                    lane: cmp_lane,
                    bytes,
                    lhs: cl,
                    rhs: bias_v,
                },
                false,
            );
            cr = self.b.push_inst(
                Inst::VecBinop {
                    op: BinOp::Xor,
                    lane: cmp_lane,
                    bytes,
                    lhs: cr,
                    rhs: bias_v,
                },
                false,
            );
        }
        let args = if cmp_plan.swap {
            vec![cr, cl]
        } else {
            vec![cl, cr]
        };
        let mut mask = self.b.push_inst(
            Inst::SimdVal {
                op: cmp_plan.row,
                imm: cmp_plan.imm,
                args,
            },
            false,
        );
        if cmp_plan.invert {
            let ones = self.const_cache[&(4, bytes, -1)];
            mask = self.b.push_inst(
                Inst::VecBinop {
                    op: BinOp::Xor,
                    lane: VecLane::I32,
                    bytes,
                    lhs: mask,
                    rhs: ones,
                },
                false,
            );
        }
        mask
    }
}

fn emit_step_vec(b: &mut Builder<'_>, lane: VecLane, bytes: u8, vf: u8) -> ValueId {
    if lane == VecLane::I32 && vf.is_multiple_of(2) {
        let mut cur = b.push_inst(
            Inst::VecConst {
                bits: VecBits::splat(1i64 << 32, 8),
                bytes,
            },
            false,
        );
        for q in 1..(vf / 2) {
            let lo = i64::from(2 * q);
            let hi = lo + 1;
            let pair = b.push_inst(Inst::Imm(lo | (hi << 32)), false);
            cur = b.push_inst(
                Inst::VecInsert {
                    vec: cur,
                    value: pair,
                    off: q * 8,
                    kind: StoreKind::I64,
                    bytes,
                },
                false,
            );
        }
        return cur;
    }
    let sk = lane.store_kind();
    let w = lane.bytes();
    let mut cur = b.push_inst(
        Inst::VecConst {
            bits: VecBits::ZERO,
            bytes,
        },
        false,
    );
    for idx in 1..vf {
        let iv = b.push_inst(Inst::Imm(i64::from(idx)), false);
        cur = b.push_inst(
            Inst::VecInsert {
                vec: cur,
                value: iv,
                off: idx * w,
                kind: sk,
                bytes,
            },
            false,
        );
    }
    cur
}

fn emit_vec_extract_scalar(
    b: &mut Builder<'_>,
    vec_v: ValueId,
    lane: VecLane,
    bytes: u8,
    lane_idx: u8,
    extract_256: Option<u32>,
    hi128_cache: &mut BTreeMap<ValueId, ValueId>,
) -> ValueId {
    let byte_off = lane_idx * lane.bytes();
    let is_f32 = lane == VecLane::F32;
    let lkind = lane.load_kind();
    if bytes == 32
        && byte_off >= 16
        && let Some(ext_row) = extract_256
    {
        let hi = *hi128_cache.entry(vec_v).or_insert_with(|| {
            b.push_inst(
                Inst::SimdVal {
                    op: ext_row,
                    imm: Some(1),
                    args: vec![vec_v],
                },
                false,
            )
        });
        return b.push_inst(
            Inst::VecExtract {
                vec: hi,
                off: byte_off - 16,
                kind: lkind,
                bytes: 16,
            },
            is_f32,
        );
    }
    b.push_inst(
        Inst::VecExtract {
            vec: vec_v,
            off: byte_off,
            kind: lkind,
            bytes,
        },
        is_f32,
    )
}

fn emit_horiz_int_reduction(
    b: &mut Builder<'_>,
    hplan: HorizIntRedPlan,
    acc_lane: VecLane,
    vec_acc: ValueId,
    ext_kind: LoadKind,
) -> ValueId {
    let mut v16 = if let Some(ext128) = hplan.extract128 {
        let lo = b.push_inst(
            Inst::SimdVal {
                op: ext128,
                imm: Some(0),
                args: vec![vec_acc],
            },
            false,
        );
        let hi = b.push_inst(
            Inst::SimdVal {
                op: ext128,
                imm: Some(1),
                args: vec![vec_acc],
            },
            false,
        );
        emit_combine(b, hplan.op16, (acc_lane, 16), lo, hi)
    } else {
        vec_acc
    };

    if let Some(addv) = hplan.across16 {
        let reduced = b.push_inst(
            Inst::SimdVal {
                op: addv,
                imm: None,
                args: vec![v16],
            },
            false,
        );
        return b.push_inst(
            Inst::VecExtract {
                vec: reduced,
                off: 0,
                kind: ext_kind,
                bytes: 16,
            },
            false,
        );
    }

    if let Some((shift_row, is_a64_ext)) = hplan.byte_shift16 {
        let mut step = 8u8;
        while step >= acc_lane.bytes() {
            let args = if is_a64_ext {
                vec![v16, v16]
            } else {
                vec![v16]
            };
            let shifted = b.push_inst(
                Inst::SimdVal {
                    op: shift_row,
                    imm: Some(step),
                    args,
                },
                false,
            );
            v16 = emit_combine(b, hplan.op16, (acc_lane, 16), v16, shifted);
            step /= 2;
        }
        return b.push_inst(
            Inst::VecExtract {
                vec: v16,
                off: 0,
                kind: ext_kind,
                bytes: 16,
            },
            false,
        );
    }

    let e0 = b.push_inst(
        Inst::VecExtract {
            vec: v16,
            off: 0,
            kind: LoadKind::I64,
            bytes: 16,
        },
        false,
    );
    let e1 = b.push_inst(
        Inst::VecExtract {
            vec: v16,
            off: 8,
            kind: LoadKind::I64,
            bytes: 16,
        },
        false,
    );
    let op = hplan.scalar.expect("an operation of scalars");
    b.push_inst(
        Inst::Binop {
            op,
            lhs: e0,
            rhs: e1,
        },
        false,
    )
}

fn emit_combine(
    b: &mut Builder<'_>,
    plan: CombinePlan,
    (lane, bytes): (VecLane, u8),
    x: ValueId,
    y: ValueId,
) -> ValueId {
    match plan {
        CombinePlan::One(op) => b.push_inst(op.emit(lane, bytes, x, y), false),
        CombinePlan::Greater { cmp, blend, is_max } => {
            let compare = Inst::SimdVal {
                op: cmp,
                imm: None,
                args: vec![x, y],
            };
            let mask = b.push_inst(compare, false);
            let (x, y) = if is_max { (x, y) } else { (y, x) };
            b.push_inst(blend.emit(mask, x, y), false)
        }
    }
}

/// What the scalar loop keeps of `init` and of `value`, the result of the
/// vector loop.
fn emit_choice(
    b: &mut Builder<'_>,
    choice: Choice,
    phi: ValueId,
    init: ValueId,
    value: ValueId,
) -> ValueId {
    let Inst::Binop { op, lhs, rhs } = b.func.insts[choice.cmp as usize] else {
        unreachable!("a choice is by a comparison of two values")
    };
    let kept = if choice.feed_is_lhs { rhs } else { lhs };
    let init_read = if kept == phi {
        init
    } else {
        let mut extend = b.func.insts[kept as usize].clone();
        extend.for_each_operand_mut(|v| *v = init);
        b.push_inst(extend, false)
    };
    let (lhs, rhs) = if choice.feed_is_lhs {
        (value, init_read)
    } else {
        (init_read, value)
    };
    let cond = b.push_inst(Inst::Binop { op, lhs, rhs }, false);
    if is_cmp32(&b.func.cmp32, choice.cmp) {
        b.func.cmp32[cond as usize] = true;
    }
    let init = if choice.keeps_extended {
        init_read
    } else {
        init
    };
    let (a, other) = if choice.when {
        (value, init)
    } else {
        (init, value)
    };
    let select = Inst::Select {
        cond,
        a,
        b: other,
        kind: LoadKind::I64,
    };
    b.push_inst(select, false)
}

// A pair of short vector updates can share the address calculations.
// Keep the vector groups in order for dependences one vector apart.
fn unroll_factor(plan: &LoopPlan) -> u8 {
    if !plan.reductions.is_empty()
        || plan.const_trip.is_some_and(|n| n < 4 * u64::from(plan.vf))
        || plan.ops.len() > 5
        || !plan.ops.iter().all(|op| op.bytes == plan.bytes)
        || !matches!(plan.ops.last().map(|op| &op.op), Some(VecOp::Store { .. }))
    {
        return 1;
    }
    let body = &plan.ops[..plan.ops.len() - 1];
    let copy = matches!(
        body,
        [ScheduledOp {
            op: VecOp::Load { .. },
            ..
        }]
    );
    let update = matches!(plan.lane, VecLane::F32 | VecLane::F64)
        && body.iter().any(|op| matches!(op.op, VecOp::Load { .. }))
        && body.iter().all(|op| {
            matches!(
                op.op,
                VecOp::Load { .. } | VecOp::Binary { .. } | VecOp::Simd { .. }
            )
        });
    if copy || update { 2 } else { 1 }
}

pub(super) fn apply_plan(
    func: &mut FunctionSsa,
    opts: &Options,
    plan: &LoopPlan,
) -> (BlockId, bool) {
    let exact_const_trip = plan.const_trip.filter(|&ct| {
        plan.runtime_checks.is_empty()
            && plan.load_checks.is_empty()
            && ct >= u64::from(plan.vf)
            && ct <= 0x4000_0000
            && ct.is_multiple_of(u64::from(plan.vf))
            && matches!(func.insts[plan.init as usize], Inst::Imm(a) if a >= 0)
            && matches!(plan.bound, BoundVal::Const(b) if b > 0 && b <= i64::from(i32::MAX))
            && plan.body_blocks.iter().all(|&bb| {
                func.blocks[bb as usize]
                    .inst_range
                    .clone()
                    .all(|pc| !func.insts[pc as usize].is_lifetime_marker())
            })
    });
    let idom = dominators(func);
    let dom = DomOrder::build(&idom);
    let holder = build_inst_holders(func);
    let extract_256 = (plan.bytes == 32)
        .then(|| {
            crate::badc_codegen::simd::find(
                opts.target,
                opts.x86_features,
                Sem::Move,
                Form::Narrow,
                32,
            )
        })
        .flatten();
    let body_op_set: BTreeSet<ValueId> = plan.ops.iter().map(|s| s.pc).collect();

    let mut ec = EmitCtx {
        pre: plan.pre,
        idom,
        dom,
        holder,
        body_op_set,
        dom_scalar_cache: BTreeMap::from([(plan.iv_phi, plan.init)]),
        splat_cache: BTreeMap::new(),
        const_cache: BTreeMap::new(),
        is_joined: false,
        b: Builder {
            func,
            scope_block: plan.header,
        },
    };

    let nest = jam::Nest::find(&ec, plan, opts);
    ec.is_joined = nest.is_some();
    let guard_scalar = exact_const_trip
        .is_none()
        .then(|| (ec.b.new_block(), ec.b.new_block()));
    let is_checked = !plan.runtime_checks.is_empty() || !plan.load_checks.is_empty();
    let alias_block = is_checked.then(|| ec.b.new_block());
    let vec_pre = ec.b.new_block();
    let vec_body = ec.b.new_block();
    let vec_latch = ec.b.new_block();
    let vec_exit_tramp = ec.b.new_block();

    let elem_shift = plan.lane.bytes().trailing_zeros() as i64;
    let unroll = unroll_factor(plan);
    // A known trip count includes peeled vectors. Otherwise round down
    // to a complete unrolled iteration and use the ordinary scalar tail.
    let vf_i64 = if plan.const_trip.is_some() {
        i64::from(plan.vf)
    } else {
        i64::from(plan.vf * unroll)
    };
    let min_trip = vf_i64.max(i64::from(plan.vf) * 2);
    let init_is_zero = matches!(ec.b.func.insts[plan.init as usize], Inst::Imm(0));
    let has_mem = !plan.accesses.is_empty();

    let shape = VecLoopShape {
        exact_const_trip,
        guard_scalar,
        alias_block,
        vec_pre,
        vec_body,
        vec_latch,
        vec_exit_tramp,
        extract_256,
        elem_shift,
        vf_i64,
        unroll,
        min_trip,
        init_is_zero,
        has_mem,
    };
    let pre = emit_vec_preheader(&mut ec, opts, plan, &shape);
    let pair = nest.map(|n| (n, pre.acc_start_base.clone()));
    let body = emit_vec_body_ops(&mut ec, opts, plan, &shape, pre);
    let tail = emit_vec_body_tail(&mut ec, opts, plan, &shape, body);
    if let Some((nest, bases)) = pair {
        nest.emit(&mut ec, plan, &shape, &bases, tail.byte_end);
    }
    finish_vec_loop(ec, opts, plan, &shape, tail)
}

/// The blocks and the trip shape of a vector loop [`apply_plan`] emits.
#[derive(Clone, Copy)]
struct VecLoopShape {
    exact_const_trip: Option<u64>,
    guard_scalar: Option<(BlockId, BlockId)>,
    alias_block: Option<BlockId>,
    vec_pre: BlockId,
    vec_body: BlockId,
    vec_latch: BlockId,
    vec_exit_tramp: BlockId,
    extract_256: Option<u32>,
    elem_shift: i64,
    vf_i64: i64,
    unroll: u8,
    min_trip: i64,
    init_is_zero: bool,
    has_mem: bool,
}

/// What the vector preheader leaves for the body.
struct PreheaderOut {
    acc_start_base: Vec<ValueId>,
    byte_end: ValueId,
    iv_step_inits: BTreeMap<(VecLane, u8), (ValueId, ValueId)>,
    red_vec_inits: Vec<ValueId>,
    vec_end: ValueId,
    initial_byte_iv: Option<ValueId>,
    carry: Option<reuse::Carry>,
}

/// What the vector body's phis and operations leave for its tail.
struct BodyOut {
    byte_end: ValueId,
    byte_iv_phi: Option<ValueId>,
    elem_iv_phi: Option<ValueId>,
    iv_step_inits: BTreeMap<(VecLane, u8), (ValueId, ValueId)>,
    iv_vec_phis: BTreeMap<(VecLane, u8), ValueId>,
    red_body_phis: Vec<ValueId>,
    red_vec_inits: Vec<ValueId>,
    vb_start: u32,
    vec_end: ValueId,
    vec_val: BTreeMap<ValueId, ValueId>,
}

/// What the vector body leaves for the latch and the exit.
struct TailOut {
    byte_end: ValueId,
    byte_iv_next: Option<ValueId>,
    byte_iv_phi: Option<ValueId>,
    elem_iv_next: Option<ValueId>,
    elem_iv_phi: Option<ValueId>,
    iv_vec_nexts: Vec<(ValueId, ValueId)>,
    red_body_nexts: Vec<ValueId>,
    red_body_phis: Vec<ValueId>,
    vec_end: ValueId,
}

fn emit_vec_preheader(
    ec: &mut EmitCtx<'_>,
    opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
) -> PreheaderOut {
    let VecLoopShape {
        exact_const_trip,
        guard_scalar,
        alias_block,
        vec_pre,
        vec_body,
        elem_shift,
        vf_i64,
        min_trip,
        init_is_zero,
        has_mem,
        ..
    } = *shape;
    let n_iters = if let Some((guard_trip, scalar_pre_tramp)) = guard_scalar {
        let guard_start = ec.b.func.insts.len() as u32;
        let bound_val = match plan.bound {
            BoundVal::Limit => NO_VALUE,
            BoundVal::Countdown(c) => c.start,
            BoundVal::LowU32(value) => ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::And,
                    lhs: value,
                    rhs_imm: 0xffff_ffff,
                },
                false,
            ),
            BoundVal::Value(bv) => bv,
            BoundVal::Const(c) => ec.b.push_inst(Inst::Imm(c), false),
        };
        let count = if let BoundVal::Limit = plan.bound {
            None
        } else if let BoundVal::Countdown(c) = plan.bound {
            // Reject negative, short and wrapping ranges before using the
            // count as a trip length, even for a 32-bit loop condition.
            let ok = if c.max_trip < min_trip {
                ec.b.push_inst(Inst::Imm(0), false)
            } else {
                let delta = ec.b.push_inst(
                    Inst::BinopI {
                        op: BinOp::Sub,
                        lhs: c.start,
                        rhs_imm: min_trip,
                    },
                    false,
                );
                ec.b.push_inst(
                    Inst::BinopI {
                        op: BinOp::Ule,
                        lhs: delta,
                        rhs_imm: c.max_trip - min_trip,
                    },
                    false,
                )
            };
            Some((ok, c.start))
        } else if init_is_zero {
            let ge_op = if plan.is_unsigned {
                BinOp::Uge
            } else {
                BinOp::Ge
            };
            let ok = ec.b.push_inst(
                Inst::BinopI {
                    op: ge_op,
                    lhs: bound_val,
                    rhs_imm: min_trip,
                },
                false,
            );
            Some((ok, bound_val))
        } else {
            let lt_op = if plan.is_unsigned {
                BinOp::Ult
            } else {
                BinOp::Lt
            };
            let cmp_pos = ec.b.push_inst(
                Inst::Binop {
                    op: lt_op,
                    lhs: plan.init,
                    rhs: bound_val,
                },
                false,
            );
            let diff = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Sub,
                    lhs: bound_val,
                    rhs: plan.init,
                },
                false,
            );
            let cmp_vf = ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::Uge,
                    lhs: diff,
                    rhs_imm: min_trip,
                },
                false,
            );
            let ok = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::And,
                    lhs: cmp_pos,
                    rhs: cmp_vf,
                },
                false,
            );
            Some((ok, diff))
        };
        let (ok_trip, n_iters) = match count {
            Some(count) if plan.limits.is_empty() => count,
            _ => {
                let n = ec.within_limits(plan, count.map(|(_, n)| n));
                let is_enough = Inst::BinopI {
                    op: BinOp::Uge,
                    lhs: n,
                    rhs_imm: min_trip,
                };
                let is_enough = ec.b.push_inst(is_enough, false);
                let ok = match count {
                    None => is_enough,
                    Some((ok, _)) => {
                        let both = Inst::Binop {
                            op: BinOp::And,
                            lhs: ok,
                            rhs: is_enough,
                        };
                        ec.b.push_inst(both, false)
                    }
                };
                (ok, n)
            }
        };
        let after_guard = alias_block.unwrap_or(vec_pre);
        ec.b.seal_block(
            guard_trip,
            guard_start,
            Terminator::Bz {
                cond: ok_trip,
                target: scalar_pre_tramp,
                fall_through: after_guard,
            },
        );
        n_iters
    } else {
        NO_VALUE
    };

    let pre_calc_start = ec.b.func.insts.len() as u32;
    let vec_iters = if let Some(ct) = exact_const_trip {
        ec.b.push_inst(Inst::Imm(ct as i64), false)
    } else {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::And,
                lhs: n_iters,
                rhs_imm: !(vf_i64 - 1),
            },
            false,
        )
    };
    let byte_end = if !has_mem || elem_shift == 0 {
        vec_iters
    } else if let Some(ct) = exact_const_trip {
        ec.b.push_inst(Inst::Imm((ct as i64) << elem_shift), false)
    } else {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::Shl,
                lhs: vec_iters,
                rhs_imm: elem_shift,
            },
            false,
        )
    };
    let scaled = |b: &mut Builder<'_>, lhs: ValueId, rhs_imm: i64| match rhs_imm {
        0 => lhs,
        _ => b.push_inst(
            Inst::BinopI {
                op: BinOp::Shl,
                lhs,
                rhs_imm,
            },
            false,
        ),
    };
    let init_byte_off =
        (has_mem && !init_is_zero).then(|| scaled(&mut ec.b, plan.init, elem_shift));

    let mut base_map: BTreeMap<BaseDispKey, ValueId> = BTreeMap::new();
    let mut acc_start_base: Vec<ValueId> = Vec::with_capacity(plan.accesses.len());
    for acc in &plan.accesses {
        let key = (acc.base.canonical_key(), acc.disp, acc.is_strided);
        if let Some(&sb) = base_map.get(&key) {
            acc_start_base.push(sb);
            continue;
        }
        let mut terms = acc.base.terms.clone();
        let mut need_ibo = init_byte_off;
        let shift = elem_shift + i64::from(acc.is_strided);
        if let Some(word) = &acc.base.word {
            terms.push((word.value, word.shift, false));
            need_ibo = None;
        } else if !init_is_zero
            && let Some(pos) = terms.iter().position(|&(tv, sh, neg)| {
                neg && sh == shift as u8 && strip_copy_nsw(ec.b.func, tv) == plan.init
            })
        {
            terms.swap_remove(pos);
            need_ibo = None;
        } else if acc.is_strided && !init_is_zero {
            need_ibo = Some(scaled(&mut ec.b, plan.init, shift));
        }
        // Emit positive terms before negative ones so `cur` starts from a base pointer.
        terms.sort_by_key(|&(_, _, neg)| neg);
        let mut cur: Option<ValueId> = None;
        for (tv, sh, is_neg) in terms {
            let dv = ec.ensure_scalar(tv);
            let scaled = if sh == 0 {
                dv
            } else {
                ec.b.push_inst(
                    Inst::BinopI {
                        op: BinOp::Shl,
                        lhs: dv,
                        rhs_imm: i64::from(sh),
                    },
                    false,
                )
            };
            cur = Some(match (cur, is_neg) {
                (None, false) => scaled,
                (None, true) => ec.b.push_inst(Inst::Neg(scaled), false),
                (Some(prev), false) => ec.b.push_inst(
                    Inst::Binop {
                        op: BinOp::Add,
                        lhs: prev,
                        rhs: scaled,
                    },
                    false,
                ),
                (Some(prev), true) => ec.b.push_inst(
                    Inst::Binop {
                        op: BinOp::Sub,
                        lhs: prev,
                        rhs: scaled,
                    },
                    false,
                ),
            });
        }
        let mut sb = cur.expect("non-empty base");
        if let Some(ibo) = need_ibo {
            sb = ec.b.push_inst(
                Inst::Binop {
                    op: BinOp::Add,
                    lhs: sb,
                    rhs: ibo,
                },
                false,
            );
        }
        if acc.disp > 0 {
            sb = ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: sb,
                    rhs_imm: acc.disp,
                },
                false,
            );
        } else if acc.disp < 0 {
            sb = ec.b.push_inst(
                Inst::BinopI {
                    op: BinOp::Sub,
                    lhs: sb,
                    rhs_imm: acc.disp.wrapping_neg(),
                },
                false,
            );
        }
        base_map.insert(key, sb);
        acc_start_base.push(sb);
    }

    let vec_pre_start = if let Some(ab) = alias_block {
        let binop = |op, lhs, rhs| Inst::Binop { op, lhs, rhs };
        let mut all_ok: Option<ValueId> = None;
        for &(wi, oi) in &plan.runtime_checks {
            let [written, other] = [wi, oi].map(|i| {
                let start = acc_start_base[i];
                let mut end = ec.b.push_inst(binop(BinOp::Add, start, byte_end), false);
                if plan.accesses[i].is_strided {
                    end = ec.b.push_inst(binop(BinOp::Add, end, byte_end), false);
                }
                (start, end)
            });
            all_ok = Some(ec.also_apart(all_ok, written, other));
        }
        for &(wi, load) in &plan.load_checks {
            let start = acc_start_base[wi];
            let end = ec.b.push_inst(binop(BinOp::Add, start, byte_end), false);
            let addr = match load.base {
                Base::Address(v) => ec.ensure_scalar(v),
                Base::Slot(off) => ec.b.push_inst(Inst::LocalAddr(off), false),
            };
            let read = [load.disp, load.disp + i64::from(load.bytes)].map(|disp| {
                let at = Inst::BinopI {
                    op: BinOp::Add,
                    lhs: addr,
                    rhs_imm: disp,
                };
                match disp {
                    0 => addr,
                    _ => ec.b.push_inst(at, false),
                }
            });
            all_ok = Some(ec.also_apart(all_ok, (start, end), (read[0], read[1])));
        }
        let (_, scalar_pre_tramp) = guard_scalar.expect("guard_scalar present");
        ec.b.seal_block(
            ab,
            pre_calc_start,
            Terminator::Bz {
                cond: all_ok.expect("a check"),
                target: scalar_pre_tramp,
                fall_through: vec_pre,
            },
        );
        ec.b.func.insts.len() as u32
    } else {
        pre_calc_start
    };

    let vec_end = if init_is_zero {
        vec_iters
    } else {
        ec.b.push_inst(
            Inst::Binop {
                op: BinOp::Add,
                lhs: plan.init,
                rhs: vec_iters,
            },
            false,
        )
    };
    // Peel an unpaired vector after the alias check and invariant setup.
    let prefix = plan.const_trip.map_or(0, |n| {
        ((n / u64::from(plan.vf)) % u64::from(shape.unroll)) as u8
    });
    let initial_byte_iv = has_mem.then(|| {
        ec.b.push_inst(Inst::Imm(i64::from(prefix) * i64::from(plan.bytes)), false)
    });

    let mut iv_step_inits: BTreeMap<(VecLane, u8), (ValueId, ValueId)> = BTreeMap::new();
    for sop in &plan.ops {
        let (pc, lane, bytes) = (sop.pc, sop.lane, sop.bytes);
        match sop.op {
            VecOp::IvStep => {
                if let alloc::collections::btree_map::Entry::Vacant(e) =
                    iv_step_inits.entry((lane, bytes))
                {
                    let base_step = emit_step_vec(&mut ec.b, lane, bytes, plan.vf);
                    let init_vec = if init_is_zero {
                        base_step
                    } else {
                        let init_splat = ec.b.push_inst(
                            Inst::VecSplat {
                                value: plan.init,
                                kind: lane.store_kind(),
                                bytes,
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::Add,
                                lane,
                                bytes,
                                lhs: init_splat,
                                rhs: base_step,
                            },
                            false,
                        )
                    };
                    let step_vf = ec.const_vec(bytes, lane.store_kind(), vf_i64);
                    e.insert((init_vec, step_vf));
                }
            }
            VecOp::Load { .. } | VecOp::LoadEven { .. } => {}
            VecOp::Forward { src } => ec.prep_invariant(src, lane, bytes),
            VecOp::SignBiasShr { lhs, .. } => ec.prep_invariant(lhs, lane, bytes),
            VecOp::Convert {
                src_lane,
                src_bytes,
                src,
                ..
            } => ec.prep_invariant(src, src_lane, src_bytes),
            VecOp::SelectCmp {
                cmp,
                v_true,
                v_false,
                ..
            } => {
                ec.prep_cmp_mask(cmp, bytes);
                ec.prep_invariant(v_true, lane, bytes);
                ec.prep_invariant(v_false, lane, bytes);
            }
            VecOp::Unary { plan: uplan, src } => {
                ec.prep_invariant(src, lane, bytes);
                if let Some((sk, imm)) = uplan.aux_const(lane) {
                    ec.const_vec(bytes, sk, imm);
                }
            }
            VecOp::Binary { lhs, rhs, .. } => {
                ec.prep_invariant(lhs, lane, bytes);
                if rhs == NO_VALUE {
                    if let Inst::BinopI { rhs_imm, .. } = ec.b.func.insts[pc as usize] {
                        ec.const_vec(bytes, lane.store_kind(), rhs_imm);
                    }
                } else {
                    ec.prep_invariant(rhs, lane, bytes);
                }
            }
            VecOp::Simd {
                vec_args,
                n_vec,
                scalar_arg,
                ..
            } => {
                for &u in &vec_args[..usize::from(n_vec)] {
                    ec.prep_invariant(u, lane, bytes);
                }
                if scalar_arg != NO_VALUE {
                    ec.ensure_scalar(scalar_arg);
                }
            }
            VecOp::Store { val, .. } => ec.prep_invariant(val, lane, bytes),
            VecOp::CondStore { val, cmp, form, .. } => {
                ec.prep_invariant(val, lane, bytes);
                if let CondStoreForm::Blend { old: Some(old), .. } = form {
                    ec.prep_invariant(old, lane, bytes);
                }
                ec.prep_cmp_mask(cmp, bytes);
            }
        }
    }

    let mut red_vec_inits: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for red in &plan.reductions {
        match red.kind {
            ReductionKind::IntAssoc { op, feed, .. } => {
                ec.prep_invariant(feed, red.lane, red.bytes);
                let iv = ec.const_vec(red.bytes, red.lane.store_kind(), op.identity(red.lane));
                red_vec_inits.push(iv);
            }
            ReductionKind::ByteWiden { src, .. } => {
                match src {
                    ByteWidenSource::UnsignedVal(feed) => {
                        ec.prep_invariant(feed, VecLane::I8, red.bytes);
                    }
                    ByteWidenSource::CondCount { .. } => {
                        ec.prep_cmp_mask(red.cond_cmp.expect("cond_cmp present"), red.bytes);
                        ec.const_vec(red.bytes, StoreKind::I8, 1);
                    }
                }
                let iv = ec.const_vec(red.bytes, StoreKind::I64, 0);
                red_vec_inits.push(iv);
            }
            ReductionKind::Count { .. } => {
                ec.prep_cmp_mask(red.cond_cmp.expect("cond_cmp present"), red.bytes);
                red_vec_inits.push(ec.const_vec(red.bytes, red.lane.store_kind(), 0));
            }
            ReductionKind::OrderedFpFma { a, b: fb, .. } => {
                ec.prep_invariant(a, red.lane, red.bytes);
                ec.prep_invariant(fb, red.lane, red.bytes);
                red_vec_inits.push(red.init);
            }
            ReductionKind::OrderedFpAddSub { term, .. } => {
                ec.prep_invariant(term, red.lane, red.bytes);
                red_vec_inits.push(red.init);
            }
        }
    }

    if prefix != 0 {
        emit_groups(
            ec,
            opts,
            plan,
            (&acc_start_base, None),
            &BTreeMap::new(),
            prefix,
            None,
        );
    }
    let carry = reuse::seed(&mut ec.b, opts, plan, shape, &acc_start_base);
    ec.b.seal_block(vec_pre, vec_pre_start, Terminator::Jmp(vec_body));

    if let Some((_, scalar_pre_tramp)) = guard_scalar {
        let spt_pos = ec.b.func.insts.len() as u32;
        ec.b.seal_block(scalar_pre_tramp, spt_pos, Terminator::Jmp(plan.header));
    }

    PreheaderOut {
        acc_start_base,
        byte_end,
        iv_step_inits,
        red_vec_inits,
        vec_end,
        initial_byte_iv,
        carry,
    }
}

fn emit_vec_body_ops(
    ec: &mut EmitCtx<'_>,
    opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
    input: PreheaderOut,
) -> BodyOut {
    let VecLoopShape {
        vec_pre, has_mem, ..
    } = *shape;
    let PreheaderOut {
        acc_start_base,
        byte_end,
        iv_step_inits,
        red_vec_inits,
        vec_end,
        initial_byte_iv,
        carry,
    } = input;
    // Emit `vec_body`: phis come first.
    let vb_start = ec.b.func.insts.len() as u32;
    let byte_iv_phi = initial_byte_iv.map(|iv| {
        ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, iv)],
                kind: LoadKind::I64,
            },
            false,
        )
    });
    let elem_iv_phi = (!has_mem).then(|| {
        ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, plan.init)],
                kind: LoadKind::I64,
            },
            false,
        )
    });
    let mut iv_vec_phis: BTreeMap<(VecLane, u8), ValueId> = BTreeMap::new();
    for (&(lane, bytes), &(init_vec, _)) in &iv_step_inits {
        let pkind = vec_load_kind(bytes).expect("vec phi kind");
        let phi_id = ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, init_vec)],
                kind: pkind,
            },
            false,
        );
        iv_vec_phis.insert((lane, bytes), phi_id);
    }
    let mut red_body_phis: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let (pkind, is_f32) = match red.kind {
            ReductionKind::IntAssoc { .. }
            | ReductionKind::ByteWiden { .. }
            | ReductionKind::Count { .. } => {
                (vec_load_kind(red.bytes).expect("vec phi kind"), false)
            }
            ReductionKind::OrderedFpFma { .. } | ReductionKind::OrderedFpAddSub { .. } => {
                (red.phi_kind, red.lane == VecLane::F32)
            }
        };
        let rphi = ec.b.push_inst(
            Inst::Phi {
                incoming: vec![(vec_pre, red_vec_inits[ri])],
                kind: pkind,
            },
            is_f32,
        );
        red_body_phis.push(rphi);
    }

    let forwarded = carry.map(|c| c.phi(&mut ec.b, vec_pre));
    let vec_val = emit_groups(
        ec,
        opts,
        plan,
        (&acc_start_base, byte_iv_phi),
        &iv_vec_phis,
        shape.unroll,
        forwarded,
    );
    if let Some(c) = forwarded {
        c.finish(&mut ec.b, shape.vec_latch, &vec_val);
    }
    BodyOut {
        byte_end,
        byte_iv_phi,
        elem_iv_phi,
        iv_step_inits,
        iv_vec_phis,
        red_body_phis,
        red_vec_inits,
        vb_start,
        vec_end,
        vec_val,
    }
}

/// The most accesses that keep a base each where a transfer adds the index to
/// its base at no cost.
const INDEXED_BASES: usize = 8;

/// The base and the displacement by which each access is addressed. Accesses
/// a constant apart are addressed from the lowest one, whose address then takes
/// the only register, as far as the addressing mode reaches.
fn addressed_from(
    plan: &LoopPlan,
    starts: &[ValueId],
    target: Target,
    groups: u8,
    is_indexed: bool,
) -> Vec<(ValueId, i32)> {
    if is_indexed && target.is_aarch64() && starts.len() <= INDEXED_BASES {
        return starts.iter().map(|&start| (start, 0)).collect();
    }
    let mode = DispMode::for_target(target);
    let last = i64::from(groups - 1) * i64::from(plan.bytes);
    let mut by_offset: Vec<usize> = (0..starts.len()).collect();
    by_offset.sort_by_key(|&i| plan.accesses[i].disp);
    let mut lowest: Vec<usize> = Vec::new();
    let mut from = vec![(NO_VALUE, 0); starts.len()];
    for i in by_offset {
        let access = &plan.accesses[i];
        let key = access.base.canonical_key();
        let shared = lowest.iter().find_map(|&at| {
            let low = &plan.accesses[at];
            let apart = i32::try_from(access.disp.checked_sub(low.disp)?).ok()?;
            let is_reached = low.base.canonical_key() == key
                && [0, last].iter().all(|group| {
                    displacement_reaches(Some(i64::from(apart) + group), plan.bytes, false, mode)
                });
            is_reached.then_some((starts[at], apart))
        });
        from[i] = shared.unwrap_or_else(|| {
            lowest.push(i);
            (starts[i], 0)
        });
    }
    from
}

fn emit_load(b: &mut Builder<'_>, (addr, disp): (ValueId, i32), bytes: u8, align: u8) -> ValueId {
    let load = Inst::Load {
        addr,
        disp,
        kind: vec_load_kind(bytes).expect("vec load kind"),
        volatile: false,
        align,
        pc_rel: false,
    };
    b.push_inst(load, false)
}

fn emit_even(
    b: &mut Builder<'_>,
    plan: EvenPlan,
    (lo, hi): (ValueId, ValueId),
    lane: VecLane,
) -> ValueId {
    let mut simd = |op, imm, args| b.push_inst(Inst::SimdVal { op, imm, args }, false);
    match plan {
        EvenPlan::A64 { ext, uzp1 } => {
            let turned = simd(ext, Some(lane.bytes()), vec![hi, hi]);
            simd(uzp1, None, vec![lo, turned])
        }
        EvenPlan::X86 { shuffle, imm, perm } => {
            let pairs = simd(shuffle, Some(imm), vec![lo, hi]);
            match perm {
                Some(perm) => simd(perm, Some(0xd8), vec![pairs]),
                None => pairs,
            }
        }
    }
}

fn emit_store(
    b: &mut Builder<'_>,
    (addr, disp): (ValueId, i32),
    value: ValueId,
    bytes: u8,
    align: u8,
) {
    let store = Inst::Store {
        addr,
        disp,
        value,
        kind: vec_store_kind(bytes).expect("vec store kind"),
        volatile: false,
        align,
        pc_rel: false,
    };
    b.push_inst(store, false);
}

fn emit_groups(
    ec: &mut EmitCtx<'_>,
    opts: &Options,
    plan: &LoopPlan,
    (acc_start_base, byte_iv_phi): (&[ValueId], Option<ValueId>),
    iv_vec_phis: &BTreeMap<(VecLane, u8), ValueId>,
    groups: u8,
    forwarded: Option<reuse::Carry>,
) -> BTreeMap<ValueId, ValueId> {
    let mut body_addr_cache = BTreeMap::new();
    let is_indexed = byte_iv_phi.is_some();
    let bases = addressed_from(plan, acc_start_base, opts.target, groups, is_indexed);
    let mut address = |ec: &mut EmitCtx<'_>, idx: usize| {
        let (lhs, apart) = bases[idx];
        let Some(rhs) = byte_iv_phi else {
            return (lhs, apart);
        };
        let is_strided = plan.accesses[idx].is_strided;
        let addr = *(body_addr_cache.entry((lhs, is_strided))).or_insert_with(|| {
            let op = BinOp::Add;
            let addr = ec.b.push_inst(Inst::Binop { op, lhs, rhs }, false);
            match is_strided {
                true => ec.b.push_inst(Inst::Binop { op, lhs: addr, rhs }, false),
                false => addr,
            }
        });
        (addr, apart)
    };
    // The accesses of several vectors to one address stand side by side unless
    // one vector reads what another writes.
    let is_apart = !ec.is_joined && plan.apart >= i128::from(groups) * i128::from(plan.bytes);
    let (n, ops) = (usize::from(groups), plan.ops.len());
    let order = (0..n * ops).map(|k| match is_apart {
        true => (k / n, k % n),
        false => (k % ops, k / ops),
    });
    let mut values = vec![BTreeMap::new(); n];
    for (at, i) in order {
        let (sop, vec_val) = (&plan.ops[at], &mut values[i]);
        let group = i as i32 * i32::from(plan.bytes);
        let (pc, lane, bytes) = (sop.pc, sop.lane, sop.bytes);
        match sop.op {
            VecOp::IvStep => {
                vec_val.insert(pc, iv_vec_phis[&(lane, bytes)]);
            }
            VecOp::Load { mem_idx } => {
                if let Some(c) = forwarded
                    && c.earlier == pc
                {
                    vec_val.insert(pc, c.value);
                    continue;
                }
                let (addr, apart) = address(ec, mem_idx);
                let at = (addr, apart + group);
                let lv = emit_load(&mut ec.b, at, bytes, plan.accesses[mem_idx].align);
                vec_val.insert(pc, lv);
            }
            VecOp::LoadEven {
                mem_idx,
                plan: even,
            } => {
                let (addr, apart) = address(ec, mem_idx);
                let behind = apart + i32::from(bytes) - i32::from(lane.bytes());
                let align = plan.accesses[mem_idx].align;
                let [lo, hi] =
                    [apart, behind].map(|at| emit_load(&mut ec.b, (addr, at), bytes, align));
                let v = emit_even(&mut ec.b, even, (lo, hi), lane);
                vec_val.insert(pc, v);
            }
            VecOp::Forward { src } => {
                let sv = ec.resolve_vec(src, lane, bytes, vec_val);
                vec_val.insert(pc, sv);
            }
            VecOp::SignBiasShr {
                sar31_row,
                shr_row,
                shr_imm,
                lhs,
            } => {
                let lv = ec.resolve_vec(lhs, lane, bytes, vec_val);
                let sign_mask = ec.b.push_inst(
                    Inst::SimdVal {
                        op: sar31_row,
                        imm: Some(31),
                        args: vec![lv],
                    },
                    false,
                );
                let bias = ec.b.push_inst(
                    Inst::SimdVal {
                        op: shr_row,
                        imm: Some(shr_imm),
                        args: vec![sign_mask],
                    },
                    false,
                );
                vec_val.insert(pc, bias);
            }
            VecOp::Convert {
                src_lane,
                src_bytes,
                plan: cplan,
                src,
            } => {
                let sv = ec.resolve_vec(src, src_lane, src_bytes, vec_val);
                let res = match cplan {
                    ConvertPlan::SingleRow(row) => ec.b.push_inst(
                        Inst::SimdVal {
                            op: row,
                            imm: None,
                            args: vec![sv],
                        },
                        false,
                    ),
                    ConvertPlan::A64SshllScvtf { sshll_2s, scvtf_2d } => {
                        let wide = ec.b.push_inst(
                            Inst::SimdVal {
                                op: sshll_2s,
                                imm: Some(0),
                                args: vec![sv],
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::SimdVal {
                                op: scvtf_2d,
                                imm: None,
                                args: vec![wide],
                            },
                            false,
                        )
                    }
                };
                vec_val.insert(pc, res);
            }
            VecOp::SelectCmp {
                cmp,
                blend_plan,
                v_true,
                v_false,
            } => {
                let mask = ec.emit_cmp_mask(cmp, bytes, vec_val);
                let vt = ec.resolve_vec(v_true, lane, bytes, vec_val);
                let vf_v = ec.resolve_vec(v_false, lane, bytes, vec_val);
                let blended = ec.b.push_inst(blend_plan.emit(mask, vt, vf_v), false);
                vec_val.insert(pc, blended);
            }
            VecOp::Unary { plan: uplan, src } => {
                let sv = ec.resolve_vec(src, lane, bytes, vec_val);
                let aux = uplan
                    .aux_const(lane)
                    .map(|(sk, imm)| ec.const_cache[&(sk.bytes(), bytes, imm)]);
                let res = ec.b.push_inst(uplan.emit(lane, bytes, sv, aux), false);
                vec_val.insert(pc, res);
            }
            VecOp::Binary {
                plan: bplan,
                lhs,
                rhs,
            } => {
                let lv = ec.resolve_vec(lhs, lane, bytes, vec_val);
                let rv = if rhs == NO_VALUE {
                    let Inst::BinopI { rhs_imm, .. } = ec.b.func.insts[pc as usize] else {
                        unreachable!("BinopI expected");
                    };
                    ec.const_cache[&(lane.bytes(), bytes, rhs_imm)]
                } else {
                    ec.resolve_vec(rhs, lane, bytes, vec_val)
                };
                let res = ec.b.push_inst(bplan.emit(lane, bytes, lv, rv), false);
                vec_val.insert(pc, res);
            }
            VecOp::Simd {
                row,
                imm,
                vec_args,
                n_vec,
                scalar_arg,
            } => {
                let mut args: Vec<ValueId> = Vec::with_capacity(usize::from(n_vec) + 1);
                for &u in &vec_args[..usize::from(n_vec)] {
                    args.push(ec.resolve_vec(u, lane, bytes, vec_val));
                }
                if scalar_arg != NO_VALUE {
                    let sv = ec
                        .dom_scalar_cache
                        .get(&scalar_arg)
                        .copied()
                        .unwrap_or(scalar_arg);
                    args.push(sv);
                }
                let res = ec.b.push_inst(Inst::SimdVal { op: row, imm, args }, false);
                vec_val.insert(pc, res);
            }
            VecOp::Store { mem_idx, val } => {
                let (addr, apart) = address(ec, mem_idx);
                let vv = ec.resolve_vec(val, lane, bytes, vec_val);
                let at = (addr, apart + group);
                emit_store(&mut ec.b, at, vv, bytes, plan.accesses[mem_idx].align);
            }
            VecOp::CondStore {
                mem_idx,
                val,
                cmp,
                form,
            } => {
                let align = plan.accesses[mem_idx].align;
                let mask = ec.emit_cmp_mask(cmp, bytes, vec_val);
                let value = ec.resolve_vec(val, lane, bytes, vec_val);
                let (addr, apart) = address(ec, mem_idx);
                let at = (addr, apart + group);
                match form {
                    CondStoreForm::Blend { plan: blend, old } => {
                        let old = match old {
                            Some(old) => ec.resolve_vec(old, lane, bytes, vec_val),
                            None => emit_load(&mut ec.b, at, bytes, align),
                        };
                        let all = ec.b.push_inst(blend.emit(mask, value, old), false);
                        emit_store(&mut ec.b, at, all, bytes, align);
                    }
                    CondStoreForm::Masked => {
                        let store = Inst::MaskedStore {
                            addr: at.0,
                            disp: at.1,
                            mask,
                            value,
                            lane: lane.bytes(),
                            bytes,
                        };
                        ec.b.push_inst(store, false);
                    }
                }
            }
        }
    }
    values.pop().expect("a vector")
}

fn emit_vec_body_tail(
    ec: &mut EmitCtx<'_>,
    _opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
    input: BodyOut,
) -> TailOut {
    let VecLoopShape {
        vec_body,
        vec_latch,
        extract_256,
        vf_i64,
        ..
    } = *shape;
    let BodyOut {
        byte_end,
        byte_iv_phi,
        elem_iv_phi,
        iv_step_inits,
        iv_vec_phis,
        red_body_phis,
        red_vec_inits,
        vb_start,
        vec_end,
        vec_val,
    } = input;
    let mut hi128_cache: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    let mut red_body_nexts: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let cur_acc = red_body_phis[ri];
        let next_acc = match red.kind {
            ReductionKind::IntAssoc { feed, .. } => {
                let fv = ec.resolve_vec(feed, red.lane, red.bytes, &vec_val);
                let combine = red.int_vec_op.expect("int_vec_op present");
                emit_combine(&mut ec.b, combine, (red.lane, red.bytes), cur_acc, fv)
            }
            ReductionKind::ByteWiden { src, .. } => {
                let byte_v = match src {
                    ByteWidenSource::UnsignedVal(feed) => {
                        ec.resolve_vec(feed, VecLane::I8, red.bytes, &vec_val)
                    }
                    ByteWidenSource::CondCount { .. } => {
                        let cmp = red.cond_cmp.expect("cond_cmp present");
                        let mask = ec.emit_cmp_mask(cmp, red.bytes, &vec_val);
                        let ones_b = ec.const_cache[&(1, red.bytes, 1)];
                        ec.b.push_inst(
                            Inst::VecBinop {
                                op: BinOp::And,
                                lane: VecLane::I8,
                                bytes: red.bytes,
                                lhs: mask,
                                rhs: ones_b,
                            },
                            false,
                        )
                    }
                };
                match red.byte_widen_plan.expect("byte_widen_plan present") {
                    ByteWidenAccPlan::X86Sad { psadbw, add_i64 } => {
                        let zero_v = red_vec_inits[ri];
                        let sad = ec.b.push_inst(
                            Inst::SimdVal {
                                op: psadbw,
                                imm: None,
                                args: vec![byte_v, zero_v],
                            },
                            false,
                        );
                        ec.b.push_inst(add_i64.emit(VecLane::I64, red.bytes, cur_acc, sad), false)
                    }
                    ByteWidenAccPlan::A64Uadalp {
                        uaddlp_8,
                        uaddlp_16,
                        uadalp_32,
                    } => {
                        let h = ec.b.push_inst(
                            Inst::SimdVal {
                                op: uaddlp_8,
                                imm: None,
                                args: vec![byte_v],
                            },
                            false,
                        );
                        let s = ec.b.push_inst(
                            Inst::SimdVal {
                                op: uaddlp_16,
                                imm: None,
                                args: vec![h],
                            },
                            false,
                        );
                        ec.b.push_inst(
                            Inst::SimdVal {
                                op: uadalp_32,
                                imm: None,
                                args: vec![cur_acc, s],
                            },
                            false,
                        )
                    }
                }
            }
            ReductionKind::Count { .. } => {
                // A lane where the comparison holds is -1.
                let cmp = red.cond_cmp.expect("cond_cmp present");
                let mask = ec.emit_cmp_mask(cmp, red.bytes, &vec_val);
                let sub = red.int_vec_op.expect("int_vec_op present");
                emit_combine(&mut ec.b, sub, (red.lane, red.bytes), cur_acc, mask)
            }
            ReductionKind::OrderedFpFma {
                a,
                b: fb,
                neg_product,
            } => {
                let va = ec.resolve_vec(a, red.lane, red.bytes, &vec_val);
                let vb = ec.resolve_vec(fb, red.lane, red.bytes, &vec_val);
                let is_f32 = red.lane == VecLane::F32;
                // Extract higher lanes before lane 0 so `va` and `vb` die at lane 0's
                // `VecExtract` and coalesce without extra `fmov` / `vmovap*` copies.
                let mut pairs = Vec::with_capacity(usize::from(plan.vf));
                for lidx in (0..plan.vf).rev() {
                    let sa = emit_vec_extract_scalar(
                        &mut ec.b,
                        va,
                        red.lane,
                        red.bytes,
                        lidx,
                        extract_256,
                        &mut hi128_cache,
                    );
                    let sb = emit_vec_extract_scalar(
                        &mut ec.b,
                        vb,
                        red.lane,
                        red.bytes,
                        lidx,
                        extract_256,
                        &mut hi128_cache,
                    );
                    pairs.push((sa, sb));
                }
                pairs.reverse();
                let mut acc_s = cur_acc;
                for (sa, sb) in pairs {
                    acc_s = ec.b.push_inst(
                        Inst::Fma {
                            a: sa,
                            b: sb,
                            c: acc_s,
                            neg_product,
                            neg_addend: false,
                        },
                        is_f32,
                    );
                }
                acc_s
            }
            ReductionKind::OrderedFpAddSub { term, is_sub } => {
                let vt = ec.resolve_vec(term, red.lane, red.bytes, &vec_val);
                let is_f32 = red.lane == VecLane::F32;
                let sop = if is_sub { BinOp::Fsub } else { BinOp::Fadd };
                let mut lanes = Vec::with_capacity(usize::from(plan.vf));
                for lidx in (0..plan.vf).rev() {
                    lanes.push(emit_vec_extract_scalar(
                        &mut ec.b,
                        vt,
                        red.lane,
                        red.bytes,
                        lidx,
                        extract_256,
                        &mut hi128_cache,
                    ));
                }
                lanes.reverse();
                let mut acc_s = cur_acc;
                for st in lanes {
                    acc_s = ec.b.push_inst(
                        Inst::Binop {
                            op: sop,
                            lhs: acc_s,
                            rhs: st,
                        },
                        is_f32,
                    );
                }
                acc_s
            }
        };
        red_body_nexts.push(next_acc);
    }

    let mut iv_vec_nexts: Vec<(ValueId, ValueId)> = Vec::with_capacity(iv_vec_phis.len());
    for (&(lane, bytes), &iv_phi) in &iv_vec_phis {
        let (_, step_vf) = iv_step_inits[&(lane, bytes)];
        let next_iv = ec.b.push_inst(
            Inst::VecBinop {
                op: BinOp::Add,
                lane,
                bytes,
                lhs: iv_phi,
                rhs: step_vf,
            },
            false,
        );
        iv_vec_nexts.push((iv_phi, next_iv));
    }
    let byte_iv_next = byte_iv_phi.map(|biv| {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::Add,
                lhs: biv,
                rhs_imm: i64::from(plan.bytes) * i64::from(shape.unroll),
            },
            false,
        )
    });
    let elem_iv_next = elem_iv_phi.map(|eiv| {
        ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::Add,
                lhs: eiv,
                rhs_imm: vf_i64,
            },
            false,
        )
    });
    ec.b.seal_block(vec_body, vb_start, Terminator::Jmp(vec_latch));

    TailOut {
        byte_end,
        byte_iv_next,
        byte_iv_phi,
        elem_iv_next,
        elem_iv_phi,
        iv_vec_nexts,
        red_body_nexts,
        red_body_phis,
        vec_end,
    }
}

fn finish_vec_loop(
    mut ec: EmitCtx<'_>,
    _opts: &Options,
    plan: &LoopPlan,
    shape: &VecLoopShape,
    input: TailOut,
) -> (BlockId, bool) {
    let VecLoopShape {
        guard_scalar,
        vec_pre,
        vec_body,
        vec_latch,
        vec_exit_tramp,
        ..
    } = *shape;
    let TailOut {
        byte_end,
        byte_iv_next,
        byte_iv_phi,
        elem_iv_next,
        elem_iv_phi,
        iv_vec_nexts,
        red_body_nexts,
        red_body_phis,
        vec_end,
    } = input;
    let vl_start = ec.b.func.insts.len() as u32;
    let vec_cond = if let Some(bnext) = byte_iv_next {
        ec.b.push_inst(
            Inst::Binop {
                op: BinOp::Ne,
                lhs: bnext,
                rhs: byte_end,
            },
            false,
        )
    } else {
        ec.b.push_inst(
            Inst::Binop {
                op: BinOp::Ne,
                lhs: elem_iv_next.expect("elem_iv_next present"),
                rhs: vec_end,
            },
            false,
        )
    };
    ec.b.seal_block(
        vec_latch,
        vl_start,
        Terminator::Bnz {
            cond: vec_cond,
            target: vec_body,
            fall_through: vec_exit_tramp,
        },
    );

    let vet_start = ec.b.func.insts.len() as u32;
    let mut red_exit_scalars: Vec<ValueId> = Vec::with_capacity(plan.reductions.len());
    for (ri, red) in plan.reductions.iter().enumerate() {
        let next_v = red_body_nexts[ri];
        match red.kind {
            ReductionKind::IntAssoc {
                op,
                ext_kind,
                choice,
                ..
            } => {
                let hplan = red.horiz_plan.expect("horiz_plan present");
                let h = emit_horiz_int_reduction(&mut ec.b, hplan, red.lane, next_v, ext_kind);
                let ident = op.identity(red.lane);
                let init_is_ident =
                    matches!(ec.b.func.insts[red.init as usize], Inst::Imm(c) if c == ident);
                let merged = if let Some(choice) = choice {
                    emit_choice(&mut ec.b, choice, red.phi, red.init, h)
                } else if init_is_ident {
                    h
                } else {
                    let RedOp::Binop(op) = op else {
                        unreachable!("an extremum has a choice")
                    };
                    let sum = ec.b.push_inst(
                        Inst::Binop {
                            op,
                            lhs: red.init,
                            rhs: h,
                        },
                        false,
                    );
                    if ext_kind != LoadKind::I64 {
                        ec.b.push_inst(
                            Inst::Extend {
                                value: sum,
                                kind: ext_kind,
                                nsw: false,
                            },
                            false,
                        )
                    } else {
                        sum
                    }
                };
                red_exit_scalars.push(merged);
            }
            ReductionKind::ByteWiden { ext_kind, .. } | ReductionKind::Count { ext_kind, .. } => {
                let hplan = red.horiz_plan.expect("horiz_plan present");
                let (lane, kind) = match red.lane {
                    VecLane::I32 => (VecLane::I32, LoadKind::U32),
                    _ => (VecLane::I64, LoadKind::I64),
                };
                let h = emit_horiz_int_reduction(&mut ec.b, hplan, lane, next_v, kind);
                let init_is_zero_r = matches!(ec.b.func.insts[red.init as usize], Inst::Imm(0));
                let sum = if init_is_zero_r {
                    h
                } else {
                    ec.b.push_inst(
                        Inst::Binop {
                            op: BinOp::Add,
                            lhs: red.init,
                            rhs: h,
                        },
                        false,
                    )
                };
                let merged = if ext_kind != LoadKind::I64 {
                    ec.b.push_inst(
                        Inst::Extend {
                            value: sum,
                            kind: ext_kind,
                            nsw: false,
                        },
                        false,
                    )
                } else {
                    sum
                };
                red_exit_scalars.push(merged);
            }
            ReductionKind::OrderedFpFma { .. } | ReductionKind::OrderedFpAddSub { .. } => {
                red_exit_scalars.push(next_v);
            }
        }
    }
    // The vector trip count was rounded down by clearing these bits.
    let remaining = if let BoundVal::Countdown(c) = plan.bound {
        let left = ec.b.push_inst(
            Inst::BinopI {
                op: BinOp::And,
                lhs: c.start,
                rhs_imm: shape.vf_i64 - 1,
            },
            false,
        );
        Some((c.phi, left))
    } else {
        None
    };
    ec.b.seal_block(vec_exit_tramp, vet_start, Terminator::Jmp(plan.header));

    let func = ec.b.func;
    if let (Some(biv), Some(bnext)) = (byte_iv_phi, byte_iv_next)
        && let Inst::Phi { incoming, .. } = &mut func.insts[biv as usize]
    {
        incoming.push((vec_latch, bnext));
    }
    if let (Some(eiv), Some(enext)) = (elem_iv_phi, elem_iv_next)
        && let Inst::Phi { incoming, .. } = &mut func.insts[eiv as usize]
    {
        incoming.push((vec_latch, enext));
    }
    for (iv_phi, next_iv) in iv_vec_nexts {
        if let Inst::Phi { incoming, .. } = &mut func.insts[iv_phi as usize] {
            incoming.push((vec_latch, next_iv));
        }
    }
    for (ri, &rphi) in red_body_phis.iter().enumerate() {
        if let Inst::Phi { incoming, .. } = &mut func.insts[rphi as usize] {
            incoming.push((vec_latch, red_body_nexts[ri]));
        }
    }

    // The initial value dominates both new entries. Reuse it on the
    // vector edge for a phi with no live users.
    let results = core::iter::once((plan.iv_phi, vec_end))
        .chain(remaining)
        .chain(
            plan.reductions
                .iter()
                .zip(&red_exit_scalars)
                .map(|(red, &v)| (red.phi, v)),
        )
        .chain(plan.dead_phis.iter().copied());
    if let Some((guard_trip, scalar_pre_tramp)) = guard_scalar {
        func.blocks[plan.pre as usize].terminator = Terminator::Jmp(guard_trip);
        if let Some(p) = func.predicted.get_mut(plan.pre as usize) {
            *p = None;
        }
        for (phi, value) in results {
            if let Inst::Phi { incoming, .. } = &mut func.insts[phi as usize] {
                for (pb, _) in incoming.iter_mut() {
                    if *pb == plan.pre {
                        *pb = scalar_pre_tramp;
                    }
                }
                incoming.push((vec_exit_tramp, value));
            }
        }
        (vec_body, false)
    } else {
        func.blocks[plan.pre as usize].terminator = Terminator::Jmp(vec_pre);
        if let Some(p) = func.predicted.get_mut(plan.pre as usize) {
            *p = None;
        }
        let hdr_blk = &mut func.blocks[plan.header as usize];
        hdr_blk.terminator = Terminator::Jmp(plan.exit_block);
        if let Some(p) = func.predicted.get_mut(plan.header as usize) {
            *p = None;
        }
        for (phi, value) in results {
            if let Inst::Phi { incoming, .. } = &mut func.insts[phi as usize] {
                *incoming = vec![(vec_exit_tramp, value)];
            }
        }
        for &bb in &plan.body_blocks {
            func.blocks[bb as usize].terminator = Terminator::Unreachable;
        }
        (vec_body, true)
    }
}
