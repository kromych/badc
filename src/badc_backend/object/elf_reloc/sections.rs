//! Plan section headers and serialize the relocatable object.

use super::{
    BTreeMap, C5Error, Code, DataHome, ELF_DATA_LSB, ELF_VERSION_CURRENT, ELF64_RELA_SIZE,
    ELFOSABI_GNU, ET_REL, Elf64Ehdr, Elf64Shdr, Elf64Sym, ExternAddrForm, GRP_COMDAT, Output,
    RelocWriter, SHF_ALLOC, SHF_EXECINSTR, SHF_GNU_RETAIN, SHF_GROUP, SHF_MERGE, SHF_STRINGS,
    SHF_TLS, SHF_WRITE, SHIDX_BSS, SHIDX_DATA, SHIDX_DEBUG_ABBREV, SHIDX_DEBUG_INFO,
    SHIDX_DEBUG_LINE, SHIDX_DEBUG_STR, SHIDX_NOTE_BADC, SHIDX_RELA_DATA, SHIDX_RELA_DEBUG_INFO,
    SHIDX_RELA_DEBUG_LINE, SHIDX_RELA_TDATA, SHIDX_RELA_TEXT, SHIDX_SHSTRTAB, SHIDX_STRTAB,
    SHIDX_SYMTAB, SHIDX_TBSS, SHIDX_TDATA, SHIDX_TEXT, SHN_LORESERVE, SHN_XINDEX, SHT_GROUP,
    SHT_NOBITS, SHT_NOTE, SHT_PROGBITS, SHT_STRTAB, SHT_SYMTAB, SHT_SYMTAB_SHNDX, STB_GNU_UNIQUE,
    ShndxMap, String, SymSection, Vec, build_badc_note, build_string_table, check_section_count,
    e_machine_for, e_shnum_field, e_shstrndx_field, fold_rel_addends, format, reloc_prefix,
    relocated_data_offsets, rewrite_extern_addr_loads_to_abs32, rewrite_extern_addr_loads_to_got,
    round_up, write_ehdr, write_shdr, write_sym,
};

