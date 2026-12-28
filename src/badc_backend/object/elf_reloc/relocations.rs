//! Generate text, data, TLS and debug relocation records.

use super::TablePlacement;
use super::{
    AbsAddrTarget, AddrPart, BTreeSet, C5Error, DataHome, DwarfRelocTarget, DwarfSectionSyms,
    ELF64_RELA_SIZE, Elf64Rela, ExternAddrForm, Machine, R_386_8, R_386_16, R_386_32, R_386_GOT32,
    R_386_GOT32X, R_386_GOTOFF, R_386_PC8, R_386_PC16, R_386_PC32, R_386_PLT32, R_AARCH64_ABS32,
    R_AARCH64_ABS64, R_AARCH64_CALL26, R_AARCH64_JUMP26, R_AARCH64_PREL32, R_AARCH64_PREL64,
    R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSDESC_CALL,
    R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21,
    R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, R_AARCH64_TLSLD_ADD_DTPREL_HI12,
    R_AARCH64_TLSLD_ADD_DTPREL_LO12_NC, R_AARCH64_TLSLE_ADD_TPREL_HI12,
    R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, R_X86_64_8, R_X86_64_16, R_X86_64_32, R_X86_64_32S,
    R_X86_64_64, R_X86_64_DTPOFF32, R_X86_64_DTPOFF64, R_X86_64_GOT32, R_X86_64_GOT64,
    R_X86_64_GOTOFF64, R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTPCREL, R_X86_64_GOTPCREL64,
    R_X86_64_GOTPCRELX, R_X86_64_GOTTPOFF, R_X86_64_PC8, R_X86_64_PC16, R_X86_64_PC32,
    R_X86_64_PC64, R_X86_64_PLT32, R_X86_64_REX_GOTPCRELX, R_X86_64_TLSDESC_CALL, R_X86_64_TLSGD,
    R_X86_64_TLSLD, R_X86_64_TPOFF32, R_X86_64_TPOFF64, RelocAbi, RelocWriter, SHIDX_TEXT, String,
    TLS_MODULE_BASE, Vec, a64_in_page_access, a64_insn_reloc_type, asm_section_err,
    build_init_array_sections, build_mcount_loc_section, build_patchable_entry_sections,
    carve_partition_relas, dwarf_reloc, dwarf_reloc_to_elf_rela, emit_abs32_ref_reloc,
    emit_addr_fixup_relocs, emit_got_ref_relocs, emit_import_slot_relocs, emit_page_load_relocs,
    format, write_struct,
};

impl<'a> RelocWriter<'a> {
    fn rtype_abs64(&self) -> u32 {
        match self.machine {
            Machine::X86_64 => R_X86_64_64,
            Machine::Aarch64 => R_AARCH64_ABS64,
        }
    }

    pub(super) fn push_rela(
        table: &mut Vec<u8>,
        r_offset: u64,
        sym: u64,
        rtype: u32,
        r_addend: i64,
    ) {
        write_struct(
            table,
            &Elf64Rela {
                r_offset,
                r_info: (sym << 32) | rtype as u64,
                r_addend,
            },
        );
    }

    /// The symbol a cross-TU function name resolves against: a callee
    /// defined in this unit (a cross-named-section call) or an alias takes
    /// its defined symbol, an assembler label its own, and every other name
    /// the UNDEF entry.
    fn extern_fn_ref(&self, name: &str) -> (u64, i64) {
        match self.syms.func_symidx_by_name.get(name) {
            Some(&i) => (i as u64, 0),
            None => match self.asm_label_ref(name) {
                Some(pair) => pair,
                None => {
                    let pos = self
                        .names
                        .user_extern_names
                        .iter()
                        .position(|n| *n == name)
                        .expect("user_extern_names contains every extern callee");
                    (self.syms.user_extern_sym_idx[pos] as u64, 0)
                }
            },
        }
    }

    /// The UNDEF entry of a cross-TU data name.
    fn user_extern_data_sym(&self, name: &str) -> (u64, i64) {
        let pos = self
            .names
            .user_extern_data_names
            .iter()
            .position(|n| *n == name)
            .expect("user_extern_data_names contains every extern data name");
        (self.syms.user_extern_data_sym_idx[pos] as u64, 0)
    }

