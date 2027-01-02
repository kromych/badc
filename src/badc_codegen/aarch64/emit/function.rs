use super::*;

/// Branch placeholder recorded mid-walk; resolved once every block's start
/// offset is known.
#[derive(Debug, Clone, Copy)]
pub(super) struct BranchFixup {
    /// Byte offset in `code` of the placeholder instruction.
    pub(super) site: usize,
    /// Target block in the function's `blocks` table.
    pub(super) target: BlockId,
    pub(super) kind: LocalBranchKind,
    /// The block whose terminator emitted the branch; `None` for a branch
    /// inside an inline-asm template, whose length is the template's.
    pub(super) owner: Option<BlockId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LocalBranchKind {
    /// Unconditional B; `imm26` field, +/-128 MiB reach.
    B,
    /// CBZ Xt, label.
    Cbz(Reg),
    /// CBNZ Xt, label.
    Cbnz(Reg),
    /// CBZ Wt, label: the low word is zero.
    CbzW(Reg),
    /// CBNZ Wt, label.
    CbnzW(Reg),
    /// TBZ Rt, #bit, label: `imm14` field, +/-32 KiB reach.
    Tbz(Reg, u8),
    /// TBNZ Rt, #bit, label.
    Tbnz(Reg, u8),
    /// B.cond label.
    Bcc(Cond),
}

impl LocalBranchKind {
    /// The conditional form taken exactly when `self` is not; `B` has none.
    fn inverted(self) -> Option<LocalBranchKind> {
        match self {
            LocalBranchKind::B => None,
            LocalBranchKind::Cbz(rt) => Some(LocalBranchKind::Cbnz(rt)),
            LocalBranchKind::Cbnz(rt) => Some(LocalBranchKind::Cbz(rt)),
            LocalBranchKind::CbzW(rt) => Some(LocalBranchKind::CbnzW(rt)),
            LocalBranchKind::CbnzW(rt) => Some(LocalBranchKind::CbzW(rt)),
            LocalBranchKind::Tbz(rt, bit) => Some(LocalBranchKind::Tbnz(rt, bit)),
            LocalBranchKind::Tbnz(rt, bit) => Some(LocalBranchKind::Tbz(rt, bit)),
            LocalBranchKind::Bcc(cond) => Some(LocalBranchKind::Bcc(cond.flip())),
        }
    }

    /// The branch word for the word displacement `imm`, or `None` when the
    /// displacement is outside the form's immediate field.
    fn word(self, imm: i32) -> Option<Insn> {
        let bits = match self {
            LocalBranchKind::B => 26,
            LocalBranchKind::Tbz(..) | LocalBranchKind::Tbnz(..) => 14,
            _ => 19,
        };
        if !(-(1 << (bits - 1))..(1 << (bits - 1))).contains(&imm) {
            return None;
        }
        Some(match self {
            LocalBranchKind::B => enc_b(imm),
            LocalBranchKind::Cbz(rt) => enc_cbz(rt, imm),
            LocalBranchKind::Cbnz(rt) => enc_cbnz(rt, imm),
            LocalBranchKind::CbzW(rt) => super::encode::enc_cbz_w(rt, imm),
            LocalBranchKind::CbnzW(rt) => super::encode::enc_cbnz_w(rt, imm),
            LocalBranchKind::Tbz(rt, bit) => super::encode::enc_tbz(rt, bit, imm),
            LocalBranchKind::Tbnz(rt, bit) => super::encode::enc_tbnz(rt, bit, imm),
            LocalBranchKind::Bcc(cond) => enc_b_cond(cond, imm),
        })
    }
}

/// The output tables at function entry. A bailed emit and a re-emission
/// both return every table to this state, so nothing queued points into
/// discarded code.
struct EmitSnapshot {
    code: usize,
    fixups: usize,
    plt_call_fixups: usize,
    data_fixups: usize,
    user_extern_data_refs: usize,
    asm_extern_call_sites: usize,
    asm_sym_fixups: usize,
    /// The section sink merges by name, so it restores full per-section
    /// state rather than a length.
    asm_sections: crate::badc_codegen::asm::AsmSectionsSnapshot,
    pending_func_fixups: usize,
    tls_index_fixups: usize,
    macho_tlv_fixups: usize,
    macho_tlv_descriptors: usize,
    elf_tpoff_fixups: usize,
    ssa_line_rows: usize,
    placed: usize,
    text_data_ranges: usize,
    text_align: usize,
    asm_text_labels: usize,
    asm_section_text_refs: usize,
    early_returns: usize,
    seh_rows: usize,
    text_map_state: Option<super::super::map_syms::MapClass>,
}

/// The state of one function's emission: the output tables, the read-only
/// inputs bundled as the per-instruction context, and the sites that resolve
/// once every block is laid out.
struct FunctionEmitter<'a, 'b> {
    cx: &'a mut super::ssa::emit_common::EmitCtx<'b>,
    fixups: &'a mut Vec<Fixup>,
    macho_tlv_fixups: &'a mut Vec<super::MachoTlvFixup>,
    macho_tlv_descriptors: &'a mut Vec<super::MachoTlvDescriptor>,
    asm_text_labels: &'a mut Vec<super::AsmTextLabel>,
    asm_section_text_refs: &'a mut Vec<super::AsmSectionTextRef>,
    text_map_state: &'a mut Option<super::super::map_syms::MapClass>,
    rodata: &'a mut super::RodataBuild,
    fcx: FnCtx<'a>,
    abs_jump_tables: bool,
    entry: super::FunctionEntry,
    /// The return taken ahead of the frame, when the function has one.
    early_exit: Option<super::ssa::early_exit::EarlyExit>,
    /// The entry's test branches to that return through a `B`.
    early_far: bool,
    /// The test's branches to patch, and where the frame path starts.
    early_site: (EarlySites, usize),
    /// Per block, the call it ends in as a tail call, and the one of the
    /// block being emitted.
    tail_calls: Vec<Option<super::TailCall<'a>>>,
    tail_call: Option<super::TailCall<'a>>,
    snapshot: EmitSnapshot,
    /// Which blocks are emitted and where each branch lands.
    plan: super::ssa::block_plan::BlockPlan,
    /// `ParamRef` values the entry parallel copy already placed.
    prebatched: Vec<bool>,
    /// Loads and lane reads a lane insert or store performs ([`lane_memory`]).
    lane_mem: Vec<bool>,
    /// Pointer steps and the accesses performing them ([`post_indexed`]).
    post_index: Vec<Option<PostIndex>>,
    /// Adjacent loads or stores combined into `ldp` / `ldpsw` / `stp`.
    mem_pairs: Vec<Option<super::mem::MemPair>>,
    /// Steps whose flags a branch reads, and the comparisons they answer
    /// ([`flag_steps`]).
    flag_steps: Vec<Option<FlagStep>>,
    block_offsets: Vec<usize>,
    branch_fixups: Vec<BranchFixup>,
    /// Per block: its conditional branch does not reach its target and
    /// takes the inverted test over a `B`.
    far_cond: Vec<bool>,
    /// Template `%lK` branches that reach their label's block with no
    /// operand frame in the way; encoded against `block_offsets`.
    direct_goto_branches: Vec<AsmGotoDirectBranch>,
    /// Where panics leave the calls of the blocks.
    landings: Vec<super::ssa::emit_common::OpenLanding>,
    /// `Inst::BlockAddr` sites: `(site, target_block, rd)` of each `ADR`
    /// placeholder.
    block_addr_fixups: Vec<(usize, BlockId, Reg)>,
    /// `(table_start, table_idx)` per `Terminator::JumpTable`.
    jump_table_fixups: Vec<(usize, u32)>,
    /// Loads of literals into the vector registers.
    literals: Vec<LiteralUse>,
    /// Inline-asm `.subsection` replacement sequences, appended after the
    /// body.
    deferred_regions: Vec<DeferredAsmRegion>,
    /// Calls of the binary128 conversions, appended after the body.
    binary128_calls: super::binary128::HelperCalls,
    /// `(block, start)` of each block placed, in order, and where the
    /// blocks end, for a function with a `__try` region.
    seh_placed: Vec<(BlockId, usize)>,
    seh_body_end: usize,
    /// The prologue's unwind steps, one per instruction from where the
    /// function's unwind record starts; none for a frameless function.
    unwind: Vec<super::A64Step>,
    /// The epilogues and their steps.
    exits: Vec<super::A64Exit>,
    /// The frame-bottom callee saves, `at` a code offset.
    saves: Vec<super::A64Save>,
}

/// Lower one function. Returns `true` when every block, instruction and
/// terminator was lowered; `false` leaves `cx` as it was on entry, and the
/// caller turns that into a compile error.
///
/// `fixups` is the function-pointer / direct-call fixup table the
/// surrounding writer maintains; the emit appends one `Fixup::Bl` per
/// `Inst::Call` for the `apply_fixups` post-pass.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_function(
    func: &FunctionSsa,
    alloc: &Allocation,
    target: Target,
    cx: &mut super::ssa::emit_common::EmitCtx,
    fixups: &mut Vec<Fixup>,
    extern_data_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    extern_tls_names: &alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef>,
    tls_align: usize,
    imports: &super::ResolvedImports,
    macho_tlv_fixups: &mut Vec<super::MachoTlvFixup>,
    macho_tlv_descriptors: &mut Vec<super::MachoTlvDescriptor>,
    name2entpc: &alloc::collections::BTreeMap<alloc::string::String, usize>,
    data_syms: &super::encode::DataSyms,
    data_aligns: &[(i64, i64)],
    asm_text_labels: &mut Vec<super::AsmTextLabel>,
    asm_section_text_refs: &mut Vec<super::AsmSectionTextRef>,
    // The mapping state spans the section: a body ending in data leaves the
    // padding to the next function's first instruction.
    text_map_state: &mut Option<super::super::map_syms::MapClass>,
    no_fp_regs: bool,
    strict_align: bool,
    rodata: &mut super::RodataBuild,
    abs_jump_tables: bool,
    hardening: super::Hardening,
    stack_protect: super::StackProtect,
    entry: super::FunctionEntry,
    fixed_regs: super::FixedRegs,
    // `-O`: the block plan may repeat a small test in place of a jump to it.
    repeat_tests: bool,
    sibling_calls: bool,
    ret_tags: &alloc::collections::BTreeMap<usize, i64>,
    long_calls: bool,
) -> Emit {
    alloc.prepare_emit(func, target);
    let abi = {
        let mut a = target.abi();
        a.sibling_calls = sibling_calls;
        a.no_fp_regs = no_fp_regs;
        a.strict_align = strict_align;
        a.hardening = hardening;
        a.hardening.pac_b_key = target.is_windows();
        a.stack_protect = stack_protect;
        a.fixed_regs = fixed_regs;
        a
    };
    if let Some(bytes) = super::ssa::emit_common::locals_bytes_over_limit(func) {
        return fail(super::ssa::emit_common::frame_too_large_msg(bytes));
    }
    let sve_alloc;
    let alloc = if func.sve_pcs.is_some() {
        sve_alloc = super::sve::sve_pcs_allocation(func, alloc, target, abi.fixed_regs);
        &sve_alloc
    } else {
        alloc
    };
    let outgoing = outgoing_bytes(func, alloc, abi, imports);
    // The frame and the emission read one decision on each block's tail call.
    let tail_calls: Vec<Option<super::TailCall<'_>>> =
        super::ssa::tail_call::plan_blocks(func, |b| {
            super::detect_tail_call(func, alloc, b, abi, ret_tags, imports, target)
        })?;
    let tail_pcs: Vec<usize> = tail_calls.iter().flatten().map(|t| t.pc).collect();
    let frame =
        super::frame::compute_frame_with_tail_calls(func, alloc, abi, target, outgoing, &tail_pcs);
    if let Some(why) = super::ssa::reg_alloc::fp_scratch_shortfall(func, target, frame.fp_scratch)
        .or_else(|| super::ssa::emit_common::naked_refusal(func, alloc, target))
    {
        return fail(why);
    }
    if func.is_naked && frame.uses_x19 {
        return fail("a naked function has no prologue to save x19, its operation's scratch");
    }
    if super::ssa::emit_common::needs_region_base(func, target) && frame.region_base.is_none() {
        return fail(super::ssa::emit_common::NO_REGION_BASE);
    }
    if frame.locals_shift() > 0 {
        cx.local_shift_bytes
            .insert(func.ent_pc, frame.locals_shift());
    }
    if func.n_params > 0 {
        cx.param_frame_offsets.insert(
            func.ent_pc,
            (0..func.n_params)
                .map(|i| Some(local_slot_off(i as i64 + 2, func, frame)))
                .collect(),
        );
    }
    if !func.over_aligned.is_empty() {
        cx.region_frame_offsets.insert(
            func.ent_pc,
            super::ssa::emit_common::region_frame_offsets(func, frame.align_region_off),
        );
    }
    // A filter funclet gets the frame's x29, as cl's funclets read it.
    if !func.funclet_slots.is_empty() {
        let mut offsets = Vec::with_capacity(func.funclet_slots.len());
        for &slot in &func.funclet_slots {
            let Some(disp) = super::mem::local_slot(slot, func, frame).fp_disp() else {
                return fail("a filter funclet reaches an object off the frame pointer");
            };
            offsets.push(disp);
        }
        cx.funclet_frames.insert(func.ent_pc, offsets);
    }
    if frame.frame_bytes > super::ssa::emit_common::MAX_FRAME_BYTES {
        return fail(super::ssa::emit_common::frame_too_large_msg(
            frame.frame_bytes as i64,
        ));
    }
    cx.frame_stack
        .insert(func.ent_pc, frame_stack(func, frame, alloc));
    let scratch = ScratchPool::new();
    let param_plan = param_placements(func, abi);
    // A full leaf builds no frame to leave ahead of; the evaluation may need
    // more temporaries than it has.
    let early_exit =
        if repeat_tests && !abi.hardening.zero_call_used_gprs && !is_full_leaf(frame, alloc) {
            super::ssa::early_exit::early_exit(func, &param_plan).filter(|exit| {
                emit_early_test(&mut CodeBuf::default(), exit, false, frame.fixed_regs, None)
                    .is_some()
                    && emit_early_return(&mut CodeBuf::default(), exit, frame.fixed_regs, None)
            })
        } else {
            None
        };
    let plan =
        super::ssa::block_plan::BlockPlan::build(func, alloc, repeat_tests, early_exit.as_ref());
    let snapshot = EmitSnapshot {
        code: cx.code.len(),
        fixups: fixups.len(),
        plt_call_fixups: cx.plt_call_fixups.len(),
        data_fixups: cx.data_fixups.len(),
        user_extern_data_refs: cx.user_extern_data_refs.len(),
        asm_extern_call_sites: cx.asm_extern_call_sites.len(),
        asm_sym_fixups: cx.asm_sym_fixups.len(),
        asm_sections: cx.asm_sections.snapshot(),
        pending_func_fixups: cx.pending_func_fixups.len(),
        tls_index_fixups: cx.tls_index_fixups.len(),
        macho_tlv_fixups: macho_tlv_fixups.len(),
        macho_tlv_descriptors: macho_tlv_descriptors.len(),
        elf_tpoff_fixups: cx.elf_tpoff_fixups.len(),
        ssa_line_rows: cx.ssa_line_rows.len(),
        placed: cx.placed.len(),
        text_data_ranges: cx.text_data_ranges.len(),
        text_align: *cx.text_align,
        asm_text_labels: asm_text_labels.len(),
        asm_section_text_refs: asm_section_text_refs.len(),
        early_returns: cx.early_returns.len(),
        seh_rows: cx.seh_rows.len(),
        text_map_state: *text_map_state,
    };
    let ends_path = super::ssa::emit_common::calls_ending_paths(func);
    let lane_mem = lane_memory(func, alloc);
    let page_only =
        super::mem::page_only_data(func, alloc, extern_data_names, data_aligns, &lane_mem);
    let post_index = post_indexed(func, alloc);
    let mem_pairs =
        super::mem::memory_pairs(func, alloc, frame, abi, &plan, &lane_mem, &post_index);
    let steps = flag_steps(func, alloc, abi.strict_align, &post_index);
    let mut em = FunctionEmitter {
        cx,
        fixups,
        macho_tlv_fixups,
        macho_tlv_descriptors,
        asm_text_labels,
        asm_section_text_refs,
        text_map_state,
        rodata,
        fcx: FnCtx {
            func,
            alloc,
            frame,
            scratch: &scratch,
            abi,
            target,
            imports,
            extern_tls_names,
            tls_align,
            extern_data_names,
            param_plan: &param_plan,
            name2entpc,
            data_syms,
            page_only: &page_only,
            ends_path: &ends_path,
            long_calls,
        },
        abs_jump_tables,
        entry,
        early_exit,
        early_far: false,
        early_site: (EarlySites::default(), 0),
        tail_calls,
        tail_call: None,
        snapshot,
        plan,
        prebatched: Vec::new(),
        lane_mem,
        post_index,
        mem_pairs,
        flag_steps: steps,
        block_offsets: alloc::vec![0; func.blocks.len()],
        branch_fixups: Vec::new(),
        far_cond: alloc::vec![false; func.blocks.len()],
        direct_goto_branches: Vec::new(),
        landings: Vec::new(),
        block_addr_fixups: Vec::new(),
        jump_table_fixups: Vec::new(),
        literals: Vec::new(),
        deferred_regions: Vec::new(),
        binary128_calls: (!func.is_naked && saves_lr(frame, alloc)).then(Vec::new),
        seh_placed: Vec::new(),
        seh_body_end: 0,
        unwind: Vec::new(),
        exits: Vec::new(),
        saves: Vec::new(),
    };
    em.emit_body()?;
    if func.has_seh() {
        let rows = super::ssa::emit_common::seh_rows(
            func,
            em.snapshot.code,
            &em.seh_placed,
            em.seh_body_end,
            &em.block_offsets,
        );
        em.cx.seh_rows.extend(rows);
    }
    debug_assert_eq!(
        scratch.third_taken() || frame.local_base,
        frame.uses_x19,
        "x19 save and x19 writers disagree"
    );
    em.resolve_layout()?;
    let steps = core::mem::take(&mut em.unwind);
    let begin = em.snapshot.code as u32;
    let (exits, saves) = if steps.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        let saves = em.saves.iter().map(|&s| super::A64Save {
            at: s.at - begin,
            ..s
        });
        (core::mem::take(&mut em.exits), saves.collect())
    };
    let landings = em.landings.iter();
    let landings = landings.map(|l| l.at(begin as usize, &em.block_offsets));
    let landings = landings.collect();
    em.cx.a64_unwind.push(super::A64Unwind {
        begin,
        end: em.cx.code.len() as u32,
        steps,
        exits,
        saves,
        landings,
    });
    Ok(())
}