impl<'a> RelocWriter<'a> {
    /// Every relocation table of the fixed set is final here.
    pub(super) fn plan_sections(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let entries = &self.layout.carve.table.entries;
        check_section_count(
            self.base_sections
                + self.layout.groups.len()
                + entries.len()
                + entries.iter().filter(|e| !e.relas.is_empty()).count()
                + 2 * self.relocs.tail_sections.len()
                + 1,
        )?;
        let no_dwarf = !build.debug_info;
        // Built ahead of the section count: an empty body drops the
        // section, which the note parser reads as it does a foreign object
        // carrying none.
        let export_names: Vec<&str> = (program.exports.iter())
            .map(|e| e.name.as_str())
            .chain(program.exported_objects.iter().map(String::as_str))
            .collect();
        // The note also names the interposable definitions code addresses,
        // so a link preempting one rewrites an aarch64 page pair to a slot load.
        let mut noted_names = self.names.user_extern_data_names.clone();
        for r in &build.user_extern_data_refs {
            let s = r.symbol_name.as_str();
            if r.direct_pcrel.is_none() && self.unit_defines(s) && !noted_names.contains(&s) {
                noted_names.push(s);
            }
        }
        let carve = &self.layout.carve;
        let text_carve: Vec<(u64, u64, u64, &str)> = (carve.text_ranges.iter())
            .map(|r| {
                (
                    r.old_lo,
                    r.old_hi,
                    r.new_base,
                    carve.table.entries[r.entry].name.as_str(),
                )
            })
            .collect();
        let note = build_badc_note(
            &build.imports,
            &export_names,
            &build.tls_index_fixups,
            &build.macho_tlv_descriptors,
            &build.macho_tlv_fixups,
            &self.names.defined_tls_globals,
            &build.elf_tpoff_fixups,
            &self.syms.prologue_end_pairs,
            &self.syms.early_returns,
            &self.syms.seh_rows,
            &self.syms.unwind,
            &text_carve,
            &build.asm_unwind,
            &noted_names,
            &self.program.linker_directives,
            self.target.binary_format() == crate::badc_codegen::target::BinaryFormat::MachO,
        );
        let (layout, relocs) = (&self.layout, &self.relocs);
        let mut shndx = ShndxMap {
            fixed_dropped: [
                (SHIDX_TEXT, layout.text_shadowed),
                (SHIDX_RELA_TEXT, relocs.text.is_empty()),
                (SHIDX_DATA, layout.data_shadowed),
                (SHIDX_BSS, layout.bss_shadowed),
                (SHIDX_RELA_DATA, relocs.data.is_empty()),
                (SHIDX_NOTE_BADC, note.is_empty()),
                (SHIDX_DEBUG_INFO, no_dwarf),
                (SHIDX_RELA_DEBUG_INFO, relocs.debug_info.is_empty()),
                (SHIDX_DEBUG_ABBREV, no_dwarf),
                (SHIDX_DEBUG_LINE, no_dwarf),
                (SHIDX_RELA_DEBUG_LINE, relocs.debug_line.is_empty()),
                (SHIDX_DEBUG_STR, no_dwarf),
                (SHIDX_RELA_TDATA, relocs.tdata.is_empty()),
            ],
            base_sections: self.base_sections as u32,
            dropped_sections: 0,
        };
        shndx.dropped_sections = shndx.dropped_below(self.base_sections as u32);
        for s in &mut self.syms.symbols {
            if let SymSection::Sec(n) = s.st_shndx {
                s.st_shndx = SymSection::Sec(shndx.map(n));
            }
        }
        for x in &mut self.layout.carve.shndx {
            *x = shndx.map(*x);
        }
        let mut strings: Vec<&str> = Vec::new();
        if !program.asm_unit {
            strings.push(crate::badc_codegen::OUTPUT_MARKER);
        }
        strings.extend(program.asm_idents.iter().map(|s| s.as_str()));
        let comment = (!strings.is_empty()).then(|| {
            let mut body: Vec<u8> = alloc::vec![0];
            for s in &strings {
                body.extend_from_slice(s.as_bytes());
                body.push(0);
            }
            body
        });
        let named_rela_count = self
            .layout
            .carve
            .table
            .entries
            .iter()
            .filter(|e| !e.relas.is_empty())
            .count();
        let out = &mut self.out;
        out.count = self.base_sections - shndx.dropped_sections as usize
            + self.layout.groups.len()
            + self.layout.carve.table.entries.len()
            + named_rela_count
            + 2 * self.relocs.tail_sections.len()
            + usize::from(comment.is_some());
        if out.count > usize::from(SHN_LORESERVE) {
            out.symtab_shndx = Some(Vec::new());
            out.count += 1;
        }
        out.note = note;
        out.shndx = shndx;
        out.comment = comment;
        out.bytes = alloc::vec![0u8; self.class.ehdr_size() as usize];
        out.sh.push(Elf64Shdr::default());
        Ok(())
    }

