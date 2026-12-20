//! Hosted `wasm32-wasi` tests: execution under Node.js (`node:wasi`),
//! DWARF 4 custom section verification and trap-to-source-line mapping, and the
//! hosted C fixture corpus parity sweep at `-O0` and `-O`.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::OnceLock;

use super::{Compiler, fixture_tables, load_fixture, unique_temp_path};
use crate::c5::codegen::{NativeOptions, OutputKind, Target};
use crate::c5::compiler::{AutoVarInit, CompileOptions};
use crate::c5::diag::Code;
use crate::c5::linker::{
    WasmLinkItem, WasmLinkOptions, WasmObject, link_wasm_items, parse_wasm_object,
};
use crate::c5::object::{Machine, dwarf_read, emit_native_reporting};
use crate::c5::runtime::embedded_runtime;

const NODE_WASI_HARNESS_JS: &str = r#"
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const readline = require('node:readline');
const { WASI } = require('node:wasi');

const nullInFd = fs.openSync('/dev/null', 'r');
const nullFd = fs.openSync('/dev/null', 'w');
const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });

rl.on('line', (line) => {
  if (!line) return;
  let req;
  try {
    req = JSON.parse(line);
  } catch (e) {
    process.stdout.write(JSON.stringify({ ok: false, kind: 'parse', msg: String(e) }) + '\n');
    return;
  }
  let outFd = nullFd;
  let errFd = nullFd;
  let outPath = null;
  let errPath = null;
  try {
    const bytes = Buffer.from(req.wasm, 'base64');
    if (!WebAssembly.validate(bytes)) {
      let detail = 'WebAssembly.validate returned false';
      try { new WebAssembly.Module(bytes); } catch (ce) { detail = ce.message || String(ce); }
      process.stdout.write(JSON.stringify({ ok: false, kind: 'CompileError', msg: detail }) + '\n');
      return;
    }
    if (req.capture) {
      const prefix = path.join(os.tmpdir(), 'badc-wasi-' + process.pid + '-' + Math.random().toString(36).slice(2));
      outPath = prefix + '.out';
      errPath = prefix + '.err';
      outFd = fs.openSync(outPath, 'w+');
      errFd = fs.openSync(errPath, 'w+');
    }
    const mod = new WebAssembly.Module(bytes);
    const wasi = new WASI({
      version: 'preview1',
      returnOnExit: true,
      args: Array.isArray(req.args) && req.args.length > 0 ? req.args : ['prog'],
      env: req.env && typeof req.env === 'object' ? req.env : {},
      preopens: req.preopens && typeof req.preopens === 'object' ? req.preopens : {},
      stdin: nullInFd,
      stdout: outFd,
      stderr: errFd,
    });
    const inst = new WebAssembly.Instance(mod, wasi.getImportObject());
    const exit = wasi.start(inst);
    let stdout = '';
    let stderr = '';
    if (req.capture) {
      fs.closeSync(outFd); outFd = nullFd;
      fs.closeSync(errFd); errFd = nullFd;
      stdout = fs.readFileSync(outPath, 'utf8');
      stderr = fs.readFileSync(errPath, 'utf8');
      try { fs.unlinkSync(outPath); } catch (_) {}
      try { fs.unlinkSync(errPath); } catch (_) {}
    }
    process.stdout.write(JSON.stringify({ ok: true, exit: exit | 0, stdout, stderr }) + '\n');
  } catch (e) {
    if (outFd !== nullFd) { try { fs.closeSync(outFd); } catch (_) {} }
    if (errFd !== nullFd) { try { fs.closeSync(errFd); } catch (_) {} }
    if (outPath) { try { fs.unlinkSync(outPath); } catch (_) {} }
    if (errPath) { try { fs.unlinkSync(errPath); } catch (_) {} }
    const kind = e && e.name ? String(e.name) : 'Error';
    const msg = e && e.message ? String(e.message) : String(e);
    const stack = e && e.stack ? String(e.stack) : '';
    process.stdout.write(JSON.stringify({ ok: false, kind, msg, stack }) + '\n');
  }
});
"#;

#[derive(Debug)]
enum WasiRunResult {
    Ok {
        exit: i32,
        stdout: String,
    },
    Err {
        kind: String,
        msg: String,
        stack: String,
    },
}

struct NodeWasiRunner {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl NodeWasiRunner {
    fn spawn() -> Option<Self> {
        if !super::requires("node", super::node_runs()) {
            return None;
        }
        let mut child = Command::new("node")
            .arg("--no-warnings")
            .arg("-e")
            .arg(NODE_WASI_HARNESS_JS)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn `node` for WASI validation & execution");
        let stdin = child.stdin.take().expect("node stdin");
        let stdout = BufReader::new(child.stdout.take().expect("node stdout"));
        Some(Self {
            child,
            stdin,
            stdout,
        })
    }

    fn run(
        &mut self,
        wasm: &[u8],
        args: &[&str],
        env: &[(&str, &str)],
        preopens: &[(&str, &str)],
        capture: bool,
    ) -> WasiRunResult {
        let mut line = String::with_capacity(wasm.len() * 4 / 3 + 128);
        line.push_str("{\"wasm\":\"");
        encode_base64(wasm, &mut line);
        line.push_str("\",\"args\":[");
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                line.push(',');
            }
            push_json_str(&mut line, a);
        }
        line.push_str("],\"env\":{");
        for (i, (k, v)) in env.iter().enumerate() {
            if i > 0 {
                line.push(',');
            }
            push_json_str(&mut line, k);
            line.push(':');
            push_json_str(&mut line, v);
        }
        line.push_str("},\"preopens\":{");
        for (i, (k, v)) in preopens.iter().enumerate() {
            if i > 0 {
                line.push(',');
            }
            push_json_str(&mut line, k);
            line.push(':');
            push_json_str(&mut line, v);
        }
        line.push_str("},\"capture\":");
        line.push_str(if capture { "true" } else { "false" });
        line.push_str("}\n");

        self.stdin
            .write_all(line.as_bytes())
            .expect("write to node WASI worker");
        self.stdin.flush().expect("flush node WASI worker");

        let mut resp = String::new();
        let n = self
            .stdout
            .read_line(&mut resp)
            .expect("read from node WASI worker");
        assert!(n > 0, "node WASI worker closed unexpectedly");
        parse_wasi_response(resp.trim())
    }
}

impl Drop for NodeWasiRunner {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn encode_base64(input: &[u8], out: &mut String) {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut i = 0;
    while i + 3 <= input.len() {
        let n =
            (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8) | u32::from(input[i + 2]);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        i += 3;
    }
    match input.len() - i {
        1 => {
            let n = u32::from(input[i]) << 16;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = json.find(&needle)? + needle.len();
    let bytes = json.as_bytes();
    let mut out = String::new();
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            return Some(out);
        }
        if b == b'\\' && i + 1 < bytes.len() {
            i += 1;
            match bytes[i] {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' if i + 4 < bytes.len() => {
                    if let Ok(code) = u32::from_str_radix(&json[i + 1..i + 5], 16)
                        && let Some(c) = char::from_u32(code)
                    {
                        out.push(c);
                    }
                    i += 4;
                }
                other => out.push(other as char),
            }
        } else {
            out.push(b as char);
        }
        i += 1;
    }
    Some(out)
}

fn parse_wasi_response(json: &str) -> WasiRunResult {
    if json.contains("\"ok\":true") {
        let marker = "\"exit\":";
        let start = json.find(marker).expect("exit field") + marker.len();
        let rest = &json[start..];
        let end = rest
            .find(|c: char| !c.is_ascii_digit() && c != '-')
            .unwrap_or(rest.len());
        let exit = rest[..end].parse::<i32>().expect("parse exit code");
        let stdout = json_string_field(json, "stdout").unwrap_or_default();
        WasiRunResult::Ok { exit, stdout }
    } else {
        let kind = json_string_field(json, "kind").unwrap_or_else(|| "Unknown".to_string());
        let msg = json_string_field(json, "msg").unwrap_or_else(|| json.to_string());
        let stack = json_string_field(json, "stack").unwrap_or_default();
        WasiRunResult::Err { kind, msg, stack }
    }
}

