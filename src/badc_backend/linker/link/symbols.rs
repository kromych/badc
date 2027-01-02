//! Definitions, common storage, imports and symbol preemption.

use super::{
    BTreeMap, C5Error, Code, Cow, EM_AARCH64, EM_X86_64, GOT_BASE_SYMBOL, HashMap,
    LANGUAGE_HANDLER, Link, MODULE, MergedSymbol, NativeMachine, NativeReloc, NativeSymSection,
    NativeSymbol, PE_GUARD_SYMBOLS, PendingImportReloc, Preemption, R_AARCH64_ADD_ABS_LO12_NC,
    R_AARCH64_ADR_PREL_PG_HI21, R_X86_64_PC32, STT_FUNC, STT_NOTYPE, STT_OBJECT, STV_DEFAULT,
    STV_HIDDEN, SectionContribution, SectionFamily, String, SymRef, TLS_DIRECTORY, TLS_INDEX,
    ToString, Vec, align_up, align_usize, exports_definition, format, image_header_symbols,
    is_branch_reloc, is_data_got_reloc, is_got_reloc, link_err,
};

impl<'a> Link<'a> {
    /// Every `STB_GLOBAL` symbol that lives in a `.text` / `.data` /
    /// `.bss` section in some unit becomes a defined entry at the
    /// matching base + the unit-local offset; two definitions of one
    /// name error out, the ELF rule for `STB_GLOBAL`. An `STB_WEAK`
    /// definition is real but overridable: a strong definition of the
    /// same name wins silently, and a weak one on its own satisfies a
    /// reference.
    pub(super) fn collect_definitions(&mut self) -> Result<(), C5Error> {
        let mut weak_defined: HashMap<&'a str, MergedSymbol> = HashMap::default();
        let mut weak_absolute: HashMap<&'a str, i64> = HashMap::default();
        for (i, obj) in self.objs.iter().enumerate() {
            for sym in &obj.symbols {
                // STB_LOCAL (0) routes through the static-func pass;
                // only STB_GLOBAL (1) and STB_WEAK (2) join the merged
                // table here.
                if sym.binding != 1 && sym.binding != 2 {
                    continue;
                }
                if sym.section == NativeSymSection::Abs {
                    if sym.name.is_empty() {
                        continue;
                    }
                    if sym.binding == 2 {
                        weak_absolute
                            .entry(sym.name.as_str())
                            .or_insert(sym.value as i64);
                    } else if let Some(prev) = self
                        .absolute_defined
                        .insert(sym.name.as_str(), sym.value as i64)
                        && prev != sym.value as i64
                    {
                        return Err(link_err(
                            Code::DUPLICATE_SYMBOL,
                            MODULE,
                            &format!(
                                "multiple definition of `{}` (first {prev:#x}, also {:#x})",
                                sym.name, sym.value,
                            ),
                        ));
                    }
                    continue;
                }
                if sym.section == NativeSymSection::Undef {
                    continue;
                }
                if sym.name.is_empty() {
                    continue;
                }
                if self.is_dropped(i, sym) {
                    continue;
                }
                // A `_Thread_local` definition reaches the merged image
                // through the TLS symbol table, a DWARF section symbol
                // through the debug-section rebasing; neither belongs
                // in the address-resolving table.
                let Some(value) = self.symbol_offset(i, sym) else {
                    continue;
                };
                // `RoData` / `RelRo` normalize to `Data`: both payloads
                // lie in the data-byte space, so the merged table speaks
                // one space.
                let section = match sym.section {
                    NativeSymSection::RoData | NativeSymSection::RelRo => NativeSymSection::Data,
                    other => other,
                };
                let merged = MergedSymbol {
                    section,
                    value,
                    size: sym.size,
                    kind: sym.kind,
                    visibility: sym.visibility,
                    weak: sym.binding == 2,
                };
                if sym.binding == 2 {
                    // Multiple weak definitions -- keep the first, no
                    // error.
                    weak_defined.entry(sym.name.as_str()).or_insert(merged);
                    continue;
                }
                if let Some(prev) = self.defined.get(sym.name.as_str()) {
                    return Err(link_err(
                        Code::DUPLICATE_SYMBOL,
                        MODULE,
                        &format!(
                            "multiple definition of `{}` (first at offset 0x{:x}, also at 0x{:x})",
                            sym.name, prev.value, merged.value,
                        ),
                    ));
                }
                self.defined
                    .insert(Cow::Borrowed(sym.name.as_str()), merged);
            }
        }
        for (name, merged) in weak_defined {
            self.defined.entry(Cow::Borrowed(name)).or_insert(merged);
        }
        for (name, value) in weak_absolute {
            self.absolute_defined.entry(name).or_insert(value);
        }
        if self.pe_image {
            for name in PE_GUARD_SYMBOLS {
                if !self.defined.contains_key(name) {
                    self.absolute_defined.entry(name).or_insert(0);
                }
            }
        }
        // A name nothing defines takes its alternate's definition, transitively.
        let objs = self.objs;
        let mut progress = true;
        while progress {
            progress = false;
            for (name, alt) in objs.iter().flat_map(|o| &o.alternate_names) {
                let (name, alt) = (name.as_str(), alt.as_str());
                if self.defined.contains_key(name) || self.absolute_defined.contains_key(name) {
                    continue;
                }
                if let Some(&d) = self.defined.get(alt) {
                    self.defined.insert(Cow::Borrowed(name), d);
                } else if let Some(&v) = self.absolute_defined.get(alt) {
                    self.absolute_defined.insert(name, v);
                } else {
                    continue;
                }
                progress = true;
            }
        }
        Ok(())
    }

