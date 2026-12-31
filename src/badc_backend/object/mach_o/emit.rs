//! Construct load commands and write the Mach-O segments.

use super::{
    C5Error, CPU_SUBTYPE_ARM64_ALL, CPU_TYPE_ARM64, Code, MACH_HEADER_64_SIZE, MH_BUNDLE,
    MH_DYLDLINK, MH_DYLIB, MH_EXECUTE, MH_HAS_TLV_DESCRIPTORS, MH_MAGIC_64, MH_PIE, MH_TWOLEVEL,
    MachHeader64, MachOWriter, NamedFamily, PAGEZERO_VMSIZE, S_EH_FRAME_FLAGS, S_INIT_FUNC_OFFSETS,
    SectionPlacement, SegmentPlacement, String, TlvSections, VM_PROT_READ, Vec, apply_data_fixups,
    apply_func_fixups, apply_got_fixups, apply_macho_tlv_fixups, code_signature,
    code_signature_command, dyld_info_only, dysymtab_command, format, image, main_command,
    patch_adrp_add, segment_data, segment_data_const, segment_no_sections, segment_text,
    signature_ident, symtab_command, write_struct,
};

impl<'a> MachOWriter<'a> {
    /// The segment commands, in file order.
    fn segment_commands(&self) -> Vec<Vec<u8>> {
        let build = self.build;
        let l = &self.layout;
        let le = &self.linkedit;
        let c = &self.commands;
        let named_const_out = self.named_in(NamedFamily::Const);
        let named_data_const_out = self.named_in(NamedFamily::DataConst);
        let named_data_out = self.named_in(NamedFamily::Data);
        let named_bss_out = self.named_in(NamedFamily::Bss);
        let place = |vmaddr, vmsize, fileoff, filesize| SegmentPlacement {
            vmaddr,
            vmsize,
            fileoff,
            filesize,
        };
        let section = |addr, size, offset: u64| SectionPlacement {
            addr,
            size,
            offset: offset as u32,
        };
        let mut lcs: Vec<Vec<u8>> = Vec::new();
        if l.pagezero {
            lcs.push(segment_no_sections(
                "__PAGEZERO",
                place(0, PAGEZERO_VMSIZE, 0, 0),
                0,
            ));
        }
        let text_opt = |off, size| (size > 0).then(|| section(l.text_base() + off, size, off));
        let text_segment = segment_text(
            place(l.text_base(), l.text_filesize, 0, l.text_filesize),
            &self.named_in(NamedFamily::Code),
            section(
                l.code_vmaddr_base() + l.code_head,
                build.text.len() as u64 - l.code_head,
                l.entry_file_offset + l.code_head,
            ),
            section(l.const_vmaddr(), l.const_size, l.const_fileoff),
            l.ro_align.trailing_zeros(),
            &named_const_out,
            &[
                (
                    "__unwind_info",
                    text_opt(l.unwind_fileoff, l.unwind_size),
                    2,
                    0,
                ),
                (
                    "__eh_frame",
                    text_opt(l.eh_frame_fileoff, l.eh_frame_size),
                    3,
                    S_EH_FRAME_FLAGS,
                ),
                (
                    "__init_offsets",
                    text_opt(l.init_offsets_fileoff, l.init_offsets_size),
                    2,
                    S_INIT_FUNC_OFFSETS,
                ),
            ],
        );
        debug_assert_eq!(text_segment.len() as u64, c.text_seg_size);
        lcs.push(text_segment);
        if l.data_const_present {
            let s = segment_data_const(
                place(
                    l.data_const_vmaddr(),
                    l.data_const_size,
                    l.data_const_fileoff,
                    l.data_const_size,
                ),
                l.relro_head_len,
                l.data_align.trailing_zeros(),
                &named_data_const_out,
            );
            debug_assert_eq!(s.len() as u64, c.data_const_seg_size);
            lcs.push(s);
        }
        let tlv = self.tls_present.then(|| TlvSections {
            vars: section(
                l.thread_vars_vmaddr(),
                l.thread_vars_size,
                l.thread_vars_fileoff(),
            ),
            storage: section(
                l.thread_storage_vmaddr(),
                l.thread_storage_size,
                l.thread_storage_fileoff(),
            ),
            storage_align: l.thread_storage_align.trailing_zeros(),
            init_size: l.thread_storage_init,
        });
        let data_segment = segment_data(
            place(
                l.data_vmaddr(),
                l.data_vmsize,
                l.data_fileoff,
                l.data_filesize,
            ),
            section(l.data_vmaddr(), l.got_size, l.data_fileoff),
            section(
                l.data_section_vmaddr(),
                l.data_head_len,
                l.data_section_fileoff(),
            ),
            l.data_align.trailing_zeros(),
            tlv,
            l.has_bss_section
                .then_some((l.bss_base_vmaddr, l.bss_head_len)),
            &named_data_out,
            &named_bss_out,
        );
        debug_assert_eq!(data_segment.len() as u64, c.data_seg_size);
        lcs.push(data_segment);
        lcs.push(segment_no_sections(
            "__LINKEDIT",
            place(
                le.linkedit_vmaddr,
                le.linkedit_vmsize,
                le.linkedit_fileoff,
                le.linkedit_filesize,
            ),
            VM_PROT_READ,
        ));
        lcs
    }