fn cached_wasi_runtime_obj() -> &'static WasmObject {
    static RT: OnceLock<WasmObject> = OnceLock::new();
    RT.get_or_init(|| {
        let (name, src) = embedded_runtime()
            .first()
            .copied()
            .expect("embedded runtime.c");
        let mut opts = CompileOptions {
            source_label: name.to_string(),
            ..Default::default()
        };
        opts.defines
            .push(("__BADC_C5_START__".to_string(), "1".to_string()));
        opts.defines
            .push(("__BADC_ENTRY__".to_string(), "main".to_string()));
        let prog = Compiler::with_options(src.to_string(), Target::Wasm32Wasi, opts)
            .compile()
            .expect("compile runtime.c for wasm32-wasi");
        let native = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let emitted = emit_native_reporting(prog, Target::Wasm32Wasi, native, None)
            .expect("emit runtime.c relocatable object");
        parse_wasm_object(&emitted.image, name).expect("parse runtime.o")
    })
}

fn compile_wasi_obj(
    src: String,
    source_name: &str,
    optimize: bool,
    debug_info: bool,
    auto_var_init: AutoVarInit,
) -> Result<WasmObject, crate::c5::C5Error> {
    compile_wasi_obj_opts(src, source_name, optimize, false, debug_info, auto_var_init)
}

fn compile_wasi_obj_opts(
    src: String,
    source_name: &str,
    optimize: bool,
    simd128: bool,
    debug_info: bool,
    auto_var_init: AutoVarInit,
) -> Result<WasmObject, crate::c5::C5Error> {
    let opts = CompileOptions {
        source_label: source_name.to_string(),
        no_entry_point: true,
        auto_var_init,
        wasm_simd128: simd128,
        ..Default::default()
    };
    let prog = Compiler::with_options(src, Target::Wasm32Wasi, opts).compile()?;
    let native = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize,
        wasm_simd128: simd128,
        debug_info,
        ..Default::default()
    };
    let emitted = emit_native_reporting(prog, Target::Wasm32Wasi, native, None)?;
    parse_wasm_object(&emitted.image, source_name)
}

fn link_wasi_objs(objs: Vec<WasmObject>, strip_debug: bool) -> Result<Vec<u8>, crate::c5::C5Error> {
    let mut items = Vec::with_capacity(objs.len() + 1);
    items.push(WasmLinkItem::Object(Box::new(
        cached_wasi_runtime_obj().clone(),
    )));
    for o in objs {
        items.push(WasmLinkItem::Object(Box::new(o)));
    }
    let opts = WasmLinkOptions {
        target: Target::Wasm32Wasi,
        entry: Some("_start".to_string()),
        gc_sections: true,
        pull_wasi_libc: true,
        strip_debug,
        ..Default::default()
    };
    link_wasm_items(items, &opts)
}

/// Extract custom sections by name and the file offset of the `Code` section payload.
fn parse_wasm_sections(bytes: &[u8]) -> (BTreeMap<String, Vec<u8>>, usize) {
    assert!(bytes.len() >= 8 && &bytes[..4] == b"\0asm");
    let mut pos = 8usize;
    let mut customs = BTreeMap::new();
    let mut code_payload_off = 0usize;
    while pos < bytes.len() {
        let id = bytes[pos];
        pos += 1;
        let sz = read_uleb(bytes, &mut pos) as usize;
        let sec_start = pos;
        let sec_end = sec_start + sz;
        if id == 10 {
            code_payload_off = sec_start;
        } else if id == 0 {
            let mut p = sec_start;
            let nlen = read_uleb(bytes, &mut p) as usize;
            let name = std::str::from_utf8(&bytes[p..p + nlen])
                .expect("utf8 custom section name")
                .to_string();
            let payload = bytes[p + nlen..sec_end].to_vec();
            customs.insert(name, payload);
        }
        pos = sec_end;
    }
    (customs, code_payload_off)
}

fn read_uleb(bytes: &[u8], pos: &mut usize) -> u32 {
    let mut val = 0u32;
    let mut shift = 0u32;
    loop {
        let b = bytes[*pos];
        *pos += 1;
        val |= u32::from(b & 0x7f) << shift;
        if (b & 0x80) == 0 {
            return val;
        }
        shift += 7;
    }
}

#[test]
fn wasm_dwarf_standalone_reloc_linked_and_trap_line_mapping() {
    let tu_a = r#"
int boom(int x) {
    int y = x + 1;
    if (y == 42) __builtin_trap();
    return y;
}
"#;
    let tu_b = r#"
extern int boom(int x);
int main(int argc, char **argv) {
    (void)argv;
    return boom(40 + argc);
}
"#;

    // 1. Multi-TU relocatable `-g` objects linked into a hosted `wasm32-wasi` executable.
    let obj_a = compile_wasi_obj(
        tu_a.to_string(),
        "tu_a.c",
        false,
        true,
        AutoVarInit::default(),
    )
    .expect("compile tu_a.c -g");
    let obj_b = compile_wasi_obj(
        tu_b.to_string(),
        "tu_b.c",
        false,
        true,
        AutoVarInit::default(),
    )
    .expect("compile tu_b.c -g");
    assert!(obj_a.debug.is_some(), "tu_a.o carries DWARF");
    assert!(obj_b.debug.is_some(), "tu_b.o carries DWARF");

    let linked_dbg =
        link_wasi_objs(vec![obj_a.clone(), obj_b.clone()], false).expect("link -g wasm");
    let linked_stripped =
        link_wasi_objs(vec![obj_a, obj_b], true).expect("link --strip-debug wasm");

    let (secs_dbg, code_off) = parse_wasm_sections(&linked_dbg);
    for name in [
        ".debug_info",
        ".debug_abbrev",
        ".debug_line",
        ".debug_str",
        "name",
    ] {
        assert!(
            secs_dbg.get(name).is_some_and(|v| !v.is_empty()),
            "missing or empty `{name}` custom section"
        );
    }
    // Verify DW_OP_WASM_location (0xED 0x00) is emitted in .debug_info for params/locals.
    let info_bytes = &secs_dbg[".debug_info"];
    assert!(
        info_bytes.windows(2).any(|w| w == [0xED, 0x00]),
        "expected DW_OP_WASM_location (0xED 0x00) in .debug_info"
    );

    let (secs_stripped, _) = parse_wasm_sections(&linked_stripped);
    for name in [".debug_info", ".debug_abbrev", ".debug_line", ".debug_str"] {
        assert!(
            !secs_stripped.contains_key(name),
            "`--strip-debug` should omit `{name}`"
        );
    }
    assert!(
        secs_stripped.contains_key("name"),
        "`--strip-debug` keeps Wasm `name` section"
    );

    // Parse linked DWARF with badc's own DWARF 4 reader and verify both CUs,
    // subprograms, variables, and line mappings.
    let dwarf_secs = dwarf_read::Sections {
        info: &secs_dbg[".debug_info"],
        abbrev: &secs_dbg[".debug_abbrev"],
        str: &secs_dbg[".debug_str"],
        line: &secs_dbg[".debug_line"],
        line_str: &[],
    };
    let parsed = dwarf_read::read(&dwarf_secs, Machine::X86_64);
    assert_eq!(parsed.units.len(), 2, "expected 2 CUs in linked DWARF");
    let unit_names: Vec<&str> = parsed.units.iter().map(|u| u.name.as_str()).collect();
    assert!(
        unit_names.contains(&"tu_a.c"),
        "missing tu_a.c CU: {unit_names:?}"
    );
    assert!(
        unit_names.contains(&"tu_b.c"),
        "missing tu_b.c CU: {unit_names:?}"
    );

    let boom_unit = parsed
        .units
        .iter()
        .find(|u| u.name == "tu_a.c")
        .expect("tu_a.c unit");
    let boom_fn = boom_unit
        .functions
        .iter()
        .find(|f| f.name == "boom")
        .expect("boom subprogram");
    assert!(boom_fn.high > boom_fn.low, "boom has non-empty PC span");
    let var_names: Vec<&str> = boom_fn
        .scope
        .variables
        .iter()
        .map(|v| v.name.as_str())
        .collect();
    assert!(
        var_names.contains(&"x"),
        "boom missing param x: {var_names:?}"
    );
    assert!(
        var_names.contains(&"y"),
        "boom missing local y: {var_names:?}"
    );

    // Run linked_dbg under node:wasi with argc=1 so boom(41) traps on line 4 (`__builtin_trap()`).
    let Some(mut runner) = NodeWasiRunner::spawn() else {
        return;
    };
    let res = runner.run(&linked_dbg, &["trap_prog"], &[], &[], false);
    let stack = match res {
        WasiRunResult::Err { kind, stack, msg } => {
            assert_eq!(
                kind, "RuntimeError",
                "expected RuntimeError trap, got {kind}: {msg}"
            );
            stack
        }
        WasiRunResult::Ok { exit, .. } => panic!("expected trap, exited cleanly with {exit}"),
    };
    // Parse V8's `at boom (wasm://...:wasm-function[N]:0xHEX)` file offset.
    let boom_frame = stack
        .lines()
        .find(|l| l.contains("boom") && l.contains("wasm-function["))
        .unwrap_or_else(|| panic!("expected `boom` frame in V8 stack:\n{stack}"));
    let hex_pos = boom_frame
        .rfind(":0x")
        .unwrap_or_else(|| panic!("expected :0x offset in frame: {boom_frame}"));
    let hex_str = &boom_frame[hex_pos + 3..];
    let hex_end = hex_str
        .find(|c: char| !c.is_ascii_hexdigit())
        .unwrap_or(hex_str.len());
    let file_off = usize::from_str_radix(&hex_str[..hex_end], 16).expect("parse hex pc");
    assert!(
        file_off > code_off,
        "V8 trap file offset 0x{file_off:x} <= code_off 0x{code_off:x}"
    );
    let code_rel_pc = (file_off - code_off) as u64;
    assert!(
        code_rel_pc >= boom_fn.low && code_rel_pc < boom_fn.high,
        "trap PC 0x{code_rel_pc:x} outside boom [0x{:x}, 0x{:x})",
        boom_fn.low,
        boom_fn.high
    );
    // Look up the trap PC in boom_unit's decoded line table.
    let mut mapped_line = 0u32;
    let mut mapped_file = String::new();
    for seq in &boom_unit.lines {
        let Some(first) = seq.rows.first() else {
            continue;
        };
        if code_rel_pc >= first.address && code_rel_pc < seq.end {
            for row in &seq.rows {
                if row.address <= code_rel_pc {
                    mapped_line = row.line;
                    mapped_file = boom_unit
                        .files
                        .get(row.file.saturating_sub(1) as usize)
                        .cloned()
                        .unwrap_or_default();
                }
            }
        }
    }
    assert_eq!(
        mapped_file, "tu_a.c",
        "trap PC 0x{code_rel_pc:x} mapped to wrong file `{mapped_file}`"
    );
    assert_eq!(
        mapped_line, 4,
        "trap PC 0x{code_rel_pc:x} should map to line 4 (`__builtin_trap()`), got {mapped_line}"
    );

    // 2. Standalone freestanding `-g` emission also validates and parses cleanly.
    let standalone_src = "int add1(int a) { return a + 1; }\nint main(void) { return add1(41); }\n";
    let prog = Compiler::with_options(
        standalone_src.to_string(),
        Target::Wasm32,
        CompileOptions {
            freestanding: true,
            source_label: "standalone.c".to_string(),
            ..Default::default()
        },
    )
    .compile()
    .expect("compile standalone -g");
    let emitted = emit_native_reporting(
        prog,
        Target::Wasm32,
        NativeOptions {
            output_kind: OutputKind::Executable,
            debug_info: true,
            ..Default::default()
        },
        None,
    )
    .expect("emit standalone -g wasm");
    let (s_secs, _) = parse_wasm_sections(&emitted.image);
    let s_parsed = dwarf_read::read(
        &dwarf_read::Sections {
            info: &s_secs[".debug_info"],
            abbrev: &s_secs[".debug_abbrev"],
            str: &s_secs[".debug_str"],
            line: &s_secs[".debug_line"],
            line_str: &[],
        },
        Machine::X86_64,
    );
    assert_eq!(s_parsed.units.len(), 1);
    assert_eq!(s_parsed.units[0].name, "standalone.c");
    assert!(s_parsed.units[0].functions.iter().any(|f| f.name == "add1"));
}

