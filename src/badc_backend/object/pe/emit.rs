//! Build the executable sections, debug records and PE image.

use super::{
    C5Error, CV_RSDS_HEADER_SIZE, Code, DEFAULT_STACK, FILE_ALIGNMENT, GuardTableSymbol,
    IMAGE_BASE, IMAGE_DEBUG_DIRECTORY_SIZE, IMAGE_DEBUG_TYPE_CODEVIEW,
    IMAGE_GUARD_CF_FUNCTION_TABLE_PRESENT, IMAGE_GUARD_CF_INSTRUMENTED, IMAGE_SCN_CNT_CODE,
    IMAGE_SCN_CNT_INITIALIZED_DATA, IMAGE_SCN_CNT_UNINITIALIZED_DATA, IMAGE_SCN_MEM_DISCARDABLE,
    IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_NOT_PAGED, IMAGE_SCN_MEM_READ, IMAGE_SCN_MEM_WRITE,
    IMAGE_SYMBOL_SIZE, IMAGE_TLS_DIRECTORY64_SIZE, Machine, NamedFamily, OPTIONAL64_HEADER_SIZE,
    OptionalHeaderInputs, PeWriter, SECTION_HEADER_SIZE, STB_LOCAL, STT_FUNC, SectionHeader,
    String, Tail, Vec, format, header_name, image, pad_to, patch_addr_load, patch_direct_call,
    patch_iat_data_load, patch_iat_lookup, patch_tls_index_lookup, round_up, runtime_symbol_offset,
    tls_directory_present, write_coff_header, write_dos_header_and_stub, write_optional_header,
    write_pe_signature, write_section_headers,
};

