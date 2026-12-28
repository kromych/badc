//! Coalescing hints and constraints for arguments, results, and phi operands.

use super::*;
use crate::badc_codegen::ssa::emit_common;

/// Populate per-call-argument coalescing hints. The i-th integer or
/// FP argument value at each `Inst::Call*` is hinted to the matching
/// host argument register so the allocator parks the value there from
/// its definition and the c5 emit's pre-call mov drops out.
///
/// Safety guards (mirrors `populate_return_hints`'s leaf gate):
///
/// * `last_use[v] == call_pc` -- v must die at this call. If v survives,
///   it would need either a callee-saved register or a spill, and the
///   caller-saved arg-register hint would clobber it.
/// * `!calls_after_def[v]` -- no intervening call between v's def and
///   the call site. compute_calls_after_def reports those that would
///   force callee-saved placement; the hint's caller-saved choice is
///   incompatible.
/// * v must not already carry a different hint (the existing
///   ParamRef / Return / Phi passes take precedence).
pub(super) fn populate_call_arg_hints(
    func: &FunctionSsa,
    target: Target,
    last_use: &[u32],
    calls_after_def: &[bool],
    fp_const: &[bool],
    hints: &mut [Option<u8>],
) {
    use crate::badc_codegen::ArgPlacement;
    let incoming: Vec<Option<(bool, u8)>> = param_incoming_plan(func, target)
        .iter()
        .map(|p| match *p {
            ArgPlacement::IntReg(r) => Some((false, r)),
            ArgPlacement::FpReg(r) => Some((true, r)),
            _ => None,
        })
        .collect();
    for (pc, inst) in func.insts.iter().enumerate() {
        let Some((args, _, plan)) = call_plan(func, inst, target) else {
            continue;
        };
        let Some(conv) = inst.call_conv() else {
            continue;
        };
        let abi = target.abi_for(conv);
        // An aggregate address: its first integer slot's register, else a free one.
        let taken = plan
            .placements
            .iter()
            .fold(0u64, |m, p| match p.register_part() {
                ArgPlacement::IntReg(r) => m | (1 << r),
                ArgPlacement::StructRegs { regs, n, .. } => regs[..n as usize]
                    .iter()
                    .filter(|c| !c.is_fp)
                    .fold(m, |m, c| m | (1 << c.reg)),
                _ => m,
            });
        let spare = abi
            .int_arg_regs
            .iter()
            .rev()
            .copied()
            .find(|&r| taken & (1 << r) == 0);
        let pc = pc as u32;
        for (&v, placement) in args.iter().zip(&plan.placements) {
            let vu = v as usize;
            // An aggregate given as its parts takes each in its register.
            if let (Some(Inst::AggParts { parts, .. }), ArgPlacement::StructRegs { regs, n, .. }) =
                (func.insts.get(vu), placement.register_part())
                && parts.len() == usize::from(n)
            {
                for (&p, c) in parts.iter().zip(&regs) {
                    let pu = p as usize;
                    let fp = fp_const.get(pu).copied().unwrap_or(false)
                        || result_kind(&func.insts[pu]) == ResultKind::Fp;
                    if fp == c.is_fp && last_use[pu] == pc && !calls_after_def[pu] {
                        hints[pu].get_or_insert(c.reg);
                    }
                }
                continue;
            }
            let (r, fp) = match placement.register_part() {
                ArgPlacement::IntReg(r) => (Some(r), false),
                ArgPlacement::FpReg(r) => (Some(r), true),
                ArgPlacement::StructRegs { regs, n, .. } => (
                    regs[..n as usize]
                        .iter()
                        .find(|c| !c.is_fp)
                        .map(|c| c.reg)
                        .or(spare),
                    false,
                ),
                ArgPlacement::StructStack { .. } => (spare, false),
                _ => (None, false),
            };
            let Some(r) = r else {
                continue;
            };
            // A constant the FP bank holds is a floating-point value.
            let in_fp = vu < hints.len()
                && (result_kind(&func.insts[vu]) == ResultKind::Fp
                    || fp_const.get(vu).copied().unwrap_or(false));
            if vu >= hints.len()
                || in_fp != fp
                || (!fp && result_kind(&func.insts[vu]) != ResultKind::Int)
            {
                continue;
            }
            // Each argument value's last use must be exactly this call,
            // and no other call may sit between its definition and this
            // call. Otherwise the caller-saved arg-register hint races
            // the intervening clobber.
            if last_use[vu] != pc || calls_after_def[vu] {
                continue;
            }
            // An existing hint stands, except the param-ref pass's home
            // hint for a parameter that is this call's argument: the
            // marshal reads the home, so the marshal's own register
            // governs, sparing the marshal the scratch swap a source
            // parked in another argument's register forces. The
            // later-parameter guard below keeps the entry hazard out.
            // The override never applies when the register is another
            // parameter's incoming register: that parameter's own home
            // hint pins it there, so the override would not be honored
            // and would displace the parameter's home instead -- the
            // marshal's cycle-breaking swap (`xchg` on x86-64, the
            // scratch on aarch64) is the cheaper route.
            let own_incoming = match &func.insts[vu] {
                Inst::ParamRef { idx: pi, .. } | Inst::ParamPart { idx: pi, .. } => incoming
                    .get(*pi as usize)
                    .copied()
                    .flatten()
                    .filter(|&(f, _)| f == fp)
                    .map(|(_, reg)| reg),
                _ => None,
            };
            if let Some(h) = hints[vu]
                && !(matches!(
                    &func.insts[vu],
                    Inst::ParamRef { idx: pi, .. } | Inst::ParamPart { idx: pi, .. }
                        if incoming.get(*pi as usize).copied().flatten()
                            == Some((fp, h))
                ) && !incoming
                    .iter()
                    .flatten()
                    .any(|&(f, reg)| f == fp && reg == r && Some(reg) != own_incoming))
            {
                continue;
            }
            // Never into a later parameter's still unread incoming register.
            if let Inst::ParamRef { idx: pi, .. } | Inst::ParamPart { idx: pi, .. } = func.insts[vu]
                && incoming[(pi as usize + 1).min(incoming.len())..].contains(&Some((fp, r)))
            {
                continue;
            }
            hints[vu] = Some(r);
        }
    }
}

