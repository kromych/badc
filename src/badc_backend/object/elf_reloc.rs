//! ELF64 ET_REL writer -- emits a standard relocatable object from a per-TU
//! [`Build`].

#![cfg(feature = "std")]

use crate::badc_backend::object::elf_abi::{
    ELFOSABI_GNU, EM_386, EM_AARCH64, EM_X86_64, ET_REL, GRP_COMDAT, NT_GNU_PROPERTY_TYPE_0,
    SHF_ALLOC, SHF_EXECINSTR, SHF_GNU_RETAIN, SHF_GROUP, SHF_INFO_LINK, SHF_LINK_ORDER, SHF_MERGE,
    SHF_STRINGS, SHF_TLS, SHF_WRITE, SHN_LORESERVE, SHN_XINDEX, SHT_FINI_ARRAY, SHT_GROUP,
    SHT_INIT_ARRAY, SHT_LLVM_DEPENDENT_LIBRARIES, SHT_NOBITS, SHT_NOTE, SHT_PREINIT_ARRAY,
    SHT_PROGBITS, SHT_REL, SHT_RELA, SHT_STRTAB, SHT_SYMTAB, SHT_SYMTAB_SHNDX, STB_GLOBAL,
    STB_GNU_UNIQUE, STB_LOCAL, STB_WEAK, STT_FILE, STT_FUNC, STT_NOTYPE, STT_OBJECT, STT_SECTION,
    STT_TLS, STV_DEFAULT,
};

use crate::badc_codegen::diag::Code;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

use super::Machine;
use super::dwarf_reloc::{self, DwarfReloc, DwarfRelocTarget};
use super::elf_class::{
    Elf64Ehdr, Elf64Rela, Elf64Shdr, Elf64Sym, ElfClass, SymSection, e_shnum_field,
    e_shstrndx_field, write_ehdr, write_shdr, write_sym,
};
use super::strtab::build_string_table;
use super::{AddrPart, Build};
use crate::badc_codegen::AbsAddrTarget;
use crate::badc_codegen::CodeModel;
use crate::badc_codegen::asm::{AsmSymDecl, AsmSymValue};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::layout::{DATA_ALIGN_MIN, congruent_at, round_up, write_struct};
use crate::badc_codegen::map_syms::{self, MapClass, MapMark};
use crate::badc_codegen::program::alias_chain_end;
use crate::badc_codegen::program::{Program, SymVisibility};
// Relocation types this writer emits. `R_AARCH64_ADR_GOT_PAGE` /
// `R_AARCH64_LD64_GOT_LO12_NC` take a dylib-routed import's address through
// the GOT, because the symbol binds against a shared object at load time; a
// direct page relocation would force a copy relocation or a canonical PLT
// entry for a symbol that always lives in a shared library.
use super::elf_reloc_types::{
    R_386_8, R_386_16, R_386_32, R_386_PC8, R_386_PC16, R_386_PC32, R_386_PLT32, R_AARCH64_ABS32,
    R_AARCH64_ABS64, R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_LO21,
    R_AARCH64_ADR_PREL_PG_HI21, R_AARCH64_CALL26, R_AARCH64_CONDBR19, R_AARCH64_JUMP26,
    R_AARCH64_LD_PREL_LO19, R_AARCH64_LD64_GOT_LO12_NC, R_AARCH64_LDST8_ABS_LO12_NC,
    R_AARCH64_LDST16_ABS_LO12_NC, R_AARCH64_LDST32_ABS_LO12_NC, R_AARCH64_LDST64_ABS_LO12_NC,
    R_AARCH64_LDST128_ABS_LO12_NC, R_AARCH64_MOVW_SABS_G0, R_AARCH64_MOVW_SABS_G1,
    R_AARCH64_MOVW_SABS_G2, R_AARCH64_MOVW_UABS_G0, R_AARCH64_MOVW_UABS_G0_NC,
    R_AARCH64_MOVW_UABS_G1, R_AARCH64_MOVW_UABS_G1_NC, R_AARCH64_MOVW_UABS_G2,
    R_AARCH64_MOVW_UABS_G2_NC, R_AARCH64_MOVW_UABS_G3, R_AARCH64_PREL32, R_AARCH64_PREL64,
    R_AARCH64_TLS_DTPREL64, R_AARCH64_TLSDESC_ADD_LO12, R_AARCH64_TLSDESC_ADR_PAGE21,
    R_AARCH64_TLSDESC_CALL, R_AARCH64_TLSDESC_LD64_LO12, R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21,
    R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC, R_AARCH64_TLSLD_ADD_DTPREL_HI12,
    R_AARCH64_TLSLD_ADD_DTPREL_LO12_NC, R_AARCH64_TLSLE_ADD_TPREL_HI12,
    R_AARCH64_TLSLE_ADD_TPREL_LO12_NC, R_AARCH64_TSTBR14, R_X86_64_8, R_X86_64_16, R_X86_64_32,
    R_X86_64_32S, R_X86_64_64, R_X86_64_DTPOFF32, R_X86_64_DTPOFF64, R_X86_64_GOTPC32_TLSDESC,
    R_X86_64_GOTTPOFF, R_X86_64_PC8, R_X86_64_PC16, R_X86_64_PC32, R_X86_64_PC64, R_X86_64_PLT32,
    R_X86_64_REX_GOTPCRELX, R_X86_64_TLSDESC_CALL, R_X86_64_TPOFF32, TLS_MODULE_BASE,
    i386_field_width, i386_reloc_desc,
};
use super::elf_reloc_types::{
    R_386_GOT32, R_386_GOT32X, R_386_GOTOFF, R_X86_64_GOT32, R_X86_64_GOT64, R_X86_64_GOTOFF64,
    R_X86_64_GOTPCREL, R_X86_64_GOTPCREL64, R_X86_64_GOTPCRELX, R_X86_64_TLSGD, R_X86_64_TLSLD,
    R_X86_64_TPOFF64,
};

mod placement;
mod relocations;
mod sections;
mod symbols;

const ELF_DATA_LSB: u8 = 1;
const ELF_VERSION_CURRENT: u8 = 1;

// `.note.badc` record types and the `desc` each one carries. The linker
// parses them back; a record with an empty payload is not emitted.
//   DYLIBS              NUL-separated dylib paths.
//   BINDING_MAP         (u32 dylib_index, NUL local name) per import.
//   EXPORTS             NUL-separated `#pragma export` names.
//   TLS_INDEX           u64 `.text` offsets of the Win64 `_tls_index` sites.
//   MACHO_TLV_DESC      u64 offset_in_block per thread-local variable.
//   MACHO_TLV_FIXUP     (u64 adrp offset, u64 descriptor index) pairs.
//   COPY_RELOC          (NUL local, NUL host) pairs from `#pragma binding`.
//   TLS_SYM             (u64 tls_offset, u64 size, NUL name) per defined
//                       thread-local variable.
//   MACHO_TLV_DESC_SYM  (u64 descriptor index, NUL name) per descriptor
//                       whose variable another unit defines.
//   ELF_TPOFF           (u64 imm offset, u8 kind, u64 local offset | NUL
//                       name) per Linux x86_64 TLS access site.
//   PROLOGUE_END        (u64 entry, u64 post-prologue) `.text` offsets.
//   EXTERN_DATA         NUL-separated names this unit takes the address of
//                       through an undefined symbol; every undefined
//                       reference is typed STT_NOTYPE.
const NT_BADC_DYLIBS: u32 = 1;
const NT_BADC_BINDING_MAP: u32 = 2;
const NT_BADC_EXPORTS: u32 = 3;
pub(crate) const NT_BADC_TLS_INDEX: u32 = 4;
pub(crate) const NT_BADC_MACHO_TLV_DESC: u32 = 5;
pub(crate) const NT_BADC_MACHO_TLV_FIXUP: u32 = 6;
const NT_BADC_COPY_RELOC: u32 = 7;
pub(crate) const NT_BADC_TLS_SYM: u32 = 8;
pub(crate) const NT_BADC_MACHO_TLV_DESC_SYM: u32 = 9;
pub(crate) const NT_BADC_ELF_TPOFF: u32 = 10;
pub(crate) const NT_BADC_PROLOGUE_END: u32 = 11;
const NT_BADC_EXTERN_DATA: u32 = 12;
pub(crate) const NT_BADC_EARLY_RETURN: u32 = 13;
/// `(function, begin, end, target, handler)` per `__try` scope-table row.
pub(crate) const NT_BADC_SEH_SCOPE: u32 = 15;
/// `(u64 entry, record)` per function: its prologue's unwind steps
/// (`UnwindSteps::encode`).
pub(crate) const NT_BADC_UNWIND: u32 = 16;
/// `#pragma comment(linker, ...)` strings, NUL-separated.
const NT_BADC_LINKER_DIRECTIVES: u32 = 17;
/// `(u64 lo, u64 hi, u64 base, name NUL)` per code range carved into a named
/// section: the other records' code offsets in `[lo, hi)` lie from `base` in
/// that section, the rest at the same offset in `.text`.
pub(crate) const NT_BADC_TEXT_CARVE: u32 = 18;
/// `(name NUL, record)` per asm function its `.seh_*` directives describe:
/// the function the symbol names and its unwind steps.
const NT_BADC_SYMBOL_UNWIND: u32 = 19;
/// `(import NUL, local NUL)` per function import whose binding names it under
/// another C name: the export, less Mach-O's `_`, is not the local name.
const NT_BADC_BINDING_LOCAL: u32 = 20;
/// The target of a `__finally` row, the handler of a row whose filter is
/// the constant `EXCEPTION_EXECUTE_HANDLER`.
pub(crate) const SEH_NONE: u64 = u64::MAX;
const RODATA_SECTION: &str = ".rodata";
const DATA_REL_RO_SECTION: &str = ".data.rel.ro";

/// `.bss` and `.bss.*` name zero-fill storage by convention (the
/// assembler's default section attributes, mirrored by the linker's family
/// classifier): such a section is `SHT_NOBITS` and admits only
/// zero-initialized members.
fn is_bss_family(name: &str) -> bool {
    name == ".bss" || name.starts_with(".bss.")
}

/// Data-segment byte offsets that carry a relocated pointer slot.
fn relocated_data_offsets(
    program: &Program,
    label_relocs: &[crate::badc_codegen::LabelReloc],
) -> alloc::collections::BTreeSet<u64> {
    let mut out = alloc::collections::BTreeSet::new();
    for off in program
        .data_relocs
        .iter()
        .map(|r| r.data_offset)
        .chain(program.code_relocs.iter().map(|r| r.data_offset))
        .chain(program.extern_data_relocs.iter().map(|r| r.data_offset))
        .chain(label_relocs.iter().map(|r| r.data_offset))
    {
        out.insert(off);
    }
    out
}

/// The `SHF_*` flags an assembled section's flag letters ask for, and
/// whether they ask for uninitialized storage. ELF reads each letter as one
/// flag. A PE target reads the COFF letters as the characteristics they
/// name (PE/COFF, "Section Flags"): `x` code, `d` initialized data, `b`
/// uninitialized data, `r` read-only, `w` writable, `n` and `e` not loaded,
/// and `y` not readable, which only a section not loaded can be. Such a
/// section is allocated unless not loaded, and writable when `w` says so
/// or when it holds data `r` does not make read-only.
fn asm_section_flags(name: &str, letters: &str, pe: bool) -> Result<(u64, bool), C5Error> {
    let has = |c: char| letters.contains(c);
    let mut flags: u64 = 0;
    for c in letters.chars() {
        flags |= match c {
            'a' => SHF_ALLOC,
            'w' => SHF_WRITE,
            'x' => SHF_EXECINSTR,
            'M' => SHF_MERGE,
            'S' => SHF_STRINGS,
            'o' => SHF_LINK_ORDER,
            'G' => SHF_GROUP,
            'T' => SHF_TLS,
            'R' if !pe => SHF_GNU_RETAIN,
            'd' | 'b' | 'r' | 'n' | 'e' if pe => 0,
            'y' if pe && (has('n') || has('e')) => 0,
            _ => return Err(asm_section_err(name, &alloc::format!("section flag `{c}`"))),
        };
    }
    let nobits = pe && has('b');
    if pe {
        let loaded = !has('n') && !has('e');
        if loaded && "xdbrw".chars().any(has) {
            flags |= SHF_ALLOC;
        }
        if !loaded {
            flags &= !SHF_ALLOC;
        }
        if (has('d') || has('b')) && !has('r') {
            flags |= SHF_WRITE;
        }
    }
    Ok((flags, nobits))
}

/// The characteristics a PE target gives an assembled section named with no
/// flags: those of its special section in PE/COFF ("Special Sections"), a
/// grouped `name$suffix` taking its `name`'s ("Grouped Sections"), in COFF
/// letters. ELF's special names come from the directive; these do not.
fn pe_special_section_letters(name: &str) -> Option<&'static str> {
    Some(match name.split('$').next().unwrap_or(name) {
        ".text" => "x",
        ".data" | ".sdata" | ".idata" => "dw",
        ".bss" | ".sbss" => "b",
        ".rdata" | ".srdata" | ".xdata" | ".pdata" | ".edata" => "dr",
        _ => return None,
    })
}

/// Diagnostic for an assembler `.section` / `.pushsection` argument the
/// relocatable writer cannot reproduce faithfully.
fn asm_section_err(name: &str, what: &str) -> C5Error {
    C5Error::hard(
        Code::OBJECT_FORMAT,
        alloc::format!(
            "inline asm: section `{name}` requests {what}, which the object writer does not emit"
        ),
    )
}

/// The AArch64 ELF `st_other` flag of a function that may follow a variant
/// procedure call standard (AAELF64, Symbol Table).
pub(crate) const STO_AARCH64_VARIANT_PCS: u8 = 0x80;

const ELF64_RELA_SIZE: usize = 24;

