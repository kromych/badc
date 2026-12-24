//! Native ELF64 ET_REL reader -- parses one relocatable object
//! file the way `ld` / `lld` would, returning a structured
//! [`NativeObject`] the linker uses to concatenate sections
//! and resolve cross-unit references.
//!
//! Mirrors the on-disk shape produced by
//! `codegen/elf_reloc.rs`: a `.text` section holding machine
//! code, `.data` / `.bss` for static storage, `.symtab` /
//! `.strtab` for the name table, and `.rela.text` carrying the
//! relocation entries the linker applies once it knows each
//! unit's final position in the merged image. Section names
//! and ordering follow the writer's contract; the reader
//! locates each section by name through `.shstrtab` so
//! third-party tools (e.g. `objcopy --strip-debug`) can
//! reorder sections without breaking the parse.

#![cfg(feature = "std")]
use crate::badc_backend::object::elf_abi::{
    DT_SONAME, EM_386, EM_AARCH64, EM_X86_64, ET_REL, SHF_EXECINSTR, SHF_WRITE, SHN_ABS,
    SHN_COMMON, SHN_UNDEF, SHT_DYNAMIC, SHT_DYNSYM, SHT_GNU_VERSYM, SHT_GROUP,
    SHT_LLVM_DEPENDENT_LIBRARIES, SHT_NOBITS, SHT_NOTE, SHT_PROGBITS, SHT_RELA, SHT_STRTAB,
    SHT_SYMTAB, SHT_X86_64_UNWIND, STT_FUNC, STT_GNU_IFUNC, STT_OBJECT, STT_SECTION, STT_TLS,
    STV_PROTECTED, VERSYM_HIDDEN,
};

// Reader-only until the native linker path lands -- every
// helper and constant here is dead-code from the production
// codegen until then. The test in this module exercises the
// public surface, so the lints would still surface; gating
// module-wide keeps the build clean.

use crate::badc_codegen::diag::Code;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::link_err;
use crate::badc_backend::object::elf_reloc::STO_AARCH64_VARIANT_PCS;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::target::BinaryFormat;

/// The tag this module's diagnostics carry.
const MODULE: &str = "linker::object";

/// One concatenated file-backed stream: its bytes, the alignment the
/// merged blob must be placed at, and each contributing section's base
/// within it.
type ConcatStream = (Vec<u8>, usize, Vec<(usize, u64)>);

// ELF constants the reader matches on.
const ELF_CLASS_64: u8 = 2;
const ELF_DATA_LSB: u8 = 1;

const ELF64_RELA_SIZE: usize = core::mem::size_of::<Elf64Rela>();

// On-disk record shapes and the class oracle are shared with the
// object writer; `object::elf_class` is their definition site.
pub(crate) use crate::badc_backend::object::elf_class::{
    Elf32Ehdr, Elf32Rel, Elf32Rela, Elf32Shdr, Elf32Sym, Elf64Ehdr, Elf64Rel, Elf64Rela, Elf64Shdr,
    Elf64Sym, ElfClass,
};

/// On-disk ELF64 `.dynamic` entry: a `(tag, value)` directive read by
/// the dynamic loader (DT_NEEDED, DT_SONAME, ...).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Elf64Dyn {
    d_tag: i64,
    d_val: u64,
}

/// ELF32 counterpart of [`Elf64Dyn`].
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Elf32Dyn {
    d_tag: i32,
    d_val: u32,
}

/// ELF note header: the fixed prefix before a note's name and
/// descriptor payloads.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Elf64Nhdr {
    n_namesz: u32,
    n_descsz: u32,
    n_type: u32,
}

const _: () = {
    assert!(core::mem::size_of::<Elf64Nhdr>() == 12);
    assert!(core::mem::size_of::<Elf64Dyn>() == 16);
    assert!(core::mem::size_of::<Elf32Dyn>() == 8);
};

/// The widest alignment an ELF input section may ask: the widest gcc gives
/// an object on ELF (its `MAX_OFILE_ALIGNMENT`). The data image is placed
/// from one alignment, so each of its regions costs that many bytes.
pub(crate) const MAX_SECTION_ALIGN: u64 = 1 << 28;

/// Why the alignment of an input's section `index` cannot stand: it is not
/// 0 or a power of two (ELF gABI, "Sections"), or it is past
/// [`MAX_SECTION_ALIGN`].
pub(crate) fn section_align_fault(index: usize, align: u64) -> Option<(Code, String)> {
    if align != 0 && !align.is_power_of_two() {
        let text = format!("section {index}: sh_addralign {align:#x} is not a power of two");
        return Some((Code::MALFORMED_INPUT, text));
    }
    (align > MAX_SECTION_ALIGN).then(|| {
        let text = format!(
            "section {index}: sh_addralign {align:#x} exceeds {MAX_SECTION_ALIGN:#x}, the \
             widest alignment the linker places a section on"
        );
        (Code::LIMIT, text)
    })
}

/// Read a `#[repr(C)]` ELF record at byte offset `off`. Bounds-
/// checks before reading; copies the bytes into an aligned local
/// to dodge the unaligned-load requirement on architectures that
/// would otherwise trap. The caller is responsible for matching
/// `T` to the on-disk shape -- the helper sidesteps Rust's type
/// system there because every ELF struct has its own well-known
/// layout.
pub(crate) fn read_struct<T: Copy>(bytes: &[u8], off: usize) -> Result<T, C5Error> {
    let n = core::mem::size_of::<T>();
    if off.checked_add(n).is_none_or(|end| end > bytes.len()) {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &alloc::format!(
                "ELF record at offset 0x{off:x} (size {n}) past end of file (len {})",
                bytes.len(),
            ),
        ));
    }
    // SAFETY: `T` is `Copy + #[repr(C)]` per call site; bounds
    // checked above; little-endian field order matches the
    // host's byte order so the in-memory pattern matches the
    // on-disk pattern.
    Ok(unsafe { core::ptr::read_unaligned(bytes.as_ptr().add(off) as *const T) })
}

/// Count the dynamic relocations of a given type (`r_info & 0xffffffff`)
/// across every `SHT_RELA` section of a linked ELF64 image. Used to
/// confirm a shared object carries `R_*_RELATIVE` entries for its
/// internal absolute pointers.
#[cfg(test)]
pub(crate) fn count_dynamic_relocs_of_type(bytes: &[u8], r_type: u32) -> Result<usize, C5Error> {
    use crate::badc_backend::object::elf_abi::SHT_RELA;
    let ehdr: Elf64Ehdr = read_struct(bytes, 0)?;
    let mut n = 0;
    for i in 0..ehdr.e_shnum as usize {
        let sh: Elf64Shdr =
            read_struct(bytes, ehdr.e_shoff as usize + i * ehdr.e_shentsize as usize)?;
        if sh.sh_type != SHT_RELA {
            continue;
        }
        let entsize = sh.sh_entsize as usize;
        let count = (sh.sh_size as usize).checked_div(entsize).unwrap_or(0);
        for j in 0..count {
            let rela: Elf64Rela = read_struct(bytes, sh.sh_offset as usize + j * entsize)?;
            if (rela.r_info & 0xffff_ffff) as u32 == r_type {
                n += 1;
            }
        }
    }
    Ok(n)
}

/// Read the ELF64 file header. `e_type` `2` is `ET_EXEC`, `3` is
/// `ET_DYN`; `e_machine` and `e_phnum` follow the spec.
#[cfg(test)]
pub(crate) fn read_elf_header(bytes: &[u8]) -> Result<Elf64Ehdr, C5Error> {
    read_struct(bytes, 0)
}

/// Collect the names in every `.dynsym` of a linked ELF64 image
/// (executable or shared object). Reads through the `#[repr(C)]`
/// section-header and symbol records rather than fixed byte offsets so
/// the on-disk layout is named, not magic. Empty names are skipped.
#[cfg(test)]
pub(crate) fn read_dynamic_symbol_names(bytes: &[u8]) -> Result<Vec<String>, C5Error> {
    let ehdr: Elf64Ehdr = read_struct(bytes, 0)?;
    let read_cstr = |off: usize| -> String {
        let start = off;
        let mut end = start;
        while end < bytes.len() && bytes[end] != 0 {
            end += 1;
        }
        String::from_utf8_lossy(&bytes[start..end]).into_owned()
    };
    let mut names = Vec::new();
    for i in 0..ehdr.e_shnum as usize {
        let sh: Elf64Shdr =
            read_struct(bytes, ehdr.e_shoff as usize + i * ehdr.e_shentsize as usize)?;
        if sh.sh_type != SHT_DYNSYM {
            continue;
        }
        let strtab: Elf64Shdr = read_struct(
            bytes,
            ehdr.e_shoff as usize + sh.sh_link as usize * ehdr.e_shentsize as usize,
        )?;
        let entsize = sh.sh_entsize as usize;
        let count = (sh.sh_size as usize).checked_div(entsize).unwrap_or(0);
        for j in 0..count {
            let sym: Elf64Sym = read_struct(bytes, sh.sh_offset as usize + j * entsize)?;
            let name = read_cstr(strtab.sh_offset as usize + sym.st_name as usize);
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    Ok(names)
}

/// A shared library resolved from a `-l<name>` input: its canonical
/// name (the SONAME a dependent records as `DT_NEEDED`) and the set of
/// symbols it defines and exports through `.dynsym`. The linker turns
/// an otherwise-undefined reference whose name is in `exports` into a
/// runtime import bound to `soname`, exactly as a system linker
/// resolves undefined references against a `.so` on the `-l` path.
#[derive(Debug, Clone)]
pub struct SharedLibrary {
    pub soname: String,
    /// The architecture the library's code is built for. A link binds
    /// references to it only for a matching target.
    pub machine: NativeMachine,
    pub exports: alloc::collections::BTreeSet<String>,
    /// The subset of `exports` that are data objects (`STT_OBJECT`)
    /// rather than functions. A reference to one must resolve to the
    /// object's address through the GOT, not to a PLT stub -- a stub's
    /// bytes are code, so reading the "object" through it returns
    /// instructions.
    pub data_exports: alloc::collections::BTreeSet<String>,
    /// The subset of `data_exports` a PE import library declares CONST: the
    /// name is the import's address slot, as `__imp_<name>` is, the binding
    /// link.exe and lld give `IMPORT_OBJECT_CONST`.
    pub slot_exports: alloc::collections::BTreeSet<String>,
    /// The subset of `exports` that are thread-locals (`STT_TLS`). The
    /// loader places the library's block, so an executable reaches one
    /// through a GOT slot holding its offset from the thread pointer.
    pub tls_exports: alloc::collections::BTreeSet<String>,
    /// Size and alignment of each data export whose library states
    /// them, which a copy of the object in the image takes.
    pub object_sizes: alloc::collections::BTreeMap<String, (u64, u64)>,
    /// For a name in `exports` the library ships under a different
    /// symbol, that symbol: the import records it, since it is what
    /// the loader resolves. A Mach-O image states the spelling with
    /// the leading underscore; an ELF or PE image's export names are
    /// already the loader's, so it states none.
    pub export_symbols: alloc::collections::BTreeMap<String, String>,
    /// The ordinal a PE import library imports a name by (`IMPORT_OBJECT_ORDINAL`).
    pub export_ordinals: alloc::collections::BTreeMap<String, u16>,
    /// A PE name import's hint, as the import library states it.
    pub export_hints: alloc::collections::BTreeMap<String, u16>,
    /// The default symbol version of each export the library versions,
    /// read from the same bytes as the export set. The image records it
    /// as the import's version requirement, so the loader binds the
    /// definition the link resolved against rather than whichever the
    /// unversioned lookup reaches. Empty for a library with no version
    /// tables, and for a description with no file behind it -- there
    /// the target's manifest states the requirement.
    pub export_versions: alloc::collections::BTreeMap<String, String>,
    /// The names the library's dynamic symbols reference and do not define,
    /// which an executable defining one exports.
    pub references: alloc::collections::BTreeSet<String>,
    /// The subset of `exports` of protected visibility (`STV_PROTECTED`):
    /// the library binds its own references to them, so an image may not
    /// take a copy of one.
    pub protected_exports: alloc::collections::BTreeSet<String>,
    /// Whether this record was read from a library image. A description
    /// the target supplies instead -- the C library its headers describe
    /// -- carries no version data of its own, so the link must not read
    /// the absence of a version as the library stating none.
    pub from_image: bool,
    /// Whether this is the executable a bundle loads into
    /// (`-bundle_loader`): an import it supplies binds to the main
    /// executable, which the image names in no load command.
    pub main_executable: bool,
}

impl SharedLibrary {
    /// A library `soname` on `machine` with no export yet, described rather
    /// than read from an image.
    pub fn described(soname: String, machine: NativeMachine) -> Self {
        Self {
            soname,
            machine,
            exports: Default::default(),
            data_exports: Default::default(),
            slot_exports: Default::default(),
            tls_exports: Default::default(),
            object_sizes: Default::default(),
            export_symbols: Default::default(),
            export_ordinals: Default::default(),
            export_hints: Default::default(),
            export_versions: Default::default(),
            references: Default::default(),
            protected_exports: Default::default(),
            from_image: false,
            main_executable: false,
        }
    }
}

/// Read a shared object's SONAME and exported dynamic symbols from its
/// ELF image. The SONAME comes from the `.dynamic` `DT_SONAME` entry
/// (empty when absent -- the caller substitutes the file's base name);
/// the exports are every `.dynsym` entry that is defined (not
/// `SHN_UNDEF`), externally bound (`STB_GLOBAL` / `STB_WEAK`), and not
/// at a non-default version.
pub fn parse_shared_library(bytes: &[u8]) -> Result<SharedLibrary, C5Error> {
    let image = read_dynamic_image(bytes)?;
    Ok(SharedLibrary {
        soname: image.soname,
        machine: elf_machine(image.machine)?,
        exports: image.exports,
        slot_exports: Default::default(),
        data_exports: image.data_exports,
        tls_exports: image.tls_exports,
        object_sizes: image.object_sizes,
        export_symbols: alloc::collections::BTreeMap::new(),
        export_versions: crate::badc_backend::object::so_versions::parse_export_versions(bytes),
        from_image: true,
        main_executable: false,
        export_ordinals: Default::default(),
        export_hints: Default::default(),
        references: image.references,
        protected_exports: image.protected_exports,
    })
}

/// The dynamic interface an ELF shared object of either class states:
/// what [`SharedLibrary`] records of it, and the `e_machine` it is
/// built for.
#[derive(Debug, Clone, Default)]
pub struct DynamicImage {
    pub machine: u16,
    pub soname: String,
    pub exports: alloc::collections::BTreeSet<String>,
    pub data_exports: alloc::collections::BTreeSet<String>,
    /// The exports typed as functions, `STT_FUNC` or `STT_GNU_IFUNC`.
    pub function_exports: alloc::collections::BTreeSet<String>,
    /// Size, alignment and read-only-ness of each data export, which a
    /// copy of it in an executable takes. The alignment is the
    /// largest power of two up to the defining section's that divides the
    /// object's offset in it.
    pub copy_layout: alloc::collections::BTreeMap<String, (u64, u64, bool)>,
    pub tls_exports: alloc::collections::BTreeSet<String>,
    pub object_sizes: alloc::collections::BTreeMap<String, (u64, u64)>,
    pub references: alloc::collections::BTreeSet<String>,
    pub protected_exports: alloc::collections::BTreeSet<String>,
    /// The AArch64 exports whose `st_other` carries
    /// `STO_AARCH64_VARIANT_PCS`.
    pub variant_pcs_exports: alloc::collections::BTreeSet<String>,
}

/// Read [`DynamicImage`] from a little-endian ELF image of either class.
pub fn read_dynamic_image(bytes: &[u8]) -> Result<DynamicImage, C5Error> {
    let class = bytes.get(4).copied().and_then(ElfClass::from_ei_class);
    let elf32 = class == Some(ElfClass::Elf32);
    let ehdr: Elf64Ehdr = if elf32 {
        read_struct::<Elf32Ehdr>(bytes, 0)?.into()
    } else {
        read_struct(bytes, 0)?
    };
    let read_cstr = |off: usize| -> String {
        let start = off.min(bytes.len());
        let mut end = start;
        while end < bytes.len() && bytes[end] != 0 {
            end += 1;
        }
        String::from_utf8_lossy(&bytes[start..end]).into_owned()
    };
    let shdr = |i: usize| -> Result<Elf64Shdr, C5Error> {
        let at = ehdr.e_shoff as usize + i * ehdr.e_shentsize as usize;
        if elf32 {
            Ok(read_struct::<Elf32Shdr>(bytes, at)?.into())
        } else {
            read_struct(bytes, at)
        }
    };
    let sym_at = |at: usize| -> Result<Elf64Sym, C5Error> {
        if elf32 {
            Ok(read_struct::<Elf32Sym>(bytes, at)?.into())
        } else {
            read_struct(bytes, at)
        }
    };
    let mut image = DynamicImage {
        machine: ehdr.e_machine,
        ..DynamicImage::default()
    };
    // A definition at a non-default version, `name@VER`, satisfies only a
    // reference naming that version (GNU ld); the links reading this
    // resolve unversioned references.
    let versym = (0..ehdr.e_shnum as usize)
        .filter_map(|i| shdr(i).ok())
        .find(|sh| sh.sh_type == SHT_GNU_VERSYM);
    let hidden = |j: usize| {
        let at = versym.map(|v| (v.sh_offset as usize + 2 * j, v.sh_size as usize / 2));
        let entry = at
            .filter(|&(_, n)| j < n)
            .and_then(|(at, _)| bytes.get(at..at + 2));
        entry.is_some_and(|b| u16::from_le_bytes([b[0], b[1]]) & VERSYM_HIDDEN != 0)
    };
    for i in 0..ehdr.e_shnum as usize {
        let sh = shdr(i)?;
        if sh.sh_type == SHT_DYNSYM {
            let strtab = shdr(sh.sh_link as usize)?;
            let entsize = sh.sh_entsize as usize;
            if entsize == 0 {
                continue;
            }
            for j in 0..(sh.sh_size as usize / entsize) {
                let sym = sym_at(sh.sh_offset as usize + j * entsize)?;
                // STB_LOCAL (0) has no external linkage. Of the STB_GLOBAL
                // (1) / STB_WEAK (2) / STB_GNU_UNIQUE (10) entries, SHN_UNDEF
                // (0) is a reference and the rest are definitions.
                let bind = sym.st_info >> 4;
                if !matches!(bind, 1 | 2 | 10) {
                    continue;
                }
                let name = read_cstr(strtab.sh_offset as usize + sym.st_name as usize);
                if name.is_empty() {
                    continue;
                }
                if sym.st_shndx == 0 {
                    image.references.insert(name);
                    continue;
                }
                if hidden(j) {
                    continue;
                }
                if sym.st_other & 3 == STV_PROTECTED {
                    image.protected_exports.insert(name.clone());
                }
                if ehdr.e_machine == EM_AARCH64 && sym.st_other & STO_AARCH64_VARIANT_PCS != 0 {
                    image.variant_pcs_exports.insert(name.clone());
                }
                // STT_OBJECT (1) is a data object; a reference to it must
                // reach the object's address, not a PLT stub. A copy of it
                // takes the alignment GNU ld gives one: the defining
                // section's, lowered until the object's offset in it is a
                // multiple; with no section, what its address keeps.
                match sym.st_info & 0xf {
                    STT_OBJECT => {
                        let mut align = (1u64 << sym.st_value.trailing_zeros().min(4)).max(1);
                        if let Ok(home) = shdr(sym.st_shndx as usize) {
                            let index = sym.st_shndx as usize;
                            if let Some((code, text)) =
                                section_align_fault(index, home.sh_addralign)
                            {
                                return Err(link_err(code, MODULE, &text));
                            }
                            let off = sym.st_value.wrapping_sub(home.sh_addr);
                            align = home.sh_addralign.max(1);
                            while off % align != 0 {
                                align /= 2;
                            }
                            let readonly = home.sh_flags & SHF_WRITE == 0;
                            (image.copy_layout)
                                .insert(name.clone(), (sym.st_size, align, readonly));
                        }
                        image
                            .object_sizes
                            .insert(name.clone(), (sym.st_size, align));
                        image.data_exports.insert(name.clone());
                    }
                    STT_TLS => {
                        image.tls_exports.insert(name.clone());
                    }
                    STT_FUNC | STT_GNU_IFUNC => {
                        image.function_exports.insert(name.clone());
                    }
                    _ => {}
                }
                image.exports.insert(name);
            }
        } else if sh.sh_type == SHT_DYNAMIC {
            let strtab = shdr(sh.sh_link as usize)?;
            let entsize = match (sh.sh_entsize, elf32) {
                (0, true) => core::mem::size_of::<Elf32Dyn>(),
                (0, false) => core::mem::size_of::<Elf64Dyn>(),
                (n, _) => n as usize,
            };
            for j in 0..(sh.sh_size as usize / entsize) {
                let at = sh.sh_offset as usize + j * entsize;
                let (tag, val) = if elf32 {
                    let d: Elf32Dyn = read_struct(bytes, at)?;
                    (d.d_tag as i64, d.d_val as u64)
                } else {
                    let d: Elf64Dyn = read_struct(bytes, at)?;
                    (d.d_tag, d.d_val)
                };
                if tag == 0 {
                    break; // DT_NULL terminates the array
                }
                if tag == DT_SONAME as i64 {
                    image.soname = read_cstr(strtab.sh_offset as usize + val as usize);
                }
            }
        }
    }
    Ok(image)
}

/// The architecture an ELF `e_machine` names.
fn elf_machine(e_machine: u16) -> Result<NativeMachine, C5Error> {
    match e_machine {
        EM_X86_64 => Ok(NativeMachine::X86_64),
        EM_AARCH64 => Ok(NativeMachine::Aarch64),
        other => Err(link_err(
            Code::UNSUPPORTED,
            MODULE,
            &format!(
                "ELF e_machine {other} is not one of EM_X86_64 ({EM_X86_64}) / EM_AARCH64 ({EM_AARCH64})",
            ),
        )),
    }
}

/// Which architecture's relocations the object uses. Drives the
/// reloc-type interpretation in [`NativeReloc::rtype`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeMachine {
    X86_64,
    Aarch64,
}

/// Name a relocation type the way `readelf -r` prints it, for
/// diagnostics about an object the linker cannot handle.
pub(crate) fn reloc_desc(machine: NativeMachine, rtype: u32) -> String {
    use crate::badc_codegen::elf_reloc_types::{aarch64_reloc_desc, x86_64_reloc_desc};
    match machine {
        NativeMachine::X86_64 => x86_64_reloc_desc(rtype),
        NativeMachine::Aarch64 => aarch64_reloc_desc(rtype),
    }
}

/// [`reloc_desc`] selected by the ELF `e_machine` number, for the script
/// engine, whose machine set spans i386 as well.
pub(crate) fn elf_reloc_desc(em_machine: u16, rtype: u32) -> String {
    use crate::badc_codegen::elf_reloc_types::{
        aarch64_reloc_desc, i386_reloc_desc, x86_64_reloc_desc,
    };
    match em_machine {
        EM_386 => i386_reloc_desc(rtype),
        EM_AARCH64 => aarch64_reloc_desc(rtype),
        _ => x86_64_reloc_desc(rtype),
    }
}

/// Byte width of the plain little-endian field a relocation reads and
/// writes, selected by the ELF `e_machine` number. `None` when the
/// type has no such field, which is what an `SHT_REL` entry needs to
/// recover its addend from.
pub(crate) fn elf_reloc_field_width(em_machine: u16, rtype: u32) -> Option<u32> {
    use crate::badc_codegen::elf_reloc_types::{
        aarch64_field_width, i386_field_width, x86_64_field_width,
    };
    match em_machine {
        EM_386 => i386_field_width(rtype),
        EM_AARCH64 => aarch64_field_width(rtype),
        _ => x86_64_field_width(rtype),
    }
}

/// The addend an `SHT_REL` entry keeps in the field it relocates,
/// sign-extended from the field's width.
pub(crate) fn implicit_addend(field: &[u8]) -> i64 {
    match field.len() {
        1 => field[0] as i8 as i64,
        2 => i16::from_le_bytes([field[0], field[1]]) as i64,
        4 => i32::from_le_bytes([field[0], field[1], field[2], field[3]]) as i64,
        8 => i64::from_le_bytes(field.try_into().unwrap()),
        _ => 0,
    }
}

/// Where a relocation entry came from. Held by a [`RelocSite`] so a
/// diagnostic can name the containing object and the input section;
/// the section lookup runs only when a diagnostic is formatted.
#[derive(Clone, Copy)]
pub(crate) struct RelocOrigin<'a> {
    /// [`NativeObject::source`] of the containing input. Empty for
    /// content the link has already merged, which has no single origin.
    pub source: &'a str,
    /// [`NativeObject::sections`] of the containing input, empty when
    /// the origin names its section directly.
    pub sections: &'a [InputSection],
    /// Family blob the site's offset is measured in, for the section
    /// lookup. `None` when `label` already names the section.
    family: Option<SectionFamily>,
    /// Section name to print when no input section covers the offset.
    label: &'a str,
}