    /// `.rela.text` call sites.
    pub(super) fn emit_call_relocs(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let machine = self.machine;
        let mut table: Vec<u8> = Vec::with_capacity(
            (build.reloc_call_sites.len()
                + build.user_extern_call_sites.len()
                + build.data_fixups.len() * 2
                + build.func_fixups.len() * 2)
                * ELF64_RELA_SIZE,
        );
        for site in &build.user_extern_call_sites {
            let (sym_idx, base) = self.extern_fn_ref(site.symbol_name.as_str());
            let (rtype, r_offset, r_addend) = match machine {
                Machine::X86_64 => (R_X86_64_PLT32, site.instr_offset as u64 + 1, base - 4),
                Machine::Aarch64 if site.is_tail => {
                    (R_AARCH64_JUMP26, site.instr_offset as u64, base)
                }
                Machine::Aarch64 => (R_AARCH64_CALL26, site.instr_offset as u64, base),
            };
            Self::push_rela(&mut table, r_offset, sym_idx, rtype, r_addend);
        }
        for site in &build.reloc_call_sites {
            let sym_idx = match self.syms.import_sym_indices.get(site.import_index) {
                Some(&i) => i as u64,
                None => {
                    return Err(Self::internal(format!(
                        "elf_reloc: reloc_call_sites[..].import_index {} out of range",
                        site.import_index,
                    )));
                }
            };
            if site.is_addr {
                if self.kernel_abs {
                    emit_abs32_ref_reloc(&mut table, site.instr_offset as u64, sym_idx, 0);
                } else {
                    emit_got_ref_relocs(machine, &mut table, site.instr_offset as u64, sym_idx);
                }
                continue;
            }
            let (rtype, r_offset, r_addend) = match machine {
                Machine::X86_64 => (R_X86_64_PLT32, site.instr_offset as u64 + 1, -4i64),
                Machine::Aarch64 if site.is_tail => (R_AARCH64_JUMP26, site.instr_offset as u64, 0),
                Machine::Aarch64 => (R_AARCH64_CALL26, site.instr_offset as u64, 0),
            };
            Self::push_rela(&mut table, r_offset, sym_idx, rtype, r_addend);
        }
        for site in &build.far_branch_sites {
            let rtype = match site.is_tail {
                true => R_AARCH64_JUMP26,
                false => R_AARCH64_CALL26,
            };
            let (at, sym) = (site.instr_offset as u64, self.syms.text_sym_idx);
            Self::push_rela(&mut table, at, sym, rtype, site.target as i64);
        }
        if self.elf_tls_interop {
            let tls_init_len = self.tls_init_len();
            let extern_sym = |name: &str| {
                if let Some(&i) = self.syms.defined_tls_symidx.get(name) {
                    return i;
                }
                let pos = (self.names.extern_tls_names.iter())
                    .position(|n| *n == name)
                    .expect("extern_tls_names contains every fixup's symbol name");
                self.syms.extern_tls_sym_idx[pos] as u64
            };
            let section_sym = |off: u64| {
                let off = off as i64;
                if off >= tls_init_len {
                    (self.syms.tbss_sec_sym, off - tls_init_len)
                } else {
                    (self.syms.tdata_sec_sym, off)
                }
            };
            for f in &build.elf_tpoff_fixups {
                let at = f.imm_offset as u64;
                // A descriptor sequence is relocated against its variable or
                // the module base, then, for the module base, the variable's
                // offset in the block against its section.
                let (desc_sym, block_offset) = match &f.target {
                    super::super::ElfTpoffTarget::Descriptor(name) => {
                        (Some(extern_sym(name)), None)
                    }
                    super::super::ElfTpoffTarget::ModuleDescriptor(off) => {
                        (Some(extern_sym(TLS_MODULE_BASE)), Some(section_sym(*off)))
                    }
                    _ => (None, None),
                };
                if let Some(sym_idx) = desc_sym {
                    let call: &[(u64, u32, i64)] = match machine {
                        Machine::X86_64 => &[
                            (at + 3, R_X86_64_GOTPC32_TLSDESC, -4),
                            (at + 7, R_X86_64_TLSDESC_CALL, 0),
                        ],
                        Machine::Aarch64 => &[
                            (at, R_AARCH64_TLSDESC_ADR_PAGE21, 0),
                            (at + 4, R_AARCH64_TLSDESC_LD64_LO12, 0),
                            (at + 8, R_AARCH64_TLSDESC_ADD_LO12, 0),
                            (at + 12, R_AARCH64_TLSDESC_CALL, 0),
                        ],
                    };
                    let dtp: &[(u64, u32)] = match machine {
                        Machine::X86_64 => &[(at + 21, R_X86_64_DTPOFF32)],
                        Machine::Aarch64 => &[
                            (at + 24, R_AARCH64_TLSLD_ADD_DTPREL_HI12),
                            (at + 28, R_AARCH64_TLSLD_ADD_DTPREL_LO12_NC),
                        ],
                    };
                    for &(r_offset, rtype, addend) in call {
                        Self::push_rela(&mut table, r_offset, sym_idx, rtype, addend);
                    }
                    if let Some((sec, addend)) = block_offset {
                        for &(r_offset, rtype) in dtp {
                            Self::push_rela(&mut table, r_offset, sec, rtype, addend);
                        }
                    }
                    continue;
                }
                let (sym_idx, r_addend, initial_exec) = match &f.target {
                    super::super::ElfTpoffTarget::Extern(name) => (extern_sym(name), 0i64, false),
                    super::super::ElfTpoffTarget::InitialExec(name) => {
                        (extern_sym(name), 0i64, true)
                    }
                    super::super::ElfTpoffTarget::Local(off) => {
                        let (sec, off) = section_sym(*off);
                        (sec, off, false)
                    }
                    _ => unreachable!("descriptor sites are relocated above"),
                };
                let relocs: &[(u64, u32, i64)] = match (machine, initial_exec) {
                    (Machine::X86_64, false) => &[(at, R_X86_64_TPOFF32, r_addend)],
                    (Machine::X86_64, true) => &[(at, R_X86_64_GOTTPOFF, -4)],
                    (Machine::Aarch64, false) => &[
                        (at, R_AARCH64_TLSLE_ADD_TPREL_HI12, r_addend),
                        (at + 4, R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, r_addend),
                    ],
                    (Machine::Aarch64, true) => &[
                        (at, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, 0),
                        (at + 4, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, 0),
                    ],
                };
                for &(r_offset, rtype, addend) in relocs {
                    Self::push_rela(&mut table, r_offset, sym_idx, rtype, addend);
                }
            }
        }
        self.relocs.text = table;
        Ok(())
    }

