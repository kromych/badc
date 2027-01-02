//! Synthesize a `(Program, Build)` pair from a [`MergedNative`] so
//! the per-format final-image writers (`mach_o::write`, `pe::write`,
//! `elf::write`) can consume native `.o` link output without a
//! separate writer per format.
//!
//! The single-TU compile path produces `(Program, Build)` directly;
//! the multi-TU `.o` link path produces [`MergedNative`] via
//! [`link_native_objects`](crate::badc_backend::linker::link::link_native_objects) + `emit_*_plt`. This module bridges the
//! shapes so a single writer family handles both.
//!
//! Limitations of the baseline. The synthesizer carries enough state
//! for hosted executables that link against libSystem / libc /
//! kernel32 + msvcrt. Not threaded through yet:
//!
//!   * Variadic libc imports -- printf / scanf families lose
//!     `is_variadic` / `fixed_args` / `param_types` across the ELF
//!     ET_REL roundtrip. The C99-motivated fix is a per-binding
//!     metadata note section. TODO.
//!   * DWARF debug info. The merged image has no AST / function
//!     metadata to drive DWARF emit; debug sections are skipped,
//!     matching `write_executable_elf64`'s policy. TODO.
//!
//! Shared-library output is handled: the caller passes
//! [`OutputKind::SharedLibrary`] and the `#pragma export` names ride
//! the ET_REL `NT_BADC_EXPORTS` note into [`MergedNative::exports`].
//!
//! `_Thread_local` storage is threaded for single- and multi-object
//! links: ELF PT_TLS via [`MergedNative::tls_data`], the Win64
//! `_tls_index` fixups and macOS TLV descriptors via the matching
//! `.note.badc` records, with per-unit TPOFF / descriptor rebasing
//! resolved in `link_native_objects`.

#![cfg(feature = "std")]

use crate::badc_backend::object::elf_abi::{
    STB_GNU_UNIQUE, STT_FUNC, STT_NOTYPE, STT_OBJECT, STV_PROTECTED,
};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_backend::object::write_native_image;
use crate::badc_codegen::PcMap;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::elf_reloc_types::{
    R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_PG_HI21,
    R_AARCH64_CALL26, R_AARCH64_JUMP26, R_AARCH64_LD64_GOT_LO12_NC,
    R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, R_PE_ADDR32NB,
    R_X86_64_GOT64, R_X86_64_GOTOFF64, R_X86_64_GOTPC32, R_X86_64_GOTPC64, R_X86_64_GOTPCREL,
    R_X86_64_GOTTPOFF, R_X86_64_PC32, R_X86_64_PLT32, R_X86_64_PLTOFF64, R_X86_64_REX_GOTPCRELX,
    aarch64_ldst_lo12_scale, aarch64_movw_field,
};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::library_fns::LibraryFn;
use crate::badc_codegen::program::{CodeReloc, DataReloc, ExportedFunction, Program};
use crate::badc_codegen::target::Target;
use crate::badc_codegen::{
    AddrPart, Build, CopyRelocReq, DataFixup, DylibLoad, DynamicExport, DynamicExportSection,
    ElfImageOptions, EmitStream, EmitTarget, EmittedFinalReloc, ExecForm, FuncFixup, GotFixup,
    ImportKind, OutputKind, ResolvedDylib, ResolvedImport, ResolvedImports,
};

use super::link::{
    DataAbsReloc, DebugTextReloc, MergedNative, MergedTarget, PltTrampoline, exports_definition,
};
use super::object::{NativeMachine, NativeSymSection};
use super::{internal_err, link_err};

/// The tag this module's diagnostics carry.
const MODULE: &str = "";

/// Synthesize a Program + Build for `merged` against `target` and
/// produce the per-format native image bytes. `entry_name` resolves
/// through `merged.defined`; `plt` is the trampoline list returned
/// by the matching `emit_*_plt` call (so the writer can surface
/// each trampoline as a local symbol).
pub fn write_native_image_from_merged(
    merged: &MergedNative,
    plt: &[PltTrampoline],
    entry_name: &str,
    subsystem: Option<crate::badc_codegen::target::Subsystem>,
    output_kind: OutputKind,
    target: Target,
    shared_lib_name: Option<&str>,
) -> Result<Vec<u8>, C5Error> {
    write_native_image_from_merged_ex(
        merged,
        plt,
        entry_name,
        subsystem,
        output_kind,
        target,
        shared_lib_name,
        &ImageOptions::default(),
    )
}

/// How [`write_native_image_from_merged_ex`] shapes an image beyond what
/// the merge decided.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImageOptions {
    /// `--export-all`: every defined non-static function joins an ELF
    /// executable's `.dynsym`, for `dlopen` resolution.
    pub export_all: bool,
    /// `--export-data`: every defined non-static data global does.
    pub export_data: bool,
    /// `--emit-relocs`: the resolved relocations stay in the image.
    pub emit_relocs: bool,
    /// An executable's form, see [`ExecForm`].
    pub exec_form: ExecForm,
    /// `-S`: no debug sections.
    pub strip_debug: bool,
    /// `-X`: no assembler temporary (`.L*`) among the local symbols.
    pub discard_temporaries: bool,
    pub pe: crate::badc_codegen::PeImageOptions,
    pub elf: ElfImageOptions,
    pub mach_o: crate::badc_codegen::MachOImageOptions,
}

/// As [`write_native_image_from_merged`], shaped by `opts`.
#[allow(clippy::too_many_arguments)]
pub fn write_native_image_from_merged_ex(
    merged: &MergedNative,
    plt: &[PltTrampoline],
    entry_name: &str,
    subsystem: Option<crate::badc_codegen::target::Subsystem>,
    output_kind: OutputKind,
    target: Target,
    shared_lib_name: Option<&str>,
    opts: &ImageOptions,
) -> Result<Vec<u8>, C5Error> {
    let (program, build) = synth_program_and_build(
        Merged::Kept(merged),
        plt,
        entry_name,
        subsystem,
        output_kind,
        target,
        shared_lib_name,
        opts,
    )?;
    write_native_image(&program, &build, target)
}

/// As [`write_native_image_from_merged_ex`]; a PE image whose
/// `pdb_path` is given names that program database in its debug
/// directory and comes with it, and carries `resources` in `.rsrc`. The
/// code, data, thread-local and unwind streams of `merged` move into the
/// image's build and are empty on return.
#[allow(clippy::too_many_arguments)]
pub fn write_native_image_and_pdb(
    merged: &mut MergedNative,
    plt: &[PltTrampoline],
    entry_name: &str,
    subsystem: Option<crate::badc_codegen::target::Subsystem>,
    output_kind: OutputKind,
    target: Target,
    shared_lib_name: Option<&str>,
    opts: &ImageOptions,
    pdb_path: Option<&str>,
    resources: &[Vec<u8>],
) -> Result<crate::badc_backend::object::NativeImage, C5Error> {
    let (program, mut build) = synth_program_and_build(
        Merged::Given(merged),
        plt,
        entry_name,
        subsystem,
        output_kind,
        target,
        shared_lib_name,
        opts,
    )?;
    build.pdb_path = pdb_path.map(alloc::string::String::from);
    build.resources = resources.iter().chain(&merged.resources).cloned().collect();
    crate::badc_backend::object::write_native_image_and_pdb(&program, &build, target)
}

/// The byte streams of a merged link that a build holds unchanged.
struct Streams {
    text: Vec<u8>,
    data: Vec<u8>,
    tls_data: Vec<u8>,
    eh_frame: Vec<crate::badc_codegen::EhFrameBlock>,
    /// `.debug_info`, `.debug_abbrev`, `.debug_line` and `.debug_str`.
    debug: [Vec<u8>; 4],
    /// The other debug sections in the link's order, `.debug_frame` marked.
    debug_other: Vec<(bool, Vec<u8>)>,
}

impl Streams {
    fn copied(m: &MergedNative) -> Self {
        let debug = [&m.debug_info, &m.debug_abbrev, &m.debug_line, &m.debug_str];
        Streams {
            text: m.text.clone(),
            data: m.data.clone(),
            tls_data: m.tls_data.clone(),
            eh_frame: m.eh_frame.clone(),
            debug: debug.map(Clone::clone),
            debug_other: (m.debug_other.iter())
                .map(|s| (s.name == ".debug_frame", s.bytes.clone()))
                .collect(),
        }
    }

    fn taken(m: &mut MergedNative) -> Self {
        use core::mem::take;
        Streams {
            text: take(&mut m.text),
            data: take(&mut m.data),
            tls_data: take(&mut m.tls_data),
            eh_frame: take(&mut m.eh_frame),
            debug: [
                take(&mut m.debug_info),
                take(&mut m.debug_abbrev),
                take(&mut m.debug_line),
                take(&mut m.debug_str),
            ],
            debug_other: (m.debug_other.iter_mut())
                .map(|s| (s.name == ".debug_frame", take(&mut s.bytes)))
                .collect(),
        }
    }

    /// Fill the places `build` holds for the streams. Its debug sections
    /// are absent when the image carries none.
    fn place(self, build: &mut Build) {
        (build.text, build.data) = (self.text, self.data);
        (build.tls_data, build.eh_frame) = (self.tls_data, self.eh_frame);
        let Some(d) = &mut build.merged_dwarf else {
            return;
        };
        let [info, abbrev, line, strs] = self.debug;
        (d.debug_info, d.debug_abbrev, d.debug_line, d.debug_str) = (info, abbrev, line, strs);
        // `other` keeps the link's order, and the build holds the first
        // `.debug_frame`.
        let (mut others, mut frame) = (d.other.iter_mut(), Some(&mut d.debug_frame));
        for (is_frame, bytes) in self.debug_other {
            let to = if is_frame {
                frame.take()
            } else {
                others.next()
            };
            if let Some(to) = to {
                to.bytes = bytes;
            }
        }
    }
}

