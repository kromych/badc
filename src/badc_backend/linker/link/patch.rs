//! Apply machine-specific relocations and defer image-relative references.

use super::{
    AppliedTextReloc, C5Error, Code, MODULE, MergedTarget, NativeMachine, NativeReloc,
    NativeSymSection, PendingImportReloc, R_AARCH64_ABS32, R_AARCH64_ABS64,
    R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_LO21,
    R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26, R_AARCH64_JUMP26, R_AARCH64_LD64_GOT_LO12_NC,
    R_PE_ADDR32NB, R_X86_64_GOTOFF64, R_X86_64_GOTPC32, R_X86_64_GOTPC64, R_X86_64_GOTPCREL,
    R_X86_64_PC32, R_X86_64_PLT32, R_X86_64_PLTOFF64, R_X86_64_REX_GOTPCRELX, RelocSite,
    TprelField, Vec, aarch64_dtprel_field, aarch64_ldst_lo12_scale, aarch64_movw_field,
    aarch64_pcrel_imm_field, aarch64_tprel_field, format, internal_err, is_branch_reloc, link_err,
    pcrel_data_field, reloc_desc, tls_relax, write_pcrel_field, x86_64_abs_field,
    x86_64_tpoff_field,
};

/// Resolve a reference to an unresolved STB_WEAK UNDEF symbol to
/// address 0 (ELF behavior for a weak reference nothing on the link
/// line satisfies). A branch becomes a no-op, matching the GNU
/// linkers' AArch64 handling of branches to undefined weak symbols;
/// an address-materializing instruction is rewritten to produce the
/// constant 0 so the `if (fn) fn();` guard idiom reads a null
/// pointer. Instruction shapes outside the supported set are a
/// diagnostic, never a silent import.
pub(super) fn resolve_weak_undef_to_zero(
    machine: NativeMachine,
    text: &mut [u8],
    patch_offset: usize,
    reloc: &NativeReloc,
    name: &str,
) -> Result<(), C5Error> {
    let unsupported = |what: &str| {
        link_err(
            Code::RELOCATION,
            MODULE,
            &format!("unresolved weak reference to `{name}`: cannot resolve {what} to address 0",),
        )
    };
    if patch_offset
        .checked_add(4)
        .is_none_or(|end| end > text.len())
    {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "relocation patch offset 0x{patch_offset:x} past end of text (len {})",
                text.len(),
            ),
        ));
    }
    use crate::badc_backend::object::weak_undef as wu;
    let ok = match (machine, reloc.rtype) {
        (NativeMachine::Aarch64, R_AARCH64_CALL26) | (NativeMachine::Aarch64, R_AARCH64_JUMP26) => {
            wu::aarch64_branch_to_nop(text, patch_offset)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADR_PREL_PG_HI21) => {
            wu::aarch64_adrp_to_zero(text, patch_offset)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADD_ABS_LO12_NC) => {
            wu::aarch64_add_lo12_to_zero(text, patch_offset)
        }
        // An unrelaxed GOT pair: the page half takes the same rewrite as
        // ADR_PREL, the load half becomes the null address itself.
        (NativeMachine::Aarch64, R_AARCH64_ADR_GOT_PAGE) => {
            wu::aarch64_adrp_to_zero(text, patch_offset)
        }
        (NativeMachine::Aarch64, R_AARCH64_LD64_GOT_LO12_NC) => {
            wu::aarch64_got_load_to_zero(text, patch_offset)
        }
        (NativeMachine::X86_64, R_X86_64_PLT32) | (NativeMachine::X86_64, R_X86_64_PC32) => {
            // `r_offset` names the disp32 field; the instruction starts
            // one byte ahead for `call rel32`, three for a rip-relative
            // `lea`.
            (patch_offset >= 1 && wu::x86_64_branch_to_nop(text, patch_offset - 1))
                || (patch_offset >= 3 && wu::x86_64_lea_to_zero(text, patch_offset - 3))
        }
        (NativeMachine::X86_64, R_X86_64_GOTPCREL)
        | (NativeMachine::X86_64, R_X86_64_REX_GOTPCRELX) => {
            patch_offset >= 3 && wu::x86_64_got_load_to_zero(text, patch_offset - 3)
        }
        _ => return Err(unsupported(&reloc_desc(machine, reloc.rtype))),
    };
    if ok {
        Ok(())
    } else {
        Err(unsupported("the referencing instruction"))
    }
}