    /// Data-segment references (the codegen's `adrp + add` pair or `lea
    /// rip-rel disp32`) against the section symbol their home resolves to;
    /// switch-table base materializations against the table entry's section
    /// symbol; and the table's entry slots, one relocation per slot against
    /// `.text` (or a carved function's own section).
    pub(super) fn emit_data_ref_relocs(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let machine = self.machine;
        let mut table = core::mem::take(&mut self.relocs.text);
        for fx in &build.data_fixups {
            let (sym, addend) = self.data_section_ref(fx.data_offset as i64);
            // An in-page half alone is a load or store whose size scales it.
            if matches!(machine, Machine::Aarch64) && fx.part == AddrPart::InPage {
                let size = (build.text.get(fx.instr_offset..fx.instr_offset + 4))
                    .and_then(|w| w.try_into().ok())
                    .and_then(|w| {
                        crate::badc_codegen::aarch64::patch::lo12_access_size(u32::from_le_bytes(w))
                    })
                    .ok_or_else(|| {
                        C5Error::internal(format!(
                            "elf_reloc: in-page fixup at text+{:#x} is not a load or store",
                            fx.instr_offset
                        ))
                    })?;
                let rtype =
                    a64_insn_reloc_type(crate::badc_codegen::asm::AsmRelocKind::A64LdstLo12(size))
                        .expect("a load or store size names its relocation");
                let rela = Elf64Rela {
                    r_offset: fx.instr_offset as u64,
                    r_info: (sym << 32) | rtype as u64,
                    r_addend: addend + fx.addend,
                };
                write_struct(&mut table, &rela);
                continue;
            }
            if self.abs_lea(fx.instr_offset, fx.part) {
                emit_abs32_ref_reloc(&mut table, fx.instr_offset as u64, sym, addend + fx.addend);
                continue;
            }
            emit_addr_fixup_relocs(
                machine,
                &mut table,
                fx.instr_offset as u64,
                sym,
                addend + fx.addend,
                fx.part,
            )?;
        }
        for fx in &build.rodata.addr_fixups {
            let (sym, addend) = self.rodata_ref(fx.rodata_offset)?;
            if self.abs_lea(fx.code_offset, fx.part) {
                emit_abs32_ref_reloc(&mut table, fx.code_offset as u64, sym, addend);
                continue;
            }
            // A literal load's in-page offset scales by its access size.
            if matches!(machine, Machine::Aarch64)
                && let Some(size) = a64_in_page_access(&build.text, fx.code_offset)
            {
                emit_page_load_relocs(&mut table, fx.code_offset as u64, sym, addend, size);
                continue;
            }
            emit_addr_fixup_relocs(
                machine,
                &mut table,
                fx.code_offset as u64,
                sym,
                addend,
                fx.part,
            )?;
        }
        self.relocs.text = table;
        if !self.layout.jt_placements.is_empty() {
            let (rtype_pcrel32, rtype_jt_abs64) = match machine {
                Machine::X86_64 => (R_X86_64_PC32, R_X86_64_64),
                Machine::Aarch64 => (R_AARCH64_PREL32, R_AARCH64_ABS64),
            };
            let rel32: Vec<(u64, i64, i64)> = build
                .rodata
                .rel32
                .iter()
                .map(|r| {
                    let (sym, target) = self.text_ref(r.text_offset);
                    let skew = r.slot_offset as i64 - r.base_offset as i64;
                    (sym, r.slot_offset as i64, target + skew)
                })
                .collect();
            let abs64: Vec<(u64, i64, i64)> = build
                .rodata
                .abs64
                .iter()
                .map(|r| {
                    let (sym, target) = self.text_ref(r.text_offset);
                    (sym, r.slot_offset as i64, target)
                })
                .collect();
            let layout = &mut self.layout;
            for (rtype, rows) in [(rtype_pcrel32, rel32), (rtype_jt_abs64, abs64)] {
                for (sym, slot, addend) in rows {
                    let placed = TablePlacement::of(&layout.jt_placements, slot as u64);
                    let (e, offset) = placed.ok_or_else(|| {
                        Self::internal(String::from("elf_reloc: a switch table was not placed"))
                    })?;
                    let ent = &mut layout.carve.table.entries[e];
                    ent.relas.push(super::super::section_table::SectionRela {
                        offset,
                        sym,
                        rtype,
                        addend,
                    });
                }
            }
        }
        Ok(())
    }

