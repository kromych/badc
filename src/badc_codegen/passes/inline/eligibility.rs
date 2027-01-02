//! Eligibility, cost, and parameter analysis for an inline candidate.

use super::*;

/// `inst.is_inline_candidate(cap)`-style predicate. See module docs.
pub(super) fn is_inline_candidate(
    func: &FunctionSsa,
    cap: u32,
    abi: Abi,
    reason_out: Option<&mut alloc::string::String>,
) -> bool {
    candidacy(func, cap, abi, reason_out, false)
}

/// The gates [`candidacy`] applies to `func`'s declaration and shape: its
/// attributes, the aggregates and the returns the splice has to reproduce,
/// and its size against `cap`. The first gate that refuses says why and
/// gives `None`; else the host-ABI aggregates the splice reproduces.
fn shape_admits(
    func: &FunctionSsa,
    cap: u32,
    abi: Abi,
    into_itself: bool,
    say: &mut dyn FnMut(core::fmt::Arguments),
) -> Option<BTreeSet<u32>> {
    // `noinline` keeps a body out of line, which the GNU C documentation of
    // `__builtin_return_address` relies on. Checked before every other gate
    // so the request holds whatever the body's shape.
    if func.is_noinline {
        say(format_args!("noinline"));
        return None;
    }
    // A variadic callee names its argument tail only through the
    // `va_start` family (C99 7.15): the intrinsics walk the callee's own
    // incoming-argument area, which the splice does not reproduce. A body
    // that runs none of them reads only its named parameters, which
    // resolve to the call's arguments exactly as a fixed prototype's do.
    // The surplus arguments are evaluated by the caller either way, so
    // dropping the call keeps their side effects.
    if func.is_variadic && reads_variadic_tail(func) {
        say(format_args!("variadic body reads its argument tail"));
        return None;
    }
    // A naked function's body is raw asm implementing its own calling
    // convention -- prologue, stack management, and the return / control
    // transfer (a `ret` or a stack-switching `jmp`). Splicing that asm into
    // a caller discards the contract: the inlined `ret` transfers control
    // away from the caller and the stack manipulation corrupts the caller's
    // frame. A naked function is never an inline candidate.
    if func.is_naked {
        say(format_args!("naked function"));
        return None;
    }
    // A required tail call would no longer end the function it moves into.
    if func
        .insts
        .iter()
        .any(|i| i.call_operands().is_some_and(|c| c.must_tail))
    {
        say(format_args!("required tail call"));
        return None;
    }
    // TODO: SVE values across the splice: the call's result is a `RetPart`
    // of z0 or p0, and a parameter passed by reference is a copy's address.
    if func.sve_pcs.is_some() {
        say(format_args!("SVE procedure call standard"));
        return None;
    }
    // A weak definition is replaceable: the linker binds every reference to
    // a strong definition of the same name when one exists in another
    // object, so the body visible here need not be the one that runs.
    // Splicing it in would commit the caller to this unit's copy.
    if func.is_weak {
        say(format_args!("weak definition"));
        return None;
    }
    // A self-recursive callee stays out of line: splicing it does not
    // remove the recursion -- the recursive calls come along -- so
    // inlining only unrolls the call tree one level per candidacy-fixpoint
    // round, unbounded code growth for no call elimination.
    if !into_itself
        && func
            .insts
            .iter()
            .any(|i| matches!(i, Inst::Call { target_pc, .. } if *target_pc == func.ent_pc))
    {
        say(format_args!("self-recursive"));
        return None;
    }
    // A body calling a returns-twice function (setjmp family / vfork)
    // stays out of line: splicing it would silently drop the caller's
    // no-slot-share discipline (`FunctionSsa::has_returns_twice_call`).
    if func.has_returns_twice_call {
        say(format_args!("calls a returns-twice function"));
        return None;
    }
    // Host-ABI aggregates the splice itself has to reproduce: the callee's
    // by-value parameters, whose frame copy the prefix re-emits from the
    // caller's argument, and its return, which the splice delivers into the
    // caller's return slot. `agg_descs` also holds the layouts a nested
    // call's `arg_aggs` names; those are marshalled by the per-arch call
    // plan exactly as they would be out of line, so their class is not
    // this pass's concern.
    let spliced_aggs: BTreeSet<u32> = func
        .param_aggs
        .iter()
        .flatten()
        .copied()
        .chain(func.ret_agg)
        .collect();
    // A by-value parameter arrives as a single argument value whatever its
    // ABI class: the SSA `Inst::Call` carries one arg per struct parameter,
    // the address of the caller's object, and the marshalling into
    // registers or the outgoing-args area happens below this tier. The
    // splice drops the call and copies the descriptor's bytes from that
    // address into the relocated parameter cell the body's
    // `LocalAddr(slot)` reads, which is what the prologue does out of line
    // for every class. So the parameter side gates on nothing but the
    // descriptor being present.
    for &i in func.param_aggs.iter().flatten() {
        if func.agg_descs.get(i as usize).is_none() {
            say(format_args!("aggregate descriptor {i} out of range"));
            return None;
        }
    }
    // A by-value aggregate parameter's cell is filled by the prologue from
    // the incoming argument. The splice reproduces that copy into the
    // relocated cell, which needs the cell to sit inside the callee's own
    // local range the splice relocates.
    for (i, _) in func
        .param_aggs
        .iter()
        .enumerate()
        .filter(|(_, a)| a.is_some())
    {
        let s = func.param_local_slots.get(i).copied().unwrap_or(0);
        if s != 0 && !(s < 0 && -s <= func.locals) {
            say(format_args!(
                "by-value aggregate parameter cell outside the relocatable frame"
            ));
            return None;
        }
    }
    // A return is delivered in the return registers of its class --
    // integer, SSE or vector, loaded by the epilogue from the returned
    // address and stored by the call site into its return slot -- or
    // through the caller-supplied indirect-result pointer. Every class
    // names the caller's return slot, which the splice writes directly:
    // by redirecting the callee's result slot to it (flat path) or by the
    // postfix per-field copy (reloc path). Only a descriptor the ABI
    // classes as neither is out.
    if let Some(i) = func.ret_agg {
        let Some(d) = func.agg_descs.get(i as usize) else {
            say(format_args!("aggregate descriptor {i} out of range"));
            return None;
        };
        let class = classify_aggregate(d, abi, true);
        let reproducible = matches!(class, AggClass::ReturnIndirect)
            || matches!(class, AggClass::Regs(ref regs) if !regs.is_empty());
        if !reproducible {
            say(format_args!(
                "aggregate return neither in registers nor indirect"
            ));
            return None;
        }
    }
    // A static initializer holding one of the callee's label addresses
    // names a single code location, so that label's block has to stay in
    // the out-of-line body the data slot relocates against.
    if !func.label_data_relocs.is_empty() {
        say(format_args!("label address in static data"));
        return None;
    }
    // A single `Return` block rewrites to `Jmp(postfix)`; multiple route
    // through a synthetic join block whose phi merges the per-return
    // values into the call result. Both need the multi-block splice
    // (`splice_sites`); the flat aggregate splice handles one
    // Return only. `JumpTable` and `AsmGoto` ride the same path: each
    // names its successors in a `jump_tables` row, which the splice
    // clones with the callee's block ids shifted into the caller and the
    // row index shifted past the caller's own rows, and a `JumpTable`'s
    // index operand remaps like any other. `GotoIndirect` stays out of
    // line: its successor set is the `BlockAddr` computed-goto list,
    // which is not remapped here.
    let mut return_blocks = 0usize;
    for blk in &func.blocks {
        match blk.terminator {
            Terminator::Return(_) => return_blocks += 1,
            Terminator::TailExt(_) => {
                say(format_args!("TailExt terminator"));
                return None;
            }
            Terminator::GotoIndirect { .. } => {
                say(format_args!("GotoIndirect terminator"));
                return None;
            }
            Terminator::JumpTable { .. } | Terminator::AsmGoto { .. } => {}
            // A block sealed after a `_Noreturn` call is not a return:
            // control never reaches its end, so the splice needs no
            // postfix merge for it. The multi-block splice preserves it
            // as-is (it has no successor and no block-id operands).
            Terminator::Unreachable => {}
            Terminator::Jmp(_)
            | Terminator::Bz { .. }
            | Terminator::Bnz { .. }
            | Terminator::Invoke { .. } => {}
        }
    }
    // A call to a function that never returns ends the path it is on.
    // That path is predicted cold and the call is kept: the body would
    // grow the caller for nothing on the paths that return, and the
    // annotations that describe it name the out-of-line function. Held out
    // of line for a callee declared `_Noreturn` (C11 6.7.4) and for one no
    // path returns from -- every exit traps or calls a `_Noreturn`
    // function -- unless the request is mandatory.
    if (func.is_noreturn || return_blocks == 0) && !func.is_always_inline {
        say(format_args!("never returns"));
        return None;
    }
    // A mandatory request for a body no path returns from splices it
    // as-is, leaving the site's continuation unreachable. It has no value
    // to merge into the call's result, so a void callee only.
    let void = (func.ret_type_tag).is_some_and(crate::badc_codegen::types::is_void_ty);
    if return_blocks == 0 && !void {
        say(format_args!("no Return block"));
        return None;
    }
    // Multiple returns merge through the postfix join phi. An aggregate
    // return joins its per-return result addresses the same way -- the
    // postfix copy then reads the merged address. A `float` or `double`
    // joins in the FP file, so each returned value must be one it holds:
    // a floating result or a constant; a `long double` stays out. A flat
    // (single-block) callee has one Return by construction.
    if return_blocks > 1 && func.ret_is_fp && fp_join_kind(func).is_none() {
        say(format_args!("{return_blocks} FP Return blocks (need 1)"));
        return None;
    }
    // The body-size bound `body_cap` selects for this function; the
    // other shape constraints apply whichever it is. Arena length plus
    // block count is the cheap upper bound on `emitted_inst_count`, so a
    // body that fits under it needs no count.
    let bound = body_cap(func, cap);
    if func.insts.len() + func.blocks.len() > bound {
        let n = emitted_after_cleanup(func, emitted_inst_count(func), bound);
        if n > bound {
            say(format_args!("{n} insts > cap {bound}"));
            return None;
        }
    }
    Some(spliced_aggs)
}

