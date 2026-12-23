//! PE/COFF relocatable reader, producing the [`NativeObject`] the ELF and
//! Mach-O readers do. Sections classify by their characteristics (PE/COFF
//! specification 3.1); relocations translate to the ELF psABI types, an
//! image-relative address to [`R_PE_ADDR32NB`], a thread-local `SECREL` to
//! its local-exec offset in the TEB block `_tls_index` selects.

use crate::c5::object::elf_abi::{
    STB_GLOBAL, STB_LOCAL, STB_WEAK, STT_FUNC, STT_NOTYPE, STT_OBJECT,
};

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::link_err;
use super::object::{
    Comdat, ExportAlias, InitTable, InitTarget, InputSection, NativeInitFunc, NativeMachine,
    NativeObject, NativeReloc, NativeSymSection, NativeSymbol, PeUnwindData, PeUnwindEntry,
    SectionFamily, SymRef, grouped_by_name,
};
use crate::c5::diag::Code;
use crate::c5::error::C5Error;
use crate::c5::object::elf_reloc_types::{
    R_AARCH64_ABS32, R_AARCH64_ABS64, R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_PREL_LO21,
    R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26, R_AARCH64_CONDBR19, R_AARCH64_JUMP26,
    R_AARCH64_LD_PREL_LO19, R_AARCH64_PREL32, R_AARCH64_TLSLE_ADD_TPREL_HI12,
    R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, R_AARCH64_TSTBR14, R_PE_ADDR32NB, R_X86_64_32, R_X86_64_64,
    R_X86_64_PC32, R_X86_64_TPOFF32, aarch64_lo12_rtype,
};

const MODULE: &str = "linker::coff_object";

/// The PE format's machine-independent object, which links on any machine.
const IMAGE_FILE_MACHINE_UNKNOWN: u16 = 0;
const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
const IMAGE_FILE_MACHINE_ARM64: u16 = 0xAA64;
const IMAGE_FILE_MACHINE_ARM64EC: u16 = 0xA641;
const FILE_HEADER_SIZE: usize = 20;
const BIGOBJ_HEADER_SIZE: usize = 56;
/// `ANON_OBJECT_HEADER_BIGOBJ::ClassID`, the bigobj format's GUID.
const BIGOBJ_CLASS_ID: [u8; 16] = [
    0xC7, 0xA1, 0xBA, 0xD1, 0xEE, 0xBA, 0xA9, 0x4B, 0xAF, 0x20, 0xFA, 0xF6, 0x6A, 0xA4, 0xDC, 0xB8,
];
const SECTION_HEADER_SIZE: usize = 40;
const RELOCATION_SIZE: usize = 10;

const IMAGE_SCN_CNT_CODE: u32 = 0x20;
const IMAGE_SCN_CNT_INITIALIZED_DATA: u32 = 0x40;
const IMAGE_SCN_CNT_UNINITIALIZED_DATA: u32 = 0x80;
const IMAGE_SCN_LNK_INFO: u32 = 0x200;
const IMAGE_SCN_LNK_REMOVE: u32 = 0x800;
const IMAGE_SCN_LNK_COMDAT: u32 = 0x1000;
const IMAGE_SCN_LNK_NRELOC_OVFL: u32 = 0x0100_0000;
const IMAGE_SCN_MEM_DISCARDABLE: u32 = 0x0200_0000;
const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

const IMAGE_SYM_UNDEFINED: i32 = 0;
const IMAGE_SYM_ABSOLUTE: i32 = -1;
const IMAGE_SYM_DTYPE_FUNCTION: u16 = 2;
const IMAGE_SYM_CLASS_EXTERNAL: u8 = 2;
const IMAGE_SYM_CLASS_STATIC: u8 = 3;
const IMAGE_SYM_CLASS_LABEL: u8 = 6;
/// `.bf` / `.ef` / `.lf`: debug records.
const IMAGE_SYM_CLASS_FUNCTION: u8 = 101;
const IMAGE_SYM_CLASS_END_OF_FUNCTION: u8 = 0xFF;
const IMAGE_SYM_CLASS_FILE: u8 = 103;
const IMAGE_SYM_CLASS_SECTION: u8 = 104;
const IMAGE_SYM_CLASS_WEAK_EXTERNAL: u8 = 105;
const IMAGE_COMDAT_SELECT_ASSOCIATIVE: u8 = 5;
const IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY: u32 = 1;
const IMAGE_WEAK_EXTERN_SEARCH_ALIAS: u32 = 3;

const IMAGE_REL_AMD64_ABSOLUTE: u16 = 0x0;
const IMAGE_REL_AMD64_ADDR64: u16 = 0x1;
const IMAGE_REL_AMD64_ADDR32: u16 = 0x2;
const IMAGE_REL_AMD64_ADDR32NB: u16 = 0x3;
const IMAGE_REL_AMD64_REL32: u16 = 0x4;
const IMAGE_REL_AMD64_REL32_5: u16 = 0x9;
const IMAGE_REL_AMD64_SECREL: u16 = 0xB;

const IMAGE_REL_ARM64_ABSOLUTE: u16 = 0x0;
const IMAGE_REL_ARM64_ADDR32: u16 = 0x1;
const IMAGE_REL_ARM64_ADDR32NB: u16 = 0x2;
const IMAGE_REL_ARM64_BRANCH26: u16 = 0x3;
const IMAGE_REL_ARM64_PAGEBASE_REL21: u16 = 0x4;
const IMAGE_REL_ARM64_REL21: u16 = 0x5;
const IMAGE_REL_ARM64_PAGEOFFSET_12A: u16 = 0x6;
const IMAGE_REL_ARM64_PAGEOFFSET_12L: u16 = 0x7;
const IMAGE_REL_ARM64_SECREL_LOW12A: u16 = 0x9;
const IMAGE_REL_ARM64_SECREL_HIGH12A: u16 = 0xA;
const IMAGE_REL_ARM64_SECREL_LOW12L: u16 = 0xB;
const IMAGE_REL_ARM64_ADDR64: u16 = 0xE;
const IMAGE_REL_ARM64_BRANCH19: u16 = 0xF;
const IMAGE_REL_ARM64_BRANCH14: u16 = 0x10;
const IMAGE_REL_ARM64_REL32: u16 = 0x11;

fn bad(msg: &str) -> C5Error {
    link_err(Code::MALFORMED_INPUT, MODULE, msg)
}

fn unsupported(msg: &str) -> C5Error {
    link_err(Code::UNSUPPORTED, MODULE, msg)
}

fn u16le(bytes: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(off..off + 2)?.try_into().ok()?,
    ))
}

fn u32le(bytes: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(off..off + 4)?.try_into().ok()?,
    ))
}

fn need_u16(bytes: &[u8], off: usize, what: &str) -> Result<u16, C5Error> {
    u16le(bytes, off).ok_or_else(|| bad(&format!("{what} runs past end of file")))
}

fn need_u32(bytes: &[u8], off: usize, what: &str) -> Result<u32, C5Error> {
    u32le(bytes, off).ok_or_else(|| bad(&format!("{what} runs past end of file")))
}

/// The file layout the header describes.
struct Header<'a> {
    machine: u16,
    nsects: usize,
    sect_table: usize,
    symtab: usize,
    nsyms: usize,
    /// 18 bytes, or 20 in the bigobj form, whose section numbers are 32-bit.
    sym_size: usize,
    strtab: &'a [u8],
}

fn bigobj(bytes: &[u8]) -> bool {
    u16le(bytes, 0) == Some(0)
        && u16le(bytes, 2) == Some(0xFFFF)
        && u16le(bytes, 4).is_some_and(|v| v >= 2)
        && bytes.get(12..28) == Some(&BIGOBJ_CLASS_ID[..])
}

fn read_header(bytes: &[u8]) -> Result<Header<'_>, C5Error> {
    let (machine, nsects, sect_table, symtab, nsyms, sym_size) = if bigobj(bytes) {
        (
            need_u16(bytes, 6, "header")?,
            need_u32(bytes, 44, "header")? as usize,
            BIGOBJ_HEADER_SIZE,
            need_u32(bytes, 48, "header")? as usize,
            need_u32(bytes, 52, "header")? as usize,
            20,
        )
    } else {
        if need_u16(bytes, 16, "header")? != 0 {
            return Err(bad("COFF file has an optional header; an object has none"));
        }
        (
            need_u16(bytes, 0, "header")?,
            need_u16(bytes, 2, "header")? as usize,
            FILE_HEADER_SIZE,
            need_u32(bytes, 8, "header")? as usize,
            need_u32(bytes, 12, "header")? as usize,
            18,
        )
    };
    if nsects
        .checked_mul(SECTION_HEADER_SIZE)
        .and_then(|n| n.checked_add(sect_table))
        .is_none_or(|e| e > bytes.len())
    {
        return Err(bad("COFF section table runs past end of file"));
    }
    let syms_end = nsyms
        .checked_mul(sym_size)
        .and_then(|n| n.checked_add(symtab))
        .filter(|&e| e <= bytes.len())
        .ok_or_else(|| bad("COFF symbol table runs past end of file"))?;
    let strtab = if symtab == 0 {
        &[][..]
    } else {
        let len = need_u32(bytes, syms_end, "string table")? as usize;
        bytes
            .get(syms_end..syms_end.saturating_add(len.max(4)))
            .ok_or_else(|| bad("COFF string table runs past end of file"))?
    };
    Ok(Header {
        machine,
        nsects,
        sect_table,
        symtab,
        nsyms,
        sym_size,
        strtab,
    })
}

/// True when `bytes` is a COFF relocatable for a machine the reader names
/// (x86-64, arm64, any), in the regular or the bigobj form. An image and an
/// import-library member fail here.
pub fn is_coff_object(bytes: &[u8]) -> bool {
    let machine = if bigobj(bytes) {
        u16le(bytes, 6)
    } else if u16le(bytes, 2) == Some(0xFFFF) {
        None
    } else {
        u16le(bytes, 0)
    };
    matches!(
        machine,
        Some(IMAGE_FILE_MACHINE_UNKNOWN | IMAGE_FILE_MACHINE_AMD64 | IMAGE_FILE_MACHINE_ARM64)
    ) && read_header(bytes).is_ok()
}

/// Whether an ARM64X archive's member joins a native arm64 link: the
/// archive's `/` index lists its arm64 members, `/<ECSYMBOLS>/` the
/// ARM64EC and x64 ones an ARM64EC image takes.
pub fn is_arm64x_native_member(bytes: &[u8]) -> bool {
    let machine = match (bigobj(bytes), is_coff_import_member(bytes)) {
        (true, _) | (_, true) => u16le(bytes, 6),
        _ => u16le(bytes, 0),
    };
    !matches!(
        machine,
        Some(IMAGE_FILE_MACHINE_AMD64 | IMAGE_FILE_MACHINE_ARM64EC)
    )
}

fn cstr(table: &[u8], off: usize) -> Result<String, C5Error> {
    let rest = table
        .get(off..)
        .ok_or_else(|| bad("name offset past end of the string table"))?;
    let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
    core::str::from_utf8(&rest[..end])
        .map(str::to_string)
        .map_err(|_| bad("name is not UTF-8"))
}

/// An 8-byte name field: inline and NUL-padded, or, for a symbol, a string
/// table offset after four zero bytes.
fn short_name(field: &[u8], strtab: &[u8]) -> Result<String, C5Error> {
    if field[..4] == [0; 4] {
        return cstr(
            strtab,
            u32::from_le_bytes(field[4..8].try_into().unwrap()) as usize,
        );
    }
    cstr(field, 0)
}

/// A section name: inline, `/<decimal>` or `//<base64>` into the string table.
fn section_name(field: &[u8], strtab: &[u8]) -> Result<String, C5Error> {
    let inline = cstr(field, 0)?;
    let Some(rest) = inline.strip_prefix('/') else {
        return Ok(inline);
    };
    let off = if let Some(b64) = rest.strip_prefix('/') {
        b64.bytes().try_fold(0usize, |acc, c| {
            let d = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            acc.checked_mul(64)?.checked_add(d as usize)
        })
    } else {
        rest.parse::<usize>().ok()
    };
    cstr(
        strtab,
        off.ok_or_else(|| bad(&format!("section name `{inline}` is malformed")))?,
    )
}

const IMAGE_SCN_TYPE_NO_PAD: u32 = 0x8;

/// One section header, plus what the parse assigns it.
struct Sect {
    name: String,
    size: u32,
    raw_off: u32,
    reloc_off: u32,
    nrelocs: u32,
    flags: u32,
    family: SectionFamily,
    /// The table a `.ctors` / `.dtors` / `.CRT$X*` section feeds.
    init: Option<InitTable>,
    base: u64,
    record: Option<u32>,
}

impl Sect {
    /// The `IMAGE_SCN_ALIGN_*` field; without one the default is 16, and the
    /// legacy `IMAGE_SCN_TYPE_NO_PAD` asks for 1, as LLVM's COFF reader takes it.
    fn align(&self) -> u64 {
        if self.flags & IMAGE_SCN_TYPE_NO_PAD != 0 {
            return 1;
        }
        match (self.flags >> 20) & 0xF {
            0 => 16,
            n => 1 << (n - 1),
        }
    }

    fn content<'a>(&self, bytes: &'a [u8]) -> Result<&'a [u8], C5Error> {
        if self.flags & IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0 {
            return Ok(&[]);
        }
        let (off, size) = (self.raw_off as usize, self.size as usize);
        bytes.get(off..off.saturating_add(size)).ok_or_else(|| {
            bad(&format!(
                "section `{}` content runs past end of file",
                self.name
            ))
        })
    }
}

fn read_sections(bytes: &[u8], h: &Header) -> Result<Vec<Sect>, C5Error> {
    let mut out = Vec::with_capacity(h.nsects);
    for i in 0..h.nsects {
        let p = h.sect_table + i * SECTION_HEADER_SIZE;
        let flags = need_u32(bytes, p + 36, "section header")?;
        let mut reloc_off = need_u32(bytes, p + 24, "section header")?;
        let mut nrelocs = need_u16(bytes, p + 32, "section header")? as u32;
        // The count overflowed 16 bits: the first entry's address holds it.
        if flags & IMAGE_SCN_LNK_NRELOC_OVFL != 0 && nrelocs == 0xFFFF {
            nrelocs = need_u32(bytes, reloc_off as usize, "relocation count")?
                .checked_sub(1)
                .ok_or_else(|| bad("an overflowed relocation count is zero"))?;
            reloc_off += RELOCATION_SIZE as u32;
        }
        out.push(Sect {
            name: section_name(&bytes[p..p + 8], h.strtab)?,
            size: need_u32(bytes, p + 16, "section header")?,
            raw_off: need_u32(bytes, p + 20, "section header")?,
            reloc_off,
            nrelocs,
            flags,
            family: SectionFamily::Discard,
            init: None,
            base: 0,
            record: None,
        });
    }
    Ok(out)
}

/// The table of a constructor / destructor section: GNU's
/// `.ctors[.NNNNN]` / `.dtors[.NNNNN]`, whose suffix is 65535 minus the
/// priority, and the C runtime's `.CRT$X*`.
fn init_table(name: &str) -> Option<InitTable> {
    for (prefix, fini) in [(".ctors", false), (".dtors", true)] {
        if let Some(rest) = name.strip_prefix(prefix) {
            let priority = match rest {
                "" => None,
                _ => Some(65535u32.checked_sub(rest.strip_prefix('.')?.parse().ok()?)?),
            };
            return Some(match fini {
                true => InitTable::Fini(priority),
                false => InitTable::Init(priority),
            });
        }
    }
    super::object::crt_init_table(name)
}

/// `.pdata`, and gcc's `.pdata.<suffix>` beside `.text.<suffix>`.
fn is_pdata(name: &str) -> bool {
    name == ".pdata" || name.starts_with(".pdata$") || name.starts_with(".pdata.")
}