    /// Cross-TU data references, per [`Self::extern_addr_form`]: a name
    /// this unit's assembly defines binds to that definition, except that a
    /// GOT reference keeps the symbol (the slot is per symbol).
    pub(super) fn emit_extern_ref_relocs(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let machine = self.machine;
        let mut table = core::mem::take(&mut self.relocs.text);
        for r in &build.user_extern_data_refs {
            let name = r.symbol_name.as_str();
            let form = self.ref_form(r);
            // An alias name resolves against its defined (weak) symbol; the
            // reference form stays symbolic so the linker's binding decides
            // which definition the address names.
            let alias_sym = program
                .function_aliases
                .iter()
                .any(|a| a.name == name)
                .then(|| self.syms.func_symidx_by_name.get(name).copied())
                .flatten();
            let (sym_idx, base) = match alias_sym {
                Some(i) => (i as u64, 0),
                None => match self.asm_label_ref(name) {
                    Some(_) if form == ExternAddrForm::Got => (
                        *self
                            .syms
                            .asm_label_symidx
                            .get(name)
                            .expect("a resolved asm label has a symbol")
                            as u64,
                        0,
                    ),
                    Some(pair) => pair,
                    None => match self.defined_data_ref(
                        name,
                        form == ExternAddrForm::Got && r.direct_pcrel.is_none(),
                    ) {
                        Some(pair) => pair,
                        None => self.user_extern_data_sym(name),
                    },
                },
            };
            if let Some(addend) = r.direct_pcrel {
                Self::push_rela(
                    &mut table,
                    r.instr_offset as u64 + 3,
                    sym_idx,
                    R_X86_64_PC32,
                    addend + base,
                );
                continue;
            }
            match form {
                ExternAddrForm::Got => {
                    emit_got_ref_relocs(machine, &mut table, r.instr_offset as u64, sym_idx)
                }
                ExternAddrForm::ImportSlot => {
                    emit_import_slot_relocs(machine, &mut table, r.instr_offset as u64, sym_idx)
                }
                ExternAddrForm::Abs32 => {
                    emit_abs32_ref_reloc(&mut table, r.instr_offset as u64, sym_idx, base)
                }
                ExternAddrForm::Direct => emit_addr_fixup_relocs(
                    machine,
                    &mut table,
                    r.instr_offset as u64,
                    sym_idx,
                    base,
                    AddrPart::Whole,
                )?,
            }
        }
        for fx in &build.func_fixups {
            emit_addr_fixup_relocs(
                machine,
                &mut table,
                fx.instr_offset as u64,
                self.syms.text_sym_idx,
                fx.target_native_offset as i64 + fx.addend,
                fx.part,
            )?;
        }
        for r in &build.asm_section_text_refs {
            let (e, base) = self.layout.asm_placements[r.section_index];
            let sym = self.layout.carve.sym_idx[e];
            let addend = base as i64 + r.section_offset as i64 + r.addend;
            let rtype = match r.kind {
                crate::badc_codegen::asm::AsmRelocKind::Data => match machine {
                    Machine::X86_64 if r.absolute => R_X86_64_32S,
                    Machine::X86_64 => R_X86_64_PC32,
                    Machine::Aarch64 => R_AARCH64_PREL32,
                },
                kind => {
                    a64_insn_reloc_type(kind).expect("every instruction-field kind maps to a type")
                }
            };
            Self::push_rela(&mut table, r.instr_offset as u64, sym, rtype, addend);
        }
        for r in &build.asm_text_abs_refs {
            Self::push_rela(
                &mut table,
                r.field_offset as u64,
                self.syms.text_sym_idx,
                R_X86_64_32S,
                r.target_offset as i64,
            );
        }
        for r in &build.abs_addr_refs {
            let (sym, addend) = match &r.target {
                AbsAddrTarget::Data(off) => self.data_section_ref(*off as i64),
                AbsAddrTarget::Extern(name) => self.extern_data_ref(name),
                AbsAddrTarget::Rodata(off) => self.rodata_ref(*off)?,
            };
            let rtype = if r.pc_rel {
                R_X86_64_PC32
            } else {
                R_X86_64_32S
            };
            Self::push_rela(
                &mut table,
                r.field_offset as u64,
                sym,
                rtype,
                addend + r.addend,
            );
        }
        self.relocs.text = table;
        Ok(())
    }

    /// The section symbol and addend of a byte of the read-only blob: a
    /// literal pool's placement, else the switch tables'.
    fn rodata_ref(&self, rodata_offset: u64) -> Result<(u64, i64), C5Error> {
        let spans = self.build.rodata.literals.spans;
        let within = |k: usize| (spans[k].0..spans[k].0 + spans[k].1).contains(&rodata_offset);
        let placed = match (0..spans.len()).find(|&k| within(k)) {
            Some(k) => self.layout.literal_placements[k]
                .map(|(e, base)| (e, base + rodata_offset - spans[k].0)),
            None => TablePlacement::of(&self.layout.jt_placements, rodata_offset),
        };
        let (e, offset) = placed.ok_or_else(|| {
            Self::internal(String::from(
                "elf_reloc: read-only fixup recorded without its bytes",
            ))
        })?;
        Ok((self.layout.carve.sym_idx[e], offset as i64))
    }

    /// Where a name an inline-asm operand or section field references
    /// resolves: a dropped alias against its chain's end (its distance
    /// riding in the addend), else an asm label, a defined function, an
    /// external-linkage object's own symbol, an internal-linkage object as
    /// section + offset, or an undefined symbol.
    fn asm_symbol_ref(&self, what: &str, name: &str, addend: i64) -> Result<(u64, i64), C5Error> {
        let (name, alias_off) = self
            .names
            .undef_alias_end
            .get(name)
            .copied()
            .unwrap_or((name, 0));
        let (sym, base) = if let Some(pair) = self.asm_label_ref(name) {
            pair
        } else if let Some(&idx) = self.syms.func_symidx_by_name.get(name) {
            (idx as u64, 0)
        } else if let Some(&idx) = self.syms.defined_data_symidx.get(name) {
            (idx, 0)
        } else if let Some(val) = self.defined_data_by_name(name) {
            self.data_section_ref(val)
        } else if let Some(idx) = self.tls_symidx(name) {
            (idx, 0)
        } else if let Some(&idx) = self.syms.extern_symidx_by_name.get(name) {
            (idx as u64, 0)
        } else {
            return Err(Self::internal(alloc::format!(
                "elf_reloc: {what} names `{name}`, which reached no defined or undefined symbol"
            )));
        };
        Ok((sym, base + addend + alias_off))
    }

