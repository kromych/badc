//! One reader of little-endian ELF relocatable objects (ET_REL) of either
//! class: the header, every section header, the symbol table with its
//! extended section indices, the relocation tables and the section groups,
//! each checked here once. A link path builds its own view on the result
//! and keeps or drops sections by its own rule.

use crate::badc_backend::linker::link_err;
use crate::badc_backend::linker::object::{
    Elf32Ehdr, Elf32Rel, Elf32Rela, Elf32Shdr, Elf32Sym, Elf64Ehdr, Elf64Rel, Elf64Shdr, ElfClass,
    elf_reloc_desc, elf_reloc_field_width, implicit_addend, read_struct, section_align_fault,
};
use crate::badc_backend::object::elf_abi::{
    SHN_XINDEX, SHT_GROUP, SHT_NOBITS, SHT_REL, SHT_RELA, SHT_STRTAB, SHT_SYMTAB, SHT_SYMTAB_SHNDX,
};
use crate::badc_backend::object::elf_class::{Elf64Rela, Elf64Sym, R_NONE};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const MODULE: &str = "linker::elf_rel";

/// A section header with its name resolved. `offset` and `size` lie in the
/// file for a section other than `SHT_NOBITS`.
#[derive(Debug, Clone)]
pub(crate) struct RelSection {
    pub name: String,
    pub sh_type: u32,
    pub flags: u64,
    pub offset: usize,
    pub size: u64,
    pub link: u32,
    pub addralign: u64,
    pub entsize: u64,
}

/// A symbol-table entry. `shndx` is the section index, the extension
/// table's word for an `SHN_XINDEX` entry, which `extended` records.
#[derive(Debug, Clone)]
pub(crate) struct RelSymbol {
    pub name: String,
    pub info: u8,
    pub other: u8,
    pub shndx: u32,
    pub extended: bool,
    pub value: u64,
    pub size: u64,
}

/// A relocation in RELA form: an `SHT_REL` entry's addend is read out of
/// the field it relocates.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RelReloc {
    pub offset: u64,
    /// Index into [`ElfRel::symbols`], 0 for none.
    pub sym: u32,
    pub rtype: u32,
    pub addend: i64,
}

/// An `SHT_GROUP` section: its flag word, the name of its signature symbol
/// and the section indices of its members.
#[derive(Debug, Clone)]
pub(crate) struct RelGroup {
    pub flags: u32,
    pub signature: String,
    pub members: Vec<u32>,
}

/// A relocatable object as the file states it, by section index.
#[derive(Debug, Clone)]
pub(crate) struct ElfRel {
    pub class: ElfClass,
    pub machine: u16,
    pub osabi: u8,
    pub abiversion: u8,
    pub flags: u32,
    /// Every section header, index 0 the null one.
    pub sections: Vec<RelSection>,
    /// The same headers as the file states them, in the ELF64 layout.
    pub headers: Vec<Elf64Shdr>,
    pub shstrndx: u32,
    /// The `SHT_SYMTAB` section and the string table it names.
    pub symtab: Option<(u32, u32)>,
    pub symbols: Vec<RelSymbol>,
    /// Per relocation section, in header order: its own index, the section
    /// it relocates (`sh_info`) and its entries.
    pub relocs: Vec<(u32, u32, Vec<RelReloc>)>,
    pub groups: Vec<RelGroup>,
}

/// `what`, after the input's name when there is one.
fn at(source: &str, what: &str) -> String {
    if source.is_empty() {
        String::from(what)
    } else {
        format!("{source}: {what}")
    }
}

fn malformed(source: &str, what: &str) -> C5Error {
    link_err(Code::MALFORMED_INPUT, MODULE, &at(source, what))
}

impl ElfRel {
    /// The file bytes of section `i`, empty for `SHT_NOBITS`.
    pub(crate) fn bytes_of<'a>(&self, bytes: &'a [u8], i: usize) -> &'a [u8] {
        let s = &self.sections[i];
        if s.sh_type == SHT_NOBITS {
            &[]
        } else {
            &bytes[s.offset..s.offset + s.size as usize]
        }
    }
}

