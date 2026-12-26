//! WebAssembly Tool Conventions `linking` v2 metadata: the types and constants
//! the backend, the object writer and reader, and the linker share.

use alloc::string::String;

/// Standard `linking` custom section version.
pub const LINKING_VERSION: u32 = 2;

/// `linking` v2 subsection IDs.
#[allow(dead_code)]
pub mod subsec {
    pub const SEGMENT_INFO: u8 = 5;
    pub const INIT_FUNCS: u8 = 6;
    pub(crate) const COMDAT_INFO: u8 = 7;
    pub const SYMBOL_TABLE: u8 = 8;
}

/// `WASM_SYMBOL_TABLE` symbol kind tags.
#[allow(dead_code)]
pub mod sym_kind {
    pub const FUNCTION: u8 = 0;
    pub const DATA: u8 = 1;
    pub const GLOBAL: u8 = 2;
    pub const SECTION: u8 = 3;
    pub const TAG: u8 = 4;
    pub const TABLE: u8 = 5;
}

/// `WASM_SYMBOL_TABLE` symbol flags.
pub mod sym_flag {
    pub const BINDING_WEAK: u32 = 0x01;
    pub const BINDING_LOCAL: u32 = 0x02;
    pub const VISIBILITY_HIDDEN: u32 = 0x04;
    pub const UNDEFINED: u32 = 0x10;
    pub const EXPORTED: u32 = 0x20;
    pub const EXPLICIT_NAME: u32 = 0x40;
    pub const NO_STRIP: u32 = 0x80;
    pub const TLS: u32 = 0x100;
}

/// `WASM_SEGMENT_INFO` segment flags.
#[allow(dead_code)]
pub mod seg_flag {
    pub(crate) const STRINGS: u32 = 0x01;
    pub const TLS: u32 = 0x02;
    pub const RETAIN: u32 = 0x04;
}

/// `reloc.*` relocation type codes, the WebAssembly Tool Conventions set.
#[allow(dead_code)]
pub mod reloc_type {
    pub const FUNCTION_INDEX_LEB: u8 = 0;
    pub const TABLE_INDEX_SLEB: u8 = 1;
    pub const TABLE_INDEX_I32: u8 = 2;
    pub const MEMORY_ADDR_LEB: u8 = 3;
    pub const MEMORY_ADDR_SLEB: u8 = 4;
    pub const MEMORY_ADDR_I32: u8 = 5;
    pub const TYPE_INDEX_LEB: u8 = 6;
    pub const GLOBAL_INDEX_LEB: u8 = 7;
    pub const FUNCTION_OFFSET_I32: u8 = 8;
    pub const SECTION_OFFSET_I32: u8 = 9;
    pub const TAG_INDEX_LEB: u8 = 10;
    pub(crate) const MEMORY_ADDR_REL_SLEB: u8 = 11;
    pub(crate) const TABLE_INDEX_REL_SLEB: u8 = 12;
    pub const GLOBAL_INDEX_I32: u8 = 13;
    pub const MEMORY_ADDR_LEB64: u8 = 14;
    pub const MEMORY_ADDR_SLEB64: u8 = 15;
    pub const MEMORY_ADDR_I64: u8 = 16;
    pub(crate) const MEMORY_ADDR_REL_SLEB64: u8 = 17;
    pub const TABLE_INDEX_SLEB64: u8 = 18;
    pub const TABLE_INDEX_I64: u8 = 19;
    pub const TABLE_NUMBER_LEB: u8 = 20;
    pub const MEMORY_ADDR_TLS_SLEB: u8 = 21;
    pub const FUNCTION_OFFSET_I64: u8 = 22;
    pub(crate) const MEMORY_ADDR_LOCREL_I32: u8 = 23;
    pub(crate) const TABLE_INDEX_REL_SLEB64: u8 = 24;
    pub const MEMORY_ADDR_TLS_SLEB64: u8 = 25;
    pub(crate) const FUNCTION_INDEX_I32: u8 = 26;
}

/// Whether `kind` is one of the Tool Conventions relocation types.
pub fn reloc_type_known(kind: u8) -> bool {
    kind <= reloc_type::FUNCTION_INDEX_I32
}

/// Whether relocation `kind` carries a signed LEB128 addend in `reloc.*`.
pub fn reloc_has_addend(kind: u8) -> bool {
    matches!(
        kind,
        reloc_type::MEMORY_ADDR_LEB
            | reloc_type::MEMORY_ADDR_SLEB
            | reloc_type::MEMORY_ADDR_I32
            | reloc_type::FUNCTION_OFFSET_I32
            | reloc_type::SECTION_OFFSET_I32
            | reloc_type::MEMORY_ADDR_REL_SLEB
            | reloc_type::MEMORY_ADDR_REL_SLEB64
            | reloc_type::MEMORY_ADDR_LEB64
            | reloc_type::MEMORY_ADDR_SLEB64
            | reloc_type::MEMORY_ADDR_I64
            | reloc_type::MEMORY_ADDR_TLS_SLEB
            | reloc_type::FUNCTION_OFFSET_I64
            | reloc_type::MEMORY_ADDR_LOCREL_I32
            | reloc_type::MEMORY_ADDR_TLS_SLEB64
    )
}

/// One relocation entry inside a `Code` body or `Data` segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmReloc {
    pub kind: u8,
    /// The offset in the function body or segment payload; in the section
    /// payload once `reloc.CODE` / `reloc.DATA` is written.
    pub offset: u32,
    /// The `WASM_SYMBOL_TABLE` index, or the type index of `R_WASM_TYPE_INDEX_LEB`.
    pub index: u32,
    pub addend: i32,
}

/// One symbol table entry in `linking` v2 `WASM_SYMBOL_TABLE`.
#[derive(Debug, Clone)]
pub struct WasmSym {
    pub kind: u8,
    pub flags: u32,
    pub name: String,
    /// Element index in the Wasm index space (`FUNCTION` / `GLOBAL` / `TABLE` / `TAG`).
    pub elem_index: u32,
    /// Data segment index (`DATA` defined symbols only).
    pub data_seg: u32,
    /// Byte offset within `data_seg` (`DATA` defined symbols only).
    pub data_off: u32,
    /// Byte size of the data object (`DATA` defined symbols only).
    pub data_size: u32,
}

/// One segment metadata entry in `linking` v2 `WASM_SEGMENT_INFO`.
#[derive(Debug, Clone)]
pub struct WasmSegInfo {
    pub name: String,
    pub align_log2: u32,
    pub flags: u32,
}

/// One static constructor entry in `linking` v2 `WASM_INIT_FUNCS`.
#[derive(Debug, Clone, Copy)]
pub struct WasmInitFunc {
    pub priority: u32,
    pub sym_index: u32,
}
