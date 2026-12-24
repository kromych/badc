//! WebAssembly DWARF 4 custom section emitter (`.debug_info`, `.debug_abbrev`,
//! `.debug_line`, `.debug_str`) using `Code`-section-relative offsets
//! (32-bit on `wasm32`, 64-bit on `wasm64`) and `DW_OP_WASM_location` (`0xED`)
//! for locals and shadow-stack frame slots.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::WasmFunc;
use super::encode::{write_i32_leb, write_u32_leb};
use super::reloc::{WasmReloc, reloc_type};
use crate::badc_codegen::types;
use crate::badc_codegen::types::Ty;

// DWARF 4 constants.
const DW_TAG_COMPILE_UNIT: u8 = 0x11;
const DW_TAG_SUBPROGRAM: u8 = 0x2E;
const DW_TAG_FORMAL_PARAMETER: u8 = 0x05;
const DW_TAG_VARIABLE: u8 = 0x34;
const DW_TAG_BASE_TYPE: u8 = 0x24;
const DW_TAG_POINTER_TYPE: u8 = 0x0F;

const DW_CHILDREN_NO: u8 = 0x00;
const DW_CHILDREN_YES: u8 = 0x01;

const DW_AT_LOCATION: u8 = 0x02;
const DW_AT_NAME: u8 = 0x03;
const DW_AT_BYTE_SIZE: u8 = 0x0B;
const DW_AT_STMT_LIST: u8 = 0x10;
const DW_AT_LOW_PC: u8 = 0x11;
const DW_AT_HIGH_PC: u8 = 0x12;
const DW_AT_LANGUAGE: u8 = 0x13;
const DW_AT_PRODUCER: u8 = 0x25;
const DW_AT_DECL_FILE: u8 = 0x3A;
const DW_AT_DECL_LINE: u8 = 0x3B;
const DW_AT_ENCODING: u8 = 0x3E;
const DW_AT_EXTERNAL: u8 = 0x3F;
const DW_AT_TYPE: u8 = 0x49;

const DW_FORM_ADDR: u8 = 0x01;
const DW_FORM_DATA2: u8 = 0x05;
const DW_FORM_DATA4: u8 = 0x06;
const DW_FORM_DATA1: u8 = 0x0B;
const DW_FORM_STRP: u8 = 0x0E;
const DW_FORM_UDATA: u8 = 0x0F;
const DW_FORM_REF4: u8 = 0x13;
const DW_FORM_SEC_OFFSET: u8 = 0x17;
const DW_FORM_EXPRLOC: u8 = 0x18;
const DW_FORM_FLAG_PRESENT: u8 = 0x19;

const DW_ATE_BOOLEAN: u8 = 0x02;
const DW_ATE_FLOAT: u8 = 0x04;
const DW_ATE_SIGNED: u8 = 0x05;
const DW_ATE_SIGNED_CHAR: u8 = 0x06;
const DW_ATE_UNSIGNED: u8 = 0x07;
const DW_ATE_UNSIGNED_CHAR: u8 = 0x08;

// WebAssembly DWARF location expression opcodes.
const DW_OP_PLUS_UCONST: u8 = 0x23;
const DW_OP_STACK_VALUE: u8 = 0x9F;
const DW_OP_WASM_LOCATION: u8 = 0xED;
const DW_WASM_LOC_LOCAL: u8 = 0x00;

// DWARF 4 line-number program opcodes.
const DW_LNS_COPY: u8 = 0x01;
const DW_LNS_ADVANCE_PC: u8 = 0x02;
const DW_LNS_ADVANCE_LINE: u8 = 0x03;
const DW_LNS_SET_FILE: u8 = 0x04;
const DW_LNS_SET_COLUMN: u8 = 0x05;
const DW_LNS_SET_PROLOGUE_END: u8 = 0x0A;
const DW_LNE_END_SEQUENCE: u8 = 0x01;
const DW_LNE_SET_ADDRESS: u8 = 0x02;