/// The NUL-terminated string at `off` of a string table.
fn string_at(table: &[u8], off: usize, source: &str) -> Result<String, C5Error> {
    let end = table
        .get(off..)
        .and_then(|t| t.iter().position(|&b| b == 0))
        .ok_or_else(|| malformed(source, "string-table offset past its table"))?;
    Ok(String::from_utf8_lossy(&table[off..off + end]).into_owned())
}

/// Read `bytes` as a little-endian ET_REL object.
pub(crate) fn read(source: &str, bytes: &[u8]) -> Result<ElfRel, C5Error> {
    if bytes.len() < 4 || &bytes[0..4] != b"\x7fELF" {
        return Err(malformed(
            source,
            "not an ELF object (missing 0x7F ELF magic)",
        ));
    }
    let need = if bytes.get(4) == Some(&1) { 52 } else { 64 };
    if bytes.len() < need {
        return Err(malformed(
            source,
            &format!(
                "ELF object truncated: have {} bytes, need at least {need} for the header",
                bytes.len()
            ),
        ));
    }
    let Some(class) = ElfClass::from_ei_class(bytes[4]).filter(|_| bytes[5] == 1) else {
        return Err(malformed(source, "not a little-endian ELF object"));
    };
    let ehdr: Elf64Ehdr = match class {
        ElfClass::Elf32 => read_struct::<Elf32Ehdr>(bytes, 0)?.into(),
        ElfClass::Elf64 => read_struct::<Elf64Ehdr>(bytes, 0)?,
    };
    if ehdr.e_type != 1 {
        return Err(malformed(
            source,
            &format!("not a relocatable object (e_type {})", ehdr.e_type),
        ));
    }
    let shdr_size = class.shdr_size() as usize;
    let shoff = ehdr.e_shoff as usize;
    if ehdr.e_shentsize as usize != shdr_size && (ehdr.e_shnum != 0 || shoff != 0) {
        return Err(malformed(
            source,
            &format!(
                "section header entry size {} != {shdr_size}",
                ehdr.e_shentsize
            ),
        ));
    }
    let read_shdr = |off: usize| -> Result<Elf64Shdr, C5Error> {
        match class {
            ElfClass::Elf32 => read_struct::<Elf32Shdr>(bytes, off).map(Into::into),
            ElfClass::Elf64 => read_struct::<Elf64Shdr>(bytes, off),
        }
    };
    let mut shnum = ehdr.e_shnum as usize;
    // Extended section count: e_shnum 0 stores the real count in section
    // header 0's sh_size.
    if shnum == 0 && shoff != 0 {
        shnum = read_shdr(shoff)?.sh_size as usize;
    }
    // The table lies in the file, so a count it cannot hold allocates nothing.
    let table = shnum.checked_mul(shdr_size);
    if (table.and_then(|n| n.checked_add(shoff))).is_none_or(|end| end > bytes.len()) {
        return Err(malformed(
            source,
            "section header table runs past end of file",
        ));
    }
    let mut shdrs: Vec<Elf64Shdr> = Vec::with_capacity(shnum);
    for i in 0..shnum {
        let sh = read_shdr(shoff + i * shdr_size)?;
        if let Some((code, text)) = section_align_fault(i, sh.sh_addralign) {
            return Err(link_err(code, MODULE, &at(source, &text)));
        }
        let end = (sh.sh_offset as usize).checked_add(sh.sh_size as usize);
        if i > 0 && sh.sh_type != SHT_NOBITS && end.is_none_or(|e| e > bytes.len()) {
            return Err(malformed(
                source,
                &format!("section {i} extends past end of file"),
            ));
        }
        shdrs.push(sh);
    }
    let mut shstrndx = ehdr.e_shstrndx as usize;
    if shstrndx == SHN_XINDEX as usize {
        shstrndx = shdrs.first().map_or(0, |sh| sh.sh_link) as usize;
    }
    let Some(shstr_sh) = shdrs.get(shstrndx).filter(|_| shstrndx != 0) else {
        return Err(malformed(source, "e_shstrndx out of range"));
    };
    if shstr_sh.sh_type != SHT_STRTAB {
        return Err(malformed(
            source,
            "the section-name table is not SHT_STRTAB",
        ));
    }
    let slice = |sh: &Elf64Shdr| -> &[u8] {
        if sh.sh_type == SHT_NOBITS {
            &[]
        } else {
            &bytes[sh.sh_offset as usize..sh.sh_offset as usize + sh.sh_size as usize]
        }
    };
    let shstr = slice(shstr_sh);
    let mut sections: Vec<RelSection> = Vec::with_capacity(shnum);
    for sh in &shdrs {
        sections.push(RelSection {
            name: string_at(shstr, sh.sh_name as usize, source)?,
            sh_type: sh.sh_type,
            flags: sh.sh_flags,
            offset: sh.sh_offset as usize,
            size: sh.sh_size,
            link: sh.sh_link,
            addralign: sh.sh_addralign,
            entsize: sh.sh_entsize,
        });
    }

    // The symbol table: at most one, with the string table it names and
    // an extension table for SHN_XINDEX entries.
    let mut symtab: Option<(u32, u32)> = None;
    let mut ext: &[u8] = &[];
    for (i, sh) in shdrs.iter().enumerate() {
        if sh.sh_type == SHT_SYMTAB_SHNDX {
            ext = slice(sh);
        }
        if sh.sh_type == SHT_SYMTAB {
            if symtab.is_some() {
                return Err(malformed(source, "more than one SHT_SYMTAB"));
            }
            if sh.sh_link as usize >= shnum || sh.sh_link == 0 {
                return Err(malformed(source, ".symtab sh_link out of range"));
            }
            if shdrs[sh.sh_link as usize].sh_type != SHT_STRTAB {
                return Err(malformed(
                    source,
                    ".symtab's linked .strtab section is not SHT_STRTAB",
                ));
            }
            if sh.sh_entsize != class.sym_size() {
                return Err(malformed(source, ".symtab entry size mismatch"));
            }
            symtab = Some((i as u32, sh.sh_link));
        }
    }
    let mut symbols: Vec<RelSymbol> = Vec::new();
    if let Some((si, li)) = symtab {
        let raw = slice(&shdrs[si as usize]);
        let strtab = slice(&shdrs[li as usize]);
        let sym_size = class.sym_size() as usize;
        let count = raw.len() / sym_size;
        symbols.reserve(count);
        for k in 0..count {
            let sym: Elf64Sym = match class {
                ElfClass::Elf32 => {
                    let s: Elf32Sym = read_struct(raw, k * sym_size)?;
                    Elf64Sym {
                        st_name: s.st_name,
                        st_info: s.st_info,
                        st_other: s.st_other,
                        st_shndx: s.st_shndx,
                        st_value: s.st_value as u64,
                        st_size: s.st_size as u64,
                    }
                }
                ElfClass::Elf64 => read_struct(raw, k * sym_size)?,
            };
            let extended = sym.st_shndx == SHN_XINDEX;
            let shndx = if extended {
                let Some(w) = ext.get(k * 4..k * 4 + 4) else {
                    return Err(malformed(
                        source,
                        &format!("SHN_XINDEX symbol {k} past the SHT_SYMTAB_SHNDX table"),
                    ));
                };
                u32::from_le_bytes(w.try_into().unwrap())
            } else {
                sym.st_shndx as u32
            };
            symbols.push(RelSymbol {
                name: if sym.st_name == 0 {
                    String::new()
                } else {
                    string_at(strtab, sym.st_name as usize, source)?
                },
                info: sym.st_info,
                other: sym.st_other,
                shndx,
                extended,
                value: sym.st_value,
                size: sym.st_size,
            });
        }
    }

    // Relocation tables. An `SHT_REL` entry keeps its addend in the field
    // it relocates, so it is read out of the target's bytes and the entry
    // becomes RELA-shaped.
    let mut relocs: Vec<(u32, u32, Vec<RelReloc>)> = Vec::new();
    for (i, sh) in shdrs.iter().enumerate() {
        let rel = match sh.sh_type {
            SHT_RELA => false,
            SHT_REL => true,
            _ => continue,
        };
        let ent = if rel {
            class.rel_size()
        } else {
            class.rela_size()
        };
        if sh.sh_entsize != ent {
            let kind = if rel { "SHT_REL" } else { "SHT_RELA" };
            return Err(malformed(source, &format!("{kind} entry size mismatch")));
        }
        let Some(target) = shdrs.get(sh.sh_info as usize) else {
            return Err(malformed(source, "relocation section names no section"));
        };
        let raw = slice(sh);
        let ent = ent as usize;
        let mut list: Vec<RelReloc> = Vec::with_capacity(raw.len() / ent);
        for k in 0..raw.len() / ent {
            let (r_offset, r_info, r_addend) = match (class, rel) {
                (ElfClass::Elf32, true) => {
                    let re: Elf32Rel = read_struct(raw, k * ent)?;
                    (re.r_offset as u64, re.r_info as u64, 0)
                }
                (ElfClass::Elf32, false) => {
                    let re: Elf32Rela = read_struct(raw, k * ent)?;
                    (re.r_offset as u64, re.r_info as u64, re.r_addend as i64)
                }
                (ElfClass::Elf64, true) => {
                    let re: Elf64Rel = read_struct(raw, k * ent)?;
                    (re.r_offset, re.r_info, 0)
                }
                (ElfClass::Elf64, false) => {
                    let re: Elf64Rela = read_struct(raw, k * ent)?;
                    (re.r_offset, re.r_info, re.r_addend)
                }
            };
            let rtype = class.reloc_type(r_info);
            let name = &sections[sh.sh_info as usize].name;
            // The index is one of the symbol table's, 0 standing for none.
            let sym = class.reloc_sym(r_info);
            if sym as usize >= symbols.len().max(1) {
                return Err(malformed(
                    source,
                    &format!(
                        "relocation {k} of `{name}' names symbol {sym}; the symbol table \
                         has {} entries",
                        symbols.len()
                    ),
                ));
            }
            let addend = if rel {
                let field = (slice(target), target.sh_type, name.as_str());
                rel_addend(field, ehdr.e_machine, rtype, r_offset, source)?
            } else {
                r_addend
            };
            list.push(RelReloc {
                offset: r_offset,
                sym,
                rtype,
                addend,
            });
        }
        relocs.push((i as u32, sh.sh_info, list));
    }

    // Section groups: a flag word, then member section indices.
    let mut groups: Vec<RelGroup> = Vec::new();
    for sh in &shdrs {
        if sh.sh_type != SHT_GROUP {
            continue;
        }
        let raw = slice(sh);
        if raw.len() < 4 || !raw.len().is_multiple_of(4) {
            return Err(malformed(source, "malformed SHT_GROUP body"));
        }
        let words: Vec<u32> = (raw.as_chunks::<4>().0.iter())
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        groups.push(RelGroup {
            flags: words[0],
            signature: (symbols.get(sh.sh_info as usize))
                .map(|s| s.name.clone())
                .unwrap_or_default(),
            members: words[1..].to_vec(),
        });
    }

    Ok(ElfRel {
        class,
        machine: ehdr.e_machine,
        osabi: ehdr.e_ident[7],
        abiversion: ehdr.e_ident[8],
        flags: ehdr.e_flags,
        sections,
        headers: shdrs,
        shstrndx: shstrndx as u32,
        symtab,
        symbols,
        relocs,
        groups,
    })
}

