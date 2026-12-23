//! Code addresses in a partial link's `.note.badc` are offsets in the
//! output, like the values of its defined symbols. They have no ELF relocations.

use super::{C5Error, Code, EtRel, HashMap, HashSet, MODULE, OutSec, SecId, link_err};
use crate::badc_backend::linker::object::{SectionFamily, family_by_name, visit_badc_records};
use crate::badc_backend::object::elf_reloc::{
    NT_BADC_EARLY_RETURN, NT_BADC_ELF_TPOFF, NT_BADC_MACHO_TLV_DESC, NT_BADC_MACHO_TLV_DESC_SYM,
    NT_BADC_MACHO_TLV_FIXUP, NT_BADC_PROLOGUE_END, NT_BADC_SEH_SCOPE, NT_BADC_TEXT_CARVE,
    NT_BADC_TLS_INDEX, NT_BADC_TLS_SYM, NT_BADC_UNWIND, SEH_NONE,
};
use crate::badc_codegen::UnwindSteps;
use alloc::vec::Vec;

fn malformed() -> C5Error {
    link_err(
        Code::MALFORMED_INPUT,
        MODULE,
        "invalid offset or record in .note.badc",
    )
}

fn add(a: u64, b: u64) -> Result<u64, C5Error> {
    a.checked_add(b).ok_or_else(malformed)
}

fn word(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[..8].try_into().unwrap())
}

/// The emitter numbers code in one stream before it carves named sections
/// out of the tail. Keep that tail beyond *all* the output's ordinary text
/// so a named function cannot cover the next input's first function.
struct CodeMap {
    text: u64,
    ranges: Vec<(u64, u64, u64)>,
}

impl CodeMap {
    fn carve(
        &mut self,
        mut bytes: &mut [u8],
        tail: &mut u64,
        base: &impl Fn(&str) -> u64,
    ) -> Result<(), C5Error> {
        while !bytes.is_empty() {
            let (row, rest) = bytes.split_at_mut_checked(24).ok_or_else(malformed)?;
            let n = rest.iter().position(|&b| b == 0).ok_or_else(malformed)?;
            let name = core::str::from_utf8(&rest[..n]).map_err(|_| malformed())?;
            let (lo, hi) = (word(row), word(&row[8..]));
            let end = add(*tail, hi.checked_sub(lo).ok_or_else(malformed)?)?;
            let offset = add(base(name), word(&row[16..]))?;
            self.ranges.push((lo, hi, *tail));
            row[..8].copy_from_slice(&tail.to_le_bytes());
            row[8..16].copy_from_slice(&end.to_le_bytes());
            row[16..].copy_from_slice(&offset.to_le_bytes());
            *tail = end;
            bytes = &mut rest[n + 1..];
        }
        Ok(())
    }

    fn at(&self, off: u64) -> Result<u64, C5Error> {
        match self.ranges.iter().find(|r| (r.0..r.1).contains(&off)) {
            Some(&(lo, _, base)) => add(base, off - lo),
            None => add(self.text, off),
        }
    }

    fn rewrite(&self, kind: u32, mut desc: &mut [u8]) -> Result<(), C5Error> {
        // An unwind entry's exits are relative to its function. Only its
        // entry address moves. SEH scope ends belong to the preceding byte.
        let stride = match kind {
            NT_BADC_TLS_INDEX | NT_BADC_UNWIND => 8,
            NT_BADC_PROLOGUE_END => 16,
            NT_BADC_EARLY_RETURN => 24,
            14 => 32, // The scope format without a filter.
            NT_BADC_SEH_SCOPE => 40,
            _ => return Ok(()),
        };
        let scope = matches!(kind, 14 | NT_BADC_SEH_SCOPE);
        while !desc.is_empty() {
            let (row, rest) = desc.split_at_mut_checked(stride).ok_or_else(malformed)?;
            for (i, field) in row.as_chunks_mut::<8>().0.iter_mut().enumerate() {
                let off = u64::from_le_bytes(*field);
                let addr = if scope && i >= 3 && off == SEH_NONE {
                    continue;
                } else if scope && i == 2 && off > 0 {
                    add(self.at(off - 1)?, 1)?
                } else {
                    self.at(off)?
                };
                *field = addr.to_le_bytes();
            }
            desc = if kind == NT_BADC_UNWIND {
                let (_, n) = UnwindSteps::decode(rest).ok_or_else(malformed)?;
                &mut rest[n..]
            } else {
                rest
            };
        }
        Ok(())
    }
}

