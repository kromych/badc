use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::init_table::InitTable;
use crate::badc_codegen::library_fns::LibraryFn;

/// One `#pragma export(<name>)` resolved against the
/// compiled program: the externally visible name plus the
/// function's `ent_pc` identifier. Shared-object writers
/// translate the identifier to a code-segment offset via
/// `Build::pc_to_native[ent_pc]` and then to a runtime
/// address by adding the code segment's vmaddr base.
#[derive(Debug, Clone)]
pub struct ExportedFunction {
    /// External name as written in `#pragma export(...)`.
    /// Per-format writers may decorate it with a leading
    /// underscore (Mach-O `_foo`) at emit time; the c5-side
    /// name stays as the user wrote it.
    pub name: String,
    /// `ent_pc` identifier of the function's entry. Indexes
    /// into `Build::pc_to_native` to recover the native
    /// code-segment offset.
    pub ent_pc: usize,
}

/// A function defined with `__attribute__((constructor))` or
/// `((destructor))` (GNU practice; C99 has no such attribute).
/// Constructors run before `main`, destructors after it returns.
/// Entries with an explicit priority run in ascending priority
/// order; unprioritized entries run last among constructors (and,
/// symmetrically, in the reverse of that order among destructors).
///
/// The ET_REL writer lowers each into an `.init_array` / `.fini_array`
/// section so a system linker + C library run them (the object stays
/// linkable by `ld` / `lld`). badc's own link path collects the
/// entries and runs them from the startup runtime instead.
#[derive(Debug, Clone)]
pub struct InitFunc {
    /// Defined function's name, as it appears in the symbol table.
    pub name: String,
    /// `ent_pc` identifier of the function's entry, for the single-TU
    /// native path (maps through `Build::pc_to_native`).
    pub ent_pc: usize,
    /// Explicit priority from `constructor(N)`; `None` for the bare
    /// form. GNU reserves priorities 0-100 for the implementation.
    pub priority: Option<u32>,
    /// `true` for `((destructor))`, `false` for `((constructor))`.
    pub is_destructor: bool,
}

impl InitFunc {
    /// The table that the function's entry joins.
    pub fn table(&self) -> InitTable {
        match self.is_destructor {
            true => InitTable::Fini(self.priority),
            false => InitTable::Init(self.priority),
        }
    }
}

/// Where an alias symbol's binding comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasBind {
    /// `__attribute__((alias))` on an external-linkage declarator.
    Global,
    /// The same declarator with `__attribute__((weak))`.
    Weak,
    /// The same declarator with internal linkage.
    Local,
    /// A `.set` of the unit's assembly: local unless a `.globl` / `.weak` of
    /// the unit declared the name.
    Assigned,
}

/// A function symbol declared `__attribute__((alias("target")))` or assigned
/// by a `.set` of the unit's assembly: the object's symbol table carries
/// `name` as an additional symbol at `target`'s address. The target is a
/// function defined in this unit (data aliases ride the regular data-symbol
/// path with the target's offset). TODO: the ELF writer emits these; the
/// Mach-O / PE final-image symbol tables do not carry the extra name (calls
/// resolve at parse time regardless).
#[derive(Debug, Clone)]
pub struct FunctionAlias {
    pub name: String,
    pub target: String,
    pub bind: AliasBind,
    /// Byte offset from the target (`.set name, target + 8`). A reference
    /// through the alias takes it in the relocation addend.
    pub addend: i64,
}

/// The end of an alias's `.set` chain and the offsets accumulated along it.
pub fn alias_chain_end<'p>(aliases: &'p [FunctionAlias], a: &'p FunctionAlias) -> (&'p str, i64) {
    let mut target = a.target.as_str();
    let mut off = a.addend;
    for _ in 0..aliases.len() {
        match aliases.iter().find(|x| x.name == target) {
            Some(next) => {
                target = next.target.as_str();
                off += next.addend;
            }
            None => break,
        }
    }
    (target, off)
}

/// ELF symbol visibility, as the `.hidden` / `.internal` / `.protected`
/// directives name it. The discriminant is the `st_other` visibility field;
/// `STV_DEFAULT` is the absence of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymVisibility {
    Internal = 1,
    Hidden = 2,
    Protected = 3,
}

impl SymVisibility {
    /// The `visibility` attribute's operand: `None` for an unknown one,
    /// `Some(None)` for `default`.
    pub fn from_gcc_name(name: &str) -> Option<Option<Self>> {
        Some(match name {
            "default" => None,
            "hidden" => Some(SymVisibility::Hidden),
            "internal" => Some(SymVisibility::Internal),
            "protected" => Some(SymVisibility::Protected),
            _ => return None,
        })
    }

    /// The `st_other` visibility value.
    pub fn stv(self) -> u8 {
        self as u8
    }

    /// Whether the visibility keeps the name inside its component. Hidden and
    /// internal do; protected exports the name but forbids preemption.
    pub fn is_local_to_component(self) -> bool {
        matches!(self, SymVisibility::Internal | SymVisibility::Hidden)
    }
}

/// A pointer-to-extern-data initializer. The slot at `data_offset` in
/// [`Program::data`] must hold the runtime address of the data symbol
/// `symbol_name`, which is defined in another translation unit and
/// resolved by name at link time.
#[derive(Debug, Clone)]
pub struct ExternDataReloc {
    pub data_offset: u64,
    pub symbol_name: alloc::string::String,
    /// Byte offset added to the symbol's address -- non-zero for
    /// `&extern_arr[N]` and `&extern_g + K`.
    pub addend: i64,
}

/// A pointer-to-global initializer that needs run-time
/// relocation. `data_offset` is the byte offset within
/// [`Program::data`] where the absolute address of the target
/// must end up at runtime; `target_offset` is the byte offset
/// of the target within the same data segment.
#[derive(Debug, Clone, Copy)]
pub struct DataReloc {
    /// Byte offset in `Program::data` of the 8-byte slot that
    /// holds the runtime address of `target_offset`. Always
    /// 8-byte aligned (c5 lays globals out in 8-byte slots).
    pub data_offset: u64,
    /// Byte offset in `Program::data` of the global being
    /// pointed at. Same data segment; cross-segment
    /// relocations (e.g., into `tls_data`) are future work.
    pub target_offset: u64,
    /// Start offset of the object `target_offset` points into.
    /// The raw offset alone cannot attribute a one-past-the-end
    /// address (C99 6.5.6p8): it coincides with the next object's
    /// start, so data compaction would track the wrong object.
    /// Equals `target_offset` when the producer has no object
    /// identity.
    pub target_anchor: u64,
    /// The [`Program::symbols`] entry of the object the anchor starts.
    pub target_sym: Option<u32>,
}

/// A function-pointer initializer that needs run-time relocation.
/// `data_offset` is the byte offset within [`Program::data`] where
/// the function's runtime code address must end up;
/// `target_ent_pc` is the function's `ent_pc` identifier (the
/// codegen maps it through `Build::pc_to_native` to a native
/// code-segment offset, then to a runtime address by adding the
/// text segment's vmaddr).
///
/// Generated by initializers like
/// `static const VTable v = { .xClose = my_close };`. The VM
/// reads the data slot directly because its function pointers
/// carry the small `CODE_BASE + ent_pc` bias and the indirect-
/// call lowering recognizes that range. Native writers replace
/// the slot's
/// contents at write time (ELF) or via a dynamic relocation
/// (Mach-O rebase, PE `.reloc DIR64`).
#[derive(Debug, Clone, Copy)]
pub struct CodeReloc {
    /// Byte offset in `Program::data` of the 8-byte slot that
    /// receives the function's runtime code address. Always
    /// 8-byte aligned.
    pub data_offset: u64,
    /// `ent_pc` of the function. The codegen translates this to a
    /// native code-segment offset via `pc_to_native`.
    pub target_ent_pc: u64,
    /// Bytes added to the function's address: `(char *)f + 4`.
    pub addend: i64,
}

/// An undeclared library function the auto-include retry declared by
/// force-including the standard header that declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoInclude {
    pub name: String,
    pub header: String,
    /// The header binds `name` to a library with `#pragma binding`.
    pub bound: bool,
}

