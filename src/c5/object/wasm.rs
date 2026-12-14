//! Standalone `.wasm` and relocatable `.o` (`linking` v2) WebAssembly binary
//! writers (`no_std + alloc`).
//!
//! - [`write_wasm_module`] emits a runnable WebAssembly 2.0 module with Type,
//!   Import, Function, Table, Memory, Global, Export, Element, Code, Data, and
//!   Custom `name`.
//! - [`write_wasm_relocatable`] emits a WebAssembly Tool Conventions `linking`
//!   v2 relocatable object file with `env.__linear_memory`, optional
//!   `env.__indirect_function_table` and `env.__stack_pointer`, DataCount,
//!   Code, Data, Custom `linking` (`WASM_SEGMENT_INFO`, `WASM_INIT_FUNCS`,
//!   `WASM_SYMBOL_TABLE`), Custom `reloc.CODE`, Custom `reloc.DATA`, and `name`.

use alloc::vec::Vec;

use crate::c5::codegen::wasm::encode::{
    ValType, desc, section, write_custom_section, write_i32_leb, write_name, write_section,
    write_u32_leb,
};
use crate::c5::codegen::wasm::reloc::{
    LINKING_VERSION, WasmReloc, reloc_has_addend, subsec, sym_flag, sym_kind,
};
use crate::c5::codegen::wasm::{WASM_PAGE_SIZE, WasmBuild};

/// WebAssembly binary magic and version 1 header (`\0asm\x01\0\0\0`).
const WASM_HEADER: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

/// Serialize `build` into a standalone `.wasm` binary module.
pub(crate) fn write_wasm_module(build: &WasmBuild) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&WASM_HEADER);

    // Section 1: Type
    write_type_section(&mut out, build);

    // Section 2: Import (optional `env.memory` + function imports)
    let import_count = build.imports.len() + usize::from(build.import_memory);
    if import_count > 0 {
        let mut s = Vec::new();
        write_u32_leb(&mut s, import_count as u32);
        if build.import_memory {
            write_name(&mut s, "env");
            write_name(&mut s, "memory");
            s.push(desc::MEMORY);
            write_limits(&mut s, build.initial_pages, build.max_pages);
        }
        for imp in &build.imports {
            write_name(&mut s, &imp.module);
            write_name(&mut s, &imp.field);
            s.push(desc::FUNC);
            write_u32_leb(&mut s, imp.type_idx);
        }
        write_section(&mut out, section::IMPORT, &s);
    }

    // Section 3: Function
    write_function_section(&mut out, build);

    // Section 4: Table (slot 0 left null; slots 1..=N hold address-taken functions)
    if !build.table_elems.is_empty() || build.has_indirect_call {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1);
        s.push(ValType::FuncRef.byte());
        s.push(0x00);
        write_u32_leb(&mut s, (build.table_elems.len() + 1) as u32);
        write_section(&mut out, section::TABLE, &s);
    }

    // Section 5: Memory (omitted when `--import-memory` is active)
    if !build.import_memory {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1);
        write_limits(&mut s, build.initial_pages, build.max_pages);
        write_section(&mut out, section::MEMORY, &s);
    }

    // Section 6: Global (`$__stack_pointer`, `$__data_end`, `$__heap_base`)
    {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 3);
        write_i32_global(&mut s, true, build.stack_top as i32);
        write_i32_global(&mut s, false, build.data_end as i32);
        write_i32_global(&mut s, false, build.heap_base as i32);
        write_section(&mut out, section::GLOBAL, &s);
    }

    // Section 7: Export
    write_export_section(&mut out, build);

    // Section 9: Element (active segment populating `table 0` at offset 1)
    if !build.table_elems.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1);
        write_u32_leb(&mut s, 0);
        s.push(0x41);
        write_i32_leb(&mut s, 1);
        s.push(0x0B);
        write_u32_leb(&mut s, build.table_elems.len() as u32);
        for &fn_idx in &build.table_elems {
            write_u32_leb(&mut s, fn_idx);
        }
        write_section(&mut out, section::ELEMENT, &s);
    }

    // Section 10: Code
    let _ = write_code_section(&mut out, build);

    // Section 11: Data (active memory 0 segments)
    let _ = write_data_section(&mut out, build);

    // Custom section 0: `name` (function names for readable stack traces)
    write_name_section(&mut out, build);

    out
}