    /// A name a relocation written with an operator (`sym@GOTPCREL`,
    /// `sym@PLT`, `sym@TLSGD`, ...) or an aarch64 GOT access references: an
    /// asm label's or an internal-linkage object's own symbol, kept for the
    /// GOT, PLT and TLS relocations, whose slot belongs to the symbol, else
    /// what [`Self::asm_symbol_ref`] resolves.
    fn asm_operator_ref(&self, what: &str, name: &str, addend: i64) -> Result<(u64, i64), C5Error> {
        match self.syms.asm_label_symidx.get(name) {
            Some(&i) => Ok((u64::from(i), addend)),
            None => match self.syms.defined_data_local_symidx.get(name) {
                Some(&i) => Ok((i, addend)),
                None => self.asm_symbol_ref(what, name, addend),
            },
        }
    }

    /// Function-body inline-asm symbol-operand sites: one row per record at
    /// the instruction word, typed by the field kind.
    pub(super) fn emit_asm_operand_relocs(&mut self) -> Result<(), C5Error> {
        use crate::badc_codegen::asm::AsmSectionTarget;
        let build = self.build;
        let names = &self.names;
        let syms = &mut self.syms;
        for (list, idx) in [
            (&names.user_extern_names, &syms.user_extern_sym_idx),
            (
                &names.user_extern_data_names,
                &syms.user_extern_data_sym_idx,
            ),
            (&names.asm_extern_names, &syms.asm_extern_sym_idx),
        ] {
            for (k, &n) in list.iter().enumerate() {
                syms.extern_symidx_by_name.insert(n, idx[k]);
            }
        }
        let mut table = core::mem::take(&mut self.relocs.text);
        for r in &build.asm_sym_fixups {
            let (sym_idx, addend) = match &r.target {
                AsmSectionTarget::Data(off) => self.home_sym(
                    self.layout
                        .plan
                        .map_ref(off.wrapping_add_signed(r.addend), *off),
                ),
                AsmSectionTarget::Symbol(name) if r.kind.names_own_symbol() => {
                    self.asm_operator_ref("asm operand relocation", name, r.addend)?
                }
                AsmSectionTarget::Symbol(name) => {
                    self.asm_symbol_ref("asm operand relocation", name, r.addend)?
                }
                other => {
                    return Err(Self::internal(alloc::format!(
                        "elf_reloc: asm operand relocation target {other:?} is not a \
                         data offset or symbol"
                    )));
                }
            };
            let x86_jump = matches!(r.kind, crate::badc_codegen::asm::AsmRelocKind::JumpRel)
                && self.machine == Machine::X86_64;
            let rtype = match a64_insn_reloc_type(r.kind) {
                Some(t) => t,
                None if x86_jump
                    && r.addend == -4
                    && !self.syms.fixed_section_syms.contains(&sym_idx)
                    && !self.layout.carve.sym_idx.contains(&sym_idx) =>
                {
                    R_X86_64_PLT32
                }
                None if x86_jump => R_X86_64_PC32,
                None => {
                    return Err(Self::internal(alloc::format!(
                        "elf_reloc: asm operand relocation kind {:?} names no field type",
                        r.kind
                    )));
                }
            };
            Self::push_rela(&mut table, r.instr_offset as u64, sym_idx, rtype, addend);
        }
        carve_partition_relas(&mut table, &mut self.layout.carve, self.syms.text_sym_idx);
        self.relocs.text = table;
        Ok(())
    }

    /// The type a relocation operator names for a field of `width`.
    fn asm_op_reloc_type(
        &self,
        op: crate::badc_codegen::asm::AsmRelocOp,
        relax: crate::badc_codegen::asm::AsmGotRelax,
        width: u8,
        section_name: &str,
    ) -> Result<u32, C5Error> {
        use crate::badc_codegen::asm::{AsmGotRelax as X, AsmRelocOp as O};
        Ok(match (self.abi, op, width, relax) {
            (RelocAbi::X86_64, O::Plt, 4, _) => R_X86_64_PLT32,
            (RelocAbi::X86_64, O::GotPcRel, 4, X::No) => R_X86_64_GOTPCREL,
            (RelocAbi::X86_64, O::GotPcRel, 4, X::Relaxable) => R_X86_64_GOTPCRELX,
            (RelocAbi::X86_64, O::GotPcRel, 4, X::RelaxableRex) => R_X86_64_REX_GOTPCRELX,
            (RelocAbi::X86_64, O::GotPcRel, 8, _) => R_X86_64_GOTPCREL64,
            (RelocAbi::X86_64, O::Got, 4, _) => R_X86_64_GOT32,
            (RelocAbi::X86_64, O::Got, 8, _) => R_X86_64_GOT64,
            (RelocAbi::X86_64, O::GotOff, 8, _) => R_X86_64_GOTOFF64,
            (RelocAbi::X86_64, O::TpOff, 4, _) => R_X86_64_TPOFF32,
            (RelocAbi::X86_64, O::TpOff, 8, _) => R_X86_64_TPOFF64,
            (RelocAbi::X86_64, O::GotTpOff, 4, _) => R_X86_64_GOTTPOFF,
            (RelocAbi::X86_64, O::TlsGd, 4, _) => R_X86_64_TLSGD,
            (RelocAbi::X86_64, O::TlsLd, 4, _) => R_X86_64_TLSLD,
            (RelocAbi::X86_64, O::DtpOff, 4, _) => R_X86_64_DTPOFF32,
            (RelocAbi::X86_64, O::DtpOff, 8, _) => R_X86_64_DTPOFF64,
            (RelocAbi::I386, O::Plt, 4, _) => R_386_PLT32,
            (RelocAbi::I386, O::Got, 4, X::No) => R_386_GOT32,
            (RelocAbi::I386, O::Got, 4, _) => R_386_GOT32X,
            (RelocAbi::I386, O::GotOff, 4, _) => R_386_GOTOFF,
            _ => {
                return Err(asm_section_err(
                    section_name,
                    &alloc::format!(
                        "has a {width}-byte field with a relocation operator ({op:?}) this \
                         psABI has no relocation for"
                    ),
                ));
            }
        })
    }