/// psABI whose relocation numbers an object carries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RelocAbi {
    X86_64,
    I386,
    Aarch64,
}

impl RelocAbi {
    fn of(machine: Machine, class: ElfClass) -> RelocAbi {
        match (machine, class.is32()) {
            (Machine::X86_64, false) => RelocAbi::X86_64,
            (Machine::X86_64, true) => RelocAbi::I386,
            (Machine::Aarch64, _) => RelocAbi::Aarch64,
        }
    }

    /// Absolute relocation reading a `width`-byte field, or `None` when the
    /// psABI defines none: i386 has no 8-byte relocation.
    fn abs(self, width: u32) -> Option<u32> {
        Some(match (self, width) {
            (RelocAbi::X86_64, 8) => R_X86_64_64,
            (RelocAbi::X86_64, 4) => R_X86_64_32,
            (RelocAbi::I386, 4) => R_386_32,
            (RelocAbi::Aarch64, 8) => R_AARCH64_ABS64,
            (RelocAbi::Aarch64, 4) => R_AARCH64_ABS32,
            _ => return None,
        })
    }
}

fn e_machine_for(abi: RelocAbi) -> u16 {
    match abi {
        RelocAbi::X86_64 => EM_X86_64,
        RelocAbi::I386 => EM_386,
        RelocAbi::Aarch64 => EM_AARCH64,
    }
}

/// Section type a relocation table takes in this class. i386 is the only
/// psABI badc emits that uses `SHT_REL`, whose records carry no addend
/// field.
fn reloc_sht(class: ElfClass) -> u32 {
    if class.is32() { SHT_REL } else { SHT_RELA }
}

/// On-disk size of one relocation record, matching [`reloc_sht`].
fn reloc_entsize(class: ElfClass) -> u64 {
    if class.is32() {
        class.rel_size()
    } else {
        class.rela_size()
    }
}

/// Section-name prefix matching [`reloc_sht`].
fn reloc_prefix(class: ElfClass) -> &'static str {
    if class.is32() { ".rel" } else { ".rela" }
}

/// Write each entry's addend into the field it relocates, at the width its
/// type reads.
fn fold_rel_addends(class: ElfClass, table: &[u8], body: &mut [u8]) -> Result<(), C5Error> {
    if !class.is32() {
        return Ok(());
    }
    for row in table.as_chunks::<ELF64_RELA_SIZE>().0.iter() {
        let off = u64::from_le_bytes(row[0..8].try_into().unwrap()) as usize;
        let rtype = u64::from_le_bytes(row[8..16].try_into().unwrap()) as u32;
        let addend = i64::from_le_bytes(row[16..24].try_into().unwrap());
        let Some(width) = i386_field_width(rtype) else {
            return Err(C5Error::internal(alloc::format!(
                "elf_reloc: {} carries no field for an implicit addend",
                i386_reloc_desc(rtype)
            )));
        };
        let end = off + width as usize;
        if end > body.len() {
            return Err(C5Error::internal(alloc::format!(
                "elf_reloc: {} at 0x{off:x} (width {width}) past section end (length {})",
                i386_reloc_desc(rtype),
                body.len()
            )));
        }
        body[off..end].copy_from_slice(&addend.to_le_bytes()[..width as usize]);
    }
    Ok(())
}

/// Encode an ELF64-shaped relocation table at the class's width,
/// re-splitting `r_info` for the class.
fn encode_reloc_table(class: ElfClass, table: &[u8]) -> Vec<u8> {
    if !class.is32() {
        return table.to_vec();
    }
    let mut out = Vec::with_capacity(table.len() / ELF64_RELA_SIZE * 8);
    for row in table.as_chunks::<ELF64_RELA_SIZE>().0.iter() {
        let r_offset = u64::from_le_bytes(row[0..8].try_into().unwrap());
        let r_info = u64::from_le_bytes(row[8..16].try_into().unwrap());
        let info = class.reloc_info((r_info >> 32) as u32, r_info as u32);
        out.extend_from_slice(&(r_offset as u32).to_le_bytes());
        out.extend_from_slice(&(info as u32).to_le_bytes());
    }
    out
}

/// A section appended after the fixed and named sets, with its `.rela`
/// companion: an `.init_array` / `.fini_array` group, one function's
/// `__patchable_function_entries`, or `__mcount_loc`.
struct TailSection {
    name: String,
    sh_type: u32,
    flags: u64,
    align: u64,
    entsize: u64,
    link: u32,
    count: usize,
    rela: Vec<u8>,
}

/// Group `init_funcs` by (destructor?, priority) into `.init_array` /
/// `.fini_array` sections, building each group's `.rela` payload that binds
/// slot `i` to its function symbol.
fn build_init_array_sections(
    init_funcs: &[crate::badc_codegen::program::InitFunc],
    func_symidx_by_name: &alloc::collections::BTreeMap<String, u32>,
    rtype_abs64: u32,
) -> Result<Vec<TailSection>, C5Error> {
    if init_funcs.is_empty() {
        return Ok(Vec::new());
    }
    let mut groups: alloc::collections::BTreeMap<(bool, bool, u32), Vec<u32>> =
        alloc::collections::BTreeMap::new();
    for f in init_funcs {
        let sym_idx = *func_symidx_by_name.get(&f.name).ok_or_else(|| {
            C5Error::internal(format!(
                "elf_reloc: init/fini function `{}` has no .symtab entry",
                f.name
            ))
        })?;
        let key = (
            f.is_destructor,
            f.priority.is_none(),
            f.priority.unwrap_or(0),
        );
        groups.entry(key).or_default().push(sym_idx);
    }
    let mut out = Vec::with_capacity(groups.len());
    for ((is_dtor, no_prio, prio), sym_idxs) in groups {
        let base = if is_dtor {
            ".fini_array"
        } else {
            ".init_array"
        };
        let name = if no_prio {
            base.to_string()
        } else {
            format!("{base}.{prio:05}")
        };
        let mut rela = Vec::with_capacity(sym_idxs.len() * ELF64_RELA_SIZE);
        for (i, sym_idx) in sym_idxs.iter().enumerate() {
            write_struct(
                &mut rela,
                &Elf64Rela {
                    r_offset: (i * 8) as u64,
                    r_info: ((*sym_idx as u64) << 32) | rtype_abs64 as u64,
                    r_addend: 0,
                },
            );
        }
        out.push(TailSection {
            name,
            sh_type: if is_dtor {
                SHT_FINI_ARRAY
            } else {
                SHT_INIT_ARRAY
            },
            flags: SHF_ALLOC | SHF_WRITE,
            align: 8,
            entsize: 8,
            link: 0,
            count: sym_idxs.len(),
            rela,
        });
    }
    Ok(out)
}

/// One slot's binding: `R_*_64` against the text section holding
/// `text_off`, the offset carried as the addend, and that section's nominal
/// index.
fn text_slot_rela(
    slot: usize,
    text_off: usize,
    carve: &CarvePlan,
    text_sym_idx: u64,
    text_shndx: u32,
    rtype_abs64: u32,
) -> (Elf64Rela, u32) {
    let (sym, addend, shndx) = match carve.map_text(text_off as u64) {
        Some((e, new_off)) => (carve.sym_idx[e], new_off as i64, carve.shndx[e]),
        None => (text_sym_idx, text_off as i64, text_shndx),
    };
    (
        Elf64Rela {
            r_offset: (slot * 8) as u64,
            r_info: (sym << 32) | rtype_abs64 as u64,
            r_addend: addend,
        },
        shndx,
    )
}

/// `-fpatchable-function-entry`'s record per function: one 8-byte slot in a
/// `__patchable_function_entries` section of its own, `SHF_LINK_ORDER` on
/// the text section holding the function and relocated to the NOP area's
/// first byte, so a linker dropping the function drops the record with it.
/// The section is writable, allocated, and 8-aligned.
fn build_patchable_entry_sections(
    build: &Build,
    carve: &CarvePlan,
    text_sym_idx: u64,
    text_shndx: u32,
    rtype_abs64: u32,
) -> Vec<TailSection> {
    build
        .patchable_entries
        .iter()
        .map(|area| {
            let (rela, link) =
                text_slot_rela(0, area.start, carve, text_sym_idx, text_shndx, rtype_abs64);
            let mut bytes = Vec::with_capacity(ELF64_RELA_SIZE);
            write_struct(&mut bytes, &rela);
            TailSection {
                name: String::from("__patchable_function_entries"),
                sh_type: SHT_PROGBITS,
                flags: SHF_ALLOC | SHF_WRITE | SHF_LINK_ORDER,
                align: 8,
                entsize: 0,
                link,
                count: 1,
                rela: bytes,
            }
        })
        .collect()
}

/// `-mrecord-mcount`'s `__mcount_loc`: one 8-byte slot per profiling call
/// site, relocated to the call.
fn build_mcount_loc_section(
    build: &Build,
    carve: &CarvePlan,
    text_sym_idx: u64,
    text_shndx: u32,
    rtype_abs64: u32,
) -> Option<TailSection> {
    if build.mcount_sites.is_empty() {
        return None;
    }
    let mut rela = Vec::with_capacity(build.mcount_sites.len() * ELF64_RELA_SIZE);
    for (slot, &site) in build.mcount_sites.iter().enumerate() {
        let (r, _) = text_slot_rela(slot, site, carve, text_sym_idx, text_shndx, rtype_abs64);
        write_struct(&mut rela, &r);
    }
    Some(TailSection {
        name: String::from("__mcount_loc"),
        sh_type: SHT_PROGBITS,
        flags: SHF_ALLOC,
        align: 1,
        entsize: 0,
        link: 0,
        count: build.mcount_sites.len(),
        rela,
    })
}

/// One byte range moving from `.text` / `.data` / `.bss` into a named
/// section: `[old_lo, old_hi)` in the pre-carve offset space lands at
/// `new_base` within `table.entries[entry]`.
#[derive(Debug, Clone, Copy)]
struct CarveRange {
    old_lo: u64,
    old_hi: u64,
    new_base: u64,
    entry: usize,
}

/// The `__attribute__((section("name")))` placement plan: the named
/// sections plus the maps that retarget symbols and relocations from the
/// default sections into them.
#[derive(Debug, Clone, Default)]
struct CarvePlan {
    table: super::section_table::SectionTable,
    text_ranges: Vec<CarveRange>,
    /// `.text` prefix length that stays in place.
    text_keep_len: usize,
    shndx: Vec<u32>,
    sym_idx: Vec<u64>,
}

/// One function or datum to keep once across all input objects.
fn member_group(
    sym: &crate::badc_codegen::symbol::Symbol,
) -> Option<crate::badc_codegen::asm::AsmSectionGroup> {
    sym.link_once
        .then(|| crate::badc_codegen::asm::AsmSectionGroup {
            name: sym.link_name().to_string(),
            comdat: true,
            selection: None,
        })
}

impl CarvePlan {
    /// New (entry, offset) for a pre-carve `.text` offset, when moved.
    fn map_text(&self, off: u64) -> Option<(usize, u64)> {
        let i = self.text_ranges.partition_point(|r| r.old_lo <= off);
        if i == 0 {
            return None;
        }
        let r = &self.text_ranges[i - 1];
        if off < r.old_hi {
            Some((r.entry, r.new_base + (off - r.old_lo)))
        } else {
            None
        }
    }
}

/// Placement of a unified data offset in the relocatable output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DataHome {
    /// `.data`, section-relative.
    Data(u64),
    /// `.bss`, section-relative.
    Bss(u64),
    /// Named section (table entry index), section-relative.
    Named(usize, u64),
}

impl DataHome {
    /// `delta` is a two's-complement byte displacement: a negative addend
    /// arrives as a wrapped `u64` and the section-relative offset goes
    /// negative through the same wrap (`home_sym` reads it back as `i64`).
    fn add(self, delta: u64) -> DataHome {
        match self {
            DataHome::Data(b) => DataHome::Data(b.wrapping_add(delta)),
            DataHome::Bss(b) => DataHome::Bss(b.wrapping_add(delta)),
            DataHome::Named(e, b) => DataHome::Named(e, b.wrapping_add(delta)),
        }
    }
}

/// One span of the unified `.data`-then-`.bss` offset space and the output
/// position of its first byte.
#[derive(Debug, Clone, Copy)]
struct DataSpan {
    old_lo: u64,
    old_hi: u64,
    home: DataHome,
    pad: bool,
}

/// Data layout of the relocatable object.
#[derive(Default)]
struct DataPlan {
    spans: Vec<DataSpan>,
    data_file_len: u64,
    data_len: u64,
    bss_len: u64,
    data_align: u64,
    bss_align: u64,
}

/// Home of a unified data offset before any named-section carve.
fn unified_home(off: u64, data_file_len: u64) -> DataHome {
    if off < data_file_len {
        DataHome::Data(off)
    } else {
        DataHome::Bss(off - data_file_len)
    }
}

impl DataPlan {
    fn identity(data_file_len: u64, bss_size: u64, data_align: u64) -> Self {
        DataPlan {
            spans: Vec::new(),
            data_file_len,
            data_len: data_file_len,
            bss_len: bss_size,
            data_align: crate::badc_codegen::layout::data_image_align(data_align as usize) as u64,
            bss_align: crate::badc_codegen::layout::bss_image_align(data_align as usize) as u64,
        }
    }

    fn map(&self, off: u64) -> DataHome {
        if self.spans.is_empty() {
            return unified_home(off, self.data_file_len);
        }
        let i = self.spans.partition_point(|s| s.old_lo <= off);
        if i == 0 {
            return DataHome::Data(0);
        }
        let s = &self.spans[i - 1];
        let delta = if s.pad {
            0
        } else {
            (off - s.old_lo).min(s.old_hi - s.old_lo)
        };
        s.home.add(delta)
    }

    /// Map a data reference through its object anchor: the anchor picks the
    /// span, the signed displacement `target - anchor` rides as the addend.
    fn map_ref(&self, target: u64, anchor: u64) -> DataHome {
        self.map(anchor).add(target.wrapping_sub(anchor))
    }
}