    /// The section name table: one entry per non-null section in section
    /// order, so the name of section `n` sits at `shndx.map(n) - 1`.
    pub(super) fn build_shstrtab(&mut self) {
        let rp = reloc_prefix(self.class);
        let fixed_names: [String; 15] = [
            ".text".to_string(),
            format!("{rp}.text"),
            ".data".to_string(),
            ".bss".to_string(),
            ".symtab".to_string(),
            ".strtab".to_string(),
            ".shstrtab".to_string(),
            format!("{rp}.data"),
            ".note.badc".to_string(),
            ".debug_info".to_string(),
            format!("{rp}.debug_info"),
            ".debug_abbrev".to_string(),
            ".debug_line".to_string(),
            format!("{rp}.debug_line"),
            ".debug_str".to_string(),
        ];
        let out = &mut self.out;
        let mut names: Vec<String> = Vec::with_capacity(out.count);
        for (i, name) in fixed_names.iter().enumerate() {
            if !out.shndx.is_dropped(i as u32 + 1) {
                names.push(name.clone());
            }
        }
        if self.has_tls {
            names.push(".tdata".to_string());
            names.push(".tbss".to_string());
        }
        if !self.relocs.tdata.is_empty() {
            names.push(format!("{rp}.tdata"));
        }
        out.group_names_start = names.len();
        names.extend(self.layout.groups.iter().map(|_| ".group".to_string()));
        let entries = &self.layout.carve.table.entries;
        out.named_names_start = names.len();
        names.extend(entries.iter().map(|e| e.name.clone()));
        out.named_rela_names_start = names.len();
        out.named_rela_pos = Vec::with_capacity(entries.len());
        for e in entries {
            out.named_rela_pos
                .push(names.len() - out.named_rela_names_start);
            if !e.relas.is_empty() {
                names.push(format!("{rp}{}", e.name));
            }
        }
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for s in &self.relocs.tail_sections {
            let mut idx_of = |name: String| -> usize {
                *seen.entry(name.clone()).or_insert_with(|| {
                    names.push(name);
                    names.len() - 1
                })
            };
            let name_idx = idx_of(s.name.clone());
            let rela_idx = idx_of(format!("{rp}{}", s.name));
            out.tail_name_idx.push((name_idx, rela_idx));
        }
        out.comment_name_idx = names.len();
        if out.comment.is_some() {
            names.push(".comment".to_string());
        }
        if out.symtab_shndx.is_some() {
            names.push(".symtab_shndx".to_string());
        }
        let refs: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
        let (bytes, offs) = build_string_table(&refs);
        out.shstrtab = bytes;
        out.shstrtab_offs = offs;
    }

    /// `.text`, with the extern materializations rewritten to match the
    /// relocations emitted for them (GOT loads, or `mov reg, $sym` under
    /// the x86-64 kernel model; a `direct_pcrel` reference is already a
    /// `mov` / `op sym(%rip)`), the named-section function groups carved
    /// out of the tail, and `.rela.text`.
    pub(super) fn emit_text_section(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let mut got_sites: Vec<usize> = Vec::new();
        let mut abs_sites: Vec<usize> = Vec::new();
        for r in &build.user_extern_data_refs {
            if r.direct_pcrel.is_some() {
                continue;
            }
            match self.ref_form(r) {
                ExternAddrForm::Got | ExternAddrForm::ImportSlot => got_sites.push(r.instr_offset),
                ExternAddrForm::Abs32 => abs_sites.push(r.instr_offset),
                ExternAddrForm::Direct => {}
            }
        }
        for s in build.reloc_call_sites.iter().filter(|s| s.is_addr) {
            if self.kernel_abs {
                abs_sites.push(s.instr_offset);
            } else {
                got_sites.push(s.instr_offset);
            }
        }
        let own = (build.data_fixups.iter().map(|f| (f.instr_offset, f.part))).chain(
            build
                .rodata
                .addr_fixups
                .iter()
                .map(|f| (f.code_offset, f.part)),
        );
        abs_sites.extend(
            own.filter(|&(at, part)| self.abs_lea(at, part))
                .map(|(at, _)| at),
        );
        let mut text_body =
            rewrite_extern_addr_loads_to_got(self.machine, &build.text, &got_sites)?;
        rewrite_extern_addr_loads_to_abs32(&mut text_body, &abs_sites);
        #[cfg(feature = "listing")]
        self.list_text(&text_body, &got_sites, &abs_sites);
        let carve = &mut self.layout.carve;
        if !carve.text_ranges.is_empty() {
            for r in &carve.text_ranges {
                let ent = &mut carve.table.entries[r.entry];
                if (ent.bytes.len() as u64) < r.new_base {
                    ent.bytes.resize(r.new_base as usize, 0);
                }
                ent.bytes
                    .extend_from_slice(&text_body[r.old_lo as usize..r.old_hi as usize]);
            }
            let carve_hi = carve
                .text_ranges
                .last()
                .map(|r| r.old_hi as usize)
                .unwrap_or(0);
            text_body.drain(carve.text_keep_len..carve_hi);
        }
        fold_rel_addends(self.class, &self.relocs.text, &mut text_body)?;
        if !self.layout.text_shadowed {
            // An empty section constrains nothing, so a default section
            // with no content keeps alignment 1.
            let text_align = if text_body.is_empty() {
                1
            } else {
                build.text_align.max(16) as u64
            };
            let shdr = Elf64Shdr {
                sh_name: self.out.fixed_name(SHIDX_TEXT),
                sh_type: SHT_PROGBITS,
                sh_flags: SHF_ALLOC | SHF_EXECINSTR,
                sh_addralign: text_align,
                ..Default::default()
            };
            self.out.place(shdr, &text_body);
        }
        if !self.relocs.text.is_empty() {
            let name = self.out.fixed_name(SHIDX_RELA_TEXT);
            let info = self.out.shndx.map(SHIDX_TEXT);
            self.out
                .place_rela(self.class, name, &self.relocs.text, info);
        }
        Ok(())
    }

