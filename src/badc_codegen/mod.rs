//! Program representation, SSA construction, optimization, assembly, and
//! machine-code and WebAssembly emission shared by all frontends.
//! [`Program`] supplies `ssa::bodies::FunctionBodies` for the optimizer.
//! Native lowering assigns registers and emits code and fixups for the
//! object writers. WebAssembly lowering builds a module for its writer.

/// Keep the driver banner and the reproducible object marker in step.
#[macro_export]
macro_rules! compiler_version {
    (gnu) => { "4.3.0" };
    (line $(, $tail:expr)*) => {
        concat!(
            "badc ",
            env!("CARGO_PKG_VERSION"),
            " (gcc-compatible, GNU C ",
            $crate::compiler_version!(gnu),
            $($tail,)*
            ")"
        )
    };
}

/// Stable producer string for object files. The driver adds its own build
/// provenance only when reporting its version to a user.
pub const OUTPUT_MARKER: &str = compiler_version!(line);

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_codegen::diag::Code;
use crate::badc_codegen::symbol::Symbol;
use crate::badc_codegen::symbol::SymbolClass;
use target::{Arch, CallConv};

mod abi;
mod fixups;
mod options;
mod symbols;
mod unwind;

pub use abi::*;
pub use fixups::*;
pub use fixups::{
    CompactUnwind, DataImportBind, EhFrameBlock, EhFrameField, EhFrameTarget, ExportForm,
    NamedSection, PointerSlot,
};
pub use options::*;
pub use options::{
    BuildId, DEFAULT_SSP_BUFFER_SIZE, ElfImageOptions, EntryArea, ExecForm, FixedReg, FixedRegs,
    GuardCfLink, GuardSeg, GuardSlot, GuardSymbol, GuardTableSymbol, Hardening, IndirectBranch,
    MachOImageOptions, NativeOptions, OutputKind, PatchableEntry, PeImageOptions, Profiling,
    SYSV_TLS_GUARD_OFFSET, StackGuard, StackProtect, StackProtector, fixed_register,
    stack_guard_sysreg,
};
pub use symbols::InitFiniArrays;
pub use symbols::*;
pub use unwind::*;

pub(crate) mod aarch64_isa;
pub(crate) mod aarch64_simd;
pub(crate) mod aarch64_sve;
pub mod asm;
pub mod bigint;
pub mod crt_symbols;
pub mod diag;
#[cfg_attr(not(feature = "native-emit"), allow(dead_code))]
pub mod elf_reloc_types;
pub mod error;
pub mod init_table;
pub mod ir;
#[cfg(feature = "std")]
pub(crate) mod jobserver;
pub mod layout;
pub mod library_fns;
pub mod line_marker;
pub mod mach_o_name;
pub mod op;
pub mod program;
pub mod simd;
pub mod softfloat;
pub mod softfp;
pub mod symbol;
pub mod target;
#[cfg(test)]
pub(crate) mod test_targets;
pub mod threads;
pub mod types;
pub(crate) mod wasm_simd;
pub(crate) mod x86_isa;
pub mod x86_simd;

pub use aarch64_isa::{Aarch64ExtError, Aarch64Features};
pub use error::C5Error;
#[cfg(feature = "std")]
pub use jobserver::use_jobserver;
pub use mach_o_name::name as mach_o_symbol_name;
pub use program::{AutoInclude, Program, SymVisibility, VariableInfo};
#[cfg(feature = "linker")]
pub use program::{Binding, DylibSpec};
#[cfg(feature = "linker")]
pub use symbol::Linkage;
#[cfg(feature = "linker")]
pub use target::Subsystem;
pub use target::{BinaryFormat, CodeModel, ElfClass, Target};
pub use threads::{LentThreads, set_backend_threads, set_thread_budget, set_worker_stack};
pub use types::{StructDef, StructField};
pub use x86_isa::{X86ExtOption, X86Features};

pub mod aarch64;
// Host-ABI aggregate classifier. Consumed by `plan_call_args` and
// the walker once struct arguments / returns route through the host
// ABI; the rules + unit tests land first as a standalone unit.
#[allow(dead_code)]
pub mod abi_classify;
pub mod aggregate;
pub mod asm_fold;
mod asm_writes;
mod c_library;
pub use asm_writes::asm_template_writes;
pub use c_library::CExport;
pub mod listing;
pub(crate) mod magic;
pub mod map_syms;
pub mod passes;
pub mod ssa;
mod va_arg;
pub use ssa::reg_alloc::{AllocationStats, allocation_stats};
#[cfg(feature = "target-wasm")]
#[cfg_attr(not(feature = "native-emit"), allow(dead_code))]
pub mod wasm;
pub mod x86_64;

/// An independent caller can request Wasm lowering without linking
/// any runtime members, even when another consumer enabled the linker.
#[cfg(all(feature = "linker", feature = "target-wasm"))]
pub type WasmRuntime<'a> = Option<&'a dyn wasm::Runtime>;
#[cfg(not(all(feature = "linker", feature = "target-wasm")))]
pub type WasmRuntime<'a> = Option<&'a core::convert::Infallible>;

/// The link tests check the emitter's recorded unwind steps against it.
#[cfg(all(test, feature = "linker", badc_x86_64))]
pub(crate) use x86_64::decode_x86_64_prologue_unwind;

/// Which fields of a page-relative reference a fixup record covers;
/// carried by [`DataFixup`], [`FuncFixup`] and [`GotFixup`].
pub use aarch64::patch::AddrPart;

/// Upper bound on ent_pcs the lowering needs to look up. The
/// per-arch `lower` sizes `pc_to_native` by this value so
/// every `ent_pc` / `end_pc` / `block_start_pc` / sentinel write
/// the SSA emit produces lands in range.
pub fn pc_extent_for_lowering(
    program: &Program,
    ssa_funcs: &[crate::badc_codegen::ir::FunctionSsa],
) -> usize {
    // The one at the extent stands for the end of the code.
    let ends = ssa_funcs.iter().map(|f| f.end_pc.max(f.ent_pc + 1));
    let from_ssa = ends.max().unwrap_or(0);
    // Cross-TU function-import placeholders sit past the
    // highest `end_pc`; the codegen's per-`Inst::Call` fixup
    // pass uses the same dense `pc_to_native` table to
    // recognize them as out-of-range, so the table has to
    // cover the placeholder range too.
    let from_imports = program
        .extern_function_imports
        .iter()
        .map(|(pc, _)| *pc)
        .max()
        .unwrap_or(0);
    from_ssa.max(from_imports)
}

/// A map from PC to the native offset its code starts at, read as the
/// table the lowering fills: `usize::MAX` where a PC in range has none.
/// The lowering's PCs are dense, so its map is that table. A link's PCs are
/// offsets into the merged code, of which only the function entries and
/// the relocation targets are named, so its map holds those alone.
#[derive(Debug, Clone)]
pub enum PcMap {
    Table(Vec<usize>),
    Sparse {
        len: usize,
        at: crate::hash::HashMap<usize, usize>,
    },
}

impl Default for PcMap {
    fn default() -> Self {
        PcMap::Table(Vec::new())
    }
}

impl From<Vec<usize>> for PcMap {
    fn from(table: Vec<usize>) -> Self {
        PcMap::Table(table)
    }
}

impl FromIterator<usize> for PcMap {
    fn from_iter<I: IntoIterator<Item = usize>>(iter: I) -> Self {
        PcMap::Table(iter.into_iter().collect())
    }
}

