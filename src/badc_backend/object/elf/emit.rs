//! Serialize file headers, code, data and section tables.

use super::{
    BuildId, C5Error, Code, EI_NIDENT, ELF_HEADER_SIZE, ELF64_DYN_SIZE, ELF64_RELA_SIZE,
    ELF64_SHDR_SIZE, ELF64_SYM_SIZE, ELFCLASS64, ELFDATA2LSB, ELFMAG, ELFOSABI_GNU, ELFOSABI_SYSV,
    ET_DYN, ET_EXEC, EV_CURRENT, Elf64Ehdr, Elf64Phdr, Elf64Shdr, ElfImageWriter, Entry, PF_R,
    PF_W, PF_X, PROGRAM_HEADER_SIZE, PT_DYNAMIC, PT_GNU_EH_FRAME, PT_GNU_RELRO, PT_GNU_STACK,
    PT_INTERP, PT_LOAD, PT_NOTE, PT_PHDR, PT_TLS, RelativeSlot, SHF_ALLOC, SHF_EXECINSTR,
    SHF_INFO_LINK, SHF_MERGE, SHF_STRINGS, SHF_TLS, SHF_WRITE, SHT_DYNAMIC, SHT_NOBITS,
    SHT_PROGBITS, SHT_RELA, SHT_STRTAB, SHT_SYMTAB, Sec, Vec, e_machine, eh_frame, format, image,
    interp_path, segment_vaddr, vec, write_struct,
};

impl<'a> ElfImageWriter<'a> {
    pub(super) fn pad_to(&mut self, off: u64) {
        while (self.out.len() as u64) < off {
            self.out.push(0);
        }
    }