/// The addend an `SHT_REL` entry keeps in the field it relocates, in the
/// section `(bytes, type, name)`. A type that touches no field (`R_*_NONE`)
/// has none; one whose field is no plain little-endian integer, as aarch64's
/// instruction forms, has none to read.
fn rel_addend(
    (target, target_type, name): (&[u8], u32, &str),
    machine: u16,
    rtype: u32,
    offset: u64,
    source: &str,
) -> Result<i64, C5Error> {
    if rtype == R_NONE {
        return Ok(0);
    }
    let Some(width) = elf_reloc_field_width(machine, rtype) else {
        return Err(link_err(
            Code::RELOCATION,
            MODULE,
            &at(
                source,
                &format!(
                    "{} in `{name}' has no implicit-addend field",
                    elf_reloc_desc(machine, rtype)
                ),
            ),
        ));
    };
    let end = offset.checked_add(width as u64);
    if target_type == SHT_NOBITS || end.is_none_or(|end| end > target.len() as u64) {
        return Err(link_err(
            Code::RELOCATION,
            MODULE,
            &at(
                source,
                &format!("relocation offset 0x{offset:x} outside `{name}'"),
            ),
        ));
    }
    Ok(implicit_addend(
        &target[offset as usize..offset as usize + width as usize],
    ))
}