impl<'a> RelocOrigin<'a> {
    /// Origin of a relocation applying to `family` within `obj`.
    pub(crate) fn in_object(obj: &'a NativeObject, family: SectionFamily) -> Self {
        Self::in_input(&obj.source, &obj.sections, family)
    }

    /// As [`Self::in_object`], for a caller holding the input's origin
    /// label and section list separately.
    pub(crate) fn in_input(
        source: &'a str,
        sections: &'a [InputSection],
        family: SectionFamily,
    ) -> Self {
        RelocOrigin {
            source,
            sections,
            family: Some(family),
            label: family_name(family),
        }
    }

    /// Origin of a relocation applying to a named section of `obj`
    /// that the family classification does not name, such as a DWARF
    /// section the parse keeps outside the image families.
    pub(crate) fn in_object_section(obj: &'a NativeObject, section: &'a str) -> Self {
        Self::in_named_section(&obj.source, section)
    }

    /// Origin of a relocation the caller has already located to an
    /// input and a section by name.
    pub(crate) fn in_named_section(source: &'a str, section: &'a str) -> Self {
        RelocOrigin {
            source,
            sections: &[],
            family: None,
            label: section,
        }
    }

    /// Origin of a relocation applying to a merged stream, which has
    /// no single input to name.
    pub(crate) fn merged(section: &'a str) -> Self {
        RelocOrigin {
            source: "",
            sections: &[],
            family: None,
            label: section,
        }
    }

    /// The name a diagnostic gives `sym`: its own, or for a section
    /// symbol, which has none, its input section's.
    pub(crate) fn symbol_name<'s>(&self, sym: &'s NativeSymbol) -> &'s str
    where
        'a: 's,
    {
        if !sym.name.is_empty() || sym.kind != STT_SECTION {
            return &sym.name;
        }
        let families: &[SectionFamily] = match sym.section {
            NativeSymSection::Text => &[SectionFamily::Text],
            NativeSymSection::RoData => &[SectionFamily::RoData],
            NativeSymSection::RelRo => &[SectionFamily::RelRo],
            NativeSymSection::Data => &[SectionFamily::Data],
            NativeSymSection::Bss => &[SectionFamily::Bss],
            NativeSymSection::Tls => &[SectionFamily::Tdata, SectionFamily::Tbss],
            _ => &[],
        };
        // A section symbol's value is its section's offset in the family
        // blob; an empty section may share that offset with the next one.
        self.sections
            .iter()
            .filter(|s| families.contains(&s.family) && s.offset == sym.value)
            .max_by_key(|s| s.size)
            .map_or(&sym.name, |s| s.name.as_str())
    }

    pub(crate) fn at(
        &self,
        machine: NativeMachine,
        rtype: u32,
        symbol: &'a str,
        offset: u64,
    ) -> RelocSite<'a> {
        RelocSite {
            origin: *self,
            machine,
            rtype,
            symbol,
            offset,
        }
    }
}

/// Placeholder family name for an origin that names no input section.
fn family_name(family: SectionFamily) -> &'static str {
    match family {
        SectionFamily::Text => ".text",
        SectionFamily::RoData => ".rodata",
        SectionFamily::RelRo => ".data.rel.ro",
        SectionFamily::Data => ".data",
        SectionFamily::Bss => ".bss",
        SectionFamily::Tdata => ".tdata",
        SectionFamily::Tbss => ".tbss",
        SectionFamily::Discard => "<section>",
    }
}

/// One relocation entry, located for a diagnostic. Every place that
/// declines a relocation reports through this so the wording, the ABI
/// name and the located-at fields are the same wherever the refusal
/// comes from.
pub(crate) struct RelocSite<'a> {
    pub origin: RelocOrigin<'a>,
    pub machine: NativeMachine,
    pub rtype: u32,
    /// Referenced symbol, or a stand-in when the entry names a section.
    pub symbol: &'a str,
    /// Offset within the origin's family blob.
    pub offset: u64,
}

impl RelocSite<'_> {
    /// `<object>(<section>+<offset>)`, a site's location in a diagnostic.
    pub(crate) fn locate(&self) -> String {
        let obj = if self.origin.source.is_empty() {
            "<merged image>"
        } else {
            self.origin.source
        };
        let sec = self
            .origin
            .sections
            .iter()
            .find(|s| {
                Some(s.family) == self.origin.family
                    && self.offset >= s.offset
                    && self.offset < s.offset + s.size.max(1)
            })
            .map_or(self.origin.label, |s| s.name.as_str());
        locate_reloc(obj, sec, self.offset)
    }

    /// An input carrying a relocation form the linker has no patcher
    /// for is unsupported input, not a broken invariant.
    pub(crate) fn unsupported(&self) -> C5Error {
        self.located(&format!(
            "unsupported {} against symbol `{}`",
            reloc_desc(self.machine, self.rtype),
            self.symbol,
        ))
    }

    /// A thread-local access the link rewrites to `model` whose bytes are
    /// not the sequence its ABI states; `expected` names what they had to be.
    pub(crate) fn tls_sequence(&self, model: &str, expected: &str) -> C5Error {
        self.located(&format!(
            "cannot rewrite {} against symbol `{}` to {model}: the site is not {expected}",
            reloc_desc(self.machine, self.rtype),
            self.symbol,
        ))
    }

    /// A thread-local of shared library `soname` reached by an access the
    /// link cannot direct to where the loader places that library's block.
    pub(crate) fn library_thread_local(&self, soname: &str, why: &str) -> C5Error {
        self.located(&format!(
            "{} against symbol `{}`, a thread-local of shared library `{soname}`: {why}",
            reloc_desc(self.machine, self.rtype),
            self.symbol,
        ))
    }

    /// A thread-local form naming an offset from the thread pointer or
    /// into the executable's block, which a shared object does not know.
    pub(crate) fn tls_in_shared_object(&self) -> C5Error {
        self.located(&format!(
            "{} against symbol `{}` cannot be used when making a shared object; recompile \
             with -fPIC",
            reloc_desc(self.machine, self.rtype),
            self.symbol,
        ))
    }

    /// An absolute relocation in an image the loader places at an
    /// address of its choosing. See [`absolute_in_pie_body`].
    pub(crate) fn absolute_in_pie(&self, shared: bool) -> C5Error {
        C5Error::hard(
            Code::RELOCATION,
            absolute_in_pie_body(
                &self.locate(),
                &reloc_desc(self.machine, self.rtype),
                self.symbol,
                shared,
            ),
        )
    }

    /// A reference to a definition the loader may preempt that reaches it
    /// through neither the GOT nor the PLT. See [`preemptible_in_shared_body`].
    pub(crate) fn preempted_in_shared(&self) -> C5Error {
        C5Error::hard(
            Code::RELOCATION,
            preemptible_in_shared_body(
                &self.locate(),
                &reloc_desc(self.machine, self.rtype),
                self.symbol,
            ),
        )
    }

    /// A resolved value the relocation's field cannot hold: a link error
    /// rather than a truncation, since a silently narrowed address is a
    /// miscompile.
    pub(crate) fn truncated(&self, value: i64) -> C5Error {
        self.located(&format!(
            "relocation truncated to fit: {} against symbol `{}` ({value:#x})",
            reloc_desc(self.machine, self.rtype),
            self.symbol,
        ))
    }

    /// A resolved value whose alignment the relocation's field cannot
    /// represent, e.g. an odd displacement in a word-scaled immediate.
    pub(crate) fn misaligned(&self, value: i64, scale: u32) -> C5Error {
        self.located(&format!(
            "misaligned relocation: {} against symbol `{}` resolves to {value:#x}, not a \
             multiple of {scale}",
            reloc_desc(self.machine, self.rtype),
            self.symbol,
        ))
    }

    /// `<location>: <msg>` under the unsupported-input prefix.
    fn located(&self, msg: &str) -> C5Error {
        C5Error::hard(Code::RELOCATION, format!("{}: {msg}", self.locate()))
    }
}

/// `<object>(<section>+<offset>)`, a site's location in a diagnostic.
pub(crate) fn locate_reloc(source: &str, section: &str, offset: u64) -> String {
    let obj = if source.is_empty() {
        "<merged image>"
    } else {
        source
    };
    format!("{obj}({section}+{offset:#x})")
}

/// Refusal for an absolute relocation in an image the loader places at
/// an address of its choosing: the load-time forms (`R_*_RELATIVE`,
/// Mach-O's rebase opcodes) write an address-width word, so a narrower
/// field has no dynamic form to carry it. The refusal names the output
/// kind. Both link engines report through
/// this; the body carries no diagnostic prefix, since the script engine
/// collects several and wraps them once.
/// The refusal of a PIE's PC-relative field naming an undefined weak
/// symbol, which resolves to 0 and so lies a load address away.
pub(crate) fn weak_pc_in_pie_body(location: &str, reloc: &str, symbol: &str) -> String {
    format!(
        "{location}: {reloc} against undefined symbol `{symbol}` can not be used when making a \
         position-independent executable: the symbol resolves to 0, which the field reaches only \
         at the link address; recompile with -fPIE"
    )
}

/// The refusal of an absolute field narrower than an address naming a
/// symbol a shared library defines, which the loader alone places.
pub(crate) fn narrow_import_body(location: &str, reloc: &str, symbol: &str, kind: &str) -> String {
    format!(
        "{location}: {reloc} against symbol `{symbol}` can not be used when making {kind}: \
         the field cannot hold the address the loader binds the symbol to; recompile with -fPIE"
    )
}

pub(crate) fn absolute_in_pie_body(
    location: &str,
    reloc: &str,
    symbol: &str,
    shared: bool,
) -> String {
    let kind = if shared {
        "a shared object"
    } else {
        "a position-independent executable"
    };
    format!(
        "{location}: {reloc} against symbol `{symbol}` can not be used when making {kind}: \
         the reference needs an absolute address, which no load address supplies"
    )
}

/// Refusal for a field no dynamic relocation fills against a definition
/// the loader may preempt: the reference would keep the image's own
/// definition.
pub(crate) fn preemptible_in_shared_body(location: &str, reloc: &str, symbol: &str) -> String {
    format!(
        "{location}: {reloc} against symbol `{symbol}` can not be used when making a shared \
         object: the symbol may bind externally, and the reference reaches it through neither \
         the GOT nor the PLT; recompile with -fPIC"
    )
}

/// The names a `.note.badc` body lists as data a unit reaches through a
/// symbol (record 12). A body that does not parse lists none.
pub(crate) fn badc_note_extern_data(body: &[u8]) -> Vec<String> {
    BadcNote::parse(body).map_or_else(|_| Vec::new(), |n| n.extern_data_names)
}

/// Which section a symbol's value lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSymSection {
    Text,
    /// Allocatable, non-writable, non-executable payload (`.rodata*`
    /// and any other read-only allocatable section). Kept apart from
    /// `Data` so the image writers can place it on a read-only page.
    RoData,
    /// Read-only payload a relocation targets (`.data.rel.ro*`, a
    /// relocated `.rodata`). Kept apart from `RoData` so the merged
    /// image can map it writable for the loader's fixups and
    /// re-protect it read-only under `PT_GNU_RELRO`.
    RelRo,
    Data,
    Bss,
    /// `SHN_UNDEF` -- the unit references the symbol but doesn't
    /// define it. The linker resolves these against another
    /// unit's defined entry (or against a libc binding).
    Undef,
    /// `SHN_ABS` -- absolute symbol, typically the file symbol.
    /// The linker doesn't relocate these.
    Abs,
    /// The merged image's global offset table. No input symbol carries
    /// it: the linker gives it to `_GLOBAL_OFFSET_TABLE_`, whose
    /// address the image writer decides, and a reference to it parks
    /// until the writer commits the GOT's placement.
    Got,
    /// PE `__ImageBase`, which the writer places.
    ImageBase,
    /// `SHN_COMMON` -- C99 6.9.2 tentative definition. The
    /// symbol carries a size (`NativeSymbol::size`) and a
    /// requested byte alignment (`NativeSymbol::value`); the
    /// linker coalesces multi-unit definitions of the same name
    /// into a single `.bss`-resident slot with the largest size
    /// and strictest alignment.
    Common,
    /// `_Thread_local` storage in `.tdata` (initialized) or
    /// `.tbss` (zero-init). The merged image needs a PT_TLS
    /// segment and TPOFF / TLSGD relocs at call sites; the
    /// native linker fails fast on Tls references until that
    /// lowering lands.
    Tls,
    /// `STT_SECTION` symbol pointing at the unit's `.debug_info`
    /// section, which `.debug_aranges` and the name indexes address.
    DebugInfo,
    /// `STT_SECTION` symbol pointing at the unit's `.debug_abbrev`
    /// section. Used by `.rela.debug_info` entries for the CU
    /// header's `debug_abbrev_offset`; the linker rebases the
    /// reloc's addend by the unit's merged `.debug_abbrev` base.
    DebugAbbrev,
    /// `STT_SECTION` symbol pointing at the unit's `.debug_line`
    /// section. Used by `.rela.debug_info` for `DW_AT_stmt_list`
    /// and by `.rela.debug_line` for any cross-line-table
    /// references.
    DebugLine,
    /// `STT_SECTION` symbol pointing at the unit's `.debug_str`
    /// section. `.rela.debug_info` references it through
    /// `DW_FORM_strp` (4-byte offset into `.debug_str`); the
    /// linker rebases the offset by the unit's merged
    /// `.debug_str` base.
    DebugStr,
    /// `STT_SECTION` symbol pointing at the unit's
    /// [`NativeObject::debug_other`] entry of this index.
    DebugOther(u16),
}

/// One entry from the unit's `.symtab`. Section symbols (the
/// `STT_SECTION` LOCAL entries the writer emits) are dropped
/// during parse -- they're an internal convenience for the
/// reloc encoder and the merged linker rebuilds them on the
/// output side.
#[derive(Debug, Clone)]
pub struct NativeSymbol {
    pub name: String,
    pub section: NativeSymSection,
    /// Byte offset within the section. For UNDEF / ABS this is
    /// the raw `st_value` the writer stored.
    pub value: u64,
    /// `st_size`. Zero when the writer didn't size the symbol.
    pub size: u64,
    /// `STB_LOCAL` / `STB_GLOBAL` (`st_info >> 4`).
    pub binding: u8,
    /// `STT_NOTYPE` / `STT_OBJECT` / `STT_FUNC` etc. (`st_info & 0xf`).
    pub kind: u8,
    /// `STV_DEFAULT` (0) / `STV_INTERNAL` (1) / `STV_HIDDEN` (2) /
    /// `STV_PROTECTED` (3) -- `st_other & 0x3`. Anything but
    /// `STV_DEFAULT` keeps the definition out of the image's dynamic
    /// symbol table.
    pub visibility: u8,
    /// Index in [`NativeObject::sections`] of the section defining the
    /// symbol; `None` for one no input section holds.
    pub input_section: Option<u32>,
}

impl NativeSymbol {
    /// What a constructor-table entry `addend` past the symbol runs, or
    /// `None` where that is no function.
    pub fn init_target(&self, addend: i64) -> Option<InitTarget> {
        let named = !self.name.is_empty() && addend == 0;
        match (self.reference_section(), self.section) {
            (NativeSymSection::Undef, _) if named => Some(InitTarget::Named(self.name.clone())),
            (_, NativeSymSection::Text) => {
                Some(InitTarget::Text(self.value.wrapping_add_signed(addend)))
            }
            _ => None,
        }
    }

    /// The section a relocation resolves through: an `STB_WEAK` definition
    /// yields to a strong one elsewhere, so it goes through the merged table.
    pub fn reference_section(&self) -> NativeSymSection {
        if self.binding == 2 {
            NativeSymSection::Undef
        } else {
            self.section
        }
    }
}

/// One entry from the unit's `.rela.text`. Patched by the
/// linker once each unit's final base offsets are known.
#[derive(Debug, Clone, Copy)]
pub struct NativeReloc {
    /// Byte offset within `.text` of the location to patch.
    pub offset: u64,
    /// Index into `NativeObject::symbols` of the symbol to
    /// resolve against. `0` is the conventional null symbol --
    /// section-symbol relocations index past the file symbol +
    /// any global symbols, into the local section symbols the
    /// writer recorded; this reader collapses section symbols
    /// into the `section_sym_kind` field so the linker doesn't
    /// have to round-trip them.
    pub sym_idx: usize,
    /// ELF reloc type (`R_X86_64_PLT32`, `R_AARCH64_CALL26`,
    /// ...). Interpreted per [`NativeObject::machine`].
    pub rtype: u32,
    /// Signed addend the reloc adds to the resolved symbol
    /// value before patching.
    pub addend: i64,
}

/// The startup table a constructor-table section's entries join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitTable {
    /// `.init_array[.NNNNN]` / `.ctors`: lower priority first, `None` last.
    Init(Option<u32>),
    /// `.fini_array[.NNNNN]` / `.dtors`, run in reverse.
    Fini(Option<u32>),
    /// The C runtime's `.CRT$X<t><suffix>`, holding `<t><suffix>`: every
    /// unit's entries are ordered by it, as link.exe orders a grouped
    /// section's contributions, and each table runs forward.
    Crt(String),
}

/// One constructor-table entry parsed from an object: the function it
/// runs, which the linker places in the merged image, ordering entries by
/// their table.
#[derive(Debug, Clone)]
pub struct NativeInitFunc {
    pub table: InitTable,
    pub target: InitTarget,
    /// The COMDAT group the entry's table section is a member of, as an
    /// index into [`NativeObject::comdats`]: a displaced group's entries
    /// go with it.
    pub comdat: Option<u32>,
}

/// The function a constructor-table entry runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitTarget {
    /// A byte offset within this unit's merged `.text`.
    Text(u64),
    /// A function the link resolves by name: another unit's, or a weak one,
    /// which another unit's replaces.
    Named(String),
}

