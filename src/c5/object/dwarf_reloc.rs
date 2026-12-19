//! Relocatable DWARF emitter for `OutputKind::Relocatable` output.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::program::Program;
use super::Build;
use super::dwarf::{
    LineState, base_key_for_leaf, dwarf_file_numbers, frame_offset, push_file_entry,
    write_fbreg_location, write_line_rows,
};
use super::elf_class::ElfClass;
use crate::c5::codegen::ssa::cfi::{write_sleb128, write_uleb128};
use crate::c5::compiler::{StructDef, StructField};
use crate::c5::layout::write_struct;
use crate::c5::symbol::DeclSpelling;

/// Section symbol the reloc resolves against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DwarfRelocTarget {
    Text,
    DebugLine,
    DebugAbbrev,
    /// The unit's `.debug_str`.
    DebugStr,
    /// A defined object with static storage duration, by its index in
    /// [`DwarfRelocatable::reloc_symbols`].
    Symbol(u32),
    /// A defined `_Thread_local` object, named the same way.
    ThreadLocalSymbol(u32),
}

/// Width of the reloc's value field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DwarfRelocWidth {
    W4,
    W8,
}

impl DwarfRelocWidth {
    /// Width of a `DW_FORM_addr` slot, which the CU header's `address_size`
    /// states and every address slot follows.
    fn addr(class: ElfClass) -> DwarfRelocWidth {
        if class.is32() {
            DwarfRelocWidth::W4
        } else {
            DwarfRelocWidth::W8
        }
    }
    pub(crate) fn bytes(self) -> usize {
        match self {
            DwarfRelocWidth::W4 => 4,
            DwarfRelocWidth::W8 => 8,
        }
    }
}

/// Append a zeroed `DW_FORM_addr` slot of `width` bytes.
fn push_addr_slot(out: &mut Vec<u8>, width: DwarfRelocWidth) {
    out.extend_from_slice(&[0u8; 8][..width.bytes()]);
}

/// One placeholder slot the linker has to patch once the merged section
/// bases are known.
#[derive(Debug, Clone)]
pub(crate) struct DwarfReloc {
    pub offset: u64,
    pub width: DwarfRelocWidth,
    pub target: DwarfRelocTarget,
    pub addend: i64,
}

/// Output of [`emit`]: the DWARF byte streams plus the relocs that describe
/// every placeholder address slot inside them.
#[derive(Default)]
pub(crate) struct DwarfRelocatable {
    pub debug_info: Vec<u8>,
    pub debug_abbrev: Vec<u8>,
    pub debug_line: Vec<u8>,
    pub debug_str: Vec<u8>,
    pub info_relocs: Vec<DwarfReloc>,
    pub line_relocs: Vec<DwarfReloc>,
    pub reloc_symbols: Vec<String>,
}

const DW_TAG_COMPILE_UNIT: u8 = 0x11;
const DW_TAG_SUBPROGRAM: u8 = 0x2e;
const DW_TAG_FORMAL_PARAMETER: u8 = 0x05;
const DW_TAG_VARIABLE: u8 = 0x34;
const DW_TAG_BASE_TYPE: u8 = 0x24;
const DW_TAG_POINTER_TYPE: u8 = 0x0f;
const DW_TAG_STRUCTURE_TYPE: u8 = 0x13;
const DW_TAG_UNION_TYPE: u8 = 0x17;
const DW_TAG_MEMBER: u8 = 0x0d;
const DW_TAG_UNSPECIFIED_PARAMETERS: u8 = 0x18;
const DW_TAG_ARRAY_TYPE: u8 = 0x01;
const DW_TAG_SUBRANGE_TYPE: u8 = 0x21;
const DW_TAG_ENUMERATION_TYPE: u8 = 0x04;
const DW_TAG_ENUMERATOR: u8 = 0x28;
const DW_TAG_SUBROUTINE_TYPE: u8 = 0x15;
const DW_TAG_UNSPECIFIED_TYPE: u8 = 0x3b;
const DW_TAG_TYPEDEF: u8 = 0x16;
const DW_TAG_CONST_TYPE: u8 = 0x26;
const DW_TAG_VOLATILE_TYPE: u8 = 0x35;
const DW_TAG_RESTRICT_TYPE: u8 = 0x37;

const DW_AT_NAME: u8 = 0x03;
const DW_AT_STMT_LIST: u8 = 0x10;
const DW_AT_LOW_PC: u8 = 0x11;
const DW_AT_HIGH_PC: u8 = 0x12;
const DW_AT_LANGUAGE: u8 = 0x13;
const DW_AT_COMP_DIR: u8 = 0x1b;
const DW_AT_PRODUCER: u8 = 0x25;
const DW_AT_LOCATION: u8 = 0x02;
const DW_AT_FRAME_BASE: u8 = 0x40;
const DW_AT_BYTE_SIZE: u8 = 0x0b;
const DW_AT_ENCODING: u8 = 0x3e;
const DW_AT_TYPE: u8 = 0x49;
const DW_AT_DATA_MEMBER_LOCATION: u8 = 0x38;
const DW_AT_BIT_SIZE: u8 = 0x0d;
const DW_AT_DATA_BIT_OFFSET: u8 = 0x6b;
const DW_AT_EXTERNAL: u8 = 0x3f;
const DW_AT_DECL_LINE: u8 = 0x3b;
const DW_AT_DECL_FILE: u8 = 0x3a;
const DW_AT_PROTOTYPED: u8 = 0x27;
const DW_AT_CALLING_CONVENTION: u8 = 0x36;
const DW_CC_NORMAL: u8 = 0x01;
const DW_AT_UPPER_BOUND: u8 = 0x2f;
const DW_AT_CONST_VALUE: u8 = 0x1c;
const DW_AT_DECLARATION: u8 = 0x3c;
const DW_AT_ADDRESS_CLASS: u8 = 0x33;

const DW_FORM_ADDR: u8 = 0x01;
const DW_FORM_DATA8: u8 = 0x07;
const DW_FORM_STRP: u8 = 0x0e;
const DW_FORM_DATA1: u8 = 0x0b;
const DW_FORM_SEC_OFFSET: u8 = 0x17;
const DW_FORM_EXPRLOC: u8 = 0x18;
const DW_FORM_REF4: u8 = 0x13;
const DW_FORM_UDATA: u8 = 0x0f;
const DW_FORM_FLAG: u8 = 0x0c;
const DW_FORM_FLAG_PRESENT: u8 = 0x19;
const DW_FORM_SDATA: u8 = 0x0d;

const DW_OP_REG29: u8 = 0x6d; // aarch64 frame pointer x29
const DW_OP_REG6: u8 = 0x56; // x86_64 frame pointer rbp
const DW_OP_BREG7: u8 = 0x77; // x86_64 rsp plus an offset
const DW_OP_BREG31: u8 = 0x8f; // aarch64 sp plus an offset
const DW_OP_ADDR: u8 = 0x03; // addr <target address size>
const DW_OP_CONST8U: u8 = 0x0e; // const8u <8-byte operand>
const DW_OP_GNU_PUSH_TLS_ADDRESS: u8 = 0xe0;

const DW_CHILDREN_NO: u8 = 0x00;
const DW_CHILDREN_YES: u8 = 0x01;

const DW_LNE_SET_ADDRESS: u8 = 0x02;

const LINE_BASE: i8 = -1;
const LINE_RANGE: u8 = 14;
const OPCODE_BASE: u8 = 13;

const ABBREV_CU: u64 = 1;
const ABBREV_SUBPROGRAM_LEAF: u64 = 2;
const ABBREV_SUBPROGRAM_WITH_CHILDREN: u64 = 3;
const ABBREV_FORMAL_PARAMETER: u64 = 4;
const ABBREV_VARIABLE: u64 = 5;
const ABBREV_BASE_TYPE: u64 = 6;
const ABBREV_POINTER_TYPE: u64 = 7;
const ABBREV_STRUCTURE_TYPE: u64 = 8;
const ABBREV_UNION_TYPE: u64 = 9;
const ABBREV_MEMBER: u64 = 10;
const ABBREV_BITFIELD_MEMBER: u64 = 11;
const ABBREV_UNSPECIFIED_PARAMETERS: u64 = 12;
const ABBREV_ARRAY_TYPE: u64 = 13;
const ABBREV_SUBRANGE_TYPE: u64 = 14;
const ABBREV_ENUMERATION_TYPE: u64 = 15;
const ABBREV_ENUMERATOR: u64 = 16;
const ABBREV_STRUCTURE_TYPE_ANON: u64 = 17;
const ABBREV_UNION_TYPE_ANON: u64 = 18;
const ABBREV_STRUCTURE_TYPE_DECL: u64 = 19;
const ABBREV_UNION_TYPE_DECL: u64 = 20;
const ABBREV_SUBROUTINE_TYPE: u64 = 21;
const ABBREV_SUBROUTINE_TYPE_VOID: u64 = 22;
const ABBREV_FORMAL_PARAMETER_TYPE: u64 = 23;
const ABBREV_SUBRANGE_TYPE_OPEN: u64 = 24;
const ABBREV_POINTER_TYPE_VOID: u64 = 25;
const ABBREV_UNSPECIFIED_TYPE: u64 = 26;
const ABBREV_STATIC_VARIABLE: u64 = 27;
const ABBREV_STATIC_VARIABLE_INTERNAL: u64 = 28;
const ABBREV_MEMBER_ANON: u64 = 29;
const ABBREV_SUBPROGRAM_LEAF_INTERNAL: u64 = 30;
const ABBREV_SUBPROGRAM_WITH_CHILDREN_INTERNAL: u64 = 31;
const ABBREV_TLS_VARIABLE: u64 = 32;
const ABBREV_TLS_VARIABLE_INTERNAL: u64 = 33;
const ABBREV_SUBPROGRAM_LEAF_VOID: u64 = 34;
const ABBREV_SUBPROGRAM_WITH_CHILDREN_VOID: u64 = 35;
const ABBREV_SUBPROGRAM_LEAF_INTERNAL_VOID: u64 = 36;
const ABBREV_SUBPROGRAM_WITH_CHILDREN_INTERNAL_VOID: u64 = 37;
const ABBREV_TYPEDEF: u64 = 38;
const ABBREV_TYPEDEF_VOID: u64 = 39;
const ABBREV_CONST_TYPE: u64 = 40;
const ABBREV_CONST_TYPE_VOID: u64 = 41;
const ABBREV_VOLATILE_TYPE: u64 = 42;
const ABBREV_VOLATILE_TYPE_VOID: u64 = 43;
const ABBREV_RESTRICT_TYPE: u64 = 44;
const ABBREV_RESTRICT_TYPE_VOID: u64 = 45;
const ABBREV_ENUMERATION_TYPE_ANON: u64 = 46;
const ABBREV_SUBROUTINE_TYPE_UNPROTOTYPED: u64 = 47;
const ABBREV_SUBROUTINE_TYPE_VOID_UNPROTOTYPED: u64 = 48;
const ABBREV_SUBROUTINE_TYPE_NO_PARAMS: u64 = 49;
const ABBREV_SUBROUTINE_TYPE_VOID_NO_PARAMS: u64 = 50;
const ABBREV_ENUMERATION_TYPE_DECL: u64 = 51;
const ABBREV_POINTER_TYPE_ADDR_CLASS: u64 = 52;
const ABBREV_POINTER_TYPE_VOID_ADDR_CLASS: u64 = 53;
const ABBREV_CU_NO_PC: u64 = 54;

