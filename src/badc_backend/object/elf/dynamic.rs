//! Dynamic symbols, imports, version tables and runtime relocations.

use super::{
    BuildId, C5Error, DynTables, DynamicInfo, DynsymCopyTargets, DynsymExport, ELF64_RELA_SIZE,
    ELF64_SYM_SIZE, Elf64Rela, Elf64Shdr, ElfExport, ElfImageWriter, ExecForm, GLIBC_ABI_DT_RELR,
    ImportKind, Machine, R_AARCH64_COPY, R_AARCH64_TLS_DTPMOD64, R_AARCH64_TLS_DTPREL64,
    R_AARCH64_TLS_TPREL64, R_AARCH64_TLSDESC, R_X86_64_COPY, R_X86_64_DTPMOD64, R_X86_64_DTPOFF64,
    R_X86_64_TLSDESC, R_X86_64_TPOFF64, SHF_ALLOC, SHT_DYNSYM, SHT_GNU_VERNEED, SHT_GNU_VERSYM,
    SHT_HASH, SHT_NOTE, SHT_NULL, SHT_PROGBITS, SHT_RELA, SHT_RELR, SHT_STRTAB, STB_GLOBAL,
    STB_GNU_UNIQUE, STB_WEAK, STT_FUNC, STT_OBJECT, STT_TLS, STV_PROTECTED, Sec, SectionPlan,
    TlsGotFill, VER_NDX_FIRST, VER_NDX_GLOBAL, Vec, VerneedGroup, VersionInfo, build_dynamic,
    build_dynstr, build_dynsym, build_hash, build_rela_dyn, elf_hash, format, image, interp_path,
    r_relative, r_symbolic, resolve_import_version_reqs, text_body_len, text_boundaries, vec,
    write_struct,
};

impl<'a> ElfImageWriter<'a> {
    /// `.got` slots: one per import, then one per canonical import's stub.
    pub(super) fn n_got_slots(&self) -> usize {
        self.n_imports + self.build.canonical_imports.len()
    }

    /// The `.got` word a thread-local entry starts at, past the import slots.
    pub(super) fn tls_got_word(&self, entry: usize) -> usize {
        let before = self.build.tls_got[..entry].iter();
        self.n_got_slots() + before.map(|e| e.kind.words()).sum::<usize>()
    }

    pub(super) fn n_tls_got_words(&self) -> usize {
        self.tls_got_word(self.build.tls_got.len()) - self.n_got_slots()
    }

    /// The TLS dynamic relocations filling the thread-local entries, and the
    /// words the link fills: a general-dynamic entry's offset into this
    /// module's block. A variable of this module takes symbol 0, which the
    /// loader resolves against the module itself.
    pub(super) fn tls_got_relocs(&self) -> TlsGotFill {
        use crate::badc_codegen::{TlsGotKind as K, TlsGotTarget as T};
        let (dtpmod, dtpoff, tpoff, desc): (u32, u32, u32, u32) = match self.machine {
            Machine::X86_64 => (
                R_X86_64_DTPMOD64,
                R_X86_64_DTPOFF64,
                R_X86_64_TPOFF64,
                R_X86_64_TLSDESC,
            ),
            Machine::Aarch64 => (
                R_AARCH64_TLS_DTPMOD64,
                R_AARCH64_TLS_DTPREL64,
                R_AARCH64_TLS_TPREL64,
                R_AARCH64_TLSDESC,
            ),
        };
        let (mut relocs, mut words) = (Vec::new(), Vec::new());
        for (i, e) in self.build.tls_got.iter().enumerate() {
            let w = self.tls_got_word(i);
            let (sym, off) = match e.target {
                T::Local(off) => (0u64, off),
                T::Import(idx) => (idx as u64 + 1, 0),
            };
            let info = |rtype: u32| (sym << 32) | u64::from(rtype);
            match e.kind {
                K::Descriptor => relocs.push((w, info(desc), off as i64)),
                K::TpOffset => relocs.push((w, info(tpoff), off as i64)),
                K::Module => relocs.push((w, u64::from(dtpmod), 0)),
                K::ModuleOffset => {
                    relocs.push((w, info(dtpmod), 0));
                    match e.target {
                        T::Local(_) => words.push((w + 1, off)),
                        T::Import(_) => relocs.push((w + 1, info(dtpoff), 0)),
                    }
                }
            }
        }
        (relocs, words)
    }

