mod bindings;
mod debug;
mod flags;
mod gfx;
mod hare;
mod json;
mod link;
mod program;
mod rust;
mod wasm_build;

use std::alloc::{Layout, alloc, dealloc};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use badc::diag::{Diagnostic, Level, Selector, Severity};
use badc::{
    BinaryFormat, C5Error, CompileOptions, Compiler, Host, HostCall, OutputKind, Overwrite,
    Program, Target, Vm, VmMemory, VmSession, VmStep, emit_native_reporting,
    fit_expr_depth_to_stack,
};

use flags::{BinaryKind, Engine, ParsedFlags, RequestMode, parse_cli_flags};
use json::{JsonObj, push_json_str};
use link::{ProjectFile, UnitKind, build_multi_unit, compile_unit};

/// The limits the page and the MCP server have as well.
const LIMITS_JS: &str = include_str!("../../site/limits.js");

/// The integer `site/limits.js` gives `name`; one it lacks fails the build.
const fn shared_limit(name: &str) -> usize {
    let (js, name) = (LIMITS_JS.as_bytes(), name.as_bytes());
    let mut at = 0;
    while at + name.len() + 3 < js.len() {
        let mut k = 0;
        while k < name.len() && js[at + k] == name[k] {
            k += 1;
        }
        let mut digit = at + k + 3;
        if k == name.len() && js[at + k + 1] == b'=' && js[digit].is_ascii_digit() {
            let mut value = 0;
            while js[digit] != b';' {
                assert!(js[digit].is_ascii_digit(), "a limit is one decimal integer");
                value = value * 10 + (js[digit] - b'0') as usize;
                digit += 1;
            }
            return value;
        }
        at += 1;
    }
    panic!("site/limits.js does not define the limit")
}

/// A project's total source bytes and its file count: the page's cap, then
/// the hard cap up to which a host other than the page raises it with
/// `wasm_set_limits`.
const SOURCE_BYTES_CAPS: (usize, usize) = (shared_limit("MAX_PROJECT_BYTES"), 16 << 20);
const PROJECT_FILES_CAPS: (usize, usize) = (shared_limit("MAX_PROJECT_FILES"), 2048);
/// The module's memory is the tab's: a program's static storage, a line's
/// macro expansion and the interpreter's memory are bounded, so a program
/// past them is refused, or its allocation fails, rather than exhausting it.
pub(crate) const STATIC_STORAGE_LIMIT: usize = 64 << 20;
pub(crate) const MACRO_EXPANSION_LIMIT: usize = 1 << 20;
pub(crate) const VM_MEMORY_LIMIT: u64 = 512 << 20;

thread_local! {
    /// The instance's caps: source bytes, then files.
    static PROJECT_LIMITS: Cell<(usize, usize)> =
        const { Cell::new((SOURCE_BYTES_CAPS.0, PROJECT_FILES_CAPS.0)) };
}
/// Maximum captured stdout/stderr bytes per run so runaway prints cannot OOM the tab.
const MAX_OUTPUT_BYTES: usize = 256 * 1024;
/// Maximum simultaneously open in-memory `tmpfile()` descriptors per run.
const MAX_TMPFILES: usize = 64;
/// Maximum total bytes stored across all open in-memory `tmpfile()` buffers per run.
const MAX_TMPFILE_BYTES: usize = 16 * 1024 * 1024;
/// Maximum environment variables stored by `setenv()` per run.
const MAX_ENV_VARS: usize = 256;
/// Linear WASM stack size configured in `.cargo/config.toml`.
pub(crate) const WASM_STACK_BYTES: usize = 8 * 1024 * 1024;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn host_now_ms() -> f64;
    fn host_epoch_secs() -> i64;
    fn host_write(fd: i32, ptr: *const u8, len: usize);
    fn host_gfx_submit(ptr: *const u8, len: usize);
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_now_ms() -> f64 {
    0.0
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_epoch_secs() -> i64 {
    0
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_write(_fd: i32, _ptr: *const u8, _len: usize) {}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn host_gfx_submit(_ptr: *const u8, _len: usize) {}

pub(crate) fn now_ms() -> f64 {
    unsafe { host_now_ms() }
}

pub(crate) fn epoch_secs() -> i64 {
    unsafe { host_epoch_secs() }
}

pub(crate) fn submit_gfx_buffer(buf: &[u8]) {
    if !buf.is_empty() {
        unsafe {
            host_gfx_submit(buf.as_ptr(), buf.len());
        }
    }
}

pub(crate) fn write_stderr_notice(msg: &str) {
    if !msg.is_empty() {
        unsafe {
            host_write(2, msg.as_ptr(), msg.len());
        }
    }
}

struct MemFile {
    data: Vec<u8>,
    pos: usize,
}

pub(crate) struct BrowserHost {
    stdout_len: usize,
    stderr_len: usize,
    stdout_truncated: bool,
    stderr_truncated: bool,
    start_ms: f64,
    env: BTreeMap<String, String>,
    files: BTreeMap<i64, MemFile>,
    next_fd: i64,
    pub(crate) gfx: gfx::PlaygroundGfx,
}

impl BrowserHost {
    pub(crate) fn new(suspendable: bool) -> Self {
        Self {
            stdout_len: 0,
            stderr_len: 0,
            stdout_truncated: false,
            stderr_truncated: false,
            start_ms: now_ms(),
            env: BTreeMap::new(),
            files: BTreeMap::new(),
            next_fd: 3,
            gfx: gfx::PlaygroundGfx::new(suspendable),
        }
    }

    fn append_stream(written: &mut usize, truncated: &mut bool, fd: i32, buf: &[u8]) -> i64 {
        if buf.is_empty() {
            return 0;
        }
        let remain = MAX_OUTPUT_BYTES.saturating_sub(*written);
        let take = buf.len().min(remain);
        if take > 0 {
            *written += take;
            unsafe {
                host_write(fd, buf.as_ptr(), take);
            }
        }
        if take < buf.len() && !*truncated {
            *truncated = true;
            let notice = b"\n[output truncated at 256 KiB]\n";
            unsafe {
                host_write(fd, notice.as_ptr(), notice.len());
            }
        }
        buf.len() as i64
    }
}

impl Host for BrowserHost {
    fn open(&mut self, _name: &str) -> i64 {
        -1
    }

    fn close(&mut self, fd: i64) -> i64 {
        if self.files.remove(&fd).is_some() {
            0
        } else {
            -1
        }
    }

    fn read(&mut self, fd: i64, buf: &mut [u8]) -> i64 {
        if fd == 0 {
            return 0; // EOF on stdin
        }
        let Some(file) = self.files.get_mut(&fd) else {
            return -1;
        };
        let avail = file.data.len().saturating_sub(file.pos);
        let n = buf.len().min(avail);
        buf[..n].copy_from_slice(&file.data[file.pos..file.pos + n]);
        file.pos += n;
        n as i64
    }

    fn write(&mut self, fd: i64, buf: &[u8]) -> i64 {
        match fd {
            1 => Self::append_stream(&mut self.stdout_len, &mut self.stdout_truncated, 1, buf),
            2 => Self::append_stream(&mut self.stderr_len, &mut self.stderr_truncated, 2, buf),
            _ => {
                let other_bytes: usize = self
                    .files
                    .iter()
                    .filter(|(k, _)| **k != fd)
                    .map(|(_, f)| f.data.len())
                    .sum();
                // Minus EBADF, EFBIG, and ENOSPC.
                let Some(file) = self.files.get_mut(&fd) else {
                    return -9;
                };
                let Some(end) = file.pos.checked_add(buf.len()) else {
                    return -27;
                };
                let next_len = file.data.len().max(end);
                if other_bytes.saturating_add(next_len) > MAX_TMPFILE_BYTES {
                    return -28;
                }
                if end > file.data.len() {
                    file.data.resize(end, 0);
                }
                file.data[file.pos..end].copy_from_slice(buf);
                file.pos = end;
                buf.len() as i64
            }
        }
    }

    fn tmpfile(&mut self) -> i64 {
        if self.files.len() >= MAX_TMPFILES {
            return -1;
        }
        let fd = self.next_fd;
        self.next_fd += 1;
        self.files.insert(
            fd,
            MemFile {
                data: Vec::new(),
                pos: 0,
            },
        );
        fd
    }

    fn seek(&mut self, fd: i64, offset: i64, whence: i32) -> i64 {
        let Some(file) = self.files.get_mut(&fd) else {
            return -1;
        };
        let base = match whence {
            0 => 0i64,
            1 => file.pos as i64,
            2 => file.data.len() as i64,
            _ => return -1,
        };
        let next = base.saturating_add(offset);
        let Ok(next_pos) = usize::try_from(next) else {
            return -1;
        };
        file.pos = next_pos;
        next
    }

    fn getenv(&mut self, name: &str) -> Option<String> {
        self.env.get(name).cloned()
    }

    fn setenv(&mut self, name: &str, value: &str, overwrite: Overwrite) {
        if name.len() > 256 || value.len() > 4096 {
            return;
        }
        if !self.env.contains_key(name) && self.env.len() >= MAX_ENV_VARS {
            return;
        }
        if overwrite == Overwrite::Force || !self.env.contains_key(name) {
            self.env.insert(name.to_string(), value.to_string());
        }
    }

    fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
        0
    }

    fn dlsym(&mut self, _handle: i64, _name: &str) -> i64 {
        0
    }

    fn dlclose(&mut self, _handle: i64) -> i64 {
        -1
    }

    fn dlerror(&mut self) -> Option<String> {
        Some("dlopen is not supported in the browser playground".into())
    }

    fn time(&mut self) -> i64 {
        epoch_secs()
    }

    fn elapsed_micros(&mut self) -> i64 {
        let dt_ms = (now_ms() - self.start_ms).max(0.0);
        (dt_ms * 1000.0) as i64
    }

    fn supplies_ext(&self, name: &str) -> bool {
        gfx::PlaygroundGfx::supplies(name)
    }

    fn call_ext(
        &mut self,
        name: &str,
        args: &[i64],
        mem: &mut VmMemory<'_>,
    ) -> Option<Result<HostCall, C5Error>> {
        if gfx::PlaygroundGfx::supplies(name) {
            Some(self.gfx.call(name, args, mem))
        } else {
            None
        }
    }
}

/// Attach the virtual `<playground.h>` header and `__BADC_PLAYGROUND__` macro
/// to a compilation's options without touching user files or native stdlib headers.
pub(crate) fn attach_playground_headers(
    mut copts: badc::CompileOptions,
    mut vfiles: BTreeMap<String, Vec<u8>>,
) -> badc::CompileOptions {
    vfiles
        .entry("__pg_sys__/playground.h".to_string())
        .or_insert_with(|| gfx::PLAYGROUND_HEADER_H.as_bytes().to_vec());
    let mut isys = copts.isystem_paths.clone();
    isys.push("__pg_sys__".to_string());
    let mut defines = vec![("__BADC_PLAYGROUND__".to_string(), "1".to_string())];
    defines.extend(copts.defines.iter().cloned());
    copts = copts
        .with_isystem_paths(isys)
        .with_defines(defines)
        .with_files(vfiles);
    copts
}

pub(crate) fn render_diagnostics_json(diags: &[Diagnostic]) -> String {
    let mut out = String::from("[");
    for (i, d) in diags.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let mut rendered = String::new();
        let _ = d.render(&mut rendered, false);
        let sev = Severity::of(d.level, d.code.class()).word();
        let mut obj = JsonObj::new();
        obj.str("severity", sev);
        obj.str("code", &d.code.to_string());
        obj.str("name", d.code.name());
        obj.str("text", &d.text);
        obj.str("rendered", &rendered);
        match &d.loc {
            Some(loc) => {
                obj.str("file", &loc.file);
                obj.opt_i64("line", Some(i64::from(loc.line)));
                obj.opt_i64("column", loc.columns.map(|c| i64::from(c.start)));
            }
            None => {
                obj.str("file", "");
                obj.opt_i64("line", None);
                obj.opt_i64("column", None);
            }
        }
        out.push_str(&obj.finish());
    }
    out.push(']');
    out
}