/// Compilation-unit header for `.debug_info` (DWARF 4, 32-bit form).
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct DebugInfoUnitHeader {
    unit_length: u32,
    version: u16,
    debug_abbrev_offset: u32,
    address_size: u8,
}

const DEBUG_INFO_UNIT_HEADER_SIZE: u64 = 11;
const _: () =
    assert!(core::mem::size_of::<DebugInfoUnitHeader>() == DEBUG_INFO_UNIT_HEADER_SIZE as usize);

/// `.debug_line` unit header (DWARF 4, 32-bit form).
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct DebugLineUnitHeader {
    unit_length: u32,
    version: u16,
    header_length: u32,
}

const DEBUG_LINE_UNIT_HEADER_SIZE: u64 = 10;
const _: () =
    assert!(core::mem::size_of::<DebugLineUnitHeader>() == DEBUG_LINE_UNIT_HEADER_SIZE as usize);

/// Fixed-shape prefix of the `.debug_line` program (the bytes between the
/// unit header's `header_length` field and the variable include_directories
/// / file_names lists).
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct DebugLineProgramHeader {
    minimum_instruction_length: u8,
    maximum_operations_per_instruction: u8,
    default_is_stmt: u8,
    line_base: i8,
    line_range: u8,
    opcode_base: u8,
    standard_opcode_lengths: [u8; 12],
}

const DEBUG_LINE_PROGRAM_HEADER_SIZE: u64 = 18;
const _: () = assert!(
    core::mem::size_of::<DebugLineProgramHeader>() == DEBUG_LINE_PROGRAM_HEADER_SIZE as usize
);

/// Emit the relocatable DWARF triple plus the address-reloc list.
///
/// `breaks` are the text offsets where the code moves to another section;
/// each run between them is a line-program sequence of its own.
pub(crate) fn emit(
    program: &Program,
    build: &Build,
    source_path: &str,
    machine: super::Machine,
    target: super::Target,
    breaks: &[u64],
) -> DwarfRelocatable {
    let debug_abbrev = build_debug_abbrev();
    let (debug_line, line_relocs) = build_debug_line(program, build, breaks);
    let (debug_info, debug_str, info_relocs, reloc_symbols) = build_debug_info(
        source_path,
        program,
        build,
        machine,
        target,
        !breaks.is_empty(),
    );
    DwarfRelocatable {
        debug_info,
        debug_abbrev,
        debug_line,
        debug_str,
        info_relocs,
        line_relocs,
        reloc_symbols,
    }
}

/// One `.debug_abbrev` declaration: the abbreviation code, its DWARF tag,
/// whether the DIE has children, and the ordered (attribute, form) pairs.
struct AbbrevDecl {
    code: u64,
    tag: u8,
    has_children: bool,
    attrs: &'static [(u8, u8)],
}