/// Whether no two parameter homes name the same location, which is what
/// makes the entry placement a parallel copy.
fn homes_distinct(homes: &[Place]) -> bool {
    (0..homes.len()).all(|a| ((a + 1)..homes.len()).all(|b| !place_same_loc(homes[a], homes[b])))
}

impl FunctionEmitter<'_, '_> {
    /// Emit the entry and the blocks until every conditional branch reaches
    /// its target. One that does not is re-emitted as the inverted test
    /// over a `B`, which lengthens the code and can put another out of
    /// reach; the far set only grows, so the loop ends.
    fn emit_body(&mut self) -> Emit {
        loop {
            self.emit_entry()?;
            self.prebatched = alloc::vec![false; self.fcx.func.insts.len()];
            self.place_int_params()?;
            self.place_fp_params();
            self.place_pred_params()?;
            self.emit_blocks()?;
            self.emit_landings();
            let early_far = !self.emit_early_return();
            let grew = self.mark_far_branches();
            let more_scratch = self.add_scratch_clears();
            if !grew && !early_far && !more_scratch {
                return Ok(());
            }
            self.early_far |= early_far;
            self.restore_outputs();
            self.block_offsets.fill(0);
            self.branch_fixups.clear();
            self.direct_goto_branches.clear();
            self.landings.clear();
            self.block_addr_fixups.clear();
            self.jump_table_fixups.clear();
            self.literals.clear();
            self.deferred_regions.clear();
        }
    }

    /// x16 and x17 are reserved for the emitter, not assigned to SSA
    /// values. Check every possible general-register field of the actual
    /// instructions (Rd/Rt, Rn, Ra/Rt2, Rm/Rs). An immediate occupying one
    /// of these fields can conservatively add a clear. Calls and assembly
    /// already account for the full volatile bank, including implicit uses.
    /// If the mask grows, repeat with the larger mask at every return,
    /// including those laid out before the scratch use.
    fn add_scratch_clears(&mut self) -> bool {
        if !self.fcx.abi.hardening.zero_call_used_gprs || self.fcx.func.is_naked {
            return false;
        }
        let frame = &mut self.fcx.frame;
        let missing = ((1 << 16) | (1 << 17)) & !frame.fixed_regs.gpr & !frame.zero_gprs;
        if missing == 0 {
            return false;
        }
        let code = &self.cx.code[self.snapshot.code..];
        let mut seen = 0u32;
        for &bytes in code.as_chunks::<4>().0 {
            let word = u32::from_le_bytes(bytes);
            for shift in [0, 5, 10, 16] {
                seen |= 1 << ((word >> shift) & 31);
            }
        }
        frame.zero_gprs |= seen & missing;
        seen & missing != 0
    }

    /// The early return after the body, the test pointed at it, unless it
    /// follows the test; `false` where the test's conditional branch does
    /// not reach it.
    fn emit_early_return(&mut self) -> bool {
        let Some(exit) = &self.early_exit else {
            return true;
        };
        let exit_at = self.cx.code.len();
        let begin = self.snapshot.code;
        let (ref sites, frame) = self.early_site;
        if exit.predicted {
            self.cx.early_returns.push(super::EarlyReturn {
                begin: begin as u32,
                frame: (frame - begin) as u32,
                exit: (exit_at - begin) as u32,
            });
            return true;
        }
        super::ssa::emit_common::record_block_src(
            self.fcx.func,
            exit.exit_block,
            exit_at,
            self.cx.ssa_line_rows,
        );
        let mut relocs = EarlyRelocs {
            extern_data_names: self.fcx.extern_data_names,
            data_fixups: self.cx.data_fixups,
            user_extern_data_refs: self.cx.user_extern_data_refs,
        };
        let emitted = emit_early_return(
            self.cx.code,
            exit,
            self.fcx.frame.fixed_regs,
            Some(&mut relocs),
        );
        debug_assert!(emitted, "the return fit its temporaries at planning");
        for &site in &sites.to_exit {
            if !patch_early_branch(self.cx.code, site, exit_at, self.early_far) {
                return false;
            }
        }
        self.cx.early_returns.push(super::EarlyReturn {
            begin: begin as u32,
            frame: (frame - begin) as u32,
            exit: (exit_at - begin) as u32,
        });
        true
    }

    /// Record the epilogue from `start` to the `ret` or tail call's `b` just
    /// emitted, one step per instruction before it.
    fn record_exit(&mut self, start: usize, steps: Vec<super::A64Step>) -> Emit {
        if (self.cx.code.len() - 4 - start) / 4 != steps.len() {
            return Err(Unsupported::new(
                "internal compiler error: the epilogue's unwind steps do not describe its \
                 instructions",
            ));
        }
        self.exits.push(super::A64Exit {
            at: (start - self.snapshot.code) as u32,
            steps,
        });
        Ok(())
    }

    /// Mark the owner of every conditional branch whose displacement does
    /// not fit its field. Returns whether the far set grew.
    fn mark_far_branches(&mut self) -> bool {
        let mut grew = false;
        for fx in &self.branch_fixups {
            let (Some(owner), Some(_)) = (fx.owner, fx.kind.inverted()) else {
                continue;
            };
            let rel = self.block_offsets[fx.target as usize] as i64 - fx.site as i64;
            let fits = i32::try_from(rel / 4).is_ok_and(|imm| fx.kind.word(imm).is_some());
            if !fits {
                self.far_cond[owner as usize] = true;
                grew = true;
            }
        }
        grew
    }

    /// Discard everything this function emitted and queued, and return `e`
    /// as the emit's result.
    fn rollback<T>(&mut self, e: Unsupported) -> Emit<T> {
        self.restore_outputs();
        Err(e)
    }

    /// Return every output table to its state at function entry.
    fn restore_outputs(&mut self) {
        let s = &self.snapshot;
        self.cx.code.truncate(s.code);
        self.fixups.truncate(s.fixups);
        self.cx.plt_call_fixups.truncate(s.plt_call_fixups);
        self.cx.data_fixups.truncate(s.data_fixups);
        self.cx
            .user_extern_data_refs
            .truncate(s.user_extern_data_refs);
        self.cx
            .asm_extern_call_sites
            .truncate(s.asm_extern_call_sites);
        self.cx.asm_sym_fixups.truncate(s.asm_sym_fixups);
        self.cx.asm_sections.restore(&s.asm_sections);
        self.cx.pending_func_fixups.truncate(s.pending_func_fixups);
        self.cx.tls_index_fixups.truncate(s.tls_index_fixups);
        self.cx.elf_tpoff_fixups.truncate(s.elf_tpoff_fixups);
        self.macho_tlv_fixups.truncate(s.macho_tlv_fixups);
        self.macho_tlv_descriptors.truncate(s.macho_tlv_descriptors);
        self.cx.ssa_line_rows.truncate(s.ssa_line_rows);
        self.cx.placed.truncate(s.placed);
        self.cx.text_data_ranges.truncate(s.text_data_ranges);
        *self.cx.text_align = s.text_align;
        self.asm_text_labels.truncate(s.asm_text_labels);
        self.asm_section_text_refs.truncate(s.asm_section_text_refs);
        self.cx.early_returns.truncate(s.early_returns);
        self.cx.seh_rows.truncate(s.seh_rows);
        *self.text_map_state = s.text_map_state;
    }

    fn align_stream(&mut self) {
        a64_align_asm_stream(self.cx.code, self.cx.text_data_ranges, self.text_map_state);
    }

    fn patch_word(&mut self, site: usize, insn: Insn) {
        patch(self.cx.code, site, insn);
    }

    /// Queue a branch of `block_idx`'s terminator and emit its placeholder.
    fn emit_branch(&mut self, block_idx: usize, target: BlockId, kind: LocalBranchKind) {
        self.branch_fixups.push(BranchFixup {
            site: self.cx.code.len(),
            target,
            kind,
            owner: Some(block_idx as BlockId),
        });
        let placeholder = kind.word(0).expect("a zero displacement fits every form");
        emit(self.cx.code, placeholder);
    }

    /// The conditional branch of `block_idx`'s terminator: `kind` itself,
    /// or where [`Self::mark_far_branches`] found the target out of its
    /// reach, the inverted test over a `B`.
    fn emit_cond(&mut self, block_idx: usize, target: BlockId, kind: LocalBranchKind) {
        match kind.inverted() {
            Some(skip) if self.far_cond[block_idx] => {
                let over_b = skip.word(2).expect("two words fit every form");
                emit(self.cx.code, over_b);
                self.emit_branch(block_idx, target, LocalBranchKind::B);
            }
            _ => self.emit_branch(block_idx, target, kind),
        }
    }

    /// Reach where an edge to `target` lands from the end of `block_idx`:
    /// nothing when its code runs into it, the plan's repeat of a small
    /// test, else a `B`.
    fn branch_unless_next(&mut self, block_idx: usize, target: BlockId) -> Emit {
        if self.plan.falls_into(block_idx, target) {
            return Ok(());
        }
        if let Some(h) = self.plan.repeated_at(block_idx, target) {
            return self.emit_repeat(block_idx, h);
        }
        let target = self.plan.resolve(target);
        self.emit_branch(block_idx, target, LocalBranchKind::B);
        Ok(())
    }

    /// GNU C computed goto: `br` through the address `Inst::BlockAddr`
    /// materialized.
    fn emit_goto_indirect(&mut self, target: super::super::ir::ValueId) -> Emit {
        let FnCtx {
            alloc,
            frame,
            scratch,
            ..
        } = self.fcx;
        let tplace = place_of(alloc, target);
        let Some(rt) = materialize_int(self.cx.code, tplace, scratch.primary, frame) else {
            return self.rollback(bail("GotoIndirect: target Place not int", target, tplace));
        };
        emit(self.cx.code, enc_br(rt));
        Ok(())
    }

