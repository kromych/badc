//! Cross-target helpers for the SSA emit backends. Holds the
//! pieces of the per-arch lowering that are pure math or pure
//! formatting -- the shape that doesn't depend on a particular
//! ABI or instruction encoding -- so the per-arch modules
//! (`x86_64/emit.rs`, `aarch64/emit.rs`) don't carry parallel
//! copies. The assembler this file used to hold is `c5::asm`.

use super::super::ir::{FunctionSsa, Inst, ValueId};
use super::code_buf::CodeBuf;
use super::reg_alloc::{Allocation, Place};
use super::sve_alloc::PredPlace;
use crate::c5::diag::{Code, Diagnostic, Sink};
use crate::c5::ir::CallOperands;

/// Mutable emit output the two backends thread identically through their
/// per-instruction lowering: the machine-code buffer and the relocation/fixup
/// vectors whose element types are target-neutral. Bundling them collapses the
/// long `&mut` argument lists the emit helpers used to carry one at a time.
/// Target-specific output that one backend has and the other does not -- the
/// branch-`Fixup` vector (the `BranchKind` differs), x86 `got_fixups` /
/// `fn_unwind`, aarch64 `macho_tlv_*` -- stays a separate argument, so this
/// type is non-generic. Holds `&mut` field references so a per-function caller
/// constructs it from its own output vectors; grows as more helpers adopt it.
impl EmitCtx<'_> {
    /// The relocations of the addresses a lowering set from their encoding
    /// ([`super::code_buf::CodeBuf::note_address`]): a data address against
    /// the unit's data, or by name when it is another unit's object, as an
    /// `Inst::ImmData` is; a code address against its function.
    pub(crate) fn record_addresses(
        &mut self,
        names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    ) {
        use super::reg_alloc::ArgSet;
        for (instr_offset, v, address) in self.code.take_addresses() {
            match address {
                ArgSet::Data(_) if let Some(name) = names.get(&v) => {
                    self.user_extern_data_refs.push(super::UserExternDataRef {
                        instr_offset,
                        symbol_name: name.clone(),
                        direct_pcrel: None,
                        import_slot: false,
                    });
                    self.code.name_at(instr_offset, || {
                        crate::c5::codegen::listing::Operand::Name(name.clone())
                    });
                }
                ArgSet::Data(off) => self.data_fixups.push(super::DataFixup {
                    instr_offset,
                    data_offset: off as u64,
                    addend: 0,
                    part: super::AddrPart::Whole,
                }),
                ArgSet::Code(pc) => self.pending_func_fixups.push((instr_offset, pc)),
                ArgSet::Imm(_) | ArgSet::Local(_) => {}
            }
        }
    }
}

pub(crate) struct EmitCtx<'a> {
    pub(crate) code: &'a mut super::code_buf::CodeBuf,
    pub(crate) plt_call_fixups: &'a mut alloc::vec::Vec<super::PltCallFixup>,
    pub(crate) data_fixups: &'a mut alloc::vec::Vec<super::DataFixup>,
    pub(crate) user_extern_data_refs: &'a mut alloc::vec::Vec<super::UserExternDataRef>,
    pub(crate) pending_func_fixups: &'a mut alloc::vec::Vec<(usize, usize)>,
    pub(crate) tls_index_fixups: &'a mut alloc::vec::Vec<super::TlsIndexFixup>,
    pub(crate) elf_tpoff_fixups: &'a mut alloc::vec::Vec<super::ElfTpoffFixup>,
    pub(crate) ssa_line_rows: &'a mut alloc::vec::Vec<(usize, u32, u32)>,
    pub(crate) pc_to_native: &'a mut [usize],
    pub(crate) prologue_native: &'a mut alloc::collections::BTreeMap<usize, usize>,
    /// Named sections accumulated from inline-asm `.pushsection` data
    /// directives; the object writers append them to the emitted object.
    pub(crate) asm_sections: &'a mut crate::c5::asm::AsmSectionSink,
    /// Branch sites an inline-asm `call`/`jmp` (`bl`/`b`) aimed at a symbol
    /// this unit does not define. The callee's address is a link-time
    /// decision, so each site becomes a call relocation against the name.
    pub(crate) asm_extern_call_sites: &'a mut alloc::vec::Vec<super::UserExternCallSite>,
    /// Function-body inline-asm symbol-operand sites (aarch64 only).
    pub(crate) asm_sym_fixups: &'a mut alloc::vec::Vec<super::AsmSymFixup>,
    /// Alignment the text stream requires in the image, raised by an
    /// inline-asm alignment directive above the section default.
    pub(crate) text_align: &'a mut usize,
    /// Static-initializer data slots holding a `&&label` address,
    /// resolved to text offsets once the function's block layout is
    /// final.
    pub(crate) label_relocs: &'a mut alloc::vec::Vec<super::super::LabelReloc>,
    /// `(offset, len)` of every run of data the backend puts in the text
    /// stream -- an embedded jump table, an inline-asm data directive --
    /// in ascending order. Everything else in the stream is instructions,
    /// so this is what the AArch64 mapping symbols mark.
    pub(crate) text_data_ranges: &'a mut alloc::vec::Vec<(usize, usize)>,
    /// Bytes the stack-protector region added to each protected function's
    /// frame, by `ent_pc`. Every local slot sits that much lower, so the
    /// debug-info emitter subtracts it from the slot's frame offset.
    /// Absent for a function with no canary.
    pub(crate) local_shift_bytes: &'a mut alloc::collections::BTreeMap<usize, u32>,
    /// What each function's prologue reserves below its return address,
    /// by `ent_pc`, region by region. What `-Wframe-larger-than=` is
    /// measured against.
    pub(crate) frame_stack: &'a mut alloc::collections::BTreeMap<usize, FrameStack>,
    /// The warnings an inline-asm statement's assembly raised, by its
    /// instruction index, for the function being lowered.
    pub(crate) asm_warnings:
        &'a mut alloc::vec::Vec<(super::super::ir::ValueId, Code, alloc::string::String)>,
    /// Frame-base-relative offset of each parameter's memory home, by
    /// `ent_pc`; the debug-info emitter places the formal parameters with it.
    pub(crate) param_frame_offsets:
        &'a mut alloc::collections::BTreeMap<usize, alloc::vec::Vec<Option<i64>>>,
    /// Where each over-aligned region member's storage is, by `ent_pc`
    /// (`Build::region_frame_offsets`).
    pub(crate) region_frame_offsets:
        &'a mut alloc::collections::BTreeMap<usize, alloc::collections::BTreeMap<i64, Option<i64>>>,
    /// Offsets of the `-pg` call sites `-mrecord-mcount` records.
    pub(crate) mcount_sites: &'a mut alloc::vec::Vec<usize>,
    /// The functions that return ahead of their frame.
    pub(crate) early_returns: &'a mut alloc::vec::Vec<super::EarlyReturn>,
    /// The `__try` scope tables.
    pub(crate) seh_rows: &'a mut alloc::vec::Vec<super::SehRow>,
    /// Each arm64 function's prologue unwind steps.
    pub(crate) a64_unwind: &'a mut alloc::vec::Vec<super::A64Unwind>,
    /// Per function with filter funclets, by `ent_pc`, where each of its
    /// `funclet_slots` lies relative to the frame value the language
    /// handler passes a funclet.
    pub(crate) funclet_frames: &'a mut alloc::collections::BTreeMap<usize, alloc::vec::Vec<i64>>,
}

/// Round `n` up to the next 16-byte multiple. AAPCS64, SysV
/// AMD64, and Win64 all require the call-site stack pointer to
/// hold 16-byte alignment after the prologue's frame allocation;
/// every frame-region byte count routes through this helper so
/// the alignment guarantee is one source of truth.
#[inline(never)]
pub(crate) fn align16(n: u32) -> u32 {
    (n + 15) & !15
}

/// Whether each inline-asm statement of `func` owns a slice of the frame's
/// asm scratch region: where a statement moves sp, another's slot address
/// formed before it would read that statement's value as its own.
fn asm_regions_are_private(func: &FunctionSsa) -> bool {
    func.has_sp_asm()
}

/// Bytes of frame scratch `func`'s inline asm needs, given each
/// statement's (`stmt_bytes`, `None` for one that takes none): the largest
/// statement, or the sum where they do not share
/// ([`asm_regions_are_private`]), rounded up to 16.
pub(crate) fn asm_scratch_bytes(
    func: &FunctionSsa,
    stmt_bytes: impl Fn(&super::super::ir::AsmBlock, &[ValueId]) -> Option<u32>,
) -> u32 {
    let private = asm_regions_are_private(func);
    let mut bytes = 0u32;
    for inst in &func.insts {
        let Inst::InlineAsm { asm, args } = inst else {
            continue;
        };
        let Some(n) = stmt_bytes(asm, args) else {
            continue;
        };
        bytes = if private { bytes + n } else { bytes.max(n) };
    }
    align16(bytes)
}

/// Byte offset of the slice of the statement at `site` from the region
/// base: zero while the statements share it, else the sum of the slices
/// ahead of it.
pub(crate) fn asm_region_offset(
    func: &FunctionSsa,
    site: usize,
    stmt_bytes: impl Fn(&super::super::ir::AsmBlock, &[ValueId]) -> Option<u32>,
) -> u32 {
    if !asm_regions_are_private(func) {
        return 0;
    }
    let mut off = 0u32;
    for inst in func.insts.iter().take(site) {
        let Inst::InlineAsm { asm, args } = inst else {
            continue;
        };
        off += stmt_bytes(asm, args).unwrap_or(0);
    }
    off
}

/// Byte count for `n` 8-byte slots rounded to 16-byte alignment.
/// The SSA model stores every per-slot value as a raw 8-byte bit
/// pattern (the c5 cdecl convention), and every region in the
/// frame must end on a 16-byte boundary -- hence the unified
/// helper.
#[inline(never)]
pub(crate) fn slots16(n_slots: u32) -> u32 {
    align16(n_slots * 8)
}

/// Page size the stack-allocation step assumes. 4 KiB is the smallest
/// page any supported target uses, so stepping by it also touches every
/// page of a target configured for a larger one.
pub(crate) const STACK_PROBE_PAGE: u32 = 4096;

/// Largest stack-pointer decrement that needs no probe. A stack whose
/// end is protected by a guard region reports an overflow only when the
/// access that oversteps the end lands inside that region; the smallest
/// such region in practice is one page (a Windows thread's guard page, a
/// pthread stack's default guard, the unmapped page below a kernel-mode
/// stack).
/// Decrementing by at most `STACK_PROBE_PAGE - 16` from an address the
/// stack still covers leaves the pointer at least 16 bytes above the
/// guard region's base, so both the frame's own stores at non-negative
/// offsets and a nested call's pushed return address fall inside the
/// guard rather than below it. A larger allocation descends in
/// `STACK_PROBE_PAGE` steps and stores through the stack pointer after
/// each one, which is where the fault is taken.
pub(crate) const MAX_UNPROBED_STACK_STEP: u32 = STACK_PROBE_PAGE - 16;

/// Page-walk steps emitted straight-line before switching to a counted
/// loop. A loop needs a scratch register; the straight-line form needs
/// none, so it is the only option where every register is live. Two
/// instructions per step against a loop's fixed overhead put the
/// crossover at a handful of steps.
pub(crate) const STACK_PROBE_UNROLL_MAX: u32 = 4;

/// The regions of a function's static frame, in bytes. The sum is what
/// the prologue reserves below the return address; `alloca` and
/// variable-length arrays are not counted. A report names each region,
/// so a reader can tell the source's bytes from the compiler's.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct FrameStack {
    /// The saved frame pointer, and the link register on aarch64.
    pub record: u32,
    /// The declared locals, the canary and the parameter cells apart.
    pub locals: u32,
    pub param_cells: u32,
    pub spills: u32,
    /// The callee-saved registers, x19 on aarch64 included.
    pub saved_regs: u32,
    /// A variadic callee's register save area.
    pub va_save: u32,
    pub asm_scratch: u32,
    pub canary: u32,
    /// An over-aligned region, the realignment slack included.
    pub aligned: u32,
    /// The outgoing argument area (aarch64), shared by the call sites
    /// and the binary128 conversion sequences.
    pub outgoing: u32,
}

/// The fixup by which the code at `site` takes the address of the
/// read-only blob's byte `base`.
pub(crate) fn rodata_site_fixup(
    rodata: &mut crate::c5::codegen::RodataBuild,
    site: usize,
    base: u64,
) {
    rodata
        .addr_fixups
        .push(crate::c5::codegen::RodataAddrFixup {
            code_offset: site,
            rodata_offset: base,
            part: crate::c5::codegen::AddrPart::Whole,
        });
}

/// Lay each jump table `fixups` names, `(site, table)`, into `rodata`: the
/// site's fixup through `site_fixup`, then one `width`-byte slot per entry
/// of `tables`, a 4-byte difference from the table's base or the
/// relocatable form's 8-byte absolute address of the entry's block, whose
/// code offset `block_offsets` gives.
pub(crate) fn lay_jump_tables(
    rodata: &mut crate::c5::codegen::RodataBuild,
    fixups: &[(usize, u32)],
    tables: &[alloc::vec::Vec<u32>],
    block_offsets: &[usize],
    width: usize,
    mut site_fixup: impl FnMut(&mut crate::c5::codegen::RodataBuild, usize, u64),
) {
    use crate::c5::codegen::{RodataAbs64, RodataRel32};
    for &(site, table) in fixups {
        while !rodata.bytes.len().is_multiple_of(width) {
            rodata.bytes.push(0);
        }
        let base = rodata.bytes.len() as u64;
        site_fixup(rodata, site, base);
        for (i, &t) in tables[table as usize].iter().enumerate() {
            let slot_offset = base + (i * width) as u64;
            let text_offset = block_offsets[t as usize] as u64;
            if width == 8 {
                rodata.abs64.push(RodataAbs64 {
                    slot_offset,
                    text_offset,
                });
            } else {
                rodata.rel32.push(RodataRel32 {
                    slot_offset,
                    base_offset: base,
                    text_offset,
                });
            }
            rodata.bytes.resize(rodata.bytes.len() + width, 0);
        }
    }
}

/// What the prologue reserves below the return address, as
/// `-Wframe-larger-than=` measures it: the frame record of `record` bytes,
/// the frame's regions, and a realigned region of `realign.1` bytes with
/// the slack its `and` to `realign.0` may descend by.
pub(crate) fn frame_stack(mut parts: FrameStack, record: u32, realign: (u32, u32)) -> FrameStack {
    let (align, region) = realign;
    parts.record = record;
    if align > 0 {
        parts.aligned = parts
            .aligned
            .saturating_add(region)
            .saturating_add(align - 1);
    }
    parts
}

impl FrameStack {
    pub(crate) fn total(&self) -> u32 {
        self.parts()
            .iter()
            .fold(0u32, |sum, (n, _)| sum.saturating_add(*n))
    }

    /// The non-zero regions, largest first: `2080 in an over-aligned
    /// region, 1152 in locals, 8 for the frame record`.
    pub(crate) fn describe(&self) -> alloc::string::String {
        let mut parts: alloc::vec::Vec<(u32, &str)> =
            self.parts().into_iter().filter(|(n, _)| *n > 0).collect();
        parts.sort_by_key(|part| core::cmp::Reverse(part.0));
        parts
            .iter()
            .map(|(n, what)| alloc::format!("{n} {what}"))
            .collect::<alloc::vec::Vec<_>>()
            .join(", ")
    }