const ABBREV_DECLS: &[AbbrevDecl] = &[
    AbbrevDecl {
        code: ABBREV_CU,
        tag: DW_TAG_COMPILE_UNIT,
        has_children: true,
        attrs: &[
            (DW_AT_PRODUCER, DW_FORM_STRP),
            (DW_AT_LANGUAGE, DW_FORM_DATA1),
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_COMP_DIR, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_STMT_LIST, DW_FORM_SEC_OFFSET),
        ],
    },
    // subprogram leaf -- name + extent only, for a function with no
    // variables. DW_AT_external (DW_FORM_flag_present) marks the name
    // visible outside the compilation unit (DWARF 4 3.3.1), which C99
    // 6.2.2p3 denies a `static` definition; the internal-linkage form drops
    // it.
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_LEAF,
        tag: DW_TAG_SUBPROGRAM,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
            (DW_AT_TYPE, DW_FORM_REF4),
        ],
    },
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_WITH_CHILDREN,
        tag: DW_TAG_SUBPROGRAM,
        has_children: true,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_FRAME_BASE, DW_FORM_EXPRLOC),
        ],
    },
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_LEAF_INTERNAL,
        tag: DW_TAG_SUBPROGRAM,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
            (DW_AT_TYPE, DW_FORM_REF4),
        ],
    },
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_WITH_CHILDREN_INTERNAL,
        tag: DW_TAG_SUBPROGRAM,
        has_children: true,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_FRAME_BASE, DW_FORM_EXPRLOC),
        ],
    },
    AbbrevDecl {
        code: ABBREV_FORMAL_PARAMETER,
        tag: DW_TAG_FORMAL_PARAMETER,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOCATION, DW_FORM_EXPRLOC),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_VARIABLE,
        tag: DW_TAG_VARIABLE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOCATION, DW_FORM_EXPRLOC),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_BASE_TYPE,
        tag: DW_TAG_BASE_TYPE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_BYTE_SIZE, DW_FORM_DATA1),
            (DW_AT_ENCODING, DW_FORM_DATA1),
        ],
    },
    // pointer_type -- a pointer wrapping a referenced type DIE. C99
    // 6.2.5p20 leaves the size implementation-defined; the value is the
    // object's address width.
    AbbrevDecl {
        code: ABBREV_POINTER_TYPE,
        tag: DW_TAG_POINTER_TYPE,
        has_children: false,
        attrs: &[(DW_AT_BYTE_SIZE, DW_FORM_DATA1), (DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_STRUCTURE_TYPE,
        tag: DW_TAG_STRUCTURE_TYPE,
        has_children: true,
        attrs: &[(DW_AT_NAME, DW_FORM_STRP), (DW_AT_BYTE_SIZE, DW_FORM_UDATA)],
    },
    AbbrevDecl {
        code: ABBREV_UNION_TYPE,
        tag: DW_TAG_UNION_TYPE,
        has_children: true,
        attrs: &[(DW_AT_NAME, DW_FORM_STRP), (DW_AT_BYTE_SIZE, DW_FORM_UDATA)],
    },
    AbbrevDecl {
        code: ABBREV_MEMBER,
        tag: DW_TAG_MEMBER,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_DATA_MEMBER_LOCATION, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_MEMBER_ANON,
        tag: DW_TAG_MEMBER,
        has_children: false,
        attrs: &[
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_DATA_MEMBER_LOCATION, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_BITFIELD_MEMBER,
        tag: DW_TAG_MEMBER,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_DATA_BIT_OFFSET, DW_FORM_UDATA),
            (DW_AT_BIT_SIZE, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_UNSPECIFIED_PARAMETERS,
        tag: DW_TAG_UNSPECIFIED_PARAMETERS,
        has_children: false,
        attrs: &[],
    },
    AbbrevDecl {
        code: ABBREV_ARRAY_TYPE,
        tag: DW_TAG_ARRAY_TYPE,
        has_children: true,
        attrs: &[(DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_SUBRANGE_TYPE,
        tag: DW_TAG_SUBRANGE_TYPE,
        has_children: false,
        attrs: &[(DW_AT_UPPER_BOUND, DW_FORM_UDATA)],
    },
    AbbrevDecl {
        code: ABBREV_ENUMERATION_TYPE,
        tag: DW_TAG_ENUMERATION_TYPE,
        has_children: true,
        attrs: &[(DW_AT_NAME, DW_FORM_STRP), (DW_AT_BYTE_SIZE, DW_FORM_DATA1)],
    },
    AbbrevDecl {
        code: ABBREV_ENUMERATION_TYPE_ANON,
        tag: DW_TAG_ENUMERATION_TYPE,
        has_children: true,
        attrs: &[(DW_AT_BYTE_SIZE, DW_FORM_DATA1)],
    },
    // enumerator -- one (name, value) pair. DW_AT_const_value is signed
    // since C99 enum constants can be negative.
    AbbrevDecl {
        code: ABBREV_ENUMERATOR,
        tag: DW_TAG_ENUMERATOR,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_CONST_VALUE, DW_FORM_SDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_STRUCTURE_TYPE_ANON,
        tag: DW_TAG_STRUCTURE_TYPE,
        has_children: true,
        attrs: &[(DW_AT_BYTE_SIZE, DW_FORM_UDATA)],
    },
    AbbrevDecl {
        code: ABBREV_UNION_TYPE_ANON,
        tag: DW_TAG_UNION_TYPE,
        has_children: true,
        attrs: &[(DW_AT_BYTE_SIZE, DW_FORM_UDATA)],
    },
    // structure / union the unit only forward-declares (C99 6.7.2.3
    // incomplete type). DWARF 4 5.5.1: DW_AT_declaration and no
    // DW_AT_byte_size, so a consumer reads the size as unknown rather than
    // as zero.
    AbbrevDecl {
        code: ABBREV_STRUCTURE_TYPE_DECL,
        tag: DW_TAG_STRUCTURE_TYPE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_DECLARATION, DW_FORM_FLAG_PRESENT),
        ],
    },
    AbbrevDecl {
        code: ABBREV_UNION_TYPE_DECL,
        tag: DW_TAG_UNION_TYPE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_DECLARATION, DW_FORM_FLAG_PRESENT),
        ],
    },
    AbbrevDecl {
        code: ABBREV_ENUMERATION_TYPE_DECL,
        tag: DW_TAG_ENUMERATION_TYPE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_DECLARATION, DW_FORM_FLAG_PRESENT),
        ],
    },
    // subroutine_type -- the pointee of a function pointer (DWARF 4 5.7).
    // A function type without a prototype omits DW_AT_prototyped and has
    // one unspecified_parameters child.
    AbbrevDecl {
        code: ABBREV_SUBROUTINE_TYPE,
        tag: DW_TAG_SUBROUTINE_TYPE,
        has_children: true,
        attrs: &[(DW_AT_PROTOTYPED, DW_FORM_FLAG), (DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_SUBROUTINE_TYPE_VOID,
        tag: DW_TAG_SUBROUTINE_TYPE,
        has_children: true,
        attrs: &[(DW_AT_PROTOTYPED, DW_FORM_FLAG)],
    },
    AbbrevDecl {
        code: ABBREV_SUBROUTINE_TYPE_UNPROTOTYPED,
        tag: DW_TAG_SUBROUTINE_TYPE,
        has_children: true,
        attrs: &[(DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_SUBROUTINE_TYPE_VOID_UNPROTOTYPED,
        tag: DW_TAG_SUBROUTINE_TYPE,
        has_children: true,
        attrs: &[],
    },
    // A `(void)` prototype has no child.
    AbbrevDecl {
        code: ABBREV_SUBROUTINE_TYPE_NO_PARAMS,
        tag: DW_TAG_SUBROUTINE_TYPE,
        has_children: false,
        attrs: &[(DW_AT_PROTOTYPED, DW_FORM_FLAG), (DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_SUBROUTINE_TYPE_VOID_NO_PARAMS,
        tag: DW_TAG_SUBROUTINE_TYPE,
        has_children: false,
        attrs: &[(DW_AT_PROTOTYPED, DW_FORM_FLAG)],
    },
    // formal_parameter of a subroutine_type: a type with no name and no
    // location, since a function type has no storage.
    AbbrevDecl {
        code: ABBREV_FORMAL_PARAMETER_TYPE,
        tag: DW_TAG_FORMAL_PARAMETER,
        has_children: false,
        attrs: &[(DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_SUBRANGE_TYPE_OPEN,
        tag: DW_TAG_SUBRANGE_TYPE,
        has_children: false,
        attrs: &[],
    },
    AbbrevDecl {
        code: ABBREV_POINTER_TYPE_VOID,
        tag: DW_TAG_POINTER_TYPE,
        has_children: false,
        attrs: &[(DW_AT_BYTE_SIZE, DW_FORM_DATA1)],
    },
    // unspecified_type (DWARF 4 5.2) -- the target of a member whose type
    // this emitter cannot describe.
    AbbrevDecl {
        code: ABBREV_UNSPECIFIED_TYPE,
        tag: DW_TAG_UNSPECIFIED_TYPE,
        has_children: false,
        attrs: &[],
    },
    // Object with static storage duration (C99 6.2.4p3), at compile-unit
    // scope. DW_AT_external marks external linkage; the internal-linkage
    // form drops it.
    AbbrevDecl {
        code: ABBREV_STATIC_VARIABLE,
        tag: DW_TAG_VARIABLE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
            (DW_AT_LOCATION, DW_FORM_EXPRLOC),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_STATIC_VARIABLE_INTERNAL,
        tag: DW_TAG_VARIABLE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_LOCATION, DW_FORM_EXPRLOC),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
        ],
    },
    // `_Thread_local` object whose address the unit cannot spell: the name
    // and type resolve, and the location is left out rather than given an
    // expression that names the wrong storage.
    AbbrevDecl {
        code: ABBREV_TLS_VARIABLE,
        tag: DW_TAG_VARIABLE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_TLS_VARIABLE_INTERNAL,
        tag: DW_TAG_VARIABLE,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_TYPE, DW_FORM_REF4),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
        ],
    },
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_LEAF_VOID,
        tag: DW_TAG_SUBPROGRAM,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
        ],
    },
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_WITH_CHILDREN_VOID,
        tag: DW_TAG_SUBPROGRAM,
        has_children: true,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
            (DW_AT_FRAME_BASE, DW_FORM_EXPRLOC),
        ],
    },
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_LEAF_INTERNAL_VOID,
        tag: DW_TAG_SUBPROGRAM,
        has_children: false,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
        ],
    },
    AbbrevDecl {
        code: ABBREV_SUBPROGRAM_WITH_CHILDREN_INTERNAL_VOID,
        tag: DW_TAG_SUBPROGRAM,
        has_children: true,
        attrs: &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA8),
            (DW_AT_PROTOTYPED, DW_FORM_FLAG),
            (DW_AT_CALLING_CONVENTION, DW_FORM_DATA1),
            (DW_AT_FRAME_BASE, DW_FORM_EXPRLOC),
        ],
    },
    AbbrevDecl {
        code: ABBREV_TYPEDEF,
        tag: DW_TAG_TYPEDEF,
        has_children: false,
        attrs: &[(DW_AT_NAME, DW_FORM_STRP), (DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_TYPEDEF_VOID,
        tag: DW_TAG_TYPEDEF,
        has_children: false,
        attrs: &[(DW_AT_NAME, DW_FORM_STRP)],
    },
    AbbrevDecl {
        code: ABBREV_CONST_TYPE,
        tag: DW_TAG_CONST_TYPE,
        has_children: false,
        attrs: &[(DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_CONST_TYPE_VOID,
        tag: DW_TAG_CONST_TYPE,
        has_children: false,
        attrs: &[],
    },
    AbbrevDecl {
        code: ABBREV_VOLATILE_TYPE,
        tag: DW_TAG_VOLATILE_TYPE,
        has_children: false,
        attrs: &[(DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_VOLATILE_TYPE_VOID,
        tag: DW_TAG_VOLATILE_TYPE,
        has_children: false,
        attrs: &[],
    },
    AbbrevDecl {
        code: ABBREV_RESTRICT_TYPE,
        tag: DW_TAG_RESTRICT_TYPE,
        has_children: false,
        attrs: &[(DW_AT_TYPE, DW_FORM_REF4)],
    },
    AbbrevDecl {
        code: ABBREV_RESTRICT_TYPE_VOID,
        tag: DW_TAG_RESTRICT_TYPE,
        has_children: false,
        attrs: &[],
    },
    AbbrevDecl {
        code: ABBREV_POINTER_TYPE_ADDR_CLASS,
        tag: DW_TAG_POINTER_TYPE,
        has_children: false,
        attrs: &[
            (DW_AT_BYTE_SIZE, DW_FORM_DATA1),
            (DW_AT_ADDRESS_CLASS, DW_FORM_UDATA),
            (DW_AT_TYPE, DW_FORM_REF4),
        ],
    },
    AbbrevDecl {
        code: ABBREV_POINTER_TYPE_VOID_ADDR_CLASS,
        tag: DW_TAG_POINTER_TYPE,
        has_children: false,
        attrs: &[
            (DW_AT_BYTE_SIZE, DW_FORM_DATA1),
            (DW_AT_ADDRESS_CLASS, DW_FORM_UDATA),
        ],
    },
    // A unit whose code spans sections states no pc range of its own, which
    // DWARF 4 3.1.1 allows; consumers take its functions' ranges.
    AbbrevDecl {
        code: ABBREV_CU_NO_PC,
        tag: DW_TAG_COMPILE_UNIT,
        has_children: true,
        attrs: &[
            (DW_AT_PRODUCER, DW_FORM_STRP),
            (DW_AT_LANGUAGE, DW_FORM_DATA1),
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_COMP_DIR, DW_FORM_STRP),
            (DW_AT_STMT_LIST, DW_FORM_SEC_OFFSET),
        ],
    },
];

fn build_debug_abbrev() -> Vec<u8> {
    let mut out = Vec::new();
    for d in ABBREV_DECLS {
        write_uleb128(&mut out, d.code);
        out.push(d.tag);
        out.push(if d.has_children {
            DW_CHILDREN_YES
        } else {
            DW_CHILDREN_NO
        });
        for (name, form) in d.attrs {
            push_attr(&mut out, *name, *form);
        }
        out.push(0);
        out.push(0);
    }
    out.push(0);
    out
}

fn push_attr(out: &mut Vec<u8>, name: u8, form: u8) {
    write_uleb128(out, name as u64);
    write_uleb128(out, form as u64);
}

/// What a subprogram DIE needs from the function's `Token::Fun` symbol,
/// resolved before the type catalog is laid out.
#[derive(Clone, Copy)]
struct FnFacts {
    is_variadic: bool,
    external: bool,
    /// The definition's type has a prototype (C99 6.9.1p7).
    prototyped: bool,
    ret: Option<TypeId>,
}

/// The `i`th defined function's link name.
fn subprogram_name(build: &Build, i: usize) -> &str {
    build
        .func_names
        .get(i)
        .map(|s| s.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("<unknown>")
}

/// The compilation unit of one object under construction: the DIE bytes
/// past the unit header, the relocations over their placeholder slots, the
/// string pool, and the per-unit type facts every DIE resolves against.
struct RelocInfoUnit<'a> {
    program: &'a Program,
    build: &'a Build,
    target: super::Target,
    addr_width: DwarfRelocWidth,
    frame_base_op: u8,
    body: Vec<u8>,
    relocs: Vec<DwarfReloc>,
    strs: StrPool,
    reloc_symbols: Vec<String>,
    type_offsets: Vec<u32>,
    var_types: Vec<TypeId>,
    statics: Vec<usize>,
    static_types: Vec<TypeId>,
    fn_facts: Vec<FnFacts>,
}

fn build_debug_info(
    source_path: &str,
    program: &Program,
    build: &Build,
    machine: super::Machine,
    target: super::Target,
    split: bool,
) -> (Vec<u8>, Vec<u8>, Vec<DwarfReloc>, Vec<String>) {
    let mut unit = RelocInfoUnit {
        program,
        build,
        target,
        addr_width: DwarfRelocWidth::addr(build.elf_class),
        frame_base_op: match machine {
            super::Machine::Aarch64 => DW_OP_REG29,
            super::Machine::X86_64 => DW_OP_REG6,
        },
        body: Vec::new(),
        relocs: Vec::new(),
        strs: StrPool::new(),
        reloc_symbols: Vec::new(),
        type_offsets: Vec::new(),
        var_types: Vec::new(),
        statics: Vec::new(),
        static_types: Vec::new(),
        fn_facts: Vec::new(),
    };
    unit.emit_cu_die(source_path, split);
    unit.emit_type_dies();
    unit.emit_enum_dies();
    unit.emit_static_variables();
    unit.emit_subprograms();
    unit.finish()
}

impl RelocInfoUnit<'_> {
    /// A `DW_FORM_strp` slot naming `s`.
    fn strp(&mut self, s: &str) {
        push_strp(&mut self.body, &mut self.relocs, &mut self.strs, s);
    }

    /// A relocated slot at the current position of `self.body`.
    fn reloc(&mut self, width: DwarfRelocWidth, target: DwarfRelocTarget, addend: i64) {
        self.relocs.push(DwarfReloc {
            offset: DEBUG_INFO_UNIT_HEADER_SIZE + self.body.len() as u64,
            width,
            target,
            addend,
        });
    }

    /// The CU DIE; a `split` unit's code spans sections and takes no range.
    fn emit_cu_die(&mut self, source_path: &str, split: bool) {
        let abbrev = if split { ABBREV_CU_NO_PC } else { ABBREV_CU };
        write_uleb128(&mut self.body, abbrev);
        self.strp(&format!("badc {}", env!("CARGO_PKG_VERSION")));
        self.body.push(self.program.dwarf_language);
        self.strp(source_path);
        self.strp("");
        if !split {
            let addr_width = self.addr_width;
            self.reloc(addr_width, DwarfRelocTarget::Text, 0);
            push_addr_slot(&mut self.body, addr_width);
            let text_size = self.build.text.len() as u64;
            self.body.extend_from_slice(&text_size.to_le_bytes());
        }
        self.reloc(DwarfRelocWidth::W4, DwarfRelocTarget::DebugLine, 0);
        self.body.extend_from_slice(&[0u8; 4]);
    }

    /// Every type this unit references is interned into a catalog, the DIEs
    /// are written into per-DIE buffers, laid out, and their `DW_AT_type`
    /// slots patched with the resulting CU-relative offsets.
    fn emit_type_dies(&mut self) {
        let (program, build) = (self.program, self.build);
        let mut catalog = TypeCatalog::new(
            &program.structs,
            &program.symbols,
            self.target,
            self.addr_width.bytes() as u8,
        );
        self.var_types = program
            .variables
            .iter()
            .map(|v| catalog.of_variable(v))
            .collect();
        self.statics = static_storage_objects(program);
        self.static_types = self
            .statics
            .iter()
            .map(|&i| catalog.of_symbol(&program.symbols[i]))
            .collect();
        // The function symbols by link name; the first of a name stands.
        let mut functions: alloc::collections::BTreeMap<&str, &crate::c5::symbol::Symbol> =
            alloc::collections::BTreeMap::new();
        for s in &program.symbols {
            if s.class == super::super::token::Token::Fun as i64 {
                functions.entry(s.link_name()).or_insert(s);
            }
        }
        self.fn_facts = (0..build.func_ent_pcs.len())
            .map(|i| {
                let sym = functions.get(subprogram_name(build, i)).copied();
                FnFacts {
                    is_variadic: sym.is_some_and(|s| s.is_variadic()),
                    external: sym.is_none_or(|s| s.linkage != crate::c5::symbol::Linkage::Internal),
                    prototyped: sym.is_none_or(|s| !s.unprototyped_def),
                    ret: match sym {
                        Some(s) => catalog.of_return(s.type_, s.binding.decl_spelling),
                        None => Some(catalog.unspecified()),
                    },
                }
            })
            .collect();
        for (id, sd) in program.structs.iter().enumerate() {
            if sd.cast_named {
                catalog.of_aggregate(id);
            }
        }
        catalog.drain();
        let mut dies: Vec<DieBuf> = Vec::new();
        let mut next = 0usize;
        while next < catalog.len() {
            let node = catalog.node(next).clone();
            dies.push(build_type_die(&mut catalog, &node, &mut self.strs));
            next += 1;
        }
        let mut cur = self.body.len() as u32 + DEBUG_INFO_UNIT_HEADER_SIZE as u32;
        let mut offs = Vec::with_capacity(dies.len());
        for d in &dies {
            offs.push(cur);
            cur += d.bytes.len() as u32;
        }
        self.type_offsets = offs;
        for (i, die) in dies.iter_mut().enumerate() {
            let DieBuf { bytes, refs, strs } = die;
            for &(at, id) in refs.iter() {
                bytes[at..at + 4].copy_from_slice(&self.type_offsets[id].to_le_bytes());
            }
            for &(at, str_off) in strs.iter() {
                self.relocs.push(DwarfReloc {
                    offset: self.type_offsets[i] as u64 + at as u64,
                    width: DwarfRelocWidth::W4,
                    target: DwarfRelocTarget::DebugStr,
                    addend: str_off as i64,
                });
            }
            self.body.extend_from_slice(bytes);
        }
    }

    /// One `DW_TAG_enumeration_type` per enum definition, so `ptype enum Tag`
    /// resolves the named constants although c5 collapses enums to `int`.
    /// An untagged enum has no DW_AT_name (DWARF 4 5.7).
    fn emit_enum_dies(&mut self) {
        let program = self.program;
        for ed in &program.enums {
            if ed.constants.is_empty() {
                continue;
            }
            if ed.name.is_empty() {
                write_uleb128(&mut self.body, ABBREV_ENUMERATION_TYPE_ANON);
            } else {
                write_uleb128(&mut self.body, ABBREV_ENUMERATION_TYPE);
                self.strp(&ed.name);
            }
            self.body.push(ed.byte_size());
            for (cname, cval) in &ed.constants {
                write_uleb128(&mut self.body, ABBREV_ENUMERATOR);
                self.strp(cname);
                write_sleb128(&mut self.body, *cval);
            }
            self.body.push(0);
        }
    }

    /// `DW_TAG_variable` per object with static storage duration (C99
    /// 6.2.4p3), at compile-unit scope; `DW_OP_addr` takes the link-time
    /// address from the relocation.
    fn emit_static_variables(&mut self) {
        let program = self.program;
        let addr_width = self.addr_width;
        let tls_relocatable =
            self.target == super::Target::LinuxX64 && !self.build.elf_class.is32();
        for k in 0..self.statics.len() {
            let sym = &program.symbols[self.statics[k]];
            let type_id = self.static_types[k];
            let external = sym.linkage == crate::c5::symbol::Linkage::External;
            let tls_location = sym.is_thread_local && tls_relocatable;
            let located = !sym.is_thread_local || tls_location;
            write_uleb128(
                &mut self.body,
                match (located, external) {
                    (true, true) => ABBREV_STATIC_VARIABLE,
                    (true, false) => ABBREV_STATIC_VARIABLE_INTERNAL,
                    (false, true) => ABBREV_TLS_VARIABLE,
                    (false, false) => ABBREV_TLS_VARIABLE_INTERNAL,
                },
            );
            self.strp(&sym.name);
            let type_off = self.type_offsets[type_id];
            self.body.extend_from_slice(&type_off.to_le_bytes());
            if located {
                let slot = if tls_location {
                    DwarfRelocWidth::W8
                } else {
                    addr_width
                };
                let push_tls = u64::from(tls_location);
                write_uleb128(&mut self.body, 1 + slot.bytes() as u64 + push_tls);
                self.body.push(if tls_location {
                    DW_OP_CONST8U
                } else {
                    DW_OP_ADDR
                });
                let sym_idx = self.reloc_symbols.len() as u32;
                self.reloc_symbols.push(sym.link_name().to_string());
                self.reloc(
                    slot,
                    if tls_location {
                        DwarfRelocTarget::ThreadLocalSymbol(sym_idx)
                    } else {
                        DwarfRelocTarget::Symbol(sym_idx)
                    },
                    0,
                );
                push_addr_slot(&mut self.body, slot);
                if tls_location {
                    self.body.push(DW_OP_GNU_PUSH_TLS_ADDRESS);
                }
            }
            write_uleb128(&mut self.body, sym.binding.decl_file as u64 + 1);
            write_uleb128(&mut self.body, sym.binding.decl_line as u64);
        }
    }

    /// One subprogram per defined function.
    fn emit_subprograms(&mut self) {
        let (program, build) = (self.program, self.build);
        let addr_width = self.addr_width;
        let own_variables = super::dwarf::variables_by_function(program);
        for (i, &ent_pc) in build.func_ent_pcs.iter().enumerate() {
            let lo = match build.pc_to_native.get(ent_pc).copied() {
                Some(off) if off != usize::MAX => off as u64,
                _ => continue,
            };
            let hi = build.func_code_end(i) as u64;
            let size = hi.saturating_sub(lo);
            if size == 0 {
                continue;
            }
            let link = subprogram_name(build, i);
            let name = program.debug_names.get(link).map_or(link, |s| s.as_str());
            let FnFacts {
                is_variadic,
                external,
                prototyped,
                ret,
            } = self.fn_facts[i];
            let vars: Vec<(&super::super::program::VariableInfo, TypeId)> =
                (own_variables.get(&(ent_pc as u64)).into_iter().flatten())
                    .map(|&k| (&program.variables[k], self.var_types[k]))
                    .collect();
            let has_children = !vars.is_empty() || is_variadic;
            write_uleb128(
                &mut self.body,
                match (has_children, external, ret.is_some()) {
                    (true, true, true) => ABBREV_SUBPROGRAM_WITH_CHILDREN,
                    (true, false, true) => ABBREV_SUBPROGRAM_WITH_CHILDREN_INTERNAL,
                    (false, true, true) => ABBREV_SUBPROGRAM_LEAF,
                    (false, false, true) => ABBREV_SUBPROGRAM_LEAF_INTERNAL,
                    (true, true, false) => ABBREV_SUBPROGRAM_WITH_CHILDREN_VOID,
                    (true, false, false) => ABBREV_SUBPROGRAM_WITH_CHILDREN_INTERNAL_VOID,
                    (false, true, false) => ABBREV_SUBPROGRAM_LEAF_VOID,
                    (false, false, false) => ABBREV_SUBPROGRAM_LEAF_INTERNAL_VOID,
                },
            );
            self.strp(name);
            self.reloc(addr_width, DwarfRelocTarget::Text, lo as i64);
            push_addr_slot(&mut self.body, addr_width);
            self.body.extend_from_slice(&size.to_le_bytes());
            self.body.push(u8::from(prototyped));
            self.body.push(DW_CC_NORMAL);
            if let Some(r) = ret {
                let off = self.type_offsets[r];
                self.body.extend_from_slice(&off.to_le_bytes());
            }
            if !has_children {
                continue;
            }
            // A frame with no pointer: sp plus the prologue's movement, where
            // the frame pointer would stand.
            let sp_base = usize::try_from(lo).ok().and_then(|lo| {
                if self.frame_base_op == DW_OP_REG6 {
                    build
                        .fn_unwind_at(lo)
                        .and_then(|u| u.sp_frame_base())
                        .map(|off| (DW_OP_BREG7, off))
                } else {
                    build
                        .a64_unwind_at(lo)
                        .and_then(|u| u.sp_frame_base())
                        .map(|off| (DW_OP_BREG31, off))
                }
            });
            if let Some((breg, off)) = sp_base {
                let mut expr = alloc::vec![breg];
                write_sleb128(&mut expr, off);
                write_uleb128(&mut self.body, expr.len() as u64);
                self.body.extend_from_slice(&expr);
            } else {
                write_uleb128(&mut self.body, 1);
                self.body.push(self.frame_base_op);
            }
            for &(v, type_id) in &vars {
                let type_off = self.type_offsets[type_id];
                let abbrev = if v.is_parameter {
                    ABBREV_FORMAL_PARAMETER
                } else {
                    ABBREV_VARIABLE
                };
                write_uleb128(&mut self.body, abbrev);
                self.strp(&v.name);
                let offset = frame_offset(build, ent_pc, v.fp_slot);
                let offset = offset.map(|o| o + i64::from(v.slot_offset));
                write_fbreg_location(&mut self.body, offset);
                self.body.extend_from_slice(&type_off.to_le_bytes());
                write_uleb128(&mut self.body, v.decl_file as u64 + 1);
                write_uleb128(&mut self.body, v.decl_line as u64);
            }
            if is_variadic {
                write_uleb128(&mut self.body, ABBREV_UNSPECIFIED_PARAMETERS);
            }
            self.body.push(0);
        }
    }

    /// The CU's children terminator, the unit header (`unit_length` covers
    /// everything after itself) and the relocation of its
    /// `debug_abbrev_offset` against `.debug_abbrev`, which each object's
    /// own table starts at offset 0 of.
    fn finish(mut self) -> (Vec<u8>, Vec<u8>, Vec<DwarfReloc>, Vec<String>) {
        self.body.push(0);
        let unit_length: u32 = (DEBUG_INFO_UNIT_HEADER_SIZE as u32 - 4) + self.body.len() as u32;
        let header = DebugInfoUnitHeader {
            unit_length,
            version: super::DWARF_VERSION,
            debug_abbrev_offset: 0,
            address_size: self.addr_width.bytes() as u8,
        };
        let mut out: Vec<u8> =
            Vec::with_capacity(DEBUG_INFO_UNIT_HEADER_SIZE as usize + self.body.len());
        write_struct(&mut out, &header);
        self.relocs.push(DwarfReloc {
            offset: 6, // unit_length(4) + version(2)
            width: DwarfRelocWidth::W4,
            target: DwarfRelocTarget::DebugAbbrev,
            addend: 0,
        });
        out.extend_from_slice(&self.body);
        (out, self.strs.into_bytes(), self.relocs, self.reloc_symbols)
    }
}

/// Indices in `program.symbols` of the objects with static storage duration
/// this unit defines, in declaration order.
fn static_storage_objects(program: &Program) -> Vec<usize> {
    use crate::c5::symbol::Linkage;
    use crate::c5::token::Token;
    let mut seen: alloc::collections::BTreeSet<&str> = alloc::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (i, sym) in program.symbols.iter().enumerate() {
        if sym.class != Token::Glo as i64
            || !sym.defined_here
            || sym.name.is_empty()
            || sym.is_alias
            || !matches!(sym.linkage, Linkage::External | Linkage::Internal)
        {
            continue;
        }
        if seen.insert(sym.link_name()) {
            out.push(i);
        }
    }
    out
}

fn build_debug_line(
    program: &Program,
    build: &Build,
    breaks: &[u64],
) -> (Vec<u8>, Vec<DwarfReloc>) {
    // File table: DWARF 4 uses 1-based file indices.
    // `standard_opcode_lengths` carries the operand count for each of the
    // 12 DWARF 4 standard opcodes (DW_LNS_copy through DW_LNS_set_isa); the
    // table value matches DWARF 4 Figure 38.
    let prog_header = DebugLineProgramHeader {
        minimum_instruction_length: 1,
        maximum_operations_per_instruction: 1,
        default_is_stmt: 1,
        line_base: LINE_BASE,
        line_range: LINE_RANGE,
        opcode_base: OPCODE_BASE,
        standard_opcode_lengths: [0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 1],
    };
    let mut hdr: Vec<u8> = Vec::new();
    write_struct(&mut hdr, &prog_header);
    hdr.push(0); // include_directories terminator
    push_file_entry(&mut hdr, default_file_name(program));
    let files = dwarf_file_numbers(program);
    for src in program.source_files.iter().filter(|s| *s != "<source>") {
        push_file_entry(&mut hdr, src);
    }
    hdr.push(0); // file_names terminator

    // Program body. Reloc offsets are recorded against the byte position
    // within the final output (`prefix + body`), so the header-prefix
    // length has to be known to convert body-local offsets to section-local
    // ones.
    let header_length: u32 = hdr.len() as u32;
    let prefix_size: u64 = 4 + 2 + 4 + header_length as u64;

    let mut prog: Vec<u8> = Vec::new();
    let mut relocs: Vec<DwarfReloc> = Vec::new();

    let end = build.text.len() as u64;
    let mut starts: Vec<u64> = (breaks.iter().copied()).filter(|&b| b < end).collect();
    starts.push(0);
    starts.sort_unstable();
    starts.dedup();
    for (i, &start) in starts.iter().enumerate() {
        let stop = starts.get(i + 1).copied().unwrap_or(end);
        let width = DwarfRelocWidth::addr(build.elf_class);
        write_set_address_reloc(&mut prog, &mut relocs, prefix_size, start as i64, width);
        let mut state = LineState::new(start);
        write_line_rows(&mut prog, build, &files, 0, &mut state, start..stop);
        state.end_sequence(&mut prog, stop);
    }

    let unit_length: u32 =
        (DEBUG_LINE_UNIT_HEADER_SIZE as u32 - 4) + hdr.len() as u32 + prog.len() as u32;
    let header = DebugLineUnitHeader {
        unit_length,
        version: super::DWARF_VERSION,
        header_length,
    };
    let mut out: Vec<u8> =
        Vec::with_capacity(DEBUG_LINE_UNIT_HEADER_SIZE as usize + hdr.len() + prog.len());
    write_struct(&mut out, &header);
    out.extend_from_slice(&hdr);
    out.extend_from_slice(&prog);

    (out, relocs)
}

fn default_file_name(program: &Program) -> &str {
    if program.source_path.is_empty() {
        "<unknown>"
    } else {
        program.source_path.as_str()
    }
}

fn write_set_address_reloc(
    prog: &mut Vec<u8>,
    relocs: &mut Vec<DwarfReloc>,
    prefix_size: u64,
    addend: i64,
    addr_width: DwarfRelocWidth,
) {
    prog.push(0);
    write_uleb128(prog, 1 + addr_width.bytes() as u64);
    prog.push(DW_LNE_SET_ADDRESS);
    let addr_pos_in_prog = prog.len() as u64;
    push_addr_slot(prog, addr_width);
    relocs.push(DwarfReloc {
        offset: prefix_size + addr_pos_in_prog,
        width: addr_width,
        target: DwarfRelocTarget::Text,
        addend,
    });
}

/// The unit's `.debug_str`: each distinct string stored once.
pub(crate) struct StrPool {
    bytes: Vec<u8>,
    offsets: BTreeMap<String, u32>,
}

impl StrPool {
    pub(crate) fn new() -> Self {
        let mut pool = StrPool {
            bytes: Vec::new(),
            offsets: BTreeMap::new(),
        };
        pool.intern("");
        pool
    }

    /// Offset of `s` in the pool, appending it when it is new.
    pub(crate) fn intern(&mut self, s: &str) -> u32 {
        if let Some(&off) = self.offsets.get(s) {
            return off;
        }
        let off = self.bytes.len() as u32;
        self.bytes.extend_from_slice(s.as_bytes());
        self.bytes.push(0);
        self.offsets.insert(String::from(s), off);
        off
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Append a `DW_FORM_strp` slot naming `s`.
fn push_strp(out: &mut Vec<u8>, relocs: &mut Vec<DwarfReloc>, strs: &mut StrPool, s: &str) {
    relocs.push(DwarfReloc {
        offset: DEBUG_INFO_UNIT_HEADER_SIZE + out.len() as u64,
        width: DwarfRelocWidth::W4,
        target: DwarfRelocTarget::DebugStr,
        addend: strs.intern(s) as i64,
    });
    out.extend_from_slice(&[0u8; 4]);
}

/// Index of a type DIE within the per-unit catalog.
type TypeId = usize;

/// One type DIE in a form independent of emission order: every `DW_AT_type`
/// reference is a [`TypeId`] the layout pass turns into a CU-relative
/// offset, so a member can name a type whose DIE is written later in the
/// unit.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum TypeNode {
    /// C99 scalar, keyed by the leaf tag with its unsigned marker.
    Base(i64),
    /// `DW_TAG_pointer_type`, with an optional `DW_AT_address_class`.
    Pointer {
        inner: Option<TypeId>,
        addr_class: Option<u32>,
    },
    /// Struct / union whose definition this unit has.
    Aggregate(usize),
    /// Struct / union the unit only forward-declares (C99 6.7.2.3).
    Declaration(usize),
    /// `DW_TAG_array_type`, one `DW_TAG_subrange_type` child per dimension,
    /// outermost first.
    Array { elem: TypeId, dims: Vec<i64> },
    /// `DW_TAG_subroutine_type` -- the pointee of a function pointer.
    Subroutine {
        ret: Option<TypeId>,
        params: Vec<TypeId>,
        variadic: bool,
        prototyped: bool,
    },
    /// `DW_TAG_typedef` (DWARF 4 5.3): the name a declaration spelled the
    /// type with.
    Typedef { name: String, inner: Option<TypeId> },
    /// `DW_TAG_const_type` / `_volatile_type` / `_restrict_type` (DWARF 4
    /// 5.2).
    Qualified { qual: Qual, inner: Option<TypeId> },
    /// `DW_TAG_unspecified_type` (DWARF 4 5.2): a type this emitter cannot
    /// describe.
    Unspecified,
}

/// A C99 6.7.3 type qualifier, which DWARF describes with a wrapper DIE
/// rather than an attribute.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Qual {
    Const,
    Volatile,
    Restrict,
}

/// The qualifiers applying at one derivation level.
#[derive(Clone, Copy, Default)]
struct Quals {
    constant: bool,
    volatile: bool,
    restrict: bool,
}

/// A declaration's spelling resolved for the type catalog: the symbol of
/// the typedef its base type is named through and the qualifiers at each
/// of the two levels the declaration distinguishes.
#[derive(Clone, Copy, Default)]
struct Spelled {
    typedef: Option<u32>,
    base: Quals,
    outer: Quals,
    addr_space: Option<(u32, u8)>,
}

impl Spelled {
    /// `volatile` rides the type tag rather than [`DeclSpelling`], and its
    /// level at the object's depth answers the same base-vs-object
    /// question the two `const` carriers do (C99 6.7.5.1p1).
    fn of(tag: i64, spelling: DeclSpelling, typedef: Option<u32>) -> Self {
        use crate::c5::compiler::types::{
            dwarf_segment_address_space, is_volatile_object_ty, is_volatile_ty,
        };
        let volatile_object = is_volatile_object_ty(tag);
        let volatile_base = is_volatile_ty(tag) && !volatile_object;
        let addr_space = if spelling.addr_space != 0 {
            Some((spelling.addr_space, spelling.addr_space_level))
        } else {
            dwarf_segment_address_space(tag)
        };
        Spelled {
            typedef,
            base: Quals {
                constant: spelling.base_const,
                volatile: volatile_base,
                restrict: spelling.base_restrict,
            },
            outer: Quals {
                constant: spelling.outer_const,
                volatile: volatile_object,
                restrict: spelling.outer_restrict,
            },
            addr_space,
        }
    }
}

/// One DIE (with its children) as bytes, plus the byte offsets of its
/// `DW_FORM_ref4` slots and the type each names.
struct DieBuf {
    bytes: Vec<u8>,
    refs: Vec<(usize, TypeId)>,
    strs: Vec<(usize, u32)>,
}

impl DieBuf {
    fn new() -> Self {
        DieBuf {
            bytes: Vec::new(),
            refs: Vec::new(),
            strs: Vec::new(),
        }
    }

    /// Reserve a `DW_FORM_ref4` slot naming `id`.
    fn push_ref(&mut self, id: TypeId) {
        self.refs.push((self.bytes.len(), id));
        self.bytes.extend_from_slice(&[0u8; 4]);
    }

    /// Reserve a `DW_FORM_strp` slot naming `s`.
    fn push_str(&mut self, strs: &mut StrPool, s: &str) {
        self.strs.push((self.bytes.len(), strs.intern(s)));
        self.bytes.extend_from_slice(&[0u8; 4]);
    }
}

/// Interned type DIEs for one compilation unit.
struct TypeCatalog<'a> {
    structs: &'a [StructDef],
    symbols: &'a [crate::c5::symbol::Symbol],
    target: super::Target,
    addr_bytes: u8,
    nodes: Vec<TypeNode>,
    index: BTreeMap<TypeNode, TypeId>,
    pending: Vec<usize>,
    /// The typedefs whose own type is being described.
    open_typedefs: alloc::collections::BTreeSet<u32>,
}

impl<'a> TypeCatalog<'a> {
    fn new(
        structs: &'a [StructDef],
        symbols: &'a [crate::c5::symbol::Symbol],
        target: super::Target,
        addr_bytes: u8,
    ) -> Self {
        TypeCatalog {
            structs,
            symbols,
            target,
            addr_bytes,
            nodes: Vec::new(),
            index: BTreeMap::new(),
            pending: Vec::new(),
            open_typedefs: alloc::collections::BTreeSet::new(),
        }
    }

    fn len(&self) -> usize {
        self.nodes.len()
    }

    fn node(&self, id: TypeId) -> &TypeNode {
        &self.nodes[id]
    }

    fn intern(&mut self, node: TypeNode) -> TypeId {
        if let Some(&id) = self.index.get(&node) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(node.clone());
        self.index.insert(node, id);
        id
    }

    fn unspecified(&mut self) -> TypeId {
        self.intern(TypeNode::Unspecified)
    }

    fn pointer_chain(&mut self, base: TypeId, depth: u8) -> TypeId {
        let mut cur = base;
        for _ in 0..depth {
            cur = self.intern(TypeNode::Pointer {
                inner: Some(cur),
                addr_class: None,
            });
        }
        cur
    }

    /// Walk the members of every aggregate interned so far, which interns
    /// the types they reach.
    fn drain(&mut self) {
        while let Some(id) = self.pending.pop() {
            let structs = self.structs;
            let Some(sd) = structs.get(id) else { continue };
            for m in member_plan(structs, sd) {
                match m {
                    MemberPlan::Field(i) => {
                        self.of_field(&sd.fields[i]);
                    }
                    MemberPlan::Anonymous { id, .. } => {
                        self.of_aggregate(id);
                    }
                }
            }
        }
    }

    /// The DIE for the key's base type, before the declarator's pointer
    /// levels.
    fn of_key_base(&mut self, key: TypeKey) -> Option<TypeId> {
        match key {
            TypeKey::Scalar { leaf, .. } => {
                if crate::c5::compiler::types::is_void_ty(leaf) {
                    return None;
                }
                Some(
                    match base_key_for_leaf(leaf, self.target, self.addr_bytes) {
                        Some(_) => self.intern(TypeNode::Base(leaf)),
                        None => self.unspecified(),
                    },
                )
            }
            TypeKey::Aggregate { id, .. } => Some(self.of_aggregate(id)),
        }
    }

    /// Wrap `inner` in one `DW_TAG_*_type` DIE per qualifier present, in a
    /// fixed order, as C99 6.7.3 gives the order no significance.
    fn qualify(&mut self, inner: Option<TypeId>, q: Quals) -> Option<TypeId> {
        let mut cur = inner;
        for (present, qual) in [
            (q.volatile, Qual::Volatile),
            (q.restrict, Qual::Restrict),
            (q.constant, Qual::Const),
        ] {
            if present {
                cur = Some(self.intern(TypeNode::Qualified { qual, inner: cur }));
            }
        }
        cur
    }

    /// The DIE for a declared type: the base as spelled, then the
    /// declarator's pointer levels, then the qualifiers on the object
    /// itself.
    fn of_key_spelled(&mut self, key: TypeKey, sp: Spelled) -> TypeId {
        self.spelled(key, sp).unwrap_or_else(|| self.unspecified())
    }

    /// As [`Self::of_key_spelled`], `None` for `void`. A typedef stands
    /// for the pointer levels of its own type (`typedef struct s *sp`),
    /// so only the levels past those are the declarator's.
    fn spelled(&mut self, key: TypeKey, sp: Spelled) -> Option<TypeId> {
        let aliased = sp.typedef.and_then(|i| {
            let own = decompose_pointer_chain(self.symbols[i as usize].type_)?.depth();
            key.depth().checked_sub(own).map(|levels| (i, levels))
        });
        let (mut cur, levels) = match aliased {
            Some((i, levels)) => (Some(self.of_typedef(i)), levels),
            None => (self.of_key_base(key), key.depth()),
        };
        let base_depth = key.depth() - levels;
        cur = self.qualify(cur, sp.base);
        for i in 0..levels {
            let pointee_depth = base_depth + i;
            let addr_class = sp
                .addr_space
                .and_then(|(n, lvl)| (lvl == pointee_depth).then_some(n));
            cur = Some(self.intern(TypeNode::Pointer {
                inner: cur,
                addr_class,
            }));
        }
        self.qualify(cur, sp.outer)
    }

    /// The DIE of the typedef at symbol `i` over the type its own
    /// declaration gives it (C99 6.7.7p3). A typedef reached again while
    /// its own type is described names no type.
    fn of_typedef(&mut self, i: u32) -> TypeId {
        let symbols = self.symbols;
        let sym = &symbols[i as usize];
        let inner = if self.open_typedefs.insert(i) {
            let inner = self.typedef_type(sym);
            self.open_typedefs.remove(&i);
            inner
        } else {
            None
        };
        self.intern(TypeNode::Typedef {
            name: sym.name.clone(),
            inner,
        })
    }

    fn typedef_type(&mut self, sym: &'a crate::c5::symbol::Symbol) -> Option<TypeId> {
        let spelling = sym.binding.decl_spelling;
        if sym.is_function_type || sym.fn_ptr_indirection >= 1 {
            let indirection = sym.fn_ptr_indirection.max(1);
            let params = sym.params();
            let (variadic, prototyped) = (sym.is_variadic(), sym.prototyped());
            let fn_ptr = self.of_function_pointer(
                sym.type_,
                indirection,
                params,
                variadic,
                prototyped,
                spelling,
            );
            // A function type is the pointer's referent (`typedef int F(int)`).
            return match (sym.is_function_type, &self.nodes[fn_ptr]) {
                (true, TypeNode::Pointer { inner, .. }) => *inner,
                _ => Some(fn_ptr),
            };
        }
        let key = decompose_pointer_chain(sym.type_)?;
        let sp = Spelled::of(sym.type_, spelling, self.typedef_index(spelling));
        self.spelled(key, sp)
    }

    fn of_tag(&mut self, tag: i64) -> TypeId {
        match decompose_pointer_chain(tag) {
            Some(key) => {
                let sp = Spelled {
                    addr_space: crate::c5::compiler::types::dwarf_segment_address_space(tag),
                    ..Spelled::default()
                };
                self.of_key_spelled(key, sp)
            }
            None => self.unspecified(),
        }
    }

    /// The symbol of the typedef `spelling` names, unless it is an array
    /// type: an array typedef names the array rather than its element, and
    /// the declaration cannot say which of the two the dimensions on it
    /// came from.
    fn typedef_index(&self, spelling: DeclSpelling) -> Option<u32> {
        let i = spelling.typedef?;
        let sym = self.symbols.get(i as usize)?;
        (sym.array_size == 0 && !sym.name.is_empty()).then_some(i)
    }

    /// The declared type of an object or member: its tag decomposed, then
    /// `spelling` and the tag's own volatile markers applied.
    fn of_declared(&mut self, tag: i64, spelling: DeclSpelling) -> TypeId {
        let Some(key) = decompose_pointer_chain(tag) else {
            return self.unspecified();
        };
        let sp = Spelled::of(tag, spelling, self.typedef_index(spelling));
        self.of_key_spelled(key, sp)
    }

    fn of_aggregate(&mut self, id: usize) -> TypeId {
        let structs = self.structs;
        let Some(sd) = structs.get(id) else {
            return self.unspecified();
        };
        if sd.is_array && sd.fields.len() == 1 {
            let f = &sd.fields[0];
            let elem = self.of_tag(f.ty);
            let dims = array_dims(f.array_size, &f.array_dims);
            return self.intern(TypeNode::Array { elem, dims });
        }
        if !sd.is_complete {
            return self.intern(TypeNode::Declaration(id));
        }
        let node = TypeNode::Aggregate(id);
        let fresh = !self.index.contains_key(&node);
        let tid = self.intern(node);
        if fresh {
            self.pending.push(id);
        }
        tid
    }

    /// The type of an aggregate member: a function pointer resolves through
    /// its own `DW_TAG_subroutine_type`, an array member through a
    /// `DW_TAG_array_type` over the element type.
    fn of_field(&mut self, f: &StructField) -> TypeId {
        let base = if f.fn_ptr_indirection >= 1 {
            self.of_function_pointer(
                f.ty,
                f.fn_ptr_indirection,
                &f.fn_type.params.types,
                f.fn_type.params.variadic,
                f.fn_type.params.prototyped,
                f.decl_spelling,
            )
        } else {
            self.of_declared(f.ty, f.decl_spelling)
        };
        let dims = array_dims(f.array_size, &f.array_dims);
        if dims.is_empty() {
            base
        } else {
            self.intern(TypeNode::Array { elem: base, dims })
        }
    }

    /// The type of an object with static storage duration.
    fn of_symbol(&mut self, sym: &crate::c5::symbol::Symbol) -> TypeId {
        let base = if sym.fn_ptr_indirection >= 1 {
            self.of_function_pointer(
                sym.type_,
                sym.fn_ptr_indirection,
                sym.params(),
                sym.is_variadic(),
                sym.prototyped(),
                sym.binding.decl_spelling,
            )
        } else {
            self.of_declared(sym.type_, sym.binding.decl_spelling)
        };
        let dims = array_dims(sym.array_size, &sym.array_dims);
        if dims.is_empty() {
            base
        } else {
            self.intern(TypeNode::Array { elem: base, dims })
        }
    }

    /// The return type of a function definition, from the `Token::Fun`
    /// symbol's `type_`.
    fn of_return(&mut self, tag: i64, spelling: DeclSpelling) -> Option<TypeId> {
        match decompose_pointer_chain(tag) {
            Some(k) if k.is_void_value() => None,
            Some(_) => Some(self.of_declared(tag, spelling)),
            None => Some(self.unspecified()),
        }
    }

    /// The type of a local or parameter.
    fn of_variable(&mut self, v: &super::super::program::VariableInfo) -> TypeId {
        let base = if v.fn_ptr_indirection >= 1 {
            self.of_function_pointer(
                v.type_tag,
                v.fn_ptr_indirection,
                &v.params,
                v.is_variadic,
                v.prototyped,
                v.decl_spelling,
            )
        } else {
            self.of_declared(v.type_tag, v.decl_spelling)
        };
        if v.is_parameter {
            return base;
        }
        let dims = array_dims(v.array_size, &v.array_dims);
        if dims.is_empty() {
            base
        } else {
            self.intern(TypeNode::Array { elem: base, dims })
        }
    }

    /// A function pointer.
    fn of_function_pointer(
        &mut self,
        tag: i64,
        indirection: i64,
        param_tags: &[i64],
        variadic: bool,
        prototyped: bool,
        spelling: DeclSpelling,
    ) -> TypeId {
        let depth = indirection.clamp(0, 32) as u8;
        let Some(key) = decompose_pointer_chain(tag) else {
            return self.unspecified();
        };
        // The base type's qualifiers qualify what it names: the typedef,
        // or the return type's base (`const char *(*f)(void)`).
        let base = Quals {
            constant: spelling.base_const,
            volatile: false,
            restrict: spelling.base_restrict,
        };
        // A typedef of the function type (`F *f`) or of the function
        // pointer the object is or points to (`fn_t f`, `fn_t *pf`) carries
        // the function; otherwise the declarator derives it and the typedef
        // names the return type's base (`T *(*f)(void)`, `fn_t (*g)(void)`).
        let alias = self.typedef_index(spelling);
        let carried = alias.and_then(|i| {
            let s = &self.symbols[i as usize];
            if s.is_function_type {
                return Some(depth);
            }
            let own = decompose_pointer_chain(s.type_)?.depth();
            let levels = i64::from(depth) - s.fn_ptr_indirection;
            (s.fn_ptr_indirection >= 1 && levels >= 0)
                .then_some(levels)
                .filter(|&l| i64::from(key.depth()) - i64::from(own) == l)
                .map(|l| l as u8)
        });
        let cur = match (alias, carried) {
            (Some(i), Some(levels)) => {
                let named = self.of_typedef(i);
                let named = self.qualify(Some(named), base).unwrap_or(named);
                Some(self.pointer_chain(named, levels))
            }
            _ => {
                let sp = Spelled {
                    typedef: alias,
                    base,
                    outer: Quals::default(),
                    addr_space: if spelling.addr_space != 0 {
                        Some((spelling.addr_space, spelling.addr_space_level))
                    } else {
                        crate::c5::compiler::types::dwarf_segment_address_space(tag)
                    },
                };
                let ret = match key.peel(depth) {
                    None => Some(self.unspecified()),
                    Some(k) => self.spelled(k, sp),
                };
                // A type without a prototype has no parameter types (C99
                // 6.7.5.3p14).
                let params: Vec<TypeId> = (param_tags.iter().copied())
                    .filter(|&p| prototyped && !crate::c5::compiler::types::is_void_ty(p))
                    .map(|p| self.of_tag(p))
                    .collect();
                let fn_ty = self.intern(TypeNode::Subroutine {
                    ret,
                    params,
                    variadic,
                    prototyped,
                });
                Some(self.pointer_chain(fn_ty, depth))
            }
        };
        let outer = Quals {
            constant: spelling.outer_const,
            volatile: crate::c5::compiler::types::is_volatile_object_ty(tag),
            restrict: spelling.outer_restrict,
        };
        self.qualify(cur, outer)
            .unwrap_or_else(|| self.unspecified())
    }
}

/// One child of an aggregate's DIE.
enum MemberPlan {
    /// Index into `StructDef::fields`.
    Field(usize),
    /// Registry id of the anonymous aggregate and its byte offset in the
    /// enclosing one.
    Anonymous { id: usize, offset: usize },
}

/// The anonymous aggregate whose promotion produced `f`, or `None` for a
/// field the source declared directly.
fn anon_group_of(structs: &[StructDef], f: &StructField) -> Option<usize> {
    match (f.anon_union_group as usize, f.anon_struct_group as usize) {
        (0, 0) => None,
        (0, s) => Some(s - 1),
        (u, 0) => Some(u - 1),
        (u, s) => {
            let union_within_struct = structs
                .get(s - 1)
                .is_some_and(|sd| sd.fields.iter().any(|g| g.anon_union_group as usize == u));
            Some(if union_within_struct { s - 1 } else { u - 1 })
        }
    }
}

/// The children of `sd`'s DIE in declaration order.
fn member_plan(structs: &[StructDef], sd: &StructDef) -> Vec<MemberPlan> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < sd.fields.len() {
        if let Some(id) = anon_group_of(structs, &sd.fields[i])
            && let Some(inner) = structs.get(id)
            && let Some(offset) = anon_run_offset(sd, i, inner)
        {
            out.push(MemberPlan::Anonymous { id, offset });
            i += inner.fields.len();
            continue;
        }
        out.push(MemberPlan::Field(i));
        i += 1;
    }
    out
}

/// The offset `inner`'s promoted members sit at in `sd`, when
/// `sd.fields[at..]` reproduces `inner.fields` member for member at a
/// constant displacement. A bit-field is compared by the bit it starts at:
/// a packed aggregate records it against its own first byte, the
/// anonymous member against its storage unit's.
fn anon_run_offset(sd: &StructDef, at: usize, inner: &StructDef) -> Option<usize> {
    let n = inner.fields.len();
    if n == 0 || at + n > sd.fields.len() {
        return None;
    }
    let bit = |f: &StructField| f.offset * 8 + f.bit_offset as usize;
    let base_bits = bit(&sd.fields[at]).checked_sub(bit(&inner.fields[0]))?;
    if base_bits % 8 != 0 {
        return None;
    }
    let base = base_bits / 8;
    let placed = sd.fields[at..at + n]
        .iter()
        .zip(inner.fields.iter())
        .all(|(o, i)| {
            o.name == i.name && bit(o) == base_bits + bit(i) && o.bit_width == i.bit_width
        });
    placed.then_some(base)
}

/// The dimension list of an array declarator, outermost first, empty when
/// the declarator is not an array.
fn array_dims(count: i64, dims: &[i64]) -> Vec<i64> {
    if count == 0 {
        return Vec::new();
    }
    if count < 0 {
        return alloc::vec![-1];
    }
    // `dims` also carries shapes whose entries are not a plain dimension
    // list (the redundant-paren form prepends a sentinel), so it is used
    // only when it accounts for the recorded element count.
    if !dims.is_empty()
        && dims.iter().all(|&d| d > 0)
        && dims.iter().try_fold(1i64, |acc, &d| acc.checked_mul(d)) == Some(count)
    {
        return dims.to_vec();
    }
    alloc::vec![count]
}

/// Write one type DIE, with its children, into a fresh buffer.
fn build_type_die(catalog: &mut TypeCatalog, node: &TypeNode, strs: &mut StrPool) -> DieBuf {
    let mut die = DieBuf::new();
    match node {
        TypeNode::Base(leaf) => {
            let Some(base) = base_key_for_leaf(*leaf, catalog.target, catalog.addr_bytes) else {
                write_uleb128(&mut die.bytes, ABBREV_UNSPECIFIED_TYPE);
                return die;
            };
            write_uleb128(&mut die.bytes, ABBREV_BASE_TYPE);
            die.push_str(strs, base.name);
            die.bytes.push(base.byte_size);
            die.bytes.push(base.encoding);
        }
        TypeNode::Pointer {
            inner: None,
            addr_class: None,
        } => {
            write_uleb128(&mut die.bytes, ABBREV_POINTER_TYPE_VOID);
            die.bytes.push(catalog.addr_bytes);
        }
        TypeNode::Pointer {
            inner: None,
            addr_class: Some(class),
        } => {
            write_uleb128(&mut die.bytes, ABBREV_POINTER_TYPE_VOID_ADDR_CLASS);
            die.bytes.push(catalog.addr_bytes);
            write_uleb128(&mut die.bytes, u64::from(*class));
        }
        TypeNode::Pointer {
            inner: Some(inner),
            addr_class: None,
        } => {
            write_uleb128(&mut die.bytes, ABBREV_POINTER_TYPE);
            die.bytes.push(catalog.addr_bytes);
            die.push_ref(*inner);
        }
        TypeNode::Pointer {
            inner: Some(inner),
            addr_class: Some(class),
        } => {
            write_uleb128(&mut die.bytes, ABBREV_POINTER_TYPE_ADDR_CLASS);
            die.bytes.push(catalog.addr_bytes);
            write_uleb128(&mut die.bytes, u64::from(*class));
            die.push_ref(*inner);
        }
        TypeNode::Declaration(id) => {
            let structs = catalog.structs;
            let abbrev = match structs.get(*id) {
                Some(s) if s.is_enum => ABBREV_ENUMERATION_TYPE_DECL,
                Some(s) if s.is_union => ABBREV_UNION_TYPE_DECL,
                _ => ABBREV_STRUCTURE_TYPE_DECL,
            };
            write_uleb128(&mut die.bytes, abbrev);
            die.push_str(strs, structs.get(*id).map_or("", |s| &s.name));
        }
        TypeNode::Aggregate(id) => {
            let structs = catalog.structs;
            let Some(sd) = structs.get(*id) else {
                write_uleb128(&mut die.bytes, ABBREV_UNSPECIFIED_TYPE);
                return die;
            };
            let abbrev = match (sd.is_union, sd.is_anonymous) {
                (false, false) => ABBREV_STRUCTURE_TYPE,
                (true, false) => ABBREV_UNION_TYPE,
                (false, true) => ABBREV_STRUCTURE_TYPE_ANON,
                (true, true) => ABBREV_UNION_TYPE_ANON,
            };
            write_uleb128(&mut die.bytes, abbrev);
            if !sd.is_anonymous {
                die.push_str(strs, &sd.name);
            }
            write_uleb128(&mut die.bytes, sd.size as u64);
            for m in member_plan(structs, sd) {
                let i = match m {
                    MemberPlan::Field(i) => i,
                    MemberPlan::Anonymous { id, offset } => {
                        let anon_type = catalog.of_aggregate(id);
                        write_uleb128(&mut die.bytes, ABBREV_MEMBER_ANON);
                        die.push_ref(anon_type);
                        write_uleb128(&mut die.bytes, offset as u64);
                        continue;
                    }
                };
                let f = &sd.fields[i];
                let field_type = catalog.of_field(f);
                if f.bit_width > 0 {
                    let data_bit_offset = (f.offset as u64) * 8 + f.bit_offset as u64;
                    write_uleb128(&mut die.bytes, ABBREV_BITFIELD_MEMBER);
                    die.push_str(strs, &f.name);
                    die.push_ref(field_type);
                    write_uleb128(&mut die.bytes, data_bit_offset);
                    write_uleb128(&mut die.bytes, f.bit_width as u64);
                } else {
                    write_uleb128(&mut die.bytes, ABBREV_MEMBER);
                    die.push_str(strs, &f.name);
                    die.push_ref(field_type);
                    write_uleb128(&mut die.bytes, f.offset as u64);
                }
            }
            die.bytes.push(0);
        }
        TypeNode::Array { elem, dims } => {
            write_uleb128(&mut die.bytes, ABBREV_ARRAY_TYPE);
            die.push_ref(*elem);
            for &d in dims {
                if d > 0 {
                    write_uleb128(&mut die.bytes, ABBREV_SUBRANGE_TYPE);
                    write_uleb128(&mut die.bytes, (d as u64) - 1);
                } else {
                    write_uleb128(&mut die.bytes, ABBREV_SUBRANGE_TYPE_OPEN);
                }
            }
            die.bytes.push(0);
        }
        TypeNode::Subroutine {
            ret,
            params,
            variadic,
            prototyped,
        } => {
            let childless = *prototyped && params.is_empty() && !*variadic;
            let abbrev = match (ret.is_some(), *prototyped, childless) {
                (true, true, false) => ABBREV_SUBROUTINE_TYPE,
                (false, true, false) => ABBREV_SUBROUTINE_TYPE_VOID,
                (true, true, true) => ABBREV_SUBROUTINE_TYPE_NO_PARAMS,
                (false, true, true) => ABBREV_SUBROUTINE_TYPE_VOID_NO_PARAMS,
                (true, false, _) => ABBREV_SUBROUTINE_TYPE_UNPROTOTYPED,
                (false, false, _) => ABBREV_SUBROUTINE_TYPE_VOID_UNPROTOTYPED,
            };
            write_uleb128(&mut die.bytes, abbrev);
            if *prototyped {
                die.bytes.push(1);
            }
            if let Some(r) = ret {
                die.push_ref(*r);
            }
            if !childless {
                for p in params {
                    write_uleb128(&mut die.bytes, ABBREV_FORMAL_PARAMETER_TYPE);
                    die.push_ref(*p);
                }
                if *variadic || !*prototyped {
                    write_uleb128(&mut die.bytes, ABBREV_UNSPECIFIED_PARAMETERS);
                }
                die.bytes.push(0);
            }
        }
        TypeNode::Typedef { name, inner } => {
            let abbrev = match inner {
                Some(_) => ABBREV_TYPEDEF,
                None => ABBREV_TYPEDEF_VOID,
            };
            write_uleb128(&mut die.bytes, abbrev);
            die.push_str(strs, name);
            if let Some(id) = inner {
                die.push_ref(*id);
            }
        }
        TypeNode::Qualified { qual, inner } => {
            let abbrev = match (qual, inner.is_some()) {
                (Qual::Const, true) => ABBREV_CONST_TYPE,
                (Qual::Const, false) => ABBREV_CONST_TYPE_VOID,
                (Qual::Volatile, true) => ABBREV_VOLATILE_TYPE,
                (Qual::Volatile, false) => ABBREV_VOLATILE_TYPE_VOID,
                (Qual::Restrict, true) => ABBREV_RESTRICT_TYPE,
                (Qual::Restrict, false) => ABBREV_RESTRICT_TYPE_VOID,
            };
            write_uleb128(&mut die.bytes, abbrev);
            if let Some(id) = inner {
                die.push_ref(*id);
            }
        }
        TypeNode::Unspecified => write_uleb128(&mut die.bytes, ABBREV_UNSPECIFIED_TYPE),
    }
    die
}

/// A type-catalog key: either a scalar leaf with pointer depth, or a
/// struct/union with id + pointer depth.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TypeKey {
    Scalar { leaf: i64, depth: u8 },
    Aggregate { id: usize, depth: u8 },
}

