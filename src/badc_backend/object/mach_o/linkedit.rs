//! Build dyld streams, symbols and the __LINKEDIT layout.

use super::{
    C5Error, DYNAMIC_LOOKUP_ORDINAL, DataBind, EXPORT_SYMBOL_FLAGS_WEAK_DEFINITION, MachOWriter,
    NLIST_64_SIZE, NamedFamily, PAGE_SIZE, String, TLV_BOOTSTRAP_SYMBOL, TlvBindContext, Vec,
    build_bind_opcodes, build_export_trie, build_rebase_opcodes, build_strtab, code_signature,
    format, image, import_library_ordinal, nlist_defined, nlist_local, nlist_undef, round_up,
    signature_ident, tlv_bootstrap_ordinal,
};

impl<'a> MachOWriter<'a> {
    /// The bind stream (every imported symbol, plus each TLV descriptor's
    /// slot 0 bound to `__tlv_bootstrap`) and the rebase stream (every
    /// absolute pointer in static data and in the TLS template; the file
    /// holds the preferred address and dyld adds the slide).
    pub(super) fn build_linkedit_streams(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let (seg_data_const, seg_data) = l.data_segments();
        let data_slot = |off: u64| -> (u8, u64) {
            if off < l.relro_total {
                (seg_data_const, off.saturating_sub(l.ro_len))
            } else {
                (
                    seg_data,
                    l.data_section_offset_in_segment + (off - l.relro_total),
                )
            }
        };
        let tls_slot = |off: u64| (seg_data, l.thread_storage_offset_in_segment + off);
        let tls_binds = match self.thread_template_written(l) {
            true => &build.tls_data_import_binds[..],
            false => &[],
        };
        let data_binds: Vec<DataBind> = (build.data_import_binds.iter())
            .map(|b| (b, data_slot(b.data_offset)))
            .chain(tls_binds.iter().map(|b| (b, tls_slot(b.data_offset))))
            .map(|(b, slot)| DataBind {
                import: b.import,
                slot,
                addend: b.addend,
            })
            .collect();
        self.linkedit.bind_ops = build_bind_opcodes(
            &build.imports,
            seg_data,
            &data_binds,
            if self.tls_present {
                Some(TlvBindContext {
                    segment_offset: l.thread_vars_offset_in_segment,
                    tlv_count: self.n_tlv,
                    bootstrap_ordinal: tlv_bootstrap_ordinal(&build.imports.dylibs)?,
                })
            } else {
                None
            },
            build.mach_o.flat_namespace,
        );
        let tls_sites = match self.thread_template_written(l) {
            true => self.tls_reloc_sites()?,
            false => Vec::new(),
        };
        self.linkedit.rebase_ops = build_rebase_opcodes(
            &build.data_relocs,
            &build.code_relocs,
            &build.label_relocs,
            &build.image_base_slots,
            &data_slot,
            seg_data,
            &tls_sites,
            l.thread_storage_offset_in_segment,
        );
        Ok(())
    }

    pub(super) fn tls_reloc_sites(&self) -> Result<Vec<(usize, u64)>, C5Error> {
        image::tls_reloc_sites(
            "Mach-O",
            self.build,
            &|off| self.data_off_to_vaddr(off),
            self.layout.code_vmaddr_base(),
            Some(self.layout.text_base()),
        )
    }