pub(crate) fn render_error_diag_json(message: &str) -> String {
    let mut obj = JsonObj::new();
    obj.str("severity", "error");
    obj.str("code", "");
    obj.str("name", "");
    obj.str("text", message);
    obj.str("rendered", message);
    obj.str("file", "");
    obj.opt_i64("line", None);
    obj.opt_i64("column", None);
    let mut arr = String::from("[");
    arr.push_str(&obj.finish());
    arr.push(']');
    arr
}

fn binary_filename(target: Target, kind: BinaryKind) -> String {
    let id = target.id_str();
    match kind {
        BinaryKind::Obj => format!("playground-{id}.o"),
        BinaryKind::Shared => match target.binary_format() {
            BinaryFormat::Elf => format!("libplayground-{id}.so"),
            BinaryFormat::MachO => format!("libplayground-{id}.dylib"),
            BinaryFormat::Pe => format!("playground-{id}.dll"),
            BinaryFormat::Wasm => format!("playground-{id}.wasm"),
        },
        BinaryKind::MacosBundle => format!("playground-{id}.bundle"),
        BinaryKind::Freestanding => format!("playground-{id}-freestanding.elf"),
        BinaryKind::WinGui => format!("playground-{id}-gui.exe"),
        BinaryKind::WinDriver => format!("playground-{id}.sys"),
        BinaryKind::WinNative => format!("playground-{id}-native.exe"),
        BinaryKind::EfiApp => format!("playground-{id}.efi"),
        BinaryKind::EfiBoot => format!("playground-{id}-boot.efi"),
        BinaryKind::EfiRuntime => format!("playground-{id}-runtime.efi"),
        BinaryKind::EfiRom => format!("playground-{id}.rom"),
        BinaryKind::Exe => match target.binary_format() {
            BinaryFormat::Pe => format!("playground-{id}.exe"),
            BinaryFormat::Wasm => format!("playground-{id}.wasm"),
            BinaryFormat::Elf | BinaryFormat::MachO => format!("playground-{id}"),
        },
    }
}