/// A file-scope typedef name, the size and alignment of the type it names,
/// the index in `Program::structs` of the record it names, if any, and
/// whether an integer type it names is signed.
#[derive(Debug, Clone)]
pub struct TypedefLayout {
    pub name: String,
    pub size: usize,
    pub align: usize,
    pub record: Option<usize>,
    pub signed: Option<bool>,
}

/// Compiled program ready for the VM.
///
/// `data` is the static data segment (string literals plus zero-
/// initialized globals), `entry_pc` is an integer identifier for
/// the program's entry function (codegen and the VM look it up
/// against `FunctionSsa::ent_pc`), and `warnings` carries any
/// non-fatal diagnostics the compiler emitted (type mismatches,
/// arity issues). The compiler never fails on a warning -- callers
/// decide whether to print, ignore, or treat them as errors.
/// `DW_AT_language` of a C unit.
pub const DW_LANG_C99: u8 = 0x0c;
/// `DW_AT_language` of a Rust unit.
pub const DW_LANG_RUST: u8 = 0x1c;
/// `DW_AT_language` of a Zig unit (std's `dwarf/LANG.zig`).
pub const DW_LANG_ZIG: u8 = 0x27;

/// What a program knows of its own frames, for a panic that leaves them and for a backtrace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameTables {
    /// The functions, by their entry PCs, that have the table of the frames of the code in their
    /// section in place of their own code.
    pub tables: Vec<usize>,
    /// The names of functions by their entry PCs, if the program can show a backtrace.
    pub names: alloc::collections::BTreeMap<usize, String>,
}