/// A patch site derives from an object's `r_offset`, which is
/// untrusted input, so every patcher checks its field is inside the
/// stream before indexing rather than panicking on the slice bound.
fn check_patch_bounds(text: &[u8], offset: usize, width: usize) -> Result<(), C5Error> {
    if offset.checked_add(width).is_none_or(|end| end > text.len()) {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "relocation patch offset 0x{offset:x} past end of text (len {})",
                text.len(),
            ),
        ));
    }
    Ok(())
}

pub(super) fn apply_reloc(
    text: &mut [u8],
    patch_offset: usize,
    target: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    check_patch_bounds(text, patch_offset, 4)?;
    if site.machine == NativeMachine::Aarch64 && aarch64_pcrel_imm_field(site.rtype).is_some() {
        return patch_aarch64_pcrel(text, patch_offset, target, site);
    }
    // A `.long x - .` / `.quad x - .` word inside an executable
    // section. Its value is a distance, so the merged offsets it is
    // computed from carry it without the image base.
    if let Some((width, check)) = pcrel_data_field(site.machine, site.rtype) {
        check_patch_bounds(text, patch_offset, width as usize)?;
        let disp = target - patch_offset as i64;
        return write_pcrel_field(&mut text[patch_offset..], disp, width, check, site);
    }
    match (site.machine, site.rtype) {
        (NativeMachine::X86_64, R_X86_64_PLT32) | (NativeMachine::X86_64, R_X86_64_PC32) => {
            patch_x86_64_pc32(text, patch_offset, target, site)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADR_PREL_PG_HI21) => {
            patch_aarch64_adr_pg(text, patch_offset, target)
        }
        (NativeMachine::Aarch64, R_AARCH64_ADD_ABS_LO12_NC) => {
            patch_aarch64_add_lo12(text, patch_offset, target)
        }
        // `adr`: a byte-granular 21-bit displacement split across
        // immlo (30:29) and immhi (23:5), so it cannot ride the
        // contiguous-field table above.
        (NativeMachine::Aarch64, R_AARCH64_ADR_PREL_LO21) => {
            let disp = target - patch_offset as i64;
            if !(-(1i64 << 20)..(1i64 << 20)).contains(&disp) {
                return Err(site.truncated(disp));
            }
            let d = disp as u32;
            let mut instr =
                u32::from_le_bytes(text[patch_offset..patch_offset + 4].try_into().unwrap());
            instr = (instr & 0x9f00_001f) | ((d & 3) << 29) | (((d >> 2) & 0x7_ffff) << 5);
            text[patch_offset..patch_offset + 4].copy_from_slice(&instr.to_le_bytes());
            Ok(())
        }
        // An object carrying a relocation form this linker has no
        // patcher for is an unsupported input, not a broken invariant.
        _ => Err(site.unsupported()),
    }
}

/// Write `S + A` where the value is a link-time constant -- a
/// reference to an `SHN_ABS` symbol. Only the forms whose field holds
/// an absolute value apply: a PC-relative or page-relative form over a
/// constant needs the site's runtime address, which an image the loader
/// places has only at load time.
pub(super) fn apply_absolute_reloc(
    text: &mut [u8],
    patch_offset: usize,
    value: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    if site.machine == NativeMachine::Aarch64
        && let Some((group, signed, check)) = aarch64_movw_field(site.rtype)
    {
        use crate::badc_codegen::aarch64::patch;
        check_patch_bounds(text, patch_offset, 4)?;
        if let Some(bits) = check
            && !patch::movw_fits(value, bits, signed)
        {
            return Err(site.truncated(value));
        }
        let word = u32::from_le_bytes(text[patch_offset..patch_offset + 4].try_into().unwrap());
        let word = patch::movw_word(word, group, signed, value);
        text[patch_offset..patch_offset + 4].copy_from_slice(&word.to_le_bytes());
        return Ok(());
    }
    if let Some((width, check)) = super::super::image::abs_field(site.machine, site.rtype) {
        check_patch_bounds(text, patch_offset, width as usize)?;
        if !check.admits(value, width) {
            return Err(site.truncated(value));
        }
        let n = width as usize;
        text[patch_offset..patch_offset + n].copy_from_slice(&value.to_le_bytes()[..n]);
        return Ok(());
    }
    Err(site.unsupported())
}