/// Partition the serialized `.rela.text` payload: a text-section addend
/// moved by the carve is retargeted (data-section addends were built
/// through the plan already), and a row whose `r_offset` sits in a carved
/// text range is drained into the owning named section's relocation list
/// with a rebased offset.
fn carve_partition_relas(bytes: &mut Vec<u8>, carve: &mut CarvePlan, text_sym: u64) {
    if carve.table.is_empty() || bytes.is_empty() {
        return;
    }
    let mut kept: Vec<u8> = Vec::with_capacity(bytes.len());
    for row in bytes.as_chunks::<ELF64_RELA_SIZE>().0.iter() {
        let r_offset = u64::from_le_bytes(row[0..8].try_into().unwrap());
        let mut r_info = u64::from_le_bytes(row[8..16].try_into().unwrap());
        let mut r_addend = i64::from_le_bytes(row[16..24].try_into().unwrap());
        let sym = r_info >> 32;
        let rtype = r_info & 0xffff_ffff;
        // `R_X86_64_PC32` rows store the target offset skewed by the
        // pc-relative correction; every other section-relative row stores
        // it directly. (The aarch64 types all sit above 0x100, so the
        // numeric check cannot misfire.)
        let skew: i64 = if rtype == R_X86_64_PC32 as u64 { -4 } else { 0 };
        let real = (r_addend - skew) as u64;
        if sym == text_sym
            && let Some((e, new_off)) = carve.map_text(real)
        {
            r_info = (carve.sym_idx[e] << 32) | rtype;
            r_addend = new_off as i64 + skew;
        }
        if let Some((e, new_off)) = carve.map_text(r_offset) {
            carve.table.entries[e]
                .relas
                .push(super::section_table::SectionRela {
                    offset: new_off,
                    sym: r_info >> 32,
                    rtype: (r_info & 0xffff_ffff) as u32,
                    addend: r_addend,
                });
            continue;
        }
        kept.extend_from_slice(&r_offset.to_le_bytes());
        kept.extend_from_slice(&r_info.to_le_bytes());
        kept.extend_from_slice(&r_addend.to_le_bytes());
    }
    *bytes = kept;
}

/// The ELF section a named placement takes.
struct NamedShape {
    name: String,
    flags: u64,
    nobits: bool,
    entsize: u64,
}

impl NamedShape {
    fn plain(name: &str, flags: u64) -> Self {
        let nobits = is_bss_family(name);
        Self {
            name: name.into(),
            flags,
            nobits,
            entsize: 0,
        }
    }
}

/// A section-attributed data object: unified offset, its own byte size
/// (`copy`), its unified storage extent including the 8-byte-slot rounding
/// (`extent`), placement alignment, and section-table entry.
#[derive(Debug, Clone, Copy)]
struct NamedDataObj {
    val: u64,
    copy: u64,
    extent: u64,
    align: u64,
    entry: usize,
}

/// Carve the anonymous immutable spans -- string literals, `__func__`
/// arrays, Mcpy templates -- out of the writable `.data` image into
/// `.rodata`.
fn carve_anonymous_const_data(
    program: &crate::badc_codegen::program::Program,
    build: &crate::badc_codegen::Build,
    reloc_slots: &alloc::collections::BTreeSet<u64>,
    carve: &mut CarvePlan,
    named_objs: &mut Vec<NamedDataObj>,
) -> Result<(), C5Error> {
    let data_file_len = build.data.len() as u64;
    let spans: Vec<(u64, u64)> = program
        .const_data_ranges
        .iter()
        .filter(|&&(lo, hi)| lo >= 0 && hi > lo)
        .map(|&(lo, hi)| (lo as u64, hi as u64))
        .filter(|&(_, hi)| hi <= data_file_len)
        .collect();
    if spans.is_empty() {
        return Ok(());
    }
    let merge = |mut v: Vec<(u64, u64)>| -> Vec<(u64, u64)> {
        v.sort_unstable();
        let mut out: Vec<(u64, u64)> = Vec::with_capacity(v.len());
        for (lo, hi) in v {
            match out.last_mut() {
                Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                _ => out.push((lo, hi)),
            }
        }
        out
    };
    let taken = merge(
        named_objs
            .iter()
            .map(|o| (o.val, o.val + o.extent))
            .collect(),
    );
    // Disqualify per recorded span, before merging: merging first would let
    // one span's relocation or named overlap withdraw its neighbors, which
    // are separate objects.
    let carvable: Vec<(u64, u64)> = spans
        .into_iter()
        .filter(|&(lo, hi)| {
            // `taken` is disjoint and sorted, so the only candidate is the
            // last span starting before `hi`.
            let overlaps_named = taken[..taken.partition_point(|&(start, _)| start < hi)]
                .last()
                .is_some_and(|&(_, end)| end > lo);
            // A relocated slot inside the span would need the span's
            // section to take the relocation; literals carry none, so an
            // overlap means the span is not the immutable image it claims.
            !overlaps_named && reloc_slots.range(lo..hi).next().is_none()
        })
        .collect();
    let mut marks = program.data_align_marks.clone();
    marks.sort_unstable();
    for (lo, hi) in merge(carvable) {
        // Placed congruent modulo the widest access, as the emitter folds a
        // read of these bytes by their offset in the unit's data, or modulo
        // the widest alignment of an object the span holds.
        let inside = |end: u64| marks.partition_point(|&(off, _)| off < end as i64);
        let align = marks[inside(lo)..inside(hi)]
            .iter()
            .fold(DATA_ALIGN_MIN as u64, |a, &(_, m)| a.max(m as u64));
        let e = carve
            .table
            .get_or_insert(RODATA_SECTION, SHT_PROGBITS, SHF_ALLOC, align)
            .map_err(|m| C5Error::internal(&m))?;
        named_objs.push(NamedDataObj {
            val: lo,
            copy: hi - lo,
            extent: hi - lo,
            align,
            entry: e,
        });
    }
    Ok(())
}

/// Build the data placement plan.
fn plan_data_layout(
    program: &Program,
    build: &Build,
    named_objs: &[NamedDataObj],
    sizes: &mut Vec<u64>,
    internal: impl Fn(alloc::string::String) -> C5Error,
) -> Result<DataPlan, C5Error> {
    let data_file_len = build.data.len() as u64;
    let bss_size = build.bss_size.max(0) as u64;
    let base_align = build.data_align.max(1) as u64;
    if named_objs.is_empty() && program.data_pad_ranges.is_empty() {
        return Ok(DataPlan::identity(data_file_len, bss_size, base_align));
    }
    let unified_len = data_file_len + bss_size;

    // Recorded placement alignment per object start: kept content splits at
    // these offsets so every object repacks at its own alignment.
    let split_align: alloc::collections::BTreeMap<u64, u64> =
        crate::badc_codegen::layout::data_start_aligns(program, unified_len as i64)
            .into_iter()
            .map(|(off, a)| (off as u64, a as u64))
            .collect();

    // In-section base per named object, packed in declaration order, each
    // congruent to its unified offset modulo its alignment. Removal ranges
    // leave the default sections: the object bytes, the slot-rounding slack
    // past them, and the recorded alignment padding (`entry == usize::MAX`
    // marks dropped padding).
    let mut named_home: alloc::collections::BTreeMap<u64, (usize, u64)> =
        alloc::collections::BTreeMap::new();
    // The first and the last offset, the section, and whether its object has no bytes.
    let mut removals: Vec<(u64, u64, usize, bool)> = Vec::new();
    for o in named_objs {
        if sizes.len() <= o.entry {
            sizes.resize(o.entry + 1, 0);
        }
        let base = congruent_at(sizes[o.entry], o.val, o.align);
        sizes[o.entry] = base + o.copy;
        named_home.insert(o.val, (o.entry, base));
        if o.copy == 0 {
            removals.push((o.val, o.val + o.extent, o.entry, true));
            continue;
        }
        removals.push((o.val, o.val + o.copy, o.entry, false));
        if o.extent > o.copy {
            removals.push((o.val + o.copy, o.val + o.extent, usize::MAX, false));
        }
    }
    for &(lo, hi) in &program.data_pad_ranges {
        let lo = (lo.max(0) as u64).min(unified_len);
        let hi = (hi.max(0) as u64).min(unified_len);
        if lo < hi {
            removals.push((lo, hi, usize::MAX, false));
        }
    }
    removals.sort_by_key(|&(lo, ..)| lo);
    for w in removals.windows(2) {
        if w[0].1 > w[1].0 {
            return Err(internal(alloc::format!(
                "named-section data ranges and padding overlap at offset {}",
                w[1].0
            )));
        }
    }

    let mut spans: Vec<DataSpan> = Vec::new();
    let mut cursor_data: u64 = 0;
    let mut cursor_bss: u64 = 0;
    let mut data_align: u64 = DATA_ALIGN_MIN as u64;
    let mut bss_align: u64 = crate::badc_codegen::layout::BSS_ALIGN_MIN as u64;
    // One past the previously placed content; padding offsets map here so a
    // one-past-the-end address stays adjacent to its object.
    let mut last_end = DataHome::Data(0);
    let mut pos: u64 = 0;
    let mut ri = 0usize;
    while pos < unified_len {
        if ri < removals.len() && removals[ri].0 == pos {
            let (lo, hi, e, is_empty) = removals[ri];
            ri += 1;
            if e == usize::MAX {
                spans.push(DataSpan {
                    old_lo: lo,
                    old_hi: hi,
                    home: last_end,
                    pad: true,
                });
            } else {
                let &(entry, base) = named_home
                    .get(&lo)
                    .expect("named removal range has a planned base");
                spans.push(DataSpan {
                    old_lo: lo,
                    old_hi: hi,
                    home: DataHome::Named(entry, base),
                    pad: is_empty,
                });
                let size = if is_empty { 0 } else { hi - lo };
                last_end = DataHome::Named(entry, base + size);
            }
            pos = hi;
            continue;
        }
        let next_removal = removals.get(ri).map(|r| r.0).unwrap_or(unified_len);
        let mut hi = next_removal.max(pos + 1);
        if pos < data_file_len && hi > data_file_len {
            hi = data_file_len;
        }
        if let Some((&s, _)) = split_align.range((pos + 1)..hi).next() {
            hi = s;
        }
        let in_file = matches!(unified_home(pos, data_file_len), DataHome::Data(_));
        let cursor = if in_file {
            &mut cursor_data
        } else {
            &mut cursor_bss
        };
        let base = if let Some(&a) = split_align.get(&pos) {
            let a = a.max(1);
            if in_file {
                data_align = data_align.max(a);
            } else {
                bss_align = bss_align.max(a);
            }
            congruent_at(*cursor, pos, a)
        } else {
            // Every boundary the layout placed content on is recorded.
            *cursor
        };
        let home = if in_file {
            DataHome::Data(base)
        } else {
            DataHome::Bss(base)
        };
        spans.push(DataSpan {
            old_lo: pos,
            old_hi: hi,
            home,
            pad: false,
        });
        *cursor = base + (hi - pos);
        last_end = home.add(hi - pos);
        pos = hi;
    }
    #[cfg(feature = "codegen_test")]
    if std::env::var("BADC_DEBUG_DATA_PLAN").is_ok() {
        for s in &spans {
            std::eprintln!(
                "span [{:#x},{:#x}) pad={} home={:?}",
                s.old_lo,
                s.old_hi,
                s.pad,
                s.home
            );
        }
        std::eprintln!("data_len={cursor_data:#x} bss_len={cursor_bss:#x}");
    }
    Ok(DataPlan {
        spans,
        data_file_len,
        data_len: cursor_data,
        bss_len: cursor_bss,
        data_align,
        bss_align,
    })
}

const SHIDX_TEXT: u32 = 1;
const SHIDX_RELA_TEXT: u32 = 2;
const SHIDX_DATA: u32 = 3;
const SHIDX_BSS: u32 = 4;
const SHIDX_SYMTAB: u32 = 5;
const SHIDX_STRTAB: u32 = 6;
const SHIDX_SHSTRTAB: u32 = 7;
const SHIDX_RELA_DATA: u32 = 8;
const SHIDX_NOTE_BADC: u32 = 9;
const SHIDX_DEBUG_INFO: u32 = 10;
const SHIDX_RELA_DEBUG_INFO: u32 = 11;
const SHIDX_DEBUG_ABBREV: u32 = 12;
const SHIDX_DEBUG_LINE: u32 = 13;
const SHIDX_RELA_DEBUG_LINE: u32 = 14;
const SHIDX_DEBUG_STR: u32 = 15;
const SHIDX_TDATA: u32 = 16;
const SHIDX_TBSS: u32 = 17;
const SHIDX_RELA_TDATA: u32 = 18;
const FIXED_SECTION_COUNT: usize = 16;

/// A label defined inside an inline-asm named section.
struct AsmLabelSym<'a> {
    name: &'a str,
    shndx: SymSection,
    sec_sym: u64,
    value: u64,
    global: bool,
    weak: bool,
    /// `@gnu_unique_object`: bound `STB_GNU_UNIQUE`, and non-local as `global`.
    unique: bool,
    st_type: u8,
    st_size: u64,
    merge: bool,
}

/// A named label an inline-asm template defined in the main code stream.
struct AsmTextLabelSym<'a> {
    name: &'a str,
    offset: usize,
    bind: u8,
    st_type: u8,
    st_size: u64,
}

/// Where a range of the switch tables in the read-only blob lands.
struct TablePlacement {
    range: core::ops::Range<u64>,
    entry: usize,
    base: u64,
}

impl TablePlacement {
    /// The entry of a byte of the blob, and its offset there.
    fn of(all: &[Self], at: u64) -> Option<(usize, u64)> {
        let i = all.partition_point(|p| p.range.end <= at);
        let p = all.get(i).filter(|p| p.range.contains(&at))?;
        Some((p.entry, p.base + (at - p.range.start)))
    }
}