/// Target of a TLS access fixup (`NT_BADC_ELF_TPOFF`). The linker
/// resolves it to a byte offset in the merged TLS block (Linux x86_64 /
/// aarch64 and the Windows/aarch64 TEB path; see `link_native_objects`).
#[derive(Debug, Clone)]
pub enum ElfTpoffTarget {
    /// Same-unit `_Thread_local`: this unit's base in the merged block
    /// plus this byte offset within the unit's own block.
    Local(u64),
    /// Cross-unit `extern _Thread_local`: the named symbol's offset in
    /// the merged TLS symbol table.
    Extern(String),
}

/// One family-classified input section: its name as spelled in the
/// object and its extent within this object's merged family blob.
/// The linker rebases `offset` by the object's per-family base so a
/// link map can attribute every output byte range to the input
/// section that produced it.
#[derive(Debug, Clone)]
pub struct InputSection {
    pub name: String,
    pub family: SectionFamily,
    /// Byte offset within this object's family blob ([`NativeObject::text`],
    /// [`NativeObject::rodata`], [`NativeObject::data`], the bss space,
    /// or the TLS block).
    pub offset: u64,
    pub size: u64,
    /// `sh_addralign`, needed where the linker re-places the section
    /// away from the offset its family blob gave it.
    pub align: u64,
    /// The size of each mergeable constant (`SHF_MERGE`, a Mach-O literal
    /// section type): 1 for NUL-terminated strings, else 4, 8, or 16.
    pub literals: Option<u8>,
}

/// link.exe's `/EXPORT:name=target`: `name` exports `target`, a definition
/// of the image or, when it holds a dot, the forwarder `dll.export`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportAlias {
    pub name: String,
    pub target: String,
    /// `,DATA`: the import library takes `name` as a data import.
    pub data: bool,
}

pub use crate::badc_codegen::ExportForm;

/// Result of parsing one native ELF ET_REL object.
#[derive(Debug, Clone)]
pub struct NativeObject {
    /// Origin label for diagnostics and the link map: the input path,
    /// or `lib.a(member.o)` for an archive member. Set by the caller
    /// after parse; empty when unset.
    pub source: String,
    /// The notes of the references the compiled program leaves undefined.
    pub undefined_notes: alloc::collections::BTreeMap<String, String>,
    /// Family-classified input sections in placement order.
    pub sections: Vec<InputSection>,
    /// Sections the parser drops (`Discard` family content), as
    /// `(name, sh_size)`. Symbol / string / relocation tables are
    /// metadata consumed by the parse, not dropped content.
    pub discarded: Vec<(String, u64)>,
    /// The object's `.note.GNU-stack` is executable: it asks for an
    /// executable stack.
    pub exec_stack: bool,
    pub machine: NativeMachine,
    pub text: Vec<u8>,
    /// Largest sh_addralign among the text-family sections, at least 16.
    /// The linker aligns this object's base in the merged `.text` to it
    /// and the image writers keep the merged stream's base alignment.
    pub text_align: usize,
    /// Concatenated bytes from every read-only allocatable section
    /// (`.rodata*` and the flag-classified equivalents). Kept apart
    /// from `data` so the merged image can place it read-only.
    pub rodata: Vec<u8>,
    /// Largest sh_addralign among the rodata-family sections.
    pub rodata_align: usize,
    /// Concatenated bytes from every relro-family section
    /// (`.data.rel.ro*`, relocated read-only sections). The merged
    /// image maps these writable for the loader's fixups and
    /// re-protects them under `PT_GNU_RELRO`.
    pub relro: Vec<u8>,
    /// Largest sh_addralign among the relro-family sections.
    pub relro_align: usize,
    pub data: Vec<u8>,
    /// Largest sh_addralign among the data-family sections. The linker
    /// aligns this object's base in the merged `.data` to it and the
    /// image writers keep the merged stream's base alignment.
    pub data_align: usize,
    /// Size of the `.bss` section in bytes. The reader doesn't
    /// allocate bytes for it (the writer doesn't either --
    /// `SHT_NOBITS` records size but no file content).
    pub bss_size: usize,
    /// Largest sh_addralign among the bss-family sections. The linker
    /// aligns this object's base in the merged `.bss` to it.
    pub bss_align: usize,
    /// Concatenated bytes from every `.tdata*` section
    /// (initialized TLS storage). Empty for objects without
    /// `_Thread_local` data.
    pub tls_data: Vec<u8>,
    /// Sum of every `.tbss*` section's size (zero-init TLS).
    pub tls_bss_size: usize,
    /// Largest sh_addralign among the tdata- and tbss-family sections.
    /// The linker aligns this object's base in the merged TLS block to
    /// it and raises the block's own alignment to it.
    pub tls_align: usize,
    pub symbols: Vec<NativeSymbol>,
    pub text_relocs: Vec<NativeReloc>,
    /// Relocations whose slot lives in this unit's relro blob;
    /// `offset` indexes [`Self::relro`]. Same entry shapes as
    /// [`Self::data_relocs`].
    pub relro_relocs: Vec<NativeReloc>,
    /// `.rela.data` entries (`R_X86_64_64` / `R_AARCH64_ABS64`)
    /// the writer emitted for pointer-to-global initializers.
    /// Linker resolves each to `data_vaddr + target.value`,
    /// patching the 8-byte slot at `offset` in the merged
    /// `.data`.
    pub data_relocs: Vec<NativeReloc>,
    /// `.rela.tdata` entries -- the same absolute-address relocation as
    /// [`Self::data_relocs`], with `offset` indexing [`Self::tls_data`],
    /// the `_Thread_local` initialization template.
    pub tls_relocs: Vec<NativeReloc>,
    /// `.init_array` / `.fini_array` entries, each a constructor /
    /// destructor pointer resolved to this unit's `.text` offset. The
    /// linker collects these across units, orders them by priority, and
    /// materializes the merged init/fini arrays the startup runtime
    /// walks. Empty for objects declaring no such functions.
    pub init_funcs: Vec<NativeInitFunc>,
    /// Dylib load paths the writer copied out of the unit's
    /// `#pragma dylib` declarations (`.note.badc` /
    /// `NT_BADC_DYLIBS`). Each entry is the verbatim path the
    /// final-image writer drops into DT_NEEDED / LC_LOAD_DYLIB /
    /// IMAGE_IMPORT_DESCRIPTOR. Empty when the unit reaches for
    /// no external libraries; the linker preserves insertion
    /// order across units and dedupes on full path.
    pub dylibs: Vec<String>,
    /// Per-import dylib routing (`NT_BADC_BINDING_MAP`). Each
    /// entry maps an import name to the index of its dylib in
    /// `dylibs`. The final-image writer reads this so a PE
    /// linking `printf` (ucrtbase) and `GetCurrentProcess`
    /// (kernel32) routes each IAT entry to the right loader
    /// table. The linker merges across units and remaps the
    /// dylib_index to the merged `dylibs` order.
    pub import_dylib_map: Vec<(String, u32)>,
    /// `(import, local name)` per function import whose binding names it
    /// otherwise (`NT_BADC_BINDING_LOCAL`).
    pub import_locals: Vec<(String, String)>,
    /// Source-declared export names (`NT_BADC_EXPORTS`), one per
    /// `#pragma export(<name>)`. Each names a defined symbol in this
    /// object. The final-image writer promotes them to the export
    /// table when emitting a shared library; the linker takes the
    /// union across units.
    pub exports: Vec<String>,
    /// `/EXPORT:name=target` from `.drectve` or `#pragma comment(linker)`.
    pub export_aliases: Vec<ExportAlias>,
    /// `/INCLUDE:` names, which a PE image must define.
    pub includes: Vec<String>,
    /// Win64 `_tls_index` fixup offsets (`NT_BADC_TLS_INDEX`), each a
    /// byte offset into this object's `.text`. The PE writer patches
    /// each with the `_tls_index` slot address. Empty on non-Windows
    /// objects and Windows objects without `_Thread_local` access.
    pub tls_index_fixups: Vec<usize>,
    /// Mach-O TLV descriptor offsets (`NT_BADC_MACHO_TLV_DESC`), one
    /// `offset_in_block` per `_Thread_local` variable. The Mach-O
    /// writer materializes a `__thread_vars` descriptor for each.
    pub macho_tlv_descriptors: Vec<u64>,
    /// Mach-O TLV fixups (`NT_BADC_MACHO_TLV_FIXUP`, or a Mach-O
    /// object's `ARM64_RELOC_TLVP_LOAD_*`), indexing `macho_tlv_descriptors`.
    pub(crate) macho_tlv_fixups: Vec<crate::badc_codegen::MachoTlvFixup>,
    /// Defined `_Thread_local` symbols (`NT_BADC_TLS_SYM`), each
    /// `(name, offset, size)`: the variable's byte offset inside this
    /// unit's TLS block. The linker builds the merged TLS symbol table
    /// from these to resolve cross-unit extern accesses.
    pub tls_symbols: Vec<(String, u64, u64)>,
    /// Symbol-keyed TLV descriptors (`NT_BADC_MACHO_TLV_DESC_SYM`), each
    /// `(descriptor_index, name)`: the `macho_tlv_descriptors` entry
    /// whose offset the linker fills from the referenced extern
    /// `_Thread_local` variable's offset in the merged TLS block.
    pub macho_tlv_descriptor_syms: Vec<(usize, String)>,
    /// TLS access fixups (`NT_BADC_ELF_TPOFF`), each a `(text_offset,
    /// target)`: the byte offset of the access's immediate field in this
    /// unit's `.text` and the access target. The linker patches the
    /// immediate (x86_64 `sub` imm32 / aarch64 `add` imm12) with the
    /// variable's offset against the merged TLS block.
    pub elf_tpoff_fixups: Vec<(u64, ElfTpoffTarget)>,
    /// Data-import copy relocations (`NT_BADC_COPY_RELOC`), each
    /// `(local_name, host_symbol)` from `#pragma binding(data ...)`.
    /// The final-image writer binds the local data symbol to the
    /// host's data object with an `R_*_COPY` relocation.
    pub copy_relocs: Vec<(String, String)>,
    /// Post-prologue anchors (`NT_BADC_PROLOGUE_END`), each
    /// `(entry_offset, post_prologue_offset)` in this unit's `.text`.
    /// The merge pass rebases them into `MergedNative::prologue_ends`,
    /// where the merged-image frame writer reads the prologue extent.
    pub prologue_ends: Vec<(u64, u64)>,
    /// Functions that return ahead of their frame (`NT_BADC_EARLY_RETURN`),
    /// each `(entry, frame path, early return)` offsets in this unit's `.text`.
    pub early_returns: Vec<(u64, u64, u64)>,
    /// `__try` scope-table rows (`NT_BADC_SEH_SCOPE`), offsets in this
    /// unit's `.text`.
    pub seh_rows: Vec<SehRowAt<u64>>,
    /// Each function's prologue unwind steps (`NT_BADC_UNWIND`), by its
    /// entry offset in this unit's `.text`.
    pub(crate) unwind: Vec<(u64, crate::badc_codegen::UnwindSteps)>,
    /// Names this unit defines `STB_GNU_UNIQUE`: the link resolves them as
    /// global definitions and states the binding in its symbol tables.
    pub unique: Vec<String>,
    /// Names this unit materializes the address of through an undefined
    /// symbol (`NT_BADC_EXTERN_DATA`) -- extern data, and an extern
    /// function whose address is taken, which shares that lowering.
    /// Undefined references are all typed `STT_NOTYPE`, so the linker
    /// reads from here whether a site the relocation kind does not
    /// classify binds a slot rather than a call stub. A branch is
    /// classified by its kind and never consults this.
    pub extern_data_names: Vec<String>,
    /// `(name, alternate)`: an undefined `name` resolves to `alternate`, from
    /// a COFF weak external or a `/alternatename:` directive.
    pub alternate_names: Vec<(String, String)>,
    /// The names of the alternates that are COFF weak externals of the
    /// alias kind (`IMAGE_WEAK_EXTERN_SEARCH_ALIAS`): link.exe pulls an
    /// archive member carrying one for its name, as it does a definition.
    pub weak_aliases: Vec<String>,
    /// COFF COMDAT groups; one group per key keeps its definitions.
    pub comdats: Vec<Comdat>,
    /// A COFF object's `/DEFAULTLIB:` libraries, searched after the inputs.
    pub default_libs: Vec<String>,
    /// A COFF object's `/FAILIFMISMATCH:key=value` pairs: every input of a
    /// link that names a key gives it one value.
    pub mismatch_keys: Vec<(String, String)>,
    /// A COFF object's `/merge:from=to` options.
    pub section_merges: Vec<(String, String)>,
    /// A cvtres object's resources, as compiled resource file records.
    pub resources: Vec<u8>,
    /// The `/EXPORT:` options naming an ordinal, `NONAME` or `PRIVATE`.
    pub export_forms: Vec<ExportForm>,
    /// Standard DWARF 4 sections the `-c` writer emits.
    /// Address-bearing slots inside are placeholders paired with
    /// entries in `debug_info_relocs` / `debug_line_relocs`; the
    /// linker rebases each via the matching ELF reloc.
    pub debug_info: Vec<u8>,
    pub debug_abbrev: Vec<u8>,
    pub debug_line: Vec<u8>,
    /// `.debug_str` -- NUL-terminated strings the `.debug_info`
    /// references through `DW_FORM_strp`. The producer emits one
    /// entry per unique CU / file / function name; the linker
    /// concatenates per unit and rebases the matching
    /// `.rela.debug_info` slot via [`Self::debug_info_relocs`].
    pub debug_str: Vec<u8>,
    /// `.rela.debug_info` and `.rela.debug_line` entries. Each
    /// reloc records the byte offset inside its section, the
    /// target section symbol (`.text` / `.debug_line` /
    /// `.debug_abbrev` / `.debug_str`), the addend, and the
    /// reloc kind (4-byte vs 8-byte slot).
    pub debug_info_relocs: Vec<NativeReloc>,
    pub debug_line_relocs: Vec<NativeReloc>,
    /// Every other `.debug_*` section -- DWARF 5's `.debug_line_str`,
    /// `.debug_rnglists`, `.debug_loclists`, `.debug_str_offsets`,
    /// `.debug_addr` and the rest -- with its relocations.
    pub debug_other: Vec<DebugInput>,
    /// A Mach-O object's `__LD,__compact_unwind` and `__TEXT,__eh_frame`.
    pub compact_unwind: Vec<CompactUnwindEntry>,
    pub eh_frame: Option<EhFrameInput>,
    /// A COFF object's `.pdata` entries, which replace the writer's.
    pub pe_unwind: Vec<PeUnwindEntry>,
    /// A COFF object compiled for Control Flow Guard (`@feat.00` bit 11):
    /// the symbols its `.gfids$y` sections list as the functions whose
    /// address it takes, by index into [`Self::symbols`]. `None` for any
    /// other object, whose references are read from its relocations.
    pub guard_fids: Option<Vec<usize>>,
}

impl NativeObject {
    /// An object of no content for `machine`, which a caller fills in.
    pub fn empty(machine: NativeMachine) -> NativeObject {
        NativeObject {
            unique: Default::default(),
            source: String::new(),
            sections: Vec::new(),
            discarded: Vec::new(),
            exec_stack: false,
            undefined_notes: Default::default(),
            text_align: 16,
            rodata: Vec::new(),
            rodata_align: 8,
            relro: Vec::new(),
            relro_align: 1,
            relro_relocs: Vec::new(),
            machine,
            text: Vec::new(),
            data: Vec::new(),
            data_align: 1,
            bss_size: 0,
            bss_align: 1,
            tls_data: Vec::new(),
            tls_relocs: Vec::new(),
            tls_bss_size: 0,
            tls_align: 1,
            symbols: Vec::new(),
            text_relocs: Vec::new(),
            data_relocs: Vec::new(),
            init_funcs: Vec::new(),
            dylibs: Vec::new(),
            import_dylib_map: Vec::new(),
            import_locals: Vec::new(),
            exports: Vec::new(),
            tls_index_fixups: Vec::new(),
            macho_tlv_descriptors: Vec::new(),
            macho_tlv_fixups: Vec::new(),
            tls_symbols: Vec::new(),
            macho_tlv_descriptor_syms: Vec::new(),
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
            compact_unwind: Vec::new(),
            eh_frame: None,
            pe_unwind: Vec::new(),
            guard_fids: None,
        }
    }

    /// Drop the `.debug_*` sections, as a unit compiled without `-g` has none.
    pub fn drop_debug_info(&mut self) {
        self.debug_info.clear();
        self.debug_abbrev.clear();
        self.debug_line.clear();
        self.debug_str.clear();
        self.debug_info_relocs.clear();
        self.debug_line_relocs.clear();
        self.debug_other.clear();
    }
}

/// A `.pdata` `RUNTIME_FUNCTION` (PE/COFF specification 5.5); `end` is x86-64's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeUnwindEntry {
    pub begin: SymRef,
    pub end: Option<SymRef>,
    pub data: PeUnwindData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeUnwindData {
    /// The `UNWIND_INFO` / `.xdata` record the entry names.
    Info(SymRef),
    /// An arm64 entry's packed unwind word.
    Packed(u32),
}

/// A COFF COMDAT group (PE/COFF specification 5.5.6).
#[derive(Debug, Clone)]
pub struct Comdat {
    /// The leader: the external symbol the COMDAT section defines first.
    pub key: String,
    /// `IMAGE_COMDAT_SELECT_*`.
    pub selection: u8,
    /// The leader section's size and its checksum.
    pub size: u64,
    pub checksum: u32,
    /// Indices in [`NativeObject::sections`], associative ones included.
    pub sections: Vec<u32>,
}

/// A symbol of the unit, by index, and an addend.
pub type SymRef = (usize, i64);

/// One `__LD,__compact_unwind` entry: a function by its offset in the
/// unit's text, its arm64 encoding, its personality routine and its LSDA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactUnwindEntry {
    pub text_offset: u64,
    pub encoding: u32,
    pub personality: Option<SymRef>,
    pub lsda: Option<SymRef>,
}

/// A Mach-O input's `__eh_frame`: the bytes, each field holding its
/// distance to `target` (with `got`, to a slot holding its address), and
/// each FDE's offset; the field 8 bytes in names its function.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EhFrameInput {
    pub bytes: Vec<u8>,
    pub fields: Vec<EhFrameInputField>,
    pub fdes: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EhFrameInputField {
    pub offset: u32,
    pub width: u8,
    pub target: SymRef,
    pub got: bool,
}

/// One `.debug_*` section outside the four `NativeObject` names.
#[derive(Debug, Clone, Default)]
pub struct DebugInput {
    pub name: String,
    pub bytes: Vec<u8>,
    /// `SHF_STRINGS`: NUL-terminated strings, merged by content.
    pub strings: bool,
    pub relocs: Vec<NativeReloc>,
}

/// True when `bytes` starts with the ELF magic. Cheap
/// pre-check; the full parse below validates that the rest of
/// the header matches the ET_REL shape the writer produces.
pub fn is_elf_object(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && &bytes[0..4] == b"\x7fELF"
}

/// True when `bytes` is a relocatable object in a format the linker
/// reads: ELF `ET_REL`, Mach-O `MH_OBJECT`, COFF, or WebAssembly `linking` v2.
pub fn is_native_object(bytes: &[u8]) -> bool {
    let is_wasm = {
        #[cfg(feature = "target-wasm")]
        {
            super::wasm_object::is_wasm_object(bytes)
        }
        #[cfg(not(feature = "target-wasm"))]
        {
            false
        }
    };
    (is_elf_object(bytes) && bytes.get(16..18) == Some(&ET_REL.to_le_bytes()))
        || super::mach_o_object::is_mach_o_object(bytes)
        || super::coff_object::is_coff_object(bytes)
        || is_wasm
}

/// Parse a relocatable object of any format the linker reads,
/// dispatching on the leading magic.
pub fn parse_native_object(bytes: &[u8]) -> Result<NativeObject, C5Error> {
    parse_object_on(bytes, None)
}

/// [`parse_native_object`] for a link on `machine`, which a
/// machine-independent COFF object takes.
pub fn parse_native_object_for(
    bytes: &[u8],
    machine: NativeMachine,
) -> Result<NativeObject, C5Error> {
    parse_object_on(bytes, Some(machine))
}

fn parse_object_on(bytes: &[u8], link: Option<NativeMachine>) -> Result<NativeObject, C5Error> {
    if super::mach_o_object::is_mach_o_object(bytes) {
        super::mach_o_object::parse_native_mach_o(bytes)
    } else if super::coff_object::is_coff_object(bytes) {
        super::coff_object::parse_native_coff(bytes, link)
    } else {
        parse_native_elf(bytes)
    }
}

/// Container format of a blob, by leading magic; `None` when nothing
/// matches. Reports what an input is when the linker cannot read it.
/// Mach-O has 32- and 64-bit magics in both byte orders plus the
/// fat/universal header; a PE/COFF object carries only the COFF
/// `Machine` word, an image the `MZ` stub.
pub fn detect_binary_format(bytes: &[u8]) -> Option<BinaryFormat> {
    if bytes.len() < 4 {
        return None;
    }
    if &bytes[0..4] == b"\x7fELF" {
        return Some(BinaryFormat::Elf);
    }
    if &bytes[0..4] == b"\x00asm" {
        return Some(BinaryFormat::Wasm);
    }
    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    match magic {
        0xFEED_FACE | 0xFEED_FACF | 0xCEFA_EDFE | 0xCFFA_EDFE | 0xCAFE_BABE | 0xBEBA_FECA => {
            return Some(BinaryFormat::MachO);
        }
        _ => {}
    }
    if &bytes[0..2] == b"MZ" {
        return Some(BinaryFormat::Pe);
    }
    match u16::from_le_bytes([bytes[0], bytes[1]]) {
        0x8664 | 0xAA64 | 0x014C => Some(BinaryFormat::Pe),
        _ => None,
    }
}