/// The `RUNTIME_FUNCTION`s of every kept `.pdata`: x86-64's begin, end and
/// `UNWIND_INFO`; arm64's begin and `.xdata` or, flagged in its low bits, a
/// packed word.
fn read_unwind(
    bytes: &[u8],
    machine: u16,
    sects: &[Sect],
    raw: &[Option<RawSym>],
) -> Result<Vec<PeUnwindEntry>, C5Error> {
    let mut out = Vec::new();
    for s in sects.iter().filter(|s| is_pdata(&s.name)) {
        let content = s.content(bytes)?;
        let mut at: BTreeMap<u32, SymRef> = BTreeMap::new();
        for k in 0..s.nrelocs as usize {
            let p = s.reloc_off as usize + k * RELOCATION_SIZE;
            let (off, sym, t) = (
                need_u32(bytes, p, "relocation")?,
                need_u32(bytes, p + 4, "relocation")? as usize,
                need_u16(bytes, p + 8, "relocation")?,
            );
            let nb = match machine {
                IMAGE_FILE_MACHINE_AMD64 => IMAGE_REL_AMD64_ADDR32NB,
                _ => IMAGE_REL_ARM64_ADDR32NB,
            };
            let stored = u32le(content, off as usize).ok_or_else(|| {
                bad(&format!(
                    "section `{}`: relocation past its content",
                    s.name
                ))
            })?;
            if t != nb || raw.get(sym).is_none_or(Option::is_none) {
                return Err(bad(&format!(
                    "section `{}` offset {off:#x}: a `.pdata` field takes an image-relative \
                     address of a symbol",
                    s.name
                )));
            }
            at.insert(off, (sym + 1, stored as i32 as i64));
        }
        let field = |off: u32| {
            at.get(&off).copied().ok_or_else(|| {
                bad(&format!(
                    "section `{}` offset {off:#x}: a `.pdata` field no relocation names",
                    s.name
                ))
            })
        };
        let size = if machine == IMAGE_FILE_MACHINE_AMD64 {
            12
        } else {
            8
        };
        for e in (0..content.len() as u32 / size).map(|i| i * size) {
            out.push(if size == 12 {
                PeUnwindEntry {
                    begin: field(e)?,
                    end: Some(field(e + 4)?),
                    data: PeUnwindData::Info(field(e + 8)?),
                }
            } else {
                let word = u32le(content, e as usize + 4).unwrap();
                PeUnwindEntry {
                    begin: field(e)?,
                    end: None,
                    data: if word & 3 != 0 {
                        PeUnwindData::Packed(word)
                    } else {
                        PeUnwindData::Info(field(e + 4)?)
                    },
                }
            });
        }
    }
    Ok(out)
}

/// cvtres's resource sections: `.rsrc$01` the directory tree, `.rsrc$02`
/// the data its entries reach through relocations.
fn is_rsrc(name: &str) -> bool {
    name.starts_with(".rsrc$")
}

/// A cvtres object's resources as compiled resource file records, rc.exe's
/// layout, which the image's `.rsrc` takes as it takes a `.res` input: the
/// `.rsrc$01` tree walked by type, name and language, each data entry's
/// bytes found through the relocation on its address field.
fn read_resources(
    bytes: &[u8],
    machine: u16,
    sects: &[Sect],
    raw: &[Option<RawSym>],
) -> Result<Vec<u8>, C5Error> {
    let Some(tree) = sects.iter().find(|s| s.name == ".rsrc$01") else {
        return Ok(Vec::new());
    };
    let content = tree.content(bytes)?;
    let nb = match machine {
        IMAGE_FILE_MACHINE_AMD64 => IMAGE_REL_AMD64_ADDR32NB,
        _ => IMAGE_REL_ARM64_ADDR32NB,
    };
    let mut data_at: BTreeMap<u32, &[u8]> = BTreeMap::new();
    for k in 0..tree.nrelocs as usize {
        let p = tree.reloc_off as usize + k * RELOCATION_SIZE;
        let (off, sym, t) = (
            need_u32(bytes, p, "relocation")?,
            need_u32(bytes, p + 4, "relocation")? as usize,
            need_u16(bytes, p + 8, "relocation")?,
        );
        let target = (raw.get(sym).and_then(Option::as_ref))
            .filter(|_| t == nb)
            .and_then(|r| {
                sects
                    .get(usize::try_from(r.section).ok()?.checked_sub(1)?)
                    .map(|s| (r, s))
            });
        let (Some((r, s)), Some(addend)) = (target, u32le(content, off as usize)) else {
            return Err(bad(&format!(
                "`.rsrc$01` offset {off:#x}: no resource data"
            )));
        };
        let size = need_u32(content, off as usize + 4, "resource data entry")? as usize;
        let start = (r.value + addend) as usize;
        let data = s.content(bytes)?.get(start..start + size);
        data_at.insert(
            off,
            data.ok_or_else(|| bad("resource data runs past its section"))?,
        );
    }
    let rd = |off: u32, what: &str| need_u32(content, off as usize, what);
    // The entries of the directory table at `dir`: name word, target word.
    let entries = |dir: u32| -> Result<Vec<(u32, u32)>, C5Error> {
        let named = need_u16(content, dir as usize + 12, "resource directory")?;
        let ids = need_u16(content, dir as usize + 14, "resource directory")?;
        (0..u32::from(named) + u32::from(ids))
            .map(|i| {
                Ok((
                    rd(dir + 16 + 8 * i, "entry")?,
                    rd(dir + 20 + 8 * i, "entry")?,
                ))
            })
            .collect()
    };
    // A type or name field of a record: an ordinal, or the entry's string.
    let key = |word: u32, out: &mut Vec<u8>| -> Result<(), C5Error> {
        if word & 0x8000_0000 == 0 {
            out.extend([0xff, 0xff]);
            out.extend((word as u16).to_le_bytes());
            return Ok(());
        }
        let at = (word & 0x7fff_ffff) as usize;
        let len = need_u16(content, at, "resource name")? as usize;
        let units = (content.get(at + 2..at + 2 + 2 * len)).ok_or_else(|| bad("resource name"))?;
        out.extend(units);
        out.extend([0, 0]);
        Ok(())
    };
    let mut out = Vec::new();
    for (ty, names) in entries(0)? {
        for (name, langs) in entries(names & 0x7fff_ffff)? {
            for (lang, entry) in entries(langs & 0x7fff_ffff)? {
                let data = *data_at
                    .get(&entry)
                    .ok_or_else(|| bad("resource data entry"))?;
                let start = out.len();
                out.extend((data.len() as u32).to_le_bytes());
                out.extend([0; 4]);
                key(ty, &mut out)?;
                key(name, &mut out)?;
                out.resize(out.len().next_multiple_of(4), 0);
                // DataVersion, MemoryFlags (moveable, pure), LanguageId,
                // Version, Characteristics.
                out.extend([0; 4]);
                out.extend(0x0030u16.to_le_bytes());
                out.extend((lang as u16).to_le_bytes());
                out.extend([0; 8]);
                let header = (out.len() - start) as u32;
                out[start + 4..start + 8].copy_from_slice(&header.to_le_bytes());
                out.extend(data);
                out.resize(out.len().next_multiple_of(4), 0);
            }
        }
    }
    Ok(out)
}

/// `@feat.00` bit 11: the object was compiled for Control Flow Guard.
const FEAT_GUARD_CF: u32 = 0x800;

/// The sections in which a Control Flow Guard object lists its
/// address-taken functions, address-taken imports, `longjmp` targets and
/// exception continuations, for the linker's tables; none is image content.
fn is_guard_metadata(name: &str) -> bool {
    matches!(name, ".gfids$y" | ".giats$y" | ".gljmp$y" | ".gehcont$y")
}

/// The functions a Control Flow Guard object takes the address of: each
/// `.gfids$y` entry is a symbol-table index. `None` for an object compiled
/// without it, whose relocations say instead.
fn read_guard_fids(
    bytes: &[u8],
    sects: &[Sect],
    raw: &[Option<RawSym>],
) -> Result<Option<Vec<usize>>, C5Error> {
    let feat = (raw.iter().flatten())
        .find(|r| r.name == "@feat.00" && r.section == IMAGE_SYM_ABSOLUTE)
        .map_or(0, |r| r.value);
    if feat & FEAT_GUARD_CF == 0 {
        return Ok(None);
    }
    let mut out = Vec::new();
    for s in sects.iter().filter(|s| s.name == ".gfids$y") {
        for entry in s.content(bytes)?.as_chunks::<4>().0 {
            let k = u32::from_le_bytes(*entry) as usize;
            if raw.get(k).is_none_or(Option::is_none) {
                return Err(bad(&format!("`.gfids$y` entry {k} names no symbol")));
            }
            out.push(k + 1);
        }
    }
    Ok(Some(out))
}

fn is_tls(name: &str) -> bool {
    name == ".tls" || name.starts_with(".tls$")
}

/// The merged stream a section joins. A relocated read-only section
/// joins the relro stream, as the ELF reader places one. A section with
/// no `CNT_*` flag takes its content from the name it groups under:
/// `.text` code, `.bss` zero fill,
/// any other initialized data, which its `MEM_*` flags place.
fn classify(s: &Sect) -> Result<SectionFamily, C5Error> {
    let f = s.flags;
    // `.pdata` is read by `read_unwind`, `.gfids$y` by `read_guard_fids`,
    // `.rsrc$*` by `read_resources`. GNU as gives `.drectve` data flags, not
    // LNK_INFO.
    if f & (IMAGE_SCN_LNK_REMOVE | IMAGE_SCN_LNK_INFO | IMAGE_SCN_MEM_DISCARDABLE) != 0
        || s.name == ".drectve"
        || s.name.starts_with(".debug")
        || is_guard_metadata(&s.name)
        || is_pdata(&s.name)
        || is_rsrc(&s.name)
    {
        return Ok(SectionFamily::Discard);
    }
    if is_tls(&s.name) {
        return Ok(if f & IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0 {
            SectionFamily::Tbss
        } else {
            SectionFamily::Tdata
        });
    }
    // The WDK's `<f>_$fo_bdd$` / `_$fo_rvas$` let link.exe route calls through
    // a `fothk` thunk the kernel may retarget; kept as data, the calls reach
    // `<f>`'s default body, the thunk's own target.
    let content =
        IMAGE_SCN_CNT_CODE | IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_CNT_UNINITIALIZED_DATA;
    let group = (f & content == 0).then(|| s.name.split('$').next().unwrap_or_default());
    if f & (IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE) != 0 || group == Some(".text") {
        return Ok(SectionFamily::Text);
    }
    if f & IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0 || group == Some(".bss") {
        return Ok(SectionFamily::Bss);
    }
    Ok(if f & IMAGE_SCN_MEM_WRITE != 0 {
        SectionFamily::Data
    } else if s.nrelocs != 0 {
        SectionFamily::RelRo
    } else {
        SectionFamily::RoData
    })
}

/// Each family concatenated, honoring the per-section alignment; sections
/// grouped by name across units go last, as the ELF reader places them.
#[derive(Default)]
struct Blobs {
    text: Vec<u8>,
    rodata: Vec<u8>,
    relro: Vec<u8>,
    data: Vec<u8>,
    tls: Vec<u8>,
    text_align: usize,
    rodata_align: usize,
    relro_align: usize,
    data_align: usize,
    tls_align: usize,
    bss_size: usize,
    bss_align: usize,
    tbss_size: usize,
    sections: Vec<InputSection>,
    discarded: Vec<(String, u64)>,
}

fn concat_families(bytes: &[u8], sects: &mut [Sect]) -> Result<Blobs, C5Error> {
    let mut b = Blobs {
        text_align: 16,
        rodata_align: 1,
        relro_align: 1,
        data_align: 1,
        tls_align: 1,
        bss_align: 1,
        ..Default::default()
    };
    let mut order: Vec<usize> = (0..sects.len()).collect();
    order.sort_by_key(|&i| grouped_by_name(&sects[i].name));
    // Thread-local zero fill follows every initialized thread-local byte.
    order.sort_by_key(|&i| sects[i].family == SectionFamily::Tbss);
    for i in order {
        let s = &mut sects[i];
        let align = s.align() as usize;
        let base = match s.family {
            SectionFamily::Discard => {
                b.discarded.push((s.name.clone(), s.size as u64));
                continue;
            }
            SectionFamily::Bss => {
                b.bss_align = b.bss_align.max(align);
                b.bss_size = b.bss_size.next_multiple_of(align);
                b.bss_size += s.size as usize;
                (b.bss_size - s.size as usize) as u64
            }
            SectionFamily::Tbss => {
                b.tls_align = b.tls_align.max(align);
                let end = (b.tls.len() + b.tbss_size).next_multiple_of(align);
                b.tbss_size = end - b.tls.len() + s.size as usize;
                end as u64
            }
            family => {
                let (blob, blob_align) = match family {
                    SectionFamily::Text => (&mut b.text, &mut b.text_align),
                    SectionFamily::RoData => (&mut b.rodata, &mut b.rodata_align),
                    SectionFamily::RelRo => (&mut b.relro, &mut b.relro_align),
                    SectionFamily::Tdata => (&mut b.tls, &mut b.tls_align),
                    _ => (&mut b.data, &mut b.data_align),
                };
                *blob_align = (*blob_align).max(align);
                blob.resize(blob.len().next_multiple_of(align), 0);
                let at = blob.len() as u64;
                blob.extend_from_slice(s.content(bytes)?);
                at
            }
        };
        s.base = base;
        s.record = Some(b.sections.len() as u32);
        b.sections.push(InputSection {
            name: s.name.clone(),
            family: s.family,
            offset: base,
            size: s.size as u64,
            align: align as u64,
            literals: None,
        });
    }
    Ok(b)
}

/// One symbol record and its first auxiliary record.
struct RawSym<'a> {
    name: String,
    value: u32,
    section: i32,
    typ: u16,
    class: u8,
    aux: Option<&'a [u8]>,
}

fn read_symbols<'a>(bytes: &'a [u8], h: &Header) -> Result<Vec<Option<RawSym<'a>>>, C5Error> {
    let mut out: Vec<Option<RawSym>> = Vec::with_capacity(h.nsyms);
    let mut i = 0;
    while i < h.nsyms {
        let p = h.symtab + i * h.sym_size;
        let rec = &bytes[p..p + h.sym_size];
        let (section, rest) = if h.sym_size == 20 {
            (
                i32::from_le_bytes(rec[12..16].try_into().unwrap()),
                &rec[16..],
            )
        } else {
            (
                i16::from_le_bytes(rec[12..14].try_into().unwrap()) as i32,
                &rec[14..],
            )
        };
        let naux = rest[3] as usize;
        if i + naux >= h.nsyms && naux != 0 {
            return Err(bad(
                "a symbol's auxiliary records run past the symbol table",
            ));
        }
        out.push(Some(RawSym {
            name: short_name(&rec[..8], h.strtab)?,
            value: u32::from_le_bytes(rec[8..12].try_into().unwrap()),
            section,
            typ: u16::from_le_bytes(rest[..2].try_into().unwrap()),
            class: rest[2],
            aux: (naux != 0).then(|| &bytes[p + h.sym_size..p + 2 * h.sym_size]),
        }));
        out.extend((0..naux).map(|_| None));
        i += 1 + naux;
    }
    Ok(out)
}

/// What `.drectve`, or a badc unit's `#pragma comment(linker, ...)`, asks
/// of the link.
#[derive(Default)]
pub(crate) struct Directives {
    pub(crate) alternate_names: Vec<(String, String)>,
    /// `-aligncomm:name,log2`: a common symbol's alignment.
    align_common: BTreeMap<String, u64>,
    /// `/EXPORT:` / `-export:`: a definition the image exports.
    pub(crate) exports: Vec<String>,
    /// `/EXPORT:name=target`: an export under another name or forwarded.
    pub(crate) export_aliases: Vec<ExportAlias>,
    /// `/INCLUDE:`: a name the link resolves as if referenced.
    pub(crate) includes: Vec<String>,
    pub(crate) default_libs: Vec<String>,
    /// `/FAILIFMISMATCH:key=value`, which a link checks across its inputs.
    pub(crate) mismatch_keys: Vec<(String, String)>,
    /// `/merge:from=to`: the image section `from`'s contents join `to`.
    pub(crate) section_merges: Vec<(String, String)>,
    pub(crate) export_forms: Vec<super::object::ExportForm>,
}

impl Directives {
    /// The undefined references `/INCLUDE:` forces, as `ld -u` does, and
    /// the definitions an export under another name takes.
    pub(crate) fn include_symbols(&self) -> impl Iterator<Item = NativeSymbol> + '_ {
        let targets = (self.export_aliases.iter())
            .filter(|a| !a.target.contains('.'))
            .map(|a| &a.target);
        (self.includes.iter())
            .chain(targets)
            .map(|name| NativeSymbol {
                name: name.clone(),
                binding: STB_GLOBAL,
                ..null_symbol()
            })
    }
}