/// Serialize `build` into a WebAssembly Tool Conventions `linking` v2
/// relocatable `.o` object file.
pub(crate) fn write_wasm_relocatable(build: &WasmBuild) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&WASM_HEADER);
    let mut sec_idx = 0u32;

    // Section 1: Type
    if write_type_section(&mut out, build) {
        sec_idx += 1;
    }

    // Section 2: Import (always includes `env.__linear_memory`)
    {
        let max_data_end = build
            .data_segments
            .iter()
            .map(|seg| seg.offset.saturating_add(seg.bytes.len() as u32))
            .max()
            .unwrap_or(0);
        let mem_pages = max_data_end.div_ceil(WASM_PAGE_SIZE).max(1);
        let imp_count = 1
            + build.imports.len()
            + usize::from(build.uses_indirect_table)
            + usize::from(build.uses_stack_pointer);
        let mut s = Vec::new();
        write_u32_leb(&mut s, imp_count as u32);

        write_name(&mut s, "env");
        write_name(&mut s, "__linear_memory");
        s.push(desc::MEMORY);
        s.push(0x00);
        write_u32_leb(&mut s, mem_pages);

        for imp in &build.imports {
            write_name(&mut s, &imp.module);
            write_name(&mut s, &imp.field);
            s.push(desc::FUNC);
            write_u32_leb(&mut s, imp.type_idx);
        }
        if build.uses_indirect_table {
            write_name(&mut s, "env");
            write_name(&mut s, "__indirect_function_table");
            s.push(desc::TABLE);
            s.push(ValType::FuncRef.byte());
            s.push(0x00);
            write_u32_leb(&mut s, 0);
        }
        if build.uses_stack_pointer {
            write_name(&mut s, "env");
            write_name(&mut s, "__stack_pointer");
            s.push(desc::GLOBAL);
            s.push(ValType::I32.byte());
            s.push(0x01); // mutable
        }
        write_section(&mut out, section::IMPORT, &s);
        sec_idx += 1;
    }

    // Section 3: Function
    if write_function_section(&mut out, build) {
        sec_idx += 1;
    }

    // Section 7: Export (renamed `__attribute__((export_name("...")))` / `#pragma export`)
    if write_export_section(&mut out, build) {
        sec_idx += 1;
    }

    // Section 12: DataCount (precedes Code section per Wasm spec)
    if !build.data_segments.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, build.data_segments.len() as u32);
        write_section(&mut out, section::DATA_COUNT, &s);
        sec_idx += 1;
    }

    // Section 10: Code
    let (code_sec_idx, code_relocs) = if !build.funcs.is_empty() {
        let idx = sec_idx;
        let relocs = write_code_section(&mut out, build);
        sec_idx += 1;
        (Some(idx), relocs)
    } else {
        (None, Vec::new())
    };

    // Section 11: Data
    let (data_sec_idx, data_relocs) = if !build.data_segments.is_empty() {
        let idx = sec_idx;
        let relocs = write_data_section(&mut out, build);
        let _ = sec_idx;
        (Some(idx), relocs)
    } else {
        (None, Vec::new())
    };

    // Custom section: `linking` v2
    write_linking_section(&mut out, build);

    // Custom section: `reloc.CODE`
    if let Some(target_sec) = code_sec_idx
        && !code_relocs.is_empty()
    {
        write_reloc_section(&mut out, "reloc.CODE", target_sec, &code_relocs);
    }

    // Custom section: `reloc.DATA`
    if let Some(target_sec) = data_sec_idx
        && !data_relocs.is_empty()
    {
        write_reloc_section(&mut out, "reloc.DATA", target_sec, &data_relocs);
    }

    // Custom section: `name`
    write_name_section(&mut out, build);

    out
}

