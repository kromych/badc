//! badc -- compilers for C, C3, Fortran, Hare, Modula-2, and Zig that
//! share an SSA optimizer, an assembler, a linker, an in-process JIT, and
//! an SSA interpreter. The code generators write ELF, PE32+, and Mach-O
//! images for x86-64 and ARM64 and WebAssembly modules for 32- and 64-bit
//! targets, freestanding or with WASI Preview 1. The `full` feature includes
//! the C frontend and all targets. Enable `c3`, `fortran`, `hare`, `modula2`,
//! or `zig` for the other frontends.
//!
//! For C, `Compiler::new(source).compile()` returns a [`Program`].
//! [`emit_native`] / [`emit_native_with_options`] lower it to bytes
//! you can write to disk; [`jit_run`] / [`jit_run_with_options`]
//! load and execute it in-process; `Vm::new(program).run()` ([`Vm`])
//! interprets the pre-lifted SSA functions under a
//! pointer-tracking runtime. [`NativeOptions::with_optimize`]
//! runs the SSA optimizer under the native and JIT paths.
//!
//! ## no_std
//!
//! Build the library with `--no-default-features` to drop `std`. In
//! that mode the [`StdHost`] adapter -- file IO, env vars, real
//! stdin/stdout -- goes with it; consumers wire up their own [`Host`]
//! and construct the VM with `Vm::with_host(program, my_host)`.
//! Everything else -- lexer, compiler, VM dispatch, pointer tracking,
//! mprotect, optimizer -- runs on `extern crate alloc`.

#![cfg_attr(not(feature = "std"), no_std)]
// A build without a feature of `full` gates out the users of code it
// still compiles: the writers' support without `native-emit`, the link's
// without `linker`, the emitter for the other architecture without its
// `target-*`. Those are deliberate slim builds, so they allow the dead
// code rather than gate each item; the `full` build keeps the lint.
#![cfg_attr(not(feature = "full"), allow(dead_code))]
// `+` and `-` at the start of a doc-comment line are heavy-use
// markdown bullets in this codebase's narrative comments
// (declarator / parser shapes, ABI option-bit lists). Rust 1.95
// started flagging them as "list item without indentation" /
// "overindented". The intent is paragraphs, not lists; silencing
// the lint at the crate root is less invasive than rewriting
// every comment.
#![allow(clippy::doc_lazy_continuation, clippy::doc_overindented_list_items)]

extern crate alloc;

// The one-line identification and the GNU dialect version it
// embeds are macros so `concat!`, which takes literals only, can
// build the consts below from a single spelling of each.
macro_rules! gnu_compat_version {
    () => {
        "4.3.0"
    };
}
macro_rules! version_line_with {
    ($($tail:expr),*) => {
        concat!(
            "badc ",
            env!("CARGO_PKG_VERSION"),
            " (gcc-compatible, GNU C ",
            gnu_compat_version!(),
            $($tail,)*
            ")"
        )
    };
}
macro_rules! version_line {
    () => {
        version_line_with!()
    };
}

/// GNU C dialect version claimed under `--gnu`: the preprocessor
/// derives `__GNUC__` / `__GNUC_MINOR__` / `__GNUC_PATCHLEVEL__`
/// and `__VERSION__` from it, and [`VERSION_LINE`] states it, so
/// the claim cannot drift between the macros and the banner. See
/// `Preprocessor::enable_gnu` for what backs the value and what
/// bounds it.
pub const GNU_COMPAT_VERSION: &str = gnu_compat_version!();

/// One-line compiler identification: name, release version, the
/// gcc-compatibility statement, and the commit the compiler was
/// built from where its source named one, in the family style of
/// `gcc (GCC) 14.2.0` / `clang version 19.0.0`. This is the first
/// line of `--version`, so a build that keeps `head -n1` of
/// `$(CC) --version` as its compiler's name in what it produces
/// records which compiler build produced it, not merely which release.
///
/// This is deliberately not [`OUTPUT_MARKER`]. The commit belongs
/// in what identifies the compiler to a person or a build system;
/// it must not reach emitted objects, whose bytes have to be a
/// function of the source, flags and target alone.
#[cfg(badc_git_commit)]
pub const VERSION_LINE: &str = version_line_with!(", git ", env!("BADC_GIT_ID"));