    /// The instructions of block `h` and its branch, as the end of
    /// `block_idx`. A conditional's one arm is what this code runs into, so
    /// the branch closes it. A decided test goes, with what only it reads.
    fn emit_repeat(&mut self, block_idx: usize, h: BlockId) -> Emit {
        let block = &self.fcx.func.blocks[h as usize];
        let decided = self.plan.decided_at(block_idx);
        for v in block.inst_range.clone() {
            if decided.is_none() || !self.plan.is_test_only(v) {
                self.emit_block_inst(block, v)?;
            }
        }
        self.align_stream();
        if let Some(arm) = decided {
            return self.branch_unless_next(block_idx, arm);
        }
        match block.terminator {
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => self.emit_cond_branch(block_idx, h as usize, cond, target, fall_through, true),
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => self.emit_cond_branch(block_idx, h as usize, cond, target, fall_through, false),
            Terminator::GotoIndirect { target } => self.emit_goto_indirect(target),
            _ => unreachable!("the plan repeats a conditional or an indirect branch"),
        }
    }

    /// The landing pad, patchable-entry NOPs, the test of the early return,
    /// return-address signing and the prologue, with the unwind step of each
    /// instruction the function's record covers. A naked function's
    /// inline-asm body is the whole function, so it takes only the NOPs.
    fn emit_entry(&mut self) -> Emit {
        use super::A64Step as S;
        let FnCtx {
            func,
            alloc,
            frame,
            abi,
            ..
        } = self.fcx;
        let signs = signs_return_address(func, frame, alloc, abi);
        self.unwind.clear();
        self.exits.clear();
        self.saves.clear();
        if !func.is_naked {
            // The entry pays any realignment a preceding body left owing and
            // keeps the offset it was placed at, as a label does.
            self.align_stream();
            // A function entry is reachable by `BLR` and by a `BR` through
            // x16/x17, so it takes a `BTI C`; `PACIASP` accepts both BTYPEs
            // itself and stands in for the pad where it is the first
            // instruction.
            let pad = self.entry.nops_after > 0 || !signs || self.early_exit.is_some();
            if abi.hardening.bti && pad {
                emit(self.cx.code, super::encode::BTI_C);
                self.unwind.push(S::Nop);
            }
        }
        let mut from = self.snapshot.code;
        // The `-fpatchable-function-entry` NOPs follow the landing pad and
        // precede the rest of the entry.
        for _ in 0..self.entry.nops_after {
            emit(self.cx.code, super::encode::NOP);
            self.unwind.push(S::Nop);
        }
        if let Some(exit) = &self.early_exit {
            super::ssa::emit_common::record_test_src(
                func,
                exit.test_block,
                self.cx.code.len(),
                self.cx.ssa_line_rows,
            );
            let mut relocs = EarlyRelocs {
                extern_data_names: self.fcx.extern_data_names,
                data_fixups: self.cx.data_fixups,
                user_extern_data_refs: self.cx.user_extern_data_refs,
            };
            let sites = emit_early_test(
                self.cx.code,
                exit,
                self.early_far,
                self.fcx.frame.fixed_regs,
                Some(&mut relocs),
            );
            debug_assert!(sites.is_some(), "the test fit its temporaries at planning");
            let sites = sites.unwrap_or_default();
            if exit.predicted {
                super::ssa::emit_common::record_block_src(
                    self.fcx.func,
                    exit.exit_block,
                    self.cx.code.len(),
                    self.cx.ssa_line_rows,
                );
                let emitted = emit_early_return(
                    self.cx.code,
                    exit,
                    self.fcx.frame.fixed_regs,
                    Some(&mut relocs),
                );
                debug_assert!(emitted, "the return fit its temporaries at planning");
            }
            let frame_at = self.cx.code.len();
            for &site in &sites.to_frame {
                let reached = patch_early_branch(self.cx.code, site, frame_at, false);
                debug_assert!(reached, "the frame path follows the early test");
            }
            self.early_site = (sites, frame_at);
            // The record covers the frame path, which starts here.
            self.unwind.clear();
            from = self.cx.code.len();
        }
        let mut described = None;
        if !func.is_naked {
            if signs {
                emit(self.cx.code, super::encode::pac_pair(abi.hardening).0);
                self.unwind.push(S::PacSignLr);
                described = Some(self.cx.code.len());
            }
            // str x30, [x18], #8. Save the signed value when PAC is
            // enabled so the shadow copy is authenticated on the way out.
            if shadows_lr(func, frame, alloc, abi) {
                use super::encode::{STR_X, enc_mem};
                emit(
                    self.cx.code,
                    enc_mem(STR_X, 30, Reg::X18, STR_X.post_indexed(8).unwrap()),
                );
                self.unwind.push(S::ShadowLr);
                described = Some(self.cx.code.len());
            }
            let framed = emit_prologue(
                self.cx.code,
                func,
                alloc,
                frame,
                abi,
                self.cx.user_extern_data_refs,
                (&mut self.unwind, &mut self.saves),
            );
            described = framed.or(described);
        }
        super::ssa::emit_common::record_post_prologue_pc(
            func,
            self.cx.prologue_native,
            self.cx.code.len(),
        );
        self.cx.code.begin_body();
        // A frameless function's record states no prologue; otherwise one
        // step describes each instruction up to where the frame is set.
        match described {
            None => self.unwind.clear(),
            Some(end) if (end - from) / 4 == self.unwind.len() => {}
            Some(_) => {
                return Err(Unsupported::new(
                    "internal compiler error: the prologue's unwind steps do not describe its \
                     instructions",
                ));
            }
        }
        Ok(())
    }

    /// Place the integer reads opening the entry block
    /// (`emit_common::entry_read_run`) from their argument registers into
    /// the allocator's homes as one parallel copy, so no home clobbers a
    /// later parameter's incoming register. Applies only when the homes are
    /// distinct; otherwise, and for every other read, `emit_inst` places
    /// each at its position, where the allocator's incoming-register forbid
    /// keeps its source intact (`param-shuffle-clobber` in
    /// `verify_allocation`).
    fn place_int_params(&mut self) -> Emit {
        let FnCtx {
            func,
            alloc,
            frame,
            scratch,
            param_plan,
            ..
        } = self.fcx;
        let mut moves: Vec<PlaceMove> = Vec::new();
        let mut vids: Vec<usize> = Vec::new();
        let mut homes: Vec<Place> = Vec::new();
        for vid in super::ssa::emit_common::entry_read_run(func, &alloc.use_counts) {
            let inst = &func.insts[vid];
            let (Inst::ParamRef { kind, .. } | Inst::ParamPart { kind, .. }) = inst else {
                continue;
            };
            let v = vid as super::super::ir::ValueId;
            if super::ssa::emit_common::is_dead_pure(func, v, alloc) {
                continue;
            }
            let dst = place_of(alloc, vid as u32);
            if !matches!(dst, Place::IntReg(_) | Place::Spill(_)) {
                continue;
            }
            // A stack-passed integer parameter has no register source and
            // stays on the per-inst home-cell path.
            let Some((false, src)) = super::ssa::reg_alloc::incoming_reg(param_plan, inst) else {
                continue;
            };
            moves.push(PlaceMove {
                src: Place::IntReg(src),
                dst,
                ext: param_entry_ext(*kind, v, alloc),
            });
            vids.push(vid);
            homes.push(dst);
        }
        if moves.is_empty() || !homes_distinct(&homes) {
            return Ok(());
        }
        let code = &mut *self.cx.code;
        schedule_place_moves(code, &mut moves, frame, scratch.primary, scratch.secondary)?;
        for vid in vids {
            self.prebatched[vid] = true;
        }
        Ok(())
    }

    /// The floating-point counterpart of [`Self::place_int_params`]: the
    /// FP scratch breaks cycles in the d-register bank.
    fn place_fp_params(&mut self) {
        let FnCtx {
            func,
            alloc,
            frame,
            param_plan,
            ..
        } = self.fcx;
        let mut fp_moves: Vec<(Place, Place, crate::badc_codegen::ssa::reg_alloc::VecWidth)> =
            Vec::new();
        let mut fp_vids: Vec<usize> = Vec::new();
        let mut fp_homes: Vec<Place> = Vec::new();
        for vid in super::ssa::emit_common::entry_read_run(func, &alloc.use_counts) {
            let inst = &func.insts[vid];
            let (Inst::ParamRef { kind, .. } | Inst::ParamPart { kind, .. }) = inst else {
                continue;
            };
            if !matches!(
                kind,
                LoadKind::F32 | LoadKind::F64 | LoadKind::V128 | LoadKind::SveVector
            ) {
                continue;
            }
            if super::ssa::emit_common::is_dead_pure(func, vid as super::super::ir::ValueId, alloc)
            {
                continue;
            }
            let dst = place_of(alloc, vid as u32);
            if !matches!(dst, Place::FpReg(_) | Place::Spill(_)) {
                continue;
            }
            let Some((true, src)) = super::ssa::reg_alloc::incoming_reg(param_plan, inst) else {
                continue;
            };
            fp_moves.push((
                Place::FpReg(src),
                dst,
                crate::badc_codegen::ssa::reg_alloc::VecWidth::of_load(*kind),
            ));
            fp_vids.push(vid);
            fp_homes.push(dst);
        }
        if fp_moves.is_empty() || !homes_distinct(&fp_homes) {
            return;
        }
        super::ssa::emit_common::schedule_fp_place_moves(
            &super::ssa::emit_common::Aarch64Backend::default(),
            self.cx.code,
            &mut fp_moves,
            frame,
            frame.fp_scratch[1],
            frame.fp_scratch[0],
        );
        for vid in fp_vids {
            self.prebatched[vid] = true;
        }
    }

    /// The predicate counterpart of [`Self::place_int_params`], which the
    /// allocation of the P file, blind to p0-p3 at entry, always takes.
    fn place_pred_params(&mut self) -> Emit {
        let FnCtx {
            func,
            alloc,
            frame,
            param_plan,
            ..
        } = self.fcx;
        if func.sve_pcs.is_none() {
            return Ok(());
        }
        match super::sve::place_pred_params(self.cx.code, func, alloc, frame, param_plan) {
            Ok(placed) => {
                for vid in placed {
                    self.prebatched[vid] = true;
                }
                Ok(())
            }
            Err(e) => self.rollback(e),
        }
    }

    /// Walk the blocks in layout order: each block's landing pad,
    /// instructions, phi moves and terminator.
    fn emit_blocks(&mut self) -> Emit {
        let FnCtx {
            func,
            alloc,
            frame,
            scratch,
            abi,
            ..
        } = self.fcx;
        self.seh_placed.clear();
        // Blocks a `BR` can reach take a `BTI J` at their head, ahead of
        // the offset every branch fixup resolves to.
        let bti_targets = if abi.hardening.bti {
            self.plan.landing_pads(func)
        } else {
            alloc::collections::BTreeSet::new()
        };
        let entry_has_preds = super::ssa::emit_common::entry_has_predecessor(func);
        for (block_idx, block) in func.blocks.iter().enumerate() {
            if self.plan.is_skipped(block_idx) {
                #[cfg(debug_assertions)]
                self.assert_emits_nothing(block_idx)?;
                continue;
            }
            if self.plan.is_dead(block_idx) {
                continue;
            }
            let bti = bti_targets.contains(&(block_idx as BlockId));
            if bti {
                self.align_stream();
            }
            self.block_offsets[block_idx] = self.cx.code.len();
            if !(block_idx == 0 && !entry_has_preds && !bti && !func.has_seh()) {
                self.cx.code.begin_block();
            }
            self.cx.code.label_block(block_idx as u32);
            if func.has_seh() {
                self.seh_placed
                    .push((block_idx as BlockId, self.cx.code.len()));
            }
            // A `__try` handler is entered with sp where the exception left
            // it: the prologue's sp, realigned as the prologue realigns it.
            if func.is_seh_target(block_idx as BlockId) {
                restore_dynamic_sp(self.cx.code, frame);
                super::sve::emit_vl_region(self.cx.code, frame);
                if frame.realign_align > 0 {
                    emit_realign_sp(self.cx.code, frame);
                }
            }
            super::ssa::emit_common::record_block_start_pc(
                block_idx,
                block.start_pc,
                self.cx.placed,
                self.cx.code.len(),
            );
            if bti {
                emit(self.cx.code, super::encode::BTI_J);
            }
            self.tail_call = self.tail_calls[block_idx];
            let saves = &alloc.loop_saves;
            let b = block_idx as BlockId;
            for s in saves.loads_at_start_of(b) {
                call_save(self.cx.code, frame, s, false);
            }
            for s in saves.stores_at_start_of(b) {
                call_save(self.cx.code, frame, s, true);
            }
            for v in block.inst_range.clone() {
                if self.plan.lowers(block_idx, v) {
                    self.emit_block_inst(block, v)?;
                }
            }
            // The phi moves and the terminator are instructions, except for
            // a naked function's synthetic return, which emits nothing.
            if !(func.is_naked && matches!(block.terminator, Terminator::Return(_))) {
                self.align_stream();
            }
            // A loop's saves go ahead of the moves into its header's phis,
            // which may take the saved registers.
            for s in saves.stores_at(b) {
                call_save(self.cx.code, frame, s, true);
            }
            if let Err(e) = emit_phi_predecessor_moves(
                self.cx.code,
                block_idx as super::super::ir::BlockId,
                func,
                alloc,
                scratch,
                frame,
                &mut self.literals,
            ) {
                return self.rollback(e);
            }
            for s in saves.loads_at_end_of(b) {
                call_save(self.cx.code, frame, s, false);
            }
            self.emit_terminator(block_idx, block)?;
        }
        self.seh_body_end = self.cx.code.len();
        // A block left out stands where its edges land, for every reader of
        // the offsets.
        for b in 0..func.blocks.len() {
            if self.plan.is_skipped(b) {
                self.block_offsets[b] =
                    self.block_offsets[self.plan.resolve(b as BlockId) as usize];
            }
        }
        Ok(())
    }