/// The directive string's options, split as link.exe splits them: on
/// spaces outside double quotes, which are dropped.
fn directive_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quoted) = (String::new(), false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_ascii_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(core::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn read_directives(bytes: &[u8], sects: &[Sect]) -> Result<Directives, C5Error> {
    let mut d = Directives::default();
    for s in sects.iter().filter(|s| s.name == ".drectve") {
        let body = s.content(bytes)?;
        let text = core::str::from_utf8(body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(body))
            .map_err(|_| bad("`.drectve` is not UTF-8"))?;
        parse_directives(text.trim_end_matches('\0'), &mut d)?;
    }
    Ok(d)
}

/// Adds the options of one directive string to `d`.
/// A module-definition file's `EXPORTS` entries, each as written
/// (`name[=internal]`) with its attributes (`@ordinal`, `NONAME`, `DATA`,
/// `PRIVATE`), and the image name its `LIBRARY` or `NAME` statement gives.
/// `;` opens a comment.
type DefExports = (Vec<(String, Vec<String>)>, Option<String>);

fn module_definition_exports(text: &str) -> Result<DefExports, C5Error> {
    let bad_def = |what: &str| bad(&format!("module-definition file: {what}"));
    let (mut exports, mut image, mut exporting) = (Vec::new(), None, false);
    for line in text
        .lines()
        .map(|l| l.split(';').next().unwrap_or("").trim())
    {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(&first) = words.first() else {
            continue;
        };
        let unquote = |w: &str| w.trim_matches('"').to_string();
        // A statement keyword is in upper case, as link.exe documents it, or
        // in lower case; a word in mixed case is a name, such as `HeapSize`.
        let single_case =
            first == first.to_ascii_uppercase() || first == first.to_ascii_lowercase();
        let keyword = if single_case {
            first.to_ascii_uppercase()
        } else {
            String::new()
        };
        match keyword.as_str() {
            "LIBRARY" | "NAME" => {
                image = words
                    .get(1)
                    .filter(|w| !w.contains('='))
                    .map(|w| unquote(w));
                exporting = false;
                continue;
            }
            "EXPORTS" => {
                exporting = true;
                if words.len() == 1 {
                    continue;
                }
            }
            s @ ("HEAPSIZE" | "STACKSIZE" | "SECTIONS" | "STUB" | "VERSION" | "IMPORTS") => {
                return Err(bad_def(&format!("the `{s}` statement is not supported")));
            }
            _ if !exporting => return Err(bad_def(&format!("`{line}` outside `EXPORTS`"))),
            _ => {}
        }
        // `name[=internal] [@ordinal [NONAME]] [DATA] [PRIVATE]`, the `=` and
        // the ordinal's `@` possibly set apart.
        let spec = line.strip_prefix(first).filter(|_| keyword == "EXPORTS");
        let joined = spec.unwrap_or(line).replace(" = ", "=").replace("@ ", "@");
        let mut parts = joined.split_whitespace();
        let entry = unquote(parts.next().ok_or_else(|| bad_def("an empty export"))?);
        let mut attrs = Vec::new();
        for part in parts {
            match part.to_ascii_uppercase().as_str() {
                p @ ("NONAME" | "DATA" | "PRIVATE") => attrs.push(p.to_string()),
                p if p.starts_with('@') => attrs.push(p.to_string()),
                p => return Err(bad_def(&format!("`{p}` in the export of `{entry}`"))),
            }
        }
        exports.push((entry, attrs));
    }
    Ok((exports, image))
}

/// A module-definition file, link.exe's `/DEF:` input: its `EXPORTS` as the
/// `/EXPORT:` options they stand for, in an object of no content for
/// `machine`, and the image name its `LIBRARY` or `NAME` statement gives.
pub fn module_definition(
    text: &str,
    machine: super::object::NativeMachine,
) -> Result<(NativeObject, Option<String>), C5Error> {
    let (exports, image) = module_definition_exports(text)?;
    let mut options = String::new();
    for (entry, attrs) in &exports {
        options.push_str(&format!(" /EXPORT:{entry}"));
        for a in attrs {
            options.push_str(&format!(",{a}"));
        }
    }
    let mut d = Directives::default();
    parse_directives(&options, &mut d)?;
    let mut obj = NativeObject::empty(machine);
    obj.symbols = d.include_symbols().collect();
    obj.exports = d.exports;
    obj.export_aliases = d.export_aliases;
    obj.includes = d.includes;
    obj.export_forms = d.export_forms;
    Ok((obj, image))
}

/// The DLL a module-definition file describes, as the import library built
/// from it states it: every export but a `PRIVATE` one, a `DATA` one as
/// data, a `NONAME` one imported by its ordinal. `LIBRARY` names the DLL.
pub fn module_definition_library(
    text: &str,
    machine: super::object::NativeMachine,
) -> Result<super::object::SharedLibrary, C5Error> {
    let bad_def = |what: &str| bad(&format!("module-definition file: {what}"));
    let (exports, image) = module_definition_exports(text)?;
    let soname = image.ok_or_else(|| bad_def("no `LIBRARY` statement names the DLL"))?;
    let mut lib = super::object::SharedLibrary::described(soname, machine);
    for (entry, attrs) in exports {
        let has = |a: &str| attrs.iter().any(|x| x == a);
        if has("PRIVATE") {
            continue;
        }
        let name = entry.split('=').next().unwrap_or(&entry).to_string();
        if has("NONAME") {
            let ordinal = (attrs.iter())
                .find_map(|a| a.strip_prefix('@')?.parse::<u16>().ok())
                .filter(|&n| n > 0)
                .ok_or_else(|| bad_def(&format!("`{name}` is NONAME without an ordinal")))?;
            lib.export_ordinals.insert(name.clone(), ordinal);
        }
        if has("DATA") {
            lib.data_exports.insert(name.clone());
        }
        lib.exports.insert(name);
    }
    Ok(lib)
}

pub(crate) fn parse_directives(text: &str, d: &mut Directives) -> Result<(), C5Error> {
    for tok in directive_tokens(text) {
        let Some(opt) = tok.strip_prefix('/').or_else(|| tok.strip_prefix('-')) else {
            return Err(bad(&format!(
                "`.drectve` holds `{tok}`, which is no option"
            )));
        };
        let (key, arg) = opt.split_once(':').unwrap_or((opt, ""));
        match key.to_ascii_lowercase().as_str() {
            "defaultlib" => d.default_libs.push(arg.to_string()),
            "include" => d.includes.push(arg.to_string()),
            // `PRIVATE` (no import library entry) changes nothing here;
            // `DATA` makes the import library's entry a data import. An
            // ordinal is refused.
            "export" => {
                let mut parts = arg.split(',');
                let entry = parts.next().unwrap_or("");
                let (mut data, mut noname, mut private, mut ordinal) = (false, false, false, None);
                for flag in parts {
                    match flag.to_ascii_lowercase().as_str() {
                        "data" => data = true,
                        "private" => private = true,
                        "noname" => noname = true,
                        f => {
                            let n = f.strip_prefix('@').and_then(|n| n.parse::<u16>().ok());
                            ordinal = Some(n.filter(|&n| n > 0).ok_or_else(|| {
                                bad(&format!("`.drectve` option `{tok}` is malformed"))
                            })?);
                        }
                    }
                }
                if noname && ordinal.is_none() {
                    return Err(bad(&format!(
                        "`.drectve` option `{tok}`: NONAME takes an ordinal"
                    )));
                }
                if ordinal.is_some() || private {
                    let name = entry.split_once('=').map_or(entry, |(n, _)| n);
                    d.export_forms.push(super::object::ExportForm {
                        name: name.to_string(),
                        ordinal,
                        noname,
                        private,
                    });
                }
                match entry.split_once('=') {
                    _ if entry.is_empty() => {
                        return Err(bad(&format!("`.drectve` option `{tok}` names no export")));
                    }
                    Some((name, target)) if !name.is_empty() && !target.is_empty() => {
                        d.export_aliases.push(ExportAlias {
                            name: name.to_string(),
                            target: target.to_string(),
                            data,
                        });
                    }
                    Some(_) => {
                        return Err(bad(&format!("`.drectve` option `{tok}` is malformed")));
                    }
                    None => d.exports.push(entry.to_string()),
                }
            }
            "alternatename" => {
                let (from, to) = arg
                    .split_once('=')
                    .ok_or_else(|| bad(&format!("`.drectve` option `{tok}` names no alternate")))?;
                d.alternate_names.push((from.to_string(), to.to_string()));
            }
            "failifmismatch" => {
                let (key, value) = arg
                    .split_once('=')
                    .ok_or_else(|| bad(&format!("`.drectve` option `{tok}` names no value")))?;
                d.mismatch_keys.push((key.to_string(), value.to_string()));
            }
            "merge" => {
                let (from, to) = (arg.split_once('='))
                    .filter(|(f, t)| !f.is_empty() && !t.is_empty())
                    .ok_or_else(|| bad(&format!("`.drectve` option `{tok}` is malformed")))?;
                d.section_merges.push((from.to_string(), to.to_string()));
            }
            "aligncomm" => {
                let (name, log2) = arg
                    .split_once(',')
                    .and_then(|(n, l)| Some((n, l.parse::<u32>().ok().filter(|&l| l < 32)?)))
                    .ok_or_else(|| bad(&format!("`.drectve` option `{tok}` is malformed")))?;
                d.align_common.insert(name.to_string(), 1 << log2);
            }
            // The MSVC runtime's `new_scalar.obj` carries it; lld-link takes
            // it as a link.exe option that changes nothing.
            "throwingnew" if arg.is_empty() => {}
            // Control Flow Guard attributes of one symbol; the image carries
            // no guard tables.
            "guardsym"
                if arg
                    .split_once(',')
                    .is_some_and(|(n, f)| !n.is_empty() && !f.is_empty()) => {}
            _ => {
                return Err(unsupported(&format!(
                    "`.drectve` option `{tok}` is not one the linker carries out"
                )));
            }
        }
    }
    Ok(())
}

/// A COMDAT section's selection, checksum, leader and associative parent.
struct SectComdat {
    selection: u8,
    checksum: u32,
    leader: Option<String>,
    parent: Option<usize>,
}

/// Each section's COMDAT facts, from its section-definition symbol and the first
/// symbol it defines after that: the leader, a key when external.
fn read_comdats(raw: &[Option<RawSym>], sects: &[Sect], wide: bool) -> Vec<Option<SectComdat>> {
    let mut out: Vec<Option<SectComdat>> = (0..sects.len()).map(|_| None).collect();
    for (i, r) in raw.iter().enumerate() {
        let Some(r) = r.as_ref().filter(|r| defines_section(r, sects)) else {
            continue;
        };
        let k = r.section as usize - 1;
        if sects[k].flags & IMAGE_SCN_LNK_COMDAT == 0 || out[k].is_some() {
            continue;
        }
        let aux = r.aux.unwrap();
        let low = u16::from_le_bytes(aux[12..14].try_into().unwrap()) as usize;
        let high = if wide {
            u16::from_le_bytes(aux[16..18].try_into().unwrap()) as usize
        } else {
            0
        };
        let selection = aux[14];
        let leader = raw[i + 1..]
            .iter()
            .flatten()
            .find(|l| l.section == r.section && !defines_section(l, sects))
            .filter(|l| l.class == IMAGE_SYM_CLASS_EXTERNAL)
            .map(|l| l.name.clone());
        out[k] = Some(SectComdat {
            selection,
            checksum: u32::from_le_bytes(aux[8..12].try_into().unwrap()),
            leader,
            parent: (selection == IMAGE_COMDAT_SELECT_ASSOCIATIVE)
                .then(|| (low | high << 16).wrapping_sub(1)),
        });
    }
    out
}

/// The groups external leaders key, associative sections included, and
/// each section's group.
fn comdat_groups(comdat: &[Option<SectComdat>], sects: &[Sect]) -> (Vec<Comdat>, Vec<Option<u32>>) {
    let root = |mut k: usize| {
        for _ in 0..comdat.len() {
            match comdat.get(k).and_then(|c| c.as_ref()?.parent) {
                Some(p) => k = p,
                None => break,
            }
        }
        k
    };
    let mut groups = Vec::new();
    let mut group_of = alloc::vec![None; sects.len()];
    for (k, c) in comdat.iter().enumerate() {
        let Some(c) = c.as_ref().filter(|c| c.parent.is_none()) else {
            continue;
        };
        let Some(key) = c.leader.clone() else {
            continue;
        };
        let members = (0..sects.len()).filter(|&m| m == k || (comdat[m].is_some() && root(m) == k));
        let sections = members
            .inspect(|&m| group_of[m] = Some(groups.len() as u32))
            .filter_map(|m| sects[m].record)
            .collect();
        groups.push(Comdat {
            key,
            selection: c.selection,
            size: sects[k].size as u64,
            checksum: c.checksum,
            sections,
        });
    }
    (groups, group_of)
}

/// The native section of a symbol defined in section `n` (1-based), its
/// merged offset and its input-section record; a symbol in a discarded
/// section names no address.
fn place(sects: &[Sect], n: i32, value: u32) -> Option<(NativeSymSection, u64, Option<u32>)> {
    let s = sects.get((n as usize).checked_sub(1)?)?;
    let section = match s.family {
        SectionFamily::Text => NativeSymSection::Text,
        SectionFamily::RoData => NativeSymSection::RoData,
        SectionFamily::RelRo => NativeSymSection::RelRo,
        SectionFamily::Data => NativeSymSection::Data,
        SectionFamily::Bss => NativeSymSection::Bss,
        SectionFamily::Tdata | SectionFamily::Tbss => NativeSymSection::Tls,
        SectionFamily::Discard => return Some((NativeSymSection::Abs, 0, None)),
    };
    Some((section, s.base + value as u64, s.record))
}

fn null_symbol() -> NativeSymbol {
    NativeSymbol {
        name: String::new(),
        section: NativeSymSection::Undef,
        value: 0,
        size: 0,
        binding: STB_LOCAL,
        kind: STT_NOTYPE,
        visibility: 0,
        input_section: None,
    }
}

/// The section-definition symbol: STATIC, at offset 0, named as its section.
fn defines_section(r: &RawSym, sects: &[Sect]) -> bool {
    r.class == IMAGE_SYM_CLASS_STATIC
        && r.value == 0
        && r.typ == 0
        && r.aux.is_some()
        && (r.section as usize)
            .checked_sub(1)
            .and_then(|i| sects.get(i))
            .is_some_and(|s| s.name == r.name)
}

/// The symbol table in the ELF reader's model: index 0 is the null symbol,
/// so COFF symbol `i` lands at `i + 1`, its auxiliary records as null
/// symbols; a section-definition symbol is the section symbol a
/// relocation reaches the section's start through.
fn decode_symbols(
    raw: &[Option<RawSym>],
    sects: &[Sect],
    directives: &Directives,
    alternates: &mut Vec<(String, String)>,
    aliases: &mut Vec<String>,
) -> Result<Vec<NativeSymbol>, C5Error> {
    let mut out = Vec::with_capacity(raw.len() + 1);
    out.push(null_symbol());
    for r in raw {
        let Some(r) = r else {
            out.push(null_symbol());
            continue;
        };
        let mut s = null_symbol();
        let external = r.class == IMAGE_SYM_CLASS_EXTERNAL;
        match (r.class, r.section) {
            (IMAGE_SYM_CLASS_FILE, _) | (IMAGE_SYM_CLASS_SECTION, _) => {}
            // Resolved below, once the record it names has been decoded.
            (IMAGE_SYM_CLASS_WEAK_EXTERNAL, _) => s.name = r.name.clone(),
            (IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_UNDEFINED) if r.value != 0 => {
                let size = r.value as u64;
                let natural = size.next_power_of_two().min(32);
                s = NativeSymbol {
                    name: r.name.clone(),
                    section: NativeSymSection::Common,
                    value: directives
                        .align_common
                        .get(&r.name)
                        .copied()
                        .unwrap_or(natural),
                    size,
                    binding: STB_GLOBAL,
                    kind: STT_OBJECT,
                    ..s
                };
            }
            (IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_UNDEFINED) => {
                s.name = r.name.clone();
                s.binding = STB_GLOBAL;
            }
            (IMAGE_SYM_CLASS_EXTERNAL | IMAGE_SYM_CLASS_STATIC, IMAGE_SYM_ABSOLUTE) => {
                s.name = r.name.clone();
                s.section = NativeSymSection::Abs;
                s.value = r.value as u64;
                s.binding = if external { STB_GLOBAL } else { STB_LOCAL };
            }
            (IMAGE_SYM_CLASS_EXTERNAL | IMAGE_SYM_CLASS_STATIC | IMAGE_SYM_CLASS_LABEL, n)
                if n > 0 =>
            {
                let (section, value, record) = place(sects, n, r.value).ok_or_else(|| {
                    bad(&format!(
                        "symbol `{}` names section {n}, which does not exist",
                        r.name
                    ))
                })?;
                if record.is_none() && external {
                    return Err(unsupported(&format!(
                        "external symbol `{}` is defined in a section the merge drops",
                        r.name
                    )));
                }
                let function = (r.typ >> 4) & 3 == IMAGE_SYM_DTYPE_FUNCTION;
                s = NativeSymbol {
                    name: if defines_section(r, sects) {
                        String::new()
                    } else {
                        r.name.clone()
                    },
                    section,
                    value,
                    binding: if external { STB_GLOBAL } else { STB_LOCAL },
                    kind: match section {
                        _ if r.class == IMAGE_SYM_CLASS_LABEL => STT_NOTYPE,
                        NativeSymSection::Text if function || external => STT_FUNC,
                        NativeSymSection::Text | NativeSymSection::Abs => STT_NOTYPE,
                        _ => STT_OBJECT,
                    },
                    input_section: record,
                    ..s
                };
            }
            (IMAGE_SYM_CLASS_FUNCTION | IMAGE_SYM_CLASS_END_OF_FUNCTION, _) => {}
            (class, n) => {
                return Err(unsupported(&format!(
                    "symbol `{}` has storage class {class} in section {n}, which the reader \
                     does not model",
                    r.name
                )));
            }
        }
        out.push(s);
    }
    // A weak external stands for its default, the record its auxiliary
    // names, unless the link defines the name.
    for (i, r) in raw.iter().enumerate() {
        let Some(r) = r
            .as_ref()
            .filter(|r| r.class == IMAGE_SYM_CLASS_WEAK_EXTERNAL)
        else {
            continue;
        };
        let aux = r.aux.ok_or_else(|| {
            bad(&format!(
                "weak external `{}` has no auxiliary record",
                r.name
            ))
        })?;
        let tag = u32::from_le_bytes(aux[..4].try_into().unwrap()) as usize;
        let search = u32::from_le_bytes(aux[4..8].try_into().unwrap());
        let default = out
            .get(tag + 1)
            .filter(|_| raw.get(tag).is_some_and(Option::is_some))
            .cloned()
            .ok_or_else(|| bad(&format!("weak external `{}` names no symbol", r.name)))?;
        let weak = &mut out[i + 1];
        match default.section {
            NativeSymSection::Abs if default.value == 0 => weak.binding = STB_WEAK,
            NativeSymSection::Undef => {
                weak.binding = if search == IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY {
                    STB_WEAK
                } else {
                    STB_GLOBAL
                };
                alternates.push((r.name.clone(), default.name.clone()));
                if search == IMAGE_WEAK_EXTERN_SEARCH_ALIAS {
                    aliases.push(r.name.clone());
                }
            }
            _ => {
                *weak = NativeSymbol {
                    name: r.name.clone(),
                    binding: STB_WEAK,
                    ..default
                };
            }
        }
    }
    Ok(out)
}

/// A relocation in the linker's model; a `SECREL` against what may be a
/// thread-local, or nothing.
enum Mapped {
    Reloc(u32, i64),
    /// The local-exec form the offset in the TLS block takes.
    SecRel(u32, i64),
    Skip,
}

/// `IMAGE_REL_<machine>_<NAME>`, for diagnostics.
fn reloc_name(machine: u16, t: u16) -> String {
    const AMD64: [&str; 17] = [
        "ABSOLUTE", "ADDR64", "ADDR32", "ADDR32NB", "REL32", "REL32_1", "REL32_2", "REL32_3",
        "REL32_4", "REL32_5", "SECTION", "SECREL", "SECREL7", "TOKEN", "SREL32", "PAIR", "SSPAN32",
    ];
    const ARM64: [&str; 18] = [
        "ABSOLUTE",
        "ADDR32",
        "ADDR32NB",
        "BRANCH26",
        "PAGEBASE_REL21",
        "REL21",
        "PAGEOFFSET_12A",
        "PAGEOFFSET_12L",
        "SECREL",
        "SECREL_LOW12A",
        "SECREL_HIGH12A",
        "SECREL_LOW12L",
        "TOKEN",
        "SECTION",
        "ADDR64",
        "BRANCH19",
        "BRANCH14",
        "REL32",
    ];
    let (prefix, names) = match machine {
        IMAGE_FILE_MACHINE_AMD64 => ("AMD64", &AMD64[..]),
        _ => ("ARM64", &ARM64[..]),
    };
    match names.get(t as usize) {
        Some(n) => format!("IMAGE_REL_{prefix}_{n}"),
        None => format!("relocation type {t:#x}"),
    }
}

fn sign_extend(v: u32, bits: u32) -> i64 {
    ((v as i64) << (64 - bits)) >> (64 - bits)
}

/// An `IMAGE_REL_AMD64_*` relocation, its addend read from `field`.
fn map_amd64(t: u16, field: &[u8], target: &str, site: &str) -> Result<Mapped, C5Error> {
    let short = || {
        bad(&format!(
            "{site}: relocation field runs past section content"
        ))
    };
    let i32_at = || -> Result<i64, C5Error> {
        Ok(i32::from_le_bytes(field.get(..4).ok_or_else(short)?.try_into().unwrap()) as i64)
    };
    Ok(match t {
        IMAGE_REL_AMD64_ABSOLUTE => Mapped::Skip,
        IMAGE_REL_AMD64_ADDR64 => {
            let v = u64::from_le_bytes(field.get(..8).ok_or_else(short)?.try_into().unwrap());
            Mapped::Reloc(R_X86_64_64, v as i64)
        }
        IMAGE_REL_AMD64_ADDR32 => Mapped::Reloc(R_X86_64_32, i32_at()? as u32 as i64),
        IMAGE_REL_AMD64_ADDR32NB => Mapped::Reloc(R_PE_ADDR32NB, i32_at()?),
        IMAGE_REL_AMD64_REL32..=IMAGE_REL_AMD64_REL32_5 => {
            let past = (t - IMAGE_REL_AMD64_REL32) as i64;
            Mapped::Reloc(R_X86_64_PC32, i32_at()? - 4 - past)
        }
        IMAGE_REL_AMD64_SECREL => Mapped::SecRel(R_X86_64_TPOFF32, i32_at()?),
        other => {
            return Err(unsupported(&format!(
                "{site}: {} against `{target}` is not a relocation the linker translates",
                reloc_name(IMAGE_FILE_MACHINE_AMD64, other)
            )));
        }
    })
}

/// An `IMAGE_REL_ARM64_*` relocation. A data form's addend is its field;
/// an instruction form's is the immediate the instruction holds, in bytes
/// (an `adrp`'s too, as lld and link.exe read it), and the instruction
/// names the access size of an in-page offset.
fn map_arm64(t: u16, field: &[u8], target: &str, site: &str) -> Result<Mapped, C5Error> {
    let short = || {
        bad(&format!(
            "{site}: relocation field runs past section content"
        ))
    };
    let word = || -> Result<u32, C5Error> {
        Ok(u32::from_le_bytes(
            field.get(..4).ok_or_else(short)?.try_into().unwrap(),
        ))
    };
    let imm12 = |w: u32| ((w >> 10) & 0xFFF) as i64;
    let in_page = |w: u32, tprel: bool| -> Result<(u32, i64), C5Error> {
        let rtype = aarch64_lo12_rtype(w, tprel).ok_or_else(|| {
            bad(&format!(
                "{site}: {} patches instruction {w:#010x}, which is neither an `add` \
                 immediate nor a load / store",
                reloc_name(IMAGE_FILE_MACHINE_ARM64, t)
            ))
        })?;
        let scale = crate::c5::codegen::aarch64::patch::lo12_access_size(w).unwrap_or(1);
        Ok((rtype, imm12(w) * scale as i64))
    };
    Ok(match t {
        IMAGE_REL_ARM64_ABSOLUTE => Mapped::Skip,
        IMAGE_REL_ARM64_ADDR32 => Mapped::Reloc(R_AARCH64_ABS32, word()? as i64),
        IMAGE_REL_ARM64_ADDR32NB => Mapped::Reloc(R_PE_ADDR32NB, word()? as i32 as i64),
        IMAGE_REL_ARM64_ADDR64 => {
            let v = u64::from_le_bytes(field.get(..8).ok_or_else(short)?.try_into().unwrap());
            Mapped::Reloc(R_AARCH64_ABS64, v as i64)
        }
        IMAGE_REL_ARM64_REL32 => Mapped::Reloc(R_AARCH64_PREL32, word()? as i32 as i64 - 4),
        IMAGE_REL_ARM64_BRANCH26 => {
            let w = word()?;
            let rtype = if w & 0x8000_0000 != 0 {
                R_AARCH64_CALL26
            } else {
                R_AARCH64_JUMP26
            };
            Mapped::Reloc(rtype, sign_extend(w & 0x03FF_FFFF, 26) << 2)
        }
        IMAGE_REL_ARM64_BRANCH19 => {
            let w = word()?;
            // `ldr` (literal) shares the field with `b.cond`, `cbz` and `cbnz`.
            let rtype = if w & 0x3B00_0000 == 0x1800_0000 {
                R_AARCH64_LD_PREL_LO19
            } else {
                R_AARCH64_CONDBR19
            };
            Mapped::Reloc(rtype, sign_extend((w >> 5) & 0x7_FFFF, 19) << 2)
        }
        IMAGE_REL_ARM64_BRANCH14 => {
            let w = word()?;
            Mapped::Reloc(R_AARCH64_TSTBR14, sign_extend((w >> 5) & 0x3FFF, 14) << 2)
        }
        IMAGE_REL_ARM64_PAGEBASE_REL21 | IMAGE_REL_ARM64_REL21 => {
            let w = word()?;
            let imm = sign_extend(((w >> 3) & 0x1F_FFFC) | ((w >> 29) & 3), 21);
            let rtype = if t == IMAGE_REL_ARM64_REL21 {
                R_AARCH64_ADR_PREL_LO21
            } else {
                R_AARCH64_ADR_PREL_PG_HI21
            };
            Mapped::Reloc(rtype, imm)
        }
        IMAGE_REL_ARM64_PAGEOFFSET_12A => Mapped::Reloc(R_AARCH64_ADD_ABS_LO12_NC, imm12(word()?)),
        IMAGE_REL_ARM64_PAGEOFFSET_12L => {
            let (rtype, addend) = in_page(word()?, false)?;
            Mapped::Reloc(rtype, addend)
        }
        IMAGE_REL_ARM64_SECREL_HIGH12A => {
            Mapped::SecRel(R_AARCH64_TLSLE_ADD_TPREL_HI12, imm12(word()?) << 12)
        }
        IMAGE_REL_ARM64_SECREL_LOW12A => {
            Mapped::SecRel(R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, imm12(word()?))
        }
        IMAGE_REL_ARM64_SECREL_LOW12L => {
            let (rtype, addend) = in_page(word()?, true)?;
            Mapped::SecRel(rtype, addend)
        }
        other => {
            return Err(unsupported(&format!(
                "{site}: {} against `{target}` is not a relocation the linker translates",
                reloc_name(IMAGE_FILE_MACHINE_ARM64, other)
            )));
        }
    })
}

/// The translated relocations of each patchable family and the init /
/// fini entries.
#[derive(Default)]
struct Relocs {
    text: Vec<NativeReloc>,
    relro: Vec<NativeReloc>,
    data: Vec<NativeReloc>,
    tls: Vec<NativeReloc>,
    init_funcs: Vec<NativeInitFunc>,
}

fn translate_relocs(
    bytes: &[u8],
    machine: u16,
    sects: &[Sect],
    raw: &[Option<RawSym>],
    symbols: &[NativeSymbol],
    group_of: &[Option<u32>],
) -> Result<Relocs, C5Error> {
    let mut out = Relocs::default();
    let mut inits: Vec<(&str, u32, Vec<InitTarget>, Option<u32>)> = Vec::new();
    for (k, s) in sects.iter().enumerate() {
        if (s.family == SectionFamily::Discard && s.init.is_none()) || s.nrelocs == 0 {
            continue;
        }
        let content = s.content(bytes)?;
        let base = s.reloc_off as usize;
        if (s.nrelocs as usize)
            .checked_mul(RELOCATION_SIZE)
            .and_then(|n| n.checked_add(base))
            .is_none_or(|e| e > bytes.len())
        {
            return Err(bad(&format!(
                "section `{}` relocation table runs past end of file",
                s.name
            )));
        }
        let mut entries = Vec::new();
        for k in 0..s.nrelocs as usize {
            let p = base + k * RELOCATION_SIZE;
            let at = u32le(bytes, p).unwrap();
            let sym = u32le(bytes, p + 4).unwrap() as usize;
            let t = u16le(bytes, p + 8).unwrap();
            let site = format!("section `{}` offset {at:#x}", s.name);
            let target = symbols
                .get(sym + 1)
                .filter(|_| raw.get(sym).is_some_and(Option::is_some))
                .ok_or_else(|| bad(&format!("{site}: relocation names no symbol")))?;
            let target_name = raw[sym].as_ref().map_or("", |r| r.name.as_str());
            let field = content.get(at as usize..).unwrap_or(&[]);
            let mapped = match machine {
                IMAGE_FILE_MACHINE_AMD64 => map_amd64(t, field, target_name, &site)?,
                _ => map_arm64(t, field, target_name, &site)?,
            };
            let offset = s.base + at as u64;
            let (rtype, addend) = match mapped {
                Mapped::Skip => continue,
                Mapped::Reloc(rtype, addend) => (rtype, addend),
                // The variable's offset in the TLS block, which the TEB
                // sequence adds to the block's base: its local-exec offset.
                Mapped::SecRel(rtype, addend)
                    if s.family == SectionFamily::Text
                        && matches!(
                            target.section,
                            NativeSymSection::Tls | NativeSymSection::Undef
                        ) =>
                {
                    (rtype, addend)
                }
                Mapped::SecRel(..) => {
                    return Err(unsupported(&format!(
                        "{site}: {} against `{target_name}` is not a thread-local access in code",
                        reloc_name(machine, t)
                    )));
                }
            };
            if s.init.is_some() {
                let named = target.section == NativeSymSection::Undef
                    && !target.name.is_empty()
                    && addend == 0;
                if !matches!(rtype, R_X86_64_64 | R_AARCH64_ABS64)
                    || (target.section != NativeSymSection::Text && !named)
                {
                    return Err(unsupported(&format!(
                        "{site}: a constructor table entry must be the address of a function"
                    )));
                }
                entries.push(match named {
                    true => InitTarget::Named(target.name.clone()),
                    false => InitTarget::Text((target.value as i64 + addend) as u64),
                });
            }
            let reloc = NativeReloc {
                offset,
                sym_idx: sym + 1,
                rtype,
                addend,
            };
            match s.family {
                SectionFamily::Text => out.text.push(reloc),
                SectionFamily::RelRo => out.relro.push(reloc),
                SectionFamily::Data => out.data.push(reloc),
                SectionFamily::Tdata => out.tls.push(reloc),
                _ => {
                    return Err(bad(&format!(
                        "{site}: a relocation patches a section with no file content"
                    )));
                }
            }
        }
        if s.init.is_some() {
            inits.push((s.name.as_str(), s.base as u32, entries, group_of[k]));
        }
    }
    // A name's `$` suffix orders its contributions; GNU runs `.ctors`
    // from its end.
    inits.sort_by(|a, b| a.0.cmp(b.0).then(a.1.cmp(&b.1)));
    for (name, _, mut entries, comdat) in inits {
        let table = init_table(name).unwrap();
        if name.starts_with(".ctors") {
            entries.reverse();
        }
        out.init_funcs
            .extend(entries.into_iter().map(|target| NativeInitFunc {
                table: table.clone(),
                target,
                comdat,
            }));
    }
    out.text.sort_by_key(|r| r.offset);
    out.relro.sort_by_key(|r| r.offset);
    out.data.sort_by_key(|r| r.offset);
    out.tls.sort_by_key(|r| r.offset);
    Ok(out)
}

/// A short-format import-library member (PE/COFF specification 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportMember {
    pub machine: NativeMachine,
    pub symbol: String,
    pub dll: String,
    pub import_name: String,
    /// `IMPORT_OBJECT_ORDINAL`: the ordinal the DLL is asked for instead of a name.
    pub ordinal: Option<u16>,
    /// A name import's hint: the name's index in the DLL's export name table.
    pub hint: u16,
    /// `IMPORT_OBJECT_DATA` / `_CONST`: no code, so no thunk.
    pub data: bool,
    /// `IMPORT_OBJECT_CONST`: the symbol names the slot, as `__imp_<symbol>` does.
    pub slot: bool,
}

/// True when `bytes` is a short-format import member (`IMPORT_OBJECT_HEADER`).
pub fn is_coff_import_member(bytes: &[u8]) -> bool {
    u16le(bytes, 0) == Some(0) && u16le(bytes, 2) == Some(0xFFFF) && u16le(bytes, 4) == Some(0)
}

/// Read a short-format import member. The name type decides what the DLL is
/// asked for: the ordinal the header states, the symbol's name, that without a
/// leading `?`, `@` or `_`, that without its `@` decoration, or a stated one.
/// `None` for an ARM64EC member (the SDK's arm64 libraries are ARM64X).
pub fn parse_import_member(bytes: &[u8]) -> Result<Option<ImportMember>, C5Error> {
    let machine = match need_u16(bytes, 6, "import header")? {
        IMAGE_FILE_MACHINE_AMD64 => NativeMachine::X86_64,
        IMAGE_FILE_MACHINE_ARM64 => NativeMachine::Aarch64,
        IMAGE_FILE_MACHINE_ARM64EC => return Ok(None),
        other => {
            return Err(unsupported(&format!(
                "import member for COFF machine {other:#06x}, which the linker does not read"
            )));
        }
    };
    let size = need_u32(bytes, 12, "import header")? as usize;
    let kinds = need_u16(bytes, 18, "import header")?;
    let names = bytes
        .get(20..20 + size)
        .ok_or_else(|| bad("import member names run past end of file"))?;
    let mut strings = names
        .split(|&b| b == 0)
        .map(|s| core::str::from_utf8(s).ok());
    let (Some(Some(symbol)), Some(Some(dll))) = (strings.next(), strings.next()) else {
        return Err(bad("import member names no symbol and DLL"));
    };
    let stripped = symbol
        .strip_prefix(|c| matches!(c, '?' | '@' | '_'))
        .unwrap_or(symbol);
    let ordinal_or_hint = u16le(bytes, 16).unwrap_or(0);
    let ordinal = ((kinds >> 2) & 7 == 0).then_some(ordinal_or_hint);
    let import_name = match (kinds >> 2) & 7 {
        0 | 1 => symbol.to_string(),
        2 => stripped.to_string(),
        3 => stripped.split('@').next().unwrap_or(stripped).to_string(),
        4 => match strings.next() {
            Some(Some(n)) => n.to_string(),
            _ => return Err(bad("import member states no export name")),
        },
        other => {
            return Err(unsupported(&format!(
                "`{symbol}` is imported from `{dll}` under name type {other}, which the \
                 PE/COFF specification does not define"
            )));
        }
    };
    Ok(Some(ImportMember {
        machine,
        symbol: symbol.to_string(),
        dll: dll.to_string(),
        import_name,
        ordinal,
        hint: ordinal_or_hint,
        data: kinds & 3 != 0,
        slot: kinds & 3 == 2,
    }))
}

/// The DLLs an import library's members name, as shared libraries exporting each
/// member's symbol and `__imp_` slot; a CONST import's symbol names the slot.
pub fn import_libraries(members: &[ImportMember]) -> Vec<super::object::SharedLibrary> {
    let mut libs: BTreeMap<&str, super::object::SharedLibrary> = BTreeMap::new();
    for m in members {
        let lib = libs
            .entry(m.dll.as_str())
            .or_insert_with(|| super::object::SharedLibrary {
                soname: m.dll.clone(),
                machine: m.machine,
                exports: Default::default(),
                slot_exports: Default::default(),
                data_exports: Default::default(),
                tls_exports: Default::default(),
                object_sizes: Default::default(),
                export_symbols: Default::default(),
                export_versions: Default::default(),
                references: Default::default(),
                protected_exports: Default::default(),
                from_image: true,
                main_executable: false,
                export_ordinals: Default::default(),
                export_hints: Default::default(),
            });
        lib.exports.insert(m.symbol.clone());
        lib.exports.insert(format!("__imp_{}", m.symbol));
        if m.data {
            lib.data_exports.insert(m.symbol.clone());
        }
        if m.slot {
            lib.slot_exports.insert(m.symbol.clone());
        }
        if let Some(ordinal) = m.ordinal {
            lib.export_ordinals.insert(m.symbol.clone(), ordinal);
        } else {
            lib.export_hints.insert(m.symbol.clone(), m.hint);
        }
        if m.ordinal.is_none() && m.import_name != m.symbol {
            lib.export_symbols
                .insert(m.symbol.clone(), m.import_name.clone());
        }
    }
    libs.into_values().collect()
}

/// A COFF object's section headers and symbol records, without the
/// classification and relocation translation a link applies.
struct Shallow<'a> {
    bytes: &'a [u8],
    machine: u16,
    sects: Vec<Sect>,
    raw: Vec<Option<RawSym<'a>>>,
}