/// Parse a native ELF64 ET_REL object. Returns
/// [`NativeObject`] on success; surfaces a clear error message
/// on every shape divergence (truncated bytes, wrong machine,
/// missing `.text`, etc.).
pub fn parse_native_elf(bytes: &[u8]) -> Result<NativeObject, C5Error> {
    let (machine, elf, shstrtab_bytes) = read_elf_headers(bytes)?;
    let shdrs = &elf.headers;
    let roles = classify_sections(shdrs, shstrtab_bytes)?;
    if roles.symtab.is_none() {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "ELF object has no `.symtab` section",
        ));
    }
    let blobs = concat_families(bytes, shdrs, &roles)?;
    let (sections, record_of) =
        input_section_records(shdrs, shstrtab_bytes, roles.tdata.len(), &blobs)?;
    let (symbols, unique, shndx_map) = decode_symbols(&elf, &blobs, &roles, &record_of);
    let relocs = decode_relocs(&elf, &roles.rela_sections, &shndx_map)?;
    let mut note = match roles.badc_note {
        Some(i) => BadcNote::parse(section_slice(bytes, &shdrs[i])?)?,
        None => BadcNote::default(),
    };
    note.place_code_rows(&sections);
    // A function's steps keyed by its symbol start at its definition.
    for (name, steps) in core::mem::take(&mut note.symbol_unwind) {
        let at = (symbols.iter())
            .find(|s| s.name == name && s.section == NativeSymSection::Text)
            .map(|s| s.value);
        match at {
            Some(at) => note.unwind.push((at, steps)),
            None => {
                return Err(C5Error::hard(
                    Code::MALFORMED_INPUT,
                    format!("unwind steps for `{name}`, which the object defines in no code"),
                ));
            }
        }
    }
    let mut default_libs = Vec::new();
    for &i in &roles.deplibs {
        default_libs.extend(nul_separated(section_slice(bytes, &shdrs[i])?));
    }
    let debug = debug_sections(bytes, shdrs, shstrtab_bytes, &roles, symbols.len())?;
    let (comdats, comdat_of) =
        elf_comdats(bytes, shdrs, &roles.groups, &symbols, &sections, &record_of)?;
    let init_funcs = decode_init_arrays(
        bytes,
        &elf,
        &roles.init_array_sections,
        &symbols,
        &comdat_of,
    )?;
    let mut directives = super::coff_object::Directives::default();
    for text in &note.linker_directives {
        super::coff_object::parse_directives(text, &mut directives)?;
    }
    let mut symbols = symbols;
    symbols.extend(directives.include_symbols());

    Ok(NativeObject {
        source: String::new(),
        sections,
        discarded: roles.discarded,
        exec_stack: roles.exec_stack,
        undefined_notes: Default::default(),
        machine,
        text: blobs.text.0,
        text_align: blobs.text.1,
        rodata: blobs.rodata.0,
        rodata_align: blobs.rodata.1,
        relro: blobs.relro.0,
        relro_align: blobs.relro.1,
        data: blobs.data.0,
        data_align: blobs.data.1,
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
        init_funcs,
        dylibs: note.dylibs,
        import_dylib_map: note.import_dylib_map,
        import_locals: note.import_locals,
        exports: note.exports.into_iter().chain(directives.exports).collect(),
        export_aliases: directives.export_aliases,
        includes: directives.includes,
        tls_index_fixups: note.tls_index_fixups,
        macho_tlv_descriptors: note.macho_tlv_descriptors,
        tls_symbols: note.tls_symbols,
        macho_tlv_descriptor_syms: note.macho_tlv_descriptor_syms,
        elf_tpoff_fixups: note.elf_tpoff_fixups,
        macho_tlv_fixups: note.macho_tlv_fixups,
        copy_relocs: note.copy_relocs,
        prologue_ends: note.prologue_ends,
        early_returns: note.early_returns,
        seh_rows: note.seh_rows,
        unwind: note.unwind,
        unique,
        extern_data_names: note.extern_data_names,
        alternate_names: directives.alternate_names,
        weak_aliases: Vec::new(),
        comdats,
        default_libs: default_libs
            .into_iter()
            .chain(directives.default_libs)
            .collect(),
        mismatch_keys: directives.mismatch_keys,
        section_merges: directives.section_merges,
        resources: Vec::new(),
        export_forms: directives.export_forms,
        debug_info: debug.info,
        debug_abbrev: debug.abbrev,
        debug_line: debug.line,
        debug_str: debug.str,
        debug_info_relocs: debug.info_relocs,
        debug_line_relocs: debug.line_relocs,
        debug_other: debug.other,
        compact_unwind: Vec::new(),
        eh_frame: None,
        pe_unwind: Vec::new(),
        guard_fids: None,
    })
}

/// The file header checks, the machine, every section header and the
/// section name table. The reader is section-name driven, so header
/// order does not matter past this point.
fn read_elf_headers(
    bytes: &[u8],
) -> Result<(NativeMachine, super::elf_rel::ElfRel, &[u8]), C5Error> {
    // The native link takes the ELF64 little-endian objects it writes; the
    // shared reader checks the rest.
    if bytes.len() >= 6 && &bytes[0..4] == b"\x7fELF" {
        if bytes[4] != ELF_CLASS_64 {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "ELF object is not 64-bit (ELFCLASS64 expected)",
            ));
        }
        if bytes[5] != ELF_DATA_LSB {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "ELF object is not little-endian (ELFDATA2LSB expected)",
            ));
        }
    }
    let mut o = super::elf_rel::read("", bytes)?;
    let machine = elf_machine(o.machine)?;
    // The x86-64 psABI types unwind tables SHT_X86_64_UNWIND, which clang
    // gives `.eh_frame`; the link reads it as SHT_PROGBITS.
    if machine == NativeMachine::X86_64 {
        for sh in (o.headers.iter_mut()).filter(|sh| sh.sh_type == SHT_X86_64_UNWIND) {
            sh.sh_type = SHT_PROGBITS;
        }
    }
    let shstrtab_bytes = section_slice(bytes, &o.headers[o.shstrndx as usize])?;
    Ok((machine, o, shstrtab_bytes))
}

/// What each section header contributes, decided by name and flags.
/// The family lists hold section indices in placement order: a section
/// [`grouped_by_name`] sorts to the end of its family, behind the
/// [`is_init_fini`] ones in the text family, so the blob splits into a
/// prefix the linker appends whole and a suffix it regroups by name across
/// units.
struct SectionRoles {
    text: Vec<usize>,
    rodata: Vec<usize>,
    relro: Vec<usize>,
    data: Vec<usize>,
    bss: Vec<usize>,
    tdata: Vec<usize>,
    tbss: Vec<usize>,
    symtab: Option<usize>,
    /// `.rela.<section>` sections whose target joined a merged family.
    rela_sections: Vec<usize>,
    badc_note: Option<usize>,
    /// `.deplibs` sections: the libraries `#pragma comment(lib, ...)` names.
    deplibs: Vec<usize>,
    /// `SHT_GROUP` sections.
    groups: Vec<usize>,
    debug_info: Option<usize>,
    debug_abbrev: Option<usize>,
    debug_line: Option<usize>,
    debug_str: Option<usize>,
    rela_debug_info: Option<usize>,
    rela_debug_line: Option<usize>,
    /// Every other `.debug_*` section, in section order.
    debug_other: Vec<usize>,
    /// The constructor-table sections and the table each feeds.
    init_array_sections: Vec<(usize, InitTable)>,
    /// Dropped content, for the link map's "Discarded input sections"
    /// report.
    discarded: Vec<(String, u64)>,
    /// `.note.GNU-stack` is executable.
    exec_stack: bool,
}

fn classify_sections(shdrs: &[Elf64Shdr], shstrtab_bytes: &[u8]) -> Result<SectionRoles, C5Error> {
    let mut roles = SectionRoles {
        text: Vec::new(),
        rodata: Vec::new(),
        relro: Vec::new(),
        data: Vec::new(),
        bss: Vec::new(),
        tdata: Vec::new(),
        tbss: Vec::new(),
        symtab: None,
        rela_sections: Vec::new(),
        badc_note: None,
        deplibs: Vec::new(),
        groups: Vec::new(),
        debug_info: None,
        debug_abbrev: None,
        debug_line: None,
        debug_str: None,
        rela_debug_info: None,
        rela_debug_line: None,
        debug_other: Vec::new(),
        init_array_sections: Vec::new(),
        discarded: Vec::new(),
        exec_stack: false,
    };
    // Sections an `SHT_RELA` targets. `classify_section` needs this to
    // keep a relocated read-only section out of the read-only stream.
    let mut relocated_sections: alloc::collections::BTreeSet<usize> =
        alloc::collections::BTreeSet::new();
    for sh in shdrs.iter() {
        if sh.sh_type == SHT_RELA {
            relocated_sections.insert(sh.sh_info as usize);
        }
    }
    // Family per section index. Sections routed to a dedicated channel
    // keep `Discard`: they carry no merged-stream payload.
    let mut section_family: Vec<SectionFamily> = alloc::vec![SectionFamily::Discard; shdrs.len()];
    for (i, sh) in shdrs.iter().enumerate() {
        let name = strtab_str(shstrtab_bytes, sh.sh_name as usize)?;
        if name == ".note.GNU-stack" && sh.sh_flags & SHF_EXECINSTR != 0 {
            roles.exec_stack = true;
        }
        let channel = match name {
            ".symtab" => Some(&mut roles.symtab),
            ".note.badc" => Some(&mut roles.badc_note),
            ".debug_info" => Some(&mut roles.debug_info),
            ".debug_abbrev" => Some(&mut roles.debug_abbrev),
            ".debug_line" => Some(&mut roles.debug_line),
            ".debug_str" => Some(&mut roles.debug_str),
            ".rela.debug_info" => Some(&mut roles.rela_debug_info),
            ".rela.debug_line" => Some(&mut roles.rela_debug_line),
            _ => None,
        };
        if let Some(slot) = channel {
            *slot = Some(i);
            continue;
        }
        if sh.sh_type == SHT_LLVM_DEPENDENT_LIBRARIES {
            roles.deplibs.push(i);
            continue;
        }
        if sh.sh_type == SHT_GROUP {
            roles.groups.push(i);
            continue;
        }
        if name.starts_with(".debug_") && !matches!(sh.sh_type, SHT_RELA | SHT_NOBITS) {
            roles.debug_other.push(i);
            continue;
        }
        // A constructor table is read for the entries the link runs, and its
        // bytes join the relocated read-only data, where its names and the
        // references into it resolve.
        if let Some(table) = parse_init_array_section_name(name) {
            roles.init_array_sections.push((i, table));
            section_family[i] = SectionFamily::RelRo;
            roles.relro.push(i);
            continue;
        }
        let family = if sh.sh_type == SHT_RELA {
            SectionFamily::Discard
        } else {
            classify_section(
                name,
                sh.sh_type,
                sh.sh_flags,
                relocated_sections.contains(&i),
            )?
        };
        section_family[i] = family;
        match family {
            SectionFamily::Text => roles.text.push(i),
            SectionFamily::RoData => roles.rodata.push(i),
            SectionFamily::RelRo => roles.relro.push(i),
            SectionFamily::Data => roles.data.push(i),
            SectionFamily::Bss => roles.bss.push(i),
            SectionFamily::Tdata => roles.tdata.push(i),
            SectionFamily::Tbss => roles.tbss.push(i),
            SectionFamily::Discard => {
                if sh.sh_type == SHT_RELA && name.starts_with(".rela") {
                    roles.rela_sections.push(i);
                } else if !matches!(sh.sh_type, 0 | SHT_RELA | SHT_SYMTAB | SHT_STRTAB) {
                    roles.discarded.push((name.to_string(), sh.sh_size));
                }
            }
        }
    }
    // `.rela.debug_*` and `.rela.init_array*` have their own channels.
    roles.rela_sections.retain(|&i| {
        let target = shdrs[i].sh_info as usize;
        matches!(
            section_family.get(target),
            Some(
                SectionFamily::Text
                    | SectionFamily::RoData
                    | SectionFamily::RelRo
                    | SectionFamily::Data
                    | SectionFamily::Bss
                    | SectionFamily::Tdata
            )
        )
    });
    // Stable, so every section the merge leaves in place keeps its order.
    for list in [
        &mut roles.rodata,
        &mut roles.relro,
        &mut roles.data,
        &mut roles.bss,
    ] {
        list.sort_by_key(|&i| {
            strtab_str(shstrtab_bytes, shdrs[i].sh_name as usize)
                .map(grouped_by_name)
                .unwrap_or(false)
        });
    }
    roles.text.sort_by_key(|&i| {
        strtab_str(shstrtab_bytes, shdrs[i].sh_name as usize)
            .map(|n| (grouped_by_name(n), is_init_fini(n)))
            .unwrap_or_default()
    });
    Ok(roles)
}

/// Every family's concatenated bytes. `base_per_shndx[k] = (i, base)`
/// means a symbol originally at `shndx = i` with `st_value = v` lands
/// at `base + v` in the merged blob. Empty merged sections are allowed
/// -- a translation unit with no functions and no globals is rare but
/// valid.
struct FamilyBlobs {
    text: ConcatStream,
    rodata: ConcatStream,
    relro: ConcatStream,
    data: ConcatStream,
    bss_size: usize,
    bss_align: usize,
    bss_bases: Vec<(usize, u64)>,
    /// `.tdata*` file bytes; `.tbss*` contributes sizes only, past the
    /// `.tdata` extent, since `.tbss` symbol values are measured
    /// against the start of the TLS image.
    tls_data: Vec<u8>,
    tls_bss_size: usize,
    tls_align: usize,
    /// `.tdata*` entries first, then `.tbss*`.
    tls_bases: Vec<(usize, u64)>,
}

fn concat_families(
    bytes: &[u8],
    shdrs: &[Elf64Shdr],
    roles: &SectionRoles,
) -> Result<FamilyBlobs, C5Error> {
    let mut text_bytes: Vec<u8> = Vec::new();
    let mut text_align: usize = 16;
    let mut text_base_per_shndx: Vec<(usize, u64)> = Vec::with_capacity(roles.text.len());
    for &sh_i in &roles.text {
        let sh = &shdrs[sh_i];
        if sh.sh_type == SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "text-family section at index {sh_i} has sh_type SHT_NOBITS (must hold file bytes)",
                ),
            ));
        }
        // Pad to the section's alignment (at least instruction
        // alignment): the `.text` tail carries an odd-length version
        // marker, so a following named text section would otherwise
        // land misaligned.
        let align = (sh.sh_addralign.max(4)) as usize;
        text_align = text_align.max(align);
        let padded = text_bytes.len().div_ceil(align) * align;
        text_bytes.resize(padded, 0);
        let base = text_bytes.len() as u64;
        text_base_per_shndx.push((sh_i, base));
        text_bytes.extend_from_slice(section_slice(bytes, sh)?);
    }
    // Both file-backed data streams concatenate the same way; only the
    // merged blob and alignment the bytes join differ. Honoring
    // `sh_addralign` matters for e.g. `.rodata.cst16`, which carries 16
    // for SSE constants.
    let concat_progbits = |indices: &[usize], what: &str| -> Result<ConcatStream, C5Error> {
        let mut out: Vec<u8> = Vec::new();
        let mut out_align: usize = 1;
        let mut base_per_shndx: Vec<(usize, u64)> = Vec::with_capacity(indices.len());
        for &sh_i in indices {
            let sh = &shdrs[sh_i];
            if sh.sh_type == SHT_NOBITS {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "{what}-family section at index {sh_i} has sh_type SHT_NOBITS \
                     (must hold file bytes)",
                    ),
                ));
            }
            let align = sh.sh_addralign.max(1) as usize;
            if !align.is_power_of_two() {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        "{what}-family section at index {sh_i} has non-power-of-two \
                     sh_addralign {align}",
                    ),
                ));
            }
            out_align = out_align.max(align);
            out.resize(out.len().next_multiple_of(align), 0);
            base_per_shndx.push((sh_i, out.len() as u64));
            out.extend_from_slice(section_slice(bytes, sh)?);
        }
        Ok((out, out_align, base_per_shndx))
    };
    let rodata = concat_progbits(&roles.rodata, "rodata")?;
    let relro = concat_progbits(&roles.relro, "relro")?;
    let data = concat_progbits(&roles.data, "data")?;
    let mut bss_size: usize = 0;
    let mut bss_align: usize = 1;
    let mut bss_bases: Vec<(usize, u64)> = Vec::with_capacity(roles.bss.len());
    for &sh_i in &roles.bss {
        let sh = &shdrs[sh_i];
        if sh.sh_type != SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("bss-family section at index {sh_i} is not SHT_NOBITS",),
            ));
        }
        // Same rule as the data-family loop above: honor sh_addralign
        // when concatenating and carry the maximum outward, so the
        // linker aligns this object's base in the merged `.bss`.
        let align = sh.sh_addralign.max(1) as usize;
        if !align.is_power_of_two() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "bss-family section at index {sh_i} has non-power-of-two sh_addralign {align}",
                ),
            ));
        }
        bss_align = bss_align.max(align);
        bss_size = bss_size.next_multiple_of(align);
        bss_bases.push((sh_i, bss_size as u64));
        bss_size += sh.sh_size as usize;
    }
    let mut tls_data: Vec<u8> = Vec::new();
    let mut tls_bases: Vec<(usize, u64)> = Vec::with_capacity(roles.tdata.len() + roles.tbss.len());
    let mut tls_align: usize = 1;
    for &sh_i in roles.tdata.iter().chain(&roles.tbss) {
        let align = shdrs[sh_i].sh_addralign.max(1) as usize;
        if !align.is_power_of_two() {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "tls-family section at index {sh_i} has non-power-of-two sh_addralign {align}"
                ),
            ));
        }
        tls_align = tls_align.max(align);
    }
    for &sh_i in &roles.tdata {
        let sh = &shdrs[sh_i];
        if sh.sh_type == SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(
                    "tdata-family section at index {sh_i} has sh_type SHT_NOBITS (must hold file bytes)",
                ),
            ));
        }
        let base = tls_data
            .len()
            .next_multiple_of(sh.sh_addralign.max(1) as usize);
        tls_data.resize(base, 0);
        tls_bases.push((sh_i, base as u64));
        tls_data.extend_from_slice(section_slice(bytes, sh)?);
    }
    let mut tls_end = tls_data.len();
    for &sh_i in &roles.tbss {
        let sh = &shdrs[sh_i];
        if sh.sh_type != SHT_NOBITS {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!("tbss-family section at index {sh_i} is not SHT_NOBITS",),
            ));
        }
        let base = tls_end.next_multiple_of(sh.sh_addralign.max(1) as usize);
        tls_bases.push((sh_i, base as u64));
        tls_end = base + sh.sh_size as usize;
    }
    let tls_bss_size = tls_end - tls_data.len();
    Ok(FamilyBlobs {
        text: (text_bytes, text_align, text_base_per_shndx),
        rodata,
        relro,
        data,
        bss_size,
        bss_align,
        bss_bases,
        tls_data,
        tls_bss_size,
        tls_align,
        tls_bases,
    })
}

/// The `GRP_COMDAT` groups of an object (System V gABI, "Section Groups"),
/// keyed on the signature symbol's name, or on its section's name for a
/// section symbol. The first group of each signature is kept, which is
/// COFF's `IMAGE_COMDAT_SELECT_ANY`; a group without the flag is not
/// deduplicated. With them, each section index's group.
fn elf_comdats(
    bytes: &[u8],
    shdrs: &[Elf64Shdr],
    groups: &[usize],
    symbols: &[NativeSymbol],
    sections: &[InputSection],
    record_of: &[Option<u32>],
) -> Result<(Vec<Comdat>, Vec<Option<u32>>), C5Error> {
    use crate::badc_backend::object::elf_abi::{GRP_COMDAT, STT_SECTION};
    let mut out = Vec::new();
    let mut group_of = alloc::vec![None; shdrs.len()];
    for &g in groups {
        let words: Vec<u32> = (section_slice(bytes, &shdrs[g])?.as_chunks::<4>().0.iter())
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        if words.first().is_none_or(|&flags| flags & GRP_COMDAT == 0) {
            continue;
        }
        let sig = symbols.get(shdrs[g].sh_info as usize).ok_or_else(|| {
            link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                "a section group names no signature symbol",
            )
        })?;
        let key = match sig.input_section {
            Some(s) if sig.kind == STT_SECTION => sections[s as usize].name.clone(),
            _ => sig.name.clone(),
        };
        let members: Vec<u32> = (words[1..].iter())
            .filter_map(|&m| record_of.get(m as usize).copied().flatten())
            .collect();
        for &m in &words[1..] {
            if let Some(slot) = group_of.get_mut(m as usize) {
                *slot = Some(out.len() as u32);
            }
        }
        out.push(Comdat {
            key,
            selection: super::comdat::IMAGE_COMDAT_SELECT_ANY,
            size: 0,
            checksum: 0,
            sections: members,
        });
    }
    Ok((out, group_of))
}