/// Write a local-exec `TPREL(S + A)` into the field `site`'s relocation
/// names, or a local-dynamic offset taken from the thread pointer.
pub(super) fn apply_tprel_reloc(
    text: &mut [u8],
    patch_offset: usize,
    value: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    use crate::badc_codegen::aarch64::patch;
    if let Some((width, check)) =
        x86_64_tpoff_field(site.rtype).or_else(|| tls_relax::x86_64_dtpoff_field(site.rtype))
        && site.machine == NativeMachine::X86_64
    {
        check_patch_bounds(text, patch_offset, width as usize)?;
        if !check.admits(value, width) {
            return Err(site.truncated(value));
        }
        let n = width as usize;
        text[patch_offset..patch_offset + n].copy_from_slice(&value.to_le_bytes()[..n]);
        return Ok(());
    }
    let Some(field) = aarch64_tprel_field(site.rtype)
        .or_else(|| aarch64_dtprel_field(site.rtype))
        .filter(|_| site.machine == NativeMachine::Aarch64)
    else {
        return Err(site.unsupported());
    };
    check_patch_bounds(text, patch_offset, 4)?;
    let word = u32::from_le_bytes(text[patch_offset..patch_offset + 4].try_into().unwrap());
    let word = match field {
        TprelField::Add { hi, check } => {
            let shift = if hi { 12 } else { 0 };
            if check && !(0..1i64 << (shift + 12)).contains(&value) {
                return Err(site.truncated(value));
            }
            (word & !(0xfff << 10)) | ((((value >> shift) & 0xfff) as u32) << 10)
        }
        TprelField::Movw(group, signed, check) => {
            if let Some(bits) = check
                && !patch::movw_fits(value, bits, signed)
            {
                return Err(site.truncated(value));
            }
            patch::movw_word(word, group, signed, value)
        }
        TprelField::Ldst(scale) => {
            let in_page = value & 0xfff;
            if in_page % scale as i64 != 0 {
                return Err(site.misaligned(in_page, scale));
            }
            (word & !(0xfff << 10)) | (((in_page / scale as i64) as u32) << 10)
        }
    };
    text[patch_offset..patch_offset + 4].copy_from_slice(&word.to_le_bytes());
    Ok(())
}

/// Write `(target - offset) / scale` into the contiguous signed
/// immediate [`aarch64_pcrel_imm_field`] describes. Covers the branch
/// and PC-relative-literal forms: CALL26 / JUMP26, CONDBR19,
/// LD_PREL_LO19 and TSTBR14.
pub(super) fn patch_aarch64_pcrel(
    text: &mut [u8],
    offset: usize,
    target: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    let (lsb, width, scale) = aarch64_pcrel_imm_field(site.rtype).ok_or_else(|| {
        internal_err(
            MODULE,
            "patch_aarch64_pcrel: type carries no PC-relative immediate",
        )
    })?;
    check_patch_bounds(text, offset, 4)?;
    let disp = target - offset as i64;
    if disp.rem_euclid(scale as i64) != 0 {
        return Err(site.misaligned(disp, scale));
    }
    let units = disp / scale as i64;
    if !(-(1i64 << (width - 1))..(1i64 << (width - 1))).contains(&units) {
        return Err(site.truncated(disp));
    }
    let mask = ((1u32 << width) - 1) << lsb;
    let mut instr = u32::from_le_bytes(text[offset..offset + 4].try_into().unwrap());
    instr = (instr & !mask) | (((units as u32) << lsb) & mask);
    text[offset..offset + 4].copy_from_slice(&instr.to_le_bytes());
    Ok(())
}

