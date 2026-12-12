//! The `MH_DSYM` companion of a linked image, as `dsymutil` writes it: the
//! image's UUID, build version and symbol table, its segments with no file
//! content, and past them a `__DWARF` segment holding the image's DWARF and
//! a complete `.debug_aranges`, which a debugger takes a dSYM's to be.
//! Debuggers and Zig's `std.debug` read it from
//! `<image>.dSYM/Contents/Resources/DWARF/<image>` when the UUIDs agree.

use alloc::vec::Vec;

use super::super::{dwarf, dwarf_read};
use super::{
    LC_BUILD_VERSION, LC_SEGMENT_64, LC_SYMTAB, LC_UUID, MH_MAGIC_64, PAGE_SIZE, S_ATTR_DEBUG,
    SECTION_64_SIZE, SEGMENT_COMMAND_64_SIZE, SYMTAB_COMMAND_SIZE, SegmentPlacement, section64,
    segment,
};

const MH_DSYM: u32 = 0xa;
const HEADER_SIZE: usize = 32;
const NLIST_SIZE: usize = 16;
/// `dsymutil`'s file alignment of `__LINKEDIT` and `__DWARF`.
const FILE_ALIGN: usize = 0x1000;

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

/// The `MH_DSYM` file of the linked `image`, whose DWARF is `d`.
pub(super) fn dsym(image: &[u8], d: &dwarf::DwarfSections) -> Option<Vec<u8>> {
    if u32_at(image, 0)? != MH_MAGIC_64 {
        return None;
    }
    let (mut kept, mut segments) = (Vec::new(), Vec::new());
    let (mut symtab, mut vm_end) = ((0, 0, 0, 0), 0);
    let mut at = HEADER_SIZE;
    for _ in 0..u32_at(image, 16)? {
        let size = u32_at(image, at + 4)? as usize;
        let lc = image.get(at..at + size)?;
        match u32_at(lc, 0)? {
            LC_UUID | LC_BUILD_VERSION => kept.push(lc),
            LC_SEGMENT_64 => {
                let nsects = u32_at(lc, 64)? as usize;
                if SEGMENT_COMMAND_64_SIZE + nsects * SECTION_64_SIZE > size {
                    return None;
                }
                vm_end = vm_end.max(u64_at(lc, 24)? + u64_at(lc, 32)?);
                segments.push(lc);
            }
            LC_SYMTAB => {
                let field = |i: usize| u32_at(lc, 8 + 4 * i).map(|v| v as usize);
                symtab = (field(0)?, field(1)?, field(2)?, field(3)?);
            }
            _ => {}
        }
        at += size;
    }
    let (symoff, nsyms, stroff, strsize) = symtab;
    let symbols = image.get(symoff..symoff + nsyms * NLIST_SIZE)?;
    let strings = image.get(stroff..stroff + strsize)?;
    let read = dwarf_read::Sections {
        info: &d.debug_info,
        abbrev: &d.debug_abbrev,
        str: &d.debug_str,
        line: &d.debug_line,
        line_str: &[],
    };
    let aranges = dwarf::aranges(&dwarf_read::unit_ranges(&read));
    let parts: [(&str, &[u8]); 6] = [
        ("__debug_info", &d.debug_info),
        ("__debug_abbrev", &d.debug_abbrev),
        ("__debug_line", &d.debug_line),
        ("__debug_str", &d.debug_str),
        ("__debug_frame", &d.debug_frame),
        ("__debug_aranges", &aranges),
    ];
    let dwarf_size: usize = parts.iter().map(|(_, b)| b.len()).sum();

    let dwarf_command = SEGMENT_COMMAND_64_SIZE + parts.len() * SECTION_64_SIZE;
    let copied: usize = kept.iter().chain(&segments).map(|c| c.len()).sum();
    let commands = copied + SYMTAB_COMMAND_SIZE + dwarf_command;
    let linkedit = (HEADER_SIZE + commands).next_multiple_of(FILE_ALIGN);
    let linkedit_size = symbols.len() + strings.len();
    let dwarf_at = (linkedit + linkedit_size).next_multiple_of(FILE_ALIGN);
    let dwarf_vmaddr = vm_end.next_multiple_of(PAGE_SIZE);

    let mut out = Vec::with_capacity(dwarf_at + dwarf_size);
    out.extend_from_slice(&image[..HEADER_SIZE]);
    put(&mut out, 12, &MH_DSYM.to_le_bytes());
    put(
        &mut out,
        16,
        &((kept.len() + segments.len() + 2) as u32).to_le_bytes(),
    );
    put(&mut out, 20, &(commands as u32).to_le_bytes());
    put(&mut out, 24, &0u32.to_le_bytes());
    for lc in &kept {
        out.extend_from_slice(lc);
    }
    let strings_at = linkedit + symbols.len();
    for v in [
        LC_SYMTAB,
        SYMTAB_COMMAND_SIZE as u32,
        linkedit as u32,
        nsyms as u32,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&(strings_at as u32).to_le_bytes());
    out.extend_from_slice(&(strsize as u32).to_le_bytes());
    for seg in &segments {
        let start = out.len();
        out.extend_from_slice(seg);
        let (fileoff, filesize) = match &seg[8..24] {
            b"__LINKEDIT\0\0\0\0\0\0" => (linkedit, linkedit_size),
            _ => (0, 0),
        };
        put(&mut out, start + 40, &(fileoff as u64).to_le_bytes());
        put(&mut out, start + 48, &(filesize as u64).to_le_bytes());
        for s in 0..u32_at(seg, 64)? as usize {
            // No file content: the offset, and the relocations', are 0.
            let sect = start + SEGMENT_COMMAND_64_SIZE + s * SECTION_64_SIZE;
            put(&mut out, sect + 48, &0u32.to_le_bytes());
            put(&mut out, sect + 56, &[0; 8]);
        }
    }
    let mut headers = Vec::with_capacity(parts.len());
    let mut offset = dwarf_at;
    for (name, bytes) in parts {
        let addr = dwarf_vmaddr + (offset - dwarf_at) as u64;
        let size = bytes.len() as u64;
        headers.push(section64(
            name,
            "__DWARF",
            addr,
            size,
            offset as u32,
            0,
            S_ATTR_DEBUG,
        ));
        offset += bytes.len();
    }
    let place = SegmentPlacement {
        vmaddr: dwarf_vmaddr,
        vmsize: (dwarf_size as u64).next_multiple_of(PAGE_SIZE),
        fileoff: dwarf_at as u64,
        filesize: dwarf_size as u64,
    };
    out.extend_from_slice(&segment("__DWARF", place, 0, 0, &headers));
    debug_assert_eq!(out.len(), HEADER_SIZE + commands);
    out.resize(linkedit, 0);
    out.extend_from_slice(symbols);
    out.extend_from_slice(strings);
    out.resize(dwarf_at, 0);
    for (_, bytes) in parts {
        out.extend_from_slice(bytes);
    }
    Some(out)
}