/// Input-section records in placement order, and each section index's.
fn input_section_records(
    shdrs: &[Elf64Shdr],
    shstrtab_bytes: &[u8],
    n_tdata: usize,
    blobs: &FamilyBlobs,
) -> Result<(Vec<InputSection>, Vec<Option<u32>>), C5Error> {
    let mut sections: Vec<InputSection> = Vec::new();
    let mut record_of = alloc::vec![None; shdrs.len()];
    for (list, family) in [
        (&blobs.text.2, SectionFamily::Text),
        (&blobs.rodata.2, SectionFamily::RoData),
        (&blobs.relro.2, SectionFamily::RelRo),
        (&blobs.data.2, SectionFamily::Data),
        (&blobs.bss_bases, SectionFamily::Bss),
    ] {
        for &(sh_i, base) in list {
            record_of[sh_i] = Some(sections.len() as u32);
            sections.push(InputSection {
                name: strtab_str(shstrtab_bytes, shdrs[sh_i].sh_name as usize)?.to_string(),
                family,
                offset: base,
                size: shdrs[sh_i].sh_size,
                align: shdrs[sh_i].sh_addralign.max(1),
                literals: elf_literals(&shdrs[sh_i]),
            });
        }
    }
    for (k, &(sh_i, base)) in blobs.tls_bases.iter().enumerate() {
        let family = if k < n_tdata {
            SectionFamily::Tdata
        } else {
            SectionFamily::Tbss
        };
        record_of[sh_i] = Some(sections.len() as u32);
        sections.push(InputSection {
            name: strtab_str(shstrtab_bytes, shdrs[sh_i].sh_name as usize)?.to_string(),
            family,
            offset: base,
            size: shdrs[sh_i].sh_size,
            align: shdrs[sh_i].sh_addralign.max(1),
            literals: None,
        });
    }
    Ok((sections, record_of))
}

/// [`InputSection::literals`] of an ELF section.
fn elf_literals(sh: &Elf64Shdr) -> Option<u8> {
    use crate::badc_backend::object::elf_abi::{SHF_MERGE, SHF_STRINGS};
    let size = match (sh.sh_flags & SHF_MERGE != 0, sh.sh_flags & SHF_STRINGS != 0) {
        (true, true) if sh.sh_entsize == 1 => 1,
        (true, false) if matches!(sh.sh_entsize, 4 | 8 | 16) => sh.sh_entsize as u8,
        _ => return None,
    };
    Some(size)
}

/// The stream the Mach-O section `seg,sect` joins by its segment, as ld64
/// places it, whichever object format carries it; a relocated read-only
/// section joins the relro stream. `None` for another segment.
pub(crate) fn mach_o_family(
    (seg, sect): (&str, &str),
    code: bool,
    zerofill: bool,
    has_relocs: bool,
) -> Option<SectionFamily> {
    let read_only = match has_relocs {
        true => SectionFamily::RelRo,
        false => SectionFamily::RoData,
    };
    Some(match seg {
        _ if code => SectionFamily::Text,
        _ if zerofill => SectionFamily::Bss,
        "__TEXT" => read_only,
        "__DATA_CONST" => SectionFamily::RelRo,
        "__DATA" if sect == "__const" => read_only,
        "__DATA" => SectionFamily::Data,
        _ => return None,
    })
}

/// Decode the symbol table, each symbol's value rebased by its
/// section's position in the family blob. STT_SECTION entries (one per
/// section the assembler kept) stay in the array because many
/// `.rela.*` entries reference them directly (with the addend carrying
/// the offset within the section); they surface with their name field
/// empty and the matching `section` kind.
fn decode_symbols(
    elf: &super::elf_rel::ElfRel,
    blobs: &FamilyBlobs,
    roles: &SectionRoles,
    record_of: &[Option<u32>],
) -> (Vec<NativeSymbol>, Vec<String>, ShndxMap) {
    let mut symbols: Vec<NativeSymbol> = Vec::with_capacity(elf.symbols.len());
    let mut unique: Vec<String> = Vec::new();
    let shndx_map = ShndxMap::build(
        elf.headers.len(),
        &[
            (&blobs.text.2, NativeSymSection::Text),
            (&blobs.rodata.2, NativeSymSection::RoData),
            (&blobs.relro.2, NativeSymSection::RelRo),
            (&blobs.data.2, NativeSymSection::Data),
            (&blobs.bss_bases, NativeSymSection::Bss),
            (&blobs.tls_bases, NativeSymSection::Tls),
        ],
        roles.debug_info,
        roles.debug_abbrev,
        roles.debug_line,
        roles.debug_str,
        &roles.debug_other,
    );
    for sym in &elf.symbols {
        // An `STB_GNU_UNIQUE` definition links as a global one.
        let binding = match sym.info >> 4 {
            10 => {
                if sym.extended || sym.shndx != SHN_UNDEF as u32 {
                    unique.push(sym.name.clone());
                }
                1
            }
            b => b,
        };
        let (section, value_offset) = shndx_map.lookup_symbol(sym.shndx, sym.extended);
        symbols.push(NativeSymbol {
            name: sym.name.clone(),
            section,
            value: sym.value + value_offset,
            size: sym.size,
            binding,
            kind: sym.info & 0xf,
            visibility: sym.other & 0x3,
            input_section: record_of.get(sym.shndx as usize).copied().flatten(),
        });
    }
    (symbols, unique, shndx_map)
}

/// The relocations of each patchable family, `r_offset` rebased by
/// the target section's position within the family blob.
#[derive(Default)]
struct FamilyRelocs {
    text: Vec<NativeReloc>,
    relro: Vec<NativeReloc>,
    data: Vec<NativeReloc>,
    tls: Vec<NativeReloc>,
}

/// Decode every `.rela.<section>` section, routing each entry by the
/// family of the section its `sh_info` names. ELF says `.rela.bss` is
/// ill-formed (BSS bytes are zero-init and carry no relocs), and a TU
/// without `.rela.text` / `.rela.data` is valid.
/// `Err` for entry `entry` of relocation section `section` when the symbol
/// it names is not one of the symbol table's `n_syms`.
fn check_reloc_sym(
    sym_idx: usize,
    n_syms: usize,
    section: usize,
    entry: usize,
) -> Result<(), C5Error> {
    if sym_idx < n_syms.max(1) {
        return Ok(());
    }
    Err(link_err(
        Code::MALFORMED_INPUT,
        MODULE,
        &format!(
            "relocation {entry} of section {section} names symbol {sym_idx}; the symbol \
             table has {n_syms} entries"
        ),
    ))
}

fn decode_relocs(
    elf: &super::elf_rel::ElfRel,
    rela_sections: &[usize],
    shndx_map: &ShndxMap,
) -> Result<FamilyRelocs, C5Error> {
    let mut relocs = FamilyRelocs::default();
    for (rela_sh_i, target_shndx, list) in &elf.relocs {
        let rela_sh_i = *rela_sh_i as usize;
        if !rela_sections.contains(&rela_sh_i) {
            continue;
        }
        if elf.headers[rela_sh_i].sh_type != SHT_RELA {
            return Err(link_err(
                Code::MALFORMED_INPUT,
                MODULE,
                &format!(".rela.* section at index {rela_sh_i} is not SHT_RELA",),
            ));
        }
        let (target_base, dest) = match shndx_map.lookup_index(*target_shndx) {
            (NativeSymSection::Text, base) => (base, &mut relocs.text),
            (NativeSymSection::RelRo, base) => (base, &mut relocs.relro),
            (NativeSymSection::Data, base) => (base, &mut relocs.data),
            // `.rela.tdata` -- an address-constant initializer of a
            // `_Thread_local` object patches the initialization template.
            (NativeSymSection::Tls, base) => (base, &mut relocs.tls),
            (other, _) => {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela.* section at index {rela_sh_i} targets section {target_shndx} \
                     ({other:?}), which carries no patchable merged bytes",
                    ),
                ));
            }
        };
        dest.extend(list.iter().map(|r| NativeReloc {
            offset: target_base + r.offset,
            sym_idx: r.sym as usize,
            rtype: r.rtype,
            addend: r.addend,
        }));
    }
    Ok(relocs)
}

/// `.init_array` / `.fini_array` entries. Each array's paired `.rela.*`
/// (found by `sh_info` == the array's index) binds every 8-byte slot to
/// a constructor / destructor function, resolved to its `.text` offset
/// within this unit; the linker rebases and orders them. Slot order (by
/// `r_offset`) is preserved so same-priority entries keep source order.
fn decode_init_arrays(
    bytes: &[u8],
    elf: &super::elf_rel::ElfRel,
    init_array_sections: &[(usize, InitTable)],
    symbols: &[NativeSymbol],
    comdat_of: &[Option<u32>],
) -> Result<Vec<NativeInitFunc>, C5Error> {
    let shdrs = &elf.headers;
    let mut init_funcs: Vec<NativeInitFunc> = Vec::new();
    for (shndx, table) in init_array_sections {
        let shndx = *shndx;
        let mut entries: Vec<(u64, InitTarget)> = Vec::new();
        for rela_sh in shdrs
            .iter()
            .filter(|s| s.sh_type == SHT_RELA && s.sh_info as usize == shndx)
        {
            if rela_sh.sh_entsize != ELF64_RELA_SIZE as u64 {
                return Err(link_err(
                    Code::MALFORMED_INPUT,
                    MODULE,
                    &format!(
                        ".rela for init/fini section {shndx} has entry size {}; expected {ELF64_RELA_SIZE}",
                        rela_sh.sh_entsize,
                    ),
                ));
            }
            let rela_bytes = section_slice(bytes, rela_sh)?;
            let n = rela_bytes.len() / ELF64_RELA_SIZE;
            for j in 0..n {
                let rela: Elf64Rela = read_struct(rela_bytes, j * ELF64_RELA_SIZE)?;
                let sym_idx = (rela.r_info >> 32) as usize;
                let sym = symbols.get(sym_idx).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        &format!(
                            "init/fini reloc references symbol {sym_idx} past the symbol table",
                        ),
                    )
                })?;
                // A global function in a COMDAT group can lose its own
                // text. Bind the slot by name to the surviving definition.
                let section = elf.symbols[sym_idx].shndx as usize;
                if sym.binding != 0
                    && !sym.name.is_empty()
                    && rela.r_addend == 0
                    && sym.section == NativeSymSection::Text
                    && comdat_of.get(section).is_some_and(Option::is_some)
                {
                    entries.push((rela.r_offset, InitTarget::Named(sym.name.clone())));
                    continue;
                }
                let target = sym.init_target(rela.r_addend).ok_or_else(|| {
                    link_err(
                        Code::MALFORMED_INPUT,
                        MODULE,
                        "init/fini array entry must name a function",
                    )
                })?;
                entries.push((rela.r_offset, target));
            }
        }
        entries.sort_by_key(|&(slot, _)| slot);
        for (_, target) in entries {
            init_funcs.push(NativeInitFunc {
                table: table.clone(),
                target,
                comdat: comdat_of.get(shndx).copied().flatten(),
            });
        }
    }
    Ok(init_funcs)
}

/// The `.note.badc` vendor note. Record types:
///   type=1 NT_BADC_DYLIBS       -- NUL-separated dylib paths.
///   type=2 NT_BADC_BINDING_MAP  -- per-import dylib routing,
///                                  encoded as (u32 LE
///                                  dylib_index, NUL import
///                                  name)+.
///   type=3 NT_BADC_EXPORTS      -- NUL-separated `#pragma export`
///                                  names.
///   type=20 NT_BADC_BINDING_LOCAL -- (NUL import, NUL local name)+ for
///                                   a binding naming another export.
///   type=4 NT_BADC_TLS_INDEX    -- u64 LE `.text` byte offsets of
///                                  Win64 `_tls_index` fixup sites.
///   type=5 NT_BADC_MACHO_TLV_DESC  -- u64 LE TLV `offset_in_block`
///                                     values, one per variable.
///   type=6 NT_BADC_MACHO_TLV_FIXUP -- (u64 offset, u64
///                                     descriptor_index) pairs, the
///                                     part patched in the top byte.
///   type=11 NT_BADC_PROLOGUE_END -- (u64 entry_offset, u64
///                                   post_prologue_offset) `.text` pairs.
///   type=12 NT_BADC_EXTERN_DATA  -- NUL-separated names this unit
///                                  references as data through an
///                                  undefined symbol.
///   type=13 NT_BADC_EARLY_RETURN -- (u64 entry_offset, u64
///                                  frame_offset, u64 return_offset)
///                                  `.text` triples.
///   type=18 NT_BADC_TEXT_CARVE   -- (u64 lo, u64 hi, u64 base, NUL
///                                  name) per code range in a named
///                                  section; types 11 to 16 give code
///                                  offsets ahead of that carve.
///   type=16 NT_BADC_UNWIND       -- (u64 entry_offset, unwind steps
///                                  record) per function.
/// Records under namesz != "badc\0" are skipped silently so future
/// vendor extensions can coexist.
#[derive(Default)]
struct BadcNote {
    dylibs: Vec<String>,
    import_dylib_map: Vec<(String, u32)>,
    import_locals: Vec<(String, String)>,
    exports: Vec<String>,
    tls_index_fixups: Vec<usize>,
    macho_tlv_descriptors: Vec<u64>,
    macho_tlv_fixups: Vec<crate::badc_codegen::MachoTlvFixup>,
    copy_relocs: Vec<(String, String)>,
    tls_symbols: Vec<(String, u64, u64)>,
    macho_tlv_descriptor_syms: Vec<(usize, String)>,
    elf_tpoff_fixups: Vec<(u64, ElfTpoffTarget)>,
    prologue_ends: Vec<(u64, u64)>,
    early_returns: Vec<(u64, u64, u64)>,
    seh_rows: Vec<SehRowAt<u64>>,
    unwind: Vec<(u64, crate::badc_codegen::UnwindSteps)>,
    text_carve: Vec<(u64, u64, u64, String)>,
    /// Unwind steps keyed by the function symbol they describe.
    symbol_unwind: Vec<(String, crate::badc_codegen::UnwindSteps)>,
    extern_data_names: Vec<String>,
    /// `#pragma comment(linker, ...)` strings, link.exe's `.drectve` options.
    linker_directives: Vec<String>,
}

impl BadcNote {
    /// Rebase the code offsets of the rows onto the unit's text blob, where
    /// `sections` placed `.text` and each carved section. An exclusive end
    /// is placed by its last byte.
    fn place_code_rows(&mut self, sections: &[InputSection]) {
        let base = |name: &str| {
            (sections.iter())
                .find(|s| s.family == SectionFamily::Text && s.name == name)
                .map_or(0, |s| s.offset)
        };
        let carve: Vec<(u64, u64, u64)> = (self.text_carve.iter())
            .map(|(lo, hi, at, name)| (*lo, *hi, base(name) + at))
            .collect();
        let text = base(".text");
        let place = |off: u64| match carve.iter().find(|r| (r.0..r.1).contains(&off)) {
            Some(&(lo, _, at)) => at + (off - lo),
            None => text + off,
        };
        let end = |off: u64| place(off.saturating_sub(1)) + u64::from(off > 0);
        for off in &mut self.tls_index_fixups {
            *off = place(*off as u64) as usize;
        }
        for fx in &mut self.macho_tlv_fixups {
            fx.offset = place(fx.offset as u64) as usize;
        }
        for (off, _) in &mut self.elf_tpoff_fixups {
            *off = place(*off);
        }
        for (entry, post) in &mut self.prologue_ends {
            (*entry, *post) = (place(*entry), place(*post));
        }
        for row in &mut self.early_returns {
            *row = (place(row.0), place(row.1), place(row.2));
        }
        for (at, target, handler) in &mut self.seh_rows {
            *at = [place(at[0]), place(at[1]), end(at[2])];
            *target = target.map(place);
            *handler = handler.map(place);
        }
        for (entry, _) in &mut self.unwind {
            *entry = place(*entry);
        }
    }
}

/// A `__try` scope-table row: the function's, the range's begin and end
/// offsets, the `__except` target's, `None` for a `__finally`, and the
/// funclet's, `None` for the constant filter `EXCEPTION_EXECUTE_HANDLER`.
pub(crate) type SehRowAt<T> = ([T; 3], Option<T>, Option<T>);

/// The NUL-separated strings of a note body; an empty run is skipped.
fn nul_separated(body: &[u8]) -> Vec<String> {
    body.split(|&b| b == 0)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect()
}

/// The little-endian u64 words of a note body, a trailing partial word
/// dropped.
fn u64_words(body: &[u8]) -> Vec<u64> {
    body.as_chunks::<8>()
        .0
        .iter()
        .map(|w| u64::from_le_bytes(*w))
        .collect()
}

/// Visit each vendor descriptor in a note section, skipping other vendors.
pub(super) fn visit_badc_records(
    body: &[u8],
    mut visit: impl FnMut(u32, usize, usize) -> Result<(), C5Error>,
) -> Result<(), C5Error> {
    let mut cur = 0usize;
    while cur + core::mem::size_of::<Elf64Nhdr>() <= body.len() {
        let nhdr: Elf64Nhdr = read_struct(body, cur)?;
        let namesz = nhdr.n_namesz as usize;
        let descsz = nhdr.n_descsz as usize;
        let ntype = nhdr.n_type;
        cur += core::mem::size_of::<Elf64Nhdr>();
        let name_end = cur.saturating_add(namesz);
        if name_end > body.len() {
            break;
        }
        let name = &body[cur..name_end];
        let name_padded = (namesz + 3) & !3;
        cur = cur.saturating_add(name_padded);
        let desc_end = cur.saturating_add(descsz);
        if desc_end > body.len() {
            break;
        }
        if name == b"badc\0" {
            visit(ntype, cur, desc_end)?;
        }
        cur = cur.saturating_add((descsz + 3) & !3);
    }
    Ok(())
}

impl BadcNote {
    fn parse(body: &[u8]) -> Result<BadcNote, C5Error> {
        let mut note = BadcNote::default();
        visit_badc_records(body, |ty, start, end| note.record(ty, body, start, end))?;
        Ok(note)
    }