    /// The `.got` slot index the site at `fx` reads: a canonical import's
    /// stub branches through its own slot.
    pub(super) fn got_slot(&self, fx: &crate::badc_codegen::GotFixup) -> usize {
        let build = self.build;
        let stub = build
            .plt_trampoline_offsets
            .get(fx.import_index)
            .copied()
            .flatten();
        match build.canonical_imports.binary_search(&fx.import_index) {
            Ok(k) if stub == Some(fx.instr_offset) => self.n_imports + k,
            _ => fx.import_index,
        }
    }

    /// The defined `.dynsym` entries.
    pub(super) fn collect_exports(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let mut exports: Vec<ElfExport> = build
            .dynamic_exports
            .iter()
            .map(|d| ElfExport {
                name: d.name.clone(),
                section: d.section,
                offset: d.offset,
                size: d.size,
                is_object: d.is_object,
                weak: d.weak,
            })
            .collect();
        let exported_names: alloc::collections::BTreeSet<String> =
            exports.iter().map(|e| e.name.clone()).collect();
        let text_bounds = text_boundaries(build);
        for exp in &build.exports {
            if exported_names.contains(exp.name.as_str()) {
                continue;
            }
            let native_off = build
                .pc_to_native
                .get(exp.ent_pc)
                .copied()
                .unwrap_or(usize::MAX);
            if native_off == usize::MAX {
                return Err(Self::internal(format!(
                    "ELF: exported function `{}` (bc PC {}) doesn't \
                 align with any native instruction",
                    exp.name, exp.ent_pc
                )));
            }
            exports.push(ElfExport {
                name: exp.name.clone(),
                section: super::super::DynamicExportSection::Text,
                offset: native_off as u64,
                size: text_body_len(&text_bounds, native_off as u64),
                is_object: false,
                weak: false,
            });
        }
        for &i in &build.preemptible_imports {
            let name = &build.imports.imports[i].real_symbol;
            let Some(at) = exports.iter().position(|e| e.name == *name) else {
                return Err(Self::internal(format!(
                    "ELF: preemptible import `{name}` is not among the exports"
                )));
            };
            self.defined_imports.push((i, exports.remove(at)));
        }
        self.exports = exports;
        Ok(())
    }

