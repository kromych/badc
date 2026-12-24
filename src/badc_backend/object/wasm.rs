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

use crate::badc_codegen::wasm::debug::{WasmDwarfRelocCtx, WasmRawDwarf, emit_wasm_dwarf};
use crate::badc_codegen::wasm::encode::{
    ValType, desc, section, write_custom_section, write_i32_leb, write_i64_leb, write_name,
    write_section, write_u32_leb, write_u64_leb,
};
use crate::badc_codegen::wasm::reloc::{
    LINKING_VERSION, WasmReloc, WasmSym, reloc_has_addend, subsec, sym_flag, sym_kind,
};
use crate::badc_codegen::wasm::{WASM_PAGE_SIZE, WasmBuild, WasmFunc};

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
            write_limits(
                &mut s,
                build.initial_pages,
                build.max_pages,
                build.shared_memory,
                build.is_wasm64,
            );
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
        write_limits(
            &mut s,
            (build.table_elems.len() + 1) as u32,
            None,
            false,
            build.is_wasm64,
        );
        write_section(&mut out, section::TABLE, &s);
    }

    // Section 5: Memory (omitted when `--import-memory` is active)
    if !build.import_memory {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1);
        write_limits(
            &mut s,
            build.initial_pages,
            build.max_pages,
            build.shared_memory,
            build.is_wasm64,
        );
        write_section(&mut out, section::MEMORY, &s);
    }

    // Section 13: Tag (must precede Global/Export per Wasm Exception Handling spec)
    write_tag_section(&mut out, build);

    // Section 6: Global (`$__stack_pointer`, `$__data_end`, `$__heap_base`,
    // plus `$__tls_base`, `$__tls_size`, `$__tls_align` when `-matomics` is active)
    {
        let mut s = Vec::new();
        let count = if build.shared_memory { 6 } else { 3 };
        write_u32_leb(&mut s, count);
        write_ptr_global(&mut s, build.is_wasm64, true, u64::from(build.stack_top));
        write_ptr_global(&mut s, build.is_wasm64, false, u64::from(build.data_end));
        write_ptr_global(&mut s, build.is_wasm64, false, u64::from(build.heap_base));
        if build.shared_memory {
            write_ptr_global(&mut s, build.is_wasm64, true, u64::from(build.tls_base));
            write_ptr_global(&mut s, build.is_wasm64, false, u64::from(build.tls_size));
            write_ptr_global(&mut s, build.is_wasm64, false, u64::from(build.tls_align));
        }
        write_section(&mut out, section::GLOBAL, &s);
    }

    // Section 7: Export
    write_export_section(&mut out, build);

    // Section 9: Element (active segment populating `table 0` at offset 1)
    if !build.table_elems.is_empty() {
        let mut s = Vec::new();
        write_u32_leb(&mut s, 1);
        write_u32_leb(&mut s, 0);
        write_ptr_const_expr(&mut s, build.is_wasm64, 1);
        write_u32_leb(&mut s, build.table_elems.len() as u32);
        for &fn_idx in &build.table_elems {
            write_u32_leb(&mut s, fn_idx);
        }
        write_section(&mut out, section::ELEMENT, &s);
    }

    // Section 12: DataCount (required before Code when `memory.init` / passive segments exist)
    if build.data_segments.iter().any(|seg| seg.passive) {
        let mut s = Vec::new();
        write_u32_leb(&mut s, build.data_segments.len() as u32);
        write_section(&mut out, section::DATA_COUNT, &s);
    }

    // Section 10: Code
    let (_, func_spans) = write_code_section(&mut out, build);

    // Section 11: Data (active memory 0 segments)
    let _ = write_data_section(&mut out, build);

    // Optional DWARF 4 custom sections under `-g`.
    if let Some(ref raw) = build.raw_dwarf {
        write_raw_dwarf_sections(&mut out, raw);
    } else if let Some(ref unit) = build.debug_unit {
        let dwarf = emit_wasm_dwarf(unit, &build.funcs, &func_spans, None, build.is_wasm64);
        write_raw_dwarf_sections(&mut out, &dwarf.sections);
    }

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
            + build.global_imports.len();
        let mut s = Vec::new();
        write_u32_leb(&mut s, imp_count as u32);

        write_name(&mut s, "env");
        write_name(&mut s, "__linear_memory");
        s.push(desc::MEMORY);
        write_limits(
            &mut s,
            mem_pages,
            if build.shared_memory {
                Some(mem_pages.max(256))
            } else {
                None
            },
            build.shared_memory,
            build.is_wasm64,
        );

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
            write_limits(&mut s, 0, None, false, build.is_wasm64);
        }
        for (name, ty, mutable) in &build.global_imports {
            write_name(&mut s, "env");
            write_name(&mut s, name);
            s.push(desc::GLOBAL);
            s.push(ty.byte());
            s.push(u8::from(*mutable));
        }
        write_section(&mut out, section::IMPORT, &s);
        sec_idx += 1;
    }

    // Section 3: Function
    if write_function_section(&mut out, build) {
        sec_idx += 1;
    }

    // Section 13: Tag (must precede Export per Wasm EH spec)
    if write_tag_section(&mut out, build) {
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
    let (code_sec_idx, code_relocs, func_spans) = if !build.funcs.is_empty() {
        let idx = sec_idx;
        let (relocs, spans) = write_code_section(&mut out, build);
        sec_idx += 1;
        (Some(idx), relocs, spans)
    } else {
        (None, Vec::new(), Vec::new())
    };

    // Section 11: Data
    let (data_sec_idx, data_relocs) = if !build.data_segments.is_empty() {
        let idx = sec_idx;
        let relocs = write_data_section(&mut out, build);
        sec_idx += 1;
        (Some(idx), relocs)
    } else {
        (None, Vec::new())
    };

    // Optional DWARF 4 custom sections (emitted ahead of `linking` and `reloc.*`
    // so `SYMTAB_SECTION` entries and `reloc..debug_*` reference their exact section indices).
    let mut syms = build.reloc_syms.clone();
    let mut debug_info_sec_idx: Option<u32> = None;
    let mut debug_line_sec_idx: Option<u32> = None;
    let mut debug_info_relocs: Vec<WasmReloc> = Vec::new();
    let mut debug_line_relocs: Vec<WasmReloc> = Vec::new();
    if let Some(ref unit) = build.debug_unit {
        let abbrev_sec_idx = sec_idx;
        let str_sec_idx = sec_idx + 1;
        let line_sec_idx = sec_idx + 2;
        let info_sec_idx = sec_idx + 3;
        sec_idx += 4;

        let push_sec_sym = |syms: &mut Vec<WasmSym>, target_sec: u32| -> u32 {
            let id = syms.len() as u32;
            syms.push(WasmSym {
                kind: sym_kind::SECTION,
                flags: sym_flag::BINDING_LOCAL,
                name: alloc::string::String::new(),
                elem_index: target_sec,
                data_seg: 0,
                data_off: 0,
                data_size: 0,
            });
            id
        };
        let abbrev_sec_sym = push_sec_sym(&mut syms, abbrev_sec_idx);
        let str_sec_sym = push_sec_sym(&mut syms, str_sec_idx);
        let line_sec_sym = push_sec_sym(&mut syms, line_sec_idx);

        let imp_count = build.imports.len() as u32;
        let mut func_sym_by_def_idx = alloc::vec![None; build.funcs.len()];
        for (si, sym) in build.reloc_syms.iter().enumerate() {
            if sym.kind == sym_kind::FUNCTION
                && (sym.flags & sym_flag::UNDEFINED) == 0
                && let Some(def_i) = sym.elem_index.checked_sub(imp_count)
                && (def_i as usize) < func_sym_by_def_idx.len()
                && func_sym_by_def_idx[def_i as usize].is_none()
            {
                func_sym_by_def_idx[def_i as usize] = Some(si as u32);
            }
        }

        let rctx = WasmDwarfRelocCtx {
            abbrev_sec_sym,
            str_sec_sym,
            line_sec_sym,
            func_sym_by_def_idx: &func_sym_by_def_idx,
        };
        let dwarf = emit_wasm_dwarf(unit, &build.funcs, &func_spans, Some(rctx), build.is_wasm64);
        write_custom_section(&mut out, ".debug_abbrev", &dwarf.sections.debug_abbrev);
        write_custom_section(&mut out, ".debug_str", &dwarf.sections.debug_str);
        write_custom_section(&mut out, ".debug_line", &dwarf.sections.debug_line);
        write_custom_section(&mut out, ".debug_info", &dwarf.sections.debug_info);
        debug_line_sec_idx = Some(line_sec_idx);
        debug_info_sec_idx = Some(info_sec_idx);
        debug_info_relocs = dwarf.info_relocs;
        debug_line_relocs = dwarf.line_relocs;
    }
    let _ = sec_idx;

    // Custom section: `linking` v2
    write_linking_section(&mut out, build, &syms);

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

    // Custom sections: `reloc..debug_line`, `reloc..debug_info`
    if let Some(target_sec) = debug_line_sec_idx
        && !debug_line_relocs.is_empty()
    {
        write_reloc_section(
            &mut out,
            "reloc..debug_line",
            target_sec,
            &debug_line_relocs,
        );
    }
    if let Some(target_sec) = debug_info_sec_idx
        && !debug_info_relocs.is_empty()
    {
        write_reloc_section(
            &mut out,
            "reloc..debug_info",
            target_sec,
            &debug_info_relocs,
        );
    }

    // Custom section: `name`
    write_name_section(&mut out, build);

    out
}

