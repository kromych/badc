//! Place code, data and initialization arrays across input objects.

use super::{
    BTreeSet, BlobMap, C5Error, Code, FamilyMaps, InitArray, InitTable, InitTarget, Link, MODULE,
    MovedSection, NamedExtent, NativeMachine, NativeReloc, NativeSymSection, STV_HIDDEN,
    STV_PROTECTED, SectionContribution, SectionFamily, TLS_DIRECTORY, ToString, Vec, align_up,
    align_usize, bss_alignment, copy_candidates, copy_prefix, format, group_named_bytes,
    group_named_zerofill, init_fini_frame, is_branch_reloc, link_err, moved_prefix_len,
    named_prefix_len, pe_code_section_align, plt_stub,
};

impl<'a> Link<'a> {
    /// Keep a byte behind `fam`'s unmoved run when a label names its end.
    fn keep_end_label_byte(&mut self, fam: SectionFamily) {
        if fam == SectionFamily::Bss {
            if self.label_ends_run(fam, self.bss_size as u64) {
                self.bss_size += 1;
            }
        } else if self.label_ends_run(fam, self.data.len() as u64) {
            self.data.push(0);
        }
    }

    /// The range-extension thunk islands the text needs: before which unit,
    /// with room for how many thunks. The first `kept[i]` bytes of unit `i`'s
    /// code stay in place; the rest, its named code, is in the text already
    /// and counts as a unit before the first one. A unit's distinct branch
    /// targets bound the thunks its sites take, and the PLT holds at most one
    /// stub each.
    fn plan_thunk_islands(&self, kept: &[u64]) -> Vec<(usize, usize)> {
        if self.machine != NativeMachine::Aarch64 {
            return Vec::new();
        }
        let (mut in_place, mut named) = (Vec::new(), 0);
        for (obj, &kept) in self.objs.iter().zip(kept) {
            let branches =
                (obj.text_relocs.iter()).filter(|r| is_branch_reloc(self.machine, r.rtype));
            let (stays, moved): (Vec<_>, Vec<_>) = branches.partition(|r| r.offset < kept);
            let distinct = |of: Vec<&NativeReloc>| {
                let targets = of.into_iter().map(|r| (r.sym_idx, r.addend));
                targets.collect::<BTreeSet<_>>().len()
            };
            in_place.push(distinct(stays));
            named += distinct(moved);
        }
        let sizes = core::iter::once(self.text.len() as u64).chain(kept.iter().copied());
        let targets = core::iter::once(named).chain(in_place);
        let (sizes, targets): (Vec<_>, Vec<_>) = (sizes.collect(), targets.collect());
        let stubs = targets.iter().sum::<usize>() * plt_stub(self.machine).len();
        let islands = super::super::thunks::plan_islands(&sizes, &targets, stubs as u64);
        // No island goes before the named code.
        let places = islands.into_iter();
        places
            .map(|(i, count)| (i.saturating_sub(1), count))
            .collect()
    }

