//! Deterministic structured WebAssembly Text (`.wat`) renderer for `-S`
//! listings and `.wasm32.wat` snapshots.
//!
//! Decodes each function's emitted Wasm 2.0 bytecode stream directly so the
//! text listing is a single-source-of-truth view of the emitted `.wasm` binary.

use alloc::fmt::Write;
use alloc::string::String;
use alloc::vec::Vec;

use super::WasmBuild;
use super::encode::{ValType, desc};

/// Render `build` as a deterministic, indented WebAssembly Text module.
pub(crate) fn render(build: &WasmBuild) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "(module");

    for (i, ty) in build.types.iter().enumerate() {
        let _ = write!(out, "  (type (;{i};) (func");
        if !ty.params.is_empty() {
            let _ = write!(out, " (param");
            for p in &ty.params {
                let _ = write!(out, " {}", p.wat_name());
            }
            let _ = write!(out, ")");
        }
        if !ty.results.is_empty() {
            let _ = write!(out, " (result");
            for r in &ty.results {
                let _ = write!(out, " {}", r.wat_name());
            }
            let _ = write!(out, ")");
        }
        let _ = writeln!(out, "))");
    }

    for (i, imp) in build.imports.iter().enumerate() {
        let _ = writeln!(
            out,
            "  (import \"{}\" \"{}\" (func ${} (;{i};) (type {})))",
            imp.module, imp.field, imp.local_name, imp.type_idx
        );
    }

    let mut func_names: Vec<&str> = Vec::with_capacity(build.imports.len() + build.funcs.len());
    for imp in &build.imports {
        func_names.push(&imp.local_name);
    }
    for f in &build.funcs {
        func_names.push(&f.name);
    }

    let ptr_ty = if build.is_wasm64 { "i64" } else { "i32" };
    let ptr_const = if build.is_wasm64 {
        "i64.const"
    } else {
        "i32.const"
    };

    if !build.table_elems.is_empty() || build.has_indirect_call {
        let sz = build.table_elems.len() + 1;
        if build.is_wasm64 {
            let _ = writeln!(out, "  (table (;0;) i64 {sz} funcref)");
        } else {
            let _ = writeln!(out, "  (table (;0;) {sz} funcref)");
        }
    }
    if !build.import_memory {
        let _ = write!(out, "  (memory (;0;)");
        if build.is_wasm64 {
            let _ = write!(out, " i64");
        }
        let _ = write!(out, " {}", build.initial_pages);
        if let Some(max) = build.max_pages {
            let _ = write!(out, " {max}");
        }
        if build.shared_memory {
            let _ = write!(out, " shared");
        }
        let _ = writeln!(out, ")");
    }
    for (i, &ty_idx) in build.tags.iter().enumerate() {
        let _ = writeln!(out, "  (tag (;{i};) (type {ty_idx}))");
    }
    let _ = writeln!(
        out,
        "  (global $__stack_pointer (;0;) (mut {ptr_ty}) ({ptr_const} {}))",
        build.stack_top
    );
    let _ = writeln!(
        out,
        "  (global $__data_end (;1;) {ptr_ty} ({ptr_const} {}))",
        build.data_end
    );
    let _ = writeln!(
        out,
        "  (global $__heap_base (;2;) {ptr_ty} ({ptr_const} {}))",
        build.heap_base
    );
    if build.shared_memory {
        let _ = writeln!(
            out,
            "  (global $__tls_base (;3;) (mut {ptr_ty}) ({ptr_const} {}))",
            build.tls_base
        );
        let _ = writeln!(
            out,
            "  (global $__tls_size (;4;) {ptr_ty} ({ptr_const} {}))",
            build.tls_size
        );
        let _ = writeln!(
            out,
            "  (global $__tls_align (;5;) {ptr_ty} ({ptr_const} {}))",
            build.tls_align
        );
    }

    for exp in &build.exports {
        let kind = match exp.kind {
            desc::FUNC => "func",
            desc::TABLE => "table",
            desc::MEMORY => "memory",
            desc::GLOBAL => "global",
            desc::TAG => "tag",
            _ => "func",
        };
        let _ = writeln!(out, "  (export \"{}\" ({kind} {}))", exp.name, exp.index);
    }

    if !build.table_elems.is_empty() {
        let _ = write!(out, "  (elem (;0;) ({ptr_const} 1) func");
        for &idx in &build.table_elems {
            let name = func_names.get(idx as usize).copied().unwrap_or("");
            let _ = write!(out, " ${name}");
        }
        let _ = writeln!(out, ")");
    }

    let import_count = build.imports.len();
    for (i, f) in build.funcs.iter().enumerate() {
        let fn_idx = import_count + i;
        let ty = &build.types[f.type_idx as usize];
        let _ = write!(
            out,
            "  (func ${} (;{fn_idx};) (type {})",
            f.name, f.type_idx
        );
        if !ty.params.is_empty() {
            let _ = write!(out, " (param");
            for p in &ty.params {
                let _ = write!(out, " {}", p.wat_name());
            }
            let _ = write!(out, ")");
        }
        if !ty.results.is_empty() {
            let _ = write!(out, " (result");
            for r in &ty.results {
                let _ = write!(out, " {}", r.wat_name());
            }
            let _ = write!(out, ")");
        }
        let _ = writeln!(out);
        for &(count, ltype) in &f.locals {
            let _ = write!(out, "    (local");
            for _ in 0..count {
                let _ = write!(out, " {}", ltype.wat_name());
            }
            let _ = writeln!(out, ")");
        }
        disassemble_body(&f.body, &func_names, &mut out);
        let _ = writeln!(out, "  )");
    }

    for (i, seg) in build.data_segments.iter().enumerate() {
        if seg.passive {
            let _ = write!(out, "  (data (;{i};) \"");
        } else {
            let _ = write!(out, "  (data (;{i};) ({ptr_const} {}) \"", seg.offset);
        }
        for &b in &seg.bytes {
            if b.is_ascii_graphic() && b != b'"' && b != b'\\' {
                out.push(b as char);
            } else {
                let _ = write!(out, "\\{b:02x}");
            }
        }
        let _ = writeln!(out, "\") ;; {} bytes", seg.bytes.len());
    }

    let _ = writeln!(out, ")");
    out
}

