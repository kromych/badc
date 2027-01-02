//! Object-file serialization: ELF, Mach-O, and PE containers plus DWARF
//! debug information.

/// The version every `.debug_info` and `.debug_line` unit header the
/// emitters write carries. The driver compares a `-gdwarf-<n>` against
/// it.
///
/// TODO: DWARF 2, 3 and 5 are not emitted. Each is a different unit
/// header, form set and `.debug_line` prologue.
pub const DWARF_VERSION: u16 = 4;

/// The width of a unit length and a section offset in what the
/// emitters write, which is the 32-bit DWARF format. The driver
/// compares `-gdwarf32` / `-gdwarf64` against it.
///
/// TODO: the 64-bit format is not emitted.
pub const DWARF_FORMAT_BITS: u8 = 32;

#[cfg(feature = "native-emit")]
pub(crate) mod arm64_unwind;
#[cfg(feature = "native-emit")]
pub(crate) mod code_signature;
#[cfg(feature = "native-emit")]
pub(crate) mod codeview;
pub(crate) mod crt_defined;
#[cfg(feature = "native-emit")]
pub(crate) mod crt_streams;
#[cfg(feature = "native-emit")]
pub(crate) mod debug_model;
#[cfg(feature = "native-emit")]
pub(crate) mod dwarf;
#[cfg(feature = "native-emit")]
pub(crate) mod dwarf_read;
#[cfg(feature = "native-emit")]
pub(crate) mod dwarf_reloc;
#[cfg(feature = "native-emit")]
pub(crate) mod eh_frame;
#[cfg(feature = "native-emit")]
pub(crate) mod elf;
pub(crate) mod elf_abi;
pub(crate) mod elf_class;
#[cfg(feature = "native-emit")]
pub(crate) mod elf_reloc;
#[cfg(feature = "native-emit")]
pub(crate) use crate::badc_codegen::elf_reloc_types;
#[cfg(feature = "native-emit")]
pub(crate) mod image;
#[cfg(feature = "native-emit")]
pub(crate) mod mach_o;
#[cfg(feature = "native-emit")]
pub(crate) mod nt_crt;
#[cfg(feature = "native-emit")]
pub(crate) mod pdb;
#[cfg(feature = "native-emit")]
pub(crate) mod pe;
#[cfg(feature = "native-emit")]
pub(crate) mod pe_rsrc;
#[cfg(feature = "native-emit")]
pub(crate) mod relr;
pub(crate) mod section_table;
pub(crate) mod sha1;
pub mod sha256;
#[cfg(feature = "std")]
pub(crate) mod so_versions;
#[cfg(feature = "std")]
pub(crate) mod strtab;
#[cfg(feature = "native-emit")]
pub(crate) mod unwind_info;
#[cfg(all(feature = "native-emit", feature = "target-wasm"))]
pub(crate) mod wasm;
pub(crate) mod weak_undef;
#[cfg(feature = "native-emit")]
pub(crate) mod xxh3;

#[cfg(feature = "native-emit")]
use crate::badc_codegen::diag::Code;
#[cfg(feature = "native-emit")]
use crate::badc_codegen::error::C5Error;
#[cfg(feature = "native-emit")]
use crate::badc_codegen::program::Program;

// Codegen output-contract types the writers and the emit driver consume,
// re-exported at object level so the moved files' `super::<item>` paths
// resolve.
#[cfg(feature = "native-emit")]
use crate::badc_codegen::asm_fold::{AsmLabelPlacement, bind_label_calls, fold_asm_sections};
#[cfg(all(test, feature = "native-emit"))]
pub(crate) use crate::badc_codegen::lower_for;
#[cfg(feature = "native-emit")]
pub(crate) use crate::badc_codegen::target::{Machine, Target};
#[cfg(feature = "native-emit")]
pub(crate) use crate::badc_codegen::{
    A64Unwind, Abi, AddrPart, Build, CopyRelocReq, DataFixup, DwarfTextReloc, DynamicExportSection,
    EarlyReturn, ElfTpoffFixup, ElfTpoffTarget, ExecForm, FnUnwind, FuncFixup, GotFixup,
    MachoTlvDescriptor, MachoTlvFixup, NativeOptions, OutputKind, PeUnwindRange, PeUnwindRef,
    PrologueStep, ResolvedImport, ResolvedImports, SehRow, TlsIndexFixup, UnitDef, UnitDefs,
    aarch64, x86_64,
};

/// Write the runtime address of a text-targeting DWARF placeholder over its
/// preserved location in a merged DWARF section.
#[cfg(feature = "native-emit")]
pub(crate) fn apply_merged_dwarf_text_reloc(
    section_bytes: &mut [u8],
    r: &DwarfTextReloc,
    text_vmaddr: u64,
) -> Result<(), C5Error> {
    let off = r.byte_offset as usize;
    let end = off.checked_add(r.width as usize).ok_or_else(|| {
        C5Error::internal(format!(
            "DWARF text reloc offset 0x{off:x} + width {} overflows",
            r.width,
        ))
    })?;
    if end > section_bytes.len() {
        return Err(C5Error::internal(format!(
            "DWARF text reloc past section end (offset 0x{off:x}, width {}, section length {})",
            r.width,
            section_bytes.len(),
        )));
    }
    let resolved = text_vmaddr.wrapping_add(r.merged_text_offset);
    let bytes = &resolved.to_le_bytes()[..r.width as usize];
    section_bytes[off..end].copy_from_slice(bytes);
    Ok(())
}