/// TLS notes use offsets in the entire block. The final reader concatenates
/// initialized sections first, then zero-fill sections, aligning each one.
/// In particular, even the first object's .tbss can move in a partial link.
fn tls_layout<'a>(
    sections: impl Iterator<Item = (&'a str, u64, u64)> + Clone,
) -> Result<Vec<(usize, u64, u64)>, C5Error> {
    let mut ranges = Vec::new();
    let mut end = 0u64;
    for family in [SectionFamily::Tdata, SectionFamily::Tbss] {
        for (i, (name, align, size)) in sections.clone().enumerate() {
            if family_by_name(name) == Some(family) {
                let start = end
                    .checked_next_multiple_of(align.max(1))
                    .ok_or_else(malformed)?;
                end = add(start, size)?;
                ranges.push((i, start, end));
            }
        }
    }
    Ok(ranges)
}

/// TLV descriptor numbers are per object. A symbol-keyed descriptor holds
/// a placeholder instead of a block offset and is resolved at the final link.
#[derive(Default)]
struct TlsMap {
    ranges: Vec<(u64, u64, u64)>,
    first: u64,
    count: u64,
    named: HashSet<u64>,
}

fn after_name(bytes: &mut [u8]) -> Result<&mut [u8], C5Error> {
    let nul = bytes.iter().position(|&b| b == 0).ok_or_else(malformed)?;
    Ok(&mut bytes[nul + 1..])
}

impl TlsMap {
    fn at(&self, off: u64) -> Result<u64, C5Error> {
        let &(lo, _, base) = self
            .ranges
            .iter()
            .find(|r| (r.0..r.1).contains(&off))
            .ok_or_else(malformed)?;
        add(base, off - lo)
    }

    fn index(&self, idx: u64) -> Result<u64, C5Error> {
        if idx >= self.count {
            return Err(malformed());
        }
        add(self.first, idx)
    }

    fn name_descriptors(&mut self, mut bytes: &mut [u8]) -> Result<(), C5Error> {
        while !bytes.is_empty() {
            let (field, rest) = bytes.split_at_mut_checked(8).ok_or_else(malformed)?;
            let idx = word(field);
            self.named.insert(idx);
            field.copy_from_slice(&self.index(idx)?.to_le_bytes());
            bytes = after_name(rest)?;
        }
        Ok(())
    }

