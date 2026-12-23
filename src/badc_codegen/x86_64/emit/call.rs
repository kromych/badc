use super::*;
use crate::badc_codegen::ir::CallOperands;

/// Place every argument into its System V / Win64 slot in an order that
/// survives overlaps: the allocator's caller-saved bank covers the
/// argument registers, so one argument's value can sit in another's
/// target. Stack slots first, then the FP registers, then the integer
/// registers as one parallel copy, then the spilled sources. An aggregate
/// given as its register parts (`insts` holding its `Inst::AggParts`)
/// moves as one scalar per part.
#[allow(clippy::too_many_arguments)]
fn marshal_args(
    code: &mut CodeBuf,
    plan: &super::CallPlan,
    (args, insts, func): (&[u32], &[Inst], &FunctionSsa),
    aggs: &[Option<super::ArgAgg>],
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
    site: &str,
) -> Emit {
    let expanded = expand_parts(plan, args, aggs, insts)?;
    let (plan, args, aggs) = match &expanded {
        Some((p, a, g)) => (p, a.as_slice(), g.as_slice()),
        None => (plan, args, aggs),
    };
    let m = Marshal {
        plan,
        args,
        aggs,
        alloc,
        func,
        frame,
        abi,
        site,
    };
    m.stack_args(code)?;
    m.struct_stack_args(code)?;
    m.fp_args(code)?;
    m.sse_aggs(code)?;
    m.int_args(code)?;
    m.agg_eightbytes(code);
    // Once every argument register holds its value: no source is read from
    // an integer register a copy writes.
    for &(x, r) in &plan.fp_mirrors {
        super::encode::emit_movq_r_xmm(code, Reg(r), Reg(x));
    }
    Ok(())
}

/// The call with each aggregate argument given as an `Inst::AggParts`
/// (`passes::agg_parts`) as one scalar per part, in the part's register or,
/// where the registers ran out, its eightbyte of the aggregate's stack
/// slot; `None` when no argument is one.
#[allow(clippy::type_complexity)]
fn expand_parts(
    plan: &super::CallPlan,
    args: &[u32],
    aggs: &[Option<super::ArgAgg>],
    insts: &[Inst],
) -> Emit<Option<(super::CallPlan, Vec<u32>, Vec<Option<super::ArgAgg>>)>> {
    let parts_of = |v: u32| match insts.get(v as usize) {
        Some(Inst::AggParts { parts, .. }) => Some(parts),
        _ => None,
    };
    if !args.iter().any(|&v| parts_of(v).is_some()) {
        return Ok(None);
    }
    let mut out = plan.clone();
    out.placements.clear();
    let (mut values, mut classes) = (Vec::new(), Vec::new());
    for (i, (&v, &placement)) in args.iter().zip(&plan.placements).enumerate() {
        let Some(parts) = parts_of(v) else {
            values.push(v);
            classes.push(aggs.get(i).cloned().flatten());
            out.placements.push(placement);
            continue;
        };
        for (k, &part) in parts.iter().enumerate() {
            out.placements.push(match placement {
                super::ArgPlacement::StructRegs { regs, n, .. } if parts.len() == n as usize => {
                    match regs[k] {
                        super::ClassReg { reg, is_fp: true } => super::ArgPlacement::FpReg(reg),
                        super::ClassReg { reg, .. } => super::ArgPlacement::IntReg(reg),
                    }
                }
                super::ArgPlacement::StructStack { off, .. } => {
                    super::ArgPlacement::Stack(off + 8 * k as u32)
                }
                _ => return fail("AggParts argument: placement takes no parts"),
            });
            values.push(part);
            classes.push(None);
        }
    }
    Ok(Some((out, values, classes)))
}

/// Tags the GPR scratch among the xmm numbers of an FP argument parallel
/// copy.
const GPR_SCRATCH_MARK: u8 = 0x80;

/// The size from which a stack-passed aggregate is copied by a loop rather
/// than one load and store per unit.
const STACK_COPY_LOOP_FROM: u32 = 256;

/// One call's argument marshalling: the plan and the operands it reads.
struct Marshal<'a> {
    plan: &'a super::CallPlan,
    args: &'a [u32],
    /// The classification the plan was built from, indexed like
    /// `placements`. The eightbyte loads read each slot's class from it
    /// to size the transfer: an SSE eightbyte moves 8 bytes, a whole
    /// vector register 16.
    aggs: &'a [Option<super::ArgAgg>],
    alloc: &'a Allocation,
    func: &'a FunctionSsa,
    frame: Frame,
    abi: super::Abi,
    site: &'a str,
}

/// First INTEGER eightbyte register of an aggregate, if any: the
/// aggregate's base address is routed there by the parallel move and the
/// eightbyte loads read from it (that register's own eightbyte last).
fn agg_base_reg(regs: &[super::ClassReg; 4], n: u8) -> Option<u8> {
    regs.iter()
        .take(n as usize)
        .find(|c| !c.is_fp)
        .map(|c| c.reg)
}