    /// `.dynstr`, the placeholder `.dynsym` (the byte count is what the
    /// layout needs; addresses and section indices are filled in at
    /// emission) and `.hash`, which covers every `.dynsym` entry in table
    /// order: imports, then exports, then the copy-relocation targets, or
    /// `dlsym` and the loader's COPY lookup miss the names past the
    /// imports.
    pub(super) fn build_dynamic_tables(&mut self) {
        let build = self.build;
        // A freestanding executable takes the loader only for what it binds;
        // with no loader its exports have no reader, as in a static link.
        let exports_need_loader =
            !self.exports.is_empty() && build.exec_form != ExecForm::Freestanding;
        self.loader_tables = self.emit_dyn
            || self.n_imports > 0
            || !build.copy_relocs.is_empty()
            || exports_need_loader;
        if !self.loader_tables {
            return;
        }
        let export_names: Vec<&str> = self.exports.iter().map(|e| e.name.as_str()).collect();
        let (
            dynstr,
            name_offsets,
            lib_strtab_offsets,
            export_name_offsets,
            copy_name_offsets,
            rpath_offset,
        ) = build_dynstr(
            &build.imports,
            &export_names,
            &build.copy_relocs,
            &build.rpath.join(":"),
        );
        let import_kinds: Vec<ImportKind> = build.imports.imports.iter().map(|i| i.kind).collect();
        let copy_sizes: Vec<u64> = build.copy_relocs.iter().map(|cr| cr.size).collect();
        let copy_is_bss: Vec<bool> = build.copy_relocs.iter().map(|cr| cr.is_bss).collect();
        let copy_addrs_placeholder: Vec<u64> = vec![0; build.copy_relocs.len()];
        let exports_placeholder: Vec<DynsymExport> = export_name_offsets
            .iter()
            .map(|&name_off| DynsymExport {
                name_off,
                addr: 0,
                size: 0,
                st_info: 0,
                st_other: 0,
                shndx: 0,
            })
            .collect();
        let dynsym = build_dynsym(
            &name_offsets,
            &import_kinds,
            &[],
            &[],
            &exports_placeholder,
            &DynsymCopyTargets {
                name_offsets: &copy_name_offsets,
                addrs: &copy_addrs_placeholder,
                sizes: &copy_sizes,
                is_bss: &copy_is_bss,
                data_shndx: 0,
                bss_shndx: 0,
            },
        );
        let mut hash_name_offsets: Vec<u32> = Vec::with_capacity(
            name_offsets.len() + export_name_offsets.len() + copy_name_offsets.len(),
        );
        hash_name_offsets.extend_from_slice(&name_offsets);
        hash_name_offsets.extend_from_slice(&export_name_offsets);
        hash_name_offsets.extend_from_slice(&copy_name_offsets);
        let hash = build_hash(&hash_name_offsets, &dynstr);
        self.dynamic = DynTables {
            dynstr,
            name_offsets,
            lib_strtab_offsets,
            export_name_offsets,
            copy_name_offsets,
            rpath_offset,
            import_kinds,
            copy_sizes,
            copy_is_bss,
            dynsym,
            hash,
            ..DynTables::default()
        };
    }

