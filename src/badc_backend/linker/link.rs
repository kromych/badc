//! The native link combines [`NativeObject`] inputs into a [`MergedNative`]
//! for an ELF, PE or Mach-O image writer. [`link_native_objects_with`]
//! orders the layout, symbol resolution and relocation passes.
//! [`MergedNative::imports`] holds names the loader must bind.

#![cfg(feature = "std")]

use crate::badc_backend::object::elf_abi::{
    EM_AARCH64, EM_X86_64, STB_GNU_UNIQUE, STT_FILE, STT_FUNC, STT_NOTYPE, STT_OBJECT, STT_SECTION,
    STT_TLS, STV_DEFAULT, STV_HIDDEN, STV_INTERNAL, STV_PROTECTED,
};
use crate::badc_codegen::diag::Code;
use crate::hash::HashMap;
use alloc::borrow::Cow;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_codegen::error::C5Error;

use super::got_relax::{self, is_x86_64_got_pcrel, is_x86_64_got_slot_ref};
use super::object::{
    EH_FRAME, ElfTpoffTarget, InitTarget, NativeMachine, NativeObject, NativeReloc,
    NativeSymSection, NativeSymbol, RelocOrigin, RelocSite, SectionFamily, SharedLibrary, SymRef,
    reloc_desc,
};
use super::section_groups::SectionGroups;
use crate::badc_codegen::target::BinaryFormat;
use crate::badc_codegen::{
    CompactUnwind, DataImportBind, EhFrameBlock, EhFrameField, EhFrameTarget, GuardTableSymbol,
    PointerSlot,
};