    /// The ELF header and the program headers: `PT_PHDR`, `PT_INTERP`, the
    /// r-x load, the read-only load when the data image has a read-only
    /// prefix, the rw load, `PT_DYNAMIC`, `PT_TLS` when the program has
    /// `_Thread_local` globals, `PT_GNU_STACK` and `PT_GNU_RELRO` over
    /// `.dynamic`, `.got` and the relro region. The loader's headers are
    /// absent from an image without the loader tables, and `PT_PHDR` and
    /// `PT_INTERP` from a shared object.
    pub(super) fn emit_file_headers(&mut self) {
        let seg = &self.seg;
        let tail = &self.tail;
        let mut out: Vec<u8> = Vec::with_capacity(tail.total_filesize as usize);
        let mut e_ident = [0u8; EI_NIDENT];
        e_ident[0..4].copy_from_slice(&ELFMAG);
        e_ident[4] = ELFCLASS64;
        e_ident[5] = ELFDATA2LSB;
        e_ident[6] = EV_CURRENT;
        // `STB_GNU_UNIQUE` is a GNU extension, so its image is ELFOSABI_GNU.
        e_ident[7] = match self.build.unique_symbols.is_empty() {
            true => ELFOSABI_SYSV,
            false => ELFOSABI_GNU,
        };
        write_struct(
            &mut out,
            &Elf64Ehdr {
                e_ident,
                e_type: if self.emit_dyn { ET_DYN } else { ET_EXEC },
                e_machine: e_machine(self.machine),
                e_version: u32::from(EV_CURRENT),
                e_entry: match self.entry {
                    Entry::Exports => 0,
                    Entry::Adapter(_) | Entry::Stub { .. } => self.va(seg.code_off) + self.stub_at,
                    Entry::Program => self.text_vmaddr() + self.build.entry_offset as u64,
                },
                e_phoff: seg.phoff,
                e_shoff: tail.shdr_off,
                e_flags: 0,
                e_ehsize: ELF_HEADER_SIZE as u16,
                e_phentsize: PROGRAM_HEADER_SIZE as u16,
                e_phnum: seg.n_program_headers as u16,
                e_shentsize: ELF64_SHDR_SIZE as u16,
                e_shnum: tail.plan.len() as u16,
                e_shstrndx: tail.plan.index_of(Sec::Shstrtab),
            },
        );
        debug_assert_eq!(out.len() as u64, ELF_HEADER_SIZE);
        if self.interpreted() {
            write_phdr(
                &mut out,
                PT_PHDR,
                PF_R,
                seg.phoff,
                self.va(seg.phoff),
                seg.phsize,
                seg.phsize,
                8,
            );
            let interp_len = interp_path(self.machine).len() as u64 + 1;
            write_phdr(
                &mut out,
                PT_INTERP,
                PF_R,
                seg.interp_off,
                self.va(seg.interp_off),
                interp_len,
                interp_len,
                1,
            );
        }
        write_phdr(
            &mut out,
            PT_LOAD,
            PF_R | PF_X,
            0,
            seg.base,
            seg.segment1_filesize,
            seg.segment1_filesize,
            seg.code_seg_align,
        );
        if seg.has_rodata && !self.placed() {
            let relro_end = if seg.relro_ro {
                seg.relro_off + seg.relro_size
            } else {
                0
            };
            let size = (seg.rodata_off + seg.ro_total).max(relro_end) - seg.rodata_off;
            write_phdr(
                &mut out,
                PT_LOAD,
                PF_R,
                seg.rodata_off,
                self.va(seg.rodata_off),
                size,
                size,
                seg.ro_seg_align,
            );
        }
        write_phdr(
            &mut out,
            PT_LOAD,
            PF_R | PF_W,
            seg.segment2_off,
            self.va(seg.segment2_off),
            seg.segment2_filesize,
            seg.segment2_memsize,
            seg.rw_seg_align,
        );
        if self.loader_tables {
            write_phdr(
                &mut out,
                PT_DYNAMIC,
                PF_R | PF_W,
                seg.dynamic_off,
                self.va(seg.dynamic_off),
                seg.dynamic_size,
                seg.dynamic_size,
                8,
            );
        }
        if seg.has_tls {
            write_phdr(
                &mut out,
                PT_TLS,
                PF_R,
                seg.tdata_off,
                self.va(seg.tdata_off),
                seg.tdata_size,
                seg.tdata_size + seg.tbss_size,
                seg.tls_align,
            );
        }
        let note_len = self.build.elf.build_id.note_len() as u64;
        if note_len > 0 {
            write_phdr(
                &mut out,
                PT_NOTE,
                PF_R,
                seg.note_off,
                self.va(seg.note_off),
                note_len,
                note_len,
                4,
            );
        }
        if seg.eh_hdr_len > 0 {
            let off = seg.rodata_off + seg.eh_hdr_off;
            write_phdr(
                &mut out,
                PT_GNU_EH_FRAME,
                PF_R,
                off,
                self.va(off),
                seg.eh_hdr_len,
                seg.eh_hdr_len,
                4,
            );
        }
        let stack_x = if self.build.elf.exec_stack { PF_X } else { 0 };
        write_phdr(
            &mut out,
            PT_GNU_STACK,
            PF_R | PF_W | stack_x,
            0,
            0,
            0,
            self.build.elf.stack_size,
            16,
        );
        if self.loader_tables {
            write_phdr(
                &mut out,
                PT_GNU_RELRO,
                PF_R,
                seg.segment2_off,
                self.va(seg.segment2_off),
                seg.relro_end - seg.segment2_off,
                seg.relro_end - seg.segment2_off,
                1,
            );
        }
        debug_assert_eq!(out.len() as u64, seg.phoff + seg.phsize);
        self.out = out;
    }

    /// `.note.gnu.build-id`, its digest zero until [`Self::fill_build_id`].
    pub(super) fn emit_build_id_note(&mut self) {
        let style = self.build.elf.build_id;
        if style == BuildId::None {
            return;
        }
        self.out.resize(self.seg.note_off as usize, 0);
        self.out.extend_from_slice(&style.note());
    }