    /// GNU symbol-version requirements.
    pub(super) fn build_version_tables(&mut self) {
        let build = self.build;
        let interpreted = self.interpreted();
        let import_version_reqs =
            resolve_import_version_reqs(&build.imports, &build.copy_relocs, self.machine);
        let mut import_versym: Vec<u16> = alloc::vec![VER_NDX_GLOBAL; import_version_reqs.len()];
        let mut verneed_groups: Vec<VerneedGroup> = Vec::new();
        let mut version_str_off: alloc::collections::BTreeMap<String, u32> =
            alloc::collections::BTreeMap::new();
        let mut next_ver_index: u16 = VER_NDX_FIRST;
        // A loader that cannot apply DT_RELR must refuse the image, which a
        // requirement on the C library's GLIBC_ABI_DT_RELR makes it do;
        // without the library among the needs, the fixups stay in RELA.
        let libc = build
            .imports
            .dylibs
            .iter()
            .position(|d| d.path == "libc.so.6");
        self.relr = build.elf.pack_relative_relocs
            && self.emit_dyn
            && libc.is_some()
            && self.n_relative_sites() > 0;
        let relr_req = self.relr.then(|| {
            let soname = &build.imports.dylibs[libc.unwrap_or(0)].path;
            (soname.clone(), String::from(GLIBC_ABI_DT_RELR))
        });
        let dynamic = &mut self.dynamic;
        let reqs = (import_version_reqs.iter().map(Option::as_ref))
            .chain(core::iter::once(relr_req.as_ref()));
        for (i, req) in reqs.enumerate() {
            let Some((soname, version)) = req else {
                continue;
            };
            let Some(dyl_idx) = build.imports.dylibs.iter().position(|d| &d.path == soname) else {
                continue;
            };
            let Some(&soname_off) = dynamic.lib_strtab_offsets.get(dyl_idx) else {
                continue;
            };
            let dynstr = &mut dynamic.dynstr;
            let ver_off = *version_str_off.entry(version.clone()).or_insert_with(|| {
                let off = dynstr.len() as u32;
                dynstr.extend_from_slice(version.as_bytes());
                dynstr.push(0);
                off
            });
            let group = match verneed_groups.iter_mut().find(|(s, _)| *s == soname_off) {
                Some(g) => g,
                None => {
                    verneed_groups.push((soname_off, Vec::new()));
                    verneed_groups.last_mut().unwrap()
                }
            };
            let idx = match group.1.iter().find(|(o, _, _)| *o == ver_off) {
                Some((_, _, idx)) => *idx,
                None => {
                    let idx = next_ver_index;
                    next_ver_index += 1;
                    group.1.push((ver_off, elf_hash(version.as_bytes()), idx));
                    idx
                }
            };
            if let Some(slot) = import_versym.get_mut(i) {
                *slot = idx;
            }
        }
        // Re-pad `.dynstr` so the sections laid out from its length stay
        // congruent with their claimed alignment.
        while !dynamic.dynstr.len().is_multiple_of(8) {
            dynamic.dynstr.push(0);
        }
        let has_versions = !verneed_groups.is_empty();
        dynamic.text_shndx = SectionPlan::prefix(
            self.loader_tables,
            interpreted,
            has_versions,
            build.elf.build_id != BuildId::None,
            self.relr,
        )
        .index_of(Sec::Text)
            + build.named_code_sections.len() as u16;
        if has_versions {
            let total_dynsym = 1
                + dynamic.name_offsets.len()
                + dynamic.export_name_offsets.len()
                + dynamic.copy_name_offsets.len();
            let mut versym: Vec<u8> = Vec::with_capacity(total_dynsym * 2);
            // `.dynsym` holds the imports, the exports, then the copies.
            let (imported, copied) = import_versym.split_at(self.n_imports);
            let exported = dynamic.export_name_offsets.len();
            let versions = (core::iter::once(&0).chain(imported))
                .chain(core::iter::repeat_n(&VER_NDX_GLOBAL, exported))
                .chain(copied);
            for v in versions {
                versym.extend_from_slice(&v.to_le_bytes());
            }
            let mut verneed: Vec<u8> = Vec::new();
            for (gi, (soname_off, auxes)) in verneed_groups.iter().enumerate() {
                let vn_next: u32 = if gi + 1 == verneed_groups.len() {
                    0
                } else {
                    (16 + auxes.len() * 16) as u32
                };
                verneed.extend_from_slice(&1u16.to_le_bytes()); // vn_version
                verneed.extend_from_slice(&(auxes.len() as u16).to_le_bytes()); // vn_cnt
                verneed.extend_from_slice(&soname_off.to_le_bytes()); // vn_file
                verneed.extend_from_slice(&16u32.to_le_bytes()); // vn_aux
                verneed.extend_from_slice(&vn_next.to_le_bytes()); // vn_next
                for (ai, (ver_off, hash, ver_index)) in auxes.iter().enumerate() {
                    let vna_next: u32 = if ai + 1 == auxes.len() { 0 } else { 16 };
                    verneed.extend_from_slice(&hash.to_le_bytes()); // vna_hash
                    verneed.extend_from_slice(&0u16.to_le_bytes()); // vna_flags
                    verneed.extend_from_slice(&ver_index.to_le_bytes()); // vna_other
                    verneed.extend_from_slice(&ver_off.to_le_bytes()); // vna_name
                    verneed.extend_from_slice(&vna_next.to_le_bytes()); // vna_next
                }
            }
            dynamic.gnu_version = versym;
            dynamic.gnu_version_r = verneed;
        }
        dynamic.import_versym = import_versym;
        dynamic.verneed_groups = verneed_groups;
        dynamic.has_versions = has_versions;
        if interpreted {
            let mut interp = interp_path(self.machine).as_bytes().to_vec();
            interp.push(0);
            while !interp.len().is_multiple_of(8) {
                interp.push(0);
            }
            dynamic.interp = interp;
        }
    }