#[derive(Debug, Clone)]
pub struct Program {
    /// Target the unit was compiled for. Sole source of the target
    /// for a consumer that lowers the program after the compile --
    /// the SSA interpreter, which otherwise has to guess the host and
    /// would lower a cross-target unit under the wrong data model.
    pub target: crate::badc_codegen::target::Target,
    /// For the same consumer: accesses are no wider than their places are aligned for
    /// (`-mstrict-align`), and the interpreter checks that.
    pub strict_align: bool,
    pub data: Vec<u8>,
    /// File-scope `asm("...")` templates in source order, parse-time
    /// validated to hold section data directives only. The native
    /// codegen materializes them into the object's named sections
    /// under the emit target's directive conventions; the VM ignores
    /// them (the sections are not loaded).
    pub file_asm: Vec<String>,
    /// `.weak` symbol names from file-scope asm. The object writer
    /// binds the name STB_WEAK wherever it surfaces -- a definition
    /// (function, data, asm-section label, alias) or an undefined
    /// reference. A name that surfaces nowhere else gets no entry.
    pub asm_weak_names: Vec<String>,
    /// `.globl` symbol names from file-scope asm. A name the unit neither
    /// defines nor references still gets an undefined global entry, which
    /// `ld -r` carries into the next link stage.
    pub asm_global_names: Vec<String>,
    /// Names the file-scope asm defines -- labels, constant assignments, and
    /// commons -- each with whether the definition is external without a
    /// `.globl`, as a common's is.
    pub asm_definitions: BTreeMap<String, bool>,
    /// Symbol visibility named by `.hidden` / `.internal` / `.protected` in
    /// file-scope asm. The object writer sets `st_other` wherever the name
    /// surfaces. A later directive on the same name wins.
    pub asm_visibility: Vec<(String, SymVisibility)>,
    /// Names whose `st_other` the object writer sets
    /// `STO_AARCH64_VARIANT_PCS` in: those `.variant_pcs` marks in
    /// file-scope asm, and the functions that follow the SVE PCS.
    pub variant_pcs: Vec<String>,
    /// The unit is assembler source (`.s` / `.S`). The object writer then
    /// writes an STT_FILE symbol only per `.file` directive and a `.comment`
    /// section only from `.ident` strings, where a compiled unit names its
    /// source file and carries the producer fingerprint.
    pub asm_unit: bool,
    /// `.file "name"` operands from file-scope asm, in directive order; one
    /// STT_FILE symbol each.
    pub asm_file_names: Vec<String>,
    /// `.ident` strings from file-scope asm, in directive order; pooled
    /// NUL-terminated into `.comment`.
    pub asm_idents: Vec<String>,
    /// Base alignment `data` requires in the image, at least 8;
    /// raised to 16 when a file-scope object carries `_Alignas(16)`
    /// (or the attribute equivalents). The native writers place the
    /// data section at a multiple of it.
    pub data_align: usize,
    /// C11 6.7.5p3: the first static object aligned past what an image keeps.
    pub image_align_error: Option<crate::badc_codegen::diag::Diagnostic>,
    /// Length of the read-only prefix of `data`: `const`-qualified
    /// storage with no relocated slot, packed to the front by the
    /// native data compaction so the image writers can map it without
    /// write permission. Zero until that pass runs (VM, JIT, a
    /// freshly compiled unit); any repack resets it, and the pass
    /// re-establishes it for the layout it produced.
    pub data_ro_len: usize,
    /// End of the relro region of `data`: `data[data_ro_len..
    /// data_relro_len]` is `const`-qualified storage whose slots a
    /// relocation writes, so it cannot ride the read-only prefix. The
    /// image writers place it where the loader can patch it and
    /// re-protect it before the entry point runs. Equals
    /// [`Self::data_ro_len`] when the layout produced no such object,
    /// and is reset with it by any repack.
    pub data_relro_len: usize,
    /// Bytes of zero-filled storage past `data` that the data compaction
    /// moved out of the file image: data offsets `[data.len(), data.len() +
    /// zero_fill_len)` name them. Zero until that pass runs.
    pub zero_fill_len: usize,
    /// Start offsets of anonymous data objects (string literals and the
    /// implicit `__func__` arrays of C99 6.4.2.2) within `data`. Named
    /// globals already carry their offset in `symbols[..].val`; these are
    /// the objects with no symbol. Static DCE treats the sorted union of
    /// these and the named-global offsets as object boundaries: an
    /// `[start, next_start)` interval is one object. Only true object
    /// starts are recorded, so a missing entry merely glues an object to
    /// its predecessor (kept conservatively), never splits a live one.
    pub data_object_starts: Vec<i64>,
    /// `[lo, hi)` ranges of anonymous immutable data within `data`:
    /// string literals (C99 6.4.5p6 makes modifying one undefined),
    /// the implicit `__func__` arrays, and the staged templates a
    /// local aggregate or compound literal is Mcpy-initialized from.
    /// Nothing names them, so their bytes never change after emission;
    /// the const-data load fold reads them like a const object's image.
    pub const_data_ranges: Vec<(i64, i64)>,
    /// `[start, end)` ranges of alignment padding within `data`: bytes
    /// the layout pushed purely to align the next allocation, never
    /// object content. The relocatable writer drops each range and
    /// re-pads to the following object's own alignment when it removes
    /// named-section objects from the default `.data` image.
    pub data_pad_ranges: Vec<(i64, i64)>,
    /// `(offset, align)` boundaries where the layout aligned `data`
    /// above 8. The relocatable writer repacks kept content at these
    /// boundaries; they cover objects the symbol table cannot surface
    /// at write time (a block-scope static's symbol entry is restored
    /// at scope exit).
    pub data_align_marks: Vec<(i64, i64)>,
    pub entry_pc: usize,
    pub frames: FrameTables,
    /// Every cataloged diagnostic the front end reported, with the
    /// level it resolved to. `Diagnostic` prints itself, so a caller
    /// that only dumps them needs to know nothing more.
    pub warnings: Vec<crate::badc_codegen::diag::Diagnostic>,
    /// The unit's diagnostic pragmas, which govern the lowering's reports
    /// at the positions its instructions carry.
    pub diag_control: crate::badc_codegen::diag::Control,
    /// The auto-include notes, `info:` lines the driver prints ahead
    /// of `warnings`.
    pub notes: Vec<String>,
    /// Initialized + zero-init thread-local data. Layout matches
    /// the way `data` does for ordinary globals: a flat byte array
    /// indexed by `Inst::TlsAddr`'s operand. The image writers copy
    /// this into `.tdata` (initialized slice = `tls_data[..tls_init_size]`)
    /// and `.tbss` (zero-fill remainder = `tls_data[tls_init_size..]`).
    /// A `_Thread_local int x = 5;` initializer raises
    /// `tls_init_size` so its bytes land in `.tdata`; an
    /// uninitialised variable keeps its slice zero and in `.tbss`.
    pub tls_data: Vec<u8>,
    /// Number of bytes of `tls_data` that are statically initialized
    /// (i.e., emitted into `.tdata`). The remainder
    /// (`tls_data.len() - tls_init_size` bytes) is zero-init and
    /// goes into `.tbss`. Invariant: `tls_init_size <= tls_data.len()`.
    pub tls_init_size: usize,
    /// Bytes of zero-filled thread-local storage past `tls_data`, which the
    /// template does not hold: template offsets `[tls_data.len(),
    /// tls_len())` name them.
    pub tls_zero_fill_len: usize,
    /// Alignment of `tls_data`: the largest alignment among its objects,
    /// at least 8. The image writers place each thread's copy on it.
    pub tls_align: usize,
    /// Address-of-global initializers. Each entry says "byte
    /// `data_offset` of the data segment must hold the runtime
    /// address of byte `target_offset` of the data segment".
    /// Generated by initializers like
    /// `int *p = &x;` where both `p` and `x` live in `.data`.
    /// The VM ignores this -- it materializes pointers
    /// dynamically by adding `data_base` to the offset immediate.
    /// The native writers translate each entry to the per-format
    /// dynamic relocation:
    ///
    /// * **ELF** (`ET_EXEC`, no slide): write the absolute VA
    ///   into `build.data` at write time. No runtime fixup.
    /// * **Mach-O** (`MH_PIE`, slid): emit a rebase opcode for
    ///   the slot. Initial bytes hold the preferred VA; the
    ///   loader adds the slide.
    /// * **PE** (DYNAMIC_BASE + `.reloc`): emit a
    ///   `IMAGE_REL_BASED_DIR64` entry. Initial bytes hold the
    ///   preferred VA; the loader adds the slide delta.
    pub data_relocs: Vec<DataReloc>,
    /// Pointer-to-extern-data initializers (`int *p = &extern_g;` and the
    /// equivalent extern-array decay). The target is defined in another
    /// translation unit, so the slot at `data_offset` must hold that
    /// symbol's runtime address, resolved by name at link time -- unlike
    /// `DataReloc`, whose target is a known offset in this unit's data.
    pub extern_data_relocs: Vec<ExternDataReloc>,
    /// Function-pointer initializers in the data segment. Each
    /// entry says "byte `data_offset` of the data segment must
    /// hold the runtime code address of the function whose first
    /// instruction is at ent_pc `target_ent_pc`". Per-format
    /// writer handling mirrors `data_relocs` -- see `CodeReloc`
    /// for the per-format strategy.
    pub code_relocs: Vec<CodeReloc>,
    /// `(ent_pc, binding index)` of each libc trampoline: the function a static
    /// initializer stores in place of a binding's load-time address.
    pub sys_trampolines: Vec<(u64, i64)>,
    /// A data slot naming a trampoline names the binding's import instead: the
    /// address code takes, as C99 6.5.9p6 requires of two pointers to one function.
    pub bind_trampoline_slots: bool,
    /// References name a weak definition by its symbol (relocatable output).
    pub weak_refs_by_name: bool,
    /// References name an interposable definition by its symbol, so the link
    /// decides its preemption (position-independent ELF relocatable output);
    /// see [`crate::badc_codegen::symbol::Symbol::is_interposable_definition`].
    pub interposable_refs: bool,
    /// `-fno-plt` in effect: a call to a function the link resolves goes
    /// through the address its GOT entry holds.
    pub no_plt_calls: bool,
    /// `-ffp-contract=fast`: `-O` contracts any product the add or subtract
    /// using it is the only use of, not only a contractible one.
    pub fp_contract_fast: bool,
    /// Address-constant initializers of `_Thread_local` objects (C99
    /// 6.7.8p4). `data_offset` is a byte offset into [`Self::tls_data`],
    /// the initialization template the runtime copies per thread; the
    /// target is an object in [`Self::data`], as for `DataReloc`.
    /// The relocation applies to the template image at load time and the
    /// per-thread copies inherit the relocated value: every supported
    /// format materializes the template as ordinary loadable bytes
    /// (`.tdata`, `__DATA,__thread_data`, the PE `.data` TLS blob) and
    /// applies image relocations before any thread's block exists.
    pub tls_data_relocs: Vec<DataReloc>,
    /// `ExternDataReloc` whose slot is in [`Self::tls_data`].
    pub tls_extern_data_relocs: Vec<ExternDataReloc>,
    /// `CodeReloc` whose slot is in [`Self::tls_data`].
    pub tls_code_relocs: Vec<CodeReloc>,
    /// Functions the program asked to expose externally via
    /// `#pragma export(<name>)`. Each entry pairs the source
    /// name with the function's ent_pc -- the
    /// shared-object writers (Mach-O dylib, ELF .so, PE DLL)
    /// promote each entry to a real export-table record so
    /// callers in another image can resolve the symbol via
    /// `dlsym` / `GetProcAddress`.
    ///
    /// Empty for executable output (the user-supplied
    /// program never reached for `#pragma export`, or the
    /// build asked for an executable rather than a shared
    /// library). The VM and JIT ignore this field; only the
    /// shared-object writer paths consume it.
    pub exports: Vec<ExportedFunction>,
    /// The objects `#pragma export` names, by link name: a shared-object
    /// writer exports each, a link through the unit's export note.
    pub exported_objects: Vec<String>,
    /// Per-target dylib + binding map produced by the preprocessor
    /// from the `#pragma comment(dylib, ...)` and
    /// `#pragma binding(...)` directives in `headers/badc-{target}.h`.
    /// The native codegen uses this to:
    /// * pick the per-target real-symbol name for each interp op
    ///   (`printf` -> `_printf` on macOS, `_printf` on Windows
    ///   msvcrt, `printf` on Linux),
    /// * conditionally include only those dylibs whose bindings the
    ///   program actually references (so a c5 source that never
    ///   calls `mprotect` doesn't drag `kernel32.dll` into the
    ///   import table on Windows), and
    /// * emit a hard error when a referenced op has no binding for
    ///   the chosen target, or when a declared dylib path doesn't
    ///   exist on disk.
    ///
    /// The VM ignores this field; only `emit_native` reaches for it.
    pub dylibs: Vec<DylibSpec>,
    /// Bytecode PC of a user-defined `DllMain` function, if the
    /// source declared one. Used by the PE writer for
    /// `--shared` output: when present, `AddressOfEntryPoint`
    /// targets the user's body and the boilerplate
    /// `mov eax, 1; ret` stub is suppressed; when `None`, the
    /// writer falls back to the stub. The signature isn't
    /// validated -- the user is trusted to honor the Win64
    /// `BOOL DllMain(HINSTANCE, DWORD, LPVOID)` shape, same as
    /// `main` is trusted today. The Mach-O / ELF / VM / JIT
    /// paths ignore this field.
    pub dllmain_pc: Option<usize>,
    /// Source-file table. Populated by the lexer's GNU line-
    /// marker handling: each `#include` boundary or
    /// `#line N "file"` directive interns a fresh filename.
    /// Index 0 is the user's translation-unit source (the
    /// `--source-path` CLI arg, falling back to the lexer's
    /// initial `"<source>"` placeholder). The DWARF emitter
    /// reads this list and emits one file entry per name; the
    /// per-Inst `inst_src` records the file index inline.
    pub source_files: Vec<String>,
    /// Filesystem path of the input source, when known. The driver
    /// supplies it before native emission.
    ///
    /// The DWARF emitter uses this as the CU's
    /// `DW_AT_name` and the line program's only file entry, so
    /// `lldb image lookup -n foo` reports `foo at /path/to/src.c:N`
    /// instead of `<unknown>:N`. Empty falls back to `<unknown>`.
    /// The VM / JIT / interpreter ignore it.
    pub source_path: String,
    /// The unit's `DW_AT_language`: `DW_LANG_C99` unless the frontend sets
    /// its own.
    pub dwarf_language: u8,
    /// The source names of the functions whose link names differ from
    /// them, by link name, for their `DW_AT_name`.
    pub debug_names: BTreeMap<String, String>,
    /// Per-function local + formal-parameter records, captured at
    /// function-body close (just before the c5 `SymbolClass::Loc`
    /// shadowing is unwound). Indexed by lookup -- consumers
    /// (DWARF emitter) filter by `function_bc_pc` to gather
    /// the variables that belong to each subprogram.
    ///
    /// `fp_slot` is the c5 frame-relative slot the symbol resolves
    /// to: positive values are arguments (`fp + slot*8`, which is
    /// `fp+0x10` for the first arg etc.), negative values are
    /// locals (`fp + slot*8`, e.g. `-1` -> `fp - 8`). DWARF turns
    /// this into a `DW_AT_location` with `DW_OP_fbreg` so lldb /
    /// gdb can resolve a variable name to its current stack
    /// address.
    ///
    /// Empty when c5 is run as a library (no driver-side capture)
    /// or the program contains no functions. The VM / JIT /
    /// interpreter ignore this field.
    pub variables: Vec<VariableInfo>,
    /// Struct / union registry, indexed by the struct id encoded
    /// in type tags (`STRUCT_BASE + id * STRUCT_STRIDE`).
    /// The DWARF emitter walks member offsets and bitfield layouts
    /// to produce `DW_TAG_structure_type` and `DW_TAG_union_type` DIEs.
    pub structs: Vec<crate::badc_codegen::types::StructDef>,
    pub quals: crate::badc_codegen::types::QualifierTable,
    /// The file-scope typedef names and the layouts of the types they name.
    pub typedefs: Vec<TypedefLayout>,
    /// Each file-scope function, extern object, and named record's member
    /// with the type of its address, and each typedef name with the type of
    /// a pointer to what it names, spelled in C; recorded under
    /// `CompileOptions::prototypes`.
    pub prototypes: Vec<(String, String)>,
    /// The unit's declarations and macros as a Zig source, recorded under
    /// `CompileOptions::zig_translate`.
    pub zig_translation: String,
    /// Enum definitions. The DWARF emitter walks them to produce
    /// `DW_TAG_enumeration_type` and `DW_TAG_enumerator`
    /// DIEs so `(gdb) ptype enum Tag` shows the named constants.
    /// Empty for archive-reloaded units (enum tags don't round-trip
    /// through the `.o` format yet).
    pub enums: Vec<crate::badc_codegen::types::EnumDef>,
    /// Resolved entry-function name: `#pragma entrypoint(<name>)`
    /// when present, otherwise whichever of `main` / `wmain` /
    /// `WinMain` / `wWinMain` the source defines. `None` for
    /// entry-less images (DLL with exports). The PE writer
    /// reads this to pick the stub flavor (`wmain` swaps
    /// `__getmainargs` for `__wgetmainargs`); other writers
    /// ignore it.
    pub entry_name: Option<String>,
    /// The literal `#pragma entrypoint(<name>)` value; `None` when
    /// the source has no such pragma. Distinct from `entry_name`,
    /// which also reflects the CRT fallbacks. The driver reads this
    /// to warn when a relocatable emit drops the pragma (an object
    /// file does not carry it).
    pub entry_pragma: Option<String>,
    /// `#pragma comment(lib, ...)` names, carried in an object's `.deplibs`.
    pub default_libs: Vec<String>,
    /// `#pragma comment(linker, ...)` strings, carried in the badc note.
    pub linker_directives: Vec<String>,
    /// What the frontend's automatic include retry
    /// declared, in the order it force-included the headers. A re-compile
    /// of the unit force-includes the same headers.
    pub auto_includes: Vec<AutoInclude>,
    /// `-ffreestanding`: an `_Atomic` object takes the freestanding layout
    /// ([`crate::badc_codegen::types::atomic_layout`]).
    pub freestanding: bool,
    /// The library functions whose names have their reserved meaning in the unit (C17 7.1.3p1).
    /// `-ffreestanding` and `-fno-builtin` leave none, `-fno-builtin-<name>` leaves out one.
    pub library_fns: Vec<LibraryFn>,
    /// The x86 extensions the unit targets (`-m<ext>`, `-march=`), which
    /// decide the vector widths its operations lower at.
    pub x86_features: crate::badc_codegen::X86Features,
    /// `-mno-sse` / `-mgeneral-regs-only`: no operation lowers to the
    /// vector registers.
    pub no_fp_regs: bool,
    /// `-msimd128`: 16-byte vectors and the vectorizer use Wasm `v128`.
    pub wasm_simd128: bool,
    /// Source-declared Windows subsystem. Set by
    /// `#pragma subsystem(<kind>)`; `None` falls back to the
    /// PE writer's default (`Console`). Read only by the PE
    /// writers; non-PE targets (Mach-O / ELF) ignore this
    /// field.
    pub subsystem: Option<crate::badc_codegen::target::Subsystem>,
    /// The function bodies, in the form the frontend hands them over.
    pub bodies: crate::badc_codegen::ssa::bodies::Bodies,
    /// Symbol-table snapshot taken at `compile()` close. The AST
    /// walker reads `array_size` (for the C99 6.3.2.1p3
    /// array-to-pointer decay detection) and `type_` (for
    /// `Decl::Local` width selection) off this slice. Empty for
    /// `Program` shapes built outside the parser pipeline.
    pub symbols: alloc::vec::Vec<crate::badc_codegen::symbol::Symbol>,
    /// Cross-TU user-function imports surfaced by the parser
    /// for the `-c` (`OutputKind::Relocatable`) path. Each
    /// entry is `(placeholder_pc, symbol_name)`:
    /// the parser assigned `placeholder_pc` as a unique
    /// out-of-range `ent_pc` to every extern-declared function
    /// with no body in this TU. The walker forwards it
    /// through `live_fun_val`, so the matching `Inst::Call`
    /// carries that PC. The native codegen detects it (PC
    /// past every real function's `end_pc`) and surfaces a
    /// `RelocCallSite` against the symbol's name instead of
    /// patching the BL/CALL placeholder against
    /// `pc_to_native`. Empty for builds without
    /// `CompileOptions::no_entry_point`; the regular single-
    /// TU compile errors out on undefined externs earlier.
    pub extern_function_imports: alloc::vec::Vec<(usize, alloc::string::String)>,
    /// Functions tagged `__attribute__((constructor))` /
    /// `((destructor))`, in source order. The native emit path lowers
    /// these into `.init_array` / `.fini_array`; the VM and JIT run
    /// the constructors before `main`. Empty for programs that declare
    /// none, and for `Program` shapes built outside the parser.
    pub init_funcs: alloc::vec::Vec<InitFunc>,