/// [`is_inline_candidate`], with the self-recursion gate waived when
/// `into_itself`: the splice of [`inline_self`] bounds the depth itself.
pub(super) fn candidacy(
    func: &FunctionSsa,
    cap: u32,
    abi: Abi,
    mut reason_out: Option<&mut alloc::string::String>,
    into_itself: bool,
) -> bool {
    #[cfg(feature = "codegen_test")]
    let trace = std::env::var("BADC_LOG_INLINE").is_ok();
    // Record the rejection reason both to the optional caller sink (the
    // always_inline warning) and, under `codegen_test`, to the trace log.
    // `format_args!` leaves the message unbuilt on the hot path where no
    // sink is set and tracing is off.
    let mut say = |args: core::fmt::Arguments| {
        #[cfg(feature = "codegen_test")]
        if trace {
            eprintln!(
                "[inline] reject {n} (ent_pc={pc}): {r}",
                n = func.name,
                pc = func.ent_pc,
                r = args
            );
        }
        if let Some(out) = reason_out.as_mut() {
            use core::fmt::Write;
            out.clear();
            let _ = write!(out, "{args}");
        }
    };

    let Some(spliced_aggs) = shape_admits(func, cap, abi, into_itself, &mut say) else {
        return false;
    };
    // Walker emits dead `LoadLocal { off >= 2 }` cells alongside the
    // matching `ParamRef`; the cells carry no live value into the
    // body. The inliner drops them at splice time. A live LoadLocal
    // (its result feeds a downstream operand) would lose data after
    // the drop, so build a use mask first and reject the function if
    // any allowed-but-dropped inst is actually live. A parameter cell
    // kept in the frame -- spilled or materialized -- instead
    // relocates into a caller slot, so its live accesses are
    // admissible.
    let used = value_use_mask(func);
    let spilled = spilled_param_cells(func);
    // Parameter cells the splice reads straight from the call-site
    // argument (a parameter past the ABI's argument registers).
    let forwarded = forwarded_param_cells(func, &used);
    // Cells the reloc splice gives caller frame slots: spilled ones the
    // body reads back, plus the unspilled ones it materializes with a
    // synthesized initializing store.
    let materialized = materialized_param_cells(func, &used);
    let relocated_cells = relocated_param_cells(func, &used, &materialized);
    // Frame slots holding a register-passed struct parameter's bytes. A
    // body `LocalAddr` of one of these names the relocated cell the splice
    // copies the argument into; any other `LocalAddr` names a caller frame
    // slot that does not exist after inlining.
    let param_agg_slots: BTreeSet<i64> = func
        .param_aggs
        .iter()
        .enumerate()
        .filter(|(_, a)| a.is_some())
        .filter_map(|(i, _)| func.param_local_slots.get(i).copied())
        .filter(|&s| s != 0)
        .collect();
    // A callee's own local slots are relocated into the caller's frame by
    // `splice_sites`, which `inline_caller` runs for every multi-block
    // callee and for the single-block callees `needs_reloc_splice` names.
    // The reloc path is what lets an asm output write through an own local
    // (the output's `LocalAddr(<0)` and the read-back `LoadLocal(<0)`
    // relocate into the caller frame), what gives an address-taken own
    // local a caller slot, and what carries an aggregate across blocks: an
    // aggregate return is copied field by field from the returned address
    // into the caller's return slot, and a struct-parameter slot is filled
    // from the caller's argument. Every other single-block callee takes
    // the flat path and keeps its strict gates.
    let reloc = func.blocks.len() > 1 || needs_reloc_splice(func, &used);
    // On the flat path an aggregate return rides the one slot
    // `flat_result_slot` names, redirected to the caller's return slot; a
    // body returning anything else takes the reloc path
    // (`needs_reloc_splice`). That path has no result slot: it copies from
    // whatever address each `Return` carries, so it only rejects a
    // value-less aggregate Return.
    let result_slot: Option<i64> = if func.ret_agg.is_some() && !reloc {
        flat_result_slot(func)
    } else {
        None
    };
    // The by-address return convention's result slot takes the same
    // redirect, sending the body's writes to the caller's object rather
    // than to a slot of its own.
    let out_ptr = if reloc { None } else { out_ptr_return(func) };
    // The per-field copy reads the returned address, so every aggregate
    // Return must carry one. A prologue-spilled struct-parameter slot
    // would take both the spill's relocation and the prefix copy into the
    // same cell; reject the overlap.
    if reloc {
        if func.ret_agg.is_some()
            && func
                .blocks
                .iter()
                .any(|b| matches!(b.terminator, Terminator::Return(None)))
        {
            say(format_args!("aggregate return without a value"));
            return false;
        }
        if param_agg_slots.iter().any(|s| spilled.contains(s)) {
            say(format_args!("struct-parameter slot with a prologue spill"));
            return false;
        }
    }
    // Every write into the result slot must stay within its bounds: the
    // splice reproduces each result-slot store against the caller's return
    // slot, so a store past the slot would corrupt the caller's frame.
    // Bytes the body leaves unwritten (a union's inactive members, struct
    // padding) take unspecified values (C99 6.2.6.1p6-7); the non-inlined
    // return register leaves them unspecified too, so they need not match
    // and full coverage is not required.
    let redirected = match (result_slot, &out_ptr) {
        (Some(rs), _) => Some((
            rs,
            func.agg_descs[func.ret_agg.unwrap() as usize].size as i64,
        )),
        (None, Some(o)) => Some((o.slot, o.size)),
        (None, None) => None,
    };
    let redirect_slot = redirected.map(|(s, _)| s);
    if let Some((rs, agg_size)) = redirected {
        for inst in &func.insts {
            // Each store as (address, displacement, width); a SIMD
            // instruction performs up to two.
            let mut stores: [Option<(ValueId, i64, i64)>; 2] = [None; 2];
            match inst {
                Inst::Store {
                    addr, disp, kind, ..
                } => stores[0] = Some((*addr, *disp as i64, i64::from(kind.object_bytes()))),
                Inst::Mcpy { dst, size, .. } | Inst::Mzero { dst, size, .. } => {
                    stores[0] = Some((*dst, 0, *size))
                }
                Inst::Simd { op, args, .. } => {
                    for (k, (i, width)) in simd::get(*op).stores().enumerate() {
                        stores[k] = args.get(i).map(|&a| (a, 0, width as i64));
                    }
                }
                _ => {}
            }
            if let Some(call) = inst.call_operands()
                && call.ret_slot_local == rs
                && let Some(ai) = call.ret_agg
                && func.agg_descs[ai as usize].size as i64 > agg_size
            {
                say(format_args!("call whose result exceeds the result slot"));
                return false;
            }
            for (addr, disp, width) in stores.into_iter().flatten() {
                if let Some(base) = slot_base_offset(func, addr, rs)
                    && (base + disp < 0 || base + disp + width > agg_size)
                {
                    say(format_args!("aggregate return slot write out of bounds"));
                    return false;
                }
            }
            if let Inst::StoreLocal {
                off, disp, kind, ..
            } = inst
                && *off == rs
                && (*disp < 0 || i64::from(*disp) + i64::from(kind.object_bytes()) > agg_size)
            {
                say(format_args!("aggregate return slot write out of bounds"));
                return false;
            }
        }
    }
    let in_block = in_block_mask(func);
    for (idx, inst) in func.insts.iter().enumerate() {
        if !in_block[idx] {
            continue;
        }
        match inst {
            Inst::Imm(_)
            | Inst::Undef
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::ParamRef { .. }
            | Inst::AllocaInit(_)
            // A lifetime marker moves with its object or goes with a
            // redirected slot, so it constrains nothing.
            | Inst::LifetimeEnd(_)
            | Inst::Binop { .. }
            | Inst::BinopI { .. }
            | Inst::Extend { .. }
            | Inst::Copy { .. }
            | Inst::NonZero(_)
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::MulAdd { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Udiv128 { .. }
            | Inst::FpCast { .. }
            | Inst::Load { .. }
            | Inst::LoadIndexed { .. }
            | Inst::AtomicLoad { .. }
            // Travels with its statement, admitted below on the reloc path.
            | Inst::SimdVal { .. }
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::Select { .. }
            | Inst::AsmOut { .. } => {}
            Inst::LocalAddr(s) => {
                // On the reloc path the splice relocates a callee's own local
                // slot (negative) and a frame-kept parameter cell -- spilled
                // (its prologue spill initializes the relocated slot) or
                // materialized (the splice synthesizes that store from the
                // argument) -- into the caller's frame, and redirects a
                // struct-parameter slot to the caller's argument address; the
                // remaining cells (past the parameters, FP, the reserved
                // cells) have no reproducible initialization. On the flat
                // path only a struct-parameter slot or the return's result
                // slot (redirected to the caller's object) is admissible.
                if reloc {
                    if *s >= 0 && !relocated_cells.contains(s) && !param_agg_slots.contains(s) {
                        say(format_args!(
                            "LocalAddr of non-relocated parameter cell {s}"
                        ));
                        return false;
                    }
                } else if !param_agg_slots.contains(s) && Some(*s) != redirect_slot {
                    say(format_args!("LocalAddr of non-parameter slot {s}"));
                    return false;
                }
            }
            Inst::Store { addr, .. } => {
                // With no aggregate parameter or return, a store either
                // addresses a callee frame slot -- whose `LocalAddr` the arm
                // above already rejects (no caller equivalent) -- or writes
                // through a pointer value the splice reproduces by remapping
                // the address operand (`rewrite_callee_inst`). A store that
                // reaches a by-value parameter's frame copy is what makes
                // `needs_param_agg_copy` true, so the reloc splice relocates
                // that cell and fills it from the argument: the write lands
                // in the callee's own copy. The flat path keeps the strict
                // result-slot gate (the redirect to the caller's return slot
                // is its only reproducible write).
                if !spliced_aggs.is_empty()
                    && !reloc
                    && (redirect_slot.is_none()
                        || !addr_is_slot(func, *addr, redirect_slot.unwrap()))
                {
                    say(format_args!("store outside the aggregate return slot"));
                    return false;
                }
            }
            // An atomic writes through its address operand as a store does,
            // a 16-byte compare-and-exchange through `expected` too, and the
            // splice reproduces either by remapping the operands; on the flat
            // aggregate path a write is admissible only into the result slot.
            Inst::AtomicStore { .. }
            | Inst::MaskedStore { .. }
            | Inst::AtomicRmw { .. }
            | Inst::AtomicCas { .. }
            | Inst::AtomicCas16 { .. } => {
                if !spliced_aggs.is_empty() && !reloc {
                    say(format_args!("atomic write on the flat aggregate path"));
                    return false;
                }
            }
            Inst::Mcpy { dst, .. } => {
                // For a reloc callee an Mcpy is reproducible: the splice
                // remaps its dst / src operands (`rewrite_callee_inst`), and a
                // dst / src that names a relocated local slot rides the
                // LocalAddr relocation. A dst reaching a struct-parameter
                // slot is what makes `needs_param_agg_copy` true, so that
                // cell is relocated and filled from the argument, as for
                // `Store`. The flat path takes `Store`'s gate too: with
                // no aggregate the operands are remapped pointer values, an
                // own-slot address having been rejected by the `LocalAddr`
                // arm; with one, the destination is the redirected result
                // slot, bounded above, or the by-address return's trailing
                // copy, which the redirect turns into a self-copy the
                // splice drops. The source is any value the splice remaps.
                if !spliced_aggs.is_empty()
                    && !reloc
                    && !out_ptr.as_ref().is_some_and(|o| o.copy == idx as ValueId)
                    && (redirect_slot.is_none()
                        || !addr_is_slot(func, *dst, redirect_slot.unwrap()))
                {
                    say(format_args!("mcpy outside the aggregate return slot"));
                    return false;
                }
            }
            Inst::Mzero { dst, .. } => {
                // The same gate as the copy's: with an aggregate spliced, the
                // destination is the redirected result slot or nothing.
                if !spliced_aggs.is_empty()
                    && !reloc
                    && (redirect_slot.is_none()
                        || !addr_is_slot(func, *dst, redirect_slot.unwrap()))
                {
                    say(format_args!("zero fill outside the aggregate return slot"));
                    return false;
                }
            }
            // A SIMD instruction reads its sources through addresses the
            // splice remaps and stores through the operands the table
            // names (`SimdOp::stores`): its destination, and for `rdrand`
            // its pointer operand. Each store takes `Store`'s gate: on the
            // flat path with an aggregate in play, the redirected result
            // slot is the only reproducible write.
            Inst::Simd { op, args, .. } => {
                let reproducible = match redirect_slot {
                    Some(rs) => simd::get(*op)
                        .stores()
                        .all(|(i, _)| args.get(i).is_some_and(|&a| addr_is_slot(func, a, rs))),
                    None => false,
                };
                if !spliced_aggs.is_empty() && !reloc && !reproducible {
                    say(format_args!("simd store outside the aggregate return slot"));
                    return false;
                }
            }
            Inst::LoadLocal { off, volatile, .. } => {
                // A relocated slot read (own local or frame-kept parameter
                // cell on the reloc path) is kept by the splice, and a
                // forwarded parameter cell's read resolves to the call-site
                // argument on either path. Otherwise the splice drops the
                // read, which is safe only when the result is dead in the
                // callee body and the access is not volatile (C99 5.1.2.3p2:
                // a volatile read is a side effect even when the value is
                // unused).
                let relocated = reloc && (*off < 0 || relocated_cells.contains(off));
                let kept = relocated || Some(*off) == redirect_slot;
                if !kept && !forwarded.contains(off) && (used[idx] || *volatile) {
                    say(format_args!("live or volatile LoadLocal at v{}", idx));
                    return false;
                }
            }
            Inst::StoreLocal { off, volatile, .. } => {
                // A write to a relocated slot or to the redirected one is kept
                // by the splice. Otherwise the
                // store is dropped; a drop into a struct-parameter slot would
                // leave the redirected read stale, and a dropped volatile
                // store would elide a required access (C99 6.7.3p6).
                let relocated = reloc && (*off < 0 || relocated_cells.contains(off));
                let kept = relocated || Some(*off) == redirect_slot;
                if !kept && (param_agg_slots.contains(off) || *volatile) {
                    say(format_args!(
                        "StoreLocal into a struct-parameter slot or volatile at v{}",
                        idx
                    ));
                    return false;
                }
            }
            // A non-leaf same-unit call is admitted when it returns no
            // aggregate: the splice reproduces it by copying the Call,
            // remapping its arguments and re-interning the layouts its
            // `arg_aggs` name (`rewrite_callee_inst`). `target_pc` names a
            // same-unit function and stays valid in the caller. A by-value
            // aggregate argument needs no slot: its address is one more
            // value operand, and the per-arch call plan lays the bytes into
            // the outgoing argument area. This lets a dispatcher whose only
            // non-purity is per-case calls inline; a constant-argument
            // switch it wraps then folds after the splice, dropping an
            // otherwise-live unreachable default.
            //
            // An aggregate return delivers into the callee's own frame slot
            // named by `ret_slot_local`, which the reloc path relocates with
            // the rest of the callee's locals -- the same shift its
            // `LocalAddr` readers take -- so the call reproduces there. The
            // flat path allocates no region: there the slot has to be the
            // one that it redirects to the caller's return slot.
            Inst::Call { call: cop, .. }
            | Inst::CallIndirect { call: cop, .. }
                if cop.ret_agg.is_none()
                    || cop.ret_slot_local < 0
                        && (reloc || Some(cop.ret_slot_local) == result_slot) =>
            {
                // A call through a function pointer differs only in that the
                // target is one more value operand for the splice to remap;
                // the call is opaque -- the target is never spliced and runs
                // in a frame of its own -- so it constrains neither the
                // frame-region choice nor cycle membership (`region_key`).
            }
            // A library call is as opaque as a direct one. One that passes
            // or returns an aggregate names descriptors of the callee's own
            // table, which the splice does not translate.
            Inst::CallExt { call: cop, .. }
                if cop.ret_agg.is_none() && cop.arg_aggs.iter().all(Option::is_none) => {}
            // A phi merging values across the callee's own blocks. The
            // multi-block splice translates its incoming values through
            // `callee_remap` and shifts its predecessor block ids into the
            // caller's post-splice numbering (`shift_callee_bid`).
            Inst::Phi { .. } => {}
            // Inline asm on the reloc path: `rewrite_callee_inst` remaps the
            // operand args -- an output's destination address among them --
            // and an asm-goto's `jump_tables` row clones into the caller. An
            // output address is then a relocated slot (own-local or parameter
            // cell, riding the slot relocation), a remapped pointer, or a
            // carried global, so no output escapes to a slot the splice
            // cannot write.
            //
            // A by-value aggregate parameter is the exception: its slot
            // redirects to the caller's argument address, so an asm operand
            // that writes through it would mutate the caller's object, which
            // by-value passing forbids (C99 6.5.2.2p4 -- the parameter is a
            // copy). Reject rather than splice.
            Inst::InlineAsm { asm, args } => {
                if !reloc {
                    say(format_args!("inline asm in a non-reloc callee"));
                    return false;
                }
                for (op, &a) in asm.operands.iter().zip(args.iter()) {
                    if !(op.is_output || matches!(op.constraint, AsmConstraint::Mem)) {
                        continue;
                    }
                    if let Some(Inst::LocalAddr(s)) = func.insts.get(a as usize)
                        && param_agg_slots.contains(s)
                    {
                        say(format_args!(
                            "asm output writes a by-value aggregate parameter"
                        ));
                        return false;
                    }
                }
            }
            // An intrinsic is a leaf the splice reproduces by an operand
            // remap (`rewrite_callee_inst`), like a Call. Admit all but the
            // frame-bound ones, whose result depends on the enclosing
            // frame / stack and cannot relocate into a caller. This inlines
            // an always_inline accessor holding `__builtin_unreachable` (an
            // `Intrinsic::Trap`), so an asm operand that is an integer-
            // constant-expression (C99 6.6) only after the constant argument
            // substitutes folds at the call site rather than failing an
            // out-of-line emit.
            Inst::Intrinsic { kind, .. } => match crate::badc_codegen::op::Intrinsic::from_i64(*kind) {
                Some(i) if i.is_frame_bound() => {
                    say(format_args!("frame-bound intrinsic {i:?}"));
                    return false;
                }
                // An unrecognized opcode is declined for the same reason,
                // but it is a different fact and reads as one.
                None => {
                    say(format_args!("unrecognized intrinsic opcode {kind}"));
                    return false;
                }
                Some(_) => {}
            },
            // A segment base is per-CPU state, not frame state, so a spliced
            // access has nothing frame-bound to relocate; `remap_inst_operands`
            // routes both variants' operands.
            Inst::SegLoad { .. } | Inst::SegStore { .. } => {}
            // What the guard above turns away: a nested call delivering an
            // aggregate into a frame slot on the flat path, which allocates
            // no region to relocate that slot into.
            Inst::Call { .. } | Inst::CallIndirect { .. } => {
                say(format_args!(
                    "nested call returning an aggregate through a frame slot"
                ));
                return false;
            }
            _ => {
                say(format_args!("disallowed inst {}", inst_kind(inst)));
                return false;
            }
        }
    }
    true
}

/// Parameter cells (slots >= 2) whose first program-order access is the
/// walker's prologue spill: a `StoreLocal` of the cell's own `ParamRef`
/// (the i-th declared parameter sits at cell i + 2). Only such a cell
/// relocates into a caller frame slot at the splice with the kept spill
/// initializing the relocated slot from the remapped argument. A
/// stack-passed parameter's cell has no spill (the caller's
/// outgoing-argument slot arrives initialized); the splice materializes
/// it instead, synthesizing the store this spill provides
/// (`materialized_param_cells`).
fn spilled_param_cells(func: &FunctionSsa) -> BTreeSet<i64> {
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    let mut spilled: BTreeSet<i64> = BTreeSet::new();
    for inst in &func.insts {
        let (cell, is_spill) = match inst {
            Inst::LocalAddr(s) if *s >= 2 => (*s, false),
            Inst::LoadLocal { off, .. } if *off >= 2 => (*off, false),
            Inst::StoreLocal { off, value, .. } if *off >= 2 => {
                let spill = matches!(
                    func.insts.get(*value as usize),
                    Some(Inst::ParamRef { idx, .. }) if *idx as i64 + 2 == *off
                );
                (*off, spill)
            }
            _ => continue,
        };
        if seen.insert(cell) && is_spill {
            spilled.insert(cell);
        }
    }
    spilled
}

/// Parameter cells (slots >= 2) whose reads the splice resolves to the
/// call-site argument, the way it resolves a `ParamRef`.
///
/// A parameter past the ABI's argument registers has no prologue spill:
/// the caller stores the argument's full 8-byte value into its outgoing
/// stack slot (System V AMD64 3.2.3 / AAPCS64 6.4.2), which both backends
/// read in place, so the cell holds the argument. Cell `k` holds argument
/// `k - 2` -- the walker lays the cells
/// out in argument order and counts the hidden out-pointer of a
/// by-address struct return in `n_params`, which bounds the index because
/// every splice site passes at least that many arguments.
///
/// Read-only shapes only: a stored or address-taken cell needs frame
/// storage and is materialized instead (`materialized_param_cells`; the
/// spill defining `spilled_param_cells` is such a store, so all three
/// sets are disjoint). A floating-point read is out -- the body reads
/// the walker's entry conversion, not the raw cell. A cell whose reads
/// are all dead keeps the established drop. `used` is
/// `value_use_mask(func)`.
pub(super) fn forwarded_param_cells(func: &FunctionSsa, used: &[bool]) -> BTreeSet<i64> {
    let mut live: BTreeSet<i64> = BTreeSet::new();
    let mut barred: BTreeSet<i64> = BTreeSet::new();
    for (idx, inst) in func.insts.iter().enumerate() {
        match inst {
            Inst::LocalAddr(s) if *s >= 2 => {
                barred.insert(*s);
            }
            Inst::StoreLocal { off, .. } if *off >= 2 => {
                barred.insert(*off);
            }
            Inst::LoadLocal {
                off,
                disp: 0,
                kind,
                volatile,
            } if *off >= 2 => {
                if *volatile
                    || matches!(kind, LoadKind::F32 | LoadKind::F64)
                    || *off - 2 >= func.n_params as i64
                {
                    barred.insert(*off);
                } else if used[idx] {
                    live.insert(*off);
                }
            }
            _ => {}
        }
    }
    live.difference(&barred).copied().collect()
}

/// Parameter cells (slots >= 2) without a prologue spill that the reloc
/// splice materializes: the cell relocates into a fresh caller slot and
/// the splice prefix synthesizes the initializing store the spill would
/// have provided, from the call-site argument. A stack-passed
/// parameter's cell arrives holding the argument's full eight bytes
/// (the caller's outgoing-argument store, System V AMD64 3.2.3 /
/// AAPCS64 6.4.2), so an I64 store of the
/// argument reproduces the entry state; the body's accesses -- an
/// assignment among them -- then relocate with the cell.
///
/// Materialized are the cells forwarding cannot resolve (a store, a
/// taken address, or a volatile read) that carry an access the splice
/// must keep (a live or volatile access, or the taken address);
/// read-only cells stay forwarded and dead traffic keeps the
/// established drop. An FP-kind access reads the walker's entry
/// conversion rather than the raw cell, and a cell past the declared
/// parameters has no argument; both bar the cell. `used` is
/// `value_use_mask(func)`.
pub(super) fn materialized_param_cells(func: &FunctionSsa, used: &[bool]) -> BTreeSet<i64> {
    let spilled = spilled_param_cells(func);
    let mut unforwardable: BTreeSet<i64> = BTreeSet::new();
    let mut kept: BTreeSet<i64> = BTreeSet::new();
    let mut barred: BTreeSet<i64> = BTreeSet::new();
    for (idx, inst) in func.insts.iter().enumerate() {
        let (cell, fp) = match inst {
            Inst::LocalAddr(s) if *s >= 2 => {
                unforwardable.insert(*s);
                kept.insert(*s);
                (*s, false)
            }
            Inst::StoreLocal {
                off,
                kind,
                volatile,
                ..
            } if *off >= 2 => {
                unforwardable.insert(*off);
                if *volatile {
                    kept.insert(*off);
                }
                (*off, matches!(kind, StoreKind::F32 | StoreKind::F64))
            }
            Inst::LoadLocal {
                off,
                disp: 0,
                kind,
                volatile,
            } if *off >= 2 => {
                if *volatile {
                    unforwardable.insert(*off);
                }
                if *volatile || used[idx] {
                    kept.insert(*off);
                }
                (*off, matches!(kind, LoadKind::F32 | LoadKind::F64))
            }
            _ => continue,
        };
        if fp || cell - 2 >= func.n_params as i64 {
            barred.insert(cell);
        }
    }
    unforwardable
        .intersection(&kept)
        .copied()
        .filter(|c| !barred.contains(c) && !spilled.contains(c))
        .collect()
}

/// Which instructions a block actually contains. Folding a constant
/// condition leaves the dead arm's instructions in the flat array with
/// no block naming them; a scan over the raw array would read code that
/// cannot execute -- as a body shape the splice must reproduce, or as a
/// use keeping a value alive.
pub(super) fn in_block_mask(func: &FunctionSsa) -> Vec<bool> {
    let mut mask = vec![false; func.insts.len()];
    for blk in &func.blocks {
        for v in blk.inst_range.clone() {
            if let Some(slot) = mask.get_mut(v as usize) {
                *slot = true;
            }
        }
    }
    mask
}

/// Parameter cells a splice of `callee` has to give frame slots of its
/// own: those the body spills and then reads back through a slot, plus
/// the materialized cells, whose slot the splice initializes instead.
pub(super) fn relocated_param_cells(
    callee: &FunctionSsa,
    callee_used: &[bool],
    materialized: &BTreeSet<i64>,
) -> BTreeSet<i64> {
    let spilled = spilled_param_cells(callee);
    let mut out: BTreeSet<i64> = callee
        .insts
        .iter()
        .enumerate()
        .filter_map(|(idx, inst)| match inst {
            Inst::LocalAddr(s) if *s >= 2 => Some(*s),
            Inst::LoadLocal { off, volatile, .. } | Inst::StoreLocal { off, volatile, .. }
                if *off >= 2 && (*volatile || callee_used[idx]) =>
            {
                Some(*off)
            }
            _ => None,
        })
        .filter(|s| spilled.contains(s))
        .collect();
    out.extend(materialized.iter().copied());
    out
}