    /// The code between a call that a panic leaves and the cleanup: the stack pointer and the
    /// registers that the call would have reloaded.
    fn emit_landings(&mut self) {
        let FnCtx { alloc, frame, .. } = self.fcx;
        for i in 0..self.landings.len() {
            let landing = &self.landings[i];
            let (saves, is_lowered) = (landing.saves(alloc), landing.is_lowered);
            if saves.is_empty() && !is_lowered {
                continue;
            }
            let cleanup = self.plan.resolve(landing.cleanup);
            self.align_stream();
            self.landings[i].before = Some(self.cx.code.len());
            self.cx.code.begin_block();
            if is_lowered {
                restore_dynamic_sp(self.cx.code, frame);
                if frame.realign_align > 0 {
                    emit_realign_sp(self.cx.code, frame);
                }
            }
            for s in saves {
                call_save(self.cx.code, frame, s, false);
            }
            self.emit_branch(0, cleanup, LocalBranchKind::B);
        }
    }

    /// A block the plan leaves out writes nothing when lowered: its
    /// instructions, then the moves of its outgoing edge.
    #[cfg(debug_assertions)]
    fn assert_emits_nothing(&mut self, block_idx: usize) -> Emit {
        let FnCtx {
            func,
            alloc,
            frame,
            scratch,
            ..
        } = self.fcx;
        let block = &func.blocks[block_idx];
        let (code, fixups) = (self.cx.code.len(), self.branch_fixups.len());
        let rows = self.cx.ssa_line_rows.len();
        for v in block.inst_range.clone() {
            self.emit_block_inst(block, v)?;
        }
        if let Err(e) = emit_phi_predecessor_moves(
            self.cx.code,
            block_idx as BlockId,
            func,
            alloc,
            scratch,
            frame,
            &mut self.literals,
        ) {
            return self.rollback(e);
        }
        assert!(
            self.cx.code.len() == code && self.branch_fixups.len() == fixups,
            "block {block_idx} of `{}` is left out of the code but lowers to bytes",
            func.name
        );
        // The rows its instructions recorded describe no code.
        self.cx.ssa_line_rows.truncate(rows);
        Ok(())
    }

    /// Lower instruction `v` of `block`, or skip it: a pure value nobody
    /// reads produces no code, and a `ParamRef` the entry batch placed is
    /// done.
    fn emit_block_inst(
        &mut self,
        block: &super::super::ir::Block,
        v: super::super::ir::ValueId,
    ) -> Emit {
        let FnCtx { func, alloc, .. } = self.fcx;
        let inst = &func.insts[v as usize];
        let place = place_of(alloc, v);
        self.cx.code.begin_instruction();
        if super::ssa::emit_common::inst_emits_nothing(func, v, alloc) {
            return Ok(());
        }
        // The terminator lowers the tail call.
        if self.tail_call.is_some_and(|t| t.pc == v as usize) {
            return Ok(());
        }
        if self.prebatched[v as usize]
            || self.lane_mem[v as usize]
            || self.post_index[v as usize] == Some(PostIndex::Step)
        {
            debug_assert!(
                self.flag_steps[v as usize].is_none(),
                "another instruction performs v{v}, whose flags a branch reads"
            );
            return Ok(());
        }
        // An inline-asm block takes the mapping state itself.
        if !matches!(inst, Inst::InlineAsm { .. }) {
            self.align_stream();
        }
        super::ssa::emit_common::record_inst_src(
            func,
            v,
            self.cx.code.len(),
            self.cx.ssa_line_rows,
        );
        // The forms that resolve against this function's block layout or
        // read-only data are lowered here, where the fixup tables live.
        if let Inst::BlockAddr(tb) = inst {
            return self.emit_block_addr(v, place, *tb);
        }
        if let (Inst::Imm(bits), Place::FpReg(d)) = (inst, place)
            && !alloc.imm_held(v)
        {
            let (x, single) = (self.fcx.scratch.primary, func.is_f32(v));
            let literals = &mut self.literals;
            emit_fp_imm(self.cx.code, d, *bits as u64, single, x, literals);
            return Ok(());
        }
        if let Inst::VecConst { bits, bytes } = inst {
            let to = (place, self.fcx.frame, self.fcx.scratch);
            return emit_vec_const(self.cx.code, (*bits, *bytes), to, &mut self.literals);
        }
        if let Inst::InlineAsm { asm, args } = inst
            && let Terminator::AsmGoto { table } = block.terminator
            && cfg!(feature = "inline-asm")
        {
            return self.emit_asm_goto(asm, args, v, table);
        }
        let data_fixups_pre_inst = self.cx.data_fixups.len();
        let saves = (alloc.call_saves)
            .binary_search_by_key(&v, |&(site, _)| site)
            .map_or(&[][..], |i| alloc.call_saves[i].1.as_slice());
        for s in saves.iter().filter(|s| !s.stored) {
            call_save(self.cx.code, self.fcx.frame, s, true);
        }
        let fused = emit_lane_memory(self.cx.code, inst, &self.lane_mem, place, &self.fcx)
            .or_else(|| emit_post_indexed(self.cx.code, v, &self.post_index, &self.fcx))
            .or_else(|| super::mem::emit_memory_pair(self.cx.code, v, &self.mem_pairs))
            .or_else(|| emit_flag_step(self.cx.code, v, &self.flag_steps, &self.fcx));
        let lowered = fused.unwrap_or_else(|| {
            emit_inst(
                self.cx,
                inst,
                v,
                place,
                &self.fcx,
                self.fixups,
                self.macho_tlv_fixups,
                self.macho_tlv_descriptors,
                &mut self.deferred_regions,
                self.text_map_state,
                self.asm_text_labels,
                self.asm_section_text_refs,
                &mut self.binary128_calls,
            )
        });
        if let Err(e) = lowered {
            #[cfg(feature = "codegen_test")]
            if std::env::var("BADC_DUMP_SSA").is_ok() {
                eprintln!(
                    "ssa emit: bailed on inst v{v}: {:?} (place {:?})",
                    inst, place,
                );
            }
            return self.rollback(e);
        }
        for s in saves {
            call_save(self.cx.code, self.fcx.frame, s, false);
        }
        // An `Inst::ImmData` naming a cross-TU object replaces its unit-local
        // `.data` fixup with a named reference, so the ET_REL writer emits an
        // undefined-data symbol and a relocation against it.
        if let Inst::ImmData(_) = inst
            && let Some(name) = self.fcx.extern_data_names.get(&v)
            && self.cx.data_fixups.len() > data_fixups_pre_inst
        {
            let popped = self.cx.data_fixups.pop().unwrap();
            self.cx
                .user_extern_data_refs
                .push(super::UserExternDataRef {
                    instr_offset: popped.instr_offset,
                    symbol_name: name.clone(),
                    direct_pcrel: None,
                    import_slot: false,
                });
        }
        self.cx.record_addresses(self.fcx.extern_data_names);
        Ok(())
    }

    /// GNU C `&&label`: an `ADR rd, .` placeholder, patched against the block's
    /// final offset by [`Self::patch_block_addrs`].
    fn emit_block_addr(
        &mut self,
        v: super::super::ir::ValueId,
        place: Place,
        target: BlockId,
    ) -> Emit {
        let FnCtx { frame, scratch, .. } = self.fcx;
        let Some(rd) = int_or_spill_scratch(place, scratch) else {
            return self.rollback(bail("BlockAddr: dst not int reg / spill", v, place));
        };
        let code = &mut *self.cx.code;
        let adr_site = code.len();
        emit(code, enc_adr(rd, 0));
        self.block_addr_fixups.push((adr_site, target, rd));
        store_spilled_int(code, frame, place, rd);
        Ok(())
    }

    /// `asm goto`: the label branches patch against block offsets through
    /// this function's fixup lists, which `emit_inst` has no access to.
    fn emit_asm_goto(
        &mut self,
        asm: &super::super::ir::AsmBlock,
        args: &[u32],
        site: super::super::ir::ValueId,
        table: u32,
    ) -> Emit {
        let FnCtx {
            func,
            alloc,
            frame,
            name2entpc,
            extern_data_names,
            data_syms,
            target,
            ..
        } = self.fcx;
        let lowered = emit_inline_asm_aarch64(
            self.cx.code,
            asm,
            args,
            site,
            func,
            alloc,
            frame,
            self.fixups,
            name2entpc,
            extern_data_names,
            data_syms,
            target.binary_format(),
            self.cx.asm_sections,
            self.cx.asm_extern_call_sites,
            self.cx.asm_sym_fixups,
            &mut self.deferred_regions,
            self.cx.text_data_ranges,
            self.cx.text_align,
            self.cx.data_fixups,
            self.cx.pending_func_fixups,
            self.cx.user_extern_data_refs,
            self.text_map_state,
            self.asm_text_labels,
            self.asm_section_text_refs,
            self.cx.asm_warnings,
            Some(AsmGotoCtxA64 {
                row: &func.jump_tables[table as usize],
                branch_fixups: &mut self.branch_fixups,
                direct_goto: &mut self.direct_goto_branches,
            }),
        );
        if let Err(e) = lowered {
            return self.rollback(e);
        }
        Ok(())
    }

    fn emit_terminator(&mut self, block_idx: usize, block: &super::super::ir::Block) -> Emit {
        super::ssa::emit_common::record_term_src(
            self.fcx.func,
            block,
            self.tail_call.as_ref().map(|t| t.pc),
            self.cx.code.len(),
            self.cx.ssa_line_rows,
        );
        let FnCtx {
            func,
            alloc,
            frame,
            scratch,
            abi,
            imports,
            ..
        } = self.fcx;
        if let Some(arm) = self.plan.entry_jump(block_idx) {
            return self.branch_unless_next(block_idx, arm);
        }
        match block.terminator {
            // A naked function's inline-asm body provides its own return.
            Terminator::Return(_) if func.is_naked => {}
            Terminator::Return(_) if self.tail_call.is_some() => {
                let tail = self.tail_call.take().expect("tail call");
                let mut steps = Vec::new();
                let start = emit_tail_call(
                    self.cx.code,
                    tail,
                    &self.fcx,
                    self.fixups,
                    self.cx.plt_call_fixups,
                    self.cx.asm_extern_call_sites,
                    self.cx.user_extern_data_refs,
                    Some(&mut steps),
                )?;
                self.cx.record_addresses(self.fcx.extern_data_names);
                return self.record_exit(start, steps);
            }
            Terminator::Return(v) => {
                let mut steps = Vec::new();
                let start = emit_return(
                    self.cx.code,
                    v,
                    alloc,
                    frame,
                    scratch,
                    func,
                    abi,
                    self.cx.asm_extern_call_sites,
                    self.cx.user_extern_data_refs,
                    Some(&mut steps),
                )?;
                return self.record_exit(start, steps);
            }
            Terminator::Jmp(t) => {
                return self.branch_unless_next(block_idx, t);
            }
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => {
                return self.emit_cond_branch(
                    block_idx,
                    block_idx,
                    cond,
                    target,
                    fall_through,
                    true,
                );
            }
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => {
                return self.emit_cond_branch(
                    block_idx,
                    block_idx,
                    cond,
                    target,
                    fall_through,
                    false,
                );
            }
            Terminator::GotoIndirect { target } => return self.emit_goto_indirect(target),
            Terminator::JumpTable { idx, table } => return self.emit_jump_table(idx, table),
            // The label branches were lowered inside the `Inst::InlineAsm`;
            // only the fall-through edge (row entry 0) is emitted here.
            Terminator::AsmGoto { table } => {
                let fall = func.jump_tables[table as usize][0];
                return self.branch_unless_next(block_idx, fall);
            }
            Terminator::Invoke { normal, cleanup } => {
                let start = self.block_offsets[block_idx];
                let landing = super::ssa::emit_common::OpenLanding::of(
                    func,
                    block,
                    cleanup,
                    self.cx.code,
                    start,
                );
                self.landings.extend(landing);
                return self.branch_unless_next(block_idx, normal);
            }
            // Tail-jump through the GOT-patched trampoline; the writer fills
            // the adrp / ldr immediates once the target's RVA is final.
            Terminator::TailExt(binding_idx) => {
                let Some(import_index) = imports.index_of_binding(binding_idx) else {
                    return self.rollback(unsupported("TailExt: no import slot for binding"));
                };
                super::encode::emit_got_tail_jump(
                    self.cx.code,
                    self.cx.plt_call_fixups,
                    import_index,
                    self.fcx.long_calls,
                );
            }
            // Sealed after a noreturn call (C11 6.7.4p8): a trap, so a
            // mis-marked returning call faults rather than falling into the
            // next block.
            Terminator::Unreachable => {
                if !super::ssa::emit_common::block_ends_in_trap(func, block) {
                    emit(self.cx.code, super::encode::enc_brk(1));
                }
            }
        }
        Ok(())
    }