    /// Each unit's `.text` / `.rodata` / `.data` / `.bss` base in the
    /// merged image: 16-byte alignment for `.text` (matches the
    /// writer's section header) and 8-byte for `.data` / `.bss`, raised
    /// to a unit's own data alignment (a foreign object's high-align
    /// sections, e.g. `.rodata.cst16`). Keeping one data space means a
    /// parked data reference carries one kind of offset no matter which
    /// region it hits.
    pub(super) fn lay_out_sections(&mut self) {
        let objs = self.objs;
        if !self.no_copy_relocs {
            self.copy_candidates = copy_candidates(objs, self.shared_libs);
        }
        let copies = (self.copy_candidates.iter()).filter_map(|name| {
            let lib = self
                .shared_libs
                .iter()
                .find(|l| l.data_exports.contains(name))?;
            Some(lib.object_sizes.get(name)?.1 as usize)
        });
        let bss_align = copies.fold(bss_alignment(objs), usize::max);
        let mut rodata_align: usize = crate::badc_codegen::layout::DATA_ALIGN_MIN;
        let mut relro_align: usize = crate::badc_codegen::layout::DATA_ALIGN_MIN;
        // Sections grouped by name keep their identity: the parse sorted
        // them to the end of their family blob, and the merge moves that
        // suffix out to group every unit's contribution to one name
        // together, so `__start_` / `__stop_` can bound a C-identifier
        // name and `.eh_frame` stays one table.
        let mut named_extents: Vec<NamedExtent> = Vec::new();
        let mut kept = Vec::with_capacity(objs.len());
        for obj in objs {
            let named = named_prefix_len(obj, SectionFamily::Text, obj.text.len() as u64);
            let keep = match self.init_fini {
                true => named.min(moved_prefix_len(
                    obj,
                    SectionFamily::Text,
                    named,
                    super::super::object::is_init_fini,
                )),
                false => named,
            };
            self.text_map.push(BlobMap::new(0, keep));
            kept.push(keep);
        }
        // Each writer gives a named code section a header of its own, so
        // the named code opens the text stream and the code behind it, the
        // import stubs the link appends and an entry stub share the
        // standard code section. A PE image starts each on a section
        // boundary; an ELF image's `.text` starts at the code's alignment.
        group_named_bytes(
            &mut self.text,
            objs,
            SectionFamily::Text,
            |o, _| &o.text,
            FamilyMaps::One(&mut self.text_map),
            &mut named_extents,
            &self.groups,
            &self.comdats,
        );
        let last = (named_extents.iter()).rfind(|e| e.sec == NativeSymSection::Text);
        if last.is_some_and(|e| !self.groups.folded(&e.name)) {
            let code_align = (objs.iter()).map(|o| o.text_align).fold(16, usize::max);
            match (self.pe_image, self.mach_o) {
                (true, _) => align_up(&mut self.text, pe_code_section_align(objs) as usize),
                (false, false) => align_up(&mut self.text, code_align),
                (false, true) => {}
            }
        }
        let islands = self.plan_thunk_islands(&kept);
        let mut island = islands.iter().peekable();
        for (i, obj) in objs.iter().enumerate() {
            while let Some((_, count)) = island.next_if(|&&(at, _)| at == i) {
                self.thunk_islands.reserve(&mut self.text, *count);
            }
            let align = obj.text_align.max(16);
            align_up(&mut self.text, align);
            self.text_align = self.text_align.max(obj.text_align);
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            copy_prefix(
                &mut self.text,
                &obj.text,
                &mut self.text_map[i],
                &gone,
                align,
            );
            let align = crate::badc_codegen::layout::data_image_align(obj.rodata_align);
            align_up(&mut self.data, align);
            rodata_align = rodata_align.max(obj.rodata_align);
            relro_align = relro_align.max(obj.relro_align);
            let keep = named_prefix_len(obj, SectionFamily::RoData, obj.rodata.len() as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::RoData);
            copy_prefix(&mut self.data, &obj.rodata, &mut map, &gone, align);
            self.ro_map.push(map);
            self.data_align = self.data_align.max(obj.data_align);
        }
        if self.init_fini {
            self.init_code = self.group_init_fini(".init");
            self.fini_code = self.group_init_fini(".fini");
        }
        if let Some((_, count)) = island.next() {
            self.thunk_islands.reserve(&mut self.text, *count);
        }
        self.keep_end_label_byte(SectionFamily::RoData);
        group_named_bytes(
            &mut self.data,
            objs,
            SectionFamily::RoData,
            |o, f| match f {
                SectionFamily::RoData => &o.rodata,
                SectionFamily::RelRo => &o.relro,
                _ => &o.data,
            },
            FamilyMaps::Data {
                ro: &mut self.ro_map,
                relro: &mut self.relro_map,
                rw: &mut self.rw_map,
            },
            &mut named_extents,
            &self.groups,
            &self.comdats,
        );
        // One alignment covers the whole data image: the writers place
        // every region from it, and each region starts at a multiple of
        // it so a unit's data base keeps the residue its `sh_addralign`
        // asked for once the region is placed. The bss tail is one more
        // region in the same offset space, so its alignment counts here
        // too.
        self.data_align = crate::badc_codegen::layout::data_image_align(
            self.data_align
                .max(rodata_align)
                .max(relro_align)
                .max(bss_align),
        );
        align_up(&mut self.data, self.data_align);
        self.data_ro_len = self.data.len();
        for (i, obj) in objs.iter().enumerate() {
            let align = crate::badc_codegen::layout::data_image_align(obj.relro_align);
            align_up(&mut self.data, align);
            let keep = named_prefix_len(obj, SectionFamily::RelRo, obj.relro.len() as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::RelRo);
            copy_prefix(&mut self.data, &obj.relro, &mut map, &gone, align);
            self.relro_map.push(map);
        }
        self.keep_end_label_byte(SectionFamily::RelRo);
        group_named_bytes(
            &mut self.data,
            objs,
            SectionFamily::RelRo,
            |o, f| match f {
                SectionFamily::RoData => &o.rodata,
                SectionFamily::RelRo => &o.relro,
                _ => &o.data,
            },
            FamilyMaps::Data {
                ro: &mut self.ro_map,
                relro: &mut self.relro_map,
                rw: &mut self.rw_map,
            },
            &mut named_extents,
            &self.groups,
            &self.comdats,
        );
        align_up(&mut self.data, self.data_align);
        self.data_relro_len = self.data.len();
        for (i, obj) in objs.iter().enumerate() {
            let align = crate::badc_codegen::layout::data_image_align(obj.data_align);
            align_up(&mut self.data, align);
            let keep = named_prefix_len(obj, SectionFamily::Data, obj.data.len() as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::Data);
            copy_prefix(&mut self.data, &obj.data, &mut map, &gone, align);
            self.rw_map.push(map);
            // Each unit's bss offsets carry an alignment residue modulo
            // the widest `.bss` sh_addralign the unit claims; a unit base
            // aligned to the same value preserves it.
            let align = crate::badc_codegen::layout::bss_image_align(obj.bss_align);
            self.bss_size = align_usize(self.bss_size, align);
            let keep = named_prefix_len(obj, SectionFamily::Bss, obj.bss_size as u64);
            let mut map = BlobMap::new(0, keep);
            let gone = self.comdats.displaced(i, SectionFamily::Bss);
            let runs = map.lay_prefix(self.bss_size as u64, &gone, align as u64);
            self.bss_size = runs
                .last()
                .map_or(self.bss_size, |r| (r.2 + r.1 - r.0) as usize);
            self.bss_map.push(map);
        }
        self.keep_end_label_byte(SectionFamily::Data);
        self.keep_end_label_byte(SectionFamily::Bss);
        group_named_bytes(
            &mut self.data,
            objs,
            SectionFamily::Data,
            |o, f| match f {
                SectionFamily::RoData => &o.rodata,
                SectionFamily::RelRo => &o.relro,
                _ => &o.data,
            },
            FamilyMaps::Data {
                ro: &mut self.ro_map,
                relro: &mut self.relro_map,
                rw: &mut self.rw_map,
            },
            &mut named_extents,
            &self.groups,
            &self.comdats,
        );
        group_named_zerofill(
            &mut self.bss_size,
            objs,
            &mut self.bss_map,
            &mut named_extents,
            &self.groups,
        );
        // A C-identifier name takes GNU ld's `__start_` / `__stop_`, protected
        // as `-z start-stop-visibility` defaults; a Mach-O `seg,sect` takes
        // ld64's `section$start$seg$sect` / `section$end$seg$sect`, which no
        // image exports.
        let (mach_o, raw) = (self.mach_o, crate::badc_codegen::mach_o_name::RAW);
        self.start_stop_bounds = (named_extents.iter())
            .filter_map(|e| {
                let (start, end, vis) =
                    match crate::badc_codegen::mach_o_name::section_pair(&e.name) {
                        Some((seg, sect)) if mach_o => (
                            format!("{raw}section$start${seg}${sect}"),
                            format!("{raw}section$end${seg}${sect}"),
                            STV_HIDDEN,
                        ),
                        _ if super::super::object::is_c_identifier(&e.name) => (
                            format!("__start_{}", e.name),
                            format!("__stop_{}", e.name),
                            STV_PROTECTED,
                        ),
                        _ => return None,
                    };
                Some([(start, e.sec, e.start, vis), (end, e.sec, e.end, vis)])
            })
            .flatten()
            .collect();
        // The same extents as output sections, for a writer that gives
        // each its own header rather than folding it into the family.
        let named = |e: &NamedExtent| crate::badc_codegen::NamedSection {
            name: e.name.clone(),
            offset: e.start,
            size: e.end - e.start,
            align: e.align,
            bss: e.bss,
            write: e.write,
            literals: e.literals,
        };
        let own = || (named_extents.iter()).filter(|e| !self.groups.folded(&e.name));
        self.named_code_sections = own()
            .filter(|e| e.sec == NativeSymSection::Text)
            .map(named)
            .collect();
        self.named_sections = own()
            .filter(|e| e.sec != NativeSymSection::Text)
            .map(named)
            .collect();

        // Per-input-section placement: each record's stream offset is
        // the owning unit's family base plus the section's offset
        // within that unit's blob.
        for (i, obj) in objs.iter().enumerate() {
            self.section_map.sources.push(obj.source.clone());
            for (name, size) in &obj.discarded {
                self.section_map.discarded.push((i, name.clone(), *size));
            }
            for s in &obj.sections {
                let tls_at = self.unit_tls_offset(i, s.offset);
                let (list, offset) = match s.family {
                    SectionFamily::Text => {
                        (&mut self.section_map.text, self.text_map[i].at(s.offset))
                    }
                    SectionFamily::RoData => {
                        (&mut self.section_map.data, self.ro_map[i].at(s.offset))
                    }
                    SectionFamily::RelRo => {
                        (&mut self.section_map.data, self.relro_map[i].at(s.offset))
                    }
                    SectionFamily::Data => {
                        (&mut self.section_map.data, self.rw_map[i].at(s.offset))
                    }
                    SectionFamily::Bss => (&mut self.section_map.bss, self.bss_map[i].at(s.offset)),
                    SectionFamily::Tdata | SectionFamily::Tbss => {
                        (&mut self.section_map.tls, tls_at)
                    }
                    SectionFamily::Discard => continue,
                };
                list.push(SectionContribution {
                    input: Some(i),
                    name: s.name.clone(),
                    offset,
                    size: s.size,
                });
            }
        }
    }