fn write_limits(out: &mut Vec<u8>, min: u32, max: Option<u32>) {
    match max {
        Some(m) => {
            out.push(0x01);
            write_u32_leb(out, min);
            write_u32_leb(out, m);
        }
        None => {
            out.push(0x00);
            write_u32_leb(out, min);
        }
    }
}

fn write_type_section(out: &mut Vec<u8>, build: &WasmBuild) -> bool {
    if build.types.is_empty() {
        return false;
    }
    let mut s = Vec::new();
    write_u32_leb(&mut s, build.types.len() as u32);
    for ty in &build.types {
        s.push(0x60);
        write_u32_leb(&mut s, ty.params.len() as u32);
        for p in &ty.params {
            s.push(p.byte());
        }
        write_u32_leb(&mut s, ty.results.len() as u32);
        for r in &ty.results {
            s.push(r.byte());
        }
    }
    write_section(out, section::TYPE, &s);
    true
}

fn write_function_section(out: &mut Vec<u8>, build: &WasmBuild) -> bool {
    if build.funcs.is_empty() {
        return false;
    }
    let mut s = Vec::new();
    write_u32_leb(&mut s, build.funcs.len() as u32);
    for f in &build.funcs {
        write_u32_leb(&mut s, f.type_idx);
    }
    write_section(out, section::FUNCTION, &s);
    true
}

fn write_export_section(out: &mut Vec<u8>, build: &WasmBuild) -> bool {
    if build.exports.is_empty() {
        return false;
    }
    let mut s = Vec::new();
    write_u32_leb(&mut s, build.exports.len() as u32);
    for exp in &build.exports {
        write_name(&mut s, &exp.name);
        s.push(exp.kind);
        write_u32_leb(&mut s, exp.index);
    }
    write_section(out, section::EXPORT, &s);
    true
}

fn write_code_section(out: &mut Vec<u8>, build: &WasmBuild) -> Vec<WasmReloc> {
    let mut relocs = Vec::new();
    if build.funcs.is_empty() {
        return relocs;
    }
    let mut s = Vec::new();
    write_u32_leb(&mut s, build.funcs.len() as u32);
    let mut body_buf = Vec::new();
    for f in &build.funcs {
        body_buf.clear();
        write_u32_leb(&mut body_buf, f.locals.len() as u32);
        for &(count, ty) in &f.locals {
            write_u32_leb(&mut body_buf, count);
            body_buf.push(ty.byte());
        }
        let insts_start_in_body = body_buf.len() as u32;
        body_buf.extend_from_slice(&f.body);
        body_buf.push(0x0B); // end of function
        write_u32_leb(&mut s, body_buf.len() as u32);
        let body_start_in_sec = s.len() as u32;
        let insts_base = body_start_in_sec + insts_start_in_body;
        for r in &f.relocs {
            relocs.push(WasmReloc {
                kind: r.kind,
                offset: insts_base + r.offset,
                index: r.index,
                addend: r.addend,
            });
        }
        s.extend_from_slice(&body_buf);
    }
    write_section(out, section::CODE, &s);
    relocs
}

fn write_data_section(out: &mut Vec<u8>, build: &WasmBuild) -> Vec<WasmReloc> {
    let mut relocs = Vec::new();
    if build.data_segments.is_empty() {
        return relocs;
    }
    let mut s = Vec::new();
    write_u32_leb(&mut s, build.data_segments.len() as u32);
    for seg in &build.data_segments {
        write_u32_leb(&mut s, 0); // active, memory 0
        s.push(0x41); // i32.const offset
        write_i32_leb(&mut s, seg.offset as i32);
        s.push(0x0B); // end init expr
        write_u32_leb(&mut s, seg.bytes.len() as u32);
        let bytes_base = s.len() as u32;
        for r in &seg.relocs {
            relocs.push(WasmReloc {
                kind: r.kind,
                offset: bytes_base + r.offset,
                index: r.index,
                addend: r.addend,
            });
        }
        s.extend_from_slice(&seg.bytes);
    }
    write_section(out, section::DATA, &s);
    relocs
}