    /// The relocation type of an inline-asm section data field.
    fn asm_data_reloc_type(
        &self,
        r: &crate::badc_codegen::asm::AsmSectionReloc,
        section_sym: bool,
        section_name: &str,
    ) -> Result<u32, C5Error> {
        Ok(match (self.abi, r.pcrel, r.width) {
            (RelocAbi::X86_64, true, 4)
                if r.branch && !section_sym && r.addend == -(r.width as i64) =>
            {
                R_X86_64_PLT32
            }
            (RelocAbi::X86_64, false, 8) => R_X86_64_64,
            (RelocAbi::X86_64, false, 4) if r.signed => R_X86_64_32S,
            (RelocAbi::X86_64, false, 2) => R_X86_64_16,
            (RelocAbi::X86_64, false, 1) => R_X86_64_8,
            (RelocAbi::X86_64, false, _) => R_X86_64_32,
            (RelocAbi::X86_64, true, 8) => R_X86_64_PC64,
            (RelocAbi::X86_64, true, 2) => R_X86_64_PC16,
            (RelocAbi::X86_64, true, 1) => R_X86_64_PC8,
            (RelocAbi::X86_64, true, _) => R_X86_64_PC32,
            (RelocAbi::I386, _, 8) => {
                return Err(asm_section_err(
                    section_name,
                    "needs an 8-byte relocation, which the i386 psABI has none of",
                ));
            }
            (RelocAbi::I386, true, 4) if r.branch => R_386_PLT32,
            (RelocAbi::I386, false, 2) => R_386_16,
            (RelocAbi::I386, false, 1) => R_386_8,
            (RelocAbi::I386, false, _) => R_386_32,
            (RelocAbi::I386, true, 2) => R_386_PC16,
            (RelocAbi::I386, true, 1) => R_386_PC8,
            (RelocAbi::I386, true, _) => R_386_PC32,
            (RelocAbi::Aarch64, false, 8) => R_AARCH64_ABS64,
            (RelocAbi::Aarch64, false, _) => R_AARCH64_ABS32,
            (RelocAbi::Aarch64, true, 8) => R_AARCH64_PREL64,
            (RelocAbi::Aarch64, true, _) => R_AARCH64_PREL32,
        })
    }

    /// Inline-asm section relocations join the owning table entry, offset
    /// by the block's placement base.
    pub(super) fn emit_asm_section_relocs(&mut self) -> Result<(), C5Error> {
        use crate::badc_codegen::asm::{AsmRelocKind as RK, AsmSectionTarget};
        // The STT_SECTION symbols a reduction can land on; a branch against
        // one names no function, so no PLT slot can carry it.
        let section_syms: BTreeSet<u64> = self
            .syms
            .fixed_section_syms
            .clone()
            .chain(self.layout.carve.sym_idx.iter().copied())
            .collect();
        for i in 0..self.layout.asm_placements.len() {
            let (e, base) = self.layout.asm_placements[i];
            let s = self.asm_sections[i];
            for r in &s.relocs {
                let (sym_idx, addend) = match &r.target {
                    AsmSectionTarget::Text(off) => {
                        let (sym, off) = self.text_ref(*off as u64);
                        (sym, off + r.addend)
                    }
                    AsmSectionTarget::Data(off) => {
                        let (sym, o) = self.home_sym(self.layout.plan.map(*off));
                        (sym, o + r.addend)
                    }
                    AsmSectionTarget::OwnSection(off) => (
                        self.layout.carve.sym_idx[e],
                        base as i64 + *off as i64 + r.addend,
                    ),
                    AsmSectionTarget::SectionStart(key) => {
                        let at = (self.asm_sections.iter())
                            .position(|s| crate::badc_codegen::asm::section_key_of(s) == *key)
                            .ok_or_else(|| {
                                Self::internal(alloc::format!(
                                    "elf_reloc: asm relocation names section `{key}`, \
                                     which the unit does not define"
                                ))
                            })?;
                        let (te, tbase) = self.layout.asm_placements[at];
                        (self.layout.carve.sym_idx[te], tbase as i64 + r.addend)
                    }
                    AsmSectionTarget::TextBlock(_) => {
                        return Err(Self::internal(String::from(
                            "elf_reloc: unresolved asm-goto section relocation",
                        )));
                    }
                    AsmSectionTarget::DeferredText { .. } => {
                        return Err(Self::internal(String::from(
                            "elf_reloc: unresolved deferred-replacement section relocation",
                        )));
                    }
                    AsmSectionTarget::Expr(_) => {
                        return Err(Self::internal(String::from(
                            "elf_reloc: unresolved operand-expression section relocation",
                        )));
                    }
                    AsmSectionTarget::Symbol(name) if r.kind.names_own_symbol() => {
                        self.asm_operator_ref("asm relocation", name, r.addend)?
                    }
                    AsmSectionTarget::Symbol(name) => {
                        self.asm_symbol_ref("asm relocation", name, r.addend)?
                    }
                };
                let rtype = match r.kind {
                    RK::Data | RK::JumpRel => self.asm_data_reloc_type(
                        r,
                        section_syms.contains(&sym_idx),
                        self.layout.carve.table.entries[e].name.as_str(),
                    )?,
                    RK::Op { op, relax } => self.asm_op_reloc_type(
                        op,
                        relax,
                        r.width,
                        self.layout.carve.table.entries[e].name.as_str(),
                    )?,
                    kind => a64_insn_reloc_type(kind)
                        .expect("every instruction-field kind maps to a type"),
                };
                self.layout.carve.table.entries[e].relas.push(
                    super::super::section_table::SectionRela {
                        offset: base + r.offset as u64,
                        sym: sym_idx,
                        rtype,
                        addend,
                    },
                );
            }
        }
        Ok(())
    }

