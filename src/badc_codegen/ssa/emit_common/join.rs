//! What functions emitted apart from the rest of their unit have, moved to where their code goes.

use alloc::vec::Vec;

use super::lower::LowerState;
use crate::badc_codegen::{
    A64Unwind, AbsAddrRef, AbsAddrTarget, AsmSymFixup, DataFixup, EarlyReturn, ElfTpoffFixup,
    FnUnwind, GotFixup, LabelReloc, LineRow, MachoTlvFixup, PltCallFixup, RodataAbs64,
    RodataAddrFixup, RodataBuild, RodataRel32, SehRow, TlsIndexFixup, UserExternCallSite,
    UserExternDataRef,
};

/// Where the code and the read-only data of a part begin in those of the unit.
#[derive(Clone, Copy)]
pub(crate) struct PartStart {
    pub(crate) code: usize,
    pub(crate) rodata: usize,
}

/// An offset in the code.
trait Offset {
    fn add(&mut self, by: usize);
}

impl Offset for usize {
    fn add(&mut self, by: usize) {
        *self += by;
    }
}
impl Offset for u64 {
    fn add(&mut self, by: usize) {
        *self += by as u64;
    }
}
impl Offset for u32 {
    fn add(&mut self, by: usize) {
        *self += by as u32;
    }
}
impl Offset for Option<u32> {
    fn add(&mut self, by: usize) {
        *self = self.map(|at| at + by as u32);
    }
}

/// A record with places in a part.
pub(crate) trait Moves {
    fn move_to(&mut self, start: PartStart);
}

macro_rules! moves {
    ($($record:ty: $($place:ident)+ $(, rodata $($in_rodata:ident)+)?;)+) => {$(
        impl Moves for $record {
            fn move_to(&mut self, start: PartStart) {
                $(self.$place.add(start.code);)+
                $($(self.$in_rodata.add(start.rodata);)+)?
            }
        }
    )+};
}

moves! {
    A64Unwind: begin end;
    AsmSymFixup: instr_offset;
    DataFixup: instr_offset;
    // The other places are from `begin` on.
    EarlyReturn: begin;
    ElfTpoffFixup: imm_offset;
    FnUnwind: begin end;
    GotFixup: instr_offset;
    LabelReloc: text_offset;
    LineRow: at;
    MachoTlvFixup: offset;
    PltCallFixup: instr_offset;
    RodataAbs64: text_offset, rodata slot_offset;
    RodataAddrFixup: code_offset, rodata rodata_offset;
    RodataRel32: text_offset, rodata slot_offset base_offset;
    SehRow: func begin end target;
    TlsIndexFixup: instr_offset;
    UserExternCallSite: instr_offset;
    UserExternDataRef: instr_offset;
}

impl Moves for AbsAddrRef {
    fn move_to(&mut self, start: PartStart) {
        self.field_offset += start.code;
        if let AbsAddrTarget::Rodata(at) = &mut self.target {
            at.add(start.rodata);
        }
    }
}

impl Moves for usize {
    fn move_to(&mut self, start: PartStart) {
        self.add(start.code);
    }
}

/// A place, and what is there.
impl Moves for (usize, usize) {
    fn move_to(&mut self, start: PartStart) {
        self.0.add(start.code);
    }
}

/// Appends the records of a part to those of the unit.
pub(crate) fn join<T: Moves>(all: &mut Vec<T>, part: Vec<T>, start: PartStart) {
    all.extend(part.into_iter().map(|mut record| {
        record.move_to(start);
        record
    }));
}

impl LowerState {
    /// Takes over what functions have that were emitted apart. Their code goes to the end of this
    /// one.
    pub(crate) fn join(&mut self, part: Self) -> PartStart {
        // All of it, so that nothing new is forgotten here.
        let Self {
            code,
            func_ent_pcs,
            func_ends,
            patchable_entries,
            mcount_sites,
            early_returns,
            seh_rows,
            a64_unwind,
            funclet_frames,
            func_names,
            func_prologue_native,
            ssa_line_rows,
            got_fixups,
            plt_call_fixups,
            data_fixups,
            user_extern_data_refs,
            pending_func_fixups,
            tls_index_fixups,
            elf_tpoff_fixups,
            asm_extern_call_sites,
            asm_sym_fixups,
            text_align,
            label_relocs,
            text_data_ranges,
            local_shift_bytes,
            frame_stack,
            param_frame_offsets,
            region_frame_offsets,
            placed,
            pc_to_native: _,
            rodata,
        } = part;
        let start = PartStart {
            code: self.code.len(),
            rodata: self.rodata.start_of(&rodata),
        };
        self.code.append(code);
        for mut entry in patchable_entries {
            entry.func += self.func_ent_pcs.len();
            entry.start += start.code;
            self.patchable_entries.push(entry);
        }
        self.func_ent_pcs.extend(func_ent_pcs);
        self.func_names.extend(func_names);
        join(&mut self.func_ends, func_ends, start);
        join(&mut self.mcount_sites, mcount_sites, start);
        join(&mut self.early_returns, early_returns, start);
        join(&mut self.seh_rows, seh_rows, start);
        join(&mut self.a64_unwind, a64_unwind, start);
        self.ssa_line_rows.join(ssa_line_rows, start);
        join(&mut self.got_fixups, got_fixups, start);
        join(&mut self.plt_call_fixups, plt_call_fixups, start);
        join(&mut self.data_fixups, data_fixups, start);
        join(
            &mut self.user_extern_data_refs,
            user_extern_data_refs,
            start,
        );
        join(&mut self.pending_func_fixups, pending_func_fixups, start);
        join(&mut self.tls_index_fixups, tls_index_fixups, start);
        join(&mut self.elf_tpoff_fixups, elf_tpoff_fixups, start);
        join(
            &mut self.asm_extern_call_sites,
            asm_extern_call_sites,
            start,
        );
        join(&mut self.asm_sym_fixups, asm_sym_fixups, start);
        join(&mut self.label_relocs, label_relocs, start);
        join(&mut self.text_data_ranges, text_data_ranges, start);
        self.funclet_frames.extend(funclet_frames);
        self.local_shift_bytes.extend(local_shift_bytes);
        self.frame_stack.extend(frame_stack);
        self.param_frame_offsets.extend(param_frame_offsets);
        self.region_frame_offsets.extend(region_frame_offsets);
        let prologues = func_prologue_native.into_iter();
        (self.func_prologue_native).extend(prologues.map(|(pc, at)| (pc, at + start.code)));
        let placed = placed.into_iter().map(|(pc, at)| (pc, at + start.code));
        self.placed.extend(placed);
        self.text_align = self.text_align.max(text_align);
        self.rodata.join(rodata, start);
        start
    }
}

impl RodataBuild {
    /// Where the tables of `part` go: their slots have one width in a unit.
    fn start_of(&self, part: &Self) -> usize {
        let width = if part.abs64.is_empty() { 4 } else { 8 };
        match part.bytes.is_empty() {
            true => self.bytes.len(),
            false => self.bytes.len().next_multiple_of(width),
        }
    }

    fn join(&mut self, part: Self, start: PartStart) {
        let Self {
            bytes,
            addr_fixups,
            rel32,
            abs64,
            literals,
        } = part;
        self.bytes.resize(start.rodata, 0);
        self.bytes.extend(bytes);
        join(&mut self.addr_fixups, addr_fixups, start);
        join(&mut self.rel32, rel32, start);
        join(&mut self.abs64, abs64, start);
        self.literals.join(literals, start.code);
    }
}