fn disassemble_body(code: &[u8], func_names: &[&str], out: &mut String) {
    let mut pos = 0usize;
    let mut indent = 2usize;

    let write_indent = |out: &mut String, level: usize| {
        for _ in 0..level {
            out.push_str("  ");
        }
    };

    while pos < code.len() {
        let op = code[pos];
        pos += 1;
        match op {
            0x05 => {
                // else
                indent = indent.saturating_sub(1);
                write_indent(out, indent);
                let _ = writeln!(out, "else");
                indent += 1;
            }
            0x0B => {
                // end
                indent = indent.saturating_sub(1);
                write_indent(out, indent);
                let _ = writeln!(out, "end");
            }
            0x02..=0x04 => {
                let name = match op {
                    0x02 => "block",
                    0x03 => "loop",
                    _ => "if",
                };
                write_indent(out, indent);
                let _ = write!(out, "{name}");
                write_block_type(code, &mut pos, out);
                out.push('\n');
                indent += 1;
            }
            0x08 => {
                let tag = read_u32_leb(code, &mut pos);
                write_indent(out, indent);
                let _ = writeln!(out, "throw {tag}");
            }
            0x1F => {
                write_indent(out, indent);
                let _ = write!(out, "try_table");
                write_block_type(code, &mut pos, out);
                let ncatches = read_u32_leb(code, &mut pos);
                for _ in 0..ncatches {
                    if pos >= code.len() {
                        break;
                    }
                    let kind = code[pos];
                    pos += 1;
                    match kind {
                        0x00 => {
                            let tag = read_u32_leb(code, &mut pos);
                            let label = read_u32_leb(code, &mut pos);
                            let _ = write!(out, " (catch {tag} {label})");
                        }
                        0x01 => {
                            let tag = read_u32_leb(code, &mut pos);
                            let label = read_u32_leb(code, &mut pos);
                            let _ = write!(out, " (catch_ref {tag} {label})");
                        }
                        0x02 => {
                            let label = read_u32_leb(code, &mut pos);
                            let _ = write!(out, " (catch_all {label})");
                        }
                        0x03 => {
                            let label = read_u32_leb(code, &mut pos);
                            let _ = write!(out, " (catch_all_ref {label})");
                        }
                        _ => {}
                    }
                }
                out.push('\n');
                indent += 1;
            }
            0x0C | 0x0D => {
                let name = if op == 0x0C { "br" } else { "br_if" };
                let depth = read_u32_leb(code, &mut pos);
                write_indent(out, indent);
                let _ = writeln!(out, "{name} {depth}");
            }
            0x0E => {
                let n = read_u32_leb(code, &mut pos) as usize;
                write_indent(out, indent);
                let _ = write!(out, "br_table");
                for _ in 0..n {
                    let t = read_u32_leb(code, &mut pos);
                    let _ = write!(out, " {t}");
                }
                let def = read_u32_leb(code, &mut pos);
                let _ = writeln!(out, " {def}");
            }
            0x10 | 0x12 => {
                let idx = read_u32_leb(code, &mut pos);
                let mnem = if op == 0x10 { "call" } else { "return_call" };
                write_indent(out, indent);
                if let Some(name) = func_names.get(idx as usize) {
                    let _ = writeln!(out, "{mnem} ${name}");
                } else {
                    let _ = writeln!(out, "{mnem} {idx}");
                }
            }
            0x11 | 0x13 => {
                let ty = read_u32_leb(code, &mut pos);
                let tbl = read_u32_leb(code, &mut pos);
                let mnem = if op == 0x11 {
                    "call_indirect"
                } else {
                    "return_call_indirect"
                };
                write_indent(out, indent);
                let _ = writeln!(out, "{mnem} (type {ty}) ;; table {tbl}");
            }
            0x20..=0x24 => {
                let idx = read_u32_leb(code, &mut pos);
                write_indent(out, indent);
                match op {
                    0x20 => {
                        let _ = writeln!(out, "local.get {idx}");
                    }
                    0x21 => {
                        let _ = writeln!(out, "local.set {idx}");
                    }
                    0x22 => {
                        let _ = writeln!(out, "local.tee {idx}");
                    }
                    0x23 => {
                        let _ = writeln!(out, "global.get {}", global_label(idx));
                    }
                    _ => {
                        let _ = writeln!(out, "global.set {}", global_label(idx));
                    }
                }
            }
            0x28..=0x3E => {
                let align = read_u32_leb(code, &mut pos);
                let off = read_u64_leb(code, &mut pos);
                write_indent(out, indent);
                let mnem = mem_mnemonic(op);
                if off != 0 {
                    let _ = writeln!(out, "{mnem} offset={off} align={}", 1u32 << align);
                } else {
                    let _ = writeln!(out, "{mnem} align={}", 1u32 << align);
                }
            }
            0x3F | 0x40 => {
                if pos < code.len() {
                    pos += 1;
                }
                write_indent(out, indent);
                let _ = writeln!(
                    out,
                    "{}",
                    if op == 0x3F {
                        "memory.size"
                    } else {
                        "memory.grow"
                    }
                );
            }
            0x41 => {
                let v = read_i32_leb(code, &mut pos);
                write_indent(out, indent);
                let _ = writeln!(out, "i32.const {v}");
            }
            0x42 => {
                let v = read_i64_leb(code, &mut pos);
                write_indent(out, indent);
                let _ = writeln!(out, "i64.const {v}");
            }
            0x43 => {
                let bits = u32::from_le_bytes(code[pos..pos + 4].try_into().unwrap_or([0; 4]));
                pos += 4;
                write_indent(out, indent);
                let _ = writeln!(out, "f32.const 0x{bits:08x}");
            }
            0x44 => {
                let bits = u64::from_le_bytes(code[pos..pos + 8].try_into().unwrap_or([0; 8]));
                pos += 8;
                write_indent(out, indent);
                let _ = writeln!(out, "f64.const 0x{bits:016x}");
            }
            0xFC => {
                let sub = read_u32_leb(code, &mut pos);
                write_indent(out, indent);
                match sub {
                    0 => {
                        let _ = writeln!(out, "i32.trunc_sat_f32_s");
                    }
                    1 => {
                        let _ = writeln!(out, "i32.trunc_sat_f32_u");
                    }
                    2 => {
                        let _ = writeln!(out, "i32.trunc_sat_f64_s");
                    }
                    3 => {
                        let _ = writeln!(out, "i32.trunc_sat_f64_u");
                    }
                    4 => {
                        let _ = writeln!(out, "i64.trunc_sat_f32_s");
                    }
                    5 => {
                        let _ = writeln!(out, "i64.trunc_sat_f32_u");
                    }
                    6 => {
                        let _ = writeln!(out, "i64.trunc_sat_f64_s");
                    }
                    7 => {
                        let _ = writeln!(out, "i64.trunc_sat_f64_u");
                    }
                    8 => {
                        let seg = read_u32_leb(code, &mut pos);
                        let _mem = read_u32_leb(code, &mut pos);
                        let _ = writeln!(out, "memory.init {seg}");
                    }
                    9 => {
                        let seg = read_u32_leb(code, &mut pos);
                        let _ = writeln!(out, "data.drop {seg}");
                    }
                    10 => {
                        pos += 2;
                        let _ = writeln!(out, "memory.copy");
                    }
                    11 => {
                        pos += 1;
                        let _ = writeln!(out, "memory.fill");
                    }
                    _ => {
                        let _ = writeln!(out, "misc.0x{sub:x}");
                    }
                }
            }
            0xFD => {
                let sub = read_u32_leb(code, &mut pos);
                write_indent(out, indent);
                disassemble_simd(sub, code, &mut pos, out);
            }
            0xFE => {
                let sub = read_u32_leb(code, &mut pos);
                write_indent(out, indent);
                disassemble_atomic(sub, code, &mut pos, out);
            }
            _ => {
                write_indent(out, indent);
                let _ = writeln!(out, "{}", simple_mnemonic(op));
            }
        }
    }
}