    /// `Bz` (`negate`) and `Bnz`: a `B.cond` off the fused comparison's
    /// flags, else a `CBZ` / `CBNZ` on the condition's 64-bit bit pattern.
    /// An FP-placed condition is read through `fmov x, d` for that.
    fn emit_cond_branch(
        &mut self,
        block_idx: usize,
        owner: usize,
        cond: super::super::ir::ValueId,
        target: BlockId,
        fall_through: BlockId,
        negate: bool,
    ) -> Emit {
        use super::ssa::block_plan::CondShape;
        let FnCtx {
            func,
            alloc,
            frame,
            scratch,
            ..
        } = self.fcx;
        let (target, fall_through, negate) =
            match self
                .plan
                .cond_shape(block_idx, owner, target, fall_through, negate)
            {
                CondShape::Jump(t) => return self.branch_unless_next(block_idx, t),
                CondShape::Branch {
                    taken,
                    other,
                    negate,
                } => (taken, other, negate),
            };
        let owner_block = &func.blocks[owner];
        if let Some(bcc) = flag_step_cond(&self.flag_steps, owner_block, cond, negate) {
            self.emit_cond(block_idx, target, LocalBranchKind::Bcc(bcc));
            return self.branch_unless_next(block_idx, fall_through);
        }
        if let Some((value, bit, invert)) = fused_bit_test(alloc, cond) {
            let place = place_of(alloc, value);
            let Some(rt) = materialize_int(self.cx.code, place, scratch.primary, frame) else {
                return self.rollback(bail("Bz/Bnz: tested value Place not int", value, place));
            };
            let kind = if negate ^ invert {
                LocalBranchKind::Tbz(rt, bit)
            } else {
                LocalBranchKind::Tbnz(rt, bit)
            };
            self.emit_cond(block_idx, target, kind);
            return self.branch_unless_next(block_idx, fall_through);
        }
        if let Some(bcc) = fused_branch_cond(func, alloc, cond, negate) {
            self.emit_cond(block_idx, target, LocalBranchKind::Bcc(bcc));
            return self.branch_unless_next(block_idx, fall_through);
        }
        if let Some((first, second)) = fused_branch_cond_pair(func, alloc, cond, negate) {
            self.emit_cond(block_idx, target, LocalBranchKind::Bcc(first));
            self.emit_cond(block_idx, target, LocalBranchKind::Bcc(second));
            return self.branch_unless_next(block_idx, fall_through);
        }
        let cond_place = place_of(alloc, cond);
        let rt = if let Place::FpReg(dr) = cond_place {
            emit(self.cx.code, enc_fmov_d_to_x(scratch.primary, dr));
            scratch.primary
        } else {
            match materialize_int(self.cx.code, cond_place, scratch.primary, frame) {
                Some(r) => r,
                None => {
                    return self.rollback(bail("Bz/Bnz: cond Place not int", cond, cond_place));
                }
            }
        };
        let low_word = func.low_word_tests.get(owner).copied().unwrap_or(false);
        let kind = match (negate, low_word) {
            (true, false) => LocalBranchKind::Cbz(rt),
            (false, false) => LocalBranchKind::Cbnz(rt),
            (true, true) => LocalBranchKind::CbzW(rt),
            (false, true) => LocalBranchKind::CbnzW(rt),
        };
        self.emit_cond(block_idx, target, kind);
        self.branch_unless_next(block_idx, fall_through)
    }

    /// Table dispatch through the read-only blob: image output reads a
    /// 32-bit table-relative entry and adds the base back; relocatable
    /// output loads an 8-byte absolute entry. The bounds check preceding
    /// the terminator proves the index in range.
    fn emit_jump_table(&mut self, idx: super::super::ir::ValueId, table: u32) -> Emit {
        let FnCtx {
            alloc,
            frame,
            scratch,
            ..
        } = self.fcx;
        let iplace = place_of(alloc, idx);
        let Some(rt) = materialize_int(self.cx.code, iplace, scratch.primary, frame) else {
            return self.rollback(bail("JumpTable: idx Place not int", idx, iplace));
        };
        // rt is never scratch.secondary, so the table base cannot alias it; the
        // writer patches the adrp+add pair (RodataAddrFixup).
        let code = &mut *self.cx.code;
        let tbl = scratch.secondary;
        let addr_site = code.len();
        emit(code, enc_adrp(tbl, 0));
        emit(code, enc_add_imm(tbl, tbl, 0));
        if self.abs_jump_tables {
            emit(code, enc_ldr_reg_lsl3(tbl, tbl, rt, IndexExt::None));
        } else {
            emit(
                code,
                enc_ldrsw_reg_lsl2(scratch.primary, tbl, rt, IndexExt::None),
            );
            emit(code, enc_add_reg(tbl, tbl, scratch.primary));
        }
        emit(code, enc_br(tbl));
        self.jump_table_fixups.push((addr_site, table));
        Ok(())
    }

    /// Resolve everything that waited on the block layout.
    fn resolve_layout(&mut self) -> Emit {
        self.patch_block_addrs()?;
        let func = self.fcx.func;
        // Static-initializer slots holding one of this function's label
        // addresses, for the object writers to relocate against.
        for r in &func.label_data_relocs {
            self.cx.label_relocs.push(super::LabelReloc {
                data_offset: r.data_offset,
                text_offset: self.block_offsets[r.block as usize] as u64,
            });
        }
        // `asm goto` section fields (`.long %l0 - .`) take the label block's
        // final text offset; the entry snapshot scopes the rewrite to this
        // function's relocs.
        crate::badc_codegen::asm::resolve_asm_goto_relocs(
            self.cx.asm_sections.relocs_mut(),
            &self.snapshot.asm_sections,
            &|bid| self.block_offsets[bid as usize],
        );
        self.append_deferred_regions()?;
        if let Some(calls) = self.binary128_calls.take().filter(|c| !c.is_empty()) {
            self.align_stream();
            super::binary128::emit_helpers(self.cx.code, self.fcx.frame, &calls)?;
        }
        self.patch_direct_goto_branches()?;
        self.patch_branch_fixups()?;
        self.materialize_jump_tables();
        self.materialize_literals();
        Ok(())
    }

    /// Hand each load of a literal to the unit's pool. Past the last bail
    /// site, like the tables.
    fn materialize_literals(&mut self) {
        for literal in core::mem::take(&mut self.literals) {
            self.rodata.literals.load(literal, AddrPart::Whole);
        }
    }

    /// Patch each `&&label` ADR against its block's final offset.
    fn patch_block_addrs(&mut self) -> Emit {
        for (site, target_block, rd) in core::mem::take(&mut self.block_addr_fixups) {
            let rel = self.block_offsets[target_block as usize] as i64 - site as i64;
            // ADR has a signed 21-bit byte immediate (+/-1 MiB).
            if !(-(1 << 20)..(1 << 20)).contains(&rel) {
                return self.rollback(unsupported("BlockAddr: ADR target out of +/-1MiB range"));
            }
            self.patch_word(site, enc_adr(rd, rel as i32));
        }
        Ok(())
    }

    /// Append each `.subsection` replacement after the body, out of the
    /// main sequence's fall-through path; resolve the pushed-section
    /// fields, symbol branches and `%l[...]` branches that point into or out
    /// of it.
    fn append_deferred_regions(&mut self) -> Emit {
        let name2entpc = self.fcx.name2entpc;
        let mut regions = core::mem::take(&mut self.deferred_regions);
        let mut deferred_bases: Vec<usize> = Vec::with_capacity(regions.len());
        if !regions.is_empty() {
            self.align_stream();
        }
        for region in &mut regions {
            let base = self.cx.code.len();
            deferred_bases.push(base);
            self.cx.code.append(core::mem::take(&mut region.bytes));
            self.cx
                .text_data_ranges
                .extend(region.data_ranges.iter().map(|&(o, n)| (base + o, n)));
            // A replacement branch to a symbol becomes a call fixup (same
            // unit) or a relocation (link-time), as a main-stream one does.
            for sb in &region.sym_branches {
                let native_offset = base + sb.region_off;
                match name2entpc.get(sb.name.as_str()) {
                    Some(&ent_pc) => self.fixups.push(Fixup {
                        native_offset,
                        target_ent_pc: ent_pc,
                        kind: if sb.is_call {
                            BranchKind::Bl
                        } else {
                            BranchKind::B
                        },
                    }),
                    None => self
                        .cx
                        .asm_extern_call_sites
                        .push(super::UserExternCallSite {
                            instr_offset: native_offset,
                            symbol_name: sb.name.clone(),
                            is_tail: !sb.is_call,
                        }),
                }
            }
        }
        crate::badc_codegen::asm::resolve_asm_deferred_relocs(
            self.cx.asm_sections.relocs_mut(),
            &self.snapshot.asm_sections,
            &|idx| deferred_bases[idx as usize],
        );
        // Replacement `%l[...]` branches that leave the region: both the
        // region base and the block layout are known now.
        for (idx, region) in regions.iter().enumerate() {
            let base = deferred_bases[idx];
            for gb in &region.goto_branches {
                let target = match gb.target {
                    DeferredGotoTarget::Code(off) => off,
                    DeferredGotoTarget::Block(b) => self.block_offsets[b as usize],
                };
                let site = base + gb.region_off;
                let delta = target as i64 - site as i64;
                let word = match gb.kind {
                    LabelBranch::Adr { rd } if (-(1 << 20)..(1 << 20)).contains(&delta) => {
                        Ok(enc_adr(Reg(rd), delta as i32))
                    }
                    LabelBranch::Adr { .. } => Err(()),
                    ref kind => label_branch_word(kind, delta).map_err(|_| ()),
                };
                let Ok(w) = word else {
                    return self.rollback(unsupported(
                        "aarch64 inline asm: replacement goto branch target out of range",
                    ));
                };
                self.patch_word(site, w);
            }
        }
        Ok(())
    }

    /// Encode each template `%l[...]` branch that reaches its label's block
    /// with no operand frame in the way.
    fn patch_direct_goto_branches(&mut self) -> Emit {
        for gb in core::mem::take(&mut self.direct_goto_branches) {
            let delta = self.block_offsets[gb.target as usize] as i64 - gb.site as i64;
            match label_branch_word(&gb.kind, delta) {
                Ok(w) => self.patch_word(gb.site, w),
                Err(m) => {
                    return self.rollback(unsupported(m));
                }
            }
        }
        Ok(())
    }

    /// Patch the block-local branches recorded during the walk.
    fn patch_branch_fixups(&mut self) -> Emit {
        for fx in core::mem::take(&mut self.branch_fixups) {
            let rel = self.block_offsets[fx.target as usize] as i64 - fx.site as i64;
            debug_assert!(
                !(fx.owner.is_some() && fx.kind == LocalBranchKind::B && rel == 4),
                "`{}`: block {:?} branches to the next instruction",
                self.fcx.func.name,
                fx.owner
            );
            if rel % 4 != 0 {
                return self.rollback(unsupported("branch fixup: rel not 4-aligned"));
            }
            let Some(word) = fx.kind.word((rel / 4) as i32) else {
                let m = if matches!(fx.kind, LocalBranchKind::B) {
                    "branch fixup: imm26 out of range"
                } else {
                    "branch fixup: imm19 out of range"
                };
                return self.rollback(unsupported(m));
            };
            self.patch_word(fx.site, word);
        }
        Ok(())
    }

    /// Materialize each jump table into the read-only blob
    /// ([`super::ssa::emit_common::lay_jump_tables`]), the adrp+add site
    /// taking the table's address. Runs past the last bail site so a bailed
    /// function leaves the blob untouched.
    fn materialize_jump_tables(&mut self) {
        let fixups = core::mem::take(&mut self.jump_table_fixups);
        let width = if self.abs_jump_tables { 8 } else { 4 };
        super::ssa::emit_common::lay_jump_tables(
            &mut *self.rodata,
            &fixups,
            &self.fcx.func.jump_tables,
            &self.block_offsets,
            width,
            super::ssa::emit_common::rodata_site_fixup,
        );
    }
}

/// Store through sp so the page the allocation just entered faults if
/// the stack ends there; `xzr` is always readable and the store sets no
/// flags.
pub(super) fn emit_stack_probe(code: &mut CodeBuf) {
    emit(code, super::encode::enc_str_imm(Reg(31), Reg::SP, 0));
}

/// Reserve the realigned region and align sp down to `realign_align`
/// (C11 6.7.5). The AND descends by up to `realign_align - 1` bytes the
/// probe schedule cannot see, so when the two together can outrun the
/// unprobed margin a probe on each side of it keeps every step within a
/// page of a touched address. x16 stages the alignment, since
/// AND-immediate cannot read sp.
fn emit_realign_sp(code: &mut CodeBuf, frame: Frame) {
    debug_assert!(frame.realign_align >= 16 && frame.realign_align.is_power_of_two());
    let log2_align = frame.realign_align.trailing_zeros();
    if frame.realign_align > STACK_PROBE_PAGE {
        // The AND can skip pages. The allocation enters them all, with what
        // the AND adds at most, which is taken back before it.
        let slack = frame.realign_align - 16;
        let bytes = frame.realign_region_bytes.saturating_add(slack);
        emit_stack_alloc(code, bytes, Some(Reg(16)));
        super::encode::load_imm64(code, Reg(16), slack.into());
        emit(
            code,
            super::encode::enc_add_ext_reg(Reg(16), Reg::SP, Reg(16)),
        );
        emit(
            code,
            super::encode::enc_and_align_down(Reg::SP, Reg(16), log2_align),
        );
        return;
    }
    let slack = frame.realign_align - 1;
    let probe = frame.realign_region_bytes.saturating_add(slack) > MAX_UNPROBED_STACK_STEP;
    emit_stack_alloc(code, frame.realign_region_bytes, Some(Reg(16)));
    if probe {
        emit_stack_probe(code);
    }
    emit(code, enc_add_imm(Reg(16), Reg(31), 0));
    emit(
        code,
        super::encode::enc_and_align_down(Reg::SP, Reg(16), log2_align),
    );
    if probe {
        emit_stack_probe(code);
    }
}

/// `sp -= bytes`. A decrement of at most `MAX_UNPROBED_STACK_STEP` cannot
/// pass the guard region; past that the allocation descends a page at a
/// time with a store through sp after each step, as a counted loop
/// through `scratch` when there are more than `STACK_PROBE_UNROLL_MAX`
/// steps and a register is available.
pub(super) fn emit_stack_alloc(code: &mut CodeBuf, bytes: u32, scratch: Option<Reg>) {
    if bytes <= MAX_UNPROBED_STACK_STEP {
        emit_sub_sp_imm(code, bytes);
        return;
    }
    let steps = bytes / STACK_PROBE_PAGE;
    let residual = bytes % STACK_PROBE_PAGE;
    let page_step = super::encode::enc_sub_imm_lsl12(Reg::SP, Reg::SP, 1);
    match scratch {
        Some(counter) if steps > STACK_PROBE_UNROLL_MAX => {
            super::encode::load_imm64(code, counter, steps as u64);
            let loop_start = code.loop_head();
            emit(code, page_step);
            emit_stack_probe(code);
            emit(code, super::encode::enc_subs_imm(counter, counter, 1));
            let off = ((loop_start as i64) - (code.len() as i64)) / 4;
            emit(
                code,
                super::encode::enc_b_cond(super::encode::Cond::Ne, off as i32),
            );
        }
        _ => {
            for _ in 0..steps {
                emit(code, page_step);
                emit_stack_probe(code);
            }
        }
    }
    if residual > 0 {
        emit(code, super::encode::enc_sub_imm(Reg::SP, Reg::SP, residual));
        if residual > MAX_UNPROBED_STACK_STEP {
            emit_stack_probe(code);
        }
    }
}

