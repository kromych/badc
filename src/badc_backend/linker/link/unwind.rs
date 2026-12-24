//! Merge unwind tables and resolve the addresses they cover.

use super::{
    C5Error, Code, CompactUnwind, EhFrameBlock, EhFrameField, EhFrameTarget, HashMap, Link, MODULE,
    MergedTarget, NativeSymSection, PointerSlot, SymRef, Vec, format, link_err, merged_target,
    unwind_symbol,
};

impl<'a> Link<'a> {
    /// The Mach-O inputs' unwind tables against the merged streams: each
    /// function, LSDA and `__eh_frame` target at its merged offset, each
    /// personality routine through its slot. An entry and an FDE describe
    /// their own unit's copy of a function, whichever copy the name binds.
    pub(super) fn place_unwind_tables(&mut self) -> Result<(), C5Error> {
        let objs = self.objs;
        for (i, obj) in objs.iter().enumerate() {
            for e in &obj.compact_unwind {
                let personality = e.personality.map(|r| self.pointer_slot(i, r)).transpose()?;
                let lsda = match e.lsda.map(|r| self.unwind_target(i, r)).transpose()? {
                    None => None,
                    Some(EhFrameTarget::Data { offset, .. }) => Some(offset),
                    Some(_) => {
                        return Err(link_err(
                            Code::MALFORMED_INPUT,
                            MODULE,
                            &format!(
                                "{}: a compact unwind entry's LSDA lies outside the data",
                                obj.source
                            ),
                        ));
                    }
                };
                self.compact_unwind.push(CompactUnwind {
                    text_offset: self.text_map[i].at(e.text_offset),
                    encoding: e.encoding,
                    personality,
                    lsda,
                });
            }
            let Some(table) = &obj.eh_frame else {
                continue;
            };
            let mut fields = Vec::with_capacity(table.fields.len());
            // The first field at each offset: an FDE's initial location is one.
            let mut field_at =
                HashMap::with_capacity_and_hasher(table.fields.len(), Default::default());
            for f in &table.fields {
                let target = if f.got {
                    EhFrameTarget::Slot(self.pointer_slot(i, f.target)?)
                } else {
                    self.unwind_target(i, f.target)?
                };
                field_at.entry(f.offset).or_insert(target);
                fields.push(EhFrameField {
                    offset: f.offset,
                    width: f.width,
                    target,
                });
            }
            let mut fdes = Vec::with_capacity(table.fdes.len());
            for &fde in &table.fdes {
                let Some(&EhFrameTarget::Text(text)) = field_at.get(&(fde + 8)) else {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "{}: the `__eh_frame` FDE at offset {fde:#x} describes no code",
                            obj.source
                        ),
                    ));
                };
                fdes.push((fde, text));
            }
            self.eh_frame.push(EhFrameBlock {
                bytes: table.bytes.clone(),
                fields,
                fdes,
            });
        }
        Ok(())
    }

    /// Each COFF input's `RUNTIME_FUNCTION` at its function's merged offsets,
    /// but a displaced COMDAT copy's; arm64's end is in its unwind data.
    pub(super) fn place_pe_unwind(&mut self) -> Result<(), C5Error> {
        use super::super::object::PeUnwindData;
        use crate::badc_codegen::{PeUnwindRange, PeUnwindRef};
        let objs = self.objs;
        let mut placed = Vec::new();
        for (i, obj) in objs.iter().enumerate() {
            let bad = |what: &str| {
                link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!("{}: a `.pdata` entry {what}", obj.source),
                )
            };
            let text = |(idx, addend): SymRef| -> Result<u64, C5Error> {
                let sym = unwind_symbol(obj, idx)?;
                if sym.section != NativeSymSection::Text {
                    return Err(bad(&format!("names `{}`, which is not code", sym.name)));
                }
                Ok((self.text_map[i].at(sym.value) as i64 + addend) as u64)
            };
            for e in &obj.pe_unwind {
                let begin_sym = unwind_symbol(obj, e.begin.0)?;
                if (begin_sym.input_section).is_some_and(|k| self.comdats.dropped.contains(&(i, k)))
                {
                    continue;
                }
                let begin = text(e.begin)?;
                let (data, length) = match e.data {
                    PeUnwindData::Packed(word) => {
                        (PeUnwindRef::Packed(word), ((word >> 2) & 0x7FF) * 4)
                    }
                    PeUnwindData::Info((idx, addend)) => {
                        let sym = unwind_symbol(obj, idx)?;
                        let at = self
                            .symbol_offset(i, sym)
                            .filter(|_| {
                                matches!(
                                    sym.section,
                                    NativeSymSection::RoData | NativeSymSection::RelRo
                                )
                            })
                            .ok_or_else(|| {
                                bad(&format!(
                                    "names `{}`, which is not read-only data",
                                    sym.name
                                ))
                            })? as i64
                            + addend;
                        let word = (self.data.get(at as usize..at as usize + 4))
                            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
                            .ok_or_else(|| bad("names unwind data past the merged data"))?;
                        (PeUnwindRef::Info(at as u64), (word & 0x3_FFFF) * 4)
                    }
                };
                let end = match e.end {
                    Some(end) => text(end)?,
                    None => begin + length as u64,
                };
                if end < begin || end as usize > self.text.len() {
                    return Err(bad("ends past the image's code"));
                }
                placed.push(PeUnwindRange { begin, end, data });
            }
        }
        self.pe_unwind = placed;
        Ok(())
    }

    /// The slot `allocate_got_slots` gave a routine the link defines, else
    /// the import's.
    fn pointer_slot(&mut self, unit: usize, target: SymRef) -> Result<PointerSlot, C5Error> {
        if let Some(&slot) = self.unwind_slots.get(&(unit, target)) {
            return Ok(PointerSlot::Data(slot));
        }
        let objs = self.objs;
        let sym = unwind_symbol(&objs[unit], target.0)?;
        let name = sym.name.as_str();
        let routed = self.is_routed_import(name);
        let shlib_exported = self.shlib_exports.contains(name);
        if !routed && !shlib_exported && !self.allow_undefined {
            return Err(link_err(
                Code::UNDEFINED_SYMBOL,
                MODULE,
                &format!("undefined reference to `{name}` (unwind table personality routine)"),
            ));
        }
        if target.1 != 0 {
            return Err(link_err(
                Code::RELOCATION,
                MODULE,
                &format!(
                    "unwind table names imported `{name}` with addend {}; an import's slot \
                     holds the symbol alone",
                    target.1
                ),
            ));
        }
        Ok(PointerSlot::Import(self.bind_import(sym, routed)))
    }

    /// Where `symbol + addend` of `unit` lies in the merged streams.
    fn unwind_target(
        &self,
        unit: usize,
        (sym_idx, addend): SymRef,
    ) -> Result<EhFrameTarget, C5Error> {
        let objs = self.objs;
        let sym = unwind_symbol(&objs[unit], sym_idx)?;
        let (section, value) = match sym.section {
            NativeSymSection::Undef | NativeSymSection::Common => {
                let d = self.defined.get(sym.name.as_str()).ok_or_else(|| {
                    link_err(
                        Code::UNDEFINED_SYMBOL,
                        MODULE,
                        &format!("undefined reference to `{}` (unwind table)", sym.name),
                    )
                })?;
                (d.section, d.value)
            }
            _ => {
                let value = self.symbol_offset(unit, sym).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "{}: an unwind table names `{}`, which no merged stream holds",
                            objs[unit].source, sym.name
                        ),
                    )
                })?;
                (sym.section, value)
            }
        };
        Ok(
            match merged_target(section, value as i64, addend, self.data.len())? {
                MergedTarget::Text(t) => EhFrameTarget::Text(t as u64),
                MergedTarget::Data(d) => EhFrameTarget::Data {
                    offset: d as u64,
                    anchor: (d - addend) as u64,
                },
            },
        )
    }
}