/// Apply a data-targeting DWARF placeholder once the writer can map a
/// merged data offset to its runtime address.
#[cfg(feature = "native-emit")]
pub(crate) fn apply_merged_dwarf_data_reloc(
    section_bytes: &mut [u8],
    r: &crate::badc_codegen::DwarfDataReloc,
    data_off_to_vaddr: &dyn Fn(u64) -> u64,
) -> Result<(), C5Error> {
    let off = r.byte_offset as usize;
    let end = off.checked_add(r.width as usize).ok_or_else(|| {
        C5Error::internal(format!(
            "DWARF data reloc offset 0x{off:x} + width {} overflows",
            r.width,
        ))
    })?;
    if end > section_bytes.len() {
        return Err(C5Error::internal(format!(
            "DWARF data reloc past section end (offset 0x{off:x}, width {}, section length {})",
            r.width,
            section_bytes.len(),
        )));
    }
    let resolved = data_off_to_vaddr(r.merged_data_offset);
    let bytes = &resolved.to_le_bytes()[..r.width as usize];
    section_bytes[off..end].copy_from_slice(bytes);
    Ok(())
}

/// The producer fingerprint every final image carries: the NUL-terminated
/// release version line, `strings(1)`-visible and placed outside the
/// instruction stream (ELF `.comment`, the Mach-O `__TEXT,__const` tail,
/// the PE `.rdata` tail) so decoders never walk into it.
#[cfg(feature = "native-emit")]
fn provenance_comment() -> Vec<u8> {
    let mut v = crate::badc_codegen::OUTPUT_MARKER.as_bytes().to_vec();
    v.push(0);
    v
}

/// Index of a relocated 8-byte slot within the writable data payload
/// (`data[data_ro_len..]`).
#[cfg(feature = "native-emit")]
fn reloc_slot_in_data(
    format: &str,
    data_offset: u64,
    ro_len: u64,
    kind: &str,
) -> Result<usize, C5Error> {
    if data_offset < ro_len {
        return Err(C5Error::internal(alloc::format!(
            "{format}: {kind} reloc slot {data_offset:#x} lies in the read-only data prefix \
                 (len {ro_len:#x})"
        )));
    }
    Ok((data_offset - ro_len) as usize)
}

/// A native emit: the image bytes and what the lowering reported.
#[cfg(feature = "native-emit")]
pub struct NativeEmit {
    pub image: Vec<u8>,
    /// The `MH_DSYM` file of a Mach-O image that carries DWARF.
    pub dsym: Option<Vec<u8>>,
    pub diagnostics: Vec<crate::badc_codegen::diag::Diagnostic>,
    /// The `--dump-ssa` text, for the caller to print once it knows the
    /// object is the one its link keeps.
    pub ssa_dump: alloc::string::String,
    /// Per line of `ssa_dump`, the source position of what it shows, as
    /// `listing_lines` gives one.
    pub ssa_lines: Vec<Option<(u32, u32)>>,
    /// The assembly listing of a relocatable object under
    /// [`NativeOptions::listing`], empty otherwise.
    pub listing: alloc::string::String,
    /// Per line of `listing`, the source position of the instruction it
    /// shows: an index into `listing_files` and a line number.
    pub listing_lines: Vec<Option<(u32, u32)>>,
    /// The source files `listing_lines` and `ssa_lines` name:
    /// `Program::source_files`.
    pub listing_files: Vec<alloc::string::String>,
}

/// A linked image and the program database its debug directory names.
#[cfg(feature = "native-emit")]
#[derive(Debug)]
pub struct NativeImage {
    pub image: Vec<u8>,
    pub pdb: Option<Vec<u8>>,
    /// The `MH_DSYM` file of a Mach-O image that carries DWARF.
    pub dsym: Option<Vec<u8>>,
    /// Where the writer placed the program's streams; the link map reads it.
    pub(crate) placement: StreamPlacement,
}

/// Where an image writer placed the program's streams: the address of the
/// text stream's first byte and the range of the entry stub ahead of it,
/// the data stream's regions, and the first byte of the zero-fill and
/// thread-local streams, with the BFD name of the image's format.
#[derive(Clone, Debug, Default)]
pub(crate) struct StreamPlacement {
    pub(crate) format: &'static str,
    pub(crate) text: u64,
    pub(crate) stub: Option<(u64, u64)>,
    #[cfg(feature = "native-emit")]
    pub(crate) data: Vec<DataRegion>,
    pub(crate) bss: Option<u64>,
    pub(crate) tls: Option<u64>,
}