    /// One record's descriptor, `body[cur..desc_end]`.
    fn record(
        &mut self,
        ntype: u32,
        body: &[u8],
        cur: usize,
        desc_end: usize,
    ) -> Result<(), C5Error> {
        let desc = &body[cur..desc_end];
        match ntype {
            1 => self.dylibs.extend(nul_separated(desc)),
            2 => {
                let mut bm_cur = cur;
                while bm_cur + 4 <= desc_end {
                    let idx = u32::from_le_bytes(body[bm_cur..bm_cur + 4].try_into().unwrap());
                    bm_cur += 4;
                    let name_start = bm_cur;
                    let Some(nul_pos) = body[bm_cur..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let name_end = name_start + nul_pos;
                    let imp_name =
                        String::from_utf8_lossy(&body[name_start..name_end]).into_owned();
                    bm_cur = name_end + 1;
                    self.import_dylib_map.push((imp_name, idx));
                }
            }
            3 => self.exports.extend(nul_separated(desc)),
            20 => {
                let names = nul_separated(desc);
                let pairs = names.as_chunks::<2>().0.iter();
                self.import_locals
                    .extend(pairs.map(|[n, l]| (n.clone(), l.clone())));
            }
            4 => self
                .tls_index_fixups
                .extend(u64_words(desc).into_iter().map(|off| off as usize)),
            5 => self.macho_tlv_descriptors.extend(u64_words(desc)),
            6 => {
                let mut tc = cur;
                while tc + 16 <= desc_end {
                    let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                    let words = [word(tc), word(tc + 8)];
                    let fixup = crate::badc_codegen::MachoTlvFixup::from_note_words(words)
                        .ok_or_else(|| {
                            link_err(
                                Code::MALFORMED_INPUT,
                                MODULE,
                                &format!("a TLV fixup note names part {}", words[1] >> 56),
                            )
                        })?;
                    self.macho_tlv_fixups.push(fixup);
                    tc += 16;
                }
            }
            7 => {
                let mut c = cur;
                while c < desc_end {
                    let Some(p1) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let local = String::from_utf8_lossy(&body[c..c + p1]).into_owned();
                    c += p1 + 1;
                    let Some(p2) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let host = String::from_utf8_lossy(&body[c..c + p2]).into_owned();
                    c += p2 + 1;
                    self.copy_relocs.push((local, host));
                }
            }
            8 => {
                let mut c = cur;
                while c + 16 <= desc_end {
                    let off = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let size = u64::from_le_bytes(body[c + 8..c + 16].try_into().unwrap());
                    c += 16;
                    let Some(p) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let nm = String::from_utf8_lossy(&body[c..c + p]).into_owned();
                    c += p + 1;
                    self.tls_symbols.push((nm, off, size));
                }
            }
            9 => {
                let mut c = cur;
                while c + 8 <= desc_end {
                    let idx = u64::from_le_bytes(body[c..c + 8].try_into().unwrap()) as usize;
                    c += 8;
                    let Some(p) = body[c..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let nm = String::from_utf8_lossy(&body[c..c + p]).into_owned();
                    c += p + 1;
                    self.macho_tlv_descriptor_syms.push((idx, nm));
                }
            }
            10 => {
                let mut c = cur;
                while c + 9 <= desc_end {
                    let text_off = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let kind = body[c + 8];
                    c += 9;
                    let target = if kind == 0 {
                        if c + 8 > desc_end {
                            break;
                        }
                        let off = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                        c += 8;
                        ElfTpoffTarget::Local(off)
                    } else {
                        let Some(p) = body[c..desc_end].iter().position(|&b| b == 0) else {
                            break;
                        };
                        let nm = String::from_utf8_lossy(&body[c..c + p]).into_owned();
                        c += p + 1;
                        ElfTpoffTarget::Extern(nm)
                    };
                    self.elf_tpoff_fixups.push((text_off, target));
                }
            }
            11 => {
                let mut c = cur;
                while c + 16 <= desc_end {
                    let entry = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let post = u64::from_le_bytes(body[c + 8..c + 16].try_into().unwrap());
                    self.prologue_ends.push((entry, post));
                    c += 16;
                }
            }
            12 => self.extern_data_names.extend(nul_separated(desc)),
            13 => {
                let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                let mut c = cur;
                while c + 24 <= desc_end {
                    self.early_returns
                        .push((word(c), word(c + 8), word(c + 16)));
                    c += 24;
                }
            }
            // Rows without a filter field, all EXCEPTION_EXECUTE_HANDLER;
            // then rows with one.
            14 | 15 => {
                let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                let size = if ntype == 14 { 32 } else { 40 };
                let mut c = cur;
                let some =
                    |w: u64| (w != crate::badc_backend::object::elf_reloc::SEH_NONE).then_some(w);
                while c + size <= desc_end {
                    let at = [word(c), word(c + 8), word(c + 16)];
                    let handler = (ntype == 15).then(|| word(c + 32)).and_then(some);
                    self.seh_rows.push((at, some(word(c + 24)), handler));
                    c += size;
                }
            }
            17 => self.linker_directives.extend(nul_separated(desc)),
            19 => {
                let mut c = cur;
                while let Some(n) = body[c..desc_end].iter().position(|&b| b == 0) {
                    let name = String::from_utf8_lossy(&body[c..c + n]).into_owned();
                    let Some((steps, len)) =
                        crate::badc_codegen::UnwindSteps::decode(&body[c + n + 1..desc_end])
                    else {
                        break;
                    };
                    self.symbol_unwind.push((name, steps));
                    c += n + 1 + len;
                }
            }
            18 => {
                let word = |at: usize| u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                let mut c = cur;
                while c + 24 < desc_end {
                    let Some(n) = body[c + 24..desc_end].iter().position(|&b| b == 0) else {
                        break;
                    };
                    let name = String::from_utf8_lossy(&body[c + 24..c + 24 + n]).into_owned();
                    self.text_carve
                        .push((word(c), word(c + 8), word(c + 16), name));
                    c += 24 + n + 1;
                }
            }
            16 => {
                let mut c = cur;
                while c + 8 <= desc_end {
                    let entry = u64::from_le_bytes(body[c..c + 8].try_into().unwrap());
                    let Some((steps, len)) =
                        crate::badc_codegen::UnwindSteps::decode(&body[c + 8..desc_end])
                    else {
                        break;
                    };
                    self.unwind.push((entry, steps));
                    c += 8 + len;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// The DWARF sections, copied verbatim; the linker concatenates
/// per-unit blobs and rebases addresses through the matching
/// `.rela.debug_*` relocations. Empty when the producer emitted none.
#[derive(Default)]
struct DebugSections {
    info: Vec<u8>,
    abbrev: Vec<u8>,
    line: Vec<u8>,
    str: Vec<u8>,
    info_relocs: Vec<NativeReloc>,
    line_relocs: Vec<NativeReloc>,
    other: Vec<DebugInput>,
}

fn debug_sections(
    bytes: &[u8],
    shdrs: &[Elf64Shdr],
    shstrtab_bytes: &[u8],
    roles: &SectionRoles,
    n_syms: usize,
) -> Result<DebugSections, C5Error> {
    let copy = |idx: Option<usize>| -> Result<Vec<u8>, C5Error> {
        match idx {
            Some(i) => Ok(section_slice(bytes, &shdrs[i])?.to_vec()),
            None => Ok(Vec::new()),
        }
    };
    let relocs = |idx: Option<usize>| -> Result<Vec<NativeReloc>, C5Error> {
        match idx {
            Some(i) => parse_rela(bytes, &shdrs[i], i, n_syms),
            None => Ok(Vec::new()),
        }
    };
    use crate::badc_backend::object::elf_abi::SHF_STRINGS;
    let mut other = Vec::with_capacity(roles.debug_other.len());
    for &i in &roles.debug_other {
        let rela = shdrs
            .iter()
            .position(|sh| sh.sh_type == SHT_RELA && sh.sh_info as usize == i);
        other.push(DebugInput {
            name: strtab_str(shstrtab_bytes, shdrs[i].sh_name as usize)?.to_string(),
            bytes: copy(Some(i))?,
            strings: shdrs[i].sh_flags & SHF_STRINGS != 0,
            relocs: relocs(rela)?,
        });
    }
    Ok(DebugSections {
        info: copy(roles.debug_info)?,
        abbrev: copy(roles.debug_abbrev)?,
        line: copy(roles.debug_line)?,
        str: copy(roles.debug_str)?,
        info_relocs: relocs(roles.rela_debug_info)?,
        line_relocs: relocs(roles.rela_debug_line)?,
        other,
    })
}
/// Parse a `.rela.<target>` section body into a list of
/// [`NativeReloc`] entries. The section header carries the
/// section the rela entries apply to (`sh_info`); the parser
/// returns the entries opaque -- the caller routes them by the
/// section context. Used for `.rela.debug_info` /
/// `.rela.debug_line` so the linker can rebase address slots
/// inside the DWARF byte streams without growing a parallel
/// `text_relocs` / `data_relocs` pair per section.
fn parse_rela(
    bytes: &[u8],
    sh: &Elf64Shdr,
    section: usize,
    n_syms: usize,
) -> Result<Vec<NativeReloc>, C5Error> {
    if sh.sh_size == 0 {
        return Ok(Vec::new());
    }
    let body = section_slice(bytes, sh)?;
    let entsize = ELF64_RELA_SIZE;
    if !body.len().is_multiple_of(entsize) {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                ".rela section size {} is not a multiple of {}",
                body.len(),
                entsize,
            ),
        ));
    }
    let count = body.len() / entsize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let rela: Elf64Rela = read_struct(body, i * entsize)?;
        // ELF64 `r_info` packs the symbol index in the high 32 bits and
        // the relocation type in the low 32 (ELF64_R_SYM / _R_TYPE).
        check_reloc_sym((rela.r_info >> 32) as usize, n_syms, section, i)?;
        out.push(NativeReloc {
            offset: rela.r_offset,
            sym_idx: (rela.r_info >> 32) as usize,
            rtype: (rela.r_info & 0xffff_ffff) as u32,
            addend: rela.r_addend,
        });
    }
    Ok(out)
}

pub(crate) fn section_slice<'a>(bytes: &'a [u8], sh: &Elf64Shdr) -> Result<&'a [u8], C5Error> {
    if sh.sh_type == SHT_NOBITS {
        return Ok(&[]);
    }
    let off = sh.sh_offset as usize;
    let size = sh.sh_size as usize;
    // sh_offset / sh_size are attacker-controlled u64s; a crafted pair
    // whose sum wraps would pass a plain `off + size > len` check and then
    // panic on the slice bound. Compute the end with checked arithmetic.
    if off.checked_add(size).is_none_or(|end| end > bytes.len()) {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "section runs past end of file (offset 0x{off:x} + size 0x{size:x} > len {})",
                bytes.len(),
            ),
        ));
    }
    Ok(&bytes[off..off + size])
}

pub(crate) fn strtab_str(strtab: &[u8], off: usize) -> Result<&str, C5Error> {
    if off >= strtab.len() {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!(
                "string offset 0x{off:x} past end of strtab (len {})",
                strtab.len(),
            ),
        ));
    }
    let end = strtab[off..].iter().position(|&b| b == 0).ok_or_else(|| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            "strtab string is not NUL-terminated",
        )
    })?;
    core::str::from_utf8(&strtab[off..off + end]).map_err(|e| {
        link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("strtab string is not UTF-8: {e}"),
        )
    })
}

/// Dense `shndx -> (merged section kind, rebase offset)` table. The
/// offset is what a symbol's `st_value` needs so it lands at the
/// right position inside the merged section; the base maps cover
/// every section in a family (the unqualified `.text` / `.rodata` /
/// `.data` / `.bss` sit at base 0 by construction).
///
/// One entry per section index, so a symbol lookup is an index rather
/// than a scan of four tables. `None` marks a section that carries no
/// merged payload -- its symbols surface as UNDEF, the same treatment
/// a genuinely undefined reference gets.
struct ShndxMap {
    entries: Vec<Option<(NativeSymSection, u64)>>,
}

impl ShndxMap {
    fn build(
        n_sections: usize,
        families: &[(&[(usize, u64)], NativeSymSection)],
        debug_info_idx: Option<usize>,
        debug_abbrev_idx: Option<usize>,
        debug_line_idx: Option<usize>,
        debug_str_idx: Option<usize>,
        debug_other: &[usize],
    ) -> Self {
        let mut entries = alloc::vec![None; n_sections];
        for (bases, kind) in families {
            for &(idx, base) in *bases {
                if idx < entries.len() {
                    entries[idx] = Some((*kind, base));
                }
            }
        }
        for (idx, kind) in [
            (debug_info_idx, NativeSymSection::DebugInfo),
            (debug_abbrev_idx, NativeSymSection::DebugAbbrev),
            (debug_line_idx, NativeSymSection::DebugLine),
            (debug_str_idx, NativeSymSection::DebugStr),
        ] {
            if let Some(i) = idx.filter(|&i| i < entries.len()) {
                entries[i] = Some((kind, 0));
            }
        }
        for (k, &i) in debug_other.iter().enumerate() {
            if i < entries.len() {
                entries[i] = Some((NativeSymSection::DebugOther(k as u16), 0));
            }
        }
        Self { entries }
    }

    /// The family and base of the section a symbol's index names: an
    /// extended index is always a section, a 16-bit one may be special.
    fn lookup_symbol(&self, shndx: u32, extended: bool) -> (NativeSymSection, u64) {
        if extended {
            self.lookup_index(shndx)
        } else {
            self.lookup(shndx as u16)
        }
    }

    /// The family and base of section `shndx`.
    fn lookup_index(&self, shndx: u32) -> (NativeSymSection, u64) {
        (self.entries.get(shndx as usize).copied().flatten())
            .unwrap_or((NativeSymSection::Undef, 0))
    }

    fn lookup(&self, shndx: u16) -> (NativeSymSection, u64) {
        match shndx {
            SHN_UNDEF => (NativeSymSection::Undef, 0),
            SHN_ABS => (NativeSymSection::Abs, 0),
            // st_value is the requested alignment for SHN_COMMON
            // symbols; the symbol decoder preserves it in
            // NativeSymbol::value (no rebasing -- there is no
            // backing section to concatenate into yet).
            SHN_COMMON => (NativeSymSection::Common, 0),
            _ => self
                .entries
                .get(shndx as usize)
                .copied()
                .flatten()
                .unwrap_or((NativeSymSection::Undef, 0)),
        }
    }
}

/// Classification used to fold each section into the merged
/// text / rodata / relro / data / bss / tls blob. `Text` covers
/// `.text` and any `.text.<name>` `-ffunction-sections` emits;
/// `RoData` covers reloc-free `.rodata*` and any other
/// allocatable non-writable non-executable payload; `RelRo` covers
/// `.data.rel.ro*` and any read-only section a relocation targets --
/// content the loader writes and the image then maps read-only under
/// `PT_GNU_RELRO`; `Data` covers `.data` + per-variable
/// `.data.<name>` (`-fdata-sections`); `Bss` covers `.bss` +
/// per-variable `.bss.<name>`; `Tdata` and `Tbss` cover the matching
/// `_Thread_local` storage families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionFamily {
    Text,
    RoData,
    RelRo,
    Data,
    Bss,
    Tdata,
    Tbss,
    /// Deliberately not merged: the section carries no image payload
    /// (`.symtab`, `.strtab`, `.comment`, `.group`, DWARF, `SHT_RELA`)
    /// or is an allocatable note the merged image does not reproduce.
    /// Distinct from an unrecognized allocatable section, which is an
    /// error rather than a silent drop.
    Discard,
}

/// The table of an `.init_array` / `.fini_array` section, its
/// `.NNNNN` priority variants and the C runtime's tables. `None` for any
/// other name, including the `.rela.*` companions. A non-numeric or
/// out-of-range suffix is treated as the bare (unprioritized) form.
fn parse_init_array_section_name(name: &str) -> Option<InitTable> {
    if let Some(table) = crt_init_table(name) {
        return Some(table);
    }
    let (table, rest): (fn(Option<u32>) -> InitTable, _) =
        if let Some(r) = name.strip_prefix(".init_array") {
            (InitTable::Init, r)
        } else {
            (InitTable::Fini, name.strip_prefix(".fini_array")?)
        };
    if rest.is_empty() {
        return Some(table(None));
    }
    let digits = rest.strip_prefix('.')?;
    match digits.parse::<u32>() {
        Ok(p) if p <= 65535 => Some(table(Some(p))),
        _ => Some(table(None)),
    }
}

/// The C runtime's tables the image calls: its C initializers
/// (`.CRT$XI*`), constructors (`.CRT$XC*`), pre-terminators (`.CRT$XP*`),
/// terminators (`.CRT$XT*`) and TLS callbacks (`.CRT$XL*`).
pub(crate) fn crt_init_table(name: &str) -> Option<InitTable> {
    let rest = name.strip_prefix(".CRT$X")?;
    matches!(rest.as_bytes().first()?, b'I' | b'C' | b'P' | b'T' | b'L')
        .then(|| InitTable::Crt(rest.to_string()))
}

pub(crate) use crate::badc_codegen::is_c_identifier;

pub(crate) use crate::badc_backend::object::eh_frame::EH_FRAME;

/// Whether the merge gathers every unit's contribution to `name` into one
/// output section: a C-identifier name, which `__start_` / `__stop_` bound,
/// a COFF grouped section, a Mach-O `seg,sect` the image writer does not lay
/// out itself, which `section$start$` / `section$end$` bound, and the unwind
/// table. The rule is the same for every image format, as a PE link reads the
/// units badc compiles as ELF objects.
pub fn grouped_by_name(name: &str) -> bool {
    use crate::badc_codegen::mach_o_name::{section_pair, standard_section};
    is_c_identifier(name)
        || name == EH_FRAME
        || coff_group_base(name).is_some()
        || section_pair(name).is_some_and(|(seg, sect)| standard_section(seg, sect).is_none())
}

/// The bases a PE link lays out itself: the standard sections, the C
/// runtime's tables, the TLS template, the import, export, exception and
/// resource data, the debug records, and the data it keeps in `.rdata`.
const PE_OWN_BASES: [&str; 14] = [
    ".text", ".rdata", ".data", ".bss", ".CRT", ".tls", ".idata", ".didat", ".edata", ".pdata",
    ".xdata", ".rsrc", ".debug", ".00cfg",
];

/// The `base` of a COFF grouped section name `base$suffix` (PE/COFF
/// specification 4.2), which a PE image gathers in a section of that name: a
/// nonempty base the link does not lay out itself.
pub fn coff_group_base(name: &str) -> Option<&str> {
    let (base, _) = name.split_once('$')?;
    (!base.is_empty() && !PE_OWN_BASES.contains(&base)).then_some(base)
}

/// `.init` / `.fini`: the gABI's process initialization and termination
/// code. Each input's section is a fragment of one function, which the
/// link concatenates in input order between a prologue and an epilogue,
/// as crti.o and crtn.o bracket them; the name selects the sections.
pub fn is_init_fini(name: &str) -> bool {
    matches!(name, ".init" | ".fini")
}

/// Standard family for a section name, `None` when the name carries
/// no convention and the header has to decide.
pub(super) fn family_by_name(name: &str) -> Option<SectionFamily> {
    if name == ".text" || name.starts_with(".text.") || is_init_fini(name) {
        Some(SectionFamily::Text)
    } else if name == ".data.rel.ro" || name.starts_with(".data.rel.ro.") {
        Some(SectionFamily::RelRo)
    } else if name == ".data" || name.starts_with(".data.") {
        Some(SectionFamily::Data)
    } else if name == ".rodata" || name.starts_with(".rodata.") {
        Some(SectionFamily::RoData)
    } else if name == ".bss" || name.starts_with(".bss.") {
        Some(SectionFamily::Bss)
    } else if name == ".tdata" || name.starts_with(".tdata.") {
        Some(SectionFamily::Tdata)
    } else if name == ".tbss" || name.starts_with(".tbss.") {
        Some(SectionFamily::Tbss)
    } else {
        None
    }
}