    /// The symbol and string tables, laid out `[locals][exports]
    /// [imports][tlv-bootstrap?]` so the `LC_DYSYMTAB` ranges are
    /// contiguous.
    pub(super) fn build_symbol_tables(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let code_vmaddr_base = self.layout.code_vmaddr_base();
        let export_disk_names: Vec<String> = build
            .exports
            .iter()
            .map(|e| crate::badc_codegen::mach_o_name::spelling(&e.name).into_owned())
            .collect();
        let plt_locals: Vec<(&str, usize)> = build
            .imports
            .imports
            .iter()
            .zip(build.plt_trampoline_offsets.iter())
            .filter_map(|(imp, off)| off.map(|o| (imp.local_name.as_str(), o)))
            .collect();
        let mut symbol_names: Vec<&str> = plt_locals.iter().map(|&(name, _)| name).collect();
        let pragma_export_names: alloc::collections::BTreeSet<&str> =
            build.exports.iter().map(|e| e.name.as_str()).collect();
        let dyn_exports_emit: Vec<&crate::badc_codegen::DynamicExport> = build
            .dynamic_exports
            .iter()
            .filter(|d| !pragma_export_names.contains(d.name.as_str()))
            .collect();
        // Every other function is a local, as ld64 keeps them: dladdr and
        // the profilers name code by the nearest symbol at or below it.
        let named: alloc::collections::BTreeSet<usize> = (build.exports.iter())
            .filter_map(|e| build.pc_to_native.get(e.ent_pc).copied())
            .chain(dyn_exports_emit.iter().filter_map(|d| match d.section {
                crate::badc_codegen::DynamicExportSection::Text => Some(d.offset as usize),
                _ => None,
            }))
            .collect();
        let fn_locals: Vec<(String, usize)> = (build.func_ent_pcs.iter().zip(&build.func_names))
            .filter(|(_, name)| !name.is_empty())
            .filter_map(|(&pc, name)| {
                let native = *build.pc_to_native.get(pc)?;
                (native != usize::MAX && !named.contains(&native)).then(|| {
                    (
                        crate::badc_codegen::mach_o_name::spelling(name).into_owned(),
                        native,
                    )
                })
            })
            .collect();
        symbol_names.extend(fn_locals.iter().map(|(name, _)| name.as_str()));
        let dyn_export_disk_names: Vec<String> = dyn_exports_emit
            .iter()
            .map(|d| crate::badc_codegen::mach_o_name::spelling(&d.name).into_owned())
            .collect();
        let n_locals = symbol_names.len();
        symbol_names.extend(export_disk_names.iter().map(|s| s.as_str()));
        symbol_names.extend(dyn_export_disk_names.iter().map(|s| s.as_str()));
        let n_exports = symbol_names.len() - n_locals;
        symbol_names.extend(build.imports.imports.iter().map(|i| i.real_symbol.as_str()));
        if self.tls_present {
            symbol_names.push(TLV_BOOTSTRAP_SYMBOL);
        }
        let (strtab, str_indices) = build_strtab(&symbol_names);
        let mut symtab = Vec::with_capacity(NLIST_64_SIZE * symbol_names.len());
        let code_sections = self.named_in(NamedFamily::Code);
        let idx_text = self.layout.idx_text;
        let text_sect = |off: u64| match (code_sections.iter()).position(|n| off < n.start + n.size)
        {
            Some(k) if off >= code_sections[k].start => k as u8 + 1,
            _ => idx_text,
        };
        let local_offsets =
            (plt_locals.iter().map(|&(_, off)| off)).chain(fn_locals.iter().map(|&(_, off)| off));
        for (i, offset) in local_offsets.enumerate() {
            let n_value = code_vmaddr_base + offset as u64;
            let n_sect = text_sect(offset as u64);
            symtab.extend_from_slice(&nlist_local(str_indices[i], n_value, n_sect));
        }
        let mut export_trie_entries: Vec<(String, u64, u64)> = Vec::new();
        for (i, exp) in build.exports.iter().enumerate() {
            let n_strx = str_indices[n_locals + i];
            let native_off = build
                .pc_to_native
                .get(exp.ent_pc)
                .copied()
                .unwrap_or(usize::MAX);
            if native_off == usize::MAX {
                return Err(Self::internal(format!(
                    "Mach-O: exported function `{}` (bc PC {}) doesn't \
                 align with any native instruction",
                    exp.name, exp.ent_pc
                )));
            }
            let n_value = code_vmaddr_base + native_off as u64;
            let n_sect = text_sect(native_off as u64);
            symtab.extend_from_slice(&nlist_defined(n_strx, n_value, n_sect, false));
            let image_off = n_value - self.layout.text_base();
            export_trie_entries.push((export_disk_names[i].clone(), image_off, 0));
        }
        let dyn_export_str_base = n_locals + export_disk_names.len();
        for (i, d) in dyn_exports_emit.iter().enumerate() {
            let n_strx = str_indices[dyn_export_str_base + i];
            let (n_value, n_sect) = match d.section {
                crate::badc_codegen::DynamicExportSection::Text => {
                    (code_vmaddr_base + d.offset, text_sect(d.offset))
                }
                crate::badc_codegen::DynamicExportSection::Data => (
                    self.data_off_to_vaddr(d.offset),
                    self.data_off_sect_index(d.offset),
                ),
                crate::badc_codegen::DynamicExportSection::Tls => {
                    return Err(Self::internal(format!(
                        "Mach-O: thread-local export `{}` has no symbol form",
                        d.name
                    )));
                }
            };
            symtab.extend_from_slice(&nlist_defined(n_strx, n_value, n_sect, d.weak));
            export_trie_entries.push((
                dyn_export_disk_names[i].clone(),
                n_value - self.layout.text_base(),
                if d.weak {
                    EXPORT_SYMBOL_FLAGS_WEAK_DEFINITION
                } else {
                    0
                },
            ));
        }
        for (j, imp) in build.imports.imports.iter().enumerate() {
            let n_strx = str_indices[n_locals + n_exports + j];
            let ordinal = match build.mach_o.flat_namespace {
                true => DYNAMIC_LOOKUP_ORDINAL,
                false => import_library_ordinal(imp, &build.imports.dylibs),
            };
            symtab.extend_from_slice(&nlist_undef(n_strx, ordinal, imp.weak));
        }
        if self.tls_present {
            let bootstrap_dylib_ordinal = match build.mach_o.flat_namespace {
                true => DYNAMIC_LOOKUP_ORDINAL,
                false => tlv_bootstrap_ordinal(&build.imports.dylibs)? as u8,
            };
            let bootstrap_strx = str_indices[symbol_names.len() - 1];
            symtab.extend_from_slice(&nlist_undef(bootstrap_strx, bootstrap_dylib_ordinal, false));
        }
        let le = &mut self.linkedit;
        le.symbol_count = symbol_names.len();
        le.n_locals = n_locals;
        le.n_exports = n_exports;
        le.n_undef = symbol_names.len() - n_locals - n_exports;
        le.strtab = strtab;
        le.symtab = symtab;
        le.export_trie = build_export_trie(&export_trie_entries);
        Ok(())
    }

