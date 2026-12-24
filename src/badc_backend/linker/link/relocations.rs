//! Resolve text and data references and bind imports.

use super::{
    BTreeSet, C5Error, Code, DataAbsReloc, DataImportBind, DataPcRel, DataSlot, EH_FRAME,
    GuardTableSymbol, Link, MODULE, MergedTarget, NativeMachine, NativeObject, NativeReloc,
    NativeSymSection, NativeSymbol, PendingImportReloc, R_AARCH64_ABS64, R_AARCH64_ADD_ABS_LO12_NC,
    R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26, R_AARCH64_JUMP26,
    R_AARCH64_LD64_GOT_LO12_NC, R_AARCH64_LDST64_ABS_LO12_NC, R_AARCH64_PREL32, R_AARCH64_PREL64,
    R_PE_ADDR32NB, R_X86_64_64, R_X86_64_GOT64, R_X86_64_GOTOFF64, R_X86_64_GOTPC32,
    R_X86_64_GOTPC64, R_X86_64_PC32, R_X86_64_PC64, RelocOrigin, RelocSite, SectionFamily, String,
    ToString, Vec, aarch64_is_tls, aarch64_reloc_desc, apply_absolute_reloc, displaced_fdes,
    format, got_relax, internal_err, is_branch_reloc, is_got_reloc, is_x86_64_got_distance,
    is_x86_64_got_pcrel, link_err, merged_target, park_data_ref, park_section_ref,
    resolve_merged_target, resolve_weak_undef_to_zero, x86_64_is_tls, x86_64_reloc_desc,
};

impl<'a> Link<'a> {
    /// Whether the GOT reference at `field` to `sym` reads a slot this
    /// link provides; see [`Self::allocate_got_slots`].
    pub(super) fn needs_got_slot(&self, sym: &NativeSymbol, rtype: u32, field: usize) -> bool {
        let name = sym.name.as_str();
        let section = sym.reference_section();
        let defined = match section {
            NativeSymSection::Text
            | NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss
            | NativeSymSection::Common => true,
            NativeSymSection::Undef => self.defined.get(name).is_some_and(|d| {
                !matches!(
                    d.section,
                    NativeSymSection::Got | NativeSymSection::ImageBase | NativeSymSection::Tls
                )
            }),
            _ => false,
        };
        let absolute = section == NativeSymSection::Abs
            || (section == NativeSymSection::Undef
                && !self.defined.contains_key(name)
                && self.absolute_defined.contains_key(name));
        // An aarch64 pair to a defined symbol relaxes to `adrp` + `add`,
        // which no page reaches for an absolute value.
        if self.machine == NativeMachine::Aarch64 {
            return absolute;
        }
        let how = got_relax::got_use(&self.text, field, rtype);
        if defined {
            return how == got_relax::GotUse::Operand;
        }
        if absolute {
            return true;
        }
        let unresolved_weak = sym.binding == 2
            && self.weak_undefined_is_zero
            && section == NativeSymSection::Undef
            && !self.defined.contains_key(name)
            && !self.data_binding_locals.contains(name)
            && !self.shlib_data_exports.contains(name)
            && !self.is_routed_import(name)
            && !self.shlib_exports.contains(name);
        // `resolve_weak_undef_to_zero` turns a REX `mov` into `mov $0`.
        let zero_rewrite = how == got_relax::GotUse::Load
            && field
                .checked_sub(3)
                .and_then(|i| self.text.get(i))
                .is_some_and(|b| (0x40..=0x4f).contains(b));
        unresolved_weak && !zero_rewrite
    }

    /// Whether any unit routes `name` to a dylib. A binding map keys an
    /// entry by the host symbol, which on Mach-O is the name's Mach-O
    /// spelling; test both so a reference from a foreign object matches.
    /// The import is still recorded under the reference's own name -- the
    /// per-format writer spells it.
    pub(super) fn is_routed_import(&self, name: &str) -> bool {
        self.routed_import_names.contains(name)
            || (self.routed_import_names)
                .contains(&*crate::badc_codegen::mach_o_name::spelling(name))
    }

    pub(super) fn record_import(&mut self, name: &'a str) -> usize {
        if let Some(&i) = self.import_idx_for_name.get(name) {
            return i;
        }
        let i = self.imports.len();
        self.imports.push(name.to_string());
        self.import_idx_for_name.insert(name, i);
        i
    }

    /// A PE image's exports and `/INCLUDE:` names name definitions, as
    /// link.exe requires: an export, the target of one under another name,
    /// or an included name that nothing in the link defines or imports is
    /// undefined. A forwarder names another DLL.
    pub(super) fn require_pe_exports_defined(&mut self) {
        let objs = self.objs;
        for obj in objs {
            let targets = (obj.export_aliases.iter())
                .filter(|a| !a.target.contains('.'))
                .map(|a| &a.target);
            let named = (obj.exports.iter().chain(targets).map(|n| (n, "an export")))
                .chain(obj.includes.iter().map(|n| (n, "an `/INCLUDE`")));
            for (name, what) in named {
                if !self.defined.contains_key(name.as_str())
                    && !self.tls_defined.contains_key(name.as_str())
                    && !self.shlib_exports.contains(name.as_str())
                {
                    self.note_undefined_at(name, &format!(" ({what} of {})", obj.source));
                }
            }
        }
    }