fn shallow(bytes: &[u8]) -> Option<Shallow<'_>> {
    if !is_coff_object(bytes) {
        return None;
    }
    let h = read_header(bytes).ok()?;
    Some(Shallow {
        bytes,
        machine: h.machine,
        sects: read_sections(bytes, &h).ok()?,
        raw: read_symbols(bytes, &h).ok()?,
    })
}

impl Shallow<'_> {
    fn externals(&self) -> impl Iterator<Item = &RawSym<'_>> {
        (self.raw.iter().flatten()).filter(|r| r.class == IMAGE_SYM_CLASS_EXTERNAL)
    }

    fn section_of(&self, r: &RawSym) -> Option<&Sect> {
        self.sects
            .get(usize::try_from(r.section).ok()?.checked_sub(1)?)
    }

    /// The external `name`'s record and section, when this object defines it.
    fn defined(&self, name: &str) -> Option<(&RawSym<'_>, &Sect)> {
        let r = self.externals().find(|r| r.name == name && r.section > 0)?;
        Some((r, self.section_of(r)?))
    }

    /// The symbol an image-relative relocation at `off` in `s` names.
    fn image_relative_at(&self, s: &Sect, off: u32) -> Option<&RawSym<'_>> {
        let nb = match self.machine {
            IMAGE_FILE_MACHINE_AMD64 => IMAGE_REL_AMD64_ADDR32NB,
            _ => IMAGE_REL_ARM64_ADDR32NB,
        };
        let sym = (0..s.nrelocs as usize).find_map(|k| {
            let p = s.reloc_off as usize + k * RELOCATION_SIZE;
            (u32le(self.bytes, p)? == off && u16le(self.bytes, p + 8)? == nb)
                .then(|| u32le(self.bytes, p + 4))?
        })?;
        self.raw.get(sym as usize)?.as_ref()
    }

    /// The NUL-terminated string at `r` plus `addend`.
    fn string_at(&self, r: &RawSym, addend: u32) -> Option<String> {
        let content = self.section_of(r)?.content(self.bytes).ok()?;
        let tail = content.get((r.value as usize).checked_add(addend as usize)?..)?;
        let end = tail.iter().position(|&c| c == 0)?;
        core::str::from_utf8(&tail[..end]).ok().map(str::to_string)
    }

    /// The import a traditional import member describes, its DLL left to
    /// the descriptor, and the names it references: `__imp_<symbol>` is an
    /// 8-byte import address table slot in `.idata$5` holding the RVA of a
    /// hint/name entry or an ordinal with bit 63 set; a `<symbol>` defined
    /// beside it is the call thunk of a code import, or, in `.idata$5`, the
    /// slot of a CONST one.
    fn traditional_import(&self) -> Option<(ImportMember, Vec<String>)> {
        let machine = match self.machine {
            IMAGE_FILE_MACHINE_AMD64 => NativeMachine::X86_64,
            IMAGE_FILE_MACHINE_ARM64 => NativeMachine::Aarch64,
            _ => return None,
        };
        let (symbol, s, at) = self.externals().find_map(|r| {
            let symbol = r.name.strip_prefix("__imp_")?;
            let s = self.section_of(r).filter(|s| s.name == ".idata$5")?;
            Some((symbol, s, r.value))
        })?;
        let content = s.content(self.bytes).ok()?;
        let slot = u64::from_le_bytes(content.get(at as usize..at as usize + 8)?.try_into().ok()?);
        let (import_name, ordinal, hint) = match self.image_relative_at(s, at) {
            Some(entry) => {
                let name = self.string_at(entry, (slot as u32).checked_add(2)?)?;
                let content = self.section_of(entry)?.content(self.bytes).ok()?;
                let hint = u16le(content, (entry.value as usize).checked_add(slot as usize)?);
                (name, None, hint.unwrap_or(0))
            }
            None if slot >> 63 == 1 => (symbol.to_string(), Some(slot as u16), 0),
            None => return None,
        };
        let references = (self.externals())
            .filter(|r| r.section == IMAGE_SYM_UNDEFINED)
            .map(|r| r.name.clone())
            .collect();
        let defined = self.defined(symbol).map(|(_, s)| s.name == ".idata$5");
        let import = ImportMember {
            machine,
            symbol: symbol.to_string(),
            dll: String::new(),
            import_name,
            ordinal,
            hint,
            data: defined != Some(false),
            slot: defined == Some(true),
        };
        Some((import, references))
    }

    /// The target and stored addend of the Name field (offset 12) of the
    /// import directory entry `symbol` defines in `.idata$2`.
    fn descriptor_name(&self, symbol: &str) -> Option<(&RawSym<'_>, u32)> {
        let (r, s) = self.defined(symbol).filter(|(_, s)| s.name == ".idata$2")?;
        let field = r.value.checked_add(12)?;
        let addend = u32le(s.content(self.bytes).ok()?, field as usize)?;
        Some((self.image_relative_at(s, field)?, addend))
    }
}