    /// Function symbols declared `__attribute__((alias("target")))`
    /// in this unit, emitted by the object writers as additional
    /// symbols at the target's address.
    pub function_aliases: alloc::vec::Vec<FunctionAlias>,
}

impl Program {
    /// An empty translation unit with no implicit storage or code.
    pub(crate) fn empty(target: crate::badc_codegen::Target) -> Program {
        Program {
            target,
            strict_align: false,
            data: Vec::new(),
            file_asm: Vec::new(),
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
            asm_definitions: Default::default(),
            asm_visibility: Vec::new(),
            variant_pcs: Vec::new(),
            asm_unit: false,
            asm_file_names: Vec::new(),
            asm_idents: Vec::new(),
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            entry_pc: 0,
            frames: Default::default(),
            warnings: Vec::new(),
            diag_control: Default::default(),
            notes: Vec::new(),
            tls_data: Vec::new(),
            tls_init_size: 0,
            tls_zero_fill_len: 0,
            tls_align: 8,
            data_relocs: Vec::new(),
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            sys_trampolines: Vec::new(),
            bind_trampoline_slots: false,
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: false,
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            exports: Vec::new(),
            exported_objects: Vec::new(),
            dylibs: Vec::new(),
            dllmain_pc: None,
            source_files: Vec::new(),
            source_path: String::new(),
            dwarf_language: DW_LANG_C99,
            debug_names: BTreeMap::new(),
            variables: Vec::new(),
            structs: Vec::new(),
            quals: Default::default(),
            typedefs: Vec::new(),
            prototypes: Vec::new(),
            zig_translation: String::new(),
            enums: Vec::new(),
            entry_name: None,
            entry_pragma: None,
            default_libs: Vec::new(),
            linker_directives: Vec::new(),
            auto_includes: Vec::new(),
            freestanding: false,
            library_fns: Vec::new(),
            x86_features: crate::badc_codegen::X86Features::NONE,
            no_fp_regs: false,
            wasm_simd128: false,
            data_align: 8,
            image_align_error: None,
            subsystem: None,
            symbols: Vec::new(),
            bodies: Default::default(),
            extern_function_imports: Vec::new(),
            init_funcs: Vec::new(),
            function_aliases: Vec::new(),
        }
    }