/// Where the object's content lands: the named-section carve, the data
/// plan, and the placement of every payload the writer appends to a table
/// entry.
#[derive(Default)]
struct Layout {
    carve: CarvePlan,
    plan: DataPlan,
    sizes: Vec<u64>,
    attr_sizes: Vec<u64>,
    asm_placements: Vec<(usize, u64)>,
    /// Bodies the writer builds: `.note.gnu.property`, `.deplibs`.
    writer_bodies: Vec<(usize, u64, Vec<u8>)>,
    jt_placements: Vec<TablePlacement>,
    /// The entry and base of the 8-byte, then the 4-byte literal run.
    literal_placements: [Option<(usize, u64)>; crate::badc_codegen::LiteralPool::WIDTHS.len()],
    /// A default section the unit leaves empty while a named entry claims
    /// its name is dropped, so the name is carried once.
    text_shadowed: bool,
    data_shadowed: bool,
    bss_shadowed: bool,
    /// The section groups, whose `.group` sections precede the named
    /// entries as the gABI places a group ahead of its members.
    groups: Vec<SectionGroup>,
}

/// A section group (System V gABI, "Section Groups").
struct SectionGroup {
    name: String,
    comdat: bool,
    /// The carve entries the group holds.
    members: Vec<usize>,
    /// The signature symbol's `.symtab` index.
    sym: u32,
}

/// Positions in the `.strtab` name list, one per symbol class.
#[derive(Default)]
struct NameStarts {
    funcs: usize,
    imports: usize,
    user_extern: usize,
    data_locals: usize,
    data_globals: usize,
    user_extern_data: usize,
    asm_extern: usize,
    asm_global_undef: usize,
    tls_globals: usize,
    tls_locals: usize,
    extern_tls: usize,
    aliases: usize,
    asm_labels: usize,
    asm_text_labels: usize,
    asm_decl_set: usize,
    asm_decl_undef: usize,
    asm_commons: usize,
    map: usize,
}

/// The unit's names, classified by how each reaches the symbol table.
#[derive(Default)]
struct Names<'a> {
    file_names: Vec<&'a str>,
    weak_names: BTreeSet<&'a str>,
    visibility: BTreeMap<&'a str, SymVisibility>,
    /// Names `.variant_pcs` marks.
    variant_pcs: BTreeSet<&'a str>,
    local_func_idxs: Vec<usize>,
    global_func_idxs: Vec<usize>,
    func_strs: Vec<String>,
    prologue_end_entries: Vec<(usize, usize)>,
    defined_fn_names: BTreeSet<&'a str>,
    asm_label_names: BTreeSet<&'a str>,
    asm_set_defs: Vec<(&'a str, AsmSymValue)>,
    asm_defined_labels: BTreeSet<&'a str>,
    defined_obj_by_name: BTreeMap<&'a str, (i64, u64, bool)>,
    undef_alias_end: BTreeMap<&'a str, (&'a str, i64)>,
    user_extern_names: Vec<&'a str>,
    extern_fn_by_pc: BTreeMap<usize, &'a str>,
    /// The functions a reference names by symbol: weak ones, and the
    /// interposable ones under `Program::interposable_refs`.
    named_fn_by_pc: BTreeMap<usize, &'a str>,
    defined_data_globals: Vec<(&'a str, i64, u64)>,
    defined_data_locals: Vec<(&'a str, i64, u64)>,
    defined_tls_globals: Vec<(&'a str, i64, u64)>,
    defined_tls_locals: Vec<(&'a str, i64, u64)>,
    user_extern_data_names: Vec<&'a str>,
    asm_extern_names: Vec<&'a str>,
    asm_global_undef: Vec<&'a str>,
    extern_tls_names: Vec<&'a str>,
    asm_labels: Vec<AsmLabelSym<'a>>,
    asm_text_label_syms: Vec<AsmTextLabelSym<'a>>,
    asm_decl_set: Vec<(&'a str, AsmSymValue)>,
    asm_decl_undef: Vec<&'a AsmSymDecl>,
    /// `.comm` symbols no other definition of the unit takes the place of.
    asm_commons: Vec<&'a AsmSymDecl>,
    /// Names a GOT-addressed reference reaches; the slot is per symbol, so
    /// such a label keeps its own entry.
    got_ref_names: BTreeSet<&'a str>,
    strtab: Vec<u8>,
    name_offs: Vec<u32>,
    at: NameStarts,
}

/// A symbol as the writer builds it: its section stays a 32-bit index
/// until `.symtab` encodes it.
#[derive(Debug, Clone, Copy, Default)]
struct Sym {
    st_name: u32,
    st_info: u8,
    st_other: u8,
    st_shndx: SymSection,
    st_value: u64,
    st_size: u64,
}

/// The symbol table under construction, with the indices the relocation
/// channels resolve against.
#[derive(Default)]
struct Symtab<'a> {
    symbols: Vec<Sym>,
    text_sym_idx: u64,
    data_sym_idx: u64,
    bss_sym_idx: u64,
    debug_line_sym_idx: u64,
    debug_abbrev_sym_idx: u64,
    debug_str_sym_idx: u64,
    fixed_section_syms: Range<u64>,
    tdata_sec_sym: u64,
    tbss_sec_sym: u64,
    first_global: u32,
    func_symidx_by_name: BTreeMap<String, u32>,
    asm_label_symidx: BTreeMap<&'a str, u32>,
    /// These four hold code offsets ahead of the named-section carve, which
    /// `NT_BADC_TEXT_CARVE` maps. Each function's entry and post-prologue.
    prologue_end_pairs: Vec<(u64, u64)>,
    /// `(entry, frame path, early return)` of each function that returns
    /// ahead of its frame.
    early_returns: Vec<(u64, u64, u64)>,
    /// `(function, begin, end, target, handler)` of each `__try` scope-table
    /// row, [`SEH_NONE`] for an absent one.
    seh_rows: Vec<[u64; 5]>,
    /// Each function's entry and prologue unwind steps.
    unwind: Vec<(u64, crate::badc_codegen::UnwindSteps)>,
    alias_syms: Vec<Option<(u8, Sym)>>,
    defined_data_local_symidx: BTreeMap<&'a str, u64>,
    defined_tls_symidx: BTreeMap<&'a str, u64>,
    import_sym_indices: Vec<usize>,
    user_extern_sym_idx: Vec<usize>,
    asm_label_secref: BTreeMap<&'a str, (u64, i64)>,
    defined_data_symidx: BTreeMap<&'a str, u64>,
    user_extern_data_sym_idx: Vec<usize>,
    asm_extern_sym_idx: Vec<usize>,
    extern_tls_sym_idx: Vec<usize>,
    extern_symidx_by_name: BTreeMap<&'a str, usize>,
}

impl Symtab<'_> {
    fn push(&mut self, sym: Sym) -> u64 {
        let idx = self.symbols.len() as u64;
        self.symbols.push(sym);
        idx
    }
}

/// The relocation tables, ELF64-shaped until the class narrows them.
#[derive(Default)]
struct RelocTables {
    text: Vec<u8>,
    data: Vec<u8>,
    tdata: Vec<u8>,
    tail_sections: Vec<TailSection>,
    dwarf: dwarf_reloc::DwarfRelocatable,
    debug_info: Vec<u8>,
    debug_line: Vec<u8>,
}

/// A section index fits the 32-bit `SHT_SYMTAB_SHNDX` word.
fn check_section_count(n: usize) -> Result<(), C5Error> {
    if u32::try_from(n).is_ok() {
        return Ok(());
    }
    Err(C5Error::hard(
        Code::LIMIT,
        format!("the unit needs {n} sections; an ELF section index is 32 bits wide"),
    ))
}

/// Renumbering of the nominal section indices over the sections that
/// survive: a fixed section that is dropped shifts every index past it, and
/// the named and tail groups after the fixed set shift by the total.
#[derive(Clone, Copy, Default)]
struct ShndxMap {
    fixed_dropped: [(u32, bool); 13],
    base_sections: u32,
    dropped_sections: u32,
}

impl ShndxMap {
    fn dropped_below(&self, n: u32) -> u32 {
        self.fixed_dropped
            .iter()
            .filter(|&&(idx, dropped)| dropped && idx < n)
            .count() as u32
    }

    fn map(&self, n: u32) -> u32 {
        if n == 0 {
            n
        } else if n >= self.base_sections {
            n - self.dropped_sections
        } else {
            n - self.dropped_below(n)
        }
    }

    fn is_dropped(&self, nominal: u32) -> bool {
        self.fixed_dropped
            .iter()
            .any(|&(idx, dropped)| dropped && idx == nominal)
    }
}

/// The output being assembled: section headers, name table, and the file
/// bytes.
#[derive(Default)]
struct Output {
    note: Vec<u8>,
    shndx: ShndxMap,
    comment: Option<Vec<u8>>,
    count: usize,
    shstrtab: Vec<u8>,
    shstrtab_offs: Vec<u32>,
    group_names_start: usize,
    named_names_start: usize,
    named_rela_names_start: usize,
    named_rela_pos: Vec<usize>,
    tail_name_idx: Vec<(usize, usize)>,
    comment_name_idx: usize,
    /// The `SHT_SYMTAB_SHNDX` body once a section index reaches
    /// `SHN_LORESERVE`; placed last, so no other index moves.
    symtab_shndx: Option<Vec<u8>>,
    bytes: Vec<u8>,
    sh: Vec<Elf64Shdr>,
}

/// One relocatable object's writer. [`write_relocatable`] runs the phases
/// in order; each method reads what the earlier ones settled.
struct RelocWriter<'a> {
    program: &'a Program,
    build: &'a Build,
    /// The unit's assembler sections and its functions' `.eh_frame`.
    asm_sections: &'a [&'a crate::badc_codegen::asm::AsmSection],
    machine: Machine,
    target: super::Target,
    class: ElfClass,
    abi: RelocAbi,
    kernel_abs: bool,
    has_tls: bool,
    elf_tls_interop: bool,
    base_sections: usize,
    layout: Layout,
    names: Names<'a>,
    syms: Symtab<'a>,
    relocs: RelocTables,
    out: Output,
    /// `build.asm_sym_decls` by name, formed at the first lookup.
    decl_index: core::cell::OnceCell<crate::hash::HashMap<&'a str, &'a AsmSymDecl>>,
    #[cfg(feature = "listing")]
    listing: Option<&'a mut Listing>,
}

#[cfg(feature = "listing")]
use crate::badc_codegen::listing::{Listing, Reloc};
/// Without the `listing` feature no listing reaches the writer.
#[cfg(not(feature = "listing"))]
pub(super) enum Listing {}

/// The `.eh_frame` of the unit's functions under [`Build::unwind_tables`]
/// on Linux: an FDE for each, from the frame its emitter recorded.
fn own_eh_frame(
    program: &Program,
    build: &Build,
    target: super::Target,
) -> Result<Vec<crate::badc_codegen::asm::AsmSection>, C5Error> {
    use crate::badc_codegen::ssa::cfi::{self, CfiArch, CfiTarget};
    let arch = match target {
        _ if !build.unwind_tables => return Ok(Vec::new()),
        super::Target::ElfX64(_) if build.elf_class == ElfClass::Elf64 => CfiArch::X86_64,
        super::Target::ElfAarch64(_) => CfiArch::Aarch64,
        _ => return Ok(Vec::new()),
    };
    let funcs: Vec<_> = match arch {
        CfiArch::Aarch64 => (build.a64_unwind.iter())
            .map(|u| (u.begin, u.end, super::dwarf::a64_frame_ops(build, u)))
            .collect(),
        _ => (build.fn_unwind.iter())
            .map(|u| (u.begin, u.end, super::dwarf::x64_frame_ops(build, u)))
            .collect(),
    };
    let funcs: Vec<_> = funcs.into_iter().filter(|(b, e, _)| e > b).collect();
    if funcs.is_empty() {
        return Ok(Vec::new());
    }
    let t = CfiTarget {
        arch,
        addr_bytes: 8,
    };
    // Keep each link-once function's FDE in its own group. Otherwise
    // a partial link leaves the table referring to discarded sections.
    let members: BTreeMap<_, _> = program
        .symbols
        .iter()
        .filter(|s| s.link_once && s.is_fun_entity())
        .filter_map(|s| Some((*build.pc_to_native.get(s.val as usize)? as u32, s)))
        .collect();
    let mut sections = Vec::new();
    let mut ordinary = Vec::new();
    let emit = |rows: &[_]| {
        cfi::eh_frame_section(rows, t)
            .map_err(|e| RelocWriter::internal(alloc::format!("elf_reloc: `.eh_frame`: {e}")))
    };
    if members.is_empty() {
        return Ok(alloc::vec![emit(&funcs)?]);
    }
    for f in funcs {
        if let Some(sym) = members.get(&f.0) {
            let mut section = emit(&[f])?;
            section.group = member_group(sym);
            sections.push(section);
        } else {
            ordinary.push(f);
        }
    }
    if !ordinary.is_empty() {
        sections.push(emit(&ordinary)?);
    }
    Ok(sections)
}

/// Emit a relocatable ELF object holding the contents of `build`,
/// consumable by `ld` / `lld` and by badc's own linker.
pub(super) fn write_relocatable(
    program: &Program,
    build: &Build,
    machine: Machine,
    target: super::Target,
) -> Result<Vec<u8>, C5Error> {
    write_relocatable_listed(program, build, machine, target, None)
}