    /// The digest of the whole image, its own field still zero, as the
    /// build-id note's descriptor.
    pub(super) fn fill_build_id(&mut self) {
        let digest =
            crate::badc_backend::object::build_id_digest(self.build.elf.build_id, &self.out);
        let at = (self.seg.note_off + 16) as usize;
        self.out[at..at + digest.len()].copy_from_slice(&digest);
    }

    /// The code blob, then the read-only load: the data image's read-only
    /// prefix verbatim (no slot in it is relocated) and the switch-table
    /// blob, each table slot baked as `target - table_base`, which slides
    /// with the image and needs no `.rela.dyn` entry.
    pub(super) fn emit_code_and_rodata(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let seg = &self.seg;
        let jt_vmaddr = self.va(seg.rodata_off) + seg.jt_off;
        let text_vmaddr = self.text_vmaddr();
        let out = &mut self.out;
        out.extend_from_slice(&seg.code);
        debug_assert_eq!(out.len() as u64, seg.code_off + seg.code.len() as u64);
        out.resize(seg.rodata_off as usize, 0);
        out.extend_from_slice(&build.data[..seg.ro_len as usize]);
        if seg.jt_len > 0 {
            if !build.rodata.abs64.is_empty() {
                return Err(Self::internal(String::from(
                    "ELF image: absolute table slots reached a final-image build",
                )));
            }
            out.resize((seg.rodata_off + seg.jt_off) as usize, 0);
            out.extend_from_slice(&build.rodata.bytes);
            let jt_start = (seg.rodata_off + seg.jt_off) as usize;
            image::patch_jump_table(
                "ELF",
                "table",
                &mut out[jt_start..],
                text_vmaddr,
                jt_vmaddr,
                &build.rodata.rel32,
            )?;
        }
        // `.eh_frame_hdr`, which `fill_eh_frame_hdr` writes once
        // `.eh_frame` is relocated, and a read-only relro region's bytes,
        // which `emit_rw_segment` bakes.
        out.resize(seg.segment2_off as usize, 0);
        Ok(())
    }

    /// `.eh_frame_hdr`: the FDE table, sorted by the address each FDE
    /// covers, over the relocated `.eh_frame`.
    pub(super) fn fill_eh_frame_hdr(&mut self) -> Result<(), C5Error> {
        let seg = &self.seg;
        if seg.eh_hdr_len == 0 {
            return Ok(());
        }
        let Some(eh) = self
            .tail
            .named_out
            .iter()
            .find(|n| n.name == eh_frame::EH_FRAME)
        else {
            return Err(Self::internal(String::from(
                "ELF image: `.eh_frame_hdr` without its `.eh_frame`",
            )));
        };
        let at = (seg.rodata_off + seg.eh_hdr_off) as usize;
        let body = &self.out[eh.off as usize..(eh.off + eh.size) as usize];
        let table = eh_frame::scan(body, eh.addr)
            .and_then(|fdes| eh_frame::build(self.va(at as u64), eh.addr, &fdes))
            .map_err(|e| C5Error::hard(Code::MALFORMED_INPUT, e))?;
        if table.len() as u64 > seg.eh_hdr_len {
            return Err(Self::internal(format!(
                "ELF image: `.eh_frame_hdr` holds {} bytes, {} were reserved",
                table.len(),
                seg.eh_hdr_len
            )));
        }
        self.out[at..at + table.len()].copy_from_slice(&table);
        Ok(())
    }

