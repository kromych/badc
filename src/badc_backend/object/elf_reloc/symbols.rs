//! Collect, classify and emit defined and undefined ELF symbols.

use super::{
    AbsAddrTarget, AddrPart, AsmLabelSym, AsmSymDecl, AsmSymValue, AsmTextLabelSym, BTreeMap,
    BTreeSet, C5Error, CarvePlan, Code, DataHome, ELF64_RELA_SIZE, ElfClass, ExternAddrForm,
    Machine, MapClass, MapMark, RelocAbi, RelocTables, RelocWriter, SEH_NONE, SHF_EXECINSTR,
    SHF_MERGE, SHF_TLS, SHIDX_BSS, SHIDX_DATA, SHIDX_DEBUG_ABBREV, SHIDX_DEBUG_LINE,
    SHIDX_DEBUG_STR, SHIDX_TBSS, SHIDX_TDATA, SHIDX_TEXT, STB_GLOBAL, STB_GNU_UNIQUE, STB_LOCAL,
    STB_WEAK, STO_AARCH64_VARIANT_PCS, STT_FILE, STT_FUNC, STT_NOTYPE, STT_OBJECT, STT_SECTION,
    STT_TLS, STV_DEFAULT, String, Sym, SymSection, TLS_MODULE_BASE, Vec, alias_chain_end,
    build_string_table, format, map_syms, pack_sym_info, st_type_of,
};

impl<'a> RelocWriter<'a> {
    /// The null entry, one `STT_FILE` per source file, one `STT_SECTION`
    /// per fixed section (the `.debug_*` ones under `-g` only, since the
    /// sections are not written otherwise), the local `STT_TLS` anchors the
    /// local-exec relocations of `static _Thread_local` accesses bind
    /// against, and one `STT_SECTION` per named entry.
    pub(super) fn emit_section_symbols(&mut self) {
        let (program, build) = (self.program, self.build);
        let file_basename = crate::badc_backend::host::path_base_name(&program.source_path);
        self.names.file_names = if program.asm_unit {
            program.asm_file_names.iter().map(|s| s.as_str()).collect()
        } else {
            alloc::vec![file_basename]
        };
        let syms = &mut self.syms;
        syms.push(Sym::default());
        for _ in &self.names.file_names {
            syms.push(Sym {
                st_name: 0,
                st_info: pack_sym_info(STB_LOCAL, STT_FILE),
                st_shndx: SymSection::Abs,
                ..Default::default()
            });
        }
        syms.text_sym_idx = syms.symbols.len() as u64;
        syms.data_sym_idx = syms.text_sym_idx + 1;
        syms.bss_sym_idx = syms.text_sym_idx + 2;
        syms.debug_line_sym_idx = syms.text_sym_idx + 3;
        syms.debug_abbrev_sym_idx = syms.text_sym_idx + 4;
        syms.debug_str_sym_idx = syms.text_sym_idx + 5;
        let mut fixed_section_shndx = alloc::vec![SHIDX_TEXT, SHIDX_DATA, SHIDX_BSS];
        if cfg!(feature = "debuginfo") && build.debug_info {
            fixed_section_shndx.push(SHIDX_DEBUG_LINE);
            fixed_section_shndx.push(SHIDX_DEBUG_ABBREV);
            fixed_section_shndx.push(SHIDX_DEBUG_STR);
        }
        syms.fixed_section_syms =
            syms.text_sym_idx..syms.text_sym_idx + fixed_section_shndx.len() as u64;
        for shndx in fixed_section_shndx {
            syms.push(Sym {
                st_info: pack_sym_info(STB_LOCAL, STT_SECTION),
                st_shndx: SymSection::Sec(shndx),
                ..Default::default()
            });
        }
        if self.has_tls {
            for shndx in [SHIDX_TDATA, SHIDX_TBSS] {
                let idx = syms.push(Sym {
                    st_info: pack_sym_info(STB_LOCAL, STT_TLS),
                    st_shndx: SymSection::Sec(shndx),
                    ..Default::default()
                });
                if shndx == SHIDX_TDATA {
                    syms.tdata_sec_sym = idx;
                } else {
                    syms.tbss_sec_sym = idx;
                }
            }
        }
        let layout = &mut self.layout;
        let carve = &mut layout.carve;
        for k in 0..carve.table.entries.len() {
            let inherited = [
                (".text", layout.text_shadowed, syms.text_sym_idx),
                (".data", layout.data_shadowed, syms.data_sym_idx),
                (".bss", layout.bss_shadowed, syms.bss_sym_idx),
            ]
            .into_iter()
            .find(|&(name, dropped, _)| {
                let e = &carve.table.entries[k];
                dropped && e.name == name && e.group.is_none()
            })
            .map(|(_, _, sym)| sym);
            if let Some(sym) = inherited {
                carve.sym_idx[k] = sym;
                syms.symbols[sym as usize].st_shndx = SymSection::Sec(carve.shndx[k]);
                continue;
            }
            carve.sym_idx[k] = syms.push(Sym {
                st_info: pack_sym_info(STB_LOCAL, STT_SECTION),
                st_shndx: SymSection::Sec(carve.shndx[k]),
                ..Default::default()
            });
        }
    }