impl PcMap {
    /// An empty map that holds only the entries set.
    pub fn sparse() -> Self {
        PcMap::Sparse {
            len: 0,
            at: crate::hash::HashMap::default(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            PcMap::Table(t) => t.len(),
            PcMap::Sparse { len, .. } => *len,
        }
    }

    pub fn get(&self, pc: usize) -> Option<&usize> {
        match self {
            PcMap::Table(t) => t.get(pc),
            PcMap::Sparse { len, at } => (pc < *len).then(|| at.get(&pc).unwrap_or(&usize::MAX)),
        }
    }

    pub fn last(&self) -> Option<&usize> {
        self.get(self.len().checked_sub(1)?)
    }

    /// Append an entry for the PC `len()`.
    pub fn push(&mut self, native: usize) {
        match self {
            PcMap::Table(t) => t.push(native),
            PcMap::Sparse { len, at } => {
                at.insert(*len, native);
                *len += 1;
            }
        }
    }

    /// Set `pc`'s entry, extending the map to hold it.
    pub fn set(&mut self, pc: usize, native: usize) {
        match self {
            PcMap::Table(t) => {
                if t.len() <= pc {
                    t.resize(pc + 1, usize::MAX);
                }
                t[pc] = native;
            }
            PcMap::Sparse { len, at } => {
                *len = (*len).max(pc + 1);
                at.insert(pc, native);
            }
        }
    }

    /// Extend the map to `len` PCs, the new ones without an entry.
    pub fn extend_to(&mut self, new_len: usize) {
        match self {
            PcMap::Table(t) if t.len() < new_len => t.resize(new_len, usize::MAX),
            PcMap::Sparse { len, .. } => *len = (*len).max(new_len),
            PcMap::Table(_) => {}
        }
    }
}

impl core::ops::Index<usize> for PcMap {
    type Output = usize;
    fn index(&self, pc: usize) -> &usize {
        self.get(pc).expect("a PC the map holds")
    }
}

/// A `.debug_line` row: the instruction whose first byte is at `at` in
/// `Build::text` belongs to `line` and `col` of file `file`, an index into
/// `Program::source_files`. `col` is 1-based, 0 where the frontend records
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRow {
    pub at: usize,
    pub line: u32,
    pub col: u32,
    pub file: u32,
}

#[derive(Debug, Default)]
pub struct Build {
    /// What the lowering's sink reported, at the level each row
    /// resolved to. The caller prints them; a row that resolved to
    /// `Error` has already failed the lowering.
    pub diagnostics: Vec<crate::badc_codegen::diag::Diagnostic>,
    /// Machine code, ready to be placed in `__TEXT,__text`.
    pub text: Vec<u8>,
    /// Named data sections a writer can emit in their own right, as
    /// offsets in the data stream. Only the merged link path fills this.
    pub named_sections: Vec<NamedSection>,
    /// The exports an ordinal or `NONAME` shapes (PE).
    pub export_forms: Vec<ExportForm>,
    /// A PE name import's hint by its symbol, where an import library
    /// states one.
    pub import_hints: alloc::collections::BTreeMap<String, u16>,
    /// The prologue steps an asm function's `.seh_*` directives give it,
    /// keyed by its name.
    pub asm_unwind: Vec<(String, UnwindSteps)>,
    /// Named code sections, as offsets in `text`. Only the merged link path
    /// fills this. Each image writer gives each a header, and the link
    /// places them ahead of the other code; for PE each one starts on a
    /// multiple of the image's section alignment.
    pub named_code_sections: Vec<NamedSection>,
    /// The linked Mach-O inputs' unwind tables; only the merged link path
    /// fills them.
    pub compact_unwind: Vec<CompactUnwind>,
    pub eh_frame: Vec<EhFrameBlock>,
    /// Data slots naming an import, which the loader binds (Mach-O, ELF).
    pub data_import_binds: Vec<DataImportBind>,
    /// The same for `_Thread_local` template slots (`tls_data` offsets).
    pub tls_data_import_binds: Vec<DataImportBind>,
    /// Imports, ascending, whose call stub code takes as a value: an ELF
    /// executable publishes it as the import's address (a canonical PLT entry).
    pub canonical_imports: Vec<usize>,
    /// Imports, ascending, that name the image's own definitions.
    pub preemptible_imports: Vec<usize>,
    /// `--emit-relocs` records; empty unless the link requested them.
    pub emitted_relocs: Vec<EmittedFinalReloc>,
    /// Data-import copy relocations resolved against the merged symbol
    /// table (multi-TU link path). Each names a host data symbol to
    /// export at a local data/bss slot the image defines, bound with an
    /// `R_*_COPY` relocation. Empty on the single-TU and non-ELF paths.
    pub copy_relocs: Vec<CopyRelocReq>,
    /// Initialized data segment: string literals + zero-initialized
    /// globals. Copied into `__DATA,__data` by the writer; offsets
    /// into this buffer match the SSA emit's view of the data
    /// segment, so a `DataFixup { data_offset: K }` resolves to
    /// byte K of this `Vec`.
    pub data: Vec<u8>,
    /// Length of the read-only prefix of [`Self::data`]. Bytes below
    /// it are `const`-qualified storage with no relocated slot, so the
    /// image writers can place them in a section the loader maps
    /// without write permission; the rest stays writable. Zero when
    /// the producer segregated nothing.
    pub data_ro_len: usize,
    /// End of the relro region: `data[data_ro_len..data_relro_len]`
    /// is read-only storage with loader-written slots. The ELF image
    /// writer covers it by `PT_GNU_RELRO`; writers without such a
    /// mechanism keep it writable. Equals [`Self::data_ro_len`] when
    /// the producer segregated no such region.
    pub data_relro_len: usize,
    /// Base alignment `data` requires in the image, at least 8.
    /// Raised past 8 only by linked foreign sections with a larger
    /// sh_addralign (e.g. `.rodata.cst16`); the writers place the
    /// data section at a multiple of it.
    pub data_align: usize,
    /// Base alignment `text` requires in the image, at least 16.
    /// Raised past 16 only by an inline-asm alignment directive above
    /// the section default (`.p2align 6`) or a linked object with a
    /// larger `.text` sh_addralign; a raise makes every writer place
    /// `text[0]` at a multiple of it (relocatable ELF via sh_addralign,
    /// the image writers past their entry stub) so section-relative
    /// alignment padding holds absolutely. At the default 16 the
    /// writers keep their established placement byte-identically.
    pub text_align: usize,
    /// Bytes of zero-initialized data placed past the file image, in the
    /// `[data.len(), data.len() + bss_size)` offset range. Carries no file
    /// storage: the loader zero-fills it (ELF `p_memsz > p_filesz`, PE
    /// `VirtualSize > SizeOfRawData`, Mach-O `vmsize > filesize`). A data
    /// offset at or past `data.len()` names a byte in this region.
    pub bss_size: i64,
    /// `.init_array` / `.fini_array` placement in `data`. Consumed by the
    /// dynamic-ELF writer to emit DT_INIT_ARRAY / DT_FINI_ARRAY.
    pub init_fini_arrays: InitFiniArrays,
    /// Offset (within `text`) of the program's entry point. Becomes
    /// the entry address of `LC_MAIN`.
    pub entry_offset: usize,
    /// Each entry records a placeholder reference (adrp + ldr) the
    /// codegen left for the image writer to patch with the resolved
    /// address of the __got slot of import `import_index`.
    pub got_fixups: Vec<GotFixup>,
    /// Each entry records an `adrp + add` placeholder pair the codegen
    /// left for a load-of-data-address sequence. The writer patches it
    /// with the page-relative address of `__data + data_offset`.
    pub data_fixups: Vec<DataFixup>,
    /// Sites naming the GOT base (ELF) or `__ImageBase` (PE).
    pub base_fixups: Vec<BaseFixup>,
    /// Fields holding the distance between two image addresses; see [`ImageRelField`].
    pub image_rel_fields: Vec<ImageRelField>,
    /// Object-linked PC-relative fields that read an import's slot.
    /// Populated only by the multi-object synthesizer; see
    /// [`GotPcRelFixup`].
    pub got_pcrel_fixups: Vec<GotPcRelFixup>,
    /// Read-only data the emit produced (switch dispatch tables) with
    /// its code-reference and slot fixups. See [`RodataBuild`].
    pub rodata: RodataBuild,
    /// Object-link rel32 slots in the data stream targeting `.text`.
    /// Populated only by the multi-object synthesizer; see
    /// [`DataPcRelReloc`].
    pub data_pcrel_relocs: Vec<DataPcRelReloc>,
    /// Object-link pc-relative fields in `Build::text` targeting the
    /// data-byte space. Populated only by the multi-object
    /// synthesizer; see [`TextPcRelReloc`].
    pub text_pcrel_relocs: Vec<TextPcRelReloc>,
    /// Object-link absolute fields in `Build::text`. Populated only by
    /// the multi-object synthesizer, and only for an output format
    /// that rebases an executable section; see [`TextAbsReloc`].
    pub text_abs_relocs: Vec<TextAbsReloc>,
    /// Each entry records an `adrp + add` placeholder pair the codegen
    /// left for a function-pointer literal. The writer patches it with
    /// the page-relative address of `__text + target_native_offset`.
    pub func_fixups: Vec<FuncFixup>,
    /// Sparse map from SSA-tier PC (ent_pc / end_pc /
    /// block_start_pc / sentinel) to the byte offset within
    /// `Build::text` where that PC's emitted instructions start.
    /// `usize::MAX` for indices that aren't a recognized PC. The
    /// last entry is the total code length, so `[i+1] - [i]` gives
    /// the byte length covered between PCs `i` and `i+1`.
    pub pc_to_native: PcMap,
    /// `ent_pc` of every function the lowering emitted, in
    /// lowering (= emission) order. The DWARF builder iterates
    /// this to produce one `Subprog` per function.
    pub func_ent_pcs: Vec<usize>,
    /// Byte offset just past each function's last instruction, parallel to
    /// [`Self::func_ent_pcs`]. The next entry's start is not the same
    /// number under [`NativeOptions::min_function_alignment`], which puts
    /// fill between the two; a symbol's size and a DWARF subprogram's
    /// high PC take this instead. Empty for producers that record no ends
    /// (the linker's synthesized build, test fixtures), where the next
    /// function's start stands in as before.
    pub func_ends: Vec<usize>,
    /// `-fpatchable-function-entry` NOP areas, one per function that has
    /// one, in emission order.
    pub patchable_entries: Vec<EntryArea>,
    /// Byte offsets of the profiling call sites `-mrecord-mcount`
    /// records, in emission order.
    pub mcount_sites: Vec<usize>,
    /// The functions that return ahead of their frame, in emission order.
    pub early_returns: Vec<EarlyReturn>,
    /// The `__try` scope tables, in emission order.
    pub seh_rows: Vec<SehRow>,
    /// The text offset of the language handler an input defines, which the
    /// scope tables name instead of an imported one.
    pub seh_handler: Option<usize>,
    /// Source-level function names parallel to `func_ent_pcs`,
    /// populated from `FunctionSsa::name` during the per-arch
    /// emit loop. Empty entries surface for archive-reloaded
    /// units (the name doesn't round-trip yet) and for test-only
    /// fixtures. The symbol-table and DWARF emitters consult
    /// this column first, then fall back to a `fn_<ent_pc>`
    /// placeholder.
    pub func_names: Vec<String>,
    /// Per-arch call sites to external symbols recorded during
    /// the SSA emit pass, before PLT trampoline application.
    /// Final-image writers don't read this; the
    /// `OutputKind::Relocatable` writer surfaces each entry as
    /// an ELF `.rela.text` reloc against the import's symbol.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub reloc_call_sites: Vec<RelocCallSite>,
    /// Cross-TU user-function call sites. Each entry pairs the
    /// byte offset of the BL / CALL placeholder with the callee's
    /// symbol name. The codegen redirects every `Inst::Call`
    /// whose `target_pc` matches a [`Program::extern_function_imports`]
    /// placeholder into this list, leaves the imm26 / disp32
    /// at zero, and skips the matching intra-unit `Fixup::Bl`
    /// resolution. The `OutputKind::Relocatable` writer emits one
    /// undefined-extern symbol per unique name plus one
    /// `R_AARCH64_CALL26` / `R_X86_64_PLT32` reloc per call site
    /// in `.rela.text`. The JIT refuses a build with entries here
    /// (`undefined reference`); final-image writers leave the
    /// field untouched.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub user_extern_call_sites: Vec<UserExternCallSite>,
    /// Calls and tail branches to code of the unit beyond the branch's
    /// reach. The `OutputKind::Relocatable` writer leaves each one a
    /// relocation against the unit's text, which the link routes
    /// through a range-extension thunk.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub far_branch_sites: Vec<FarBranchSite>,
    /// Cross-TU data references. Populated by the SSA emitters
    /// for every `Inst::ImmData(0)` whose value-id appears in
    /// `FunctionSsa::extern_imm_data_refs`. The
    /// `OutputKind::Relocatable` writer turns each entry into
    /// a named undefined-data symbol + a `.rela.text` pair
    /// (`R_AARCH64_ADR_PREL_PG_HI21 + ADD_ABS_LO12_NC` on
    /// aarch64, `R_X86_64_PC32` on x86_64). Final-image writers
    /// resolve them through the linker's merged symbol table.
    #[allow(dead_code)] // consumed only by the std-only elf_reloc writer
    pub user_extern_data_refs: Vec<UserExternDataRef>,
    /// SSA-side `.debug_line` rows, one each time the source position
    /// recorded for consecutive instructions changes. Empty for builds
    /// whose SSA has no source info attached.
    pub ssa_line_rows: Vec<LineRow>,
    /// Per-Build resolved import set. Built by lowering once it knows
    /// which libc ops the program uses; consumed by the wire-format
    /// writer to populate the IAT / dynsym / __got tables.
    /// `GotFixup::import_index` is an index into `imports.imports`.
    pub imports: ResolvedImports,
    /// ABI in effect for this build. Set by `lower_for` from the
    /// target. The wire-format writers read it for entry-stub
    /// register choices (which int-arg register holds argc /
    /// argv at `_start`, etc.) so the choice lives in one place
    /// rather than being re-derived from `Machine` per writer.
    pub abi: Abi,
    /// Thread-local data segment, byte-for-byte copy of
    /// `Program::tls_data`. The writer routes the first
    /// `tls_init_size` bytes to `.tdata` (initialized TLS image)
    /// and the remainder to `.tbss` (zero-fill TLS bss).
    pub tls_data: Vec<u8>,
    /// Number of `tls_data` bytes that are statically initialized.
    /// `tls_data.len() - tls_init_size` bytes are zero-fill.
    pub tls_init_size: usize,
    /// Zero-filled thread-local bytes past `tls_data`
    /// ([`Program::tls_zero_fill_len`]).
    pub tls_zero_fill_len: usize,
    /// Alignment of `tls_data`, at least 8: the ELF writer's `PT_TLS`
    /// `p_align`, and the rounding the thread-pointer-relative offsets
    /// take (variant II rounds the block size up to it, variant I the
    /// TCB reserve).
    pub tls_align: usize,
    /// A shared library's thread-local GOT entries, the text fields reading
    /// them, and whether an initial-exec one needs the static TLS block.
    pub tls_got: Vec<TlsGotEntry>,
    pub tls_got_fields: Vec<TlsGotField>,
    pub static_tls: bool,
    /// Win64 TLS-index fixups -- one entry per `Inst::TlsAddr`
    /// lowering site on a Win64 target. The writer reserves a
    /// 4-byte `_tls_index` slot in `.data`, builds the
    /// `IMAGE_TLS_DIRECTORY`, and patches each fixup with the
    /// displacement to the slot. Empty for non-Win64 targets and
    /// for Win64 programs with no `_Thread_local` globals.
    pub tls_index_fixups: Vec<TlsIndexFixup>,
    /// The data-byte offset of a link-defined `_tls_index` the TLS directory names.
    pub tls_index_slot: Option<u64>,
    /// The data-byte offset and size of the delay-load descriptor table.
    pub delay_import_table: Option<(u64, u64)>,
    /// macOS arm64 Thread-Local Variable fixups -- one entry per
    /// `Inst::TlsAddr` site on macOS. Each records an
    /// `adrp + add` pair to be patched with the address of the
    /// per-variable `__thread_vars` descriptor.
    pub macho_tlv_fixups: Vec<MachoTlvFixup>,
    /// macOS arm64 TLV descriptors. One entry per distinct TLS
    /// variable referenced by the program; each descriptor's
    /// `offset_in_block` is the byte offset within
    /// `Build::tls_data` (matching `Inst::TlsAddr`'s operand).
    /// The writer emits a 24-byte descriptor per entry into the
    /// `__DATA,__thread_vars` section: `[ __tlv_bootstrap | 0 |
    /// offset_in_block ]`. Empty unless the target is macOS arm64
    /// and the program declares `_Thread_local` globals.
    pub macho_tlv_descriptors: Vec<MachoTlvDescriptor>,
    /// Linux/x86_64 TLS access fixups -- one entry per `Inst::TlsAddr`
    /// site. The codegen emits `mov rd, fs:[0]; sub rd, imm32` with
    /// `imm32` left 0; the linker patches it with the variable's
    /// negative offset from the thread pointer once the units' TLS
    /// blocks are merged. Carries the access target (a cross-unit
    /// extern symbol, or this unit's own TLS at a byte offset) because
    /// the per-variable offset is only known after the merge. Empty for
    /// non-Linux/x86_64 targets and for programs with no TLS access.
    pub elf_tpoff_fixups: Vec<ElfTpoffFixup>,
    /// Address-of-global initializers (`int *p = &x;`). Each
    /// entry pairs a 8-byte slot in `data` with the data-
    /// segment offset of the variable being pointed at. Mirror
    /// of [`Program::data_relocs`]; `lower_for` clones it onto
    /// `Build` so the per-format writer doesn't have to plumb
    /// the program through alongside the build.
    pub data_relocs: Vec<crate::badc_codegen::program::DataReloc>,
    /// Pointer-to-extern-data initializers; mirror of
    /// [`Program::extern_data_relocs`]. The per-format writer emits a
    /// named relocation against the data symbol, resolved at link time.
    pub extern_data_relocs: Vec<crate::badc_codegen::program::ExternDataReloc>,
    /// Function-pointer initializers in the data segment. Mirror
    /// of [`Program::code_relocs`]. Each entry pairs a data-segment
    /// slot with the ent_pc of a function; the per-format
    /// writer translates the PC to the native code offset via
    /// `pc_to_native` and patches the slot to the runtime
    /// code address.
    pub code_relocs: Vec<crate::badc_codegen::program::CodeReloc>,
    /// Address-constant initializers of `_Thread_local` objects; mirrors of
    /// [`Program::tls_data_relocs`] / `tls_extern_data_relocs` /
    /// `tls_code_relocs`. Slots are `tls_data` offsets, so the per-format
    /// writer sites them against the TLS template rather than `.data`.
    pub tls_data_relocs: Vec<crate::badc_codegen::program::DataReloc>,
    pub tls_extern_data_relocs: Vec<crate::badc_codegen::program::ExternDataReloc>,
    pub tls_code_relocs: Vec<crate::badc_codegen::program::CodeReloc>,
    /// Data slots holding a `&&label` address, filled by native emit
    /// once each owning function's block layout is final.
    pub label_relocs: Vec<LabelReloc>,
    /// `.data` and `_Thread_local` template slots naming `__ImageBase`.
    pub image_base_slots: Vec<ImageBaseSlot>,
    pub tls_image_base_slots: Vec<ImageBaseSlot>,
    /// `#pragma export(<name>)`-declared functions. Mirror of
    /// [`Program::exports`]. Empty for executable output;
    /// populated for shared-library output, when the
    /// per-format writer turns each entry into a real export
    /// record.
    pub exports: Vec<crate::badc_codegen::program::ExportedFunction>,
    /// Defined global symbols carried as dynamic exports of an
    /// executable image. macOS links an executable so its
    /// default-visibility globals are exported, which lets a
    /// dynamically loaded module (`dlopen`) bind against the
    /// executable's symbols (an extension module resolving the host
    /// program's objects and functions). Populated only for executable
    /// Mach-O output; empty for shared libraries (which use
    /// `exports`) and on other targets, whose writers ignore it.
    pub dynamic_exports: Vec<DynamicExport>,
    /// A PE image's forwarded exports: `(name, "dll.export")`.
    pub forwarded_exports: Vec<(String, String)>,
    /// The exports of protected visibility, which an ELF image states as
    /// `STV_PROTECTED` in `.dynsym`.
    pub protected_exports: alloc::collections::BTreeSet<String>,
    /// The definitions bound `STB_GNU_UNIQUE`, which an ELF image states in
    /// both symbol tables and marks `ELFOSABI_GNU` for.
    pub unique_symbols: alloc::collections::BTreeSet<String>,
    /// A linked image's static symbol table past its import trampolines,
    /// locals first. Empty where no link produced the build.
    pub image_symbols: Vec<ImageSymbol>,
    /// Whether this build should produce an executable or a
    /// shared library (dylib / .so / DLL). Set from
    /// [`NativeOptions::output_kind`]. The writer dispatches
    /// on this to pick filetype, entry-point machinery, and
    /// export-table layout.
    pub output_kind: OutputKind,
    /// [`NativeOptions::pic`] or [`NativeOptions::pic_link`]. The
    /// relocatable writer reads it to place `const` storage whose
    /// initializer carries a relocation: `.rodata` without it (the
    /// relocation resolves at link time and nothing writes the storage
    /// afterwards), `.data.rel.ro` with it (the load-time fixup needs a
    /// writable page until the relocation is applied). Keeping the two
    /// apart lets `.rodata` stay pure, so the pure `const` objects of
    /// the same unit hold the read-only prefix.
    pub pic_link: bool,
    /// [`NativeOptions::function_sections`].
    pub function_sections: bool,
    /// [`NativeOptions::data_sections`].
    pub data_sections: bool,
    /// The executable's form. The ELF writer places an image of a
    /// placed form at its link address and adds the loader tables when
    /// it binds a shared-library symbol.
    pub exec_form: ExecForm,
    /// The container options a link asked for.
    pub elf: ElfImageOptions,
    /// Mirror of [`NativeOptions::code_model`]. The relocatable writer

