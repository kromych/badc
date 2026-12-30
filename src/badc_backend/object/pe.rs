//! PE32+ image writer for Windows x86_64 and aarch64: the headers, the
//! section table and the directories the loader reads -- imports,
//! exports, base relocations, exception data and the TLS directory.

use crate::badc_backend::object::elf_abi::{STB_LOCAL, STT_FUNC};

use crate::badc_codegen::diag::Code;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::aarch64;
use super::elf_reloc_types::AbsCheck;
use super::x86_64;
use super::{AddrPart, Build, DataRegion, Machine, data_region_addr, image, nt_crt};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::layout::{round_up, write_struct};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::{GuardSlot, GuardTableSymbol};

mod emit;
mod fixups;
mod layout;
mod unwind;
use fixups::{
    patch_addr_load, patch_direct_call, patch_iat_data_load, patch_iat_lookup, patch_x86_64_disp32,
};
use unwind::build_pdata;

const IMAGE_BASE: u64 = 0x1_4000_0000;
pub(crate) const SECTION_ALIGNMENT: u32 = 0x1000;
/// The allocation granularity an image loads at, which an RVA's alignment keeps.
const MAX_SECTION_ALIGNMENT: u32 = 0x1_0000;
const FILE_ALIGNMENT: u32 = 0x200;

const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
const IMAGE_FILE_MACHINE_ARM64: u16 = 0xAA64;
const IMAGE_FILE_EXECUTABLE_IMAGE: u16 = 0x0002;
const IMAGE_FILE_DLL: u16 = 0x2000;
const IMAGE_FILE_LARGE_ADDRESS_AWARE: u16 = 0x0020;

const PE32_PLUS_MAGIC: u16 = 0x20B;
const IMAGE_SUBSYSTEM_NATIVE: u16 = 1;
const IMAGE_SUBSYSTEM_WINDOWS_GUI: u16 = 2;
const IMAGE_SUBSYSTEM_WINDOWS_CUI: u16 = 3;
const IMAGE_SUBSYSTEM_EFI_APPLICATION: u16 = 10;
const IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER: u16 = 11;
const IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER: u16 = 12;
const IMAGE_SUBSYSTEM_EFI_ROM: u16 = 13;

/// Subsystems whose loader invokes the entry point directly: NT hands
/// `NtProcessStartup` a PEB pointer; UEFI hands the entry `(EFI_HANDLE,
/// EFI_SYSTEM_TABLE *)`.
fn subsystem_uses_passthrough_entry(subsystem: u16) -> bool {
    matches!(
        subsystem,
        IMAGE_SUBSYSTEM_NATIVE
            | IMAGE_SUBSYSTEM_EFI_APPLICATION
            | IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER
            | IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER
            | IMAGE_SUBSYSTEM_EFI_ROM
    )
}
const IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA: u16 = 0x0020;
const IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE: u16 = 0x0040;
const IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY: u16 = 0x0080;
const IMAGE_DLLCHARACTERISTICS_NX_COMPAT: u16 = 0x0100;
const IMAGE_DLLCHARACTERISTICS_NO_SEH: u16 = 0x0400;
const IMAGE_DLLCHARACTERISTICS_GUARD_CF: u16 = 0x4000;
/// `GuardFlags`: the image's indirect calls are checked, and it lists its
/// valid call targets.
const IMAGE_GUARD_CF_INSTRUMENTED: u64 = 0x100;
const IMAGE_GUARD_CF_FUNCTION_TABLE_PRESENT: u64 = 0x400;

const IMAGE_SYM_CLASS_EXTERNAL: u8 = 2;
const IMAGE_SYM_TYPE_FUNCTION: u16 = 0x20;
const IMAGE_SYMBOL_SIZE: u32 = 18;

const IMAGE_SCN_CNT_CODE: u32 = 0x0000_0020;
const IMAGE_SCN_CNT_INITIALIZED_DATA: u32 = 0x0000_0040;
const IMAGE_SCN_CNT_UNINITIALIZED_DATA: u32 = 0x0000_0080;
const IMAGE_SCN_MEM_DISCARDABLE: u32 = 0x0200_0000;
const IMAGE_SCN_MEM_NOT_PAGED: u32 = 0x0800_0000;
const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const IMAGE_SCN_MEM_READ: u32 = 0x4000_0000;
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;

const IMAGE_REL_BASED_DIR64: u16 = 10 << 12;
const IMAGE_REL_BASED_HIGHLOW: u16 = 3 << 12;
const IMAGE_REL_BASED_ABSOLUTE: u16 = 0;

const NUM_DATA_DIRS: u32 = 16;

/// Section layout: every emitted PE carries `.text`, `.pdata`, `.idata`,
/// and `.rdata` (read-only data prefix + switch tables + producer
/// fingerprint; the fingerprint keeps it non-empty).
#[derive(Default)]
struct SectionPlan {
    rdata: bool,
    data: bool,
    reloc: bool,
    edata: bool,
    rsrc: bool,
    dwarf: usize,
    named: usize,
    named_code: usize,
}

impl SectionPlan {
    /// Headers the image carries: `.text`, `.pdata` and `.idata`
    /// unconditionally, plus each optional section this plan names.
    fn count(&self) -> usize {
        3 + self.rdata as usize
            + self.data as usize
            + self.reloc as usize
            + self.edata as usize
            + self.rsrc as usize
            + self.dwarf
            + self.named
            + self.named_code
    }
}

/// Family whose region held a named section's bytes, hence the
/// characteristics it takes and the offset space its extent is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NamedFamily {
    RoData,
    RelRo,
    Data,
    Bss,
}

/// A family's `len` bytes from `start` past its last named section, such as
/// the linker's init/fini arrays, placed `at` into `.rdata` or `.data`.
#[derive(Default, Clone, Copy)]
struct Tail {
    start: u32,
    len: u32,
    at: u32,
}

impl Tail {
    /// Place the run at or past `cursor` on its residue modulo `align`.
    fn place(&mut self, cursor: u32, align: u32) -> u32 {
        if self.len == 0 {
            self.at = cursor;
            return cursor;
        }
        self.at = cursor + (self.start % align + align - cursor % align) % align;
        self.at + self.len
    }
}

/// A named section given a header of its own: it leaves its family's region
/// and takes a SectionAlignment-aligned slot past `.data`.
struct NamedOut<'a> {
    name: &'a str,
    family: NamedFamily,
    start: u32,
    size: u32,
    rva: u32,
    file_off: u32,
    raw_size: u32,
}

const DOS_HEADER_AND_STUB: usize = 128; // 64 byte DOS header + 64 byte stub
const PE_SIG_SIZE: usize = 4;
const COFF_HEADER_SIZE: usize = 20;
const OPTIONAL64_HEADER_SIZE: usize = 240;
const SECTION_HEADER_SIZE: usize = 40;

/// Raw on-disk size of the PE headers (DOS + PE sig + COFF + Optional +
/// section table), rounded up to FILE_ALIGNMENT.
fn headers_raw_size(plan: &SectionPlan) -> usize {
    let unaligned = DOS_HEADER_AND_STUB
        + PE_SIG_SIZE
        + COFF_HEADER_SIZE
        + OPTIONAL64_HEADER_SIZE
        + SECTION_HEADER_SIZE * plan.count();
    (unaligned + FILE_ALIGNMENT as usize - 1) & !(FILE_ALIGNMENT as usize - 1)
}

const IMAGE_IMPORT_DESCRIPTOR_SIZE: usize = 20;
const IAT_ENTRY_SIZE: usize = 8;
const IMAGE_ORDINAL_FLAG64: u64 = 1 << 63;

const DATA_DIRECTORY_EXPORT: usize = 0;
const DATA_DIRECTORY_IMPORT: usize = 1;
const DATA_DIRECTORY_RESOURCE: usize = 2;
const DATA_DIRECTORY_EXCEPTION: usize = 3;
const DATA_DIRECTORY_BASERELOC: usize = 5;
const DATA_DIRECTORY_DEBUG: usize = 6;
const DATA_DIRECTORY_TLS: usize = 9;
const DATA_DIRECTORY_LOAD_CONFIG: usize = 10;
const DATA_DIRECTORY_IAT: usize = 12;
const DATA_DIRECTORY_DELAY_IMPORT: usize = 13;

/// `SizeOfStackReserve` and `SizeOfStackCommit` without `--stack`: the
/// initial thread's reserved range, which pages in on demand. link.exe
/// reserves 1 MiB; 8 MiB matches the glibc and Apple main-thread stacks, so
/// recursion tuned for Linux or macOS does not reach the guard page first.
const DEFAULT_STACK: (u64, u64) = (0x80_0000, 0x1000);

/// `IMAGE_DEBUG_DIRECTORY`, and the `RSDS` record's signature, GUID and
/// age ahead of the PDB path.
const IMAGE_DEBUG_DIRECTORY_SIZE: usize = 28;
const IMAGE_DEBUG_TYPE_CODEVIEW: u32 = 2;
const CV_RSDS_HEADER_SIZE: usize = 24;

pub(crate) const IMAGE_TLS_DIRECTORY64_SIZE: u32 = 40;

const ARM64_PACKED_FUNCTION_MAX_BYTES: u32 = 2047 * 4;

// Entry
// adapter. `__c5_entry` runs process startup (argc/argv via the CRT, then
// the entry, then `exit`), so the writer references only this one name; the
// CRT / kernel32 imports ride the runtime TU's `#pragma binding`.

const RT_ENTRY: &str = "__c5_entry";

/// One entry of the PE DWARF layout: the section name (`/<offset>` into the
/// COFF string table for the full `.debug_*` name), the section's RVA and
/// file offset, and the payload.
struct DwarfPeSlot {
    name: [u8; 8],
    rva: u32,
    file_off: u32,
    bytes: Vec<u8>,
}

/// RVAs, file offsets and payloads of every section, settled before any
/// byte is written.
#[derive(Default)]
struct PeLayout<'a> {
    /// `SectionAlignment`, covering every section's strictest content.
    section_align: u32,
    data_align: u32,
    ro_len: u32,
    relro_total: u32,
    relro_size: u32,
    file_data_len: u32,
    ro_head: u32,
    relro_head_len: u32,
    relro_base_in_rdata: u32,
    data_head_len: u32,
    bss_head: u32,
    bss_base_in_data: u32,
    ro_tail: Tail,
    relro_tail: Tail,
    data_tail: Tail,
    bss_tail: Tail,
    /// What `.rdata` keeps of the two read-only families once their named
    /// runs move out.
    rdata_prefix_len: u32,
    jt_base_in_rdata: u32,
    /// The unwind data the `.pdata` entries point into.
    xdata: Vec<u8>,
    xdata_base_in_rdata: u32,
    provenance: Vec<u8>,
    marker_base_in_rdata: u32,
    /// The debug directory and its CodeView record, past the marker, when
    /// the build names a PDB; filled once the PDB is written.
    debug_dir: Vec<u8>,
    debug_dir_base_in_rdata: u32,
    /// Control Flow Guard's function table, sorted RVAs, under `--guard-cf`.
    guard_table: Vec<u8>,
    guard_base_in_rdata: u32,
    rdata_size: u32,
    rdata_present: bool,
    data_present: bool,
    reloc_present: bool,
    edata_present: bool,
    dwarf_present: bool,
    text_rva: u32,
    dwarf_blobs: Vec<(alloc::borrow::Cow<'static, str>, Vec<u8>)>,
    plan: SectionPlan,
    headers_size: u32,
    text_file_off: u32,
    text_size: u32,
    text_raw_size: u32,
    pdata_rva: u32,
    pdata_file_off: u32,
    pdata_bytes: Vec<u8>,
    /// `(byte offset in .pdata, data-byte offset)` of each input entry's
    /// unwind-data address, written once the data is placed.
    pdata_info_slots: Vec<(usize, u64)>,
    /// The byte offset in `.pdata` of each entry's unwind-data address,
    /// which holds its record's offset in `xdata`.
    pdata_xdata_slots: Vec<usize>,
    pdata_raw_size: u32,
    idata_rva: u32,
    idata_file_off: u32,
    idata: IDataLayout,
    idata_raw_size: u32,
    rdata_rva: u32,
    rdata_file_off: u32,
    rdata_raw_size: u32,
    tls: TlsLayout,
    data_size: u32,
    data_vsize: u32,
    data_rva: u32,
    data_file_off: u32,
    data_raw_size: u32,
    named_out: Vec<NamedOut<'a>>,
    named_file_end: u32,
    named_rva_end: u32,
    text_abs_fields: Vec<AbsTextField>,
    reloc_rva: u32,
    reloc_file_off: u32,
    tls_sites: Vec<(usize, u64)>,
    reloc_bytes: Vec<u8>,
    reloc_raw_size: u32,
    edata_rva: u32,
    edata_file_off: u32,
    edata_bytes: Vec<u8>,
    edata_raw_size: u32,
    rsrc_rva: u32,
    rsrc_file_off: u32,
    rsrc_bytes: Vec<u8>,
    rsrc_raw_size: u32,
    pre_dwarf_end_file_off: u32,
    pre_dwarf_end_rva: u32,
    coff_strtab: Vec<u8>,
    dwarf_sections: Vec<DwarfPeSlot>,
    dwarf_end_file_off: u32,
    dwarf_end_rva: u32,
    coff_symbols: Vec<u8>,
    coff_symtab_file_off: u32,
    coff_strtab_file_off: u32,
    total_file_size: usize,
    image_size: u32,
}

impl PeLayout<'_> {
    /// The RVA and file offset where the sections laid out before `.rsrc`
    /// end.
    fn end_before_rsrc(&self) -> (u32, u32) {
        if self.edata_present {
            let rva = self.edata_rva + self.edata_bytes.len() as u32;
            (rva, self.edata_file_off + self.edata_raw_size)
        } else if self.reloc_present {
            let rva = self.reloc_rva + self.reloc_bytes.len() as u32;
            (rva, self.reloc_file_off + self.reloc_raw_size)
        } else if self.data_present || !self.named_out.is_empty() {
            (self.named_rva_end, self.named_file_end)
        } else if self.rdata_present {
            let rva = self.rdata_rva + self.rdata_size;
            (rva, self.rdata_file_off + self.rdata_raw_size)
        } else {
            let rva = self.idata_rva + self.idata.bytes.len() as u32;
            (rva, self.rdata_file_off + self.rdata_raw_size)
        }
    }
}

/// One PE image's writer. [`write`] runs the phases in order: the entry
/// stub and the import list, the section layout, the `.text` bytes with
/// every fixup applied, then the headers and each section body.
struct PeWriter<'a> {
    program: &'a Program,
    build: &'a Build,
    machine: Machine,
    target: super::Target,
    is_dll: bool,
    subsystem: u16,
    /// A kernel-mode driver, as `link.exe /DRIVER` builds one.
    driver: bool,
    passthrough_entry: bool,
    stub: EntryStub,
    /// The entry stub's offset in `.text`.
    stub_at: u32,
    /// `(name, DLL, ordinal)` per import; an ordinal replaces the name.
    imports: Vec<(String, String, Option<u16>)>,
    dlls: Vec<DllGroup>,
    /// The stub occupies a span rounded up to the alignment `build.text`'s
    /// own input sections claim; SectionAlignment covers it, so the span
    /// places `build.text[0]` on that alignment absolutely.
    text_prologue_len: u32,
    layout: PeLayout<'a>,
    text_bytes: Vec<u8>,
    jt_bytes: Vec<u8>,
    out: Vec<u8>,
}

#[cfg(test)]
pub(super) fn write(
    program: &Program,
    build: &Build,
    machine: Machine,
    target: super::Target,
) -> Result<Vec<u8>, C5Error> {
    write_with_pdb(program, build, machine, target).map(|w| w.image)
}

/// The image, and the PDB `build.pdb_path` names.
pub(super) fn write_with_pdb(
    program: &Program,
    build: &Build,
    machine: Machine,
    target: super::Target,
) -> Result<super::NativeImage, C5Error> {
    let mut w = PeWriter::new(program, build, machine, target)?;
    w.layout_code_sections()?;
    w.layout_data_sections()?;
    w.layout_reloc_and_export_sections()?;
    w.layout_dwarf_and_coff();
    w.build_text()?;
    w.emit_headers()?;
    let pdb = w.build_pdb()?;
    let native = w.subsystem == IMAGE_SUBSYSTEM_NATIVE;
    let placement = w.placement();
    let mut image = w.emit_sections()?;
    if native {
        store_checksum(&mut image);
    }
    Ok(super::NativeImage {
        image,
        pdb,
        dsym: None,
        placement,
    })
}

/// Offset of `OptionalHeader.CheckSum`: past the PE signature, the COFF
/// header and 64 bytes of the PE32+ optional header.
fn checksum_field(image: &[u8]) -> usize {
    let pe = u32::from_le_bytes([image[0x3c], image[0x3d], image[0x3e], image[0x3f]]) as usize;
    pe + 4 + 20 + 64
}

/// The PE image checksum (`CheckSumMappedFile`): the 16-bit words of the
/// file, the CheckSum field read as zero, summed with the carry folded back
/// in, plus the file length. A native-subsystem image carries it, as
/// `link.exe /DRIVER` writes it.
fn image_checksum(image: &[u8]) -> u32 {
    let field = checksum_field(image);
    let mut sum: u32 = 0;
    for (i, pair) in image.chunks(2).enumerate() {
        if (field..field + 4).contains(&(i * 2)) {
            continue;
        }
        sum += u32::from(pair[0]) | u32::from(pair.get(1).copied().unwrap_or(0)) << 8;
        sum = (sum & 0xffff) + (sum >> 16);
    }
    (sum & 0xffff) + image.len() as u32
}

fn store_checksum(image: &mut [u8]) {
    let field = checksum_field(image);
    let sum = image_checksum(image);
    image[field..field + 4].copy_from_slice(&sum.to_le_bytes());
}

