//! Segment placement, section planning and symbol table layout.

use super::{
    BuildId, C5Error, Code, DataRegion, ELF_HEADER_SIZE, ELF64_RELA_SIZE, ELF64_SHDR_SIZE,
    ELF64_SYM_SIZE, Elf64Sym, ElfImageWriter, Entry, FILE_TAIL_ALIGN, Machine,
    N_BASE_PROGRAM_HEADERS, N_INTERP_PROGRAM_HEADERS, N_LOADER_PROGRAM_HEADERS, NamedOut,
    PROGRAM_HEADER_SIZE, RELRO_EMPTY_END_ALIGN, RelativeSite, RelativeSlot, SHN_ABS, STB_GLOBAL,
    STB_LOCAL, STT_FUNC, STT_OBJECT, STT_SECTION, Sec, SectionPlan, SectionsPresent, Vec,
    build_plt_symtab, data_region_addr, eh_frame_hdr_len, emit_entry_adapter, emit_start_stub,
    format, image, import_slot_relocated, pad_with_traps, round_up, seg_align, segment_vaddr,
    text_body_len, text_boundaries, write_struct,
};

impl<'a> ElfImageWriter<'a> {
    /// The segment layout. Under `DT_RELR` the packed size depends on the
    /// fixups' addresses and the addresses on the sizes before them, so the
    /// layout repeats until the words and the RELA remainder it assumed are
    /// the ones it yields; a shift of whole pages leaves both unchanged.
    pub(super) fn lay_out(&mut self) -> Result<(), C5Error> {
        for _ in 0..4 {
            self.layout_text_segment();
            self.layout_data_segments()?;
            if !self.relr {
                return Ok(());
            }
            let sites = self.relative_sites()?;
            let mut addrs: Vec<u64> = sites.iter().map(|s| s.at).filter(|a| a % 8 == 0).collect();
            addrs.sort_unstable();
            let words = super::super::relr::encode_relr(&addrs, 8);
            let n_rela = sites.len() - addrs.len();
            let stable = words.len() == self.relr_words.len() && n_rela == self.n_rela_relative;
            self.relr_words = words;
            self.n_rela_relative = n_rela;
            if stable {
                return Ok(());
            }
        }
        Err(Self::internal(String::from(
            "ELF image: the DT_RELR layout did not settle",
        )))
    }

    /// How many load-time `R_*_RELATIVE` fixups the image needs.
    pub(super) fn n_relative_sites(&self) -> usize {
        let build = self.build;
        if !self.emit_dyn {
            return 0;
        }
        build.data_relocs.len()
            + build.code_relocs.len()
            + build.label_relocs.len()
            + build.tls_data_relocs.len()
            + build.tls_code_relocs.len()
    }

    /// The load-time `R_*_RELATIVE` fixups at the current layout: every
    /// internal absolute pointer in static data and in the TLS template,
    /// the latter sited at the template so the per-thread copies are made
    /// from relocated bytes.
    pub(super) fn relative_sites(&self) -> Result<Vec<RelativeSite>, C5Error> {
        let build = self.build;
        let mut sites = Vec::with_capacity(self.n_relative_sites());
        if !self.emit_dyn {
            return Ok(sites);
        }
        let data = |off: u64, addend: u64| RelativeSite {
            at: self.data_off_to_vaddr(off),
            addend,
            slot: RelativeSlot::Data(off),
        };
        for r in &build.data_relocs {
            let addend = self
                .data_off_to_vaddr(r.target_anchor)
                .wrapping_add(r.target_offset.wrapping_sub(r.target_anchor));
            sites.push(data(r.data_offset, addend));
        }
        for r in &build.code_relocs {
            let ent_pc = r.target_ent_pc as usize;
            let Some(native_off) = build.native_entry(ent_pc) else {
                return Err(C5Error::internal(format!(
                    "ELF: code reloc references missing ent_pc {ent_pc}"
                )));
            };
            let at = (self.text_vmaddr() + native_off as u64).wrapping_add_signed(r.addend);
            sites.push(data(r.data_offset, at));
        }
        for r in &build.label_relocs {
            sites.push(data(r.data_offset, self.text_vmaddr() + r.text_offset));
        }
        let tdata_vmaddr = self.va(self.seg.tdata_off);
        for (off, absolute) in self.tls_reloc_sites()? {
            sites.push(RelativeSite {
                at: tdata_vmaddr + off as u64,
                addend: absolute,
                slot: RelativeSlot::Tls(off as u64),
            });
        }
        Ok(sites)
    }

    /// Whether a fixup goes to `.relr.dyn`.
    pub(super) fn in_relr(&self, site: &RelativeSite) -> bool {
        self.relr && site.at.is_multiple_of(8)
    }