fn binary_format_label(target: Target, kind: BinaryKind, no_pie: bool) -> String {
    let arch = if target.is_wasm64() {
        "wasm64"
    } else if target.is_wasm() {
        "wasm32"
    } else if target.is_x86_64() {
        "x86_64"
    } else {
        "aarch64"
    };
    let wasm_module = || format!("WebAssembly module (.wasm, {arch})");
    match kind {
        BinaryKind::Obj if target.is_wasm() => format!("WebAssembly relocatable (.o) {arch}"),
        BinaryKind::Obj => format!("ELF64 relocatable (.o) {arch}"),
        BinaryKind::Shared => match target.binary_format() {
            BinaryFormat::Elf => format!("ELF64 shared library (.so, {arch})"),
            BinaryFormat::MachO => {
                format!("Mach-O dynamic library (.dylib, {arch}, ad-hoc signed)")
            }
            BinaryFormat::Pe => format!("PE32+ DLL (.dll, {arch})"),
            BinaryFormat::Wasm => wasm_module(),
        },
        BinaryKind::MacosBundle => {
            format!("Mach-O loadable bundle (.bundle, {arch}, ad-hoc signed)")
        }
        BinaryKind::Freestanding => format!("ELF64 freestanding executable ({arch}, no runtime)"),
        BinaryKind::WinGui => format!("PE32+ Windows GUI executable ({arch})"),
        BinaryKind::WinDriver => format!("PE32+ Windows kernel driver (.sys, {arch})"),
        BinaryKind::WinNative => format!("PE32+ Windows NT native ({arch})"),
        BinaryKind::EfiApp => format!("PE32+ UEFI application (.efi, {arch})"),
        BinaryKind::EfiBoot => format!("PE32+ UEFI boot service driver (.efi, {arch})"),
        BinaryKind::EfiRuntime => format!("PE32+ UEFI runtime driver (.efi, {arch})"),
        BinaryKind::EfiRom => format!("PE32+ UEFI option ROM (.rom, {arch})"),
        BinaryKind::Exe => match target.binary_format() {
            BinaryFormat::Elf if no_pie => format!("ELF64 executable ({arch}, no-PIE)"),
            BinaryFormat::Elf => format!("ELF64 PIE executable ({arch})"),
            BinaryFormat::MachO => format!("Mach-O executable ({arch}, ad-hoc signed)"),
            BinaryFormat::Pe => format!("PE32+ console executable ({arch})"),
            BinaryFormat::Wasm => wasm_module(),
        },
    }
}

pub(crate) fn pack_bytes(bytes: Vec<u8>) -> u64 {
    let boxed = bytes.into_boxed_slice();
    let len = boxed.len();
    let ptr = Box::into_raw(boxed) as *mut u8 as usize;
    (ptr as u64) | ((len as u64) << 32)
}

fn pack_response(meta_json: &str, binary: &[u8]) -> u64 {
    let meta = meta_json.as_bytes();
    let total = 4 + meta.len() + 4 + binary.len();
    let mut buf = Vec::with_capacity(total);
    buf.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    buf.extend_from_slice(meta);
    buf.extend_from_slice(&(binary.len() as u32).to_le_bytes());
    buf.extend_from_slice(binary);
    pack_bytes(buf)
}

pub(crate) fn read_lp_str<'a>(input: &'a [u8], pos: &mut usize) -> Option<&'a str> {
    let len_end = pos.checked_add(4)?;
    if len_end > input.len() {
        return None;
    }
    let len = u32::from_le_bytes(input[*pos..len_end].try_into().ok()?) as usize;
    *pos = len_end;
    let data_end = pos.checked_add(len)?;
    if data_end > input.len() {
        return None;
    }
    let s = core::str::from_utf8(&input[*pos..data_end]).ok()?;
    *pos = data_end;
    Some(s)
}

pub(crate) fn read_u32_le(input: &[u8], pos: &mut usize) -> Option<u32> {
    let end = pos.checked_add(4)?;
    if end > input.len() {
        return None;
    }
    let v = u32::from_le_bytes(input[*pos..end].try_into().ok()?);
    *pos = end;
    Some(v)
}

/// `raw` as a project path: relative, `/`-separated, at most 256 bytes,
/// each segment of letters, digits, spaces and `._+-`.
pub(crate) fn sanitize_project_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err(format!("invalid filename `{raw}`"));
    }
    if trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(format!("filename `{raw}` contains control characters"));
    }
    if trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.ends_with('/')
        || trimmed.ends_with('\\')
        || trimmed.contains(':')
    {
        return Err(format!("filename `{raw}` must be a relative path"));
    }
    let mut parts = Vec::new();
    for seg in trimmed.split(['/', '\\']) {
        match seg {
            "" | "." => continue,
            ".." => return Err(format!("filename `{raw}` cannot contain `..`")),
            s => {
                if !s.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-' | b' ')
                }) {
                    return Err(format!("filename `{raw}` contains invalid characters"));
                }
                parts.push(s);
            }
        }
    }
    if parts.is_empty() {
        return Err(format!("invalid filename `{raw}`"));
    }
    Ok(parts.join("/"))
}

fn classify_file(name: &str, single_file_asm_override: Option<bool>) -> UnitKind {
    if let Some(asm_pp) = single_file_asm_override {
        return if asm_pp {
            UnitKind::AsmWithCpp
        } else {
            UnitKind::Asm
        };
    }
    let Some((_, ext)) = name.rsplit_once('.') else {
        return UnitKind::HeaderOrData;
    };
    let table = include_str!("../../site/extensions.js")
        .split('`')
        .nth(1)
        .expect("source extension table");
    let mut kind = UnitKind::HeaderOrData;
    for row in table.trim().lines() {
        let mut fields = row.split_ascii_whitespace();
        let language = fields.next().unwrap();
        if language == "asm_cpp" {
            if fields.any(|suffix| ext == suffix) {
                return UnitKind::AsmWithCpp;
            }
        } else if fields.any(|suffix| ext.eq_ignore_ascii_case(suffix)) {
            kind = match language {
                "c" => UnitKind::C,
                "modula2" => UnitKind::Modula2,
                "hare" => UnitKind::Hare,
                "c3" => UnitKind::C3,
                "zig" => UnitKind::Zig,
                "fortran" => UnitKind::Fortran,
                "rust" => UnitKind::Rust,
                "asm" => UnitKind::Asm,
                _ => unreachable!(),
            };
        }
    }
    kind
}

#[test]
fn project_extensions() {
    for ext in ["mod", "def", "m2", "mi", "M2", "MI"] {
        assert_eq!(classify_file(&format!("P.{ext}"), None), UnitKind::Modula2);
    }
    for ext in badc::fortran::SourceForm::extensions() {
        assert_eq!(classify_file(&format!("p.{ext}"), None), UnitKind::Fortran);
    }
    assert_eq!(classify_file("p.rs", None), UnitKind::Rust);
    assert_eq!(classify_file("p.S", None), UnitKind::AsmWithCpp);
    assert_eq!(classify_file("p.sx", None), UnitKind::AsmWithCpp);
    assert_eq!(classify_file("p.SX", None), UnitKind::HeaderOrData);
    assert_eq!(classify_file("p.s", None), UnitKind::Asm);
    assert_eq!(classify_file("p.h", None), UnitKind::HeaderOrData);
    assert_eq!(classify_file("p.c", Some(false)), UnitKind::Asm);
}

fn render_string_array_json(items: &[&str]) -> String {
    let mut out = String::from("[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_str(&mut out, item);
    }
    out.push(']');
    out
}

/// Rows of a line map for an output whose line `base + k` shows what
/// `lines[k]` places, its file named through `names` and the unit's name,
/// and each file entered once in `files`.
fn map_rows(
    lines: &[Option<(u32, u32)>],
    names: &[String],
    unit: &str,
    base: usize,
    files: &mut Vec<String>,
    rows: &mut Vec<(usize, usize, u32)>,
) {
    for (offset, loc) in lines.iter().enumerate() {
        let Some((fidx, src_line)) = loc else {
            continue;
        };
        let raw = names.get(*fidx as usize).map(String::as_str).unwrap_or("");
        let fname = if raw.is_empty() { unit } else { raw };
        let unified = match files.iter().position(|f| f == fname) {
            Some(i) => i,
            None => {
                files.push(fname.to_string());
                files.len() - 1
            }
        };
        rows.push((base + offset, unified, *src_line));
    }
}

