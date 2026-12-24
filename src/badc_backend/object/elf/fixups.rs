//! Instruction and address fixups after segment placement.

use super::{
    AddrPart, C5Error, Code, CodePlacement, ElfImageWriter, Machine, aarch64, format, x86_64,
};

impl<'a> ElfImageWriter<'a> {
    /// The code blob holds `build.text` at `stub_len`, so every fixup's
    /// `instr_offset` shifts by it.
    pub(super) fn patch_fixups(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let machine = self.machine;
        let stub_len = self.stub_len;
        let code = CodePlacement {
            file_off: self.seg.code_off,
            vmaddr: self.va(self.seg.code_off),
        };
        let got_vmaddr = self.va(self.seg.got_off);
        let jt_vmaddr = self.va(self.seg.rodata_off) + self.seg.jt_off;
        let text_vmaddr = self.text_vmaddr();
        if let Some(exit_off) = self.seg.exit_call_offset {
            let exit_idx = build
                .imports
                .imports
                .iter()
                .position(|i| i.local_name == "exit")
                .ok_or_else(|| {
                    Self::internal(String::from(
                        "ELF image: the `_start` stub took the libc-exit tail but `exit` is \
                         not in the import set",
                    ))
                })?;
            patch_got_call(
                machine,
                &mut self.out,
                code,
                exit_off as u64,
                got_vmaddr + (exit_idx as u64) * 8,
                AddrPart::Whole,
                "_start exit fixup",
            )?;
        }
        for fx in &build.got_fixups {
            let instr_off = stub_len + fx.instr_offset as u64;
            let slot_vmaddr = got_vmaddr + (self.got_slot(fx) as u64) * 8;
            if fx.is_data_load && machine == Machine::X86_64 {
                crate::badc_codegen::require_whole_addr(fx.part, "GOT data-load fixup")?;
                patch_got_data_load(
                    &mut self.out,
                    code,
                    instr_off,
                    slot_vmaddr,
                    "GOT data-load fixup",
                )?;
            } else {
                patch_got_call(
                    machine,
                    &mut self.out,
                    code,
                    instr_off,
                    slot_vmaddr,
                    fx.part,
                    "GOT fixup",
                )?;
            }
        }
        for fx in &build.tls_got_fields {
            let site = stub_len + fx.site_text_offset;
            let entry_vmaddr = got_vmaddr + self.tls_got_word(fx.entry) as u64 * 8;
            let at = code.file_at(site);
            let pc = code.vmaddr_at(site) as i64;
            let patched = match fx.form {
                crate::badc_codegen::TlsGotForm::Pc32 => {
                    let value = entry_vmaddr as i64 + fx.addend - pc;
                    match (i32::try_from(value), self.out.get_mut(at..at + 4)) {
                        (Ok(disp), Some(field)) => {
                            field.copy_from_slice(&disp.to_le_bytes());
                            Ok(())
                        }
                        _ => Err(format!("cannot take {value}")),
                    }
                }
                crate::badc_codegen::TlsGotForm::A64Page => {
                    crate::badc_codegen::aarch64::patch::patch_adrp(
                        &mut self.out,
                        at,
                        pc,
                        entry_vmaddr as i64,
                    )
                    .map_err(|e| e.describe("thread-local GOT page"))
                }
                crate::badc_codegen::TlsGotForm::A64Lo12 => {
                    crate::badc_codegen::aarch64::patch::patch_lo12(
                        &mut self.out,
                        at,
                        entry_vmaddr as i64,
                    )
                    .map_err(|e| e.describe("thread-local GOT offset"))
                }
            };
            if let Err(why) = patched {
                return Err(Self::internal(format!(
                    "ELF: thread-local GOT field at file+{at:#x}: {why}"
                )));
            }
        }
        for fx in &build.got_pcrel_fixups {
            let site = stub_len + fx.site_text_offset;
            let slot_vmaddr = got_vmaddr + (fx.import_index as u64) * 8;
            let value = slot_vmaddr as i64 + fx.addend - code.vmaddr_at(site) as i64;
            let at = code.file_at(site);
            let (Ok(disp), Some(field)) = (i32::try_from(value), self.out.get_mut(at..at + 4))
            else {
                return Err(Self::internal(format!(
                    "ELF: GOT slot field at file+{at:#x} cannot take {value}"
                )));
            };
            field.copy_from_slice(&disp.to_le_bytes());
        }
        for fx in &build.data_fixups {
            let target = self
                .data_off_to_vaddr(fx.data_offset)
                .wrapping_add_signed(fx.addend);
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.instr_offset as u64,
                target,
                fx.part,
                "data fixup",
            )?;
        }
        for fx in &build.base_fixups {
            let base = match fx.base {
                crate::badc_codegen::ImageAddr::ImportSlot(i) => got_vmaddr + (i as u64) * 8,
                crate::badc_codegen::ImageAddr::GotBase => got_vmaddr,
                _ => {
                    return Err(C5Error::hard(
                        Code::OBJECT_FORMAT,
                        "`__ImageBase` names a PE construct; an ELF image has none",
                    ));
                }
            };
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.instr_offset as u64,
                base.wrapping_add(fx.offset as u64),
                fx.part,
                "GOT base fixup",
            )?;
        }
        for fx in &build.func_fixups {
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.instr_offset as u64,
                (text_vmaddr + fx.target_native_offset as u64).wrapping_add_signed(fx.addend),
                fx.part,
                "func fixup",
            )?;
        }
        for f in &build.image_rel_fields {
            use crate::badc_codegen::ImageAddr;
            if f.to == ImageAddr::ImageBase || f.from == ImageAddr::ImageBase {
                return Err(C5Error::hard(
                    Code::OBJECT_FORMAT,
                    "`__ImageBase` names a PE construct; an ELF image has none",
                ));
            }
            let site = stub_len + f.site_text_offset;
            let addr = |a: ImageAddr| match a {
                ImageAddr::Site => code.vmaddr_at(site),
                ImageAddr::GotBase => got_vmaddr,
                ImageAddr::ImageBase => 0,
                ImageAddr::Text(off) => text_vmaddr + off,
                ImageAddr::Data(off) => self.data_off_to_vaddr(off),
                ImageAddr::ImportSlot(i) => got_vmaddr + (i as u64) * 8,
                ImageAddr::Absolute(v) => v,
            };
            let value = (addr(f.to) as i64)
                .wrapping_add(f.addend)
                .wrapping_sub(addr(f.from) as i64);
            let at = code.file_at(site);
            let bytes = value.to_le_bytes();
            let width = f.width as usize;
            let fits = width == 8 || i32::try_from(value).is_ok();
            let Some(field) = self.out.get_mut(at..at + width).filter(|_| fits) else {
                return Err(Self::internal(format!(
                    "ELF: GOT-relative field at file+{at:#x} cannot take {value:#x}"
                )));
            };
            field.copy_from_slice(&bytes[..width]);
        }
        for r in &build.text_pcrel_relocs {
            let site_vmaddr = text_vmaddr + r.site_text_offset;
            let target = self
                .data_off_to_vaddr(r.target_anchor)
                .wrapping_add(r.target_data_offset.wrapping_sub(r.target_anchor));
            let value = target as i64 - site_vmaddr as i64;
            let file_off = code.file_at(stub_len + r.site_text_offset);
            let width = r.width as usize;
            if file_off + width > self.out.len() {
                return Err(Self::internal(format!(
                    "ELF: text pcrel field {file_off:#x} past end of image ({})",
                    self.out.len()
                )));
            }
            if width == 8 {
                self.out[file_off..file_off + 8].copy_from_slice(&value.to_le_bytes());
                continue;
            }
            let Ok(v) = i32::try_from(value) else {
                return Err(super::super::image::out_of_reach(
                    "ELF",
                    &format!("text pcrel field {file_off:#x}"),
                    value,
                ));
            };
            self.out[file_off..file_off + 4].copy_from_slice(&v.to_le_bytes());
        }
        if self.emit_dyn && !build.text_abs_relocs.is_empty() {
            return Err(Self::internal(String::from(
                "ELF: an absolute text field cannot be written into a position-independent image",
            )));
        }
        for r in &build.text_abs_relocs {
            let value = if r.target_in_text {
                text_vmaddr + r.target_offset
            } else {
                self.data_off_to_vaddr(r.target_anchor)
                    .wrapping_add(r.target_offset.wrapping_sub(r.target_anchor))
            } as i64;
            let site = (code.file_off + stub_len + r.site_text_offset) as usize;
            let truncated = |field: &str| {
                C5Error::hard(
                    Code::RELOCATION,
                    format!(
                        "relocation truncated to fit: .text+{:#x} needs the absolute address \
                         {value:#x}, which {field} does not hold",
                        r.site_text_offset
                    ),
                )
            };
            if machine == Machine::Aarch64
                && let Some((group, signed, check)) =
                    super::super::elf_reloc_types::aarch64_movw_field(r.rtype)
            {
                use crate::badc_codegen::aarch64::patch;
                if let Some(bits) = check
                    && !patch::movw_fits(value, bits, signed)
                {
                    return Err(truncated("the MOVW group"));
                }
                let word = u32::from_le_bytes(self.out[site..site + 4].try_into().unwrap());
                let word = patch::movw_word(word, group, signed, value);
                self.out[site..site + 4].copy_from_slice(&word.to_le_bytes());
                continue;
            }
            let field = match machine {
                Machine::Aarch64 => super::super::elf_reloc_types::aarch64_abs_field(r.rtype),
                Machine::X86_64 => super::super::elf_reloc_types::x86_64_abs_field(r.rtype),
            };
            let Some((width, check)) = field else {
                return Err(Self::internal(format!(
                    "ELF: text absolute field {:#x} carries relocation type {} with no field width",
                    r.site_text_offset, r.rtype
                )));
            };
            if !check.admits(value, width) {
                return Err(truncated(&format!("a {width}-byte field")));
            }
            let width = width as usize;
            self.out[site..site + width].copy_from_slice(&value.to_le_bytes()[..width]);
        }
        for fx in &build.rodata.addr_fixups {
            patch_addr_load(
                machine,
                &mut self.out,
                code,
                stub_len + fx.code_offset as u64,
                jt_vmaddr + fx.rodata_offset,
                fx.part,
                "table fixup",
            )?;
        }
        Ok(())
    }
}