use crate::badc_codegen::layout::{pad_to_align as align_up, round_up as align_usize};
// A tail-call `b <sym>` reaches its target the same way `bl` does --
// a 26-bit PC-relative branch immediate -- so `R_AARCH64_JUMP26` shares
// CALL26's patch, PLT eligibility, and undefined-weak handling. Emitted
// by other toolchains' objects; c5's own codegen uses CALL26 for calls.
// `R_X86_64_REX_GOTPCRELX` is the relaxable variant of GOTPCREL marking
// a `REX mov reg, [rip+disp32]` GOT load (psABI B.2); emitted by c5's
// writer and other toolchains.
use super::tls_relax::{self, Model, TLS_GET_ADDR, TLS_MODULE_BASE};
use super::{internal_err, link_err};
use crate::badc_codegen::elf_reloc_types::AbsCheck;
use crate::badc_codegen::elf_reloc_types::{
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

mod debug;
mod garbage;
mod guard_cf;
mod layout;
mod patch;
mod relocations;
mod shared;
mod symbols;
mod tls;
mod unwind;

#[cfg(test)]
use patch::apply_reloc;
use patch::{
    apply_absolute_reloc, apply_tprel_reloc, is_x86_64_got_distance, park_data_ref,
    park_section_ref, patch_aarch64_pcrel, patch_x86_64_pc32, resolve_merged_target,
    resolve_weak_undef_to_zero,
};

/// The tag this module's diagnostics carry.
const MODULE: &str = "";

/// The language handler a `__try` scope table names (PE).
pub(crate) const LANGUAGE_HANDLER: &str = "__C_specific_handler";

pub(crate) use crate::badc_codegen::elf_reloc_types::{GOT_BASE_SYMBOL, IMAGE_BASE_SYMBOL};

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
    pub(crate) image_base_slots: Vec<crate::badc_codegen::ImageBaseSlot>,
    pub(crate) tls_image_base_slots: Vec<crate::badc_codegen::ImageBaseSlot>,
    /// PC-relative 4-byte slots in [`Self::data`] targeting `.text`
    /// (switch dispatch tables from folded `.rodata`); see
    /// `DataPcRel`.
    pub data_pcrel_relocs: Vec<DataPcRel>,
    /// Text relocations the merge applied in place, kept so a writer
    /// under `--emit-relocs` can re-emit each as a `.rela.text` entry
    /// against the `.text` section symbol.
    pub applied_text_relocs: Vec<AppliedTextReloc>,
    /// The range-extension thunk islands of `.text`, which the PLT pass
    /// routes a call beyond a branch's reach through.
    pub thunk_islands: super::thunks::ThunkIslands,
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
    /// across units. Holds only the libraries an import binds through and,
    /// for a Mach-O image, those that a command names.
    pub dylibs: Vec<String>,
    /// See [`LinkOptions::rpath`].
    pub rpath: Vec<String>,
    /// The entry of [`Self::dylibs`] that is the executable a bundle
    /// loads into, always the last.
    pub main_executable: Option<u32>,
    /// The entries of [`Self::dylibs`] without which a Mach-O image starts:
    /// those that the link names so, and those whose imports are all weak.
    pub weak_dylibs: BTreeSet<u32>,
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
    /// See [`crate::badc_codegen::Build::tls_got`].
    pub(crate) tls_got: Vec<crate::badc_codegen::TlsGotEntry>,
    pub(crate) tls_got_fields: Vec<crate::badc_codegen::TlsGotField>,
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
    pub(crate) macho_tlv_fixups: Vec<crate::badc_codegen::MachoTlvFixup>,
    /// Data-import copy relocations from `#pragma binding(data ...)`,
    /// each `(local_name, host_symbol)`, deduplicated across units. The
    /// final-image writer binds each local data symbol it defines to the
    /// host's data object with an `R_*_COPY` relocation.
    pub copy_relocs: Vec<(String, String)>,
    /// For each copy, by local name, the library it copies the object of,
    /// as an index into `dylibs`, and the version the object binds there,
    /// as [`Self::import_versions`] states one.
    pub copy_libraries: BTreeMap<String, (u32, Option<Option<String>>)>,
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
    pub(crate) unwind: HashMap<u64, crate::badc_codegen::UnwindSteps>,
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
    pub(crate) symbols: Vec<crate::badc_codegen::ImageSymbol>,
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
    pub init_fini_arrays: crate::badc_codegen::InitFiniArrays,
    /// Per-input-section placement records for the merged streams.
    pub section_map: SectionMap,
    /// The first input whose `.note.GNU-stack` asks for an executable
    /// stack.
    pub exec_stack_input: Option<String>,
    /// The Mach-O inputs' unwind tables, placed in the merged streams.
    pub compact_unwind: Vec<CompactUnwind>,
    pub eh_frame: Vec<EhFrameBlock>,
    /// The COFF inputs' `.pdata` entries, placed in the merged streams.
    pub(crate) pe_unwind: Vec<crate::badc_codegen::PeUnwindRange>,
    /// Control Flow Guard's targets and slots, under `--guard-cf`.
    pub guard_cf: Option<crate::badc_codegen::GuardCfLink>,
    /// C-identifier-named sections grouped across units, in the order
    /// their bytes sit in the merged streams. A writer able to carry a
    /// variable section list gives each its own output section; the
    /// rest leave the bytes in the family they were grouped into.
    pub named_sections: Vec<crate::badc_codegen::NamedSection>,
    /// The same for code, as offsets in `text`.
    pub named_code_sections: Vec<crate::badc_codegen::NamedSection>,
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
            &crate::badc_codegen::asm::A64_NOP,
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
        .map(|o| crate::badc_codegen::layout::bss_image_align(o.bss_align));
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
        .unwrap_or(crate::badc_codegen::layout::BSS_ALIGN_MIN)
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
        .fold(
            crate::badc_backend::object::pe::SECTION_ALIGNMENT as u64,
            u64::max,
        );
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
    /// The contributions' [`super::object::InputSection::literals`], if one.
    literals: Option<u8>,
}