fn global_label(idx: u32) -> &'static str {
    match idx {
        0 => "$__stack_pointer",
        1 => "$__data_end",
        2 => "$__heap_base",
        3 => "$__tls_base",
        4 => "$__tls_size",
        5 => "$__tls_align",
        _ => "$g",
    }
}

fn write_block_type(code: &[u8], pos: &mut usize, out: &mut String) {
    if *pos >= code.len() {
        return;
    }
    let b = code[*pos];
    match b {
        0x40 => *pos += 1,
        x if x == ValType::I32.byte() => {
            *pos += 1;
            let _ = write!(out, " (result i32)");
        }
        x if x == ValType::I64.byte() => {
            *pos += 1;
            let _ = write!(out, " (result i64)");
        }
        x if x == ValType::F32.byte() => {
            *pos += 1;
            let _ = write!(out, " (result f32)");
        }
        x if x == ValType::F64.byte() => {
            *pos += 1;
            let _ = write!(out, " (result f64)");
        }
        x if x == ValType::V128.byte() => {
            *pos += 1;
            let _ = write!(out, " (result v128)");
        }
        _ => {
            let idx = read_i64_leb(code, pos);
            if idx >= 0 {
                let _ = write!(out, " (type {idx})");
            }
        }
    }
}

fn read_u64_leb(code: &[u8], pos: &mut usize) -> u64 {
    let mut res = 0u64;
    let mut shift = 0u32;
    while *pos < code.len() {
        let b = code[*pos];
        *pos += 1;
        if shift < 64 {
            res |= u64::from(b & 0x7F).wrapping_shl(shift);
        }
        if b & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    res
}

fn read_u32_leb(code: &[u8], pos: &mut usize) -> u32 {
    let mut res = 0u32;
    let mut shift = 0u32;
    while *pos < code.len() {
        let b = code[*pos];
        *pos += 1;
        if shift < 32 {
            res |= u32::from(b & 0x7F).wrapping_shl(shift);
        }
        if b & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    res
}

fn read_i32_leb(code: &[u8], pos: &mut usize) -> i32 {
    let mut res = 0i32;
    let mut shift = 0u32;
    while *pos < code.len() {
        let b = code[*pos];
        *pos += 1;
        if shift < 32 {
            res |= i32::from(b & 0x7F).wrapping_shl(shift);
        }
        shift += 7;
        if b & 0x80 == 0 {
            if shift < 32 && (b & 0x40) != 0 {
                res |= !0i32 << shift;
            }
            break;
        }
    }
    res
}

fn read_i64_leb(code: &[u8], pos: &mut usize) -> i64 {
    let mut res = 0i64;
    let mut shift = 0u32;
    while *pos < code.len() {
        let b = code[*pos];
        *pos += 1;
        if shift < 64 {
            res |= i64::from(b & 0x7F).wrapping_shl(shift);
        }
        shift += 7;
        if b & 0x80 == 0 {
            if shift < 64 && (b & 0x40) != 0 {
                res |= !0i64 << shift;
            }
            break;
        }
    }
    res
}

fn mem_mnemonic(op: u8) -> &'static str {
    match op {
        0x28 => "i32.load",
        0x29 => "i64.load",
        0x2A => "f32.load",
        0x2B => "f64.load",
        0x2C => "i32.load8_s",
        0x2D => "i32.load8_u",
        0x2E => "i32.load16_s",
        0x2F => "i32.load16_u",
        0x30 => "i64.load8_s",
        0x31 => "i64.load8_u",
        0x32 => "i64.load16_s",
        0x33 => "i64.load16_u",
        0x34 => "i64.load32_s",
        0x35 => "i64.load32_u",
        0x36 => "i32.store",
        0x37 => "i64.store",
        0x38 => "f32.store",
        0x39 => "f64.store",
        0x3A => "i32.store8",
        0x3B => "i32.store16",
        0x3C => "i64.store8",
        0x3D => "i64.store16",
        0x3E => "i64.store32",
        _ => "mem.unknown",
    }
}

fn simple_mnemonic(op: u8) -> &'static str {
    match op {
        0x00 => "unreachable",
        0x01 => "nop",
        0x0F => "return",
        0x1A => "drop",
        0x1B => "select",
        0x45 => "i32.eqz",
        0x46 => "i32.eq",
        0x47 => "i32.ne",
        0x48 => "i32.lt_s",
        0x49 => "i32.lt_u",
        0x4A => "i32.gt_s",
        0x4B => "i32.gt_u",
        0x4C => "i32.le_s",
        0x4D => "i32.le_u",
        0x4E => "i32.ge_s",
        0x4F => "i32.ge_u",
        0x50 => "i64.eqz",
        0x51 => "i64.eq",
        0x52 => "i64.ne",
        0x53 => "i64.lt_s",
        0x54 => "i64.lt_u",
        0x55 => "i64.gt_s",
        0x56 => "i64.gt_u",
        0x57 => "i64.le_s",
        0x58 => "i64.le_u",
        0x59 => "i64.ge_s",
        0x5A => "i64.ge_u",
        0x5B => "f32.eq",
        0x5C => "f32.ne",
        0x5D => "f32.lt",
        0x5E => "f32.gt",
        0x5F => "f32.le",
        0x60 => "f32.ge",
        0x61 => "f64.eq",
        0x62 => "f64.ne",
        0x63 => "f64.lt",
        0x64 => "f64.gt",
        0x65 => "f64.le",
        0x66 => "f64.ge",
        0x67 => "i32.clz",
        0x68 => "i32.ctz",
        0x69 => "i32.popcnt",
        0x6A => "i32.add",
        0x6B => "i32.sub",
        0x6C => "i32.mul",
        0x6D => "i32.div_s",
        0x6E => "i32.div_u",
        0x6F => "i32.rem_s",
        0x70 => "i32.rem_u",
        0x71 => "i32.and",
        0x72 => "i32.or",
        0x73 => "i32.xor",
        0x74 => "i32.shl",
        0x75 => "i32.shr_s",
        0x76 => "i32.shr_u",
        0x77 => "i32.rotl",
        0x78 => "i32.rotr",
        0x79 => "i64.clz",
        0x7A => "i64.ctz",
        0x7B => "i64.popcnt",
        0x7C => "i64.add",
        0x7D => "i64.sub",
        0x7E => "i64.mul",
        0x7F => "i64.div_s",
        0x80 => "i64.div_u",
        0x81 => "i64.rem_s",
        0x82 => "i64.rem_u",
        0x83 => "i64.and",
        0x84 => "i64.or",
        0x85 => "i64.xor",
        0x86 => "i64.shl",
        0x87 => "i64.shr_s",
        0x88 => "i64.shr_u",
        0x89 => "i64.rotl",
        0x8A => "i64.rotr",
        0x8B => "f32.abs",
        0x8C => "f32.neg",
        0x8D => "f32.ceil",
        0x8E => "f32.floor",
        0x8F => "f32.trunc",
        0x91 => "f32.sqrt",
        0x92 => "f32.add",
        0x93 => "f32.sub",
        0x94 => "f32.mul",
        0x95 => "f32.div",
        0x99 => "f64.abs",
        0x9A => "f64.neg",
        0x9B => "f64.ceil",
        0x9C => "f64.floor",
        0x9D => "f64.trunc",
        0x9F => "f64.sqrt",
        0xA0 => "f64.add",
        0xA1 => "f64.sub",
        0xA2 => "f64.mul",
        0xA3 => "f64.div",
        0xA7 => "i32.wrap_i64",
        0xAC => "i64.extend_i32_s",
        0xAD => "i64.extend_i32_u",
        0xB2 => "f32.convert_i32_s",
        0xB3 => "f32.convert_i32_u",
        0xB4 => "f32.convert_i64_s",
        0xB5 => "f32.convert_i64_u",
        0xB6 => "f32.demote_f64",
        0xB7 => "f64.convert_i32_s",
        0xB8 => "f64.convert_i32_u",
        0xB9 => "f64.convert_i64_s",
        0xBA => "f64.convert_i64_u",
        0xBB => "f64.promote_f32",
        0xBC => "i32.reinterpret_f32",
        0xBD => "i64.reinterpret_f64",
        0xBE => "f32.reinterpret_i32",
        0xBF => "f64.reinterpret_i64",
        0xC0 => "i32.extend8_s",
        0xC1 => "i32.extend16_s",
        0xC2 => "i64.extend8_s",
        0xC3 => "i64.extend16_s",
        0xC4 => "i64.extend32_s",
        _ => "op.unknown",
    }
}