fn write_linking_section(out: &mut Vec<u8>, build: &WasmBuild) {
    let mut payload = Vec::new();
    write_u32_leb(&mut payload, LINKING_VERSION);

    if !build.seg_infos.is_empty() {
        let mut sub = Vec::new();
        write_u32_leb(&mut sub, build.seg_infos.len() as u32);
        for info in &build.seg_infos {
            write_name(&mut sub, &info.name);
            write_u32_leb(&mut sub, info.align_log2);
            write_u32_leb(&mut sub, info.flags);
        }
        payload.push(subsec::SEGMENT_INFO);
        write_u32_leb(&mut payload, sub.len() as u32);
        payload.extend_from_slice(&sub);
    }

    if !build.init_funcs.is_empty() {
        let mut sub = Vec::new();
        write_u32_leb(&mut sub, build.init_funcs.len() as u32);
        for init in &build.init_funcs {
            write_u32_leb(&mut sub, init.priority);
            write_u32_leb(&mut sub, init.sym_index);
        }
        payload.push(subsec::INIT_FUNCS);
        write_u32_leb(&mut payload, sub.len() as u32);
        payload.extend_from_slice(&sub);
    }

    if !build.reloc_syms.is_empty() {
        let mut sub = Vec::new();
        write_u32_leb(&mut sub, build.reloc_syms.len() as u32);
        for sym in &build.reloc_syms {
            sub.push(sym.kind);
            write_u32_leb(&mut sub, sym.flags);
            let undef = (sym.flags & sym_flag::UNDEFINED) != 0;
            let explicit = (sym.flags & sym_flag::EXPLICIT_NAME) != 0;
            if sym.kind == sym_kind::DATA {
                write_name(&mut sub, &sym.name);
                if !undef {
                    write_u32_leb(&mut sub, sym.data_seg);
                    write_u32_leb(&mut sub, sym.data_off);
                    write_u32_leb(&mut sub, sym.data_size);
                }
            } else {
                write_u32_leb(&mut sub, sym.elem_index);
                if !undef || explicit {
                    write_name(&mut sub, &sym.name);
                }
            }
        }
        payload.push(subsec::SYMBOL_TABLE);
        write_u32_leb(&mut payload, sub.len() as u32);
        payload.extend_from_slice(&sub);
    }

    write_custom_section(out, "linking", &payload);
}

fn write_reloc_section(
    out: &mut Vec<u8>,
    name: &str,
    target_sec_idx: u32,
    relocs: &[WasmReloc],
) {
    let mut payload = Vec::new();
    write_u32_leb(&mut payload, target_sec_idx);
    write_u32_leb(&mut payload, relocs.len() as u32);
    for r in relocs {
        payload.push(r.kind);
        write_u32_leb(&mut payload, r.offset);
        write_u32_leb(&mut payload, r.index);
        if reloc_has_addend(r.kind) {
            write_i32_leb(&mut payload, r.addend);
        }
    }
    write_custom_section(out, name, &payload);
}

fn write_i32_global(out: &mut Vec<u8>, mutable: bool, init: i32) {
    out.push(ValType::I32.byte());
    out.push(u8::from(mutable));
    out.push(0x41); // i32.const
    write_i32_leb(out, init);
    out.push(0x0B); // end
}

fn write_name_section(out: &mut Vec<u8>, build: &WasmBuild) {
    let total = build.imports.len() + build.funcs.len();
    if total == 0 {
        return;
    }
    let mut sub = Vec::new();
    write_u32_leb(&mut sub, total as u32);
    for (i, imp) in build.imports.iter().enumerate() {
        write_u32_leb(&mut sub, i as u32);
        write_name(&mut sub, &imp.local_name);
    }
    let base = build.imports.len();
    for (i, f) in build.funcs.iter().enumerate() {
        write_u32_leb(&mut sub, (base + i) as u32);
        write_name(&mut sub, &f.name);
    }
    let mut payload = Vec::new();
    payload.push(0x01); // function names subsection
    write_u32_leb(&mut payload, sub.len() as u32);
    payload.extend_from_slice(&sub);
    write_custom_section(out, "name", &payload);
}