/// The merged link a build is synthesized from. The build copies the code,
/// data, thread-local and unwind streams of a kept one and takes those of a
/// given one, whose caller reads them no further.
enum Merged<'a> {
    Kept(&'a MergedNative),
    Given(&'a mut MergedNative),
}

#[allow(clippy::too_many_arguments)]
fn synth_program_and_build(
    mut source: Merged<'_>,
    plt: &[PltTrampoline],
    entry_name: &str,
    subsystem: Option<crate::badc_codegen::target::Subsystem>,
    output_kind: OutputKind,
    target: Target,
    shared_lib_name: Option<&str>,
    opts: &ImageOptions,
) -> Result<(Program, Build), C5Error> {
    let merged: &MergedNative = match &source {
        Merged::Kept(m) => m,
        Merged::Given(m) => m,
    };
    check_target_machine(target, merged.machine)?;
    // A shared library has no process entry point (ELF ET_DYN sets
    // e_entry = 0, and the Mach-O / PE writers skip the start stub),
    // so the entry symbol need not exist; executables resolve it.
    let entry_offset = if output_kind == OutputKind::SharedLibrary {
        0
    } else {
        resolve_entry_offset(merged, entry_name, subsystem)?
    };
    let imports = synth_imports(merged, target)?;
    let import_hints = (imports.imports.iter())
        .filter_map(|i| {
            Some((
                i.real_symbol.clone(),
                *merged.import_hints.get(&i.local_name)?,
            ))
        })
        .collect();
    // Slots the PLT pass left unresolved for the loader to bind.
    let data_import_binds = merged.data_import_refs.clone();
    let tls_data_import_binds = merged.tls_data_import_refs.clone();
    let placed = output_kind != OutputKind::SharedLibrary && opts.exec_form.placed();
    let unresolved = data_import_binds.len() + tls_data_import_binds.len();
    if unresolved != 0 && super::DataImportSlots::of(target, placed) != super::DataImportSlots::Bind
    {
        return Err(internal_err(
            MODULE,
            &alloc::format!(
                "{unresolved} data slot(s) naming an import reached a {target:?} image \
                 unresolved; it binds none",
            ),
        ));
    }
    // A stub code takes as a value is the import's address in an ELF executable.
    let elf = target.binary_format() == crate::badc_codegen::target::BinaryFormat::Elf;
    let canonical_imports = if elf && output_kind != OutputKind::SharedLibrary {
        merged.stub_address_imports.iter().copied().collect()
    } else {
        Vec::new()
    };
    if !merged.preemptible_imports.is_empty() && !(elf && output_kind == OutputKind::SharedLibrary)
    {
        return Err(internal_err(
            MODULE,
            &alloc::format!(
                "preemptible definitions reached a {target:?} {output_kind:?}; only an ELF shared \
                 library binds its own definitions through `.dynsym`"
            ),
        ));
    }
    let SynthFixups {
        got: got_fixups,
        base: base_fixups,
        got_rel: image_rel_fields,
        got_pcrel: got_pcrel_fixups,
        data: data_fixups,
        func: func_fixups,
        text_pcrel: text_pcrel_relocs,
        text_abs: text_abs_relocs,
    } = synth_fixups(
        merged,
        plt,
        TextAbsolute::for_output(target, output_kind, opts.exec_form),
    )?;

    let (data_relocs, code_relocs) = synth_relocs(merged);
    let (tls_data_relocs, tls_code_relocs) = synth_abs_relocs(&merged.tls_abs_relocs);
    let plt_trampoline_offsets = synth_plt_offsets(merged, plt)?;
    let exports = synth_exports(merged, opts.export_all, output_kind);
    // A TLS template slot may hold the only reference to a function, so
    // its target must be in the PC map the writers index.
    let mut code_reloc_pcs = code_relocs.clone();
    code_reloc_pcs.extend_from_slice(&tls_code_relocs);
    let pc_to_native = synth_pc_to_native(&merged.text, &code_reloc_pcs, &exports);

    let program = synth_program(
        merged,
        target,
        subsystem,
        entry_name,
        &data_relocs,
        &code_relocs,
        &exports,
    );
    let functions = function_table(merged, pc_to_native);
    let fn_unwind = x86_64_unwind(merged, target, &functions)?;
    let a64_unwind = aarch64_unwind(merged, target, &functions)?;
    let mut early_returns: Vec<crate::badc_codegen::EarlyReturn> = merged
        .early_returns
        .iter()
        .map(
            |(&begin, &(frame, exit))| crate::badc_codegen::EarlyReturn {
                begin: begin as u32,
                frame: (frame - begin) as u32,
                exit: (exit - begin) as u32,
            },
        )
        .collect();
    early_returns.sort_unstable_by_key(|e| (e.begin, e.frame, e.exit));
    let copy_relocs = synth_copy_relocs(merged, target)?;
    let dynamic_exports = synth_dynamic_exports(
        merged,
        target,
        output_kind,
        opts.export_all,
        opts.export_data,
    );
    let emitted_relocs = if opts.emit_relocs {
        synth_emitted_relocs(merged)
    } else {
        Vec::new()
    };
    let mut build = Build {
        seh_handler: (merged.defined.get(super::link::LANGUAGE_HANDLER))
            .filter(|s| matches!(s.section, NativeSymSection::Text))
            .map(|s| s.value as usize),
        seh_rows: (merged.seh_rows.iter())
            .map(
                |&([func, begin, end], target, handler)| crate::badc_codegen::SehRow {
                    func,
                    begin,
                    end,
                    target,
                    handler,
                },
            )
            .collect(),
        emitted_relocs,
        named_sections: merged.named_sections.clone(),
        named_code_sections: merged.named_code_sections.clone(),
        export_forms: merged.export_forms.clone(),
        import_hints,
        asm_unwind: Vec::new(),
        compact_unwind: merged.compact_unwind.clone(),
        eh_frame: Vec::new(),
        data_import_binds,
        tls_data_import_binds,
        canonical_imports,
        preemptible_imports: merged.preemptible_imports.iter().copied().collect(),
        data_liveness: None,
        stopped_at_data_liveness: false,
        ssa_dump: alloc::string::String::new(),
        ssa_dump_lines: alloc::vec::Vec::new(),
        asm_sections: Vec::new(),
        asm_section_text_refs: Vec::new(),
        asm_text_abs_refs: Vec::new(),
        abs_addr_refs: Vec::new(),
        asm_text_labels: Vec::new(),
        asm_sym_fixups: Vec::new(),
        asm_sym_decls: Vec::new(),
        text_data_ranges: Vec::new(),
        copy_relocs,
        dynamic_exports,
        forwarded_exports: (merged.export_aliases.iter())
            .filter(|a| a.target.contains('.'))
            .map(|a| (a.name.clone(), a.target.clone()))
            .collect(),
        protected_exports: (merged.defined.iter())
            .filter(|(_, sym)| sym.visibility == STV_PROTECTED)
            .map(|(name, _)| name.clone())
            .collect(),
        unique_symbols: (merged.symbols.iter())
            .filter(|s| s.info >> 4 == STB_GNU_UNIQUE)
            .map(|s| s.name.clone())
            .collect(),
        image_symbols: (merged.symbols.iter())
            .filter(|s| {
                !(opts.discard_temporaries
                    && s.info >> 4 == 0
                    && crate::badc_codegen::asm::is_local_label(&s.name))
            })
            .cloned()
            .collect(),
        text: Vec::new(),
        text_align: merged.text_align,
        data: Vec::new(),
        data_ro_len: merged.data_ro_len,
        data_relro_len: merged.data_relro_len,
        pic_link: false,
        function_sections: false,
        data_sections: false,
        exec_form: opts.exec_form,
        elf: opts.elf,
        code_model: Default::default(),

        elf_class: Default::default(),
        keep_local_labels: false,
        data_align: merged.data_align,
        bss_size: merged.bss_size as i64,
        init_fini_arrays: merged.init_fini_arrays,
        entry_offset,
        got_fixups,
        base_fixups,
        image_rel_fields,
        got_pcrel_fixups,
        data_fixups,
        // Object-linked jump tables ride in the merged data stream
        // (input `.rodata` folds into it); the direct-lowering rodata
        // blob stays empty on this path.
        rodata: Default::default(),
        data_pcrel_relocs: synth_data_pcrel(merged),
        text_pcrel_relocs,
        text_abs_relocs,
        func_fixups,
        pc_to_native: functions.pc_to_native,
        // Merged input objects: each function's extent is the span to the
        // next entry, since the padding an input carries is already in its
        // `.text` bytes.
        func_ends: Vec::new(),
        patchable_entries: Vec::new(),
        mcount_sites: Vec::new(),
        early_returns,
        lookups: Default::default(),
        func_ent_pcs: functions.ent_pcs,
        func_names: functions.names,
        func_prologue_native: functions.prologue_native,
        promoted_local_slots: alloc::collections::BTreeMap::new(),
        local_shift_bytes: alloc::collections::BTreeMap::new(),
        param_frame_offsets: alloc::collections::BTreeMap::new(),
        region_frame_offsets: alloc::collections::BTreeMap::new(),
        coalesced_slot_remap: alloc::collections::BTreeMap::new(),
        fn_unwind,
        a64_unwind,
        pe_unwind: merged.pe_unwind.clone(),
        guard_cf: merged.guard_cf.clone(),
        reloc_call_sites: Vec::new(),
        user_extern_call_sites: Vec::new(),
        far_branch_sites: Vec::new(),
        user_extern_data_refs: Vec::new(),
        ssa_line_rows: Vec::new(),
        imports,
        abi: target.abi(),
        tls_data: Vec::new(),
        tls_init_size: merged.tls_init_size,
        tls_zero_fill_len: merged.tls_zero_fill_len,
        tls_align: merged.tls_align,
        tls_got: merged.tls_got.clone(),
        tls_got_fields: merged.tls_got_fields.clone(),
        static_tls: merged.static_tls,
        tls_index_slot: (merged.defined.get(super::link::TLS_INDEX))
            .filter(|d| d.section == NativeSymSection::Bss)
            .map(|d| merged.data.len() as u64 + d.value),
        delay_import_table: (merged.defined.get(super::delay_load::TABLE))
            .filter(|d| d.section == NativeSymSection::Data)
            .map(|d| (d.value, d.size)),
        tls_index_fixups: merged
            .tls_index_fixups
            .iter()
            .map(|&instr_offset| crate::badc_codegen::TlsIndexFixup { instr_offset })
            .collect(),
        macho_tlv_fixups: merged.macho_tlv_fixups.clone(),
        macho_tlv_descriptors: merged
            .macho_tlv_descriptors
            .iter()
            .map(|&offset_in_block| crate::badc_codegen::MachoTlvDescriptor {
                offset_in_block,
                // The merged descriptors are already resolved to final
                // offsets; no symbol resolution remains.
                symbol: None,
            })
            .collect(),
        // The linker patches each TLS access's TPOFF immediate directly
        // in the merged `.text`, so the final-image build carries none.
        elf_tpoff_fixups: alloc::vec![],
        data_relocs,
        extern_data_relocs: Vec::new(),
        code_relocs,
        tls_data_relocs: tls_data_relocs.clone(),
        // Every TLS-template target resolves within the merged image; an
        // unresolved one is rejected in `link_native_objects`.
        tls_extern_data_relocs: Vec::new(),
        tls_code_relocs: tls_code_relocs.clone(),
        // A synthesized link image resolves every label address at
        // write time; no unresolved label slot survives into the Build.
        label_relocs: Vec::new(),
        image_base_slots: merged.image_base_slots.clone(),
        tls_image_base_slots: merged.tls_image_base_slots.clone(),
        exports: exports.clone(),
        output_kind,
        shared_lib_name: if output_kind == OutputKind::SharedLibrary {
            shared_lib_name.map(alloc::string::String::from)
        } else {
            None
        },
        rpath: merged.rpath.clone(),
        dllmain_pc: dll_entry(merged, output_kind, target),
        // Empty merged blobs mean no input unit carried DWARF; the
        // writers then skip the section emit entirely instead of
        // dumping zero-length placeholders.
        debug_info: !opts.strip_debug && !merged.debug_info.is_empty(),
        unwind_tables: false,
        merged_dwarf: synth_merged_dwarf(merged, !opts.strip_debug),
        pdb_path: None,
        resources: Vec::new(),
        pe: opts.pe,
        mach_o: opts.mach_o,
        plt_trampoline_offsets,
        // No diagnostics or listing. Codegen can have listing enabled
        // independently of the linker crate's features.
        ..Build::default()
    };

    // The streams, by copy or by move: the build held their places above.
    match &mut source {
        Merged::Kept(m) => Streams::copied(m),
        Merged::Given(m) => Streams::taken(m),
    }
    .place(&mut build);
    Ok((program, build))
}

/// The `Program` a merged image presents to the writers: no source,
/// no IR, the merged TLS template and the relocation lists.
fn synth_program(
    merged: &MergedNative,
    target: Target,
    subsystem: Option<crate::badc_codegen::target::Subsystem>,
    entry_name: &str,
    data_relocs: &[DataReloc],
    code_relocs: &[CodeReloc],
    exports: &[ExportedFunction],
) -> Program {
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
        data_align: 8,
        image_align_error: None,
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
        tls_data: merged.tls_data.clone(),
        tls_init_size: merged.tls_init_size,
        tls_zero_fill_len: merged.tls_zero_fill_len,
        tls_align: merged.tls_align,
        data_relocs: data_relocs.to_vec(),
        extern_data_relocs: Vec::new(),
        code_relocs: code_relocs.to_vec(),
        sys_trampolines: Vec::new(),
        bind_trampoline_slots: false,
        weak_refs_by_name: false,
        interposable_refs: false,
        no_plt_calls: false,
        fp_contract_fast: false,
        tls_data_relocs: Vec::new(),
        tls_extern_data_relocs: Vec::new(),
        tls_code_relocs: Vec::new(),
        exports: exports.to_vec(),
        exported_objects: Vec::new(),
        dylibs: Vec::new(),
        dllmain_pc: None,
        source_files: Vec::new(),
        dwarf_language: crate::badc_codegen::program::DW_LANG_C99,
        debug_names: alloc::collections::BTreeMap::new(),
        source_path: String::new(),
        variables: Vec::new(),
        structs: Vec::new(),
        quals: Default::default(),
        typedefs: Vec::new(),
        prototypes: Vec::new(),
        zig_translation: String::new(),
        enums: Vec::new(),
        entry_name: Some(entry_name.to_string()),
        entry_pragma: None,
        default_libs: Vec::new(),
        linker_directives: Vec::new(),
        auto_includes: Vec::new(),
        freestanding: false,
        library_fns: LibraryFn::ALL.to_vec(),
        x86_features: crate::badc_codegen::X86Features::NONE,
        no_fp_regs: false,
        wasm_simd128: false,
        subsystem,
        bodies: Default::default(),
        symbols: Vec::new(),
        extern_function_imports: Vec::new(),
        init_funcs: Vec::new(),
        function_aliases: Vec::new(),
    }
}

