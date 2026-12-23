//! ET_REL inputs read at full fidelity: every section with its bytes,
//! flags and relocations.

use crate::badc_backend::linker::object::ElfClass;
use crate::badc_codegen::error::C5Error;
use crate::hash::HashMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    SHF_EXCLUDE, SHN_UNDEF, SHT_GROUP, SHT_LLVM_ADDRSIG, SHT_LLVM_DEPENDENT_LIBRARIES, SHT_NOBITS,
    SHT_REL, SHT_RELA, SHT_STRTAB, SHT_SYMTAB, SHT_SYMTAB_SHNDX, STB_GLOBAL, STB_LOCAL,
};

/// One relocation, as read from a `.rela.<sec>` table.
#[derive(Debug, Clone, Copy)]
pub struct RawReloc {
    pub offset: u64,
    pub sym: u32,
    pub rtype: u32,
    pub addend: i64,
}

/// One symbol table entry, verbatim.
#[derive(Debug, Clone)]
pub struct RawSym {
    pub name: String,
    pub info: u8,
    pub other: u8,
    pub shndx: u32,
    pub value: u64,
    pub size: u64,
}

impl RawSym {
    pub(super) fn binding(&self) -> u8 {
        self.info >> 4
    }
    pub(super) fn kind(&self) -> u8 {
        self.info & 0xf
    }
}

/// One input section with its own identity preserved.
#[derive(Debug, Clone)]
pub struct RawSection {
    pub name: String,
    pub shtype: u32,
    pub flags: u64,
    pub addralign: u64,
    pub entsize: u64,
    /// Byte range within the owning object's file image; empty for
    /// SHT_NOBITS.
    pub data_off: usize,
    pub size: u64,
    pub relocs: Vec<RawReloc>,
    pub orig_shndx: u32,
    /// `sh_link`: for an `SHF_LINK_ORDER` section, the section whose
    /// output placement orders this one.
    pub link: u32,
}

/// One `SHT_GROUP` section: the flag word, the signature symbol's
/// name, and the members that survived the section filter.
#[derive(Debug, Clone)]
pub struct RawGroup {
    pub flags: u32,
    pub signature: String,
    /// Members as indices into [`LdsObject::sections`].
    pub members: Vec<usize>,
}

/// One ET_REL input at full fidelity.
pub struct LdsObject {
    pub source: String,
    pub bytes: Vec<u8>,
    pub machine: u16,
    pub class: ElfClass,
    pub sections: Vec<RawSection>,
    pub symbols: Vec<RawSym>,
    pub groups: Vec<RawGroup>,
    /// Original section header index -> `sections` index.
    pub shndx_map: HashMap<u32, usize>,
}

impl LdsObject {
    /// The name a diagnostic gives symbol `i`: its own, or for a section
    /// symbol, which has none, its section's.
    pub(super) fn symbol_name(&self, i: usize) -> String {
        let sym = &self.symbols[i];
        if !sym.name.is_empty() || sym.kind() != super::STT_SECTION {
            return sym.name.clone();
        }
        match self.shndx_map.get(&sym.shndx) {
            Some(&k) => self.sections[k].name.clone(),
            None => format!("section symbol {}", sym.shndx),
        }
    }

    /// The global and weak names this object defines.
    pub fn defined_globals(&self) -> impl Iterator<Item = &str> {
        (self.symbols.iter())
            .filter(|s| {
                s.binding() != STB_LOCAL && s.shndx != u32::from(SHN_UNDEF) && !s.name.is_empty()
            })
            .map(|s| s.name.as_str())
    }

    /// The names this object references and does not define, but for its
    /// weak references, which pull no archive member (gABI, Symbol Table).
    pub fn strong_undefs(&self) -> impl Iterator<Item = &str> {
        (self.symbols.iter())
            .filter(|s| {
                s.binding() == STB_GLOBAL && s.shndx == u32::from(SHN_UNDEF) && !s.name.is_empty()
            })
            .map(|s| s.name.as_str())
    }

    pub(super) fn section_data(&self, s: &RawSection) -> &[u8] {
        if s.shtype == SHT_NOBITS {
            return &[];
        }
        &self.bytes[s.data_off..s.data_off + s.size as usize]
    }
}

/// Parse a little-endian ET_REL object of either ELF class preserving
/// every section. Symbol/string/reloc/group tables are consumed into
/// structured form; addrsig metadata is dropped.
pub fn parse_lds_object(source: &str, bytes: Vec<u8>) -> Result<LdsObject, C5Error> {
    let o = crate::badc_backend::linker::elf_rel::read(source, &bytes)?;
    // Content sections. Metadata section types are consumed or dropped,
    // never placed.
    let mut sections: Vec<RawSection> = Vec::new();
    let mut shndx_map: HashMap<u32, usize> = HashMap::default();
    for (i, sh) in o.sections.iter().enumerate().skip(1) {
        match sh.sh_type {
            SHT_SYMTAB
            | SHT_STRTAB
            | SHT_RELA
            | SHT_REL
            | SHT_GROUP
            | SHT_SYMTAB_SHNDX
            | SHT_LLVM_ADDRSIG
            | SHT_LLVM_DEPENDENT_LIBRARIES => continue,
            _ => {}
        }
        // SHF_EXCLUDE keeps a section out of a final link whatever its
        // other flags say, and a script naming the section does not
        // bring it back. Relocatable output reads inputs through
        // `parse_et_rel`, which keeps them.
        if sh.flags & SHF_EXCLUDE != 0 {
            continue;
        }
        shndx_map.insert(i as u32, sections.len());
        sections.push(RawSection {
            name: sh.name.clone(),
            shtype: sh.sh_type,
            flags: sh.flags,
            addralign: sh.addralign.max(1),
            entsize: sh.entsize,
            data_off: if sh.sh_type == SHT_NOBITS {
                0
            } else {
                sh.offset
            },
            size: sh.size,
            relocs: Vec::new(),
            orig_shndx: i as u32,
            link: sh.link,
        });
    }
    let symbols: Vec<RawSym> = (o.symbols.iter())
        .map(|s| RawSym {
            name: s.name.clone(),
            info: s.info,
            other: s.other,
            shndx: s.shndx,
            value: s.value,
            size: s.size,
        })
        .collect();
    for (_, target, list) in &o.relocs {
        let Some(&t) = shndx_map.get(target) else {
            continue;
        };
        sections[t].relocs.extend(list.iter().map(|r| RawReloc {
            offset: r.offset,
            sym: r.sym,
            rtype: r.rtype,
            addend: r.addend,
        }));
    }
    // Entries naming a section the filter above dropped (a group's own
    // relocation table) have no member.
    let groups: Vec<RawGroup> = (o.groups.iter())
        .map(|g| RawGroup {
            flags: g.flags,
            signature: g.signature.clone(),
            members: g
                .members
                .iter()
                .filter_map(|m| shndx_map.get(m).copied())
                .collect(),
        })
        .collect();
    Ok(LdsObject {
        source: source.to_string(),
        machine: o.machine,
        class: o.class,
        bytes,
        sections,
        symbols,
        groups,
        shndx_map,
    })
}