    /// `.data` and `.bss`, plus the bytes of every table entry the data
    /// plan and the writer's placements feed.
    pub(super) fn emit_data_sections(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let mut data_src = build.data.clone();
        for off in relocated_data_offsets(program, &build.label_relocs) {
            let off = off as usize;
            let Some(slot) = data_src.get_mut(off..off + 8) else {
                return Err(Self::internal(format!(
                    "elf_reloc: relocated slot {off:#x} past end of .data ({})",
                    build.data.len(),
                )));
            };
            slot.fill(0);
        }
        let layout = &mut self.layout;
        let plan = &layout.plan;
        let carve = &mut layout.carve;
        let data_body: Vec<u8> = if plan.spans.is_empty() {
            data_src
        } else {
            let mut body = alloc::vec![0u8; plan.data_len as usize];
            for s in &plan.spans {
                if s.pad {
                    continue;
                }
                let file_lo = (s.old_lo as usize).min(data_src.len());
                let file_hi = (s.old_hi as usize).min(data_src.len());
                match s.home {
                    DataHome::Data(b) => {
                        let b = b as usize;
                        body[b..b + (file_hi - file_lo)]
                            .copy_from_slice(&data_src[file_lo..file_hi]);
                    }
                    DataHome::Named(e, b) => {
                        let ent = &mut carve.table.entries[e];
                        let b = b as usize;
                        let size = (s.old_hi - s.old_lo) as usize;
                        if ent.bytes.len() < b + size {
                            ent.bytes.resize(b + size, 0);
                        }
                        ent.bytes[b..b + (file_hi - file_lo)]
                            .copy_from_slice(&data_src[file_lo..file_hi]);
                    }
                    DataHome::Bss(_) => {}
                }
            }
            body
        };
        let append_at =
            |ent: &mut super::super::section_table::SectionSpec, base: u64, bytes: &[u8]| {
                if (ent.bytes.len() as u64) < base {
                    ent.bytes.resize(base as usize, 0);
                }
                ent.bytes.extend_from_slice(bytes);
            };
        for (&(e, base), s) in layout.asm_placements.iter().zip(self.asm_sections.iter()) {
            append_at(&mut carve.table.entries[e], base, &s.bytes);
        }
        for (e, base, body) in &layout.writer_bodies {
            append_at(&mut carve.table.entries[*e], *base, body);
        }
        // The table slots stay zero; the entry's relocations carry the
        // values.
        for p in &layout.jt_placements {
            let tables = &build.rodata.bytes[p.range.start as usize..p.range.end as usize];
            append_at(&mut carve.table.entries[p.entry], p.base, tables);
        }
        for (k, placed) in layout.literal_placements.iter().enumerate() {
            if let Some((e, base)) = *placed {
                let (at, len) = build.rodata.literals.spans[k];
                let run = &build.rodata.bytes[at as usize..(at + len) as usize];
                append_at(&mut carve.table.entries[e], base, run);
            }
        }
        if !layout.data_shadowed {
            let data_align = if data_body.is_empty() {
                1
            } else {
                plan.data_align
            };
            let shdr = Elf64Shdr {
                sh_name: self.out.fixed_name(SHIDX_DATA),
                sh_type: SHT_PROGBITS,
                sh_flags: SHF_ALLOC | SHF_WRITE,
                sh_addralign: data_align,
                ..Default::default()
            };
            self.out.place(shdr, &data_body);
        }
        // The linker zero-fills `.bss`; its alignment covers the zero-init
        // objects the plan keeps in it.
        if !layout.bss_shadowed {
            let shdr = Elf64Shdr {
                sh_name: self.out.fixed_name(SHIDX_BSS),
                sh_type: SHT_NOBITS,
                sh_flags: SHF_ALLOC | SHF_WRITE,
                sh_addralign: if plan.bss_len == 0 { 1 } else { plan.bss_align },
                ..Default::default()
            };
            self.out.place_nobits(shdr, plan.bss_len);
        }
        Ok(())
    }