    /// The entry pcs of the functions that code outside the unit calls: the
    /// startup code, the users of an export, and the loader.
    pub fn called_from_outside(&self) -> impl Iterator<Item = usize> + '_ {
        let entry = self.entry_name.is_some().then_some(self.entry_pc);
        (self.init_funcs.iter().map(|f| f.ent_pc))
            .chain(self.exports.iter().map(|e| e.ent_pc))
            .chain(entry)
    }

    /// The notes of the references left undefined, by link name.
    pub fn undefined_notes(&self) -> alloc::collections::BTreeMap<String, String> {
        (self.symbols.iter())
            .filter(|s| !s.defined_here)
            .filter_map(|s| Some((s.link_name().into(), s.undefined_note.clone()?)))
            .collect()
    }

    /// The name of `source_files[i]`: `<source>` stands for `source_path`
    /// when the program has one, the file DWARF numbers 1.
    pub fn source_file_name(&self, i: usize) -> &str {
        match self.source_files.get(i).map(String::as_str) {
            Some("<source>") if !self.source_path.is_empty() => &self.source_path,
            Some(name) => name,
            None => "",
        }
    }

    /// The extent of the data image: the file-backed bytes and the
    /// zero-filled storage past them.
    pub fn image_len(&self) -> usize {
        self.data.len() + self.zero_fill_len
    }

    /// The size of the thread-local block: the template and the
    /// zero-filled storage past it.
    pub fn tls_len(&self) -> usize {
        self.tls_data.len() + self.tls_zero_fill_len
    }

    /// Name a shared library `path` the JIT opens when it loads the program,
    /// so the names it exports resolve in the process.
    pub fn add_runtime_dylib(&mut self, name: String, path: String) {
        self.dylibs.push(DylibSpec {
            name,
            path,
            bindings: Vec::new(),
            own_header: false,
        });
    }

    /// Move the objects the parser placed in the zero region past `data`, on
    /// the region's alignment, as the image's zero-filled storage.
    pub fn place_zero_region(&mut self, region: crate::badc_codegen::layout::ZeroRegion) {
        let crate::badc_codegen::layout::ZeroRegion {
            len,
            align,
            starts,
            pads,
            marks,
        } = region;
        if len == 0 {
            return;
        }
        self.data_object_starts.extend(starts);
        self.data_pad_ranges.extend(pads);
        self.data_align_marks.extend(marks);
        let data_len = self.data.len();
        let base = data_len.next_multiple_of(align.max(1));
        let placement = crate::badc_codegen::layout::ZeroRegionPlacement {
            data_len: data_len as i64,
            len: len as i64,
            base: base as i64,
        };
        // A pointer slot's bytes hold its target's offset, which the remap
        // below moves in the relocation record alone. The target follows its
        // anchor's object, which an offset before that object leaves.
        let moved = |r: &DataReloc| {
            crate::badc_codegen::layout::in_zero_region(r.target_anchor as i64)
                || crate::badc_codegen::layout::in_zero_region(r.target_offset as i64)
        };
        let slots = |relocs: &[DataReloc]| -> BTreeSet<u64> {
            relocs
                .iter()
                .filter(|r| moved(r))
                .map(|r| r.data_offset)
                .collect()
        };
        let (data_slots, tls_slots) = (slots(&self.data_relocs), slots(&self.tls_data_relocs));
        DataOffsets::remap_data_offsets(self, &placement);
        let pw = self.target.ptr_width_bytes();
        let rewrite = |image: &mut [u8], relocs: &[DataReloc], slots: &BTreeSet<u64>| {
            for r in relocs.iter().filter(|r| slots.contains(&r.data_offset)) {
                let at = r.data_offset as usize;
                image[at..at + pw].copy_from_slice(&r.target_offset.to_le_bytes()[..pw]);
            }
        };
        rewrite(&mut self.data, &self.data_relocs, &data_slots);
        rewrite(&mut self.tls_data, &self.tls_data_relocs, &tls_slots);
        if base > data_len {
            self.data_pad_ranges.push((data_len as i64, base as i64));
        }
        self.data_pad_ranges.sort_unstable();
        self.data_align_marks.sort_unstable();
        self.data_object_starts.sort_unstable();
        self.data_align = self.data_align.max(align);
        self.zero_fill_len = base + len - data_len;
    }

    /// Each file-scope enumeration constant and its value.
    pub fn enumerators(&self) -> impl Iterator<Item = (&str, i64)> {
        (self.symbols.iter())
            .filter(|s| {
                s.class == crate::badc_codegen::symbol::SymbolClass::Num as i64
                    && !s.name.is_empty()
            })
            .map(|s| (s.name.as_str(), s.val))
    }

    /// The link names the unit declares or defines weak.
    pub fn weak_link_names(&self) -> alloc::collections::BTreeSet<&str> {
        (self.symbols.iter())
            .filter(|s| s.is_weak && s.is_link_entity())
            .map(|s| s.link_name())
            .collect()
    }

    /// The names the unit's object defines with external linkage, strong and
    /// weak: its functions and objects, the aliases whose chain ends at a
    /// definition, and what file-scope asm defines and binds global or weak.
    /// TODO: a label a function's asm defines and binds global is missing;
    /// which functions the object keeps, and their templates, are the codegen's.
    pub fn external_definitions(&self) -> (BTreeSet<String>, BTreeSet<String>) {
        use crate::badc_codegen::symbol::Linkage;
        use crate::badc_codegen::symbol::SymbolClass;
        let (mut strong, mut weak) = (BTreeSet::new(), BTreeSet::new());
        let mut add = |name: &str, is_weak: bool| {
            if is_weak {
                weak.insert(String::from(name));
            } else {
                strong.insert(String::from(name));
            }
        };
        let asm_weak = |n: &str| self.asm_weak_names.iter().any(|w| w == n);
        let asm_global = |n: &str| self.asm_global_names.iter().any(|g| g == n);
        let mut defined: BTreeSet<&str> = BTreeSet::new();
        for s in &self.symbols {
            let object = s.class == SymbolClass::Glo as i64
                && matches!(s.linkage, Linkage::External | Linkage::Internal);
            if !s.defined_here || s.name.is_empty() || !(s.is_fun_entity() || object) {
                continue;
            }
            defined.insert(s.link_name());
            if s.linkage == Linkage::External {
                add(s.link_name(), s.is_weak);
            }
        }
        for (n, &external) in &self.asm_definitions {
            defined.insert(n);
            if external {
                add(n, asm_weak(n));
            }
        }
        let aliases = &self.function_aliases;
        let aliased = aliases
            .iter()
            .filter(|a| defined.contains(alias_chain_end(aliases, a).0));
        let aliased: Vec<&FunctionAlias> = aliased.collect();
        for a in &aliased {
            match a.bind {
                AliasBind::Global => add(&a.name, false),
                AliasBind::Weak => add(&a.name, true),
                AliasBind::Assigned if asm_weak(&a.name) || asm_global(&a.name) => {
                    add(&a.name, asm_weak(&a.name))
                }
                AliasBind::Assigned | AliasBind::Local => {}
            }
        }
        defined.extend(aliased.iter().map(|a| a.name.as_str()));
        for n in self.asm_global_names.iter().chain(&self.asm_weak_names) {
            if defined.contains(n.as_str()) {
                add(n, asm_weak(n));
            }
        }
        strong.retain(|n| !weak.contains(n));
        (strong, weak)
    }

    /// An entry pc past every function's, body or import, and its extent.
    #[cfg(feature = "linker")]
    pub fn free_pc(&self) -> usize {
        let functions = self.symbols.iter().filter(|s| s.is_fun_entity());
        (self.bodies.heads(&self.symbols).iter().map(|h| h.ent_pc))
            .chain(self.extern_function_imports.iter().map(|&(pc, _)| pc))
            .chain(functions.map(|s| s.val.max(0) as usize))
            .max()
            .map_or(0, |pc| pc + 2)
    }

    /// [`Self::external_definitions`] with the names a link also takes each to
    /// define, with its weakness: on a Windows target, a table function's
    /// other name ([`program_alias`](crate::badc_codegen::crt_symbols::program_alias)).
    pub fn link_definitions(&self) -> (BTreeSet<String>, BTreeSet<String>) {
        use crate::badc_codegen::crt_symbols::program_alias;
        let (mut strong, mut weak) = self.external_definitions();
        if self.target.is_windows() {
            let defines = |n: &str| strong.contains(n) || weak.contains(n);
            let alias = |set: &BTreeSet<String>| -> Vec<String> {
                set.iter()
                    .filter_map(|n| program_alias(n, defines))
                    .collect()
            };
            let (s, w) = (alias(&strong), alias(&weak));
            strong.extend(s);
            weak.extend(w);
        }
        (strong, weak)
    }

    /// Data slots holding a `&&label` address, each paired with the
    /// `ent_pc` of the function the label lives in. The slot needs a
    /// relocation and keeps that function reachable.
    pub(crate) fn label_data_slots(&self) -> impl Iterator<Item = (u64, usize)> + '_ {
        self.bodies.label_data_slots().into_iter()
    }

    /// The binding a data slot naming the function at `ent_pc` is bound to.
    pub(crate) fn bound_trampoline(&self, ent_pc: u64) -> Option<i64> {
        if !self.bind_trampoline_slots {
            return None;
        }
        let at = self.sys_trampolines.iter().find(|t| t.0 == ent_pc)?;
        Some(at.1)
    }

    /// Every `data` byte offset a slot value is written into after the
    /// initializer bytes are staged: link-time addresses within this
    /// unit, extern symbol addresses, function addresses, and `&&label`
    /// slots. The staged bytes under one are a placeholder, so a reader
    /// of `data` must not take them for the object's value.
    pub(crate) fn data_reloc_offsets(&self) -> alloc::vec::Vec<i64> {
        let mut offsets: alloc::vec::Vec<i64> = self
            .data_relocs
            .iter()
            .map(|r| r.data_offset as i64)
            .chain(self.code_relocs.iter().map(|r| r.data_offset as i64))
            .chain(self.extern_data_relocs.iter().map(|r| r.data_offset as i64))
            .chain(self.label_data_slots().map(|(off, _)| off as i64))
            .collect();
        offsets.sort_unstable();
        offsets
    }
}