impl<'a> PeWriter<'a> {
    fn new(
        program: &'a Program,
        build: &'a Build,
        machine: Machine,
        target: super::Target,
    ) -> Result<Self, C5Error> {
        use crate::badc_codegen::target::Subsystem;
        let is_dll = build.output_kind == super::OutputKind::SharedLibrary;
        let subsystem = match program.subsystem {
            Some(Subsystem::Windows) => IMAGE_SUBSYSTEM_WINDOWS_GUI,
            Some(Subsystem::Native | Subsystem::Driver) => IMAGE_SUBSYSTEM_NATIVE,
            Some(Subsystem::EfiApplication) => IMAGE_SUBSYSTEM_EFI_APPLICATION,
            Some(Subsystem::EfiBootServiceDriver) => IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER,
            Some(Subsystem::EfiRuntimeDriver) => IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER,
            Some(Subsystem::EfiRom) => IMAGE_SUBSYSTEM_EFI_ROM,
            Some(Subsystem::Console) | None => IMAGE_SUBSYSTEM_WINDOWS_CUI,
        };
        let user_dllmain = is_dll && build.dllmain_pc.is_some();
        let passthrough_entry = subsystem_uses_passthrough_entry(subsystem) && !is_dll;
        let stub = if user_dllmain || passthrough_entry {
            EntryStub::empty()
        } else {
            build_entry_stub(machine, is_dll)
        };
        // Index N becomes IAT slot N. The CRT / kernel32 entries the stub
        // relies on ride the embedded runtime TU's `#pragma binding`, so
        // they already sit in `build.imports`.
        let runtime = CRuntime::of(program.subsystem);
        let imports = image_imports(build, runtime, machine == Machine::X86_64)?;
        let dlls = group_imports_by_dll(&imports);
        let text_align = build.text_align.max(16) as u32;
        // The entry stub opens `.text`, or follows the code where the named
        // code sections open the text stream.
        let (text_prologue_len, stub_at) = match build.named_code_sections.is_empty() {
            true => (round_up(stub.bytes.len() as u32, text_align), 0),
            false => (0, round_up(build.text.len() as u32, text_align)),
        };
        Ok(PeWriter {
            program,
            build,
            machine,
            target,
            is_dll,
            subsystem,
            driver: runtime == CRuntime::Nt(true),
            passthrough_entry,
            stub,
            imports,
            dlls,
            text_prologue_len,
            stub_at,
            layout: PeLayout::default(),
            text_bytes: Vec::new(),
            jt_bytes: Vec::new(),
            out: Vec::new(),
        })
    }

    fn internal(msg: String) -> C5Error {
        C5Error::internal(&msg)
    }
}

/// Build the `.reloc` section bytes.
#[repr(C)]
#[derive(Copy, Clone)]
struct ImageExportDirectory {
    characteristics: u32,
    time_date_stamp: u32,
    major_version: u16,
    minor_version: u16,
    name_rva: u32,
    ordinal_base: u32,
    number_of_functions: u32,
    number_of_names: u32,
    address_of_functions: u32,
    address_of_names: u32,
    address_of_name_ordinals: u32,
}

const IMAGE_EXPORT_DIRECTORY_SIZE: usize = 40;
const _: () = assert!(core::mem::size_of::<ImageExportDirectory>() == IMAGE_EXPORT_DIRECTORY_SIZE);

/// Build the `.edata` section bytes for an image with exports. A
/// forwarder's slot holds the RVA of its `dll.export` string, which the
/// directory carries after the names. An export takes the ordinal `forms`
/// gives it; the others take the lowest free ones from the lowest given
/// ordinal, or from 1, in name order, as link.exe assigns them, and a
/// `NONAME` one has no name table entry.
fn build_export_directory(
    edata_rva: u32,
    exports: Vec<(String, u32)>,
    forwards: &[(String, String)],
    forms: &[crate::badc_codegen::ExportForm],
    image_name: Option<&str>,
) -> Result<Vec<u8>, C5Error> {
    let mut exports: Vec<(String, Option<u32>)> = (exports.into_iter())
        .map(|(name, rva)| (name, Some(rva)))
        .chain(forwards.iter().map(|(name, _)| (name.clone(), None)))
        .collect();
    exports.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let form = |name: &str| forms.iter().find(|f| f.name == name);
    let given: alloc::collections::BTreeSet<u32> = (exports.iter())
        .filter_map(|(n, _)| form(n)?.ordinal.map(u32::from))
        .collect();
    let base = given.first().copied().unwrap_or(1);
    let (mut taken, mut next) = (given.clone(), base);
    let ordinals: Vec<u32> = (exports.iter())
        .map(|(n, _)| match form(n).and_then(|f| f.ordinal) {
            Some(o) => u32::from(o),
            None => {
                while !taken.insert(next) {
                    next += 1;
                }
                next
            }
        })
        .collect();
    let named: Vec<usize> = (0..exports.len())
        .filter(|&i| !form(&exports[i].0).is_some_and(|f| f.noname))
        .collect();
    let funcs = ordinals.iter().map(|o| o - base + 1).max().unwrap_or(0);
    let names = named.len() as u32;
    let header_size = IMAGE_EXPORT_DIRECTORY_SIZE as u32;
    let funcs_off = header_size;
    let names_off = funcs_off + 4 * funcs;
    let ordinals_off = names_off + 4 * names;
    let strings_off = ordinals_off + 2 * names;

    // The image-name string heads the string blob, the names follow, each
    // NUL-terminated, then the forwarders' strings.
    let dll_name = image_name.unwrap_or("c5-output.dll");
    let strings_rva = edata_rva + strings_off;
    let mut out = Vec::with_capacity(strings_off as usize + dll_name.len() + 1);
    write_struct(
        &mut out,
        &ImageExportDirectory {
            characteristics: 0,
            time_date_stamp: 0,
            major_version: 0,
            minor_version: 0,
            name_rva: strings_rva,
            ordinal_base: base,
            number_of_functions: funcs,
            number_of_names: names,
            address_of_functions: edata_rva + funcs_off,
            address_of_names: edata_rva + names_off,
            address_of_name_ordinals: edata_rva + ordinals_off,
        },
    );

    let names_len: u32 = named.iter().map(|&i| exports[i].0.len() as u32 + 1).sum();
    let mut forward_rva = strings_rva + dll_name.len() as u32 + 1 + names_len;
    let mut forward_strings = Vec::new();
    let mut slots = alloc::vec![0u32; funcs as usize];
    for ((name, rva), &ordinal) in exports.iter().zip(&ordinals) {
        let rva = rva.unwrap_or_else(|| {
            let (_, to) = (forwards.iter())
                .find(|(n, _)| n == name)
                .expect("forwarded export");
            forward_strings.extend(to.bytes().chain([0]));
            let at = forward_rva;
            forward_rva += to.len() as u32 + 1;
            at
        });
        slots[(ordinal - base) as usize] = rva;
    }
    out.extend(slots.iter().flat_map(|s| s.to_le_bytes()));
    // The name pointer table is lexically ordered (the exports already
    // are); the parallel ordinal table maps each name to its slot.
    let mut cur = strings_rva + dll_name.len() as u32 + 1;
    for &i in &named {
        out.extend_from_slice(&cur.to_le_bytes());
        cur += exports[i].0.len() as u32 + 1;
    }
    for &i in &named {
        out.extend_from_slice(&((ordinals[i] - base) as u16).to_le_bytes());
    }
    out.extend_from_slice(dll_name.as_bytes());
    out.push(0);
    for &i in &named {
        out.extend_from_slice(exports[i].0.as_bytes());
        out.push(0);
    }
    out.extend(forward_strings);

    Ok(out)
}

/// `ro_len` is the `.rdata`-resident prefix of the data-byte space; slot
/// offsets are `.data`-relative past it.
struct AbsTextField {
    site_off: usize,
    site_rva: u32,
    width: u32,
    check: AbsCheck,
    target_rva: i64,
}