    /// Function symbols, split by linkage since ELF requires every LOCAL
    /// symbol to precede every GLOBAL one.
    pub(super) fn classify_functions(&mut self) {
        use crate::badc_codegen::asm::AsmSymBind;
        use crate::badc_codegen::symbol::SymbolClass;
        let (program, build) = (self.program, self.build);
        let names = &mut self.names;
        let func_linkage_by_pc: BTreeMap<usize, crate::badc_codegen::symbol::Linkage> = program
            .symbols
            .iter()
            .filter(|s| s.class == SymbolClass::Fun as i64 && s.defined_here && !s.is_alias)
            .map(|s| (s.val as usize, s.linkage))
            .collect();
        let weak_library_fns: BTreeSet<&str> = program
            .symbols
            .iter()
            .filter(|s| s.is_weak && s.class == SymbolClass::Sys as i64)
            .map(|s| s.name.as_str())
            .collect();
        names.weak_names = program
            .symbols
            .iter()
            .filter(|s| s.is_weak && s.is_link_entity() && !s.name.is_empty())
            .map(|s| s.link_name())
            .chain(program.asm_weak_names.iter().map(|s| s.as_str()))
            .chain(
                build
                    .imports
                    .imports
                    .iter()
                    .filter(|i| weak_library_fns.contains(i.local_name.as_str()))
                    .map(|i| i.real_symbol.as_str()),
            )
            .chain(
                build
                    .asm_sym_decls
                    .iter()
                    .filter(|d| d.bind == AsmSymBind::Weak)
                    .map(|d| d.name.as_str()),
            )
            .collect();
        // An asm directive on a name the front end also marked wins: it
        // names the visibility explicitly.
        names.visibility = program
            .symbols
            .iter()
            .filter(|s| s.is_link_entity() && !s.name.is_empty())
            .filter_map(|s| Some((s.link_name(), s.visibility?)))
            .chain(program.asm_visibility.iter().map(|(n, v)| (n.as_str(), *v)))
            .collect();
        names.variant_pcs = program.variant_pcs.iter().map(String::as_str).collect();
        let interposable: BTreeSet<&str> = (program.symbols.iter())
            .filter(|s| program.interposable_refs && s.is_interposable_definition())
            .map(|s| s.def_link_name())
            .collect();
        for (&ent_pc, name) in build.func_ent_pcs.iter().zip(&build.func_names) {
            if names.weak_names.contains(name.as_str()) || interposable.contains(name.as_str()) {
                names.named_fn_by_pc.insert(ent_pc, name.as_str());
            }
        }
        names.func_strs.reserve(build.func_ent_pcs.len());
        for (i, &ent_pc) in build.func_ent_pcs.iter().enumerate() {
            let name = build
                .func_names
                .get(i)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| format!("fn_{ent_pc}"));
            if let Some(&post_native) = build.func_prologue_native.get(&ent_pc) {
                names.prologue_end_entries.push((i, post_native));
            }
            let is_sys_trampoline = name.starts_with("__c5_sys_");
            names.func_strs.push(name);
            match func_linkage_by_pc.get(&ent_pc) {
                _ if is_sys_trampoline => names.local_func_idxs.push(i),
                Some(crate::badc_codegen::symbol::Linkage::Internal) => {
                    names.local_func_idxs.push(i)
                }
                _ => names.global_func_idxs.push(i),
            }
        }
    }

    /// Binding of a name that surfaces as a definition or an UNDEF.
    fn bind_for(&self, name: &str) -> u8 {
        if self.names.weak_names.contains(name) {
            STB_WEAK
        } else {
            STB_GLOBAL
        }
    }

    /// The `st_other` of `name`: its visibility and, where `.variant_pcs`
    /// marks it, `STO_AARCH64_VARIANT_PCS`.
    fn vis_for(&self, name: &str) -> u8 {
        let vis = self
            .names
            .visibility
            .get(name)
            .map_or(STV_DEFAULT, |v| v.stv());
        if self.names.variant_pcs.contains(name) {
            vis | STO_AARCH64_VARIANT_PCS
        } else {
            vis
        }
    }

    /// A hidden name is not preemptible, so the direct page-relative pair
    /// is correct and keeps the GOT empty.
    pub(super) fn ref_form(&self, r: &crate::badc_codegen::UserExternDataRef) -> ExternAddrForm {
        if r.import_slot {
            ExternAddrForm::ImportSlot
        } else {
            self.extern_addr_form(&r.symbol_name)
        }
    }

    /// Whether the site is the codegen's `lea reg, [rip+disp32]` of the
    /// unit's own object or literal under the x86-64 kernel code model,
    /// which takes the sign-extended 32-bit link-time address (`mov reg,
    /// imm32`) as an external name's does. An inline-asm operand records
    /// its RIP-relative field as `Disp32` and keeps it.
    pub(super) fn abs_lea(&self, at: usize, part: AddrPart) -> bool {
        self.kernel_abs
            && part == AddrPart::Whole
            && matches!(self.build.text.get(at..at + 3),
                Some(&[rex, 0x8d, modrm]) if rex & 0xf8 == 0x48 && modrm & 0xc7 == 0x05)
    }

    fn extern_addr_form(&self, name: &str) -> ExternAddrForm {
        if self
            .names
            .visibility
            .get(name)
            .is_some_and(|v| v.is_local_to_component())
        {
            return ExternAddrForm::Direct;
        }
        match self.machine {
            Machine::X86_64 if self.kernel_abs => ExternAddrForm::Abs32,
            Machine::X86_64 => ExternAddrForm::Got,
            // A definition here that no other component preempts has a link-time
            // address whichever definition the link keeps, weak or not.
            Machine::Aarch64
                if !self.program.interposable_refs
                    && (self.unit_defines(name)
                        || self.names.asm_defined_labels.contains(name)) =>
            {
                ExternAddrForm::Direct
            }
            Machine::Aarch64 if self.names.weak_names.contains(name) => ExternAddrForm::Got,
            // A position-independent ELF object reaches a name that may bind
            // elsewhere through its GOT slot, the form any AAELF64 link takes
            // in a shared object; badc's link relaxes it where it defines it.
            Machine::Aarch64
                if self.build.pic_link
                    && self.target.binary_format()
                        == crate::badc_codegen::target::BinaryFormat::Elf =>
            {
                ExternAddrForm::Got
            }
            Machine::Aarch64 => ExternAddrForm::Direct,
        }
    }

    /// The names this unit defines: functions, assembler labels, `.set`
    /// assignments that reach a definition, data objects by linkage, and
    /// the aliases whose chain ends undefined.
    pub(super) fn collect_defined_names(&mut self) {
        use crate::badc_codegen::symbol::Linkage;
        use crate::badc_codegen::symbol::SymbolClass;
        let (program, build) = (self.program, self.build);
        let asm_sections = self.asm_sections;
        let names = &mut self.names;
        names.defined_fn_names = build.func_names.iter().map(|s| s.as_str()).collect();
        names.asm_label_names = (asm_sections.iter())
            .flat_map(|s| s.labels.iter().map(|l| l.name.as_str()))
            .chain(build.asm_text_labels.iter().map(|l| l.name.as_str()))
            .collect();
        let value_of = |n: &str| {
            build
                .asm_sym_decls
                .iter()
                .find(|d| d.name == n)
                .and_then(|d| d.value.as_ref())
        };
        names.asm_set_defs = build
            .asm_sym_decls
            .iter()
            .filter_map(|d| {
                let mut v = d.value.as_ref()?;
                let mut off = 0i64;
                for _ in 0..build.asm_sym_decls.len() {
                    let AsmSymValue::Sym(t, k) = v else { break };
                    match value_of(t.as_str()) {
                        Some(next) => {
                            off += k;
                            v = next;
                        }
                        None => break,
                    }
                }
                match v {
                    AsmSymValue::Abs(n) => Some((d.name.as_str(), AsmSymValue::Abs(n + off))),
                    AsmSymValue::Sym(t, k) => (names.asm_label_names.contains(t.as_str())
                        || names.defined_fn_names.contains(t.as_str()))
                    .then(|| (d.name.as_str(), AsmSymValue::Sym(t.clone(), off + k))),
                }
            })
            .collect();
        names.asm_commons = (build.asm_sym_decls.iter())
            .filter(|d| {
                d.common.is_some()
                    && !names.asm_label_names.contains(d.name.as_str())
                    && !names.defined_fn_names.contains(d.name.as_str())
            })
            .collect();
        names.asm_defined_labels = names
            .asm_label_names
            .iter()
            .copied()
            .chain(names.asm_set_defs.iter().map(|&(n, _)| n))
            .chain(names.asm_commons.iter().map(|d| d.name.as_str()))
            .collect();
        names.defined_obj_by_name = program
            .symbols
            .iter()
            .filter(|s| {
                s.class == SymbolClass::Glo as i64
                    && s.defined_here
                    && !s.name.is_empty()
                    && matches!(s.linkage, Linkage::External | Linkage::Internal)
            })
            .map(|s| {
                let size = crate::badc_codegen::layout::data_object_byte_size(s);
                (s.link_name(), (s.val, size, s.is_thread_local))
            })
            .collect();
        names.undef_alias_end = program
            .function_aliases
            .iter()
            .filter_map(|a| {
                let (end, off) = alias_chain_end(&program.function_aliases, a);
                (!names.asm_defined_labels.contains(end)
                    && !names.defined_fn_names.contains(end)
                    && !names.defined_obj_by_name.contains_key(end)
                    && names.func_strs.iter().all(|n| n != end))
                .then_some((a.name.as_str(), (end, off)))
            })
            .collect();
        for site in &build.user_extern_call_sites {
            let s = site.symbol_name.as_str();
            if !names.defined_fn_names.contains(s)
                && !program.function_aliases.iter().any(|a| a.name == s)
                && !names.asm_defined_labels.contains(s)
                && !names.user_extern_names.contains(&s)
            {
                names.user_extern_names.push(s);
            }
        }
        names.extern_fn_by_pc = program
            .extern_function_imports
            .iter()
            .map(|(pc, name)| (*pc, name.as_str()))
            .collect();
        for r in build.code_relocs.iter().chain(&build.tls_code_relocs) {
            if let Some(&name) = names.extern_fn_by_pc.get(&(r.target_ent_pc as usize))
                && !program.function_aliases.iter().any(|a| a.name == name)
                && !names.asm_defined_labels.contains(name)
                && !names.user_extern_names.contains(&name)
            {
                names.user_extern_names.push(name);
            }
        }
        // Defined data objects by linkage (C99 6.2.2 + 6.9.2). A
        // thread-local's value is a TLS-block offset, not a `.data` offset,
        // so it keeps its own list.
        for sym in &program.symbols {
            if sym.class != SymbolClass::Glo as i64 || !sym.defined_here || sym.name.is_empty() {
                continue;
            }
            let size = crate::badc_codegen::layout::data_object_byte_size(sym);
            let rec = (sym.link_name(), sym.val, size);
            match (sym.linkage, sym.is_thread_local) {
                (Linkage::External, true) => names.defined_tls_globals.push(rec),
                (Linkage::External, false) => names.defined_data_globals.push(rec),
                (Linkage::Internal, true) => names.defined_tls_locals.push(rec),
                (Linkage::Internal, false) => names.defined_data_locals.push(rec),
                _ => {}
            }
        }
        // One name can reach the object twice: a block-scope static shares
        // its source name with a file-scope object, and an inline-asm label
        // may already carry it. The first record wins.
        let mut seen: BTreeSet<&str> = names
            .defined_data_globals
            .iter()
            .map(|(n, _, _)| *n)
            .chain(names.asm_defined_labels.iter().copied())
            .collect();
        names.defined_data_locals.retain(|(n, _, _)| seen.insert(n));
        let mut seen_tls: BTreeSet<&str> = names
            .defined_tls_globals
            .iter()
            .map(|(n, _, _)| *n)
            .collect();
        names
            .defined_tls_locals
            .retain(|(n, _, _)| seen_tls.insert(n));
    }

    /// The non-thread-local defined object's unified `.data` offset.
    pub(super) fn defined_data_by_name(&self, n: &str) -> Option<i64> {
        self.names
            .defined_obj_by_name
            .get(n)
            .filter(|&&(_, _, tls)| !tls)
            .map(|&(val, _, _)| val)
    }

    /// Whether an alias emits a symbol of its own; one whose chain ends
    /// undefined does not.
    pub(super) fn defines_alias(&self, n: &str) -> bool {
        self.program.function_aliases.iter().any(|a| a.name == n)
            && !self.names.undef_alias_end.contains_key(n)
    }

    pub(super) fn unit_defines(&self, n: &str) -> bool {
        self.names.defined_fn_names.contains(n) || self.defined_data_by_name(n).is_some()
    }

    /// Whether `n` reaches no definition of this unit and no UNDEF entry
    /// collected so far.
    fn is_unreached(&self, n: &str) -> bool {
        let names = &self.names;
        !names.defined_fn_names.contains(n)
            && !self.program.function_aliases.iter().any(|a| a.name == n)
            && self.defined_data_by_name(n).is_none()
            && !self.reaches_tls(n)
            && !names.asm_defined_labels.contains(n)
            && !names.user_extern_names.contains(&n)
            && !names.user_extern_data_names.contains(&n)
            && !names.asm_extern_names.contains(&n)
    }

    /// Whether `n` is a thread-local the unit defines or imports, which
    /// keeps an `STT_TLS` symbol of its own.
    fn reaches_tls(&self, n: &str) -> bool {
        let names = &self.names;
        self.elf_tls_interop
            && (names.extern_tls_names.contains(&n)
                || (names.defined_tls_globals.iter())
                    .chain(&names.defined_tls_locals)
                    .any(|&(d, _, _)| d == n))
    }

    /// Whether an asm relocation is a thread-local one, which types the
    /// symbol it names `STT_TLS`, an undefined one included, as GNU as does.
    fn asm_reloc_is_tls(&self, kind: crate::badc_codegen::asm::AsmRelocKind) -> bool {
        use crate::badc_codegen::asm::{AsmRelocKind as K, AsmRelocOp as O};
        use crate::badc_codegen::elf_reloc_types::{aarch64_is_tls, x86_64_is_tls};
        match kind {
            K::Op { op, .. } => {
                matches!(op, O::TpOff | O::GotTpOff | O::TlsGd | O::TlsLd | O::DtpOff)
            }
            K::Explicit(t) => match self.machine {
                Machine::Aarch64 => aarch64_is_tls(t),
                Machine::X86_64 => self.class == ElfClass::Elf64 && x86_64_is_tls(t),
            },
            _ => false,
        }
    }

    /// The symbol of a thread-local the unit defines or imports.
    pub(super) fn tls_symidx(&self, n: &str) -> Option<u64> {
        if let Some(&i) = self.syms.defined_tls_symidx.get(n) {
            return Some(i);
        }
        let pos = self.names.extern_tls_names.iter().position(|e| *e == n)?;
        Some(self.syms.extern_tls_sym_idx[pos] as u64)
    }

    /// Cross-TU data names (code references, absolute address fields and
    /// pointer-to-extern-data initializers resolve against the same UNDEF),
    /// the inline-asm operand and section-reloc names no other table
    /// covers, and the `.globl` names that surface nowhere else.
    pub(super) fn collect_undefined_names(&mut self) {
        use crate::badc_codegen::asm::AsmSectionTarget;
        let (program, build) = (self.program, self.build);
        if self.elf_tls_interop {
            for f in &build.elf_tpoff_fixups {
                let name = match &f.target {
                    super::super::ElfTpoffTarget::Extern(name)
                    | super::super::ElfTpoffTarget::InitialExec(name)
                    | super::super::ElfTpoffTarget::Descriptor(name) => name.as_str(),
                    super::super::ElfTpoffTarget::ModuleDescriptor(_) => TLS_MODULE_BASE,
                    super::super::ElfTpoffTarget::Local(_) => continue,
                };
                if !self.names.extern_tls_names.contains(&name)
                    && !(self.names.defined_tls_globals.iter()).any(|(n, _, _)| *n == name)
                {
                    self.names.extern_tls_names.push(name);
                }
            }
        }
        for r in &build.user_extern_data_refs {
            let s = r.symbol_name.as_str();
            if !self.names.asm_defined_labels.contains(s)
                && !program.function_aliases.iter().any(|a| a.name == s)
                && !self.unit_defines(s)
                && !self.names.user_extern_data_names.contains(&s)
            {
                self.names.user_extern_data_names.push(s);
            }
        }
        let abs_names = build.abs_addr_refs.iter().filter_map(|r| match &r.target {
            AbsAddrTarget::Extern(name) => Some(name.as_str()),
            _ => None,
        });
        for s in build
            .extern_data_relocs
            .iter()
            .chain(&build.tls_extern_data_relocs)
            .map(|r| r.symbol_name.as_str())
            .chain(abs_names)
        {
            if !self.names.asm_defined_labels.contains(s)
                && !self.defines_alias(s)
                && !self.unit_defines(s)
                && !self.names.user_extern_data_names.contains(&s)
            {
                self.names.user_extern_data_names.push(s);
            }
        }
        // A reference through a dropped alias resolves against its chain's
        // end; the ends of all dropped aliases follow, an unreferenced
        // `.set` target's undefined entry included.
        let section_syms = (self.asm_sections.iter())
            .flat_map(|s| &s.relocs)
            .map(|r| (&r.target, r.kind));
        let operand_syms = build.asm_sym_fixups.iter().map(|r| (&r.target, r.kind));
        let named: Vec<(&'a str, bool)> = section_syms
            .chain(operand_syms)
            .filter_map(|(t, kind)| match t {
                AsmSectionTarget::Symbol(name) => {
                    Some((name.as_str(), self.asm_reloc_is_tls(kind)))
                }
                _ => None,
            })
            .collect();
        // A name a thread-local relocation reaches first is a thread-local
        // import.
        for &(n, _) in named.iter().filter(|&&(_, tls)| tls) {
            if self.elf_tls_interop && self.is_unreached(n) {
                self.names.extern_tls_names.push(n);
            }
        }
        let referenced: Vec<&'a str> = (named.iter().map(|&(n, _)| n))
            .chain(self.names.undef_alias_end.values().map(|&(n, _)| n))
            .collect();
        for name in referenced {
            let n = self
                .names
                .undef_alias_end
                .get(name)
                .map_or(name, |&(n, _)| n);
            if self.is_unreached(n) {
                self.names.asm_extern_names.push(n);
            }
        }
        let marked = program.asm_visibility.iter().map(|(n, _)| n.as_str());
        for n in marked.chain(program.variant_pcs.iter().map(String::as_str)) {
            if self.is_unreached(n) {
                self.names.asm_extern_names.push(n);
            }
        }
        let asm_global_undef: Vec<&'a str> = program
            .asm_global_names
            .iter()
            .map(|s| s.as_str())
            .filter(|&n| self.is_unreached(n) && !program.asm_weak_names.iter().any(|w| w == n))
            .collect();
        self.names.asm_global_undef = asm_global_undef;
    }

    /// A unit-level symbol directive an asm template carried outside any
    /// section.
    fn sym_decl(&self, n: &str) -> Option<&'a AsmSymDecl> {
        let build = self.build;
        let index = self.decl_index.get_or_init(|| {
            let mut index = crate::hash::HashMap::with_capacity_and_hasher(
                build.asm_sym_decls.len(),
                Default::default(),
            );
            for d in &build.asm_sym_decls {
                index.entry(d.name.as_str()).or_insert(d);
            }
            index
        });
        index.get(n).copied()
    }

    /// The labels defined inside inline-asm named sections and in the main
    /// code stream, the assignments outside any section, and the `.globl`
    /// declarations naming nothing the unit defines.
    pub(super) fn collect_asm_symbols(&mut self) {
        use crate::badc_codegen::asm::{AsmSymBind, AsmSymType};
        let build = self.build;
        let this: &RelocWriter<'a> = self;
        let carve = &this.layout.carve;
        let weak_names = &this.names.weak_names;
        let asm_labels: Vec<AsmLabelSym<'a>> = this
            .layout
            .asm_placements
            .iter()
            .zip(self.asm_sections.iter())
            .flat_map(|(&(e, base), s)| {
                let shndx = carve.shndx[e];
                let sec_sym = carve.sym_idx[e];
                let merge = carve.table.entries[e].flags & SHF_MERGE != 0;
                let tls = carve.table.entries[e].flags & SHF_TLS != 0;
                s.labels.iter().map(move |l| {
                    let d = this.sym_decl(l.name.as_str());
                    let ty = match l.sym_type {
                        AsmSymType::NoType => d.map_or(AsmSymType::NoType, |d| d.sym_type),
                        t => t,
                    };
                    let unique = ty == AsmSymType::GnuUniqueObject;
                    AsmLabelSym {
                        name: l.name.as_str(),
                        shndx: if l.absolute.is_some() {
                            SymSection::Abs
                        } else {
                            SymSection::Sec(shndx)
                        },
                        sec_sym,
                        value: match l.absolute {
                            Some(v) => v as u64,
                            None => base + l.offset as u64,
                        },
                        global: unique
                            || match d.map(|d| d.bind) {
                                Some(AsmSymBind::Global) => true,
                                Some(AsmSymBind::Local) => false,
                                _ => l.global,
                            },
                        weak: l.weak || weak_names.contains(l.name.as_str()),
                        unique,
                        // Every symbol in a thread-local section is STT_TLS.
                        st_type: if tls { STT_TLS } else { st_type_of(ty) },
                        st_size: l.size.or(d.and_then(|d| d.size)).unwrap_or(0),
                        merge,
                    }
                })
            })
            .collect();
        let mut asm_text_label_syms: Vec<AsmTextLabelSym<'a>> = Vec::new();
        // A section label of the name stands, and so does the first text label.
        let mut named: crate::hash::HashSet<&str> = asm_labels.iter().map(|a| a.name).collect();
        for l in &build.asm_text_labels {
            let n = l.name.as_str();
            if !named.insert(n) {
                continue;
            }
            let d = this.sym_decl(n);
            asm_text_label_syms.push(AsmTextLabelSym {
                name: n,
                offset: l.text_offset,
                bind: match d.map(|d| d.bind) {
                    _ if d.is_some_and(|d| d.sym_type == AsmSymType::GnuUniqueObject) => {
                        STB_GNU_UNIQUE
                    }
                    Some(AsmSymBind::Global) => STB_GLOBAL,
                    Some(AsmSymBind::Weak) => STB_WEAK,
                    _ if weak_names.contains(n) => STB_WEAK,
                    _ => STB_LOCAL,
                },
                st_type: st_type_of(d.map_or(AsmSymType::NoType, |d| d.sym_type)),
                st_size: d.and_then(|d| d.size).unwrap_or(0),
            });
        }
        let asm_decl_set: Vec<(&'a str, AsmSymValue)> = this
            .names
            .asm_set_defs
            .iter()
            .filter(|(n, _)| !this.names.asm_label_names.contains(n))
            .cloned()
            .collect();
        let asm_decl_undef: Vec<&'a AsmSymDecl> = build
            .asm_sym_decls
            .iter()
            .filter(|d| {
                // A name only `.type` or `.size` gives is an undefined global.
                let attrs = d.sym_type != AsmSymType::NoType || d.size.is_some();
                (d.bind == AsmSymBind::Global || d.bind == AsmSymBind::Default && attrs)
                    && d.common.is_none()
                    && d.value.is_none()
                    && this.is_unreached(d.name.as_str())
                    && !this.names.asm_global_undef.contains(&d.name.as_str())
            })
            .collect();
        let names = &mut self.names;
        names.asm_labels = asm_labels;
        names.asm_text_label_syms = asm_text_label_syms;
        names.asm_decl_set = asm_decl_set;
        names.asm_decl_undef = asm_decl_undef;
    }

    /// The string table over every name, in symbol-class order.
    pub(super) fn build_strtab(&mut self) {
        let (program, build) = (self.program, self.build);
        let names = &mut self.names;
        let mut all: Vec<&str> = Vec::new();
        all.extend(names.file_names.iter().copied());
        names.at.funcs = all.len();
        all.extend(names.func_strs.iter().map(|s| s.as_str()));
        names.at.imports = all.len();
        all.extend(build.imports.imports.iter().map(|i| i.real_symbol.as_str()));
        names.at.user_extern = all.len();
        all.extend(names.user_extern_names.iter().copied());
        names.at.data_locals = all.len();
        all.extend(names.defined_data_locals.iter().map(|(n, _, _)| *n));
        names.at.data_globals = all.len();
        all.extend(names.defined_data_globals.iter().map(|(n, _, _)| *n));
        names.at.user_extern_data = all.len();
        all.extend(names.user_extern_data_names.iter().copied());
        names.at.asm_extern = all.len();
        all.extend(names.asm_extern_names.iter().copied());
        names.at.asm_global_undef = all.len();
        all.extend(names.asm_global_undef.iter().copied());
        names.at.tls_globals = all.len();
        all.extend(names.defined_tls_globals.iter().map(|(n, _, _)| *n));
        names.at.tls_locals = all.len();
        if self.elf_tls_interop {
            all.extend(names.defined_tls_locals.iter().map(|(n, _, _)| *n));
        }
        names.at.extern_tls = all.len();
        all.extend(names.extern_tls_names.iter().copied());
        names.at.aliases = all.len();
        all.extend(program.function_aliases.iter().map(|a| a.name.as_str()));
        names.at.asm_labels = all.len();
        all.extend(names.asm_labels.iter().map(|l| l.name));
        names.at.asm_text_labels = all.len();
        all.extend(names.asm_text_label_syms.iter().map(|s| s.name));
        names.at.asm_decl_set = all.len();
        all.extend(names.asm_decl_set.iter().map(|(n, _)| *n));
        names.at.asm_decl_undef = all.len();
        all.extend(names.asm_decl_undef.iter().map(|d| d.name.as_str()));
        names.at.asm_commons = all.len();
        all.extend(names.asm_commons.iter().map(|d| d.name.as_str()));
        names.at.map = all.len();
        if self.machine == Machine::Aarch64 {
            all.push(MapClass::Code.symbol_name());
            all.push(MapClass::Data.symbol_name());
        }
        let (strtab, name_offs) = build_string_table(&all);
        names.strtab = strtab;
        names.name_offs = name_offs;
        for i in 0..names.file_names.len() {
            self.syms.symbols[1 + i].st_name = names.name_offs[i];
        }
    }

    fn func_extent(&self, i: usize) -> Result<(usize, usize), C5Error> {
        let build = self.build;
        let ent_pc = build.func_ent_pcs[i];
        let lo = build
            .pc_to_native
            .get(ent_pc)
            .copied()
            .unwrap_or(usize::MAX);
        if lo == usize::MAX {
            return Err(Self::internal(format!(
                "elf_reloc: function ent_pc {ent_pc} has no native offset in pc_to_native",
            )));
        }
        Ok((lo, build.func_code_end(i)))
    }

    /// Where a `.text` offset ends up: the named section's index and
    /// rebased offset for a carved range, `.text` itself otherwise.
    fn text_place(&self, off: u64) -> (u32, u64) {
        let carve = &self.layout.carve;
        match carve.map_text(off) {
            Some((e, new_off)) => (carve.shndx[e], new_off),
            None => (SHIDX_TEXT, off),
        }
    }

    /// The relocation (symbol, addend) for a `.text` offset.
    pub(super) fn text_ref(&self, off: u64) -> (u64, i64) {
        let carve = &self.layout.carve;
        match carve.map_text(off) {
            Some((e, new_off)) => (carve.sym_idx[e], new_off as i64),
            None => (self.syms.text_sym_idx, off as i64),
        }
    }

    /// The unit's TLS block is `.tdata` bytes then `.tbss` zero fill.
    pub(super) fn tls_init_len(&self) -> i64 {
        self.program.tls_init_size.min(self.program.tls_data.len()) as i64
    }

    pub(super) fn tls_home(&self, off: i64) -> (u32, i64) {
        let init = self.tls_init_len();
        if off >= init {
            (SHIDX_TBSS, off - init)
        } else {
            (SHIDX_TDATA, off)
        }
    }

    /// Section index and section-relative value of a unified data offset.
    fn data_place(&self, val: i64) -> (u32, u64) {
        match self.layout.plan.map(val.max(0) as u64) {
            DataHome::Data(o) => (SHIDX_DATA, o),
            DataHome::Bss(o) => (SHIDX_BSS, o),
            DataHome::Named(e, o) => (self.layout.carve.shndx[e], o),
        }
    }

    /// Where a name this unit defines lands: section index, value, symbol
    /// type and size.
    fn defined_place(&self, t: &str) -> Result<Option<(SymSection, u64, u8, u64)>, C5Error> {
        let names = &self.names;
        if let Some(l) = names.asm_labels.iter().find(|l| l.name == t) {
            return Ok(Some((l.shndx, l.value, l.st_type, l.st_size)));
        }
        if let Some(s) = names.asm_text_label_syms.iter().find(|s| s.name == t) {
            let (shndx, value) = self.text_place(s.offset as u64);
            return Ok(Some((SymSection::Sec(shndx), value, s.st_type, s.st_size)));
        }
        if let Some(i) = names.func_strs.iter().position(|n| n == t) {
            let (lo, hi) = self.func_extent(i)?;
            let (shndx, value) = self.text_place(lo as u64);
            let size = hi.saturating_sub(lo) as u64;
            return Ok(Some((SymSection::Sec(shndx), value, STT_FUNC, size)));
        }
        let Some(&(val, size, tls)) = names.defined_obj_by_name.get(t) else {
            return Ok(None);
        };
        if tls {
            let (shndx, value) = self.tls_home(val);
            return Ok(Some((SymSection::Sec(shndx), value as u64, STT_TLS, size)));
        }
        let (shndx, value) = self.data_place(val);
        Ok(Some((SymSection::Sec(shndx), value, STT_OBJECT, size)))
    }

    /// Where an assignment's value lands: a constant is SHN_ABS, an
    /// assignment to another name takes that name's placement, which the
    /// chain resolution narrowed to a definition of this unit.
    fn set_place(&self, v: &AsmSymValue) -> Result<(SymSection, u64, u8, u64), C5Error> {
        let (t, off) = match v {
            AsmSymValue::Abs(n) => return Ok((SymSection::Abs, *n as u64, STT_NOTYPE, 0)),
            AsmSymValue::Sym(t, k) => (t.as_str(), *k),
        };
        let (shndx, value, st_type, st_size) = self.defined_place(t)?.ok_or_else(|| {
            Self::internal(format!("elf_reloc: `.set` target `{t}` has no definition"))
        })?;
        Ok((shndx, value.wrapping_add_signed(off), st_type, st_size))
    }

    /// Binding of an assigned name: local unless a directive of the unit
    /// declared it global or weak, through either channel a directive
    /// arrives by.
    fn set_bind(&self, n: &str) -> u8 {
        use crate::badc_codegen::asm::AsmSymBind;
        let declared = self.program.asm_global_names.iter().any(|g| g == n)
            || self.names.weak_names.contains(n)
            || matches!(
                self.sym_decl(n).map(|d| d.bind),
                Some(AsmSymBind::Global | AsmSymBind::Weak)
            );
        if declared {
            self.bind_for(n)
        } else {
            STB_LOCAL
        }
    }

    /// A `.set` assignment follows the unit's directives, a declarator's
    /// own linkage its attributes.
    fn alias_bind(&self, a: &crate::badc_codegen::program::FunctionAlias) -> u8 {
        use crate::badc_codegen::program::AliasBind;
        match a.bind {
            AliasBind::Weak => STB_WEAK,
            AliasBind::Local => STB_LOCAL,
            AliasBind::Global => self.bind_for(&a.name),
            AliasBind::Assigned => self.set_bind(&a.name),
        }
    }

    /// Whether a local label is an assembler temporary, whose references
    /// reduce to its section plus an addend whatever `.type` and `.size`
    /// say.
    fn asm_local_temp(&self, l: &AsmLabelSym) -> bool {
        !l.global
            && !l.weak
            && crate::badc_codegen::asm::is_local_label(l.name)
            && !l.merge
            && !self.names.got_ref_names.contains(l.name)
    }

    /// A name an inline-asm statement defined: the folded (section symbol,
    /// offset) for a local label, else its own symbol with a zero base.
    pub(super) fn asm_label_ref(&self, name: &str) -> Option<(u64, i64)> {
        if let Some(&(sym, base)) = self.syms.asm_label_secref.get(name) {
            return Some((sym, base));
        }
        self.syms.asm_label_symidx.get(name).map(|&i| (i as u64, 0))
    }

    pub(super) fn home_sym(&self, h: DataHome) -> (u64, i64) {
        match h {
            DataHome::Data(o) => (self.syms.data_sym_idx, o as i64),
            DataHome::Bss(o) => (self.syms.bss_sym_idx, o as i64),
            DataHome::Named(e, o) => {
                let carve = &self.layout.carve;
                // The section of a link-once datum can be discarded. Its
                // group signature names the object in the kept copy.
                let sym = carve.table.entries[e]
                    .group
                    .as_ref()
                    .and_then(|g| self.syms.defined_data_symidx.get(g.name.as_str()))
                    .copied()
                    .unwrap_or(carve.sym_idx[e]);
                (sym, o as i64)
            }
        }
    }

    pub(super) fn data_section_ref(&self, off: i64) -> (u64, i64) {
        self.home_sym(self.layout.plan.map(off.max(0) as u64))
    }

    /// A named data reference whose name this unit defines: a function, an
    /// external-linkage object (its own symbol, so its binding reaches the
    /// linker) or an internal-linkage object (section + offset).
    pub(super) fn defined_data_ref(&self, name: &str, got: bool) -> Option<(u64, i64)> {
        if let Some(&idx) = self.syms.func_symidx_by_name.get(name) {
            return Some((idx as u64, 0));
        }
        if let Some(&idx) = self.syms.defined_data_symidx.get(name) {
            return Some((idx, 0));
        }
        if got {
            return self
                .syms
                .defined_data_local_symidx
                .get(name)
                .map(|&i| (i, 0));
        }
        self.defined_data_by_name(name)
            .map(|v| self.data_section_ref(v))
    }

    /// `STB_LOCAL` function symbols, and the post-prologue anchors of every
    /// function that stays in `.text` (the merge pass keys them on merged
    /// `.text` addresses).
    pub(super) fn emit_local_function_symbols(&mut self) -> Result<(), C5Error> {
        for k in 0..self.names.local_func_idxs.len() {
            let i = self.names.local_func_idxs[k];
            let (lo, hi) = self.func_extent(i)?;
            let (shndx, value) = self.text_place(lo as u64);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.funcs + i],
                st_info: pack_sym_info(STB_LOCAL, STT_FUNC),
                st_shndx: SymSection::Sec(shndx),
                st_value: value,
                st_size: hi.saturating_sub(lo) as u64,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms
                .func_symidx_by_name
                .insert(self.names.func_strs[i].clone(), idx as u32);
        }
        for k in 0..self.names.prologue_end_entries.len() {
            let (i, post_native) = self.names.prologue_end_entries[k];
            let (lo, _) = self.func_extent(i)?;
            (self.syms.prologue_end_pairs).push((lo as u64, post_native as u64));
        }
        let build = self.build;
        for e in &build.early_returns {
            let at = |d: u32| u64::from(e.begin + d);
            (self.syms.early_returns).push((at(0), at(e.frame), at(e.exit)));
        }
        // The link reads the steps for a PE image's unwind table and for
        // `.debug_frame`.
        use crate::badc_codegen::UnwindSteps;
        let pe = self.target.binary_format() == crate::badc_codegen::target::BinaryFormat::Pe;
        let x64 = (build.fn_unwind.iter().filter(|_| pe || build.debug_info)).map(|u| {
            let steps = UnwindSteps::X64 {
                leaf: u.leaf,
                steps: u.steps.clone(),
                saves: u.saves.clone(),
                exits: u.exits.clone(),
            };
            (u.begin, steps)
        });
        let a64 = (build.a64_unwind.iter()).map(|u| {
            let steps = UnwindSteps::A64 {
                steps: u.steps.clone(),
                exits: u.exits.clone(),
                saves: u.saves.clone(),
            };
            (u.begin, steps)
        });
        (self.syms.unwind).extend(x64.chain(a64).map(|(b, steps)| (u64::from(b), steps)));
        for r in &build.seh_rows {
            let [target, handler] = [r.target, r.handler].map(|p| p.map_or(SEH_NONE, u64::from));
            let [func, begin, end] = [r.func, r.begin, r.end].map(u64::from);
            self.syms.seh_rows.push([func, begin, end, target, handler]);
        }
        Ok(())
    }

    /// Local inline-asm section labels (`--keep-locals` holds the
    /// temporaries; the stand-ins for numeric labels stay out), main-stream
    /// labels a directive left local, and assignments no directive bound
    /// global or weak.
    pub(super) fn emit_local_asm_symbols(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        // The names a GOT access of the C code reaches, and those an asm
        // relocation operator names, which keep their own symbols.
        let operator = |kind: &crate::badc_codegen::asm::AsmRelocKind| kind.names_own_symbol();
        let named = |t: &'a crate::badc_codegen::asm::AsmSectionTarget| match t {
            crate::badc_codegen::asm::AsmSectionTarget::Symbol(n) => Some(n.as_str()),
            _ => None,
        };
        let section_ops = (self.asm_sections.iter().flat_map(|s| &s.relocs))
            .filter(|r| operator(&r.kind))
            .filter_map(|r| named(&r.target));
        let operand_ops = (build.asm_sym_fixups.iter())
            .filter(|r| operator(&r.kind))
            .filter_map(|r| named(&r.target));
        let got_ref_names: BTreeSet<&'a str> = build
            .user_extern_data_refs
            .iter()
            .map(|r| r.symbol_name.as_str())
            .filter(|n| self.extern_addr_form(n) == ExternAddrForm::Got)
            .chain(section_ops)
            .chain(operand_ops)
            .collect();
        self.names.got_ref_names = got_ref_names;
        for j in 0..self.names.asm_labels.len() {
            let l = &self.names.asm_labels[j];
            if l.global || l.weak {
                continue;
            }
            let keep = build.keep_local_labels
                && !crate::badc_codegen::asm::is_generated_local_label(l.name);
            if self.asm_local_temp(l) && !keep {
                continue;
            }
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_labels + j],
                st_info: pack_sym_info(STB_LOCAL, l.st_type),
                st_other: self.vis_for(l.name),
                st_shndx: l.shndx,
                st_value: l.value,
                st_size: l.st_size,
            };
            let name = l.name;
            let idx = self.syms.push(sym);
            self.syms.asm_label_symidx.insert(name, idx as u32);
        }
        for j in 0..self.names.asm_text_label_syms.len() {
            let l = &self.names.asm_text_label_syms[j];
            if l.bind != STB_LOCAL {
                continue;
            }
            let (shndx, value) = self.text_place(l.offset as u64);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_text_labels + j],
                st_info: pack_sym_info(STB_LOCAL, l.st_type),
                st_shndx: SymSection::Sec(shndx),
                st_value: value,
                st_size: l.st_size,
                ..Default::default()
            };
            let name = l.name;
            let idx = self.syms.push(sym);
            self.syms.asm_label_symidx.insert(name, idx as u32);
        }
        for i in 0..self.names.asm_decl_set.len() {
            let (n, v) = &self.names.asm_decl_set[i];
            if self.set_bind(n) != STB_LOCAL {
                continue;
            }
            let (shndx, value, st_type, st_size) = self.set_place(v)?;
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_decl_set + i],
                st_info: pack_sym_info(STB_LOCAL, st_type),
                st_other: self.vis_for(n),
                st_shndx: shndx,
                st_value: value,
                st_size,
            };
            let name = *n;
            let idx = self.syms.push(sym);
            self.syms.asm_label_symidx.insert(name, idx as u32);
        }
        Ok(())
    }

    /// `alias("target")` symbols: an additional name at the target's
    /// extent, following a chain of aliases to its defined end.
    pub(super) fn resolve_alias_symbols(&mut self) -> Result<(), C5Error> {
        use crate::badc_codegen::asm::AsmSymType;
        let program = self.program;
        let mut alias_syms: Vec<Option<(u8, Sym)>> =
            Vec::with_capacity(program.function_aliases.len());
        for (i, a) in program.function_aliases.iter().enumerate() {
            if self.names.undef_alias_end.contains_key(a.name.as_str())
                || self.names.asm_label_names.contains(a.name.as_str())
            {
                alias_syms.push(None);
                continue;
            }
            let (target, off) = alias_chain_end(&program.function_aliases, a);
            let bind = self.alias_bind(a);
            let Some((shndx, value, st_type, st_size)) = self.defined_place(target)? else {
                return Err(Self::internal(format!(
                    "alias `{}`: target `{target}` has no definition",
                    a.name
                )));
            };
            // A `.type` / `.size` naming the alias states its own attributes;
            // without one it takes the target's.
            let d = self.sym_decl(a.name.as_str());
            let st_size = d.and_then(|d| d.size).unwrap_or(st_size);
            let st_type = match d.map_or(AsmSymType::NoType, |d| d.sym_type) {
                AsmSymType::NoType => st_type,
                t => st_type_of(t),
            };
            alias_syms.push(Some((
                bind,
                Sym {
                    st_name: self.names.name_offs[self.names.at.aliases + i],
                    st_info: pack_sym_info(bind, st_type),
                    st_other: self.vis_for(&a.name),
                    st_shndx: shndx,
                    st_value: value.wrapping_add_signed(off),
                    st_size,
                },
            )));
        }
        self.syms.alias_syms = alias_syms;
        Ok(())
    }

    /// The resolved aliases of one binding class.
    pub(super) fn emit_alias_symbols(&mut self, local: bool) {
        for i in 0..self.syms.alias_syms.len() {
            let Some((bind, sym)) = self.syms.alias_syms[i] else {
                continue;
            };
            if (bind == STB_LOCAL) != local {
                continue;
            }
            let idx = self.syms.push(sym);
            self.syms
                .func_symidx_by_name
                .insert(self.program.function_aliases[i].name.clone(), idx as u32);
        }
    }

    /// Internal-linkage data objects as `STB_LOCAL` + `STT_OBJECT` through
    /// the same layout plan the external ones use, and `_Thread_local`
    /// locals as `STT_TLS` against `.tdata` / `.tbss` with a
    /// section-relative value.
    pub(super) fn emit_local_data_symbols(&mut self) {
        for i in 0..self.names.defined_data_locals.len() {
            let (name, val, size) = self.names.defined_data_locals[i];
            let (shndx, value) = self.data_place(val);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.data_locals + i],
                st_info: pack_sym_info(STB_LOCAL, STT_OBJECT),
                st_other: STV_DEFAULT,
                st_shndx: SymSection::Sec(shndx),
                st_value: value,
                st_size: size,
            };
            let idx = self.syms.push(sym);
            self.syms.defined_data_local_symidx.insert(name, idx);
        }
        if !self.elf_tls_interop {
            return;
        }
        for i in 0..self.names.defined_tls_locals.len() {
            let (name, off, size) = self.names.defined_tls_locals[i];
            let (shndx, value) = self.tls_home(off);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.tls_locals + i],
                st_info: pack_sym_info(STB_LOCAL, STT_TLS),
                st_shndx: SymSection::Sec(shndx),
                st_value: value as u64,
                st_size: size,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms.defined_tls_symidx.insert(name, idx);
        }
    }

    /// AArch64 mapping symbols.
    pub(super) fn emit_mapping_symbols(&mut self) {
        if self.machine != Machine::Aarch64 {
            return;
        }
        let build = self.build;
        let layout = &self.layout;
        let carve = &layout.carve;
        let mut marks: Vec<(u32, MapMark)> = Vec::new();
        let mut sec_shape: BTreeMap<u32, (u64, bool)> = BTreeMap::new();
        sec_shape.insert(SHIDX_TEXT, (carve.text_keep_len as u64, true));
        sec_shape.insert(SHIDX_DATA, (layout.plan.data_len, false));
        sec_shape.insert(SHIDX_BSS, (layout.plan.bss_len, false));
        for (k, e) in carve.table.entries.iter().enumerate() {
            sec_shape.insert(
                carve.shndx[k],
                (
                    layout.sizes.get(k).copied().unwrap_or(0),
                    e.flags & SHF_EXECINSTR != 0,
                ),
            );
        }
        for m in map_syms::code_stream_marks(build.text.len(), &build.text_data_ranges) {
            let (mut lo, hi) = (u64::from(m.at), u64::from(m.at + m.len));
            while lo < hi {
                let end = carve
                    .text_ranges
                    .iter()
                    .find_map(|r| match () {
                        _ if lo < r.old_lo => Some(r.old_lo),
                        _ if lo < r.old_hi => Some(r.old_hi),
                        _ => None,
                    })
                    .map_or(hi, |b| b.min(hi));
                let (shndx, value) = self.text_place(lo);
                marks.push((
                    shndx,
                    MapMark {
                        at: value as u32,
                        len: (end - lo) as u32,
                        class: m.class,
                        opens: false,
                    },
                ));
                lo = end;
            }
        }
        let mut data_start = |shndx: u32, at: u64, len: u64| {
            if len > 0 {
                marks.push((
                    shndx,
                    MapMark {
                        at: at as u32,
                        len: 0,
                        class: MapClass::Data,
                        opens: true,
                    },
                ));
            }
        };
        data_start(SHIDX_DATA, 0, layout.plan.data_len);
        data_start(SHIDX_BSS, 0, layout.plan.bss_len);
        for k in 0..carve.table.entries.len() {
            let text_end = carve
                .text_ranges
                .iter()
                .filter(|r| r.entry == k)
                .map(|r| r.new_base + (r.old_hi - r.old_lo))
                .max()
                .unwrap_or(0);
            let attr = layout.attr_sizes.get(k).copied().unwrap_or(0);
            data_start(carve.shndx[k], text_end, attr.saturating_sub(text_end));
        }
        if let Some((e, base)) = layout.jt_placement {
            data_start(carve.shndx[e], base, build.rodata.tables_len());
        }
        for (k, placed) in layout.literal_placements.iter().enumerate() {
            if let Some((e, base)) = *placed {
                data_start(carve.shndx[e], base, build.rodata.literals.spans[k].1);
            }
        }
        for (&(e, base), s) in layout.asm_placements.iter().zip(self.asm_sections.iter()) {
            marks.extend(s.map.shifted(base as u32).map(|m| (carve.shndx[e], m)));
        }
        marks.sort_by_key(|&(shndx, _)| shndx);
        let mut i = 0;
        while i < marks.len() {
            let shndx = marks[i].0;
            let j = i + marks[i..].partition_point(|&(s, _)| s == shndx);
            let mut group: Vec<MapMark> = marks[i..j].iter().map(|&(_, m)| m).collect();
            let (len, exec) = sec_shape.get(&shndx).copied().unwrap_or((0, false));
            for (at, class) in map_syms::fold(&mut group, len as usize, exec) {
                self.syms.push(Sym {
                    st_name: self.names.name_offs
                        [self.names.at.map + usize::from(class == MapClass::Data)],
                    st_info: pack_sym_info(STB_LOCAL, STT_NOTYPE),
                    st_shndx: SymSection::Sec(shndx),
                    st_value: u64::from(at),
                    ..Default::default()
                });
            }
            i = j;
        }
    }

    /// Global (`.globl`) and weak (`.weak`) inline-asm section labels,
    /// main-stream labels a directive rebound, and assignments a directive
    /// of the unit bound.
    pub(super) fn emit_global_asm_symbols(&mut self) -> Result<(), C5Error> {
        for j in 0..self.names.asm_labels.len() {
            let l = &self.names.asm_labels[j];
            if !(l.global || l.weak) {
                continue;
            }
            let bind = match (l.unique, l.weak) {
                (true, _) => STB_GNU_UNIQUE,
                (_, true) => STB_WEAK,
                _ => STB_GLOBAL,
            };
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_labels + j],
                st_info: pack_sym_info(bind, l.st_type),
                st_other: self.vis_for(l.name),
                st_shndx: l.shndx,
                st_value: l.value,
                st_size: l.st_size,
            };
            let name = l.name;
            let idx = self.syms.push(sym);
            self.syms.asm_label_symidx.insert(name, idx as u32);
        }
        for j in 0..self.names.asm_text_label_syms.len() {
            let l = &self.names.asm_text_label_syms[j];
            if l.bind == STB_LOCAL {
                continue;
            }
            let (shndx, value) = self.text_place(l.offset as u64);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_text_labels + j],
                st_info: pack_sym_info(l.bind, l.st_type),
                st_shndx: SymSection::Sec(shndx),
                st_value: value,
                st_size: l.st_size,
                ..Default::default()
            };
            let name = l.name;
            let idx = self.syms.push(sym);
            self.syms.asm_label_symidx.insert(name, idx as u32);
        }
        for i in 0..self.names.asm_decl_set.len() {
            let (n, v) = &self.names.asm_decl_set[i];
            let bind = self.set_bind(n);
            if bind == STB_LOCAL {
                continue;
            }
            let (shndx, value, st_type, st_size) = self.set_place(v)?;
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_decl_set + i],
                st_info: pack_sym_info(bind, st_type),
                st_other: self.vis_for(n),
                st_shndx: shndx,
                st_value: value,
                st_size,
            };
            let name = *n;
            let idx = self.syms.push(sym);
            self.syms.asm_label_symidx.insert(name, idx as u32);
        }
        Ok(())
    }

    /// `STB_GLOBAL` (or, for `__attribute__((weak))` definitions,
    /// `STB_WEAK`) function symbols.
    pub(super) fn emit_global_function_symbols(&mut self) -> Result<(), C5Error> {
        for k in 0..self.names.global_func_idxs.len() {
            let i = self.names.global_func_idxs[k];
            let (lo, hi) = self.func_extent(i)?;
            let (shndx, value) = self.text_place(lo as u64);
            let name = &self.names.func_strs[i];
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.funcs + i],
                st_info: pack_sym_info(self.bind_for(name), STT_FUNC),
                st_other: self.vis_for(name),
                st_shndx: SymSection::Sec(shndx),
                st_value: value,
                st_size: hi.saturating_sub(lo) as u64,
            };
            let idx = self.syms.push(sym);
            self.syms
                .func_symidx_by_name
                .insert(self.names.func_strs[i].clone(), idx as u32);
        }
        Ok(())
    }

    /// Import symbols: undefined and untyped; global unless the declaration
    /// is weak.
    pub(super) fn emit_import_symbols(&mut self) {
        let build = self.build;
        for i in 0..build.imports.imports.len() {
            let name = build.imports.imports[i].real_symbol.as_str();
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.imports + i],
                st_info: pack_sym_info(self.bind_for(name), STT_NOTYPE),
                st_shndx: SymSection::Undef,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms.import_sym_indices.push(idx as usize);
        }
        for i in 0..self.names.user_extern_names.len() {
            let name = self.names.user_extern_names[i];
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.user_extern + i],
                st_info: pack_sym_info(self.bind_for(name), STT_NOTYPE),
                st_other: self.vis_for(name),
                st_shndx: SymSection::Undef,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms.user_extern_sym_idx.push(idx as usize);
        }
    }

    /// A reference to an assembler-local label resolves to the label's
    /// section plus its offset, not to the label symbol: readers of an
    /// object's metadata sections require the section+addend form.
    pub(super) fn build_asm_label_refs(&mut self) {
        let mut secref: BTreeMap<&'a str, (u64, i64)> = BTreeMap::new();
        for l in &self.names.asm_labels {
            if l.global || l.weak || l.shndx == SymSection::Abs || l.merge {
                continue;
            }
            if l.st_type != STT_NOTYPE && !self.asm_local_temp(l) {
                continue;
            }
            secref.insert(l.name, (l.sec_sym, l.value as i64));
        }
        for l in &self.names.asm_text_label_syms {
            if l.bind != STB_LOCAL || l.st_type != STT_NOTYPE {
                continue;
            }
            secref.insert(l.name, self.text_ref(l.offset as u64));
        }
        self.syms.asm_label_secref = secref;
    }

    /// Defined data globals as `STB_GLOBAL` + `STT_OBJECT` in `.data`, in
    /// `.bss` for a wholly-zero object, or in the named section the plan
    /// moved them to (C99 6.2.2: external-linkage objects surface by name).
    pub(super) fn emit_data_symbols(&mut self) {
        for i in 0..self.names.defined_data_globals.len() {
            let (name, val, size) = self.names.defined_data_globals[i];
            let (shndx, value) = self.data_place(val);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.data_globals + i],
                st_info: pack_sym_info(self.bind_for(name), STT_OBJECT),
                st_other: self.vis_for(name),
                st_shndx: SymSection::Sec(shndx),
                st_value: value,
                st_size: size,
            };
            let idx = self.syms.push(sym);
            self.syms.defined_data_symidx.insert(name, idx);
        }
        for i in 0..self.names.user_extern_data_names.len() {
            let name = self.names.user_extern_data_names[i];
            // A callee whose address is taken too has one undefined entry.
            if let Some(k) = self.names.user_extern_names.iter().position(|&n| n == name) {
                let idx = self.syms.user_extern_sym_idx[k];
                self.syms.user_extern_data_sym_idx.push(idx);
                continue;
            }
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.user_extern_data + i],
                st_info: pack_sym_info(self.bind_for(name), STT_NOTYPE),
                st_other: self.vis_for(name),
                st_shndx: SymSection::Undef,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms.user_extern_data_sym_idx.push(idx as usize);
        }
    }

    /// Undefined symbols for inline-asm reloc targets no other table
    /// covers, for `.globl` names that surface nowhere else, for the
    /// unit-level `.globl` declarations naming nothing the unit defines,
    /// then the defined `_Thread_local` globals and the cross-unit `extern
    /// _Thread_local` imports as `STT_TLS`.
    pub(super) fn emit_undefined_symbols(&mut self) {
        for i in 0..self.names.asm_extern_names.len() {
            let name = self.names.asm_extern_names[i];
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_extern + i],
                st_info: pack_sym_info(self.bind_for(name), STT_NOTYPE),
                st_other: self.vis_for(name),
                st_shndx: SymSection::Undef,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms.asm_extern_sym_idx.push(idx as usize);
        }
        for i in 0..self.names.asm_global_undef.len() {
            let name = self.names.asm_global_undef[i];
            let d = self.sym_decl(name);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_global_undef + i],
                st_info: pack_sym_info(
                    STB_GLOBAL,
                    st_type_of(d.map_or_else(Default::default, |d| d.sym_type)),
                ),
                st_other: self.vis_for(name),
                st_shndx: SymSection::Undef,
                st_size: d.and_then(|d| d.size).unwrap_or(0),
                ..Default::default()
            };
            self.syms.push(sym);
        }
        for i in 0..self.names.asm_decl_undef.len() {
            let d = self.names.asm_decl_undef[i];
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_decl_undef + i],
                st_info: pack_sym_info(self.bind_for(&d.name), st_type_of(d.sym_type)),
                st_shndx: SymSection::Undef,
                st_size: d.size.unwrap_or(0),
                ..Default::default()
            };
            self.syms.push(sym);
        }
        for i in 0..self.names.asm_commons.len() {
            let d = self.names.asm_commons[i];
            let (size, align) = d.common.unwrap_or_default();
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.asm_commons + i],
                st_info: pack_sym_info(STB_GLOBAL, STT_OBJECT),
                st_other: self.vis_for(&d.name),
                st_shndx: SymSection::Common,
                st_value: align,
                st_size: size,
            };
            let idx = self.syms.push(sym);
            self.syms
                .asm_label_symidx
                .insert(d.name.as_str(), idx as u32);
        }
        for i in 0..self.names.defined_tls_globals.len() {
            let (name, off, size) = self.names.defined_tls_globals[i];
            let (shndx, value) = self.tls_home(off);
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.tls_globals + i],
                st_info: pack_sym_info(self.bind_for(name), STT_TLS),
                st_shndx: SymSection::Sec(shndx),
                st_value: value as u64,
                st_size: size,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms.defined_tls_symidx.insert(name, idx);
        }
        for i in 0..self.names.extern_tls_names.len() {
            let sym = Sym {
                st_name: self.names.name_offs[self.names.at.extern_tls + i],
                st_info: pack_sym_info(STB_GLOBAL, STT_TLS),
                st_shndx: SymSection::Undef,
                ..Default::default()
            };
            let idx = self.syms.push(sym);
            self.syms.extern_tls_sym_idx.push(idx as usize);
        }
    }

    /// The code generator's tables name x86-64 / aarch64 instructions, and
    /// the driver admits only assembled units to ELFCLASS32; an entry there
    /// means an i386 code generator arrived without the numbering
    /// (`R_X86_64_64` and `R_386_32` share the number 1).
    pub(super) fn drop_unreferenced_section_symbols(&mut self) -> Result<(), C5Error> {
        let relocs = &mut self.relocs;
        if self.class.is32()
            && !(relocs.text.is_empty()
                && relocs.data.is_empty()
                && relocs.tail_sections.is_empty())
        {
            return Err(C5Error::hard(
                Code::OBJECT_FORMAT,
                "badc generates no 32-bit machine code; an ELFCLASS32 object carries \
                 assembled sections and debug info only",
            ));
        }
        if !matches!(self.abi, RelocAbi::X86_64 | RelocAbi::I386) {
            return Ok(());
        }
        let syms = &mut self.syms;
        let carve = &mut self.layout.carve;
        let mut used = alloc::vec![false; syms.symbols.len()];
        let mark = |used: &mut Vec<bool>, table: &[u8]| {
            for rec in table.as_chunks::<ELF64_RELA_SIZE>().0.iter() {
                let info = u64::from_le_bytes(rec[8..16].try_into().unwrap());
                if let Some(u) = used.get_mut((info >> 32) as usize) {
                    *u = true;
                }
            }
        };
        for table in [
            &relocs.text,
            &relocs.data,
            &relocs.debug_info,
            &relocs.debug_line,
            &relocs.tdata,
        ] {
            mark(&mut used, table);
        }
        for s in &relocs.tail_sections {
            mark(&mut used, &s.rela);
        }
        for e in &carve.table.entries {
            for r in &e.relas {
                if let Some(u) = used.get_mut(r.sym as usize) {
                    *u = true;
                }
            }
        }
        let mut remap: Vec<u64> = Vec::with_capacity(syms.symbols.len());
        let mut kept: Vec<Sym> = Vec::with_capacity(syms.symbols.len());
        for (i, s) in syms.symbols.iter().enumerate() {
            remap.push(kept.len() as u64);
            if s.st_info & 0xf != STT_SECTION || used[i] {
                kept.push(*s);
            }
        }
        if kept.len() == syms.symbols.len() {
            return Ok(());
        }
        syms.first_global -= (syms.symbols.len() - kept.len()) as u32;
        syms.symbols = kept;
        Self::renumber_relocation_symbols(relocs, carve, &remap);
        Ok(())
    }

    /// Point every relocation at the symbol `remap` moves its own to.
    fn renumber_relocation_symbols(relocs: &mut RelocTables, carve: &mut CarvePlan, remap: &[u64]) {
        let rewrite = |table: &mut [u8]| {
            for rec in table.as_chunks_mut::<ELF64_RELA_SIZE>().0.iter_mut() {
                let info = u64::from_le_bytes(rec[8..16].try_into().unwrap());
                let ns = remap[(info >> 32) as usize];
                rec[8..16].copy_from_slice(&((ns << 32) | (info & 0xffff_ffff)).to_le_bytes());
            }
        };
        for table in [
            &mut relocs.text,
            &mut relocs.data,
            &mut relocs.debug_info,
            &mut relocs.debug_line,
            &mut relocs.tdata,
        ] {
            rewrite(table);
        }
        for s in &mut relocs.tail_sections {
            rewrite(&mut s.rela);
        }
        for e in &mut carve.table.entries {
            for r in &mut e.relas {
                r.sym = remap[r.sym as usize];
            }
        }
    }

    /// Each group's signature: the unit's symbol of the group's name, or,
    /// when the unit has none, a local one at the start of the group
    /// section.
    pub(super) fn bind_group_signatures(&mut self) {
        if self.layout.groups.is_empty() {
            return;
        }
        let (syms, names) = (&mut self.syms, &mut self.names);
        let name_at = |off: u32| -> &[u8] {
            let tail = names.strtab.get(off as usize..).unwrap_or_default();
            &tail[..tail.iter().position(|&b| b == 0).unwrap_or(tail.len())]
        };
        let mut sym_of: BTreeMap<&[u8], u32> = BTreeMap::new();
        for (i, s) in syms.symbols.iter().enumerate() {
            if s.st_name != 0 && !matches!(s.st_info & 0xf, STT_SECTION | STT_FILE) {
                sym_of.entry(name_at(s.st_name)).or_insert(i as u32);
            }
        }
        let found: Vec<Option<u32>> = (self.layout.groups.iter())
            .map(|g| sym_of.get(g.name.as_bytes()).copied())
            .collect();
        let added = found.iter().filter(|f| f.is_none()).count() as u32;
        let first_global = syms.first_global;
        let mut locals: Vec<Sym> = Vec::new();
        for (gi, (g, f)) in self.layout.groups.iter_mut().zip(found).enumerate() {
            g.sym = match f {
                Some(i) if i >= first_global => i + added,
                Some(i) => i,
                None => {
                    let st_name = names.strtab.len() as u32;
                    names.strtab.extend_from_slice(g.name.as_bytes());
                    names.strtab.push(0);
                    locals.push(Sym {
                        st_name,
                        st_info: pack_sym_info(STB_LOCAL, STT_NOTYPE),
                        st_shndx: SymSection::Sec((self.base_sections + gi) as u32),
                        ..Default::default()
                    });
                    first_global + locals.len() as u32 - 1
                }
            };
        }
        if added == 0 {
            return;
        }
        let remap: Vec<u64> = (0..syms.symbols.len() as u64)
            .map(|i| {
                if i >= first_global as u64 {
                    i + added as u64
                } else {
                    i
                }
            })
            .collect();
        let at = first_global as usize;
        syms.symbols.splice(at..at, locals);
        syms.first_global += added;
        Self::renumber_relocation_symbols(&mut self.relocs, &mut self.layout.carve, &remap);
    }
}