    /// A `.rela.data` row, or the named section's own list when the plan
    /// moved the slot there.
    fn push_data_row(&mut self, slot: u64, sym: u64, addend: i64) {
        let rtype = self.rtype_abs64();
        match self.layout.plan.map(slot) {
            DataHome::Named(e, off) => {
                self.layout.carve.table.entries[e].relas.push(
                    super::super::section_table::SectionRela {
                        offset: off,
                        sym,
                        rtype,
                        addend,
                    },
                );
            }
            home => {
                let r_offset = match home {
                    DataHome::Data(o) => o,
                    _ => slot,
                };
                Self::push_rela(&mut self.relocs.data, r_offset, sym, rtype, addend);
            }
        }
    }

    /// `.rela.data`: absolute 64-bit relocations for pointer-to-global
    /// initializers against the section symbol the target's home resolves
    /// to (the target maps through its object anchor so a one-past-the-end
    /// address follows its object); pointer-to-extern-data initializers
    /// against the named undefined-data symbol with the byte offset as
    /// addend; label-address and function-pointer initializers against
    /// `.text` (or the named section the carve moved the function to), the
    /// addend being the target's offset within the section.
    /// A slot the loader binds names the import's own symbol.
    pub(super) fn emit_data_relocs(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        self.relocs.data = Vec::with_capacity(
            (build.data_relocs.len() + build.code_relocs.len()) * ELF64_RELA_SIZE,
        );
        for r in &build.data_relocs {
            let (sym, addend) = self.data_target_ref(r);
            self.push_data_row(r.data_offset, sym, addend);
        }
        for r in &build.extern_data_relocs {
            let name = r.symbol_name.as_str();
            let (sym_idx, base) = self.extern_data_ref(name);
            self.push_data_row(r.data_offset, sym_idx, base + r.addend);
        }
        for r in &build.label_relocs {
            let (sym, addend) = self.text_ref(r.text_offset);
            self.push_data_row(r.data_offset, sym, addend);
        }
        for r in &build.code_relocs {
            let (sym, addend) = self.code_reloc_ref(r.target_ent_pc as usize)?;
            self.push_data_row(r.data_offset, sym, addend.wrapping_add(r.addend));
        }
        for b in &build.data_import_binds {
            let sym = self.syms.import_sym_indices[b.import] as u64;
            self.push_data_row(b.data_offset, sym, b.addend);
        }
        Ok(())
    }

    /// A pointer-to-data initializer's target: a weak definition, and an
    /// interposable one under `Program::interposable_refs`, by its symbol.
    fn data_target_ref(&self, r: &crate::badc_codegen::program::DataReloc) -> (u64, i64) {
        let program = self.program;
        let target = r.target_sym.map(|i| &program.symbols[i as usize]);
        let named = |s: &&crate::badc_codegen::symbol::Symbol| {
            s.is_weak_definition() || program.interposable_refs && s.is_interposable_definition()
        };
        if let Some(s) = target.filter(named)
            && let Some(&idx) = self.syms.defined_data_symidx.get(s.link_name())
        {
            return (idx, r.target_offset.wrapping_sub(r.target_anchor) as i64);
        }
        self.home_sym(self.layout.plan.map_ref(r.target_offset, r.target_anchor))
    }

    /// A pointer-to-extern-data initializer's symbol: an assembler label of
    /// the unit, an alias's own symbol (as a call through one does), a
    /// defined object, else the UNDEF.
    fn extern_data_ref(&self, name: &str) -> (u64, i64) {
        let alias_sym = self
            .defines_alias(name)
            .then(|| self.syms.func_symidx_by_name.get(name).copied())
            .flatten();
        match (self.asm_label_ref(name), alias_sym) {
            (Some(pair), _) => pair,
            (None, Some(idx)) => (idx as u64, 0),
            (None, None) => match self.defined_data_ref(name, false) {
                Some(pair) => pair,
                None => self.user_extern_data_sym(name),
            },
        }
    }

    /// A function-pointer initializer's target: a cross-TU function
    /// (placeholder `ent_pc` past `text.len()`) or one `named_fn_by_pc` holds
    /// resolves by name with a zero addend, a function of the unit by its
    /// native offset.
    fn code_reloc_ref(&self, ent_pc: usize) -> Result<(u64, i64), C5Error> {
        let names = &self.names;
        let by_name =
            (names.extern_fn_by_pc.get(&ent_pc)).or_else(|| names.named_fn_by_pc.get(&ent_pc));
        if let Some(&name) = by_name {
            return Ok(self.extern_fn_ref(name));
        }
        let Some(native_off) = self.build.native_entry(ent_pc) else {
            return Err(Self::internal(format!(
                "elf_reloc: code reloc references missing ent_pc {ent_pc}",
            )));
        };
        Ok(self.text_ref(native_off as u64))
    }

