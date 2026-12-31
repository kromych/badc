//! Lower one translation unit through the target-specific function emitter.

use super::*;
#[cfg(feature = "std")]
use crate::badc_codegen::ssa::dump;
use crate::badc_codegen::ssa::frame_table::{Described, Traced, frame_table};
use crate::badc_codegen::ssa::{
    alias, cfi, licm, mem2reg, pipeline, pool, pressure, pressure_order, reg_alloc, remat,
    selection, shadow, tape, vector_slots,
};
#[cfg(feature = "codegen_test")]
use crate::badc_codegen::ssa::{operands, split_ranges};
use crate::badc_codegen::{
    A64Unwind, Abi, AddrPart, AsmSectionTextRef, AsmSymFixup, AsmTextLabel, Build, DataFixup,
    EarlyReturn, ElfTpoffFixup, EmittedFunction, EntryArea, FarBranchSite, FuncFixup,
    FunctionEntry, GotFixup, LabelReloc, LowerMode, NativeOptions, OutputKind, PltCallFixup,
    Program, RelocCallSite, RelocCalleeCtx, ResolvedImports, RodataBuild, SehRow, TlsIndexFixup,
    UserExternCallSite, UserExternDataRef, branch_beyond_reach, passes, pc_extent_for_lowering,
    read_import_slots, reloc_callee_ctx,
};

/// Target-neutral state one translation unit's lowering accumulates: the
/// code buffer, the fixup and relocation vectors both backends fill, and
/// the per-function bookkeeping the object writers read back off `Build`.
pub(crate) struct LowerState {
    pub(crate) code: CodeBuf,
    pub(crate) func_ent_pcs: alloc::vec::Vec<usize>,
    pub(crate) func_ends: alloc::vec::Vec<usize>,
    pub(crate) patchable_entries: alloc::vec::Vec<EntryArea>,
    pub(crate) mcount_sites: alloc::vec::Vec<usize>,
    pub(crate) early_returns: alloc::vec::Vec<EarlyReturn>,
    pub(crate) seh_rows: alloc::vec::Vec<SehRow>,
    pub(crate) a64_unwind: alloc::vec::Vec<A64Unwind>,
    pub(crate) funclet_frames: alloc::collections::BTreeMap<usize, alloc::vec::Vec<i64>>,
    pub(crate) func_names: alloc::vec::Vec<alloc::string::String>,
    pub(crate) func_prologue_native: alloc::collections::BTreeMap<usize, usize>,
    pub(crate) ssa_line_rows: LineRows,
    pub(crate) got_fixups: alloc::vec::Vec<GotFixup>,
    pub(crate) plt_call_fixups: alloc::vec::Vec<PltCallFixup>,
    pub(crate) data_fixups: alloc::vec::Vec<DataFixup>,
    pub(crate) user_extern_data_refs: alloc::vec::Vec<UserExternDataRef>,
    pub(crate) pending_func_fixups: alloc::vec::Vec<(usize, usize)>,
    pub(crate) tls_index_fixups: alloc::vec::Vec<TlsIndexFixup>,
    pub(crate) elf_tpoff_fixups: alloc::vec::Vec<ElfTpoffFixup>,
    /// The calls and the addresses of symbols that the unit does not define, in assembly, in the
    /// entry of a function, and in its end.
    pub(crate) asm_extern_call_sites: alloc::vec::Vec<UserExternCallSite>,
    pub(crate) asm_sym_fixups: alloc::vec::Vec<AsmSymFixup>,
    pub(crate) text_align: usize,
    pub(crate) label_relocs: alloc::vec::Vec<LabelReloc>,
    pub(crate) text_data_ranges: alloc::vec::Vec<(usize, usize)>,
    pub(crate) local_shift_bytes: alloc::collections::BTreeMap<usize, u32>,
    pub(crate) frame_stack: alloc::collections::BTreeMap<usize, FrameStack>,
    pub(crate) param_frame_offsets:
        alloc::collections::BTreeMap<usize, alloc::vec::Vec<Option<i64>>>,
    pub(crate) region_frame_offsets:
        alloc::collections::BTreeMap<usize, alloc::collections::BTreeMap<i64, Option<i64>>>,
    /// The code offsets by their PCs that `pc_to_native` does not have yet.
    pub(crate) placed: alloc::vec::Vec<(usize, usize)>,
    /// Entry PC to code offset, `usize::MAX` for a PC with no instruction. Only the state of the
    /// whole unit has it.
    pub(crate) pc_to_native: alloc::vec::Vec<usize>,
    pub(crate) rodata: RodataBuild,
}

/// What the assembly in the functions of a unit adds. Its labels, sections, and numbers are those
/// of the whole unit.
#[derive(Default)]
pub(crate) struct AsmOutput {
    sections: crate::badc_codegen::asm::AsmSectionSink,
    text_labels: alloc::vec::Vec<AsmTextLabel>,
    section_text_refs: alloc::vec::Vec<AsmSectionTextRef>,
    warnings: alloc::vec::Vec<(ValueId, Code, alloc::string::String)>,
}

impl AsmOutput {
    fn is_empty(&self) -> bool {
        self.sections.sections.len() == 0
            && self.text_labels.is_empty()
            && self.section_text_refs.is_empty()
            && self.warnings.is_empty()
    }
}

impl LowerState {
    fn new(listing: bool) -> Self {
        Self {
            code: CodeBuf::listed(listing),
            func_ent_pcs: alloc::vec::Vec::new(),
            func_ends: alloc::vec::Vec::new(),
            patchable_entries: alloc::vec::Vec::new(),
            mcount_sites: alloc::vec::Vec::new(),
            early_returns: alloc::vec::Vec::new(),
            seh_rows: alloc::vec::Vec::new(),
            a64_unwind: alloc::vec::Vec::new(),
            funclet_frames: alloc::collections::BTreeMap::new(),
            func_names: alloc::vec::Vec::new(),
            func_prologue_native: alloc::collections::BTreeMap::new(),
            ssa_line_rows: LineRows::default(),
            got_fixups: alloc::vec::Vec::new(),
            plt_call_fixups: alloc::vec::Vec::new(),
            data_fixups: alloc::vec::Vec::new(),
            user_extern_data_refs: alloc::vec::Vec::new(),
            pending_func_fixups: alloc::vec::Vec::new(),
            tls_index_fixups: alloc::vec::Vec::new(),
            elf_tpoff_fixups: alloc::vec::Vec::new(),
            asm_extern_call_sites: alloc::vec::Vec::new(),
            asm_sym_fixups: alloc::vec::Vec::new(),
            text_align: 16,
            label_relocs: alloc::vec::Vec::new(),
            text_data_ranges: alloc::vec::Vec::new(),
            local_shift_bytes: alloc::collections::BTreeMap::new(),
            frame_stack: alloc::collections::BTreeMap::new(),
            param_frame_offsets: alloc::collections::BTreeMap::new(),
            region_frame_offsets: alloc::collections::BTreeMap::new(),
            placed: alloc::vec::Vec::new(),
            pc_to_native: alloc::vec::Vec::new(),
            rodata: RodataBuild::default(),
        }
    }

    fn settle(&mut self) {
        for (pc, at) in self.placed.drain(..) {
            if let Some(slot) = self.pc_to_native.get_mut(pc) {
                *slot = at;
            }
        }
    }

    /// The early return of the function at the offset `begin`, if it has one.
    pub(crate) fn early_return_at(&self, begin: u32) -> Option<&EarlyReturn> {
        let found = self.early_returns.binary_search_by_key(&begin, |e| e.begin);
        found.ok().map(|i| &self.early_returns[i])
    }

    /// The emit outputs one function's lowering writes to, as disjoint
    /// borrows of the shared state.
    pub(crate) fn function_emit<'s>(&'s mut self, asm: &'s mut AsmOutput) -> FunctionEmit<'s> {
        FunctionEmit {
            cx: EmitCtx {
                code: &mut self.code,
                plt_call_fixups: &mut self.plt_call_fixups,
                data_fixups: &mut self.data_fixups,
                user_extern_data_refs: &mut self.user_extern_data_refs,
                pending_func_fixups: &mut self.pending_func_fixups,
                tls_index_fixups: &mut self.tls_index_fixups,
                elf_tpoff_fixups: &mut self.elf_tpoff_fixups,
                ssa_line_rows: &mut self.ssa_line_rows,
                placed: &mut self.placed,
                prologue_native: &mut self.func_prologue_native,
                asm_sections: &mut asm.sections,
                asm_extern_call_sites: &mut self.asm_extern_call_sites,
                asm_sym_fixups: &mut self.asm_sym_fixups,
                text_align: &mut self.text_align,
                label_relocs: &mut self.label_relocs,
                text_data_ranges: &mut self.text_data_ranges,
                local_shift_bytes: &mut self.local_shift_bytes,
                frame_stack: &mut self.frame_stack,
                asm_warnings: &mut asm.warnings,
                param_frame_offsets: &mut self.param_frame_offsets,
                region_frame_offsets: &mut self.region_frame_offsets,
                mcount_sites: &mut self.mcount_sites,
                early_returns: &mut self.early_returns,
                seh_rows: &mut self.seh_rows,
                a64_unwind: &mut self.a64_unwind,
                funclet_frames: &mut self.funclet_frames,
            },
            rodata: &mut self.rodata,
            asm_text_labels: &mut asm.text_labels,
            asm_section_text_refs: &mut asm.section_text_refs,
            got_fixups: &mut self.got_fixups,
        }
    }
}