    fn parts(&self) -> [(u32, &'static str); 10] {
        [
            (self.locals, "in locals"),
            (self.spills, "in spill slots"),
            (self.saved_regs, "in saved registers"),
            (self.asm_scratch, "in inline-asm scratch"),
            (self.aligned, "in an over-aligned region"),
            (self.va_save, "in the register save area"),
            (self.param_cells, "in parameter cells"),
            (self.canary, "for the canary"),
            (self.record, "for the frame record"),
            (self.outgoing, "in the outgoing argument area"),
        ]
    }
}

/// Largest stack frame the backends can address. Every frame byte
/// offset is emitted as a signed 32-bit displacement -- x86-64 `disp32`,
/// the aarch64 frame-address sequence -- and the prologue's stack
/// adjustment carries the same width, so a larger frame has no
/// representation and is reported rather than emitted.
pub(crate) const MAX_FRAME_BYTES: u32 = i32::MAX as u32;

/// Byte size of the function's declared local slots, checked against
/// [`MAX_FRAME_BYTES`] before `compute_frame_base` narrows the i64 slot
/// count to `u32`. `Some(bytes)` rejects the function.
pub(crate) fn locals_bytes_over_limit(func: &super::super::ir::FunctionSsa) -> Option<i64> {
    let bytes = func.locals.max(0).saturating_mul(8);
    (bytes > MAX_FRAME_BYTES as i64).then_some(bytes)
}

/// Diagnostic for a frame the target's frame addressing cannot reach.
pub(crate) fn frame_too_large_msg(bytes: i64) -> alloc::string::String {
    alloc::format!("stack frame of {bytes} bytes exceeds the {MAX_FRAME_BYTES}-byte maximum")
}

/// Reject any function whose declared local slots already exceed
/// [`MAX_FRAME_BYTES`], before the optimizer and the per-slot passes walk a
/// frame no backend can emit. The per-function emit re-checks the summed
/// frame, which the inliner can grow past this point.
pub(crate) fn check_frame_limits(
    funcs: &[super::super::ir::FunctionSsa],
) -> Result<(), crate::c5::error::C5Error> {
    for f in funcs {
        if let Some(bytes) = locals_bytes_over_limit(f) {
            return Err(crate::c5::error::C5Error::hard(
                Code::LIMIT,
                alloc::format!(
                    "function `{name}`: {body}",
                    name = f.name,
                    body = frame_too_large_msg(bytes),
                ),
            ));
        }
    }
    Ok(())
}

/// Where each over-aligned region member's storage is
/// (`Build::region_frame_offsets`); `align_region_off` is the static
/// region's frame-base offset, 0 when the region is not in the static frame.
pub(crate) fn region_frame_offsets(
    func: &super::super::ir::FunctionSsa,
    align_region_off: i64,
) -> alloc::collections::BTreeMap<i64, Option<i64>> {
    func.over_aligned
        .iter()
        .map(|m| {
            (
                m.slot,
                (align_region_off != 0).then_some(align_region_off + m.off),
            )
        })
        .collect()
}

/// The local slot (negative offset) the emitted form of `inst` addresses:
/// a slot load / store / address-take, the alloca-top slot a non-zero
/// `AllocaInit` names, and the result temp a call
/// gathers an aggregate return into. Purely structural; whether the
/// instruction is emitted at all is `is_dead_pure`'s decision, and the
/// frame gate combines the two so it cannot disagree with the per-inst
/// emit skip.
fn local_named(inst: &super::super::ir::Inst) -> Option<i64> {
    use super::super::ir::Inst;
    let off = match *inst {
        Inst::LoadLocal { off, .. }
        | Inst::StoreLocal { off, .. }
        | Inst::LocalAddr(off)
        | Inst::AllocaInit(off) => off,
        Inst::Call { ref call, .. }
        | Inst::CallIndirect { ref call, .. }
        | Inst::CallExt { ref call, .. } => call.ret_slot_local,
        _ => 0,
    };
    (off < 0).then_some(off)
}

/// The locals an inline-asm statement reaches through a static operand,
/// whose `LocalAddr` may be dead.
fn asm_locals(
    func: &super::super::ir::FunctionSsa,
    inst: &super::super::ir::Inst,
    note: &mut impl FnMut(i64),
) {
    let super::super::ir::Inst::InlineAsm { asm, args } = inst else {
        return;
    };
    for (op, &a) in asm.operands.iter().zip(args) {
        if op.static_arg
            && let Some(crate::c5::asm::StaticOperand::Frame(off)) =
                crate::c5::asm::asm_operand_static(func, a)
            && off < 0
        {
            note(off);
        }
    }
}

/// The frame regions both targets size identically, each a 16-byte aligned
/// byte count.
pub(crate) struct FrameBase {
    pub(crate) locals: u32,
    /// The over-aligned region when it joins the static frame (alignment 16).
    pub(crate) static_region: u32,
    pub(crate) spills: u32,
    pub(crate) saved_gprs: u32,
}

impl FrameBase {
    /// Whether the frame holds an object a canary could guard: a local or
    /// an over-aligned one, in the static region or a realigned one.
    pub(crate) fn has_objects(&self, func: &super::super::ir::FunctionSsa) -> bool {
        self.locals > 0 || self.static_region > 0 || func.frame_align > 16
    }
}

/// The locals region is zero when no emitted instruction references a user
/// local (negative `off`), and the static over-aligned region when none
/// references a region member; after mem2reg and dead-store elimination such
/// an object is never observed and needs no storage (C99 6.2.4p2). An
/// instruction the per-inst dispatch skips as dead pure (`is_dead_pure`)
/// produces no machine code and therefore no access; the same predicate
/// gates both decisions. Param cells use non-negative `off` and are sized
/// separately.
pub(crate) fn compute_frame_base(
    func: &super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
) -> FrameBase {
    let (mut local, mut region) = (false, false);
    let mut note = |off: i64| {
        if func.over_aligned.iter().any(|m| m.slot == off) {
            region = true;
        } else {
            local = true;
        }
    };
    // Two prologue paths reach a local through FunctionSsa fields rather
    // than instructions and count as accesses on their own: saving the
    // caller-supplied indirect-result pointer into `indirect_result_slot`,
    // and scattering a by-value aggregate parameter into its body local.
    if func.indirect_result_slot < 0 {
        note(func.indirect_result_slot);
    }
    for (agg, &slot) in func.param_aggs.iter().zip(func.param_local_slots.iter()) {
        if agg.is_some() && slot < 0 {
            note(slot);
        }
    }
    for (idx, i) in func.insts.iter().enumerate() {
        if let Some(off) = local_named(i)
            && !is_dead_pure(i, idx as super::super::ir::ValueId, alloc)
        {
            note(off);
        }
        asm_locals(func, i, &mut note);
    }
    // A local address the calls reading it set is reached at the calls.
    for set in alloc.call_set.values() {
        if let super::reg_alloc::ArgSet::Local(off) = *set {
            note(off);
        }
    }
    FrameBase {
        locals: if local {
            slots16(func.locals.max(0) as u32)
        } else {
            0
        },
        static_region: if region && func.frame_align == 16 {
            func.realign_region_bytes.max(0) as u32
        } else {
            0
        },
        spills: slots16(alloc.spill_count),
        saved_gprs: slots16(alloc.gpr_used.len() as u32),
    }
}

/// Classify the function's parameter cells (`off >= 2`) by how the body uses
/// them: the parameter indices reached by a `ParamRef`, the cell offsets whose
/// address is taken, and the cell offsets read by a surviving load or written
/// by a store. A cell's incoming spill is elidable only when its parameter is
/// seeded and the cell is neither address-taken nor needed.
#[allow(clippy::type_complexity)]
pub(crate) fn scan_param_slot_usage(
    func: &super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
) -> (
    alloc::collections::BTreeSet<u32>,
    alloc::collections::BTreeSet<i64>,
    alloc::collections::BTreeSet<i64>,
) {
    use super::super::ir::Inst;
    let mut seeded = alloc::collections::BTreeSet::new();
    let mut addr_taken = alloc::collections::BTreeSet::new();
    let mut needed = alloc::collections::BTreeSet::new();
    for (idx, inst) in func.insts.iter().enumerate() {
        match inst {
            Inst::ParamRef { idx: i, .. } => {
                seeded.insert(*i);
            }
            Inst::LocalAddr(off) if *off >= 2 => {
                addr_taken.insert(*off);
            }
            Inst::LoadLocal { off, .. } if *off >= 2 => {
                let alive = alloc.use_counts.get(idx).copied().unwrap_or(0) > 0;
                if alive {
                    needed.insert(*off);
                }
            }
            Inst::StoreLocal { off, .. } if *off >= 2 => {
                needed.insert(*off);
            }
            _ => {}
        }
    }
    // A parameter a whole-program constant reached keeps no `ParamRef`:
    // its incoming register has no reader, so its cell needs no entry
    // spill for the same reason a seeded one does not.
    for i in 0..64u32 {
        if func.const_params & (1u64 << i) != 0 {
            seeded.insert(i);
        }
    }
    (seeded, addr_taken, needed)
}

/// Bytes the prologue writes into a register-carried parameter's cell: the
/// argument register, whole, at every declared width. The rest of the cell
/// it never writes.
const PARAM_HOME_BYTES: u32 = 8;

/// Whether any parameter of `placements` is read from memory: a register
/// scalar whose home store survives (`elidable` is false for it), or one
/// that arrives on the incoming stack. A register-passed aggregate lives in
/// its body local, and an SVE predicate in its register.
pub(crate) fn param_home_needed(
    placements: &[crate::c5::codegen::ArgPlacement],
    elidable: &[bool],
) -> bool {
    use crate::c5::codegen::ArgPlacement;
    placements.iter().enumerate().any(|(i, p)| match p {
        ArgPlacement::IntReg(_) | ArgPlacement::FpReg(_) => {
            !elidable.get(i).copied().unwrap_or(false)
        }
        ArgPlacement::StructRegs { .. } | ArgPlacement::PredReg(_) => false,
        _ => true,
    })
}

/// Per parameter of `placements`, whether its home cell can be elided and
/// whether the entry store to it is dead, from one scan of the body. A
/// register scalar's cell is elidable when the entry seeds it and nothing
/// takes its address or reads it from memory, and its store is dead as
/// well when the body writes the cell before reading it. `fixed` gives
/// the target's own answer for a parameter, which then takes no scan.
pub(crate) fn param_home_masks(
    func: &FunctionSsa,
    alloc: &Allocation,
    placements: &[crate::c5::codegen::ArgPlacement],
    fixed: impl Fn(usize) -> Option<(bool, bool)>,
) -> (alloc::vec::Vec<bool>, alloc::vec::Vec<bool>) {
    use crate::c5::codegen::ArgPlacement;
    let (seeded, addr_taken, needed) = scan_param_slot_usage(func, alloc);
    let written_first = param_cell_written_first(func, alloc, placements.len());
    let mut elidable = alloc::vec![false; placements.len()];
    let mut store_dead = alloc::vec![false; placements.len()];
    for (i, p) in placements.iter().enumerate() {
        if let Some(masks) = fixed(i) {
            (elidable[i], store_dead[i]) = masks;
            continue;
        }
        if !matches!(p, ArgPlacement::IntReg(_) | ArgPlacement::FpReg(_)) {
            continue;
        }
        let slot = (i as i64) + 2;
        elidable[i] =
            seeded.contains(&(i as u32)) && !addr_taken.contains(&slot) && !needed.contains(&slot);
        store_dead[i] = elidable[i] || written_first[i];
    }
    (elidable, store_dead)
}

/// `mask[i]`: the body's first access to parameter `i`'s frame cell is a
/// store in the entry block that covers every byte a reader can see. The
/// entry block dominates the function and runs once, so that store
/// precedes every read -- including one through an address the body takes
/// later, since taking it is itself an access this scan orders -- and the
/// incoming value the prologue would put there has no reader (C99
/// 6.2.4p2). It is the `-O0` shape: the walker seeds each parameter's cell
/// from its `ParamRef` and the body reads it back at the declared width.
/// Coverage is the furthest byte a surviving `LoadLocal` reads, and [`PARAM_HOME_BYTES`]
/// besides once the address is taken: a read through an address names no
/// width here. The cell stays observed, so a caller sizing the cell region
/// reads [`scan_param_slot_usage`] instead.
pub(crate) fn param_cell_written_first(
    func: &super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
    n_params: usize,
) -> alloc::vec::Vec<bool> {
    use super::super::ir::Inst;
    let Some(entry) = func.blocks.first().map(|b| b.inst_range.clone()) else {
        return alloc::vec![false; n_params];
    };
    let mut written = alloc::vec![0u32; n_params];
    let mut widest_load = alloc::vec![0u32; n_params];
    let mut escapes = alloc::vec![false; n_params];
    let mut seen = alloc::vec![false; n_params];
    for (idx, inst) in func.insts.iter().enumerate() {
        let off = match inst {
            Inst::LocalAddr(off) | Inst::LoadLocal { off, .. } | Inst::StoreLocal { off, .. } => {
                *off
            }
            _ => continue,
        };
        if off < 2 {
            continue;
        }
        let cell = (off - 2) as usize;
        if cell >= n_params {
            continue;
        }
        let first_in_entry = !seen[cell] && entry.contains(&(idx as u32));
        seen[cell] = true;
        match inst {
            Inst::LocalAddr(_) => escapes[cell] = true,
            Inst::LoadLocal { disp, kind, .. } => {
                if !is_dead_pure(inst, idx as super::super::ir::ValueId, alloc) {
                    let end = i64::from(*disp) + i64::from(u32::from(kind.bytes()));
                    widest_load[cell] = widest_load[cell].max(end.max(0) as u32);
                }
            }
            Inst::StoreLocal { disp: 0, kind, .. } if first_in_entry => {
                written[cell] = u32::from(kind.bytes());
            }
            _ => {}
        }
    }
    (0..n_params)
        .map(|c| {
            let covers = if escapes[c] {
                widest_load[c].max(PARAM_HOME_BYTES)
            } else {
                widest_load[c]
            };
            written[c] > 0 && written[c] >= covers
        })
        .collect()
}

/// Whether the body needs the frame record: it makes a call other than the
/// tail calls at `tail_calls`, which overwrites the return address register
/// or moves the stack under the return address, or holds an intrinsic whose lowering the backend states
/// to need it (`intrinsic_keeps_frame`). A `TlsAddr` is a call where the
/// target's TLS access is one. The frame and register-file conditions a leaf
/// also requires are target-specific and checked by the caller. An asm
/// statement listing sp as clobbered needs the record.
pub(crate) fn body_keeps_frame_record(
    func: &super::super::ir::FunctionSsa,
    target: super::Target,
    tail_calls: &[usize],
    intrinsic_keeps_frame: impl Fn(crate::c5::op::Intrinsic) -> bool,
) -> bool {
    use super::super::ir::Inst;
    // A region's handler entry and its filter funclets address the frame
    // through its record.
    if func.has_seh() {
        return true;
    }
    func.insts.iter().enumerate().any(|(pc, inst)| match inst {
        // A tail call leaves the return address where the caller put it.
        Inst::Call { .. } | Inst::CallExt { .. } => !tail_calls.contains(&pc),
        Inst::CallIndirect { .. } => true,
        Inst::TlsAddr(_) => super::reg_alloc::tls_addr_is_call(target, func),
        Inst::InlineAsm { asm, .. } => asm.clobbers_sp(target),
        // An unknown discriminant has no lowering; the emit refuses it.
        Inst::Intrinsic { kind, .. } => {
            crate::c5::op::Intrinsic::from_i64(*kind).is_none_or(&intrinsic_keeps_frame)
        }
        _ => false,
    })
}

/// Whether two resolved locations name the same physical place. A move
/// between identical locations is elided by the move schedulers.
pub(crate) fn place_same_loc(a: super::reg_alloc::Place, b: super::reg_alloc::Place) -> bool {
    use super::reg_alloc::Place;
    match (a, b) {
        (Place::IntReg(x), Place::IntReg(y)) => x == y,
        (Place::Spill(x), Place::Spill(y)) => x == y,
        (Place::FpReg(x), Place::FpReg(y)) => x == y,
        _ => false,
    }
}

/// Whether two places share storage; a vector spill spans its width's units.
fn places_overlap(
    a: super::reg_alloc::Place,
    a_w: super::reg_alloc::VecWidth,
    b: super::reg_alloc::Place,
    b_w: super::reg_alloc::VecWidth,
) -> bool {
    use super::reg_alloc::Place;
    use super::reg_alloc::VecWidth;
    match (a, b) {
        // An SVE vector's slot lies in the VL-scaled region.
        (Place::Spill(_), Place::Spill(_))
            if (a_w == VecWidth::Scalable) != (b_w == VecWidth::Scalable) =>
        {
            false
        }
        (Place::Spill(x), Place::Spill(y)) => x < y + b_w.units() && y < x + a_w.units(),
        _ => place_same_loc(a, b),
    }
}

/// Per-backend encoding leaves the shared emit helpers dispatch through, so a
/// helper carries the instruction-selection structure once and the backend
/// supplies the target-specific register/memory transfers. Leaves take raw
/// register numbers; each backend wraps them in its own register newtype.
/// Grows as more emit families adopt it.
pub(crate) trait EmitBackend {
    /// The target's per-function stack-frame layout. Each backend defines its
    /// own fields; the shared helpers thread a value through to the leaves
    /// without inspecting it.
    type Frame: Copy;

    /// Target tag in traces.
    const ARCH: &'static str;

    /// Copy one FP/vector register to another (`dst <- src`).
    fn fp_reg_mov(&self, code: &mut CodeBuf, dst: u8, src: u8);
    /// Store FP register `src` to spill slot `slot`.
    fn fp_spill_store(&self, code: &mut CodeBuf, frame: Self::Frame, slot: u32, src: u8);
    /// Load FP register `dst` from spill slot `slot`.
    fn fp_spill_load(&self, code: &mut CodeBuf, frame: Self::Frame, slot: u32, dst: u8);
    /// The FP transfers and constant load above, of a 256- or 512-bit
    /// value; only x86-64 under AVX and AVX-512 has values that wide.
    fn wide_reg_mov(
        &self,
        _code: &mut CodeBuf,
        _w: super::reg_alloc::VecWidth,
        _dst: u8,
        _src: u8,
    ) {
        unreachable!("{}: no 256-bit values", Self::ARCH)
    }
    fn wide_spill_store(
        &self,
        _code: &mut CodeBuf,
        _frame: Self::Frame,
        _w: super::reg_alloc::VecWidth,
        _slot: u32,
        _src: u8,
    ) {
        unreachable!("{}: no 256-bit values", Self::ARCH)
    }
    fn wide_spill_load(
        &self,
        _code: &mut CodeBuf,
        _frame: Self::Frame,
        _w: super::reg_alloc::VecWidth,
        _slot: u32,
        _dst: u8,
    ) {
        unreachable!("{}: no 256-bit values", Self::ARCH)
    }
    fn wide_load_const(&self, _code: &mut CodeBuf, _dst: u8, _scratch: u8, _bits: i64) {
        unreachable!("{}: no 256-bit values", Self::ARCH)
    }
    /// Sequentialize the parallel SVE predicate moves of a phi edge; only
    /// AArch64 has the predicate file.
    fn pred_place_moves(
        &self,
        _code: &mut CodeBuf,
        _frame: Self::Frame,
        moves: &mut alloc::vec::Vec<(PredPlace, PredPlace)>,
    ) -> Emit {
        if moves.is_empty() {
            return Ok(());
        }
        let reason = "an SVE predicate move off AArch64";
        trace_bail(Self::ARCH, reason);
        Err(Unsupported::new(reason))
    }
    /// The three FP transfers above, of all 128 bits of a SIMD register.
    fn v128_reg_mov(&self, code: &mut CodeBuf, dst: u8, src: u8);
    fn v128_spill_store(&self, code: &mut CodeBuf, frame: Self::Frame, slot: u32, src: u8);
    fn v128_spill_load(&self, code: &mut CodeBuf, frame: Self::Frame, slot: u32, dst: u8);
    /// Copy one integer register to another (`dst <- src`).
    fn int_reg_mov(&self, code: &mut CodeBuf, dst: u8, src: u8);
    /// `dst <- src` sign-extended from the width of `kind` (`I8` / `I16` / `I32`).
    fn int_reg_ext(&self, code: &mut CodeBuf, dst: u8, src: u8, kind: super::super::ir::LoadKind);
    /// Exchange two integer registers. `false`, with nothing emitted, where
    /// the target has no such instruction.
    fn int_reg_xchg(&self, code: &mut CodeBuf, a: u8, b: u8) -> bool;
    /// Store integer register `src` to spill slot `slot`; `base` is a free
    /// scratch a backend may use to form an out-of-reach slot address.
    fn int_spill_store(&self, code: &mut CodeBuf, frame: Self::Frame, slot: u32, src: u8, base: u8);
    /// Load integer register `dst` from spill slot `slot`.
    fn int_spill_load(&self, code: &mut CodeBuf, frame: Self::Frame, slot: u32, dst: u8);
    /// Store `stage` to spill slot `slot`; an out-of-reach slot address
    /// borrows `hold`, which may carry a cycle source, around the store.
    fn int_spill_store_staged(
        &self,
        code: &mut CodeBuf,
        frame: Self::Frame,
        slot: u32,
        stage: u8,
        hold: u8,
    );
    /// Store integer register `src` to spill slot `slot`, resolving an
    /// out-of-reach slot address from a backend-internal scratch register
    /// (unlike [`int_spill_store`], the caller supplies no base). Used to write
    /// a computed result back to its spill home.
    fn int_spill_store_auto(&self, code: &mut CodeBuf, frame: Self::Frame, slot: u32, src: u8);
    /// Load a raw integer immediate into integer register `dst`.
    fn int_reg_load_imm(&self, code: &mut CodeBuf, dst: u8, bits: i64);
    /// Reinterpret integer register `src`'s bits as a floating-point value in
    /// FP register `dst` (no numeric conversion): `fmov` / `movq`. `is_f64`
    /// selects the 8-byte vs 4-byte form.
    fn fp_reg_from_int_reg(&self, code: &mut CodeBuf, dst: u8, src: u8, is_f64: bool);
    /// Write the pattern `bits` to FP register `dst`, `is_f64` as for
    /// [`Self::fp_reg_from_int_reg`]; integer register `stage` is free.
    fn fp_reg_load_const(&self, code: &mut CodeBuf, dst: u8, stage: u8, bits: i64, is_f64: bool) {
        self.int_reg_load_imm(code, stage, bits);
        self.fp_reg_from_int_reg(code, dst, stage, is_f64);
    }
}

/// Stateless backend selectors. The per-target leaf implementations live in the
/// respective emitter modules; the shared generic helpers dispatch through one
/// of these.
pub(crate) struct X64Backend {
    pub(crate) wide_regs: bool,
}
/// The aarch64 one collects the `(site, bits, single)` literal loads it emits.
#[derive(Default)]
pub(crate) struct Aarch64Backend {
    pub(crate) fp_literals: core::cell::RefCell<alloc::vec::Vec<(usize, u64, bool)>>,
}

/// Emit a resolved FP location-to-location move. The four source/target
/// combinations are shared; the backend supplies the register and spill-slot
/// transfers at the value's width. `stage` carries a spill-to-spill value.
pub(crate) fn emit_fp_place_move<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    src: super::reg_alloc::Place,
    dst: super::reg_alloc::Place,
    frame: B::Frame,
    stage: u8,
    width: super::reg_alloc::VecWidth,
) {
    use super::reg_alloc::{Place, VecWidth};
    let wide = width == VecWidth::V128;
    let w = width;
    let big = width >= VecWidth::V256;
    match (src, dst) {
        (Place::FpReg(s), Place::FpReg(t)) if big => b.wide_reg_mov(code, w, t, s),
        (Place::FpReg(s), Place::Spill(slot)) if big => b.wide_spill_store(code, frame, w, slot, s),
        (Place::Spill(slot), Place::FpReg(t)) if big => b.wide_spill_load(code, frame, w, slot, t),
        (Place::Spill(ss), Place::Spill(ts)) if big => {
            b.wide_spill_load(code, frame, w, ss, stage);
            b.wide_spill_store(code, frame, w, ts, stage);
        }
        (Place::FpReg(s), Place::FpReg(t)) if wide => b.v128_reg_mov(code, t, s),
        (Place::FpReg(s), Place::Spill(slot)) if wide => b.v128_spill_store(code, frame, slot, s),
        (Place::Spill(slot), Place::FpReg(t)) if wide => b.v128_spill_load(code, frame, slot, t),
        (Place::Spill(ss), Place::Spill(ts)) if wide => {
            b.v128_spill_load(code, frame, ss, stage);
            b.v128_spill_store(code, frame, ts, stage);
        }
        (Place::FpReg(s), Place::FpReg(t)) => b.fp_reg_mov(code, t, s),
        (Place::FpReg(s), Place::Spill(slot)) => b.fp_spill_store(code, frame, slot, s),
        (Place::Spill(slot), Place::FpReg(t)) => b.fp_spill_load(code, frame, slot, t),
        (Place::Spill(ss), Place::Spill(ts)) => {
            b.fp_spill_load(code, frame, ss, stage);
            b.fp_spill_store(code, frame, ts, stage);
        }
        // Integer and None locations never reach here: an FP phi edge is
        // FP-classed on both ends.
        _ => {}
    }
}

/// The sign extension the entry applies to `ParamRef` `v` of `kind` (C99
/// 6.5.2.2p4): an `I8` / `I16` always, an `I32` when a consumer reads bits 32..63.
pub(crate) fn param_entry_ext(
    kind: super::super::ir::LoadKind,
    v: super::super::ir::ValueId,
    alloc: &super::reg_alloc::Allocation,
) -> Option<super::super::ir::LoadKind> {
    use super::super::ir::LoadKind;
    match kind {
        LoadKind::I8 | LoadKind::I16 => Some(kind),
        LoadKind::I32 if !alloc.high_dead(v) => Some(kind),
        _ => None,
    }
}

/// One move of an integer parallel copy. The write into `dst` applies `ext`,
/// a sign extension from that kind's width (`I8` / `I16` / `I32`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlaceMove {
    pub(crate) src: super::reg_alloc::Place,
    pub(crate) dst: super::reg_alloc::Place,
    pub(crate) ext: Option<super::super::ir::LoadKind>,
}

impl PlaceMove {
    pub(crate) fn copy(src: super::reg_alloc::Place, dst: super::reg_alloc::Place) -> Self {
        PlaceMove {
            src,
            dst,
            ext: None,
        }
    }

    /// Whether the move changes nothing: an extension in place is a write.
    fn is_nop(&self) -> bool {
        self.ext.is_none() && place_same_loc(self.src, self.dst)
    }
}

/// Emit a resolved integer location-to-location move. `stage` carries a
/// value into a spill slot; `hold` backs an out-of-reach slot address.
pub(crate) fn emit_place_move<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    m: PlaceMove,
    frame: B::Frame,
    stage: u8,
    hold: u8,
) {
    use super::reg_alloc::Place;
    let reg_move = |code: &mut CodeBuf, t: u8, s: u8| match m.ext {
        Some(kind) => b.int_reg_ext(code, t, s, kind),
        None => b.int_reg_mov(code, t, s),
    };
    match (m.src, m.dst) {
        (Place::IntReg(s), Place::IntReg(t)) => reg_move(code, t, s),
        (Place::IntReg(s), Place::Spill(slot)) if m.ext.is_none() => {
            b.int_spill_store(code, frame, slot, s, stage)
        }
        (Place::IntReg(s), Place::Spill(slot)) => {
            reg_move(code, stage, s);
            b.int_spill_store_staged(code, frame, slot, stage, hold);
        }
        (Place::Spill(slot), Place::IntReg(t)) => {
            b.int_spill_load(code, frame, slot, t);
            if m.ext.is_some() {
                reg_move(code, t, t);
            }
        }
        (Place::Spill(ss), Place::Spill(ts)) => {
            b.int_spill_load(code, frame, ss, stage);
            if m.ext.is_some() {
                reg_move(code, stage, stage);
            }
            b.int_spill_store_staged(code, frame, ts, stage, hold);
        }
        // FP and None locations are filtered by the caller before scheduling.
        _ => {}
    }
}

/// Sequentialize parallel FP location-to-location moves, breaking a cycle by
/// staging one source through the `hold` register. Each move is emitted via
/// [`emit_fp_place_move`] at its flag's width; `stage` backs a spill-to-spill move.
pub(crate) fn schedule_fp_place_moves<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    moves: &mut alloc::vec::Vec<(
        super::reg_alloc::Place,
        super::reg_alloc::Place,
        super::reg_alloc::VecWidth,
    )>,
    frame: B::Frame,
    hold: u8,
    stage: u8,
) {
    use super::reg_alloc::Place;
    moves.retain(|&(s, t, _)| !place_same_loc(s, t));
    while !moves.is_empty() {
        let mut progress = false;
        let mut i = 0;
        while i < moves.len() {
            let (s, t, w) = moves[i];
            let tgt_still_a_source = moves
                .iter()
                .any(|&(os, _, ow)| places_overlap(os, ow, t, w));
            if !tgt_still_a_source {
                emit_fp_place_move(b, code, s, t, frame, stage, w);
                moves.swap_remove(i);
                progress = true;
            } else {
                i += 1;
            }
        }
        if !progress {
            // Only cycle members remain. Stage one cycle source into `hold` and
            // redirect every move that reads it.
            let (cyc, cyc_wide) = moves
                .iter()
                .map(|&(s, _, w)| (s, w))
                .find(|&(s, _)| !place_same_loc(s, Place::FpReg(hold)))
                .unwrap_or((moves[0].0, moves[0].2));
            emit_fp_place_move(b, code, cyc, Place::FpReg(hold), frame, stage, cyc_wide);
            for m in moves.iter_mut() {
                if place_same_loc(m.0, cyc) {
                    m.0 = Place::FpReg(hold);
                }
            }
        }
    }
}

