//! Mach-O `MH_OBJECT` reader, producing the same [`NativeObject`] the
//! ELF reader does so a Mach-O relocatable joins a link on the same
//! terms.
//!
//! Sections classify into the merged families by `segname,sectname`
//! and section type, reproducing the ELF reader's rule that a
//! relocated read-only section joins the relro stream. Relocations
//! translate to AAELF64: Mach-O keeps the addend out of the
//! instruction field and supplies it through a preceding
//! `ARM64_RELOC_ADDEND`, and spells a label difference as an
//! `ARM64_RELOC_SUBTRACTOR` / `ARM64_RELOC_UNSIGNED` pair, so both
//! fold into the single addend AAELF64 carries. Symbols take badc's
//! names ([`crate::badc_codegen::mach_o_name::name`]), which the writer spells
//! back.

use crate::badc_backend::object::elf_abi::{
    STB_GLOBAL, STB_LOCAL, STB_WEAK, STT_FUNC, STT_NOTYPE, STT_OBJECT, STT_TLS, STV_DEFAULT,
    STV_HIDDEN,
};
use crate::badc_backend::object::mach_o::{
    S_THREAD_LOCAL_REGULAR, S_THREAD_LOCAL_VARIABLES, S_THREAD_LOCAL_ZEROFILL, TLV_DESCRIPTOR_SIZE,
};
use crate::badc_codegen::MachoTlvFixup;
use crate::badc_codegen::aarch64::patch::AddrPart;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_backend::object::unwind_info::{UNWIND_ARM64_MODE_DWARF, UNWIND_ARM64_MODE_MASK};
use crate::badc_codegen::elf_reloc_types::{
    R_AARCH64_ABS32, R_AARCH64_ABS64, R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_PG_HI21,
    R_AARCH64_CALL26, R_AARCH64_GOTPCREL32, R_AARCH64_LD64_GOT_LO12_NC, R_AARCH64_PREL32,
    R_AARCH64_PREL64,
};
use crate::badc_codegen::error::C5Error;

use super::link_err;
use super::object::{
    CompactUnwindEntry, EhFrameInput, EhFrameInputField, InitTable, InitTarget, InputSection,
    NativeInitFunc, NativeMachine, NativeObject, NativeReloc, NativeSymSection, NativeSymbol,
    SectionFamily, SymRef,
};
use crate::badc_codegen::diag::Code;

/// The tag this module's diagnostics carry.
const MODULE: &str = "linker::mach_o_object";

const MH_MAGIC_64: u32 = 0xFEED_FACF;
const MH_OBJECT: u32 = 0x1;
const MACH_HEADER_64_SIZE: usize = 32;
const CPU_TYPE_ARM64: u32 = 0x0100_000C;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;

const LC_SEGMENT_64: u32 = 0x19;
const LC_SYMTAB: u32 = 0x2;
const SECTION_64_SIZE: usize = 80;
const NLIST_64_SIZE: usize = 16;
const RELOCATION_INFO_SIZE: usize = 8;

const S_ZEROFILL: u32 = 0x1;
const S_MOD_INIT_FUNC_POINTERS: u32 = 0x9;
const S_MOD_TERM_FUNC_POINTERS: u32 = 0xA;
const S_GB_ZEROFILL: u32 = 0xC;
const S_THREAD_LOCAL_VARIABLE_POINTERS: u32 = 0x14;
const S_THREAD_LOCAL_INIT_FUNCTION_POINTERS: u32 = 0x15;
const S_ATTR_PURE_INSTRUCTIONS: u32 = 0x8000_0000;
const S_ATTR_DEBUG: u32 = 0x0200_0000;

const N_STAB: u8 = 0xE0;
const N_PEXT: u8 = 0x10;
const N_TYPE: u8 = 0x0E;
const N_EXT: u8 = 0x01;
const N_UNDF: u8 = 0x0;
const N_ABS: u8 = 0x2;
const N_INDR: u8 = 0xA;
const N_PBUD: u8 = 0xC;
const N_SECT: u8 = 0xE;
const N_WEAK_REF: u16 = 0x0040;
const N_WEAK_DEF: u16 = 0x0080;

const ARM64_RELOC_UNSIGNED: u8 = 0;
const ARM64_RELOC_SUBTRACTOR: u8 = 1;
const ARM64_RELOC_BRANCH26: u8 = 2;
const ARM64_RELOC_PAGE21: u8 = 3;
const ARM64_RELOC_PAGEOFF12: u8 = 4;
const ARM64_RELOC_GOT_LOAD_PAGE21: u8 = 5;
const ARM64_RELOC_GOT_LOAD_PAGEOFF12: u8 = 6;
const ARM64_RELOC_TLVP_LOAD_PAGE21: u8 = 8;
const ARM64_RELOC_TLVP_LOAD_PAGEOFF12: u8 = 9;
const ARM64_RELOC_ADDEND: u8 = 10;

const R_SCATTERED: u32 = 0x8000_0000;

/// True when `bytes` is a 64-bit little-endian Mach-O relocatable.
/// A Mach-O image (`MH_EXECUTE` / `MH_DYLIB`) and a fat archive both
/// fail here: neither is a link input this reader accepts.
pub fn is_mach_o_object(bytes: &[u8]) -> bool {
    bytes.len() >= MACH_HEADER_64_SIZE
        && u32le(bytes, 0) == Some(MH_MAGIC_64)
        && u32le(bytes, 12) == Some(MH_OBJECT)
}

/// The names `ranlib` indexes for a Mach-O object: each external symbol
/// a section or `N_ABS` defines, spelled as the object spells it (the
/// leading underscore kept), in table order. A common symbol is left
/// out, as `ranlib` without `-c` leaves it.
pub fn mach_o_archive_symbols(bytes: &[u8]) -> Result<Vec<String>, C5Error> {
    let (_, _, (symoff, nsyms, stroff, strsize)) = read_load_commands(bytes)?;
    let strtab = (bytes.get(stroff as usize..(stroff as usize).saturating_add(strsize as usize)))
        .ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "LC_SYMTAB string table runs past end of file",
        )
    })?;
    let mut names = Vec::new();
    for i in 0..nsyms as usize {
        let p = symoff as usize + i * NLIST_64_SIZE;
        let n_strx = need_u32(bytes, p, "symbol")? as usize;
        let n_type = *bytes.get(p + 4).ok_or_else(|| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "LC_SYMTAB symbol table runs past end of file",
            )
        })?;
        if n_type & N_STAB == 0 && n_type & N_EXT != 0 && matches!(n_type & N_TYPE, N_SECT | N_ABS)
        {
            names.push(cstr(strtab, n_strx)?.to_string());
        }
    }
    Ok(names)
}

/// Whether ld64's `-ObjC` takes an archive member that nothing refers to: an
/// object with a class or a category for the runtime of Objective-C, or with
/// Swift's metadata.
pub fn has_objc_code(object: &[u8]) -> bool {
    let is_taken = |segment: &str, section: &str, size: u64| match (segment, section) {
        ("__DATA", "__objc_classlist" | "__objc_catlist" | "__objc_catlist2") => size != 0,
        ("__TEXT", section) => section.starts_with("__swift"),
        _ => false,
    };
    if is_mach_o_object(object) {
        let is_taken = |s: &Sect| is_taken(&s.seg, &s.name, s.size);
        return read_load_commands(object).is_ok_and(|(_, sects, _)| sects.iter().any(is_taken));
    }
    // badc's own objects are in ELF, where one name has both parts.
    super::object::parse_native_elf(object).is_ok_and(|o| {
        o.sections.iter().any(|s| {
            crate::badc_codegen::mach_o_name::section_pair(&s.name)
                .is_some_and(|(segment, section)| is_taken(segment, section, s.size))
        })
    })
}

fn u32le(bytes: &[u8], off: usize) -> Option<u32> {
    let b = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

const FAT_MAGIC: u32 = 0xCAFE_BABE;
const FAT_MAGIC_64: u32 = 0xCAFE_BABF;
const CPU_SUBTYPE_ARM64E: u32 = 2;
/// The high byte of `cpusubtype` carries capability bits, not the
/// subtype.
const CPU_SUBTYPE_MASK: u32 = 0x00FF_FFFF;

/// The fat header and its arch table are big-endian regardless of the
/// slices' byte order.
fn u32be(bytes: &[u8], off: usize) -> Option<u32> {
    let b = bytes.get(off..off + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn u64be(bytes: &[u8], off: usize) -> Option<u64> {
    let b = bytes.get(off..off + 8)?;
    Some(u64::from_be_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

/// True when `bytes` is a universal (fat) Mach-O container.
pub fn is_mach_o_fat(bytes: &[u8]) -> bool {
    matches!(u32be(bytes, 0), Some(FAT_MAGIC | FAT_MAGIC_64))
}

/// `cputype` spelled as `<mach/machine.h>` names it, for diagnostics.
/// Covers the values a message is likely to carry, not the whole set.
pub(crate) fn mach_o_cputype_desc(cputype: u32) -> String {
    let name = match cputype {
        CPU_TYPE_ARM64 => Some("CPU_TYPE_ARM64"),
        CPU_TYPE_X86_64 => Some("CPU_TYPE_X86_64"),
        7 => Some("CPU_TYPE_X86"),
        12 => Some("CPU_TYPE_ARM"),
        0x0100_0000 | 18 => Some("CPU_TYPE_POWERPC"),
        _ => None,
    };
    match name {
        Some(n) => format!("{n} ({cputype:#x})"),
        None => format!("{cputype:#x}"),
    }
}

/// The architecture a Mach-O `cputype` names.
pub(crate) fn mach_o_machine(cputype: u32) -> Option<NativeMachine> {
    match cputype {
        CPU_TYPE_ARM64 => Some(NativeMachine::Aarch64),
        CPU_TYPE_X86_64 => Some(NativeMachine::X86_64),
        _ => None,
    }
}

/// Select the slice of a universal (fat) container that matches
/// `machine`. `cputype` must match; on arm64 a plain-arm64 slice is
/// preferred over an arm64e one when the container carries both, since
/// arm64e code is not ABI-compatible with an arm64 link. Returns `None`
/// when `bytes` is not a fat container, no slice matches, or the
/// matching slice's extent runs past the end of the container.
pub fn mach_o_fat_slice(bytes: &[u8], machine: NativeMachine) -> Option<&[u8]> {
    let wide = match u32be(bytes, 0)? {
        FAT_MAGIC => false,
        FAT_MAGIC_64 => true,
        _ => return None,
    };
    let want = match machine {
        NativeMachine::Aarch64 => CPU_TYPE_ARM64,
        NativeMachine::X86_64 => CPU_TYPE_X86_64,
    };
    let count = u32be(bytes, 4)? as usize;
    let entry_size = if wide { 32 } else { 20 };
    let extent = |off: u64, size: u64| -> Option<&[u8]> {
        let end = off.checked_add(size)?;
        bytes.get(off as usize..usize::try_from(end).ok()?)
    };
    let mut arm64e: Option<(u64, u64)> = None;
    for i in 0..count {
        let at = 8 + i * entry_size;
        let cputype = u32be(bytes, at)?;
        let cpusubtype = u32be(bytes, at + 4)? & CPU_SUBTYPE_MASK;
        let (off, size) = if wide {
            (u64be(bytes, at + 8)?, u64be(bytes, at + 16)?)
        } else {
            (u32be(bytes, at + 8)? as u64, u32be(bytes, at + 12)? as u64)
        };
        if cputype != want {
            continue;
        }
        if want == CPU_TYPE_ARM64 && cpusubtype == CPU_SUBTYPE_ARM64E {
            arm64e.get_or_insert((off, size));
            continue;
        }
        return extent(off, size);
    }
    let (off, size) = arm64e?;
    extent(off, size)
}

fn u64le(bytes: &[u8], off: usize) -> Option<u64> {
    let b = bytes.get(off..off + 8)?;
    Some(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn need_u32(bytes: &[u8], off: usize, what: &str) -> Result<u32, C5Error> {
    u32le(bytes, off).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("{what} runs past end of file"),
        )
    })
}

fn need_u64(bytes: &[u8], off: usize, what: &str) -> Result<u64, C5Error> {
    u64le(bytes, off).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("{what} runs past end of file"),
        )
    })
}

/// A 16-byte `segname` / `sectname` field, NUL-padded and not
/// NUL-terminated when it fills the field.
fn fixed_name(bytes: &[u8], off: usize) -> Result<String, C5Error> {
    let raw = bytes.get(off..off + 16).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "section name field runs past end of file",
        )
    })?;
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    core::str::from_utf8(&raw[..end])
        .map(|s| s.to_string())
        .map_err(|_| link_err(Code::MALFORMED_INPUT, MODULE, "section name is not UTF-8"))
}

fn cstr(strtab: &[u8], off: usize) -> Result<&str, C5Error> {
    let rest = strtab.get(off..).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "string offset past end of string table",
        )
    })?;
    let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
    core::str::from_utf8(&rest[..end])
        .map_err(|_| link_err(Code::MALFORMED_INPUT, MODULE, "symbol name is not UTF-8"))
}

/// One `section_64`, plus the family and merged-blob base the parse
/// assigns it.
struct Sect {
    seg: String,
    name: String,
    addr: u64,
    size: u64,
    offset: u32,
    align: u32,
    reloff: u32,
    nreloc: u32,
    flags: u32,
    family: SectionFamily,
    base: u64,
    /// Index of the section's record in [`NativeObject::sections`].
    record: Option<u32>,
}

impl Sect {
    fn kind(&self) -> u32 {
        self.flags & 0xFF
    }

    fn label(&self) -> String {
        format!("{},{}", self.seg, self.name)
    }

