//! Place named code, data, assembler sections and other writer payloads.

use super::TablePlacement;
use super::{
    BTreeMap, C5Error, CarveRange, Code, DATA_REL_RO_SECTION, ElfClass, Machine, NamedDataObj,
    NamedShape, RODATA_SECTION, RelocWriter, SHF_ALLOC, SHF_EXECINSTR, SHF_GROUP, SHF_MERGE,
    SHF_STRINGS, SHF_WRITE, SHT_FINI_ARRAY, SHT_INIT_ARRAY, SHT_LLVM_DEPENDENT_LIBRARIES,
    SHT_NOBITS, SHT_NOTE, SHT_PREINIT_ARRAY, SHT_PROGBITS, SectionGroup, String, Vec,
    asm_section_err, asm_section_flags, build_gnu_property_note, carve_anonymous_const_data,
    check_section_count, format, is_bss_family, member_group, pe_special_section_letters,
    plan_data_layout, relocated_data_offsets, round_up,
};

impl<'a> RelocWriter<'a> {
    /// Reserve a table entry's `base` for `len` bytes at `align`.
    fn place_in_entry(&mut self, e: usize, align: u64, len: u64) -> u64 {
        let sizes = &mut self.layout.sizes;
        if sizes.len() <= e {
            sizes.resize(e + 1, 0);
        }
        let base = round_up(sizes[e], align);
        sizes[e] = base + len;
        base
    }

    /// Functions with a section attribute were grouped at the `.text`
    /// tail by the emission-order pass; each group's byte range moves
    /// into its named section, and `.text` keeps only the default
    /// prefix (plus the trailing version marker).
    /// TODO: `.debug_info` / `.debug_line` still describe carved
    /// functions at their pre-carve `.text` offsets.
    pub(super) fn plan_text_carve(&mut self) -> Result<(), C5Error> {
        use crate::badc_codegen::symbol::SymbolClass;
        let (program, build) = (self.program, self.build);
        let fn_section: BTreeMap<&str, &str> = program
            .symbols
            .iter()
            .filter(|s| {
                s.class == SymbolClass::Fun as i64 && s.defined_here && s.section_name.is_some()
            })
            .map(|s| (s.link_name(), s.section_name.as_deref().unwrap_or("")))
            .collect();
        // The emitted code ends at the last recorded native offset; the
        // version marker sits past it and stays in `.text`.
        let code_end = build
            .pc_to_native
            .last()
            .copied()
            .unwrap_or(build.text.len());
        let mut text_groups: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
        let area_start: BTreeMap<usize, usize> = build
            .patchable_entries
            .iter()
            .map(|a| (a.func, a.start))
            .collect();
        let func_start = |i: usize| -> Option<usize> {
            if let Some(&start) = area_start.get(&i) {
                return Some(start);
            }
            build
                .func_ent_pcs
                .get(i)
                .and_then(|&pc| build.pc_to_native.get(pc).copied())
                .filter(|&off| off != usize::MAX)
        };
        let count = build.func_ent_pcs.len();
        let mut section_of: Vec<Option<&str>> = (0..count)
            .map(|i| {
                build
                    .func_names
                    .get(i)
                    .and_then(|n| fn_section.get(n.as_str()).copied())
            })
            .collect();
        // A funclet, a scope-table row's handler, goes with its function.
        let index_at = |at: u32| (0..count).find(|&i| func_start(i) == Some(at as usize));
        for r in &build.seh_rows {
            if let (Some(f), Some(h)) = (index_at(r.func), r.handler.and_then(index_at)) {
                section_of[h] = section_of[h].or(section_of[f]);
            }
        }
        for (i, sec) in section_of.into_iter().enumerate() {
            let Some(sec) = sec else {
                continue;
            };
            let lo = func_start(i).unwrap_or(usize::MAX);
            let hi = func_start(i + 1).unwrap_or(code_end).min(code_end);
            if lo == usize::MAX || lo >= hi {
                continue;
            }
            let g = text_groups.entry(sec).or_insert((lo, hi));
            g.0 = g.0.min(lo);
            g.1 = g.1.max(hi);
        }
        let groups: BTreeMap<_, _> = program
            .symbols
            .iter()
            .filter_map(|s| Some((s.section_name.as_deref()?, member_group(s)?)))
            .collect();
        let text_align = build.text_align.max(16) as u64;
        for (sec, (lo, hi)) in &text_groups {
            let shape = self.named_shape(sec, true, SHF_ALLOC | SHF_EXECINSTR)?;
            let carve = &mut self.layout.carve;
            let e = carve
                .table
                .get_or_insert_in(
                    &shape.name,
                    groups.get(sec),
                    None,
                    SHT_PROGBITS,
                    shape.flags,
                    text_align,
                )
                .map_err(Self::internal)?;
            carve.table.entries[e].entsize = shape.entsize;
            carve.text_ranges.push(CarveRange {
                old_lo: *lo as u64,
                old_hi: *hi as u64,
                new_base: 0,
                entry: e,
            });
        }
        let carve = &mut self.layout.carve;
        carve.text_ranges.sort_by_key(|r| r.old_lo);
        // The groups must tile the `.text` tail: every carved byte sits
        // past every default-section function, and no two groups
        // interleave.
        if let Some(first) = carve.text_ranges.first() {
            carve.text_keep_len = first.old_lo as usize;
            let mut prev_hi = first.old_lo;
            for r in &carve.text_ranges {
                if r.old_lo != prev_hi {
                    return Err(Self::internal(format!(
                        "named-section text groups are not contiguous at offset {}",
                        r.old_lo
                    )));
                }
                prev_hi = r.old_hi;
            }
            if prev_hi as usize != code_end {
                return Err(Self::internal(format!(
                    "named-section text groups do not end at the code tail ({prev_hi} vs {code_end})"
                )));
            }
        } else {
            carve.text_keep_len = build.text.len();
        }
        Ok(())
    }