    /// The load commands, in Apple's order: segments first, then the
    /// dyld_info family, the symbol tables, the dylinker, the dylibs, the
    /// build version, the UUID, and `LC_MAIN` (or `LC_ID_DYLIB` for a
    /// shared library).
    pub(super) fn build_load_commands(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let le = &self.linkedit;
        let c = &self.commands;
        let mut lcs = self.segment_commands();
        lcs.push(dyld_info_only(
            le.rebase_off as u32,
            le.rebase_ops.len() as u32,
            le.bind_off as u32,
            le.bind_ops.len() as u32,
            0,
            0,
            0,
            0,
            le.export_off as u32,
            le.export_trie.len() as u32,
        ));
        lcs.push(symtab_command(
            le.symoff as u32,
            le.symbol_count as u32,
            le.stroff as u32,
            le.strtab.len() as u32,
        ));
        lcs.push(dysymtab_command(
            le.n_locals as u32,
            le.n_exports as u32,
            le.n_undef as u32,
        ));
        if !c.dylinker.is_empty() {
            lcs.push(c.dylinker.clone());
        }
        lcs.extend(c.dylib_lcs.iter().chain(&c.rpath_lcs).cloned());
        lcs.push(c.build_version.clone());
        lcs.push(c.uuid.clone());
        match &c.id_dylib {
            Some(lc) => lcs.push(lc.clone()),
            // A bundle names itself by its path and enters nowhere.
            None if self.is_dylib => {}
            None => {
                let entry_native = self.c5_entry.unwrap_or(build.entry_offset as u64);
                let entry = l.entry_file_offset + entry_native;
                lcs.push(main_command(entry, build.mach_o.stack_size));
            }
        }
        lcs.push(code_signature_command(le.signature_off, le.signature_size));
        self.lcs = lcs;
        Ok(())
    }

    /// `mach_header_64` and the load-command stream, padded out to the code
    /// so `codesign` can insert `LC_CODE_SIGNATURE` in place.
    pub(super) fn emit_header_and_commands(&mut self) {
        let build = self.build;
        let l = &self.layout;
        let le = &self.linkedit;
        let total_filesize = le.linkedit_fileoff + le.linkedit_filesize;
        let mut out: Vec<u8> = Vec::with_capacity(total_filesize as usize);
        let ncmds: u32 = self.lcs.len() as u32;
        // ASLR applies to an executable; a library loads where dyld puts it.
        let mut header_flags = MH_DYLDLINK;
        if !self.is_dylib {
            header_flags |= MH_PIE;
        }
        if !build.mach_o.flat_namespace {
            header_flags |= MH_TWOLEVEL;
        }
        if self.tls_present {
            header_flags |= MH_HAS_TLV_DESCRIPTORS;
        }
        write_struct(
            &mut out,
            &MachHeader64 {
                magic: MH_MAGIC_64,
                cputype: CPU_TYPE_ARM64,
                cpusubtype: CPU_SUBTYPE_ARM64_ALL,
                filetype: match (self.is_dylib, build.mach_o.bundle) {
                    (false, _) => MH_EXECUTE,
                    (true, false) => MH_DYLIB,
                    (true, true) => MH_BUNDLE,
                },
                ncmds,
                sizeofcmds: self.commands.sizeofcmds as u32,
                flags: header_flags,
                reserved: 0,
            },
        );
        debug_assert_eq!(out.len(), MACH_HEADER_64_SIZE);
        for lc in &self.lcs {
            out.extend_from_slice(lc);
        }
        debug_assert_eq!(out.len() as u64, l.header_plus_lcs);
        out.resize(out.len() + l.lc_pad_bytes, 0);
        debug_assert_eq!(out.len() as u64, l.entry_file_offset);
        self.out = out;
    }