    fn content<'a>(&self, bytes: &'a [u8]) -> Result<&'a [u8], C5Error> {
        if matches!(
            self.kind(),
            S_ZEROFILL | S_GB_ZEROFILL | S_THREAD_LOCAL_ZEROFILL
        ) {
            return Ok(&[]);
        }
        let off = self.offset as usize;
        let size = self.size as usize;
        if off.checked_add(size).is_none_or(|end| end > bytes.len()) {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "section `{}` content runs past end of file (offset {off:#x} + size {size:#x} > len {})",
                    self.label(),
                    bytes.len(),
                ),
            ));
        }
        Ok(&bytes[off..off + size])
    }
}

/// Which merged stream a Mach-O section joins. `has_relocs` demotes a
/// read-only section to relro exactly as the ELF reader does: a slot a
/// relocation patches cannot sit in the stream mapped `PF_R` from the
/// file.
fn classify(sect: &Sect, has_relocs: bool) -> Result<SectionFamily, C5Error> {
    let kind = sect.kind();
    // `S_ATTR_DEBUG` covers `__LD,__compact_unwind` and the `__DWARF`
    // sections; none carries merged-image payload. The compact entries and
    // `__eh_frame` are read on their own for the image's unwind tables
    // (`compact_unwind_entries`, `eh_frame_input`).
    if sect.flags & S_ATTR_DEBUG != 0
        || sect.seg == "__DWARF"
        || sect.seg == "__LD"
        || sect.name == "__eh_frame"
    {
        return Ok(SectionFamily::Discard);
    }
    let unmodeled = match kind {
        S_THREAD_LOCAL_VARIABLE_POINTERS => Some("variable pointers, an x86-64 form"),
        S_THREAD_LOCAL_INIT_FUNCTION_POINTERS => Some("initializer functions"),
        _ => None,
    };
    if let Some(what) = unmodeled {
        return Err(link_err(
            Code::UNSUPPORTED,
            MODULE,
            &format!(
                "section `{}` holds thread-local {what}, which the Mach-O reader does not model",
                sect.label(),
            ),
        ));
    }
    match kind {
        S_ZEROFILL | S_GB_ZEROFILL => return Ok(SectionFamily::Bss),
        S_THREAD_LOCAL_REGULAR => return Ok(SectionFamily::Tdata),
        S_THREAD_LOCAL_ZEROFILL => return Ok(SectionFamily::Tbss),
        // Consumed as init / fini entries and TLV descriptors, not as merged bytes.
        S_MOD_INIT_FUNC_POINTERS | S_MOD_TERM_FUNC_POINTERS | S_THREAD_LOCAL_VARIABLES => {
            return Ok(SectionFamily::Discard);
        }
        _ => {}
    }
    let code = sect.flags & S_ATTR_PURE_INSTRUCTIONS != 0;
    super::object::mach_o_family((&sect.seg, &sect.name), code, false, has_relocs).ok_or_else(
        || {
            link_err(
                Code::UNSUPPORTED,
                MODULE,
                &format!(
                    "section `{}` is in a segment the merge has no stream for",
                    sect.label(),
                ),
            )
        },
    )
}

/// One decoded `relocation_info`.
#[derive(Clone, Copy)]
struct Reloc {
    address: u32,
    symbolnum: u32,
    pcrel: bool,
    length: u8,
    extern_: bool,
    rtype: u8,
}

fn read_relocs(bytes: &[u8], sect: &Sect) -> Result<Vec<Reloc>, C5Error> {
    let n = sect.nreloc as usize;
    let base = sect.reloff as usize;
    if n != 0
        && base
            .checked_add(n * RELOCATION_INFO_SIZE)
            .is_none_or(|e| e > bytes.len())
    {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "section `{}` relocation table runs past end of file",
                sect.label(),
            ),
        ));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let off = base + i * RELOCATION_INFO_SIZE;
        let address = need_u32(bytes, off, "relocation")?;
        let info = need_u32(bytes, off + 4, "relocation")?;
        if address & R_SCATTERED != 0 {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "section `{}` carries a scattered relocation; the Mach-O reader \
                 handles only the `relocation_info` form",
                    sect.label(),
                ),
            ));
        }
        out.push(Reloc {
            address,
            symbolnum: info & 0x00FF_FFFF,
            pcrel: (info >> 24) & 1 != 0,
            length: ((info >> 25) & 3) as u8,
            extern_: (info >> 27) & 1 != 0,
            rtype: ((info >> 28) & 0xF) as u8,
        });
    }
    Ok(out)
}

/// AAELF64 name of an `ARM64_RELOC_PAGEOFF12` site, from the
/// instruction it patches: an `add` immediate takes the `ADD` form, a
/// load / store the `LDST<n>` form for its access width. Mach-O leaves
/// the width to the instruction; AAELF64 spells it in the type.
fn pageoff12_rtype(insn: u32, site: &str) -> Result<u32, C5Error> {
    if let Some(rtype) = crate::badc_codegen::elf_reloc_types::aarch64_lo12_rtype(insn, false) {
        return Ok(rtype);
    }
    Err(link_err(
        Code::MALFORMED_INPUT,
        MODULE,
        &format!(
            "{site}: ARM64_RELOC_PAGEOFF12 patches instruction {insn:#010x}, \
         which is neither an `add` immediate nor a load / store",
        ),
    ))
}

/// Read the `length`-coded field a Mach-O relocation stores its
/// implicit addend in.
fn stored_addend(content: &[u8], at: usize, length: u8, site: &str) -> Result<i64, C5Error> {
    let short = || {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("{site}: relocation field runs past section content"),
        )
    };
    Ok(match length {
        3 => u64le(content, at).ok_or_else(short)? as i64,
        2 => u32le(content, at).ok_or_else(short)? as i32 as i64,
        _ => {
            return Err(link_err(
                Code::UNSUPPORTED,
                MODULE,
                &format!("{site}: relocation length code {length} is not a 4- or 8-byte field",),
            ));
        }
    })
}

/// Parse a Mach-O `MH_OBJECT` into the linker's native object model.
pub fn parse_native_mach_o(bytes: &[u8]) -> Result<NativeObject, C5Error> {
    let (machine, mut sects, symtab) = read_load_commands(bytes)?;
    for s in &mut sects {
        let has_relocs = s.nreloc != 0;
        s.family = classify(s, has_relocs)?;
        // The field is an exponent. The loader slides an image by whole
        // pages, so a loaded section keeps no alignment past one.
        let page = crate::badc_codegen::layout::MACHO_PAGE_SIZE;
        if s.family != SectionFamily::Discard && s.align > page.trailing_zeros() {
            return Err(link_err(
                Code::LIMIT,
                MODULE,
                &format!(
                    "section `{}` requests 2^{} alignment, which exceeds the {page}-byte page \
                     the loader slides an image by",
                    s.label(),
                    s.align,
                ),
            ));
        }
    }
    let mut blobs = concat_families(bytes, &mut sects)?;
    let (mut symbols, sect_sym_base, labels) = decode_symbols(bytes, &sects, symtab)?;
    let mut tv = thread_variables(bytes, &sects, &mut symbols, &labels, sect_sym_base)?;
    let mut relocs = translate_relocs(
        bytes,
        &sects,
        &symbols,
        sect_sym_base,
        &mut blobs.text,
        &mut tv,
    )?;
    let compact_unwind = compact_unwind_entries(bytes, &sects, &symbols, sect_sym_base)?;
    let eh_frame = eh_frame_input(bytes, &sects, symtab, sect_sym_base)?;
    // Every family blob is patched in place, so relocations must be
    // sorted the way the ELF reader delivers them.
    relocs.text.sort_by_key(|r: &NativeReloc| r.offset);
    relocs.relro.sort_by_key(|r: &NativeReloc| r.offset);
    relocs.data.sort_by_key(|r: &NativeReloc| r.offset);
    relocs.tls.sort_by_key(|r: &NativeReloc| r.offset);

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
        tls_data: blobs.tls_data,
        tls_relocs: relocs.tls,
        tls_bss_size: blobs.tls_bss_size,
        tls_align: blobs.tls_align,
        symbols,
        text_relocs: relocs.text,
        relro_relocs: relocs.relro,
        data_relocs: relocs.data,
        init_funcs: relocs.init_funcs,
        dylibs: Vec::new(),
        import_dylib_map: Vec::new(),
        import_locals: Vec::new(),
        exports: Vec::new(),
        tls_index_fixups: Vec::new(),
        macho_tlv_descriptors: tv.descriptors,
        macho_tlv_fixups: tv.fixups,
        // The symbol table states each thread-local definition.
        tls_symbols: Vec::new(),
        macho_tlv_descriptor_syms: tv.by_name,
        elf_tpoff_fixups: Vec::new(),
        copy_relocs: Vec::new(),
        prologue_ends: Vec::new(),
        early_returns: Vec::new(),
        seh_rows: Vec::new(),
        unwind: Vec::new(),
        extern_data_names: Vec::new(),
        alternate_names: Vec::new(),
        weak_aliases: Vec::new(),
        export_aliases: Vec::new(),
        includes: Vec::new(),
        comdats: Vec::new(),
        default_libs: Vec::new(),
        mismatch_keys: Vec::new(),
        section_merges: Vec::new(),
        resources: Vec::new(),
        export_forms: Vec::new(),
        debug_info: Vec::new(),
        debug_abbrev: Vec::new(),
        debug_line: Vec::new(),
        debug_str: Vec::new(),
        debug_info_relocs: Vec::new(),
        debug_line_relocs: Vec::new(),
        debug_other: Vec::new(),
        compact_unwind,
        eh_frame,
        pe_unwind: Vec::new(),
        guard_fids: None,
    })
}

const ARM64_RELOC_POINTER_TO_GOT: u8 = 7;

/// The symbol an extern relocation's `r_symbolnum` names: Mach-O symbol
/// `num` is entry `num + 1` of the native table, before the section symbols.
fn extern_sym(num: u32, sect_sym_base: usize, site: &str) -> Result<usize, C5Error> {
    let idx = num as usize + 1;
    (idx < sect_sym_base).then_some(idx).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("{site}: relocation names symbol {num} past the symbol table"),
        )
    })
}

/// The section symbol and addend of a non-extern relocation, whose field
/// holds the target's address in this object: `stored` less the address
/// of section `num` (1-based).
fn section_target(
    sects: &[Sect],
    sect_sym_base: usize,
    num: u32,
    stored: i64,
    site: &str,
) -> Result<(usize, i64), C5Error> {
    let bad = |what: String| link_err(Code::MALFORMED_INPUT, MODULE, &format!("{site}: {what}"));
    let tgt = (num as usize)
        .checked_sub(1)
        .and_then(|k| sects.get(k))
        .ok_or_else(|| {
            bad(format!(
                "relocation names section {num}, which does not exist"
            ))
        })?;
    let addend = i64::try_from(tgt.addr)
        .ok()
        .and_then(|addr| stored.checked_sub(addr))
        .ok_or_else(|| {
            bad(format!(
                "stored address {stored:#x} lies outside section {num}"
            ))
        })?;
    Ok((sect_sym_base + num as usize - 1, addend))
}

/// `__LD,__compact_unwind`: 32-byte entries, each the relocated addresses
/// of a function, its personality routine and its LSDA around its length
/// and encoding. An entry deferring to a DWARF FDE takes neither address.
fn compact_unwind_entries(
    bytes: &[u8],
    sects: &[Sect],
    symbols: &[NativeSymbol],
    sect_sym_base: usize,
) -> Result<Vec<CompactUnwindEntry>, C5Error> {
    const ENTRY: usize = 32;
    let Some(sect) = sects
        .iter()
        .find(|s| s.seg == "__LD" && s.name == "__compact_unwind")
    else {
        return Ok(Vec::new());
    };
    let content = sect.content(bytes)?;
    let bad = |what: String| link_err(Code::MALFORMED_INPUT, MODULE, &what);
    if !content.len().is_multiple_of(ENTRY) {
        return Err(bad(format!(
            "section `{}` is {} bytes, not a whole number of {ENTRY}-byte entries",
            sect.label(),
            content.len()
        )));
    }
    let mut walk = RelocWalk {
        sect,
        content,
        pending_addend: None,
        pending_sub: None,
    };
    let mut targets: BTreeMap<u32, SymRef> = BTreeMap::new();
    for r in &read_relocs(bytes, sect)? {
        if let Some((sym_idx, _, addend)) =
            translate_reloc(r, &mut walk, sects, symbols, sect_sym_base)?
        {
            targets.insert(r.address, (sym_idx, addend));
        }
    }
    let mut out = Vec::with_capacity(content.len() / ENTRY);
    for (i, entry) in content.as_chunks::<ENTRY>().0.iter().enumerate() {
        let at = (i * ENTRY) as u32;
        let site = format!("section `{}` entry {i}", sect.label());
        let &(sym_idx, addend) = targets.get(&at).ok_or_else(|| {
            bad(format!(
                "{site}: no relocation gives the function's address"
            ))
        })?;
        let sym = &symbols[sym_idx];
        if sym.section != NativeSymSection::Text {
            return Err(bad(format!(
                "{site}: the function `{}` is not code",
                sym.name
            )));
        }
        // A word no relocation names would hold an absolute address.
        let reference = |o: usize| match targets.get(&(at + o as u32)) {
            Some(&r) => Ok(Some(r)),
            None if entry[o..o + 8] == [0; 8] => Ok(None),
            None => Err(bad(format!(
                "{site}: word {o} holds an address no relocation names"
            ))),
        };
        let encoding = u32::from_le_bytes(entry[12..16].try_into().unwrap());
        let dwarf = encoding & UNWIND_ARM64_MODE_MASK == UNWIND_ARM64_MODE_DWARF;
        let (personality, lsda) = (reference(16)?, reference(24)?);
        out.push(CompactUnwindEntry {
            text_offset: (sym.value as i64 + addend) as u64,
            encoding,
            personality: personality.filter(|_| !dwarf),
            lsda: lsda.filter(|_| !dwarf),
        });
    }
    Ok(out)
}