/// As above, for a build whose source named no commit.
#[cfg(not(badc_git_commit))]
pub const VERSION_LINE: &str = version_line!();

/// Compiler identification reported by `--version`:
/// [`VERSION_LINE`] followed by the git commit / branch / remote
/// captured by `build.rs` at the time badc itself was built, so
/// the human invoking the tool can see exactly which checkout it
/// came from.
///
/// The git tail is NOT baked into emitted binaries: the fields
/// vary with the build environment (a git checkout yields a hash;
/// an exported tree yields `unknown`) and change on every commit,
/// which would make the compiler's output depend on where badc
/// was built. Output carries the reproducible [`OUTPUT_MARKER`]
/// instead.
#[cfg(badc_git)]
pub const BUILD_INFO: &str = concat!(
    version_line_with!(", git ", env!("BADC_GIT_ID")),
    "\n        commit ",
    env!("BADC_GIT_COMMIT"),
    "\n        branch ",
    env!("BADC_GIT_BRANCH"),
    "\n        remote ",
    env!("BADC_GIT_REMOTE")
);

/// Built outside a checkout -- an exported tree, a crates.io
/// package -- so there is no provenance to report and the
/// identification is the version line alone.
#[cfg(not(badc_git))]
pub const BUILD_INFO: &str = VERSION_LINE;

/// Compiler-identification marker carried by every emitted
/// binary: appended to the code-section tail of final images so a
/// `strings` scan reveals the producer, and stored as the
/// `.comment` section of relocatable ELF objects, where a producer
/// records its version.
///
/// The marker is the release version only, never the git commit /
/// branch / remote -- so it is not [`VERSION_LINE`], which does
/// name the commit. The compiler's output must be reproducible:
/// the same source, flags, and target must yield identical bytes
/// regardless of where or from which checkout badc was built, and
/// the git fields vary with exactly that.
pub const OUTPUT_MARKER: &str = version_line!();

#[cfg(feature = "c3")]
pub mod c3;
pub mod c5;
#[cfg(feature = "native-emit")]
mod emit;
mod execute;
#[cfg(feature = "fortran")]
pub mod fortran;
#[cfg(feature = "hare")]
pub mod hare;
pub mod hash;
#[cfg(feature = "modula2")]
pub mod m2;
pub mod math;
#[cfg(feature = "linker")]
mod runtime;
#[cfg(feature = "zig")]
pub mod zig;

pub use c5::diag;

#[cfg(feature = "std")]
pub use c5::use_jobserver;
#[allow(unused_imports)]
pub use c5::{
    AUTO_VAR_INIT_PATTERN_BYTE, Aarch64ExtError, Aarch64Features, AllocationStats, AutoInclude,
    AutoVarInit, BinaryFormat, BuildId, C5Error, CExport, CStd, CodeModel, CompileOptions,
    Compiler, DEFAULT_SSP_BUFFER_SIZE, DWARF_FORMAT_BITS, DWARF_VERSION, DebugStop, DebugVar,
    ElfClass, ElfImageOptions, ExecForm, ExpandRef, FixedReg, FixedRegs, FpContract,
    FrameVariables, GuardSeg, GuardSymbol, Hardening, Host, HostCall, IncludeOrigin, IncludeRecord,
    IncludeStatus, IndirectBranch, InlineStringOps, JitModule, JitProcess, LaxVectors, LentThreads,
    MachOImageOptions, NativeOptions, OpenHow, OutputKind, Overwrite, PatchableEntry,
    PeImageOptions, PredefinedKind, PredefinedSymbol, Preprocessed, Profiling, Program,
    ResolvedBreakpoint, SYSV_TLS_GUARD_OFFSET, Sanitize, SanitizerCheck, SourceLoc, StackFrameInfo,
    StackGuard, StackProtect, StackProtector, StepMode, StopReason, StructDef, SymVisibility,
    Target, TargetSet, Trace, VariableInfo, Vm, VmDebugger, VmMemory, VmSession, VmStep,
    X86ExtOption, X86Features, allocation_stats, dep_escape, dep_prerequisites, dep_render,
    embedded_headers, fit_expr_depth_to_stack, fixed_register, host_environment, jit_load, jit_run,
    jit_run_with_options, mach_o_symbol_name, predefined_symbols, set_backend_threads,
    set_thread_budget, set_worker_stack, stack_guard_sysreg, vm_arg_f32, vm_arg_f64, vm_ret_f32,
    vm_ret_f64,
};
#[cfg(feature = "native-emit")]
pub use c5::{
    NativeEmit, NativeImage, emit_native, emit_native_reporting, emit_native_with_options,
    emit_native_with_options_owned,
};