/// Resolve function-body inline-asm symbol-operand sites (aarch64) on a
/// single-TU final image; a name in `weak_names` no input defines is 0.
#[cfg(feature = "native-emit")]
fn resolve_single_image_asm_sym_fixups(
    build: &mut Build,
    asm_labels: &alloc::collections::BTreeMap<String, AsmLabelPlacement>,
    defs: &UnitDefs,
    weak_names: &alloc::collections::BTreeSet<&str>,
    imports: &mut Option<crate::badc_codegen::DataImportSlots>,
) -> Result<(), C5Error> {
    use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionTarget, patch_asm_insn_field};
    if build.output_kind == OutputKind::Relocatable || build.asm_sym_fixups.is_empty() {
        return Ok(());
    }
    let err =
        |code: crate::badc_codegen::diag::Code, m: alloc::string::String| C5Error::hard(code, &m);
    enum Loc {
        Def(UnitDef),
        /// The GOT base; the record's addend is a byte offset from it.
        GotBase,
        Import(String),
        WeakUndef,
    }
    let records = core::mem::take(&mut build.asm_sym_fixups);
    let mut resolved: Vec<(crate::badc_codegen::AsmSymFixup, Loc)> = Vec::new();
    for r in records {
        let loc = match &r.target {
            AsmSectionTarget::Data(off) => Loc::Def(UnitDef::Data(*off)),
            AsmSectionTarget::Symbol(name) => match asm_labels
                .get(name.as_str())
                .map(|p| p.as_def())
                .or_else(|| defs.get(name.as_str()).copied())
            {
                Some(def) => Loc::Def(def),
                // Linker-defined, and declared weak-undefined by the C idiom
                // reaching the GOT, so ahead of the weak rule.
                None if name == crate::badc_codegen::elf_reloc_types::GOT_BASE_SYMBOL => {
                    Loc::GotBase
                }
                None if imports.as_ref().is_some_and(|s| s.binds(name)) => {
                    Loc::Import(name.clone())
                }
                None if weak_names.contains(name.as_str()) => Loc::WeakUndef,
                // A relocation operator (`:tprel_hi12:`, `:tlsdesc:`, ...)
                // names its own symbol, which may be thread-local, and only
                // the link applies it.
                None if matches!(r.kind, AsmRelocKind::Explicit(_)) => {
                    return Err(err(
                        Code::OBJECT_FORMAT,
                        alloc::format!(
                            "inline asm: the relocation operator on `{name}` is applied by \
                             the link and cannot be resolved in a single-file image; compile \
                             with `-c` and link"
                        ),
                    ));
                }
                None => {
                    return Err(err(
                        Code::UNDEFINED_SYMBOL,
                        alloc::format!("undefined reference to `{name}`"),
                    ));
                }
            },
            other => {
                return Err(C5Error::internal(alloc::format!(
                    "asm operand relocation target {other:?} is not a data offset or symbol"
                )));
            }
        };
        resolved.push((r, loc));
    }
    let refuse = |what: &str| {
        err(
            Code::OBJECT_FORMAT,
            alloc::format!(
                "inline asm: {what} needs a load-time relocation and cannot be resolved in a \
             single-file image; compile with `-c` and link"
            ),
        )
    };
    for (mut r, loc) in resolved {
        // The image holds a GOT for its imports alone; any other GOT access
        // takes its direct form.
        if !matches!(loc, Loc::Import(_)) {
            r.kind =
                crate::badc_codegen::asm::relax_a64_got(r.kind, &mut build.text, r.instr_offset)
                    .map_err(|m| err(Code::OBJECT_FORMAT, alloc::format!("inline asm: {m}")))?;
        }
        let part = match r.kind {
            AsmRelocKind::A64AdrpPage21 => Some(AddrPart::Page),
            AsmRelocKind::A64AddLo12 | AsmRelocKind::A64LdstLo12(_) => Some(AddrPart::InPage),
            _ => None,
        };
        match (part, loc) {
            (_, Loc::Import(name)) => {
                let slots = imports.as_mut().expect("an import was found in the slots");
                slots.route_asm_operand(build, &r, &name)?
            }
            (Some(part), Loc::Def(def)) => def.bind(build, r.instr_offset, part, r.addend),
            // The GOT's address is the writer's to decide, so the site
            // takes the same record the link path parks for it.
            (Some(part), Loc::GotBase) => build.base_fixups.push(crate::badc_codegen::BaseFixup {
                instr_offset: r.instr_offset,
                base: crate::badc_codegen::ImageAddr::GotBase,
                offset: r.addend,
                part,
            }),
            // An undefined weak name resolves to address 0, as the linkers
            // resolve it: the `adrp` becomes `movz rd, #0`, the `add` keeps
            // the zero base, and a load/store keeps its zero immediate over
            // the zero base.
            (Some(AddrPart::Page), Loc::WeakUndef) => {
                if !weak_undef::aarch64_adrp_to_zero(&mut build.text, r.instr_offset) {
                    return Err(refuse("a weak symbol operand"));
                }
            }
            (Some(AddrPart::InPage), Loc::WeakUndef) => {
                if matches!(r.kind, AsmRelocKind::A64AddLo12)
                    && !weak_undef::aarch64_add_lo12_to_zero(&mut build.text, r.instr_offset)
                {
                    return Err(refuse("a weak symbol operand"));
                }
            }
            (None, Loc::Def(UnitDef::Text(off))) => {
                if matches!(r.kind, AsmRelocKind::A64MovwAbs { .. }) {
                    return Err(refuse("a `movz`/`movk` symbol operand"));
                }
                let disp = off as i64 + r.addend - r.instr_offset as i64;
                let patched =
                    patch_asm_insn_field(&mut build.text, r.instr_offset, r.kind, true, 4, disp)
                        .map_err(|m| err(Code::OBJECT_FORMAT, m))?;
                if !patched {
                    return Err(refuse("a symbol operand"));
                }
            }
            (None, Loc::WeakUndef)
                if matches!(r.kind, AsmRelocKind::A64Branch26 { .. })
                    && weak_undef::aarch64_branch_to_nop(&mut build.text, r.instr_offset) => {}
            (None, _) | (Some(AddrPart::Whole | AddrPart::Disp32), _) => {
                return Err(refuse("a symbol operand"));
            }
        }
    }
    Ok(())
}