fn render_line_map_json(files: &[String], rows: &[(usize, usize, u32)]) -> String {
    if rows.is_empty() {
        return "null".into();
    }
    use std::fmt::Write as _;
    let mut out = String::from("{\"files\":[");
    for (i, f) in files.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_str(&mut out, f);
    }
    out.push_str("],\"rows\":[");
    for (i, &(asm_line, file_idx, src_line)) in rows.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "[{asm_line},{file_idx},{src_line}]");
    }
    out.push_str("]}");
    out
}

struct ResponseMeta<'a> {
    ok: bool,
    mode: &'a str,
    target: &'a str,
    error: &'a str,
    exit_code: Option<i64>,
    stdout: &'a str,
    asm: &'a str,
    ssa: &'a str,
    pp: &'a str,
    compile_ms: f64,
    run_ms: f64,
    binary_name: &'a str,
    binary_format: &'a str,
    binary_kind: &'a str,
    binary_size: usize,
    asm_line_map_json: String,
    ssa_line_map_json: String,
    linked_units_json: String,
    diagnostics_json: String,
    suspended: bool,
    suspend_tag: u64,
    gfx_used: bool,
    engine: Engine,
    /// The target a Wasm run was compiled for.
    engine_target: &'a str,
    engine_note: &'a str,
    argv_json: String,
}

impl<'a> ResponseMeta<'a> {
    fn ok(mode: &'a str, target: &'a str) -> Self {
        Self {
            ok: true,
            mode,
            target,
            error: "",
            exit_code: None,
            stdout: "",
            asm: "",
            ssa: "",
            pp: "",
            compile_ms: 0.0,
            run_ms: 0.0,
            binary_name: "",
            binary_format: "",
            binary_kind: "",
            binary_size: 0,
            asm_line_map_json: "null".into(),
            ssa_line_map_json: "null".into(),
            linked_units_json: "[]".into(),
            diagnostics_json: "[]".into(),
            suspended: false,
            suspend_tag: 0,
            gfx_used: false,
            engine: Engine::Interp,
            engine_target: "",
            engine_note: "",
            argv_json: "[]".into(),
        }
    }

    fn finish(self, binary: &[u8]) -> u64 {
        let mut obj = JsonObj::new();
        obj.bool("ok", self.ok);
        obj.str("mode", self.mode);
        obj.str("target", self.target);
        obj.str("error", self.error);
        obj.opt_i64("exit_code", self.exit_code);
        obj.str("stdout", self.stdout);
        obj.str("stderr", "");
        obj.str("asm", self.asm);
        obj.str("ssa", self.ssa);
        obj.str("pp", self.pp);
        obj.f64("compile_ms", self.compile_ms);
        obj.f64("run_ms", self.run_ms);
        obj.str("binary_name", self.binary_name);
        obj.str("binary_format", self.binary_format);
        obj.str("binary_kind", self.binary_kind);
        obj.usize("binary_size", self.binary_size);
        obj.str("version", badc::VERSION_LINE);
        obj.raw("asm_line_map", &self.asm_line_map_json);
        obj.raw("ssa_line_map", &self.ssa_line_map_json);
        obj.raw("linked_units", &self.linked_units_json);
        obj.raw("diagnostics", &self.diagnostics_json);
        obj.bool("suspended", self.suspended);
        obj.u64("suspend_tag", self.suspend_tag);
        obj.bool("gfx_used", self.gfx_used);
        obj.str("engine", self.engine.as_str());
        obj.str("engine_target", self.engine_target);
        obj.str("engine_note", self.engine_note);
        obj.raw("argv", &self.argv_json);
        pack_response(&obj.finish(), binary)
    }
}

struct ActiveRun {
    session: VmSession<BrowserHost>,
    target: &'static str,
    binary_kind: &'static str,
    compile_ms: f64,
    total_run_ms: f64,
    linked_units_json: String,
    diagnostics_json: String,
    engine_note: String,
}

thread_local! {
    static ACTIVE_RUN: RefCell<Option<ActiveRun>> = const { RefCell::new(None) };
}

fn finish_run_step(mut active: ActiveRun, step: Result<VmStep, C5Error>, slice_ms: f64) -> u64 {
    active.total_run_ms += slice_ms;
    let mut res = ResponseMeta::ok("run", active.target);
    let engine_note = core::mem::take(&mut active.engine_note);
    res.engine_note = &engine_note;
    res.compile_ms = active.compile_ms;
    res.run_ms = active.total_run_ms;
    res.binary_kind = active.binary_kind;
    res.linked_units_json = active.linked_units_json.clone();
    res.diagnostics_json = active.diagnostics_json.clone();
    res.gfx_used = active.session.host().gfx.was_used();
    match step {
        Ok(VmStep::Suspended(tag)) => {
            res.suspended = true;
            res.suspend_tag = tag;
            active.engine_note = engine_note.clone();
            ACTIVE_RUN.with(|slot| *slot.borrow_mut() = Some(active));
            res.finish(&[])
        }
        Ok(VmStep::Exited(code)) => {
            active.session.host_mut().gfx.flush_on_exit();
            res.gfx_used = active.session.host().gfx.was_used();
            res.exit_code = Some(code);
            res.finish(&[])
        }
        Err(e) => {
            active.session.host_mut().gfx.flush_on_exit();
            res.gfx_used = active.session.host().gfx.was_used();
            let msg = e.to_string();
            res.ok = false;
            res.error = &msg;
            res.finish(&[])
        }
    }
}

fn error_response(mode: &str, target: &str, message: &str, diags: Option<&[Diagnostic]>) -> u64 {
    let mut res = ResponseMeta::ok(mode, target);
    res.ok = false;
    res.error = message;
    res.diagnostics_json = match diags {
        Some(ds) if !ds.is_empty() => render_diagnostics_json(ds),
        _ => render_error_diag_json(message),
    };
    res.finish(&[])
}

pub(crate) struct PreparedProject {
    pub(crate) files: Vec<ProjectFile>,
    pub(crate) virtual_files: BTreeMap<String, Vec<u8>>,
}

pub(crate) fn prepare_project_files(
    raw_files: Vec<(String, String)>,
    single_asm_override: Option<bool>,
) -> Result<PreparedProject, String> {
    let mut project_files: Vec<ProjectFile> = Vec::with_capacity(raw_files.len());
    let mut virtual_files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut seen_names: BTreeSet<String> = BTreeSet::new();
    let mut total_bytes: usize = 0;

    for (raw_name, content) in raw_files {
        let clean_name = sanitize_project_path(&raw_name)?;
        if !seen_names.insert(clean_name.clone()) {
            return Err(format!("duplicate project filename `{clean_name}`"));
        }
        total_bytes = total_bytes.saturating_add(content.len());
        let kind = classify_file(&clean_name, single_asm_override);
        virtual_files.insert(clean_name.clone(), content.as_bytes().to_vec());
        project_files.push(ProjectFile {
            name: clean_name,
            content,
            kind,
            group: Vec::new(),
            frontend: Default::default(),
            hare: None,
            option_warnings: Vec::new(),
        });
    }

    let (max_bytes, _) = PROJECT_LIMITS.get();
    if total_bytes > max_bytes {
        return Err(format!(
            "source exceeds the {max_bytes}-byte ({} KiB) limit ({total_bytes} bytes)",
            max_bytes / 1024
        ));
    }
    Ok(PreparedProject {
        files: project_files,
        virtual_files,
    })
}