pub(super) fn patch_x86_64_pc32(
    text: &mut [u8],
    offset: usize,
    target: i64,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    // ELF AMD64 ABI section 4.4.1: `R_X86_64_PC32` / `R_X86_64_PLT32`
    // resolve to (`S + A`) - `P` where `S` is the symbol value,
    // `A` the addend, and `P` the patch site. `apply_reloc`
    // passes the sum `S + A` in `target`; the subtraction lives
    // here so the contract matches [`patch_aarch64_pcrel`]'s.
    check_patch_bounds(text, offset, 4)?;
    let disp = target - offset as i64;
    if !(i32::MIN as i64..=i32::MAX as i64).contains(&disp) {
        return Err(site.truncated(disp));
    }
    text[offset..offset + 4].copy_from_slice(&(disp as i32).to_le_bytes());
    Ok(())
}

fn patch_aarch64_adr_pg(text: &mut [u8], offset: usize, target: i64) -> Result<(), C5Error> {
    crate::badc_codegen::aarch64::patch::patch_adrp(text, offset, offset as i64, target).map_err(
        |e| {
            link_err(
                Code::RELOCATION,
                MODULE,
                &e.describe(&format!("ADR_PREL_PG_HI21 at 0x{offset:x}")),
            )
        },
    )
}

fn patch_aarch64_add_lo12(text: &mut [u8], offset: usize, target: i64) -> Result<(), C5Error> {
    crate::badc_codegen::aarch64::patch::patch_lo12(text, offset, target).map_err(|e| {
        link_err(
            Code::RELOCATION,
            MODULE,
            &e.describe(&format!("ADD_ABS_LO12_NC at 0x{offset:x}")),
        )
    })
}

/// The `adrp` + low-12 pair materializes an address from the target
/// section's runtime vmaddr, which only the final-image writer knows,
/// so both halves park instead of patching in place. The low-12 half
/// is either an `add` immediate or one of the scaled load/store forms.
fn is_aarch64_text_pageref(machine: NativeMachine, rtype: u32) -> bool {
    matches!(machine, NativeMachine::Aarch64)
        && (matches!(
            rtype,
            R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
        ) || aarch64_ldst_lo12_scale(rtype).is_some())
}

/// A relocation whose value is an address rather than a distance
/// resolves only once the image's load address is fixed, which happens
/// in the writer. The merge pass parks these instead of patching, even
/// for a `.text` target whose merged offset it already knows.
fn needs_image_base(machine: NativeMachine, rtype: u32) -> bool {
    if rtype == R_PE_ADDR32NB {
        return true;
    }
    match machine {
        NativeMachine::Aarch64 => {
            is_aarch64_text_pageref(machine, rtype)
                || matches!(rtype, R_AARCH64_ABS64 | R_AARCH64_ABS32)
                // A MOVW group immediate holds a 16-bit group of the
                // target's runtime address.
                || aarch64_movw_field(rtype).is_some()
        }
        NativeMachine::X86_64 => x86_64_abs_field(rtype).is_some(),
    }
}

/// An x86-64 relocation whose value is a distance to or from the GOT
/// base. The writer places the GOT, so the merge parks every one.
pub(super) fn is_x86_64_got_distance(machine: NativeMachine, rtype: u32) -> bool {
    machine == NativeMachine::X86_64
        && matches!(
            rtype,
            R_X86_64_GOTPC32 | R_X86_64_GOTPC64 | R_X86_64_GOTOFF64 | R_X86_64_PLTOFF64
        )
}