    /// Every unit's `name` fragment, in input order, as one function in
    /// the text stream: the frame crti.o and crtn.o give it, and no-op
    /// fill up to each fragment's alignment, since each one falls through
    /// into the next. Returns the function's offset; `None` when no unit
    /// contributes.
    fn group_init_fini(&mut self, name: &str) -> Option<u64> {
        let objs = self.objs;
        let fragments: Vec<(usize, u32, &super::super::object::InputSection)> = (objs
            .iter()
            .enumerate())
        .flat_map(|(i, o)| (o.sections.iter().enumerate()).map(move |(k, s)| (i, k as u32, s)))
        .filter(|(_, _, s)| s.family == SectionFamily::Text && s.name == name)
        .collect();
        if fragments.is_empty() {
            return None;
        }
        let (prologue, epilogue, nop) = init_fini_frame(self.machine);
        align_up(&mut self.text, 16);
        let start = self.text.len() as u64;
        self.text.extend_from_slice(prologue);
        for (i, section, s) in fragments {
            while !self.text.len().is_multiple_of(s.align.max(1) as usize) {
                self.text.extend_from_slice(nop);
            }
            let merged = self.text.len() as u64;
            let bytes = &objs[i].text[s.offset as usize..(s.offset + s.size) as usize];
            self.text.extend_from_slice(bytes);
            self.text_map[i].moved.push(MovedSection {
                offset: s.offset,
                size: s.size,
                merged,
                section,
            });
        }
        self.text.extend_from_slice(epilogue);
        Some(start)
    }

