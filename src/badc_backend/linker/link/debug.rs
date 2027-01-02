//! Merge debug sections and apply their relocations.

use super::{
    C5Error, Code, DebugBases, DebugDataReloc, DebugMerge, DebugSectionMerge, DebugStrFold,
    DebugTextReloc, Link, MODULE, NativeMachine, NativeReloc, NativeSymSection, NativeSymbol,
    OtherDebugMap, R_AARCH64_ABS32, R_AARCH64_ABS64, R_AARCH64_TLS_DTPREL64, R_X86_64_32,
    R_X86_64_64, R_X86_64_DTPOFF32, R_X86_64_DTPOFF64, RelocOrigin, Vec, format, internal_err,
    link_err,
};

impl<'a> Link<'a> {
    /// Concatenate each unit's DWARF sections, shifting each
    /// relocation's `r_offset` by the unit's base so the writer can
    /// apply them once against the merged blob. A reloc's `sym_idx`
    /// stays per-unit -- it is read through that unit's symbol table.
    pub(super) fn merge_debug_sections(&self) -> DebugMerge {
        let mut dbg = DebugMerge {
            info: DebugSectionMerge::default(),
            line: DebugSectionMerge::default(),
            abbrev: Vec::new(),
            str_fold: DebugStrFold::build(self.objs),
            info_bases: Vec::with_capacity(self.objs.len()),
            abbrev_bases: Vec::with_capacity(self.objs.len()),
            line_bases: Vec::with_capacity(self.objs.len()),
            info_relocs: Vec::new(),
            line_relocs: Vec::new(),
            unit_for_info_reloc: Vec::new(),
            unit_for_line_reloc: Vec::new(),
            other: Vec::new(),
            other_relocs: Vec::new(),
            other_map: OtherDebugMap::default(),
        };
        self.merge_other_debug_sections(&mut dbg);
        for (unit_idx, obj) in self.objs.iter().enumerate() {
            dbg.info_bases.push(dbg.info.bytes.len());
            dbg.abbrev_bases.push(dbg.abbrev.len());
            dbg.line_bases.push(dbg.line.bytes.len());
            let info_base = dbg.info.bytes.len() as u64;
            let line_base = dbg.line.bytes.len() as u64;
            dbg.info.bytes.extend_from_slice(&obj.debug_info);
            dbg.abbrev.extend_from_slice(&obj.debug_abbrev);
            dbg.line.bytes.extend_from_slice(&obj.debug_line);
            for r in &obj.debug_info_relocs {
                let mut shifted = *r;
                shifted.offset = r.offset.wrapping_add(info_base);
                dbg.info_relocs.push(shifted);
                dbg.unit_for_info_reloc.push(unit_idx);
            }
            for r in &obj.debug_line_relocs {
                let mut shifted = *r;
                shifted.offset = r.offset.wrapping_add(line_base);
                dbg.line_relocs.push(shifted);
                dbg.unit_for_line_reloc.push(unit_idx);
            }
        }
        dbg
    }

    /// Lay out every `debug_other` section by name; see [`OtherDebugMap`].
    fn merge_other_debug_sections(&self, dbg: &mut DebugMerge) {
        let map = &mut dbg.other_map;
        // Per merged section, per unit: the unit's contribution.
        let mut blobs: Vec<Vec<Vec<u8>>> = Vec::new();
        let mut foldable: Vec<bool> = Vec::new();
        for (unit, obj) in self.objs.iter().enumerate() {
            let mut slots = Vec::with_capacity(obj.debug_other.len());
            for d in &obj.debug_other {
                let m = match map.names.iter().position(|n| *n == d.name) {
                    Some(m) => m,
                    None => {
                        map.names.push(d.name.clone());
                        blobs.push(alloc::vec![Vec::new(); self.objs.len()]);
                        foldable.push(true);
                        map.names.len() - 1
                    }
                };
                foldable[m] &= d.strings && d.relocs.is_empty();
                slots.push((m, blobs[m][unit].len() as u64));
                blobs[m][unit].extend_from_slice(&d.bytes);
            }
            map.slots.push(slots);
        }
        for (m, units) in blobs.into_iter().enumerate() {
            let mut merged = DebugSectionMerge::default();
            let mut bases = Vec::with_capacity(units.len());
            if foldable[m] {
                let fold = DebugStrFold::from_blobs(units.iter().map(|b| &b[..]));
                merged.bytes = fold.bytes.clone();
                bases.resize(units.len(), 0);
                map.folds.push(Some(fold));
            } else {
                for blob in &units {
                    bases.push(merged.bytes.len() as u64);
                    merged.bytes.extend_from_slice(blob);
                }
                map.folds.push(None);
            }
            map.unit_bases.push(bases);
            dbg.other.push(merged);
            dbg.other_relocs.push((Vec::new(), Vec::new()));
        }
        for (unit, obj) in self.objs.iter().enumerate() {
            for (d, &(m, base)) in obj.debug_other.iter().zip(&map.slots[unit]) {
                let shift = map.unit_bases[m][unit] + base;
                let (relocs, units) = &mut dbg.other_relocs[m];
                for r in &d.relocs {
                    relocs.push(NativeReloc {
                        offset: r.offset.wrapping_add(shift),
                        ..*r
                    });
                    units.push(unit);
                }
            }
        }
    }

