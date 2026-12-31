//! Object and image writers, linker, archiver, in-process JIT, and SSA VM.
//! The runtime provider supplies the programs and library bindings used
//! for on-demand linking.

pub mod debug_info;
pub mod host;
pub mod jit;
pub mod joined;
#[cfg(feature = "linker")]
pub mod linker;
pub mod object;
#[cfg(feature = "std")]
pub mod output_file;
pub mod vm;

/// The sources the caller chooses for a run. Another consumer can enable
/// this crate's linker without enabling the calling driver's runtime.
#[cfg(feature = "linker")]
pub type RunSources<'a> = Option<&'a dyn linker::on_demand::RuntimeSources>;
#[cfg(not(feature = "linker"))]
pub type RunSources<'a> = Option<&'a core::convert::Infallible>;

#[cfg(any(feature = "std", test))]
pub use host::StdHost;
pub use host::{FileStat, Host, HostCall, OpenHow, Overwrite, StatOf};
#[cfg(all(test, feature = "std", feature = "headers"))]
pub(crate) use jit::DATA_AT;
#[cfg(all(test, feature = "std"))]
pub(crate) use jit::FAIL_ONCE_PLACED;
#[cfg(all(test, feature = "std", windows))]
pub(crate) use jit::RELEASE_WAITS;
pub use jit::{JitModule, JitProcess, host_environment};
pub use object::crt_defined::program_alias as crt_program_alias;
#[cfg(all(test, feature = "debuginfo"))]
#[allow(unused_imports)]
pub(crate) use object::debug_model;
#[cfg(all(test, feature = "debuginfo"))]
pub(crate) use object::dwarf_read::elf_debug_info;
#[cfg(feature = "native-emit")]
pub use object::pe_rsrc::is_res as is_resource_file;
pub use object::{DWARF_FORMAT_BITS, DWARF_VERSION};
#[cfg(feature = "native-emit")]
pub use object::{NativeEmit, NativeImage};
#[cfg(feature = "std")]
pub use output_file::write_output_file;
pub use vm::{
    DebugStop, DebugVar, ExpandRef, FrameVariables, ResolvedBreakpoint, SourceLoc, StackFrameInfo,
    StepMode, StopReason, Trace, VmMemory, VmSession, VmStep, vm_arg_f32, vm_arg_f64, vm_ret_f32,
    vm_ret_f64,
};

#[cfg(all(feature = "linker", feature = "std"))]
pub use linker::{
    ArchiveInclusion, DataImportSlots, EtRel, ExportForm, ImageOptions, LdsEmit, LdsObject,
    LdsOptions, LdsResult, LinkOptions, LinkerScript, MergedNative, MergedSymbol, NativeMachine,
    NativeObject, NativeReloc, NativeSymSection, NativeSymbol, OrphanHandling, PendingImportReloc,
    PltTrampoline, Preemption, RelinkOptions, SectionContribution, SectionMap, SharedInput,
    SharedLibrary, ZKeyword, ZKeywords, ZSupport, c_library_part, copy_candidates, delay_load_root,
    detect_binary_format, emit_aarch64_plt, emit_plt_for, emit_x86_64_plt, has_objc_code,
    import_libraries, is_arm64x_native_member, is_coff_import_member, is_coff_object,
    is_elf_object, is_mach_o_dylib, is_mach_o_fat, is_mach_o_object, is_native_object, is_pe_dll,
    is_tbd, link_native_objects, link_native_objects_with, link_native_objects_with_options,
    link_native_objects_with_shared_libs, link_relocatable, link_resolves_symbol, link_with_script,
    mach_o_archive_symbols, mach_o_fat_slice, map_concurrently, module_definition, parse_et_rel,
    parse_import_member, parse_lds_object, parse_linker_script, parse_mach_o_dylib,
    parse_mach_o_loader, parse_native_elf, parse_native_mach_o, parse_native_object,
    parse_native_object_for, parse_pe_dll, parse_shared_library, parse_tbd,
    parse_tbd_with_reexports, parse_z_keyword, pe_link_supplies_tls_support, render_link_map,
    resolve_exec_stack, system_dll, traditional_imports, write_executable_elf64,
    write_import_library, write_native_image_and_pdb, write_native_image_from_merged,
    write_native_image_from_merged_ex,
};
#[cfg(feature = "linker")]
pub use linker::{
    ArchiveMember, IndexedArchive, elf_archive_symbols, is_arm64x_archive, read_archive,
    rescan_members, write_archive,
};
#[cfg(all(feature = "linker", feature = "std", feature = "target-wasm"))]
pub use linker::{
    WasmArchiveMember, WasmIndexTypes, WasmLinkItem, WasmLinkOptions, WasmLinked, WasmObjDataSeg,
    WasmObjExport, WasmObjFunc, WasmObjImport, WasmObject, is_wasm_binary, is_wasm_object,
    parse_wasm_object, wasm_archive_symbols, wasm_index_types,
};
#[cfg(all(feature = "linker", feature = "std"))]
pub use linker::{is_ld_invocation, ld_identity, os_error_text, run_ld, script_unreadable};
#[cfg(all(feature = "linker", feature = "std"))]
pub use linker::{read_archive_at, read_indexed_archive_at};
#[cfg(feature = "linker")]
pub use object::crt_defined::alias_program_definitions as alias_crt_definitions;