    /// The rw segment: `.dynamic`, the zero-filled `.got` the loader fills
    /// through `.rela.dyn`, then the data image with every pointer
    /// initializer resolved to its link-time address (the matching
    /// `R_*_RELATIVE` entry slides it at load time) and every object-linked
    /// pc-relative slot holding `target - slot` at its width, split at the
    /// relro boundary; then the TLS template with its address constants
    /// resolved the same way.
    pub(super) fn emit_rw_segment(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let seg = &self.seg;
        let dynamic = if !self.loader_tables {
            Vec::new()
        } else {
            self.dynamic_section(true)
        };
        debug_assert_eq!(dynamic.len() as u64, seg.dynamic_size);
        let ro_len = seg.ro_len;
        let mut data = image::bake_data_relocs(
            "ELF",
            ".data",
            build,
            ro_len,
            self.text_vmaddr(),
            None,
            &|off| self.data_off_to_vaddr(off),
        )?;
        let mut tdata = image::bake_tls_template(
            "ELF",
            ".tdata",
            &build.tls_data[..build.tls_init_size],
            &self.tls_reloc_sites()?,
        )?;
        // A slot `.relr.dyn` covers keeps its value, which DT_RELR adds to.
        if build.elf.no_apply_dynamic_relocs {
            for site in self.relative_sites()? {
                let (bytes, at) = match site.slot {
                    RelativeSlot::Data(off) => (&mut data, off - ro_len),
                    RelativeSlot::Tls(off) => (&mut tdata, off),
                };
                if !self.in_relr(&site) {
                    bytes[at as usize..at as usize + 8].fill(0);
                }
            }
        }
        let out = &mut self.out;
        let relro = &data[..seg.relro_size as usize];
        if seg.relro_ro {
            let at = seg.relro_off as usize;
            out[at..at + relro.len()].copy_from_slice(relro);
        }
        out.extend_from_slice(&dynamic);
        let mut got = vec![0u8; seg.got_size as usize];
        for (word, value) in self.tls_got_relocs().1 {
            got[word * 8..word * 8 + 8].copy_from_slice(&value.to_le_bytes());
        }
        let out = &mut self.out;
        out.extend_from_slice(&got);
        if !seg.relro_ro {
            out.resize(seg.relro_off as usize, 0);
            debug_assert_eq!(out.len() as u64, seg.relro_off);
            out.extend_from_slice(relro);
        }
        out.resize(seg.data_off as usize, 0);
        debug_assert_eq!(out.len() as u64, seg.data_off);
        out.extend_from_slice(&data[seg.relro_size as usize..]);
        out.resize(seg.tdata_off as usize, 0);
        debug_assert_eq!(out.len() as u64, seg.tdata_off);
        out.extend_from_slice(&tdata);
        out.resize(seg.segment2_end as usize, 0);
        debug_assert_eq!(out.len() as u64, self.tail.dwarf_off);
        Ok(())
    }

    /// The DWARF sections, the `--emit-relocs` tables, `.comment`, the
    /// static symbol table and `.shstrtab`, padded to the section header
    /// table.
    pub(super) fn emit_tail(&mut self) {
        let tail = &self.tail;
        let out = &mut self.out;
        out.extend_from_slice(&tail.dwarf.debug_info);
        out.extend_from_slice(&tail.dwarf.debug_abbrev);
        out.extend_from_slice(&tail.dwarf.debug_line);
        out.extend_from_slice(&tail.dwarf.debug_str);
        out.extend_from_slice(&tail.dwarf.debug_frame);
        for (_, bytes) in &tail.dwarf.other {
            out.extend_from_slice(bytes);
        }
        if !tail.rela_text.is_empty() || !tail.rela_data.is_empty() {
            out.resize(tail.rela_text_off as usize, 0);
            out.extend_from_slice(&tail.rela_text);
            debug_assert_eq!(out.len() as u64, tail.rela_data_off);
            out.extend_from_slice(&tail.rela_data);
        }
        debug_assert_eq!(out.len() as u64, tail.comment_off);
        out.extend_from_slice(&tail.comment);
        if tail.emit_symtab {
            out.resize(tail.symtab_off as usize, 0);
            debug_assert_eq!(out.len() as u64, tail.symtab_off);
            out.extend_from_slice(&tail.symtab);
            debug_assert_eq!(out.len() as u64, tail.strtab_off);
            out.extend_from_slice(&tail.strtab);
        }
        debug_assert_eq!(out.len() as u64, tail.shstrtab_off);
        out.extend_from_slice(&tail.shstrtab);
        out.resize(tail.shdr_off as usize, 0);
        debug_assert_eq!(out.len() as u64, tail.shdr_off);
    }