impl TypeKey {
    /// The declarator's pointer level count.
    fn depth(self) -> u8 {
        match self {
            TypeKey::Scalar { depth, .. } | TypeKey::Aggregate { depth, .. } => depth,
        }
    }

    /// The same type with `n` pointer levels removed, or `None` when it
    /// does not have that many.
    fn peel(self, n: u8) -> Option<TypeKey> {
        match self {
            TypeKey::Scalar { leaf, depth } => depth
                .checked_sub(n)
                .map(|depth| TypeKey::Scalar { leaf, depth }),
            TypeKey::Aggregate { id, depth } => depth
                .checked_sub(n)
                .map(|depth| TypeKey::Aggregate { id, depth }),
        }
    }

    /// True for the scalar `void` value type, which DWARF describes by the
    /// absence of a `DW_AT_type` rather than by a DIE.
    fn is_void_value(self) -> bool {
        matches!(self, TypeKey::Scalar { leaf, depth: 0 }
            if crate::c5::compiler::types::is_void_ty(leaf))
    }
}

/// Split a c5 type tag into its catalog key.
fn decompose_pointer_chain(type_tag: i64) -> Option<TypeKey> {
    use crate::c5::compiler::types::{Derivation, derivation_of, with_identity_markers_of};
    let (from, depth) = derivation_of(type_tag)?;
    let depth = depth as u8;
    let leaf = match from {
        Derivation::Struct(id) => return Some(TypeKey::Aggregate { id, depth }),
        Derivation::Scalar(leaf) => leaf,
    };
    // The signedness, plain-char and void markers ride the leaf so the
    // three character types get distinct DIEs and `void *` stays
    // distinguishable from `unsigned char *`.
    let leaf = with_identity_markers_of(leaf, type_tag);
    Some(TypeKey::Scalar { leaf, depth })
}