pub(crate) fn read_raw_files(req: &[u8], pos: &mut usize) -> Result<Vec<(String, String)>, String> {
    let Some(file_count) = read_u32_le(req, pos) else {
        return Err("malformed multi-file playground request".into());
    };
    let (_, max_files) = PROJECT_LIMITS.get();
    if file_count as usize > max_files {
        return Err(format!("project exceeds maximum of {max_files} files"));
    }
    let mut raw_files = Vec::with_capacity(file_count as usize);
    for _ in 0..file_count {
        let (Some(name), Some(content)) = (read_lp_str(req, pos), read_lp_str(req, pos)) else {
            return Err("truncated multi-file payload".into());
        };
        raw_files.push((name.to_string(), content.to_string()));
    }
    Ok(raw_files)
}

pub(crate) struct CompiledInterp {
    pub(crate) primary: Program,
    pub(crate) extra: Vec<Program>,
    /// How many of `extra` the project lists ahead of `primary`.
    pub(crate) ahead: usize,
    pub(crate) run_copts: badc::CompileOptions,
    pub(crate) argv: Vec<String>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) compile_ms: f64,
}

pub(crate) fn compile_interp_project(
    units: &[&ProjectFile],
    target: Target,
    copts: badc::CompileOptions,
    prog_args: Vec<String>,
    asm_err: &str,
) -> Result<CompiledInterp, (String, Vec<Diagnostic>)> {
    if units.is_empty() {
        return Err((
            "badc: error: no compilable source files (.c, .mod, .ha, .c3, .zig, .f90, .f) in project"
                .into(),
            Vec::new(),
        ));
    }
    if units
        .iter()
        .any(|u| matches!(u.kind, UnitKind::Asm | UnitKind::AsmWithCpp))
    {
        return Err((asm_err.into(), Vec::new()));
    }

    let mut run_copts = copts.with_no_entry_point(true);
    let mut defines = vec![("__BADC_INTERP__".to_string(), "1".to_string())];
    defines.extend(run_copts.defines.iter().cloned());
    run_copts = run_copts.with_defines(defines);

    let t0 = now_ms();
    let mut programs: Vec<Program> = Vec::with_capacity(units.len());
    let mut all_diags: Vec<Diagnostic> = Vec::new();
    let mut entry_idx: Option<usize> = None;

    for unit in units {
        match compile_unit(unit, target, &run_copts, true) {
            Ok(p) => {
                all_diags.extend(p.warnings.iter().cloned());
                if p.entry_name.is_some() {
                    if entry_idx.is_some() {
                        return Err((
                            "badc: error: multiple source files define an entry function (`main`)"
                                .into(),
                            all_diags,
                        ));
                    }
                    entry_idx = Some(programs.len());
                }
                programs.push(p);
            }
            Err(e) => {
                let msg = e.to_string();
                all_diags.extend(e.diagnostics().iter().cloned());
                return Err((msg, all_diags));
            }
        }
    }
    if all_diags.iter().any(|d| d.level == Level::Error) {
        return Err(("badc: error: warnings treated as errors".into(), all_diags));
    }
    let Some(main_pos) = entry_idx else {
        return Err((
            "badc: error: main() not defined in any project source file".into(),
            all_diags,
        ));
    };
    let total_static: u64 = programs.iter().fold(0u64, |acc, p| {
        acc.saturating_add(p.image_len() as u64)
            .saturating_add(p.tls_len() as u64)
    });
    if total_static > STATIC_STORAGE_LIMIT as u64 {
        return Err((
            format!(
                "badc: error: program static storage ({total_static} bytes) exceeds the {STATIC_STORAGE_LIMIT}-byte playground limit"
            ),
            all_diags,
        ));
    }
    let compile_ms = (now_ms() - t0).max(0.0);
    let mut argv = vec!["playground".to_string()];
    argv.extend(prog_args);
    let primary = programs.remove(main_pos);
    Ok(CompiledInterp {
        primary,
        extra: programs,
        ahead: main_pos,
        run_copts,
        argv,
        diagnostics: all_diags,
        compile_ms,
    })
}

/// The engine of a run whose request asks for `asked`: the interpreter with
/// the reason, or `Engine::Wasm`. A flag only the interpreter implements needs
/// it, and a `--target` flag asks for that target's data model, which the
/// interpreter follows; the page's own platform selection does not.
fn choose_engine(asked: Engine, parsed: &ParsedFlags) -> (Engine, String) {
    let interpreter = |why: &str| (Engine::Interp, why.to_string());
    if asked == Engine::Interp {
        interpreter("")
    } else if parsed.track_pointers {
        interpreter("--track-pointers checks accesses in the interpreter")
    } else if parsed.trace {
        interpreter("--trace prints what the interpreter executes")
    } else if parsed.mode_override == Some(RequestMode::Run) {
        interpreter("--interp names the interpreter")
    } else if parsed.names_target && parsed.target != wasm_build::TARGET {
        let why = format!("the flags name the target {}", parsed.target.id_str());
        (Engine::Interp, why)
    } else {
        (Engine::Wasm, String::new())
    }
}

/// What a run executes, as the request states it.
struct RunRequest<'a> {
    flags: &'a str,
    units: &'a [&'a ProjectFile],
    target: Target,
    binary_kind: BinaryKind,
    linked_units_json: String,
    resumable: bool,
}

/// The program of a run by the Wasm engine, compiled with the request's flags
/// for `wasm32-wasi`. The reply carries the module, which the host runs with
/// the exports of `program.rs`.
fn wasm_run_reply(
    run: &RunRequest<'_>,
    files: &BTreeMap<String, Vec<u8>>,
    debug: bool,
) -> Result<u64, (String, Vec<Diagnostic>)> {
    let t0 = now_ms();
    let epoch = epoch_secs();
    let mut parsed = parse_cli_flags(run.flags, wasm_build::TARGET, epoch)
        .map_err(|msg| (format!("badc: error: {msg}"), Vec::new()))?;
    if debug {
        parsed.copts = parsed.copts.with_optimize(false);
        parsed.nopts.optimize = false;
        parsed.nopts.debug_info = true;
    }
    let copts = (parsed.copts)
        .with_static_storage_limit(STATIC_STORAGE_LIMIT)
        .with_macro_expansion_limit(MACRO_EXPANSION_LIMIT);
    let copts = attach_playground_headers(copts, files.clone());
    let entry = parsed.entry_symbol.as_deref();
    let built = wasm_build::build_wasm_program(run.units, &copts, &parsed.nopts, entry, epoch)?;
    let argv: Vec<&str> = std::iter::once("playground")
        .chain(parsed.prog_args.iter().map(String::as_str))
        .collect();
    let mut res = ResponseMeta::ok("run", run.target.id_str());
    res.engine = Engine::Wasm;
    res.engine_target = wasm_build::TARGET.id_str();
    res.compile_ms = (now_ms() - t0).max(0.0);
    res.binary_kind = BinaryKind::Exe.as_str();
    res.binary_size = built.image.len();
    res.linked_units_json = run.linked_units_json.clone();
    res.diagnostics_json = render_diagnostics_json(&built.diagnostics);
    res.argv_json = render_string_array_json(&argv);
    Ok(res.finish(&built.image))
}