    /// The r-x segment: header, program headers, `.interp`, `.dynsym`,
    /// `.dynstr`, `.hash`, the version sections when any import carries a
    /// requirement, `.rela.dyn`, then the code blob (`_start` stub,
    /// alignment pad, `build.text`) at the alignment its input sections
    /// claim.
    fn layout_text_segment(&mut self) {
        let build = self.build;
        let machine = self.machine;
        let placed = self.placed();
        let interpreted = self.interpreted();
        // A position-independent image turns each internal absolute pointer
        // in static data into an R_*_RELATIVE fixup so it tracks the load
        // base; under `DT_RELR` the aligned ones move to `.relr.dyn`.
        let n_relative = if self.relr {
            self.n_rela_relative
        } else {
            self.n_relative_sites()
        };
        let relr_size = self.relr_words.len() as u64 * 8;
        let n_got_slots = self.n_got_slots() as u64;
        let n_tls_relocs = self.tls_got_relocs().0.len() as u64;
        let dynamic = &self.dynamic;
        let seg = &mut self.seg;
        seg.has_tls = build.tls_len() > 0;
        seg.ro_len = build.data_ro_len.min(build.data.len()) as u64;
        seg.relro_total = build
            .data_relro_len
            .clamp(build.data_ro_len, build.data.len()) as u64;
        seg.relro_size = seg.relro_total - seg.ro_len;
        let relro = seg.ro_len..seg.relro_total;
        let loader_writes_relro = (build.data_relocs.iter().map(|r| r.data_offset))
            .chain(build.code_relocs.iter().map(|r| r.data_offset))
            .chain(build.label_relocs.iter().map(|r| r.data_offset))
            .chain(build.data_import_binds.iter().map(|b| b.data_offset))
            .any(|off| relro.contains(&off));
        seg.relro_ro = placed || (seg.relro_size > 0 && !loader_writes_relro);
        seg.jt_len = build.rodata.bytes.len() as u64;
        seg.jt_off = if seg.jt_len > 0 {
            round_up(seg.ro_len, 8)
        } else {
            seg.ro_len
        };
        seg.rodata_len = seg.jt_off + seg.jt_len;
        seg.eh_hdr_len = eh_frame_hdr_len(build);
        seg.eh_hdr_off = round_up(seg.rodata_len, 4);
        seg.ro_total = if seg.eh_hdr_len > 0 {
            seg.eh_hdr_off + seg.eh_hdr_len
        } else {
            seg.rodata_len
        };
        seg.has_rodata = seg.ro_total > 0 || (seg.relro_ro && seg.relro_size > 0);
        seg.n_program_headers = N_BASE_PROGRAM_HEADERS
            + if self.loader_tables {
                N_LOADER_PROGRAM_HEADERS
            } else {
                0
            }
            + if interpreted {
                N_INTERP_PROGRAM_HEADERS
            } else {
                0
            }
            + if seg.has_tls { 1 } else { 0 }
            + if seg.has_rodata && !placed { 1 } else { 0 }
            + u64::from(seg.eh_hdr_len > 0);
        let note_len = build.elf.build_id.note_len() as u64;
        seg.n_program_headers += u64::from(note_len > 0);
        seg.phoff = ELF_HEADER_SIZE;
        seg.phsize = seg.n_program_headers * PROGRAM_HEADER_SIZE;
        seg.note_off = seg.phoff + seg.phsize;
        seg.interp_off = if note_len > 0 {
            round_up(seg.note_off + note_len, 8)
        } else {
            seg.note_off
        };
        seg.dynsym_off = seg.interp_off + dynamic.interp.len() as u64;
        seg.dynstr_off = seg.dynsym_off + dynamic.dynsym.len() as u64;
        seg.hash_off = seg.dynstr_off + dynamic.dynstr.len() as u64;
        let after_hash = seg.hash_off + dynamic.hash.len() as u64;
        seg.gnu_version_off = after_hash;
        seg.gnu_version_r_off = if dynamic.has_versions {
            round_up(seg.gnu_version_off + dynamic.gnu_version.len() as u64, 8)
        } else {
            after_hash
        };
        seg.rela_off = if dynamic.has_versions {
            round_up(
                seg.gnu_version_r_off + dynamic.gnu_version_r.len() as u64,
                8,
            )
        } else {
            after_hash
        };
        let shared = build.output_kind == super::super::OutputKind::SharedLibrary;
        let unrelocated = (dynamic.import_kinds.iter())
            .filter(|&&k| !import_slot_relocated(k, shared))
            .count() as u64;
        seg.rela_size = (n_got_slots - unrelocated
            + n_tls_relocs
            + n_relative as u64
            + build.copy_relocs.len() as u64
            + build.data_import_binds.len() as u64
            + build.tls_data_import_binds.len() as u64)
            * ELF64_RELA_SIZE;
        seg.relr_off = seg.rela_off + seg.rela_size;
        seg.relr_size = relr_size;
        seg.code_off = round_up(seg.relr_off + seg.relr_size, self.text_align);
        let blob_len = self.stub_len.max(self.stub_at + self.stub_body) as usize + build.text.len();
        let mut code: Vec<u8> = Vec::with_capacity(blob_len);
        let trailing = self.stub_len == 0;
        if trailing {
            code.extend_from_slice(&build.text);
            if self.stub_body > 0 {
                pad_with_traps(machine, &mut code, self.stub_at as usize);
            }
        }
        match self.entry {
            Entry::Exports | Entry::Program => {}
            Entry::Adapter(entry_off) => emit_entry_adapter(
                machine,
                build.abi,
                &mut code,
                self.stub_len + entry_off,
                seg.code_off + self.stub_at,
            ),
            Entry::Stub { libc_exit } => {
                seg.exit_call_offset = emit_start_stub(
                    machine,
                    build.abi,
                    &mut code,
                    self.stub_len + build.entry_offset as u64,
                    libc_exit,
                );
            }
        }
        if !trailing {
            pad_with_traps(machine, &mut code, self.stub_len as usize);
            code.extend_from_slice(&build.text);
        }
        seg.segment1_filesize = seg.code_off + code.len() as u64;
        seg.code = code;
        seg.align = build.elf.max_page_size.unwrap_or(seg_align(machine));
    }