/// Wide-format string for callers needing a writable view of `source_path`.
#[allow(dead_code)]
pub(crate) fn source_path_or_default(p: &Program) -> String {
    if p.source_path.is_empty() {
        String::from("<unknown>")
    } else {
        p.source_path.clone()
    }
}

#[cfg(test)]
mod abbrev_golden {
    /// Byte-stability lock for the ET_REL `.debug_abbrev` table.
    #[test]
    fn build_debug_abbrev_is_byte_stable() {
        let hex: alloc::string::String = super::build_debug_abbrev()
            .iter()
            .map(|b| alloc::format!("{b:02x}"))
            .collect();
        assert_eq!(
            hex,
            "011101250e130b030e1b0e1101120710170000022e00030e110112073f19270c360b\
             49130000032e01030e110112073f19270c360b4913401800001e2e00030e11011207\
             270c360b491300001f2e01030e11011207270c360b491340180000040500030e0218\
             49133a0f3b0f0000053400030e021849133a0f3b0f0000062400030e0b0b3e0b0000\
             070f000b0b49130000081301030e0b0f0000091701030e0b0f00000a0d00030e4913\
             380f00001d0d004913380f00000b0d00030e49136b0f0d0f00000c180000000d0101\
             491300000e21002f0f00000f0401030e0b0b00002e04010b0b0000102800030e1c0d\
             00001113010b0f00001217010b0f0000131300030e3c190000141700030e3c190000\
             330400030e3c190000151501270c49130000161501270c00002f1501491300003015\
             010000311500270c49130000321500270c0000170500491300001821000000190f00\
             0b0b00001a3b0000001b3400030e49133f1902183a0f3b0f00001c3400030e491302\
             183a0f3b0f0000203400030e49133f193a0f3b0f0000213400030e49133a0f3b0f00\
             00222e00030e110112073f19270c360b0000232e01030e110112073f19270c360b40\
             180000242e00030e11011207270c360b0000252e01030e11011207270c360b401800\
             00261600030e49130000271600030e00002826004913000029260000002a35004913\
             00002b350000002c3700491300002d37000000340f000b0b330f49130000350f000b\
             0b330f0000361101250e130b030e1b0e1017000000"
        );
    }
}