    /// reads it to pick the external-address form; see [`CodeModel`].
    pub code_model: CodeModel,
    /// Mirror of [`NativeOptions::elf_class`]. Fixes the on-disk
    /// record widths and the relocation ABI of a `-c` object.
    pub elf_class: ElfClass,
    /// Mirror of [`NativeOptions::keep_local_labels`]. The relocatable
    /// writer keeps the assembler's local-label temporaries in `.symtab`
    /// when set.
    pub keep_local_labels: bool,
    /// The shared library's own name, recorded in the image so a
    /// consumer that links against it by name references the file it
    /// loads at runtime (PE export-directory Name, Mach-O
    /// `LC_ID_DYLIB` install name). `None` falls back to the
    /// per-format default. Set to the `-o` basename for `--shared`.
    pub shared_lib_name: Option<alloc::string::String>,
    /// The directories the image names to its loader, in order (`-rpath`).
    pub rpath: Vec<alloc::string::String>,
    /// Bytecode PC of a user-defined `DllMain`. Mirror of
    /// [`Program::dllmain_pc`]; only the PE writer reads it,
    /// and only for [`OutputKind::SharedLibrary`] output.
    /// `None` (no user DllMain) -> writer emits the
    /// boilerplate `mov eax, 1; ret` stub. `Some(pc)` -> writer
    /// suppresses the stub and points
    /// `IMAGE_OPTIONAL_HEADER64::AddressOfEntryPoint` at the
    /// user's body via `pc_to_native[pc]`.
    pub dllmain_pc: Option<usize>,
    /// Mirror of [`NativeOptions::debug_info`], assigned in
    /// `lower_for`. The per-format writers gate DWARF section
    /// emission on this -- when `false`, no `.debug_*` sections
    /// appear in the output image. `Build::default()` derives
    /// `false`.
    pub debug_info: bool,
    /// [`NativeOptions::unwind_tables`].
    pub unwind_tables: bool,
    /// Pre-baked merged DWARF byte streams. Set by the
    /// multi-TU link synthesizer (`synth_build.rs`) so the
    /// final-image writer consumes the linker-merged bytes
    /// instead of regenerating via `dwarf::emit`. `None`
    /// (the in-memory compile path) falls back to the on-the-fly
    /// emitter. Each tuple element is the matching standard
    /// section payload; relocs against runtime addresses
    /// (`DwarfReloc` entries from the producer) are still
    /// pending and need to be applied by the writer once it
    /// knows the final vmaddr layout.
    #[allow(dead_code)]
    pub merged_dwarf: Option<MergedDwarf>,
    /// The path a PE image's debug directory names for its program
    /// database; the PE writer then also writes the PDB.
    pub pdb_path: Option<String>,
    /// The compiled resource files (`.res`) a PE image carries in `.rsrc`.
    pub resources: Vec<Vec<u8>>,
    /// A PE image's form, see [`PeImageOptions`].
    pub pe: PeImageOptions,
    /// A Mach-O image's form, see [`MachOImageOptions`].
    pub mach_o: MachOImageOptions,
    /// Byte offset within `Build::text` of each import's PLT
    /// trampoline. Indexed by `ResolvedImports::imports` slot --
    /// `plt_trampoline_offsets[i]` is the local code address the
    /// per-format writer should expose as `imports[i].local_name`
    /// in the static symbol table. `None` for an import with no
    /// trampoline (a data import bound through the GOT/IAT); the
    /// writers must not synthesize a text symbol for those.
    ///
    /// Each trampoline is a tiny GOT/IAT-load + tail-jump (3
    /// instructions on aarch64 / 1 instruction on x86_64) that
    /// the per-arch lowering emits at the tail of the user code.
    /// Every `Inst::CallExt` / `Terminator::TailExt` lowering
    /// branches here via `bl` / `call rel32` instead of inlining
    /// the GOT load -- so a debugger's `b malloc` resolves
    /// against this in-image local symbol rather than getting
    /// lost in the dynamic linker's macro-expansion sites.
    pub plt_trampoline_offsets: Vec<Option<usize>>,
    /// What a [`LowerMode::DataLivenessProbe`] lowering stops at; `None` once one completes.
    pub data_liveness: Option<crate::badc_codegen::ssa::shadow::DataLiveness>,
    /// Set when [`LowerMode::DataLivenessProbe`] stopped the lowering at
    /// the report above. Every field but `data_liveness` is then unset,
    /// and only the compaction retry's caller may read it.
    pub stopped_at_data_liveness: bool,
    /// `--dump-ssa` text for this lowering, buffered rather than written
    /// straight to stderr: a build discarded by the compaction retry
    /// must not leave its dump behind next to the final one.
    pub ssa_dump: alloc::string::String,
    /// Per line of `ssa_dump`, the source position of what it shows.
    pub ssa_dump_lines: alloc::vec::Vec<crate::badc_codegen::ir::InstSrc>,
    /// Each instruction's text, under [`NativeOptions::listing`].
    #[cfg(feature = "listing")]
    pub listing: Option<listing::Listing>,
    /// Post-prologue native byte offset of each function, keyed by
    /// `ent_pc`. The SSA emit records `code.len()` right after the
    /// prologue; the DWARF CFI pass turns the value into the FDE's
    /// `DW_CFA_advance_loc` so the post-prologue CFA / saved-reg
    /// rule installs at the right PC. Keyed by the function's own
    /// `ent_pc` (unique per function) rather than a derived PC slot
    /// in `pc_to_native`, which a neighboring function's PC can
    /// alias when both are small.
    pub func_prologue_native: alloc::collections::BTreeMap<usize, usize>,
    /// Frame slots mem2reg promoted to registers, keyed by the
    /// function's `ent_pc`. The debug-info emitter drops the frame
    /// location for a local on one of these slots, since the slot no
    /// longer holds the value (a stale `DW_OP_fbreg` would make the
    /// debugger read uninitialised frame memory).
    pub promoted_local_slots: alloc::collections::BTreeMap<usize, alloc::vec::Vec<i64>>,
    /// Named sections accumulated from inline-asm `.pushsection` data
    /// directives. The relocatable ELF writer appends one section per
    /// entry; the executable writers do not map them (TODO: alloc
    /// sections in direct executables).
    pub asm_sections: Vec<crate::badc_codegen::asm::AsmSection>,
    /// Bytes the frame reserves between the frame base and the locals, by
    /// `ent_pc`: the stack-protector region and the Win64 x86_64 save block.
    /// Every local slot sits that much lower, so the debug-info emitter
    /// subtracts it from the slot's frame offset. Absent where it is 0.
    pub local_shift_bytes: alloc::collections::BTreeMap<usize, u32>,
    /// Frame-base-relative byte offset of each parameter's memory home,
    /// by `ent_pc`, indexed by parameter number, `None` for one the frame
    /// keeps no home for; the debug-info emitter places
    /// `DW_TAG_formal_parameter` locations with it. Absent for a function
    /// with no parameters and on the multi-TU link path.
    pub param_frame_offsets: alloc::collections::BTreeMap<usize, alloc::vec::Vec<Option<i64>>>,
    /// Where each over-aligned region member's storage is, by `ent_pc` and
    /// member slot: its frame-base-relative byte offset in a static region,
    /// or `None` past a realignment, which leaves it no frame-base offset.
    pub region_frame_offsets:
        alloc::collections::BTreeMap<usize, alloc::collections::BTreeMap<i64, Option<i64>>>,
    /// Where slot coalescing moved each function's original frame slots,
    /// by `ent_pc`. The pass compacts the frame regardless of debug info;
    /// the debug-info emitter consults this so a surviving local's
    /// `DW_OP_fbreg` location uses its post-coalesce offset, and a local on
    /// shared storage takes an empty location.
    pub coalesced_slot_remap: ssa::slot_coalesce::CoalesceDwarf,
    /// Per-function x86_64 unwind descriptors, in emission order. The
    /// PE writer turns each into a `RUNTIME_FUNCTION` + `UNWIND_INFO`
    /// pair so `RtlVirtualUnwind` can recover the caller's RIP/RSP/RBP
    /// at any body fault, and the DWARF `.debug_frame` builder installs
    /// its CFA rules at the recorded boundaries. Populated by the x86_64
    /// lowering (from the prologue layout it just emitted) and by the
    /// multi-TU linker (from the merged prologue bytes). Empty for
    /// non-x86_64 builds and for hand-built test `Build`s; the PE writer
    /// then falls back to the coarse whole-`.text` entry and the DWARF
    /// builder to the post-prologue rule.
    pub fn_unwind: Vec<FnUnwind>,
    /// The arm64 functions whose frames the linker decoded.
    pub a64_unwind: Vec<A64Unwind>,
    /// Functions the inputs' own unwind tables describe.
    pub pe_unwind: Vec<PeUnwindRange>,
    /// What a `--guard-cf` link collected for the image's guard table.
    pub guard_cf: Option<GuardCfLink>,
    /// Inline-asm main-stream references to labels defined in the template's
    /// pushed sections. The relocatable ELF writer emits one PC-relative
    /// reloc per entry against the target section's symbol.
    pub asm_section_text_refs: Vec<AsmSectionTextRef>,
    /// Inline-asm instructions taking a template-local label's address as an
    /// absolute immediate (`pushq $1f`). The relocatable ELF writer emits one
    /// `R_X86_64_32S` per entry against the `.text` symbol.
    pub asm_text_abs_refs: Vec<AsmTextAbsRef>,
    /// Absolute address fields of the x86-64 code; see [`AbsAddrRef`].
    pub abs_addr_refs: Vec<AbsAddrRef>,
    /// Named labels an inline-asm template defines in the main code stream.
    /// Each is a definition the unit owns, so the writers emit a local
    /// `.text` symbol and bind a C reference to the same name against it.
    pub asm_text_labels: Vec<AsmTextLabel>,
    /// Function-body inline-asm symbol-operand sites (aarch64). The
    /// relocatable writer emits one `R_AARCH64_*` row per entry; the
    /// single-image and JIT paths patch each site in place.
    pub asm_sym_fixups: Vec<AsmSymFixup>,
    /// Symbol directives inline-asm templates carried outside any section
    /// (`.globl` / `.local` / `.weak` / `.type` / `.size`). They scope to
    /// the unit; the writers apply each to the definition the unit
    /// holds, or emit an undefined symbol when it holds none.
    pub asm_sym_decls: Vec<crate::badc_codegen::asm::AsmSymDecl>,
    /// `(offset, len)` of every run of data placed in `text`, ascending: an
    /// aarch64 jump table, a function-body inline-asm data directive. The
    /// rest of the stream is instructions, so the AArch64 mapping symbols
    /// follow from this.
    pub text_data_ranges: Vec<(usize, usize)>,
    /// Lookups of [`Self::fn_unwind`], [`Self::a64_unwind`] and
    /// [`Self::early_returns`] by function.
    pub lookups: Lookups,
}

/// `list` by the text offset each record's function begins at. The first
/// record of an offset stands, as a search in list order finds it.
pub fn by_begin<T>(list: &[T], begin: impl Fn(&T) -> u32) -> crate::hash::HashMap<u32, &T> {
    let mut index = crate::hash::HashMap::with_capacity_and_hasher(list.len(), Default::default());
    for record in list {
        index.entry(begin(record)).or_insert(record);
    }
    index
}

/// A [`by_begin`] index of one of a [`Build`]'s lists, as positions, built
/// by the first lookup: the list is complete by then.
#[derive(Debug, Default)]
pub(crate) struct ByBegin(core::cell::OnceCell<(usize, crate::hash::HashMap<u32, u32>)>);

impl ByBegin {
    fn find<'a, T>(&self, list: &'a [T], at: usize, begin: impl Fn(&T) -> u32) -> Option<&'a T> {
        let (len, index) = self.0.get_or_init(|| {
            let mut index =
                crate::hash::HashMap::with_capacity_and_hasher(list.len(), Default::default());
            for (i, record) in list.iter().enumerate() {
                index.entry(begin(record)).or_insert(i as u32);
            }
            (list.len(), index)
        });
        assert_eq!(
            *len,
            list.len(),
            "a record list changed after its first lookup"
        );
        let at = u32::try_from(at).ok()?;
        index.get(&at).map(|&i| &list[i as usize])
    }
}