    /// The ELF section a placement in `name` takes: on Mach-O, a section
    /// specifier's; else `name` with `flags`, zero-fill for a `.bss` name.
    fn named_shape(&self, name: &str, code: bool, flags: u64) -> Result<NamedShape, C5Error> {
        use crate::badc_codegen::target::BinaryFormat;
        if self.target.binary_format() != BinaryFormat::MachO || !name.contains(',') {
            return Ok(NamedShape::plain(name, flags));
        }
        let err = |text: String| C5Error::hard(Code::OBJECT_FORMAT, text);
        let spec = crate::badc_codegen::mach_o_name::MachOSection::parse(name)
            .map_err(|why| err(format!("mach-o section specifier `{name}` {why}")))?;
        let form = spec.elf_form(code).map_err(err)?;
        let (flags, _) = asm_section_flags(&form.name, &form.flags, false)?;
        Ok(NamedShape {
            name: form.name,
            flags,
            nobits: form.nobits,
            entsize: u64::from(form.entsize),
        })
    }

    /// Data objects, in declaration order so the in-section packing matches
    /// the emission order a toolchain assembler produces.
    pub(super) fn plan_named_data(&mut self) -> Result<Vec<NamedDataObj>, C5Error> {
        use crate::badc_codegen::symbol::Linkage;
        use crate::badc_codegen::symbol::SymbolClass;
        let (program, build) = (self.program, self.build);
        let reloc_slots = relocated_data_offsets(program, &build.label_relocs);
        let data_file_len = build.data.len() as u64;
        let mut named_objs: Vec<NamedDataObj> = Vec::new();
        for sym in &program.symbols {
            if sym.class != SymbolClass::Glo as i64
                || !sym.defined_here
                || sym.is_alias
                || sym.is_thread_local
                || !matches!(sym.linkage, Linkage::External | Linkage::Internal)
            {
                continue;
            }
            let Some(size) = crate::badc_codegen::layout::data_object_extent(sym) else {
                continue;
            };
            let val = sym.val as u64;
            let read_only = sym.storage_is_const;
            let shape = match sym.section_name.as_deref() {
                Some(name) => {
                    let flags = match read_only {
                        true => SHF_ALLOC,
                        false => SHF_ALLOC | SHF_WRITE,
                    };
                    self.named_shape(name, false, flags)?
                }
                None if build.data_sections && !read_only => {
                    let kind = if val < data_file_len { ".data" } else { ".bss" };
                    let name = alloc::format!("{kind}.{}", sym.def_link_name());
                    NamedShape::plain(&name, SHF_ALLOC | SHF_WRITE)
                }
                None => {
                    if !read_only || val + size.extent > data_file_len {
                        continue;
                    }
                    let holds_reloc = reloc_slots
                        .range(val..val.saturating_add(size.extent))
                        .next()
                        .is_some();
                    let (name, flags) = match holds_reloc && build.pic_link {
                        true => (DATA_REL_RO_SECTION, SHF_ALLOC | SHF_WRITE),
                        false => (RODATA_SECTION, SHF_ALLOC),
                    };
                    match build.data_sections {
                        true => {
                            let name = alloc::format!("{name}.{}", sym.def_link_name());
                            NamedShape::plain(&name, flags)
                        }
                        false => NamedShape::plain(name, flags),
                    }
                }
            };
            let (sec, flags) = (shape.name.as_str(), shape.flags);
            let align = sym.data_align.max(1) as u64;
            let sh_type = if shape.nobits {
                if val < data_file_len {
                    let hi = ((val + size.copy).min(data_file_len)) as usize;
                    if build.data[val as usize..hi].iter().any(|&b| b != 0)
                        || reloc_slots
                            .range(val..val.saturating_add(size.extent))
                            .next()
                            .is_some()
                    {
                        return Err(C5Error::hard(
                            Code::OBJECT_FORMAT,
                            alloc::format!(
                                "only zero initializers are allowed in section `{sec}` (object `{}`)",
                                sym.name
                            ),
                        ));
                    }
                }
                SHT_NOBITS
            } else {
                SHT_PROGBITS
            };
            let carve = &mut self.layout.carve;
            let group = member_group(sym);
            let e = carve
                .table
                .get_or_insert_in(sec, group.as_ref(), None, sh_type, flags, align)
                .map_err(Self::internal)?;
            carve.table.entries[e].entsize = shape.entsize;
            named_objs.push(NamedDataObj {
                val,
                copy: size.copy,
                extent: size.extent,
                align,
                entry: e,
            });
        }
        let carve = &mut self.layout.carve;
        carve_anonymous_const_data(program, build, &reloc_slots, carve, &mut named_objs)?;
        let mut by_val: Vec<(u64, u64)> = named_objs.iter().map(|o| (o.val, o.extent)).collect();
        by_val.sort_unstable();
        for w in by_val.windows(2) {
            if w[0].0 + w[0].1 > w[1].0 {
                let at = |off: u64| {
                    let names: Vec<&str> = program
                        .symbols
                        .iter()
                        .filter(|s| {
                            s.class == SymbolClass::Glo as i64
                                && s.val as u64 == off
                                && s.defined_here
                                && !s.is_alias
                                && !s.is_thread_local
                                && !s.name.is_empty()
                        })
                        .map(|s| s.name.as_str())
                        .collect();
                    if names.is_empty() {
                        String::from("<unnamed>")
                    } else {
                        names.join("/")
                    }
                };
                return Err(Self::internal(format!(
                    "named-section data ranges overlap: {} at offset {} runs {} bytes into {} at offset {}",
                    at(w[0].0),
                    w[0].0,
                    w[0].0 + w[0].1 - w[1].0,
                    at(w[1].0),
                    w[1].0
                )));
            }
        }
        Ok(named_objs)
    }

