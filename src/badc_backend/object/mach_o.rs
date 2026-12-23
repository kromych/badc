//! Mach-O 64-bit image writer for arm64: the header, the load-command
//! stream, the `__TEXT` / `__DATA_CONST` / `__DATA` segments and the
//! `__LINKEDIT` tables dyld binds from. The CLI shim signs the result;
//! macOS refuses to exec an unsigned image. The image's DWARF goes to its
//! dSYM, as the platform's linker leaves it to `dsymutil`.

mod dsym;

use super::code_signature;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::{EhFrameTarget, PointerSlot};
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::dwarf::{self, LoweredFrame};
use super::unwind_info::{
    self, UNWIND_ARM64_DWARF_SECTION_OFFSET, UNWIND_ARM64_MODE_DWARF, UNWIND_ARM64_MODE_FRAME,
    UNWIND_ARM64_MODE_FRAMELESS, UNWIND_ARM64_MODE_MASK, UNWIND_HAS_LSDA, UNWIND_PERSONALITY_MASK,
    UnwindEntry,
};
use super::{AddrPart, Build, DataRegion, data_region_addr, image};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::layout::{pad_to_align as pad_to, round_up, write_struct};
use crate::badc_codegen::program::Program;

const MH_MAGIC_64: u32 = 0xFEED_FACF;

const CPU_TYPE_ARM64: u32 = 0x0100_000C; // CPU_ARCH_ABI64 | CPU_TYPE_ARM
const CPU_SUBTYPE_ARM64_ALL: u32 = 0;

const MH_EXECUTE: u32 = 0x2;
const MH_DYLIB: u32 = 0x6;
const MH_BUNDLE: u32 = 0x8;

const MH_DYLDLINK: u32 = 0x4;
const MH_TWOLEVEL: u32 = 0x80;
const MH_PIE: u32 = 0x0020_0000;
const MH_HAS_TLV_DESCRIPTORS: u32 = 0x0080_0000;

const LC_REQ_DYLD: u32 = 0x8000_0000;
const LC_SEGMENT_64: u32 = 0x19;
const LC_SYMTAB: u32 = 0x2;
const LC_DYSYMTAB: u32 = 0xB;
const LC_LOAD_DYLINKER: u32 = 0xE;
const LC_LOAD_DYLIB: u32 = 0xC;
const LC_ID_DYLIB: u32 = 0xD;
const LC_DYLD_INFO_ONLY: u32 = 0x22 | LC_REQ_DYLD;
const LC_MAIN: u32 = 0x28 | LC_REQ_DYLD;
const LC_BUILD_VERSION: u32 = 0x32;
const LC_UUID: u32 = 0x1b;
const LC_CODE_SIGNATURE: u32 = 0x1d;
/// `linkedit_data_command`: cmd, cmdsize, dataoff, datasize.
const LINKEDIT_DATA_COMMAND_SIZE: u32 = 16;
const UUID_COMMAND_SIZE: usize = 24;

const VM_PROT_READ: u32 = 1;
const VM_PROT_WRITE: u32 = 2;
const VM_PROT_EXECUTE: u32 = 4;

const PLATFORM_MACOS: u32 = 1;

const PAGE_SIZE: u64 = crate::badc_codegen::layout::MACHO_PAGE_SIZE as u64;

const PAGEZERO_VMSIZE: u64 = 0x1_0000_0000;

const MIN_MACOS: u32 = 11 << 16;
/// The first release whose dyld reads `S_INIT_FUNC_OFFSETS`.
const MIN_MACOS_INIT_OFFSETS: u32 = 12 << 16;
/// The SDK an image claims when the link declares none: libSystem gives
/// an image the behaviors of the SDK it was built against (the allocator
/// among them), and this is the current one.
const SDK_MACOS: u32 = 26 << 16;

const BIND_OPCODE_DONE: u8 = 0x00;
const BIND_OPCODE_SET_DYLIB_ORDINAL_IMM: u8 = 0x10;
const BIND_OPCODE_SET_DYLIB_ORDINAL_ULEB: u8 = 0x20;
const BIND_OPCODE_SET_DYLIB_SPECIAL_IMM: u8 = 0x30;
const BIND_SPECIAL_DYLIB_FLAT_LOOKUP_IMM: u8 = 0x0E;
/// `BIND_SPECIAL_DYLIB_MAIN_EXECUTABLE` (-1) in the opcode's low nibble.
const BIND_SPECIAL_DYLIB_MAIN_EXECUTABLE_IMM: u8 = 0x0F;
const BIND_OPCODE_SET_SYMBOL_TRAILING_FLAGS_IMM: u8 = 0x40;
const BIND_SYMBOL_FLAGS_WEAK_IMPORT: u8 = 0x01;
const BIND_OPCODE_SET_TYPE_IMM: u8 = 0x50;
const BIND_OPCODE_SET_ADDEND_SLEB: u8 = 0x60;
const BIND_OPCODE_SET_SEGMENT_AND_OFFSET_ULEB: u8 = 0x70;
const BIND_OPCODE_DO_BIND: u8 = 0x90;

const REBASE_OPCODE_DONE: u8 = 0x00;
const REBASE_OPCODE_SET_TYPE_IMM: u8 = 0x10;
const REBASE_OPCODE_SET_SEGMENT_AND_OFFSET_ULEB: u8 = 0x20;
const REBASE_OPCODE_DO_REBASE_IMM_TIMES: u8 = 0x50;

const REBASE_TYPE_POINTER: u8 = 1;

const BIND_TYPE_POINTER: u8 = 1;

const N_UNDF: u8 = 0x0;
const N_SECT: u8 = 0xE;
const N_EXT: u8 = 0x01;
const NO_SECT: u8 = 0;
const N_WEAK_REF: u16 = 0x0040;
const N_WEAK_DEF: u16 = 0x0080;
const EXPORT_SYMBOL_FLAGS_WEAK_DEFINITION: u64 = 0x04;
const DYNAMIC_LOOKUP_ORDINAL: u8 = 0xFE;
const EXECUTABLE_ORDINAL: u8 = 0xFF;
/// `n_sect` is one byte and numbers an image's sections from 1
/// (`<mach-o/nlist.h>`, `MAX_SECT`). The writer's own sections take up to
/// 17 of the numbers: 11 of code and data, and the 6 of `__DWARF` the
/// dSYM numbers after them.
const MAX_SECT: usize = 255;
const MAX_NAMED_SECTIONS: usize = MAX_SECT - 17;
/// Family whose region held a named section's bytes, hence the segment it
/// is declared in: `__TEXT` ahead of `__text` or past `__const`,
/// `__DATA_CONST` past its `__const`, `__DATA` past `__data` or past `__bss`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NamedFamily {
    Code,
    Const,
    DataConst,
    Data,
    Bss,
}

/// A named section given a section of its own inside its family's segment.
struct NamedOut<'a> {
    name: &'a str,
    family: NamedFamily,
    /// [`crate::badc_codegen::NamedSection::literals`].
    literals: Option<u8>,
    start: u64,
    size: u64,
    addr: u64,
    fileoff: u32,
    align_log2: u32,
}

/// Named-section counts per family, which shift every global section index
/// past the family they ride in.
#[derive(Clone, Copy, Default)]
struct NamedCounts {
    code: u8,
    konst: u8,
    data_const: u8,
    data: u8,
}

const SG_READ_ONLY: u32 = 0x10;

const S_ATTR_DEBUG: u32 = 0x0200_0000;
/// A section holding instructions, which debuggers resolve code in.
const S_ATTR_SOME_INSTRUCTIONS: u32 = 0x0000_0400;
/// ld64's `__eh_frame` type: `S_COALESCED` and three attributes.
const S_EH_FRAME_FLAGS: u32 = 0x6800_000B;
/// `S_INIT_FUNC_OFFSETS`: 32-bit offsets from `__TEXT` to initializer functions.
const S_INIT_FUNC_OFFSETS: u32 = 0x16;

/// Mach-O section type bits used by the TLV layout.
#[allow(dead_code)]
const S_ZEROFILL: u32 = 0x1; // __bss (zero-fill, no file backing)
pub(crate) const S_THREAD_LOCAL_REGULAR: u32 = 0x11; // __thread_data (init data)
pub(crate) const S_THREAD_LOCAL_ZEROFILL: u32 = 0x12; // __thread_bss (zero-fill)
pub(crate) const S_THREAD_LOCAL_VARIABLES: u32 = 0x13; // __thread_vars (descriptors)

/// A `__thread_vars` entry: the bootstrap routine, a key, the variable's
/// offset in the thread's block.
pub(crate) const TLV_DESCRIPTOR_SIZE: u64 = 24;

const TLV_BOOTSTRAP_SYMBOL: &str = "__tlv_bootstrap";

// On-disk shapes. Mach-O is little-endian on every CPU we target, so the
// in-memory layout *is* the wire format.

/// `mach_header_64` -- the file header at offset 0.
#[repr(C)]
#[derive(Copy, Clone)]
struct MachHeader64 {
    magic: u32,
    cputype: u32,
    cpusubtype: u32,
    filetype: u32,
    ncmds: u32,
    sizeofcmds: u32,
    flags: u32,
    reserved: u32,
}

const MACH_HEADER_64_SIZE: usize = 32;
const _: () = assert!(core::mem::size_of::<MachHeader64>() == MACH_HEADER_64_SIZE);

/// `segment_command_64` -- one `LC_SEGMENT_64` load command.
#[repr(C)]
#[derive(Copy, Clone)]
struct SegmentCommand64 {
    cmd: u32,
    cmdsize: u32,
    segname: [u8; 16],
    vmaddr: u64,
    vmsize: u64,
    fileoff: u64,
    filesize: u64,
    maxprot: u32,
    initprot: u32,
    nsects: u32,
    flags: u32,
}

const SEGMENT_COMMAND_64_SIZE: usize = 72;
const _: () = assert!(core::mem::size_of::<SegmentCommand64>() == SEGMENT_COMMAND_64_SIZE);

/// `section_64` -- one section header inside a `SegmentCommand64`.
#[repr(C)]
#[derive(Copy, Clone)]
struct Section64 {
    sectname: [u8; 16],
    segname: [u8; 16],
    addr: u64,
    size: u64,
    offset: u32,
    align: u32,
    reloff: u32,
    nreloc: u32,
    flags: u32,
    reserved1: u32,
    reserved2: u32,
    reserved3: u32,
}

const SECTION_64_SIZE: usize = 80;
const _: () = assert!(core::mem::size_of::<Section64>() == SECTION_64_SIZE);

/// `dyld_info_command` -- pointers into __LINKEDIT for dyld's rebase / bind
/// / weak-bind / lazy-bind / export streams.
#[repr(C)]
#[derive(Copy, Clone)]
struct DyldInfoCommand {
    cmd: u32,
    cmdsize: u32,
    rebase_off: u32,
    rebase_size: u32,
    bind_off: u32,
    bind_size: u32,
    weak_bind_off: u32,
    weak_bind_size: u32,
    lazy_bind_off: u32,
    lazy_bind_size: u32,
    export_off: u32,
    export_size: u32,
}

const DYLD_INFO_COMMAND_SIZE: usize = 48;
const _: () = assert!(core::mem::size_of::<DyldInfoCommand>() == DYLD_INFO_COMMAND_SIZE);

/// `symtab_command` -- classic symbol-table + string-table pointers.
#[repr(C)]
#[derive(Copy, Clone)]
struct SymtabCommand {
    cmd: u32,
    cmdsize: u32,
    symoff: u32,
    nsyms: u32,
    stroff: u32,
    strsize: u32,
}

const SYMTAB_COMMAND_SIZE: usize = 24;
const _: () = assert!(core::mem::size_of::<SymtabCommand>() == SYMTAB_COMMAND_SIZE);

/// `dysymtab_command` -- partitions the symbol table into local /
/// external-defined / undefined ranges and points at the indirect symbol
/// table.
#[repr(C)]
#[derive(Copy, Clone)]
struct DysymtabCommand {
    cmd: u32,
    cmdsize: u32,
    ilocalsym: u32,
    nlocalsym: u32,
    iextdefsym: u32,
    nextdefsym: u32,
    iundefsym: u32,
    nundefsym: u32,
    tocoff: u32,
    ntoc: u32,
    modtaboff: u32,
    nmodtab: u32,
    extrefsymoff: u32,
    nextrefsyms: u32,
    indirectsymoff: u32,
    nindirectsyms: u32,
    extreloff: u32,
    nextrel: u32,
    locreloff: u32,
    nlocrel: u32,
}

const DYSYMTAB_COMMAND_SIZE: usize = 80;
const _: () = assert!(core::mem::size_of::<DysymtabCommand>() == DYSYMTAB_COMMAND_SIZE);

/// `entry_point_command` (`LC_MAIN`) -- file offset of the entry point plus
/// a stack-size hint.
#[repr(C)]
#[derive(Copy, Clone)]
struct EntryPointCommand {
    cmd: u32,
    cmdsize: u32,
    entryoff: u64,
    stacksize: u64,
}

const ENTRY_POINT_COMMAND_SIZE: usize = 24;
const _: () = assert!(core::mem::size_of::<EntryPointCommand>() == ENTRY_POINT_COMMAND_SIZE);

/// `build_version_command` (with `ntools = 0`) -- platform / minOS / SDK.
#[repr(C)]
#[derive(Copy, Clone)]
struct BuildVersionCommand {
    cmd: u32,
    cmdsize: u32,
    platform: u32,
    minos: u32,
    sdk: u32,
    ntools: u32,
}

const BUILD_VERSION_COMMAND_SIZE: usize = 24;
const _: () = assert!(core::mem::size_of::<BuildVersionCommand>() == BUILD_VERSION_COMMAND_SIZE);

/// `dylinker_command` header (without the trailing NUL-padded path).
#[repr(C)]
#[derive(Copy, Clone)]
struct DylinkerCommandHead {
    cmd: u32,
    cmdsize: u32,
    name_offset: u32,
}

const DYLINKER_COMMAND_HEAD_SIZE: usize = 12;
const _: () = assert!(core::mem::size_of::<DylinkerCommandHead>() == DYLINKER_COMMAND_HEAD_SIZE);

/// `dylib_command` header (without the trailing NUL-padded name).
#[repr(C)]
#[derive(Copy, Clone)]
struct DylibCommandHead {
    cmd: u32,
    cmdsize: u32,
    name_offset: u32,
    timestamp: u32,
    current_version: u32,
    compatibility_version: u32,
}

const DYLIB_COMMAND_HEAD_SIZE: usize = 24;
const _: () = assert!(core::mem::size_of::<DylibCommandHead>() == DYLIB_COMMAND_HEAD_SIZE);

/// `nlist_64` -- one symbol-table entry.
#[repr(C)]
#[derive(Copy, Clone)]
struct Nlist64 {
    n_strx: u32,
    n_type: u8,
    n_sect: u8,
    n_desc: u16,
    n_value: u64,
}

const NLIST_64_SIZE: usize = 16;
const _: () = assert!(core::mem::size_of::<Nlist64>() == NLIST_64_SIZE);

/// Pack a name into the 16-byte `segname` / `sectname` field, NUL- padded.
fn pack_name16(name: &str) -> [u8; 16] {
    debug_assert!(name.len() <= 16, "segment/section name too long: {name:?}");
    let mut buf = [0u8; 16];
    for (i, b) in name.as_bytes().iter().take(16).enumerate() {
        buf[i] = *b;
    }
    buf
}