/// A return of `parts` in registers: each part moves into its class's
/// register of `regs` (the integer and floating-point return registers),
/// the integer parts as one parallel copy through `scratch.0`, the
/// floating-point ones through `scratch.1`, and an integer register's bits
/// into the floating-point register of a part held there, a constant.
pub(crate) fn emit_parts_return<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    (parts, fp_mask, alloc): (&[ValueId], u64, &Allocation),
    frame: B::Frame,
    regs: (&[u8], &[u8]),
    ((hold, stage), (fp_hold, fp_stage)): ((u8, u8), (u8, u8)),
) -> Emit {
    let regs = super::reg_alloc::agg_part_regs(fp_mask, parts.len(), regs);
    let mut int_moves: alloc::vec::Vec<PlaceMove> = alloc::vec::Vec::new();
    let mut fp_moves: alloc::vec::Vec<(Place, Place, super::reg_alloc::VecWidth)> =
        alloc::vec::Vec::new();
    let mut cross: alloc::vec::Vec<(u8, u8)> = alloc::vec::Vec::new();
    for (&p, &(is_fp, r)) in parts.iter().zip(&regs) {
        let src = alloc.places.get(p as usize).copied().unwrap_or(Place::None);
        match (is_fp, src) {
            (false, Place::IntReg(_) | Place::Spill(_)) => {
                int_moves.push(PlaceMove::copy(src, Place::IntReg(r)));
            }
            (true, Place::FpReg(_) | Place::Spill(_)) => {
                fp_moves.push((src, Place::FpReg(r), alloc.width(p)))
            }
            (true, Place::IntReg(s)) => cross.push((r, s)),
            _ => {
                return fail::<B, ()>("AggParts: part not in a register or spill slot of its bank");
            }
        }
    }
    schedule_fp_place_moves(b, code, &mut fp_moves, frame, fp_hold, fp_stage);
    for (d, s) in cross {
        b.fp_reg_from_int_reg(code, d, s, true);
    }
    schedule_place_moves(b, code, &mut int_moves, frame, hold, stage)
}

/// Sequentialize parallel integer location-to-location moves with distinct
/// targets; an FP or None endpoint is an `Err`. A move is emitted once no
/// other pending move reads its target, so an extension in place follows the
/// copies out of its register. `hold` / `stage` lie outside the allocator's bank.
pub(crate) fn schedule_place_moves<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    moves: &mut alloc::vec::Vec<PlaceMove>,
    frame: B::Frame,
    hold: u8,
    stage: u8,
) -> Emit {
    use super::reg_alloc::Place;
    moves.retain(|m| !m.is_nop());
    if moves.iter().any(|m| {
        matches!(m.src, Place::FpReg(_) | Place::None)
            || matches!(m.dst, Place::FpReg(_) | Place::None)
    }) {
        return fail::<B, _>("parallel move: endpoint not int reg / spill");
    }
    debug_assert!(
        (0..moves.len())
            .all(|i| (i + 1..moves.len()).all(|j| !place_same_loc(moves[i].dst, moves[j].dst))),
        "parallel move: two moves write one place"
    );
    while !moves.is_empty() {
        let mut progress = false;
        let mut i = 0;
        while i < moves.len() {
            let m = moves[i];
            let tgt_still_a_source = moves
                .iter()
                .enumerate()
                .any(|(j, o)| j != i && place_same_loc(o.src, m.dst));
            if !tgt_still_a_source {
                emit_place_move(b, code, m, frame, stage, hold);
                moves.swap_remove(i);
                progress = true;
            } else {
                i += 1;
            }
        }
        if !progress {
            break_place_cycle(b, code, moves, frame, hold, stage);
        }
    }
    Ok(())
}

/// Break one of the cycles `moves` has come down to; each of their sources
/// has one reader. A register pair whose move converts nothing is exchanged
/// where the target can: that move is done and its reader reads the other
/// register. Otherwise one source is staged into `hold`, and every move of
/// the cycle applies its own conversion on the way.
fn break_place_cycle<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    moves: &mut alloc::vec::Vec<PlaceMove>,
    frame: B::Frame,
    hold: u8,
    stage: u8,
) {
    use super::reg_alloc::Place;
    let pair = moves.iter().position(|m| {
        m.ext.is_none() && matches!((m.src, m.dst), (Place::IntReg(_), Place::IntReg(_)))
    });
    if let Some(i) = pair
        && let PlaceMove {
            src: src @ Place::IntReg(s),
            dst: dst @ Place::IntReg(t),
            ..
        } = moves[i]
        && b.int_reg_xchg(code, s, t)
    {
        for m in moves.iter_mut() {
            if place_same_loc(m.src, dst) {
                m.src = src;
            }
        }
        moves[i].src = dst;
        moves.retain(|m| !m.is_nop());
        return;
    }
    let cyc = moves
        .iter()
        .map(|m| m.src)
        .find(|s| !place_same_loc(*s, Place::IntReg(hold)))
        .unwrap_or(moves[0].src);
    let staging = PlaceMove::copy(cyc, Place::IntReg(hold));
    emit_place_move(b, code, staging, frame, stage, hold);
    for m in moves.iter_mut() {
        if place_same_loc(m.src, cyc) {
            m.src = Place::IntReg(hold);
        }
    }
}

/// Write an atomic operation's result register `src` to its destination
/// `dst`: a register copy (self-moves elide) or a spill-slot store.
pub(crate) fn write_atomic_result<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    dst: super::reg_alloc::Place,
    src: u8,
    frame: B::Frame,
) {
    use super::reg_alloc::Place;
    match dst {
        Place::IntReg(r) => b.int_reg_mov(code, r, src),
        Place::Spill(slot) => b.int_spill_store_auto(code, frame, slot, src),
        _ => {}
    }
}