/// The imports an archive's traditional import members describe, the
/// `.idata$` layout of the PE/COFF specification's import tables that GNU
/// dlltool writes, one member per import. An import's DLL is the name the
/// import directory entry it references addresses, in the entry's member
/// or in the member defining that name. `symbols` is the archive's index;
/// without one every member's definitions are read. Returns the imports
/// for `machine` and the members read as them, in order.
pub fn traditional_imports(
    members: &[&[u8]],
    symbols: Option<&[Vec<String>]>,
    machine: NativeMachine,
) -> (Vec<ImportMember>, Vec<usize>) {
    let mut definer: BTreeMap<String, usize> = BTreeMap::new();
    let mut candidates = Vec::new();
    for (i, bytes) in members.iter().enumerate() {
        let names: Vec<String> = match symbols {
            Some(index) => index.get(i).cloned().unwrap_or_default(),
            None => (shallow(bytes).into_iter())
                .flat_map(|o| {
                    (o.externals().filter(|r| r.section > 0))
                        .map(|r| r.name.clone())
                        .collect::<Vec<_>>()
                })
                .collect(),
        };
        if names.iter().any(|n| n.starts_with("__imp_")) {
            candidates.push(i);
        }
        for n in names {
            definer.entry(n).or_insert(i);
        }
    }
    let read = |name: &str| shallow(members[*definer.get(name)?]);
    let dll_of = |descriptor: &str| -> Option<String> {
        let entry = read(descriptor)?;
        let (name, addend) = entry.descriptor_name(descriptor)?;
        if name.section > 0 {
            return entry.string_at(name, addend);
        }
        let holder = read(&name.name)?;
        holder.string_at(holder.defined(&name.name)?.0, addend)
    };
    let mut dlls: BTreeMap<String, Option<String>> = BTreeMap::new();
    let (mut imports, mut taken) = (Vec::new(), Vec::new());
    for i in candidates {
        let Some((mut import, references)) = (shallow(members[i]))
            .and_then(|o| o.traditional_import())
            .filter(|(import, _)| import.machine == machine)
        else {
            continue;
        };
        let dll = references.into_iter().find_map(|r| {
            let dll = dlls.entry(r).or_insert_with_key(|r| dll_of(r));
            dll.clone()
        });
        if let Some(dll) = dll {
            import.dll = dll;
            imports.push(import);
            taken.push(i);
        }
    }
    (imports, taken)
}

/// The PE header's offset of a PE image with `IMAGE_FILE_DLL` set.
fn pe_dll_header(bytes: &[u8]) -> Option<usize> {
    let pe = u32le(bytes, 0x3c)? as usize;
    let dll = bytes.starts_with(b"MZ")
        && bytes.get(pe..pe + 4) == Some(b"PE\0\0")
        && u16le(bytes, pe + 22)? & 0x2000 != 0;
    dll.then_some(pe)
}

pub fn is_pe_dll(bytes: &[u8]) -> bool {
    pe_dll_header(bytes).is_some()
}

/// A DLL input's exports: each name and its `__imp_`
/// slot, as data where the address lies in a section that is not executable.
pub fn parse_pe_dll(bytes: &[u8]) -> Result<super::object::SharedLibrary, C5Error> {
    let pe = pe_dll_header(bytes).ok_or_else(|| bad("not a PE DLL"))?;
    let machine = match need_u16(bytes, pe + 4, "PE header")? {
        IMAGE_FILE_MACHINE_AMD64 => NativeMachine::X86_64,
        IMAGE_FILE_MACHINE_ARM64 => NativeMachine::Aarch64,
        other => {
            return Err(unsupported(&format!(
                "DLL machine {other:#06x} is not IMAGE_FILE_MACHINE_AMD64 or \
                 IMAGE_FILE_MACHINE_ARM64"
            )));
        }
    };
    let opt = pe + 24;
    if need_u16(bytes, opt, "optional header")? != 0x20b {
        return Err(unsupported("a DLL whose optional header is not PE32+"));
    }
    let sect_table = opt + need_u16(bytes, pe + 20, "PE header")? as usize;
    // (rva, virtual size, file offset, executable) per section.
    let sections: Vec<(u32, u32, u32, bool)> = (0..need_u16(bytes, pe + 6, "PE header")?)
        .map(|i| sect_table + i as usize * 40)
        .map(|s| {
            Ok((
                need_u32(bytes, s + 12, "section header")?,
                need_u32(bytes, s + 8, "section header")?,
                need_u32(bytes, s + 20, "section header")?,
                need_u32(bytes, s + 36, "section header")? & 0x2000_0000 != 0,
            ))
        })
        .collect::<Result<_, C5Error>>()?;
    let section_of = |rva: u32| {
        (sections.iter()).find(|&&(start, size, _, _)| rva >= start && rva - start < size)
    };
    let at = |rva: u32| section_of(rva).map(|&(start, _, file, _)| (file + rva - start) as usize);
    let cstr = |rva: u32| -> Result<String, C5Error> {
        let off = at(rva).ok_or_else(|| bad("DLL export name outside every section"))?;
        let tail = bytes.get(off..).unwrap_or_default();
        let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        Ok(String::from_utf8_lossy(&tail[..end]).into_owned())
    };
    let mut lib = super::object::SharedLibrary {
        from_image: true,
        ..super::object::SharedLibrary::described(String::new(), machine)
    };
    let dir_rva = need_u32(bytes, opt + 112, "export directory")?;
    let dir_size = need_u32(bytes, opt + 116, "export directory")?;
    if dir_rva == 0 {
        return Ok(lib);
    }
    // An address inside the directory is a forwarder's `DLL.name` string.
    let forwarder = |rva: u32| rva >= dir_rva && rva - dir_rva < dir_size;
    let dir = at(dir_rva).ok_or_else(|| bad("DLL export directory outside every section"))?;
    lib.soname = cstr(need_u32(bytes, dir + 12, "export directory")?)?;
    let count = need_u32(bytes, dir + 24, "export directory")? as usize;
    let field = |k: usize| -> Result<usize, C5Error> {
        let rva = need_u32(bytes, dir + k, "export directory")?;
        at(rva).ok_or_else(|| bad("DLL export table outside every section"))
    };
    if count == 0 {
        return Ok(lib);
    }
    let (functions, names, ordinals) = (field(28)?, field(32)?, field(36)?);
    for i in 0..count {
        let name = cstr(need_u32(bytes, names + i * 4, "export name table")?)?;
        let ordinal = need_u16(bytes, ordinals + i * 2, "export ordinal table")? as usize;
        let rva = need_u32(bytes, functions + ordinal * 4, "export address table")?;
        if section_of(rva).is_some_and(|&(_, _, _, exec)| !exec) && !forwarder(rva) {
            lib.data_exports.insert(name.clone());
        }
        lib.exports.insert(format!("__imp_{name}"));
        lib.exports.insert(name);
    }
    Ok(lib)
}