/// [`write_relocatable`], handing `listing` the text the object holds and
/// re-describing the instructions the writer rewrites.
pub(super) fn write_relocatable_listed(
    program: &Program,
    build: &Build,
    machine: Machine,
    target: super::Target,
    listing: Option<&mut Listing>,
) -> Result<Vec<u8>, C5Error> {
    let own = own_eh_frame(program, build, target)?;
    let asm_sections: Vec<_> = build.asm_sections.iter().chain(&own).collect();
    let mut w = RelocWriter::new(program, build, &asm_sections, machine, target);
    #[cfg(feature = "listing")]
    {
        w.listing = listing;
    }
    #[cfg(not(feature = "listing"))]
    let _ = listing;
    w.plan_text_carve()?;
    let named_objs = w.plan_named_data()?;
    w.plan_data(&named_objs)?;
    w.place_asm_sections()?;
    w.place_writer_payloads()?;
    w.emit_section_symbols();
    w.classify_functions();
    w.collect_defined_names();
    w.collect_undefined_names();
    w.collect_asm_symbols();
    w.build_strtab();
    w.emit_local_function_symbols()?;
    w.emit_local_asm_symbols()?;
    w.resolve_alias_symbols()?;
    w.emit_alias_symbols(true);
    w.emit_local_data_symbols();
    w.emit_mapping_symbols();
    w.syms.first_global = w.syms.symbols.len() as u32;
    w.emit_global_asm_symbols()?;
    w.emit_global_function_symbols()?;
    w.emit_alias_symbols(false);
    w.emit_import_symbols();
    w.build_asm_label_refs();
    w.emit_data_symbols();
    w.emit_undefined_symbols();
    w.emit_call_relocs()?;
    w.emit_data_ref_relocs()?;
    w.emit_extern_ref_relocs()?;
    w.emit_asm_operand_relocs()?;
    w.emit_asm_section_relocs()?;
    w.emit_data_relocs()?;
    w.emit_tdata_relocs()?;
    w.build_tail_sections()?;
    w.emit_debug_relocs()?;
    w.drop_unreferenced_section_symbols()?;
    w.bind_group_signatures();
    w.plan_sections()?;
    w.build_shstrtab();
    w.emit_text_section()?;
    w.emit_data_sections()?;
    w.emit_table_sections();
    w.emit_note_and_debug_sections();
    w.emit_tls_sections();
    w.emit_named_sections()?;
    w.emit_tail_sections();
    w.emit_comment_section();
    w.emit_symtab_shndx_section();
    w.finish()
}

impl<'a> RelocWriter<'a> {
    fn new(
        program: &'a Program,
        build: &'a Build,
        asm_sections: &'a [&'a crate::badc_codegen::asm::AsmSection],
        machine: Machine,
        target: super::Target,
    ) -> Self {
        let class = build.elf_class;
        let has_tls = program.tls_len() > 0;
        let has_tls_relocs = !build.tls_data_relocs.is_empty()
            || !build.tls_extern_data_relocs.is_empty()
            || !build.tls_code_relocs.is_empty()
            || !build.tls_data_import_binds.is_empty();
        RelocWriter {
            program,
            build,
            asm_sections,
            machine,
            target,
            class,
            abi: RelocAbi::of(machine, class),
            kernel_abs: machine == Machine::X86_64 && build.code_model == CodeModel::Kernel,
            has_tls,
            elf_tls_interop: matches!(
                target,
                super::Target::ElfX64(_) | super::Target::ElfAarch64(_)
            ),
            base_sections: FIXED_SECTION_COUNT
                + if has_tls { 2 } else { 0 }
                + usize::from(has_tls_relocs),
            layout: Layout::default(),
            names: Names::default(),
            syms: Symtab::default(),
            relocs: RelocTables::default(),
            out: Output::default(),
            decl_index: core::cell::OnceCell::new(),
            #[cfg(feature = "listing")]
            listing: None,
        }
    }

    fn internal(msg: String) -> C5Error {
        C5Error::internal(&msg)
    }

    /// Hand the listing the text the object holds: the rewritten address
    /// loads read as the loads they became, and the carved ranges name
    /// their sections.
    #[cfg(feature = "listing")]
    fn list_text(&mut self, text: &[u8], got_sites: &[usize], abs_sites: &[usize]) {
        use crate::badc_codegen::aarch64::Reg;
        use crate::badc_codegen::x86_64::text::gpr;
        // An internal-linkage thread-local the object writes no symbol for
        // (a Windows target's) still reads by its name.
        let tls_locals: Vec<(u32, (u64, u64, String))> = (self.names.defined_tls_locals.iter())
            .filter(|_| !self.elf_tls_interop)
            .map(|&(name, off, size)| {
                let (shndx, value) = self.tls_home(off);
                (
                    self.out.shndx.map(shndx),
                    (value as u64, size, String::from(name)),
                )
            })
            .collect();
        let Some(listing) = self.listing.as_deref_mut() else {
            return;
        };
        if self.machine == Machine::X86_64 {
            // REX, opcode, then ModRM: the register is ModRM.reg of the
            // `mov` from the GOT slot and ModRM.rm of the `mov` of the
            // immediate.
            for &at in got_sites {
                if let Some(&[rex, _, modrm]) = text.get(at..at + 3) {
                    let reg = gpr((((rex >> 2) & 1) << 3) | ((modrm >> 3) & 7), 8);
                    listing.retext(at, format!("movq (%rip), {reg}"), Some(5));
                }
            }
            for &at in abs_sites {
                if let Some(&[rex, _, modrm]) = text.get(at..at + 3) {
                    let reg = gpr(((rex & 1) << 3) | (modrm & 7), 8);
                    listing.retext(at, format!("movq $, {reg}"), Some(6));
                }
            }
        } else {
            // The in-page `add` of each GOT reference became a load of the
            // slot (`rewrite_extern_addr_loads_to_got`).
            for &at in got_sites {
                if let Some(&[a, b, c, d]) = text.get(at + 4..at + 8) {
                    let word = u32::from_le_bytes([a, b, c, d]);
                    let (rt, rn) = (word as u8 & 31, (word >> 5) as u8 & 31);
                    let ldr = super::aarch64::enc_ldr_imm(Reg(rt), Reg(rn), 0);
                    listing.replace(at + 4, ldr.text());
                }
            }
        }
        let carve = &self.layout.carve;
        let sections = (carve.text_ranges.iter())
            .map(|r| {
                let name = carve.table.entries[r.entry].name.clone();
                (
                    r.old_lo as usize,
                    r.old_hi as usize,
                    name,
                    r.new_base as usize,
                )
            })
            .collect();
        // Each relocated field of the text, at its offset ahead of the carve.
        // The symbols carry their final section numbers by now.
        let (syms, strtab) = (&self.syms.symbols, &self.names.strtab);
        let (shstrtab, shstrtab_offs) = (&self.out.shstrtab, &self.out.shstrtab_offs);
        let c_str = |table: &[u8], at: usize| {
            let tail = table.get(at..).unwrap_or_default();
            let len = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
            String::from_utf8_lossy(&tail[..len]).into_owned()
        };
        // A section symbol is named by its section, the name of section `n`
        // at `shstrtab_offs[n - 1]`.
        let name_of = |idx: u64| -> String {
            let Some(s) = syms.get(idx as usize) else {
                return String::new();
            };
            if s.st_name != 0 {
                return c_str(strtab, s.st_name as usize);
            }
            let n = match s.st_shndx {
                SymSection::Sec(n) => n as usize,
                _ => 0,
            };
            match n.checked_sub(1).and_then(|k| shstrtab_offs.get(k)) {
                Some(&off) => c_str(shstrtab, off as usize),
                None => format!("<section {n}>"),
            }
        };
        let a64 = self.machine == Machine::Aarch64;
        let pcrel = |rtype: u32| {
            !a64 && matches!(
                rtype,
                R_X86_64_PC32
                    | R_X86_64_PLT32
                    | R_X86_64_GOTPCREL
                    | R_X86_64_GOTPCRELX
                    | R_X86_64_REX_GOTPCRELX
                    | R_X86_64_GOTTPOFF
                    | R_X86_64_GOTPC32_TLSDESC
                    | R_X86_64_TLSGD
                    | R_X86_64_TLSLD
            )
        };
        let reloc = |symbol: String, addend: i64, rtype: u32| Reloc {
            symbol,
            addend,
            pcrel: pcrel(rtype),
            spec: if a64 { a64_reloc_spec(rtype) } else { "" },
            suffix: if a64 { "" } else { x86_reloc_suffix(rtype) },
        };
        let mut relocs = Vec::new();
        for rec in self.relocs.text.as_chunks::<ELF64_RELA_SIZE>().0 {
            let word = |at: usize| u64::from_le_bytes(rec[at..at + 8].try_into().unwrap());
            let (off, info) = (word(0), word(8));
            let r = reloc(name_of(info >> 32), word(16) as i64, info as u32);
            relocs.push((off as usize, r));
        }
        for r in &carve.text_ranges {
            let len = r.old_hi - r.old_lo;
            for x in &carve.table.entries[r.entry].relas {
                if (r.new_base..r.new_base + len).contains(&x.offset) {
                    let off = (x.offset - r.new_base + r.old_lo) as usize;
                    relocs.push((off, reloc(name_of(x.sym), x.addend, x.rtype)));
                }
            }
        }
        // The objects and functions each section holds, which name a field
        // relocated against the section's own symbol.
        let section_of = |n: u32| {
            let off = (n as usize)
                .checked_sub(1)
                .and_then(|k| shstrtab_offs.get(k))?;
            Some(c_str(shstrtab, *off as usize))
        };
        let mut objects: BTreeMap<String, Vec<(u64, u64, String)>> = BTreeMap::new();
        for s in syms {
            let kind = s.st_info & 0xf;
            let SymSection::Sec(n) = s.st_shndx else {
                continue;
            };
            if !matches!(kind, STT_OBJECT | STT_FUNC | STT_TLS) || s.st_name == 0 {
                continue;
            }
            if let Some(section) = section_of(n) {
                let entry = (s.st_value, s.st_size, c_str(strtab, s.st_name as usize));
                objects.entry(section).or_default().push(entry);
            }
        }
        for (shndx, entry) in tls_locals {
            if let Some(section) = section_of(shndx) {
                objects.entry(section).or_default().push(entry);
            }
        }
        for v in objects.values_mut() {
            v.sort();
        }
        listing.set_final(text.to_vec(), a64, sections, relocs, objects);
    }
}

impl Output {
    /// Name offset of a fixed section, addressed by its nominal index.
    fn fixed_name(&self, nominal: u32) -> u32 {
        self.shstrtab_offs[self.shndx.map(nominal) as usize - 1]
    }

    /// Append `bytes` at the header's alignment and record the header with
    /// its file placement.
    fn place(&mut self, mut shdr: Elf64Shdr, bytes: &[u8]) {
        let off = round_up(self.bytes.len() as u64, shdr.sh_addralign);
        self.bytes.resize(off as usize, 0);
        self.bytes.extend_from_slice(bytes);
        shdr.sh_offset = off;
        shdr.sh_size = bytes.len() as u64;
        self.sh.push(shdr);
    }

    /// A `SHT_NOBITS` section contributes no file bytes and needs no
    /// padding; its `sh_offset` is conventional.
    fn place_nobits(&mut self, mut shdr: Elf64Shdr, size: u64) {
        shdr.sh_offset = self.bytes.len() as u64;
        shdr.sh_size = size;
        self.sh.push(shdr);
    }

    /// A relocation table at the class's width; `sh_info` names the section
    /// it patches.
    fn place_rela(&mut self, class: ElfClass, sh_name: u32, table: &[u8], sh_info: u32) {
        let table = encode_reloc_table(class, table);
        let sh_link = self.shndx.map(SHIDX_SYMTAB);
        self.place(
            Elf64Shdr {
                sh_name,
                sh_type: reloc_sht(class),
                sh_flags: SHF_INFO_LINK,
                sh_link,
                sh_info,
                sh_addralign: class.addr_size(),
                sh_entsize: reloc_entsize(class),
                ..Default::default()
            },
            &table,
        );
    }
}

fn st_type_of(t: crate::badc_codegen::asm::AsmSymType) -> u8 {
    use crate::badc_codegen::asm::AsmSymType;
    match t {
        AsmSymType::Func => STT_FUNC,
        AsmSymType::Object | AsmSymType::GnuUniqueObject => STT_OBJECT,
        AsmSymType::NoType => STT_NOTYPE,
    }
}

fn pack_sym_info(bind: u8, ty: u8) -> u8 {
    (bind << 4) | (ty & 0xf)
}

const GNU_PROPERTY_AARCH64_FEATURE_1_AND: u32 = 0xc000_0000;
const GNU_PROPERTY_AARCH64_FEATURE_1_BTI: u32 = 1 << 0;
const GNU_PROPERTY_AARCH64_FEATURE_1_PAC: u32 = 1 << 1;

/// The `.note.gnu.property` body claiming the branch protections the
/// emitted code carries, or `None` when it claims none.
fn build_gnu_property_note(machine: Machine, build: &Build, align: usize) -> Option<Vec<u8>> {
    let h = build.abi.hardening;
    let (ty, bits) = match RelocAbi::of(machine, build.elf_class) {
        RelocAbi::Aarch64 => (
            GNU_PROPERTY_AARCH64_FEATURE_1_AND,
            (u32::from(h.bti) * GNU_PROPERTY_AARCH64_FEATURE_1_BTI)
                | (u32::from(h.pac_ret) * GNU_PROPERTY_AARCH64_FEATURE_1_PAC),
        ),
        _ => return None,
    };
    if bits == 0 {
        return None;
    }
    let mut desc: Vec<u8> = Vec::new();
    desc.extend_from_slice(&ty.to_le_bytes());
    desc.extend_from_slice(&4u32.to_le_bytes());
    desc.extend_from_slice(&bits.to_le_bytes());
    while !desc.len().is_multiple_of(align) {
        desc.push(0);
    }
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(&4u32.to_le_bytes());
    body.extend_from_slice(&(desc.len() as u32).to_le_bytes());
    body.extend_from_slice(&NT_GNU_PROPERTY_TYPE_0.to_le_bytes());
    body.extend_from_slice(b"GNU\0");
    body.extend_from_slice(&desc);
    Some(body)
}