    /// `e`'s `.dynsym` entry, under the name at `name_off`, against the final layout.
    fn dynsym_export(&self, e: &ElfExport, name_off: u32) -> DynsymExport {
        let (addr, shndx) = match e.section {
            super::super::DynamicExportSection::Text => {
                (self.text_vmaddr() + e.offset, self.text_shndx_at(e.offset))
            }
            super::super::DynamicExportSection::Data => {
                let addr = self.data_off_to_vaddr(e.offset);
                (addr, self.data_addr_shndx(addr, e.offset))
            }
            super::super::DynamicExportSection::Tls => {
                let plan = &self.tail.plan;
                let sec = if (e.offset as usize) < self.build.tls_init_size {
                    Sec::Tdata
                } else {
                    Sec::Tbss
                };
                (e.offset, plan.index_of(sec))
            }
        };
        let binding = match () {
            _ if self.build.unique_symbols.contains(&e.name) => STB_GNU_UNIQUE,
            _ if e.weak => STB_WEAK,
            _ => STB_GLOBAL,
        };
        let st_type = match e.section {
            super::super::DynamicExportSection::Tls => STT_TLS,
            _ if e.is_object => STT_OBJECT,
            _ => STT_FUNC,
        };
        let protected = self.build.protected_exports.contains(&e.name);
        DynsymExport {
            name_off,
            addr,
            size: e.size,
            st_info: (binding << 4) | st_type,
            st_other: if protected { STV_PROTECTED } else { 0 },
            shndx,
        }
    }