    /// `__LINKEDIT` follows `__DATA` and stays the last segment, which
    /// `codesign` grows over the signature blob. The image's DWARF, at the
    /// image's addresses, is kept for its dSYM.
    pub(super) fn layout_linkedit(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let l = &self.layout;
        let le = &mut self.linkedit;
        if self.emit_dwarf {
            le.dwarf = image::image_dwarf(
                program,
                build,
                super::super::Target::MacOSAarch64,
                l.code_vmaddr_base(),
                None,
                Some(&|off| l.data_off_to_vaddr(off)),
            )?;
        }
        le.linkedit_fileoff = l.data_fileoff + l.data_filesize;
        le.rebase_off = le.linkedit_fileoff;
        le.bind_off = le.rebase_off + le.rebase_ops.len() as u64;
        le.export_off = le.bind_off + le.bind_ops.len() as u64;
        le.symoff = le.export_off + le.export_trie.len() as u64;
        le.stroff = le.symoff + le.symtab.len() as u64;
        le.linkedit_filesize = (le.rebase_ops.len()
            + le.bind_ops.len()
            + le.export_trie.len()
            + le.symtab.len()
            + le.strtab.len()) as u64;
        // The signature covers every byte ahead of it, at a 16-byte offset.
        le.signature_off = (le.linkedit_fileoff + le.linkedit_filesize).next_multiple_of(16);
        let ident = signature_ident(self.build, self.is_dylib);
        le.signature_size = code_signature::size(le.signature_off, ident);
        le.linkedit_filesize = le.signature_off + le.signature_size - le.linkedit_fileoff;
        le.linkedit_vmaddr = l.data_vmaddr() + l.data_vmsize;
        le.linkedit_vmsize = round_up(le.linkedit_filesize.max(PAGE_SIZE), PAGE_SIZE);
        Ok(())
    }
}