#[derive(Debug, Default)]
pub struct Lookups {
    fn_unwind: ByBegin,
    a64_unwind: ByBegin,
    early_returns: ByBegin,
}

impl Build {
    /// The x86-64 unwind record of the function that begins at text offset
    /// `at`.
    pub fn fn_unwind_at(&self, at: usize) -> Option<&FnUnwind> {
        (self.lookups.fn_unwind).find(&self.fn_unwind, at, |u| u.begin)
    }

    /// The arm64 unwind record of the function that begins at `at`.
    pub fn a64_unwind_at(&self, at: usize) -> Option<&A64Unwind> {
        (self.lookups.a64_unwind).find(&self.a64_unwind, at, |u| u.begin)
    }

    /// The early return of the function that begins at `at`.
    pub fn early_return_at(&self, at: usize) -> Option<&EarlyReturn> {
        (self.lookups.early_returns).find(&self.early_returns, at, |e| e.begin)
    }

    /// The size of the thread-local block: the template and the
    /// zero-filled storage past it.
    pub fn tls_len(&self) -> usize {
        self.tls_data.len() + self.tls_zero_fill_len
    }

    /// Byte offset just past function `i`'s last instruction. Read from
    /// [`Self::func_ends`] when the producer recorded one; otherwise the
    /// next function's entry offset stands in, which is the same number
    /// when nothing pads between them.
    pub fn func_code_end(&self, i: usize) -> usize {
        if let Some(&end) = self.func_ends.get(i) {
            return end;
        }
        self.func_ent_pcs
            .get(i + 1)
            .and_then(|&next| self.pc_to_native.get(next).copied())
            .unwrap_or(self.text.len())
    }

    /// The `text` offset of the code at `ent_pc`; `None` where none starts,
    /// including the final entry, which is the code length.
    pub fn native_entry(&self, ent_pc: usize) -> Option<usize> {
        let last = self.pc_to_native.len().checked_sub(1)?;
        (ent_pc < last)
            .then(|| self.pc_to_native[ent_pc])
            .filter(|&o| o != usize::MAX)
    }
}

/// A named label an inline-asm template defines in the emitted code stream
/// (`asm volatile ("some_label:\n\t...")`). Such a label is a
/// definition of the unit, so a reference from C binds to it instead of
/// leaving an undefined symbol.
#[derive(Debug, Clone)]
pub struct AsmTextLabel {
    pub name: alloc::string::String,
    /// Byte offset of the definition within `Build::text`.
    pub text_offset: usize,
}

/// Fill `code` with `nop` until `lead` more bytes end at a multiple of
/// `align`, for the gap ahead of a function entry under
/// [`NativeOptions::min_function_alignment`], `lead` the bytes the entry
/// is preceded by. `align` is a power of two and `nop.len()` divides it and
/// `lead`, so the fill is whole instructions: the gap is unreachable (the
/// preceding function returns) but decodes, which unwind-metadata
/// generators reading `.text` as an instruction stream require.
pub(crate) fn pad_to_alignment(
    code: &mut ssa::code_buf::CodeBuf,
    align: usize,
    lead: usize,
    nop: &[u8],
) {
    while !(code.len() + lead).is_multiple_of(align) {
        let at = code.len();
        code.extend_from_slice(nop);
        code.describe(at, || String::from("nop"));
    }
}

/// Widest transfer unit a byte-moving lowering may use over storage of
/// alignment `align`, capped at `max` bytes. Without `strict_align` the
/// full `max` applies: the targets fix unaligned accesses up in
/// hardware. With it, the unit is the largest power of two that both
/// divides `align` and does not exceed `max`, so every access the
/// sequence emits is naturally aligned.
pub(crate) fn access_chunk(align: u32, strict_align: bool, max: u32) -> u32 {
    debug_assert!(max.is_power_of_two());
    if !strict_align {
        return max;
    }
    pow2_align(align).min(max)
}

/// Largest power of two dividing `align` -- the only alignment a
/// non-power-of-two one guarantees (address 12 is 4-aligned, not
/// 8-aligned). Zero means nothing is guaranteed beyond a byte.
fn pow2_align(align: u32) -> u32 {
    if align == 0 {
        1
    } else {
        1u32 << align.trailing_zeros().min(31)
    }
}

/// Alignment storage that is `base`-aligned guarantees at byte offset
/// `off`: the largest power of two dividing both.
pub fn offset_align(base: u32, off: i64) -> u32 {
    let base = pow2_align(base);
    if off == 0 {
        return base;
    }
    base.min(1u32 << off.unsigned_abs().trailing_zeros().min(31))
}

/// Widest access a `width`-byte transfer at byte offset `off` into
/// storage of alignment `align` may use. Equals `width` whenever the
/// address already satisfies it, so a caller can test for narrowing
/// with `access_unit(..) < width`.
pub(crate) fn access_unit(off: u32, width: u32, align: u32, strict_align: bool) -> u32 {
    access_chunk(offset_align(align, off as i64), strict_align, width)
}

