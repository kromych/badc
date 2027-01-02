//! Relocatable ELF inputs. Decode sections by name through `.shstrtab`
//! so the reader accepts reordered and stripped objects as well as
//! the layout produced by [`crate::badc_backend::object::elf_reloc`].

use super::{
    C5Error, Code, Comdat, ConcatStream, DebugInput, ELF_CLASS_64, ELF_DATA_LSB, ELF64_RELA_SIZE,
    Elf64Nhdr, Elf64Rela, Elf64Shdr, ElfTpoffTarget, InitTable, InitTarget, InputSection, MODULE,
    NativeInitFunc, NativeMachine, NativeObject, NativeReloc, NativeSymSection, NativeSymbol,
    SHF_EXECINSTR, SHN_ABS, SHN_COMMON, SHN_UNDEF, SHT_GROUP, SHT_LLVM_DEPENDENT_LIBRARIES,
    SHT_NOBITS, SHT_PROGBITS, SHT_RELA, SHT_STRTAB, SHT_SYMTAB, SHT_X86_64_UNWIND, SectionFamily,
    String, ToString, Vec, classify_section, elf_machine, format, grouped_by_name, init_table,
    is_init_fini, link_err, read_struct, section_slice, strtab_str,
};
use crate::badc_backend::object::elf_abi::SHF_GNU_RETAIN;

/// The names a `.note.badc` body lists as data a unit reaches through a
/// symbol (record 12). A body that does not parse lists none.
pub(crate) fn badc_note_extern_data(body: &[u8]) -> Vec<String> {
    BadcNote::parse(body).map_or_else(|_| Vec::new(), |n| n.extern_data_names)
}

/// Parse a native ELF64 ET_REL object. Returns
/// [`NativeObject`] on success; surfaces a clear error message
/// on every shape divergence (truncated bytes, wrong machine,
/// missing `.text`, etc.).
pub fn parse_native_elf(bytes: &[u8]) -> Result<NativeObject, C5Error> {
    let (machine, elf, shstrtab_bytes) = read_elf_headers(bytes)?;
    let shdrs = &elf.headers;
    let roles = classify_sections(shdrs, shstrtab_bytes)?;
    if roles.symtab.is_none() {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "ELF object has no `.symtab` section",
        ));
    }
    let blobs = concat_families(bytes, shdrs, &roles)?;
    let (sections, record_of) =
        input_section_records(shdrs, shstrtab_bytes, roles.tdata.len(), &blobs)?;
    let (symbols, unique, shndx_map) = decode_symbols(&elf, &blobs, &roles, &record_of);
    let relocs = decode_relocs(&elf, &roles.rela_sections, &shndx_map)?;
    let mut note = match roles.badc_note {
        Some(i) => BadcNote::parse(section_slice(bytes, &shdrs[i])?)?,
        None => BadcNote::default(),
    };
    note.place_code_rows(&sections);
    // A function's steps keyed by its symbol start at its definition.
    for (name, steps) in core::mem::take(&mut note.symbol_unwind) {
        let at = (symbols.iter())
            .find(|s| s.name == name && s.section == NativeSymSection::Text)
            .map(|s| s.value);
        match at {
            Some(at) => note.unwind.push((at, steps)),
            None => {
                return Err(C5Error::hard(
                    Code::MALFORMED_INPUT,
                    format!("unwind steps for `{name}`, which the object defines in no code"),
                ));
            }
        }
    }
    let mut default_libs = Vec::new();
    for &i in &roles.deplibs {
        default_libs.extend(nul_separated(section_slice(bytes, &shdrs[i])?));
    }
    let debug = debug_sections(bytes, shdrs, shstrtab_bytes, &roles, symbols.len())?;
    let (comdats, comdat_of) =
        elf_comdats(bytes, shdrs, &roles.groups, &symbols, &sections, &record_of)?;
    let init_funcs = decode_init_arrays(
        bytes,
        &elf,
        &roles.init_array_sections,
        &symbols,
        &comdat_of,
    )?;
    let mut directives = super::super::coff_object::Directives::default();
    for text in &note.linker_directives {
        super::super::coff_object::parse_directives(text, &mut directives)?;
    }
    let mut symbols = symbols;
    symbols.extend(directives.include_symbols());

    Ok(NativeObject {
        source: String::new(),
        sections,
        discarded: roles.discarded,
        exec_stack: roles.exec_stack,
        undefined_notes: Default::default(),
        machine,
        text: blobs.text.0,
        text_align: blobs.text.1,
        rodata: blobs.rodata.0,
        rodata_align: blobs.rodata.1,
        relro: blobs.relro.0,
        relro_align: blobs.relro.1,
        data: blobs.data.0,
        data_align: blobs.data.1,
        bss_size: blobs.bss_size,
        bss_align: blobs.bss_align,
        tls_data: blobs.tls_data,
        tls_relocs: relocs.tls,
        tls_bss_size: blobs.tls_bss_size,
        tls_align: blobs.tls_align,
        symbols,
        text_relocs: relocs.text,
        relro_relocs: relocs.relro,
        data_relocs: relocs.data,
        init_funcs,
        dylibs: note.dylibs,
        import_dylib_map: note.import_dylib_map,
        import_locals: note.import_locals,
        exports: note.exports.into_iter().chain(directives.exports).collect(),
        export_aliases: directives.export_aliases,
        includes: directives.includes,
        tls_index_fixups: note.tls_index_fixups,
        macho_tlv_descriptors: note.macho_tlv_descriptors,
        tls_symbols: note.tls_symbols,
        macho_tlv_descriptor_syms: note.macho_tlv_descriptor_syms,
        elf_tpoff_fixups: note.elf_tpoff_fixups,
        macho_tlv_fixups: note.macho_tlv_fixups,
        copy_relocs: note.copy_relocs,
        prologue_ends: note.prologue_ends,
        early_returns: note.early_returns,
        seh_rows: note.seh_rows,
        unwind: note.unwind,
        unique,
        extern_data_names: note.extern_data_names,
        alternate_names: directives.alternate_names,
        weak_aliases: Vec::new(),
        comdats,
        default_libs: default_libs
            .into_iter()
            .chain(directives.default_libs)
            .collect(),
        mismatch_keys: directives.mismatch_keys,
        section_merges: directives.section_merges,
        resources: Vec::new(),
        export_forms: directives.export_forms,
        debug_info: debug.info,
        debug_abbrev: debug.abbrev,
        debug_line: debug.line,
        debug_str: debug.str,
        debug_info_relocs: debug.info_relocs,
        debug_line_relocs: debug.line_relocs,
        debug_other: debug.other,
        compact_unwind: Vec::new(),
        eh_frame: None,
        pe_unwind: Vec::new(),
        guard_fids: None,
    })
}