/// `__TEXT,__eh_frame`: the bytes and each relocated field, a label
/// difference ending at the field (`ARM64_RELOC_SUBTRACTOR` naming a label
/// of this section, then `ARM64_RELOC_UNSIGNED`) or the distance to the
/// symbol's slot (`ARM64_RELOC_POINTER_TO_GOT`). No load-time fixup
/// reaches `__TEXT`, where the table sits.
fn eh_frame_input(
    bytes: &[u8],
    sects: &[Sect],
    symtab: SymtabCommand,
    sect_sym_base: usize,
) -> Result<Option<EhFrameInput>, C5Error> {
    let Some(sect) = sects
        .iter()
        .find(|s| s.seg == "__TEXT" && s.name == "__eh_frame")
    else {
        return Ok(None);
    };
    let content = sect.content(bytes)?;
    let mut fields = Vec::new();
    let mut sub: Option<Reloc> = None;
    for r in read_relocs(bytes, sect)? {
        let site = format!("section `{}` offset {:#x}", sect.label(), r.address);
        let bad = |what: &str| link_err(Code::MALFORMED_INPUT, MODULE, &format!("{site}: {what}"));
        if r.rtype == ARM64_RELOC_SUBTRACTOR {
            sub = Some(r);
            continue;
        }
        let symbol = |num: u32| extern_sym(num, sect_sym_base, &site);
        let field = match (r.rtype, sub.take()) {
            (ARM64_RELOC_UNSIGNED, Some(b)) if b.extern_ && b.address == r.address => {
                let stored = stored_addend(content, r.address as usize, r.length, &site)?;
                let (sym_idx, addend) = if r.extern_ {
                    (symbol(r.symbolnum)?, stored)
                } else {
                    section_target(sects, sect_sym_base, r.symbolnum, stored, &site)?
                };
                let label = nlist_value(bytes, symtab, b.symbolnum)?;
                if !(sect.addr..=sect.addr + sect.size).contains(&label) {
                    return Err(bad(
                        "ARM64_RELOC_SUBTRACTOR subtracts a label outside the section",
                    ));
                }
                EhFrameInputField {
                    offset: r.address,
                    width: 1 << r.length.min(3),
                    target: (
                        sym_idx,
                        addend + r.address as i64 - (label - sect.addr) as i64,
                    ),
                    got: false,
                }
            }
            (ARM64_RELOC_POINTER_TO_GOT, None) if r.pcrel && r.length == 2 && r.extern_ => {
                EhFrameInputField {
                    offset: r.address,
                    width: 4,
                    target: (symbol(r.symbolnum)?, 0),
                    got: true,
                }
            }
            (rtype, _) => {
                return Err(link_err(
                    Code::UNSUPPORTED,
                    MODULE,
                    &format!(
                        "{site}: relocation type {rtype} (pcrel={}, length={}) is not a \
                         pc-relative field, which `__eh_frame` in `__TEXT` needs",
                        u8::from(r.pcrel),
                        r.length,
                    ),
                ));
            }
        };
        if !matches!(field.width, 4 | 8)
            || field.offset as usize + field.width as usize > content.len()
        {
            return Err(bad("relocation field lies outside section content"));
        }
        fields.push(field);
    }
    if sub.is_some() {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "section `{}` ends with an ARM64_RELOC_SUBTRACTOR that modifies nothing",
                sect.label()
            ),
        ));
    }
    fields.sort_by_key(|f| f.offset);
    let bad = |what: String| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("section `{}`: {what}", sect.label()),
        )
    };
    let records = crate::badc_backend::object::eh_frame::entries(content).map_err(bad)?;
    let mut fdes = Vec::new();
    for fde in records.iter().filter(|r| r.cie.is_some()) {
        let initial = (fde.off + 8) as u32;
        if !fields.iter().any(|f| f.offset == initial && !f.got) {
            return Err(bad(format!(
                "the FDE at offset {:#x} names its function through no relocation",
                fde.off
            )));
        }
        fdes.push(fde.off as u32);
    }
    Ok(Some(EhFrameInput {
        bytes: content.to_vec(),
        fields,
        fdes,
    }))
}

/// The address `n_value` of Mach-O symbol `num`.
fn nlist_value(
    bytes: &[u8],
    (symoff, nsyms, _, _): SymtabCommand,
    num: u32,
) -> Result<u64, C5Error> {
    if num >= nsyms {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("relocation names symbol {num} past the symbol table"),
        ));
    }
    need_u64(
        bytes,
        symoff as usize + num as usize * NLIST_64_SIZE + 8,
        "symbol",
    )
}

/// `LC_SYMTAB`: (symoff, nsyms, stroff, strsize).
type SymtabCommand = (u32, u32, u32, u32);

/// The header checks, the machine, every section of every
/// `LC_SEGMENT_64`, and the symbol table command.
fn read_load_commands(bytes: &[u8]) -> Result<(NativeMachine, Vec<Sect>, SymtabCommand), C5Error> {
    if bytes.len() < MACH_HEADER_64_SIZE {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "Mach-O object truncated: have {} bytes, need at least {MACH_HEADER_64_SIZE} \
             for the header",
                bytes.len(),
            ),
        ));
    }
    if need_u32(bytes, 0, "header")? != MH_MAGIC_64 {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "not a 64-bit little-endian Mach-O object (MH_MAGIC_64 expected)",
        ));
    }
    let filetype = need_u32(bytes, 12, "header")?;
    if filetype != MH_OBJECT {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "Mach-O file is not relocatable (filetype {filetype}, expected MH_OBJECT = {MH_OBJECT})",
            ),
        ));
    }
    let cputype = need_u32(bytes, 4, "header")?;
    let machine = match mach_o_machine(cputype) {
        Some(NativeMachine::Aarch64) => NativeMachine::Aarch64,
        Some(NativeMachine::X86_64) => {
            return Err(link_err(
                Code::UNSUPPORTED,
                MODULE,
                "Mach-O object is x86_64; the Mach-O reader translates arm64 relocations only",
            ));
        }
        None => {
            return Err(link_err(
                Code::UNSUPPORTED,
                MODULE,
                &format!(
                    "Mach-O object has unhandled cputype {}",
                    mach_o_cputype_desc(cputype)
                ),
            ));
        }
    };
    let ncmds = need_u32(bytes, 16, "header")?;

    let mut sects: Vec<Sect> = Vec::new();
    let mut symtab: Option<SymtabCommand> = None;
    let mut off = MACH_HEADER_64_SIZE;
    for i in 0..ncmds {
        let cmd = need_u32(bytes, off, "load command")?;
        let cmdsize = need_u32(bytes, off + 4, "load command")? as usize;
        if cmdsize < 8 || off.checked_add(cmdsize).is_none_or(|e| e > bytes.len()) {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("load command {i} has size {cmdsize} and runs past end of file",),
            ));
        }
        match cmd {
            LC_SEGMENT_64 => {
                let nsects = need_u32(bytes, off + 64, "LC_SEGMENT_64")? as usize;
                for s in 0..nsects {
                    let p = off + 72 + s * SECTION_64_SIZE;
                    if p + SECTION_64_SIZE > off + cmdsize {
                        return Err(link_err(
                            Code::MALFORMED_INPUT,
                            MODULE,
                            "LC_SEGMENT_64 section table overruns the command",
                        ));
                    }
                    sects.push(Sect {
                        name: fixed_name(bytes, p)?,
                        seg: fixed_name(bytes, p + 16)?,
                        addr: need_u64(bytes, p + 32, "section")?,
                        size: need_u64(bytes, p + 40, "section")?,
                        offset: need_u32(bytes, p + 48, "section")?,
                        align: need_u32(bytes, p + 52, "section")?,
                        reloff: need_u32(bytes, p + 56, "section")?,
                        nreloc: need_u32(bytes, p + 60, "section")?,
                        flags: need_u32(bytes, p + 64, "section")?,
                        family: SectionFamily::Discard,
                        base: 0,
                        record: None,
                    });
                }
            }
            LC_SYMTAB => {
                symtab = Some((
                    need_u32(bytes, off + 8, "LC_SYMTAB")?,
                    need_u32(bytes, off + 12, "LC_SYMTAB")?,
                    need_u32(bytes, off + 16, "LC_SYMTAB")?,
                    need_u32(bytes, off + 20, "LC_SYMTAB")?,
                ));
            }
            _ => {}
        }
        off += cmdsize;
    }
    let symtab = symtab.ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "Mach-O object has no LC_SYMTAB",
        )
    })?;
    Ok((machine, sects, symtab))
}

/// Each family concatenated in section-header order, honoring the
/// per-section alignment, with where each section landed.
struct FamilyBlobs {
    text: Vec<u8>,
    rodata: Vec<u8>,
    relro: Vec<u8>,
    data: Vec<u8>,
    tls_data: Vec<u8>,
    text_align: usize,
    rodata_align: usize,
    relro_align: usize,
    data_align: usize,
    tls_align: usize,
    bss_size: usize,
    bss_align: usize,
    tls_bss_size: usize,
    sections: Vec<InputSection>,
    discarded: Vec<(String, u64)>,
}

fn concat_families(bytes: &[u8], sects: &mut [Sect]) -> Result<FamilyBlobs, C5Error> {
    let mut blobs = FamilyBlobs {
        text: Vec::new(),
        rodata: Vec::new(),
        relro: Vec::new(),
        data: Vec::new(),
        tls_data: Vec::new(),
        text_align: 16,
        rodata_align: 1,
        relro_align: 1,
        data_align: 1,
        tls_align: 1,
        bss_size: 0,
        bss_align: 1,
        tls_bss_size: 0,
        sections: Vec::new(),
        discarded: Vec::new(),
    };
    // The thread-local block is the initialized template, then the zero-fill.
    // A section the merge groups by name ends its family's blob, as the ELF
    // reader places one.
    let mut order: Vec<usize> = (0..sects.len()).collect();
    order.sort_by_key(|&i| {
        let tls = matches!(sects[i].family, SectionFamily::Tdata | SectionFamily::Tbss);
        let grouped = !tls && super::object::grouped_by_name(&sects[i].label());
        (sects[i].family == SectionFamily::Tbss, grouped)
    });
    for i in order {
        let s = &mut sects[i];
        let family = s.family;
        if family == SectionFamily::Discard {
            blobs.discarded.push((s.label(), s.size));
            continue;
        }
        // Validated against the page size for every kept section.
        let align = 1usize << s.align;
        let base = match family {
            SectionFamily::Bss | SectionFamily::Tbss => {
                let (filled, size, fill_align) = match family {
                    SectionFamily::Bss => (0, &mut blobs.bss_size, &mut blobs.bss_align),
                    _ => (
                        blobs.tls_data.len(),
                        &mut blobs.tls_bss_size,
                        &mut blobs.tls_align,
                    ),
                };
                *fill_align = (*fill_align).max(align);
                let start = (filled + *size).checked_next_multiple_of(align);
                let end = start.zip(usize::try_from(s.size).ok());
                let end = end.and_then(|(a, n)| a.checked_add(n)).ok_or_else(|| {
                    link_err(
                        Code::LIMIT,
                        MODULE,
                        &format!(
                            "zero-fill section `{}` ends past the address space",
                            s.label()
                        ),
                    )
                })?;
                *size = end - filled;
                end as u64 - s.size
            }
            _ => {
                let (blob, blob_align) = match family {
                    SectionFamily::Text => (&mut blobs.text, &mut blobs.text_align),
                    SectionFamily::RoData => (&mut blobs.rodata, &mut blobs.rodata_align),
                    SectionFamily::RelRo => (&mut blobs.relro, &mut blobs.relro_align),
                    SectionFamily::Tdata => (&mut blobs.tls_data, &mut blobs.tls_align),
                    _ => (&mut blobs.data, &mut blobs.data_align),
                };
                *blob_align = (*blob_align).max(align);
                blob.resize(blob.len().next_multiple_of(align), 0);
                let b = blob.len() as u64;
                let content = s.content(bytes)?;
                if content.len() as u64 != s.size {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "section `{}` content is {} bytes, header says {}",
                            s.label(),
                            content.len(),
                            s.size,
                        ),
                    ));
                }
                blob.extend_from_slice(content);
                b
            }
        };
        s.base = base;
        s.record = Some(blobs.sections.len() as u32);
        blobs.sections.push(InputSection {
            name: s.label(),
            family,
            offset: base,
            size: s.size,
            align: 1 << s.align,
            literals: crate::badc_codegen::mach_o_name::literal_size(s.kind()),
            retain: false,
        });
    }
    Ok(blobs)
}

/// The family and merged offset of a symbol defined in section
/// `n_sect` (1-based over the flattened section list) at address
/// `value`.
fn place_symbol(
    sects: &[Sect],
    n_sect: u8,
    value: u64,
    ext: bool,
) -> Result<(NativeSymSection, u64, Option<u32>), C5Error> {
    let idx = n_sect as usize;
    let s = sects
        .get(idx.wrapping_sub(1))
        .filter(|_| idx >= 1)
        .ok_or_else(|| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("symbol names section {n_sect}, which does not exist"),
            )
        })?;
    let sec = match s.family {
        SectionFamily::Text => NativeSymSection::Text,
        SectionFamily::RoData => NativeSymSection::RoData,
        SectionFamily::RelRo => NativeSymSection::RelRo,
        SectionFamily::Data => NativeSymSection::Data,
        SectionFamily::Bss => NativeSymSection::Bss,
        SectionFamily::Tdata | SectionFamily::Tbss => NativeSymSection::Tls,
        // A discarded section contributes no image bytes, so a label
        // inside it names no address. Assemblers put local ones there
        // (`__LD,__compact_unwind`, `__DWARF`); an external definition
        // would be a reference the merge cannot honor. A `__thread_vars`
        // label is placed by `thread_variables`.
        _ if !ext || s.kind() == S_THREAD_LOCAL_VARIABLES => {
            return Ok((NativeSymSection::Abs, 0, None));
        }
        _ => {
            return Err(link_err(
                Code::UNSUPPORTED,
                MODULE,
                &format!(
                    "external symbol is defined in section `{}`, which carries no merged payload",
                    s.label(),
                ),
            ));
        }
    };
    Ok((sec, s.base + value.saturating_sub(s.addr), s.record))
}