/// Resolve or diagnose the external references still recorded on a
/// single-TU final image; a name in `weak_names` no input defines is 0.
#[cfg(feature = "native-emit")]
fn resolve_single_tu_extern_refs(
    build: &mut Build,
    target: Target,
    asm_labels: &alloc::collections::BTreeMap<String, AsmLabelPlacement>,
    defs: &UnitDefs,
    weak_names: &alloc::collections::BTreeSet<&str>,
    imports: &mut Option<crate::badc_codegen::DataImportSlots>,
) -> Result<(), C5Error> {
    if build.output_kind == OutputKind::Relocatable
        || (build.user_extern_data_refs.is_empty() && build.user_extern_call_sites.is_empty())
    {
        return Ok(());
    }
    let data_bindings: alloc::collections::BTreeSet<String> = build
        .imports
        .data_bindings
        .iter()
        .map(|(local, _host, _dylib)| local.clone())
        .collect();
    let machine = match target {
        Target::ElfX64(_) | Target::PeX64(_) => Machine::X86_64,
        Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_) => Machine::Aarch64,
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                "WebAssembly object emission is not yet implemented",
            ));
        }
    };
    let undefined = |name: &str| -> C5Error {
        C5Error::hard(
            Code::UNDEFINED_SYMBOL,
            format!("undefined reference to `{name}`",),
        )
    };
    let unsupported = |name: &str| -> C5Error {
        C5Error::hard(
            Code::RELOCATION,
            format!(
                "unresolved weak reference to `{name}`: cannot resolve the referencing instruction to address 0",
            ),
        )
    };

    let mut kept_data = Vec::new();
    for r in core::mem::take(&mut build.user_extern_data_refs) {
        // A `sym(%rip)` addend counts from the field's end, a fixup's from the instruction's.
        if let Some(def) = asm_labels
            .get(r.symbol_name.as_str())
            .map(|p| p.as_def())
            .or_else(|| defs.get(r.symbol_name.as_str()).copied())
        {
            let addend = r.direct_pcrel.map_or(0, |a| a + 4);
            def.bind(build, r.instr_offset, AddrPart::Whole, addend);
            continue;
        }
        if let Some(slots) = imports.as_mut().filter(|s| s.binds(&r.symbol_name)) {
            slots.route_ref(build, &r)?;
            continue;
        }
        if data_bindings.contains(r.symbol_name.as_str()) {
            kept_data.push(r);
            continue;
        }
        // The GOT base is linker-defined: looked up after the unit's own
        // definitions and ahead of the weak rule, since the usual C idiom
        // for reaching it declares the name weak-undefined.
        if r.symbol_name == crate::badc_codegen::elf_reloc_types::GOT_BASE_SYMBOL
            && let Some(addend) = r.direct_pcrel
        {
            build.base_fixups.push(crate::badc_codegen::BaseFixup {
                instr_offset: r.instr_offset,
                base: crate::badc_codegen::ImageAddr::GotBase,
                offset: addend + 4,
                part: AddrPart::Whole,
            });
            continue;
        }
        if !weak_names.contains(r.symbol_name.as_str()) {
            return Err(undefined(&r.symbol_name));
        }
        if !weak_undef::address_to_zero(machine, &mut build.text, r.instr_offset) {
            return Err(unsupported(&r.symbol_name));
        }
    }
    build.user_extern_data_refs = kept_data;

    bind_label_calls(build, asm_labels, defs, machine == Machine::Aarch64)?;
    for site in core::mem::take(&mut build.user_extern_call_sites) {
        if !weak_names.contains(site.symbol_name.as_str()) {
            return Err(undefined(&site.symbol_name));
        }
        if !weak_undef::branch_to_nop(machine, &mut build.text, site.instr_offset) {
            return Err(unsupported(&site.symbol_name));
        }
    }
    Ok(())
}

/// Whether `BADC_NO_BSS_SEGREGATE` opts a build out of segregating
/// wholly-zero data objects into a no-file-backing `.bss` region.
/// Diagnostic only: read under the `codegen_test` feature so a
/// production build never consults the environment.
#[cfg(feature = "native-emit")]
fn bss_segregation_disabled() -> bool {
    #[cfg(feature = "codegen_test")]
    {
        std::env::var("BADC_NO_BSS_SEGREGATE").is_ok()
    }
    #[cfg(not(feature = "codegen_test"))]
    {
        false
    }
}