/// Patch an `adrp Xd, page; ldr Xd, [Xd, #imm12]` pair so it loads the
/// value at `target_vmaddr` -- here the address of a libc symbol that the
/// loader has written into .got.
pub(super) fn patch_adrp_ldr(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    aarch64::patch::patch_slot(
        out,
        code.file_at(instr_offset_in_code),
        code.vmaddr_at(instr_offset_in_code) as i64,
        target_vmaddr as i64,
        aarch64::patch::SlotWidth::W64,
        part,
    )
    .map_err(|e| C5Error::internal(e.describe(&format!("ELF: {label}"))))
}

/// Per-machine dispatch for "load an absolute address into the
/// accumulator". aarch64 uses an `adrp + add` pair; x86_64 uses a single
/// `lea r13, [rip + disp32]`.
fn patch_addr_load(
    machine: Machine,
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    match machine {
        Machine::Aarch64 => {
            patch_adrp_add(out, code, instr_offset_in_code, target_vmaddr, part, label)
        }
        Machine::X86_64 => {
            let field = crate::badc_codegen::x86_disp32_field(instr_offset_in_code, part, label)?;
            patch_rip_disp32(out, code, field, target_vmaddr, label)
        }
    }
}

/// Per-machine dispatch for "call a libc function whose address lives in
/// the GOT". aarch64 emits adrp+ldr+blr -- patch the adrp+ldr immediates.
/// x86_64 emits `call qword [rip + disp32]` -- patch the disp32.
fn patch_got_call(
    machine: Machine,
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    match machine {
        Machine::Aarch64 => {
            patch_adrp_ldr(out, code, instr_offset_in_code, target_vmaddr, part, label)
        }
        Machine::X86_64 => {
            crate::badc_codegen::require_whole_addr(part, label)?;
            patch_call_qword_rip32(out, code, instr_offset_in_code, target_vmaddr, label)
        }
    }
}