fn disassemble_simd(sub: u32, code: &[u8], pos: &mut usize, out: &mut String) {
    match sub {
        0x00 | 0x0B => {
            let align = read_u32_leb(code, pos);
            let offset = read_u64_leb(code, pos);
            let name = if sub == 0x00 {
                "v128.load"
            } else {
                "v128.store"
            };
            let _ = write!(out, "{name}");
            if offset != 0 {
                let _ = write!(out, " offset={offset}");
            }
            if align != 4 {
                let _ = write!(out, " align={}", 1u32 << align);
            }
            out.push('\n');
        }
        0x0C => {
            let mut lo = [0u8; 8];
            let mut hi = [0u8; 8];
            if *pos + 16 <= code.len() {
                lo.copy_from_slice(&code[*pos..*pos + 8]);
                hi.copy_from_slice(&code[*pos + 8..*pos + 16]);
                *pos += 16;
            }
            let _ = writeln!(
                out,
                "v128.const i64x2 0x{:016x} 0x{:016x}",
                u64::from_le_bytes(lo),
                u64::from_le_bytes(hi),
            );
        }
        0x0D => {
            let _ = write!(out, "i8x16.shuffle");
            if *pos + 16 <= code.len() {
                for i in 0..16 {
                    let _ = write!(out, " {}", code[*pos + i]);
                }
                *pos += 16;
            }
            out.push('\n');
        }
        0x15..=0x22 => {
            let lane = if *pos < code.len() {
                let l = code[*pos];
                *pos += 1;
                l
            } else {
                0
            };
            let mnem = match sub {
                0x15 => "i8x16.extract_lane_s",
                0x16 => "i8x16.extract_lane_u",
                0x17 => "i8x16.replace_lane",
                0x18 => "i16x8.extract_lane_s",
                0x19 => "i16x8.extract_lane_u",
                0x1A => "i16x8.replace_lane",
                0x1B => "i32x4.extract_lane",
                0x1C => "i32x4.replace_lane",
                0x1D => "i64x2.extract_lane",
                0x1E => "i64x2.replace_lane",
                0x1F => "f32x4.extract_lane",
                0x20 => "f32x4.replace_lane",
                0x21 => "f64x2.extract_lane",
                _ => "f64x2.replace_lane",
            };
            let _ = writeln!(out, "{mnem} {lane}");
        }
        _ => {
            let mnem = match sub {
                0x0E => "i8x16.swizzle",
                0x0F => "i8x16.splat",
                0x10 => "i16x8.splat",
                0x11 => "i32x4.splat",
                0x12 => "i64x2.splat",
                0x13 => "f32x4.splat",
                0x14 => "f64x2.splat",
                0x23 => "i8x16.eq",
                0x24 => "i8x16.ne",
                0x25 => "i8x16.lt_s",
                0x26 => "i8x16.lt_u",
                0x27 => "i8x16.gt_s",
                0x28 => "i8x16.gt_u",
                0x29 => "i8x16.le_s",
                0x2A => "i8x16.le_u",
                0x2B => "i8x16.ge_s",
                0x2C => "i8x16.ge_u",
                0x2D => "i16x8.eq",
                0x2E => "i16x8.ne",
                0x2F => "i16x8.lt_s",
                0x30 => "i16x8.lt_u",
                0x31 => "i16x8.gt_s",
                0x32 => "i16x8.gt_u",
                0x33 => "i16x8.le_s",
                0x34 => "i16x8.le_u",
                0x35 => "i16x8.ge_s",
                0x36 => "i16x8.ge_u",
                0x37 => "i32x4.eq",
                0x38 => "i32x4.ne",
                0x39 => "i32x4.lt_s",
                0x3A => "i32x4.lt_u",
                0x3B => "i32x4.gt_s",
                0x3C => "i32x4.gt_u",
                0x3D => "i32x4.le_s",
                0x3E => "i32x4.le_u",
                0x3F => "i32x4.ge_s",
                0x40 => "i32x4.ge_u",
                0x41 => "f32x4.eq",
                0x42 => "f32x4.ne",
                0x43 => "f32x4.lt",
                0x44 => "f32x4.gt",
                0x45 => "f32x4.le",
                0x46 => "f32x4.ge",
                0x47 => "f64x2.eq",
                0x48 => "f64x2.ne",
                0x49 => "f64x2.lt",
                0x4A => "f64x2.gt",
                0x4B => "f64x2.le",
                0x4C => "f64x2.ge",
                0x4D => "v128.not",
                0x4E => "v128.and",
                0x4F => "v128.andnot",
                0x50 => "v128.or",
                0x51 => "v128.xor",
                0x52 => "v128.bitselect",
                0x53 => "v128.any_true",
                0x60 => "i8x16.abs",
                0x61 => "i8x16.neg",
                0x6B => "i8x16.shl",
                0x6C => "i8x16.shr_s",
                0x6D => "i8x16.shr_u",
                0x6E => "i8x16.add",
                0x71 => "i8x16.sub",
                0x7C => "i16x8.extadd_pairwise_i8x16_s",
                0x7D => "i16x8.extadd_pairwise_i8x16_u",
                0x7E => "i32x4.extadd_pairwise_i16x8_s",
                0x7F => "i32x4.extadd_pairwise_i16x8_u",
                0x80 => "i16x8.abs",
                0x81 => "i16x8.neg",
                0x8B => "i16x8.shl",
                0x8C => "i16x8.shr_s",
                0x8D => "i16x8.shr_u",
                0x8E => "i16x8.add",
                0x91 => "i16x8.sub",
                0x95 => "i16x8.mul",
                0x9C => "i16x8.extmul_low_i8x16_s",
                0x9D => "i16x8.extmul_high_i8x16_s",
                0x9E => "i16x8.extmul_low_i8x16_u",
                0x9F => "i16x8.extmul_high_i8x16_u",
                0xA0 => "i32x4.abs",
                0xA1 => "i32x4.neg",
                0xAB => "i32x4.shl",
                0xAC => "i32x4.shr_s",
                0xAD => "i32x4.shr_u",
                0xAE => "i32x4.add",
                0xB1 => "i32x4.sub",
                0xB5 => "i32x4.mul",
                0xC0 => "i64x2.abs",
                0xC1 => "i64x2.neg",
                0xC7 => "i64x2.extend_low_i32x4_s",
                0xC8 => "i64x2.extend_high_i32x4_s",
                0xC9 => "i64x2.extend_low_i32x4_u",
                0xCA => "i64x2.extend_high_i32x4_u",
                0xCB => "i64x2.shl",
                0xCC => "i64x2.shr_s",
                0xCD => "i64x2.shr_u",
                0xCE => "i64x2.add",
                0xD1 => "i64x2.sub",
                0xD5 => "i64x2.mul",
                0xD6 => "i64x2.eq",
                0xD7 => "i64x2.ne",
                0xD8 => "i64x2.lt_s",
                0xD9 => "i64x2.gt_s",
                0xDA => "i64x2.le_s",
                0xDB => "i64x2.ge_s",
                0xE0 => "f32x4.abs",
                0xE1 => "f32x4.neg",
                0xE3 => "f32x4.sqrt",
                0xE4 => "f32x4.add",
                0xE5 => "f32x4.sub",
                0xE6 => "f32x4.mul",
                0xE7 => "f32x4.div",
                0xEC => "f64x2.abs",
                0xED => "f64x2.neg",
                0xEF => "f64x2.sqrt",
                0xF0 => "f64x2.add",
                0xF1 => "f64x2.sub",
                0xF2 => "f64x2.mul",
                0xF3 => "f64x2.div",
                0xFA => "f32x4.convert_i32x4_s",
                0xFB => "f32x4.convert_i32x4_u",
                0xFE => "f64x2.convert_low_i32x4_s",
                0xFF => "f64x2.convert_low_i32x4_u",
                _ => {
                    let _ = writeln!(out, "simd.0x{sub:x}");
                    return;
                }
            };
            let _ = writeln!(out, "{mnem}");
        }
    }
}