    /// Each unit's `NT_BADC_PROLOGUE_END` note carries (function entry,
    /// post-prologue) `.text` offset pairs; rebasing both by that
    /// unit's text base keys each anchor on the entry it belongs to.
    /// Two units' same-named statics therefore keep separate anchors,
    /// where a name-keyed lookup would describe one as frameless in the
    /// Win-x64 .pdata / DWARF CFA output.
    pub(super) fn collect_prologue_anchors(&mut self) {
        for (i, obj) in self.objs.iter().enumerate() {
            let map = &self.text_map[i];
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            let live = |entry: u64| !super::super::comdat::in_spans(&gone, entry);
            for &(entry, post) in obj.prologue_ends.iter().filter(|e| live(e.0)) {
                self.prologue_ends.insert(map.at(entry), map.at(post));
            }
            for &(entry, frame, exit) in obj.early_returns.iter().filter(|e| live(e.0)) {
                self.early_returns
                    .insert(map.at(entry), (map.at(frame), map.at(exit)));
            }
            for (entry, steps) in obj.unwind.iter().filter(|e| live(e.0)) {
                self.unwind.insert(map.at(*entry), steps.clone());
            }
            for &(row, target, handler) in &obj.seh_rows {
                let at = |at: u64| map.at(at) as u32;
                // The range's exclusive end, by its last byte.
                let row = [at(row[0]), at(row[1]), at(row[2].saturating_sub(1)) + 1];
                (self.seh_rows).push((row, target.map(at), handler.map(at)));
            }
        }
        // A scope table names its language handler: an input's definition,
        // else the one the image imports.
        if !self.seh_rows.is_empty() && !self.defined.contains_key(LANGUAGE_HANDLER) {
            self.record_import(LANGUAGE_HANDLER);
        }
    }

    pub(super) fn collect_local_functions(&mut self) {
        for (i, obj) in self.objs.iter().enumerate() {
            for sym in &obj.symbols {
                // STB_GLOBAL = 1, STT_FUNC = 2.
                if sym.binding == 1
                    || sym.kind != 2
                    || !matches!(sym.section, NativeSymSection::Text)
                    || sym.name.is_empty()
                    || self.is_dropped(i, sym)
                {
                    continue;
                }
                self.local_funcs
                    .push((sym.name.clone(), self.text_map[i].at(sym.value)));
            }
        }
    }