/// Patch the disp32 field of `call qword [rip + disp32]` so the loaded
/// pointer is at `target_vmaddr`.
fn patch_call_qword_rip32(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    label: &str,
) -> Result<(), C5Error> {
    let call_len = x86_64::CALL_QWORD_RIP32_LEN as u64;
    let instr_vmaddr = code.vmaddr_at(instr_offset_in_code);
    let after = instr_vmaddr + call_len;
    let delta = target_vmaddr as i64 - after as i64;
    if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
        return Err(super::super::image::out_of_reach("ELF", label, delta));
    }
    let disp32 = delta as i32;
    let disp_file_off = code.file_at(instr_offset_in_code + call_len - 4);
    out[disp_file_off..disp_file_off + 4].copy_from_slice(&disp32.to_le_bytes());
    Ok(())
}

/// Patch the rip-relative displacement at `field` so its operand names
/// `target_vmaddr`.
pub(super) fn patch_rip_disp32(
    out: &mut [u8],
    code: CodePlacement,
    field: u64,
    target_vmaddr: u64,
    label: &str,
) -> Result<(), C5Error> {
    let after = code.vmaddr_at(field) + 4;
    let delta = target_vmaddr as i64 - after as i64;
    if !(i32::MIN as i64..=i32::MAX as i64).contains(&delta) {
        return Err(super::super::image::out_of_reach("ELF", label, delta));
    }
    let disp32 = delta as i32;
    let disp_file_off = code.file_at(field);
    out[disp_file_off..disp_file_off + 4].copy_from_slice(&disp32.to_le_bytes());
    Ok(())
}

/// Patch a data-import GOT reference so it loads the import's address from
/// its GOT slot at `slot_vmaddr`.
pub(super) fn patch_got_data_load(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    slot_vmaddr: u64,
    label: &str,
) -> Result<(), C5Error> {
    let opcode_off = code.file_at(instr_offset_in_code + 1);
    if out[opcode_off] != 0x8D && out[opcode_off] != 0x8B {
        return Err(C5Error::internal(format!(
            "ELF: {label} expected lea 0x8D or mov 0x8B at file+{opcode_off:#x}, found {:#04x}",
            out[opcode_off],
        )));
    }
    out[opcode_off] = 0x8B;
    patch_rip_disp32(out, code, instr_offset_in_code + 3, slot_vmaddr, label)
}

/// Patch the fields `part` names so the reference computes `target_vmaddr`.
pub(super) fn patch_adrp_add(
    out: &mut [u8],
    code: CodePlacement,
    instr_offset_in_code: u64,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    aarch64::patch::patch_addr(
        out,
        code.file_at(instr_offset_in_code),
        code.vmaddr_at(instr_offset_in_code) as i64,
        target_vmaddr as i64,
        part,
    )
    .map_err(|e| C5Error::internal(e.describe(&format!("ELF: {label}"))))
}