/// A single local variable or formal parameter belonging to a
/// specific c5-emitted function, captured for DWARF emission.
/// The function is identified by `function_bc_pc` -- the
/// function's `ent_pc`, which the DWARF emitter already uses to
/// find the matching subprogram DIE.
#[derive(Debug, Clone)]
pub struct VariableInfo {
    /// PC of the owning function's entry. Same value
    /// the subprogram-discovery walk in `dwarf::collect_subprograms`
    /// produces, so the DWARF emitter can group variables by
    /// subprogram with a simple equality check.
    pub function_bc_pc: u64,
    /// Source-level identifier (parameter or local name).
    pub name: String,
    /// c5 type tag (`Ty` enum encoded as `i64`). Pointer levels
    /// follow the `+= 2` convention; struct types live in the
    /// `STRUCT_BASE +` band.
    pub type_tag: i64,
    /// Frame-relative slot. `>=2` is an argument (caller pushed
    /// it at `fp + slot*8`); `<0` is a local (the function
    /// allocated it at `fp + slot*8`, with the value negative).
    /// Slots `0..2` are the saved-x29 / saved-x30 area and don't
    /// hold user-visible variables.
    pub fp_slot: i64,
    /// True for arguments (`SymbolClass::Loc` symbols introduced by the
    /// parameter list) so the DWARF emitter picks
    /// `DW_TAG_formal_parameter`; locals get `DW_TAG_variable`.
    pub is_parameter: bool,
    /// Source line of the declaration. Surfaces as `DW_AT_decl_line`
    /// on the matching DIE so `(gdb) info args` / `info locals` can
    /// point at the declaration. Zero when the parser didn't record
    /// a position (archive-reloaded units default here).
    pub decl_line: u32,
    /// Element count of a local array (`int xs[N]`), as `Symbol::array_size`
    /// encodes it: 0 for a non-array, among them a parameter (C99 6.7.5.3p7
    /// adjusts an array parameter to a pointer), and -1 for an array of
    /// unknown or zero length. Drives the `DW_TAG_array_type` description.
    pub array_size: i64,
    /// [`Program::source_files`] index of the declaration's source
    /// file. Surfaces as `DW_AT_decl_file` after mapping to the
    /// DWARF file_names index. Zero is the primary source.
    pub decl_file: u32,
    /// Function-pointer lineage tag (mirrors
    /// `Symbol::fn_ptr_indirection`): 0 for a non-function-pointer,
    /// `n >= 1` for a value that is the function pointer after
    /// `n - 1` dereferences. With `params` and `is_variadic` it gives
    /// the DWARF emitter the prototype to describe, so the DIE names a
    /// pointer to a `DW_TAG_subroutine_type` rather than a pointer to
    /// the return type.
    pub fn_ptr_indirection: i64,
    /// Parameter type tags of the prototype, empty for a
    /// non-function-pointer or one declared without one.
    pub params: Vec<i64>,
    /// True when the prototype ends in `, ...`.
    pub is_variadic: bool,
    /// Mirrors `FnParams::prototyped`.
    pub prototyped: bool,
    /// Dimension list of a multidimensional local array, outermost
    /// first (mirrors `Symbol::array_dims`). Empty for a scalar or a
    /// one-dimensional array, whose extent `array_size` already gives.
    pub array_dims: Vec<i64>,
    /// How the declaration spelled the type; see
    /// `crate::badc_codegen::symbol::DeclSpelling`. Debug info only.
    pub decl_spelling: crate::badc_codegen::symbol::DeclSpelling,
    /// Closing line of the lexical block owning this local in `decl_file`,
    /// or `0` for function-scope bindings.
    pub scope_end_line: u32,
    /// `(ptr_slot, size_slot)` of an object whose storage the frame reaches
    /// through a pointer slot: a variable-length array, an SVE object or an
    /// SVE parameter. The size slot holds the byte count.
    pub vla_slots: Option<(i64, i64)>,
    /// The size slot of `vla_slots` holds the highest index, as for a
    /// Modula-2 open array parameter, passed as a pointer to its first
    /// element, which `type_tag` is the type of.
    pub vla_high: bool,
    /// The remaining highest-index slots of a multidimensional open
    /// array, outermost first after the size slot of `vla_slots`. In a
    /// capture frame the bounds share the pointer's slot and follow the
    /// pointer at successive eight-byte offsets.
    pub vla_extra_high_slots: Box<[i64]>,
    /// Byte offset of the object from the address of `fp_slot`, for an
    /// object packed inside a slot's storage, such as a nested procedure's
    /// capture frame.
    pub slot_offset: u32,
}

impl VariableInfo {
    /// A variable of type `type_tag` at `fp_slot` of the function at
    /// `function_bc_pc`, with no array, function-pointer or source-position
    /// facts.
    pub fn new(
        function_bc_pc: u64,
        name: String,
        type_tag: i64,
        fp_slot: i64,
        is_parameter: bool,
    ) -> Self {
        VariableInfo {
            function_bc_pc,
            name,
            type_tag,
            fp_slot,
            is_parameter,
            decl_line: 0,
            array_size: 0,
            decl_file: 0,
            fn_ptr_indirection: 0,
            params: Vec::new(),
            is_variadic: false,
            prototyped: true,
            array_dims: Vec::new(),
            decl_spelling: crate::badc_codegen::symbol::DeclSpelling::default(),
            scope_end_line: 0,
            vla_slots: None,
            vla_high: false,
            vla_extra_high_slots: Box::default(),
            slot_offset: 0,
        }
    }