/// The file header checks, the machine, every section header and the
/// section name table. The reader is section-name driven, so header
/// order does not matter past this point.
fn read_elf_headers(
    bytes: &[u8],
) -> Result<(NativeMachine, super::super::elf_rel::ElfRel, &[u8]), C5Error> {
    // The native link takes the ELF64 little-endian objects it writes; the
    // shared reader checks the rest.
    if bytes.len() >= 6 && &bytes[0..4] == b"\x7fELF" {
        if bytes[4] != ELF_CLASS_64 {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "ELF object is not 64-bit (ELFCLASS64 expected)",
            ));
        }
        if bytes[5] != ELF_DATA_LSB {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "ELF object is not little-endian (ELFDATA2LSB expected)",
            ));
        }
    }
    let mut o = super::super::elf_rel::read("", bytes)?;
    let machine = elf_machine(o.machine)?;
    // The x86-64 psABI types unwind tables SHT_X86_64_UNWIND, which clang
    // gives `.eh_frame`; the link reads it as SHT_PROGBITS.
    if machine == NativeMachine::X86_64 {
        for sh in (o.headers.iter_mut()).filter(|sh| sh.sh_type == SHT_X86_64_UNWIND) {
            sh.sh_type = SHT_PROGBITS;
        }
    }
    let shstrtab_bytes = section_slice(bytes, &o.headers[o.shstrndx as usize])?;
    Ok((machine, o, shstrtab_bytes))
}

/// What each section header contributes, decided by name and flags.
/// The family lists hold section indices in placement order: a section
/// [`grouped_by_name`] sorts to the end of its family, behind the
/// [`is_init_fini`] ones in the text family, so the blob splits into a
/// prefix the linker appends whole and a suffix it regroups by name across
/// units.
struct SectionRoles {
    text: Vec<usize>,
    rodata: Vec<usize>,
    relro: Vec<usize>,
    data: Vec<usize>,
    bss: Vec<usize>,
    tdata: Vec<usize>,
    tbss: Vec<usize>,
    symtab: Option<usize>,
    /// `.rela.<section>` sections whose target joined a merged family.
    rela_sections: Vec<usize>,
    badc_note: Option<usize>,
    /// `.deplibs` sections: the libraries `#pragma comment(lib, ...)` names.
    deplibs: Vec<usize>,
    /// `SHT_GROUP` sections.
    groups: Vec<usize>,
    debug_info: Option<usize>,
    debug_abbrev: Option<usize>,
    debug_line: Option<usize>,
    debug_str: Option<usize>,
    rela_debug_info: Option<usize>,
    rela_debug_line: Option<usize>,
    /// Every other `.debug_*` section, in section order.
    debug_other: Vec<usize>,
    /// The constructor-table sections and the table each feeds.
    init_array_sections: Vec<(usize, InitTable)>,
    /// Dropped content, for the link map's "Discarded input sections"
    /// report.
    discarded: Vec<(String, u64)>,
    /// `.note.GNU-stack` is executable.
    exec_stack: bool,
}

fn classify_sections(shdrs: &[Elf64Shdr], shstrtab_bytes: &[u8]) -> Result<SectionRoles, C5Error> {
    let mut roles = SectionRoles {
        text: Vec::new(),
        rodata: Vec::new(),
        relro: Vec::new(),
        data: Vec::new(),
        bss: Vec::new(),
        tdata: Vec::new(),
        tbss: Vec::new(),
        symtab: None,
        rela_sections: Vec::new(),
        badc_note: None,
        deplibs: Vec::new(),
        groups: Vec::new(),
        debug_info: None,
        debug_abbrev: None,
        debug_line: None,
        debug_str: None,
        rela_debug_info: None,
        rela_debug_line: None,
        debug_other: Vec::new(),
        init_array_sections: Vec::new(),
        discarded: Vec::new(),
        exec_stack: false,
    };
    // Sections an `SHT_RELA` targets. `classify_section` needs this to
    // keep a relocated read-only section out of the read-only stream.
    let mut relocated_sections: alloc::collections::BTreeSet<usize> =
        alloc::collections::BTreeSet::new();
    for sh in shdrs.iter() {
        if sh.sh_type == SHT_RELA {
            relocated_sections.insert(sh.sh_info as usize);
        }
    }
    // Family per section index. Sections routed to a dedicated channel
    // keep `Discard`: they carry no merged-stream payload.
    let mut section_family: Vec<SectionFamily> = alloc::vec![SectionFamily::Discard; shdrs.len()];
    for (i, sh) in shdrs.iter().enumerate() {
        let name = strtab_str(shstrtab_bytes, sh.sh_name as usize)?;
        if name == ".note.GNU-stack" && sh.sh_flags & SHF_EXECINSTR != 0 {
            roles.exec_stack = true;
        }
        let channel = match name {
            ".symtab" => Some(&mut roles.symtab),
            ".note.badc" => Some(&mut roles.badc_note),
            ".debug_info" => Some(&mut roles.debug_info),
            ".debug_abbrev" => Some(&mut roles.debug_abbrev),
            ".debug_line" => Some(&mut roles.debug_line),
            ".debug_str" => Some(&mut roles.debug_str),
            ".rela.debug_info" => Some(&mut roles.rela_debug_info),
            ".rela.debug_line" => Some(&mut roles.rela_debug_line),
            _ => None,
        };
        if let Some(slot) = channel {
            *slot = Some(i);
            continue;
        }
        if sh.sh_type == SHT_LLVM_DEPENDENT_LIBRARIES {
            roles.deplibs.push(i);
            continue;
        }
        if sh.sh_type == SHT_GROUP {
            roles.groups.push(i);
            continue;
        }
        if name.starts_with(".debug_") && !matches!(sh.sh_type, SHT_RELA | SHT_NOBITS) {
            roles.debug_other.push(i);
            continue;
        }
        // A constructor table is read for the entries the link runs, and its
        // bytes join the relocated read-only data, where its names and the
        // references into it resolve.
        if let Some(table) = init_table(name) {
            roles.init_array_sections.push((i, table));
            section_family[i] = SectionFamily::RelRo;
            roles.relro.push(i);
            continue;
        }
        let family = if sh.sh_type == SHT_RELA {
            SectionFamily::Discard
        } else {
            classify_section(
                name,
                sh.sh_type,
                sh.sh_flags,
                relocated_sections.contains(&i),
            )?
        };
        section_family[i] = family;
        match family {
            SectionFamily::Text => roles.text.push(i),
            SectionFamily::RoData => roles.rodata.push(i),
            SectionFamily::RelRo => roles.relro.push(i),
            SectionFamily::Data => roles.data.push(i),
            SectionFamily::Bss => roles.bss.push(i),
            SectionFamily::Tdata => roles.tdata.push(i),
            SectionFamily::Tbss => roles.tbss.push(i),
            SectionFamily::Discard => {
                if sh.sh_type == SHT_RELA && name.starts_with(".rela") {
                    roles.rela_sections.push(i);
                } else if !matches!(sh.sh_type, 0 | SHT_RELA | SHT_SYMTAB | SHT_STRTAB) {
                    roles.discarded.push((name.to_string(), sh.sh_size));
                }
            }
        }
    }
    // `.rela.debug_*` and `.rela.init_array*` have their own channels.
    roles.rela_sections.retain(|&i| {
        let target = shdrs[i].sh_info as usize;
        matches!(
            section_family.get(target),
            Some(
                SectionFamily::Text
                    | SectionFamily::RoData
                    | SectionFamily::RelRo
                    | SectionFamily::Data
                    | SectionFamily::Bss
                    | SectionFamily::Tdata
            )
        )
    });
    // Stable, so every section the merge leaves in place keeps its order.
    for list in [
        &mut roles.rodata,
        &mut roles.relro,
        &mut roles.data,
        &mut roles.bss,
    ] {
        list.sort_by_key(|&i| {
            strtab_str(shstrtab_bytes, shdrs[i].sh_name as usize)
                .map(grouped_by_name)
                .unwrap_or(false)
        });
    }
    roles.text.sort_by_key(|&i| {
        strtab_str(shstrtab_bytes, shdrs[i].sh_name as usize)
            .map(|n| (grouped_by_name(n), is_init_fini(n)))
            .unwrap_or_default()
    });
    Ok(roles)
}