/// [`EmitCtx`] plus the outputs a backend's function emit takes beside it,
/// all borrowed from one [`LowerState`].
pub(crate) struct FunctionEmit<'a> {
    pub(crate) cx: EmitCtx<'a>,
    pub(crate) rodata: &'a mut RodataBuild,
    pub(crate) asm_text_labels: &'a mut alloc::vec::Vec<AsmTextLabel>,
    pub(crate) asm_section_text_refs: &'a mut alloc::vec::Vec<AsmSectionTextRef>,
    pub(crate) got_fixups: &'a mut alloc::vec::Vec<GotFixup>,
}

/// Read-only inputs one function's lowering resolves names against.
pub(crate) struct FunctionInputs<'a> {
    /// The size and the alignment of the thread-local objects.
    pub(crate) tls: (usize, usize),
    /// `imm_data_extern` value id to cross-TU symbol name.
    pub(crate) extern_data_names: &'a alloc::collections::BTreeMap<u32, alloc::string::String>,
    /// `tls_addr_extern` value id to cross-TU symbol name.
    pub(crate) extern_tls_names:
        &'a alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef>,
    pub(crate) name2entpc: &'a alloc::collections::BTreeMap<alloc::string::String, usize>,
}

/// The per-target half of the lowering shell: encodings, stub bytes,
/// relocation kinds, and the callee tables one target derives and the
/// other does not. [`lower_unit`] owns the phase order and the
/// bookkeeping and reaches everything else through here.
pub(crate) trait LowerTarget: Sync {
    /// Branch placeholder the target's emit records for the post-walk
    /// fixup pass.
    type Fixup;
    /// What functions have on this target alone.
    type Output: Default + Send;

    /// Target tag in pass labels.
    const ARCH: &'static str;
    /// Target tag the shell's own diagnostics carry.
    const ERR_TAG: &'static str;
    /// Pass label for the block-walk timing line.
    const WALK_PASS: &'static str;
    /// `.align` in a file-scope asm block takes a power-of-two exponent.
    const FILE_ASM_ALIGN_POW2: bool;
    /// Comment syntax the file-scope asm blocks are parsed with.
    const FILE_ASM_COMMENTS: crate::badc_codegen::asm::AsmComments;
    /// `direct_pcrel` of a code reference to a weak definition's address.
    const WEAK_ADDR_PCREL: Option<i64>;

    /// The passes this target runs between the -O lists' last two.
    const PASSES: &'static [pipeline::Pass];

    /// Per-callee tables the target derives from the finished bodies.
    fn note_callees(&mut self, funcs: &[crate::badc_codegen::ir::FunctionSsa]);

    /// Per-callee facts from a cross-TU function declaration in this unit.
    fn note_extern_callee(&mut self, sym: &crate::badc_codegen::symbol::Symbol);

    /// Dump the allocated unit before the walk.
    #[cfg(feature = "std")]
    fn dump_unit<'f>(
        &self,
        _program: &Program,
        _funcs: impl Iterator<Item = (&'f FunctionSsa, &'f Allocation)>,
        _out: &mut dump::SsaDump,
    ) {
    }

    /// Dump one function after its walk.
    #[cfg(feature = "std")]
    fn dump_function(
        &self,
        _func: &crate::badc_codegen::ir::FunctionSsa,
        _alloc_for: &reg_alloc::Allocation,
        _ok: bool,
        _out: &mut dump::SsaDump,
    ) {
    }

    /// Bring the code stream to where `lead` more bytes reach the next
    /// function's entry alignment.
    fn align_entry(own: &mut Self::Output, st: &mut LowerState, fn_align: usize, lead: usize);

    /// Emit `n` no-ops ahead of the function symbol.
    fn entry_nops(code: &mut CodeBuf, n: u32);

    /// Lower one function's body.
    #[allow(clippy::too_many_arguments)]
    fn emit_function(
        &self,
        own: &mut Self::Output,
        fe: FunctionEmit<'_>,
        inputs: &FunctionInputs<'_>,
        func: &crate::badc_codegen::ir::FunctionSsa,
        alloc_for: &reg_alloc::Allocation,
        target: crate::badc_codegen::target::Target,
        native: &NativeOptions,
        imports: &ResolvedImports,
        entry: FunctionEntry,
    ) -> Emit;

    /// Take over what functions without assembly have that were emitted
    /// apart from the rest of the unit.
    fn join(own: &mut Self::Output, part: Self::Output, start: PartStart);

    /// Settle target-specific per-function output once the walk is done.
    fn after_functions(&self, st: &mut LowerState, native: &NativeOptions);

    /// The register and the distance from which the canonical frame address follows at the entry
    /// of a function, as DWARF numbers it.
    const FRAME_AT_ENTRY: (u64, i64);

    /// The functions with a frame, by their starts.
    fn described<'s>(
        own: &'s Self::Output,
        st: &'s LowerState,
    ) -> alloc::collections::BTreeMap<usize, Described<'s>>;

    /// The branch fixups the walk recorded, taken out of the output.
    fn take_fixups(own: &mut Self::Output) -> alloc::vec::Vec<Self::Fixup>;

    /// Code offset of the placeholder branch.
    fn fixup_native_offset(f: &Self::Fixup) -> usize;
    /// Entry PC the placeholder branch lands on.
    fn fixup_target_ent_pc(f: &Self::Fixup) -> usize;
    /// The placeholder is a tail branch rather than a call.
    fn fixup_is_tail(f: &Self::Fixup) -> bool;
    /// The placeholder forms the callee's address in a register, as
    /// `pending_func_fixups` do, and branches through it.
    fn fixup_is_long(_f: &Self::Fixup) -> bool {
        false
    }
    /// Whether a placeholder branch at code offset `from` reaches `to`.
    fn fixup_reaches(_from: usize, _to: usize) -> bool {
        true
    }

    /// Patch every placeholder branch with its resolved displacement.
    fn apply_fixups(
        code: &mut [u8],
        fixups: &[Self::Fixup],
        pc_to_native: &[usize],
        pc_extent: usize,
    ) -> Result<(), crate::badc_codegen::error::C5Error>;

    /// The address materialization at `at` as a load of the slot it addresses.
    fn address_to_slot_load(
        code: &mut [u8],
        at: usize,
    ) -> Result<(), crate::badc_codegen::error::C5Error>;

    /// Append one PLT trampoline per import; returns their code offsets.
    fn emit_plt_trampolines(
        code: &mut CodeBuf,
        got_fixups: &mut alloc::vec::Vec<GotFixup>,
        n_imports: usize,
    ) -> alloc::vec::Vec<usize>;

    /// Patch every import call placeholder to reach its trampoline.
    fn apply_plt_call_fixups(
        code: &mut [u8],
        fixups: &[PltCallFixup],
        trampoline_offsets: &[usize],
    ) -> Result<(), crate::badc_codegen::error::C5Error>;

    /// Code offset of the program entry, `usize::MAX` when the entry PC
    /// has no instruction.
    fn entry_native_offset(
        pc_to_native: &[usize],
        entry_pc: usize,
    ) -> Result<usize, crate::badc_codegen::error::C5Error>;

    /// CFI encoding parameters for the file-scope asm sections.
    fn cfi_target(native: &NativeOptions) -> cfi::CfiTarget;

    /// Move the target's own output into the finished `Build`.
    fn install(own: Self::Output, build: &mut Build);
}

/// The functions declared with the GNU C `error` or `warning` attribute.
fn call_diagnostic_functions(
    program: &Program,
) -> alloc::vec::Vec<&crate::badc_codegen::symbol::Symbol> {
    (program.symbols.iter())
        .filter(|s| s.is_fun_entity() && s.call_diagnostic.is_some())
        .collect()
}

