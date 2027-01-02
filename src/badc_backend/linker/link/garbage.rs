//! `--gc-sections` on an ELF image: the input sections that nothing reaches
//! leave the link as those of a displaced COMDAT group do, with their
//! relocations, so a name that only they refer to is not undefined.

use super::super::object::{
    NativeObject, NativeReloc, NativeSymSection, NativeSymbol, SectionFamily, init_table,
    is_c_identifier, is_init_fini,
};
use super::{EH_FRAME, ElfTpoffTarget, InitTarget, Link, STV_DEFAULT, STV_PROTECTED, String, Vec};
use crate::hash::{HashMap, HashSet};

/// What each section reaches.
#[derive(Default)]
struct Edges {
    of: HashMap<u32, Vec<u32>>,
    seen: HashSet<(u32, u32)>,
}

impl Edges {
    fn add(&mut self, from: u32, to: impl Iterator<Item = u32>) {
        for t in to {
            if t != from && self.seen.insert((from, t)) {
                self.of.entry(from).or_default().push(t);
            }
        }
    }
}

/// The input sections of a link as one numbering.
struct Graph<'a> {
    objs: &'a [NativeObject],
    /// The number of each unit's first section.
    first: Vec<u32>,
    /// Each unit's sections that hold bytes, by family and offset.
    placed: Vec<Vec<(u8, u64, u32)>>,
    /// The section that defines each global name.
    defined: HashMap<&'a str, u32>,
    /// The sections that `__start_` and `__stop_` of their name bound.
    bounded: HashMap<&'a str, Vec<u32>>,
}

impl<'a> Graph<'a> {
    fn new(objs: &'a [NativeObject], dropped: &HashSet<(usize, u32)>) -> Graph<'a> {
        let mut g = Graph {
            objs,
            first: Vec::new(),
            placed: Vec::new(),
            defined: HashMap::default(),
            bounded: HashMap::default(),
        };
        let mut next = 0u32;
        let mut weak = HashMap::default();
        for (i, o) in objs.iter().enumerate() {
            g.first.push(next);
            let mut placed = Vec::new();
            for (k, s) in (0u32..).zip(&o.sections) {
                if s.size > 0 {
                    placed.push((s.family as u8, s.offset, k));
                }
                if is_c_identifier(&s.name) {
                    g.bounded.entry(&s.name).or_default().push(next + k);
                }
            }
            placed.sort_unstable();
            g.placed.push(placed);
            for s in o
                .symbols
                .iter()
                .filter(|s| s.binding != 0 && !s.name.is_empty())
            {
                if let Some(k) = s.input_section.filter(|&k| !dropped.contains(&(i, k))) {
                    let table = if s.binding == 2 {
                        &mut weak
                    } else {
                        &mut g.defined
                    };
                    table.entry(s.name.as_str()).or_insert(next + k);
                }
            }
            next += o.sections.len() as u32;
        }
        for (name, n) in weak {
            g.defined.entry(name).or_insert(n);
        }
        g
    }

    /// The section of `unit` that holds `offset` of its `family` blob.
    fn holder(&self, unit: usize, family: SectionFamily, offset: u64) -> Option<u32> {
        let placed = &self.placed[unit];
        let after = placed.partition_point(|&(f, at, _)| (f, at) <= (family as u8, offset));
        let &(f, _, k) = placed.get(after.checked_sub(1)?)?;
        (f == family as u8).then(|| self.first[unit] + k)
    }

    fn named(&self, name: &str) -> &[u32] {
        let bound = || {
            let of = (name.strip_prefix("__start_")).or_else(|| name.strip_prefix("__stop_"));
            of.and_then(|n| self.bounded.get(n))
        };
        match self.defined.get(name) {
            Some(n) => core::slice::from_ref(n),
            None => bound().map_or(&[], Vec::as_slice),
        }
    }

    /// The sections a reference of `unit` to `sym` reaches: its own, or for a
    /// name that another unit's definition can supply, the one that the link
    /// takes.
    fn reached(&self, unit: usize, sym: &NativeSymbol) -> impl Iterator<Item = u32> + '_ {
        let (own, named) = match sym.input_section {
            Some(k) if sym.binding == 0 || !self.defined.contains_key(sym.name.as_str()) => {
                (Some(self.first[unit] + k), &[][..])
            }
            _ => (None, self.named(&sym.name)),
        };
        own.into_iter().chain(named.iter().copied())
    }

    /// What the relocations and the thread-local notes of `unit` reach.
    fn add_unit(&self, unit: usize, unwind: &HashSet<u32>, edges: &mut Edges) {
        let o = &self.objs[unit];
        let streams = [
            (&o.text_relocs, SectionFamily::Text),
            (&o.relro_relocs, SectionFamily::RelRo),
            (&o.data_relocs, SectionFamily::Data),
            (&o.tls_relocs, SectionFamily::Tdata),
        ];
        for (relocs, family) in streams {
            for r in relocs {
                let (Some(from), Some(sym)) = (
                    self.holder(unit, family, r.offset),
                    o.symbols.get(r.sym_idx),
                ) else {
                    continue;
                };
                if !unwind.contains(&from) {
                    edges.add(from, self.reached(unit, sym));
                }
            }
        }
        for (at, target) in &o.elf_tpoff_fixups {
            let (own, named) = match target {
                ElfTpoffTarget::Extern(name) => (None, self.named(name)),
                &ElfTpoffTarget::Local(off) => {
                    let family = match (off as usize) < o.tls_data.len() {
                        true => SectionFamily::Tdata,
                        false => SectionFamily::Tbss,
                    };
                    (self.holder(unit, family, off), &[][..])
                }
            };
            if let Some(from) = self.holder(unit, SectionFamily::Text, *at) {
                edges.add(from, own.into_iter().chain(named.iter().copied()));
            }
        }
    }