    /// Whether `fp_slot` names frame storage of the variable, which the debug
    /// info and the frame layout describe. Slots 0 and 1 are the saved-frame
    /// area: an entry there is an object the frame reaches only through
    /// `vla_slots`.
    pub fn has_frame_slot(&self) -> bool {
        !matches!(self.fp_slot, 0 | 1)
    }
}

// ---- Data-offset surface ----
//
// Each implementation destructures its type without `..`: a new field
// holding a `Program::data` byte offset does not compile until it is
// classified. See [`crate::badc_codegen::layout::DataOffsets`].

use crate::badc_codegen::layout::{DataOffsets, DataRemap, remap_self_u64};

impl DataReloc {
    /// Remap the target only. The slot of a TLS-template relocation is a
    /// `tls_data` offset, which the `data` compaction never moves.
    fn remap_target_offsets(&mut self, r: &dyn DataRemap) {
        // The target follows the object its anchor names: a one-past-the-end
        // target (C99 6.5.6p8) sits on the next object's start, so its own
        // value would track the wrong object.
        let anchor = self.target_anchor as i64;
        if r.in_data(anchor) {
            self.target_offset = r.remap(self.target_offset as i64, anchor).unwrap_or(0) as u64;
            remap_self_u64(&mut self.target_anchor, r);
        } else {
            remap_self_u64(&mut self.target_offset, r);
            self.target_anchor = self.target_offset;
        }
    }
}

impl DataOffsets for DataReloc {
    fn remap_data_offsets(&mut self, r: &dyn DataRemap) {
        let Self {
            data_offset,
            target_offset: _, // remapped by `remap_target_offsets`
            target_anchor: _,
            target_sym: _, // a symbol index
        } = self;
        remap_self_u64(data_offset, r);
        self.remap_target_offsets(r);
    }
}

impl DataOffsets for CodeReloc {
    fn remap_data_offsets(&mut self, r: &dyn DataRemap) {
        let Self {
            data_offset,
            target_ent_pc: _, // code address space
            addend: _,
        } = self;
        remap_self_u64(data_offset, r);
    }
}

impl DataOffsets for ExternDataReloc {
    fn remap_data_offsets(&mut self, r: &dyn DataRemap) {
        let Self {
            data_offset,
            symbol_name: _,
            addend: _, // relative to the target symbol, not to `data`
        } = self;
        remap_self_u64(data_offset, r);
    }
}

impl DataOffsets for Program {
    fn remap_data_offsets(&mut self, r: &dyn DataRemap) {
        let Self {
            target: _,
            strict_align: _,
            data: _, // the bytes the offsets index; the pass replaces them wholesale
            file_asm: _,
            asm_weak_names: _,
            asm_global_names: _,
            asm_definitions: _,
            asm_visibility: _,
            variant_pcs: _,
            asm_unit: _,
            asm_file_names: _,
            asm_idents: _,
            data_align: _, // an alignment, not an offset
            image_align_error: _,
            data_ro_len,
            data_relro_len,
            zero_fill_len,
            data_object_starts,
            const_data_ranges,
            data_pad_ranges,
            data_align_marks,
            entry_pc: _,
            frames: _,
            warnings: _,
            diag_control: _,
            notes: _,
            tls_data: _,      // separate image
            tls_init_size: _, // extent of `tls_data`
            tls_zero_fill_len: _,
            tls_align: _, // an alignment, not an offset
            data_relocs,
            extern_data_relocs,
            code_relocs,
            sys_trampolines: _,       // code address space
            bind_trampoline_slots: _, // a mode
            weak_refs_by_name: _,     // a mode
            interposable_refs: _,     // a mode
            no_plt_calls: _,          // a mode
            fp_contract_fast: _,      // a mode
            tls_data_relocs,
            tls_extern_data_relocs: _, // slot in `tls_data`, target by name
            tls_code_relocs: _,        // slot in `tls_data`, target in code
            exports: _,
            exported_objects: _,
            dylibs: _,
            dllmain_pc: _,
            source_files: _,
            source_path: _,
            dwarf_language: _,
            debug_names: _,
            variables: _, // frame-relative slots
            structs: _,
            quals: _,
            typedefs: _,
            prototypes: _,
            zig_translation: _,
            enums: _,
            entry_name: _,
            entry_pragma: _,
            default_libs: _,
            linker_directives: _,
            auto_includes: _,
            freestanding: _,
            library_fns: _,
            x86_features: _,
            no_fp_regs: _,
            wasm_simd128: _,
            subsystem: _,
            bodies,
            symbols,
            extern_function_imports: _, // code address space
            init_funcs: _,              // code address space
            function_aliases: _,
        } = self;
        // A repack invalidates the region boundaries; the producing pass
        // re-establishes them for the layout it emitted.
        *data_ro_len = 0;
        *data_relro_len = 0;
        *zero_fill_len = 0;
        data_object_starts.retain_mut(|s| match r.remap(*s, *s) {
            Some(_) if !r.in_data(*s) => false,
            Some(new) => {
                *s = new;
                true
            }
            None => false,
        });
        data_pad_ranges.retain_mut(|(lo, hi)| match r.remap_span(*lo, *hi) {
            Some((a, b)) => {
                (*lo, *hi) = (a, b);
                true
            }
            None => false,
        });
        const_data_ranges.retain_mut(|(lo, hi)| match r.remap_span(*lo, *hi) {
            Some((a, b)) => {
                (*lo, *hi) = (a, b);
                true
            }
            None => false,
        });
        data_align_marks.retain_mut(|(off, _)| {
            if !r.in_data(*off) {
                return false;
            }
            match r.remap(*off, *off) {
                Some(new) => {
                    *off = new;
                    true
                }
                None => false,
            }
        });
        for x in data_relocs.iter_mut() {
            x.remap_data_offsets(r);
        }
        for x in extern_data_relocs.iter_mut() {
            x.remap_data_offsets(r);
        }
        for x in code_relocs.iter_mut() {
            x.remap_data_offsets(r);
        }
        for x in tls_data_relocs.iter_mut() {
            x.remap_target_offsets(r);
        }
        for x in symbols.iter_mut() {
            x.remap_data_offsets(r);
        }
        bodies.remap_data_offsets(r);
    }
}

/// One declared dylib plus the bindings that target it. Created
/// by `#pragma dylib(name, "path")`; populated by subsequent
/// `#pragma binding(name::c4_fn, "real_symbol")` directives that
/// reference this dylib through its `name`.
#[derive(Debug, Clone)]
pub struct DylibSpec {
    /// c5-side identifier for this dylib (`libc`, `kernel32`), named by
    /// each binding's `name::c4_fn` left-hand side.
    pub name: String,
    /// Path or loader-search name (`/usr/lib/libSystem.B.dylib`,
    /// `libc.so.6`, `msvcrt.dll`), passed through to the IAT entry /
    /// DT_NEEDED record verbatim.
    ///
    /// Read by tests; the codegen reads the same path through the
    /// `ResolvedDylib` view built during import resolution.
    #[allow(dead_code)]
    pub path: String,
    /// Bindings whose qualifier referenced `Self::name`.
    pub bindings: Vec<Binding>,
    /// The declaration came from a header the compiler ships, so it
    /// states what that header's functions bind through rather than a
    /// dependency of the program: `<math.h>` names libm whether or not
    /// the unit calls one of its functions. Such a library reaches the
    /// image only when an import routes to it. A declaration in the
    /// unit's own source is a load-time dependency and is recorded
    /// whether or not a symbol binds through it, which is how a program
    /// pulls in a library it reaches only by runtime lookup.
    pub own_header: bool,
}