/// Hint each `Inst::Call*`'s defined value to the ABI return register
/// so the post-call capture mov drops out when the result's interval
/// is call-clobber-free. Guarded by `!calls_after_def[idx]` -- a
/// caller-saved return register would be clobbered by any later call's
/// prologue or arg setup.
pub(super) fn populate_call_result_hints(
    func: &FunctionSsa,
    target: Target,
    calls_after_def: &[bool],
    hints: &mut [Option<u8>],
) {
    let (ret_int, ret_fp) = match target {
        Target::MacOSAarch64
        | Target::ElfAarch64(_)
        | Target::WindowsAarch64
        | Target::ElfX64(_)
        | Target::WindowsX64 => (0u8, 0u8),
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => return,
    };
    for (idx, inst) in func.insts.iter().enumerate() {
        if !matches!(
            inst,
            Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. }
        ) {
            continue;
        }
        if idx >= hints.len() || hints[idx].is_some() {
            continue;
        }
        if calls_after_def.get(idx).copied().unwrap_or(false) {
            continue;
        }
        match result_kind(inst) {
            ResultKind::Int => hints[idx] = Some(ret_int),
            ResultKind::Fp => hints[idx] = Some(ret_fp),
            ResultKind::Pred | ResultKind::None => {}
        }
    }
}