    /// `.symtab` (serialized last of all, so every `st_shndx` is
    /// compacted), `.strtab`, `.shstrtab` and `.rela.data`.
    pub(super) fn emit_table_sections(&mut self) {
        let class = self.class;
        let mut symtab: Vec<u8> =
            Vec::with_capacity(self.syms.symbols.len() * class.sym_size() as usize);
        let out = &mut self.out;
        for s in &self.syms.symbols {
            let (st_shndx, ext) = s.st_shndx.encode();
            let sym = Elf64Sym {
                st_name: s.st_name,
                st_info: s.st_info,
                st_other: s.st_other,
                st_shndx,
                st_value: s.st_value,
                st_size: s.st_size,
            };
            write_sym(class, &sym, &mut symtab);
            if let Some(words) = &mut out.symtab_shndx {
                words.extend_from_slice(&ext.to_le_bytes());
            }
        }
        out.place(
            Elf64Shdr {
                sh_name: out.fixed_name(SHIDX_SYMTAB),
                sh_type: SHT_SYMTAB,
                sh_link: out.shndx.map(SHIDX_STRTAB),
                sh_info: self.syms.first_global,
                sh_addralign: 8,
                sh_entsize: class.sym_size(),
                ..Default::default()
            },
            &symtab,
        );
        out.place(
            Elf64Shdr {
                sh_name: out.fixed_name(SHIDX_STRTAB),
                sh_type: SHT_STRTAB,
                sh_addralign: 1,
                ..Default::default()
            },
            &self.names.strtab,
        );
        let shstrtab = core::mem::take(&mut out.shstrtab);
        out.place(
            Elf64Shdr {
                sh_name: out.fixed_name(SHIDX_SHSTRTAB),
                sh_type: SHT_STRTAB,
                sh_addralign: 1,
                ..Default::default()
            },
            &shstrtab,
        );
        if !self.relocs.data.is_empty() {
            let name = out.fixed_name(SHIDX_RELA_DATA);
            let info = out.shndx.map(SHIDX_DATA);
            out.place_rela(class, name, &self.relocs.data, info);
        }
    }