fn disassemble_atomic(sub: u32, code: &[u8], pos: &mut usize, out: &mut String) {
    if sub == 0x03 {
        if *pos < code.len() {
            *pos += 1;
        }
        let _ = writeln!(out, "atomic.fence");
        return;
    }
    let align = read_u32_leb(code, pos);
    let offset = read_u64_leb(code, pos);
    let write_memarg = |out: &mut String| {
        if offset != 0 {
            let _ = write!(out, " offset={offset}");
        }
        let _ = writeln!(out, " align={}", 1u32 << align);
    };
    match sub {
        0x00 => {
            let _ = write!(out, "memory.atomic.notify");
            write_memarg(out);
        }
        0x01 => {
            let _ = write!(out, "memory.atomic.wait32");
            write_memarg(out);
        }
        0x02 => {
            let _ = write!(out, "memory.atomic.wait64");
            write_memarg(out);
        }
        0x10..=0x1D => {
            let mnem = match sub {
                0x10 => "i32.atomic.load",
                0x11 => "i64.atomic.load",
                0x12 => "i32.atomic.load8_u",
                0x13 => "i32.atomic.load16_u",
                0x14 => "i64.atomic.load8_u",
                0x15 => "i64.atomic.load16_u",
                0x16 => "i64.atomic.load32_u",
                0x17 => "i32.atomic.store",
                0x18 => "i64.atomic.store",
                0x19 => "i32.atomic.store8",
                0x1A => "i32.atomic.store16",
                0x1B => "i64.atomic.store8",
                0x1C => "i64.atomic.store16",
                _ => "i64.atomic.store32",
            };
            let _ = write!(out, "{mnem}");
            write_memarg(out);
        }
        0x1E..=0x4E => {
            const OPS: [&str; 7] = ["add", "sub", "and", "or", "xor", "xchg", "cmpxchg"];
            const SLOTS: [(&str, &str); 7] = [
                ("i32", ""),
                ("i64", ""),
                ("i32", "8"),
                ("i32", "16"),
                ("i64", "8"),
                ("i64", "16"),
                ("i64", "32"),
            ];
            let op_name = OPS[((sub - 0x1E) / 7) as usize];
            let (ty, suf) = SLOTS[((sub - 0x1E) % 7) as usize];
            if suf.is_empty() {
                let _ = write!(out, "{ty}.atomic.rmw.{op_name}");
            } else {
                let _ = write!(out, "{ty}.atomic.rmw{suf}.{op_name}_u");
            }
            write_memarg(out);
        }
        _ => {
            let _ = writeln!(out, "atomic.0x{sub:x}");
        }
    }
}
