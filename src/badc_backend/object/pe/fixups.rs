//! Patch address loads, import lookups and direct calls.

use super::{AddrPart, C5Error, Machine, aarch64, format, x86_64};

/// Patch an IAT-lookup sequence: `call qword [rip+disp32]` on x86_64, or
/// `adrp x16, _; ldr x16, [x16, #_]` on aarch64.
pub(super) fn patch_iat_lookup(
    machine: Machine,
    text: &mut [u8],
    instr_offset_in_text: u32,
    text_section_rva: u32,
    target_rva: i64,
    part: AddrPart,
) -> Result<(), C5Error> {
    let instr_rva = text_section_rva + instr_offset_in_text;
    match machine {
        Machine::X86_64 => {
            crate::badc_codegen::require_whole_addr(part, "PE: IAT lookup")?;
            let after_rva = instr_rva + 6;
            patch_x86_64_disp32(
                text,
                (instr_offset_in_text + 2) as usize,
                after_rva,
                target_rva,
            )
        }
        Machine::Aarch64 => {
            patch_aarch64_adrp_ldr(text, instr_offset_in_text, instr_rva, target_rva, part)
        }
    }
}

/// Patch a data-import reference so it loads the value of the IAT slot
/// rather than taking the address of a call thunk.
pub(super) fn patch_iat_data_load(
    machine: Machine,
    text: &mut [u8],
    instr_offset_in_text: u32,
    text_section_rva: u32,
    target_rva: i64,
) -> Result<(), C5Error> {
    match machine {
        Machine::X86_64 => {
            let opcode_off = (instr_offset_in_text + 1) as usize;
            if text[opcode_off] != 0x8D && text[opcode_off] != 0x8B {
                return Err(C5Error::internal(format!(
                    "PE: data-import load expected lea 0x8D or mov 0x8B at \
                         text+{opcode_off:#x}, found {:#04x}",
                    text[opcode_off],
                )));
            }
            text[opcode_off] = 0x8B;
            let instr_rva = text_section_rva + instr_offset_in_text;
            let after_rva = instr_rva + (x86_64::LEA_RIP32_LEN as u32);
            patch_x86_64_disp32(
                text,
                (instr_offset_in_text + 3) as usize,
                after_rva,
                target_rva,
            )
        }
        Machine::Aarch64 => Err(C5Error::internal(
            "PE: patch_iat_data_load is x86_64-only; aarch64 uses patch_iat_lookup",
        )),
    }
}

/// Patch an absolute-address materialization: `lea rd, [rip+disp32]` on
/// x86_64 or `adrp xd, _; add xd, xd, #_` on aarch64.
pub(super) fn patch_addr_load(
    machine: Machine,
    text: &mut [u8],
    instr_offset_in_text: u32,
    text_section_rva: u32,
    target_rva: i64,
    part: AddrPart,
) -> Result<(), C5Error> {
    let instr_rva = text_section_rva + instr_offset_in_text;
    match machine {
        Machine::X86_64 => {
            let field = crate::badc_codegen::x86_disp32_field(
                u64::from(instr_offset_in_text),
                part,
                "PE: address load",
            )? as u32;
            patch_x86_64_disp32(
                text,
                field as usize,
                text_section_rva + field + 4,
                target_rva,
            )
        }
        Machine::Aarch64 => {
            patch_aarch64_adrp_add(text, instr_offset_in_text, instr_rva, target_rva, part)
        }
    }
}

/// Patch a direct call to a target within the same `.text`: `call rel32` on
/// x86_64 (5 bytes) or `bl rel26` on aarch64 (4 bytes).
pub(super) fn patch_direct_call(
    machine: Machine,
    text: &mut [u8],
    call_offset_in_text: u32,
    target_offset_in_text: u32,
) -> Result<(), C5Error> {
    match machine {
        Machine::X86_64 => {
            let after = call_offset_in_text + 5;
            let delta = target_offset_in_text as i64 - after as i64;
            if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
                return Err(super::super::image::out_of_reach("PE", "rel32", delta));
            }
            let disp32 = delta as i32;
            let off = (call_offset_in_text + 1) as usize;
            text[off..off + 4].copy_from_slice(&disp32.to_le_bytes());
            Ok(())
        }
        Machine::Aarch64 => {
            let delta_bytes = target_offset_in_text as i64 - call_offset_in_text as i64;
            if delta_bytes & 3 != 0 {
                return Err(C5Error::internal(format!(
                    "PE: aarch64 bl delta {delta_bytes} not 4-byte aligned"
                )));
            }
            let delta_insns = delta_bytes / 4;
            if !(-(1i64 << 25)..(1i64 << 25)).contains(&delta_insns) {
                return Err(C5Error::internal(format!(
                    "PE: aarch64 bl delta {delta_insns} insns out of 26-bit range"
                )));
            }
            let word = aarch64::enc_bl(delta_insns as i32);
            let off = call_offset_in_text as usize;
            text[off..off + 4].copy_from_slice(&word.word.to_le_bytes());
            Ok(())
        }
    }
}

/// Write a 32-bit signed displacement at `disp32_off` so that `target_rva =
/// after_rva + disp32`.
pub(super) fn patch_x86_64_disp32(
    text: &mut [u8],
    disp32_off: usize,
    after_rva: u32,
    target_rva: i64,
) -> Result<(), C5Error> {
    let delta = target_rva - after_rva as i64;
    if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
        return Err(super::super::image::out_of_reach("PE", "disp32", delta));
    }
    let disp32 = delta as i32;
    text[disp32_off..disp32_off + 4].copy_from_slice(&disp32.to_le_bytes());
    Ok(())
}

/// Patch an aarch64 reference to load the 64-bit value at `target_rva` into
/// `xd`.
pub(super) fn patch_aarch64_adrp_ldr(
    text: &mut [u8],
    instr_offset_in_text: u32,
    instr_rva: u32,
    target_rva: i64,
    part: AddrPart,
) -> Result<(), C5Error> {
    aarch64::patch::patch_slot(
        text,
        instr_offset_in_text as usize,
        instr_rva as i64,
        target_rva,
        aarch64::patch::SlotWidth::W64,
        part,
    )
    .map_err(|e| C5Error::internal(e.describe("PE: aarch64")))
}

/// Patch an aarch64 `adrp xd, _` / `add xd, xd, #_` reference to point at
/// `target_rva`.
fn patch_aarch64_adrp_add(
    text: &mut [u8],
    instr_offset_in_text: u32,
    instr_rva: u32,
    target_rva: i64,
    part: AddrPart,
) -> Result<(), C5Error> {
    aarch64::patch::patch_addr(
        text,
        instr_offset_in_text as usize,
        instr_rva as i64,
        target_rva,
        part,
    )
    .map_err(|e| C5Error::internal(e.describe("PE: aarch64")))
}