/// The GNU C `error` and `warning` function attributes: each call `func` still
/// makes to one of the `marked` functions ([`call_diagnostic_functions`]),
/// which the optimizer did not remove, is diagnosed with the attribute's
/// message at the call.
fn report_call_diagnostics(
    sink: &mut Sink,
    program: &Program,
    imports: &ResolvedImports,
    marked: &[&crate::badc_codegen::symbol::Symbol],
    func: &crate::badc_codegen::ir::FunctionSsa,
) {
    use crate::badc_codegen::ir::Inst;
    if marked.is_empty() {
        return;
    }
    let marked = || marked.iter().copied();

    for (at, inst) in func.insts.iter().enumerate() {
        let callee = match inst {
            // A function's `val` is its entry, or an undefined one's stub.
            Inst::Call { target_pc, .. } => marked().find(|s| s.val as usize == *target_pc),
            Inst::CallExt { binding_idx, .. } => (imports.imports.iter())
                .find(|i| i.binding_idx == *binding_idx)
                .and_then(|i| marked().find(|s| s.link_name() == i.local_name)),
            _ => None,
        };
        let Some(sym) = callee else { continue };
        let Some((error, message)) = &sym.call_diagnostic else {
            continue;
        };
        let (code, kind) = match error {
            true => (Code::ATTRIBUTE_ERROR, "error"),
            false => (Code::ATTRIBUTE_WARNING, "warning"),
        };
        sink.emit(
            code,
            inst_loc(program, func, at).or_else(|| function_loc(program, func.ent_pc)),
            alloc::format!(
                "call to `{}` declared with attribute {kind}: {message} (in `{}`)",
                sym.name,
                func.name
            ),
        );
    }
}

/// An argument pack in a body lowered out of line, which GCC requires
/// inlined: an error. True when one is reported.
fn report_arg_packs(
    sink: &mut Sink,
    program: &Program,
    funcs: &[crate::badc_codegen::ir::FunctionSsa],
) -> bool {
    use crate::badc_codegen::ir::Inst;
    use crate::badc_codegen::op::Intrinsic;
    let mut found = false;
    for func in funcs {
        let held = func
            .insts
            .iter()
            .enumerate()
            .find_map(|(at, inst)| match inst {
                Inst::Call { call, .. }
                | Inst::CallIndirect { call, .. }
                | Inst::CallExt { call, .. }
                    if call.pack =>
                {
                    Some((at, "__builtin_va_arg_pack"))
                }
                Inst::Intrinsic { kind, .. } if *kind == Intrinsic::VaArgPackLen as i64 => {
                    Some((at, "__builtin_va_arg_pack_len"))
                }
                _ => None,
            });
        let Some((at, builtin)) = held else { continue };
        found = true;
        sink.emit(
            Code::INVALID_ARGUMENTS,
            inst_loc(program, func, at).or_else(|| function_loc(program, func.ent_pc)),
            alloc::format!(
                "`{builtin}()` in `{}`, which is not inlined at every call: it stands \
                 for the arguments of the call the function is inlined at",
                func.name
            ),
        );
    }
    found
}

/// The source position of `func`'s instruction `at`, when it has one.
pub(crate) fn inst_loc(
    program: &Program,
    func: &crate::badc_codegen::ir::FunctionSsa,
    at: usize,
) -> Option<crate::badc_codegen::diag::Loc> {
    let s = func.inst_src.get(at).copied().filter(|s| s.line > 0)?;
    let file = program.source_files.get(s.file as usize)?.clone();
    Some(crate::badc_codegen::diag::Loc::in_unit(
        file, s.line, s.offset,
    ))
}

/// Where the function entered at `ent_pc` is defined, for a report the
/// lowering makes about it; `None` when no symbol records a line.
fn function_loc(program: &Program, ent_pc: usize) -> Option<crate::badc_codegen::diag::Loc> {
    use crate::badc_codegen::symbol::SymbolClass;
    let sym = program.symbols.iter().find(|s| {
        s.class == SymbolClass::Fun as i64
            && s.defined_here
            && s.val as usize == ent_pc
            && s.binding.decl_line > 0
    })?;
    let file = program
        .source_files
        .get(sym.binding.decl_file as usize)?
        .clone();
    let line = sym.binding.decl_line as u32;
    Some(match sym.binding.decl_offset {
        Some(offset) => crate::badc_codegen::diag::Loc::in_unit(file, line, offset),
        None => crate::badc_codegen::diag::Loc::new(file, line),
    })
}

/// The reports a lowering hands its caller. A row the command line
/// raised to an error does not unwind at its site; it fails the
/// lowering here, as the front end and the linker fail at their phase
/// boundaries, carrying every report the lowering produced.
fn reported(
    sink: &mut Sink,
) -> Result<alloc::vec::Vec<Diagnostic>, crate::badc_codegen::error::C5Error> {
    let out = sink.take();
    if sink.has_errors() {
        return Err(crate::badc_codegen::error::C5Error::Compile(out));
    }
    Ok(out)
}

/// The branch fixups of a lowered unit: a call to a function another unit
/// defines, or one the linker resolves by name, becomes a call site to
/// relocate by name; one beyond the branch's reach becomes a far site in a
/// relocatable unit and an error otherwise; the rest are patched in place.
#[allow(clippy::type_complexity)]
fn resolve_call_fixups<B: LowerTarget>(
    own: &mut B::Output,
    st: &mut LowerState,
    extern_pc_lookup: &alloc::collections::BTreeMap<usize, &str>,
    reloc_ctx: &RelocCalleeCtx,
    pc_extent: usize,
    relocatable: bool,
) -> Result<
    (
        alloc::vec::Vec<UserExternCallSite>,
        alloc::vec::Vec<FarBranchSite>,
    ),
    crate::badc_codegen::error::C5Error,
> {
    let mut far_branch_sites = alloc::vec::Vec::new();
    // Seeded with the inline-asm branch sites whose target this unit does
    // not define; they take the same by-name relocation.
    let mut user_extern_call_sites = core::mem::take(&mut st.asm_extern_call_sites);
    let resolved_fixups: alloc::vec::Vec<B::Fixup> = {
        let fixups = B::take_fixups(own);
        let mut out = alloc::vec::Vec::with_capacity(fixups.len());
        for f in fixups {
            let instr_offset = B::fixup_native_offset(&f);
            let target_ent_pc = B::fixup_target_ent_pc(&f);
            let is_tail = B::fixup_is_tail(&f);
            if B::fixup_is_long(&f) {
                let is_relocated = extern_pc_lookup.contains_key(&target_ent_pc)
                    || reloc_ctx.in_named_section(instr_offset)
                    || (reloc_ctx.reloc_callee(instr_offset, target_ent_pc)).is_some();
                match is_relocated {
                    true => st.pending_func_fixups.push((instr_offset, target_ent_pc)),
                    false => out.push(f),
                }
                continue;
            }
            if let Some(name) = extern_pc_lookup.get(&target_ent_pc) {
                user_extern_call_sites.push(UserExternCallSite {
                    instr_offset,
                    symbol_name: (*name).into(),
                    is_tail,
                });
            } else if let Some(name) = reloc_ctx.reloc_callee(instr_offset, target_ent_pc) {
                user_extern_call_sites.push(UserExternCallSite {
                    instr_offset,
                    symbol_name: name.into(),
                    is_tail,
                });
            } else if let Some(&target) = (st.pc_to_native.get(target_ent_pc))
                .filter(|&&t| t != usize::MAX && !B::fixup_reaches(instr_offset, t))
            {
                if !relocatable {
                    return Err(branch_beyond_reach(instr_offset, target));
                }
                far_branch_sites.push(FarBranchSite {
                    instr_offset,
                    target,
                    is_tail,
                });
            } else {
                out.push(f);
            }
        }
        out
    };
    B::apply_fixups(&mut st.code, &resolved_fixups, &st.pc_to_native, pc_extent)?;
    Ok((user_extern_call_sites, far_branch_sites))
}