// Abbreviation codes.
const ABBREV_CU: u32 = 1;
const ABBREV_SUBPROG_VOID_LOCAL: u32 = 2;
const ABBREV_SUBPROG_VOID_EXT: u32 = 3;
const ABBREV_SUBPROG_TYPED_LOCAL: u32 = 4;
const ABBREV_SUBPROG_TYPED_EXT: u32 = 5;
const ABBREV_PARAM: u32 = 6;
const ABBREV_VAR: u32 = 7;
const ABBREV_BASE_TYPE: u32 = 8;
const ABBREV_PTR_TYPE_VOID: u32 = 9;
const ABBREV_PTR_TYPE_TYPED: u32 = 10;

/// One instruction-offset-to-source-location mapping inside a Wasm function body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WasmLineRow {
    pub offset: u32,
    pub file: u16,
    pub line: u32,
    pub col: u16,
}

/// DWARF location of a local variable or formal parameter in WebAssembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WasmVarLoc {
    /// Promoted directly to a Wasm local index (`DW_OP_WASM_location 0 <idx> DW_OP_stack_value`).
    Local(u32),
    /// Stored in linear memory at `$__fp + offset`
    /// (`DW_OP_WASM_location 0 <fp> DW_OP_plus_uconst <offset>`).
    FrameOffset { fp_local: u32, offset: u32 },
}

/// Captured debug metadata for one parameter or local variable.
#[derive(Debug, Clone)]
pub(crate) struct WasmDebugVar {
    pub name: String,
    pub is_param: bool,
    pub file: u16,
    pub line: u32,
    pub ty_tag: i64,
    pub loc: WasmVarLoc,
}

/// Captured debug metadata for one lowered WebAssembly function.
#[derive(Debug, Clone, Default)]
pub(crate) struct WasmFuncDebug {
    pub decl_file: u16,
    pub decl_line: u32,
    pub ret_ty_tag: i64,
    pub is_external: bool,
    pub prologue_end: u32,
    pub lines: Vec<WasmLineRow>,
    pub vars: Vec<WasmDebugVar>,
}

/// Compilation-unit metadata for WebAssembly DWARF emission.
#[derive(Debug, Clone, Default)]
pub(crate) struct WasmUnitDebug {
    pub name: String,
    pub language: u16,
    pub files: Vec<String>,
}

/// Pre-serialized DWARF 4 custom section payloads for a linked `.wasm` module.
#[derive(Debug, Clone, Default)]
pub(crate) struct WasmRawDwarf {
    pub debug_abbrev: Vec<u8>,
    pub debug_info: Vec<u8>,
    pub debug_line: Vec<u8>,
    pub debug_str: Vec<u8>,
}

/// Relocatable DWARF output emitted for a `.o` object.
#[derive(Debug, Clone, Default)]
pub(crate) struct WasmRelocDwarf {
    pub sections: WasmRawDwarf,
    pub info_relocs: Vec<WasmReloc>,
    pub line_relocs: Vec<WasmReloc>,
}

/// Symbol indices needed to emit `reloc..debug_info` and `reloc..debug_line` in a `.o`.
pub(crate) struct WasmDwarfRelocCtx<'a> {
    pub abbrev_sec_sym: u32,
    pub str_sec_sym: u32,
    pub line_sec_sym: u32,
    /// `func_sym_by_def_idx[i]` is the `WASM_SYMBOL_TABLE` index for `funcs[i]`.
    pub func_sym_by_def_idx: &'a [Option<u32>],
}