/// Record one contribution's extent, widening the entry an earlier
/// contribution to the same name opened.
fn note_extent(extents: &mut Vec<NamedExtent>, e: NamedExtent) {
    match extents.iter_mut().find(|x| x.name == e.name) {
        Some(x) => {
            x.start = x.start.min(e.start);
            x.end = x.end.max(e.end);
            x.align = x.align.max(e.align);
            x.literals = x.literals.filter(|&l| e.literals == Some(l));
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
        *w = (*w).max(s.align.max(super::objc_info::least_align(s)));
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
    let mut order = groups.order(objs, fam);
    order.retain(|&(i, s)| !comdats.holds(i, s));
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
        let src = blob(&objs[i], s.family);
        let content = &src[s.offset as usize..(s.offset + s.size) as usize];
        if super::objc_info::is_image_info(s)
            && let Some(e) = extents.iter().find(|e| e.name == out)
        {
            super::objc_info::merge(&mut data[e.start as usize..e.end as usize], content);
            maps.of(s.family)[i]
                .moved
                .push(moved_section(&objs[i], s, e.start));
            continue;
        }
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
            crate::badc_backend::object::eh_frame::absorb_padding(data, start, end, pad);
        }
        let at = data.len() as u64;
        data.extend_from_slice(content);
        if s.name == EH_FRAME {
            last_eh = Some((at as usize, data.len()));
            let gone: Vec<usize> = (displaced_fdes(&objs[i], i, s, comdats).iter())
                .map(|&(start, _)| (start - s.offset) as usize)
                .collect();
            if !gone.is_empty() {
                crate::badc_backend::object::eh_frame::blank_entries(
                    &mut data[at as usize..],
                    &gone,
                );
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
                align: s.align.max(super::objc_info::least_align(s)),
                bss: false,
                write,
                literals: s.literals,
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
        .map(crate::badc_backend::object::eh_frame::entries)
    else {
        return Vec::new();
    };
    let of_field: HashMap<u64, usize> = (relocs.iter())
        .filter(|r| r.offset >= s.offset && r.offset < s.offset + s.size)
        .map(|r| (r.offset, r.sym_idx))
        .collect();
    let names_gone = |field: u64| {
        let sym = (of_field.get(&field)).and_then(|&i| obj.symbols.get(i));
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
    comdats: &super::comdat::CoffSelection,
) {
    let mut order = groups.order(objs, SectionFamily::Bss);
    order.retain(|&(i, s)| !comdats.holds(i, s));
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
                literals: None,
            },
        );
    }
    if any {
        *bss_size += 1;
    }
}

/// Whether a reference to `name` needs no archive member: the link defines
/// the init/fini array bounds, a named section's `__start_` / `__stop_` or
/// `section$start$` / `section$end$`,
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
        || crate::badc_codegen::mach_o_name::section_bound(name).is_some()
}

