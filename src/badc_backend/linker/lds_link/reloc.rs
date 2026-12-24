//! Relocation application on the final pass; the x86 arms.

use crate::badc_backend::linker::object::elf_reloc_desc;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::elf_reloc_types as rt;
use crate::badc_codegen::elf_reloc_types::GOT_BASE_SYMBOL as GOT_SYMBOL;
use crate::badc_codegen::error::C5Error;
use crate::hash::{HashMap, HashSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::inputs::RawReloc;
use super::preempt::Reach;
use super::sections::{is_debug_section, is_unwind_section};
use super::{
    EM_386, EM_AARCH64, EM_X86_64, EmittedReloc, LdsLinker, MODULE, R_NONE, SHF_TLS, SHN_ABS,
    SHN_COMMON, SHN_UNDEF, SHT_NOBITS, STB_LOCAL, STB_WEAK, SecFate, Stmt, align_up,
};
use crate::badc_backend::linker::link_err;

impl<'a> LdsLinker<'a> {
    /// Extent `(start_vaddr, memsz, align)` of the image's `PT_TLS` block
    /// across all kept allocatable `SHF_TLS` sections, or `None` if absent.
    pub(super) fn tls_block(&self) -> Option<(u64, u64, u64)> {
        let mut first_addr: Option<u64> = None;
        let mut mem_end = 0u64;
        let mut align = 1u64;
        for st in &self.stmts {
            let Stmt::Open(oi) = *st else { continue };
            let o = &self.outs[oi];
            if o.removed
                || !o.alloc
                || o.size == 0
                || o.flags & SHF_TLS == 0
                || o.name == "/DISCARD/"
            {
                continue;
            }
            if first_addr.is_none() {
                first_addr = Some(o.addr);
            }
            mem_end = mem_end.max(o.addr + o.size);
            align = align.max(o.align);
        }
        let start = first_addr?;
        Some((start, mem_end.saturating_sub(start), align.max(1)))
    }

    /// Thread-pointer-relative offset (`TPREL(S + A)`) of TLS address `sa`
    /// for local-exec relocations on the current machine (ELF TLS ABI:
    /// Variant II on x86_64, Variant I with 16-byte TCB on aarch64).
    pub(super) fn tls_tp_offset(&self, sa: u64) -> Option<i64> {
        let (start, memsz, align) = self.tls_block()?;
        let tls_off = sa.wrapping_sub(start);
        let misalign = start % align;
        match self.machine {
            EM_X86_64 => {
                let block = align_up(memsz + misalign, align) - misalign;
                Some(tls_off.wrapping_sub(block) as i64)
            }
            EM_AARCH64 => {
                let tcb = 16u64;
                let base = tcb + ((misalign + align - (tcb % align)) % align);
                Some(base.wrapping_add(tls_off) as i64)
            }
            _ => None,
        }
    }

    /// Validate and resolve a local-exec TLS relocation's `TPREL(S + A)` offset,
    /// recording a diagnostic on shared objects or missing `PT_TLS`.
    pub(super) fn resolve_local_exec_tls(
        &self,
        sa: u64,
        reloc_desc: &str,
        sym_name: &str,
        errors: &mut Vec<String>,
    ) -> Option<i64> {
        if self.opts.shared {
            errors.push(format!(
                "local-exec TLS relocation {reloc_desc} against `{sym_name}' cannot be used in a shared object; recompile with -fPIC"
            ));
            return None;
        }
        let Some(v) = self.tls_tp_offset(sa) else {
            errors.push(format!(
                "{reloc_desc} against `{sym_name}' with no PT_TLS segment"
            ));
            return None;
        };
        Some(v)
    }

    pub(super) fn apply_relocations(
        &mut self,
        contents: &mut HashMap<usize, Vec<u8>>,
        relr_set: &HashSet<u64>,
    ) -> Result<(), C5Error> {
        let mut errors: Vec<String> = Vec::new();
        for i in 0..self.insecs.len() {
            let SecFate::Placed { out } = self.fates[i] else {
                continue;
            };
            if self.outs[out].removed || self.outs[out].shtype == SHT_NOBITS {
                continue;
            }
            let id = self.insecs[i];
            if id.obj == self.synth_obj {
                continue;
            }
            if self.objects[id.obj].sections[id.sec].relocs.is_empty() {
                continue;
            }
            let place = self.placements[i];
            let sec_addr = self.outs[out].addr + place.off;
            let alloc = self.outs[out].alloc;
            let name = &self.objects[id.obj].sections[id.sec].name;
            let tolerant = is_debug_section(name) || is_unwind_section(name);
            let relocs = self.objects[id.obj].sections[id.sec].relocs.clone();
            let Some(buf) = contents.get_mut(&out) else {
                continue;
            };
            for r in &relocs {
                // A relocation whose site went away with a duplicate
                // CIE applies nowhere.
                let Some(off) = self.placed_off(i, r.offset) else {
                    continue;
                };
                let site = (place.off + off) as usize;
                let p = sec_addr + off;
                if let Some(bad) = self.merge_offset_out_of_range(id.obj, r) {
                    let source = self.objects[id.obj].source.clone();
                    self.sink.emit(
                        Code::MERGED_SECTION_ACCESS,
                        None,
                        format!("{source}: access beyond end of merged section ({bad})"),
                    );
                }
                let reach = self.reach_at(id.obj, id.sec, r);
                let refusal = (self.narrow_import_refusal(id.obj, id.sec, r))
                    .or_else(|| self.weak_pc_refusal(id.obj, id.sec, r));
                if let Some(e) = refusal {
                    errors.push(e);
                    continue;
                }
                let dyn_import = reach == Reach::Dynamic
                    && (self.objects[id.obj].symbols.get(r.sym as usize))
                        .is_some_and(|s| self.import_of.contains_key(&s.name));
                let target = match reach {
                    Reach::Plt | Reach::Got | Reach::NotedPair => {
                        let name = &self.objects[id.obj].symbols[r.sym as usize].name;
                        let at = self.stub_or_slot(name, reach);
                        if at.is_none() {
                            let what = if reach == Reach::Plt {
                                "PLT stub"
                            } else {
                                "GOT slot"
                            };
                            let source = &self.objects[id.obj].source;
                            errors.push(format!("{source}: no {what} for `{name}'"));
                        }
                        at.map(|v| v.wrapping_add(r.addend as u64))
                    }
                    // The field of a dynamic relocation against an import
                    // holds the addend.
                    Reach::Dynamic if dyn_import => Some(r.addend as u64),
                    _ => {
                        let flags = self.objects[id.obj].sections[id.sec].flags;
                        let sa = self.resolve_reloc_target(id.obj, r, flags, tolerant, &mut errors);
                        // A GOT reference that keeps its slot reaches the slot.
                        if sa.is_some()
                            && self.machine == EM_386
                            && self.i386_got_slot_ref(id.obj, id.sec, r)
                        {
                            let slot = self.got_slot_addr(id.obj, r);
                            if slot.is_none() {
                                let source = &self.objects[id.obj].source;
                                let name = self.objects[id.obj].symbol_name(r.sym as usize);
                                errors.push(format!("{source}: no GOT slot for `{name}'"));
                            }
                            slot.map(|v| v.wrapping_add(r.addend as u64))
                        } else {
                            sa
                        }
                    }
                };
                let Some(s_plus_a) = target else { continue };
                let s_plus_a = self.weak_pc_value(id.obj, r, p, s_plus_a);
                if errors.len() > 40 {
                    break;
                }
                if self.opts.emit_relocs {
                    self.emitted.push(EmittedReloc {
                        out,
                        addr: p,
                        rtype: r.rtype,
                        target: s_plus_a,
                        obj: id.obj,
                        sym: r.sym,
                    });
                }
                if r.rtype == R_NONE {
                    continue; // recorded, applies nothing
                }
                if let Some(e) = self.unrepresentable_in_dyn(id.obj, id.sec, r, alloc) {
                    errors.push(e);
                    continue;
                }
                match reach {
                    Reach::Refused => {
                        errors.push(self.preempted_refusal(id.obj, id.sec, r));
                        continue;
                    }
                    // The loader writes the field from the dynamic
                    // relocation naming the symbol.
                    Reach::Dynamic => continue,
                    Reach::NotedPair => {
                        let half = (id.obj, id.sec, r);
                        if let Err(e) = self.apply_noted_pair(buf, site, p, s_plus_a, half) {
                            errors.push(e);
                        }
                        continue;
                    }
                    _ => {}
                }
                self.apply_one(
                    buf,
                    site,
                    p,
                    s_plus_a,
                    r,
                    alloc,
                    relr_set,
                    &mut errors,
                    (id.obj, id.sec),
                );
            }
        }
        if !errors.is_empty() {
            errors.truncate(40);
            return Err(link_err(Code::RELOCATION, MODULE, &errors.join("\n")));
        }
        Ok(())
    }

    /// `S + A` for a relocation, or `None` when the reloc is skipped
    /// (undefined weak resolves to zero and still applies).
    /// `tolerant` marks a referring section that describes other
    /// sections rather than depending on them -- debug and unwind
    /// tables -- where a dropped target resolves to zero instead of
    /// an error.
    fn resolve_reloc_target(
        &self,
        oi: usize,
        r: &RawReloc,
        flags: u64,
        tolerant: bool,
        errors: &mut Vec<String>,
    ) -> Option<u64> {
        let sym = match self.objects[oi].symbols.get(r.sym as usize) {
            Some(s) => s,
            None => {
                errors.push(format!(
                    "{}: relocation references symbol index {} out of range",
                    self.objects[oi].source, r.sym
                ));
                return None;
            }
        };
        // A named non-local reference resolves through the global
        // table, so a weak definition here yields to a strong one
        // elsewhere; script symbols satisfy references the objects
        // leave undefined.
        let by_name = sym.binding() != STB_LOCAL && !sym.name.is_empty();
        if by_name {
            if let Some(&(doi, dsi)) = self.globals.get(&sym.name) {
                return match self.resolve_sym_prevpass(doi, dsi, r.addend) {
                    Some(v) => Some(v),
                    None if tolerant => Some(r.addend as u64),
                    None => {
                        errors.push(format!(
                            "{}: `{}' resolves into a discarded section",
                            self.objects[oi].source, sym.name
                        ));
                        None
                    }
                };
            }
            if sym.name == GOT_SYMBOL {
                return self
                    .got_symbol_addr()
                    .map(|g| g.wrapping_add(r.addend as u64));
            }
            if let Some(s) = self.script_now.get(&sym.name) {
                return Some(s.val.v.wrapping_add(r.addend as u64));
            }
            if self.import_of.contains_key(&sym.name) {
                if let Some(v) = self.import_target(&sym.name, r.rtype, flags) {
                    return Some(v.wrapping_add(r.addend as u64));
                }
                // An address-width field of a dynamic image takes a dynamic
                // relocation against the import; the field holds the addend.
                if self.dynamic()
                    && r.rtype == self.dyn_reloc_types().0
                    && !self.word_binds_copy(&sym.name)
                {
                    return Some(r.addend as u64);
                }
                if let Some(copy) = self.copy_addr(&sym.name) {
                    return Some(copy.wrapping_add(r.addend as u64));
                }
                // An executable resolves an undefined weak import's other
                // references to 0, as for one the link keeps local.
                if !self.opts.shared && self.undefined_weak_import(&sym.name) {
                    return Some(r.addend as u64);
                }
                errors.push(format!(
                    "{}: {} against `{}' cannot reach a shared library; \
                     the reference needs a GOT slot or a call",
                    self.objects[oi].source,
                    elf_reloc_desc(self.machine, r.rtype),
                    sym.name
                ));
                return None;
            }
        }
        match sym.shndx as u16 {
            SHN_ABS => Some(sym.value.wrapping_add(r.addend as u64)),
            SHN_UNDEF | SHN_COMMON => {
                if sym.binding() == STB_WEAK {
                    // Undefined weak resolves to zero.
                    Some(r.addend as u64)
                } else {
                    errors.push(format!(
                        "{}: undefined reference to `{}'",
                        self.objects[oi].source,
                        if sym.name.is_empty() { "?" } else { &sym.name }
                    ));
                    None
                }
            }
            // Local / section reference into this object; a discarded
            // target resolves to nothing and the site keeps its bytes.
            _ => {
                // The surviving copy of a deduplicated group need bear
                // no relation to the dropped one, so a reference that
                // name resolution above could not place has nowhere to
                // go. It is reported rather than redirected.
                if let Some(home) = self.dropped_home(oi, sym) {
                    if tolerant || (by_name && sym.binding() == STB_WEAK) {
                        return Some(r.addend as u64);
                    }
                    let what = if by_name {
                        format!("undefined reference to `{}'", sym.name)
                    } else if sym.name.is_empty() {
                        format!("reference to discarded section `{home}'")
                    } else {
                        format!("`{}' is defined in discarded section `{home}'", sym.name)
                    };
                    errors.push(format!("{}: {what}", self.objects[oi].source));
                    return None;
                }
                self.resolve_sym_prevpass(oi, r.sym as usize, r.addend)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_one(
        &self,
        buf: &mut [u8],
        site: usize,
        p: u64,
        sa: u64,
        r: &RawReloc,
        alloc: bool,
        relr_set: &HashSet<u64>,
        errors: &mut Vec<String>,
        (oi, si): (usize, usize),
    ) {
        let machine = self.machine;
        let name = || self.objects[oi].symbol_name(r.sym as usize);
        if site > buf.len() {
            errors.push(format!(
                "{}: relocation offset 0x{:x} outside section",
                self.objects[oi].source, r.offset
            ));
            return;
        }
        let w = |buf: &mut [u8], site: usize, bytes: &[u8]| {
            if site + bytes.len() <= buf.len() {
                buf[site..site + bytes.len()].copy_from_slice(bytes);
                true
            } else {
                false
            }
        };
        match machine {
            EM_X86_64 => match r.rtype {
                rt::R_X86_64_64 => {
                    w(buf, site, &sa.to_le_bytes());
                }
                // GOTPC's symbol is `_GLOBAL_OFFSET_TABLE_`, so `sa` is
                // already the GOT base and the field is the same
                // pc-relative difference the PC forms write.
                rt::R_X86_64_PC64 | rt::R_X86_64_GOTPC64 => {
                    w(buf, site, &sa.wrapping_sub(p).to_le_bytes());
                }
                rt::R_X86_64_PC32 | rt::R_X86_64_PLT32 | rt::R_X86_64_GOTPC32 => {
                    let v = sa.wrapping_sub(p) as i64;
                    if (v as i32) as i64 != v {
                        errors.push(format!(
                            "relocation truncated: {} against `{}' (0x{v:x})",
                            rt::x86_64_reloc_desc(r.rtype),
                            name()
                        ));
                    }
                    w(buf, site, &(v as i32).to_le_bytes());
                }
                rt::R_X86_64_32 => {
                    if sa > u32::MAX as u64 {
                        errors.push(format!(
                            "relocation truncated: R_X86_64_32 against `{}' (0x{sa:x})",
                            name()
                        ));
                    }
                    w(buf, site, &(sa as u32).to_le_bytes());
                }
                rt::R_X86_64_32S => {
                    let v = sa as i64;
                    if (v as i32) as i64 != v {
                        errors.push(format!(
                            "relocation truncated: R_X86_64_32S against `{}' (0x{sa:x})",
                            name()
                        ));
                    }
                    w(buf, site, &(sa as u32).to_le_bytes());
                }
                12 => {
                    // R_X86_64_16
                    w(buf, site, &(sa as u16).to_le_bytes());
                }
                13 => {
                    let v = sa.wrapping_sub(p);
                    w(buf, site, &(v as u16).to_le_bytes());
                }
                14 => {
                    w(buf, site, &[sa as u8]);
                }
                15 => {
                    let v = sa.wrapping_sub(p);
                    w(buf, site, &[v as u8]);
                }
                rt::R_X86_64_GOTPCREL | rt::R_X86_64_GOTPCRELX | rt::R_X86_64_REX_GOTPCRELX => {
                    // An import or a preemptible definition has no
                    // link-time address to relax to; the site keeps its
                    // load from the GOT slot.
                    let target = name();
                    if self.import_of.contains_key(&target)
                        || (alloc && self.preemptible.contains(&target))
                    {
                        let v = sa.wrapping_sub(p) as i64;
                        w(buf, site, &(v as i32).to_le_bytes());
                        return;
                    }
                    // A script may assert that `.got` is empty: relax
                    // the load to a direct reference.
                    if site >= 2 && buf[site - 2] == 0x8b {
                        buf[site - 2] = 0x8d; // mov -> lea
                    } else if site >= 2 && buf[site - 2] == 0xff && buf[site - 1] == 0x15 {
                        buf[site - 2] = 0x67; // call *[rip] -> addr32 call
                        buf[site - 1] = 0xe8;
                    } else if site >= 2 && buf[site - 2] == 0xff && buf[site - 1] == 0x25 {
                        // jmp *[rip] -> jmp rel32; nop. The immediate
                        // moves back one byte.
                        buf[site - 2] = 0xe9;
                        let v = sa.wrapping_sub(p - 1) as i64;
                        w(buf, site - 1, &(v as i32).to_le_bytes());
                        if site + 4 <= buf.len() {
                            buf[site + 3] = 0x90;
                        }
                        return;
                    } else {
                        errors.push(format!(
                            "cannot relax GOT reference against `{}' (insn bytes {:02x} {:02x})",
                            name(),
                            buf.get(site.wrapping_sub(2)).copied().unwrap_or(0),
                            buf.get(site.wrapping_sub(1)).copied().unwrap_or(0),
                        ));
                        return;
                    }
                    let v = sa.wrapping_sub(p) as i64;
                    if (v as i32) as i64 != v {
                        errors.push(format!(
                            "relaxed GOT reference out of range against `{}'",
                            name()
                        ));
                    }
                    w(buf, site, &(v as i32).to_le_bytes());
                }
                rt::R_X86_64_TPOFF32 | rt::R_X86_64_TPOFF64 => {
                    let Some(v) = self.resolve_local_exec_tls(
                        sa,
                        &rt::x86_64_reloc_desc(r.rtype),
                        &name(),
                        errors,
                    ) else {
                        return;
                    };
                    if let Some((width, check)) = rt::x86_64_tpoff_field(r.rtype) {
                        if !check.admits(v, width) {
                            errors.push(format!(
                                "relocation truncated: {} against `{}' ({v})",
                                rt::x86_64_reloc_desc(r.rtype),
                                name()
                            ));
                        }
                        let n = width as usize;
                        w(buf, site, &v.to_le_bytes()[..n]);
                    }
                }
                other => {
                    errors.push(format!(
                        "unsupported relocation {} against `{}'",
                        rt::x86_64_reloc_desc(other),
                        name()
                    ));
                }
            },
            EM_386 => self.apply_i386(buf, site, p, sa, r, (oi, si), errors),
            EM_AARCH64 => self.apply_aarch64(buf, site, p, sa, r, alloc, relr_set, errors, oi),
            _ => errors.push(format!(
                "unsupported machine {}",
                crate::badc_backend::linker::relocatable::elf_machine_desc(machine)
            )),
        }
    }
}