/// Every family's concatenated bytes. `base_per_shndx[k] = (i, base)`
/// means a symbol originally at `shndx = i` with `st_value = v` lands
/// at `base + v` in the merged blob. Empty merged sections are allowed
/// -- a translation unit with no functions and no globals is rare but
/// valid.
struct FamilyBlobs {
    text: ConcatStream,
    rodata: ConcatStream,
    relro: ConcatStream,
    data: ConcatStream,
    bss_size: usize,
    bss_align: usize,
    bss_bases: Vec<(usize, u64)>,
    /// `.tdata*` file bytes; `.tbss*` contributes sizes only, past the
    /// `.tdata` extent, since `.tbss` symbol values are measured
    /// against the start of the TLS image.
    tls_data: Vec<u8>,
    tls_bss_size: usize,
    tls_align: usize,
    /// `.tdata*` entries first, then `.tbss*`.
    tls_bases: Vec<(usize, u64)>,
}

fn concat_families(
    bytes: &[u8],
    shdrs: &[Elf64Shdr],
    roles: &SectionRoles,
) -> Result<FamilyBlobs, C5Error> {
    let mut text_bytes: Vec<u8> = Vec::new();
    let mut text_align: usize = 16;
    let mut text_base_per_shndx: Vec<(usize, u64)> = Vec::with_capacity(roles.text.len());
    for &sh_i in &roles.text {
        let sh = &shdrs[sh_i];
        if sh.sh_type == SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "text-family section at index {sh_i} has sh_type SHT_NOBITS (must hold file bytes)",
                ),
            ));
        }
        // Pad to the section's alignment (at least instruction
        // alignment): the `.text` tail carries an odd-length version
        // marker, so a following named text section would otherwise
        // land misaligned.
        let align = (sh.sh_addralign.max(4)) as usize;
        text_align = text_align.max(align);
        let padded = text_bytes.len().div_ceil(align) * align;
        text_bytes.resize(padded, 0);
        let base = text_bytes.len() as u64;
        text_base_per_shndx.push((sh_i, base));
        text_bytes.extend_from_slice(section_slice(bytes, sh)?);
    }
    // Both file-backed data streams concatenate the same way; only the
    // merged blob and alignment the bytes join differ. Honoring
    // `sh_addralign` matters for e.g. `.rodata.cst16`, which carries 16
    // for SSE constants.
    let concat_progbits = |indices: &[usize], what: &str| -> Result<ConcatStream, C5Error> {
        let mut out: Vec<u8> = Vec::new();
        let mut out_align: usize = 1;
        let mut base_per_shndx: Vec<(usize, u64)> = Vec::with_capacity(indices.len());
        for &sh_i in indices {
            let sh = &shdrs[sh_i];
            if sh.sh_type == SHT_NOBITS {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "{what}-family section at index {sh_i} has sh_type SHT_NOBITS \
                     (must hold file bytes)",
                    ),
                ));
            }
            let align = sh.sh_addralign.max(1) as usize;
            if !align.is_power_of_two() {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "{what}-family section at index {sh_i} has non-power-of-two \
                     sh_addralign {align}",
                    ),
                ));
            }
            out_align = out_align.max(align);
            out.resize(out.len().next_multiple_of(align), 0);
            base_per_shndx.push((sh_i, out.len() as u64));
            out.extend_from_slice(section_slice(bytes, sh)?);
        }
        Ok((out, out_align, base_per_shndx))
    };
    let rodata = concat_progbits(&roles.rodata, "rodata")?;
    let relro = concat_progbits(&roles.relro, "relro")?;
    let data = concat_progbits(&roles.data, "data")?;
    let mut bss_size: usize = 0;
    let mut bss_align: usize = 1;
    let mut bss_bases: Vec<(usize, u64)> = Vec::with_capacity(roles.bss.len());
    for &sh_i in &roles.bss {
        let sh = &shdrs[sh_i];
        if sh.sh_type != SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("bss-family section at index {sh_i} is not SHT_NOBITS",),
            ));
        }
        // Same rule as the data-family loop above: honor sh_addralign
        // when concatenating and carry the maximum outward, so the
        // linker aligns this object's base in the merged `.bss`.
        let align = sh.sh_addralign.max(1) as usize;
        if !align.is_power_of_two() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "bss-family section at index {sh_i} has non-power-of-two sh_addralign {align}",
                ),
            ));
        }
        bss_align = bss_align.max(align);
        bss_size = bss_size.next_multiple_of(align);
        bss_bases.push((sh_i, bss_size as u64));
        bss_size += sh.sh_size as usize;
    }
    let mut tls_data: Vec<u8> = Vec::new();
    let mut tls_bases: Vec<(usize, u64)> = Vec::with_capacity(roles.tdata.len() + roles.tbss.len());
    let mut tls_align: usize = 1;
    for &sh_i in roles.tdata.iter().chain(&roles.tbss) {
        let align = shdrs[sh_i].sh_addralign.max(1) as usize;
        if !align.is_power_of_two() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "tls-family section at index {sh_i} has non-power-of-two sh_addralign {align}"
                ),
            ));
        }
        tls_align = tls_align.max(align);
    }
    for &sh_i in &roles.tdata {
        let sh = &shdrs[sh_i];
        if sh.sh_type == SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "tdata-family section at index {sh_i} has sh_type SHT_NOBITS (must hold file bytes)",
                ),
            ));
        }
        let base = tls_data
            .len()
            .next_multiple_of(sh.sh_addralign.max(1) as usize);
        tls_data.resize(base, 0);
        tls_bases.push((sh_i, base as u64));
        tls_data.extend_from_slice(section_slice(bytes, sh)?);
    }
    let mut tls_end = tls_data.len();
    for &sh_i in &roles.tbss {
        let sh = &shdrs[sh_i];
        if sh.sh_type != SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("tbss-family section at index {sh_i} is not SHT_NOBITS",),
            ));
        }
        let base = tls_end.next_multiple_of(sh.sh_addralign.max(1) as usize);
        tls_bases.push((sh_i, base as u64));
        tls_end = base + sh.sh_size as usize;
    }
    let tls_bss_size = tls_end - tls_data.len();
    Ok(FamilyBlobs {
        text: (text_bytes, text_align, text_base_per_shndx),
        rodata,
        relro,
        data,
        bss_size,
        bss_align,
        bss_bases,
        tls_data,
        tls_bss_size,
        tls_align,
        tls_bases,
    })
}