/// One `.note.badc` record: the header naming `badc`, then `desc`, each
/// padded to 4 bytes.
fn push_note_record(out: &mut Vec<u8>, ntype: u32, desc: &[u8]) {
    let name = b"badc\0";
    out.extend_from_slice(&(name.len() as u32).to_le_bytes());
    out.extend_from_slice(&(desc.len() as u32).to_le_bytes());
    out.extend_from_slice(&ntype.to_le_bytes());
    out.extend_from_slice(name);
    crate::badc_codegen::layout::pad_to_align(out, 4);
    out.extend_from_slice(desc);
    crate::badc_codegen::layout::pad_to_align(out, 4);
}

#[allow(clippy::too_many_arguments)]
fn build_badc_note(
    imports: &super::ResolvedImports,
    exports: &[&str],
    tls_index_fixups: &[super::TlsIndexFixup],
    macho_tlv_descriptors: &[super::MachoTlvDescriptor],
    macho_tlv_fixups: &[super::MachoTlvFixup],
    tls_symbols: &[(&str, i64, u64)],
    elf_tpoff_fixups: &[super::ElfTpoffFixup],
    prologue_ends: &[(u64, u64)],
    early_returns: &[(u64, u64, u64)],
    seh_rows: &[[u64; 5]],
    unwind: &[(u64, crate::badc_codegen::UnwindSteps)],
    text_carve: &[(u64, u64, u64, &str)],
    symbol_unwind: &[(String, crate::badc_codegen::UnwindSteps)],
    extern_data_names: &[&str],
    linker_directives: &[String],
    macho: bool,
) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();

    // Record 1: dylib paths. Skipped when there are none, like every other
    // record, so a unit using no note channel builds an empty body and the
    // writer drops the section.
    if !imports.dylibs.is_empty() {
        let mut dylibs_desc: Vec<u8> = Vec::new();
        for d in &imports.dylibs {
            dylibs_desc.extend_from_slice(d.path.as_bytes());
            dylibs_desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_DYLIBS, &dylibs_desc);
    }

    // Record 2: per-import dylib map. Skip when there are no imports -- the
    // parser tolerates a missing record so the older shape (dylibs note
    // only) still round-trips.
    if !imports.imports.is_empty() || !imports.data_bindings.is_empty() {
        let mut bm_desc: Vec<u8> = Vec::new();
        for imp in &imports.imports {
            let idx = imp.dylib_index as u32;
            bm_desc.extend_from_slice(&idx.to_le_bytes());
            bm_desc.extend_from_slice(imp.real_symbol.as_bytes());
            bm_desc.push(0);
        }
        for (local, _host, dylib_index) in &imports.data_bindings {
            let idx = *dylib_index as u32;
            bm_desc.extend_from_slice(&idx.to_le_bytes());
            bm_desc.extend_from_slice(local.as_bytes());
            bm_desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_BINDING_MAP, &bm_desc);
    }
    let functions = imports.imports.iter();
    let functions = functions.filter(|i| i.kind == crate::badc_codegen::ImportKind::Function);
    let renamed = functions.filter(|i| {
        let export = i.real_symbol.as_str();
        let c_name = if macho {
            export.strip_prefix('_').unwrap_or(export)
        } else {
            export
        };
        c_name != i.local_name
    });
    let locals: Vec<u8> = renamed
        .flat_map(|i| {
            [
                i.real_symbol.as_bytes(),
                &[0],
                i.local_name.as_bytes(),
                &[0],
            ]
            .concat()
        })
        .collect();
    if !locals.is_empty() {
        push_note_record(&mut out, NT_BADC_BINDING_LOCAL, &locals);
    }

    if !exports.is_empty() {
        let mut ex_desc: Vec<u8> = Vec::new();
        for e in exports {
            ex_desc.extend_from_slice(e.as_bytes());
            ex_desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_EXPORTS, &ex_desc);
    }

    if !tls_index_fixups.is_empty() {
        let mut tls_desc: Vec<u8> = Vec::new();
        for f in tls_index_fixups {
            tls_desc.extend_from_slice(&(f.instr_offset as u64).to_le_bytes());
        }
        push_note_record(&mut out, NT_BADC_TLS_INDEX, &tls_desc);
    }

    if !macho_tlv_descriptors.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for d in macho_tlv_descriptors {
            desc.extend_from_slice(&d.offset_in_block.to_le_bytes());
        }
        push_note_record(&mut out, NT_BADC_MACHO_TLV_DESC, &desc);
    }

    if !macho_tlv_fixups.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for word in macho_tlv_fixups.iter().flat_map(|f| f.note_words()) {
            desc.extend_from_slice(&word.to_le_bytes());
        }
        push_note_record(&mut out, NT_BADC_MACHO_TLV_FIXUP, &desc);
    }

    if !tls_symbols.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for (sym_name, off, size) in tls_symbols {
            desc.extend_from_slice(&(*off as u64).to_le_bytes());
            desc.extend_from_slice(&size.to_le_bytes());
            desc.extend_from_slice(sym_name.as_bytes());
            desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_TLS_SYM, &desc);
    }

    let tlv_desc_syms: Vec<(usize, &str)> = macho_tlv_descriptors
        .iter()
        .enumerate()
        .filter_map(|(i, d)| d.symbol.as_deref().map(|s| (i, s)))
        .collect();
    if !tlv_desc_syms.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for (idx, sym_name) in &tlv_desc_syms {
            desc.extend_from_slice(&(*idx as u64).to_le_bytes());
            desc.extend_from_slice(sym_name.as_bytes());
            desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_MACHO_TLV_DESC_SYM, &desc);
    }

    // An initial-exec or descriptor site is stated by its relocations alone.
    let mut desc: Vec<u8> = Vec::new();
    for f in elf_tpoff_fixups {
        let (kind, payload) = match &f.target {
            super::ElfTpoffTarget::Local(off) => (0u8, off.to_le_bytes().to_vec()),
            super::ElfTpoffTarget::Extern(sym_name) => (1, [sym_name.as_bytes(), &[0]].concat()),
            super::ElfTpoffTarget::InitialExec(_)
            | super::ElfTpoffTarget::Descriptor(_)
            | super::ElfTpoffTarget::ModuleDescriptor(_) => continue,
        };
        desc.extend_from_slice(&(f.imm_offset as u64).to_le_bytes());
        desc.push(kind);
        desc.extend_from_slice(&payload);
    }
    let has_tpoff = !desc.is_empty();
    if has_tpoff {
        push_note_record(&mut out, NT_BADC_ELF_TPOFF, &desc);
    }

    if !prologue_ends.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for (entry, post) in prologue_ends {
            desc.extend_from_slice(&entry.to_le_bytes());
            desc.extend_from_slice(&post.to_le_bytes());
        }
        push_note_record(&mut out, NT_BADC_PROLOGUE_END, &desc);
    }

    if !early_returns.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for &(entry, frame, exit) in early_returns {
            for at in [entry, frame, exit] {
                desc.extend_from_slice(&at.to_le_bytes());
            }
        }
        push_note_record(&mut out, NT_BADC_EARLY_RETURN, &desc);
    }

    if !seh_rows.is_empty() {
        let desc: Vec<u8> = (seh_rows.iter().flatten())
            .flat_map(|at| at.to_le_bytes())
            .collect();
        push_note_record(&mut out, NT_BADC_SEH_SCOPE, &desc);
    }

    if !unwind.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for (entry, steps) in unwind {
            desc.extend_from_slice(&entry.to_le_bytes());
            steps.encode(&mut desc);
        }
        push_note_record(&mut out, NT_BADC_UNWIND, &desc);
    }

    if !symbol_unwind.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for (name, steps) in symbol_unwind {
            desc.extend_from_slice(name.as_bytes());
            desc.push(0);
            steps.encode(&mut desc);
        }
        push_note_record(&mut out, NT_BADC_SYMBOL_UNWIND, &desc);
    }

    let rows = has_tpoff
        || !(tls_index_fixups.is_empty()
            && macho_tlv_fixups.is_empty()
            && prologue_ends.is_empty()
            && early_returns.is_empty()
            && seh_rows.is_empty()
            && unwind.is_empty());
    if rows && !text_carve.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for &(lo, hi, base, name) in text_carve {
            for w in [lo, hi, base] {
                desc.extend_from_slice(&w.to_le_bytes());
            }
            desc.extend_from_slice(name.as_bytes());
            desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_TEXT_CARVE, &desc);
    }

    if !imports.data_bindings.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for (local, host, _dylib_index) in &imports.data_bindings {
            desc.extend_from_slice(local.as_bytes());
            desc.push(0);
            desc.extend_from_slice(host.as_bytes());
            desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_COPY_RELOC, &desc);
    }

    // Record 12: names whose address this unit materializes through an
    // undefined symbol, NUL-separated. Typed STT_NOTYPE in the symbol table
    // like every other undefined reference, so the distinction lives only
    // here.
    if !extern_data_names.is_empty() {
        let mut desc: Vec<u8> = Vec::new();
        for n in extern_data_names {
            desc.extend_from_slice(n.as_bytes());
            desc.push(0);
        }
        push_note_record(&mut out, NT_BADC_EXTERN_DATA, &desc);
    }
    if !linker_directives.is_empty() {
        let desc: Vec<u8> = (linker_directives.iter())
            .flat_map(|d| d.bytes().chain([0]))
            .collect();
        push_note_record(&mut out, NT_BADC_LINKER_DIRECTIVES, &desc);
    }
    out
}

/// Symtab indices of the `STT_SECTION` entries a DWARF relocation resolves
/// against.
#[derive(Clone, Copy)]
struct DwarfSectionSyms {
    text: u64,
    line: u64,
    abbrev: u64,
    strs: u64,
}

/// Translate a `DwarfReloc` (target = section kind + width) into an
/// `Elf64Rela`.
fn dwarf_reloc_to_elf_rela(
    r: &DwarfReloc,
    abi: RelocAbi,
    syms: DwarfSectionSyms,
    reloc_symbols: &[String],
    obj_sym_idx: &dyn Fn(&str) -> Option<u64>,
) -> Result<Option<Elf64Rela>, C5Error> {
    let named = |i: u32| obj_sym_idx(reloc_symbols.get(i as usize).map(|s| s.as_str())?);
    let sym_idx = match r.target {
        DwarfRelocTarget::Text => syms.text,
        DwarfRelocTarget::DebugLine => syms.line,
        DwarfRelocTarget::DebugAbbrev => syms.abbrev,
        DwarfRelocTarget::DebugStr => syms.strs,
        DwarfRelocTarget::Symbol(i) | DwarfRelocTarget::ThreadLocalSymbol(i) => match named(i) {
            Some(idx) => idx,
            None => return Ok(None),
        },
    };
    let tls = matches!(r.target, DwarfRelocTarget::ThreadLocalSymbol(_));
    let rtype = if tls {
        match abi {
            RelocAbi::X86_64 => Some(R_X86_64_DTPOFF64),
            RelocAbi::Aarch64 => Some(R_AARCH64_TLS_DTPREL64),
            RelocAbi::I386 => None,
        }
    } else {
        abi.abs(r.width.bytes() as u32)
    };
    let rtype = rtype.ok_or_else(|| {
        C5Error::internal(alloc::format!(
            "elf_reloc: debug info holds a {}-byte {} slot, which this psABI \
             has no relocation for",
            r.width.bytes(),
            if tls {
                "thread-local offset"
            } else {
                "address"
            }
        ))
    })?;
    Ok(Some(Elf64Rela {
        r_offset: r.offset,
        r_info: (sym_idx << 32) | (rtype as u64),
        r_addend: r.addend,
    }))
}

/// Emit the relocs the per-arch lowering left behind for an address-load
/// pair (`adrp + add` on aarch64, `lea rip-rel disp32` on x86_64).
fn a64_insn_reloc_type(kind: crate::badc_codegen::asm::AsmRelocKind) -> Option<u32> {
    use crate::badc_codegen::asm::AsmRelocKind as RK;
    Some(match kind {
        RK::Data | RK::JumpRel | RK::Op { .. } => return None,
        RK::A64Branch26 { link: true } => R_AARCH64_CALL26,
        RK::A64Branch26 { link: false } => R_AARCH64_JUMP26,
        RK::A64Condbr19 => R_AARCH64_CONDBR19,
        RK::A64Tstbr14 => R_AARCH64_TSTBR14,
        RK::A64Adr21 => R_AARCH64_ADR_PREL_LO21,
        RK::A64AdrpPage21 => R_AARCH64_ADR_PREL_PG_HI21,
        RK::A64AddLo12 => R_AARCH64_ADD_ABS_LO12_NC,
        RK::A64GotPage21 => R_AARCH64_ADR_GOT_PAGE,
        RK::A64GotLo12 => R_AARCH64_LD64_GOT_LO12_NC,
        RK::A64LdrLit19 => R_AARCH64_LD_PREL_LO19,
        RK::Explicit(t) => t,
        RK::A64LdstLo12(sz) => match sz {
            1 => R_AARCH64_LDST8_ABS_LO12_NC,
            2 => R_AARCH64_LDST16_ABS_LO12_NC,
            4 => R_AARCH64_LDST32_ABS_LO12_NC,
            8 => R_AARCH64_LDST64_ABS_LO12_NC,
            _ => R_AARCH64_LDST128_ABS_LO12_NC,
        },
        RK::A64MovwAbs {
            group,
            signed,
            check,
        } => match (group, signed, check.is_some()) {
            (0, false, true) => R_AARCH64_MOVW_UABS_G0,
            (1, false, true) => R_AARCH64_MOVW_UABS_G1,
            (2, false, true) => R_AARCH64_MOVW_UABS_G2,
            (0, false, false) => R_AARCH64_MOVW_UABS_G0_NC,
            (1, false, false) => R_AARCH64_MOVW_UABS_G1_NC,
            (2, false, false) => R_AARCH64_MOVW_UABS_G2_NC,
            (0, true, _) => R_AARCH64_MOVW_SABS_G0,
            (1, true, _) => R_AARCH64_MOVW_SABS_G1,
            (2, true, _) => R_AARCH64_MOVW_SABS_G2,
            _ => R_AARCH64_MOVW_UABS_G3,
        },
    })
}