    /// `.interp`, the final `.dynsym` (each export's `st_value` is its
    /// runtime address now that the layout is fixed, the placeholder having
    /// had the same byte count), `.dynstr`, `.hash`, the version sections,
    /// and `.rela.dyn`: `GLOB_DAT` for the imports, one `R_*_RELATIVE` per
    /// internal absolute pointer in static data and in the TLS template
    /// (the slot keeps its baked link-time value; the loader overwrites it
    /// with `load_bias + r_addend`), and the `COPY` relocations that bind
    /// each data import's host object to the local slot so the program and
    /// libc share one storage cell.
    pub(super) fn emit_dynamic_sections(&mut self) -> Result<(), C5Error> {
        if !self.loader_tables {
            self.pad_to(self.seg.code_off);
            return Ok(());
        }
        let build = self.build;
        let machine = self.machine;
        let (seg, dynamic, tail) = (&self.seg, &self.dynamic, &self.tail);
        let (data_shndx, bss_shndx) = (tail.plan.index_of(Sec::Data), tail.plan.index_of(Sec::Bss));
        let final_exports: Vec<DynsymExport> = (self.exports.iter())
            .zip(dynamic.export_name_offsets.iter())
            .map(|(e, &name_off)| self.dynsym_export(e, name_off))
            .collect();
        let import_defs: Vec<(usize, DynsymExport)> = (self.defined_imports.iter())
            .map(|(i, e)| (*i, self.dynsym_export(e, dynamic.name_offsets[*i])))
            .collect();
        let copy_addrs: Vec<u64> = build
            .copy_relocs
            .iter()
            .map(|cr| {
                if cr.is_bss {
                    seg.bss_vmaddr + cr.local_offset
                } else {
                    self.data_off_to_vaddr(cr.local_offset)
                }
            })
            .collect();
        let mut import_values = alloc::vec![0; self.n_imports];
        for &i in &build.canonical_imports {
            let Some(stub) = build.plt_trampoline_offsets.get(i).copied().flatten() else {
                return Err(Self::internal(format!(
                    "ELF image: canonical import {i} has no call stub"
                )));
            };
            import_values[i] = self.text_vmaddr() + stub as u64;
        }
        let final_dynsym = build_dynsym(
            &dynamic.name_offsets,
            &dynamic.import_kinds,
            &import_values,
            &import_defs,
            &final_exports,
            &DynsymCopyTargets {
                name_offsets: &dynamic.copy_name_offsets,
                addrs: &copy_addrs,
                sizes: &dynamic.copy_sizes,
                is_bss: &dynamic.copy_is_bss,
                data_shndx,
                bss_shndx,
            },
        );
        debug_assert_eq!(final_dynsym.len(), dynamic.dynsym.len());
        let shared = build.output_kind == super::super::OutputKind::SharedLibrary;
        let mut rela = build_rela_dyn(self.va(seg.got_off), &dynamic.import_kinds, machine, shared);
        let r_type = r_relative(machine);
        for site in self.relative_sites()? {
            if !self.in_relr(&site) {
                write_struct(
                    &mut rela,
                    &Elf64Rela {
                        r_offset: site.at,
                        r_info: r_type,
                        r_addend: site.addend as i64,
                    },
                );
            }
        }
        let r_copy: u64 = match machine {
            Machine::Aarch64 => R_AARCH64_COPY.into(),
            Machine::X86_64 => R_X86_64_COPY.into(),
        };
        let copy_dynsym_base = (1 + self.n_imports + self.exports.len()) as u64;
        for (i, &addr) in copy_addrs.iter().enumerate() {
            let sym_idx = copy_dynsym_base + i as u64;
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: addr,
                    r_info: (sym_idx << 32) | r_copy,
                    r_addend: 0,
                },
            );
        }
        // A canonical stub's own slot, which the loader binds past the executable.
        let (r_abs, r_jump_slot) = r_symbolic(machine);
        let got_vmaddr = self.va(seg.got_off);
        for (k, &i) in build.canonical_imports.iter().enumerate() {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: got_vmaddr + ((self.n_imports + k) as u64) * 8,
                    r_info: ((i as u64 + 1) << 32) | r_jump_slot,
                    r_addend: 0,
                },
            );
        }
        for b in &build.data_import_binds {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: self.data_off_to_vaddr(b.data_offset),
                    r_info: ((b.import as u64 + 1) << 32) | r_abs,
                    r_addend: b.addend,
                },
            );
        }
        let tdata_vmaddr = self.va(self.seg.tdata_off);
        for b in &build.tls_data_import_binds {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: tdata_vmaddr + b.data_offset,
                    r_info: ((b.import as u64 + 1) << 32) | r_abs,
                    r_addend: b.addend,
                },
            );
        }
        for (word, r_info, r_addend) in self.tls_got_relocs().0 {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: got_vmaddr + word as u64 * 8,
                    r_info,
                    r_addend,
                },
            );
        }
        debug_assert_eq!(rela.len() as u64, seg.rela_size);
        let out = &mut self.out;
        out.resize(seg.interp_off as usize, 0);
        out.extend_from_slice(&dynamic.interp);
        debug_assert_eq!(out.len() as u64, seg.dynsym_off);
        out.extend_from_slice(&final_dynsym);
        debug_assert_eq!(out.len() as u64, seg.dynstr_off);
        out.extend_from_slice(&dynamic.dynstr);
        debug_assert_eq!(out.len() as u64, seg.hash_off);
        out.extend_from_slice(&dynamic.hash);
        if dynamic.has_versions {
            debug_assert_eq!(out.len() as u64, seg.gnu_version_off);
            out.extend_from_slice(&dynamic.gnu_version);
            out.resize(seg.gnu_version_r_off as usize, 0);
            out.extend_from_slice(&dynamic.gnu_version_r);
            out.resize(seg.rela_off as usize, 0);
        }
        debug_assert_eq!(out.len() as u64, seg.rela_off);
        out.extend_from_slice(&rela);
        debug_assert_eq!(out.len() as u64, seg.relr_off);
        for w in &self.relr_words {
            out.extend_from_slice(&w.to_le_bytes());
        }
        self.pad_to(self.seg.code_off);
        debug_assert_eq!(self.out.len() as u64, self.seg.code_off);
        Ok(())
    }

    /// Address-constant initializers of `_Thread_local` objects, as
    /// `(offset within the TLS template, link-time absolute target)`.
    pub(super) fn tls_reloc_sites(&self) -> Result<Vec<(usize, u64)>, C5Error> {
        image::tls_reloc_sites(
            "ELF",
            self.build,
            &|off| self.data_off_to_vaddr(off),
            self.text_vmaddr(),
            None,
        )
    }

    /// `.dynamic`. Layout sizes the section by the same call with
    /// `addressed` false, before the tables have addresses, so the tags it
    /// counts are the ones written.
    pub(super) fn dynamic_section(&self, addressed: bool) -> Vec<u8> {
        let (build, seg) = (self.build, &self.seg);
        let va = |off| if addressed { self.va(off) } else { 0 };
        let data_va = |off| {
            if addressed {
                self.data_off_to_vaddr(off)
            } else {
                0
            }
        };
        build_dynamic(
            &self.dynamic.lib_strtab_offsets,
            DynamicInfo {
                hash_vmaddr: va(seg.hash_off),
                strtab_vmaddr: va(seg.dynstr_off),
                symtab_vmaddr: va(seg.dynsym_off),
                rela_vmaddr: va(seg.rela_off),
                rela_size: seg.rela_size,
                strtab_size: self.dynamic.dynstr.len() as u64,
                runpath: self.dynamic.rpath_offset.map(u64::from),
                versions: self.dynamic.has_versions.then(|| VersionInfo {
                    versym_vmaddr: va(seg.gnu_version_off),
                    verneed_vmaddr: va(seg.gnu_version_r_off),
                    verneed_num: self.dynamic.verneed_groups.len() as u64,
                }),
                init_array: build
                    .init_fini_arrays
                    .init
                    .map(|(off, len)| (data_va(off), len)),
                fini_array: build
                    .init_fini_arrays
                    .fini
                    .map(|(off, len)| (data_va(off), len)),
                executable: build.output_kind != super::super::OutputKind::SharedLibrary,
                pie: self.emit_dyn && build.output_kind != super::super::OutputKind::SharedLibrary,
                symbolic: build.elf.symbolic,
                static_tls: build.static_tls,
                relr: self.relr.then(|| (va(seg.relr_off), seg.relr_size)),
            },
        )
    }

    /// The null sentinel and the dynamic-linking sections up to
    /// `.rela.dyn`.
    pub(super) fn emit_dynamic_headers(&mut self) {
        let dynsym_shdr_idx = self.tail.plan.index_of(Sec::Dynsym) as u32;
        let dynstr_shdr_idx = self.tail.plan.index_of(Sec::Dynstr) as u32;
        let interp_len = interp_path(self.machine).len() as u64 + 1;
        let null = (
            Sec::Null,
            Elf64Shdr {
                sh_name: self.name_off(""),
                sh_type: SHT_NULL,
                ..Default::default()
            },
        );
        self.shdr(null.0, null.1);
        if self.build.elf.build_id != BuildId::None {
            let note = Elf64Shdr {
                sh_name: self.name_off(".note.gnu.build-id"),
                sh_type: SHT_NOTE,
                sh_flags: SHF_ALLOC,
                sh_addr: self.va(self.seg.note_off),
                sh_offset: self.seg.note_off,
                sh_size: self.build.elf.build_id.note_len() as u64,
                sh_addralign: 4,
                ..Default::default()
            };
            self.shdr(Sec::BuildId, note);
        }
        if !self.loader_tables {
            return;
        }
        let seg = &self.seg;
        let dynamic = &self.dynamic;
        let mut headers: Vec<(Sec, Elf64Shdr)> = Vec::new();
        if self.interpreted() {
            headers.push((
                Sec::Interp,
                Elf64Shdr {
                    sh_name: self.name_off(".interp"),
                    sh_type: SHT_PROGBITS,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.interp_off),
                    sh_offset: seg.interp_off,
                    sh_size: interp_len,
                    sh_addralign: 1,
                    ..Default::default()
                },
            ));
        }
        headers.extend([
            (
                Sec::Dynsym,
                Elf64Shdr {
                    sh_name: self.name_off(".dynsym"),
                    sh_type: SHT_DYNSYM,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.dynsym_off),
                    sh_offset: seg.dynsym_off,
                    sh_size: dynamic.dynsym.len() as u64,
                    sh_link: dynstr_shdr_idx,
                    sh_info: 1,
                    sh_addralign: 8,
                    sh_entsize: ELF64_SYM_SIZE,
                },
            ),
            (
                Sec::Dynstr,
                Elf64Shdr {
                    sh_name: self.name_off(".dynstr"),
                    sh_type: SHT_STRTAB,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.dynstr_off),
                    sh_offset: seg.dynstr_off,
                    sh_size: dynamic.dynstr.len() as u64,
                    sh_addralign: 1,
                    ..Default::default()
                },
            ),
            (
                Sec::Hash,
                Elf64Shdr {
                    sh_name: self.name_off(".hash"),
                    sh_type: SHT_HASH,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.hash_off),
                    sh_offset: seg.hash_off,
                    sh_size: dynamic.hash.len() as u64,
                    sh_link: dynsym_shdr_idx,
                    sh_addralign: 8,
                    sh_entsize: 4,
                    ..Default::default()
                },
            ),
        ]);
        if dynamic.has_versions {
            headers.push((
                Sec::GnuVersion,
                Elf64Shdr {
                    sh_name: self.name_off(".gnu.version"),
                    sh_type: SHT_GNU_VERSYM,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.gnu_version_off),
                    sh_offset: seg.gnu_version_off,
                    sh_size: dynamic.gnu_version.len() as u64,
                    sh_link: dynsym_shdr_idx,
                    sh_addralign: 2,
                    sh_entsize: 2,
                    ..Default::default()
                },
            ));
            headers.push((
                Sec::GnuVersionR,
                Elf64Shdr {
                    sh_name: self.name_off(".gnu.version_r"),
                    sh_type: SHT_GNU_VERNEED,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.gnu_version_r_off),
                    sh_offset: seg.gnu_version_r_off,
                    sh_size: dynamic.gnu_version_r.len() as u64,
                    sh_link: dynstr_shdr_idx,
                    sh_info: dynamic.verneed_groups.len() as u32,
                    sh_addralign: 8,
                    ..Default::default()
                },
            ));
        }
        headers.push((
            Sec::RelaDyn,
            Elf64Shdr {
                sh_name: self.name_off(".rela.dyn"),
                sh_type: SHT_RELA,
                sh_flags: SHF_ALLOC,
                sh_addr: self.va(seg.rela_off),
                sh_offset: seg.rela_off,
                sh_size: seg.rela_size,
                sh_link: dynsym_shdr_idx,
                sh_addralign: 8,
                sh_entsize: ELF64_RELA_SIZE,
                ..Default::default()
            },
        ));
        if self.relr {
            headers.push((
                Sec::RelrDyn,
                Elf64Shdr {
                    sh_name: self.name_off(".relr.dyn"),
                    sh_type: SHT_RELR,
                    sh_flags: SHF_ALLOC,
                    sh_addr: self.va(seg.relr_off),
                    sh_offset: seg.relr_off,
                    sh_size: seg.relr_size,
                    sh_addralign: 8,
                    sh_entsize: 8,
                    ..Default::default()
                },
            ));
        }
        for (kind, shdr) in headers {
            self.shdr(kind, shdr);
        }
    }
}