    /// `.init_array` / `.fini_array`: every unit's constructor and
    /// destructor entries, rebased to merged `.text` offsets. GNU tables
    /// run prioritized ascending, then unprioritized, each in link order;
    /// the C runtime's run ahead of them at startup and after them at
    /// exit, ordered by section name, then link order. The pointer arrays
    /// are appended to `.data`; the startup runtime walks
    /// `[__init_array_start, __init_array_end)` forward before `main` and
    /// the fini array backward after. A PE image's TLS callbacks and the
    /// `_tls_used` directory a unit names follow them. Each 8-byte slot is
    /// a `.text` pointer, so a `DataAbsReloc` gives the PIE its load-time
    /// R_*_RELATIVE.
    /// Point each entry naming another unit's function at its definition.
    pub(super) fn resolve_named_init_entries(&mut self) -> Result<(), C5Error> {
        for (array, k, name) in core::mem::take(&mut self.named_init_entries) {
            let at = match self.defined.get(name) {
                Some(d) if d.section == NativeSymSection::Text => d.value,
                _ => {
                    let text = format!(
                        "a constructor table entry names `{name}`, which no unit defines \
                         as a function"
                    );
                    return Err(link_err(Code::UNDEFINED_SYMBOL, MODULE, &text));
                }
            };
            let entries = match array {
                InitArray::Init => &mut self.init_entries,
                InitArray::Fini => &mut self.fini_entries,
                InitArray::TlsCallbacks => &mut self.tls_callbacks,
            };
            entries[k] = at;
        }
        Ok(())
    }