    /// `.note.badc` (standard ELF tooling ignores unknown note types; the
    /// badc reader picks the records up by name + type) and, under `-g`,
    /// the DWARF sections with their relocation tables.
    pub(super) fn emit_note_and_debug_sections(&mut self) {
        let class = self.class;
        let out = &mut self.out;
        if !out.note.is_empty() {
            let note = core::mem::take(&mut out.note);
            out.place(
                Elf64Shdr {
                    sh_name: out.fixed_name(SHIDX_NOTE_BADC),
                    sh_type: SHT_NOTE,
                    sh_addralign: 4,
                    ..Default::default()
                },
                &note,
            );
        }
        let dwarf = &self.relocs.dwarf;
        let progbits = |sh_name: u32| Elf64Shdr {
            sh_name,
            sh_type: SHT_PROGBITS,
            sh_addralign: 1,
            ..Default::default()
        };
        let emit_dwarf = self.build.debug_info;
        if emit_dwarf {
            out.place(
                progbits(out.fixed_name(SHIDX_DEBUG_INFO)),
                &dwarf.debug_info,
            );
        }
        if !self.relocs.debug_info.is_empty() {
            let name = out.fixed_name(SHIDX_RELA_DEBUG_INFO);
            let info = out.shndx.map(SHIDX_DEBUG_INFO);
            out.place_rela(class, name, &self.relocs.debug_info, info);
        }
        if emit_dwarf {
            out.place(
                progbits(out.fixed_name(SHIDX_DEBUG_ABBREV)),
                &dwarf.debug_abbrev,
            );
            out.place(
                progbits(out.fixed_name(SHIDX_DEBUG_LINE)),
                &dwarf.debug_line,
            );
        }
        if !self.relocs.debug_line.is_empty() {
            let name = out.fixed_name(SHIDX_RELA_DEBUG_LINE);
            let info = out.shndx.map(SHIDX_DEBUG_LINE);
            out.place_rela(class, name, &self.relocs.debug_line, info);
        }
        if emit_dwarf {
            out.place(
                Elf64Shdr {
                    sh_flags: SHF_MERGE | SHF_STRINGS,
                    sh_entsize: 1,
                    ..progbits(out.fixed_name(SHIDX_DEBUG_STR))
                },
                &dwarf.debug_str,
            );
        }
    }

    /// `.tdata` holds the initialized slice of the TLS template and `.tbss`
    /// the zero-fill remainder, both `SHF_TLS` so the linker groups them
    /// into `PT_TLS`; `.rela.tdata` follows `.tbss` so the fixed indices
    /// below it stay put.
    pub(super) fn emit_tls_sections(&mut self) {
        let program = self.program;
        let class = self.class;
        let out = &mut self.out;
        if self.has_tls {
            let tls_init_size = program.tls_init_size.min(program.tls_data.len());
            let tls = |sh_name: u32, sh_type: u32| Elf64Shdr {
                sh_name,
                sh_type,
                sh_flags: SHF_ALLOC | SHF_WRITE | SHF_TLS,
                sh_addralign: crate::badc_codegen::layout::tls_image_align(program.tls_align)
                    as u64,
                ..Default::default()
            };
            // A slot `.rela.tdata` patches holds zero, as one `.rela.data`
            // patches does: the addend is in the relocation.
            let mut tdata = program.tls_data[..tls_init_size].to_vec();
            let patched = (program.tls_data_relocs.iter().map(|r| r.data_offset))
                .chain(program.tls_code_relocs.iter().map(|r| r.data_offset))
                .chain(program.tls_extern_data_relocs.iter().map(|r| r.data_offset));
            for off in patched {
                if let Some(slot) = tdata.get_mut(off as usize..off as usize + 8) {
                    slot.fill(0);
                }
            }
            out.place(tls(out.fixed_name(SHIDX_TDATA), SHT_PROGBITS), &tdata);
            out.place_nobits(
                tls(out.fixed_name(SHIDX_TBSS), SHT_NOBITS),
                (program.tls_len() - tls_init_size) as u64,
            );
        }
        if !self.relocs.tdata.is_empty() {
            let name = out.fixed_name(SHIDX_RELA_TDATA);
            let info = out.shndx.map(SHIDX_TDATA);
            out.place_rela(class, name, &self.relocs.tdata, info);
        }
    }