/// The symbol table in the ELF reader's model: index 0 is the null
/// symbol, so Mach-O symbol `i` lands at `i + 1`; a section symbol per
/// section follows, at the section's merged base, so a relocation with
/// `r_extern == 0` resolves through the same path an ELF section
/// symbol does. Returns the symbols, the index of the first section
/// symbol, and the labels of `__thread_vars` entries.
fn decode_symbols(
    bytes: &[u8],
    sects: &[Sect],
    (symoff, nsyms, stroff, strsize): SymtabCommand,
) -> Result<(Vec<NativeSymbol>, usize, Vec<TlvLabel>), C5Error> {
    let strtab = bytes
        .get(stroff as usize..(stroff as usize).saturating_add(strsize as usize))
        .ok_or_else(|| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "LC_SYMTAB string table runs past end of file",
            )
        })?;
    let symbase = symoff as usize;
    if (nsyms as usize)
        .checked_mul(NLIST_64_SIZE)
        .and_then(|n| symbase.checked_add(n))
        .is_none_or(|e| e > bytes.len())
    {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "LC_SYMTAB symbol table runs past end of file",
        ));
    }
    let mut symbols = alloc::vec![NativeSymbol {
        name: String::new(),
        section: NativeSymSection::Undef,
        value: 0,
        size: 0,
        binding: STB_LOCAL,
        kind: STT_NOTYPE,
        visibility: STV_DEFAULT,
        input_section: None,
    }];
    let mut labels = Vec::new();
    for i in 0..nsyms as usize {
        let p = symbase + i * NLIST_64_SIZE;
        let n_strx = need_u32(bytes, p, "symbol")? as usize;
        let n_type = bytes[p + 4];
        let n_sect = bytes[p + 5];
        let n_desc = u32le(bytes, p + 6).map(|v| v as u16).unwrap_or(0);
        let n_value = need_u64(bytes, p + 8, "symbol")?;
        if n_type & N_STAB != 0 {
            symbols.push(symbols[0].clone());
            continue;
        }
        let name = cstr(strtab, n_strx)?;
        let name = crate::badc_codegen::mach_o_name::name(name).into_owned();
        let ext = n_type & N_EXT != 0;
        let mut input_section = None;
        let (section, value, size) = match n_type & N_TYPE {
            N_UNDF if n_value != 0 => {
                // A common symbol carries its size in `n_value` and its
                // alignment as a log2 in `n_desc`; the linker's model is
                // the reverse pair.
                (
                    NativeSymSection::Common,
                    1u64 << ((n_desc >> 8) & 0xF),
                    n_value,
                )
            }
            N_UNDF => (NativeSymSection::Undef, 0, 0),
            N_ABS => (NativeSymSection::Abs, n_value, 0),
            N_SECT => {
                let (s, v, record) = place_symbol(sects, n_sect, n_value, ext)?;
                let sect = n_sect as usize - 1;
                if sects[sect].kind() == S_THREAD_LOCAL_VARIABLES {
                    labels.push(TlvLabel {
                        sym: symbols.len(),
                        sect,
                        offset: n_value.wrapping_sub(sects[sect].addr),
                    });
                }
                input_section = record;
                (s, v, 0)
            }
            other => {
                let what = if other == N_INDR {
                    "an alias (N_INDR)"
                } else if other == N_PBUD {
                    "a prebound undefined (N_PBUD)"
                } else {
                    "of an unhandled type"
                };
                return Err(link_err(
                    Code::UNSUPPORTED,
                    MODULE,
                    &format!("symbol `{name}` is {what}; the Mach-O reader does not model it",),
                ));
            }
        };
        let weak = n_desc & N_WEAK_DEF != 0 || n_desc & N_WEAK_REF != 0;
        symbols.push(NativeSymbol {
            name,
            section,
            value,
            size,
            binding: match (ext, weak) {
                (true, true) => STB_WEAK,
                (true, false) => STB_GLOBAL,
                (false, _) => STB_LOCAL,
            },
            kind: match section {
                NativeSymSection::Text => STT_FUNC,
                NativeSymSection::Tls => STT_TLS,
                NativeSymSection::Undef | NativeSymSection::Abs => STT_NOTYPE,
                _ => STT_OBJECT,
            },
            // `N_PEXT` is a definition the static link resolves but the
            // image must not export -- `STV_HIDDEN`.
            visibility: if n_type & N_PEXT != 0 {
                STV_HIDDEN
            } else {
                STV_DEFAULT
            },
            input_section,
        });
    }
    let sect_sym_base = symbols.len();
    for s in sects {
        let (section, value) = match s.family {
            SectionFamily::Text => (NativeSymSection::Text, s.base),
            SectionFamily::RoData => (NativeSymSection::RoData, s.base),
            SectionFamily::RelRo => (NativeSymSection::RelRo, s.base),
            SectionFamily::Data => (NativeSymSection::Data, s.base),
            SectionFamily::Bss => (NativeSymSection::Bss, s.base),
            SectionFamily::Tdata | SectionFamily::Tbss => (NativeSymSection::Tls, s.base),
            _ => (NativeSymSection::Undef, 0),
        };
        symbols.push(NativeSymbol {
            name: String::new(),
            section,
            value,
            size: 0,
            binding: STB_LOCAL,
            kind: STT_OBJECT,
            visibility: STV_DEFAULT,
            input_section: s.record,
        });
    }
    Ok((symbols, sect_sym_base, labels))
}

/// A symbol defined in a `__thread_vars` section, at `offset` in it.
struct TlvLabel {
    sym: usize,
    sect: usize,
    offset: u64,
}

/// An object's thread-local variables as the link models them: a
/// descriptor per variable holding its offset in the unit's block, those
/// resolved by name, and the code fixups that load a descriptor's address.
#[derive(Default)]
struct ThreadVars {
    descriptors: Vec<u64>,
    by_name: Vec<(usize, String)>,
    fixups: Vec<MachoTlvFixup>,
    /// The descriptor a symbol's accesses take.
    of_symbol: BTreeMap<usize, usize>,
}

/// The `__thread_vars` entries: the bootstrap routine at offset 0, which
/// the writer supplies, and the variable's initial value at 16, whose
/// offset in the block is the entry's descriptor. The label of an entry
/// is its variable and takes that offset.
fn thread_variables(
    bytes: &[u8],
    sects: &[Sect],
    symbols: &mut [NativeSymbol],
    labels: &[TlvLabel],
    sect_sym_base: usize,
) -> Result<ThreadVars, C5Error> {
    let mut tv = ThreadVars::default();
    let mut first: BTreeMap<usize, usize> = BTreeMap::new();
    for (k, s) in sects.iter().enumerate() {
        if s.kind() != S_THREAD_LOCAL_VARIABLES {
            continue;
        }
        let bad = |what: String| link_err(Code::MALFORMED_INPUT, MODULE, &what);
        let content = s.content(bytes)?;
        if content.len() as u64 != s.size || !s.size.is_multiple_of(TLV_DESCRIPTOR_SIZE) {
            return Err(bad(format!(
                "section `{}` is {} bytes, not a run of {TLV_DESCRIPTOR_SIZE}-byte TLV descriptors",
                s.label(),
                s.size,
            )));
        }
        let base = tv.descriptors.len();
        let count = (s.size / TLV_DESCRIPTOR_SIZE) as usize;
        first.insert(k, base);
        tv.descriptors.resize(base + count, 0);
        let mut set = alloc::vec![false; count];
        let mut walk = RelocWalk {
            sect: s,
            content,
            pending_addend: None,
            pending_sub: None,
        };
        for r in &read_relocs(bytes, s)? {
            let site = format!("section `{}` offset {:#x}", s.label(), r.address);
            let (entry, field) = (
                u64::from(r.address) / TLV_DESCRIPTOR_SIZE,
                u64::from(r.address) % TLV_DESCRIPTOR_SIZE,
            );
            if r.rtype != ARM64_RELOC_UNSIGNED
                || r.pcrel
                || r.length != 3
                || !matches!(field, 0 | 16)
                || entry >= count as u64
            {
                return Err(bad(format!(
                    "{site}: a TLV descriptor is relocated by 64-bit addresses at 0 and 16"
                )));
            }
            if field == 0 {
                continue;
            }
            let Some((sym, _, addend)) =
                translate_reloc(r, &mut walk, sects, symbols, sect_sym_base)?
            else {
                return Err(bad(format!(
                    "{site}: a TLV descriptor field names no symbol"
                )));
            };
            let target = &symbols[sym];
            let at = (target.section == NativeSymSection::Tls)
                .then(|| target.value.checked_add_signed(addend))
                .flatten()
                .ok_or_else(|| {
                    bad(format!(
                        "{site}: the initial value `{}` is not in a thread-local section",
                        target.name
                    ))
                })?;
            tv.descriptors[base + entry as usize] = at;
            set[entry as usize] = true;
        }
        if let Some(entry) = set.iter().position(|&s| !s) {
            return Err(bad(format!(
                "section `{}` entry {entry} names no initial value",
                s.label()
            )));
        }
    }
    for l in labels {
        let entry = (l.offset.is_multiple_of(TLV_DESCRIPTOR_SIZE))
            .then(|| {
                first
                    .get(&l.sect)
                    .map(|b| b + (l.offset / TLV_DESCRIPTOR_SIZE) as usize)
            })
            .flatten()
            .filter(|&d| l.offset < sects[l.sect].size && d < tv.descriptors.len());
        let sym = &mut symbols[l.sym];
        let Some(d) = entry else {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "`{}` at offset {:#x} of `{}` labels no TLV descriptor",
                    sym.name,
                    l.offset,
                    sects[l.sect].label(),
                ),
            ));
        };
        sym.section = NativeSymSection::Tls;
        sym.value = tv.descriptors[d];
        sym.kind = STT_TLS;
        // A weak definition resolves by name, as a strong one elsewhere
        // outranks it.
        if sym.binding != STB_WEAK {
            tv.of_symbol.insert(l.sym, d);
        }
    }
    Ok(tv)
}

/// `ARM64_RELOC_TLVP_LOAD_PAGE21` / `_PAGEOFF12`: the `adrp` and the
/// `ldr` that load a variable's descriptor address from a slot. The
/// descriptor is in the image, so the `ldr` becomes the `add` that
/// computes the address, as ld64 rewrites it, and each half is fixed up
/// on its own.
fn tlvp_fixup(
    r: &Reloc,
    walk: &mut RelocWalk<'_>,
    symbols: &[NativeSymbol],
    sect_sym_base: usize,
    text: &mut [u8],
    tv: &mut ThreadVars,
) -> Result<(), C5Error> {
    let sect = walk.sect;
    let site = format!("section `{}` offset {:#x}", sect.label(), r.address);
    let bad = |what: &str| link_err(Code::MALFORMED_INPUT, MODULE, &format!("{site}: {what}"));
    let page = r.rtype == ARM64_RELOC_TLVP_LOAD_PAGE21;
    if sect.family != SectionFamily::Text || !r.extern_ || r.length != 2 || r.pcrel != page {
        return Err(bad(
            "a TLVP relocation is a symbol's 32-bit instruction field, pc-relative in the `adrp`",
        ));
    }
    if walk.pending_sub.take().is_some() || walk.pending_addend.take().is_some_and(|a| a != 0) {
        return Err(bad("a TLVP relocation takes no addend"));
    }
    let sym = extern_sym(r.symbolnum, sect_sym_base, &site)?;
    let descriptor = match tv.of_symbol.get(&sym) {
        Some(&d) => d,
        None => {
            let s = &symbols[sym];
            let weak_tls = s.section == NativeSymSection::Tls && s.binding == STB_WEAK;
            if s.name.is_empty() || !(s.section == NativeSymSection::Undef || weak_tls) {
                return Err(bad(&format!(
                    "a TLVP relocation names `{}`, which is no thread-local variable",
                    s.name
                )));
            }
            let d = tv.descriptors.len();
            tv.descriptors.push(0);
            tv.by_name.push((d, s.name.clone()));
            tv.of_symbol.insert(sym, d);
            d
        }
    };
    let at = (sect.base + u64::from(r.address)) as usize;
    let word = u32le(text, at).ok_or_else(|| bad("the instruction runs past the section"))?;
    let fits = match page {
        true => super::erratum::is_adrp(word),
        false => {
            super::got_relax::a64_ldr_to_add(text, at)
                || (word >> 31 == 1 && crate::badc_codegen::aarch64::patch::is_add_imm(word))
        }
    };
    if !fits {
        return Err(bad(match page {
            true => "ARM64_RELOC_TLVP_LOAD_PAGE21 patches no `adrp`",
            false => "ARM64_RELOC_TLVP_LOAD_PAGEOFF12 patches no 64-bit `ldr` or `add`",
        }));
    }
    tv.fixups.push(MachoTlvFixup {
        offset: at,
        descriptor_index: descriptor,
        part: if page {
            AddrPart::Page
        } else {
            AddrPart::InPage
        },
    });
    Ok(())
}