/// One `#pragma binding(dylib::local_name, "real_symbol")` declaration.
/// Owned by the [`DylibSpec`] whose `name` matched the qualifier.
#[derive(Debug, Clone)]
pub struct Binding {
    // The prototype fields below are filled by the parser when it folds
    // a Sys symbol's prototype onto the binding; the preprocessor sees
    // no prototypes and leaves them at their defaults.
    /// The prototype ended with `, ...)`, so the call site needs the
    /// platform's variadic ABI (macOS arm64 stack packing, SysV
    /// `xor eax, eax`).
    pub is_variadic: bool,
    /// The declaration has a parameter type list (C17 6.7.6.3), so a call
    /// to a non-variadic one passes no System V vector-register count.
    pub prototyped: bool,
    /// Fixed (non-variadic) parameter count, meaningful only with
    /// `is_variadic`: AAPCS64 passes those in registers and spills only
    /// the variadic tail.
    pub fixed_args: usize,
    /// Return type, encoded as `Symbol::type_` is, or `None` before a
    /// prototype. The codegen reads it to decide whether a libc return needs
    /// sign- or zero-extension -- the Win64 ABI leaves the upper 32 bits of
    /// RAX undefined for an `int` return, which a 64-bit comparison would
    /// then read.
    pub return_type_tag: Option<i64>,
    /// Per-fixed-parameter type tags, encoded as `return_type_tag` is.
    /// Carried into `ResolvedImport` so the DWARF emitter can type each
    /// PLT trampoline's `DW_TAG_formal_parameter` children.
    pub param_types: Vec<i64>,
    /// c5-side name the source uses (e.g. `printf`).
    pub local_name: String,
    /// Symbol name exported by the dylib. Differs from `local_name` on
    /// macOS (leading `_`) and for Windows aliases (`mprotect` ->
    /// `VirtualProtect`).
    ///
    /// Read by tests; the codegen reads the same string through the
    /// `ResolvedImport` view built during import resolution.
    #[allow(dead_code)]
    pub real_symbol: String,
    /// The `#pragma binding(data <lib>::<name>, "...")` form: a data
    /// object, which resolves to a COPY relocation binding the host's
    /// symbol into the image rather than to a PLT/GOT call slot.
    pub is_data: bool,
}

#[cfg(feature = "linker")]
/// One source, compiled, with the external names it defines.
pub struct Member {
    pub program: Program,
    pub strong: BTreeSet<String>,
    pub weak: BTreeSet<String>,
}

#[cfg(test)]
mod data_offset_tests {
    use super::*;
    use crate::badc_codegen::layout::{DataOffsets, DataRemap};

    /// Shifts every offset by a fixed amount so a field the surface does
    /// not reach stays at its original value and is visible as such.
    struct ShiftBy(i64);

    impl DataRemap for ShiftBy {
        fn in_data(&self, off: i64) -> bool {
            (0..1024).contains(&off)
        }
        fn remap(&self, off: i64, _anchor: i64) -> Option<i64> {
            Some(off + self.0)
        }
        fn remap_span(&self, lo: i64, hi: i64) -> Option<(i64, i64)> {
            Some((lo + self.0, hi + self.0))
        }
    }

    fn seeded() -> Program {
        let mut p = Program::empty(crate::badc_codegen::Target::host());
        p.data = alloc::vec![0u8; 1024];
        p.data_object_starts = alloc::vec![16];
        p.data_pad_ranges = alloc::vec![(24, 32)];
        p.data_align_marks = alloc::vec![(40, 16)];
        p.data_relocs = alloc::vec![DataReloc {
            data_offset: 48,
            target_offset: 56,
            target_anchor: 56,
            target_sym: None,
        }];
        p.code_relocs = alloc::vec![CodeReloc {
            data_offset: 64,
            target_ent_pc: 0,
            addend: 0,
        }];
        p.extern_data_relocs = alloc::vec![ExternDataReloc {
            data_offset: 72,
            symbol_name: alloc::string::String::from("x"),
            addend: 0,
        }];
        let mut sym = crate::badc_codegen::symbol::Symbol {
            class: crate::badc_codegen::symbol::SymbolClass::Glo as i64,
            val: 80,
            defined_here: true,
            ..Default::default()
        };
        sym.name = alloc::string::String::from("g");
        p.symbols = alloc::vec![sym];
        let with_imm = |off: i64| crate::badc_codegen::ir::FunctionSsa {
            insts: alloc::vec![crate::badc_codegen::ir::Inst::ImmData(off)].into(),
            ..Default::default()
        };
        p.bodies = crate::badc_codegen::ssa::bodies::Bodies::new(
            crate::badc_codegen::ssa::bodies::SsaBodies(alloc::vec![with_imm(88), with_imm(96)]),
        );
        p
    }

    /// Every field of `Program` that stores a `.data` byte offset is
    /// reached by the offset surface. A field dropped from an
    /// implementation's destructuring -- or reached through a `..` that
    /// skips it -- leaves its offset at the pre-compaction value, which
    /// this test reports as an un-shifted offset.
    #[test]
    fn every_offset_bearing_field_is_remapped() {
        let mut p = seeded();
        p.remap_data_offsets(&ShiftBy(1000));
        assert_eq!(
            p.data_object_starts,
            alloc::vec![1016],
            "data_object_starts"
        );
        assert_eq!(
            p.data_pad_ranges,
            alloc::vec![(1024, 1032)],
            "data_pad_ranges"
        );
        assert_eq!(
            p.data_align_marks,
            alloc::vec![(1040, 16)],
            "data_align_marks"
        );
        assert_eq!(
            p.data_relocs[0].data_offset, 1048,
            "data_relocs.data_offset"
        );
        assert_eq!(
            p.data_relocs[0].target_offset, 1056,
            "data_relocs.target_offset"
        );
        assert_eq!(
            p.data_relocs[0].target_anchor, 1056,
            "data_relocs.target_anchor"
        );
        assert_eq!(
            p.code_relocs[0].data_offset, 1064,
            "code_relocs.data_offset"
        );
        assert_eq!(
            p.extern_data_relocs[0].data_offset, 1072,
            "extern_data_relocs.data_offset"
        );
        assert_eq!(p.symbols[0].val, 1080, "symbols[].val");
        let imm_data = |f: &crate::badc_codegen::ir::FunctionSsa| match f.insts[0] {
            crate::badc_codegen::ir::Inst::ImmData(off) => off,
            _ => panic!("expected ImmData"),
        };
        let funcs = crate::badc_codegen::ssa::bodies::prebuilt(&p);
        assert_eq!(imm_data(&funcs[0]), 1088, "bodies Inst::ImmData");
        assert_eq!(imm_data(&funcs[1]), 1096, "bodies Inst::ImmData");
    }

    struct DropAll;

    impl DataRemap for DropAll {
        fn in_data(&self, off: i64) -> bool {
            (0..1024).contains(&off)
        }
        fn remap(&self, _off: i64, _anchor: i64) -> Option<i64> {
            None
        }
        fn remap_span(&self, _lo: i64, _hi: i64) -> Option<(i64, i64)> {
            None
        }
    }

    #[test]
    fn a_body_drops_its_references_to_a_dropped_object() {
        use crate::badc_codegen::ir::{FunctionSsa, Inst, LabelDataReloc};
        let mut f = FunctionSsa {
            insts: alloc::vec![Inst::ImmData(88), Inst::ImmData(96)].into(),
            label_data_relocs: alloc::vec![LabelDataReloc {
                data_offset: 104,
                block: 0,
            }]
            .into(),
            ..Default::default()
        };
        f.remap_data_offsets(&DropAll);
        assert!(
            matches!(f.insts[..], [Inst::Imm(0), Inst::Imm(0)]),
            "{:?}",
            f.insts
        );
        assert!(f.label_data_relocs.is_empty());
    }

    /// A `_Thread_local` symbol's `val` indexes the TLS image, and a
    /// function symbol's is an `ent_pc`; neither is a `.data` offset.
    #[test]
    fn non_data_symbol_values_are_left_alone() {
        let mut p = seeded();
        p.symbols[0].is_thread_local = true;
        let mut fun = crate::badc_codegen::symbol::Symbol {
            class: crate::badc_codegen::symbol::SymbolClass::Fun as i64,
            val: 90,
            defined_here: true,
            ..Default::default()
        };
        fun.name = alloc::string::String::from("f");
        p.symbols.push(fun);
        p.remap_data_offsets(&ShiftBy(1000));
        assert_eq!(p.symbols[0].val, 80, "TLS offset must not move");
        assert_eq!(p.symbols[1].val, 90, "ent_pc must not move");
    }
}
