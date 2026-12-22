//! Native ELF link step -- consumes one or more
//! [`NativeObject`]s (produced by `codegen/elf_reloc.rs`,
//! parsed back by `object::parse_native_elf`) and
//! returns the merged sections + resolved symbol table the
//! final-image writer will package as an `ET_EXEC` /
//! `ET_DYN` / `IMAGE_EXECUTABLE` / `MH_EXECUTE`.
//!
//! Scope: section concat, symbol resolution across units,
//! intra-unit (`Text`/`Data` section-symbol) and cross-unit
//! (`STB_GLOBAL` -> defining unit) relocs. Imports the units
//! reach for (libc `printf` / `malloc` / ...) stay as
//! [`MergedNative::imports`] entries the final-image writer
//! pours into the dynamic linker's PLT pool.

#![cfg(feature = "std")]

use crate::c5::diag::Code;
use crate::c5::object::elf_abi::{
    EM_AARCH64, EM_X86_64, STB_GNU_UNIQUE, STT_FILE, STT_FUNC, STT_NOTYPE, STT_OBJECT, STT_SECTION,
    STT_TLS, STV_DEFAULT, STV_HIDDEN, STV_INTERNAL, STV_PROTECTED,
};
use alloc::borrow::Cow;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use hashbrown::HashMap;

use crate::c5::error::C5Error;

use super::got_relax::{self, is_x86_64_got_pcrel, is_x86_64_got_slot_ref};
use super::object::{
    EH_FRAME, ElfTpoffTarget, InitTable, InitTarget, NativeMachine, NativeObject, NativeReloc,
    NativeSymSection, NativeSymbol, RelocOrigin, RelocSite, SectionFamily, SharedLibrary, SymRef,
    reloc_desc,
};
use super::section_groups::SectionGroups;
use crate::c5::codegen::{
    BinaryFormat, CompactUnwind, DataImportBind, EhFrameBlock, EhFrameField, EhFrameTarget,
    GuardTableSymbol, PointerSlot,
};

mod guard_cf;
use crate::c5::layout::{pad_to_align as align_up, round_up as align_usize};
// A tail-call `b <sym>` reaches its target the same way `bl` does --
// a 26-bit PC-relative branch immediate -- so `R_AARCH64_JUMP26` shares
// CALL26's patch, PLT eligibility, and undefined-weak handling. Emitted
// by other toolchains' objects; c5's own codegen uses CALL26 for calls.
// `R_X86_64_REX_GOTPCRELX` is the relaxable variant of GOTPCREL marking
// a `REX mov reg, [rip+disp32]` GOT load (psABI B.2); emitted by c5's
// writer and other toolchains.
use super::tls_relax::{self, Model, TLS_GET_ADDR, TLS_MODULE_BASE};
use super::{internal_err, link_err};
use crate::c5::object::elf_reloc_types::AbsCheck;
use crate::c5::object::elf_reloc_types::{
    R_AARCH64_ABS32, R_AARCH64_ABS64, R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE,
    R_AARCH64_ADR_PREL_LO21, R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26, R_AARCH64_GOTPCREL32,
    R_AARCH64_JUMP26, R_AARCH64_LD_PREL_LO19, R_AARCH64_LD64_GOT_LO12_NC,
    R_AARCH64_LDST64_ABS_LO12_NC, R_AARCH64_PREL32, R_AARCH64_PREL64, R_AARCH64_TLS_DTPREL64,
    R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSDESC_CALL,
    R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSGD_ADD_LO12_NC, R_AARCH64_TLSGD_ADR_PAGE21,
    R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, R_PE_ADDR32NB,
    R_X86_64_32, R_X86_64_32S, R_X86_64_64, R_X86_64_DTPOFF32, R_X86_64_DTPOFF64, R_X86_64_GOT64,
    R_X86_64_GOTOFF64, R_X86_64_GOTPC32, R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTPC64,
    R_X86_64_GOTPCREL, R_X86_64_GOTTPOFF, R_X86_64_PC32, R_X86_64_PC64, R_X86_64_PLT32,
    R_X86_64_PLTOFF64, R_X86_64_REX_GOTPCRELX, R_X86_64_TLSDESC_CALL, R_X86_64_TLSGD,
    R_X86_64_TLSLD, TprelField, aarch64_abs_field, aarch64_dtprel_field, aarch64_is_tls,
    aarch64_ldst_lo12_scale, aarch64_movw_field, aarch64_pcrel_data_field, aarch64_pcrel_imm_field,
    aarch64_reloc_desc, aarch64_tprel_field, x86_64_abs_field, x86_64_is_tls,
    x86_64_pcrel_data_field, x86_64_reloc_desc, x86_64_tpoff_field,
};

/// The tag this module's diagnostics carry.
const MODULE: &str = "";

/// The language handler a `__try` scope table names (PE).
pub(crate) const LANGUAGE_HANDLER: &str = "__C_specific_handler";

pub(crate) use crate::c5::object::elf_reloc_types::{GOT_BASE_SYMBOL, IMAGE_BASE_SYMBOL};

/// The slot the loader writes a PE image's TLS index to.
pub(crate) const TLS_INDEX: &str = "_tls_index";

/// A PE image's `IMAGE_TLS_DIRECTORY`, as the MSVC runtime names it.
pub(crate) const TLS_DIRECTORY: &str = "_tls_used";

/// A PE image's `IMAGE_LOAD_CONFIG_DIRECTORY`, as the MSVC and WDK
/// runtimes name it.
const LOAD_CONFIG: &str = "_load_config_used";

/// The control-flow-guard tables and counts a load-config directory names,
/// which link.exe and lld-link define for a PE image: 0 in one linked
/// without `/guard:cf`, which carries none of the tables.
const PE_GUARD_SYMBOLS: [&str; 10] = [
    "__guard_fids_table",
    "__guard_fids_count",
    "__guard_flags",
    "__guard_iat_table",
    "__guard_iat_count",
    "__guard_longjmp_table",
    "__guard_longjmp_count",
    "__guard_eh_cont_table",
    "__guard_eh_cont_count",
    "__enclave_config",
];

/// A relocation whose site reads a GOT slot: the value it wants is the
/// symbol's address, taken from storage the loader fills, not a
/// PC-relative distance to the symbol itself.
pub(crate) const fn is_got_reloc(machine: NativeMachine, rtype: u32) -> bool {
    match machine {
        NativeMachine::X86_64 => is_x86_64_got_slot_ref(rtype),
        NativeMachine::Aarch64 => {
            matches!(rtype, R_AARCH64_ADR_GOT_PAGE | R_AARCH64_LD64_GOT_LO12_NC)
        }
    }
}

/// A 32-bit data field holding the distance to a symbol's GOT slot. The
/// slot holds `S` and the field `G + A - P` on x86-64; on aarch64 the slot
/// holds `S + A` and the field `G - P`.
const fn is_data_got_reloc(machine: NativeMachine, rtype: u32) -> bool {
    match machine {
        NativeMachine::X86_64 => rtype == R_X86_64_GOTPCREL,
        NativeMachine::Aarch64 => rtype == R_AARCH64_GOTPCREL32,
    }
}

/// A relocation whose site transfers control: the field locates an
/// entry point -- a branch displacement, or the large code model's
/// offset from the GOT base -- so the reference binds to a call stub.
/// No slot read can satisfy one.
pub(crate) const fn is_branch_reloc(machine: NativeMachine, rtype: u32) -> bool {
    match machine {
        NativeMachine::X86_64 => matches!(rtype, R_X86_64_PLT32 | R_X86_64_PLTOFF64),
        NativeMachine::Aarch64 => matches!(rtype, R_AARCH64_CALL26 | R_AARCH64_JUMP26),
    }
}

/// Whether an image exports `sym`: at default or protected visibility, a
/// function or an object a `#pragma export` names, any function under
/// `--export-all`, any object under `--export-data`.
pub(crate) fn exports_definition(
    sym: &MergedSymbol,
    named: bool,
    export_all: bool,
    export_data: bool,
) -> bool {
    matches!(sym.visibility, STV_DEFAULT | STV_PROTECTED)
        && match sym.section {
            NativeSymSection::Text => named || export_all,
            NativeSymSection::Data | NativeSymSection::Bss | NativeSymSection::Tls => {
                named || export_data
            }
            _ => false,
        }
}

/// A reserved range inside merged `.text` holding 12-byte AArch64
/// range-extension veneers (`adrp x16; add x16; br x16`) for
/// `CALL26`/`JUMP26` relocations whose target lies outside +/-128 MiB.
#[derive(Debug, Clone)]
pub struct Aarch64BranchIsland {
    /// Byte offset of the island's start in merged `.text`.
    pub start: usize,
    /// Next free byte offset within `[start, end)`.
    pub cursor: usize,
    /// Exclusive byte end of the reserved island in merged `.text`.
    pub end: usize,
    /// Deduplication map: `(target_text_offset, anchor)` -> veneer offset.
    pub veneers: BTreeMap<(i64, i64), usize>,
}

/// Enable AArch64 branch islands once merged input `.text` exceeds 96 MiB
/// (well before the +/-128 MiB `b`/`bl` displacement limit).
const AARCH64_BRANCH_ISLAND_THRESHOLD: usize = 96 * 1024 * 1024;
/// Maximum input `.text` span between consecutive AArch64 branch islands.
const AARCH64_BRANCH_ISLAND_INTERVAL: usize = 64 * 1024 * 1024;
/// Size in bytes of one AArch64 veneer (`adrp x16; add x16; br x16`).
const AARCH64_VENEER_SIZE: usize = 12;
const AARCH64_BRANCH26_MIN: i64 = -(1i64 << 27);
const AARCH64_BRANCH26_MAX: i64 = (1i64 << 27) - 4;
const AARCH64_NOP_BYTES: [u8; 4] = 0xd503_201fu32.to_le_bytes();
const AARCH64_ADRP_X16_BYTES: [u8; 4] = 0x9000_0010u32.to_le_bytes();
const AARCH64_ADD_X16_BYTES: [u8; 4] = 0x9100_0210u32.to_le_bytes();
const AARCH64_BR_X16_BYTES: [u8; 4] = 0xd61f_0200u32.to_le_bytes();

fn aarch64_branch26_in_range(patch_offset: usize, target: i64) -> bool {
    let disp = target - patch_offset as i64;
    (AARCH64_BRANCH26_MIN..=AARCH64_BRANCH26_MAX).contains(&disp)
}

fn aarch64_branch26_count(obj: &NativeObject) -> usize {
    obj.text_relocs
        .iter()
        .filter(|r| matches!(r.rtype, R_AARCH64_CALL26 | R_AARCH64_JUMP26))
        .count()
}

/// Allocate or reuse a 12-byte AArch64 range-extension veneer (`adrp x16;
/// add x16; br x16`) inside a branch island within +/-128 MiB of
/// `patch_offset`, parking its page/lo12 relocs for the image writer.
#[allow(clippy::too_many_arguments)]
fn allocate_aarch64_veneer(
    text: &mut [u8],
    islands: &mut [Aarch64BranchIsland],
    pending: &mut Vec<PendingImportReloc>,
    patch_offset: usize,
    target: i64,
    anchor: i64,
    sym_name: Option<alloc::boxed::Box<str>>,
) -> Option<usize> {
    let key = (target, anchor);
    for island in islands.iter() {
        if let Some(&veneer) = island.veneers.get(&key)
            && aarch64_branch26_in_range(patch_offset, veneer as i64)
        {
            return Some(veneer);
        }
    }
    let best_idx = islands
        .iter()
        .enumerate()
        .filter(|(_, island)| {
            island.cursor + AARCH64_VENEER_SIZE <= island.end
                && aarch64_branch26_in_range(patch_offset, island.cursor as i64)
        })
        .min_by_key(|(_, island)| island.cursor.abs_diff(patch_offset))
        .map(|(i, _)| i)?;
    let island = &mut islands[best_idx];
    let v = island.cursor;
    island.cursor += AARCH64_VENEER_SIZE;
    text[v..v + 4].copy_from_slice(&AARCH64_ADRP_X16_BYTES);
    text[v + 4..v + 8].copy_from_slice(&AARCH64_ADD_X16_BYTES);
    text[v + 8..v + 12].copy_from_slice(&AARCH64_BR_X16_BYTES);
    pending.push(PendingImportReloc {
        text_offset: v as u64,
        import_index: usize::MAX,
        rtype: R_AARCH64_ADR_PREL_PG_HI21,
        addend: target,
        anchor,
        target_section: NativeSymSection::Text,
        slot_load: false,
        sym_name: sym_name.clone(),
    });
    pending.push(PendingImportReloc {
        text_offset: (v + 4) as u64,
        import_index: usize::MAX,
        rtype: R_AARCH64_ADD_ABS_LO12_NC,
        addend: target,
        anchor,
        target_section: NativeSymSection::Text,
        slot_load: false,
        sym_name,
    });
    island.veneers.insert(key, v);
    Some(v)
}

/// Result of merging N [`NativeObject`]s. Carries enough state
/// for a final-image writer to lay out `.text` / `.data` at the
/// target's expected virtual addresses, materialize the PLT
/// pool against [`Self::imports`], and emit the dynamic
/// symbol table.
#[derive(Debug, Clone)]
pub struct MergedNative {
    /// Concatenated `.text` bytes. Intra-unit relocs (to
    /// defined symbols in another unit, or to `.text` / `.data`
    /// section symbols within the same unit) have been
    /// applied in place. Call-site relocs targeting external
    /// imports stay at their raw placeholder value -- they're
    /// recorded in [`Self::pending_imports`].
    pub text: Vec<u8>,
    /// Base alignment the merged `.text` requires: the largest input
    /// section alignment, at least 16. The image writers place the
    /// text stream at a multiple of this.
    pub text_align: usize,
    /// Reserved AArch64 branch islands in [`Self::text`] for out-of-range
    /// `CALL26`/`JUMP26` relocations (non-empty only for >96 MiB `.text`).
    pub branch_islands: Vec<Aarch64BranchIsland>,
    /// Concatenated file-backed data bytes, read-only payload first:
    /// `[.rodata of every unit][relro of every unit][.data of every
    /// unit]`. One offset space, so every parked reference and every
    /// data relocation speaks the same kind of offset.
    pub data: Vec<u8>,
    /// Length of the read-only prefix of [`Self::data`]. The image
    /// writers place `data[..data_ro_len]` in a section the loader
    /// maps without write permission and `data[data_relro_len..]`
    /// plus the `.bss` tail in the writable one.
    pub data_ro_len: usize,
    /// End of the relro region: `data[data_ro_len..data_relro_len]`
    /// holds read-only content with loader-written slots. The ELF
    /// writer covers it (with `.dynamic` and `.got`) by a
    /// `PT_GNU_RELRO` header; writers without such a mechanism fold
    /// it into the writable stream. Always within
    /// `data_ro_len..=data.len()`.
    pub data_relro_len: usize,
    /// Base alignment the merged `.data` requires: the largest input
    /// section alignment, at least 8. The image writers place the
    /// data stream at a multiple of this.
    pub data_align: usize,
    /// Sum of every unit's `.bss` size. The final-image writer
    /// emits a single `.bss` of this size; no file bytes.
    pub bss_size: usize,
    /// Defined symbols in the merged image (every unit's
    /// `STB_GLOBAL`-non-`UNDEF` entries, deduped on name).
    /// Maps the symbol's name to its absolute byte offset
    /// within the merged section's range.
    pub defined: BTreeMap<String, MergedSymbol>,
    /// The global thread-locals the link defines, at their template offsets.
    pub tls_defined: BTreeMap<String, MergedSymbol>,
    /// Imports the units reach for that weren't defined by any
    /// unit. Each appears once even if multiple units / call
    /// sites reach for it. The final-image writer turns each
    /// into a PLT trampoline + dynsym entry.
    pub imports: Vec<String>,
    /// Per call-site reloc against an import. Carries the byte
    /// offset within [`Self::text`] of the placeholder to
    /// patch, the index into [`Self::imports`], and the reloc
    /// kind. The writer applies these against the trampoline
    /// pool it appends to `.text`.
    pub pending_imports: Vec<PendingImportReloc>,
    /// Pointer-to-global initializer slots (`R_X86_64_64` /
    /// `R_AARCH64_ABS64`). Each entry is `(slot_data_offset,
    /// target_data_offset)`: the 8-byte slot at
    /// `slot_data_offset` within [`Self::data`] needs to hold
    /// `data_vaddr + target_data_offset` once the final-image
    /// writer commits a layout.
    pub data_abs_relocs: Vec<DataAbsReloc>,
    /// Slots naming `__ImageBase` in [`Self::data`] and [`Self::tls_data`].
    pub(crate) image_base_slots: Vec<crate::c5::codegen::ImageBaseSlot>,
    pub(crate) tls_image_base_slots: Vec<crate::c5::codegen::ImageBaseSlot>,
    /// PC-relative 4-byte slots in [`Self::data`] targeting `.text`
    /// (switch dispatch tables from folded `.rodata`); see
    /// [`DataPcRel`].
    pub data_pcrel_relocs: Vec<DataPcRel>,
    /// Text relocations the merge applied in place, kept so a writer
    /// under `--emit-relocs` can re-emit each as a `.rela.text` entry
    /// against the `.text` section symbol.
    pub applied_text_relocs: Vec<AppliedTextReloc>,
    /// Data-initializer slots that hold the address of an imported
    /// symbol, resolved by the PLT pass as [`DataImportSlots`] says.
    pub data_import_refs: Vec<DataImportBind>,
    /// The same for `_Thread_local` template slots.
    pub tls_data_import_refs: Vec<DataImportBind>,
    /// 4-byte image-relative fields in [`Self::data`] naming an imported
    /// function, such as a `.xdata` record's language handler: the PLT
    /// pass points each at the import's stub inside the image.
    pub data_import_rva_refs: Vec<DataImportBind>,
    /// Architecture of the merged image. Every unit must agree;
    /// the link errors out if they don't.
    pub machine: NativeMachine,
    /// Dylib load paths the final-image writer drops into
    /// DT_NEEDED / LC_LOAD_DYLIB / IMAGE_IMPORT_DESCRIPTOR.
    /// Sourced from every input unit's
    /// [`NativeObject::dylibs`] (the `#pragma dylib` paths the
    /// .o writer recorded) and from each `-l` shared library's
    /// SONAME, deduped on full path with insertion order preserved
    /// across units. Holds only the libraries an import binds through.
    pub dylibs: Vec<String>,
    /// The entry of [`Self::dylibs`] that is the executable a bundle
    /// loads into, always the last.
    pub main_executable: Option<u32>,
    /// Per-import dylib routing: maps an import name (as it
    /// appears in [`Self::imports`]) to its index in [`Self::dylibs`].
    /// Populated from each unit's `NT_BADC_BINDING_MAP` note with
    /// the per-unit `dylib_index` remapped to the merged
    /// `dylibs` order; entries from later units that name the
    /// same import are ignored (first writer wins).
    pub import_dylib_map: BTreeMap<String, u32>,
    /// For an import the library ships under a symbol other than the
    /// referenced name, that symbol -- what the final-image writer
    /// imports. Filled when a reference the inputs left undefined
    /// resolves against a shared library whose description states the
    /// spelling, as the target's C library does.
    pub import_symbols: BTreeMap<String, String>,
    /// The ordinal a PE import names instead of a symbol.
    pub import_ordinals: BTreeMap<String, u16>,
    /// A PE name import's hint, where the import library states one.
    pub import_hints: BTreeMap<String, u16>,
    /// The symbol version an import binds, for a library the link read.
    /// `Some(None)` records a library that was read and versions nothing;
    /// an absent entry means no input supplied that library, and the
    /// final-image writer takes the target's manifest instead.
    pub import_versions: BTreeMap<String, Option<String>>,
    /// Import names that resolve through the runtime's flat namespace
    /// rather than a specific dylib: unresolved `STB_GLOBAL` references
    /// admitted under `allow_undefined` (a shared library) that no
    /// library on the link supplies. The per-format writer emits each
    /// as a flat-lookup Mach-O bind / unversioned ELF `.dynsym` entry
    /// the host supplies at `dlopen`; a name in [`Self::import_dylib_map`]
    /// is never here.
    pub flat_imports: alloc::collections::BTreeSet<String>,
    /// Import names every reference to which is weak. A Mach-O image binds
    /// each with the weak-import flag, so dyld sets it to 0 when no image
    /// defines it at load time; one strong reference makes the import
    /// strong, ld64's default `-weak_reference_mismatches non-weak`.
    pub weak_imports: alloc::collections::BTreeSet<String>,
    /// Source-declared export names, unioned across input objects
    /// from each unit's `NT_BADC_EXPORTS` note. The final-image
    /// writer promotes each to the export table when emitting a
    /// shared library (resolving the name through [`Self::defined`]).
    pub exports: Vec<String>,
    /// `/EXPORT:name=target` directives across units, first-seen by name.
    pub export_aliases: Vec<super::object::ExportAlias>,
    /// The names a linked shared library defines or references, which an
    /// ELF executable defining one exports so the library binds to it.
    pub shared_names: BTreeSet<String>,
    /// See [`crate::c5::codegen::Build::tls_got`].
    pub(crate) tls_got: Vec<crate::c5::codegen::TlsGotEntry>,
    pub(crate) tls_got_fields: Vec<crate::c5::codegen::TlsGotField>,
    pub(crate) static_tls: bool,
    /// Win64 `_tls_index` fixup offsets, rebased into the merged
    /// `.text`. The PE writer patches each with the `_tls_index` slot
    /// address. Empty on non-Windows links and Windows links without
    /// `_Thread_local` access.
    pub tls_index_fixups: Vec<usize>,
    /// Mach-O TLV descriptor offsets, concatenated across units. The
    /// Mach-O writer materializes one `__thread_vars` descriptor per
    /// entry. Empty on non-macOS links.
    pub macho_tlv_descriptors: Vec<u64>,
    /// Mach-O TLV fixups, rebased into the merged `.text` and
    /// [`Self::macho_tlv_descriptors`].
    pub(crate) macho_tlv_fixups: Vec<crate::c5::codegen::MachoTlvFixup>,
    /// Data-import copy relocations from `#pragma binding(data ...)`,
    /// each `(local_name, host_symbol)`, deduplicated across units. The
    /// final-image writer binds each local data symbol it defines to the
    /// host's data object with an `R_*_COPY` relocation.
    pub copy_relocs: Vec<(String, String)>,
    /// Indices into [`Self::imports`] an input symbol table typed
    /// `STT_OBJECT`. The writers republish the type on the undefined
    /// dynamic symbol instead of tagging every import a function.
    pub object_imports: alloc::collections::BTreeSet<usize>,
    /// Indices into [`Self::imports`] whose call stub code takes as a value,
    /// not as a branch target; filled by the PLT pass.
    pub stub_address_imports: alloc::collections::BTreeSet<usize>,
    /// The `.text` offsets of the sites that read an import-address slot or
    /// take its address by its name (`__imp_X`, a CONST import's own): the
    /// slot keeps the import's address, which the PE thunk does not replace.
    pub slot_reads: alloc::collections::BTreeSet<u64>,
    /// The link's warnings, for the driver to report.
    pub warnings: Vec<(Code, String)>,
    /// Indices into [`Self::imports`] the image defines; see [`Preemption`].
    pub preemptible_imports: alloc::collections::BTreeSet<usize>,
    /// Indices into [`Self::imports`] of shared-library thread-locals,
    /// read through GOT slots that hold their offsets from the thread
    /// pointer.
    pub tls_imports: alloc::collections::BTreeSet<usize>,
    /// Concatenated standard DWARF byte streams from every
    /// input unit. Each unit's blob starts at
    /// `debug_*_bases[unit_idx]` inside the merged stream; the
    /// per-unit relocs (below) have their `r_offset` rebased to
    /// land inside the merged sections.
    pub debug_info: Vec<u8>,
    pub debug_abbrev: Vec<u8>,
    pub debug_line: Vec<u8>,
    /// The exception: `.debug_str` is `SHF_MERGE | SHF_STRINGS` and is
    /// folded rather than concatenated.
    pub debug_str: Vec<u8>,
    pub debug_info_bases: Vec<usize>,
    pub debug_abbrev_bases: Vec<usize>,
    pub debug_line_bases: Vec<usize>,
    /// DWARF reloc lists (rebased). `sym_idx` is the per-unit
    /// symtab index of the target section symbol; the parallel
    /// `unit_for_*_reloc` records which unit each reloc came
    /// from so the writer can resolve through that unit's
    /// symbol table when applying.
    pub debug_info_relocs: Vec<super::object::NativeReloc>,
    pub debug_line_relocs: Vec<super::object::NativeReloc>,
    pub unit_for_debug_info_reloc: Vec<usize>,
    pub unit_for_debug_line_reloc: Vec<usize>,
    /// Text-targeting DWARF relocs that survived the link pass.
    /// Each entry's `byte_offset` is the placeholder location
    /// inside the matching merged section; the writer adds the
    /// committed text vmaddr to `merged_text_offset` and writes
    /// the result in little-endian over `width` bytes.
    pub debug_info_text_relocs: Vec<DebugTextReloc>,
    /// Data-image-targeting `.debug_info` placeholders: the
    /// `DW_OP_addr` of an object with static storage duration.
    pub debug_info_data_relocs: Vec<DebugDataReloc>,
    /// Every other `.debug_*` section, merged by name, with the
    /// placeholders its writer fills.
    pub debug_other: Vec<MergedDebugSection>,
    pub debug_line_text_relocs: Vec<DebugTextReloc>,
    /// Post-prologue byte offset in [`Self::text`], keyed by the
    /// function's merged entry offset. Sourced from each unit's
    /// `NT_BADC_PROLOGUE_END` note record, rebased by the
    /// per-unit text base. The synth path consults this to
    /// populate `Build::func_prologue_native` so
    /// `dwarf::build_debug_frame` emits
    /// `DW_CFA_advance_loc <prologue_size>` ahead of the
    /// post-prologue CFA rule. Consulted by lookup only, so it is
    /// keyed by hash rather than ordered.
    pub prologue_ends: HashMap<u64, u64>,
    /// The frame path and the early return of a function that returns ahead
    /// of its frame, keyed as [`Self::prologue_ends`] (`NT_BADC_EARLY_RETURN`).
    pub early_returns: HashMap<u64, (u64, u64)>,
    /// Each function's prologue unwind steps, keyed as
    /// [`Self::prologue_ends`] (`NT_BADC_UNWIND`).
    pub(crate) unwind: HashMap<u64, crate::c5::codegen::UnwindSteps>,
    /// `__try` scope-table rows (`NT_BADC_SEH_SCOPE`), merged-text offsets,
    /// a function's rows adjacent.
    pub seh_rows: Vec<super::object::SehRowAt<u32>>,
    /// Defined `STT_FUNC STB_LOCAL` (static) functions as
    /// `(name, merged_text_offset)`, rebased by the per-unit text base.
    /// Kept as a flat list separate from `defined` -- which is
    /// name-keyed and drives global reloc resolution -- so a static
    /// `foo` cannot shadow a global `foo` in another unit and two
    /// units' same-named statics both survive. The synth path adds them
    /// to `Build::func_names` so the static symbol table and DWARF name
    /// the program's own static functions.
    pub local_funcs: Vec<(String, u64)>,
    /// The image's static symbol table, locals first: every symbol a unit
    /// defines, with the attributes its `.symtab` gave it.
    pub(crate) symbols: Vec<crate::c5::codegen::ImageSymbol>,
    /// The initialized `.tdata` template of the merged per-thread block,
    /// [`Self::tls_init_size`] bytes, which [`Self::tls_zero_fill_len`]
    /// bytes of `.tbss` follow in the block and hold no bytes here. The
    /// per-format writers consume these as `Build::tls_data`,
    /// `tls_init_size` and `tls_zero_fill_len` to lay out PT_TLS (ELF), the
    /// TLV section (Mach-O), or the `.tls` directory (PE). Empty when no
    /// input object carries `_Thread_local` storage.
    pub tls_data: Vec<u8>,
    pub tls_init_size: usize,
    pub tls_zero_fill_len: usize,
    /// Alignment of [`Self::tls_data`]: the largest input alignment, at
    /// least 8. Each unit's block starts on its own alignment inside it.
    pub tls_align: usize,
    /// Address-constant initializers inside [`Self::tls_data`]. Same
    /// resolution as [`Self::data_abs_relocs`], with `slot_offset`
    /// indexing the TLS template instead of `data`.
    pub tls_abs_relocs: Vec<DataAbsReloc>,
    /// `.init_array` / `.fini_array` placement in [`Self::data`],
    /// forwarded to the dynamic-ELF writer so it emits DT_INIT_ARRAY /
    /// DT_FINI_ARRAY. The pointer slots already carry R_*_RELATIVE via
    /// [`Self::data_abs_relocs`].
    pub init_fini_arrays: crate::c5::codegen::InitFiniArrays,
    /// Per-input-section placement records for the merged streams.
    pub section_map: SectionMap,
    /// The first input whose `.note.GNU-stack` asks for an executable
    /// stack.
    pub exec_stack_input: Option<String>,
    /// The Mach-O inputs' unwind tables, placed in the merged streams.
    pub compact_unwind: Vec<CompactUnwind>,
    pub eh_frame: Vec<EhFrameBlock>,
    /// The COFF inputs' `.pdata` entries, placed in the merged streams.
    pub(crate) pe_unwind: Vec<crate::c5::codegen::PeUnwindRange>,
    /// Control Flow Guard's targets and slots, under `--guard-cf`.
    pub guard_cf: Option<crate::c5::codegen::GuardCfLink>,
    /// C-identifier-named sections grouped across units, in the order
    /// their bytes sit in the merged streams. A writer able to carry a
    /// variable section list gives each its own output section; the
    /// rest leave the bytes in the family they were grouped into.
    pub named_sections: Vec<crate::c5::codegen::NamedSection>,
    /// The same for code, as offsets in `text`.
    pub named_code_sections: Vec<crate::c5::codegen::NamedSection>,
    /// The inputs' resources, as compiled resource files, for a PE image's
    /// `.rsrc`.
    pub resources: Vec<Vec<u8>>,
    /// The exports an ordinal, `NONAME` or `PRIVATE` shapes, one per name.
    pub export_forms: Vec<super::object::ExportForm>,
}

/// One input section's placement within a merged output stream.
#[derive(Debug, Clone)]
pub struct SectionContribution {
    /// Index into [`SectionMap::sources`]; `None` for linker-materialized
    /// content (init/fini arrays, the PLT pool).
    pub input: Option<usize>,
    /// Input section name as spelled in the object; `COMMON` for a
    /// coalesced C99 6.9.2 tentative definition.
    pub name: String,
    /// Byte offset within the merged stream.
    pub offset: u64,
    pub size: u64,
}

/// Which input object contributed which byte range of each merged
/// stream, in placement order. `data` offsets index the unified data
/// stream ([`MergedNative::data`]; offsets under
/// [`MergedNative::data_ro_len`] are the read-only prefix), `tls`
/// offsets the merged TLS block, the rest the like-named streams.
#[derive(Debug, Clone, Default)]
pub struct SectionMap {
    /// Origin label per input object ([`NativeObject::source`]), in
    /// link order.
    pub sources: Vec<String>,
    pub text: Vec<SectionContribution>,
    pub data: Vec<SectionContribution>,
    pub bss: Vec<SectionContribution>,
    pub tls: Vec<SectionContribution>,
    /// Input sections the object parser dropped, `(input, name, size)`.
    pub discarded: Vec<(usize, String, u64)>,
}

impl SectionMap {
    /// Input, section and section-relative offset for `offset` of the
    /// merged text stream. Lets a diagnostic raised after the merge
    /// name the object a site came from, at the offset `readelf -r`
    /// prints, without carrying the origin per relocation.
    pub(crate) fn locate_text(&self, offset: u64) -> Option<(&str, &str, u64)> {
        // A contribution that covers the offset names it; an empty one
        // sharing that offset is the answer only when no other does.
        let c = self
            .text
            .iter()
            .find(|c| offset >= c.offset && offset < c.offset + c.size)
            .or_else(|| self.text.iter().find(|c| offset == c.offset))?;
        let src = c
            .input
            .and_then(|i| self.sources.get(i))
            .map_or("", |s| s.as_str());
        Some((src, c.name.as_str(), offset - c.offset))
    }
}

/// One text relocation resolved and patched during the merge:
/// `text_offset` is the patched site, `target_text_offset` the
/// resolved `S + A` within the merged text stream. Re-emitted under
/// `--emit-relocs` as `rtype` against the `.text` section symbol with
/// `target_text_offset` as the addend.
#[derive(Debug, Clone, Copy)]
pub struct AppliedTextReloc {
    pub text_offset: u64,
    pub rtype: u32,
    pub target_text_offset: i64,
}

/// Pending `R_*_64` relocation that the final-image writer
/// resolves once it knows the runtime vmaddrs.
#[derive(Debug, Clone, Copy)]
pub struct DataAbsReloc {
    /// Byte offset within `MergedNative::data` of the 8-byte
    /// slot to patch.
    pub slot_offset: u64,
    /// Where the slot points, in the merged image. The writer maps a
    /// [`MergedTarget::Data`] offset through its data-offset-to-vaddr
    /// map and a [`MergedTarget::Text`] offset through `text_vaddr`.
    pub target: MergedTarget,
    /// Start of the object `target` is measured from -- the resolved
    /// symbol without the relocation addend. The data-byte space maps
    /// to non-contiguous runtime regions, so a writer attributes the
    /// region from the anchor and applies `target - anchor` to the
    /// address. Equals `target` for a zero addend.
    pub anchor: MergedTarget,
}

/// Which merged stream a resolved reference lands in, and where.
///
/// The merged image has two offset spaces: `.text`, and the
/// file-backed data plus its zero-fill tail. Both places that resolve
/// a `.rela.text` entry -- against the referencing unit's own symbol
/// and against another unit's definition -- answer the question
/// through [`merged_target`], so neither can drift from the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergedTarget {
    /// Byte offset within `MergedNative::text`.
    Text(i64),
    /// Byte offset within the merged data-byte space:
    /// `[read-only prefix][relro][writable data][zero-fill tail]`.
    Data(i64),
}

/// Resolve `(section, value)` -- a section-relative offset already
/// rebased by its unit's base -- into the merged image, applying the
/// `data.len()` bias that puts a `.bss` offset past the writable data.
///
/// `RoData` and `Data` share the data-byte space by construction (the
/// layout lays the read-only payload down first), so a caller never has to
/// know which side of the boundary a reference fell on.
/// The symbol an unwind table of `obj` names.
fn unwind_symbol(obj: &NativeObject, idx: usize) -> Result<&NativeSymbol, C5Error> {
    obj.symbols.get(idx).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "{}: an unwind table names symbol {idx} past the symbol table",
                obj.source
            ),
        )
    })
}

fn merged_target(
    section: NativeSymSection,
    value: i64,
    addend: i64,
    data_len: usize,
) -> Result<MergedTarget, C5Error> {
    match section {
        NativeSymSection::Text => Ok(MergedTarget::Text(value + addend)),
        NativeSymSection::RoData | NativeSymSection::RelRo | NativeSymSection::Data => {
            Ok(MergedTarget::Data(value + addend))
        }
        NativeSymSection::Bss => Ok(MergedTarget::Data(data_len as i64 + value + addend)),
        // The GOT and the image base are in neither merged stream.
        NativeSymSection::Got
        | NativeSymSection::ImageBase
        | NativeSymSection::Undef
        | NativeSymSection::Abs
        | NativeSymSection::Common
        | NativeSymSection::Tls
        | NativeSymSection::DebugAbbrev
        | NativeSymSection::DebugLine
        | NativeSymSection::DebugStr
        | NativeSymSection::DebugInfo
        | NativeSymSection::DebugOther(_) => Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "reference resolves to {section:?}, which has no merged \
             text or data offset"
            ),
        )),
    }
}

/// Pending pc-relative relocation whose site lives in the merged data
/// stream: a switch dispatch table in folded `.rodata` (`R_*_PC32`
/// class, 4-byte) or an assembler `label - .` record in a folded
/// named section (`R_X86_64_PC64` class, 8-byte). The slot at
/// `slot_offset` receives `(text_vaddr + target_offset) - (data_vaddr
/// + slot_offset)` once the final-image writer commits a layout; no
/// absolute address survives into the image, so a PIE needs no
/// load-time relocation for it.
#[derive(Debug, Clone, Copy)]
pub struct DataPcRel {
    /// Byte offset within `MergedNative::data` of the slot.
    pub slot_offset: u64,
    /// `S + A` of the relocation in the merged image.
    pub target: MergedTarget,
    /// `S` alone. A negative addend can put `target` outside the
    /// merged section, which has no offset-to-address mapping of its
    /// own; the writers map this instead and apply the difference.
    pub anchor: MergedTarget,
    /// Slot width in bytes: 4 or 8.
    pub width: u8,
    /// The slot holds `S + A - ImageBase`, PE's image-relative address.
    pub image_relative: bool,
    /// The slot is an AArch64 branch word: `(S + A - P) >> 2` fills bits
    /// 25:0 and the word's other bits stay (R_AARCH64_JUMP26, CALL26).
    pub branch26: bool,
}

/// What a deferred data slot holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DataSlot {
    /// `S + A - P` at a width of 4 or 8 bytes.
    PcRel(u8),
    /// `S + A - ImageBase`, PE's image-relative address.
    ImageRelative,
    /// An AArch64 branch word's 26-bit field.
    Branch26,
}

/// Where a defined symbol lives in the merged image, and the
/// `.symtab` attributes the defining unit gave it. The image writers
/// republish those attributes in the dynamic symbol table, so they
/// have to survive the merge rather than being re-derived from the
/// section.
#[derive(Debug, Clone, Copy)]
pub struct MergedSymbol {
    pub section: NativeSymSection,
    /// Byte offset within the merged section (so
    /// `merged.text[value..]` is the symbol's body for a Text
    /// symbol, `merged.data[value..]` for a Data symbol).
    pub value: u64,
    pub size: u64,
    /// `STT_NOTYPE` / `STT_OBJECT` / `STT_FUNC`.
    pub kind: u8,
    /// `STV_DEFAULT` (0) or a restricted visibility; see
    /// [`super::object::NativeSymbol::visibility`].
    pub visibility: u8,
    /// `STB_WEAK` definition -- a strong definition of the same name
    /// anywhere in the process overrides it.
    pub weak: bool,
}

/// Call-site / address-of reloc the linker parks for the
/// final-image writer to apply. Three flavors, discriminated
/// by `target_section`:
///
///   * `Undef`: a libc / dylib import. `import_index` selects
///     the `MergedNative::imports` slot. The writer emits a
///     PLT trampoline per import and patches the placeholder
///     to reach it.
///   * `Data` / `Bss`: a data-segment reference whose runtime
///     VA needs `data_vaddr` (or `data_vaddr + data_size` for
///     bss) in hand. `addend` carries the target's byte offset
///     within the merged data; `import_index` is `usize::MAX`.
///   * `Text`: a text-segment reference whose ADRP+ADD pair
///     can't be applied at link time on aarch64 because
///     `text_vaddr & 0xfff` is non-zero and the ADD_ABS_LO12
///     immediate depends on it. `addend` carries the target's
///     byte offset within the merged text; `import_index` is
///     `usize::MAX`.
#[derive(Debug, Clone)]
pub struct PendingImportReloc {
    /// Byte offset within `MergedNative::text` of the
    /// placeholder.
    pub text_offset: u64,
    /// Index into `MergedNative::imports`. `usize::MAX` for
    /// parked data / text refs (`target_section != Undef`).
    pub import_index: usize,
    /// ELF reloc kind (`R_AARCH64_CALL26` etc.).
    pub rtype: u32,
    /// The reloc's signed addend; mostly `-4` for x86_64
    /// `PLT32` and `0` for aarch64 `CALL26`; for parked refs
    /// carries the target's byte offset within the merged
    /// section identified by `target_section`.
    pub addend: i64,
    /// For a parked ref, `S` without the addend: the region a writer takes.
    pub anchor: i64,
    /// Section the target lives in (see the type-level doc).
    pub target_section: NativeSymSection,
    /// The site reads the import's slot to obtain the symbol's address
    /// rather than branching to the symbol. Such a site takes no call
    /// stub -- a stub is code, so reading through it returns
    /// instructions. Per site, not per import: a function's address may
    /// be taken at one site and called at another.
    pub slot_load: bool,
    /// Referenced symbol for a parked section reference a writer may
    /// still decline; `import_index` names no symbol for those.
    /// `None` for an import and for the aarch64 page pair.
    pub sym_name: Option<Box<str>>,
}

/// Where one unit's family blob landed in the merged stream. Blob
/// offsets below `prefix_len` sit at `base`; the named sections above
/// it were moved out to group by name and carry their own offsets.
#[derive(Clone, Default)]
struct BlobMap {
    base: u64,
    prefix_len: u64,
    /// The prefix as `(blob start, blob end, merged start)` runs once the
    /// sections of displaced COMDAT groups are cut out of it; empty while
    /// it is one run at `base`.
    runs: Vec<(u64, u64, u64)>,
    /// The unit's sections grouped by name, in merge order.
    moved: Vec<MovedSection>,
}

/// A section the merge moved out of its unit's blob to group it by name.
#[derive(Clone)]
struct MovedSection {
    offset: u64,
    size: u64,
    merged: u64,
    section: u32,
}

impl BlobMap {
    fn new(base: u64, prefix_len: u64) -> BlobMap {
        BlobMap {
            base,
            prefix_len,
            runs: Vec::new(),
            moved: Vec::new(),
        }
    }

    /// Place the prefix from merged offset `start` without the blob ranges
    /// `gone`, ascending: each run after a cut keeps the residue its blob
    /// offset has modulo `align`, so every section keeps its alignment. The
    /// runs to copy, as `(blob start, blob end, merged start)`.
    fn lay_prefix(&mut self, start: u64, gone: &[(u64, u64)], align: u64) -> Vec<(u64, u64, u64)> {
        self.base = start;
        let (mut from, mut at) = (0, start);
        let mut runs = Vec::new();
        for &(lo, hi) in gone.iter().filter(|&&(lo, _)| lo < self.prefix_len) {
            if lo > from {
                runs.push((from, lo, at));
                at += lo - from;
            }
            from = from.max(hi.min(self.prefix_len));
            at += (from % align + align - (at - start) % align) % align;
        }
        if from < self.prefix_len || runs.is_empty() {
            runs.push((from, self.prefix_len, at));
        }
        if from > 0 {
            self.runs.clone_from(&runs);
        }
        runs
    }

    /// Merged-stream offset of prefix offset `off`, which may end a run.
    fn prefix_at(&self, off: u64) -> u64 {
        let i = self.runs.partition_point(|r| r.0 <= off);
        match i.checked_sub(1).map(|i| self.runs[i]) {
            Some((lo, _, at)) => at + (off - lo),
            None => self.base + off,
        }
    }

    /// Merged-stream offset for a blob offset inside a section; a symbol
    /// resolves through its own section instead.
    fn at(&self, off: u64) -> u64 {
        if off < self.prefix_len {
            return self.prefix_at(off);
        }
        match self
            .moved
            .iter()
            .find(|m| off >= m.offset && off < m.offset + m.size)
        {
            Some(m) => m.merged + (off - m.offset),
            None => self.prefix_at(off),
        }
    }

    /// The contiguous run holding blob offset `off`: its merged-stream
    /// start, its blob start and its length.
    fn run(&self, off: u64) -> (u64, u64, u64) {
        let moved = self
            .moved
            .iter()
            .map(|m| (m.offset, m.offset + m.size, m.merged));
        match (self.runs.iter().copied().chain(moved)).find(|r| off >= r.0 && off < r.1) {
            Some((lo, hi, at)) => (at, lo, hi - lo),
            None => (self.base, 0, self.prefix_len),
        }
    }

    /// Merged-stream offset of section `k`, at blob offset `offset`.
    fn section_at(&self, k: u32, offset: u64) -> u64 {
        match self.moved.iter().find(|m| m.section == k) {
            Some(m) => m.merged,
            None => self.prefix_at(offset),
        }
    }
}

/// Append `blob`'s prefix to `out` as `map` lays it, without the sections
/// of `unit`'s displaced COMDAT groups (System V gABI, "Section Groups";
/// PE/COFF specification 5.5.6).
fn copy_prefix(
    out: &mut Vec<u8>,
    blob: &[u8],
    map: &mut BlobMap,
    gone: &[(u64, u64)],
    align: usize,
) {
    for (lo, hi, at) in map.lay_prefix(out.len() as u64, gone, align as u64) {
        out.resize(at as usize, 0);
        out.extend_from_slice(&blob[lo as usize..hi as usize]);
    }
}

/// Blob length below which this unit's `fam` sections stay in place.
/// The parse sorted the sections grouped by name last, so they form a
/// suffix starting at the lowest such section's offset.
fn named_prefix_len(obj: &NativeObject, fam: SectionFamily, blob_len: u64) -> u64 {
    moved_prefix_len(obj, fam, blob_len, super::object::grouped_by_name)
}

/// Blob length below which this unit's `fam` sections stay in place, the
/// rest being the sections `moves` names, which the parse sorted last.
fn moved_prefix_len(
    obj: &NativeObject,
    fam: SectionFamily,
    blob_len: u64,
    moves: fn(&str) -> bool,
) -> u64 {
    obj.sections
        .iter()
        .filter(|s| s.family == fam && moves(&s.name))
        .map(|s| s.offset)
        .min()
        .unwrap_or(blob_len)
}

/// The prologue and epilogue crti.o and crtn.o put around the `.init` /
/// `.fini` fragments, and the no-op that fills between fragments.
fn init_fini_frame(machine: NativeMachine) -> (&'static [u8], &'static [u8], &'static [u8]) {
    match machine {
        // `sub $8, %rsp` keeps the fragments' calls 16-byte aligned;
        // `add $8, %rsp; ret`.
        NativeMachine::X86_64 => (
            &[0x48, 0x83, 0xec, 0x08],
            &[0x48, 0x83, 0xc4, 0x08, 0xc3],
            &[0x90],
        ),
        // `stp x29, x30, [sp, #-16]!; mov x29, sp`; `ldp x29, x30, [sp], #16; ret`.
        NativeMachine::Aarch64 => (
            &[0xfd, 0x7b, 0xbf, 0xa9, 0xfd, 0x03, 0x00, 0x91],
            &[0xfd, 0x7b, 0xc1, 0xa8, 0xc0, 0x03, 0x5f, 0xd6],
            &crate::c5::asm::A64_NOP,
        ),
    }
}

/// Every unit's `fam` sections grouped by name. Name order, then link
/// order within a name, so the merge is a function of its inputs.
/// The widest alignment the merged `.bss` answers to: each unit's `.bss`
/// family, each named zero-fill section, and each common symbol, whose
/// `st_value` is its alignment.
fn bss_alignment(objs: &[NativeObject]) -> usize {
    let units = objs
        .iter()
        .map(|o| crate::c5::layout::bss_image_align(o.bss_align));
    let named = (objs.iter().flat_map(|o| &o.sections))
        .filter(|s| s.family == SectionFamily::Bss && super::object::grouped_by_name(&s.name))
        .map(|s| s.align.max(1) as usize);
    let commons = objs
        .iter()
        .flat_map(|o| &o.symbols)
        .filter(|s| matches!(s.section, NativeSymSection::Common))
        .map(|s| s.value.max(1) as usize);
    units
        .chain(named)
        .chain(commons)
        .max()
        .unwrap_or(crate::c5::layout::BSS_ALIGN_MIN)
}

/// The alignment a PE image's named code section, and the code behind them,
/// start on in the text stream: a multiple of the section alignment the
/// writer derives from the same inputs, so each section's RVA is one and the
/// text keeps one offset space.
fn pe_code_section_align(objs: &[NativeObject]) -> u64 {
    let widest = (objs.iter())
        .flat_map(|o| &o.sections)
        .map(|s| s.align)
        .chain(objs.iter().map(|o| o.text_align as u64))
        .chain([bss_alignment(objs) as u64])
        .fold(crate::c5::object::pe::SECTION_ALIGNMENT as u64, u64::max);
    widest.next_power_of_two()
}

/// One grouped name's merged extent. `start` / `end` are offsets in
/// the merged data stream, or in the zero-fill region when `bss`.
struct NamedExtent {
    name: String,
    sec: NativeSymSection,
    start: u64,
    end: u64,
    align: u64,
    bss: bool,
    write: bool,
}

/// Record one contribution's extent, widening the entry an earlier
/// contribution to the same name opened.
fn note_extent(extents: &mut Vec<NamedExtent>, e: NamedExtent) {
    match extents.iter_mut().find(|x| x.name == e.name) {
        Some(x) => {
            x.start = x.start.min(e.start);
            x.end = x.end.max(e.end);
            x.align = x.align.max(e.align);
        }
        None => extents.push(e),
    }
}

/// The strictest alignment among each name's contributions, which a group
/// starts on so a section of its own keeps every contribution's residue.
fn named_group_aligns<'o>(
    order: &[(usize, &'o super::object::InputSection)],
    groups: &'o SectionGroups,
) -> BTreeMap<&'o str, u64> {
    let mut widest: BTreeMap<&'o str, u64> = BTreeMap::new();
    for (_, s) in order {
        let w = widest.entry(groups.output(&s.name)).or_insert(1);
        *w = (*w).max(s.align.max(1));
    }
    widest
}

/// Append the grouped named sections of `fam` to the merged stream `data`,
/// recording each one's new offset in its unit's map. A PE image's named
/// code section starts on a section boundary.
/// The blob maps a grouping pass records moved sections in: a group placed
/// in a wider data family than some of its contributions keeps each in its
/// own family's map.
enum FamilyMaps<'m> {
    One(&'m mut [BlobMap]),
    Data {
        ro: &'m mut [BlobMap],
        relro: &'m mut [BlobMap],
        rw: &'m mut [BlobMap],
    },
}

impl FamilyMaps<'_> {
    fn of(&mut self, fam: SectionFamily) -> &mut [BlobMap] {
        match self {
            FamilyMaps::One(m) => m,
            FamilyMaps::Data { ro, relro, rw } => match fam {
                SectionFamily::RoData => ro,
                SectionFamily::RelRo => relro,
                _ => rw,
            },
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn group_named_bytes(
    data: &mut Vec<u8>,
    objs: &[NativeObject],
    fam: SectionFamily,
    blob: impl Fn(&NativeObject, SectionFamily) -> &Vec<u8>,
    mut maps: FamilyMaps<'_>,
    extents: &mut Vec<NamedExtent>,
    groups: &SectionGroups,
    comdats: &super::comdat::CoffSelection,
) {
    let open_align = match groups.pe() && fam == SectionFamily::Text {
        true => pe_code_section_align(objs),
        false => 1,
    };
    let sec = match fam {
        SectionFamily::Text => NativeSymSection::Text,
        _ => NativeSymSection::Data,
    };
    let order = groups.order(objs, fam);
    let any = !order.is_empty();
    let write = matches!(fam, SectionFamily::RelRo | SectionFamily::Data);
    let widest = named_group_aligns(&order, groups);
    let mut prev: Option<&str> = None;
    // The unwind table's previous contribution, `(start, end)` in `data`.
    let mut last_eh: Option<(usize, usize)> = None;
    for (i, s) in order {
        let out = groups.output(&s.name);
        // A writer that gives each name a section of its own places
        // them apart, so an offset at one group's end must not name the
        // next group's first byte.
        if let Some(p) = prev.filter(|&p| p != out) {
            close_named_group(data, p, extents);
            data.push(0);
        }
        let opens = prev != Some(out);
        // A group folded into a standard section opens that section only
        // behind a section of its own.
        let open_align = match groups.folded(out) && !prev.is_some_and(|p| !groups.folded(p)) {
            true => 1,
            false => open_align,
        };
        prev = Some(out);
        let unpadded = data.len();
        let align = if opens {
            widest[out].max(open_align)
        } else {
            s.align.max(1)
        };
        align_up(data, align as usize);
        let pad = data.len() - unpadded;
        if s.name == EH_FRAME
            && let Some((start, end)) = last_eh
        {
            crate::c5::object::eh_frame::absorb_padding(data, start, end, pad);
        }
        let at = data.len() as u64;
        let src = blob(&objs[i], s.family);
        data.extend_from_slice(&src[s.offset as usize..(s.offset + s.size) as usize]);
        if s.name == EH_FRAME {
            last_eh = Some((at as usize, data.len()));
            let gone: Vec<usize> = (displaced_fdes(&objs[i], i, s, comdats).iter())
                .map(|&(start, _)| (start - s.offset) as usize)
                .collect();
            if !gone.is_empty() {
                crate::c5::object::eh_frame::blank_entries(&mut data[at as usize..], &gone);
            }
        }
        maps.of(s.family)[i]
            .moved
            .push(moved_section(&objs[i], s, at));
        note_extent(
            extents,
            NamedExtent {
                name: out.to_string(),
                sec,
                start: at,
                end: at + s.size,
                align: s.align.max(1),
                bss: false,
                write,
            },
        );
    }
    if let Some(p) = prev {
        close_named_group(data, p, extents);
    }
    // An offset equal to a region's end names the next region's first
    // byte, so the last group keeps a byte of slack behind it.
    if any {
        data.push(0);
    }
}

fn moved_section(obj: &NativeObject, s: &super::object::InputSection, merged: u64) -> MovedSection {
    let k = (obj.sections.iter()).position(|x| core::ptr::eq(x, s));
    MovedSection {
        offset: s.offset,
        size: s.size,
        merged,
        section: k.expect("a grouped section is one of its unit's") as u32,
    }
}

/// End the group `name`: the unwind table takes the zero-length entry that
/// terminates it, which a crt object supplies to other links.
/// The FDEs of `obj`'s unwind-table section `s` whose initial location
/// names a function the unit defines in a displaced COMDAT group's text,
/// as ascending `(start, end)` offsets in the section's family blob. A
/// discarded group's code takes its unwind entry along (System V gABI,
/// "Section Groups").
fn displaced_fdes(
    obj: &NativeObject,
    unit: usize,
    s: &super::object::InputSection,
    comdats: &super::comdat::CoffSelection,
) -> Vec<(u64, u64)> {
    let (blob, relocs) = match s.family {
        SectionFamily::RelRo => (&obj.relro, &obj.relro_relocs),
        SectionFamily::Data => (&obj.data, &obj.data_relocs),
        _ => return Vec::new(),
    };
    let gone = comdats.displaced(unit, SectionFamily::Text);
    let bytes = blob.get(s.offset as usize..(s.offset + s.size) as usize);
    let Some(Ok(entries)) = bytes
        .filter(|_| !gone.is_empty())
        .map(crate::c5::object::eh_frame::entries)
    else {
        return Vec::new();
    };
    let names_gone = |field: u64| {
        let r = relocs.iter().find(|r| r.offset == field);
        let sym = r.and_then(|r| obj.symbols.get(r.sym_idx));
        sym.is_some_and(|sym| {
            sym.section == NativeSymSection::Text && super::comdat::in_spans(&gone, sym.value)
        })
    };
    (entries.iter())
        .filter(|e| e.cie.is_some() && names_gone(s.offset + e.off as u64 + 8))
        .map(|e| (s.offset + e.off as u64, s.offset + (e.off + e.len) as u64))
        .collect()
}

fn close_named_group(data: &mut Vec<u8>, name: &str, extents: &mut [NamedExtent]) {
    if name != EH_FRAME {
        return;
    }
    data.extend_from_slice(&[0; 4]);
    if let Some(e) = extents.iter_mut().find(|e| e.name == name) {
        e.end = data.len() as u64;
    }
}

/// The zero-fill counterpart: bss carries sizes, not bytes.
fn group_named_zerofill(
    bss_size: &mut usize,
    objs: &[NativeObject],
    maps: &mut [BlobMap],
    extents: &mut Vec<NamedExtent>,
    groups: &SectionGroups,
) {
    let order = groups.order(objs, SectionFamily::Bss);
    let any = !order.is_empty();
    let widest = named_group_aligns(&order, groups);
    let mut prev: Option<&str> = None;
    for (i, s) in order {
        let out = groups.output(&s.name);
        if prev.is_some_and(|p| p != out) {
            *bss_size += 1;
        }
        let opens = prev != Some(out);
        prev = Some(out);
        let align = if opens { widest[out] } else { s.align.max(1) };
        *bss_size = align_usize(*bss_size, align as usize);
        let at = *bss_size as u64;
        *bss_size += s.size as usize;
        maps[i].moved.push(moved_section(&objs[i], s, at));
        note_extent(
            extents,
            NamedExtent {
                name: out.to_string(),
                sec: NativeSymSection::Bss,
                start: at,
                end: at + s.size,
                align: s.align.max(1),
                bss: true,
                write: true,
            },
        );
    }
    if any {
        *bss_size += 1;
    }
}

/// Whether a reference to `name` needs no archive member: the link defines
/// the init/fini array bounds, a named section's `__start_` / `__stop_`,
/// the GOT base, a PE image's base and TLS index slot and the thread-local
/// module base once layout is known, and an executable's thread-local
/// transitions remove the `__tls_get_addr` calls. Archive selection runs
/// before layout.
pub fn link_resolves_symbol(name: &str) -> bool {
    matches!(
        name,
        "__init_array_start" | "__init_array_end" | "__fini_array_start" | "__fini_array_end"
    ) || name == GOT_BASE_SYMBOL
        || name == IMAGE_BASE_SYMBOL
        || name == TLS_INDEX
        || name == TLS_MODULE_BASE
        || name == TLS_GET_ADDR
        || name.starts_with("__start_")
        || name.starts_with("__stop_")
        || name.starts_with("section$start$")
        || name.starts_with("section$end$")
}

/// The PE image's TLS support the link supplies itself: the index slot and
/// the directory. A runtime library's object defining them (the MSVC
/// runtime's `tlssup.obj`) supplies the same, so it is not pulled for them.
pub fn pe_link_supplies_tls_support(name: &str) -> bool {
    name == TLS_INDEX || name == TLS_DIRECTORY
}

/// Merge `objs` into a single [`MergedNative`]. Per-unit
/// section bases stack in the order the caller supplies; a
/// future linker can pick a different layout (sorted by
/// alignment, debug sections last, etc.) without changing
/// callers because every cross-section reference in the
/// merged output is recorded against a section base.
pub fn link_native_objects(objs: &[NativeObject]) -> Result<MergedNative, C5Error> {
    link_native_objects_with_options(objs, false)
}

/// Link with explicit options. `allow_undefined` lets an unresolved
/// `STB_GLOBAL` reference become a runtime import resolved at load
/// time (flat-namespace Mach-O bind / undefined ELF `.dynsym` entry)
/// rather than a link error -- the convention for a shared library
/// whose external references the host executable supplies through a
/// `dlopen` global scope.
pub fn link_native_objects_with_options(
    objs: &[NativeObject],
    allow_undefined: bool,
) -> Result<MergedNative, C5Error> {
    link_native_objects_with_shared_libs(objs, allow_undefined, &[])
}

/// What [`Link::merge_dylibs`] resolves: the libraries the image
/// names, each import's library, and the symbol an import carries
/// where it differs from the referenced name.
struct MergedDylibs {
    dylibs: Vec<String>,
    main_executable: Option<u32>,
    import_dylib_map: BTreeMap<String, u32>,
    import_symbols: BTreeMap<String, String>,
    import_ordinals: BTreeMap<String, u16>,
    import_hints: BTreeMap<String, u16>,
    import_versions: BTreeMap<String, Option<String>>,
}

/// Link, resolving otherwise-undefined references against the exports
/// of the given shared libraries (the `-l<name>` inputs). A reference
/// a library exports becomes a runtime import; every referenced
/// library is recorded as a `DT_NEEDED` dependency, so the dynamic
/// loader binds the import at load time. This is how a system linker
/// resolves undefined references against a `.so` on the `-l` path.
pub fn link_native_objects_with_shared_libs<'a>(
    objs: &'a [NativeObject],
    allow_undefined: bool,
    shared_libs: &'a [SharedLibrary],
) -> Result<MergedNative, C5Error> {
    let opts = LinkOptions {
        allow_undefined,
        ..Default::default()
    };
    link_native_objects_with(objs, shared_libs, &opts)
}

/// What a reference to an import binds against.
pub(crate) enum Supplier {
    /// The DLL a unit's `#pragma binding` routes it to.
    Routing,
    /// The library at this index.
    Library(usize),
}

/// A PE import names its DLL: an import library or DLL the link read that
/// exports `name` supplies it ahead of a binding. Otherwise a routed name
/// keeps its routing and
/// an unrouted one binds against the first library exporting it, as a
/// system linker resolves it; `usable` admits a library by index.
pub(crate) fn supplier(
    name: &str,
    routed: bool,
    pe_image: bool,
    libs: &[SharedLibrary],
    usable: impl Fn(usize) -> bool,
) -> Option<Supplier> {
    let exports = |l: &SharedLibrary| l.exports.contains(name) || l.data_exports.contains(name);
    let supplied = |l: &SharedLibrary| pe_image && l.from_image && exports(l);
    if routed && !libs.iter().any(supplied) {
        return Some(Supplier::Routing);
    }
    (libs.iter().enumerate())
        .find(|&(i, l)| usable(i) && exports(l) && (!routed || supplied(l)))
        .map(|(i, _)| Supplier::Library(i))
}

/// Which of an ELF shared library's exported default-visibility definitions
/// its own references reach through `.dynsym`, so that one the loader finds
/// first preempts them (System V gABI, symbol visibility): `All` by default,
/// `Objects` under `-Bsymbolic-functions`, `None` under `-Bsymbolic`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Preemption {
    #[default]
    None,
    Objects,
    All,
}

#[derive(Debug, Clone, Default)]
pub struct LinkOptions {
    /// An unresolved reference is a load-time import the loader's global
    /// scope resolves, where the format has one: ELF and Mach-O. A PE
    /// import names the DLL exporting it, so a PE link reports the
    /// reference undefined.
    pub allow_undefined: bool,
    /// The image is a shared library.
    pub shared: bool,
    pub preemption: Preemption,
    pub export_all: bool,
    pub export_data: bool,
    /// The image's container: Mach-O and PE have no copy relocation, a
    /// PE link defines `__ImageBase`, and `.init` / `.fini` are ELF's.
    pub format: BinaryFormat,
    /// The DLLs a PE image loads on the first call of an import from them.
    pub delay_load: Vec<String>,
    /// `--guard-cf`: collect a PE image's valid indirect-call targets.
    pub guard_cf: bool,
}

/// [`link_native_objects_with_shared_libs`] under `opts`.
pub fn link_native_objects_with<'a>(
    objs: &'a [NativeObject],
    shared_libs: &'a [SharedLibrary],
    opts: &LinkOptions,
) -> Result<MergedNative, C5Error> {
    check_mismatch_keys(objs)?;
    let delayed = match opts.delay_load.is_empty() {
        true => None,
        false if opts.format != BinaryFormat::Pe => {
            let text = "`--delayload` names a DLL, which only a PE image loads";
            return Err(link_err(Code::LINK, MODULE, text));
        }
        false => Some(super::delay_load::delay_imports(
            objs,
            shared_libs,
            &opts.delay_load,
        )?),
    };
    let with_delayed: Option<Vec<NativeObject>> = (delayed.as_ref())
        .and_then(|d| d.object.clone())
        .map(|o| objs.iter().cloned().chain([o]).collect());
    let objs = with_delayed.as_deref().unwrap_or(objs);
    let consts = (shared_libs.iter())
        .flat_map(|l| l.slot_exports.iter().map(String::as_str))
        .collect();
    let slot_reads = super::import_slots::bind_slot_reads(objs, &consts)?;
    let objs = slot_reads.as_ref().map_or(objs, |s| &s.objs[..]);
    let routes = (opts.format == BinaryFormat::Pe)
        .then(|| super::import_routes::split_routes(objs))
        .flatten();
    let objs = routes.as_deref().unwrap_or(objs);
    let mut link = Link::new(objs, opts, shared_libs)?;
    link.lay_out_tls()?;
    link.lay_out_sections();
    if let Some(s) = &slot_reads {
        let at = |&(unit, offset): &(usize, u64)| link.text_map[unit].at(offset);
        link.slot_reads = s.sites.iter().map(at).collect();
        link.warnings.extend(s.warnings.iter().cloned());
    }
    if let Some(d) = delayed {
        link.warnings.extend(d.warnings);
    }
    link.lay_out_init_fini_arrays()?;
    link.collect_definitions()?;
    link.resolve_named_init_entries()?;
    link.collect_prologue_anchors();
    link.collect_local_functions();
    link.coalesce_commons();
    link.allocate_copies()?;
    link.define_link_symbols();
    if link.pe_image {
        link.require_pe_exports_defined();
    }
    link.collect_import_facts();
    link.define_mach_o_host_names();
    link.collect_preemptible();
    link.allocate_got_slots();
    link.place_unwind_tables()?;
    link.place_pe_unwind()?;
    if link.guard_cf.is_some() {
        link.collect_guard_targets()?;
    }
    let resolved = (link.resolve_text_relocs())
        .and_then(|()| link.resolve_tls_fixups())
        .and_then(|()| link.resolve_data_relocs());
    if let Some(err) = link.undefined_error(resolved.err()) {
        return Err(err);
    }
    link.finish()
}

/// `/FAILIFMISMATCH`: a key two inputs give different values stops the link,
/// naming both, as link.exe's LNK2038 does.
fn check_mismatch_keys(objs: &[NativeObject]) -> Result<(), C5Error> {
    let mut seen: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    for o in objs {
        for (key, value) in &o.mismatch_keys {
            let (first, from) = *seen.entry(key).or_insert((value, &o.source));
            if first != value {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!(
                        "`/FAILIFMISMATCH` key `{key}` is `{first}` in {from} and `{value}` in {}",
                        o.source
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Shared-library data objects an object reads directly: through a
/// relocation that holds the object's address or reaches it PC-relative,
/// not through a GOT entry. The object's code then addresses a copy in
/// the image. badc's code reaches such an object through the GOT, and its
/// note routes the aarch64 address pair it lowers to there; every other
/// field asks for a copy, from any object, as a slot in data does. Names an
/// object defines are not candidates.
pub fn copy_candidates(objs: &[NativeObject], shared_libs: &[SharedLibrary]) -> BTreeSet<String> {
    let direct = |machine: NativeMachine, rtype: u32| match machine {
        NativeMachine::X86_64 => {
            rtype == R_X86_64_PC32
                || x86_64_abs_field(rtype).is_some()
                || x86_64_pcrel_data_field(rtype).is_some()
        }
        NativeMachine::Aarch64 => {
            matches!(
                rtype,
                R_AARCH64_ADR_PREL_PG_HI21
                    | R_AARCH64_ADD_ABS_LO12_NC
                    | R_AARCH64_ADR_PREL_LO21
                    | R_AARCH64_LD_PREL_LO19
            ) || aarch64_ldst_lo12_scale(rtype).is_some()
                || aarch64_abs_field(rtype).is_some()
                || aarch64_movw_field(rtype).is_some()
                || aarch64_pcrel_data_field(rtype).is_some()
        }
    };
    let defined: BTreeSet<&str> = objs
        .iter()
        .flat_map(|o| &o.symbols)
        .filter(|s| s.binding != 0 && s.section != NativeSymSection::Undef)
        .map(|s| s.name.as_str())
        .collect();
    let mut wanted = BTreeSet::new();
    for obj in objs {
        let routed = |name: &str| {
            obj.extern_data_names.iter().any(|n| n == name)
                || obj.copy_relocs.iter().any(|(local, _)| local == name)
        };
        let address_pair = |r: &NativeReloc| {
            obj.machine == NativeMachine::Aarch64
                && r.addend == 0
                && matches!(
                    r.rtype,
                    R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
                )
        };
        let code = obj.text_relocs.iter().filter(|r| {
            direct(obj.machine, r.rtype)
                && obj
                    .symbols
                    .get(r.sym_idx)
                    .is_some_and(|s| !(address_pair(r) && routed(&s.name)))
        });
        for reloc in code.chain(&obj.data_relocs).chain(&obj.relro_relocs) {
            let Some(sym) = obj.symbols.get(reloc.sym_idx) else {
                continue;
            };
            if sym.section != NativeSymSection::Undef
                || sym.name.is_empty()
                || defined.contains(sym.name.as_str())
                || !shared_libs
                    .iter()
                    .any(|l| l.data_exports.contains(&sym.name))
            {
                continue;
            }
            wanted.insert(sym.name.clone());
        }
    }
    wanted
}

/// The offsets of an object's relocations opening a `__tls_get_addr`
/// sequence whose call is in place, and of those calls.
#[derive(Default)]
struct ResolverCalls {
    opening: BTreeSet<u64>,
    calls: BTreeSet<u64>,
}

/// Where a thread-local reference resolves.
enum TlsBinding<'a> {
    /// The executable's own block, at this offset from the thread pointer.
    Static(i64),
    /// A shared library's block, which the loader places.
    Library(&'a SharedLibrary),
}

/// The arrays the link lays out of constructor table entries.
#[derive(Clone, Copy, Debug)]
enum InitArray {
    Init,
    Fini,
    TlsCallbacks,
}

/// The state one native link accumulates. Each pass is a method;
/// [`link_native_objects_with_shared_libs`] states their order.
///
/// Symbol resolution runs over borrowed names in hash tables: a large
/// link resolves hundreds of thousands of references against tens of
/// thousands of definitions, and an ordered string-keyed map pays a
/// chain of comparisons per lookup. `MergedNative::defined` is
/// rebuilt as an ordered map at the end -- the image writers iterate
/// it, and their output order is part of the produced image.
struct Link<'a> {
    objs: &'a [NativeObject],
    machine: NativeMachine,
    allow_undefined: bool,
    /// A weak reference no input defines resolves to 0 in an ELF or PE
    /// image; ld64 resolves it only through a dylib that
    /// exports it, else it is undefined (a Mach-O image).
    weak_undefined_is_zero: bool,
    preemption: Preemption,
    export_all: bool,
    export_data: bool,
    no_copy_relocs: bool,
    pe_image: bool,
    /// The output section each grouped input section joins.
    groups: SectionGroups,
    /// A Mach-O image: a binding's host symbol carries the C underscore.
    mach_o: bool,
    /// The image runs `.init` / `.fini` code: an ELF one.
    init_fini: bool,
    /// COFF COMDAT groups' sections, and those selection displaced.
    comdats: super::comdat::CoffSelection,
    preemptible: hashbrown::HashSet<&'a str>,
    shared_libs: &'a [SharedLibrary],
    /// Union of every shared library's exports: an undefined global
    /// reference whose name appears here is a load-time import, not a
    /// link error.
    shlib_exports: hashbrown::HashSet<&'a str>,
    /// The data-object subset. A reference to one resolves to the
    /// object's address through the GOT (a data import), never to a
    /// PLT stub -- a stub is code, so reading the object through it
    /// returns instructions.
    shlib_data_exports: hashbrown::HashSet<&'a str>,

    /// Where each unit's thread-local block lies in the merged one.
    tls_places: Vec<TlsPlace>,
    tls_data: Vec<u8>,
    tls_init_size: usize,
    tls_zero_fill_len: usize,
    tls_align: usize,
    /// Each defined `_Thread_local` at its unit base plus its offset
    /// within that unit's block.
    tls_symbol_offsets: HashMap<&'a str, u64>,
    tls_defined: BTreeMap<String, MergedSymbol>,

    text: Vec<u8>,
    /// Where each unit's text landed; its `.init` / `.fini` fragments
    /// were moved out to form one function each.
    text_map: Vec<BlobMap>,
    text_align: usize,
    branch_islands: Vec<Aarch64BranchIsland>,
    /// The file-backed data of every unit as one offset space: every
    /// unit's read-only payload first, then every unit's relro payload,
    /// then every unit's writable payload, then the zero-fill tail.
    /// `data_ro_len` / `data_relro_len` mark the boundaries: the image
    /// writers map the prefix read-only from the file and cover the
    /// relro region with `PT_GNU_RELRO`.
    data: Vec<u8>,
    data_align: usize,
    data_ro_len: usize,
    data_relro_len: usize,
    bss_size: usize,
    /// Where each unit's family blob landed; sections whose name is a
    /// C identifier were moved out to group by name across units.
    ro_map: Vec<BlobMap>,
    relro_map: Vec<BlobMap>,
    rw_map: Vec<BlobMap>,
    bss_map: Vec<BlobMap>,
    /// One `__start_` / `__stop_` pair per grouped name.
    start_stop_bounds: Vec<(String, NativeSymSection, u64)>,
    named_sections: Vec<crate::c5::codegen::NamedSection>,
    named_code_sections: Vec<crate::c5::codegen::NamedSection>,
    section_map: SectionMap,
    /// The merged text offsets of the init and fini array slots.
    init_entries: Vec<u64>,
    fini_entries: Vec<u64>,
    /// The PE TLS callbacks in call order, and the data offset of their
    /// null-terminated array.
    tls_callbacks: Vec<u64>,
    /// The entries naming another unit's function, by array and index,
    /// which take its address once the definitions are collected.
    named_init_entries: Vec<(InitArray, usize, &'a str)>,
    tls_callback_array: Option<u64>,
    /// The data offset of the `_tls_used` directory a unit names.
    tls_directory_slot: Option<u64>,
    /// The merged text offset of the `.init` and `.fini` functions.
    init_code: Option<u64>,
    fini_code: Option<u64>,
    /// `[start, end)` of each pointer array in the data stream.
    init_array: (u64, u64),
    fini_array: (u64, u64),

    defined: HashMap<Cow<'a, str>, MergedSymbol>,
    /// `SHN_ABS` definitions: a link-time constant, not a position in
    /// any merged section, so no `MergedSymbol` and no image base.
    absolute_defined: HashMap<&'a str, i64>,
    /// Function entry -> post-prologue offset, in merged text.
    prologue_ends: HashMap<u64, u64>,
    /// Function entry -> (frame path, early return), in merged text.
    early_returns: HashMap<u64, (u64, u64)>,
    /// Function entry -> prologue unwind steps, in merged text.
    unwind: HashMap<u64, crate::c5::codegen::UnwindSteps>,
    seh_rows: Vec<super::object::SehRowAt<u32>>,
    /// `STT_FUNC` `STB_LOCAL` text symbols; a flat list, so two units'
    /// same-named statics both survive.
    local_funcs: Vec<(String, u64)>,

    imports: Vec<String>,
    import_idx_for_name: HashMap<&'a str, usize>,
    /// Names admitted as flat-namespace imports (a shared library's
    /// references the host supplies at `dlopen`, or a `-l` export).
    flat_imports: BTreeSet<String>,
    /// Local names bound to a host data symbol via `#pragma
    /// binding(data ...)`; their references reach the merged table as
    /// UNDEF and route through the GOT.
    data_binding_locals: hashbrown::HashSet<&'a str>,
    /// Names any unit references as data through an undefined symbol;
    /// the symbol table types every undefined reference STT_NOTYPE.
    extern_data_names: hashbrown::HashSet<&'a str>,
    /// Names with dylib routing from any unit's binding map.
    routed_import_names: hashbrown::HashSet<&'a str>,
    /// Mach-O host names a definition's C name satisfies; resolution
    /// reads them, and the image's symbols leave them out.
    host_aliases: hashbrown::HashSet<&'a str>,
    /// `(name, host symbol)` of each shared-library data object the
    /// link gave a copy in `.bss`.
    copies: Vec<(String, String)>,
    /// `.data` slot of each x86-64 GOT reference `allocate_got_slots`
    /// gave one, keyed by `(unit, relocation offset)`.
    got_slot_sites: BTreeMap<(usize, u64), u64>,
    /// The slot of each GOT-relative data field, keyed by the field's
    /// merged data offset.
    got_data_sites: BTreeMap<u64, u64>,
    /// `(unit, symbol and addend, slot)` of each such slot, resolved as a
    /// pointer initializer.
    got_slot_relocs: Vec<(usize, SymRef, u64)>,
    /// The slot of each unwind table personality routine the link defines.
    unwind_slots: BTreeMap<(usize, SymRef), u64>,
    compact_unwind: Vec<CompactUnwind>,
    eh_frame: Vec<EhFrameBlock>,
    pe_unwind: Vec<crate::c5::codegen::PeUnwindRange>,
    guard_cf: Option<crate::c5::codegen::GuardCfLink>,
    /// Import indices the note channel names as data references, and
    /// those some site branches to; a branch makes the import code.
    object_imports: BTreeSet<usize>,
    branch_imports: BTreeSet<usize>,
    /// Import indices of shared-library thread-locals.
    tls_imports: BTreeSet<usize>,
    /// See [`MergedNative::slot_reads`].
    slot_reads: BTreeSet<u64>,
    warnings: Vec<(Code, String)>,
    /// Names referenced and defined nowhere: (first-reference order, site).
    undefined: BTreeMap<String, (usize, String)>,
    shared: bool,
    tls_got: Vec<crate::c5::codegen::TlsGotEntry>,
    tls_got_fields: Vec<crate::c5::codegen::TlsGotField>,
    static_tls: bool,

    pending_imports: Vec<PendingImportReloc>,
    applied_text_relocs: Vec<AppliedTextReloc>,
    data_abs_relocs: Vec<DataAbsReloc>,
    image_base_slots: Vec<crate::c5::codegen::ImageBaseSlot>,
    tls_image_base_slots: Vec<crate::c5::codegen::ImageBaseSlot>,
    data_pcrel_relocs: Vec<DataPcRel>,
    /// Data slots that name an import; see [`MergedNative::data_import_refs`].
    data_import_refs: Vec<DataImportBind>,
    tls_data_import_refs: Vec<DataImportBind>,
    data_import_rva_refs: Vec<DataImportBind>,
    /// `.rela.tdata` slots, resolved like `.rela.data` ones.
    tls_abs_relocs: Vec<DataAbsReloc>,
}

impl<'a> Link<'a> {
    fn new(
        objs: &'a [NativeObject],
        opts: &LinkOptions,
        shared_libs: &'a [SharedLibrary],
    ) -> Result<Link<'a>, C5Error> {
        if objs.is_empty() {
            return Err(internal_err(
                MODULE,
                "link_native_objects: no input objects",
            ));
        }
        let machine = objs[0].machine;
        for (i, obj) in objs.iter().enumerate().skip(1) {
            if obj.machine != machine {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!(
                        "object {i}'s machine {:?} differs from object 0's {:?}",
                        obj.machine, machine,
                    ),
                ));
            }
        }
        Ok(Link {
            objs,
            machine,
            allow_undefined: opts.allow_undefined && opts.format != BinaryFormat::Pe,
            weak_undefined_is_zero: opts.format != BinaryFormat::MachO,
            preemption: opts.preemption,
            export_all: opts.export_all,
            export_data: opts.export_data,
            no_copy_relocs: opts.format != BinaryFormat::Elf,
            pe_image: opts.format == BinaryFormat::Pe,
            groups: SectionGroups::new(objs, opts.format == BinaryFormat::Pe)?,
            mach_o: opts.format == BinaryFormat::MachO,
            init_fini: opts.format == BinaryFormat::Elf,
            comdats: super::comdat::select_coff(objs)?,
            preemptible: hashbrown::HashSet::new(),
            shared_libs,
            shlib_exports: shared_libs
                .iter()
                .flat_map(|l| l.exports.iter().map(String::as_str))
                .collect(),
            shlib_data_exports: shared_libs
                .iter()
                .flat_map(|l| l.data_exports.iter().map(String::as_str))
                .collect(),
            tls_places: Vec::new(),
            tls_data: Vec::new(),
            tls_init_size: 0,
            tls_zero_fill_len: 0,
            tls_align: crate::c5::layout::TLS_ALIGN_MIN,
            tls_symbol_offsets: HashMap::new(),
            tls_defined: BTreeMap::new(),
            text: Vec::new(),
            text_map: Vec::with_capacity(objs.len()),
            text_align: 16,
            branch_islands: Vec::new(),
            data: Vec::new(),
            data_align: crate::c5::layout::DATA_ALIGN_MIN,
            data_ro_len: 0,
            data_relro_len: 0,
            bss_size: 0,
            ro_map: Vec::with_capacity(objs.len()),
            relro_map: Vec::with_capacity(objs.len()),
            rw_map: Vec::with_capacity(objs.len()),
            bss_map: Vec::with_capacity(objs.len()),
            start_stop_bounds: Vec::new(),
            named_sections: Vec::new(),
            named_code_sections: Vec::new(),
            section_map: SectionMap::default(),
            init_entries: Vec::new(),
            fini_entries: Vec::new(),
            tls_callbacks: Vec::new(),
            named_init_entries: Vec::new(),
            tls_callback_array: None,
            tls_directory_slot: None,
            init_code: None,
            fini_code: None,
            init_array: (0, 0),
            fini_array: (0, 0),
            defined: HashMap::new(),
            absolute_defined: HashMap::new(),
            prologue_ends: HashMap::new(),
            early_returns: HashMap::new(),
            unwind: HashMap::new(),
            seh_rows: Vec::new(),
            local_funcs: Vec::new(),
            imports: Vec::new(),
            import_idx_for_name: HashMap::new(),
            flat_imports: BTreeSet::new(),
            data_binding_locals: hashbrown::HashSet::new(),
            extern_data_names: hashbrown::HashSet::new(),
            routed_import_names: hashbrown::HashSet::new(),
            host_aliases: hashbrown::HashSet::new(),
            copies: Vec::new(),
            got_slot_sites: BTreeMap::new(),
            got_data_sites: BTreeMap::new(),
            got_slot_relocs: Vec::new(),
            unwind_slots: BTreeMap::new(),
            compact_unwind: Vec::new(),
            eh_frame: Vec::new(),
            pe_unwind: Vec::new(),
            guard_cf: opts.guard_cf.then(Default::default),
            object_imports: BTreeSet::new(),
            branch_imports: BTreeSet::new(),
            tls_imports: BTreeSet::new(),
            slot_reads: BTreeSet::new(),
            warnings: Vec::new(),
            undefined: BTreeMap::new(),
            shared: opts.shared,
            tls_got: Vec::new(),
            tls_got_fields: Vec::new(),
            static_tls: false,
            pending_imports: Vec::new(),
            applied_text_relocs: Vec::new(),
            data_abs_relocs: Vec::new(),
            image_base_slots: Vec::new(),
            tls_image_base_slots: Vec::new(),
            data_pcrel_relocs: Vec::new(),
            data_import_refs: Vec::new(),
            tls_data_import_refs: Vec::new(),
            data_import_rva_refs: Vec::new(),
            tls_abs_relocs: Vec::new(),
        })
    }

    /// Merged offset of a symbol `unit` defines in one of the streams,
    /// or `None` for a symbol no stream holds.
    fn unit_symbol_offset(
        &self,
        unit: usize,
        section: NativeSymSection,
        value: u64,
    ) -> Option<u64> {
        Some(match section {
            NativeSymSection::Text => self.text_map[unit].at(value),
            NativeSymSection::RoData => self.ro_map[unit].at(value),
            NativeSymSection::RelRo => self.relro_map[unit].at(value),
            NativeSymSection::Data => self.rw_map[unit].at(value),
            NativeSymSection::Bss => self.bss_map[unit].at(value),
            _ => return None,
        })
    }

    /// The merged offset of `sym`, placed through its own section, so a
    /// label at a section's end or in an empty one names that section.
    fn symbol_offset(&self, unit: usize, sym: &NativeSymbol) -> Option<u64> {
        let own = sym.input_section.and_then(|k| {
            let s = self.objs[unit].sections.get(k as usize)?;
            let map = match s.family {
                SectionFamily::Text => &self.text_map[unit],
                SectionFamily::RoData => &self.ro_map[unit],
                SectionFamily::RelRo => &self.relro_map[unit],
                SectionFamily::Data => &self.rw_map[unit],
                SectionFamily::Bss => &self.bss_map[unit],
                _ => return None,
            };
            Some(map.section_at(k, s.offset) + sym.value.saturating_sub(s.offset))
        });
        own.or_else(|| self.unit_symbol_offset(unit, sym.section, sym.value))
    }

    /// Whether a label at the end of an unmoved `fam` section lies at `end`,
    /// where a region the writers place apart begins: the consumers placing
    /// an offset alone, the symbol table among them, need a byte there.
    fn label_ends_run(&self, fam: SectionFamily, end: u64) -> bool {
        (self.objs.iter().enumerate()).any(|(i, o)| {
            o.symbols.iter().any(|sym| {
                sym.input_section
                    .and_then(|k| o.sections.get(k as usize))
                    .is_some_and(|s| {
                        s.family == fam
                            && !super::object::grouped_by_name(&s.name)
                            && sym.value == s.offset + s.size
                            && self.symbol_offset(i, sym) == Some(end)
                    })
            })
        })
    }

    /// The static symbol table's rows, locals first: each unit's `STT_FILE`
    /// entry ahead of its local definitions, then the global and weak
    /// definitions the link kept. A hidden or internal one turns local, as
    /// the ELF gABI has the link editor do.
    fn image_symbols(&self) -> Vec<crate::c5::codegen::ImageSymbol> {
        use crate::c5::codegen::{ImageSymbol, SymbolPlace};
        let row = |name: &str, place, size, binding: u8, kind: u8, visibility: u8| ImageSymbol {
            name: name.to_string(),
            place,
            size,
            info: (binding << 4) | kind,
            other: visibility,
        };
        let mut locals = Vec::new();
        let mut globals = Vec::new();
        let mut kept_outside = hashbrown::HashSet::new();
        for (i, obj) in self.objs.iter().enumerate() {
            let mut file = None;
            for sym in obj
                .symbols
                .iter()
                .filter(|s| s.binding == 0 && !s.name.is_empty())
            {
                if sym.kind == STT_FILE {
                    file = Some(row(&sym.name, SymbolPlace::Abs(0), 0, 0, STT_FILE, 0));
                } else if sym.kind != STT_SECTION
                    && let Some(place) = self.unit_place(i, sym)
                {
                    locals.extend(file.take());
                    let r = row(&sym.name, place, sym.size, 0, sym.kind, sym.visibility);
                    locals.push(r);
                }
            }
            // A thread-local or absolute definition resolves outside
            // `defined`; the one its table kept is the unit's own.
            for sym in obj
                .symbols
                .iter()
                .filter(|s| s.binding != 0 && !s.name.is_empty())
            {
                let kept = match sym.section {
                    NativeSymSection::Tls => {
                        self.tls_symbol_offsets.get(sym.name.as_str())
                            == Some(&self.unit_tls_offset(i, sym.value))
                    }
                    NativeSymSection::Abs => {
                        sym.kind != STT_FILE
                            && self.absolute_defined.get(sym.name.as_str())
                                == Some(&(sym.value as i64))
                    }
                    _ => false,
                };
                if kept
                    && kept_outside.insert(sym.name.as_str())
                    && let Some(place) = self.unit_place(i, sym)
                {
                    let r = row(
                        &sym.name,
                        place,
                        sym.size,
                        sym.binding,
                        sym.kind,
                        sym.visibility,
                    );
                    globals.push(r);
                }
            }
        }
        let unique: hashbrown::HashSet<&str> = (self.objs.iter())
            .flat_map(|o| o.unique.iter().map(String::as_str))
            .collect();
        for (name, sym) in &self.defined {
            if self.host_aliases.contains(name.as_ref()) {
                continue;
            }
            let place = match sym.section {
                NativeSymSection::Text => SymbolPlace::Text(sym.value),
                NativeSymSection::Data => SymbolPlace::Data(sym.value),
                NativeSymSection::Bss => SymbolPlace::Bss(sym.value),
                _ => continue,
            };
            let binding = match () {
                _ if unique.contains(name.as_ref()) => STB_GNU_UNIQUE,
                _ if sym.weak => 2,
                _ => 1,
            };
            globals.push(row(
                name,
                place,
                sym.size,
                binding,
                sym.kind,
                sym.visibility,
            ));
        }
        globals.sort_by(|a, b| a.name.cmp(&b.name));
        let (hidden, globals): (Vec<_>, Vec<_>) = globals
            .into_iter()
            .partition(|g| matches!(g.other & 3, STV_INTERNAL | STV_HIDDEN));
        locals.extend(hidden.into_iter().map(|g| ImageSymbol {
            info: g.info & 0xf,
            ..g
        }));
        locals.extend(globals);
        locals
    }

    /// Where unit `unit`'s definition at `value` in `section` lies in the
    /// image, `None` outside it (a DWARF section, a common symbol).
    fn unit_place(
        &self,
        unit: usize,
        sym: &NativeSymbol,
    ) -> Option<crate::c5::codegen::SymbolPlace> {
        use crate::c5::codegen::SymbolPlace;
        let value = sym.value;
        let at = || self.symbol_offset(unit, sym);
        Some(match sym.section {
            NativeSymSection::Text => SymbolPlace::Text(at()?),
            NativeSymSection::RoData | NativeSymSection::RelRo | NativeSymSection::Data => {
                SymbolPlace::Data(at()?)
            }
            NativeSymSection::Bss => SymbolPlace::Bss(at()?),
            NativeSymSection::Tls => SymbolPlace::Tls(self.unit_tls_offset(unit, value)),
            NativeSymSection::Abs => SymbolPlace::Abs(value),
            _ => return None,
        })
    }

    /// `_Thread_local` storage. The Mach-O TLV model resolves each
    /// access by a `__thread_vars` descriptor whose per-thread offset
    /// the linker fills, so multiple units' TLS blocks concatenate
    /// freely: each unit contributes [init bytes ++ zero-fill] to one
    /// merged block at its own alignment, and a descriptor's offset is
    /// rebased by the unit's base (a unit-local access) or set from the
    /// merged TLS symbol table (a cross-unit `extern _Thread_local`).
    /// The ELF and Windows/aarch64 paths achieve the same through
    /// `NT_BADC_ELF_TPOFF` fixups resolved in `resolve_tls_fixups`, so a
    /// multi-unit link rebases each access against the merged layout.
    /// The merged block's alignment is the largest unit alignment.
    fn lay_out_tls(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        let uses_tlv = objs.iter().any(|o| {
            !o.macho_tlv_descriptors.is_empty()
                || !o.macho_tlv_fixups.is_empty()
                || !o.macho_tlv_descriptor_syms.is_empty()
        });
        let elf_tpoff_resolved =
            matches!(self.machine, NativeMachine::X86_64 | NativeMachine::Aarch64);
        let tls_objs: Vec<&NativeObject> = objs
            .iter()
            .filter(|o| !o.tls_data.is_empty() || o.tls_bss_size > 0)
            .collect();
        if !uses_tlv && !elf_tpoff_resolved && tls_objs.len() > 1 {
            return Err(link_err(
                Code::LINK,
                MODULE,
                "link_native_objects: more than one input object carries \
                 `_Thread_local` storage -- merging multiple TLS blocks needs \
                 per-unit TPOFF relocations against the merged layout, which \
                 aren't wired yet (TODO). Combine the `_Thread_local` \
                 definitions into a single translation unit.",
            ));
        }
        // Every unit's `.tdata` ahead of every unit's `.tbss`, as the ELF
        // linkers lay the block out, so the zero fill stays out of the
        // file image. A unit's zero fill keeps its offset modulo the unit's
        // alignment, and a single unit's block its layout.
        let place = |cursor: usize, residue: usize, align: usize| {
            cursor + (residue % align + align - cursor % align) % align
        };
        self.tls_places = alloc::vec![TlsPlace::default(); objs.len()];
        for (i, obj) in objs.iter().enumerate() {
            self.tls_align = self.tls_align.max(obj.tls_align);
            if obj.tls_data.is_empty() {
                continue;
            }
            let align = obj.tls_align.max(1);
            let base = place(self.tls_data.len(), 0, align);
            self.tls_data.resize(base, 0);
            let mut tdata = BlobMap::new(0, obj.tls_data.len() as u64);
            let gone = self.comdats.displaced(i, SectionFamily::Tdata);
            copy_prefix(&mut self.tls_data, &obj.tls_data, &mut tdata, &gone, align);
            self.tls_places[i] = TlsPlace {
                tdata,
                init_len: obj.tls_data.len(),
                tbss: BlobMap::new(self.tls_data.len() as u64, 0),
            };
        }
        self.tls_init_size = self.tls_data.len();
        // The zero fill is placed past the template and holds no bytes. A
        // block is addressed by a signed 32-bit offset from the thread
        // pointer (TPOFF32 on x86-64, the widest form any target has).
        let mut end = self.tls_init_size;
        for (i, obj) in objs.iter().enumerate() {
            if obj.tls_bss_size == 0 {
                continue;
            }
            let p = &mut self.tls_places[i];
            p.init_len = obj.tls_data.len();
            let align = obj.tls_align.max(1);
            let start = place(end, p.init_len, align) as u64;
            // The zero fill's sections lie past the template in the unit's
            // offsets.
            let gone: Vec<(u64, u64)> = (self.comdats.displaced(i, SectionFamily::Tbss))
                .iter()
                .map(|&(lo, hi)| (lo - p.init_len as u64, hi - p.init_len as u64))
                .collect();
            p.tbss = BlobMap::new(0, obj.tls_bss_size as u64);
            let last = p.tbss.lay_prefix(start, &gone, align as u64).pop();
            end = (last.map(|(lo, hi, at)| at + hi - lo))
                .and_then(|end| usize::try_from(end).ok())
                .filter(|&end| end <= i32::MAX as usize)
                .ok_or_else(|| {
                    link_err(
                        Code::LIMIT,
                        MODULE,
                        &format!(
                            "{}: {} bytes of zero-initialized thread-local storage take \
                             the thread's block past 2 GiB",
                            obj.source, obj.tls_bss_size
                        ),
                    )
                })?;
        }
        self.tls_zero_fill_len = end - self.tls_init_size;
        // A global definition resolves by name. Every object states its
        // own in its symbol table, where a strong definition outranks a
        // weak one; one listed only in the badc note counts as strong.
        for strong in [true, false] {
            for (i, obj) in objs.iter().enumerate() {
                let global = |s: &NativeSymbol| {
                    s.section == NativeSymSection::Tls && !s.name.is_empty() && s.binding != 0
                };
                let table = (obj.symbols.iter())
                    .filter(|s| global(s) && s.binding == if strong { 1 } else { 2 })
                    .map(|s| (s.name.as_str(), s.value, s.size, s.visibility));
                let note_only = (obj.tls_symbols.iter())
                    .filter(|(n, _, _)| {
                        strong && !obj.symbols.iter().any(|s| global(s) && s.name == *n)
                    })
                    .map(|(n, off, size)| (n.as_str(), *off, *size, STV_DEFAULT));
                for (name, value, size, visibility) in table.chain(note_only) {
                    let at = self.unit_tls_offset(i, value);
                    match self.tls_symbol_offsets.entry(name) {
                        hashbrown::hash_map::Entry::Vacant(v) => {
                            v.insert(at);
                            self.tls_defined.insert(
                                name.to_string(),
                                MergedSymbol {
                                    section: NativeSymSection::Tls,
                                    value: at,
                                    size,
                                    kind: STT_TLS,
                                    visibility,
                                    weak: !strong,
                                },
                            );
                        }
                        hashbrown::hash_map::Entry::Occupied(_) if strong => {
                            return Err(link_err(
                                Code::DUPLICATE_SYMBOL,
                                MODULE,
                                &format!("multiple definition of `{name}`"),
                            ));
                        }
                        hashbrown::hash_map::Entry::Occupied(_) => {}
                    }
                }
            }
        }
        Ok(())
    }

    /// The merged thread-local offset of unit `unit`'s offset `off`.
    fn unit_tls_offset(&self, unit: usize, off: u64) -> u64 {
        let p = &self.tls_places[unit];
        match off.checked_sub(p.init_len as u64) {
            None => p.tdata.prefix_at(off),
            Some(past) => p.tbss.prefix_at(past),
        }
    }

    /// Offset from the thread pointer of `offset` into the merged TLS
    /// block, under the ELF TLS ABI: variant II on x86_64 places the
    /// block, rounded up to its alignment, just below the thread
    /// pointer; variant I on aarch64 places it past the 16-byte TCB,
    /// rounded up the same way.
    fn tp_offset(&self, offset: u64) -> i64 {
        match self.machine {
            NativeMachine::X86_64 => {
                let block = self.tls_data.len() + self.tls_zero_fill_len;
                offset as i64 - align_usize(block, self.tls_align) as i64
            }
            NativeMachine::Aarch64 => (offset + align_usize(16, self.tls_align) as u64) as i64,
        }
    }

    /// A thread-local relocation no note fixup covers. A local-exec form
    /// takes `TPREL(S + A)` ([`Self::tp_offset`]); an executable rewrites the
    /// other models' sequences to it ([`tls_relax`]) where it defines the
    /// variable. A shared library's thread-local sits where the loader places
    /// that library's block, so an initial-exec reference to it reads a GOT
    /// slot the loader fills, and a general-dynamic or descriptor sequence is
    /// rewritten to that reference. A shared library
    /// needs the loader's dynamic TLS relocations, which this link does not
    /// make.
    fn apply_tls_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
        resolver: &ResolverCalls,
    ) -> Result<(), C5Error> {
        if self.shared && !self.teb_tls(unit) {
            return self.apply_shared_tls_reloc(unit, sym, reloc, patch_offset, site);
        }
        let machine = self.machine;
        let local_exec = match machine {
            NativeMachine::X86_64 => x86_64_tpoff_field(reloc.rtype).is_some(),
            NativeMachine::Aarch64 => aarch64_tprel_field(reloc.rtype).is_some(),
        };
        if !local_exec && (self.allow_undefined || !tls_relax::transitions(machine, reloc.rtype)) {
            return Err(site.unsupported());
        }
        let to = match self.tls_binding(unit, sym)? {
            TlsBinding::Static(tpoff) => Model::LocalExec(tpoff + reloc.addend),
            TlsBinding::Library(_) if tls_relax::is_initial_exec(machine, reloc.rtype) => {
                self.import_thread_local(sym, patch_offset, reloc.rtype, reloc.addend);
                return Ok(());
            }
            TlsBinding::Library(lib)
                if local_exec || tls_relax::is_local_dynamic(machine, reloc.rtype) =>
            {
                return Err(site.library_thread_local(
                    &lib.soname,
                    "a local-exec or local-dynamic access reaches only the executable's own \
                     thread-locals",
                ));
            }
            TlsBinding::Library(_) => Model::InitialExec,
        };
        // An offset into the block reads from the thread pointer once the
        // module-base sequence before it is rewritten.
        let block_offset = match machine {
            NativeMachine::X86_64 => tls_relax::x86_64_dtpoff_field(reloc.rtype).is_some(),
            NativeMachine::Aarch64 => aarch64_dtprel_field(reloc.rtype).is_some(),
        };
        if let Model::LocalExec(value) = to
            && (local_exec || block_offset)
        {
            return apply_tprel_reloc(&mut self.text, patch_offset, value, site);
        }
        if tls_relax::calls_resolver(machine, reloc.rtype)
            && !resolver.opening.contains(&reloc.offset)
        {
            return Err(site.tls_sequence(
                to.name(),
                "followed by a relocated call to `__tls_get_addr`",
            ));
        }
        // The rewrite reads and writes the unit's own bytes only.
        let (base, origin, len) = self.text_map[unit].run(reloc.offset);
        let base = base as usize;
        let text = &mut self.text[base..base + len as usize];
        let at = (reloc.offset - origin) as usize;
        let field = match (machine, to) {
            (NativeMachine::X86_64, Model::LocalExec(value)) => {
                let value = value + tls_relax::x86_64_addend_bias(reloc.rtype);
                let imm = i32::try_from(value).map_err(|_| site.truncated(value))?;
                tls_relax::x86_64_rewrite(text, at, reloc.rtype, Model::LocalExec(imm))
            }
            (NativeMachine::X86_64, Model::InitialExec) => {
                tls_relax::x86_64_rewrite(text, at, reloc.rtype, Model::InitialExec)
            }
            (NativeMachine::Aarch64, Model::LocalExec(value)) => {
                let imm = u32::try_from(value).map_err(|_| site.truncated(value))?;
                tls_relax::aarch64_rewrite(text, at, reloc.rtype, Model::LocalExec(imm))
            }
            (NativeMachine::Aarch64, Model::InitialExec) => {
                tls_relax::aarch64_rewrite(text, at, reloc.rtype, Model::InitialExec)
            }
        }
        .map_err(|expected| site.tls_sequence(to.name(), expected))?;
        if let Some((field, rtype)) = field {
            // A RIP-relative field ends its instruction.
            let addend = if machine == NativeMachine::X86_64 {
                -4
            } else {
                0
            };
            self.import_thread_local(sym, base + field, rtype, addend);
        }
        Ok(())
    }

    /// A shared library's thread-local access keeps its dynamic model: the
    /// loader places the library's block, so each model
    /// reads a GOT entry the TLS dynamic relocations fill, and only an
    /// offset into the module's block is known at link time.
    fn apply_shared_tls_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        use crate::c5::codegen::{TlsGotForm as F, TlsGotKind as K};
        let x86 = self.machine == NativeMachine::X86_64;
        let use_of = match (self.machine, reloc.rtype) {
            (NativeMachine::X86_64, R_X86_64_TLSDESC_CALL)
            | (NativeMachine::Aarch64, R_AARCH64_TLSDESC_CALL) => return Ok(()),
            (NativeMachine::X86_64, R_X86_64_GOTPC32_TLSDESC) => Some((K::Descriptor, F::Pc32)),
            (NativeMachine::X86_64, R_X86_64_TLSGD) => Some((K::ModuleOffset, F::Pc32)),
            (NativeMachine::X86_64, R_X86_64_TLSLD) => Some((K::Module, F::Pc32)),
            (NativeMachine::X86_64, R_X86_64_GOTTPOFF) => Some((K::TpOffset, F::Pc32)),
            (NativeMachine::Aarch64, R_AARCH64_TLSDESC_ADR_PAGE21) => {
                Some((K::Descriptor, F::A64Page))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSDESC_LD64_LO12) => {
                Some((K::Descriptor, F::A64Lo12))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSDESC_ADD_LO12) => {
                Some((K::Descriptor, F::A64Lo12))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21) => {
                Some((K::TpOffset, F::A64Page))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC) => {
                Some((K::TpOffset, F::A64Lo12))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSGD_ADR_PAGE21) => {
                Some((K::ModuleOffset, F::A64Page))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSGD_ADD_LO12_NC) => {
                Some((K::ModuleOffset, F::A64Lo12))
            }
            _ => None,
        };
        let Some((kind, form)) = use_of else {
            // An offset into the module's block.
            let dtp_field = match self.machine {
                NativeMachine::X86_64 => tls_relax::x86_64_dtpoff_field(reloc.rtype).is_some(),
                NativeMachine::Aarch64 => aarch64_dtprel_field(reloc.rtype).is_some(),
            };
            if !dtp_field {
                return Err(site.tls_in_shared_object());
            }
            let crate::c5::codegen::TlsGotTarget::Local(off) = self.shared_tls_target(unit, sym)?
            else {
                return Err(site.tls_in_shared_object());
            };
            return apply_tprel_reloc(
                &mut self.text,
                patch_offset,
                off as i64 + reloc.addend,
                site,
            );
        };
        // An AArch64 relocation's addend offsets the variable; an x86-64
        // one is the RIP bias of its field.
        let target = match (kind, self.shared_tls_target(unit, sym)?) {
            (K::Module, _) => crate::c5::codegen::TlsGotTarget::Local(0),
            (_, crate::c5::codegen::TlsGotTarget::Local(off)) if !x86 => {
                crate::c5::codegen::TlsGotTarget::Local(off.wrapping_add_signed(reloc.addend))
            }
            (_, t) => t,
        };
        self.static_tls |= kind == K::TpOffset;
        let entry = crate::c5::codegen::TlsGotEntry { kind, target };
        let index = match self.tls_got.iter().position(|e| *e == entry) {
            Some(i) => i,
            None => {
                self.tls_got.push(entry);
                self.tls_got.len() - 1
            }
        };
        self.tls_got_fields.push(crate::c5::codegen::TlsGotField {
            site_text_offset: patch_offset as u64,
            entry: index,
            form,
            addend: if x86 { reloc.addend } else { 0 },
        });
        Ok(())
    }

    /// The module's own block (offset 0 for the module base), or an import
    /// of the thread-local kind the loader binds.
    fn shared_tls_target(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
    ) -> Result<crate::c5::codegen::TlsGotTarget, C5Error> {
        use crate::c5::codegen::TlsGotTarget;
        if sym.section == NativeSymSection::Undef && sym.name == TLS_MODULE_BASE {
            return Ok(TlsGotTarget::Local(0));
        }
        if sym.section == NativeSymSection::Tls && sym.binding != 2 {
            return Ok(TlsGotTarget::Local(self.unit_tls_offset(unit, sym.value)));
        }
        if let Some(&at) = self.tls_symbol_offsets.get(sym.name.as_str()) {
            return Ok(TlsGotTarget::Local(at));
        }
        if !self.allow_undefined {
            self.library_thread_local(&sym.name)?;
        }
        let idx = self.bind_import(sym, false);
        self.tls_imports.insert(idx);
        Ok(TlsGotTarget::Import(idx))
    }

    /// An initial-exec reference at `text_offset` to a shared library's
    /// thread-local reads the GOT slot of an import of the thread-local kind.
    fn import_thread_local(
        &mut self,
        sym: &'a NativeSymbol,
        text_offset: usize,
        rtype: u32,
        addend: i64,
    ) {
        let idx = self.bind_import(sym, false);
        self.tls_imports.insert(idx);
        self.pending_imports.push(PendingImportReloc {
            text_offset: text_offset as u64,
            import_index: idx,
            rtype,
            addend,
            anchor: addend,
            target_section: NativeSymSection::Undef,
            slot_load: true,
            sym_name: None,
        });
    }

    /// Where the thread-local `sym` names resolves for a reference from
    /// `unit`: an offset from the thread pointer into the executable's own
    /// block (0 for the module base), or the shared library defining it.
    fn tls_binding(&self, unit: usize, sym: &NativeSymbol) -> Result<TlsBinding<'a>, C5Error> {
        if sym.section == NativeSymSection::Undef && sym.name == TLS_MODULE_BASE {
            return Ok(TlsBinding::Static(0));
        }
        // A weak definition yields to a strong one elsewhere, so only a
        // local or strong definition in this unit resolves here.
        let offset = if sym.section == NativeSymSection::Tls && sym.binding != 2 {
            self.unit_tls_offset(unit, sym.value)
        } else if let Some(&at) = self.tls_symbol_offsets.get(sym.name.as_str()) {
            at
        } else {
            return self
                .library_thread_local(&sym.name)
                .map(TlsBinding::Library);
        };
        if self.teb_tls(unit) {
            return Ok(TlsBinding::Static(offset as i64));
        }
        Ok(TlsBinding::Static(self.tp_offset(offset)))
    }

    /// The section a reference to `sym` resolves through: a COMDAT member's
    /// definition through the merged table, which holds the kept group's.
    fn reference_section(&self, unit: usize, sym: &NativeSymbol) -> NativeSymSection {
        match sym.input_section {
            Some(k) if sym.binding != 0 && self.comdats.members.contains(&(unit, k)) => {
                NativeSymSection::Undef
            }
            _ => sym.reference_section(),
        }
    }

    /// The unit reaches its thread-locals in the TEB block `_tls_index`
    /// selects: every PE image, and badc's own Windows objects.
    fn teb_tls(&self, unit: usize) -> bool {
        self.pe_image || !self.objs[unit].tls_index_fixups.is_empty()
    }

    /// A reference other than a thread-local access to a name the binding
    /// shared library exports as a thread-local is refused: the variable
    /// has an offset in each thread's block, not
    /// an address the loader could bind.
    fn refuse_library_thread_local(&self, name: &str) -> Result<(), C5Error> {
        match self.shared_libs.iter().find(|l| l.exports.contains(name)) {
            Some(lib) if lib.tls_exports.contains(name) => Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "`{name}` is a thread-local of shared library `{}` but is referenced as \
                     an ordinary symbol",
                    lib.soname
                ),
            )),
            _ => Ok(()),
        }
    }

    /// The shared library defining the thread-local `name`, which the link
    /// does not; what the name is instead is an error. The first `-l`
    /// library exporting a name is the one a reference binds to.
    fn library_thread_local(&self, name: &str) -> Result<&'a SharedLibrary, C5Error> {
        let ordinary = |what: &str| {
            let msg = format!("`{name}` is accessed as a thread-local but {what}");
            Err(link_err(Code::RELOCATION, MODULE, &msg))
        };
        if self.defined.contains_key(name) {
            return ordinary("defined as an ordinary object");
        }
        match self.shared_libs.iter().find(|l| l.exports.contains(name)) {
            Some(lib) if lib.tls_exports.contains(name) => Ok(lib),
            Some(lib) => ordinary(&format!(
                "shared library `{}` defines it as an ordinary symbol",
                lib.soname
            )),
            None => Err(link_err(
                Code::UNDEFINED_SYMBOL,
                MODULE,
                &format!("undefined reference to `{name}`"),
            )),
        }
    }

    /// The `__tls_get_addr` sequences of `obj` an executable link rewrites.
    fn resolver_calls(&self, obj: &NativeObject) -> ResolverCalls {
        let mut out = ResolverCalls::default();
        let resolver: BTreeSet<usize> = (obj.symbols.iter().enumerate())
            .filter(|(_, s)| s.section == NativeSymSection::Undef && s.name == TLS_GET_ADDR)
            .map(|(i, _)| i)
            .collect();
        if self.shared || self.allow_undefined || resolver.is_empty() {
            return out;
        }
        let calls: BTreeSet<u64> = (obj.text_relocs.iter())
            .filter(|r| resolver.contains(&r.sym_idx))
            .map(|r| r.offset)
            .collect();
        for r in &obj.text_relocs {
            let at = r.offset as usize;
            if let Some(call) = tls_relax::resolver_call(self.machine, r.rtype, &obj.text, at)
                && calls.contains(&(call as u64))
            {
                out.opening.insert(r.offset);
                out.calls.insert(call as u64);
            }
        }
        out
    }

    /// Keep a byte behind `fam`'s unmoved run when a label names its end.
    fn keep_end_label_byte(&mut self, fam: SectionFamily) {
        if fam == SectionFamily::Bss {
            if self.label_ends_run(fam, self.bss_size as u64) {
                self.bss_size += 1;
            }
        } else if self.label_ends_run(fam, self.data.len() as u64) {
            self.data.push(0);
        }
    }

    /// Each unit's `.text` / `.rodata` / `.data` / `.bss` base in the
    /// merged image: 16-byte alignment for `.text` (matches the
    /// writer's section header) and 8-byte for `.data` / `.bss`, raised
    /// to a unit's own data alignment (a foreign object's high-align
    /// sections, e.g. `.rodata.cst16`). Keeping one data space means a
    /// parked data reference carries one kind of offset no matter which
    /// region it hits.
    fn lay_out_sections(&mut self) {
        let objs = self.objs;
        let bss_align = bss_alignment(objs);
        let mut rodata_align: usize = crate::c5::layout::DATA_ALIGN_MIN;
        let mut relro_align: usize = crate::c5::layout::DATA_ALIGN_MIN;
        // Sections grouped by name keep their identity: the parse sorted
        // them to the end of their family blob, and the merge moves that
        // suffix out to group every unit's contribution to one name
        // together, so `__start_` / `__stop_` can bound a C-identifier
        // name and `.eh_frame` stays one table.
        let mut named_extents: Vec<NamedExtent> = Vec::new();
        for obj in objs {
            let named = named_prefix_len(obj, SectionFamily::Text, obj.text.len() as u64);
            let keep = match self.init_fini {
                true => named.min(moved_prefix_len(
                    obj,
                    SectionFamily::Text,
                    named,
                    super::object::is_init_fini,
                )),
                false => named,
            };
            self.text_map.push(BlobMap::new(0, keep));
        }
        // A PE image opens the text stream with its named code sections, each
        // on a section boundary, so the code behind them, the import stubs the
        // link appends and the writer's entry stub share `.text`.
        if self.pe_image {
            group_named_bytes(
                &mut self.text,
                objs,
                SectionFamily::Text,
                |o, _| &o.text,
                FamilyMaps::One(&mut self.text_map),
                &mut named_extents,
                &self.groups,
                &self.comdats,
            );
            let last = (named_extents.iter()).rfind(|e| e.sec == NativeSymSection::Text);
            if last.is_some_and(|e| !self.groups.folded(&e.name)) {
                align_up(&mut self.text, pe_code_section_align(objs) as usize);
            }
        }
        let total_input_text: usize = objs.iter().map(|o| o.text.len()).sum();
        let enable_islands = self.machine == NativeMachine::Aarch64
            && total_input_text > AARCH64_BRANCH_ISLAND_THRESHOLD;
        let mut since_last_island = self.text.len();
        let mut chunk_branch26: usize = if enable_islands && since_last_island > 0 {
            objs.iter().map(aarch64_branch26_count).sum()
        } else {
            0
        };
        for (i, obj) in objs.iter().enumerate() {
            let obj_b26 = if enable_islands {
                aarch64_branch26_count(obj)
            } else {
                0
            };
            if enable_islands
                && since_last_island > 0
                && since_last_island.saturating_add(obj.text.len()) > AARCH64_BRANCH_ISLAND_INTERVAL
            {
                self.reserve_branch_island(chunk_branch26.saturating_add(obj_b26));
                since_last_island = 0;
                chunk_branch26 = 0;
            }
            let before_obj = self.text.len();
            let align = obj.text_align.max(16);
            align_up(&mut self.text, align);
            self.text_align = self.text_align.max(obj.text_align);
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            copy_prefix(
                &mut self.text,
                &obj.text,
                &mut self.text_map[i],
                &gone,
                align,
            );
            if enable_islands {
                since_last_island =
                    since_last_island.saturating_add(self.text.len().saturating_sub(before_obj));
                chunk_branch26 = chunk_branch26.saturating_add(obj_b26);
                if since_last_island > AARCH64_BRANCH_ISLAND_INTERVAL {
                    let next_b26 = objs.get(i + 1).map_or(0, aarch64_branch26_count);
                    self.reserve_branch_island(chunk_branch26.saturating_add(next_b26));
                    since_last_island = 0;
                    chunk_branch26 = 0;
                }
            }
            let align = crate::c5::layout::data_image_align(obj.rodata_align);
            align_up(&mut self.data, align);
            rodata_align = rodata_align.max(obj.rodata_align);
            relro_align = relro_align.max(obj.relro_align);
            let keep = named_prefix_len(obj, SectionFamily::RoData, obj.rodata.len() as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::RoData);
            copy_prefix(&mut self.data, &obj.rodata, &mut map, &gone, align);
            self.ro_map.push(map);
            self.data_align = self.data_align.max(obj.data_align);
        }
        if self.init_fini {
            self.init_code = self.group_init_fini(".init");
            self.fini_code = self.group_init_fini(".fini");
        }
        if !self.pe_image {
            group_named_bytes(
                &mut self.text,
                objs,
                SectionFamily::Text,
                |o, _| &o.text,
                FamilyMaps::One(&mut self.text_map),
                &mut named_extents,
                &self.groups,
                &self.comdats,
            );
        }
        if enable_islands && chunk_branch26 > 0 {
            self.reserve_branch_island(chunk_branch26);
        }
        self.keep_end_label_byte(SectionFamily::RoData);
        group_named_bytes(
            &mut self.data,
            objs,
            SectionFamily::RoData,
            |o, f| match f {
                SectionFamily::RoData => &o.rodata,
                SectionFamily::RelRo => &o.relro,
                _ => &o.data,
            },
            FamilyMaps::Data {
                ro: &mut self.ro_map,
                relro: &mut self.relro_map,
                rw: &mut self.rw_map,
            },
            &mut named_extents,
            &self.groups,
            &self.comdats,
        );
        // One alignment covers the whole data image: the writers place
        // every region from it, and each region starts at a multiple of
        // it so a unit's data base keeps the residue its `sh_addralign`
        // asked for once the region is placed. The bss tail is one more
        // region in the same offset space, so its alignment counts here
        // too.
        self.data_align = crate::c5::layout::data_image_align(
            self.data_align
                .max(rodata_align)
                .max(relro_align)
                .max(bss_align),
        );
        align_up(&mut self.data, self.data_align);
        self.data_ro_len = self.data.len();
        for (i, obj) in objs.iter().enumerate() {
            let align = crate::c5::layout::data_image_align(obj.relro_align);
            align_up(&mut self.data, align);
            let keep = named_prefix_len(obj, SectionFamily::RelRo, obj.relro.len() as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::RelRo);
            copy_prefix(&mut self.data, &obj.relro, &mut map, &gone, align);
            self.relro_map.push(map);
        }
        self.keep_end_label_byte(SectionFamily::RelRo);
        group_named_bytes(
            &mut self.data,
            objs,
            SectionFamily::RelRo,
            |o, f| match f {
                SectionFamily::RoData => &o.rodata,
                SectionFamily::RelRo => &o.relro,
                _ => &o.data,
            },
            FamilyMaps::Data {
                ro: &mut self.ro_map,
                relro: &mut self.relro_map,
                rw: &mut self.rw_map,
            },
            &mut named_extents,
            &self.groups,
            &self.comdats,
        );
        align_up(&mut self.data, self.data_align);
        self.data_relro_len = self.data.len();
        for (i, obj) in objs.iter().enumerate() {
            let align = crate::c5::layout::data_image_align(obj.data_align);
            align_up(&mut self.data, align);
            let keep = named_prefix_len(obj, SectionFamily::Data, obj.data.len() as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::Data);
            copy_prefix(&mut self.data, &obj.data, &mut map, &gone, align);
            self.rw_map.push(map);
            // Each unit's bss offsets carry an alignment residue modulo
            // the widest `.bss` sh_addralign the unit claims; a unit base
            // aligned to the same value preserves it.
            let align = crate::c5::layout::bss_image_align(obj.bss_align);
            self.bss_size = align_usize(self.bss_size, align);
            let keep = named_prefix_len(obj, SectionFamily::Bss, obj.bss_size as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::Bss);
            let runs = map.lay_prefix(self.bss_size as u64, &gone, align as u64);
            self.bss_size = runs
                .last()
                .map_or(self.bss_size, |r| (r.2 + r.1 - r.0) as usize);
            self.bss_map.push(map);
        }
        self.keep_end_label_byte(SectionFamily::Data);
        self.keep_end_label_byte(SectionFamily::Bss);
        group_named_bytes(
            &mut self.data,
            objs,
            SectionFamily::Data,
            |o, f| match f {
                SectionFamily::RoData => &o.rodata,
                SectionFamily::RelRo => &o.relro,
                _ => &o.data,
            },
            FamilyMaps::Data {
                ro: &mut self.ro_map,
                relro: &mut self.relro_map,
                rw: &mut self.rw_map,
            },
            &mut named_extents,
            &self.groups,
            &self.comdats,
        );
        group_named_zerofill(
            &mut self.bss_size,
            objs,
            &mut self.bss_map,
            &mut named_extents,
            &self.groups,
        );
        self.start_stop_bounds = named_extents
            .iter()
            .flat_map(|e| {
                let mut pairs = Vec::new();
                if super::object::is_c_identifier(&e.name) {
                    pairs.push((format!("__start_{}", e.name), e.sec, e.start));
                    pairs.push((format!("__stop_{}", e.name), e.sec, e.end));
                } else if let Some((seg, sect)) = super::object::macho_section_pair(&e.name) {
                    pairs.push((format!("section$start${seg}${sect}"), e.sec, e.start));
                    pairs.push((format!("section$end${seg}${sect}"), e.sec, e.end));
                }
                pairs
            })
            .collect();
        // The same extents as output sections, for a writer that gives
        // each its own header rather than folding it into the family.
        let named = |e: &NamedExtent| crate::c5::codegen::NamedSection {
            name: e.name.clone(),
            offset: e.start,
            size: e.end - e.start,
            align: e.align,
            bss: e.bss,
            write: e.write,
        };
        let own = || (named_extents.iter()).filter(|e| !self.groups.folded(&e.name));
        self.named_code_sections = own()
            .filter(|e| {
                e.sec == NativeSymSection::Text && !super::object::is_custom_dot_section(&e.name)
            })
            .map(named)
            .collect();
        self.named_sections = own()
            .filter(|e| e.sec != NativeSymSection::Text)
            .map(named)
            .collect();

        // Per-input-section placement: each record's stream offset is
        // the owning unit's family base plus the section's offset
        // within that unit's blob.
        for (i, obj) in objs.iter().enumerate() {
            self.section_map.sources.push(obj.source.clone());
            for (name, size) in &obj.discarded {
                self.section_map.discarded.push((i, name.clone(), *size));
            }
            for s in &obj.sections {
                let tls_at = self.unit_tls_offset(i, s.offset);
                let (list, offset) = match s.family {
                    SectionFamily::Text => {
                        (&mut self.section_map.text, self.text_map[i].at(s.offset))
                    }
                    SectionFamily::RoData => {
                        (&mut self.section_map.data, self.ro_map[i].at(s.offset))
                    }
                    SectionFamily::RelRo => {
                        (&mut self.section_map.data, self.relro_map[i].at(s.offset))
                    }
                    SectionFamily::Data => {
                        (&mut self.section_map.data, self.rw_map[i].at(s.offset))
                    }
                    SectionFamily::Bss => (&mut self.section_map.bss, self.bss_map[i].at(s.offset)),
                    SectionFamily::Tdata | SectionFamily::Tbss => {
                        (&mut self.section_map.tls, tls_at)
                    }
                    SectionFamily::Discard => continue,
                };
                list.push(SectionContribution {
                    input: Some(i),
                    name: s.name.clone(),
                    offset,
                    size: s.size,
                });
            }
        }
    }

    /// Every unit's `name` fragment, in input order, as one function in
    /// the text stream: the frame crti.o and crtn.o give it, and no-op
    /// fill up to each fragment's alignment, since each one falls through
    /// into the next. Returns the function's offset; `None` when no unit
    /// contributes.
    fn group_init_fini(&mut self, name: &str) -> Option<u64> {
        let objs = self.objs;
        let fragments: Vec<(usize, u32, &super::object::InputSection)> = (objs.iter().enumerate())
            .flat_map(|(i, o)| (o.sections.iter().enumerate()).map(move |(k, s)| (i, k as u32, s)))
            .filter(|(_, _, s)| s.family == SectionFamily::Text && s.name == name)
            .collect();
        if fragments.is_empty() {
            return None;
        }
        let (prologue, epilogue, nop) = init_fini_frame(self.machine);
        align_up(&mut self.text, 16);
        let start = self.text.len() as u64;
        self.text.extend_from_slice(prologue);
        for (i, section, s) in fragments {
            while !self.text.len().is_multiple_of(s.align.max(1) as usize) {
                self.text.extend_from_slice(nop);
            }
            let merged = self.text.len() as u64;
            let bytes = &objs[i].text[s.offset as usize..(s.offset + s.size) as usize];
            self.text.extend_from_slice(bytes);
            self.text_map[i].moved.push(MovedSection {
                offset: s.offset,
                size: s.size,
                merged,
                section,
            });
        }
        self.text.extend_from_slice(epilogue);
        Some(start)
    }

    /// `.init_array` / `.fini_array`: every unit's constructor and
    /// destructor entries, rebased to merged `.text` offsets. GNU tables
    /// run prioritized ascending, then unprioritized, each in link order;
    /// the C runtime's run ahead of them at startup and after them at
    /// exit, ordered by section name, then link order. The pointer arrays
    /// are appended to `.data`; the startup runtime walks
    /// `[__init_array_start, __init_array_end)` forward before `main` and
    /// the fini array backward after. A PE image's TLS callbacks and the
    /// `_tls_used` directory a unit names follow them. Each 8-byte slot is
    /// a `.text` pointer, so a `DataAbsReloc` gives the PIE its load-time
    /// R_*_RELATIVE.
    /// Point each entry naming another unit's function at its definition.
    fn resolve_named_init_entries(&mut self) -> Result<(), C5Error> {
        for (array, k, name) in core::mem::take(&mut self.named_init_entries) {
            let at = match self.defined.get(name) {
                Some(d) if d.section == NativeSymSection::Text => d.value,
                _ => {
                    let text = format!(
                        "a constructor table entry names `{name}`, which no unit defines \
                         as a function"
                    );
                    return Err(link_err(Code::UNDEFINED_SYMBOL, MODULE, &text));
                }
            };
            let entries = match array {
                InitArray::Init => &mut self.init_entries,
                InitArray::Fini => &mut self.fini_entries,
                InitArray::TlsCallbacks => &mut self.tls_callbacks,
            };
            entries[k] = at;
        }
        Ok(())
    }

    fn lay_out_init_fini_arrays(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        let (mut init, mut fini, mut crt) = (Vec::new(), Vec::new(), Vec::new());
        for (i, obj) in objs.iter().enumerate() {
            for f in &obj.init_funcs {
                // A displaced group's table section went with its group.
                if f.comdat.is_some_and(|g| self.comdats.lost(i, g)) {
                    continue;
                }
                let off = match &f.target {
                    InitTarget::Text(at) => Ok(self.text_map[i].at(*at)),
                    InitTarget::Named(name) => Err(name.as_str()),
                };
                match &f.table {
                    InitTable::Init(p) => init.push((*p, off)),
                    InitTable::Fini(p) => fini.push((*p, off)),
                    InitTable::Crt(t) => crt.push((t.as_str(), off)),
                }
            }
        }
        init.sort_by_key(|&(p, _)| (p.is_none(), p.unwrap_or(0)));
        fini.sort_by_key(|&(p, _)| (p.is_none(), p.unwrap_or(0)));
        crt.sort_by_key(|&(t, _)| t);
        let table = |t: u8| {
            (crt.iter())
                .filter(move |e| e.0.as_bytes()[0] == t)
                .map(|e| e.1)
        };
        // The `.init` function runs before every constructor and the `.fini`
        // one after every destructor, as DT_INIT and DT_FINI run around
        // the arrays (gABI, Initialization and Termination Functions).
        let init_entries: Vec<_> = (self.init_code.map(Ok).into_iter())
            .chain(table(b'I'))
            .chain(table(b'C'))
            .chain(init.iter().map(|e| e.1))
            .collect();
        let crt_exit: Vec<_> = table(b'P').chain(table(b'T')).collect();
        let fini_entries: Vec<_> = (self.fini_code.map(Ok).into_iter())
            .chain(crt_exit.into_iter().rev())
            .chain(fini.iter().map(|e| e.1))
            .collect();
        let tls_callbacks: Vec<_> = table(b'L').collect();
        let mut placed = |array: InitArray, entries: Vec<Result<u64, &'a str>>| {
            for (k, e) in entries.iter().enumerate() {
                if let &Err(name) = e {
                    self.named_init_entries.push((array, k, name));
                }
            }
            entries
                .into_iter()
                .map(|e| e.unwrap_or(0))
                .collect::<Vec<u64>>()
        };
        let init_entries = placed(InitArray::Init, init_entries);
        let fini_entries = placed(InitArray::Fini, fini_entries);
        let tls_callbacks = placed(InitArray::TlsCallbacks, tls_callbacks);
        (self.init_entries, self.fini_entries) = (init_entries, fini_entries);
        self.tls_callbacks = tls_callbacks;
        if !self.tls_callbacks.is_empty() && !self.pe_image {
            let text = "a `.CRT$XL*` TLS callback applies to a PE image only";
            return Err(link_err(Code::UNSUPPORTED, MODULE, text));
        }
        let syms = || objs.iter().flat_map(|o| &o.symbols);
        let tls_directory = self.pe_image
            && syms().any(|s| s.name == TLS_DIRECTORY && s.binding != 0)
            && !syms().any(|s| {
                s.name == TLS_DIRECTORY && s.binding != 0 && s.section != NativeSymSection::Undef
            });
        // A program with no constructors gets no `.data` change (start
        // == end leaves the runtime's walk a no-op); only touch the
        // layout when there is something to lay out, so existing data
        // offsets are stable.
        let at = self.data.len() as u64;
        (self.init_array, self.fini_array) = ((at, at), (at, at));
        let laid_out = !self.init_entries.is_empty()
            || !self.fini_entries.is_empty()
            || !self.tls_callbacks.is_empty()
            || tls_directory;
        if laid_out {
            align_up(&mut self.data, 8);
            let data = &mut self.data;
            let mut place = |slots: usize| {
                let start = data.len() as u64;
                data.resize(data.len() + slots * 8, 0);
                (start, data.len() as u64)
            };
            self.init_array = place(self.init_entries.len());
            self.fini_array = place(self.fini_entries.len());
            let n = self.tls_callbacks.len();
            let callbacks = (n > 0).then(|| place(n + 1));
            let directory = tls_directory
                .then(|| place(crate::c5::object::pe::IMAGE_TLS_DIRECTORY64_SIZE as usize / 8));
            self.tls_callback_array = callbacks.map(|c| c.0);
            self.tls_directory_slot = directory.map(|d| d.0);
            for (name, place) in [(".CRT$XL", callbacks), (TLS_DIRECTORY, directory)] {
                if let Some((start, end)) = place {
                    self.section_map.data.push(SectionContribution {
                        input: None,
                        name: name.to_string(),
                        offset: start,
                        size: end - start,
                    });
                }
            }
        }
        for (name, (start, end)) in [
            (".init_array", self.init_array),
            (".fini_array", self.fini_array),
        ] {
            if end > start {
                self.section_map.data.push(SectionContribution {
                    input: None,
                    name: name.to_string(),
                    offset: start,
                    size: end - start,
                });
            }
        }
        // The end symbol is a one-past-the-array `.data` address. These
        // arrays are the last `.data` content, so if one ends exactly
        // at the `.data` length the offset->vaddr map (which treats an
        // offset at `data.len()` as the first `.bss` byte) resolves the
        // end symbol into `.bss` -- and with a `.tbss` gap between
        // `.data` and `.bss` the two addresses differ, so the walk
        // overruns the array into zero padding and calls a null
        // pointer. Keep the arrays strictly inside `.data`.
        if laid_out {
            self.data.resize(self.data.len() + 8, 0);
        }
        // The merged bss region begins at `data.len()` in the unified
        // data-offset space; pad the file image so bss offsets keep
        // their per-unit alignment residues in the final image.
        // `data_align` covers the bss alignment, so the padded end and
        // the region boundaries before it are bss boundaries wherever
        // the writers place the stream.
        if self.bss_size > 0 {
            align_up(
                &mut self.data,
                crate::c5::layout::bss_image_align(self.data_align),
            );
        }
        Ok(())
    }

    /// Every `STB_GLOBAL` symbol that lives in a `.text` / `.data` /
    /// `.bss` section in some unit becomes a defined entry at the
    /// matching base + the unit-local offset; two definitions of one
    /// name error out, the ELF rule for `STB_GLOBAL`. An `STB_WEAK`
    /// definition is real but overridable: a strong definition of the
    /// same name wins silently, and a weak one on its own satisfies a
    /// reference.
    fn collect_definitions(&mut self) -> Result<(), C5Error> {
        let mut weak_defined: HashMap<&'a str, MergedSymbol> = HashMap::new();
        let mut weak_absolute: HashMap<&'a str, i64> = HashMap::new();
        for (i, obj) in self.objs.iter().enumerate() {
            for sym in &obj.symbols {
                // STB_LOCAL (0) routes through the static-func pass;
                // only STB_GLOBAL (1) and STB_WEAK (2) join the merged
                // table here.
                if sym.binding != 1 && sym.binding != 2 {
                    continue;
                }
                if sym.section == NativeSymSection::Abs {
                    if sym.name.is_empty() {
                        continue;
                    }
                    if sym.binding == 2 {
                        weak_absolute
                            .entry(sym.name.as_str())
                            .or_insert(sym.value as i64);
                    } else if let Some(prev) = self
                        .absolute_defined
                        .insert(sym.name.as_str(), sym.value as i64)
                        && prev != sym.value as i64
                    {
                        return Err(link_err(
                            Code::DUPLICATE_SYMBOL,
                            MODULE,
                            &format!(
                                "multiple definition of `{}` (first {prev:#x}, also {:#x})",
                                sym.name, sym.value,
                            ),
                        ));
                    }
                    continue;
                }
                if sym.section == NativeSymSection::Undef {
                    continue;
                }
                if sym.name.is_empty() {
                    continue;
                }
                if sym
                    .input_section
                    .is_some_and(|k| self.comdats.dropped.contains(&(i, k)))
                {
                    continue;
                }
                // A `_Thread_local` definition reaches the merged image
                // through the TLS symbol table, a DWARF section symbol
                // through the debug-section rebasing; neither belongs
                // in the address-resolving table.
                let Some(value) = self.symbol_offset(i, sym) else {
                    continue;
                };
                // `RoData` / `RelRo` normalize to `Data`: both payloads
                // lie in the data-byte space, so the merged table speaks
                // one space.
                let section = match sym.section {
                    NativeSymSection::RoData | NativeSymSection::RelRo => NativeSymSection::Data,
                    other => other,
                };
                let merged = MergedSymbol {
                    section,
                    value,
                    size: sym.size,
                    kind: sym.kind,
                    visibility: sym.visibility,
                    weak: sym.binding == 2,
                };
                if sym.binding == 2 {
                    // Multiple weak definitions -- keep the first, no
                    // error.
                    weak_defined.entry(sym.name.as_str()).or_insert(merged);
                    continue;
                }
                if let Some(prev) = self.defined.get(sym.name.as_str()) {
                    return Err(link_err(
                        Code::DUPLICATE_SYMBOL,
                        MODULE,
                        &format!(
                            "multiple definition of `{}` (first at offset 0x{:x}, also at 0x{:x})",
                            sym.name, prev.value, merged.value,
                        ),
                    ));
                }
                self.defined
                    .insert(Cow::Borrowed(sym.name.as_str()), merged);
            }
        }
        for (name, merged) in weak_defined {
            self.defined.entry(Cow::Borrowed(name)).or_insert(merged);
        }
        for (name, value) in weak_absolute {
            self.absolute_defined.entry(name).or_insert(value);
        }
        if self.pe_image {
            for name in PE_GUARD_SYMBOLS {
                if !self.defined.contains_key(name) {
                    self.absolute_defined.entry(name).or_insert(0);
                }
            }
        }
        // A name nothing defines takes its alternate's definition, transitively.
        let objs = self.objs;
        let mut progress = true;
        while progress {
            progress = false;
            for (name, alt) in objs.iter().flat_map(|o| &o.alternate_names) {
                let (name, alt) = (name.as_str(), alt.as_str());
                if self.defined.contains_key(name) || self.absolute_defined.contains_key(name) {
                    continue;
                }
                if let Some(&d) = self.defined.get(alt) {
                    self.defined.insert(Cow::Borrowed(name), d);
                } else if let Some(&v) = self.absolute_defined.get(alt) {
                    self.absolute_defined.insert(name, v);
                } else {
                    continue;
                }
                progress = true;
            }
        }
        Ok(())
    }

    /// Each unit's `NT_BADC_PROLOGUE_END` note carries (function entry,
    /// post-prologue) `.text` offset pairs; rebasing both by that
    /// unit's text base keys each anchor on the entry it belongs to.
    /// Two units' same-named statics therefore keep separate anchors,
    /// where a name-keyed lookup would describe one as frameless in the
    /// Win-x64 .pdata / DWARF CFA output.
    fn collect_prologue_anchors(&mut self) {
        for (i, obj) in self.objs.iter().enumerate() {
            let map = &self.text_map[i];
            for &(entry, post) in &obj.prologue_ends {
                self.prologue_ends.insert(map.at(entry), map.at(post));
            }
            for &(entry, frame, exit) in &obj.early_returns {
                self.early_returns
                    .insert(map.at(entry), (map.at(frame), map.at(exit)));
            }
            for (entry, steps) in &obj.unwind {
                self.unwind.insert(map.at(*entry), steps.clone());
            }
            for &(row, target, handler) in &obj.seh_rows {
                let at = |at: u64| map.at(at) as u32;
                // The range's exclusive end, by its last byte.
                let row = [at(row[0]), at(row[1]), at(row[2].saturating_sub(1)) + 1];
                (self.seh_rows).push((row, target.map(at), handler.map(at)));
            }
        }
        // A scope table names its language handler: an input's definition,
        // else the one the image imports.
        if !self.seh_rows.is_empty() && !self.defined.contains_key(LANGUAGE_HANDLER) {
            self.record_import(LANGUAGE_HANDLER);
        }
    }

    fn collect_local_functions(&mut self) {
        for (i, obj) in self.objs.iter().enumerate() {
            for sym in &obj.symbols {
                // STB_GLOBAL = 1, STT_FUNC = 2.
                if sym.binding == 1
                    || sym.kind != 2
                    || !matches!(sym.section, NativeSymSection::Text)
                    || sym.name.is_empty()
                {
                    continue;
                }
                self.local_funcs
                    .push((sym.name.clone(), self.text_map[i].at(sym.value)));
            }
        }
    }

    /// Coalesce SHN_COMMON tentative definitions (C99 6.9.2). For each
    /// Common symbol name no strong entry defines, accumulate
    /// `max(size)` and `max(alignment)` across every unit that declares
    /// it, reserve one zero-init slot per name past the per-unit `.bss`
    /// extent, and surface the slot as a Bss-defined merged symbol.
    /// Name-ordered, so the `.bss` layout does not depend on the order
    /// the units happen to declare the names in. The section map
    /// attributes the slot to the first declaring unit, the way ld's
    /// map reports a COMMON allocation under an object.
    fn coalesce_commons(&mut self) {
        let mut common_max: BTreeMap<&'a str, (u64, u64, usize)> = BTreeMap::new();
        for (i, obj) in self.objs.iter().enumerate() {
            for sym in &obj.symbols {
                if !matches!(sym.section, NativeSymSection::Common) {
                    continue;
                }
                if sym.name.is_empty() || self.defined.contains_key(sym.name.as_str()) {
                    continue;
                }
                let entry = common_max.entry(sym.name.as_str()).or_insert((0, 1, i));
                entry.0 = entry.0.max(sym.size);
                entry.1 = entry.1.max(sym.value.max(1));
            }
        }
        for (name, (size, align, unit)) in &common_max {
            let align = (*align).max(1) as usize;
            self.bss_size = align_usize(self.bss_size, align);
            let slot_offset = self.bss_size as u64;
            self.bss_size += *size as usize;
            self.defined.insert(
                Cow::Borrowed(name),
                MergedSymbol {
                    section: NativeSymSection::Bss,
                    value: slot_offset,
                    size: *size,
                    kind: STT_OBJECT,
                    visibility: STV_DEFAULT,
                    weak: false,
                },
            );
            self.section_map.bss.push(SectionContribution {
                input: Some(*unit),
                name: "COMMON".to_string(),
                offset: slot_offset,
                size: *size,
            });
        }
    }

    /// A shared-library data object an object reads directly gets a
    /// copy in `.bss`, which the image exports and binds to the
    /// library's object by `R_*_COPY`: the loader fills the copy and
    /// resolves every other reference to the object, the library's own
    /// included, to it. The copy takes the size and alignment the
    /// library states.
    fn allocate_copies(&mut self) -> Result<(), C5Error> {
        if self.no_copy_relocs {
            return Ok(());
        }
        for name in copy_candidates(self.objs, self.shared_libs) {
            if self.defined.contains_key(name.as_str())
                || self.absolute_defined.contains_key(name.as_str())
            {
                continue;
            }
            let lib = self
                .shared_libs
                .iter()
                .find(|l| l.data_exports.contains(&name))
                .expect("a candidate is a shared-library data object");
            // The library binds its own references to a protected object,
            // which a copy would leave behind, so the copy is refused.
            if lib.protected_exports.contains(&name) {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "copy relocation against non-copyable protected symbol `{name}` in {}",
                        lib.soname
                    ),
                ));
            }
            let Some(&(size, align)) = lib.object_sizes.get(&name) else {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "`{name}` of {} is read directly, which needs a copy of it in the \
                         image, and the library states no size for it",
                        lib.soname
                    ),
                ));
            };
            self.bss_size = align_usize(self.bss_size, align.max(1) as usize);
            let offset = self.bss_size as u64;
            self.bss_size += size as usize;
            let host = lib.export_symbols.get(&name).unwrap_or(&name).clone();
            self.defined.insert(
                Cow::Owned(name.clone()),
                MergedSymbol {
                    section: NativeSymSection::Bss,
                    value: offset,
                    size,
                    kind: STT_OBJECT,
                    visibility: STV_DEFAULT,
                    weak: false,
                },
            );
            self.section_map.bss.push(SectionContribution {
                input: None,
                name: ".dynbss".to_string(),
                offset,
                size,
            });
            self.copies.push((name, host));
        }
        Ok(())
    }

    /// The symbols the link itself defines: the init/fini array bounds
    /// (always, so the runtime's references never dangle; an empty
    /// array leaves start == end), the GOT base, and the `__start_` /
    /// `__stop_` pair of each grouped section. The latter two are
    /// defined only where nothing else defines them, so an object that already
    /// defines the name keeps its definition -- `__start_tty` is an
    /// ordinary function in one such tree.
    fn define_link_symbols(&mut self) {
        for (name, off) in [
            ("__init_array_start", self.init_array.0),
            ("__init_array_end", self.init_array.1),
            ("__fini_array_start", self.fini_array.0),
            ("__fini_array_end", self.fini_array.1),
        ] {
            self.defined.insert(
                Cow::Borrowed(name),
                MergedSymbol {
                    section: NativeSymSection::Data,
                    value: off,
                    size: 0,
                    // A boundary address, not an object: `STT_NOTYPE`, hidden
                    // as the module's own.
                    kind: STT_NOTYPE,
                    visibility: STV_HIDDEN,
                    weak: false,
                },
            );
        }
        if let Some(off) = self.tls_directory_slot {
            let symbol = MergedSymbol {
                section: NativeSymSection::Data,
                value: off,
                size: crate::c5::object::pe::IMAGE_TLS_DIRECTORY64_SIZE as u64,
                kind: STT_OBJECT,
                visibility: STV_HIDDEN,
                weak: false,
            };
            self.defined.insert(Cow::Borrowed(TLS_DIRECTORY), symbol);
        }
        // crti.o's names for the two functions, hidden as it defines them.
        for (name, code) in [("_init", self.init_code), ("_fini", self.fini_code)] {
            if let Some(off) = code
                && !self.defined.contains_key(name)
            {
                self.defined.insert(
                    Cow::Borrowed(name),
                    MergedSymbol {
                        section: NativeSymSection::Text,
                        value: off,
                        size: 0,
                        kind: STT_FUNC,
                        visibility: STV_HIDDEN,
                        weak: false,
                    },
                );
            }
        }
        // The psABIs make the GOT base a linker-defined local OBJECT on
        // the section holding the GOT; hand-written PIC computes the
        // base from it. Its address belongs to the image writer, so the
        // entry names the section and carries offset zero.
        if !self.defined.contains_key(GOT_BASE_SYMBOL) {
            self.defined.insert(
                Cow::Borrowed(GOT_BASE_SYMBOL),
                MergedSymbol {
                    section: NativeSymSection::Got,
                    value: 0,
                    size: 0,
                    kind: STT_OBJECT,
                    visibility: STV_DEFAULT,
                    weak: false,
                },
            );
        }
        let objs = self.objs;
        let reads_tls_index = (objs.iter().flat_map(|o| &o.symbols))
            .any(|s| s.name == TLS_INDEX && s.section == NativeSymSection::Undef && s.binding != 0);
        if self.pe_image && reads_tls_index && !self.defined.contains_key(TLS_INDEX) {
            self.bss_size = align_usize(self.bss_size, 4);
            let offset = self.bss_size as u64;
            self.bss_size += 4;
            self.defined.insert(
                Cow::Borrowed(TLS_INDEX),
                MergedSymbol {
                    section: NativeSymSection::Bss,
                    value: offset,
                    size: 4,
                    kind: STT_OBJECT,
                    visibility: STV_HIDDEN,
                    weak: false,
                },
            );
            self.section_map.bss.push(SectionContribution {
                input: None,
                name: TLS_INDEX.to_string(),
                offset,
                size: 4,
            });
        }
        if self.pe_image && !self.defined.contains_key(IMAGE_BASE_SYMBOL) {
            self.defined.insert(
                Cow::Borrowed(IMAGE_BASE_SYMBOL),
                MergedSymbol {
                    section: NativeSymSection::ImageBase,
                    value: 0,
                    size: 0,
                    kind: STT_NOTYPE,
                    visibility: STV_HIDDEN,
                    weak: false,
                },
            );
        }
        // Protected, the `-z start-stop-visibility` default.
        for (sym, section, value) in &self.start_stop_bounds {
            if self.defined.contains_key(sym.as_str()) {
                continue;
            }
            self.defined.insert(
                Cow::Owned(sym.clone()),
                MergedSymbol {
                    section: *section,
                    value: *value,
                    size: 0,
                    kind: STT_NOTYPE,
                    visibility: STV_PROTECTED,
                    weak: false,
                },
            );
        }
        // Empty Mach-O `section$start$` / `section$end$` references (e.g. an
        // empty `linkme` distributed slice) resolve both bounds to a common
        // aligned offset so `end - start == 0`.
        let empty_bound = align_usize(self.data.len(), 8) as u64;
        for obj in self.objs {
            for sym in &obj.symbols {
                if sym.section == NativeSymSection::Undef
                    && (sym.name.starts_with("section$start$")
                        || sym.name.starts_with("section$end$"))
                    && !self.defined.contains_key(sym.name.as_str())
                {
                    self.defined.insert(
                        Cow::Owned(sym.name.clone()),
                        MergedSymbol {
                            section: NativeSymSection::Data,
                            value: empty_bound,
                            size: 0,
                            kind: STT_NOTYPE,
                            visibility: STV_PROTECTED,
                            weak: false,
                        },
                    );
                }
            }
        }
    }

    /// The per-unit facts the import passes consult: data bindings,
    /// names referenced as data, and dylib routing.
    fn collect_import_facts(&mut self) {
        let objs = self.objs;
        self.data_binding_locals = objs
            .iter()
            .flat_map(|o| o.copy_relocs.iter().map(|(local, _host)| local.as_str()))
            .collect();
        self.extern_data_names = objs
            .iter()
            .flat_map(|o| o.extern_data_names.iter().map(|n| n.as_str()))
            .collect();
        // The c5 `.o` writer emits its libc imports as STB_WEAK UNDEF
        // paired with a map entry; a weak UNDEF without routing is a
        // genuine unresolved weak reference (typically from a foreign
        // object) and resolves to address 0 per ELF practice rather
        // than becoming a required import.
        self.routed_import_names = objs
            .iter()
            .flat_map(|o| o.import_dylib_map.iter().map(|(n, _)| n.as_str()))
            .collect();
    }

    /// On Mach-O a binding names its import by the host symbol, `_strtod`,
    /// whose name `strtod` is how badc's objects spell a definition: a
    /// definition in the link satisfies the reference before the import
    /// does, as ld64 binds it.
    fn define_mach_o_host_names(&mut self) {
        if !self.mach_o {
            return;
        }
        let defined = &self.defined;
        let aliases: Vec<(&'a str, MergedSymbol)> = (self.routed_import_names.iter())
            .filter(|n| !defined.contains_key(**n))
            .filter_map(|&n| Some((n, *defined.get(&*crate::c5::mach_o_name::name(n))?)))
            .collect();
        for (name, symbol) in aliases {
            self.defined.insert(Cow::Borrowed(name), symbol);
            self.host_aliases.insert(name);
        }
    }

    /// The exported definitions [`Preemption`] leaves to the loader.
    fn collect_preemptible(&mut self) {
        if self.preemption == Preemption::None {
            return;
        }
        let objs = self.objs;
        let named: hashbrown::HashSet<&str> = (objs.iter())
            .flat_map(|o| o.exports.iter().map(String::as_str))
            .collect();
        for sym in objs.iter().flat_map(|o| &o.symbols) {
            let name = sym.name.as_str();
            let Some(def) = self.defined.get(name).filter(|_| sym.binding != 0) else {
                continue;
            };
            // A protected definition binds its own component's references.
            let left = def.visibility == STV_DEFAULT
                && (self.preemption == Preemption::All || def.section != NativeSymSection::Text);
            let exported =
                exports_definition(def, named.contains(name), self.export_all, self.export_data);
            if left && exported {
                self.preemptible.insert(name);
            }
        }
    }

    /// Whether a reference reaches a preemptible definition through `.dynsym`:
    /// a branch, a GOT load, or an aarch64 page pair the note names, which a
    /// slot load replaces. Other fields bind to the image's own definition.
    fn preempts(&self, sym: &NativeSymbol, rtype: u32) -> bool {
        let name = sym.name.as_str();
        let noted_pair = self.machine == NativeMachine::Aarch64
            && matches!(
                rtype,
                R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
            )
            && self.extern_data_names.contains(name);
        sym.binding != 0
            && (is_branch_reloc(self.machine, rtype)
                || is_got_reloc(self.machine, rtype)
                || noted_pair)
            && self.preemptible.contains(name)
    }

    /// Whether a code reference to a preemptible definition has a form GNU
    /// ld refuses in a shared object: one binding it to the image's own
    /// definition, which no dynamic relocation of read-only code redirects.
    fn refuses_preempted(&self, sym: &NativeSymbol, reloc: &NativeReloc) -> bool {
        let name = sym.name.as_str();
        let machine = match self.machine {
            NativeMachine::X86_64 => EM_X86_64,
            NativeMachine::Aarch64 => EM_AARCH64,
        };
        let noted = self.extern_data_names.contains(name);
        sym.binding != 0
            && self.preemptible.contains(name)
            && super::lds_link::reach(machine, reloc.rtype, false, noted, reloc.addend)
                == super::lds_link::Reach::Refused
    }

    /// Whether `reloc` takes only an import's address, which its GOT slot
    /// holds: a GOT form, the aarch64 address pair, or an x86-64 `lea`.
    fn takes_slot_address(&self, reloc: &NativeReloc, patch_offset: usize) -> bool {
        is_got_reloc(self.machine, reloc.rtype)
            || match self.machine {
                NativeMachine::X86_64 => {
                    reloc.rtype == R_X86_64_PC32
                        && reloc.addend == -4
                        && crate::c5::codegen::x86_64_lea_rip(&self.text, patch_offset)
                }
                NativeMachine::Aarch64 => {
                    reloc.addend == 0
                        && matches!(
                            reloc.rtype,
                            R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
                        )
                }
            }
    }

    /// Route a reference [`Self::preempts`] to a call stub or a loader-filled slot.
    fn admit_preempted(&mut self, sym: &'a NativeSymbol, reloc: &NativeReloc, patch_offset: usize) {
        let import_index = self.record_import(sym.name.as_str());
        self.pending_imports.push(PendingImportReloc {
            text_offset: patch_offset as u64,
            import_index,
            rtype: reloc.rtype,
            addend: reloc.addend,
            anchor: reloc.addend,
            target_section: NativeSymSection::Undef,
            slot_load: !is_branch_reloc(self.machine, reloc.rtype),
            sym_name: None,
        });
    }

    /// An x86-64 GOT reference is relaxed to a direct one where the link
    /// defines the symbol and the instruction has a direct form. A symbol
    /// the link defines, or holds as an absolute value, whose instruction
    /// has none gets an 8-byte `.data` slot holding its address, as does
    /// an unresolved weak symbol no zero rewrite reaches, and as does an
    /// unwind table's personality routine the link defines, which ld64
    /// gives a GOT entry. The slot is resolved like a pointer initializer,
    /// so a PIE takes an `R_X86_64_RELATIVE` for it. Imports read the
    /// writer's GOT.
    fn allocate_got_slots(&mut self) {
        let objs = self.objs;
        let mut slot_of = BTreeMap::new();
        let first = align_usize(self.data.len(), 8) as u64;
        for (i, obj) in objs.iter().enumerate() {
            let resolver = self.resolver_calls(obj);
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            for reloc in super::comdat::live(&obj.text_relocs, &gone) {
                if !is_got_reloc(self.machine, reloc.rtype)
                    || resolver.calls.contains(&reloc.offset)
                {
                    continue;
                }
                let Some(sym) = obj.symbols.get(reloc.sym_idx) else {
                    continue;
                };
                let field = self.text_map[i].at(reloc.offset) as usize;
                if self.preempts(sym, reloc.rtype) || !self.needs_got_slot(sym, reloc.rtype, field)
                {
                    continue;
                }
                let slot = self.data_slot(&mut slot_of, i, (reloc.sym_idx, 0));
                self.got_slot_sites.insert((i, reloc.offset), slot);
            }
        }
        for (i, obj) in objs.iter().enumerate() {
            let personalities = (obj.compact_unwind.iter().filter_map(|e| e.personality)).chain(
                (obj.eh_frame.iter().flat_map(|t| &t.fields))
                    .filter(|f| f.got)
                    .map(|f| f.target),
            );
            for target in personalities {
                if obj.symbols.get(target.0).is_some_and(|s| self.defines(s)) {
                    let slot = self.data_slot(&mut slot_of, i, target);
                    self.unwind_slots.insert((i, target), slot);
                }
            }
        }
        for (i, obj) in objs.iter().enumerate() {
            let streams = [
                (&obj.data_relocs, SectionFamily::Data, &self.rw_map[i]),
                (&obj.relro_relocs, SectionFamily::RelRo, &self.relro_map[i]),
            ];
            let mut fields = Vec::new();
            for (relocs, family, map) in streams {
                let gone = self.comdats.displaced(i, family);
                for r in super::comdat::live(relocs, &gone) {
                    if is_data_got_reloc(self.machine, r.rtype) {
                        let in_slot = (self.machine == NativeMachine::Aarch64) as i64 * r.addend;
                        fields.push((map.at(r.offset), (r.sym_idx, in_slot)));
                    }
                }
            }
            for (field, target) in fields {
                let slot = self.data_slot(&mut slot_of, i, target);
                self.got_data_sites.insert(field, slot);
            }
        }
        if self.got_slot_relocs.is_empty() {
            return;
        }
        self.section_map.data.push(SectionContribution {
            input: None,
            name: ".got".to_string(),
            offset: first,
            size: self.data.len() as u64 - first,
        });
        if self.bss_size > 0 {
            align_up(
                &mut self.data,
                crate::c5::layout::bss_image_align(self.data_align),
            );
        }
    }

    /// The `.data` slot holding `symbol + addend` of `unit`: one per global
    /// for the link, one per local in its unit.
    fn data_slot(
        &mut self,
        slot_of: &mut BTreeMap<(usize, usize, &'a str, i64), u64>,
        unit: usize,
        (sym_idx, addend): SymRef,
    ) -> u64 {
        let objs = self.objs;
        let sym = &objs[unit].symbols[sym_idx];
        let key = if sym.binding == 0 {
            (unit, sym_idx, "", addend)
        } else {
            (usize::MAX, usize::MAX, sym.name.as_str(), addend)
        };
        *slot_of.entry(key).or_insert_with(|| {
            align_up(&mut self.data, 8);
            let slot = self.data.len() as u64;
            self.data.resize(self.data.len() + 8, 0);
            self.got_slot_relocs.push((unit, (sym_idx, addend), slot));
            slot
        })
    }

    /// Whether some unit defines `sym` or holds it as an absolute value.
    fn defines(&self, sym: &NativeSymbol) -> bool {
        match sym.section {
            NativeSymSection::Undef | NativeSymSection::Common => {
                let name = sym.name.as_str();
                self.defined.contains_key(name) || self.absolute_defined.contains_key(name)
            }
            NativeSymSection::Text
            | NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss
            | NativeSymSection::Abs => true,
            _ => false,
        }
    }

    /// The Mach-O inputs' unwind tables against the merged streams: each
    /// function, LSDA and `__eh_frame` target at its merged offset, each
    /// personality routine through its slot. An entry and an FDE describe
    /// their own unit's copy of a function, whichever copy the name binds.
    fn place_unwind_tables(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            for e in &obj.compact_unwind {
                let personality = e.personality.map(|r| self.pointer_slot(i, r)).transpose()?;
                let lsda = match e.lsda.map(|r| self.unwind_target(i, r)).transpose()? {
                    None => None,
                    Some(EhFrameTarget::Data { offset, .. }) => Some(offset),
                    Some(_) => {
                        return Err(link_err(
                            Code::MALFORMED_INPUT,
                            MODULE,
                            &format!(
                                "{}: a compact unwind entry's LSDA lies outside the data",
                                obj.source
                            ),
                        ));
                    }
                };
                self.compact_unwind.push(CompactUnwind {
                    text_offset: self.text_map[i].at(e.text_offset),
                    encoding: e.encoding,
                    personality,
                    lsda,
                });
            }
            let Some(table) = &obj.eh_frame else {
                continue;
            };
            let mut fields = Vec::with_capacity(table.fields.len());
            // The first field at each offset: an FDE's initial location is one.
            let mut field_at = HashMap::with_capacity(table.fields.len());
            for f in &table.fields {
                let target = if f.got {
                    EhFrameTarget::Slot(self.pointer_slot(i, f.target)?)
                } else {
                    self.unwind_target(i, f.target)?
                };
                field_at.entry(f.offset).or_insert(target);
                fields.push(EhFrameField {
                    offset: f.offset,
                    width: f.width,
                    target,
                });
            }
            let mut fdes = Vec::with_capacity(table.fdes.len());
            for &fde in &table.fdes {
                let Some(&EhFrameTarget::Text(text)) = field_at.get(&(fde + 8)) else {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "{}: the `__eh_frame` FDE at offset {fde:#x} describes no code",
                            obj.source
                        ),
                    ));
                };
                fdes.push((fde, text));
            }
            self.eh_frame.push(EhFrameBlock {
                bytes: table.bytes.clone(),
                fields,
                fdes,
            });
        }
        Ok(())
    }

    /// Each COFF input's `RUNTIME_FUNCTION` at its function's merged offsets,
    /// but a displaced COMDAT copy's; arm64's end is in its unwind data.
    fn place_pe_unwind(&mut self) -> Result<(), C5Error> {
        use super::object::PeUnwindData;
        use crate::c5::codegen::{PeUnwindRange, PeUnwindRef};
        let objs = self.objs;
        let mut placed = Vec::new();
        for (i, obj) in objs.iter().enumerate() {
            let bad = |what: &str| {
                link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!("{}: a `.pdata` entry {what}", obj.source),
                )
            };
            let text = |(idx, addend): SymRef| -> Result<u64, C5Error> {
                let sym = unwind_symbol(obj, idx)?;
                if sym.section != NativeSymSection::Text {
                    return Err(bad(&format!("names `{}`, which is not code", sym.name)));
                }
                Ok((self.text_map[i].at(sym.value) as i64 + addend) as u64)
            };
            for e in &obj.pe_unwind {
                let begin_sym = unwind_symbol(obj, e.begin.0)?;
                if (begin_sym.input_section).is_some_and(|k| self.comdats.dropped.contains(&(i, k)))
                {
                    continue;
                }
                let begin = text(e.begin)?;
                let (data, length) = match e.data {
                    PeUnwindData::Packed(word) => {
                        (PeUnwindRef::Packed(word), ((word >> 2) & 0x7FF) * 4)
                    }
                    PeUnwindData::Info((idx, addend)) => {
                        let sym = unwind_symbol(obj, idx)?;
                        let at = self
                            .symbol_offset(i, sym)
                            .filter(|_| {
                                matches!(
                                    sym.section,
                                    NativeSymSection::RoData | NativeSymSection::RelRo
                                )
                            })
                            .ok_or_else(|| {
                                bad(&format!(
                                    "names `{}`, which is not read-only data",
                                    sym.name
                                ))
                            })? as i64
                            + addend;
                        let word = (self.data.get(at as usize..at as usize + 4))
                            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                            .ok_or_else(|| bad("names unwind data past the merged data"))?;
                        (PeUnwindRef::Info(at as u64), (word & 0x3_FFFF) * 4)
                    }
                };
                let end = match e.end {
                    Some(end) => text(end)?,
                    None => begin + length as u64,
                };
                if end < begin || end as usize > self.text.len() {
                    return Err(bad("ends past the image's code"));
                }
                placed.push(PeUnwindRange { begin, end, data });
            }
        }
        self.pe_unwind = placed;
        Ok(())
    }

    /// The slot `allocate_got_slots` gave a routine the link defines, else
    /// the import's.
    fn pointer_slot(&mut self, unit: usize, target: SymRef) -> Result<PointerSlot, C5Error> {
        if let Some(&slot) = self.unwind_slots.get(&(unit, target)) {
            return Ok(PointerSlot::Data(slot));
        }
        let objs = self.objs;
        let sym = unwind_symbol(&objs[unit], target.0)?;
        let name = sym.name.as_str();
        let routed = self.is_routed_import(name);
        let shlib_exported = self.shlib_exports.contains(name);
        if !routed && !shlib_exported && !self.allow_undefined {
            return Err(link_err(
                Code::UNDEFINED_SYMBOL,
                MODULE,
                &format!("undefined reference to `{name}` (unwind table personality routine)"),
            ));
        }
        if target.1 != 0 {
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "unwind table names imported `{name}` with addend {}; an import's slot \
                     holds the symbol alone",
                    target.1
                ),
            ));
        }
        Ok(PointerSlot::Import(self.bind_import(sym, routed)))
    }

    /// Where `symbol + addend` of `unit` lies in the merged streams.
    fn unwind_target(
        &self,
        unit: usize,
        (sym_idx, addend): SymRef,
    ) -> Result<EhFrameTarget, C5Error> {
        let objs = self.objs;
        let sym = unwind_symbol(&objs[unit], sym_idx)?;
        let (section, value) = match sym.section {
            NativeSymSection::Undef | NativeSymSection::Common => {
                let d = self.defined.get(sym.name.as_str()).ok_or_else(|| {
                    link_err(
                        Code::UNDEFINED_SYMBOL,
                        MODULE,
                        &format!("undefined reference to `{}` (unwind table)", sym.name),
                    )
                })?;
                (d.section, d.value)
            }
            _ => {
                let value = self.symbol_offset(unit, sym).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "{}: an unwind table names `{}`, which no merged stream holds",
                            objs[unit].source, sym.name
                        ),
                    )
                })?;
                (sym.section, value)
            }
        };
        Ok(
            match merged_target(section, value as i64, addend, self.data.len())? {
                MergedTarget::Text(t) => EhFrameTarget::Text(t as u64),
                MergedTarget::Data(d) => EhFrameTarget::Data {
                    offset: d as u64,
                    anchor: (d - addend) as u64,
                },
            },
        )
    }

    /// Whether the GOT reference at `field` to `sym` reads a slot this
    /// link provides; see [`Self::allocate_got_slots`].
    fn needs_got_slot(&self, sym: &NativeSymbol, rtype: u32, field: usize) -> bool {
        let name = sym.name.as_str();
        let section = sym.reference_section();
        let defined = match section {
            NativeSymSection::Text
            | NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss
            | NativeSymSection::Common => true,
            NativeSymSection::Undef => self.defined.get(name).is_some_and(|d| {
                !matches!(
                    d.section,
                    NativeSymSection::Got | NativeSymSection::ImageBase | NativeSymSection::Tls
                )
            }),
            _ => false,
        };
        let absolute = section == NativeSymSection::Abs
            || (section == NativeSymSection::Undef
                && !self.defined.contains_key(name)
                && self.absolute_defined.contains_key(name));
        // An aarch64 pair to a defined symbol relaxes to `adrp` + `add`,
        // which no page reaches for an absolute value.
        if self.machine == NativeMachine::Aarch64 {
            return absolute;
        }
        let how = got_relax::got_use(&self.text, field, rtype);
        if defined {
            return how == got_relax::GotUse::Operand;
        }
        if absolute {
            return true;
        }
        let unresolved_weak = sym.binding == 2
            && self.weak_undefined_is_zero
            && section == NativeSymSection::Undef
            && !self.defined.contains_key(name)
            && !self.data_binding_locals.contains(name)
            && !self.shlib_data_exports.contains(name)
            && !self.is_routed_import(name)
            && !self.shlib_exports.contains(name);
        // `resolve_weak_undef_to_zero` turns a REX `mov` into `mov $0`.
        let zero_rewrite = how == got_relax::GotUse::Load
            && field
                .checked_sub(3)
                .and_then(|i| self.text.get(i))
                .is_some_and(|b| (0x40..=0x4f).contains(b));
        unresolved_weak && !zero_rewrite
    }

    /// Whether any unit routes `name` to a dylib. A binding map keys an
    /// entry by the host symbol, which on Mach-O is the name's Mach-O
    /// spelling; test both so a reference from a foreign object matches.
    /// The import is still recorded under the reference's own name -- the
    /// per-format writer spells it.
    fn is_routed_import(&self, name: &str) -> bool {
        self.routed_import_names.contains(name)
            || (self.routed_import_names).contains(&*crate::c5::mach_o_name::spelling(name))
    }

    fn record_import(&mut self, name: &'a str) -> usize {
        if let Some(&i) = self.import_idx_for_name.get(name) {
            return i;
        }
        let i = self.imports.len();
        self.imports.push(name.to_string());
        self.import_idx_for_name.insert(name, i);
        i
    }

    /// A PE image's exports and `/INCLUDE:` names name definitions, as
    /// link.exe requires: an export, the target of one under another name,
    /// or an included name that nothing in the link defines or imports is
    /// undefined. A forwarder names another DLL.
    fn require_pe_exports_defined(&mut self) {
        let objs = self.objs;
        for obj in objs {
            let targets = (obj.export_aliases.iter())
                .filter(|a| !a.target.contains('.'))
                .map(|a| &a.target);
            let named = (obj.exports.iter().chain(targets).map(|n| (n, "an export")))
                .chain(obj.includes.iter().map(|n| (n, "an `/INCLUDE`")));
            for (name, what) in named {
                if !self.defined.contains_key(name.as_str())
                    && !self.shlib_exports.contains(name.as_str())
                {
                    self.note_undefined_at(name, &format!(" ({what} of {})", obj.source));
                }
            }
        }
    }

    /// Record a reference to the undefined `name`, left unpatched.
    fn note_undefined_at(&mut self, name: &str, site: &str) {
        let order = self.undefined.len();
        (self.undefined)
            .entry(name.to_string())
            .or_insert_with(|| (order, site.to_string()));
    }

    /// One diagnostic per undefined name, then `err`.
    fn undefined_error(&mut self, err: Option<C5Error>) -> Option<C5Error> {
        let mut names: Vec<_> = core::mem::take(&mut self.undefined).into_iter().collect();
        names.sort_by_key(|(_, (order, _))| *order);
        let mut diags: Vec<_> = (names.into_iter())
            .flat_map(|(name, (_, site))| {
                let msg = format!("undefined reference to `{name}`{site}");
                link_err(Code::UNDEFINED_SYMBOL, MODULE, &msg).into_diagnostics()
            })
            .collect();
        if diags.is_empty() {
            return err;
        }
        diags.extend(err.into_iter().flat_map(C5Error::into_diagnostics));
        Some(C5Error::Compile(diags))
    }

    /// Walk each unit's `text_relocs`, resolve each against the merged
    /// symbol table, and apply the patch in `text` at the unit's base
    /// plus the site offset, or park it for the writer.
    fn resolve_text_relocs(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            let origin = RelocOrigin::in_object(obj, SectionFamily::Text);
            // badc's own objects state each local-exec site twice, as a
            // relocation for other linkers and as a note fixup, which
            // `resolve_tls_fixups` applies; on aarch64 a fixup covers the
            // `add` pair.
            let pair = self.machine == NativeMachine::Aarch64;
            let noted: BTreeSet<u64> = obj
                .elf_tpoff_fixups
                .iter()
                .flat_map(|&(off, _)| core::iter::once(off).chain(pair.then_some(off + 4)))
                .collect();
            let resolver = self.resolver_calls(obj);
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            for reloc in super::comdat::live(&obj.text_relocs, &gone) {
                if resolver.calls.contains(&reloc.offset) {
                    continue;
                }
                let sym = obj.symbols.get(reloc.sym_idx).ok_or_else(|| {
                    internal_err(MODULE, &format!(
                        "link_native_objects: object {i} reloc references symbol index {} out of \
                         range ({} symbols)",
                        reloc.sym_idx,
                        obj.symbols.len(),
                    ))
                })?;
                let patch_offset = self.text_map[i].at(reloc.offset) as usize;
                let tls = match self.machine {
                    NativeMachine::X86_64 => x86_64_is_tls(reloc.rtype),
                    NativeMachine::Aarch64 => aarch64_is_tls(reloc.rtype),
                };
                if tls {
                    if !noted.contains(&reloc.offset) {
                        let site = origin.at(
                            self.machine,
                            reloc.rtype,
                            origin.symbol_name(sym),
                            reloc.offset,
                        );
                        self.apply_tls_reloc(i, sym, reloc, patch_offset, &site, &resolver)?;
                    }
                    continue;
                }
                if self.preempts(sym, reloc.rtype) {
                    self.admit_preempted(sym, reloc, patch_offset);
                    continue;
                }
                if self.refuses_preempted(sym, reloc) {
                    let name = origin.symbol_name(sym);
                    let site = origin.at(self.machine, reloc.rtype, name, reloc.offset);
                    return Err(site.preempted_in_shared());
                }
                let sym_section = self.reference_section(i, sym);
                if let Some(&slot) = self.got_slot_sites.get(&(i, reloc.offset)) {
                    let site = origin.at(
                        self.machine,
                        reloc.rtype,
                        origin.symbol_name(sym),
                        reloc.offset,
                    );
                    // `G + A` is the slot's distance from the GOT base.
                    let to_slot = NativeReloc {
                        rtype: match (self.machine, reloc.rtype) {
                            (NativeMachine::X86_64, R_X86_64_GOT64) => R_X86_64_GOTOFF64,
                            (NativeMachine::X86_64, _) => R_X86_64_PC32,
                            (NativeMachine::Aarch64, R_AARCH64_ADR_GOT_PAGE) => {
                                R_AARCH64_ADR_PREL_PG_HI21
                            }
                            (NativeMachine::Aarch64, _) => R_AARCH64_LDST64_ABS_LO12_NC,
                        },
                        ..*reloc
                    };
                    let target = slot as i64 + reloc.addend;
                    park_data_ref(
                        &mut self.pending_imports,
                        patch_offset,
                        &to_slot,
                        (target, slot as i64),
                        &site,
                    )?;
                    continue;
                }
                let resolved_here = !matches!(sym_section, NativeSymSection::Undef)
                    || self.defined.contains_key(sym.name.as_str());
                let relaxed = self.relax_got_reference(reloc, patch_offset, resolved_here);
                let reloc = relaxed.as_ref().unwrap_or(reloc);
                let patch_offset = self.text_map[i].at(reloc.offset) as usize;
                let site = origin.at(
                    self.machine,
                    reloc.rtype,
                    origin.symbol_name(sym),
                    reloc.offset,
                );
                self.resolve_text_reloc(i, sym, sym_section, reloc, patch_offset, &site)?;
            }
        }
        Ok(())
    }

    /// A GOT reference whose symbol this link defines needs no
    /// indirection, so it relaxes to a direct reference: the aarch64
    /// `adrp :got:` + `ldr` pair becomes ADR_PREL / ADD_ABS with the
    /// `ldr` rewritten back to the `add` it came from, and an x86_64
    /// load, call or jump through the slot takes its direct form
    /// ([`got_relax`]) resolved as a PC32; any other x86_64 instruction
    /// was given a slot. A reference the link cannot resolve keeps the GOT:
    /// the slot is where the loader writes the symbol's address, and
    /// the relaxed form would instead materialize an address inside
    /// this image -- for an import, its call stub.
    fn relax_got_reference(
        &mut self,
        reloc: &NativeReloc,
        patch_offset: usize,
        resolved_here: bool,
    ) -> Option<NativeReloc> {
        if !resolved_here {
            return None;
        }
        if reloc.rtype == R_AARCH64_ADR_GOT_PAGE || reloc.rtype == R_AARCH64_LD64_GOT_LO12_NC {
            if reloc.rtype == R_AARCH64_LD64_GOT_LO12_NC
                && !got_relax::a64_ldr_to_add(&mut self.text, patch_offset)
            {
                return None;
            }
            return Some(NativeReloc {
                rtype: if reloc.rtype == R_AARCH64_ADR_GOT_PAGE {
                    R_AARCH64_ADR_PREL_PG_HI21
                } else {
                    R_AARCH64_ADD_ABS_LO12_NC
                },
                ..*reloc
            });
        }
        if self.machine == NativeMachine::X86_64 && is_x86_64_got_pcrel(reloc.rtype) {
            let how = got_relax::got_use(&self.text, patch_offset, reloc.rtype);
            let field = got_relax::relax(&mut self.text, patch_offset, how)?;
            return Some(NativeReloc {
                rtype: R_X86_64_PC32,
                offset: reloc.offset + field as u64 - patch_offset as u64,
                ..*reloc
            });
        }
        None
    }

    fn resolve_text_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        sym_section: NativeSymSection,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        // `GOT + A - P` (x86-64 psABI) names the GOT base whatever the
        // symbol; the assemblers emit it against the base's name.
        if self.machine == NativeMachine::X86_64
            && matches!(reloc.rtype, R_X86_64_GOTPC32 | R_X86_64_GOTPC64)
        {
            return park_section_ref(
                &mut self.pending_imports,
                patch_offset,
                reloc,
                (reloc.addend, reloc.addend),
                NativeSymSection::Got,
                site,
            );
        }
        if let Some(at) = (sym_section == sym.section)
            .then(|| self.symbol_offset(unit, sym))
            .flatten()
        {
            return self.place_target(patch_offset, reloc, (sym_section, at as i64), site);
        }
        match sym_section {
            NativeSymSection::Undef => {
                self.resolve_undefined_text_reloc(unit, sym, reloc, patch_offset, site)
            }
            NativeSymSection::Abs => {
                // `S + A` is a link-time constant, so the field takes it
                // here: no image base is involved and the value survives
                // a load-time slide unchanged.
                apply_absolute_reloc(
                    &mut self.text,
                    patch_offset,
                    sym.value as i64 + reloc.addend,
                    site,
                )
            }
            NativeSymSection::Common => {
                // C99 6.9.2 tentative definition: `coalesce_commons`
                // gave this name a `.bss` slot, so the merged table
                // already answers where it lands.
                let def = *self.defined.get(sym.name.as_str()).ok_or_else(|| {
                    internal_err(MODULE, &format!(
                        "link_native_objects: SHN_COMMON `{}` not coalesced (internal: coalesce_commons missed it)",
                        sym.name,
                    ))
                })?;
                self.place_target(patch_offset, reloc, (def.section, def.value as i64), site)
            }
            NativeSymSection::Tls => Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "reloc against `_Thread_local` symbol `{}` -- \
                 native-linker TLS lowering not yet wired",
                    sym.name,
                ),
            )),
            // `.rela.text` shouldn't target a DWARF section symbol; the
            // producer routes those through `.rela.debug_info` /
            // `.rela.debug_line` instead. No input symbol carries the
            // GOT section or the image base.
            NativeSymSection::DebugAbbrev
            | NativeSymSection::DebugLine
            | NativeSymSection::DebugStr
            | NativeSymSection::DebugInfo
            | NativeSymSection::DebugOther(_)
            | NativeSymSection::Got
            | NativeSymSection::ImageBase
            | NativeSymSection::Text
            | NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss => Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("`.rela.text` reloc targets {:?} symbol", sym.section,),
            )),
        }
    }

    /// A reference this unit leaves undefined: a cross-unit reference
    /// to a definition, an absolute constant, or an import.
    fn resolve_undefined_text_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        let def = self.defined.get(sym.name.as_str()).copied();
        if let Some(section @ (NativeSymSection::Got | NativeSymSection::ImageBase)) =
            def.map(|d| d.section)
        {
            // The image writer places the GOT and the image base.
            return park_section_ref(
                &mut self.pending_imports,
                patch_offset,
                reloc,
                (reloc.addend, reloc.addend),
                section,
                site,
            );
        }
        if let Some(def) = def {
            // Text-section targets can be patched in place because the
            // text segment's vmaddr is anchored before the merge runs;
            // data / bss targets depend on the final-image writer's
            // `.text`-to-`.data` gap, so they park through the same
            // path that local data refs use.
            if merged_target(def.section, 0, 0, 0).is_err() {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "defined entry for `{}` has non-progbits \
                     section {:?}",
                        sym.name, def.section,
                    ),
                ));
            }
            return self.place_target(patch_offset, reloc, (def.section, def.value as i64), site);
        }
        if let Some(&value) = self.absolute_defined.get(sym.name.as_str()) {
            if self.guard_cf.is_some() && GuardTableSymbol::named(&sym.name).is_some() {
                return Err(site.unsupported());
            }
            return apply_absolute_reloc(&mut self.text, patch_offset, value + reloc.addend, site);
        }
        if sym.name.is_empty() {
            // Every reloc the writer emits points at a named symbol.
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "reloc at object {unit} offset 0x{:x} points at \
                 unnamed UNDEF symbol",
                    reloc.offset,
                ),
            ));
        }
        self.admit_import(sym, reloc, patch_offset)
    }

    /// A reference the link set does not supply. STB_WEAK UNDEF entries
    /// with dylib routing are libc imports the dynamic linker resolves
    /// at load time; an unrouted weak reference resolves to address 0,
    /// as ELF leaves it, so the `if (fn) fn();` guard idiom skips the
    /// call -- unless a `-l` shared library exports the name, in which
    /// case it binds like a strong one, as a system linker binds it. A
    /// STB_GLOBAL UNDEF is an error, except under `allow_undefined` (a
    /// shared library), where it is a load-time import the host
    /// resolves through the `dlopen` global scope, or where a shared
    /// library or a binding supplies it.
    fn admit_import(
        &mut self,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
    ) -> Result<(), C5Error> {
        let name = sym.name.as_str();
        // A `#pragma binding(data ...)` local and a shared library's
        // data object are data imports: the reference reaches the object
        // through the GOT, never a PLT stub.
        let is_data_binding =
            self.data_binding_locals.contains(name) || self.shlib_data_exports.contains(name);
        // A site wanting the symbol's address takes no call stub -- a
        // stub is code. The relocation kind is the reference
        // toolchain's discriminator and survives here because an
        // unresolvable GOT reference stays unrelaxed; the note covers
        // the forms it does not classify, the aarch64 page-relative
        // pair that extern data and a function's address share. The
        // note names the symbol rather than the site, and one unit's
        // address-of puts an imported function there, so a branch
        // keeps its stub whatever the note says of the name.
        let slot_load = is_data_binding
            || is_got_reloc(self.machine, reloc.rtype)
            || self.slot_reads.contains(&(patch_offset as u64))
            || (!is_branch_reloc(self.machine, reloc.rtype)
                && self.extern_data_names.contains(name));
        if slot_load
            && !is_branch_reloc(self.machine, reloc.rtype)
            && !self.takes_slot_address(reloc, patch_offset)
        {
            let rtype = match self.machine {
                NativeMachine::X86_64 => x86_64_reloc_desc(reloc.rtype),
                NativeMachine::Aarch64 => aarch64_reloc_desc(reloc.rtype),
            };
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "`{name}` is an imported object the image reaches only through its GOT \
                     slot, which stands in for its address alone; the reference through \
                     {rtype} uses it in place or at an offset"
                ),
            ));
        }
        let routed = self.is_routed_import(name);
        let shlib_exported = self.shlib_exports.contains(name);
        if shlib_exported && !routed {
            self.refuse_library_thread_local(name)?;
        }
        let unresolved_weak = sym.binding == 2 && !is_data_binding && !routed && !shlib_exported;
        if unresolved_weak && !self.weak_undefined_is_zero && !self.allow_undefined {
            self.note_undefined_at(&sym.name, "");
            return Ok(());
        }
        if unresolved_weak && self.weak_undefined_is_zero {
            // A distance from the GOT base takes address 0 for the
            // symbol; the site's guard skips it.
            if is_x86_64_got_distance(self.machine, reloc.rtype) {
                self.pending_imports.push(PendingImportReloc {
                    text_offset: patch_offset as u64,
                    import_index: usize::MAX,
                    rtype: reloc.rtype,
                    addend: reloc.addend,
                    anchor: reloc.addend,
                    target_section: NativeSymSection::Abs,
                    slot_load: false,
                    sym_name: Some(name.into()),
                });
                return Ok(());
            }
            return resolve_weak_undef_to_zero(
                self.machine,
                &mut self.text,
                patch_offset,
                reloc,
                &sym.name,
            );
        }
        // Dylib routing names a symbol, not a unit: once any unit's
        // binding map places the name in a dylib, every reference to it
        // in the link is that import. A foreign object (a Mach-O
        // archive member) states no routing of its own and reaches its
        // libc through this.
        if sym.binding == 1
            && !self.allow_undefined
            && !is_data_binding
            && !shlib_exported
            && !routed
        {
            self.note_undefined_at(&sym.name, "");
            return Ok(());
        }
        let idx = self.bind_import(sym, routed);
        if is_branch_reloc(self.machine, reloc.rtype) {
            self.branch_imports.insert(idx);
        } else if self.extern_data_names.contains(name) {
            self.object_imports.insert(idx);
        }
        self.pending_imports.push(PendingImportReloc {
            text_offset: patch_offset as u64,
            import_index: idx,
            rtype: reloc.rtype,
            addend: reloc.addend,
            anchor: reloc.addend,
            target_section: NativeSymSection::Undef,
            slot_load,
            sym_name: None,
        });
        Ok(())
    }

    /// Record admitted `sym` as an import. A global UNDEF admitted has no
    /// dylib routing; it is marked flat so the writer emits a load-time
    /// flat-namespace import. A weak one admitted through a shared
    /// library's export, or (Mach-O) under `allow_undefined`, needs the same
    /// marking; a routed weak carries its own dylib assignment.
    fn bind_import(&mut self, sym: &'a NativeSymbol, routed: bool) -> usize {
        if sym.binding == 1 || (sym.binding == 2 && !routed) {
            self.flat_imports.insert(sym.name.clone());
        }
        self.record_import(sym.name.as_str())
    }

    /// Reserve an AArch64 branch island in `self.text` holding up to `slots`
    /// 12-byte veneers, filled with `nop` instructions.
    fn reserve_branch_island(&mut self, slots: usize) {
        if slots == 0 {
            return;
        }
        align_up(&mut self.text, 4);
        let start = self.text.len();
        let bytes = slots * AARCH64_VENEER_SIZE;
        let padded = (bytes + 15) & !15;
        self.text.reserve(padded);
        for _ in 0..(padded / 4) {
            self.text.extend_from_slice(&AARCH64_NOP_BYTES);
        }
        self.branch_islands.push(Aarch64BranchIsland {
            start,
            cursor: start,
            end: start + bytes,
            veneers: BTreeMap::new(),
        });
    }

    /// Apply or park a text relocation: `S + A`, `S` the anchor a parked one takes.
    fn place_target(
        &mut self,
        patch_offset: usize,
        reloc: &NativeReloc,
        (section, value): (NativeSymSection, i64),
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        let target = merged_target(section, value, reloc.addend, self.data.len())?;
        let (MergedTarget::Text(anchor) | MergedTarget::Data(anchor)) =
            merged_target(section, value, 0, self.data.len())?;
        resolve_merged_target(
            &mut self.text,
            &mut self.branch_islands,
            &mut self.pending_imports,
            &mut self.applied_text_relocs,
            patch_offset,
            reloc,
            (target, anchor),
            site,
        )
    }

    /// Each unit's `elf_tpoff_fixups` marks the instruction holding a
    /// TLS variable's offset immediate; the per-unit emit baked a
    /// single-unit default (or a 0 placeholder for an extern access),
    /// so each is re-resolved against the merged layout. The
    /// immediate's bias depends on the access model:
    ///   * x86_64 (Linux variant-2) places the block below the thread
    ///     pointer at `tp - roundup(memsz, align)`, `align` being the
    ///     writer's PT_TLS `p_align`, so the access computes `TP +
    ///     (merged_offset - roundup(merged_size, align))`.
    ///   * aarch64 Linux (variant-1) places the block above the thread
    ///     pointer after the 16-byte TCB, rounded up to `align`, so
    ///     `imm = roundup(16, align) + merged_offset` baked into an
    ///     `add` pair.
    ///   * Windows (both arches) reaches the block through the TEB's
    ///     TLS array (`r10`/`x16 = tls_array[_tls_index]`), so the
    ///     register already holds the module's block base and the
    ///     immediate is `merged_offset` with no bias (an x86_64 `lea`
    ///     disp32, an aarch64 `add` pair).
    /// `machine` does not separate the Windows and ELF models; the
    /// Windows TEB sequence always records a `_tls_index` fixup, so an
    /// object carrying any such fixup uses the Windows no-bias offset.
    fn resolve_tls_fixups(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            let win_teb = self.teb_tls(i);
            if self.shared
                && !win_teb
                && let Some((text_off, _)) = obj.elf_tpoff_fixups.first()
            {
                let at = super::object::locate_reloc(&obj.source, ".text", *text_off);
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "{at}: a local-exec thread-local access cannot be used when making a \
                         shared object; recompile with -fPIC"
                    ),
                ));
            }
            for (text_off, target) in &obj.elf_tpoff_fixups {
                let merged_offset = match target {
                    ElfTpoffTarget::Local(off) => self.unit_tls_offset(i, *off),
                    ElfTpoffTarget::Extern(name) => {
                        match self.tls_symbol_offsets.get(name.as_str()) {
                            Some(o) => *o,
                            // These forms reach the image's own block only.
                            None => {
                                let lib = self.library_thread_local(name)?;
                                let at =
                                    super::object::locate_reloc(&obj.source, ".text", *text_off);
                                return Err(link_err(
                                    Code::RELOCATION,
                                    MODULE,
                                    &format!(
                                        "{at}: `{name}` is a thread-local of shared library \
                                         `{}`, and this access reaches only the image's own \
                                         thread-locals",
                                        lib.soname,
                                    ),
                                ));
                            }
                        }
                    }
                };
                let patch = self.text_map[i].at(*text_off) as usize;
                if patch + 4 > self.text.len() {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!("TLS fixup offset 0x{text_off:x} out of range in object {i}",),
                    ));
                }
                match self.machine {
                    NativeMachine::X86_64 => {
                        // Windows: the `lea` adds disp32 to the TEB block
                        // base, so disp32 = merged_offset (no bias). Linux
                        // variant-2: the block sits below the thread
                        // pointer, so the `add` takes the negative TPOFF
                        // `merged_offset - merged_size`.
                        let value = if win_teb {
                            if merged_offset > i32::MAX as u64 {
                                return Err(link_err(
                                    Code::RELOCATION,
                                    MODULE,
                                    &format!(
                                        "TLS offset 0x{merged_offset:x} exceeds the \
                                     i32 immediate",
                                    ),
                                ));
                            }
                            merged_offset as i64
                        } else {
                            self.tp_offset(merged_offset)
                        };
                        self.text[patch..patch + 4].copy_from_slice(&(value as i32).to_le_bytes());
                    }
                    NativeMachine::Aarch64 => {
                        let tpoff = if win_teb {
                            merged_offset
                        } else {
                            self.tp_offset(merged_offset) as u64
                        };
                        if tpoff >= (1 << 24) {
                            return Err(link_err(
                                Code::RELOCATION,
                                MODULE,
                                &format!(
                                    "TLS TPOFF 0x{tpoff:x} exceeds the \
                                 hi12/lo12 range",
                                ),
                            ));
                        }
                        let patch_imm12 = |text: &mut [u8], at: usize, imm: u32| {
                            let mut insn = u32::from_le_bytes([
                                text[at],
                                text[at + 1],
                                text[at + 2],
                                text[at + 3],
                            ]);
                            insn = (insn & !(0xFFF << 10)) | ((imm & 0xFFF) << 10);
                            text[at..at + 4].copy_from_slice(&insn.to_le_bytes());
                        };
                        {
                            // The `add #hi12, lsl 12` at the fixup and the
                            // `add #lo12` right after it: the variant-1
                            // local-exec pair, or the TEB sequence's last two.
                            if patch + 8 > self.text.len() {
                                return Err(link_err(
                                    Code::MALFORMED_INPUT,
                                    MODULE,
                                    &format!(
                                        "TLS fixup offset 0x{text_off:x} out of \
                                     range in object {i}",
                                    ),
                                ));
                            }
                            patch_imm12(&mut self.text, patch, (tpoff >> 12) as u32);
                            patch_imm12(&mut self.text, patch + 4, (tpoff & 0xFFF) as u32);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// `.rela.data` / relro / `.rela.tdata` entries. Each points at an
    /// 8-byte slot in its own blob whose final value is the runtime VA
    /// of another global; the target resolves to a merged-image offset
    /// and queues for the writer to patch once `data_vaddr` is
    /// committed. A `.rela.tdata` slot resolves the same way; only the
    /// segment the slot lives in differs.
    fn resolve_data_relocs(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            // A relocation site is a blob offset, so it moves with the
            // section that carries it.
            let gone = |family| self.comdats.displaced(i, family);
            let (data, mut relro, tls) = (
                gone(SectionFamily::Data),
                gone(SectionFamily::RelRo),
                gone(SectionFamily::Tdata),
            );
            // The FDEs a displaced group's code took along stay unrelocated.
            for s in obj.sections.iter().filter(|s| s.name == EH_FRAME) {
                relro.extend(displaced_fdes(obj, i, s, &self.comdats));
            }
            relro.sort_unstable();
            let live = super::comdat::live;
            let sited: Vec<(&NativeReloc, u64, bool)> = live(&obj.data_relocs, &data)
                .map(|r| (r, self.rw_map[i].at(r.offset), false))
                .chain(
                    live(&obj.relro_relocs, &relro)
                        .map(|r| (r, self.relro_map[i].at(r.offset), false)),
                )
                .chain(
                    live(&obj.tls_relocs, &tls)
                        .map(|r| (r, self.unit_tls_offset(i, r.offset), true)),
                )
                .collect();
            for (reloc, slot_offset, in_tls) in sited {
                if let Some(&slot) = self.got_data_sites.get(&slot_offset).filter(|_| !in_tls) {
                    let in_field = (self.machine == NativeMachine::X86_64) as i64 * reloc.addend;
                    self.data_pcrel_relocs.push(DataPcRel {
                        slot_offset,
                        target: MergedTarget::Data(slot as i64 + in_field),
                        anchor: MergedTarget::Data(slot as i64),
                        width: 4,
                        image_relative: false,
                        branch26: false,
                    });
                    continue;
                }
                self.resolve_data_reloc(i, obj, reloc, slot_offset, in_tls)?;
            }
        }
        for (unit, (sym_idx, addend), slot) in core::mem::take(&mut self.got_slot_relocs) {
            let reloc = NativeReloc {
                offset: slot,
                sym_idx,
                rtype: match self.machine {
                    NativeMachine::X86_64 => R_X86_64_64,
                    NativeMachine::Aarch64 => R_AARCH64_ABS64,
                },
                addend,
            };
            self.resolve_data_reloc(unit, &objs[unit], &reloc, slot, false)?;
        }
        // Init/fini array slots: each 8-byte slot holds a `.text`
        // function pointer, so it needs the same absolute relocation as
        // a function-pointer data initializer -- an R_*_RELATIVE in the
        // PIE the final-image writer emits.
        let arrays = [
            (Some(self.init_array.0), &self.init_entries),
            (Some(self.fini_array.0), &self.fini_entries),
            (self.tls_callback_array, &self.tls_callbacks),
        ];
        for (start, entries) in arrays {
            for (k, &text_off) in entries.iter().enumerate() {
                self.data_abs_relocs.push(DataAbsReloc {
                    slot_offset: start.unwrap_or_default() + (k * 8) as u64,
                    target: MergedTarget::Text(text_off as i64),
                    anchor: MergedTarget::Text(text_off as i64),
                });
            }
        }
        Ok(())
    }

    fn resolve_data_reloc(
        &mut self,
        unit: usize,
        obj: &'a NativeObject,
        reloc: &NativeReloc,
        slot_offset: u64,
        in_tls: bool,
    ) -> Result<(), C5Error> {
        if reloc.sym_idx >= obj.symbols.len() {
            return Err(internal_err(
                MODULE,
                &format!(
                    "link_native_objects: .rela.data sym_idx {} out of range in object {unit}",
                    reloc.sym_idx,
                ),
            ));
        }
        let sym = &obj.symbols[reloc.sym_idx];
        let section = self.reference_section(unit, sym);
        // A pc-relative slot in the data stream (a switch dispatch
        // table in folded `.rodata`, an assembler `label - .` record in
        // a folded named section): the value is `S + A - P`, deferred
        // to the writer since the text-to-data vaddr gap is unknown
        // here.
        let pcrel_width: Option<u8> =
            match (self.machine, reloc.rtype) {
                (NativeMachine::X86_64, R_X86_64_PC32)
                | (NativeMachine::Aarch64, R_AARCH64_PREL32) => Some(4),
                (NativeMachine::X86_64, R_X86_64_PC64)
                | (NativeMachine::Aarch64, R_AARCH64_PREL64) => Some(8),
                _ => None,
            };
        let slot = match (self.machine, reloc.rtype) {
            _ if reloc.rtype == R_PE_ADDR32NB => Some(DataSlot::ImageRelative),
            (NativeMachine::Aarch64, R_AARCH64_JUMP26 | R_AARCH64_CALL26) => {
                Some(DataSlot::Branch26)
            }
            _ => pcrel_width.map(DataSlot::PcRel),
        };
        if let Some(slot) = slot {
            return self.resolve_data_pcrel(unit, sym, reloc, slot_offset, in_tls, slot);
        }
        // The remaining kinds are the 8-byte absolute pointer
        // initializers.
        let is_abs64 = matches!(
            (self.machine, reloc.rtype),
            (NativeMachine::X86_64, R_X86_64_64) | (NativeMachine::Aarch64, R_AARCH64_ABS64)
        );
        if !is_abs64 {
            let origin = RelocOrigin::in_object(obj, SectionFamily::Data);
            return Err(origin
                .at(
                    self.machine,
                    reloc.rtype,
                    origin.symbol_name(sym),
                    reloc.offset,
                )
                .unsupported());
        }
        // A slot naming an `SHN_ABS` symbol takes `S + A` directly: the
        // value is a link-time constant, so no load-time relocation
        // carries it.
        let abs_value = match section {
            NativeSymSection::Abs => Some(sym.value as i64),
            NativeSymSection::Undef if !self.defined.contains_key(sym.name.as_str()) => {
                self.absolute_defined.get(sym.name.as_str()).copied()
            }
            _ => None,
        };
        if let Some(value) = abs_value {
            if let Some(guard) = self.guard_slot(sym, slot_offset, reloc.addend, in_tls)? {
                self.guard_cf.as_mut().unwrap().slots.push(guard);
            }
            return self.write_data_slot(slot_offset, in_tls, value + reloc.addend, "absolute");
        }
        if !in_tls && sym.binding != 0 && self.preemptible.contains(sym.name.as_str()) {
            let import = self.record_import(sym.name.as_str());
            self.data_import_refs.push(DataImportBind {
                data_offset: slot_offset,
                import,
                addend: reloc.addend,
            });
            return Ok(());
        }
        let resolved_section = match section {
            NativeSymSection::Undef | NativeSymSection::Common => {
                // Common targets were coalesced into `.bss` and join
                // `defined` with section == Bss; the lookup is the same
                // as for an Undef cross-unit reference.
                match self.defined.get(sym.name.as_str()) {
                    Some(d) => d.section,
                    // An unresolved weak reference in a data initializer
                    // takes the absolute value 0 + addend (ELF behavior);
                    // the slot is patched now and no reloc survives. A
                    // name a `-l` shared library exports binds instead,
                    // in the arm below.
                    None if sym.binding == 2
                        && self.weak_undefined_is_zero
                        && !self.is_routed_import(sym.name.as_str())
                        && !self.shlib_exports.contains(sym.name.as_str()) =>
                    {
                        return self.write_data_slot(slot_offset, in_tls, reloc.addend, "weak");
                    }
                    // A data initializer naming an import is left to the PLT pass.
                    None if self.shlib_exports.contains(sym.name.as_str())
                        || self.is_routed_import(sym.name.as_str())
                        || self.import_idx_for_name.contains_key(sym.name.as_str()) =>
                    {
                        if !self.is_routed_import(sym.name.as_str()) {
                            self.refuse_library_thread_local(&sym.name)?;
                        }
                        let idx = self.record_import(sym.name.as_str());
                        self.flat_imports.insert(sym.name.clone());
                        let refs = if in_tls {
                            &mut self.tls_data_import_refs
                        } else {
                            &mut self.data_import_refs
                        };
                        refs.push(DataImportBind {
                            data_offset: slot_offset,
                            import: idx,
                            addend: reloc.addend,
                        });
                        return Ok(());
                    }
                    None => {
                        let site = if in_tls {
                            " (`_Thread_local` initializer)"
                        } else {
                            " (data initializer)"
                        };
                        self.note_undefined_at(&sym.name, site);
                        return Ok(());
                    }
                }
            }
            NativeSymSection::Tls => {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        ".rela.data targets `_Thread_local` symbol `{}` -- \
                     native-linker TLS lowering not yet wired",
                        sym.name,
                    ),
                ));
            }
            other => other,
        };
        // The image base is in neither merged stream; the PE writer places it.
        if resolved_section == NativeSymSection::ImageBase {
            let slot = crate::c5::codegen::ImageBaseSlot {
                data_offset: slot_offset,
                addend: reloc.addend,
            };
            if in_tls {
                self.tls_image_base_slots.push(slot);
            } else {
                self.image_base_slots.push(slot);
            }
            return Ok(());
        }
        // The referencing unit's own definition rebases by that unit's
        // base; a resolved cross-unit one is already merged.
        let resolved_value = match section {
            NativeSymSection::Undef | NativeSymSection::Common => self
                .defined
                .get(sym.name.as_str())
                .map(|d| d.value as i64)
                .unwrap(),
            NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss => self.symbol_offset(unit, sym).unwrap_or(0) as i64,
            NativeSymSection::Text => self.symbol_offset(unit, sym).unwrap_or(0) as i64,
            NativeSymSection::Tls => {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        ".rela.data points at `_Thread_local` symbol `{}` -- \
                     native-linker TLS lowering not yet wired",
                        sym.name,
                    ),
                ));
            }
            NativeSymSection::Abs => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela.data ABS symbol `{}` reached the \
                     section-relative path",
                        sym.name,
                    ),
                ));
            }
            NativeSymSection::Got | NativeSymSection::ImageBase => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "input symbol `{}` carries the {section:?} section",
                        sym.name,
                    ),
                ));
            }
            NativeSymSection::DebugAbbrev
            | NativeSymSection::DebugLine
            | NativeSymSection::DebugStr
            | NativeSymSection::DebugInfo
            | NativeSymSection::DebugOther(_) => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela.data points at {:?} symbol `{}`",
                        sym.section, sym.name,
                    ),
                ));
            }
        };
        let target = merged_target(
            resolved_section,
            resolved_value,
            reloc.addend,
            self.data.len(),
        )
        .map_err(|_| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    ".rela.data target `{}` lives in {:?}",
                    sym.name, resolved_section,
                ),
            )
        })?;
        // The anchor is the resolved symbol alone; the addend may
        // displace `target` outside the image (a negative addend below
        // the first object), which only the anchored writers can place,
        // so the in-image check applies to the anchor.
        let anchor = match target {
            MergedTarget::Text(o) => MergedTarget::Text(o - reloc.addend),
            MergedTarget::Data(o) => MergedTarget::Data(o - reloc.addend),
        };
        let off = match anchor {
            MergedTarget::Text(o) | MergedTarget::Data(o) => o,
        };
        if off < 0 {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(".rela.data resolved to negative offset {off}",),
            ));
        }
        let dest = if in_tls {
            &mut self.tls_abs_relocs
        } else {
            &mut self.data_abs_relocs
        };
        dest.push(DataAbsReloc {
            slot_offset,
            target,
            anchor,
        });
        Ok(())
    }

    /// A data slot whose value is `S + A` less the slot's address or the
    /// image base, in the form `slot` gives.
    fn resolve_data_pcrel(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        slot_offset: u64,
        in_tls: bool,
        slot: DataSlot,
    ) -> Result<(), C5Error> {
        let image_relative = slot == DataSlot::ImageRelative;
        let width = match slot {
            DataSlot::PcRel(width) => width,
            DataSlot::ImageRelative | DataSlot::Branch26 => 4,
        };
        let what = match slot {
            DataSlot::ImageRelative => "image-relative data slot",
            DataSlot::Branch26 => "branch in a data section",
            DataSlot::PcRel(_) => "pc-relative data slot",
        };
        let (section, value) = match self.reference_section(unit, sym) {
            NativeSymSection::Undef | NativeSymSection::Common => {
                let Some(d) = self.defined.get(sym.name.as_str()) else {
                    let name = sym.name.as_str();
                    let import = self.shlib_exports.contains(name)
                        || self.is_routed_import(name)
                        || self.import_idx_for_name.contains_key(name);
                    if image_relative && !in_tls && width == 4 && import {
                        let import = self.record_import(name);
                        self.flat_imports.insert(sym.name.clone());
                        self.data_import_rva_refs.push(DataImportBind {
                            data_offset: slot_offset,
                            import,
                            addend: reloc.addend,
                        });
                        return Ok(());
                    }
                    self.note_undefined_at(&sym.name, &format!(" ({what})"));
                    return Ok(());
                };
                (d.section, d.value as i64)
            }
            NativeSymSection::Abs => {
                return Err(link_err(
                    Code::UNSUPPORTED,
                    MODULE,
                    &format!("a {what} names `{}`, an absolute symbol", sym.name),
                ));
            }
            other => match self.symbol_offset(unit, sym) {
                Some(v) => (other, v as i64),
                None => {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "pc-relative data slot targets {other:?} symbol `{}`",
                            sym.name,
                        ),
                    ));
                }
            },
        };
        if in_tls && !image_relative {
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "pc-relative relocation against `{}` in the `_Thread_local` \
                 initialization template: the template is copied per thread, \
                 so a displacement from it has no fixed value",
                    sym.name,
                ),
            ));
        }
        if in_tls || section == NativeSymSection::ImageBase {
            // The image base's RVA is the addend; no RVA slot is in the TLS template.
            let value = match section {
                NativeSymSection::ImageBase if image_relative => reloc.addend,
                _ => {
                    return Err(link_err(
                        Code::UNSUPPORTED,
                        MODULE,
                        &format!(
                            "a {what} against `{}` in this stream is not one the merge places",
                            sym.name
                        ),
                    ));
                }
            };
            let seg = if in_tls {
                &mut self.tls_data
            } else {
                &mut self.data
            };
            let slot = slot_offset as usize;
            let field = seg.get_mut(slot..slot + 4).ok_or_else(|| {
                internal_err(MODULE, &format!("{what} 0x{slot:x} past end of segment"))
            })?;
            field.copy_from_slice(&(value as u32).to_le_bytes());
            return Ok(());
        }
        self.data_pcrel_relocs.push(DataPcRel {
            slot_offset,
            target: merged_target(section, value, reloc.addend, self.data.len())?,
            anchor: merged_target(section, value, 0, self.data.len())?,
            width,
            image_relative,
            branch26: slot == DataSlot::Branch26,
        });
        Ok(())
    }

    /// Store a link-time constant into an 8-byte slot of the data or
    /// the TLS template stream.
    fn write_data_slot(
        &mut self,
        slot_offset: u64,
        in_tls: bool,
        value: i64,
        what: &str,
    ) -> Result<(), C5Error> {
        let slot = slot_offset as usize;
        let seg = if in_tls {
            &mut self.tls_data
        } else {
            &mut self.data
        };
        if slot + 8 > seg.len() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "{what} data reloc slot 0x{slot:x} past end of segment (len {})",
                    seg.len(),
                ),
            ));
        }
        seg[slot..slot + 8].copy_from_slice(&value.to_le_bytes());
        Ok(())
    }

    /// The `DT_NEEDED` list and the import->dylib map. Declared paths
    /// are deduplicated across units in declaration order, since the
    /// order controls the dynamic loader's search precedence; each `-l`
    /// shared library joins by SONAME. Each unit's per-import
    /// dylib_index is local to that unit's list and translates to the
    /// merged order; two units routing one import to different dylibs
    /// is a conflict, since the loser's calls would bind against the
    /// wrong library.
    ///
    /// Every path an object declares is recorded: the unit stated a
    /// load-time dependency, which is the only way a program names a
    /// library it reaches by runtime lookup rather than by an import.
    /// The compiler has already dropped what its own headers named and
    /// nothing bound through, so a bare `#include <math.h>` does not
    /// reach here. A `-l` shared library the objects did not declare
    /// joins only when its exports satisfy a reference, which is what
    /// `ld --as-needed`, the default on most distributions, records.
    fn merge_dylibs(&self) -> Result<MergedDylibs, C5Error> {
        let mut declared: Vec<&str> = Vec::new();
        let mut seen_dylibs: hashbrown::HashSet<&str> = hashbrown::HashSet::new();
        for obj in self.objs {
            for d in &obj.dylibs {
                if seen_dylibs.insert(d.as_str()) {
                    declared.push(d.as_str());
                }
            }
        }
        // Past this point the list grows only by `-l` SONAMEs, which
        // an object's own declaration outranks.
        let declared_by_objs = declared.len();
        // Each shared library's place in the declared order, which a
        // `#pragma dylib` of the same SONAME may already hold.
        let mut shlib_declared: Vec<Option<usize>> = Vec::with_capacity(self.shared_libs.len());
        for lib in self.shared_libs {
            if lib.soname.is_empty() {
                shlib_declared.push(None);
                continue;
            }
            let at = declared
                .iter()
                .position(|d| *d == lib.soname.as_str())
                .unwrap_or_else(|| {
                    declared.push(lib.soname.as_str());
                    declared.len() - 1
                });
            shlib_declared.push(Some(at));
        }
        let mut routing: BTreeMap<&str, u32> = BTreeMap::new();
        for (i, obj) in self.objs.iter().enumerate() {
            let mut local_to_merged: Vec<u32> = Vec::with_capacity(obj.dylibs.len());
            for d in &obj.dylibs {
                // The declared list was built from these same entries, so
                // the position lookup cannot miss.
                let merged_idx = declared
                    .iter()
                    .position(|m| *m == d.as_str())
                    .expect("declared dylib list contains every per-unit path")
                    as u32;
                local_to_merged.push(merged_idx);
            }
            for (name, idx) in &obj.import_dylib_map {
                let merged_idx = local_to_merged.get(*idx as usize).copied().ok_or_else(|| {
                    link_err(
                        Code::LINK,
                        MODULE,
                        &format!(
                            "object {i}: import `{name}` routes to dylib index {idx} \
                         out of range ({} dylibs declared)",
                            obj.dylibs.len(),
                        ),
                    )
                })?;
                match routing.get(name.as_str()) {
                    None => {
                        routing.insert(name.as_str(), merged_idx);
                    }
                    Some(&prev) if prev == merged_idx => {}
                    Some(&prev) => {
                        return Err(link_err(
                            Code::LINK,
                            MODULE,
                            &format!(
                                "import `{name}` routed to `{}` by one object and `{}` by another",
                                declared[prev as usize], declared[merged_idx as usize],
                            ),
                        ));
                    }
                }
            }
        }
        let mut bound = alloc::vec![false; declared.len()];
        bound[..declared_by_objs].fill(true);
        // No binding map or library routes a preemptible definition.
        routing.retain(|name, _| !self.preemptible.contains(name));
        let mut import_symbols: BTreeMap<String, String> = BTreeMap::new();
        let mut import_ordinals: BTreeMap<String, u16> = BTreeMap::new();
        let mut import_hints: BTreeMap<String, u16> = BTreeMap::new();
        for name in (self.imports.iter()).filter(|n| !self.preemptible.contains(n.as_str())) {
            let routed = routing.get(name.as_str()).copied();
            let declared = |i: usize| shlib_declared[i].is_some();
            match supplier(
                name,
                routed.is_some(),
                self.pe_image,
                self.shared_libs,
                declared,
            ) {
                Some(Supplier::Routing) => bound[routed.unwrap_or_default() as usize] = true,
                // The library becomes the import's routing -- a PE import
                // names its DLL and nothing else states which -- and its
                // spelling of the name is recorded where the two differ.
                Some(Supplier::Library(i)) => {
                    let (lib, at) = (&self.shared_libs[i], shlib_declared[i].unwrap_or_default());
                    bound[at] = true;
                    routing.insert(name.as_str(), at as u32);
                    if let Some(symbol) = lib.export_symbols.get(name) {
                        import_symbols.insert(name.clone(), symbol.clone());
                    }
                    if let Some(&ordinal) = lib.export_ordinals.get(name) {
                        import_ordinals.insert(name.clone(), ordinal);
                    }
                    if let Some(&hint) = lib.export_hints.get(name) {
                        import_hints.insert(name.clone(), hint);
                    }
                }
                None => {}
            }
        }
        // A name routed to a second DLL imports under its own spelling.
        for key in routing.keys() {
            if let Some(name) = super::import_routes::routed_name(key) {
                import_symbols.insert(String::from(*key), String::from(name));
            }
        }
        // A copy is bound to the library whose object it copies.
        for (name, _) in &self.copies {
            let lib = self.shared_libs.iter().zip(&shlib_declared);
            if let Some(at) = lib
                .filter(|(l, _)| l.data_exports.contains(name))
                .find_map(|(_, at)| *at)
            {
                bound[at] = true;
            }
        }
        // A bundle's loader goes last: it takes no load command, so the
        // libraries ahead of it keep their ordinals.
        let main = (self.shared_libs.iter().zip(&shlib_declared))
            .find_map(|(l, at)| at.filter(|_| l.main_executable));
        let mut merged_idx = alloc::vec![0u32; declared.len()];
        let mut dylibs: Vec<String> = Vec::new();
        for i in (0..declared.len()).filter(|&i| Some(i) != main).chain(main) {
            if bound[i] {
                merged_idx[i] = dylibs.len() as u32;
                dylibs.push(declared[i].to_string());
            }
        }
        let main_executable = main.filter(|&i| bound[i]).map(|i| merged_idx[i]);
        let import_dylib_map: BTreeMap<String, u32> = routing
            .into_iter()
            .filter(|&(_, idx)| bound[idx as usize])
            .map(|(name, idx)| (name.to_string(), merged_idx[idx as usize]))
            .collect();
        // The version each import binds, from the library the link read
        // under that SONAME -- including that it versions nothing, which
        // is not the same as no library having been read. A `#pragma
        // dylib` naming a library no input supplied leaves the entry out;
        // the writer then takes the target's manifest.
        let mut import_versions: BTreeMap<String, Option<String>> = BTreeMap::new();
        for (name, &idx) in &import_dylib_map {
            let soname = &dylibs[idx as usize];
            let symbol = import_symbols.get(name).unwrap_or(name);
            if let Some(lib) = self
                .shared_libs
                .iter()
                .find(|l| l.from_image && l.soname == *soname)
            {
                import_versions.insert(name.clone(), lib.export_versions.get(symbol).cloned());
            }
        }
        Ok(MergedDylibs {
            dylibs,
            main_executable,
            import_dylib_map,
            import_symbols,
            import_ordinals,
            import_hints,
            import_versions,
        })
    }

    /// The `#pragma export` names across units, first-seen order.
    fn merge_exports(&self) -> Vec<String> {
        let mut exports: Vec<String> = Vec::new();
        let mut seen: hashbrown::HashSet<&str> = hashbrown::HashSet::new();
        for obj in self.objs {
            for name in &obj.exports {
                if seen.insert(name.as_str()) {
                    exports.push(name.clone());
                }
            }
        }
        exports
    }

    /// Each export's ordinal, `NONAME` and `PRIVATE` across the inputs; two
    /// that give a name different forms, or one ordinal two names, stop the
    /// link, as link.exe's LNK4197 and LNK1223 do.
    fn merge_export_forms(&self) -> Result<Vec<super::object::ExportForm>, C5Error> {
        let mut out: Vec<super::object::ExportForm> = Vec::new();
        for f in self.objs.iter().flat_map(|o| &o.export_forms) {
            let clash = (out.iter()).find(|g| {
                (g.name == f.name && g != &f)
                    || (g.name != f.name && f.ordinal.is_some() && g.ordinal == f.ordinal)
            });
            if let Some(g) = clash {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!(
                        "exports `{}` and `{}` take conflicting ordinals or options",
                        g.name, f.name
                    ),
                ));
            }
            if !out.contains(f) {
                out.push(f.clone());
            }
        }
        Ok(out)
    }

    /// Data-import copy relocations, deduplicated across units: the
    /// binding is declared in a header, so the same `(local, host)`
    /// pair recurs in every unit that included it.
    fn merge_copy_relocs(&self) -> Vec<(String, String)> {
        let mut copy_relocs: Vec<(String, String)> = Vec::new();
        let mut seen: hashbrown::HashSet<(&str, &str)> = hashbrown::HashSet::new();
        let pairs = self.objs.iter().flat_map(|o| &o.copy_relocs);
        for pair in pairs.chain(&self.copies) {
            if seen.insert((pair.0.as_str(), pair.1.as_str())) {
                copy_relocs.push(pair.clone());
            }
        }
        copy_relocs
    }

    /// Win64 `_tls_index` fixup sites in merged `.text` offsets; the PE
    /// writer patches each with the address of the `_tls_index` slot it
    /// lays out in the TLS directory.
    fn rebase_tls_index_fixups(&self) -> Vec<usize> {
        let mut fixups: Vec<usize> = Vec::new();
        for (i, obj) in self.objs.iter().enumerate() {
            for &off in &obj.tls_index_fixups {
                fixups.push(self.text_map[i].at(off as u64) as usize);
            }
        }
        fixups
    }

    /// Mach-O TLV descriptors and fixups. Descriptors concatenate in
    /// unit order; each unit's fixups rebase `adrp_offset` by that
    /// unit's `.text` base and shift `descriptor_index` past the
    /// descriptors contributed by earlier units. A unit-local
    /// descriptor adds the unit's TLS base to its block offset; a
    /// symbol-keyed one (a cross-unit `extern _Thread_local` access)
    /// takes the variable's offset from the merged TLS symbol table.
    fn merge_tlv_descriptors(&self) -> Result<TlvMerge, C5Error> {
        let mut descriptors: Vec<u64> = Vec::new();
        let mut fixups: Vec<crate::c5::codegen::MachoTlvFixup> = Vec::new();
        for (i, obj) in self.objs.iter().enumerate() {
            let desc_base = descriptors.len();
            let sym_for: BTreeMap<usize, &str> = obj
                .macho_tlv_descriptor_syms
                .iter()
                .map(|(idx, name)| (*idx, name.as_str()))
                .collect();
            for (di, &off) in obj.macho_tlv_descriptors.iter().enumerate() {
                let resolved = match sym_for.get(&di) {
                    Some(name) => *self.tls_symbol_offsets.get(*name).ok_or_else(|| {
                        link_err(
                            Code::UNDEFINED_SYMBOL,
                            MODULE,
                            &format!("unresolved `extern _Thread_local` reference to `{name}`",),
                        )
                    })?,
                    None => self.unit_tls_offset(i, off),
                };
                descriptors.push(resolved);
            }
            for fx in &obj.macho_tlv_fixups {
                fixups.push(crate::c5::codegen::MachoTlvFixup {
                    offset: self.text_map[i].at(fx.offset as u64) as usize,
                    descriptor_index: desc_base + fx.descriptor_index,
                    part: fx.part,
                });
            }
        }
        Ok(TlvMerge {
            descriptors,
            fixups,
        })
    }

    /// Concatenate each unit's DWARF sections, shifting each
    /// relocation's `r_offset` by the unit's base so the writer can
    /// apply them once against the merged blob. A reloc's `sym_idx`
    /// stays per-unit -- it is read through that unit's symbol table.
    fn merge_debug_sections(&self) -> DebugMerge {
        let mut dbg = DebugMerge {
            info: DebugSectionMerge::default(),
            line: DebugSectionMerge::default(),
            abbrev: Vec::new(),
            str_fold: DebugStrFold::build(self.objs),
            info_bases: Vec::with_capacity(self.objs.len()),
            abbrev_bases: Vec::with_capacity(self.objs.len()),
            line_bases: Vec::with_capacity(self.objs.len()),
            info_relocs: Vec::new(),
            line_relocs: Vec::new(),
            unit_for_info_reloc: Vec::new(),
            unit_for_line_reloc: Vec::new(),
            other: Vec::new(),
            other_relocs: Vec::new(),
            other_map: OtherDebugMap::default(),
        };
        self.merge_other_debug_sections(&mut dbg);
        for (unit_idx, obj) in self.objs.iter().enumerate() {
            dbg.info_bases.push(dbg.info.bytes.len());
            dbg.abbrev_bases.push(dbg.abbrev.len());
            dbg.line_bases.push(dbg.line.bytes.len());
            let info_base = dbg.info.bytes.len() as u64;
            let line_base = dbg.line.bytes.len() as u64;
            dbg.info.bytes.extend_from_slice(&obj.debug_info);
            dbg.abbrev.extend_from_slice(&obj.debug_abbrev);
            dbg.line.bytes.extend_from_slice(&obj.debug_line);
            for r in &obj.debug_info_relocs {
                let mut shifted = *r;
                shifted.offset = r.offset.wrapping_add(info_base);
                dbg.info_relocs.push(shifted);
                dbg.unit_for_info_reloc.push(unit_idx);
            }
            for r in &obj.debug_line_relocs {
                let mut shifted = *r;
                shifted.offset = r.offset.wrapping_add(line_base);
                dbg.line_relocs.push(shifted);
                dbg.unit_for_line_reloc.push(unit_idx);
            }
        }
        dbg
    }

    /// Lay out every `debug_other` section by name; see [`OtherDebugMap`].
    fn merge_other_debug_sections(&self, dbg: &mut DebugMerge) {
        let map = &mut dbg.other_map;
        // Per merged section, per unit: the unit's contribution.
        let mut blobs: Vec<Vec<Vec<u8>>> = Vec::new();
        let mut foldable: Vec<bool> = Vec::new();
        for (unit, obj) in self.objs.iter().enumerate() {
            let mut slots = Vec::with_capacity(obj.debug_other.len());
            for d in &obj.debug_other {
                let m = match map.names.iter().position(|n| *n == d.name) {
                    Some(m) => m,
                    None => {
                        map.names.push(d.name.clone());
                        blobs.push(alloc::vec![Vec::new(); self.objs.len()]);
                        foldable.push(true);
                        map.names.len() - 1
                    }
                };
                foldable[m] &= d.strings && d.relocs.is_empty();
                slots.push((m, blobs[m][unit].len() as u64));
                blobs[m][unit].extend_from_slice(&d.bytes);
            }
            map.slots.push(slots);
        }
        for (m, units) in blobs.into_iter().enumerate() {
            let mut merged = DebugSectionMerge::default();
            let mut bases = Vec::with_capacity(units.len());
            if foldable[m] {
                let fold = DebugStrFold::from_blobs(units.iter().map(|b| &b[..]));
                merged.bytes = fold.bytes.clone();
                bases.resize(units.len(), 0);
                map.folds.push(Some(fold));
            } else {
                for blob in &units {
                    bases.push(merged.bytes.len() as u64);
                    merged.bytes.extend_from_slice(blob);
                }
                map.folds.push(None);
            }
            map.unit_bases.push(bases);
            dbg.other.push(merged);
            dbg.other_relocs.push((Vec::new(), Vec::new()));
        }
        for (unit, obj) in self.objs.iter().enumerate() {
            for (d, &(m, base)) in obj.debug_other.iter().zip(&map.slots[unit]) {
                let shift = map.unit_bases[m][unit] + base;
                let (relocs, units) = &mut dbg.other_relocs[m];
                for r in &d.relocs {
                    relocs.push(NativeReloc {
                        offset: r.offset.wrapping_add(shift),
                        ..*r
                    });
                    units.push(unit);
                }
            }
        }
    }

    /// The per-unit DWARF streams reference offsets into other DWARF
    /// sections (CU header debug_abbrev_offset, DW_AT_stmt_list ->
    /// debug_line, line-program addresses -> .text). Once each unit's
    /// base within the merged stream is known the section-relative
    /// writes land directly; absolute text-targeting writes still need
    /// the final-image text vmaddr the writer will commit, so they park
    /// on the merged blob with the intra-stream byte offset of the
    /// placeholder and the merged-text offset of the target.
    fn resolve_debug_relocs(&self, dbg: &mut DebugMerge) -> Result<(), C5Error> {
        let bases = DebugBases {
            info: &dbg.info_bases,
            abbrev: &dbg.abbrev_bases,
            line: &dbg.line_bases,
            str_fold: &dbg.str_fold,
            other: &dbg.other_map,
        };
        self.resolve_debug_section(
            &mut dbg.info,
            &dbg.info_relocs,
            &dbg.unit_for_info_reloc,
            ".debug_info",
            &bases,
        )?;
        self.resolve_debug_section(
            &mut dbg.line,
            &dbg.line_relocs,
            &dbg.unit_for_line_reloc,
            ".debug_line",
            &bases,
        )?;
        for (m, section) in dbg.other.iter_mut().enumerate() {
            let (relocs, units) = &dbg.other_relocs[m];
            let name = &dbg.other_map.names[m];
            self.resolve_debug_section(section, relocs, units, name, &bases)?;
        }
        Ok(())
    }

    fn resolve_debug_section(
        &self,
        section: &mut DebugSectionMerge,
        relocs: &[NativeReloc],
        units: &[usize],
        name: &str,
        bases: &DebugBases<'_>,
    ) -> Result<(), C5Error> {
        for (i, reloc) in relocs.iter().enumerate() {
            let unit_idx = units[i];
            let obj = &self.objs[unit_idx];
            let sym = obj.symbols.get(reloc.sym_idx).ok_or_else(|| {
                internal_err(
                    MODULE,
                    &format!(
                        "link_native_objects: {} reloc references symbol index {} out of range",
                        &name[1..],
                        reloc.sym_idx,
                    ),
                )
            })?;
            self.resolve_debug_reloc(
                section,
                bases,
                unit_idx,
                RelocOrigin::in_object_section(obj, name),
                reloc,
                sym,
            )?;
        }
        Ok(())
    }

    fn resolve_debug_reloc(
        &self,
        section: &mut DebugSectionMerge,
        bases: &DebugBases<'_>,
        unit_idx: usize,
        origin: RelocOrigin<'_>,
        reloc: &NativeReloc,
        sym: &NativeSymbol,
    ) -> Result<(), C5Error> {
        let machine = self.machine;
        let section_bytes = &mut section.bytes;
        let patch_off = reloc.offset as usize;
        // A thread-local's debug location holds its offset within the
        // module's thread block: the unit's merged TLS base plus the
        // symbol's offset in that unit's block. It is not an address,
        // so no writer has to defer it. gcc states the 8-byte operand
        // as a 4-byte `x@dtpoff` and a zero upper half.
        let dtp_width = match (machine, reloc.rtype) {
            (NativeMachine::X86_64, R_X86_64_DTPOFF64)
            | (NativeMachine::Aarch64, R_AARCH64_TLS_DTPREL64) => Some(8),
            (NativeMachine::X86_64, R_X86_64_DTPOFF32) => Some(4),
            _ => None,
        };
        if let Some(width) = dtp_width {
            let end = patch_off + width;
            if end > section_bytes.len() {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "DWARF reloc patch at 0x{patch_off:x}+{width} past \
                         section end ({} bytes)",
                        section_bytes.len(),
                    ),
                ));
            }
            if sym.section != NativeSymSection::Tls {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "thread-block offset in debug info against non-TLS symbol `{}`",
                        sym.name,
                    ),
                ));
            }
            let value = self.unit_tls_offset(unit_idx, sym.value.wrapping_add(reloc.addend as u64));
            if width == 4 && value > u32::MAX as u64 {
                let site = origin.at(machine, reloc.rtype, origin.symbol_name(sym), reloc.offset);
                return Err(site.truncated(value as i64));
            }
            section_bytes[patch_off..end].copy_from_slice(&value.to_le_bytes()[..width]);
            return Ok(());
        }
        // Resolve the reloc's symbol to a merged offset, noting which
        // image it lands in and whether it is resolvable at all. A
        // same-unit symbol uses this unit's merged section base.
        // `.text` and the data image both defer: their runtime bases
        // are the writer's to commit. An `Undef` symbol -- debug info
        // from another toolchain naming an external symbol -- resolves
        // through the global table, and a definition with no
        // debug-usable link-time address is left null rather than
        // aborting the link.
        let in_data = matches!(
            sym.section,
            NativeSymSection::RoData
                | NativeSymSection::RelRo
                | NativeSymSection::Data
                | NativeSymSection::Bss
        );
        // A string-folded target consumes the addend in its lookup.
        let mut addend_applied = false;
        let (merged_value, in_text, resolvable) = match sym.section {
            NativeSymSection::Text => (self.symbol_offset(unit_idx, sym).unwrap_or(0), true, true),
            NativeSymSection::RoData | NativeSymSection::RelRo | NativeSymSection::Data => {
                (self.symbol_offset(unit_idx, sym).unwrap_or(0), false, true)
            }
            NativeSymSection::Bss => (
                self.data.len() as u64 + self.symbol_offset(unit_idx, sym).unwrap_or(0),
                false,
                true,
            ),
            NativeSymSection::DebugInfo => (bases.info[unit_idx] as u64 + sym.value, false, true),
            NativeSymSection::DebugAbbrev => {
                (bases.abbrev[unit_idx] as u64 + sym.value, false, true)
            }
            NativeSymSection::DebugOther(k) => {
                match bases.other.at(unit_idx, k, sym.value, reloc.addend) {
                    Some((at, folded)) => {
                        addend_applied = folded;
                        (at, false, true)
                    }
                    None => (0, false, false),
                }
            }
            NativeSymSection::DebugLine => (bases.line[unit_idx] as u64 + sym.value, false, true),
            // The addend selects the string, so it is part of the lookup
            // into the folded table, not an offset from a per-unit base.
            NativeSymSection::DebugStr => {
                addend_applied = true;
                (
                    bases
                        .str_fold
                        .at(unit_idx, sym.value.wrapping_add(reloc.addend as u64)),
                    false,
                    true,
                )
            }
            NativeSymSection::Undef => match self.defined.get(sym.name.as_str()) {
                Some(m) if m.section == NativeSymSection::Text => (m.value, true, true),
                _ => (0, false, false),
            },
            // An absolute symbol, a common tentative or a TLS object has
            // no deferred debug-address path. Leave the reference null
            // rather than aborting the link on another toolchain's
            // debug info.
            _ => (0, false, false),
        };
        let resolved = if addend_applied {
            merged_value
        } else {
            merged_value.wrapping_add(reloc.addend as u64)
        };
        let width = match (machine, reloc.rtype) {
            (NativeMachine::X86_64, R_X86_64_64) | (NativeMachine::Aarch64, R_AARCH64_ABS64) => 8u8,
            (NativeMachine::X86_64, R_X86_64_32) | (NativeMachine::Aarch64, R_AARCH64_ABS32) => 4u8,
            _ => {
                return Err(origin
                    .at(machine, reloc.rtype, origin.symbol_name(sym), reloc.offset)
                    .unsupported());
            }
        };
        let end = patch_off.checked_add(width as usize).ok_or_else(|| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("DWARF reloc offset 0x{patch_off:x} + width {width} overflows",),
            )
        })?;
        if end > section_bytes.len() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "DWARF reloc patch at 0x{patch_off:x}+{width} past section end \
                 ({} bytes)",
                    section_bytes.len(),
                ),
            ));
        }
        if resolvable && in_text && width == 8 {
            // A 64-bit text reference is a runtime address: stash the
            // placeholder so the writer can patch once `.text`'s runtime
            // base is committed.
            section.text_relocs.push(DebugTextReloc {
                byte_offset: patch_off as u64,
                merged_text_offset: resolved,
                width,
            });
            // Leave it cleared so a writer that ignores
            // `debug_*_text_relocs` produces deterministic bytes.
            section_bytes[patch_off..end].fill(0);
        } else if resolvable && in_data && width == 8 {
            section.data_relocs.push(DebugDataReloc {
                byte_offset: patch_off as u64,
                merged_data_offset: resolved,
                width,
            });
            section_bytes[patch_off..end].fill(0);
        } else if resolvable {
            // A section-relative offset (debug-section cross-reference,
            // or a 32-bit slot) is already final.
            let bytes = &resolved.to_le_bytes()[..width as usize];
            section_bytes[patch_off..end].copy_from_slice(bytes);
        } else {
            // Unresolvable external reference (data/bss definition or a
            // dynamic import): no debug-usable link-time address, leave
            // it null.
            section_bytes[patch_off..end].fill(0);
        }
        Ok(())
    }

    fn finish(mut self) -> Result<MergedNative, C5Error> {
        let merged_dylibs = self.merge_dylibs()?;
        let exports = self.merge_exports();
        let mut export_aliases: Vec<super::object::ExportAlias> = Vec::new();
        for a in self.objs.iter().flat_map(|o| &o.export_aliases) {
            if !export_aliases.iter().any(|b| b.name == a.name) {
                export_aliases.push(a.clone());
            }
        }
        let copy_relocs = self.merge_copy_relocs();
        let export_forms = self.merge_export_forms()?;
        let tls_index_fixups = self.rebase_tls_index_fixups();
        let tlv = self.merge_tlv_descriptors()?;
        let mut dbg = self.merge_debug_sections();
        self.resolve_debug_relocs(&mut dbg)?;
        // An import is an object where a data binding or its library says so;
        // a library, a code binding or a branch makes it a function. The note
        // lists every name whose address a unit takes, so it decides only
        // what nothing else states.
        let object_imports = (0..self.imports.len())
            .filter(|&i| {
                let name = self.imports[i].as_str();
                self.data_binding_locals.contains(name)
                    || self.shlib_data_exports.contains(name)
                    || (self.object_imports.contains(&i)
                        && !self.branch_imports.contains(&i)
                        && !self.shlib_exports.contains(name)
                        && !self.is_routed_import(name))
            })
            .collect();
        self.object_imports = object_imports;
        // A preemptible definition binds in the loader's global scope, unversioned.
        let preemptible_imports: BTreeSet<usize> = (0..self.imports.len())
            .filter(|&i| self.preemptible.contains(self.imports[i].as_str()))
            .collect();
        for &i in &preemptible_imports {
            self.flat_imports.insert(self.imports[i].clone());
        }
        let symbols = self.image_symbols();
        let exec_stack_input = (self.objs.iter().find(|o| o.exec_stack)).map(|o| o.source.clone());
        let host_aliases = self.host_aliases;
        let load_config = (self.defined.get(LOAD_CONFIG))
            .filter(|d| self.pe_image && d.section == NativeSymSection::Data)
            .map(|d| d.value);
        let defined: BTreeMap<String, MergedSymbol> = self
            .defined
            .into_iter()
            .filter(|(name, _)| !host_aliases.contains(name.as_ref()))
            .map(|(name, sym)| (name.into_owned(), sym))
            .collect();
        // Admission marked every unrouted global flat before the routing
        // was decided; a name a library ended up supplying is that
        // library's import, and only one no library supplies stays flat.
        let flat_imports = self
            .flat_imports
            .into_iter()
            .filter(|name| !merged_dylibs.import_dylib_map.contains_key(name))
            .collect();
        let (mut weak_refs, mut strong_refs) = (BTreeSet::new(), BTreeSet::new());
        let undefined = (self.objs.iter()).flat_map(|o| &o.symbols);
        for s in undefined.filter(|s| s.section == NativeSymSection::Undef) {
            match s.binding {
                1 => strong_refs.insert(s.name.as_str()),
                2 => weak_refs.insert(s.name.as_str()),
                _ => false,
            };
        }
        let weak_imports = (self.imports.iter())
            .filter(|n| weak_refs.contains(n.as_str()) && !strong_refs.contains(n.as_str()))
            .cloned()
            .collect();
        Ok(MergedNative {
            text: self.text,
            text_align: self.text_align,
            branch_islands: self.branch_islands,
            data: self.data,
            data_ro_len: self.data_ro_len,
            data_relro_len: self.data_relro_len,
            data_align: self.data_align,
            bss_size: self.bss_size,
            named_sections: self.named_sections,
            named_code_sections: self.named_code_sections,
            resources: (self.objs.iter())
                .filter(|o| !o.resources.is_empty())
                .map(|o| o.resources.clone())
                .collect(),
            export_forms,
            defined,
            tls_defined: self.tls_defined,
            imports: self.imports,
            pending_imports: self.pending_imports,
            applied_text_relocs: self.applied_text_relocs,
            data_abs_relocs: self.data_abs_relocs,
            image_base_slots: self.image_base_slots,
            tls_image_base_slots: self.tls_image_base_slots,
            data_pcrel_relocs: self.data_pcrel_relocs,
            data_import_refs: self.data_import_refs,
            tls_data_import_refs: self.tls_data_import_refs,
            data_import_rva_refs: self.data_import_rva_refs,
            machine: self.machine,
            dylibs: merged_dylibs.dylibs,
            main_executable: merged_dylibs.main_executable,
            import_dylib_map: merged_dylibs.import_dylib_map,
            import_symbols: merged_dylibs.import_symbols,
            import_ordinals: merged_dylibs.import_ordinals,
            import_hints: merged_dylibs.import_hints,
            import_versions: merged_dylibs.import_versions,
            flat_imports,
            weak_imports,
            exports,
            export_aliases,
            shared_names: (self.shared_libs.iter())
                .flat_map(|l| l.exports.iter().chain(&l.references))
                .cloned()
                .collect(),
            tls_index_fixups,
            macho_tlv_descriptors: tlv.descriptors,
            macho_tlv_fixups: tlv.fixups,
            copy_relocs,
            object_imports: self.object_imports,
            stub_address_imports: BTreeSet::new(),
            slot_reads: self.slot_reads,
            warnings: self.warnings,
            preemptible_imports,
            tls_imports: self.tls_imports,
            tls_got: self.tls_got,
            tls_got_fields: self.tls_got_fields,
            static_tls: self.static_tls,
            debug_info: dbg.info.bytes,
            debug_abbrev: dbg.abbrev,
            debug_line: dbg.line.bytes,
            debug_str: dbg.str_fold.into_bytes(),
            debug_info_bases: dbg.info_bases,
            debug_abbrev_bases: dbg.abbrev_bases,
            debug_line_bases: dbg.line_bases,
            debug_info_relocs: dbg.info_relocs,
            debug_line_relocs: dbg.line_relocs,
            unit_for_debug_info_reloc: dbg.unit_for_info_reloc,
            unit_for_debug_line_reloc: dbg.unit_for_line_reloc,
            debug_info_text_relocs: dbg.info.text_relocs,
            debug_line_text_relocs: dbg.line.text_relocs,
            debug_info_data_relocs: dbg.info.data_relocs,
            debug_other: (dbg.other.into_iter())
                .zip(dbg.other_map.names)
                .map(|(m, name)| MergedDebugSection {
                    name,
                    bytes: m.bytes,
                    text_relocs: m.text_relocs,
                    data_relocs: m.data_relocs,
                })
                .collect(),
            prologue_ends: self.prologue_ends,
            early_returns: self.early_returns,
            unwind: self.unwind,
            seh_rows: self.seh_rows,
            local_funcs: self.local_funcs,
            symbols,
            tls_data: self.tls_data,
            tls_init_size: self.tls_init_size,
            tls_zero_fill_len: self.tls_zero_fill_len,
            tls_align: self.tls_align,
            tls_abs_relocs: self.tls_abs_relocs,
            init_fini_arrays: crate::c5::codegen::InitFiniArrays {
                init: (self.init_array.1 > self.init_array.0)
                    .then_some((self.init_array.0, self.init_array.1 - self.init_array.0)),
                fini: (self.fini_array.1 > self.fini_array.0)
                    .then_some((self.fini_array.0, self.fini_array.1 - self.fini_array.0)),
                tls_callbacks: self.tls_callback_array,
                tls_directory: self.tls_directory_slot,
                load_config,
            },
            section_map: self.section_map,
            exec_stack_input,
            compact_unwind: self.compact_unwind,
            eh_frame: self.eh_frame,
            pe_unwind: self.pe_unwind,
            guard_cf: self.guard_cf,
        })
    }
}

/// Where a unit's thread-local block lies in the merged one: its first
/// `init_len` offsets, the unit's `.tdata`, through `tdata`, the rest
/// through `tbss`, from 0 at `init_len`.
#[derive(Clone, Default)]
struct TlsPlace {
    tdata: BlobMap,
    init_len: usize,
    tbss: BlobMap,
}

/// Mach-O TLV descriptors resolved to per-thread offsets, and the
/// `adrp` sites that name them, in merged `.text` offsets.
struct TlvMerge {
    descriptors: Vec<u64>,
    fixups: Vec<crate::c5::codegen::MachoTlvFixup>,
}

/// One merged DWARF section with the relocations left for a writer.
/// The line program addresses code only, so its `data_relocs` are
/// another toolchain's shape and reach no writer.
#[derive(Default)]
struct DebugSectionMerge {
    bytes: Vec<u8>,
    text_relocs: Vec<DebugTextReloc>,
    data_relocs: Vec<DebugDataReloc>,
}

/// The merged DWARF streams: each unit's blob appended to the
/// corresponding merged section, with its base recorded.
struct DebugMerge {
    info: DebugSectionMerge,
    line: DebugSectionMerge,
    abbrev: Vec<u8>,
    str_fold: DebugStrFold,
    info_bases: Vec<usize>,
    abbrev_bases: Vec<usize>,
    line_bases: Vec<usize>,
    info_relocs: Vec<NativeReloc>,
    line_relocs: Vec<NativeReloc>,
    unit_for_info_reloc: Vec<usize>,
    unit_for_line_reloc: Vec<usize>,
    /// The other `.debug_*` sections, parallel to `other_map.names`.
    other: Vec<DebugSectionMerge>,
    other_relocs: Vec<(Vec<NativeReloc>, Vec<usize>)>,
    other_map: OtherDebugMap,
}

/// The per-unit bases a DWARF cross-reference resolves against.
struct DebugBases<'m> {
    info: &'m [usize],
    abbrev: &'m [usize],
    line: &'m [usize],
    str_fold: &'m DebugStrFold,
    other: &'m OtherDebugMap,
}

/// Where each unit's `debug_other` sections landed. A section is merged
/// by name: concatenated in unit order, or, when every contribution is
/// `SHF_STRINGS` and unrelocated, folded by content like `.debug_str`.
#[derive(Default)]
struct OtherDebugMap {
    names: Vec<String>,
    folds: Vec<Option<DebugStrFold>>,
    /// Per merged section, per unit: the unit's base in it.
    unit_bases: Vec<Vec<u64>>,
    /// Per unit, per `debug_other` entry: the merged section and the
    /// entry's offset within the unit's contribution.
    slots: Vec<Vec<(usize, u64)>>,
}

impl OtherDebugMap {
    /// The merged offset of `local` in unit `unit`'s entry `k`; for a
    /// folded section `addend` selects the string, and is consumed.
    fn at(&self, unit: usize, k: u16, local: u64, addend: i64) -> Option<(u64, bool)> {
        let &(m, base) = self.slots.get(unit)?.get(k as usize)?;
        let at = base.wrapping_add(local);
        Some(match &self.folds[m] {
            Some(fold) => (fold.at(unit, at.wrapping_add(addend as u64)), true),
            None => (self.unit_bases[m][unit].wrapping_add(at), false),
        })
    }
}

/// One text-targeting DWARF reloc that survives the link pass.
/// The placeholder at `byte_offset` inside its parent DWARF
/// section needs `text_vaddr + merged_text_offset` written into
/// the matching `width` bytes (8 for `R_X86_64_64`/`R_AARCH64_ABS64`,
/// 4 for `R_X86_64_32`/`R_AARCH64_ABS32`). `text_vaddr` is whatever
/// runtime address the final-image writer commits for the start of
/// the merged `.text`.
#[derive(Debug, Clone, Copy)]
pub struct DebugTextReloc {
    pub byte_offset: u64,
    pub merged_text_offset: u64,
    pub width: u8,
}

/// A merged `.debug_*` section outside the four `MergedNative` names.
#[derive(Debug, Clone, Default)]
pub struct MergedDebugSection {
    pub name: String,
    pub bytes: Vec<u8>,
    pub text_relocs: Vec<DebugTextReloc>,
    pub data_relocs: Vec<DebugDataReloc>,
}

/// A DWARF placeholder naming a byte of the merged data image: the
/// `DW_OP_addr` of an object with static storage duration. The offset
/// follows [`merged_target`]'s convention, so a `.bss` object sits past
/// the image length and the writer's data-offset-to-address map places
/// it in the zero-fill tail.
#[derive(Debug, Clone, Copy)]
pub struct DebugDataReloc {
    pub byte_offset: u64,
    pub merged_data_offset: u64,
    pub width: u8,
}

/// Record the PLT pool `[pool_start, text.len())` as a linker-
/// materialized `.plt` contribution. No-op when no stub was emitted.
fn record_plt_contribution(merged: &mut MergedNative, pool_start: usize) {
    if merged.text.len() > pool_start {
        merged.section_map.text.push(SectionContribution {
            input: None,
            name: ".plt".to_string(),
            offset: pool_start as u64,
            size: (merged.text.len() - pool_start) as u64,
        });
    }
}

/// Every unit's `.debug_str` folded into one table with a single copy
/// of each distinct string, plus the map that rewrites a unit's
/// `DW_FORM_strp` offsets onto it. `SHF_MERGE | SHF_STRINGS` is what
/// makes that sound: an offset names a string, not a position.
struct DebugStrFold {
    bytes: Vec<u8>,
    /// Per unit, ascending by local offset: the offset of each string
    /// in that unit's blob paired with its offset in `bytes`.
    starts: Vec<Vec<(u64, u64)>>,
    /// Per unit, its blob's length, which bounds a reference.
    lens: Vec<u64>,
}

impl DebugStrFold {
    fn build(objs: &[super::object::NativeObject]) -> DebugStrFold {
        DebugStrFold::from_blobs(objs.iter().map(|o| &o.debug_str[..]))
    }

    fn from_blobs<'a>(blobs: impl Iterator<Item = &'a [u8]>) -> DebugStrFold {
        let mut bytes: Vec<u8> = Vec::new();
        let mut interned: HashMap<&'a [u8], u64> = HashMap::new();
        let mut starts: Vec<Vec<(u64, u64)>> = Vec::new();
        let mut lens: Vec<u64> = Vec::new();
        for blob in blobs {
            let mut unit: Vec<(u64, u64)> = Vec::new();
            let mut at = 0usize;
            while at < blob.len() {
                let end = blob[at..]
                    .iter()
                    .position(|&b| b == 0)
                    .map_or(blob.len(), |i| at + i);
                let s = &blob[at..end];
                let off = *interned.entry(s).or_insert_with(|| {
                    let o = bytes.len() as u64;
                    bytes.extend_from_slice(s);
                    bytes.push(0);
                    o
                });
                unit.push((at as u64, off));
                at = end + 1;
            }
            starts.push(unit);
            lens.push(blob.len() as u64);
        }
        DebugStrFold {
            bytes,
            starts,
            lens,
        }
    }

    /// Where a unit-local offset lands in the folded table. An offset
    /// inside a string names its tail, which the same copy provides.
    fn at(&self, unit: usize, local: u64) -> u64 {
        let Some(starts) = self.starts.get(unit) else {
            return 0;
        };
        if local >= self.lens[unit] {
            return 0;
        }
        let i = starts.partition_point(|&(l, _)| l <= local);
        match i.checked_sub(1) {
            Some(prev) => {
                let (l, merged) = starts[prev];
                merged + (local - l)
            }
            None => 0,
        }
    }

    fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Per-import PLT trampoline metadata returned by [`emit_x86_64_plt`]
/// and [`emit_aarch64_plt`]. Each entry pairs the trampoline's byte
/// offset in `MergedNative::text` with the import-name index; the
/// final-image writer reads `text_offset` to know where the stub lives
/// and patches its GOT-slot fields once the GOT's runtime address is
/// known.
#[derive(Debug, Clone, Copy)]
pub struct PltTrampoline {
    /// Byte offset within `MergedNative::text` of the trampoline's
    /// first instruction.
    pub text_offset: usize,
    /// Index into [`MergedNative::imports`].
    pub import_index: usize,
}

/// One PLT stub with its GOT-slot fields zero, for the writer to patch:
/// the six-byte `jmp qword ptr [rip + disp32]` (`FF 25 disp32`) x86_64
/// ELF stubs use, or the aarch64 `adrp x16, page; ldr x16, [x16, off];
/// br x16` sequence.
fn plt_stub(machine: NativeMachine) -> Vec<u8> {
    match machine {
        NativeMachine::X86_64 => alloc::vec![0xFF, 0x25, 0x00, 0x00, 0x00, 0x00],
        NativeMachine::Aarch64 => [0x9000_0010u32, 0xF940_0210, 0xD61F_0200]
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect(),
    }
}

/// A relocation a site may reach an import through. An address-of form (aarch64
/// `adrp` + `add`, an x86-64 PC-relative or absolute field) takes the stub's
/// address for `&import`, so it needs a stub like a branch does.
fn plt_eligible(machine: NativeMachine, rtype: u32) -> bool {
    match machine {
        NativeMachine::X86_64 => matches!(
            rtype,
            R_X86_64_PLT32
                | R_X86_64_PC32
                | R_X86_64_PLTOFF64
                | R_X86_64_32
                | R_X86_64_32S
                | R_X86_64_64
        ),
        NativeMachine::Aarch64 => matches!(
            rtype,
            R_AARCH64_CALL26
                | R_AARCH64_JUMP26
                | R_AARCH64_ADR_PREL_PG_HI21
                | R_AARCH64_ADD_ABS_LO12_NC
        ),
    }
}

/// What a data slot naming an import holds: the import's call stub, made
/// even for an import only data names, or the symbol itself, which the
/// loader binds as it binds a GOT entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataImportSlots {
    /// The stub, which an ELF executable placed at its link address publishes
    /// as the import's address (a canonical PLT entry).
    Stub,
    /// The symbol (Mach-O, ELF).
    Bind,
    /// The stub, a function import's address throughout a PE image: code
    /// reading the address from the import's slot takes the stub's instead.
    Thunk,
}

impl DataImportSlots {
    /// The resolution `target`'s loader supports for an image `placed` or not.
    pub fn of(target: crate::c5::codegen::Target, placed: bool) -> Self {
        use crate::c5::codegen::BinaryFormat;
        match target.binary_format() {
            BinaryFormat::Pe => DataImportSlots::Thunk,
            BinaryFormat::Elf if placed => DataImportSlots::Stub,
            _ => DataImportSlots::Bind,
        }
    }
}

/// Whether `import` is a data object the image reaches through its slot (an
/// object import, a `#pragma binding(data ...)`), not a function.
fn is_data_import(merged: &MergedNative, import: usize) -> bool {
    let name = import_name(merged, import);
    merged.object_imports.contains(&import)
        || merged.copy_relocs.iter().any(|(local, _)| local == name)
}

/// Whether the site loads the import's address from its slot in a form that can
/// take the stub's instead: x86-64 `mov reg, [rip + slot]`, aarch64 `adrp` + `ldr`.
fn slot_load_relaxes(merged: &MergedNative, reloc: &PendingImportReloc) -> bool {
    match merged.machine {
        NativeMachine::X86_64 => {
            got_relax::got_use(&merged.text, reloc.text_offset as usize, reloc.rtype)
                == got_relax::GotUse::Load
        }
        NativeMachine::Aarch64 => matches!(
            reloc.rtype,
            R_AARCH64_ADR_GOT_PAGE | R_AARCH64_LD64_GOT_LO12_NC
        ),
    }
}

/// Rewrite a slot load to take its target's address directly (`lea`; `adrp` +
/// `add`), returning the address-of reference that now patches it.
fn relax_slot_load(
    merged: &mut MergedNative,
    reloc: &PendingImportReloc,
) -> Result<PendingImportReloc, C5Error> {
    let at = reloc.text_offset as usize;
    let rtype = match (merged.machine, reloc.rtype) {
        (NativeMachine::X86_64, _) => {
            got_relax::relax(&mut merged.text, at, got_relax::GotUse::Load);
            R_X86_64_PC32
        }
        (NativeMachine::Aarch64, R_AARCH64_ADR_GOT_PAGE) => R_AARCH64_ADR_PREL_PG_HI21,
        (NativeMachine::Aarch64, _) => {
            if !got_relax::a64_ldr_to_add(&mut merged.text, at) {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!("a GOT low-12 site at .text+{at:#x} is no 64-bit ldr"),
                ));
            }
            R_AARCH64_ADD_ABS_LO12_NC
        }
    };
    Ok(PendingImportReloc {
        rtype,
        slot_load: false,
        ..reloc.clone()
    })
}

/// The PLT pass for `merged`'s machine, resolving data slots as `target`'s
/// loader takes them for an image `placed` at its link address or not.
pub fn emit_plt_for(
    merged: &mut MergedNative,
    target: crate::c5::codegen::Target,
    placed: bool,
) -> Result<Vec<PltTrampoline>, C5Error> {
    let slots = DataImportSlots::of(target, placed);
    match merged.machine {
        NativeMachine::X86_64 => emit_x86_64_plt(merged, slots),
        NativeMachine::Aarch64 => emit_aarch64_plt(merged, slots),
    }
}

/// Lower every `pending_imports` entry into a per-import PLT
/// trampoline appended to `MergedNative::text` (16-byte aligned, one
/// stub per import index in order of first occurrence; an import no
/// site reaches for gets none), then hand each call site to
/// `patch_site` with its trampoline's text offset. Data-ref entries
/// (`import_index == usize::MAX`) and slot-read sites are re-parked for
/// the writer, which resolves them against its own vmaddrs. A data
/// initializer naming an import resolves as `slots` says.
fn emit_plt(
    merged: &mut MergedNative,
    slots: DataImportSlots,
    mut patch_site: impl FnMut(
        &mut MergedNative,
        &PendingImportReloc,
        usize,
        &mut Vec<PendingImportReloc>,
    ) -> Result<(), C5Error>,
) -> Result<Vec<PltTrampoline>, C5Error> {
    let machine = merged.machine;
    let stub = plt_stub(machine);
    align_up(&mut merged.text, 16);
    let plt_pool_start = merged.text.len();
    let mut tramp_for_import: BTreeMap<usize, usize> = BTreeMap::new();
    let mut trampolines: Vec<PltTrampoline> = Vec::new();
    let pending = core::mem::take(&mut merged.pending_imports);
    let mut parked_back: Vec<PendingImportReloc> = Vec::new();
    let takes_stub: Vec<bool> = (pending.iter())
        .map(|r| {
            r.import_index != usize::MAX
                && (!r.slot_load
                    || slots == DataImportSlots::Thunk
                        && !is_data_import(merged, r.import_index)
                        && !merged.slot_reads.contains(&r.text_offset)
                        && slot_load_relaxes(merged, r))
        })
        .collect();
    for (reloc, &stubbed) in pending.iter().zip(&takes_stub) {
        if !stubbed {
            parked_back.push(reloc.clone());
            continue;
        }
        if !reloc.slot_load && !plt_eligible(machine, reloc.rtype) {
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "unsupported {} against import `{}`: an imported symbol is reachable \
                 only through a PLT-eligible relocation",
                    reloc_desc(machine, reloc.rtype),
                    import_name(merged, reloc.import_index),
                ),
            ));
        }
        if let alloc::collections::btree_map::Entry::Vacant(e) =
            tramp_for_import.entry(reloc.import_index)
        {
            let text_offset = merged.text.len();
            e.insert(text_offset);
            trampolines.push(PltTrampoline {
                text_offset,
                import_index: reloc.import_index,
            });
            merged.text.extend_from_slice(&stub);
        }
    }
    for (reloc, &stubbed) in pending.iter().zip(&takes_stub) {
        if !stubbed {
            continue;
        }
        let tramp = tramp_for_import
            .get(&reloc.import_index)
            .copied()
            .expect("every reloc has a stub from the first loop");
        if !is_branch_reloc(machine, reloc.rtype) {
            merged.stub_address_imports.insert(reloc.import_index);
        }
        let reloc = if reloc.slot_load {
            relax_slot_load(merged, reloc)?
        } else {
            reloc.clone()
        };
        patch_site(merged, &reloc, tramp, &mut parked_back)?;
    }
    let (data_refs, tls_refs) = match slots {
        DataImportSlots::Stub | DataImportSlots::Thunk => (
            core::mem::take(&mut merged.data_import_refs),
            core::mem::take(&mut merged.tls_data_import_refs),
        ),
        DataImportSlots::Bind => (Vec::new(), Vec::new()),
    };
    let refs =
        (data_refs.into_iter().map(|b| (false, b))).chain(tls_refs.into_iter().map(|b| (true, b)));
    for (
        in_tls,
        DataImportBind {
            data_offset: slot,
            import: import_index,
            addend,
        },
    ) in refs
    {
        // A PE loader writes an object's address into the import address
        // table alone, and the stub is the import's address only for a function.
        if slots == DataImportSlots::Thunk && is_data_import(merged, import_index) {
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "a static initializer takes the address of the imported object `{}`, which \
                     a PE image reaches only through its import address table; take it at run time",
                    import_name(merged, import_index)
                ),
            ));
        }
        let stub_at = stub_for(
            merged,
            &mut tramp_for_import,
            &mut trampolines,
            import_index,
        );
        let reloc = DataAbsReloc {
            slot_offset: slot,
            target: MergedTarget::Text(stub_at as i64 + addend),
            anchor: MergedTarget::Text(stub_at as i64),
        };
        if in_tls {
            merged.tls_abs_relocs.push(reloc);
        } else {
            merged.data_abs_relocs.push(reloc);
        }
    }
    // An image-relative field (PE's ADDR32NB) cannot name another image,
    // so it takes the RVA of the import's stub, which jumps through the
    // import address table.
    for bind in core::mem::take(&mut merged.data_import_rva_refs) {
        let name = import_name(merged, bind.import);
        if slots != DataImportSlots::Thunk || is_data_import(merged, bind.import) {
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "an image-relative reference names `{name}`, which is no imported function"
                ),
            ));
        }
        let stub_at = stub_for(merged, &mut tramp_for_import, &mut trampolines, bind.import);
        merged.data_pcrel_relocs.push(DataPcRel {
            slot_offset: bind.data_offset,
            target: MergedTarget::Text(stub_at as i64 + bind.addend),
            anchor: MergedTarget::Text(stub_at as i64),
            width: 4,
            image_relative: true,
            branch26: false,
        });
    }
    // A `__try` scope table names an imported language handler by its
    // stub's RVA.
    if !merged.seh_rows.is_empty()
        && slots == DataImportSlots::Thunk
        && !merged.defined.contains_key(LANGUAGE_HANDLER)
    {
        let handler =
            (0..merged.imports.len()).find(|&i| import_name(merged, i) == LANGUAGE_HANDLER);
        let Some(handler) = handler else {
            return Err(link_err(
                Code::UNDEFINED_SYMBOL,
                MODULE,
                &format!("a `__try` scope table names `{LANGUAGE_HANDLER}`, which nothing imports"),
            ));
        };
        stub_for(merged, &mut tramp_for_import, &mut trampolines, handler);
    }
    merged.pending_imports = parked_back;
    record_plt_contribution(merged, plt_pool_start);
    Ok(trampolines)
}

/// The text offset of `import`'s stub, appended on first use; an address
/// taken of the import is the stub's.
fn stub_for(
    merged: &mut MergedNative,
    tramp_for_import: &mut BTreeMap<usize, usize>,
    trampolines: &mut Vec<PltTrampoline>,
    import_index: usize,
) -> usize {
    merged.stub_address_imports.insert(import_index);
    if let Some(&off) = tramp_for_import.get(&import_index) {
        return off;
    }
    let text_offset = merged.text.len();
    tramp_for_import.insert(import_index, text_offset);
    trampolines.push(PltTrampoline {
        text_offset,
        import_index,
    });
    merged.text.extend_from_slice(&plt_stub(merged.machine));
    text_offset
}

/// [`emit_plt`] for x86_64: each call site's disp32 reaches its
/// trampoline through the standard `R_X86_64_PLT32` (`(S + A) - P`)
/// formula. The site's `text_offset` points at the disp32 byte (the
/// codegen sets it to `instr_offset + 1`), so `S` is the trampoline
/// byte offset within the merged text.
pub fn emit_x86_64_plt(
    merged: &mut MergedNative,
    slots: DataImportSlots,
) -> Result<Vec<PltTrampoline>, C5Error> {
    if merged.machine != NativeMachine::X86_64 {
        return Err(internal_err(
            MODULE,
            &format!(
                "emit_x86_64_plt: only NativeMachine::X86_64 is supported, got {:?}",
                merged.machine,
            ),
        ));
    }
    emit_plt(merged, slots, |merged, reloc, tramp, parked_back| {
        // The stub's GOT-relative distance and absolute address are the writer's to fix.
        if matches!(
            reloc.rtype,
            R_X86_64_PLTOFF64 | R_X86_64_32 | R_X86_64_32S | R_X86_64_64
        ) {
            parked_back.push(PendingImportReloc {
                import_index: usize::MAX,
                addend: tramp as i64 + reloc.addend,
                anchor: tramp as i64,
                target_section: NativeSymSection::Text,
                sym_name: Some(import_name(merged, reloc.import_index).into()),
                ..reloc.clone()
            });
            return Ok(());
        }
        let name = import_name(merged, reloc.import_index).to_string();
        patch_x86_64_pc32(
            &mut merged.text,
            reloc.text_offset as usize,
            tramp as i64 + reloc.addend,
            &RelocOrigin::merged(".text").at(
                NativeMachine::X86_64,
                reloc.rtype,
                &name,
                reloc.text_offset,
            ),
        )
    })
}

/// [`emit_plt`] for aarch64. CALL26 / JUMP26 are PC-relative, so the
/// stub's `merged.text` offset patches in directly regardless of where
/// the text segment lands in vmaddr space. The address-of pair (`adrp`
/// + `add`) is page-relative, so its immediates depend on the stub's
/// final vmaddr, which the per-format writer assigns later (the text
/// segment is not page-aligned on Mach-O / PE); the pair re-parks as a
/// Text-section reference to the stub offset, which `synth_fixups`
/// projects into a `FuncFixup` the writer resolves against the real
/// vmaddr, exactly like a function-pointer literal.
pub fn emit_aarch64_plt(
    merged: &mut MergedNative,
    slots: DataImportSlots,
) -> Result<Vec<PltTrampoline>, C5Error> {
    if merged.machine != NativeMachine::Aarch64 {
        return Err(internal_err(
            MODULE,
            &format!(
                "emit_aarch64_plt: only NativeMachine::Aarch64 is supported, got {:?}",
                merged.machine,
            ),
        ));
    }
    emit_plt(
        merged,
        slots,
        |merged, reloc, tramp, parked_back| match reloc.rtype {
            R_AARCH64_CALL26 | R_AARCH64_JUMP26 => {
                let name = import_name(merged, reloc.import_index).to_string();
                let patch_offset = reloc.text_offset as usize;
                let target = tramp as i64 + reloc.addend;
                let site = RelocOrigin::merged(".text").at(
                    NativeMachine::Aarch64,
                    reloc.rtype,
                    &name,
                    reloc.text_offset,
                );
                let final_target = if aarch64_branch26_in_range(patch_offset, target) {
                    target
                } else if let Some(veneer) = allocate_aarch64_veneer(
                    &mut merged.text,
                    &mut merged.branch_islands,
                    parked_back,
                    patch_offset,
                    target,
                    tramp as i64,
                    reloc.sym_name.clone(),
                ) {
                    veneer as i64
                } else {
                    target
                };
                patch_aarch64_pcrel(&mut merged.text, patch_offset, final_target, &site)
            }
            R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC => {
                parked_back.push(PendingImportReloc {
                    text_offset: reloc.text_offset,
                    import_index: usize::MAX,
                    rtype: reloc.rtype,
                    addend: tramp as i64,
                    anchor: tramp as i64,
                    target_section: NativeSymSection::Text,
                    slot_load: false,
                    sym_name: reloc.sym_name.clone(),
                });
                Ok(())
            }
            _ => unreachable!("the stub loop rejected every other rtype"),
        },
    )
}

/// Import name behind a [`PendingImportReloc::import_index`], for
/// diagnostics. Parked section references carry no import.
pub(crate) fn import_name(merged: &MergedNative, import_index: usize) -> &str {
    merged
        .imports
        .get(import_index)
        .map_or("<section reference>", |s| s.as_str())
}

/// Resolve a reference to an unresolved STB_WEAK UNDEF symbol to
/// address 0 (ELF behavior for a weak reference nothing on the link
/// line satisfies). A branch becomes a no-op, matching the GNU
/// linkers' AArch64 handling of branches to undefined weak symbols;
/// an address-materializing instruction is rewritten to produce the
/// constant 0 so the `if (fn) fn();` guard idiom reads a null
/// pointer. Instruction shapes outside the supported set are a
/// diagnostic, never a silent import.
fn resolve_weak_undef_to_zero(
    machine: NativeMachine,
    text: &mut [u8],
    patch_offset: usize,
    reloc: &NativeReloc,
    name: &str,
) -> Result<(), C5Error> {
    let unsupported = |what: &str| {
        link_err(
            Code::RELOCATION,
            MODULE,
            &format!("unresolved weak reference to `{name}`: cannot resolve {what} to address 0",),
        )
    };
    if patch_offset
        .checked_add(4)
        .is_none_or(|end| end > text.len())
    {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "relocation patch offset 0x{patch_offset:x} past end of text (len {})",
                text.len(),
            ),
        ));
    }
    use crate::c5::object::weak_undef as wu;
    let ok = match (machine, reloc.rtype) {
        (NativeMachine::Aarch64, R_AARCH64_CALL26) | (NativeMachine::Aarch64, R_AARCH64_JUMP26) => {
            wu::aarch64_branch_to_nop(text, patch_offset)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADR_PREL_PG_HI21) => {
            wu::aarch64_adrp_to_zero(text, patch_offset)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADD_ABS_LO12_NC) => {
            wu::aarch64_add_lo12_to_zero(text, patch_offset)
        }
        // An unrelaxed GOT pair: the page half takes the same rewrite as
        // ADR_PREL, the load half becomes the null address itself.
        (NativeMachine::Aarch64, R_AARCH64_ADR_GOT_PAGE) => {
            wu::aarch64_adrp_to_zero(text, patch_offset)
        }
        (NativeMachine::Aarch64, R_AARCH64_LD64_GOT_LO12_NC) => {
            wu::aarch64_got_load_to_zero(text, patch_offset)
        }
        (NativeMachine::X86_64, R_X86_64_PLT32) | (NativeMachine::X86_64, R_X86_64_PC32) => {
            // `r_offset` names the disp32 field; the instruction starts
            // one byte ahead for `call rel32`, three for a rip-relative
            // `lea`.
            (patch_offset >= 1 && wu::x86_64_branch_to_nop(text, patch_offset - 1))
                || (patch_offset >= 3 && wu::x86_64_lea_to_zero(text, patch_offset - 3))
        }
        (NativeMachine::X86_64, R_X86_64_GOTPCREL)
        | (NativeMachine::X86_64, R_X86_64_REX_GOTPCRELX) => {
            patch_offset >= 3 && wu::x86_64_got_load_to_zero(text, patch_offset - 3)
        }
        _ => return Err(unsupported(&reloc_desc(machine, reloc.rtype))),
    };
    if ok {
        Ok(())
    } else {
        Err(unsupported("the referencing instruction"))
    }
}

/// A patch site derives from an object's `r_offset`, which is
/// untrusted input, so every patcher checks its field is inside the
/// stream before indexing rather than panicking on the slice bound.
fn check_patch_bounds(text: &[u8], offset: usize, width: usize) -> Result<(), C5Error> {
    if offset.checked_add(width).is_none_or(|end| end > text.len()) {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "relocation patch offset 0x{offset:x} past end of text (len {})",
                text.len(),
            ),
        ));
    }
    Ok(())
}

fn apply_reloc(
    text: &mut [u8],
    patch_offset: usize,
    target: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    check_patch_bounds(text, patch_offset, 4)?;
    if site.machine == NativeMachine::Aarch64 && aarch64_pcrel_imm_field(site.rtype).is_some() {
        return patch_aarch64_pcrel(text, patch_offset, target, site);
    }
    // A `.long x - .` / `.quad x - .` word inside an executable
    // section. Its value is a distance, so the merged offsets it is
    // computed from carry it without the image base.
    if let Some((width, check)) = pcrel_data_field(site.machine, site.rtype) {
        check_patch_bounds(text, patch_offset, width as usize)?;
        let disp = target - patch_offset as i64;
        return write_pcrel_field(&mut text[patch_offset..], disp, width, check, site);
    }
    match (site.machine, site.rtype) {
        (NativeMachine::X86_64, R_X86_64_PLT32) | (NativeMachine::X86_64, R_X86_64_PC32) => {
            patch_x86_64_pc32(text, patch_offset, target, site)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADR_PREL_PG_HI21) => {
            patch_aarch64_adr_pg(text, patch_offset, target)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADD_ABS_LO12_NC) => {
            patch_aarch64_add_lo12(text, patch_offset, target)
        }
        // `adr`: a byte-granular 21-bit displacement split across
        // immlo (30:29) and immhi (23:5), so it cannot ride the
        // contiguous-field table above.
        (NativeMachine::Aarch64, R_AARCH64_ADR_PREL_LO21) => {
            let disp = target - patch_offset as i64;
            if !(-(1i64 << 20)..(1i64 << 20)).contains(&disp) {
                return Err(site.truncated(disp));
            }
            let d = disp as u32;
            let mut instr =
                u32::from_le_bytes(text[patch_offset..patch_offset + 4].try_into().unwrap());
            instr = (instr & 0x9f00_001f) | ((d & 3) << 29) | (((d >> 2) & 0x7_ffff) << 5);
            text[patch_offset..patch_offset + 4].copy_from_slice(&instr.to_le_bytes());
            Ok(())
        }
        // An object carrying a relocation form this linker has no
        // patcher for is an unsupported input, not a broken invariant.
        _ => Err(site.unsupported()),
    }
}

/// Write `S + A` where the value is a link-time constant -- a
/// reference to an `SHN_ABS` symbol. Only the forms whose field holds
/// an absolute value apply: a PC-relative or page-relative form over a
/// constant needs the site's runtime address, which an image the loader
/// places has only at load time.
fn apply_absolute_reloc(
    text: &mut [u8],
    patch_offset: usize,
    value: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    if site.machine == NativeMachine::Aarch64
        && let Some((group, signed, check)) = aarch64_movw_field(site.rtype)
    {
        use crate::c5::codegen::aarch64::patch;
        check_patch_bounds(text, patch_offset, 4)?;
        if let Some(bits) = check
            && !patch::movw_fits(value, bits, signed)
        {
            return Err(site.truncated(value));
        }
        let word = u32::from_le_bytes(text[patch_offset..patch_offset + 4].try_into().unwrap());
        let word = patch::movw_word(word, group, signed, value);
        text[patch_offset..patch_offset + 4].copy_from_slice(&word.to_le_bytes());
        return Ok(());
    }
    if let Some((width, check)) = super::image::abs_field(site.machine, site.rtype) {
        check_patch_bounds(text, patch_offset, width as usize)?;
        if !check.admits(value, width) {
            return Err(site.truncated(value));
        }
        let n = width as usize;
        text[patch_offset..patch_offset + n].copy_from_slice(&value.to_le_bytes()[..n]);
        return Ok(());
    }
    Err(site.unsupported())
}

/// Write a local-exec `TPREL(S + A)` into the field `site`'s relocation
/// names, or a local-dynamic offset taken from the thread pointer.
fn apply_tprel_reloc(
    text: &mut [u8],
    patch_offset: usize,
    value: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    use crate::c5::codegen::aarch64::patch;
    if let Some((width, check)) =
        x86_64_tpoff_field(site.rtype).or_else(|| tls_relax::x86_64_dtpoff_field(site.rtype))
        && site.machine == NativeMachine::X86_64
    {
        check_patch_bounds(text, patch_offset, width as usize)?;
        if !check.admits(value, width) {
            return Err(site.truncated(value));
        }
        let n = width as usize;
        text[patch_offset..patch_offset + n].copy_from_slice(&value.to_le_bytes()[..n]);
        return Ok(());
    }
    let Some(field) = aarch64_tprel_field(site.rtype)
        .or_else(|| aarch64_dtprel_field(site.rtype))
        .filter(|_| site.machine == NativeMachine::Aarch64)
    else {
        return Err(site.unsupported());
    };
    check_patch_bounds(text, patch_offset, 4)?;
    let word = u32::from_le_bytes(text[patch_offset..patch_offset + 4].try_into().unwrap());
    let word = match field {
        TprelField::Add { hi, check } => {
            let shift = if hi { 12 } else { 0 };
            if check && !(0..1i64 << (shift + 12)).contains(&value) {
                return Err(site.truncated(value));
            }
            (word & !(0xfff << 10)) | ((((value >> shift) & 0xfff) as u32) << 10)
        }
        TprelField::Movw(group, signed, check) => {
            if let Some(bits) = check
                && !patch::movw_fits(value, bits, signed)
            {
                return Err(site.truncated(value));
            }
            patch::movw_word(word, group, signed, value)
        }
        TprelField::Ldst(scale) => {
            let in_page = value & 0xfff;
            if in_page % scale as i64 != 0 {
                return Err(site.misaligned(in_page, scale));
            }
            (word & !(0xfff << 10)) | (((in_page / scale as i64) as u32) << 10)
        }
    };
    text[patch_offset..patch_offset + 4].copy_from_slice(&word.to_le_bytes());
    Ok(())
}

/// Width and overflow rule of the plain data field a PC-relative
/// relocation writes `S + A - P` into, for either machine.
pub(crate) fn pcrel_data_field(machine: NativeMachine, rtype: u32) -> Option<(u32, AbsCheck)> {
    match machine {
        NativeMachine::X86_64 => x86_64_pcrel_data_field(rtype),
        NativeMachine::Aarch64 => aarch64_pcrel_data_field(rtype),
    }
}

/// Store a PC-relative displacement into a `width`-byte field,
/// rejecting one the field's overflow rule does not admit.
pub(crate) fn write_pcrel_field(
    dst: &mut [u8],
    disp: i64,
    width: u32,
    check: AbsCheck,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    if !check.admits(disp, width) {
        return Err(site.truncated(disp));
    }
    let n = width as usize;
    dst[..n].copy_from_slice(&disp.to_le_bytes()[..n]);
    Ok(())
}

/// Write `(target - offset) / scale` into the contiguous signed
/// immediate [`aarch64_pcrel_imm_field`] describes. Covers the branch
/// and PC-relative-literal forms: CALL26 / JUMP26, CONDBR19,
/// LD_PREL_LO19 and TSTBR14.
fn patch_aarch64_pcrel(
    text: &mut [u8],
    offset: usize,
    target: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    let (lsb, width, scale) = aarch64_pcrel_imm_field(site.rtype).ok_or_else(|| {
        internal_err(
            MODULE,
            "patch_aarch64_pcrel: type carries no PC-relative immediate",
        )
    })?;
    check_patch_bounds(text, offset, 4)?;
    let disp = target - offset as i64;
    if disp.rem_euclid(scale as i64) != 0 {
        return Err(site.misaligned(disp, scale));
    }
    let units = disp / scale as i64;
    if !(-(1i64 << (width - 1))..(1i64 << (width - 1))).contains(&units) {
        return Err(site.truncated(disp));
    }
    let mask = ((1u32 << width) - 1) << lsb;
    let mut instr = u32::from_le_bytes(text[offset..offset + 4].try_into().unwrap());
    instr = (instr & !mask) | (((units as u32) << lsb) & mask);
    text[offset..offset + 4].copy_from_slice(&instr.to_le_bytes());
    Ok(())
}

fn patch_x86_64_pc32(
    text: &mut [u8],
    offset: usize,
    target: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    // ELF AMD64 ABI section 4.4.1: `R_X86_64_PC32` / `R_X86_64_PLT32`
    // resolve to (`S + A`) - `P` where `S` is the symbol value,
    // `A` the addend, and `P` the patch site. `apply_reloc`
    // passes the sum `S + A` in `target`; the subtraction lives
    // here so the contract matches [`patch_aarch64_pcrel`]'s.
    check_patch_bounds(text, offset, 4)?;
    let disp = target - offset as i64;
    if !(i32::MIN as i64..=i32::MAX as i64).contains(&disp) {
        return Err(site.truncated(disp));
    }
    text[offset..offset + 4].copy_from_slice(&(disp as i32).to_le_bytes());
    Ok(())
}

fn patch_aarch64_adr_pg(text: &mut [u8], offset: usize, target: i64) -> Result<(), C5Error> {
    crate::c5::codegen::aarch64::patch::patch_adrp(text, offset, offset as i64, target).map_err(
        |e| {
            link_err(
                Code::RELOCATION,
                MODULE,
                &e.describe(&format!("ADR_PREL_PG_HI21 at 0x{offset:x}")),
            )
        },
    )
}

fn patch_aarch64_add_lo12(text: &mut [u8], offset: usize, target: i64) -> Result<(), C5Error> {
    crate::c5::codegen::aarch64::patch::patch_lo12(text, offset, target).map_err(|e| {
        link_err(
            Code::RELOCATION,
            MODULE,
            &e.describe(&format!("ADD_ABS_LO12_NC at 0x{offset:x}")),
        )
    })
}

/// The `adrp` + low-12 pair materializes an address from the target
/// section's runtime vmaddr, which only the final-image writer knows,
/// so both halves park instead of patching in place. The low-12 half
/// is either an `add` immediate or one of the scaled load/store forms.
fn is_aarch64_text_pageref(machine: NativeMachine, rtype: u32) -> bool {
    matches!(machine, NativeMachine::Aarch64)
        && (matches!(
            rtype,
            R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
        ) || aarch64_ldst_lo12_scale(rtype).is_some())
}

/// A relocation whose value is an address rather than a distance
/// resolves only once the image's load address is fixed, which happens
/// in the writer. The merge pass parks these instead of patching, even
/// for a `.text` target whose merged offset it already knows.
fn needs_image_base(machine: NativeMachine, rtype: u32) -> bool {
    if rtype == R_PE_ADDR32NB {
        return true;
    }
    match machine {
        NativeMachine::Aarch64 => {
            is_aarch64_text_pageref(machine, rtype)
                || matches!(rtype, R_AARCH64_ABS64 | R_AARCH64_ABS32)
                // A MOVW group immediate holds a 16-bit group of the
                // target's runtime address.
                || aarch64_movw_field(rtype).is_some()
        }
        NativeMachine::X86_64 => x86_64_abs_field(rtype).is_some(),
    }
}

/// An x86-64 relocation whose value is a distance to or from the GOT
/// base. The writer places the GOT, so the merge parks every one.
fn is_x86_64_got_distance(machine: NativeMachine, rtype: u32) -> bool {
    machine == NativeMachine::X86_64
        && matches!(
            rtype,
            R_X86_64_GOTPC32 | R_X86_64_GOTPC64 | R_X86_64_GOTOFF64 | R_X86_64_PLTOFF64
        )
}

/// Relocation forms the parked-reference path can materialize once
/// the final-image writer commits each section's runtime address.
/// Screening them here, where the referencing symbol is still in
/// hand, keeps the diagnostic specific; the writers' own fallbacks
/// then only fire when a badc invariant broke.
fn parked_reloc_supported(machine: NativeMachine, rtype: u32) -> bool {
    needs_image_base(machine, rtype)
        || is_x86_64_got_distance(machine, rtype)
        || pcrel_data_field(machine, rtype).is_some()
        || match machine {
            NativeMachine::Aarch64 => aarch64_pcrel_imm_field(rtype).is_some(),
            NativeMachine::X86_64 => matches!(rtype, R_X86_64_PC32 | R_X86_64_PLT32),
        }
}

#[allow(clippy::too_many_arguments)]
fn park_section_ref(
    pending: &mut Vec<PendingImportReloc>,
    patch_offset: usize,
    reloc: &NativeReloc,
    (target_offset, anchor): (i64, i64),
    target_section: NativeSymSection,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    if !parked_reloc_supported(site.machine, reloc.rtype) {
        return Err(site.unsupported());
    }
    // The reference resolves once the final-image writer
    // knows the runtime vmaddr of the target's section. Park
    // it in the `pending_imports` queue with a sentinel
    // import index of `usize::MAX`; the writer picks it up
    // the same way it handles PLT imports. `target_section`
    // tells the writer whether to apply `text_vaddr`,
    // `data_vaddr`, or `data_vaddr + data_size` as the base.
    pending.push(PendingImportReloc {
        text_offset: patch_offset as u64,
        import_index: usize::MAX,
        rtype: reloc.rtype,
        addend: target_offset,
        anchor,
        target_section,
        slot_load: false,
        // Every writer materializes the page pair and its low-12
        // halves, so a failure there means a badc invariant broke and
        // the writer's own diagnostic says so. The rest a writer may
        // still decline, and `import_index` names no symbol for a
        // section reference, so those keep the name. They are the rare
        // forms, so the common parked reference costs no allocation.
        sym_name: (!is_aarch64_text_pageref(site.machine, reloc.rtype)).then(|| site.symbol.into()),
    });
    Ok(())
}

fn park_data_ref(
    pending: &mut Vec<PendingImportReloc>,
    patch_offset: usize,
    reloc: &NativeReloc,
    target: (i64, i64),
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    park_section_ref(
        pending,
        patch_offset,
        reloc,
        target,
        NativeSymSection::Data,
        site,
    )
}

/// Apply or park a `.rela.text` entry that [`merged_target`] resolved.
/// A `.text` target can be patched in place because the text segment's
/// vmaddr is anchored before the merge runs (except the aarch64 page
/// form, whose two halves the writer patches together); a data target
/// depends on the final-image writer's `.text`-to-`.data` gap, so it
/// is parked with the offset in the reloc's addend.
#[allow(clippy::too_many_arguments)]
fn resolve_merged_target(
    text: &mut [u8],
    branch_islands: &mut [Aarch64BranchIsland],
    pending: &mut Vec<PendingImportReloc>,
    applied: &mut Vec<AppliedTextReloc>,
    patch_offset: usize,
    reloc: &NativeReloc,
    (target, anchor): (MergedTarget, i64),
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    match target {
        MergedTarget::Text(off) => {
            if needs_image_base(site.machine, reloc.rtype)
                || is_x86_64_got_distance(site.machine, reloc.rtype)
            {
                park_section_ref(
                    pending,
                    patch_offset,
                    reloc,
                    (off, anchor),
                    NativeSymSection::Text,
                    site,
                )?;
            } else if site.machine == NativeMachine::Aarch64
                && matches!(reloc.rtype, R_AARCH64_CALL26 | R_AARCH64_JUMP26)
                && !aarch64_branch26_in_range(patch_offset, off)
                && let Some(veneer) = allocate_aarch64_veneer(
                    text,
                    branch_islands,
                    pending,
                    patch_offset,
                    off,
                    anchor,
                    Some(site.symbol.into()),
                )
            {
                apply_reloc(text, patch_offset, veneer as i64, site)?;
                applied.push(AppliedTextReloc {
                    text_offset: patch_offset as u64,
                    rtype: reloc.rtype,
                    target_text_offset: veneer as i64,
                });
            } else {
                apply_reloc(text, patch_offset, off, site)?;
                applied.push(AppliedTextReloc {
                    text_offset: patch_offset as u64,
                    rtype: reloc.rtype,
                    target_text_offset: off,
                });
            }
        }
        MergedTarget::Data(off) => {
            park_data_ref(pending, patch_offset, reloc, (off, anchor), site)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::c5::linker::object::parse_native_elf;
    use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};

    use crate::c5::object::elf_reloc_types::{
        R_AARCH64_CONDBR19, R_AARCH64_LD_PREL_LO19, R_AARCH64_TSTBR14, R_X86_64_32S,
    };

    /// A relocation site with no containing object, for exercising a
    /// patcher directly.
    /// An object carrying nothing, for a test that fills in one aspect.
    fn blank_object(machine: NativeMachine) -> NativeObject {
        NativeObject::empty(machine)
    }

    fn site(machine: NativeMachine, rtype: u32, offset: u64) -> RelocSite<'static> {
        RelocOrigin::merged(".text").at(machine, rtype, "gfar", offset)
    }

    /// A Mach-O input's unwind tables reach the merged streams: an imported
    /// personality routine through the import's slot, one another unit
    /// defines through a `.data` slot an `__eh_frame` field shares.
    #[test]
    fn unwind_tables_reach_the_merged_streams() {
        use crate::c5::linker::object::{CompactUnwindEntry, EhFrameInput, EhFrameInputField};
        let sym = |name: &str, section, value| NativeSymbol {
            name: name.into(),
            section,
            value,
            size: 0,
            binding: 1,
            kind: 2,
            visibility: 0,
            input_section: None,
        };
        let ret4: Vec<u8> = [0xd65f_03c0u32; 4]
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect();
        let mut lib = blank_object(NativeMachine::Aarch64);
        lib.text = ret4.clone();
        lib.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0),
            sym("my_personality", NativeSymSection::Text, 0),
        ];
        let mut a = blank_object(NativeMachine::Aarch64);
        a.text = [ret4.clone(), ret4].concat();
        a.rodata = alloc::vec![0; 16];
        a.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0),
            sym("f", NativeSymSection::Text, 0),
            sym("g", NativeSymSection::Text, 0x10),
            sym("__gxx_personality_v0", NativeSymSection::Undef, 0),
            sym("my_personality", NativeSymSection::Undef, 0),
            sym("table", NativeSymSection::RoData, 0),
        ];
        let entry = |text_offset, personality, lsda| CompactUnwindEntry {
            text_offset,
            encoding: 0x0400_0000,
            personality: Some((personality, 0)),
            lsda,
        };
        a.compact_unwind = alloc::vec![entry(0, 3, Some((5, 8))), entry(0x10, 4, None)];
        a.eh_frame = Some(EhFrameInput {
            bytes: alloc::vec![0; 32],
            fields: alloc::vec![
                EhFrameInputField {
                    offset: 8,
                    width: 8,
                    target: (2, 4),
                    got: false,
                },
                EhFrameInputField {
                    offset: 16,
                    width: 4,
                    target: (4, 0),
                    got: true,
                },
            ],
            fdes: alloc::vec![0],
        });
        let objs = [lib, a];
        let merged = link_native_objects_with_shared_libs(&objs, true, &[]).expect("link");
        let at = |name: &str| merged.defined[name].value;
        let import = merged
            .imports
            .iter()
            .position(|n| n == "__gxx_personality_v0")
            .expect("the imported routine");
        let slot = match merged.compact_unwind[1].personality {
            Some(PointerSlot::Data(slot)) => slot,
            other => panic!("the defined routine's slot: {other:?}"),
        };
        assert_eq!(
            merged.compact_unwind,
            [
                CompactUnwind {
                    text_offset: at("f"),
                    encoding: 0x0400_0000,
                    personality: Some(PointerSlot::Import(import)),
                    lsda: Some(at("table") + 8),
                },
                CompactUnwind {
                    text_offset: at("g"),
                    encoding: 0x0400_0000,
                    personality: Some(PointerSlot::Data(slot)),
                    lsda: None,
                },
            ]
        );
        assert!(
            merged.data_abs_relocs.iter().any(|r| r.slot_offset == slot
                && matches!(r.target, MergedTarget::Text(t) if t as u64 == at("my_personality"))),
            "the slot holds the routine's address"
        );
        let block = &merged.eh_frame[0];
        assert_eq!(
            block.fields.iter().map(|f| f.target).collect::<Vec<_>>(),
            [
                EhFrameTarget::Text(at("g") + 4),
                EhFrameTarget::Slot(PointerSlot::Data(slot)),
            ]
        );
        assert_eq!(block.fdes, [(0, at("g") + 4)]);
    }

    /// The fold keeps one copy of each distinct string and maps every
    /// unit-local offset onto it, interior and out-of-range included.
    #[test]
    fn debug_str_fold_shares_one_copy_of_each_string() {
        let a: &[u8] = b"\0int\0Shape\0";
        let b: &[u8] = b"\0Shape\0width\0";
        let empty: &[u8] = b"";
        let fold = DebugStrFold::from_blobs([a, b, empty].into_iter());
        assert_eq!(fold.at(0, 0), 0, "the empty string sits at 0");
        assert_eq!(fold.at(1, 0), 0);
        assert_eq!(fold.at(0, 1), 1, "`int` follows it");
        assert_eq!(fold.at(0, 5), 5, "`Shape` follows `int`");
        assert_eq!(fold.at(1, 1), 5, "the second unit shares that copy");
        assert_eq!(fold.at(1, 7), 11, "`width` is the only new string");
        assert_eq!(fold.at(0, 6), 6, "an interior offset names the tail");
        assert_eq!(fold.at(0, 11), 0, "past the blob names nothing");
        assert_eq!(fold.at(2, 0), 0, "a unit with no pool names nothing");
        assert_eq!(fold.at(9, 0), 0, "nor does an out-of-range unit");
        assert_eq!(fold.into_bytes(), b"\0int\0Shape\0width\0");
    }

    /// Reference words GNU ld 2.46.1 wrote for
    /// `b.eq gfar` / `ldr x0, gfar` / `tbz x1, #3, gfar` at
    /// `.text` 0x400000 with `gfar` at 0x400010, taken from
    /// `objdump -s -j .text`. Each patcher must reproduce them from
    /// the same `S + A` and `P`.
    #[test]
    fn aarch64_pcrel_patchers_match_gnu_ld() {
        // (rtype, site offset, unpatched word, ld's word)
        let cases: &[(u32, usize, u32, u32)] = &[
            (R_AARCH64_CONDBR19, 0x0, 0x5400_0000, 0x5400_0080),
            (R_AARCH64_LD_PREL_LO19, 0x4, 0x5800_0000, 0x5800_0060),
            (R_AARCH64_TSTBR14, 0x8, 0x3618_0001, 0x3618_0041),
            (R_AARCH64_CALL26, 0xc, 0x9400_0000, 0x9400_0001),
        ];
        for &(rtype, off, before, want) in cases {
            let mut text = alloc::vec![0u8; 0x20];
            text[off..off + 4].copy_from_slice(&before.to_le_bytes());
            patch_aarch64_pcrel(
                &mut text,
                off,
                0x10,
                &site(NativeMachine::Aarch64, rtype, off as u64),
            )
            .expect("an in-range displacement patches");
            let got = u32::from_le_bytes(text[off..off + 4].try_into().unwrap());
            assert_eq!(
                got,
                want,
                "{} wrote {got:#010x}, GNU ld wrote {want:#010x}",
                reloc_desc(NativeMachine::Aarch64, rtype),
            );
        }
    }

    /// A local-exec load / store takes its offset's bits `[11:0]` scaled by the
    /// access size (AAELF64 `TLSLE_LDST<n>_TPREL_LO12_NC`); a misaligned one fails.
    #[test]
    fn aarch64_tprel_load_store_scales_its_offset() {
        use crate::c5::object::elf_reloc_types::R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC;
        let ldr = 0xB940_0109u32; // ldr w9, [x8]
        let s = site(
            NativeMachine::Aarch64,
            R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC,
            0,
        );
        let mut text = ldr.to_le_bytes().to_vec();
        apply_tprel_reloc(&mut text, 0, 0x1234, &s).expect("aligned offset");
        let word = u32::from_le_bytes(text[..4].try_into().unwrap());
        assert_eq!(word, ldr | ((0x234 / 4) << 10));
        let mut text = ldr.to_le_bytes().to_vec();
        assert!(apply_tprel_reloc(&mut text, 0, 0x1236, &s).is_err());
    }

    /// `R_AARCH64_ADR_PREL_LO21` splits its displacement across immlo
    /// and immhi; the patcher must agree with the shared `adr` encoder
    /// for a byte-granular target, and reject one past +-1 MiB.
    #[test]
    fn aarch64_adr_patcher_matches_the_shared_encoder() {
        use crate::c5::codegen::aarch64::encode::{Reg, enc_adr};
        for disp in [0x10i32, -0x24, (1 << 20) - 1, -(1 << 20)] {
            let mut text = alloc::vec![0u8; 4];
            text[..4].copy_from_slice(&enc_adr(Reg(7), 0).word.to_le_bytes());
            apply_reloc(
                &mut text,
                0,
                disp as i64,
                &site(NativeMachine::Aarch64, R_AARCH64_ADR_PREL_LO21, 0),
            )
            .expect("an in-range displacement patches");
            let got = u32::from_le_bytes(text[..4].try_into().unwrap());
            assert_eq!(got, enc_adr(Reg(7), disp).word, "disp {disp:#x}");
        }
        let mut text = alloc::vec![0u8; 4];
        text[..4].copy_from_slice(&enc_adr(Reg(7), 0).word.to_le_bytes());
        apply_reloc(
            &mut text,
            0,
            1 << 20,
            &site(NativeMachine::Aarch64, R_AARCH64_ADR_PREL_LO21, 0),
        )
        .expect_err("a displacement past +-1 MiB is a link error");
    }

    /// GNU ld reports `relocation truncated to fit` at 0x40000 for
    /// TSTBR14 and at 0x110000 for CONDBR19 / LD_PREL_LO19, and links
    /// both without complaint one unit inside the field's range.
    #[test]
    fn aarch64_pcrel_range_checks_match_gnu_ld() {
        // (rtype, first rejected displacement)
        let cases: &[(u32, i64)] = &[
            (R_AARCH64_TSTBR14, 1 << 15),
            (R_AARCH64_CONDBR19, 1 << 20),
            (R_AARCH64_LD_PREL_LO19, 1 << 20),
            (R_AARCH64_CALL26, 1 << 27),
        ];
        for &(rtype, limit) in cases {
            let mut text = alloc::vec![0u8; 8];
            let s = site(NativeMachine::Aarch64, rtype, 0);
            patch_aarch64_pcrel(&mut text, 0, limit - 4, &s)
                .unwrap_or_else(|e| panic!("{limit:#x}-4 is in range: {e}"));
            patch_aarch64_pcrel(&mut text, 0, -limit, &s)
                .unwrap_or_else(|e| panic!("-{limit:#x} is in range: {e}"));
            let over = patch_aarch64_pcrel(&mut text, 0, limit, &s)
                .expect_err("a displacement past the field's range is a link error");
            assert!(
                alloc::format!("{over}").contains("relocation truncated to fit"),
                "range diagnostic must read like GNU ld's: {over}"
            );
            patch_aarch64_pcrel(&mut text, 0, -limit - 4, &s)
                .expect_err("a displacement past the field's negative range is a link error");
            patch_aarch64_pcrel(&mut text, 0, 2, &s)
                .expect_err("an unaligned displacement has no encoding");
        }
    }

    /// A `.long x - .` / `.quad x - .` word inside `.text`. GNU ld
    /// 2.46.1 wrote `2c 00 10 00` and `28 00 10 00 00 00 00 00` for
    /// `gdata` at 0x500030 with the words at 0x400004 and 0x400008.
    #[test]
    fn aarch64_pcrel_data_words_match_gnu_ld() {
        use crate::c5::object::elf_reloc_types::{R_AARCH64_PREL32, R_AARCH64_PREL64};
        let mut text = alloc::vec![0u8; 0x20];
        let s32 = site(NativeMachine::Aarch64, R_AARCH64_PREL32, 4);
        apply_reloc(&mut text, 4, 0x10_0030, &s32).expect("PREL32 in text applies");
        assert_eq!(text[4..8], [0x2c, 0x00, 0x10, 0x00]);
        let s64 = site(NativeMachine::Aarch64, R_AARCH64_PREL64, 8);
        apply_reloc(&mut text, 8, 0x10_0030, &s64).expect("PREL64 in text applies");
        assert_eq!(
            text[8..16],
            [0x28, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        // AAELF64 checks PREL32 as `-2^31 <= X < 2^32`.
        apply_reloc(&mut text, 4, 0x1_0000_0004, &s32)
            .expect_err("a displacement past 32 bits is a link error");
    }

    /// An unsupported type names the ABI type, the symbol and the
    /// containing object, and is a link error rather than an internal
    /// one.
    #[test]
    fn unsupported_type_names_the_type_symbol_and_object() {
        use crate::c5::linker::object::InputSection;
        let sections = alloc::vec![InputSection {
            name: ".init.text".to_string(),
            family: SectionFamily::Text,
            offset: 0,
            size: 0x40,
            align: 4,
        }];
        let origin = RelocOrigin::in_input("image.o", &sections, SectionFamily::Text);
        // R_AARCH64_MOVW_PREL_G0 has no patcher in the native path.
        let e = origin
            .at(NativeMachine::Aarch64, 287, "entry", 0x30)
            .unsupported();
        assert_eq!(
            alloc::format!("{e}"),
            "error: image.o(.init.text+0x30): unsupported R_AARCH64_MOVW_PREL_G0 (287) \
             against symbol `entry` [B6012] [relocation]"
        );
    }

    /// One output section takes every contribution of its name: a read-only
    /// one and a relocated one land together in the relocated region,
    /// rather than an extent spanning both regions and what lies between.
    #[test]
    fn a_named_section_with_read_only_and_relocated_parts_is_one_region() {
        use crate::c5::linker::object::{InputSection, NativeSymbol};
        let sec = |name: &str, family, offset, size| InputSection {
            name: name.to_string(),
            family,
            offset,
            size,
            align: 8,
        };
        let sym = |name: &str, section| NativeSymbol {
            name: name.to_string(),
            section,
            value: 0,
            size: 8,
            binding: 1,
            kind: 1,
            visibility: 0,
            input_section: None,
        };
        let mut a = NativeObject::empty(NativeMachine::X86_64);
        a.rodata = alloc::vec![0x11; 8];
        a.sections = alloc::vec![sec("grp", SectionFamily::RoData, 0, 8)];
        a.symbols = alloc::vec![sym("a_part", NativeSymSection::RoData)];
        let mut b = NativeObject::empty(NativeMachine::X86_64);
        b.rodata = alloc::vec![0x22; 64];
        b.relro = alloc::vec![0x33; 8];
        b.sections = alloc::vec![
            sec(".rodata", SectionFamily::RoData, 0, 64),
            sec("grp", SectionFamily::RelRo, 0, 8),
        ];
        b.symbols = alloc::vec![sym("b_part", NativeSymSection::RelRo)];
        let merged = link_native_objects(&[a, b]).expect("link");
        let grp = (merged.named_sections.iter())
            .find(|n| n.name == "grp")
            .expect("grp");
        assert!(grp.size <= 24, "{grp:?}");
        let relro = merged.data_ro_len as u64..merged.data_relro_len as u64;
        for name in ["a_part", "b_part"] {
            let at = merged.defined[name].value;
            assert!(relro.contains(&at) && (grp.offset..grp.offset + grp.size).contains(&at));
        }
        let at = merged.defined["a_part"].value as usize;
        assert_eq!(merged.data[at..at + 8], [0x11; 8]);
    }

    /// A section symbol has no name of its own; a diagnostic names the
    /// input section it stands for.
    #[test]
    fn a_section_symbol_is_named_by_its_section_in_a_diagnostic() {
        use crate::c5::linker::object::{InputSection, NativeSymbol};
        let sec = |name: &str, family, offset, size| InputSection {
            name: name.to_string(),
            family,
            offset,
            size,
            align: 8,
        };
        let sections = alloc::vec![
            sec(".text", SectionFamily::Text, 0, 0x40),
            sec(".rodata", SectionFamily::RoData, 0, 0),
            sec(".rodata.jump_tables", SectionFamily::RoData, 0, 0x40),
            sec(".rodata.str1.1", SectionFamily::RoData, 0x40, 0x10),
            sec(".tbss", SectionFamily::Tbss, 0, 8),
        ];
        let sym = |name: &str, section, value, kind| NativeSymbol {
            name: name.to_string(),
            section,
            value,
            size: 0,
            binding: 0,
            kind,
            visibility: 0,
            input_section: None,
        };
        let origin = RelocOrigin::in_input("t.o", &sections, SectionFamily::Text);
        for (s, want) in [
            (
                sym("", NativeSymSection::RoData, 0, STT_SECTION),
                ".rodata.jump_tables",
            ),
            (
                sym("", NativeSymSection::RoData, 0x40, STT_SECTION),
                ".rodata.str1.1",
            ),
            (sym("", NativeSymSection::Tls, 0, STT_SECTION), ".tbss"),
            (sym("f", NativeSymSection::Text, 0, STT_FUNC), "f"),
        ] {
            assert_eq!(origin.symbol_name(&s), want);
        }
        let s = sym("", NativeSymSection::RoData, 0, STT_SECTION);
        let site = origin.at(
            NativeMachine::X86_64,
            R_X86_64_32S,
            origin.symbol_name(&s),
            0xd,
        );
        assert_eq!(
            alloc::format!("{}", site.absolute_in_pie(false)),
            "error: t.o(.text+0xd): R_X86_64_32S (11) against symbol `.rodata.jump_tables` can \
             not be used when making a position-independent executable: the reference needs an \
             absolute address, which no load address supplies [B6012] [relocation]"
        );
    }

    /// An absolute form in a position-independent image is refused on
    /// the reference, not on a missing patcher, and names the output
    /// kind.
    #[test]
    fn an_absolute_in_a_pie_names_the_constraint_and_the_output_kind() {
        let origin = RelocOrigin::in_named_section("t.o", ".text");
        let site = origin.at(NativeMachine::X86_64, R_X86_64_32S, "per_slot_base", 0x4);
        assert_eq!(
            alloc::format!("{}", site.absolute_in_pie(false)),
            "error: t.o(.text+0x4): R_X86_64_32S (11) against symbol `per_slot_base` can not \
             be used when making a position-independent executable: the reference needs an \
             absolute address, which no load address supplies [B6012] [relocation]"
        );
        assert_eq!(
            alloc::format!("{}", site.absolute_in_pie(true)),
            "error: t.o(.text+0x4): R_X86_64_32S (11) against symbol `per_slot_base` can not \
             be used when making a shared object: the reference needs an absolute address, \
             which no load address supplies [B6012] [relocation]"
        );
    }

    /// Single-TU link: `main` + a helper in the same source.
    /// Exercises the section-concat + symbol-table population
    /// path. Cross-unit symbol resolution lands once the
    /// compile path drops the "must define main" check for
    /// `OutputKind::Relocatable` builds (currently
    /// `Compiler::compile()` errors without a main; the
    /// per-TU compile-then-link surface is a separate task).
    #[test]
    fn single_unit_link_records_defined_symbols() {
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let obj = compile_native(
            "int helper(void){return 7;}\nint main(void){return helper();}\n",
            target,
            opts,
        );
        let merged = link_native_objects(&[obj]).expect("link");
        let helper = merged
            .defined
            .get("helper")
            .expect("helper symbol in merged defined table");
        assert!(matches!(helper.section, NativeSymSection::Text));
        assert!(helper.size > 0);
        let main_sym = merged
            .defined
            .get("main")
            .expect("main symbol in merged defined table");
        assert!(matches!(main_sym.section, NativeSymSection::Text));
        // Sanity: every pending import resolves to a real
        // import slot or is parked as a data ref
        // (`usize::MAX`).
        for p in &merged.pending_imports {
            assert!(
                p.import_index == usize::MAX || p.import_index < merged.imports.len(),
                "pending import index {} out of range",
                p.import_index,
            );
        }
    }

    /// Cross-TU call resolves at link time. `b.c` defines
    /// `helper`; `a.c` extern-declares it and calls. After
    /// `link_native_objects`, the `bl 0x0` placeholder in a's
    /// `.text` has its imm26 patched to reach b's `helper`
    /// body at the merged offset, and `helper` no longer parks
    /// in `pending_imports`. Pins the end-to-end relocatable
    /// path: codegen emits the placeholder + reloc, reader
    /// surfaces the UNDEF symbol, link pass resolves in place.
    #[test]
    fn cross_unit_call_resolves_to_defined_symbol() {
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);

        let a = compile_native_with(
            "int helper(void); int caller(void){return helper();}\n",
            target,
            opts.clone(),
            copts.clone(),
        );
        let b = compile_native_with("int helper(void){return 7;}\n", target, opts, copts);

        // Snapshot a.o's text for a before-vs-after compare on
        // the patch site.
        let a_text_before = a.text.clone();
        let helper_call_site = a
            .text_relocs
            .iter()
            .find(|r| {
                a.symbols
                    .get(r.sym_idx)
                    .map(|s| s.name == "helper")
                    .unwrap_or(false)
            })
            .map(|r| r.offset as usize)
            .expect("a.o should carry a CALL26 reloc against helper");
        let placeholder = u32::from_le_bytes(
            a_text_before[helper_call_site..helper_call_site + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!(
            placeholder & 0x03ff_ffff,
            0,
            "expected bl placeholder's imm26 to be zero pre-link",
        );

        let merged = link_native_objects(&[a, b]).expect("link");
        let helper_def = merged
            .defined
            .get("helper")
            .expect("helper landed in merged defined table");
        assert!(matches!(helper_def.section, NativeSymSection::Text));

        // Every reloc against `helper` in the merged image
        // should have been resolved in place; nothing parks in
        // `pending_imports` with `helper` as its target.
        for p in &merged.pending_imports {
            let name = &merged.imports[p.import_index];
            assert_ne!(
                name, "helper",
                "expected helper reloc to resolve in place, but it parked as import",
            );
        }

        // Post-link the imm26 should reach helper_def.value
        // from helper_call_site. Decode + compare.
        let patched = u32::from_le_bytes(
            merged.text[helper_call_site..helper_call_site + 4]
                .try_into()
                .unwrap(),
        );
        let imm26 = patched & 0x03ff_ffff;
        let words = if imm26 & (1 << 25) != 0 {
            (imm26 | 0xfc00_0000) as i32 as i64
        } else {
            imm26 as i64
        };
        let resolved = helper_call_site as i64 + (words << 2);
        assert_eq!(
            resolved as u64, helper_def.value,
            "post-link bl should reach helper at 0x{:x}, got 0x{resolved:x}",
            helper_def.value,
        );
    }

    /// Where the loader binds data slots, a static pointer to a libc function
    /// is relocated against the import's own symbol, not a forwarding body,
    /// and the link leaves it to the writer without a call stub; an ELF
    /// executable placed at its link address holds the stub instead, which it
    /// publishes as the import's address.
    #[test]
    fn a_static_pointer_to_a_libc_function_names_the_import() {
        for (target, symbol) in [
            (Target::MacOSAarch64, "_puts"),
            (Target::LinuxX64, "puts"),
            (Target::LinuxAarch64, "puts"),
        ] {
            let mut opts = NativeOptions::new().with_debug_info(false);
            opts.output_kind = OutputKind::Relocatable;
            // The unit's `.eh_frame` relocates against its text.
            opts.unwind_tables = false;
            let obj = compile_native_with(
                "#include <stdio.h>\nint (*fp)(const char *) = puts;\n\
                 int main(void) { return fp == 0; }\n",
                target,
                opts,
                crate::CompileOptions::default(),
            );
            let slots: Vec<&str> = (obj.data_relocs.iter().chain(&obj.relro_relocs))
                .map(|r| obj.symbols[r.sym_idx].name.as_str())
                .collect();
            assert_eq!(slots, [symbol], "{target:?}");
            assert!(
                !obj.symbols
                    .iter()
                    .any(|s| s.section == NativeSymSection::Text && s.name.contains("puts")),
                "{target:?}: no forwarding body: {:?}",
                obj.symbols
            );
            let objs = [obj];
            let mut merged = link_native_objects(&objs).expect("link");
            assert_eq!(merged.data_import_refs.len(), 1, "{target:?}");
            let stubs = emit_plt_for(&mut merged, target, false).expect("plt");
            assert_eq!(merged.data_import_refs.len(), 1, "{target:?}: left to bind");
            assert!(
                stubs.is_empty(),
                "{target:?}: no stub for an import nothing calls"
            );
            if target != Target::MacOSAarch64 {
                let mut placed = link_native_objects(&objs).expect("link");
                let stubs = emit_plt_for(&mut placed, target, true).expect("plt");
                assert!(placed.data_import_refs.is_empty(), "{target:?}");
                assert_eq!(stubs.len(), 1, "{target:?}");
                assert_eq!(
                    placed.stub_address_imports.iter().collect::<Vec<_>>(),
                    [&stubs[0].import_index],
                    "{target:?}"
                );
            }
        }
    }

    /// An otherwise-undefined reference resolves against a shared
    /// library's exports: the executable link succeeds instead of
    /// erroring, the symbol becomes a load-time import, and the
    /// library is recorded as a DT_NEEDED dependency by its SONAME.
    #[test]
    fn shared_library_data_object_resolves_as_data_import() {
        // A reference to a shared library's data object (a `STT_OBJECT`
        // export) must resolve to the object's address through the GOT --
        // a slot read -- not to a PLT stub, whose bytes are code. The
        // `data_exports` set drives this: it marks the site the way a
        // `#pragma binding(data ...)` local's is marked, so the PLT pass
        // skips a call stub for it.
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let src = "extern unsigned short tbl[]; int f(void){ return tbl[3]; }\n";
        let obj = compile_native_with(src, target, opts, copts);

        let names = |n: &str| core::iter::once(alloc::string::String::from(n)).collect();
        let lib = SharedLibrary {
            soname: alloc::string::String::from("libext.so.1"),
            machine: NativeMachine::Aarch64,
            exports: names("tbl"),
            slot_exports: Default::default(),
            data_exports: names("tbl"),
            tls_exports: Default::default(),
            object_sizes: Default::default(),
            export_symbols: alloc::collections::BTreeMap::new(),
            export_versions: alloc::collections::BTreeMap::new(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        let merged = link_native_objects_with_shared_libs(&[obj], false, &[lib])
            .expect("link resolves the data object against the shared library");
        let idx = merged
            .imports
            .iter()
            .position(|n| n == "tbl")
            .expect("tbl recorded as an import");
        assert!(
            merged
                .pending_imports
                .iter()
                .filter(|p| p.import_index == idx)
                .all(|p| p.slot_load),
            "a shared-library data object must route as a slot read, not a call stub",
        );
    }

    /// A shared library's unresolved function is a load-time import the
    /// loader's global scope resolves on ELF; a PE import names its DLL,
    /// so a DLL link reports the same reference undefined.
    #[test]
    fn a_dll_link_reports_a_reference_no_library_supplies() {
        let src = "int host_fn(void);\nint f(void) { return host_fn(); }\n";
        for target in [Target::LinuxX64, Target::WindowsX64, Target::WindowsAarch64] {
            let mut opts = NativeOptions::new().with_debug_info(false);
            opts.output_kind = OutputKind::Relocatable;
            let copts = crate::CompileOptions::default().with_no_entry_point(true);
            let obj = compile_native_with(src, target, opts, copts);
            let link = LinkOptions {
                allow_undefined: true,
                shared: true,
                format: target.binary_format(),
                ..Default::default()
            };
            let got = link_native_objects_with(core::slice::from_ref(&obj), &[], &link);
            if target.binary_format() == BinaryFormat::Pe {
                let err = got.err().map(|e| e.to_string()).unwrap_or_default();
                assert!(
                    err.contains("undefined reference to `host_fn`"),
                    "{target:?}: {err}"
                );
            } else {
                assert!(got.expect("ELF admits it").flat_imports.contains("host_fn"));
            }
        }
    }

    /// A shared library's own undefined references: the host supplies
    /// both at load time, so both become imports, but only the call gets
    /// a stub. A stub for the data symbol would leave every read of it
    /// returning the stub's instruction bytes.
    #[test]
    fn shared_library_undefined_data_reference_takes_no_call_stub() {
        let src = "extern int host_var;\nextern int host_fn(void);\n\
                   int read_var(void) { return host_var; }\n\
                   int call_fn(void) { return host_fn(); }\n";
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let mut opts = NativeOptions::new().with_debug_info(false);
            opts.output_kind = OutputKind::Relocatable;
            let copts = crate::CompileOptions::default().with_no_entry_point(true);
            let obj = compile_native_with(src, target, opts, copts);
            let mut merged = link_native_objects_with_options(&[obj], true)
                .expect("a shared library admits both undefined references");
            let idx = |n: &str| {
                merged
                    .imports
                    .iter()
                    .position(|i| i == n)
                    .unwrap_or_else(|| panic!("{target:?}: {n} recorded as an import"))
            };
            let (data, code) = (idx("host_var"), idx("host_fn"));
            // `(sites reading the slot, sites branching)` per import.
            let sites = |i: usize| -> (usize, usize) {
                let mut counts = (0usize, 0usize);
                for p in merged
                    .pending_imports
                    .iter()
                    .filter(|p| p.import_index == i)
                {
                    if p.slot_load {
                        counts.0 += 1;
                    } else {
                        counts.1 += 1;
                    }
                }
                counts
            };
            let (data_reads, data_branches) = sites(data);
            assert!(
                data_reads > 0 && data_branches == 0,
                "{target:?}: every site of an undefined data reference reads its slot, \
                 got {data_reads} read(s) and {data_branches} branch(es)",
            );
            let (code_reads, code_branches) = sites(code);
            assert!(
                code_branches > 0 && code_reads == 0,
                "{target:?}: a call site branches, got {code_reads} read(s) and \
                 {code_branches} branch(es)",
            );
            let plt = emit_plt_for(&mut merged, target, false).expect("plt pass");
            assert!(
                plt.iter().all(|t| t.import_index != data),
                "{target:?}: the data import must get no call stub",
            );
            assert!(
                plt.iter().any(|t| t.import_index == code),
                "{target:?}: the call must get a stub",
            );
        }
    }

    #[test]
    fn shared_library_export_resolves_undefined_reference() {
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let src = "int ext_fn(void); int caller(void){ return ext_fn(); }\n";
        let caller = compile_native_with(src, target, opts.clone(), copts.clone());

        // With no provider, an executable link rejects the reference.
        let unresolved = compile_native_with(src, target, opts, copts);
        let err = link_native_objects(&[unresolved]).unwrap_err();
        assert!(
            alloc::format!("{err}").contains("ext_fn"),
            "expected an undefined-reference error naming ext_fn, got {err}",
        );

        // A shared library that exports it turns the reference into a
        // load-time import and records the library as DT_NEEDED.
        let lib = SharedLibrary {
            soname: alloc::string::String::from("libext.so.1"),
            machine: NativeMachine::Aarch64,
            exports: core::iter::once(alloc::string::String::from("ext_fn")).collect(),
            slot_exports: Default::default(),
            data_exports: alloc::collections::BTreeSet::new(),
            tls_exports: Default::default(),
            object_sizes: Default::default(),
            export_symbols: alloc::collections::BTreeMap::new(),
            export_versions: alloc::collections::BTreeMap::new(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        let merged = link_native_objects_with_shared_libs(&[caller], false, &[lib])
            .expect("link resolves ext_fn against the shared library");
        assert!(
            merged.dylibs.iter().any(|d| d == "libext.so.1"),
            "DT_NEEDED should include the shared library, got {:?}",
            merged.dylibs,
        );
        assert!(
            merged.imports.iter().any(|n| n == "ext_fn"),
            "ext_fn should be recorded as a runtime import",
        );
    }

    /// A file-scope function-pointer table entry naming a shared-library
    /// import (`static fn t = ext_fn;`, an address-of-import static
    /// initializer) links instead of erroring, and the PLT pass turns the
    /// data slot into a
    /// stub-targeting DataAbsReloc so the slot holds a valid pointer.
    #[test]
    fn shared_library_function_pointer_in_data_resolves_via_stub() {
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let src = "int ext_fn(void);\n\
                   int (*tbl)(void) = ext_fn;\n\
                   int use_tbl(void){ return tbl != 0; }\n";
        let obj = compile_native_with(src, target, opts, copts);
        let lib = SharedLibrary {
            soname: alloc::string::String::from("libext.so.1"),
            machine: NativeMachine::Aarch64,
            exports: core::iter::once(alloc::string::String::from("ext_fn")).collect(),
            slot_exports: Default::default(),
            data_exports: alloc::collections::BTreeSet::new(),
            tls_exports: Default::default(),
            object_sizes: Default::default(),
            export_symbols: alloc::collections::BTreeMap::new(),
            export_versions: alloc::collections::BTreeMap::new(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        let mut merged = link_native_objects_with_shared_libs(&[obj], false, &[lib])
            .expect("a data reference to a shared-library import must link");
        assert!(
            !merged.data_import_refs.is_empty(),
            "the function pointer in data should be recorded as a data import",
        );
        let before = merged.data_abs_relocs.len();
        let _ = emit_aarch64_plt(&mut merged, DataImportSlots::Stub).expect("plt pass");
        assert!(
            merged.data_abs_relocs.len() > before,
            "the PLT pass should emit a stub-targeting DataAbsReloc for the data import",
        );
    }

    /// A `b <target>` tail call (R_AARCH64_JUMP26, type 282, emitted by
    /// other toolchains' objects) patches its 26-bit branch immediate
    /// exactly like a `bl` CALL26, rather than erroring as an
    /// unimplemented relocation.
    #[test]
    fn jump26_reloc_patches_branch_immediate() {
        let mut text = alloc::vec![0u8; 0x40];
        // Branch from offset 0 to offset 0x20: imm26 = 0x20 >> 2 = 8.
        apply_reloc(
            &mut text,
            0,
            0x20,
            &site(NativeMachine::Aarch64, R_AARCH64_JUMP26, 0),
        )
        .expect("JUMP26 must be an implemented relocation");
        let instr = u32::from_le_bytes(text[0..4].try_into().unwrap());
        assert_eq!(
            instr & 0x03ff_ffff,
            8,
            "JUMP26 imm26 should encode the 0x20-byte forward branch",
        );
    }

    /// Linking the same TU twice triggers the duplicate-
    /// definition guard: every `STB_GLOBAL` defined symbol
    /// (main, helper, ...) appears in both objects.
    #[test]
    fn duplicate_global_definition_errors() {
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let a = compile_native("int main(void){return 0;}\n", target, opts.clone());
        let b = compile_native("int main(void){return 0;}\n", target, opts);
        let err = link_native_objects(&[a, b]).unwrap_err();
        assert!(
            err.to_string().contains("multiple definition of"),
            "unexpected error: {err}",
        );
    }

    /// `emit_x86_64_plt` materializes one trampoline per
    /// unique import the merged image reaches for, then
    /// patches each call site's disp32 to reach its
    /// trampoline. Pins the shape: one `printf` import + one
    /// `puts` import => two trampolines past the original
    /// `.text` payload, each starting with `FF 25` (jmp
    /// qword ptr [rip + disp32]).
    #[test]
    fn emit_x86_64_plt_materializes_one_trampoline_per_import() {
        let target = Target::LinuxX64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        // `#include <stdio.h>` brings printf + puts into the
        // imports table even though only one is called;
        // calling both pins the trampoline emit for both.
        let a = compile_native_with(
            "#include <stdio.h>\nint hello(void) { return printf(\"hi\\n\") + puts(\"bye\"); }\n",
            target,
            opts,
            copts,
        );
        let mut merged = link_native_objects(&[a]).expect("link");
        let text_pre = merged.text.len();
        let pending_pre = merged.pending_imports.len();
        assert!(
            pending_pre >= 2,
            "expected at least two pending imports (printf + puts), got {pending_pre}",
        );

        let trampolines = emit_x86_64_plt(&mut merged, DataImportSlots::Stub).expect("plt");
        assert!(
            trampolines.len() >= 2,
            "expected >= 2 trampolines for printf + puts, got {}",
            trampolines.len(),
        );
        // Every PLT-resolvable pending import got lowered to a
        // trampoline; only `<data-ref>` parks (import_index ==
        // usize::MAX, surfaced by `park_data_ref`) remain.
        for r in &merged.pending_imports {
            assert_eq!(
                r.import_index,
                usize::MAX,
                "emit_x86_64_plt should drain every non-data-ref pending import",
            );
        }
        // Trampolines are appended past the original text.
        for t in &trampolines {
            assert!(
                t.text_offset >= text_pre,
                "trampoline @ {:#x} should sit past original text end {:#x}",
                t.text_offset,
                text_pre,
            );
            // Each trampoline starts with `FF 25` (JMP qword
            // ptr [rip + disp32]).
            assert_eq!(
                &merged.text[t.text_offset..t.text_offset + 2],
                &[0xFF, 0x25],
                "trampoline @ {:#x} prologue mismatch",
                t.text_offset,
            );
            // The disp32 is still zero (writer patches it).
            assert_eq!(
                u32::from_le_bytes(
                    merged.text[t.text_offset + 2..t.text_offset + 6]
                        .try_into()
                        .unwrap(),
                ),
                0,
                "trampoline @ {:#x} disp32 should start zero",
                t.text_offset,
            );
        }
        // Trampolines should be 16-byte aligned (alignment
        // pad lands between the original text and the first
        // trampoline).
        assert_eq!(
            trampolines[0].text_offset & 0xF,
            0,
            "first trampoline should be 16-byte aligned",
        );
    }

    /// Errors out cleanly on aarch64 -- that path needs an
    /// adrp+ldr+br trampoline, not the x86_64 jmp shape.
    #[test]
    fn emit_x86_64_plt_rejects_aarch64() {
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let a = compile_native_with("int caller(void) { return 0; }\n", target, opts, copts);
        let mut merged = link_native_objects(&[a]).expect("link");
        let err = emit_x86_64_plt(&mut merged, DataImportSlots::Stub).unwrap_err();
        assert!(
            err.to_string().contains("X86_64"),
            "unexpected error: {err}",
        );
    }

    /// Aarch64 analogue of the x86_64 trampoline test. Compiles a
    /// libc-using TU for Linux aarch64, runs `emit_aarch64_plt`,
    /// and verifies one twelve-byte `adrp+ldr+br` trampoline per
    /// unique import. `pending_imports` drains of every
    /// `R_AARCH64_CALL26` reloc; data-ref parks stay.
    #[test]
    fn emit_aarch64_plt_materializes_one_trampoline_per_import() {
        let target = Target::LinuxAarch64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let a = compile_native_with(
            "#include <stdio.h>\nint hello(void) { return printf(\"hi\\n\") + puts(\"bye\"); }\n",
            target,
            opts,
            copts,
        );
        let mut merged = link_native_objects(&[a]).expect("link");
        let text_pre = merged.text.len();
        let pending_pre = merged.pending_imports.len();
        assert!(
            pending_pre >= 2,
            "expected at least two pending imports (printf + puts), got {pending_pre}",
        );

        let trampolines = emit_aarch64_plt(&mut merged, DataImportSlots::Stub).expect("plt");
        assert!(
            trampolines.len() >= 2,
            "expected >= 2 trampolines for printf + puts, got {}",
            trampolines.len(),
        );
        for r in &merged.pending_imports {
            assert_eq!(
                r.import_index,
                usize::MAX,
                "emit_aarch64_plt should drain every non-data-ref pending import",
            );
        }
        for t in &trampolines {
            assert!(
                t.text_offset >= text_pre,
                "trampoline @ {:#x} should sit past original text end {:#x}",
                t.text_offset,
                text_pre,
            );
            let adrp = u32::from_le_bytes(
                merged.text[t.text_offset..t.text_offset + 4]
                    .try_into()
                    .unwrap(),
            );
            let ldr = u32::from_le_bytes(
                merged.text[t.text_offset + 4..t.text_offset + 8]
                    .try_into()
                    .unwrap(),
            );
            let br = u32::from_le_bytes(
                merged.text[t.text_offset + 8..t.text_offset + 12]
                    .try_into()
                    .unwrap(),
            );
            // adrp x16, 0 -- immhi / immlo bits stay zero.
            assert_eq!(adrp, 0x9000_0010, "trampoline @ {:#x} adrp", t.text_offset);
            // ldr x16, [x16] -- imm12 stays zero.
            assert_eq!(ldr, 0xF940_0210, "trampoline @ {:#x} ldr", t.text_offset);
            // br x16
            assert_eq!(br, 0xD61F_0200, "trampoline @ {:#x} br", t.text_offset);
        }
        assert_eq!(
            trampolines[0].text_offset & 0xF,
            0,
            "first trampoline should be 16-byte aligned",
        );
    }

    /// Aarch64 emitter rejects x86_64 input.
    #[test]
    fn emit_aarch64_plt_rejects_x86_64() {
        let target = Target::LinuxX64;
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let a = compile_native_with("int caller(void) { return 0; }\n", target, opts, copts);
        let mut merged = link_native_objects(&[a]).expect("link");
        let err = emit_aarch64_plt(&mut merged, DataImportSlots::Stub).unwrap_err();
        assert!(
            err.to_string().contains("Aarch64"),
            "unexpected error: {err}",
        );
    }

    /// Two units each declare an uninitialised `int common_var;`
    /// (parser surfaces as SHN_COMMON with size=4, alignment=4).
    /// C99 6.9.2: the linker reserves a single `.bss` slot of
    /// `max(size) == 4` bytes, aligned to `max(align) == 4`.
    /// Both units' references must resolve to that one slot.
    #[test]
    fn common_symbols_coalesce_to_single_bss_slot() {
        let mk_unit = |size: u64, align: u64| NativeObject {
            unique: Default::default(),
            symbols: alloc::vec![
                super::super::object::NativeSymbol {
                    name: alloc::string::String::new(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
                super::super::object::NativeSymbol {
                    name: "common_var".to_string(),
                    section: NativeSymSection::Common,
                    value: align,
                    size,
                    binding: 1,
                    kind: 1,
                    visibility: 0,
                    input_section: None,
                },
            ],
            ..blank_object(NativeMachine::X86_64)
        };
        // Unit A claims size=4 align=4; unit B claims size=8 align=8.
        // C99 6.9.2: max(size)=8, max(align)=8.
        let a = mk_unit(4, 4);
        let b = mk_unit(8, 8);
        let merged = link_native_objects(&[a, b]).expect("link");
        let def = merged
            .defined
            .get("common_var")
            .expect("coalesced common_var should be defined");
        assert!(matches!(def.section, NativeSymSection::Bss));
        assert_eq!(def.size, 8, "max size wins");
        // Total bss = sum-per-unit (0) + coalesced common (8, 8-aligned at offset 0).
        assert_eq!(merged.bss_size, 8);
        assert_eq!(
            def.value, 0,
            "common slot lands at the start of the post-unit bss extent"
        );
    }

    /// Every unit's `.eh_frame` joins one table in the relro region: the
    /// padding ahead of a contribution lengthens the previous unit's last
    /// record, so no zero word ends the table early, and a zero-length
    /// entry ends the whole. No `__start_` / `__stop_` bound names it.
    #[test]
    fn unit_unwind_tables_form_one_terminated_table() {
        // A 12-byte CIE: length 8, id 0, version 1, empty augmentation,
        // code and data alignment factors.
        let cie: alloc::vec::Vec<u8> = [8u32.to_le_bytes(), 0u32.to_le_bytes()]
            .concat()
            .into_iter()
            .chain([1, 0, 1, 0x78])
            .collect();
        let unit = || NativeObject {
            unique: Default::default(),
            relro: cie.clone(),
            relro_align: 8,
            sections: alloc::vec![super::super::object::InputSection {
                name: EH_FRAME.to_string(),
                family: SectionFamily::RelRo,
                offset: 0,
                size: 12,
                align: 8,
            }],
            ..blank_object(NativeMachine::X86_64)
        };
        let merged = link_native_objects(&[unit(), unit()]).expect("link");
        let eh = (merged.named_sections.iter())
            .find(|n| n.name == EH_FRAME)
            .expect("one .eh_frame");
        let at = eh.offset as usize;
        assert!(at >= merged.data_ro_len && at < merged.data_relro_len);
        assert_eq!(eh.size, 12 + 4 + 12 + 4);
        let table = &merged.data[at..at + eh.size as usize];
        assert_eq!(
            &table[..4],
            &12u32.to_le_bytes(),
            "the first CIE takes the padding"
        );
        assert_eq!(&table[12..16], &[0; 4]);
        assert_eq!(&table[16..28], &cie[..]);
        assert_eq!(&table[28..], &[0; 4], "the terminator");
        assert!(!merged.defined.keys().any(|k| k.contains(EH_FRAME)));
    }

    /// Two units define `f` in one COMDAT group. The later group's text is
    /// displaced and the FDE its `.eh_frame` holds for `f` goes with it: the
    /// record is blanked into the CIE ahead of it and its relocation is not
    /// applied, so the frame table holds one FDE.
    #[test]
    fn a_displaced_groups_fde_leaves_the_frame_table() {
        use super::super::object::{Comdat, InputSection, NativeReloc, NativeSymbol};
        let cie: alloc::vec::Vec<u8> = [8u32.to_le_bytes(), 0u32.to_le_bytes()]
            .concat()
            .into_iter()
            .chain([1, 0, 1, 0x78])
            .collect();
        // Length 12, the distance back to the CIE, the initial location and
        // the range.
        let fde: alloc::vec::Vec<u8> = [12u32, 16, 0, 16]
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect();
        let section = |name: &str, family, size| InputSection {
            name: name.to_string(),
            family,
            offset: 0,
            size,
            align: 8,
        };
        let symbol = |name: &str| NativeSymbol {
            name: name.to_string(),
            section: NativeSymSection::Text,
            value: 0,
            size: if name.is_empty() { 0 } else { 16 },
            binding: if name.is_empty() { 0 } else { 2 },
            kind: if name.is_empty() { 0 } else { 2 },
            visibility: 0,
            input_section: None,
        };
        let unit = || NativeObject {
            unique: Default::default(),
            text: alloc::vec![0xc3; 16],
            relro: [cie.clone(), fde.clone()].concat(),
            relro_align: 8,
            sections: alloc::vec![
                section(".text.f", SectionFamily::Text, 16),
                section(EH_FRAME, SectionFamily::RelRo, 28),
            ],
            relro_relocs: alloc::vec![NativeReloc {
                offset: 20,
                sym_idx: 1,
                rtype: R_X86_64_PC32,
                addend: 0,
            }],
            symbols: alloc::vec![symbol(""), symbol("f")],
            comdats: alloc::vec![Comdat {
                key: "f".into(),
                selection: super::super::comdat::IMAGE_COMDAT_SELECT_ANY,
                size: 0,
                checksum: 0,
                sections: alloc::vec![0],
            }],
            ..blank_object(NativeMachine::X86_64)
        };
        let merged = link_native_objects(&[unit(), unit()]).expect("link");
        let eh = (merged.named_sections.iter())
            .find(|n| n.name == EH_FRAME)
            .expect("one .eh_frame");
        let table = &merged.data[eh.offset as usize..(eh.offset + eh.size) as usize];
        assert_eq!(crate::c5::object::eh_frame::count_fdes(table), 1);
    }

    /// A GOT-relative data field reads a `.data` slot holding the symbol's
    /// address. The addend moves the field on x86-64 (`G + A - P`) and the
    /// slot's contents on aarch64 (`G(GDAT(S + A)) - P`).
    #[test]
    fn a_got_relative_data_field_reads_a_slot_holding_the_address() {
        use super::super::object::{NativeReloc, NativeSymbol};
        let symbol = |name: &str, value| NativeSymbol {
            name: name.to_string(),
            section: NativeSymSection::Data,
            value,
            size: 8,
            binding: u8::from(!name.is_empty()),
            kind: 1,
            visibility: 0,
            input_section: None,
        };
        for (machine, rtype, in_field, in_slot) in [
            (NativeMachine::X86_64, R_X86_64_GOTPCREL, 4, 0),
            (NativeMachine::Aarch64, R_AARCH64_GOTPCREL32, 0, 4),
        ] {
            // The field at 0, `x` at 8.
            let unit = NativeObject {
                data: alloc::vec![0; 16],
                data_align: 8,
                data_relocs: alloc::vec![NativeReloc {
                    offset: 0,
                    sym_idx: 1,
                    rtype,
                    addend: 4,
                }],
                symbols: alloc::vec![symbol("", 0), symbol("x", 8)],
                ..blank_object(machine)
            };
            let merged = link_native_objects(&[unit]).expect("link");
            let [field] = merged.data_pcrel_relocs[..] else {
                panic!("{machine:?}: one pc-relative field");
            };
            let MergedTarget::Data(slot) = field.anchor else {
                panic!("{machine:?}: the field names a data slot");
            };
            assert_eq!(
                field.target,
                MergedTarget::Data(slot + in_field),
                "{machine:?}"
            );
            let held = (merged.data_abs_relocs.iter())
                .find(|r| r.slot_offset == slot as u64)
                .expect("the slot holds an address");
            let x = field.slot_offset as i64 + 8;
            assert_eq!(held.target, MergedTarget::Data(x + in_slot), "{machine:?}");
        }
    }

    /// The merge keeps per-input-section identity: each contribution's
    /// stream offset is the owning unit's base plus the section's
    /// offset in that unit, and a coalesced COMMON slot is attributed
    /// to its declaring unit.
    #[test]
    fn section_map_records_placements_and_common_slots() {
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let mut a = compile_native(
            "int a_data = 1;\nint main(void) { return a_data; }\n",
            Target::LinuxX64,
            opts.clone(),
        );
        a.source = "a.o".to_string();
        let mut b = compile_native_with(
            "int b_data = 2;\nint bfn(void) { return b_data; }\n",
            Target::LinuxX64,
            opts,
            crate::CompileOptions::default().with_no_entry_point(true),
        );
        b.source = "lib.a(b.o)".to_string();
        // A tentative definition (SHN_COMMON) declared by unit B.
        b.symbols.push(super::super::object::NativeSymbol {
            name: "tentative".to_string(),
            section: NativeSymSection::Common,
            value: 8,
            size: 16,
            binding: 1,
            kind: 1,
            visibility: 0,
            input_section: None,
        });
        let a_text_len = a.text.len();
        let merged = link_native_objects(&[a, b]).expect("link");
        let sm = &merged.section_map;
        assert_eq!(
            sm.sources,
            alloc::vec!["a.o".to_string(), "lib.a(b.o)".to_string()]
        );
        let a_text = sm
            .text
            .iter()
            .find(|c| c.input == Some(0) && c.name == ".text")
            .expect("unit A .text contribution");
        assert_eq!(a_text.offset, 0);
        let b_text = sm
            .text
            .iter()
            .find(|c| c.input == Some(1) && c.name == ".text")
            .expect("unit B .text contribution");
        // Unit B's base: unit A's text, 16-aligned.
        assert_eq!(b_text.offset as usize, a_text_len.next_multiple_of(16));
        let bfn = merged.defined.get("bfn").expect("bfn defined");
        assert!(
            (b_text.offset..b_text.offset + b_text.size).contains(&bfn.value),
            "bfn (0x{:x}) must lie inside unit B's .text contribution",
            bfn.value,
        );
        let tent = merged.defined.get("tentative").expect("tentative defined");
        assert!(matches!(tent.section, NativeSymSection::Bss));
        let slot = sm
            .bss
            .iter()
            .find(|c| c.name == "COMMON")
            .expect("COMMON contribution");
        assert_eq!(slot.input, Some(1), "attributed to the declaring unit");
        assert_eq!(slot.offset, tent.value);
        assert_eq!(slot.size, 16);
    }

    /// A reloc against an SHN_COMMON symbol parks a *unified* data-byte
    /// offset, the same as one against a `.bss`-defined symbol: the
    /// coalesced slot offset is bss-relative, so it needs the merged
    /// `.data` length added. Without the bias the reference lands
    /// `data.len()` bytes low, inside `.data`.
    #[test]
    fn common_symbol_reloc_is_biased_past_merged_data() {
        let mk_unit = |data: alloc::vec::Vec<u8>, with_reloc: bool| NativeObject {
            unique: Default::default(),
            text: alloc::vec![0u8; 16],
            data,
            symbols: alloc::vec![
                super::super::object::NativeSymbol {
                    name: alloc::string::String::new(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
                super::super::object::NativeSymbol {
                    name: "common_var".to_string(),
                    section: NativeSymSection::Common,
                    value: 4,
                    size: 4,
                    binding: 1,
                    kind: 1,
                    visibility: 0,
                    input_section: None,
                },
            ],
            text_relocs: if with_reloc {
                alloc::vec![super::super::object::NativeReloc {
                    offset: 4,
                    sym_idx: 1,
                    rtype: R_X86_64_PC32,
                    addend: -4,
                }]
            } else {
                alloc::vec::Vec::new()
            },
            ..blank_object(NativeMachine::X86_64)
        };
        // Unit A contributes 24 `.data` bytes; unit B holds the reloc.
        let merged = link_native_objects(&[
            mk_unit(alloc::vec![7u8; 24], false),
            mk_unit(Vec::new(), true),
        ])
        .expect("link");
        assert_eq!(merged.data.len(), 24, "merged .data from unit A");
        let def = merged.defined.get("common_var").expect("coalesced");
        assert_eq!(def.value, 0, "common slot at the start of the bss extent");
        let parked: Vec<&PendingImportReloc> = merged
            .pending_imports
            .iter()
            .filter(|p| p.import_index == usize::MAX)
            .collect();
        assert_eq!(parked.len(), 1, "one parked reference to the common slot");
        assert!(matches!(parked[0].target_section, NativeSymSection::Data));
        assert_eq!(
            parked[0].addend,
            merged.data.len() as i64 + def.value as i64 - 4,
            "parked offset must clear the merged .data extent"
        );
    }

    /// SHN_COMMON tentative def + strong (Data) definition of
    /// the same name: per C99 6.9.2 the strong def wins, the
    /// Common is silently dropped. The linker must not error on
    /// the duplicate name nor allocate a second bss slot.
    #[test]
    fn common_yields_to_strong_definition() {
        let unit_common = NativeObject {
            unique: Default::default(),
            symbols: alloc::vec![
                super::super::object::NativeSymbol {
                    name: alloc::string::String::new(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
                super::super::object::NativeSymbol {
                    name: "x".to_string(),
                    section: NativeSymSection::Common,
                    value: 4,
                    size: 4,
                    binding: 1,
                    kind: 1,
                    visibility: 0,
                    input_section: None,
                },
            ],
            ..blank_object(NativeMachine::X86_64)
        };
        let unit_strong = NativeObject {
            unique: Default::default(),
            data: alloc::vec![0u8; 4],
            symbols: alloc::vec![
                super::super::object::NativeSymbol {
                    name: alloc::string::String::new(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
                super::super::object::NativeSymbol {
                    name: "x".to_string(),
                    section: NativeSymSection::Data,
                    value: 0,
                    size: 4,
                    binding: 1,
                    kind: 1,
                    visibility: 0,
                    input_section: None,
                },
            ],
            ..blank_object(NativeMachine::X86_64)
        };
        let merged = link_native_objects(&[unit_common, unit_strong]).expect("link");
        let def = merged
            .defined
            .get("x")
            .expect("x should resolve to the strong def");
        assert!(matches!(def.section, NativeSymSection::Data));
        assert_eq!(merged.bss_size, 0, "Common dropped, no bss slot");
    }

    /// The C runtime's tables run in section-name order across units, link
    /// order within a name; the exit tables run forward, so the backward
    /// fini walk reaches them reversed. TLS callbacks need a PE image.
    #[test]
    fn crt_tables_order_by_section_name_across_units() {
        use super::super::object::{InitTable, NativeInitFunc};
        let unit = |tables: &[(&str, u64)]| {
            let mut o = NativeObject::empty(NativeMachine::X86_64);
            o.text = alloc::vec![0xc3; 16];
            o.init_funcs = (tables.iter())
                .map(|&(t, at)| NativeInitFunc {
                    table: InitTable::Crt(t.into()),
                    target: InitTarget::Text(at),
                    comdat: None,
                })
                .collect();
            o
        };
        let a = unit(&[("CU", 0), ("TU", 1), ("PU", 2), ("IU", 3)]);
        let b = unit(&[("CB", 0), ("IU", 1), ("TB", 2), ("PA", 3)]);
        let merged = link_native_objects(&[a, b]).expect("link");
        let slots = |(start, len): (u64, u64)| -> Vec<i64> {
            (0..len / 8)
                .map(|k| {
                    let r = (merged.data_abs_relocs.iter())
                        .find(|r| r.slot_offset == start + k * 8)
                        .expect("slot relocation");
                    match r.target {
                        MergedTarget::Text(off) => off,
                        MergedTarget::Data(_) => panic!("a data target"),
                    }
                })
                .collect()
        };
        let arrays = merged.init_fini_arrays;
        assert_eq!(slots(arrays.init.unwrap()), [3, 17, 16, 0]);
        assert_eq!(slots(arrays.fini.unwrap()), [1, 18, 2, 19]);
        assert_eq!(arrays.tls_callbacks, None);
        let err = link_native_objects(&[unit(&[("LB", 0)])]).expect_err("refused");
        assert!(format!("{err}").contains("PE image only"), "{err}");
    }

    /// A constructor-table section in a COMDAT group goes with its group
    /// (PE/COFF specification 5.5.6, an associative section; System V gABI,
    /// "Section Groups"): of two units carrying the group, the kept one's
    /// entry runs and the displaced one's does not, while an entry outside
    /// any group stays. A template's static member ran its initializer once
    /// a unit before.
    #[test]
    fn a_displaced_groups_constructor_entry_goes_with_it() {
        use super::super::object::{Comdat, InitTable, NativeInitFunc};
        let unit = |own: u64| {
            let mut o = NativeObject::empty(NativeMachine::X86_64);
            o.text = alloc::vec![0xc3; 16];
            o.comdats = alloc::vec![Comdat {
                key: "shared".into(),
                selection: super::super::comdat::IMAGE_COMDAT_SELECT_ANY,
                size: 0,
                checksum: 0,
                sections: Vec::new(),
            }];
            let entry = |at, comdat| NativeInitFunc {
                table: InitTable::Crt("CU".into()),
                target: InitTarget::Text(at),
                comdat,
            };
            o.init_funcs = alloc::vec![entry(0, Some(0)), entry(own, None)];
            o
        };
        let merged = link_native_objects(&[unit(1), unit(2)]).expect("link");
        let (start, len) = merged.init_fini_arrays.init.expect("a constructor table");
        let targets: Vec<i64> = (0..len / 8)
            .map(|k| {
                let r = (merged.data_abs_relocs.iter())
                    .find(|r| r.slot_offset == start + k * 8)
                    .expect("slot relocation");
                match r.target {
                    MergedTarget::Text(off) => off,
                    MergedTarget::Data(_) => panic!("a data target"),
                }
            })
            .collect();
        // The first unit's group entry and own entry, then the second
        // unit's own entry at its text base 16.
        assert_eq!(targets, [0, 1, 18]);
    }

    // STB_WEAK defined symbols from a foreign object must resolve a
    // reference rather than being dropped (ELF/SysV: a weak definition
    // is a real, overridable definition). A strong definition of the
    // same name wins, order-independently, with no multiple-definition
    // error.
    #[test]
    fn weak_defined_symbol_resolves_and_yields_to_strong() {
        use super::super::object::{NativeReloc, NativeSymbol};
        let null_sym = || NativeSymbol {
            name: alloc::string::String::new(),
            section: NativeSymSection::Undef,
            value: 0,
            size: 0,
            binding: 0,
            kind: 0,
            visibility: 0,
            input_section: None,
        };
        let mk = |text: alloc::vec::Vec<u8>,
                  data: alloc::vec::Vec<u8>,
                  symbols: alloc::vec::Vec<NativeSymbol>,
                  text_relocs: alloc::vec::Vec<NativeReloc>|
         -> NativeObject {
            NativeObject {
                unique: Default::default(),
                source: alloc::string::String::new(),
                sections: alloc::vec::Vec::new(),
                discarded: alloc::vec::Vec::new(),
                exec_stack: false,
                text_align: 16,
                rodata: Vec::new(),
                rodata_align: 8,
                relro: Vec::new(),
                relro_align: 1,
                relro_relocs: Vec::new(),
                machine: NativeMachine::X86_64,
                text,
                data,
                data_align: 1,
                bss_size: 0,
                bss_align: 1,
                tls_data: alloc::vec::Vec::new(),
                tls_relocs: alloc::vec::Vec::new(),
                tls_bss_size: 0,
                tls_align: 1,
                symbols,
                text_relocs,
                data_relocs: alloc::vec::Vec::new(),
                init_funcs: alloc::vec::Vec::new(),
                dylibs: alloc::vec::Vec::new(),
                import_dylib_map: alloc::vec::Vec::new(),
                exports: alloc::vec::Vec::new(),
                tls_index_fixups: alloc::vec::Vec::new(),
                macho_tlv_descriptors: alloc::vec::Vec::new(),
                macho_tlv_fixups: alloc::vec::Vec::new(),
                tls_symbols: alloc::vec::Vec::new(),
                macho_tlv_descriptor_syms: alloc::vec::Vec::new(),
                elf_tpoff_fixups: alloc::vec::Vec::new(),
                copy_relocs: alloc::vec::Vec::new(),
                prologue_ends: alloc::vec::Vec::new(),
                early_returns: alloc::vec::Vec::new(),
                seh_rows: alloc::vec::Vec::new(),
                unwind: alloc::vec::Vec::new(),
                extern_data_names: alloc::vec::Vec::new(),
                alternate_names: alloc::vec::Vec::new(),
                weak_aliases: alloc::vec::Vec::new(),
                export_aliases: alloc::vec::Vec::new(),
                includes: alloc::vec::Vec::new(),
                comdats: alloc::vec::Vec::new(),
                default_libs: alloc::vec::Vec::new(),
                mismatch_keys: Vec::new(),
                section_merges: Vec::new(),
                resources: Vec::new(),
                export_forms: Vec::new(),
                debug_info: alloc::vec::Vec::new(),
                debug_abbrev: alloc::vec::Vec::new(),
                debug_line: alloc::vec::Vec::new(),
                debug_str: alloc::vec::Vec::new(),
                debug_info_relocs: alloc::vec::Vec::new(),
                debug_line_relocs: alloc::vec::Vec::new(),
                debug_other: alloc::vec::Vec::new(),
                compact_unwind: alloc::vec::Vec::new(),
                eh_frame: None,
                pe_unwind: alloc::vec::Vec::new(),
                guard_fids: None,
            }
        };
        // Weak definition of `weak_target` in `.text`.
        let weak_unit = || {
            mk(
                alloc::vec![0xC3],
                alloc::vec::Vec::new(),
                alloc::vec![
                    null_sym(),
                    NativeSymbol {
                        name: "weak_target".to_string(),
                        section: NativeSymSection::Text,
                        value: 0,
                        size: 1,
                        binding: 2,
                        kind: 2,
                        visibility: 0,
                        input_section: None,
                    },
                ],
                alloc::vec::Vec::new(),
            )
        };
        // `call weak_target` (R_X86_64_PC32) with an UNDEF reference.
        let ref_unit = mk(
            alloc::vec![0xE8, 0, 0, 0, 0],
            alloc::vec::Vec::new(),
            alloc::vec![
                null_sym(),
                NativeSymbol {
                    name: "weak_target".to_string(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 1,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
            ],
            alloc::vec![NativeReloc {
                offset: 1,
                sym_idx: 1,
                rtype: 2,
                addend: -4,
            }],
        );
        // A weak def now satisfies the reference (previously "undefined
        // reference to `weak_target`").
        let merged = link_native_objects(&[weak_unit(), ref_unit]).expect("weak def resolves");
        let def = merged.defined.get("weak_target").expect("weak def present");
        assert!(matches!(def.section, NativeSymSection::Text));

        // Strong definition in `.data`.
        let strong_unit = || {
            mk(
                alloc::vec::Vec::new(),
                alloc::vec![0u8; 4],
                alloc::vec![
                    null_sym(),
                    NativeSymbol {
                        name: "weak_target".to_string(),
                        section: NativeSymSection::Data,
                        value: 0,
                        size: 4,
                        binding: 1,
                        kind: 1,
                        visibility: 0,
                        input_section: None,
                    },
                ],
                alloc::vec::Vec::new(),
            )
        };
        // Strong wins over weak, independent of link order, no error.
        for pair in [[weak_unit(), strong_unit()], [strong_unit(), weak_unit()]] {
            let merged = link_native_objects(&pair).expect("strong+weak links");
            let def = merged.defined.get("weak_target").expect("resolved");
            assert!(
                matches!(def.section, NativeSymSection::Data),
                "strong definition must win"
            );
        }
    }

    // A code reference and a data initializer that both name the same
    // wholly-zero global must resolve to the same byte in the `.bss`
    // region. Before the fix the code reference parked a bss-relative
    // offset tagged `Data`, aliasing a `.data` byte, while the data
    // initializer correctly reached `.bss` -- the two diverged.
    #[test]
    fn code_and_data_bss_references_agree() {
        let opts = NativeOptions {
            bss_segregate: true,
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new()
        };
        // `big` (partially non-zero) inflates `.data` so a bss-relative
        // offset is strictly smaller than the data length; `lead` and `g`
        // (wholly zero) land in `.bss`. `lead` keeps `g` off the region's
        // first byte, so the parked value stays inside the region under
        // the x86-64 pc-relative addend bias. `readg` makes a code
        // reference to `g`.
        let src = "long big[16] = {1}; long lead[8]; long g[8]; \
                   long *const gp = &g[0]; long *const lp = &lead[0]; \
                   long readg(void){ return g[0]; } \
                   int main(void){ return (int)readg() + (gp != 0) \
                   + (lp != 0) + (int)big[0]; }";
        let obj = compile_native(src, Target::LinuxX64, opts);
        let merged = link_native_objects(&[obj]).expect("link");
        assert!(merged.bss_size > 0, "the zero global must occupy bss");

        // The data initializer `gp = &g[0]` reaches the bss section.
        assert!(
            merged
                .data_abs_relocs
                .iter()
                .any(|r| matches!(r.target, MergedTarget::Data(_))),
            "gp initializer must target the bss section"
        );

        // The code reference to `g` parks a unified data-byte offset in
        // the bss region (at or past the data image); before the fix it
        // stayed bss-relative and aliased a `.data` byte.
        let data_len = merged.data.len() as i64;
        let bss_end = data_len + merged.bss_size as i64;
        assert!(
            merged
                .pending_imports
                .iter()
                .any(|p| p.import_index == usize::MAX
                    && p.addend >= data_len
                    && p.addend < bss_end),
            "code reference to a bss global must resolve into the bss region [{data_len}, {bss_end})"
        );
    }

    /// Two objects routing the same import name to different dylibs is a
    /// conflict; first-writer-wins previously bound the loser's calls
    /// against the wrong library with no diagnostic.
    #[test]
    fn conflicting_import_dylib_routing_errors() {
        // `call f` (R_X86_64_PC32) against an UNDEF `f`: the reference
        // is what puts the routed name in the image.
        let mk = |dylib: &str| NativeObject {
            unique: Default::default(),
            dylibs: alloc::vec![dylib.to_string()],
            import_dylib_map: alloc::vec![("f".to_string(), 0u32)],
            text: alloc::vec![0xE8, 0, 0, 0, 0],
            symbols: alloc::vec![
                NativeSymbol {
                    name: alloc::string::String::new(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
                NativeSymbol {
                    name: "f".to_string(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 1,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
            ],
            text_relocs: alloc::vec![NativeReloc {
                offset: 1,
                sym_idx: 1,
                rtype: 2,
                addend: -4,
            }],
            ..blank_object(NativeMachine::X86_64)
        };
        // Same routing across units links fine.
        let merged = link_native_objects(&[mk("libA.so"), mk("libA.so")]).expect("consistent");
        assert_eq!(merged.import_dylib_map.get("f"), Some(&0));
        // Divergent routing errors and names both libraries.
        let err = link_native_objects(&[mk("libA.so"), mk("libB.so")]).unwrap_err();
        assert!(
            err.to_string().contains("libA.so") && err.to_string().contains("libB.so"),
            "error must name both dylibs: {err}"
        );
        // A per-unit dylib index past the unit's dylib list errors.
        let mut bad = mk("libA.so");
        bad.import_dylib_map = alloc::vec![("f".to_string(), 5u32)];
        let err = link_native_objects(&[bad]).unwrap_err();
        assert!(
            err.to_string().contains("out of range"),
            "expected an index diagnostic, got: {err}"
        );
    }

    fn compile_native(src: &str, target: Target, opts: NativeOptions) -> NativeObject {
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    }

    fn compile_native_with(
        src: &str,
        target: Target,
        opts: NativeOptions,
        copts: crate::CompileOptions,
    ) -> NativeObject {
        let program = crate::Compiler::with_options(src.to_string(), target, copts)
            .compile()
            .expect("compile");
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        parse_native_elf(&bytes).expect("parse")
    }

    /// A `.debug_*` section outside the four `NativeObject` names merges
    /// by name: `.debug_line_str` folds by content, `.debug_rnglists`
    /// concatenates with its text address deferred to the writer, and a
    /// `.debug_info` reference to either lands on the unit's contribution.
    #[test]
    fn other_debug_sections_merge_by_name() {
        use super::super::object::DebugInput;
        let sym = |name: &str, section| NativeSymbol {
            name: name.to_string(),
            section,
            value: 0,
            size: 0,
            binding: 0,
            kind: 3,
            visibility: 0,
            input_section: None,
        };
        let reloc = |offset, sym_idx, rtype, addend| NativeReloc {
            offset,
            sym_idx,
            rtype,
            addend,
        };
        let unit = |strs: &[u8], text: usize| {
            let mut o = blank_object(NativeMachine::X86_64);
            o.text = alloc::vec![0xc3; text];
            o.symbols = alloc::vec![
                sym("", NativeSymSection::Undef),
                sym("", NativeSymSection::Text),
                sym("", NativeSymSection::DebugOther(0)),
                sym("", NativeSymSection::DebugOther(1)),
            ];
            o.debug_other = alloc::vec![
                DebugInput {
                    name: ".debug_line_str".to_string(),
                    bytes: strs.to_vec(),
                    strings: true,
                    relocs: Vec::new(),
                },
                DebugInput {
                    name: ".debug_rnglists".to_string(),
                    bytes: alloc::vec![0xee; 12],
                    strings: false,
                    relocs: alloc::vec![reloc(4, 1, R_X86_64_64, 1)],
                },
            ];
            // The unit's last string and its range list.
            o.debug_info = alloc::vec![0; 8];
            let last = strs[..strs.len() - 1]
                .iter()
                .rposition(|&b| b == 0)
                .unwrap()
                + 1;
            o.debug_info_relocs = alloc::vec![
                reloc(0, 2, R_X86_64_32, last as i64),
                reloc(4, 3, R_X86_64_32, 4),
            ];
            o
        };
        let a = unit(b"/src\0a.c\0", 16);
        let b = unit(b"/src\0b.c\0", 8);
        let merged = link_native_objects(&[a, b]).expect("link");
        let named = |n: &str| merged.debug_other.iter().find(|s| s.name == n).unwrap();
        let strs = named(".debug_line_str");
        assert_eq!(strs.bytes, b"/src\0a.c\0b.c\0", "`/src` is kept once");
        let rng = named(".debug_rnglists");
        assert_eq!(rng.bytes.len(), 24);
        let deferred: Vec<_> = (rng.text_relocs.iter())
            .map(|r| (r.byte_offset, r.merged_text_offset))
            .collect();
        assert_eq!(deferred, [(4, 1), (16, 17)], "each unit's .text base + 1");
        let word =
            |at: usize| u32::from_le_bytes(merged.debug_info[at..at + 4].try_into().unwrap());
        assert_eq!([word(0), word(4)], [5, 4], "unit A: `a.c`, its list at 4");
        assert_eq!(
            [word(8), word(12)],
            [9, 16],
            "unit B: `b.c`, its list at 12 + 4"
        );
    }

    #[test]
    fn debug_reloc_to_external_symbol_resolves_or_nulls() {
        // Debug info from another toolchain (gcc -g) names symbols that are
        // Undef in the referencing unit: a text symbol defined in another unit
        // must defer to the merged text base; a symbol defined nowhere (a libc
        // import) has no debug-usable link-time address and is nulled. Neither
        // may abort the link.
        use super::super::object::{NativeReloc, NativeSymbol};
        let base = || NativeObject {
            unique: Default::default(),
            ..blank_object(NativeMachine::X86_64)
        };
        let sym = |name: &str, section| NativeSymbol {
            name: name.to_string(),
            section,
            value: 0,
            size: 0,
            binding: 1,
            kind: 2,
            visibility: 0,
            input_section: None,
        };
        // Unit B defines `ext_fn` in .text.
        let mut b = base();
        b.text = alloc::vec![0x90u8; 16];
        b.symbols = alloc::vec![
            sym("", NativeSymSection::Undef),
            sym("ext_fn", NativeSymSection::Text),
        ];
        // Unit A's .debug_info holds three 64-bit references: to `ext_fn`
        // (defined in B) at offset 0, to `libc_import` (defined nowhere) at
        // offset 8, and to its own `.data` symbol at offset 16.
        let mut a = base();
        a.text = alloc::vec![0xC3u8; 8];
        a.data = alloc::vec![0u8; 8];
        a.symbols = alloc::vec![
            sym("", NativeSymSection::Undef),
            sym("ext_fn", NativeSymSection::Undef),
            sym("libc_import", NativeSymSection::Undef),
            sym("local_data", NativeSymSection::Data),
        ];
        a.debug_info = alloc::vec![0u8; 24];
        a.debug_info_relocs = alloc::vec![
            NativeReloc {
                offset: 0,
                sym_idx: 1,
                rtype: R_X86_64_64,
                addend: 0
            },
            NativeReloc {
                offset: 8,
                sym_idx: 2,
                rtype: R_X86_64_64,
                addend: 0
            },
            NativeReloc {
                offset: 16,
                sym_idx: 3,
                rtype: R_X86_64_64,
                addend: 0
            },
        ];
        let merged = link_native_objects(&[a, b]).expect("cross-unit debug reference must not ICE");
        let ext_off = merged.defined.get("ext_fn").expect("ext_fn defined").value;
        // Exactly one deferred text reloc -- the cross-unit function reference,
        // pointing where `ext_fn` landed. The import and data references defer
        // nothing and are left null in the merged section.
        assert_eq!(merged.debug_info_text_relocs.len(), 1);
        assert_eq!(merged.debug_info_text_relocs[0].byte_offset, 0);
        assert_eq!(merged.debug_info_text_relocs[0].merged_text_offset, ext_off);
        assert_eq!(&merged.debug_info[8..24], &[0u8; 16]);
    }
    /// A thread-local's debug location takes its offset in the module's
    /// block in either width: gcc's `.long x@dtpoff, 0` and clang's quad.
    #[test]
    fn a_debug_location_takes_the_thread_block_offset_in_either_width() {
        use crate::c5::object::elf_reloc_types::R_X86_64_DTPOFF32;
        let mut b = blank_object(NativeMachine::X86_64);
        b.tls_data = alloc::vec![0; 0x10];
        b.tls_align = 8;
        let mut a = blank_object(NativeMachine::X86_64);
        a.tls_data = alloc::vec![0; 16];
        a.tls_align = 8;
        a.symbols = alloc::vec![
            NativeSymbol {
                name: String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            NativeSymbol {
                name: "tl".to_string(),
                section: NativeSymSection::Tls,
                value: 4,
                size: 4,
                binding: 0,
                kind: 6,
                visibility: 0,
                input_section: None,
            },
        ];
        a.debug_info = alloc::vec![0xaa; 16];
        a.debug_info[4..8].fill(0);
        a.debug_info_relocs = alloc::vec![
            NativeReloc {
                offset: 0,
                sym_idx: 1,
                rtype: R_X86_64_DTPOFF32,
                addend: 0,
            },
            NativeReloc {
                offset: 8,
                sym_idx: 1,
                rtype: R_X86_64_DTPOFF64,
                addend: 2,
            },
        ];
        let merged = link_native_objects(&[b, a]).expect("link");
        let at = |i: usize| u64::from_le_bytes(merged.debug_info[i..i + 8].try_into().unwrap());
        assert_eq!([at(0), at(8)], [0x14, 0x16]);
    }

    /// Every unit's `.tdata` precedes every unit's `.tbss` in the merged
    /// block, so the zero fill stays out of the file image, and a unit's
    /// thread-local symbols follow the half their offset falls in.
    #[test]
    fn every_units_tdata_precedes_every_units_tbss() {
        use crate::c5::codegen::SymbolPlace;
        let unit = |init: usize, zero: usize, syms: &[(&str, u64)]| {
            let mut o = blank_object(NativeMachine::X86_64);
            o.tls_data = alloc::vec![1; init];
            o.tls_bss_size = zero;
            o.tls_align = 8;
            o.symbols = (syms.iter())
                .map(|&(name, value)| NativeSymbol {
                    name: name.to_string(),
                    section: NativeSymSection::Tls,
                    value,
                    size: 4,
                    binding: 1,
                    kind: 6,
                    visibility: 0,
                    input_section: None,
                })
                .collect();
            o
        };
        let a = unit(8, 0x100, &[("a_zero", 8)]);
        let b = unit(16, 0x20, &[("b_init", 0), ("b_zero", 16)]);
        let merged = link_native_objects(&[a, b]).expect("link");
        assert_eq!(merged.tls_init_size, 24);
        // The template holds the initialized bytes; the zero fill is a length.
        assert_eq!(
            (merged.tls_data.len(), merged.tls_zero_fill_len),
            (24, 0x100 + 0x20)
        );
        assert!(merged.tls_data[..24].iter().all(|&byte| byte == 1));
        let at = |name: &str| {
            merged
                .symbols
                .iter()
                .find(|s| s.name == name)
                .map(|s| s.place)
        };
        assert_eq!(at("b_init"), Some(SymbolPlace::Tls(8)));
        assert_eq!(at("a_zero"), Some(SymbolPlace::Tls(24)));
        assert_eq!(at("b_zero"), Some(SymbolPlace::Tls(24 + 0x100)));
    }

    /// A thread-local reference from an object with no note fixups, as
    /// another compiler writes one: the field takes the offset from the
    /// thread pointer of `S + A` in the merged block, for a local
    /// symbol, a section symbol with an addend, and a global another
    /// object defines. A site a note covers keeps the note's value.
    #[test]
    fn a_foreign_local_exec_reference_takes_its_thread_pointer_offset() {
        use crate::c5::object::elf_reloc_types::{
            R_AARCH64_TLSLE_ADD_TPREL_HI12, R_AARCH64_TLSLE_ADD_TPREL_LO12,
            R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, R_AARCH64_TLSLE_MOVW_TPREL_G0_NC,
            R_AARCH64_TLSLE_MOVW_TPREL_G1, R_X86_64_TPOFF32, R_X86_64_TPOFF64,
        };
        let sym = |name: &str, section, value, binding| NativeSymbol {
            name: name.to_string(),
            section,
            value,
            size: 0,
            binding,
            kind: 6,
            visibility: 0,
            input_section: None,
        };
        let reloc = |offset, sym_idx, rtype, addend| NativeReloc {
            offset,
            sym_idx,
            rtype,
            addend,
        };
        // A: `tl` at 4 of a 16-byte `.tdata` and a 0x2000-byte `.tbss`;
        // B: `ext` at the start of its own block, which lands at 0x2010.
        let foreign = |machine, text: Vec<u8>, text_relocs: Vec<NativeReloc>| {
            let mut a = blank_object(machine);
            a.tls_data = alloc::vec![0; 16];
            a.tls_bss_size = 0x2000;
            a.tls_align = 8;
            a.text = text;
            a.symbols = alloc::vec![
                sym("", NativeSymSection::Undef, 0, 0),
                sym("tl", NativeSymSection::Tls, 4, 0),
                sym("", NativeSymSection::Tls, 0, 0),
                sym("ext", NativeSymSection::Undef, 0, 1),
            ];
            a.text_relocs = text_relocs;
            let mut b = blank_object(machine);
            b.tls_bss_size = 4;
            b.tls_align = 4;
            b.symbols = alloc::vec![
                sym("", NativeSymSection::Undef, 0, 0),
                sym("ext", NativeSymSection::Tls, 0, 1),
            ];
            alloc::vec![a, b]
        };
        let word =
            |text: &[u8], at: usize| u32::from_le_bytes(text[at..at + 4].try_into().unwrap());

        // x86_64: the block, 0x2014 bytes rounded to 0x2018, ends at the
        // thread pointer.
        let mut objs = foreign(
            NativeMachine::X86_64,
            alloc::vec![0; 24],
            alloc::vec![
                reloc(0, 1, R_X86_64_TPOFF32, 0),
                reloc(4, 2, R_X86_64_TPOFF32, 12),
                reloc(8, 3, R_X86_64_TPOFF32, 0),
                reloc(12, 1, R_X86_64_TPOFF32, 0),
                reloc(16, 3, R_X86_64_TPOFF64, 0),
            ],
        );
        objs[0].elf_tpoff_fixups = alloc::vec![(12, ElfTpoffTarget::Local(0))];
        let merged = link_native_objects(&objs).expect("link");
        let tpoff = |at: usize| word(&merged.text, at) as i32;
        assert_eq!(
            [tpoff(0), tpoff(4), tpoff(8), tpoff(12)],
            [4 - 0x2018, 12 - 0x2018, 0x2010 - 0x2018, -0x2018],
            "a local, a section symbol + 12, another object's global, a noted site"
        );
        let wide = i64::from_le_bytes(merged.text[16..24].try_into().unwrap());
        assert_eq!(wide, 0x2010 - 0x2018, "the 8-byte form");

        // aarch64: the block starts 16 bytes past the thread pointer.
        let add = 0x9100_0000u32;
        let objs = foreign(
            NativeMachine::Aarch64,
            [add | 1 << 22, add, add, 0xd2a0_0001, 0xf280_0001]
                .iter()
                .flat_map(|w: &u32| w.to_le_bytes())
                .collect(),
            alloc::vec![
                reloc(0, 3, R_AARCH64_TLSLE_ADD_TPREL_HI12, 0),
                reloc(4, 3, R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, 0),
                reloc(8, 1, R_AARCH64_TLSLE_ADD_TPREL_LO12, 0),
                reloc(12, 3, R_AARCH64_TLSLE_MOVW_TPREL_G1, 0),
                reloc(16, 3, R_AARCH64_TLSLE_MOVW_TPREL_G0_NC, 0),
            ],
        );
        let merged = link_native_objects(&objs).expect("link");
        let imm12 = |at: usize| (word(&merged.text, at) >> 10) & 0xfff;
        let imm16 = |at: usize| (word(&merged.text, at) >> 5) & 0xffff;
        assert_eq!(
            [imm12(0), imm12(4), imm12(8), imm16(12), imm16(16)],
            [0x2, 0x20, 4 + 16, 0, 0x2020],
            "`ext` at 0x2010 + 16 through an `add` pair and a MOVW pair; `tl` at 4 + 16"
        );

        // The checked low form holds no offset of 4096 or more.
        let objs = foreign(
            NativeMachine::Aarch64,
            add.to_le_bytes().to_vec(),
            alloc::vec![reloc(0, 3, R_AARCH64_TLSLE_ADD_TPREL_LO12, 0)],
        );
        let err = link_native_objects(&objs).expect_err("0x2020 overflows the 12 bits");
        assert!(format!("{err}").contains("relocation truncated"), "{err}");
    }

    /// GOT references to a symbol the link defines: a load, a call and a
    /// jump take their direct forms; any other instruction,
    /// and every reference to an absolute symbol, reads an 8-byte `.data`
    /// slot the link fills; an import's slot read stays with the writer.
    #[test]
    fn foreign_x86_64_got_references_relax_or_read_a_slot() {
        use crate::c5::object::elf_reloc_types::R_X86_64_GOTPCRELX;
        let sym = |name: &str, section, value, binding| NativeSymbol {
            name: name.to_string(),
            section,
            value,
            size: 0,
            binding,
            kind: 2,
            visibility: 0,
            input_section: None,
        };
        let reloc = |offset, sym_idx, rtype, addend| NativeReloc {
            offset,
            sym_idx,
            rtype,
            addend,
        };
        let code: &[&[u8]] = &[
            &[0xff, 0x15, 0, 0, 0, 0],          // 0: call *f@GOTPCREL(%rip)
            &[0xff, 0x25, 0, 0, 0, 0],          // 6: jmp *f@GOTPCREL(%rip)
            &[0x48, 0x8b, 0x05, 0, 0, 0, 0],    // 12: mov f@GOTPCREL(%rip), %rax
            &[0x48, 0x3b, 0x05, 0, 0, 0, 0],    // 19: cmp f@GOTPCREL(%rip), %rax
            &[0x48, 0x83, 0x3d, 0, 0, 0, 0, 0], // 26: cmpq $0, k@GOTPCREL(%rip)
            &[0x48, 0x8b, 0x05, 0, 0, 0, 0],    // 34: mov k@GOTPCREL(%rip), %rax
            &[0xff, 0x15, 0, 0, 0, 0],          // 41: call *imp@GOTPCREL(%rip)
        ];
        let mut a = blank_object(NativeMachine::X86_64);
        a.text = code.concat();
        a.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0, 0),
            sym("f", NativeSymSection::Undef, 0, 1),
            sym("k", NativeSymSection::Undef, 0, 1),
            sym("imp", NativeSymSection::Undef, 0, 1),
        ];
        a.text_relocs = alloc::vec![
            reloc(2, 1, R_X86_64_GOTPCRELX, -4),
            reloc(8, 1, R_X86_64_GOTPCRELX, -4),
            reloc(15, 1, R_X86_64_REX_GOTPCRELX, -4),
            reloc(22, 1, R_X86_64_REX_GOTPCRELX, -4),
            reloc(29, 2, R_X86_64_GOTPCREL, -5),
            reloc(37, 2, R_X86_64_REX_GOTPCRELX, -4),
            reloc(43, 3, R_X86_64_GOTPCRELX, -4),
        ];
        let mut b = blank_object(NativeMachine::X86_64);
        b.text = alloc::vec![0xc3];
        b.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0, 0),
            sym("f", NativeSymSection::Text, 0, 1),
            sym("k", NativeSymSection::Abs, 0x1234, 1),
        ];
        let merged = link_native_objects_with_options(&[a, b], true).expect("link");
        let f = 48i32;
        let t = &merged.text;
        let rel = |at: usize| i32::from_le_bytes(t[at..at + 4].try_into().unwrap());
        assert_eq!(
            (&t[0..2], rel(2)),
            (&[0x67, 0xe8][..], f - 6),
            "addr32 call"
        );
        assert_eq!((t[6], rel(7), t[11]), (0xe9, f - 11, 0x90), "jmp; nop");
        assert_eq!((t[13], rel(15)), (0x8d, f - 19), "lea");
        assert_eq!(&t[19..22], [0x48, 0x3b, 0x05], "the cmp keeps its form");
        assert_eq!(t[35], 0x8b, "an absolute symbol keeps the load");

        let parked = |at: u64| {
            let p = (merged.pending_imports.iter())
                .find(|p| p.text_offset == at)
                .unwrap_or_else(|| panic!("no parked site at {at}"));
            (p.target_section, p.addend, p.rtype, p.slot_load)
        };
        let (f_slot, k_slot) = (0i64, 8i64);
        assert_eq!(
            parked(22),
            (NativeSymSection::Data, f_slot - 4, R_X86_64_PC32, false)
        );
        assert_eq!(
            parked(29),
            (NativeSymSection::Data, k_slot - 5, R_X86_64_PC32, false)
        );
        assert_eq!(
            parked(37),
            (NativeSymSection::Data, k_slot - 4, R_X86_64_PC32, false),
            "one slot per symbol"
        );
        assert_eq!(
            parked(43),
            (NativeSymSection::Undef, -4, R_X86_64_GOTPCRELX, true),
            "the import's own slot"
        );
        let slot =
            |at: i64| u64::from_le_bytes(merged.data[at as usize..][..8].try_into().unwrap());
        assert_eq!(slot(k_slot), 0x1234, "a constant needs no relocation");
        let filled: Vec<_> = (merged.data_abs_relocs.iter())
            .map(|r| (r.slot_offset, r.target))
            .collect();
        assert!(
            matches!(filled[..], [(0, MergedTarget::Text(48))]),
            "{filled:?}"
        );
    }

    /// A: accessor code, `tl` at 4 of a 16-byte `.tdata` and a 0x2000-byte
    /// `.tbss`; symbols 1 `tl`, 2 `ext`, 3 `__tls_get_addr`, 4 the module
    /// base. B: `ext` at the start of its block, which lands at 0x2010.
    fn tls_accessor(
        machine: NativeMachine,
        text: Vec<u8>,
        relocs: &[(u64, usize, u32, i64)],
    ) -> Vec<NativeObject> {
        let sym = |name: &str, section, value, binding, kind| NativeSymbol {
            name: name.to_string(),
            section,
            value,
            size: 0,
            binding,
            kind,
            visibility: 0,
            input_section: None,
        };
        let mut a = blank_object(machine);
        a.tls_data = alloc::vec![0; 16];
        a.tls_bss_size = 0x2000;
        a.tls_align = 8;
        a.text = text;
        a.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0, 0, 0),
            sym("tl", NativeSymSection::Tls, 4, 0, 6),
            sym("ext", NativeSymSection::Undef, 0, 1, 6),
            sym(TLS_GET_ADDR, NativeSymSection::Undef, 0, 1, 0),
            sym(TLS_MODULE_BASE, NativeSymSection::Undef, 0, 1, 6),
        ];
        a.text_relocs = (relocs.iter())
            .map(|&(offset, sym_idx, rtype, addend)| NativeReloc {
                offset,
                sym_idx,
                rtype,
                addend,
            })
            .collect();
        let mut b = blank_object(machine);
        b.tls_bss_size = 4;
        b.tls_align = 4;
        b.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0, 0, 0),
            sym("ext", NativeSymSection::Tls, 0, 1, 6),
        ];
        alloc::vec![a, b]
    }

    /// Each x86-64 model's sequence becomes its local-exec form, without its
    /// `__tls_get_addr` call. The block, 0x2014 bytes
    /// rounded to 0x2018, ends at the thread pointer: `ext` at -8, `tl` -0x2014.
    #[test]
    fn foreign_x86_64_thread_local_sequences_become_local_exec() {
        use crate::c5::object::elf_reloc_types::{
            R_X86_64_DTPOFF32, R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTPCRELX, R_X86_64_GOTTPOFF,
            R_X86_64_TLSDESC_CALL, R_X86_64_TLSGD, R_X86_64_TLSLD,
        };
        let code: &[&[u8]] = &[
            &[0x48, 0x8b, 0x05, 0, 0, 0, 0], // 0: mov ext@gottpoff(%rip), %rax
            &[0x4c, 0x03, 0x25, 0, 0, 0, 0], // 7: add ext@gottpoff(%rip), %r12
            &[0x48, 0x03, 0x0d, 0, 0, 0, 0], // 14: add ext@gottpoff(%rip), %rcx
            &[0x4c, 0x8b, 0x0d, 0, 0, 0, 0], // 21: mov tl@gottpoff(%rip), %r9
            &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 28: data16 lea ext@tlsgd(%rip), %rdi
            &[0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0], // 36: call __tls_get_addr@plt
            &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 44: the -fno-plt form
            &[0x66, 0x48, 0xff, 0x15, 0, 0, 0, 0], // 52: call *__tls_get_addr@gotpcrel
            &[0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 60: lea tl@tlsld(%rip), %rdi
            &[0xe8, 0, 0, 0, 0],             // 67: call __tls_get_addr@plt
            &[0x8b, 0x80, 0, 0, 0, 0],       // 72: mov tl@dtpoff(%rax), %eax
            &[0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 78: lea tl@tlsld(%rip), %rdi
            &[0xff, 0x15, 0, 0, 0, 0],       // 85: call *__tls_get_addr@gotpcrel
            &[0x4c, 0x8d, 0x05, 0, 0, 0, 0], // 91: lea ext@tlsdesc(%rip), %r8
            &[0xff, 0x10],                   // 98: call *ext@tlscall(%rax)
            &[0x48, 0x8d, 0x05, 0, 0, 0, 0], // 100: lea base@tlsdesc(%rip), %rax
            &[0xff, 0x10],                   // 107: call *base@tlscall(%rax)
            &[0x64, 0x8b, 0x90, 0, 0, 0, 0], // 109: mov %fs:tl@dtpoff(%rax), %edx
        ];
        let relocs = [
            (3, 2, R_X86_64_GOTTPOFF, -4),
            (10, 2, R_X86_64_GOTTPOFF, -4),
            (17, 2, R_X86_64_GOTTPOFF, -4),
            (24, 1, R_X86_64_GOTTPOFF, -4),
            (32, 2, R_X86_64_TLSGD, -4),
            (40, 3, R_X86_64_PLT32, -4),
            (48, 2, R_X86_64_TLSGD, -4),
            (56, 3, R_X86_64_GOTPCRELX, -4),
            (63, 1, R_X86_64_TLSLD, -4),
            (68, 3, R_X86_64_PLT32, -4),
            (74, 1, R_X86_64_DTPOFF32, 0),
            (81, 1, R_X86_64_TLSLD, -4),
            (87, 3, R_X86_64_GOTPCRELX, -4),
            (94, 2, R_X86_64_GOTPC32_TLSDESC, -4),
            (98, 2, R_X86_64_TLSDESC_CALL, 0),
            (103, 4, R_X86_64_GOTPC32_TLSDESC, -4),
            (107, 4, R_X86_64_TLSDESC_CALL, 0),
            (112, 1, R_X86_64_DTPOFF32, 0),
        ];
        let objs = tls_accessor(NativeMachine::X86_64, code.concat(), &relocs);
        let merged = link_native_objects(&objs).expect("link");
        assert!(merged.imports.is_empty(), "{:?}", merged.imports);
        let ext = (-8i32).to_le_bytes();
        let tl = (-0x2014i32).to_le_bytes();
        let load_tp = [0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0];
        let want: &[&[u8]] = &[
            &[0x48, 0xc7, 0xc0],
            &ext, // mov $-8, %rax
            &[0x49, 0x81, 0xc4],
            &ext, // add $-8, %r12
            &[0x48, 0x8d, 0x89],
            &ext, // lea -8(%rcx), %rcx
            &[0x49, 0xc7, 0xc1],
            &tl, // mov $-0x2014, %r9
            &load_tp,
            &[0x48, 0x8d, 0x80],
            &ext, // lea -8(%rax), %rax
            &load_tp,
            &[0x48, 0x8d, 0x80],
            &ext,
            &[0x66; 3],
            &load_tp,
            &[0x8b, 0x80],
            &tl, // mov -0x2014(%rax), %eax
            &[0x66; 4],
            &load_tp,
            &[0x49, 0xc7, 0xc0],
            &ext, // mov $-8, %r8
            &[0x66, 0x90],
            &[0x48, 0xc7, 0xc0, 0, 0, 0, 0], // mov $0, %rax
            &[0x66, 0x90],
            &[0x64, 0x8b, 0x90],
            &tl, // mov %fs:-0x2014(%rax), %edx
        ];
        assert_eq!(&merged.text[..116], &want.concat()[..]);

        // Refused: bytes not the sequence, a sequence without its call.
        let err = |code: &[u8], relocs: &[(u64, usize, u32, i64)]| {
            let objs = tls_accessor(NativeMachine::X86_64, code.to_vec(), relocs);
            format!("{}", link_native_objects(&objs).expect_err("refused"))
        };
        let msg = err(
            &[0x48, 0x8d, 0x05, 0, 0, 0, 0],
            &[(3, 2, R_X86_64_GOTTPOFF, -4)],
        );
        assert!(msg.contains("cannot rewrite R_X86_64_GOTTPOFF"), "{msg}");
        let msg = err(
            &[
                0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0, 0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0,
            ],
            &[(4, 2, R_X86_64_TLSGD, -4)],
        );
        assert!(msg.contains("`__tls_get_addr`"), "{msg}");
        let objs = tls_accessor(
            NativeMachine::X86_64,
            code.concat(),
            &[(3, 2, R_X86_64_GOTTPOFF, -4)],
        );
        let msg = format!(
            "{}",
            link_native_objects_with_options(&objs, true).expect_err("a shared library")
        );
        assert!(msg.contains("unsupported R_X86_64_GOTTPOFF"), "{msg}");
    }

    /// The aarch64 counterparts, `movz` / `movk` of `ext`'s offset 0x2020 (the
    /// block starts past the 16-byte TCB).
    #[test]
    fn foreign_aarch64_thread_local_sequences_become_local_exec() {
        use crate::c5::object::elf_reloc_types::{
            R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSDESC_CALL,
            R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSGD_ADD_LO12_NC, R_AARCH64_TLSGD_ADR_PAGE21,
            R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
        };
        let words = |w: &[u32]| -> Vec<u8> { w.iter().flat_map(|w| w.to_le_bytes()).collect() };
        let nop = 0xd503_201f;
        let code = words(&[
            0x9000_0003, // 0: adrp x3, :gottprel:ext
            0xf940_0063, // 4: ldr x3, [x3, :gottprel_lo12:ext]
            0x9000_0000, // 8: adrp x0, :tlsgd:ext
            0x9100_0000, // 12: add x0, x0, :tlsgd_lo12:ext
            0x9400_0000, // 16: bl __tls_get_addr
            nop,         // 20
            0x9000_0000, // 24: adrp x0, :tlsdesc:ext
            0xf940_0001, // 28: ldr x1, [x0, :tlsdesc_lo12:ext]
            0x9100_0000, // 32: add x0, x0, :tlsdesc_lo12:ext
            0xd63f_0020, // 36: blr x1
        ]);
        let relocs = [
            (0, 2, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0),
            (4, 2, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0),
            (8, 2, R_AARCH64_TLSGD_ADR_PAGE21, 0),
            (12, 2, R_AARCH64_TLSGD_ADD_LO12_NC, 0),
            (16, 3, R_AARCH64_CALL26, 0),
            (24, 2, R_AARCH64_TLSDESC_ADR_PAGE21, 0),
            (28, 2, R_AARCH64_TLSDESC_LD64_LO12, 0),
            (32, 2, R_AARCH64_TLSDESC_ADD_LO12, 0),
            (36, 2, R_AARCH64_TLSDESC_CALL, 0),
        ];
        let objs = tls_accessor(NativeMachine::Aarch64, code, &relocs);
        let merged = link_native_objects(&objs).expect("link");
        assert!(merged.imports.is_empty(), "{:?}", merged.imports);
        let movz = |rd: u32| 0xd2a0_0000 | rd;
        let movk = |rd: u32| 0xf280_0000 | 0x2020 << 5 | rd;
        let want = words(&[
            movz(3),
            movk(3),
            movz(0),
            movk(0),
            0xd53b_d041, // mrs x1, tpidr_el0
            0x8b00_0020, // add x0, x1, x0
            movz(0),
            movk(0),
            nop,
            nop,
        ]);
        assert_eq!(&merged.text[..40], &want[..]);

        // The `movk` continues the `movz` only in the register the page took.
        let objs = tls_accessor(
            NativeMachine::Aarch64,
            words(&[0x9000_0003, 0xf940_0064]),
            &relocs[..2],
        );
        let msg = format!("{}", link_native_objects(&objs).expect_err("x4 from x3"));
        assert!(
            msg.contains("cannot rewrite R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC"),
            "{msg}"
        );
    }

    /// `libtl.so` exporting `ext`, as a thread-local or an ordinary object.
    fn tls_library(machine: NativeMachine, tls: bool) -> SharedLibrary {
        let ext = || ["ext".to_string()].into_iter().collect();
        SharedLibrary {
            soname: "libtl.so".to_string(),
            machine,
            exports: ext(),
            slot_exports: Default::default(),
            data_exports: if tls { Default::default() } else { ext() },
            tls_exports: if tls { ext() } else { Default::default() },
            object_sizes: Default::default(),
            export_symbols: Default::default(),
            export_versions: Default::default(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        }
    }

    /// An initial-exec reference to a thread-local a shared library
    /// defines keeps its code and reads the GOT slot of an import, which
    /// the loader fills with the variable's offset from the thread pointer.
    #[test]
    fn an_initial_exec_reference_to_a_library_thread_local_reads_a_got_slot() {
        use crate::c5::object::elf_reloc_types::{
            R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
            R_X86_64_GOTTPOFF,
        };
        let words = |w: &[u32]| -> Vec<u8> { w.iter().flat_map(|w| w.to_le_bytes()).collect() };
        let cases = [
            (
                NativeMachine::X86_64,
                alloc::vec![
                    0x48, 0x8b, 0x05, 0, 0, 0, 0, // mov ext@gottpoff(%rip), %rax
                    0x4c, 0x03, 0x25, 0, 0, 0, 0, // add ext@gottpoff(%rip), %r12
                ],
                alloc::vec![
                    (3, 2, R_X86_64_GOTTPOFF, -4),
                    (10, 2, R_X86_64_GOTTPOFF, -4)
                ],
            ),
            (
                NativeMachine::Aarch64,
                words(&[
                    0x9000_0003, // adrp x3, :gottprel:ext
                    0xf940_0063, // ldr x3, [x3, :gottprel_lo12:ext]
                ]),
                alloc::vec![
                    (0, 2, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0),
                    (4, 2, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0),
                ],
            ),
        ];
        for (machine, code, relocs) in cases {
            let objs = tls_accessor(machine, code.clone(), &relocs);
            let lib = tls_library(machine, true);
            let merged =
                link_native_objects_with_shared_libs(&objs[..1], false, &[lib]).expect("link");
            assert_eq!(merged.imports, ["ext"], "{machine:?}");
            assert_eq!(merged.tls_imports, [0].into(), "{machine:?}");
            assert_eq!(merged.dylibs, ["libtl.so"], "{machine:?}");
            assert_eq!(&merged.text[..code.len()], &code[..], "{machine:?}");
            let sites: Vec<_> = (merged.pending_imports.iter())
                .map(|p| {
                    (
                        p.text_offset,
                        p.import_index,
                        p.rtype,
                        p.addend,
                        p.slot_load,
                    )
                })
                .collect();
            let want: Vec<_> = (relocs.iter())
                .map(|&(at, _, rtype, addend)| (at, 0, rtype, addend, true))
                .collect();
            assert_eq!(sites, want, "{machine:?}");
        }
    }

    /// The general-dynamic and descriptor sequences reaching a shared
    /// library's thread-local become initial-exec ones, reading the GOT
    /// slot of the thread-local's import, without the
    /// `__tls_get_addr` call.
    #[test]
    fn a_library_thread_locals_dynamic_sequences_become_initial_exec() {
        use crate::c5::object::elf_reloc_types::{
            R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSDESC_CALL,
            R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSGD_ADD_LO12_NC, R_AARCH64_TLSGD_ADR_PAGE21,
            R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
            R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTPCRELX, R_X86_64_GOTTPOFF, R_X86_64_TLSDESC_CALL,
            R_X86_64_TLSGD,
        };
        let link = |machine, code: Vec<u8>, relocs: &[(u64, usize, u32, i64)]| {
            let objs = tls_accessor(machine, code, relocs);
            let lib = tls_library(machine, true);
            let merged =
                link_native_objects_with_shared_libs(&objs[..1], false, &[lib]).expect("link");
            assert_eq!(merged.imports, ["ext"], "{machine:?}");
            assert_eq!(merged.tls_imports, [0].into(), "{machine:?}");
            let slots: Vec<_> = (merged.pending_imports.iter())
                .map(|p| {
                    (
                        p.text_offset,
                        p.import_index,
                        p.rtype,
                        p.addend,
                        p.slot_load,
                    )
                })
                .collect();
            (merged.text, slots)
        };
        let x86_64: &[&[u8]] = &[
            &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 0: data16 lea ext@tlsgd(%rip), %rdi
            &[0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0], // 8: call __tls_get_addr@plt
            &[0x66, 0x48, 0x8d, 0x3d, 0, 0, 0, 0], // 16: the -fno-plt form
            &[0x66, 0x48, 0xff, 0x15, 0, 0, 0, 0], // 24: call *__tls_get_addr@gotpcrel
            &[0x4c, 0x8d, 0x05, 0, 0, 0, 0],       // 32: lea ext@tlsdesc(%rip), %r8
            &[0xff, 0x10],                         // 39: call *ext@tlscall(%rax)
        ];
        let (text, slots) = link(
            NativeMachine::X86_64,
            x86_64.concat(),
            &[
                (4, 2, R_X86_64_TLSGD, -4),
                (12, 3, R_X86_64_PLT32, -4),
                (20, 2, R_X86_64_TLSGD, -4),
                (28, 3, R_X86_64_GOTPCRELX, -4),
                (35, 2, R_X86_64_GOTPC32_TLSDESC, -4),
                (39, 2, R_X86_64_TLSDESC_CALL, 0),
            ],
        );
        let load_tp = [0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0];
        let want: &[&[u8]] = &[
            &load_tp,
            &[0x48, 0x03, 0x05, 0, 0, 0, 0], // add ext@gottpoff(%rip), %rax
            &load_tp,
            &[0x48, 0x03, 0x05, 0, 0, 0, 0],
            &[0x4c, 0x8b, 0x05, 0, 0, 0, 0], // mov ext@gottpoff(%rip), %r8
            &[0x66, 0x90],
        ];
        assert_eq!(&text[..41], &want.concat()[..]);
        let gottpoff = |at| (at, 0, R_X86_64_GOTTPOFF, -4, true);
        assert_eq!(slots, [gottpoff(12), gottpoff(28), gottpoff(35)]);

        let words = |w: &[u32]| -> Vec<u8> { w.iter().flat_map(|w| w.to_le_bytes()).collect() };
        let nop = 0xd503_201f;
        let (text, slots) = link(
            NativeMachine::Aarch64,
            words(&[
                0x9000_0000, // 0: adrp x0, :tlsgd:ext
                0x9100_0000, // 4: add x0, x0, :tlsgd_lo12:ext
                0x9400_0000, // 8: bl __tls_get_addr
                nop,         // 12
                0x9000_0000, // 16: adrp x0, :tlsdesc:ext
                0xf940_0001, // 20: ldr x1, [x0, :tlsdesc_lo12:ext]
                0x9100_0000, // 24: add x0, x0, :tlsdesc_lo12:ext
                0xd63f_0020, // 28: blr x1
            ]),
            &[
                (0, 2, R_AARCH64_TLSGD_ADR_PAGE21, 0),
                (4, 2, R_AARCH64_TLSGD_ADD_LO12_NC, 0),
                (8, 3, R_AARCH64_CALL26, 0),
                (16, 2, R_AARCH64_TLSDESC_ADR_PAGE21, 0),
                (20, 2, R_AARCH64_TLSDESC_LD64_LO12, 0),
                (24, 2, R_AARCH64_TLSDESC_ADD_LO12, 0),
                (28, 2, R_AARCH64_TLSDESC_CALL, 0),
            ],
        );
        let want = words(&[
            0x9000_0000, // adrp x0, :gottprel:ext
            0xf940_0000, // ldr x0, [x0, :gottprel_lo12:ext]
            0xd53b_d041, // mrs x1, tpidr_el0
            0x8b00_0020, // add x0, x1, x0
            0x9000_0000,
            0xf940_0000,
            nop,
            nop,
        ]);
        assert_eq!(&text[..32], &want[..]);
        let page = |at| (at, 0, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0, true);
        let in_page = |at| (at, 0, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0, true);
        assert_eq!(slots, [page(0), in_page(4), page(16), in_page(20)]);
    }

    /// A local-exec or local-dynamic access cannot reach a shared
    /// library's thread-local, and a sequence the rewrite does not
    /// recognize is refused.
    #[test]
    fn a_library_thread_local_is_refused_to_the_other_models() {
        use crate::c5::object::elf_reloc_types::{
            R_X86_64_DTPOFF32, R_X86_64_TLSGD, R_X86_64_TPOFF32,
        };
        let refused = |code: &[u8], relocs: &[(u64, usize, u32, i64)]| {
            let objs = tls_accessor(NativeMachine::X86_64, code.to_vec(), relocs);
            let lib = tls_library(NativeMachine::X86_64, true);
            let err = link_native_objects_with_shared_libs(&objs[..1], false, &[lib]);
            format!("{}", err.expect_err("refused"))
        };
        for (code, rtype, name) in [
            (
                &[0x48, 0x81, 0xc0, 0, 0, 0, 0][..],
                R_X86_64_TPOFF32,
                "R_X86_64_TPOFF32 (23)",
            ), // add $ext@tpoff, %rax
            (
                &[0x8b, 0x80, 0, 0, 0, 0, 0][..],
                R_X86_64_DTPOFF32,
                "R_X86_64_DTPOFF32 (21)",
            ), // mov ext@dtpoff(%rax), %eax
        ] {
            let msg = refused(code, &[(2, 2, rtype, 0)]);
            assert!(
                msg.contains(&format!(
                    "{name} against symbol `ext`, a thread-local of shared library `libtl.so`: \
                     a local-exec or local-dynamic access reaches only the executable's own \
                     thread-locals"
                )),
                "{msg}"
            );
        }
        let msg = refused(
            &[
                0x48, 0x8d, 0x3d, 0, 0, 0, 0, // lea ext@tlsgd(%rip), %rdi, no data16
                0x66, 0x66, 0x48, 0xe8, 0, 0, 0, 0, // call __tls_get_addr@plt
            ],
            &[(3, 2, R_X86_64_TLSGD, -4), (11, 3, R_X86_64_PLT32, -4)],
        );
        assert!(
            msg.contains("cannot rewrite R_X86_64_TLSGD (19) against symbol `ext` to initial-exec"),
            "{msg}"
        );
    }

    /// A thread-local access binds no library's ordinary symbol, and no
    /// other reference binds a library's thread-local: neither names an
    /// address the loader could give the other, so both are refused.
    #[test]
    fn a_thread_local_and_an_ordinary_symbol_do_not_bind_to_each_other() {
        use crate::c5::object::elf_reloc_types::R_X86_64_GOTTPOFF;
        let link = |obj: NativeObject, tls: bool| {
            let lib = tls_library(NativeMachine::X86_64, tls);
            let err = link_native_objects_with_shared_libs(&[obj], false, &[lib]);
            format!("{}", err.expect_err("refused"))
        };
        let objs = tls_accessor(
            NativeMachine::X86_64,
            alloc::vec![0x48, 0x8b, 0x05, 0, 0, 0, 0], // mov ext@gottpoff(%rip), %rax
            &[(3, 2, R_X86_64_GOTTPOFF, -4)],
        );
        let msg = link(objs[0].clone(), false);
        assert!(
            msg.contains(
                "`ext` is accessed as a thread-local but shared library `libtl.so` defines it \
                 as an ordinary symbol"
            ),
            "{msg}"
        );
        let ordinary = |text: bool| {
            let mut o = blank_object(NativeMachine::X86_64);
            o.symbols = alloc::vec![
                NativeSymbol {
                    name: String::new(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
                NativeSymbol {
                    name: "ext".to_string(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 1,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
            ];
            let reloc = |offset, rtype, addend| NativeReloc {
                offset,
                sym_idx: 1,
                rtype,
                addend,
            };
            if text {
                // `movl ext(%rip), %eax`
                o.text = alloc::vec![0x8b, 0x05, 0, 0, 0, 0];
                o.text_relocs = alloc::vec![reloc(2, R_X86_64_PC32, -4)];
            } else {
                // `void *p = &ext;`
                o.data = alloc::vec![0; 8];
                o.data_relocs = alloc::vec![reloc(0, R_X86_64_64, 0)];
            }
            o
        };
        for text in [true, false] {
            let msg = link(ordinary(text), true);
            assert!(
                msg.contains(
                    "`ext` is a thread-local of shared library `libtl.so` but is referenced as \
                     an ordinary symbol"
                ),
                "{msg}"
            );
        }
    }

    /// A thread-local definition listed only in an object's badc note is
    /// strong against another object's weak and strong table entries.
    #[test]
    fn a_note_only_thread_local_definition_is_strong() {
        // mov %fs:0, %rax; add $0, %rax -- an access the note names.
        let access = || {
            let mut o = blank_object(NativeMachine::X86_64);
            o.text = alloc::vec![0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, 0x48, 0x81, 0xc0];
            o.text.extend_from_slice(&[0; 4]);
            o.elf_tpoff_fixups = alloc::vec![(12, ElfTpoffTarget::Extern("tw".to_string()))];
            o
        };
        let definer = |binding: Option<u8>| {
            let mut o = blank_object(NativeMachine::X86_64);
            o.tls_data = alloc::vec![0; 8];
            o.tls_align = 8;
            o.tls_symbols = alloc::vec![("tw".to_string(), 0, 8)];
            if let Some(binding) = binding {
                o.symbols = alloc::vec![NativeSymbol {
                    name: "tw".to_string(),
                    section: NativeSymSection::Tls,
                    value: 0,
                    size: 8,
                    binding,
                    kind: 6,
                    visibility: 0,
                    input_section: None,
                }];
            }
            o
        };
        let tpoff = |objs: &[NativeObject]| {
            let merged = link_native_objects(objs).expect("link");
            i32::from_le_bytes(merged.text[12..16].try_into().unwrap())
        };
        // The 16-byte block ends at the thread pointer: the first definer's
        // copy sits at -16, the second's at -8.
        assert_eq!(tpoff(&[access(), definer(Some(2)), definer(None)]), -8);
        assert_eq!(tpoff(&[access(), definer(None), definer(Some(2))]), -16);
        let err = link_native_objects(&[access(), definer(Some(1)), definer(None)])
            .expect_err("two strong definitions");
        assert!(
            format!("{err}").contains("multiple definition of `tw`"),
            "{err}"
        );
    }

    /// A noted thread-local access no unit defines is an undefined
    /// reference, and one to a shared library's thread-local is refused:
    /// the noted forms reach the image's own block only.
    #[test]
    fn a_noted_access_to_an_undefined_thread_local_is_diagnosed() {
        let mut obj = blank_object(NativeMachine::X86_64);
        // mov %fs:0, %rax; add $0, %rax
        obj.text = alloc::vec![0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, 0x48, 0x81, 0xc0];
        obj.text.extend_from_slice(&[0; 4]);
        obj.elf_tpoff_fixups = alloc::vec![(12, ElfTpoffTarget::Extern("ext".to_string()))];
        let err = link_native_objects(core::slice::from_ref(&obj)).expect_err("undefined");
        assert!(
            format!("{err}").contains("undefined reference to `ext`"),
            "{err}"
        );
        let lib = tls_library(NativeMachine::X86_64, true);
        let err = link_native_objects_with_shared_libs(&[obj], false, &[lib]).expect_err("lib");
        assert!(
            format!("{err}").contains(
                "`ext` is a thread-local of shared library `libtl.so`, and this access reaches \
                 only the image's own thread-locals"
            ),
            "{err}"
        );
    }

    /// A shared-library data object an object reads directly, as
    /// another compiler's code does, gets a copy in `.bss` at the size
    /// and alignment the library states, bound to the library's object
    /// by a copy relocation and to the library as a load-time need, whatever
    /// badc's note says of the name. A library that states no size cannot
    /// give one; without copies the read is refused and a `lea` loads the slot.
    #[test]
    fn a_library_object_read_directly_gets_a_copy() {
        let lib = |sizes: bool| SharedLibrary {
            soname: "libcnt.so".to_string(),
            machine: NativeMachine::X86_64,
            exports: ["counter".to_string()].into_iter().collect(),
            slot_exports: Default::default(),
            data_exports: ["counter".to_string()].into_iter().collect(),
            tls_exports: Default::default(),
            object_sizes: if sizes {
                [("counter".to_string(), (24, 8))].into_iter().collect()
            } else {
                Default::default()
            },
            export_symbols: Default::default(),
            export_versions: Default::default(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        // `movl counter(%rip), %eax`, or `leaq counter(%rip), %rax`.
        let reader = |routed: bool, text: &[u8]| {
            let mut o = blank_object(NativeMachine::X86_64);
            o.text = text.to_vec();
            o.bss_size = 4;
            o.symbols = alloc::vec![
                NativeSymbol {
                    name: String::new(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 0,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
                NativeSymbol {
                    name: "counter".to_string(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: 1,
                    kind: 0,
                    visibility: 0,
                    input_section: None,
                },
            ];
            o.text_relocs = alloc::vec![NativeReloc {
                offset: text.len() as u64 - 4,
                sym_idx: 1,
                rtype: R_X86_64_PC32,
                addend: -4,
            }];
            if routed {
                o.extern_data_names = alloc::vec!["counter".to_string()];
            }
            o
        };
        let movl: &[u8] = &[0x8b, 0x05, 0, 0, 0, 0];
        let leaq: &[u8] = &[0x48, 0x8d, 0x05, 0, 0, 0, 0];
        for routed in [false, true] {
            let merged =
                link_native_objects_with_shared_libs(&[reader(routed, movl)], false, &[lib(true)])
                    .expect("link");
            let copy = merged.defined.get("counter").expect("the copy is defined");
            assert_eq!(
                (copy.section, copy.value, copy.size),
                (NativeSymSection::Bss, 8, 24),
                "past the unit's 4 bytes, on the object's alignment"
            );
            assert_eq!(
                merged.copy_relocs,
                alloc::vec![("counter".to_string(), "counter".to_string())]
            );
            assert!(
                merged.dylibs.iter().any(|d| d == "libcnt.so"),
                "{:?}",
                merged.dylibs
            );
        }

        let err =
            link_native_objects_with_shared_libs(&[reader(false, movl)], false, &[lib(false)])
                .expect_err("no size, no copy");
        assert!(format!("{err}").contains("states no size"), "{err}");

        let no_copies = LinkOptions {
            format: BinaryFormat::MachO,
            ..Default::default()
        };
        let err = link_native_objects_with(&[reader(true, movl)], &[lib(true)], &no_copies)
            .expect_err("no copy relocation");
        assert!(
            format!("{err}").contains("uses it in place or at an offset"),
            "{err}"
        );
        let merged = link_native_objects_with(&[reader(true, leaq)], &[lib(true)], &no_copies)
            .expect("a lea loads the slot");
        assert!(merged.copy_relocs.is_empty());
    }

    /// A data slot holding a shared-library data object's address has
    /// no GOT to go through, so it asks for a copy even from an object
    /// whose note routes its code's references through the GOT, and the
    /// slot takes the copy's address, not the import's call stub.
    #[test]
    fn a_data_initializer_naming_a_library_object_gets_a_copy() {
        use crate::c5::object::elf_reloc_types::R_X86_64_64;
        let lib = SharedLibrary {
            soname: "libcnt.so".to_string(),
            machine: NativeMachine::X86_64,
            exports: ["counter".to_string()].into_iter().collect(),
            slot_exports: Default::default(),
            data_exports: ["counter".to_string()].into_iter().collect(),
            tls_exports: Default::default(),
            object_sizes: [("counter".to_string(), (4, 4))].into_iter().collect(),
            export_symbols: Default::default(),
            export_versions: Default::default(),
            from_image: true,
            main_executable: false,
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
        };
        let mut o = blank_object(NativeMachine::X86_64);
        // `int *const counter_addr = &counter;`
        o.relro = alloc::vec![0; 8];
        o.relro_align = 8;
        o.symbols = alloc::vec![
            NativeSymbol {
                name: String::new(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 0,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
            NativeSymbol {
                name: "counter".to_string(),
                section: NativeSymSection::Undef,
                value: 0,
                size: 0,
                binding: 1,
                kind: 0,
                visibility: 0,
                input_section: None,
            },
        ];
        o.relro_relocs = alloc::vec![NativeReloc {
            offset: 0,
            sym_idx: 1,
            rtype: R_X86_64_64,
            addend: 0,
        }];
        o.extern_data_names = alloc::vec!["counter".to_string()];
        let merged = link_native_objects_with_shared_libs(&[o], false, &[lib]).expect("link");
        let copy = merged.defined.get("counter").expect("the copy is defined");
        assert_eq!(copy.section, NativeSymSection::Bss);
        assert!(
            merged.data_import_refs.is_empty(),
            "no slot points at a stub"
        );
        assert!(
            merged
                .data_abs_relocs
                .iter()
                .any(|r| matches!(r.target, MergedTarget::Data(at) if at as u64 == merged.data.len() as u64 + copy.value)),
            "the slot holds the copy's address"
        );
    }

    /// `/FAILIFMISMATCH`: inputs that agree on a key link; two values for
    /// one key stop the link, naming both inputs.
    #[test]
    fn a_mismatch_key_takes_one_value_across_the_link() {
        let with = |source: &str, pairs: &[(&str, &str)]| NativeObject {
            source: source.to_string(),
            mismatch_keys: (pairs.iter())
                .map(|&(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..blank_object(NativeMachine::X86_64)
        };
        let a = with(
            "a.obj",
            &[
                ("_MSC_VER", "1900"),
                ("RuntimeLibrary", "MD_DynamicRelease"),
            ],
        );
        let b = with("b.obj", &[("_MSC_VER", "1900")]);
        let c = with("c.obj", &[("RuntimeLibrary", "MT_StaticRelease")]);
        assert!(check_mismatch_keys(&[a.clone(), b]).is_ok());
        let err = check_mismatch_keys(&[a, c]).unwrap_err().to_string();
        assert!(
            err.contains(
                "`/FAILIFMISMATCH` key `RuntimeLibrary` is `MD_DynamicRelease` in a.obj \
                 and `MT_StaticRelease` in c.obj"
            ),
            "{err}"
        );
    }

    /// Out-of-range AArch64 `CALL26` relocations to both merged `.text`
    /// symbols and appended PLT stubs (> 128 MiB away) route through
    /// 12-byte veneers inside a nearby branch island.
    #[test]
    fn aarch64_branch_islands_extend_call26_and_plt_past_128_mib() {
        let sym = |name: &str, section, value| NativeSymbol {
            name: name.into(),
            section,
            value,
            size: 0,
            binding: 1,
            kind: 2,
            visibility: 0,
            input_section: None,
        };
        let mut caller = blank_object(NativeMachine::Aarch64);
        caller.source = "caller.o".into();
        // `bl 0; bl 0; ret`
        caller.text = [0x9400_0000u32, 0x9400_0000u32, 0xd65f_03c0u32]
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect();
        caller.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0),
            sym("_start", NativeSymSection::Text, 0),
            sym("far_fn", NativeSymSection::Undef, 0),
            sym("ext_imp", NativeSymSection::Undef, 0),
        ];
        caller.text_relocs = alloc::vec![
            NativeReloc {
                offset: 0,
                sym_idx: 2,
                rtype: R_AARCH64_CALL26,
                addend: 0,
            },
            NativeReloc {
                offset: 4,
                sym_idx: 3,
                rtype: R_AARCH64_CALL26,
                addend: 0,
            },
        ];

        // 130 MiB filler pushes `far_fn` and PLT stubs beyond +/-128 MiB.
        let mut filler = blank_object(NativeMachine::Aarch64);
        filler.source = "filler.o".into();
        filler.text = alloc::vec![0u8; 130 * 1024 * 1024];
        filler.symbols = alloc::vec![sym("", NativeSymSection::Undef, 0)];

        let mut callee = blank_object(NativeMachine::Aarch64);
        callee.source = "callee.o".into();
        callee.text = 0xd65f_03c0u32.to_le_bytes().to_vec();
        callee.symbols = alloc::vec![
            sym("", NativeSymSection::Undef, 0),
            sym("far_fn", NativeSymSection::Text, 0),
        ];

        let mut merged = link_native_objects_with_shared_libs(&[caller, filler, callee], true, &[])
            .expect("link with branch islands");
        let far_off = merged.defined["far_fn"].value as i64;
        assert!(far_off > 128 * 1024 * 1024, "far_fn at {far_off:#x}");
        assert!(
            !merged.branch_islands.is_empty(),
            "expected reserved AArch64 branch islands"
        );
        // `bl far_fn` at offset 0 must jump into a nearby island veneer whose
        // parked ADRP + ADD relocs target `far_fn`.
        let bl0 = u32::from_le_bytes(merged.text[0..4].try_into().unwrap());
        let imm26 = (((bl0 & 0x03FF_FFFF) as i32) << 6) >> 6;
        let veneer0 = (imm26 as i64 * 4) as usize;
        assert!(veneer0 < 128 * 1024 * 1024);
        assert_eq!(&merged.text[veneer0..veneer0 + 4], &AARCH64_ADRP_X16_BYTES);
        assert_eq!(
            &merged.text[veneer0 + 4..veneer0 + 8],
            &AARCH64_ADD_X16_BYTES
        );
        assert_eq!(
            &merged.text[veneer0 + 8..veneer0 + 12],
            &AARCH64_BR_X16_BYTES
        );
        assert!(merged.pending_imports.iter().any(|r| {
            r.text_offset == veneer0 as u64
                && r.rtype == R_AARCH64_ADR_PREL_PG_HI21
                && r.target_section == NativeSymSection::Text
                && r.addend == far_off
        }));
        assert!(merged.pending_imports.iter().any(|r| {
            r.text_offset == (veneer0 + 4) as u64
                && r.rtype == R_AARCH64_ADD_ABS_LO12_NC
                && r.target_section == NativeSymSection::Text
                && r.addend == far_off
        }));

        // Appended PLT stub for `ext_imp` also lies past 128 MiB and must
        // route through a veneer inside the island.
        let tramps = emit_aarch64_plt(&mut merged, DataImportSlots::Bind)
            .expect("emit_aarch64_plt with branch island veneer");
        assert_eq!(tramps.len(), 1);
        let tramp_off = tramps[0].text_offset as i64;
        assert!(tramp_off > 128 * 1024 * 1024);
        let bl1 = u32::from_le_bytes(merged.text[4..8].try_into().unwrap());
        let imm26_1 = (((bl1 & 0x03FF_FFFF) as i32) << 6) >> 6;
        let veneer1 = (4 + imm26_1 as i64 * 4) as usize;
        assert_ne!(veneer1, veneer0);
        assert_eq!(
            &merged.text[veneer1 + 8..veneer1 + 12],
            &AARCH64_BR_X16_BYTES
        );
        assert!(merged.pending_imports.iter().any(|r| {
            r.text_offset == veneer1 as u64
                && r.rtype == R_AARCH64_ADR_PREL_PG_HI21
                && r.target_section == NativeSymSection::Text
                && r.addend == tramp_off
        }));
    }
}