/// Every Text-section symbol as a function for the DWARF CFI / DIE
/// pass and the static symbol table: the globals of `merged.defined`
/// (empty-name section symbols excluded, since a DIE with `DW_AT_name
/// = ""` breaks the sort-by-native-offset reorder) and the
/// `STB_LOCAL` statics. `pc_to_native[pc] = pc` for each, since
/// `merged.text` already holds the final native bytes, and the
/// post-prologue anchor from the unit's `NT_BADC_PROLOGUE_END` note
/// keyed by entry, so `dwarf::prologue_size_for` returns the true byte
/// count.
struct FunctionTable {
    ent_pcs: Vec<usize>,
    names: Vec<String>,
    prologue_native: alloc::collections::BTreeMap<usize, usize>,
    pc_to_native: PcMap,
}

impl FunctionTable {
    fn note(&mut self, merged: &MergedNative, name: &str, pc: usize) {
        self.ent_pcs.push(pc);
        self.names.push(name.to_string());
        self.pc_to_native.set(pc, pc);
        if let Some(&post_native) = merged.prologue_ends.get(&(pc as u64)) {
            self.prologue_native.insert(pc, post_native as usize);
        }
    }
}

fn function_table(merged: &MergedNative, pc_to_native: PcMap) -> FunctionTable {
    let mut table = FunctionTable {
        ent_pcs: Vec::new(),
        names: Vec::new(),
        prologue_native: alloc::collections::BTreeMap::new(),
        pc_to_native,
    };
    // The `__start_` / `__stop_` or `section$start$` / `section$end$`
    // bounds the link gives a code section mark no function.
    let bound = |name: &str, sym: &super::link::MergedSymbol| {
        use crate::badc_codegen::mach_o_name::{section_bound, section_pair};
        let bare = (name.strip_prefix("__start_")).or_else(|| name.strip_prefix("__stop_"));
        let pair = section_bound(name).map(|(seg, sect, _)| (seg, sect));
        sym.kind == STT_NOTYPE
            && sym.size == 0
            && (merged.named_code_sections.iter()).any(|n| {
                bare == Some(&n.name) || pair.is_some_and(|p| section_pair(&n.name) == Some(p))
            })
    };
    for (name, sym) in &merged.defined {
        if !matches!(sym.section, NativeSymSection::Text) || name.is_empty() || bound(name, sym) {
            continue;
        }
        table.note(merged, name, sym.value as usize);
    }
    for (name, offset) in &merged.local_funcs {
        table.note(merged, name, *offset as usize);
    }
    // The code length ends the map, as the lowering's does (Build::native_entry).
    table.pc_to_native.push(merged.text.len());
    table
}

/// A function's `[begin, end)` in merged text and its recorded steps.
type RecordedUnwind<'m> = (u32, u32, Option<&'m crate::badc_codegen::UnwindSteps>);

/// Each function of `merged` that lies outside an input's own unwind table,
/// as `[begin, end)` where the end is the next function's begin, with the
/// prologue unwind steps its unit recorded. Code with no post-prologue
/// anchor (assembly, a synthetic trampoline) has no prologue badc emitted
/// and takes none; a function with an anchor and no steps is an internal
/// error under `required`.
fn recorded_unwind<'m>(
    merged: &'m MergedNative,
    functions: &FunctionTable,
    required: bool,
) -> Result<Vec<RecordedUnwind<'m>>, C5Error> {
    let mut begins: Vec<u32> = functions.ent_pcs.iter().map(|&p| p as u32).collect();
    // Code an input's own unwind table describes takes its entry from it;
    // its end still bounds the function before it.
    begins.extend(merged.pe_unwind.iter().map(|r| r.end as u32));
    begins.sort_unstable();
    begins.dedup();
    let foreign =
        |b: u32| (merged.pe_unwind.iter()).any(|r| (r.begin..r.end).contains(&(b as u64)));
    let text_len = merged.text.len() as u32;
    // A function also ends with its named code section, or ahead of the first.
    let section_ends: Vec<u32> = (merged.named_code_sections.iter())
        .flat_map(|n| [n.offset as u32, (n.offset + n.size) as u32])
        .collect();
    let mut out = Vec::new();
    for (i, &begin) in begins.iter().enumerate() {
        if begin >= text_len || foreign(begin) {
            continue;
        }
        let end = (section_ends.iter().copied().filter(|&e| e > begin))
            .chain(begins.get(i + 1).copied())
            .fold(text_len, u32::min);
        let steps = merged.unwind.get(&u64::from(begin));
        if steps.is_none() && required && functions.prologue_native.contains_key(&(begin as usize))
        {
            return Err(internal_err(
                MODULE,
                &alloc::format!(
                    "the function at {begin:#x} has a prologue and no recorded unwind steps"
                ),
            ));
        }
        out.push((begin, end, steps));
    }
    Ok(out)
}

/// Per-function x86_64 unwind descriptors, for the PE writer's unwind
/// table and the DWARF `.debug_frame` rules, from the steps the emitter
/// recorded. A function without them is a frameless leaf. Other targets
/// leave it empty.
fn x86_64_unwind(
    merged: &MergedNative,
    target: Target,
    functions: &FunctionTable,
) -> Result<Vec<crate::badc_codegen::FnUnwind>, C5Error> {
    use crate::badc_codegen::{FnUnwind, UnwindSteps};
    if !matches!(target, Target::PeX64(_) | Target::ElfX64(_)) {
        return Ok(Vec::new());
    }
    let functions = recorded_unwind(merged, functions, matches!(target, Target::PeX64(_)))?;
    let mut out = Vec::with_capacity(functions.len());
    for (begin, end, steps) in functions {
        let (leaf, steps, saves, exits) = match steps {
            Some(UnwindSteps::X64 {
                leaf,
                steps,
                saves,
                exits,
            }) => (*leaf, steps.clone(), saves.clone(), exits.clone()),
            Some(UnwindSteps::A64 { .. }) => {
                return Err(internal_err(MODULE, "arm64 unwind steps in an x86-64 link"));
            }
            None => (true, Vec::new(), Vec::new(), Vec::new()),
        };
        out.push(FnUnwind {
            begin,
            end,
            leaf,
            steps,
            saves,
            exits,
            landings: Vec::new(),
        });
    }
    Ok(out)
}

/// The windows-arm64 functions of `merged` and the prologue and epilogue
/// steps the emitter recorded; a frameless one states none.
fn aarch64_unwind(
    merged: &MergedNative,
    target: Target,
    functions: &FunctionTable,
) -> Result<Vec<crate::badc_codegen::A64Unwind>, C5Error> {
    use crate::badc_codegen::{A64Unwind, UnwindSteps};
    if !target.is_aarch64() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (begin, end, steps) in recorded_unwind(merged, functions, true)? {
        let (steps, exits, saves) = match steps {
            Some(UnwindSteps::A64 {
                steps,
                exits,
                saves,
            }) if !steps.is_empty() => (steps.clone(), exits.clone(), saves.clone()),
            Some(UnwindSteps::X64 { .. }) => {
                return Err(internal_err(MODULE, "x86-64 unwind steps in an arm64 link"));
            }
            _ => continue,
        };
        out.push(A64Unwind {
            begin,
            end,
            steps,
            exits,
            saves,
            landings: Vec::new(),
        });
    }
    Ok(out)
}

/// Each data-import copy relocation against the merged symbol table.
/// A `#pragma binding(data ...)` names a C-library object. A definition of
/// the name with an initializer is the image's own object and takes
/// precedence over the binding, as on the paths with no link step. A
/// zero-filled one in an ELF image is the slot a copy relocation fills with
/// the library's object and binds every reference to (the runtime's
/// `environ` and `tzname`); a PE or Mach-O image reaches a library object only
/// through a loader-filled slot, so there the definition would leave the
/// binding naming a slot nothing fills, and is refused.
fn synth_copy_relocs(merged: &MergedNative, target: Target) -> Result<Vec<CopyRelocReq>, C5Error> {
    let elf_target = matches!(target, Target::ElfX64(_) | Target::ElfAarch64(_));
    let mut copy_relocs: Vec<CopyRelocReq> = Vec::new();
    for (local, host) in &merged.copy_relocs {
        let Some(sym) = merged.defined.get(local) else {
            continue;
        };
        if sym.section != NativeSymSection::Bss {
            continue;
        }
        if !elf_target {
            return Err(link_err(
                Code::INVALID_DECLARATION,
                MODULE,
                &alloc::format!(
                    "`{local}` is bound as a data import of `{host}` but the image also \
                     defines it; remove the definition or the `#pragma binding(data ...)`"
                ),
            ));
        }
        let library = merged.copy_libraries.get(local);
        copy_relocs.push(CopyRelocReq {
            host_symbol: host.clone(),
            local_offset: sym.value,
            is_bss: true,
            size: sym.size.max(1),
            library: library.map(|(at, version)| (*at as usize, version.clone())),
        });
    }
    Ok(copy_relocs)
}

/// An executable's default-visibility globals, exported so a
/// dynamically loaded module resolves them (an extension module binding
/// the host program's objects and functions against its executable).
/// macOS publishes every global of every
/// executable through the Mach-O symtab. ELF and PE split the same
/// coverage across two flags matching the toolchain's `-rdynamic`:
/// `--export-all` adds functions, `--export-data` adds data globals.
/// Both gate the export because it widens the global symbol scope. An
/// ELF executable also exports each definition of a name a linked shared
/// library defines or references, so the library binds to it; a
/// copy-relocated one is exported by its copy relocation.
/// A shared library exports functions through `exports` and data here.
fn synth_dynamic_exports(
    merged: &MergedNative,
    target: Target,
    output_kind: OutputKind,
    export_all: bool,
    export_data: bool,
) -> Vec<DynamicExport> {
    let is_exec = output_kind == OutputKind::Executable;
    let macos_exec = target == Target::MacOSAarch64 && is_exec;
    let flagged_exec = matches!(
        target,
        Target::ElfX64(_) | Target::ElfAarch64(_) | Target::PeX64(_) | Target::PeAarch64(_)
    ) && is_exec;
    let library = output_kind == OutputKind::SharedLibrary
        && target.binary_format() != crate::badc_codegen::target::BinaryFormat::Pe;
    let export_funcs = macos_exec || (flagged_exec && export_all);
    let export_data_globals = macos_exec || ((flagged_exec || library) && export_data);
    let elf_exec =
        is_exec && target.binary_format() == crate::badc_codegen::target::BinaryFormat::Elf;
    let linked = |name: &str| {
        elf_exec
            && merged.shared_names.contains(name)
            && !merged.copy_relocs.iter().any(|(local, _)| local == name)
    };
    // The objects `#pragma export` names; the functions it names are in
    // the function export table.
    let named: alloc::collections::BTreeSet<&str> =
        merged.exports.iter().map(String::as_str).collect();
    if !export_funcs
        && !export_data_globals
        && named.is_empty()
        && merged.export_aliases.is_empty()
        && (!elf_exec || merged.shared_names.is_empty())
    {
        return Vec::new();
    }
    // `/EXPORT:name=target` exports the object `target` as `name`.
    let aliases = (merged.export_aliases.iter()).filter_map(|a| {
        let sym = merged.defined.get(&a.target)?;
        (sym.section != NativeSymSection::Text).then_some((&a.name, sym))
    });
    let named_or_all = merged
        .defined
        .iter()
        .chain(&merged.tls_defined)
        .filter(|(name, sym)| {
            let named_object =
                sym.section != NativeSymSection::Text && named.contains(name.as_str());
            exports_definition(sym, named_object, export_funcs, export_data_globals)
                || linked(name) && exports_definition(sym, true, false, true)
        });
    named_or_all
        .chain(aliases)
        .filter_map(|(name, sym)| {
            // An ELF symbol of a thread-local is its offset in the TLS
            // template; the other formats publish none.
            let tls_format =
                target.binary_format() == crate::badc_codegen::target::BinaryFormat::Elf;
            if name.is_empty() || (sym.section == NativeSymSection::Tls && !tls_format) {
                return None;
            }
            // A `.bss` definition rides the same data-byte offset
            // space as `.data`, biased past the file image.
            let (section, offset) = match sym.section {
                NativeSymSection::Text => (DynamicExportSection::Text, sym.value),
                NativeSymSection::Tls => (DynamicExportSection::Tls, sym.value),
                NativeSymSection::Bss => (
                    DynamicExportSection::Data,
                    merged.data.len() as u64 + sym.value,
                ),
                _ => (DynamicExportSection::Data, sym.value),
            };
            Some(DynamicExport {
                name: name.clone(),
                section,
                offset,
                size: sym.size,
                is_object: match sym.kind {
                    STT_OBJECT => true,
                    STT_FUNC => false,
                    // Untyped (a linker boundary symbol, an assembly
                    // label with no `.type`): the section it landed in
                    // decides.
                    _ => section == DynamicExportSection::Data,
                },
                weak: sym.weak,
            })
        })
        .collect()
}