/// Width and overflow rule of the field a relocation type writes `S + A`
/// into. badc's relocatable format is ELF ET_REL on every target, so a PE
/// image's inputs carry ELF relocation numbers.
fn abs_field(machine: Machine, rtype: u32) -> Option<(u32, AbsCheck)> {
    use super::elf_reloc_types::{aarch64_abs_field, x86_64_abs_field};
    match machine {
        Machine::X86_64 => x86_64_abs_field(rtype),
        Machine::Aarch64 => aarch64_abs_field(rtype),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_reloc_section(
    data_rva: u32,
    data_off_to_rva: &dyn Fn(u32) -> u32,
    tls_layout: &TlsLayout,
    tls_directory_rva: Option<u32>,
    tls_callbacks: bool,
    data_relocs: &[crate::badc_codegen::program::DataReloc],
    code_relocs: &[crate::badc_codegen::program::CodeReloc],
    label_relocs: &[crate::badc_codegen::LabelReloc],
    image_base_slots: &[crate::badc_codegen::ImageBaseSlot],
    text_abs_fields: &[AbsTextField],
    tls_sites: &[(usize, u64)],
) -> Vec<u8> {
    use alloc::collections::BTreeMap;
    let mut by_page: BTreeMap<u32, Vec<(u32, u16)>> = BTreeMap::new();
    let mut add = |rva: u32, kind: u16| {
        by_page
            .entry(rva & !0xFFF)
            .or_default()
            .push((rva & 0xFFF, kind));
    };
    if let Some(dir_rva) = tls_directory_rva {
        // The data, index and callback addresses.
        let fields = if tls_callbacks { 4 } else { 3 };
        for k in 0..fields {
            add(dir_rva + k * 8, IMAGE_REL_BASED_DIR64);
        }
        let template_rva = data_rva + tls_layout.tls_init_offset_in_data;
        for &(off, _) in tls_sites {
            add(template_rva + off as u32, IMAGE_REL_BASED_DIR64);
        }
    }
    for r in data_relocs {
        add(data_off_to_rva(r.data_offset as u32), IMAGE_REL_BASED_DIR64);
    }
    for r in code_relocs {
        add(data_off_to_rva(r.data_offset as u32), IMAGE_REL_BASED_DIR64);
    }
    // `&&label` initializers hold a code pointer in the data stream, and
    // `&__ImageBase` the image's own address, so they take the same entry.
    for off in (label_relocs.iter().map(|r| r.data_offset))
        .chain(image_base_slots.iter().map(|s| s.data_offset))
    {
        add(data_off_to_rva(off as u32), IMAGE_REL_BASED_DIR64);
    }
    // Absolute fields in the code section. `.reloc` covers every section,
    // so the loader rebases these like a data pointer; the entry type
    // follows the field's width.
    for f in text_abs_fields {
        let kind = if f.width == 8 {
            IMAGE_REL_BASED_DIR64
        } else {
            IMAGE_REL_BASED_HIGHLOW
        };
        add(f.site_rva, kind);
    }

    let mut out = Vec::new();
    for (page_rva, mut entries) in by_page {
        entries.sort_unstable();
        // Each entry is u16; SizeOfBlock must be 4-byte aligned.
        let needs_pad = !entries.len().is_multiple_of(2);
        let total_entries = entries.len() + if needs_pad { 1 } else { 0 };
        let size_of_block = 8 + total_entries as u32 * 2;
        out.extend_from_slice(&page_rva.to_le_bytes());
        out.extend_from_slice(&size_of_block.to_le_bytes());
        for (off, kind) in entries {
            let entry = kind | off as u16;
            out.extend_from_slice(&entry.to_le_bytes());
        }
        if needs_pad {
            out.extend_from_slice(&IMAGE_REL_BASED_ABSOLUTE.to_le_bytes());
        }
    }
    out
}

/// Per-`.data` offsets for the trio of TLS support structures (the
/// `_tls_index` slot, the `IMAGE_TLS_DIRECTORY64`, and the initialized TLS
/// image).
#[derive(Default)]
struct TlsLayout {
    tls_blob_size: u32,
    tls_index_offset_in_data: u32,
    directory_offset_in_data: u32,
    tls_init_offset_in_data: u32,
}

/// Whether the image carries a TLS directory: for its thread-local data,
/// its TLS callbacks, or a unit naming `_tls_used`.
fn tls_directory_present(build: &Build) -> bool {
    let f = &build.init_fini_arrays;
    build.tls_len() > 0 || f.tls_callbacks.is_some() || f.tls_directory.is_some()
}

fn compute_tls_layout(build: &Build, writable_data_size: u32) -> TlsLayout {
    if !tls_directory_present(build) {
        return TlsLayout {
            tls_blob_size: 0,
            tls_index_offset_in_data: 0,
            directory_offset_in_data: 0,
            tls_init_offset_in_data: 0,
        };
    }
    let user_data_end = writable_data_size;
    let tls_index_offset = round_up(user_data_end, 4);
    let directory_offset = round_up(tls_index_offset + 4, 8);
    let own_directory = match build.init_fini_arrays.tls_directory {
        Some(_) => 0,
        None => IMAGE_TLS_DIRECTORY64_SIZE,
    };
    let tls_init_offset = directory_offset + own_directory;
    // The whole block is the template (`tls_directory`), so TLS adds
    // `tls_len()` bytes to `.data` whatever `tls_init_size` is.
    let total = tls_init_offset + build.tls_len() as u32;
    TlsLayout {
        tls_blob_size: total - user_data_end,
        tls_index_offset_in_data: tls_index_offset,
        directory_offset_in_data: directory_offset,
        tls_init_offset_in_data: tls_init_offset,
    }
}

/// Patch the TLS-index lookup at `instr_offset`.
fn patch_tls_index_lookup(
    machine: Machine,
    text: &mut [u8],
    instr_offset_in_text: u32,
    text_section_rva: u32,
    target_rva: i64,
) -> Result<(), C5Error> {
    let instr_rva = text_section_rva + instr_offset_in_text;
    match machine {
        Machine::X86_64 => {
            let after_rva = instr_rva + 6;
            patch_x86_64_disp32(
                text,
                (instr_offset_in_text + 2) as usize,
                after_rva,
                target_rva,
            )
        }
        Machine::Aarch64 => {
            patch_aarch64_adrp_ldr32(text, instr_offset_in_text, instr_rva, target_rva)
        }
    }
}

/// AArch64 `adrp xd, _; ldr wd, [xd, #_]` patcher -- mirrors
/// [`fixups::patch_aarch64_adrp_ldr`] but for the 32-bit (`ldr w`) load form used
/// by the TLS-index lookup.
fn patch_aarch64_adrp_ldr32(
    text: &mut [u8],
    adrp_offset_in_text: u32,
    adrp_rva: u32,
    target_rva: i64,
) -> Result<(), C5Error> {
    aarch64::patch::patch_slot_load(
        text,
        adrp_offset_in_text as usize,
        adrp_rva as i64,
        target_rva,
        aarch64::patch::SlotWidth::W32,
    )
    .map_err(|e| C5Error::internal(e.describe("PE: aarch64 TLS index")))
}

/// On-disk shape of the DOS header + 64-byte stub.
#[repr(C)]
#[derive(Copy, Clone)]
struct DosHeader {
    e_magic: [u8; 2],             // "MZ"
    _padding_to_lfanew: [u8; 58], // bytes 2..60 left zero
    e_lfanew: u32,                // file offset of the PE signature (== 128)
    _stub: [u8; 64],              // 64-byte real-mode stub, all zeros
}

const _: () = assert!(core::mem::size_of::<DosHeader>() == DOS_HEADER_AND_STUB);

/// COFF File Header (NT-style).
#[repr(C)]
#[derive(Copy, Clone)]
struct CoffHeader {
    machine: u16,
    number_of_sections: u16,
    time_date_stamp: u32,
    pointer_to_symbol_table: u32,
    number_of_symbols: u32,
    size_of_optional_header: u16,
    characteristics: u16,
}

const _: () = assert!(core::mem::size_of::<CoffHeader>() == COFF_HEADER_SIZE);

/// One slot of the Optional Header's Data Directories array (16 fixed
/// slots: Export, Import, Resource, Exception, ..., IAT, ...).
#[repr(C)]
#[derive(Copy, Clone)]
struct DataDirectoryEntry {
    rva: u32,
    size: u32,
}

/// PE32+ Optional Header (240 bytes).
#[repr(C)]
#[derive(Copy, Clone)]
struct OptionalHeader64 {
    magic: u16,
    major_linker_version: u8,
    minor_linker_version: u8,
    size_of_code: u32,
    size_of_initialized_data: u32,
    size_of_uninitialized_data: u32,
    address_of_entry_point: u32,
    base_of_code: u32,
    image_base: u64,
    section_alignment: u32,
    file_alignment: u32,
    major_operating_system_version: u16,
    minor_operating_system_version: u16,
    major_image_version: u16,
    minor_image_version: u16,
    major_subsystem_version: u16,
    minor_subsystem_version: u16,
    win32_version_value: u32,
    size_of_image: u32,
    size_of_headers: u32,
    checksum: u32,
    subsystem: u16,
    dll_characteristics: u16,
    size_of_stack_reserve: u64,
    size_of_stack_commit: u64,
    size_of_heap_reserve: u64,
    size_of_heap_commit: u64,
    loader_flags: u32,
    number_of_rva_and_sizes: u32,
    data_directory: [DataDirectoryEntry; NUM_DATA_DIRS as usize],
}

const _: () = assert!(core::mem::size_of::<OptionalHeader64>() == OPTIONAL64_HEADER_SIZE);

/// One section table entry (40 bytes).
#[repr(C)]
#[derive(Copy, Clone)]
struct SectionHeaderRaw {
    name: [u8; 8],
    virtual_size: u32,
    virtual_address: u32,
    size_of_raw_data: u32,
    pointer_to_raw_data: u32,
    pointer_to_relocations: u32,
    pointer_to_line_numbers: u32,
    number_of_relocations: u16,
    number_of_line_numbers: u16,
    characteristics: u32,
}

const _: () = assert!(core::mem::size_of::<SectionHeaderRaw>() == SECTION_HEADER_SIZE);

fn write_dos_header_and_stub(out: &mut Vec<u8>) {
    write_struct(
        out,
        &DosHeader {
            e_magic: *b"MZ",
            _padding_to_lfanew: [0; 58],
            e_lfanew: DOS_HEADER_AND_STUB as u32,
            _stub: [0; 64],
        },
    );
}

fn write_pe_signature(out: &mut Vec<u8>) {
    out.extend_from_slice(b"PE\0\0");
}

#[allow(clippy::too_many_arguments)]
fn write_coff_header(
    out: &mut Vec<u8>,
    optional_header_size: usize,
    machine: Machine,
    n_sections: usize,
    coff_symtab_file_off: u32,
    n_coff_symbols: u32,
    coff_strtab_file_off: u32,
    is_dll: bool,
) {
    let _ = coff_strtab_file_off;
    let machine_id = match machine {
        Machine::X86_64 => IMAGE_FILE_MACHINE_AMD64,
        Machine::Aarch64 => IMAGE_FILE_MACHINE_ARM64,
    };
    let mut characteristics = IMAGE_FILE_EXECUTABLE_IMAGE | IMAGE_FILE_LARGE_ADDRESS_AWARE;
    if is_dll {
        characteristics |= IMAGE_FILE_DLL;
    }
    write_struct(
        out,
        &CoffHeader {
            machine: machine_id,
            number_of_sections: n_sections as u16,
            time_date_stamp: 0,
            // PE images carry a COFF strtab at the file tail so the long
            // DWARF section names ("/<offset>") resolve.
            pointer_to_symbol_table: coff_symtab_file_off,
            number_of_symbols: n_coff_symbols,
            size_of_optional_header: optional_header_size as u16,
            characteristics,
        },
    );
}

struct OptionalHeaderInputs {
    entry_rva: u32,
    base_of_code: u32,
    section_alignment: u32,
    size_of_code: u32,
    size_of_initialized_data: u32,
    size_of_image: u32,
    size_of_headers: u32,
    import_table_rva: u32,
    import_table_size: u32,
    exception_table_rva: u32,
    exception_table_size: u32,
    base_reloc_rva: u32,
    base_reloc_size: u32,
    iat_rva: u32,
    iat_size: u32,
    /// The delay-load descriptor table's RVA and size.
    delay_import: (u32, u32),
    tls_table_rva: u32,
    tls_table_size: u32,
    /// `_load_config_used`'s RVA and the size its first field states.
    load_config: (u32, u32),
    export_table_rva: u32,
    export_table_size: u32,
    resource_table_rva: u32,
    resource_table_size: u32,
    /// `SizeOfStackReserve` and `SizeOfStackCommit`.
    stack: (u64, u64),
    force_integrity: bool,
    guard_cf: bool,
    debug_rva: u32,
    debug_size: u32,
    subsystem: u16,
}

fn write_optional_header(out: &mut Vec<u8>, inp: OptionalHeaderInputs) {
    // OS version 4.0, Subsystem 5.2: copied from mingw's minimal exe.
    // Bumping to 10.0 (which we tried first) caused CreateProcess to reject
    // our images with ERROR_BAD_EXE_FORMAT on real Windows, even though
    // wine on Linux tolerated it.
    let integrity = if inp.force_integrity {
        IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY
    } else {
        0
    };
    let guard = if inp.guard_cf {
        IMAGE_DLLCHARACTERISTICS_GUARD_CF
    } else {
        0
    };
    let dll_chars = IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE
        | IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA
        | IMAGE_DLLCHARACTERISTICS_NX_COMPAT
        | IMAGE_DLLCHARACTERISTICS_NO_SEH
        | integrity
        | guard;

    let mut data_directory = [DataDirectoryEntry { rva: 0, size: 0 }; NUM_DATA_DIRS as usize];
    data_directory[DATA_DIRECTORY_IMPORT] = DataDirectoryEntry {
        rva: inp.import_table_rva,
        size: inp.import_table_size,
    };
    data_directory[DATA_DIRECTORY_EXPORT] = DataDirectoryEntry {
        rva: inp.export_table_rva,
        size: inp.export_table_size,
    };
    data_directory[DATA_DIRECTORY_RESOURCE] = DataDirectoryEntry {
        rva: inp.resource_table_rva,
        size: inp.resource_table_size,
    };
    data_directory[DATA_DIRECTORY_EXCEPTION] = DataDirectoryEntry {
        rva: inp.exception_table_rva,
        size: inp.exception_table_size,
    };
    data_directory[DATA_DIRECTORY_BASERELOC] = DataDirectoryEntry {
        rva: inp.base_reloc_rva,
        size: inp.base_reloc_size,
    };
    data_directory[DATA_DIRECTORY_TLS] = DataDirectoryEntry {
        rva: inp.tls_table_rva,
        size: inp.tls_table_size,
    };
    data_directory[DATA_DIRECTORY_LOAD_CONFIG] = DataDirectoryEntry {
        rva: inp.load_config.0,
        size: inp.load_config.1,
    };
    data_directory[DATA_DIRECTORY_DEBUG] = DataDirectoryEntry {
        rva: inp.debug_rva,
        size: inp.debug_size,
    };
    data_directory[DATA_DIRECTORY_IAT] = DataDirectoryEntry {
        rva: inp.iat_rva,
        size: inp.iat_size,
    };
    data_directory[DATA_DIRECTORY_DELAY_IMPORT] = DataDirectoryEntry {
        rva: inp.delay_import.0,
        size: inp.delay_import.1,
    };

    write_struct(
        out,
        &OptionalHeader64 {
            magic: PE32_PLUS_MAGIC,
            major_linker_version: 14,
            minor_linker_version: 0,
            size_of_code: inp.size_of_code,
            size_of_initialized_data: inp.size_of_initialized_data,
            size_of_uninitialized_data: 0,
            address_of_entry_point: inp.entry_rva,
            base_of_code: inp.base_of_code,
            image_base: IMAGE_BASE,
            section_alignment: inp.section_alignment,
            file_alignment: FILE_ALIGNMENT,
            // Windows 6.0 (Vista) is the earliest version that supports the
            // modern PE security characteristics this image opts into
            // (DYNAMIC_BASE + NX_COMPAT + HIGH_ENTROPY_VA). The previous
            // 4.0 / 5.2 values (NT 4.0 + Windows Server 2003) leave the
            // loader in a legacy code path that refuses to dispatch
            // HIGH_ENTROPY_VA images on real Windows 10+; wine ignored the
            // field and ran the binary anyway.
            major_operating_system_version: 6,
            minor_operating_system_version: 0,
            major_image_version: 0,
            minor_image_version: 0,
            major_subsystem_version: 6,
            minor_subsystem_version: 0,
            win32_version_value: 0,
            size_of_image: inp.size_of_image,
            size_of_headers: inp.size_of_headers,
            checksum: 0,
            subsystem: inp.subsystem,
            dll_characteristics: dll_chars,
            size_of_stack_reserve: inp.stack.0,
            size_of_stack_commit: inp.stack.1,
            size_of_heap_reserve: 0x10_0000,
            size_of_heap_commit: 0x1000,
            loader_flags: 0,
            number_of_rva_and_sizes: NUM_DATA_DIRS,
            data_directory,
        },
    );
}

/// Caller-side view of a section the writer is about to emit.
struct SectionHeader {
    name: [u8; 8],
    virtual_size: u32,
    virtual_address: u32,
    size_of_raw_data: u32,
    pointer_to_raw_data: u32,
    characteristics: u32,
}

/// A section header's name field: the name's first eight bytes.
fn header_name(name: &str) -> [u8; 8] {
    let mut out = [0u8; 8];
    let n = name.len().min(8);
    out[..n].copy_from_slice(&name.as_bytes()[..n]);
    out
}

fn write_section_headers(out: &mut Vec<u8>, sections: &[SectionHeader]) {
    for sec in sections {
        write_struct(
            out,
            &SectionHeaderRaw {
                name: sec.name,
                virtual_size: sec.virtual_size,
                virtual_address: sec.virtual_address,
                size_of_raw_data: sec.size_of_raw_data,
                pointer_to_raw_data: sec.pointer_to_raw_data,
                pointer_to_relocations: 0,
                pointer_to_line_numbers: 0,
                number_of_relocations: 0,
                number_of_line_numbers: 0,
                characteristics: sec.characteristics,
            },
        );
    }
}

struct DllGroup {
    dll_name: String,
    members: Vec<usize>,
}

/// Where an image of a subsystem takes the C runtime from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CRuntime {
    /// msvcrt.dll or ucrtbase.dll, loaded in user mode.
    User,
    /// [`nt_crt::module`]: a driver's (`true`) or a native application's.
    Nt(bool),
    /// None: firmware loads an EFI image and no DLL beside it.
    Absent,
}

impl CRuntime {
    fn of(subsystem: Option<crate::badc_codegen::target::Subsystem>) -> Self {
        use crate::badc_codegen::target::Subsystem as S;
        match subsystem {
            Some(S::Driver) => CRuntime::Nt(true),
            Some(S::Native) => CRuntime::Nt(false),
            Some(S::EfiApplication | S::EfiBootServiceDriver | S::EfiRuntimeDriver | S::EfiRom) => {
                CRuntime::Absent
            }
            Some(S::Windows | S::Console) | None => CRuntime::User,
        }
    }
}

/// `(name, DLL, ordinal)` per import of `build`. A native-subsystem image
/// cannot load the user-mode C runtime and takes what it imports from
/// msvcrt.dll or ucrtbase.dll, `__C_specific_handler` among it, by name from
/// [`nt_crt::module`]; a name that module does not export is undefined, as is
/// every C runtime name an EFI image imports. Stream functions imported from
/// two C runtimes are an error.
fn image_imports(
    build: &Build,
    runtime: CRuntime,
    x64: bool,
) -> Result<Vec<(String, String, Option<u16>)>, C5Error> {
    use crate::badc_codegen::diag::{Diagnostic, Level};
    let mut undefined = Vec::new();
    let mut refuse = |name: &str, why: String| {
        let text = format!("undefined reference to `{name}`: {why}");
        let error = Diagnostic::new(Code::UNDEFINED_SYMBOL, Level::Error, None, text);
        undefined.push(error);
    };
    let imports: Vec<(String, String, Option<u16>)> = (build.imports.imports.iter())
        .map(|imp| {
            let dll = &build.imports.dylibs[imp.dylib_index].path;
            let c_runtime = ["msvcrt.dll", "ucrtbase.dll"]
                .iter()
                .any(|d| dll.eq_ignore_ascii_case(d));
            match runtime {
                CRuntime::Nt(driver) if c_runtime => {
                    if !nt_crt::exports(driver, x64, &imp.real_symbol) {
                        let image = if driver {
                            "a driver"
                        } else {
                            "a native application"
                        };
                        let module = nt_crt::module(driver);
                        let why = format!(
                            "{image} takes the C runtime from {module}, which does not export it"
                        );
                        refuse(&imp.real_symbol, why);
                    }
                    (imp.real_symbol.clone(), nt_crt::module(driver).into(), None)
                }
                CRuntime::Absent if c_runtime => {
                    refuse(&imp.real_symbol, "an EFI image has no C runtime".into());
                    (imp.real_symbol.clone(), dll.clone(), imp.ordinal)
                }
                _ => (imp.real_symbol.clone(), dll.clone(), imp.ordinal),
            }
        })
        .collect();
    let pairs = imports.iter().map(|(n, d, _)| (n.as_str(), d.as_str()));
    if let Some(((a, a_dll), (b, b_dll))) = super::crt_streams::split(pairs) {
        let text = format!(
            "the image takes the C runtime's streams from two DLLs: `{a}` from {a_dll} and \
             `{b}` from {b_dll}, whose FILEs differ"
        );
        undefined.push(Diagnostic::new(Code::LINK, Level::Error, None, text));
    }
    if undefined.is_empty() {
        Ok(imports)
    } else {
        Err(C5Error::Compile(undefined))
    }
}

fn group_imports_by_dll(imports: &[(String, String, Option<u16>)]) -> Vec<DllGroup> {
    let mut groups: Vec<DllGroup> = Vec::new();
    for (idx, (_, dll, _)) in imports.iter().enumerate() {
        if let Some(g) = groups.iter_mut().find(|g| g.dll_name == *dll) {
            g.members.push(idx);
        } else {
            groups.push(DllGroup {
                dll_name: dll.clone(),
                members: vec![idx],
            });
        }
    }
    groups
}

#[derive(Default)]
struct IDataLayout {
    bytes: Vec<u8>,
    import_directory_rva: u32,
    import_directory_size: u32,
    iat_rva_base: u32,
    iat_size: u32,
    iat_rva_for_import: Vec<u32>,
}

fn plan_idata(
    dlls: &[DllGroup],
    imports: &[(String, String, Option<u16>)],
    hints: &alloc::collections::BTreeMap<String, u16>,
    base_rva: u32,
) -> IDataLayout {
    let n_dlls = dlls.len();
    let n_imports = imports.len();

    let import_dir_off: usize = 0;
    let import_dir_size = (n_dlls + 1) * IMAGE_IMPORT_DESCRIPTOR_SIZE;

    // The IAT entries are 8-byte u64s, and the aarch64 LDR immediate is
    // scaled by 8 (so the in-page byte offset must be 8-aligned).
    let iat_off = round_up(import_dir_off + import_dir_size, 8);
    let iat_size = dlls
        .iter()
        .map(|g| (g.members.len() + 1) * IAT_ENTRY_SIZE)
        .sum::<usize>();

    let ilt_off = iat_off + iat_size;
    let ilt_size = iat_size; // mirror of IAT

    let hint_table_off = ilt_off + ilt_size;
    let mut hint_table_size = 0usize;
    let mut hint_offsets: Vec<usize> = Vec::with_capacity(n_imports);
    for (sym, _, ordinal) in imports {
        hint_offsets.push(hint_table_off + hint_table_size);
        if ordinal.is_some() {
            continue;
        }
        hint_table_size += 2 + sym.len() + 1;
        if hint_table_size & 1 != 0 {
            hint_table_size += 1; // align to 2
        }
    }

    let dll_strings_off = hint_table_off + hint_table_size;
    let mut dll_strings_size = 0usize;
    let mut dll_name_offsets: Vec<usize> = Vec::with_capacity(n_dlls);
    for g in dlls {
        dll_name_offsets.push(dll_strings_off + dll_strings_size);
        dll_strings_size += g.dll_name.len() + 1;
    }

    let total = dll_strings_off + dll_strings_size;
    let mut bytes = vec![0u8; total];

    let mut group_iat_offsets: Vec<usize> = Vec::with_capacity(n_dlls);
    let mut group_ilt_offsets: Vec<usize> = Vec::with_capacity(n_dlls);
    {
        let mut iat_cur = 0usize;
        let mut ilt_cur = 0usize;
        for g in dlls {
            group_iat_offsets.push(iat_cur);
            group_ilt_offsets.push(ilt_cur);
            iat_cur += (g.members.len() + 1) * IAT_ENTRY_SIZE;
            ilt_cur += (g.members.len() + 1) * IAT_ENTRY_SIZE;
        }
    }

    for (g_idx, group) in dlls.iter().enumerate() {
        let _ = group; // descriptor just needs the indexed offsets below
        let off = import_dir_off + g_idx * IMAGE_IMPORT_DESCRIPTOR_SIZE;
        let ilt_rva = base_rva + (ilt_off + group_ilt_offsets[g_idx]) as u32;
        let iat_rva = base_rva + (iat_off + group_iat_offsets[g_idx]) as u32;
        let name_rva = base_rva + dll_name_offsets[g_idx] as u32;
        bytes[off..off + 4].copy_from_slice(&ilt_rva.to_le_bytes()); // OriginalFirstThunk
        bytes[off + 4..off + 8].copy_from_slice(&0u32.to_le_bytes()); // TimeDateStamp
        bytes[off + 8..off + 12].copy_from_slice(&0u32.to_le_bytes()); // ForwarderChain
        bytes[off + 12..off + 16].copy_from_slice(&name_rva.to_le_bytes()); // Name
        bytes[off + 16..off + 20].copy_from_slice(&iat_rva.to_le_bytes()); // FirstThunk
    }

    // Write IAT and ILT entries. We layout the IAT so that
    // import_index N (in the global list) lives in slot [iat_off +
    // offset_to_global_index(N)], where the offset is chosen so the global
    // ordering is preserved (program imports first, then stub-only
    // imports).
    let mut iat_slot_for_global_index: Vec<usize> = vec![0; n_imports];
    for (g_idx, g) in dlls.iter().enumerate() {
        for (member_pos, &global_idx) in g.members.iter().enumerate() {
            iat_slot_for_global_index[global_idx] =
                iat_off + group_iat_offsets[g_idx] + member_pos * IAT_ENTRY_SIZE;
        }
    }
    for (g_idx, group) in dlls.iter().enumerate() {
        for (member_pos, &global_idx) in group.members.iter().enumerate() {
            let entry = match imports[global_idx].2 {
                Some(ordinal) => IMAGE_ORDINAL_FLAG64 | u64::from(ordinal),
                None => u64::from(base_rva + hint_offsets[global_idx] as u32),
            };
            let iat_slot = iat_off + group_iat_offsets[g_idx] + member_pos * IAT_ENTRY_SIZE;
            let ilt_slot = ilt_off + group_ilt_offsets[g_idx] + member_pos * IAT_ENTRY_SIZE;
            bytes[iat_slot..iat_slot + IAT_ENTRY_SIZE].copy_from_slice(&entry.to_le_bytes());
            bytes[ilt_slot..ilt_slot + IAT_ENTRY_SIZE].copy_from_slice(&entry.to_le_bytes());
        }
    }

    // The hint the import library gives, which the loader tries first.
    for (i, (sym, _, _)) in imports.iter().enumerate().filter(|(_, i)| i.2.is_none()) {
        let off = hint_offsets[i];
        let hint = hints.get(sym).copied().unwrap_or(0);
        bytes[off..off + 2].copy_from_slice(&hint.to_le_bytes());
        bytes[off + 2..off + 2 + sym.len()].copy_from_slice(sym.as_bytes());
    }

    for (g_idx, g) in dlls.iter().enumerate() {
        let off = dll_name_offsets[g_idx];
        bytes[off..off + g.dll_name.len()].copy_from_slice(g.dll_name.as_bytes());
    }

    let iat_rva_for_import: Vec<u32> = iat_slot_for_global_index
        .iter()
        .map(|off| base_rva + *off as u32)
        .collect();

    // With no imported DLLs the descriptor block is a lone zero terminator
    // and the IAT is empty. Pointing the Import data directory at that
    // descriptor with a zero-size IAT directory is rejected by the Windows
    // loader (ERROR_INVALID_PARAMETER) even though wine accepts it, so
    // leave both directories empty (RVA = 0, size = 0) in that case.
    let (import_directory_rva, import_directory_size, iat_rva_base, iat_size) = if n_dlls == 0 {
        (0, 0, 0, 0)
    } else {
        (
            base_rva + import_dir_off as u32,
            import_dir_size as u32,
            base_rva + iat_off as u32,
            iat_size as u32,
        )
    };

    IDataLayout {
        bytes,
        import_directory_rva,
        import_directory_size,
        iat_rva_base,
        iat_size,
        iat_rva_for_import,
    }
}

struct EntryStub {
    bytes: Vec<u8>,
    direct_call_runtime: Vec<(u32, &'static str)>,
    direct_call_main_offset: Option<u32>,
    /// The arm64 steps of its prologue, one per instruction from its start.
    a64_prologue: Vec<crate::badc_codegen::A64Step>,
    /// The x86_64 steps of its prologue, each with the offset past it.
    x64_prologue: Vec<(u32, crate::badc_codegen::PrologueStep)>,
}

impl EntryStub {
    fn empty() -> Self {
        Self {
            bytes: Vec::new(),
            direct_call_runtime: Vec::new(),
            direct_call_main_offset: None,
            a64_prologue: Vec::new(),
            x64_prologue: Vec::new(),
        }
    }
}

/// Native offset within `build.text` of a runtime helper the entry stub
/// direct-calls.
fn runtime_symbol_offset(build: &Build, name: &str) -> Result<u32, C5Error> {
    let idx = build
        .func_names
        .iter()
        .position(|n| n == name)
        .ok_or_else(|| {
            C5Error::hard(
                Code::UNDEFINED_SYMBOL,
                format!(
                    "PE entry stub references `{name}`, which the linked runtime does not define"
                ),
            )
        })?;
    let ent_pc = build.func_ent_pcs[idx];
    Ok(build.pc_to_native[ent_pc] as u32)
}

fn build_entry_stub(machine: Machine, is_dll: bool) -> EntryStub {
    if is_dll {
        return build_dllmain_stub(machine);
    }
    // The main / wmain / WinMain / wWinMain distinction lives in
    // `__c5_entry` (gated by `__BADC_WIN_WINMAIN__` / `__BADC_WIN_WIDE__`
    // in the runtime TU, following the entry symbol), so the adapter is
    // uniform across subsystems.
    build_entry_adapter(machine)
}

/// Minimal `DllMain` for shared-library output.
fn build_dllmain_stub(machine: Machine) -> EntryStub {
    let bytes = match machine {
        Machine::X86_64 => vec![0xB8, 0x01, 0x00, 0x00, 0x00, 0xC3],
        Machine::Aarch64 => {
            let mov = aarch64::enc_movz(aarch64::Reg::X0, 1, 0);
            let ret_word = aarch64::enc_ret(aarch64::Reg::X30);
            let mut b = Vec::with_capacity(8);
            b.extend_from_slice(&mov.word.to_le_bytes());
            b.extend_from_slice(&ret_word.word.to_le_bytes());
            b
        }
    };
    EntryStub {
        bytes,
        direct_call_runtime: Vec::new(),
        direct_call_main_offset: None,
        a64_prologue: Vec::new(),
        x64_prologue: Vec::new(),
    }
}

/// The executable entry adapter -- a minimal per-arch shim that loads the
/// initial stack pointer and the image-base offset into the first two
/// argument registers and calls `__c5_entry`.
fn build_entry_adapter(machine: Machine) -> EntryStub {
    match machine {
        Machine::X86_64 => {
            let mut bytes: Vec<u8> = Vec::with_capacity(16);
            bytes.extend_from_slice(&[0x48, 0x89, 0xE1]); // mov rcx, rsp
            bytes.extend_from_slice(&[0x48, 0x83, 0xEC, 0x28]); // sub rsp, 0x28
            bytes.extend_from_slice(&[0x31, 0xD2]); // xor edx, edx
            let call_off = bytes.len() as u32;
            bytes.extend_from_slice(&[0xE8, 0, 0, 0, 0]); // call __c5_entry
            bytes.extend_from_slice(&[0x0F, 0x0B]); // ud2
            // The unwinder steps out of the stub to the loader's caller
            // only through a record of the allocation.
            EntryStub {
                bytes,
                direct_call_runtime: vec![(call_off, RT_ENTRY)],
                direct_call_main_offset: None,
                a64_prologue: Vec::new(),
                x64_prologue: vec![(7, crate::badc_codegen::PrologueStep::Alloc(0x28))],
            }
        }
        // A frame record first, as the CRT's entry has one, so a stack walk
        // from `__c5_entry` reaches the loader's caller; the call does not
        // return, so the record states no epilogue.
        Machine::Aarch64 => {
            use super::aarch64 as a;
            use crate::badc_codegen::A64Step;
            let mut bytes: Vec<u8> = Vec::with_capacity(24);
            a::put(
                &mut bytes,
                a::enc_stp_pre(a::Reg::X29, a::Reg::X30, a::Reg::SP, -16),
            );
            a::put(&mut bytes, a::enc_add_imm(a::Reg::X29, a::Reg::SP, 0));
            a::put(&mut bytes, a::enc_add_imm(a::Reg::X0, a::Reg::SP, 16));
            a::put(&mut bytes, a::enc_movz(a::Reg::X1, 0, 0));
            let bl_off = bytes.len() as u32;
            a::put(&mut bytes, a::enc_bl(0)); // patched to __c5_entry
            a::put(&mut bytes, a::enc_brk(1));
            EntryStub {
                bytes,
                direct_call_runtime: vec![(bl_off, RT_ENTRY)],
                direct_call_main_offset: None,
                a64_prologue: vec![A64Step::SaveFpLrX(16), A64Step::SetFp],
                x64_prologue: Vec::new(),
            }
        }
    }
}

/// `.pdata` builder result: the RUNTIME_FUNCTION array alone, which the
/// exception directory covers, and the unwind data it points into, which
/// goes to `.rdata` as link.exe and lld-link place `.xdata`.
struct Pdata {
    bytes: Vec<u8>,
    /// Where an input entry's unwind-data RVA goes, and its data offset.
    info_slots: Vec<(usize, u64)>,
    /// The unwind data, 4-byte aligned records.
    xdata: Vec<u8>,
    /// Where an entry's unwind-data RVA goes, holding the record's offset
    /// in `xdata` until the writer adds the RVA it places `xdata` at.
    xdata_slots: Vec<usize>,
}

/// The `__try` scope tables, and the text offset of the stub through which
/// they name `__C_specific_handler`.
#[derive(Clone, Copy)]
struct Seh<'a> {
    rows: &'a [super::SehRow],
    handler: u32,
}

/// Zero-pad `out` to the precomputed file offset of the next section.
fn pad_to(out: &mut Vec<u8>, target_len: usize) -> Result<(), C5Error> {
    if out.len() > target_len {
        return Err(C5Error::internal(format!(
            "PE layout drift: write cursor {:#x} past computed file offset {target_len:#x}",
            out.len(),
        )));
    }
    out.resize(target_len, 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[cfg(badc_x86_64)]
    use super::super::PrologueStep;
    #[cfg(badc_x86_64)]
    use super::unwind::{
        UNWIND_REG_RBP, UWOP_ALLOC_LARGE, UWOP_ALLOC_SMALL, UWOP_PUSH_NONVOL, UWOP_SAVE_NONVOL,
        UWOP_SAVE_XMM128, UWOP_SET_FPREG, build_unwind_codes,
    };
    use super::unwind::{build_aarch64_pdata, build_x86_64_pdata};
    use super::*;
    use crate::badc_codegen::test_targets::native_target_enabled;
    use alloc::string::ToString;

    /// Append the entry-stub runtime helpers to `build` so the writer's
    /// executable stub direct-call patches resolve.
    fn inject_runtime_stub_symbols(build: &mut Build) {
        let pc = build.pc_to_native.len();
        build.pc_to_native.push(build.entry_offset);
        build.func_names.push(RT_ENTRY.to_string());
        build.func_ent_pcs.push(pc);
    }

    /// `codegen::lower_for` plus the runtime-stub symbol injection, so
    /// every writer-level test resolves the entry stub's direct calls.
    fn lower_for(
        program: &Program,
        target: crate::badc_codegen::Target,
        options: crate::badc_codegen::NativeOptions,
    ) -> Result<Build, C5Error> {
        let mut build = super::super::lower_for(program, target, options)?;
        inject_runtime_stub_symbols(&mut build);
        Ok(build)
    }

    /// `pad_to` rejects a write cursor already past the layout's computed
    /// file offset instead of silently overlapping sections.
    #[test]
    fn pad_to_rejects_cursor_past_target() {
        let mut out = alloc::vec![0u8; 16];
        assert!(pad_to(&mut out, 8).is_err());
        assert!(pad_to(&mut out, 16).is_ok());
        pad_to(&mut out, 32).expect("grow");
        assert_eq!(out.len(), 32);
    }

    /// The export name pointer table is binary-searched by GetProcAddress,
    /// so `build_export_directory` orders the entries lexically with the
    /// ordinal table pointing back at each name's AddressOfFunctions slot;
    /// the slots follow the names, as link.exe assigns ordinals.
    #[test]
    fn export_directory_sorts_names_lexically() {
        let bytes = build_export_directory(
            0x5000,
            alloc::vec![
                ("zeta".to_string(), 0x1000u32),
                ("alpha".to_string(), 0x2000u32),
            ],
            &[],
            &[],
            Some("t.dll"),
        )
        .expect("build export directory");
        let name_pos = |needle: &[u8]| {
            bytes
                .windows(needle.len())
                .position(|w| w == needle)
                .expect("name present")
        };
        assert!(name_pos(b"alpha\0") < name_pos(b"zeta\0"));
        // AddressOfFunctions follows the names: `alpha` is ordinal 1.
        let funcs_off = IMAGE_EXPORT_DIRECTORY_SIZE;
        let rva0 = u32::from_le_bytes(bytes[funcs_off..funcs_off + 4].try_into().unwrap());
        let rva1 = u32::from_le_bytes(bytes[funcs_off + 4..funcs_off + 8].try_into().unwrap());
        assert_eq!((rva0, rva1), (0x2000, 0x1000));
        let ordinals_off = funcs_off + 4 * 2 + 4 * 2;
        let ord0 = u16::from_le_bytes(bytes[ordinals_off..ordinals_off + 2].try_into().unwrap());
        let ord1 = u16::from_le_bytes(
            bytes[ordinals_off + 2..ordinals_off + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!((ord0, ord1), (0, 1));
    }

    /// Ordinals as link.exe assigns them for a definition file giving `beta`
    /// 2 (NONAME), `zeta` 5 and `epsilon` 9: the base is the lowest given
    /// ordinal, the others take the free ones from it in name order, a gap
    /// stays an empty slot, and `beta` has no name.
    #[test]
    fn export_directory_takes_given_ordinals() {
        use crate::badc_codegen::ExportForm;
        let form = |name: &str, ordinal: u16, noname: bool| ExportForm {
            name: name.to_string(),
            ordinal: Some(ordinal),
            noname,
            private: false,
        };
        let names = [
            "zeta", "alpha", "beta", "gamma", "delta", "outer", "epsilon",
        ];
        let exports = (names.iter().enumerate())
            .map(|(i, n)| (n.to_string(), 0x1000 + 0x10 * i as u32))
            .collect();
        let forms = [
            form("zeta", 5, false),
            form("beta", 2, true),
            form("epsilon", 9, false),
        ];
        let bytes = build_export_directory(0x5000, exports, &[], &forms, Some("t.dll")).unwrap();
        let u32_at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let (base, funcs, nnames) = (u32_at(16), u32_at(20), u32_at(24));
        assert_eq!((base, funcs, nnames), (2, 8, 6));
        let slot =
            |ordinal: u32| u32_at(IMAGE_EXPORT_DIRECTORY_SIZE + 4 * (ordinal - base) as usize);
        let rva =
            |name: &str| 0x1000 + 0x10 * names.iter().position(|n| *n == name).unwrap() as u32;
        let expect = [
            (2, "beta"),
            (3, "alpha"),
            (4, "delta"),
            (5, "zeta"),
            (6, "gamma"),
            (7, "outer"),
            (9, "epsilon"),
        ];
        for (ordinal, name) in expect {
            assert_eq!(slot(ordinal), rva(name), "{name} at {ordinal}");
        }
        assert_eq!(slot(8), 0);
        assert!(!bytes.windows(5).any(|w| w == b"beta\0"));
    }

    /// The packed AArch64 RUNTIME_FUNCTION encodes `FunctionLength` in 11
    /// bits (units = 4-byte instructions).
    #[test]
    fn aarch64_pdata_packs_chunks_under_function_length_limit() {
        let text_size = 2047 * 4 + 4 + 4;
        let seh = Seh {
            rows: &[],
            handler: 0,
        };
        let p = build_aarch64_pdata(0x1000, text_size, 0, (0, 0, &[]), &[], &[], &[], seh).unwrap();
        assert_eq!(p.bytes.len() % 8, 0);
        for entry in p.bytes.as_chunks::<8>().0.iter() {
            let unwind_data = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);
            let function_length = (unwind_data >> 2) & 0x7FF;
            let flag = unwind_data & 0b11;
            assert_eq!(flag, 0b01, "expected Flag=1 (packed canonical)");
            assert_ne!(function_length, 0, "FunctionLength field truncated to zero");
        }
    }

    /// The executable entry is the uniform adapter that calls `__c5_entry`;
    /// the console / GUI / wide distinction lives in the runtime, so the
    /// adapter is identical regardless of subsystem.
    #[test]
    fn entry_adapter_calls_c5_entry_x86_64() {
        let s = build_entry_stub(Machine::X86_64, false);
        assert_eq!(s.bytes.len(), 16);
        assert_eq!(s.direct_call_runtime, vec![(9, RT_ENTRY)]);
        assert_eq!(s.direct_call_main_offset, None);
        assert_eq!(&s.bytes[14..16], &[0x0F, 0x0B], "adapter must end in ud2");
    }

    /// The x86_64 adapter's record states its `sub rsp, 0x28`, so the
    /// unwinder steps from `__c5_entry`'s return address to the loader's
    /// caller rather than reading the shadow space as a return address.
    #[test]
    fn entry_adapter_unwind_record_x86_64() {
        let s = build_entry_stub(Machine::X86_64, false);
        let seh = Seh {
            rows: &[],
            handler: 0,
        };
        let stub = (0, 16, &s.x64_prologue[..]);
        let p = build_x86_64_pdata(0x1000, 0x40, 16, stub, &[], &[], &[], seh).unwrap();
        let word = |at: usize| u32::from_le_bytes(p.bytes[at..at + 4].try_into().unwrap());
        assert_eq!((word(0), word(4)), (0x1000, 0x1010));
        // Version 1, a 7-byte prologue, one UWOP_ALLOC_SMALL of 0x28 at 7,
        // no frame register.
        assert_eq!(&p.xdata[..6], &[0x01, 7, 1, 0, 7, 0x42]);
    }

    /// The arm64 adapter opens a frame record, which its unwind record
    /// states with no epilogue, since the call does not return.
    #[test]
    fn entry_adapter_calls_c5_entry_aarch64() {
        use crate::badc_codegen::A64Step;
        let s = build_entry_stub(Machine::Aarch64, false);
        assert_eq!(s.bytes.len(), 24);
        assert_eq!(s.direct_call_runtime, vec![(16, RT_ENTRY)]);
        assert_eq!(s.direct_call_main_offset, None);
        assert_eq!(s.a64_prologue, [A64Step::SaveFpLrX(16), A64Step::SetFp]);
        let seh = Seh {
            rows: &[],
            handler: 0,
        };
        let stub = (0, 24, &s.a64_prologue[..]);
        let p = build_aarch64_pdata(0x1000, 0x40, 32, stub, &[], &[], &[], seh).unwrap();
        // The stub's entry points at `.xdata` (low bits 0), whose header
        // gives 6 words, no epilogue scope (E clear, count 0) and one code word.
        assert_eq!(u32::from_le_bytes(p.bytes[..4].try_into().unwrap()), 0x1000);
        assert_eq!(u32::from_le_bytes(p.bytes[4..8].try_into().unwrap()) & 3, 0);
        let header = u32::from_le_bytes(p.xdata[..4].try_into().unwrap());
        assert_eq!(
            (
                header & 0x3_FFFF,
                (header >> 21) & 1,
                (header >> 22) & 0x1F,
                header >> 27
            ),
            (6, 0, 0, 1)
        );
    }

    /// Offset within the Optional Header at which DataDirectory[i] begins.
    fn data_directory_offset(optional_off: usize, idx: usize) -> usize {
        optional_off + 112 + idx * core::mem::size_of::<DataDirectoryEntry>()
    }

    /// Walk the Optional Header and read DataDirectory[idx]'s (rva, size)
    /// tuple.
    fn read_data_directory(bytes: &[u8], idx: usize) -> (u32, u32) {
        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        let optional_off = pe_off + 4 + COFF_HEADER_SIZE;
        let entry_off = data_directory_offset(optional_off, idx);
        let rva = u32::from_le_bytes(bytes[entry_off..entry_off + 4].try_into().unwrap());
        let size = u32::from_le_bytes(bytes[entry_off + 4..entry_off + 8].try_into().unwrap());
        (rva, size)
    }

    struct Header {
        name: [u8; 8],
        vsize: u32,
        rva: u32,
    }

    /// Each section's header, the SectionAlignment and the SizeOfImage.
    fn section_table(bytes: &[u8]) -> (Vec<Header>, u32, u32) {
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let coff_off = word(60) as usize + 4;
        let optional_off = coff_off + COFF_HEADER_SIZE;
        let n = u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
        let optional_size =
            u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
        let headers = (0..n)
            .map(|i| {
                let h = optional_off + optional_size + i * SECTION_HEADER_SIZE;
                Header {
                    name: bytes[h..h + 8].try_into().unwrap(),
                    vsize: word(h + 8),
                    rva: word(h + 12),
                }
            })
            .collect();
        (headers, word(optional_off + 32), word(optional_off + 56))
    }

    /// Each section's name and characteristics.
    fn section_flags(bytes: &[u8]) -> Vec<([u8; 8], u32)> {
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let coff_off = word(60) as usize + 4;
        let n = u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
        let optional_size =
            u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
        let table = coff_off + COFF_HEADER_SIZE + optional_size;
        (0..n)
            .map(|i| {
                let h = table + i * SECTION_HEADER_SIZE;
                (bytes[h..h + 8].try_into().unwrap(), word(h + 36))
            })
            .collect()
    }

    /// An available Windows backend for tests independent of the instruction set.
    fn test_pe_target() -> (Machine, crate::Target) {
        if native_target_enabled(crate::Target::WindowsX64) {
            (Machine::X86_64, crate::Target::WindowsX64)
        } else {
            (Machine::Aarch64, crate::Target::WindowsAarch64)
        }
    }

    /// A Windows image of `src` whose data carries the named sections
    /// `PAGEDATA` and `mydata`.
    fn windows_image(src: &str) -> Vec<u8> {
        let (machine, target) = test_pe_target();
        let program = crate::Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        let mut build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        build.data = alloc::vec![1; 64];
        for (name, offset) in [("PAGEDATA", 16), ("mydata", 32)] {
            build
                .named_sections
                .push(crate::badc_codegen::NamedSection {
                    name: name.into(),
                    offset,
                    size: 16,
                    align: 8,
                    bss: false,
                    write: true,
                    literals: None,
                });
        }
        write(&program, &build, machine, target).expect("write PE")
    }

    /// A driver marks every resident section non-paged but a `PAGE*` one, as
    /// `link.exe /DRIVER` does, and a native application none, as
    /// `link.exe /SUBSYSTEM:NATIVE` does; both store the image checksum. A
    /// console image keeps both clear. None leaves the IAT writable.
    #[test]
    fn a_driver_image_is_resident_and_checksummed() {
        let entry = "#pragma entrypoint(Entry)\n\
                     long Entry(long a, long b) { (void)a; (void)b; return 0; }";
        let driver = windows_image(&format!("#pragma subsystem(driver)\n{entry}"));
        let native = windows_image(&format!("#pragma subsystem(native)\n{entry}"));
        let console = windows_image("int main(void) { return 0; }");
        for (bytes, driver, checksum) in [
            (&driver, true, true),
            (&native, false, true),
            (&console, false, false),
        ] {
            let flags = section_flags(bytes);
            for name in [&b"PAGEDATA"[..], b"mydata", b".idata"] {
                assert!(flags.iter().any(|(n, _)| n.starts_with(name)));
            }
            for (name, flags) in flags {
                if name.starts_with(b".idata") {
                    assert_eq!(
                        flags & IMAGE_SCN_MEM_WRITE,
                        0,
                        "driver {driver}: {flags:#x}"
                    );
                }
                let resident = flags & IMAGE_SCN_MEM_DISCARDABLE == 0 && !name.starts_with(b"PAGE");
                assert_eq!(
                    flags & IMAGE_SCN_MEM_NOT_PAGED != 0,
                    driver && resident,
                    "driver {driver}: {} {flags:#x}",
                    String::from_utf8_lossy(&name)
                );
            }
            let field = checksum_field(bytes);
            let stored = u32::from_le_bytes(bytes[field..field + 4].try_into().unwrap());
            assert_eq!(stored, if checksum { image_checksum(bytes) } else { 0 });
        }
    }

    /// The checksum sums the 16-bit words with the carry folded back in,
    /// skips the CheckSum field and adds the file length.
    #[test]
    fn image_checksum_folds_the_carry_and_skips_its_field() {
        let mut image = alloc::vec![0u8; 256];
        image[0x3c] = 0x40;
        image[..4].copy_from_slice(&[0xff, 0xff, 0x01, 0x00]);
        image[0x40 + 88..0x40 + 92].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        // 0xffff + 0x0001 folds to 0x0001, then e_lfanew's 0x0040.
        assert_eq!(image_checksum(&image), 0x41 + 256);
    }

    /// An empty named section takes no header, and its bounds name where the next starts.
    #[test]
    fn an_empty_named_section_takes_no_header() {
        use crate::Compiler;
        for (machine, target) in [
            (Machine::X86_64, crate::badc_codegen::Target::WindowsX64),
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::WindowsAarch64,
            ),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let src = "int main(void) { return 0; }".to_string();
            let program = Compiler::with_target(src, target)
                .compile()
                .expect("compile");
            let mut build = lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower");
            build.data = vec![1; 64];
            for (name, offset, size) in [("empty_a", 16, 0), ("full", 24, 16), ("empty_b", 48, 0)] {
                build
                    .named_sections
                    .push(crate::badc_codegen::NamedSection {
                        name: name.into(),
                        offset,
                        size,
                        align: 8,
                        bss: false,
                        write: true,
                        literals: None,
                    });
            }
            let bytes = write(&program, &build, machine, target).expect("write PE");
            let (headers, align, image_size) = section_table(&bytes);
            assert!(
                !headers.iter().any(|h| h.name.starts_with(b"empty")),
                "{target:?}"
            );
            for pair in headers.windows(2) {
                let end = round_up(pair[0].rva + pair[0].vsize, align);
                let name = pair[1].name;
                assert_eq!(pair[1].rva, end, "{target:?}: a gap before {name:?}");
            }
            let last = headers.last().expect("sections");
            assert_eq!(
                image_size,
                round_up(last.rva + last.vsize, align),
                "{target:?}"
            );
            let full = headers
                .iter()
                .find(|h| h.name.starts_with(b"full\0"))
                .expect("full");
            let mut w = PeWriter::new(&program, &build, machine, target).expect("imports");
            w.layout_code_sections().expect("code layout");
            w.layout_data_sections().expect("data layout");
            assert_eq!(w.data_off_to_rva(16), full.rva, "{target:?}: empty_a");
            let next = round_up(full.rva + full.vsize, align);
            assert_eq!(w.data_off_to_rva(48), next, "{target:?}: empty_b");
        }
    }

    /// A family's bytes past its named sections keep an address of their own
    /// in the family's section, on their residue, with their bytes in the file.
    #[test]
    fn bytes_past_a_familys_named_sections_stay_in_its_section() {
        use crate::Compiler;
        for (machine, target) in [
            (Machine::X86_64, crate::badc_codegen::Target::WindowsX64),
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::WindowsAarch64,
            ),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let src = "int main(void) { return 0; }".to_string();
            let program = Compiler::with_target(src, target)
                .compile()
                .expect("compile");
            let mut build = lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower");
            // Four 64-byte families: 16 head bytes, a 16-byte named section
            // and a tail whose first byte, its end, names that section.
            build.data = (0..192u32).map(|i| i as u8).collect();
            (build.data_ro_len, build.data_relro_len, build.bss_size) = (64, 128, 64);
            for (name, offset, bss) in [
                ("ro_n", 16, false),
                ("rel_n", 80, false),
                ("rw_n", 144, false),
                ("bss_n", 16, true),
            ] {
                build
                    .named_sections
                    .push(crate::badc_codegen::NamedSection {
                        name: name.into(),
                        offset,
                        size: 16,
                        align: 8,
                        bss,
                        write: offset >= 64 || bss,
                        literals: None,
                    });
            }
            let bytes = write(&program, &build, machine, target).expect("write PE");
            let mut w = PeWriter::new(&program, &build, machine, target).expect("imports");
            w.layout_code_sections().expect("code layout");
            w.layout_data_sections().expect("data layout");
            let l = &w.layout;
            let mut seen = alloc::collections::BTreeSet::new();
            for family in 0..4u32 {
                let (rva, len, file_off) = if family < 2 {
                    (l.rdata_rva, l.rdata_size, l.rdata_file_off)
                } else {
                    (l.data_rva, l.data_vsize, l.data_file_off)
                };
                for off in (0..16).chain(33..64).map(|o| family * 64 + o) {
                    let at = w.data_off_to_rva(off);
                    assert!(
                        (rva..rva + len).contains(&at),
                        "{target:?}: {off} at {at:#x}"
                    );
                    assert_eq!(at % 8, off % 8, "{target:?}: {off}'s residue");
                    assert!(seen.insert(at), "{target:?}: {off} shares {at:#x}");
                    if family < 3 {
                        let byte = bytes[(file_off + at - rva) as usize];
                        assert_eq!(byte, off as u8, "{target:?}: {off}'s byte");
                    }
                }
            }
        }
    }

    /// C11 6.7.5: SectionAlignment covers data aligned past the page, and so
    /// do the relro head past a moved-out named run and `.bss` past the TLS.
    #[test]
    fn section_alignment_covers_the_data_it_holds() {
        use crate::Compiler;
        const ALIGN: u32 = 0x4000;
        for (machine, target) in [
            (Machine::X86_64, crate::badc_codegen::Target::WindowsX64),
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::WindowsAarch64,
            ),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let src = "int main(void) { return 0; }";
            let program = Compiler::with_target(src.to_string(), target)
                .compile()
                .expect("compile");
            let mut build = lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower");
            build.data = vec![1; 3 * ALIGN as usize];
            build.data_ro_len = ALIGN as usize;
            build.data_relro_len = 2 * ALIGN as usize;
            build.data_align = ALIGN as usize;
            build.bss_size = 16;
            build.tls_data = vec![7; 12];
            build.tls_init_size = 12;
            build
                .named_sections
                .push(crate::badc_codegen::NamedSection {
                    name: ".rdovr".into(),
                    offset: (ALIGN - 64) as u64,
                    size: 64,
                    align: 8,
                    bss: false,
                    write: false,
                    literals: None,
                });
            let bytes = write(&program, &build, machine, target).expect("write PE");
            let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
            let coff_off = pe_off + 4;
            let optional_off = coff_off + COFF_HEADER_SIZE;
            let section_alignment = u32::from_le_bytes(
                bytes[optional_off + 32..optional_off + 36]
                    .try_into()
                    .unwrap(),
            );
            assert_eq!(section_alignment, ALIGN, "{target:?}");
            let n = u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
            let optional_size =
                u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
            for i in 0..n {
                let h = optional_off + optional_size + i * SECTION_HEADER_SIZE;
                let rva = u32::from_le_bytes(bytes[h + 12..h + 16].try_into().unwrap());
                assert_eq!(rva % ALIGN, 0, "{target:?}: section {i} at {rva:#x}");
            }
            let mut w = PeWriter::new(&program, &build, machine, target).expect("imports");
            w.layout_code_sections().expect("code layout");
            w.layout_data_sections().expect("data layout");
            for (what, off) in [("relro head", ALIGN + 8), ("zero-fill tail", 3 * ALIGN + 8)] {
                let rva = w.data_off_to_rva(off);
                assert_eq!(rva % ALIGN, 8, "{target:?}: {what} at {rva:#x}");
            }
            build.data_align = 0x2_0000;
            let err = write(&program, &build, machine, target).expect_err("past 64 KiB");
            assert!(err.to_string().contains("exceeds the 65536 bytes"), "{err}");
        }
    }

    /// PE without `_Thread_local`: TLS directory entry must be zero so the
    /// loader knows there's nothing to allocate per-thread.
    #[test]
    fn no_tls_means_zero_tls_data_directory() {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let program = Compiler::new("int main() { return 0; }".to_string())
            .compile()
            .expect("compile");
        let build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&program, &build, machine, target).expect("write PE");
        let (rva, size) = read_data_directory(&bytes, DATA_DIRECTORY_TLS);
        assert_eq!(rva, 0, "TLS RVA must be 0 when no TLS present");
        assert_eq!(size, 0, "TLS size must be 0 when no TLS present");
    }

    /// A PE executable may legally carry an export directory (a plugin host
    /// publishing its API for GetProcAddress).
    #[test]
    fn executable_dynamic_exports_emit_export_directory() {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let program = Compiler::new("int main() { return 0; }".to_string())
            .compile()
            .expect("compile");
        let mut build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        build.data = alloc::vec![0u8; 16];
        build.bss_size = 8;
        build.dynamic_exports = alloc::vec![
            crate::badc_codegen::DynamicExport {
                name: "bump".to_string(),
                section: super::super::DynamicExportSection::Text,
                offset: 0,
                size: 0,
                is_object: false,
                weak: false,
            },
            crate::badc_codegen::DynamicExport {
                name: "zero_global".to_string(),
                section: super::super::DynamicExportSection::Data,
                offset: 16,
                size: 8,
                is_object: true,
                weak: false,
            },
        ];
        let bytes = write(&program, &build, machine, target).expect("write PE");
        let (rva, size) = read_data_directory(&bytes, DATA_DIRECTORY_EXPORT);
        assert_ne!(rva, 0, "export directory RVA must be set");
        assert_ne!(size, 0, "export directory size must be set");
        assert!(
            bytes.windows(5).any(|w| w == b"bump\0"),
            "the export name must appear in the image"
        );
        assert!(
            bytes.windows(12).any(|w| w == b"zero_global\0"),
            "a zero-init global must reach the export directory"
        );

        let plain = write(
            &program,
            &lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower"),
            machine,
            target,
        )
        .expect("write PE");
        assert_eq!(
            read_data_directory(&plain, DATA_DIRECTORY_EXPORT),
            (0, 0),
            "a plain executable must carry no export directory"
        );
    }

    /// PE with `_Thread_local`: TLS directory entry must point at a
    /// non-empty IMAGE_TLS_DIRECTORY64 of size 40, and the directory's
    /// contents must reference plausible RVAs (well past the header, inside
    /// the .data section).
    #[cfg(badc_x86_64)]
    #[test]
    fn thread_local_emits_well_formed_tls_directory_x64() {
        use crate::Compiler;
        let src = "_Thread_local int counter; int main() { counter = 42; return counter; }";
        let program = Compiler::new(crate::c5::tests::with_prelude(src))
            .compile()
            .expect("compile");
        let build = lower_for(
            &program,
            crate::badc_codegen::Target::WindowsX64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(
            &program,
            &build,
            Machine::X86_64,
            crate::badc_codegen::Target::WindowsX64,
        )
        .expect("write PE");
        let (tls_rva, tls_size) = read_data_directory(&bytes, DATA_DIRECTORY_TLS);
        assert_ne!(tls_rva, 0, "expected non-zero TLS directory RVA");
        assert_eq!(
            tls_size, IMAGE_TLS_DIRECTORY64_SIZE,
            "TLS directory size must equal IMAGE_TLS_DIRECTORY64 size"
        );

        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        let coff_off = pe_off + 4;
        let n_sections = u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
        let optional_off = coff_off + COFF_HEADER_SIZE;
        let optional_size =
            u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
        let sections_off = optional_off + optional_size;
        let mut tls_file_off: Option<usize> = None;
        for i in 0..n_sections {
            let h = sections_off + i * SECTION_HEADER_SIZE;
            let v_addr = u32::from_le_bytes(bytes[h + 12..h + 16].try_into().unwrap());
            let v_size = u32::from_le_bytes(bytes[h + 8..h + 12].try_into().unwrap());
            let p_off = u32::from_le_bytes(bytes[h + 20..h + 24].try_into().unwrap());
            if tls_rva >= v_addr && tls_rva < v_addr + v_size {
                tls_file_off = Some((p_off + (tls_rva - v_addr)) as usize);
                break;
            }
        }
        let tls_file_off = tls_file_off.expect("TLS directory must lie inside a section");

        // Read the four VAs + two u32s. They must be monotonic (Start <=
        // End), Start/End within the image's address range (>= ImageBase),
        // and SizeOfZeroFill non-negative.
        let start_va =
            u64::from_le_bytes(bytes[tls_file_off..tls_file_off + 8].try_into().unwrap());
        let end_va = u64::from_le_bytes(
            bytes[tls_file_off + 8..tls_file_off + 16]
                .try_into()
                .unwrap(),
        );
        let index_va = u64::from_le_bytes(
            bytes[tls_file_off + 16..tls_file_off + 24]
                .try_into()
                .unwrap(),
        );
        let cb_va = u64::from_le_bytes(
            bytes[tls_file_off + 24..tls_file_off + 32]
                .try_into()
                .unwrap(),
        );
        let zero_fill = u32::from_le_bytes(
            bytes[tls_file_off + 32..tls_file_off + 36]
                .try_into()
                .unwrap(),
        );
        let characteristics = u32::from_le_bytes(
            bytes[tls_file_off + 36..tls_file_off + 40]
                .try_into()
                .unwrap(),
        );
        assert!(start_va >= IMAGE_BASE, "Start VA below ImageBase");
        assert!(end_va >= start_va, "End VA before Start VA");
        assert!(index_va >= IMAGE_BASE, "AddressOfIndex below ImageBase");
        assert_eq!(cb_va, 0, "AddressOfCallBacks should be NULL");
        assert_eq!(characteristics, 0, "Characteristics must be 0");
        // The single `_Thread_local int counter` is 4 bytes, all of them
        // template: the loader does not size a block by SizeOfZeroFill.
        assert_eq!(
            end_va - start_va,
            4,
            "expected 4 bytes of init template (one TLS int)"
        );
        assert_eq!(
            zero_fill, 0,
            "expected SizeOfZeroFill = 0 (whole-data template)"
        );
    }

    /// AArch64 mirror of the x64 TLS-directory check.
    #[cfg(badc_aarch64)]
    #[test]
    fn thread_local_emits_well_formed_tls_directory_arm64() {
        use crate::Compiler;
        let src = "_Thread_local int counter; int main() { counter = 42; return counter; }";
        let program = Compiler::new(crate::c5::tests::with_prelude(src))
            .compile()
            .expect("compile");
        let build = lower_for(
            &program,
            crate::badc_codegen::Target::WindowsAarch64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(
            &program,
            &build,
            Machine::Aarch64,
            crate::badc_codegen::Target::WindowsAarch64,
        )
        .expect("write PE");
        let (tls_rva, tls_size) = read_data_directory(&bytes, DATA_DIRECTORY_TLS);
        assert_ne!(tls_rva, 0, "expected non-zero TLS directory RVA");
        assert_eq!(tls_size, IMAGE_TLS_DIRECTORY64_SIZE);
    }

    /// Read OptionalHeader.DllCharacteristics.
    fn read_dll_characteristics(bytes: &[u8]) -> u16 {
        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        let optional_off = pe_off + 4 + COFF_HEADER_SIZE;
        u16::from_le_bytes(
            bytes[optional_off + 70..optional_off + 72]
                .try_into()
                .unwrap(),
        )
    }

    /// Resolve an RVA to a file offset through the section table.
    #[cfg(badc_x86_64)]
    fn rva_to_file_off(bytes: &[u8], rva: u32) -> Option<usize> {
        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        let coff_off = pe_off + 4;
        let n_sections = u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
        let optional_size =
            u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
        let sections_off = coff_off + COFF_HEADER_SIZE + optional_size;
        for i in 0..n_sections {
            let h = sections_off + i * SECTION_HEADER_SIZE;
            let v_addr = u32::from_le_bytes(bytes[h + 12..h + 16].try_into().unwrap());
            let v_size = u32::from_le_bytes(bytes[h + 8..h + 12].try_into().unwrap());
            let p_off = u32::from_le_bytes(bytes[h + 20..h + 24].try_into().unwrap());
            let span = v_size.max(u32::from_le_bytes(
                bytes[h + 16..h + 20].try_into().unwrap(),
            ));
            if rva >= v_addr && rva < v_addr + span {
                return Some((p_off + (rva - v_addr)) as usize);
            }
        }
        None
    }

    /// A multi-function Windows-x64 PE must carry one `RUNTIME_FUNCTION`
    /// per emitted function and one for the entry stub -- sorted by
    /// `BeginAddress`, non-overlapping, each pointing at a well-formed
    /// `UNWIND_INFO` (version 1) inside the `.pdata` section.
    #[cfg(badc_x86_64)]
    #[test]
    fn pdata_has_one_runtime_function_per_function_x64() {
        use crate::Compiler;
        let src = "
            int add(int a, int b) { return a + b; }
            int mul3(int a, int b, int c) { return a * b * c; }
            long sumloop(int n) { long s = 0; for (int i = 0; i < n; i++) s += i; return s; }
            int main(int argc, char **argv) {
                (void)argv;
                return add(argc, mul3(1, 2, 3)) + (int)sumloop(argc);
            }
        ";
        let program = Compiler::new(crate::c5::tests::with_prelude(src))
            .compile()
            .expect("compile");
        let build = lower_for(
            &program,
            crate::badc_codegen::Target::WindowsX64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let n_funcs = build.fn_unwind.len();
        assert!(
            n_funcs >= 4,
            "expected at least the 4 user functions, got {n_funcs}"
        );
        let bytes = write(
            &program,
            &build,
            Machine::X86_64,
            crate::badc_codegen::Target::WindowsX64,
        )
        .expect("write PE");

        let (exc_rva, exc_size) = read_data_directory(&bytes, DATA_DIRECTORY_EXCEPTION);
        assert_ne!(exc_rva, 0, "Exception directory RVA must be non-zero");
        assert_eq!(
            exc_size % 12,
            0,
            "Exception directory size must be a whole number of RUNTIME_FUNCTIONs"
        );
        assert_eq!(
            exc_size as usize / 12,
            n_funcs + 1,
            "one RUNTIME_FUNCTION per emitted function and the entry stub's"
        );

        // The `.pdata` section must hold both the array and the trailing
        // UNWIND_INFO blobs, so its virtual size exceeds the directory
        // (array-only) size.
        let pdata_off = rva_to_file_off(&bytes, exc_rva).expect("Exception dir inside a section");

        let (text_lo, text_hi) = {
            let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
            let coff_off = pe_off + 4;
            let n_sections =
                u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
            let optional_size =
                u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
            let sections_off = coff_off + COFF_HEADER_SIZE + optional_size;
            let mut span = (0u32, 0u32);
            for i in 0..n_sections {
                let h = sections_off + i * SECTION_HEADER_SIZE;
                if &bytes[h..h + 5] == b".text" {
                    let v_addr = u32::from_le_bytes(bytes[h + 12..h + 16].try_into().unwrap());
                    let v_size = u32::from_le_bytes(bytes[h + 8..h + 12].try_into().unwrap());
                    span = (v_addr, v_addr + v_size);
                }
            }
            span
        };
        assert_ne!(text_hi, 0, ".text section not found");

        let n = exc_size as usize / 12;
        let mut prev_end = 0u32;
        for i in 0..n {
            let e = pdata_off + i * 12;
            let begin = u32::from_le_bytes(bytes[e..e + 4].try_into().unwrap());
            let end = u32::from_le_bytes(bytes[e + 4..e + 8].try_into().unwrap());
            let info_rva = u32::from_le_bytes(bytes[e + 8..e + 12].try_into().unwrap());
            assert!(begin < end, "entry {i}: begin {begin:#x} >= end {end:#x}");
            assert!(
                begin >= prev_end,
                "entry {i}: not sorted / overlaps (begin {begin:#x} < prev_end {prev_end:#x})"
            );
            assert!(
                begin >= text_lo && end <= text_hi,
                "entry {i}: [{begin:#x},{end:#x}) outside .text [{text_lo:#x},{text_hi:#x})"
            );
            let info_off =
                rva_to_file_off(&bytes, info_rva).expect("UNWIND_INFO RVA inside a section");
            let ver_flags = bytes[info_off];
            assert_eq!(ver_flags & 0x07, 1, "entry {i}: UNWIND_INFO version != 1");
            // A function's codes name rbp (5) as the frame register; the
            // entry stub opening `.text` allocates with no frame register.
            let count_of_codes = bytes[info_off + 2];
            let frame_reg = bytes[info_off + 3] & 0x0F;
            if count_of_codes > 0 {
                let want = if begin == text_lo { 0 } else { 5 };
                assert_eq!(frame_reg, want, "entry {i}: frame register");
            }
            prev_end = end;
        }
    }

    /// A return taken ahead of the frame and its test are left out of the
    /// function's `RUNTIME_FUNCTION`, which spans the frame path from its
    /// first push, `push rbp` or with no frame pointer a callee-saved
    /// register's, to the early return; its codes count from that push.
    #[cfg(all(feature = "optimizer", badc_x86_64))]
    #[test]
    fn pdata_entry_begins_at_the_frame_past_an_early_return_x64() {
        use crate::Compiler;
        let src = "
            long walk(int n) { if (n < 2) return n; return walk(n - 1) + walk(n / 2); }
            int main(int argc, char **argv) { (void)argv; return (int)walk(argc); }
        ";
        let program = Compiler::new(crate::c5::tests::with_prelude(src))
            .compile()
            .expect("compile");
        let target = crate::badc_codegen::Target::WindowsX64;
        for (omit, pushed) in [(Some(false), UNWIND_REG_RBP), (None, 3)] {
            let options = crate::badc_codegen::NativeOptions {
                optimize: true,
                omit_frame_pointer: omit,
                ..Default::default()
            };
            let build = lower_for(&program, target, options).expect("lower");
            let early = build.early_returns[0];
            let uw = build
                .fn_unwind
                .iter()
                .find(|uw| uw.begin == early.begin)
                .expect("walk's unwind record");
            let begin = early.begin as usize;
            let (frame, exit) = (begin + early.frame as usize, begin + early.exit as usize);
            assert_eq!(
                build.text[frame],
                0x50 + pushed,
                "{omit:?}: the frame opens with the push"
            );
            assert_eq!(build.text[exit - 1], 0xC3, "the frame path ends in `ret`");
            assert_eq!(
                build.text[uw.end as usize - 1],
                0xC3,
                "so does the early return"
            );
            let bytes = write(&program, &build, Machine::X86_64, target).expect("write PE");
            let body = &build.text[begin..uw.end as usize];
            let at = bytes
                .windows(body.len())
                .position(|w| w == body)
                .expect("walk in the image");
            let (exc_rva, exc_size) = read_data_directory(&bytes, DATA_DIRECTORY_EXCEPTION);
            let pdata_off = rva_to_file_off(&bytes, exc_rva).expect("the exception directory");
            let field = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
            let entry = (0..exc_size as usize / 12)
                .map(|i| pdata_off + i * 12)
                .find(|&e| rva_to_file_off(&bytes, field(e)) == Some(at + early.frame as usize))
                .expect("a RUNTIME_FUNCTION begins at the frame");
            assert_eq!(
                rva_to_file_off(&bytes, field(entry + 4)),
                Some(at + early.exit as usize),
                "and ends at the early return"
            );
            let info_rva = u32::from_le_bytes(bytes[entry + 8..entry + 12].try_into().unwrap());
            let info = rva_to_file_off(&bytes, info_rva).expect("UNWIND_INFO");
            let count = bytes[info + 2] as usize;
            let codes = &bytes[info + 4..info + 4 + 2 * count];
            assert_eq!(
                &codes[2 * count - 2..],
                &[1, UWOP_PUSH_NONVOL | (pushed << 4)],
                "{omit:?}: the push ends one byte into the entry"
            );
        }
    }

    /// The steps `emit_prologue` records agree with what the prologue
    /// decoder (`decode_x86_64_prologue_unwind`) reads back from the
    /// instructions, up to the post-prologue anchor, on both x86-64 link
    /// targets. The functions cover a leaf, the pushes as the whole frame
    /// (`saves`), an imm8 and an imm32 `sub` beside the pushes (`small`,
    /// `wide`), a probed allocation and, with no frame pointer, one past a
    /// page (`paged`), and FP work, which on Win64 saves xmm scratch; under
    /// `-O` with and without the frame pointer.
    #[cfg(badc_x86_64)]
    #[test]
    fn structured_and_decoded_unwind_agree_x64() {
        use crate::Compiler;
        let src = "
            void snk(char *); long ext(long); double fext(double);
            int add(int a, int b) { return a + b; }
            long saves(long a, long b) { return ext(a) + a + b; }
            long small(long a) { char buf[48]; snk(buf); return ext(a) + a + buf[0]; }
            long wide(long a) { char buf[1000]; snk(buf); return ext(a) + a + buf[0]; }
            int probed(int n) { char buf[8192]; buf[n & 4095] = (char)n; return buf[(n + 1) & 4095]; }
            long paged(long a) { char buf[4064]; snk(buf); return ext(a) + a + buf[0]; }
            double fpwork(double x, long n) { return fext(x) * x + (double)(ext(n) + n); }
            double every(double x) {
                double a = x * 1.5, b = a + 2, c = b * x, d = c - a, e = d * 0.5, f = e + b;
                double g = f * c, h = g - d, i = h * 0.25, j = i + x;
                return fext(j) + a + b + c + d + e + f + g + h + i + j;
            }
            int main(int argc, char **argv) {
                (void)argv;
                return add(argc, 2) + (int)saves(argc, 3) + (int)small(argc) + (int)wide(argc)
                    + probed(argc) + (int)paged(argc) + (int)fpwork(1.5, argc) + (int)every(argc);
            }
        ";
        let program = Compiler::new(crate::c5::tests::with_prelude(src))
            .compile()
            .expect("compile");
        for (target, optimize, omit) in [
            (crate::badc_codegen::Target::WindowsX64, false, true),
            #[cfg(feature = "optimizer")]
            (crate::badc_codegen::Target::WindowsX64, true, true),
            (crate::badc_codegen::Target::LinuxX64, false, true),
            #[cfg(feature = "optimizer")]
            (crate::badc_codegen::Target::LinuxX64, true, false),
            #[cfg(feature = "optimizer")]
            (crate::badc_codegen::Target::LinuxX64, true, true),
        ] {
            let options = crate::badc_codegen::NativeOptions {
                optimize,
                omit_frame_pointer: Some(omit),
                ..Default::default()
            };
            // The full register pool, so the pressure caps do not change
            // which frames push an even count and need no pad.
            let build = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
                usize::MAX,
                usize::MAX,
                || lower_for(&program, target, options),
            )
            .expect("lower");
            let (mut framed, mut allocs, mut bare, mut no_fp) = (0, 0, 0, 0);
            for uw in &build.fn_unwind {
                let prologue_end = build
                    .func_prologue_native
                    .values()
                    .map(|&p| p as u32)
                    .filter(|p| (uw.begin..uw.end).contains(p))
                    .min()
                    .unwrap_or(uw.begin);
                let frame_start = build
                    .early_returns
                    .iter()
                    .find(|e| e.begin == uw.begin)
                    .map_or(0, |e| uw.begin + e.frame);
                let decoded = super::super::x86_64::decode_x86_64_prologue_unwind(
                    &build.text,
                    uw.begin,
                    uw.end,
                    prologue_end,
                    frame_start,
                );
                assert_eq!(
                    (uw.leaf, &uw.steps),
                    (decoded.leaf, &decoded.steps),
                    "{target:?}: prologue of the function at {:#x}",
                    uw.begin
                );
                assert_eq!(build_unwind_codes(uw, 0), build_unwind_codes(&decoded, 0));
                let alloc = uw
                    .steps
                    .iter()
                    .any(|s| matches!(s.1, PrologueStep::Alloc(_)));
                let sets_fp = (uw.steps.iter()).any(|s| matches!(s.1, PrologueStep::SetFrame(_)));
                framed += usize::from(!uw.leaf);
                allocs += usize::from(alloc);
                bare += usize::from(!uw.leaf && !alloc);
                no_fp += usize::from(!uw.leaf && !sets_fp);
            }
            // Described allocations and frames without one (probed, and
            // under `-O` the pushes alone) are both present; with no frame
            // pointer every frame but the probed one allocates.
            let pointerless = optimize && omit;
            let (least_bare, least_no_fp) = match pointerless {
                true => (1, 4),
                false => (1 + usize::from(optimize), 0),
            };
            assert!(
                framed >= 5 && allocs >= 2 && bare >= least_bare && no_fp >= least_no_fp,
                "{target:?} -O={optimize} omit={omit}: {framed} framed, {allocs} described, \
                 {bare} bare, {no_fp} with no frame pointer"
            );
        }
    }

    /// A record of a frame with no steps, or with a step no unwind code
    /// states, is an internal error rather than a frameless entry.
    #[test]
    fn a_frame_the_steps_do_not_describe_is_an_internal_error() {
        let seh = Seh {
            rows: &[],
            handler: 0,
        };
        let uw = super::super::FnUnwind {
            begin: 0,
            end: 16,
            leaf: false,
            ..Default::default()
        };
        let x64 = build_x86_64_pdata(0x1000, 16, 0, (0, 0, &[]), &[uw], &[], &[], seh).map(|_| ());
        let a64 = super::super::A64Unwind {
            begin: 0,
            end: 16,
            steps: alloc::vec![crate::badc_codegen::A64Step::SaveFpLr(512)],
            exits: Vec::new(),
            saves: Vec::new(),
            landings: Vec::new(),
        };
        let arm64 =
            build_aarch64_pdata(0x1000, 16, 0, (0, 0, &[]), &[a64], &[], &[], seh).map(|_| ());
        for (got, why) in [
            (x64, "has a frame and no recorded unwind steps"),
            (arm64, "no unwind code describes a step"),
        ] {
            let msg = got.expect_err(why).to_string();
            assert!(
                msg.contains("internal compiler error") && msg.contains(why),
                "{msg}"
            );
        }
    }

    /// Two Win64 prologue shapes the instruction decoder misreads, recorded
    /// as emitted: a variadic callee's `sub rsp` after its home-area stores
    /// takes an allocation step at its end, where the decoder stops at the
    /// first store; and a realigning frame's `sub rsp` ahead of `and rsp`
    /// takes none, where the decoder reads it as the frame's allocation.
    /// Either way rbp, set first, recovers rsp in the body.
    #[cfg(badc_x86_64)]
    #[test]
    fn win64_variadic_and_realigned_frames_record_what_they_allocate() {
        use crate::Compiler;
        let src = "
            void snk(char *); long ext(long);
            long sum(int n, ...) {
                __builtin_va_list ap; __builtin_va_start(ap, n);
                long s = 0; for (int i = 0; i < n; i++) s += __builtin_va_arg(ap, long);
                __builtin_va_end(ap); return s + ext(s);
            }
            long aligned(long a) { _Alignas(64) char buf[64]; snk(buf); return ext(a) + buf[a & 7]; }
            int main(void) { return (int)sum(2, 3L, 4L) + (int)aligned(5); }
        ";
        let program = Compiler::with_target(
            crate::c5::tests::with_prelude(src),
            crate::badc_codegen::Target::WindowsX64,
        )
        .compile()
        .expect("compile");
        // The full register pool, so the pressure caps leave the frame an
        // allocation below the home stores.
        let build = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || {
                lower_for(
                    &program,
                    crate::badc_codegen::Target::WindowsX64,
                    Default::default(),
                )
            },
        )
        .expect("lower");
        let record = |name: &str| {
            let i = build.func_names.iter().position(|n| n == name).expect(name);
            let begin = build.pc_to_native[build.func_ent_pcs[i]] as u32;
            let uw = build
                .fn_unwind
                .iter()
                .find(|u| u.begin == begin)
                .expect(name);
            let anchor = build.func_prologue_native[&build.func_ent_pcs[i]] as u32;
            let decoded = super::super::x86_64::decode_x86_64_prologue_unwind(
                &build.text,
                uw.begin,
                uw.end,
                anchor,
                0,
            );
            (uw.clone(), decoded)
        };
        let is_alloc = |s: &(u32, PrologueStep)| matches!(s.1, PrologueStep::Alloc(_));
        let (sum, decoded) = record("sum");
        let set = sum
            .steps
            .iter()
            .position(|s| matches!(s.1, PrologueStep::SetFrame(_)));
        let set = set.expect("rbp");
        // The four home stores lie between rbp and the allocation after it.
        let (at, _) = *sum.steps[set..]
            .iter()
            .find(|s| is_alloc(s))
            .expect("an allocation");
        assert!(at >= sum.steps[set].0 + 16, "{:?}", sum.steps);
        assert_eq!(decoded.steps, sum.steps[..=set], "{:?}", sum.steps);
        let (aligned, decoded) = record("aligned");
        assert!(!aligned.steps.iter().any(is_alloc), "{:?}", aligned.steps);
        let end = (aligned.begin + aligned.steps.last().expect("steps").0) as usize;
        // `sub rsp, n` then `and rsp, -64`.
        assert_eq!(
            build.text[end..end + 2],
            [0x48, 0x83],
            "{:x?}",
            &build.text[end..]
        );
        assert!(decoded.steps.iter().any(is_alloc), "{:?}", decoded.steps);
    }

    /// The unwind codes of the steps the arm64 emitter records equal the
    /// ones `prologue_codes` reads back from the instructions, from the frame
    /// path's start up to the post-prologue anchor, for a leaf, a folded and
    /// an unfolded frame, a Windows variadic callee and a return ahead of the
    /// frame, with and without `bti` and `pac-ret` (leaves signed too); a
    /// function the decoder finds no prolog in records no steps. Each exit's
    /// codes equal the ones `epilogue_codes` reads from its first
    /// instruction to its `ret`, and every `ret` of the frame path ends one.
    #[cfg(badc_aarch64)]
    #[test]
    fn structured_and_decoded_unwind_agree_arm64() {
        use crate::Compiler;
        use crate::badc_codegen::{A64Step, Hardening};
        const RET: [u8; 4] = 0xD65F_03C0u32.to_le_bytes();
        let src = "
            void snk(char *); long ext(long); double fext(double);
            int add(int a, int b) { return a + b; }
            long saves(long a, long b) { return ext(a) + a + b; }
            long wide(long a) { char buf[8192]; snk(buf); return ext(a) + a + buf[a & 7]; }
            double fpwork(double x, long n) { return fext(x) * x + (double)(ext(n) + n); }
            long fib(long n) { if (n < 2) return n; return fib(n - 1) + fib(n - 2); }
            long sum(int n, ...) {
                __builtin_va_list ap; __builtin_va_start(ap, n);
                long s = 0; for (int i = 0; i < n; i++) s += __builtin_va_arg(ap, long);
                __builtin_va_end(ap); return s + ext(s);
            }
            long several(long a, long b) {
                if (a > b) return ext(a) * 2;
                if (a < 0) return ext(b) - a;
                return a + b;
            }
            long vla(long n) { char buf[n + 1]; snk(buf); return ext(n) + buf[n]; }
            long huge(long a) { char buf[70000]; snk(buf); return buf[a & 7]; }
            int main(int argc, char **argv) {
                (void)argv;
                return add(argc, 2) + (int)saves(argc, 3) + (int)wide(argc)
                    + (int)fpwork(1.5, argc) + (int)fib(argc) + (int)sum(2, 3L, 4L)
                    + (int)several(argc, 1) + (int)vla(argc) + (int)huge(argc);
            }
        ";
        let program = Compiler::with_target(
            crate::c5::tests::with_prelude(src),
            crate::badc_codegen::Target::WindowsAarch64,
        )
        .compile()
        .expect("compile");
        let signed = Hardening {
            bti: true,
            pac_ret: true,
            pac_ret_leaf: true,
            ..Hardening::NONE
        };
        for (hardening, optimize) in [
            (Hardening::NONE, false),
            #[cfg(feature = "optimizer")]
            (Hardening::NONE, true),
            (signed, false),
            #[cfg(feature = "optimizer")]
            (signed, true),
        ] {
            let options = crate::badc_codegen::NativeOptions {
                optimize,
                hardening,
                ..Default::default()
            };
            let build = lower_for(
                &program,
                crate::badc_codegen::Target::WindowsAarch64,
                options,
            )
            .expect("lower");
            let (mut framed, mut bare, mut most_exits) = (0, 0, 0);
            for u in &build.a64_unwind {
                let early = build.early_returns.iter().find(|e| e.begin == u.begin);
                let (start, stop) =
                    early.map_or((u.begin, u.end), |e| (u.begin + e.frame, u.begin + e.exit));
                let anchor = (build.func_prologue_native.values())
                    .map(|&p| p as u32)
                    .filter(|p| (u.begin..u.end).contains(p))
                    .min()
                    .unwrap_or(u.begin);
                let decoded = super::super::arm64_unwind::prologue_codes(
                    &build.text,
                    start,
                    anchor.min(stop),
                );
                let recorded = (!u.steps.is_empty())
                    .then(|| super::super::arm64_unwind::codes(&u.steps).expect("codes"));
                assert_eq!(
                    recorded, decoded,
                    "{hardening:?} -O={optimize}: the function at {:#x}: {:?}",
                    u.begin, u.steps
                );
                let sets_fp = |s: &A64Step| matches!(s, A64Step::SetFp | A64Step::AddFp(_));
                framed += usize::from(u.steps.iter().any(sets_fp));
                bare += usize::from(u.steps.is_empty());
                if u.steps.is_empty() {
                    assert!(u.exits.is_empty(), "{:#x}: {:?}", u.begin, u.exits);
                    continue;
                }
                let mut rets = Vec::new();
                for e in &u.exits {
                    let at = u.begin + e.at;
                    let steps = super::super::arm64_unwind::step_codes(&e.steps).expect("codes");
                    let ret = at + 4 * e.steps.len() as u32;
                    assert_eq!(
                        super::super::arm64_unwind::epilogue_codes(&build.text, at),
                        Some((steps.concat(), ret)),
                        "{hardening:?} -O={optimize}: the exit at {at:#x}: {:?}",
                        e.steps
                    );
                    rets.push(ret);
                }
                let words = (start..stop).step_by(4);
                let all: Vec<u32> =
                    (words.filter(|&at| build.text[at as usize..][..4] == RET)).collect();
                assert_eq!(all, rets, "{hardening:?} -O={optimize}: {:#x}", u.begin);
                most_exits = most_exits.max(rets.len());
            }
            // `-O` leaves `add` a full leaf, which `pac-ret+leaf` signs.
            let leaf = optimize && hardening == Hardening::NONE;
            assert!(
                framed >= 5 && (bare > 0) == leaf && most_exits >= 2,
                "{hardening:?} -O={optimize}: {framed} framed, {bare} without a prolog, \
                 {most_exits} exits at most"
            );
        }
    }

    /// Replay of `codes` as `RtlVirtualUnwind` processes them from the body:
    /// in array order, from the RSP the frame register gives, or the body's
    /// RSP, `body`, with none, recording where each register is read; an xmm
    /// save's offset counts from that RSP. Returns `(saved, rsp)`: each
    /// register's slot as a byte offset from the entry RSP, and the RSP the
    /// replay leaves, which must be the entry RSP, where the return address
    /// is.
    #[cfg(badc_x86_64)]
    fn replay(codes: &[u8], frame: u8, rbp: i64, body: i64) -> (Vec<(u8, bool, i64)>, i64) {
        let base = match frame & 0x0F {
            0 => body,
            _ => rbp - 16 * i64::from(frame >> 4),
        };
        let mut rsp = base;
        let mut saved = Vec::new();
        let mut i = 0;
        while i < codes.len() {
            let (op, info) = (codes[i + 1] & 0x0F, codes[i + 1] >> 4);
            let next = |k: usize| u16::from_le_bytes([codes[i + 2 * k], codes[i + 2 * k + 1]]);
            match op {
                UWOP_PUSH_NONVOL => {
                    saved.push((info, false, rsp));
                    rsp += 8;
                }
                UWOP_ALLOC_SMALL => rsp += 8 * (i64::from(info) + 1),
                UWOP_ALLOC_LARGE if info == 0 => {
                    rsp += 8 * i64::from(next(1));
                    i += 2;
                }
                UWOP_SET_FPREG => rsp = base,
                UWOP_SAVE_XMM128 => {
                    saved.push((info, true, base + 16 * i64::from(next(1))));
                    i += 2;
                }
                other => panic!("unexpected unwind code {other}"),
            }
            i += 2;
        }
        (saved, rsp)
    }

    /// A Win64 function's `UNWIND_INFO` describes every non-volatile save:
    /// replaying its codes reads each callee-saved GPR and xmm the prologue
    /// saved from the slot the prologue stored it to, and returns RSP to the
    /// return address. The codes include no `UWOP_SAVE_NONVOL`, the pushes
    /// being `UWOP_PUSH_NONVOL`s. Under `-O` the frames keep no frame
    /// register, and their shapes are each present: the pushes alone, pushes
    /// and a small allocation, a large one, one past a page whose probes
    /// precede it, and xmm saves.
    #[cfg(badc_x86_64)]
    #[test]
    fn win64_unwind_codes_describe_every_save() {
        use crate::Compiler;
        // `spills` holds more values across its call than a page of slots.
        let spilled = (0..600)
            .map(|i| format!("v{i} = q[{i}] ^ a"))
            .collect::<Vec<_>>();
        let summed = (0..600).map(|i| format!("r += v{i};")).collect::<Vec<_>>();
        let src = format!(
            "
            long g(long); double h(double); void snk(char *);
            long f(long a, long b, long c, long d, long e, long k, long i) {{
                long r = g(a) + g(b);
                return r + a * b + c * d + e * k + i * a + b * c + d * e;
            }}
            double fp(double x, double y, double z, double w) {{
                double t = h(x) * y;
                double u = h(t) * z;
                return t + u + h(y) * w + x * y * z * w;
            }}
            long pushes(long a, long b, long c, long n) {{
                long x = a * b, y = b * c, z = a ^ c, w = a + c, v = b - a;
                while (n-- > 0) {{ x += y; y ^= z; z += w; w ^= v; v += x; }}
                return x + y + z + w + v;
            }}
            long wide(long a) {{ char buf[600]; snk(buf); return g(a) + a + buf[a & 63]; }}
            volatile long q[600];
            long spills(long a) {{
                long {};
                long r = g(a);
                {}
                return r;
            }}
            int main(void) {{
                return (int)(f(1, 2, 3, 4, 5, 6, 7) + fp(1, 2, 3, 4) + pushes(1, 2, 3, 4)
                    + wide(5) + spills(6));
            }}
        ",
            spilled.join(", "),
            summed.join(" ")
        );
        let program = Compiler::new(crate::c5::tests::with_prelude(&src))
            .compile()
            .expect("compile");
        let (mut gprs, mut xmms, mut shapes) = (0, 0, [0usize; 5]);
        for &optimize in crate::badc_codegen::test_targets::optimization_levels() {
            let options = crate::badc_codegen::NativeOptions {
                optimize,
                ..Default::default()
            };
            // The full register pool, so the pressure caps leave `pushes` its
            // callee-saved registers rather than spill slots.
            let build = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
                usize::MAX,
                usize::MAX,
                || lower_for(&program, crate::badc_codegen::Target::WindowsX64, options),
            )
            .expect("lower");
            for uw in build.fn_unwind.iter().filter(|u| !u.leaf) {
                let (codes, _, frame) = build_unwind_codes(uw, 0);
                let want = if optimize { 0 } else { UNWIND_REG_RBP };
                assert_eq!(frame & 0x0F, want, "the function at {:#x}", uw.begin);
                assert!(codes.chunks(2).all(|c| c[1] & 0x0F != UWOP_SAVE_NONVOL));
                // The prologue's own account of each slot, from the entry
                // RSP: a push stores at the RSP it leaves, an xmm store at
                // its offset from the RSP at that point.
                let (mut rsp, mut rbp, mut want) = (0i64, 0i64, Vec::new());
                for &(_, step) in &uw.steps {
                    match step {
                        PrologueStep::Push(r) => {
                            rsp -= 8;
                            want.push((r, false, rsp));
                        }
                        PrologueStep::Alloc(n) => rsp -= i64::from(n),
                        PrologueStep::SaveXmm { xmm, off } => {
                            want.push((xmm, true, rsp + i64::from(off)));
                        }
                        PrologueStep::SetFrame(off) => rbp = rsp + i64::from(off),
                    }
                }
                let (mut saved, rsp) = replay(&codes, frame, rbp, rsp);
                saved.sort();
                want.sort();
                assert_eq!(saved, want, "the function at {:#x}", uw.begin);
                assert_eq!(rsp, 0, "RSP back at the return address");
                gprs += want.iter().filter(|w| !w.1 && w.0 != 5).count();
                xmms += want.iter().filter(|w| w.1).count();
                if optimize {
                    let alloc = (uw.steps.iter())
                        .find_map(|s| matches!(s.1, PrologueStep::Alloc(_)).then_some(s.1));
                    let shape = match alloc {
                        None => 0,
                        Some(PrologueStep::Alloc(n)) if n > 4096 => 3,
                        Some(PrologueStep::Alloc(n)) if n > 128 => 2,
                        _ => 1,
                    };
                    shapes[shape] += 1;
                    shapes[4] += usize::from(want.iter().any(|w| w.1));
                }
            }
        }
        if cfg!(feature = "optimizer") {
            assert!(gprs >= 4 && xmms >= 2, "{gprs} GPR and {xmms} xmm saves");
            assert!(
                shapes.iter().all(|&n| n > 0),
                "frame shapes under -O: {shapes:?}"
            );
        }
    }

    /// `DYNAMIC_BASE` / `HIGH_ENTROPY_VA` stay on for every image we emit,
    /// including TLS-using ones.
    #[test]
    fn dll_characteristics_keep_aslr_flags_with_and_without_tls() {
        use crate::Compiler;
        for src in [
            "int main() { return 0; }",
            "_Thread_local int counter; int main() { counter = 1; return counter; }",
        ] {
            for target in [
                crate::badc_codegen::Target::WindowsX64,
                crate::badc_codegen::Target::WindowsAarch64,
            ] {
                if !native_target_enabled(target) {
                    continue;
                }
                let program = Compiler::new(crate::c5::tests::with_prelude(src))
                    .compile()
                    .expect("compile");
                let build = lower_for(
                    &program,
                    target,
                    crate::badc_codegen::NativeOptions::default(),
                )
                .expect("lower");
                let machine = match target {
                    crate::badc_codegen::Target::WindowsX64 => Machine::X86_64,
                    crate::badc_codegen::Target::WindowsAarch64 => Machine::Aarch64,
                    _ => unreachable!(),
                };
                let bytes = write(&program, &build, machine, target).expect("write PE");
                let dll_chars = read_dll_characteristics(&bytes);
                assert_ne!(
                    dll_chars & IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE,
                    0,
                    "{target:?}: DYNAMIC_BASE must always be set"
                );
                assert_ne!(
                    dll_chars & IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA,
                    0,
                    "{target:?}: HIGH_ENTROPY_VA must always be set"
                );
                assert_ne!(
                    dll_chars & IMAGE_DLLCHARACTERISTICS_NX_COMPAT,
                    0,
                    "{target:?}: NX_COMPAT must always be set"
                );
            }
        }
    }

    /// TLS-using images must carry a `.reloc` section covering the three
    /// absolute VAs inside the TLS directory; otherwise the ASLR-aware
    /// loader would write the chosen `_tls_index` to a stale address and
    /// the process would crash with STATUS_ACCESS_VIOLATION on real
    /// Windows.
    #[test]
    fn thread_local_emits_reloc_section() {
        use crate::Compiler;
        let src = "_Thread_local int counter; int main() { counter = 1; return counter; }";
        for target in [
            crate::badc_codegen::Target::WindowsX64,
            crate::badc_codegen::Target::WindowsAarch64,
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let program = Compiler::new(crate::c5::tests::with_prelude(src))
                .compile()
                .expect("compile");
            let build = lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::default(),
            )
            .expect("lower");
            let machine = match target {
                crate::badc_codegen::Target::WindowsX64 => Machine::X86_64,
                crate::badc_codegen::Target::WindowsAarch64 => Machine::Aarch64,
                _ => unreachable!(),
            };
            let bytes = write(&program, &build, machine, target).expect("write PE");

            // DataDirectory[5] (BaseRelocation) must point at a non-empty
            // block.
            let (reloc_rva, reloc_dir_size) = read_data_directory(&bytes, DATA_DIRECTORY_BASERELOC);
            assert_ne!(reloc_rva, 0, "{target:?}: missing .reloc directory");
            assert_eq!(
                reloc_dir_size, 16,
                "{target:?}: expected 16-byte .reloc block"
            );

            let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
            let coff_off = pe_off + 4;
            let n_sections =
                u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
            let optional_off = coff_off + COFF_HEADER_SIZE;
            let optional_size =
                u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
            let sections_off = optional_off + optional_size;
            let mut reloc_file_off: Option<usize> = None;
            for i in 0..n_sections {
                let h = sections_off + i * SECTION_HEADER_SIZE;
                let v_addr = u32::from_le_bytes(bytes[h + 12..h + 16].try_into().unwrap());
                let v_size = u32::from_le_bytes(bytes[h + 8..h + 12].try_into().unwrap());
                let p_off = u32::from_le_bytes(bytes[h + 20..h + 24].try_into().unwrap());
                if reloc_rva >= v_addr && reloc_rva < v_addr + v_size {
                    reloc_file_off = Some((p_off + (reloc_rva - v_addr)) as usize);
                    break;
                }
            }
            let reloc_file_off = reloc_file_off.expect(".reloc must lie inside a section");

            let size_of_block = u32::from_le_bytes(
                bytes[reloc_file_off + 4..reloc_file_off + 8]
                    .try_into()
                    .unwrap(),
            );
            assert_eq!(size_of_block, 16, "{target:?}: SizeOfBlock should be 16");
            for slot in 0..3 {
                let off = reloc_file_off + 8 + slot * 2;
                let entry = u16::from_le_bytes([bytes[off], bytes[off + 1]]);
                let entry_type = (entry >> 12) & 0xF;
                assert_eq!(
                    entry_type, 10,
                    "{target:?}: entry {slot} must be IMAGE_REL_BASED_DIR64"
                );
            }
            let pad_off = reloc_file_off + 8 + 3 * 2;
            let pad = u16::from_le_bytes([bytes[pad_off], bytes[pad_off + 1]]);
            assert_eq!(pad, 0, "{target:?}: trailing pad entry must be ABSOLUTE");
        }
    }

    /// TLS-free images must NOT carry a `.reloc` section -- they have no
    /// absolute pointers, so a `.reloc` would be dead weight.
    #[test]
    fn no_tls_means_no_reloc_section() {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let program = Compiler::new("int main() { return 0; }".to_string())
            .compile()
            .expect("compile");
        let build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&program, &build, machine, target).expect("write PE");
        let (rva, size) = read_data_directory(&bytes, DATA_DIRECTORY_BASERELOC);
        assert_eq!(rva, 0, "TLS-free image must not advertise .reloc RVA");
        assert_eq!(size, 0, "TLS-free image must not advertise .reloc size");
    }

    /// Read COFF Characteristics from the binary.
    fn read_coff_characteristics(bytes: &[u8]) -> u16 {
        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        u16::from_le_bytes(bytes[pe_off + 22..pe_off + 24].try_into().unwrap())
    }

    /// Shared-library output (`OutputKind::SharedLibrary`) flips the
    /// `IMAGE_FILE_DLL` characteristic and adds an `IMAGE_EXPORT_DIRECTORY`
    /// for each `#pragma export` symbol.
    #[test]
    fn dll_output_emits_export_directory_and_dll_flag() {
        use crate::Compiler;
        let src = "
            int answer() { return 42; }
            #pragma export(answer)
            int main() { return 0; }
        ";
        for (machine, target) in [
            (Machine::X86_64, crate::badc_codegen::Target::WindowsX64),
            (
                Machine::Aarch64,
                crate::badc_codegen::Target::WindowsAarch64,
            ),
        ] {
            if !native_target_enabled(target) {
                continue;
            }
            let program = Compiler::with_target(crate::c5::tests::with_prelude(src), target)
                .compile()
                .expect("compile");
            let build = lower_for(
                &program,
                target,
                crate::badc_codegen::NativeOptions::new().with_shared_library(),
            )
            .expect("lower");
            let bytes = write(&program, &build, machine, target).expect("write PE");

            let chars = read_coff_characteristics(&bytes);
            assert_ne!(
                chars & IMAGE_FILE_DLL,
                0,
                "{machine:?}: IMAGE_FILE_DLL must be set for shared-library output"
            );

            let (export_rva, export_size) = read_data_directory(&bytes, DATA_DIRECTORY_EXPORT);
            assert_ne!(export_rva, 0, "{machine:?}: missing Export Directory");
            assert!(
                export_size >= 40,
                "{machine:?}: Export Directory must be at least 40 bytes (the IMAGE_EXPORT_DIRECTORY header)"
            );

            let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
            let coff_off = pe_off + 4;
            let n_sections =
                u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
            let optional_off = coff_off + COFF_HEADER_SIZE;
            let optional_size =
                u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
            let sections_off = optional_off + optional_size;
            let mut edata_file_off: Option<usize> = None;
            for i in 0..n_sections {
                let h = sections_off + i * SECTION_HEADER_SIZE;
                let v_addr = u32::from_le_bytes(bytes[h + 12..h + 16].try_into().unwrap());
                let v_size = u32::from_le_bytes(bytes[h + 8..h + 12].try_into().unwrap());
                let p_off = u32::from_le_bytes(bytes[h + 20..h + 24].try_into().unwrap());
                if export_rva >= v_addr && export_rva < v_addr + v_size {
                    edata_file_off = Some((p_off + (export_rva - v_addr)) as usize);
                    break;
                }
            }
            let edata_file_off = edata_file_off.expect(".edata must lie inside a section");
            let n_funcs = u32::from_le_bytes(
                bytes[edata_file_off + 20..edata_file_off + 24]
                    .try_into()
                    .unwrap(),
            );
            let n_names = u32::from_le_bytes(
                bytes[edata_file_off + 24..edata_file_off + 28]
                    .try_into()
                    .unwrap(),
            );
            assert_eq!(
                n_funcs, 1,
                "{machine:?}: NumberOfFunctions must equal the export count"
            );
            assert_eq!(
                n_names, 1,
                "{machine:?}: NumberOfNames must equal the export count"
            );
        }
    }

    /// DllMain stubs returning TRUE: x86_64 is `mov eax, 1; ret` (`B8 01 00
    /// 00 00 C3`); aarch64 is `mov w0, #1; ret` (4-byte `enc_movz` + 4-byte
    /// `enc_ret(x30)`).
    #[test]
    fn dllmain_stub_returns_true() {
        let s_x64 = build_entry_stub(Machine::X86_64, true);
        assert_eq!(
            s_x64.bytes,
            vec![0xB8, 0x01, 0x00, 0x00, 0x00, 0xC3],
            "x64 DllMain must be `mov eax, 1; ret`"
        );
        assert!(s_x64.direct_call_runtime.is_empty());
        assert!(s_x64.direct_call_main_offset.is_none());

        let s_arm = build_entry_stub(Machine::Aarch64, true);
        assert_eq!(s_arm.bytes.len(), 8);
        // First word: movz w0, #1 => 0x52800020 (movz is the 32-bit form
        // because Rd is x0 / w0 with sf=0; we emit the 64-bit movz with
        // imm=1, low lane, which also clears the upper lanes --
        // semantically the same single bit).
        let first = u32::from_le_bytes([
            s_arm.bytes[0],
            s_arm.bytes[1],
            s_arm.bytes[2],
            s_arm.bytes[3],
        ]);
        let second = u32::from_le_bytes([
            s_arm.bytes[4],
            s_arm.bytes[5],
            s_arm.bytes[6],
            s_arm.bytes[7],
        ]);
        assert_eq!(first, 0xD280_0020, "expected `movz x0, #1`");
        assert_eq!(second, 0xD65F_03C0, "expected `ret` against x30");
    }

    /// `AddressOfEntryPoint` lives at Optional Header offset 16;
    /// `BaseOfCode` at offset 20.
    fn read_entry_point_and_base_of_code(bytes: &[u8]) -> (u32, u32) {
        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        let optional_off = pe_off + 4 + COFF_HEADER_SIZE;
        let entry = u32::from_le_bytes(
            bytes[optional_off + 16..optional_off + 20]
                .try_into()
                .unwrap(),
        );
        let base = u32::from_le_bytes(
            bytes[optional_off + 20..optional_off + 24]
                .try_into()
                .unwrap(),
        );
        (entry, base)
    }

    /// Default `--shared` build (no user `DllMain`): `AddressOfEntryPoint`
    /// must equal `BaseOfCode` because the boilerplate `mov eax, 1; ret`
    /// stub sits at the start of `.text` and is what the loader calls on
    /// `DLL_PROCESS_ATTACH`.
    #[test]
    fn dll_without_user_dllmain_uses_stub_at_base_of_code() {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let src = "
            int answer() { return 42; }
            #pragma export(answer)
        ";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::new().with_shared_library(),
        )
        .expect("lower");
        let bytes = write(&program, &build, machine, target).expect("write PE");
        let (entry, base) = read_entry_point_and_base_of_code(&bytes);
        assert_eq!(
            entry, base,
            "without a user DllMain the stub sits at the start of .text \
             and AddressOfEntryPoint == BaseOfCode"
        );
    }

    /// User-defined `DllMain` overrides the stub: the writer must point
    /// `AddressOfEntryPoint` at the user's body inside `build.text` rather
    /// than at the start of `.text`.
    #[test]
    fn dll_with_user_dllmain_skips_stub() {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let src = "
            int dummy(int x) { return x; }
            int DllMain(int hinst, int reason, int reserved) {
                return dummy(1);
            }
        ";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let dllmain_pc = program
            .dllmain_pc
            .expect("compiler must record dllmain_pc when source defines DllMain");
        let build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::new().with_shared_library(),
        )
        .expect("lower");
        let dllmain_native_off = build.pc_to_native[dllmain_pc] as u32;
        assert!(
            dllmain_native_off > 0,
            "with `dummy` defined before DllMain, the lowering \
             should leave DllMain past offset 0 in build.text \
             (got {dllmain_native_off:#x})"
        );
        let bytes = write(&program, &build, machine, target).expect("write PE");
        let (entry, base) = read_entry_point_and_base_of_code(&bytes);
        assert_eq!(
            entry,
            base + dllmain_native_off,
            "AddressOfEntryPoint must target the user's DllMain at \
             BaseOfCode + pc_to_native[dllmain_pc]"
        );
    }

    /// `#pragma subsystem(windows)` sets Subsystem to
    /// `IMAGE_SUBSYSTEM_WINDOWS_GUI` and selects the WinMain-shaped stub.
    #[test]
    fn gui_subsystem_sets_gui_and_hardcodes_no_imports() {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let src = "
            #pragma subsystem(windows)
            #pragma entrypoint(WinMain)
            int WinMain(long hinst, long prev, char *cmd, int show) {
                (void)hinst; (void)prev; (void)cmd;
                return show;
            }
        ";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&program, &build, machine, target).expect("write PE");

        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        let optional_off = pe_off + 4 + COFF_HEADER_SIZE;
        let subsystem = u16::from_le_bytes([bytes[optional_off + 68], bytes[optional_off + 69]]);
        assert_eq!(
            subsystem, IMAGE_SUBSYSTEM_WINDOWS_GUI,
            "`#pragma subsystem(windows)` must set Subsystem to WINDOWS_GUI"
        );

        let contains =
            |needle: &str| -> bool { bytes.windows(needle.len()).any(|w| w == needle.as_bytes()) };
        assert!(
            !contains("GetModuleHandleA"),
            "writer must not hardcode kernel32!GetModuleHandleA"
        );
        assert!(
            !contains("GetCommandLineA"),
            "writer must not hardcode kernel32!GetCommandLineA"
        );
        assert!(
            !contains("__getmainargs"),
            "writer must not hardcode msvcrt!__getmainargs"
        );
    }

    /// Passthrough subsystems (NT-native, UEFI) skip the entry stub.
    fn passthrough_subsystem_skips_stub(pragma: &str, expected_subsystem: u16) {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let src = format!(
            "
            #pragma subsystem({pragma})
            #pragma entrypoint(Entry)
            long Entry(long a, long b) {{ (void)a; (void)b; return 0; }}
            "
        );
        let program = Compiler::new(src).compile().expect("compile");
        let build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let entry_native_off = build.entry_offset as u32;
        let bytes = write(&program, &build, machine, target).expect("write PE");

        let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        let optional_off = pe_off + 4 + COFF_HEADER_SIZE;
        let subsystem = u16::from_le_bytes([bytes[optional_off + 68], bytes[optional_off + 69]]);
        assert_eq!(
            subsystem, expected_subsystem,
            "`#pragma subsystem({pragma})` must set Subsystem to {expected_subsystem}"
        );

        // 2) AddressOfEntryPoint must target the user's `Entry`
        let (entry_rva, base) = read_entry_point_and_base_of_code(&bytes);
        assert_eq!(
            entry_rva,
            base + entry_native_off,
            "passthrough subsystem must point AddressOfEntryPoint at the user's entry \
             (BaseOfCode {base:#x} + entry_offset {entry_native_off:#x}) -- got {entry_rva:#x}"
        );

        for needle in &[
            "__getmainargs",
            "exit",
            "GetModuleHandleA",
            "GetCommandLineA",
        ] {
            assert!(
                !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
                "passthrough subsystem `{pragma}` must NOT import {needle}"
            );
        }
    }

    #[test]
    fn native_subsystem_skips_stub() {
        passthrough_subsystem_skips_stub("native", IMAGE_SUBSYSTEM_NATIVE);
    }

    #[test]
    fn driver_subsystem_skips_stub() {
        passthrough_subsystem_skips_stub("driver", IMAGE_SUBSYSTEM_NATIVE);
    }

    #[test]
    fn efi_application_subsystem_skips_stub() {
        passthrough_subsystem_skips_stub("efi_application", IMAGE_SUBSYSTEM_EFI_APPLICATION);
    }

    #[test]
    fn efi_boot_service_driver_subsystem_skips_stub() {
        passthrough_subsystem_skips_stub(
            "efi_boot_service_driver",
            IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER,
        );
    }

    #[test]
    fn efi_runtime_driver_subsystem_skips_stub() {
        passthrough_subsystem_skips_stub("efi_runtime_driver", IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER);
    }

    #[test]
    fn efi_rom_subsystem_skips_stub() {
        passthrough_subsystem_skips_stub("efi_rom", IMAGE_SUBSYSTEM_EFI_ROM);
    }

    /// AArch64 cover for the NT-native passthrough case.
    #[cfg(badc_aarch64)]
    #[test]
    fn native_subsystem_skips_stub_on_aarch64() {
        use crate::Compiler;
        let src = "
            #pragma subsystem(native)
            #pragma entrypoint(NtProcessStartup)
            long NtProcessStartup(long peb) { (void)peb; return 0; }
        ";
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let build = lower_for(
            &program,
            crate::badc_codegen::Target::WindowsAarch64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let entry_native_off = build.entry_offset as u32;
        let bytes = write(
            &program,
            &build,
            Machine::Aarch64,
            crate::badc_codegen::Target::WindowsAarch64,
        )
        .expect("write PE");
        let (entry_rva, base) = read_entry_point_and_base_of_code(&bytes);
        assert_eq!(
            entry_rva,
            base + entry_native_off,
            "AArch64 native passthrough must direct-target the user's entry"
        );
    }

    /// Executables keep `IMAGE_FILE_DLL` cleared and have no Export
    /// Directory.
    #[test]
    fn executable_output_keeps_dll_flag_clear() {
        use crate::Compiler;
        let (machine, target) = test_pe_target();
        let program = Compiler::new("int main() { return 0; }".to_string())
            .compile()
            .expect("compile");
        let build = lower_for(
            &program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&program, &build, machine, target).expect("write PE");
        let chars = read_coff_characteristics(&bytes);
        assert_eq!(
            chars & IMAGE_FILE_DLL,
            0,
            "executables must not advertise IMAGE_FILE_DLL"
        );
        let (rva, size) = read_data_directory(&bytes, DATA_DIRECTORY_EXPORT);
        assert_eq!(rva, 0, "executables must not advertise an Export Directory");
        assert_eq!(size, 0);
    }

    /// End-to-end format check: build an aarch64 Windows PE for a trivial
    /// program and verify the on-disk byte layout claims the right
    /// architecture.
    #[cfg(badc_aarch64)]
    #[test]
    fn aarch64_pe_format_is_well_formed() {
        use crate::Compiler;
        let program = Compiler::new("int main() { return 42; }".to_string())
            .compile()
            .expect("compile");
        let build = lower_for(
            &program,
            crate::badc_codegen::Target::WindowsAarch64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(
            &program,
            &build,
            Machine::Aarch64,
            crate::badc_codegen::Target::WindowsAarch64,
        )
        .expect("write PE");

        assert_eq!(&bytes[0..2], b"MZ");
        let pe_off = u32::from_le_bytes([bytes[60], bytes[61], bytes[62], bytes[63]]) as usize;
        assert_eq!(&bytes[pe_off..pe_off + 4], b"PE\0\0");
        let machine_field = u16::from_le_bytes([bytes[pe_off + 4], bytes[pe_off + 5]]);
        assert_eq!(machine_field, IMAGE_FILE_MACHINE_ARM64);
        let optional_off = pe_off + 4 + COFF_HEADER_SIZE;
        let optional_magic = u16::from_le_bytes([bytes[optional_off], bytes[optional_off + 1]]);
        assert_eq!(optional_magic, PE32_PLUS_MAGIC);
    }
}