    /// The read-only image (`build.data[..data_ro_len]`, which holds no
    /// relocated slot, plus the switch tables at an 8-aligned tail), then
    /// the rw segment: `.dynamic`, `.got`, the relro region under
    /// `PT_GNU_RELRO`, `.data` at its base alignment, `.tdata`, and the
    /// zero-fill `.tbss` and `.bss` tail the loader reserves through
    /// `p_memsz > p_filesz`.
    ///
    /// A position-independent image gives the read-only bytes a load of
    /// their own, keeping them non-executable as well as non-writable. A
    /// placed one takes the two-segment form `ld` and the script engine
    /// produce: the read-only bytes join the read-execute load, and the
    /// read-write load's address rather than its file offset steps over
    /// its p_align, so the loads still land on separate pages and the file
    /// holds no page-sized hole -- 64K per boundary on aarch64. Its relro
    /// region joins the read-execute load too: every slot in it holds a
    /// link-time address and the loader writes none of them, so nothing
    /// needs `PT_GNU_RELRO` to re-protect it, which a static image lacks.
    /// A position-independent image's relro region joins its read-only load
    /// on the same condition. Each load's `p_align` covers its strictest
    /// content.
    fn layout_data_segments(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let placed = self.placed();
        let dynamic_size = if self.loader_tables {
            self.dynamic_section(false).len() as u64
        } else {
            0
        };
        let n_got_slots = self.n_got_slots() as u64;
        let n_tls_got_words = self.n_tls_got_words() as u64;
        let text_align = self.text_align;
        let seg = &mut self.seg;
        seg.data_align = crate::badc_codegen::layout::data_image_align(build.data_align) as u64;
        seg.tls_align = crate::badc_codegen::layout::tls_image_align(build.tls_align) as u64;
        let data_load_align = seg.align.max(seg.data_align.next_power_of_two());
        seg.rw_seg_align = data_load_align.max(seg.tls_align);
        seg.code_seg_align = seg.align.max(text_align);
        let widest = seg.rw_seg_align.max(seg.code_seg_align);
        if !seg.base.is_multiple_of(widest) {
            return Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "ELF: section alignment {widest} exceeds the {:#x} boundary the image is \
                     linked at",
                    seg.base
                ),
            ));
        }
        if placed {
            seg.rodata_off = if seg.ro_total > 0 {
                round_up(seg.segment1_filesize, seg.data_align)
            } else {
                seg.segment1_filesize
            };
            seg.rodata_end = seg.rodata_off + seg.ro_total;
            seg.relro_off = if seg.relro_size > 0 {
                round_up(seg.rodata_end, seg.data_align)
            } else {
                seg.rodata_end
            };
            if seg.ro_total + seg.relro_size > 0 {
                seg.code_seg_align = seg.code_seg_align.max(data_load_align);
            }
            seg.segment1_filesize = seg.relro_off + seg.relro_size;
            seg.segment2_off = round_up(seg.segment1_filesize, seg.data_align);
            seg.rw_bias = seg.rw_seg_align;
        } else {
            seg.ro_seg_align = data_load_align;
            let ro_load = seg.ro_total + if seg.relro_ro { seg.relro_size } else { 0 };
            seg.rodata_off = if ro_load > 0 {
                round_up(seg.segment1_filesize, seg.ro_seg_align)
            } else {
                round_up(seg.segment1_filesize, seg.align)
            };
            let mut ro_end = seg.rodata_off + seg.ro_total;
            if seg.relro_ro {
                seg.relro_off = round_up(ro_end, seg.data_align);
                ro_end = seg.relro_off + seg.relro_size;
            }
            seg.rodata_end = if ro_load > 0 {
                round_up(ro_end, seg.align)
            } else {
                seg.rodata_off
            };
            seg.segment2_off = seg.rodata_end;
        }
        seg.dynamic_off = seg.segment2_off;
        seg.dynamic_size = dynamic_size;
        seg.got_off = seg.dynamic_off + seg.dynamic_size;
        seg.got_size = (n_got_slots + n_tls_got_words) * 8;
        let got_end = seg.got_off + seg.got_size;
        // The rw load's relro part: `.dynamic`, `.got` and, in a
        // position-independent image, the relro region.
        let rw_relro_size = if seg.relro_ro { 0 } else { seg.relro_size };
        if !seg.relro_ro {
            seg.relro_off = if seg.relro_size > 0 {
                round_up(got_end, seg.data_align)
            } else {
                got_end
            };
        }
        let relro_end_align = if !self.loader_tables {
            seg.data_align
        } else if rw_relro_size > 0 {
            seg.align
        } else {
            RELRO_EMPTY_END_ALIGN
        };
        let rw_relro_start = if seg.relro_ro { got_end } else { seg.relro_off };
        seg.relro_end = round_up(rw_relro_start + rw_relro_size, relro_end_align);
        seg.data_off = round_up(seg.relro_end, seg.data_align);
        seg.data_size = build.data.len() as u64 - seg.relro_total;
        // The TLS template starts on the image's alignment, so the loader
        // places each thread's copy at the offset the code computed:
        // `tp - roundup(memsz, p_align)` below the thread pointer on
        // x86_64, `roundup(16, p_align)` above it on aarch64.
        seg.tdata_off = if seg.has_tls {
            round_up(seg.data_off + seg.data_size, seg.tls_align)
        } else {
            seg.data_off + seg.data_size
        };
        seg.tdata_size = build.tls_init_size as u64;
        seg.tbss_size = build.tls_len() as u64 - seg.tdata_size;
        seg.segment2_filesize = seg.tdata_off + seg.tdata_size - seg.segment2_off;
        seg.bss_align = crate::badc_codegen::layout::bss_image_align(build.data_align) as u64;
        seg.bss_off = seg.segment2_off + seg.segment2_filesize + seg.tbss_size;
        if build.bss_size > 0 {
            seg.bss_off = round_up(seg.bss_off, seg.bss_align);
        }
        seg.file_data_len = build.data.len() as u64;
        seg.segment2_memsize = seg.bss_off - seg.segment2_off + build.bss_size as u64;
        // The DWARF / section-header tail past here carries no PT_LOAD, so
        // it needs only the file alignment, not the 64K one that would pad
        // every aarch64 binary with a second hole.
        seg.segment2_end = round_up(seg.segment2_off + seg.segment2_filesize, FILE_TAIL_ALIGN);
        self.seg.bss_vmaddr = self.va(self.seg.bss_off);
        Ok(())
    }

    /// The data stream's regions at their runtime addresses: the read-only
    /// prefix, the relro region, `.data`, `.bss`.
    fn data_regions(&self) -> [DataRegion; 4] {
        let seg = &self.seg;
        let open = |start, base| DataRegion {
            start,
            base,
            len: u64::MAX,
        };
        [
            open(0, self.va(seg.rodata_off)),
            open(seg.ro_len, self.va(seg.relro_off)),
            open(seg.relro_total, self.va(seg.data_off)),
            open(seg.file_data_len, seg.bss_vmaddr),
        ]
    }

    pub(super) fn data_off_to_vaddr(&self, off: u64) -> u64 {
        data_region_addr(&self.data_regions(), off)
    }

    /// Where the streams landed, for the link map.
    pub(super) fn placement(&self) -> super::super::StreamPlacement {
        let seg = &self.seg;
        super::super::StreamPlacement {
            format: match (self.machine, self.build.elf_class) {
                (Machine::X86_64, crate::badc_backend::object::elf_class::ElfClass::Elf32) => {
                    "elf32-i386"
                }
                (Machine::X86_64, _) => "elf64-x86-64",
                (Machine::Aarch64, _) => "elf64-littleaarch64",
            },
            text: self.text_vmaddr(),
            stub: self.stub_range(),
            data: self.data_regions().to_vec(),
            bss: Some(seg.bss_vmaddr),
            tls: seg.has_tls.then(|| self.va(seg.tdata_off)),
        }
    }

    /// The section a data-stream byte falls in.
    fn data_slot(&self, off: u64) -> Sec {
        let seg = &self.seg;
        if off < seg.ro_len {
            Sec::RoData
        } else if off < seg.relro_total {
            Sec::RelRo
        } else if off < seg.file_data_len {
            Sec::Data
        } else {
            Sec::Bss
        }
    }

    /// The DWARF sections.
    pub(super) fn build_dwarf(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let text_vmaddr = self.text_vmaddr();
        let elf_target = match self.machine {
            Machine::Aarch64 => super::super::Target::LinuxAarch64,
            Machine::X86_64 => super::super::Target::LinuxX64,
        };
        let emit_dwarf = build.debug_info;
        let start_stub_range = self.stub_range();
        let dwarf = image::image_dwarf(
            program,
            build,
            elf_target,
            text_vmaddr,
            start_stub_range,
            Some(&|off| self.data_off_to_vaddr(off)),
        )?;
        let tail = &mut self.tail;
        tail.emit_dwarf = emit_dwarf;
        tail.start_stub_range = start_stub_range;
        tail.dwarf_off = self.seg.segment2_end;
        tail.dwarf_abbrev_off = tail.dwarf_off + dwarf.debug_info.len() as u64;
        tail.dwarf_line_off = tail.dwarf_abbrev_off + dwarf.debug_abbrev.len() as u64;
        tail.dwarf_str_off = tail.dwarf_line_off + dwarf.debug_line.len() as u64;
        tail.dwarf_frame_off = tail.dwarf_str_off + dwarf.debug_str.len() as u64;
        let mut at = tail.dwarf_frame_off + dwarf.debug_frame.len() as u64;
        tail.dwarf_other_offs = (dwarf.other.iter())
            .map(|(_, bytes)| {
                let off = at;
                at += bytes.len() as u64;
                off
            })
            .collect();
        tail.dwarf = dwarf;
        Ok(())
    }

    /// Which optional sections the image carries, where each named section
    /// lands (the family whose region holds its bytes; a bss name's offset
    /// is already relative to the zero-fill region), the plan that numbers
    /// every header, and the section symbols the `--emit-relocs` payloads
    /// reference.
    pub(super) fn plan_section_table(&mut self) {
        let build = self.build;
        let interpreted = self.interpreted();
        let seg = &self.seg;
        let mut named_out: Vec<NamedOut> = build
            .named_sections
            .iter()
            .map(|n| {
                let (slot, off) = if n.bss {
                    (Sec::Bss, seg.bss_off + n.offset)
                } else if n.offset < seg.ro_len {
                    (Sec::RoData, seg.rodata_off + n.offset)
                } else if n.offset < seg.relro_total {
                    (Sec::RelRo, seg.relro_off + n.offset - seg.ro_len)
                } else {
                    (Sec::Data, seg.data_off + n.offset - seg.relro_total)
                };
                NamedOut {
                    name: &n.name,
                    slot,
                    addr: segment_vaddr(seg, off),
                    off,
                    size: n.size,
                    align: n.align.max(1),
                    bss: n.bss,
                    write: n.write,
                }
            })
            .collect();
        let code_off = seg.code_off + self.stub_len;
        named_out.extend((build.named_code_sections.iter()).map(|n| NamedOut {
            name: &n.name,
            slot: Sec::Text,
            addr: segment_vaddr(seg, code_off + n.offset),
            off: code_off + n.offset,
            size: n.size,
            align: n.align.max(1),
            bss: false,
            write: false,
        }));
        named_out.sort_by_key(|n| n.addr);
        self.tail.named_out = named_out;
        let families = [Sec::RoData, Sec::RelRo, Sec::Data, Sec::Bss];
        let [rodata, relro, data, bss] = families.map(|slot| self.family_header(slot));
        let [named_rodata, named_relro, named_data, named_bss] =
            families.map(|slot| self.named_in(slot).count());
        let named_text = self.named_in(Sec::Text).count();
        let text_head = self.text_head();
        let seg = &self.seg;
        let tail = &mut self.tail;
        tail.er_text = build
            .emitted_relocs
            .iter()
            .filter(|r| matches!(r.site, crate::badc_codegen::EmitStream::Text))
            .collect();
        tail.er_data = build
            .emitted_relocs
            .iter()
            .filter(|r| matches!(r.site, crate::badc_codegen::EmitStream::Data))
            .collect();
        let has_rela_text = !tail.er_text.is_empty();
        let has_rela_data = !tail.er_data.is_empty();
        tail.emit_symtab = !build.plt_trampoline_offsets.is_empty()
            || has_rela_text
            || has_rela_data
            || !build.image_symbols.is_empty();
        tail.has_relro = seg.relro_size > 0;
        tail.has_data = seg.data_size > 0;
        tail.has_tdata = seg.has_tls && seg.tdata_size > 0;
        tail.has_tbss = seg.has_tls && seg.tbss_size > 0;
        tail.has_bss = build.bss_size > 0;
        tail.plan = SectionPlan::new(SectionsPresent {
            dynamic: self.loader_tables,
            interp: interpreted,
            versions: self.dynamic.has_versions,
            build_id: build.elf.build_id != BuildId::None,
            relr: self.relr,
            rodata,
            eh_frame_hdr: seg.eh_hdr_len > 0,
            tdata: tail.has_tdata,
            relro,
            data,
            tbss: tail.has_tbss,
            bss,
            dwarf: if tail.emit_dwarf {
                5 + tail.dwarf.other.len()
            } else {
                0
            },
            rela_text: has_rela_text,
            rela_data: has_rela_data,
            plt_symtab: tail.emit_symtab,
            named_text,
            named_rodata,
            named_relro,
            named_data,
            named_bss,
        });
        tail.sec_syms = if has_rela_text || has_rela_data {
            let mut v = alloc::vec![(Sec::Text, segment_vaddr(seg, seg.code_off + text_head))];
            if seg.rodata_len > 0 {
                v.push((Sec::RoData, segment_vaddr(seg, seg.rodata_off)));
            }
            if tail.has_relro {
                v.push((Sec::RelRo, segment_vaddr(seg, seg.relro_off)));
            }
            if tail.has_data {
                v.push((Sec::Data, segment_vaddr(seg, seg.data_off)));
            }
            if tail.has_bss {
                v.push((Sec::Bss, seg.bss_vmaddr));
            }
            let names_got = build
                .emitted_relocs
                .iter()
                .any(|r| r.target == crate::badc_codegen::EmitTarget::GotBase);
            if self.loader_tables && names_got {
                v.push((Sec::Got, segment_vaddr(seg, seg.got_off)));
            }
            v
        } else {
            Vec::new()
        };
    }

    pub(super) fn named_in(&self, slot: Sec) -> impl Iterator<Item = &NamedOut<'a>> {
        self.tail.named_out.iter().filter(move |n| n.slot == slot)
    }

    /// The family header stops where its first named section begins; the
    /// alignment padding behind the last one is a gap, as between any two
    /// sections.
    pub(super) fn family_size(&self, slot: Sec, full: u64, base: u64) -> u64 {
        match self.named_in(slot).map(|n| n.addr).min() {
            Some(first) => first - base,
            None => full,
        }
    }

    /// A family's full extent and its region's address.
    pub(super) fn family_extent(&self, slot: Sec) -> (u64, u64) {
        let seg = &self.seg;
        match slot {
            Sec::RoData => (seg.rodata_len, self.va(seg.rodata_off)),
            Sec::RelRo => (seg.relro_size, self.va(seg.relro_off)),
            Sec::Data => (seg.data_size, self.va(seg.data_off)),
            _ => (self.build.bss_size as u64, seg.bss_vmaddr),
        }
    }

    /// Whether the family takes a header: bytes precede its first named
    /// section.
    pub(super) fn family_header(&self, slot: Sec) -> bool {
        let (full, base) = self.family_extent(slot);
        self.family_size(slot, full, base) > 0
    }

    /// Symbol index of a target stream's section symbol.
    fn sec_sym_idx(&self, sec: Sec) -> u64 {
        1 + self
            .tail
            .sec_syms
            .iter()
            .position(|&(s, _)| s == sec)
            .unwrap() as u64
    }

    /// Section and section-relative offset of a data-stream byte: read-only
    /// prefix, relro, `.data`, then the zero-fill region.
    fn map_data_off(&self, d: u64) -> (Sec, u64) {
        let seg = &self.seg;
        match self.data_slot(d) {
            Sec::RoData => (Sec::RoData, d),
            Sec::RelRo => (Sec::RelRo, d - seg.ro_len),
            Sec::Data => (Sec::Data, d - seg.relro_total),
            _ => (Sec::Bss, d - seg.file_data_len),
        }
    }

    /// An `--emit-relocs` table: each resolved relocation re-emitted
    /// against the section symbol of its target stream, with the addend
    /// rebased into that section.
    fn build_rela(&self, list: &[&crate::badc_codegen::EmittedFinalReloc]) -> Vec<u8> {
        use crate::badc_codegen::elf_reloc_types::{R_X86_64_GOTPC32, R_X86_64_GOTPC64};
        use crate::badc_codegen::{EmitStream, EmitTarget};
        let got_sym = self.tail.sec_syms.iter().position(|&(s, _)| s == Sec::Got);
        let got_vaddr = self.va(self.seg.got_off) as i64;
        let mut b = Vec::with_capacity(list.len() * ELF64_RELA_SIZE as usize);
        for r in list {
            let site_vaddr = match r.site {
                EmitStream::Text => self.text_vmaddr() + r.site_offset,
                EmitStream::Data => {
                    let (sec, off) = self.map_data_off(r.site_offset);
                    let base = self
                        .tail
                        .sec_syms
                        .iter()
                        .find(|&&(s, _)| s == sec)
                        .map(|&(_, v)| v)
                        .unwrap_or(0);
                    base + off
                }
            };
            let (sym, addend) = match r.target {
                EmitTarget::Stream(EmitStream::Text) => {
                    let text_head = self.text_head() as i64;
                    (
                        self.sec_sym_idx(Sec::Text),
                        self.stub_len as i64 + r.addend - text_head,
                    )
                }
                EmitTarget::Stream(EmitStream::Data) => {
                    let (sec, off) = self.map_data_off(r.addend as u64);
                    (self.sec_sym_idx(sec), off as i64)
                }
                EmitTarget::GotBase => match got_sym {
                    Some(i) => (1 + i as u64, r.addend),
                    // With no section at the base, the GOTPC forms add it
                    // themselves and any other form takes its address.
                    None if matches!(r.rtype, R_X86_64_GOTPC32 | R_X86_64_GOTPC64)
                        && self.machine == Machine::X86_64 =>
                    {
                        (0, r.addend)
                    }
                    None => (0, got_vaddr + r.addend),
                },
                EmitTarget::Absolute => (0, r.addend),
            };
            b.extend_from_slice(&site_vaddr.to_le_bytes());
            b.extend_from_slice(&((sym << 32) | r.rtype as u64).to_le_bytes());
            b.extend_from_slice(&addend.to_le_bytes());
        }
        b
    }

    /// The `--emit-relocs` tables and the static `.symtab` + `.strtab`: one
    /// local `STT_FUNC` per PLT trampoline (so a debugger's `b malloc`
    /// resolves to the trampoline) and per defined function, the section
    /// symbols the relocation tables reference right after the sentinel,
    /// `_GLOBAL_OFFSET_TABLE_`, and the entry stub as
    /// `_start`, the name crt1's entry has, unless the program defines one.
    pub(super) fn build_static_symtab(&mut self) {
        let build = self.build;
        let rela_text = self.build_rela(&self.tail.er_text);
        let rela_data = self.build_rela(&self.tail.er_data);
        let trampoline_size: u64 = match self.machine {
            Machine::Aarch64 => 12, // adrp + ldr + br
            Machine::X86_64 => 6,   // jmp qword ptr [rip+disp32]
        };
        let text_vmaddr = self.text_vmaddr();
        let text_shndx = self.dynamic.text_shndx;
        let image_rows = self.image_symbol_rows();
        let entry_stub = (self.stub_body > 0 && !image_rows.iter().any(|(n, _)| *n == "_start"))
            .then(|| (self.va(self.seg.code_off) + self.stub_at, self.stub_body));
        let tail = &mut self.tail;
        let (mut symtab, mut strtab) = if !build.plt_trampoline_offsets.is_empty() {
            build_plt_symtab(build, text_vmaddr, trampoline_size, text_shndx)
        } else if tail.emit_symtab {
            let mut st = Vec::with_capacity(ELF64_SYM_SIZE as usize);
            write_struct(
                &mut st,
                &Elf64Sym {
                    st_name: 0,
                    st_info: 0,
                    st_other: 0,
                    st_shndx: 0,
                    st_value: 0,
                    st_size: 0,
                },
            );
            (st, alloc::vec![0u8])
        } else {
            (Vec::new(), alloc::vec![0u8])
        };
        if tail.emit_symtab && !tail.sec_syms.is_empty() {
            let mut prefix: Vec<u8> =
                Vec::with_capacity(tail.sec_syms.len() * ELF64_SYM_SIZE as usize);
            for &(sec, vaddr) in &tail.sec_syms {
                write_struct(
                    &mut prefix,
                    &Elf64Sym {
                        st_name: 0,
                        st_info: STT_SECTION,
                        st_other: 0,
                        st_shndx: tail.plan.family_index(sec),
                        st_value: vaddr,
                        st_size: 0,
                    },
                );
            }
            let at = ELF64_SYM_SIZE as usize;
            symtab.splice(at..at, prefix);
        }
        if !symtab.is_empty() && self.seg.got_size > 0 {
            let st_name = strtab.len() as u32;
            strtab.extend_from_slice(b"_GLOBAL_OFFSET_TABLE_\0");
            write_struct(
                &mut symtab,
                &Elf64Sym {
                    st_name,
                    st_info: STT_OBJECT,
                    st_other: 0,
                    st_shndx: tail.plan.index_of(Sec::Got),
                    st_value: segment_vaddr(&self.seg, self.seg.got_off),
                    st_size: 0,
                },
            );
        }
        let mut locals = symtab.len() as u64 / ELF64_SYM_SIZE;
        if !symtab.is_empty() {
            for (name, mut sym) in image_rows {
                sym.st_name = strtab.len() as u32;
                strtab.extend_from_slice(name.as_bytes());
                strtab.push(0);
                locals += u64::from(sym.st_info >> 4 == STB_LOCAL);
                write_struct(&mut symtab, &sym);
            }
            if let Some((st_value, st_size)) = entry_stub {
                let st_name = strtab.len() as u32;
                strtab.extend_from_slice(b"_start\0");
                write_struct(
                    &mut symtab,
                    &Elf64Sym {
                        st_name,
                        st_info: (STB_GLOBAL << 4) | STT_FUNC,
                        st_other: 0,
                        st_shndx: text_shndx,
                        st_value,
                        st_size,
                    },
                );
            }
        }
        tail.symtab_locals = locals as u32;
        tail.rela_text = rela_text;
        tail.rela_data = rela_data;
        tail.symtab = symtab;
        tail.strtab = strtab;
    }

    /// The linked image's symbols as `.symtab` entries awaiting their names,
    /// locals first: an address in the image, or a thread-local's offset in
    /// the TLS segment. A function the input gave no size spans to the next
    /// body, as the unlinked table sizes it.
    fn image_symbol_rows(&self) -> Vec<(&'a str, Elf64Sym)> {
        use crate::badc_codegen::SymbolPlace;
        let build = self.build;
        let boundaries = text_boundaries(build);
        let plan = &self.tail.plan;
        let data_place = |off: u64| {
            let addr = self.data_off_to_vaddr(off);
            (addr, self.data_addr_shndx(addr, off))
        };
        build
            .image_symbols
            .iter()
            .map(|s| {
                let (st_value, st_shndx) = match s.place {
                    SymbolPlace::Text(o) => (self.text_vmaddr() + o, self.text_shndx_at(o)),
                    SymbolPlace::Data(o) => data_place(o),
                    SymbolPlace::Bss(o) => data_place(build.data.len() as u64 + o),
                    SymbolPlace::Tls(o) if (o as usize) < build.tls_init_size => {
                        (o, plan.index_of(Sec::Tdata))
                    }
                    SymbolPlace::Tls(o) => (o, plan.index_of(Sec::Tbss)),
                    SymbolPlace::Abs(v) => (v, SHN_ABS),
                };
                let st_size = match s.place {
                    SymbolPlace::Text(o) if s.size == 0 && s.info & 0xf == STT_FUNC => {
                        text_body_len(&boundaries, o)
                    }
                    _ => s.size,
                };
                let sym = Elf64Sym {
                    st_name: 0,
                    st_info: s.info,
                    st_other: s.other,
                    st_shndx,
                    st_value,
                    st_size,
                };
                (s.name.as_str(), sym)
            })
            .collect()
    }

    /// File offsets of everything past the DWARF, and `.shstrtab`.
    pub(super) fn layout_tail(&mut self) {
        let (build, relr) = (self.build, self.relr);
        let eh_frame_hdr = self.seg.eh_hdr_len > 0;
        let tail = &mut self.tail;
        let post_dwarf_off = match (tail.dwarf_other_offs.last(), tail.dwarf.other.last()) {
            (Some(&off), Some((_, bytes))) => off + bytes.len() as u64,
            _ => tail.dwarf_frame_off + tail.dwarf.debug_frame.len() as u64,
        };
        let has_rela = !tail.rela_text.is_empty() || !tail.rela_data.is_empty();
        let post_rela_off = if has_rela {
            tail.rela_text_off = round_up(post_dwarf_off, 8);
            tail.rela_data_off = tail.rela_text_off + tail.rela_text.len() as u64;
            tail.rela_data_off + tail.rela_data.len() as u64
        } else {
            tail.rela_text_off = post_dwarf_off;
            tail.rela_data_off = post_dwarf_off;
            post_dwarf_off
        };
        // The producer fingerprint in the `.ident` form, past the loaded
        // image so `.text` stays instruction-pure.
        tail.comment = super::super::provenance_comment();
        tail.comment_off = post_rela_off;
        let post_comment_off = tail.comment_off + tail.comment.len() as u64;
        if tail.emit_symtab {
            tail.symtab_off = round_up(post_comment_off, 8);
            tail.strtab_off = tail.symtab_off + tail.symtab.len() as u64;
            tail.shstrtab_off = tail.strtab_off + tail.strtab.len() as u64;
        } else {
            tail.symtab_off = post_comment_off;
            tail.strtab_off = post_comment_off;
            tail.shstrtab_off = post_comment_off;
        }
        let mut names: Vec<&'a str> = Vec::with_capacity(19);
        names.extend_from_slice(&[
            "",
            ".interp",
            ".dynsym",
            ".dynstr",
            ".hash",
            ".gnu.version",
            ".gnu.version_r",
            ".rela.dyn",
            ".text",
            ".rodata",
            ".tdata",
            ".dynamic",
            ".got",
            ".data.rel.ro",
            ".data",
            ".tbss",
            ".bss",
            ".comment",
        ]);
        if build.elf.build_id != BuildId::None {
            names.push(".note.gnu.build-id");
        }
        if relr {
            names.push(".relr.dyn");
        }
        if eh_frame_hdr {
            names.push(".eh_frame_hdr");
        }
        for n in &tail.named_out {
            names.push(n.name);
        }
        if tail.emit_dwarf {
            names.extend_from_slice(&[
                ".debug_info",
                ".debug_abbrev",
                ".debug_line",
                ".debug_str",
                ".debug_frame",
            ]);
            // `image_dwarf` keeps the merged sections' order and names.
            if let Some(md) = &build.merged_dwarf {
                names.extend(md.other.iter().map(|s| s.name.as_str()));
            }
        }
        if !tail.rela_text.is_empty() {
            names.push(".rela.text");
        }
        if !tail.rela_data.is_empty() {
            names.push(".rela.data");
        }
        tail.symtab_name_idx = if tail.emit_symtab {
            names.push(".symtab");
            names.push(".strtab");
            Some(names.len() - 2)
        } else {
            None
        };
        tail.shstrtab_name_idx = names.len();
        names.push(".shstrtab");
        let mut shstrtab: Vec<u8> = Vec::new();
        let mut offsets: Vec<u32> = Vec::with_capacity(names.len());
        for s in &names {
            offsets.push(shstrtab.len() as u32);
            shstrtab.extend_from_slice(s.as_bytes());
            shstrtab.push(0);
        }
        tail.shdr_off = round_up(tail.shstrtab_off + shstrtab.len() as u64, 8);
        tail.total_filesize = tail.shdr_off + tail.plan.len() as u64 * ELF64_SHDR_SIZE;
        tail.shstrtab_names = names;
        tail.shstrtab = shstrtab;
        tail.shstrtab_offsets = offsets;
    }

    /// A section name's `.shstrtab` offset, by catalog position.
    pub(super) fn name_off(&self, name: &str) -> u32 {
        let i = self
            .tail
            .shstrtab_names
            .iter()
            .position(|&s| s == name)
            .expect("section name in catalog");
        self.tail.shstrtab_offsets[i]
    }

    /// Header index for a data-stream byte: the named section holding it,
    /// else the family whose region it falls in.
    pub(super) fn data_addr_shndx(&self, addr: u64, off: u64) -> u16 {
        let slot = self.data_slot(off);
        let plan = &self.tail.plan;
        if plan.count(slot) == 0 {
            return plan.holder_of(slot);
        }
        let base = plan.index_of(slot);
        match self
            .named_in(slot)
            .position(|n| addr >= n.addr && addr < n.addr + n.size)
        {
            Some(k) => base + u16::from(self.family_header(slot)) + k as u16,
            None => base,
        }
    }
}