#[cfg(feature = "native-emit")]
pub fn emit_native_reporting(
    mut program: Program,
    target: Target,
    options: NativeOptions,
    shared_lib_name: Option<&str>,
    runtime: crate::badc_codegen::WasmRuntime<'_>,
) -> Result<NativeEmit, C5Error> {
    if target.is_wasm() {
        return emit_wasm_reporting(program, target, options, runtime);
    }
    let output_kind = options.output_kind;
    let is_elf_object = output_kind == OutputKind::Relocatable
        && target.binary_format() == crate::badc_codegen::target::BinaryFormat::Elf;
    if options.function_sections && is_elf_object {
        for f in &mut program.symbols {
            if f.is_fun_entity() && f.defined_here && f.section_name.is_none() {
                f.section_name = Some(alloc::format!(".text.{}", f.def_link_name()));
            }
        }
    }
    let freed_by_exit = options.freed_by_exit;
    #[cfg(feature = "listing")]
    let shows_lines = options.debug_info;
    let (exec_form, mach_o) = (options.exec_form, options.mach_o);
    let (compacted, bss_size, mut build) = compact_and_lower(program, target, options)?;
    build.exec_form = exec_form;
    build.mach_o = mach_o;
    let ssa_dump = core::mem::take(&mut build.ssa_dump);
    let ssa_lines: Vec<Option<(u32, u32)>> = (build.ssa_dump_lines.iter())
        .map(|s| (s.line != 0).then_some((s.file, s.line)))
        .collect();
    let program = &compacted;
    build.bss_size = bss_size;
    let mut defs = crate::badc_codegen::unit_definitions(program, &build);
    if output_kind != OutputKind::Relocatable {
        for (name, def) in crate::badc_codegen::section_bounds(program, &build) {
            defs.entry(name).or_insert(def);
        }
    }
    let mut imports = target.binds_data_imports().then(|| {
        let flat = target == Target::MacOSAarch64;
        crate::badc_codegen::DataImportSlots::new(&build, flat, "a single-file image")
    });
    let asm_labels = fold_asm_sections(program, &mut build, target, &defs, "a single-file image")?;
    // ld64 resolves a weak reference only through a dylib that exports it.
    let weak_is_zero = target.binary_format() != crate::badc_codegen::target::BinaryFormat::MachO;
    let weak_names = (program.weak_link_names().into_iter()).filter(|_| weak_is_zero);
    let weak_names: alloc::collections::BTreeSet<&str> = weak_names.collect();
    resolve_single_image_asm_sym_fixups(&mut build, &asm_labels, &defs, &weak_names, &mut imports)?;
    resolve_single_tu_extern_refs(
        &mut build,
        target,
        &asm_labels,
        &defs,
        &weak_names,
        &mut imports,
    )?;
    if output_kind != OutputKind::Relocatable {
        let mut named = defs;
        named.extend(asm_labels.iter().map(|(n, at)| (n.clone(), at.as_def())));
        let mut bind =
            |build: &mut Build, r: &crate::badc_codegen::program::ExternDataReloc| match imports
                .as_mut()
            {
                Some(slots) => Ok(slots.bind_slot(build, r)),
                None => refuse_pe_data_slot(build, r),
            };
        crate::badc_codegen::bind_named_slots(
            program,
            &mut build,
            &named,
            weak_is_zero,
            &mut bind,
        )?;
    }
    if output_kind == OutputKind::SharedLibrary {
        build.shared_lib_name = shared_lib_name.map(alloc::string::String::from);
    }
    let diagnostics = core::mem::take(&mut build.diagnostics);
    #[cfg(feature = "listing")]
    let ((image, dsym), listing, listing_lines) = match build.listing.take() {
        Some(mut l) if output_kind == OutputKind::Relocatable => {
            let machine = match target {
                Target::ElfX64(_) | Target::PeX64(_) => Machine::X86_64,
                Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
                    return Err(C5Error::hard(
                        Code::UNSUPPORTED,
                        "WebAssembly object emission is not yet implemented",
                    ));
                }
                _ => Machine::Aarch64,
            };
            let image = elf_reloc::write_relocatable_listed(
                program,
                &build,
                machine,
                target,
                Some(&mut l),
            )?;
            let rendered = crate::badc_codegen::listing::render(&l, program, &build, shows_lines);
            ((image, None), rendered.text, rendered.sources)
        }
        _ => (
            write_image_for(program, &build, target).map(|w| (w.image, w.dsym))?,
            Default::default(),
            Vec::new(),
        ),
    };
    #[cfg(not(feature = "listing"))]
    let ((image, dsym), listing, listing_lines) = (
        write_image_for(program, &build, target).map(|w| (w.image, w.dsym))?,
        Default::default(),
        Vec::new(),
    );
    let listing_files = match listing_lines.is_empty() && ssa_lines.iter().all(Option::is_none) {
        true => Vec::new(),
        false => (0..program.source_files.len())
            .map(|i| program.source_file_name(i).to_string())
            .collect(),
    };
    if freed_by_exit {
        core::mem::forget(build);
        core::mem::forget(compacted);
    }
    Ok(NativeEmit {
        image,
        dsym,
        diagnostics,
        ssa_dump,
        ssa_lines,
        listing,
        listing_lines,
        listing_files,
    })
}

#[cfg(feature = "native-emit")]
fn emit_wasm_reporting(
    mut program: Program,
    target: Target,
    options: NativeOptions,
    runtime: crate::badc_codegen::WasmRuntime<'_>,
) -> Result<NativeEmit, C5Error> {
    if options.listing && !cfg!(feature = "listing") {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "assembly listing requires the `listing` feature",
        ));
    }
    if options.optimize && !cfg!(feature = "optimizer") {
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "optimization (`-O`) requires the `optimizer` feature",
        ));
    }
    #[cfg(not(feature = "target-wasm"))]
    {
        let _ = (&mut program, target, options, runtime);
        return Err(C5Error::hard(
            Code::UNSUPPORTED,
            "WebAssembly emission requires the `target-wasm` feature",
        ));
    }
    #[cfg(feature = "target-wasm")]
    {
        if let Some(d) = &program.image_align_error {
            return Err(C5Error::of(d.clone()));
        }
        program.weak_refs_by_name = options.output_kind == OutputKind::Relocatable;
        let build = crate::badc_codegen::wasm::lower_unit(
            runtime,
            crate::badc_backend::vm::run_ctfe_call,
            &program,
            target,
            &options,
        )?;
        let image = if options.output_kind == OutputKind::Relocatable {
            if options.listing {
                Vec::new()
            } else {
                wasm::write_wasm_relocatable(&build)
            }
        } else {
            wasm::write_wasm_module(&build)
        };
        #[cfg(feature = "listing")]
        let listing = if options.listing {
            crate::badc_codegen::wasm::wat::render(&build)
        } else {
            alloc::string::String::new()
        };
        #[cfg(not(feature = "listing"))]
        let listing = alloc::string::String::new();
        Ok(NativeEmit {
            image,
            dsym: None,
            diagnostics: build.diagnostics,
            ssa_dump: build.ssa_dump,
            ssa_lines: Vec::new(),
            listing,
            listing_lines: Vec::new(),
            listing_files: Vec::new(),
        })
    }
}

/// A PE loader writes an imported object's address into the import table alone.
#[cfg(feature = "native-emit")]
fn refuse_pe_data_slot(
    build: &Build,
    r: &crate::badc_codegen::program::ExternDataReloc,
) -> Result<bool, C5Error> {
    let name = r.symbol_name.as_str();
    if !(build.imports.data_bindings.iter()).any(|(local, ..)| local == name) {
        return Ok(false);
    }
    Err(C5Error::hard(
        Code::RELOCATION,
        format!(
            "a static initializer takes the address of the imported object `{name}`, which a PE \
             image reaches only through its import address table; take it at run time"
        ),
    ))
}

