//! Code addresses in a partial link's `.note.badc` are offsets in the
//! output, like the values of its defined symbols. They have no ELF relocations.

use super::{C5Error, Code, EtRel, HashMap, MODULE, OutSec, SecId, link_err};
use crate::c5::codegen::UnwindSteps;
use crate::c5::linker::object::visit_badc_records;
use crate::c5::object::elf_reloc::{
    NT_BADC_EARLY_RETURN, NT_BADC_PROLOGUE_END, NT_BADC_SEH_SCOPE, NT_BADC_TEXT_CARVE,
    NT_BADC_TLS_INDEX, NT_BADC_UNWIND, SEH_NONE,
};
use alloc::vec::Vec;

fn malformed() -> C5Error {
    link_err(
        Code::MALFORMED_INPUT,
        MODULE,
        "invalid code offset or record in .note.badc",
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

pub(super) fn rebase(
    objs: &[EtRel],
    out: &mut [OutSec],
    placed: &HashMap<SecId, (usize, u64)>,
) -> Result<(), C5Error> {
    let mut tail = out
        .iter()
        .find(|s| s.name == ".text")
        .map_or(0, OutSec::cursor);
    for notes in out.iter_mut().filter(|s| s.name == ".note.badc") {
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
            let mut rows = Vec::new();
            let start = c.offset as usize;
            let src = &input[c.sec].bytes;
            let dest = &mut notes.bytes[start..start + src.len()];
            visit_badc_records(src, |kind, lo, hi| {
                if kind == NT_BADC_TEXT_CARVE {
                    map.carve(&mut dest[lo..hi], &mut tail, &base)?;
                } else {
                    rows.push((kind, lo..hi));
                }
                Ok(())
            })?;
            for (kind, range) in rows {
                map.rewrite(kind, &mut dest[range])?;
            }
        }
    }
    Ok(())
}