/// The translated relocations of each patchable family, and the init /
/// fini entries.
#[derive(Default)]
struct FamilyRelocs {
    text: Vec<NativeReloc>,
    relro: Vec<NativeReloc>,
    data: Vec<NativeReloc>,
    tls: Vec<NativeReloc>,
    init_funcs: Vec<NativeInitFunc>,
}

/// One section's relocation list as it is walked. Entries are stored
/// in descending address order, with `ARM64_RELOC_ADDEND` /
/// `ARM64_RELOC_SUBTRACTOR` directly ahead of the entry they modify.
struct RelocWalk<'s> {
    sect: &'s Sect,
    content: &'s [u8],
    pending_addend: Option<i64>,
    pending_sub: Option<Reloc>,
}

fn translate_relocs(
    bytes: &[u8],
    sects: &[Sect],
    symbols: &[NativeSymbol],
    sect_sym_base: usize,
    text: &mut [u8],
    tv: &mut ThreadVars,
) -> Result<FamilyRelocs, C5Error> {
    let mut out = FamilyRelocs::default();
    for sect in sects {
        let relocs = read_relocs(bytes, sect)?;
        let kind = sect.kind();
        let is_init = kind == S_MOD_INIT_FUNC_POINTERS || kind == S_MOD_TERM_FUNC_POINTERS;
        if sect.family == SectionFamily::Discard && !is_init {
            continue;
        }
        let mut walk = RelocWalk {
            sect,
            content: sect.content(bytes)?,
            pending_addend: None,
            pending_sub: None,
        };
        let mut init_entries: Vec<(u32, InitTarget)> = Vec::new();
        for r in &relocs {
            if matches!(
                r.rtype,
                ARM64_RELOC_TLVP_LOAD_PAGE21 | ARM64_RELOC_TLVP_LOAD_PAGEOFF12
            ) {
                tlvp_fixup(r, &mut walk, symbols, sect_sym_base, text, tv)?;
                continue;
            }
            let Some((sym_idx, rtype, addend)) =
                translate_reloc(r, &mut walk, sects, symbols, sect_sym_base)?
            else {
                continue;
            };
            if is_init {
                let site = format!("section `{}` offset {:#x}", sect.label(), r.address);
                let target = symbols.get(sym_idx).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!("{site}: init entry names a symbol past the symbol table"),
                    )
                })?;
                let entry = target.init_target(addend).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!("{site}: init / fini entry must reference a function",),
                    )
                })?;
                init_entries.push((r.address, entry));
                continue;
            }
            let dest = match sect.family {
                SectionFamily::Text => &mut out.text,
                SectionFamily::RelRo => &mut out.relro,
                SectionFamily::Data => &mut out.data,
                SectionFamily::Tdata => &mut out.tls,
                _ => {
                    return Err(link_err(
                        Code::UNSUPPORTED,
                        MODULE,
                        &format!(
                            "section `{}` offset {:#x}: section carries relocations but joins the \
                         read-only stream",
                            sect.label(),
                            r.address,
                        ),
                    ));
                }
            };
            dest.push(NativeReloc {
                offset: sect.base + r.address as u64,
                sym_idx,
                rtype,
                addend,
            });
        }
        if walk.pending_sub.is_some() || walk.pending_addend.is_some() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "section `{}` ends with an ARM64_RELOC_ADDEND / SUBTRACTOR that modifies nothing",
                    sect.label(),
                ),
            ));
        }
        if is_init {
            init_entries.sort_by_key(|&(slot, _)| slot);
            let table = match kind == S_MOD_TERM_FUNC_POINTERS {
                true => InitTable::Fini(None),
                false => InitTable::Init(None),
            };
            out.init_funcs
                .extend(init_entries.into_iter().map(|(_, target)| NativeInitFunc {
                    table: table.clone(),
                    target,
                    comdat: None,
                }));
        }
    }
    Ok(out)
}