/// One region of the data stream at its runtime placement.
#[cfg(feature = "native-emit")]
#[derive(Clone, Copy, Debug)]
pub(crate) struct DataRegion {
    pub(crate) start: u64,
    pub(crate) base: u64,
    /// Bytes mapped one to one from `start`; `u64::MAX` leaves the region
    /// open.
    pub(crate) len: u64,
}

/// Runtime address of a data-stream offset.
#[cfg(feature = "native-emit")]
pub(crate) fn data_region_addr(regions: &[DataRegion], off: u64) -> u64 {
    let r = &regions[regions.partition_point(|r| r.start <= off) - 1];
    r.base + (off - r.start).min(r.len)
}

/// C99 6.2.2 / 6.7.8: drop static data no surviving function or relocation
/// references, repacking `.data` and rewriting every offset surface (symbol
/// values, AST data offsets, relocation slots), then lower the result.
/// The lowering probes the program into SSA once and reports the
/// post-inline reachable set; the compaction applies that report, so one
/// SSA build serves both the liveness and the codegen.
#[cfg(feature = "native-emit")]
fn compact_and_lower(
    mut program: Program,
    target: Target,
    options: NativeOptions,
) -> Result<(Program, i64, Build), C5Error> {
    use crate::badc_codegen::LowerMode;
    use crate::badc_codegen::ssa::shadow;
    if let Some(d) = &program.image_align_error {
        return Err(C5Error::of(d.clone()));
    }
    program.bind_trampoline_slots =
        target.binds_data_imports() || options.output_kind == OutputKind::Relocatable;
    program.weak_refs_by_name = options.output_kind == OutputKind::Relocatable;
    program.interposable_refs = options.output_kind == OutputKind::Relocatable
        && options.pic
        && !options.pie
        && target.binary_format() == crate::badc_codegen::target::BinaryFormat::Elf;
    program.no_plt_calls = options.no_plt
        && options.output_kind == OutputKind::Relocatable
        && target.binary_format() == crate::badc_codegen::target::BinaryFormat::Elf
        && (target.is_x86_64() || options.pic);
    let segregate = match options.bss_segregate && !bss_segregation_disabled() {
        false => shadow::ZeroFill::Off,
        true if options.zero_init_in_bss => shadow::ZeroFill::All,
        true => shadow::ZeroFill::Uninitialized,
    };
    let image = options.output_kind != OutputKind::Relocatable;
    if program.data.is_empty() {
        let build = crate::badc_codegen::lower_for_with_prebuilt(
            crate::badc_backend::vm::run_ctfe_call,
            &program,
            target,
            options,
            None,
            LowerMode::Full,
        )?;
        return Ok((program, 0, build));
    }
    // With the prune turned off, every object stays and only the placement
    // into regions and zero-fill applies.
    if shadow::data_dce_disabled() {
        let sets = shadow::LiveSets::everything(&program);
        let (laid, bss_size, _map) =
            shadow::apply_data_liveness(program, &sets, &sets.func_pcs, segregate, image, 1, None);
        let build = crate::badc_codegen::lower_for_with_prebuilt(
            crate::badc_backend::vm::run_ctfe_call,
            &laid,
            target,
            options,
            None,
            LowerMode::Full,
        )?;
        return Ok((laid, bss_size, build));
    }
    // The second lowering starts from what this one leaves, so nothing reads
    // bodies that are in SSA already after it.
    let own = program.bodies.take().map(|funcs| shadow::PrebuiltSsa {
        funcs,
        is_raw: true,
        ..Default::default()
    });
    let probe = crate::badc_codegen::lower_for_with_prebuilt(
        crate::badc_backend::vm::run_ctfe_call,
        &program,
        target,
        options.clone(),
        own,
        LowerMode::DataLivenessProbe,
    )?;
    let mut report = probe
        .data_liveness
        .expect("the liveness probe always reports");
    if options.freed_by_exit {
        program.bodies.retain(&report.sets.func_pcs, true);
    }
    debug_assert!(probe.stopped_at_data_liveness);
    // The probe ran the passes that report; the retry lowers the bodies
    // they produced, skipping those passes, so its own sink stays empty.
    let mut diagnostics = probe.diagnostics;
    let identity = shadow::DataMap::identity(&program);
    let (compacted, bss_size, _map) = shadow::apply_data_liveness(
        program,
        &report.sets,
        &report.sets.func_pcs,
        segregate,
        image,
        1,
        Some((&mut report.ssa.funcs, &identity)),
    );
    let mut build = crate::badc_codegen::lower_for_with_prebuilt(
        crate::badc_backend::vm::run_ctfe_call,
        &compacted,
        target,
        options,
        Some(report.ssa),
        LowerMode::Full,
    )?;
    diagnostics.append(&mut build.diagnostics);
    build.diagnostics = diagnostics;
    Ok((compacted, bss_size, build))
}

/// Test-only: emit a complete native image for a single program, satisfying
/// the PE entry stub's `__c5_*` runtime-helper references that the bare
/// single-TU path cannot link (production links them from the embedded
/// startup runtime).
#[cfg(all(test, feature = "native-emit"))]
pub(crate) fn emit_native_single_tu_for_test(
    program: &Program,
    target: Target,
    options: NativeOptions,
) -> Result<alloc::vec::Vec<u8>, C5Error> {
    Ok(single_tu_image_for_test(program, target, options)?.0.image)
}