/// LEB128 unsigned encoding -- 7-bit groups, low to high, MSB set on every
/// byte except the last.
fn put_uleb128(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Signed LEB128: 7-bit groups until the rest is the last group's sign.
fn put_sleb128(out: &mut Vec<u8>, mut v: i64) {
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if (v == 0 && byte & 0x40 == 0) || (v == -1 && byte & 0x40 != 0) {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Build the `LC_DYLD_INFO` export trie from `(disk name, address, flags)`
/// triples where `address` is the symbol's offset from the image base. dyld
/// resolves two-level-namespace imports and `dlsym` through this trie, not
/// the classic symbol table, so a shared library without it exports nothing
/// dyld can bind against.
pub(crate) fn build_export_trie(entries: &[(String, u64, u64)]) -> Vec<u8> {
    if entries.is_empty() {
        return Vec::new();
    }
    struct Node {
        /// `(address, export flags)` on a terminal node.
        term: Option<(u64, u64)>,
        edges: Vec<(Vec<u8>, usize)>,
        offset: usize,
    }
    let mut nodes: Vec<Node> = alloc::vec![Node {
        term: None,
        edges: Vec::new(),
        offset: 0,
    }];
    for (name, addr, flags) in entries {
        let bytes = name.as_bytes();
        let mut cur = 0usize;
        let mut pos = 0usize;
        'walk: while pos < bytes.len() {
            for ei in 0..nodes[cur].edges.len() {
                let label = nodes[cur].edges[ei].0.clone();
                let child = nodes[cur].edges[ei].1;
                let mut k = 0;
                while k < label.len() && pos + k < bytes.len() && label[k] == bytes[pos + k] {
                    k += 1;
                }
                if k == 0 {
                    continue;
                }
                if k == label.len() {
                    cur = child;
                    pos += k;
                    continue 'walk;
                }
                let split = nodes.len();
                nodes.push(Node {
                    term: None,
                    edges: alloc::vec![(label[k..].to_vec(), child)],
                    offset: 0,
                });
                nodes[cur].edges[ei] = (label[..k].to_vec(), split);
                cur = split;
                pos += k;
                continue 'walk;
            }
            let leaf = nodes.len();
            nodes.push(Node {
                term: None,
                edges: Vec::new(),
                offset: 0,
            });
            nodes[cur].edges.push((bytes[pos..].to_vec(), leaf));
            cur = leaf;
            pos = bytes.len();
        }
        nodes[cur].term = Some((*addr, *flags));
    }
    let body = |node: &Node, nodes: &[Node]| -> Vec<u8> {
        let mut term = Vec::new();
        if let Some((addr, flags)) = node.term {
            put_uleb128(&mut term, flags);
            put_uleb128(&mut term, addr);
        }
        let mut out = Vec::new();
        put_uleb128(&mut out, term.len() as u64);
        out.extend_from_slice(&term);
        out.push(node.edges.len() as u8);
        for (label, child) in &node.edges {
            out.extend_from_slice(label);
            out.push(0);
            put_uleb128(&mut out, nodes[*child].offset as u64);
        }
        out
    };
    loop {
        let sizes: Vec<usize> = (0..nodes.len())
            .map(|i| body(&nodes[i], &nodes).len())
            .collect();
        let mut off = 0usize;
        let mut changed = false;
        for i in 0..nodes.len() {
            if nodes[i].offset != off {
                nodes[i].offset = off;
                changed = true;
            }
            off += sizes[i];
        }
        if !changed {
            break;
        }
    }
    let mut out = Vec::new();
    for i in 0..nodes.len() {
        out.extend_from_slice(&body(&nodes[i], &nodes));
    }
    while out.len() % 8 != 0 {
        out.push(0);
    }
    out
}

/// A `section_64` header with no relocations.
fn section64(
    sectname: &str,
    segname: &str,
    addr: u64,
    size: u64,
    offset: u32,
    align: u32,
    flags: u32,
) -> Section64 {
    Section64 {
        sectname: pack_name16(sectname),
        segname: pack_name16(segname),
        addr,
        size,
        offset,
        align,
        reloff: 0,
        nreloc: 0,
        flags,
        reserved1: 0,
        reserved2: 0,
        reserved3: 0,
    }
}

/// The longest prefix of `name` whose characters a 16-byte name field holds
/// whole.
fn name_field(name: &str) -> &str {
    let mut end = name.len().min(16);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// `Section64` for one named section, declared inside `segname`.
fn named_section64(n: &NamedOut<'_>, segname: &str, zerofill: bool) -> Section64 {
    use crate::badc_codegen::mach_o_name::{literal_type, section_pair};
    let sectname = section_pair(n.name).map_or_else(|| name_field(n.name), |(_, s)| s);
    let flags = match (zerofill, n.literals) {
        (true, _) => S_ZEROFILL,
        (false, Some(size)) => literal_type(size),
        (false, None) if n.family == NamedFamily::Code => S_ATTR_SOME_INSTRUCTIONS,
        (false, None) => 0,
    };
    section64(
        sectname,
        segname,
        n.addr,
        n.size,
        if zerofill { 0 } else { n.fileoff },
        n.align_log2,
        flags,
    )
}

/// Where a segment sits in memory and in the file.
#[derive(Clone, Copy)]
struct SegmentPlacement {
    vmaddr: u64,
    vmsize: u64,
    fileoff: u64,
    filesize: u64,
}

/// One section's placement inside its segment.
#[derive(Clone, Copy)]
struct SectionPlacement {
    addr: u64,
    size: u64,
    offset: u32,
}

/// The thread-local sections of `__DATA`: `__thread_vars` (a 24-byte
/// descriptor per variable) and the per-thread storage, its first
/// `init_size` bytes file-backed as `__thread_data` and the rest the
/// zero-fill `__thread_bss`, as ld64 lays them out. dyld takes the template
/// from the first of these sections to the end of the last.
#[derive(Clone, Copy)]
struct TlvSections {
    vars: SectionPlacement,
    storage: SectionPlacement,
    /// log2 of the storage's alignment, the section header's `align`.
    storage_align: u32,
    init_size: u64,
}

/// The sizes of `__thread_data` and `__thread_bss`: the template's
/// initialized bytes and the zero fill past them.
fn tlv_storage_sizes(build: &Build) -> (u64, u64) {
    let init = build.tls_init_size.min(build.tls_data.len()) as u64;
    (init, build.tls_len() as u64 - init)
}

/// The storage sections emitted for `sizes`: storage of no bytes keeps an
/// empty `__thread_bss`.
fn tlv_storage_present((init, zero): (u64, u64)) -> (bool, bool) {
    (init > 0, zero > 0 || init == 0)
}

/// `LC_SEGMENT_64` for a segment with no sections (`__PAGEZERO`,
/// `__LINKEDIT`).
fn segment_no_sections(name: &str, place: SegmentPlacement, prot: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(SEGMENT_COMMAND_64_SIZE);
    write_struct(
        &mut out,
        &SegmentCommand64 {
            cmd: LC_SEGMENT_64,
            cmdsize: SEGMENT_COMMAND_64_SIZE as u32,
            segname: pack_name16(name),
            vmaddr: place.vmaddr,
            vmsize: place.vmsize,
            fileoff: place.fileoff,
            filesize: place.filesize,
            maxprot: prot,
            initprot: prot,
            nsects: 0,
            flags: 0,
        },
    );
    debug_assert_eq!(out.len(), SEGMENT_COMMAND_64_SIZE);
    out
}

/// `LC_SEGMENT_64` header for `name` over `sections`, followed by the
/// section headers.
fn segment(
    name: &str,
    place: SegmentPlacement,
    prot: u32,
    flags: u32,
    sections: &[Section64],
) -> Vec<u8> {
    let total = SEGMENT_COMMAND_64_SIZE + sections.len() * SECTION_64_SIZE;
    let mut out = Vec::with_capacity(total);
    write_struct(
        &mut out,
        &SegmentCommand64 {
            cmd: LC_SEGMENT_64,
            cmdsize: total as u32,
            segname: pack_name16(name),
            vmaddr: place.vmaddr,
            vmsize: place.vmsize,
            fileoff: place.fileoff,
            filesize: place.filesize,
            maxprot: prot,
            initprot: prot,
            nsects: sections.len() as u32,
            flags,
        },
    );
    for s in sections {
        write_struct(&mut out, s);
    }
    debug_assert_eq!(out.len(), total);
    out
}

/// `__TEXT`: the named code sections, `__text`, then `__const` (the read-only data prefix, the
/// producer fingerprint and the switch tables; no relocated slot, so the
/// segment's R+X mapping serves it, and no instruction attribute so tools
/// do not decode it), then the read-only named sections, then optional
/// trailing metadata (`__unwind_info`, `__eh_frame`, `__init_offsets`).
fn segment_text(
    place: SegmentPlacement,
    code: &[&NamedOut<'_>],
    text: SectionPlacement,
    konst: SectionPlacement,
    const_align: u32,
    named: &[&NamedOut<'_>],
    trailing: &[(&str, Option<SectionPlacement>, u32, u32)],
) -> Vec<u8> {
    let mut sections: Vec<Section64> = (code.iter())
        .map(|n| named_section64(n, "__TEXT", false))
        .collect();
    sections.extend([
        section64(
            "__text",
            "__TEXT",
            text.addr,
            text.size,
            text.offset,
            2,
            0x8000_0400,
        ),
        section64(
            "__const",
            "__TEXT",
            konst.addr,
            konst.size,
            konst.offset,
            const_align,
            0,
        ),
    ]);
    sections.extend(named.iter().map(|n| named_section64(n, "__TEXT", false)));
    for &(name, sect, align, flags) in trailing {
        if let Some(s) = sect {
            sections.push(section64(
                name, "__TEXT", s.addr, s.size, s.offset, align, flags,
            ));
        }
    }
    segment(
        "__TEXT",
        place,
        VM_PROT_READ | VM_PROT_EXECUTE,
        0,
        &sections,
    )
}

/// `__DATA_CONST`: the relro region, read-only content whose slots dyld
/// writes through the rebase stream; `SG_READ_ONLY` makes dyld drop write
/// permission once the fixups are applied.
fn segment_data_const(
    place: SegmentPlacement,
    const_size: u64,
    align: u32,
    named: &[&NamedOut<'_>],
) -> Vec<u8> {
    let mut sections = alloc::vec![section64(
        "__const",
        "__DATA_CONST",
        place.vmaddr,
        const_size,
        place.fileoff as u32,
        align,
        0
    )];
    sections.extend(
        named
            .iter()
            .map(|n| named_section64(n, "__DATA_CONST", false)),
    );
    segment(
        "__DATA_CONST",
        place,
        VM_PROT_READ | VM_PROT_WRITE,
        SG_READ_ONLY,
        &sections,
    )
}

/// `__DATA`: `__got` (filled by dyld via the bind opcodes, so its type
/// stays `S_REGULAR`), `__data`, the writable named sections, the
/// thread-local sections when present, `__bss` when segregation produced
/// zero-init storage, and the zero-fill named sections.
#[allow(clippy::too_many_arguments)]
fn segment_data(
    place: SegmentPlacement,
    got: SectionPlacement,
    data: SectionPlacement,
    data_align_log2: u32,
    tlv: Option<TlvSections>,
    bss: Option<(u64, u64)>,
    named_data: &[&NamedOut<'_>],
    named_bss: &[&NamedOut<'_>],
) -> Vec<u8> {
    let mut sections = alloc::vec![
        section64("__got", "__DATA", got.addr, got.size, got.offset, 3, 0),
        section64(
            "__data",
            "__DATA",
            data.addr,
            data.size,
            data.offset,
            data_align_log2,
            0
        ),
    ];
    sections.extend(
        named_data
            .iter()
            .map(|n| named_section64(n, "__DATA", false)),
    );
    if let Some(t) = tlv {
        sections.push(section64(
            "__thread_vars",
            "__DATA",
            t.vars.addr,
            t.vars.size,
            t.vars.offset,
            3,
            S_THREAD_LOCAL_VARIABLES,
        ));
        let sizes = (t.init_size, t.storage.size - t.init_size);
        let (data, zero) = tlv_storage_present(sizes);
        if data {
            sections.push(section64(
                "__thread_data",
                "__DATA",
                t.storage.addr,
                sizes.0,
                t.storage.offset,
                t.storage_align,
                S_THREAD_LOCAL_REGULAR,
            ));
        }
        if zero {
            // The zero fill keeps its template offsets, so it starts where
            // the initialized bytes end, at the alignment that address has.
            let align = match sizes.0 {
                0 => t.storage_align,
                n => t.storage_align.min(n.trailing_zeros()),
            };
            sections.push(section64(
                "__thread_bss",
                "__DATA",
                t.storage.addr + sizes.0,
                sizes.1,
                0,
                align,
                S_THREAD_LOCAL_ZEROFILL,
            ));
        }
    }
    if let Some((addr, size)) = bss {
        sections.push(section64("__bss", "__DATA", addr, size, 0, 3, S_ZEROFILL));
    }
    sections.extend(named_bss.iter().map(|n| named_section64(n, "__DATA", true)));
    segment("__DATA", place, VM_PROT_READ | VM_PROT_WRITE, 0, &sections)
}

/// Compute the cmdsize for a variable-length load command whose body is a
/// fixed `head_size` followed by a NUL-terminated path padded to 8 bytes.
fn variable_lc_cmdsize(head_size: usize, path: &str) -> u32 {
    let unpadded = head_size + path.len() + 1;
    let padded = unpadded.next_multiple_of(8);
    padded as u32
}

/// `LC_LOAD_DYLINKER` -- tells dyld it is the dynamic linker.
fn load_dylinker(path: &str) -> Vec<u8> {
    let cmdsize = variable_lc_cmdsize(DYLINKER_COMMAND_HEAD_SIZE, path);
    let mut out = Vec::with_capacity(cmdsize as usize);
    write_struct(
        &mut out,
        &DylinkerCommandHead {
            cmd: LC_LOAD_DYLINKER,
            cmdsize,
            name_offset: DYLINKER_COMMAND_HEAD_SIZE as u32,
        },
    );
    out.extend_from_slice(path.as_bytes());
    out.push(0); // NUL terminator
    pad_to(&mut out, 8);
    debug_assert_eq!(out.len() as u32, cmdsize);
    out
}

/// `LC_LOAD_DYLIB` -- declare a dependency on a shared library that dyld
/// must load before our entry point runs.
fn load_dylib(path: &str) -> Vec<u8> {
    dylib_command(LC_LOAD_DYLIB, path)
}

/// `LC_ID_DYLIB` -- this image's install name.
fn id_dylib(path: &str) -> Vec<u8> {
    dylib_command(LC_ID_DYLIB, path)
}

fn dylib_command(cmd: u32, path: &str) -> Vec<u8> {
    let cmdsize = variable_lc_cmdsize(DYLIB_COMMAND_HEAD_SIZE, path);
    let mut out = Vec::with_capacity(cmdsize as usize);
    write_struct(
        &mut out,
        &DylibCommandHead {
            cmd,
            cmdsize,
            name_offset: DYLIB_COMMAND_HEAD_SIZE as u32,
            timestamp: 0,
            current_version: 0x0001_0000,       // 1.0.0
            compatibility_version: 0x0001_0000, // 1.0.0
        },
    );
    out.extend_from_slice(path.as_bytes());
    out.push(0); // NUL
    pad_to(&mut out, 8);
    debug_assert_eq!(out.len() as u32, cmdsize);
    out
}

/// The identifier an image's code signature names: a library's install
/// name, else the driver's default output name.
fn signature_ident(build: &Build, is_dylib: bool) -> &str {
    match build.shared_lib_name.as_deref() {
        Some(name) if is_dylib => name,
        _ if is_dylib => "c5-output.dylib",
        _ => "a.out",
    }
}

/// `LC_CODE_SIGNATURE` naming `size` bytes of signature at file offset `off`.
fn code_signature_command(off: u64, size: u64) -> Vec<u8> {
    let mut lc = Vec::with_capacity(LINKEDIT_DATA_COMMAND_SIZE as usize);
    for v in [
        LC_CODE_SIGNATURE,
        LINKEDIT_DATA_COMMAND_SIZE,
        off as u32,
        size as u32,
    ] {
        lc.extend_from_slice(&v.to_le_bytes());
    }
    lc
}

/// `LC_UUID` -- 16-byte module-identity blob.
fn uuid_command(text: &[u8], data: &[u8], rodata: &crate::badc_codegen::RodataBuild) -> Vec<u8> {
    fn fnv1a128(bytes: &[u8]) -> [u8; 16] {
        let mut h0: u64 = 0xcbf2_9ce4_8422_2325;
        let mut h1: u64 = 0xa5e8_a87b_7de0_b591;
        for (i, &b) in bytes.iter().enumerate() {
            if i & 1 == 0 {
                h0 ^= b as u64;
                h0 = h0.wrapping_mul(0x100_0000_01b3);
            } else {
                h1 ^= b as u64;
                h1 = h1.wrapping_mul(0x100_0000_01b3);
            }
        }
        let mut out = [0u8; 16];
        out[0..8].copy_from_slice(&h0.to_le_bytes());
        out[8..16].copy_from_slice(&h1.to_le_bytes());
        out[6] = (out[6] & 0x0f) | 0x40;
        out[8] = (out[8] & 0x3f) | 0x80;
        out
    }
    let mut hash_input: Vec<u8> = Vec::with_capacity(text.len() + data.len());
    hash_input.extend_from_slice(text);
    hash_input.extend_from_slice(data);
    // Switch-table entries are patched after this runs, so the blob's bytes
    // are still zero; the routing they will carry lives in the entry list.
    for r in &rodata.rel32 {
        hash_input.extend_from_slice(&r.slot_offset.to_le_bytes());
        hash_input.extend_from_slice(&r.text_offset.to_le_bytes());
    }
    let uuid = fnv1a128(&hash_input);
    let mut out = Vec::with_capacity(UUID_COMMAND_SIZE);
    out.extend_from_slice(&LC_UUID.to_le_bytes());
    out.extend_from_slice(&(UUID_COMMAND_SIZE as u32).to_le_bytes());
    out.extend_from_slice(&uuid);
    debug_assert_eq!(out.len(), UUID_COMMAND_SIZE);
    out
}

/// `LC_BUILD_VERSION` -- platform + min OS + SDK.
fn build_version(minos: u32, sdk: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(BUILD_VERSION_COMMAND_SIZE);
    write_struct(
        &mut out,
        &BuildVersionCommand {
            cmd: LC_BUILD_VERSION,
            cmdsize: BUILD_VERSION_COMMAND_SIZE as u32,
            platform: PLATFORM_MACOS,
            minos,
            sdk,
            ntools: 0,
        },
    );
    debug_assert_eq!(out.len(), BUILD_VERSION_COMMAND_SIZE);
    out
}

/// `LC_MAIN` -- the entry point's file offset and the main thread's stack
/// size, zero for the kernel's default.
fn main_command(entry_file_offset: u64, stacksize: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(ENTRY_POINT_COMMAND_SIZE);
    write_struct(
        &mut out,
        &EntryPointCommand {
            cmd: LC_MAIN,
            cmdsize: ENTRY_POINT_COMMAND_SIZE as u32,
            entryoff: entry_file_offset,
            stacksize,
        },
    );
    debug_assert_eq!(out.len(), ENTRY_POINT_COMMAND_SIZE);
    out
}

/// Native `.text` offset of `__c5_entry`, the startup-runtime entry that
/// runs `__attribute__((constructor))` functions (via the linker's
/// `.init_array`) before the program entry, when the runtime is linked in.
fn c5_entry_native_offset(build: &Build) -> Option<u64> {
    let idx = build.func_names.iter().position(|n| n == "__c5_entry")?;
    let ent_pc = *build.func_ent_pcs.get(idx)?;
    build
        .pc_to_native
        .get(ent_pc)
        .copied()
        .filter(|&o| o != usize::MAX)
        .map(|o| o as u64)
}

/// The `.text` offsets of the `.init_array` functions, for
/// `__TEXT,__init_offsets`, when dyld runs them: in a shared library and in
/// an executable without `__c5_entry`, which otherwise walks the array.
/// Each slot names a function of the image.
fn collect_init_offsets(build: &Build, c5_entry: Option<u64>) -> Result<Vec<u64>, C5Error> {
    let Some((start, len)) = build.init_fini_arrays.init.filter(|_| c5_entry.is_none()) else {
        return Ok(Vec::new());
    };
    let slots = start..start + len;
    let mut targets = alloc::collections::BTreeMap::new();
    for r in build
        .code_relocs
        .iter()
        .filter(|r| slots.contains(&r.data_offset))
    {
        let native = build
            .native_entry(r.target_ent_pc as usize)
            .ok_or_else(|| {
                MachOWriter::internal(format!(
                    "Mach-O writer: `.init_array` slot {:#x} names ent_pc {} with no code",
                    r.data_offset, r.target_ent_pc
                ))
            })?;
        targets.insert(r.data_offset, (native as u64).checked_add_signed(r.addend));
    }
    for r in build
        .label_relocs
        .iter()
        .filter(|r| slots.contains(&r.data_offset))
    {
        targets.insert(r.data_offset, Some(r.text_offset));
    }
    let text_len = build.text.len() as u64;
    slots
        .step_by(8)
        .map(|slot| match targets.get(&slot) {
            Some(&Some(off)) if off < text_len => Ok(off),
            _ => Err(C5Error::hard(
                Code::UNSUPPORTED,
                format!(
                    "the `.init_array` slot at {:#x} names no function of the image: dyld \
                     runs a Mach-O image's initializers from offsets into its `__TEXT`",
                    slot - start
                ),
            )),
        })
        .collect()
}

/// `LC_DYLD_INFO_ONLY` -- pointers into __LINKEDIT for dyld's rebase / bind
/// / weak-bind / lazy-bind / export streams.
#[allow(clippy::too_many_arguments)]
fn dyld_info_only(
    rebase_off: u32,
    rebase_size: u32,
    bind_off: u32,
    bind_size: u32,
    weak_bind_off: u32,
    weak_bind_size: u32,
    lazy_bind_off: u32,
    lazy_bind_size: u32,
    export_off: u32,
    export_size: u32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(DYLD_INFO_COMMAND_SIZE);
    write_struct(
        &mut out,
        &DyldInfoCommand {
            cmd: LC_DYLD_INFO_ONLY,
            cmdsize: DYLD_INFO_COMMAND_SIZE as u32,
            rebase_off,
            rebase_size,
            bind_off,
            bind_size,
            weak_bind_off,
            weak_bind_size,
            lazy_bind_off,
            lazy_bind_size,
            export_off,
            export_size,
        },
    );
    debug_assert_eq!(out.len(), DYLD_INFO_COMMAND_SIZE);
    out
}

/// `LC_SYMTAB` -- classic symbol table (nlist entries) + string table.
fn symtab_command(symoff: u32, nsyms: u32, stroff: u32, strsize: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(SYMTAB_COMMAND_SIZE);
    write_struct(
        &mut out,
        &SymtabCommand {
            cmd: LC_SYMTAB,
            cmdsize: SYMTAB_COMMAND_SIZE as u32,
            symoff,
            nsyms,
            stroff,
            strsize,
        },
    );
    debug_assert_eq!(out.len(), SYMTAB_COMMAND_SIZE);
    out
}

/// `LC_DYSYMTAB` -- partition the symbol table into local /
/// external-defined / undefined ranges and point at the indirect symbol
/// table.
fn dysymtab_command(nlocalsym: u32, nextdefsym: u32, nundefsym: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(DYSYMTAB_COMMAND_SIZE);
    write_struct(
        &mut out,
        &DysymtabCommand {
            cmd: LC_DYSYMTAB,
            cmdsize: DYSYMTAB_COMMAND_SIZE as u32,
            ilocalsym: 0,
            nlocalsym,
            iextdefsym: nlocalsym,
            nextdefsym,
            iundefsym: nlocalsym + nextdefsym,
            nundefsym,
            tocoff: 0,
            ntoc: 0,
            modtaboff: 0,
            nmodtab: 0,
            extrefsymoff: 0,
            nextrefsyms: 0,
            indirectsymoff: 0,
            nindirectsyms: 0,
            extreloff: 0,
            nextrel: 0,
            locreloff: 0,
            nlocrel: 0,
        },
    );
    debug_assert_eq!(out.len(), DYSYMTAB_COMMAND_SIZE);
    out
}

/// Patch each adrp/ldr pair the codegen left behind.
fn apply_got_fixups(
    out: &mut [u8],
    code_base_in_file: usize,
    code_vmaddr_base: u64,
    got_base_vmaddr: u64,
    fixups: &[super::GotFixup],
) -> Result<(), C5Error> {
    for fx in fixups {
        let slot_vmaddr = got_base_vmaddr + (fx.import_index as u64) * 8;
        super::aarch64::patch::patch_slot(
            out,
            code_base_in_file + fx.instr_offset,
            (code_vmaddr_base + fx.instr_offset as u64) as i64,
            slot_vmaddr as i64,
            super::aarch64::patch::SlotWidth::W64,
            fx.part,
        )
        .map_err(|e| C5Error::internal(e.describe("Mach-O: GOT")))?;
    }
    Ok(())
}

/// Patch the fields `part` names so the reference computes `target_vmaddr`.
fn patch_adrp_add(
    out: &mut [u8],
    code_base_in_file: usize,
    code_vmaddr_base: u64,
    instr_offset: usize,
    target_vmaddr: u64,
    part: AddrPart,
    label: &str,
) -> Result<(), C5Error> {
    super::aarch64::patch::patch_addr(
        out,
        code_base_in_file + instr_offset,
        (code_vmaddr_base + instr_offset as u64) as i64,
        target_vmaddr as i64,
        part,
    )
    .map_err(|e| C5Error::internal(e.describe(&format!("Mach-O: {label}"))))
}

/// Patch each `Inst::ImmData` lowering site.
fn apply_data_fixups(
    out: &mut [u8],
    code_base_in_file: usize,
    code_vmaddr_base: u64,
    data_off_to_vaddr: &dyn Fn(u64) -> u64,
    fixups: &[super::DataFixup],
) -> Result<(), C5Error> {
    for fx in fixups {
        let target = data_off_to_vaddr(fx.data_offset).wrapping_add_signed(fx.addend);
        patch_adrp_add(
            out,
            code_base_in_file,
            code_vmaddr_base,
            fx.instr_offset,
            target,
            fx.part,
            "data fixup",
        )?;
    }
    Ok(())
}

/// Patch each macOS arm64 TLV access site.
fn apply_macho_tlv_fixups(
    out: &mut [u8],
    code_base_in_file: usize,
    code_vmaddr_base: u64,
    thread_vars_vmaddr: u64,
    fixups: &[super::MachoTlvFixup],
) -> Result<(), C5Error> {
    for fx in fixups {
        let descriptor_vmaddr =
            thread_vars_vmaddr + (fx.descriptor_index as u64) * TLV_DESCRIPTOR_SIZE;
        patch_adrp_add(
            out,
            code_base_in_file,
            code_vmaddr_base,
            fx.offset,
            descriptor_vmaddr,
            fx.part,
            "TLV descriptor",
        )?;
    }
    Ok(())
}

/// Patch each function-pointer literal site.
fn apply_func_fixups(
    out: &mut [u8],
    code_base_in_file: usize,
    code_vmaddr_base: u64,
    fixups: &[super::FuncFixup],
) -> Result<(), C5Error> {
    for fx in fixups {
        let target =
            (code_vmaddr_base + fx.target_native_offset as u64).wrapping_add_signed(fx.addend);
        patch_adrp_add(
            out,
            code_base_in_file,
            code_vmaddr_base,
            fx.instr_offset,
            target,
            fx.part,
            "func fixup",
        )?;
    }
    Ok(())
}

/// Layout context for the TLV bind ops.
struct TlvBindContext {
    /// Byte offset of the start of `__thread_vars` within the `__DATA`
    /// segment.
    segment_offset: u64,
    /// Number of TLV descriptors that need binding.
    tlv_count: usize,
    /// 1-based LC_LOAD_DYLIB ordinal of libSystem, which defines
    /// `__tlv_bootstrap` (see [`tlv_bootstrap_ordinal`]).
    bootstrap_ordinal: u64,
}

/// 1-based LC_LOAD_DYLIB ordinal of libSystem, the dylib that defines
/// `__tlv_bootstrap`.
fn tlv_bootstrap_ordinal(dylibs: &[crate::badc_codegen::ResolvedDylib]) -> Result<u64, C5Error> {
    dylibs
        .iter()
        .position(|d| d.path.contains("libSystem"))
        .map(|i| (i + 1) as u64)
        .ok_or_else(|| {
            C5Error::internal(
                "Mach-O: `_Thread_local` requires libSystem for `__tlv_bootstrap`, \
                 but no linked dylib matches libSystem",
            )
        })
}

/// Bind opcode stream that resolves the program's imports plus, when TLV is
/// in use, every TLV descriptor's slot 0 (the thunk getter pointer, bound
/// to `__tlv_bootstrap`).
#[allow(clippy::too_many_arguments)]
fn build_rebase_opcodes(
    data_relocs: &[crate::badc_codegen::program::DataReloc],
    code_relocs: &[crate::badc_codegen::program::CodeReloc],
    label_relocs: &[crate::badc_codegen::LabelReloc],
    header_slots: &[crate::badc_codegen::ImageBaseSlot],
    data_slot: &dyn Fn(u64) -> (u8, u64),
    tls_segment: u8,
    tls_sites: &[(usize, u64)],
    thread_storage_offset_in_segment: u64,
) -> Vec<u8> {
    if data_relocs.is_empty()
        && code_relocs.is_empty()
        && label_relocs.is_empty()
        && header_slots.is_empty()
        && tls_sites.is_empty()
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    out.push(REBASE_OPCODE_SET_TYPE_IMM | REBASE_TYPE_POINTER);
    // Data-pointer, code-pointer and TLS-template slots all need the same
    // pointer-typed rebase opcode -- dyld just adds the slide. Sort the
    // merged list by segment offset so a future contiguous-burst pass can
    // walk it cleanly.
    let mut all: Vec<(u8, u64)> = Vec::with_capacity(
        data_relocs.len() + code_relocs.len() + label_relocs.len() + tls_sites.len(),
    );
    all.extend(data_relocs.iter().map(|r| data_slot(r.data_offset)));
    all.extend(code_relocs.iter().map(|r| data_slot(r.data_offset)));
    all.extend(label_relocs.iter().map(|r| data_slot(r.data_offset)));
    all.extend(header_slots.iter().map(|r| data_slot(r.data_offset)));
    all.extend(
        tls_sites
            .iter()
            .map(|&(off, _)| (tls_segment, thread_storage_offset_in_segment + off as u64)),
    );
    all.sort();
    for &(segment, seg_off) in &all {
        out.push(REBASE_OPCODE_SET_SEGMENT_AND_OFFSET_ULEB | (segment & 0x0F));
        put_uleb128(&mut out, seg_off);
        out.push(REBASE_OPCODE_DO_REBASE_IMM_TIMES | 1);
    }
    out.push(REBASE_OPCODE_DONE);
    pad_to(&mut out, 8);
    out
}

/// Source library a bind opcode selects: the flat-lookup pseudo-dylib, the
/// main executable a bundle loads into, or a 1-based LC_LOAD_DYLIB ordinal.
#[derive(PartialEq, Clone, Copy)]
enum BindSource {
    Flat,
    MainExecutable,
    Dylib(u64),
}

impl BindSource {
    /// Where `imp` binds. A bundle's loader is the last of `dylibs`, so
    /// every library's ordinal is its position.
    fn of(imp: &super::ResolvedImport, dylibs: &[crate::badc_codegen::ResolvedDylib]) -> Self {
        if imp.flat_lookup {
            BindSource::Flat
        } else if dylibs
            .get(imp.dylib_index)
            .is_some_and(|d| d.main_executable)
        {
            BindSource::MainExecutable
        } else {
            BindSource::Dylib((imp.dylib_index + 1) as u64)
        }
    }
}

/// Emit the dylib-selection opcode for `source`.
fn push_bind_source(out: &mut Vec<u8>, source: BindSource) {
    match source {
        BindSource::Flat => {
            out.push(BIND_OPCODE_SET_DYLIB_SPECIAL_IMM | BIND_SPECIAL_DYLIB_FLAT_LOOKUP_IMM);
        }
        BindSource::MainExecutable => {
            out.push(BIND_OPCODE_SET_DYLIB_SPECIAL_IMM | BIND_SPECIAL_DYLIB_MAIN_EXECUTABLE_IMM);
        }
        BindSource::Dylib(ord) if ord <= 0x0F => {
            out.push(BIND_OPCODE_SET_DYLIB_ORDINAL_IMM | (ord as u8));
        }
        BindSource::Dylib(ord) => {
            out.push(BIND_OPCODE_SET_DYLIB_ORDINAL_ULEB);
            put_uleb128(out, ord);
        }
    }
}

/// A data slot bound to `import + addend`, at `(segment, offset)`.
struct DataBind {
    import: usize,
    slot: (u8, u64),
    addend: i64,
}

/// The bind stream: each import's `__got` slot at the head of `segment` and
/// the data slots naming it, then the TLV descriptors' bootstrap slots. A
/// flat-namespace image names no library: every bind is a flat lookup.
fn build_bind_opcodes(
    imports: &super::ResolvedImports,
    segment: u8,
    data_binds: &[DataBind],
    tlv_ctx: Option<TlvBindContext>,
    flat_namespace: bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    out.push(BIND_OPCODE_SET_TYPE_IMM | BIND_TYPE_POINTER);
    let mut current_source: Option<BindSource> = None;
    for (i, imp) in imports.imports.iter().enumerate() {
        let source = match flat_namespace {
            true => BindSource::Flat,
            false => BindSource::of(imp, &imports.dylibs),
        };
        if current_source != Some(source) {
            push_bind_source(&mut out, source);
            current_source = Some(source);
        }
        // A weak import dyld binds to 0 when no image defines the symbol.
        let flags = if imp.weak {
            BIND_SYMBOL_FLAGS_WEAK_IMPORT
        } else {
            0
        };
        out.push(BIND_OPCODE_SET_SYMBOL_TRAILING_FLAGS_IMM | flags);
        out.extend_from_slice(imp.real_symbol.as_bytes());
        out.push(0); // NUL terminator
        let slots = (data_binds.iter())
            .filter(|b| b.import == i)
            .map(|b| (b.slot, b.addend));
        for ((seg, offset), addend) in core::iter::once(((segment, (i * 8) as u64), 0)).chain(slots)
        {
            out.push(BIND_OPCODE_SET_SEGMENT_AND_OFFSET_ULEB | (seg & 0x0F));
            put_uleb128(&mut out, offset);
            if addend != 0 {
                out.push(BIND_OPCODE_SET_ADDEND_SLEB);
                put_sleb128(&mut out, addend);
            }
            out.push(BIND_OPCODE_DO_BIND);
            if addend != 0 {
                out.push(BIND_OPCODE_SET_ADDEND_SLEB);
                put_sleb128(&mut out, 0);
            }
        }
    }
    if let Some(ctx) = tlv_ctx {
        let bootstrap_source = match flat_namespace {
            true => BindSource::Flat,
            false => BindSource::Dylib(ctx.bootstrap_ordinal),
        };
        if current_source != Some(bootstrap_source) {
            push_bind_source(&mut out, bootstrap_source);
        }
        out.push(BIND_OPCODE_SET_SYMBOL_TRAILING_FLAGS_IMM); // flags = 0
        out.extend_from_slice(TLV_BOOTSTRAP_SYMBOL.as_bytes());
        out.push(0);
        for i in 0..ctx.tlv_count {
            out.push(BIND_OPCODE_SET_SEGMENT_AND_OFFSET_ULEB | (segment & 0x0F));
            put_uleb128(
                &mut out,
                ctx.segment_offset + (i as u64) * TLV_DESCRIPTOR_SIZE,
            );
            out.push(BIND_OPCODE_DO_BIND);
        }
    }
    out.push(BIND_OPCODE_DONE);
    pad_to(&mut out, 8);
    out
}

/// The nlist library ordinal for an import, the bind stream's source, so
/// the symbol table and the bind opcodes agree on the symbol's provenance.
fn import_library_ordinal(
    imp: &super::ResolvedImport,
    dylibs: &[crate::badc_codegen::ResolvedDylib],
) -> u8 {
    match BindSource::of(imp, dylibs) {
        BindSource::Flat => DYNAMIC_LOOKUP_ORDINAL,
        BindSource::MainExecutable => EXECUTABLE_ORDINAL,
        BindSource::Dylib(ordinal) => ordinal as u8,
    }
}

/// One `nlist_64` for an undefined external symbol, `N_WEAK_REF` when
/// `weak`.
fn nlist_undef(n_strx: u32, ordinal: u8, weak: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(NLIST_64_SIZE);
    let weak_ref = if weak { N_WEAK_REF } else { 0 };
    write_struct(
        &mut out,
        &Nlist64 {
            n_strx,
            n_type: N_EXT | N_UNDF,
            n_sect: NO_SECT,
            // The library ordinal in the high 8 bits.
            n_desc: (ordinal as u16) << 8 | weak_ref,
            n_value: 0,
        },
    );
    debug_assert_eq!(out.len(), NLIST_64_SIZE);
    out
}

/// One `nlist_64` for a symbol defined in this image (an exported
/// function).
fn nlist_local(n_strx: u32, n_value: u64, n_sect: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(NLIST_64_SIZE);
    write_struct(
        &mut out,
        &Nlist64 {
            n_strx,
            n_type: N_SECT,
            n_sect,
            n_desc: 0,
            n_value,
        },
    );
    debug_assert_eq!(out.len(), NLIST_64_SIZE);
    out
}

fn nlist_defined(n_strx: u32, n_value: u64, n_sect: u8, weak: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(NLIST_64_SIZE);
    write_struct(
        &mut out,
        &Nlist64 {
            n_strx,
            n_type: N_EXT | N_SECT,
            n_sect,
            n_desc: if weak { N_WEAK_DEF } else { 0 },
            n_value,
        },
    );
    debug_assert_eq!(out.len(), NLIST_64_SIZE);
    out
}

/// Build the Mach-O string table (Mach-O strings are NUL-separated and
/// start with a single leading NUL so that `n_strx == 0` can mean "no
/// name").
fn build_strtab(symbols: &[&str]) -> (Vec<u8>, Vec<u32>) {
    let mut strtab = Vec::new();
    strtab.push(0); // leading NUL
    let mut indices = Vec::with_capacity(symbols.len());
    for s in symbols {
        indices.push(strtab.len() as u32);
        strtab.extend_from_slice(s.as_bytes());
        strtab.push(0);
    }
    pad_to(&mut strtab, 8);
    (strtab, indices)
}

const CODESIGN_LC_PAD: u64 = 64;
/// MAXPATHLEN: the longest path `-headerpad_max_install_names` makes room for.
const MAX_PATH_LEN: u64 = 1024;

/// Byte sizes of the load-command stream and the variable-length commands
/// that are built to be measured.
#[derive(Default)]
struct Commands {
    dylinker: Vec<u8>,
    dylib_lcs: Vec<Vec<u8>>,
    build_version: Vec<u8>,
    uuid: Vec<u8>,
    /// `LC_ID_DYLIB` for a shared library; an executable takes `LC_MAIN`
    /// instead.
    id_dylib: Option<Vec<u8>>,
    text_seg_size: u64,
    data_const_seg_size: u64,
    data_seg_size: u64,
    sizeofcmds: u64,
    /// Free space after the load commands.
    header_pad: u64,
}

/// Where the image's regions land in the file and in memory.
#[derive(Default)]
struct Layout {
    /// An executable's `__PAGEZERO`, which a library does without.
    pagezero: bool,
    ro_len: u64,
    relro_total: u64,
    relro_size: u64,
    data_const_present: bool,
    provenance: Vec<u8>,
    /// The read-only family head: `__TEXT,__const` covers
    /// `data[..ro_head]`, the named run `data[ro_head..ro_len]`.
    ro_head: u64,
    relro_head_len: u64,
    data_head_len: u64,
    bss_head_len: u64,
    const_marker_off: u64,
    jt_len: u64,
    jt_off: u64,
    const_size: u64,
    named_ro_align: u64,
    /// The `__TEXT` named run follows `__const`'s tail as one block,
    /// shifted by this from its data-stream offset.
    named_ro_shift: u64,
    named_ro_size: u64,
    const_region_size: u64,
    /// The unwind tables and initializer offsets past the read-only run; no table, no size.
    unwind_fileoff: u64,
    unwind_size: u64,
    eh_frame_fileoff: u64,
    eh_frame_size: u64,
    init_offsets_fileoff: u64,
    init_offsets_size: u64,
    counts: NamedCounts,
    has_bss_section: bool,
    header_plus_lcs: u64,
    text_align: u64,
    entry_file_offset: u64,
    lc_pad_bytes: usize,
    ro_align: u64,
    const_fileoff: u64,
    text_filesize: u64,
    data_const_fileoff: u64,
    data_const_size: u64,
    data_fileoff: u64,
    got_size: u64,
    data_align: u64,
    data_section_offset_in_segment: u64,
    program_data_size: u64,
    writable_data_size: u64,
    thread_vars_size: u64,
    thread_vars_offset_in_segment: u64,
    thread_storage_size: u64,
    thread_storage_offset_in_segment: u64,
    thread_storage_align: u64,
    /// The template's initialized bytes, `__thread_data`'s size.
    thread_storage_init: u64,
    data_filesize: u64,
    data_vmsize: u64,
    bss_base_vmaddr: u64,
    /// The text offset `__text` starts at, past the named code sections the
    /// link placed ahead of the other code.
    code_head: u64,
    /// Section indices: the named code sections are first, then `__text`
    /// and `__const`; the read-only named run follows `__const`, the relro
    /// one `__DATA_CONST,__const`, the data one `__data`, the bss one
    /// `__bss`.
    idx_text: u8,
    idx_const: u8,
    idx_named_const: u8,
    idx_data_const: u8,
    idx_named_data_const: u8,
    idx_got: u8,
    idx_data: u8,
    idx_named_data: u8,
    idx_bss: u8,
    idx_named_bss: u8,
}

impl Layout {
    /// `__TEXT`'s address: past `__PAGEZERO` in an executable, 0 in a library.
    fn text_base(&self) -> u64 {
        if self.pagezero { PAGEZERO_VMSIZE } else { 0 }
    }

    /// The segment indices of `__DATA_CONST` and of `__DATA`.
    fn data_segments(&self) -> (u8, u8) {
        let data_const = u8::from(self.pagezero) + 1;
        (data_const, data_const + u8::from(self.data_const_present))
    }

    fn const_vmaddr(&self) -> u64 {
        self.text_base() + self.const_fileoff
    }

    /// Trailing `__TEXT` metadata sections, shifting every subsequent section index.
    fn trailing_text_sections(&self) -> u8 {
        u8::from(self.unwind_size > 0)
            + u8::from(self.eh_frame_size > 0)
            + u8::from(self.init_offsets_size > 0)
    }

    fn data_const_vmaddr(&self) -> u64 {
        self.text_base() + self.text_filesize
    }

    fn data_vmaddr(&self) -> u64 {
        self.data_const_vmaddr() + self.data_const_size
    }

    fn code_vmaddr_base(&self) -> u64 {
        self.text_base() + self.entry_file_offset
    }

    fn data_section_vmaddr(&self) -> u64 {
        self.data_vmaddr() + self.data_section_offset_in_segment
    }

    fn data_section_fileoff(&self) -> u64 {
        self.data_fileoff + self.data_section_offset_in_segment
    }

    fn thread_vars_vmaddr(&self) -> u64 {
        self.data_vmaddr() + self.thread_vars_offset_in_segment
    }

    fn thread_vars_fileoff(&self) -> u64 {
        self.data_fileoff + self.thread_vars_offset_in_segment
    }

    fn thread_storage_vmaddr(&self) -> u64 {
        self.data_vmaddr() + self.thread_storage_offset_in_segment
    }

    fn thread_storage_fileoff(&self) -> u64 {
        self.data_fileoff + self.thread_storage_offset_in_segment
    }

    /// The data stream's regions at their runtime addresses: the read-only
    /// head, the read-only named run past the tables, the relro region,
    /// `__data`, `__bss`.
    fn data_regions(&self) -> [DataRegion; 5] {
        let open = |start, base| DataRegion {
            start,
            base,
            len: u64::MAX,
        };
        [
            open(0, self.const_vmaddr()),
            open(
                self.ro_head,
                self.const_vmaddr() + self.ro_head + self.named_ro_shift,
            ),
            open(self.ro_len, self.data_const_vmaddr()),
            open(self.relro_total, self.data_section_vmaddr()),
            open(self.program_data_size, self.bss_base_vmaddr),
        ]
    }

    fn data_off_to_vaddr(&self, off: u64) -> u64 {
        data_region_addr(&self.data_regions(), off)
    }
}

/// The `__LINKEDIT` contents, and the DWARF the image's dSYM carries.
#[derive(Default)]
struct LinkEdit {
    bind_ops: Vec<u8>,
    rebase_ops: Vec<u8>,
    symbol_count: usize,
    n_locals: usize,
    n_exports: usize,
    n_undef: usize,
    strtab: Vec<u8>,
    symtab: Vec<u8>,
    export_trie: Vec<u8>,
    dwarf: dwarf::DwarfSections,
    linkedit_fileoff: u64,
    rebase_off: u64,
    bind_off: u64,
    export_off: u64,
    symoff: u64,
    stroff: u64,
    linkedit_filesize: u64,
    linkedit_vmaddr: u64,
    linkedit_vmsize: u64,
    /// The ad-hoc code signature at the end of `__LINKEDIT`.
    signature_off: u64,
    signature_size: u64,
}

/// A function start's encoding, less the personality and LSDA bits the
/// table sets from the routine's slot and the LSDA's data offset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct UnwindFunction {
    encoding: u32,
    personality: Option<PointerSlot>,
    lsda: Option<u64>,
}

/// The image's unwind tables. `__eh_frame` holds the inputs' tables back to
/// back, each padded to 4 bytes inside its last record. `__unwind_info`
/// gives each function start an input's own entry, else the FDE an input
/// gives it, else the frame or frameless form of its lowered rules, the
/// stubs frameless, and 0 -- where an unwinder stops -- to the rest.
struct UnwindTables {
    functions: Vec<(u64, UnwindFunction)>,
    personalities: Vec<PointerSlot>,
    eh_frame: Vec<u8>,
    eh_frame_blocks: Vec<u32>,
    /// The FDEs of the unit's own functions whose frame no compact encoding
    /// states, after the inputs' blocks.
    own: Option<crate::badc_codegen::EhFrameBlock>,
}

impl UnwindTables {
    fn of(build: &Build) -> Result<Self, C5Error> {
        let frames = dwarf::lowered_frames(build, super::Target::MacOSAarch64);
        let own = Self::own_fdes(build, &frames)?;
        let mut eh_frame = Vec::new();
        let mut eh_frame_blocks = Vec::with_capacity(build.eh_frame.len() + 1);
        let mut fdes: BTreeMap<u64, u32> = BTreeMap::new();
        for block in build.eh_frame.iter().chain(&own) {
            let start = eh_frame.len();
            eh_frame_blocks.push(start as u32);
            for &(fde, text) in &block.fdes {
                fdes.entry(text).or_insert(start as u32 + fde);
            }
            eh_frame.extend_from_slice(&block.bytes);
            let end = eh_frame.len();
            let pad = end.next_multiple_of(4) - end;
            eh_frame.resize(end + pad, 0);
            super::eh_frame::absorb_padding(&mut eh_frame, start, end, pad);
        }
        let dwarf = |fde: u32| {
            if fde > UNWIND_ARM64_DWARF_SECTION_OFFSET {
                return Err(MachOWriter::internal(format!(
                    "Mach-O writer: an FDE at `__eh_frame` offset {fde:#x} is past the 24 bits \
                     a compact encoding holds"
                )));
            }
            Ok(UnwindFunction {
                encoding: UNWIND_ARM64_MODE_DWARF | fde,
                ..UnwindFunction::default()
            })
        };
        let mut at: BTreeMap<u64, UnwindFunction> = (build.func_ent_pcs.iter())
            .filter_map(|&pc| build.pc_to_native.get(pc).filter(|&&n| n != usize::MAX))
            .map(|&n| (n as u64, UnwindFunction::default()))
            .collect();
        for (offset, frame) in frames {
            let encoding = match frame {
                LoweredFrame::Record => UNWIND_ARM64_MODE_FRAME,
                LoweredFrame::Leaf => UNWIND_ARM64_MODE_FRAMELESS,
                // `own_fdes` describes it.
                LoweredFrame::Fde => continue,
            };
            at.insert(
                offset as u64,
                UnwindFunction {
                    encoding,
                    ..UnwindFunction::default()
                },
            );
        }
        for (&text, &fde) in &fdes {
            at.insert(text, dwarf(fde)?);
        }
        for e in &build.compact_unwind {
            let function = if e.encoding & UNWIND_ARM64_MODE_MASK == UNWIND_ARM64_MODE_DWARF {
                let fde = fdes.get(&e.text_offset).ok_or_else(|| {
                    MachOWriter::internal(format!(
                        "Mach-O writer: the compact unwind entry at text offset {:#x} defers \
                         to an FDE no input `__eh_frame` holds",
                        e.text_offset
                    ))
                })?;
                dwarf(*fde)?
            } else {
                UnwindFunction {
                    encoding: e.encoding & !(UNWIND_HAS_LSDA | UNWIND_PERSONALITY_MASK),
                    personality: e.personality,
                    lsda: e.lsda,
                }
            };
            at.insert(e.text_offset, function);
        }
        if let Some(&stubs) = build.plt_trampoline_offsets.iter().flatten().min() {
            at.insert(
                stubs as u64,
                UnwindFunction {
                    encoding: UNWIND_ARM64_MODE_FRAMELESS,
                    ..UnwindFunction::default()
                },
            );
        }
        let mut personalities: Vec<PointerSlot> = Vec::new();
        for slot in at.values().filter_map(|f| f.personality) {
            if !personalities.contains(&slot) {
                personalities.push(slot);
            }
        }
        if personalities.len() > unwind_info::MAX_PERSONALITIES {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                format!(
                    "the image's functions name {} personality routines; a compact unwind \
                     encoding indexes {}",
                    personalities.len(),
                    unwind_info::MAX_PERSONALITIES
                ),
            ));
        }
        Ok(UnwindTables {
            functions: at.into_iter().collect(),
            personalities,
            eh_frame,
            eh_frame_blocks,
            own,
        })
    }

    /// FDEs for the functions whose frame no compact encoding states, from
    /// the frame the emitter recorded; `None` when there are none.
    fn own_fdes(
        build: &Build,
        frames: &[(usize, LoweredFrame)],
    ) -> Result<Option<crate::badc_codegen::EhFrameBlock>, C5Error> {
        use crate::badc_codegen::ssa::cfi;
        let mut funcs = Vec::new();
        for &(offset, frame) in frames {
            if frame != LoweredFrame::Fde {
                continue;
            }
            let Some(u) = build.a64_unwind_at(offset) else {
                return Err(MachOWriter::internal(format!(
                    "Mach-O writer: the function at {offset:#x} recorded no frame"
                )));
            };
            funcs.push((u.begin, u.end, dwarf::a64_frame_ops(build, u)));
        }
        if funcs.is_empty() {
            return Ok(None);
        }
        let t = cfi::CfiTarget {
            arch: cfi::CfiArch::Aarch64,
            addr_bytes: 8,
        };
        cfi::eh_frame_block(&funcs, t)
            .map(Some)
            .map_err(|e| MachOWriter::internal(format!("Mach-O writer: {e}")))
    }

    /// `__unwind_info`'s size; 0 for an image with no function.
    fn unwind_info_size(&self) -> u64 {
        if self.functions.is_empty() {
            return 0;
        }
        let lsdas = self.functions.iter().filter(|f| f.1.lsda.is_some()).count();
        unwind_info::size(self.functions.len(), self.personalities.len(), lsdas) as u64
    }

    /// `__unwind_info`, its offsets from the Mach header at `__TEXT`'s start.
    fn unwind_info(&self, l: &Layout, text_len: u64) -> Vec<u8> {
        let image = |vmaddr: u64| (vmaddr - l.text_base()) as u32;
        let entries: Vec<UnwindEntry> = (self.functions.iter())
            .map(|&(text, f)| {
                let index = f.personality.and_then(|p| {
                    let i = self.personalities.iter().position(|&q| q == p)?;
                    Some(i as u32 + 1)
                });
                UnwindEntry {
                    offset: (l.entry_file_offset + text) as u32,
                    encoding: f.encoding
                        | index.map_or(0, |i| i << 28)
                        | f.lsda.map_or(0, |_| UNWIND_HAS_LSDA),
                    lsda: f.lsda.map(|d| image(l.data_off_to_vaddr(d))),
                }
            })
            .collect();
        let personalities: Vec<u32> = (self.personalities.iter())
            .map(|&p| image(slot_vmaddr(l, p)))
            .collect();
        unwind_info::build(
            &entries,
            &personalities,
            (l.entry_file_offset + text_len) as u32,
        )
    }

    /// `__eh_frame`, each field holding its distance to its target.
    fn eh_frame_at(&self, l: &Layout, build: &Build) -> Result<Vec<u8>, C5Error> {
        let mut bytes = self.eh_frame.clone();
        let section = l.text_base() + l.eh_frame_fileoff;
        for (block, &start) in build
            .eh_frame
            .iter()
            .chain(&self.own)
            .zip(&self.eh_frame_blocks)
        {
            for f in &block.fields {
                let at = start as usize + f.offset as usize;
                let target = match f.target {
                    EhFrameTarget::Text(t) => l.code_vmaddr_base() + t,
                    EhFrameTarget::Data { offset, anchor } => l
                        .data_off_to_vaddr(anchor)
                        .wrapping_add(offset.wrapping_sub(anchor)),
                    EhFrameTarget::Slot(s) => slot_vmaddr(l, s),
                };
                let value = target.wrapping_sub(section + at as u64) as i64;
                if f.width == 8 {
                    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
                    continue;
                }
                let value = i32::try_from(value).map_err(|_| {
                    MachOWriter::internal(format!(
                        "Mach-O writer: the `__eh_frame` field at {at:#x} is {value:#x} from its \
                         target, past 32 bits"
                    ))
                })?;
                bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        Ok(bytes)
    }
}

/// An import's slot in `__got`, which opens `__DATA`, or a data slot.
fn slot_vmaddr(l: &Layout, slot: PointerSlot) -> u64 {
    match slot {
        PointerSlot::Import(i) => l.data_vmaddr() + 8 * i as u64,
        PointerSlot::Data(off) => l.data_off_to_vaddr(off),
    }
}

/// One Mach-O image's writer. [`write`](fn@write) runs the phases in order: the
/// load-command sizes, the segment layout, the `__LINKEDIT` tables and
/// placement, the load commands, then the emission of each segment.
struct MachOWriter<'a> {
    program: &'a Program,
    build: &'a Build,
    is_dylib: bool,
    tls_present: bool,
    n_tlv: usize,
    emit_dwarf: bool,
    named: Vec<&'a crate::badc_codegen::NamedSection>,
    named_out: Vec<NamedOut<'a>>,
    unwind: UnwindTables,
    c5_entry: Option<u64>,
    init_func_offsets: Vec<u64>,
    commands: Commands,
    layout: Layout,
    linkedit: LinkEdit,
    lcs: Vec<Vec<u8>>,
    out: Vec<u8>,
}

pub(super) fn write(program: &Program, build: &Build) -> Result<super::NativeImage, C5Error> {
    let mut w = MachOWriter::new(program, build)?;
    w.size_load_commands();
    w.layout_segments()?;
    w.build_linkedit_streams()?;
    w.build_symbol_tables()?;
    w.layout_linkedit()?;
    w.build_load_commands()?;
    w.emit_header_and_commands();
    w.emit_text_segment()?;
    w.emit_data_segments()?;
    w.emit_linkedit();
    let l = &w.layout;
    let placement = super::StreamPlacement {
        format: "mach-o-arm64",
        text: l.code_vmaddr_base(),
        stub: None,
        data: l.data_regions().to_vec(),
        bss: Some(l.bss_base_vmaddr),
        tls: w.tls_present.then(|| l.thread_storage_vmaddr()),
    };
    let dwarf = core::mem::take(&mut w.linkedit.dwarf);
    let dsym = !dwarf.debug_info.is_empty();
    let image = w.finish()?;
    Ok(super::NativeImage {
        dsym: dsym.then(|| dsym::dsym(&image, &dwarf)).flatten(),
        image,
        pdb: None,
        placement,
    })
}

impl<'a> MachOWriter<'a> {
    fn new(program: &'a Program, build: &'a Build) -> Result<Self, C5Error> {
        let named = build.named_sections.len() + build.named_code_sections.len();
        if named > MAX_NAMED_SECTIONS {
            return Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "{named} named sections: a Mach-O image numbers at most {MAX_SECT} sections, \
                     {MAX_NAMED_SECTIONS} of them named"
                ),
            ));
        }
        // The synthesizer parks an absolute text field only for a format
        // that rebases an executable section, which a Mach-O image is not.
        if !build.text_abs_relocs.is_empty() {
            return Err(Self::internal(String::from(
                "Mach-O writer: an absolute text field reached an image build",
            )));
        }
        if !build.rodata.abs64.is_empty() {
            return Err(Self::internal(String::from(
                "Mach-O writer: absolute table slots reached an image build",
            )));
        }
        let is_dylib = build.output_kind == super::OutputKind::SharedLibrary;
        let c5_entry = (!is_dylib).then(|| c5_entry_native_offset(build)).flatten();
        let init_func_offsets = collect_init_offsets(build, c5_entry)?;
        if let Some(v) = build.mach_o.min_os.filter(|&v| v < MIN_MACOS_INIT_OFFSETS)
            && !init_func_offsets.is_empty()
        {
            return Err(C5Error::hard(
                Code::UNSUPPORTED,
                format!(
                    "the image's initializers run from `__init_offsets`, which dyld reads from \
                     macOS 12 on; the deployment target is macOS {}.{}",
                    v >> 16,
                    (v >> 8) & 0xFF
                ),
            ));
        }
        Ok(MachOWriter {
            program,
            build,
            is_dylib,
            tls_present: !build.macho_tlv_descriptors.is_empty(),
            n_tlv: build.macho_tlv_descriptors.len(),
            emit_dwarf: cfg!(feature = "debuginfo") && build.debug_info,
            named: build.named_sections.iter().collect(),
            named_out: Vec::new(),
            unwind: UnwindTables::of(build)?,
            c5_entry,
            init_func_offsets,
            commands: Commands::default(),
            layout: Layout::default(),
            linkedit: LinkEdit::default(),
            lcs: Vec::new(),
            out: Vec::new(),
        })
    }

    fn internal(msg: String) -> C5Error {
        C5Error::internal(&msg)
    }

    /// Whether the image lays out a thread-local template: a descriptor
    /// reads it and an initializer fills it. Without one, the template's
    /// relocations name no slot.
    fn thread_template_written(&self, l: &Layout) -> bool {
        self.tls_present && l.thread_storage_init > 0
    }

    /// Family whose region holds a named section's bytes.
    fn named_family(&self, n: &crate::badc_codegen::NamedSection) -> NamedFamily {
        if n.bss {
            NamedFamily::Bss
        } else if n.offset < self.layout.ro_len {
            NamedFamily::Const
        } else if n.offset < self.layout.relro_total {
            NamedFamily::DataConst
        } else {
            NamedFamily::Data
        }
    }

    /// The region a family's own section covers, stopping where its first
    /// named section begins.
    fn head_of(&self, f: NamedFamily, full: u64) -> u64 {
        self.named
            .iter()
            .filter(|n| self.named_family(n) == f)
            .map(|n| n.offset)
            .min()
            .unwrap_or(full)
    }

    fn named_count(&self, f: NamedFamily) -> usize {
        self.named
            .iter()
            .filter(|n| self.named_family(n) == f)
            .count()
    }

    /// Every load command's size, so the header and the code placement past
    /// the stream are known.
    fn size_load_commands(&mut self) {
        let build = self.build;
        let ro_len = build.data_ro_len.min(build.data.len()) as u64;
        let relro_total = build
            .data_relro_len
            .clamp(build.data_ro_len, build.data.len()) as u64;
        self.layout.ro_len = ro_len;
        self.layout.relro_total = relro_total;
        let ro_head = self.head_of(NamedFamily::Const, ro_len);
        let relro_head_len = self.head_of(NamedFamily::DataConst, relro_total) - ro_len;
        let data_head_len = self.head_of(NamedFamily::Data, build.data.len() as u64) - relro_total;
        let bss_head_len = self.head_of(NamedFamily::Bss, build.bss_size as u64);
        let named_ro_align = self
            .named
            .iter()
            .filter(|n| self.named_family(n) == NamedFamily::Const)
            .map(|n| n.align.max(1))
            .max()
            .unwrap_or(1);
        let counts = NamedCounts {
            code: build.named_code_sections.len() as u8,
            konst: self.named_count(NamedFamily::Const) as u8,
            data_const: self.named_count(NamedFamily::DataConst) as u8,
            data: self.named_count(NamedFamily::Data) as u8,
        };
        let named_bss_count = self.named_count(NamedFamily::Bss) as u64;
        let l = &mut self.layout;
        l.relro_size = relro_total - ro_len;
        l.data_const_present = l.relro_size > 0;
        l.provenance = super::provenance_comment();
        l.ro_head = ro_head;
        l.relro_head_len = relro_head_len;
        l.data_head_len = data_head_len;
        l.bss_head_len = bss_head_len;
        l.const_marker_off = round_up(l.ro_head, 8);
        l.jt_len = build.rodata.bytes.len() as u64;
        let const_tail = l.const_marker_off + l.provenance.len() as u64;
        l.jt_off = round_up(const_tail, 8);
        l.const_size = if l.jt_len > 0 {
            l.jt_off + l.jt_len
        } else {
            const_tail
        };
        l.named_ro_align = named_ro_align;
        l.named_ro_shift = round_up(l.const_size - l.ro_head, l.named_ro_align);
        l.named_ro_size = ro_len - l.ro_head;
        l.const_region_size = if l.named_ro_size > 0 {
            l.ro_head + l.named_ro_shift + l.named_ro_size
        } else {
            l.const_size
        };
        l.counts = counts;
        l.unwind_size = self.unwind.unwind_info_size();
        l.eh_frame_size = self.unwind.eh_frame.len() as u64;
        l.init_offsets_size = (self.init_func_offsets.len() * 4) as u64;
        l.code_head = (build.named_code_sections.iter())
            .map(|n| n.offset + n.size)
            .max()
            .unwrap_or(0);
        let text_sections = 2
            + l.counts.code as usize
            + l.counts.konst as usize
            + l.trailing_text_sections() as usize;
        let c = &mut self.commands;
        c.text_seg_size = (SEGMENT_COMMAND_64_SIZE + text_sections * SECTION_64_SIZE) as u64;
        c.data_const_seg_size = if l.data_const_present {
            (SEGMENT_COMMAND_64_SIZE + (1 + l.counts.data_const as usize) * SECTION_64_SIZE) as u64
        } else {
            0
        };
        l.has_bss_section = build.bss_size > 0;
        let (tdata, tbss) = tlv_storage_present(tlv_storage_sizes(build));
        let tlv_sections = 1 + u64::from(tdata) + u64::from(tbss);
        let data_seg_section_count: u64 = 2
            + if self.tls_present { tlv_sections } else { 0 }
            + if l.has_bss_section { 1 } else { 0 }
            + l.counts.data as u64
            + named_bss_count;
        c.data_seg_size =
            SEGMENT_COMMAND_64_SIZE as u64 + data_seg_section_count * SECTION_64_SIZE as u64;
        // ld64 gives only an executable `__PAGEZERO` and a dynamic linker.
        self.layout.pagezero = !self.is_dylib;
        if !self.is_dylib {
            c.dylinker = load_dylinker("/usr/lib/dyld");
        }
        c.dylib_lcs = build
            .imports
            .dylibs
            .iter()
            .filter(|d| !d.main_executable)
            .map(|d| load_dylib(&d.path))
            .collect();
        // dyld refuses an image built against SDK 15.4 or later that loads
        // no library; one that binds none loads libSystem.
        if c.dylib_lcs.is_empty() {
            let runtime = crate::badc_codegen::ResolvedDylib::runtime_default(
                crate::badc_codegen::Target::MacOSAarch64,
            );
            c.dylib_lcs.push(load_dylib(&runtime.path));
        }
        let default_minos = if self.init_func_offsets.is_empty() {
            MIN_MACOS
        } else {
            MIN_MACOS_INIT_OFFSETS
        };
        let minos = build
            .mach_o
            .min_os
            .map_or(default_minos, |v| v.max(MIN_MACOS));
        c.build_version = build_version(minos, build.mach_o.sdk.unwrap_or(SDK_MACOS));
        c.uuid = uuid_command(&build.text, &build.data, &build.rodata);
        // The install name is `@rpath/<name>`, so a consumer linking by
        // name resolves it through its rpath at runtime.
        c.id_dylib = (self.is_dylib && !build.mach_o.bundle).then(|| {
            let install_name = match build.shared_lib_name.as_deref() {
                Some(name) => alloc::format!("@rpath/{name}"),
                None => alloc::string::String::from("@rpath/c5-output.dylib"),
            };
            id_dylib(&install_name)
        });
        let dylibs_total: u64 = c.dylib_lcs.iter().map(|lc| lc.len() as u64).sum();
        let paths = c.dylib_lcs.len() as u64 + u64::from(c.id_dylib.is_some());
        c.header_pad = CODESIGN_LC_PAD.max(build.mach_o.header_pad).max(
            match build.mach_o.header_pad_max_install_names {
                true => paths * MAX_PATH_LEN,
                false => 0,
            },
        );
        let entry_lc_size = match &c.id_dylib {
            Some(lc) => lc.len() as u64,
            None if self.is_dylib => 0,
            None => ENTRY_POINT_COMMAND_SIZE as u64,
        };
        c.sizeofcmds = u64::from(self.layout.pagezero) * SEGMENT_COMMAND_64_SIZE as u64
            + c.text_seg_size
            + c.data_const_seg_size
            + c.data_seg_size
            + SEGMENT_COMMAND_64_SIZE as u64
            + DYLD_INFO_COMMAND_SIZE as u64
            + SYMTAB_COMMAND_SIZE as u64
            + DYSYMTAB_COMMAND_SIZE as u64
            + c.dylinker.len() as u64
            + dylibs_total
            + c.build_version.len() as u64
            + c.uuid.len() as u64
            + entry_lc_size
            + LINKEDIT_DATA_COMMAND_SIZE as u64;
    }

    /// The file and vmaddr layout; the kernel slides an image by whole pages.
    fn layout_segments(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &mut self.layout;
        l.header_plus_lcs = MACH_HEADER_64_SIZE as u64 + self.commands.sizeofcmds;
        l.text_align = build.text_align.max(16) as u64;
        l.entry_file_offset = round_up(l.header_plus_lcs + self.commands.header_pad, l.text_align);
        l.lc_pad_bytes = (l.entry_file_offset - l.header_plus_lcs) as usize;
        let code_size = build.text.len() as u64;
        l.ro_align = (crate::badc_codegen::layout::data_image_align(build.data_align) as u64)
            .max(l.named_ro_align);
        let widest = l.text_align.max(l.ro_align);
        if widest > PAGE_SIZE {
            return Err(C5Error::hard(
                Code::LIMIT,
                format!(
                    "Mach-O: section alignment {widest} exceeds the {PAGE_SIZE}-byte page the \
                     loader slides an image by"
                ),
            ));
        }
        l.const_fileoff = round_up(l.entry_file_offset + code_size, l.ro_align);
        l.unwind_fileoff = round_up(l.const_fileoff + l.const_region_size, 4);
        l.eh_frame_fileoff = round_up(l.unwind_fileoff + l.unwind_size, 8);
        l.init_offsets_fileoff = round_up(l.eh_frame_fileoff + l.eh_frame_size, 4);
        l.text_filesize = round_up(l.init_offsets_fileoff + l.init_offsets_size, PAGE_SIZE);
        l.data_const_fileoff = l.text_filesize;
        l.data_const_size = if l.data_const_present {
            round_up(l.relro_size, PAGE_SIZE)
        } else {
            0
        };
        l.data_fileoff = l.data_const_fileoff + l.data_const_size;
        l.got_size = (build.imports.imports.len() * 8) as u64;
        l.data_align = crate::badc_codegen::layout::data_image_align(build.data_align) as u64;
        l.data_section_offset_in_segment = round_up(l.got_size, l.data_align);
        l.program_data_size = build.data.len() as u64;
        l.writable_data_size = l.program_data_size - l.relro_total;
        let post_data_offset_in_segment: u64 =
            round_up(l.data_section_offset_in_segment + l.writable_data_size, 8);
        l.thread_vars_size = (self.n_tlv as u64) * TLV_DESCRIPTOR_SIZE;
        l.thread_vars_offset_in_segment = if self.tls_present {
            post_data_offset_in_segment
        } else {
            0
        };
        l.thread_storage_size = build.tls_len() as u64;
        // dyld copies the template into a per-thread `malloc` block, so
        // the objects' alignment holds up to 16 by the allocation; the
        // section is placed and marked at the image's alignment, as ld64
        // does.
        l.thread_storage_align =
            crate::badc_codegen::layout::tls_image_align(build.tls_align) as u64;
        l.thread_storage_offset_in_segment = if self.tls_present {
            round_up(
                l.thread_vars_offset_in_segment + l.thread_vars_size,
                l.thread_storage_align,
            )
        } else {
            0
        };
        l.thread_storage_init = tlv_storage_sizes(build).0;
        let data_segment_file_used: u64 = if self.tls_present {
            if l.thread_storage_init > 0 {
                l.thread_storage_offset_in_segment + l.thread_storage_init
            } else {
                l.thread_vars_offset_in_segment + l.thread_vars_size
            }
        } else {
            l.data_section_offset_in_segment + l.writable_data_size
        };
        let bss_offset_in_segment = if self.tls_present {
            l.thread_storage_offset_in_segment + l.thread_storage_size
        } else {
            l.data_section_offset_in_segment + l.writable_data_size
        };
        let bss_offset_in_segment = if build.bss_size > 0 {
            round_up(
                bss_offset_in_segment,
                crate::badc_codegen::layout::bss_image_align(build.data_align) as u64,
            )
        } else {
            bss_offset_in_segment
        };
        let data_segment_vm_used = bss_offset_in_segment + build.bss_size as u64;
        l.data_filesize = round_up(data_segment_file_used.max(PAGE_SIZE), PAGE_SIZE);
        l.data_vmsize = round_up(data_segment_vm_used.max(PAGE_SIZE), PAGE_SIZE);
        l.bss_base_vmaddr = l.data_vmaddr() + bss_offset_in_segment;
        let named_out: Vec<NamedOut> = self
            .named
            .iter()
            .map(|n| {
                let family = self.named_family(n);
                let (addr, fileoff) = match family {
                    NamedFamily::Bss => (self.layout.bss_base_vmaddr + n.offset, 0),
                    _ => {
                        let a = self.data_off_to_vaddr(n.offset);
                        let l = &self.layout;
                        let f = match family {
                            NamedFamily::Const => l.const_fileoff + (a - l.const_vmaddr()),
                            NamedFamily::DataConst => {
                                l.data_const_fileoff + (a - l.data_const_vmaddr())
                            }
                            _ => l.data_fileoff + (a - l.data_vmaddr()),
                        };
                        (a, f as u32)
                    }
                };
                NamedOut {
                    name: &n.name,
                    family,
                    literals: n.literals,
                    start: n.offset,
                    size: n.size,
                    addr,
                    fileoff,
                    align_log2: n.align.max(1).trailing_zeros(),
                }
            })
            .collect();
        let code = (build.named_code_sections.iter()).map(|n| NamedOut {
            name: &n.name,
            family: NamedFamily::Code,
            literals: None,
            start: n.offset,
            size: n.size,
            addr: self.layout.code_vmaddr_base() + n.offset,
            fileoff: (self.layout.entry_file_offset + n.offset) as u32,
            align_log2: n.align.max(1).trailing_zeros(),
        });
        self.named_out = code.chain(named_out).collect();
        let l = &mut self.layout;
        l.idx_text = 1 + l.counts.code;
        l.idx_const = l.idx_text + 1;
        l.idx_named_const = l.idx_const + 1;
        l.idx_data_const = l.idx_named_const + l.counts.konst + l.trailing_text_sections();
        l.idx_named_data_const = l.idx_data_const + 1;
        l.idx_got = if l.data_const_present {
            l.idx_named_data_const + l.counts.data_const
        } else {
            l.idx_data_const
        };
        l.idx_data = l.idx_got + 1;
        l.idx_named_data = l.idx_data + 1;
        l.idx_bss = l.idx_named_data + l.counts.data + if self.tls_present { 2 } else { 0 };
        l.idx_named_bss = l.idx_bss + u8::from(l.has_bss_section);
        Ok(())
    }

    fn data_off_to_vaddr(&self, off: u64) -> u64 {
        self.layout.data_off_to_vaddr(off)
    }

    /// The named sections of one family, in address order.
    fn named_in(&self, f: NamedFamily) -> Vec<&NamedOut<'a>> {
        let mut v: Vec<&NamedOut> = self.named_out.iter().filter(|n| n.family == f).collect();
        v.sort_by_key(|n| n.addr);
        v
    }

    /// Section holding a data-stream offset: the named section covering it,
    /// else its family's own.
    fn data_off_sect_index(&self, off: u64) -> u8 {
        let l = &self.layout;
        let runs: [(NamedFamily, u8, u64); 4] = [
            (NamedFamily::Const, l.idx_named_const, 0),
            (NamedFamily::DataConst, l.idx_named_data_const, 0),
            (NamedFamily::Data, l.idx_named_data, 0),
            (NamedFamily::Bss, l.idx_named_bss, l.program_data_size),
        ];
        for (family, base, origin) in runs {
            let rel = off.wrapping_sub(origin);
            if off >= origin
                && let Some(k) = self
                    .named_in(family)
                    .iter()
                    .position(|n| rel >= n.start && rel < n.start + n.size)
            {
                return base + k as u8;
            }
        }
        if off < l.ro_len {
            l.idx_const
        } else if off < l.relro_total {
            l.idx_data_const
        } else if off < l.program_data_size {
            l.idx_data
        } else if l.has_bss_section {
            l.idx_bss
        } else if l.program_data_size > 0 {
            // With no `__bss`, the end of the data stream bounds the section
            // that ends there, as an empty init / fini array does.
            self.data_off_sect_index(l.program_data_size - 1)
        } else {
            l.idx_const
        }
    }

    /// The bind stream (every imported symbol, plus each TLV descriptor's
    /// slot 0 bound to `__tlv_bootstrap`) and the rebase stream (every
    /// absolute pointer in static data and in the TLS template; the file
    /// holds the preferred address and dyld adds the slide).
    fn build_linkedit_streams(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let (seg_data_const, seg_data) = l.data_segments();
        let data_slot = |off: u64| -> (u8, u64) {
            if off < l.relro_total {
                (seg_data_const, off.saturating_sub(l.ro_len))
            } else {
                (
                    seg_data,
                    l.data_section_offset_in_segment + (off - l.relro_total),
                )
            }
        };
        let tls_slot = |off: u64| (seg_data, l.thread_storage_offset_in_segment + off);
        let tls_binds = match self.thread_template_written(l) {
            true => &build.tls_data_import_binds[..],
            false => &[],
        };
        let data_binds: Vec<DataBind> = (build.data_import_binds.iter())
            .map(|b| (b, data_slot(b.data_offset)))
            .chain(tls_binds.iter().map(|b| (b, tls_slot(b.data_offset))))
            .map(|(b, slot)| DataBind {
                import: b.import,
                slot,
                addend: b.addend,
            })
            .collect();
        self.linkedit.bind_ops = build_bind_opcodes(
            &build.imports,
            seg_data,
            &data_binds,
            if self.tls_present {
                Some(TlvBindContext {
                    segment_offset: l.thread_vars_offset_in_segment,
                    tlv_count: self.n_tlv,
                    bootstrap_ordinal: tlv_bootstrap_ordinal(&build.imports.dylibs)?,
                })
            } else {
                None
            },
            build.mach_o.flat_namespace,
        );
        let tls_sites = match self.thread_template_written(l) {
            true => self.tls_reloc_sites()?,
            false => Vec::new(),
        };
        self.linkedit.rebase_ops = build_rebase_opcodes(
            &build.data_relocs,
            &build.code_relocs,
            &build.label_relocs,
            &build.image_base_slots,
            &data_slot,
            seg_data,
            &tls_sites,
            l.thread_storage_offset_in_segment,
        );
        Ok(())
    }

    fn tls_reloc_sites(&self) -> Result<Vec<(usize, u64)>, C5Error> {
        image::tls_reloc_sites(
            "Mach-O",
            self.build,
            &|off| self.data_off_to_vaddr(off),
            self.layout.code_vmaddr_base(),
            Some(self.layout.text_base()),
        )
    }

    /// The symbol and string tables, laid out `[locals][exports]
    /// [imports][tlv-bootstrap?]` so the `LC_DYSYMTAB` ranges are
    /// contiguous.
    fn build_symbol_tables(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let code_vmaddr_base = self.layout.code_vmaddr_base();
        let export_disk_names: Vec<String> = build
            .exports
            .iter()
            .map(|e| crate::badc_codegen::mach_o_name::spelling(&e.name).into_owned())
            .collect();
        let plt_locals: Vec<(&str, usize)> = build
            .imports
            .imports
            .iter()
            .zip(build.plt_trampoline_offsets.iter())
            .filter_map(|(imp, off)| off.map(|o| (imp.local_name.as_str(), o)))
            .collect();
        let mut symbol_names: Vec<&str> = plt_locals.iter().map(|&(name, _)| name).collect();
        let pragma_export_names: alloc::collections::BTreeSet<&str> =
            build.exports.iter().map(|e| e.name.as_str()).collect();
        let dyn_exports_emit: Vec<&crate::badc_codegen::DynamicExport> = build
            .dynamic_exports
            .iter()
            .filter(|d| !pragma_export_names.contains(d.name.as_str()))
            .collect();
        // Every other function is a local, as ld64 keeps them: dladdr and
        // the profilers name code by the nearest symbol at or below it.
        let named: alloc::collections::BTreeSet<usize> = (build.exports.iter())
            .filter_map(|e| build.pc_to_native.get(e.ent_pc).copied())
            .chain(dyn_exports_emit.iter().filter_map(|d| match d.section {
                crate::badc_codegen::DynamicExportSection::Text => Some(d.offset as usize),
                _ => None,
            }))
            .collect();
        let fn_locals: Vec<(String, usize)> = (build.func_ent_pcs.iter().zip(&build.func_names))
            .filter(|(_, name)| !name.is_empty())
            .filter_map(|(&pc, name)| {
                let native = *build.pc_to_native.get(pc)?;
                (native != usize::MAX && !named.contains(&native)).then(|| {
                    (
                        crate::badc_codegen::mach_o_name::spelling(name).into_owned(),
                        native,
                    )
                })
            })
            .collect();
        symbol_names.extend(fn_locals.iter().map(|(name, _)| name.as_str()));
        let dyn_export_disk_names: Vec<String> = dyn_exports_emit
            .iter()
            .map(|d| crate::badc_codegen::mach_o_name::spelling(&d.name).into_owned())
            .collect();
        let n_locals = symbol_names.len();
        symbol_names.extend(export_disk_names.iter().map(|s| s.as_str()));
        symbol_names.extend(dyn_export_disk_names.iter().map(|s| s.as_str()));
        let n_exports = symbol_names.len() - n_locals;
        symbol_names.extend(build.imports.imports.iter().map(|i| i.real_symbol.as_str()));
        if self.tls_present {
            symbol_names.push(TLV_BOOTSTRAP_SYMBOL);
        }
        let (strtab, str_indices) = build_strtab(&symbol_names);
        let mut symtab = Vec::with_capacity(NLIST_64_SIZE * symbol_names.len());
        let code_sections = self.named_in(NamedFamily::Code);
        let idx_text = self.layout.idx_text;
        let text_sect = |off: u64| match (code_sections.iter()).position(|n| off < n.start + n.size)
        {
            Some(k) if off >= code_sections[k].start => k as u8 + 1,
            _ => idx_text,
        };
        let local_offsets =
            (plt_locals.iter().map(|&(_, off)| off)).chain(fn_locals.iter().map(|&(_, off)| off));
        for (i, offset) in local_offsets.enumerate() {
            let n_value = code_vmaddr_base + offset as u64;
            let n_sect = text_sect(offset as u64);
            symtab.extend_from_slice(&nlist_local(str_indices[i], n_value, n_sect));
        }
        let mut export_trie_entries: Vec<(String, u64, u64)> = Vec::new();
        for (i, exp) in build.exports.iter().enumerate() {
            let n_strx = str_indices[n_locals + i];
            let native_off = build
                .pc_to_native
                .get(exp.ent_pc)
                .copied()
                .unwrap_or(usize::MAX);
            if native_off == usize::MAX {
                return Err(Self::internal(format!(
                    "Mach-O: exported function `{}` (bc PC {}) doesn't \
                 align with any native instruction",
                    exp.name, exp.ent_pc
                )));
            }
            let n_value = code_vmaddr_base + native_off as u64;
            let n_sect = text_sect(native_off as u64);
            symtab.extend_from_slice(&nlist_defined(n_strx, n_value, n_sect, false));
            let image_off = n_value - self.layout.text_base();
            export_trie_entries.push((export_disk_names[i].clone(), image_off, 0));
        }
        let dyn_export_str_base = n_locals + export_disk_names.len();
        for (i, d) in dyn_exports_emit.iter().enumerate() {
            let n_strx = str_indices[dyn_export_str_base + i];
            let (n_value, n_sect) = match d.section {
                crate::badc_codegen::DynamicExportSection::Text => {
                    (code_vmaddr_base + d.offset, text_sect(d.offset))
                }
                crate::badc_codegen::DynamicExportSection::Data => (
                    self.data_off_to_vaddr(d.offset),
                    self.data_off_sect_index(d.offset),
                ),
                crate::badc_codegen::DynamicExportSection::Tls => {
                    return Err(Self::internal(format!(
                        "Mach-O: thread-local export `{}` has no symbol form",
                        d.name
                    )));
                }
            };
            symtab.extend_from_slice(&nlist_defined(n_strx, n_value, n_sect, d.weak));
            export_trie_entries.push((
                dyn_export_disk_names[i].clone(),
                n_value - self.layout.text_base(),
                if d.weak {
                    EXPORT_SYMBOL_FLAGS_WEAK_DEFINITION
                } else {
                    0
                },
            ));
        }
        for (j, imp) in build.imports.imports.iter().enumerate() {
            let n_strx = str_indices[n_locals + n_exports + j];
            let ordinal = match build.mach_o.flat_namespace {
                true => DYNAMIC_LOOKUP_ORDINAL,
                false => import_library_ordinal(imp, &build.imports.dylibs),
            };
            symtab.extend_from_slice(&nlist_undef(n_strx, ordinal, imp.weak));
        }
        if self.tls_present {
            let bootstrap_dylib_ordinal = match build.mach_o.flat_namespace {
                true => DYNAMIC_LOOKUP_ORDINAL,
                false => tlv_bootstrap_ordinal(&build.imports.dylibs)? as u8,
            };
            let bootstrap_strx = str_indices[symbol_names.len() - 1];
            symtab.extend_from_slice(&nlist_undef(bootstrap_strx, bootstrap_dylib_ordinal, false));
        }
        let le = &mut self.linkedit;
        le.symbol_count = symbol_names.len();
        le.n_locals = n_locals;
        le.n_exports = n_exports;
        le.n_undef = symbol_names.len() - n_locals - n_exports;
        le.strtab = strtab;
        le.symtab = symtab;
        le.export_trie = build_export_trie(&export_trie_entries);
        Ok(())
    }

    /// `__LINKEDIT` follows `__DATA` and stays the last segment, which
    /// `codesign` grows over the signature blob. The image's DWARF, at the
    /// image's addresses, is kept for its dSYM.
    fn layout_linkedit(&mut self) -> Result<(), C5Error> {
        let (program, build) = (self.program, self.build);
        let l = &self.layout;
        let le = &mut self.linkedit;
        if self.emit_dwarf {
            le.dwarf = image::image_dwarf(
                program,
                build,
                super::Target::MacOSAarch64,
                l.code_vmaddr_base(),
                None,
                Some(&|off| l.data_off_to_vaddr(off)),
            )?;
        }
        le.linkedit_fileoff = l.data_fileoff + l.data_filesize;
        le.rebase_off = le.linkedit_fileoff;
        le.bind_off = le.rebase_off + le.rebase_ops.len() as u64;
        le.export_off = le.bind_off + le.bind_ops.len() as u64;
        le.symoff = le.export_off + le.export_trie.len() as u64;
        le.stroff = le.symoff + le.symtab.len() as u64;
        le.linkedit_filesize = (le.rebase_ops.len()
            + le.bind_ops.len()
            + le.export_trie.len()
            + le.symtab.len()
            + le.strtab.len()) as u64;
        // The signature covers every byte ahead of it, at a 16-byte offset.
        le.signature_off = (le.linkedit_fileoff + le.linkedit_filesize).next_multiple_of(16);
        let ident = signature_ident(self.build, self.is_dylib);
        le.signature_size = code_signature::size(le.signature_off, ident);
        le.linkedit_filesize = le.signature_off + le.signature_size - le.linkedit_fileoff;
        le.linkedit_vmaddr = l.data_vmaddr() + l.data_vmsize;
        le.linkedit_vmsize = round_up(le.linkedit_filesize.max(PAGE_SIZE), PAGE_SIZE);
        Ok(())
    }

    /// The segment commands, in file order.
    fn segment_commands(&self) -> Vec<Vec<u8>> {
        let build = self.build;
        let l = &self.layout;
        let le = &self.linkedit;
        let c = &self.commands;
        let named_const_out = self.named_in(NamedFamily::Const);
        let named_data_const_out = self.named_in(NamedFamily::DataConst);
        let named_data_out = self.named_in(NamedFamily::Data);
        let named_bss_out = self.named_in(NamedFamily::Bss);
        let place = |vmaddr, vmsize, fileoff, filesize| SegmentPlacement {
            vmaddr,
            vmsize,
            fileoff,
            filesize,
        };
        let section = |addr, size, offset: u64| SectionPlacement {
            addr,
            size,
            offset: offset as u32,
        };
        let mut lcs: Vec<Vec<u8>> = Vec::new();
        if l.pagezero {
            lcs.push(segment_no_sections(
                "__PAGEZERO",
                place(0, PAGEZERO_VMSIZE, 0, 0),
                0,
            ));
        }
        let text_opt = |off, size| (size > 0).then(|| section(l.text_base() + off, size, off));
        let text_segment = segment_text(
            place(l.text_base(), l.text_filesize, 0, l.text_filesize),
            &self.named_in(NamedFamily::Code),
            section(
                l.code_vmaddr_base() + l.code_head,
                build.text.len() as u64 - l.code_head,
                l.entry_file_offset + l.code_head,
            ),
            section(l.const_vmaddr(), l.const_size, l.const_fileoff),
            l.ro_align.trailing_zeros(),
            &named_const_out,
            &[
                (
                    "__unwind_info",
                    text_opt(l.unwind_fileoff, l.unwind_size),
                    2,
                    0,
                ),
                (
                    "__eh_frame",
                    text_opt(l.eh_frame_fileoff, l.eh_frame_size),
                    3,
                    S_EH_FRAME_FLAGS,
                ),
                (
                    "__init_offsets",
                    text_opt(l.init_offsets_fileoff, l.init_offsets_size),
                    2,
                    S_INIT_FUNC_OFFSETS,
                ),
            ],
        );
        debug_assert_eq!(text_segment.len() as u64, c.text_seg_size);
        lcs.push(text_segment);
        if l.data_const_present {
            let s = segment_data_const(
                place(
                    l.data_const_vmaddr(),
                    l.data_const_size,
                    l.data_const_fileoff,
                    l.data_const_size,
                ),
                l.relro_head_len,
                l.data_align.trailing_zeros(),
                &named_data_const_out,
            );
            debug_assert_eq!(s.len() as u64, c.data_const_seg_size);
            lcs.push(s);
        }
        let tlv = self.tls_present.then(|| TlvSections {
            vars: section(
                l.thread_vars_vmaddr(),
                l.thread_vars_size,
                l.thread_vars_fileoff(),
            ),
            storage: section(
                l.thread_storage_vmaddr(),
                l.thread_storage_size,
                l.thread_storage_fileoff(),
            ),
            storage_align: l.thread_storage_align.trailing_zeros(),
            init_size: l.thread_storage_init,
        });
        let data_segment = segment_data(
            place(
                l.data_vmaddr(),
                l.data_vmsize,
                l.data_fileoff,
                l.data_filesize,
            ),
            section(l.data_vmaddr(), l.got_size, l.data_fileoff),
            section(
                l.data_section_vmaddr(),
                l.data_head_len,
                l.data_section_fileoff(),
            ),
            l.data_align.trailing_zeros(),
            tlv,
            l.has_bss_section
                .then_some((l.bss_base_vmaddr, l.bss_head_len)),
            &named_data_out,
            &named_bss_out,
        );
        debug_assert_eq!(data_segment.len() as u64, c.data_seg_size);
        lcs.push(data_segment);
        lcs.push(segment_no_sections(
            "__LINKEDIT",
            place(
                le.linkedit_vmaddr,
                le.linkedit_vmsize,
                le.linkedit_fileoff,
                le.linkedit_filesize,
            ),
            VM_PROT_READ,
        ));
        lcs
    }

    /// The load commands, in Apple's order: segments first, then the
    /// dyld_info family, the symbol tables, the dylinker, the dylibs, the
    /// build version, the UUID, and `LC_MAIN` (or `LC_ID_DYLIB` for a
    /// shared library).
    fn build_load_commands(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let le = &self.linkedit;
        let c = &self.commands;
        let mut lcs = self.segment_commands();
        lcs.push(dyld_info_only(
            le.rebase_off as u32,
            le.rebase_ops.len() as u32,
            le.bind_off as u32,
            le.bind_ops.len() as u32,
            0,
            0,
            0,
            0,
            le.export_off as u32,
            le.export_trie.len() as u32,
        ));
        lcs.push(symtab_command(
            le.symoff as u32,
            le.symbol_count as u32,
            le.stroff as u32,
            le.strtab.len() as u32,
        ));
        lcs.push(dysymtab_command(
            le.n_locals as u32,
            le.n_exports as u32,
            le.n_undef as u32,
        ));
        if !c.dylinker.is_empty() {
            lcs.push(c.dylinker.clone());
        }
        lcs.extend(c.dylib_lcs.iter().cloned());
        lcs.push(c.build_version.clone());
        lcs.push(c.uuid.clone());
        match &c.id_dylib {
            Some(lc) => lcs.push(lc.clone()),
            // A bundle names itself by its path and enters nowhere.
            None if self.is_dylib => {}
            None => {
                let entry_native = self.c5_entry.unwrap_or(build.entry_offset as u64);
                let entry = l.entry_file_offset + entry_native;
                lcs.push(main_command(entry, build.mach_o.stack_size));
            }
        }
        lcs.push(code_signature_command(le.signature_off, le.signature_size));
        self.lcs = lcs;
        Ok(())
    }

    /// `mach_header_64` and the load-command stream, padded out to the code
    /// so `codesign` can insert `LC_CODE_SIGNATURE` in place.
    fn emit_header_and_commands(&mut self) {
        let build = self.build;
        let l = &self.layout;
        let le = &self.linkedit;
        let total_filesize = le.linkedit_fileoff + le.linkedit_filesize;
        let mut out: Vec<u8> = Vec::with_capacity(total_filesize as usize);
        let ncmds: u32 = self.lcs.len() as u32;
        // ASLR applies to an executable; a library loads where dyld puts it.
        let mut header_flags = MH_DYLDLINK;
        if !self.is_dylib {
            header_flags |= MH_PIE;
        }
        if !build.mach_o.flat_namespace {
            header_flags |= MH_TWOLEVEL;
        }
        if self.tls_present {
            header_flags |= MH_HAS_TLV_DESCRIPTORS;
        }
        write_struct(
            &mut out,
            &MachHeader64 {
                magic: MH_MAGIC_64,
                cputype: CPU_TYPE_ARM64,
                cpusubtype: CPU_SUBTYPE_ARM64_ALL,
                filetype: match (self.is_dylib, build.mach_o.bundle) {
                    (false, _) => MH_EXECUTE,
                    (true, false) => MH_DYLIB,
                    (true, true) => MH_BUNDLE,
                },
                ncmds,
                sizeofcmds: self.commands.sizeofcmds as u32,
                flags: header_flags,
                reserved: 0,
            },
        );
        debug_assert_eq!(out.len(), MACH_HEADER_64_SIZE);
        for lc in &self.lcs {
            out.extend_from_slice(lc);
        }
        debug_assert_eq!(out.len() as u64, l.header_plus_lcs);
        out.resize(out.len() + l.lc_pad_bytes, 0);
        debug_assert_eq!(out.len() as u64, l.entry_file_offset);
        self.out = out;
    }

    /// `__TEXT`: the code with its GOT, data, function-pointer, table and
    /// TLV descriptor references patched against the settled addresses,
    /// then `__const` (the read-only prefix verbatim, the fingerprint, the
    /// switch-table blob with each entry as the `target - table_base`
    /// difference) and the read-only named run, page-padded.
    fn emit_text_segment(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let code_file_offset = self.out.len();
        let code_vmaddr_base = l.code_vmaddr_base();
        let const_vmaddr = l.const_vmaddr();
        let out = &mut self.out;
        out.extend_from_slice(&build.text);
        apply_got_fixups(
            out,
            code_file_offset,
            code_vmaddr_base,
            l.data_vmaddr(),
            &build.got_fixups,
        )?;
        let slot_base = |f: &crate::badc_codegen::BaseFixup| {
            matches!(f.base, crate::badc_codegen::ImageAddr::ImportSlot(_))
        };
        if build.base_fixups.iter().any(slot_base) {
            return Err(C5Error::hard(
                Code::OBJECT_FORMAT,
                "an `add` takes the address of an import's slot by its `__imp_` name, which \
                 a Mach-O image does not place where a reference can name it",
            ));
        }
        let got_base = |f: &crate::badc_codegen::BaseFixup| {
            !matches!(f.base, crate::badc_codegen::ImageAddr::ImageBase)
        };
        if build.base_fixups.iter().any(got_base) || !build.image_rel_fields.is_empty() {
            return Err(C5Error::hard(
                Code::OBJECT_FORMAT,
                "`_GLOBAL_OFFSET_TABLE_` names an ELF construct; a Mach-O image has none",
            ));
        }
        // The image base is the Mach-O header, at the start of `__TEXT`.
        for f in &build.base_fixups {
            let header = l.text_base().wrapping_add_signed(f.offset);
            let at = f.instr_offset;
            patch_adrp_add(
                out,
                code_file_offset,
                code_vmaddr_base,
                at,
                header,
                f.part,
                "header",
            )?;
        }
        if !build.got_pcrel_fixups.is_empty() {
            return Err(C5Error::internal(String::from(
                "Mach-O: an x86-64 GOT slot field reached the arm64 writer",
            )));
        }
        apply_data_fixups(
            out,
            code_file_offset,
            code_vmaddr_base,
            &|off| l.data_off_to_vaddr(off),
            &build.data_fixups,
        )?;
        apply_func_fixups(out, code_file_offset, code_vmaddr_base, &build.func_fixups)?;
        for fx in &build.rodata.addr_fixups {
            patch_adrp_add(
                out,
                code_file_offset,
                code_vmaddr_base,
                fx.code_offset,
                const_vmaddr + l.jt_off + fx.rodata_offset,
                fx.part,
                "table fixup",
            )?;
        }
        apply_macho_tlv_fixups(
            out,
            code_file_offset,
            code_vmaddr_base,
            l.thread_vars_vmaddr(),
            &build.macho_tlv_fixups,
        )?;
        // A pc-relative word in `__text` naming data holds the distance,
        // which a slide keeps.
        for r in &build.text_pcrel_relocs {
            let target = l
                .data_off_to_vaddr(r.target_anchor)
                .wrapping_add(r.target_data_offset.wrapping_sub(r.target_anchor));
            let value = target as i64 - (code_vmaddr_base + r.site_text_offset) as i64;
            let at = code_file_offset + r.site_text_offset as usize;
            let bytes = value.to_le_bytes();
            let width = r.width as usize;
            let fits = width == 8 || i32::try_from(value).is_ok();
            let Some(field) = out.get_mut(at..at + width).filter(|_| fits) else {
                return Err(Self::internal(format!(
                    "Mach-O: text pcrel field at __text+{:#x} cannot take {value:#x}",
                    r.site_text_offset
                )));
            };
            field.copy_from_slice(&bytes[..width]);
        }
        out.resize(l.const_fileoff as usize, 0);
        out.extend_from_slice(&build.data[..l.ro_head as usize]);
        out.resize((l.const_fileoff + l.const_marker_off) as usize, 0);
        out.extend_from_slice(&l.provenance);
        if l.jt_len > 0 {
            out.resize((l.const_fileoff + l.jt_off) as usize, 0);
            out.extend_from_slice(&build.rodata.bytes);
            let jt_start = (l.const_fileoff + l.jt_off) as usize;
            image::patch_jump_table(
                "Mach-O",
                "table",
                &mut out[jt_start..],
                code_vmaddr_base,
                const_vmaddr + l.jt_off,
                &build.rodata.rel32,
            )?;
        }
        if l.named_ro_size > 0 {
            out.resize((l.const_fileoff + l.ro_head + l.named_ro_shift) as usize, 0);
            out.extend_from_slice(&build.data[l.ro_head as usize..l.ro_len as usize]);
        }
        if l.unwind_size > 0 {
            out.resize(l.unwind_fileoff as usize, 0);
            out.extend_from_slice(&self.unwind.unwind_info(l, build.text.len() as u64));
        }
        if l.eh_frame_size > 0 {
            out.resize(l.eh_frame_fileoff as usize, 0);
            out.extend_from_slice(&self.unwind.eh_frame_at(l, build)?);
        }
        if l.init_offsets_size > 0 {
            out.resize(l.init_offsets_fileoff as usize, 0);
            for &func_off in &self.init_func_offsets {
                let rel = l
                    .entry_file_offset
                    .checked_add(func_off)
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| {
                        C5Error::hard(
                            Code::LIMIT,
                            format!(
                                "the initializer at {func_off:#x} lies past the 4 GiB an \
                                 `__init_offsets` entry reaches"
                            ),
                        )
                    })?;
                out.extend_from_slice(&rel.to_le_bytes());
            }
        }
        out.resize(l.text_filesize as usize, 0);
        Ok(())
    }

    /// The data image with every pointer initializer materialized as its
    /// preferred address (dyld adds the slide through the rebase stream),
    /// split at the relro boundary into `__DATA_CONST,__const` and
    /// `__DATA,__data`; the `__got` slots ahead of it stay zero for the
    /// bind stream.
    fn emit_data_segments(&mut self) -> Result<(), C5Error> {
        let build = self.build;
        let l = &self.layout;
        let code_vmaddr_base = l.code_vmaddr_base();
        let ro_len = l.ro_len;
        let data = image::bake_data_relocs(
            "Mach-O",
            "__data",
            build,
            ro_len,
            code_vmaddr_base,
            Some(l.text_base()),
            &|off| self.data_off_to_vaddr(off),
        )?;
        let tls_sites = match self.thread_template_written(l) {
            true => Some(self.tls_reloc_sites()?),
            false => None,
        };
        let out = &mut self.out;
        if l.data_const_present {
            out.resize(l.data_const_fileoff as usize, 0);
            out.extend_from_slice(&data[..l.relro_size as usize]);
        }
        out.resize(l.data_section_fileoff() as usize, 0);
        out.extend_from_slice(&data[l.relro_size as usize..]);
        if self.tls_present {
            out.resize(l.thread_vars_fileoff() as usize, 0);
            for desc in &build.macho_tlv_descriptors {
                out.extend_from_slice(&0u64.to_le_bytes());
                out.extend_from_slice(&0u64.to_le_bytes());
                out.extend_from_slice(&desc.offset_in_block.to_le_bytes());
            }
            if let Some(sites) = tls_sites {
                out.resize(l.thread_storage_fileoff() as usize, 0);
                let init = &build.tls_data[..l.thread_storage_init as usize];
                let tls = image::bake_tls_template("Mach-O", "__thread_data", init, &sites)?;
                out.extend_from_slice(&tls);
            }
        }
        out.resize((l.data_fileoff + l.data_filesize) as usize, 0);
        Ok(())
    }

    /// `__LINKEDIT` in the order `LC_DYLD_INFO_ONLY` names.
    fn emit_linkedit(&mut self) {
        let le = &self.linkedit;
        let out = &mut self.out;
        debug_assert_eq!(out.len() as u64, le.linkedit_fileoff);
        out.extend_from_slice(&le.rebase_ops);
        out.extend_from_slice(&le.bind_ops);
        out.extend_from_slice(&le.export_trie);
        out.extend_from_slice(&le.symtab);
        out.extend_from_slice(&le.strtab);
        out.resize(le.signature_off as usize, 0);
        let text = (0, self.layout.text_filesize);
        let ident = signature_ident(self.build, self.is_dylib);
        let signature = code_signature::write(out, ident, text, !self.is_dylib);
        out.extend_from_slice(&signature);
        debug_assert_eq!(out.len() as u64, le.linkedit_fileoff + le.linkedit_filesize);
    }

    fn finish(self) -> Result<Vec<u8>, C5Error> {
        if self.out.len() > u32::MAX as usize {
            return Err(Self::internal(format!(
                "Mach-O writer: image too large ({} bytes)",
                self.out.len()
            )));
        }
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    //! Verify the structural invariants of the emitted Mach-O.

    use super::*;

    fn tiny_program() -> Program {
        super::super::test_support::empty_program()
    }

    /// One imported function and one dylib, over a `movz x0, #42; ret`.
    fn tiny_build() -> Build {
        use super::super::{ResolvedImport, ResolvedImports};
        use crate::badc_codegen::ResolvedDylib;
        let mut build = super::super::test_support::empty_build();
        build.text = vec![0x40, 0x05, 0x80, 0xD2, 0xC0, 0x03, 0x5F, 0xD6];
        build.imports = ResolvedImports {
            data_bindings: Default::default(),
            import_versions: Default::default(),
            imports: vec![ResolvedImport {
                binding_idx: 0,
                local_name: "write".into(),
                real_symbol: "_write".into(),
                dylib_index: 0,
                flat_lookup: false,
                weak: false,
                ordinal: None,
                kind: crate::badc_codegen::ImportKind::Function,
                is_variadic: false,
                prototyped: false,
                fixed_args: 3,
                return_type_tag: None,
            }],
            dylibs: vec![ResolvedDylib {
                name: "libc".into(),
                path: "/usr/lib/libSystem.B.dylib".into(),
                main_executable: false,
            }],
        };
        build.abi = crate::badc_codegen::Target::MacOSAarch64.abi();
        build.output_kind = crate::badc_codegen::OutputKind::Executable;
        build.debug_info = true;
        build
    }

    fn read_u32(buf: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
    }

    /// Every function start takes an encoding: the frame form for a lowered
    /// frame record, an input's own entry, 0 where nothing describes the
    /// function, an FDE where it saves x19 and x20, frameless for the stubs.
    #[test]
    fn the_unwind_table_covers_every_function() {
        let mut b = tiny_build();
        b.text = insns(&[0xa9bf_7bfd, 0x9100_03fd, 0xd65f_03c0, 0xd503_201f]);
        b.text.extend(insns(&[0xd65f_03c0; 8]));
        b.text
            .extend(insns(&[0xa9be_53f3, 0xa901_7bfd, 0x9100_43fd, 0xd65f_03c0]));
        b.text.extend(insns(&[0xd65f_03c0; 4]));
        b.func_ent_pcs = alloc::vec![0, 0x10, 0x20, 0x30];
        b.func_names = ["a", "b", "c", "d"].map(String::from).to_vec();
        b.pc_to_native = (0..=0x40).collect();
        b.func_prologue_native.insert(0, 8);
        b.func_prologue_native.insert(0x30, 0x3c);
        b.compact_unwind = alloc::vec![crate::badc_codegen::CompactUnwind {
            text_offset: 0x10,
            encoding: UNWIND_ARM64_MODE_FRAME | 0x10,
            personality: None,
            lsda: None,
        }];
        b.plt_trampoline_offsets = alloc::vec![Some(0x40)];
        use crate::badc_codegen::{A64Step as S, A64Unwind};
        let frame = |begin: u32, steps: Vec<S>| A64Unwind {
            begin,
            end: begin + 0x10,
            steps,
            exits: Vec::new(),
            saves: Vec::new(),
        };
        let pair = S::SaveReg {
            fp: false,
            reg: 19,
            reg2: Some(20),
            pre: true,
            bytes: 32,
        };
        b.a64_unwind = alloc::vec![
            frame(0, alloc::vec![S::SaveFpLrX(16), S::SetFp]),
            frame(0x30, alloc::vec![pair, S::SaveFpLr(16), S::AddFp(16)]),
        ];
        let bytes = write(&tiny_program(), &b).unwrap().image;
        let (_, sect_off, _) = section_header(&bytes, "__TEXT", "__unwind_info");
        let (_, code_off, _) = section_header(&bytes, "__TEXT", "__text");
        let section = &bytes[sect_off..];
        let encoding =
            |text: u32| unwind_info::lookup(section, code_off as u32 + text).map(|e| e.encoding);
        assert_eq!(encoding(0x4), Some(UNWIND_ARM64_MODE_FRAME));
        assert_eq!(encoding(0x14), Some(UNWIND_ARM64_MODE_FRAME | 0x10));
        assert_eq!(encoding(0x24), Some(0));
        let fde = encoding(0x34).expect("x19 and x20 are saved");
        assert_eq!(fde & UNWIND_ARM64_MODE_MASK, UNWIND_ARM64_MODE_DWARF);
        let (eh_addr, eh_off, _) = section_header(&bytes, "__TEXT", "__eh_frame");
        let (text_addr, ..) = section_header(&bytes, "__TEXT", "__text");
        // The FDE's PC-relative `pc_begin` follows its length and CIE pointer.
        let at = (fde & UNWIND_ARM64_DWARF_SECTION_OFFSET) as usize + 8;
        let pc_begin = read_u32(&bytes, eh_off + at) as i32;
        assert_eq!(
            (eh_addr as i64 + at as i64 + i64::from(pc_begin)) as u64,
            text_addr + 0x30
        );
        assert_eq!(encoding(0x44), Some(UNWIND_ARM64_MODE_FRAMELESS));
        assert_eq!(encoding(0x50), None, "the table ends with the text");
    }

    /// An entry's encoding indexes its personality routine's slot, in
    /// `__got` or the data, and the LSDA index names its LSDA.
    #[test]
    fn an_input_entry_names_its_personality_and_lsda() {
        use crate::badc_codegen::CompactUnwind;
        let mut b = tiny_build();
        b.text = insns(&[0xd65f_03c0; 8]);
        b.data = alloc::vec![0; 64];
        b.compact_unwind = alloc::vec![
            CompactUnwind {
                text_offset: 0,
                encoding: UNWIND_ARM64_MODE_FRAME | UNWIND_HAS_LSDA,
                personality: Some(PointerSlot::Import(0)),
                lsda: Some(16),
            },
            CompactUnwind {
                text_offset: 0x10,
                encoding: UNWIND_ARM64_MODE_FRAME,
                personality: Some(PointerSlot::Data(32)),
                lsda: None,
            },
        ];
        let bytes = write(&tiny_program(), &b).unwrap().image;
        let (_, sect_off, _) = section_header(&bytes, "__TEXT", "__unwind_info");
        let (_, code_off, _) = section_header(&bytes, "__TEXT", "__text");
        let (got, _, _) = section_header(&bytes, "__DATA", "__got");
        let (data, _, _) = section_header(&bytes, "__DATA", "__data");
        let image = |vmaddr: u64| (vmaddr - PAGEZERO_VMSIZE) as u32;
        let section = &bytes[sect_off..];
        let f = unwind_info::lookup(section, code_off as u32 + 4).unwrap();
        assert_eq!(f.encoding & UNWIND_ARM64_MODE_MASK, UNWIND_ARM64_MODE_FRAME);
        assert_eq!(f.lsda, Some(image(data + 16)));
        assert_eq!(
            unwind_info::personality(section, f.encoding),
            Some(image(got))
        );
        let g = unwind_info::lookup(section, code_off as u32 + 0x14).unwrap();
        assert_eq!(g.lsda, None);
        assert_eq!(g.encoding & UNWIND_HAS_LSDA, 0);
        assert_eq!(
            unwind_info::personality(section, g.encoding),
            Some(image(data + 32))
        );
    }

    /// An input's FDEs reach `__TEXT,__eh_frame` pointing at their
    /// functions, which take the DWARF mode naming them.
    #[test]
    fn an_input_eh_frame_describes_its_functions() {
        use crate::badc_codegen::{CompactUnwind, EhFrameBlock, EhFrameField};
        let mut b = tiny_build();
        b.text = insns(&[0xd65f_03c0; 12]);
        b.func_ent_pcs = alloc::vec![0];
        b.func_names = alloc::vec!["a".into()];
        b.pc_to_native = (0..=0x30).collect();
        let cie: [u8; 20] = [
            0x10, 0, 0, 0, 0, 0, 0, 0, 1, b'z', b'R', 0, 1, 0x78, 30, 1, 0x10, 0x0c, 31, 0,
        ];
        let fde = |cie_distance: u8| {
            let mut fde = alloc::vec![0x18, 0, 0, 0, cie_distance, 0, 0, 0];
            fde.extend([0; 8]);
            fde.extend(0x10u64.to_le_bytes());
            fde.extend([0, 0, 0, 0]);
            fde
        };
        let mut bytes = cie.to_vec();
        bytes.extend(fde(24));
        bytes.extend(fde(52));
        let field = |offset, text| EhFrameField {
            offset,
            width: 8,
            target: EhFrameTarget::Text(text),
        };
        b.eh_frame = alloc::vec![EhFrameBlock {
            bytes,
            fields: alloc::vec![field(28, 0x10), field(56, 0x20)],
            fdes: alloc::vec![(20, 0x10), (48, 0x20)],
        }];
        b.compact_unwind = alloc::vec![CompactUnwind {
            text_offset: 0x20,
            encoding: UNWIND_ARM64_MODE_DWARF,
            personality: None,
            lsda: None,
        }];
        let image = write(&tiny_program(), &b).unwrap().image;
        let (eh_addr, eh_off, eh_size) = section_header(&image, "__TEXT", "__eh_frame");
        let (code_addr, code_off, _) = section_header(&image, "__TEXT", "__text");
        let (_, sect_off, _) = section_header(&image, "__TEXT", "__unwind_info");
        let table = &image[eh_off..eh_off + eh_size as usize];
        let fdes = super::super::eh_frame::scan(table, eh_addr).unwrap();
        assert_eq!(
            fdes.iter().map(|e| (e.pc, e.fde)).collect::<Vec<_>>(),
            [
                (code_addr + 0x10, eh_addr + 20),
                (code_addr + 0x20, eh_addr + 48)
            ]
        );
        let encoding = |text: u32| {
            unwind_info::lookup(&image[sect_off..], code_off as u32 + text).map(|e| e.encoding)
        };
        assert_eq!(encoding(0x4), Some(0));
        assert_eq!(encoding(0x14), Some(UNWIND_ARM64_MODE_DWARF | 20));
        assert_eq!(encoding(0x24), Some(UNWIND_ARM64_MODE_DWARF | 48));
    }

    fn insns(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// `(address, file offset, size)` of section `seg,name`.
    fn section_header(bytes: &[u8], seg: &str, name: &str) -> (u64, usize, u64) {
        let field = |at: usize| {
            let end = bytes[at..at + 16]
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(16);
            &bytes[at..at + end]
        };
        let u64_at = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
        let mut lc = 32usize;
        for _ in 0..read_u32(bytes, 16) {
            if read_u32(bytes, lc) == LC_SEGMENT_64 && field(lc + 8) == seg.as_bytes() {
                for s in 0..read_u32(bytes, lc + 64) as usize {
                    let sh = lc + 72 + s * 80;
                    if field(sh) == name.as_bytes() {
                        let offset = read_u32(bytes, sh + 48) as usize;
                        return (u64_at(sh + 32), offset, u64_at(sh + 40));
                    }
                }
            }
            lc += read_u32(bytes, lc + 4) as usize;
        }
        panic!("no {seg},{name}");
    }

    /// A data slot naming an import binds to the symbol plus its addend
    /// beside the import's `__got` slot, and takes no rebase.
    #[test]
    fn a_data_slot_naming_an_import_binds_to_its_symbol() {
        use crate::badc_codegen::DataImportBind;
        let mut b = tiny_build();
        b.data = alloc::vec![0; 32];
        b.data_import_binds = [(16, 0), (24, -40)]
            .map(|(data_offset, addend)| DataImportBind {
                data_offset,
                import: 0,
                addend,
            })
            .to_vec();
        let bytes = write(&tiny_program(), &b).unwrap().image;
        let (got, _, _) = section_header(&bytes, "__DATA", "__got");
        let (data, _, _) = section_header(&bytes, "__DATA", "__data");
        let (binds, rebases) = dyld_info(&bytes);
        let write = |offset, addend| (String::from("_write"), offset, addend);
        assert_eq!(
            binds,
            [
                write(0, 0),
                write(data + 16 - got, 0),
                write(data + 24 - got, -40)
            ]
        );
        assert!(rebases.is_empty(), "{rebases:?}");
    }

    /// The `(symbol, segment offset, addend)` of each bind, all in one
    /// segment, and the rebase opcode bytes, from `LC_DYLD_INFO_ONLY`.
    fn dyld_info(bytes: &[u8]) -> (Vec<(String, u64, i64)>, Vec<u8>) {
        let mut lc = 32usize;
        for _ in 0..read_u32(bytes, 16) {
            if read_u32(bytes, lc) == LC_DYLD_INFO_ONLY {
                let at = |o: usize| read_u32(bytes, lc + o) as usize;
                let rebase = bytes[at(8)..at(8) + at(12)].to_vec();
                let stream = &bytes[at(16)..at(16) + at(20)];
                let leb = |i: &mut usize, signed: bool| {
                    let (mut v, mut shift) = (0i64, 0);
                    loop {
                        let byte = stream[*i];
                        *i += 1;
                        v |= i64::from(byte & 0x7f) << shift;
                        shift += 7;
                        if byte & 0x80 == 0 {
                            if signed && byte & 0x40 != 0 {
                                v |= -1 << shift;
                            }
                            return v;
                        }
                    }
                };
                let mut binds = Vec::new();
                let (mut symbol, mut offset, mut addend, mut i) = (String::new(), 0, 0, 0);
                while i < stream.len() && stream[i] != BIND_OPCODE_DONE {
                    let op = stream[i] & 0xF0;
                    i += 1;
                    match op {
                        BIND_OPCODE_SET_SYMBOL_TRAILING_FLAGS_IMM => {
                            let end = i + stream[i..].iter().position(|&c| c == 0).unwrap();
                            symbol = String::from_utf8_lossy(&stream[i..end]).into_owned();
                            i = end + 1;
                        }
                        BIND_OPCODE_SET_SEGMENT_AND_OFFSET_ULEB => {
                            offset = leb(&mut i, false) as u64;
                        }
                        BIND_OPCODE_SET_ADDEND_SLEB => addend = leb(&mut i, true),
                        BIND_OPCODE_SET_DYLIB_ORDINAL_ULEB => {
                            leb(&mut i, false);
                        }
                        BIND_OPCODE_DO_BIND => binds.push((symbol.clone(), offset, addend)),
                        _ => {}
                    }
                }
                return (binds, rebase.into_iter().filter(|&op| op != 0).collect());
            }
            lc += read_u32(bytes, lc + 4) as usize;
        }
        panic!("no LC_DYLD_INFO_ONLY");
    }

    #[test]
    fn writes_mh_magic_64() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        assert_eq!(read_u32(&bytes, 0), MH_MAGIC_64);
    }

    /// `__bss` past the thread storage starts on the data's alignment, and
    /// an alignment past the page the image slides by is refused.
    #[test]
    fn data_alignment_is_kept_or_diagnosed() {
        let mut build = tiny_build();
        build.data = vec![1; 0x4000];
        build.data_align = 0x4000;
        build.bss_size = 16;
        build.tls_data = vec![7; 12];
        build.tls_init_size = 12;
        let program = tiny_program();
        let mut w = MachOWriter::new(&program, &build).expect("writer");
        w.size_load_commands();
        w.layout_segments().expect("a page-aligned image");
        assert_eq!(w.layout.bss_base_vmaddr % 0x4000, 0);
        build.data_align = 0x8000;
        let err = write(&tiny_program(), &build).expect_err("past a page");
        assert!(
            err.to_string().contains("exceeds the 16384-byte page"),
            "{err}"
        );
    }

    #[test]
    fn cpu_type_is_arm64() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        assert_eq!(read_u32(&bytes, 4), CPU_TYPE_ARM64);
    }

    #[test]
    fn filetype_is_mh_execute() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        assert_eq!(read_u32(&bytes, 12), MH_EXECUTE);
    }

    #[test]
    fn flags_include_pie_and_dyldlink() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let flags = read_u32(&bytes, 24);
        assert_ne!(flags & MH_PIE, 0, "MH_PIE not set");
        assert_ne!(flags & MH_DYLDLINK, 0, "MH_DYLDLINK not set");
    }

    #[test]
    fn ncmds_baseline_is_twelve_plus_dylibs() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        assert_eq!(read_u32(&bytes, 16), 13);
    }

    /// The last load command is `LC_CODE_SIGNATURE`, naming the end of the
    /// file, and its CodeDirectory hashes every page ahead of it.
    #[test]
    fn an_image_ends_in_an_ad_hoc_signature_over_its_bytes() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let (ncmds, mut at) = (read_u32(&bytes, 16), 32usize);
        for _ in 1..ncmds {
            at += read_u32(&bytes, at + 4) as usize;
        }
        assert_eq!(read_u32(&bytes, at), LC_CODE_SIGNATURE);
        let (off, size) = (read_u32(&bytes, at + 8) as usize, read_u32(&bytes, at + 12));
        assert_eq!(off + size as usize, bytes.len());
        assert_eq!(off % 16, 0);
        let expected = code_signature::write(&bytes[..off], "a.out", (0, 0), true);
        let be = |b: &[u8], o: usize| u32::from_be_bytes(b[o..o + 4].try_into().unwrap());
        let cd = be(&expected, 16) as usize;
        let hashes = cd + be(&expected, cd + 16) as usize;
        assert_eq!(&bytes[off + hashes..], &expected[hashes..]);
    }

    /// `-headerpad` and `-headerpad_max_install_names` leave their space
    /// free between the load commands and the code: MAXPATHLEN for each
    /// dylib path, here libSystem's.
    #[test]
    fn header_pad_options_leave_room_after_the_load_commands() {
        let free = |build: &Build| {
            let bytes = write(&tiny_program(), build).unwrap().image;
            let (mut p, lc_end) = (32usize, 32 + read_u32(&bytes, 20) as usize);
            while read_u32(&bytes, p) != LC_MAIN {
                p += read_u32(&bytes, p + 4) as usize;
            }
            u64::from_le_bytes(bytes[p + 8..p + 16].try_into().unwrap()) - lc_end as u64
        };
        let mut build = tiny_build();
        assert!(free(&build) < MAX_PATH_LEN);
        build.mach_o.header_pad_max_install_names = true;
        assert!(free(&build) >= MAX_PATH_LEN);
        build.mach_o.header_pad = 0x3000;
        assert!(free(&build) >= 0x3000);
    }

    /// `-stack_size` is the stack size `LC_MAIN` records.
    #[test]
    fn lc_main_records_the_stack_size() {
        let stacksize = |build: &Build| {
            let bytes = write(&tiny_program(), build).unwrap().image;
            let mut p = 32usize;
            while read_u32(&bytes, p) != LC_MAIN {
                p += read_u32(&bytes, p + 4) as usize;
            }
            u64::from_le_bytes(bytes[p + 16..p + 24].try_into().unwrap())
        };
        let mut build = tiny_build();
        assert_eq!(stacksize(&build), 0);
        build.mach_o.stack_size = 0x1000_0000;
        assert_eq!(stacksize(&build), 0x1000_0000);
    }

    #[test]
    fn lc_main_entry_lands_on_first_instruction_byte() {
        // Find LC_MAIN, read entryoff, check the byte at that offset is the
        // first instruction byte we passed in (the `movz x0, #42` from
        // tiny_build() starts with 0x40 in little-endian). We have to look
        // up entryoff rather than computing it as (32 + sizeofcmds),
        // because we leave padding between the LC stream and the code so
        // codesign can grow the LCs in place without overwriting the entry
        // point.
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let sizeofcmds = read_u32(&bytes, 20) as usize;
        let mut p = 32usize;
        let lc_end = 32 + sizeofcmds;
        while p < lc_end {
            let cmd = read_u32(&bytes, p);
            let cmdsize = read_u32(&bytes, p + 4) as usize;
            if cmd == LC_MAIN {
                let entryoff =
                    u64::from_le_bytes(bytes[p + 8..p + 16].try_into().unwrap()) as usize;
                assert_eq!(
                    bytes[entryoff], 0x40,
                    "first byte at entry offset {entryoff:#x} != 0x40"
                );
                assert!(
                    entryoff > lc_end,
                    "entry offset {entryoff:#x} should sit past LC stream end {lc_end:#x}"
                );
                return;
            }
            p += cmdsize;
        }
        panic!("LC_MAIN not found");
    }

    #[test]
    fn output_alignment_invariants() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        // strtab is padded to 8 bytes, so the whole image is too.
        assert_eq!(bytes.len() % 8, 0);
        assert!(
            bytes.len() as u64 > 2 * PAGE_SIZE,
            "image too small: {} bytes",
            bytes.len()
        );
    }

    /// `__tlv_bootstrap` binds against libSystem's real ordinal; an image
    /// whose dylib list lacks libSystem cannot bind the TLV descriptors and
    /// must fail rather than guess ordinal 1.
    #[test]
    fn tlv_bootstrap_ordinal_requires_libsystem() {
        use crate::badc_codegen::ResolvedDylib;
        let dylibs = vec![
            ResolvedDylib {
                name: "libfoo".into(),
                path: "/usr/lib/libfoo.dylib".into(),
                main_executable: false,
            },
            ResolvedDylib {
                name: "libSystem".into(),
                path: "/usr/lib/libSystem.B.dylib".into(),
                main_executable: false,
            },
        ];
        assert_eq!(tlv_bootstrap_ordinal(&dylibs).unwrap(), 2);
        assert!(tlv_bootstrap_ordinal(&dylibs[..1]).is_err());
    }

    #[test]
    fn uleb128_round_trips() {
        let cases: &[(u64, &[u8])] = &[
            (0, &[0x00]),
            (1, &[0x01]),
            (0x7F, &[0x7F]),
            (0x80, &[0x80, 0x01]),
            (0x4000, &[0x80, 0x80, 0x01]),
        ];
        for (value, expected) in cases {
            let mut out = Vec::new();
            put_uleb128(&mut out, *value);
            assert_eq!(&out[..], *expected, "uleb128({value})");
        }
    }

    fn sample_import(dylib_index: usize, flat_lookup: bool) -> super::super::ResolvedImport {
        use super::super::ResolvedImport;
        ResolvedImport {
            binding_idx: dylib_index as i64,
            local_name: format!("s{dylib_index}"),
            real_symbol: format!("_s{dylib_index}"),
            dylib_index,
            flat_lookup,
            weak: false,
            ordinal: None,
            kind: crate::badc_codegen::ImportKind::Function,
            is_variadic: false,
            prototyped: false,
            fixed_args: 0,
            return_type_tag: None,
        }
    }

    #[test]
    fn bind_dylib_ordinal_past_15_uses_uleb() {
        use super::super::ResolvedImports;
        use crate::badc_codegen::ResolvedDylib;
        // 20 distinct dylibs: ordinals 16 and 17 (dylib_index 15 / 16)
        // exceed the IMM opcode's 4-bit operand and must switch to the ULEB
        // form instead of wrapping to a wrong library.
        let dylibs: Vec<ResolvedDylib> = (0..20)
            .map(|i| ResolvedDylib {
                name: format!("lib{i}"),
                path: format!("/lib{i}.dylib"),
                main_executable: false,
            })
            .collect();
        let imports = ResolvedImports {
            data_bindings: Default::default(),
            import_versions: Default::default(),
            imports: (0..20).map(|i| sample_import(i, false)).collect(),
            dylibs,
        };
        let out = build_bind_opcodes(&imports, 1, &[], None, false);
        assert!(
            out.windows(2)
                .any(|w| w == [BIND_OPCODE_SET_DYLIB_ORDINAL_ULEB, 0x10]),
            "ordinal 16 must use the ULEB selector"
        );
        assert!(
            out.windows(2)
                .any(|w| w == [BIND_OPCODE_SET_DYLIB_ORDINAL_ULEB, 0x11]),
            "ordinal 17 must use the ULEB selector"
        );
    }

    #[test]
    fn flat_lookup_nlist_carries_dynamic_lookup_ordinal() {
        // A flat-lookup import's nlist library ordinal must match the bind
        // stream's flat-lookup provenance (DYNAMIC_LOOKUP_ORDINAL), not a
        // two-level ordinal pointing at the first dylib.
        let flat = sample_import(0, true);
        assert_eq!(import_library_ordinal(&flat, &[]), DYNAMIC_LOOKUP_ORDINAL);
        let bytes = nlist_undef(0, import_library_ordinal(&flat, &[]), false);
        let n_desc = u16::from_le_bytes([bytes[6], bytes[7]]);
        assert_eq!((n_desc >> 8) as u8, DYNAMIC_LOOKUP_ORDINAL);
        let two_level = sample_import(0, false);
        assert_eq!(import_library_ordinal(&two_level, &[]), 1);
    }

    /// An import a bundle's loader supplies binds to the main executable:
    /// `EXECUTABLE_ORDINAL` in the nlist, the special -1 in the bind stream.
    #[test]
    fn a_loader_import_binds_to_the_main_executable() {
        use crate::badc_codegen::ResolvedDylib;
        let dylibs = [
            ResolvedDylib {
                name: "libSystem".into(),
                path: "/usr/lib/libSystem.B.dylib".into(),
                main_executable: false,
            },
            ResolvedDylib {
                name: "host".into(),
                path: "host".into(),
                main_executable: true,
            },
        ];
        assert_eq!(import_library_ordinal(&sample_import(0, false), &dylibs), 1);
        let from_host = sample_import(1, false);
        assert_eq!(
            import_library_ordinal(&from_host, &dylibs),
            EXECUTABLE_ORDINAL
        );
        let mut out = Vec::new();
        push_bind_source(&mut out, BindSource::of(&from_host, &dylibs));
        assert_eq!(out, [0x3F]);
    }

    #[test]
    fn export_trie_round_trips() {
        let entries = [
            ("_InitWindow".to_string(), 0x1234u64, 0u64),
            ("_InitAudioDevice".to_string(), 0x5678u64, 0u64),
            ("_DrawRectangle".to_string(), 0x9abcu64, 0u64),
        ];
        let trie = build_export_trie(&entries);
        assert!(!trie.is_empty(), "non-empty input must produce a trie");

        fn uleb(buf: &[u8], p: &mut usize) -> u64 {
            let (mut v, mut shift) = (0u64, 0);
            loop {
                let b = buf[*p];
                *p += 1;
                v |= ((b & 0x7F) as u64) << shift;
                if b & 0x80 == 0 {
                    return v;
                }
                shift += 7;
            }
        }
        let lookup = |trie: &[u8], name: &str| -> Option<u64> {
            let bytes = name.as_bytes();
            let (mut node, mut pos) = (0usize, 0usize);
            loop {
                let mut p = node;
                let term_size = uleb(trie, &mut p) as usize;
                if pos == bytes.len() {
                    if term_size == 0 {
                        return None;
                    }
                    let _flags = uleb(trie, &mut p);
                    return Some(uleb(trie, &mut p));
                }
                p += term_size;
                let child_count = trie[p];
                p += 1;
                let mut next = None;
                for _ in 0..child_count {
                    let start = p;
                    while trie[p] != 0 {
                        p += 1;
                    }
                    let label = &trie[start..p];
                    p += 1;
                    let child = uleb(trie, &mut p) as usize;
                    if bytes[pos..].starts_with(label) {
                        next = Some((label.len(), child));
                        break;
                    }
                }
                match next {
                    Some((len, child)) => {
                        pos += len;
                        node = child;
                    }
                    None => return None,
                }
            }
        };
        for (name, addr, _) in &entries {
            assert_eq!(lookup(&trie, name), Some(*addr), "trie lookup {name}");
        }
        assert_eq!(lookup(&trie, "_Nonexistent"), None);
        assert!(
            build_export_trie(&[]).is_empty(),
            "empty input -> empty trie"
        );
    }

    #[test]
    fn bind_stream_contains_symbol_name() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let sizeofcmds = read_u32(&bytes, 20) as usize;
        let mut p = 32usize;
        let lc_end = 32 + sizeofcmds;
        while p < lc_end {
            let cmd = read_u32(&bytes, p);
            let cmdsize = read_u32(&bytes, p + 4) as usize;
            if cmd == LC_DYLD_INFO_ONLY {
                let bind_off = read_u32(&bytes, p + 16) as usize;
                let bind_size = read_u32(&bytes, p + 20) as usize;
                let stream = &bytes[bind_off..bind_off + bind_size];
                assert!(
                    stream.windows(7).any(|w| w == b"_write\0"),
                    "bind stream did not contain `_write\\0`: {stream:?}"
                );
                return;
            }
            p += cmdsize;
        }
        panic!("LC_DYLD_INFO_ONLY not found in load commands");
    }

    /// A name the 16-byte field cannot hold whole is cut at a character
    /// boundary; a specifier's section name is taken as it is.
    #[test]
    fn a_section_name_is_cut_at_a_character_boundary() {
        let named = |name| NamedOut {
            name,
            family: NamedFamily::Data,
            literals: None,
            start: 0,
            size: 4,
            addr: 0,
            fileoff: 0,
            align_log2: 2,
        };
        let cut = named_section64(&named("ab$aaaaaaaaaaaa\u{e9}"), "__DATA", false);
        assert_eq!(&cut.sectname, b"ab$aaaaaaaaaaaa\0");
        let pair = named_section64(&named("__DATA,__abcdef\u{e9}"), "__DATA", false);
        assert_eq!(&pair.sectname[..11], "__abcdef\u{e9}\0".as_bytes());
    }

    /// The symbols of every section are found by index, so an address at
    /// the end of the data stream, with no `__bss` after it, names the
    /// section that ends there rather than the missing `__bss`.
    #[test]
    fn a_symbol_at_the_end_of_data_names_an_existing_section() {
        let mut build = tiny_build();
        build.data = alloc::vec![0u8; 16];
        build.bss_size = 0;
        build.dynamic_exports = vec![crate::badc_codegen::DynamicExport {
            name: "data_end".into(),
            section: super::super::DynamicExportSection::Data,
            offset: 16,
            size: 0,
            is_object: false,
            weak: false,
        }];
        let bytes = write(&tiny_program(), &build).unwrap().image;
        let sizeofcmds = read_u32(&bytes, 20) as usize;
        let (mut p, mut nsects, mut sect) = (32usize, 0u32, None);
        while p < 32 + sizeofcmds {
            let cmd = read_u32(&bytes, p);
            if cmd == LC_SEGMENT_64 {
                nsects += read_u32(&bytes, p + 64);
            } else if cmd == LC_SYMTAB {
                let (symoff, nsyms) = (read_u32(&bytes, p + 8) as usize, read_u32(&bytes, p + 12));
                let stroff = read_u32(&bytes, p + 16) as usize;
                for k in 0..nsyms as usize {
                    let e = symoff + k * NLIST_64_SIZE;
                    let start = stroff + read_u32(&bytes, e) as usize;
                    if bytes[start..].starts_with(b"_data_end\0") {
                        sect = Some(bytes[e + 5]);
                    }
                }
            }
            p += read_u32(&bytes, p + 4) as usize;
        }
        let sect = sect.expect("_data_end in the symbol table");
        assert!(
            sect >= 1 && u32::from(sect) <= nsects,
            "n_sect {sect} of {nsects}"
        );
        assert_eq!(sect, 4, "the __data section it ends");
    }

    /// A named code section is a `__TEXT` section of its own ahead of
    /// `__text`, flagged as holding instructions, and a function in it takes
    /// its section index.
    #[test]
    fn a_named_code_section_is_a_section_ahead_of_text() {
        let mut build = tiny_build();
        build.text = [&build.text[..], &build.text[..]].concat();
        build.named_code_sections = vec![crate::badc_codegen::NamedSection {
            name: "__TEXT,__mytext".into(),
            offset: 0,
            size: 8,
            align: 4,
            bss: false,
            write: false,
            literals: None,
        }];
        let export = |name: &str, offset| crate::badc_codegen::DynamicExport {
            name: name.into(),
            section: super::super::DynamicExportSection::Text,
            offset,
            size: 0,
            is_object: false,
            weak: false,
        };
        build.dynamic_exports = vec![export("in_named", 0), export("in_text", 8)];
        let bytes = write(&tiny_program(), &build).unwrap().image;
        let (mut p, mut sects, mut syms) = (32usize, Vec::new(), Vec::new());
        while p < 32 + read_u32(&bytes, 20) as usize {
            let cmd = read_u32(&bytes, p);
            if cmd == LC_SEGMENT_64 {
                for k in 0..read_u32(&bytes, p + 64) as usize {
                    let h = &bytes[p + SEGMENT_COMMAND_64_SIZE + k * SECTION_64_SIZE..];
                    let name =
                        |at: usize| String::from_utf8_lossy(&h[at..at + 16]).replace('\0', "");
                    let addr = u64::from_le_bytes(h[32..40].try_into().unwrap());
                    let size = u64::from_le_bytes(h[40..48].try_into().unwrap());
                    sects.push((name(16), name(0), addr, size, read_u32(h, 64)));
                }
            } else if cmd == LC_SYMTAB {
                let (symoff, nsyms) = (read_u32(&bytes, p + 8) as usize, read_u32(&bytes, p + 12));
                let stroff = read_u32(&bytes, p + 16) as usize;
                for k in 0..nsyms as usize {
                    let e = symoff + k * NLIST_64_SIZE;
                    let at = &bytes[stroff + read_u32(&bytes, e) as usize..];
                    let name = &at[..at.iter().position(|&b| b == 0).unwrap()];
                    syms.push((String::from_utf8_lossy(name).into_owned(), bytes[e + 5]));
                }
            }
            p += read_u32(&bytes, p + 4) as usize;
        }
        let text: Vec<_> = sects.iter().filter(|s| s.0 == "__TEXT").collect();
        let (named, code) = (text[0], text[1]);
        assert_eq!(
            (&named.1[..], &code.1[..]),
            ("__mytext", "__text"),
            "{text:?}"
        );
        assert_eq!((named.3, named.4), (8, 0x400), "__mytext's size and flags");
        assert_eq!((named.2 + 8, code.3), (code.2, 8), "__text follows it");
        assert_eq!(text[2].1, "__const");
        let sect = |name: &str| syms.iter().find(|s| s.0 == name).map(|s| s.1);
        assert_eq!(sect("_in_named"), Some(1), "{syms:?}");
        assert_eq!(sect("_in_text"), Some(2), "{syms:?}");
    }

    #[test]
    fn dynamic_exports_emitted_as_external_defined() {
        // A text, a data and a zero-init global carried as dynamic exports
        // must appear in the symbol table as N_EXT | N_SECT entries with
        // the right section index, so a dlopen'd module can bind them.
        let mut build = tiny_build();
        build.data = alloc::vec![0u8; 16];
        build.bss_size = 8;
        build.dynamic_exports = vec![
            crate::badc_codegen::DynamicExport {
                name: "myfunc".into(),
                section: super::super::DynamicExportSection::Text,
                offset: 0,
                size: 0,
                is_object: false,
                weak: false,
            },
            crate::badc_codegen::DynamicExport {
                name: "myglobal".into(),
                section: super::super::DynamicExportSection::Data,
                offset: 8,
                size: 4,
                is_object: true,
                weak: false,
            },
            crate::badc_codegen::DynamicExport {
                name: "myzero".into(),
                section: super::super::DynamicExportSection::Data,
                offset: 16,
                size: 8,
                is_object: true,
                weak: false,
            },
        ];
        let bytes = write(&tiny_program(), &build).unwrap().image;

        let sizeofcmds = read_u32(&bytes, 20) as usize;
        let mut p = 32usize;
        let lc_end = 32 + sizeofcmds;
        let mut found: Vec<(String, u8, u8)> = Vec::new();
        while p < lc_end {
            let cmd = read_u32(&bytes, p);
            let cmdsize = read_u32(&bytes, p + 4) as usize;
            if cmd == LC_SYMTAB {
                let symoff = read_u32(&bytes, p + 8) as usize;
                let nsyms = read_u32(&bytes, p + 12) as usize;
                let stroff = read_u32(&bytes, p + 16) as usize;
                for k in 0..nsyms {
                    let e = symoff + k * NLIST_64_SIZE;
                    let n_strx = read_u32(&bytes, e) as usize;
                    let n_type = bytes[e + 4];
                    let n_sect = bytes[e + 5];
                    let start = stroff + n_strx;
                    let len = bytes[start..].iter().position(|&b| b == 0).unwrap();
                    let name = String::from_utf8_lossy(&bytes[start..start + len]).into_owned();
                    if matches!(name.as_str(), "_myfunc" | "_myglobal" | "_myzero") {
                        found.push((name, n_type, n_sect));
                    }
                }
                break;
            }
            p += cmdsize;
        }

        let func = found
            .iter()
            .find(|(n, _, _)| n == "_myfunc")
            .expect("_myfunc export");
        assert_eq!(func.1 & N_EXT, N_EXT, "text export must be external");
        assert_eq!(func.1 & N_SECT, N_SECT, "text export must be N_SECT");
        assert_eq!(func.2, 1, "text export n_sect");

        let data = found
            .iter()
            .find(|(n, _, _)| n == "_myglobal")
            .expect("_myglobal export");
        assert_eq!(data.1 & N_EXT, N_EXT, "data export must be external");
        assert_eq!(data.1 & N_SECT, N_SECT, "data export must be N_SECT");
        assert_eq!(data.2, 4, "data export n_sect");

        let zero = found
            .iter()
            .find(|(n, _, _)| n == "_myzero")
            .expect("_myzero export");
        assert_eq!(zero.1 & N_EXT, N_EXT, "bss export must be external");
        assert_eq!(
            zero.2, 5,
            "a data offset past build.data must resolve to __DATA,__bss"
        );
    }

    #[test]
    fn strtab_starts_with_leading_nul() {
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let sizeofcmds = read_u32(&bytes, 20) as usize;
        let mut p = 32usize;
        let lc_end = 32 + sizeofcmds;
        while p < lc_end {
            let cmd = read_u32(&bytes, p);
            let cmdsize = read_u32(&bytes, p + 4) as usize;
            if cmd == LC_SYMTAB {
                let stroff = read_u32(&bytes, p + 16) as usize;
                assert_eq!(bytes[stroff], 0, "string table must start with NUL");
                assert_eq!(
                    &bytes[stroff + 1..stroff + 7],
                    b"_write",
                    "expected first import name immediately after leading NUL"
                );
                return;
            }
            p += cmdsize;
        }
        panic!("LC_SYMTAB not found");
    }

    /// Round-trip through `otool -h` on the host to confirm Apple's own
    /// parser is happy with the header.
    #[cfg(target_os = "macos")]
    #[test]
    fn otool_h_parses_the_image() {
        use std::io::Write;
        use std::process::Command;
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let path = crate::c5::tests::unique_temp_path("badc-m1-3", "h", ".bin");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&bytes).unwrap();
        drop(f);
        let output = Command::new("/usr/bin/otool")
            .args(["-h", "-v"])
            .arg(&path)
            .output()
            .expect("otool not available");
        let _ = std::fs::remove_file(&path);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "otool failed: {stdout}");
        for needle in ["MH_MAGIC_64", "ARM64", "EXECUTE", "DYLDLINK", "PIE"] {
            assert!(
                stdout.contains(needle),
                "otool output missing {needle:?}; got:\n{stdout}"
            );
        }
    }

    /// Confirm `dyld_info -imports` sees `_write` bound against libSystem.
    /// dyld_info is Apple's modern Mach-O introspection tool and the
    /// closest analogue to "what dyld would see at load time".
    #[cfg(target_os = "macos")]
    #[test]
    fn dyld_info_imports_lists_write() {
        use std::io::Write;
        use std::process::Command;
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let path = crate::c5::tests::unique_temp_path("badc-m1-3", "bind", ".bin");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&bytes).unwrap();
        drop(f);
        let output = Command::new("/usr/bin/dyld_info")
            .arg("-imports")
            .arg(&path)
            .output()
            .expect("dyld_info not available");
        let _ = std::fs::remove_file(&path);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "dyld_info exited {:?}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            output.status
        );
        assert!(
            stdout.contains("_write"),
            "dyld_info -imports didn't list _write.\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
        );
        assert!(
            stdout.contains("libSystem"),
            "dyld_info -imports didn't show libSystem as the source dylib.\nSTDOUT:\n{stdout}"
        );
    }

    /// Structural check for the TLV path.
    #[test]
    fn thread_local_marks_tlv_header_and_sections() {
        use crate::Compiler;
        let src = "_Thread_local int counter; int main() { counter = 1; return counter; }";
        let program = Compiler::with_target(
            crate::c5::tests::with_prelude(src),
            crate::badc_codegen::Target::MacOSAarch64,
        )
        .compile()
        .expect("compile");
        let build = super::super::lower_for(
            &program,
            crate::badc_codegen::Target::MacOSAarch64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&tiny_program(), &build).expect("write Mach-O").image;

        let flags = read_u32(&bytes, 24);
        assert_ne!(
            flags & MH_HAS_TLV_DESCRIPTORS,
            0,
            "expected MH_HAS_TLV_DESCRIPTORS in mach header flags, got {flags:#x}"
        );

        let sizeofcmds = read_u32(&bytes, 20) as usize;
        let mut p = 32usize;
        let lc_end = 32 + sizeofcmds;
        let mut saw_thread_vars = false;
        let mut saw_thread_bss = false;
        while p < lc_end {
            let cmd = read_u32(&bytes, p);
            let cmdsize = read_u32(&bytes, p + 4) as usize;
            if cmd == LC_SEGMENT_64 {
                let segname = &bytes[p + 8..p + 24];
                if segname.starts_with(b"__DATA\0") {
                    let nsects = read_u32(&bytes, p + 64) as usize;
                    // `__bss` joins them when the image has zero-filled storage.
                    let bss = usize::from(build.bss_size > 0);
                    assert_eq!(nsects, 4 + bss, "__DATA's sections when TLV present");
                    let mut sect_p = p + 72;
                    for _ in 0..nsects {
                        let sect_name = &bytes[sect_p..sect_p + 16];
                        let sect_flags = read_u32(&bytes, sect_p + 64);
                        let sect_type = sect_flags & 0xFF;
                        if sect_name.starts_with(b"__thread_vars\0") {
                            assert_eq!(sect_type, 0x13);
                            saw_thread_vars = true;
                        } else if sect_name.starts_with(b"__thread_bss\0") {
                            assert_eq!(sect_type, 0x12);
                            saw_thread_bss = true;
                        }
                        sect_p += SECTION_64_SIZE;
                    }
                }
            }
            p += cmdsize;
        }
        assert!(saw_thread_vars, "missing __DATA,__thread_vars");
        assert!(saw_thread_bss, "missing __DATA,__thread_bss");

        let mut p = 32usize;
        while p < lc_end {
            let cmd = read_u32(&bytes, p);
            let cmdsize = read_u32(&bytes, p + 4) as usize;
            if cmd == LC_DYLD_INFO_ONLY {
                let bind_off = read_u32(&bytes, p + 16) as usize;
                let bind_size = read_u32(&bytes, p + 20) as usize;
                let stream = &bytes[bind_off..bind_off + bind_size];
                assert!(
                    stream.windows(15).any(|w| w == b"__tlv_bootstrap"),
                    "expected `__tlv_bootstrap` in bind stream"
                );
                break;
            }
            p += cmdsize;
        }
    }

    /// The thread-local storage is `__thread_data` for the initialized
    /// bytes and `__thread_bss` for the zero fill right past them, which
    /// the file does not hold; a template of one kind has one section.
    #[test]
    fn thread_storage_is_split_into_initialized_and_zero_fill_sections() {
        use crate::Compiler;
        let target = crate::badc_codegen::Target::MacOSAarch64;
        let srcs = [
            ("a[4096]; _Thread_local char b[16] = \"x\";", true, true),
            ("b[16] = \"x\";", true, false),
            ("a[4096];", false, true),
        ];
        for (decls, data, zero) in srcs {
            let used = |v: &str| match decls.contains(&format!("{v}[")) {
                true => format!("{v}[0]"),
                false => "0".into(),
            };
            let ret = format!("{} + {}", used("a"), used("b"));
            let src = format!("_Thread_local char {decls}\nint main(void) {{ return {ret}; }}");
            let program = Compiler::with_target(crate::c5::tests::with_prelude(&src), target)
                .compile()
                .expect("compile");
            let opts = crate::badc_codegen::NativeOptions::default();
            let build = super::super::lower_for(&program, target, opts).expect("lower");
            let bytes = write(&tiny_program(), &build).expect("write Mach-O").image;
            let u64_at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
            // (name, addr, size, file offset, type) of each `__DATA` section.
            let mut sects = Vec::new();
            let (mut p, end) = (32usize, 32 + read_u32(&bytes, 20) as usize);
            while p < end {
                if read_u32(&bytes, p) == LC_SEGMENT_64 && bytes[p + 8..].starts_with(b"__DATA\0") {
                    for i in 0..read_u32(&bytes, p + 64) as usize {
                        let q = p + 72 + i * SECTION_64_SIZE;
                        let name = &bytes[q..q + 16];
                        let name = String::from_utf8_lossy(name)
                            .trim_end_matches('\0')
                            .to_string();
                        let ty = read_u32(&bytes, q + 64) & 0xFF;
                        sects.push((
                            name,
                            u64_at(q + 32),
                            u64_at(q + 40),
                            read_u32(&bytes, q + 48),
                            ty,
                        ));
                    }
                }
                p += read_u32(&bytes, p + 4) as usize;
            }
            let find = |n: &str| sects.iter().find(|s| s.0 == n);
            let (tdata, tbss) = (find("__thread_data"), find("__thread_bss"));
            assert_eq!(
                (tdata.is_some(), tbss.is_some()),
                (data, zero),
                "{decls}: {sects:?}"
            );
            if let Some(t) = tdata {
                assert_eq!((t.2, t.4), (16, S_THREAD_LOCAL_REGULAR), "{decls}");
                assert_eq!(bytes[t.3 as usize], b'x', "{decls}");
            }
            if let Some(z) = tbss {
                assert_eq!(
                    (z.2, z.3, z.4),
                    (4096, 0, S_THREAD_LOCAL_ZEROFILL),
                    "{decls}"
                );
                let start = tdata.map_or(z.1, |t| t.1 + t.2);
                assert_eq!(
                    z.1, start,
                    "{decls}: the zero fill follows the initialized bytes"
                );
            }
        }
    }

    /// Same `_Thread_local` source compiles cleanly *without* the TLV
    /// mach-header flag when there's no TLS.
    #[test]
    fn no_tls_means_no_tlv_header_flag() {
        use crate::Compiler;
        let src = "int main() { return 0; }";
        let program = Compiler::with_target(
            crate::c5::tests::with_prelude(src),
            crate::badc_codegen::Target::MacOSAarch64,
        )
        .compile()
        .expect("compile");
        let build = super::super::lower_for(
            &program,
            crate::badc_codegen::Target::MacOSAarch64,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        let bytes = write(&tiny_program(), &build).expect("write Mach-O").image;
        let flags = read_u32(&bytes, 24);
        assert_eq!(
            flags & MH_HAS_TLV_DESCRIPTORS,
            0,
            "MH_HAS_TLV_DESCRIPTORS set without TLS, got flags {flags:#x}"
        );
    }

    /// `nm` should report `_write` as a U (undefined external) entry,
    /// confirming `LC_SYMTAB` and the string table are readable by classic
    /// Unix tooling.
    #[cfg(target_os = "macos")]
    #[test]
    fn nm_reports_write_undefined() {
        use std::io::Write;
        use std::process::Command;
        let bytes = write(&tiny_program(), &tiny_build()).unwrap().image;
        let path = crate::c5::tests::unique_temp_path("badc-m1-3", "nm", ".bin");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&bytes).unwrap();
        drop(f);
        let output = Command::new("/usr/bin/nm")
            .arg(&path)
            .output()
            .expect("nm not available");
        let _ = std::fs::remove_file(&path);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "nm exited {:?}\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
            output.status
        );
        assert!(
            stdout.contains("U _write"),
            "nm didn't show `U _write`.\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
        );
    }

    /// A segregated zero global produces a `__DATA,__bss` S_ZEROFILL
    /// section whose size equals `build.bss_size`, so sizers report bss.
    #[test]
    fn segregated_bss_emits_zerofill_section() {
        use crate::Compiler;
        let target = crate::badc_codegen::Target::MacOSAarch64;
        let src = "static long zeros[512]; long *const p = &zeros[3]; \
                   int main() { zeros[3] = 1; return (int)zeros[3] + (p == &zeros[3]); }";
        let program = Compiler::with_target(crate::c5::tests::with_prelude(src), target)
            .compile()
            .expect("compile");
        let compacted =
            crate::badc_codegen::ssa::shadow::compact_program_data(&program, target, true, false)
                .expect("compact");
        let mut build = super::super::lower_for(
            &compacted.program,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .expect("lower");
        build.bss_size = compacted.bss_size;
        assert!(build.bss_size > 0, "the zero array must occupy bss");
        let bytes = write(&tiny_program(), &build).expect("write Mach-O").image;

        let read_u64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
        let lc_end = 32 + read_u32(&bytes, 20) as usize;
        let mut p = 32usize;
        let mut bss = None;
        while p < lc_end {
            let cmdsize = read_u32(&bytes, p + 4) as usize;
            if read_u32(&bytes, p) == LC_SEGMENT_64 && bytes[p + 8..p + 24].starts_with(b"__DATA\0")
            {
                let mut sp = p + 72;
                for _ in 0..read_u32(&bytes, p + 64) {
                    if bytes[sp..sp + 16].starts_with(b"__bss\0") {
                        bss = Some((read_u64(sp + 40), read_u32(&bytes, sp + 64) & 0xFF));
                    }
                    sp += SECTION_64_SIZE;
                }
            }
            p += cmdsize;
        }
        let (size, sect_type) = bss.expect("__DATA,__bss section must be present");
        assert_eq!(sect_type, S_ZEROFILL, "__bss must be S_ZEROFILL");
        assert_eq!(
            size, build.bss_size as u64,
            "__bss size must equal bss_size"
        );
    }

    /// A thread-local initializer no descriptor reads has no template in the
    /// image, so its relocation and its import take no rebase or bind: they
    /// landed at `__DATA` offset 0.
    #[test]
    fn a_thread_local_template_no_descriptor_reads_takes_no_fixups() {
        let mut build = tiny_build();
        build.tls_data = vec![0u8; 8];
        build.tls_init_size = 8;
        build
            .tls_data_relocs
            .push(crate::badc_codegen::program::DataReloc {
                data_offset: 0,
                target_offset: 0,
                target_anchor: 0,
                target_sym: None,
            });
        build
            .tls_data_import_binds
            .push(crate::badc_codegen::DataImportBind {
                data_offset: 0,
                import: 0,
                addend: 0,
            });
        let bytes = write(&tiny_program(), &build).expect("write image").image;
        let (binds, rebases) = dyld_info(&bytes);
        assert!(rebases.is_empty(), "rebases: {rebases:?}");
        assert_eq!(binds, [(String::from("_write"), 0, 0)]);
    }

    /// A shared library whose `.init_array` has `slots` entries, of which
    /// those in `relocated` name the function at `.text` offset 0, linked
    /// for the deployment target `min_os`: its `__init_offsets` and `minos`.
    fn dylib_init_offsets(
        slots: u64,
        relocated: &[u64],
        min_os: Option<u32>,
    ) -> Result<(Vec<u32>, u32), String> {
        let mut build = tiny_build();
        build.output_kind = crate::badc_backend::object::OutputKind::SharedLibrary;
        build.shared_lib_name = Some("libinit_test.dylib".into());
        build.mach_o.min_os = min_os;
        build.pc_to_native = vec![0, 8].into();
        let start = build.data.len() as u64;
        build.data.resize(build.data.len() + 8 * slots as usize, 0);
        build.init_fini_arrays.init = Some((start, 8 * slots));
        for &k in relocated {
            build
                .code_relocs
                .push(crate::badc_codegen::program::CodeReloc {
                    data_offset: start + 8 * k,
                    target_ent_pc: 0,
                    addend: 0,
                });
        }
        let bytes = write(&tiny_program(), &build)
            .map_err(|e| e.to_string())?
            .image;
        let (addr, off, size) = section_header(&bytes, "__TEXT", "__init_offsets");
        assert_eq!(addr, off as u64);
        let (_, text_off, _) = section_header(&bytes, "__TEXT", "__text");
        let offsets = (0..size as usize / 4)
            .map(|k| read_u32(&bytes, off + 4 * k) - text_off as u32)
            .collect();
        let mut lc = 32usize;
        while read_u32(&bytes, lc) != LC_BUILD_VERSION {
            lc += read_u32(&bytes, lc + 4) as usize;
        }
        Ok((offsets, read_u32(&bytes, lc + 12)))
    }

    /// dyld runs a shared library's initializers from `__TEXT,__init_offsets`,
    /// which it reads from macOS 12 on: the deployment target defaults to 12,
    /// an earlier one is refused, and every slot names a function.
    #[test]
    fn a_shared_library_names_its_initializers_in_init_offsets() {
        let v = |major: u32| major << 16;
        assert_eq!(
            dylib_init_offsets(2, &[0, 1], None),
            Ok((vec![0, 0], v(12)))
        );
        assert_eq!(
            dylib_init_offsets(1, &[0], Some(v(13))),
            Ok((vec![0], v(13)))
        );
        let early = dylib_init_offsets(1, &[0], Some(v(11))).unwrap_err();
        assert!(
            early.contains("macOS 12") && early.contains("11.0"),
            "{early}"
        );
        let bare = dylib_init_offsets(2, &[0], None).unwrap_err();
        assert!(bare.contains("slot at 0x8"), "{bare}");
    }
}
