//! What the three final-image writers share: the pointer initializers baked
//! into the data image, the TLS template's address constants, the
//! switch-table entries, and the DWARF sections of an image.

use crate::badc_codegen::diag::Code;
use alloc::format;
use alloc::vec::Vec;

use super::{Build, Target, dwarf};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::program::Program;

fn internal(msg: alloc::string::String) -> C5Error {
    C5Error::internal(&msg)
}

/// The error for a 32-bit displacement the image's layout puts out of
/// reach, in GNU ld's words. The inputs decide it, by their sizes and their
/// alignments, so it is the link's error and not the writer's.
pub(crate) fn out_of_reach(format: &str, what: &str, value: i64) -> C5Error {
    C5Error::hard(
        crate::badc_codegen::diag::Code::RELOCATION,
        alloc::format!(
            "relocation truncated to fit: {format} {what}: the displacement {value:#x} does \
             not fit 32 bits"
        ),
    )
}

/// The data image past the read-only prefix with every pointer initializer
/// resolved to its link-time address (the writer's load-time relocation
/// slides it) and every object-linked pc-relative slot holding `target -
/// slot` at its width, which slides on its own; an image-relative one holds
/// `target - image_base`, which a PE image has at `__ImageBase` and a Mach-O
/// image at its header.
pub(crate) fn bake_data_relocs(
    format: &str,
    span: &str,
    build: &Build,
    ro_len: u64,
    text_vmaddr: u64,
    image_base: Option<u64>,
    data_off_to_vaddr: &dyn Fn(u64) -> u64,
) -> Result<Vec<u8>, C5Error> {
    let mut data = build.data[ro_len as usize..].to_vec();
    let slot =
        |data: &[u8], data_offset: u64, kind: &str, width: usize| -> Result<usize, C5Error> {
            let off = super::reloc_slot_in_data(format, data_offset, ro_len, kind)?;
            if off + width > data.len() {
                return Err(internal(format!(
                    "{format}: {kind} reloc offset {off:#x} past end of {span} ({})",
                    data.len()
                )));
            }
            Ok(off)
        };
    for r in &build.data_relocs {
        let absolute = data_off_to_vaddr(r.target_anchor)
            .wrapping_add(r.target_offset.wrapping_sub(r.target_anchor));
        let off = slot(&data, r.data_offset, "data", 8)?;
        data[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
    }
    for r in &build.code_relocs {
        let ent_pc = r.target_ent_pc as usize;
        let Some(native_off) = build.native_entry(ent_pc) else {
            return Err(internal(format!(
                "{format}: code reloc references missing ent_pc {ent_pc}"
            )));
        };
        let absolute = (text_vmaddr + native_off as u64).wrapping_add_signed(r.addend);
        let off = slot(&data, r.data_offset, "code", 8)?;
        #[cfg(feature = "codegen_test")]
        if std::env::var("BADC_DEBUG_CODE_RELOCS").is_ok() {
            std::eprintln!(
                "[code_reloc] data_off={:#x} target_ent_pc={} native_off={:#x} preferred_va={:#x}",
                r.data_offset,
                ent_pc,
                native_off,
                absolute,
            );
        }
        data[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
    }
    for r in &build.label_relocs {
        let absolute = text_vmaddr + r.text_offset;
        let off = slot(&data, r.data_offset, "label", 8)?;
        data[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
    }
    for r in &build.data_pcrel_relocs {
        let target = if r.target_in_data {
            data_off_to_vaddr(r.target_anchor)
                .wrapping_add(r.target_offset.wrapping_sub(r.target_anchor))
        } else {
            text_vmaddr + r.target_offset
        };
        let from = match (r.image_relative, image_base) {
            (false, _) => data_off_to_vaddr(r.slot_data_offset),
            (true, Some(base)) => base,
            (true, None) => {
                return Err(C5Error::hard(
                    Code::OBJECT_FORMAT,
                    format!(
                        "an image-relative data slot names a PE construct; a {format} image has no image base"
                    ),
                ));
            }
        };
        let width = r.width as usize;
        let off = super::reloc_slot_in_data(format, r.slot_data_offset, ro_len, "pcrel")?;
        if off + width > data.len() {
            return Err(internal(format!(
                "{format}: data pcrel slot {off:#x} past end of {span} ({})",
                data.len()
            )));
        }
        let value = target as i64 - from as i64;
        if r.branch26 {
            let word = u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
            let word = crate::badc_codegen::aarch64::patch::branch26_word(word, value).ok_or_else(
                || {
                    C5Error::hard(
                        Code::RELOCATION,
                        format!(
                            "{format}: a branch at data slot {off:#x} cannot reach {target:#x}"
                        ),
                    )
                },
            )?;
            data[off..off + 4].copy_from_slice(&word.to_le_bytes());
            continue;
        }
        if width == 8 {
            data[off..off + 8].copy_from_slice(&value.to_le_bytes());
            continue;
        }
        if r.image_relative
            && let Ok(rva) = u32::try_from(value)
        {
            data[off..off + 4].copy_from_slice(&rva.to_le_bytes());
            continue;
        }
        let Ok(v) = i32::try_from(value) else {
            return Err(out_of_reach(
                format,
                &format!("data pcrel slot {off:#x}"),
                value,
            ));
        };
        data[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    for s in &build.image_base_slots {
        let absolute = image_base_value(format, image_base, s)?;
        let off = slot(&data, s.data_offset, "image base", 8)?;
        data[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
    }
    Ok(data)
}

/// The link-time value of a slot naming the image base: PE's `__ImageBase`,
/// the Mach-O header.
fn image_base_value(
    format: &str,
    image_base: Option<u64>,
    s: &crate::badc_codegen::ImageBaseSlot,
) -> Result<u64, C5Error> {
    let Some(base) = image_base else {
        return Err(C5Error::hard(
            Code::OBJECT_FORMAT,
            format!("`__ImageBase` names a PE construct; a {format} image has none"),
        ));
    };
    Ok(base.wrapping_add_signed(s.addend))
}

/// Address-constant initializers of `_Thread_local` objects, as `(offset
/// within the TLS template, link-time absolute target)`.
pub(crate) fn tls_reloc_sites(
    format: &str,
    build: &Build,
    data_off_to_vaddr: &dyn Fn(u64) -> u64,
    text_vmaddr: u64,
    image_base: Option<u64>,
) -> Result<Vec<(usize, u64)>, C5Error> {
    if let Some(r) = build.tls_extern_data_relocs.first() {
        return Err(C5Error::hard(
            Code::UNDEFINED_SYMBOL,
            format!(
                "undefined reference to `{}` in a `_Thread_local` initializer: \
             the template's address constant must resolve within the image",
                r.symbol_name,
            ),
        ));
    }
    let mut sites = Vec::with_capacity(build.tls_data_relocs.len() + build.tls_code_relocs.len());
    for r in &build.tls_data_relocs {
        let absolute = data_off_to_vaddr(r.target_anchor)
            .wrapping_add(r.target_offset.wrapping_sub(r.target_anchor));
        sites.push((r.data_offset as usize, absolute));
    }
    for r in &build.tls_code_relocs {
        let ent_pc = r.target_ent_pc as usize;
        let Some(native_off) = build.native_entry(ent_pc) else {
            return Err(internal(format!(
                "{format}: TLS code reloc references missing ent_pc {ent_pc}"
            )));
        };
        let absolute = (text_vmaddr + native_off as u64).wrapping_add_signed(r.addend);
        sites.push((r.data_offset as usize, absolute));
    }
    for s in &build.tls_image_base_slots {
        sites.push((
            s.data_offset as usize,
            image_base_value(format, image_base, s)?,
        ));
    }
    sites.sort_unstable();
    Ok(sites)
}

/// The TLS template with its address constants resolved.
pub(crate) fn bake_tls_template(
    format: &str,
    span: &str,
    template: &[u8],
    sites: &[(usize, u64)],
) -> Result<Vec<u8>, C5Error> {
    let mut out = template.to_vec();
    for &(off, absolute) in sites {
        if off + 8 > out.len() {
            return Err(internal(format!(
                "{format}: TLS reloc offset {off:#x} past end of {span} ({})",
                out.len()
            )));
        }
        out[off..off + 8].copy_from_slice(&absolute.to_le_bytes());
    }
    Ok(out)
}

/// Each switch-table entry as `target - table_base`, a difference that
/// slides with the image.
pub(crate) fn patch_jump_table(
    format: &str,
    slot: &str,
    table: &mut [u8],
    text_vmaddr: u64,
    jt_vmaddr: u64,
    rel32: &[crate::badc_codegen::RodataRel32],
) -> Result<(), C5Error> {
    for r in rel32 {
        let value = (text_vmaddr + r.text_offset) as i64 - (jt_vmaddr + r.base_offset) as i64;
        let Ok(v) = i32::try_from(value) else {
            return Err(out_of_reach(
                format,
                &format!("{slot} slot {:#x}", r.slot_offset),
                value,
            ));
        };
        let at = r.slot_offset as usize;
        table[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    Ok(())
}

/// The DWARF sections of an image.
pub(crate) fn image_dwarf(
    program: &Program,
    build: &Build,
    target: Target,
    text_vmaddr: u64,
    start_stub_range: Option<(u64, u64)>,
    data: Option<&dyn Fn(u64) -> u64>,
) -> Result<dwarf::DwarfSections, C5Error> {
    let frame = || dwarf::frame_table(build, target, text_vmaddr, start_stub_range);
    if cfg!(feature = "debuginfo")
        && let Some(md) = &build.merged_dwarf
    {
        let mut debug_info = md.debug_info.clone();
        let mut debug_line = md.debug_line.clone();
        for r in &md.debug_info_text_relocs {
            super::apply_merged_dwarf_text_reloc(&mut debug_info, r, text_vmaddr)?;
        }
        for r in &md.debug_line_text_relocs {
            super::apply_merged_dwarf_text_reloc(&mut debug_line, r, text_vmaddr)?;
        }
        let relocated = |s: &crate::badc_codegen::MergedDwarfSection| -> Result<Vec<u8>, C5Error> {
            let mut bytes = s.bytes.clone();
            for r in &s.text_relocs {
                super::apply_merged_dwarf_text_reloc(&mut bytes, r, text_vmaddr)?;
            }
            if let Some(data) = data {
                for r in &s.data_relocs {
                    super::apply_merged_dwarf_data_reloc(&mut bytes, r, data)?;
                }
            }
            Ok(bytes)
        };
        let mut other = Vec::with_capacity(md.other.len());
        for s in &md.other {
            other.push((s.name.clone(), relocated(s)?));
        }
        if let Some(data) = data {
            for r in &md.debug_info_data_relocs {
                super::apply_merged_dwarf_data_reloc(&mut debug_info, r, data)?;
            }
        }
        let mut debug_frame = relocated(&md.debug_frame)?;
        dwarf::append_frame_table(&mut debug_frame, &frame());
        return Ok(dwarf::DwarfSections {
            debug_info,
            debug_abbrev: md.debug_abbrev.clone(),
            debug_line,
            debug_str: md.debug_str.clone(),
            debug_frame,
            other,
        });
    }
    Ok(if cfg!(feature = "debuginfo") && build.debug_info {
        dwarf::DwarfSections {
            debug_frame: frame(),
            ..unit_dwarf_at(program, build, target, text_vmaddr, data)
        }
    } else {
        dwarf::DwarfSections::default()
    })
}

/// The unit's DWARF from the relocatable emitter, its address slots filled
/// as a link of the unit alone fills them: the text at `text_vmaddr`, the
/// unit's own sections at offset 0, an object at the address `data` gives
/// its data offset, a thread-local one at its offset in the TLS block.
fn unit_dwarf_at(
    program: &Program,
    build: &Build,
    target: Target,
    text_vmaddr: u64,
    data: Option<&dyn Fn(u64) -> u64>,
) -> dwarf::DwarfSections {
    use super::dwarf_reloc::{DwarfReloc, DwarfRelocTarget};
    let machine = match target {
        Target::ElfX64(_) | Target::WindowsX64 => super::Machine::X86_64,
        _ => super::Machine::Aarch64,
    };
    let mut d =
        super::dwarf_reloc::emit(program, build, &program.source_path, machine, target, &[]);
    let mut objects: alloc::collections::BTreeMap<&str, u64> = alloc::collections::BTreeMap::new();
    for s in &program.symbols {
        if s.class == crate::badc_codegen::symbol::SymbolClass::Glo as i64
            && s.defined_here
            && !s.name.is_empty()
        {
            objects.entry(s.link_name()).or_insert(s.val as u64);
        }
    }
    let names = &d.reloc_symbols;
    let value = |r: &DwarfReloc| -> Option<u64> {
        let object = |i: u32| objects.get(names.get(i as usize)?.as_str()).copied();
        let base = match r.target {
            DwarfRelocTarget::Text => text_vmaddr,
            DwarfRelocTarget::DebugLine
            | DwarfRelocTarget::DebugAbbrev
            | DwarfRelocTarget::DebugStr => 0,
            DwarfRelocTarget::Symbol(i) => data?(object(i)?),
            DwarfRelocTarget::ThreadLocalSymbol(i) => object(i)?,
        };
        Some(base.wrapping_add_signed(r.addend))
    };
    let fill = |bytes: &mut [u8], relocs: &[DwarfReloc]| {
        for r in relocs {
            let (at, n) = (r.offset as usize, r.width.bytes());
            if let (Some(v), Some(slot)) = (value(r), bytes.get_mut(at..at + n)) {
                slot.copy_from_slice(&v.to_le_bytes()[..n]);
            }
        }
    };
    fill(&mut d.debug_info, &d.info_relocs);
    fill(&mut d.debug_line, &d.line_relocs);
    dwarf::DwarfSections {
        debug_info: d.debug_info,
        debug_abbrev: d.debug_abbrev,
        debug_line: d.debug_line,
        debug_str: d.debug_str,
        ..Default::default()
    }
}