/// Emit the predecessor-exit phi moves for `self_block`: for each successor,
/// collect every phi's incoming value into one integer and one FP parallel copy
/// (the register files do not alias) and schedule each. An integer copy that
/// cannot be scheduled is an `Err`, so the caller bails. `int_*` / `fp_*` are
/// the reserved scratch registers each parallel copy may use.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_phi_predecessor_moves<B: EmitBackend>(
    b: &B,
    code: &mut CodeBuf,
    self_block: super::super::ir::BlockId,
    func: &super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
    frame: B::Frame,
    int_hold: u8,
    int_stage: u8,
    fp_hold: u8,
    fp_stage: u8,
) -> Emit {
    use super::super::ir::{Inst, Terminator};
    use super::reg_alloc::Place;
    let succs: alloc::vec::Vec<super::super::ir::BlockId> =
        match func.blocks[self_block as usize].terminator {
            Terminator::Jmp(t) => alloc::vec![t],
            Terminator::Bz {
                target,
                fall_through,
                ..
            }
            | Terminator::Bnz {
                target,
                fall_through,
                ..
            } => alloc::vec![target, fall_through],
            Terminator::GotoIndirect { .. } => {
                // The branch reads an address-taken label's own block
                // address, so `split_crit_edges` cannot route its edges
                // through synthetic blocks. With more than one target the
                // moves emitted here would run on every edge; refuse the
                // function rather than clobber the alternate paths.
                let targets = &func.computed_goto_targets;
                if targets.len() > 1 {
                    for &t in targets {
                        for id in func.blocks[t as usize].inst_range.clone() {
                            let Inst::Phi { incoming, .. } = &func.insts[id as usize] else {
                                break;
                            };
                            if incoming.iter().any(|(p, _)| *p == self_block) {
                                return fail::<B, _>("GotoIndirect: phi on a multi-target edge");
                            }
                        }
                    }
                }
                targets.clone()
            }
            Terminator::JumpTable { table, .. } => {
                // Distinct targets only: entries repeat (holes point at
                // the default block) but each CFG edge's phi moves are
                // emitted once.
                let mut out: alloc::vec::Vec<super::super::ir::BlockId> = alloc::vec::Vec::new();
                for &t in &func.jump_tables[table as usize] {
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
                out
            }
            Terminator::AsmGoto { table } => {
                // Moves emitted here run on the fall-through path only;
                // the template's label branches bypass them. A label
                // target with a phi fed by this block therefore needs
                // the synthetic edge block `split_crit_edges` inserts;
                // seeing one here is an invariant violation, so fail
                // the emit rather than run the wrong moves.
                let row = &func.jump_tables[table as usize];
                for &t in &row[1..] {
                    if t == row[0] {
                        // Same block as the fall-through: the label
                        // trampoline reuses the fall-through path.
                        continue;
                    }
                    let range = func.blocks[t as usize].inst_range.clone();
                    for id in range {
                        let Inst::Phi { incoming, .. } = &func.insts[id as usize] else {
                            break;
                        };
                        if incoming.iter().any(|(p, _)| *p == self_block) {
                            return fail::<B, _>("AsmGoto: phi across an unsplit label edge");
                        }
                    }
                }
                alloc::vec![row[0]]
            }
            Terminator::Return(_) | Terminator::TailExt(_) | Terminator::Unreachable => {
                alloc::vec![]
            }
        };
    for succ in succs {
        let mut m = edge_moves(func, alloc, self_block, succ);
        schedule_place_moves(b, code, &mut m.int, frame, int_hold, int_stage)?;
        schedule_fp_place_moves(b, code, &mut m.fp, frame, fp_hold, fp_stage);
        b.pred_place_moves(code, frame, &mut m.pred)?;
        // After both same-file parallel copies: any FP move reading a phi's
        // register as its source has already run, so overwriting the FP
        // destination here cannot clobber a still-pending read.
        for (bits, dst, is_f64, width) in m.fp_const {
            use super::reg_alloc::VecWidth;
            let big = width >= VecWidth::V256;
            match dst {
                Place::FpReg(t) if big => b.wide_load_const(code, t, int_stage, bits),
                Place::FpReg(t) => b.fp_reg_load_const(code, t, int_stage, bits, is_f64),
                Place::Spill(slot) if big => {
                    b.wide_load_const(code, fp_stage, int_stage, bits);
                    b.wide_spill_store(code, frame, width, slot, fp_stage);
                }
                Place::Spill(slot) => {
                    b.fp_reg_load_const(code, fp_stage, int_stage, bits, is_f64);
                    if width == VecWidth::V128 {
                        b.v128_spill_store(code, frame, slot, fp_stage);
                    } else {
                        b.fp_spill_store(code, frame, slot, fp_stage);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// The phi moves of the CFG edge `pred -> succ`: one location-to-location
/// parallel copy per register file, without the moves that stay in place.
pub(crate) struct EdgeMoves {
    pub(crate) int: alloc::vec::Vec<PlaceMove>,
    /// `(src, dst, width)`.
    pub(crate) fp: alloc::vec::Vec<(
        super::reg_alloc::Place,
        super::reg_alloc::Place,
        super::reg_alloc::VecWidth,
    )>,
    /// `(bits, dst, is_f64, width)` for a constant feeding an FP phi.
    pub(crate) fp_const: alloc::vec::Vec<(
        i64,
        super::reg_alloc::Place,
        bool,
        super::reg_alloc::VecWidth,
    )>,
    /// `(src, dst)` of the SVE predicate phis.
    pub(crate) pred: alloc::vec::Vec<(PredPlace, PredPlace)>,
}

impl EdgeMoves {
    /// Whether the edge emits no instruction.
    pub(crate) fn is_empty(&self) -> bool {
        self.int.is_empty()
            && self.fp.is_empty()
            && self.fp_const.is_empty()
            && self.pred.is_empty()
    }
}

/// Whether the edge move of a phi of `kind` reads no place for its income
/// `v`: an indeterminate value takes no move, and a constant feeding a
/// floating phi is built from its bits.
pub(crate) fn phi_income_reads_no_place(
    func: &super::super::ir::FunctionSsa,
    kind: super::super::ir::LoadKind,
    v: super::super::ir::ValueId,
) -> bool {
    use super::super::ir::{Inst, LoadKind};
    match func.insts.get(v as usize) {
        Some(Inst::Undef) => true,
        Some(Inst::Imm(_)) => matches!(
            kind,
            LoadKind::F32
                | LoadKind::F64
                | LoadKind::F80
                | LoadKind::F128
                | LoadKind::V128
                | LoadKind::V256
                | LoadKind::V512
        ),
        _ => false,
    }
}

/// Each phi of `succ` that names `pred`, the value it takes from `pred`,
/// and its kind: what the edge moves. `alloc` allocates `func`.
pub(crate) fn edge_phis<'a>(
    func: &'a super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
    pred: super::super::ir::BlockId,
    succ: super::super::ir::BlockId,
) -> impl Iterator<
    Item = (
        super::super::ir::ValueId,
        super::super::ir::ValueId,
        super::super::ir::LoadKind,
    ),
> + 'a {
    use super::super::ir::Inst;
    let at = alloc.incoming_at(func, pred, succ);
    let phis = (func.blocks[succ as usize].inst_range.clone()).map_while(move |id| {
        match &func.insts[id as usize] {
            Inst::Phi { incoming, kind } => Some((id, incoming, *kind)),
            _ => None,
        }
    });
    phis.filter_map(move |(id, incoming, kind)| {
        Some((id, super::mem2reg::income(incoming, at, pred)?, kind))
    })
}

/// Collect every phi of `succ` that names `pred`. A register reg-to-reg move
/// can overwrite a register a pending spill store still reads, so register
/// and stack-slot operands of one file are scheduled together. An FP phi
/// (kind F32 / F64 / F80 / F128 / V128) is FP-classed, every other phi
/// integer-classed; the two files do not alias.
pub(crate) fn edge_moves(
    func: &super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
    pred: super::super::ir::BlockId,
    succ: super::super::ir::BlockId,
) -> EdgeMoves {
    use super::super::ir::{Inst, LoadKind};
    use super::reg_alloc::Place;
    let mut m = EdgeMoves {
        int: alloc::vec::Vec::new(),
        fp: alloc::vec::Vec::new(),
        fp_const: alloc::vec::Vec::new(),
        pred: alloc::vec::Vec::new(),
    };
    let place =
        |v: super::super::ir::ValueId| alloc.places.get(v as usize).copied().unwrap_or(Place::None);
    for (id, src_v, kind) in edge_phis(func, alloc, pred, succ) {
        if kind == LoadKind::SvePredicate {
            let at = |v| alloc.sve.pred_place(v);
            if let (Some(s), Some(d)) = (at(src_v), at(id))
                && s != d
            {
                m.pred.push((s, d));
            }
            continue;
        }
        let (src_place, dst_place) = (place(src_v), place(id));
        if matches!(dst_place, Place::None)
            || matches!(func.insts.get(src_v as usize), Some(Inst::Undef))
        {
            continue;
        }
        let wide = super::reg_alloc::VecWidth::of_load(kind);
        let phi_is_fp = matches!(
            kind,
            LoadKind::F32
                | LoadKind::F64
                | LoadKind::F80
                | LoadKind::F128
                | LoadKind::V128
                | LoadKind::V256
                | LoadKind::V512
                | LoadKind::SveVector
        );
        if phi_is_fp {
            // `phi_class` never coalesces a constant into an FP phi's class,
            // wherever the constant is placed; the move rebuilds it.
            if let Inst::Imm(bits) = func.insts[src_v as usize] {
                let is_f64 = matches!(
                    kind,
                    LoadKind::F64 | LoadKind::V128 | LoadKind::V256 | LoadKind::V512
                );
                m.fp_const.push((bits, dst_place, is_f64, wide));
                continue;
            }
            debug_assert!(
                !matches!(src_place, Place::IntReg(_)),
                "FP phi integer-file operand must be a constant"
            );
            if !matches!(src_place, Place::None) && !place_same_loc(src_place, dst_place) {
                m.fp.push((src_place, dst_place, wide));
            }
        } else if !matches!(src_place, Place::None) && !place_same_loc(src_place, dst_place) {
            m.int.push(PlaceMove::copy(src_place, dst_place));
        }
    }
    m
}

/// Sequentialize a set of parallel register moves `(src, dst)` (raw register
/// numbers), breaking any cycle through `scratch`. A move whose target is no
/// longer a pending source is emitted first; when only a cycle remains, one
/// source is copied into `scratch`, the moves that read it are redirected, and
/// the loop continues. `emit_mov(code, dst, src)` emits the backend's register
/// copy. Used by every move scheduler whose backend breaks cycles with a
/// scratch register; the x86_64 integer scheduler uses `xchg` instead.
pub(crate) fn schedule_reg_moves_via_scratch(
    code: &mut CodeBuf,
    moves: &mut alloc::vec::Vec<(u8, u8)>,
    scratch: u8,
    mut emit_mov: impl FnMut(&mut CodeBuf, u8, u8),
) {
    moves.retain(|(s, t)| s != t);
    while !moves.is_empty() {
        let mut progress = false;
        let mut i = 0;
        while i < moves.len() {
            let (s, t) = moves[i];
            let tgt_still_a_source = moves.iter().any(|(other_s, _)| *other_s == t);
            if !tgt_still_a_source {
                emit_mov(code, t, s);
                moves.swap_remove(i);
                progress = true;
            } else {
                i += 1;
            }
        }
        if !progress {
            let cycle_src = moves
                .iter()
                .map(|(s, _)| *s)
                .find(|&s| s != scratch)
                .unwrap_or(moves[0].0);
            emit_mov(code, scratch, cycle_src);
            for m in moves.iter_mut() {
                if m.0 == cycle_src {
                    m.0 = scratch;
                }
            }
        }
    }
}

/// The per-parameter incoming-register plan, once the backend's entry guard has
/// decided the function spills its named parameters. Routes through the
/// scalar planner when no parameter is an aggregate, else through the
/// struct-aware planner. The backend supplies the guard (x86_64 skips variadic
/// callees; aarch64 consults `spills_named_params_on_entry`).
pub(crate) fn param_placements_common(
    func: &super::super::ir::FunctionSsa,
    abi: super::Abi,
) -> alloc::vec::Vec<super::ArgPlacement> {
    param_plan(func, abi, func.n_params).placements
}

/// `func`'s parameter plan, aggregates included, the first `named` placed as named.
pub(crate) fn param_plan(
    func: &super::super::ir::FunctionSsa,
    abi: super::Abi,
    named: usize,
) -> super::CallPlan {
    let mut aggs = build_arg_aggs(&func.param_aggs, &func.agg_descs, abi);
    if let Some(kinds) = &func.sve_pcs {
        class_scalable(&mut aggs, func.n_params, |i| {
            kinds.get(i).copied().flatten()
        });
    }
    super::plan_call_args_aggs(
        func.n_params,
        named,
        &func.param_fp_mask,
        abi,
        &aggs,
        false,
        func.param_widths,
    )
}

/// Resolve each call argument's aggregate descriptor to its ABI classification
/// for the marshalling pass. Empty when no argument is an aggregate.
pub(crate) fn build_arg_aggs(
    arg_aggs: &[Option<u32>],
    agg_descs: &[super::super::ir::AggDesc],
    abi: super::Abi,
) -> alloc::vec::Vec<Option<super::ArgAgg>> {
    if arg_aggs.iter().all(Option::is_none) {
        return alloc::vec::Vec::new();
    }
    arg_aggs
        .iter()
        .map(|o| o.map(|idx| super::ArgAgg::new(&agg_descs[idx as usize], abi)))
        .collect()
}

/// [`build_arg_aggs`] for the call arguments `args` of `func`, an SVE
/// value classed by its kind.
pub(crate) fn build_call_aggs(
    func: &super::super::ir::FunctionSsa,
    args: &[super::super::ir::ValueId],
    arg_aggs: &[Option<u32>],
    abi: super::Abi,
) -> alloc::vec::Vec<Option<super::ArgAgg>> {
    let mut aggs = build_arg_aggs(arg_aggs, &func.agg_descs, abi);
    class_scalable(&mut aggs, args.len(), |i| func.value_sve_kind(args[i]));
    aggs
}

/// Class each of the `n` positions `kind` names an SVE kind for.
fn class_scalable(
    aggs: &mut alloc::vec::Vec<Option<super::ArgAgg>>,
    n: usize,
    kind: impl Fn(usize) -> Option<super::super::ir::LoadKind>,
) {
    for i in 0..n {
        if let Some(k) = kind(i) {
            aggs.resize(aggs.len().max(n), None);
            aggs[i] = Some(super::ArgAgg::scalable(
                k == super::super::ir::LoadKind::SvePredicate,
            ));
        }
    }
}

/// Whether per-pass wall-clock instrumentation is enabled. The
/// `BADC_TIME_PASSES` environment variable is consulted only under the
/// `codegen_test` feature; a production build always reports `false`
/// and never reads the environment or pays the per-pass
/// `std::time::Instant` cost.
#[cfg(feature = "codegen_test")]
pub(crate) fn time_passes_enabled() -> bool {
    std::env::var("BADC_TIME_PASSES").is_ok()
}

#[cfg(all(feature = "std", not(feature = "codegen_test")))]
pub(crate) fn time_passes_enabled() -> bool {
    false
}

/// Run `f`, measure wall-clock with `Instant::elapsed`, and print one
/// `pass: <label> -- <us>us` line on stderr when `time_passes_enabled`.
/// Returns whatever `f` returned so the caller can wrap a
/// value-producing closure in place. A no-op (the closure still runs)
/// outside the `codegen_test` feature.
#[cfg(feature = "codegen_test")]
pub(crate) fn time_pass<R>(label: &str, f: impl FnOnce() -> R) -> R {
    if !time_passes_enabled() {
        return f();
    }
    let start = std::time::Instant::now();
    let r = f();
    let us = start.elapsed().as_micros();
    eprintln!("pass: {label} -- {us}us");
    r
}

#[cfg(not(feature = "codegen_test"))]
pub(crate) fn time_pass<R>(_label: &str, f: impl FnOnce() -> R) -> R {
    f()
}

/// [`time_pass`] with the target tag every backend appends to its pass
/// labels. The label is formatted only when the instrumentation is on.
#[cfg(feature = "codegen_test")]
pub(crate) fn time_pass_arch<R>(label: &str, arch: &str, f: impl FnOnce() -> R) -> R {
    if !time_passes_enabled() {
        return f();
    }
    time_pass(&alloc::format!("{label} ({arch})"), f)
}

#[cfg(not(feature = "codegen_test"))]
pub(crate) fn time_pass_arch<R>(_label: &str, _arch: &str, f: impl FnOnce() -> R) -> R {
    f()
}

/// Under the `codegen_test` feature, print the SSA of every function after
/// each pass whose label contains `BADC_DUMP_AFTER` (`all` matches every
/// pass), optionally only the functions named in `BADC_DUMP_FN`.
#[cfg(feature = "codegen_test")]
fn dump_after_pass(funcs: &[super::super::ir::FunctionSsa], label: &str) {
    let Ok(want) = std::env::var("BADC_DUMP_AFTER") else {
        return;
    };
    if want != "all" && !label.contains(want.as_str()) {
        return;
    }
    let only = std::env::var("BADC_DUMP_FN").ok();
    for f in funcs {
        if only
            .as_deref()
            .is_none_or(|n| n.split(',').any(|n| n == f.name))
        {
            eprintln!(
                "; after {label}: {}\n{}",
                f.name,
                super::dump::dump_ssa(f, None)
            );
        }
    }
}

#[cfg(not(feature = "codegen_test"))]
fn dump_after_pass(_funcs: &[super::super::ir::FunctionSsa], _label: &str) {}

/// How one lowering runs its passes: each under its timing label, and
/// with `verify` set, followed by the SSA checks naming it.
#[derive(Clone, Copy)]
pub(crate) struct Pipeline {
    pub arch: &'static str,
    pub verify: bool,
}

impl Pipeline {
    pub(crate) fn run<R>(
        self,
        label: &str,
        funcs: &mut alloc::vec::Vec<super::super::ir::FunctionSsa>,
        pass: impl FnOnce(&mut alloc::vec::Vec<super::super::ir::FunctionSsa>) -> R,
    ) -> R {
        let r = time_pass_arch(label, self.arch, || pass(funcs));
        self.check(funcs, label);
        dump_after_pass(funcs, label);
        r
    }

    /// With `verify` set, the SSA checks of what the step named `label` left.
    pub(crate) fn check(self, funcs: &[super::super::ir::FunctionSsa], label: &str) {
        if self.verify {
            super::verify::after_pass(funcs, label);
        }
    }
}

/// A form outside the implemented subset and the reason the emit named
/// for it; the reason reaches the diagnostic verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unsupported(alloc::borrow::Cow<'static, str>);

impl Unsupported {
    pub(crate) fn new(reason: impl Into<alloc::borrow::Cow<'static, str>>) -> Self {
        Self(reason.into())
    }

    pub(crate) fn reason(&self) -> &str {
        &self.0
    }
}

/// Result of an emit step: `Err` names a form outside the implemented subset.
pub(crate) type Emit<T = ()> = Result<T, Unsupported>;

/// [`Unsupported`] as an emit result, traced under the backend's tag.
fn fail<B: EmitBackend, T>(reason: &'static str) -> Emit<T> {
    trace_bail(B::ARCH, reason);
    Err(Unsupported::new(reason))
}

/// Diagnostic for a function the emit could not lower. No `std` gate: a
/// `no_std` build reports the same text.
pub(crate) fn unsupported_error(
    e: &Unsupported,
    arch: &str,
    name: &str,
) -> crate::c5::error::C5Error {
    crate::c5::error::C5Error::hard(
        Code::UNSUPPORTED,
        alloc::format!("{} ({arch}, function `{name}`)", e.reason()),
    )
}

/// Stderr trace for an emit bail, under the `codegen_test` feature with
/// `BADC_DUMP_SSA` set; a production build never reads the environment.
/// The backend tag disambiguates a run that emits for both targets.
pub(crate) fn trace_bail(backend: &str, reason: &str) {
    #[cfg(feature = "codegen_test")]
    if std::env::var("BADC_DUMP_SSA").is_ok() {
        eprintln!("ssa emit {backend}: bailed -- {reason}");
    }
    let _ = (backend, reason);
}

/// Translate a c5-stack slot index (the operand of an address-of-local
/// emit) into a byte offset relative to fp / rbp. A local (`off < 0`) sits
/// at `off * 8` below the stack-protector region of `canary_bytes`, which
/// the frame reserves directly under the frame base. Both backends home
/// their parameters below the frame base and map `off >= 2` on their own,
/// so the `16 + (off - 2) * param_stride` cell above the frame record is
/// the layout of a caller with no record.
pub(crate) fn c5_slot_to_fp_offset(off: i64, param_stride: i64, canary_bytes: u32) -> i64 {
    if off >= 2 {
        16 + (off - 2) * param_stride
    } else {
        off * 8 - canary_bytes as i64
    }
}

/// Bytes the stack-protector region adds to the frame. With no object in
/// the frame (`FrameBase::has_objects`) there is nothing for a canary to
/// guard, and only `-fstack-protector-all` still asks for one. A naked
/// function emits no prologue and can carry no canary.
pub(crate) fn canary_bytes(
    func: &super::super::ir::FunctionSsa,
    base: &FrameBase,
    ssp: super::super::StackProtect,
) -> u32 {
    let has_frame = base.has_objects(func) || uses_dynamic_alloca(func);
    if !protected(func, ssp, has_frame) {
        return 0;
    }
    super::super::CANARY_REGION_BYTES
}

/// Whether `func` carries a canary under `ssp`: a naked function emits no
/// prologue to hold one, and `no_stack_protector` opts the body out.
pub(crate) fn protected(
    func: &super::super::ir::FunctionSsa,
    ssp: super::super::StackProtect,
    has_frame: bool,
) -> bool {
    !func.is_naked && !func.no_stack_protector && ssp.protects(func.ssp, has_frame)
}

/// gcc's `-Wstack-protector` note on `func` under `ssp`: a function
/// `-fstack-protector` leaves unprotected because its character arrays are
/// all shorter than the bound, or a variable-length buffer, which lies below
/// the other locals and the canary.
fn stack_protector_gap(
    ssp: super::super::StackProtect,
    func: &super::super::ir::FunctionSsa,
) -> Option<alloc::string::String> {
    use super::super::StackProtector;
    if func.is_naked || func.no_stack_protector || ssp.mode == StackProtector::Off {
        return None;
    }
    let facts = func.ssp;
    if facts.dynamic_alloca {
        return Some(
            "stack protector not protecting local variables: variable length buffer".into(),
        );
    }
    let short = facts.char_array_bytes > 0 && facts.char_array_bytes < ssp.buffer_size;
    (ssp.mode == StackProtector::Basic && short).then(|| {
        alloc::format!(
            "stack protector not protecting function: all local arrays are less than {} bytes long",
            ssp.buffer_size
        )
    })
}

/// Frame-base-relative byte offset of the canary slot: the topmost 8 bytes
/// of the reserved region, directly below the saved frame pointer.
pub(crate) const CANARY_SLOT_OFF: i32 = -8;

/// SP-relative byte offset of an allocator spill slot. The
/// caller passes the frame's `frame_bytes` and `alloc_spill_base`
/// because the Frame struct shape differs slightly between
/// backends (aarch64 carries extra saved-FPR / saved-x19 fields).
/// Slot 0 sits 8 bytes below `alloc_spill_base`; slot N sits a
/// further `N * 8` bytes down. The fp + sp relationship
/// `sp = fp - frame_bytes` then yields the SP-relative offset.
pub(crate) fn spill_slot_sp_offset(frame_bytes: u32, alloc_spill_base: u32, slot: u32) -> u32 {
    frame_bytes - alloc_spill_base - (slot + 1) * 8
}

/// True when the body allocates stack at runtime (`alloca` or a C99
/// 6.7.6.2 VLA): the walker emits a non-zero `AllocaInit` slot for such
/// functions. The per-arch emits then address spill slots through the
/// frame pointer, since sp moves at the allocation sites, and their
/// epilogues re-establish sp from the frame pointer.
pub(crate) fn uses_dynamic_alloca(func: &super::super::ir::FunctionSsa) -> bool {
    func.insts
        .iter()
        .any(|i| matches!(i, super::super::ir::Inst::AllocaInit(slot) if *slot != 0))
}

/// Why naked `func` cannot be emitted under `alloc`: with no frame and no
/// prologue, a value has no spill slot, an automatic object no storage, a
/// call no frame and a callee-saved register no save.
pub(crate) fn naked_refusal(
    func: &super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
    target: super::Target,
) -> Option<&'static str> {
    use super::super::ir::{Inst, Terminator};
    use crate::c5::asm::StaticOperand;
    use crate::c5::op::Intrinsic as I;
    const CALL: &str = "a naked function has no frame to make a call from";
    const OBJECT: &str = "a naked function has no frame for an automatic object";
    const PARAM: &str = "a naked function has no prologue to read a parameter in";
    if !func.is_naked {
        return None;
    }
    if !alloc.gpr_used.is_empty() || !alloc.fp_used.is_empty() {
        return Some("a naked function has no prologue to save a callee-saved register");
    }
    let tls_call = super::reg_alloc::tls_addr_is_call(target, func);
    for block in &func.blocks {
        if matches!(block.terminator, Terminator::TailExt(_)) {
            return Some(CALL);
        }
        for v in block.inst_range.clone() {
            let inst = &func.insts[v as usize];
            if is_dead_pure(inst, v, alloc) {
                continue;
            }
            if matches!(
                alloc.places.get(v as usize),
                Some(super::reg_alloc::Place::Spill(_))
            ) {
                return Some("a naked function has no frame to spill a value to");
            }
            if inst_emits_nothing(inst, v, alloc) {
                continue;
            }
            let frame_operand = |args: &[u32], asm: &super::super::ir::AsmBlock| {
                asm.operands.iter().zip(args).any(|(op, &a)| {
                    op.static_arg
                        && matches!(
                            crate::c5::asm::asm_operand_static(func, a),
                            Some(StaticOperand::Frame(_))
                        )
                })
            };
            let why = match inst {
                Inst::Call { .. } | Inst::CallIndirect { .. } | Inst::CallExt { .. } => CALL,
                Inst::TlsAddr(_) if tls_call => CALL,
                Inst::LocalAddr(off)
                | Inst::LoadLocal { off, .. }
                | Inst::StoreLocal { off, .. }
                    if *off >= 0 =>
                {
                    PARAM
                }
                Inst::ParamRef { .. } | Inst::ParamPart { .. } => PARAM,
                Inst::LocalAddr(_) | Inst::LoadLocal { .. } | Inst::StoreLocal { .. } => OBJECT,
                Inst::AllocaInit(slot) if *slot != 0 => OBJECT,
                Inst::InlineAsm { asm, args } if frame_operand(args, asm) => OBJECT,
                Inst::Intrinsic { kind, .. } => match I::from_i64(*kind) {
                    Some(I::Alloca) => OBJECT,
                    Some(I::VaStart | I::VaArg | I::VaEnd | I::VaCopy) => {
                        "a naked function has no frame for its variable arguments"
                    }
                    Some(I::SetjmpAArch64 | I::LongjmpAArch64) => CALL,
                    Some(I::ReturnAddress) => {
                        "a naked function has no frame record to read a return address from"
                    }
                    _ => continue,
                },
                _ => continue,
            };
            return Some(why);
        }
    }
    None
}

/// The prologue realigns sp (C11 6.7.5) and sp moves during the body: the
/// realigned region needs a base register.
pub(crate) fn needs_region_base(
    func: &super::super::ir::FunctionSsa,
    target: super::Target,
) -> bool {
    func.frame_align > 16
        && !func.is_naked
        && (uses_dynamic_alloca(func) || func.has_sp_moving_asm(target))
}

/// That register: the first of rbx, r12..r15 or x20..x28 (x19 is a scratch
/// and the locals base) that `-ffixed-` and every asm operand leave, one no
/// clobber names where there is one; a statement that clobbers it saves it
/// (`Allocation::asm_preserve`).
pub(crate) fn region_base(
    func: &super::super::ir::FunctionSsa,
    target: super::Target,
    fixed: super::super::FixedRegs,
) -> Option<u8> {
    use super::super::ir::{AsmConstraint, Inst};
    if !needs_region_base(func, target) {
        return None;
    }
    let (mut operands, mut clobbers) = (0u32, 0u32);
    for inst in &func.insts {
        let Inst::InlineAsm { asm, .. } = inst else {
            continue;
        };
        clobbers |= asm.clobber_regs;
        for op in &asm.operands {
            if let AsmConstraint::Fixed(r)
            | AsmConstraint::Bound(r)
            | AsmConstraint::RegOrImm { reg: Some(r), .. } = op.constraint
            {
                operands |= 1 << r;
            }
        }
    }
    let candidates: &[u8] = if target.is_aarch64() {
        &[20, 21, 22, 23, 24, 25, 26, 27, 28]
    } else {
        &[3, 12, 13, 14, 15]
    };
    let free = || {
        candidates
            .iter()
            .copied()
            .filter(|&r| !fixed.has_gpr(r) && operands & (1 << r) == 0)
    };
    free()
        .find(|&r| clobbers & (1 << r) == 0)
        .or_else(|| free().next())
}

/// Why a function that [`needs_region_base`] got none.
pub(crate) const NO_REGION_BASE: &str = "no callee-saved register is left to address the \
    realigned frame: -ffixed- reserves or an inline asm operand names every candidate";

/// `fixed` with the [`region_base`] or a naked function's
/// [`super::reg_alloc::naked_kept_regs`] added.
pub(crate) fn fixed_for_function(
    func: &super::super::ir::FunctionSsa,
    target: super::Target,
    mut fixed: super::super::FixedRegs,
) -> super::super::FixedRegs {
    if let Some(r) = region_base(func, target, fixed) {
        fixed.frame |= 1 << r;
    }
    if func.is_naked {
        let (gpr, fpr) = super::reg_alloc::naked_kept_regs(func, target);
        fixed.frame |= gpr;
        fixed.fpr |= fpr;
    }
    fixed
}

/// Record a `.debug_line` row for the instruction `v`. The
/// walker stamps each SSA inst with the source position of the
/// statement that produced it (`FunctionSsa::inst_src`); the
/// per-arch emit calls this once before lowering the inst so
/// the DWARF builder can map every byte of emitted code back to
/// a source line. Suppresses zero entries (insts the walker
/// didn't stamp, e.g. lift-produced functions) and adjacent
/// duplicates (consecutive insts that came from the same
/// statement compress into one row).
pub(crate) fn record_inst_src(
    func: &super::super::ir::FunctionSsa,
    v: super::super::ir::ValueId,
    code_len: usize,
    ssa_line_rows: &mut alloc::vec::Vec<(usize, u32, u32)>,
) {
    let idx = v as usize;
    let src = func.inst_src.get(idx).copied().unwrap_or_default();
    let (line, file_idx) = (src.line, src.file);
    if line == 0 {
        return;
    }
    if let Some(&(last_pc, last_line, last_file)) = ssa_line_rows.last()
        && last_line == line
        && last_file == file_idx
        && last_pc == code_len
    {
        return;
    }
    if let Some(&(_, last_line, last_file)) = ssa_line_rows.last()
        && last_line == line
        && last_file == file_idx
    {
        return;
    }
    ssa_line_rows.push((code_len, line, file_idx));
}

/// The row of `block`'s test placed apart from it: the line of the value its
/// branch reads.
pub(crate) fn record_test_src(
    func: &super::super::ir::FunctionSsa,
    block: super::super::ir::BlockId,
    code_len: usize,
    ssa_line_rows: &mut alloc::vec::Vec<(usize, u32, u32)>,
) {
    use super::super::ir::Terminator;
    if let Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. } =
        func.blocks[block as usize].terminator
    {
        record_inst_src(func, cond, code_len, ssa_line_rows);
    }
}

/// The row of code placed apart from `block` that computes what it does:
/// the line of the block's first instruction that carries one.
pub(crate) fn record_block_src(
    func: &super::super::ir::FunctionSsa,
    block: super::super::ir::BlockId,
    code_len: usize,
    ssa_line_rows: &mut alloc::vec::Vec<(usize, u32, u32)>,
) {
    let sourced = |&v: &u32| func.inst_src.get(v as usize).is_some_and(|s| s.line != 0);
    if let Some(v) = func.blocks[block as usize].inst_range.clone().find(sourced) {
        record_inst_src(func, v, code_len, ssa_line_rows);
    }
}

/// Code no function table describes to the unwinder (TODO #1860) keeps
/// `longjmp` from unwinding: `setjmp` stores 0 as the frame, which makes
/// msvcrt's x64 `longjmp` restore directly, and on Windows on ARM64, whose
/// msvcrt `longjmp` unwinds for that frame too, the pair is the inline one.
fn unwind_free_jumps(
    funcs: &mut [super::super::ir::FunctionSsa],
    imports: &super::ResolvedImports,
    target: super::Target,
) {
    use super::super::ir::Inst;
    use crate::c5::op::Intrinsic as I;
    let named = |binding: i64, name: &str| {
        (imports.imports.iter()).any(|i| i.binding_idx == binding && i.local_name == name)
    };
    let arm64 = target == super::Target::WindowsAarch64;
    for f in funcs {
        for inst in &mut f.insts {
            let swap = match inst {
                Inst::Intrinsic { kind, .. } if *kind == I::EstablisherFrame as i64 => {
                    Some(Inst::Imm(0))
                }
                Inst::CallExt {
                    binding_idx,
                    call: cop,
                    ..
                } if arm64 && named(*binding_idx, "__c5_msvcrt_setjmp") => {
                    let CallOperands { args, .. } = &**cop;
                    Some(Inst::Intrinsic {
                        kind: I::SetjmpAArch64 as i64,
                        args: alloc::vec![args[0]],
                    })
                }
                Inst::CallExt {
                    binding_idx,
                    call: cop,
                    ..
                } if arm64 && named(*binding_idx, "__c5_msvcrt_longjmp") => {
                    let CallOperands { args, .. } = &**cop;
                    Some(Inst::Intrinsic {
                        kind: I::LongjmpAArch64 as i64,
                        args: args.clone(),
                    })
                }
                _ => None,
            };
            if let Some(swap) = swap {
                *inst = swap;
            }
        }
    }
}

/// The scope-table rows of `func`, whose function starts at `begin` and
/// whose blocks were placed at `placed` (block, start), in order, up to
/// `body_end`: per region, innermost first, each maximal run of code whose
/// blocks lie in the region or in one nested in it.
pub(crate) fn seh_rows(
    func: &super::super::ir::FunctionSsa,
    begin: usize,
    placed: &[(super::super::ir::BlockId, usize)],
    body_end: usize,
    block_offsets: &[usize],
) -> alloc::vec::Vec<super::SehRow> {
    let scopes = &func.seh_scopes;
    let chain = |mut s: Option<u32>| {
        core::iter::from_fn(move || {
            let at = s?;
            s = scopes[at as usize].parent;
            Some(at)
        })
    };
    let mut order: alloc::vec::Vec<u32> = (0..scopes.len() as u32).collect();
    order.sort_by_key(|&s| core::cmp::Reverse(chain(Some(s)).count()));
    let mut rows = alloc::vec::Vec::new();
    for s in order {
        let scope = scopes[s as usize];
        let target = scope.target.map(|t| block_offsets[t as usize] as u32);
        let handler = scope.handler.funclet().map(|pc| pc as u32);
        let mut run: Option<(usize, usize)> = None;
        let mut flush = |run: Option<(usize, usize)>| {
            if let Some((a, e)) = run.filter(|(a, e)| e > a) {
                rows.push(super::SehRow {
                    func: begin as u32,
                    begin: a as u32,
                    end: e as u32,
                    target,
                    handler,
                });
            }
        };
        for (i, &(b, start)) in placed.iter().enumerate() {
            let end = placed.get(i + 1).map_or(body_end, |p| p.1);
            if chain(func.seh_scope_of(b)).any(|c| c == s) {
                run = Some((run.map_or(start, |r| r.0), end));
            } else {
                flush(run.take());
            }
        }
        flush(run);
    }
    rows
}

/// Record the byte offset of the first post-prologue instruction,
/// keyed by the function's `ent_pc`. The DWARF CFI pass reads this
/// to encode `DW_CFA_advance_loc <prologue bytes>` so the post-
/// prologue CFA / saved-reg rule installs at the right PC. Keyed by
/// `ent_pc` (unique per function) so a neighboring function's PC
/// can't alias the entry, which a derived `pc_to_native` slot
/// allowed for adjacent small functions.
pub(crate) fn record_post_prologue_pc(
    func: &super::super::ir::FunctionSsa,
    prologue_native: &mut alloc::collections::BTreeMap<usize, usize>,
    code_len: usize,
) {
    prologue_native.insert(func.ent_pc, code_len);
}

/// Parser-symbol index -> ent_pc for every function this program
/// defines. The inliner's devirtualization reads it to tell a defined
/// function at ent_pc 0 apart from an unresolved reference, both of
/// which carry an `extern_imm_code_refs` entry.
pub(crate) fn defined_fn_syms(
    program: &crate::c5::program::Program,
) -> alloc::collections::BTreeMap<u32, usize> {
    program
        .symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| s.is_fun_entity() && s.defined_here)
        .map(|(i, s)| (i as u32, s.val as usize))
        .collect()
}

/// The return type of each direct call target: a definition's, and a
/// prototyped declaration's for a function another unit defines. A
/// declaration without a prototype states no return contract.
pub(crate) fn callee_return_tags(
    program: &crate::c5::program::Program,
    funcs: &[super::super::ir::FunctionSsa],
) -> alloc::collections::BTreeMap<usize, i64> {
    let imports: alloc::collections::BTreeSet<usize> = program
        .extern_function_imports
        .iter()
        .map(|(pc, _)| *pc)
        .collect();
    let mut tags: alloc::collections::BTreeMap<usize, i64> = (funcs.iter())
        .filter_map(|f| f.ret_type_tag.map(|tag| (f.ent_pc, tag)))
        .collect();
    for sym in &program.symbols {
        if sym.is_fun_entity()
            && !sym.defined_here
            && sym.prototyped()
            && imports.contains(&(sym.val as usize))
        {
            tags.insert(sym.val as usize, sym.type_);
        }
    }
    tags
}

/// A function this unit calls but does not define, keyed by the
/// placeholder ent_pc the parser assigned it. `sym` is its parser-symbol
/// index, against which an `extern_imm_code_refs` entry identifies the
/// reference; the other two are what a direct call's argument placement
/// reads.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ExternFnTarget {
    pub sym: Option<u32>,
    pub is_variadic: bool,
    pub conv: crate::c5::codegen::CallConv,
}

/// Placeholder ent_pc -> [`ExternFnTarget`] for every function this
/// program imports. The inliner's devirtualization reads it to turn a
/// call through a cross-unit function's address into a direct call.
pub(crate) fn extern_fn_targets(
    program: &crate::c5::program::Program,
) -> alloc::collections::BTreeMap<usize, ExternFnTarget> {
    let mut out: alloc::collections::BTreeMap<usize, ExternFnTarget> = program
        .extern_function_imports
        .iter()
        .map(|(pc, _)| {
            (
                *pc,
                ExternFnTarget {
                    sym: None,
                    is_variadic: false,
                    conv: crate::c5::codegen::CallConv::Target,
                },
            )
        })
        .collect();
    let named_refs = crate::c5::irgen::NamedRefs::of(program);
    for (i, sym) in program.symbols.iter().enumerate() {
        if !sym.is_fun_entity() || sym.defined_here {
            continue;
        }
        // A dllimport function is called through its import slot, and
        // under `-fno-plt` one through its GOT entry.
        if sym.dllimport || named_refs.calls_through_got(sym) {
            out.remove(&(sym.val as usize));
            continue;
        }
        if let Some(t) = out.get_mut(&(sym.val as usize)) {
            // Two symbols naming one import would leave the reference
            // ambiguous; the entry then identifies neither.
            t.sym = if t.sym.is_none() {
                Some(i as u32)
            } else {
                None
            };
            t.is_variadic = sym.is_variadic();
            t.conv = sym.fn_type.conv;
        }
    }
    out
}

/// The registers of `candidates` a lowering may write at `v`, in the
/// candidates' order and split in two: the free ones -- none of `taken`,
/// none `-ffixed-` reserves, none holding a value live across `v`
/// (`Allocation::holds_live_across`) -- and the ones holding a live value,
/// which a save around the lowering can still borrow.
pub(crate) fn site_registers(
    alloc: &super::reg_alloc::Allocation,
    v: super::super::ir::ValueId,
    candidates: &[u8],
    taken: &[u8],
    fixed: super::super::FixedRegs,
) -> (alloc::vec::Vec<u8>, alloc::vec::Vec<u8>) {
    let mut free = alloc::vec::Vec::new();
    let mut held = alloc::vec::Vec::new();
    for &r in candidates {
        if taken.contains(&r) || fixed.has_gpr(r) {
            continue;
        }
        if alloc.holds_live_across(v, r) {
            held.push(r);
        } else {
            free.push(r);
        }
    }
    (free, held)
}

/// Accesses a transfer of `bytes` takes at `widest` bytes (a power of two)
/// per access, the tail through halving widths.
pub(crate) fn transfer_accesses(bytes: u32, widest: u32) -> u32 {
    debug_assert!(widest.is_power_of_two());
    bytes / widest + (bytes % widest).count_ones()
}

/// True when an SSA inst can be skipped entirely because its
/// result has no consumers and the inst itself has no side effects.
/// Per-arch emit dispatch checks this before invoking `emit_inst`;
/// dead pure values produce no machine code. Side-effectful insts
/// (stores, calls, intrinsics, alloca init, vstack spills) are
/// always emitted regardless of use count.
pub(crate) fn is_dead_pure(
    inst: &super::super::ir::Inst,
    v: super::super::ir::ValueId,
    alloc: &super::reg_alloc::Allocation,
) -> bool {
    !(alloc.fenv_access && inst.touches_fenv()) && inst.is_pure() && read_none(v, &alloc.use_counts)
}

/// The parameter reads the entry parallel copy may place: the `ParamRef`s
/// and `ParamPart`s opening the entry block, ahead of every instruction
/// that writes a register the allocator hands out. The allocator reckons a
/// read from its own position, so a read written at entry past such an
/// instruction can share its home with a value defined there. `use_counts`
/// name the unread instructions, which write none.
pub(crate) fn entry_read_run(
    func: &super::super::ir::FunctionSsa,
    use_counts: &[u32],
) -> alloc::vec::Vec<usize> {
    use super::super::ir::Inst;
    let mut run = alloc::vec::Vec::new();
    let Some(entry) = func.blocks.first() else {
        return run;
    };
    for v in entry.inst_range.clone() {
        let inst = &func.insts[v as usize];
        let unread = use_counts.get(v as usize) == Some(&0);
        match inst {
            Inst::ParamRef { .. } | Inst::ParamPart { .. } => run.push(v as usize),
            Inst::AllocaInit(_) | Inst::LifetimeEnd(_) => {}
            // A frame store writes a register besides the scratch only
            // when its value is read.
            Inst::StoreLocal { .. } if unread => {}
            _ if unread && inst.is_pure() => {}
            _ => break,
        }
    }
    run
}

/// Whether `b` ends in a trapping intrinsic: its `Unreachable` seal then
/// needs no trap of its own.
pub(crate) fn block_ends_in_trap(
    func: &super::super::ir::FunctionSsa,
    b: &super::super::ir::Block,
) -> bool {
    let trap = crate::c5::op::Intrinsic::Trap as i64;
    b.inst_range.end > b.inst_range.start
        && matches!(func.insts[b.inst_range.end as usize - 1],
            super::super::ir::Inst::Intrinsic { kind, .. } if kind == trap)
}

/// Per value: a call that ends a block sealed `Unreachable`. Nothing
/// after it runs, so its lowering stops at the call instruction; a stack
/// release or result move there would be code no path reaches.
pub(crate) fn calls_ending_paths(func: &super::super::ir::FunctionSsa) -> alloc::vec::Vec<bool> {
    use super::super::ir::{Inst, Terminator};
    let mut ends = alloc::vec![false; func.insts.len()];
    for b in &func.blocks {
        let last = b
            .inst_range
            .end
            .checked_sub(1)
            .filter(|&v| v >= b.inst_range.start);
        if let (Terminator::Unreachable, Some(v)) = (b.terminator, last)
            && let Inst::Call { .. } | Inst::CallExt { .. } | Inst::CallIndirect { .. } =
                func.insts[v as usize]
        {
            ends[v as usize] = true;
        }
    }
    ends
}

/// The call `block` may end in as a tail call: the value its `Return`
/// names, or, in a function returning nothing, its last instruction that
/// emits code, with whether it is the latter. A second return of a
/// returns-twice call (C99 7.13.2.1) resumes in the frame a jump to the
/// callee tears down, so such a function has none.
pub(crate) fn tail_call_site(
    func: &super::super::ir::FunctionSsa,
    alloc: &super::reg_alloc::Allocation,
    block: &super::super::ir::Block,
) -> Option<(super::super::ir::ValueId, bool)> {
    let super::super::ir::Terminator::Return(ret) = block.terminator else {
        return None;
    };
    if func.has_returns_twice_call {
        return None;
    }
    let emits = |p: u32| {
        let inst = &func.insts[p as usize];
        !inst.is_lifetime_marker() && !inst_emits_nothing(inst, p, alloc)
    };
    let void = ret.is_none();
    let v = match ret {
        Some(v) => v,
        None => {
            if !crate::c5::compiler::types::is_void_ty(func.ret_type_tag?) {
                return None;
            }
            block.inst_range.clone().rev().find(|&p| emits(p))?
        }
    };
    // Lifetime markers after the call are moot once the frame is gone.
    (block.inst_range.contains(&v) && !(v + 1..block.inst_range.end).any(emits))
        .then_some((v, void))
}

/// No address into the frame can outlive it: a taken local or parameter
/// cell may be held by an earlier callee, and an alloca or VLA lives until
/// the function returns.
pub(crate) fn frame_outlives_no_address(func: &super::super::ir::FunctionSsa) -> bool {
    !func
        .insts
        .iter()
        .any(|i| matches!(i, super::super::ir::Inst::LocalAddr(_)))
        && !uses_dynamic_alloca(func)
}

/// A step `y = x + k` whose flags answer the branch ending its block
/// ([`flag_steps`]), and the comparison those flags answer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlagStep<C> {
    /// The flag-setting add or subtract, of the low words when `w32`.
    Sets { w32: bool },
    /// A comparison the step's flags answer with the condition: no code.
    Answered(C),
}