impl Marshal<'_> {
    fn arg_place(&self, i: usize) -> Place {
        place_of(self.alloc, self.args[i])
    }

    /// Register slot classes of argument `i`, empty when it is not an
    /// aggregate passed in registers.
    /// The bytes of argument `i`'s aggregate from `off` its eightbyte slot
    /// carries: eight, or what the aggregate holds past `off` at its end.
    fn part_width(&self, i: usize, off: i32) -> u32 {
        let size = match self.aggs.get(i) {
            Some(Some(a)) => a.size,
            _ => 8,
        };
        size.saturating_sub(off as u32).clamp(1, 8)
    }

    fn arg_classes(&self, i: usize) -> &[super::abi_classify::RegClass] {
        match self.aggs.get(i) {
            Some(Some(a)) => match &a.class {
                super::abi_classify::AggClass::Regs(c) => c,
                _ => &[],
            },
            _ => &[],
        }
    }

    fn fail<T>(&self, m: &str) -> Emit<T> {
        fail(alloc::format!("{}: {m}", self.site))
    }

    /// Read `args[i]` into an integer register: its own when it holds one,
    /// else `scratch`, through the rsp shift the plan's outgoing area
    /// produced.
    fn arg_int(&self, code: &mut CodeBuf, i: usize, stage: impl Into<Stage>) -> Option<Reg> {
        let stage = stage.into();
        // A value the allocator left to the call (`Allocation::call_set`).
        if let Some(&set) = self.alloc.folded.call_set.get(&self.args[i]) {
            let scratch = stage.reg(code);
            match set {
                ArgSet::Imm(k) => emit_mov_r_imm64(code, scratch, k),
                // An rsp-based address reaches over the window rsp descended by.
                ArgSet::Local(off) => {
                    let (base, bytes) = local_slot_base_disp(off, self.func, self.frame, self.abi);
                    let shift = if base.0 == Reg::RSP.0 {
                        self.plan.scratch_bytes
                    } else {
                        0
                    };
                    let disp = i32::try_from(bytes + i64::from(shift)).ok()?;
                    emit_lea_r_mem(code, scratch, base, disp);
                }
                // A RIP-relative `lea`, relocated as the walker records.
                ArgSet::Data(off) => {
                    code.note_address(code.len(), self.args[i], set);
                    super::encode::emit_lea_r_rip32(code, scratch, 0);
                    code.name_last(|| t::Operand::Data(off));
                }
                ArgSet::Code(pc) => {
                    code.note_address(code.len(), self.args[i], set);
                    super::encode::emit_lea_r_rip32(code, scratch, 0);
                    code.name_last(|| t::Operand::Func(pc));
                }
            }
            return Some(scratch);
        }
        // A frame load it left to the call (`Allocation::stack_load`): an
        // ordinary local, at its rbp-relative home, extended as the load's
        // kind defines it, since the argument slot takes all 64 bits.
        if let Some(&(off, disp, kind)) = self.alloc.folded.stack_load.get(&self.args[i]) {
            let fp_off =
                super::ssa::emit_common::c5_slot_to_fp_offset(off, 16, self.frame.locals_shift());
            let disp = i32::try_from(fp_off + i64::from(disp)).ok()?;
            let (base, disp) = self.frame.fp_addr(disp);
            let scratch = stage.reg(code);
            emit_load_kind_mem(code, kind, scratch, base, disp, None, true);
            return Some(scratch);
        }
        materialize_int_shifted(
            code,
            self.arg_place(i),
            stage,
            self.frame,
            self.plan.scratch_bytes,
        )
    }

    /// Read `args[i]` into `scratch`. A caller that knows the argument's
    /// role reports that in place of the reason given here.
    fn arg_into(&self, code: &mut CodeBuf, i: usize, scratch: Reg) -> Emit {
        let Some(src) = self.arg_int(code, i, scratch) else {
            return self.fail("arg not in int reg / spill");
        };
        if src.0 != scratch.0 {
            emit_mov_rr(code, scratch, src);
        }
        Ok(())
    }

    fn stack_args(&self, code: &mut CodeBuf) -> Emit {
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            if let super::ArgPlacement::Stack(off) = placement {
                // `mov m64, imm32` sign-extends: a constant in its range
                // goes to the slot from the instruction itself.
                if let Some(&ArgSet::Imm(k)) = self.alloc.folded.call_set.get(&self.args[i])
                    && let Ok(k) = i32::try_from(k)
                {
                    super::encode::emit_mi(code, Mnem::Mov, 8, Reg::RSP, off as i32, k);
                    continue;
                }
                let Some(src) = self.arg_int(code, i, S0) else {
                    return self.fail("stack arg not in int reg / spill");
                };
                emit_mov_mem_r(code, Reg::RSP, off as i32, src);
            }
        }
        Ok(())
    }

    /// Aggregates passed on the outgoing stack (System V AMD64 MEMORY class),
    /// copied while their base address, possibly in an argument register the
    /// register moves overwrite, is still live.
    fn struct_stack_args(&self, code: &mut CodeBuf) -> Emit {
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::StructStack { off, size, align } = placement else {
                continue;
            };
            let (base, t) = (scratch(code, S0), scratch(code, S1));
            if self.arg_into(code, i, base).is_err() {
                return self.fail("by-stack aggregate base not in int reg / spill");
            }
            // Past a few lines a loop moves 16 bytes a step through the FP
            // scratch, indexed by a count from minus the length up to zero, so
            // a call's code does not grow with the aggregate.
            let xmm = self.frame.fp_scratch[0];
            let looped = if size >= STACK_COPY_LOOP_FROM
                && !self.func.general_regs_only
                && xmm != super::ssa::reg_alloc::NO_FP_SCRATCH
            {
                let len = size / 16 * 16;
                super::encode::emit_ri(code, Mnem::Add, 8, base, len as i32);
                super::encode::emit_mov_r_imm64(code, t, -i64::from(len));
                let top = code.loop_head();
                super::encode::emit_movups_sib(code, false, Reg(xmm), (base, t, 1, 0));
                let dst = (Reg::RSP, t, 1, (off + len) as i32);
                super::encode::emit_movups_sib(code, true, Reg(xmm), dst);
                let back = jump_group(code, |c| {
                    super::encode::emit_ri(c, Mnem::Add, 8, t, 16);
                    super::encode::emit_jcc_rel32(c, super::encode::Cc::Ne, 0);
                });
                patch_jump(code, back, 4, top);
                len
            } else {
                0
            };
            let (off, size) = (off + looped, size - looped);
            // The outgoing slot is 8-aligned (System V AMD64 3.2.3); the
            // source is the caller's object, so its alignment bounds the unit.
            let unit = super::super::access_chunk(align, self.abi.strict_align, 8);
            let words = size / unit;
            for w in 0..words {
                let o = (w * unit) as i32;
                emit_load_unit(code, unit, t, base, o);
                emit_store_unit(code, unit, Reg::RSP, off as i32 + o, t);
            }
            for b in (words * unit)..size {
                let o = b as i32;
                super::encode::emit_movzx_r_mem8(code, t, base, o);
                super::encode::emit_mov_mem_r8(code, Reg::RSP, off as i32 + o, t);
            }
        }
        Ok(())
    }

    /// FP register placements: the xmm-to-xmm moves as a parallel copy first,
    /// so every xmm source is consumed before a spilled or integer source
    /// lands in its target xmm; a cycle goes through a free operand scratch,
    /// else the GPR scratch 0.
    fn fp_args(&self, code: &mut CodeBuf) -> Emit {
        let mut fp_moves: Vec<(u8, u8)> = Vec::new();
        let mut targets = 0u32;
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            if let super::ArgPlacement::FpReg(r) = placement {
                targets |= 1 << r;
                if let Place::FpReg(s) = self.arg_place(i)
                    && s != r
                {
                    fp_moves.push((s, r));
                }
            }
        }
        let fp_free = [1, 0]
            .map(|i| self.frame.fp_scratch[i])
            .into_iter()
            .find(|&r| r != super::ssa::reg_alloc::NO_FP_SCRATCH && targets & (1 << r) == 0);
        match fp_free {
            Some(r) => schedule_xmm_reg_moves(code, &mut fp_moves, Reg(r)),
            None => {
                let g = scratch(code, S0);
                super::ssa::emit_common::schedule_reg_moves_via_scratch(
                    code,
                    &mut fp_moves,
                    g.0 | GPR_SCRATCH_MARK,
                    |code, t, s| match (t & GPR_SCRATCH_MARK != 0, s & GPR_SCRATCH_MARK != 0) {
                        (true, _) => super::encode::emit_movq_r_xmm(code, g, Reg(s)),
                        (_, true) => emit_movq_xmm_r(code, Reg(t), g),
                        _ => emit_movapd_xmm_xmm(code, Reg(t), Reg(s)),
                    },
                )
            }
        }
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            if let super::ArgPlacement::FpReg(r) = placement {
                match self.arg_place(i) {
                    Place::FpReg(_) => {}
                    ap @ (Place::Spill(_) | Place::IntReg(_)) => {
                        let Some(src) = materialize_fp_shifted(
                            code,
                            ap,
                            Reg(r),
                            self.frame,
                            self.plan.scratch_bytes,
                        ) else {
                            return self.fail("fp arg not in fp reg / spill / int reg");
                        };
                        if src.0 != r {
                            emit_movapd_xmm_xmm(code, Reg(r), src);
                        }
                    }
                    Place::None => return self.fail("fp arg not in fp reg / spill / int reg"),
                }
            }
        }
        Ok(())
    }

    /// System V aggregates whose eightbytes are all SSE: no integer eightbyte
    /// register can hold the base, so it goes through a scratch GPR. A mixed
    /// aggregate waits for the integer parallel move, since its integer
    /// eightbyte targets may still be another argument's pending source.
    fn sse_aggs(&self, code: &mut CodeBuf) -> Emit {
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::StructRegs { regs, n, align } = placement else {
                continue;
            };
            if n == 0 || !regs.iter().take(n as usize).all(|c| c.is_fp) {
                continue;
            }
            let (base, t) = (scratch(code, S0), scratch(code, S1));
            if self.arg_into(code, i, base).is_err() {
                return self.fail("fp aggregate base not in int reg / spill");
            }
            let slots = super::abi_classify::register_slots(self.arg_classes(i));
            for ((class, off), cr) in slots.zip(regs.iter().take(n as usize)) {
                emit_agg_load_slot_sse(
                    code,
                    class,
                    Reg(cr.reg),
                    base,
                    off as i32,
                    self.part_width(i, off as i32),
                    align,
                    self.abi.strict_align,
                    t,
                    self.frame,
                );
            }
        }
        Ok(())
    }

    /// Integer register placements and aggregate base addresses as one
    /// parallel register move (System V AMD64 3.2.3): an aggregate routes its
    /// base through its own first integer eightbyte register, so no
    /// aggregate's loads clobber another's pending base. The sources not
    /// register-resident then materialize into their targets.
    fn int_args(&self, code: &mut CodeBuf) -> Emit {
        let mut int_moves: Vec<(u8, u8)> = Vec::new();
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            match placement {
                super::ArgPlacement::IntReg(r) => {
                    if let Place::IntReg(s) = self.arg_place(i)
                        && s != r
                    {
                        int_moves.push((s, r));
                    }
                }
                // All-SSE aggregates were loaded by `sse_aggs`.
                super::ArgPlacement::StructRegs { regs, n, .. } => {
                    if let Some(dst) = agg_base_reg(&regs, n)
                        && let Place::IntReg(s) = self.arg_place(i)
                        && s != dst
                    {
                        int_moves.push((s, dst));
                    }
                }
                _ => {}
            }
        }
        schedule_int_reg_moves(code, &mut int_moves);
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            if let super::ArgPlacement::IntReg(r) = placement {
                match self.arg_place(i) {
                    Place::IntReg(_) => {}
                    Place::Spill(_) | Place::None => {
                        if self.arg_into(code, i, Reg(r)).is_err() {
                            return self.fail("int arg not in int reg / spill");
                        }
                    }
                    // Win64 mirrors a variadic FP argument into both the
                    // matching xmm and the integer slot, so the plan can
                    // name the integer placement with the value in xmm.
                    Place::FpReg(s) => {
                        super::encode::emit_movq_r_xmm(code, Reg(r), Reg(s));
                    }
                }
            }
        }
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            if let super::ArgPlacement::StructRegs { regs, n, .. } = placement
                && let Some(dst) = agg_base_reg(&regs, n)
                && !matches!(self.arg_place(i), Place::IntReg(_))
                && self.arg_into(code, i, Reg(dst)).is_err()
            {
                return self.fail("aggregate base not in int reg / spill");
            }
        }
        Ok(())
    }

    /// Load each aggregate's eightbytes from its base register: SSE eightbytes
    /// first, then the integer eightbytes high-first, the base register's own
    /// eightbyte last since the load overwrites it. Only the eightbyte
    /// tiling reaches here: a whole-vector-register class is the aggregate's
    /// sole slot, which leaves no integer register to carry the base, so
    /// `sse_aggs` takes it.
    fn agg_eightbytes(&self, code: &mut CodeBuf) {
        let strict = self.abi.strict_align;
        for (i, &placement) in self.plan.placements.iter().enumerate() {
            let super::ArgPlacement::StructRegs { regs, n, align } = placement else {
                continue;
            };
            let Some(base) = agg_base_reg(&regs, n) else {
                continue;
            };
            let (s0, s1) = (scratch(code, S0), scratch(code, S1));
            let slots: Vec<(super::ClassReg, i32)> =
                super::abi_classify::register_slots(self.arg_classes(i))
                    .zip(regs.iter().take(n as usize))
                    .map(|((_, off), &cr)| (cr, off as i32))
                    .collect();
            for &(cr, off) in &slots {
                if cr.is_fp {
                    emit_agg_load_sse(
                        code,
                        Reg(cr.reg),
                        Reg(base),
                        off,
                        self.part_width(i, off),
                        align,
                        strict,
                        s0,
                        self.frame,
                    );
                }
            }
            for &(cr, off) in slots.iter().rev() {
                if !cr.is_fp && cr.reg != base {
                    emit_agg_load_int(
                        code,
                        Reg(cr.reg),
                        Reg(base),
                        off,
                        self.part_width(i, off),
                        align,
                        strict,
                        s0,
                    );
                }
            }
            let disp = slots
                .iter()
                .find(|(cr, _)| !cr.is_fp && cr.reg == base)
                .map_or(0, |&(_, off)| off);
            let width = self.part_width(i, disp);
            // The base's own eightbyte overwrites the base, so a composed
            // one accumulates in scratch first.
            if width.is_power_of_two()
                && super::super::access_unit(disp as u32, width, align, strict) == width
            {
                emit_load_unit(code, width, Reg(base), Reg(base), disp);
            } else {
                emit_agg_load_int(code, s0, Reg(base), disp, width, align, strict, s1);
                emit_mov_rr(code, Reg(base), s0);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// Store a register-classed <= 16-byte aggregate return into the caller's
/// result temp at `[base + disp]`: INTEGER eightbytes from rax:rdx, SSE from
/// xmm0:xmm1 (System V AMD64 3.2.3); Win64 returns one INTEGER eightbyte.
fn store_agg_return(
    code: &mut CodeBuf,
    desc: &super::super::ir::AggDesc,
    (base, disp): (Reg, i64),
    abi: super::Abi,
) {
    let eb_classes = match super::abi_classify::classify_aggregate(desc, abi, true) {
        super::abi_classify::AggClass::Regs(c) => c,
        _ => alloc::vec::Vec::new(),
    };
    let int_ret = [Reg::RAX, Reg::RDX];
    let mut int_i = 0usize;
    let mut sse_i = 0u8;
    for (class, off) in super::abi_classify::register_slots(&eb_classes) {
        let disp = (disp + i64::from(off)) as i32;
        // The object's bytes alone: a copy elided into a member points the
        // temp at storage its neighbors share.
        let width = desc.size.saturating_sub(off).min(8);
        if class == super::abi_classify::RegClass::X87 {
            super::encode::emit_fp_mem(code, "fstpt", base, disp);
        } else if class == super::abi_classify::RegClass::Integer {
            let r = int_ret[int_i];
            int_i += 1;
            let mut shifted = 0;
            for (o, w) in super::super::access_pieces(0, width, 8, false) {
                if o > shifted {
                    super::encode::emit_shift_ri(code, Mnem::Shr, 8, r, ((o - shifted) * 8) as u8);
                    shifted = o;
                }
                emit_store_unit(code, w, base, disp + o as i32, r);
            }
        } else if class == super::abi_classify::RegClass::Sse && width == 4 {
            super::encode::emit_movss_mem_xmm(code, base, disp, Reg(Reg::XMM0.0 + sse_i));
            sse_i += 1;
        } else {
            emit_agg_store_slot_sse(code, class, base, disp, Reg(Reg::XMM0.0 + sse_i));
            sse_i += 1;
        }
    }
}

/// Store a register-classed aggregate return (tagged by `ret_agg`)
/// into the caller's result temp; `true` when the call returned an
/// aggregate and the scalar result routing must be skipped.
#[allow(clippy::too_many_arguments)]
fn store_ret_agg(
    code: &mut CodeBuf,
    ret_agg: Option<u32>,
    agg_descs: &[super::super::ir::AggDesc],
    ret_slot_local: i64,
    func: &FunctionSsa,
    frame: Frame,
    abi: super::Abi,
) -> bool {
    let Some(ai) = ret_agg else {
        return false;
    };
    // No result slot: the call's `RetPart`s read the registers.
    if ret_slot_local == 0 {
        return true;
    }
    let base = local_slot_base_disp(ret_slot_local, func, frame, abi);
    store_agg_return(code, &agg_descs[ai as usize], base, abi);
    true
}

/// Route a call's xmm0 FP result into `dst`: `movapd` into an FP
/// register, a spill store, or `movq` into an integer register.
fn xmm0_result_to_dst(code: &mut CodeBuf, dst: Place, frame: Frame) {
    match dst {
        Place::FpReg(r) => {
            if r != Reg::XMM0.0 {
                emit_movapd_xmm_xmm(code, Reg(r), Reg::XMM0);
            }
        }
        Place::Spill(_) => fp_spill_dst_to_slot(code, dst, Reg::XMM0, frame),
        Place::IntReg(r) => super::encode::emit_movq_r_xmm(code, Reg(r), Reg::XMM0),
        Place::None => {}
    }
}

/// Mirror an integer result in `src` into an integer-or-spill `dst`
/// through the shared working-register pick; no-op for an FP dst.
pub(super) fn mirror_int_dst(code: &mut CodeBuf, dst: Place, src: Reg, frame: Frame) {
    if let Some(rd) = int_or_spill_dst(code, dst) {
        if rd.0 != src.0 {
            emit_mov_rr(code, rd, src);
        }
        spill_dst_to_slot(code, dst, rd, frame);
    }
}

/// Route an integer result in `src` into any `dst` kind: register
/// copy, direct spill store, or `movq` into an FP register.
fn int_result_to_dst(code: &mut CodeBuf, dst: Place, src: Reg, frame: Frame) {
    match dst {
        Place::IntReg(r) => {
            if r != src.0 {
                emit_mov_rr(code, Reg(r), src);
            }
        }
        Place::Spill(_) => spill_dst_to_slot(code, dst, src, frame),
        Place::FpReg(r) => super::encode::emit_movq_xmm_r(code, Reg(r), src),
        Place::None => {}
    }
}

/// Number of XMM argument registers a call plan uses (System V AMD64
/// 3.2.3: a variadic call reports it in `al`).
fn xmm_arg_count(plan: &super::CallPlan) -> u8 {
    plan.placements
        .iter()
        .map(|p| match p {
            super::ArgPlacement::FpReg(_) => 1,
            // An aggregate's SSE-classed slots occupy vector registers
            // like a scalar double does, and `al` counts registers, not
            // arguments (System V AMD64 psABI 3.5.7).
            super::ArgPlacement::StructRegs { regs, n, .. } => {
                regs.iter().take(*n as usize).filter(|c| c.is_fp).count()
            }
            _ => 0,
        })
        .sum::<usize>() as u8
}

/// `vzeroupper` ahead of a call or return out of a body holding 256- or
/// 512-bit values ([`Frame::wide_regs`]), unless an argument or the result
/// is a vector that wide in its register (`wide_live`), whose upper bits it
/// would clear.
pub(super) fn clear_upper(code: &mut CodeBuf, frame: Frame, wide_live: bool) {
    if frame.wide_regs && !wide_live && code.upper_dirty {
        super::encode::emit_vzeroupper(code);
    }
}

/// Whether a call passes a vector argument in a 256- or 512-bit register:
/// a value that wide, or an aggregate of the class the plan puts in one.
pub(super) fn wide_args(
    args: &[u32],
    aggs: &[Option<super::ArgAgg>],
    plan: &super::CallPlan,
    alloc: &Allocation,
) -> bool {
    use super::abi_classify::{AggClass, RegClass};
    // A zero read as a vector is as wide, but an integer register holds it.
    args.iter().any(|&a| {
        alloc.width(a) >= VecWidth::V256 && !matches!(place_of(alloc, a), Place::IntReg(_))
    }) || aggs.iter().zip(&plan.placements).any(|(a, p)| {
        matches!(p, super::ArgPlacement::StructRegs { .. })
            && a.as_ref().is_some_and(
                |a| matches!(&a.class, AggClass::Regs(c) if c[..] == [RegClass::Vector256]),
            )
    })
}

/// A direct call to `target_pc`: opcode E8 with a rel32 the fixup pass
/// patches once the callee's native offset is known.
fn emit_call_to(code: &mut CodeBuf, fixups: &mut Vec<Fixup>, target_pc: usize) {
    pad_group(code, 0, 5, Ends::Call);
    fixups.push(Fixup {
        native_offset: code.len(),
        target_ent_pc: target_pc,
        kind: super::encode::BranchKind::Call,
    });
    super::encode::emit_call_rel32(code, 0);
    code.name_last(|| t::Operand::Func(target_pc));
}

/// The plan a call marshals by: `plan`, whose window rsp descends by and
/// whose spilled sources the marshal reads that much higher; where the frame
/// has an outgoing area that holds the window (`Frame::out`), the window is
/// that area, which rsp already points at, so nothing moves. A frame with no
/// pointer has room for every call's.
fn windowed(plan: &super::CallPlan, frame: Frame) -> Emit<super::CallPlan> {
    let mut plan = plan.clone();
    let fits = plan.scratch_bytes <= frame.out;
    if frame.omit_fp && !fits {
        return fail("a call's stack arguments pass the outgoing area");
    }
    if frame.omit_fp || (frame.out > 0 && fits) {
        plan.scratch_bytes = 0;
    }
    Ok(plan)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_call(
    code: &mut CodeBuf,
    dst: Place,
    (target_pc, inline): (
        usize,
        Option<&'static [&'static [super::x87_routines::Insn]]>,
    ),
    args: &[u32],
    fixed_args: usize,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
    fixups: &mut Vec<Fixup>,
    callee_is_variadic: bool,
    fp_return: bool,
    fp_arg_mask: &crate::badc_codegen::ir::FpMask,
    arg_aggs: &[Option<u32>],
    agg_descs: &[super::super::ir::AggDesc],
    ret_agg: Option<u32>,
    ret_slot_local: i64,
    func: &FunctionSsa,
    ends_path: bool,
) -> Emit {
    // With no tagged aggregate `aggs` is empty and `plan_call_args_aggs`
    // reduces to the scalar placement, so every branch runs the aggregate
    // planner.
    let aggs = build_arg_aggs(arg_aggs, agg_descs, abi);
    // A variadic callee follows the host ABI: Win64 places every argument by
    // position, a floating-point one in both banks, as it does for a call
    // without a prototype (fewer named arguments than arguments); System V
    // AMD64 uses the standard banks and reports the XMM count in `al`. The
    // internal convention uses both banks; `fp_arg_mask` comes from the
    // argument types, since an FP constant rides an integer register.
    let unnamed = callee_is_variadic || fixed_args < args.len();
    let (plan, site, xmm_count) = if unnamed && abi.position_indexed_args {
        let plan = super::plan_mirrored_call(args.len(), fp_arg_mask, abi, &aggs);
        (plan, "Call (Win64 variadic)", None)
    } else if callee_is_variadic && abi.variadic_zero_xmm_count && !abi.position_indexed_args {
        let plan = super::plan_call_args_aggs(
            args.len(),
            fixed_args,
            fp_arg_mask,
            abi,
            &aggs,
            false,
            crate::badc_codegen::ir::ArgWidths::default(),
        );
        let xmm_used = xmm_arg_count(&plan);
        (plan, "Call (SysV variadic)", Some(xmm_used))
    } else if callee_is_variadic {
        // Outside both host branches a variadic callee would be marshaled
        // without the host variadic register protocol.
        return fail("Call: variadic callee not matched by a host-ABI branch");
    } else {
        let plan = super::plan_call_args_aggs(
            args.len(),
            args.len(),
            fp_arg_mask,
            abi,
            &aggs,
            false,
            crate::badc_codegen::ir::ArgWidths::default(),
        );
        (plan, "Call", None)
    };
    let plan = windowed(&plan, frame)?;
    if plan.scratch_bytes > 0 {
        let counter = scratch(code, S0);
        emit_stack_alloc(code, plan.scratch_bytes, Some(counter));
    }
    marshal_args(
        code,
        &plan,
        (args, &func.insts, func),
        &aggs,
        alloc,
        frame,
        abi,
        site,
    )?;
    if let Some(n) = xmm_count {
        super::encode::emit_mov_al_imm8(code, n);
    }
    match inline {
        Some(pieces) => {
            for &(text, bytes) in pieces.iter().flat_map(|p| p.iter()) {
                let at = code.len();
                code.extend_from_slice(bytes);
                if !bytes.is_empty() {
                    code.describe(at, || alloc::string::String::from(text));
                }
            }
        }
        None => {
            clear_upper(code, frame, wide_args(args, &aggs, &plan, alloc));
            emit_call_to(code, fixups, target_pc);
        }
    }
    if ends_path {
        return Ok(());
    }
    if plan.scratch_bytes > 0 {
        emit_add_rsp(code, plan.scratch_bytes);
    }
    // A <= 16-byte aggregate return arrives classified; larger ones keep the
    // out-pointer convention and never set `ret_agg`.
    if store_ret_agg(code, ret_agg, agg_descs, ret_slot_local, func, frame, abi) {
        return Ok(());
    }
    // An integer result lives in rax, an FP result in xmm0 (C99 6.2.5p10).
    if fp_return {
        xmm0_result_to_dst(code, dst, frame);
    } else if callee_is_variadic {
        mirror_int_dst(code, dst, Reg::RAX, frame);
    } else {
        int_result_to_dst(code, dst, Reg::RAX, frame);
    }
    Ok(())
}

pub(super) fn emit_call_ext(
    code: &mut CodeBuf,
    dst: Place,
    v: super::super::ir::ValueId,
    binding_idx: i64,
    (callee_variadic, fixed_args): (bool, usize),
    args: &[u32],
    fp_arg_mask: &crate::badc_codegen::ir::FpMask,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
    target: Target,
    plt_call_fixups: &mut Vec<PltCallFixup>,
    imports: &super::ResolvedImports,
    arg_aggs: &[Option<u32>],
    agg_descs: &[super::super::ir::AggDesc],
    ret_agg: Option<u32>,
    ret_slot_local: i64,
    func: &FunctionSsa,
    ends_path: bool,
) -> Emit {
    let Some(import_index) = imports.index_of_binding(binding_idx) else {
        return fail("CallExt: binding index has no resolved import");
    };
    let imp = &imports.imports[import_index];
    let fixed = if callee_variadic {
        fixed_args.min(args.len())
    } else {
        args.len()
    };
    // With no by-value struct argument this reduces to the scalar
    // `plan_call_args` placement; a tagged aggregate rides through the
    // host-ABI argument-register packing instead.
    let aggs = build_arg_aggs(arg_aggs, agg_descs, abi);
    let plan = if callee_variadic && abi.position_indexed_args {
        super::plan_mirrored_call(args.len(), fp_arg_mask, abi, &aggs)
    } else {
        super::plan_call_args_aggs(
            args.len(),
            fixed,
            fp_arg_mask,
            abi,
            &aggs,
            false,
            crate::badc_codegen::ir::ArgWidths::default(),
        )
    };
    let xmm_used = xmm_arg_count(&plan);
    let plan = windowed(&plan, frame)?;
    if plan.scratch_bytes > 0 {
        let counter = scratch(code, S0);
        emit_stack_alloc(code, plan.scratch_bytes, Some(counter));
    }
    marshal_args(
        code,
        &plan,
        (args, &func.insts, func),
        &aggs,
        alloc,
        frame,
        abi,
        "CallExt",
    )?;
    // System V AMD64 3.2.3: a variadic callee reads the XMM argument count
    // from `al`, which a call without a prototype passes as well. Win64
    // clears `variadic_zero_xmm_count`.
    if abi.variadic_zero_xmm_count && (callee_variadic || !imp.prototyped) {
        super::encode::emit_mov_al_imm8(code, xmm_used);
    }
    clear_upper(code, frame, wide_args(args, &aggs, &plan, alloc));
    pad_group(code, 0, 5, Ends::Call);
    let call_site = code.len();
    plt_call_fixups.push(PltCallFixup {
        instr_offset: call_site,
        import_index,
        is_tail: false,
        is_addr: false,
    });
    super::encode::emit_call_rel32(code, 0);
    code.name_last(|| t::Operand::Import(import_index));
    if ends_path {
        return Ok(());
    }
    if plan.scratch_bytes > 0 {
        emit_add_rsp(code, plan.scratch_bytes);
    }
    // A register-returned aggregate (System V AMD64 3.2.3) stores into the
    // caller's result temp -- a `long double` from st(0) among them; > 16-byte
    // returns take the out-pointer path.
    if store_ret_agg(code, ret_agg, agg_descs, ret_slot_local, func, frame, abi) {
        return Ok(());
    }
    // A sub-word integer return is extended into rax; an FP return arrives
    // in xmm0 and routes to the allocated place.
    if imp.returns_fp() {
        // An f32 result is the single in the low 32 bits of xmm0, the form the
        // FP casts and `StoreLocal F32` consume, so it routes without widening.
        xmm0_result_to_dst(code, dst, frame);
        return Ok(());
    }
    let ext = super::call_result_extension(imp.return_type_tag, target, alloc, v);
    super::encode::emit_extend_rax_for_return(code, ext);
    mirror_int_dst(code, dst, Reg::RAX, frame);
    Ok(())
}

/// The ABI a call site marshals to: the callee's own convention, the
/// target's unless it declares `ms_abi` / `sysv_abi`; never the caller's.
/// The rest of `Abi` describes this compilation and carries over.
pub(super) fn callee_abi(
    abi: super::Abi,
    target: Target,
    conv: crate::badc_codegen::target::CallConv,
) -> super::Abi {
    let row = target.abi_for(conv);
    super::Abi {
        int_arg_regs: row.int_arg_regs,
        shadow_space: row.shadow_space,
        variadic_on_stack: row.variadic_on_stack,
        variadic_int_only: row.variadic_int_only,
        position_indexed_args: row.position_indexed_args,
        pair_align16_gprs: row.pair_align16_gprs,
        packed_stack_args: row.packed_stack_args,
        natural_composite_align: row.natural_composite_align,
        variadic_zero_xmm_count: row.variadic_zero_xmm_count,
        ..abi
    }
}

/// Memory operand for a folded indirect-call target that stays valid after
/// argument marshalling and stack-window allocation.
fn post_marshal_call_mem(
    target: u32,
    plan: &super::CallPlan,
    marshal_clobbers: u16,
    fcx: &FnCtx,
) -> Option<super::encode::Mem> {
    let FnCtx {
        func,
        alloc,
        frame,
        abi,
        ..
    } = *fcx;
    let alive = |v: u32| match place_of(alloc, v) {
        Place::IntReg(r) if marshal_clobbers & (1 << r) == 0 => Some(Reg(r)),
        _ => None,
    };
    match func.insts[target as usize] {
        Inst::Load {
            pc_rel: true,
            addr,
            disp,
            ..
        } => super::super::passes::index_fold::pc_rel_data(func, addr, i64::from(disp))
            .map(|_| super::encode::Mem::Rip),
        Inst::Load { addr, disp, .. } => Some(super::encode::Mem::at(alive(addr)?, disp)),
        Inst::LoadLocal { off, disp, .. } => {
            let (base, bytes) = super::mem::local_slot_base_disp(off, func, frame, abi);
            let shift = if base == Reg::RSP {
                i64::from(plan.scratch_bytes)
            } else {
                0
            };
            let total = i32::try_from(bytes + shift + i64::from(disp)).ok()?;
            Some(super::encode::Mem::at(base, total))
        }
        Inst::LoadIndexed {
            base,
            index,
            scale,
            disp,
            abs_base,
            ..
        } => {
            let ri = alive(index)?;
            if abs_base {
                return Some(super::encode::Mem::Index { index: ri, scale });
            }
            if let Some((fb, fdisp)) = super::inst::frame_object_base(func, base, frame, abi) {
                let shift = if fb == Reg::RSP {
                    i64::from(plan.scratch_bytes)
                } else {
                    0
                };
                let total = i32::try_from(i64::from(fdisp) + shift + i64::from(disp)).ok()?;
                return Some(super::encode::Mem::Base {
                    base: fb,
                    index: Some((ri, scale)),
                    disp: total,
                });
            }
            let rb = alive(base)?;
            Some(super::encode::Mem::Base {
                base: rb,
                index: Some((ri, scale)),
                disp,
            })
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_call_indirect(
    out: &mut Out,
    dst: Place,
    target: u32,
    args: &[u32],
    callee_variadic: bool,
    abi: super::Abi,
    fp_return: bool,
    fp_arg_mask: &crate::badc_codegen::ir::FpMask,
    arg_aggs: &[Option<u32>],
    agg_descs: &[super::super::ir::AggDesc],
    ret_agg: Option<u32>,
    ret_slot_local: i64,
    fcx: &FnCtx,
    ends_path: bool,
) -> Emit {
    let FnCtx {
        func, alloc, frame, ..
    } = *fcx;
    let target_folded = alloc.int_mem_operand(target);
    let target_place = place_of(alloc, target);
    // A Win64 indirect call to a variadic or unprototyped callee places every
    // argument by position, a floating-point one in both banks; every other
    // dialect treats all arguments as fixed. A tagged by-value aggregate
    // rides `plan_call_args_aggs`; with none the plan is the scalar placement.
    let aggs = build_arg_aggs(arg_aggs, agg_descs, abi);
    let plan = if callee_variadic && abi.position_indexed_args {
        super::plan_mirrored_call(args.len(), fp_arg_mask, abi, &aggs)
    } else {
        super::plan_call_args_aggs(
            args.len(),
            args.len(),
            fp_arg_mask,
            abi,
            &aggs,
            false,
            crate::badc_codegen::ir::ArgWidths::default(),
        )
    };
    let sysv_variadic_call = callee_variadic && abi.sysv_host_variadic();
    let mut guarded = abi;
    guarded.hardening.guard_cf &= !sysv_variadic_call;
    let xmm_used = xmm_arg_count(&plan);
    if target_folded
        && !guarded.hardening.guard_cf
        && abi.hardening.indirect_branch == crate::badc_codegen::IndirectBranch::Keep
    {
        let wplan = windowed(&plan, frame)?;
        let mut marshal_clobbers =
            (1u16 << scratch_reg(out.cx.code, S0).0) | (1u16 << scratch_reg(out.cx.code, S1).0);
        if sysv_variadic_call {
            marshal_clobbers |= 1 << Reg::RAX.0;
        }
        for p in &wplan.placements {
            match *p {
                super::ArgPlacement::IntReg(r) => marshal_clobbers |= 1 << r,
                super::ArgPlacement::StructRegs { regs, n, .. } => {
                    for cr in regs.iter().take(n as usize) {
                        if !cr.is_fp {
                            marshal_clobbers |= 1 << cr.reg;
                        }
                    }
                }
                _ => {}
            }
        }
        for &(_, r) in &wplan.fp_mirrors {
            marshal_clobbers |= 1 << r;
        }
        if let Some(mem) = post_marshal_call_mem(target, &wplan, marshal_clobbers, fcx) {
            if wplan.scratch_bytes > 0 {
                let counter = scratch(out.cx.code, S0);
                emit_stack_alloc(out.cx.code, wplan.scratch_bytes, Some(counter));
            }
            marshal_args(
                out.cx.code,
                &wplan,
                (args, &func.insts, func),
                &aggs,
                alloc,
                frame,
                abi,
                "CallIndirect",
            )?;
            if sysv_variadic_call {
                super::encode::emit_mov_al_imm8(out.cx.code, xmm_used);
            }
            clear_upper(out.cx.code, frame, wide_args(args, &aggs, &wplan, alloc));
            pad_group(out.cx.code, 0, super::encode::call_mem_len(mem), Ends::Call);
            let field = super::encode::emit_call_mem(out.cx.code, mem);
            super::inst::record_folded_pc_rel(out, field, target, fcx);
            if ends_path {
                return Ok(());
            }
            if wplan.scratch_bytes > 0 {
                emit_add_rsp(out.cx.code, wplan.scratch_bytes);
            }
            if store_ret_agg(
                out.cx.code,
                ret_agg,
                agg_descs,
                ret_slot_local,
                func,
                frame,
                abi,
            ) {
                return Ok(());
            }
            if fp_return {
                xmm0_result_to_dst(out.cx.code, dst, frame);
            } else {
                int_result_to_dst(out.cx.code, dst, Reg::RAX, frame);
            }
            return Ok(());
        }
    }
    // The staged target must avoid every register the marshal reads (the
    // argument sources) or writes (every integer register the plan fills
    // with another value, and the staging scratch 0).
    let mut blocked: alloc::vec::Vec<Reg> =
        alloc::vec::Vec::with_capacity(args.len() + abi.int_arg_regs.len() + 2);
    blocked.extend(plan.int_regs_besides(args, target).map(Reg));
    blocked.push(scratch_reg(out.cx.code, S0));
    // A System V variadic call sets `al` just before the `call`, so the
    // target must not sit in rax.
    if sysv_variadic_call {
        blocked.push(Reg::RAX);
    }
    // A target in a register the marshal does not write (scratch 1 copies
    // its memory arguments) is called where it is.
    let s1 = scratch_reg(out.cx.code, S1);
    let in_place = if target_folded {
        None
    } else {
        match target_place {
            Place::IntReg(r) if r != s1.0 && !blocked.iter().any(|b| b.0 == r) => Some(Reg(r)),
            _ => None,
        }
    };
    // An aggregate given as its parts reads them from their places.
    let parts = |a: u32| match func.insts.get(a as usize) {
        Some(Inst::AggParts { parts, .. }) => parts.as_slice(),
        _ => &[],
    };
    for &a in args.iter().chain(args.iter().flat_map(|&a| parts(a))) {
        if let Some(Place::IntReg(r)) = alloc.places.get(a as usize) {
            blocked.push(Reg(*r));
        }
    }
    // Otherwise the target pointer moves to a caller-saved scratch before
    // the marshal clobbers it; when every candidate is blocked it spills
    // to the stack. Scratch 1 is the branch register when the marshal leaves
    // it alone: its memory-argument, aggregate and va_list paths are the
    // only writers.
    let s1_free = !callee_variadic
        && plan.placements.iter().all(|p| {
            matches!(
                p,
                super::ArgPlacement::IntReg(_) | super::ArgPlacement::FpReg(_)
            )
        });
    let free = |r: Reg| !blocked.iter().any(|b| b.0 == r.0) && !abi.fixed_regs.has_gpr(r.0);
    let target_scratch = match in_place {
        Some(r) => Some(r),
        None if s1_free && free(s1) => Some(scratch(out.cx.code, S1)),
        None => pick_caller_saved_scratch(Reg(0xff), &blocked, abi.fixed_regs),
    };
    let spilled = !target_folded && matches!(target_place, Place::Spill(_));
    if target_scratch.is_some() || spilled {
        if let Some(target_scratch) = target_scratch {
            if target_folded {
                let Some((mem, _)) =
                    super::inst::folded_int_operand(out.cx.code, target, fcx, S0, S1)
                else {
                    return fail("CallIndirect: folded target address invalid");
                };
                let field =
                    super::encode::emit_rm_mem(out.cx.code, Mnem::Mov, 8, target_scratch, mem);
                super::inst::record_folded_pc_rel(out, field, target, fcx);
            } else {
                let Some(target_r) =
                    materialize_int(out.cx.code, target_place, target_scratch, frame)
                else {
                    return fail("CallIndirect: target not int reg / spill");
                };
                if target_r.0 != target_scratch.0 {
                    emit_mov_rr(out.cx.code, target_scratch, target_r);
                }
            }
        }
        let code = &mut *out.cx.code;
        let extern_sites = &mut *out.cx.asm_extern_call_sites;
        let extern_data_refs = &mut *out.cx.user_extern_data_refs;
        let plan = windowed(&plan, frame)?;
        if plan.scratch_bytes > 0 {
            let counter = scratch(code, S0);
            emit_stack_alloc(code, plan.scratch_bytes, Some(counter));
        }
        marshal_args(
            code,
            &plan,
            (args, &func.insts, func),
            &aggs,
            alloc,
            frame,
            abi,
            "CallIndirect",
        )?;
        let call_r = match target_scratch {
            Some(r) => r,
            None => {
                let sp_shift = plan.scratch_bytes;
                let Some(r) = materialize_int_shifted(code, target_place, S0, frame, sp_shift)
                else {
                    return fail("CallIndirect: target not int reg / spill");
                };
                r
            }
        };
        if sysv_variadic_call {
            super::encode::emit_mov_al_imm8(code, xmm_used);
        }
        clear_upper(code, frame, wide_args(args, &aggs, &plan, alloc));
        emit_indirect_call(code, call_r, guarded, extern_sites, extern_data_refs);
        if ends_path {
            return Ok(());
        }
        if plan.scratch_bytes > 0 {
            emit_add_rsp(code, plan.scratch_bytes);
        }
    } else {
        // No register survives the marshal: the target spills to a keep or
        // 16-byte stack slot above the scratch window and reloads into S0.
        let target_r = if target_folded {
            let Some((mem, _)) = super::inst::folded_int_operand(out.cx.code, target, fcx, S0, S1)
            else {
                return fail("CallIndirect: folded target address invalid");
            };
            let dst_r = scratch(out.cx.code, S0);
            let field = super::encode::emit_rm_mem(out.cx.code, Mnem::Mov, 8, dst_r, mem);
            super::inst::record_folded_pc_rel(out, field, target, fcx);
            dst_r
        } else {
            let Some(r) = materialize_int(out.cx.code, target_place, S0, frame) else {
                return fail("CallIndirect: target not int reg / spill");
            };
            r
        };
        let code = &mut *out.cx.code;
        let extern_sites = &mut *out.cx.asm_extern_call_sites;
        let extern_data_refs = &mut *out.cx.user_extern_data_refs;
        // A frame with no pointer keeps rsp: the target waits in a keep slot.
        if frame.omit_fp {
            let (base, disp) = super::keep_slot(code, frame, super::keep::CALL_TARGET);
            emit_mov_mem_r(code, base, disp, target_r);
            let site = "CallIndirect";
            marshal_args(
                code,
                &windowed(&plan, frame)?,
                (args, &func.insts, func),
                &aggs,
                alloc,
                frame,
                abi,
                site,
            )?;
            let t = scratch(code, S0);
            emit_mov_r_mem(code, t, base, disp);
            if sysv_variadic_call {
                super::encode::emit_mov_al_imm8(code, xmm_used);
            }
            clear_upper(code, frame, wide_args(args, &aggs, &plan, alloc));
            emit_indirect_call(code, t, guarded, extern_sites, extern_data_refs);
            if ends_path {
                return Ok(());
            }
        } else {
            let slot_bytes = 16u32;
            emit_sub_rsp(code, slot_bytes);
            emit_mov_mem_r(code, Reg::RSP, 0, target_r);
            if plan.scratch_bytes > 0 {
                let counter = scratch(code, S0);
                emit_stack_alloc(code, plan.scratch_bytes, Some(counter));
            }
            // The slot joins the rsp shift the marshal applies to its spilled-source
            // reloads.
            let mut shifted = plan.clone();
            shifted.scratch_bytes = plan.scratch_bytes + slot_bytes;
            marshal_args(
                code,
                &shifted,
                (args, &func.insts, func),
                &aggs,
                alloc,
                frame,
                abi,
                "CallIndirect",
            )?;
            // The target slot sits just above the marshal's scratch
            // window, at [rsp + scratch_bytes] after the second sub.
            let t = scratch(code, S0);
            emit_mov_r_mem(code, t, Reg::RSP, plan.scratch_bytes as i32);
            if sysv_variadic_call {
                super::encode::emit_mov_al_imm8(code, xmm_used);
            }
            clear_upper(code, frame, wide_args(args, &aggs, &plan, alloc));
            emit_indirect_call(code, t, guarded, extern_sites, extern_data_refs);
            if ends_path {
                return Ok(());
            }
            if plan.scratch_bytes > 0 {
                emit_add_rsp(code, plan.scratch_bytes);
            }
            emit_add_rsp(code, slot_bytes);
        }
    }
    let code = &mut *out.cx.code;
    // A register-returned aggregate (System V AMD64 3.2.3) stores into the
    // caller's result temp.
    if store_ret_agg(code, ret_agg, agg_descs, ret_slot_local, func, frame, abi) {
        return Ok(());
    }
    // A floating-point return rides xmm0 (C99 6.2.5p10); an integer
    // / pointer return rides rax. `fp_return` selects the source for
    // every dst kind.
    if fp_return {
        xmm0_result_to_dst(code, dst, frame);
    } else {
        int_result_to_dst(code, dst, Reg::RAX, frame);
    }
    Ok(())
}

/// System V AMD64 `va_arg` (ABI 3.5.7). `args[0]` is the `__va_list_tag`
/// pointer, `args[1]` the packed `VaArgDesc`. Returns the address of the
/// slot holding the next argument and advances the matching field: an
/// integer class comes from the register save area at `gp_offset` (< 48,
/// step 8), a floating-point one at `fp_offset` (< 176, step 16), else from
/// `overflow_arg_area` (step 8). An aggregate whose eightbytes are not all
/// INTEGER is copied eightbyte by eightbyte from both areas into the
/// temporary `args[2]` names, whose address is returned. Layout: gp_offset
/// at +0, fp_offset at +4, overflow_arg_area at +8, reg_save_area at +16.
pub(super) fn emit_va_arg_sysv(
    code: &mut CodeBuf,
    args: &[u32],
    dst: Place,
    func: &FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
) -> Emit {
    use crate::badc_codegen::op::VaArgDesc;
    // Recover the packed descriptor from the `Inst::Imm` the parser
    // folded for the type operand.
    let descriptor = match func
        .insts
        .get(args.get(1).copied().unwrap_or(u32::MAX) as usize)
    {
        Some(Inst::Imm(d)) => *d,
        _ => return fail("VaArg: descriptor operand is not a constant"),
    };
    let desc = VaArgDesc::unpack(descriptor);
    let composed = desc.kind == VaArgDesc::EIGHTBYTES;
    if args.len() != 2 + usize::from(composed) {
        return fail("VaArg: expected (ap, descriptor) and a composed aggregate's temporary");
    }
    let memory = desc.kind == crate::badc_codegen::op::VaArgDesc::MEMORY;
    let is_fp = desc.kind != crate::badc_codegen::op::VaArgDesc::INT && !memory;
    // Cursor pointer (struct address) held in scratch 1, the result address
    // computed in scratch 0; both are disjoint from the allocator-chosen
    // `dst`, and the sequence branches, so both are taken first.
    let Some(ap_place) = alloc.places.get(args[0] as usize).copied() else {
        return fail("VaArg: &ap value id out of range");
    };
    let (s0, s1) = (scratch(code, S0), scratch(code, S1));
    let Some(ap) = materialize_int(code, ap_place, s1, frame) else {
        return fail("VaArg: &ap not in int reg / spill");
    };
    // Scratch 1 holds the struct pointer across the whole sequence, so the
    // offset writebacks clobber no live value.
    if ap != s1 {
        emit_mov_rr(code, s1, ap);
    }
    let ap = s1;
    if desc.kind == VaArgDesc::NONE {
        int_result_to_dst(code, dst, ap, frame);
        return Ok(());
    }
    // A by-value integer-class aggregate spans `ceil(size/8)` consecutive gp
    // slots and rides the save area only when all of them fit; an FP
    // argument is a single double or a vector, each one 16-byte save slot.
    let aligned = ((desc.size as i32 + 7) & !7).max(8);
    let (off_disp, bound, step): (i32, i32, i32) = if is_fp {
        (4, 176, 16)
    } else {
        (0, 48 - (aligned - 8), aligned)
    };
    // The sequence touches only the scratch pair and the in-memory fields,
    // so no allocated value is clobbered.
    let mut to_done = None;
    if composed {
        let temp = args.get(2).map_or(Place::None, |&t| place_of(alloc, t));
        to_done = Some(emit_va_arg_eightbytes(code, desc, ap, temp, frame)?);
    } else if !memory && (is_fp || desc.size <= 16) {
        // A MEMORY-class argument (3.2.3) is passed on the stack alone.
        super::encode::emit_mov_r32_mem(code, s0, ap, off_disp);
        // cmp s0d, bound ; jae use_overflow
        let to_overflow = jump_group(code, |c| {
            super::encode::emit_ri(c, Mnem::Cmp, 8, s0, bound);
            super::encode::emit_jcc_rel32(c, Cc::Ae, 0);
        });
        // --- register-save path ---
        // s0 = offset + reg_save_area (at [ap + 16]) = the argument slot,
        // then bump the offset field in memory by step.
        super::encode::emit_rm(code, Mnem::Add, 8, s0, ap, 16);
        super::encode::emit_mi(code, Mnem::Add, 4, ap, off_disp, step);
        // jmp done
        to_done = Some(jump_group(code, |c| super::encode::emit_jmp_rel32(c, 0)));
        let overflow = code.len();
        patch_jump(code, to_overflow, 4, overflow);
    }
    // --- overflow path ---
    // The overflow slot, advanced by the argument's eightbyte span (System V
    // AMD64 3.5.7 rounds each overflow argument up to an eightbyte).
    emit_mov_r_mem(code, s0, ap, 8);
    // 3.5.7: a type aligned above 8 reads the overflow area 16-aligned.
    if desc.align > 8 {
        let align = desc.align as i32;
        super::encode::emit_ri(code, Mnem::Add, 8, s0, align - 1);
        super::encode::emit_ri(code, Mnem::And, 8, s0, -align);
        emit_mov_mem_r(code, ap, 8, s0);
    }
    super::encode::emit_mi(code, Mnem::Add, 8, ap, 8, aligned);
    // --- done: s0 holds the argument address; deliver it to dst. ---
    if let Some(end) = to_done {
        let done = code.len();
        patch_jump(code, end, 4, done);
    }
    int_result_to_dst(code, dst, s0, frame);
    Ok(())
}

/// The register path of a composed System V `va_arg`: branch to the
/// overflow path (emitted next, at the returned `jmp`'s end) unless every
/// eightbyte's register fits in its save area, else copy each eightbyte from
/// its slot into `temp` -- an INTEGER one from `gp_offset`, an SSE one and
/// the SSEUP after it from one 16-byte slot at `fp_offset` -- advance both
/// offsets and leave `temp` in scratch 0. rax is borrowed around the copy. Returns
/// the end of the `jmp` to the join.
fn emit_va_arg_eightbytes(
    code: &mut CodeBuf,
    desc: crate::badc_codegen::op::VaArgDesc,
    ap: Reg,
    temp: Place,
    frame: Frame,
) -> Emit<usize> {
    use crate::badc_codegen::op::VaArgDesc;
    let n = desc.size.div_ceil(8);
    let count = |class| (0..n).filter(|&k| desc.eightbyte(k) == class).count() as i32;
    let (num_gp, num_fp) = (count(VaArgDesc::EB_INTEGER), count(VaArgDesc::EB_SSE));
    let mut to_overflow = Vec::new();
    let s0 = scratch(code, S0);
    for (num, off_disp, limit, slot) in [(num_gp, 0, 48, 8), (num_fp, 4, 176, 16)] {
        if num > 0 {
            super::encode::emit_mov_r32_mem(code, s0, ap, off_disp);
            to_overflow.push(jump_group(code, |c| {
                super::encode::emit_ri(c, Mnem::Cmp, 8, s0, limit - slot * num);
                super::encode::emit_jcc_rel32(c, Cc::A, 0);
            }));
        }
    }
    let borrow = Reg::RAX;
    super::encode::emit_push_r(code, borrow);
    let Some(base) = materialize_int_shifted(code, temp, borrow, frame, 8) else {
        return fail("VaArg: composed aggregate's temporary not in int reg / spill");
    };
    for k in 0..n {
        let (off_disp, step, parts) = match desc.eightbyte(k) {
            VaArgDesc::EB_INTEGER => (0, 8, 1),
            VaArgDesc::EB_SSE if k + 1 < n && desc.eightbyte(k + 1) == VaArgDesc::EB_SSEUP => {
                (4, 16, 2)
            }
            VaArgDesc::EB_SSE => (4, 16, 1),
            _ => continue,
        };
        for part in 0..parts {
            super::encode::emit_mov_r32_mem(code, s0, ap, off_disp);
            super::encode::emit_rm(code, Mnem::Add, 8, s0, ap, 16);
            emit_mov_r_mem(code, s0, s0, 8 * part);
            emit_mov_mem_r(code, base, (8 * (k + part as u32)) as i32, s0);
        }
        super::encode::emit_mi(code, Mnem::Add, 4, ap, off_disp, step);
    }
    emit_mov_rr(code, s0, base);
    super::encode::emit_pop_r(code, borrow);
    let to_done = jump_group(code, |c| super::encode::emit_jmp_rel32(c, 0));
    let overflow = code.len();
    for end in to_overflow {
        patch_jump(code, end, 4, overflow);
    }
    Ok(to_done)
}

/// How an indirect tail call's target register is staged relative to `marshal_args`.
#[derive(Clone, Copy)]
pub(super) enum IndirectStage {
    InPlace,
    BeforeMarshal,
    AfterMarshal,
}

/// The callee a tail call jumps to: a function of the unit by its entry
/// pc, a library function by its import slot, or an indirect target value.
#[derive(Clone, Copy)]
pub(super) enum TailTarget {
    Local(usize),
    Import(usize),
    Indirect {
        target: u32,
        jmp_reg: Reg,
        stage: IndirectStage,
        win64: bool,
    },
}

#[derive(Clone, Copy)]
pub(super) struct TailCall<'a> {
    pub(super) pc: usize,
    pub(super) target: TailTarget,
    pub(super) args: &'a [u32],
    pub(super) fp_arg_mask: &'a crate::badc_codegen::ir::FpMask,
}

/// The tail call when `block` returns the value of its last instruction
/// that emits code, a direct `Inst::Call` or a library `Inst::CallExt` the
/// epilogue can replace by a jump (a sibling call, which
/// `-fno-optimize-sibling-calls` turns off):
/// the arguments fit the host argument-register window, this function is
/// not variadic, the callee -- defined in this unit or declared with a
/// prototype -- is on the same convention with a known return extension
/// (none for a library callee, which is not variadic and whose result
/// needs none), no aggregate rides the call, and no `LocalAddr` (user local or c5 cdecl
/// cell) exists that could dangle once the frame is gone. The marshalled
/// arguments ride caller-saved registers, disjoint from the callee-saved
/// ones the epilogue restores.
#[allow(clippy::too_many_arguments)]
pub(super) fn detect_tail_call<'a>(
    func: &'a FunctionSsa,
    alloc: &Allocation,
    block: &super::super::ir::Block,
    abi: super::Abi,
    ret_tags: &alloc::collections::BTreeMap<usize, i64>,
    imports: &super::ResolvedImports,
    target: Target,
) -> Option<TailCall<'a>> {
    if !abi.sibling_calls {
        return None;
    }
    let (v, void) = super::ssa::emit_common::tail_call_site(func, alloc, block)?;
    let callee_ext = |tag: i64| super::return_extension(tag, target);
    let own_ext = callee_ext(func.ret_type_tag?);
    let (target, args, fp_arg_mask) = match &func.insts[v as usize] {
        Inst::Call {
            target_pc,
            call: cop,
            ..
        } if cop.ret_agg.is_none() => {
            let CallOperands {
                arg_aggs,
                args,
                callee_conv,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                ..
            } = &**cop;
            // The tail-call plan is the scalar one, which would pass an
            // aggregate by address rather than in its eightbytes.
            if arg_aggs.iter().any(Option::is_some) {
                return None;
            }
            // A variadic callee, or one called with fewer named arguments than
            // arguments (without a prototype on Win64), takes its own placement.
            if *callee_variadic || *fixed_args < args.len() {
                return None;
            }
            // A callee on another convention wants a different argument
            // window, shadow space and preserved-register set.
            if *callee_conv != func.conv {
                return None;
            }
            // The callee's return extension replaces this function's, so the
            // two contracts must agree; a function without a recorded type
            // has none.
            if !void && callee_ext(*ret_tags.get(target_pc)?) != own_ext {
                return None;
            }
            (TailTarget::Local(*target_pc), args.as_slice(), fp_arg_mask)
        }
        Inst::CallExt {
            binding_idx,
            call: cop,
            ..
        } if cop.ret_agg.is_none() => {
            let CallOperands {
                arg_aggs,
                args,
                callee_variadic,
                fp_arg_mask,
                ..
            } = &**cop;
            let index = imports.index_of_binding(*binding_idx)?;
            let imp = &imports.imports[index];
            // A library callee extends nothing, and the extension this call
            // would apply to its result is skipped by the jump.
            let scalar = arg_aggs.iter().all(Option::is_none);
            if !scalar
                || !imp.prototyped
                || *callee_variadic
                || func.conv != crate::badc_codegen::target::CallConv::Target
                || (!void && callee_ext(imp.return_type_tag?) != ReturnExt::None)
                || own_ext != ReturnExt::None
            {
                return None;
            }
            (TailTarget::Import(index), args.as_slice(), fp_arg_mask)
        }
        Inst::CallIndirect {
            target: fn_val,
            call: cop,
        } if cop.ret_agg.is_none() => {
            if alloc.int_mem_operand(*fn_val)
                || abi.hardening.guard_cf
                || abi.hardening.indirect_branch != crate::badc_codegen::IndirectBranch::Keep
                || abi.hardening.sls_indirect_jmp
            {
                return None;
            }
            let CallOperands {
                arg_aggs,
                args,
                callee_conv,
                callee_variadic,
                fixed_args,
                fp_arg_mask,
                fp_return,
                ..
            } = &**cop;
            if *callee_variadic
                || *fixed_args < args.len()
                || *callee_conv != func.conv
                || arg_aggs.iter().any(Option::is_some)
            {
                return None;
            }
            if !void {
                let tag = func.ret_type_tag?;
                let bare = crate::badc_codegen::types::strip_unsigned(tag);
                let is_f32_ret = crate::badc_codegen::types::is_float_ty(bare);
                if *fp_return != func.ret_is_fp || (func.ret_is_fp && func.is_f32(v) != is_f32_ret)
                {
                    return None;
                }
                if own_ext != ReturnExt::None && !(own_ext.high_word_only() && func.ret_low_word) {
                    return None;
                }
            }
            let tail_regs = [Reg::RAX, Reg::R10];
            let free_tail = |r: Reg| !abi.fixed_regs.has_gpr(r.0);
            let target_place = place_of(alloc, *fn_val);
            let (jmp_reg, stage) = match target_place {
                Place::IntReg(r) if tail_regs.iter().any(|t| t.0 == r && free_tail(*t)) => {
                    (Reg(r), IndirectStage::InPlace)
                }
                Place::Spill(_) => {
                    let r = tail_regs.into_iter().find(|&t| free_tail(t))?;
                    (r, IndirectStage::AfterMarshal)
                }
                Place::IntReg(r) if !abi.int_arg_regs.contains(&r) && r != Reg::R11.0 => {
                    let dst = tail_regs.into_iter().find(|&t| free_tail(t))?;
                    (dst, IndirectStage::AfterMarshal)
                }
                Place::IntReg(_) => {
                    let dst = tail_regs.into_iter().find(|&t| {
                        free_tail(t)
                            && !args.iter().any(|&a| {
                                matches!(alloc.places.get(a as usize), Some(Place::IntReg(ar)) if *ar == t.0)
                            })
                    })?;
                    (dst, IndirectStage::BeforeMarshal)
                }
                _ => return None,
            };
            (
                TailTarget::Indirect {
                    target: *fn_val,
                    jmp_reg,
                    stage,
                    win64: target.is_windows(),
                },
                args.as_slice(),
                fp_arg_mask,
            )
        }
        _ => return None,
    };
    // A stack argument would land in this function's incoming argument area.
    let plan = super::plan_call_args(args.len(), args.len(), fp_arg_mask, abi);
    if plan
        .placements
        .iter()
        .any(|p| matches!(p, super::ArgPlacement::Stack(_)))
    {
        return None;
    }
    if func.is_variadic {
        return None;
    }
    if !super::ssa::emit_common::frame_outlives_no_address(func) {
        return None;
    }
    Some(TailCall {
        pc: v as usize,
        target,
        args,
        fp_arg_mask,
    })
}

/// A tail call: `marshal_args; epilogue; jmp target`. The epilogue is
/// `emit_return`'s teardown without the return-value staging; the callee's
/// own `ret` returns to this function's caller.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_tail_call(
    code: &mut CodeBuf,
    tail: TailCall<'_>,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
    fixups: &mut Vec<Fixup>,
    plt_call_fixups: &mut Vec<PltCallFixup>,
    func: &FunctionSsa,
    extern_sites: &mut Vec<super::UserExternCallSite>,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
    ex: &mut Vec<(usize, super::X64ExitStep)>,
) -> Emit {
    let TailCall {
        args, fp_arg_mask, ..
    } = tail;
    // The restores below write only registers the shared convention keeps,
    // none of which carries an argument.
    let mut plan = super::plan_call_args(args.len(), args.len(), fp_arg_mask, abi);
    // `detect_tail_call` rejects a call with a stack argument.
    if plan
        .placements
        .iter()
        .any(|p| matches!(p, super::ArgPlacement::Stack(_)))
    {
        unreachable!(
            "ICE: tail-call planner returned a Stack arg placement; \
             detect_tail_call should have rejected it"
        );
    }
    // No scratch window is allocated here (the callee inherits the slot from
    // this function's caller), so rsp has not moved and the marshal's
    // sp shift must be zero.
    plan.scratch_bytes = 0;
    if let TailTarget::Indirect {
        target,
        jmp_reg,
        stage: IndirectStage::BeforeMarshal,
        ..
    } = tail.target
        && let Place::IntReg(r) = place_of(alloc, target)
        && r != jmp_reg.0
    {
        emit_mov_rr(code, jmp_reg, Reg(r));
    }
    marshal_args(
        code,
        &plan,
        (args, &[], func),
        &[],
        alloc,
        frame,
        abi,
        "TailCall",
    )?;
    if let TailTarget::Indirect {
        target,
        jmp_reg,
        stage: IndirectStage::AfterMarshal,
        ..
    } = tail.target
    {
        let tp = place_of(alloc, target);
        let Some(src) = materialize_int(code, tp, jmp_reg, frame) else {
            return fail("TailCallIndirect: target not int reg / spill");
        };
        if src.0 != jmp_reg.0 {
            emit_mov_rr(code, jmp_reg, src);
        }
    }
    // `emit_return`'s epilogue without the return-value staging. A frame
    // realigned for an over-aligned object has rsp below the saves;
    // `detect_tail_call` admits it, no address of the object being taken.
    emit_canary_check(code, frame, abi, extern_sites, extern_data_refs);
    restore_dynamic_sp(code, frame, alloc);
    restore_callee_saved(code, frame, alloc, ex);
    clear_upper(code, frame, wide_args(args, &[], &plan, alloc));
    let tail_len = match tail.target {
        TailTarget::Local(_) | TailTarget::Import(_) => 5,
        TailTarget::Indirect { jmp_reg, win64, .. } => {
            if win64 {
                3
            } else {
                2 + usize::from(jmp_reg.high())
            }
        }
    };
    pad_epilogue(code, (func, frame, alloc, abi), tail_len, Ends::Jump);
    emit_frame_teardown(code, func, frame, alloc, abi, ex);
    // A Call-kind fixup resolves the rel32 like an intra-unit call, an import
    // fixup as a call through the import's trampoline; the opcode is `jmp`.
    let jmp_site = code.len();
    match tail.target {
        TailTarget::Local(target_pc) => {
            fixups.push(Fixup {
                native_offset: jmp_site,
                target_ent_pc: target_pc,
                kind: super::encode::BranchKind::Jmp,
            });
            super::encode::emit_jmp_rel32(code, 0);
            code.name_last(|| t::Operand::Func(target_pc));
        }
        TailTarget::Import(import_index) => {
            plt_call_fixups.push(PltCallFixup {
                instr_offset: jmp_site,
                import_index,
                is_tail: true,
                is_addr: false,
            });
            super::encode::emit_jmp_rel32(code, 0);
            code.name_last(|| t::Operand::Import(import_index));
        }
        TailTarget::Indirect { jmp_reg, win64, .. } => {
            if win64 {
                super::encode::emit_jmp_r_rex_w(code, jmp_reg);
            } else {
                super::encode::emit_jmp_r(code, jmp_reg);
            }
        }
    }
    code.windows.quiet = false;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The marshal's register moves as `(dst, src)`, the gprs numbered from 16.
    fn decode_moves(mut code: &[u8]) -> Vec<(u8, u8)> {
        let mut forms: Vec<(Vec<u8>, (u8, u8))> = Vec::new();
        for a in 0..16u8 {
            for b in 0..16u8 {
                let mut c = CodeBuf::default();
                emit_movapd_xmm_xmm(&mut c, Reg(a), Reg(b));
                forms.push((c.into_bytes(), (a, b)));
                let mut c = CodeBuf::default();
                emit_movq_xmm_r(&mut c, Reg(a), Reg(b));
                forms.push((c.into_bytes(), (a, 16 + b)));
                let mut c = CodeBuf::default();
                super::super::encode::emit_movq_r_xmm(&mut c, Reg(a), Reg(b));
                forms.push((c.into_bytes(), (16 + a, b)));
            }
        }
        let mut out = Vec::new();
        while !code.is_empty() {
            let (bytes, mv) = forms
                .iter()
                .filter(|(f, _)| code.starts_with(f))
                .max_by_key(|(f, _)| f.len())
                .unwrap_or_else(|| panic!("not a register move: {code:02x?}"));
            out.push(*mv);
            code = &code[bytes.len()..];
        }
        out
    }

    /// A System V callee takes its sixth floating argument in xmm5, an
    /// operand scratch of the Microsoft x64 target (psABI 3.2.3).
    #[test]
    fn an_fp_argument_cycle_avoids_the_registers_the_call_fills() {
        let target = Target::WindowsX64;
        let program = crate::Compiler::with_target(
            "__attribute__((sysv_abi)) double sv6(double, double, double, double, double, \
             double);\n\
             double swap6(double x, double y, double z) { return sv6(y, x, 3.0, 4.0, 5.0, z); }\n\
             int main(void) { return 0; }"
                .into(),
            target,
        )
        .compile()
        .expect("compile");
        let funcs =
            crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&program, target, false, true)
                .expect("ssa");
        let func = funcs.iter().find(|f| f.name == "swap6").expect("swap6");
        let Some(Inst::Call { call, .. }) =
            func.insts.iter().find(|i| matches!(i, Inst::Call { .. }))
        else {
            panic!("swap6 calls sv6");
        };
        let CallOperands {
            args,
            callee_conv,
            fp_arg_mask,
            ..
        } = &**call;
        let mut alloc = super::super::ssa::reg_alloc::allocate(func, target, FixedRegs::NONE);
        let sources = [
            Place::FpReg(1),
            Place::FpReg(0),
            Place::IntReg(0),
            Place::IntReg(1),
            Place::IntReg(2),
            Place::FpReg(2),
        ];
        for (&a, &p) in args.iter().zip(&sources) {
            alloc.places[a as usize] = p;
        }
        let frame = compute_frame(func, &alloc, target.abi(), target);
        let abi = callee_abi(target.abi(), target, *callee_conv);
        let plan = super::super::plan_call_args(args.len(), args.len(), fp_arg_mask, abi);
        let mut code = CodeBuf::default();
        marshal_args(
            &mut code,
            &plan,
            (args, &[], func),
            &[],
            &alloc,
            frame,
            abi,
            "Call",
        )
        .expect("marshal");
        let mut regs: [u8; 32] = core::array::from_fn(|r| r as u8);
        for (dst, src) in decode_moves(&code) {
            regs[dst as usize] = regs[src as usize];
        }
        for (k, (p, s)) in plan.placements.iter().zip(&sources).enumerate() {
            let super::super::ArgPlacement::FpReg(t) = *p else {
                panic!("argument {k} placed {p:?}");
            };
            let want = match *s {
                Place::FpReg(r) => r,
                Place::IntReg(r) => 16 + r,
                _ => unreachable!(),
            };
            assert_eq!(
                t, k as u8,
                "System V places floating argument {k} in xmm{k}"
            );
            assert_eq!(
                regs[t as usize],
                want,
                "argument {k} in xmm{t}: {:02x?}",
                &code[..]
            );
        }
    }

    /// A Win64 indirect tail jump is `REX.W FF /4`, with REX.B merged into
    /// the same prefix for r8-r15.
    #[test]
    fn win64_indirect_tail_jump_carries_rex_w() {
        for (r, want) in [(0u8, [0x48, 0xFF, 0xE0]), (11, [0x49, 0xFF, 0xE3])] {
            let mut c = CodeBuf::default();
            super::super::encode::emit_jmp_r_rex_w(&mut c, Reg(r));
            assert_eq!(c.into_bytes(), want, "jmp through register {r}");
        }
    }
}