/// `--emit-relocs`: every resolved relocation carried into the final
/// image. Import-bound sites are omitted -- they patch to PLT stubs
/// the writer lays out, and a PLT32-class entry is
/// position-independent anyway.
fn synth_emitted_relocs(merged: &MergedNative) -> Vec<EmittedFinalReloc> {
    let (abs64, prel32) = match merged.machine {
        NativeMachine::X86_64 => (
            crate::badc_codegen::elf_reloc_types::R_X86_64_64,
            R_X86_64_PC32,
        ),
        NativeMachine::Aarch64 => (
            crate::badc_codegen::elf_reloc_types::R_AARCH64_ABS64,
            crate::badc_codegen::elf_reloc_types::R_AARCH64_PREL32,
        ),
    };
    let target_of = |t: MergedTarget| -> (EmitTarget, i64) {
        match t {
            MergedTarget::Text(o) => (EmitTarget::Stream(EmitStream::Text), o),
            MergedTarget::Data(o) => (EmitTarget::Stream(EmitStream::Data), o),
        }
    };
    let mut v = Vec::new();
    for r in &merged.applied_text_relocs {
        v.push(EmittedFinalReloc {
            site: EmitStream::Text,
            site_offset: r.text_offset,
            rtype: r.rtype,
            target: EmitTarget::Stream(EmitStream::Text),
            addend: r.target_text_offset,
        });
    }
    for p in &merged.pending_imports {
        if p.import_index != usize::MAX {
            continue;
        }
        let target = match p.target_section {
            NativeSymSection::Text => EmitTarget::Stream(EmitStream::Text),
            NativeSymSection::Got => EmitTarget::GotBase,
            NativeSymSection::Abs => EmitTarget::Absolute,
            _ => EmitTarget::Stream(EmitStream::Data),
        };
        v.push(EmittedFinalReloc {
            site: EmitStream::Text,
            site_offset: p.text_offset,
            rtype: p.rtype,
            target,
            addend: p.addend,
        });
    }
    for d in &merged.data_abs_relocs {
        let (target, addend) = target_of(d.target);
        v.push(EmittedFinalReloc {
            site: EmitStream::Data,
            site_offset: d.slot_offset,
            rtype: abs64,
            target,
            addend,
        });
    }
    for d in &merged.data_pcrel_relocs {
        let (target, addend) = target_of(d.target);
        v.push(EmittedFinalReloc {
            site: EmitStream::Data,
            site_offset: d.slot_offset,
            rtype: if d.image_relative {
                R_PE_ADDR32NB
            } else {
                prel32
            },
            target,
            addend,
        });
    }
    v
}

fn synth_data_pcrel(merged: &MergedNative) -> Vec<crate::badc_codegen::DataPcRelReloc> {
    merged
        .data_pcrel_relocs
        .iter()
        .map(|r| {
            let (target_offset, target_in_data) = match r.target {
                MergedTarget::Text(off) => (off as u64, false),
                MergedTarget::Data(off) => (off as u64, true),
            };
            let (MergedTarget::Text(anchor) | MergedTarget::Data(anchor)) = r.anchor;
            crate::badc_codegen::DataPcRelReloc {
                slot_data_offset: r.slot_offset,
                target_offset,
                target_anchor: anchor as u64,
                target_in_data,
                width: r.width,
                image_relative: r.image_relative,
                branch26: r.branch26,
            }
        })
        .collect()
}

/// The pre-baked DWARF byte streams of every input unit, concatenated
/// and rebased by the link. `None` when no unit carried DWARF.
/// The debug sections' relocations and names, when `wanted`; their bytes
/// reach the build with the other streams.
fn synth_merged_dwarf(
    merged: &MergedNative,
    wanted: bool,
) -> Option<crate::badc_codegen::MergedDwarf> {
    if !wanted {
        return None;
    }
    if merged.debug_info.is_empty()
        && merged.debug_abbrev.is_empty()
        && merged.debug_line.is_empty()
        && merged.debug_str.is_empty()
        && merged.debug_other.is_empty()
    {
        return None;
    }
    let text_reloc = |r: &DebugTextReloc| crate::badc_codegen::DwarfTextReloc {
        byte_offset: r.byte_offset,
        merged_text_offset: r.merged_text_offset,
        width: r.width,
    };
    let data_reloc = |r: &super::link::DebugDataReloc| crate::badc_codegen::DwarfDataReloc {
        byte_offset: r.byte_offset,
        merged_data_offset: r.merged_data_offset,
        width: r.width,
    };
    let section = |s: &super::link::MergedDebugSection| crate::badc_codegen::MergedDwarfSection {
        name: s.name.clone(),
        bytes: Vec::new(),
        text_relocs: s.text_relocs.iter().map(text_reloc).collect(),
        data_relocs: s.data_relocs.iter().map(data_reloc).collect(),
    };
    let (frames, other): (Vec<_>, Vec<_>) =
        (merged.debug_other.iter()).partition(|s| s.name == ".debug_frame");
    Some(crate::badc_codegen::MergedDwarf {
        debug_info: Vec::new(),
        debug_abbrev: Vec::new(),
        debug_line: Vec::new(),
        debug_str: Vec::new(),
        debug_info_text_relocs: merged
            .debug_info_text_relocs
            .iter()
            .map(text_reloc)
            .collect(),
        debug_line_text_relocs: merged
            .debug_line_text_relocs
            .iter()
            .map(text_reloc)
            .collect(),
        debug_info_data_relocs: merged
            .debug_info_data_relocs
            .iter()
            .map(data_reloc)
            .collect(),
        debug_frame: frames.first().map(|s| section(s)).unwrap_or_default(),
        other: other.into_iter().map(section).collect(),
    })
}

fn check_target_machine(target: Target, machine: NativeMachine) -> Result<(), C5Error> {
    let expect = match target {
        Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_) => {
            NativeMachine::Aarch64
        }
        Target::ElfX64(_) | Target::PeX64(_) => NativeMachine::X86_64,
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            return Err(C5Error::hard(
                crate::badc_codegen::diag::Code::UNSUPPORTED,
                "WebAssembly linking is not yet implemented",
            ));
        }
    };
    if expect != machine {
        return Err(internal_err(
            MODULE,
            &alloc::format!(
                "synthesizer: target {target:?} expects {expect:?}, merged image is {machine:?}"
            ),
        ));
    }
    Ok(())
}

/// A PE DLL an input defines `DllMain` for enters there, as the single-unit
/// writer has it; without one it takes the writer's stub.
fn dll_entry(merged: &MergedNative, output_kind: OutputKind, target: Target) -> Option<usize> {
    let dll = output_kind == OutputKind::SharedLibrary
        && target.binary_format() == crate::badc_codegen::target::BinaryFormat::Pe;
    let sym = merged.defined.get("DllMain").filter(|_| dll)?;
    matches!(sym.section, NativeSymSection::Text).then_some(sym.value as usize)
}