fn emit_addr_fixup_relocs(
    machine: Machine,
    out: &mut Vec<u8>,
    instr_offset: u64,
    sym_idx: u64,
    addend: i64,
    part: AddrPart,
) -> Result<(), C5Error> {
    match machine {
        Machine::Aarch64 => {
            let rela = |off: u64, rtype: u32| Elf64Rela {
                r_offset: off,
                r_info: (sym_idx << 32) | rtype as u64,
                r_addend: addend,
            };
            match part {
                AddrPart::Whole => {
                    write_struct(out, &rela(instr_offset, R_AARCH64_ADR_PREL_PG_HI21));
                    write_struct(out, &rela(instr_offset + 4, R_AARCH64_ADD_ABS_LO12_NC));
                }
                AddrPart::Page => {
                    write_struct(out, &rela(instr_offset, R_AARCH64_ADR_PREL_PG_HI21))
                }
                // The record names a site but not which of the low-12 forms
                // it holds, and the type decides how the linker scales the
                // immediate. The codegen emits only whole references, so no
                // caller reaches this.
                AddrPart::InPage => {
                    return Err(C5Error::internal(format!(
                        "elf_reloc: in-page-only fixup at text+{instr_offset:#x} has no \
                             relocation type"
                    )));
                }
                AddrPart::Disp32 => {
                    return Err(C5Error::internal(format!(
                        "elf_reloc: x86_64 displacement fixup at text+{instr_offset:#x} on aarch64"
                    )));
                }
            }
        }
        Machine::X86_64 => {
            let field = crate::badc_codegen::x86_disp32_field(
                instr_offset,
                part,
                "elf_reloc: address fixup",
            )?;
            let rela = Elf64Rela {
                r_offset: field,
                r_info: (sym_idx << 32) | R_X86_64_PC32 as u64,
                r_addend: addend - 4,
            };
            write_struct(out, &rela);
        }
    }
    Ok(())
}

/// Access size of the load or store ending the aarch64 page pair at `at`.
fn a64_in_page_access(text: &[u8], at: usize) -> Option<u8> {
    let word = text.get(at + 4..at + 8)?.try_into().ok()?;
    crate::badc_codegen::aarch64::patch::lo12_access_size(u32::from_le_bytes(word))
}

/// The page and scaled in-page relocations of an aarch64 `adrp` + load pair.
fn emit_page_load_relocs(out: &mut Vec<u8>, at: u64, sym_idx: u64, addend: i64, size: u8) {
    let lo12 = a64_insn_reloc_type(crate::badc_codegen::asm::AsmRelocKind::A64LdstLo12(size))
        .expect("a load or store size names its relocation");
    for (r_offset, rtype) in [(at, R_AARCH64_ADR_PREL_PG_HI21), (at + 4, lo12)] {
        let rela = Elf64Rela {
            r_offset,
            r_info: (sym_idx << 32) | rtype as u64,
            r_addend: addend,
        };
        write_struct(out, &rela);
    }
}

/// Addressing form of a cross-TU address materialization in a relocatable
/// object; chosen per symbol by [`RelocWriter::extern_addr_form`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum ExternAddrForm {
    /// A load from the PE import-address slot the symbol names; text
    /// rewritten as for [`Self::Got`], relocs from [`emit_import_slot_relocs`].
    ImportSlot,
    /// The codegen's direct page-relative / RIP-relative pair, kept as-is;
    /// relocs from [`emit_addr_fixup_relocs`].
    Direct,
    /// GOT slot load; text rewritten by
    /// [`rewrite_extern_addr_loads_to_got`], relocs from
    /// [`emit_got_ref_relocs`].
    Got,
    /// Sign-extended 32-bit absolute (x86-64 kernel model); text rewritten
    /// by [`rewrite_extern_addr_loads_to_abs32`], reloc from
    /// [`emit_abs32_ref_reloc`].
    Abs32,
}

/// Emit the GOT-indirect relocs for address-taking a dylib-routed import:
/// `R_AARCH64_ADR_GOT_PAGE` at the `adrp` and `R_AARCH64_LD64_GOT_LO12_NC`
/// at the paired `ldr` on aarch64; `R_X86_64_REX_GOTPCRELX` at the disp32
/// of the rewritten `mov` on x86_64.
fn emit_got_ref_relocs(machine: Machine, out: &mut Vec<u8>, instr_offset: u64, sym_idx: u64) {
    match machine {
        Machine::Aarch64 => {
            let page = Elf64Rela {
                r_offset: instr_offset,
                r_info: (sym_idx << 32) | R_AARCH64_ADR_GOT_PAGE as u64,
                r_addend: 0,
            };
            let lo12 = Elf64Rela {
                r_offset: instr_offset + 4,
                r_info: (sym_idx << 32) | R_AARCH64_LD64_GOT_LO12_NC as u64,
                r_addend: 0,
            };
            write_struct(out, &page);
            write_struct(out, &lo12);
        }
        Machine::X86_64 => {
            let rela = Elf64Rela {
                r_offset: instr_offset + 3,
                r_info: (sym_idx << 32) | R_X86_64_REX_GOTPCRELX as u64,
                r_addend: -4,
            };
            write_struct(out, &rela);
        }
    }
}

/// The relocs of a load from an import-address slot: `R_X86_64_PC32` at the
/// `mov`'s disp32, `R_AARCH64_ADR_PREL_PG_HI21` and
/// `R_AARCH64_LDST64_ABS_LO12_NC` at the `adrp` + `ldr` pair.
fn emit_import_slot_relocs(machine: Machine, out: &mut Vec<u8>, instr_offset: u64, sym_idx: u64) {
    let (rtype, at, addend) = match machine {
        Machine::Aarch64 => (R_AARCH64_ADR_PREL_PG_HI21, instr_offset, 0),
        Machine::X86_64 => (R_X86_64_PC32, instr_offset + 3, -4),
    };
    write_struct(
        out,
        &Elf64Rela {
            r_offset: at,
            r_info: (sym_idx << 32) | rtype as u64,
            r_addend: addend,
        },
    );
    if machine == Machine::Aarch64 {
        write_struct(
            out,
            &Elf64Rela {
                r_offset: instr_offset + 4,
                r_info: (sym_idx << 32) | R_AARCH64_LDST64_ABS_LO12_NC as u64,
                r_addend: 0,
            },
        );
    }
}

/// Emit the kernel-model reloc for an external-address materialization:
/// `R_X86_64_32S` at the imm32 of the `mov reg, imm32` produced by
/// [`rewrite_extern_addr_loads_to_abs32`] (REX + opcode + modrm precede
/// it).
fn emit_abs32_ref_reloc(out: &mut Vec<u8>, instr_offset: u64, sym_idx: u64, addend: i64) {
    let rela = Elf64Rela {
        r_offset: instr_offset + 3,
        r_info: (sym_idx << 32) | R_X86_64_32S as u64,
        r_addend: addend,
    };
    write_struct(out, &rela);
}

/// The operator written after the symbol of x86-64 relocation `rtype`, as
/// `@tpoff`; none for an address or a call.
#[cfg(feature = "listing")]
fn x86_reloc_suffix(rtype: u32) -> &'static str {
    match rtype {
        R_X86_64_TPOFF32 => "@tpoff",
        R_X86_64_DTPOFF32 => "@dtpoff",
        R_X86_64_GOTTPOFF => "@gottpoff",
        R_X86_64_TLSGD => "@tlsgd",
        R_X86_64_TLSLD => "@tlsld",
        R_X86_64_GOTPC32_TLSDESC => "@tlsdesc",
        R_X86_64_TLSDESC_CALL => "@tlscall",
        R_X86_64_GOTPCREL | R_X86_64_GOTPCRELX | R_X86_64_REX_GOTPCRELX => "@GOTPCREL",
        _ => "",
    }
}

/// The operator written ahead of the symbol of an AArch64 relocation of an
/// instruction field, or the directive that marks the instruction.
#[cfg(feature = "listing")]
fn a64_reloc_spec(rtype: u32) -> &'static str {
    use super::elf_reloc_types as rt;
    match rtype {
        rt::R_AARCH64_TLSLE_ADD_TPREL_LO12 => ":tprel_lo12:",
        rt::R_AARCH64_TLSLE_LDST8_TPREL_LO12_NC
        | rt::R_AARCH64_TLSLE_LDST16_TPREL_LO12_NC
        | rt::R_AARCH64_TLSLE_LDST32_TPREL_LO12_NC
        | rt::R_AARCH64_TLSLE_LDST64_TPREL_LO12_NC
        | rt::R_AARCH64_TLSLE_LDST128_TPREL_LO12_NC => ":tprel_lo12_nc:",
        rt::R_AARCH64_TLSLE_MOVW_TPREL_G2 => ":tprel_g2:",
        rt::R_AARCH64_TLSLE_MOVW_TPREL_G1 => ":tprel_g1:",
        rt::R_AARCH64_TLSLE_MOVW_TPREL_G1_NC => ":tprel_g1_nc:",
        rt::R_AARCH64_TLSLE_MOVW_TPREL_G0 => ":tprel_g0:",
        rt::R_AARCH64_TLSLE_MOVW_TPREL_G0_NC => ":tprel_g0_nc:",
        rt::R_AARCH64_TLSLD_ADD_DTPREL_LO12 => ":dtprel_lo12:",
        rt::R_AARCH64_TLSLD_MOVW_DTPREL_G2 => ":dtprel_g2:",
        rt::R_AARCH64_TLSLD_MOVW_DTPREL_G1 => ":dtprel_g1:",
        rt::R_AARCH64_TLSLD_MOVW_DTPREL_G1_NC => ":dtprel_g1_nc:",
        rt::R_AARCH64_TLSLD_MOVW_DTPREL_G0 => ":dtprel_g0:",
        rt::R_AARCH64_TLSLD_MOVW_DTPREL_G0_NC => ":dtprel_g0_nc:",
        rt::R_AARCH64_TLSGD_ADR_PAGE21 => ":tlsgd:",
        rt::R_AARCH64_TLSGD_ADD_LO12_NC => ":tlsgd_lo12:",
        rt::R_AARCH64_TLSDESC_CALL => ".tlsdesccall",
        R_AARCH64_ADD_ABS_LO12_NC
        | R_AARCH64_LDST8_ABS_LO12_NC
        | R_AARCH64_LDST16_ABS_LO12_NC
        | R_AARCH64_LDST32_ABS_LO12_NC
        | R_AARCH64_LDST64_ABS_LO12_NC
        | R_AARCH64_LDST128_ABS_LO12_NC => ":lo12:",
        R_AARCH64_ADR_GOT_PAGE => ":got:",
        R_AARCH64_LD64_GOT_LO12_NC => ":got_lo12:",
        R_AARCH64_TLSLE_ADD_TPREL_HI12 => ":tprel_hi12:",
        R_AARCH64_TLSLE_ADD_TPREL_LO12_NC => ":tprel_lo12_nc:",
        R_AARCH64_TLSLD_ADD_DTPREL_HI12 => ":dtprel_hi12:",
        R_AARCH64_TLSLD_ADD_DTPREL_LO12_NC => ":dtprel_lo12_nc:",
        R_AARCH64_TLSIE_ADR_GOTTPREL_PAGE21 => ":gottprel:",
        R_AARCH64_TLSIE_LD64_GOTTPREL_LO12_NC => ":gottprel_lo12:",
        R_AARCH64_TLSDESC_ADR_PAGE21 => ":tlsdesc:",
        R_AARCH64_TLSDESC_LD64_LO12 | R_AARCH64_TLSDESC_ADD_LO12 => ":tlsdesc_lo12:",
        R_AARCH64_MOVW_UABS_G0 | R_AARCH64_MOVW_SABS_G0 => ":abs_g0:",
        R_AARCH64_MOVW_UABS_G0_NC => ":abs_g0_nc:",
        R_AARCH64_MOVW_UABS_G1 | R_AARCH64_MOVW_SABS_G1 => ":abs_g1:",
        R_AARCH64_MOVW_UABS_G1_NC => ":abs_g1_nc:",
        R_AARCH64_MOVW_UABS_G2 | R_AARCH64_MOVW_SABS_G2 => ":abs_g2:",
        R_AARCH64_MOVW_UABS_G2_NC => ":abs_g2_nc:",
        R_AARCH64_MOVW_UABS_G3 => ":abs_g3:",
        _ => "",
    }
}

/// Rewrite each external-address materialization into the GOT-load form
/// (paired with the relocs from [`emit_got_ref_relocs`]): the `add` half of
/// an aarch64 `adrp + add` becomes `ldr`, and an x86_64 rip-relative `lea`
/// becomes `mov` (opcode 0x8d -> 0x8b, same REX/modrm/disp32).
fn rewrite_extern_addr_loads_to_got(
    machine: Machine,
    text: &[u8],
    instr_offsets: &[usize],
) -> Result<alloc::vec::Vec<u8>, C5Error> {
    let mut body = text.to_vec();
    match machine {
        Machine::Aarch64 => {
            // The codegen emits both halves in one lowering, so the in-page
            // word of its own reference sits at +4.
            for &instr_offset in instr_offsets {
                let off = instr_offset + 4;
                if off + 4 > body.len() {
                    continue;
                }
                let word =
                    u32::from_le_bytes([body[off], body[off + 1], body[off + 2], body[off + 3]]);
                let ldr = super::aarch64::patch::slot_load_form(
                    word,
                    super::aarch64::patch::SlotWidth::W64,
                )
                .map_err(|e| C5Error::internal(e.describe("ELF: GOT reference")))?;
                body[off..off + 4].copy_from_slice(&ldr.to_le_bytes());
            }
        }
        Machine::X86_64 => {
            for &lea_offset in instr_offsets {
                let op = lea_offset + 1; // REX prefix, then the opcode byte
                if op < body.len() && body[op] == 0x8d {
                    body[op] = 0x8b;
                }
            }
        }
    }
    Ok(body)
}