    /// Text groups keep their internal layout wholesale, 8-aligned within
    /// their entry; the data objects pack through [`plan_data_layout`].
    pub(super) fn plan_data(&mut self, named_objs: &[NamedDataObj]) -> Result<(), C5Error> {
        let layout = &mut self.layout;
        layout.sizes.resize(layout.carve.table.entries.len(), 0);
        for r in layout.carve.text_ranges.iter_mut() {
            let base = (layout.sizes[r.entry] + 7) & !7;
            r.new_base = base;
            layout.sizes[r.entry] = base + (r.old_hi - r.old_lo);
        }
        layout.plan = plan_data_layout(
            self.program,
            self.build,
            named_objs,
            &mut layout.sizes,
            Self::internal,
        )?;
        layout.attr_sizes = layout.sizes.clone();
        Ok(())
    }

    /// The switch tables, in ranges of the read-only blob that go into one
    /// section each: all of them, or with sections per function those of a
    /// function, and the end of its section's name.
    fn table_ranges(&self) -> Vec<(core::ops::Range<u64>, Option<String>)> {
        let (build, rodata) = (self.build, &self.build.rodata);
        let end = rodata.tables_len();
        if end == 0 {
            return Vec::new();
        }
        if !build.function_sections {
            return alloc::vec![(0..end, None)];
        }
        let relative = rodata.rel32.iter().map(|r| (r.slot_offset, r.text_offset));
        let absolute = rodata.abs64.iter().map(|r| (r.slot_offset, r.text_offset));
        let mut slots: Vec<(u64, u64)> = relative.chain(absolute).collect();
        slots.sort_unstable();
        let carve = &self.layout.carve;
        let mut ranges: Vec<(core::ops::Range<u64>, Option<String>)> = Vec::new();
        for (slot, text) in slots {
            let section = carve.map_text(text).map(|(entry, _)| {
                let name = carve.table.entries[entry].name.as_str();
                String::from(name.strip_prefix(".text").unwrap_or(name))
            });
            match ranges.last_mut() {
                Some((_, last)) if *last == section => {}
                Some((range, _)) => {
                    range.end = slot;
                    ranges.push((slot..end, section));
                }
                None => ranges.push((0..end, section)),
            }
        }
        ranges
    }