/// Emit DWARF 4 sections (`.debug_abbrev`, `.debug_info`, `.debug_line`, `.debug_str`)
/// for `unit` and `funcs`, whose final `Code`-section instruction spans are `func_spans`.
pub(crate) fn emit_wasm_dwarf(
    unit: &WasmUnitDebug,
    funcs: &[WasmFunc],
    func_spans: &[(u32, u32)],
    reloc_ctx: Option<WasmDwarfRelocCtx<'_>>,
    is_wasm64: bool,
) -> WasmRelocDwarf {
    let addr_size: u8 = if is_wasm64 { 8 } else { 4 };
    let fn_off_reloc = if is_wasm64 {
        reloc_type::FUNCTION_OFFSET_I64
    } else {
        reloc_type::FUNCTION_OFFSET_I32
    };
    let debug_abbrev = build_debug_abbrev();
    let mut strtab = StrTab::default();
    let mut info_relocs = Vec::new();
    let mut line_relocs = Vec::new();

    // Build `.debug_line`.
    let debug_line = build_debug_line(
        unit,
        funcs,
        func_spans,
        reloc_ctx.as_ref(),
        &mut line_relocs,
        is_wasm64,
    );

    // Build `.debug_info`.
    let mut info = Vec::new();
    // Reserve 4-byte unit_length.
    info.extend_from_slice(&0u32.to_le_bytes());
    // DWARF version 4.
    info.extend_from_slice(&4u16.to_le_bytes());
    // debug_abbrev_offset (4 bytes).
    if let Some(ref rc) = reloc_ctx {
        info_relocs.push(WasmReloc {
            kind: reloc_type::SECTION_OFFSET_I32,
            offset: info.len() as u32,
            index: rc.abbrev_sec_sym,
            addend: 0,
        });
    }
    info.extend_from_slice(&0u32.to_le_bytes());
    // address_size = 4 (wasm32) or 8 (wasm64).
    info.push(addr_size);

    // CU DIE.
    write_u32_leb(&mut info, ABBREV_CU);
    emit_strp(
        &mut info,
        &mut strtab,
        "badc",
        reloc_ctx.as_ref(),
        &mut info_relocs,
    );
    info.extend_from_slice(&unit.language.to_le_bytes());
    let cu_name = if unit.name.is_empty() {
        "<source>"
    } else {
        unit.name.as_str()
    };
    emit_strp(
        &mut info,
        &mut strtab,
        cu_name,
        reloc_ctx.as_ref(),
        &mut info_relocs,
    );
    // DW_AT_stmt_list (offset 0 in this CU's .debug_line).
    if let Some(ref rc) = reloc_ctx {
        info_relocs.push(WasmReloc {
            kind: reloc_type::SECTION_OFFSET_I32,
            offset: info.len() as u32,
            index: rc.line_sec_sym,
            addend: 0,
        });
    }
    info.extend_from_slice(&0u32.to_le_bytes());

    // Emit deduplicated base & pointer type DIEs up front and record their CU-relative offsets.
    let mut type_cache = TypeCache::default();
    let mut needed_tags: Vec<i64> = Vec::new();
    for f in funcs {
        if let Some(ref dbg) = f.debug {
            if !types::is_void_ty(dbg.ret_ty_tag) {
                needed_tags.push(dbg.ret_ty_tag);
            }
            for v in &dbg.vars {
                needed_tags.push(v.ty_tag);
            }
        }
    }
    for tag in needed_tags {
        type_cache.ensure_type(
            &mut info,
            &mut strtab,
            tag,
            reloc_ctx.as_ref(),
            &mut info_relocs,
            is_wasm64,
        );
    }

    // Emit one DW_TAG_subprogram per function with debug metadata.
    for (fi, f) in funcs.iter().enumerate() {
        let Some(ref dbg) = f.debug else {
            continue;
        };
        let Some(&(low_pc, high_pc)) = func_spans.get(fi) else {
            continue;
        };
        if high_pc <= low_pc {
            continue;
        }
        let ret_die = if types::is_void_ty(dbg.ret_ty_tag) {
            None
        } else {
            type_cache.lookup(dbg.ret_ty_tag)
        };
        let abbrev = match (ret_die.is_some(), dbg.is_external) {
            (false, false) => ABBREV_SUBPROG_VOID_LOCAL,
            (false, true) => ABBREV_SUBPROG_VOID_EXT,
            (true, false) => ABBREV_SUBPROG_TYPED_LOCAL,
            (true, true) => ABBREV_SUBPROG_TYPED_EXT,
        };
        write_u32_leb(&mut info, abbrev);
        if let Some(ref rc) = reloc_ctx
            && let Some(Some(sym_idx)) = rc.func_sym_by_def_idx.get(fi)
        {
            info_relocs.push(WasmReloc {
                kind: fn_off_reloc,
                offset: info.len() as u32,
                index: *sym_idx,
                addend: 0,
            });
        }
        if is_wasm64 {
            info.extend_from_slice(&u64::from(low_pc).to_le_bytes());
        } else {
            info.extend_from_slice(&low_pc.to_le_bytes());
        }
        info.extend_from_slice(&(high_pc - low_pc).to_le_bytes());
        emit_strp(
            &mut info,
            &mut strtab,
            &f.name,
            reloc_ctx.as_ref(),
            &mut info_relocs,
        );
        write_u32_leb(&mut info, u32::from(dbg.decl_file) + 1);
        write_u32_leb(&mut info, dbg.decl_line);
        if let Some(ty_off) = ret_die {
            info.extend_from_slice(&ty_off.to_le_bytes());
        }

        // Child formal parameters & local variables.
        for v in &dbg.vars {
            let Some(ty_off) = type_cache.lookup(v.ty_tag) else {
                continue;
            };
            write_u32_leb(
                &mut info,
                if v.is_param { ABBREV_PARAM } else { ABBREV_VAR },
            );
            emit_strp(
                &mut info,
                &mut strtab,
                &v.name,
                reloc_ctx.as_ref(),
                &mut info_relocs,
            );
            write_u32_leb(&mut info, u32::from(v.file) + 1);
            write_u32_leb(&mut info, v.line);
            info.extend_from_slice(&ty_off.to_le_bytes());
            emit_wasm_location(&mut info, v.loc);
        }
        // End of subprogram children.
        info.push(0);
    }

    // End of CU children.
    info.push(0);

    // Patch CU unit_length.
    let unit_len = (info.len() - 4) as u32;
    info[..4].copy_from_slice(&unit_len.to_le_bytes());

    WasmRelocDwarf {
        sections: WasmRawDwarf {
            debug_abbrev,
            debug_info: info,
            debug_line,
            debug_str: strtab.bytes,
        },
        info_relocs,
        line_relocs,
    }
}