/// The fixups of the function addresses a unit takes: the callee's body,
/// or a reference by name to one another unit defines or that may be
/// preempted.
fn resolve_func_fixups<B: LowerTarget>(
    st: &mut LowerState,
    extern_pc_lookup: &alloc::collections::BTreeMap<usize, &str>,
    reloc_ctx: &RelocCalleeCtx,
    pc_extent: usize,
) -> Result<alloc::vec::Vec<FuncFixup>, crate::badc_codegen::error::C5Error> {
    use crate::badc_codegen::error::C5Error;
    let mut func_fixups: alloc::vec::Vec<FuncFixup> =
        alloc::vec::Vec::with_capacity(st.pending_func_fixups.len());
    for (instr_offset, target_ent_pc) in core::mem::take(&mut st.pending_func_fixups) {
        // Cross-TU target: the placeholder ent_pc has no entry in
        // `pc_to_native`. Route to the same named-symbol channel that data
        // extern refs use; the linker resolves the address pair to
        // `text_vaddr + target` via the data_abs_relocs Text-section path.
        if let Some(&name) = extern_pc_lookup.get(&target_ent_pc) {
            st.user_extern_data_refs.push(UserExternDataRef {
                instr_offset,
                symbol_name: (*name).into(),
                direct_pcrel: None,
                import_slot: false,
            });
            continue;
        }
        // A weak definition another component may preempt is reached as
        // any interposable one is, through its GOT entry.
        if let Some(name) = reloc_ctx.interposable_target(target_ent_pc) {
            st.user_extern_data_refs.push(UserExternDataRef {
                instr_offset,
                symbol_name: name.into(),
                direct_pcrel: None,
                import_slot: false,
            });
            continue;
        }
        if let Some(name) = reloc_ctx.weak_target(target_ent_pc) {
            st.user_extern_data_refs.push(UserExternDataRef {
                instr_offset,
                symbol_name: name.into(),
                direct_pcrel: B::WEAK_ADDR_PCREL,
                import_slot: false,
            });
            continue;
        }
        if target_ent_pc > pc_extent {
            return Err(C5Error::internal(alloc::format!(
                "native codegen{tag}: function pointer target {target_ent_pc} past end of PC space",
                tag = B::ERR_TAG,
            )));
        }
        let target = st.pc_to_native[target_ent_pc];
        if target == usize::MAX {
            return Err(C5Error::internal(alloc::format!(
                "native codegen{tag}: function pointer target {target_ent_pc} did not land on an instruction",
                tag = B::ERR_TAG,
            )));
        }
        func_fixups.push(FuncFixup {
            instr_offset,
            target_native_offset: target,
            addend: 0,
            part: AddrPart::Whole,
        });
    }
    Ok(func_fixups)
}

/// The address of an import (C99 6.5.9p6) in a final image: the import
/// from the GOT where the loader binds slots, else the slots' trampoline,
/// else the PLT stub.
fn import_address_fixups<B: LowerTarget>(
    st: &mut LowerState,
    program: &Program,
    imports: &ResolvedImports,
    plt_trampoline_offsets: &[usize],
    func_fixups: &mut alloc::vec::Vec<FuncFixup>,
) -> Result<(), crate::badc_codegen::error::C5Error> {
    let slot_trampolines: alloc::collections::BTreeMap<i64, usize> =
        (program.sys_trampolines.iter())
            .filter_map(|&(pc, binding)| {
                let at = *st.pc_to_native.get(pc as usize)?;
                (at != usize::MAX).then_some((binding, at))
            })
            .collect();
    for fx in st.plt_call_fixups.iter().filter(|fx| fx.is_addr) {
        if program.bind_trampoline_slots {
            B::address_to_slot_load(&mut st.code, fx.instr_offset)?;
            st.got_fixups.push(GotFixup {
                instr_offset: fx.instr_offset,
                part: AddrPart::Whole,
                import_index: fx.import_index,
                is_data_load: true,
            });
            continue;
        }
        let binding = imports.imports[fx.import_index].binding_idx;
        func_fixups.push(FuncFixup {
            instr_offset: fx.instr_offset,
            target_native_offset: (slot_trampolines.get(&binding).copied())
                .unwrap_or(plt_trampoline_offsets[fx.import_index]),
            addend: 0,
            part: AddrPart::Whole,
        });
    }
    Ok(())
}

/// The native offset of a unit's entry: none in an object or a unit without
/// one, which takes the start of the text, else its instruction's.
fn entry_offset<B: LowerTarget>(
    st: &LowerState,
    program: &Program,
    native: &NativeOptions,
) -> Result<usize, crate::badc_codegen::error::C5Error> {
    use crate::badc_codegen::error::C5Error;
    Ok(
        if native.output_kind == OutputKind::Relocatable || program.entry_name.is_none() {
            // Relocatable objects carry no entry point; the linker picks it once
            // every TU is merged. Nor does a unit compiled without one. `entry_pc`
            // may legitimately be 0 here (`--no-entry-point` / `-c` on a TU
            // without `main`) and need not land on a real instruction.
            st.pc_to_native
                .get(program.entry_pc)
                .copied()
                .filter(|&n| n != usize::MAX)
                .unwrap_or(0)
        } else {
            let off = B::entry_native_offset(&st.pc_to_native, program.entry_pc)?;
            if off == usize::MAX {
                return Err(C5Error::internal(alloc::format!(
                    "native codegen{tag}: entry_pc {pc} did not align with any instruction start",
                    tag = B::ERR_TAG,
                    pc = program.entry_pc,
                )));
            }
            off
        },
    )
}

/// Writes the table of the frames of the functions from `first` on, which are in `section`,
/// behind them.
fn write_frame_table<B: LowerTarget>(
    own: &B::Output,
    st: &mut LowerState,
    program: &Program,
    tables: &[(Option<alloc::string::String>, usize)],
    (section, first): (&Option<alloc::string::String>, usize),
) {
    let Some((_, table)) = tables.iter().find(|t| t.0 == *section) else {
        return;
    };
    let starts = st.func_ent_pcs.iter().map(|&pc| st.pc_to_native[pc]);
    let ends = starts.zip(st.func_ends.iter().copied()).skip(first);
    let ends: alloc::vec::Vec<_> = ends.collect();
    let known = &program.frames.names;
    let named = |pc: &usize| known.get(pc).map(alloc::string::String::as_str);
    let names = match known.is_empty() {
        true => alloc::vec::Vec::new(),
        false => st.func_ent_pcs[first..].iter().map(named).collect(),
    };
    let line_rows = core::mem::take(&mut st.ssa_line_rows);
    let all_rows = &line_rows.rows[..];
    let rows = if known.is_empty() { &[][..] } else { all_rows };
    let files = &program.source_files;
    let traced = Traced { names, rows, files };
    place_frame_table::<B>(own, st, *table, &ends, &traced);
    st.ssa_line_rows = line_rows;
}

/// Writes the table for the functions between `ends` as the code of the function `table`.
fn place_frame_table<B: LowerTarget>(
    own: &B::Output,
    st: &mut LowerState,
    table: usize,
    ends: &[(usize, usize)],
    traced: &Traced<'_>,
) {
    let end = st.code.len();
    while !st.code.len().is_multiple_of(4) {
        st.code.push(0);
    }
    let at = st.code.len();
    if at != end {
        st.text_data_ranges.push((end, at - end));
    }
    let bytes = frame_table(at, B::FRAME_AT_ENTRY, ends, &B::described(own, st), traced);
    st.code.extend_from_slice(&bytes);
    st.text_data_ranges.push((at, bytes.len()));
    st.pc_to_native[table] = at;
}

/// Place a function's entry: align it, write the sanitizer prefix ahead of
/// it, open its patchable no-op area, and record where it starts.
fn place_entry<B: LowerTarget>(
    own: &mut B::Output,
    st: &mut LowerState,
    func_ssa: &crate::badc_codegen::ir::FunctionSsa,
    entry: &FunctionEntry,
    align: usize,
) {
    let ent_pc = func_ssa.ent_pc;
    // `-fmin-function-alignment=N`: the function's first byte starts at a
    // multiple of N, the gap filled with no-ops. Under
    // `-fpatchable-function-entry` that byte opens the no-op area, of
    // which `nops_before` precede the symbol.
    st.text_align = st.text_align.max(align);
    // Under `-fsanitize=function` the 8 bytes ahead of the symbol hold
    // the signature and the type hash, unless no-ops take them.
    let prefix = func_ssa.type_hash.filter(|_| entry.nops_before == 0);
    let lead = prefix.map_or(0, |h| if h.bounds.is_some() { 16 } else { 8 });
    B::align_entry(own, st, align, lead);
    if let Some(hash) = prefix {
        st.text_data_ranges.push((st.code.len(), lead));
        if let Some(bounds) = hash.bounds {
            st.code.extend_from_slice(&u64::from(bounds).to_le_bytes());
        }
        st.code.extend_from_slice(&hash.prefix().to_le_bytes());
    }
    if entry.nops_before + entry.nops_after > 0 {
        st.patchable_entries.push(EntryArea {
            func: st.func_ent_pcs.len(),
            start: st.code.len(),
        });
    }
    B::entry_nops(&mut st.code, entry.nops_before);
    st.code.begin_function();
    st.ssa_line_rows.begin_function();
    st.placed.push((ent_pc, st.code.len()));
    st.func_ent_pcs.push(ent_pc);
    st.func_names.push(func_ssa.name.clone());
}