    /// Inline-asm `.pushsection` payloads join the same table.
    pub(super) fn place_asm_sections(&mut self) -> Result<(), C5Error> {
        let pe = self.target.binary_format() == crate::badc_codegen::target::BinaryFormat::Pe;
        for s in self.asm_sections {
            let letters = match pe_special_section_letters(&s.name) {
                Some(l) if pe && s.flags.is_empty() => l,
                _ => &s.flags,
            };
            let (flags, nobits) = asm_section_flags(&s.name, letters, pe)?;
            if let Some(selection) = s.group.as_ref().and_then(|g| g.selection) {
                use crate::badc_codegen::asm::ComdatSelection::{Associative, Discard};
                // An ELF group keeps one member of a signature and drops the
                // rest; a selection that checks the duplicates has no form in it.
                if !pe || !matches!(selection, Discard | Associative) {
                    let what = alloc::format!("the COMDAT selection `{}`", selection.keyword());
                    return Err(asm_section_err(&s.name, &what));
                }
            }
            let sh_type = match s.sh_type.as_deref() {
                None if nobits || is_bss_family(&s.name) => SHT_NOBITS,
                None | Some("progbits") => SHT_PROGBITS,
                Some("nobits") => SHT_NOBITS,
                Some("note") => SHT_NOTE,
                Some("init_array") => SHT_INIT_ARRAY,
                Some("fini_array") => SHT_FINI_ARRAY,
                Some("preinit_array") => SHT_PREINIT_ARRAY,
                Some(other) => {
                    return Err(asm_section_err(
                        &s.name,
                        &alloc::format!("section type `@{other}`"),
                    ));
                }
            };
            let align = s.align.max(1) as u64;
            let e = self
                .layout
                .carve
                .table
                .get_or_insert_in(&s.name, s.group.as_ref(), s.unique, sh_type, flags, align)
                .map_err(|_| {
                    // Two assembler statements that name the section with
                    // different types, an error within one source.
                    C5Error::hard(
                        Code::OBJECT_FORMAT,
                        alloc::format!("inline asm: changed section type for `{}`", s.name),
                    )
                })?;
            // The first block to give an entry size or an ordering section
            // sets it; a section keeps its first attributes.
            let ent = &mut self.layout.carve.table.entries[e];
            if ent.entsize == 0 {
                ent.entsize = s.entsize as u64;
            }
            if ent.link.is_none() {
                ent.link = s.link.clone();
            }
            let base = self.place_in_entry(e, align, s.bytes.len() as u64);
            self.layout.asm_placements.push((e, base));
        }
        Ok(())
    }

