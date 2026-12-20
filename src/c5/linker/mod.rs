//! Native object linker.
//!
//! Gated behind the `full` feature; absent it the lib has no way
//! to write or read object / archive files and `Compiler`'s
//! single-TU compile-to-`Program` shape is the only path.
//!
//! ## Pipeline
//!
//! ```text
//!   foo.c, bar.c
//!      |  Compiler::compile + emit_native (OutputKind::Relocatable)
//!      v
//!   foo.o, bar.o    (ELF64 ET_REL; a `.note.badc` carries dylib
//!                    routing, exports, and TLS metadata)
//!                                                  |
//!                  archive::write_archive ---> libbaz.a
//!   foo.o, bar.o, libbaz.a, plus -l/-L paths
//!      |  parse_native_object (ELF / Mach-O / COFF)
//!      |    -> link_native_objects -> emit_*_plt
//!      v
//!   MergedNative  ->  write_native_image_from_merged
//!      v
//!   ELF / Mach-O / PE executable or shared library
//! ```
//!
//! `link_native_objects` pulls archive members on demand (a member
//! is included iff one of its defined symbols satisfies a still-
//! unresolved reference), concatenates the `.text` / `.data` /
//! `.tdata` sections with per-unit offsets, resolves cross-unit
//! relocations by symbol name, and dedupes the dylib / binding /
//! export tables. `write_native_image_from_merged` lays out the
//! container, the PLT, the dynamic-symbol tables, PT_TLS / the PE
//! TLS directory / Mach-O TLV descriptors, and the merged DWARF.

mod archive;
#[cfg(feature = "std")]
pub(crate) mod attributes;
#[cfg(feature = "std")]
pub(crate) mod coff_object;
#[cfg(feature = "std")]
pub(crate) mod comdat;
#[cfg(feature = "std")]
pub(crate) mod default_script;
#[cfg(feature = "std")]
pub(crate) mod dynamic;
pub(crate) mod elf_rel;
pub(crate) mod erratum;
#[cfg(feature = "std")]
pub(crate) mod gnu_property;

mod delay_load;
mod got_relax;
#[cfg(feature = "std")]
mod image;
#[cfg(feature = "std")]
mod implib;
mod import_routes;
mod import_slots;
pub(crate) mod ld_driver;
#[cfg(feature = "std")]
pub(crate) mod lds;
#[cfg(feature = "std")]
pub(crate) mod lds_link;
#[cfg(feature = "std")]
pub(crate) mod link;
#[cfg(feature = "std")]
pub(crate) mod mach_o_object;
#[cfg(feature = "std")]
pub(crate) mod mach_o_shared;
#[cfg(feature = "std")]
pub(crate) mod map;
#[cfg(feature = "std")]
pub(crate) mod object;
#[cfg(feature = "std")]
pub(crate) mod on_demand;
#[cfg(feature = "std")]
mod pool_index;
#[cfg(feature = "std")]
pub(crate) mod relocatable;
#[cfg(feature = "std")]
mod section_groups;
#[cfg(feature = "std")]
mod synth_build;
#[cfg(feature = "std")]
pub(crate) mod system_dlls;
#[cfg(feature = "std")]
pub(crate) mod target_libc;
pub(crate) mod thunks;
#[cfg(feature = "std")]
mod tls_relax;
#[cfg(all(feature = "std", feature = "target-wasm"))]
pub(crate) mod wasm_link;
#[cfg(all(feature = "std", feature = "target-wasm"))]
pub(crate) mod wasm_object;
pub(crate) mod zkeyword;

/// A link failure that is badc's own: an invariant the linker relies on
/// did not hold. `module` prefixes the message with the module's name.
/// A property of an input belongs to [`link_err`], under malformed-input
/// for what the reader cannot make sense of and unsupported for a
/// well-formed construct it does not implement.
pub(crate) fn internal_err(module: &str, msg: &str) -> crate::c5::error::C5Error {
    crate::c5::error::C5Error::internal(tagged(module, msg))
}