/// The target side of [`flag_steps`].
pub(crate) trait FlagStepTarget {
    type Cond: Copy;
    /// The condition of `y == 0`, of `y != 0`, and of the borrow of a
    /// decrement `y = x - 1` and its absence: a borrow exactly when `x == 0`,
    /// that is when `y == -1`.
    const EQ: Self::Cond;
    const NE: Self::Cond;
    const BORROW: Self::Cond;
    const NO_BORROW: Self::Cond;
    /// Whether the flags [`super::reg_alloc::flags_survive`] asks after are
    /// x86-64's.
    const X86: bool;
    /// Whether a step's operand in `place` is a register the step takes.
    fn takes_reg(place: Place) -> bool;
    /// Whether the step's add or subtract encodes `k`.
    fn encodes(k: i64) -> bool;
    /// Whether the comparison at `v` tests the low words.
    fn narrow_cmp(alloc: &Allocation, v: ValueId) -> bool;
}

/// Steps `y = x + k` whose flags answer the branch ending their block: a
/// zero test of `y` -- the branch condition itself or a fused `==` / `!=`
/// with 0 -- reads the zero flag, and `y != -1` of `y = x - 1` reads the
/// borrow, which `x != 0` rules out. Nothing is emitted between the step
/// and its comparison, and nothing after the step sets the flags. A
/// low-word test takes the 32-bit form, which only a step whose upper half
/// nothing reads may.
pub(crate) fn flag_steps<T: FlagStepTarget>(
    func: &FunctionSsa,
    alloc: &Allocation,
) -> alloc::vec::Vec<Option<FlagStep<T::Cond>>> {
    use super::super::ir::{BinOp, Terminator};
    let mut out = alloc::vec![None; func.insts.len()];
    let step = |y: ValueId| match func.insts[y as usize] {
        Inst::BinopI {
            op: BinOp::Add,
            lhs,
            rhs_imm,
        } => Some((lhs, rhs_imm)),
        Inst::BinopI {
            op: BinOp::Sub,
            lhs,
            rhs_imm,
        } => rhs_imm.checked_neg().map(|k| (lhs, k)),
        _ => None,
    };
    let silent = |u: ValueId| inst_emits_nothing(&func.insts[u as usize], u, alloc);
    let in_reg =
        |v: ValueId| T::takes_reg(alloc.places.get(v as usize).copied().unwrap_or(Place::None));
    for (b, block) in func.blocks.iter().enumerate().skip(1) {
        let (Terminator::Bz { cond, .. } | Terminator::Bnz { cond, .. }) = block.terminator else {
            continue;
        };
        if !block.inst_range.contains(&cond) {
            continue;
        }
        let (y, answer, w32) = if alloc.branch_fused.get(cond as usize) == Some(&true) {
            let Inst::BinopI {
                op: op @ (BinOp::Eq | BinOp::Ne),
                lhs: y,
                rhs_imm,
            } = func.insts[cond as usize]
            else {
                continue;
            };
            if !block.inst_range.contains(&y) || y >= cond || !(y + 1..cond).all(silent) {
                continue;
            }
            let decrement = step(y).is_some_and(|(_, k)| k == -1);
            let cc = match (rhs_imm, op) {
                (0, BinOp::Eq) => T::EQ,
                (0, _) => T::NE,
                (-1, BinOp::Eq) if decrement => T::BORROW,
                (-1, _) if decrement => T::NO_BORROW,
                _ => continue,
            };
            (y, Some(cc), T::narrow_cmp(alloc, cond))
        } else {
            let keeps = |u: ValueId| {
                silent(u) || super::reg_alloc::flags_survive(&func.insts[u as usize], T::X86)
            };
            if !(cond + 1..block.inst_range.end).all(keeps) {
                continue;
            }
            let low_word = func.low_word_tests.get(b).copied().unwrap_or(false);
            (cond, None, low_word)
        };
        let Some((x, k)) = step(y) else { continue };
        if !T::encodes(k) || !in_reg(y) || !in_reg(x) || (w32 && !alloc.high_dead(y)) {
            continue;
        }
        out[y as usize] = Some(FlagStep::Sets { w32 });
        if let Some(cc) = answer {
            out[cond as usize] = Some(FlagStep::Answered(cc));
        }
    }
    out
}

/// Whether `inst` lowers to no machine code and records nothing: a phi,
/// whose value the predecessors' exit moves place, an undefined value, or
/// a dead pure value.
/// The one definition both emitters skip by and the block plan reads, so a
/// block the plan leaves out is one neither emitter would have written.
pub(crate) fn inst_emits_nothing(
    inst: &super::super::ir::Inst,
    v: super::super::ir::ValueId,
    alloc: &super::reg_alloc::Allocation,
) -> bool {
    matches!(
        inst,
        super::super::ir::Inst::Phi { .. } | super::super::ir::Inst::Undef
    ) || is_dead_pure(inst, v, alloc)
}

/// [`is_dead_pure`] over a bare use-count slice. The allocator applies
/// it before the `Allocation` exists, when it collects the used-register
/// sets; the two callers must agree on which values produce no code.
pub(crate) fn is_dead_pure_counts(
    func: &super::super::ir::FunctionSsa,
    inst: &super::super::ir::Inst,
    v: super::super::ir::ValueId,
    use_counts: &[u32],
) -> bool {
    func.is_pure(inst) && read_none(v, use_counts)
}

/// Nothing reads `v`.
fn read_none(v: super::super::ir::ValueId, use_counts: &[u32]) -> bool {
    use_counts.get(v as usize).copied().unwrap_or(0) == 0
}

/// Record the native byte offset of a block's first
/// instruction against its ent_pc. Skips the entry block
/// because the outer codegen walk already pinned the
/// function's entry PC to the prologue start; overwriting
/// it would redirect every `bl <function>` to land past the
/// prologue's setup.
pub(crate) fn record_block_start_pc(
    block_idx: usize,
    block_start_pc: usize,
    pc_to_native: &mut [usize],
    code_len: usize,
) {
    // Skip `block_start_pc == 0` to avoid clobbering the
    // function-entry slot (`pc_to_native[ent_pc]`)
    // written before this routine runs. The lift's inner
    // blocks always carry a non-zero ent_pc (the entry
    // block holds 0 but `block_idx > 0` filters it). The
    // walker leaves `start_pc` at 0 for every block because
    // its IR doesn't have ent_pcs at all -- without the
    // 0-guard, walker output would overwrite
    // `pc_to_native[0]` once per inner block and the
    // post-emit entry-offset resolution would land in the
    // middle (or end) of `main` instead of its prologue.
    if block_idx > 0 && block_start_pc != 0 && block_start_pc < pc_to_native.len() {
        pc_to_native[block_start_pc] = code_len;
    }
}

// ------------------------------------------------------------------
// Per-function lowering shell
// ------------------------------------------------------------------

/// Target-neutral state one translation unit's lowering accumulates: the
/// code buffer, the fixup and relocation vectors both backends fill, and
/// the per-function bookkeeping the object writers read back off `Build`.
pub(crate) struct LowerState {
    pub(crate) code: super::code_buf::CodeBuf,
    pub(crate) func_ent_pcs: alloc::vec::Vec<usize>,
    pub(crate) func_ends: alloc::vec::Vec<usize>,
    pub(crate) patchable_entries: alloc::vec::Vec<super::EntryArea>,
    pub(crate) mcount_sites: alloc::vec::Vec<usize>,
    pub(crate) early_returns: alloc::vec::Vec<super::EarlyReturn>,
    pub(crate) seh_rows: alloc::vec::Vec<super::SehRow>,
    pub(crate) a64_unwind: alloc::vec::Vec<super::A64Unwind>,
    pub(crate) funclet_frames: alloc::collections::BTreeMap<usize, alloc::vec::Vec<i64>>,
    pub(crate) func_names: alloc::vec::Vec<alloc::string::String>,
    pub(crate) func_prologue_native: alloc::collections::BTreeMap<usize, usize>,
    pub(crate) ssa_line_rows: alloc::vec::Vec<(usize, u32, u32)>,
    pub(crate) asm_sections: crate::c5::asm::AsmSectionSink,
    pub(crate) got_fixups: alloc::vec::Vec<super::GotFixup>,
    pub(crate) plt_call_fixups: alloc::vec::Vec<super::PltCallFixup>,
    pub(crate) data_fixups: alloc::vec::Vec<super::DataFixup>,
    pub(crate) user_extern_data_refs: alloc::vec::Vec<super::UserExternDataRef>,
    pub(crate) pending_func_fixups: alloc::vec::Vec<(usize, usize)>,
    pub(crate) tls_index_fixups: alloc::vec::Vec<super::TlsIndexFixup>,
    pub(crate) elf_tpoff_fixups: alloc::vec::Vec<super::ElfTpoffFixup>,
    pub(crate) asm_extern_call_sites: alloc::vec::Vec<super::UserExternCallSite>,
    pub(crate) asm_sym_fixups: alloc::vec::Vec<super::AsmSymFixup>,
    pub(crate) asm_text_labels: alloc::vec::Vec<super::AsmTextLabel>,
    pub(crate) asm_section_text_refs: alloc::vec::Vec<super::AsmSectionTextRef>,
    pub(crate) text_align: usize,
    pub(crate) label_relocs: alloc::vec::Vec<super::LabelReloc>,
    pub(crate) text_data_ranges: alloc::vec::Vec<(usize, usize)>,
    pub(crate) local_shift_bytes: alloc::collections::BTreeMap<usize, u32>,
    pub(crate) frame_stack: alloc::collections::BTreeMap<usize, FrameStack>,
    pub(crate) asm_warnings:
        alloc::vec::Vec<(super::super::ir::ValueId, Code, alloc::string::String)>,
    pub(crate) param_frame_offsets:
        alloc::collections::BTreeMap<usize, alloc::vec::Vec<Option<i64>>>,
    pub(crate) region_frame_offsets:
        alloc::collections::BTreeMap<usize, alloc::collections::BTreeMap<i64, Option<i64>>>,
    /// Entry PC to code offset, `usize::MAX` for a PC with no instruction.
    pub(crate) pc_to_native: alloc::vec::Vec<usize>,
    pub(crate) rodata: super::RodataBuild,
}

impl LowerState {
    fn new(listing: bool) -> Self {
        Self {
            code: super::code_buf::CodeBuf::listed(listing),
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
            ssa_line_rows: alloc::vec::Vec::new(),
            asm_sections: crate::c5::asm::AsmSectionSink::default(),
            got_fixups: alloc::vec::Vec::new(),
            plt_call_fixups: alloc::vec::Vec::new(),
            data_fixups: alloc::vec::Vec::new(),
            user_extern_data_refs: alloc::vec::Vec::new(),
            pending_func_fixups: alloc::vec::Vec::new(),
            tls_index_fixups: alloc::vec::Vec::new(),
            elf_tpoff_fixups: alloc::vec::Vec::new(),
            asm_extern_call_sites: alloc::vec::Vec::new(),
            asm_sym_fixups: alloc::vec::Vec::new(),
            asm_text_labels: alloc::vec::Vec::new(),
            asm_section_text_refs: alloc::vec::Vec::new(),
            text_align: 16,
            label_relocs: alloc::vec::Vec::new(),
            text_data_ranges: alloc::vec::Vec::new(),
            local_shift_bytes: alloc::collections::BTreeMap::new(),
            frame_stack: alloc::collections::BTreeMap::new(),
            asm_warnings: alloc::vec::Vec::new(),
            param_frame_offsets: alloc::collections::BTreeMap::new(),
            region_frame_offsets: alloc::collections::BTreeMap::new(),
            pc_to_native: alloc::vec::Vec::new(),
            rodata: super::RodataBuild::default(),
        }
    }

    /// The emit outputs one function's lowering writes to, as disjoint
    /// borrows of the shared state.
    pub(crate) fn function_emit(&mut self) -> FunctionEmit<'_> {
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
                pc_to_native: &mut self.pc_to_native,
                prologue_native: &mut self.func_prologue_native,
                asm_sections: &mut self.asm_sections,
                asm_extern_call_sites: &mut self.asm_extern_call_sites,
                asm_sym_fixups: &mut self.asm_sym_fixups,
                text_align: &mut self.text_align,
                label_relocs: &mut self.label_relocs,
                text_data_ranges: &mut self.text_data_ranges,
                local_shift_bytes: &mut self.local_shift_bytes,
                frame_stack: &mut self.frame_stack,
                asm_warnings: &mut self.asm_warnings,
                param_frame_offsets: &mut self.param_frame_offsets,
                region_frame_offsets: &mut self.region_frame_offsets,
                mcount_sites: &mut self.mcount_sites,
                early_returns: &mut self.early_returns,
                seh_rows: &mut self.seh_rows,
                a64_unwind: &mut self.a64_unwind,
                funclet_frames: &mut self.funclet_frames,
            },
            rodata: &mut self.rodata,
            asm_text_labels: &mut self.asm_text_labels,
            asm_section_text_refs: &mut self.asm_section_text_refs,
            got_fixups: &mut self.got_fixups,
        }
    }
}

/// [`EmitCtx`] plus the outputs a backend's function emit takes beside it,
/// all borrowed from one [`LowerState`].
pub(crate) struct FunctionEmit<'a> {
    pub(crate) cx: EmitCtx<'a>,
    pub(crate) rodata: &'a mut super::RodataBuild,
    pub(crate) asm_text_labels: &'a mut alloc::vec::Vec<super::AsmTextLabel>,
    pub(crate) asm_section_text_refs: &'a mut alloc::vec::Vec<super::AsmSectionTextRef>,
    pub(crate) got_fixups: &'a mut alloc::vec::Vec<super::GotFixup>,
}

/// Read-only inputs one function's lowering resolves names against.
pub(crate) struct FunctionInputs<'a> {
    pub(crate) program: &'a super::super::program::Program,
    /// `imm_data_extern` value id to cross-TU symbol name.
    pub(crate) extern_data_names: &'a alloc::collections::BTreeMap<u32, alloc::string::String>,
    /// `tls_addr_extern` value id to cross-TU symbol name.
    pub(crate) extern_tls_names:
        &'a alloc::collections::BTreeMap<u32, crate::c5::codegen::TlsSymbolRef>,
    pub(crate) variadic_targets: &'a alloc::collections::BTreeSet<usize>,
    pub(crate) name2entpc: &'a alloc::collections::BTreeMap<alloc::string::String, usize>,
}

/// The per-target half of the lowering shell: encodings, stub bytes,
/// relocation kinds, and the callee tables one target derives and the
/// other does not. [`lower_unit`] owns the phase order and the
/// bookkeeping and reaches everything else through here.
pub(crate) trait LowerTarget {
    /// Branch placeholder the target's emit records for the post-walk
    /// fixup pass.
    type Fixup;

    /// Target tag in pass labels.
    const ARCH: &'static str;
    /// Target tag the shell's own diagnostics carry.
    const ERR_TAG: &'static str;
    /// Pass label for the block-walk timing line.
    const WALK_PASS: &'static str;
    /// `.align` in a file-scope asm block takes a power-of-two exponent.
    const FILE_ASM_ALIGN_POW2: bool;
    /// Comment syntax the file-scope asm blocks are parsed with.
    const FILE_ASM_COMMENTS: crate::c5::asm::AsmComments;
    /// `direct_pcrel` of a code reference to a weak definition's address.
    const WEAK_ADDR_PCREL: Option<i64>;

    /// Optimizer passes this target runs at the end of the -O pipeline.
    fn late_opt_passes(
        &mut self,
        funcs: &mut alloc::vec::Vec<super::super::ir::FunctionSsa>,
        pipeline: Pipeline,
    );

    /// Per-callee tables the target derives from the finished bodies.
    fn note_callees(&mut self, funcs: &[super::super::ir::FunctionSsa]);

    /// Per-callee facts from a cross-TU function declaration in this unit.
    fn note_extern_callee(&mut self, sym: &crate::c5::symbol::Symbol);

    /// Dump the allocated unit before the walk.
    #[cfg(feature = "std")]
    fn dump_unit(
        &self,
        _program: &super::super::program::Program,
        _funcs: &[super::super::ir::FunctionSsa],
        _allocs: &[super::reg_alloc::Allocation],
        _out: &mut alloc::string::String,
    ) {
    }

    /// Dump one function after its walk.
    #[cfg(feature = "std")]
    fn dump_function(
        &self,
        _func: &super::super::ir::FunctionSsa,
        _alloc_for: &super::reg_alloc::Allocation,
        _ok: bool,
        _out: &mut alloc::string::String,
    ) {
    }

    /// Bring the code stream to where `lead` more bytes reach the next
    /// function's entry alignment.
    fn align_entry(&mut self, st: &mut LowerState, fn_align: usize, lead: usize);

    /// Emit `n` no-ops ahead of the function symbol.
    fn entry_nops(&mut self, code: &mut CodeBuf, n: u32);

    /// Lower one function's body.
    #[allow(clippy::too_many_arguments)]
    fn emit_function(
        &mut self,
        fe: FunctionEmit<'_>,
        inputs: &FunctionInputs<'_>,
        func: &super::super::ir::FunctionSsa,
        alloc_for: &super::reg_alloc::Allocation,
        target: super::Target,
        native: &super::NativeOptions,
        imports: &super::ResolvedImports,
        entry: super::FunctionEntry,
    ) -> Emit;

    /// Settle target-specific per-function output once the walk is done.
    fn after_functions(&mut self, st: &mut LowerState, native: &super::NativeOptions);

    /// The branch fixups the walk recorded, taken out of the target.
    fn take_fixups(&mut self) -> alloc::vec::Vec<Self::Fixup>;

    /// Code offset of the placeholder branch.
    fn fixup_native_offset(f: &Self::Fixup) -> usize;
    /// Entry PC the placeholder branch lands on.
    fn fixup_target_ent_pc(f: &Self::Fixup) -> usize;
    /// The placeholder is a tail branch rather than a call.
    fn fixup_is_tail(f: &Self::Fixup) -> bool;