    fn rewrite(
        &self,
        code: &CodeMap,
        kind: u32,
        mut bytes: &mut [u8],
        next: &mut u64,
    ) -> Result<(), C5Error> {
        while !bytes.is_empty() {
            match kind {
                NT_BADC_MACHO_TLV_DESC => {
                    let (field, rest) = bytes.split_at_mut_checked(8).ok_or_else(malformed)?;
                    if !self.named.contains(next) {
                        let off = self.at(word(field))?;
                        field.copy_from_slice(&off.to_le_bytes());
                    }
                    *next += 1;
                    bytes = rest;
                }
                NT_BADC_MACHO_TLV_FIXUP => {
                    let (row, rest) = bytes.split_at_mut_checked(16).ok_or_else(malformed)?;
                    let off = code.at(word(row))?;
                    row[..8].copy_from_slice(&off.to_le_bytes());
                    let part_index = word(&row[8..]);
                    const INDEX: u64 = (1 << 56) - 1;
                    let index = self.index(part_index & INDEX)?;
                    row[8..].copy_from_slice(&((part_index & !INDEX) | index).to_le_bytes());
                    bytes = rest;
                }
                NT_BADC_TLS_SYM => {
                    let (row, rest) = bytes.split_at_mut_checked(16).ok_or_else(malformed)?;
                    let off = self.at(word(row))?;
                    row[..8].copy_from_slice(&off.to_le_bytes());
                    bytes = after_name(rest)?;
                }
                NT_BADC_ELF_TPOFF => {
                    let (row, rest) = bytes.split_at_mut_checked(9).ok_or_else(malformed)?;
                    let off = code.at(word(row))?;
                    row[..8].copy_from_slice(&off.to_le_bytes());
                    bytes = match row[8] {
                        0 => {
                            let (field, rest) =
                                rest.split_at_mut_checked(8).ok_or_else(malformed)?;
                            let off = self.at(word(field))?;
                            field.copy_from_slice(&off.to_le_bytes());
                            rest
                        }
                        1 => after_name(rest)?,
                        _ => return Err(malformed()),
                    };
                }
                _ => return code.rewrite(kind, bytes),
            }
        }
        Ok(())
    }
}

pub(super) fn rebase(
    objs: &[EtRel],
    out: &mut [OutSec],
    placed: &HashMap<SecId, (usize, u64)>,
) -> Result<(), C5Error> {
    let mut tail = out
        .iter()
        .find(|s| s.name == ".text")
        .map_or(0, OutSec::cursor);
    let output_tls = tls_layout(
        out.iter()
            .map(|s| (s.name.as_str(), s.addralign, s.cursor())),
    )?;
    for notes in out.iter_mut().filter(|s| s.name == ".note.badc") {
        let mut descriptors = 0;
        for c in &notes.contribs {
            let input = &objs[c.obj].sections;
            if input[c.sec].name != ".note.badc" || input[c.sec].bytes.is_empty() {
                continue;
            }
            let base = |name: &str| {
                input
                    .iter()
                    .position(|s| s.name == name)
                    .and_then(|i| placed.get(&(c.obj, i)))
                    .map_or(0, |&(_, at)| at)
            };
            let mut map = CodeMap {
                text: base(".text"),
                ranges: Vec::new(),
            };
            let mut tls = TlsMap {
                first: descriptors,
                ..TlsMap::default()
            };
            let mut rows = Vec::new();
            let start = c.offset as usize;
            let src = &input[c.sec].bytes;
            let dest = &mut notes.bytes[start..start + src.len()];
            visit_badc_records(src, |kind, lo, hi| {
                if kind == NT_BADC_TEXT_CARVE {
                    map.carve(&mut dest[lo..hi], &mut tail, &base)?;
                } else {
                    if kind == NT_BADC_MACHO_TLV_DESC {
                        tls.count += ((hi - lo) / 8) as u64;
                    }
                    rows.push((kind, lo..hi));
                }
                Ok(())
            })?;
            let input_tls = tls_layout(
                input
                    .iter()
                    .map(|s| (s.name.as_str(), s.addralign, s.size())),
            )?;
            for (sec, lo, hi) in input_tls {
                if let Some(&(idx, off)) = placed.get(&(c.obj, sec))
                    && let Some(&(_, start, _)) = output_tls.iter().find(|r| r.0 == idx)
                {
                    tls.ranges.push((lo, hi, add(start, off)?));
                }
            }
            for (kind, range) in &rows {
                if *kind == NT_BADC_MACHO_TLV_DESC_SYM {
                    tls.name_descriptors(&mut dest[range.clone()])?;
                }
            }
            let mut next = 0;
            for (kind, range) in rows {
                tls.rewrite(&map, kind, &mut dest[range], &mut next)?;
            }
            descriptors = add(descriptors, tls.count)?;
        }
    }
    Ok(())
}