/// The `GRP_COMDAT` groups of an object (System V gABI, "Section Groups"),
/// keyed on the signature symbol's name, or on its section's name for a
/// section symbol. The first group of each signature is kept, which is
/// COFF's `IMAGE_COMDAT_SELECT_ANY`; a group without the flag is not
/// deduplicated. With them, each section index's group.
fn elf_comdats(
    bytes: &[u8],
    shdrs: &[Elf64Shdr],
    groups: &[usize],
    symbols: &[NativeSymbol],
    sections: &[InputSection],
    record_of: &[Option<u32>],
) -> Result<(Vec<Comdat>, Vec<Option<u32>>), C5Error> {
    use crate::badc_backend::object::elf_abi::{GRP_COMDAT, STT_SECTION};
    let mut out = Vec::new();
    let mut group_of = alloc::vec![None; shdrs.len()];
    for &g in groups {
        let words: Vec<u32> = (section_slice(bytes, &shdrs[g])?.as_chunks::<4>().0.iter())
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        if words.first().is_none_or(|&flags| flags & GRP_COMDAT == 0) {
            continue;
        }
        let sig = symbols.get(shdrs[g].sh_info as usize).ok_or_else(|| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "a section group names no signature symbol",
            )
        })?;
        let key = match sig.input_section {
            Some(s) if sig.kind == STT_SECTION => sections[s as usize].name.clone(),
            _ => sig.name.clone(),
        };
        let members: Vec<u32> = (words[1..].iter())
            .filter_map(|&m| record_of.get(m as usize).copied().flatten())
            .collect();
        for &m in &words[1..] {
            if let Some(slot) = group_of.get_mut(m as usize) {
                *slot = Some(out.len() as u32);
            }
        }
        out.push(Comdat {
            key,
            selection: super::super::comdat::IMAGE_COMDAT_SELECT_ANY,
            size: 0,
            checksum: 0,
            sections: members,
        });
    }
    Ok((out, group_of))
}

/// Input-section records in placement order, and each section index's.
fn input_section_records(
    shdrs: &[Elf64Shdr],
    shstrtab_bytes: &[u8],
    n_tdata: usize,
    blobs: &FamilyBlobs,
) -> Result<(Vec<InputSection>, Vec<Option<u32>>), C5Error> {
    let mut sections: Vec<InputSection> = Vec::new();
    let mut record_of = alloc::vec![None; shdrs.len()];
    for (list, family) in [
        (&blobs.text.2, SectionFamily::Text),
        (&blobs.rodata.2, SectionFamily::RoData),
        (&blobs.relro.2, SectionFamily::RelRo),
        (&blobs.data.2, SectionFamily::Data),
        (&blobs.bss_bases, SectionFamily::Bss),
    ] {
        for &(sh_i, base) in list {
            record_of[sh_i] = Some(sections.len() as u32);
            sections.push(InputSection {
                name: strtab_str(shstrtab_bytes, shdrs[sh_i].sh_name as usize)?.to_string(),
                family,
                offset: base,
                size: shdrs[sh_i].sh_size,
                align: shdrs[sh_i].sh_addralign.max(1),
                literals: elf_literals(&shdrs[sh_i]),
                retain: shdrs[sh_i].sh_flags & SHF_GNU_RETAIN != 0,
            });
        }
    }
    for (k, &(sh_i, base)) in blobs.tls_bases.iter().enumerate() {
        let family = if k < n_tdata {
            SectionFamily::Tdata
        } else {
            SectionFamily::Tbss
        };
        record_of[sh_i] = Some(sections.len() as u32);
        sections.push(InputSection {
            name: strtab_str(shstrtab_bytes, shdrs[sh_i].sh_name as usize)?.to_string(),
            family,
            offset: base,
            size: shdrs[sh_i].sh_size,
            align: shdrs[sh_i].sh_addralign.max(1),
            literals: None,
            retain: shdrs[sh_i].sh_flags & SHF_GNU_RETAIN != 0,
        });
    }
    Ok((sections, record_of))
}

/// [`InputSection::literals`] of an ELF section.
fn elf_literals(sh: &Elf64Shdr) -> Option<u8> {
    use crate::badc_backend::object::elf_abi::{SHF_MERGE, SHF_STRINGS};
    let size = match (sh.sh_flags & SHF_MERGE != 0, sh.sh_flags & SHF_STRINGS != 0) {
        (true, true) if sh.sh_entsize == 1 => 1,
        (true, false) if matches!(sh.sh_entsize, 4 | 8 | 16) => sh.sh_entsize as u8,
        _ => return None,
    };
    Some(size)
}