/// The reply of a run by the interpreter, up to its first suspension.
fn interp_run_reply(
    run: RunRequest<'_>,
    copts: CompileOptions,
    prog_args: Vec<String>,
    (track_pointers, trace): (bool, bool),
    engine_note: String,
) -> u64 {
    let RunRequest {
        units,
        target,
        binary_kind,
        linked_units_json,
        resumable,
        ..
    } = run;
    let compiled = match compile_interp_project(
        units,
        target,
        copts,
        prog_args,
        "badc: error: assembly source (.s/.S) cannot run in the C SSA interpreter; switch Output to Download Binary to assemble and link a native binary",
    ) {
        Ok(c) => c,
        Err((msg, diags)) => {
            return error_response("run", target.id_str(), &msg, Some(&diags));
        }
    };
    let host = BrowserHost::new(resumable);
    let sources = badc::OnDemandSources::new(target, compiled.run_copts)
        .with_programs(compiled.extra, compiled.ahead);
    let mut vm = Vm::with_sources(compiled.primary, host, &sources)
        .with_args(compiled.argv)
        .with_memory_limit(VM_MEMORY_LIMIT);
    if track_pointers {
        vm = vm.with_pointer_tracking();
    }
    if trace {
        vm = vm.with_trace();
    }
    let t_run_start = now_ms();
    let mut session = vm.into_session();
    let step = session.start();
    let slice_ms = (now_ms() - t_run_start).max(0.0);

    if resumable {
        let active = ActiveRun {
            session,
            target: target.id_str(),
            binary_kind: binary_kind.as_str(),
            compile_ms: compiled.compile_ms,
            total_run_ms: 0.0,
            linked_units_json,
            diagnostics_json: render_diagnostics_json(&compiled.diagnostics),
            engine_note,
        };
        return finish_run_step(active, step, slice_ms);
    }

    let mut res = ResponseMeta::ok("run", target.id_str());
    res.compile_ms = compiled.compile_ms;
    res.run_ms = slice_ms;
    res.engine_note = &engine_note;
    res.binary_kind = binary_kind.as_str();
    res.linked_units_json = linked_units_json;
    res.diagnostics_json = render_diagnostics_json(&compiled.diagnostics);
    match step {
        Ok(VmStep::Exited(code)) => {
            session.host_mut().gfx.flush_on_exit();
            res.gfx_used = session.host().gfx.was_used();
            res.exit_code = Some(code);
            res.finish(&[])
        }
        Ok(VmStep::Suspended(tag)) => {
            res.gfx_used = session.host().gfx.was_used();
            let msg = format!(
                "badc: error: pg_frame() suspended (tag {tag}) in non-resumable wasm_run; use wasm_run_start / wasm_run_resume"
            );
            res.ok = false;
            res.error = &msg;
            res.finish(&[])
        }
        Err(e) => {
            session.host_mut().gfx.flush_on_exit();
            res.gfx_used = session.host().gfx.was_used();
            let msg = e.to_string();
            res.ok = false;
            res.error = &msg;
            res.finish(&[])
        }
    }
}