fn resolve_entry_offset(
    merged: &MergedNative,
    entry_name: &str,
    subsystem: Option<crate::badc_codegen::target::Subsystem>,
) -> Result<usize, C5Error> {
    use crate::badc_codegen::target::Subsystem;
    let sym = merged.defined.get(entry_name).ok_or_else(|| {
        // A missing entry is the user's error, as link.exe's
        // unresolved `/ENTRY` is, not an invariant of badc's.
        let conventional: &[&str] = match subsystem {
            Some(Subsystem::Console) => &["main", "wmain"],
            Some(Subsystem::Windows) => &["WinMain", "wWinMain"],
            Some(Subsystem::Native) => &["NtProcessStartup"],
            Some(Subsystem::Driver) => &["DriverEntry", "GsDriverEntry"],
            Some(
                Subsystem::EfiApplication
                | Subsystem::EfiBootServiceDriver
                | Subsystem::EfiRuntimeDriver
                | Subsystem::EfiRom,
            ) => &["efi_main"],
            None => &[],
        };
        let defined: Vec<&str> = conventional
            .iter()
            .copied()
            .filter(|name| {
                *name != entry_name
                    && merged
                        .defined
                        .get(*name)
                        .is_some_and(|s| matches!(s.section, NativeSymSection::Text))
            })
            .collect();
        let mut msg = alloc::format!(
            "entry symbol `{entry_name}` not defined in any input object; \
             name the entry with `--entry=<symbol>`, `-e <symbol>`, or \
             `#pragma entrypoint(<symbol>)`"
        );
        if !defined.is_empty() {
            let names = defined
                .iter()
                .map(|name| alloc::format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ");
            let noun = if defined.len() == 1 {
                "the conventional entry"
            } else {
                "conventional entries"
            };
            msg.push_str(&alloc::format!(
                "; the inputs define {names}, {noun} for this subsystem"
            ));
        }
        link_err(Code::UNDEFINED_SYMBOL, MODULE, &msg)
    })?;
    if !matches!(sym.section, NativeSymSection::Text) {
        return Err(link_err(
            Code::LINK,
            MODULE,
            &alloc::format!(
                "entry symbol `{entry_name}` is not in .text (found {:?})",
                sym.section
            ),
        ));
    }
    Ok(sym.value as usize)
}

fn synth_imports(merged: &MergedNative, target: Target) -> Result<ResolvedImports, C5Error> {
    // `merged.dylibs` holds the path of each library an import binds
    // through, in declaration order. A unit produced before the
    // `.badc.dylibs` section landed surfaces none, so an import with
    // nowhere to bind falls back to the per-target default and the
    // legacy single-libc link path stays runnable; with no import at
    // all, or only the image's own definitions, the image names no library.
    let dylibs: Vec<ResolvedDylib> = if merged.dylibs.is_empty() {
        if merged.imports.len() == merged.preemptible_imports.len() {
            Vec::new()
        } else {
            alloc::vec![ResolvedDylib::runtime_default(target)]
        }
    } else {
        merged
            .dylibs
            .iter()
            .enumerate()
            .map(|(i, path)| ResolvedDylib {
                name: dylib_name_from_path(path),
                path: path.clone(),
                load: match i as u32 {
                    i if merged.main_executable == Some(i) => DylibLoad::MainExecutable,
                    i if merged.weak_dylibs.contains(&i) => DylibLoad::Weak,
                    _ => DylibLoad::Always,
                },
            })
            .collect()
    };
    // A data-binding import is recorded under its local name (the
    // UNDEF symbol the source references); the loader resolves the
    // binding's host symbol. Map local -> host so the import table
    // carries the name the dynamic linker actually looks up. The host
    // string is already in the target's final shape (`"_environ"` on
    // PE and Mach-O alike), so no per-target prefixing applies.
    let data_binding_hosts: alloc::collections::BTreeMap<&str, &str> = merged
        .copy_relocs
        .iter()
        .map(|(local, host)| (local.as_str(), host.as_str()))
        .collect();
    let mut imports: Vec<ResolvedImport> = Vec::with_capacity(merged.imports.len());
    for (i, name) in merged.imports.iter().enumerate() {
        let flat_lookup = merged.flat_imports.contains(name);
        // `import_dylib_map` carries the per-import dylib assignment the
        // .o writer recorded. A miss is defaulted to dylib 0 only when
        // nothing hangs on the choice: a flat-lookup import binds through
        // the loader's global scope (the ordinal is unread), and a
        // single-dylib image (including the legacy-`.o` default fallback
        // above) leaves one library to route to. With several dylibs a
        // miss would silently bind the call to the wrong library, so fail.
        let dylib_index = match merged.import_dylib_map.get(name) {
            Some(&idx) => idx as usize,
            None if flat_lookup || dylibs.len() <= 1 => 0,
            None => {
                return Err(internal_err(
                    MODULE,
                    &alloc::format!(
                        "import `{name}` carries no dylib routing ({} dylibs in the image)",
                        dylibs.len(),
                    ),
                ));
            }
        };
        imports.push(ResolvedImport {
            binding_idx: i as i64,
            // The .o writer stores each libc import under its
            // per-target `real_symbol` (the name the dynamic
            // linker actually resolves against). At synth time
            // the name is already in the target's final shape,
            // so both fields here point at the same string. The
            // `local_name` field is preserved as a back-reference
            // for diagnostics; the writer reads `real_symbol`.
            local_name: name.clone(),
            // An import the linker admitted carries the raw C name
            // from the relocation, not a `#pragma binding`'s pre-shaped
            // `real_symbol`, so the shape comes from what resolved it:
            // the library's own spelling where its description states
            // one, else the Mach-O leading underscore the loader
            // matches against the host's exported `_name`; ELF and PE
            // use the name verbatim.
            real_symbol: if let Some(host) = data_binding_hosts.get(name.as_str()) {
                (*host).to_string()
            } else if let Some(symbol) = merged.import_symbols.get(name) {
                symbol.clone()
            } else if flat_lookup && target == Target::MacOSAarch64 {
                crate::badc_codegen::mach_o_name::spelling(name).into_owned()
            } else {
                name.clone()
            },
            dylib_index,
            flat_lookup,
            weak: merged.weak_imports.contains(name),
            ordinal: merged.import_ordinals.get(name).copied(),
            kind: if merged.tls_imports.contains(&i) {
                ImportKind::ThreadLocal
            } else if merged.object_imports.contains(&i) {
                ImportKind::Object
            } else {
                ImportKind::Function
            },
            is_variadic: false,
            prototyped: false,
            fixed_args: 0,
            return_type_tag: None,
        });
    }
    // Data bindings are surfaced separately, from the merged
    // `.note.badc` copy-reloc records (see `synth_data_copy_relocs`).
    Ok(ResolvedImports {
        imports,
        dylibs,
        data_bindings: Vec::new(),
        import_versions: merged.import_versions.clone(),
    })
}

fn dylib_name_from_path(path: &str) -> String {
    // The c5 handle is the load path's stem -- "libc.so.6" maps
    // to "libc", "/usr/lib/libSystem.B.dylib" to "libSystem",
    // "msvcrt.dll" to "msvcrt". Used only for diagnostics today.
    let basename = crate::badc_backend::host::path_base_name(path);
    let stem = basename.split('.').next().unwrap_or(basename);
    let stripped = stem.strip_prefix("lib").unwrap_or(stem);
    stripped.to_string()
}

/// Project [`MergedNative::pending_imports`] plus the matching PLT
/// trampoline list into the per-arch fixup streams the writer
/// consumes.
///
/// One input relocation becomes one fixup record naming its own site.
/// The AArch64 ELF ABI relocates the page and in-page halves of an
/// address reference independently -- one `adrp` may serve any number
/// of in-page references, and an in-page reference may precede its
/// `adrp` -- so neither half's site can be derived from the other's.
///
/// PLT trampolines emit_*_plt produced are at the tail of
/// `merged.text`. Each is `adrp x16, 0; ldr x16, [x16]; br x16`
/// pointing at GOT slot `import_index`; one GotFixup per trampoline
/// lets the writer patch the adrp+ldr to reach `__got + slot * 8`.
/// Per-arch fixup streams the writer consumes for a single
/// function-pointer / data reference site.
struct SynthFixups {
    got: Vec<GotFixup>,
    base: Vec<crate::badc_codegen::BaseFixup>,
    got_rel: Vec<crate::badc_codegen::ImageRelField>,
    got_pcrel: Vec<crate::badc_codegen::GotPcRelFixup>,
    data: Vec<DataFixup>,
    func: Vec<FuncFixup>,
    text_pcrel: Vec<crate::badc_codegen::TextPcRelReloc>,
    text_abs: Vec<crate::badc_codegen::TextAbsReloc>,
}

fn synth_fixups(
    merged: &MergedNative,
    plt: &[PltTrampoline],
    text_abs: TextAbsolute,
) -> Result<SynthFixups, C5Error> {
    let mut got_fixups: Vec<GotFixup> = Vec::new();
    let mut base_fixups: Vec<crate::badc_codegen::BaseFixup> = Vec::new();
    let mut got_rel: Vec<crate::badc_codegen::ImageRelField> = Vec::new();
    let mut got_pcrel: Vec<crate::badc_codegen::GotPcRelFixup> = Vec::new();
    let mut data_fixups: Vec<DataFixup> = Vec::new();
    let mut func_fixups: Vec<FuncFixup> = Vec::new();
    let mut text_pcrel: Vec<crate::badc_codegen::TextPcRelReloc> = Vec::new();
    let mut text_abs_relocs: Vec<crate::badc_codegen::TextAbsReloc> = Vec::new();

    for tramp in plt {
        got_fixups.push(GotFixup {
            instr_offset: tramp.text_offset,
            part: AddrPart::Whole,
            import_index: tramp.import_index,
            // Trampolines are branched to via the IAT, not read as
            // data; the writer patches them with an IAT lookup.
            is_data_load: false,
        });
    }

    for reloc in &merged.pending_imports {
        if let Some(field) = image_base_field(merged, reloc)? {
            got_rel.push(field);
            continue;
        }
        // A parked pc-relative data word (`.long x - .` / `.quad x - .`
        // in an executable section, target in the data-byte space) is a
        // plain field, not one of the per-arch instruction shapes below.
        if reloc.import_index == usize::MAX
            && matches!(
                reloc.target_section,
                NativeSymSection::RoData | NativeSymSection::Data | NativeSymSection::Bss
            )
            && let Some((width, _)) = super::link::pcrel_data_field(merged.machine, reloc.rtype)
        {
            text_pcrel.push(crate::badc_codegen::TextPcRelReloc {
                site_text_offset: reloc.text_offset,
                target_data_offset: reloc.addend as u64,
                target_anchor: reloc.anchor as u64,
                width: width as u8,
            });
            continue;
        }
        // A parked absolute form in an executable section: its value is
        // an address, so it goes to the writer only where the image's
        // placement supplies one.
        if reloc.import_index == usize::MAX
            && text_abs.admits(merged.machine, reloc.rtype)
            && let Some(target_in_text) = match reloc.target_section {
                NativeSymSection::Text => Some(true),
                NativeSymSection::RoData
                | NativeSymSection::RelRo
                | NativeSymSection::Data
                | NativeSymSection::Bss => Some(false),
                _ => None,
            }
        {
            text_abs_relocs.push(crate::badc_codegen::TextAbsReloc {
                site_text_offset: reloc.text_offset,
                target_offset: reloc.addend as u64,
                target_anchor: reloc.anchor as u64,
                target_in_text,
                rtype: reloc.rtype,
            });
            continue;
        }
        if merged.machine == NativeMachine::X86_64
            && let Some(field) = x86_64_got_rel_field(merged, reloc, text_abs)?
        {
            got_rel.push(field);
            continue;
        }
        // An x86-64 slot read the object's code already addresses through
        // the GOT: its instruction is final, so the field takes the
        // import's slot whatever the instruction is. A thread-local's
        // initial-exec slot holds its offset from the thread pointer.
        if reloc.slot_load
            && reloc.target_section == NativeSymSection::Undef
            && merged.machine == NativeMachine::X86_64
            && (super::got_relax::is_x86_64_got_pcrel(reloc.rtype)
                || reloc.rtype == R_X86_64_GOTTPOFF)
        {
            got_pcrel.push(crate::badc_codegen::GotPcRelFixup {
                site_text_offset: reloc.text_offset,
                import_index: reloc.import_index,
                addend: reloc.addend,
            });
            continue;
        }
        match merged.machine {
            NativeMachine::Aarch64 => {
                project_aarch64_pending(
                    merged,
                    reloc,
                    text_abs,
                    &mut got_fixups,
                    &mut base_fixups,
                    &mut data_fixups,
                    &mut func_fixups,
                )?;
            }
            NativeMachine::X86_64 => {
                project_x86_64_pending(
                    merged,
                    reloc,
                    text_abs,
                    &mut got_fixups,
                    &mut base_fixups,
                    &mut data_fixups,
                    &mut func_fixups,
                )?;
            }
        }
    }

    Ok(SynthFixups {
        got: got_fixups,
        base: base_fixups,
        got_rel,
        got_pcrel,
        data: data_fixups,
        func: func_fixups,
        text_pcrel,
        text_abs: text_abs_relocs,
    })
}

fn project_aarch64_pending(
    merged: &MergedNative,
    reloc: &super::link::PendingImportReloc,
    text_abs: TextAbsolute,
    got_fixups: &mut Vec<GotFixup>,
    base_fixups: &mut Vec<crate::badc_codegen::BaseFixup>,
    data_fixups: &mut Vec<DataFixup>,
    func_fixups: &mut Vec<FuncFixup>,
) -> Result<(), C5Error> {
    // Which field of the reference the relocation names, and whether it
    // addresses the GOT slot rather than the symbol itself.
    let (part, got_slot) = match reloc.rtype {
        R_AARCH64_ADR_PREL_PG_HI21 => (AddrPart::Page, false),
        R_AARCH64_ADR_GOT_PAGE | R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21 => (AddrPart::Page, true),
        R_AARCH64_ADD_ABS_LO12_NC => (AddrPart::InPage, false),
        R_AARCH64_LD64_GOT_LO12_NC | R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC => {
            (AddrPart::InPage, true)
        }
        // The PLT pass drains every import call; one still here is a
        // broken invariant. A parked *section* reference is not: it
        // reached a target whose runtime address only the writer
        // knows, and this writer has no fixup that carries it, so it
        // falls through to the declined arm.
        R_AARCH64_CALL26 | R_AARCH64_JUMP26 if reloc.target_section == NativeSymSection::Undef => {
            return Err(internal_err(
                MODULE,
                "synthesizer: an aarch64 branch reloc is still pending after the PLT \
                 pass -- emit_aarch64_plt should have drained it",
            ));
        }
        rtype if aarch64_ldst_lo12_scale(rtype).is_some() => (AddrPart::InPage, false),
        rtype => return Err(declined_reloc(merged, reloc, rtype, text_abs)),
    };
    // A GOT-slot relocation describes a reference resolved through a
    // slot; against a defined symbol there is no slot to name.
    if got_slot && reloc.target_section != NativeSymSection::Undef {
        return Err(declined_reloc(merged, reloc, reloc.rtype, text_abs));
    }
    // An `add` naming an import's slot by name takes the slot's address.
    if !got_slot
        && reloc.target_section == NativeSymSection::Undef
        && merged.slot_reads.contains(&reloc.text_offset)
    {
        base_fixups.push(crate::badc_codegen::BaseFixup {
            instr_offset: reloc.text_offset as usize,
            base: crate::badc_codegen::ImageAddr::ImportSlot(reloc.import_index),
            offset: reloc.addend,
            part,
        });
        return Ok(());
    }
    match reloc.target_section {
        NativeSymSection::Data | NativeSymSection::Bss => {
            data_fixups.push(DataFixup {
                instr_offset: reloc.text_offset as usize,
                data_offset: reloc.anchor as u64,
                addend: reloc.addend - reloc.anchor,
                part,
            });
            Ok(())
        }
        NativeSymSection::Text => {
            func_fixups.push(FuncFixup {
                instr_offset: reloc.text_offset as usize,
                target_native_offset: reloc.anchor as usize,
                addend: reloc.addend - reloc.anchor,
                part,
            });
            Ok(())
        }
        section @ (NativeSymSection::Got | NativeSymSection::ImageBase) => {
            base_fixups.push(crate::badc_codegen::BaseFixup {
                instr_offset: reloc.text_offset as usize,
                base: if section == NativeSymSection::Got {
                    crate::badc_codegen::ImageAddr::GotBase
                } else {
                    crate::badc_codegen::ImageAddr::ImageBase
                },
                offset: reloc.addend,
                part,
            });
            Ok(())
        }
        NativeSymSection::Undef => {
            // aarch64 loads the slot via adrp + ldr for both call
            // thunks and data references, so the data-load flag is
            // irrelevant here.
            got_fixups.push(GotFixup {
                instr_offset: reloc.text_offset as usize,
                part,
                import_index: reloc.import_index,
                is_data_load: false,
            });
            Ok(())
        }
        _ => Err(declined_reloc(merged, reloc, reloc.rtype, text_abs)),
    }
}

/// Whether the image a target and output kind produce can hold an
/// absolute reference from an executable section. The merge pass parks
/// every such reference (`link.rs::needs_image_base`) because its value
/// is an address; the output kind, known only here, decides whether an
/// address exists to write.
#[derive(Clone, Copy)]
enum TextAbsolute {
    /// PE: `.reloc` base relocations cover every section, so a plain
    /// field rides a [`crate::badc_codegen::TextAbsReloc`] to the writer.
    Representable,
    /// An ELF executable at its link address (`-no-pie`,
    /// `--freestanding`): a plain field and an aarch64 MOVW group both
    /// take the address at link time.
    Placed,
    /// ELF `ET_DYN` and Mach-O `MH_PIE`: the loader picks the base and
    /// neither format admits a relocation against an executable
    /// section. `shared` picks the output kind the diagnostic names.
    RejectedInPie { shared: bool },
}

impl TextAbsolute {
    fn for_output(target: Target, output_kind: OutputKind, exec_form: ExecForm) -> Self {
        let shared = output_kind == OutputKind::SharedLibrary;
        let placed_elf = exec_form.placed()
            && !shared
            && matches!(target, Target::ElfAarch64(_) | Target::ElfX64(_));
        if target.is_windows() {
            TextAbsolute::Representable
        } else if placed_elf {
            TextAbsolute::Placed
        } else {
            TextAbsolute::RejectedInPie { shared }
        }
    }

    /// Whether the writer takes `rtype` as an absolute text form.
    fn admits(self, machine: NativeMachine, rtype: u32) -> bool {
        let plain_field = super::image::abs_field(machine, rtype).is_some();
        match self {
            TextAbsolute::Representable => plain_field,
            TextAbsolute::Placed => {
                plain_field
                    || (machine == NativeMachine::Aarch64 && aarch64_movw_field(rtype).is_some())
            }
            TextAbsolute::RejectedInPie { .. } => false,
        }
    }
}

/// A relocation the writer declines. An absolute form the output
/// format cannot express at all is reported as that constraint; every
/// other form is unsupported input -- badc's invariants are intact,
/// the object is simply outside the supported set.
fn declined_reloc(
    merged: &MergedNative,
    reloc: &super::link::PendingImportReloc,
    rtype: u32,
    text_abs: TextAbsolute,
) -> C5Error {
    use super::object::RelocOrigin;
    let name = reloc
        .sym_name
        .as_deref()
        .unwrap_or_else(|| super::link::import_name(merged, reloc.import_index));
    let (source, section, offset) = merged
        .section_map
        .locate_text(reloc.text_offset)
        .unwrap_or(("", ".text", reloc.text_offset));
    let site =
        RelocOrigin::in_named_section(source, section).at(merged.machine, rtype, name, offset);
    // A MOVW group holds one 16-bit slice of an absolute value, so it
    // is an absolute form even though no plain data field describes it.
    let absolute = super::image::abs_field(merged.machine, rtype).is_some()
        || (merged.machine == NativeMachine::Aarch64 && aarch64_movw_field(rtype).is_some());
    match text_abs {
        TextAbsolute::RejectedInPie { shared } if absolute => site.absolute_in_pie(shared),
        _ => site.unsupported(),
    }
}

/// An arm64 relocation naming the page or the in-page offset of an address.
fn aarch64_addr_part(rtype: u32) -> bool {
    matches!(
        rtype,
        R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
    ) || aarch64_ldst_lo12_scale(rtype).is_some()
}

/// The field a parked reference holds when it is measured from or to the
/// PE image base: an image-relative address (`IMAGE_REL_*_ADDR32NB`), or
/// the x86-64 RIP-relative distance to `__ImageBase`. `None` for any
/// other form; an arm64 `adrp` / in-page pair naming `__ImageBase` takes
/// a [`crate::badc_codegen::BaseFixup`].
fn image_base_field(
    merged: &MergedNative,
    reloc: &super::link::PendingImportReloc,
) -> Result<Option<crate::badc_codegen::ImageRelField>, C5Error> {
    use crate::badc_codegen::{ImageAddr, ImageRelField};
    let x86 = merged.machine == NativeMachine::X86_64;
    if !x86 && reloc.target_section == NativeSymSection::ImageBase && aarch64_addr_part(reloc.rtype)
    {
        return Ok(None);
    }
    let (to, from, addend) = match (reloc.rtype, reloc.target_section) {
        (R_X86_64_PC32 | R_X86_64_PLT32, NativeSymSection::ImageBase) if x86 => {
            (ImageAddr::ImageBase, ImageAddr::Site, reloc.addend)
        }
        (R_PE_ADDR32NB, NativeSymSection::ImageBase) => {
            (ImageAddr::ImageBase, ImageAddr::ImageBase, reloc.addend)
        }
        (R_PE_ADDR32NB, NativeSymSection::Text) => (
            ImageAddr::Text(reloc.anchor as u64),
            ImageAddr::ImageBase,
            reloc.addend - reloc.anchor,
        ),
        (
            R_PE_ADDR32NB,
            NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss,
        ) => (
            ImageAddr::Data(reloc.anchor as u64),
            ImageAddr::ImageBase,
            reloc.addend - reloc.anchor,
        ),
        (R_PE_ADDR32NB, _) | (_, NativeSymSection::ImageBase) => {
            return Err(declined_reloc(
                merged,
                reloc,
                reloc.rtype,
                TextAbsolute::Representable,
            ));
        }
        _ => return Ok(None),
    };
    Ok(Some(ImageRelField {
        site_text_offset: reloc.text_offset,
        to,
        from,
        addend,
        width: 4,
    }))
}

/// The field of an x86-64 relocation measured from or to the GOT base,
/// or `None` for any other form. The merge resolved the symbol: a
/// section target's offset rides in `addend`, a GOT64 against a symbol
/// the link defines became a GOTOFF64 against its slot, a PLTOFF64
/// against an import names the import's call stub, and an unresolved
/// weak symbol is the constant 0 (`Abs`).
fn x86_64_got_rel_field(
    merged: &MergedNative,
    reloc: &super::link::PendingImportReloc,
    text_abs: TextAbsolute,
) -> Result<Option<crate::badc_codegen::ImageRelField>, C5Error> {
    use crate::badc_codegen::{ImageAddr, ImageRelField};
    let (to, from, addend, width) = match (reloc.rtype, reloc.target_section) {
        (R_X86_64_GOTPC32, NativeSymSection::Got) => {
            (ImageAddr::GotBase, ImageAddr::Site, reloc.addend, 4)
        }
        (R_X86_64_GOTPC64, NativeSymSection::Got) => {
            (ImageAddr::GotBase, ImageAddr::Site, reloc.addend, 8)
        }
        (R_X86_64_GOTOFF64 | R_X86_64_PLTOFF64, NativeSymSection::Text) => (
            ImageAddr::Text(reloc.addend as u64),
            ImageAddr::GotBase,
            0,
            8,
        ),
        (
            R_X86_64_GOTOFF64,
            NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss,
        ) => (
            ImageAddr::Data(reloc.anchor as u64),
            ImageAddr::GotBase,
            reloc.addend - reloc.anchor,
            8,
        ),
        (R_X86_64_GOTOFF64 | R_X86_64_PLTOFF64, NativeSymSection::Abs) => (
            ImageAddr::Absolute(reloc.addend as u64),
            ImageAddr::GotBase,
            0,
            8,
        ),
        (R_X86_64_GOT64, NativeSymSection::Undef) if reloc.slot_load => (
            ImageAddr::ImportSlot(reloc.import_index),
            ImageAddr::GotBase,
            reloc.addend,
            8,
        ),
        (
            R_X86_64_GOTPC32 | R_X86_64_GOTPC64 | R_X86_64_GOTOFF64 | R_X86_64_GOT64
            | R_X86_64_PLTOFF64,
            _,
        ) => return Err(declined_reloc(merged, reloc, reloc.rtype, text_abs)),
        _ => return Ok(None),
    };
    Ok(Some(ImageRelField {
        site_text_offset: reloc.text_offset,
        to,
        from,
        addend,
        width,
    }))
}

fn project_x86_64_pending(
    merged: &MergedNative,
    reloc: &super::link::PendingImportReloc,
    text_abs: TextAbsolute,
    got_fixups: &mut Vec<GotFixup>,
    base_fixups: &mut Vec<crate::badc_codegen::BaseFixup>,
    data_fixups: &mut Vec<DataFixup>,
    func_fixups: &mut Vec<FuncFixup>,
) -> Result<(), C5Error> {
    // Per SysV AMD64 psABI ch. 4.4 the `r_offset` of R_X86_64_PC32
    // and R_X86_64_PLT32 names the byte location of the 32-bit
    // displacement field, not the instruction start. The writer's
    // `patch_addr_load` / `patch_iat_lookup` / function-pointer
    // patchers take the instruction start, so each x86_64 form steps
    // back from the displacement to the instruction's first byte:
    //   * `lea reg, [rip + disp32]`  -- 7-byte REX form, disp32 at +3
    //   * `mov reg, [rip + disp32]`  -- same shape, unrelaxed GOT load
    //   * `call rel32`                -- 5-byte form,    disp32 at +1
    // R_X86_64_PC32 / R_X86_64_PLT32 store the addend as
    // `target_offset - 4` so the linker's `S + A - P` reproduces the
    // CPU's RIP-relative semantics (rip points at the next
    // instruction, four bytes past the displacement field). The
    // writer's data / function patchers operate on the actual
    // target offset within the merged section, so add 4 back here.
    let target_byte_offset = reloc.addend.wrapping_add(4);
    // A data reference of any instruction names its displacement field.
    if reloc.rtype == R_X86_64_PC32
        && matches!(
            reloc.target_section,
            NativeSymSection::Data | NativeSymSection::Bss
        )
    {
        data_fixups.push(DataFixup {
            instr_offset: reloc.text_offset as usize,
            data_offset: reloc.anchor as u64,
            addend: target_byte_offset - reloc.anchor,
            part: AddrPart::Disp32,
        });
        return Ok(());
    }
    let instr_back_off = match reloc.rtype {
        R_X86_64_PC32 | R_X86_64_GOTPCREL | R_X86_64_REX_GOTPCRELX => 3,
        R_X86_64_PLT32 => 1,
        other => return Err(declined_reloc(merged, reloc, other, text_abs)),
    };
    let instr_offset = (reloc.text_offset as usize)
        .checked_sub(instr_back_off)
        .ok_or_else(|| {
            internal_err(MODULE, &alloc::format!(
                "synthesizer: x86_64 reloc text_offset {} underflows instr-start adjustment by {}",
                reloc.text_offset,
                instr_back_off
            ))
        })?;
    match reloc.target_section {
        NativeSymSection::Data | NativeSymSection::Bss => {
            data_fixups.push(DataFixup {
                instr_offset,
                data_offset: reloc.anchor as u64,
                addend: target_byte_offset - reloc.anchor,
                part: AddrPart::Whole,
            });
            Ok(())
        }
        NativeSymSection::Text => {
            func_fixups.push(FuncFixup {
                instr_offset,
                target_native_offset: reloc.anchor as usize,
                addend: target_byte_offset - reloc.anchor,
                part: AddrPart::Whole,
            });
            Ok(())
        }
        NativeSymSection::Got => {
            base_fixups.push(crate::badc_codegen::BaseFixup {
                instr_offset,
                base: crate::badc_codegen::ImageAddr::GotBase,
                offset: target_byte_offset,
                part: AddrPart::Whole,
            });
            Ok(())
        }
        NativeSymSection::Undef => {
            // A slot-read site re-parked by `emit_x86_64_plt` reaches
            // here with no call thunk; it ends as a
            // `mov reg, [rip+disp32]` loading the IAT slot's value. A
            // branch flows through its trampoline GotFixup instead and
            // takes the IAT-lookup form.
            got_fixups.push(GotFixup {
                instr_offset,
                part: AddrPart::Whole,
                import_index: reloc.import_index,
                is_data_load: reloc.slot_load,
            });
            Ok(())
        }
        other => Err(internal_err(
            MODULE,
            &alloc::format!("synthesizer: x86_64 reloc targeting {other:?} not supported"),
        )),
    }
}

fn synth_relocs(merged: &MergedNative) -> (Vec<DataReloc>, Vec<CodeReloc>) {
    synth_abs_relocs(&merged.data_abs_relocs)
}

/// Split resolved absolute relocations into the data- and code-target
/// lists the writers take. Shared by the `.data` slots and the
/// `_Thread_local` template's, whose targets resolve identically.
fn synth_abs_relocs(relocs: &[DataAbsReloc]) -> (Vec<DataReloc>, Vec<CodeReloc>) {
    let mut data_relocs: Vec<DataReloc> = Vec::new();
    let mut code_relocs: Vec<CodeReloc> = Vec::new();
    for r in relocs {
        // `MergedTarget::Data` is already the unified data-byte offset
        // the per-format writers' data-offset-to-vaddr map takes, zero-
        // fill tail included; no per-section bias is applied here.
        match r.target {
            MergedTarget::Data(off) => {
                let anchor = match r.anchor {
                    MergedTarget::Data(a) => a,
                    MergedTarget::Text(_) => off,
                };
                data_relocs.push(DataReloc {
                    data_offset: r.slot_offset,
                    target_offset: off as u64,
                    target_anchor: anchor as u64,
                    target_sym: None,
                });
            }
            MergedTarget::Text(off) => {
                // The symbol's text offset, and an addend that may leave the text.
                let anchor = match r.anchor {
                    MergedTarget::Text(a) => a,
                    MergedTarget::Data(_) => off,
                };
                code_relocs.push(CodeReloc {
                    data_offset: r.slot_offset,
                    target_ent_pc: anchor as u64,
                    addend: off.wrapping_sub(anchor),
                });
            }
        }
    }
    (data_relocs, code_relocs)
}

/// `code_relocs` and `exports` reference functions by `ent_pc`, and the
/// writer reads the map at that PC for the native code offset. A link's PC
/// is already the offset within the merged text, so each PC a consumer
/// names maps to itself; a PC in range that none names has no entry and
/// surfaces as a "missing ent_pc" error if a writer reaches it.
fn synth_pc_to_native(
    text: &[u8],
    code_relocs: &[CodeReloc],
    exports: &[ExportedFunction],
) -> PcMap {
    let mut map = PcMap::sparse();
    if code_relocs.is_empty() && exports.is_empty() {
        return map;
    }
    for r in code_relocs {
        map.set(r.target_ent_pc as usize, r.target_ent_pc as usize);
    }
    for e in exports {
        map.set(e.ent_pc, e.ent_pc);
    }
    map.extend_to(text.len());
    map
}

/// Surface user-defined Text-section symbols as ExportedFunction
/// entries so the per-format writer emits them into the static
/// symbol table (`nm` / `lldb image lookup`). The synthesizer
/// includes every Text-section merged symbol regardless of whether
/// the program asked for `#pragma export`, so the resulting
/// executable carries every function name under `nm -a`.
fn synth_exports(
    merged: &MergedNative,
    export_all: bool,
    output_kind: OutputKind,
) -> Vec<ExportedFunction> {
    // Promote the source-declared `#pragma export` names (unioned by
    // the linker into `merged.exports`) to export-table records,
    // resolving each to its `.text`-defined entry. Names that resolve
    // to a non-text or undefined symbol are skipped, as is any
    // definition whose visibility keeps it out of the dynamic scope.
    let mut exports: Vec<ExportedFunction> = Vec::new();
    let mut seen: alloc::collections::BTreeSet<String> = alloc::collections::BTreeSet::new();
    for name in &merged.exports {
        if let Some(sym) = merged.defined.get(name)
            && sym.section == NativeSymSection::Text
            && exports_definition(sym, true, false, false)
            && seen.insert(name.clone())
        {
            exports.push(ExportedFunction {
                name: name.clone(),
                ent_pc: sym.value as usize,
            });
        }
    }
    // `/EXPORT:name=target` exports the function `target` as `name`.
    for a in &merged.export_aliases {
        if let Some(sym) = merged.defined.get(&a.target)
            && sym.section == NativeSymSection::Text
            && seen.insert(a.name.clone())
        {
            exports.push(ExportedFunction {
                name: a.name.clone(),
                ent_pc: sym.value as usize,
            });
        }
    }
    // `--export-all` on a shared library exports every global text
    // function, including those linked from pre-built objects (which carry
    // no per-symbol `#pragma export` flag). Executables ignore this list.
    if export_all && output_kind == OutputKind::SharedLibrary {
        for (name, sym) in &merged.defined {
            if !name.is_empty()
                && exports_definition(sym, false, true, false)
                && seen.insert(name.clone())
            {
                exports.push(ExportedFunction {
                    name: name.clone(),
                    ent_pc: sym.value as usize,
                });
            }
        }
    }
    exports
}

/// Per-import trampoline offsets aligned with `merged.imports`.
/// `None` for an import no trampoline was emitted for (a data import
/// bound through the GOT/IAT), so a writer never fabricates a text
/// symbol at the slot's default offset for it.
fn synth_plt_offsets(
    merged: &MergedNative,
    plt: &[PltTrampoline],
) -> Result<Vec<Option<usize>>, C5Error> {
    let mut offsets = alloc::vec![None; merged.imports.len()];
    for t in plt {
        if t.import_index >= offsets.len() {
            return Err(internal_err(
                MODULE,
                &alloc::format!(
                    "PLT trampoline references import index {} out of range ({} imports)",
                    t.import_index,
                    offsets.len(),
                ),
            ));
        }
        offsets[t.import_index] = Some(t.text_offset);
    }
    Ok(offsets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_backend::linker::link::MergedSymbol;

    /// A link's PCs are offsets into the merged code, so its PC map names
    /// the relocation targets and the exports alone and reads as the table
    /// over the whole text that it replaces: an entry of one word a code
    /// byte, `usize::MAX` between the named ones.
    #[test]
    fn the_links_pc_map_holds_only_the_pcs_it_names() {
        let text = alloc::vec![0u8; 1 << 20];
        let relocs = [CodeReloc {
            data_offset: 0,
            target_ent_pc: 0x8000,
            addend: 0,
        }];
        let exports = [ExportedFunction {
            name: "f".into(),
            ent_pc: 0x100,
        }];
        let map = synth_pc_to_native(&text, &relocs, &exports);
        let mut table = alloc::vec![usize::MAX; text.len()];
        (table[0x100], table[0x8000]) = (0x100, 0x8000);
        assert!(matches!(&map, PcMap::Sparse { at, .. } if at.len() == 2));
        assert_eq!(map.len(), table.len());
        for pc in [0, 0xff, 0x100, 0x101, 0x8000, text.len() - 1, text.len()] {
            assert_eq!(map.get(pc), table.get(pc), "pc {pc:#x}");
        }
        assert_eq!((map[0x100], map[5]), (0x100, usize::MAX));
        // The code length ends the map, and a PC past the text extends it.
        let (mut map, mut table) = (map, table);
        map.push(text.len());
        table.push(text.len());
        map.set(text.len() + 8, 7);
        table.resize(text.len() + 9, usize::MAX);
        table[text.len() + 8] = 7;
        assert_eq!((map.len(), map.last()), (table.len(), table.last()));
        assert_eq!(map.get(text.len()), table.get(text.len()));
        assert_eq!(map.get(text.len() + 3), table.get(text.len() + 3));
        assert!(synth_pc_to_native(&text, &[], &[]).get(0).is_none());
    }

    fn tiny_aarch64_main() -> MergedNative {
        let mut defined = alloc::collections::BTreeMap::new();
        defined.insert(
            "main".to_string(),
            MergedSymbol {
                section: NativeSymSection::Text,
                value: 0,
                size: 8,
                kind: STT_FUNC,
                visibility: 0,
                weak: false,
            },
        );
        MergedNative {
            applied_text_relocs: Vec::new(),
            thunk_islands: Default::default(),
            named_sections: Vec::new(),
            named_code_sections: Vec::new(),
            export_forms: Vec::new(),
            resources: Vec::new(),
            text_align: 16,
            // aarch64: `mov w0, #42; ret`.
            text: alloc::vec![0x40, 0x05, 0x80, 0x52, 0xc0, 0x03, 0x5f, 0xd6],
            data: alloc::vec![],
            data_ro_len: 0,
            data_relro_len: 0,
            data_align: 8,
            bss_size: 0,
            defined,
            imports: alloc::vec![],
            pending_imports: alloc::vec![],
            data_abs_relocs: alloc::vec![],
            image_base_slots: alloc::vec![],
            tls_image_base_slots: alloc::vec![],
            data_pcrel_relocs: alloc::vec![],
            data_import_refs: alloc::vec![],
            tls_data_import_refs: alloc::vec![],
            data_import_rva_refs: alloc::vec![],
            machine: NativeMachine::Aarch64,
            import_dylib_map: alloc::collections::BTreeMap::new(),
            import_symbols: alloc::collections::BTreeMap::new(),
            import_ordinals: alloc::collections::BTreeMap::new(),
            import_hints: Default::default(),
            import_versions: Default::default(),
            flat_imports: alloc::collections::BTreeSet::new(),
            weak_imports: alloc::collections::BTreeSet::new(),
            exports: alloc::vec![],
            export_aliases: alloc::vec![],
            shared_names: Default::default(),
            tls_index_fixups: alloc::vec![],
            macho_tlv_descriptors: alloc::vec![],
            macho_tlv_fixups: alloc::vec![],
            copy_relocs: alloc::vec![],
            copy_libraries: Default::default(),
            object_imports: alloc::collections::BTreeSet::new(),
            stub_address_imports: alloc::collections::BTreeSet::new(),
            slot_reads: Default::default(),
            warnings: Default::default(),
            preemptible_imports: alloc::collections::BTreeSet::new(),
            tls_imports: alloc::collections::BTreeSet::new(),
            tls_got: Vec::new(),
            tls_got_fields: Vec::new(),
            static_tls: false,
            tls_defined: Default::default(),
            dylibs: alloc::vec![],
            rpath: alloc::vec![],
            main_executable: None,
            weak_dylibs: Default::default(),
            debug_info: alloc::vec![],
            debug_abbrev: alloc::vec![],
            debug_line: alloc::vec![],
            debug_str: alloc::vec![],
            debug_info_bases: alloc::vec![],
            debug_abbrev_bases: alloc::vec![],
            debug_line_bases: alloc::vec![],
            debug_info_relocs: alloc::vec![],
            debug_line_relocs: alloc::vec![],
            debug_other: alloc::vec![],
            unit_for_debug_info_reloc: alloc::vec![],
            unit_for_debug_line_reloc: alloc::vec![],
            debug_info_text_relocs: alloc::vec![],
            debug_info_data_relocs: alloc::vec![],
            debug_line_text_relocs: alloc::vec![],
            prologue_ends: crate::hash::HashMap::default(),
            early_returns: crate::hash::HashMap::default(),
            unwind: crate::hash::HashMap::default(),
            seh_rows: alloc::vec::Vec::new(),
            local_funcs: alloc::vec::Vec::new(),
            symbols: alloc::vec::Vec::new(),
            tls_data: alloc::vec![],
            tls_init_size: 0,
            tls_zero_fill_len: 0,
            tls_align: 8,
            tls_abs_relocs: Vec::new(),
            init_fini_arrays: Default::default(),
            section_map: Default::default(),
            exec_stack_input: None,
            compact_unwind: Vec::new(),
            eh_frame: Vec::new(),
            pe_unwind: Vec::new(),
            guard_cf: None,
        }
    }

    #[test]
    fn synth_resolves_entry_offset() {
        let merged = tiny_aarch64_main();
        let off = resolve_entry_offset(&merged, "main", None).expect("entry resolves");
        assert_eq!(off, 0);
    }

    #[test]
    fn synth_rejects_missing_entry() {
        let merged = tiny_aarch64_main();
        let err = resolve_entry_offset(&merged, "no_such", None).expect_err("rejects");
        let msg = alloc::format!("{}", err);
        assert!(msg.contains("not defined"), "unexpected error: {msg}");
        assert!(msg.contains("--entry=<symbol>"), "unexpected error: {msg}");
        assert!(msg.contains("-e <symbol>"), "unexpected error: {msg}");
        assert!(
            msg.contains("#pragma entrypoint(<symbol>)"),
            "unexpected error: {msg}"
        );
        assert!(
            !msg.contains("internal"),
            "a missing entry is not an internal error: {msg}"
        );
    }

    #[test]
    fn synth_missing_entry_names_the_subsystems_conventional_entry() {
        let mut merged = tiny_aarch64_main();
        let sym = merged.defined["main"];
        merged.defined.insert("efi_main".to_string(), sym);
        merged.defined.remove("main");
        let err = resolve_entry_offset(
            &merged,
            "main",
            Some(crate::badc_codegen::target::Subsystem::EfiApplication),
        )
        .expect_err("rejects");
        let msg = alloc::format!("{err}");
        assert!(
            msg.contains("the inputs define `efi_main`, the conventional entry"),
            "unexpected error: {msg}"
        );
    }

    #[test]
    fn synth_rejects_target_machine_mismatch() {
        let mut merged = tiny_aarch64_main();
        merged.machine = NativeMachine::X86_64;
        let err = check_target_machine(Target::MacOSAarch64, merged.machine)
            .expect_err("mismatch rejected");
        let msg = alloc::format!("{}", err);
        assert!(msg.contains("expects"), "unexpected error: {msg}");
    }

    #[test]
    fn synth_imports_picks_libsystem_for_macos() {
        let mut merged = tiny_aarch64_main();
        // The .o writer stores each libc import under the
        // target's `real_symbol` from `#pragma binding`; the
        // synthesizer passes the name through verbatim.
        merged.imports = alloc::vec!["_malloc".to_string()];
        let imports = synth_imports(&merged, Target::MacOSAarch64).expect("synth");
        assert_eq!(imports.dylibs.len(), 1);
        assert!(
            imports.dylibs[0].path.contains("libSystem"),
            "unexpected dylib path: {}",
            imports.dylibs[0].path
        );
        assert_eq!(imports.imports.len(), 1);
        assert_eq!(imports.imports[0].real_symbol, "_malloc");
    }

    #[test]
    fn synth_imports_no_underscore_for_linux() {
        let mut merged = tiny_aarch64_main();
        merged.imports = alloc::vec!["malloc".to_string()];
        let imports = synth_imports(&merged, Target::LinuxAarch64).expect("synth");
        assert_eq!(imports.imports[0].real_symbol, "malloc");
    }

    #[test]
    fn synth_imports_marks_flat_lookup() {
        // A host symbol a shared library references (recorded in
        // `flat_imports`) is flagged for flat-namespace resolution and,
        // on Mach-O, gains the leading underscore the loader matches
        // against the host's exported name. ELF keeps the name verbatim.
        let mut merged = tiny_aarch64_main();
        merged.imports = alloc::vec!["ext_to_index".to_string(), "\u{1}raw_ext".to_string()];
        merged.flat_imports.insert("ext_to_index".to_string());
        merged.flat_imports.insert("\u{1}raw_ext".to_string());
        let mac = synth_imports(&merged, Target::MacOSAarch64).expect("synth");
        assert!(mac.imports[0].flat_lookup, "must be flat-lookup on macOS");
        assert_eq!(mac.imports[0].real_symbol, "_ext_to_index");
        // A raw name is the symbol as written.
        assert_eq!(mac.imports[1].real_symbol, "raw_ext");
        let elf = synth_imports(&merged, Target::LinuxAarch64).expect("synth");
        assert!(elf.imports[0].flat_lookup, "must be flat-lookup on ELF");
        assert_eq!(elf.imports[0].real_symbol, "ext_to_index");
    }

    /// A reference the linker resolved against a library that states
    /// its own spelling imports that symbol, whatever the target: the
    /// library's description outranks the per-target default the
    /// branch above applies.
    #[test]
    fn synth_imports_take_the_library_spelling() {
        let mut merged = tiny_aarch64_main();
        merged.imports = alloc::vec!["write".to_string()];
        merged.flat_imports.insert("write".to_string());
        merged
            .import_symbols
            .insert("write".to_string(), "_write".to_string());
        for target in [
            Target::WindowsAarch64,
            Target::MacOSAarch64,
            Target::LinuxAarch64,
        ] {
            let imports = synth_imports(&merged, target).expect("synth");
            assert_eq!(
                imports.imports[0].real_symbol,
                "_write",
                "{}",
                target.id_str()
            );
        }
    }

    /// A non-flat import missing from the routing map is defaulted to
    /// dylib 0 only when a single dylib leaves no choice; with several
    /// dylibs the old `unwrap_or(0)` silently misrouted the binding.
    #[test]
    fn synth_imports_unmapped_routing() {
        let mut merged = tiny_aarch64_main();
        merged.imports = alloc::vec!["puts".to_string()];
        merged.dylibs = alloc::vec!["/usr/lib/libSystem.B.dylib".to_string()];
        let single = synth_imports(&merged, Target::MacOSAarch64).expect("single dylib routes");
        assert_eq!(single.imports[0].dylib_index, 0);

        merged.dylibs.push("/usr/lib/libother.dylib".to_string());
        let err = synth_imports(&merged, Target::MacOSAarch64).expect_err("ambiguous miss");
        assert!(
            alloc::format!("{err}").contains("puts"),
            "error must name the import: {err}"
        );

        // A flat-lookup import binds through the loader's global scope;
        // the ordinal is unread, so the miss is fine.
        merged.flat_imports.insert("puts".to_string());
        let flat = synth_imports(&merged, Target::MacOSAarch64).expect("flat import routes");
        assert!(flat.imports[0].flat_lookup);

        // A mapped import routes as recorded.
        merged.flat_imports.clear();
        merged.import_dylib_map.insert("puts".to_string(), 1);
        let mapped = synth_imports(&merged, Target::MacOSAarch64).expect("mapped");
        assert_eq!(mapped.imports[0].dylib_index, 1);
    }

    /// `synth_plt_offsets` keeps a `None` slot for an import without a
    /// trampoline (a data import) so no writer fabricates a text symbol
    /// at the slot's default offset for it.
    #[test]
    fn synth_plt_offsets_leaves_untrampolined_imports_none() {
        let mut merged = tiny_aarch64_main();
        merged.imports = alloc::vec!["environ".to_string(), "malloc".to_string()];
        let plt = alloc::vec![PltTrampoline {
            text_offset: 0x40,
            import_index: 1,
        }];
        let offsets = synth_plt_offsets(&merged, &plt).expect("offsets");
        assert_eq!(offsets, alloc::vec![None, Some(0x40)]);

        let bad = alloc::vec![PltTrampoline {
            text_offset: 0x40,
            import_index: 7,
        }];
        assert!(synth_plt_offsets(&merged, &bad).is_err());
    }

    #[test]
    fn synth_exports_resolves_pragma_export_names_only() {
        // synth_exports promotes the `#pragma export` union
        // (merged.exports) to records, resolving each against the
        // defined table. A text symbol not named by an export stays
        // private; a name resolving to a data symbol is dropped; an
        // exported text symbol is surfaced with its entry offset.
        let mut merged = tiny_aarch64_main();
        merged.defined.insert(
            "helper".to_string(),
            MergedSymbol {
                section: NativeSymSection::Text,
                value: 0x40,
                size: 16,
                kind: STT_FUNC,
                visibility: 0,
                weak: false,
            },
        );
        merged.defined.insert(
            "g_count".to_string(),
            MergedSymbol {
                section: NativeSymSection::Data,
                value: 0,
                size: 4,
                kind: STT_OBJECT,
                visibility: 0,
                weak: false,
            },
        );
        // `main` is defined but not exported; `helper` and `g_count`
        // are named by `#pragma export`, but `g_count` is data.
        merged.exports = alloc::vec!["helper".to_string(), "g_count".to_string()];
        let exports = synth_exports(&merged, false, OutputKind::SharedLibrary);
        let names: alloc::vec::Vec<&str> = exports.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"helper"), "exported text symbol missing");
        assert_eq!(
            exports.iter().find(|e| e.name == "helper").unwrap().ent_pc,
            0x40,
            "helper export resolved to the wrong entry offset"
        );
        assert!(
            !names.contains(&"main"),
            "non-exported symbol must stay private"
        );
        assert!(
            !names.contains(&"g_count"),
            "data symbol named by export must be dropped"
        );
    }

    #[test]
    fn synth_exports_export_all_surfaces_every_text_global() {
        // `--export-all` on a shared library exports every global text
        // function, including ones with no `#pragma export` (a library
        // linked from pre-built objects), but never data globals.
        let mut merged = tiny_aarch64_main();
        merged.defined.insert(
            "helper".to_string(),
            MergedSymbol {
                section: NativeSymSection::Text,
                value: 0x40,
                size: 16,
                kind: STT_FUNC,
                visibility: 0,
                weak: false,
            },
        );
        merged.defined.insert(
            "g_count".to_string(),
            MergedSymbol {
                section: NativeSymSection::Data,
                value: 0,
                size: 4,
                kind: STT_OBJECT,
                visibility: 0,
                weak: false,
            },
        );
        // No `#pragma export` at all; `--export-all` carries them.
        let exports = synth_exports(&merged, true, OutputKind::SharedLibrary);
        let names: alloc::vec::Vec<&str> = exports.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"main"), "every text global must export");
        assert!(names.contains(&"helper"), "every text global must export");
        assert!(!names.contains(&"g_count"), "a data global must not export");
        // An executable ignores the export list, so export-all leaves it empty.
        assert!(
            synth_exports(&merged, true, OutputKind::Executable).is_empty(),
            "export-all populates the export list only for a shared library"
        );
    }

    /// A merged image with `n` functions, each 8 bytes of aarch64
    /// `mov w0, #42; ret`, with `main` first, plus one flat import and
    /// its trampoline so the writer emits the static symbol table.
    fn merged_with_functions(n: usize) -> (MergedNative, alloc::vec::Vec<PltTrampoline>) {
        let mut merged = tiny_aarch64_main();
        merged.text = alloc::vec::Vec::with_capacity(n * 8 + 12);
        for _ in 0..n {
            merged
                .text
                .extend_from_slice(&[0x40, 0x05, 0x80, 0x52, 0xc0, 0x03, 0x5f, 0xd6]);
        }
        for i in 1..n {
            merged.defined.insert(
                alloc::format!("f{i:07}"),
                MergedSymbol {
                    section: NativeSymSection::Text,
                    value: (i * 8) as u64,
                    size: 8,
                    kind: STT_FUNC,
                    visibility: 0,
                    weak: false,
                },
            );
        }
        let tramp = merged.text.len();
        // adrp x16, 0 ; ldr x16, [x16] ; br x16 -- the shape
        // `emit_aarch64_plt` lays down and the writer patches.
        merged.text.extend_from_slice(&0x9000_0010u32.to_le_bytes());
        merged.text.extend_from_slice(&0xF940_0210u32.to_le_bytes());
        merged.text.extend_from_slice(&0xD61F_0200u32.to_le_bytes());
        merged.imports.push("host_fn".to_string());
        merged.flat_imports.insert("host_fn".to_string());
        (
            merged,
            alloc::vec![PltTrampoline {
                text_offset: tramp,
                import_index: 0,
            }],
        )
    }

    /// The static `.symtab` gives each function the span to the next
    /// code boundary. Locating that boundary must be a search over the
    /// sorted boundary list, not a scan from its front.
    ///
    /// One image of `SPLIT * N` functions is compared against `SPLIT`
    /// images of `N`: the two sides carry the same number of functions,
    /// so a per-function cost makes them equal, while a per-function
    /// scan makes the single large image `SPLIT` times dearer. Equal
    /// work per side also means equal exposure to the scheduler -- the
    /// suite runs its tests in parallel -- and the whole comparison is
    /// retried, since a complexity change exceeds the bound on every
    /// attempt and a load excursion does not.
    #[test]
    fn image_write_cost_is_subquadratic_in_function_count() {
        const N: usize = 5_000;
        const SPLIT: usize = 8;
        let once = |n: usize| {
            let (merged, plt) = merged_with_functions(n);
            let bytes = write_native_image_from_merged(
                &merged,
                &plt,
                "main",
                None,
                OutputKind::Executable,
                Target::LinuxAarch64,
                None,
            )
            .expect("image writes");
            assert!(!bytes.is_empty(), "image is non-empty");
        };
        let timed = |f: &dyn Fn()| -> f64 {
            let t = std::time::Instant::now();
            f();
            t.elapsed().as_secs_f64()
        };
        for attempt in 0..3 {
            let (mut split, mut whole) = (f64::MAX, f64::MAX);
            for _ in 0..3 {
                split = split.min(timed(&|| {
                    for _ in 0..SPLIT {
                        once(N)
                    }
                }));
                whole = whole.min(timed(&|| once(SPLIT * N)));
            }
            assert!(split > 0.0, "no measurable image-write cost to compare");
            if whole < split * 2.5 {
                return;
            }
            assert!(
                attempt < 2,
                "one image of {} functions cost {:.1}x {SPLIT} images of {N} \
                 ({split:.3e}s -> {whole:.3e}s)",
                SPLIT * N,
                whole / split,
            );
        }
    }
}