    /// Patch every placeholder branch with its resolved displacement.
    fn apply_fixups(
        code: &mut [u8],
        fixups: &[Self::Fixup],
        pc_to_native: &[usize],
        pc_extent: usize,
    ) -> Result<(), crate::c5::error::C5Error>;

    /// The address materialization at `at` as a load of the slot it addresses.
    fn address_to_slot_load(code: &mut [u8], at: usize) -> Result<(), crate::c5::error::C5Error>;

    /// Append one PLT trampoline per import; returns their code offsets.
    fn emit_plt_trampolines(
        code: &mut CodeBuf,
        got_fixups: &mut alloc::vec::Vec<super::GotFixup>,
        n_imports: usize,
    ) -> alloc::vec::Vec<usize>;

    /// Patch every import call placeholder to reach its trampoline.
    fn apply_plt_call_fixups(
        code: &mut [u8],
        fixups: &[super::PltCallFixup],
        trampoline_offsets: &[usize],
    ) -> Result<(), crate::c5::error::C5Error>;

    /// Code offset of the program entry, `usize::MAX` when the entry PC
    /// has no instruction.
    fn entry_native_offset(
        pc_to_native: &[usize],
        entry_pc: usize,
    ) -> Result<usize, crate::c5::error::C5Error>;

    /// CFI encoding parameters for the file-scope asm sections.
    fn cfi_target(native: &super::NativeOptions) -> super::cfi::CfiTarget;

    /// Move the target's own output into the finished `Build`.
    fn install(&mut self, build: &mut super::Build);
}

/// The functions declared with the GNU C `error` or `warning` attribute.
fn call_diagnostic_functions(
    program: &super::super::program::Program,
) -> alloc::vec::Vec<&crate::c5::symbol::Symbol> {
    use crate::c5::token::Token;
    (program.symbols.iter())
        .filter(|s| s.class == Token::Fun as i64 && s.call_diagnostic.is_some())
        .collect()
}