    /// Append one section header, checking it lands where the plan says.
    pub(super) fn shdr(&mut self, kind: Sec, shdr: Elf64Shdr) {
        assert_eq!(
            self.tail.plan.at(self.shdr_cursor),
            kind,
            "section header {} emitted out of plan order",
            self.shdr_cursor
        );
        self.shdr_cursor += 1;
        write_struct(&mut self.out, &shdr);
    }

    /// The headers of `slot`'s named sections.
    fn named_shdrs(&mut self, slot: Sec) {
        // A relro region on a read-only load.
        let read_only = slot == Sec::RelRo && self.seg.relro_ro;
        let named: Vec<Elf64Shdr> = self
            .named_in(slot)
            .map(|n| Elf64Shdr {
                sh_name: self.name_off(n.name),
                sh_type: if n.bss { SHT_NOBITS } else { SHT_PROGBITS },
                sh_flags: SHF_ALLOC
                    | if n.write && !read_only { SHF_WRITE } else { 0 }
                    | if slot == Sec::Text { SHF_EXECINSTR } else { 0 },
                sh_addr: n.addr,
                sh_offset: n.off,
                sh_size: n.size,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: n.align,
                sh_entsize: 0,
            })
            .collect();
        for shdr in named {
            self.shdr(slot, shdr);
        }
    }