fn emit_wasm_location(out: &mut Vec<u8>, loc: WasmVarLoc) {
    let mut expr = Vec::with_capacity(12);
    match loc {
        WasmVarLoc::Local(idx) => {
            expr.push(DW_OP_WASM_LOCATION);
            expr.push(DW_WASM_LOC_LOCAL);
            write_u32_leb(&mut expr, idx);
            expr.push(DW_OP_STACK_VALUE);
        }
        WasmVarLoc::FrameOffset { fp_local, offset } => {
            expr.push(DW_OP_WASM_LOCATION);
            expr.push(DW_WASM_LOC_LOCAL);
            write_u32_leb(&mut expr, fp_local);
            if offset != 0 {
                expr.push(DW_OP_PLUS_UCONST);
                write_u32_leb(&mut expr, offset);
            }
        }
    }
    write_u32_leb(out, expr.len() as u32);
    out.extend_from_slice(&expr);
}

#[derive(Default)]
struct StrTab {
    bytes: Vec<u8>,
    map: BTreeMap<String, u32>,
}

impl StrTab {
    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&off) = self.map.get(s) {
            return off;
        }
        let off = self.bytes.len() as u32;
        self.bytes.extend_from_slice(s.as_bytes());
        self.bytes.push(0);
        self.map.insert(String::from(s), off);
        off
    }
}