/// Decode the symbol table, each symbol's value rebased by its
/// section's position in the family blob. STT_SECTION entries (one per
/// section the assembler kept) stay in the array because many
/// `.rela.*` entries reference them directly (with the addend carrying
/// the offset within the section); they surface with their name field
/// empty and the matching `section` kind.
fn decode_symbols(
    elf: &super::super::elf_rel::ElfRel,
    blobs: &FamilyBlobs,
    roles: &SectionRoles,
    record_of: &[Option<u32>],
) -> (Vec<NativeSymbol>, Vec<String>, ShndxMap) {
    let mut symbols: Vec<NativeSymbol> = Vec::with_capacity(elf.symbols.len());
    let mut unique: Vec<String> = Vec::new();
    let shndx_map = ShndxMap::build(
        elf.headers.len(),
        &[
            (&blobs.text.2, NativeSymSection::Text),
            (&blobs.rodata.2, NativeSymSection::RoData),
            (&blobs.relro.2, NativeSymSection::RelRo),
            (&blobs.data.2, NativeSymSection::Data),
            (&blobs.bss_bases, NativeSymSection::Bss),
            (&blobs.tls_bases, NativeSymSection::Tls),
        ],
        roles.debug_info,
        roles.debug_abbrev,
        roles.debug_line,
        roles.debug_str,
        &roles.debug_other,
    );
    for sym in &elf.symbols {
        // An `STB_GNU_UNIQUE` definition links as a global one.
        let binding = match sym.info >> 4 {
            10 => {
                if sym.extended || sym.shndx != SHN_UNDEF as u32 {
                    unique.push(sym.name.clone());
                }
                1
            }
            b => b,
        };
        let (section, value_offset) = shndx_map.lookup_symbol(sym.shndx, sym.extended);
        symbols.push(NativeSymbol {
            name: sym.name.clone(),
            section,
            value: sym.value + value_offset,
            size: sym.size,
            binding,
            kind: sym.info & 0xf,
            visibility: sym.other & 0x3,
            input_section: record_of.get(sym.shndx as usize).copied().flatten(),
        });
    }
    (symbols, unique, shndx_map)
}

/// The relocations of each patchable family, `r_offset` rebased by
/// the target section's position within the family blob.
#[derive(Default)]
struct FamilyRelocs {
    text: Vec<NativeReloc>,
    relro: Vec<NativeReloc>,
    data: Vec<NativeReloc>,
    tls: Vec<NativeReloc>,
}

/// Decode every `.rela.<section>` section, routing each entry by the
/// family of the section its `sh_info` names. ELF says `.rela.bss` is
/// ill-formed (BSS bytes are zero-init and carry no relocs), and a TU
/// without `.rela.text` / `.rela.data` is valid.
/// `Err` for entry `entry` of relocation section `section` when the symbol
/// it names is not one of the symbol table's `n_syms`.
fn check_reloc_sym(
    sym_idx: usize,
    n_syms: usize,
    section: usize,
    entry: usize,
) -> Result<(), C5Error> {
    if sym_idx < n_syms.max(1) {
        return Ok(());
    }
    Err(link_err(
        Code::MALFORMED_INPUT,
        MODULE,
        &format!(
            "relocation {entry} of section {section} names symbol {sym_idx}; the symbol \
             table has {n_syms} entries"
        ),
    ))
}

fn decode_relocs(
    elf: &super::super::elf_rel::ElfRel,
    rela_sections: &[usize],
    shndx_map: &ShndxMap,
) -> Result<FamilyRelocs, C5Error> {
    let mut relocs = FamilyRelocs::default();
    for (rela_sh_i, target_shndx, list) in &elf.relocs {
        let rela_sh_i = *rela_sh_i as usize;
        if !rela_sections.contains(&rela_sh_i) {
            continue;
        }
        if elf.headers[rela_sh_i].sh_type != SHT_RELA {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(".rela.* section at index {rela_sh_i} is not SHT_RELA",),
            ));
        }
        let (target_base, dest) = match shndx_map.lookup_index(*target_shndx) {
            (NativeSymSection::Text, base) => (base, &mut relocs.text),
            (NativeSymSection::RelRo, base) => (base, &mut relocs.relro),
            (NativeSymSection::Data, base) => (base, &mut relocs.data),
            // `.rela.tdata` -- an address-constant initializer of a
            // `_Thread_local` object patches the initialization template.
            (NativeSymSection::Tls, base) => (base, &mut relocs.tls),
            (other, _) => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela.* section at index {rela_sh_i} targets section {target_shndx} \
                     ({other:?}), which carries no patchable merged bytes",
                    ),
                ));
            }
        };
        dest.extend(list.iter().map(|r| NativeReloc {
            offset: target_base + r.offset,
            sym_idx: r.sym as usize,
            rtype: r.rtype,
            addend: r.addend,
        }));
    }
    Ok(relocs)
}

/// `.init_array` / `.fini_array` entries. Each array's paired `.rela.*`
/// (found by `sh_info` == the array's index) binds every 8-byte slot to
/// a constructor / destructor function, resolved to its `.text` offset
/// within this unit; the linker rebases and orders them. Slot order (by
/// `r_offset`) is preserved so same-priority entries keep source order.
fn decode_init_arrays(
    bytes: &[u8],
    elf: &super::super::elf_rel::ElfRel,
    init_array_sections: &[(usize, InitTable)],
    symbols: &[NativeSymbol],
    comdat_of: &[Option<u32>],
) -> Result<Vec<NativeInitFunc>, C5Error> {
    let shdrs = &elf.headers;
    let mut init_funcs: Vec<NativeInitFunc> = Vec::new();
    for (shndx, table) in init_array_sections {
        let shndx = *shndx;
        let mut entries: Vec<(u64, InitTarget)> = Vec::new();
        for rela_sh in shdrs
            .iter()
            .filter(|s| s.sh_type == SHT_RELA && s.sh_info as usize == shndx)
        {
            if rela_sh.sh_entsize != ELF64_RELA_SIZE as u64 {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela for init/fini section {shndx} has entry size {}; expected {ELF64_RELA_SIZE}",
                        rela_sh.sh_entsize,
                    ),
                ));
            }
            let rela_bytes = section_slice(bytes, rela_sh)?;
            let n = rela_bytes.len() / ELF64_RELA_SIZE;
            for j in 0..n {
                let rela: Elf64Rela = read_struct(rela_bytes, j * ELF64_RELA_SIZE)?;
                let sym_idx = (rela.r_info >> 32) as usize;
                let sym = symbols.get(sym_idx).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "init/fini reloc references symbol {sym_idx} past the symbol table",
                        ),
                    )
                })?;
                // A global function in a COMDAT group can lose its own
                // text. Bind the slot by name to the surviving definition.
                let section = elf.symbols[sym_idx].shndx as usize;
                if sym.binding != 0
                    && !sym.name.is_empty()
                    && rela.r_addend == 0
                    && sym.section == NativeSymSection::Text
                    && comdat_of.get(section).is_some_and(Option::is_some)
                {
                    entries.push((rela.r_offset, InitTarget::Named(sym.name.clone())));
                    continue;
                }
                let target = sym.init_target(rela.r_addend).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        "init/fini array entry must name a function",
                    )
                })?;
                entries.push((rela.r_offset, target));
            }
        }
        entries.sort_by_key(|&(slot, _)| slot);
        for (_, target) in entries {
            init_funcs.push(NativeInitFunc {
                table: table.clone(),
                target,
                comdat: comdat_of.get(shndx).copied().flatten(),
            });
        }
    }
    Ok(init_funcs)
}