    /// The loaded sections in address order: the named code sections,
    /// `.text`, `.rodata`, `.tdata`, `.dynamic`, `.got`, `.data.rel.ro`
    /// (`SHF_WRITE` like ld's: writable until the loader re-protects it),
    /// `.data`, `.tbss` and `.bss` (`SHT_NOBITS`; the rw load's `p_memsz`
    /// tail reserves the bytes, the header lets `size` attribute them), each
    /// data family followed by its named sections.
    pub(super) fn emit_segment_headers(&mut self) {
        let build = self.build;
        let seg = &self.seg;
        let tail = &self.tail;
        let dynstr_shdr_idx = tail.plan.index_of(Sec::Dynstr) as u32;
        let alloc_shdr =
            |name: &str, sh_type: u32, sh_flags: u64, off: u64, size: u64, align: u64| Elf64Shdr {
                sh_name: self.name_off(name),
                sh_type,
                sh_flags,
                sh_addr: segment_vaddr(seg, off),
                sh_offset: off,
                sh_size: size,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: align,
                sh_entsize: 0,
            };
        // A family's header covers its bytes ahead of its first named
        // section; a family its named sections fill takes none.
        let family = |slot: Sec| {
            let (full, base) = self.family_extent(slot);
            (self.family_header(slot)).then(|| self.family_size(slot, full, base))
        };
        let text_head = self.text_head();
        let mut headers: Vec<(Sec, Option<Elf64Shdr>)> = alloc::vec![(
            Sec::Text,
            Some(alloc_shdr(
                ".text",
                SHT_PROGBITS,
                SHF_ALLOC | SHF_EXECINSTR,
                seg.code_off + text_head,
                seg.code.len() as u64 - text_head,
                self.text_align,
            )),
        )];
        headers.push((
            Sec::RoData,
            family(Sec::RoData).map(|size| {
                alloc_shdr(
                    ".rodata",
                    SHT_PROGBITS,
                    SHF_ALLOC,
                    seg.rodata_off,
                    size,
                    build.data_align.max(8) as u64,
                )
            }),
        ));
        if seg.eh_hdr_len > 0 {
            headers.push((
                Sec::EhFrameHdr,
                Some(alloc_shdr(
                    ".eh_frame_hdr",
                    SHT_PROGBITS,
                    SHF_ALLOC,
                    seg.rodata_off + seg.eh_hdr_off,
                    seg.eh_hdr_len,
                    4,
                )),
            ));
        }
        if tail.has_tdata {
            headers.push((
                Sec::Tdata,
                Some(alloc_shdr(
                    ".tdata",
                    SHT_PROGBITS,
                    SHF_ALLOC | SHF_WRITE | SHF_TLS,
                    seg.tdata_off,
                    seg.tdata_size,
                    seg.tls_align,
                )),
            ));
        }
        if self.loader_tables {
            headers.push((
                Sec::Dynamic,
                Some(Elf64Shdr {
                    sh_link: dynstr_shdr_idx,
                    sh_entsize: ELF64_DYN_SIZE,
                    ..alloc_shdr(
                        ".dynamic",
                        SHT_DYNAMIC,
                        SHF_ALLOC | SHF_WRITE,
                        seg.dynamic_off,
                        seg.dynamic_size,
                        8,
                    )
                }),
            ));
            headers.push((
                Sec::Got,
                Some(Elf64Shdr {
                    sh_entsize: 8,
                    ..alloc_shdr(
                        ".got",
                        SHT_PROGBITS,
                        SHF_ALLOC | SHF_WRITE,
                        seg.got_off,
                        seg.got_size,
                        8,
                    )
                }),
            ));
        }
        headers.push((
            Sec::RelRo,
            family(Sec::RelRo).map(|size| {
                alloc_shdr(
                    ".data.rel.ro",
                    SHT_PROGBITS,
                    if seg.relro_ro {
                        SHF_ALLOC
                    } else {
                        SHF_ALLOC | SHF_WRITE
                    },
                    seg.relro_off,
                    size,
                    seg.data_align,
                )
            }),
        ));
        headers.push((
            Sec::Data,
            family(Sec::Data).map(|size| {
                alloc_shdr(
                    ".data",
                    SHT_PROGBITS,
                    SHF_ALLOC | SHF_WRITE,
                    seg.data_off,
                    size,
                    seg.data_align,
                )
            }),
        ));
        if tail.has_tbss {
            headers.push((
                Sec::Tbss,
                Some(alloc_shdr(
                    ".tbss",
                    SHT_NOBITS,
                    SHF_ALLOC | SHF_WRITE | SHF_TLS,
                    seg.tdata_off + seg.tdata_size,
                    seg.tbss_size,
                    seg.tls_align,
                )),
            ));
        }
        headers.push((
            Sec::Bss,
            family(Sec::Bss).map(|size| {
                alloc_shdr(
                    ".bss",
                    SHT_NOBITS,
                    SHF_ALLOC | SHF_WRITE,
                    seg.bss_off,
                    size,
                    seg.bss_align,
                )
            }),
        ));
        for (kind, shdr) in headers {
            if kind == Sec::Text {
                self.named_shdrs(kind);
            }
            if let Some(shdr) = shdr {
                self.shdr(kind, shdr);
            }
            if matches!(kind, Sec::RoData | Sec::RelRo | Sec::Data | Sec::Bss) {
                self.named_shdrs(kind);
            }
        }
    }