    /// An unwind table names every function it describes and reaches none of
    /// them: a function reaches what its entry names beside it, which is its
    /// language-specific data and the personality routine. `false` for a
    /// table that does not parse.
    fn add_unwind(&self, unit: usize, k: u32, edges: &mut Edges) -> bool {
        let o = &self.objs[unit];
        let s = &o.sections[k as usize];
        let (blob, relocs) = match s.family {
            SectionFamily::RelRo => (&o.relro, &o.relro_relocs),
            SectionFamily::Data => (&o.data, &o.data_relocs),
            _ => return false,
        };
        let bytes = blob.get(s.offset as usize..(s.offset + s.size) as usize);
        let Some(Ok(entries)) = bytes.map(crate::badc_backend::object::eh_frame::entries) else {
            return false;
        };
        let mut within: Vec<&NativeReloc> = (relocs.iter())
            .filter(|r| r.offset >= s.offset && r.offset < s.offset + s.size)
            .collect();
        within.sort_unstable_by_key(|r| r.offset);
        let reached = |from: usize, to: usize| -> Vec<u32> {
            let at = |off: usize| within.partition_point(|r| r.offset < s.offset + off as u64);
            (within[at(from)..at(to)].iter())
                .filter_map(|r| o.symbols.get(r.sym_idx))
                .flat_map(|sym| self.reached(unit, sym))
                .collect()
        };
        let cies: HashMap<usize, Vec<u32>> = (entries.iter())
            .filter(|e| e.cie.is_none())
            .map(|e| (e.off, reached(e.off, e.off + e.len)))
            .collect();
        for e in &entries {
            let Some(cie) = e.cie else { continue };
            let data = reached(e.off + 9, e.off + e.len);
            for from in reached(e.off, e.off + 9) {
                edges.add(
                    from,
                    data.iter()
                        .chain(cies.get(&cie).into_iter().flatten())
                        .copied(),
                );
            }
        }
        true
    }
}

impl<'a> Link<'a> {
    /// Drop the sections that neither a root nor a section in the image
    /// reaches. Roots are `names`, the definitions that the image exports or
    /// that a shared library of the link names, the initialization tables and
    /// code, notes, and `SHF_GNU_RETAIN` sections.
    pub(super) fn collect_garbage(&mut self, names: &[String]) {
        let objs = self.objs;
        let g = Graph::new(objs, &self.comdats.dropped);
        let mut edges = Edges::default();
        let mut roots: Vec<u32> = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            let mut unwind = HashSet::default();
            for (k, s) in (0u32..).zip(&o.sections) {
                let n = g.first[i] + k;
                let table = s.name == EH_FRAME;
                if table && g.add_unwind(i, k, &mut edges) {
                    unwind.insert(n);
                }
                let kept = table
                    || s.retain
                    || s.name.starts_with(".note")
                    || init_table(&s.name).is_some()
                    || is_init_fini(&s.name);
                roots.extend(kept.then_some(n));
            }
            g.add_unit(i, &unwind, &mut edges);
        }
        for name in names {
            roots.extend_from_slice(g.named(name));
        }
        for (i, o) in objs.iter().enumerate() {
            for f in &o.init_funcs {
                match &f.target {
                    _ if f.comdat.is_some_and(|c| self.comdats.lost(i, c)) => {}
                    &InitTarget::Text(at) => roots.extend(g.holder(i, SectionFamily::Text, at)),
                    InitTarget::Named(name) => roots.extend_from_slice(g.named(name)),
                }
            }
            for name in &o.exports {
                roots.extend_from_slice(g.named(name));
            }
            for s in o.symbols.iter().filter(|s| s.binding != 0) {
                let all = match s.section {
                    NativeSymSection::Text => self.export_all,
                    _ => self.export_data,
                };
                if all && matches!(s.visibility, STV_DEFAULT | STV_PROTECTED) {
                    roots.extend_from_slice(g.named(&s.name));
                }
            }
        }
        for l in self.shared_libs {
            let named = (l.exports.iter())
                .chain(&l.data_exports)
                .chain(&l.references);
            for n in named.filter_map(|n| g.defined.get(n.as_str())) {
                roots.push(*n);
            }
        }
        let mut live: HashSet<u32> = HashSet::default();
        while let Some(n) = roots.pop() {
            if live.insert(n) {
                roots.extend(edges.of.get(&n).into_iter().flatten());
            }
        }
        let dead = (objs.iter().enumerate()).flat_map(|(i, o)| {
            let (first, live) = (g.first[i], &live);
            (0..o.sections.len() as u32)
                .filter(move |k| !live.contains(&(first + k)))
                .map(move |k| (i, k))
        });
        self.comdats.drop_sections(objs, dead);
    }
}