/// A link failure in the user's inputs or command line, under the row
/// `code` names.
pub(crate) fn link_err(
    code: crate::c5::diag::Code,
    module: &str,
    msg: &str,
) -> crate::c5::error::C5Error {
    crate::c5::error::C5Error::hard(code, tagged(module, msg))
}

fn tagged(module: &str, msg: &str) -> alloc::string::String {
    if module.is_empty() {
        alloc::string::ToString::to_string(msg)
    } else {
        alloc::format!("{module}: {msg}")
    }
}

pub use archive::{
    ArchiveMember, IndexedArchive, elf_archive_symbols, is_arm64x_archive, read_archive,
    rescan_members, write_archive,
};
#[cfg(feature = "std")]
pub use archive::{read_archive_at, read_indexed_archive_at};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use coff_object::{
    ImportMember, import_libraries, is_arm64x_native_member, is_coff_import_member, is_coff_object,
    is_pe_dll, module_definition, module_definition_library, parse_import_member,
    parse_native_coff, parse_pe_dll, traditional_imports,
};
#[cfg(feature = "std")]
pub use delay_load::delay_load_root;
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use image::write_executable_elf64;
#[cfg(feature = "std")]
pub use implib::write_import_library;
pub use ld_driver::{is_ld_invocation, ld_identity, os_error_text, run_ld, script_unreadable};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use lds::{LinkerScript, parse_linker_script};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use lds_link::{
    LdsEmit, LdsObject, LdsOptions, LdsResult, OrphanHandling, SharedInput, link_with_script,
    parse_lds_object,
};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use link::{
    DataImportSlots, LinkOptions, MergedNative, MergedSymbol, PendingImportReloc, PltTrampoline,
    Preemption, SectionContribution, SectionMap, copy_candidates, emit_aarch64_plt, emit_plt_for,
    emit_x86_64_plt, link_native_objects, link_native_objects_with,
    link_native_objects_with_options, link_native_objects_with_shared_libs, link_resolves_symbol,
    pe_link_supplies_tls_support,
};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use mach_o_object::{
    is_mach_o_fat, is_mach_o_object, mach_o_archive_symbols, mach_o_fat_slice, parse_native_mach_o,
};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use mach_o_shared::{
    is_mach_o_dylib, is_tbd, parse_mach_o_dylib, parse_mach_o_loader, parse_tbd,
};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use map::{ArchiveInclusion, render_link_map};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use object::{
    ExportForm, NativeMachine, NativeObject, NativeReloc, NativeSymSection, NativeSymbol,
    SharedLibrary, detect_binary_format, is_elf_object, is_native_object, parse_native_elf,
    parse_native_object, parse_native_object_for, parse_shared_library,
};
#[cfg(feature = "std")]
pub use on_demand::{OnDemandSources, map_concurrently};
#[cfg(feature = "std")]
pub use pool_index::source_definitions;
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use relocatable::{
    EtRel, LdScript, RelinkOptions, link_relocatable, parse_et_rel, parse_module_script,
};
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use synth_build::{
    ImageOptions, write_native_image_and_pdb, write_native_image_from_merged,
    write_native_image_from_merged_ex,
};
#[cfg(feature = "std")]
pub use system_dlls::system_dll;
#[cfg(feature = "std")]
#[allow(unused_imports)]
pub use target_libc::{TargetCLibrary, c_library_part, c_library_table, library_bindings};
#[cfg(all(feature = "std", feature = "target-wasm"))]
#[allow(unused_imports)]
pub use wasm_link::{
    WasmArchiveMember, WasmLinkItem, WasmLinkOptions, link_wasm_items, link_wasm_objects,
};
#[cfg(all(feature = "std", feature = "target-wasm"))]
#[allow(unused_imports)]
pub use wasm_object::{
    WasmIndexTypes, WasmObjDataSeg, WasmObjExport, WasmObjFunc, WasmObjImport, WasmObject,
    is_wasm_binary, is_wasm_object, parse_wasm_object, wasm_archive_symbols, wasm_index_types,
};
pub use zkeyword::{ZKeyword, ZKeywords, ZSupport, parse_z_keyword, resolve_exec_stack};
