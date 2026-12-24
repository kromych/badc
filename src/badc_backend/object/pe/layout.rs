//! Section placement, image addresses, data directories and TLS.

use super::{
    AbsTextField, C5Error, CV_RSDS_HEADER_SIZE, Code, DataRegion, DwarfPeSlot, FILE_ALIGNMENT,
    GuardSlot, GuardTableSymbol, IMAGE_BASE, IMAGE_DEBUG_DIRECTORY_SIZE, IMAGE_SYM_CLASS_EXTERNAL,
    IMAGE_SYM_TYPE_FUNCTION, IMAGE_TLS_DIRECTORY64_SIZE, MAX_SECTION_ALIGNMENT, Machine,
    NamedFamily, NamedOut, PeWriter, SECTION_ALIGNMENT, SectionPlan, Seh, String, Tail, Vec,
    abs_field, build_export_directory, build_pdata, build_reloc_section, compute_tls_layout,
    data_region_addr, format, headers_raw_size, image, plan_idata, round_up, tls_directory_present,
    vec,
};

impl<'a> PeWriter<'a> {
    /// Family whose region holds a named section's bytes.
    fn named_family(&self, n: &crate::badc_codegen::NamedSection) -> NamedFamily {
        if n.bss {
            NamedFamily::Bss
        } else if n.offset < self.layout.ro_len as u64 {
            NamedFamily::RoData
        } else if n.offset < self.layout.relro_total as u64 {
            NamedFamily::RelRo
        } else {
            NamedFamily::Data
        }
    }

    fn head_of(&self, f: NamedFamily, full: u32) -> u32 {
        self.build
            .named_sections
            .iter()
            .filter(|n| self.named_family(n) == f)
            .map(|n| n.offset as u32)
            .min()
            .unwrap_or(full)
    }

    /// The bytes of family `f`, spanning `[base, end)`, past its named sections.
    fn tail_of(&self, f: NamedFamily, base: u32, end: u32) -> Tail {
        let start = (self.build.named_sections.iter())
            .filter(|n| self.named_family(n) == f)
            .map(|n| (n.offset + n.size) as u32)
            .max()
            .map_or(end, |e| e.min(end));
        Tail {
            start: start - base,
            len: end - start,
            at: 0,
        }
    }