    /// Record a reference to the undefined `name`, left unpatched.
    fn note_undefined_at(&mut self, name: &str, site: &str) {
        let order = self.undefined.len();
        (self.undefined)
            .entry(name.to_string())
            .or_insert_with(|| (order, site.to_string()));
    }

    /// One diagnostic per undefined name, then `err`.
    pub(super) fn undefined_error(&mut self, err: Option<C5Error>) -> Option<C5Error> {
        let mut names: Vec<_> = core::mem::take(&mut self.undefined).into_iter().collect();
        names.sort_by_key(|(_, (order, _))| *order);
        let objs = self.objs;
        let mut diags: Vec<_> = (names.into_iter())
            .flat_map(|(name, (_, site))| {
                let note = objs.iter().find_map(|o| o.undefined_notes.get(&name));
                let note = note.map_or_else(String::new, |n| format!(": {n}"));
                let msg = format!("undefined reference to `{name}`{site}{note}");
                link_err(Code::UNDEFINED_SYMBOL, MODULE, &msg).into_diagnostics()
            })
            .collect();
        if diags.is_empty() {
            return err;
        }
        diags.extend(err.into_iter().flat_map(C5Error::into_diagnostics));
        Some(C5Error::Compile(diags))
    }

    /// Walk each unit's `text_relocs`, resolve each against the merged
    /// symbol table, and apply the patch in `text` at the unit's base
    /// plus the site offset, or park it for the writer.
    pub(super) fn resolve_text_relocs(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            let origin = RelocOrigin::in_object(obj, SectionFamily::Text);
            // badc's own objects state each local-exec site twice, as a
            // relocation for other linkers and as a note fixup, which
            // `resolve_tls_fixups` applies; on aarch64 a fixup covers the
            // `add` pair.
            let pair = self.machine == NativeMachine::Aarch64;
            let noted: BTreeSet<u64> = obj
                .elf_tpoff_fixups
                .iter()
                .flat_map(|&(off, _)| core::iter::once(off).chain(pair.then_some(off + 4)))
                .collect();
            let resolver = self.resolver_calls(obj);
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            for reloc in super::super::comdat::live(&obj.text_relocs, &gone) {
                if resolver.calls.contains(&reloc.offset) {
                    continue;
                }
                let sym = obj.symbols.get(reloc.sym_idx).ok_or_else(|| {
                    internal_err(MODULE, &format!(
                        "link_native_objects: object {i} reloc references symbol index {} out of \
                         range ({} symbols)",
                        reloc.sym_idx,
                        obj.symbols.len(),
                    ))
                })?;
                let patch_offset = self.text_map[i].at(reloc.offset) as usize;
                let tls = match self.machine {
                    NativeMachine::X86_64 => x86_64_is_tls(reloc.rtype),
                    NativeMachine::Aarch64 => aarch64_is_tls(reloc.rtype),
                };
                if tls {
                    if !noted.contains(&reloc.offset) {
                        let site = origin.at(
                            self.machine,
                            reloc.rtype,
                            origin.symbol_name(sym),
                            reloc.offset,
                        );
                        self.apply_tls_reloc(i, sym, reloc, patch_offset, &site, &resolver)?;
                    }
                    continue;
                }
                if self.preempts(sym, reloc.rtype) {
                    self.admit_preempted(sym, reloc, patch_offset);
                    continue;
                }
                if self.refuses_preempted(sym, reloc) {
                    let name = origin.symbol_name(sym);
                    let site = origin.at(self.machine, reloc.rtype, name, reloc.offset);
                    return Err(site.preempted_in_shared());
                }
                let sym_section = self.reference_section(i, sym);
                if let Some(&slot) = self.got_slot_sites.get(&(i, reloc.offset)) {
                    let site = origin.at(
                        self.machine,
                        reloc.rtype,
                        origin.symbol_name(sym),
                        reloc.offset,
                    );
                    // `G + A` is the slot's distance from the GOT base.
                    let to_slot = NativeReloc {
                        rtype: match (self.machine, reloc.rtype) {
                            (NativeMachine::X86_64, R_X86_64_GOT64) => R_X86_64_GOTOFF64,
                            (NativeMachine::X86_64, _) => R_X86_64_PC32,
                            (NativeMachine::Aarch64, R_AARCH64_ADR_GOT_PAGE) => {
                                R_AARCH64_ADR_PREL_PG_HI21
                            }
                            (NativeMachine::Aarch64, _) => R_AARCH64_LDST64_ABS_LO12_NC,
                        },
                        ..*reloc
                    };
                    let target = slot as i64 + reloc.addend;
                    park_data_ref(
                        &mut self.pending_imports,
                        patch_offset,
                        &to_slot,
                        (target, slot as i64),
                        &site,
                    )?;
                    continue;
                }
                let resolved_here = !matches!(sym_section, NativeSymSection::Undef)
                    || self.defined.contains_key(sym.name.as_str());
                let relaxed = self.relax_got_reference(reloc, patch_offset, resolved_here);
                let reloc = relaxed.as_ref().unwrap_or(reloc);
                let patch_offset = self.text_map[i].at(reloc.offset) as usize;
                let site = origin.at(
                    self.machine,
                    reloc.rtype,
                    origin.symbol_name(sym),
                    reloc.offset,
                );
                self.resolve_text_reloc(i, sym, sym_section, reloc, patch_offset, &site)?;
            }
        }
        Ok(())
    }

    /// A GOT reference whose symbol this link defines needs no
    /// indirection, so it relaxes to a direct reference: the aarch64
    /// `adrp :got:` + `ldr` pair becomes ADR_PREL / ADD_ABS with the
    /// `ldr` rewritten back to the `add` it came from, and an x86_64
    /// load, call or jump through the slot takes its direct form
    /// ([`got_relax`]) resolved as a PC32; any other x86_64 instruction
    /// was given a slot. A reference the link cannot resolve keeps the GOT:
    /// the slot is where the loader writes the symbol's address, and
    /// the relaxed form would instead materialize an address inside
    /// this image -- for an import, its call stub.
    fn relax_got_reference(
        &mut self,
        reloc: &NativeReloc,
        patch_offset: usize,
        resolved_here: bool,
    ) -> Option<NativeReloc> {
        if !resolved_here {
            return None;
        }
        if reloc.rtype == R_AARCH64_ADR_GOT_PAGE || reloc.rtype == R_AARCH64_LD64_GOT_LO12_NC {
            if reloc.rtype == R_AARCH64_LD64_GOT_LO12_NC
                && !got_relax::a64_ldr_to_add(&mut self.text, patch_offset)
            {
                return None;
            }
            return Some(NativeReloc {
                rtype: if reloc.rtype == R_AARCH64_ADR_GOT_PAGE {
                    R_AARCH64_ADR_PREL_PG_HI21
                } else {
                    R_AARCH64_ADD_ABS_LO12_NC
                },
                ..*reloc
            });
        }
        if self.machine == NativeMachine::X86_64 && is_x86_64_got_pcrel(reloc.rtype) {
            let how = got_relax::got_use(&self.text, patch_offset, reloc.rtype);
            let field = got_relax::relax(&mut self.text, patch_offset, how)?;
            return Some(NativeReloc {
                rtype: R_X86_64_PC32,
                offset: reloc.offset + field as u64 - patch_offset as u64,
                ..*reloc
            });
        }
        None
    }

    fn resolve_text_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        sym_section: NativeSymSection,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        // `GOT + A - P` (x86-64 psABI) names the GOT base whatever the
        // symbol; the assemblers emit it against the base's name.
        if self.machine == NativeMachine::X86_64
            && matches!(reloc.rtype, R_X86_64_GOTPC32 | R_X86_64_GOTPC64)
        {
            return park_section_ref(
                &mut self.pending_imports,
                patch_offset,
                reloc,
                (reloc.addend, reloc.addend),
                NativeSymSection::Got,
                site,
            );
        }
        if let Some(at) = (sym_section == sym.section)
            .then(|| self.symbol_offset(unit, sym))
            .flatten()
        {
            return self.place_target(patch_offset, reloc, (sym_section, at as i64), site);
        }
        match sym_section {
            NativeSymSection::Undef => {
                self.resolve_undefined_text_reloc(unit, sym, reloc, patch_offset, site)
            }
            NativeSymSection::Abs => {
                // `S + A` is a link-time constant, so the field takes it
                // here: no image base is involved and the value survives
                // a load-time slide unchanged.
                apply_absolute_reloc(
                    &mut self.text,
                    patch_offset,
                    sym.value as i64 + reloc.addend,
                    site,
                )
            }
            NativeSymSection::Common => {
                // C99 6.9.2 tentative definition: `coalesce_commons`
                // gave this name a `.bss` slot, so the merged table
                // already answers where it lands.
                let def = *self.defined.get(sym.name.as_str()).ok_or_else(|| {
                    internal_err(MODULE, &format!(
                        "link_native_objects: SHN_COMMON `{}` not coalesced (internal: coalesce_commons missed it)",
                        sym.name,
                    ))
                })?;
                self.place_target(patch_offset, reloc, (def.section, def.value as i64), site)
            }
            NativeSymSection::Tls => Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "reloc against `_Thread_local` symbol `{}` -- \
                 native-linker TLS lowering not yet wired",
                    sym.name,
                ),
            )),
            // `.rela.text` shouldn't target a DWARF section symbol; the
            // producer routes those through `.rela.debug_info` /
            // `.rela.debug_line` instead. No input symbol carries the
            // GOT section or the image base.
            NativeSymSection::DebugAbbrev
            | NativeSymSection::DebugLine
            | NativeSymSection::DebugStr
            | NativeSymSection::DebugInfo
            | NativeSymSection::DebugOther(_)
            | NativeSymSection::Got
            | NativeSymSection::ImageBase
            | NativeSymSection::Text
            | NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss => Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("`.rela.text` reloc targets {:?} symbol", sym.section,),
            )),
        }
    }

    /// A reference this unit leaves undefined: a cross-unit reference
    /// to a definition, an absolute constant, or an import.
    fn resolve_undefined_text_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        let def = self.defined.get(sym.name.as_str()).copied();
        if let Some(section @ (NativeSymSection::Got | NativeSymSection::ImageBase)) =
            def.map(|d| d.section)
        {
            // The image writer places the GOT and the image base.
            return park_section_ref(
                &mut self.pending_imports,
                patch_offset,
                reloc,
                (reloc.addend, reloc.addend),
                section,
                site,
            );
        }
        if let Some(def) = def {
            // Text-section targets can be patched in place because the
            // text segment's vmaddr is anchored before the merge runs;
            // data / bss targets depend on the final-image writer's
            // `.text`-to-`.data` gap, so they park through the same
            // path that local data refs use.
            if merged_target(def.section, 0, 0, 0).is_err() {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "defined entry for `{}` has non-progbits \
                     section {:?}",
                        sym.name, def.section,
                    ),
                ));
            }
            return self.place_target(patch_offset, reloc, (def.section, def.value as i64), site);
        }
        if let Some(&value) = self.absolute_defined.get(sym.name.as_str()) {
            if self.guard_cf.is_some() && GuardTableSymbol::named(&sym.name).is_some() {
                return Err(site.unsupported());
            }
            return apply_absolute_reloc(&mut self.text, patch_offset, value + reloc.addend, site);
        }
        if sym.name.is_empty() {
            // Every reloc the writer emits points at a named symbol.
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "reloc at object {unit} offset 0x{:x} points at \
                 unnamed UNDEF symbol",
                    reloc.offset,
                ),
            ));
        }
        self.admit_import(sym, reloc, patch_offset)
    }

    /// A reference the link set does not supply. STB_WEAK UNDEF entries
    /// with dylib routing are libc imports the dynamic linker resolves
    /// at load time; an unrouted weak reference resolves to address 0,
    /// as ELF leaves it, so the `if (fn) fn();` guard idiom skips the
    /// call -- unless a `-l` shared library exports the name, in which
    /// case it binds like a strong one, as a system linker binds it. A
    /// STB_GLOBAL UNDEF is an error, except under `allow_undefined` (a
    /// shared library), where it is a load-time import the host
    /// resolves through the `dlopen` global scope, or where a shared
    /// library or a binding supplies it.
    fn admit_import(
        &mut self,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
    ) -> Result<(), C5Error> {
        let name = sym.name.as_str();
        // A `#pragma binding(data ...)` local and a shared library's
        // data object are data imports: the reference reaches the object
        // through the GOT, never a PLT stub.
        let is_data_binding =
            self.data_binding_locals.contains(name) || self.shlib_data_exports.contains(name);
        // A site wanting the symbol's address takes no call stub -- a
        // stub is code. The relocation kind is the reference
        // toolchain's discriminator and survives here because an
        // unresolvable GOT reference stays unrelaxed; the note covers
        // the forms it does not classify, the aarch64 page-relative
        // pair that extern data and a function's address share. The
        // note names the symbol rather than the site, and one unit's
        // address-of puts an imported function there, so a branch
        // keeps its stub whatever the note says of the name.
        let slot_load = is_data_binding
            || is_got_reloc(self.machine, reloc.rtype)
            || self.slot_reads.contains(&(patch_offset as u64))
            || (!is_branch_reloc(self.machine, reloc.rtype)
                && self.extern_data_names.contains(name));
        if slot_load
            && !is_branch_reloc(self.machine, reloc.rtype)
            && !self.takes_slot_address(reloc, patch_offset)
        {
            let rtype = match self.machine {
                NativeMachine::X86_64 => x86_64_reloc_desc(reloc.rtype),
                NativeMachine::Aarch64 => aarch64_reloc_desc(reloc.rtype),
            };
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "`{name}` is an imported object the image reaches only through its GOT \
                     slot, which stands in for its address alone; the reference through \
                     {rtype} uses it in place or at an offset"
                ),
            ));
        }
        let routed = self.is_routed_import(name);
        let shlib_exported = self.shlib_exports.contains(name);
        if shlib_exported && !routed {
            self.refuse_library_thread_local(name)?;
        }
        let unresolved_weak = sym.binding == 2 && !is_data_binding && !routed && !shlib_exported;
        if unresolved_weak && !self.weak_undefined_is_zero && !self.allow_undefined {
            self.note_undefined_at(&sym.name, "");
            return Ok(());
        }
        if unresolved_weak && self.weak_undefined_is_zero {
            // A distance from the GOT base takes address 0 for the
            // symbol; the site's guard skips it.
            if is_x86_64_got_distance(self.machine, reloc.rtype) {
                self.pending_imports.push(PendingImportReloc {
                    text_offset: patch_offset as u64,
                    import_index: usize::MAX,
                    rtype: reloc.rtype,
                    addend: reloc.addend,
                    anchor: reloc.addend,
                    target_section: NativeSymSection::Abs,
                    slot_load: false,
                    sym_name: Some(name.into()),
                });
                return Ok(());
            }
            return resolve_weak_undef_to_zero(
                self.machine,
                &mut self.text,
                patch_offset,
                reloc,
                &sym.name,
            );
        }
        // Dylib routing names a symbol, not a unit: once any unit's
        // binding map places the name in a dylib, every reference to it
        // in the link is that import. A foreign object (a Mach-O
        // archive member) states no routing of its own and reaches its
        // libc through this.
        if sym.binding == 1
            && !self.allow_undefined
            && !is_data_binding
            && !shlib_exported
            && !routed
        {
            self.note_undefined_at(&sym.name, "");
            return Ok(());
        }
        let idx = self.bind_import(sym, routed);
        if is_branch_reloc(self.machine, reloc.rtype) {
            self.branch_imports.insert(idx);
        } else if self.extern_data_names.contains(name) {
            self.object_imports.insert(idx);
        }
        self.pending_imports.push(PendingImportReloc {
            text_offset: patch_offset as u64,
            import_index: idx,
            rtype: reloc.rtype,
            addend: reloc.addend,
            anchor: reloc.addend,
            target_section: NativeSymSection::Undef,
            slot_load,
            sym_name: None,
        });
        Ok(())
    }

    /// Record admitted `sym` as an import. A global UNDEF admitted has no
    /// dylib routing; it is marked flat so the writer emits a load-time
    /// flat-namespace import. A weak one admitted through a shared
    /// library's export, or (Mach-O) under `allow_undefined`, needs the same
    /// marking; a routed weak carries its own dylib assignment.
    pub(super) fn bind_import(&mut self, sym: &'a NativeSymbol, routed: bool) -> usize {
        if sym.binding == 1 || (sym.binding == 2 && !routed) {
            self.flat_imports.insert(sym.name.clone());
        }
        self.record_import(sym.name.as_str())
    }

    /// Apply or park a text relocation: `S + A`, `S` the anchor a parked one takes.
    fn place_target(
        &mut self,
        patch_offset: usize,
        reloc: &NativeReloc,
        (section, value): (NativeSymSection, i64),
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        let target = merged_target(section, value, reloc.addend, self.data.len())?;
        let (MergedTarget::Text(anchor) | MergedTarget::Data(anchor)) =
            merged_target(section, value, 0, self.data.len())?;
        resolve_merged_target(
            &mut self.text,
            &mut self.thunk_islands,
            &mut self.pending_imports,
            &mut self.applied_text_relocs,
            patch_offset,
            reloc,
            (target, anchor),
            site,
        )
    }

    /// `.rela.data` / relro / `.rela.tdata` entries. Each points at an
    /// 8-byte slot in its own blob whose final value is the runtime VA
    /// of another global; the target resolves to a merged-image offset
    /// and queues for the writer to patch once `data_vaddr` is
    /// committed. A `.rela.tdata` slot resolves the same way; only the
    /// segment the slot lives in differs.
    pub(super) fn resolve_data_relocs(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            // A relocation site is a blob offset, so it moves with the
            // section that carries it.
            let gone = |family| self.comdats.displaced(i, family);
            let (data, mut relro, tls) = (
                gone(SectionFamily::Data),
                gone(SectionFamily::RelRo),
                gone(SectionFamily::Tdata),
            );
            // The FDEs a displaced group's code took along stay unrelocated.
            for s in obj.sections.iter().filter(|s| s.name == EH_FRAME) {
                relro.extend(displaced_fdes(obj, i, s, &self.comdats));
            }
            relro.sort_unstable();
            let live = super::super::comdat::live;
            let sited: Vec<(&NativeReloc, u64, bool)> = live(&obj.data_relocs, &data)
                .map(|r| (r, self.rw_map[i].at(r.offset), false))
                .chain(
                    live(&obj.relro_relocs, &relro)
                        .map(|r| (r, self.relro_map[i].at(r.offset), false)),
                )
                .chain(
                    live(&obj.tls_relocs, &tls)
                        .map(|r| (r, self.unit_tls_offset(i, r.offset), true)),
                )
                .collect();
            for (reloc, slot_offset, in_tls) in sited {
                if let Some(&slot) = self.got_data_sites.get(&slot_offset).filter(|_| !in_tls) {
                    let in_field = (self.machine == NativeMachine::X86_64) as i64 * reloc.addend;
                    self.data_pcrel_relocs.push(DataPcRel {
                        slot_offset,
                        target: MergedTarget::Data(slot as i64 + in_field),
                        anchor: MergedTarget::Data(slot as i64),
                        width: 4,
                        image_relative: false,
                        branch26: false,
                    });
                    continue;
                }
                self.resolve_data_reloc(i, obj, reloc, slot_offset, in_tls)?;
            }
        }
        for (unit, (sym_idx, addend), slot) in core::mem::take(&mut self.got_slot_relocs) {
            let reloc = NativeReloc {
                offset: slot,
                sym_idx,
                rtype: match self.machine {
                    NativeMachine::X86_64 => R_X86_64_64,
                    NativeMachine::Aarch64 => R_AARCH64_ABS64,
                },
                addend,
            };
            self.resolve_data_reloc(unit, &objs[unit], &reloc, slot, false)?;
        }
        // Init/fini array slots: each 8-byte slot holds a `.text`
        // function pointer, so it needs the same absolute relocation as
        // a function-pointer data initializer -- an R_*_RELATIVE in the
        // PIE the final-image writer emits.
        let arrays = [
            (Some(self.init_array.0), &self.init_entries),
            (Some(self.fini_array.0), &self.fini_entries),
            (self.tls_callback_array, &self.tls_callbacks),
        ];
        for (start, entries) in arrays {
            for (k, &text_off) in entries.iter().enumerate() {
                self.data_abs_relocs.push(DataAbsReloc {
                    slot_offset: start.unwrap_or_default() + (k * 8) as u64,
                    target: MergedTarget::Text(text_off as i64),
                    anchor: MergedTarget::Text(text_off as i64),
                });
            }
        }
        Ok(())
    }

    fn resolve_data_reloc(
        &mut self,
        unit: usize,
        obj: &'a NativeObject,
        reloc: &NativeReloc,
        slot_offset: u64,
        in_tls: bool,
    ) -> Result<(), C5Error> {
        if reloc.sym_idx >= obj.symbols.len() {
            return Err(internal_err(
                MODULE,
                &format!(
                    "link_native_objects: .rela.data sym_idx {} out of range in object {unit}",
                    reloc.sym_idx,
                ),
            ));
        }
        let sym = &obj.symbols[reloc.sym_idx];
        let section = self.reference_section(unit, sym);
        // A pc-relative slot in the data stream (a switch dispatch
        // table in folded `.rodata`, an assembler `label - .` record in
        // a folded named section): the value is `S + A - P`, deferred
        // to the writer since the text-to-data vaddr gap is unknown
        // here.
        let pcrel_width: Option<u8> =
            match (self.machine, reloc.rtype) {
                (NativeMachine::X86_64, R_X86_64_PC32)
                | (NativeMachine::Aarch64, R_AARCH64_PREL32) => Some(4),
                (NativeMachine::X86_64, R_X86_64_PC64)
                | (NativeMachine::Aarch64, R_AARCH64_PREL64) => Some(8),
                _ => None,
            };
        let slot = match (self.machine, reloc.rtype) {
            _ if reloc.rtype == R_PE_ADDR32NB => Some(DataSlot::ImageRelative),
            (NativeMachine::Aarch64, R_AARCH64_JUMP26 | R_AARCH64_CALL26) => {
                Some(DataSlot::Branch26)
            }
            _ => pcrel_width.map(DataSlot::PcRel),
        };
        if let Some(slot) = slot {
            return self.resolve_data_pcrel(unit, sym, reloc, slot_offset, in_tls, slot);
        }
        // The remaining kinds are the 8-byte absolute pointer
        // initializers.
        let is_abs64 = matches!(
            (self.machine, reloc.rtype),
            (NativeMachine::X86_64, R_X86_64_64) | (NativeMachine::Aarch64, R_AARCH64_ABS64)
        );
        if !is_abs64 {
            let origin = RelocOrigin::in_object(obj, SectionFamily::Data);
            return Err(origin
                .at(
                    self.machine,
                    reloc.rtype,
                    origin.symbol_name(sym),
                    reloc.offset,
                )
                .unsupported());
        }
        // A slot naming an `SHN_ABS` symbol takes `S + A` directly: the
        // value is a link-time constant, so no load-time relocation
        // carries it.
        let abs_value = match section {
            NativeSymSection::Abs => Some(sym.value as i64),
            NativeSymSection::Undef if !self.defined.contains_key(sym.name.as_str()) => {
                self.absolute_defined.get(sym.name.as_str()).copied()
            }
            _ => None,
        };
        if let Some(value) = abs_value {
            if let Some(guard) = self.guard_slot(sym, slot_offset, reloc.addend, in_tls)? {
                self.guard_cf.as_mut().unwrap().slots.push(guard);
            }
            return self.write_data_slot(slot_offset, in_tls, value + reloc.addend, "absolute");
        }
        if !in_tls && sym.binding != 0 && self.preemptible.contains(sym.name.as_str()) {
            let import = self.record_import(sym.name.as_str());
            self.data_import_refs.push(DataImportBind {
                data_offset: slot_offset,
                import,
                addend: reloc.addend,
            });
            return Ok(());
        }
        let resolved_section = match section {
            NativeSymSection::Undef | NativeSymSection::Common => {
                // Common targets were coalesced into `.bss` and join
                // `defined` with section == Bss; the lookup is the same
                // as for an Undef cross-unit reference.
                match self.defined.get(sym.name.as_str()) {
                    Some(d) => d.section,
                    // An unresolved weak reference in a data initializer
                    // takes the absolute value 0 + addend (ELF behavior);
                    // the slot is patched now and no reloc survives. A
                    // name a `-l` shared library exports binds instead,
                    // in the arm below.
                    None if sym.binding == 2
                        && self.weak_undefined_is_zero
                        && !self.is_routed_import(sym.name.as_str())
                        && !self.shlib_exports.contains(sym.name.as_str()) =>
                    {
                        return self.write_data_slot(slot_offset, in_tls, reloc.addend, "weak");
                    }
                    // A data initializer naming an import is left to the PLT pass.
                    None if self.shlib_exports.contains(sym.name.as_str())
                        || self.is_routed_import(sym.name.as_str())
                        || self.import_idx_for_name.contains_key(sym.name.as_str()) =>
                    {
                        if !self.is_routed_import(sym.name.as_str()) {
                            self.refuse_library_thread_local(&sym.name)?;
                        }
                        let idx = self.record_import(sym.name.as_str());
                        self.flat_imports.insert(sym.name.clone());
                        let refs = if in_tls {
                            &mut self.tls_data_import_refs
                        } else {
                            &mut self.data_import_refs
                        };
                        refs.push(DataImportBind {
                            data_offset: slot_offset,
                            import: idx,
                            addend: reloc.addend,
                        });
                        return Ok(());
                    }
                    None => {
                        let site = if in_tls {
                            " (`_Thread_local` initializer)"
                        } else {
                            " (data initializer)"
                        };
                        self.note_undefined_at(&sym.name, site);
                        return Ok(());
                    }
                }
            }
            NativeSymSection::Tls => {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        ".rela.data targets `_Thread_local` symbol `{}` -- \
                     native-linker TLS lowering not yet wired",
                        sym.name,
                    ),
                ));
            }
            other => other,
        };
        // The image base is in neither merged stream; the PE writer places it.
        if resolved_section == NativeSymSection::ImageBase {
            let slot = crate::badc_codegen::ImageBaseSlot {
                data_offset: slot_offset,
                addend: reloc.addend,
            };
            if in_tls {
                self.tls_image_base_slots.push(slot);
            } else {
                self.image_base_slots.push(slot);
            }
            return Ok(());
        }
        // The referencing unit's own definition rebases by that unit's
        // base; a resolved cross-unit one is already merged.
        let resolved_value = match section {
            NativeSymSection::Undef | NativeSymSection::Common => self
                .defined
                .get(sym.name.as_str())
                .map(|d| d.value as i64)
                .unwrap(),
            NativeSymSection::RoData
            | NativeSymSection::RelRo
            | NativeSymSection::Data
            | NativeSymSection::Bss => self.symbol_offset(unit, sym).unwrap_or(0) as i64,
            NativeSymSection::Text => self.symbol_offset(unit, sym).unwrap_or(0) as i64,
            NativeSymSection::Tls => {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        ".rela.data points at `_Thread_local` symbol `{}` -- \
                     native-linker TLS lowering not yet wired",
                        sym.name,
                    ),
                ));
            }
            NativeSymSection::Abs => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela.data ABS symbol `{}` reached the \
                     section-relative path",
                        sym.name,
                    ),
                ));
            }
            NativeSymSection::Got | NativeSymSection::ImageBase => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "input symbol `{}` carries the {section:?} section",
                        sym.name,
                    ),
                ));
            }
            NativeSymSection::DebugAbbrev
            | NativeSymSection::DebugLine
            | NativeSymSection::DebugStr
            | NativeSymSection::DebugInfo
            | NativeSymSection::DebugOther(_) => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela.data points at {:?} symbol `{}`",
                        sym.section, sym.name,
                    ),
                ));
            }
        };
        let target = merged_target(
            resolved_section,
            resolved_value,
            reloc.addend,
            self.data.len(),
        )
        .map_err(|_| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    ".rela.data target `{}` lives in {:?}",
                    sym.name, resolved_section,
                ),
            )
        })?;
        // The anchor is the resolved symbol alone; the addend may
        // displace `target` outside the image (a negative addend below
        // the first object), which only the anchored writers can place,
        // so the in-image check applies to the anchor.
        let anchor = match target {
            MergedTarget::Text(o) => MergedTarget::Text(o - reloc.addend),
            MergedTarget::Data(o) => MergedTarget::Data(o - reloc.addend),
        };
        let off = match anchor {
            MergedTarget::Text(o) | MergedTarget::Data(o) => o,
        };
        if off < 0 {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(".rela.data resolved to negative offset {off}",),
            ));
        }
        let dest = if in_tls {
            &mut self.tls_abs_relocs
        } else {
            &mut self.data_abs_relocs
        };
        dest.push(DataAbsReloc {
            slot_offset,
            target,
            anchor,
        });
        Ok(())
    }

    /// A data slot whose value is `S + A` less the slot's address or the
    /// image base, in the form `slot` gives.
    fn resolve_data_pcrel(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        slot_offset: u64,
        in_tls: bool,
        slot: DataSlot,
    ) -> Result<(), C5Error> {
        let image_relative = slot == DataSlot::ImageRelative;
        let width = match slot {
            DataSlot::PcRel(width) => width,
            DataSlot::ImageRelative | DataSlot::Branch26 => 4,
        };
        let what = match slot {
            DataSlot::ImageRelative => "image-relative data slot",
            DataSlot::Branch26 => "branch in a data section",
            DataSlot::PcRel(_) => "pc-relative data slot",
        };
        let (section, value) = match self.reference_section(unit, sym) {
            NativeSymSection::Undef | NativeSymSection::Common => {
                let Some(d) = self.defined.get(sym.name.as_str()) else {
                    let name = sym.name.as_str();
                    let import = self.shlib_exports.contains(name)
                        || self.is_routed_import(name)
                        || self.import_idx_for_name.contains_key(name);
                    if image_relative && !in_tls && width == 4 && import {
                        let import = self.record_import(name);
                        self.flat_imports.insert(sym.name.clone());
                        self.data_import_rva_refs.push(DataImportBind {
                            data_offset: slot_offset,
                            import,
                            addend: reloc.addend,
                        });
                        return Ok(());
                    }
                    self.note_undefined_at(&sym.name, &format!(" ({what})"));
                    return Ok(());
                };
                (d.section, d.value as i64)
            }
            NativeSymSection::Abs => {
                return Err(link_err(
                    Code::UNSUPPORTED,
                    MODULE,
                    &format!("a {what} names `{}`, an absolute symbol", sym.name),
                ));
            }
            other => match self.symbol_offset(unit, sym) {
                Some(v) => (other, v as i64),
                None => {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "pc-relative data slot targets {other:?} symbol `{}`",
                            sym.name,
                        ),
                    ));
                }
            },
        };
        if in_tls && !image_relative {
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "pc-relative relocation against `{}` in the `_Thread_local` \
                 initialization template: the template is copied per thread, \
                 so a displacement from it has no fixed value",
                    sym.name,
                ),
            ));
        }
        if in_tls || section == NativeSymSection::ImageBase {
            // The image base's RVA is the addend; no RVA slot is in the TLS template.
            let value = match section {
                NativeSymSection::ImageBase if image_relative => reloc.addend,
                _ => {
                    return Err(link_err(
                        Code::UNSUPPORTED,
                        MODULE,
                        &format!(
                            "a {what} against `{}` in this stream is not one the merge places",
                            sym.name
                        ),
                    ));
                }
            };
            let seg = if in_tls {
                &mut self.tls_data
            } else {
                &mut self.data
            };
            let slot = slot_offset as usize;
            let field = seg.get_mut(slot..slot + 4).ok_or_else(|| {
                internal_err(MODULE, &format!("{what} 0x{slot:x} past end of segment"))
            })?;
            field.copy_from_slice(&(value as u32).to_le_bytes());
            return Ok(());
        }
        self.data_pcrel_relocs.push(DataPcRel {
            slot_offset,
            target: merged_target(section, value, reloc.addend, self.data.len())?,
            anchor: merged_target(section, value, 0, self.data.len())?,
            width,
            image_relative,
            branch26: slot == DataSlot::Branch26,
        });
        Ok(())
    }

    /// Store a link-time constant into an 8-byte slot of the data or
    /// the TLS template stream.
    fn write_data_slot(
        &mut self,
        slot_offset: u64,
        in_tls: bool,
        value: i64,
        what: &str,
    ) -> Result<(), C5Error> {
        let slot = slot_offset as usize;
        let seg = if in_tls {
            &mut self.tls_data
        } else {
            &mut self.data
        };
        if slot + 8 > seg.len() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "{what} data reloc slot 0x{slot:x} past end of segment (len {})",
                    seg.len(),
                ),
            ));
        }
        seg[slot..slot + 8].copy_from_slice(&value.to_le_bytes());
        Ok(())
    }
}