/// The names of the symbols a function's extern data and thread-local
/// values reference, by value id, which its fixups carry.
fn extern_symbol_names(
    symbols: &[crate::badc_codegen::symbol::Symbol],
    func_ssa: &crate::badc_codegen::ir::FunctionSsa,
) -> (
    alloc::collections::BTreeMap<u32, alloc::string::String>,
    alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef>,
) {
    // Pre-resolve every `imm_data_extern` and `tls_addr_extern` value id
    // to its symbol name once per function so the emit can tag the
    // matching fixup with the cross-TU name.
    let extern_data_names: alloc::collections::BTreeMap<u32, alloc::string::String> = func_ssa
        .extern_imm_data_refs
        .iter()
        .map(|(v, sym_idx)| (*v, symbols[*sym_idx as usize].link_name().into()))
        .collect();
    let extern_tls_names: alloc::collections::BTreeMap<u32, crate::badc_codegen::TlsSymbolRef> =
        func_ssa
            .extern_tls_refs
            .iter()
            .map(|(v, sym_idx)| {
                let sym = &symbols[*sym_idx as usize];
                let name = sym.link_name().into();
                (
                    *v,
                    crate::badc_codegen::TlsSymbolRef {
                        name,
                        defined_here: sym.defined_here,
                    },
                )
            })
            .collect();
    (extern_data_names, extern_tls_names)
}

/// The diagnostics a lowered function raises: its frame past
/// `-Wframe-larger-than`, a stack-protector gap, its calls' diagnostic
/// attributes, and its asm statements' warnings.
fn report_function_diagnostics(
    sink: &mut Sink,
    (st, asm): (&LowerState, &mut AsmOutput),
    program: &Program,
    imports: &ResolvedImports,
    native: &NativeOptions,
    marked: &[&crate::badc_codegen::symbol::Symbol],
    func_ssa: &crate::badc_codegen::ir::FunctionSsa,
) {
    if let Some(bound) = native.frame_larger_than
        && let Some(stack) = st.frame_stack.get(&func_ssa.ent_pc)
        && u64::from(stack.total()) > bound
    {
        sink.emit(
            Code::FRAME_LARGER_THAN,
            function_loc(program, func_ssa.ent_pc),
            alloc::format!(
                "function `{name}`: stack frame of {bytes} bytes exceeds the \
                 {bound}-byte bound: {parts}",
                name = func_ssa.name,
                bytes = stack.total(),
                parts = stack.describe(),
            ),
        );
    }
    if let Some(note) = stack_protector_gap(native.stack_protect, func_ssa) {
        sink.emit(
            Code::STACK_PROTECTOR,
            function_loc(program, func_ssa.ent_pc),
            note,
        );
    }
    report_call_diagnostics(sink, program, imports, marked, func_ssa);
    let mut asm_warnings = core::mem::take(&mut asm.warnings);
    asm_warnings.dedup();
    for (site, code, text) in asm_warnings {
        let at = inst_loc(program, func_ssa, site as usize);
        sink.emit(
            code,
            at.or_else(|| function_loc(program, func_ssa.ent_pc)),
            text,
        );
    }
}

/// The rewrites and marks `f` takes once every mid-end fold has run: the
/// branch-condition forms, the static asm operands, the indexed, absolute and
/// PC-relative addressing forms, and the general-registers-only and TLS-model
/// settings.
fn prepare_for_allocation(
    f: &mut FunctionSsa,
    target: crate::badc_codegen::target::Target,
    native: &NativeOptions,
    (abs32, extern_abs): (bool, bool),
) -> Result<(), crate::badc_codegen::error::C5Error> {
    passes::constfold_branch::strip_zero_test_conds(f);
    passes::constfold_branch::low_word_xor_to_compare(f, target.is_x86_64());
    if native.optimizes() {
        passes::constfold_branch::test_decrements(f);
    }
    crate::badc_codegen::asm::mark_static_operands(f);
    if target.is_x86_64() && native.optimizes() {
        passes::index_fold::fold_indexed_disp(f);
    }
    if abs32 {
        passes::index_fold::mark_abs_bases(f, extern_abs);
    }
    if target.is_x86_64() {
        passes::index_fold::mark_pc_rel_accesses(f, native.strict_align, extern_abs);
    }
    f.general_regs_only = native.no_fp_regs;
    if native.no_fp_regs && passes::general_regs::run(f, target).is_err() {
        return Err(crate::badc_codegen::error::C5Error::hard(
            Code::GENERAL_REGS_ONLY,
            alloc::format!(
                "function `{}` computes or passes a floating-point value, which needs the \
                 floating-point registers -mno-sse / -mgeneral-regs-only withhold",
                f.name
            ),
        ));
    }
    f.tls_dynamic = native.pic
        && !native.pie
        && matches!(
            target,
            crate::badc_codegen::target::Target::ElfX64(_)
                | crate::badc_codegen::target::Target::ElfAarch64(_)
        );
    Ok(())
}

/// The functions that are allocated and emitted at a time: at least so many,
/// and more as long as they have fewer instructions than this together.
pub(crate) const RUN_FUNCTIONS: usize = 128;
const RUN_INSTS: usize = 1 << 18;

fn next_run(rest: &mut impl Iterator<Item = FunctionSsa>) -> alloc::vec::Vec<FunctionSsa> {
    let most = match crate::badc_codegen::ssa::thread_state::settings().short_runs {
        true => 0,
        false => RUN_INSTS,
    };
    let (mut run, mut insts) = (alloc::vec::Vec::new(), 0);
    while run.len() < RUN_FUNCTIONS || insts < most {
        let Some(f) = rest.next() else { break };
        insts += f.insts.len();
        run.push(f);
    }
    run
}

/// Whether each function is a part of its own, for a test or for all of the
/// process with `BADC_SINGLE_PARTS`.
fn single_parts() -> bool {
    #[cfg(feature = "codegen_test")]
    if std::env::var_os("BADC_SINGLE_PARTS").is_some() {
        return true;
    }
    crate::badc_codegen::ssa::thread_state::settings().single_parts
}

/// What a thread has made of functions that follow one another.
enum Part<O> {
    Apart(alloc::boxed::Box<Apart<O>>),
    /// A function to emit in its place.
    InPlace(alloc::boxed::Box<Allocation>),
}

/// The code of functions of one section, emitted apart from the rest of the
/// unit, as if it began at an aligned offset 0.
struct Apart<O> {
    count: usize,
    st: LowerState,
    own: O,
    /// Why the last function has no code.
    failed: Option<Unsupported>,
}

/// What emitting a function reads from the rest of its unit.
struct UnitEmission<'a, B> {
    backend: &'a B,
    symbols: &'a [crate::badc_codegen::symbol::Symbol],
    tls: (usize, usize),
    name2entpc: alloc::collections::BTreeMap<alloc::string::String, usize>,
    /// The functions with an alignment of their own.
    code_aligns: alloc::collections::BTreeMap<&'a str, usize>,
    fn_align: usize,
    target: crate::badc_codegen::target::Target,
    native: &'a NativeOptions,
    imports: &'a ResolvedImports,
    listing: bool,
    /// The functions are looked at one after the other, for a dump.
    in_place: bool,
}