/// Rewrite each x86-64 external-address `lea reg, [rip+disp32]` (`REX.W 8D`
/// modrm mod=00 rm=101) into `mov reg, imm32` (`REX.W C7 /0` modrm mod=11):
/// the destination moves from modrm.reg to modrm.rm and REX.R to REX.B, and
/// the imm32 occupies the bytes the disp32 did, so the instruction length
/// is unchanged.
fn rewrite_extern_addr_loads_to_abs32(body: &mut [u8], instr_offsets: &[usize]) {
    for &lea_offset in instr_offsets {
        if lea_offset + 3 > body.len() || body[lea_offset + 1] != 0x8d {
            continue;
        }
        let rex = body[lea_offset];
        let modrm = body[lea_offset + 2];
        body[lea_offset] = 0x48 | ((rex >> 2) & 1);
        body[lea_offset + 1] = 0xc7;
        body[lea_offset + 2] = 0xc0 | ((modrm >> 3) & 0x07);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section index past 32 bits has no `SHT_SYMTAB_SHNDX` word to hold it.
    #[test]
    fn a_section_count_past_the_index_range_is_refused() {
        check_section_count(u32::MAX as usize).expect("the last index");
        let n = u32::MAX as usize + 1;
        let err = check_section_count(n).unwrap_err().to_string();
        assert!(
            err.contains(&format!("the unit needs {n} sections")) && err.contains("[B4002]"),
            "{err}"
        );
    }

    fn empty_program(path: &str) -> Program {
        let mut program = super::super::test_support::empty_program();
        program.source_path = path.into();
        program
    }

    fn empty_build_for(_machine: Machine) -> Build {
        super::super::test_support::empty_build()
    }

    /// Sanity: an empty Build produces a valid ELF header that `readelf -h`
    /// would accept.
    #[test]
    fn empty_build_produces_valid_header() {
        let build = empty_build_for(Machine::X86_64);
        let program = empty_program("test.c");
        let bytes = write_relocatable(
            &program,
            &build,
            Machine::X86_64,
            crate::badc_codegen::Target::LinuxX64,
        )
        .expect("write");
        assert!(bytes.len() >= ElfClass::Elf64.ehdr_size() as usize);
        assert_eq!(&bytes[0..4], b"\x7fELF");
        assert_eq!(bytes[4], ElfClass::Elf64.ei_class());
        assert_eq!(bytes[5], ELF_DATA_LSB);
        let e_type = u16::from_le_bytes([bytes[16], bytes[17]]);
        assert_eq!(e_type, ET_REL);
        let e_machine = u16::from_le_bytes([bytes[18], bytes[19]]);
        assert_eq!(e_machine, EM_X86_64);
    }

    /// An ELFCLASS32 x86 object is an i386 object: EM_386, and every
    /// on-disk record at the 32-bit width.
    #[test]
    fn elf32_build_produces_an_i386_header() {
        let mut build = empty_build_for(Machine::X86_64);
        build.elf_class = ElfClass::Elf32;
        let program = empty_program("test.s");
        let bytes = write_relocatable(
            &program,
            &build,
            Machine::X86_64,
            crate::badc_codegen::Target::LinuxX64,
        )
        .expect("write");
        assert_eq!(bytes[4], ElfClass::Elf32.ei_class());
        assert_eq!(u16::from_le_bytes([bytes[16], bytes[17]]), ET_REL);
        assert_eq!(u16::from_le_bytes([bytes[18], bytes[19]]), EM_386);
        assert_eq!(u16::from_le_bytes([bytes[40], bytes[41]]), 52);
        assert_eq!(u16::from_le_bytes([bytes[46], bytes[47]]), 40);
    }

    /// `-g` on an ELFCLASS32 unit: the DWARF an i386 object carries is
    /// 4-byte-address DWARF, and its relocations are `R_386_32` in
    /// `SHT_REL` records like every other relocation in the object.
    #[cfg(feature = "debuginfo")]
    #[test]
    fn elf32_debug_info_is_i386_dwarf() {
        let mut build = empty_build_for(Machine::X86_64);
        build.elf_class = ElfClass::Elf32;
        build.debug_info = true;
        // A function so the CU carries a subprogram DIE: its `DW_AT_low_pc`
        // is a second address site, reached only when `.text` holds code.
        build.text = alloc::vec![0x90; 4];
        build.func_ent_pcs = alloc::vec![0];
        build.pc_to_native = alloc::vec![0].into();
        build.func_names = alloc::vec![alloc::string::String::from("f")];
        let program = empty_program("test.s");
        let bytes = write_relocatable(
            &program,
            &build,
            Machine::X86_64,
            crate::badc_codegen::Target::LinuxX64,
        )
        .expect("write");
        let secs = elf32_sections(&bytes);
        let (info_off, _) = secs[".debug_info"];
        assert_eq!(bytes[info_off + 10], 4, "CU address_size");
        for name in [".rel.debug_info", ".rel.debug_line"] {
            let (off, size) = secs[name];
            assert!(size > 0 && size % 8 == 0, "{name} holds Elf32_Rel records");
            for row in bytes[off..off + size].as_chunks::<8>().0.iter() {
                let info = u32::from_le_bytes(row[4..8].try_into().unwrap());
                assert_eq!(info & 0xff, R_386_32, "{name} entry type");
            }
        }
        // A `.rela.debug_*` companion would mean the writer kept the 64-bit
        // form for the debug tables alone.
        assert!(!secs.contains_key(".rela.debug_info"));
        assert!(!secs.contains_key(".rela.debug_line"));
    }

    /// The driver's `-m16 -g -c <unit>.s` end to end: assemble a real unit
    /// and write it as an i386 object.
    #[cfg(all(feature = "assembler", feature = "debuginfo", badc_x86_64))]
    #[test]
    fn elf32_assembled_unit_with_debug_info_writes() {
        use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
        let program = Compiler::assemble(
            "\t.code16\n\t.text\n\t.globl memcpy\nmemcpy:\n\tpushw %si\n\tretl\n",
            Target::LinuxX64,
            CompileOptions {
                no_entry_point: true,
                ..Default::default()
            },
        )
        .expect("assemble");
        let bytes = crate::emit_native_with_options(
            &program,
            Target::LinuxX64,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                elf_class: ElfClass::Elf32,
                debug_info: true,
                ..Default::default()
            },
        )
        .expect("emit");
        assert_eq!(bytes[4], ElfClass::Elf32.ei_class());
        assert_eq!(u16::from_le_bytes([bytes[18], bytes[19]]), EM_386);
        let secs = elf32_sections(&bytes);
        assert_eq!(bytes[secs[".debug_info"].0 + 10], 4, "CU address_size");
        assert!(secs.contains_key(".rel.debug_info"));
        assert!(secs.contains_key(".rel.debug_line"));
    }

    /// Section names of an ELF64 object, in header order.
    fn elf64_section_names(bytes: &[u8]) -> Vec<String> {
        let u16a = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
        let u32a = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
        let u64a = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
        let (shoff, shentsize, shnum) = (u64a(0x28), u16a(0x3a), u16a(0x3c));
        let strtab = u64a(shoff + u16a(0x3e) * shentsize + 0x18);
        (0..shnum)
            .map(|i| {
                let at = strtab + u32a(shoff + i * shentsize);
                let end = at + bytes[at..].iter().position(|&b| b == 0).expect("name ends");
                String::from_utf8_lossy(&bytes[at..end]).into_owned()
            })
            .collect()
    }

    /// An object names each section once, and carries `.debug_*` only under
    /// `-g`.
    #[test]
    fn an_object_names_each_section_once_and_carries_dwarf_only_under_g() {
        use crate::badc_codegen::test_targets::native_target_enabled;
        use crate::{CompileOptions, Compiler, NativeOptions, OutputKind, Target};
        #[cfg(feature = "assembler")]
        const ASM: &str = "\t.text\n\t.globl f\nf:\n\t.byte 0\n\
                           \t.data\n\t.globl d\nd:\n\t.long 1\n\
                           \t.section .rodata\nr:\n\t.long 2\n\
                           \t.bss\nb:\n\t.zero 4\n";
        const C: &str = "int g = 3; int f(void) { return g; }";
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            if !native_target_enabled(target) {
                continue;
            }
            for debug in [
                false,
                #[cfg(feature = "debuginfo")]
                true,
            ] {
                for (label, program) in [
                    #[cfg(feature = "assembler")]
                    (
                        "asm",
                        Compiler::assemble(
                            ASM,
                            target,
                            CompileOptions {
                                no_entry_point: true,
                                ..Default::default()
                            },
                        ),
                    ),
                    (
                        "c",
                        Compiler::with_options(
                            String::from(C),
                            target,
                            CompileOptions::default().with_no_entry_point(true),
                        )
                        .compile(),
                    ),
                ] {
                    let ctx = alloc::format!("{label} [{target:?}, debug={debug}]");
                    let program = program.unwrap_or_else(|e| panic!("{ctx}: {e}"));
                    let bytes = crate::emit_native_with_options(
                        &program,
                        target,
                        NativeOptions {
                            output_kind: OutputKind::Relocatable,
                            ..NativeOptions::new().with_debug_info(debug)
                        },
                    )
                    .unwrap_or_else(|e| panic!("{ctx}: {e}"));
                    let names = elf64_section_names(&bytes);
                    for want in [".text", ".data", ".bss"] {
                        assert_eq!(
                            names.iter().filter(|n| n.as_str() == want).count(),
                            1,
                            "{ctx}: `{want}` is not named exactly once in {names:?}"
                        );
                    }
                    assert_eq!(
                        names.iter().any(|n| n.starts_with(".debug")),
                        debug,
                        "{ctx}: debug sections in {names:?}"
                    );
                }
            }
        }
    }

    /// `(offset, size)` of each named section of an ELFCLASS32 object.
    #[cfg(feature = "debuginfo")]
    fn elf32_sections(
        bytes: &[u8],
    ) -> alloc::collections::BTreeMap<alloc::string::String, (usize, usize)> {
        let shoff = u32::from_le_bytes(bytes[0x20..0x24].try_into().unwrap()) as usize;
        let shnum = u16::from_le_bytes(bytes[0x30..0x32].try_into().unwrap()) as usize;
        let shstrndx = u16::from_le_bytes(bytes[0x32..0x34].try_into().unwrap()) as usize;
        let field = |i: usize, n: usize| {
            let o = shoff + i * 40 + n * 4;
            u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize
        };
        let strtab = field(shstrndx, 4);
        let mut out = alloc::collections::BTreeMap::new();
        for i in 0..shnum {
            let at = strtab + field(i, 0);
            let end = at + bytes[at..].iter().position(|&b| b == 0).expect("name ends");
            let name = alloc::string::String::from_utf8_lossy(&bytes[at..end]).into_owned();
            out.insert(name, (field(i, 4), field(i, 5)));
        }
        out
    }

    /// `SHT_REL` has no addend field, so the addend is written into the
    /// field the relocation patches, at the width its type reads.
    #[test]
    fn rel_addends_fold_into_the_relocated_field() {
        let mut table = Vec::new();
        for (off, rtype, addend) in [
            (0u64, R_386_32, 0x1234i64),
            (8, R_386_8, -3),
            (12, R_386_16, 5),
        ] {
            write_struct(
                &mut table,
                &Elf64Rela {
                    r_offset: off,
                    r_info: (7u64 << 32) | rtype as u64,
                    r_addend: addend,
                },
            );
        }
        let mut body = alloc::vec![0u8; 16];
        fold_rel_addends(ElfClass::Elf32, &table, &mut body).expect("folds");
        assert_eq!(&body[0..4], &0x1234u32.to_le_bytes());
        assert_eq!(body[8], (-3i8) as u8);
        assert_eq!(&body[12..14], &5u16.to_le_bytes());
        let mut body64 = alloc::vec![0u8; 16];
        fold_rel_addends(ElfClass::Elf64, &table, &mut body64).expect("no-op");
        assert!(body64.iter().all(|&b| b == 0));
        let rel = encode_reloc_table(ElfClass::Elf32, &table);
        assert_eq!(rel.len(), 3 * 8);
        assert_eq!(
            u32::from_le_bytes(rel[4..8].try_into().unwrap()),
            (7 << 8) | R_386_32
        );
    }

    /// The kernel-model rewrite moves the destination from the lea's
    /// modrm.reg (REX.R) to the mov's modrm.rm (REX.B) for every register,
    /// including r8-r15.
    #[test]
    fn abs32_rewrite_moves_the_destination_register() {
        let cases: [([u8; 3], [u8; 3]); 4] = [
            ([0x48, 0x8d, 0x05], [0x48, 0xc7, 0xc0]),
            ([0x48, 0x8d, 0x3d], [0x48, 0xc7, 0xc7]),
            ([0x4c, 0x8d, 0x05], [0x49, 0xc7, 0xc0]),
            ([0x4c, 0x8d, 0x25], [0x49, 0xc7, 0xc4]),
        ];
        for (lea, mov) in cases {
            let mut body = alloc::vec::Vec::from(lea);
            body.extend_from_slice(&[0, 0, 0, 0]);
            rewrite_extern_addr_loads_to_abs32(&mut body, &[0]);
            assert_eq!(&body[..3], &mov, "lea {lea:02x?}");
            assert_eq!(&body[3..], &[0, 0, 0, 0], "imm32 slot untouched");
        }
    }
}