/// The single-TU image, with its dSYM, plus the data-region boundaries it was written from
/// and the compacted `.data` offset of every named global: `data[..ro_len]`
/// is the pure read-only prefix, `data[ro_len.. relro_len]` the relro
/// region, the rest writable.
#[cfg(all(test, feature = "native-emit"))]
pub(crate) struct SingleTuRegions {
    pub ro_len: usize,
    pub relro_len: usize,
    pub sym_offsets: alloc::vec::Vec<(alloc::string::String, u64)>,
}

#[cfg(all(test, feature = "native-emit"))]
pub(crate) fn single_tu_image_for_test(
    program: &Program,
    target: Target,
    options: NativeOptions,
) -> Result<(NativeImage, SingleTuRegions), C5Error> {
    if target.is_wasm() {
        let emitted = emit_wasm_reporting(
            program.clone(),
            target,
            options,
            #[cfg(all(feature = "linker", feature = "target-wasm"))]
            Some(&crate::runtime::BundledRuntime),
            #[cfg(not(all(feature = "linker", feature = "target-wasm")))]
            None,
        )?;
        let regions = SingleTuRegions {
            ro_len: program.data_ro_len,
            relro_len: program.data_relro_len,
            sym_offsets: Vec::new(),
        };
        return Ok((
            NativeImage {
                image: emitted.image,
                pdb: None,
                dsym: None,
                placement: StreamPlacement::default(),
            },
            regions,
        ));
    }
    use crate::badc_codegen::symbol::SymbolClass;
    let (compacted, bss_size, mut build) = compact_and_lower(program.clone(), target, options)?;
    crate::badc_codegen::emit_ssa_dump(&mut build);
    let program = &compacted;
    build.bss_size = bss_size;
    let pc = build.pc_to_native.len();
    build.pc_to_native.push(build.entry_offset);
    build
        .func_names
        .push(alloc::string::String::from("__c5_entry"));
    build.func_ent_pcs.push(pc);
    let regions = SingleTuRegions {
        ro_len: build.data_ro_len,
        relro_len: build.data_relro_len,
        sym_offsets: program
            .symbols
            .iter()
            .filter(|s| s.class == SymbolClass::Glo as i64 && s.defined_here && !s.is_alias)
            .map(|s| (s.name.clone(), s.val as u64))
            .collect(),
    };
    Ok((write_image_for(program, &build, target)?, regions))
}

#[cfg(all(feature = "linker", feature = "std"))]
pub(crate) fn write_native_image(
    program: &Program,
    build: &Build,
    target: Target,
) -> Result<Vec<u8>, C5Error> {
    write_for(program, build, target)
}

/// [`write_native_image`] with the PDB a PE build's `pdb_path` asks for.
#[cfg(all(feature = "linker", feature = "std"))]
pub(crate) fn write_native_image_and_pdb(
    program: &Program,
    build: &Build,
    target: Target,
) -> Result<NativeImage, C5Error> {
    write_image_for(program, build, target)
}

#[cfg(feature = "native-emit")]
fn write_for(program: &Program, build: &Build, target: Target) -> Result<Vec<u8>, C5Error> {
    write_image_for(program, build, target).map(|w| w.image)
}

#[cfg(feature = "native-emit")]
fn write_image_for(
    program: &Program,
    build: &Build,
    target: Target,
) -> Result<NativeImage, C5Error> {
    let image = |image: Vec<u8>| NativeImage {
        image,
        pdb: None,
        dsym: None,
        placement: StreamPlacement::default(),
    };
    #[cfg(feature = "std")]
    if build.output_kind == OutputKind::Relocatable {
        let machine = match target {
            Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::PeAarch64(_) => Machine::Aarch64,
            Target::ElfX64(_) | Target::PeX64(_) => Machine::X86_64,
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
                return Err(C5Error::hard(
                    Code::UNSUPPORTED,
                    "WebAssembly object emission is not yet implemented",
                ));
            }
        };
        return crate::badc_codegen::ssa::emit_common::time_pass(
            "object::write_relocatable",
            || elf_reloc::write_relocatable(program, build, machine, target),
        )
        .map(image);
    }
    // The no-std build can't reach the relocatable writer; the `-c` path
    // lives in the CLI, which itself is std-only. If a no-std caller ever
    // surfaces `Relocatable` it would fall through to the final-image
    // writers below; the unreachable branch keeps the match arms exhaustive
    // without pulling `elf_reloc` into the no-std build.
    #[cfg(not(feature = "std"))]
    if build.output_kind == OutputKind::Relocatable {
        return Err(C5Error::internal(
            "Relocatable output requires the `std` feature",
        ));
    }
    if !build.abs_addr_refs.is_empty() {
        return Err(C5Error::internal(
            "an absolute address field reached an image writer",
        ));
    }
    let pe = |machine| pe::write_with_pdb(program, build, machine, target);

    match target {
        Target::MacOSAarch64 => mach_o::write(program, build),
        Target::ElfAarch64(_) => elf::write(program, build, Machine::Aarch64),
        Target::ElfX64(_) => elf::write(program, build, Machine::X86_64),
        Target::PeX64(_) => pe(Machine::X86_64),
        Target::PeAarch64(_) => pe(Machine::Aarch64),
        Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
            Err(C5Error::hard(
                Code::UNSUPPORTED,
                "WebAssembly object emission is not yet implemented",
            ))
        }
    }
}

/// The build ID of an image whose descriptor bytes are still zero.
#[cfg(feature = "native-emit")]
pub(crate) fn build_id_digest(style: crate::badc_codegen::BuildId, image: &[u8]) -> Vec<u8> {
    use crate::badc_codegen::BuildId;
    match style {
        BuildId::None => Vec::new(),
        BuildId::Sha1 => sha1::sha1(image).to_vec(),
        BuildId::Fast => xxh3::build_id_fast(image).to_vec(),
    }
}