/// The `.note.badc` vendor note. Record types:
///   type=1 NT_BADC_DYLIBS       -- NUL-separated dylib paths.
///   type=2 NT_BADC_BINDING_MAP  -- per-import dylib routing,
///                                  encoded as (u32 LE
///                                  dylib_index, NUL import
///                                  name)+.
///   type=3 NT_BADC_EXPORTS      -- NUL-separated `#pragma export`
///                                  names.
///   type=20 NT_BADC_BINDING_LOCAL -- (NUL import, NUL local name)+ for
///                                   a binding naming another export.
///   type=4 NT_BADC_TLS_INDEX    -- u64 LE `.text` byte offsets of
///                                  Win64 `_tls_index` fixup sites.
///   type=5 NT_BADC_MACHO_TLV_DESC  -- u64 LE TLV `offset_in_block`
///                                     values, one per variable.
///   type=6 NT_BADC_MACHO_TLV_FIXUP -- (u64 offset, u64
///                                     descriptor_index) pairs, the
///                                     part patched in the top byte.
///   type=11 NT_BADC_PROLOGUE_END -- (u64 entry_offset, u64
///                                   post_prologue_offset) `.text` pairs.
///   type=12 NT_BADC_EXTERN_DATA  -- NUL-separated names this unit
///                                  references as data through an
///                                  undefined symbol.
///   type=13 NT_BADC_EARLY_RETURN -- (u64 entry_offset, u64
///                                  frame_offset, u64 return_offset)
///                                  `.text` triples.
///   type=18 NT_BADC_TEXT_CARVE   -- (u64 lo, u64 hi, u64 base, NUL
///                                  name) per code range in a named
///                                  section; types 11 to 16 give code
///                                  offsets ahead of that carve.
///   type=16 NT_BADC_UNWIND       -- (u64 entry_offset, unwind steps
///                                  record) per function.
/// Records under namesz != "badc\0" are skipped silently so future
/// vendor extensions can coexist.
#[derive(Default)]
struct BadcNote {
    dylibs: Vec<String>,
    import_dylib_map: Vec<(String, u32)>,
    import_locals: Vec<(String, String)>,
    exports: Vec<String>,
    tls_index_fixups: Vec<usize>,
    macho_tlv_descriptors: Vec<u64>,
    macho_tlv_fixups: Vec<crate::badc_codegen::MachoTlvFixup>,
    copy_relocs: Vec<(String, String)>,
    tls_symbols: Vec<(String, u64, u64)>,
    macho_tlv_descriptor_syms: Vec<(usize, String)>,
    elf_tpoff_fixups: Vec<(u64, ElfTpoffTarget)>,
    prologue_ends: Vec<(u64, u64)>,
    early_returns: Vec<(u64, u64, u64)>,
    seh_rows: Vec<SehRowAt<u64>>,
    unwind: Vec<(u64, crate::badc_codegen::UnwindSteps)>,
    text_carve: Vec<(u64, u64, u64, String)>,
    /// Unwind steps keyed by the function symbol they describe.
    symbol_unwind: Vec<(String, crate::badc_codegen::UnwindSteps)>,
    extern_data_names: Vec<String>,
    /// `#pragma comment(linker, ...)` strings, link.exe's `.drectve` options.
    linker_directives: Vec<String>,
}

impl BadcNote {
    /// Rebase the code offsets of the rows onto the unit's text blob, where
    /// `sections` placed `.text` and each carved section. An exclusive end
    /// is placed by its last byte.
    fn place_code_rows(&mut self, sections: &[InputSection]) {
        let base = |name: &str| {
            (sections.iter())
                .find(|s| s.family == SectionFamily::Text && s.name == name)
                .map_or(0, |s| s.offset)
        };
        let carve: Vec<(u64, u64, u64)> = (self.text_carve.iter())
            .map(|(lo, hi, at, name)| (*lo, *hi, base(name) + at))
            .collect();
        let text = base(".text");
        let place = |off: u64| match carve.iter().find(|r| (r.0..r.1).contains(&off)) {
            Some(&(lo, _, at)) => at + (off - lo),
            None => text + off,
        };
        let end = |off: u64| place(off.saturating_sub(1)) + u64::from(off > 0);
        for off in &mut self.tls_index_fixups {
            *off = place(*off as u64) as usize;
        }
        for fx in &mut self.macho_tlv_fixups {
            fx.offset = place(fx.offset as u64) as usize;
        }
        for (off, _) in &mut self.elf_tpoff_fixups {
            *off = place(*off);
        }
        for (entry, post) in &mut self.prologue_ends {
            (*entry, *post) = (place(*entry), place(*post));
        }
        for row in &mut self.early_returns {
            *row = (place(row.0), place(row.1), place(row.2));
        }
        for (at, target, handler) in &mut self.seh_rows {
            *at = [place(at[0]), place(at[1]), end(at[2])];
            *target = target.map(place);
            *handler = handler.map(place);
        }
        for (entry, _) in &mut self.unwind {
            *entry = place(*entry);
        }
    }
}

/// A `__try` scope-table row: the function's, the range's begin and end
/// offsets, the `__except` target's, `None` for a `__finally`, and the
/// funclet's, `None` for the constant filter `EXCEPTION_EXECUTE_HANDLER`.
pub(crate) type SehRowAt<T> = ([T; 3], Option<T>, Option<T>);

/// The NUL-separated strings of a note body; an empty run is skipped.
fn nul_separated(body: &[u8]) -> Vec<String> {
    body.split(|&b| b == 0)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect()
}

/// The little-endian u64 words of a note body, a trailing partial word
/// dropped.
fn u64_words(body: &[u8]) -> Vec<u64> {
    body.as_chunks::<8>()
        .0
        .iter()
        .map(|w| u64::from_le_bytes(*w))
        .collect()
}

/// Visit each vendor descriptor in a note section, skipping other vendors.
pub(in super::super) fn visit_badc_records(
    body: &[u8],
    mut visit: impl FnMut(u32, usize, usize) -> Result<(), C5Error>,
) -> Result<(), C5Error> {
    let mut cur = 0usize;
    while cur + core::mem::size_of::<Elf64Nhdr>() <= body.len() {
        let nhdr: Elf64Nhdr = read_struct(body, cur)?;
        let namesz = nhdr.n_namesz as usize;
        let descsz = nhdr.n_descsz as usize;
        let ntype = nhdr.n_type;
        cur += core::mem::size_of::<Elf64Nhdr>();
        let name_end = cur.saturating_add(namesz);
        if name_end > body.len() {
            break;
        }
        let name = &body[cur..name_end];
        let name_padded = (namesz + 3) & !3;
        cur = cur.saturating_add(name_padded);
        let desc_end = cur.saturating_add(descsz);
        if desc_end > body.len() {
            break;
        }
        if name == b"badc\0" {
            visit(ntype, cur, desc_end)?;
        }
        cur = cur.saturating_add((descsz + 3) & !3);
    }
    Ok(())
}

