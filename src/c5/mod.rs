mod aarch64_isa;
mod aarch64_simd;
mod aarch64_sve;
pub(crate) mod asm;
mod ast;
mod attr;
pub mod bigint;
pub(crate) mod codegen;
pub(crate) mod compiler;
#[cfg(any(
    feature = "modula2",
    feature = "hare",
    feature = "c3",
    feature = "zig",
    feature = "fortran"
))]
pub(crate) mod debug_info;
mod depfile;
pub mod diag;
mod error;
pub(crate) mod headers;
mod host;
mod ident;
pub(crate) mod ir;
mod irgen;
pub(crate) mod joined;
pub(crate) mod layout;
mod lexer;
mod line_marker;
#[cfg(feature = "linker")]
pub(crate) mod linker;
pub mod lz;
pub(crate) mod mach_o_name;
mod ms_intrinsic;
pub(crate) mod object;
pub(crate) mod op;
#[cfg(feature = "std")]
mod output_file;
pub(crate) mod preprocessor;
#[cfg(feature = "zig")]
pub use preprocessor::aro;
#[cfg(feature = "std")]
mod jobserver;
pub(crate) mod program;

mod segment_pragma;
mod simd;
pub mod softfloat;
pub(crate) mod softfp;
pub(crate) mod symbol;
pub(crate) mod target;
pub(crate) mod threads;
pub(crate) mod token;
pub(crate) mod types;
mod vm;
mod wasm_simd;
mod x86_isa;
mod x86_simd;

#[cfg(test)]
mod tests;

// Public surface of the c5 module. The `#[allow(unused_imports)]` covers
// re-exports that aren't reached from `main.rs` (only from tests, which
// resolve through the inner module path) -- they are still part of the
// intended public API.
#[cfg(feature = "native-emit")]
pub use crate::emit::{
    emit_native, emit_native_reporting, emit_native_with_options, emit_native_with_options_owned,
};
pub(crate) use ast::expr_depth_limit;
pub use ast::fit_expr_depth_to_stack;
#[cfg(feature = "std")]
pub use jobserver::use_jobserver;
#[cfg(all(
    test,
    feature = "debuginfo",
    any(feature = "modula2", feature = "hare")
))]
pub(crate) use object::debug_model;
#[cfg(all(test, feature = "debuginfo"))]
pub(crate) use object::dwarf_read::elf_debug_info;
pub use object::elf_class::ElfClass;
#[cfg(feature = "native-emit")]
pub use object::pe_rsrc::is_res as is_resource_file;
pub use object::{DWARF_FORMAT_BITS, DWARF_VERSION};
#[allow(unused_imports)]
#[cfg(feature = "native-emit")]
pub use object::{NativeEmit, NativeImage};
pub use threads::{LentThreads, set_backend_threads, set_thread_budget, set_worker_stack};
pub use {
    aarch64_isa::{Aarch64ExtError, Aarch64Features},
    codegen::{
        BuildId, CExport, DEFAULT_SSP_BUFFER_SIZE, ElfImageOptions, ExecForm, FixedReg, FixedRegs,
        GuardSeg, GuardSymbol, Hardening, IndirectBranch, JitModule, JitProcess, MachOImageOptions,
        NativeOptions, OutputKind, PatchableEntry, PeImageOptions, Profiling,
        SYSV_TLS_GUARD_OFFSET, StackGuard, StackProtect, StackProtector, fixed_register,
        host_environment, stack_guard_sysreg,
    },
    compiler::{
        AUTO_VAR_INIT_PATTERN_BYTE, AutoVarInit, CStd, CompileOptions, Compiler, FpContract,
        InlineStringOps, LaxVectors, Preprocessed,
        sanitize::{Check as SanitizerCheck, Sanitize},
    },
    depfile::{escape as dep_escape, prerequisites as dep_prerequisites, render as dep_render},
    error::C5Error,
    headers::{TargetSet, embedded_headers},
    host::{FileStat, Host, HostCall, OpenHow, Overwrite, StatOf},
    lexer::{PredefinedKind, PredefinedSymbol, predefined_symbols},
    mach_o_name::name as mach_o_symbol_name,
    preprocessor::{IncludeOrigin, IncludeRecord, IncludeStatus},
    program::{AutoInclude, Program, SymVisibility, VariableInfo},
    target::{BinaryFormat, CodeModel, Target},
    types::{StructDef, StructField},
    vm::{
        DebugStop, DebugVar, ExpandRef, FrameVariables, ResolvedBreakpoint, SourceLoc,
        StackFrameInfo, StepMode, StopReason, Trace, Vm, VmDebugger, VmMemory, VmSession, VmStep,
        vm_arg_f32, vm_arg_f64, vm_ret_f32, vm_ret_f64,
    },
    x86_isa::{X86ExtOption, X86Features},
};

#[cfg(feature = "std")]
pub use host::StdHost;
#[cfg(feature = "std")]
pub use output_file::write_output_file;