    /// The non-loaded tail: the five `.debug_*` sections under `-g`
    /// (`.debug_frame` carries the CFI an unwinder reads through optimized
    /// frames), the `--emit-relocs` tables against the static symtab's
    /// section symbols, `.comment`, the static symbol table (`sh_info` one
    /// past the last LOCAL, which is every entry), and `.shstrtab` last.
    pub(super) fn emit_tail_headers(&mut self) {
        let tail = &self.tail;
        let unloaded =
            |name: u32, sh_type: u32, sh_flags: u64, off: u64, size: u64, align: u64| Elf64Shdr {
                sh_name: name,
                sh_type,
                sh_flags,
                sh_addr: 0,
                sh_offset: off,
                sh_size: size,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: align,
                sh_entsize: 0,
            };
        let mut headers: Vec<(Sec, Elf64Shdr)> = Vec::new();
        if tail.emit_dwarf {
            let d = &tail.dwarf;
            for (name, off, bytes) in [
                (".debug_info", tail.dwarf_off, &d.debug_info),
                (".debug_abbrev", tail.dwarf_abbrev_off, &d.debug_abbrev),
                (".debug_line", tail.dwarf_line_off, &d.debug_line),
                (".debug_str", tail.dwarf_str_off, &d.debug_str),
                (".debug_frame", tail.dwarf_frame_off, &d.debug_frame),
            ]
            .into_iter()
            .chain(
                (d.other.iter())
                    .zip(&tail.dwarf_other_offs)
                    .map(|((name, bytes), &off)| (name.as_str(), off, bytes)),
            ) {
                headers.push((
                    Sec::Debug,
                    unloaded(
                        self.name_off(name),
                        SHT_PROGBITS,
                        0,
                        off,
                        bytes.len() as u64,
                        1,
                    ),
                ));
            }
        }
        let symtab_shdr_idx = tail.plan.index_of(Sec::Symtab) as u32;
        for (kind, name, off, bytes, target) in [
            (
                Sec::RelaText,
                ".rela.text",
                tail.rela_text_off,
                &tail.rela_text,
                Sec::Text,
            ),
            (
                Sec::RelaData,
                ".rela.data",
                tail.rela_data_off,
                &tail.rela_data,
                Sec::Data,
            ),
        ] {
            if bytes.is_empty() {
                continue;
            }
            headers.push((
                kind,
                Elf64Shdr {
                    sh_link: symtab_shdr_idx,
                    sh_info: tail.plan.family_index(target) as u32,
                    sh_entsize: ELF64_RELA_SIZE,
                    ..unloaded(
                        self.name_off(name),
                        SHT_RELA,
                        SHF_INFO_LINK,
                        off,
                        bytes.len() as u64,
                        8,
                    )
                },
            ));
        }
        headers.push((
            Sec::Comment,
            Elf64Shdr {
                sh_entsize: 1,
                ..unloaded(
                    self.name_off(".comment"),
                    SHT_PROGBITS,
                    SHF_MERGE | SHF_STRINGS,
                    tail.comment_off,
                    tail.comment.len() as u64,
                    1,
                )
            },
        ));
        if let Some(name_idx) = tail.symtab_name_idx {
            headers.push((
                Sec::Symtab,
                Elf64Shdr {
                    sh_link: tail.plan.index_of(Sec::Strtab) as u32,
                    sh_info: tail.symtab_locals,
                    sh_entsize: ELF64_SYM_SIZE,
                    ..unloaded(
                        tail.shstrtab_offsets[name_idx],
                        SHT_SYMTAB,
                        0,
                        tail.symtab_off,
                        tail.symtab.len() as u64,
                        8,
                    )
                },
            ));
            headers.push((
                Sec::Strtab,
                unloaded(
                    tail.shstrtab_offsets[name_idx + 1],
                    SHT_STRTAB,
                    0,
                    tail.strtab_off,
                    tail.strtab.len() as u64,
                    1,
                ),
            ));
        }
        headers.push((
            Sec::Shstrtab,
            unloaded(
                tail.shstrtab_offsets[tail.shstrtab_name_idx],
                SHT_STRTAB,
                0,
                tail.shstrtab_off,
                tail.shstrtab.len() as u64,
                1,
            ),
        ));
        for (kind, shdr) in headers {
            self.shdr(kind, shdr);
        }
        assert_eq!(
            self.shdr_cursor,
            self.tail.plan.len(),
            "section table length differs from the plan"
        );
        debug_assert_eq!(self.out.len() as u64, self.tail.total_filesize);
    }
}

#[allow(clippy::too_many_arguments)]
fn write_phdr(
    out: &mut Vec<u8>,
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
) {
    write_struct(
        out,
        &Elf64Phdr {
            p_type,
            p_flags,
            p_offset,
            p_vaddr,
            p_paddr: p_vaddr,
            p_filesz,
            p_memsz,
            p_align,
        },
    );
}