#[cfg(feature = "std")]
pub use c5::{StdHost, crt_program_alias, write_output_file};

#[cfg(feature = "linker")]
pub use c5::is_resource_file;
#[cfg(feature = "linker")]
pub use c5::{
    ArchiveMember, Binding, CRT_INTERPOSERS, DylibSpec, EntryShape, IndexedArchive, Linkage,
    RUNTIME_ENTRY, RuntimeVariant, Subsystem, alias_crt_definitions, elf_archive_symbols,
    embedded_compiler_rt, embedded_libc, embedded_runtime, embedded_source_label,
    embedded_unit_options, is_arm64x_archive, jit_load_process, jit_run_with_sources, read_archive,
    rescan_members, write_archive,
};

#[cfg(all(feature = "linker", feature = "std"))]
pub use c5::{
    ArchiveInclusion, DataImportSlots, EtRel, ExportForm, ImageOptions, LdsEmit, LdsObject,
    LdsOptions, LdsResult, LinkOptions, LinkerScript, MergedNative, MergedSymbol, NativeMachine,
    NativeObject, NativeReloc, NativeSymSection, NativeSymbol, OnDemandSources, OrphanHandling,
    PendingImportReloc, PltTrampoline, Preemption, RelinkOptions, SectionContribution, SectionMap,
    SharedInput, SharedLibrary, TargetCLibrary, ZKeyword, ZKeywords, ZSupport, c_library_part,
    c_library_table, copy_candidates, delay_load_root, detect_binary_format, emit_aarch64_plt,
    emit_plt_for, emit_x86_64_plt, import_libraries, is_arm64x_native_member,
    is_coff_import_member, is_coff_object, is_elf_object, is_ld_invocation, is_mach_o_dylib,
    is_mach_o_fat, is_mach_o_object, is_native_object, is_pe_dll, is_tbd, ld_identity,
    library_bindings, link_native_objects, link_native_objects_with,
    link_native_objects_with_options, link_native_objects_with_shared_libs, link_relocatable,
    link_resolves_symbol, link_with_script, mach_o_archive_symbols, mach_o_fat_slice,
    map_concurrently, module_definition, os_error_text, parse_et_rel, parse_import_member,
    parse_lds_object, parse_linker_script, parse_mach_o_dylib, parse_mach_o_loader,
    parse_native_elf, parse_native_mach_o, parse_native_object, parse_native_object_for,
    parse_pe_dll, parse_shared_library, parse_tbd, parse_z_keyword, pe_link_supplies_tls_support,
    read_archive_at, read_indexed_archive_at, render_link_map, resolve_exec_stack, run_ld,
    script_unreadable, source_definitions, system_dll, traditional_imports, write_executable_elf64,
    write_import_library, write_native_image_and_pdb, write_native_image_from_merged,
    write_native_image_from_merged_ex,
};
#[cfg(feature = "linker")]
pub use c5::{
    RuntimeAbi, RuntimeSet, SOURCE_FINGERPRINT, bind_runtime_entry, embedded_runtime_set,
    generate_runtime_set, runtime_emit_options, runtime_variants,
};
#[cfg(all(feature = "linker", feature = "std", feature = "target-wasm"))]
pub use c5::{
    WasmArchiveMember, WasmIndexTypes, WasmLinkItem, WasmLinkOptions, WasmObjDataSeg,
    WasmObjExport, WasmObjFunc, WasmObjImport, WasmObject, is_wasm_binary, is_wasm_object,
    link_wasm_items, link_wasm_objects, parse_wasm_object, wasm_archive_symbols, wasm_index_types,
};