/// Empty `Program` and `Build` values for the writers' unit tests; a test
/// sets the fields it exercises.
#[cfg(all(test, feature = "native-emit"))]
pub(crate) mod test_support {
    use alloc::collections::BTreeMap;
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::{Abi, Build, OutputKind, Program, ResolvedImports, Target};

    pub(crate) fn empty_program() -> Program {
        Program {
            target: Target::host(),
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
            entry_name: None,
            entry_pragma: None,
            default_libs: Vec::new(),
            linker_directives: Vec::new(),
            auto_includes: Vec::new(),
            freestanding: false,
            library_fns: crate::badc_codegen::library_fns::LibraryFn::ALL.to_vec(),
            x86_features: crate::badc_codegen::X86Features::NONE,
            no_fp_regs: false,
            wasm_simd128: false,
            data_align: 8,
            image_align_error: None,
            subsystem: None,
            bodies: Default::default(),
            symbols: Vec::new(),
            extern_function_imports: Vec::new(),
            init_funcs: Vec::new(),
            function_aliases: Vec::new(),
        }
    }

    pub(crate) fn empty_build() -> Build {
        Build {
            elf: Default::default(),
            diagnostics: Vec::new(),
            seh_rows: Vec::new(),
            seh_handler: None,
            text_data_ranges: Vec::new(),
            emitted_relocs: Vec::new(),
            named_sections: Vec::new(),
            named_code_sections: Vec::new(),
            export_forms: Vec::new(),
            import_hints: Default::default(),
            asm_unwind: Vec::new(),
            compact_unwind: Vec::new(),
            eh_frame: Vec::new(),
            data_import_binds: Vec::new(),
            tls_data_import_binds: Vec::new(),
            canonical_imports: Vec::new(),
            preemptible_imports: Vec::new(),
            base_fixups: Vec::new(),
            image_rel_fields: Vec::new(),
            got_pcrel_fixups: Vec::new(),
            text_align: 16,
            data_liveness: None,
            stopped_at_data_liveness: false,
            ssa_dump: String::new(),
            ssa_dump_lines: Vec::new(),
            #[cfg(feature = "listing")]
            listing: None,
            asm_sections: Vec::new(),
            asm_section_text_refs: Vec::new(),
            asm_text_abs_refs: Vec::new(),
            abs_addr_refs: Vec::new(),
            asm_sym_fixups: Vec::new(),
            asm_text_labels: Vec::new(),
            asm_sym_decls: Vec::new(),
            copy_relocs: Default::default(),
            text: Vec::new(),
            data: Vec::new(),
            data_ro_len: 0,
            data_relro_len: 0,
            pic_link: false,
            function_sections: false,
            data_sections: false,
            exec_form: Default::default(),

            code_model: Default::default(),
            elf_class: Default::default(),
            keep_local_labels: false,
            rodata: Default::default(),
            data_pcrel_relocs: Vec::new(),
            text_pcrel_relocs: Vec::new(),
            text_abs_relocs: Vec::new(),
            data_align: 8,
            bss_size: 0,
            init_fini_arrays: Default::default(),
            entry_offset: 0,
            got_fixups: Vec::new(),
            data_fixups: Vec::new(),
            func_fixups: Vec::new(),
            pc_to_native: Default::default(),
            func_ent_pcs: Vec::new(),
            func_ends: Vec::new(),
            patchable_entries: Vec::new(),
            mcount_sites: Vec::new(),
            early_returns: Vec::new(),
            lookups: Default::default(),
            func_names: Vec::new(),
            func_prologue_native: BTreeMap::new(),
            promoted_local_slots: BTreeMap::new(),
            coalesced_slot_remap: BTreeMap::new(),
            local_shift_bytes: BTreeMap::new(),
            param_frame_offsets: BTreeMap::new(),
            region_frame_offsets: BTreeMap::new(),
            fn_unwind: Vec::new(),
            a64_unwind: Vec::new(),
            reloc_call_sites: Vec::new(),
            user_extern_call_sites: Vec::new(),
            far_branch_sites: Vec::new(),
            user_extern_data_refs: Vec::new(),
            ssa_line_rows: Vec::new(),
            imports: ResolvedImports::default(),
            abi: Abi::default(),
            tls_data: Vec::new(),
            tls_init_size: 0,
            tls_zero_fill_len: 0,
            tls_align: 8,
            tls_index_fixups: Vec::new(),
            tls_index_slot: None,
            delay_import_table: None,
            pe_unwind: Vec::new(),
            guard_cf: None,
            tls_got: Vec::new(),
            tls_got_fields: Vec::new(),
            static_tls: false,
            elf_tpoff_fixups: Vec::new(),
            data_relocs: Vec::new(),
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            label_relocs: Vec::new(),
            image_base_slots: Vec::new(),
            tls_image_base_slots: Vec::new(),
            exports: Vec::new(),
            dynamic_exports: Vec::new(),
            forwarded_exports: Vec::new(),
            protected_exports: Default::default(),
            unique_symbols: Default::default(),
            image_symbols: Vec::new(),
            output_kind: OutputKind::Relocatable,
            shared_lib_name: None,
            rpath: Vec::new(),
            dllmain_pc: None,
            macho_tlv_fixups: Vec::new(),
            macho_tlv_descriptors: Vec::new(),
            debug_info: false,
            unwind_tables: false,
            merged_dwarf: None,
            pdb_path: None,
            resources: Vec::new(),
            pe: Default::default(),
            mach_o: Default::default(),
            plt_trampoline_offsets: Vec::new(),
        }
    }
}