/// Populate coalescing hints for ABI-fixed registers so the linear
/// scan lands call arguments directly in their ABI register, captures
/// a call result in the return register, and keeps a Return-value in
/// the return register. The pick-reg path honors each hint only when
/// the register is free and live-across-call-compatible, so a missed
/// hint falls back to the default policy.
pub(super) fn populate_return_hints(
    func: &FunctionSsa,
    target: Target,
    fp_const: &[bool],
    hints: &mut [Option<u8>],
) {
    // Hint the value feeding `Terminator::Return` to the ABI return
    // register so the exit move drops out. Two cases are honored:
    //
    //   * Leaf functions (no call site, `is_call_site`, anywhere).
    //     Empirically safe -- no call can clobber the caller-saved
    //     return register.
    //   * A value defined in the return block after its last call.
    //     Even in a function with other calls the live range to this
    //     return crosses neither a call nor an edge into another block.
    //     Leave phis and parameters to edge and incoming ABI hints.
    let call = |inst: &Inst| is_call_site(inst, tls_addr_is_call(target, func));
    let has_call = func.insts.iter().any(call);
    let (ret_int, ret_fp) = match target {
        Target::MacOSAarch64
        | Target::ElfAarch64(_)
        | Target::WindowsAarch64
        | Target::ElfX64(_)
        | Target::WindowsX64 => (0u8, 0u8),
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => return,
    };

    fn try_set(hints: &mut [Option<u8>], id: ValueId, reg: u8) {
        let slot = id as usize;
        if slot < hints.len() && hints[slot].is_none() {
            hints[slot] = Some(reg);
        }
    }

    for block in &func.blocks {
        let Terminator::Return(Some(v)) = block.terminator else {
            continue;
        };
        if (v as usize) >= func.insts.len() {
            continue;
        }
        let (start, end) = (block.inst_range.start, block.inst_range.end);
        let hintable = |v: ValueId| {
            !has_call
                || (v >= start
                    && v < end
                    && !matches!(
                        func.insts[v as usize],
                        Inst::Phi { .. } | Inst::ParamRef { .. }
                    )
                    && !(v + 1..end).any(|pc| call(&func.insts[pc as usize])))
        };
        // A return in registers takes each part in its class's register.
        if let Inst::AggParts { parts, fp_mask, .. } = &func.insts[v as usize] {
            let regs = agg_part_regs(*fp_mask, parts.len(), agg_return_regs(target));
            for (&p, &(_, r)) in parts.iter().zip(&regs) {
                if hintable(p) {
                    try_set(hints, p, r);
                }
            }
            continue;
        }
        if !hintable(v) {
            continue;
        }
        let kind = if fp_const[v as usize] {
            ResultKind::Fp
        } else {
            result_kind(&func.insts[v as usize])
        };
        match kind {
            ResultKind::Int => try_set(hints, v, ret_int),
            ResultKind::Fp => try_set(hints, v, ret_fp),
            ResultKind::Pred | ResultKind::None => {}
        }
    }
}

/// How many floating-point arguments a call instruction passes, so the
/// caller can tell which of the FP argument registers its marshalling
/// reaches. Zero for anything that is not a call.
pub(super) fn fp_arg_count(inst: &Inst) -> usize {
    match inst {
        Inst::Call { call, .. } | Inst::CallIndirect { call, .. } | Inst::CallExt { call, .. } => {
            let CallOperands { fp_arg_mask, .. } = &**call;
            fp_arg_mask.count()
        }
        _ => 0,
    }
}

/// The parameter placements the prologue and every call site share.
pub(super) fn param_incoming_plan(
    func: &FunctionSsa,
    target: Target,
) -> Vec<crate::badc_codegen::ArgPlacement> {
    let abi = target.abi_row(func.conv).abi();
    emit_common::param_placements_common(func, abi)
}