impl<'a> PeWriter<'a> {
    /// `.text`: the entry stub, an `int3` pad, `build.text`, with every
    /// fixup applied.
    pub(super) fn build_text(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let machine = self.machine;
        let l = &self.layout;
        let text_rva = l.text_rva;
        let prologue = self.text_prologue_len;
        let mut text: Vec<u8> = alloc::vec![0xCC; l.text_size as usize];
        let (stub_at, body_at) = (self.stub_at as usize, prologue as usize);
        text[stub_at..stub_at + self.stub.bytes.len()].copy_from_slice(&self.stub.bytes);
        text[body_at..body_at + build.text.len()].copy_from_slice(&build.text);
        if !build.rodata.abs64.is_empty() {
            return Err(Self::internal(String::from(
                "PE: absolute table slots reached a final-image build",
            )));
        }
        if let Some(call_off) = self.stub.direct_call_main_offset {
            patch_direct_call(
                machine,
                &mut text,
                self.stub_at + call_off,
                prologue + build.entry_offset as u32,
            )?;
        }
        for &(call_off, name) in &self.stub.direct_call_runtime {
            let target = runtime_symbol_offset(build, name)?;
            patch_direct_call(
                machine,
                &mut text,
                self.stub_at + call_off,
                prologue + target,
            )?;
        }
        for f in &build.got_fixups {
            let instr_off = (f.instr_offset as u32) + prologue;
            let target_rva = i64::from(l.idata.iat_rva_for_import[f.import_index]);
            if f.is_data_load && machine == Machine::X86_64 {
                crate::badc_codegen::require_whole_addr(f.part, "PE: IAT data load")?;
                patch_iat_data_load(machine, &mut text, instr_off, text_rva, target_rva)?;
            } else {
                patch_iat_lookup(machine, &mut text, instr_off, text_rva, target_rva, f.part)?;
            }
        }
        for f in &build.got_pcrel_fixups {
            let site = f.site_text_offset as usize + prologue as usize;
            let slot_rva = l.idata.iat_rva_for_import[f.import_index] as i64;
            let value = slot_rva + f.addend - (text_rva as i64 + site as i64);
            let (Ok(disp), Some(field)) = (i32::try_from(value), text.get_mut(site..site + 4))
            else {
                return Err(Self::internal(format!(
                    "PE: IAT slot field at .text+{site:#x} cannot take {value}"
                )));
            };
            field.copy_from_slice(&disp.to_le_bytes());
        }
        use crate::badc_codegen::ImageAddr;
        let names_got = |f: &crate::badc_codegen::ImageRelField| {
            f.to == ImageAddr::GotBase || f.from == ImageAddr::GotBase
        };
        if build
            .base_fixups
            .iter()
            .any(|f| f.base == ImageAddr::GotBase)
            || build.image_rel_fields.iter().any(names_got)
        {
            return Err(C5Error::hard(
                Code::OBJECT_FORMAT,
                "`_GLOBAL_OFFSET_TABLE_` names an ELF construct; a PE image has no GOT",
            ));
        }
        for f in &build.base_fixups {
            let instr_off = f.instr_offset as u32 + prologue;
            // `__ImageBase` is at RVA 0.
            let base = match f.base {
                ImageAddr::ImportSlot(i) => i64::from(l.idata.iat_rva_for_import[i]),
                _ => 0,
            };
            patch_addr_load(
                machine,
                &mut text,
                instr_off,
                text_rva,
                base + f.offset,
                f.part,
            )?;
        }
        for f in &build.image_rel_fields {
            let site = f.site_text_offset as usize + prologue as usize;
            let rva = |a: ImageAddr| match a {
                ImageAddr::Site => Some(text_rva as i64 + site as i64),
                ImageAddr::ImageBase => Some(0),
                ImageAddr::Text(off) => Some(i64::from(text_rva + prologue) + off as i64),
                ImageAddr::Data(off) => Some(i64::from(self.data_off_to_rva(off as u32))),
                ImageAddr::ImportSlot(i) => Some(i64::from(l.idata.iat_rva_for_import[i])),
                ImageAddr::GotBase | ImageAddr::Absolute(_) => None,
            };
            let (Some(to), Some(from)) = (rva(f.to), rva(f.from)) else {
                return Err(Self::internal(format!(
                    "PE: the field at .text+{site:#x} measures {:?} from {:?}, which have no \
                     image-relative address",
                    f.to, f.from
                )));
            };
            let value = to + f.addend - from;
            let width = f.width as usize;
            let fits = width == 8 || i32::try_from(value).is_ok() || u32::try_from(value).is_ok();
            let Some(field) = text.get_mut(site..site + width).filter(|_| fits) else {
                return Err(Self::internal(format!(
                    "PE: the image-relative field at .text+{site:#x} cannot take {value:#x}"
                )));
            };
            field.copy_from_slice(&value.to_le_bytes()[..width]);
        }
        for f in &build.data_fixups {
            let instr_off = (f.instr_offset as u32) + prologue;
            let target_rva = i64::from(self.data_off_to_rva(f.data_offset as u32)) + f.addend;
            patch_addr_load(machine, &mut text, instr_off, text_rva, target_rva, f.part)?;
        }
        for f in &build.func_fixups {
            let instr_off = (f.instr_offset as u32) + prologue;
            let target_rva =
                i64::from(text_rva + prologue + f.target_native_offset as u32) + f.addend;
            patch_addr_load(machine, &mut text, instr_off, text_rva, target_rva, f.part)?;
        }
        for r in &build.text_pcrel_relocs {
            let site = r.site_text_offset as usize + prologue as usize;
            let width = r.width as usize;
            if site + width > text.len() {
                return Err(Self::internal(format!(
                    "PE: text pcrel field {site:#x} past end of .text ({})",
                    text.len()
                )));
            }
            let site_rva = text_rva as i64 + site as i64;
            let value = self.anchored_rva(r.target_anchor, r.target_data_offset) - site_rva;
            if width == 8 {
                text[site..site + 8].copy_from_slice(&value.to_le_bytes());
            } else {
                let Ok(v) = i32::try_from(value) else {
                    return Err(super::super::image::out_of_reach(
                        "PE",
                        &format!("text pcrel field {site:#x}"),
                        value,
                    ));
                };
                text[site..site + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        for f in &l.text_abs_fields {
            let width = f.width as usize;
            if f.site_off + width > text.len() {
                return Err(Self::internal(format!(
                    "PE: text absolute field {:#x} past end of .text ({})",
                    f.site_off,
                    text.len()
                )));
            }
            let value = IMAGE_BASE as i64 + f.target_rva;
            if !f.check.admits(value, f.width) {
                return Err(C5Error::hard(
                    Code::RELOCATION,
                    format!(
                        "relocation truncated to fit: .text+{:#x} needs the absolute address {value:#x}, \
                     which does not fit a {width}-byte field",
                        f.site_off,
                    ),
                ));
            }
            text[f.site_off..f.site_off + width].copy_from_slice(&value.to_le_bytes()[..width]);
        }
        let jt_rva = l.rdata_rva + l.jt_base_in_rdata;
        for f in &build.rodata.addr_fixups {
            let instr_off = (f.code_offset as u32) + prologue;
            let target_rva = i64::from(jt_rva + f.rodata_offset as u32);
            patch_addr_load(machine, &mut text, instr_off, text_rva, target_rva, f.part)?;
        }
        let mut jt_bytes = build.rodata.bytes.clone();
        image::patch_jump_table(
            "PE",
            "rodata rel32",
            &mut jt_bytes,
            IMAGE_BASE + (text_rva + prologue) as u64,
            IMAGE_BASE + jt_rva as u64,
            &build.rodata.rel32,
        )?;
        if !build.tls_index_fixups.is_empty() {
            let tls_index_rva = self.tls_index_rva();
            for f in &build.tls_index_fixups {
                let instr_off = (f.instr_offset as u32) + prologue;
                patch_tls_index_lookup(
                    machine,
                    &mut text,
                    instr_off,
                    text_rva,
                    tls_index_rva.into(),
                )?;
            }
        }
        self.text_bytes = text;
        self.jt_bytes = jt_bytes;
        Ok(())
    }

    /// `AddressOfEntryPoint`: the entry stub, or the
    /// user's body when `--shared` output defines `DllMain` or a
    /// passthrough subsystem invokes the entry directly.
    pub(super) fn entry_rva(&self) -> Result<u32, C5Error> {
        let build = self.build;
        let l = &self.layout;
        if let Some(pc) = build.dllmain_pc.filter(|_| self.is_dll) {
            let off = build.pc_to_native.get(pc).copied().ok_or_else(|| {
                Self::internal(format!(
                    "PE writer: user-defined DllMain at ent_pc {pc} \
                     has no entry in pc_to_native -- the lowering \
                     dropped the function?"
                ))
            })?;
            Ok(l.text_rva + self.text_prologue_len + off as u32)
        } else if self.passthrough_entry {
            Ok(l.text_rva + self.text_prologue_len + build.entry_offset as u32)
        } else {
            Ok(l.text_rva + self.stub_at)
        }
    }

    /// The PDB of the image's DWARF and section table, when the build
    /// names one, and the debug directory's `RSDS` record naming it.
    pub(super) fn build_pdb(&mut self) -> Result<Option<Vec<u8>>, C5Error> {
        let Some(path) = self
            .build
            .pdb_path
            .as_deref()
            .filter(|_| cfg!(feature = "debuginfo"))
        else {
            return Ok(None);
        };
        let mut raw = Vec::new();
        write_section_headers(&mut raw, &self.section_headers()?);
        let blob = |name: &str| {
            (self.layout.dwarf_blobs.iter())
                .find(|(n, _)| n == name)
                .map_or(&[][..], |(_, b)| b.as_slice())
        };
        let dwarf = super::super::dwarf_read::Sections {
            info: blob(".debug_info"),
            abbrev: blob(".debug_abbrev"),
            str: blob(".debug_str"),
            line: blob(".debug_line"),
            line_str: blob(".debug_line_str"),
        };
        let info = super::super::dwarf_read::read(&dwarf, self.machine);
        let image = super::super::pdb::Image {
            machine: self.machine,
            image_base: IMAGE_BASE,
            sections: raw.as_chunks::<SECTION_HEADER_SIZE>().0.to_vec(),
            publics: self.publics(&info),
        };
        let pdb = super::super::pdb::write(&info, &image);
        let l = &mut self.layout;
        let record_at = l.debug_dir_base_in_rdata + IMAGE_DEBUG_DIRECTORY_SIZE as u32;
        let mut d = Vec::with_capacity(l.debug_dir.len());
        for field in [0, 0, 0, IMAGE_DEBUG_TYPE_CODEVIEW] {
            d.extend_from_slice(&u32::to_le_bytes(field));
        }
        d.extend_from_slice(&((CV_RSDS_HEADER_SIZE + path.len() + 1) as u32).to_le_bytes());
        d.extend_from_slice(&(l.rdata_rva + record_at).to_le_bytes());
        d.extend_from_slice(&(l.rdata_file_off + record_at).to_le_bytes());
        d.extend_from_slice(b"RSDS");
        d.extend_from_slice(&pdb.guid);
        d.extend_from_slice(&pdb.age.to_le_bytes());
        d.extend_from_slice(path.as_bytes());
        d.push(0);
        l.debug_dir = d;
        Ok(Some(pdb.bytes))
    }

    /// The image's global symbols at their addresses; an image the link
    /// gave no symbol table takes the external definitions `info` names.
    fn publics(
        &self,
        info: &super::super::debug_model::DebugInfo,
    ) -> Vec<super::super::pdb::Public> {
        use super::super::pdb::Public;
        use crate::badc_codegen::SymbolPlace;
        let build = self.build;
        if build.image_symbols.is_empty() {
            let units = info.units.iter();
            let functions = (units.clone().flat_map(|u| &u.functions)).filter(|f| f.external);
            let globals = units.flat_map(|u| &u.globals).filter(|g| g.external);
            return (functions.map(|f| (&f.name, f.low, true)))
                .chain(globals.map(|g| (&g.name, g.address, false)))
                .map(|(name, va, function)| Public {
                    name: name.clone(),
                    va,
                    function,
                })
                .collect();
        }
        let text = IMAGE_BASE + u64::from(self.text_body_rva());
        let data = |off: u64| IMAGE_BASE + u64::from(self.data_off_to_rva(off as u32));
        (build.image_symbols.iter())
            .filter(|s| s.info >> 4 != STB_LOCAL && !s.name.is_empty())
            .filter_map(|s| {
                let va = match s.place {
                    SymbolPlace::Text(o) => text + o,
                    SymbolPlace::Data(o) => data(o),
                    SymbolPlace::Bss(o) => data(build.data.len() as u64 + o),
                    SymbolPlace::Tls(_) | SymbolPlace::Abs(_) => return None,
                };
                Some(Public {
                    name: s.name.clone(),
                    va,
                    function: s.info & 0xf == STT_FUNC,
                })
            })
            .collect()
    }

    /// The DOS header and stub, the PE signature, the COFF and optional
    /// headers, and the section table, whose length is checked against the
    /// plan the header size and the COFF count were computed from.
    pub(super) fn emit_headers(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let entry_rva = self.entry_rva()?;
        let mut out: Vec<u8> = Vec::with_capacity(l.total_file_size);
        write_dos_header_and_stub(&mut out);
        write_pe_signature(&mut out);
        write_coff_header(
            &mut out,
            OPTIONAL64_HEADER_SIZE,
            self.machine,
            l.plan.count(),
            l.coff_symtab_file_off,
            (l.coff_symbols.len() as u32) / IMAGE_SYMBOL_SIZE,
            l.coff_strtab_file_off,
            self.is_dll,
        );
        let (tls_table_rva, tls_table_size) = match self.tls_directory_rva() {
            Some(rva) => (rva, IMAGE_TLS_DIRECTORY64_SIZE),
            None => (0, 0),
        };
        let debug_dir = if l.debug_dir.is_empty() {
            (0, 0)
        } else {
            let rva = l.rdata_rva + l.debug_dir_base_in_rdata;
            (rva, IMAGE_DEBUG_DIRECTORY_SIZE as u32)
        };
        let reloc_size = l.reloc_bytes.len() as u32;
        // The directory's size is the structure's own first field, as
        // link.exe and lld-link take it.
        let load_config = match build.init_fini_arrays.load_config {
            Some(off) => {
                let at = off as usize;
                let size = (build.data.get(at..at + 4))
                    .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
                match size {
                    Some(size) if at + size as usize <= build.data.len() => {
                        (self.data_off_to_rva(off as u32), size)
                    }
                    _ => {
                        return Err(C5Error::hard(
                            Code::MALFORMED_INPUT,
                            String::from("PE: `_load_config_used` states a size past its data"),
                        ));
                    }
                }
            }
            None => (0, 0),
        };
        write_optional_header(
            &mut out,
            OptionalHeaderInputs {
                entry_rva,
                base_of_code: l.text_rva,
                section_alignment: l.section_align,
                size_of_code: l.text_size,
                size_of_initialized_data: l.idata.bytes.len() as u32
                    + l.rdata_size
                    + l.data_size
                    + reloc_size,
                size_of_image: l.image_size,
                size_of_headers: l.headers_size,
                import_table_rva: l.idata.import_directory_rva,
                import_table_size: l.idata.import_directory_size,
                exception_table_rva: l.pdata_rva,
                exception_table_size: l.pdata_bytes.len() as u32,
                base_reloc_rva: l.reloc_rva,
                base_reloc_size: reloc_size,
                iat_rva: l.idata.iat_rva_base,
                iat_size: l.idata.iat_size,
                delay_import: (build.delay_import_table).map_or((0, 0), |(off, size)| {
                    (self.data_off_to_rva(off as u32), size as u32)
                }),
                tls_table_rva,
                tls_table_size,
                load_config,
                export_table_rva: l.edata_rva,
                export_table_size: l.edata_bytes.len() as u32,
                resource_table_rva: l.rsrc_rva,
                resource_table_size: l.rsrc_bytes.len() as u32,
                stack: build.pe.stack.unwrap_or(DEFAULT_STACK),
                force_integrity: build.pe.force_integrity,
                guard_cf: build.pe.guard_cf,
                debug_rva: debug_dir.0,
                debug_size: debug_dir.1,
                subsystem: self.subsystem,
            },
        );
        write_section_headers(&mut out, &self.section_headers()?);
        self.out = out;
        Ok(())
    }

    /// `IMAGE_SCN_MEM_NOT_PAGED` for a section of a driver named `name`:
    /// every resident section but a `PAGE*` one, as `link.exe /DRIVER` marks
    /// them; it marks none of a native application's.
    fn resident(&self, name: &[u8]) -> u32 {
        if self.driver && !name.starts_with(b"PAGE") {
            IMAGE_SCN_MEM_NOT_PAGED
        } else {
            0
        }
    }

    /// One header per section, in the plan's order.
    fn section_headers(&self) -> Result<Vec<SectionHeader>, C5Error> {
        let l = &self.layout;
        let reloc_size = l.reloc_bytes.len() as u32;
        let mut sections: Vec<SectionHeader> = Vec::with_capacity(l.plan.count());
        let ro = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ | self.resident(b".rdata");
        // The named code sections open the text bytes, each from a section
        // boundary; `.text` takes the rest from the next one.
        let code = |name: &[u8]| {
            IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ | self.resident(name)
        };
        let named_code = (self.build.named_code_sections.iter()).filter(|n| n.size > 0);
        for n in named_code.clone() {
            sections.push(SectionHeader {
                name: header_name(&n.name),
                virtual_size: n.size as u32,
                virtual_address: l.text_rva + n.offset as u32,
                size_of_raw_data: round_up(n.size as u32, FILE_ALIGNMENT),
                pointer_to_raw_data: l.text_file_off + n.offset as u32,
                characteristics: code(n.name.as_bytes()),
            });
        }
        let text_at = (named_code.map(|n| (n.offset + n.size) as u32).max())
            .map_or(0, |end| round_up(end, l.section_align));
        sections.push(SectionHeader {
            name: *b".text\0\0\0",
            virtual_size: l.text_size - text_at,
            virtual_address: l.text_rva + text_at,
            size_of_raw_data: l.text_raw_size - text_at,
            pointer_to_raw_data: l.text_file_off + text_at,
            characteristics: code(b".text"),
        });
        sections.push(SectionHeader {
            name: *b".pdata\0\0",
            virtual_size: l.pdata_bytes.len() as u32,
            virtual_address: l.pdata_rva,
            size_of_raw_data: l.pdata_raw_size,
            pointer_to_raw_data: l.pdata_file_off,
            characteristics: ro,
        });
        // The loaders write the IAT while they bind the image and protect it
        // afterwards, so it is read-only, as in link.exe's `.rdata`.
        sections.push(SectionHeader {
            name: *b".idata\0\0",
            virtual_size: l.idata.bytes.len() as u32,
            virtual_address: l.idata_rva,
            size_of_raw_data: l.idata_raw_size,
            pointer_to_raw_data: l.idata_file_off,
            characteristics: ro,
        });
        if l.rdata_present {
            sections.push(SectionHeader {
                name: *b".rdata\0\0",
                virtual_size: l.rdata_size,
                virtual_address: l.rdata_rva,
                size_of_raw_data: l.rdata_raw_size,
                pointer_to_raw_data: l.rdata_file_off,
                characteristics: ro,
            });
        }
        if l.data_present {
            sections.push(SectionHeader {
                name: *b".data\0\0\0",
                virtual_size: l.data_vsize,
                virtual_address: l.data_rva,
                size_of_raw_data: l.data_raw_size,
                pointer_to_raw_data: l.data_file_off,
                characteristics: IMAGE_SCN_CNT_INITIALIZED_DATA
                    | IMAGE_SCN_MEM_READ
                    | IMAGE_SCN_MEM_WRITE
                    | self.resident(b".data"),
            });
        }
        // Read-only families keep `.rdata`'s protection, the writable ones
        // `.data`'s.
        for n in l.named_out.iter().filter(|n| n.size > 0) {
            let (name, bytes) = (header_name(n.name), n.name.as_bytes());
            let writable = matches!(n.family, NamedFamily::Data | NamedFamily::Bss);
            let zerofill = n.family == NamedFamily::Bss;
            sections.push(SectionHeader {
                name,
                virtual_size: n.size,
                virtual_address: n.rva,
                size_of_raw_data: n.raw_size,
                pointer_to_raw_data: n.file_off,
                characteristics: if zerofill {
                    IMAGE_SCN_CNT_UNINITIALIZED_DATA
                } else {
                    IMAGE_SCN_CNT_INITIALIZED_DATA
                } | IMAGE_SCN_MEM_READ
                    | if writable { IMAGE_SCN_MEM_WRITE } else { 0 }
                    | self.resident(bytes),
            });
        }
        if l.reloc_present {
            sections.push(SectionHeader {
                name: *b".reloc\0\0",
                virtual_size: reloc_size,
                virtual_address: l.reloc_rva,
                size_of_raw_data: l.reloc_raw_size,
                pointer_to_raw_data: l.reloc_file_off,
                characteristics: IMAGE_SCN_CNT_INITIALIZED_DATA
                    | IMAGE_SCN_MEM_READ
                    | IMAGE_SCN_MEM_DISCARDABLE,
            });
        }
        if l.edata_present {
            sections.push(SectionHeader {
                name: *b".edata\0\0",
                virtual_size: l.edata_bytes.len() as u32,
                virtual_address: l.edata_rva,
                size_of_raw_data: l.edata_raw_size,
                pointer_to_raw_data: l.edata_file_off,
                characteristics: ro,
            });
        }
        if l.plan.rsrc {
            sections.push(SectionHeader {
                name: *b".rsrc\0\0\0",
                virtual_size: l.rsrc_bytes.len() as u32,
                virtual_address: l.rsrc_rva,
                size_of_raw_data: l.rsrc_raw_size,
                pointer_to_raw_data: l.rsrc_file_off,
                characteristics: ro,
            });
        }
        for slot in &l.dwarf_sections {
            sections.push(SectionHeader {
                name: slot.name,
                virtual_size: slot.bytes.len() as u32,
                virtual_address: slot.rva,
                size_of_raw_data: round_up(slot.bytes.len() as u32, FILE_ALIGNMENT),
                pointer_to_raw_data: slot.file_off,
                characteristics: IMAGE_SCN_CNT_INITIALIZED_DATA
                    | IMAGE_SCN_MEM_READ
                    | IMAGE_SCN_MEM_DISCARDABLE,
            });
        }
        if sections.len() != l.plan.count() {
            return Err(Self::internal(format!(
                "PE: emitted {} section headers, layout reserved {}",
                sections.len(),
                l.plan.count()
            )));
        }
        Ok(sections)
    }

    /// Every section body at its file offset.
    fn bake_data_image(&self) -> Result<Vec<u8>, C5Error> {
        image::bake_data_relocs(
            "PE",
            "the relocated data span",
            self.build,
            self.layout.ro_len as u64,
            IMAGE_BASE + self.text_body_rva() as u64,
            Some(IMAGE_BASE),
            &|off| IMAGE_BASE + self.data_off_to_rva(off as u32) as u64,
        )
    }

    pub(super) fn emit_sections(mut self) -> Result<Vec<u8>, C5Error> {
        let build = self.build;
        let mut data = self.bake_data_image()?;
        let l = &self.layout;
        let ro_len = l.ro_len;
        if let Some(off) = build.init_fini_arrays.tls_directory {
            let at = off as usize - ro_len as usize;
            data[at..at + IMAGE_TLS_DIRECTORY64_SIZE as usize]
                .copy_from_slice(&self.tls_directory());
        }
        for s in (build.guard_cf.iter()).flat_map(|g| &g.slots) {
            let value = match s.symbol {
                GuardTableSymbol::FidsTable => {
                    IMAGE_BASE + (l.rdata_rva + l.guard_base_in_rdata) as u64
                }
                GuardTableSymbol::FidsCount => l.guard_table.len() as u64 / 4,
                GuardTableSymbol::Flags => {
                    IMAGE_GUARD_CF_INSTRUMENTED | IMAGE_GUARD_CF_FUNCTION_TABLE_PRESENT
                }
            };
            let at = (s.data_offset as usize).checked_sub(ro_len as usize);
            let Some(field) = at.and_then(|at| data.get_mut(at..at + 8)) else {
                return Err(Self::internal(format!(
                    "PE: guard slot at data offset {:#x} is outside the relocated data",
                    s.data_offset
                )));
            };
            field.copy_from_slice(&value.wrapping_add(s.addend as u64).to_le_bytes());
        }
        let mut out = core::mem::take(&mut self.out);
        pad_to(&mut out, l.text_file_off as usize)?;
        out.extend_from_slice(&self.text_bytes);
        pad_to(&mut out, (l.text_file_off + l.text_raw_size) as usize)?;
        let at = out.len();
        out.extend_from_slice(&l.pdata_bytes);
        for &(slot, off) in &l.pdata_info_slots {
            let rva = self.data_off_to_rva(off as u32);
            out[at + slot..at + slot + 4].copy_from_slice(&rva.to_le_bytes());
        }
        let xdata_rva = l.rdata_rva + l.xdata_base_in_rdata;
        for &slot in &l.pdata_xdata_slots {
            let field = &mut out[at + slot..at + slot + 4];
            let rva = xdata_rva + u32::from_le_bytes(field[..].try_into().unwrap());
            field.copy_from_slice(&rva.to_le_bytes());
        }
        pad_to(&mut out, (l.pdata_file_off + l.pdata_raw_size) as usize)?;
        out.extend_from_slice(&l.idata.bytes);
        pad_to(&mut out, (l.idata_file_off + l.idata_raw_size) as usize)?;
        // A tail's bytes out of `bytes`, which holds its family's first byte at `base`.
        let tail = |out: &mut Vec<u8>, t: Tail, section: u32, bytes: &[u8], base: u32| {
            pad_to(out, (section + t.at) as usize)?;
            let from = (base + t.start) as usize;
            out.extend_from_slice(&bytes[from..from + t.len as usize]);
            Ok::<(), C5Error>(())
        };
        if l.rdata_present {
            out.extend_from_slice(&build.data[..l.ro_head as usize]);
            tail(&mut out, l.ro_tail, l.rdata_file_off, &build.data, 0)?;
            pad_to(
                &mut out,
                (l.rdata_file_off + l.relro_base_in_rdata) as usize,
            )?;
            out.extend_from_slice(&data[..l.relro_head_len as usize]);
            tail(&mut out, l.relro_tail, l.rdata_file_off, &data, 0)?;
            pad_to(&mut out, (l.rdata_file_off + l.jt_base_in_rdata) as usize)?;
            out.extend_from_slice(&self.jt_bytes);
            pad_to(
                &mut out,
                (l.rdata_file_off + l.xdata_base_in_rdata) as usize,
            )?;
            out.extend_from_slice(&l.xdata);
            pad_to(
                &mut out,
                (l.rdata_file_off + l.marker_base_in_rdata) as usize,
            )?;
            out.extend_from_slice(&l.provenance);
            if !l.debug_dir.is_empty() {
                let at = l.rdata_file_off + l.debug_dir_base_in_rdata;
                pad_to(&mut out, at as usize)?;
                out.extend_from_slice(&l.debug_dir);
            }
            if !l.guard_table.is_empty() {
                let at = l.rdata_file_off + l.guard_base_in_rdata;
                pad_to(&mut out, at as usize)?;
                out.extend_from_slice(&l.guard_table);
            }
            pad_to(&mut out, (l.rdata_file_off + l.rdata_raw_size) as usize)?;
        }
        if l.data_present {
            let head = (l.relro_size + l.data_head_len) as usize;
            out.extend_from_slice(&data[l.relro_size as usize..head]);
            tail(&mut out, l.data_tail, l.data_file_off, &data, l.relro_size)?;
            if tls_directory_present(build) {
                pad_to(
                    &mut out,
                    (l.data_file_off + l.tls.tls_index_offset_in_data) as usize,
                )?;
                out.extend_from_slice(&[0u8; 4]);
                if build.init_fini_arrays.tls_directory.is_none() {
                    pad_to(
                        &mut out,
                        (l.data_file_off + l.tls.directory_offset_in_data) as usize,
                    )?;
                    out.extend_from_slice(&self.tls_directory());
                }
                pad_to(
                    &mut out,
                    (l.data_file_off + l.tls.tls_init_offset_in_data) as usize,
                )?;
                let tls = image::bake_tls_template(
                    "PE",
                    "the TLS template",
                    &build.tls_data,
                    &l.tls_sites,
                )?;
                out.extend_from_slice(&tls);
                out.resize(out.len() + build.tls_zero_fill_len, 0);
            }
        }
        for n in &l.named_out {
            if n.raw_size == 0 {
                continue;
            }
            pad_to(&mut out, n.file_off as usize)?;
            let (start, end) = (n.start as usize, (n.start + n.size) as usize);
            if n.family == NamedFamily::RoData {
                out.extend_from_slice(&build.data[start..end]);
            } else {
                let base = ro_len as usize;
                out.extend_from_slice(&data[start - base..end - base]);
            }
            pad_to(&mut out, (n.file_off + n.raw_size) as usize)?;
        }
        if l.reloc_present {
            pad_to(&mut out, l.reloc_file_off as usize)?;
            out.extend_from_slice(&l.reloc_bytes);
        }
        if l.edata_present {
            pad_to(&mut out, l.edata_file_off as usize)?;
            out.extend_from_slice(&l.edata_bytes);
        }
        if l.plan.rsrc {
            pad_to(&mut out, l.rsrc_file_off as usize)?;
            out.extend_from_slice(&l.rsrc_bytes);
        }
        for slot in &l.dwarf_sections {
            pad_to(&mut out, slot.file_off as usize)?;
            out.extend_from_slice(&slot.bytes);
        }
        if !l.coff_symbols.is_empty() {
            pad_to(&mut out, l.coff_symtab_file_off as usize)?;
            out.extend_from_slice(&l.coff_symbols);
        }
        if !l.coff_strtab.is_empty() {
            pad_to(&mut out, l.coff_strtab_file_off as usize)?;
            out.extend_from_slice(&l.coff_strtab);
        }
        pad_to(&mut out, l.total_file_size)?;
        if out.len() != l.total_file_size {
            return Err(Self::internal(format!(
                "PE layout drift: emitted {:#x} bytes, layout computed {:#x}",
                out.len(),
                l.total_file_size,
            )));
        }
        Ok(out)
    }
}