    /// The per-unit DWARF streams reference offsets into other DWARF
    /// sections (CU header debug_abbrev_offset, DW_AT_stmt_list ->
    /// debug_line, line-program addresses -> .text). Once each unit's
    /// base within the merged stream is known the section-relative
    /// writes land directly; absolute text-targeting writes still need
    /// the final-image text vmaddr the writer will commit, so they park
    /// on the merged blob with the intra-stream byte offset of the
    /// placeholder and the merged-text offset of the target.
    pub(super) fn resolve_debug_relocs(&self, dbg: &mut DebugMerge) -> Result<(), C5Error> {
        let bases = DebugBases {
            info: &dbg.info_bases,
            abbrev: &dbg.abbrev_bases,
            line: &dbg.line_bases,
            str_fold: &dbg.str_fold,
            other: &dbg.other_map,
        };
        self.resolve_debug_section(
            &mut dbg.info,
            &dbg.info_relocs,
            &dbg.unit_for_info_reloc,
            ".debug_info",
            &bases,
        )?;
        self.resolve_debug_section(
            &mut dbg.line,
            &dbg.line_relocs,
            &dbg.unit_for_line_reloc,
            ".debug_line",
            &bases,
        )?;
        for (m, section) in dbg.other.iter_mut().enumerate() {
            let (relocs, units) = &dbg.other_relocs[m];
            let name = &dbg.other_map.names[m];
            self.resolve_debug_section(section, relocs, units, name, &bases)?;
        }
        Ok(())
    }

    fn resolve_debug_section(
        &self,
        section: &mut DebugSectionMerge,
        relocs: &[NativeReloc],
        units: &[usize],
        name: &str,
        bases: &DebugBases<'_>,
    ) -> Result<(), C5Error> {
        for (i, reloc) in relocs.iter().enumerate() {
            let unit_idx = units[i];
            let obj = &self.objs[unit_idx];
            let sym = obj.symbols.get(reloc.sym_idx).ok_or_else(|| {
                internal_err(
                    MODULE,
                    &format!(
                        "link_native_objects: {} reloc references symbol index {} out of range",
                        &name[1..],
                        reloc.sym_idx,
                    ),
                )
            })?;
            self.resolve_debug_reloc(
                section,
                bases,
                unit_idx,
                RelocOrigin::in_object_section(obj, name),
                reloc,
                sym,
            )?;
        }
        Ok(())
    }