fn handle_request(req: &[u8], resumable: bool) -> u64 {
    fit_expr_depth_to_stack(WASM_STACK_BYTES);
    if resumable {
        ACTIVE_RUN.with(|slot| *slot.borrow_mut() = None);
    }

    let mut pos = 0;
    let (Some(mode_s), Some(target_s), Some(flags_s), Some(source)) = (
        read_lp_str(req, &mut pos),
        read_lp_str(req, &mut pos),
        read_lp_str(req, &mut pos),
        read_lp_str(req, &mut pos),
    ) else {
        return error_response("run", "linux-x64", "malformed playground request", None);
    };
    let binary_kind_s = read_lp_str(req, &mut pos).unwrap_or("exe");

    let req_mode = RequestMode::parse(mode_s);
    let asked_engine = Engine::of_mode(mode_s);
    let default_target = Target::parse(Some(target_s)).unwrap_or(Target::LinuxX64);
    let req_binary_kind = BinaryKind::parse(binary_kind_s);

    // Optional multi-file section appended after `binary_kind`:
    //   active_file: lp_str, file_count: u32, then file_count * (name: lp_str, content: lp_str)
    let mut active_file_raw: Option<&str> = None;
    let mut raw_files: Vec<(String, String)> = Vec::new();
    if pos < req.len() {
        active_file_raw = read_lp_str(req, &mut pos);
        raw_files = match read_raw_files(req, &mut pos) {
            Ok(files) => files,
            Err(msg) => {
                return error_response(req_mode.as_str(), default_target.id_str(), &msg, None);
            }
        };
    }

    let now_epoch = epoch_secs();
    let parsed = match parse_cli_flags(flags_s, default_target, now_epoch) {
        Ok(p) => p,
        Err(msg) => {
            return error_response(
                req_mode.as_str(),
                default_target.id_str(),
                &format!("badc: error: {msg}"),
                None,
            );
        }
    };

    // Handle `--explain <sel>` directly.
    if let Some(sel) = &parsed.explain {
        let mut text = String::new();
        if let Some(selector) = Selector::parse(sel) {
            for code in selector.codes() {
                let _ = badc::diag::explain(&mut text, code);
            }
        }
        if text.is_empty() {
            text = format!("badc: error: unknown diagnostic `{sel}`\n");
        }
        let mut res = ResponseMeta::ok("run", parsed.target.id_str());
        res.exit_code = Some(0);
        res.stdout = &text;
        return res.finish(&[]);
    }

    // Passive modes (Asm/SSA/-E) must never silently execute guest code via `--interp`.
    let mode = match req_mode {
        RequestMode::Build | RequestMode::Check => req_mode,
        RequestMode::Run => parsed.mode_override.unwrap_or(req_mode),
        _ => match parsed.mode_override {
            Some(RequestMode::Run) => req_mode,
            other => other.unwrap_or(req_mode),
        },
    };
    let target = parsed.target;
    let (engine, mut engine_note) = choose_engine(asked_engine, &parsed);
    let binary_kind = parsed.binary_kind_override.unwrap_or(req_binary_kind);
    let mut copts = (parsed.copts)
        .with_static_storage_limit(STATIC_STORAGE_LIMIT)
        .with_macro_expansion_limit(MACRO_EXPANSION_LIMIT);
    let mut nopts = parsed.nopts;

    if binary_kind == BinaryKind::Freestanding {
        copts = copts.with_freestanding(true);
    }

    // Validate target vs binary type before building a native binary.
    if mode == RequestMode::Build
        && let Err(msg) = binary_kind.validate_target(target)
    {
        return error_response(
            "build",
            target.id_str(),
            &format!("badc: error: {msg}"),
            None,
        );
    }

    // Normalize project files (or synthesize single file for backwards compatibility).
    let single_asm_override = if raw_files.len() <= 1 && copts.asm_source {
        Some(parsed.asm_preprocess)
    } else {
        None
    };

    if raw_files.is_empty() {
        let default_name = if copts.asm_source {
            "playground.s"
        } else {
            "playground.c"
        };
        raw_files.push((default_name.to_string(), source.to_string()));
    }

    let prepared = match prepare_project_files(raw_files, single_asm_override) {
        Ok(res) => res,
        Err(msg) => return error_response(mode.as_str(), target.id_str(), &msg, None),
    };
    let project_files = prepared.files;
    copts = attach_playground_headers(copts, prepared.virtual_files);

    let active_file_name = active_file_raw
        .and_then(|raw| sanitize_project_path(raw).ok())
        .filter(|name| project_files.iter().any(|f| f.name == *name));

    // Preprocess-only (`-E`): preprocess the active file (or first C / .S file).
    if mode == RequestMode::Preprocess {
        let target_file = active_file_name
            .as_deref()
            .and_then(|name| project_files.iter().find(|f| f.name == name))
            .or_else(|| {
                project_files
                    .iter()
                    .find(|f| matches!(f.kind, UnitKind::C | UnitKind::AsmWithCpp))
            })
            .or_else(|| project_files.first())
            .unwrap();
        if target_file.kind == UnitKind::Fortran {
            let t0 = now_ms();
            match link::preprocess_fortran(target_file, &copts, parsed.frontend) {
                Ok(pp) => {
                    let mut res = ResponseMeta::ok("pp", target.id_str());
                    res.pp = &pp;
                    res.compile_ms = (now_ms() - t0).max(0.0);
                    res.binary_kind = binary_kind.as_str();
                    return res.finish(&[]);
                }
                Err(e) => {
                    let msg = e.to_string();
                    return error_response("pp", target.id_str(), &msg, Some(e.diagnostics()));
                }
            }
        }
        if target_file.kind.is_frontend() {
            let msg = format!(
                "badc: error: `-E` preprocesses C, Fortran, and assembly; `{}` is a {} source",
                target_file.name,
                target_file.kind.language()
            );
            return error_response("pp", target.id_str(), &msg, None);
        }
        let mut pp_opts = copts.with_source_label(target_file.name.clone());
        if matches!(target_file.kind, UnitKind::Asm | UnitKind::AsmWithCpp) {
            let mut defines = vec![("__ASSEMBLER__".to_string(), "1".to_string())];
            defines.extend(pp_opts.defines.iter().cloned());
            pp_opts = pp_opts.with_asm_source(true).with_defines(defines);
        }
        let t0 = now_ms();
        match Compiler::preprocess(target_file.content.clone(), target, pp_opts) {
            Ok(pp) => {
                let mut res = ResponseMeta::ok("pp", target.id_str());
                res.pp = &pp;
                res.compile_ms = (now_ms() - t0).max(0.0);
                res.binary_kind = binary_kind.as_str();
                return res.finish(&[]);
            }
            Err(e) => {
                let msg = e.to_string();
                return error_response("pp", target.id_str(), &msg, Some(e.diagnostics()));
            }
        }
    }

    let units = link::project_units(
        project_files,
        active_file_name.as_deref(),
        parsed.frontend,
        &parsed.language_options,
    );
    let units: Vec<&ProjectFile> = units.iter().collect();

    if units.is_empty() {
        return error_response(
            mode.as_str(),
            target.id_str(),
            "badc: error: no compilable source files (.c, .s, .S, .mod, .ha, .c3, .zig, .f90, .f) in project",
            None,
        );
    }

    let unit_names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
    let linked_units_json = if units.len() > 1 {
        render_string_array_json(&unit_names)
    } else {
        "[]".into()
    };

    let t_compile_start = now_ms();

    match mode {
        RequestMode::Run => {
            let run = RunRequest {
                flags: flags_s,
                units: &units,
                target,
                binary_kind,
                linked_units_json,
                resumable,
            };
            if engine == Engine::Wasm {
                match wasm_run_reply(&run, &copts.files, mode_s == "debug-wasm") {
                    Ok(reply) => return reply,
                    Err((msg, diags)) if asked_engine == Engine::Wasm => {
                        return error_response("run", target.id_str(), &msg, Some(&diags));
                    }
                    Err((msg, _)) => engine_note = msg,
                }
            } else if asked_engine == Engine::Wasm {
                let msg = format!("badc: error: the Wasm engine cannot run this: {engine_note}");
                return error_response("run", target.id_str(), &msg, None);
            }
            let watch = (parsed.track_pointers, parsed.trace);
            interp_run_reply(run, copts, parsed.prog_args, watch, engine_note)
        }

        RequestMode::Asm | RequestMode::Ssa => {
            let unit_copts = copts.with_no_entry_point(true);
            nopts.output_kind = OutputKind::Relocatable;
            nopts.listing = true;
            if mode == RequestMode::Ssa || parsed.dump_ssa {
                nopts = nopts.with_dump_ssa();
            }

            let multi = units.len() > 1;
            let mut all_diags: Vec<Diagnostic> = Vec::new();
            let mut asm_out = String::new();
            let mut ssa_out = String::new();
            // The files both views' line maps name, and each view's rows.
            let mut map_files: Vec<String> = Vec::new();
            let mut asm_rows: Vec<(usize, usize, u32)> = Vec::new();
            let mut ssa_rows: Vec<(usize, usize, u32)> = Vec::new();

            for (idx, unit) in units.iter().enumerate() {
                let is_asm = matches!(unit.kind, UnitKind::Asm | UnitKind::AsmWithCpp);
                let program = match compile_unit(unit, target, &unit_copts, binary_kind.hosted()) {
                    Ok(p) => p,
                    Err(e) => {
                        let msg = e.to_string();
                        all_diags.extend(e.diagnostics().iter().cloned());
                        return error_response(
                            mode.as_str(),
                            target.id_str(),
                            &msg,
                            Some(&all_diags),
                        );
                    }
                };
                all_diags.extend(program.warnings.iter().cloned());
                if all_diags.iter().any(|d| d.level == Level::Error) {
                    return error_response(
                        mode.as_str(),
                        target.id_str(),
                        "badc: error: warnings treated as errors",
                        Some(&all_diags),
                    );
                }
                match emit_native_reporting(program, target, nopts.clone(), None) {
                    Ok(emitted) => {
                        all_diags.extend(emitted.diagnostics);
                        if all_diags.iter().any(|d| d.level == Level::Error) {
                            return error_response(
                                mode.as_str(),
                                target.id_str(),
                                "badc: error: warnings treated as errors",
                                Some(&all_diags),
                            );
                        }
                        if multi {
                            if idx > 0 {
                                asm_out.push('\n');
                                ssa_out.push('\n');
                            }
                            asm_out.push_str(&format!("; ===== {} =====\n", unit.name));
                            ssa_out.push_str(&format!("; ===== {} =====\n", unit.name));
                        }
                        if is_asm && emitted.listing.is_empty() {
                            asm_out.push_str(&format!(
                                "; Assembled {} bytes of {} relocatable object code ({}).\n\
                                 ; Switch Output to Download Binary to link/inspect hex bytes.\n",
                                emitted.image.len(),
                                target.id_str(),
                                binary_filename(target, BinaryKind::Obj),
                            ));
                        } else {
                            let base_line = asm_out.bytes().filter(|&b| b == b'\n').count();
                            map_rows(
                                &emitted.listing_lines,
                                &emitted.listing_files,
                                &unit.name,
                                base_line,
                                &mut map_files,
                                &mut asm_rows,
                            );
                            asm_out.push_str(&emitted.listing);
                        }
                        if is_asm && emitted.ssa_dump.is_empty() {
                            ssa_out.push_str(
                                "; Raw assembly source (.s/.S) bypasses C-to-SSA lowering.\n",
                            );
                        } else {
                            let base_line = ssa_out.bytes().filter(|&b| b == b'\n').count();
                            map_rows(
                                &emitted.ssa_lines,
                                &emitted.listing_files,
                                &unit.name,
                                base_line,
                                &mut map_files,
                                &mut ssa_rows,
                            );
                            ssa_out.push_str(&emitted.ssa_dump);
                        }
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        all_diags.extend(e.diagnostics().iter().cloned());
                        return error_response(
                            mode.as_str(),
                            target.id_str(),
                            &msg,
                            Some(&all_diags),
                        );
                    }
                }
            }

            let compile_ms = (now_ms() - t_compile_start).max(0.0);
            let mut res = ResponseMeta::ok(mode.as_str(), target.id_str());
            res.asm = &asm_out;
            res.ssa = &ssa_out;
            res.compile_ms = compile_ms;
            res.binary_kind = binary_kind.as_str();
            res.asm_line_map_json = render_line_map_json(&map_files, &asm_rows);
            res.ssa_line_map_json = render_line_map_json(&map_files, &ssa_rows);
            res.linked_units_json = linked_units_json;
            res.diagnostics_json = render_diagnostics_json(&all_diags);
            res.finish(&[])
        }

        RequestMode::Check => {
            let unit_copts = copts.with_no_entry_point(true);
            let mut diags: Vec<Diagnostic> = Vec::new();
            for unit in &units {
                match compile_unit(unit, target, &unit_copts, binary_kind.hosted()) {
                    Ok(program) => diags.extend(program.warnings),
                    Err(e) if !e.diagnostics().is_empty() => {
                        diags.extend(e.diagnostics().iter().cloned());
                    }
                    Err(e) => {
                        return error_response(
                            "check",
                            target.id_str(),
                            &e.to_string(),
                            Some(&diags),
                        );
                    }
                }
            }
            let errors = diags.iter().filter(|d| d.level == Level::Error).count();
            let summary = format!("badc: {errors} error{}", if errors == 1 { "" } else { "s" });
            let mut res = ResponseMeta::ok("check", target.id_str());
            res.ok = errors == 0;
            if errors > 0 {
                res.error = &summary;
            }
            res.compile_ms = (now_ms() - t_compile_start).max(0.0);
            res.diagnostics_json = render_diagnostics_json(&diags);
            res.finish(&[])
        }

        RequestMode::Build => {
            let name = binary_filename(target, binary_kind);
            let shared_name = binary_kind.is_shared().then_some(name.as_str());
            let fmt = binary_format_label(target, binary_kind, parsed.no_pie);

            // Every build links as a project of its units does, against the
            // startup runtime and the target's C library.
            {
                // Multi-file native compilation & linking across `.c`, `.s`, `.S`, and virtual `.h`!
                match build_multi_unit(
                    &units,
                    target,
                    binary_kind,
                    &copts,
                    &nopts,
                    parsed.entry_symbol.as_deref(),
                    parsed.export_all,
                    parsed.no_pie,
                    parsed.dump_ssa,
                    now_epoch,
                    shared_name,
                    &parsed.libs,
                ) {
                    Ok(built) => {
                        let compile_ms = (now_ms() - t_compile_start).max(0.0);
                        let mut res = ResponseMeta::ok("build", target.id_str());
                        res.ssa = &built.ssa_dump;
                        res.compile_ms = compile_ms;
                        res.binary_name = &name;
                        res.binary_format = &fmt;
                        res.binary_kind = binary_kind.as_str();
                        res.binary_size = built.image.len();
                        res.linked_units_json = linked_units_json;
                        res.diagnostics_json = render_diagnostics_json(&built.diagnostics);
                        res.finish(&built.image)
                    }
                    Err((msg, diags)) => {
                        error_response("build", target.id_str(), &msg, Some(&diags))
                    }
                }
            }
        }

        RequestMode::Preprocess => unreachable!(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return core::ptr::NonNull::<u8>::dangling().as_ptr();
    }
    let Ok(layout) = Layout::from_size_align(len, 1) else {
        return core::ptr::null_mut();
    };
    unsafe { alloc(layout) }
}

/// Free a buffer previously returned by `wasm_alloc`, `wasm_version`, or `wasm_run`.
///
/// # Safety
/// `ptr` must be null or point to an allocation of `len` bytes obtained from this module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_dealloc(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    if let Ok(layout) = Layout::from_size_align(len, 1) {
        unsafe { dealloc(ptr, layout) }
    }
}