/// Parse a COFF relocatable into the linker's native object model; a
/// machine-independent object takes `link`'s machine.
pub fn parse_native_coff(
    bytes: &[u8],
    link: Option<NativeMachine>,
) -> Result<NativeObject, C5Error> {
    let mut h = read_header(bytes)?;
    if h.machine == IMAGE_FILE_MACHINE_UNKNOWN {
        h.machine = match link {
            Some(NativeMachine::X86_64) => IMAGE_FILE_MACHINE_AMD64,
            Some(NativeMachine::Aarch64) => IMAGE_FILE_MACHINE_ARM64,
            None => {
                return Err(unsupported(
                    "a machine-independent COFF object takes the machine of a link",
                ));
            }
        };
    }
    let machine = match h.machine {
        IMAGE_FILE_MACHINE_AMD64 => NativeMachine::X86_64,
        IMAGE_FILE_MACHINE_ARM64 => NativeMachine::Aarch64,
        other => {
            return Err(unsupported(&format!(
                "COFF machine {other:#06x} is not IMAGE_FILE_MACHINE_AMD64 or \
                 IMAGE_FILE_MACHINE_ARM64"
            )));
        }
    };
    let mut sects = read_sections(bytes, &h)?;
    let raw = read_symbols(bytes, &h)?;
    let comdat = read_comdats(&raw, &sects, h.sym_size == 20);
    // An associative COMDAT section goes where the section it follows goes.
    let assoc: BTreeMap<usize, usize> = (comdat.iter().enumerate())
        .filter_map(|(k, c)| Some((k, c.as_ref()?.parent?)))
        .collect();
    // A constructor table is read for the entries the link runs, and its
    // bytes join the relocated read-only data, where its names and the
    // references into it resolve.
    for s in sects.iter_mut() {
        s.family = classify(s)?;
        s.init = init_table(&s.name).filter(|_| s.family != SectionFamily::Discard);
        if s.init.is_some() {
            s.family = SectionFamily::RelRo;
        }
    }
    for (&k, &parent) in &assoc {
        let p = sects.get(parent);
        if p.is_none_or(|p| p.family == SectionFamily::Discard && p.init.is_none()) {
            sects[k].family = SectionFamily::Discard;
            sects[k].init = None;
        }
    }
    let directives = read_directives(bytes, &sects)?;
    let blobs = concat_families(bytes, &mut sects)?;
    let (comdats, group_of) = comdat_groups(&comdat, &sects);
    let mut alternate_names = directives.alternate_names.clone();
    let mut weak_aliases = Vec::new();
    let mut symbols = decode_symbols(
        &raw,
        &sects,
        &directives,
        &mut alternate_names,
        &mut weak_aliases,
    )?;
    let relocs = translate_relocs(bytes, h.machine, &sects, &raw, &symbols, &group_of)?;
    let pe_unwind = read_unwind(bytes, h.machine, &sects, &raw)?;
    let guard_fids = read_guard_fids(bytes, &sects, &raw)?;
    let resources = read_resources(bytes, h.machine, &sects, &raw)?;
    // A forced reference archive selection resolves, as `ld -u` does.
    symbols.extend(directives.include_symbols());
    let tls_symbols = symbols
        .iter()
        .filter(|s| s.section == NativeSymSection::Tls && s.binding != STB_LOCAL)
        .map(|s| (s.name.clone(), s.value, s.size))
        .collect();
    Ok(NativeObject {
        unique: Default::default(),
        source: String::new(),
        sections: blobs.sections,
        discarded: blobs.discarded,
        exec_stack: false,
        undefined_notes: Default::default(),
        machine,
        text: blobs.text,
        text_align: blobs.text_align,
        rodata: blobs.rodata,
        rodata_align: blobs.rodata_align,
        relro: blobs.relro,
        relro_align: blobs.relro_align,
        data: blobs.data,
        data_align: blobs.data_align,
        bss_size: blobs.bss_size,
        bss_align: blobs.bss_align,
        tls_data: blobs.tls,
        tls_relocs: relocs.tls,
        tls_bss_size: blobs.tbss_size,
        tls_align: blobs.tls_align,
        symbols,
        text_relocs: relocs.text,
        relro_relocs: relocs.relro,
        data_relocs: relocs.data,
        init_funcs: relocs.init_funcs,
        dylibs: Vec::new(),
        import_dylib_map: Vec::new(),
        import_locals: Vec::new(),
        exports: directives.exports.clone(),
        export_aliases: directives.export_aliases.clone(),
        includes: directives.includes.clone(),
        tls_index_fixups: Vec::new(),
        macho_tlv_descriptors: Vec::new(),
        macho_tlv_fixups: Vec::new(),
        tls_symbols,
        macho_tlv_descriptor_syms: Vec::new(),
        elf_tpoff_fixups: Vec::new(),
        copy_relocs: Vec::new(),
        prologue_ends: Vec::new(),
        early_returns: Vec::new(),
        seh_rows: Vec::new(),
        unwind: Vec::new(),
        extern_data_names: Vec::new(),
        alternate_names,
        weak_aliases,
        comdats,
        default_libs: directives.default_libs.clone(),
        mismatch_keys: directives.mismatch_keys.clone(),
        section_merges: directives.section_merges.clone(),
        resources,
        export_forms: directives.export_forms.clone(),
        debug_info: Vec::new(),
        debug_abbrev: Vec::new(),
        debug_line: Vec::new(),
        debug_str: Vec::new(),
        debug_info_relocs: Vec::new(),
        debug_line_relocs: Vec::new(),
        debug_other: Vec::new(),
        compact_unwind: Vec::new(),
        eh_frame: None,
        pe_unwind,
        guard_fids,
    })
}

/// A COFF object assembled from its parts, for the reader's and the
/// linker's tests.
#[cfg(test)]
pub(crate) mod build {
    use alloc::vec::Vec;

    pub(crate) struct Sec {
        pub name: &'static str,
        pub flags: u32,
        pub content: Vec<u8>,
        /// `(offset, symbol index, type)`.
        pub relocs: Vec<(u32, u32, u16)>,
    }

    /// One symbol record and its auxiliary records.
    pub(crate) struct Sym {
        pub name: &'static str,
        pub value: u32,
        pub section: i16,
        pub typ: u16,
        pub class: u8,
        pub aux: Vec<[u8; 18]>,
    }

    pub(crate) fn sec(name: &'static str, flags: u32, content: &[u8]) -> Sec {
        Sec {
            name,
            flags,
            content: content.to_vec(),
            relocs: Vec::new(),
        }
    }

    pub(crate) fn sym(name: &'static str, value: u32, section: i16, class: u8) -> Sym {
        Sym {
            name,
            value,
            section,
            typ: 0,
            class,
            aux: Vec::new(),
        }
    }

    /// A section-definition symbol's auxiliary record.
    pub(crate) fn section_aux(len: u32, assoc: u16, selection: u8) -> [u8; 18] {
        let mut a = [0u8; 18];
        a[..4].copy_from_slice(&len.to_le_bytes());
        a[12..14].copy_from_slice(&assoc.to_le_bytes());
        a[14] = selection;
        a
    }

    /// A weak external's auxiliary record.
    pub(crate) fn weak_aux(tag: u32, search: u32) -> [u8; 18] {
        let mut a = [0u8; 18];
        a[..4].copy_from_slice(&tag.to_le_bytes());
        a[4..8].copy_from_slice(&search.to_le_bytes());
        a
    }

    pub(crate) fn object(machine: u16, secs: &[Sec], syms: &[Sym]) -> Vec<u8> {
        let mut strtab: Vec<u8> = alloc::vec![0; 4];
        let mut name8 = |name: &str, section: bool| -> [u8; 8] {
            let mut f = [0u8; 8];
            if name.len() <= 8 {
                f[..name.len()].copy_from_slice(name.as_bytes());
                return f;
            }
            let off = strtab.len();
            strtab.extend_from_slice(name.as_bytes());
            strtab.push(0);
            if section {
                let s = alloc::format!("/{off}");
                f[..s.len()].copy_from_slice(s.as_bytes());
            } else {
                f[4..].copy_from_slice(&(off as u32).to_le_bytes());
            }
            f
        };
        let mut body = Vec::new();
        let base = 20 + 40 * secs.len();
        let mut headers = Vec::new();
        for s in secs {
            let raw = base + body.len();
            let bss = s.flags & super::IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0;
            if !bss {
                body.extend_from_slice(&s.content);
            }
            let rel = base + body.len();
            for &(at, sym, t) in &s.relocs {
                body.extend_from_slice(&at.to_le_bytes());
                body.extend_from_slice(&sym.to_le_bytes());
                body.extend_from_slice(&t.to_le_bytes());
            }
            let mut h = Vec::new();
            h.extend_from_slice(&name8(s.name, true));
            h.extend_from_slice(&[0; 8]);
            h.extend_from_slice(&(s.content.len() as u32).to_le_bytes());
            h.extend_from_slice(&(if bss { 0 } else { raw as u32 }).to_le_bytes());
            h.extend_from_slice(&(rel as u32).to_le_bytes());
            h.extend_from_slice(&[0; 4]);
            h.extend_from_slice(&(s.relocs.len() as u16).to_le_bytes());
            h.extend_from_slice(&[0; 2]);
            h.extend_from_slice(&s.flags.to_le_bytes());
            headers.push(h);
        }
        let symtab = base + body.len();
        let mut nsyms = 0u32;
        for s in syms {
            body.extend_from_slice(&name8(s.name, false));
            body.extend_from_slice(&s.value.to_le_bytes());
            body.extend_from_slice(&s.section.to_le_bytes());
            body.extend_from_slice(&s.typ.to_le_bytes());
            body.push(s.class);
            body.push(s.aux.len() as u8);
            for a in &s.aux {
                body.extend_from_slice(a);
            }
            nsyms += 1 + s.aux.len() as u32;
        }
        let len = strtab.len() as u32;
        strtab[..4].copy_from_slice(&len.to_le_bytes());
        body.extend_from_slice(&strtab);
        let mut o = Vec::new();
        o.extend_from_slice(&machine.to_le_bytes());
        o.extend_from_slice(&(secs.len() as u16).to_le_bytes());
        o.extend_from_slice(&[0; 4]);
        o.extend_from_slice(&(symtab as u32).to_le_bytes());
        o.extend_from_slice(&nsyms.to_le_bytes());
        o.extend_from_slice(&[0; 4]);
        for h in headers {
            o.extend_from_slice(&h);
        }
        o.extend_from_slice(&body);
        o
    }
}

#[cfg(test)]
mod tests {
    use super::build::{Sec, object, sec, section_aux, sym, weak_aux};
    use super::*;

    /// A module-definition file's exports become `/EXPORT:` options: an
    /// alias, an ordinal with `NONAME`, `DATA` and `PRIVATE`, with comments
    /// and a spaced `=` and `@`; `LIBRARY` names the image.
    #[test]
    fn a_module_definition_file_reads_as_export_options() {
        let text = "; probe\nLIBRARY \"probe.dll\"\nEXPORTS\n  zeta @5\n  beta @ 2 NONAME ; by ordinal\n\
                    gamma DATA\n  delta PRIVATE\n  outer = inner\n";
        let (obj, name) =
            module_definition(text, super::super::object::NativeMachine::X86_64).unwrap();
        assert_eq!(name.as_deref(), Some("probe.dll"));
        assert_eq!(obj.exports, ["zeta", "beta", "gamma", "delta"]);
        assert_eq!(obj.export_aliases.len(), 1);
        assert_eq!(
            (
                obj.export_aliases[0].name.as_str(),
                obj.export_aliases[0].target.as_str()
            ),
            ("outer", "inner")
        );
        let form = |n: &str| obj.export_forms.iter().find(|f| f.name == n).cloned();
        assert_eq!(
            form("beta").map(|f| (f.ordinal, f.noname)),
            Some((Some(2), true))
        );
        assert_eq!(
            form("zeta").map(|f| (f.ordinal, f.noname)),
            Some((Some(5), false))
        );
        assert!(form("delta").is_some_and(|f| f.private && f.ordinal.is_none()));
        let err = module_definition(
            "EXPORTS\n f\nSTACKSIZE 4096\n",
            super::super::object::NativeMachine::X86_64,
        );
        assert!(err.unwrap_err().to_string().contains("`STACKSIZE`"));
    }

    /// As the description of a DLL to import from, a module-definition file
    /// gives every export but a PRIVATE one, DATA ones as data and NONAME
    /// ones by ordinal; a statement keyword is in a single case, so the
    /// mixed-case names `HeapSize` and `Version` are exports.
    #[test]
    fn a_module_definition_file_describes_a_dll() {
        let text = "LIBRARY \"probe.dll\"\nEXPORTS\n  HeapSize\n  Version\n  zeta @5\n\
                    beta @ 2 NONAME\n  gamma DATA\n  delta PRIVATE\n  outer = inner\n";
        let lib =
            module_definition_library(text, super::super::object::NativeMachine::Aarch64).unwrap();
        assert_eq!(lib.soname, "probe.dll");
        let names: Vec<&str> = lib.exports.iter().map(String::as_str).collect();
        assert_eq!(
            names,
            ["HeapSize", "Version", "beta", "gamma", "outer", "zeta"]
        );
        assert_eq!(lib.data_exports.iter().collect::<Vec<_>>(), ["gamma"]);
        assert_eq!(lib.export_ordinals.get("beta"), Some(&2));
        assert!(!lib.export_ordinals.contains_key("zeta"));
        let (obj, _) =
            module_definition(text, super::super::object::NativeMachine::X86_64).unwrap();
        assert!(obj.exports.iter().any(|e| e == "HeapSize"));
        let err =
            module_definition_library("EXPORTS\n f\n", super::super::object::NativeMachine::X86_64);
        assert!(err.unwrap_err().to_string().contains("no `LIBRARY`"));
    }

    const TEXT: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | 0x0050_0000;
    const RDATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | 0x0040_0000;
    const DATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_WRITE | 0x0040_0000;
    const AMD64: u16 = IMAGE_FILE_MACHINE_AMD64;

    fn with(mut s: Sec, relocs: &[(u32, u32, u16)]) -> Sec {
        s.relocs = relocs.to_vec();
        s
    }

    fn parse(secs: &[Sec], syms: &[super::build::Sym]) -> Result<NativeObject, C5Error> {
        parse_native_coff(&object(AMD64, secs, syms), None)
    }

    /// A section with no `IMAGE_SCN_ALIGN_*` field is 16-aligned, and one
    /// with `IMAGE_SCN_TYPE_NO_PAD` 1-aligned.
    #[test]
    fn a_section_without_an_alignment_is_sixteen_aligned() {
        let plain = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_WRITE;
        for (flags, want) in [(plain, 16), (plain | IMAGE_SCN_TYPE_NO_PAD, 1)] {
            let o = parse(
                &[sec(".data", DATA, &[1]), sec(".data$b", flags, &[2])],
                &[sym("second", 0, 2, IMAGE_SYM_CLASS_EXTERNAL)],
            )
            .unwrap();
            let second = o.symbols.iter().find(|s| s.name == "second").unwrap();
            assert_eq!(second.value, want, "flags {flags:#x}");
        }
    }

    /// `REL32_k` measures from `k` bytes past the field's end, which the
    /// psABI's `S + A - P` carries in the addend; an address keeps the
    /// field's value as its addend.
    #[test]
    fn each_amd64_form_keeps_the_field_value_as_its_addend() {
        let mut code = alloc::vec![0u8; 24];
        code[4..8].copy_from_slice(&8i32.to_le_bytes());
        code[12..16].copy_from_slice(&(-2i32).to_le_bytes());
        let mut table = alloc::vec![0u8; 12];
        table[..8].copy_from_slice(&16u64.to_le_bytes());
        table[8..12].copy_from_slice(&4u32.to_le_bytes());
        let o = parse(
            &[
                with(
                    sec(".text$mn", TEXT, &code),
                    &[(4, 1, 4), (12, 1, 5), (20, 1, 9)],
                ),
                with(sec(".rdata", RDATA, &table), &[(0, 0, 1), (8, 0, 3)]),
            ],
            &[
                sym("f", 0, 1, IMAGE_SYM_CLASS_EXTERNAL),
                sym("g", 0, 0, IMAGE_SYM_CLASS_EXTERNAL),
            ],
        )
        .unwrap();
        let text: Vec<_> = o
            .text_relocs
            .iter()
            .map(|r| (r.offset, r.rtype, r.addend))
            .collect();
        assert_eq!(
            text,
            [
                (4, R_X86_64_PC32, 4),
                (12, R_X86_64_PC32, -7),
                (20, R_X86_64_PC32, -9)
            ]
        );
        let ro: Vec<_> = o.relro_relocs.iter().map(|r| (r.rtype, r.addend)).collect();
        assert_eq!(
            ro,
            [(R_X86_64_64, 16), (R_PE_ADDR32NB, 4)],
            "relocated `.rdata` is relro"
        );
        assert_eq!(o.symbols[o.text_relocs[0].sym_idx].name, "g");
        assert_eq!(o.symbols[o.relro_relocs[0].sym_idx].name, "f");
    }