    /// `.rela.tdata`: address-constant initializers of `_Thread_local`
    /// objects, the `.rela.data` shape over a `.tdata` slot, which the
    /// named-section carve never claims.
    pub(super) fn emit_tdata_relocs(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let rtype = self.rtype_abs64();
        let mut table: Vec<u8> = Vec::new();
        for r in &build.tls_data_relocs {
            let (sym, addend) = self.data_target_ref(r);
            Self::push_rela(&mut table, r.data_offset, sym, rtype, addend);
        }
        for r in &build.tls_extern_data_relocs {
            let name = r.symbol_name.as_str();
            let (sym_idx, base) = match self.asm_label_ref(name) {
                Some(pair) => pair,
                None => match self.defined_data_ref(name, false) {
                    Some(pair) => pair,
                    None => self.user_extern_data_sym(name),
                },
            };
            Self::push_rela(&mut table, r.data_offset, sym_idx, rtype, base + r.addend);
        }
        for r in &build.tls_code_relocs {
            let (sym, addend) = self.code_reloc_ref(r.target_ent_pc as usize)?;
            Self::push_rela(
                &mut table,
                r.data_offset,
                sym,
                rtype,
                addend.wrapping_add(r.addend),
            );
        }
        for b in &build.tls_data_import_binds {
            let sym = self.syms.import_sym_indices[b.import] as u64;
            Self::push_rela(&mut table, b.data_offset, sym, rtype, b.addend);
        }
        self.relocs.tdata = table;
        Ok(())
    }

    /// `.init_array` / `.fini_array` groups (GNU practice: each
    /// `__attribute__((constructor))` becomes an `SHT_INIT_ARRAY` pointer,
    /// a priority riding in the section name so a system linker's
    /// `SORT_BY_INIT_PRIORITY` orders across units), the per-function
    /// `__patchable_function_entries`, and `__mcount_loc`.
    pub(super) fn build_tail_sections(&mut self) -> Result<(), C5Error> {
        let rtype = self.rtype_abs64();
        let mut tail = build_init_array_sections(
            &self.program.init_funcs,
            &self.syms.func_symidx_by_name,
            rtype,
        )?;
        tail.extend(build_patchable_entry_sections(
            self.build,
            &self.layout.carve,
            self.syms.text_sym_idx,
            SHIDX_TEXT,
            rtype,
        ));
        tail.extend(build_mcount_loc_section(
            self.build,
            &self.layout.carve,
            self.syms.text_sym_idx,
            SHIDX_TEXT,
            rtype,
        ));
        self.relocs.tail_sections = tail;
        Ok(())
    }

    /// `DW_OP_addr` in a variable's location names the object by its link
    /// name; both linkage classes carry a symbol-table entry, and an
    /// inline-asm label may have claimed the name first.
    fn dwarf_obj_sym_idx(&self, name: &str) -> Option<u64> {
        let syms = &self.syms;
        syms.defined_data_symidx
            .get(name)
            .copied()
            .or_else(|| syms.defined_data_local_symidx.get(name).copied())
            .or_else(|| syms.asm_label_symidx.get(name).map(|&i| i as u64))
            .or_else(|| syms.defined_tls_symidx.get(name).copied())
    }

    /// The DWARF triple, whose address slots are placeholders paired with
    /// `DwarfReloc` records translated here into the `.rela.debug_*`
    /// tables.
    pub(super) fn emit_debug_relocs(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let carve = &self.layout.carve;
        let breaks: Vec<u64> = (carve.text_ranges.iter())
            .flat_map(|r| [r.old_lo, r.old_hi])
            .collect();
        let dwarf = if cfg!(feature = "debuginfo") && build.debug_info {
            dwarf_reloc::emit(
                program,
                build,
                program.source_path.as_str(),
                self.machine,
                self.target,
                &breaks,
            )
        } else {
            dwarf_reloc::DwarfRelocatable::default()
        };
        let section_syms = DwarfSectionSyms {
            text: self.syms.text_sym_idx,
            line: self.syms.debug_line_sym_idx,
            abbrev: self.syms.debug_abbrev_sym_idx,
            strs: self.syms.debug_str_sym_idx,
        };
        let obj_sym = |name: &str| self.dwarf_obj_sym_idx(name);
        let mut tables: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
        for (relocs, table) in [&dwarf.info_relocs, &dwarf.line_relocs]
            .into_iter()
            .zip(tables.iter_mut())
        {
            table.reserve(relocs.len() * ELF64_RELA_SIZE);
            for r in relocs {
                if let Some(mut rela) = dwarf_reloc_to_elf_rela(
                    r,
                    self.abi,
                    section_syms,
                    &dwarf.reloc_symbols,
                    &obj_sym,
                )? {
                    // Code moved to a named section is addressed from it.
                    if matches!(r.target, DwarfRelocTarget::Text)
                        && let Some((e, at)) = carve.map_text(r.addend as u64)
                    {
                        rela.r_info = (carve.sym_idx[e] << 32) | (rela.r_info & 0xffff_ffff);
                        rela.r_addend = at as i64;
                    }
                    write_struct(table, &rela);
                }
            }
        }
        let [debug_info, debug_line] = tables;
        self.relocs.dwarf = dwarf;
        self.relocs.debug_info = debug_info;
        self.relocs.debug_line = debug_line;
        Ok(())
    }
}