    pub(super) fn lay_out_init_fini_arrays(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        let (mut init, mut fini, mut crt) = (Vec::new(), Vec::new(), Vec::new());
        for (i, obj) in objs.iter().enumerate() {
            for f in &obj.init_funcs {
                // A displaced group's table section went with its group.
                if f.comdat.is_some_and(|g| self.comdats.lost(i, g)) {
                    continue;
                }
                let off = match &f.target {
                    InitTarget::Text(at) => Ok(self.text_map[i].at(*at)),
                    InitTarget::Named(name) => Err(name.as_str()),
                };
                match &f.table {
                    InitTable::Init(p) => init.push((*p, off)),
                    InitTable::Fini(p) => fini.push((*p, off)),
                    InitTable::Crt(t) => crt.push((t.as_str(), off)),
                }
            }
        }
        init.sort_by_key(|&(p, _)| (p.is_none(), p.unwrap_or(0)));
        fini.sort_by_key(|&(p, _)| (p.is_none(), p.unwrap_or(0)));
        crt.sort_by_key(|&(t, _)| t);
        let table = |t: u8| {
            (crt.iter())
                .filter(move |e| e.0.as_bytes()[0] == t)
                .map(|e| e.1)
        };
        // The `.init` function runs before every constructor and the `.fini`
        // one after every destructor, as DT_INIT and DT_FINI run around
        // the arrays (gABI, Initialization and Termination Functions).
        let init_entries: Vec<_> = (self.init_code.map(Ok).into_iter())
            .chain(table(b'I'))
            .chain(table(b'C'))
            .chain(init.iter().map(|e| e.1))
            .collect();
        let crt_exit: Vec<_> = table(b'P').chain(table(b'T')).collect();
        let fini_entries: Vec<_> = (self.fini_code.map(Ok).into_iter())
            .chain(crt_exit.into_iter().rev())
            .chain(fini.iter().map(|e| e.1))
            .collect();
        let tls_callbacks: Vec<_> = table(b'L').collect();
        let mut placed = |array: InitArray, entries: Vec<Result<u64, &'a str>>| {
            for (k, e) in entries.iter().enumerate() {
                if let &Err(name) = e {
                    self.named_init_entries.push((array, k, name));
                }
            }
            entries
                .into_iter()
                .map(|e| e.unwrap_or(0))
                .collect::<Vec<u64>>()
        };
        let init_entries = placed(InitArray::Init, init_entries);
        let fini_entries = placed(InitArray::Fini, fini_entries);
        let tls_callbacks = placed(InitArray::TlsCallbacks, tls_callbacks);
        (self.init_entries, self.fini_entries) = (init_entries, fini_entries);
        self.tls_callbacks = tls_callbacks;
        if !self.tls_callbacks.is_empty() && !self.pe_image {
            let text = "a `.CRT$XL*` TLS callback applies to a PE image only";
            return Err(link_err(Code::UNSUPPORTED, MODULE, text));
        }
        let syms = || objs.iter().flat_map(|o| &o.symbols);
        let tls_directory = self.pe_image
            && syms().any(|s| s.name == TLS_DIRECTORY && s.binding != 0)
            && !syms().any(|s| {
                s.name == TLS_DIRECTORY && s.binding != 0 && s.section != NativeSymSection::Undef
            });
        // A program with no constructors gets no `.data` change (start
        // == end leaves the runtime's walk a no-op); only touch the
        // layout when there is something to lay out, so existing data
        // offsets are stable.
        let at = self.data.len() as u64;
        (self.init_array, self.fini_array) = ((at, at), (at, at));
        let laid_out = !self.init_entries.is_empty()
            || !self.fini_entries.is_empty()
            || !self.tls_callbacks.is_empty()
            || tls_directory;
        if laid_out {
            align_up(&mut self.data, 8);
            let data = &mut self.data;
            let mut place = |slots: usize| {
                let start = data.len() as u64;
                data.resize(data.len() + slots * 8, 0);
                (start, data.len() as u64)
            };
            self.init_array = place(self.init_entries.len());
            self.fini_array = place(self.fini_entries.len());
            let n = self.tls_callbacks.len();
            let callbacks = (n > 0).then(|| place(n + 1));
            let directory = tls_directory.then(|| {
                place(crate::badc_backend::object::pe::IMAGE_TLS_DIRECTORY64_SIZE as usize / 8)
            });
            self.tls_callback_array = callbacks.map(|c| c.0);
            self.tls_directory_slot = directory.map(|d| d.0);
            for (name, place) in [(".CRT$XL", callbacks), (TLS_DIRECTORY, directory)] {
                if let Some((start, end)) = place {
                    self.section_map.data.push(SectionContribution {
                        input: None,
                        name: name.to_string(),
                        offset: start,
                        size: end - start,
                    });
                }
            }
        }
        for (name, (start, end)) in [
            (".init_array", self.init_array),
            (".fini_array", self.fini_array),
        ] {
            if end > start {
                self.section_map.data.push(SectionContribution {
                    input: None,
                    name: name.to_string(),
                    offset: start,
                    size: end - start,
                });
            }
        }
        // The end symbol is a one-past-the-array `.data` address. These
        // arrays are the last `.data` content, so if one ends exactly
        // at the `.data` length the offset->vaddr map (which treats an
        // offset at `data.len()` as the first `.bss` byte) resolves the
        // end symbol into `.bss` -- and with a `.tbss` gap between
        // `.data` and `.bss` the two addresses differ, so the walk
        // overruns the array into zero padding and calls a null
        // pointer. Keep the arrays strictly inside `.data`.
        if laid_out {
            self.data.resize(self.data.len() + 8, 0);
        }
        // The merged bss region begins at `data.len()` in the unified
        // data-offset space; pad the file image so bss offsets keep
        // their per-unit alignment residues in the final image.
        // `data_align` covers the bss alignment, so the padded end and
        // the region boundaries before it are bss boundaries wherever
        // the writers place the stream.
        if self.bss_size > 0 {
            align_up(
                &mut self.data,
                crate::badc_codegen::layout::bss_image_align(self.data_align),
            );
        }
        Ok(())
    }
}