    /// A section-definition symbol is the section's start, which a
    /// relocation naming it plus the field's offset reaches; a symbol in a
    /// later section of the family takes that section's place in its blob.
    #[test]
    fn a_section_symbol_names_its_section_start() {
        let mut def = sym(".rdata", 0, 2, IMAGE_SYM_CLASS_STATIC);
        def.aux.push(section_aux(4, 0, 0));
        let rdata1 = IMAGE_SCN_CNT_INITIALIZED_DATA | 0x0010_0000;
        let o = parse(
            &[
                sec(".rdata", rdata1, b"abc"),
                sec(".rdata", rdata1, b"xyzw"),
                with(sec(".text", TEXT, &[0; 8]), &[(0, 0, 4)]),
            ],
            &[def, sym("s", 2, 2, IMAGE_SYM_CLASS_STATIC)],
        )
        .unwrap();
        let section = &o.symbols[1];
        assert_eq!(
            (section.name.as_str(), section.section),
            ("", NativeSymSection::RoData)
        );
        assert_eq!(
            section.value, 3,
            "the second `.rdata` follows the first's 3 bytes"
        );
        assert_eq!(o.symbols[3].value, 5);
        assert_eq!(o.rodata, b"abcxyzw");
    }

    /// A weak external stands for its default: a definition, address 0 (a
    /// weak reference) or another external, which the link takes when
    /// nothing defines the name.
    #[test]
    fn a_weak_external_takes_its_default() {
        let mut defined = sym("w", 0, 0, IMAGE_SYM_CLASS_WEAK_EXTERNAL);
        defined.aux.push(weak_aux(0, 3));
        let mut zero = sym("z", 0, 0, IMAGE_SYM_CLASS_WEAK_EXTERNAL);
        zero.aux.push(weak_aux(3, 3));
        let mut alias = sym("a", 0, 0, IMAGE_SYM_CLASS_WEAK_EXTERNAL);
        alias.aux.push(weak_aux(8, 2));
        let o = parse(
            &[sec(".text", TEXT, &[0xC3; 4])],
            &[
                sym(".weak.w.default", 2, 1, IMAGE_SYM_CLASS_EXTERNAL),
                defined,
                sym(".weak.z.default", 0, -1, IMAGE_SYM_CLASS_EXTERNAL),
                zero,
                alias,
                sym("target", 0, 0, IMAGE_SYM_CLASS_EXTERNAL),
            ],
        )
        .unwrap();
        let w = &o.symbols[2];
        assert_eq!(
            (w.name.as_str(), w.section, w.value, w.binding),
            ("w", NativeSymSection::Text, 2, STB_WEAK)
        );
        let z = &o.symbols[5];
        assert_eq!((z.section, z.binding), (NativeSymSection::Undef, STB_WEAK));
        assert_eq!(o.symbols[7].binding, STB_GLOBAL);
        assert_eq!(o.alternate_names, [("a".to_string(), "target".to_string())]);
    }

    /// `.drectve`: `/alternatename:` names a stand-in, `-aligncomm:` a
    /// common symbol's alignment, `/merge:` a section merge, `/GUARDSYM:` and
    /// `/ThrowingNew` nothing; an option the linker does not carry out is
    /// refused by name.
    #[test]
    fn directives_name_stand_ins_and_common_alignment() {
        let drectve = IMAGE_SCN_LNK_INFO | IMAGE_SCN_LNK_REMOVE;
        let text = b"   /DEFAULTLIB:\"LIBCMT\" /alternatename:__isa=__isa_default -aligncomm:c,4 \
                     /merge:minATL=.rdata /GUARDSYM:c,S /ThrowingNew";
        let o = parse(
            &[sec(".drectve", drectve, text)],
            &[sym("c", 3, 0, IMAGE_SYM_CLASS_EXTERNAL)],
        )
        .unwrap();
        assert_eq!(
            o.alternate_names,
            [("__isa".to_string(), "__isa_default".to_string())]
        );
        let c = &o.symbols[1];
        assert_eq!(
            (c.section, c.size, c.value),
            (NativeSymSection::Common, 3, 16)
        );
        assert_eq!(o.discarded, [(".drectve".to_string(), text.len() as u64)]);
        assert_eq!(
            o.section_merges,
            [("minATL".to_string(), ".rdata".to_string())]
        );
        for refused in [
            "/SECTION:.a,R",
            "/MERGE:.a",
            "/EXPORT:f,@0",
            "/EXPORT:f,NONAME",
            "/EXPORT:=g",
            "/GUARDSYM:c",
            "/ThrowingNew:x",
        ] {
            let err = parse(&[sec(".drectve", drectve, refused.as_bytes())], &[]).unwrap_err();
            assert!(err.to_string().contains(&format!("`{refused}`")), "{err}");
        }
    }

    /// `/EXPORT:`, `-export:` (gcc quotes the name), `/INCLUDE:` and `/DEFAULTLIB:`
    /// reach the link, whatever the section's flags; `/EXPORT:name=target`
    /// exports a definition under another name or forwards it to a DLL.
    #[test]
    fn directives_export_include_and_name_libraries() {
        // GNU as gives `.drectve` the flags of writable data.
        let gnu_as = DATA;
        let text = b" /INCLUDE:forced /DEFAULTLIB:\"user32\" /EXPORT:f /EXPORT:d,DATA \
                     -export:\"g\",data /defaultlib:extra.lib /EXPORT:h=k.h,DATA";
        let o = parse(&[sec(".drectve", gnu_as, text)], &[]).unwrap();
        assert!(o.data.is_empty() && o.discarded.len() == 1);
        assert_eq!(o.exports, ["f", "d", "g"]);
        let forward = ExportAlias {
            name: "h".into(),
            target: "k.h".into(),
            data: true,
        };
        assert_eq!(o.export_aliases, [forward]);
        assert_eq!(o.default_libs, ["user32", "extra.lib"]);
        let forced = o.symbols.last().unwrap();
        assert_eq!(
            (forced.name.as_str(), forced.section, forced.binding),
            ("forced", NativeSymSection::Undef, STB_GLOBAL)
        );
        // `#pragma detect_mismatch` and every cl C++ object write these.
        let text = b"/FAILIFMISMATCH:\"_MSC_VER=1900\" /FAILIFMISMATCH:\"probe=1\"";
        let m = parse(&[sec(".drectve", gnu_as, text)], &[]).unwrap();
        let pairs = [("_MSC_VER", "1900"), ("probe", "1")].map(|(k, v)| (k.into(), v.into()));
        assert_eq!(m.mismatch_keys, pairs);
    }

    #[test]
    fn import_members_name_their_dll_and_export() {
        let member = |kinds: u16, names: &[u8]| {
            let mut m = alloc::vec![0, 0, 0xFF, 0xFF, 0, 0];
            m.extend_from_slice(&AMD64.to_le_bytes());
            m.extend_from_slice(&[0; 4]);
            m.extend_from_slice(&(names.len() as u32).to_le_bytes());
            m.extend_from_slice(&[0; 2]);
            m.extend_from_slice(&kinds.to_le_bytes());
            m.extend_from_slice(names);
            m
        };
        let code = member(1 << 2, b"GetTickCount\0KERNEL32.dll\0");
        let data = member(1 | (3 << 2), b"_obj@4\0lib.dll\0");
        assert!(is_coff_import_member(&code) && !is_coff_object(&code));
        let (c, d) = (
            parse_import_member(&code).unwrap().unwrap(),
            parse_import_member(&data).unwrap().unwrap(),
        );
        assert_eq!(
            (c.dll.as_str(), c.import_name.as_str(), c.data),
            ("KERNEL32.dll", "GetTickCount", false)
        );
        assert_eq!(
            (d.symbol.as_str(), d.import_name.as_str(), d.data),
            ("_obj@4", "obj", true)
        );
        let libs = import_libraries(&[c, d]);
        let names: Vec<_> = libs.iter().map(|l| l.soname.as_str()).collect();
        assert_eq!(names, ["KERNEL32.dll", "lib.dll"]);
        assert!(libs[0].exports.contains("__imp_GetTickCount"));
        assert!(libs[1].data_exports.contains("_obj@4"));
        assert_eq!(libs[1].export_symbols["_obj@4"], "obj");
        assert!(libs[1].slot_exports.is_empty());
        // A CONST import's own name is its slot.
        let k = parse_import_member(&member(2 | (1 << 2), b"KdDebuggerEnabled\0ntoskrnl.exe\0"));
        let k = import_libraries(&[k.unwrap().unwrap()]);
        assert!(k[0].data_exports.contains("KdDebuggerEnabled"));
        assert!(k[0].slot_exports.contains("KdDebuggerEnabled"));
        let mut by_ordinal = member(0, b"f\0a.dll\0");
        by_ordinal[16] = 7;
        let o = parse_import_member(&by_ordinal).unwrap().unwrap();
        assert_eq!(o.ordinal, Some(7));
        assert_eq!(import_libraries(&[o])[0].export_ordinals["f"], 7);
    }

