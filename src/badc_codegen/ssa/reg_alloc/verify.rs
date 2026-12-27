//! Check the assigned places and saves against interference and call constraints.

use super::*;
use crate::badc_codegen::ssa::{emit_common, liveness, thread_state};

/// What [`check_allocation`] reads of the saves: whether two values share
/// a register, and the saves around each call.
type SavesRead<'a> = (
    &'a dyn Fn(ValueId, ValueId) -> bool,
    &'a [(ValueId, Vec<CallSave>)],
);

/// [`check_allocation`] of every allocation in a debug build, and in a
/// `codegen_test` build of those `BADC_VERIFY_ALLOC` or the thread asks
/// for.
pub(super) fn verify_allocation(
    func: &FunctionSsa,
    places: &[Place],
    (target, banks): (Target, &RegBanks),
    liveness: &liveness::Liveness,
    fp_const: &[bool],
    use_counts: &[u32],
    saves: SavesRead<'_>,
) {
    if cfg!(debug_assertions)
        || thread_state::settings().check_allocations
        || std::env::var_os("BADC_VERIFY_ALLOC").is_some()
    {
        check_allocation(
            func,
            places,
            (target, banks),
            liveness,
            fp_const,
            use_counts,
            saves,
        );
    }
}

/// Check the register-allocation correctness invariants against the
/// CFG liveness. Prints each violating value, the invariant it broke,
/// and the function's entry pc, then stops the compile naming the
/// first, as the SSA checks do. It is intentionally O(n^2) within a
/// physical location -- correctness, not speed, is the goal here.
///
/// Invariants checked:
///
/// * Distinct location: two values that interfere (overlapping live
///   ranges) must not share a physical location (register or spill slot).
/// * Cross-call discipline: a value whose live range spans a call must
///   be callee-saved or spilled, never caller-saved (the call clobbers
///   the caller bank).
/// * Register class: a value's place must match its register class (FP
///   value in an FP register, integer value in an integer register or
///   slot).
/// * FP phi class: a phi's register class must match every operand's,
///   apart from the float constant the phi lowering re-materializes.
/// * Block coverage: no instruction or terminator inside a block reads a
///   value covered by no block's `inst_range`.
/// * Asm outputs: an `AsmOut` follows its statement in its block.
/// * Scratch pair: on x86-64, no value a call, an inline-asm statement or
///   a jump through a register reads, and none living across the statement
///   or out of that block, holds a register of [`X86_SCRATCH_PAIR`]: those
///   lowerings take the pair unasked.
///
/// The placement invariants are checked over the covered values only --
/// the tape the emit walks. `prune_unreachable` leaves a deleted block's
/// instructions in `insts` as inert immediates; nothing emits them, so
/// their place names no register any code writes. The coverage check is
/// what establishes that per function rather than assuming it.
/// Two values `shares` names may hold one register while both are live: one
/// lies in a loop the other's register is saved around. A register a call
/// saves around itself (`call_saves`) holds a value across it.
pub(super) fn check_allocation(
    func: &FunctionSsa,
    places: &[Place],
    (target, banks): (Target, &RegBanks),
    liveness: &liveness::Liveness,
    fp_const: &[bool],
    use_counts: &[u32],
    (shares, call_saves): SavesRead<'_>,
) {
    let first = core::cell::RefCell::new(None::<alloc::string::String>);
    let report = |msg: alloc::string::String| {
        eprintln!(
            "VERIFY-VIOLATION fn={} ent_pc={}: {msg}",
            func.name, func.ent_pc
        );
        first.borrow_mut().get_or_insert(msg);
    };
    let covered = |v: usize| liveness.in_cfg(v as ValueId);
    // An instruction the emit skips writes no register.
    let skipped =
        |v: usize| emit_common::is_dead_pure_counts(func, &func.insts[v], v as ValueId, use_counts);

    // Block coverage: a value no block's `inst_range` covers must have no
    // reader inside one.
    for (b, blk) in func.blocks.iter().enumerate() {
        let read = |user: &str, v: ValueId| {
            if v != NO_VALUE && (v as usize) < func.insts.len() && !covered(v as usize) {
                report(alloc::format!(
                    "block coverage: {user} reads v{v}, which no block's inst_range covers"
                ));
            }
        };
        for idx in blk.inst_range.clone() {
            for_each_operand(&func.insts[idx as usize], |op| {
                read(&alloc::format!("v{idx}"), op)
            });
        }
        let term = alloc::format!("b{b}'s terminator");
        blk.terminator.for_each_operand(|v| read(&term, v));
    }

    // Register class: a value's place must match its register file. A value
    // the emit does not issue -- a constant its readers take as an immediate
    // -- leaves its place unread, and the coloring sets it no class.
    let emitted = operands_read(func, use_counts);
    for (v, inst) in func.insts.iter().enumerate() {
        if !covered(v) || !produces_value(inst) || !emitted[v] {
            continue;
        }
        let is_fp = produces_fp_result(inst) || fp_const[v];
        match places.get(v).copied().unwrap_or(Place::None) {
            Place::FpReg(_) if !is_fp => report(alloc::format!(
                "class: integer v{v} placed in an fp register"
            )),
            Place::IntReg(_) if is_fp => report(alloc::format!(
                "class: fp v{v} placed in an integer register"
            )),
            _ => {}
        }
    }

    // FP phi class: a phi's register class must match every operand's.
    // An FP phi is permitted (its root and operands all live in the FP
    // file), but a phi must never merge an FP value with an integer one
    // -- the predecessor-exit move that lowers the phi copies within one
    // register file, so a class-crossing operand would emit a bit-
    // reinterpreting move into the wrong file.
    for (v, inst) in func.insts.iter().enumerate() {
        let Inst::Phi { incoming, kind } = inst else {
            continue;
        };
        if !covered(v) {
            continue;
        }
        let phi_fp = produces_fp_result(inst);
        for &(_, src) in incoming {
            if (src as usize) >= func.insts.len() {
                continue;
            }
            // `result_kind` classes every `Imm` in the integer file, so a
            // float constant reaches an FP phi integer-classed;
            // `emit_phi_predecessor_moves` re-materializes it into the FP
            // destination rather than copying within a file. An
            // indeterminate income takes no move.
            if emit_common::phi_income_reads_no_place(func, *kind, src) {
                continue;
            }
            let op_fp = produces_fp_result(&func.insts[src as usize]);
            if op_fp != phi_fp {
                report(alloc::format!(
                    "phi class: phi v{v} (fp={phi_fp}) merges operand v{src} (fp={op_fp}) of a different register class"
                ));
            }
        }
    }

    // Cross-call discipline and distinct location, from the values live
    // just after each call and each definition: a caller-saved register
    // does not survive a call, and a value's place holds no other value
    // live where it is written. One sweep, so the check costs what the
    // interference graph does and not the square of a place's values.
    let key = |p: Place| -> Option<(u8, u32)> {
        match p {
            Place::IntReg(r) => Some((0, r as u32)),
            Place::FpReg(r) => Some((1, r as u32)),
            Place::Spill(s) => Some((2, s)),
            Place::None => None,
        }
    };
    let key_of = |v: ValueId| key(places.get(v as usize).copied().unwrap_or(Place::None));
    let mut shared: Vec<(ValueId, ValueId)> = Vec::new();
    // Scratch pair: the x86-64 lowering of a call, of an inline-asm
    // statement and of a jump through a register takes the pair without
    // asking who holds it, so no value such a site reads, and none living
    // across an asm statement or out of such a block, holds it.
    let in_pair = |v: ValueId| match places.get(v as usize) {
        Some(&Place::IntReg(r)) if target.is_x86_64() && covered(v as usize) => {
            X86_SCRATCH_PAIR.contains(&r).then_some(r)
        }
        _ => None,
    };
    let pair_free = |v: ValueId, held: &str| {
        if let Some(r) = in_pair(v) {
            report(alloc::format!(
                "scratch: v{v} holds r{r} of the scratch pair, {held}"
            ));
        }
    };
    let tls = tls_addr_is_call(target, func);
    liveness.for_each_point(func, |at, live| {
        let inst = &func.insts[at as usize];
        let asm = matches!(inst, Inst::InlineAsm { .. });
        if asm || is_call_site(inst, tls) {
            let held = alloc::format!("which the lowering of v{at} takes: it reads the value");
            for_each_operand(inst, |op| {
                pair_free(op, &held);
                if let Some(parts @ Inst::AggParts { .. }) = func.insts.get(op as usize) {
                    for_each_operand(parts, |p| pair_free(p, &held));
                }
            });
        }
        if asm {
            let held = alloc::format!("which the asm statement v{at} takes: it lives across it");
            live.for_each(|w| {
                if w != at {
                    pair_free(w, &held);
                }
            });
        }
        if matches!(inst, Inst::AsmOut { .. }) {
            pair_free(at, "which its asm statement takes");
        }
        if inst.call_conv().is_some() {
            let (gpr, fpr) = call_clobbers(inst, target, target, FixedRegs::NONE);
            // A register the call saves and restores around itself.
            let kept = (call_saves.iter())
                .find(|(site, _)| *site == at)
                .map_or(&[][..], |(_, s)| s.as_slice());
            let kept = |r: u8, fp: bool| kept.iter().any(|s| s.reg == r && s.is_fp == fp);
            live.for_each(|v| {
                if v == at || !covered(v as usize) {
                    return;
                }
                match places.get(v as usize).copied().unwrap_or(Place::None) {
                    Place::IntReg(r) if kept(r, false) => {}
                    Place::FpReg(r) if kept(r, true) => {}
                    Place::IntReg(r) if banks.caller_gprs.contains(&r) || gpr & (1 << r) != 0 => {
                        report(alloc::format!(
                            "cross-call: v{v} in int reg {r}, which the call at v{at} may \
                             change, is live across it"
                        ))
                    }
                    Place::FpReg(r) if banks.caller_fprs.contains(&r) || fpr & (1 << r) != 0 => {
                        report(alloc::format!(
                            "cross-call: v{v} in fp reg {r}, which the call at v{at} may \
                             change, is live across it"
                        ))
                    }
                    _ => {}
                }
            });
        }
        let Some(k) = key_of(at) else {
            return;
        };
        live.for_each(|w| {
            let pair = (at.min(w), at.max(w));
            if w == at
                || !covered(w as usize)
                || key_of(w) != Some(k)
                || (k.0 < 2 && shares(pair.0, pair.1))
                || shared.contains(&pair)
            {
                return;
            }
            shared.push(pair);
            report(alloc::format!(
                "interference: v{} and v{} share place {k:?} yet interfere",
                pair.0,
                pair.1
            ));
        });
    });

    for (b, blk) in func.blocks.iter().enumerate() {
        if matches!(
            blk.terminator,
            Terminator::JumpTable { .. } | Terminator::GotoIndirect { .. }
        ) {
            let held = alloc::format!("which b{b}'s jump through a register takes");
            (liveness.block_liveness())
                .for_each_live_out(b as crate::badc_codegen::ir::BlockId, |v| {
                    pair_free(v, &held)
                });
            blk.terminator.for_each_operand(|v| pair_free(v, &held));
        }
    }

    // Parameter shuffle clobber: the entry placement moves each
    // parameter from its distinct incoming argument register to its home.
    // When the homes of the reads opening the entry block
    // (`emit_common::entry_read_run`) are distinct the emit runs them as a
    // parallel copy that reads every source before any write, so a home
    // equal to another parameter's incoming register is harmless. Every
    // other read -- all of them when two of those homes coincide -- is
    // placed at its position, and then any value defined before it -- an
    // earlier parameter, a constant -- whose register is its incoming
    // register overwrites it before it is read. This models that exact
    // condition (the witnesses are the four-parameter
    // `param_incoming_reg_clobber.c` shape, the constant of
    // `param_incoming_reg_constant_clobber.c` and the parts of
    // `struct_multi_byval.c`).
    if !func.is_variadic {
        let mut used = alloc::vec![false; func.insts.len()];
        for (v, inst) in func.insts.iter().enumerate() {
            if !covered(v) {
                continue;
            }
            for_each_operand(inst, |op| {
                if (op as usize) < used.len() {
                    used[op as usize] = true;
                }
            });
        }
        for block in &func.blocks {
            block.terminator.for_each_operand(|op| {
                if (op as usize) < used.len() {
                    used[op as usize] = true;
                }
            });
        }
        let plan = param_incoming_plan(func, target);
        // (value index, home, incoming register) for each used integer
        // `ParamRef` / `ParamPart` placed in a register or spill slot.
        let mut params: Vec<(usize, Place, u8)> = Vec::new();
        for (vid, inst) in func.insts.iter().enumerate() {
            // An unread read emits nothing.
            if !used[vid] || !covered(vid) || use_counts.get(vid) == Some(&0) {
                continue;
            }
            let Some((false, incoming)) = incoming_reg(&plan, inst) else {
                continue;
            };
            let home = places.get(vid).copied().unwrap_or(Place::None);
            if matches!(home, Place::IntReg(_) | Place::Spill(_)) {
                params.push((vid, home, incoming));
            }
        }
        let run = emit_common::entry_read_run(func, use_counts);
        let batch: Vec<Place> = params
            .iter()
            .filter(|p| run.contains(&p.0))
            .map(|p| p.1)
            .collect();
        let batched = (0..batch.len())
            .all(|a| ((a + 1)..batch.len()).all(|b| key(batch[a]) != key(batch[b])));
        for &(vid, _, incoming) in &params {
            if batched && run.contains(&vid) {
                continue;
            }
            let writes = |v: &usize| covered(*v) && produces_value(&func.insts[*v]) && !skipped(*v);
            for v in (0..vid).filter(writes) {
                let home = places.get(v).copied().unwrap_or(Place::None);
                if matches!(home, Place::IntReg(r) if r == incoming) {
                    report(alloc::format!(
                        "param-shuffle-clobber: v{} home {:?} is the incoming register \
                         of later ParamRef v{}; per-inst placement clobbers it",
                        v,
                        home,
                        vid
                    ));
                }
            }
        }
    }

    // Result-register read: a `RetPart` follows a call in its block, and
    // nothing between them sits in or implicitly writes its register.
    let tls_call = tls_addr_is_call(target, func);
    for block in &func.blocks {
        for v in block.inst_range.clone() {
            let Some((fp, reg)) = ret_part_reg(target, &func.insts[v as usize]) else {
                continue;
            };
            // A part that nothing reads is not taken from its register.
            let taken = use_counts.get(v as usize).is_some_and(|&n| n > 0);
            let mut after_call = false;
            for u in (block.inst_range.start..v).rev() {
                let inst = &func.insts[u as usize];
                if is_call_site(inst, tls_call) {
                    after_call = true;
                    break;
                }
                let held = match places.get(u as usize).copied().unwrap_or(Place::None) {
                    Place::IntReg(r) => !fp && r == reg,
                    Place::FpReg(r) => fp && r == reg,
                    _ => false,
                };
                let implicit =
                    target.is_x86_64() && !fp && x86_implicit_writes(inst) >> reg & 1 != 0;
                if taken && ((held && produces_value(inst)) || implicit) && !skipped(u as usize) {
                    report(alloc::format!(
                        "ret-part-clobber: v{u} writes the result register RetPart v{v} reads"
                    ));
                }
            }
            if !after_call {
                report(alloc::format!(
                    "ret-part: v{v} follows no call in its block"
                ));
            }
        }
    }
    for (site, saves) in call_saves {
        let held = match places.get(*site as usize) {
            Some(&Place::IntReg(r)) => Some((false, r)),
            Some(&Place::FpReg(r)) => Some((true, r)),
            _ => None,
        };
        if saves.iter().any(|s| Some((s.is_fp, s.reg)) == held) {
            report(alloc::format!(
                "call-save-result: call v{site} restores the register its result is placed in"
            ));
        }
    }
    let reads = ret_part_reads(func, target);
    for (site, saves) in call_saves {
        let Some(&(gpr, fpr)) = reads.get(site) else {
            continue;
        };
        for s in saves {
            if (if s.is_fp { fpr } else { gpr }) >> s.reg & 1 != 0 {
                report(alloc::format!(
                    "ret-part-restore: call v{site} restores the result register its RetPart reads"
                ));
            }
        }
    }

    for block in &func.blocks {
        for v in block.inst_range.clone() {
            if !matches!(func.insts[v as usize], Inst::AsmOut { .. }) {
                continue;
            }
            let at = (block.inst_range.start..v)
                .rev()
                .find(|&u| !matches!(func.insts[u as usize], Inst::AsmOut { .. }));
            if !at.is_some_and(|u| matches!(func.insts[u as usize], Inst::InlineAsm { .. })) {
                report(alloc::format!(
                    "asm-out: v{v} follows no inline asm statement in its block"
                ));
            }
        }
    }
    if let Some(msg) = first.into_inner() {
        #[cfg(feature = "codegen_test")]
        super::super::dump::dump_refused(func, places);
        panic!("ICE: allocation check: `{}`: {msg}", func.name);
    }
}