/// Emit the function prologue, with the unwind step of each instruction up to
/// where fp is set, which is where it returns, and the saves after it;
/// `None` for a full leaf.
fn emit_prologue(
    code: &mut CodeBuf,
    func: &FunctionSsa,
    alloc: &Allocation,
    frame: Frame,
    abi: super::Abi,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
    (uw, saves): (&mut Vec<super::A64Step>, &mut Vec<super::A64Save>),
) -> Option<usize> {
    // A host-ABI variadic callee spills every argument register (a variadic
    // argument that landed in one must reach the save area for `va_arg`)
    // into the register save area above the saved fp/lr; see
    // `emit_register_save_area`. Neither is a full leaf, so the frame record
    // follows, and every step after it applies to one as well.
    let win = win_arm64_variadic_callee(func, abi);
    let variadic = win || aarch64_host_variadic_callee(func, abi);
    if win {
        debug_assert_eq!(
            frame.va_save_bytes, WIN_ARM64_GR_SAVE_BYTES,
            "win-arm64 variadic prologue must reserve the full gr-save area"
        );
        emit_register_save_area(code, frame, abi, false, uw);
    } else if variadic {
        debug_assert_eq!(
            frame.va_save_bytes, AARCH64_VA_SAVE_BYTES,
            "aapcs64 variadic prologue must reserve the full register save area"
        );
        emit_register_save_area(code, frame, abi, true, uw);
    } else if is_full_leaf(frame, alloc) {
        return None;
    }
    let described = emit_frame_and_saves(code, alloc, frame, uw, saves);
    if frame.local_base {
        // x19 = the frame bottom: far locals and spills address from it
        // with a scaled offset, one instruction instead of the fp form's
        // address build. sp moves at run time below the bottom, which the
        // base does not depend on.
        emit(code, enc_add_imm(Reg(19), Reg(31), 0));
    }
    super::sve::emit_vl_region(code, frame);
    super::sve::emit_pcs_saves(code, frame, true);
    if func.indirect_result_slot != 0 {
        // AAPCS64 6.9: save the caller-supplied x8 indirect-result pointer
        // into its body local; `return s;` writes the aggregate through it.
        let slot = local_slot(func.indirect_result_slot, func, frame);
        emit_frame_mem(code, super::encode::STR_X, 8, slot, Reg(16));
    }
    // The canary slot is fp-relative, so it is stored before the sp
    // realignment (C11 6.7.5), which uses x16 alone and so leaves the
    // argument registers for the parameter homes and the scatter that
    // follow it: a parameter copy aligned above the slot lives in the
    // realigned region.
    emit_canary_store(code, frame, abi, extern_data_refs);
    if frame.realign_align > 0 {
        emit_realign_sp(code, frame);
    }
    if let Some(r) = frame.region_base {
        emit(code, enc_add_imm(Reg(r), Reg(31), 0));
    }
    // A variadic callee reads its named parameters from the save area.
    if !variadic {
        emit_param_homes(code, func, alloc, frame);
    }
    emit_struct_param_scatter(code, func, abi, frame);
    Some(described)
}

/// The host-ABI variadic register save area above the saved fp/lr: the
/// integer argument registers at an 8-byte stride and, for AAPCS64,
/// q0..q7 at a 16-byte stride after them. Under `no_fp_regs` the
/// vector half stays reserved but unwritten (the store would fault) and
/// `va_start` marks it exhausted.
fn emit_register_save_area(
    code: &mut CodeBuf,
    frame: Frame,
    abi: super::Abi,
    vector: bool,
    uw: &mut Vec<super::A64Step>,
) {
    emit_sub_sp_imm(code, frame.va_save_bytes);
    uw.push(super::A64Step::Alloc(frame.va_save_bytes));
    for (i, &r) in abi.int_arg_regs.iter().enumerate() {
        emit(code, enc_str_imm(Reg(r), Reg(31), (i as u32) * 8));
        uw.push(super::A64Step::Nop);
    }
    if vector && !abi.no_fp_regs {
        for i in 0..8u32 {
            // The whole 128 bits: a Short Vector argument occupies its
            // register across the full width (AAPCS64 6.4.2 C.1), which is
            // why the slot is 16 bytes. `va_arg(double)` reads the low
            // eightbyte of the same slot.
            emit(
                code,
                super::encode::enc_str_q_imm(i as u8, Reg(31), AARCH64_GR_SAVE_BYTES + i * 16),
            );
            uw.push(super::A64Step::Nop);
        }
    }
}

/// Store each register-passed scalar parameter into its home
/// (`param_home_off`) unless the store is dead (`param_home_store_dead`).
/// The argument registers are intact here: the frame setup uses sp, fp and
/// x16. A stack-passed parameter is read where the caller left it and a
/// register-passed aggregate keeps its registers for
/// `emit_struct_param_scatter`, so neither is stored.
fn emit_param_homes(code: &mut CodeBuf, func: &FunctionSsa, alloc: &Allocation, frame: Frame) {
    let abi = frame.abi;
    let dead = param_home_store_dead(func, alloc, abi);
    for (i, placement) in param_placements(func, abi).iter().enumerate() {
        if dead[i] {
            continue;
        }
        // An FP register stores its low 8 bytes, the bytes an `fmov`ed
        // general register would; x17 builds an address past the offset forms.
        let home = FrameLoc::at_fp(frame, param_home_off(i, func, frame));
        match *placement {
            super::ArgPlacement::IntReg(r) => {
                emit_frame_mem(code, super::encode::STR_X, r, home, Reg(17))
            }
            super::ArgPlacement::FpReg(d) => {
                emit_frame_mem(code, super::encode::STR_D, d, home, Reg(17))
            }
            _ => {}
        }
    }
}

/// Store each register-passed aggregate parameter's argument registers
/// into its parser-reserved body local, once the frame is established
/// and before anything clobbers x0..x7 / d0..d7. The body reads the
/// aggregate from that local; its 16-byte argument cell stays unused.
fn emit_struct_param_scatter(
    code: &mut CodeBuf,
    func: &FunctionSsa,
    abi: super::Abi,
    frame: Frame,
) {
    if func.param_aggs.iter().all(Option::is_none) {
        return;
    }
    let placements = if spills_named_params_on_entry(func, abi) {
        param_placements(func, abi)
    } else {
        va_named_plan(func, abi).placements
    };
    for (i, agg) in func.param_aggs.iter().enumerate() {
        let Some(agg_idx) = agg else {
            continue;
        };
        let slot = func.param_local_slots.get(i).copied().unwrap_or(0);
        if slot >= 0 {
            continue;
        }
        match placements.get(i) {
            Some(super::ArgPlacement::StructRegs { regs, n, .. }) => {
                // An integer eightbyte stores at offset 8k; a SIMD slot at its
                // own offset and size -- q for a 16-byte Short Vector, d for an
                // 8-byte HFA member, s for a 4-byte one. x16 is never an
                // argument register.
                let desc = &func.agg_descs[*agg_idx as usize];
                let members = super::abi_classify::fp_member_layout(desc, false);
                let member = |k: usize| {
                    members
                        .as_ref()
                        .and_then(|m| m.get(k).copied())
                        .unwrap_or(((k as u32) * 8, 8))
                };
                let regs = &regs[..*n as usize];
                let accesses = regs.iter().enumerate().map(|(k, cr)| {
                    if cr.is_fp {
                        (fp_store_op(member(k).1), member(k).0)
                    } else {
                        (super::encode::STR_X, (k as u32) * 8)
                    }
                });
                let (base, disp) =
                    frame_object_base(code, local_slot(slot, func, frame), accesses, Reg(16));
                for (k, cr) in regs.iter().enumerate() {
                    if cr.is_fp {
                        let (off, msize) = member(k);
                        emit_agg_store_fp_at(
                            code,
                            cr.reg,
                            (base, disp),
                            off,
                            msize,
                            desc.align,
                            abi.strict_align,
                            Reg(16),
                            Reg(17),
                        );
                    } else {
                        let at = disp + 8 * k as i64;
                        emit_mem(code, super::encode::STR_X, cr.reg, base, at, Reg(16));
                    }
                }
            }
            Some(
                super::ArgPlacement::StructStack { size, .. }
                | super::ArgPlacement::StructSplit { size, .. },
            ) => {
                // The aggregate sits in the caller's stack argument area, above the
                // saved fp/lr, where `param_home_off` places it. AAPCS64 5.4.2 rounds
                // the slot up to 8 bytes: whole eightbytes through x17, then the
                // sub-eightbyte tail; x16 steps past each full window.
                let src = param_home_off(i, func, frame);
                let _ = emit_local_addr(code, Place::IntReg(16), slot, func, frame);
                let mut pos = 0u32;
                while pos < *size {
                    let run = (*size - pos).min(COPY_WINDOW);
                    let mut o = 0u32;
                    for (load, store) in [8, 4, 2, 1].map(int_unit_ops) {
                        while o + load.size() <= run {
                            let at = src + i64::from(pos + o);
                            emit_frame_mem(code, load, 17, FrameLoc::at_fp(frame, at), Reg(17));
                            emit(
                                code,
                                super::encode::enc_mem(store, 17, Reg(16), store.scaled(o)),
                            );
                            o += load.size();
                        }
                    }
                    pos += run;
                    if pos < *size {
                        emit(code, enc_add_imm(Reg(16), Reg(16), run));
                    }
                }
            }
            _ => continue,
        }
    }
}

/// Save the allocator's callee-saved GPRs and FP registers above the
/// outgoing area at the bottom of the frame, adjacent slots as `stp`
/// pairs, then x19 when the function clobbers it (its slot is reserved
/// either way). The region sits just above sp, within reach of the pair
/// imm7 and the scaled imm12, until a wide outgoing area pushes the
/// offsets past the pair forms; the saves then go through x16, which the
/// allocation left free. With `pre != 0` the block starts at sp: the first
/// save pre-indexes `pre` bytes, the folded frame (`frame_fold_bytes`) or
/// the top block (`Frame::saves_top`) plus the fp/lr pair, in place of the
/// prologue's `stp x29, x30, [sp, #-16]!` / `sub sp`. `rec` takes each
/// store's description.
fn emit_prologue_saved_regs(
    code: &mut CodeBuf,
    alloc: &Allocation,
    frame: Frame,
    pre: u32,
    mut rec: SaveRecord<'_>,
) {
    let plan = save_plan(alloc, frame);
    debug_assert!(
        pre == 0 || !plan.is_empty(),
        "a pre-index with no callee save"
    );
    let base_at = code.len();
    let (sbase, shift) = save_base(code, alloc, frame, pre);
    if let SaveRecord::Steps(uw) = &mut rec {
        let n = (code.len() - base_at) / 4;
        uw.extend(core::iter::repeat_n(super::A64Step::Nop, n));
    }
    let sp_shift = if frame.saves_top != 0 {
        0
    } else {
        frame.outgoing_bytes
    };
    for (i, s) in plan.into_iter().enumerate() {
        let off = s.off + shift;
        let neg = -(pre as i32);
        let first = i == 0 && pre != 0;
        let word = match (s.fp, s.r2, first) {
            (true, Some(r2), true) => enc_stp_d_pre(s.r, r2, Reg(31), neg),
            (true, None, true) => enc_str_d_pre(s.r, Reg(31), neg),
            (false, Some(r2), true) => enc_stp_pre(Reg(s.r), Reg(r2), Reg(31), neg),
            (false, None, true) => enc_str_pre(Reg(s.r), Reg(31), neg),
            (true, Some(r2), false) => enc_stp_d_off(s.r, r2, sbase, off as i32),
            (true, None, false) => enc_str_d_imm(s.r, sbase, off),
            (false, Some(r2), false) => enc_stp_off(Reg(s.r), Reg(r2), sbase, off as i32),
            (false, None, false) => enc_str_imm(Reg(s.r), sbase, off),
        };
        emit(code, word);
        match &mut rec {
            SaveRecord::Steps(uw) => uw.push(super::A64Step::SaveReg {
                fp: s.fp,
                reg: s.r,
                reg2: s.r2,
                pre: first,
                bytes: if first { pre } else { s.off + sp_shift },
            }),
            // sp is `x29 - frame_bytes`, and the slot `out + s.off` above it.
            SaveRecord::Bottom(saves) => saves.push(super::A64Save {
                at: code.len() as u32,
                fp: s.fp,
                reg: s.r,
                reg2: s.r2,
                below_fp: frame.frame_bytes - frame.outgoing_bytes - s.off,
            }),
        }
    }
}