/// Offset and width of each naturally aligned access a `width`-byte
/// transfer at `off` decomposes into over storage of alignment `align`:
/// the widest power of two the bytes left hold and, under `strict_align`,
/// the alignment proven at its offset allows. A power-of-two transfer the
/// address satisfies is the single `(off, width)` access, so the unbounded
/// lowering is unchanged; any other width ends in narrower accesses rather
/// than reading past its last byte. Pieces run from least to most
/// significant byte.
pub(crate) fn access_pieces(
    off: u32,
    width: u32,
    align: u32,
    strict_align: bool,
) -> impl Iterator<Item = (u32, u32)> + Clone {
    let end = off + width;
    let mut at = off;
    core::iter::from_fn(move || {
        (at < end).then(|| {
            let fits = 1u32 << (31 - (end - at).leading_zeros());
            let w = access_chunk(offset_align(align, at as i64), strict_align, fits);
            at += w;
            (at - w, w)
        })
    })
}

/// Lower the program for `target`, returning the per-arch `Build`
/// without writing to any container. The emit driver goes through
/// [`lower_for_with_prebuilt`], picking its own [`LowerMode`]; this is
/// the writer tests' entry, which inspects the lowered bytes directly.
#[cfg(test)]
pub(crate) fn lower_for(
    program: &Program,
    target: Target,
    options: NativeOptions,
) -> Result<Build, C5Error> {
    lower_for_with_prebuilt(
        crate::badc_backend::vm::run_ctfe_call,
        program,
        target,
        options,
        None,
        LowerMode::Full,
    )
}

/// Lower `program` with the backend of `target`'s architecture, in a
/// build that carries what `options` asks for.
pub fn lower_arch(
    evaluate: crate::badc_codegen::passes::ipsccp::CtfeEvaluator,
    program: &Program,
    target: Target,
    options: NativeOptions,
    imports: &ResolvedImports,
    prebuilt: Option<ssa::shadow::PrebuiltSsa>,
    mode: LowerMode,
) -> Result<Build, C5Error> {
    if options.optimize && !options.optimizes() {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "this build of badc has no optimizer (the `optimizer` feature)",
        ));
    }
    if options.debug_info && !cfg!(feature = "debuginfo") {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "this build of badc writes no debug information (the `debuginfo` feature)",
        ));
    }
    if options.listing && !cfg!(feature = "listing") {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "this build of badc writes no assembly listing (the `listing` feature)",
        ));
    }
    match target {
        #[cfg(badc_aarch64)]
        Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_) => {
            aarch64::lower(evaluate, program, target, options, imports, prebuilt, mode)
        }
        #[cfg(badc_x86_64)]
        Target::ElfX64(_) | Target::PeX64(_) => {
            x86_64::lower(evaluate, program, target, options, imports, prebuilt, mode)
        }
        #[allow(unreachable_patterns)]
        _ => Err(C5Error::hard(
            Code::UNSUPPORTED,
            alloc::format!(
                "this build of badc has no {} backend (the `target-{}` feature)",
                target.id_str(),
                if target.is_aarch64() {
                    "aarch64"
                } else if target.is_x86_64() {
                    "x86_64"
                } else {
                    "wasm"
                }
            ),
        )),
    }
}

/// How far a lowering runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LowerMode {
    /// Run to completion and return the emitted image.
    Full,
    /// Stop at the post-inline data-liveness report. The caller compacts
    /// `.data` to the reported set and lowers the reported bodies against
    /// the new layout, discarding everything a backend run would have
    /// produced for the old one, so the probe does not produce it. The
    /// report is always `Some` in this mode: even a fully live program
    /// needs the repack, and the all-live set says so. Only a caller
    /// that can act on the report may ask for this mode; a stopped probe
    /// returns no image.
    DataLivenessProbe,
}

/// Write out a build's buffered `--dump-ssa` text, once the build is known
/// to be the one the caller keeps: the recompaction retry discards its
/// first build, whose dump describes a layout the object never gets.
#[cfg(feature = "std")]
pub fn emit_ssa_dump(build: &mut Build) {
    if !build.ssa_dump.is_empty() {
        eprint!("{}", core::mem::take(&mut build.ssa_dump));
    }
}

#[cfg(not(feature = "std"))]
pub fn emit_ssa_dump(build: &mut Build) {
    build.ssa_dump.clear();
}

/// Write out `--dump-ssa` text a caller kept until its build was final.
pub fn print_ssa_dump(dump: &str) {
    #[cfg(feature = "std")]
    eprint!("{dump}");
    #[cfg(not(feature = "std"))]
    let _ = dump;
}

/// `lower_for` with the SSA bodies supplied instead of walked. Used by
/// the compaction retry, whose bodies are the post-inline ones the
/// dropped-data report was derived from; the ASTs still describe the
/// pre-inline program and cannot be re-walked against the new `.data`.
pub fn lower_for_with_prebuilt(
    evaluate: crate::badc_codegen::passes::ipsccp::CtfeEvaluator,
    program: &Program,
    target: Target,
    options: NativeOptions,
    prebuilt: Option<ssa::shadow::PrebuiltSsa>,
    mode: LowerMode,
) -> Result<Build, C5Error> {
    // Prebuilt bodies replace the AST walk, so they -- not the ASTs --
    // decide which imports the object references.
    let mut imports = match &prebuilt {
        Some(p) => ResolvedImports::resolve_with(program, &p.funcs)?,
        None => ResolvedImports::resolve(program)?,
    };
    if options.hardening.zero_call_used_gprs
        && !matches!(target, Target::ElfAarch64(_) | Target::ElfX64(_))
    {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "clearing call-used registers requires Linux x86-64 or AArch64",
        ));
    }
    if options.hardening.shadow_call_stack
        && (!matches!(target, Target::ElfAarch64(_))
            || options.output_kind != OutputKind::Relocatable)
    {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "shadow call stack requires a Linux AArch64 object and a runtime reserving x18",
        ));
    }
    // A canary's failure branch names `__stack_chk_fail`, which only the
    // relocatable writer records a relocation for. Every path the driver
    // takes compiles to relocatable objects and links them; the single-TU
    // image writers and the JIT have no relocation to resolve, so refuse
    // rather than emit a call with a zero displacement.
    if options.stack_protect.mode != StackProtector::Off
        && options.output_kind != OutputKind::Relocatable
    {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            alloc::format!(
                "`-fstack-protector*` needs relocatable output: the canary's              failure branch names `{STACK_CHK_FAIL_SYMBOL}`, which only a              relocatable object can relocate"
            ),
        ));
    }
    // The profiling call names `__fentry__` / `mcount` the same way.
    // TODO: the aarch64 `_mcount` form (`mov x0, x30; bl _mcount` after the
    // prologue) needs the argument registers kept across the call.
    if options.profiling.enabled {
        if options.output_kind != OutputKind::Relocatable {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                alloc::string::String::from(
                    "`-pg` needs relocatable output: the profiling call names \
                 `__fentry__` / `mcount`, which only a relocatable object can relocate",
                ),
            ));
        }
        if target.is_aarch64() {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                alloc::string::String::from(
                    "`-pg` is not implemented for aarch64; \
                 `-fpatchable-function-entry=` is",
                ),
            ));
        }
    }
    // The patchable-entry records are ELF sections. TODO: the PE and
    // Mach-O forms.
    if target.binary_format() != BinaryFormat::Elf
        && (options.patchable_function_entry.nops > 0
            || program
                .symbols
                .iter()
                .any(|s| s.defined_here && s.patchable_function_entry.is_some_and(|(n, _)| n > 0)))
    {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            alloc::format!(
                "patchable function entries are not implemented for {}",
                target.binary_format().name()
            ),
        ));
    }
    let is_shared = options.output_kind == OutputKind::SharedLibrary;
    // C99 5.1.2.2.3: returning from `main` calls `exit`, which flushes
    // the streams (7.20.4.3p4). The ELF `_start` stub calls libc's `exit`
    // when an `exit` binding is in scope or the image binds the C library
    // already; an image with neither ends in `sys_exit_group` and has no
    // libc dependency.
    let exit_binding_in_scope = program
        .dylibs
        .iter()
        .flat_map(|d| d.bindings.iter())
        .any(|b| b.local_name == "exit");
    if !is_shared && matches!(target, Target::ElfAarch64(_) | Target::ElfX64(_)) {
        if exit_binding_in_scope {
            imports.force_include_by_name("exit", program)?;
        } else if options.output_kind == OutputKind::Executable {
            imports.include_libc_exit(program);
        }
    }
    // macOS arm64 `_Thread_local`: each TLV descriptor's getter slot
    // is bound to libSystem's `__tlv_bootstrap` by dylib ordinal, so
    // the dylib list must carry libSystem even when the program calls
    // no libc function. A dylib entry needs no symbol binding in
    // scope, so this holds for sources that include no header at all;
    // relocatable objects record the list for the linker.
    if matches!(target, Target::MacOSAarch64) && program.tls_len() > 0 {
        imports.ensure_dylib("libSystem", program, target);
    }
    let mut build = lower_arch(
        evaluate,
        program,
        target,
        options.clone(),
        &imports,
        prebuilt,
        mode,
    )?;
    if build.stopped_at_data_liveness {
        return Ok(build);
    }
    build.imports = imports;
    if !build.seh_rows.is_empty() {
        build.imports.import_language_handler(target);
    }
    build.abi = target.abi();
    // The emitters build their per-function `Abi` from the same pair,
    // so the recorded one has to carry the mitigations too: the object
    // writer reads it to decide what the image may claim.
    build.abi.hardening = options.hardening;
    build.abi.stack_protect = options.stack_protect;
    build.data_relocs = program.data_relocs.clone();
    build.extern_data_relocs = program.extern_data_relocs.clone();
    (build.code_relocs, build.data_import_binds) =
        split_import_slots(program, &build.imports, &program.code_relocs)?;
    build.tls_data_relocs = program.tls_data_relocs.clone();
    build.tls_extern_data_relocs = program.tls_extern_data_relocs.clone();
    (build.tls_code_relocs, build.tls_data_import_binds) =
        split_import_slots(program, &build.imports, &program.tls_code_relocs)?;
    if options.output_kind != OutputKind::Relocatable {
        bind_code_reloc_aliases(program, &mut build.code_relocs);
        bind_code_reloc_aliases(program, &mut build.tls_code_relocs);
    }
    build.exports = program.exports.clone();
    build.output_kind = options.output_kind;
    build.dllmain_pc = program.dllmain_pc;
    build.debug_info = cfg!(feature = "debuginfo") && options.debug_info;
    build.unwind_tables = options.unwind_tables;
    Ok(build)
}

/// Assemble a file-scope inline-asm named section's instructions to bytes for
/// `target`, replacing each `Code` item with `CodeBytes`. The compile-time
/// validation and the object emission both run this so an instruction is
/// diagnosed and encoded the same way; the warnings are the validation's to
/// report.
pub(crate) fn encode_file_asm_section_code(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    target: Target,
    class: ElfClass,
) -> Result<Vec<crate::badc_codegen::asm::AsmError>, crate::badc_codegen::asm::AsmErrors> {
    match target {
        Target::ElfX64(_) | Target::PeX64(_) => {
            x86_64::emit::encode_x86_file_asm_section_code(blocks, class)
        }
        Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_) => {
            aarch64::emit::encode_a64_file_asm_section_code(blocks, target.binary_format())
                .map(|()| Vec::new())
        }
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            Err(crate::badc_codegen::asm::AsmErrors::at(
                0,
                alloc::string::String::from("file-scope assembly is not supported for WebAssembly"),
            ))
        }
    }
}