impl<B: LowerTarget> UnitEmission<'_, B> {
    fn align_of(&self, f: &FunctionSsa) -> usize {
        let own = self.code_aligns.get(f.name.as_str());
        self.fn_align.max(own.copied().unwrap_or(1))
    }

    /// Whether the code of `f` is the same behind any other function. The
    /// labels, the sections, and the alignment of assembly belong to the
    /// whole unit, and a funclet reads the frame of the function around it.
    fn goes_apart(&self, f: &FunctionSsa) -> bool {
        let reads_unit =
            |i: &Inst| matches!(i, Inst::InlineAsm { .. } | Inst::ParentLocalAddr { .. });
        !self.in_place
            && f.type_hash.is_none()
            && self.align_of(f) == self.fn_align
            && !f.insts.iter().any(reads_unit)
    }

    fn emit(
        &self,
        own: &mut B::Output,
        (st, asm): (&mut LowerState, &mut AsmOutput),
        f: &FunctionSsa,
        allocation: &Allocation,
    ) -> Emit {
        let entry = FunctionEntry::of(f, self.native);
        place_entry::<B>(own, st, f, &entry, self.align_of(f));
        let (extern_data_names, extern_tls_names) = extern_symbol_names(self.symbols, f);
        let inputs = FunctionInputs {
            tls: self.tls,
            extern_data_names: &extern_data_names,
            extern_tls_names: &extern_tls_names,
            name2entpc: &self.name2entpc,
        };
        self.backend.emit_function(
            own,
            st.function_emit(asm),
            &inputs,
            f,
            allocation,
            self.target,
            self.native,
            self.imports,
            entry,
        )?;
        st.func_ends.push(st.code.len());
        Ok(())
    }

    /// Allocates functions that follow one another and emits those that can
    /// go apart, up to the first that has no code.
    fn parts(
        &self,
        funcs: &mut [FunctionSsa],
        allocate: impl Fn(&mut FunctionSsa) -> Allocation,
    ) -> alloc::vec::Vec<Part<B::Output>> {
        let mut parts = alloc::vec::Vec::new();
        let mut asm = AsmOutput::default();
        let single = single_parts();
        for i in 0..funcs.len() {
            let allocation = allocate(&mut funcs[i]);
            let f = &funcs[i];
            if !self.goes_apart(f) {
                parts.push(Part::InPlace(alloc::boxed::Box::new(allocation)));
                continue;
            }
            let goes_on = i > 0 && funcs[i - 1].section == f.section && !single;
            if !goes_on || !matches!(parts.last(), Some(Part::Apart(_))) {
                parts.push(Part::Apart(alloc::boxed::Box::new(Apart {
                    count: 0,
                    st: LowerState::new(self.listing),
                    own: B::Output::default(),
                    failed: None,
                })));
            }
            if let Some(Part::Apart(part)) = parts.last_mut() {
                part.count += 1;
                let to = (&mut part.st, &mut asm);
                part.failed = self.emit(&mut part.own, to, f, &allocation).err();
                if part.failed.is_some() {
                    break;
                }
            }
        }
        assert!(asm.is_empty(), "a function without assembly has added some");
        parts
    }
}

/// What allocating a function reads from the rest of its unit. At -O the
/// operand-free values are set again past the calls they would otherwise
/// cross, then each function is allocated and reallocated with its
/// loop-invariant materializations hoisted and with the spilled values'
/// call-free reuse runs split out; a retry is kept only when it lowers the
/// function's loop-weighted cost.
struct UnitAllocation<'a> {
    pipeline: pipeline::Pipeline,
    target: crate::badc_codegen::target::Target,
    native: &'a NativeOptions,
    objects: &'a [(i64, i64)],
    data_len: usize,
    call_summaries: alias::CallSummaries,
    cx: selection::Context<'a>,
    limits: Option<pressure::Limits>,
}

impl<'a> UnitAllocation<'a> {
    fn new(
        pipeline: pipeline::Pipeline,
        funcs: &[FunctionSsa],
        program: &Program,
        target: crate::badc_codegen::target::Target,
        native: &'a NativeOptions,
        objects: &'a [(i64, i64)],
    ) -> Self {
        let call_summaries = if native.optimizes() {
            alias::CallSummaries::compute(funcs, program, objects)
        } else {
            alias::CallSummaries::empty()
        };
        Self {
            pipeline,
            target,
            native,
            objects,
            data_len: program.data.len() + program.zero_fill_len,
            call_summaries,
            cx: selection::Context::new(target, native),
            limits: native
                .optimizes()
                .then(|| pressure::Limits::new(target, native.fixed_regs)),
        }
    }

    /// Allocates `funcs`, a run of the unit's functions, with the checks that
    /// follow the pass, and emits those that can go apart from the rest; the
    /// caller times the runs together.
    fn allocate<B: LowerTarget>(
        &self,
        funcs: &mut alloc::vec::Vec<FunctionSsa>,
        emission: &UnitEmission<'_, B>,
    ) -> alloc::vec::Vec<Part<B::Output>> {
        let verify = self.pipeline.verify;
        let label = "ssa::reg_alloc::allocate";
        let parts = self.pipeline.run_untimed(label, funcs, |funcs| {
            let allocate = |f: &mut FunctionSsa| self.allocate_one(f, verify);
            pool::map_chunks(funcs, |funcs| emission.parts(funcs, allocate))
        });
        if verify {
            for f in funcs.iter_mut() {
                f.use_counts = Default::default();
            }
        }
        parts
    }

    /// Allocate `f` from its own body and what [`UnitAllocation`] holds.
    fn allocate_one(&self, f: &mut FunctionSsa, verify: bool) -> Allocation {
        let (target, native, cx) = (self.target, self.native, self.cx);
        if target.is_x86_64() {
            vector_slots::fp_lane_loads(f);
            f.frees_rbp = crate::badc_codegen::x86_64::emit::frame_pointer_free(f, target, native);
        } else if matches!(target, crate::badc_codegen::target::Target::ElfAarch64(_)) {
            f.frees_rbp = crate::badc_codegen::aarch64::emit::frame_pointer_free(f, target, native);
        }
        mem2reg::zero_read_undefs(f);
        let allocation = if let Some(limits) = &self.limits
            && !f.has_seh()
        {
            let capacity = limits.of(f);
            if native.vectorize_loops && capacity.total[1] >= 8 {
                passes::vectorize::rows::run(f, self.objects);
            }
            let crowded = pressure_order::lower_peaks(f, capacity);
            remat::split_ranges(f, target, &crowded);
            licm::allocate_hoisted_with_summaries(
                f,
                cx,
                self.data_len,
                self.objects,
                &self.call_summaries,
            )
        } else {
            reg_alloc::allocate_in(f, cx)
        };
        // Verification checks the held tables at the end of the pass.
        if !verify {
            f.use_counts = Default::default();
        }
        allocation
    }
}