    /// `__TEXT`: the code with its GOT, data, function-pointer, table and
    /// TLV descriptor references patched against the settled addresses,
    /// then `__const` (the read-only prefix verbatim, the fingerprint, the
    /// switch-table blob with each entry as the `target - table_base`
    /// difference) and the read-only named run, page-padded.
    pub(super) fn emit_text_segment(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let code_file_offset = self.out.len();
        let code_vmaddr_base = l.code_vmaddr_base();
        let const_vmaddr = l.const_vmaddr();
        let out = &mut self.out;
        out.extend_from_slice(&build.text);
        apply_got_fixups(
            out,
            code_file_offset,
            code_vmaddr_base,
            l.data_vmaddr(),
            &build.got_fixups,
        )?;
        let slot_base = |f: &crate::badc_codegen::BaseFixup| {
            matches!(f.base, crate::badc_codegen::ImageAddr::ImportSlot(_))
        };
        if build.base_fixups.iter().any(slot_base) {
            return Err(C5Error::hard(
                Code::OBJECT_FORMAT,
                "an `add` takes the address of an import's slot by its `__imp_` name, which \
                 a Mach-O image does not place where a reference can name it",
            ));
        }
        let got_base = |f: &crate::badc_codegen::BaseFixup| {
            !matches!(f.base, crate::badc_codegen::ImageAddr::ImageBase)
        };
        if build.base_fixups.iter().any(got_base) || !build.image_rel_fields.is_empty() {
            return Err(C5Error::hard(
                Code::OBJECT_FORMAT,
                "`_GLOBAL_OFFSET_TABLE_` names an ELF construct; a Mach-O image has none",
            ));
        }
        // The image base is the Mach-O header, at the start of `__TEXT`.
        for f in &build.base_fixups {
            let header = l.text_base().wrapping_add_signed(f.offset);
            let at = f.instr_offset;
            patch_adrp_add(
                out,
                code_file_offset,
                code_vmaddr_base,
                at,
                header,
                f.part,
                "header",
            )?;
        }
        if !build.got_pcrel_fixups.is_empty() {
            return Err(C5Error::internal(String::from(
                "Mach-O: an x86-64 GOT slot field reached the arm64 writer",
            )));
        }
        apply_data_fixups(
            out,
            code_file_offset,
            code_vmaddr_base,
            &|off| l.data_off_to_vaddr(off),
            &build.data_fixups,
        )?;
        apply_func_fixups(out, code_file_offset, code_vmaddr_base, &build.func_fixups)?;
        for fx in &build.rodata.addr_fixups {
            patch_adrp_add(
                out,
                code_file_offset,
                code_vmaddr_base,
                fx.code_offset,
                const_vmaddr + l.jt_off + fx.rodata_offset,
                fx.part,
                "table fixup",
            )?;
        }
        apply_macho_tlv_fixups(
            out,
            code_file_offset,
            code_vmaddr_base,
            l.thread_vars_vmaddr(),
            &build.macho_tlv_fixups,
        )?;
        // A pc-relative word in `__text` naming data holds the distance,
        // which a slide keeps.
        for r in &build.text_pcrel_relocs {
            let target = l
                .data_off_to_vaddr(r.target_anchor)
                .wrapping_add(r.target_data_offset.wrapping_sub(r.target_anchor));
            let value = target as i64 - (code_vmaddr_base + r.site_text_offset) as i64;
            let at = code_file_offset + r.site_text_offset as usize;
            let bytes = value.to_le_bytes();
            let width = r.width as usize;
            let fits = width == 8 || i32::try_from(value).is_ok();
            let Some(field) = out.get_mut(at..at + width).filter(|_| fits) else {
                return Err(Self::internal(format!(
                    "Mach-O: text pcrel field at __text+{:#x} cannot take {value:#x}",
                    r.site_text_offset
                )));
            };
            field.copy_from_slice(&bytes[..width]);
        }
        out.resize(l.const_fileoff as usize, 0);
        out.extend_from_slice(&build.data[..l.ro_head as usize]);
        out.resize((l.const_fileoff + l.const_marker_off) as usize, 0);
        out.extend_from_slice(&l.provenance);
        if l.jt_len > 0 {
            out.resize((l.const_fileoff + l.jt_off) as usize, 0);
            out.extend_from_slice(&build.rodata.bytes);
            let jt_start = (l.const_fileoff + l.jt_off) as usize;
            image::patch_jump_table(
                "Mach-O",
                "table",
                &mut out[jt_start..],
                code_vmaddr_base,
                const_vmaddr + l.jt_off,
                &build.rodata.rel32,
            )?;
        }
        if l.named_ro_size > 0 {
            out.resize((l.const_fileoff + l.ro_head + l.named_ro_shift) as usize, 0);
            out.extend_from_slice(&build.data[l.ro_head as usize..l.ro_len as usize]);
        }
        if l.unwind_size > 0 {
            out.resize(l.unwind_fileoff as usize, 0);
            out.extend_from_slice(&self.unwind.unwind_info(l, build.text.len() as u64));
        }
        if l.eh_frame_size > 0 {
            out.resize(l.eh_frame_fileoff as usize, 0);
            out.extend_from_slice(&self.unwind.eh_frame_at(l, build)?);
        }
        if l.init_offsets_size > 0 {
            out.resize(l.init_offsets_fileoff as usize, 0);
            for &func_off in &self.init_func_offsets {
                let rel = l
                    .entry_file_offset
                    .checked_add(func_off)
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| {
                        C5Error::hard(
                            Code::LIMIT,
                            format!(
                                "the initializer at {func_off:#x} lies past the 4 GiB an \
                                 `__init_offsets` entry reaches"
                            ),
                        )
                    })?;
                out.extend_from_slice(&rel.to_le_bytes());
            }
        }
        out.resize(l.text_filesize as usize, 0);
        Ok(())
    }

    /// The data image with every pointer initializer materialized as its
    /// preferred address (dyld adds the slide through the rebase stream),
    /// split at the relro boundary into `__DATA_CONST,__const` and
    /// `__DATA,__data`; the `__got` slots ahead of it stay zero for the
    /// bind stream.
    pub(super) fn emit_data_segments(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let code_vmaddr_base = l.code_vmaddr_base();
        let ro_len = l.ro_len;
        let data = image::bake_data_relocs(
            "Mach-O",
            "__data",
            build,
            ro_len,
            code_vmaddr_base,
            Some(l.text_base()),
            &|off| self.data_off_to_vaddr(off),
        )?;
        let tls_sites = match self.thread_template_written(l) {
            true => Some(self.tls_reloc_sites()?),
            false => None,
        };
        let out = &mut self.out;
        if l.data_const_present {
            out.resize(l.data_const_fileoff as usize, 0);
            out.extend_from_slice(&data[..l.relro_size as usize]);
        }
        out.resize(l.data_section_fileoff() as usize, 0);
        out.extend_from_slice(&data[l.relro_size as usize..]);
        if self.tls_present {
            out.resize(l.thread_vars_fileoff() as usize, 0);
            for desc in &build.macho_tlv_descriptors {
                out.extend_from_slice(&0u64.to_le_bytes());
                out.extend_from_slice(&0u64.to_le_bytes());
                out.extend_from_slice(&desc.offset_in_block.to_le_bytes());
            }
            if let Some(sites) = tls_sites {
                out.resize(l.thread_storage_fileoff() as usize, 0);
                let init = &build.tls_data[..l.thread_storage_init as usize];
                let tls = image::bake_tls_template("Mach-O", "__thread_data", init, &sites)?;
                out.extend_from_slice(&tls);
            }
        }
        out.resize((l.data_fileoff + l.data_filesize) as usize, 0);
        Ok(())
    }

    /// `__LINKEDIT` in the order `LC_DYLD_INFO_ONLY` names.
    pub(super) fn emit_linkedit(&mut self) {
        let le = &self.linkedit;
        let out = &mut self.out;
        debug_assert_eq!(out.len() as u64, le.linkedit_fileoff);
        out.extend_from_slice(&le.rebase_ops);
        out.extend_from_slice(&le.bind_ops);
        out.extend_from_slice(&le.export_trie);
        out.extend_from_slice(&le.symtab);
        out.extend_from_slice(&le.strtab);
        out.resize(le.signature_off as usize, 0);
        let text = (0, self.layout.text_filesize);
        let ident = signature_ident(self.build, self.is_dylib);
        let signature = code_signature::write(out, ident, text, !self.is_dylib);
        out.extend_from_slice(&signature);
        debug_assert_eq!(out.len() as u64, le.linkedit_fileoff + le.linkedit_filesize);
    }

    pub(super) fn finish(self) -> Result<Vec<u8>, C5Error> {
        if self.out.len() > u32::MAX as usize {
            return Err(Self::internal(format!(
                "Mach-O writer: image too large ({} bytes)",
                self.out.len()
            )));
        }
        Ok(self.out)
    }
}