/// Decides which direct-branch fixups must become by-name call
/// relocations because the callee is resolved at link time rather than
/// at emit time. Three reasons:
///
/// * The call site and the callee live in different object sections
///   (`__attribute__((section("name")))`). Sections are placed
///   independently at link time, so a relocatable object cannot bake a
///   relative displacement across them.
/// * The callee is `__attribute__((weak))`. A strong definition in a
///   sibling unit overrides it (ELF STB_WEAK), so the call must name
///   the symbol and let the linker pick the winner.
/// * The callee is interposable under [`Program::interposable_refs`]:
///   whether another component preempts it is the link's to decide.
///
/// Empty (never matches) for non-relocatable output, which has no link
/// step to defer to.
pub(crate) struct RelocCalleeCtx {
    /// (native start offset, per-func section id), ascending by start.
    starts: alloc::vec::Vec<(usize, u32)>,
    /// Function `ent_pc` -> (section id, name index).
    by_pc: alloc::collections::BTreeMap<usize, (u32, usize)>,
    /// Function names, indexed by the map above.
    names: alloc::vec::Vec<String>,
    /// `ent_pc` of every function defined here with weak linkage.
    weak: alloc::collections::BTreeSet<usize>,
    /// `ent_pc` of every interposable function defined here, under
    /// [`Program::interposable_refs`]: the link decides whether another
    /// component preempts it.
    interposable: alloc::collections::BTreeSet<usize>,
}

impl RelocCalleeCtx {
    /// The callee's name when the branch at `site_off` targeting
    /// function `target_pc` must go through a relocation; `None` when
    /// the branch resolves in place.
    pub(crate) fn reloc_callee(&self, site_off: usize, target_pc: usize) -> Option<&str> {
        let &(callee_sec, name_idx) = self.by_pc.get(&target_pc)?;
        if !self.weak.contains(&target_pc) && !self.interposable.contains(&target_pc) {
            let i = self.starts.partition_point(|&(s, _)| s <= site_off);
            let site_sec = if i == 0 { 0 } else { self.starts[i - 1].1 };
            if site_sec == callee_sec {
                return None;
            }
        }
        Some(self.names[name_idx].as_str())
    }

    /// The weak definition at `target_pc`, which a reference names as a call does.
    pub(crate) fn weak_target(&self, target_pc: usize) -> Option<&str> {
        let &(_, name_idx) = self.by_pc.get(&target_pc)?;
        self.weak
            .contains(&target_pc)
            .then(|| self.names[name_idx].as_str())
    }

    /// The interposable definition at `target_pc`, whose address a reference
    /// takes as it takes an undefined function's.
    pub(crate) fn interposable_target(&self, target_pc: usize) -> Option<&str> {
        let &(_, name_idx) = self.by_pc.get(&target_pc)?;
        self.interposable
            .contains(&target_pc)
            .then(|| self.names[name_idx].as_str())
    }

    /// Whether the site lies in a named code section, not in `.text`.
    pub(crate) fn in_named_section(&self, site_off: usize) -> bool {
        let i = self.starts.partition_point(|&(start, _)| start <= site_off);
        i > 0 && self.starts[i - 1].1 != 0
    }
}

/// What [`reloc_callee_ctx`] reads of a function once its body is emitted
/// and dropped.
pub(crate) struct EmittedFunction {
    pub(crate) name: String,
    pub(crate) section: Option<String>,
    pub(crate) ent_pc: usize,
}

/// Build the [`RelocCalleeCtx`] for the just-emitted function layout.
/// `funcs` is the emission order; `pc_to_native` maps each `ent_pc` to
/// its native start offset.
pub(crate) fn reloc_callee_ctx(
    program: &Program,
    funcs: &[EmittedFunction],
    pc_to_native: &[usize],
    output_kind: OutputKind,
) -> RelocCalleeCtx {
    use crate::badc_codegen::symbol::SymbolClass;
    let empty = RelocCalleeCtx {
        starts: alloc::vec::Vec::new(),
        by_pc: alloc::collections::BTreeMap::new(),
        names: alloc::vec::Vec::new(),
        weak: alloc::collections::BTreeSet::new(),
        interposable: alloc::collections::BTreeSet::new(),
    };
    if output_kind != OutputKind::Relocatable {
        return empty;
    }
    let defined_funcs = || {
        program
            .symbols
            .iter()
            .filter(|s| s.class == SymbolClass::Fun as i64 && s.defined_here)
    };
    let section_of: alloc::collections::BTreeMap<&str, &str> = defined_funcs()
        .filter(|s| s.section_name.is_some())
        .map(|s| (s.def_link_name(), s.section_name.as_deref().unwrap_or("")))
        .collect();
    let weak_names: alloc::collections::BTreeSet<&str> = defined_funcs()
        .filter(|s| s.is_weak)
        .map(|s| s.def_link_name())
        .collect();
    let interposable_names: alloc::collections::BTreeSet<&str> = defined_funcs()
        .filter(|s| program.interposable_refs && s.is_interposable_definition())
        .map(|s| s.def_link_name())
        .collect();
    if section_of.is_empty() && weak_names.is_empty() && interposable_names.is_empty() {
        return empty;
    }
    // Intern the section names; id 0 is the default section.
    let mut sec_ids: alloc::collections::BTreeMap<&str, u32> = alloc::collections::BTreeMap::new();
    let mut ctx = empty;
    for f in funcs {
        // A funclet, which no symbol names, carries its function's section.
        let sec = match section_of
            .get(f.name.as_str())
            .copied()
            .or(f.section.as_deref())
        {
            Some(name) => {
                let next = sec_ids.len() as u32 + 1;
                *sec_ids.entry(name).or_insert(next)
            }
            None => 0,
        };
        let Some(&start) = pc_to_native.get(f.ent_pc) else {
            continue;
        };
        let name_idx = ctx.names.len();
        if weak_names.contains(f.name.as_str()) {
            ctx.weak.insert(f.ent_pc);
        }
        if interposable_names.contains(f.name.as_str()) {
            ctx.interposable.insert(f.ent_pc);
        }
        ctx.names.push(f.name.clone());
        ctx.by_pc.insert(f.ent_pc, (sec, name_idx));
        ctx.starts.push((start, sec));
    }
    ctx.starts.sort_unstable();
    ctx
}

/// `relocs` without the slots naming a C-library function the loader
/// binds, and those slots' import bindings, so every slot naming one holds
/// the import's own address (C99 6.5.9p6).
pub fn split_import_slots(
    program: &Program,
    imports: &ResolvedImports,
    relocs: &[crate::badc_codegen::program::CodeReloc],
) -> Result<
    (
        Vec<crate::badc_codegen::program::CodeReloc>,
        Vec<DataImportBind>,
    ),
    C5Error,
> {
    let mut kept = Vec::with_capacity(relocs.len());
    let mut binds = Vec::new();
    for r in relocs {
        let Some(binding) = program.bound_trampoline(r.target_ent_pc) else {
            kept.push(*r);
            continue;
        };
        let import = (imports.imports.iter())
            .position(|i| i.binding_idx == binding)
            .ok_or_else(|| {
                C5Error::internal(alloc::format!(
                    "a data slot names libc binding {binding}, which no import resolves"
                ))
            })?;
        binds.push(DataImportBind {
            data_offset: r.data_offset,
            import,
            addend: r.addend,
        });
    }
    Ok((kept, binds))
}

/// Bind data-slot function addresses carrying an import placeholder a
/// function alias of this unit resolves; see
/// [`ssa::shadow::alias_import_bindings`]. Final-image outputs only --
/// a relocatable object emits the by-name relocation instead.
pub fn bind_code_reloc_aliases(
    program: &Program,
    code_relocs: &mut [crate::badc_codegen::program::CodeReloc],
) {
    let map = ssa::shadow::alias_import_bindings(program);
    if map.is_empty() {
        return;
    }
    for r in code_relocs {
        if let Some(&t) = map.get(&(r.target_ent_pc as usize)) {
            r.target_ent_pc = t as u64;
        }
    }
}

/// Bind each final-image slot naming what the unit's C does not define as a
/// link does (C99 6.7.8p4): to the definition `defs` holds, else to what
/// `import` binds; an undefined weak name holds 0 plus the offset under
/// `weak_is_zero`, and is undefined otherwise (ld64).
pub fn bind_named_slots(
    program: &Program,
    build: &mut Build,
    defs: &UnitDefs,
    weak_is_zero: bool,
    import: &mut dyn FnMut(&mut Build, &program::ExternDataReloc) -> Result<bool, C5Error>,
) -> Result<(), C5Error> {
    use crate::badc_codegen::symbol::SymbolClass;
    let weak = |name: &str, function: bool| {
        (program.symbols.iter()).any(|s| {
            s.is_weak
                && s.link_name() == name
                && if function {
                    s.is_fun_entity()
                } else {
                    s.class == SymbolClass::Glo as i64
                }
        })
    };
    let undefined = |name: &str| {
        C5Error::hard(
            Code::UNDEFINED_SYMBOL,
            format!("undefined reference to `{name}`"),
        )
    };
    for r in core::mem::take(&mut build.extern_data_relocs) {
        let at = r.data_offset as usize;
        match defs.get(r.symbol_name.as_str()) {
            Some(&UnitDef::Data(off)) => build.data_relocs.push(program::DataReloc {
                data_offset: r.data_offset,
                target_offset: off.wrapping_add_signed(r.addend),
                target_anchor: off,
                target_sym: None,
            }),
            Some(&UnitDef::Text(off)) => build.label_relocs.push(LabelReloc {
                data_offset: r.data_offset,
                text_offset: (off as u64).wrapping_add_signed(r.addend),
            }),
            None if import(build, &r)? => {}
            None if weak_is_zero && weak(&r.symbol_name, false) => {
                let slot = build.data.get_mut(at..at + 8).ok_or_else(|| {
                    C5Error::internal(format!("extern data slot {at:#x} past its image"))
                })?;
                slot.copy_from_slice(&r.addend.to_le_bytes());
            }
            None => return Err(undefined(&r.symbol_name)),
        }
    }
    let names: alloc::collections::BTreeMap<u64, &str> = (program.extern_function_imports.iter())
        .map(|(pc, name)| (*pc as u64, name.as_str()))
        .collect();
    if names.is_empty() {
        return Ok(());
    }
    let label_of = |name: &str| match defs.get(name) {
        Some(&UnitDef::Text(off)) => Some(off as u64),
        _ => None,
    };
    for tls in [false, true] {
        let relocs = if tls {
            core::mem::take(&mut build.tls_code_relocs)
        } else {
            core::mem::take(&mut build.code_relocs)
        };
        let mut kept = Vec::with_capacity(relocs.len());
        for r in relocs {
            let Some(&name) = names.get(&r.target_ent_pc) else {
                kept.push(r);
                continue;
            };
            let at = r.data_offset as usize;
            let slot = || program::ExternDataReloc {
                data_offset: r.data_offset,
                symbol_name: name.into(),
                addend: r.addend,
            };
            match label_of(name) {
                Some(off) if !tls => build.label_relocs.push(LabelReloc {
                    data_offset: r.data_offset,
                    text_offset: off.wrapping_add_signed(r.addend),
                }),
                None if !tls && import(build, &slot())? => {}
                Some(_) => {
                    return Err(C5Error::hard(
                        Code::UNSUPPORTED,
                        format!(
                            "a `_Thread_local` initializer naming the assembler label `{name}` \
                             cannot be resolved in a single-file image; compile with `-c` and link"
                        ),
                    ));
                }
                None if weak_is_zero && weak(name, true) => {
                    let image = if tls {
                        &mut build.tls_data
                    } else {
                        &mut build.data
                    };
                    let slot = image.get_mut(at..at + 8).ok_or_else(|| {
                        C5Error::internal(format!("code reloc slot {at:#x} past its image"))
                    })?;
                    slot.copy_from_slice(&r.addend.to_le_bytes());
                }
                None => return Err(undefined(name)),
            }
        }
        if tls {
            build.tls_code_relocs = kept;
        } else {
            build.code_relocs = kept;
        }
    }
    Ok(())
}

#[cfg(test)]
mod access_bound_tests {
    use crate::badc_codegen::{access_pieces, access_unit, offset_align};