    /// GNU dlltool's import library: a head member with the import
    /// directory entry, whose Name field addresses the DLL name the tail
    /// member defines, and a member per import, whose `.idata$5` slot holds
    /// a hint/name RVA or an ordinal and whose `.idata$` sections name no
    /// content type. Each import member reads as its import, with the
    /// archive index or without; another object stays a member.
    #[test]
    fn traditional_import_members_read_as_their_imports() {
        const IDATA: u32 = 0xC030_0000;
        const IDATA_CNT: u32 = IDATA | IMAGE_SCN_CNT_INITIALIZED_DATA;
        const NB: u16 = IMAGE_REL_AMD64_ADDR32NB;
        let ext = IMAGE_SYM_CLASS_EXTERNAL;
        let head = object(
            AMD64,
            &[
                with(
                    sec(".idata$2", IDATA_CNT, &[0; 20]),
                    &[(0, 0, NB), (12, 3, NB), (16, 1, NB)],
                ),
                sec(".idata$5", IDATA_CNT, &[]),
                sec(".idata$4", IDATA_CNT, &[]),
            ],
            &[
                sym(".idata$4", 0, 3, IMAGE_SYM_CLASS_STATIC),
                sym(".idata$5", 0, 2, IMAGE_SYM_CLASS_STATIC),
                sym("_head_libk_a", 0, 1, ext),
                sym("__libk_a_iname", 0, 0, ext),
            ],
        );
        let tail = object(
            AMD64,
            &[
                sec(".idata$4", IDATA_CNT, &[0; 8]),
                sec(".idata$5", IDATA_CNT, &[0; 8]),
                sec(".idata$7", IDATA_CNT, b"k.exe\0\0\0"),
            ],
            &[sym("__libk_a_iname", 0, 3, ext)],
        );
        // `thunk` defines `symbol` as a `jmp *__imp_<symbol>(%rip)`.
        let stub = |symbol: &'static str, imp, export: &str, thunk: bool, ordinal: Option<u64>| {
            let slot = ordinal.map_or(0, |n| 1 << 63 | n).to_le_bytes();
            let by_name: &[(u32, u32, u16)] = if ordinal.is_none() {
                &[(0, 0, NB)]
            } else {
                &[]
            };
            let mut secs = alloc::vec![
                with(sec(".idata$7", IDATA, &[0; 4]), &[(0, 2, NB)]),
                with(sec(".idata$5", IDATA, &slot), by_name),
                with(sec(".idata$4", IDATA, &slot), by_name),
                sec(
                    ".idata$6",
                    IDATA,
                    &[&[0, 0], export.as_bytes(), b"\0"].concat()
                ),
            ];
            let mut syms = alloc::vec![
                sym(".idata$6", 0, 4, IMAGE_SYM_CLASS_STATIC),
                sym(imp, 0, 2, ext),
                sym("_head_libk_a", 0, 0, ext),
            ];
            if thunk {
                let jmp = [0xFF, 0x25, 0, 0, 0, 0, 0x90, 0x90];
                secs.push(with(
                    sec(".text", TEXT, &jmp),
                    &[(2, 1, IMAGE_REL_AMD64_REL32)],
                ));
                syms.push(sym(symbol, 0, 5, ext));
            }
            object(AMD64, &secs, &syms)
        };
        let other = object(
            AMD64,
            &[sec(".text", TEXT, &[0xC3])],
            &[sym("f", 0, 1, ext)],
        );
        let members = [
            head,
            stub("Dbg", "__imp_Dbg", "Dbg", true, None),
            stub("Tick", "__imp_Tick", "Tick", false, None),
            stub("Alias", "__imp_Alias", "Real", true, None),
            stub("Ord", "__imp_Ord", "", true, Some(7)),
            tail,
            other,
        ];
        let bytes: Vec<&[u8]> = members.iter().map(|m| &m[..]).collect();
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let index = [
            names(&["_head_libk_a"]),
            names(&["Dbg", "__imp_Dbg"]),
            names(&["__imp_Tick"]),
            names(&["Alias", "__imp_Alias"]),
            names(&["Ord", "__imp_Ord"]),
            names(&["__libk_a_iname"]),
            names(&["f"]),
        ];
        for symbols in [None, Some(&index[..])] {
            let (imports, taken) = traditional_imports(&bytes, symbols, NativeMachine::X86_64);
            assert_eq!(taken, [1, 2, 3, 4], "{symbols:?}");
            let read: Vec<_> = (imports.iter())
                .map(|i| (i.symbol.as_str(), i.dll.as_str(), i.import_name.as_str()))
                .collect();
            assert_eq!(
                read,
                [
                    ("Dbg", "k.exe", "Dbg"),
                    ("Tick", "k.exe", "Tick"),
                    ("Alias", "k.exe", "Real"),
                    ("Ord", "k.exe", "Ord")
                ]
            );
            let kinds: Vec<_> = imports.iter().map(|i| (i.ordinal, i.data)).collect();
            assert_eq!(
                kinds,
                [(None, false), (None, true), (None, false), (Some(7), false)]
            );
        }
        let arm64 = traditional_imports(&bytes, None, NativeMachine::Aarch64);
        assert!(arm64.0.is_empty(), "another machine's imports");
    }

    /// A common symbol without `-aligncomm` aligns to its size's power of
    /// two, at most 32, as link.exe and lld align one.
    #[test]
    fn a_common_symbol_takes_its_natural_alignment() {
        let o = parse(
            &[],
            &[
                sym("small", 6, 0, IMAGE_SYM_CLASS_EXTERNAL),
                sym("large", 100, 0, IMAGE_SYM_CLASS_EXTERNAL),
            ],
        )
        .unwrap();
        let aligns: Vec<_> = o.symbols[1..].iter().map(|s| (s.size, s.value)).collect();
        assert_eq!(aligns, [(6, 8), (100, 32)]);
    }

    /// The TEB sequence: `_tls_index` is read as the data object it is,
    /// `SECREL` of a variable is its local-exec offset.
    #[test]
    fn a_thread_local_access_takes_the_teb_model() {
        let tls = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_WRITE | 0x0030_0000;
        let mut code = alloc::vec![0x8B, 0x0D, 0, 0, 0, 0, 0x8B, 0x80];
        code.extend_from_slice(&4i32.to_le_bytes());
        code.extend_from_slice(&[0x8B, 0x80, 0, 0, 0, 0]);
        let o = parse(
            &[
                sec(".tls$", tls, &[1, 0, 0, 0, 2, 0, 0, 0]),
                with(
                    sec(".text", TEXT, &code),
                    &[(2, 1, 4), (8, 0, 0xB), (14, 2, 0xB)],
                ),
            ],
            &[
                sym("t", 0, 1, IMAGE_SYM_CLASS_EXTERNAL),
                sym("_tls_index", 0, 0, IMAGE_SYM_CLASS_EXTERNAL),
                sym("other", 0, 0, IMAGE_SYM_CLASS_EXTERNAL),
            ],
        )
        .unwrap();
        let tls: Vec<_> = (o.text_relocs.iter())
            .map(|r| {
                (
                    r.offset,
                    o.symbols[r.sym_idx].name.as_str(),
                    r.rtype,
                    r.addend,
                )
            })
            .collect();
        assert_eq!(
            tls,
            [
                (2, "_tls_index", R_X86_64_PC32, -4),
                (8, "t", R_X86_64_TPOFF32, 4),
                (14, "other", R_X86_64_TPOFF32, 0)
            ]
        );
        assert_eq!(o.tls_data, [1, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(o.tls_symbols, [("t".to_string(), 0, 0)]);
    }

    /// GNU's `.ctors` and the C runtime's `.CRT$XCU` list constructors, each
    /// entry the address of a function; the link materializes the array, and
    /// the tables' bytes join the relocated read-only data, so their names
    /// and the references into them have addresses.
    #[test]
    fn constructor_tables_become_init_entries() {
        let mut entry = alloc::vec![0u8; 8];
        entry[..8].copy_from_slice(&1u64.to_le_bytes());
        let o = parse(
            &[
                sec(".text", TEXT, &[0xC3; 4]),
                with(sec(".ctors", DATA, &entry), &[(0, 0, 1)]),
                with(sec(".CRT$XCU", RDATA, &[0; 8]), &[(0, 0, 1)]),
            ],
            &[sym(".text", 0, 1, IMAGE_SYM_CLASS_STATIC)],
        )
        .unwrap();
        let entries: Vec<_> = (o.init_funcs.iter())
            .map(|f| (f.table.clone(), f.target.clone()))
            .collect();
        let crt = InitTable::Crt("CU".into());
        let text = InitTarget::Text;
        assert_eq!(entries, [(crt, text(0)), (InitTable::Init(None), text(1))]);
        assert!(o.data.is_empty() && o.relro.len() >= 16, "{:?}", o.relro);
        assert_eq!(o.relro_relocs.len(), 2);
    }

    /// Debug tables, `.pdata`, link-time metadata and an associative section
    /// whose parent is dropped carry nothing into the merged image; `.xdata`
    /// joins the read-only data its entries name.
    #[test]
    fn metadata_and_unwind_sections_are_dropped() {
        let comdat = RDATA | IMAGE_SCN_LNK_COMDAT;
        let mut x = sym(".xdata", 0, 3, IMAGE_SYM_CLASS_STATIC);
        x.aux.push(section_aux(4, 2, 0));
        let mut assoc = sym("$assoc", 0, 4, IMAGE_SYM_CLASS_STATIC);
        assoc.name = ".rdata";
        assoc
            .aux
            .push(section_aux(4, 2, IMAGE_COMDAT_SELECT_ASSOCIATIVE));
        let o = parse(
            &[
                sec(".debug$S", RDATA | IMAGE_SCN_MEM_DISCARDABLE, &[1; 4]),
                sec(".pdata", RDATA, &[2; 4]),
                sec(".xdata", RDATA, &[3; 4]),
                sec(".rdata", comdat, &[4; 4]),
                sec(".llvm_addrsig", IMAGE_SCN_LNK_REMOVE, &[]),
            ],
            &[x, assoc],
        )
        .unwrap();
        let dropped: Vec<_> = o.discarded.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(dropped, [".debug$S", ".pdata", ".rdata", ".llvm_addrsig"]);
        assert_eq!(o.rodata, [3; 4]);
    }

    /// A section with no content-type flag takes it from its group name,
    /// `.text` code and `.bss` zero fill, and is otherwise initialized data
    /// its memory flags place: GNU dlltool's `.idata$7` (read, write)
    /// writable, an MSVC COMDAT with no flag besides read-only, relocated
    /// in the relro stream when it carries relocations.
    #[test]
    fn a_section_without_a_content_type_is_placed_by_name_and_memory_flags() {
        const READ: u32 = 0x4000_0000;
        let mut leader = sym("x$fo$", 0, 5, IMAGE_SYM_CLASS_STATIC);
        leader.aux.push(section_aux(8, 0, 2));
        let o = parse(
            &[
                sec(
                    ".idata$7",
                    READ | IMAGE_SCN_MEM_WRITE | 0x0030_0000,
                    &[1; 4],
                ),
                sec(".text$x", READ, &[0xC3]),
                sec(".bss$x", READ | IMAGE_SCN_MEM_WRITE, &[0; 8]),
                with(
                    sec(".rdata$r", READ, &[0; 8]),
                    &[(0, 2, IMAGE_REL_AMD64_ADDR64)],
                ),
                sec("x$fo$", IMAGE_SCN_LNK_COMDAT, &[2; 8]),
            ],
            &[leader, sym("f", 0, 2, IMAGE_SYM_CLASS_EXTERNAL)],
        )
        .unwrap();
        let families: Vec<_> = o
            .sections
            .iter()
            .map(|s| (s.name.as_str(), s.family))
            .collect();
        assert_eq!(
            families,
            [
                (".idata$7", SectionFamily::Data),
                (".text$x", SectionFamily::Text),
                (".bss$x", SectionFamily::Bss),
                (".rdata$r", SectionFamily::RelRo),
                ("x$fo$", SectionFamily::RoData),
            ]
        );
        assert_eq!(
            (o.data, o.text, o.rodata),
            (alloc::vec![1; 4], alloc::vec![0xC3], alloc::vec![2; 8])
        );
    }

    /// A form the linker has no translation for, and a machine it does not
    /// read, are refused by name.
    #[test]
    fn unsupported_forms_are_refused_by_name() {
        let err = parse(
            &[with(sec(".text", TEXT, &[0; 8]), &[(0, 0, 0xA)])],
            &[sym("s", 0, 0, IMAGE_SYM_CLASS_EXTERNAL)],
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("IMAGE_REL_AMD64_SECTION against `s`"), "{err}");
        assert!(err.ends_with("[B4001] [unsupported]"), "{err}");
        let err = parse_native_coff(&object(0x014C, &[], &[]), None)
            .unwrap_err()
            .to_string();
        assert!(err.contains("COFF machine 0x014c"), "{err}");
        assert!(!is_coff_object(&object(0x014C, &[], &[])));
        assert!(is_coff_object(&object(AMD64, &[], &[])));
        let any = object(IMAGE_FILE_MACHINE_UNKNOWN, &[], &[]);
        assert!(is_coff_object(&any) && parse_native_coff(&any, None).is_err());
        let o = parse_native_coff(&any, Some(NativeMachine::Aarch64)).unwrap();
        assert_eq!(o.machine, NativeMachine::Aarch64);
    }

    /// arm64 keeps an instruction form's addend in its immediate, in bytes
    /// (an `adrp`'s too); a branch's form follows its opcode, an in-page
    /// offset's its access size, and `SECREL` of a thread-local takes the
    /// local-exec form.
    #[test]
    fn each_arm64_form_reads_its_addend_from_the_instruction() {
        let words: [u32; 10] = [
            0x9400_0002,                        // bl .+8: BRANCH26
            0x1400_0000,                        // b: BRANCH26
            0x9000_0008 | (2 << 29) | (1 << 5), // adrp x8, sym+6
            0xF940_0508,                        // ldr x8, [x8, #8]: PAGEOFFSET_12L
            0x3940_0508,                        // ldrb w8, [x8, #1]
            0x5400_0040,                        // b.eq .+8: BRANCH19
            0x3600_0040,                        // tbz w0, #0, .+8: BRANCH14
            0x9140_0108,                        // add x8, x8, #0, lsl #12: SECREL_HIGH12A
            0xB940_0109,                        // ldr w9, [x8, #0]: SECREL_LOW12L
            0,                                  // REL32
        ];
        let code: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let relocs = [
            (0, 0, 0x3),
            (4, 0, 0x3),
            (8, 0, 0x4),
            (12, 0, 0x7),
            (16, 0, 0x7),
            (20, 0, 0xF),
            (24, 0, 0x10),
            (28, 1, 0xA),
            (32, 1, 0xB),
            (36, 0, 0x11),
        ];
        let tls = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_WRITE | 0x0030_0000;
        let o = parse_native_coff(
            &object(
                IMAGE_FILE_MACHINE_ARM64,
                &[
                    with(sec(".text", TEXT, &code), &relocs),
                    sec(".tls$", tls, &[0; 4]),
                ],
                &[
                    sym("f", 0, 0, IMAGE_SYM_CLASS_EXTERNAL),
                    sym("t", 0, 2, IMAGE_SYM_CLASS_EXTERNAL),
                ],
            ),
            None,
        )
        .unwrap();
        use crate::c5::object::elf_reloc_types::*;
        let got: Vec<_> = o.text_relocs.iter().map(|r| (r.rtype, r.addend)).collect();
        assert_eq!(
            got,
            [
                (R_AARCH64_CALL26, 8),
                (R_AARCH64_JUMP26, 0),
                (R_AARCH64_ADR_PREL_PG_HI21, 6),
                (R_AARCH64_LDST64_ABS_LO12_NC, 8),
                (R_AARCH64_LDST8_ABS_LO12_NC, 1),
                (R_AARCH64_CONDBR19, 8),
                (R_AARCH64_TSTBR14, 8),
                (R_AARCH64_TLSLE_ADD_TPREL_HI12, 0),
                (R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC, 0),
                (R_AARCH64_PREL32, -4),
            ]
        );
    }

    /// A COMDAT section and its associative ones form a group keyed by its first
    /// external symbol; a static leader forms none.
    #[test]
    fn comdat_sections_group_under_their_leader() {
        let comdat = IMAGE_SCN_LNK_COMDAT;
        let def = |name, n: i16, aux| {
            let mut s = sym(name, 0, n, IMAGE_SYM_CLASS_STATIC);
            s.aux.push(aux);
            s
        };
        let o = parse(
            &[
                sec(".text$mn", TEXT | comdat, &[0xC3; 4]),
                sec(".rdata", RDATA | comdat, &[1; 8]),
                sec(".rdata", RDATA | comdat, &[2; 8]),
                sec(".rdata$a", RDATA | comdat, &[3; 4]),
            ],
            &[
                def(".text$mn", 1, section_aux(4, 0, 1)),
                def(".rdata", 2, section_aux(8, 0, 2)),
                def(".rdata", 3, section_aux(8, 0, 2)),
                def(
                    ".rdata$a",
                    4,
                    section_aux(4, 2, IMAGE_COMDAT_SELECT_ASSOCIATIVE),
                ),
                sym("f", 0, 1, IMAGE_SYM_CLASS_EXTERNAL),
                sym("__real@1", 0, 2, IMAGE_SYM_CLASS_EXTERNAL),
                sym("local", 0, 3, IMAGE_SYM_CLASS_STATIC),
            ],
        )
        .unwrap();
        let groups: Vec<_> = (o.comdats.iter())
            .map(|g| (g.key.as_str(), g.selection, g.size, g.sections.clone()))
            .collect();
        // `.rdata$a` joins `.rdata` #2's group; `.rdata` #3's static leader forms none.
        assert_eq!(
            groups,
            [
                ("f", 1, 4, alloc::vec![0]),
                ("__real@1", 2, 8, alloc::vec![1, 3])
            ]
        );
    }

    /// `.pdata` entries name their function and their unwind data or arm64
    /// packed word.
    #[test]
    fn pdata_entries_name_their_function_and_unwind_data() {
        let pdata = |relocs: &[(u32, u32, u16)], content: &[u8]| {
            with(sec(".pdata", RDATA, content), relocs)
        };
        let o = parse(
            &[
                sec(".text", TEXT, &[0xC3; 16]),
                sec(".xdata", RDATA, &[1, 0, 0, 0]),
                pdata(
                    &[(0, 0, 3), (4, 0, 3), (8, 1, 3)],
                    &[0, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0],
                ),
            ],
            &[
                sym("f", 0, 1, IMAGE_SYM_CLASS_EXTERNAL),
                sym("$x", 0, 2, IMAGE_SYM_CLASS_STATIC),
            ],
        )
        .unwrap();
        assert_eq!(
            o.pe_unwind,
            [PeUnwindEntry {
                begin: (1, 0),
                end: Some((1, 16)),
                data: PeUnwindData::Info((2, 0)),
            }]
        );
        let packed = 0x0020_0019u32.to_le_bytes();
        let mut words = alloc::vec![0u8; 8];
        words.extend_from_slice(&[0, 0, 0, 0]);
        words.extend_from_slice(&packed);
        let o = parse_native_coff(
            &object(
                IMAGE_FILE_MACHINE_ARM64,
                &[
                    sec(".text", TEXT, &[0; 16]),
                    sec(".xdata", RDATA, &[4, 0, 0, 0]),
                    pdata(&[(0, 0, 2), (4, 1, 2), (8, 0, 2)], &words),
                ],
                &[
                    sym("f", 0, 1, IMAGE_SYM_CLASS_EXTERNAL),
                    sym("$x", 0, 2, IMAGE_SYM_CLASS_STATIC),
                ],
            ),
            None,
        )
        .unwrap();
        let data: Vec<_> = o.pe_unwind.iter().map(|e| e.data).collect();
        assert_eq!(
            data,
            [
                PeUnwindData::Info((2, 0)),
                PeUnwindData::Packed(0x0020_0019)
            ]
        );
    }

    /// A section name past eight bytes is a `/<offset>` into the string
    /// table; a bigobj header widens section numbers to 32 bits.
    #[test]
    fn long_names_and_the_bigobj_header_parse() {
        let o = parse(&[sec(".rdata$zzzzzz", RDATA, b"id")], &[]).unwrap();
        assert_eq!(o.sections[0].name, ".rdata$zzzzzz");
        let mut big = alloc::vec![0u8, 0, 0xFF, 0xFF, 2, 0];
        big.extend_from_slice(&AMD64.to_le_bytes());
        big.extend_from_slice(&[0; 4]);
        big.extend_from_slice(&BIGOBJ_CLASS_ID);
        big.extend_from_slice(&[0; 16]);
        big.extend_from_slice(&1u32.to_le_bytes()); // NumberOfSections
        big.extend_from_slice(&96u32.to_le_bytes()); // PointerToSymbolTable
        big.extend_from_slice(&1u32.to_le_bytes()); // NumberOfSymbols
        big.extend_from_slice(b".text\0\0\0");
        big.extend_from_slice(&[0; 8]);
        big.extend_from_slice(&0u32.to_le_bytes());
        big.extend_from_slice(&[0; 16]);
        big.extend_from_slice(&TEXT.to_le_bytes());
        big.extend_from_slice(b"f\0\0\0\0\0\0\0");
        big.extend_from_slice(&0u32.to_le_bytes());
        big.extend_from_slice(&1i32.to_le_bytes());
        big.extend_from_slice(&[0x20, 0, IMAGE_SYM_CLASS_EXTERNAL, 0]);
        big.extend_from_slice(&4u32.to_le_bytes());
        assert!(is_coff_object(&big));
        let o = parse_native_coff(&big, None).unwrap();
        assert_eq!(
            (o.symbols[1].name.as_str(), o.symbols[1].kind),
            ("f", STT_FUNC)
        );
    }

    /// A Control Flow Guard object (`@feat.00` bit 11) lists the functions
    /// it takes the address of in `.gfids$y`, by symbol-table index, and no
    /// guard section joins the image. Without the bit the object has no
    /// list: its relocations say instead.
    #[test]
    fn a_guard_object_lists_its_address_taken_functions() {
        let gfids = sec(".gfids$y", RDATA, &2u32.to_le_bytes());
        let secs = [
            sec(".text", TEXT, &[0xC3; 2]),
            gfids,
            sec(".gljmp$y", RDATA, &[]),
        ];
        for (feat, want) in [(FEAT_GUARD_CF, Some(alloc::vec![3])), (0, None)] {
            let syms = [
                sym("@feat.00", feat, -1, IMAGE_SYM_CLASS_STATIC),
                sym("a", 0, 1, IMAGE_SYM_CLASS_EXTERNAL),
                sym("b", 1, 1, IMAGE_SYM_CLASS_EXTERNAL),
            ];
            let o = parse(&secs, &syms).unwrap();
            assert_eq!(o.guard_fids, want, "feat {feat:#x}");
            assert_eq!(o.symbols[3].name, "b");
            let dropped: Vec<_> = o.discarded.iter().map(|d| d.0.as_str()).collect();
            assert_eq!(dropped, [".gfids$y", ".gljmp$y"]);
        }
    }
}