/// The argument register `inst` reads at entry, as `(is_fp, reg)`: a
/// `ParamRef`'s parameter register or a `ParamPart`'s part register.
/// `None` for anything else, a stack-passed parameter included.
pub(crate) fn incoming_reg(
    plan: &[crate::badc_codegen::ArgPlacement],
    inst: &Inst,
) -> Option<(bool, u8)> {
    use crate::badc_codegen::ArgPlacement as P;
    match inst {
        Inst::ParamRef { idx, .. } => match plan.get(*idx as usize)? {
            P::IntReg(r) => Some((false, *r)),
            P::FpReg(r) => Some((true, *r)),
            _ => None,
        },
        Inst::ParamPart { idx, part, .. } => match plan.get(*idx as usize)? {
            P::StructRegs { regs, n, .. } if *part < *n => {
                let c = regs[*part as usize];
                Some((c.is_fp, c.reg))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The result register an `Inst::RetPart` reads, as `(is_fp, reg)`.
pub(crate) fn ret_part_reg(target: Target, inst: &Inst) -> Option<(bool, u8)> {
    let Inst::RetPart { slot, kind } = inst else {
        return None;
    };
    // A predicate result's p0 is placed by `sve_alloc`.
    if *kind == LoadKind::SvePredicate {
        return None;
    }
    let (ints, fps) = agg_return_regs(target);
    let fp = matches!(
        kind,
        LoadKind::F32
            | LoadKind::F64
            | LoadKind::V128
            | LoadKind::V256
            | LoadKind::V512
            | LoadKind::SveVector
    );
    let bank = if fp { fps } else { ints };
    bank.get(*slot as usize).map(|&r| (fp, r))
}

/// The registers a return in registers delivers its parts in: the integer
/// ones and the floating-point ones, each in part order.
pub(crate) fn agg_return_regs(target: Target) -> (&'static [u8], &'static [u8]) {
    if target.is_x86_64() {
        (&[X86_RAX, X86_RDX], &[0, 1])
    } else {
        (&[0, 1], &[0, 1, 2, 3])
    }
}

/// Per part of an `AggParts` of `n` parts, `(is_fp, reg)` over the
/// integer and floating-point return registers ([`agg_return_regs`]).
pub(crate) fn agg_part_regs(
    fp_mask: u64,
    n: usize,
    (ints, fps): (&[u8], &[u8]),
) -> Vec<(bool, u8)> {
    let (mut int_i, mut fp_i) = (0usize, 0usize);
    (0..n)
        .map(|k| {
            if fp_mask >> k & 1 != 0 {
                fp_i += 1;
                (true, fps[(fp_i - 1).min(fps.len() - 1)])
            } else {
                int_i += 1;
                (false, ints[(int_i - 1).min(ints.len() - 1)])
            }
        })
        .collect()
}

/// Per-value mask of physical registers the colorer must not assign,
/// to keep every value defined before a `Inst::ParamRef` off that
/// parameter's incoming argument register. A `ParamRef` reads its
/// incoming register, which stays live from function entry until the
/// `ParamRef` materializes, in value-id order; any earlier definition
/// placed in that register -- an earlier `ParamRef`, a constant, a load
/// -- overwrites it before the `ParamRef` reads it. The own-incoming-
/// register hint ([`populate_param_ref_hints`]) keeps a `ParamRef` in
/// place at full register pressure, but is rejected once the incoming
/// register falls beyond a truncated bank, and a constant defined between
/// two `ParamRef`s has no such hint at all. Forbid the placement: the
/// colorer then picks a free register or spills, and a spilled `ParamRef`
/// stores its incoming register straight to the slot, which never
/// clobbers. `value_is_fp[v]` names each value's bank; the mask is set
/// only for values in the incoming register's bank.
pub(super) fn compute_param_incoming_forbid(
    func: &FunctionSsa,
    target: Target,
    value_is_fp: &[bool],
) -> Vec<u64> {
    let mut forbid = alloc::vec![0u64; func.insts.len()];
    // Only protect parameters that are read: an unused `ParamRef` is not
    // materialized, so its incoming register need not survive.
    let used = operand_reads(func);
    // A `RetPart` reads its call's result register, which stays live from
    // the call to the part: a value defined between them stays off it.
    let tls_call = tls_addr_is_call(target, func);
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let Some((fp, reg)) = ret_part_reg(target, &func.insts[v as usize]) else {
                continue;
            };
            if used[v as usize] == 0 {
                continue;
            }
            for u in (block.inst_range.start..v).rev() {
                let inst = &func.insts[u as usize];
                if is_call_site(inst, tls_call) {
                    break;
                }
                if produces_value(inst) && value_is_fp[u as usize] == fp {
                    forbid[u as usize] |= 1u64 << reg;
                }
            }
        }
    }
    if func.is_variadic {
        return forbid;
    }
    let plan = param_incoming_plan(func, target);
    // (value id, is_fp, incoming register) for each used `ParamRef` /
    // `ParamPart`, in value-id (materialization) order.
    let mut params: Vec<(usize, bool, u8)> = Vec::new();
    for (vid, inst) in func.insts.iter().enumerate() {
        if used[vid] == 0 {
            continue;
        }
        if let Some((is_fp, r)) = incoming_reg(&plan, inst) {
            params.push((vid, is_fp, r));
        }
    }
    for &(vid, fp, reg) in &params {
        for v in 0..vid {
            if produces_value(&func.insts[v]) && value_is_fp[v] == fp {
                forbid[v] |= 1u64 << reg;
            }
        }
    }
    forbid
}

/// Keep each `CallIndirect` target off the registers the same call
/// marshals its arguments into: the emit would otherwise move the
/// target aside before the argument setup. The registers mirror the
/// per-arch emit's blocked set -- the integer registers the callee's
/// convention fills with another value, the aarch64 indirect-result slot,
/// and `al` for a System V variadic call, whose XMM count the marshal
/// writes just before the branch.
pub(super) fn compute_call_target_forbid(func: &FunctionSsa, target: Target) -> Vec<u64> {
    use crate::badc_codegen::{plan_call_args_aggs, plan_mirrored_call};
    let mut forbid = alloc::vec![0u64; func.insts.len()];
    for inst in &func.insts {
        let Inst::CallIndirect { target: t, call } = inst else {
            continue;
        };
        let CallOperands {
            arg_aggs,
            arg_widths,
            args,
            callee_conv,
            callee_variadic,
            fixed_args,
            fp_arg_mask,
            ..
        } = &**call;
        let abi = target.abi_for(*callee_conv);
        if (*t as usize) >= forbid.len() {
            continue;
        }
        let aggs = emit_common::build_call_aggs(func, args, arg_aggs, abi);
        let plan = if target.is_x86_64() && *callee_variadic && abi.position_indexed_args {
            plan_mirrored_call(args.len(), fp_arg_mask, abi, &aggs)
        } else if target.is_aarch64() {
            let named =
                crate::badc_codegen::named_args(abi, *callee_variadic, *fixed_args, args.len());
            plan_call_args_aggs(
                args.len(),
                named,
                fp_arg_mask,
                abi,
                &aggs,
                false,
                *arg_widths,
            )
        } else {
            plan_call_args_aggs(
                args.len(),
                args.len(),
                fp_arg_mask,
                abi,
                &aggs,
                false,
                crate::badc_codegen::ir::ArgWidths::default(),
            )
        };
        let mut mask = 0u64;
        for r in plan.int_regs_besides(args, *t) {
            mask |= 1u64 << r;
        }
        // A required tail jump must survive the entire argument marshal,
        // including both scratches used for a by-stack struct. Keep its
        // target out of the argument bank so the jump register can be
        // loaded after all moves, even if every argument register is live.
        if call.must_tail {
            for &r in abi.int_arg_regs {
                mask |= 1u64 << r;
            }
        }
        if target.is_aarch64() {
            // The indirect-result slot: the emit never calls through it.
            mask |= 1u64 << 8;
        } else if *callee_variadic && abi.sysv_host_variadic() {
            // The marshal sets `al` to the XMM count just before the branch.
            mask |= 1u64 << X86_RAX;
        }
        forbid[*t as usize] |= mask;
    }
    forbid
}

pub(super) fn populate_param_ref_hints(
    func: &FunctionSsa,
    target: Target,
    hints: &mut [Option<u8>],
) {
    // Hint each `Inst::ParamRef(i)` to its incoming integer-argument
    // register. The per-arch emit reads the argument register
    // directly (`movsxd dst, int_arg_regs[i]`); when the allocator
    // parks a later ParamRef's destination on an earlier ParamRef's
    // arg-register, the in-place sign-extend clobbers the source the
    // later ParamRef still needs to read. Hinting each ParamRef's
    // destination to its matching arg register collapses the read +
    // write into a single self-update and removes the hazard.
    //
    // Variadic callees skip this pass: the va_start / va_arg
    // intrinsics read `&last` (a `LocalAddr` of the named final
    // parameter) and walk forward by 16-byte c5 cdecl strides; the
    // parameter slot the hint would move the ParamRef toward isn't
    // the slot va_start expects to read from.
    if func.is_variadic {
        return;
    }
    // The cross-clobber hazard is register-pressure driven, not a
    // function of the parameter count: whenever the allocator runs out
    // of non-arg-register candidates it can park an earlier ParamRef's
    // destination on a later ParamRef's incoming arg register, and the
    // later ParamRef's in-place read then sources a clobbered register.
    // Hinting every integer ParamRef to its own incoming register homes
    // each parameter in place, so the materialization is a self-update
    // and no ParamRef can land on another's source. The incoming arg
    // registers are caller-saved and free at entry, so the hint is
    // honored whenever the parameter is not forced elsewhere (live
    // across a call, or competing for the same register).
    let plan = param_incoming_plan(func, target);
    for (idx, inst) in func.insts.iter().enumerate() {
        if let Some((_, r)) = incoming_reg(&plan, inst)
            && idx < hints.len()
            && hints[idx].is_none()
        {
            hints[idx] = Some(r);
        }
    }
}

/// Hint each `Inst::RetPart` to the result register it reads, so the part
/// stays where the call left it.
pub(super) fn populate_ret_part_hints(
    func: &FunctionSsa,
    target: Target,
    hints: &mut [Option<u8>],
) {
    for (idx, inst) in func.insts.iter().enumerate() {
        if let Some((_, r)) = ret_part_reg(target, inst)
            && idx < hints.len()
            && hints[idx].is_none()
        {
            hints[idx] = Some(r);
        }
    }
}

/// Propagate a single register hint across each `Inst::Phi`'s
/// result and every incoming source so the allocator prefers the
/// same physical register for the whole group. When the placement
/// succeeds, the per-arch predecessor-exit move from incoming to
/// phi result drops to a self-move that `schedule_int_reg_moves`
/// drops outright, eliminating the move.
///
/// The pass is a fixpoint over the phis: a phi whose incoming is
/// itself a phi inherits through the chain. Visiting a phi picks the
/// first existing hint within its group and assigns it to every
/// still-unhinted member.
///
/// A hint is written once, so a phi whose group members all kept their
/// hint since its last visit cannot change anything. Only the phis a
/// write reached are therefore revisited, ordered by instruction index
/// within a sweep and deferred to the next sweep once the sweep has
/// passed them -- the visit order a rescan of every phi per sweep
/// produces, without its cost on a long propagation chain. The order
/// decides which hint a group keeps when two reach it.
///
/// The allocator's hint policy is advisory; an unsuitable hint
/// (register live elsewhere at the pick site) falls through to the
/// default policy without compromising correctness.
///
/// Returns the number of phi visits, which is the cost measure that
/// separates the worklist from the rescan.
pub(super) fn populate_phi_hints(func: &FunctionSsa, hints: &mut [Option<u8>]) -> usize {
    let phis: Vec<usize> = func
        .insts
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Inst::Phi { .. }))
        .map(|(v, _)| v)
        .collect();
    if phis.is_empty() {
        return 0;
    }
    let n = func.insts.len();
    let lim = hints.len().min(n);
    let operand = move |src: &ValueId| *src != NO_VALUE && (*src as usize) < lim;
    // Phis a write to a given value can unblock, CSR by value: the phis
    // naming it as an incoming, plus the value's own phi.
    let mut watch_off = vec![0u32; n + 1];
    for &v in &phis {
        let Inst::Phi { incoming, .. } = &func.insts[v] else {
            continue;
        };
        watch_off[v + 1] += 1;
        for (_, src) in incoming.iter().filter(|(_, s)| operand(s)) {
            watch_off[*src as usize + 1] += 1;
        }
    }
    for i in 0..n {
        watch_off[i + 1] += watch_off[i];
    }
    let mut cursor = watch_off[..n].to_vec();
    let mut watchers = vec![0u32; watch_off[n] as usize];
    for (rank, &v) in phis.iter().enumerate() {
        let Inst::Phi { incoming, .. } = &func.insts[v] else {
            continue;
        };
        let mut put = |slot: usize| {
            watchers[cursor[slot] as usize] = rank as u32;
            cursor[slot] += 1;
        };
        put(v);
        for (_, src) in incoming.iter().filter(|(_, s)| operand(s)) {
            put(*src as usize);
        }
    }
    // Two rank-ordered queues: the sweep in progress and the next one.
    // A phi ahead of the cursor rejoins the current sweep, one already
    // passed waits for the next.
    let mut cur: BinaryHeap<Reverse<u32>> = (0..phis.len() as u32).map(Reverse).collect();
    let mut next: BinaryHeap<Reverse<u32>> = BinaryHeap::new();
    let mut queued = vec![true; phis.len()];
    let mut queued_next = vec![false; phis.len()];
    let mut visits = 0usize;
    loop {
        while let Some(Reverse(rank)) = cur.pop() {
            visits += 1;
            queued[rank as usize] = false;
            let v = phis[rank as usize];
            let Inst::Phi { incoming, .. } = &func.insts[v] else {
                continue;
            };
            let group_hint = hints[v].or_else(|| {
                incoming
                    .iter()
                    .filter(|(_, s)| operand(s))
                    .find_map(|(_, src)| hints[*src as usize])
            });
            let Some(r) = group_hint else { continue };
            let mut wake = |slot: usize,
                            cur: &mut BinaryHeap<Reverse<u32>>,
                            next: &mut BinaryHeap<Reverse<u32>>| {
                for &w in &watchers[watch_off[slot] as usize..watch_off[slot + 1] as usize] {
                    if w > rank {
                        if !queued[w as usize] {
                            queued[w as usize] = true;
                            cur.push(Reverse(w));
                        }
                    } else if !queued_next[w as usize] {
                        queued_next[w as usize] = true;
                        next.push(Reverse(w));
                    }
                }
            };
            if hints[v].is_none() {
                hints[v] = Some(r);
                wake(v, &mut cur, &mut next);
            }
            for (_, src) in incoming.iter().filter(|(_, s)| operand(s)) {
                if hints[*src as usize].is_none() {
                    hints[*src as usize] = Some(r);
                    wake(*src as usize, &mut cur, &mut next);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        core::mem::swap(&mut cur, &mut next);
        core::mem::swap(&mut queued, &mut queued_next);
    }
    visits
}

/// Rescan every phi per sweep until no hint changes. Same relation as
/// [`populate_phi_hints`], including the visit order that decides which
/// hint a group keeps; this is the reference the tests below hold the
/// worklist to. Returns its phi visits on the same measure.
#[cfg(test)]
pub(super) fn populate_phi_hints_by_rescan(func: &FunctionSsa, hints: &mut [Option<u8>]) -> usize {
    let phis: Vec<usize> = func
        .insts
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, Inst::Phi { .. }))
        .map(|(v, _)| v)
        .collect();
    let mut visits = 0usize;
    loop {
        let mut changed = false;
        for &v in &phis {
            visits += 1;
            let Inst::Phi { incoming, .. } = &func.insts[v] else {
                continue;
            };
            let mut group_hint = hints[v];
            if group_hint.is_none() {
                for (_, src) in incoming {
                    if *src == NO_VALUE || (*src as usize) >= hints.len() {
                        continue;
                    }
                    if let Some(r) = hints[*src as usize] {
                        group_hint = Some(r);
                        break;
                    }
                }
            }
            let Some(r) = group_hint else { continue };
            if hints[v].is_none() {
                hints[v] = Some(r);
                changed = true;
            }
            for (_, src) in incoming {
                if *src == NO_VALUE || (*src as usize) >= hints.len() {
                    continue;
                }
                if hints[*src as usize].is_none() {
                    hints[*src as usize] = Some(r);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    visits
}