#[test]
fn wasi_file_io_getenv_and_c4_selfhost() {
    let Some(mut runner) = NodeWasiRunner::spawn() else {
        return;
    };

    // 1. file_io.c with preopened `.` containing `test_dummy.txt`.
    let cwd = unique_temp_path("badc-wasi", "file_io", "");
    std::fs::create_dir_all(&cwd).expect("create temp cwd");
    std::fs::write(cwd.join("test_dummy.txt"), "1234567890").expect("write test_dummy.txt");
    let cwd_str = cwd.to_string_lossy().into_owned();
    for opt in [false, true] {
        let obj = compile_wasi_obj(
            load_fixture("file_io.c"),
            "file_io.c",
            opt,
            false,
            AutoVarInit::default(),
        )
        .expect("compile file_io.c");
        let wasm = link_wasi_objs(vec![obj], false).expect("link file_io.c");
        match runner.run(&wasm, &["file_io"], &[], &[(".", &cwd_str)], false) {
            WasiRunResult::Ok { exit, .. } => assert_eq!(exit, 0, "file_io.c opt={opt}"),
            WasiRunResult::Err { kind, msg, .. } => panic!("file_io.c opt={opt}: {kind}: {msg}"),
        }
    }
    let _ = std::fs::remove_dir_all(&cwd);

    // 2. getenv_value.c with C4RS_TEST_GETENV=Vox -> exit 'V' (86).
    for opt in [false, true] {
        let obj = compile_wasi_obj(
            load_fixture("getenv_value.c"),
            "getenv_value.c",
            opt,
            false,
            AutoVarInit::default(),
        )
        .expect("compile getenv_value.c");
        let wasm = link_wasi_objs(vec![obj], false).expect("link getenv_value.c");
        match runner.run(
            &wasm,
            &["getenv_value"],
            &[("C4RS_TEST_GETENV", "Vox")],
            &[],
            false,
        ) {
            WasiRunResult::Ok { exit, .. } => {
                assert_eq!(exit, 'V' as i32, "getenv_value.c opt={opt}")
            }
            WasiRunResult::Err { kind, msg, .. } => {
                panic!("getenv_value.c opt={opt}: {kind}: {msg}")
            }
        }
    }

    // 3. c4.c, built for WASI, compiles and runs c4_selfhost_hello.c.
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("c");
    let fixtures_dir_str = fixtures_dir.to_string_lossy().into_owned();
    for opt in [false, true] {
        let obj = compile_wasi_obj(
            load_fixture("c4.c"),
            "c4.c",
            opt,
            false,
            AutoVarInit::default(),
        )
        .expect("compile c4.c");
        let wasm = link_wasi_objs(vec![obj], false).expect("link c4.c");
        match runner.run(
            &wasm,
            &["c4", "/fx/c4_selfhost_hello.c"],
            &[],
            &[("/fx", &fixtures_dir_str)],
            true,
        ) {
            WasiRunResult::Ok { exit, stdout, .. } => {
                assert_eq!(exit, 0, "c4.c opt={opt}, stdout={stdout:?}");
                assert!(
                    stdout.contains("Hello 123"),
                    "c4.c opt={opt} expected `Hello 123` in stdout, got {stdout:?}"
                );
            }
            WasiRunResult::Err { kind, msg, .. } => panic!("c4.c opt={opt}: {kind}: {msg}"),
        }
    }
}