#[cfg(test)]
mod str_pool {
    use super::*;

    /// A fresh pool holds the empty string at offset 0, so a consumer
    /// reading a zeroed `DW_FORM_strp` slot gets a name.
    #[test]
    fn empty_string_sits_at_offset_zero() {
        let mut pool = StrPool::new();
        assert_eq!(pool.intern(""), 0);
        assert_eq!(pool.into_bytes(), alloc::vec![0u8]);
    }

    /// Offsets run past each string's terminator, and a repeat of a string
    /// already in the pool returns the first copy's offset.
    #[test]
    fn offsets_advance_and_repeats_share_one_copy() {
        let mut pool = StrPool::new();
        let a = pool.intern("int");
        let b = pool.intern("main");
        assert_eq!((a, b), (1, 5));
        assert_eq!(pool.intern("int"), a);
        assert_eq!(pool.intern("main"), b);
        assert_eq!(pool.intern(""), 0);
        let bytes = pool.into_bytes();
        assert_eq!(bytes, b"\0int\0main\0");
        assert_eq!(bytes.len(), 10);
    }

    /// A string that is another's suffix keeps its own copy: the pool
    /// dedupes on content, and suffix sharing is the linker's to do.
    #[test]
    fn suffix_of_another_string_gets_its_own_entry() {
        let mut pool = StrPool::new();
        let long = pool.intern("counter");
        let short = pool.intern("counter"[3..].as_ref());
        assert_ne!(long, short);
        assert_eq!(pool.into_bytes(), b"\0counter\0nter\0");
    }