    #[test]
    fn pieces_cover_the_transfer_at_the_proven_alignment() {
        let pieces = |off, width, align| -> alloc::vec::Vec<(u32, u32)> {
            access_pieces(off, width, align, true).collect()
        };
        assert_eq!(pieces(0, 8, 8), alloc::vec![(0, 8)]);
        assert_eq!(pieces(0, 8, 4), alloc::vec![(0, 4), (4, 4)]);
        assert_eq!(
            pieces(8, 8, 2),
            alloc::vec![(8, 2), (10, 2), (12, 2), (14, 2)]
        );
        assert_eq!(pieces(4, 4, 8), alloc::vec![(4, 4)]);
        // An 8-aligned base advanced by 4 guarantees only 4.
        assert_eq!(pieces(4, 8, 8).len(), 2);
        // A non-power-of-two alignment guarantees the power of two below.
        assert_eq!(access_unit(0, 8, 12, true), 4);
        // Without the flag the transfer stays whole whatever the offset.
        assert_eq!(
            access_pieces(1, 8, 1, false).collect::<alloc::vec::Vec<_>>(),
            alloc::vec![(1, 8)]
        );
        assert_eq!(offset_align(8, 0), 8);
        assert_eq!(offset_align(8, 12), 4);
        assert_eq!(offset_align(1, 8), 1);
        // A width no power of two ends in narrower accesses.
        let loose = |off, width| -> alloc::vec::Vec<(u32, u32)> {
            access_pieces(off, width, 8, false).collect()
        };
        assert_eq!(loose(0, 3), alloc::vec![(0, 2), (2, 1)]);
        assert_eq!(loose(8, 7), alloc::vec![(8, 4), (12, 2), (14, 1)]);
        assert_eq!(pieces(0, 6, 2), alloc::vec![(0, 2), (2, 2), (4, 2)]);
        assert_eq!(pieces(0, 6, 4), alloc::vec![(0, 4), (4, 2)]);
    }
}

#[cfg(test)]
mod abi_plan_tests {
    use crate::badc_codegen::abi_classify::{AggClass, RegClass};
    use crate::badc_codegen::ir::{ArgWidths, FpMask};
    use crate::badc_codegen::target::Target;
    use crate::badc_codegen::{
        ArgAgg, ArgPlacement, CallPlan, ClassReg, plan_call_args_aggs, plan_mirrored_call,
    };