fn write_limits(out: &mut Vec<u8>, min: u32, max: Option<u32>, shared: bool, is_64: bool) {
    let eff_max = if shared {
        Some(max.unwrap_or_else(|| min.max(256)))
    } else {
        max
    };
    let mut flags = 0u8;
    if eff_max.is_some() {
        flags |= 0x01;
    }
    if shared {
        flags |= 0x02;
    }
    if is_64 {
        flags |= 0x04;
    }
    out.push(flags);
    if is_64 {
        write_u64_leb(out, u64::from(min));
        if let Some(m) = eff_max {
            write_u64_leb(out, u64::from(m));
        }
    } else {
        write_u32_leb(out, min);
        if let Some(m) = eff_max {
            write_u32_leb(out, m);
        }
    }
}

fn write_tag_section(out: &mut Vec<u8>, build: &WasmBuild) -> bool {
    if build.tags.is_empty() {
        return false;
    }
    let mut s = Vec::new();
    write_u32_leb(&mut s, build.tags.len() as u32);
    for &ty_idx in &build.tags {
        s.push(0x00); // attribute = exception
        write_u32_leb(&mut s, ty_idx);
    }
    write_section(out, section::TAG, &s);
    true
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

/// Compute each function's `(body_start, body_end)` byte range relative to
/// the start of the `Code` section payload (immediately after each function's
/// body-size LEB128, matching `linking` v2 `R_WASM_FUNCTION_OFFSET_I32` and
/// [`write_code_section`]).
#[cfg_attr(not(feature = "linker"), allow(dead_code))]
pub(crate) fn code_section_func_spans(funcs: &[WasmFunc]) -> Vec<(u32, u32)> {
    let mut spans = Vec::with_capacity(funcs.len());
    if funcs.is_empty() {
        return spans;
    }
    let mut header_buf = Vec::new();
    write_u32_leb(&mut header_buf, funcs.len() as u32);
    let mut pos = header_buf.len() as u32;
    let mut locals_buf = Vec::new();
    for f in funcs {
        locals_buf.clear();
        write_u32_leb(&mut locals_buf, f.locals.len() as u32);
        for &(count, ty) in &f.locals {
            write_u32_leb(&mut locals_buf, count);
            locals_buf.push(ty.byte());
        }
        let body_len = (locals_buf.len() + f.body.len() + 1) as u32;
        header_buf.clear();
        write_u32_leb(&mut header_buf, body_len);
        pos += header_buf.len() as u32;
        spans.push((pos, pos + body_len));
        pos += body_len;
    }
    spans
}

fn write_raw_dwarf_sections(out: &mut Vec<u8>, raw: &WasmRawDwarf) {
    if !raw.debug_abbrev.is_empty() {
        write_custom_section(out, ".debug_abbrev", &raw.debug_abbrev);
    }
    if !raw.debug_str.is_empty() {
        write_custom_section(out, ".debug_str", &raw.debug_str);
    }
    if !raw.debug_line.is_empty() {
        write_custom_section(out, ".debug_line", &raw.debug_line);
    }
    if !raw.debug_info.is_empty() {
        write_custom_section(out, ".debug_info", &raw.debug_info);
    }
}

fn write_code_section(out: &mut Vec<u8>, build: &WasmBuild) -> (Vec<WasmReloc>, Vec<(u32, u32)>) {
    let mut relocs = Vec::new();
    let mut spans = Vec::with_capacity(build.funcs.len());
    if build.funcs.is_empty() {
        return (relocs, spans);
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
        spans.push((body_start_in_sec, body_start_in_sec + body_buf.len() as u32));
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
    (relocs, spans)
}

fn write_data_section(out: &mut Vec<u8>, build: &WasmBuild) -> Vec<WasmReloc> {
    let mut relocs = Vec::new();
    if build.data_segments.is_empty() {
        return relocs;
    }
    let mut s = Vec::new();
    write_u32_leb(&mut s, build.data_segments.len() as u32);
    for seg in &build.data_segments {
        if seg.passive {
            write_u32_leb(&mut s, 1); // passive segment
        } else {
            write_u32_leb(&mut s, 0); // active, memory 0
            write_ptr_const_expr(&mut s, build.is_wasm64, u64::from(seg.offset));
        }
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

fn write_linking_section(out: &mut Vec<u8>, build: &WasmBuild, syms: &[WasmSym]) {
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

    if !syms.is_empty() {
        let mut sub = Vec::new();
        write_u32_leb(&mut sub, syms.len() as u32);
        for sym in syms {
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
            } else if sym.kind == sym_kind::SECTION {
                write_u32_leb(&mut sub, sym.elem_index);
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

fn write_reloc_section(out: &mut Vec<u8>, name: &str, target_sec_idx: u32, relocs: &[WasmReloc]) {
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

fn write_ptr_const_expr(out: &mut Vec<u8>, is_64: bool, val: u64) {
    if is_64 {
        out.push(0x42); // i64.const
        write_i64_leb(out, val as i64);
    } else {
        out.push(0x41); // i32.const
        write_i32_leb(out, val as i32);
    }
    out.push(0x0B); // end
}

fn write_ptr_global(out: &mut Vec<u8>, is_64: bool, mutable: bool, init: u64) {
    out.push(if is_64 {
        ValType::I64.byte()
    } else {
        ValType::I32.byte()
    });
    out.push(u8::from(mutable));
    write_ptr_const_expr(out, is_64, init);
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