impl BadcNote {
    fn parse(body: &[u8]) -> Result<BadcNote, C5Error> {
        let mut note = BadcNote::default();
        visit_badc_records(body, |ty, start, end| note.record(ty, body, start, end))?;
        Ok(note)
    }

    /// One record's descriptor, `body[cur..desc_end]`.
    fn record(
        &mut self,
        ntype: u32,
        body: &[u8],
        cur: usize,
        desc_end: usize,
    ) -> Result<(), C5Error> {
        let desc = &body[cur..desc_end];
        match ntype {
            1 => self.dylibs.extend(nul_separated(desc)),
            2 => {
                let mut bm_cur = cur;
                while bm_cur + 4 <= desc_end {
                    let idx = u32::from_le_bytes(body[bm_cur..bm_cur + 4].try_into().unwrap());
                    bm_cur += 4;
                    let name_start = bm_cur;
                    let Some(nul_pos) = body[bm_cur..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let name_end = name_start + nul_pos;
                    let imp_name =
                        String::from_utf8_lossy(&body[name_start..name_end]).into_owned();
                    bm_cur = name_end + 1;
                    self.import_dylib_map.push((imp_name, idx));
                }
            }
            3 => self.exports.extend(nul_separated(desc)),
            20 => {
                let names = nul_separated(desc);
                let pairs = names.as_chunks::<2>().0.iter();
                self.import_locals
                    .extend(pairs.map(|[n, l]| (n.clone(), l.clone())));
            }
            4 => self
                .tls_index_fixups
                .extend(u64_words(desc).into_iter().map(|off| off as usize)),
            5 => self.macho_tlv_descriptors.extend(u64_words(desc)),
            6 => {
                let mut tc = cur;
                while tc + 16 <= desc_end {
                    let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                    let words = [word(tc), word(tc + 8)];
                    let fixup = crate::badc_codegen::MachoTlvFixup::from_note_words(words)
                        .ok_or_else(|| {
                            link_err(
                                Code::MALFORMED_INPUT,
                                MODULE,
                                &format!("a TLV fixup note names part {}", words[1] >> 56),
                            )
                        })?;
                    self.macho_tlv_fixups.push(fixup);
                    tc += 16;
                }
            }
            7 => {
                let mut c = cur;
                while c < desc_end {
                    let Some(p1) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let local = String::from_utf8_lossy(&body[c..c + p1]).into_owned();
                    c += p1 + 1;
                    let Some(p2) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let host = String::from_utf8_lossy(&body[c..c + p2]).into_owned();
                    c += p2 + 1;
                    self.copy_relocs.push((local, host));
                }
            }
            8 => {
                let mut c = cur;
                while c + 16 <= desc_end {
                    let off = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let size = u64::from_le_bytes(body[c + 8..c + 16].try_into().unwrap());
                    c += 16;
                    let Some(p) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let nm = String::from_utf8_lossy(&body[c..c + p]).into_owned();
                    c += p + 1;
                    self.tls_symbols.push((nm, off, size));
                }
            }
            9 => {
                let mut c = cur;
                while c + 8 <= desc_end {
                    let idx = u64::from_le_bytes(body[c..c + 8].try_into().unwrap()) as usize;
                    c += 8;
                    let Some(p) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let nm = String::from_utf8_lossy(&body[c..c + p]).into_owned();
                    c += p + 1;
                    self.macho_tlv_descriptor_syms.push((idx, nm));
                }
            }
            10 => {
                let mut c = cur;
                while c + 9 <= desc_end {
                    let text_off = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let kind = body[c + 8];
                    c += 9;
                    let target = if kind == 0 {
                        if c + 8 > desc_end {
                            break;
                        }
                        let off = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                        c += 8;
                        ElfTpoffTarget::Local(off)
                    } else {
                        let Some(p) = body[c..desc_end].iter().position(|&b| b == 0) else {
                            break;
                        };
                        let nm = String::from_utf8_lossy(&body[c..c + p]).into_owned();
                        c += p + 1;
                        ElfTpoffTarget::Extern(nm)
                    };
                    self.elf_tpoff_fixups.push((text_off, target));
                }
            }
            11 => {
                let mut c = cur;
                while c + 16 <= desc_end {
                    let entry = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let post = u64::from_le_bytes(body[c + 8..c + 16].try_into().unwrap());
                    self.prologue_ends.push((entry, post));
                    c += 16;
                }
            }
            12 => self.extern_data_names.extend(nul_separated(desc)),
            13 => {
                let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                let mut c = cur;
                while c + 24 <= desc_end {
                    self.early_returns
                        .push((word(c), word(c + 8), word(c + 16)));
                    c += 24;
                }
            }
            // Rows without a filter field, all EXCEPTION_EXECUTE_HANDLER;
            // then rows with one.
            14 | 15 => {
                let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                let size = if ntype == 14 { 32 } else { 40 };
                let mut c = cur;
                let some =
                    |w: u64| (w != crate::badc_backend::object::elf_reloc::SEH_NONE).then_some(w);
                while c + size <= desc_end {
                    let at = [word(c), word(c + 8), word(c + 16)];
                    let handler = (ntype == 15).then(|| word(c + 32)).and_then(some);
                    self.seh_rows.push((at, some(word(c + 24)), handler));
                    c += size;
                }
            }
            17 => self.linker_directives.extend(nul_separated(desc)),
            19 => {
                let mut c = cur;
                while let Some(n) = body[c..desc_end].iter().position(|&b| b == 0) {
                    let name = String::from_utf8_lossy(&body[c..c + n]).into_owned();
                    let Some((steps, len)) =
                        crate::badc_codegen::UnwindSteps::decode(&body[c + n + 1..desc_end])
                    else {
                        break;
                    };
                    self.symbol_unwind.push((name, steps));
                    c += n + 1 + len;
                }
            }
            18 => {
                let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                let mut c = cur;
                while c + 24 < desc_end {
                    let Some(n) = body[c + 24..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let name = String::from_utf8_lossy(&body[c + 24..c + 24 + n]).into_owned();
                    self.text_carve
                        .push((word(c), word(c + 8), word(c + 16), name));
                    c += 24 + n + 1;
                }
            }
            16 => {
                let mut c = cur;
                while c + 8 <= desc_end {
                    let entry = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let Some((steps, len)) =
                        crate::badc_codegen::UnwindSteps::decode(&body[c + 8..desc_end])
                    else {
                        break;
                    };
                    self.unwind.push((entry, steps));
                    c += 8 + len;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// The DWARF sections, copied verbatim; the linker concatenates
/// per-unit blobs and rebases addresses through the matching
/// `.rela.debug_*` relocations. Empty when the producer emitted none.
#[derive(Default)]
struct DebugSections {
    info: Vec<u8>,
    abbrev: Vec<u8>,
    line: Vec<u8>,
    str: Vec<u8>,
    info_relocs: Vec<NativeReloc>,
    line_relocs: Vec<NativeReloc>,
    other: Vec<DebugInput>,
}

fn debug_sections(
    bytes: &[u8],
    shdrs: &[Elf64Shdr],
    shstrtab_bytes: &[u8],
    roles: &SectionRoles,
    n_syms: usize,
) -> Result<DebugSections, C5Error> {
    let copy = |idx: Option<usize>| -> Result<Vec<u8>, C5Error> {
        match idx {
            Some(i) => Ok(section_slice(bytes, &shdrs[i])?.to_vec()),
            None => Ok(Vec::new()),
        }
    };
    let relocs = |idx: Option<usize>| -> Result<Vec<NativeReloc>, C5Error> {
        match idx {
            Some(i) => parse_rela(bytes, &shdrs[i], i, n_syms),
            None => Ok(Vec::new()),
        }
    };
    use crate::badc_backend::object::elf_abi::SHF_STRINGS;
    let mut other = Vec::with_capacity(roles.debug_other.len());
    for &i in &roles.debug_other {
        let rela = shdrs
            .iter()
            .position(|sh| sh.sh_type == SHT_RELA && sh.sh_info as usize == i);
        other.push(DebugInput {
            name: strtab_str(shstrtab_bytes, shdrs[i].sh_name as usize)?.to_string(),
            bytes: copy(Some(i))?,
            strings: shdrs[i].sh_flags & SHF_STRINGS != 0,
            relocs: relocs(rela)?,
        });
    }
    Ok(DebugSections {
        info: copy(roles.debug_info)?,
        abbrev: copy(roles.debug_abbrev)?,
        line: copy(roles.debug_line)?,
        str: copy(roles.debug_str)?,
        info_relocs: relocs(roles.rela_debug_info)?,
        line_relocs: relocs(roles.rela_debug_line)?,
        other,
    })
}
/// Parse a `.rela.<target>` section body into a list of
/// [`NativeReloc`] entries. The section header carries the
/// section the rela entries apply to (`sh_info`); the parser
/// returns the entries opaque -- the caller routes them by the
/// section context. Used for `.rela.debug_info` /
/// `.rela.debug_line` so the linker can rebase address slots
/// inside the DWARF byte streams without growing a parallel
/// `text_relocs` / `data_relocs` pair per section.
fn parse_rela(
    bytes: &[u8],
    sh: &Elf64Shdr,
    section: usize,
    n_syms: usize,
) -> Result<Vec<NativeReloc>, C5Error> {
    if sh.sh_size == 0 {
        return Ok(Vec::new());
    }
    let body = section_slice(bytes, sh)?;
    let entsize = ELF64_RELA_SIZE;
    if !body.len().is_multiple_of(entsize) {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                ".rela section size {} is not a multiple of {}",
                body.len(),
                entsize,
            ),
        ));
    }
    let count = body.len() / entsize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let rela: Elf64Rela = read_struct(body, i * entsize)?;
        // ELF64 `r_info` packs the symbol index in the high 32 bits and
        // the relocation type in the low 32 (ELF64_R_SYM / _R_TYPE).
        check_reloc_sym((rela.r_info >> 32) as usize, n_syms, section, i)?;
        out.push(NativeReloc {
            offset: rela.r_offset,
            sym_idx: (rela.r_info >> 32) as usize,
            rtype: (rela.r_info & 0xffff_ffff) as u32,
            addend: rela.r_addend,
        });
    }
    Ok(out)
}

/// Dense `shndx -> (merged section kind, rebase offset)` table. The
/// offset is what a symbol's `st_value` needs so it lands at the
/// right position inside the merged section; the base maps cover
/// every section in a family (the unqualified `.text` / `.rodata` /
/// `.data` / `.bss` sit at base 0 by construction).
///
/// One entry per section index, so a symbol lookup is an index rather
/// than a scan of four tables. `None` marks a section that carries no
/// merged payload -- its symbols surface as UNDEF, the same treatment
/// a genuinely undefined reference gets.
struct ShndxMap {
    entries: Vec<Option<(NativeSymSection, u64)>>,
}

impl ShndxMap {
    fn build(
        n_sections: usize,
        families: &[(&[(usize, u64)], NativeSymSection)],
        debug_info_idx: Option<usize>,
        debug_abbrev_idx: Option<usize>,
        debug_line_idx: Option<usize>,
        debug_str_idx: Option<usize>,
        debug_other: &[usize],
    ) -> Self {
        let mut entries = alloc::vec![None; n_sections];
        for (bases, kind) in families {
            for &(idx, base) in *bases {
                if idx < entries.len() {
                    entries[idx] = Some((*kind, base));
                }
            }
        }
        for (idx, kind) in [
            (debug_info_idx, NativeSymSection::DebugInfo),
            (debug_abbrev_idx, NativeSymSection::DebugAbbrev),
            (debug_line_idx, NativeSymSection::DebugLine),
            (debug_str_idx, NativeSymSection::DebugStr),
        ] {
            if let Some(i) = idx.filter(|&i| i < entries.len()) {
                entries[i] = Some((kind, 0));
            }
        }
        for (k, &i) in debug_other.iter().enumerate() {
            if i < entries.len() {
                entries[i] = Some((NativeSymSection::DebugOther(k as u16), 0));
            }
        }
        Self { entries }
    }

    /// The family and base of the section a symbol's index names: an
    /// extended index is always a section, a 16-bit one may be special.
    fn lookup_symbol(&self, shndx: u32, extended: bool) -> (NativeSymSection, u64) {
        if extended {
            self.lookup_index(shndx)
        } else {
            self.lookup(shndx as u16)
        }
    }

    /// The family and base of section `shndx`.
    fn lookup_index(&self, shndx: u32) -> (NativeSymSection, u64) {
        (self.entries.get(shndx as usize).copied().flatten())
            .unwrap_or((NativeSymSection::Undef, 0))
    }

    fn lookup(&self, shndx: u16) -> (NativeSymSection, u64) {
        match shndx {
            SHN_UNDEF => (NativeSymSection::Undef, 0),
            SHN_ABS => (NativeSymSection::Abs, 0),
            // st_value is the requested alignment for SHN_COMMON
            // symbols; the symbol decoder preserves it in
            // NativeSymbol::value (no rebasing -- there is no
            // backing section to concatenate into yet).
            SHN_COMMON => (NativeSymSection::Common, 0),
            _ => self
                .entries
                .get(shndx as usize)
                .copied()
                .flatten()
                .unwrap_or((NativeSymSection::Undef, 0)),
        }
    }
}