/// The names a link defines at the image's header: a PE image's base, and
/// on Mach-O, as ld64 names them, `___dso_handle`, the address
/// `__cxa_atexit` registers a destructor of the image under, and
/// `__mh_execute_header` or `__mh_dylib_header` by the image's type.
pub(crate) fn image_header_symbols(
    pe: bool,
    mach_o: bool,
    shared: bool,
) -> &'static [&'static str] {
    match (pe, mach_o, shared) {
        (true, ..) => &[IMAGE_BASE_SYMBOL],
        (_, true, false) => &["__dso_handle", "_mh_execute_header"],
        (_, true, true) => &["__dso_handle", "_mh_dylib_header"],
        _ => &[],
    }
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
    weak_dylibs: BTreeSet<u32>,
    import_dylib_map: BTreeMap<String, u32>,
    import_symbols: BTreeMap<String, String>,
    import_ordinals: BTreeMap<String, u16>,
    import_hints: BTreeMap<String, u16>,
    import_versions: BTreeMap<String, Option<String>>,
    copy_libraries: BTreeMap<String, (u32, Option<Option<String>>)>,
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

/// A name binds to the first library in link order that exports it, as a
/// system linker resolves it: a library the link read supplies it ahead of
/// a binding, which names the library a header or an `extern "c"` expects.
/// Otherwise a routed name keeps its routing and an unrouted one binds
/// against the first library exporting it; `usable` admits a library by
/// index.
pub(crate) fn supplier(
    name: &str,
    routed: bool,
    libs: &[SharedLibrary],
    usable: impl Fn(usize) -> bool,
) -> Option<Supplier> {
    let exports = |l: &SharedLibrary| l.exports.contains(name) || l.data_exports.contains(name);
    let supplied = |l: &SharedLibrary| l.from_image && exports(l);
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
    /// `-dead_strip_dylibs`: a Mach-O image loads none of the libraries that a
    /// command names if no import binds to it, as an ELF or a PE image does.
    pub dead_strip_dylibs: bool,
    /// `-rpath`: where the loader looks for the libraries of an image, in
    /// order: `LC_RPATH` commands or `DT_RUNPATH`.
    pub rpath: Vec<String>,
    /// `--gc-sections` on an ELF image: the names whose sections stay, beside
    /// those the image exports, with every section they reach.
    pub gc_roots: Option<Vec<String>>,
}

/// [`link_native_objects_with_shared_libs`] under `opts`.
pub fn link_native_objects_with<'a>(
    objs: &'a [NativeObject],
    shared_libs: &'a [SharedLibrary],
    opts: &LinkOptions,
) -> Result<MergedNative, C5Error> {
    check_mismatch_keys(objs)?;
    super::objc_info::check_swift_abi(objs)?;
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
    let pe = opts.format == BinaryFormat::Pe;
    let libs = if pe { shared_libs } else { &[] };
    let slot_reads = super::import_slots::bind_slot_reads(objs, &consts, libs)?;
    let objs = slot_reads.as_ref().map_or(objs, |s| &s.objs[..]);
    let routes = pe
        .then(|| super::import_routes::split_routes(objs))
        .flatten();
    let objs = routes.as_deref().unwrap_or(objs);
    let mut link = Link::new(objs, opts, shared_libs)?;
    link.warnings
        .extend(super::import_routes::bound_definitions(objs));
    if let Some(names) = opts.gc_roots.as_ref().filter(|_| link.init_fini) {
        link.collect_garbage(names);
    }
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
    /// The image loads each library that a command names.
    loads_named: bool,
    /// The image runs `.init` / `.fini` code: an ELF one.
    init_fini: bool,
    /// COFF COMDAT groups' sections, and those selection displaced.
    comdats: super::comdat::CoffSelection,
    preemptible: crate::hash::HashSet<&'a str>,
    shared_libs: &'a [SharedLibrary],
    rpath: Vec<String>,
    /// Union of every shared library's exports: an undefined global
    /// reference whose name appears here is a load-time import, not a
    /// link error.
    shlib_exports: crate::hash::HashSet<&'a str>,
    /// The data-object subset. A reference to one resolves to the
    /// object's address through the GOT (a data import), never to a
    /// PLT stub -- a stub is code, so reading the object through it
    /// returns instructions.
    shlib_data_exports: crate::hash::HashSet<&'a str>,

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
    /// One `__start_` / `__stop_` or `section$start$` / `section$end$` pair
    /// per grouped name, with its visibility.
    start_stop_bounds: Vec<(String, NativeSymSection, u64, u8)>,
    named_sections: Vec<crate::badc_codegen::NamedSection>,
    named_code_sections: Vec<crate::badc_codegen::NamedSection>,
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
    unwind: HashMap<u64, crate::badc_codegen::UnwindSteps>,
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
    data_binding_locals: crate::hash::HashSet<&'a str>,
    /// Names any unit references as data through an undefined symbol;
    /// the symbol table types every undefined reference STT_NOTYPE.
    extern_data_names: crate::hash::HashSet<&'a str>,
    /// Names with dylib routing from any unit's binding map.
    routed_import_names: crate::hash::HashSet<&'a str>,
    /// Mach-O host names a definition's C name satisfies; resolution
    /// reads them, and the image's symbols leave them out.
    host_aliases: crate::hash::HashSet<&'a str>,
    /// `(name, host symbol)` of each shared-library data object the
    /// link gave a copy in `.bss`.
    copies: Vec<(String, String)>,
    /// The shared-library data objects the inputs read directly, which
    /// [`Self::allocate_copies`] gives copies; the layout raises `.bss` to
    /// their alignment.
    copy_candidates: BTreeSet<String>,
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
    pe_unwind: Vec<crate::badc_codegen::PeUnwindRange>,
    guard_cf: Option<crate::badc_codegen::GuardCfLink>,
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
    tls_got: Vec<crate::badc_codegen::TlsGotEntry>,
    tls_got_fields: Vec<crate::badc_codegen::TlsGotField>,
    static_tls: bool,

    pending_imports: Vec<PendingImportReloc>,
    applied_text_relocs: Vec<AppliedTextReloc>,
    thunk_islands: super::thunks::ThunkIslands,
    data_abs_relocs: Vec<DataAbsReloc>,
    image_base_slots: Vec<crate::badc_codegen::ImageBaseSlot>,
    tls_image_base_slots: Vec<crate::badc_codegen::ImageBaseSlot>,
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
            loads_named: opts.format == BinaryFormat::MachO && !opts.dead_strip_dylibs,
            init_fini: opts.format == BinaryFormat::Elf,
            comdats: super::comdat::select_coff(objs)?,
            preemptible: crate::hash::HashSet::default(),
            shared_libs,
            rpath: opts.rpath.clone(),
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
            tls_align: crate::badc_codegen::layout::TLS_ALIGN_MIN,
            tls_symbol_offsets: HashMap::default(),
            tls_defined: BTreeMap::new(),
            text: Vec::new(),
            text_map: Vec::with_capacity(objs.len()),
            text_align: 16,
            data: Vec::new(),
            data_align: crate::badc_codegen::layout::DATA_ALIGN_MIN,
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
            defined: HashMap::default(),
            absolute_defined: HashMap::default(),
            prologue_ends: HashMap::default(),
            early_returns: HashMap::default(),
            unwind: HashMap::default(),
            seh_rows: Vec::new(),
            local_funcs: Vec::new(),
            imports: Vec::new(),
            import_idx_for_name: HashMap::default(),
            flat_imports: BTreeSet::new(),
            data_binding_locals: crate::hash::HashSet::default(),
            extern_data_names: crate::hash::HashSet::default(),
            routed_import_names: crate::hash::HashSet::default(),
            host_aliases: crate::hash::HashSet::default(),
            copies: Vec::new(),
            copy_candidates: BTreeSet::new(),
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
            thunk_islands: Default::default(),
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

    /// Whether the section that defines `sym` is not in the image.
    fn is_dropped(&self, unit: usize, sym: &NativeSymbol) -> bool {
        (sym.input_section).is_some_and(|k| self.comdats.dropped.contains(&(unit, k)))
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
    fn image_symbols(&self) -> Vec<crate::badc_codegen::ImageSymbol> {
        use crate::badc_codegen::{ImageSymbol, SymbolPlace};
        let row = |name: &str, place, size, binding: u8, kind: u8, visibility: u8| ImageSymbol {
            name: name.to_string(),
            place,
            size,
            info: (binding << 4) | kind,
            other: visibility,
        };
        let mut locals = Vec::new();
        let mut globals = Vec::new();
        let mut kept_outside = crate::hash::HashSet::default();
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
                    && !self.is_dropped(i, sym)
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
        let unique: crate::hash::HashSet<&str> = (self.objs.iter())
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
    ) -> Option<crate::badc_codegen::SymbolPlace> {
        use crate::badc_codegen::SymbolPlace;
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
        let mut weak_dylibs = merged_dylibs.weak_dylibs;
        let library = |name: &String| merged_dylibs.import_dylib_map.get(name).copied();
        let is_weak = |n: &&String| {
            weak_refs.contains(n.as_str()) && !strong_refs.contains(n.as_str())
                || library(n).is_some_and(|i| weak_dylibs.contains(&i))
        };
        let weak_imports: BTreeSet<String> =
            (self.imports.iter()).filter(is_weak).cloned().collect();
        if self.mach_o {
            let (weak, strong): (Vec<_>, Vec<_>) =
                (self.imports.iter()).partition(|n| weak_imports.contains(*n));
            let strong: BTreeSet<u32> = strong.into_iter().filter_map(library).collect();
            let weak = weak.into_iter().filter_map(library);
            weak_dylibs.extend(weak.filter(|i| !strong.contains(i)));
        }
        Ok(MergedNative {
            text: self.text,
            text_align: self.text_align,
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
            thunk_islands: self.thunk_islands,
            data_abs_relocs: self.data_abs_relocs,
            image_base_slots: self.image_base_slots,
            tls_image_base_slots: self.tls_image_base_slots,
            data_pcrel_relocs: self.data_pcrel_relocs,
            data_import_refs: self.data_import_refs,
            tls_data_import_refs: self.tls_data_import_refs,
            data_import_rva_refs: self.data_import_rva_refs,
            machine: self.machine,
            dylibs: merged_dylibs.dylibs,
            rpath: self.rpath,
            main_executable: merged_dylibs.main_executable,
            weak_dylibs,
            import_dylib_map: merged_dylibs.import_dylib_map,
            import_symbols: merged_dylibs.import_symbols,
            import_ordinals: merged_dylibs.import_ordinals,
            import_hints: merged_dylibs.import_hints,
            import_versions: merged_dylibs.import_versions,
            copy_libraries: merged_dylibs.copy_libraries,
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
            init_fini_arrays: crate::badc_codegen::InitFiniArrays {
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
    fixups: Vec<crate::badc_codegen::MachoTlvFixup>,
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
        let mut interned: HashMap<&'a [u8], u64> = HashMap::default();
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
    pub fn of(target: crate::badc_codegen::target::Target, placed: bool) -> Self {
        use crate::badc_codegen::target::BinaryFormat;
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
    target: crate::badc_codegen::target::Target,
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

/// `emit_plt` for x86_64: each call site's disp32 reaches its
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

/// `emit_plt` for aarch64. CALL26 / JUMP26 are PC-relative, so the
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
                let (site, target) = (reloc.text_offset as i64, tramp as i64 + reloc.addend);
                let target =
                    (merged.thunk_islands.route(&mut merged.text, site, target)).unwrap_or(target);
                patch_aarch64_pcrel(
                    &mut merged.text,
                    reloc.text_offset as usize,
                    target,
                    &RelocOrigin::merged(".text").at(
                        NativeMachine::Aarch64,
                        reloc.rtype,
                        &name,
                        reloc.text_offset,
                    ),
                )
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

#[cfg(test)]
mod tests;