    /// The `.group` sections right after the fixed set, the named sections,
    /// then their `.rela` companions for the entries carrying relocations;
    /// a member's `.rela` belongs to the member's group.
    pub(super) fn emit_named_sections(&mut self) -> Result<(), C5Error> {
        let class = self.class;
        for e in self.layout.carve.table.entries.iter_mut() {
            let mut table: Vec<u8> = Vec::with_capacity(e.relas.len() * ELF64_RELA_SIZE);
            for r in &e.relas {
                Self::push_rela(&mut table, r.offset, r.sym, r.rtype, r.addend);
            }
            let mut bytes = core::mem::take(&mut e.bytes);
            fold_rel_addends(class, &table, &mut bytes)?;
            e.bytes = bytes;
        }
        let carve = &self.layout.carve;
        let [text, data, bss] = [SHIDX_TEXT, SHIDX_DATA, SHIDX_BSS].map(|n| self.out.shndx.map(n));
        let out = &mut self.out;
        let section_index_by_name = |name: &str| -> Option<u32> {
            if let Some(k) = carve.table.entries.iter().position(|e| e.name == name) {
                return Some(carve.shndx[k]);
            }
            match name {
                ".text" => Some(text),
                ".data" => Some(data),
                ".bss" => Some(bss),
                _ => None,
            }
        };
        let rela_base = carve.shndx.first().map_or(0, |&s| s) + carve.shndx.len() as u32;
        for (gi, g) in self.layout.groups.iter().enumerate() {
            let flags = if g.comdat { GRP_COMDAT } else { 0 };
            let mut body: Vec<u8> = flags.to_le_bytes().to_vec();
            for &k in &g.members {
                body.extend_from_slice(&carve.shndx[k].to_le_bytes());
                if !carve.table.entries[k].relas.is_empty() {
                    let rela = rela_base + out.named_rela_pos[k] as u32;
                    body.extend_from_slice(&rela.to_le_bytes());
                }
            }
            out.place(
                Elf64Shdr {
                    sh_name: out.shstrtab_offs[out.group_names_start + gi],
                    sh_type: SHT_GROUP,
                    sh_link: out.shndx.map(SHIDX_SYMTAB),
                    sh_info: g.sym,
                    sh_addralign: 4,
                    sh_entsize: 4,
                    ..Default::default()
                },
                &body,
            );
        }
        for (k, e) in carve.table.entries.iter().enumerate() {
            debug_assert_eq!(out.sh.len(), carve.shndx[k] as usize);
            let sh_link = match e.link.as_deref() {
                None => 0,
                Some(l) => section_index_by_name(l).ok_or_else(|| {
                    C5Error::hard(Code::OBJECT_FORMAT, format!(
                        "inline asm: section `{}` is ordered after `{l}`, which the object does not define",
                        e.name
                    ))
                })?,
            };
            let shdr = Elf64Shdr {
                sh_name: out.shstrtab_offs[out.named_names_start + k],
                sh_type: e.sh_type,
                sh_flags: e.flags,
                sh_link,
                sh_addralign: e.align,
                sh_entsize: e.entsize,
                ..Default::default()
            };
            if e.sh_type == SHT_NOBITS {
                out.place_nobits(shdr, e.bytes.len() as u64);
            } else {
                out.place(shdr, &e.bytes);
            }
        }
        for (k, e) in carve.table.entries.iter().enumerate() {
            if e.relas.is_empty() {
                continue;
            }
            let mut table: Vec<u8> = Vec::with_capacity(e.relas.len() * ELF64_RELA_SIZE);
            for r in &e.relas {
                Self::push_rela(&mut table, r.offset, r.sym, r.rtype, r.addend);
            }
            let name = out.shstrtab_offs[out.named_rela_names_start + out.named_rela_pos[k]];
            out.place_rela(class, name, &table, carve.shndx[k]);
            if e.group.is_some() {
                out.sh.last_mut().expect("placed").sh_flags |= SHF_GROUP;
            }
        }
        Ok(())
    }

    /// The tail sections, each a zero-filled array of 8-byte slots followed
    /// by the `.rela` that binds them, whose `sh_info` names the array.
    pub(super) fn emit_tail_sections(&mut self) {
        let class = self.class;
        let out = &mut self.out;
        for (k, s) in self.relocs.tail_sections.iter().enumerate() {
            let array_shndx = out.sh.len() as u32;
            let sh_link = if s.link == 0 {
                0
            } else {
                out.shndx.map(s.link)
            };
            out.place(
                Elf64Shdr {
                    sh_name: out.shstrtab_offs[out.tail_name_idx[k].0],
                    sh_type: s.sh_type,
                    sh_flags: s.flags,
                    sh_link,
                    sh_addralign: s.align,
                    sh_entsize: s.entsize,
                    ..Default::default()
                },
                &alloc::vec![0u8; s.count * 8],
            );
            let name = out.shstrtab_offs[out.tail_name_idx[k].1];
            out.place_rela(class, name, &s.rela, array_shndx);
        }
    }