    /// Every name in a unit's `.debug_info` is a 4-byte slot bound to the
    /// pool by a reloc whose addend is the string's offset.
    #[test]
    fn strp_slot_is_four_zero_bytes_plus_a_reloc() {
        let mut out: Vec<u8> = alloc::vec![0xaa];
        let mut relocs: Vec<DwarfReloc> = Vec::new();
        let mut pool = StrPool::new();
        push_strp(&mut out, &mut relocs, &mut pool, "argv");
        push_strp(&mut out, &mut relocs, &mut pool, "argv");
        assert_eq!(out, alloc::vec![0xaa, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(relocs.len(), 2);
        assert_eq!(relocs[0].addend, relocs[1].addend);
        assert_eq!(relocs[0].width, DwarfRelocWidth::W4);
        assert!(matches!(relocs[0].target, DwarfRelocTarget::DebugStr));
        assert_eq!(relocs[0].offset, DEBUG_INFO_UNIT_HEADER_SIZE + 1);
        assert_eq!(relocs[1].offset, DEBUG_INFO_UNIT_HEADER_SIZE + 5);
    }
}

#[cfg(test)]
mod address_width {
    use super::*;
    use crate::c5::token::Ty;

    /// The `DW_AT_byte_size` a pointer DIE for `int *` carries, and the one
    /// the `long` base type carries, for an object of `class`.
    fn widths(target: super::super::Target, class: ElfClass) -> (u8, u8) {
        let structs: [StructDef; 0] = [];
        let symbols: [crate::c5::symbol::Symbol; 0] = [];
        let addr_bytes = class.addr_size() as u8;
        let mut catalog = TypeCatalog::new(&structs, &symbols, target, addr_bytes);
        let int_ptr = catalog.of_key_spelled(
            TypeKey::Scalar {
                leaf: Ty::Int as i64,
                depth: 1,
            },
            Spelled::default(),
        );
        let node = catalog.node(int_ptr).clone();
        assert!(matches!(node, TypeNode::Pointer { inner: Some(_), .. }));
        let die = build_type_die(&mut catalog, &node, &mut StrPool::new());
        let long = base_key_for_leaf(Ty::Long as i64, target, addr_bytes).expect("long base type");
        (die.bytes[1], long.byte_size)
    }

    /// A pointer DIE is as wide as the object's addresses, not
    /// unconditionally 8.
    #[test]
    fn pointer_and_long_follow_the_objects_elf_class() {
        use super::super::Target;
        assert_eq!(widths(Target::LinuxX64, ElfClass::Elf64), (8, 8));
        assert_eq!(widths(Target::LinuxAarch64, ElfClass::Elf64), (8, 8));
        assert_eq!(widths(Target::LinuxX64, ElfClass::Elf32), (4, 4));
        assert_eq!(widths(Target::WindowsX64, ElfClass::Elf64), (8, 4));
    }
}