/// One entry to (symbol index, ELF relocation type, addend), or `None`
/// for an ADDEND / SUBTRACTOR entry that only modifies the next one.
fn translate_reloc(
    r: &Reloc,
    walk: &mut RelocWalk<'_>,
    sects: &[Sect],
    symbols: &[NativeSymbol],
    sect_sym_base: usize,
) -> Result<Option<(usize, u32, i64)>, C5Error> {
    let sect = walk.sect;
    let content = walk.content;
    let site = format!("section `{}` offset {:#x}", sect.label(), r.address);
    if r.rtype == ARM64_RELOC_ADDEND {
        walk.pending_addend = Some(r.symbolnum as i64);
        return Ok(None);
    }
    if r.rtype == ARM64_RELOC_SUBTRACTOR {
        walk.pending_sub = Some(*r);
        return Ok(None);
    }
    let at = r.address as usize;
    if at
        .checked_add(1 << r.length.min(3))
        .is_none_or(|e| e > content.len())
    {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("{site}: relocation lies outside section content"),
        ));
    }

    // Resolve the target: an extern relocation names a symbol, a
    // non-extern one a section whose stored field holds the target's
    // address inside this object.
    let (sym_idx, mut addend) = if r.extern_ {
        (extern_sym(r.symbolnum, sect_sym_base, &site)?, 0i64)
    } else {
        let stored = stored_addend(content, at, r.length, &site)?;
        section_target(sects, sect_sym_base, r.symbolnum, stored, &site)?
    };

    let rtype = match r.rtype {
        ARM64_RELOC_UNSIGNED => {
            if r.extern_ {
                addend = stored_addend(content, at, r.length, &site)?;
            }
            if let Some(sub) = walk.pending_sub.take() {
                // `A - B + K`. Expressed against the site as `A - here
                // + (K + r_address - B's offset in this section)`,
                // which needs B to sit in the section being patched.
                if !sub.extern_ {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "{site}: ARM64_RELOC_SUBTRACTOR subtracts a section, not a symbol",
                        ),
                    ));
                }
                let b = symbols.get(sub.symbolnum as usize + 1).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "{site}: SUBTRACTOR names symbol {} past the symbol table",
                            sub.symbolnum
                        ),
                    )
                })?;
                let same_section = matches!(
                    (b.section, sect.family),
                    (NativeSymSection::Text, SectionFamily::Text)
                        | (NativeSymSection::RoData, SectionFamily::RoData)
                        | (NativeSymSection::RelRo, SectionFamily::RelRo)
                        | (NativeSymSection::Data, SectionFamily::Data)
                ) && b.value >= sect.base
                    && b.value < sect.base + sect.size.max(1);
                if !same_section {
                    return Err(link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "{site}: ARM64_RELOC_SUBTRACTOR subtracts `{}`, which is not \
                         defined in the section being patched; the Mach-O reader lowers \
                         only a difference against the patch site",
                            b.name,
                        ),
                    ));
                }
                addend += r.address as i64 - (b.value - sect.base) as i64;
                if r.length == 3 {
                    R_AARCH64_PREL64
                } else {
                    R_AARCH64_PREL32
                }
            } else if r.length == 3 {
                R_AARCH64_ABS64
            } else if r.length == 2 {
                R_AARCH64_ABS32
            } else {
                return Err(link_err(
                    Code::UNSUPPORTED,
                    MODULE,
                    &format!(
                        "{site}: ARM64_RELOC_UNSIGNED has length code {}, which is not a \
                     4- or 8-byte field",
                        r.length,
                    ),
                ));
            }
        }
        ARM64_RELOC_BRANCH26
        | ARM64_RELOC_PAGE21
        | ARM64_RELOC_PAGEOFF12
        | ARM64_RELOC_GOT_LOAD_PAGE21
        | ARM64_RELOC_GOT_LOAD_PAGEOFF12 => {
            if !r.extern_ {
                return Err(link_err(
                    Code::UNSUPPORTED,
                    MODULE,
                    &format!(
                        "{site}: instruction relocation type {} is section-relative; the \
                     Mach-O reader handles the symbol form only",
                        r.rtype,
                    ),
                ));
            }
            addend = walk.pending_addend.unwrap_or(0);
            let insn = u32le(content, at).ok_or_else(|| {
                link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!("{site}: instruction runs past section content"),
                )
            })?;
            match r.rtype {
                ARM64_RELOC_BRANCH26 => R_AARCH64_CALL26,
                ARM64_RELOC_PAGE21 => R_AARCH64_ADR_PREL_PG_HI21,
                ARM64_RELOC_GOT_LOAD_PAGE21 => R_AARCH64_ADR_GOT_PAGE,
                ARM64_RELOC_GOT_LOAD_PAGEOFF12 => R_AARCH64_LD64_GOT_LO12_NC,
                _ => pageoff12_rtype(insn, &site)?,
            }
        }
        // `sym@GOT - .`, the distance to the symbol's slot: ld64 ignores
        // what the field holds, as `__eh_frame` above does.
        ARM64_RELOC_POINTER_TO_GOT
            if r.pcrel
                && r.length == 2
                && r.extern_
                && walk.pending_sub.is_none()
                && sect.family != SectionFamily::Text =>
        {
            R_AARCH64_GOTPCREL32
        }
        other => {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "{site}: relocation type {other} (pcrel={}, length={}, extern={}) is not \
                 one the Mach-O reader translates",
                    r.pcrel as u8, r.length, r.extern_ as u8,
                ),
            ));
        }
    };
    walk.pending_addend = None;
    Ok(Some((sym_idx, rtype, addend)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::elf_reloc_types::{
        R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_LDST8_ABS_LO12_NC, R_AARCH64_LDST16_ABS_LO12_NC,
        R_AARCH64_LDST32_ABS_LO12_NC, R_AARCH64_LDST64_ABS_LO12_NC, R_AARCH64_LDST128_ABS_LO12_NC,
    };

    /// A malformed object is the user's input, not badc's invariant:
    /// the error carries the malformed-input row and no ICE marker.
    #[test]
    fn a_truncated_object_is_reported_as_malformed_input() {
        let bytes = [0xcf, 0xfa, 0xed, 0xfe, 0, 0, 0, 0];
        let err = parse_native_mach_o(&bytes).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("truncated"), "{text}");
        assert!(text.ends_with("[B6014] [malformed-input]"), "{text}");
        assert!(!text.contains("internal compiler error"), "{text}");
    }

    /// A well-formed object for a machine the reader does not translate
    /// is unsupported, which is neither malformed nor badc's fault.
    #[test]
    fn an_x86_64_object_is_reported_as_unsupported() {
        let mut header = Vec::new();
        header.extend_from_slice(&0xfeed_facfu32.to_le_bytes());
        header.extend_from_slice(&0x0100_0007u32.to_le_bytes()); // CPU_TYPE_X86_64
        header.extend_from_slice(&3u32.to_le_bytes()); // CPU_SUBTYPE_X86_64_ALL
        header.extend_from_slice(&1u32.to_le_bytes()); // MH_OBJECT
        header.extend_from_slice(&[0; 16]); // ncmds, sizeofcmds, flags, reserved
        let err = parse_native_mach_o(&header).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("x86_64"), "{text}");
        assert!(text.ends_with("[B4001] [unsupported]"), "{text}");
        assert!(!text.contains("internal compiler error"), "{text}");
    }

    const PURE_INSTRUCTIONS: u32 = S_ATTR_PURE_INSTRUCTIONS | 0x400;
    const S_CSTRING_LITERALS: u32 = 0x2;

    struct Sec {
        seg: &'static str,
        name: &'static str,
        flags: u32,
        align: u32,
        content: Vec<u8>,
        /// `(r_address, r_type, pcrel, length, extern_, symbolnum)`, in
        /// the descending-address order Mach-O stores.
        relocs: Vec<(u32, u8, bool, u8, bool, u32)>,
        size_override: Option<u64>,
    }

    impl Sec {
        fn new(seg: &'static str, name: &'static str, flags: u32, content: Vec<u8>) -> Sec {
            Sec {
                seg,
                name,
                flags,
                align: 2,
                content,
                relocs: Vec::new(),
                size_override: None,
            }
        }

        fn reloc(mut self, at: u32, rtype: u8, pcrel: bool, len: u8, ext: bool, num: u32) -> Sec {
            self.relocs.push((at, rtype, pcrel, len, ext, num));
            self
        }
    }

    /// `(name, n_type, n_sect, n_desc, n_value)`.
    type Sym = (&'static str, u8, u8, u16, u64);

    fn name16(out: &mut Vec<u8>, s: &str) {
        let mut f = [0u8; 16];
        f[..s.len()].copy_from_slice(s.as_bytes());
        out.extend_from_slice(&f);
    }

    fn build(cputype: u32, filetype: u32, secs: &[Sec], syms: &[Sym]) -> Vec<u8> {
        let nsects = secs.len();
        let seg_size = 72 + 80 * nsects;
        let lc_size = seg_size + 24;
        let mut content_off = 32 + lc_size;
        let mut offs = Vec::new();
        let mut addrs = Vec::new();
        let mut addr = 0u64;
        for s in secs {
            let a = 1usize.checked_shl(s.align).unwrap_or(1);
            content_off = content_off.next_multiple_of(a);
            // A crafted size may carry the addresses past `u64::MAX`.
            addr = addr.checked_next_multiple_of(a as u64).unwrap_or(0);
            offs.push(content_off);
            addrs.push(addr);
            content_off += s.content.len();
            addr = addr.wrapping_add(s.size_override.unwrap_or(s.content.len() as u64));
        }
        let mut reloffs = Vec::new();
        for s in secs {
            reloffs.push(content_off);
            content_off += 8 * s.relocs.len();
        }
        let symoff = content_off;
        let stroff = symoff + 16 * syms.len();

        let mut strtab = alloc::vec![0u8];
        let mut strx = Vec::new();
        for (n, ..) in syms {
            strx.push(strtab.len() as u32);
            strtab.extend_from_slice(n.as_bytes());
            strtab.push(0);
        }

        let mut o: Vec<u8> = Vec::new();
        o.extend_from_slice(&MH_MAGIC_64.to_le_bytes());
        o.extend_from_slice(&cputype.to_le_bytes());
        o.extend_from_slice(&0u32.to_le_bytes());
        o.extend_from_slice(&filetype.to_le_bytes());
        o.extend_from_slice(&2u32.to_le_bytes());
        o.extend_from_slice(&(lc_size as u32).to_le_bytes());
        o.extend_from_slice(&0x2000u32.to_le_bytes());
        o.extend_from_slice(&0u32.to_le_bytes());

        o.extend_from_slice(&LC_SEGMENT_64.to_le_bytes());
        o.extend_from_slice(&(seg_size as u32).to_le_bytes());
        name16(&mut o, "");
        o.extend_from_slice(&0u64.to_le_bytes());
        o.extend_from_slice(&addr.to_le_bytes());
        o.extend_from_slice(&0u64.to_le_bytes());
        o.extend_from_slice(&0u64.to_le_bytes());
        o.extend_from_slice(&7u32.to_le_bytes());
        o.extend_from_slice(&7u32.to_le_bytes());
        o.extend_from_slice(&(nsects as u32).to_le_bytes());
        o.extend_from_slice(&0u32.to_le_bytes());
        for (i, s) in secs.iter().enumerate() {
            name16(&mut o, s.name);
            name16(&mut o, s.seg);
            o.extend_from_slice(&addrs[i].to_le_bytes());
            o.extend_from_slice(
                &s.size_override
                    .unwrap_or(s.content.len() as u64)
                    .to_le_bytes(),
            );
            o.extend_from_slice(&(offs[i] as u32).to_le_bytes());
            o.extend_from_slice(&s.align.to_le_bytes());
            o.extend_from_slice(&(reloffs[i] as u32).to_le_bytes());
            o.extend_from_slice(&(s.relocs.len() as u32).to_le_bytes());
            o.extend_from_slice(&s.flags.to_le_bytes());
            o.extend_from_slice(&0u32.to_le_bytes());
            o.extend_from_slice(&0u32.to_le_bytes());
            o.extend_from_slice(&0u32.to_le_bytes());
        }
        o.extend_from_slice(&LC_SYMTAB.to_le_bytes());
        o.extend_from_slice(&24u32.to_le_bytes());
        o.extend_from_slice(&(symoff as u32).to_le_bytes());
        o.extend_from_slice(&(syms.len() as u32).to_le_bytes());
        o.extend_from_slice(&(stroff as u32).to_le_bytes());
        o.extend_from_slice(&(strtab.len() as u32).to_le_bytes());

        for (i, s) in secs.iter().enumerate() {
            o.resize(offs[i], 0);
            o.extend_from_slice(&s.content);
        }
        for (i, s) in secs.iter().enumerate() {
            o.resize(reloffs[i], 0);
            for &(at, rtype, pcrel, len, ext, num) in &s.relocs {
                o.extend_from_slice(&at.to_le_bytes());
                let info = ((rtype as u32) << 28)
                    | ((ext as u32) << 27)
                    | ((len as u32) << 25)
                    | ((pcrel as u32) << 24)
                    | num;
                o.extend_from_slice(&info.to_le_bytes());
            }
        }
        o.resize(symoff, 0);
        for (i, &(_, n_type, n_sect, n_desc, n_value)) in syms.iter().enumerate() {
            o.extend_from_slice(&strx[i].to_le_bytes());
            o.push(n_type);
            o.push(n_sect);
            o.extend_from_slice(&n_desc.to_le_bytes());
            o.extend_from_slice(&n_value.to_le_bytes());
        }
        o.resize(stroff, 0);
        o.extend_from_slice(&strtab);
        o
    }

    fn insns(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn recognizes_only_the_relocatable_filetype() {
        let obj = build(CPU_TYPE_ARM64, MH_OBJECT, &[], &[]);
        assert!(is_mach_o_object(&obj));
        let exe = build(CPU_TYPE_ARM64, 0x2, &[], &[]);
        assert!(!is_mach_o_object(&exe));
        assert!(!is_mach_o_object(b"\x7fELF\x02\x01\x01\x00 padding here"));
        assert!(!is_mach_o_object(b"\xcf\xfa"));
    }

    #[test]
    fn translates_branch_and_page_relocations() {
        // bl 0 / adrp x0, 0 / add x0, x0, 0
        let text = Sec::new(
            "__TEXT",
            "__text",
            PURE_INSTRUCTIONS,
            insns(&[0x9400_0000, 0x9000_0000, 0x9100_0000]),
        )
        .reloc(8, ARM64_RELOC_PAGEOFF12, false, 2, true, 1)
        .reloc(4, ARM64_RELOC_PAGE21, true, 2, true, 1)
        .reloc(0, ARM64_RELOC_BRANCH26, true, 2, true, 0);
        let cstr = Sec::new("__TEXT", "__cstring", S_CSTRING_LITERALS, b"hi\0".to_vec());
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, cstr],
            &[
                ("_callee", N_UNDF | N_EXT, 0, 0, 0),
                ("_msg", N_SECT | N_EXT, 2, 0, 12),
            ],
        ))
        .expect("parse");

        assert_eq!(o.machine, NativeMachine::Aarch64);
        assert_eq!(o.text.len(), 12);
        assert_eq!(o.rodata, b"hi\0");
        let kinds: Vec<(u64, u32)> = o.text_relocs.iter().map(|r| (r.offset, r.rtype)).collect();
        assert_eq!(
            kinds,
            alloc::vec![
                (0, R_AARCH64_CALL26),
                (4, R_AARCH64_ADR_PREL_PG_HI21),
                (8, R_AARCH64_ADD_ABS_LO12_NC),
            ],
        );
        // Underscore-stripped, and index 0 stays the null symbol.
        assert_eq!(o.symbols[1].name, "callee");
        assert_eq!(o.symbols[2].name, "msg");
        assert_eq!(o.symbols[2].section, NativeSymSection::RoData);
        assert_eq!(o.text_relocs[0].sym_idx, 1);
        assert!(o.text_relocs.iter().all(|r| r.addend == 0));
    }

    #[test]
    fn addend_relocation_folds_into_the_entry_it_precedes() {
        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0x9000_0000]))
            .reloc(0, ARM64_RELOC_ADDEND, false, 2, false, 0x30)
            .reloc(0, ARM64_RELOC_PAGE21, true, 2, true, 0);
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text],
            &[("_g", N_UNDF | N_EXT, 0, 0, 0)],
        ))
        .expect("parse");
        assert_eq!(o.text_relocs.len(), 1);
        assert_eq!(o.text_relocs[0].rtype, R_AARCH64_ADR_PREL_PG_HI21);
        assert_eq!(o.text_relocs[0].addend, 0x30);
    }

    #[test]
    fn pageoff12_takes_its_width_from_the_instruction() {
        for (insn, want) in [
            (0x9100_0000u32, R_AARCH64_ADD_ABS_LO12_NC),
            (0x3940_0000, R_AARCH64_LDST8_ABS_LO12_NC),
            (0x7940_0000, R_AARCH64_LDST16_ABS_LO12_NC),
            (0xb940_0000, R_AARCH64_LDST32_ABS_LO12_NC),
            (0xf940_0000, R_AARCH64_LDST64_ABS_LO12_NC),
            (0x3dc0_0000, R_AARCH64_LDST128_ABS_LO12_NC),
        ] {
            let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[insn])).reloc(
                0,
                ARM64_RELOC_PAGEOFF12,
                false,
                2,
                true,
                0,
            );
            let o = parse_native_mach_o(&build(
                CPU_TYPE_ARM64,
                MH_OBJECT,
                &[text],
                &[("_g", N_UNDF | N_EXT, 0, 0, 0)],
            ))
            .expect("parse");
            assert_eq!(o.text_relocs[0].rtype, want, "instruction {insn:#010x}");
        }
    }

    #[test]
    fn got_load_pair_maps_to_the_got_relocations() {
        let text = Sec::new(
            "__TEXT",
            "__text",
            PURE_INSTRUCTIONS,
            insns(&[0x9000_0000, 0xf940_0000]),
        )
        .reloc(4, ARM64_RELOC_GOT_LOAD_PAGEOFF12, false, 2, true, 0)
        .reloc(0, ARM64_RELOC_GOT_LOAD_PAGE21, true, 2, true, 0);
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text],
            &[("_g", N_UNDF | N_EXT, 0, 0, 0)],
        ))
        .expect("parse");
        assert_eq!(o.text_relocs[0].rtype, R_AARCH64_ADR_GOT_PAGE);
        assert_eq!(o.text_relocs[1].rtype, R_AARCH64_LD64_GOT_LO12_NC);
    }

    #[test]
    fn section_relative_unsigned_resolves_through_a_section_symbol() {
        let text = Sec::new(
            "__TEXT",
            "__text",
            PURE_INSTRUCTIONS,
            insns(&[0xd503_201f; 4]),
        );
        // A pointer slot holding the address of `__text + 8`.
        let mut slot = Sec::new("__DATA", "__data", 0, 8u64.to_le_bytes().to_vec());
        slot.align = 3;
        let data = slot.reloc(0, ARM64_RELOC_UNSIGNED, false, 3, false, 1);
        let o = parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text, data], &[]))
            .expect("parse");
        assert_eq!(o.data_relocs.len(), 1);
        let r = o.data_relocs[0];
        assert_eq!(r.rtype, R_AARCH64_ABS64);
        assert_eq!(r.addend, 8);
        assert_eq!(o.symbols[r.sym_idx].section, NativeSymSection::Text);
        assert_eq!(o.symbols[r.sym_idx].value, 0);
    }

    /// Fields of a crafted object whose arithmetic leaves the address space
    /// are malformed input: a section-relative pointer below its section, a
    /// zero-fill run past `usize`, and the alignment of a dropped section.
    #[test]
    fn out_of_range_fields_are_refused_without_overflow() {
        let text = || Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0xd503_201f]));
        let mut slot = Sec::new("__DATA", "__data", 0, i64::MIN.to_le_bytes().to_vec());
        slot.align = 3;
        let data = slot.reloc(0, ARM64_RELOC_UNSIGNED, false, 3, false, 2);
        let err = parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text(), data], &[]))
            .unwrap_err()
            .to_string();
        assert!(err.contains("outside section 2"), "{err}");
        let zerofill = |name, size, align| {
            let mut s = Sec::new("__DATA", name, S_ZEROFILL, Vec::new());
            (s.size_override, s.align) = (Some(size), align);
            s
        };
        // The second run's 32-byte alignment pads the first past `u64::MAX`.
        let secs = [
            text(),
            zerofill("__bss", u64::MAX - 20, 0),
            zerofill("__common", 1, 5),
        ];
        let err = parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &secs, &[]))
            .unwrap_err()
            .to_string();
        assert!(err.contains("past the address space"), "{err}");
        let mut debug = Sec::new("__DWARF", "__debug_info", S_ATTR_DEBUG, vec![0; 4]);
        debug.align = 64;
        parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text(), debug], &[]))
            .expect("a dropped section's alignment is not used");
    }

    /// A `__thread_vars` entry, its label and its initial value: the
    /// bootstrap pointer at 0 and the value `init` (symbol 0) at 16.
    fn thread_vars(entries: usize) -> Sec {
        let mut s = Sec::new(
            "__DATA",
            "__thread_vars",
            S_THREAD_LOCAL_VARIABLES,
            alloc::vec![0u8; 24 * entries],
        );
        s.align = 3;
        s
    }

    fn thread_bss(size: u64, align: u32) -> Sec {
        let mut s = Sec::new(
            "__DATA",
            "__thread_bss",
            S_THREAD_LOCAL_ZEROFILL,
            Vec::new(),
        );
        (s.size_override, s.align) = (Some(size), align);
        s
    }

    /// A variable's `__thread_vars` label takes its offset in the block, and
    /// the `adrp` and `ldr` that load its descriptor, apart from each other,
    /// take a fixup each; the `ldr` becomes an `add`.
    #[test]
    fn thread_local_variables_and_tlvp_relocs_lower_to_tlv() {
        // adrp x0, 0; nop; ldr x0, [x0]
        let text = Sec::new(
            "__TEXT",
            "__text",
            PURE_INSTRUCTIONS,
            insns(&[0x9000_0000, 0xD503_201F, 0xF940_0000]),
        )
        .reloc(8, ARM64_RELOC_TLVP_LOAD_PAGEOFF12, false, 2, true, 1)
        .reloc(0, ARM64_RELOC_TLVP_LOAD_PAGE21, true, 2, true, 1);
        let tvars = thread_vars(1)
            .reloc(16, ARM64_RELOC_UNSIGNED, false, 3, true, 0)
            .reloc(0, ARM64_RELOC_UNSIGNED, false, 3, true, 2);
        // __text at 0, __thread_bss at 16, __thread_vars at 32.
        let bytes = build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, thread_bss(16, 3), tvars],
            &[
                ("_var$tlv$init", N_SECT, 2, 0, 16 + 8),
                ("_var", N_SECT | N_EXT, 3, 0, 32),
                ("__tlv_bootstrap", N_UNDF | N_EXT, 0, 0, 0),
            ],
        );
        let obj = parse_native_mach_o(&bytes).expect("parse");
        assert_eq!((obj.tls_bss_size, obj.tls_align), (16, 8));
        assert_eq!(obj.macho_tlv_descriptors, [8]);
        let fixup = |offset, part| MachoTlvFixup {
            offset,
            descriptor_index: 0,
            part,
        };
        assert_eq!(
            obj.macho_tlv_fixups,
            [fixup(8, AddrPart::InPage), fixup(0, AddrPart::Page)]
        );
        let var = obj.symbols.iter().find(|s| s.name == "var").expect("var");
        assert_eq!(
            (var.section, var.binding, var.kind, var.value),
            (NativeSymSection::Tls, STB_GLOBAL, STT_TLS, 8)
        );
        assert_eq!(u32le(&obj.text, 4), Some(0xD503_201F));
        assert_eq!(u32le(&obj.text, 8), Some(0x9100_0000));
    }

    /// The zero-fill follows the initialized template whatever the section
    /// order, aligned past it, and the template keeps its relocations.
    #[test]
    fn thread_data_and_bss_preserve_alignment_and_tdata_relocs() {
        let mut tdata = Sec::new(
            "__DATA",
            "__thread_data",
            S_THREAD_LOCAL_REGULAR,
            alloc::vec![0u8; 8],
        )
        .reloc(0, ARM64_RELOC_UNSIGNED, false, 3, true, 0);
        tdata.align = 3;
        let data = Sec::new("__DATA", "__data", 0, alloc::vec![1, 2, 3, 4]);
        let bytes = build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[thread_bss(16, 4), tdata, data],
            &[("_target", N_SECT | N_EXT, 3, 0, 24)],
        );
        let obj = parse_native_mach_o(&bytes).expect("parse");
        assert_eq!((obj.tls_data.len(), obj.tls_align), (8, 16));
        // 8 bytes of padding to 16, then 16 of zero-fill.
        assert_eq!(obj.tls_bss_size, 24);
        let [r] = obj.tls_relocs[..] else {
            panic!("{:?}", obj.tls_relocs);
        };
        assert_eq!((r.offset, r.rtype), (0, R_AARCH64_ABS64));
    }

    /// Crafted thread-local inputs are malformed input, not a panic or an
    /// allocation of the size they state.
    #[test]
    fn malformed_tls_inputs_are_refused() {
        let refused = |secs: &[Sec], syms: &[Sym]| {
            parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, secs, syms))
                .unwrap_err()
                .to_string()
        };
        assert!(refused(&[thread_bss(8, 64)], &[]).contains("align"));
        let mut huge = thread_vars(0);
        huge.size_override = Some(24 * 1_000_000);
        assert!(refused(&[huge], &[]).contains("past end of file"));
        let err = refused(&[thread_vars(1)], &[]);
        assert!(err.contains("entry 0 names no initial value"), "{err}");
        let adrp = || Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0x9000_0000]));
        let past = adrp().reloc(0, ARM64_RELOC_TLVP_LOAD_PAGE21, true, 2, true, 0);
        assert!(refused(&[past], &[]).contains("past the symbol table"));
        let ext = [("_ext_tls", N_UNDF | N_EXT, 0, 0, 0)];
        let unrelative = adrp().reloc(0, ARM64_RELOC_TLVP_LOAD_PAGE21, false, 2, true, 0);
        assert!(refused(&[unrelative], &ext).contains("pc-relative"));
        // A `nop`, and an `add` shifted by 12.
        for word in [0xD503_201F, 0x9140_0000] {
            let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[word])).reloc(
                0,
                ARM64_RELOC_TLVP_LOAD_PAGEOFF12,
                false,
                2,
                true,
                0,
            );
            assert!(refused(&[text], &ext).contains("no 64-bit `ldr` or `add`"));
        }
        let func = adrp().reloc(0, ARM64_RELOC_TLVP_LOAD_PAGE21, true, 2, true, 0);
        let err = refused(&[func], &[("_fn_sym", N_SECT | N_EXT, 1, 0, 0)]);
        assert!(err.contains("no thread-local variable"), "{err}");
    }

    /// A weak definition sharing an entry with a strong one resolves by
    /// name, where a strong definition elsewhere outranks it; the strong
    /// one's accesses keep the unit's descriptor.
    #[test]
    fn a_weak_tlv_alias_resolves_by_name() {
        let pair = [0x9000_0000, 0xF940_0000];
        let text = Sec::new(
            "__TEXT",
            "__text",
            PURE_INSTRUCTIONS,
            insns(&[pair, pair].concat()),
        )
        .reloc(12, ARM64_RELOC_TLVP_LOAD_PAGEOFF12, false, 2, true, 2)
        .reloc(8, ARM64_RELOC_TLVP_LOAD_PAGE21, true, 2, true, 2)
        .reloc(4, ARM64_RELOC_TLVP_LOAD_PAGEOFF12, false, 2, true, 1)
        .reloc(0, ARM64_RELOC_TLVP_LOAD_PAGE21, true, 2, true, 1);
        let tvars = thread_vars(1)
            .reloc(16, ARM64_RELOC_UNSIGNED, false, 3, true, 0)
            .reloc(0, ARM64_RELOC_UNSIGNED, false, 3, true, 3);
        let bytes = build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, thread_bss(8, 3), tvars],
            &[
                ("_strong$tlv$init", N_SECT, 2, 0, 16),
                ("_strong", N_SECT | N_EXT, 3, 0, 24),
                ("_weak_alias", N_SECT | N_EXT, 3, N_WEAK_DEF, 24),
                ("__tlv_bootstrap", N_UNDF | N_EXT, 0, 0, 0),
            ],
        );
        let obj = parse_native_mach_o(&bytes).expect("parse");
        assert_eq!(obj.macho_tlv_descriptors, [0, 0]);
        assert_eq!(obj.macho_tlv_descriptor_syms, [(1, "weak_alias".into())]);
        let taken: Vec<_> = (obj.macho_tlv_fixups.iter())
            .map(|f| (f.offset, f.descriptor_index))
            .collect();
        assert_eq!(taken, [(12, 1), (8, 1), (4, 0), (0, 0)]);
    }

    #[test]
    fn subtractor_pair_lowers_to_a_pc_relative_relocation() {
        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0xd503_201f]));
        let mut body = alloc::vec![0u8; 8];
        body.extend_from_slice(&(-8i64).to_le_bytes());
        let mut frame = Sec::new("__DATA", "__data", 0, body);
        frame.align = 3;
        // At offset 8: `_target - _here`, where `_here` is the section base.
        let frame = frame
            .reloc(8, ARM64_RELOC_SUBTRACTOR, false, 3, true, 1)
            .reloc(8, ARM64_RELOC_UNSIGNED, false, 3, true, 0);
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, frame],
            &[
                ("_target", N_SECT | N_EXT, 1, 0, 0),
                ("_here", N_SECT, 2, 0, 4),
            ],
        ))
        .expect("parse");
        assert_eq!(o.data_relocs.len(), 1);
        assert_eq!(o.data_relocs[0].rtype, R_AARCH64_PREL64);
        // K + r_address - B's offset in the patched section = -8 + 8 - 0.
        assert_eq!(o.data_relocs[0].addend, 0);
    }

    #[test]
    fn subtractor_across_sections_is_refused_by_name() {
        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0xd503_201f]));
        let mut frame = Sec::new("__DATA", "__data", 0, alloc::vec![0u8; 8]);
        frame.align = 3;
        let frame = frame
            .reloc(0, ARM64_RELOC_SUBTRACTOR, false, 3, true, 1)
            .reloc(0, ARM64_RELOC_UNSIGNED, false, 3, true, 0);
        let e = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, frame],
            &[
                ("_target", N_SECT | N_EXT, 1, 0, 0),
                ("_elsewhere", N_SECT, 1, 0, 0),
            ],
        ))
        .expect_err("cross-section difference must be refused");
        let m = alloc::format!("{e}");
        assert!(m.contains("SUBTRACTOR"), "{m}");
        assert!(m.contains("elsewhere"), "{m}");
    }

    /// `sym@GOT - .` in a data section is the distance to the symbol's
    /// slot, whatever the field holds (clang stores 0x40000004 for
    /// `_x@GOT - . + 8`, and ld64 resolves it as `_x@GOT - .`); in code it
    /// is no relocation Mach-O defines.
    #[test]
    fn pointer_to_got_in_data_is_the_distance_to_the_slot() {
        let text = |relocated: bool| {
            let t = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0xd503_201f]));
            if relocated {
                t.reloc(0, ARM64_RELOC_POINTER_TO_GOT, true, 2, true, 0)
            } else {
                t
            }
        };
        let data = Sec::new(
            "__DATA",
            "__const",
            0,
            0x4000_0004u32.to_le_bytes().to_vec(),
        )
        .reloc(0, ARM64_RELOC_POINTER_TO_GOT, true, 2, true, 0);
        let undef = [("_x", N_UNDF | N_EXT, 0, 0, 0)];
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text(false), data],
            &undef,
        ))
        .expect("parse");
        let [r] = o.relro_relocs[..] else {
            panic!("one relocation: {:?}", o.relro_relocs);
        };
        assert_eq!(
            (r.offset, r.sym_idx, r.rtype, r.addend),
            (0, 1, R_AARCH64_GOTPCREL32, 0)
        );
        let err = parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text(true)], &undef))
            .unwrap_err()
            .to_string();
        assert!(err.contains("relocation type 7"), "{err}");
    }

    #[test]
    fn relocated_read_only_section_joins_the_relro_stream() {
        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0xd503_201f]));
        let mut tbl = Sec::new("__DATA", "__const", 0, alloc::vec![0u8; 8]);
        tbl.align = 3;
        let tbl = tbl.reloc(0, ARM64_RELOC_UNSIGNED, false, 3, true, 0);
        let plain = Sec::new("__TEXT", "__const", 0, alloc::vec![7u8; 4]);
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, tbl, plain],
            &[("_g", N_UNDF | N_EXT, 0, 0, 0)],
        ))
        .expect("parse");
        assert_eq!(o.relro.len(), 8);
        assert_eq!(o.rodata, alloc::vec![7u8; 4]);
        assert_eq!(o.relro_relocs.len(), 1);
        assert!(o.data_relocs.is_empty());
        let fams: Vec<_> = o
            .sections
            .iter()
            .map(|s| (s.name.clone(), s.family))
            .collect();
        assert_eq!(fams[1].0, "__DATA,__const");
        assert_eq!(fams[1].1, SectionFamily::RelRo);
        assert_eq!(fams[2].1, SectionFamily::RoData);
    }

    #[test]
    fn symbol_shapes_map_onto_the_native_model() {
        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0xd503_201f]));
        let mut bss = Sec::new("__DATA", "__bss", S_ZEROFILL, Vec::new());
        bss.size_override = Some(16);
        bss.align = 3;
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, bss],
            &[
                // Common: size in n_value, log2 alignment in n_desc.
                ("_tentative", N_UNDF | N_EXT, 0, 3 << 8, 32),
                ("_hidden", N_SECT | N_EXT | N_PEXT, 1, 0, 0),
                ("_weakdef", N_SECT | N_EXT, 1, N_WEAK_DEF, 0),
                ("_zero", N_SECT | N_EXT, 2, 0, 8),
                ("_abs", N_ABS | N_EXT, 0, 0, 0x1234),
                ("ltmp0", N_SECT, 1, 0, 0),
                // An asm label without the C underscore.
                ("other_name", N_SECT | N_EXT, 1, 0, 0),
            ],
        ))
        .expect("parse");
        let by = |n: &str| o.symbols.iter().find(|s| s.name == n).expect(n).clone();
        assert_eq!(by("\u{1}other_name").binding, STB_GLOBAL);
        assert!(!o.symbols.iter().any(|s| s.name == "other_name"));
        let c = by("tentative");
        assert_eq!(c.section, NativeSymSection::Common);
        assert_eq!((c.value, c.size), (8, 32));
        assert_eq!(by("hidden").visibility, STV_HIDDEN);
        assert_eq!(by("weakdef").binding, STB_WEAK);
        assert_eq!(by("zero").section, NativeSymSection::Bss);
        assert_eq!(by("zero").value, 0);
        assert_eq!(by("abs").section, NativeSymSection::Abs);
        assert_eq!(by("abs").value, 0x1234);
        assert_eq!(by("\u{1}ltmp0").binding, STB_LOCAL);
        assert_eq!(o.bss_size, 16);
        assert_eq!(by("tentative").kind, STT_OBJECT);
        assert_eq!(by("hidden").kind, STT_FUNC);
    }

    /// A symbol keeps the section it is defined in, so a label at one
    /// section's end and one at the next's start, at one offset, stay apart.
    #[test]
    fn a_symbol_records_its_own_section() {
        let data = Sec::new("__DATA", "__data", 0, alloc::vec![1; 16]);
        let more = Sec::new("__DATA", "__more", 0, alloc::vec![2; 8]);
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[data, more],
            &[
                ("_data_end", N_SECT | N_EXT, 1, 0, 16),
                ("_more", N_SECT | N_EXT, 2, 0, 16),
            ],
        ))
        .expect("parse");
        let at = |n: &str| {
            let s = o.symbols.iter().find(|s| s.name == n).expect(n);
            (s.value, s.input_section)
        };
        assert_eq!(at("data_end"), (16, Some(0)));
        assert_eq!(at("more"), (16, Some(1)));
    }

    #[test]
    fn unwind_and_debug_sections_are_dropped_not_merged() {
        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0xd503_201f]));
        let cu = Sec::new(
            "__LD",
            "__compact_unwind",
            S_ATTR_DEBUG,
            alloc::vec![0u8; 32],
        )
        .reloc(0, ARM64_RELOC_UNSIGNED, false, 3, false, 1);
        let eh = Sec::new("__TEXT", "__eh_frame", 0xB, alloc::vec![0u8; 24]);
        let o = parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text, cu, eh], &[]))
            .expect("parse");
        assert_eq!(o.rodata.len(), 0);
        assert_eq!(o.data.len(), 0);
        let dropped: Vec<&str> = o.discarded.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            dropped,
            alloc::vec!["__LD,__compact_unwind", "__TEXT,__eh_frame"],
        );
        assert_eq!(o.compact_unwind.len(), 1, "read on its own");
        assert!(o.eh_frame.is_some(), "read on its own");
    }

    /// Each `__compact_unwind` entry places its function, relocated against
    /// the section or a symbol, with the personality routine and LSDA its
    /// relocations name; an entry deferring to a DWARF FDE takes neither.
    #[test]
    fn compact_unwind_entries_place_each_function() {
        let text = Sec::new(
            "__TEXT",
            "__text",
            PURE_INSTRUCTIONS,
            insns(&[0xd503_201f; 16]),
        );
        let entry = |addr: u64, enc: u32, lsda: u64| -> Vec<u8> {
            [
                &addr.to_le_bytes()[..],
                &0x10u32.to_le_bytes(),
                &enc.to_le_bytes(),
                &[0; 8],
                &lsda.to_le_bytes(),
            ]
            .concat()
        };
        let content = [
            entry(0x10, 0x0400_0000, 0),
            entry(0, 0x0200_0000, 0),
            entry(0x20, 0x0300_0040, 0),
            entry(0x30, 0x4400_0000, 8),
        ]
        .concat();
        // Descending addresses, as Mach-O stores them.
        let cu = Sec::new("__LD", "__compact_unwind", S_ATTR_DEBUG, content)
            .reloc(120, ARM64_RELOC_UNSIGNED, false, 3, false, 1)
            .reloc(112, ARM64_RELOC_UNSIGNED, false, 3, true, 1)
            .reloc(96, ARM64_RELOC_UNSIGNED, false, 3, false, 1)
            .reloc(64, ARM64_RELOC_UNSIGNED, false, 3, false, 1)
            .reloc(32, ARM64_RELOC_UNSIGNED, false, 3, true, 0)
            .reloc(0, ARM64_RELOC_UNSIGNED, false, 3, false, 1);
        let syms: [Sym; 2] = [
            ("_g", N_SECT | N_EXT, 1, 0, 0),
            ("___gxx_personality_v0", N_UNDF | N_EXT, 0, 0, 0),
        ];
        let o = parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text, cu], &syms))
            .expect("parse");
        let got: Vec<(u64, u32, Option<&str>, Option<i64>)> = (o.compact_unwind.iter())
            .map(|e| {
                let personality = e.personality.map(|(s, _)| o.symbols[s].name.as_str());
                (e.text_offset, e.encoding, personality, e.lsda.map(|l| l.1))
            })
            .collect();
        assert_eq!(
            got,
            [
                (0x10, 0x0400_0000, None, None),
                (0, 0x0200_0000, None, None),
                (0x20, 0x0300_0040, None, None),
                (0x30, 0x4400_0000, Some("__gxx_personality_v0"), Some(8)),
            ]
        );
    }

    /// `__eh_frame` is read with the fields its relocations fill and the
    /// FDEs, each naming its function through the field 8 bytes in.
    #[test]
    fn eh_frame_reads_its_fields_and_fdes() {
        let text = || {
            Sec::new(
                "__TEXT",
                "__text",
                PURE_INSTRUCTIONS,
                insns(&[0xd65f_03c0; 4]),
            )
        };
        let mut table = alloc::vec![24, 0, 0, 0, 0, 0, 0, 0, 1, b'z', b'P', b'R', 0, 1, 0x78, 30];
        table.extend([6, 0x9b, 0, 0, 0, 0, 0x10, 0x0c, 31, 0, 0, 0]);
        table.extend([0x18, 0, 0, 0, 32, 0, 0, 0]);
        table.extend((-36i64).to_le_bytes());
        table.extend(16u64.to_le_bytes());
        table.extend([0; 4]);
        let eh = |table: &[u8]| Sec::new("__TEXT", "__eh_frame", 0x6800_000B, table.to_vec());
        let syms: [Sym; 3] = [
            ("_f", N_SECT | N_EXT, 1, 0, 0),
            ("ltmp1", N_SECT, 2, 0, 16),
            ("___gxx_personality_v0", N_UNDF | N_EXT, 0, 0, 0),
        ];
        let relocated = eh(&table)
            .reloc(36, ARM64_RELOC_SUBTRACTOR, false, 3, true, 1)
            .reloc(36, ARM64_RELOC_UNSIGNED, false, 3, true, 0)
            .reloc(18, ARM64_RELOC_POINTER_TO_GOT, true, 2, true, 2);
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text(), relocated],
            &syms,
        ))
        .expect("parse");
        let input = o.eh_frame.expect("the table");
        assert_eq!(input.bytes, table);
        assert_eq!(
            input.fields,
            [
                EhFrameInputField {
                    offset: 18,
                    width: 4,
                    target: (3, 0),
                    got: true,
                },
                EhFrameInputField {
                    offset: 36,
                    width: 8,
                    target: (1, 0),
                    got: false,
                },
            ]
        );
        assert_eq!(input.fdes, [28]);

        // An absolute address would need a load-time fixup in `__TEXT`.
        let absolute = eh(&table).reloc(36, ARM64_RELOC_UNSIGNED, false, 3, true, 0);
        let m = alloc::format!(
            "{}",
            parse_native_mach_o(&build(
                CPU_TYPE_ARM64,
                MH_OBJECT,
                &[text(), absolute],
                &syms
            ))
            .expect_err("absolute")
        );
        assert!(m.contains("not a pc-relative field"), "{m}");
        let unnamed = eh(&table);
        let m = alloc::format!(
            "{}",
            parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text(), unnamed], &syms))
                .expect_err("FDE without its function")
        );
        assert!(m.contains("through no relocation"), "{m}");
    }

    #[test]
    fn mod_init_func_becomes_an_init_entry() {
        let text = Sec::new(
            "__TEXT",
            "__text",
            PURE_INSTRUCTIONS,
            insns(&[0xd503_201f; 4]),
        );
        // An extern relocation carries its addend in the slot, which a
        // producer leaves zero for a plain constructor pointer.
        let mut init = Sec::new("__DATA", "__mod_init_func", 0x9, alloc::vec![0u8; 8]);
        init.align = 3;
        let init = init.reloc(0, ARM64_RELOC_UNSIGNED, false, 3, true, 0);
        let o = parse_native_mach_o(&build(
            CPU_TYPE_ARM64,
            MH_OBJECT,
            &[text, init],
            &[("_ctor", N_SECT | N_EXT, 1, 0, 8)],
        ))
        .expect("parse");
        assert_eq!(o.init_funcs.len(), 1);
        assert_eq!(o.init_funcs[0].table, InitTable::Init(None));
        assert_eq!(o.init_funcs[0].target, InitTarget::Text(8));
        assert!(o.data.is_empty());
    }

    #[test]
    fn unsupported_forms_are_refused_by_name() {
        let base = |s: Sec| {
            build(
                CPU_TYPE_ARM64,
                MH_OBJECT,
                &[s],
                &[("_g", N_UNDF | N_EXT, 0, 0, 0)],
            )
        };

        let tls = Sec::new(
            "__DATA",
            "__thread_init",
            S_THREAD_LOCAL_INIT_FUNCTION_POINTERS,
            alloc::vec![0u8; 8],
        );
        let m = alloc::format!("{}", parse_native_mach_o(&base(tls)).expect_err("tls"));
        assert!(m.contains("thread-local"), "{m}");

        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0x9000_0000]));
        let scattered = Sec {
            relocs: alloc::vec![(0x8000_0000, 0, false, 2, false, 0)],
            ..text
        };
        let m = alloc::format!(
            "{}",
            parse_native_mach_o(&base(scattered)).expect_err("scattered"),
        );
        assert!(m.contains("scattered"), "{m}");

        // ARM64_RELOC_POINTER_TO_GOT (7) has no AAELF64 translation here.
        let unhandled = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0x9000_0000]))
            .reloc(0, 7, false, 2, true, 0);
        let m = alloc::format!(
            "{}",
            parse_native_mach_o(&base(unhandled)).expect_err("type 7"),
        );
        assert!(m.contains("relocation type 7"), "{m}");

        let x86 = build(CPU_TYPE_X86_64, MH_OBJECT, &[], &[]);
        let m = alloc::format!("{}", parse_native_mach_o(&x86).expect_err("x86_64"));
        assert!(m.contains("x86_64"), "{m}");

        let exe = build(CPU_TYPE_ARM64, 0x2, &[], &[]);
        let m = alloc::format!("{}", parse_native_mach_o(&exe).expect_err("MH_EXECUTE"));
        assert!(m.contains("not relocatable"), "{m}");
    }

    #[test]
    fn a_section_relative_instruction_relocation_is_refused() {
        let text = Sec::new("__TEXT", "__text", PURE_INSTRUCTIONS, insns(&[0x9400_0000])).reloc(
            0,
            ARM64_RELOC_BRANCH26,
            true,
            2,
            false,
            1,
        );
        let e = parse_native_mach_o(&build(CPU_TYPE_ARM64, MH_OBJECT, &[text], &[]))
            .expect_err("section-relative branch");
        let m = alloc::format!("{e}");
        assert!(m.contains("section-relative"), "{m}");
    }

    /// Wrap per-arch slices into a fat container, 32- or 64-bit form.
    /// Slices are 8-aligned as `lipo` aligns them.
    fn fat(entries: &[(u32, u32, &[u8])], wide: bool) -> Vec<u8> {
        let entry_size = if wide { 32 } else { 20 };
        let mut out = Vec::new();
        out.extend_from_slice(&if wide { FAT_MAGIC_64 } else { FAT_MAGIC }.to_be_bytes());
        out.extend_from_slice(&(entries.len() as u32).to_be_bytes());
        let mut off = (8 + entries.len() * entry_size).next_multiple_of(8);
        let mut offs = Vec::new();
        for (cputype, cpusubtype, body) in entries {
            offs.push(off);
            out.extend_from_slice(&cputype.to_be_bytes());
            out.extend_from_slice(&cpusubtype.to_be_bytes());
            if wide {
                out.extend_from_slice(&(off as u64).to_be_bytes());
                out.extend_from_slice(&(body.len() as u64).to_be_bytes());
                out.extend_from_slice(&3u32.to_be_bytes());
                out.extend_from_slice(&0u32.to_be_bytes());
            } else {
                out.extend_from_slice(&(off as u32).to_be_bytes());
                out.extend_from_slice(&(body.len() as u32).to_be_bytes());
                out.extend_from_slice(&3u32.to_be_bytes());
            }
            off = (off + body.len()).next_multiple_of(8);
        }
        for (i, (_, _, body)) in entries.iter().enumerate() {
            out.resize(offs[i], 0);
            out.extend_from_slice(body);
        }
        out
    }

    #[test]
    fn fat_slice_selects_the_matching_cputype() {
        let obj = build(CPU_TYPE_ARM64, MH_OBJECT, &[], &[]);
        let blob = fat(
            &[(CPU_TYPE_X86_64, 3, b"X86BYTES"), (CPU_TYPE_ARM64, 0, &obj)],
            false,
        );
        assert!(is_mach_o_fat(&blob));
        assert!(!is_mach_o_fat(&obj));
        let arm = mach_o_fat_slice(&blob, NativeMachine::Aarch64).expect("arm64 slice");
        assert_eq!(arm, &obj[..]);
        parse_native_mach_o(arm).expect("the slice parses as MH_OBJECT");
        let x86 = mach_o_fat_slice(&blob, NativeMachine::X86_64).expect("x86_64 slice");
        assert_eq!(x86, b"X86BYTES");
        // No matching cputype, not a fat container, truncated extent.
        let ppc = fat(&[(0x12, 0, b"PPC")], false);
        assert!(mach_o_fat_slice(&ppc, NativeMachine::Aarch64).is_none());
        assert!(mach_o_fat_slice(&obj, NativeMachine::Aarch64).is_none());
        let mut short = fat(&[(CPU_TYPE_ARM64, 0, &obj)], false);
        short.truncate(short.len() - 4);
        assert!(mach_o_fat_slice(&short, NativeMachine::Aarch64).is_none());
    }

    /// The 64-bit fat form (`FAT_MAGIC_64`) carries 8-byte offsets.
    #[test]
    fn fat64_container_resolves_slices() {
        let obj = build(CPU_TYPE_ARM64, MH_OBJECT, &[], &[]);
        let blob = fat(&[(CPU_TYPE_ARM64, 0, &obj)], true);
        let arm = mach_o_fat_slice(&blob, NativeMachine::Aarch64).expect("arm64 slice");
        assert_eq!(arm, &obj[..]);
    }

    /// arm64 and arm64e are not ABI-compatible; a plain arm64 slice
    /// wins over arm64e whichever order the container lists them, and
    /// arm64e alone still resolves (its symbol surface is usable even
    /// where its code is not linked).
    #[test]
    fn fat_slice_prefers_arm64_over_arm64e() {
        let with_both = fat(
            &[
                (CPU_TYPE_ARM64, CPU_SUBTYPE_ARM64E, b"ARM64E"),
                (CPU_TYPE_ARM64, 0, b"ARM64"),
            ],
            false,
        );
        assert_eq!(
            mach_o_fat_slice(&with_both, NativeMachine::Aarch64).expect("slice"),
            b"ARM64",
        );
        // Capability bits in the high byte do not hide the subtype.
        let flagged = fat(
            &[(CPU_TYPE_ARM64, 0x8000_0000 | CPU_SUBTYPE_ARM64E, b"E")],
            false,
        );
        assert_eq!(
            mach_o_fat_slice(&flagged, NativeMachine::Aarch64).expect("slice"),
            b"E",
        );
    }
}