/// How the callee saves are described: one step each, in the steps up to
/// where fp is set, or each after its store, at the frame bottom.
enum SaveRecord<'a> {
    Steps(&'a mut Vec<super::A64Step>),
    Bottom(&'a mut Vec<super::A64Save>),
}

/// The register and offset the save block addresses from: sp itself for a
/// block at sp, else sp plus the outgoing area, carried in x16 once a save
/// offset could leave the pair forms' reach (the fold caps the frame at
/// 480, well inside it).
fn save_base(code: &mut CodeBuf, alloc: &Allocation, frame: Frame, pre: u32) -> (Reg, u32) {
    let out = frame.outgoing_bytes;
    let saved_fpr_bytes = super::ssa::emit_common::slots16(alloc.fp_used.len() as u32);
    let saved_gpr_bytes = super::ssa::emit_common::slots16(
        (alloc.gpr_used.len() + usize::from(frame.omit_fp && frame.keeps_record)) as u32,
    );
    if frame.saves_top != 0 {
        (Reg(31), 0)
    } else if pre == 0 && out + saved_fpr_bytes + saved_gpr_bytes > 512 {
        emit_reg_disp(code, Reg(16), Reg(31), i64::from(out));
        (Reg(16), 0)
    } else {
        (Reg(31), out)
    }
}

/// The stack-protector sequences' scratch: x16 / x17, free at the end
/// of the prologue and on every return path.
const CANARY_SCRATCH: Reg = Reg(16);

const CANARY_SCRATCH2: Reg = Reg(17);

/// Leave the guard value in `rd`: `-mstack-protector-guard=sysreg` reads
/// it at an offset from a system register; the `global` form reads the
/// object the C library exports, resolved directly or through the GOT.
fn emit_load_stack_guard(
    code: &mut CodeBuf,
    rd: Reg,
    abi: super::Abi,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
) {
    let ssp = abi.stack_protect;
    if let super::StackGuard::Sysreg { sysreg, offset } = ssp.guard {
        emit(code, super::encode::enc_mrs(rd, sysreg));
        emit_guard_load_at_offset(code, rd, rd, offset);
        return;
    }
    let symbol = ssp.guard_symbol.as_str();
    let name = if symbol.is_empty() {
        super::STACK_GUARD_SYMBOL
    } else {
        symbol
    };
    extern_data_refs.push(super::UserExternDataRef {
        instr_offset: code.len(),
        symbol_name: name.into(),
        direct_pcrel: None,
        import_slot: false,
    });
    emit(code, enc_adrp(rd, 0));
    emit(code, enc_add_imm(rd, rd, 0));
    emit(code, enc_ldr_imm(rd, rd, 0));
}

/// `ldr rd, [rn, #off]`, through `CANARY_SCRATCH2` past the offset forms.
fn emit_guard_load_at_offset(code: &mut CodeBuf, rd: Reg, rn: Reg, off: i32) {
    emit_mem(
        code,
        super::encode::LDR_X,
        rd.0,
        rn,
        off.into(),
        CANARY_SCRATCH2,
    );
}

/// Prologue half of the stack protector: store the guard into the canary
/// slot at `[fp - 8]`, above every local and below the saved fp/lr, then
/// clear the scratch so the guard value does not outlive the store.
fn emit_canary_store(
    code: &mut CodeBuf,
    frame: Frame,
    abi: super::Abi,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
) {
    if frame.canary_bytes == 0 {
        return;
    }
    emit_load_stack_guard(code, CANARY_SCRATCH, abi, extern_data_refs);
    super::mem::emit_frame_mem(
        code,
        super::encode::STR_X,
        CANARY_SCRATCH.0,
        super::mem::FrameLoc::at_fp(frame, frame.canary_slot_off().into()),
        CANARY_SCRATCH2,
    );
    emit(code, enc_movz(CANARY_SCRATCH, 0, 0));
}

/// Epilogue half: compare the canary slot against the guard and call
/// `__stack_chk_fail` when they differ. Emitted on every path that leaves
/// the frame, ahead of the teardown, while fp still addresses the slot.
fn emit_canary_check(
    code: &mut CodeBuf,
    frame: Frame,
    abi: super::Abi,
    extern_sites: &mut Vec<super::UserExternCallSite>,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
) {
    if frame.canary_bytes == 0 {
        return;
    }
    emit_load_stack_guard(code, CANARY_SCRATCH, abi, extern_data_refs);
    super::mem::emit_frame_mem(
        code,
        super::encode::LDR_X,
        CANARY_SCRATCH2.0,
        super::mem::FrameLoc::at_fp(frame, frame.canary_slot_off().into()),
        CANARY_SCRATCH2,
    );
    emit(
        code,
        super::encode::enc_cmp_reg(CANARY_SCRATCH, CANARY_SCRATCH2),
    );
    // Two instructions ahead: over the `bl` to the handler.
    emit(code, super::encode::enc_b_cond(super::encode::Cond::Eq, 2));
    extern_sites.push(super::UserExternCallSite {
        instr_offset: code.len(),
        symbol_name: super::STACK_CHK_FAIL_SYMBOL.into(),
        is_tail: false,
    });
    emit(code, super::encode::enc_bl(0));
    // Both scratch registers held the guard value; neither may reach the
    // caller with it.
    emit(code, enc_movz(CANARY_SCRATCH, 0, 0));
    emit(code, enc_movz(CANARY_SCRATCH2, 0, 0));
}

/// Re-establish sp at the frame bottom in a dynamic-sp frame ahead of
/// sp-relative restores: from the locals base where x19 holds it, else
/// `fp - frame_bytes`. One write, so sp never rests above unrestored
/// frame bytes (a signal delivered mid-sequence pushes its frame below sp).
fn restore_dynamic_sp(code: &mut CodeBuf, frame: Frame) {
    if frame.local_base {
        emit(code, enc_add_imm(Reg(31), Reg(19), 0));
        return;
    }
    let bytes = frame.frame_bytes;
    if bytes < 4096 {
        emit(code, enc_sub_imm(Reg(31), Reg(29), bytes));
    } else {
        emit_fp_minus_off(code, Reg(16), bytes);
        emit(code, enc_add_imm(Reg(31), Reg(16), 0));
    }
}

/// Whether the epilogue restores a callee-saved register.
fn restores_regs(alloc: &Allocation, frame: Frame) -> bool {
    frame.uses_x19
        || !alloc.gpr_used.is_empty()
        || !alloc.fp_used.is_empty()
        || (frame.omit_fp && frame.keeps_record)
}

/// Restore what `emit_prologue_saved_regs` saved, in mirror order so the
/// offset-0 access comes last and, with `post != 0`, post-indexes the
/// block plus the fp/lr pair back. The unfolded bottom block of a frame
/// with a locals base addresses from x19, which then loads last. With
/// `uw`, each load's unwind step is pushed to it.
fn emit_epilogue_restore_regs(
    code: &mut CodeBuf,
    alloc: &Allocation,
    frame: Frame,
    post: u32,
    mut uw: Option<&mut Vec<super::A64Step>>,
) {
    // The locals base holds the frame bottom; else the mirror of the
    // prologue's base selection, x16 being free here (the canary check
    // clears it, the dynamic-sp restore last used it).
    let base_at = code.len();
    let (sbase, shift) = if post == 0 && frame.local_base {
        (Reg(19), frame.outgoing_bytes)
    } else {
        save_base(code, alloc, frame, post)
    };
    if let Some(uw) = uw.as_deref_mut() {
        let n = (code.len() - base_at) / 4;
        uw.extend(core::iter::repeat_n(super::A64Step::Nop, n));
    }
    let sp_shift = if frame.saves_top != 0 {
        0
    } else {
        frame.outgoing_bytes
    };
    let plan = save_plan(alloc, frame);
    let mut x19_off = None;
    for (i, s) in plan.into_iter().enumerate().rev() {
        let off = s.off + shift;
        if !s.fp && s.r == 19 && sbase == Reg(19) {
            x19_off = Some(off);
            continue;
        }
        let back = post as i32;
        let last = i == 0 && post != 0;
        if let Some(uw) = uw.as_deref_mut() {
            uw.push(super::A64Step::SaveReg {
                fp: s.fp,
                reg: s.r,
                reg2: s.r2,
                pre: last,
                bytes: if last { post } else { s.off + sp_shift },
            });
        }
        let word = match (s.fp, s.r2, last) {
            (true, Some(r2), true) => enc_ldp_d_post(s.r, r2, Reg(31), back),
            (true, None, true) => enc_ldr_d_post(s.r, Reg(31), back),
            (false, Some(r2), true) => enc_ldp_post(Reg(s.r), Reg(r2), Reg(31), back),
            (false, None, true) => enc_ldr_post(Reg(s.r), Reg(31), back),
            (true, Some(r2), false) => enc_ldp_d_off(s.r, r2, sbase, off as i32),
            (true, None, false) => enc_ldr_d_imm(s.r, sbase, off),
            (false, Some(r2), false) => enc_ldp_off(Reg(s.r), Reg(r2), sbase, off as i32),
            (false, None, false) => enc_ldr_imm(Reg(s.r), sbase, off),
        };
        emit(code, word);
    }
    if let Some(off) = x19_off {
        emit(code, enc_ldr_imm(Reg(19), Reg(19), off));
    }
}

/// Frame bytes the folded prologue / epilogue shape carries, or 0. The
/// fold extends the frame by the fp/lr pair: the first callee save
/// pre-indexes `-(frame_bytes + 16)`, fp/lr store / load at
/// `[sp, #frame_bytes]`, and the last restore post-indexes it all back.
/// The scaled imm7 pair forms reach 504, so a pair-first frame folds up
/// to 480; a single-register bottom save takes the unscaled imm9 (255)
/// and folds up to 224.
pub(super) fn frame_fold_bytes(alloc: &Allocation, frame: Frame) -> u32 {
    // A realigning function keeps the unfolded shape so
    // `restore_dynamic_sp` returns sp to the static frame bottom first.
    // The folded shape's first save lands at sp + 0, the bytes the
    // outgoing area claims, so a frame with one keeps the unfolded shape.
    if frame.realign_align != 0 || frame.reserves_outgoing() || frame.saves_top != 0 {
        return 0;
    }
    let Some(first) = save_plan(alloc, frame).first().copied() else {
        return 0;
    };
    debug_assert!(frame.frame_bytes >= 16, "saves imply a non-empty frame");
    let limit = match (frame.omit_fp, first.r2.is_some()) {
        (true, true) => 496,
        (true, false) => 240,
        (false, true) => 480,
        (false, false) => 224,
    };
    if frame.frame_bytes <= limit {
        frame.frame_bytes
    } else {
        0
    }
}

/// The frame record, fp, the frame allocation and the callee saves. The
/// folded shape allocates everything with the first save's pre-index and
/// keeps fp and every offset identical to the unfolded
/// `stp fp/lr; mov fp, sp; sub sp` shape. A top save block is allocated
/// the same way, and the rest of the frame after fp is set. Returns where
/// fp is set, which ends the steps pushed to `uw`: the unwinder recovers
/// sp from fp, so what follows is not described.
fn emit_frame_and_saves(
    code: &mut CodeBuf,
    alloc: &Allocation,
    frame: Frame,
    uw: &mut Vec<super::A64Step>,
    saves: &mut Vec<super::A64Save>,
) -> usize {
    if frame.omit_fp {
        let fold = frame_fold_bytes(alloc, frame);
        if fold != 0 {
            emit_prologue_saved_regs(code, alloc, frame, fold, SaveRecord::Steps(uw));
            return code.len();
        }
        if frame.frame_bytes > 0 {
            let mut left = frame.frame_bytes;
            let probe = left > MAX_UNPROBED_STACK_STEP;
            while left > 0 {
                let step = left.min(STACK_PROBE_PAGE);
                emit_sub_sp_imm(code, step);
                uw.push(super::A64Step::Alloc(step));
                if probe && (step == STACK_PROBE_PAGE || step > MAX_UNPROBED_STACK_STEP) {
                    emit_stack_probe(code);
                    uw.push(super::A64Step::Nop);
                }
                left -= step;
            }
        }
        if restores_regs(alloc, frame) {
            emit_prologue_saved_regs(code, alloc, frame, 0, SaveRecord::Steps(uw));
        }
        return code.len();
    }
    let block = frame_fold_bytes(alloc, frame).max(frame.saves_top);
    if block != 0 {
        emit_prologue_saved_regs(code, alloc, frame, block + 16, SaveRecord::Steps(uw));
        emit(code, enc_stp_off(Reg(29), Reg(30), Reg(31), block as i32));
        emit(code, enc_add_imm(Reg(29), Reg(31), block));
        uw.extend([
            super::A64Step::SaveFpLr(block),
            super::A64Step::AddFp(block),
        ]);
        let described = code.len();
        if frame.frame_bytes > block {
            emit_stack_alloc(code, frame.frame_bytes - block, Some(Reg(16)));
        }
        return described;
    }
    emit(code, enc_stp_pre(Reg(29), Reg(30), Reg(31), -16));
    emit(code, enc_add_imm(Reg(29), Reg(31), 0));
    uw.extend([super::A64Step::SaveFpLrX(16), super::A64Step::SetFp]);
    let described = code.len();
    if frame.frame_bytes > 0 {
        emit_stack_alloc(code, frame.frame_bytes, Some(Reg(16)));
    }
    emit_prologue_saved_regs(code, alloc, frame, 0, SaveRecord::Bottom(saves));
    described
}

/// The `B.cond` condition for a comparison the allocator flagged as
/// branch-fused; `negate` for `Bz`. `None` when fusion does not apply.
/// `Cond::flip` is an exact NZCV complement, so an inverted FP branch is
/// taken on the unordered state exactly when C99 6.5.8p6 / 6.5.9p3
/// require the negated comparison to hold.
pub(super) fn fused_branch_cond(
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    cond: super::super::ir::ValueId,
    negate: bool,
) -> Option<super::encode::Cond> {
    if !alloc
        .selection
        .branch_fused
        .get(cond as usize)
        .copied()
        .unwrap_or(false)
    {
        return None;
    }
    let op = match func.insts.get(cond as usize)? {
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => *op,
        _ => return None,
    };
    let positive = compare_cond(op).or_else(|| fp_compare_cond(op))?;
    Some(if negate { positive.flip() } else { positive })
}

/// The two `B.cond` conditions, either of which takes the branch, for a
/// branch-fused comparison no single condition decides.
fn fused_branch_cond_pair(
    func: &super::super::ir::FunctionSsa,
    alloc: &Allocation,
    cond: super::super::ir::ValueId,
    negate: bool,
) -> Option<(super::encode::Cond, super::encode::Cond)> {
    if !alloc
        .selection
        .branch_fused
        .get(cond as usize)
        .copied()
        .unwrap_or(false)
    {
        return None;
    }
    match func.insts.get(cond as usize)? {
        Inst::Binop { op, .. } | Inst::BinopI { op, .. } => {
            super::arith::fp_compare_cond_pair(*op, negate)
        }
        _ => None,
    }
}

/// The value, bit, and polarity a branch-fused bit test checks (`tbz` / `tbnz`).
fn fused_bit_test(
    alloc: &Allocation,
    cond: super::super::ir::ValueId,
) -> Option<(super::super::ir::ValueId, u8, bool)> {
    alloc.selection.a64_bit_test.get(&cond).copied()
}

/// Push `steps` to `uw`.
fn push_steps(uw: &mut Option<&mut Vec<super::A64Step>>, steps: &[super::A64Step]) {
    if let Some(uw) = uw.as_deref_mut() {
        uw.extend_from_slice(steps);
    }
}

/// Push to `uw` the steps of the instructions since `at`, which together
/// write sp from x29: `last` for the last, `nop` for the others.
fn push_sp_from_fp(
    uw: &mut Option<&mut Vec<super::A64Step>>,
    code: &[u8],
    at: usize,
    last: super::A64Step,
) {
    let n = (code.len() - at) / 4;
    if let Some(uw) = uw.as_deref_mut()
        && n > 0
    {
        uw.extend(core::iter::repeat_n(super::A64Step::Nop, n - 1));
        uw.push(last);
    }
}

/// Emit the function epilogue + `ret` for a Return terminator. Returns
/// where the epilogue starts, after the return value and the canary check;
/// with `uw`, each of its instructions before the `ret` pushes its unwind
/// step.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_return(
    code: &mut CodeBuf,
    value: Option<u32>,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
    func: &FunctionSsa,
    abi: super::Abi,
    extern_sites: &mut Vec<super::UserExternCallSite>,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
    mut uw: Option<&mut Vec<super::A64Step>>,
) -> Emit<usize> {
    // A function that reaches its closing brace returns no value, whatever
    // its type (C17 6.9.1p12): there is no object to load.
    let mut keep = 0;
    if let Some(value) = value {
        if let Some(ai) = func.ret_agg {
            keep = emit_aggregate_return(code, value, ai, alloc, frame, scratch, func, abi)?;
        } else if func.value_sve_kind(value).is_some() {
            super::sve::emit_return(code, func, value, alloc, frame)?;
        } else {
            keep = emit_scalar_return(code, value, alloc, frame, scratch, func);
        }
    }
    let start = emit_frame_exit(
        code,
        alloc,
        frame,
        func,
        abi,
        extern_sites,
        extern_data_refs,
        uw.as_deref_mut(),
    );
    // The teardown and canary check may use x16 and x17. Only a
    // return clears registers, never a sibling branch with live arguments.
    let mut clear = frame.zero_gprs & !keep;
    while clear != 0 {
        emit(code, enc_movz(Reg(clear.trailing_zeros() as u8), 0, 0));
        push_steps(&mut uw, &[super::A64Step::Nop]);
        clear &= clear - 1;
    }
    emit(code, enc_ret(Reg(30)));
    Ok(start)
}