fn emit_strp(
    info: &mut Vec<u8>,
    strtab: &mut StrTab,
    s: &str,
    reloc_ctx: Option<&WasmDwarfRelocCtx<'_>>,
    info_relocs: &mut Vec<WasmReloc>,
) {
    let off = strtab.intern(s);
    if let Some(rc) = reloc_ctx {
        info_relocs.push(WasmReloc {
            kind: reloc_type::SECTION_OFFSET_I32,
            offset: info.len() as u32,
            index: rc.str_sec_sym,
            addend: off as i32,
        });
    }
    info.extend_from_slice(&off.to_le_bytes());
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct BaseKey {
    name: &'static str,
    size: u8,
    encoding: u8,
}

#[derive(Default)]
struct TypeCache {
    bases: BTreeMap<BaseKey, u32>,
    ptrs: BTreeMap<Option<u32>, u32>,
    by_tag: BTreeMap<i64, u32>,
}

impl TypeCache {
    fn lookup(&self, tag: i64) -> Option<u32> {
        self.by_tag.get(&tag).copied()
    }

    fn ensure_type(
        &mut self,
        info: &mut Vec<u8>,
        strtab: &mut StrTab,
        tag: i64,
        reloc_ctx: Option<&WasmDwarfRelocCtx<'_>>,
        info_relocs: &mut Vec<WasmReloc>,
        is_wasm64: bool,
    ) -> Option<u32> {
        if let Some(&off) = self.by_tag.get(&tag) {
            return Some(off);
        }
        let depth = types::ptr_depth_of(tag);
        let base_tag = types::strip_ptr_levels(tag);
        let mut cur = base_key_wasm(base_tag, is_wasm64)
            .map(|k| self.ensure_base(info, strtab, k, reloc_ctx, info_relocs));
        let ptr_size: u8 = if is_wasm64 { 8 } else { 4 };
        for _ in 0..depth {
            let p = self.ensure_ptr(info, cur, ptr_size);
            cur = Some(p);
        }
        if let Some(off) = cur {
            self.by_tag.insert(tag, off);
        }
        cur
    }

    fn ensure_base(
        &mut self,
        info: &mut Vec<u8>,
        strtab: &mut StrTab,
        key: BaseKey,
        reloc_ctx: Option<&WasmDwarfRelocCtx<'_>>,
        info_relocs: &mut Vec<WasmReloc>,
    ) -> u32 {
        if let Some(&off) = self.bases.get(&key) {
            return off;
        }
        let off = info.len() as u32;
        write_u32_leb(info, ABBREV_BASE_TYPE);
        emit_strp(info, strtab, key.name, reloc_ctx, info_relocs);
        info.push(key.encoding);
        info.push(key.size);
        self.bases.insert(key, off);
        off
    }

    fn ensure_ptr(&mut self, info: &mut Vec<u8>, inner: Option<u32>, ptr_size: u8) -> u32 {
        if let Some(&off) = self.ptrs.get(&inner) {
            return off;
        }
        let off = info.len() as u32;
        match inner {
            Some(target) => {
                write_u32_leb(info, ABBREV_PTR_TYPE_TYPED);
                info.push(ptr_size);
                info.extend_from_slice(&target.to_le_bytes());
            }
            None => {
                write_u32_leb(info, ABBREV_PTR_TYPE_VOID);
                info.push(ptr_size);
            }
        }
        self.ptrs.insert(inner, off);
        off
    }
}

fn base_key_wasm(leaf_tag: i64, is_wasm64: bool) -> Option<BaseKey> {
    if types::is_void_ty(leaf_tag) {
        return None;
    }
    let unsigned = types::is_unsigned_ty(leaf_tag);
    let bare = types::strip_unsigned(leaf_tag);
    Some(if bare == Ty::Bool as i64 {
        BaseKey {
            name: "_Bool",
            size: 1,
            encoding: DW_ATE_BOOLEAN,
        }
    } else if bare == Ty::Char as i64 {
        BaseKey {
            name: if types::is_plain_char_ty(leaf_tag) {
                "char"
            } else if unsigned {
                "unsigned char"
            } else {
                "signed char"
            },
            size: 1,
            encoding: if unsigned {
                DW_ATE_UNSIGNED_CHAR
            } else {
                DW_ATE_SIGNED_CHAR
            },
        }
    } else if bare == Ty::Short as i64 {
        BaseKey {
            name: if unsigned { "unsigned short" } else { "short" },
            size: 2,
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::Int as i64 {
        BaseKey {
            name: if unsigned { "unsigned int" } else { "int" },
            size: 4,
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::Long as i64 {
        BaseKey {
            name: if unsigned { "unsigned long" } else { "long" },
            size: if is_wasm64 { 8 } else { 4 },
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::LongLong as i64 {
        BaseKey {
            name: if unsigned {
                "unsigned long long"
            } else {
                "long long"
            },
            size: 8,
            encoding: if unsigned {
                DW_ATE_UNSIGNED
            } else {
                DW_ATE_SIGNED
            },
        }
    } else if bare == Ty::Float as i64 {
        BaseKey {
            name: "float",
            size: 4,
            encoding: DW_ATE_FLOAT,
        }
    } else if types::is_long_double_scalar(leaf_tag) {
        BaseKey {
            name: "long double",
            size: 16,
            encoding: DW_ATE_FLOAT,
        }
    } else if bare == Ty::Double as i64 {
        BaseKey {
            name: "double",
            size: 8,
            encoding: DW_ATE_FLOAT,
        }
    } else {
        BaseKey {
            name: "int",
            size: 4,
            encoding: DW_ATE_SIGNED,
        }
    })
}

fn push_abbrev(out: &mut Vec<u8>, code: u32, tag: u8, children: u8, attrs: &[(u8, u8)]) {
    write_u32_leb(out, code);
    write_u32_leb(out, u32::from(tag));
    out.push(children);
    for &(attr, form) in attrs {
        write_u32_leb(out, u32::from(attr));
        write_u32_leb(out, u32::from(form));
    }
    out.push(0);
    out.push(0);
}

fn build_debug_abbrev() -> Vec<u8> {
    let mut out = Vec::new();
    push_abbrev(
        &mut out,
        ABBREV_CU,
        DW_TAG_COMPILE_UNIT,
        DW_CHILDREN_YES,
        &[
            (DW_AT_PRODUCER, DW_FORM_STRP),
            (DW_AT_LANGUAGE, DW_FORM_DATA2),
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_STMT_LIST, DW_FORM_SEC_OFFSET),
        ],
    );
    push_abbrev(
        &mut out,
        ABBREV_SUBPROG_VOID_LOCAL,
        DW_TAG_SUBPROGRAM,
        DW_CHILDREN_YES,
        &[
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA4),
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
        ],
    );
    push_abbrev(
        &mut out,
        ABBREV_SUBPROG_VOID_EXT,
        DW_TAG_SUBPROGRAM,
        DW_CHILDREN_YES,
        &[
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA4),
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
        ],
    );
    push_abbrev(
        &mut out,
        ABBREV_SUBPROG_TYPED_LOCAL,
        DW_TAG_SUBPROGRAM,
        DW_CHILDREN_YES,
        &[
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA4),
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
            (DW_AT_TYPE, DW_FORM_REF4),
        ],
    );
    push_abbrev(
        &mut out,
        ABBREV_SUBPROG_TYPED_EXT,
        DW_TAG_SUBPROGRAM,
        DW_CHILDREN_YES,
        &[
            (DW_AT_LOW_PC, DW_FORM_ADDR),
            (DW_AT_HIGH_PC, DW_FORM_DATA4),
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_DECL_FILE, DW_FORM_UDATA),
            (DW_AT_DECL_LINE, DW_FORM_UDATA),
            (DW_AT_EXTERNAL, DW_FORM_FLAG_PRESENT),
            (DW_AT_TYPE, DW_FORM_REF4),
        ],
    );
    let var_attrs = &[
        (DW_AT_NAME, DW_FORM_STRP),
        (DW_AT_DECL_FILE, DW_FORM_UDATA),
        (DW_AT_DECL_LINE, DW_FORM_UDATA),
        (DW_AT_TYPE, DW_FORM_REF4),
        (DW_AT_LOCATION, DW_FORM_EXPRLOC),
    ];
    push_abbrev(
        &mut out,
        ABBREV_PARAM,
        DW_TAG_FORMAL_PARAMETER,
        DW_CHILDREN_NO,
        var_attrs,
    );
    push_abbrev(
        &mut out,
        ABBREV_VAR,
        DW_TAG_VARIABLE,
        DW_CHILDREN_NO,
        var_attrs,
    );
    push_abbrev(
        &mut out,
        ABBREV_BASE_TYPE,
        DW_TAG_BASE_TYPE,
        DW_CHILDREN_NO,
        &[
            (DW_AT_NAME, DW_FORM_STRP),
            (DW_AT_ENCODING, DW_FORM_DATA1),
            (DW_AT_BYTE_SIZE, DW_FORM_DATA1),
        ],
    );
    push_abbrev(
        &mut out,
        ABBREV_PTR_TYPE_VOID,
        DW_TAG_POINTER_TYPE,
        DW_CHILDREN_NO,
        &[(DW_AT_BYTE_SIZE, DW_FORM_DATA1)],
    );
    push_abbrev(
        &mut out,
        ABBREV_PTR_TYPE_TYPED,
        DW_TAG_POINTER_TYPE,
        DW_CHILDREN_NO,
        &[(DW_AT_BYTE_SIZE, DW_FORM_DATA1), (DW_AT_TYPE, DW_FORM_REF4)],
    );
    out.push(0); // end of abbrev table
    out
}

fn build_debug_line(
    unit: &WasmUnitDebug,
    funcs: &[WasmFunc],
    func_spans: &[(u32, u32)],
    reloc_ctx: Option<&WasmDwarfRelocCtx<'_>>,
    line_relocs: &mut Vec<WasmReloc>,
    is_wasm64: bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    // Reserve unit_length (4 bytes).
    out.extend_from_slice(&0u32.to_le_bytes());
    // version = 4.
    out.extend_from_slice(&4u16.to_le_bytes());
    // Reserve header_length (4 bytes).
    let hdr_len_pos = out.len();
    out.extend_from_slice(&0u32.to_le_bytes());
    let hdr_start = out.len();

    out.push(1); // minimum_instruction_length = 1
    out.push(1); // maximum_operations_per_instruction = 1
    out.push(1); // default_is_stmt = 1
    out.push((-5i8) as u8); // line_base
    out.push(14); // line_range
    out.push(13); // opcode_base
    // Standard opcode lengths (opcodes 1..12).
    out.extend_from_slice(&[0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 1]);
    // include_directories (empty, NUL-terminated).
    out.push(0);
    // file_names table (1-based DWARF file numbers).
    if unit.files.is_empty() {
        let name = if unit.name.is_empty() {
            "<source>"
        } else {
            unit.name.as_str()
        };
        push_line_file(&mut out, name);
    } else {
        for f in &unit.files {
            push_line_file(&mut out, if f.is_empty() { "<source>" } else { f.as_str() });
        }
    }
    out.push(0); // end of file_names

    let hdr_len = (out.len() - hdr_start) as u32;
    out[hdr_len_pos..hdr_len_pos + 4].copy_from_slice(&hdr_len.to_le_bytes());

    // Emit one line-number sequence per function with debug metadata.
    for (fi, f) in funcs.iter().enumerate() {
        let Some(ref dbg) = f.debug else {
            continue;
        };
        let Some(&(low_pc, high_pc)) = func_spans.get(fi) else {
            continue;
        };
        if high_pc <= low_pc {
            continue;
        }
        // Extended opcode: DW_LNE_set_address (u32 on wasm32, u64 on wasm64).
        out.push(0);
        write_u32_leb(&mut out, if is_wasm64 { 9 } else { 5 });
        out.push(DW_LNE_SET_ADDRESS);
        if let Some(rc) = reloc_ctx
            && let Some(Some(sym_idx)) = rc.func_sym_by_def_idx.get(fi)
        {
            line_relocs.push(WasmReloc {
                kind: if is_wasm64 {
                    reloc_type::FUNCTION_OFFSET_I64
                } else {
                    reloc_type::FUNCTION_OFFSET_I32
                },
                offset: out.len() as u32,
                index: *sym_idx,
                addend: 0,
            });
        }
        if is_wasm64 {
            out.extend_from_slice(&u64::from(low_pc).to_le_bytes());
        } else {
            out.extend_from_slice(&low_pc.to_le_bytes());
        }

        let mut cur_off = 0u32;
        let mut cur_line = 1i32;
        let mut cur_file = 1u32;
        let mut cur_col = 0u32;
        let mut prologue_marked = false;
        let mut emitted_any = false;

        let mut emit_row =
            |out: &mut Vec<u8>, off: u32, file: u32, line: u32, col: u32, pend: bool| {
                if off > cur_off {
                    out.push(DW_LNS_ADVANCE_PC);
                    write_u32_leb(out, off - cur_off);
                    cur_off = off;
                }
                if file != cur_file {
                    out.push(DW_LNS_SET_FILE);
                    write_u32_leb(out, file);
                    cur_file = file;
                }
                let target_line = line as i32;
                if target_line != cur_line {
                    out.push(DW_LNS_ADVANCE_LINE);
                    write_i32_leb(out, target_line - cur_line);
                    cur_line = target_line;
                }
                if col != cur_col {
                    out.push(DW_LNS_SET_COLUMN);
                    write_u32_leb(out, col);
                    cur_col = col;
                }
                if pend {
                    out.push(DW_LNS_SET_PROLOGUE_END);
                }
                out.push(DW_LNS_COPY);
            };

        let locals_len = encoded_locals_len(&f.locals);
        let prologue_end = locals_len + dbg.prologue_end;
        if dbg.decl_line > 0 {
            emit_row(
                &mut out,
                locals_len,
                u32::from(dbg.decl_file) + 1,
                dbg.decl_line,
                0,
                false,
            );
            emitted_any = true;
        }
        for row in &dbg.lines {
            if row.line == 0 {
                continue;
            }
            let off = locals_len + row.offset;
            let pend = !prologue_marked && off >= prologue_end;
            if pend {
                prologue_marked = true;
            }
            emit_row(
                &mut out,
                off,
                u32::from(row.file) + 1,
                row.line,
                u32::from(row.col),
                pend,
            );
            emitted_any = true;
        }
        if !emitted_any {
            emit_row(&mut out, locals_len, 1, 1, 0, true);
        }

        let fn_len = high_pc - low_pc;
        if fn_len > cur_off {
            out.push(DW_LNS_ADVANCE_PC);
            write_u32_leb(&mut out, fn_len - cur_off);
        }
        // DW_LNE_end_sequence.
        out.push(0);
        out.push(1);
        out.push(DW_LNE_END_SEQUENCE);
    }

    let unit_len = (out.len() - 4) as u32;
    out[..4].copy_from_slice(&unit_len.to_le_bytes());
    out
}

fn encoded_locals_len(locals: &[(u32, super::encode::ValType)]) -> u32 {
    let mut tmp = Vec::new();
    write_u32_leb(&mut tmp, locals.len() as u32);
    for &(count, ty) in locals {
        write_u32_leb(&mut tmp, count);
        tmp.push(ty.byte());
    }
    tmp.len() as u32
}

fn push_line_file(out: &mut Vec<u8>, name: &str) {
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    out.push(0); // directory index
    out.push(0); // mtime
    out.push(0); // size
}