/// Lower one translation unit: SSA production, the optimizer pipeline,
/// register allocation, the per-function walk, and the post-walk fixup and
/// trampoline passes.
#[allow(clippy::too_many_arguments)]
pub fn lower_unit<B: LowerTarget>(
    evaluate: passes::ipsccp::CtfeEvaluator,
    mut b: B,
    program: &Program,
    target: crate::badc_codegen::target::Target,
    native: NativeOptions,
    imports: &ResolvedImports,
    prebuilt: Option<shadow::PrebuiltSsa>,
    mode: LowerMode,
) -> Result<Build, crate::badc_codegen::error::C5Error> {
    use crate::badc_codegen::error::C5Error;

    // Asm label numbering restarts per lowering; see
    // `crate::badc_codegen::asm::reset_asm_instance`.
    crate::badc_codegen::asm::reset_asm_instance();
    let mut st = LowerState::new(native.listing && mode == LowerMode::Full);
    let mut asm = AsmOutput::default();
    if !cfg!(feature = "assembler") && !program.file_asm.is_empty() {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            crate::badc_codegen::asm::NO_ASSEMBLER,
        ));
    }
    crate::badc_codegen::asm::materialize_file_asm(
        &program.file_asm,
        crate::badc_codegen::asm::AsmDialect::of(B::FILE_ASM_ALIGN_POW2, target.binary_format()),
        B::FILE_ASM_COMMENTS,
        &|blocks| {
            crate::badc_codegen::encode_file_asm_section_code(blocks, target, native.elf_class)
                .map(|_| ())
        },
        &mut asm.sections,
    )
    .map_err(|m| C5Error::hard(Code::ASSEMBLER, alloc::format!("<file-scope asm>: {m}")))?;
    // The unit's validation reported the warnings this layout repeats.
    asm.sections.warnings.clear();

    // Where the lowering reports. A codegen diagnostic has no position in
    // the translation unit, so the pragmas never apply to one and the
    // control layer stays empty.
    let mut sink = Sink::new(native.diag.clone(), program.diag_control.clone());

    // Lift the program into SSA once and run the optimizer pipeline, then
    // register allocation per function. A recompaction retry supplies the
    // post-inline bodies directly; the walk and the -O passes that produced
    // them are skipped, the rest of the pipeline runs unchanged.
    let pipeline = pipeline::Pipeline {
        arch: B::ARCH,
        verify: cfg!(debug_assertions) || native.verify_ssa,
    };
    let pipeline::OptimizedUnit {
        funcs: mut ssa_funcs,
        promoted_local_slots,
        coalesced_slot_remap,
        objects,
        data_liveness,
    } = pipeline::optimize_unit(
        evaluate,
        program,
        target,
        &native,
        imports,
        prebuilt,
        mode,
        B::ARCH,
        B::PASSES,
        &mut sink,
    )?;
    // Written only under the `std` dump path; the Build field is
    // unconditional.
    #[cfg(feature = "std")]
    let mut ssa_dump = dump::SsaDump::default();
    // The probe's caller relowers the kept bodies; they move into the report.
    if let Some(dl) = data_liveness {
        return Ok(Build {
            diagnostics: reported(&mut sink)?,
            data_liveness: Some(dl),
            stopped_at_data_liveness: true,
            ..Default::default()
        });
    }
    if report_arg_packs(&mut sink, program, &ssa_funcs) {
        return Err(crate::badc_codegen::error::C5Error::Compile(sink.take()));
    }
    // Upper bound on ent_pcs the lowering will reference. The walker stamps
    // `ent_pc` / `end_pc` against the ent_pc space, and the dense
    // `pc_to_native` table holds every reachable PC.
    let pc_extent = pc_extent_for_lowering(program, &ssa_funcs);
    st.pc_to_native = alloc::vec![usize::MAX; pc_extent + 1];
    // The tables of the frames take the place of their code.
    let mut frame_tables = alloc::vec::Vec::new();
    if !program.frames.tables.is_empty() {
        for f in ssa_funcs.extract_if(.., |f| program.frames.tables.contains(&f.ent_pc)) {
            frame_tables.push((f.section, f.ent_pc));
        }
    }
    b.note_callees(&ssa_funcs);
    {
        let extern_pcs: alloc::collections::BTreeSet<usize> = program
            .extern_function_imports
            .iter()
            .map(|(pc, _)| *pc)
            .collect();
        for sym in &program.symbols {
            if !sym.is_fun_entity() || sym.defined_here || !extern_pcs.contains(&(sym.val as usize))
            {
                continue;
            }
            b.note_extern_callee(sym);
        }
    }
    // Branch on a zero test's operand directly. Immediately before
    // allocation so every mid-end fold keyed on the compare shape has
    // run.
    let abs32 = native.abs32_addrs(target);
    let extern_abs = abs32 && native.code_model == crate::badc_codegen::target::CodeModel::Kernel;
    let failed = pool::map_mut(&mut ssa_funcs, |f| {
        let prepared = prepare_for_allocation(f, target, &native, (abs32, extern_abs));
        prepared.err().map(alloc::boxed::Box::new)
    });
    if let Some(e) = failed.into_iter().flatten().next() {
        return Err(*e);
    }
    #[cfg(feature = "codegen_test")]
    let compaction = std::env::var_os("BADC_COMPACT_DEAD").map(|s| s != "0");
    #[cfg(not(feature = "codegen_test"))]
    let compaction: Option<bool> = None;
    if native.optimizes() && compaction != Some(false) {
        let _removed: usize = pipeline.run("ssa::tape::compact_dead", &mut ssa_funcs, |funcs| {
            funcs
                .iter_mut()
                .map(|f| tape::compact_dead(f, compaction == Some(true)))
                .sum()
        });
        #[cfg(feature = "codegen_test")]
        if compaction == Some(true) {
            std::eprintln!("badc: compacted {_removed} dead arithmetic and phi rows");
        }
    }
    let unit_alloc = UnitAllocation::new(pipeline, &ssa_funcs, program, target, &native, &objects);
    let name2entpc: alloc::collections::BTreeMap<alloc::string::String, usize> = ssa_funcs
        .iter()
        .map(|f| (f.name.clone(), f.ent_pc))
        .collect();
    let fn_align = native.min_function_alignment.max(1) as usize;
    let fn_align = if native.branch_padding() != crate::badc_codegen::BranchPadding::Off
        && target.is_x86_64()
    {
        fn_align.max(32)
    } else {
        fn_align
    };
    st.text_align = st.text_align.max(fn_align);
    // `aligned(N)` on a function raises its own entry's boundary.
    let code_aligns: alloc::collections::BTreeMap<&str, usize> = (program.symbols.iter())
        .filter(|s| {
            s.code_align > 1 && s.class == crate::badc_codegen::symbol::SymbolClass::Fun as i64
        })
        .map(|s| (s.def_link_name(), s.code_align as usize))
        .collect();
    let marked = call_diagnostic_functions(program);
    #[cfg(feature = "std")]
    let timed = time_passes_enabled();
    #[cfg(feature = "std")]
    let (mut alloc_us, mut emit_us) = (0u128, 0u128);
    let relocatable = native.output_kind == OutputKind::Relocatable;
    let mut emitted = alloc::vec::Vec::new();
    #[cfg(feature = "std")]
    let is_dumped = dump::enabled(&native);
    #[cfg(not(feature = "std"))]
    let is_dumped = false;
    #[cfg(feature = "codegen_test")]
    let is_profiled = pressure::profiling();
    #[cfg(not(feature = "codegen_test"))]
    let is_profiled = false;
    let emission = UnitEmission {
        backend: &b,
        symbols: &program.symbols,
        tls: (program.tls_len(), program.tls_align),
        name2entpc,
        code_aligns,
        fn_align,
        target,
        native: &native,
        imports,
        listing: st.code.listing(),
        in_place: is_dumped || is_profiled,
    };
    let mut own = B::Output::default();
    // Functions are allocated and emitted a run at a time, and dropped with
    // their allocations.
    let mut pending = ssa_funcs.into_iter();
    let (mut section, mut described) = (None, 0);
    loop {
        let mut run = next_run(&mut pending);
        if run.is_empty() {
            break;
        }
        #[cfg(feature = "std")]
        let start = timed.then(std::time::Instant::now);
        let parts = unit_alloc.allocate(&mut run, &emission);
        #[cfg(feature = "std")]
        if let Some(start) = start {
            alloc_us += start.elapsed().as_micros();
        }
        #[cfg(feature = "std")]
        if is_dumped {
            let allocs = parts.iter().filter_map(|part| match part {
                Part::InPlace(allocation) => Some(&**allocation),
                Part::Apart(_) => None,
            });
            b.dump_unit(program, run.iter().zip(allocs), &mut ssa_dump);
        }
        #[cfg(feature = "std")]
        let start = timed.then(std::time::Instant::now);
        let mut rest = run.as_slice();
        for part in parts {
            // The functions of a section follow one another.
            if rest[0].section != section {
                write_frame_table::<B>(
                    &own,
                    &mut st,
                    program,
                    &frame_tables,
                    (&section, described),
                );
                described = st.func_ent_pcs.len();
                section.clone_from(&rest[0].section);
            }
            let (count, failed) = match part {
                Part::Apart(part) => {
                    let Apart {
                        count,
                        st: part,
                        own: part_own,
                        failed,
                    } = *part;
                    B::align_entry(&mut own, &mut st, fn_align, 0);
                    let start = st.join(part);
                    B::join(&mut own, part_own, start);
                    (count, failed)
                }
                Part::InPlace(allocation) => {
                    #[cfg(feature = "codegen_test")]
                    if is_profiled {
                        let traffic = split_ranges::spill_traffic(&rest[0], &allocation);
                        let (name, spills) = (&rest[0].name, allocation.spill_count);
                        std::eprintln!("pressure allocation {name} {spills} {traffic}");
                    }
                    let to = (&mut st, &mut asm);
                    let lowered = emission.emit(&mut own, to, &rest[0], &allocation);
                    #[cfg(feature = "std")]
                    if is_dumped {
                        b.dump_function(&rest[0], &allocation, lowered.is_ok(), &mut ssa_dump);
                    }
                    (1, lowered.err())
                }
            };
            st.settle();
            let done;
            (done, rest) = rest.split_at(count);
            #[cfg(feature = "codegen_test")]
            operands::report("emitted", done);
            if let (Some(e), Some(f)) = (failed, done.last()) {
                let at = e.site.and_then(|v| inst_loc(program, f, v as usize));
                return Err(unsupported_error(&e, B::ARCH, &f.name, at));
            }
            for f in done {
                report_function_diagnostics(
                    &mut sink,
                    (&st, &mut asm),
                    program,
                    imports,
                    &native,
                    &marked,
                    f,
                );
                if relocatable {
                    emitted.push(EmittedFunction {
                        name: f.name.clone(),
                        section: f.section.clone(),
                        ent_pc: f.ent_pc,
                    });
                }
            }
        }
        #[cfg(feature = "std")]
        if let Some(start) = start {
            emit_us += start.elapsed().as_micros();
        }
    }
    #[cfg(feature = "std")]
    let start = timed.then(std::time::Instant::now);
    write_frame_table::<B>(&own, &mut st, program, &frame_tables, (&section, described));
    // Those of sections whose functions are all gone are empty.
    for (_, table) in frame_tables {
        if st.pc_to_native[table] == usize::MAX {
            let (names, rows, files) = (alloc::vec::Vec::new(), &[][..], &[][..]);
            place_frame_table::<B>(&own, &mut st, table, &[], &Traced { names, rows, files });
        }
    }
    b.after_functions(&mut st, &native);
    #[cfg(feature = "std")]
    if let Some(start) = start {
        let arch = pipeline.arch;
        eprintln!("pass: ssa::reg_alloc::allocate ({arch}) -- {alloc_us}us");
        let us = emit_us + start.elapsed().as_micros();
        eprintln!("pass: {} -- {us}us", B::WALK_PASS);
    }
    st.pc_to_native[pc_extent] = st.code.len();

    // Cross-TU user-function imports surfaced by the parser as placeholder
    // ent_pcs past `text.len()`. Each call emits a placeholder branch whose
    // `target_ent_pc` is the placeholder; we partition those out before the
    // fixup pass and re-emit them as `Build::user_extern_call_sites` entries
    // the writer surfaces as by-name call relocations.
    let extern_pc_lookup: alloc::collections::BTreeMap<usize, &str> = program
        .extern_function_imports
        .iter()
        .map(|(pc, name)| (*pc, name.as_str()))
        .collect();
    // A direct branch whose callee the linker resolves -- across a
    // named-section boundary, or to a weak definition a sibling unit
    // may override -- likewise becomes a by-name call relocation.
    let reloc_ctx = reloc_callee_ctx(program, &emitted, &st.pc_to_native, native.output_kind);
    let (user_extern_call_sites, far_branch_sites) = resolve_call_fixups::<B>(
        &mut own,
        &mut st,
        &extern_pc_lookup,
        &reloc_ctx,
        pc_extent,
        relocatable,
    )?;

    // Capture the import call sites before the PLT pass rewrites their
    // displacement fields. The `OutputKind::Relocatable` writer reads these
    // to emit a by-name call relocation against each import's external
    // symbol; final-image writers ignore the list and rely on the
    // trampolines below.
    let mut reloc_call_sites: alloc::vec::Vec<RelocCallSite> = st
        .plt_call_fixups
        .iter()
        .map(|f| RelocCallSite {
            instr_offset: f.instr_offset,
            import_index: f.import_index,
            is_tail: f.is_tail,
            is_addr: f.is_addr,
        })
        .collect();
    // Final-image output emits one PLT trampoline per import at the tail of
    // `.text` and rewrites every call placeholder to reach the matching
    // trampoline. Relocatable output leaves the placeholders raw so the
    // linker materializes the PLT pool when it produces the final image --
    // the matching reloc in `.rela.text` carries the site's import symbol.
    let plt_trampoline_offsets: alloc::vec::Vec<usize> =
        if native.output_kind != OutputKind::Relocatable {
            let offsets =
                B::emit_plt_trampolines(&mut st.code, &mut st.got_fixups, imports.imports.len());
            B::apply_plt_call_fixups(&mut st.code, &st.plt_call_fixups, &offsets)?;
            offsets
        } else {
            alloc::vec::Vec::new()
        };

    // Function-pointer fixups resolve to each callee's body offset directly:
    // every function's prologue already spills the host arg registers into
    // the c5 cdecl slots that the body reads through the address-of-local
    // path, so a host caller (`pthread_create`, `qsort`, a static dispatch
    // table, ...) can land on the body itself. Variadic c5 functions keep
    // the c5-stack-based ABI and reach only via indirect c5 callers that lay
    // args onto the c5 stack first; their fn-pointer fixups also land on the
    // body, which keeps that contract intact.
    let mut func_fixups =
        resolve_func_fixups::<B>(&mut st, &extern_pc_lookup, &reloc_ctx, pc_extent)?;

    // `&strcmp` (`Inst::ImmExtCode`) takes the address a data slot naming the
    // import holds (C99 6.5.9p6): the import from the GOT where the loader
    // binds slots, else the slots' trampoline, else the PLT stub.
    if native.output_kind != OutputKind::Relocatable {
        import_address_fixups::<B>(
            &mut st,
            program,
            imports,
            &plt_trampoline_offsets,
            &mut func_fixups,
        )?;
    }

    if native.output_kind == OutputKind::Relocatable
        && target.binary_format() == crate::badc_codegen::target::BinaryFormat::Pe
    {
        read_import_slots(
            program,
            imports,
            &mut reloc_call_sites,
            &mut st.user_extern_data_refs,
        );
    }
    let entry_offset = entry_offset::<B>(&st, program, &native)?;

    let asm_err = |m| C5Error::hard(Code::ASSEMBLER, alloc::format!("<file-scope asm>: {m}"));
    asm.sections
        .emit_cfi_sections(B::cfi_target(&native))
        .map_err(asm_err)?;
    let asm_unwind = cfi::seh_unwind(&asm.sections.cfi).map_err(asm_err)?;
    let (asm_section_list, asm_sym_decls) = asm.sections.into_parts(target.binary_format());
    st.rodata.place_literals();
    // A row names its funclet by text offset.
    for r in &mut st.seh_rows {
        r.handler = r.handler.map(|pc| st.pc_to_native[pc as usize] as u32);
    }
    #[cfg(feature = "listing")]
    let listing = st.code.take_listing();
    let mut build = Build {
        diagnostics: reported(&mut sink)?,
        asm_unwind,
        // The GOT base is a cross-unit link fact; the single-TU emit
        // has no table to name.
        asm_sections: asm_section_list,
        asm_sym_decls,
        text_data_ranges: st.text_data_ranges,
        asm_section_text_refs: asm.section_text_refs,
        asm_sym_fixups: st.asm_sym_fixups,
        asm_text_labels: asm.text_labels,
        text: st.code.into_bytes(),
        text_align: st.text_align,
        data: program.data.clone(),
        // Region boundaries the data compaction produced; zero when
        // the pass did not run (JIT, empty data).
        data_ro_len: program.data_ro_len.min(program.data.len()),
        data_relro_len: program
            .data_relro_len
            .clamp(program.data_ro_len, program.data.len()),
        data_align: program.data_align,
        bss_size: program.zero_fill_len as i64,
        entry_offset,
        got_fixups: st.got_fixups,
        data_fixups: st.data_fixups,
        rodata: st.rodata,
        func_fixups,
        pc_to_native: st.pc_to_native.into(),
        func_ent_pcs: st.func_ent_pcs,
        func_ends: st.func_ends,
        patchable_entries: st.patchable_entries,
        mcount_sites: st.mcount_sites,
        early_returns: st.early_returns,
        seh_rows: st.seh_rows,
        func_names: st.func_names,
        func_prologue_native: st.func_prologue_native,
        promoted_local_slots,
        coalesced_slot_remap,
        local_shift_bytes: st.local_shift_bytes,
        param_frame_offsets: st.param_frame_offsets,
        region_frame_offsets: st.region_frame_offsets,
        // The PE unwind tables and the frame descriptions read them.
        a64_unwind: if target.is_aarch64() {
            st.a64_unwind
        } else {
            alloc::vec::Vec::new()
        },
        reloc_call_sites,
        user_extern_call_sites,
        far_branch_sites,
        user_extern_data_refs: st.user_extern_data_refs,
        ssa_line_rows: st.ssa_line_rows.into_rows(),
        // `imports` is set by `lower_for` after this returns; the
        // resolver runs once up there and the value is shared with
        // both the lowering and the writer. Default-empty here keeps
        // the per-arch lowering oblivious to the resolver.
        imports: ResolvedImports::default(),
        abi: Abi::default(),
        tls_data: program.tls_data.clone(),
        tls_init_size: program.tls_init_size,
        tls_zero_fill_len: program.tls_zero_fill_len,
        tls_align: program.tls_align,
        tls_index_fixups: st.tls_index_fixups,
        label_relocs: st.label_relocs,
        output_kind: OutputKind::Executable,
        pic_link: native.pic || native.pic_link,
        function_sections: native.function_sections,
        data_sections: native.data_sections,
        code_model: native.code_model,
        elf_class: native.elf_class,
        keep_local_labels: native.keep_local_labels,
        elf_tpoff_fixups: st.elf_tpoff_fixups,
        // Overwritten by `lower_for` from `NativeOptions::debug_info`.
        debug_info: true,
        // Every import on this single-TU path gets a trampoline (data
        // imports ride `ResolvedImports::data_bindings`, not `imports`).
        plt_trampoline_offsets: plt_trampoline_offsets.into_iter().map(Some).collect(),
        #[cfg(feature = "std")]
        ssa_dump: ssa_dump.text,
        #[cfg(feature = "std")]
        ssa_dump_lines: ssa_dump.lines,
        #[cfg(feature = "listing")]
        listing,
        ..Default::default()
    };
    B::install(own, &mut build);
    Ok(build)
}