    /// A compiled unit's `.note.GNU-stack`, `.note.gnu.property` (the AArch64
    /// feature word the branch protections claim; the consumer AND-merges it
    /// across inputs) and the switch dispatch tables, which take a read-only
    /// entry of their own:
    /// the name keeps the `.rodata` prefix consumers that discover compiler
    /// jump tables key on, and stays apart from the carved `.rodata` so its
    /// pc-relative entry relocations do not pull that section's const
    /// objects into the relro stream on re-ingestion.
    pub(super) fn place_writer_payloads(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        // The system linkers read a missing `.note.GNU-stack` as a request
        // for an executable stack. Compiled C needs none; an assembler unit
        // carries only the note its source names.
        if !self.program.asm_unit {
            self.layout
                .carve
                .table
                .get_or_insert(".note.GNU-stack", SHT_PROGBITS, 0, 1)
                .map_err(Self::internal)?;
        }
        let gnu_property_align: u64 = match self.class {
            ElfClass::Elf32 => 4,
            ElfClass::Elf64 => 8,
        };
        if let Some(body) =
            build_gnu_property_note(self.machine, build, gnu_property_align as usize)
        {
            let e = self
                .layout
                .carve
                .table
                .get_or_insert(
                    ".note.gnu.property",
                    SHT_NOTE,
                    SHF_ALLOC,
                    gnu_property_align,
                )
                .map_err(Self::internal)?;
            let base = self.place_in_entry(e, gnu_property_align, body.len() as u64);
            self.layout.writer_bodies.push((e, base, body));
        }
        // `#pragma comment(lib, ...)`'s names, NUL-terminated, in the LLVM `.deplibs` section.
        if !self.program.default_libs.is_empty() {
            let body: Vec<u8> = (self.program.default_libs.iter())
                .flat_map(|n| n.bytes().chain([0]))
                .collect();
            let table = &mut self.layout.carve.table;
            let e = table
                .get_or_insert(
                    ".deplibs",
                    SHT_LLVM_DEPENDENT_LIBRARIES,
                    SHF_MERGE | SHF_STRINGS,
                    1,
                )
                .map_err(Self::internal)?;
            table.entries[e].entsize = 1;
            let base = self.place_in_entry(e, 1, body.len() as u64);
            self.layout.writer_bodies.push((e, base, body));
        }
        for (range, function) in self.table_ranges() {
            let name = match function {
                Some(name) => alloc::format!(".rodata.jump_tables{name}"),
                None => String::from(".rodata.jump_tables"),
            };
            let e = self
                .layout
                .carve
                .table
                .get_or_insert(&name, SHT_PROGBITS, SHF_ALLOC, 8)
                .map_err(Self::internal)?;
            let base = self.place_in_entry(e, 8, range.end - range.start);
            self.layout.jt_placements.push(TablePlacement {
                range,
                entry: e,
                base,
            });
        }
        // Floating literals take the mergeable constant sections. An
        // x86-64 load reaches its literal through a displacement whose addend
        // carries -4, which a linker resolving a section-relative reference
        // into a mergeable section reads as a place ahead of the element, so
        // there they are plain read-only data.
        let merge = if self.machine == Machine::Aarch64 {
            SHF_MERGE
        } else {
            0
        };
        for (k, width) in crate::badc_codegen::LiteralPool::WIDTHS
            .into_iter()
            .enumerate()
        {
            let width = u64::from(width);
            let name = match width {
                4 => ".rodata.cst4",
                16 => ".rodata.cst16",
                32 => ".rodata.cst32",
                _ => ".rodata.cst8",
            };
            let (_, len) = build.rodata.literals.spans[k];
            if len == 0 {
                continue;
            }
            let e = self
                .layout
                .carve
                .table
                .get_or_insert(name, SHT_PROGBITS, SHF_ALLOC | merge, width)
                .map_err(Self::internal)?;
            if merge != 0 {
                self.layout.carve.table.entries[e].entsize = width;
            }
            let base = self.place_in_entry(e, width, len);
            self.layout.literal_placements[k] = Some((e, base));
        }
        let layout = &mut self.layout;
        let mut group_of: BTreeMap<&str, usize> = BTreeMap::new();
        for (k, e) in layout.carve.table.entries.iter_mut().enumerate() {
            let Some(g) = &e.group else { continue };
            e.flags |= SHF_GROUP;
            let at = *group_of.entry(g.name.as_str()).or_insert_with(|| {
                layout.groups.push(SectionGroup {
                    name: g.name.clone(),
                    comdat: false,
                    members: Vec::new(),
                    sym: 0,
                });
                layout.groups.len() - 1
            });
            layout.groups[at].comdat |= g.comdat;
            layout.groups[at].members.push(k);
        }
        let named_base = self.base_sections + layout.groups.len();
        check_section_count(named_base + layout.carve.table.entries.len())?;
        for k in 0..layout.carve.table.entries.len() {
            layout.carve.shndx.push((named_base + k) as u32);
            layout.carve.sym_idx.push(0);
        }
        let shadowed = |name: &str, empty: bool| -> bool {
            empty
                && (layout.carve.table.entries.iter()).any(|e| e.name == name && e.group.is_none())
        };
        layout.text_shadowed = shadowed(".text", build.text.is_empty());
        layout.data_shadowed =
            shadowed(".data", build.data.is_empty() && layout.plan.data_len == 0);
        layout.bss_shadowed = shadowed(".bss", layout.plan.bss_len == 0);
        Ok(())
    }
}