    fn resolve_debug_reloc(
        &self,
        section: &mut DebugSectionMerge,
        bases: &DebugBases<'_>,
        unit_idx: usize,
        origin: RelocOrigin<'_>,
        reloc: &NativeReloc,
        sym: &NativeSymbol,
    ) -> Result<(), C5Error> {
        let machine = self.machine;
        let section_bytes = &mut section.bytes;
        let patch_off = reloc.offset as usize;
        // A thread-local's debug location holds its offset within the
        // module's thread block: the unit's merged TLS base plus the
        // symbol's offset in that unit's block. It is not an address,
        // so no writer has to defer it. gcc states the 8-byte operand
        // as a 4-byte `x@dtpoff` and a zero upper half.
        let dtp_width = match (machine, reloc.rtype) {
            (NativeMachine::X86_64, R_X86_64_DTPOFF64)
            | (NativeMachine::Aarch64, R_AARCH64_TLS_DTPREL64) => Some(8),
            (NativeMachine::X86_64, R_X86_64_DTPOFF32) => Some(4),
            _ => None,
        };
        if let Some(width) = dtp_width {
            let end = patch_off + width;
            if end > section_bytes.len() {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "DWARF reloc patch at 0x{patch_off:x}+{width} past \
                         section end ({} bytes)",
                        section_bytes.len(),
                    ),
                ));
            }
            if sym.section != NativeSymSection::Tls {
                return Err(link_err(
                    Code::RELOCATION,
                    MODULE,
                    &format!(
                        "thread-block offset in debug info against non-TLS symbol `{}`",
                        sym.name,
                    ),
                ));
            }
            let value = match self.is_dropped(unit_idx, sym) {
                true => 0,
                false => {
                    self.unit_tls_offset(unit_idx, sym.value.wrapping_add(reloc.addend as u64))
                }
            };
            if width == 4 && value > u32::MAX as u64 {
                let site = origin.at(machine, reloc.rtype, origin.symbol_name(sym), reloc.offset);
                return Err(site.truncated(value as i64));
            }
            section_bytes[patch_off..end].copy_from_slice(&value.to_le_bytes()[..width]);
            return Ok(());
        }
        // Resolve the reloc's symbol to a merged offset, noting which
        // image it lands in and whether it is resolvable at all. A
        // same-unit symbol uses this unit's merged section base.
        // `.text` and the data image both defer: their runtime bases
        // are the writer's to commit. An `Undef` symbol -- debug info
        // from another toolchain naming an external symbol -- resolves
        // through the global table, and a definition with no
        // debug-usable link-time address is left null rather than
        // aborting the link.
        let in_data = matches!(
            sym.section,
            NativeSymSection::RoData
                | NativeSymSection::RelRo
                | NativeSymSection::Data
                | NativeSymSection::Bss
        );
        // A string-folded target consumes the addend in its lookup.
        let mut addend_applied = false;
        let (merged_value, in_text, resolvable) = match sym.section {
            _ if self.is_dropped(unit_idx, sym) => (0, false, false),
            NativeSymSection::Text => (self.symbol_offset(unit_idx, sym).unwrap_or(0), true, true),
            NativeSymSection::RoData | NativeSymSection::RelRo | NativeSymSection::Data => {
                (self.symbol_offset(unit_idx, sym).unwrap_or(0), false, true)
            }
            NativeSymSection::Bss => (
                self.data.len() as u64 + self.symbol_offset(unit_idx, sym).unwrap_or(0),
                false,
                true,
            ),
            NativeSymSection::DebugInfo => (bases.info[unit_idx] as u64 + sym.value, false, true),
            NativeSymSection::DebugAbbrev => {
                (bases.abbrev[unit_idx] as u64 + sym.value, false, true)
            }
            NativeSymSection::DebugOther(k) => {
                match bases.other.at(unit_idx, k, sym.value, reloc.addend) {
                    Some((at, folded)) => {
                        addend_applied = folded;
                        (at, false, true)
                    }
                    None => (0, false, false),
                }
            }
            NativeSymSection::DebugLine => (bases.line[unit_idx] as u64 + sym.value, false, true),
            // The addend selects the string, so it is part of the lookup
            // into the folded table, not an offset from a per-unit base.
            NativeSymSection::DebugStr => {
                addend_applied = true;
                (
                    bases
                        .str_fold
                        .at(unit_idx, sym.value.wrapping_add(reloc.addend as u64)),
                    false,
                    true,
                )
            }
            NativeSymSection::Undef => match self.defined.get(sym.name.as_str()) {
                Some(m) if m.section == NativeSymSection::Text => (m.value, true, true),
                _ => (0, false, false),
            },
            // An absolute symbol, a common tentative or a TLS object has
            // no deferred debug-address path. Leave the reference null
            // rather than aborting the link on another toolchain's
            // debug info.
            _ => (0, false, false),
        };
        let resolved = if addend_applied {
            merged_value
        } else {
            merged_value.wrapping_add(reloc.addend as u64)
        };
        let width = match (machine, reloc.rtype) {
            (NativeMachine::X86_64, R_X86_64_64) | (NativeMachine::Aarch64, R_AARCH64_ABS64) => 8u8,
            (NativeMachine::X86_64, R_X86_64_32) | (NativeMachine::Aarch64, R_AARCH64_ABS32) => 4u8,
            _ => {
                return Err(origin
                    .at(machine, reloc.rtype, origin.symbol_name(sym), reloc.offset)
                    .unsupported());
            }
        };
        let end = patch_off.checked_add(width as usize).ok_or_else(|| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("DWARF reloc offset 0x{patch_off:x} + width {width} overflows",),
            )
        })?;
        if end > section_bytes.len() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "DWARF reloc patch at 0x{patch_off:x}+{width} past section end \
                 ({} bytes)",
                    section_bytes.len(),
                ),
            ));
        }
        if resolvable && in_text && width == 8 {
            // A 64-bit text reference is a runtime address: stash the
            // placeholder so the writer can patch once `.text`'s runtime
            // base is committed.
            section.text_relocs.push(DebugTextReloc {
                byte_offset: patch_off as u64,
                merged_text_offset: resolved,
                width,
            });
            // Leave it cleared so a writer that ignores
            // `debug_*_text_relocs` produces deterministic bytes.
            section_bytes[patch_off..end].fill(0);
        } else if resolvable && in_data && width == 8 {
            section.data_relocs.push(DebugDataReloc {
                byte_offset: patch_off as u64,
                merged_data_offset: resolved,
                width,
            });
            section_bytes[patch_off..end].fill(0);
        } else if resolvable {
            // A section-relative offset (debug-section cross-reference,
            // or a 32-bit slot) is already final.
            let bytes = &resolved.to_le_bytes()[..width as usize];
            section_bytes[patch_off..end].copy_from_slice(bytes);
        } else {
            // Unresolvable external reference (data/bss definition or a
            // dynamic import): no debug-usable link-time address, leave
            // it null.
            section_bytes[patch_off..end].fill(0);
        }
        Ok(())
    }
}
