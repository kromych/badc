//! Lay out TLS blocks and resolve thread-local references.

use super::{
    BTreeMap, BTreeSet, BlobMap, C5Error, Code, ElfTpoffTarget, Link, MODULE, MergedSymbol, Model,
    NativeMachine, NativeObject, NativeReloc, NativeSymSection, NativeSymbol, PendingImportReloc,
    R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21, R_AARCH64_TLSDESC_CALL,
    R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSGD_ADD_LO12_NC, R_AARCH64_TLSGD_ADR_PAGE21,
    R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC,
    R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTTPOFF, R_X86_64_TLSDESC_CALL, R_X86_64_TLSGD,
    R_X86_64_TLSLD, RelocSite, ResolverCalls, STT_TLS, STV_DEFAULT, SectionFamily, SharedLibrary,
    TLS_GET_ADDR, TLS_MODULE_BASE, TlsBinding, TlsPlace, TlvMerge, ToString, Vec,
    aarch64_dtprel_field, aarch64_tprel_field, align_usize, apply_tprel_reloc, copy_prefix, format,
    link_err, tls_relax, x86_64_tpoff_field,
};

impl<'a> Link<'a> {
    /// `_Thread_local` storage. The Mach-O TLV model resolves each
    /// access by a `__thread_vars` descriptor whose per-thread offset
    /// the linker fills, so multiple units' TLS blocks concatenate
    /// freely: each unit contributes [init bytes ++ zero-fill] to one
    /// merged block at its own alignment, and a descriptor's offset is
    /// rebased by the unit's base (a unit-local access) or set from the
    /// merged TLS symbol table (a cross-unit `extern _Thread_local`).
    /// The ELF and Windows/aarch64 paths achieve the same through
    /// `NT_BADC_ELF_TPOFF` fixups resolved in `resolve_tls_fixups`, so a
    /// multi-unit link rebases each access against the merged layout.
    /// The merged block's alignment is the largest unit alignment.
    pub(super) fn lay_out_tls(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        let uses_tlv = objs.iter().any(|o| {
            !o.macho_tlv_descriptors.is_empty()
                || !o.macho_tlv_fixups.is_empty()
                || !o.macho_tlv_descriptor_syms.is_empty()
        });
        let elf_tpoff_resolved =
            matches!(self.machine, NativeMachine::X86_64 | NativeMachine::Aarch64);
        let tls_objs: Vec<&NativeObject> = objs
            .iter()
            .filter(|o| !o.tls_data.is_empty() || o.tls_bss_size > 0)
            .collect();
        if !uses_tlv && !elf_tpoff_resolved && tls_objs.len() > 1 {
            return Err(link_err(
                Code::LINK,
                MODULE,
                "link_native_objects: more than one input object carries \
                 `_Thread_local` storage -- merging multiple TLS blocks needs \
                 per-unit TPOFF relocations against the merged layout, which \
                 aren't wired yet (TODO). Combine the `_Thread_local` \
                 definitions into a single translation unit.",
            ));
        }
        // Every unit's `.tdata` ahead of every unit's `.tbss`, as the ELF
        // linkers lay the block out, so the zero fill stays out of the
        // file image. A unit's zero fill keeps its offset modulo the unit's
        // alignment, and a single unit's block its layout.
        let place = |cursor: usize, residue: usize, align: usize| {
            cursor + (residue % align + align - cursor % align) % align
        };
        self.tls_places = alloc::vec![TlsPlace::default(); objs.len()];
        for (i, obj) in objs.iter().enumerate() {
            self.tls_align = self.tls_align.max(obj.tls_align);
            if obj.tls_data.is_empty() {
                continue;
            }
            let align = obj.tls_align.max(1);
            let base = place(self.tls_data.len(), 0, align);
            self.tls_data.resize(base, 0);
            let mut tdata = BlobMap::new(0, obj.tls_data.len() as u64);
            let gone = self.comdats.displaced(i, SectionFamily::Tdata);
            copy_prefix(&mut self.tls_data, &obj.tls_data, &mut tdata, &gone, align);
            self.tls_places[i] = TlsPlace {
                tdata,
                init_len: obj.tls_data.len(),
                tbss: BlobMap::new(self.tls_data.len() as u64, 0),
            };
        }
        self.tls_init_size = self.tls_data.len();
        // The zero fill is placed past the template and holds no bytes. A
        // block is addressed by a signed 32-bit offset from the thread
        // pointer (TPOFF32 on x86-64, the widest form any target has).
        let mut end = self.tls_init_size;
        for (i, obj) in objs.iter().enumerate() {
            if obj.tls_bss_size == 0 {
                continue;
            }
            let p = &mut self.tls_places[i];
            p.init_len = obj.tls_data.len();
            let align = obj.tls_align.max(1);
            let start = place(end, p.init_len, align) as u64;
            // The zero fill's sections lie past the template in the unit's
            // offsets.
            let gone: Vec<(u64, u64)> = (self.comdats.displaced(i, SectionFamily::Tbss))
                .iter()
                .map(|&(lo, hi)| (lo - p.init_len as u64, hi - p.init_len as u64))
                .collect();
            p.tbss = BlobMap::new(0, obj.tls_bss_size as u64);
            let last = p.tbss.lay_prefix(start, &gone, align as u64).pop();
            end = (last.map(|(lo, hi, at)| at + hi - lo))
                .and_then(|end| usize::try_from(end).ok())
                .filter(|&end| end <= i32::MAX as usize)
                .ok_or_else(|| {
                    link_err(
                        Code::LIMIT,
                        MODULE,
                        &format!(
                            "{}: {} bytes of zero-initialized thread-local storage take \
                             the thread's block past 2 GiB",
                            obj.source, obj.tls_bss_size
                        ),
                    )
                })?;
        }
        self.tls_zero_fill_len = end - self.tls_init_size;
        // A global definition resolves by name. Every object states its
        // own in its symbol table, where a strong definition outranks a
        // weak one; one listed only in the badc note counts as strong.
        for strong in [true, false] {
            for (i, obj) in objs.iter().enumerate() {
                let global = |s: &NativeSymbol| {
                    s.section == NativeSymSection::Tls && !s.name.is_empty() && s.binding != 0
                };
                let table = (obj.symbols.iter())
                    .filter(|s| global(s) && s.binding == if strong { 1 } else { 2 })
                    .filter(|s| {
                        !self
                            .comdats
                            .dropped
                            .contains(&(i, s.input_section.unwrap_or(u32::MAX)))
                    })
                    .map(|s| (s.name.as_str(), s.value, s.size, s.visibility));
                let note_only = (obj.tls_symbols.iter())
                    .filter(|(n, _, _)| {
                        strong && !obj.symbols.iter().any(|s| global(s) && s.name == *n)
                    })
                    .map(|(n, off, size)| (n.as_str(), *off, *size, STV_DEFAULT));
                for (name, value, size, visibility) in table.chain(note_only) {
                    let at = self.unit_tls_offset(i, value);
                    match self.tls_symbol_offsets.entry(name) {
                        crate::hash::Entry::Vacant(v) => {
                            v.insert(at);
                            self.tls_defined.insert(
                                name.to_string(),
                                MergedSymbol {
                                    section: NativeSymSection::Tls,
                                    value: at,
                                    size,
                                    kind: STT_TLS,
                                    visibility,
                                    weak: !strong,
                                },
                            );
                        }
                        crate::hash::Entry::Occupied(_) if strong => {
                            return Err(link_err(
                                Code::DUPLICATE_SYMBOL,
                                MODULE,
                                &format!("multiple definition of `{name}`"),
                            ));
                        }
                        crate::hash::Entry::Occupied(_) => {}
                    }
                }
            }
        }
        Ok(())
    }