/// Set the instance's caps on a project's total source bytes and file
/// count, each clamped to its hard cap; `0` restores the page's.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_set_limits(max_source_bytes: usize, max_project_files: usize) {
    let cap = |v: usize, (page, hard): (usize, usize)| if v == 0 { page } else { v.min(hard) };
    let bytes = cap(max_source_bytes, SOURCE_BYTES_CAPS);
    PROJECT_LIMITS.set((bytes, cap(max_project_files, PROJECT_FILES_CAPS)));
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_version() -> u64 {
    let mut s = String::new();
    push_json_str(&mut s, badc::VERSION_LINE);
    pack_bytes(s.into_bytes())
}

/// Execute a length-prefixed playground request and return a packed `(ptr | (len << 32))` response.
///
/// # Safety
/// If `req_ptr` is non-null, it must be valid for reads of `req_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_run(req_ptr: *const u8, req_len: usize) -> u64 {
    if req_ptr.is_null() {
        return error_response("run", "linux-x64", "null request pointer", None);
    }
    let req = unsafe { core::slice::from_raw_parts(req_ptr, req_len) };
    handle_request(req, false)
}

/// Start a resumable playground request (supporting cooperative `pg_frame()`
/// suspension) and return the same packed response format as `wasm_run`.
///
/// # Safety
/// If `req_ptr` is non-null, it must be valid for reads of `req_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_run_start(req_ptr: *const u8, req_len: usize) -> u64 {
    if req_ptr.is_null() {
        return error_response("run", "linux-x64", "null request pointer", None);
    }
    let req = unsafe { core::slice::from_raw_parts(req_ptr, req_len) };
    handle_request(req, true)
}

/// Resume a suspended `wasm_run_start` session after applying an encoded
/// input/control snapshot, returning a packed response.
///
/// # Safety
/// If `input_ptr` is non-null, it must be valid for reads of `input_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_run_resume(input_ptr: *const u8, input_len: usize) -> u64 {
    fit_expr_depth_to_stack(WASM_STACK_BYTES);
    let input = if input_ptr.is_null() || input_len == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(input_ptr, input_len) }
    };
    let Some(mut active) = ACTIVE_RUN.with(|slot| slot.borrow_mut().take()) else {
        return error_response("run", "linux-x64", "no active suspended run session", None);
    };
    active.session.host_mut().gfx.apply_input(input);
    let ret = if active.session.host().gfx.stop_requested() {
        0
    } else {
        1
    };
    let t0 = now_ms();
    let step = active.session.resume_with(ret);
    let slice_ms = (now_ms() - t0).max(0.0);
    finish_run_step(active, step, slice_ms)
}

/// Drop any active suspended run session.
#[unsafe(no_mangle)]
pub extern "C" fn wasm_run_stop() -> u64 {
    ACTIVE_RUN.with(|slot| *slot.borrow_mut() = None);
    let mut obj = JsonObj::new();
    obj.bool("ok", true);
    obj.str("status", "stopped");
    pack_bytes(obj.finish().into_bytes())
}

/// Start a playground debug session and return a packed `(ptr | (len << 32))` JSON response.
///
/// # Safety
/// If `req_ptr` is non-null, it must be valid for reads of `req_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_debug_start(req_ptr: *const u8, req_len: usize) -> u64 {
    if req_ptr.is_null() {
        return debug::handle_debug_start(&[]);
    }
    let req = unsafe { core::slice::from_raw_parts(req_ptr, req_len) };
    debug::handle_debug_start(req)
}

/// Execute a command against the active playground debug session and return a packed JSON response.
///
/// # Safety
/// If `cmd_ptr` is non-null, it must be valid for reads of `cmd_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_debug_cmd(cmd_ptr: *const u8, cmd_len: usize) -> u64 {
    if cmd_ptr.is_null() {
        return debug::handle_debug_cmd(&[]);
    }
    let cmd = unsafe { core::slice::from_raw_parts(cmd_ptr, cmd_len) };
    debug::handle_debug_cmd(cmd)
}