    // A register-passed aggregate that spills must exhaust the correct
    // register file: nothing on System V (only the aggregate goes to
    // memory), the matching file on AAPCS64 (NGRN for a GP composite,
    // NSRN for an HFA). Earlier code unconditionally pinned the integer
    // file, stranding trailing scalars at the FFI boundary.
    #[test]
    fn sysv_spilled_aggregate_keeps_int_reg_for_trailing_scalar() {
        let abi = Target::LinuxX64.abi();
        let gp = ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Integer, RegClass::Integer]),
            size: 16,
            align: 8,
            arg_align: 8,
            named_slot: None,
        };
        // five int scalars, a 2-eightbyte GP aggregate that can't fit the
        // one remaining int reg, then one int scalar.
        let aggs = [None, None, None, None, None, Some(gp), None];
        let plan = plan_call_args_aggs(
            7,
            7,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[5],
            ArgPlacement::StructStack { .. }
        ));
        assert_eq!(
            plan.placements[6],
            ArgPlacement::IntReg(abi.int_arg_regs[5])
        );
    }

    #[test]
    fn aapcs64_spilled_hfa_exhausts_fp_not_int_file() {
        let abi = Target::LinuxAarch64.abi();
        let hfa = ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Sse; 4]),
            size: 16,
            align: 4,
            arg_align: 4,
            named_slot: None,
        };
        // five FP scalars, a 4-float HFA that can't fit the remaining FP
        // regs, then one int scalar that the integer file must still hold.
        let aggs = [None, None, None, None, None, Some(hfa), None];
        let plan = plan_call_args_aggs(
            7,
            7,
            &FpMask::from_bits(0b1_1111),
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[5],
            ArgPlacement::StructStack { .. }
        ));
        assert_eq!(
            plan.placements[6],
            ArgPlacement::IntReg(abi.int_arg_regs[0])
        );
    }

    /// AAPCS64 6.8.2 places a named SVE vector in z[NSRN], the count the
    /// floating-point arguments advance too, and a named predicate in
    /// p[NPRN] while p0-p3 last; any other passes as the address of the
    /// caller's copy, an integer argument, in x[NGRN] or on the stack.
    #[test]
    fn sve_arguments_take_z_and_p_registers_then_pass_by_reference() {
        let abi = Target::LinuxAarch64.abi();
        let (z, p) = (Some(ArgAgg::scalable(false)), Some(ArgAgg::scalable(true)));
        // double, z, p, int, double, z, p, p, p, p (fifth predicate by reference)
        let aggs = [
            None,
            z.clone(),
            p.clone(),
            None,
            None,
            z.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        ];
        let plan = plan_call_args_aggs(
            10,
            10,
            &FpMask::from_bits(0b1_0001),
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        use ArgPlacement::{FpReg, IntReg, PredReg};
        assert_eq!(
            plan.placements,
            [
                FpReg(0),
                FpReg(1),
                PredReg(0),
                IntReg(0),
                FpReg(2),
                FpReg(3),
                PredReg(1),
                PredReg(2),
                PredReg(3),
                IntReg(1)
            ]
        );
        // Nine vectors: the ninth by reference; past x7 its address is on
        // the stack; an unnamed vector goes by reference as well.
        let mut aggs = alloc::vec![z.clone(); 9];
        aggs.extend(alloc::vec![None; 7]);
        aggs.extend([z.clone(), z.clone()]);
        let plan = plan_call_args_aggs(
            18,
            17,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(plan.placements[7], FpReg(7));
        assert_eq!(plan.placements[8], IntReg(0));
        assert_eq!(plan.placements[15], IntReg(7));
        assert_eq!(plan.placements[16], ArgPlacement::Stack(0));
        assert_eq!(plan.placements[17], ArgPlacement::Stack(8));
    }

    fn int128() -> ArgAgg {
        ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Integer; 2]),
            size: 16,
            align: 16,
            arg_align: 16,
            named_slot: None,
        }
    }

    fn gprs(plan: &crate::badc_codegen::CallPlan, i: usize) -> alloc::vec::Vec<u8> {
        match plan.placements[i] {
            ArgPlacement::StructRegs { regs, n, .. } => {
                regs[..n as usize].iter().map(|r| r.reg).collect()
            }
            ref p => panic!("argument {i} is placed at {p:?}"),
        }
    }

    #[test]
    fn align16_argument_starts_at_an_even_gpr_but_on_apple() {
        let aggs = [None, Some(int128()), None];
        for (target, pair, next) in [
            (Target::LinuxAarch64, [2, 3], 4),
            (Target::WindowsAarch64, [2, 3], 4),
            (Target::MacOSAarch64, [1, 2], 3),
        ] {
            let plan = plan_call_args_aggs(
                3,
                3,
                &FpMask::EMPTY,
                target.abi(),
                &aggs,
                false,
                ArgWidths::default(),
            );
            assert_eq!(gprs(&plan, 1), pair, "{target:?}");
            assert_eq!(plan.placements[2], ArgPlacement::IntReg(next), "{target:?}");
        }
    }

    #[test]
    fn align16_argument_after_odd_register_counts_reaches_the_stack() {
        let abi = Target::LinuxAarch64.abi();
        let mut aggs = alloc::vec![None; 7];
        aggs[5] = Some(int128());
        let plan = plan_call_args_aggs(
            7,
            7,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(gprs(&plan, 5), [6, 7]);
        assert_eq!(plan.placements[6], ArgPlacement::Stack(0));
        let mut aggs = alloc::vec![None; 9];
        aggs[7] = Some(int128());
        let plan = plan_call_args_aggs(
            9,
            9,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[7],
            ArgPlacement::StructStack { off: 0, .. }
        ));
        assert_eq!(plan.placements[8], ArgPlacement::Stack(16));
        let mut aggs = alloc::vec![None; 11];
        aggs[9] = Some(int128());
        let plan = plan_call_args_aggs(
            11,
            11,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(plan.placements[8], ArgPlacement::Stack(0));
        assert!(matches!(
            plan.placements[9],
            ArgPlacement::StructStack { off: 16, .. }
        ));
        assert_eq!(plan.placements[10], ArgPlacement::Stack(32));
    }

    #[test]
    fn align16_variadic_argument_follows_each_convention() {
        let aggs = [None, Some(int128()), None];
        for target in [Target::LinuxAarch64, Target::WindowsAarch64] {
            let plan = plan_call_args_aggs(
                3,
                1,
                &FpMask::EMPTY,
                target.abi(),
                &aggs,
                false,
                ArgWidths::default(),
            );
            assert_eq!(gprs(&plan, 1), [2, 3], "{target:?}");
            assert_eq!(plan.placements[2], ArgPlacement::IntReg(4), "{target:?}");
        }
        let aggs = [None, None, Some(int128()), None];
        let plan = plan_call_args_aggs(
            4,
            1,
            &FpMask::EMPTY,
            Target::MacOSAarch64.abi(),
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert_eq!(plan.placements[1], ArgPlacement::Stack(0));
        assert!(matches!(
            plan.placements[2],
            ArgPlacement::StructStack { off: 16, .. }
        ));
        assert_eq!(plan.placements[3], ArgPlacement::Stack(32));
    }

    /// Apple arm64 places a named stack argument at its own size and
    /// alignment, `(a0..a7 as long, char, short, int, char, long)` at 0, 2,
    /// 4, 8 and 16, a variadic tail in 8-byte slots from the next multiple
    /// of 8, and a spilled float HFA at its own alignment; AAPCS64 gives
    /// each scalar 8 bytes.
    #[test]
    fn apple_arm64_packs_named_stack_arguments() {
        let mut widths = ArgWidths::default();
        for (i, w) in [(8, 1), (9, 2), (10, 4), (11, 1)] {
            widths.set(i, w);
        }
        let stack = |target: Target, fixed| {
            let plan =
                plan_call_args_aggs(13, fixed, &FpMask::EMPTY, target.abi(), &[], false, widths);
            let offs: alloc::vec::Vec<u32> = plan.placements[8..]
                .iter()
                .map(|p| match p {
                    ArgPlacement::Stack(off) => *off,
                    _ => u32::MAX,
                })
                .collect();
            (offs, plan.stack_widths.bytes(9))
        };
        assert_eq!(
            stack(Target::MacOSAarch64, 13),
            (alloc::vec![0, 2, 4, 8, 16], 2)
        );
        assert_eq!(
            stack(Target::LinuxAarch64, 13),
            (alloc::vec![0, 8, 16, 24, 32], 8)
        );
        assert_eq!(
            stack(Target::MacOSAarch64, 10),
            (alloc::vec![0, 2, 8, 16, 24], 2)
        );
        let hfa = ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Sse; 2]),
            size: 8,
            align: 4,
            arg_align: 4,
            named_slot: Some((4, 8)),
        };
        let mut fp = FpMask::EMPTY;
        for i in 0..11 {
            fp.set(i);
        }
        let mut aggs = alloc::vec![None; 11];
        aggs[9] = Some(hfa);
        let mut widths = ArgWidths::default();
        widths.set(8, 4);
        widths.set(10, 4);
        let abi = Target::MacOSAarch64.abi();
        let plan = plan_call_args_aggs(11, 11, &fp, abi, &aggs, false, widths);
        assert_eq!(plan.placements[8], ArgPlacement::Stack(0));
        assert!(matches!(
            plan.placements[9],
            ArgPlacement::StructStack {
                off: 4,
                size: 8,
                ..
            }
        ));
        assert_eq!(plan.placements[10], ArgPlacement::Stack(12));
    }

    #[test]
    fn windows_arm64_variadic_composite_splits_at_the_last_register() {
        let abi = Target::WindowsAarch64.abi();
        let mut aggs = alloc::vec![None; 9];
        aggs[7] = Some(ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Integer; 2]),
            size: 16,
            align: 8,
            arg_align: 8,
            named_slot: None,
        });
        let plan = plan_call_args_aggs(
            9,
            1,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        let split = ArgPlacement::StructSplit {
            reg: 7,
            off: 0,
            size: 16,
            align: 8,
        };
        assert_eq!(plan.placements[7], split);
        assert_eq!(plan.placements[8], ArgPlacement::Stack(8));
        aggs[7] = Some(int128());
        let plan = plan_call_args_aggs(
            9,
            1,
            &FpMask::EMPTY,
            abi,
            &aggs,
            false,
            ArgWidths::default(),
        );
        assert!(matches!(
            plan.placements[7],
            ArgPlacement::StructStack { off: 0, .. }
        ));
        assert_eq!(plan.placements[8], ArgPlacement::Stack(16));
    }

    #[test]
    fn aggregate_attribute_alignment_is_placed_per_platform() {
        use crate::badc_codegen::abi_classify::{FlatField, ScalarKind};
        let half = |offset| FlatField {
            offset,
            size: 8,
            kind: ScalarKind::Int,
            align: 8,
            no_class: false,
        };
        let desc = crate::badc_codegen::ir::AggDesc {
            size: 16,
            align: 16,
            member_align: 8,
            fields: alloc::vec![half(0), half(8)],
            homogeneous: None,
            kind: crate::badc_codegen::ir::AggKind::Composite,
        };
        for (target, pair, slot) in [
            (Target::LinuxAarch64, [1, 2], 8),
            (Target::MacOSAarch64, [1, 2], 16),
            (Target::WindowsAarch64, [2, 3], 16),
        ] {
            let abi = target.abi();
            let plan = plan_call_args_aggs(
                2,
                2,
                &FpMask::EMPTY,
                abi,
                &[None, Some(ArgAgg::new(&desc, abi))],
                false,
                ArgWidths::default(),
            );
            assert_eq!(gprs(&plan, 1), pair, "{target:?}");
            let mut aggs = alloc::vec![None; 11];
            aggs[9] = Some(ArgAgg::new(&desc, abi));
            let plan = plan_call_args_aggs(
                11,
                11,
                &FpMask::EMPTY,
                abi,
                &aggs,
                false,
                ArgWidths::default(),
            );
            assert_eq!(plan.placements[8], ArgPlacement::Stack(0), "{target:?}");
            assert!(
                matches!(plan.placements[9], ArgPlacement::StructStack { off, .. } if off == slot),
                "{target:?}: {:?}",
                plan.placements[9]
            );
        }
        assert_eq!(ArgAgg::new(&desc, Target::LinuxX64.abi()).arg_align, 16);
    }

    /// The offset of argument `i`, which goes on the stack.
    fn slot(plan: &CallPlan, i: usize) -> u32 {
        match plan.placements[i] {
            ArgPlacement::Stack(off) | ArgPlacement::StructStack { off, .. } => off,
            ref p => panic!("argument {i} is placed at {p:?}"),
        }
    }

    /// System V AMD64 3.2.3 places an argument in memory at a multiple of its
    /// own alignment, which rsp then has at the call. 3.5.7 sends an unnamed
    /// 32-byte vector there.
    #[test]
    fn a_system_v_stack_argument_takes_its_own_alignment() {
        let abi = Target::LinuxX64.abi();
        let plan = |fixed: usize, aggs: &[Option<ArgAgg>]| {
            let (n, widths) = (aggs.len(), ArgWidths::default());
            plan_call_args_aggs(n, fixed, &FpMask::EMPTY, abi, aggs, false, widths)
        };
        for align in [8, 16, 32, 64, 128] {
            let arg = ArgAgg {
                class: AggClass::ByStack,
                size: 2 * align,
                align,
                arg_align: align,
                named_slot: None,
            };
            let mut aggs = alloc::vec![None; 9];
            aggs[7] = Some(arg.clone());
            let named = plan(9, &aggs);
            let at = align.max(8);
            assert_eq!([6, 7, 8].map(|i| slot(&named, i)), [0, at, 3 * at]);
            assert_eq!(named.sp_align, align.max(16));
            let bytes = (3 * at + 8).next_multiple_of(named.sp_align);
            assert_eq!(named.scratch_bytes, bytes);
        }
        let ymm = ArgAgg {
            class: AggClass::Regs(alloc::vec![RegClass::Vector256]),
            size: 32,
            align: 32,
            arg_align: 32,
            named_slot: None,
        };
        let aggs = [Some(ymm.clone()), Some(ymm)];
        let one_named = plan(1, &aggs);
        assert!(matches!(
            one_named.placements[0],
            ArgPlacement::StructRegs { .. }
        ));
        assert_eq!((slot(&one_named, 1), one_named.sp_align), (0, 32));
        assert_eq!(plan(2, &aggs).sp_align, 16);
    }

    /// A named homogeneous aggregate no vector register takes: AAPCS64 6.8.2
    /// C.4 places it by its natural alignment, clang for Apple targets by its
    /// element's, and cl for Windows at a multiple of 8.
    #[test]
    fn a_homogeneous_aggregate_on_the_stack_is_placed_per_platform() {
        use crate::badc_codegen::abi_classify::{HomogeneousAggregate, ScalarKind};
        use crate::badc_codegen::ir::{AggDesc, AggKind};
        for (kind, width, count, align, want) in [
            (ScalarKind::F32, 4, 3, 4, [8, 4, 8]),
            (ScalarKind::F32, 4, 4, 16, [16, 4, 8]),
            (ScalarKind::F64, 8, 2, 16, [16, 8, 8]),
            (ScalarKind::F64, 8, 4, 32, [16, 8, 8]),
            (ScalarKind::Vector, 16, 2, 16, [16, 16, 8]),
        ] {
            let desc = AggDesc {
                size: width * count,
                align,
                member_align: align,
                fields: alloc::vec![],
                homogeneous: HomogeneousAggregate::new(kind, width, count),
                kind: AggKind::Composite,
            };
            let targets = [
                Target::LinuxAarch64,
                Target::MacOSAarch64,
                Target::WindowsAarch64,
            ];
            let got = targets.map(|target| {
                let abi = target.abi();
                let mut aggs = alloc::vec![None; 10];
                aggs[9] = Some(ArgAgg::new(&desc, abi));
                let mut widths = ArgWidths::default();
                widths.set(8, 4);
                let fp = FpMask::from_bits(0x1FF);
                let plan = plan_call_args_aggs(10, 10, &fp, abi, &aggs, false, widths);
                assert_eq!((slot(&plan, 8), plan.sp_align), (0, 16));
                slot(&plan, 9)
            });
            assert_eq!(got, want, "{kind:?} {width} * {count}, aligned to {align}");
        }
    }

    #[test]
    fn fp_argument_past_position_32_takes_an_fp_register() {
        let abi = Target::LinuxAarch64.abi();
        for (count, fp_at) in [(40, 35), (70, 69)] {
            let mut mask = FpMask::EMPTY;
            mask.set(fp_at);
            let plan =
                plan_call_args_aggs(count, count, &mask, abi, &[], false, ArgWidths::default());
            assert_eq!(
                plan.placements[fp_at],
                ArgPlacement::FpReg(0),
                "{count} arguments"
            );
            assert_eq!(plan.placements[7], ArgPlacement::IntReg(7));
            assert_eq!(plan.placements[8], ArgPlacement::Stack(0));
        }
    }

    /// A Win64 call to a variadic or unprototyped callee places each
    /// argument by its position and copies each FP register argument into
    /// the integer register of that position; past the four register
    /// positions an argument takes its stack slot alone.
    #[test]
    fn mirrored_call_copies_fp_register_arguments_into_integer_registers() {
        let abi = Target::WindowsX64.abi();
        let plan = plan_mirrored_call(5, &FpMask::from_bits(0b11101), abi, &[]);
        let regs = abi.int_arg_regs;
        assert_eq!(
            plan.placements,
            [
                ArgPlacement::FpReg(0),
                ArgPlacement::IntReg(regs[1]),
                ArgPlacement::FpReg(2),
                ArgPlacement::FpReg(3),
                ArgPlacement::Stack(32),
            ]
        );
        assert_eq!(plan.fp_mirrors, [(0, regs[0]), (2, regs[2]), (3, regs[3])]);
    }

    /// The integer registers a plan fills: scalar, split, the integer
    /// slots of a register-passed aggregate, not its FP slots, and the
    /// integer copy of a mirrored FP argument.
    #[test]
    fn call_plan_names_the_integer_registers_it_fills() {
        let plan = CallPlan {
            fp_mirrors: alloc::vec![(3, 8)],
            placements: alloc::vec![
                ArgPlacement::IntReg(7),
                ArgPlacement::FpReg(0),
                ArgPlacement::StructSplit {
                    reg: 6,
                    off: 0,
                    size: 16,
                    align: 8,
                },
                ArgPlacement::StructRegs {
                    regs: [
                        ClassReg {
                            reg: 2,
                            is_fp: false
                        },
                        ClassReg {
                            reg: 1,
                            is_fp: true
                        },
                        ClassReg {
                            reg: 9,
                            is_fp: false
                        },
                        ClassReg {
                            reg: 9,
                            is_fp: false
                        },
                    ],
                    n: 2,
                    align: 8,
                },
                ArgPlacement::Stack(0),
            ],
            scratch_bytes: 0,
            sp_align: 16,
            next_gpr: 0,
            next_fpr: 0,
            stack_bytes: 0,
            stack_widths: ArgWidths::default(),
        };
        assert_eq!(
            plan.int_regs().collect::<alloc::vec::Vec<_>>(),
            [7, 6, 2, 8]
        );
    }

    #[test]
    fn fp_mask_positions_cross_the_word_boundary() {
        let mut mask = FpMask::from_bits(0b1011);
        mask.set(64);
        assert_eq!(alloc::format!("{mask:x}"), "1000000000000000b");
        assert_eq!(mask.count(), 4);
        let moved = mask.shifted(1);
        assert!(moved.has(1) && moved.has(2) && moved.has(4) && moved.has(65));
        assert!(!moved.has(0) && !moved.has(3) && !moved.has(64));
        assert_eq!(alloc::format!("{:x}", FpMask::EMPTY), "0");
        assert_eq!(alloc::format!("{:#x}", FpMask::EMPTY), "0x0");
        assert_eq!(alloc::format!("{:#x}", FpMask::from_bits(5)), "0x5");
    }
}

/// `len` zero bytes, their pages untouched, or `None` where the allocation
/// fails: `vec![0; len]` ends the process there.
pub fn zeroed_bytes(len: usize) -> Option<alloc::vec::Vec<u8>> {
    if len == 0 {
        return Some(alloc::vec::Vec::new());
    }
    let layout = core::alloc::Layout::array::<u8>(len).ok()?;
    // SAFETY: the layout's size is not zero, a null result is checked, and
    // the vector takes zero bytes with the capacity they were allocated at.
    unsafe {
        let bytes = alloc::alloc::alloc_zeroed(layout);
        (!bytes.is_null()).then(|| alloc::vec::Vec::from_raw_parts(bytes, len, len))
    }
}

/// Base offset that separates the code address space from the data /
/// stack address spaces. Function-pointer values seen by user code are
/// `CODE_BASE + text_pc`; return addresses pushed by Jsr/Jsri/bootstrap
/// are encoded the same way. Any attempt to read or write through one of
/// those values lands here and is refused by the VM, keeping code and
/// data strictly separate.
///
/// Picked well above `STACK_BASE` (0x1000_0000) so a runaway data segment
/// can't accidentally collide with code addresses.
pub const CODE_BASE: usize = 0x2000_0000;

/// The bytes above [`CODE_BASE`] that code addresses take; no data object,
/// heap block included, lies in them.
pub const CODE_WINDOW: usize = 1 << 20;
