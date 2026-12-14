//! WebAssembly Tool Conventions `linking` v2 relocatable object metadata types
//! and constants, shared between the Wasm backend (`codegen/wasm`), object
//! writer (`object/wasm.rs`), object reader (`linker/wasm_object.rs`), and
//! built-in Wasm linker (`linker/wasm_link.rs`).

use alloc::string::String;

/// Standard `linking` custom section version.
pub(crate) const LINKING_VERSION: u32 = 2;

/// `linking` v2 subsection IDs.
#[allow(dead_code)]
pub(crate) mod subsec {
    pub(crate) const SEGMENT_INFO: u8 = 5;
    pub(crate) const INIT_FUNCS: u8 = 6;
    pub(crate) const COMDAT_INFO: u8 = 7;
    pub(crate) const SYMBOL_TABLE: u8 = 8;
}

/// `WASM_SYMBOL_TABLE` symbol kind tags.
#[allow(dead_code)]
pub(crate) mod sym_kind {
    pub(crate) const FUNCTION: u8 = 0;
    pub(crate) const DATA: u8 = 1;
    pub(crate) const GLOBAL: u8 = 2;
    pub(crate) const SECTION: u8 = 3;
    pub(crate) const EVENT: u8 = 4;
    pub(crate) const TABLE: u8 = 5;
}

/// `WASM_SYMBOL_TABLE` symbol flags.
pub(crate) mod sym_flag {
    pub(crate) const BINDING_WEAK: u32 = 0x01;
    pub(crate) const BINDING_LOCAL: u32 = 0x02;
    pub(crate) const VISIBILITY_HIDDEN: u32 = 0x04;
    pub(crate) const UNDEFINED: u32 = 0x10;
    pub(crate) const EXPORTED: u32 = 0x20;
    pub(crate) const EXPLICIT_NAME: u32 = 0x40;
    pub(crate) const NO_STRIP: u32 = 0x80;
    pub(crate) const TLS: u32 = 0x100;
}

/// `WASM_SEGMENT_INFO` segment flags.
#[allow(dead_code)]
pub(crate) mod seg_flag {
    pub(crate) const STRINGS: u32 = 0x01;
    pub(crate) const TLS: u32 = 0x02;
    pub(crate) const RETAIN: u32 = 0x04;
}

/// Standard `reloc.*` relocation type codes (LLVM / WebAssembly Tool Conventions).
#[allow(dead_code)]
pub(crate) mod reloc_type {
    pub(crate) const FUNCTION_INDEX_LEB: u8 = 0;
    pub(crate) const TABLE_INDEX_SLEB: u8 = 1;
    pub(crate) const TABLE_INDEX_I32: u8 = 2;
    pub(crate) const MEMORY_ADDR_LEB: u8 = 3;
    pub(crate) const MEMORY_ADDR_SLEB: u8 = 4;
    pub(crate) const MEMORY_ADDR_I32: u8 = 5;
    pub(crate) const TYPE_INDEX_LEB: u8 = 6;
    pub(crate) const GLOBAL_INDEX_LEB: u8 = 7;
    pub(crate) const FUNCTION_OFFSET_I32: u8 = 8;
    pub(crate) const SECTION_OFFSET_I32: u8 = 9;
    pub(crate) const EVENT_INDEX_LEB: u8 = 10;
    pub(crate) const MEMORY_ADDR_REL_SLEB: u8 = 11;
    pub(crate) const TABLE_INDEX_REL_SLEB: u8 = 12;
    pub(crate) const GLOBAL_INDEX_I32: u8 = 13;
    pub(crate) const MEMORY_ADDR_LEB64: u8 = 14;
    pub(crate) const MEMORY_ADDR_SLEB64: u8 = 15;
    pub(crate) const MEMORY_ADDR_I64: u8 = 16;
    pub(crate) const TABLE_INDEX_SLEB64: u8 = 18;
    pub(crate) const TABLE_INDEX_I64: u8 = 19;
    pub(crate) const TABLE_NUMBER_LEB: u8 = 20;
    pub(crate) const MEMORY_ADDR_TLS_SLEB: u8 = 21;
    pub(crate) const FUNCTION_OFFSET_I64: u8 = 22;
    pub(crate) const MEMORY_ADDR_LOCREL_I32: u8 = 23;
    pub(crate) const TABLE_INDEX_REL_SLEB64: u8 = 24;
    pub(crate) const MEMORY_ADDR_TLS_SLEB64: u8 = 25;
    /// Private extensions for non-zero byte offsets on static function pointers
    /// (`(char *)&fn + N`); standard `TABLE_INDEX_I32`/`I64` is used when `addend == 0`.
    pub(crate) const TABLE_INDEX_I64_ADDEND: u8 = 0x7E;
    pub(crate) const TABLE_INDEX_I32_ADDEND: u8 = 0x7F;
}

/// Whether relocation `kind` carries a signed LEB128 addend in `reloc.*`.
pub(crate) fn reloc_has_addend(kind: u8) -> bool {
    matches!(
        kind,
        reloc_type::MEMORY_ADDR_LEB
            | reloc_type::MEMORY_ADDR_SLEB
            | reloc_type::MEMORY_ADDR_I32
            | reloc_type::FUNCTION_OFFSET_I32
            | reloc_type::SECTION_OFFSET_I32
            | reloc_type::MEMORY_ADDR_REL_SLEB
            | reloc_type::MEMORY_ADDR_LEB64
            | reloc_type::MEMORY_ADDR_SLEB64
            | reloc_type::MEMORY_ADDR_I64
            | reloc_type::MEMORY_ADDR_TLS_SLEB
            | reloc_type::FUNCTION_OFFSET_I64
            | reloc_type::MEMORY_ADDR_LOCREL_I32
            | reloc_type::MEMORY_ADDR_TLS_SLEB64
            | reloc_type::TABLE_INDEX_I64_ADDEND
            | reloc_type::TABLE_INDEX_I32_ADDEND
    )
}

/// One relocation entry inside a `Code` body or `Data` segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WasmReloc {
    pub kind: u8,
    /// Byte offset relative to the start of the function body (while in
    /// `WasmFunc`) or segment payload (while in `WasmDataSeg`), adjusted to
    /// section-payload-relative offset during `reloc.CODE` / `reloc.DATA`
    /// serialization.
    pub offset: u32,
    /// Target index in `WASM_SYMBOL_TABLE` (or `Type` section for
    /// `R_WASM_TYPE_INDEX_LEB`).
    pub index: u32,
    pub addend: i32,
}

/// One symbol table entry in `linking` v2 `WASM_SYMBOL_TABLE`.
#[derive(Debug, Clone)]
pub(crate) struct WasmSym {
    pub kind: u8,
    pub flags: u32,
    pub name: String,
    /// Element index in the Wasm index space (`FUNCTION` / `GLOBAL` / `TABLE` / `EVENT`).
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
pub(crate) struct WasmSegInfo {
    pub name: String,
    pub align_log2: u32,
    pub flags: u32,
}

/// One static constructor entry in `linking` v2 `WASM_INIT_FUNCS`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WasmInitFunc {
    pub priority: u32,
    pub sym_index: u32,
}