/// The single authority on which merged stream a section joins.
///
/// The name table names the standard families; `.eh_frame` joins the
/// relro stream whether or not a unit's copy is relocated, so every
/// unit's table can form one section; every other allocatable section
/// (an `__attribute__((section("name")))` placement, an assembler
/// `.pushsection` payload) classifies from its header flags.
/// `has_relocs` reports whether an `SHT_RELA` section targets it: a
/// slot a relocation patches cannot sit in the stream the image maps
/// `PF_R` from the file, so a
/// relocated read-only section joins the relro stream -- writable for
/// the loader's fixups, then re-protected read-only under
/// `PT_GNU_RELRO`, the way a toolchain treats `.data.rel.ro`.
///
/// Returns `Err` for an allocatable section whose header shape the
/// merge does not model, so a new kind surfaces as a diagnostic
/// instead of vanishing from the image.
fn classify_section(
    name: &str,
    sh_type: u32,
    sh_flags: u64,
    has_relocs: bool,
) -> Result<SectionFamily, C5Error> {
    use crate::badc_backend::object::elf_abi::{SHF_ALLOC, SHF_TLS, SHF_WRITE};
    let demote = |f: SectionFamily| {
        if f == SectionFamily::RoData && has_relocs {
            SectionFamily::RelRo
        } else {
            f
        }
    };
    if let Some(f) = family_by_name(name) {
        // A `.rodata` the producer marked writable keeps its own word:
        // the flags describe the storage, the name only groups it.
        if f == SectionFamily::RoData && sh_flags & SHF_WRITE != 0 {
            return Ok(SectionFamily::Data);
        }
        return Ok(demote(f));
    }
    if sh_flags & SHF_ALLOC == 0 {
        return Ok(SectionFamily::Discard);
    }
    if let Some(pair) = crate::badc_codegen::mach_o_name::section_pair(name)
        && sh_flags & SHF_TLS == 0
        && let Some(f) = mach_o_family(
            pair,
            sh_flags & SHF_EXECINSTR != 0,
            sh_type == SHT_NOBITS,
            has_relocs,
        )
    {
        return Ok(f);
    }
    if sh_flags & SHF_TLS != 0 {
        // `_Thread_local` storage under a non-standard name: the merged
        // TLS block is built from `.tdata` / `.tbss` only.
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("section `{name}` is SHF_TLS but not a `.tdata` / `.tbss` family name"),
        ));
    }
    if name == EH_FRAME && sh_type == SHT_PROGBITS {
        return Ok(SectionFamily::RelRo);
    }
    match sh_type {
        SHT_PROGBITS if sh_flags & SHF_EXECINSTR != 0 => Ok(SectionFamily::Text),
        SHT_PROGBITS if sh_flags & SHF_WRITE != 0 => Ok(SectionFamily::Data),
        SHT_PROGBITS => Ok(demote(SectionFamily::RoData)),
        SHT_NOBITS => Ok(SectionFamily::Bss),
        // An allocatable note reaches the loader through the program
        // header table the merged image builds itself; there is no
        // stream to concatenate its bytes into.
        SHT_NOTE => Ok(SectionFamily::Discard),
        _ => Err(link_err(
            Code::UNSUPPORTED,
            MODULE,
            &format!(
                "allocatable section `{name}` has unhandled sh_type {sh_type} \
             (flags {sh_flags:#x}); the merge has no stream for it"
            ),
        )),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A malformed object is the user's input, not badc's invariant:
    /// the error carries the malformed-input row and no ICE marker.
    #[test]
    fn rejects_non_elf_blob() {
        let err = parse_native_elf(b"not an elf at all").unwrap_err();
        let text = err.to_string();
        assert!(text.contains("0x7F ELF magic"), "unexpected error: {text}");
        assert!(text.ends_with("[B6014] [malformed-input]"), "{text}");
        assert!(!text.contains("internal compiler error"), "{text}");
    }

    #[test]
    fn rejects_truncated_header() {
        let err = parse_native_elf(&[0x7f, b'E', b'L', b'F']).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("truncated"), "unexpected error: {text}");
        assert!(text.ends_with("[B6014] [malformed-input]"), "{text}");
        assert!(!text.contains("internal compiler error"), "{text}");
    }

    /// End-to-end: take an ET_REL produced by
    /// `codegen/elf_reloc.rs` for a tiny C program and parse
    /// every section back out. Pins the encoder / decoder
    /// contract so a writer change that breaks the round-trip
    /// surfaces immediately.
    /// Under `OutputKind::Relocatable` the codegen skips PLT
    /// trampoline emission, so every BL placeholder reaching an
    /// external import stays at imm26 = 0 and the matching
    /// `R_AARCH64_CALL26` reloc carries the import name. The
    /// system linker (or our own native linker) materializes the
    /// PLT pool when producing the final image.
    #[test]
    fn relocatable_leaves_bl_placeholders_raw_on_aarch64() {
        use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
        let src = "#include <stdio.h>\nint main(void){printf(\"x\\n\");return 0;}\n";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        // Force aarch64; aarch64's BL is one 4-byte word, easy
        // to inspect directly.
        let target = Target::LinuxAarch64;
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        let obj = parse_native_elf(&bytes).expect("parse");
        // Find the first reloc against an UNDEF symbol and
        // assert the BL placeholder at its offset is the raw
        // `b 0x0` encoding (imm26 = 0 ; opcode bits 31..26 ==
        // 0b000101 for B, 0b100101 for BL; both have all imm26
        // bits cleared).
        let r = obj
            .text_relocs
            .iter()
            .find(|r| {
                obj.symbols
                    .get(r.sym_idx)
                    .map(|s| matches!(s.section, NativeSymSection::Undef))
                    .unwrap_or(false)
            })
            .expect("expected at least one reloc against an UNDEF import");
        let off = r.offset as usize;
        let instr = u32::from_le_bytes([
            obj.text[off],
            obj.text[off + 1],
            obj.text[off + 2],
            obj.text[off + 3],
        ]);
        // imm26 occupies bits 0..26 and must be zero in the
        // raw BL/B placeholder.
        let imm26 = instr & 0x03ff_ffff;
        assert_eq!(
            imm26, 0,
            "expected raw BL/B placeholder (imm26 = 0); got instr = {instr:#x} at offset {off}",
        );
    }

    #[test]
    fn parses_writer_output_for_printf_hello() {
        use crate::{Compiler, NativeOptions, OutputKind, Target, emit_native_with_options};
        let src = "#include <stdio.h>\nint main(void){printf(\"hi\\n\");return 0;}\n";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let mut opts = NativeOptions::new().with_debug_info(false);
        opts.output_kind = OutputKind::Relocatable;
        let target = Target::host();
        let bytes = emit_native_with_options(&program, target, opts).expect("emit");
        assert!(is_elf_object(&bytes), "writer produced non-ELF output");
        let obj = parse_native_elf(&bytes).expect("parse");
        assert!(!obj.text.is_empty(), ".text round-trip");
        let has_main = obj
            .symbols
            .iter()
            .any(|s| s.name == "main" && matches!(s.section, NativeSymSection::Text));
        assert!(
            has_main,
            "expected `main` STT_FUNC symbol; got {:?}",
            obj.symbols
        );
        // The .o writer surfaces each libc import under the
        // host target's `real_symbol` from `#pragma binding`,
        // so the expected name is host-dependent: Mach-O has a
        // leading underscore, and a bundled Windows header names
        // printf `__c5_printf`.
        let printf_real = match target {
            Target::MacOSAarch64 => "_printf",
            Target::WindowsX64 | Target::WindowsAarch64 => "__c5_printf",
            _ => "printf",
        };
        let has_printf_undef = obj
            .symbols
            .iter()
            .any(|s| s.name == printf_real && matches!(s.section, NativeSymSection::Undef));
        assert!(
            has_printf_undef,
            "expected UNDEF `{printf_real}` import; got {:?}",
            obj.symbols,
        );
        // At least one CALL26 reloc against the printf import.
        let has_call26 = obj.text_relocs.iter().any(|r| {
            obj.symbols
                .get(r.sym_idx)
                .map(|s| s.name == printf_real)
                .unwrap_or(false)
        });
        assert!(
            has_call26,
            "expected a reloc against `printf`; got {:?}",
            obj.text_relocs,
        );
        // bss size + relocations against .data section symbols are
        // also valid; pin the machine field.
        match target {
            Target::LinuxX64 | Target::WindowsX64 => {
                assert_eq!(obj.machine, NativeMachine::X86_64);
            }
            _ => {
                assert_eq!(obj.machine, NativeMachine::Aarch64);
            }
        }
        // Pin the rest of the public contract so a writer
        // change that drops a field surfaces here.
        let _ = obj.bss_size;
        let _ = obj.data.len();
    }

    /// Append a `#[repr(C)]` record as little-endian bytes. The
    /// hand-built fixtures below use the same on-disk structs
    /// the parser reads, so a struct-layout regression surfaces
    /// in both directions at once.
    fn write_struct<T: Copy>(buf: &mut Vec<u8>, value: &T) {
        // SAFETY: T is `#[repr(C)] Copy`; we know the byte
        // count exactly and we're appending to a `Vec<u8>` that
        // owns the storage. Little-endian host == little-endian
        // on-disk layout for x86_64 / aarch64.
        let n = core::mem::size_of::<T>();
        let ptr = value as *const T as *const u8;
        let slice = unsafe { core::slice::from_raw_parts(ptr, n) };
        buf.extend_from_slice(slice);
    }

    /// Plan for one section in [`build_test_elf`]. The builder
    /// inserts a NULL section and a `.shstrtab` section
    /// automatically (at indices 0 and 1); caller-provided
    /// sections start at index 2.
    struct SecPlan<'a> {
        name: &'a str,
        sh_type: u32,
        body: Vec<u8>,
        sh_link: u32,
        sh_info: u32,
        sh_entsize: u64,
        /// Override `sh_size` -- needed for SHT_NOBITS where
        /// the file body is empty but the runtime size isn't.
        sh_size_override: Option<u64>,
        sh_addralign: u64,
        sh_flags: u64,
    }

    impl<'a> SecPlan<'a> {
        fn progbits(name: &'a str, body: impl Into<Vec<u8>>) -> Self {
            Self {
                name,
                sh_type: SHT_PROGBITS,
                body: body.into(),
                sh_link: 0,
                sh_info: 0,
                sh_entsize: 0,
                sh_size_override: None,
                sh_addralign: 0,
                sh_flags: 0,
            }
        }
        fn nobits(name: &'a str, size: u64) -> Self {
            Self {
                name,
                sh_type: SHT_NOBITS,
                body: Vec::new(),
                sh_link: 0,
                sh_info: 0,
                sh_entsize: 0,
                sh_size_override: Some(size),
                sh_addralign: 0,
                sh_flags: 0,
            }
        }
        fn symtab(name: &'a str, body: Vec<u8>, link: u32, info: u32) -> Self {
            Self {
                name,
                sh_type: SHT_SYMTAB,
                body,
                sh_link: link,
                sh_info: info,
                sh_entsize: (ElfClass::Elf64.sym_size() as usize) as u64,
                sh_size_override: None,
                sh_addralign: 0,
                sh_flags: 0,
            }
        }
        fn strtab(name: &'a str, body: Vec<u8>) -> Self {
            Self {
                name,
                sh_type: SHT_STRTAB,
                body,
                sh_link: 0,
                sh_info: 0,
                sh_entsize: 0,
                sh_size_override: None,
                sh_addralign: 0,
                sh_flags: 0,
            }
        }
        fn aligned(mut self, align: u64) -> Self {
            self.sh_addralign = align;
            self
        }
        fn typed(mut self, sh_type: u32, sh_flags: u64) -> Self {
            self.sh_type = sh_type;
            self.sh_flags = sh_flags;
            self
        }
        fn rela(name: &'a str, body: Vec<u8>, link: u32, info: u32) -> Self {
            Self {
                name,
                sh_type: SHT_RELA,
                body,
                sh_link: link,
                sh_info: info,
                sh_entsize: ELF64_RELA_SIZE as u64,
                sh_size_override: None,
                sh_addralign: 0,
                sh_flags: 0,
            }
        }
    }

    /// Assemble an ET_REL byte image. The builder owns
    /// `.shstrtab` (at index 1); caller-named sections start at
    /// index 2 in the section header table. Returns the byte
    /// image ready for `parse_native_elf`.
    fn build_test_elf(machine: u16, plans: &[SecPlan<'_>]) -> Vec<u8> {
        // Section index layout:
        //   0: NULL
        //   1: .shstrtab
        //   2..: caller's `plans`
        let n_total = 2 + plans.len();
        // Build .shstrtab body + per-section name offsets.
        let mut shstrtab: Vec<u8> = vec![0]; // NULL section gets offset 0.
        let mut name_offs: Vec<u32> = Vec::with_capacity(n_total);
        name_offs.push(0); // NULL section
        let shstrtab_name_off = shstrtab.len() as u32;
        shstrtab.extend_from_slice(b".shstrtab");
        shstrtab.push(0);
        name_offs.push(shstrtab_name_off);
        for p in plans {
            name_offs.push(shstrtab.len() as u32);
            shstrtab.extend_from_slice(p.name.as_bytes());
            shstrtab.push(0);
        }
        // Lay sections out: ELF header, section header table,
        // then section bodies in declaration order. `.shstrtab`
        // lands first among body sections; caller bodies follow.
        let hdr_size = core::mem::size_of::<Elf64Ehdr>();
        let shdr_size = core::mem::size_of::<Elf64Shdr>();
        let mut sec_offs: Vec<usize> = Vec::with_capacity(n_total);
        let mut cursor = hdr_size + n_total * shdr_size;
        sec_offs.push(0); // NULL
        sec_offs.push(cursor);
        cursor += shstrtab.len();
        for p in plans {
            sec_offs.push(cursor);
            cursor += p.body.len();
        }
        let total = cursor;
        let mut bytes = vec![0u8; total];
        // ELF header.
        let mut ehdr = Elf64Ehdr {
            e_ident: [0; 16],
            e_type: ET_REL,
            e_machine: machine,
            e_version: 1,
            e_entry: 0,
            e_phoff: 0,
            e_shoff: hdr_size as u64,
            e_flags: 0,
            e_ehsize: hdr_size as u16,
            e_phentsize: 0,
            e_phnum: 0,
            e_shentsize: shdr_size as u16,
            e_shnum: n_total as u16,
            e_shstrndx: 1,
        };
        ehdr.e_ident[0..4].copy_from_slice(b"\x7fELF");
        ehdr.e_ident[4] = ELF_CLASS_64;
        ehdr.e_ident[5] = ELF_DATA_LSB;
        ehdr.e_ident[6] = 1;
        {
            let mut buf = Vec::with_capacity(hdr_size);
            write_struct(&mut buf, &ehdr);
            bytes[0..hdr_size].copy_from_slice(&buf);
        }
        // Per-section header writer.
        let write_shdr_at = |bytes: &mut [u8], idx: usize, shdr: Elf64Shdr| {
            let mut buf = Vec::with_capacity(shdr_size);
            write_struct(&mut buf, &shdr);
            let base = hdr_size + idx * shdr_size;
            bytes[base..base + shdr_size].copy_from_slice(&buf);
        };
        // [0] NULL section.
        write_shdr_at(
            &mut bytes,
            0,
            Elf64Shdr {
                sh_name: 0,
                sh_type: 0,
                sh_flags: 0,
                sh_addr: 0,
                sh_offset: 0,
                sh_size: 0,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: 0,
                sh_entsize: 0,
            },
        );
        // [1] .shstrtab.
        write_shdr_at(
            &mut bytes,
            1,
            Elf64Shdr {
                sh_name: name_offs[1],
                sh_type: SHT_STRTAB,
                sh_flags: 0,
                sh_addr: 0,
                sh_offset: sec_offs[1] as u64,
                sh_size: shstrtab.len() as u64,
                sh_link: 0,
                sh_info: 0,
                sh_addralign: 0,
                sh_entsize: 0,
            },
        );
        // [2..] caller sections.
        for (i, p) in plans.iter().enumerate() {
            let idx = i + 2;
            write_shdr_at(
                &mut bytes,
                idx,
                Elf64Shdr {
                    sh_name: name_offs[idx],
                    sh_type: p.sh_type,
                    sh_flags: p.sh_flags,
                    sh_addr: 0,
                    sh_offset: sec_offs[idx] as u64,
                    sh_size: p.sh_size_override.unwrap_or(p.body.len() as u64),
                    sh_link: p.sh_link,
                    sh_info: p.sh_info,
                    sh_addralign: p.sh_addralign,
                    sh_entsize: p.sh_entsize,
                },
            );
        }
        // Section bodies: .shstrtab at index 1, then the plans.
        bytes[sec_offs[1]..sec_offs[1] + shstrtab.len()].copy_from_slice(&shstrtab);
        for (i, p) in plans.iter().enumerate() {
            let off = sec_offs[i + 2];
            bytes[off..off + p.body.len()].copy_from_slice(&p.body);
        }
        bytes
    }

    /// Encode one `.symtab` entry into a buffer used by
    /// [`build_test_elf`].
    fn push_test_sym(
        out: &mut Vec<u8>,
        st_name: u32,
        st_info: u8,
        st_shndx: u16,
        st_value: u64,
        st_size: u64,
    ) {
        write_struct(
            out,
            &Elf64Sym {
                st_name,
                st_info,
                st_other: 0,
                st_shndx,
                st_value,
                st_size,
            },
        );
    }

    /// Encode one `.rela.<section>` entry into a buffer used by
    /// [`build_test_elf`].
    fn push_test_rela(out: &mut Vec<u8>, r_offset: u64, sym_idx: u32, rtype: u32, r_addend: i64) {
        let r_info = ((sym_idx as u64) << 32) | (rtype as u64);
        write_struct(
            out,
            &Elf64Rela {
                r_offset,
                r_info,
                r_addend,
            },
        );
    }

    /// Hand-crafted ET_REL with `.text` / `.data` / `.rodata`
    /// and one `.rela.data` entry whose `sym_idx` points at the
    /// `.rodata` `STT_SECTION` symbol. Pins the rodata-family
    /// support: the rodata bytes append after `.data`, the
    /// rodata section symbol surfaces with `section=Data` and
    /// `value=rodata_base_in_merged_data`, and the reloc's
    /// `sym_idx` still resolves to that symbol so the linker's
    /// existing Data-section path picks the right merged offset
    /// (`data_base + sym.value + addend`).
    #[test]
    fn rodata_section_lands_in_merged_data_blob() {
        // Caller-named sections start at index 2 in the
        // resulting ET_REL (NULL at 0, builder's .shstrtab at 1).
        //   2: .strtab
        //   3: .symtab     (sh_link=2 = strtab; sh_info=3 = first non-local sym)
        //   4: .text
        //   5: .data
        //   6: .rodata
        //   7: .rela.data  (sh_link=3 = symtab; sh_info=5 = .data target)
        let strtab: Vec<u8> = vec![0];
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // STT_SECTION on .data (shndx=5) / .rodata (shndx=6).
        push_test_sym(&mut symtab, 0, 0x03, 5, 0, 0);
        push_test_sym(&mut symtab, 0, 0x03, 6, 0, 0);
        let mut rodata = b"hi".to_vec();
        rodata.resize(8, 0);
        let mut rela_data = Vec::new();
        // R_X86_64_64 (type=1), sym=2 (.rodata STT_SECTION), addend=0.
        push_test_rela(&mut rela_data, 0, 2, 1, 0);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 3),
            SecPlan::progbits(".text", Vec::new()),
            SecPlan::progbits(".data", vec![0u8; 8]),
            SecPlan::progbits(".rodata", rodata),
            SecPlan::rela(".rela.data", rela_data, 3, 5),
        ];
        let bytes = build_test_elf(EM_X86_64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse hand-built ET_REL");
        assert_eq!(obj.data.len(), 8, "`.data` keeps only writable content");
        assert_eq!(obj.rodata.len(), 8, "`.rodata` gets its own stream");
        assert_eq!(&obj.rodata[0..2], b"hi");
        let rodata_sym = &obj.symbols[2];
        assert!(
            matches!(rodata_sym.section, NativeSymSection::RoData),
            "rodata STT_SECTION should land in RoData; got {:?}",
            rodata_sym.section,
        );
        assert_eq!(
            rodata_sym.value, 0,
            "rodata STT_SECTION value is its own stream's base"
        );
        // The one .rela.data entry resolves to data_base + addend.
        assert_eq!(obj.data_relocs.len(), 1);
        let r = obj.data_relocs[0];
        assert_eq!(r.offset, 0);
        assert_eq!(r.sym_idx, 2);
        assert_eq!(r.addend, 0);
    }

    /// The parser records each family section's identity (name +
    /// extent within the family blob) and the sections it drops, so
    /// the linker's section map and the link map's "Discarded input
    /// sections" report reflect the object's real contents.
    #[test]
    fn parse_records_input_sections_and_discarded() {
        let strtab: Vec<u8> = vec![0];
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 1),
            SecPlan::progbits(".text", vec![0u8; 4]),
            SecPlan::progbits(".data", vec![0u8; 8]),
            SecPlan::progbits(".rodata.str1.1", b"hi\0".to_vec()),
            SecPlan::nobits(".bss", 16),
            SecPlan::progbits(".comment", b"cc 1.0\0".to_vec()),
            SecPlan::progbits(".mysec", vec![1, 2, 3]),
        ];
        let bytes = build_test_elf(EM_X86_64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse hand-built ET_REL");
        let recorded: Vec<(&str, SectionFamily, u64, u64)> = obj
            .sections
            .iter()
            .map(|s| (s.name.as_str(), s.family, s.offset, s.size))
            .collect();
        assert_eq!(
            recorded,
            vec![
                (".text", SectionFamily::Text, 0, 4),
                (".rodata.str1.1", SectionFamily::RoData, 0, 3),
                (".data", SectionFamily::Data, 0, 8),
                (".bss", SectionFamily::Bss, 0, 16),
            ],
        );
        assert_eq!(
            obj.discarded,
            vec![(".comment".to_string(), 7), (".mysec".to_string(), 3)],
        );
        assert!(obj.source.is_empty(), "source is the caller's to set");
    }

    /// clang types `.eh_frame` SHT_X86_64_UNWIND, the x86-64 psABI's
    /// unwind-table type; it reads as SHT_PROGBITS there and joins the
    /// relro stream with every other unit's table. The value is
    /// processor-specific, and on AArch64 it names nothing the merge models.
    #[test]
    fn an_x86_64_unwind_section_reads_as_progbits() {
        use crate::badc_backend::object::elf_abi::SHF_ALLOC;
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        let plans = [
            SecPlan::strtab(".strtab", vec![0]),
            SecPlan::symtab(".symtab", symtab, 2, 1),
            SecPlan::progbits(".text", vec![0xc3]),
            SecPlan::progbits(".eh_frame", vec![0x14, 0, 0, 0, 0, 0, 0, 0])
                .typed(SHT_X86_64_UNWIND, SHF_ALLOC),
        ];
        let obj = parse_native_elf(&build_test_elf(EM_X86_64, &plans)).expect("x86-64 object");
        let eh = obj.sections.iter().find(|s| s.name == ".eh_frame");
        assert!(
            eh.is_some_and(|s| s.family == SectionFamily::RelRo && s.size == 8),
            "{:?}",
            obj.sections
        );
        let err = parse_native_elf(&build_test_elf(EM_AARCH64, &plans)).unwrap_err();
        assert!(
            err.to_string().contains("unhandled sh_type 1879048193"),
            "{err}"
        );
    }

    /// A section's alignment is 0 or a power of two (ELF gABI, "Sections")
    /// and one the linker places, and a relocation names a symbol the
    /// table holds: an object that breaks either is reported, where an
    /// alignment of 2^63 sized a buffer and an index past the table
    /// reached the link.
    #[test]
    fn a_bad_alignment_or_relocation_symbol_is_reported() {
        let object = |align: u64, sym: u32| {
            let mut symtab = Vec::new();
            push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
            push_test_sym(&mut symtab, 0, 0x03, 5, 0, 0);
            let mut rela_data = Vec::new();
            push_test_rela(&mut rela_data, 0, sym, 1, 0);
            build_test_elf(
                EM_X86_64,
                &[
                    SecPlan::strtab(".strtab", vec![0]),
                    SecPlan::symtab(".symtab", symtab, 2, 2),
                    SecPlan::progbits(".text", vec![0xc3]).aligned(align),
                    SecPlan::progbits(".data", vec![0u8; 8]),
                    SecPlan::rela(".rela.data", rela_data, 3, 5),
                ],
            )
        };
        parse_native_elf(&object(16, 1)).expect("a well-formed object");
        parse_native_elf(&object(MAX_SECTION_ALIGN, 0)).expect("the widest alignment");
        for (align, sym, want) in [
            (3, 1, "section 4: sh_addralign 0x3 is not a power of two"),
            (
                1 << 63,
                1,
                "sh_addralign 0x8000000000000000 exceeds 0x10000000",
            ),
            (1 << 29, 1, "sh_addralign 0x20000000 exceeds 0x10000000"),
            (16, 2, "names symbol 2; the symbol table has 2 entries"),
            (
                16,
                0xfffff,
                "names symbol 1048575; the symbol table has 2 entries",
            ),
        ] {
            let err = parse_native_elf(&object(align, sym))
                .unwrap_err()
                .to_string();
            assert!(err.contains(want), "{align:#x}, symbol {sym}: {err}");
        }
    }

    /// A `.rodata` an `SHT_RELA` targets cannot ride the stream the
    /// image maps `PF_R` from the file: the loader has to write the
    /// resolved address into the slot first. It joins the relro
    /// stream, which the image re-protects under `PT_GNU_RELRO`.
    #[test]
    fn relocated_rodata_joins_the_relro_stream() {
        let strtab: Vec<u8> = vec![0];
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // STT_SECTION on .rodata (shndx=5).
        push_test_sym(&mut symtab, 0, 0x03, 5, 0, 0);
        let mut rela_rodata = Vec::new();
        push_test_rela(&mut rela_rodata, 0, 1, 1, 0);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 2),
            SecPlan::progbits(".text", Vec::new()),
            SecPlan::progbits(".rodata", vec![0u8; 8]),
            SecPlan::rela(".rela.rodata", rela_rodata, 3, 5),
        ];
        let bytes = build_test_elf(EM_X86_64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse hand-built ET_REL");
        assert!(
            obj.rodata.is_empty(),
            "relocated rodata is not pure read-only"
        );
        assert!(
            obj.data.is_empty(),
            "relocated rodata is not plain writable"
        );
        assert_eq!(obj.relro.len(), 8);
        assert!(matches!(obj.symbols[1].section, NativeSymSection::RelRo));
        assert_eq!(obj.relro_relocs.len(), 1, "the reloc rides the relro list");
        assert!(obj.data_relocs.is_empty());
    }

    /// `classify_section` is the one authority on which merged stream
    /// a section joins: the standard names first, then the header
    /// flags. The `SHF_WRITE` test decides read-only versus writable
    /// rather than being subsumed by `SHF_ALLOC`.
    #[test]
    fn section_classification_separates_read_only_from_writable() {
        const W: u64 = 0x1;
        const A: u64 = 0x2;
        const X: u64 = 0x4;
        let cases: &[(&str, u32, u64, SectionFamily)] = &[
            (".text", SHT_PROGBITS, A | X, SectionFamily::Text),
            (".rodata", SHT_PROGBITS, A, SectionFamily::RoData),
            (".rodata.cst16", SHT_PROGBITS, A, SectionFamily::RoData),
            (".data", SHT_PROGBITS, A | W, SectionFamily::Data),
            // Initialized-then-readonly tables: writable for the
            // loader, re-protected under PT_GNU_RELRO.
            (".data.rel.ro", SHT_PROGBITS, A | W, SectionFamily::RelRo),
            (
                ".data.rel.ro.local",
                SHT_PROGBITS,
                A | W,
                SectionFamily::RelRo,
            ),
            (".bss", SHT_NOBITS, A | W, SectionFamily::Bss),
            // The unwind table, relocated or not, is one relro section.
            (".eh_frame", SHT_PROGBITS, A, SectionFamily::RelRo),
            // Flag-classified strangers.
            (".my.rw", SHT_PROGBITS, A | W, SectionFamily::Data),
            (".my.ro", SHT_PROGBITS, A, SectionFamily::RoData),
            (".my.code", SHT_PROGBITS, A | X, SectionFamily::Text),
            (".comment", SHT_PROGBITS, 0, SectionFamily::Discard),
            (".note.gnu.property", SHT_NOTE, A, SectionFamily::Discard),
            // A Mach-O `seg,sect` joins its segment's stream.
            ("__TEXT,__s", SHT_PROGBITS, A, SectionFamily::RoData),
            ("__TEXT,__s", SHT_PROGBITS, A | W, SectionFamily::RoData),
            ("__TEXT,__f", SHT_PROGBITS, A | X, SectionFamily::Text),
            ("__DATA,__x", SHT_PROGBITS, A, SectionFamily::Data),
            ("__DATA,__z", SHT_NOBITS, A | W, SectionFamily::Bss),
            (
                "__DATA_CONST,__c",
                SHT_PROGBITS,
                A | W,
                SectionFamily::RelRo,
            ),
        ];
        for &(name, ty, flags, want) in cases {
            let got =
                classify_section(name, ty, flags, false).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(got, want, "{name}");
        }
        // A `.rodata` the producer marked writable keeps its word.
        assert_eq!(
            classify_section(".rodata", SHT_PROGBITS, A | W, false).unwrap(),
            SectionFamily::Data,
        );
        // A relocation against read-only content routes it to relro;
        // writable content keeps its stream.
        assert_eq!(
            classify_section(".rodata", SHT_PROGBITS, A, true).unwrap(),
            SectionFamily::RelRo,
        );
        assert_eq!(
            classify_section(".my.ro", SHT_PROGBITS, A, true).unwrap(),
            SectionFamily::RelRo,
        );
        assert_eq!(
            classify_section(".data", SHT_PROGBITS, A | W, true).unwrap(),
            SectionFamily::Data,
        );
        // An allocatable section shape the merge has no stream for is
        // a diagnostic, not a silent drop.
        assert!(classify_section(".weird", 0x6fff_4c00, A, false).is_err());
        assert!(classify_section(".tls.odd", SHT_PROGBITS, A | 0x400, false).is_err());
    }

    /// The `-ffunction-sections` shape: two `.text.<fn>`
    /// sections, no unqualified `.text`. Each function symbol
    /// (STT_FUNC) names its own section index; the parser
    /// concatenates the section bytes in section-index order
    /// and rebases each symbol's `st_value` by the section's
    /// base in the merged text blob. A `.rela.text.<fn>` entry
    /// at `r_offset = k` inside the second function lands at
    /// merged offset `first_text_size + k`.
    #[test]
    fn function_sections_concat_and_rebase_relocs() {
        // Sections at indices 2..: .strtab, .symtab, .text.helper,
        // .text.main, .rela.text.main.
        let mut strtab: Vec<u8> = vec![0];
        let helper_name_off = strtab.len() as u32;
        strtab.extend_from_slice(b"helper\0");
        let main_name_off = strtab.len() as u32;
        strtab.extend_from_slice(b"main\0");
        let printf_name_off = strtab.len() as u32;
        strtab.extend_from_slice(b"printf\0");
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // st_info = (STB_GLOBAL << 4) | STT_FUNC = 0x12.
        // helper @ .text.helper (shndx=4); main @ .text.main (shndx=5).
        push_test_sym(&mut symtab, helper_name_off, 0x12, 4, 0, 4);
        push_test_sym(&mut symtab, main_name_off, 0x12, 5, 0, 8);
        // STB_GLOBAL STT_NOTYPE UNDEF printf.
        push_test_sym(&mut symtab, printf_name_off, 0x10, 0, 0, 0);
        let mut rela_main = Vec::new();
        // R_X86_64_PLT32 (type=4), sym=3 (printf), addend=-4, offset=2 inside main.
        push_test_rela(&mut rela_main, 2, 3, 4, -4);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 1),
            SecPlan::progbits(".text.helper", vec![0x11, 0x22, 0x33, 0x44]),
            SecPlan::progbits(".text.main", vec![0xaa; 8]),
            SecPlan::rela(".rela.text.main", rela_main, 3, 5),
        ];
        let bytes = build_test_elf(EM_X86_64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse multi-text fixture");
        assert_eq!(
            obj.text.len(),
            4 + 8,
            "merged text should hold .text.helper || .text.main"
        );
        // Symbol [1] = helper. Should land at value=0 in merged text.
        assert!(matches!(obj.symbols[1].section, NativeSymSection::Text));
        assert_eq!(obj.symbols[1].name, "helper");
        assert_eq!(obj.symbols[1].value, 0);
        // Symbol [2] = main. Should land at value=4 (= helper section's size).
        assert!(matches!(obj.symbols[2].section, NativeSymSection::Text));
        assert_eq!(obj.symbols[2].name, "main");
        assert_eq!(obj.symbols[2].value, 4);
        // The one reloc lands in text_relocs with offset = 4 (main base) + 2 (original) = 6.
        assert_eq!(obj.text_relocs.len(), 1);
        let r = obj.text_relocs[0];
        assert_eq!(r.offset, 6);
        assert_eq!(r.sym_idx, 3);
        assert_eq!(r.addend, -4);
    }

    /// Under `-fcommon` an uninitialized global definition
    /// (`int uninit;`) is emitted as STB_GLOBAL with
    /// `st_shndx = SHN_COMMON`: per ELF, `st_size` is the
    /// symbol's byte size and `st_value` is the requested
    /// alignment. The parser surfaces these as `Common` so the
    /// linker can coalesce multi-unit definitions into a single
    /// `.bss` slot (C99 6.9.2 tentative-definition rules).
    #[test]
    fn common_symbol_surfaces_with_size_and_alignment() {
        let mut strtab: Vec<u8> = vec![0];
        let uninit_name_off = strtab.len() as u32;
        strtab.extend_from_slice(b"uninit_int\0");
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // STB_GLOBAL STT_OBJECT @ SHN_COMMON, value=4 (alignment), size=4 (bytes).
        push_test_sym(&mut symtab, uninit_name_off, 0x11, SHN_COMMON, 4, 4);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 1),
            SecPlan::progbits(".text", Vec::new()),
        ];
        let bytes = build_test_elf(EM_X86_64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse SHN_COMMON fixture");
        assert_eq!(obj.symbols.len(), 2);
        let s = &obj.symbols[1];
        assert!(matches!(s.section, NativeSymSection::Common));
        assert_eq!(s.name, "uninit_int");
        assert_eq!(s.size, 4, "byte size from st_size");
        assert_eq!(s.value, 4, "alignment from st_value");
    }

    /// `_Thread_local` storage: initialized TLS variables are in
    /// `.tdata` and zero-init ones in `.tbss`, with STT_TLS
    /// symbols pointing at those sections. The
    /// parser concatenates `.tdata*` bytes into `tls_data`,
    /// counts the `.tbss*` extent past them into `tls_bss_size`,
    /// and surfaces symbols as `Tls` with the value rebased by the
    /// section's base in the unit's TLS block (`.tdata` first,
    /// `.tbss` past it), each section at its own alignment, and
    /// carries the widest section alignment out as the unit's TLS
    /// alignment.
    #[test]
    fn tdata_and_tbss_sections_surface_as_tls() {
        let mut strtab: Vec<u8> = vec![0];
        let init_off = strtab.len() as u32;
        strtab.extend_from_slice(b"init_counter\0");
        let zero_off = strtab.len() as u32;
        strtab.extend_from_slice(b"zero_counter\0");
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // st_info = (STB_GLOBAL << 4) | STT_TLS = 0x16.
        // .tdata is at shndx=5; .tbss at shndx=6 in the laid-out
        // section header table (NULL=0, .shstrtab=1, .strtab=2,
        // .symtab=3, .text=4, .tdata=5, .tbss=6).
        push_test_sym(&mut symtab, init_off, 0x16, 5, 0, 4);
        push_test_sym(&mut symtab, zero_off, 0x16, 6, 0, 8);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 1),
            SecPlan::progbits(".text", Vec::new()),
            SecPlan::progbits(".tdata", vec![0x42, 0, 0, 0]).aligned(4),
            SecPlan::nobits(".tbss", 8).aligned(16),
        ];
        let bytes = build_test_elf(EM_X86_64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse TLS fixture");
        assert_eq!(obj.tls_data.len(), 4);
        assert_eq!(obj.tls_bss_size, 12 + 8, "padding to 16, then .tbss");
        assert_eq!(obj.tls_align, 16, "widest TLS sh_addralign is carried out");
        assert!(matches!(obj.symbols[1].section, NativeSymSection::Tls));
        assert_eq!(obj.symbols[1].value, 0, ".tdata symbol lands at TLS start");
        assert!(matches!(obj.symbols[2].section, NativeSymSection::Tls));
        assert_eq!(
            obj.symbols[2].value, 16,
            ".tbss symbol lands past the .tdata extent at the section's alignment"
        );
    }

    /// The `-fdata-sections` shape: per-variable `.data.<var>`
    /// + `.bss.<var>` subsections, no unqualified `.data` / `.bss`.
    /// Each subsection's STT_OBJECT symbol points at its own
    /// section index; the parser concatenates the bytes (or
    /// sums bss sizes) in section-index order and rebases each
    /// symbol's `st_value` accordingly.
    #[test]
    fn data_sections_and_bss_sections_concat() {
        let mut strtab: Vec<u8> = vec![0];
        let first_off = strtab.len() as u32;
        strtab.extend_from_slice(b"first\0");
        let second_off = strtab.len() as u32;
        strtab.extend_from_slice(b"second\0");
        let zero_off = strtab.len() as u32;
        strtab.extend_from_slice(b"zero\0");
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // st_info = (STB_GLOBAL << 4) | STT_OBJECT = 0x11.
        // shndx 5 = .data.first, 6 = .data.second, 7 = .bss.zero.
        push_test_sym(&mut symtab, first_off, 0x11, 5, 0, 4);
        push_test_sym(&mut symtab, second_off, 0x11, 6, 0, 4);
        push_test_sym(&mut symtab, zero_off, 0x11, 7, 0, 8);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 1),
            SecPlan::progbits(".text", Vec::new()),
            SecPlan::progbits(".data.first", vec![0xaa; 4]),
            SecPlan::progbits(".data.second", vec![0xbb; 4]),
            SecPlan::nobits(".bss.zero", 8),
        ];
        let bytes = build_test_elf(EM_AARCH64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse multi-data fixture");
        assert_eq!(obj.text.len(), 0, "empty .text section");
        assert_eq!(obj.data.len(), 8, ".data.first || .data.second");
        assert_eq!(obj.bss_size, 8, ".bss.zero size");
        // Symbol [1] = first, Data, value=0.
        assert!(matches!(obj.symbols[1].section, NativeSymSection::Data));
        assert_eq!(obj.symbols[1].value, 0);
        // Symbol [2] = second, Data, value=4 (after .data.first).
        assert!(matches!(obj.symbols[2].section, NativeSymSection::Data));
        assert_eq!(obj.symbols[2].value, 4);
        // Symbol [3] = zero, Bss, value=0 (first bss section).
        assert!(matches!(obj.symbols[3].section, NativeSymSection::Bss));
        assert_eq!(obj.symbols[3].value, 0);
    }

    /// A `.bss` subsection's `sh_addralign` must be honored when the
    /// bss family is concatenated, the same as the data family: a
    /// 4-byte `.bss.small` followed by a 64-aligned `.bss.wide` puts
    /// the second at offset 64, not 4. The widest alignment is carried
    /// out on `bss_align` so the linker can align this object's base
    /// in the merged `.bss`.
    #[test]
    fn bss_subsection_alignment_is_honored() {
        let mut strtab: Vec<u8> = vec![0];
        let small_off = strtab.len() as u32;
        strtab.extend_from_slice(b"small\0");
        let wide_off = strtab.len() as u32;
        strtab.extend_from_slice(b"wide\0");
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // shndx 5 = .bss.small, 6 = .bss.wide.
        push_test_sym(&mut symtab, small_off, 0x11, 5, 0, 4);
        push_test_sym(&mut symtab, wide_off, 0x11, 6, 0, 32);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 1),
            SecPlan::progbits(".text", Vec::new()),
            SecPlan::nobits(".bss.small", 4).aligned(4),
            SecPlan::nobits(".bss.wide", 32).aligned(64),
        ];
        let bytes = build_test_elf(EM_AARCH64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse aligned-bss fixture");
        assert_eq!(obj.bss_align, 64, "widest bss sh_addralign is carried out");
        assert_eq!(obj.bss_size, 96, "64-aligned base plus 32 bytes");
        assert_eq!(obj.symbols[1].value, 0, "`small` at the bss base");
        assert_eq!(
            obj.symbols[2].value, 64,
            "`wide` must land on its 64-byte boundary, not at offset 4"
        );
    }

    /// Same shape as `rodata_section_lands_in_merged_data_blob`
    /// but the section is named `.rodata.str.1.1` (clang's
    /// per-string subsection layout under `-fdata-sections`).
    /// The family-name predicate matches the `.rodata.` prefix.
    #[test]
    fn rodata_str_subsection_lands_in_merged_data_blob() {
        let strtab: Vec<u8> = vec![0];
        let mut symtab = Vec::new();
        push_test_sym(&mut symtab, 0, 0, 0, 0, 0);
        // STT_SECTION on .rodata.str.1.1 (shndx=6 after NULL,
        // .shstrtab, .strtab, .symtab, .text, .data, then the
        // rodata subsection at position 7? recount: NULL=0,
        // .shstrtab=1, .strtab=2, .symtab=3, .text=4, .data=5,
        // .rodata.str.1.1=6).
        push_test_sym(&mut symtab, 0, 0x03, 6, 0, 0);
        let plans = [
            SecPlan::strtab(".strtab", strtab),
            SecPlan::symtab(".symtab", symtab, 2, 2),
            SecPlan::progbits(".text", Vec::new()),
            SecPlan::progbits(".data", vec![0u8; 4]),
            SecPlan::progbits(".rodata.str.1.1", b"hello\0".to_vec()),
        ];
        let bytes = build_test_elf(EM_AARCH64, &plans);
        let obj = parse_native_elf(&bytes).expect("parse rodata.str.1.1 fixture");
        assert_eq!(obj.machine, NativeMachine::Aarch64);
        assert_eq!(obj.data.len(), 4, "`.data` keeps only writable content");
        assert_eq!(obj.rodata, b"hello\0", "the string subsection is read-only");
        let s = &obj.symbols[1];
        assert!(matches!(s.section, NativeSymSection::RoData));
        assert_eq!(s.value, 0, "the subsection is the rodata stream's base");
    }

    /// An x86-64 shared object named `soname` whose functions carry the
    /// given `.gnu.version` entries.
    pub(crate) fn versioned_shared_object(soname: &str, functions: &[(&str, u16)]) -> Vec<u8> {
        let mut dynstr: Vec<u8> = vec![0];
        let (mut dynsym, mut versym) = (Vec::new(), vec![0u8; 2]);
        push_test_sym(&mut dynsym, 0, 0, 0, 0, 0);
        for &(name, version) in functions {
            let at = dynstr.len() as u32;
            dynstr.extend_from_slice(name.as_bytes());
            dynstr.push(0);
            push_test_sym(&mut dynsym, at, 0x12, 1, 0, 0);
            versym.extend_from_slice(&version.to_le_bytes());
        }
        let soname_off = dynstr.len() as u64;
        dynstr.extend_from_slice(soname.as_bytes());
        dynstr.push(0);
        let mut dynamic = Vec::new();
        let dyn_entry = |d_tag: i64, d_val| Elf64Dyn { d_tag, d_val };
        write_struct(&mut dynamic, &dyn_entry(DT_SONAME as i64, soname_off));
        write_struct(&mut dynamic, &dyn_entry(0, 0));
        let table = |name, sh_type, body, sh_link, sh_entsize| SecPlan {
            name,
            sh_type,
            body,
            sh_link,
            sh_info: 0,
            sh_entsize,
            sh_size_override: None,
            sh_addralign: 0,
            sh_flags: 0,
        };
        let plans = [
            SecPlan::strtab(".dynstr", dynstr),
            table(".dynsym", SHT_DYNSYM, dynsym, 2, 24),
            table(".gnu.version", SHT_GNU_VERSYM, versym, 3, 2),
            table(".dynamic", SHT_DYNAMIC, dynamic, 2, 16),
        ];
        build_test_elf(EM_X86_64, &plans)
    }

    /// An unversioned reference binds to an unversioned definition or to
    /// the default version, `name@@VER`, never to `name@VER` (GNU ld).
    #[test]
    fn a_definition_at_a_non_default_version_is_not_an_export() {
        let functions = [
            ("plain", 1),
            ("current", 2),
            ("old", 0x8002),
            ("both", 0x8002),
            ("both", 3),
        ];
        let lib = parse_shared_library(&versioned_shared_object("libv.so.1", &functions))
            .expect("parse .so");
        assert_eq!(lib.soname, "libv.so.1");
        assert_eq!(
            lib.exports.iter().collect::<Vec<_>>(),
            ["both", "current", "plain"]
        );
    }

    #[test]
    fn parse_shared_library_reads_soname_and_exports() {
        // Section layout (build_test_elf adds NULL@0, .shstrtab@1):
        //   2: .dynstr, 3: .dynsym (sh_link=2), 4: .dynamic (sh_link=2)
        let mut dynstr: Vec<u8> = vec![0];
        let foo = dynstr.len() as u32;
        dynstr.extend_from_slice(b"foo\0");
        let bar = dynstr.len() as u32;
        dynstr.extend_from_slice(b"bar\0");
        let ext = dynstr.len() as u32;
        dynstr.extend_from_slice(b"ext\0");
        let tv = dynstr.len() as u32;
        dynstr.extend_from_slice(b"tv\0");
        let soname_off = dynstr.len() as u64;
        dynstr.extend_from_slice(b"libtest.so.1\0");

        let mut dynsym = Vec::new();
        push_test_sym(&mut dynsym, 0, 0, 0, 0, 0); // null
        push_test_sym(&mut dynsym, foo, 0x12, 1, 0, 0); // GLOBAL FUNC, defined -> export
        push_test_sym(&mut dynsym, bar, 0x21, 1, 0, 0); // WEAK OBJECT, defined -> export
        push_test_sym(&mut dynsym, ext, 0x12, 0, 0, 0); // GLOBAL FUNC, SHN_UNDEF -> import, excluded
        push_test_sym(&mut dynsym, tv, 0x16, 1, 0, 0); // GLOBAL TLS, defined -> export

        let mut dynamic = Vec::new();
        write_struct(
            &mut dynamic,
            &Elf64Dyn {
                d_tag: DT_SONAME as i64,
                d_val: soname_off,
            },
        );
        write_struct(&mut dynamic, &Elf64Dyn { d_tag: 0, d_val: 0 }); // DT_NULL

        let plans = [
            SecPlan::strtab(".dynstr", dynstr),
            SecPlan {
                name: ".dynsym",
                sh_type: SHT_DYNSYM,
                body: dynsym,
                sh_link: 2,
                sh_info: 0,
                sh_entsize: (ElfClass::Elf64.sym_size() as usize) as u64,
                sh_size_override: None,
                sh_addralign: 0,
                sh_flags: 0,
            },
            SecPlan {
                name: ".dynamic",
                sh_type: SHT_DYNAMIC,
                body: dynamic,
                sh_link: 2,
                sh_info: 0,
                sh_entsize: core::mem::size_of::<Elf64Dyn>() as u64,
                sh_size_override: None,
                sh_addralign: 0,
                sh_flags: 0,
            },
        ];
        let bytes = build_test_elf(EM_X86_64, &plans);
        let lib = parse_shared_library(&bytes).expect("parse .so");
        assert_eq!(lib.soname, "libtest.so.1");
        assert!(lib.exports.contains("foo"));
        assert!(lib.exports.contains("bar"));
        assert!(!lib.exports.contains("ext")); // SHN_UNDEF is an import, not an export
        assert_eq!(lib.exports.len(), 3);
        // `foo` is STT_FUNC, `bar` is STT_OBJECT, `tv` is STT_TLS: only the
        // object is a data export, and only `tv` a thread-local one.
        assert!(lib.data_exports.contains("bar"));
        assert!(!lib.data_exports.contains("foo"));
        assert_eq!(lib.data_exports.len(), 1);
        assert_eq!(lib.tls_exports.iter().collect::<Vec<_>>(), ["tv"]);
    }
}