pub use crate::execute::{jit_load, jit_run, jit_run_with_options};
#[cfg(feature = "linker")]
pub use crate::execute::{jit_load_process, jit_run_with_sources};
#[cfg(feature = "linker")]
pub use crate::runtime::{
    CRT_INTERPOSERS, EntryShape, RUNTIME_ENTRY, RuntimeVariant, embedded_compiler_rt,
    embedded_libc, embedded_runtime, embedded_source_label, embedded_unit_options,
};
#[cfg(feature = "linker")]
pub use crate::runtime::{
    OnDemandSources, RuntimeSet, SOURCE_FINGERPRINT, c_library_table, embedded_runtime_set,
    generate_runtime_set, library_bindings, runtime_variants, source_definitions,
};
#[cfg(feature = "linker")]
pub use crate::runtime::{RuntimeAbi, bind_runtime_entry, runtime_emit_options};
#[cfg(all(feature = "linker", feature = "target-wasm"))]
pub use crate::runtime::{link_wasm_items, link_wasm_objects};
pub use codegen::{AllocationStats, allocation_stats};
#[cfg(all(feature = "linker", feature = "std"))]
#[allow(unused_imports)]
pub use linker::{
    ArchiveInclusion, DataImportSlots, EtRel, ExportForm, ImageOptions, LdsEmit, LdsObject,
    LdsOptions, LdsResult, LinkOptions, LinkerScript, MergedNative, MergedSymbol, NativeMachine,
    NativeObject, NativeReloc, NativeSymSection, NativeSymbol, OrphanHandling, PendingImportReloc,
    PltTrampoline, Preemption, RelinkOptions, SectionContribution, SectionMap, SharedInput,
    SharedLibrary, TargetCLibrary, ZKeyword, ZKeywords, ZSupport, c_library_part, copy_candidates,
    delay_load_root, detect_binary_format, emit_aarch64_plt, emit_plt_for, emit_x86_64_plt,
    import_libraries, is_arm64x_native_member, is_coff_import_member, is_coff_object,
    is_elf_object, is_mach_o_dylib, is_mach_o_fat, is_mach_o_object, is_native_object, is_pe_dll,
    is_tbd, link_native_objects, link_native_objects_with, link_native_objects_with_options,
    link_native_objects_with_shared_libs, link_relocatable, link_resolves_symbol, link_with_script,
    mach_o_archive_symbols, mach_o_fat_slice, map_concurrently, module_definition, parse_et_rel,
    parse_import_member, parse_lds_object, parse_linker_script, parse_mach_o_dylib,
    parse_mach_o_loader, parse_native_elf, parse_native_mach_o, parse_native_object,
    parse_native_object_for, parse_pe_dll, parse_shared_library, parse_tbd, parse_z_keyword,
    pe_link_supplies_tls_support, render_link_map, resolve_exec_stack, system_dll,
    traditional_imports, write_executable_elf64, write_import_library, write_native_image_and_pdb,
    write_native_image_from_merged, write_native_image_from_merged_ex,
};
#[cfg(feature = "linker")]
#[allow(unused_imports)]
pub use linker::{
    ArchiveMember, IndexedArchive, elf_archive_symbols, is_arm64x_archive, read_archive,
    rescan_members, write_archive,
};
#[cfg(all(feature = "linker", feature = "std", feature = "target-wasm"))]
#[allow(unused_imports)]
pub use linker::{
    WasmArchiveMember, WasmIndexTypes, WasmLinkItem, WasmLinkOptions, WasmObjDataSeg,
    WasmObjExport, WasmObjFunc, WasmObjImport, WasmObject, is_wasm_binary, is_wasm_object,
    parse_wasm_object, wasm_archive_symbols, wasm_index_types,
};
#[cfg(all(feature = "linker", feature = "std"))]
#[allow(unused_imports)]
pub use linker::{is_ld_invocation, ld_identity, os_error_text, run_ld, script_unreadable};
#[cfg(all(feature = "linker", feature = "std"))]
#[allow(unused_imports)]
pub use linker::{read_archive_at, read_indexed_archive_at};
#[cfg(feature = "linker")]
pub use object::crt_defined::alias_program_definitions as alias_crt_definitions;
pub use object::crt_defined::program_alias as crt_program_alias;
#[cfg(feature = "linker")]
pub use program::{Binding, DylibSpec};
#[cfg(feature = "linker")]
pub use symbol::Linkage;
#[cfg(feature = "linker")]
pub use target::Subsystem;

/// `len` zero bytes, their pages untouched, or `None` where the allocation
/// fails: `vec![0; len]` ends the process there.
pub(crate) fn zeroed_bytes(len: usize) -> Option<alloc::vec::Vec<u8>> {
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
pub(crate) const CODE_BASE: usize = 0x2000_0000;

/// The bytes above [`CODE_BASE`] that code addresses take; no data object,
/// heap block included, lies in them.
pub(crate) const CODE_WINDOW: usize = 1 << 20;