#[test]
fn wasi_hosted_fixture_corpus_o0_and_o() {
    // Fixtures explicitly excluded because they test non-ILP32 sizes, native ISA
    // internals, or host OS kernel features outside WASI Preview 1.
    const SKIP_NON_WASI_OR_ILP32: &[&str] = &[
        // 64-bit pointer / long / size_t / address-space assertions:
        "alignof_operator.c",
        "binary_search_tree.c",
        "bst_free.c",
        "builtin_object_size.c",
        "c99_qualifiers.c",
        "deferred_outer_2d_array_stride.c",
        "enum_wide_compatible_long.c",
        "linked_list.c",
        "long_long_distinct.c",
        "offsetof_multi_runtime_subscript.c",
        "pointer_difference_wide.c",
        "pointer_relational_unsigned.c",
        "size_t_is_unsigned.c",
        "sizeof_basic.c",
        "sizeof_deref_array_clears_decay.c",
        "sizeof_expr.c",
        "sizeof_with_write.c",
        "stdint_widths.c",
        "strict_flex_arrays.c",
        "struct_layout.c",
        "struct_sizeof.c",
        "typedef_aligned_layout.c",
        "unistd_exposes_posix_types.c",
        "unnamed_field_tagged_type.c",
        "width_typedefs.c",
        // Native machine-code, inline asm, or ELF/Mach-O section bounds:
        "asm_template_names_renamed_static.c",
        "function_address_offset_outside_the_text.c",
        "function_alignment_attribute.c",
        "libc_struct_return.c",
        "named_code_section_bounds.c",
        "named_data_section_bounds.c",
        // Native frame-pointer-chain walking (`__builtin_frame_address(N > 0)`):
        "builtin_frame_address_levels.c",
        "always_inline_frame_address.c",
        // C17 6.5.2.2p9 UB: indirect call through incompatible `u64` prototype
        // (Wasm `call_indirect` enforces exact signatures):
        "param_home_width.c",
        "param_entry_conversion.c",
        // Wasm 2.0 lacks FP exception flags (`FE_INVALID`) and canonicalizes NaN payloads:
        "float_relational_raises_invalid.c",
        "signaling_nan_float_copy_keeps_its_bits.c",
        // 1 MiB alloca / VLA exceeds the default 1 MiB wasm32 shadow stack:
        "alloca_large.c",
        "alloca_call_args.c",
        "vla_large_runtime.c",
        "vla_loop_stack_restore.c",
        // Fixture assumes `#else` (non-Windows, non-Apple) uses GCC bit-field
        // layout; `wasm32` follows Clang's layout (verified against `clang --target=wasm32`):
        "bitfield_typedef_alignment.c",
        // Non-WASI OS features (fork/pipe/wait/mmap/chmod POSIX permission bits):
        "assert_writes_to_stderr_and_aborts.c",
        "chmod_mktemp_file_mode.c",
    ];

    let tmp_dir = unique_temp_path("badc-wasi", "corpus", "");
    std::fs::create_dir_all(&tmp_dir).expect("create corpus tmp dir");
    // Ensure preopened `/` has > 2 entries (`.`, `..`, and one entry) for `dirent_readdir.c`.
    std::fs::write(tmp_dir.join("sentinel"), b"").expect("create sentinel file");
    let tmp_str = tmp_dir.to_string_lossy().into_owned();

    let Some(mut runner) = NodeWasiRunner::spawn() else {
        return;
    };
    for (optimize, simd128) in [(false, false), (true, false), (true, true)] {
        let mut ran = 0usize;
        let mut skipped_compile = 0usize;
        let mut skipped_unsupported = 0usize;
        let mut skipped_link_undef = 0usize;
        let mut undef_syms: BTreeMap<String, usize> = BTreeMap::new();
        let mut mismatches = Vec::new();

        for fx in fixture_tables::FIXTURES {
            if fx.exit == fixture_tables::NO_STATUS || SKIP_NON_WASI_OR_ILP32.contains(&fx.name) {
                continue;
            }
            let skip_by_reason = fx.skipped.iter().any(|&(_, why)| {
                why.contains("LLP64")
                    || why.contains("assembly")
                    || why.contains("SVE")
                    || why.contains("Windows")
                    || why.contains("Mach-O")
                    || why.contains("glibc")
                    || why.contains("Linux")
                    || (!optimize && why.contains("only once -O"))
            });
            if skip_by_reason {
                continue;
            }

            let src = load_fixture(fx.name);
            let auto_var_init = if src.contains("-ftrivial-auto-var-init=zero") {
                AutoVarInit::Zero
            } else {
                AutoVarInit::default()
            };
            let obj = match compile_wasi_obj_opts(
                src,
                fx.name,
                optimize,
                simd128,
                false,
                auto_var_init,
            ) {
                Ok(o) => o,
                Err(e) => {
                    let is_unsupported =
                        e.diagnostics().iter().any(|d| d.code == Code::UNSUPPORTED);
                    if is_unsupported {
                        skipped_unsupported += 1;
                    } else {
                        // Missing POSIX-only header (pthread.h, sys/mman.h, setjmp.h, etc.)
                        // or target-specific compile guard.
                        skipped_compile += 1;
                    }
                    continue;
                }
            };
            let wasm = match link_wasi_objs(vec![obj], false) {
                Ok(w) => w,
                Err(e) => {
                    if e.diagnostics()
                        .iter()
                        .any(|d| d.code == Code::UNDEFINED_SYMBOL)
                    {
                        skipped_link_undef += 1;
                        let msg = e.to_string();
                        if let Some(s) = msg.split('`').nth(1) {
                            *undef_syms.entry(s.to_string()).or_insert(0) += 1;
                        }
                        continue;
                    }
                    mismatches.push(format!(
                        "{} (opt={optimize}, simd={simd128}): link error: {e}",
                        fx.name
                    ));
                    continue;
                }
            };

            ran += 1;
            if std::env::var_os("WASI_TRACE").is_some() {
                eprintln!("[{ran}] opt={optimize} simd={simd128} {}", fx.name);
            }
            match runner.run(
                &wasm,
                &[fx.name],
                &[("PATH", "/usr/bin")],
                &[("/", &tmp_str), ("/tmp", &tmp_str), (".", &tmp_str)],
                false,
            ) {
                WasiRunResult::Ok { exit, .. } => {
                    // WASI proc_exit passes an unsigned exit code; match POSIX 8-bit wait status.
                    let expected = fx.exit & 0xff;
                    if (exit & 0xff) != expected {
                        mismatches.push(format!(
                            "{} (opt={optimize}, simd={simd128}): expected exit {} ({}), got {exit}",
                            fx.name, fx.exit, expected
                        ));
                    }
                }
                WasiRunResult::Err { kind, msg, .. } => {
                    mismatches.push(format!(
                        "{} (opt={optimize}, simd={simd128}): {kind}: {msg}",
                        fx.name
                    ));
                }
            }
        }
        eprintln!(
            "wasm32-wasi corpus (opt={optimize}, simd={simd128}): ran {ran}, skipped_compile={skipped_compile}, \
             skipped_unsupported={skipped_unsupported}, skipped_link_undef={skipped_link_undef}, \
             mismatches={}",
            mismatches.len()
        );
        if !undef_syms.is_empty() {
            let mut top: Vec<(usize, String)> =
                undef_syms.into_iter().map(|(k, v)| (v, k)).collect();
            top.sort_by(|a, b| b.cmp(a));
            let preview: Vec<String> = top
                .into_iter()
                .take(25)
                .map(|(n, s)| format!("{s}({n})"))
                .collect();
            eprintln!(
                "  top undefined host symbols (opt={optimize}): {}",
                preview.join(", ")
            );
        }
        assert!(
            ran >= 1300,
            "expected >=1300 hosted WASI fixtures to run (opt={optimize}), only ran {ran}"
        );
        assert!(
            mismatches.is_empty(),
            "wasm32-wasi mismatches (opt={optimize}, {} of {ran} ran):\n{}",
            mismatches.len(),
            mismatches
                .iter()
                .take(50)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn wasi_ldbl_f64_conversions_match_compiler_rt_edge_cases() {
    // 1. Verify plain printf does not drag float128.c (`__addtf3`) into linked WASI output.
    let plain_obj = compile_wasi_obj(
        "#include <stdio.h>\nint main(void) { printf(\"hi %d\\n\", 7); return 0; }\n".to_string(),
        "plain_printf.c",
        true,
        false,
        AutoVarInit::default(),
    )
    .expect("compile plain_printf.c");
    let plain_wasm = link_wasi_objs(vec![plain_obj], false).expect("link plain_printf.c");
    assert!(
        !plain_wasm.windows(8).any(|w| w == b"__addtf3"),
        "plain printf WASI module should not pull float128.c"
    );

    // 2. Compare `__wasi_ldbl_to_f64` and `__wasi_f64_to_ldbl` bit-for-bit against
    //    compiler-rt's `__trunctfdf2` / `__extenddftf2` across IEEE-754 edge cases.
    let src = r#"
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern double __wasi_ldbl_to_f64(long double ld);
extern long double __wasi_f64_to_ldbl(double d);
extern double __trunctfdf2(long double ld);
extern long double __extenddftf2(double d);

static uint64_t f64_bits(double d) {
    uint64_t u;
    memcpy(&u, &d, 8);
    return u;
}

static long double make_ldbl(uint64_t lo, uint64_t hi) {
    uint64_t w[2] = { lo, hi };
    long double r;
    memcpy(&r, w, 16);
    return r;
}

static int check_to_f64(uint64_t lo, uint64_t hi, int code) {
    long double ld = make_ldbl(lo, hi);
    double got = __wasi_ldbl_to_f64(ld);
    double ref = __trunctfdf2(ld);
    uint64_t gb = f64_bits(got);
    uint64_t rb = f64_bits(ref);
    if (isnan(ref)) {
        if (!isnan(got)) return code;
        return 0;
    }
    return gb == rb ? 0 : code;
}

static int check_from_f64(uint64_t bits, int code) {
    double d;
    memcpy(&d, &bits, 8);
    long double got = __wasi_f64_to_ldbl(d);
    long double ref = __extenddftf2(d);
    uint64_t gw[2], rw[2];
    memcpy(gw, &got, 16);
    memcpy(rw, &ref, 16);
    if (isnan(d)) {
        // Both must be NaN with exp=0x7FFF and non-zero payload.
        if (((gw[1] >> 48) & 0x7FFFULL) != 0x7FFFULL) return code;
        if (((gw[1] & 0x0000FFFFFFFFFFFFULL) | gw[0]) == 0) return code;
        return 0;
    }
    return (gw[0] == rw[0] && gw[1] == rw[1]) ? 0 : code;
}

int main(void) {
    // f64 -> f128: zeros, infs, NaN, normals, min/max subnormals.
    const uint64_t f64_cases[] = {
        0x0000000000000000ULL, // +0.0
        0x8000000000000000ULL, // -0.0
        0x7FF0000000000000ULL, // +inf
        0xFFF0000000000000ULL, // -inf
        0x7FF8000000000001ULL, // qNaN
        0x3FF0000000000000ULL, // 1.0
        0xBFF8000000000000ULL, // -1.5
        0x7FEFFFFFFFFFFFFFULL, // DBL_MAX
        0x0010000000000000ULL, // DBL_MIN (min normal)
        0x000FFFFFFFFFFFFFULL, // max subnormal
        0x0000000000000001ULL, // min subnormal (2^-1074)
        0x8000000000000001ULL, // -min subnormal
        0x0008000000000000ULL, // mid subnormal
    };
    for (size_t i = 0; i < sizeof(f64_cases) / sizeof(f64_cases[0]); i++) {
        int rc = check_from_f64(f64_cases[i], (int)(10 + i));
        if (rc) return rc;
    }

    // f128 -> f64: zeros, infs, NaN, overflow, underflow, ties-to-even, subnormals.
    const uint64_t f128_cases[][2] = {
        { 0ULL, 0x0000000000000000ULL }, // +0.0
        { 0ULL, 0x8000000000000000ULL }, // -0.0
        { 0ULL, 0x7FFF000000000000ULL }, // +inf
        { 0ULL, 0xFFFF000000000000ULL }, // -inf
        { 1ULL, 0x7FFF800000000000ULL }, // qNaN
        { 0ULL, 0x3FFF000000000000ULL }, // 1.0
        // Normal exact tie-to-even: even LSB stays, odd LSB rounds up.
        { 0x0800000000000000ULL, 0x3FFF000000000000ULL },
        { 0x1800000000000000ULL, 0x3FFF000000000000ULL },
        // Above tie (sticky bit set) -> rounds up even with even LSB.
        { 0x0800000000000001ULL, 0x3FFF000000000000ULL },
        // Carry from frac52 into exponent.
        { 0xF800000000000000ULL, 0x3FFFFFFFFFFFFFFFULL },
        // Carry from DBL_MAX into +inf.
        { 0xF800000000000000ULL, 0x43FEFFFFFFFFFFFFULL },
        // Overflow past DBL_MAX.
        { 0ULL, 0x43FF000000000000ULL },
        // Subnormal sh=1 (e64=0): exact tie-to-even and carry to min normal.
        { 0ULL, 0x3C00000000000000ULL },
        { 0xF800000000000000ULL, 0x3C00FFFFFFFFFFFFULL },
        // Subnormal sh=52 (2^-1074 exact, +half ULP tie, +half ULP+sticky).
        { 0ULL, 0x3BCD000000000000ULL },
        { 0ULL, 0x3BCD800000000000ULL },
        { 1ULL, 0x3BCD800000000000ULL },
        // Subnormal sh=53 (half min subnormal: exact tie -> 0, sticky -> min subnormal).
        { 0ULL, 0x3BCC000000000000ULL },
        { 1ULL, 0x3BCC000000000000ULL },
        // Negative subnormal sh=53 with sticky -> -min subnormal.
        { 1ULL, 0xBBCC000000000000ULL },
        // Deep underflow (sh >= 54) -> signed zero.
        { 0ULL, 0x3BCBFFFFFFFFFFFFULL },
        { 0ULL, 0xBBCBFFFFFFFFFFFFULL },
        { 1ULL, 0x0000000000000001ULL },
    };
    for (size_t i = 0; i < sizeof(f128_cases) / sizeof(f128_cases[0]); i++) {
        int rc = check_to_f64(f128_cases[i][0], f128_cases[i][1], (int)(50 + i));
        if (rc) return rc;
    }

    // End-to-end printf("%Lf") / strtold / sinl smoke.
    char buf[64];
    long double v = strtold("3.25", 0);
    snprintf(buf, sizeof(buf), "%.2Lf", v);
    if (strcmp(buf, "3.25") != 0) return 100;
    double s = __wasi_ldbl_to_f64(sinl(__wasi_f64_to_ldbl(0.0)));
    if (s != 0.0) return 101;
    return 0;
}
"#;
    let obj = compile_wasi_obj(
        src.to_string(),
        "ldbl_edge.c",
        true,
        false,
        AutoVarInit::default(),
    )
    .expect("compile ldbl_edge.c");
    let wasm = link_wasi_objs(vec![obj], false).expect("link ldbl_edge.c");
    let Some(mut runner) = NodeWasiRunner::spawn() else {
        return;
    };
    match runner.run(&wasm, &["ldbl_edge"], &[], &[], false) {
        WasiRunResult::Ok { exit, .. } => assert_eq!(exit, 0, "ldbl_edge failed with exit {exit}"),
        WasiRunResult::Err { kind, msg, .. } => panic!("ldbl_edge V8 {kind}: {msg}"),
    }
}

/// A <math.h> function the WASI C library and `crate::math` both implement,
/// with the ranges its uniform inputs come from.
enum MathFn {
    D1(&'static str, (f64, f64), fn(f64) -> f64),
    D2(&'static str, [(f64, f64); 2], fn(f64, f64) -> f64),
    F1(&'static str, (f32, f32), fn(f32) -> f32),
    F2(&'static str, [(f32, f32); 2], fn(f32, f32) -> f32),
}

const MATH_SAMPLES: usize = 4000;

/// The arguments each function also takes, each pair of them for a binary
/// one: +-0, +-inf, +-NaN, +-1, +-2, +-0.5, +-3, +-1.5, +-the least normal,
/// +-the least subnormal and +-the greatest finite value.
const SPECIAL_D: [u64; 22] = [
    0x0000000000000000,
    0x8000000000000000,
    0x7ff0000000000000,
    0xfff0000000000000,
    0x7ff8000000000000,
    0xfff8000000000000,
    0x3ff0000000000000,
    0xbff0000000000000,
    0x4000000000000000,
    0xc000000000000000,
    0x3fe0000000000000,
    0xbfe0000000000000,
    0x4008000000000000,
    0xc008000000000000,
    0x3ff8000000000000,
    0xbff8000000000000,
    0x0010000000000000,
    0x8010000000000000,
    0x0000000000000001,
    0x8000000000000001,
    0x7fefffffffffffff,
    0xffefffffffffffff,
];
const SPECIAL_F: [u32; 22] = [
    0x00000000, 0x80000000, 0x7f800000, 0xff800000, 0x7fc00000, 0xffc00000, 0x3f800000, 0xbf800000,
    0x40000000, 0xc0000000, 0x3f000000, 0xbf000000, 0x40400000, 0xc0400000, 0x3fc00000, 0xbfc00000,
    0x00800000, 0x80800000, 0x00000001, 0x80000001, 0x7f7fffff, 0xff7fffff,
];

fn math_fns() -> Vec<MathFn> {
    use crate::math as m;
    use MathFn::{D1, D2, F1, F2};
    vec![
        D1("sin", (-20.0, 20.0), m::sin),
        D1("cos", (-20.0, 20.0), m::cos),
        D1("tan", (-20.0, 20.0), m::tan),
        D1("asin", (-1.0, 1.0), m::asin),
        D1("acos", (-1.0, 1.0), m::acos),
        D1("atan", (-100.0, 100.0), m::atan),
        D1("sinh", (-30.0, 30.0), m::sinh),
        D1("cosh", (-30.0, 30.0), m::cosh),
        D1("tanh", (-30.0, 30.0), m::tanh),
        D1("asinh", (-100.0, 100.0), m::asinh),
        D1("acosh", (1.0, 1000.0), m::acosh),
        D1("atanh", (-1.0, 1.0), m::atanh),
        D1("exp", (-745.0, 710.0), m::exp),
        D1("exp2", (-1075.0, 1024.0), m::exp2),
        D1("expm1", (-40.0, 710.0), m::expm1),
        D1("log", (0.0, 1000.0), m::log),
        D1("log2", (0.0, 1000.0), m::log2),
        D1("log10", (0.0, 1000.0), m::log10),
        D1("log1p", (-1.0, 1000.0), m::log1p),
        D1("cbrt", (-1000.0, 1000.0), m::cbrt),
        D1("erf", (-6.0, 6.0), m::erf),
        D1("erfc", (-6.0, 30.0), m::erfc),
        D1("tgamma", (-20.0, 172.0), m::tgamma),
        D1("lgamma", (-20.0, 1000.0), m::lgamma),
        D2("atan2", [(-10.0, 10.0), (-10.0, 10.0)], m::atan2),
        D2("pow", [(0.0, 100.0), (-50.0, 50.0)], m::pow),
        D2("hypot", [(-1000.0, 1000.0), (-1000.0, 1000.0)], m::hypot),
        D2("fmod", [(-1000.0, 1000.0), (-10.0, 10.0)], m::fmod),
        D2(
            "remainder",
            [(-1000.0, 1000.0), (-10.0, 10.0)],
            m::remainder,
        ),
        D2("fmin", [(-10.0, 10.0), (-10.0, 10.0)], m::fmin),
        D2("fmax", [(-10.0, 10.0), (-10.0, 10.0)], m::fmax),
        D2("nextafter", [(-10.0, 10.0), (-10.0, 10.0)], m::nextafter),
        F1("sinf", (-20.0, 20.0), m::sinf),
        F1("cosf", (-20.0, 20.0), m::cosf),
        F1("tanf", (-20.0, 20.0), m::tanf),
        F1("asinf", (-1.0, 1.0), m::asinf),
        F1("acosf", (-1.0, 1.0), m::acosf),
        F1("atanf", (-100.0, 100.0), m::atanf),
        F1("sinhf", (-20.0, 20.0), m::sinhf),
        F1("coshf", (-20.0, 20.0), m::coshf),
        F1("tanhf", (-20.0, 20.0), m::tanhf),
        F1("asinhf", (-100.0, 100.0), m::asinhf),
        F1("acoshf", (1.0, 1000.0), m::acoshf),
        F1("atanhf", (-1.0, 1.0), m::atanhf),
        F1("expf", (-104.0, 89.0), m::expf),
        F1("exp2f", (-150.0, 128.0), m::exp2f),
        F1("expm1f", (-20.0, 89.0), m::expm1f),
        F1("logf", (0.0, 1000.0), m::logf),
        F1("log2f", (0.0, 1000.0), m::log2f),
        F1("log10f", (0.0, 1000.0), m::log10f),
        F1("log1pf", (-1.0, 1000.0), m::log1pf),
        F1("cbrtf", (-1000.0, 1000.0), m::cbrtf),
        F1("erff", (-4.0, 4.0), m::erff),
        F1("erfcf", (-4.0, 12.0), m::erfcf),
        F1("tgammaf", (-20.0, 36.0), m::tgammaf),
        F1("lgammaf", (-20.0, 1000.0), m::lgammaf),
        F2("atan2f", [(-10.0, 10.0), (-10.0, 10.0)], m::atan2f),
        F2("powf", [(0.0, 50.0), (-20.0, 20.0)], m::powf),
        F2("hypotf", [(-1000.0, 1000.0), (-1000.0, 1000.0)], m::hypotf),
        F2("fmodf", [(-1000.0, 1000.0), (-10.0, 10.0)], m::fmodf),
        F2(
            "remainderf",
            [(-1000.0, 1000.0), (-10.0, 10.0)],
            m::remainderf,
        ),
        F2("fminf", [(-10.0, 10.0), (-10.0, 10.0)], m::fminf),
        F2("fmaxf", [(-10.0, 10.0), (-10.0, 10.0)], m::fmaxf),
        F2("nextafterf", [(-10.0, 10.0), (-10.0, 10.0)], m::nextafterf),
    ]
}

/// The xorshift64 sequence the C program draws its inputs from; an odd
/// sample is a random finite bit pattern, an even one is uniform in a range.
struct MathInputs(u64);

impl MathInputs {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn d(&mut self, i: usize, (lo, hi): (f64, f64)) -> f64 {
        if i & 1 == 1 {
            loop {
                let d = f64::from_bits(self.next());
                if d.is_finite() {
                    return d;
                }
            }
        }
        lo + (self.next() >> 11) as f64 * f64::from_bits(0x3ca0_0000_0000_0000) * (hi - lo)
    }

    fn f(&mut self, i: usize, (lo, hi): (f32, f32)) -> f32 {
        if i & 1 == 1 {
            loop {
                let f = f32::from_bits((self.next() >> 32) as u32);
                if f.is_finite() {
                    return f;
                }
            }
        }
        lo + (self.next() >> 40) as f32 * f32::from_bits(0x3380_0000) * (hi - lo)
    }
}

const MATH_INPUTS_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// The C program printing each function's results as bit patterns: the
/// inputs [`MathInputs`] draws, then the special arguments.
fn math_program(fns: &[MathFn]) -> String {
    let table = |v: Vec<String>| v.join(", ");
    let mut src = format!(
        "#include <math.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\n\
         static uint64_t st = {MATH_INPUTS_SEED:#x}ULL;\n\
         static const uint64_t sp_d[22] = {{ {} }};\n\
         static const uint32_t sp_f[22] = {{ {} }};\n\
         static uint64_t next(void) {{ st ^= st << 13; st ^= st >> 7; st ^= st << 17; return st; }}\n\
         static double d_arg(int i, double lo, double hi) {{\n\
           if (i & 1) for (;;) {{ uint64_t u = next(); double d; memcpy(&d, &u, 8); if (isfinite(d)) return d; }}\n\
           return lo + (double)(next() >> 11) * 0x1p-53 * (hi - lo);\n}}\n\
         static float f_arg(int i, float lo, float hi) {{\n\
           if (i & 1) for (;;) {{ uint32_t u = (uint32_t)(next() >> 32); float f; memcpy(&f, &u, 4); if (isfinite(f)) return f; }}\n\
           return lo + (float)(next() >> 40) * 0x1p-24f * (hi - lo);\n}}\n\
         static double spd(int i) {{ double d; memcpy(&d, &sp_d[i], 8); return d; }}\n\
         static float spf(int i) {{ float f; memcpy(&f, &sp_f[i], 4); return f; }}\n\
         static void out_d(double r) {{ uint64_t u; memcpy(&u, &r, 8); printf(\"%016llx\\n\", (unsigned long long)u); }}\n\
         static void out_f(float r) {{ uint32_t u; memcpy(&u, &r, 4); printf(\"%08x\\n\", (unsigned)u); }}\n\
         int main(void) {{\n",
        table(SPECIAL_D.iter().map(|b| format!("{b:#x}ULL")).collect()),
        table(SPECIAL_F.iter().map(|b| format!("{b:#x}U")).collect()),
    );
    let n = MATH_SAMPLES;
    let k = SPECIAL_D.len();
    for f in fns {
        let (random, special) = match f {
            MathFn::D1(name, (lo, hi), _) => (
                format!("double x = d_arg(i, {lo:?}, {hi:?}); out_d({name}(x));"),
                format!("for (int i = 0; i < {k}; i++) out_d({name}(spd(i)));"),
            ),
            MathFn::D2(name, [(lo, hi), (lo2, hi2)], _) => (
                format!(
                    "double x = d_arg(i, {lo:?}, {hi:?}); double y = d_arg(i, {lo2:?}, {hi2:?}); \
                     out_d({name}(x, y));"
                ),
                format!(
                    "for (int i = 0; i < {k}; i++) for (int j = 0; j < {k}; j++) \
                     out_d({name}(spd(i), spd(j)));"
                ),
            ),
            MathFn::F1(name, (lo, hi), _) => (
                format!("float x = f_arg(i, {lo:?}f, {hi:?}f); out_f({name}(x));"),
                format!("for (int i = 0; i < {k}; i++) out_f({name}(spf(i)));"),
            ),
            MathFn::F2(name, [(lo, hi), (lo2, hi2)], _) => (
                format!(
                    "float x = f_arg(i, {lo:?}f, {hi:?}f); float y = f_arg(i, {lo2:?}f, {hi2:?}f); \
                     out_f({name}(x, y));"
                ),
                format!(
                    "for (int i = 0; i < {k}; i++) for (int j = 0; j < {k}; j++) \
                     out_f({name}(spf(i), spf(j)));"
                ),
            ),
        };
        src.push_str(&format!(
            "  for (int i = 0; i < {n}; i++) {{ {random} }}\n  {special}\n"
        ));
    }
    src.push_str("  return 0;\n}\n");
    src
}

/// One call's arguments and `crate::math`'s result, widened to binary64.
struct MathCall {
    args: Vec<f64>,
    result: f64,
    single: bool,
}

impl MathCall {
    fn bits(&self) -> String {
        match self.single {
            true => format!("{:08x}", (self.result as f32).to_bits()),
            false => format!("{:016x}", self.result.to_bits()),
        }
    }

    /// The program's printed result, as `bits` prints it: equal bits, or
    /// NaNs, of the same sign where an argument is a NaN. IEEE 754 leaves
    /// the sign of a NaN an invalid operation makes unspecified, and x86
    /// and Arm hardware make it differently.
    fn matches(&self, got: &str) -> bool {
        let got_nan_sign = match self.single {
            true => u32::from_str_radix(got, 16)
                .ok()
                .map(f32::from_bits)
                .filter(|f| f.is_nan())
                .map(|f| f.is_sign_negative()),
            false => u64::from_str_radix(got, 16)
                .ok()
                .map(f64::from_bits)
                .filter(|d| d.is_nan())
                .map(|d| d.is_sign_negative()),
        };
        let propagated = self.args.iter().any(|a| a.is_nan());
        got == self.bits()
            || (self.result.is_nan()
                && got_nan_sign
                    .is_some_and(|neg| !propagated || neg == self.result.is_sign_negative()))
    }
}

/// The calls the program makes of `f`, in its order, with `crate::math`'s
/// results; `inputs` continues from the previous function's.
fn math_calls(f: &MathFn, inputs: &mut MathInputs) -> Vec<MathCall> {
    let sd = SPECIAL_D.map(f64::from_bits);
    let sf = SPECIAL_F.map(f32::from_bits);
    let pairs = |n: usize| (0..n * n).map(move |k| (k / n, k % n));
    let call = |args: Vec<f64>, result: f64, single| MathCall {
        args,
        result,
        single,
    };
    let mut calls = Vec::new();
    match f {
        MathFn::D1(_, r, fun) => {
            for i in 0..MATH_SAMPLES {
                let x = inputs.d(i, *r);
                calls.push(call(vec![x], fun(x), false));
            }
            calls.extend(sd.iter().map(|&x| call(vec![x], fun(x), false)));
        }
        MathFn::D2(_, [r, r2], fun) => {
            for i in 0..MATH_SAMPLES {
                let (x, y) = (inputs.d(i, *r), inputs.d(i, *r2));
                calls.push(call(vec![x, y], fun(x, y), false));
            }
            calls.extend(
                pairs(sd.len()).map(|(i, j)| call(vec![sd[i], sd[j]], fun(sd[i], sd[j]), false)),
            );
        }
        MathFn::F1(_, r, fun) => {
            for i in 0..MATH_SAMPLES {
                let x = inputs.f(i, *r);
                calls.push(call(vec![x.into()], fun(x).into(), true));
            }
            calls.extend(
                sf.iter()
                    .map(|&x| call(vec![x.into()], fun(x).into(), true)),
            );
        }
        MathFn::F2(_, [r, r2], fun) => {
            for i in 0..MATH_SAMPLES {
                let (x, y) = (inputs.f(i, *r), inputs.f(i, *r2));
                calls.push(call(vec![x.into(), y.into()], fun(x, y).into(), true));
            }
            calls.extend(pairs(sf.len()).map(|(i, j)| {
                call(
                    vec![sf[i].into(), sf[j].into()],
                    fun(sf[i], sf[j]).into(),
                    true,
                )
            }));
        }
    }
    calls
}

/// A result F.10 prescribes.
enum AnnexF {
    Is(f64),
    Nan,
    /// A multiple of pi, within one unit in the last place.
    Near(f64),
}

fn odd_integer(y: f64) -> bool {
    y.is_finite() && y.trunc() == y && y.abs() < 9007199254740992.0 && y % 2.0 != 0.0
}

/// What F.10 makes of a call of the binary64 function `name` with special
/// arguments, where it prescribes one result.
fn annex_f(name: &str, a: f64, b: f64) -> Option<AnnexF> {
    use AnnexF::{Is, Nan, Near};
    use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    const INF: f64 = f64::INFINITY;
    let one_signed = |v: f64| v.copysign(a);
    match name {
        "pow" if b == 0.0 || a == 1.0 => return Some(Is(1.0)),
        "hypot" if a.is_infinite() || b.is_infinite() => return Some(Is(INF)),
        "fmin" | "fmax" if a.is_nan() != b.is_nan() => {
            return Some(Is(if a.is_nan() { b } else { a }));
        }
        _ if a.is_nan() || b.is_nan() => return Some(Nan),
        _ => {}
    }
    let r = match name {
        "sin" | "tan" | "asin" | "atan" | "sinh" | "tanh" | "asinh" | "atanh" | "expm1"
        | "log1p" | "cbrt" | "erf"
            if a == 0.0 =>
        {
            Is(a)
        }
        "sin" | "cos" | "tan" if a.is_infinite() => Nan,
        "cos" | "cosh" | "exp" | "exp2" if a == 0.0 => Is(1.0),
        "asin" | "acos" if a.abs() > 1.0 => Nan,
        "acos" if a == 1.0 => Is(0.0),
        "atan" if a.is_infinite() => Near(one_signed(FRAC_PI_2)),
        "sinh" | "asinh" | "cbrt" if a.is_infinite() => Is(a),
        "cosh" if a.is_infinite() => Is(INF),
        "tanh" | "erf" if a.is_infinite() => Is(one_signed(1.0)),
        "acosh" if a < 1.0 => Nan,
        "acosh" if a == 1.0 => Is(0.0),
        "atanh" if a.abs() == 1.0 => Is(one_signed(INF)),
        "atanh" if a.abs() > 1.0 => Nan,
        "exp" | "exp2" if a == -INF => Is(0.0),
        "expm1" if a == -INF => Is(-1.0),
        "log" | "log2" | "log10" if a == 0.0 => Is(-INF),
        "log" | "log2" | "log10" if a == 1.0 => Is(0.0),
        "log" | "log2" | "log10" if a < 0.0 => Nan,
        "log1p" if a == -1.0 => Is(-INF),
        "log1p" if a < -1.0 => Nan,
        "erfc" if a == -INF => Is(2.0),
        "erfc" if a == INF => Is(0.0),
        "tgamma" if a == 0.0 => Is(one_signed(INF)),
        "tgamma" if a == -INF || (a < 0.0 && a.trunc() == a) => Nan,
        "lgamma" if a == 1.0 || a == 2.0 => Is(0.0),
        "lgamma" if a.is_infinite() || (a <= 0.0 && a.trunc() == a) => Is(INF),
        "exp" | "exp2" | "expm1" | "log" | "log2" | "log10" | "log1p" | "tgamma" | "acosh"
            if a == INF =>
        {
            Is(INF)
        }
        "atan2" => match () {
            _ if a == 0.0 && (b < 0.0 || b.is_sign_negative()) => Near(one_signed(PI)),
            _ if a == 0.0 => Is(a),
            _ if b == 0.0 => Near(FRAC_PI_2.copysign(a)),
            _ if a.is_finite() && b == -INF => Near(one_signed(PI)),
            _ if a.is_finite() && b == INF => Is(one_signed(0.0)),
            _ if a.is_infinite() && b == -INF => Near(one_signed(3.0 * FRAC_PI_4)),
            _ if a.is_infinite() && b == INF => Near(one_signed(FRAC_PI_4)),
            _ if a.is_infinite() => Near(one_signed(FRAC_PI_2)),
            _ => return None,
        },
        "pow" => match () {
            _ if a == 0.0 && b < 0.0 && odd_integer(b) => Is(one_signed(INF)),
            _ if a == 0.0 && b < 0.0 => Is(INF),
            _ if a == 0.0 && odd_integer(b) => Is(a),
            _ if a == 0.0 => Is(0.0),
            _ if a == -1.0 && b.is_infinite() => Is(1.0),
            _ if a < 0.0 && a.is_finite() && b.is_finite() && b.trunc() != b => Nan,
            _ if b == -INF => Is(if a.abs() < 1.0 { INF } else { 0.0 }),
            _ if b == INF => Is(if a.abs() < 1.0 { 0.0 } else { INF }),
            _ if a == -INF && odd_integer(b) => Is(if b < 0.0 { -0.0 } else { -INF }),
            _ if a.is_infinite() => Is(if b < 0.0 { 0.0 } else { INF }),
            _ => return None,
        },
        "hypot" if b == 0.0 => Is(a.abs()),
        "hypot" if a == 0.0 => Is(b.abs()),
        "fmod" | "remainder" if a.is_infinite() || b == 0.0 => Nan,
        "fmod" | "remainder" if a == 0.0 || b.is_infinite() => Is(a),
        "nextafter" if a == b => Is(b),
        _ => return None,
    };
    Some(r)
}

/// The calls whose `crate::math` result differs from what F.10 prescribes.
fn annex_f_violations(f: &MathFn, calls: &[MathCall]) -> Vec<String> {
    let (name, single) = match f {
        MathFn::D1(n, ..) | MathFn::D2(n, ..) => (*n, false),
        MathFn::F1(n, ..) | MathFn::F2(n, ..) => (&n[..n.len() - 1], true),
    };
    let ulp = |v: f64| match single {
        true => f64::from((v as f32).abs().next_up() - (v as f32).abs()),
        false => v.abs().next_up() - v.abs(),
    };
    let mut bad = Vec::new();
    for c in calls {
        let (a, b) = (c.args[0], c.args.get(1).copied().unwrap_or(0.0));
        let ok = match annex_f(name, a, b) {
            None => true,
            Some(AnnexF::Nan) => c.result.is_nan(),
            Some(AnnexF::Is(v)) => c.result.to_bits() == v.to_bits(),
            Some(AnnexF::Near(v)) => {
                c.result.is_sign_negative() == v.is_sign_negative()
                    && (c.result - v).abs() <= ulp(v)
            }
        };
        if !ok {
            bad.push(format!("{}{:?} = {:e}", f_name(f), c.args, c.result));
        }
    }
    bad
}

fn f_name(f: &MathFn) -> &'static str {
    match f {
        MathFn::D1(n, ..) | MathFn::D2(n, ..) | MathFn::F1(n, ..) | MathFn::F2(n, ..) => n,
    }
}

/// The WASI C library's <math.h> functions give the interpreter's results
/// bit for bit, as [`MathCall::matches`] compares NaNs: both port the same
/// algorithms and choose the same NaN operand, so a program prints the
/// same values under the VM and as a module. Both give what C17 F.10
/// prescribes for the special arguments.
#[test]
fn wasi_libm_matches_the_interpreters_bits() {
    let fns = math_fns();
    let mut inputs = MathInputs(MATH_INPUTS_SEED);
    let calls: Vec<Vec<MathCall>> = fns.iter().map(|f| math_calls(f, &mut inputs)).collect();
    let annex: Vec<String> = fns
        .iter()
        .zip(&calls)
        .flat_map(|(f, c)| annex_f_violations(f, c))
        .collect();
    assert!(
        annex.is_empty(),
        "results F.10 does not prescribe:\n{}",
        annex.join("\n")
    );

    let obj = compile_wasi_obj(
        math_program(&fns),
        "libm_bits.c",
        true,
        false,
        AutoVarInit::default(),
    )
    .expect("compile libm_bits.c");
    let wasm = link_wasi_objs(vec![obj], false).expect("link libm_bits.c");
    let Some(mut runner) = NodeWasiRunner::spawn() else {
        return;
    };
    let stdout = match runner.run(&wasm, &["libm_bits"], &[], &[], true) {
        WasiRunResult::Ok { exit: 0, stdout } => stdout,
        WasiRunResult::Ok { exit, .. } => panic!("libm_bits exited with {exit}"),
        WasiRunResult::Err { kind, msg, .. } => panic!("libm_bits V8 {kind}: {msg}"),
    };
    let mut lines = stdout.lines();
    let mut report = Vec::new();
    for (f, calls) in fns.iter().zip(&calls) {
        let mut mismatches = calls.iter().filter_map(|c| {
            let got = lines.next().expect("one result line per call");
            (!c.matches(got)).then(|| {
                format!(
                    "{}{:?} = {got}, interpreter {}",
                    f_name(f),
                    c.args,
                    c.bits()
                )
            })
        });
        if let Some(first) = mismatches.next() {
            report.push(format!(
                "{} of {}: {first}",
                1 + mismatches.count(),
                calls.len()
            ));
        }
    }
    assert!(lines.next().is_none(), "libm_bits printed extra lines");
    assert!(
        report.is_empty(),
        "results that differ from crate::math:\n{}",
        report.join("\n")
    );
}

/// Each on-demand source of a Wasm link lists in its index the names its
/// program and its Wasm object define, on every Wasm target.
/// Release-only: it compiles every source four times.
#[test]
#[cfg_attr(debug_assertions, ignore = "release builds run it")]
fn each_wasm_on_demand_sources_index_lists_the_names_it_defines() {
    use crate::c5::codegen::wasm::reloc::sym_flag;
    use crate::c5::linker::on_demand::OnDemandSources;
    use alloc::collections::BTreeSet;
    let mut wrong = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| t.is_wasm()) {
        let options = CompileOptions {
            freestanding: !target.is_wasi(),
            ..Default::default()
        };
        let pool = OnDemandSources::new(target, options.clone());
        assert!(!pool.sources().is_empty(), "{target:?}: no sources");
        for (label, body) in pool.sources() {
            let options = (options.clone())
                .with_source_label(label.clone())
                .with_no_entry_point(true)
                .with_own_source(true)
                .with_sanitize(Default::default());
            let indexed = crate::source_definitions(body, target, &options).expect("index");
            let mut program = Compiler::with_options(body.to_string(), target, options)
                .compile()
                .unwrap_or_else(|e| panic!("{target:?} {label}: {e}"));
            let (strong, weak) = program.external_definitions();
            let in_program: BTreeSet<String> = strong.into_iter().chain(weak).collect();
            program.weak_refs_by_name = true;
            let reloc = NativeOptions {
                output_kind: OutputKind::Relocatable,
                optimize: true,
                ..Default::default()
            };
            let build = crate::c5::codegen::wasm::lower_unit(&program, target, &reloc)
                .unwrap_or_else(|e| panic!("{target:?} {label}: {e}"));
            let bytes = crate::c5::object::wasm::write_wasm_relocatable(&build);
            let object = parse_wasm_object(&bytes, label).expect("object");
            let in_object: BTreeSet<String> = (object.symbols.iter())
                .filter(|s| s.flags & (sym_flag::BINDING_LOCAL | sym_flag::UNDEFINED) == 0)
                .filter(|s| !s.name.is_empty())
                .map(|s| s.name.clone())
                .collect();
            if indexed != in_program || indexed != in_object {
                wrong.push(format!(
                    "{target:?} {label}: {indexed:?} {in_program:?} {in_object:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