    /// Coalesce SHN_COMMON tentative definitions (C99 6.9.2). For each
    /// Common symbol name no strong entry defines, accumulate
    /// `max(size)` and `max(alignment)` across every unit that declares
    /// it, reserve one zero-init slot per name past the per-unit `.bss`
    /// extent, and surface the slot as a Bss-defined merged symbol.
    /// Name-ordered, so the `.bss` layout does not depend on the order
    /// the units happen to declare the names in. The section map
    /// attributes the slot to the first declaring unit, the way ld's
    /// map reports a COMMON allocation under an object.
    pub(super) fn coalesce_commons(&mut self) {
        let mut common_max: BTreeMap<&'a str, (u64, u64, usize)> = BTreeMap::new();
        for (i, obj) in self.objs.iter().enumerate() {
            for sym in &obj.symbols {
                if !matches!(sym.section, NativeSymSection::Common) {
                    continue;
                }
                if sym.name.is_empty() || self.defined.contains_key(sym.name.as_str()) {
                    continue;
                }
                let entry = common_max.entry(sym.name.as_str()).or_insert((0, 1, i));
                entry.0 = entry.0.max(sym.size);
                entry.1 = entry.1.max(sym.value.max(1));
            }
        }
        for (name, (size, align, unit)) in &common_max {
            let align = (*align).max(1) as usize;
            self.bss_size = align_usize(self.bss_size, align);
            let slot_offset = self.bss_size as u64;
            self.bss_size += *size as usize;
            self.defined.insert(
                Cow::Borrowed(name),
                MergedSymbol {
                    section: NativeSymSection::Bss,
                    value: slot_offset,
                    size: *size,
                    kind: STT_OBJECT,
                    visibility: STV_DEFAULT,
                    weak: false,
                },
            );
            self.section_map.bss.push(SectionContribution {
                input: Some(*unit),
                name: "COMMON".to_string(),
                offset: slot_offset,
                size: *size,
            });
        }
    }