/// Relocation forms the parked-reference path can materialize once
/// the final-image writer commits each section's runtime address.
/// Screening them here, where the referencing symbol is still in
/// hand, keeps the diagnostic specific; the writers' own fallbacks
/// then only fire when a badc invariant broke.
fn parked_reloc_supported(machine: NativeMachine, rtype: u32) -> bool {
    needs_image_base(machine, rtype)
        || is_x86_64_got_distance(machine, rtype)
        || pcrel_data_field(machine, rtype).is_some()
        || match machine {
            NativeMachine::Aarch64 => aarch64_pcrel_imm_field(rtype).is_some(),
            NativeMachine::X86_64 => matches!(rtype, R_X86_64_PC32 | R_X86_64_PLT32),
        }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn park_section_ref(
    pending: &mut Vec<PendingImportReloc>,
    patch_offset: usize,
    reloc: &NativeReloc,
    (target_offset, anchor): (i64, i64),
    target_section: NativeSymSection,
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    if !parked_reloc_supported(site.machine, reloc.rtype) {
        return Err(site.unsupported());
    }
    // The reference resolves once the final-image writer
    // knows the runtime vmaddr of the target's section. Park
    // it in the `pending_imports` queue with a sentinel
    // import index of `usize::MAX`; the writer picks it up
    // the same way it handles PLT imports. `target_section`
    // tells the writer whether to apply `text_vaddr`,
    // `data_vaddr`, or `data_vaddr + data_size` as the base.
    pending.push(PendingImportReloc {
        text_offset: patch_offset as u64,
        import_index: usize::MAX,
        rtype: reloc.rtype,
        addend: target_offset,
        anchor,
        target_section,
        slot_load: false,
        // Every writer materializes the page pair and its low-12
        // halves, so a failure there means a badc invariant broke and
        // the writer's own diagnostic says so. The rest a writer may
        // still decline, and `import_index` names no symbol for a
        // section reference, so those keep the name. They are the rare
        // forms, so the common parked reference costs no allocation.
        sym_name: (!is_aarch64_text_pageref(site.machine, reloc.rtype)).then(|| site.symbol.into()),
    });
    Ok(())
}

pub(super) fn park_data_ref(
    pending: &mut Vec<PendingImportReloc>,
    patch_offset: usize,
    reloc: &NativeReloc,
    target: (i64, i64),
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    park_section_ref(
        pending,
        patch_offset,
        reloc,
        target,
        NativeSymSection::Data,
        site,
    )
}

/// Apply or park a `.rela.text` entry that [`super::merged_target`] resolved.
/// A `.text` target can be patched in place because the text segment's
/// vmaddr is anchored before the merge runs (except the aarch64 page
/// form, whose two halves the writer patches together); a data target
/// depends on the final-image writer's `.text`-to-`.data` gap, so it
/// is parked with the offset in the reloc's addend.
#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_merged_target(
    text: &mut [u8],
    thunks: &mut super::super::thunks::ThunkIslands,
    pending: &mut Vec<PendingImportReloc>,
    applied: &mut Vec<AppliedTextReloc>,
    patch_offset: usize,
    reloc: &NativeReloc,
    (target, anchor): (MergedTarget, i64),
    site: &RelocSite<'_>,
) -> Result<(), C5Error> {
    match target {
        MergedTarget::Text(off) => {
            if needs_image_base(site.machine, reloc.rtype)
                || is_x86_64_got_distance(site.machine, reloc.rtype)
            {
                park_section_ref(
                    pending,
                    patch_offset,
                    reloc,
                    (off, anchor),
                    NativeSymSection::Text,
                    site,
                )?;
            } else {
                let off = match site.machine == NativeMachine::Aarch64
                    && is_branch_reloc(site.machine, reloc.rtype)
                {
                    true => (thunks.route(text, patch_offset as i64, off)).unwrap_or(off),
                    false => off,
                };
                apply_reloc(text, patch_offset, off, site)?;
                applied.push(AppliedTextReloc {
                    text_offset: patch_offset as u64,
                    rtype: reloc.rtype,
                    target_text_offset: off,
                });
            }
        }
        MergedTarget::Data(off) => {
            park_data_ref(pending, patch_offset, reloc, (off, anchor), site)?;
        }
    }
    Ok(())
}