/// The GNU C `error` and `warning` function attributes: each call `func` still
/// makes to one of the `marked` functions ([`call_diagnostic_functions`]),
/// which the optimizer did not remove, is diagnosed with the attribute's
/// message at the call.
fn report_call_diagnostics(
    sink: &mut Sink,
    program: &super::super::program::Program,
    imports: &super::ResolvedImports,
    marked: &[&crate::c5::symbol::Symbol],
    func: &crate::c5::ir::FunctionSsa,
) {
    use crate::c5::ir::Inst;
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

/// The source position of `func`'s instruction `at`, when it has one.
fn inst_loc(
    program: &super::super::program::Program,
    func: &crate::c5::ir::FunctionSsa,
    at: usize,
) -> Option<crate::c5::diag::Loc> {
    let s = func.inst_src.get(at).copied().filter(|s| s.line > 0)?;
    let file = program.source_files.get(s.file as usize)?.clone();
    Some(crate::c5::diag::Loc::in_unit(file, s.line, s.offset))
}

/// Where the function entered at `ent_pc` is defined, for a report the
/// lowering makes about it; `None` when no symbol records a line.
fn function_loc(
    program: &super::super::program::Program,
    ent_pc: usize,
) -> Option<crate::c5::diag::Loc> {
    use crate::c5::token::Token;
    let sym = program.symbols.iter().find(|s| {
        s.class == Token::Fun as i64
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
        Some(offset) => crate::c5::diag::Loc::in_unit(file, line, offset),
        None => crate::c5::diag::Loc::new(file, line),
    })
}

/// The reports a lowering hands its caller. A row the command line
/// raised to an error does not unwind at its site; it fails the
/// lowering here, as the front end and the linker fail at their phase
/// boundaries, carrying every report the lowering produced.
fn reported(sink: &mut Sink) -> Result<alloc::vec::Vec<Diagnostic>, crate::c5::error::C5Error> {
    let out = sink.take();
    if sink.has_errors() {
        return Err(crate::c5::error::C5Error::Compile(out));
    }
    Ok(out)
}

/// Lower one translation unit: SSA production, the optimizer pipeline,
/// register allocation, the per-function walk, and the post-walk fixup and
/// trampoline passes.
pub(crate) fn lower_unit<B: LowerTarget>(
    b: &mut B,
    program: &super::super::program::Program,
    target: super::Target,
    native: super::NativeOptions,
    imports: &super::ResolvedImports,
    prebuilt: Option<super::shadow::PrebuiltSsa>,
    mode: super::LowerMode,
) -> Result<super::Build, crate::c5::error::C5Error> {
    use crate::c5::error::C5Error;

    // Asm label numbering restarts per lowering; see
    // `crate::c5::asm::reset_asm_instance`.
    crate::c5::asm::reset_asm_instance();
    let mut st = LowerState::new(native.listing && mode == super::LowerMode::Full);
    if !cfg!(feature = "assembler") && !program.file_asm.is_empty() {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            crate::c5::asm::NO_ASSEMBLER,
        ));
    }
    crate::c5::asm::materialize_file_asm(
        &program.file_asm,
        B::FILE_ASM_ALIGN_POW2,
        B::FILE_ASM_COMMENTS,
        &|blocks| {
            super::super::encode_file_asm_section_code(blocks, target, native.elf_class).map(|_| ())
        },
        &mut st.asm_sections,
    )
    .map_err(|m| C5Error::hard(Code::ASSEMBLER, alloc::format!("<file-scope asm>: {m}")))?;
    // The unit's validation reported the warnings this layout repeats.
    st.asm_sections.warnings.clear();

    // Where the lowering reports. A codegen diagnostic has no position in
    // the translation unit, so the pragmas never apply to one and the
    // control layer stays empty.
    let mut sink = Sink::new(native.diag.clone(), program.diag_control.clone());

    // Lift the program into SSA once and run the graph-coloring allocator
    // per function. A per-function emit bail is a hard error so any IR + emit
    // coverage gap surfaces immediately. A recompaction retry supplies the
    // post-inline bodies directly; the walk and the -O passes that produced
    // them are skipped, the rest of the pipeline runs unchanged.
    let walked = prebuilt.is_none();
    let graph_cell = core::cell::OnceCell::new();
    let graph = || graph_cell.get_or_init(|| super::shadow::ReachGraph::new(program, target));
    let pipeline = Pipeline {
        arch: B::ARCH,
        verify: cfg!(debug_assertions) || native.verify_ssa,
    };
    let (mut ssa_funcs, prebuilt_promoted, prebuilt_owners, mut param_ranges) = match prebuilt {
        Some(p) => (
            p.funcs,
            p.promoted_local_slots,
            Some(p.reachable_owners),
            p.param_ranges,
        ),
        None => (
            time_pass_arch("ssa::produce_ssa_funcs", B::ARCH, || {
                super::shadow::produce_ssa_funcs_on(
                    graph(),
                    target,
                    native.optimizes(),
                    native.jump_tables,
                )
            })?,
            alloc::collections::BTreeMap::new(),
            None,
            super::shadow::ParamRanges::new(),
        ),
    };
    // The walk's own output is the reachable set the -O passes below
    // start from; they rewrite the call graph, so the post-inline DCE
    // cannot re-derive it.
    pipeline.check(&ssa_funcs, "ssa::produce_ssa_funcs");
    let reachable_owners =
        prebuilt_owners.unwrap_or_else(|| ssa_funcs.iter().map(|f| f.ent_pc).collect());
    // A final image is its own link step: bind import placeholders a
    // function alias of this unit resolves. A relocatable object keeps
    // them symbolic for the linker.
    if native.output_kind != super::OutputKind::Relocatable {
        super::shadow::bind_alias_imports(program, &mut ssa_funcs);
    }
    if native.in_process {
        unwind_free_jumps(&mut ssa_funcs, imports, target);
    }
    check_frame_limits(&ssa_funcs)?;
    // Frame slots mem2reg promoted to registers (-O): the debug-info
    // emitter drops their stale frame location. Where slot coalescing moved
    // a slot is recorded separately.
    let mut promoted_local_slots: alloc::collections::BTreeMap<usize, alloc::vec::Vec<i64>> =
        prebuilt_promoted;
    let mut coalesced_slot_remap = super::slot_coalesce::CoalesceDwarf::new();
    // Reuse non-overlapping synthetic stack slots. At -O, mem2reg promotes
    // these address-free slots to SSA values; this is the default-level
    // analog, shrinking frames built from many control-flow merges whose
    // phi-substitute slots never overlap. The pass runs regardless of debug
    // info so the emitted code is identical with and without -g. A probe
    // skips it: the stop discards the records it feeds the emitters, and
    // the retry runs it on the reported bodies.
    // An `always_inline` function inlines at every optimization level; at -O0
    // the inliner takes those calls alone.
    if !native.optimizes() && walked && ssa_funcs.iter().any(|f| f.is_always_inline) {
        let code_syms = defined_fn_syms(program);
        let extern_fns = extern_fn_targets(program);
        pipeline.run("passes::inline::run mandatory", &mut ssa_funcs, |funcs| {
            super::super::passes::inline::run(
                funcs,
                super::super::passes::inline::Limits {
                    cap: 0,
                    stack: super::super::passes::inline::StackGrowth::DEFAULT,
                    repacked: false,
                    marked_past_budget: true,
                },
                target.abi(),
                &code_syms,
                &extern_fns,
                &alloc::collections::BTreeSet::new(),
                &mut alloc::collections::BTreeMap::new(),
                &mut sink,
            );
        });
    }
    if !native.optimizes() && mode != super::LowerMode::DataLivenessProbe {
        let coalesce_dwarf = pipeline.run("ssa::slot_coalesce::run", &mut ssa_funcs, |funcs| {
            super::slot_coalesce::run(funcs, false, native.stack_protect)
        });
        coalesced_slot_remap.extend(coalesce_dwarf);
        // The compares a 32-bit form decides, by their operands' shapes.
        pipeline.run("passes::narrow::mark_compares", &mut ssa_funcs, |funcs| {
            for func in funcs.iter_mut() {
                super::super::passes::narrow::mark_compares(func, false);
            }
        });
    }
    // Written only under the `std` dump path; the Build field is
    // unconditional.
    #[cfg_attr(not(feature = "std"), allow(unused_mut))]
    let mut ssa_dump = alloc::string::String::new();
    // -O: promote address-free local slots to SSA values before
    // register allocation, dropping their frame load / store traffic.
    // Record the promoted slots per function so the debug-info emitter
    // can drop their now-stale frame location.
    if native.optimizes() && walked {
        // Every computed goto of a function through one dispatch block.
        pipeline.run("passes::factor_gotos::run", &mut ssa_funcs, |funcs| {
            super::super::passes::factor_gotos::run(funcs);
        });
        // A parameter the caller already copied for the callee is used in
        // place of its entry copy; its slots lose their frame location.
        pipeline.run("passes::owned_params::run", &mut ssa_funcs, |funcs| {
            for f in funcs.iter_mut() {
                let freed = super::super::passes::owned_params::run(f);
                if !freed.is_empty() {
                    promoted_local_slots
                        .entry(f.ent_pc)
                        .or_default()
                        .extend(freed);
                }
            }
        });
        // Vector slots become `V128` slot accesses, and inline-asm register
        // outputs into slots the statements' own values, for mem2reg to
        // promote.
        // A function with a `__try` region keeps its locals in their slots,
        // where the handler, entered with no edge from the region, reads
        // the last value the region stored.
        pipeline.run("passes::simd_values::run", &mut ssa_funcs, |funcs| {
            super::super::passes::simd_values::run(funcs);
        });
        pipeline.run("ssa::vector_slots::run", &mut ssa_funcs, |funcs| {
            for f in funcs.iter_mut().filter(|f| !f.has_seh()) {
                super::vector_slots::run(f);
                super::asm_outputs::run(f);
            }
        });
        pipeline.run("ssa::sve_objects::run", &mut ssa_funcs, |funcs| {
            for f in funcs.iter_mut() {
                let promoted = super::sve_objects::run(f);
                if !promoted.is_empty() {
                    promoted_local_slots
                        .entry(f.ent_pc)
                        .or_default()
                        .extend(promoted);
                }
            }
        });
        pipeline.run("ssa::mem2reg::run", &mut ssa_funcs, |funcs| {
            for f in funcs.iter_mut().filter(|f| !f.has_seh()) {
                let promoted = super::mem2reg::run(f);
                if !promoted.is_empty() {
                    promoted_local_slots
                        .entry(f.ent_pc)
                        .or_default()
                        .extend(promoted);
                }
            }
        });
        // Simplify each body before the inliner reads it. A helper whose
        // guard is constant -- a configuration predicate compiled to 0 --
        // is a multi-block body with live parameter-cell reads until the
        // dead arm is pruned, a shape the candidate filter rejects; folded
        // first, it inlines and lets the caller's own guard fold in turn.
        // `resolve_constant_p` stays false: a deferred
        // `__builtin_constant_p` must survive for the inliner's argument
        // substitution.
        pipeline.run(
            "passes::simplify_branches::pre_inline",
            &mut ssa_funcs,
            |funcs| {
                super::super::passes::simplify_branches::run(funcs);
            },
        );
        // Unroll constant-trip loops after mem2reg (the loop-carried
        // values are phis by then) and before the inliner, so a helper
        // whose body was a short loop becomes a single-block inline
        // candidate and the cloned call sites join the inliner's
        // worklist. The post-inline constant folder then collapses the
        // per-copy `Extend(Imm)` / `BinopI(Imm, k)` index chains.
        if native.unroll_loops {
            pipeline.run("passes::unroll::run", &mut ssa_funcs, |funcs| {
                super::super::passes::unroll::run(funcs);
            });
        }
        // Merge byte-at-a-time memory idioms after the unroll, which
        // straight-lines the per-byte loops they are often written as,
        // and before the inliner: a helper that collapses to one wide
        // access becomes a single-block candidate the inliner takes,
        // and its call sites see the merged body.
        pipeline.run("passes::byteload::run", &mut ssa_funcs, |funcs| {
            super::super::passes::byteload::run(
                funcs,
                target.is_little_endian(),
                native.strict_align,
            );
        });
        // Seed a parameter every call site of an internal function
        // agrees a constant for, and record the range each parameter's
        // argument stays inside for the range analysis below. After
        // unrolling and before inlining: a callee the inliner absorbs
        // gets the same constant by argument substitution, so this is
        // what reaches the bodies that stay out of line.
        // Interprocedural parameter ranges, by entry PC; read by the
        // range analysis inside the branch-fold fixed point below.
        param_ranges = pipeline.run("passes::ipa_const_param::run", &mut ssa_funcs, |funcs| {
            let escaping =
                super::super::passes::ipa_const_param::escaping_functions(funcs, program, target);
            super::super::passes::ipa_const_param::run(funcs, &escaping)
        });
        // Inline after mem2reg so the candidate filter sees the
        // promoted form: dead cell loads / stores are gone and the
        // callee's body reads its parameters via `ParamRef`. The symbol
        // map feeds the pass's indirect-call devirtualization.
        let code_syms = defined_fn_syms(program);
        let extern_fns = extern_fn_targets(program);
        // The sizes before inlining, which both inline runs count growth from.
        let mut inline_baseline = alloc::collections::BTreeMap::new();
        pipeline.run("passes::inline::run", &mut ssa_funcs, |funcs| {
            let escaping =
                super::super::passes::ipa_const_param::escaping_functions(funcs, program, target);
            let stack = if native.conserve_stack {
                super::super::passes::inline::StackGrowth::CONSERVE
            } else {
                super::super::passes::inline::StackGrowth::DEFAULT
            };
            super::super::passes::inline::run(
                funcs,
                super::super::passes::inline::Limits {
                    cap: native.inline_cap,
                    stack,
                    repacked: true,
                    marked_past_budget: true,
                },
                target.abi(),
                &code_syms,
                &extern_fns,
                &escaping,
                &mut inline_baseline,
                &mut sink,
            );
        });
        // Turn self-tail-recursion into a loop back edge on the
        // post-inline bodies, before the phi-sensitive passes below.
        pipeline.run("passes::tailrec::run", &mut ssa_funcs, |funcs| {
            super::super::passes::tailrec::run(funcs);
        });
        // A small self-recursive body, its tail calls now loops, goes into
        // its own recursive calls a few levels deep.
        pipeline.run("passes::inline::inline_self", &mut ssa_funcs, |funcs| {
            let stack = if native.conserve_stack {
                super::super::passes::inline::StackGrowth::CONSERVE
            } else {
                super::super::passes::inline::StackGrowth::DEFAULT
            };
            super::super::passes::inline::inline_self(
                funcs,
                super::super::passes::inline::Limits {
                    cap: native.inline_cap,
                    stack,
                    repacked: true,
                    marked_past_budget: true,
                },
                target.abi(),
                super::reg_alloc::RegBanks::for_target(target)
                    .callee_gprs
                    .len(),
            );
        });
        // A function no path of which returns ends the blocks of the calls
        // to it, once the inliner has taken the small callees whole.
        pipeline.run("passes::noreturn::run", &mut ssa_funcs, |funcs| {
            super::super::passes::noreturn::run(funcs, program, true);
        });
        // Forward an inlined one-word struct return out of its frame slot:
        // a single full-width store + slot reads collapse to the stored
        // register value. Runs after the inliner produces the slot and
        // before store-forwarding cleans up any second-hop reload.
        pipeline.run("passes::struct_return_reg::run", &mut ssa_funcs, |funcs| {
            super::super::passes::struct_return_reg::run(funcs, native.strict_align);
        });
        // Constant folding over the post-inline tape: `Extend(Imm)` /
        // `Binop(Imm, Imm)` chains left by parameter substitution fold
        // to plain `Imm`, and immediate-operand binops take `BinopI`
        // form, so the rotate matcher and the branch folder see
        // constants.
        pipeline.run("passes::constfold::run", &mut ssa_funcs, |funcs| {
            super::super::passes::constfold::run(funcs);
        });
        // Re-run mem2reg on callers the inliner spliced into. A relocated
        // callee local can land on an address-free, single-width slot that
        // pre-inline mem2reg never saw (it did not exist then), so its store
        // and load stay in the frame -- and a constant stored there is not
        // folded into the `"i"`-constrained inline-asm operand that reads it.
        // Confined to inlined callers by the did_inline gate; promoted slots
        // feed the same debug-info location drop as the initial mem2reg.
        pipeline.run("ssa::mem2reg::run post-inline", &mut ssa_funcs, |funcs| {
            for f in funcs.iter_mut() {
                if f.did_inline {
                    super::vector_slots::run(f);
                    super::asm_outputs::run(f);
                    let promoted = super::mem2reg::run(f);
                    if !promoted.is_empty() {
                        promoted_local_slots
                            .entry(f.ent_pc)
                            .or_default()
                            .extend(promoted);
                    }
                }
            }
        });
        // The register transfers of an aggregate parameter or return join
        // the tape, so the object below is one sroa can split.
        pipeline.run("passes::agg_parts::run", &mut ssa_funcs, |funcs| {
            super::super::passes::agg_parts::run(funcs, target);
        });
        // A vector parameter or result the parts carry leaves its object
        // an ordinary vector local: promote it as the first run would have.
        pipeline.run("ssa::mem2reg::run vector parts", &mut ssa_funcs, |funcs| {
            use super::super::ir::{FunctionSsa, Inst, LoadKind};
            let whole = |k: &LoadKind| matches!(k, LoadKind::V128 | LoadKind::V256);
            // A vector the parts carry: a whole register's part, or an
            // 8-byte vector's, which moves as the 64 bits of a double.
            let vector = |f: &FunctionSsa, d: Option<u32>| {
                d.is_some_and(|d| f.agg_descs.get(d as usize).is_some_and(|d| d.vector))
            };
            let vector_parts = |f: &FunctionSsa| {
                f.insts.iter().any(|i| match i {
                    Inst::ParamPart { idx, kind, .. } => {
                        whole(kind) || vector(f, f.param_aggs.get(*idx as usize).copied().flatten())
                    }
                    Inst::RetPart { kind, .. } => whole(kind),
                    Inst::Call { call, .. } => { let CallOperands { ret_agg, .. } = &**call; vector(f, *ret_agg) },
                    Inst::AggParts { desc, parts, .. } => {
                        vector(f, Some(*desc))
                            || parts.iter().any(|&p| {
                                matches!(f.insts.get(p as usize), Some(Inst::Load { kind, .. }) if whole(kind))
                            })
                    }
                    _ => false,
                })
            };
            for f in funcs.iter_mut().filter(|f| !f.has_seh()) {
                if vector_parts(f) {
                    super::vector_slots::run(f);
                    super::asm_outputs::run(f);
                    let promoted = super::mem2reg::run(f);
                    if !promoted.is_empty() {
                        promoted_local_slots
                            .entry(f.ent_pc)
                            .or_default()
                            .extend(promoted);
                    }
                }
            }
        });
        // One value inserted into every lane is a broadcast, formed while a
        // wide vector's inserts still name it whole.
        pipeline.run("ssa::vector_slots::form_splats", &mut ssa_funcs, |funcs| {
            let max = if target.is_x86_64() { 32 } else { 16 };
            for f in funcs.iter_mut() {
                super::vector_slots::form_splats(f, max);
                super::vector_slots::form_parts(f);
            }
        });
        // Lane accesses of ymm / zmm values become part accesses once the
        // inliner has measured the bodies, which the split lengthens.
        pipeline.run(
            "ssa::vector_slots::split_wide_lanes",
            &mut ssa_funcs,
            |funcs| {
                for f in funcs.iter_mut() {
                    super::vector_slots::split_wide_lanes(f);
                }
            },
        );
        // Split address-taken local aggregates into per-field slots and
        // re-run mem2reg to promote them to SSA values, in every function
        // holding a candidate object; the promoted field slots feed the
        // same debug-info location drop as the initial mem2reg.
        pipeline.run("passes::sroa::run", &mut ssa_funcs, |funcs| {
            let usable_gpr = super::reg_alloc::usable_gpr_count(target, native.fixed_regs);
            let caller_gpr = super::reg_alloc::caller_gpr_count(target, native.fixed_regs);
            // What each function does with its pointer parameters, so a
            // call taking an object's address gives up only the fields
            // it can reach. Derived once over the whole unit, and only
            // where some function holds a candidate.
            let footprints = if funcs.iter().any(|f| !f.multi_cell_slots.is_empty()) {
                super::super::passes::sroa::param_footprints(funcs)
            } else {
                Default::default()
            };
            for f in funcs.iter_mut().filter(|f| !f.has_seh()) {
                let budget = super::super::passes::sroa::Budget {
                    usable: usable_gpr,
                    caller: caller_gpr,
                };
                let promoted = super::super::passes::sroa::run(f, budget, &footprints);
                if !promoted.is_empty() {
                    promoted_local_slots
                        .entry(f.ent_pc)
                        .or_default()
                        .extend(promoted);
                }
            }
        });
        // An aggregate built in a frame temporary and copied once is
        // built in the destination instead. Runs after sroa, whose
        // register budget leaves the wider objects in memory, and
        // before the frame is packed, so the temporary's cells go.
        pipeline.run("passes::copy_elide::run", &mut ssa_funcs, |funcs| {
            super::super::passes::copy_elide::run(funcs);
        });
        // Rotate idiom recognition: collapses `(x >> c) | (x << (W -
        // c))` chains to `BinopI(Ror, x, c)`. Runs after the inliner
        // so post-inline parameter substitutions expose the constant
        // rotate counts.
        pipeline.run("passes::rotate::run", &mut ssa_funcs, |funcs| {
            super::super::passes::rotate::run(funcs);
        });
        // A byte reversal spelled with shifts and masks, the rotates it
        // holds already folded.
        pipeline.run("passes::bswap::run", &mut ssa_funcs, |funcs| {
            super::super::passes::bswap::run(funcs);
        });
        // Fused multiply-add contraction (C99 6.5p8). Runs after the
        // inliner: an inlined body keeps the products its expressions
        // contract, and under `-ffp-contract=fast` a product reaching an
        // add through a parameter contracts too.
        let fast = program.fp_contract_fast;
        pipeline.run("passes::fma::run", &mut ssa_funcs, |funcs| {
            super::super::passes::fma::run(funcs, fast);
        });
        // Prove a null comparison of a const array's relocated pointer
        // member false. Runs after constfold has folded the constant
        // member offset (`ARRAY_SIZE(a) - 1` -> a fixed index), so the
        // branch fold below deletes the unreachable arm (e.g. an inlined
        // build-time-unreachable guard).
        pipeline.run("passes::const_global_fold::run", &mut ssa_funcs, |funcs| {
            super::super::passes::const_global_fold::run(funcs, program);
        });
        // Fold constant-condition branches and delete the blocks that
        // leaves unreachable (so their calls and extern references are
        // neither lowered nor relocated), to a fixed point: pruning a
        // folded branch's dead predecessor can collapse a merge phi and
        // expose a fresh constant condition one level down. The
        // const-data-aware form also folds loads from const initialized
        // data inside the same fixed point, so an inlined table lookup
        // whose index just became constant decides the next branch (a
        // build-time-assert guard reading a const table).
        pipeline.run("passes::simplify_branches::run", &mut ssa_funcs, |funcs| {
            super::super::passes::simplify_branches::run_with_const_data(
                funcs,
                program,
                &param_ranges,
            );
        });
        // Unified IPSCCP + purity lattice + memoized opportunistic CTFE to a
        // fixed point: subsumes post-fold `ipa_const_param` by propagating
        // parameter/return constants, ranges, `AddrConst`/`ConstData` loads,
        // and pure constant-argument calls across the call graph in one pass.
        pipeline.run("passes::ipsccp::run", &mut ssa_funcs, |funcs| {
            let hooked: alloc::collections::BTreeSet<usize> = (funcs.iter())
                .filter(|f| {
                    let entry = crate::c5::codegen::FunctionEntry::of(f, &native);
                    entry.profile.is_some() || entry.nops_before + entry.nops_after > 0
                })
                .map(|f| f.ent_pc)
                .collect();
            let res = super::super::passes::ipsccp::run(funcs, program, target, &hooked);
            let mut ranges_tightened = false;
            for (pc, ranges) in res.param_ranges {
                match param_ranges.get_mut(&pc) {
                    Some(existing) if existing.len() == ranges.len() => {
                        for (e, r) in existing.iter_mut().zip(ranges) {
                            let m = e.meet(r);
                            if m != *e {
                                *e = m;
                                ranges_tightened = true;
                            }
                        }
                    }
                    _ => {
                        param_ranges.insert(pc, ranges);
                        ranges_tightened = true;
                    }
                }
            }
            if res.rewrites > 0 || ranges_tightened {
                super::super::passes::simplify_branches::run_with_const_data(
                    funcs,
                    program,
                    &param_ranges,
                );
                // Re-run inlining once when IPSCCP shrank callees (e.g., dead
                // guards / CTFE calls folded away), unlocking per-site
                // specialization of newly small helpers.
                if native.inline_cap > 0 {
                    let escaping = super::super::passes::ipa_const_param::escaping_functions(
                        funcs, program, target,
                    );
                    let stack = if native.conserve_stack {
                        super::super::passes::inline::StackGrowth::CONSERVE
                    } else {
                        super::super::passes::inline::StackGrowth::DEFAULT
                    };
                    super::super::passes::inline::run(
                        funcs,
                        super::super::passes::inline::Limits {
                            cap: native.inline_cap,
                            stack,
                            repacked: true,
                            marked_past_budget: false,
                        },
                        target.abi(),
                        &code_syms,
                        &extern_fns,
                        &escaping,
                        &mut inline_baseline,
                        &mut sink,
                    );
                    super::super::passes::constfold::run(funcs);
                    super::super::passes::simplify_branches::run_with_const_data(
                        funcs,
                        program,
                        &param_ranges,
                    );
                }
            }
        });
    }
    // Re-run static DCE: inlining a static callee into its last caller,
    // and the branch fold dropping calls in unreachable arms, can leave
    // a static function with no remaining references. Dropping it now
    // keeps its body -- and any undefined symbol it alone referenced
    // (e.g. an unreachable build-time-assert canary the fold removed
    // from the caller) -- out of the object. It also reports the data the
    // pipeline orphaned; the passes below run on prebuilt bodies too, so a
    // compaction retry re-runs them and re-checks the report is empty.
    // A probe always reports: its caller compacts the program from this
    // set alone, so it needs the all-live one too.
    // The file-scope objects' spans, which the alias queries of the
    // forwarding and of LICM compare data offsets within.
    let objects = super::alias::data_objects(program);
    if native.optimizes() || mode == super::LowerMode::DataLivenessProbe {
        let sets = pipeline.run(
            "ssa::shadow::drop_unreachable_statics",
            &mut ssa_funcs,
            |funcs| {
                super::shadow::drop_unreachable_statics(
                    funcs,
                    graph(),
                    &reachable_owners,
                    mode == super::LowerMode::DataLivenessProbe,
                )
            },
        );
        if let Some(sets) = sets {
            // The probe's caller relowers the kept bodies; they move into the report.
            if mode == super::LowerMode::DataLivenessProbe {
                let funcs = core::mem::take(&mut ssa_funcs)
                    .into_iter()
                    .filter(|f| sets.func_pcs.contains(&f.ent_pc))
                    .collect();
                return Ok(super::Build {
                    diagnostics: reported(&mut sink)?,
                    data_liveness: Some(super::shadow::DataLiveness {
                        sets,
                        ssa: super::shadow::PrebuiltSsa {
                            funcs,
                            promoted_local_slots,
                            reachable_owners,
                            param_ranges,
                        },
                    }),
                    stopped_at_data_liveness: true,
                    ..Default::default()
                });
            }
            debug_assert!(walked, "data liveness did not converge after compaction");
        }
        // Frame compaction after inlining, promotion, and the branch
        // folds: slots with no remaining reference are dropped and the
        // survivors repacked, so a spliced-then-promoted callee region
        // stops occupying the frame. Before `index_fold`, whose derived
        // address forms the compactor does not model.
        let coalesce_dwarf = pipeline.run("ssa::slot_coalesce::run -O", &mut ssa_funcs, |funcs| {
            super::slot_coalesce::run(funcs, true, native.stack_protect)
        });
        coalesced_slot_remap.extend(coalesce_dwarf);
        pipeline.run("passes::split_crit_edges::run", &mut ssa_funcs, |funcs| {
            super::super::passes::split_crit_edges::run(funcs);
        });
        pipeline.run(
            "passes::drop_redundant_extend::run",
            &mut ssa_funcs,
            |funcs| {
                super::super::passes::drop_redundant_extend::run(funcs);
            },
        );
        // Expand the divides by a constant the walker and the constant
        // folder left whole. After the range rule above has read their
        // bounds; before the value numbering, which merges the quotient a
        // division and a remainder over the same operands both compute.
        pipeline.run("passes::divmod_const::run", &mut ssa_funcs, |funcs| {
            super::super::passes::divmod_const::run(funcs, &param_ranges);
        });
        // 4x partial unrolling of small exact-multiple counted loops, now that
        // inlining, IPSCCP, and constfold have exposed constant bounds and
        // before index_fold folds the 4 unrolled address offsets.
        let vec_opts = {
            let x86_features = if native.x86_features != crate::c5::X86Features::NONE {
                native.x86_features
            } else {
                program.x86_features
            };
            super::super::passes::vectorize::Options {
                target,
                x86_features,
                fixed_regs: native.fixed_regs,
                strict_align: native.strict_align,
                no_fp_regs: native.no_fp_regs || program.no_fp_regs,
                loops: native.vectorize_loops,
                slp: native.vectorize_slp,
            }
        };
        if native.unroll_loops {
            // A loop the loop vectorizer takes is left to it: its vector
            // body does the copies' work, and four copies are no loop it takes.
            let keep = |f: &FunctionSsa| {
                if vec_opts.loops {
                    super::super::passes::vectorize::loop_vec::planned_headers(
                        f, &vec_opts, &objects,
                    )
                } else {
                    alloc::collections::BTreeSet::new()
                }
            };
            pipeline.run("passes::unroll::run_partial", &mut ssa_funcs, |funcs| {
                super::super::passes::unroll::run_partial(funcs, &keep);
            });
        }
        // Indexed addressing: fold `base + index*scale` into the load /
        // store. Runs after every pass that reads the address arithmetic;
        // of the later ones only the store forwarding models the indexed
        // forms.
        pipeline.run("passes::index_fold::run", &mut ssa_funcs, |funcs| {
            super::super::passes::index_fold::run(funcs);
        });
        // Dominator-scoped CSE of pure arithmetic and address values.
        // After the index fold, so merging cannot weld two `base + K`
        // addresses the fold would have turned into displacements; the
        // canonical bases then feed store forwarding.
        pipeline.run("passes::cse::run", &mut ssa_funcs, |funcs| {
            let caps = super::reg_alloc::bank_capacity(target, native.fixed_regs);
            super::super::passes::cse::run(funcs, caps);
        });
        // Fold a frame address into each access through it at a constant
        // displacement. After the slot-level passes, which do not model a
        // displaced access, and the value numbering, which merges the
        // per-access `LocalAddr` duplicates the builder emits.
        pipeline.run(
            "passes::index_fold::fold_slot_addresses",
            &mut ssa_funcs,
            |funcs| {
                super::super::passes::index_fold::fold_slot_addresses(funcs, native.strict_align);
            },
        );
        // Rebuild the single modulo where the builder's split quotient
        // found no division to share with. After the value numbering,
        // which is what can still supply that second consumer.
        pipeline.run("passes::divmod_pair::run", &mut ssa_funcs, |funcs| {
            super::super::passes::divmod_pair::run(funcs);
        });
        // Store-to-load and load-to-load forwarding within a block. Runs
        // after the index fold so a struct field's store and load address
        // are both normalized to the same `(base, disp)`, and an element's
        // to the same `(base, index, scale)`. Bounded by live-range
        // extension so it does not pin scattered re-reads in a
        // register-starved unrolled loop.
        pipeline.run("passes::store_forward::run", &mut ssa_funcs, |funcs| {
            super::super::passes::store_forward::run(funcs, &objects);
            for f in funcs.iter_mut() {
                super::super::passes::store_forward::drop_overwritten_stores(f, false);
            }
        });
        // Again once the forwarding has made one value of a word the source
        // reread for each shift.
        pipeline.run("passes::rotate::run forwarded", &mut ssa_funcs, |funcs| {
            super::super::passes::rotate::run(funcs);
            super::super::passes::bswap::run(funcs);
        });
        // The stores the forwarding left to slots nothing reads go; the
        // slots lose their frame location.
        pipeline.run("passes::dead_slot_stores::run", &mut ssa_funcs, |funcs| {
            for f in funcs.iter_mut() {
                let freed = super::super::passes::dead_slot_stores::run(f);
                if !freed.is_empty() {
                    promoted_local_slots
                        .entry(f.ent_pc)
                        .or_default()
                        .extend(freed);
                }
            }
        });
        // Narrow stores the forwarding left that tile a word become one.
        pipeline.run("passes::merge_stores::run", &mut ssa_funcs, |funcs| {
            super::super::passes::merge_stores::run(
                funcs,
                target.is_little_endian(),
                native.strict_align,
            );
        });
        // A frame slot's store a later one overwrites goes once the merges
        // have formed the wide stores, so a narrow write over part of one
        // does not split it.
        pipeline.run(
            "passes::store_forward::drop_overwritten_stores slots",
            &mut ssa_funcs,
            |funcs| {
                for f in funcs.iter_mut() {
                    super::super::passes::store_forward::drop_overwritten_stores(f, true);
                }
            },
        );
        // The merges above can leave an operation reading one value twice,
        // or a constant, and a branch it decides.
        pipeline.run(
            "passes::simplify_branches::run_late",
            &mut ssa_funcs,
            |funcs| {
                super::super::passes::simplify_branches::run_late(funcs);
            },
        );
        // Short branches that only choose values become selects.
        pipeline.run("passes::if_convert::run", &mut ssa_funcs, |funcs| {
            super::super::passes::if_convert::run(funcs, target);
        });
        if native.vectorize_loops || native.vectorize_slp {
            pipeline.run("passes::vectorize::run", &mut ssa_funcs, |funcs| {
                super::super::passes::vectorize::run(funcs, vec_opts, &objects);
            });
        }
        b.late_opt_passes(&mut ssa_funcs, pipeline);
        // Rewrite `CallIndirect`-of-`ImmCode` pairs the passes since the
        // inline run exposed -- the post-inline promotions and the
        // forwarding above turn function-pointer cell reads into
        // `ImmCode` values -- so the emit issues direct calls. Last of
        // the passes that change call targets.
        pipeline.run("passes::inline::devirtualize", &mut ssa_funcs, |funcs| {
            let code_syms = defined_fn_syms(program);
            let extern_fns = extern_fn_targets(program);
            super::super::passes::inline::devirtualize(funcs, &code_syms, &extern_fns);
        });
        // A returned call result whose callee has this function's return
        // contract needs no renormalization, which a sibling call needs gone.
        pipeline.run("passes::return_call::run", &mut ssa_funcs, |funcs| {
            let tags = callee_return_tags(program, funcs);
            super::super::passes::return_call::run(funcs, &tags, target);
        });
        // An access past a pointer's step reads through the stepped value.
        pipeline.run(
            "passes::index_fold::rebase_on_steps",
            &mut ssa_funcs,
            |funcs| {
                funcs
                    .iter_mut()
                    .for_each(super::super::passes::index_fold::rebase_on_steps);
            },
        );
        // Block layout: fallthrough chains, loop rotation to
        // bottom-test. Reorders blocks and remaps block ids only, so it
        // runs last; the emit elides jumps to the next block in the new
        // order.
        pipeline.run("passes::layout::run", &mut ssa_funcs, |funcs| {
            super::super::passes::layout::run(funcs);
        });
    }
    // Upper bound on ent_pcs the lowering will reference. The walker stamps
    // `ent_pc` / `end_pc` against the ent_pc space, and the dense
    // `pc_to_native` table holds every reachable PC.
    let pc_extent = super::pc_extent_for_lowering(program, &ssa_funcs);
    st.pc_to_native = alloc::vec![usize::MAX; pc_extent + 1];
    // Per-callee variadic flag, derived from `FunctionSsa::is_variadic` for
    // locally-defined callees and from `Symbol::fn_type` for cross-TU
    // extern-declared callees. Each call site reads it to pick the host-ABI
    // vs c5-stack arg passing shape for the callee. Without the extern
    // entries here, a cross-TU call to a variadic function emits a
    // non-variadic register sequence and the callee reads junk from the c5
    // stack.
    let mut variadic_targets: alloc::collections::BTreeSet<usize> = ssa_funcs
        .iter()
        .filter(|f| f.is_variadic)
        .map(|f| f.ent_pc)
        .collect();
    b.note_callees(&ssa_funcs);
    {
        use crate::c5::symbol::Linkage;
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
            if sym.linkage == Linkage::External && sym.is_variadic() {
                variadic_targets.insert(sym.val as usize);
            }
            b.note_extern_callee(sym);
        }
    }
    // Branch on a zero test's operand directly. Immediately before
    // allocation so every mid-end fold keyed on the compare shape has
    // run.
    let abs32 = native.abs32_addrs(target);
    let extern_abs = abs32 && native.code_model == super::super::CodeModel::Kernel;
    for f in ssa_funcs.iter_mut() {
        super::super::passes::constfold_branch::strip_zero_test_conds(f);
        super::super::passes::constfold_branch::low_word_xor_to_compare(f, target.is_x86_64());
        if native.optimizes() {
            super::super::passes::constfold_branch::test_decrements(f);
        }
        crate::c5::asm::mark_static_operands(f);
        if abs32 {
            super::super::passes::index_fold::mark_abs_bases(f, extern_abs);
        }
        if target.is_x86_64() {
            super::super::passes::index_fold::mark_pc_rel_accesses(f, native.strict_align);
            if native.optimizes() {
                super::super::passes::index_fold::fold_indexed_disp(f);
            }
        }
        f.general_regs_only = native.no_fp_regs;
        if native.no_fp_regs && super::super::passes::general_regs::run(f).is_err() {
            return Err(C5Error::hard(
                Code::GENERAL_REGS_ONLY,
                alloc::format!(
                    "function `{}` computes a floating-point value, which needs the \
                     floating-point registers -mno-sse / -mgeneral-regs-only withhold",
                    f.name
                ),
            ));
        }
        f.tls_dynamic = native.pic
            && !native.pie
            && matches!(
                target,
                super::Target::LinuxX64 | super::Target::LinuxAarch64
            );
    }
    // At -O the operand-free values are set again past the calls they
    // would otherwise cross, then each function is allocated and
    // reallocated with its loop-invariant materializations hoisted and
    // with the spilled values' call-free reuse runs split out; a retry
    // is kept only when it lowers the function's loop-weighted cost.
    let data_len = program.data.len() + program.zero_fill_len;
    let ssa_allocs: alloc::vec::Vec<super::reg_alloc::Allocation> =
        pipeline.run("ssa::reg_alloc::allocate", &mut ssa_funcs, |funcs| {
            funcs
                .iter_mut()
                .map(|f| {
                    if target.is_x86_64() {
                        super::vector_slots::fp_lane_loads(f);
                        f.frees_rbp =
                            super::super::x86_64::emit::frame_pointer_free(f, target, &native);
                    }
                    super::mem2reg::zero_read_undefs(f);
                    if native.optimizes() && !f.has_seh() {
                        let capacity = super::reg_alloc::bank_capacity(target, native.fixed_regs);
                        super::pressure_order::lower_peaks(f, capacity);
                        super::remat::split_across_calls(f, target);
                        super::licm::allocate_hoisted(
                            f,
                            target,
                            native.fixed_regs,
                            data_len,
                            &objects,
                        )
                    } else {
                        super::reg_alloc::allocate(f, target, native.fixed_regs)
                    }
                })
                .collect()
        });
    #[cfg(feature = "std")]
    if super::dump::enabled(&native) {
        b.dump_unit(program, &ssa_funcs, &ssa_allocs, &mut ssa_dump);
    }
    #[cfg(feature = "std")]
    let _ssa_emit_pass_start = std::time::Instant::now();
    let name2entpc: alloc::collections::BTreeMap<alloc::string::String, usize> = ssa_funcs
        .iter()
        .map(|f| (f.name.clone(), f.ent_pc))
        .collect();
    let fn_align = native.min_function_alignment.max(1) as usize;
    let fn_align =
        if native.branch_padding() != super::super::BranchPadding::Off && target.is_x86_64() {
            fn_align.max(32)
        } else {
            fn_align
        };
    st.text_align = st.text_align.max(fn_align);
    // `aligned(N)` on a function raises its own entry's boundary.
    let code_aligns: alloc::collections::BTreeMap<&str, usize> = (program.symbols.iter())
        .filter(|s| s.code_align > 1 && s.class == crate::c5::token::Token::Fun as i64)
        .map(|s| (s.def_link_name(), s.code_align as usize))
        .collect();
    let marked = call_diagnostic_functions(program);
    for (func_ssa, alloc_for) in ssa_funcs.iter().zip(ssa_allocs.iter()) {
        let ent_pc = func_ssa.ent_pc;
        let entry = super::FunctionEntry::of(func_ssa, &native);
        // `-fmin-function-alignment=N`: the function's first byte starts at a
        // multiple of N, the gap filled with no-ops. Under
        // `-fpatchable-function-entry` that byte opens the no-op area, of
        // which `nops_before` precede the symbol.
        let align = fn_align.max(
            code_aligns
                .get(func_ssa.name.as_str())
                .copied()
                .unwrap_or(1),
        );
        st.text_align = st.text_align.max(align);
        // Under `-fsanitize=function` the 8 bytes ahead of the symbol hold
        // the signature and the type hash, unless no-ops take them.
        let prefix = func_ssa.type_hash.filter(|_| entry.nops_before == 0);
        b.align_entry(&mut st, align, if prefix.is_some() { 8 } else { 0 });
        if let Some(hash) = prefix {
            st.text_data_ranges.push((st.code.len(), 8));
            let signature = crate::c5::op::FUNCTION_PREFIX_SIGNATURE;
            st.code.extend_from_slice(&signature.to_le_bytes());
            st.code.extend_from_slice(&hash.to_le_bytes());
        }
        if entry.nops_before + entry.nops_after > 0 {
            st.patchable_entries.push(super::EntryArea {
                func: st.func_ent_pcs.len(),
                start: st.code.len(),
            });
        }
        b.entry_nops(&mut st.code, entry.nops_before);
        st.pc_to_native[ent_pc] = st.code.len();
        st.func_ent_pcs.push(ent_pc);
        st.func_names.push(func_ssa.name.clone());
        // Pre-resolve every `imm_data_extern` and `tls_addr_extern` value id
        // to its symbol name once per function so the emit can tag the
        // matching fixup with the cross-TU name.
        let extern_data_names: alloc::collections::BTreeMap<u32, alloc::string::String> = func_ssa
            .extern_imm_data_refs
            .iter()
            .map(|(v, sym_idx)| (*v, program.symbols[*sym_idx as usize].link_name().into()))
            .collect();
        let extern_tls_names: alloc::collections::BTreeMap<u32, crate::c5::codegen::TlsSymbolRef> =
            func_ssa
                .extern_tls_refs
                .iter()
                .map(|(v, sym_idx)| {
                    let sym = &program.symbols[*sym_idx as usize];
                    let name = sym.link_name().into();
                    (
                        *v,
                        super::super::TlsSymbolRef {
                            name,
                            defined_here: sym.defined_here,
                        },
                    )
                })
                .collect();
        let inputs = FunctionInputs {
            program,
            extern_data_names: &extern_data_names,
            extern_tls_names: &extern_tls_names,
            variadic_targets: &variadic_targets,
            name2entpc: &name2entpc,
        };
        let lowered = b.emit_function(
            st.function_emit(),
            &inputs,
            func_ssa,
            alloc_for,
            target,
            &native,
            imports,
            entry,
        );
        #[cfg(feature = "std")]
        if super::dump::enabled(&native) {
            b.dump_function(func_ssa, alloc_for, lowered.is_ok(), &mut ssa_dump);
        }
        if let Err(e) = lowered {
            return Err(unsupported_error(&e, B::ARCH, &func_ssa.name));
        }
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
        report_call_diagnostics(&mut sink, program, imports, &marked, func_ssa);
        let mut asm_warnings = core::mem::take(&mut st.asm_warnings);
        asm_warnings.dedup();
        for (site, code, text) in asm_warnings {
            let at = inst_loc(program, func_ssa, site as usize);
            sink.emit(
                code,
                at.or_else(|| function_loc(program, func_ssa.ent_pc)),
                text,
            );
        }
        st.func_ends.push(st.code.len());
    }
    b.after_functions(&mut st, &native);
    #[cfg(feature = "std")]
    if time_passes_enabled() {
        let us = _ssa_emit_pass_start.elapsed().as_micros();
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
    // Seeded with the inline-asm branch sites whose target this unit does
    // not define; they take the same by-name relocation.
    let mut user_extern_call_sites = core::mem::take(&mut st.asm_extern_call_sites);
    // A direct branch whose callee the linker resolves -- across a
    // named-section boundary, or to a weak definition a sibling unit
    // may override -- likewise becomes a by-name call relocation.
    let reloc_ctx =
        super::reloc_callee_ctx(program, &ssa_funcs, &st.pc_to_native, native.output_kind);
    let resolved_fixups: alloc::vec::Vec<B::Fixup> = {
        let fixups = b.take_fixups();
        let mut out = alloc::vec::Vec::with_capacity(fixups.len());
        for f in fixups {
            let instr_offset = B::fixup_native_offset(&f);
            let target_ent_pc = B::fixup_target_ent_pc(&f);
            let is_tail = B::fixup_is_tail(&f);
            if let Some(name) = extern_pc_lookup.get(&target_ent_pc) {
                user_extern_call_sites.push(super::UserExternCallSite {
                    instr_offset,
                    symbol_name: (*name).into(),
                    is_tail,
                });
            } else if let Some(name) = reloc_ctx.reloc_callee(instr_offset, target_ent_pc) {
                user_extern_call_sites.push(super::UserExternCallSite {
                    instr_offset,
                    symbol_name: name.into(),
                    is_tail,
                });
            } else {
                out.push(f);
            }
        }
        out
    };
    B::apply_fixups(&mut st.code, &resolved_fixups, &st.pc_to_native, pc_extent)?;

    // Capture the import call sites before the PLT pass rewrites their
    // displacement fields. The `OutputKind::Relocatable` writer reads these
    // to emit a by-name call relocation against each import's external
    // symbol; final-image writers ignore the list and rely on the
    // trampolines below.
    let mut reloc_call_sites: alloc::vec::Vec<super::RelocCallSite> = st
        .plt_call_fixups
        .iter()
        .map(|f| super::RelocCallSite {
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
        if native.output_kind != super::OutputKind::Relocatable {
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
    let mut func_fixups: alloc::vec::Vec<super::FuncFixup> =
        alloc::vec::Vec::with_capacity(st.pending_func_fixups.len());
    for (instr_offset, target_ent_pc) in core::mem::take(&mut st.pending_func_fixups) {
        // Cross-TU target: the placeholder ent_pc has no entry in
        // `pc_to_native`. Route to the same named-symbol channel that data
        // extern refs use; the linker resolves the address pair to
        // `text_vaddr + target` via the data_abs_relocs Text-section path.
        if let Some(&name) = extern_pc_lookup.get(&target_ent_pc) {
            st.user_extern_data_refs.push(super::UserExternDataRef {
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
            st.user_extern_data_refs.push(super::UserExternDataRef {
                instr_offset,
                symbol_name: name.into(),
                direct_pcrel: None,
                import_slot: false,
            });
            continue;
        }
        if let Some(name) = reloc_ctx.weak_target(target_ent_pc) {
            st.user_extern_data_refs.push(super::UserExternDataRef {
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
        func_fixups.push(super::FuncFixup {
            instr_offset,
            target_native_offset: target,
            addend: 0,
            part: super::AddrPart::Whole,
        });
    }

    // `&strcmp` (`Inst::ImmExtCode`) takes the address a data slot naming the
    // import holds (C99 6.5.9p6): the import from the GOT where the loader
    // binds slots, else the slots' trampoline, else the PLT stub.
    if native.output_kind != super::OutputKind::Relocatable {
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
                st.got_fixups.push(super::GotFixup {
                    instr_offset: fx.instr_offset,
                    part: super::AddrPart::Whole,
                    import_index: fx.import_index,
                    is_data_load: true,
                });
                continue;
            }
            let binding = imports.imports[fx.import_index].binding_idx;
            func_fixups.push(super::FuncFixup {
                instr_offset: fx.instr_offset,
                target_native_offset: (slot_trampolines.get(&binding).copied())
                    .unwrap_or(plt_trampoline_offsets[fx.import_index]),
                addend: 0,
                part: super::AddrPart::Whole,
            });
        }
    }

    if native.output_kind == super::OutputKind::Relocatable
        && target.binary_format() == super::BinaryFormat::Pe
    {
        super::read_import_slots(
            program,
            imports,
            &mut reloc_call_sites,
            &mut st.user_extern_data_refs,
        );
    }
    let entry_offset =
        if native.output_kind == super::OutputKind::Relocatable || program.entry_name.is_none() {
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
        };

    let asm_err = |m| C5Error::hard(Code::ASSEMBLER, alloc::format!("<file-scope asm>: {m}"));
    st.asm_sections
        .emit_cfi_sections(B::cfi_target(&native))
        .map_err(asm_err)?;
    let asm_unwind = super::cfi::seh_unwind(&st.asm_sections.cfi).map_err(asm_err)?;
    let (asm_section_list, asm_sym_decls) = st.asm_sections.into_parts(target.binary_format());
    st.rodata.place_literals();
    // A row names its funclet by text offset.
    for r in &mut st.seh_rows {
        r.handler = r.handler.map(|pc| st.pc_to_native[pc as usize] as u32);
    }
    #[cfg(feature = "listing")]
    let listing = st.code.take_listing();
    let mut build = super::Build {
        diagnostics: reported(&mut sink)?,
        emitted_relocs: alloc::vec::Vec::new(),
        named_sections: alloc::vec::Vec::new(),
        named_code_sections: alloc::vec::Vec::new(),
        export_forms: alloc::vec::Vec::new(),
        import_hints: Default::default(),
        asm_unwind,
        compact_unwind: alloc::vec::Vec::new(),
        eh_frame: alloc::vec::Vec::new(),
        data_import_binds: alloc::vec::Vec::new(),
        tls_data_import_binds: alloc::vec::Vec::new(),
        canonical_imports: alloc::vec::Vec::new(),
        preemptible_imports: alloc::vec::Vec::new(),
        // The GOT base is a cross-unit link fact; the single-TU emit
        // has no table to name.
        base_fixups: alloc::vec::Vec::new(),
        image_rel_fields: alloc::vec::Vec::new(),
        got_pcrel_fixups: alloc::vec::Vec::new(),
        asm_sections: asm_section_list,
        asm_sym_decls,
        text_data_ranges: st.text_data_ranges,
        asm_section_text_refs: st.asm_section_text_refs,
        asm_text_abs_refs: alloc::vec::Vec::new(),
        abs_addr_refs: alloc::vec::Vec::new(),
        asm_sym_fixups: st.asm_sym_fixups,
        asm_text_labels: st.asm_text_labels,
        copy_relocs: alloc::vec::Vec::new(),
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
        init_fini_arrays: Default::default(),
        entry_offset,
        got_fixups: st.got_fixups,
        data_fixups: st.data_fixups,
        rodata: st.rodata,
        data_pcrel_relocs: alloc::vec::Vec::new(),
        text_pcrel_relocs: alloc::vec::Vec::new(),
        text_abs_relocs: alloc::vec::Vec::new(),
        func_fixups,
        pc_to_native: st.pc_to_native.into(),
        func_ent_pcs: st.func_ent_pcs,
        func_ends: st.func_ends,
        patchable_entries: st.patchable_entries,
        mcount_sites: st.mcount_sites,
        early_returns: st.early_returns,
        lookups: Default::default(),
        seh_rows: st.seh_rows,
        seh_handler: None,
        func_names: st.func_names,
        func_prologue_native: st.func_prologue_native,
        promoted_local_slots,
        coalesced_slot_remap,
        local_shift_bytes: st.local_shift_bytes,
        param_frame_offsets: st.param_frame_offsets,
        region_frame_offsets: st.region_frame_offsets,
        fn_unwind: alloc::vec::Vec::new(),
        // The PE unwind tables and the frame descriptions read them.
        a64_unwind: if target.is_aarch64() {
            st.a64_unwind
        } else {
            alloc::vec::Vec::new()
        },
        reloc_call_sites,
        user_extern_call_sites,
        user_extern_data_refs: st.user_extern_data_refs,
        ssa_line_rows: st.ssa_line_rows,
        // `imports` is set by `lower_for` after this returns; the
        // resolver runs once up there and the value is shared with
        // both the lowering and the writer. Default-empty here keeps
        // the per-arch lowering oblivious to the resolver.
        imports: super::ResolvedImports::default(),
        abi: super::Abi::default(),
        tls_data: program.tls_data.clone(),
        tls_init_size: program.tls_init_size,
        tls_zero_fill_len: program.tls_zero_fill_len,
        tls_align: program.tls_align,
        tls_index_fixups: st.tls_index_fixups,
        tls_index_slot: None,
        delay_import_table: None,
        pe_unwind: alloc::vec::Vec::new(),
        guard_cf: None,
        tls_got: alloc::vec::Vec::new(),
        tls_got_fields: alloc::vec::Vec::new(),
        static_tls: false,
        data_relocs: alloc::vec::Vec::new(),
        extern_data_relocs: alloc::vec::Vec::new(),
        code_relocs: alloc::vec::Vec::new(),
        tls_data_relocs: alloc::vec::Vec::new(),
        tls_extern_data_relocs: alloc::vec::Vec::new(),
        tls_code_relocs: alloc::vec::Vec::new(),
        label_relocs: st.label_relocs,
        image_base_slots: alloc::vec::Vec::new(),
        tls_image_base_slots: alloc::vec::Vec::new(),
        exports: alloc::vec::Vec::new(),
        dynamic_exports: alloc::vec::Vec::new(),
        forwarded_exports: alloc::vec::Vec::new(),
        protected_exports: Default::default(),
        unique_symbols: Default::default(),
        image_symbols: alloc::vec::Vec::new(),
        output_kind: super::OutputKind::Executable,
        pic_link: native.pic || native.pic_link,
        exec_form: Default::default(),
        elf: Default::default(),

        code_model: native.code_model,
        elf_class: native.elf_class,
        keep_local_labels: native.keep_local_labels,
        shared_lib_name: None,
        dllmain_pc: None,
        macho_tlv_fixups: alloc::vec::Vec::new(),
        macho_tlv_descriptors: alloc::vec::Vec::new(),
        elf_tpoff_fixups: st.elf_tpoff_fixups,
        // Overwritten by `lower_for` from `NativeOptions::debug_info`.
        debug_info: true,
        unwind_tables: false,
        merged_dwarf: None,
        pdb_path: None,
        resources: alloc::vec::Vec::new(),
        pe: Default::default(),
        mach_o: Default::default(),
        // Every import on this single-TU path gets a trampoline (data
        // imports ride `ResolvedImports::data_bindings`, not `imports`).
        plt_trampoline_offsets: plt_trampoline_offsets.into_iter().map(Some).collect(),
        data_liveness: None,
        stopped_at_data_liveness: false,
        ssa_dump,
        #[cfg(feature = "listing")]
        listing,
    };
    b.install(&mut build);
    Ok(build)
}

#[cfg(test)]
mod tests {
    use super::super::super::ir::LoadKind;
    use super::super::reg_alloc::Place;

    /// The run ends at the first instruction that writes a register: a
    /// value the body reads, or a frame store whose value is read. A
    /// marker, an unread store and an unread pure value leave it open.
    #[test]
    fn entry_read_run_ends_at_the_first_register_write() {
        use super::super::super::ir::{Block, FunctionSsa, Inst, StoreKind, Terminator};
        use super::super::operands::compute_use_counts;
        let part = |idx| Inst::ParamPart {
            idx,
            part: 0,
            kind: LoadKind::I64,
        };
        let insts = alloc::vec![
            Inst::AllocaInit(0),
            part(0),
            Inst::StoreLocal {
                disp: 0,
                off: -1,
                value: 1,
                kind: StoreKind::I64,
                volatile: false,
                nsw: false,
            },
            Inst::Imm(7),
            Inst::ParamRef {
                idx: 1,
                kind: LoadKind::I64,
            },
            Inst::LocalAddr(-2),
            part(2),
            Inst::Store {
                addr: 5,
                disp: 0,
                value: 6,
                kind: StoreKind::I64,
                volatile: false,
                align: 0,
                pc_rel: false
            },
        ];
        let func = |ret| FunctionSsa {
            blocks: alloc::vec![Block {
                start_pc: 0,
                inst_range: 0..insts.len() as u32,
                terminator: Terminator::Return(Some(ret)),
            }],
            insts: insts.clone(),
            ..Default::default()
        };
        let f = func(4);
        assert_eq!(super::entry_read_run(&f, &compute_use_counts(&f)), [1, 4]);
        let f = func(2);
        assert_eq!(super::entry_read_run(&f, &compute_use_counts(&f)), [1]);
    }
    use super::{
        CodeBuf, EmitBackend, PlaceMove, Unsupported, schedule_place_moves, unsupported_error,
    };
    use alloc::vec::Vec;

    const MOV: u8 = 1;
    const EXT: u8 = 2;
    const XCHG: u8 = 3;
    const STORE: u8 = 4;
    const LOAD: u8 = 5;
    const HOLD: u8 = 14;
    const STAGE: u8 = 15;
    /// Registers precede the spill slots in the replayed state.
    const REGS: usize = 16;

    /// Records each integer transfer as `[op, a, b, c]` for [`replay`];
    /// `xchg` is whether the target exchanges registers.
    struct Rec {
        xchg: bool,
    }

    fn width(kind: LoadKind) -> u8 {
        match kind {
            LoadKind::I8 => 8,
            LoadKind::I16 => 16,
            LoadKind::I32 => 32,
            _ => unreachable!("not a sign extension: {kind:?}"),
        }
    }

    impl EmitBackend for Rec {
        type Frame = ();
        const ARCH: &'static str = "test";
        fn fp_reg_mov(&self, _: &mut CodeBuf, _: u8, _: u8) {
            unreachable!()
        }
        fn fp_spill_store(&self, _: &mut CodeBuf, _: (), _: u32, _: u8) {
            unreachable!()
        }
        fn fp_spill_load(&self, _: &mut CodeBuf, _: (), _: u32, _: u8) {
            unreachable!()
        }
        fn v128_reg_mov(&self, _: &mut CodeBuf, _: u8, _: u8) {
            unreachable!()
        }
        fn v128_spill_store(&self, _: &mut CodeBuf, _: (), _: u32, _: u8) {
            unreachable!()
        }
        fn v128_spill_load(&self, _: &mut CodeBuf, _: (), _: u32, _: u8) {
            unreachable!()
        }
        fn int_reg_mov(&self, code: &mut CodeBuf, dst: u8, src: u8) {
            code.extend([MOV, dst, src, 0]);
        }
        fn int_reg_ext(&self, code: &mut CodeBuf, dst: u8, src: u8, kind: LoadKind) {
            code.extend([EXT, dst, src, width(kind)]);
        }
        fn int_reg_xchg(&self, code: &mut CodeBuf, a: u8, b: u8) -> bool {
            if self.xchg {
                code.extend([XCHG, a, b, 0]);
            }
            self.xchg
        }
        fn int_spill_store(&self, code: &mut CodeBuf, _: (), slot: u32, src: u8, base: u8) {
            assert_eq!(base, STAGE);
            code.extend([STORE, slot as u8, src, 0]);
        }
        fn int_spill_load(&self, code: &mut CodeBuf, _: (), slot: u32, dst: u8) {
            code.extend([LOAD, dst, slot as u8, 0]);
        }
        fn int_spill_store_staged(
            &self,
            code: &mut CodeBuf,
            _: (),
            slot: u32,
            stage: u8,
            hold: u8,
        ) {
            assert_eq!((stage, hold), (STAGE, HOLD));
            code.extend([STORE, slot as u8, stage, 0]);
        }
        fn int_spill_store_auto(&self, _: &mut CodeBuf, _: (), _: u32, _: u8) {
            unreachable!()
        }
        fn int_reg_load_imm(&self, _: &mut CodeBuf, _: u8, _: i64) {
            unreachable!()
        }
        fn fp_reg_from_int_reg(&self, _: &mut CodeBuf, _: u8, _: u8, _: bool) {
            unreachable!()
        }
    }

    fn sext(v: u64, bits: u8) -> u64 {
        let sh = 64 - u32::from(bits);
        (((v << sh) as i64) >> sh) as u64
    }

    fn loc(p: Place) -> usize {
        match p {
            Place::IntReg(r) => r as usize,
            Place::Spill(s) => REGS + s as usize,
            _ => unreachable!(),
        }
    }

    fn replay(code: &[u8], st: &mut [u64]) {
        for op in code.chunks(4) {
            let (a, b) = (op[1] as usize, op[2] as usize);
            match op[0] {
                MOV => st[a] = st[b],
                EXT => st[a] = sext(st[b], op[3]),
                XCHG => st.swap(a, b),
                STORE => st[REGS + a] = st[b],
                LOAD => st[a] = st[REGS + b],
                _ => unreachable!(),
            }
        }
    }

    /// Schedule `moves`, check the replayed code against the parallel copy
    /// (every target takes its converted source as it was on entry, every
    /// other place but the scratch keeps its value), and return the code.
    fn check(rec: &Rec, moves: &[PlaceMove]) -> Vec<u8> {
        let mut pending = moves.to_vec();
        let mut code = CodeBuf::default();
        schedule_place_moves(rec, &mut code, &mut pending, (), HOLD, STAGE).unwrap();
        let code = code.into_bytes();
        // Bytes 0, 1 and 3 have their sign bits set and byte 7 does not, so
        // each extension width gives a different value; `i` tells places apart.
        let init: Vec<u64> = (0..REGS as u64 + 8)
            .map(|i| 0x35a5_f00d_9b00_b480 | i << 16 | i)
            .collect();
        let mut want = init.clone();
        for m in moves {
            let v = init[loc(m.src)];
            want[loc(m.dst)] = m.ext.map_or(v, |k| sext(v, width(k)));
        }
        let mut got = init;
        replay(&code, &mut got);
        want[HOLD as usize] = got[HOLD as usize];
        want[STAGE as usize] = got[STAGE as usize];
        assert_eq!(got, want, "{moves:?} -> {code:?}");
        code
    }

    fn mv(src: Place, dst: Place, ext: Option<LoadKind>) -> PlaceMove {
        PlaceMove { src, dst, ext }
    }

    #[test]
    fn a_parallel_copy_with_conversions_keeps_its_meaning() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let places: Vec<Place> = (0..6)
            .map(Place::IntReg)
            .chain((0..4).map(Place::Spill))
            .collect();
        let exts = [
            None,
            Some(LoadKind::I8),
            Some(LoadKind::I16),
            Some(LoadKind::I32),
        ];
        for _ in 0..4000 {
            let mut dsts = places.clone();
            for i in (1..dsts.len()).rev() {
                dsts.swap(i, next(i + 1));
            }
            dsts.truncate(1 + next(places.len()));
            let mut srcs = dsts.clone();
            if next(2) == 0 {
                // A permutation of the targets: cycles and self-moves only.
                for i in (1..srcs.len()).rev() {
                    srcs.swap(i, next(i + 1));
                }
            } else {
                for s in srcs.iter_mut() {
                    *s = places[next(places.len())];
                }
            }
            let moves: Vec<PlaceMove> = dsts
                .iter()
                .zip(&srcs)
                .map(|(&dst, &src)| mv(src, dst, exts[next(exts.len())]))
                .collect();
            check(&Rec { xchg: false }, &moves);
            check(&Rec { xchg: true }, &moves);
        }
    }

    #[test]
    fn a_converting_move_is_one_instruction() {
        let code = check(
            &Rec { xchg: true },
            &[mv(Place::IntReg(0), Place::IntReg(9), Some(LoadKind::I32))],
        );
        assert_eq!(code, [EXT, 9, 0, 32]);
    }

    /// An extension in place is a write, made after the other read of its
    /// register; a plain self-move emits nothing.
    #[test]
    fn a_conversion_in_place_follows_the_copy_out() {
        let r = Place::IntReg;
        let moves = [
            mv(r(0), r(0), Some(LoadKind::I32)),
            mv(r(0), r(1), None),
            mv(r(2), r(2), None),
        ];
        assert_eq!(
            check(&Rec { xchg: false }, &moves),
            [MOV, 1, 0, 0, EXT, 0, 0, 32]
        );
    }

    #[test]
    fn a_conversion_into_a_slot_is_staged() {
        let moves = [mv(Place::IntReg(0), Place::Spill(3), Some(LoadKind::I16))];
        assert_eq!(
            check(&Rec { xchg: false }, &moves),
            [EXT, STAGE, 0, 16, STORE, 3, STAGE, 0]
        );
    }

    /// A swap exchanges its plain move and extends in place; without an
    /// exchange it takes three moves.
    #[test]
    fn a_swap_exchanges_its_plain_move() {
        let r = Place::IntReg;
        let moves = [mv(r(0), r(1), None), mv(r(1), r(0), Some(LoadKind::I32))];
        assert_eq!(
            check(&Rec { xchg: true }, &moves),
            [XCHG, 0, 1, 0, EXT, 0, 0, 32]
        );
        assert_eq!(check(&Rec { xchg: false }, &moves).len(), 3 * 4);
    }

    /// A cycle of conversions is staged, not exchanged: one instruction per
    /// move plus the staging copy.
    #[test]
    fn a_cycle_of_conversions_is_staged() {
        let r = Place::IntReg;
        let moves = [
            mv(r(0), r(1), Some(LoadKind::I32)),
            mv(r(1), r(2), Some(LoadKind::I8)),
            mv(r(2), r(0), Some(LoadKind::I16)),
        ];
        let code = check(&Rec { xchg: true }, &moves);
        assert_eq!(code.len(), 4 * 4, "{code:?}");
        assert!(code.chunks(4).all(|op| op[0] != XCHG), "{code:?}");
    }

    /// `unsupported_error` reads only the `Unsupported` it is given, so the
    /// text below is what every feature configuration reports, `no_std`
    /// included.
    #[test]
    fn a_named_reason_reaches_the_diagnostic_verbatim() {
        let e = Unsupported::new("inline asm: unsupported instruction `Add`");
        assert_eq!(
            alloc::format!("{}", unsupported_error(&e, "x86_64", "main")),
            "error: inline asm: unsupported instruction `Add` (x86_64, function `main`) [B4001] [unsupported]"
        );
    }
}