    /// A shared-library data object an object reads directly gets a
    /// copy in `.bss`, which the image exports and binds to the
    /// library's object by `R_*_COPY`: the loader fills the copy and
    /// resolves every other reference to the object, the library's own
    /// included, to it. The copy takes the size and alignment the
    /// library states.
    pub(super) fn allocate_copies(&mut self) -> Result<(), C5Error> {
        for name in core::mem::take(&mut self.copy_candidates) {
            if self.defined.contains_key(name.as_str())
                || self.absolute_defined.contains_key(name.as_str())
            {
                continue;
            }
            let lib = self
                .shared_libs
                .iter()
                .find(|l| l.data_exports.contains(&name))
                .expect("a candidate is a shared-library data object");
            // The library binds its own references to a protected object,
            // which a copy would leave behind, so the copy is refused.
            if lib.protected_exports.contains(&name) {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "copy relocation against non-copyable protected symbol `{name}` in {}",
                        lib.soname
                    ),
                ));
            }
            let Some(&(size, align)) = lib.object_sizes.get(&name) else {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "`{name}` of {} is read directly, which needs a copy of it in the \
                         image, and the library states no size for it",
                        lib.soname
                    ),
                ));
            };
            self.bss_size = align_usize(self.bss_size, align.max(1) as usize);
            let offset = self.bss_size as u64;
            self.bss_size += size as usize;
            let host = lib.export_symbols.get(&name).unwrap_or(&name).clone();
            self.defined.insert(
                Cow::Owned(name.clone()),
                MergedSymbol {
                    section: NativeSymSection::Bss,
                    value: offset,
                    size,
                    kind: STT_OBJECT,
                    visibility: STV_DEFAULT,
                    weak: false,
                },
            );
            self.section_map.bss.push(SectionContribution {
                input: None,
                name: ".dynbss".to_string(),
                offset,
                size,
            });
            self.copies.push((name, host));
        }
        Ok(())
    }

    /// The symbols the link itself defines: the init/fini array bounds
    /// (always, so the runtime's references never dangle; an empty
    /// array leaves start == end), the GOT base, and the `__start_` /
    /// `__stop_` pair of each grouped section. The latter two are
    /// defined only where nothing else defines them, so an object that already
    /// defines the name keeps its definition -- `__start_tty` is an
    /// ordinary function in one such tree.
    pub(super) fn define_link_symbols(&mut self) {
        for (name, off) in [
            ("__init_array_start", self.init_array.0),
            ("__init_array_end", self.init_array.1),
            ("__fini_array_start", self.fini_array.0),
            ("__fini_array_end", self.fini_array.1),
        ] {
            self.defined.insert(
                Cow::Borrowed(name),
                MergedSymbol {
                    section: NativeSymSection::Data,
                    value: off,
                    size: 0,
                    // A boundary address, not an object: `STT_NOTYPE`, hidden
                    // as the module's own.
                    kind: STT_NOTYPE,
                    visibility: STV_HIDDEN,
                    weak: false,
                },
            );
        }
        if let Some(off) = self.tls_directory_slot {
            let symbol = MergedSymbol {
                section: NativeSymSection::Data,
                value: off,
                size: crate::badc_backend::object::pe::IMAGE_TLS_DIRECTORY64_SIZE as u64,
                kind: STT_OBJECT,
                visibility: STV_HIDDEN,
                weak: false,
            };
            self.defined.insert(Cow::Borrowed(TLS_DIRECTORY), symbol);
        }
        // crti.o's names for the two functions, hidden as it defines them.
        for (name, code) in [("_init", self.init_code), ("_fini", self.fini_code)] {
            if let Some(off) = code
                && !self.defined.contains_key(name)
            {
                self.defined.insert(
                    Cow::Borrowed(name),
                    MergedSymbol {
                        section: NativeSymSection::Text,
                        value: off,
                        size: 0,
                        kind: STT_FUNC,
                        visibility: STV_HIDDEN,
                        weak: false,
                    },
                );
            }
        }
        // The psABIs make the GOT base a linker-defined local OBJECT on
        // the section holding the GOT; hand-written PIC computes the
        // base from it. Its address belongs to the image writer, so the
        // entry names the section and carries offset zero.
        if !self.defined.contains_key(GOT_BASE_SYMBOL) {
            self.defined.insert(
                Cow::Borrowed(GOT_BASE_SYMBOL),
                MergedSymbol {
                    section: NativeSymSection::Got,
                    value: 0,
                    size: 0,
                    kind: STT_OBJECT,
                    visibility: STV_DEFAULT,
                    weak: false,
                },
            );
        }
        let objs = self.objs;
        let reads_tls_index = (objs.iter().flat_map(|o| &o.symbols))
            .any(|s| s.name == TLS_INDEX && s.section == NativeSymSection::Undef && s.binding != 0);
        if self.pe_image && reads_tls_index && !self.defined.contains_key(TLS_INDEX) {
            self.bss_size = align_usize(self.bss_size, 4);
            let offset = self.bss_size as u64;
            self.bss_size += 4;
            self.defined.insert(
                Cow::Borrowed(TLS_INDEX),
                MergedSymbol {
                    section: NativeSymSection::Bss,
                    value: offset,
                    size: 4,
                    kind: STT_OBJECT,
                    visibility: STV_HIDDEN,
                    weak: false,
                },
            );
            self.section_map.bss.push(SectionContribution {
                input: None,
                name: TLS_INDEX.to_string(),
                offset,
                size: 4,
            });
        }
        for &name in image_header_symbols(self.pe_image, self.mach_o, self.shared) {
            if self.defined.contains_key(name) {
                continue;
            }
            self.defined.insert(
                Cow::Borrowed(name),
                MergedSymbol {
                    section: NativeSymSection::ImageBase,
                    value: 0,
                    size: 0,
                    kind: STT_NOTYPE,
                    visibility: STV_HIDDEN,
                    weak: false,
                },
            );
        }
        for (sym, section, value, visibility) in &self.start_stop_bounds {
            if self.defined.contains_key(sym.as_str()) {
                continue;
            }
            self.defined.insert(
                Cow::Owned(sym.clone()),
                MergedSymbol {
                    section: *section,
                    value: *value,
                    size: 0,
                    kind: STT_NOTYPE,
                    visibility: *visibility,
                    weak: false,
                },
            );
        }
        // ld64 makes a section that a `section$start$` / `section$end$`
        // reference names and no input holds: empty, so both bounds name one
        // address, here the writable data's start.
        if !self.mach_o {
            return;
        }
        let missing: Vec<&str> = (objs.iter().flat_map(|o| &o.symbols))
            .filter(|s| s.section == NativeSymSection::Undef)
            .map(|s| s.name.as_str())
            .filter(|n| crate::badc_codegen::mach_o_name::section_bound(n).is_some())
            .collect();
        for name in missing {
            if self.defined.contains_key(name) {
                continue;
            }
            self.defined.insert(
                Cow::Owned(name.to_string()),
                MergedSymbol {
                    section: NativeSymSection::Data,
                    value: self.data_relro_len as u64,
                    size: 0,
                    kind: STT_NOTYPE,
                    visibility: STV_HIDDEN,
                    weak: false,
                },
            );
        }
    }

    /// The per-unit facts the import passes consult: data bindings,
    /// names referenced as data, and dylib routing.
    pub(super) fn collect_import_facts(&mut self) {
        let objs = self.objs;
        self.data_binding_locals = objs
            .iter()
            .flat_map(|o| o.copy_relocs.iter().map(|(local, _host)| local.as_str()))
            .collect();
        self.extern_data_names = objs
            .iter()
            .flat_map(|o| o.extern_data_names.iter().map(|n| n.as_str()))
            .collect();
        // The c5 `.o` writer emits its libc imports as STB_WEAK UNDEF
        // paired with a map entry; a weak UNDEF without routing is a
        // genuine unresolved weak reference (typically from a foreign
        // object) and resolves to address 0 per ELF practice rather
        // than becoming a required import.
        self.routed_import_names = objs
            .iter()
            .flat_map(|o| o.import_dylib_map.iter().map(|(n, _)| n.as_str()))
            .collect();
    }

    /// On Mach-O a binding names its import by the host symbol, `_strtod`,
    /// whose name `strtod` is how badc's objects spell a definition: a
    /// definition in the link satisfies the reference before the import
    /// does, as ld64 binds it.
    pub(super) fn define_mach_o_host_names(&mut self) {
        if !self.mach_o {
            return;
        }
        let defined = &self.defined;
        let aliases: Vec<(&'a str, MergedSymbol)> = (self.routed_import_names.iter())
            .filter(|n| !defined.contains_key(**n))
            .filter_map(|&n| {
                Some((
                    n,
                    *defined.get(&*crate::badc_codegen::mach_o_name::name(n))?,
                ))
            })
            .collect();
        for (name, symbol) in aliases {
            self.defined.insert(Cow::Borrowed(name), symbol);
            self.host_aliases.insert(name);
        }
    }

    /// The exported definitions [`Preemption`] leaves to the loader.
    pub(super) fn collect_preemptible(&mut self) {
        if self.preemption == Preemption::None {
            return;
        }
        let objs = self.objs;
        let named: crate::hash::HashSet<&str> = (objs.iter())
            .flat_map(|o| o.exports.iter().map(String::as_str))
            .collect();
        for sym in objs.iter().flat_map(|o| &o.symbols) {
            let name = sym.name.as_str();
            let Some(def) = self.defined.get(name).filter(|_| sym.binding != 0) else {
                continue;
            };
            // A protected definition binds its own component's references.
            let left = def.visibility == STV_DEFAULT
                && (self.preemption == Preemption::All || def.section != NativeSymSection::Text);
            let exported =
                exports_definition(def, named.contains(name), self.export_all, self.export_data);
            if left && exported {
                self.preemptible.insert(name);
            }
        }
    }

    /// Whether a reference reaches a preemptible definition through `.dynsym`:
    /// a branch, a GOT load, or an aarch64 page pair the note names, which a
    /// slot load replaces. Other fields bind to the image's own definition.
    pub(super) fn preempts(&self, sym: &NativeSymbol, rtype: u32) -> bool {
        let name = sym.name.as_str();
        let noted_pair = self.machine == NativeMachine::Aarch64
            && matches!(
                rtype,
                R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
            )
            && self.extern_data_names.contains(name);
        sym.binding != 0
            && (is_branch_reloc(self.machine, rtype)
                || is_got_reloc(self.machine, rtype)
                || noted_pair)
            && self.preemptible.contains(name)
    }

    /// Whether a code reference to a preemptible definition has a form GNU
    /// ld refuses in a shared object: one binding it to the image's own
    /// definition, which no dynamic relocation of read-only code redirects.
    pub(super) fn refuses_preempted(&self, sym: &NativeSymbol, reloc: &NativeReloc) -> bool {
        let name = sym.name.as_str();
        let machine = match self.machine {
            NativeMachine::X86_64 => EM_X86_64,
            NativeMachine::Aarch64 => EM_AARCH64,
        };
        let noted = self.extern_data_names.contains(name);
        sym.binding != 0
            && self.preemptible.contains(name)
            && super::super::lds_link::reach(machine, reloc.rtype, false, noted, reloc.addend)
                == super::super::lds_link::Reach::Refused
    }

    /// Whether `reloc` takes only an import's address, which its GOT slot
    /// holds: a GOT form, the aarch64 address pair, or an x86-64 `lea`.
    pub(super) fn takes_slot_address(&self, reloc: &NativeReloc, patch_offset: usize) -> bool {
        is_got_reloc(self.machine, reloc.rtype)
            || match self.machine {
                NativeMachine::X86_64 => {
                    reloc.rtype == R_X86_64_PC32
                        && reloc.addend == -4
                        && crate::badc_codegen::x86_64_lea_rip(&self.text, patch_offset)
                }
                NativeMachine::Aarch64 => {
                    reloc.addend == 0
                        && matches!(
                            reloc.rtype,
                            R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADD_ABS_LO12_NC
                        )
                }
            }
    }

    /// Route a reference [`Self::preempts`] to a call stub or a loader-filled slot.
    pub(super) fn admit_preempted(
        &mut self,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
    ) {
        let import_index = self.record_import(sym.name.as_str());
        self.pending_imports.push(PendingImportReloc {
            text_offset: patch_offset as u64,
            import_index,
            rtype: reloc.rtype,
            addend: reloc.addend,
            anchor: reloc.addend,
            target_section: NativeSymSection::Undef,
            slot_load: !is_branch_reloc(self.machine, reloc.rtype),
            sym_name: None,
        });
    }

    /// An x86-64 GOT reference is relaxed to a direct one where the link
    /// defines the symbol and the instruction has a direct form. A symbol
    /// the link defines, or holds as an absolute value, whose instruction
    /// has none gets an 8-byte `.data` slot holding its address, as does
    /// an unresolved weak symbol no zero rewrite reaches, and as does an
    /// unwind table's personality routine the link defines, which ld64
    /// gives a GOT entry. The slot is resolved like a pointer initializer,
    /// so a PIE takes an `R_X86_64_RELATIVE` for it. Imports read the
    /// writer's GOT.
    pub(super) fn allocate_got_slots(&mut self) {
        let objs = self.objs;
        let mut slot_of = BTreeMap::new();
        let first = align_usize(self.data.len(), 8) as u64;
        for (i, obj) in objs.iter().enumerate() {
            let resolver = self.resolver_calls(obj);
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            for reloc in super::super::comdat::live(&obj.text_relocs, &gone) {
                if !is_got_reloc(self.machine, reloc.rtype)
                    || resolver.calls.contains(&reloc.offset)
                {
                    continue;
                }
                let Some(sym) = obj.symbols.get(reloc.sym_idx) else {
                    continue;
                };
                let field = self.text_map[i].at(reloc.offset) as usize;
                if self.preempts(sym, reloc.rtype) || !self.needs_got_slot(sym, reloc.rtype, field)
                {
                    continue;
                }
                let slot = self.data_slot(&mut slot_of, i, (reloc.sym_idx, 0));
                self.got_slot_sites.insert((i, reloc.offset), slot);
            }
        }
        for (i, obj) in objs.iter().enumerate() {
            let personalities = (obj.compact_unwind.iter().filter_map(|e| e.personality)).chain(
                (obj.eh_frame.iter().flat_map(|t| &t.fields))
                    .filter(|f| f.got)
                    .map(|f| f.target),
            );
            for target in personalities {
                if obj.symbols.get(target.0).is_some_and(|s| self.defines(s)) {
                    let slot = self.data_slot(&mut slot_of, i, target);
                    self.unwind_slots.insert((i, target), slot);
                }
            }
        }
        for (i, obj) in objs.iter().enumerate() {
            let streams = [
                (&obj.data_relocs, SectionFamily::Data, &self.rw_map[i]),
                (&obj.relro_relocs, SectionFamily::RelRo, &self.relro_map[i]),
            ];
            let mut fields = Vec::new();
            for (relocs, family, map) in streams {
                let gone = self.comdats.displaced(i, family);
                for r in super::super::comdat::live(relocs, &gone) {
                    if is_data_got_reloc(self.machine, r.rtype) {
                        let in_slot = (self.machine == NativeMachine::Aarch64) as i64 * r.addend;
                        fields.push((map.at(r.offset), (r.sym_idx, in_slot)));
                    }
                }
            }
            for (field, target) in fields {
                let slot = self.data_slot(&mut slot_of, i, target);
                self.got_data_sites.insert(field, slot);
            }
        }
        if self.got_slot_relocs.is_empty() {
            return;
        }
        self.section_map.data.push(SectionContribution {
            input: None,
            name: ".got".to_string(),
            offset: first,
            size: self.data.len() as u64 - first,
        });
        if self.bss_size > 0 {
            align_up(
                &mut self.data,
                crate::badc_codegen::layout::bss_image_align(self.data_align),
            );
        }
    }

    /// The `.data` slot holding `symbol + addend` of `unit`: one per global
    /// for the link, one per local in its unit.
    fn data_slot(
        &mut self,
        slot_of: &mut BTreeMap<(usize, usize, &'a str, i64), u64>,
        unit: usize,
        (sym_idx, addend): SymRef,
    ) -> u64 {
        let objs = self.objs;
        let sym = &objs[unit].symbols[sym_idx];
        let key = if sym.binding == 0 {
            (unit, sym_idx, "", addend)
        } else {
            (usize::MAX, usize::MAX, sym.name.as_str(), addend)
        };
        *slot_of.entry(key).or_insert_with(|| {
            align_up(&mut self.data, 8);
            let slot = self.data.len() as u64;
            self.data.resize(self.data.len() + 8, 0);
            self.got_slot_relocs.push((unit, (sym_idx, addend), slot));
            slot
        })
    }

    /// Whether some unit defines `sym` or holds it as an absolute value.
    fn defines(&self, sym: &NativeSymbol) -> bool {
        match sym.section {
            NativeSymSection::Undef | NativeSymSection::Common => {
                let name = sym.name.as_str();
                self.defined.contains_key(name) || self.absolute_defined.contains_key(name)
            }
            NativeSymSection::Text
            | NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss
            | NativeSymSection::Abs => true,
            _ => false,
        }
    }
}