    /// The merged thread-local offset of unit `unit`'s offset `off`.
    pub(super) fn unit_tls_offset(&self, unit: usize, off: u64) -> u64 {
        let p = &self.tls_places[unit];
        match off.checked_sub(p.init_len as u64) {
            None => p.tdata.prefix_at(off),
            Some(past) => p.tbss.prefix_at(past),
        }
    }

    /// Offset from the thread pointer of `offset` into the merged TLS
    /// block, under the ELF TLS ABI: variant II on x86_64 places the
    /// block, rounded up to its alignment, just below the thread
    /// pointer; variant I on aarch64 places it past the 16-byte TCB,
    /// rounded up the same way.
    fn tp_offset(&self, offset: u64) -> i64 {
        match self.machine {
            NativeMachine::X86_64 => {
                let block = self.tls_data.len() + self.tls_zero_fill_len;
                offset as i64 - align_usize(block, self.tls_align) as i64
            }
            NativeMachine::Aarch64 => (offset + align_usize(16, self.tls_align) as u64) as i64,
        }
    }

    /// A thread-local relocation no note fixup covers. A local-exec form
    /// takes `TPREL(S + A)` ([`Self::tp_offset`]); an executable rewrites the
    /// other models' sequences to it ([`tls_relax`]) where it defines the
    /// variable. A shared library's thread-local sits where the loader places
    /// that library's block, so an initial-exec reference to it reads a GOT
    /// slot the loader fills, and a general-dynamic or descriptor sequence is
    /// rewritten to that reference. A shared library
    /// needs the loader's dynamic TLS relocations, which this link does not
    /// make.
    pub(super) fn apply_tls_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
        resolver: &ResolverCalls,
    ) -> Result<(), C5Error> {
        if self.shared && !self.teb_tls(unit) {
            return self.apply_shared_tls_reloc(unit, sym, reloc, patch_offset, site);
        }
        let machine = self.machine;
        let local_exec = match machine {
            NativeMachine::X86_64 => x86_64_tpoff_field(reloc.rtype).is_some(),
            NativeMachine::Aarch64 => aarch64_tprel_field(reloc.rtype).is_some(),
        };
        if !local_exec && (self.allow_undefined || !tls_relax::transitions(machine, reloc.rtype)) {
            return Err(site.unsupported());
        }
        let to = match self.tls_binding(unit, sym)? {
            TlsBinding::Static(tpoff) => Model::LocalExec(tpoff + reloc.addend),
            TlsBinding::Library(_) if tls_relax::is_initial_exec(machine, reloc.rtype) => {
                self.import_thread_local(sym, patch_offset, reloc.rtype, reloc.addend);
                return Ok(());
            }
            TlsBinding::Library(lib)
                if local_exec || tls_relax::is_local_dynamic(machine, reloc.rtype) =>
            {
                return Err(site.library_thread_local(
                    &lib.soname,
                    "a local-exec or local-dynamic access reaches only the executable's own \
                     thread-locals",
                ));
            }
            TlsBinding::Library(_) => Model::InitialExec,
        };
        // An offset into the block reads from the thread pointer once the
        // module-base sequence before it is rewritten.
        let block_offset = match machine {
            NativeMachine::X86_64 => tls_relax::x86_64_dtpoff_field(reloc.rtype).is_some(),
            NativeMachine::Aarch64 => aarch64_dtprel_field(reloc.rtype).is_some(),
        };
        if let Model::LocalExec(value) = to
            && (local_exec || block_offset)
        {
            return apply_tprel_reloc(&mut self.text, patch_offset, value, site);
        }
        if tls_relax::calls_resolver(machine, reloc.rtype)
            && !resolver.opening.contains(&reloc.offset)
        {
            return Err(site.tls_sequence(
                to.name(),
                "followed by a relocated call to `__tls_get_addr`",
            ));
        }
        // The rewrite reads and writes the unit's own bytes only.
        let (base, origin, len) = self.text_map[unit].run(reloc.offset);
        let base = base as usize;
        let text = &mut self.text[base..base + len as usize];
        let at = (reloc.offset - origin) as usize;
        let field = match (machine, to) {
            (NativeMachine::X86_64, Model::LocalExec(value)) => {
                let value = value + tls_relax::x86_64_addend_bias(reloc.rtype);
                let imm = i32::try_from(value).map_err(|_| site.truncated(value))?;
                tls_relax::x86_64_rewrite(text, at, reloc.rtype, Model::LocalExec(imm))
            }
            (NativeMachine::X86_64, Model::InitialExec) => {
                tls_relax::x86_64_rewrite(text, at, reloc.rtype, Model::InitialExec)
            }
            (NativeMachine::Aarch64, Model::LocalExec(value)) => {
                let imm = u32::try_from(value).map_err(|_| site.truncated(value))?;
                tls_relax::aarch64_rewrite(text, at, reloc.rtype, Model::LocalExec(imm))
            }
            (NativeMachine::Aarch64, Model::InitialExec) => {
                tls_relax::aarch64_rewrite(text, at, reloc.rtype, Model::InitialExec)
            }
        }
        .map_err(|expected| site.tls_sequence(to.name(), expected))?;
        if let Some((field, rtype)) = field {
            // A RIP-relative field ends its instruction.
            let addend = if machine == NativeMachine::X86_64 {
                -4
            } else {
                0
            };
            self.import_thread_local(sym, base + field, rtype, addend);
        }
        Ok(())
    }

    /// A shared library's thread-local access keeps its dynamic model: the
    /// loader places the library's block, so each model
    /// reads a GOT entry the TLS dynamic relocations fill, and only an
    /// offset into the module's block is known at link time.
    fn apply_shared_tls_reloc(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
        reloc: &NativeReloc,
        patch_offset: usize,
        site: &RelocSite<'_>,
    ) -> Result<(), C5Error> {
        use crate::badc_codegen::{TlsGotForm as F, TlsGotKind as K};
        let x86 = self.machine == NativeMachine::X86_64;
        let use_of = match (self.machine, reloc.rtype) {
            (NativeMachine::X86_64, R_X86_64_TLSDESC_CALL)
            | (NativeMachine::Aarch64, R_AARCH64_TLSDESC_CALL) => return Ok(()),
            (NativeMachine::X86_64, R_X86_64_GOTPC32_TLSDESC) => Some((K::Descriptor, F::Pc32)),
            (NativeMachine::X86_64, R_X86_64_TLSGD) => Some((K::ModuleOffset, F::Pc32)),
            (NativeMachine::X86_64, R_X86_64_TLSLD) => Some((K::Module, F::Pc32)),
            (NativeMachine::X86_64, R_X86_64_GOTTPOFF) => Some((K::TpOffset, F::Pc32)),
            (NativeMachine::Aarch64, R_AARCH64_TLSDESC_ADR_PAGE21) => {
                Some((K::Descriptor, F::A64Page))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSDESC_LD64_LO12) => {
                Some((K::Descriptor, F::A64Lo12))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSDESC_ADD_LO12) => {
                Some((K::Descriptor, F::A64Lo12))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21) => {
                Some((K::TpOffset, F::A64Page))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC) => {
                Some((K::TpOffset, F::A64Lo12))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSGD_ADR_PAGE21) => {
                Some((K::ModuleOffset, F::A64Page))
            }
            (NativeMachine::Aarch64, R_AARCH64_TLSGD_ADD_LO12_NC) => {
                Some((K::ModuleOffset, F::A64Lo12))
            }
            _ => None,
        };
        let Some((kind, form)) = use_of else {
            // An offset into the module's block.
            let dtp_field = match self.machine {
                NativeMachine::X86_64 => tls_relax::x86_64_dtpoff_field(reloc.rtype).is_some(),
                NativeMachine::Aarch64 => aarch64_dtprel_field(reloc.rtype).is_some(),
            };
            if !dtp_field {
                return Err(site.tls_in_shared_object());
            }
            let crate::badc_codegen::TlsGotTarget::Local(off) =
                self.shared_tls_target(unit, sym)?
            else {
                return Err(site.tls_in_shared_object());
            };
            return apply_tprel_reloc(
                &mut self.text,
                patch_offset,
                off as i64 + reloc.addend,
                site,
            );
        };
        // An AArch64 relocation's addend offsets the variable; an x86-64
        // one is the RIP bias of its field.
        let target = match (kind, self.shared_tls_target(unit, sym)?) {
            (K::Module, _) => crate::badc_codegen::TlsGotTarget::Local(0),
            (_, crate::badc_codegen::TlsGotTarget::Local(off)) if !x86 => {
                crate::badc_codegen::TlsGotTarget::Local(off.wrapping_add_signed(reloc.addend))
            }
            (_, t) => t,
        };
        self.static_tls |= kind == K::TpOffset;
        let entry = crate::badc_codegen::TlsGotEntry { kind, target };
        let index = match self.tls_got.iter().position(|e| *e == entry) {
            Some(i) => i,
            None => {
                self.tls_got.push(entry);
                self.tls_got.len() - 1
            }
        };
        self.tls_got_fields.push(crate::badc_codegen::TlsGotField {
            site_text_offset: patch_offset as u64,
            entry: index,
            form,
            addend: if x86 { reloc.addend } else { 0 },
        });
        Ok(())
    }

    /// The module's own block (offset 0 for the module base), or an import
    /// of the thread-local kind the loader binds.
    fn shared_tls_target(
        &mut self,
        unit: usize,
        sym: &'a NativeSymbol,
    ) -> Result<crate::badc_codegen::TlsGotTarget, C5Error> {
        use crate::badc_codegen::TlsGotTarget;
        if sym.section == NativeSymSection::Undef && sym.name == TLS_MODULE_BASE {
            return Ok(TlsGotTarget::Local(0));
        }
        if sym.section == NativeSymSection::Tls && sym.binding != 2 {
            return Ok(TlsGotTarget::Local(self.unit_tls_offset(unit, sym.value)));
        }
        if let Some(&at) = self.tls_symbol_offsets.get(sym.name.as_str()) {
            return Ok(TlsGotTarget::Local(at));
        }
        if !self.allow_undefined {
            self.library_thread_local(&sym.name)?;
        }
        let idx = self.bind_import(sym, false);
        self.tls_imports.insert(idx);
        Ok(TlsGotTarget::Import(idx))
    }

    /// An initial-exec reference at `text_offset` to a shared library's
    /// thread-local reads the GOT slot of an import of the thread-local kind.
    fn import_thread_local(
        &mut self,
        sym: &'a NativeSymbol,
        text_offset: usize,
        rtype: u32,
        addend: i64,
    ) {
        let idx = self.bind_import(sym, false);
        self.tls_imports.insert(idx);
        self.pending_imports.push(PendingImportReloc {
            text_offset: text_offset as u64,
            import_index: idx,
            rtype,
            addend,
            anchor: addend,
            target_section: NativeSymSection::Undef,
            slot_load: true,
            sym_name: None,
        });
    }

    /// Where the thread-local `sym` names resolves for a reference from
    /// `unit`: an offset from the thread pointer into the executable's own
    /// block (0 for the module base), or the shared library defining it.
    fn tls_binding(&self, unit: usize, sym: &NativeSymbol) -> Result<TlsBinding<'a>, C5Error> {
        if sym.section == NativeSymSection::Undef && sym.name == TLS_MODULE_BASE {
            return Ok(TlsBinding::Static(0));
        }
        // A weak definition yields to a strong one elsewhere, so only a
        // local or strong definition in this unit resolves here.
        let offset = if sym.section == NativeSymSection::Tls && sym.binding != 2 {
            self.unit_tls_offset(unit, sym.value)
        } else if let Some(&at) = self.tls_symbol_offsets.get(sym.name.as_str()) {
            at
        } else {
            return self
                .library_thread_local(&sym.name)
                .map(TlsBinding::Library);
        };
        if self.teb_tls(unit) {
            return Ok(TlsBinding::Static(offset as i64));
        }
        Ok(TlsBinding::Static(self.tp_offset(offset)))
    }

    /// The unit reaches its thread-locals in the TEB block `_tls_index`
    /// selects: every PE image, and badc's own Windows objects.
    fn teb_tls(&self, unit: usize) -> bool {
        self.pe_image || !self.objs[unit].tls_index_fixups.is_empty()
    }

    /// A reference other than a thread-local access to a name the binding
    /// shared library exports as a thread-local is refused: the variable
    /// has an offset in each thread's block, not
    /// an address the loader could bind.
    pub(super) fn refuse_library_thread_local(&self, name: &str) -> Result<(), C5Error> {
        match self.shared_libs.iter().find(|l| l.exports.contains(name)) {
            Some(lib) if lib.tls_exports.contains(name) => Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "`{name}` is a thread-local of shared library `{}` but is referenced as \
                     an ordinary symbol",
                    lib.soname
                ),
            )),
            _ => Ok(()),
        }
    }

    /// The shared library defining the thread-local `name`, which the link
    /// does not; what the name is instead is an error. The first `-l`
    /// library exporting a name is the one a reference binds to.
    fn library_thread_local(&self, name: &str) -> Result<&'a SharedLibrary, C5Error> {
        let ordinary = |what: &str| {
            let msg = format!("`{name}` is accessed as a thread-local but {what}");
            Err(link_err(Code::RELOCATION, MODULE, &msg))
        };
        if self.defined.contains_key(name) {
            return ordinary("defined as an ordinary object");
        }
        match self.shared_libs.iter().find(|l| l.exports.contains(name)) {
            Some(lib) if lib.tls_exports.contains(name) => Ok(lib),
            Some(lib) => ordinary(&format!(
                "shared library `{}` defines it as an ordinary symbol",
                lib.soname
            )),
            None => Err(link_err(
                Code::UNDEFINED_SYMBOL,
                MODULE,
                &format!("undefined reference to `{name}`"),
            )),
        }
    }

    /// The `__tls_get_addr` sequences of `obj` an executable link rewrites.
    pub(super) fn resolver_calls(&self, obj: &NativeObject) -> ResolverCalls {
        let mut out = ResolverCalls::default();
        let resolver: BTreeSet<usize> = (obj.symbols.iter().enumerate())
            .filter(|(_, s)| s.section == NativeSymSection::Undef && s.name == TLS_GET_ADDR)
            .map(|(i, _)| i)
            .collect();
        if self.shared || self.allow_undefined || resolver.is_empty() {
            return out;
        }
        let calls: BTreeSet<u64> = (obj.text_relocs.iter())
            .filter(|r| resolver.contains(&r.sym_idx))
            .map(|r| r.offset)
            .collect();
        for r in &obj.text_relocs {
            let at = r.offset as usize;
            if let Some(call) = tls_relax::resolver_call(self.machine, r.rtype, &obj.text, at)
                && calls.contains(&(call as u64))
            {
                out.opening.insert(r.offset);
                out.calls.insert(call as u64);
            }
        }
        out
    }

    /// Each unit's `elf_tpoff_fixups` marks the instruction holding a
    /// TLS variable's offset immediate; the per-unit emit baked a
    /// single-unit default (or a 0 placeholder for an extern access),
    /// so each is re-resolved against the merged layout. The
    /// immediate's bias depends on the access model:
    ///   * x86_64 (Linux variant-2) places the block below the thread
    ///     pointer at `tp - roundup(memsz, align)`, `align` being the
    ///     writer's PT_TLS `p_align`, so the access computes `TP +
    ///     (merged_offset - roundup(merged_size, align))`.
    ///   * aarch64 Linux (variant-1) places the block above the thread
    ///     pointer after the 16-byte TCB, rounded up to `align`, so
    ///     `imm = roundup(16, align) + merged_offset` baked into an
    ///     `add` pair.
    ///   * Windows (both arches) reaches the block through the TEB's
    ///     TLS array (`r10`/`x16 = tls_array[_tls_index]`), so the
    ///     register already holds the module's block base and the
    ///     immediate is `merged_offset` with no bias (an x86_64 `lea`
    ///     disp32, an aarch64 `add` pair).
    /// `machine` does not separate the Windows and ELF models; the
    /// Windows TEB sequence always records a `_tls_index` fixup, so an
    /// object carrying any such fixup uses the Windows no-bias offset.
    pub(super) fn resolve_tls_fixups(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            let win_teb = self.teb_tls(i);
            if self.shared
                && !win_teb
                && let Some((text_off, _)) = obj.elf_tpoff_fixups.first()
            {
                let at = super::super::object::locate_reloc(&obj.source, ".text", *text_off);
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "{at}: a local-exec thread-local access cannot be used when making a \
                         shared object; recompile with -fPIC"
                    ),
                ));
            }
            let gone = self.comdats.displaced(i, SectionFamily::Text);
            for (text_off, target) in &obj.elf_tpoff_fixups {
                if super::super::comdat::in_spans(&gone, *text_off) {
                    continue;
                }
                let merged_offset = match target {
                    ElfTpoffTarget::Local(off) => self.unit_tls_offset(i, *off),
                    ElfTpoffTarget::Extern(name) => {
                        match self.tls_symbol_offsets.get(name.as_str()) {
                            Some(o) => *o,
                            // These forms reach the image's own block only.
                            None => {
                                let lib = self.library_thread_local(name)?;
                                let at = super::super::object::locate_reloc(
                                    &obj.source,
                                    ".text",
                                    *text_off,
                                );
                                return Err(link_err(
                                    Code::RELOCATION,
                                    MODULE,
                                    &format!(
                                        "{at}: `{name}` is a thread-local of shared library \
                                         `{}`, and this access reaches only the image's own \
                                         thread-locals",
                                        lib.soname,
                                    ),
                                ));
                            }
                        }
                    }
                };
                let patch = self.text_map[i].at(*text_off) as usize;
                if patch + 4 > self.text.len() {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!("TLS fixup offset 0x{text_off:x} out of range in object {i}",),
                    ));
                }
                match self.machine {
                    NativeMachine::X86_64 => {
                        // Windows: the `lea` adds disp32 to the TEB block
                        // base, so disp32 = merged_offset (no bias). Linux
                        // variant-2: the block sits below the thread
                        // pointer, so the `add` takes the negative TPOFF
                        // `merged_offset - merged_size`.
                        let value = if win_teb {
                            if merged_offset > i32::MAX as u64 {
                                return Err(link_err(
                                    Code::RELOCATION,
                                    MODULE,
                                    &format!(
                                        "TLS offset 0x{merged_offset:x} exceeds the \
                                     i32 immediate",
                                    ),
                                ));
                            }
                            merged_offset as i64
                        } else {
                            self.tp_offset(merged_offset)
                        };
                        self.text[patch..patch + 4].copy_from_slice(&(value as i32).to_le_bytes());
                    }
                    NativeMachine::Aarch64 => {
                        let tpoff = if win_teb {
                            merged_offset
                        } else {
                            self.tp_offset(merged_offset) as u64
                        };
                        if tpoff >= (1 << 24) {
                            return Err(link_err(
                                Code::RELOCATION,
                                MODULE,
                                &format!(
                                    "TLS TPOFF 0x{tpoff:x} exceeds the \
                                 hi12/lo12 range",
                                ),
                            ));
                        }
                        let patch_imm12 = |text: &mut [u8], at: usize, imm: u32| {
                            let mut insn = u32::from_le_bytes([
                                text[at],
                                text[at + 1],
                                text[at + 2],
                                text[at + 3],
                            ]);
                            insn = (insn & !(0xFFF << 10)) | ((imm & 0xFFF) << 10);
                            text[at..at + 4].copy_from_slice(&insn.to_le_bytes());
                        };
                        {
                            // The `add #hi12, lsl 12` at the fixup and the
                            // `add #lo12` right after it: the variant-1
                            // local-exec pair, or the TEB sequence's last two.
                            if patch + 8 > self.text.len() {
                                return Err(link_err(
                                    Code::MALFORMED_INPUT,
                                    MODULE,
                                    &format!(
                                        "TLS fixup offset 0x{text_off:x} out of \
                                     range in object {i}",
                                    ),
                                ));
                            }
                            patch_imm12(&mut self.text, patch, (tpoff >> 12) as u32);
                            patch_imm12(&mut self.text, patch + 4, (tpoff & 0xFFF) as u32);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Win64 `_tls_index` fixup sites in merged `.text` offsets; the PE
    /// writer patches each with the address of the `_tls_index` slot it
    /// lays out in the TLS directory.
    pub(super) fn rebase_tls_index_fixups(&self) -> Vec<usize> {
        let mut fixups: Vec<usize> = Vec::new();
        for (i, obj) in self.objs.iter().enumerate() {
            for &off in &obj.tls_index_fixups {
                fixups.push(self.text_map[i].at(off as u64) as usize);
            }
        }
        fixups
    }

    /// Mach-O TLV descriptors and fixups. Descriptors concatenate in
    /// unit order; each unit's fixups rebase `adrp_offset` by that
    /// unit's `.text` base and shift `descriptor_index` past the
    /// descriptors contributed by earlier units. A unit-local
    /// descriptor adds the unit's TLS base to its block offset; a
    /// symbol-keyed one (a cross-unit `extern _Thread_local` access)
    /// takes the variable's offset from the merged TLS symbol table.
    pub(super) fn merge_tlv_descriptors(&self) -> Result<TlvMerge, C5Error> {
        let mut descriptors: Vec<u64> = Vec::new();
        let mut fixups: Vec<crate::badc_codegen::MachoTlvFixup> = Vec::new();
        for (i, obj) in self.objs.iter().enumerate() {
            let desc_base = descriptors.len();
            let sym_for: BTreeMap<usize, &str> = obj
                .macho_tlv_descriptor_syms
                .iter()
                .map(|(idx, name)| (*idx, name.as_str()))
                .collect();
            for (di, &off) in obj.macho_tlv_descriptors.iter().enumerate() {
                let resolved = match sym_for.get(&di) {
                    Some(name) => *self.tls_symbol_offsets.get(*name).ok_or_else(|| {
                        link_err(
                            Code::UNDEFINED_SYMBOL,
                            MODULE,
                            &format!("unresolved `extern _Thread_local` reference to `{name}`",),
                        )
                    })?,
                    None => self.unit_tls_offset(i, off),
                };
                descriptors.push(resolved);
            }
            for fx in &obj.macho_tlv_fixups {
                fixups.push(crate::badc_codegen::MachoTlvFixup {
                    offset: self.text_map[i].at(fx.offset as u64) as usize,
                    descriptor_index: desc_base + fx.descriptor_index,
                    part: fx.part,
                });
            }
        }
        Ok(TlvMerge {
            descriptors,
            fixups,
        })
    }
}