    /// RVA of the code body, past the entry stub.
    /// Control Flow Guard's function table (PE/COFF specification 6.11):
    /// the sorted RVAs of every function an indirect call may enter -- what
    /// the link collected, the entry point, the exported functions, and the
    /// stubs of the imports whose address the image takes.
    pub(super) fn guard_table(&self) -> Result<Vec<u8>, C5Error> {
        let build = self.build;
        let Some(link) = &build.guard_cf else {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                "`--guard-cf` takes the call targets a link collects: compile with -c and \
                 link the objects",
            ));
        };
        for symbol in [
            GuardTableSymbol::FidsTable,
            GuardTableSymbol::FidsCount,
            GuardTableSymbol::Flags,
        ] {
            if self.guard_slots(symbol).next().is_none() {
                let name = match symbol {
                    GuardTableSymbol::FidsTable => "__guard_fids_table",
                    GuardTableSymbol::FidsCount => "__guard_fids_count",
                    GuardTableSymbol::Flags => "__guard_flags",
                };
                return Err(C5Error::hard(
                    Code::LINK,
                    format!(
                        "`--guard-cf`: no load-config directory of the image names `{name}`, \
                         so the loader would not find the guard table"
                    ),
                ));
            }
        }
        let body = self.layout.text_rva + self.text_prologue_len;
        let mut rvas: alloc::collections::BTreeSet<u32> =
            link.targets.iter().map(|&off| body + off as u32).collect();
        rvas.insert(self.entry_rva()?);
        let exported = (build.exports.iter())
            .filter_map(|e| build.pc_to_native.get(e.ent_pc).copied())
            .filter(|&off| off != usize::MAX);
        rvas.extend(exported.map(|off| body + off as u32));
        let dynamic = (build.dynamic_exports.iter())
            .filter(|d| d.section == super::super::DynamicExportSection::Text);
        rvas.extend(dynamic.map(|d| body + d.offset as u32));
        let stubs = (build.imports.imports.iter()).zip(&build.plt_trampoline_offsets);
        for (import, stub) in stubs {
            if let Some(stub) = stub
                && link.imports.contains(&import.local_name)
            {
                rvas.insert(body + *stub as u32);
            }
        }
        Ok(rvas.into_iter().flat_map(u32::to_le_bytes).collect())
    }

    /// The data slots naming `symbol` under `--guard-cf`.
    fn guard_slots(&self, symbol: GuardTableSymbol) -> impl Iterator<Item = &GuardSlot> {
        (self.build.guard_cf.iter())
            .filter(|_| self.build.pe.guard_cf)
            .flat_map(|g| &g.slots)
            .filter(move |s| s.symbol == symbol)
    }

    pub(super) fn text_body_rva(&self) -> u32 {
        self.layout.text_rva + self.text_prologue_len
    }

    /// The `_tls_index` the TLS directory names: the link's definition, else
    /// the writer's slot ahead of the directory.
    pub(super) fn tls_index_rva(&self) -> u32 {
        match self.build.tls_index_slot {
            Some(off) => self.data_off_to_rva(off as u32),
            None => self.layout.data_rva + self.layout.tls.tls_index_offset_in_data,
        }
    }

    /// The TLS directory: the link's `_tls_used`, else the writer's place
    /// past the index slot.
    pub(super) fn tls_directory_rva(&self) -> Option<u32> {
        if !tls_directory_present(self.build) {
            return None;
        }
        Some(match self.build.init_fini_arrays.tls_directory {
            Some(off) => self.data_off_to_rva(off as u32),
            None => self.layout.data_rva + self.layout.tls.directory_offset_in_data,
        })
    }

    /// Where the streams landed, for the link map.
    pub(super) fn placement(&self) -> super::super::StreamPlacement {
        let l = &self.layout;
        let va = |rva: u32| IMAGE_BASE + rva as u64;
        let mut data = self.data_regions();
        for r in &mut data {
            r.base += IMAGE_BASE;
        }
        let prologue = va(l.text_rva);
        super::super::StreamPlacement {
            format: match self.machine {
                Machine::X86_64 => "pei-x86-64",
                Machine::Aarch64 => "pei-aarch64-little",
            },
            text: prologue + u64::from(self.text_prologue_len),
            stub: (self.text_prologue_len > 0)
                .then(|| (prologue, prologue + u64::from(self.text_prologue_len))),
            data,
            bss: Some(va(l.data_rva + l.bss_base_in_data)),
            tls: self
                .tls_directory_rva()
                .map(|_| va(l.data_rva + l.tls.tls_init_offset_in_data)),
        }
    }

    /// `IMAGE_TLS_DIRECTORY64`. The whole thread-local block is the
    /// template, with no `SizeOfZeroFill`: the Windows loader sizes a
    /// thread's block from the template alone, so with a zero fill an
    /// access past the template faults or reads another allocation.
    pub(super) fn tls_directory(&self) -> [u8; IMAGE_TLS_DIRECTORY64_SIZE as usize] {
        let l = &self.layout;
        let va = |rva: u32| IMAGE_BASE + rva as u64;
        let start = va(l.data_rva + l.tls.tls_init_offset_in_data);
        let callbacks = (self.build.init_fini_arrays.tls_callbacks)
            .map_or(0, |off| va(self.data_off_to_rva(off as u32)));
        let mut out = [0; IMAGE_TLS_DIRECTORY64_SIZE as usize];
        let fields = [
            start,
            start + self.build.tls_len() as u64,
            va(self.tls_index_rva()),
            callbacks,
        ];
        for (k, f) in fields.into_iter().enumerate() {
            out[k * 8..k * 8 + 8].copy_from_slice(&f.to_le_bytes());
        }
        out
    }

    /// The data families and which sections the image carries, the DWARF
    /// payloads (built first so the section-header count is known before
    /// the layout; empty blobs are dropped, since the loader rejects two
    /// `SizeOfRawData == 0` sections sharing an RVA), then `.text`,
    /// `.pdata` and `.idata`.
    pub(super) fn layout_code_sections(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let section_align = (build.named_sections.iter())
            .chain(&build.named_code_sections)
            .map(|n| n.align as usize)
            .chain([
                build.text_align,
                crate::badc_codegen::layout::bss_image_align(build.data_align),
            ])
            .fold(SECTION_ALIGNMENT as usize, usize::max)
            .next_power_of_two();
        if section_align > MAX_SECTION_ALIGNMENT as usize {
            return Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "PE: section alignment {section_align} exceeds the {MAX_SECTION_ALIGNMENT} \
                     bytes the loader places an image on"
                ),
            ));
        }
        // A named code section takes a header of its own from a section
        // boundary, which the link aligned it to.
        if let Some(n) = (build.named_code_sections.iter())
            .find(|n| !n.offset.is_multiple_of(section_align as u64))
        {
            return Err(Self::internal(format!(
                "PE: code section `{}` at text offset {:#x} is off the {section_align:#x} section alignment",
                n.name, n.offset
            )));
        }
        let l = &mut self.layout;
        l.section_align = section_align as u32;
        l.ro_len = build.data_ro_len.min(build.data.len()) as u32;
        l.relro_total = build
            .data_relro_len
            .clamp(build.data_ro_len, build.data.len()) as u32;
        l.relro_size = l.relro_total - l.ro_len;
        l.file_data_len = build.data.len() as u32;
        let (ro_len, relro_total, file_data_len) = (l.ro_len, l.relro_total, l.file_data_len);
        let ro_head = self.head_of(NamedFamily::RoData, ro_len);
        let relro_head_len = self.head_of(NamedFamily::RelRo, relro_total) - ro_len;
        let data_head_len = self.head_of(NamedFamily::Data, file_data_len) - relro_total;
        let bss_head = self.head_of(NamedFamily::Bss, build.bss_size as u32);
        let mut ro_tail = self.tail_of(NamedFamily::RoData, 0, ro_len);
        let mut relro_tail = self.tail_of(NamedFamily::RelRo, ro_len, relro_total);
        let data_tail = self.tail_of(NamedFamily::Data, relro_total, file_data_len);
        let bss_tail = self.tail_of(NamedFamily::Bss, 0, build.bss_size as u32);
        let l = &mut self.layout;
        l.ro_head = ro_head;
        l.relro_head_len = relro_head_len;
        l.data_head_len = data_head_len;
        l.bss_head = bss_head;
        // Each data region starts on the image's alignment, keeping residues.
        l.data_align = crate::badc_codegen::layout::data_image_align(build.data_align) as u32;
        let ro_end = ro_tail.place(ro_head, l.data_align);
        l.relro_base_in_rdata = if relro_head_len > 0 {
            round_up(ro_end, l.data_align)
        } else {
            ro_end
        };
        l.rdata_prefix_len = relro_tail.place(l.relro_base_in_rdata + relro_head_len, l.data_align);
        (l.ro_tail, l.relro_tail, l.data_tail, l.bss_tail) =
            (ro_tail, relro_tail, data_tail, bss_tail);
        l.jt_base_in_rdata = if build.rodata.bytes.is_empty() {
            l.rdata_prefix_len
        } else {
            round_up(l.rdata_prefix_len, 8)
        };
        l.text_rva = l.section_align;
        l.text_size = (self.text_prologue_len + build.text.len() as u32)
            .max(self.stub_at + self.stub.bytes.len() as u32);
        // A scope table names `__C_specific_handler` by its stub in the image,
        // or an input's definition.
        let handler = (build
            .imports
            .imports
            .iter()
            .zip(&build.plt_trampoline_offsets))
        .find(|(i, _)| i.local_name == "__C_specific_handler")
        .and_then(|(_, off)| *off)
        .or(build.seh_handler);
        let seh = match handler {
            Some(stub) => Seh {
                rows: &build.seh_rows,
                handler: stub as u32,
            },
            None if build.seh_rows.is_empty() => Seh {
                rows: &[],
                handler: 0,
            },
            None => {
                return Err(C5Error::hard(
                    Code::UNSUPPORTED,
                    "a `__try` region in a PE image written without a link: \
                     compile with -c and link the object",
                ));
            }
        };
        // The stub's record spans the padding up to the code behind it.
        let stub_len = match self.stub_at {
            0 => self.text_prologue_len,
            _ => self.stub.bytes.len() as u32,
        };
        let stub = (self.stub_at, stub_len, &self.stub);
        let pdata = build_pdata(
            self.machine,
            l.text_rva,
            l.text_size,
            self.text_prologue_len,
            stub,
            &build.fn_unwind,
            &build.a64_unwind,
            &build.early_returns,
            &build.pe_unwind,
            seh,
        )?;
        // The unwind data follows the jump tables, as link.exe and lld-link
        // place `.xdata` in `.rdata`; `.pdata` holds the array alone.
        l.xdata_base_in_rdata = round_up(l.jt_base_in_rdata + build.rodata.bytes.len() as u32, 4);
        l.xdata = pdata.xdata;
        l.pdata_xdata_slots = pdata.xdata_slots;
        l.pdata_info_slots = pdata.info_slots;
        l.pdata_bytes = pdata.bytes;
        l.provenance = super::super::provenance_comment();
        l.marker_base_in_rdata = round_up(l.xdata_base_in_rdata + l.xdata.len() as u32, 8);
        l.rdata_size = l.marker_base_in_rdata + l.provenance.len() as u32;
        if let Some(path) = &build.pdb_path {
            l.debug_dir_base_in_rdata = round_up(l.rdata_size, 4);
            l.debug_dir =
                vec![0; IMAGE_DEBUG_DIRECTORY_SIZE + CV_RSDS_HEADER_SIZE + path.len() + 1];
            l.rdata_size = l.debug_dir_base_in_rdata + l.debug_dir.len() as u32;
        }
        if build.pe.guard_cf {
            let table = self.guard_table()?;
            let l = &mut self.layout;
            l.guard_base_in_rdata = round_up(l.rdata_size, 4);
            l.rdata_size = l.guard_base_in_rdata + table.len() as u32;
            l.guard_table = table;
        }
        let l = &mut self.layout;
        l.rdata_present = l.rdata_size > 0;
        l.data_present = data_head_len + data_tail.len + bss_head + bss_tail.len > 0
            || tls_directory_present(build);
        l.reloc_present = tls_directory_present(build)
            || !build.data_relocs.is_empty()
            || !build.code_relocs.is_empty()
            || !build.label_relocs.is_empty()
            || !build.text_abs_relocs.is_empty()
            || !build.image_base_slots.is_empty()
            || build.pe.guard_cf;
        l.edata_present = !build.exports.is_empty()
            || !build.dynamic_exports.is_empty()
            || !build.forwarded_exports.is_empty();
        l.dwarf_present = cfg!(feature = "debuginfo") && build.debug_info;
        let text_vmaddr = IMAGE_BASE + (l.text_rva + self.text_prologue_len) as u64;
        let raw = image::image_dwarf(program, build, self.target, text_vmaddr, None, None)?;
        l.dwarf_blobs = [
            (".debug_info", raw.debug_info),
            (".debug_abbrev", raw.debug_abbrev),
            (".debug_line", raw.debug_line),
            (".debug_str", raw.debug_str),
            (".debug_frame", raw.debug_frame),
        ]
        .into_iter()
        .map(|(name, bytes)| (name.into(), bytes))
        .chain(
            raw.other
                .into_iter()
                .map(|(name, bytes)| (name.into(), bytes)),
        )
        .collect();
        let dwarf_section_count = if l.dwarf_present {
            l.dwarf_blobs.iter().filter(|(_, b)| !b.is_empty()).count()
        } else {
            0
        };
        l.plan = SectionPlan {
            rdata: l.rdata_present,
            data: l.data_present,
            reloc: l.reloc_present,
            edata: l.edata_present,
            rsrc: !build.resources.is_empty(),
            dwarf: dwarf_section_count,
            named: build.named_sections.iter().filter(|n| n.size > 0).count(),
            named_code: (build.named_code_sections.iter())
                .filter(|n| n.size > 0)
                .count(),
        };
        l.headers_size = headers_raw_size(&l.plan) as u32;
        l.text_file_off = l.headers_size;
        l.text_raw_size = round_up(l.text_size, FILE_ALIGNMENT);
        l.pdata_rva = round_up(l.text_rva + l.text_size, l.section_align);
        l.pdata_file_off = l.text_file_off + l.text_raw_size;
        l.pdata_raw_size = round_up(l.pdata_bytes.len() as u32, FILE_ALIGNMENT);
        l.idata_rva = round_up(l.pdata_rva + l.pdata_bytes.len() as u32, l.section_align);
        l.idata_file_off = l.pdata_file_off + l.pdata_raw_size;
        l.idata = plan_idata(
            &self.dlls,
            &self.imports,
            &self.build.import_hints,
            l.idata_rva,
        );
        l.idata_raw_size = round_up(l.idata.bytes.len() as u32, FILE_ALIGNMENT);
        Ok(())
    }

    /// `.rdata`, `.data` (the writable head, then under TLS the 4-byte
    /// `_tls_index` slot, the 40-byte `IMAGE_TLS_DIRECTORY64` and the TLS
    /// template, then the zero-fill tail) and the named sections, each on
    /// its own RVA past `.data` since a PE section RVA is
    /// SectionAlignment-aligned and cannot sit inside its family's range.
    pub(super) fn layout_data_sections(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &mut self.layout;
        l.rdata_rva = round_up(l.idata_rva + l.idata.bytes.len() as u32, l.section_align);
        l.rdata_file_off = l.idata_file_off + l.idata_raw_size;
        l.rdata_raw_size = if l.rdata_present {
            round_up(l.rdata_size, FILE_ALIGNMENT)
        } else {
            0
        };
        let user_data_end = l.data_tail.place(l.data_head_len, l.data_align);
        l.tls = compute_tls_layout(build, user_data_end);
        l.data_size = user_data_end + l.tls.tls_blob_size;
        let bss_align = crate::badc_codegen::layout::bss_image_align(build.data_align) as u32;
        l.bss_base_in_data = if l.bss_head + l.bss_tail.len > 0 {
            round_up(l.data_size, bss_align)
        } else {
            l.data_size
        };
        l.data_vsize = (l.bss_tail).place(l.bss_base_in_data + l.bss_head, bss_align);
        l.data_rva = if l.rdata_present {
            round_up(l.rdata_rva + l.rdata_size, l.section_align)
        } else {
            l.rdata_rva
        };
        l.data_file_off = l.rdata_file_off + l.rdata_raw_size;
        l.data_raw_size = if l.data_present {
            round_up(l.data_size, FILE_ALIGNMENT)
        } else {
            0
        };
        let mut rva = if l.data_present {
            round_up(l.data_rva + l.data_vsize, l.section_align)
        } else {
            l.data_rva
        };
        let mut file_off = l.data_file_off + l.data_raw_size;
        let (ro_len, relro_total) = (l.ro_len as u64, l.relro_total as u64);
        let named_out: Vec<NamedOut<'a>> = build
            .named_sections
            .iter()
            .map(|n| {
                let family = if n.bss {
                    NamedFamily::Bss
                } else if n.offset < ro_len {
                    NamedFamily::RoData
                } else if n.offset < relro_total {
                    NamedFamily::RelRo
                } else {
                    NamedFamily::Data
                };
                let size = n.size as u32;
                let raw_size = if family == NamedFamily::Bss {
                    0
                } else {
                    round_up(size, FILE_ALIGNMENT)
                };
                let out = NamedOut {
                    name: &n.name,
                    family,
                    start: n.offset as u32,
                    size,
                    rva,
                    file_off: if raw_size > 0 { file_off } else { 0 },
                    raw_size,
                };
                // An empty section takes no header, as the loader maps the
                // sections back to back; its bounds name where the next starts.
                if size > 0 {
                    rva = round_up(rva + size, l.section_align);
                }
                file_off += raw_size;
                out
            })
            .collect();
        l.named_file_end =
            l.data_file_off + l.data_raw_size + named_out.iter().map(|n| n.raw_size).sum::<u32>();
        l.named_rva_end = if named_out.is_empty() {
            l.data_rva + l.data_vsize
        } else {
            rva
        };
        l.named_out = named_out;
        if let Some(md) = &build.merged_dwarf {
            // `.debug_info`, then the other sections after the fixed five.
            let lists = core::iter::once((0, &md.debug_info_data_relocs))
                .chain((md.other.iter().enumerate()).map(|(k, s)| (5 + k, &s.data_relocs)));
            for (at, relocs) in lists {
                let mut bytes = core::mem::take(&mut self.layout.dwarf_blobs[at].1);
                for r in relocs {
                    super::super::apply_merged_dwarf_data_reloc(&mut bytes, r, &|off| {
                        IMAGE_BASE + self.data_off_to_rva(off as u32) as u64
                    })?;
                }
                self.layout.dwarf_blobs[at].1 = bytes;
            }
        }
        Ok(())
    }

    /// `S + A` for a target at data-stream offset `target` whose symbol `S`
    /// sits at `anchor`: signed, since it may lie below the image base.
    pub(super) fn anchored_rva(&self, anchor: u64, target: u64) -> i64 {
        i64::from(self.data_off_to_rva(anchor as u32)) + target.wrapping_sub(anchor) as i64
    }

    /// RVA of a data-stream offset: the named section covering it, else its
    /// family's region.
    pub(super) fn data_off_to_rva(&self, off: u32) -> u32 {
        let l = &self.layout;
        let named_base = |n: &NamedOut| -> u32 {
            n.start
                + if n.family == NamedFamily::Bss {
                    l.file_data_len
                } else {
                    0
                }
        };
        if let Some(n) = l
            .named_out
            .iter()
            .find(|n| off >= named_base(n) && off <= named_base(n) + n.size)
        {
            return n.rva + (off - named_base(n));
        }
        data_region_addr(&self.data_regions(), off as u64) as u32
    }

    /// The data stream's family regions at their RVAs, each closed at its
    /// family's head: a group's extent is closed at both ends, so an offset
    /// at one group's end names that group, and the padding a moved run
    /// left behind resolves to the head's end. A family's tail is its own region.
    fn data_regions(&self) -> Vec<DataRegion> {
        let l = &self.layout;
        let region = |start: u32, base: u32, len: u32| DataRegion {
            start: start as u64,
            base: base as u64,
            len: len as u64,
        };
        let tail = |t: Tail, family: u32, section: u32| {
            (t.len > 0).then(|| region(family + t.start, section + t.at, t.len))
        };
        let mut regions = vec![region(0, l.rdata_rva, l.ro_head)];
        regions.extend(tail(l.ro_tail, 0, l.rdata_rva));
        regions.push(region(
            l.ro_len,
            l.rdata_rva + l.relro_base_in_rdata,
            l.relro_head_len,
        ));
        regions.extend(tail(l.relro_tail, l.ro_len, l.rdata_rva));
        regions.push(region(l.relro_total, l.data_rva, l.data_head_len));
        regions.extend(tail(l.data_tail, l.relro_total, l.data_rva));
        regions.push(region(
            l.file_data_len,
            l.data_rva + l.bss_base_in_data,
            l.bss_head,
        ));
        regions.extend(tail(l.bss_tail, l.file_data_len, l.data_rva));
        regions
    }

    /// `.reloc` (one `IMAGE_BASE_RELOCATION` block per page holding an
    /// absolute pointer: the TLS directory's three VAs, the template's
    /// address constants, every pointer initializer, and the absolute
    /// fields in `.text`) and `.edata`, the export directory with every
    /// export resolved to its RVA.
    pub(super) fn layout_reloc_and_export_sections(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let machine = self.machine;
        let text_body_rva = self.text_body_rva();
        let text_abs_fields: Vec<AbsTextField> = build
            .text_abs_relocs
            .iter()
            .map(|r| {
                let site_off = r.site_text_offset as usize + self.text_prologue_len as usize;
                let (width, check) = abs_field(machine, r.rtype).ok_or_else(|| {
                    Self::internal(format!(
                        "PE: text absolute field {site_off:#x} carries relocation type {} with no \
                         field width",
                        r.rtype
                    ))
                })?;
                let target_rva = if r.target_in_text {
                    i64::from(text_body_rva) + r.target_offset as i64
                } else {
                    self.anchored_rva(r.target_anchor, r.target_offset)
                };
                Ok(AbsTextField {
                    site_off,
                    site_rva: self.layout.text_rva + site_off as u32,
                    width,
                    check,
                    target_rva,
                })
            })
            .collect::<Result<_, C5Error>>()?;
        let tls_sites = image::tls_reloc_sites(
            "PE",
            build,
            &|off| IMAGE_BASE + self.data_off_to_rva(off as u32) as u64,
            IMAGE_BASE + text_body_rva as u64,
            Some(IMAGE_BASE),
        )?;
        let l = &self.layout;
        let reloc_present = l.reloc_present;
        let (reloc_rva, reloc_file_off) = if reloc_present {
            (round_up(l.named_rva_end, l.section_align), l.named_file_end)
        } else {
            (0, 0)
        };
        let image_addr_slots: Vec<_> = (build.image_base_slots.iter().copied())
            .chain(self.guard_slots(GuardTableSymbol::FidsTable).map(|s| {
                crate::badc_codegen::ImageBaseSlot {
                    data_offset: s.data_offset,
                    addend: s.addend,
                }
            }))
            .collect();
        let reloc_bytes: Vec<u8> = if reloc_present {
            build_reloc_section(
                l.data_rva,
                &|off| self.data_off_to_rva(off),
                &l.tls,
                self.tls_directory_rva(),
                build.init_fini_arrays.tls_callbacks.is_some(),
                &build.data_relocs,
                &build.code_relocs,
                &build.label_relocs,
                &image_addr_slots,
                &text_abs_fields,
                &tls_sites,
            )
        } else {
            Vec::new()
        };
        let reloc_size = reloc_bytes.len() as u32;
        let reloc_raw_size = if reloc_present {
            round_up(reloc_size, FILE_ALIGNMENT)
        } else {
            0
        };
        let edata_present = l.edata_present;
        let edata_rva: u32 = if edata_present {
            round_up(
                if reloc_present {
                    reloc_rva + reloc_size
                } else if l.data_present || !l.named_out.is_empty() {
                    l.named_rva_end
                } else if l.rdata_present {
                    l.rdata_rva + l.rdata_size
                } else {
                    l.idata_rva + l.idata.bytes.len() as u32
                },
                l.section_align,
            )
        } else {
            0
        };
        let edata_file_off: u32 = if edata_present {
            if reloc_present {
                reloc_file_off + reloc_raw_size
            } else if l.data_present || !l.named_out.is_empty() {
                l.named_file_end
            } else {
                l.rdata_file_off + l.rdata_raw_size
            }
        } else {
            0
        };
        let edata_bytes: Vec<u8> = if edata_present {
            let mut entries: Vec<(String, u32)> = Vec::new();
            for exp in &build.exports {
                let native_off = build
                    .pc_to_native
                    .get(exp.ent_pc)
                    .copied()
                    .unwrap_or(usize::MAX);
                if native_off == usize::MAX {
                    return Err(Self::internal(format!(
                        "PE: exported function `{}` (bc PC {}) doesn't \
                     align with any native instruction",
                        exp.name, exp.ent_pc
                    )));
                }
                entries.push((exp.name.clone(), text_body_rva + native_off as u32));
            }
            for d in &build.dynamic_exports {
                if entries.iter().any(|(n, _)| n == &d.name) {
                    continue;
                }
                let rva = match d.section {
                    super::super::DynamicExportSection::Text => text_body_rva + d.offset as u32,
                    super::super::DynamicExportSection::Data => {
                        if !l.data_present {
                            return Err(Self::internal(format!(
                                "PE: data export `{}` without a .data section",
                                d.name
                            )));
                        }
                        self.data_off_to_rva(d.offset as u32)
                    }
                    super::super::DynamicExportSection::Tls => {
                        return Err(Self::internal(format!(
                            "PE: thread-local export `{}` has no export form",
                            d.name
                        )));
                    }
                };
                entries.push((d.name.clone(), rva));
            }
            build_export_directory(
                edata_rva,
                entries,
                &build.forwarded_exports,
                &build.export_forms,
                build.shared_lib_name.as_deref(),
            )?
        } else {
            Vec::new()
        };
        let edata_raw_size = if edata_present {
            round_up(edata_bytes.len() as u32, FILE_ALIGNMENT)
        } else {
            0
        };
        let l = &mut self.layout;
        l.text_abs_fields = text_abs_fields;
        l.tls_sites = tls_sites;
        l.reloc_rva = reloc_rva;
        l.reloc_file_off = reloc_file_off;
        l.reloc_bytes = reloc_bytes;
        l.reloc_raw_size = reloc_raw_size;
        l.edata_rva = edata_rva;
        l.edata_file_off = edata_file_off;
        l.edata_bytes = edata_bytes;
        l.edata_raw_size = edata_raw_size;
        if l.plan.rsrc {
            let (end_rva, end_file) = l.end_before_rsrc();
            l.rsrc_rva = round_up(end_rva, l.section_align);
            l.rsrc_file_off = end_file;
            l.rsrc_bytes = super::super::pe_rsrc::build_rsrc(l.rsrc_rva, &build.resources)?;
            l.rsrc_raw_size = round_up(l.rsrc_bytes.len() as u32, FILE_ALIGNMENT);
        }
        Ok(())
    }

    /// The DWARF sections past the last loaded one, each named through the
    /// COFF string table (`/<offset>`, the mingw-w64 convention for names
    /// over 8 bytes, with `number_of_symbols = 0` unless the trampoline
    /// symbols below are present) and `MEM_DISCARDABLE`; then the COFF
    /// symbol table naming each PLT trampoline, which a debugger's `b
    /// malloc` resolves to, and its string table at the file tail, each
    /// with the sizes the headers read.
    pub(super) fn layout_dwarf_and_coff(&mut self) {
        let build = self.build;
        let text_body_rva = self.text_body_rva();
        let l = &mut self.layout;
        (l.pre_dwarf_end_rva, l.pre_dwarf_end_file_off) = if l.plan.rsrc {
            (
                l.rsrc_rva + l.rsrc_bytes.len() as u32,
                l.rsrc_file_off + l.rsrc_raw_size,
            )
        } else {
            l.end_before_rsrc()
        };
        let emit_plt_coff_symbols = !build.plt_trampoline_offsets.is_empty();
        let need_coff_strtab = l.dwarf_present || emit_plt_coff_symbols;
        let mut coff_strtab: Vec<u8> = Vec::new();
        if need_coff_strtab {
            coff_strtab.extend_from_slice(&0u32.to_le_bytes());
        }
        let mut dwarf_sections: Vec<DwarfPeSlot> = Vec::new();
        if l.dwarf_present {
            let mut next_rva = round_up(l.pre_dwarf_end_rva, l.section_align);
            let mut next_file_off = l.pre_dwarf_end_file_off;
            for (long_name, bytes) in l.dwarf_blobs.iter() {
                if bytes.is_empty() {
                    continue;
                }
                let strtab_offset = coff_strtab.len() as u32;
                coff_strtab.extend_from_slice(long_name.as_bytes());
                coff_strtab.push(0);
                let mut name_field = [0u8; 8];
                let formatted = format!("/{strtab_offset}");
                let n = formatted.len().min(8);
                name_field[..n].copy_from_slice(&formatted.as_bytes()[..n]);
                let raw_size = round_up(bytes.len() as u32, FILE_ALIGNMENT);
                dwarf_sections.push(DwarfPeSlot {
                    name: name_field,
                    rva: next_rva,
                    file_off: next_file_off,
                    bytes: bytes.clone(),
                });
                next_rva = round_up(next_rva + raw_size, l.section_align);
                next_file_off += raw_size;
            }
        }
        l.dwarf_end_file_off = dwarf_sections
            .last()
            .map(|s| s.file_off + round_up(s.bytes.len() as u32, FILE_ALIGNMENT))
            .unwrap_or(l.pre_dwarf_end_file_off);
        l.dwarf_end_rva = dwarf_sections
            .last()
            .map(|s| round_up(s.rva + s.bytes.len() as u32, l.section_align))
            .unwrap_or(l.pre_dwarf_end_rva);
        l.dwarf_sections = dwarf_sections;
        // One `IMAGE_SYMBOL` per trampoline, `IMAGE_SYM_CLASS_EXTERNAL` so
        // name lookups keep it (some tool versions filter STATIC out of `b
        // malloc`).
        let mut coff_symbols: Vec<u8> = Vec::new();
        if emit_plt_coff_symbols {
            for (imp, off) in build
                .imports
                .imports
                .iter()
                .zip(build.plt_trampoline_offsets.iter())
            {
                let Some(tramp_offset) = *off else {
                    continue;
                };
                let trampoline_rva = text_body_rva + tramp_offset as u32;
                let mut name_field = [0u8; 8];
                let name_bytes = imp.local_name.as_bytes();
                if name_bytes.len() <= 8 {
                    name_field[..name_bytes.len()].copy_from_slice(name_bytes);
                } else {
                    let strtab_offset = coff_strtab.len() as u32;
                    coff_strtab.extend_from_slice(name_bytes);
                    coff_strtab.push(0);
                    name_field[0..4].copy_from_slice(&0u32.to_le_bytes());
                    name_field[4..8].copy_from_slice(&strtab_offset.to_le_bytes());
                }
                coff_symbols.extend_from_slice(&name_field);
                coff_symbols.extend_from_slice(&trampoline_rva.to_le_bytes());
                coff_symbols.extend_from_slice(&1u16.to_le_bytes()); // .text = section 1
                coff_symbols.extend_from_slice(&IMAGE_SYM_TYPE_FUNCTION.to_le_bytes());
                coff_symbols.push(IMAGE_SYM_CLASS_EXTERNAL);
                coff_symbols.push(0); // no aux entries
            }
        }
        if need_coff_strtab {
            let strtab_size = coff_strtab.len() as u32;
            coff_strtab[..4].copy_from_slice(&strtab_size.to_le_bytes());
        }
        l.coff_symtab_file_off = if need_coff_strtab {
            l.dwarf_end_file_off
        } else {
            0
        };
        l.coff_strtab_file_off = if need_coff_strtab {
            l.coff_symtab_file_off + coff_symbols.len() as u32
        } else {
            0
        };
        l.total_file_size =
            (l.dwarf_end_file_off + coff_symbols.len() as u32 + coff_strtab.len() as u32) as usize;
        l.image_size = if l.dwarf_present {
            l.dwarf_end_rva
        } else if l.plan.rsrc {
            round_up(l.rsrc_rva + l.rsrc_bytes.len() as u32, l.section_align)
        } else if l.edata_present {
            round_up(l.edata_rva + l.edata_bytes.len() as u32, l.section_align)
        } else if l.reloc_present {
            round_up(l.reloc_rva + l.reloc_bytes.len() as u32, l.section_align)
        } else if l.data_present || !l.named_out.is_empty() {
            round_up(l.named_rva_end, l.section_align)
        } else if l.rdata_present {
            round_up(l.rdata_rva + l.rdata_size, l.section_align)
        } else {
            round_up(l.idata_rva + l.idata.bytes.len() as u32, l.section_align)
        };
        l.coff_strtab = coff_strtab;
        l.coff_symbols = coff_symbols;
    }
}