    /// `.comment`: non-alloc, `SHF_MERGE | SHF_STRINGS` with a byte entsize,
    /// so a linker merging many badc objects folds identical lines into one
    /// copy.
    pub(super) fn emit_comment_section(&mut self) {
        let out = &mut self.out;
        if let Some(body) = out.comment.take() {
            out.place(
                Elf64Shdr {
                    sh_name: out.shstrtab_offs[out.comment_name_idx],
                    sh_type: SHT_PROGBITS,
                    sh_flags: SHF_MERGE | SHF_STRINGS,
                    sh_addralign: 1,
                    sh_entsize: 1,
                    ..Default::default()
                },
                &body,
            );
        }
    }

    /// `.symtab_shndx`: one word per symbol, linked to `.symtab`.
    pub(super) fn emit_symtab_shndx_section(&mut self) {
        let out = &mut self.out;
        if let Some(words) = out.symtab_shndx.take() {
            let sh_name = *out.shstrtab_offs.last().expect("named last");
            let sh_link = out.shndx.map(SHIDX_SYMTAB);
            out.place(
                Elf64Shdr {
                    sh_name,
                    sh_type: SHT_SYMTAB_SHNDX,
                    sh_link,
                    sh_addralign: 4,
                    sh_entsize: 4,
                    ..Default::default()
                },
                &words,
            );
        }
    }

    /// The section header table at the tail, then the file header over the
    /// placeholder reserved for it.
    pub(super) fn finish(self) -> Result<Vec<u8>, C5Error> {
        let class = self.class;
        let Output {
            shndx,
            count,
            mut bytes,
            mut sh,
            ..
        } = self.out;
        debug_assert_eq!(sh.len(), count);
        // Past the 16-bit fields, section 0 holds the count and the
        // `.shstrtab` index (ELF gABI, "ELF Header").
        let shstrndx = shndx.map(SHIDX_SHSTRTAB);
        if e_shstrndx_field(shstrndx) == SHN_XINDEX {
            sh[0].sh_link = shstrndx;
        }
        if e_shnum_field(count) == 0 {
            sh[0].sh_size = count as u64;
        }
        let shoff = round_up(bytes.len() as u64, class.addr_size());
        bytes.resize(shoff as usize, 0);
        for entry in &sh {
            write_shdr(class, entry, &mut bytes);
        }
        let mut e_ident = [0u8; 16];
        e_ident[0..4].copy_from_slice(b"\x7fELF");
        e_ident[4] = class.ei_class();
        e_ident[5] = ELF_DATA_LSB;
        e_ident[6] = ELF_VERSION_CURRENT;
        // An object holding a GNU extension binding or a retained section
        // takes `ELFOSABI_GNU`, as GNU as and LLVM's assembler give it.
        if self
            .syms
            .symbols
            .iter()
            .any(|s| s.st_info >> 4 == STB_GNU_UNIQUE)
            || sh.iter().any(|s| s.sh_flags & SHF_GNU_RETAIN != 0)
        {
            e_ident[7] = ELFOSABI_GNU;
        }
        let ehdr = Elf64Ehdr {
            e_ident,
            e_type: ET_REL,
            e_machine: e_machine_for(self.abi),
            e_version: ELF_VERSION_CURRENT as u32,
            e_entry: 0,
            e_phoff: 0,
            e_shoff: shoff,
            e_flags: 0,
            e_ehsize: class.ehdr_size() as u16,
            e_phentsize: 0,
            e_phnum: 0,
            e_shentsize: class.shdr_size() as u16,
            e_shnum: e_shnum_field(count),
            e_shstrndx: e_shstrndx_field(shstrndx),
        };
        let mut hdr_bytes: Vec<u8> = Vec::with_capacity(class.ehdr_size() as usize);
        write_ehdr(class, &ehdr, &mut hdr_bytes);
        bytes[..hdr_bytes.len()].copy_from_slice(&hdr_bytes);
        Ok(bytes)
    }
}