/// The epilogue up to the return: the canary check, the restores, the frame
/// teardown and the return-address authentication. The offset where the
/// part the unwind steps describe starts.
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_frame_exit(
    code: &mut CodeBuf,
    alloc: &Allocation,
    frame: Frame,
    func: &FunctionSsa,
    abi: super::Abi,
    extern_sites: &mut Vec<super::UserExternCallSite>,
    extern_data_refs: &mut Vec<super::UserExternDataRef>,
    mut uw: Option<&mut Vec<super::A64Step>>,
) -> usize {
    use super::A64Step as S;
    code.clear_reg_copies();
    let signs = signs_return_address(func, frame, alloc, abi);
    // All returns and sibling transfers must consume exactly the slot
    // allocated by emit_entry. Restore LR *after* the ordinary frame,
    // before authentication. A tail transfer still needs its arguments.
    let restore_lr = |code: &mut CodeBuf, uw: &mut Option<&mut Vec<S>>| {
        if shadows_lr(func, frame, alloc, abi) {
            use super::encode::{LDR_X, enc_mem};
            // ldr x30, [x18, #-8]!
            emit(
                code,
                enc_mem(LDR_X, 30, Reg::X18, LDR_X.pre_indexed(-8).unwrap()),
            );
            push_steps(uw, &[S::ShadowLr]);
        }
        if signs {
            emit(code, super::encode::pac_pair(abi.hardening).1);
            push_steps(uw, &[S::PacSignLr]);
        }
    };
    // A full leaf saved nothing, and moved no sp its signing read.
    if is_full_leaf(frame, alloc) {
        let start = code.len();
        restore_lr(code, &mut uw);
        return start;
    }
    emit_canary_check(code, frame, abi, extern_sites, extern_data_refs);
    super::sve::emit_pcs_saves(code, frame, false);
    let mut start = code.len();
    // The folded shape restores fp/lr first (the lr load feeds `ret`) and
    // tears the frame down with the last restore's post-index.
    let fold = frame_fold_bytes(alloc, frame);
    if frame.omit_fp {
        if fold != 0 {
            emit_epilogue_restore_regs(code, alloc, frame, fold, uw.as_deref_mut());
        } else {
            if restores_regs(alloc, frame) {
                emit_epilogue_restore_regs(code, alloc, frame, 0, uw.as_deref_mut());
            }
            if frame.frame_bytes > 0 {
                if super::encode::add_sub_imm24_in_range(frame.frame_bytes) {
                    let high = frame.frame_bytes & !0xfff;
                    let low = frame.frame_bytes & 0xfff;
                    if high != 0 {
                        emit(
                            code,
                            super::encode::enc_add_imm_lsl12(Reg::SP, Reg::SP, high >> 12),
                        );
                        push_steps(&mut uw, &[S::Alloc(high)]);
                    }
                    if low != 0 {
                        emit(code, enc_add_imm(Reg::SP, Reg::SP, low));
                        push_steps(&mut uw, &[S::Alloc(low)]);
                    }
                } else {
                    let at = code.len();
                    super::encode::emit_add_sp_imm_scratch(code, frame.frame_bytes, Reg(16));
                    push_sp_from_fp(&mut uw, code, at, S::Alloc(frame.frame_bytes));
                }
            }
        }
        restore_lr(code, &mut uw);
        return start;
    }
    if frame.saves_top != 0 {
        // sp from fp in every frame, as the unwind codes recover it.
        let top = frame.saves_top;
        emit(code, enc_sub_imm(Reg(31), Reg(29), top));
        emit(code, enc_ldp_off(Reg(29), Reg(30), Reg(31), top as i32));
        push_steps(&mut uw, &[S::AddFp(top), S::SaveFpLr(top)]);
        emit_epilogue_restore_regs(code, alloc, frame, top + 16, uw.as_deref_mut());
    } else if fold != 0 {
        if frame.dynamic_sp {
            // The frame bottom, `x29 - fold`.
            restore_dynamic_sp(code, frame);
            push_sp_from_fp(&mut uw, code, start, S::AddFp(fold));
        }
        emit(code, enc_ldp_off(Reg(29), Reg(30), Reg(31), fold as i32));
        push_steps(&mut uw, &[S::SaveFpLr(fold)]);
        emit_epilogue_restore_regs(code, alloc, frame, fold + 16, uw.as_deref_mut());
    } else {
        // The frame-bottom saves stay valid until sp rises past them, so the
        // steps start after their restores and the sp those address from.
        if frame.dynamic_sp {
            // The teardown takes sp from fp; sp is re-established first only
            // for restores off sp, which a frame saving nothing or holding the
            // locals base does not make.
            if restores_regs(alloc, frame) && !frame.local_base {
                restore_dynamic_sp(code, frame);
            }
            emit_epilogue_restore_regs(code, alloc, frame, 0, None);
            start = code.len();
            emit(code, enc_add_imm(Reg(31), Reg(29), 0));
            push_steps(&mut uw, &[S::SetFp]);
        } else {
            emit_epilogue_restore_regs(code, alloc, frame, 0, None);
            start = code.len();
            if frame.frame_bytes > 0 {
                // x16 carries no result and is free for a frame size past the
                // immediate reach. sp reaches x29.
                let at = code.len();
                super::encode::emit_add_sp_imm_scratch(code, frame.frame_bytes, Reg(16));
                push_sp_from_fp(&mut uw, code, at, S::SetFp);
            }
        }
        emit(code, enc_ldp_post(Reg(29), Reg(30), Reg(31), 16));
        push_steps(&mut uw, &[S::SaveFpLrX(16)]);
    }
    if frame.va_save_bytes > 0 {
        emit_add_sp_imm(code, frame.va_save_bytes);
        push_steps(&mut uw, &[S::Alloc(frame.va_save_bytes)]);
    }
    // sp holds the value `paciasp` signed against.
    restore_lr(code, &mut uw);
    start
}

/// A return in registers (AAPCS64 6.9): the integer parts in x0 and x1,
/// the floating-point ones in v0 to v3
/// ([`super::ssa::emit_common::emit_parts_return`]).
fn emit_parts_return(
    code: &mut CodeBuf,
    parts: &[super::super::ir::ValueId],
    fp_mask: u64,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
) -> Emit {
    let regs: (&[u8], &[u8]) = (&[0, 1], &[0, 1, 2, 3]);
    let b = super::ssa::emit_common::Aarch64Backend::default();
    let scratch = (
        (scratch.primary.0, scratch.secondary.0),
        (frame.fp_scratch[1], frame.fp_scratch[0]),
    );
    super::ssa::emit_common::emit_parts_return(
        &b,
        code,
        (parts, fp_mask, alloc),
        frame,
        regs,
        scratch,
    )
}

/// Host-ABI aggregate return (AAPCS64 6.9). `value` is the struct's
/// address, or an `AggParts` of the registers' values. An HFA returns
/// member k in `v[k]`; an aggregate of at most 16 bytes returns its
/// eightbytes in x0/x1; a larger one is copied through the caller-supplied
/// x8 pointer (saved to `indirect_result_slot` by the prologue), unless `value`
/// is that pointer. The result mask names the live GPRs.
#[allow(clippy::too_many_arguments)]
fn emit_aggregate_return(
    code: &mut CodeBuf,
    value: u32,
    ai: u32,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
    func: &FunctionSsa,
    abi: super::Abi,
) -> Emit<u32> {
    if let Some(Inst::AggParts { parts, fp_mask, .. }) = func.insts.get(value as usize) {
        emit_parts_return(code, parts, *fp_mask, alloc, frame, scratch)?;
        return Ok(super::ssa::reg_alloc::part_result_gprs(
            *fp_mask,
            parts.len(),
            Target::LinuxAarch64,
        ));
    }
    if super::passes::result_in_place::is_result_address(func, value) {
        return Ok(0);
    }
    let desc = &func.agg_descs[ai as usize];
    let size = desc.size;
    let saddr = materialize_int(code, place_of(alloc, value), scratch.primary, frame)
        .unwrap_or(scratch.primary);
    if saddr.0 != scratch.primary.0 {
        emit_mov_reg(code, scratch.primary, saddr);
    }
    let base = scratch.primary;
    if let Some(members) = super::abi_classify::fp_member_layout(desc, true) {
        for (k, (off, msize)) in members.iter().enumerate() {
            emit_agg_load_fp(
                code,
                k as u8,
                base,
                *off,
                *msize,
                desc.align,
                abi.strict_align,
                scratch.secondary,
            );
        }
        if let Some((elem, lane)) = super::abi_classify::narrow_vector_lanes(desc) {
            let mut w = elem;
            while w < lane {
                emit(code, super::encode::enc_uxtl(0, 0, w));
                w *= 2;
            }
        }
        return Ok(0);
    }
    if size <= 16 {
        if size > 8 {
            emit_agg_load_int(
                code,
                Reg(1),
                base,
                8,
                size - 8,
                desc.align,
                abi.strict_align,
                scratch.secondary,
            );
        }
        emit_agg_load_int(
            code,
            Reg(0),
            base,
            0,
            size.min(8),
            desc.align,
            abi.strict_align,
            scratch.secondary,
        );
        return Ok(if size > 8 { 3 } else { 1 });
    }
    let dst = scratch.secondary;
    let slot = local_slot(func.indirect_result_slot, func, frame);
    emit_frame_mem(code, super::encode::LDR_X, dst.0, slot, dst);
    // The caller's object bounds the transfer unit.
    let unit = super::super::access_chunk(desc.align, abi.strict_align, 8);
    // No register holds a result in memory (AAPCS64 6.9).
    emit_block_copy(code, unit, &[Reg(0), Reg(1)], base, dst, size);
    Ok(0)
}

/// Move a scalar return value into its register: d0 for a floating-point
/// scalar (C99 6.2.5p10 / AAPCS64 6.4.2; a `float` is the s0 half, which
/// the 8-byte forms preserve), decided by the producing instruction even
/// when the value is spilled or integer-materialized; x0 otherwise.
/// Return bit 0 for a result in x0, zero for one in v0.
fn emit_scalar_return(
    code: &mut CodeBuf,
    value: u32,
    alloc: &Allocation,
    frame: Frame,
    scratch: &ScratchPool,
    func: &FunctionSsa,
) -> u32 {
    let place = place_of(alloc, value);
    let returns_fp = func.ret_is_fp
        || ((value as usize) < func.insts.len()
            && super::ssa::reg_alloc::produces_fp_result(&func.insts[value as usize]));
    if let Place::FpReg(r) = place {
        if r != 0 {
            emit(code, super::encode::enc_fmov_d_d(0, r));
        }
    } else if returns_fp {
        match place {
            Place::Spill(slot) => {
                let sp_off = spill_off(frame, slot);
                emit_spill_ldr_d_auto(code, frame, 0, sp_off);
            }
            _ => {
                let src =
                    materialize_int(code, place, scratch.primary, frame).unwrap_or(scratch.primary);
                emit(code, enc_fmov_x_to_d(0, src));
            }
        }
    } else if let Some(src) = materialize_int(code, place, scratch.primary, frame)
        && src.0 != 0
    {
        emit_mov_reg(code, Reg(0), src);
    }
    u32::from(!returns_fp && !matches!(place, Place::FpReg(_)))
}

/// Store a register a call clobbers to its slot ahead of the call, or load
/// it back after ([`super::ssa::reg_alloc::Allocation::call_saves`]).
fn call_save(code: &mut CodeBuf, frame: Frame, s: &super::ssa::reg_alloc::CallSave, store: bool) {
    use super::ssa::reg_alloc::VecWidth;
    // A scalar save takes one slot, which may be the frame's last: only a
    // 128-bit save has the slot below it.
    let off = || spill_off(frame, s.slot);
    let q = || v128_spill_off(frame, s.slot);
    match (s.is_fp, s.wide, store) {
        (true, VecWidth::Scalable, _) => {
            super::sve::z_slot(code, frame, !store, s.reg, s.slot, Reg(16))
        }
        (false, _, true) => emit_spill_str_x_auto(code, frame, Reg(s.reg), off()),
        (false, _, false) => emit_spill_ldr_x(code, frame, Reg(s.reg), off()),
        (true, VecWidth::Scalar, true) => emit_spill_str_d_auto(code, frame, s.reg, off()),
        (true, VecWidth::Scalar, false) => emit_spill_ldr_d_auto(code, frame, s.reg, off()),
        (true, _, true) => emit_spill_str_q(code, frame, s.reg, q(), Reg(16)),
        (true, _, false) => emit_spill_ldr_q(code, frame, s.reg, q(), Reg(16)),
    }
}
