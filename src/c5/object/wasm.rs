//! Standalone WebAssembly binary (`.wasm`) module writer (`no_std + alloc`).
//!
//! Serializes a [`WasmBuild`] into a valid WebAssembly 2.0 binary with:
//! Type (1), Import (2), Function (3), Table (4), Memory (5), Global (6),
//! Export (7), Element (9), Code (10), Data (11), and Custom `name` (0).

use alloc::vec::Vec;

use crate::c5::codegen::wasm::WasmBuild;
use crate::c5::codegen::wasm::encode::{
    ValType, desc, section, write_custom_section, write_i32_leb, write_name, write_section,
    write_u32_leb,
};

/// WebAssembly binary magic and version 1 header (`\0asm\x01\0\0\0`).
const WASM_HEADER: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

/// Serialize `build` into a standalone `.wasm` binary module.
pub(crate) fn write_wasm_module(build: &WasmBuild) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&WASM_HEADER);

    // Section 1: Type
    if !build.types.is_empty() {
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
        write_section(&mut out, section::TYPE, &s);
    }

    // Section 2: Import
    if !build.imports.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, build.imports.len() as u32);
        for imp in &build.imports {
            write_name(&mut s, &imp.module);
            write_name(&mut s, &imp.field);
            s.push(desc::FUNC);
            write_u32_leb(&mut s, imp.type_idx);
        }
        write_section(&mut out, section::IMPORT, &s);
    }

    // Section 3: Function
    if !build.funcs.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, build.funcs.len() as u32);
        for f in &build.funcs {
            write_u32_leb(&mut s, f.type_idx);
        }
        write_section(&mut out, section::FUNCTION, &s);
    }

    // Section 4: Table (slot 0 left null; slots 1..=N hold address-taken functions)
    if !build.table_elems.is_empty() || build.has_indirect_call {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1); // 1 table
        s.push(ValType::FuncRef.byte());
        s.push(0x00); // limits: min only
        write_u32_leb(&mut s, (build.table_elems.len() + 1) as u32);
        write_section(&mut out, section::TABLE, &s);
    }

    // Section 5: Memory (1 linear memory, initial_pages)
    {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1);
        s.push(0x00); // limits: min only
        write_u32_leb(&mut s, build.initial_pages);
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
    if !build.exports.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, build.exports.len() as u32);
        for exp in &build.exports {
            write_name(&mut s, &exp.name);
            s.push(exp.kind);
            write_u32_leb(&mut s, exp.index);
        }
        write_section(&mut out, section::EXPORT, &s);
    }

    // Section 9: Element (active segment populating `table 0` at offset 1)
    if !build.table_elems.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1); // 1 element segment
        write_u32_leb(&mut s, 0); // active, table 0, funcidx vec
        s.push(0x41); // i32.const 1
        write_i32_leb(&mut s, 1);
        s.push(0x0B); // end init expr
        write_u32_leb(&mut s, build.table_elems.len() as u32);
        for &fn_idx in &build.table_elems {
            write_u32_leb(&mut s, fn_idx);
        }
        write_section(&mut out, section::ELEMENT, &s);
    }

    // Section 10: Code
    if !build.funcs.is_empty() {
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
            body_buf.extend_from_slice(&f.body);
            body_buf.push(0x0B); // end of function
            write_u32_leb(&mut s, body_buf.len() as u32);
            s.extend_from_slice(&body_buf);
        }
        write_section(&mut out, section::CODE, &s);
    }

    // Section 11: Data (active memory 0 segments)
    if !build.data_segments.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, build.data_segments.len() as u32);
        for seg in &build.data_segments {
            write_u32_leb(&mut s, 0); // active, memory 0
            s.push(0x41); // i32.const offset
            write_i32_leb(&mut s, seg.offset as i32);
            s.push(0x0B); // end init expr
            write_u32_leb(&mut s, seg.bytes.len() as u32);
            s.extend_from_slice(&seg.bytes);
        }
        write_section(&mut out, section::DATA, &s);
    }

    // Custom section 0: `name` (function names for readable stack traces)
    write_name_section(&mut out, build);

    out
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
