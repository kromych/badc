mod flags;
mod json;
mod link;

use std::alloc::{Layout, alloc, dealloc};
use std::collections::{BTreeMap, BTreeSet};

use badc::diag::{Diagnostic, Level, Selector, Severity};
use badc::{
    BinaryFormat, Compiler, ExecForm, Host, OutputKind, Overwrite, Program, Target, Vm,
    emit_native_reporting, fit_expr_depth_to_stack,
};

use flags::{BinaryKind, RequestMode, parse_cli_flags};
use json::{JsonObj, push_json_str};
use link::{ProjectFile, UnitKind, build_multi_unit, compile_unit};

/// Hard source-size cap (total across all files in a project) enforced on UI and WASM.
const MAX_SOURCE_BYTES: usize = 32 * 1024;
/// The module's memory is the tab's: a program's static storage, a line's
/// macro expansion and the interpreter's memory are bounded, so a program
/// past them is refused, or its allocation fails, rather than exhausting it.
const STATIC_STORAGE_LIMIT: usize = 64 << 20;
const MACRO_EXPANSION_LIMIT: usize = 1 << 20;
const VM_MEMORY_LIMIT: u64 = 512 << 20;
/// Maximum number of files in a single playground project.
const MAX_PROJECT_FILES: usize = 32;
/// Maximum captured stdout/stderr bytes per run so runaway prints cannot OOM the tab.
const MAX_OUTPUT_BYTES: usize = 256 * 1024;
/// Maximum simultaneously open in-memory `tmpfile()` descriptors per run.
const MAX_TMPFILES: usize = 64;
/// Maximum total bytes stored across all open in-memory `tmpfile()` buffers per run.
const MAX_TMPFILE_BYTES: usize = 16 * 1024 * 1024;
/// Maximum environment variables stored by `setenv()` per run.
const MAX_ENV_VARS: usize = 256;
/// Linear WASM stack size configured in `.cargo/config.toml`.
const WASM_STACK_BYTES: usize = 8 * 1024 * 1024;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn host_now_ms() -> f64;
    fn host_epoch_secs() -> i64;
    fn host_write(fd: i32, ptr: *const u8, len: usize);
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

fn now_ms() -> f64 {
    unsafe { host_now_ms() }
}

fn epoch_secs() -> i64 {
    unsafe { host_epoch_secs() }
}

struct MemFile {
    data: Vec<u8>,
    pos: usize,
}

struct BrowserHost {
    stdout_len: usize,
    stderr_len: usize,
    stdout_truncated: bool,
    stderr_truncated: bool,
    start_ms: f64,
    env: BTreeMap<String, String>,
    files: BTreeMap<i64, MemFile>,
    next_fd: i64,
}

impl BrowserHost {
    fn new() -> Self {
        Self {
            stdout_len: 0,
            stderr_len: 0,
            stdout_truncated: false,
            stderr_truncated: false,
            start_ms: now_ms(),
            env: BTreeMap::new(),
            files: BTreeMap::new(),
            next_fd: 3,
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
                let Some(file) = self.files.get_mut(&fd) else {
                    return -1;
                };
                let Some(end) = file.pos.checked_add(buf.len()) else {
                    return -1;
                };
                let next_len = file.data.len().max(end);
                if other_bytes.saturating_add(next_len) > MAX_TMPFILE_BYTES {
                    return -1;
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
}

fn render_diagnostics_json(diags: &[Diagnostic]) -> String {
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
            }
            None => {
                obj.str("file", "");
                obj.opt_i64("line", None);
            }
        }
        out.push_str(&obj.finish());
    }
    out.push(']');
    out
}

fn render_error_diag_json(message: &str) -> String {
    let mut obj = JsonObj::new();
    obj.str("severity", "error");
    obj.str("code", "");
    obj.str("name", "");
    obj.str("text", message);
    obj.str("rendered", message);
    obj.str("file", "");
    obj.opt_i64("line", None);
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
            BinaryFormat::Elf | BinaryFormat::MachO => format!("playground-{id}"),
        },
    }
}

fn binary_format_label(target: Target, kind: BinaryKind, no_pie: bool) -> String {
    let arch = if target.is_x86_64() {
        "x86_64"
    } else {
        "aarch64"
    };
    match kind {
        BinaryKind::Obj => format!("ELF64 relocatable (.o) {arch}"),
        BinaryKind::Shared => match target.binary_format() {
            BinaryFormat::Elf => format!("ELF64 shared library (.so, {arch})"),
            BinaryFormat::MachO => {
                format!("Mach-O dynamic library (.dylib, {arch}, ad-hoc signed)")
            }
            BinaryFormat::Pe => format!("PE32+ DLL (.dll, {arch})"),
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
        },
    }
}

/// Extract `<arg>` from `#pragma <name>(<arg>)` if present in `source`.
fn extract_source_pragma_arg<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    for line in source.lines() {
        let trimmed = line.trim_start();
        let Some(after_hash) = trimmed.strip_prefix('#') else {
            continue;
        };
        let after_hash = after_hash.trim_start();
        let Some(after_pragma) = after_hash.strip_prefix("pragma") else {
            continue;
        };
        if !after_pragma.starts_with(char::is_whitespace) {
            continue;
        }
        let rest = after_pragma.trim_start();
        let Some(after_name) = rest.strip_prefix(name) else {
            continue;
        };
        let after_name = after_name.trim_start();
        if let Some(inner) = after_name.strip_prefix('(')
            && let Some(end) = inner.find(')')
        {
            return Some(inner[..end].trim());
        }
    }
    None
}

fn source_has_pragma(source: &str, name: &str) -> bool {
    extract_source_pragma_arg(source, name).is_some()
}

/// True if `ident` appears as a whole identifier token outside comments and string/char literals.
fn source_defines_ident(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let needle = ident.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'/' {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                continue;
            }
        }
        if b == b'"' || b == b'\'' {
            let quote = b;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if &bytes[start..i] == needle {
                return true;
            }
            continue;
        }
        i += 1;
    }
    false
}

fn prepare_build_source(
    source: &str,
    filename: &str,
    target: Target,
    kind: BinaryKind,
    entry_symbol: Option<&str>,
) -> String {
    let mut preamble = String::new();
    let mut postamble = String::new();

    // 1. PE subsystem pragma (only if the user source did not set one).
    if target.is_windows()
        && let Some(sub) = kind.pe_subsystem_pragma()
        && !source_has_pragma(source, "subsystem")
    {
        preamble.push_str(&format!("#pragma subsystem({sub})\n"));
    }

    // 2. Entrypoint pragma (for executable / driver / UEFI / freestanding images).
    let src_entry = extract_source_pragma_arg(source, "entrypoint");
    let has_entry_kind = !matches!(
        kind,
        BinaryKind::Obj | BinaryKind::Shared | BinaryKind::MacosBundle
    );
    if has_entry_kind && src_entry.is_none() {
        if let Some(sym) = entry_symbol {
            preamble.push_str(&format!("#pragma entrypoint({sym})\n"));
        } else {
            let auto_entry = match kind {
                BinaryKind::WinDriver => {
                    if source_defines_ident(source, "DriverEntry")
                        || !source_defines_ident(source, "main")
                    {
                        Some("DriverEntry")
                    } else {
                        None
                    }
                }
                BinaryKind::WinNative => {
                    if source_defines_ident(source, "NtProcessStartup")
                        || !source_defines_ident(source, "main")
                    {
                        Some("NtProcessStartup")
                    } else {
                        None
                    }
                }
                BinaryKind::EfiApp
                | BinaryKind::EfiBoot
                | BinaryKind::EfiRuntime
                | BinaryKind::EfiRom => {
                    if source_defines_ident(source, "efi_main") {
                        Some("efi_main")
                    } else if source_defines_ident(source, "EfiMain") {
                        Some("EfiMain")
                    } else if !source_defines_ident(source, "main") {
                        Some("efi_main")
                    } else {
                        None
                    }
                }
                BinaryKind::Freestanding => {
                    if source_defines_ident(source, "_start")
                        || !source_defines_ident(source, "main")
                    {
                        Some("_start")
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(sym) = auto_entry {
                preamble.push_str(&format!("#pragma entrypoint({sym})\n"));
            }
        }
    }

    // 3. Standalone Windows hosted CRT bindings (console exe, GUI exe, DLL).
    //    Never inject msvcrt.dll into drivers (ntoskrnl.exe), NT native (ntdll.dll),
    //    UEFI images (no DLLs), or relocatable objects.
    if target.is_windows()
        && matches!(
            kind,
            BinaryKind::Exe | BinaryKind::WinGui | BinaryKind::Shared
        )
    {
        preamble.push_str(
            "#pragma dylib(__badc_pg_msvcrt, \"msvcrt.dll\")\n\
             #pragma binding(__badc_pg_msvcrt::printf, \"printf\")\n\
             #pragma binding(__badc_pg_msvcrt::fprintf, \"fprintf\")\n\
             #pragma binding(__badc_pg_msvcrt::sprintf, \"sprintf\")\n\
             #pragma binding(__badc_pg_msvcrt::snprintf, \"_snprintf\")\n\
             #pragma binding(__badc_pg_msvcrt::vprintf, \"vprintf\")\n\
             #pragma binding(__badc_pg_msvcrt::vfprintf, \"vfprintf\")\n\
             #pragma binding(__badc_pg_msvcrt::vsprintf, \"vsprintf\")\n\
             #pragma binding(__badc_pg_msvcrt::vsnprintf, \"_vsnprintf\")\n\
             #pragma binding(__badc_pg_msvcrt::scanf, \"scanf\")\n\
             #pragma binding(__badc_pg_msvcrt::sscanf, \"sscanf\")\n\
             #pragma binding(__badc_pg_msvcrt::fscanf, \"fscanf\")\n",
        );

        // Minimal `__c5_entry` adapter for Console & Windows GUI executables
        // (DLLs use pe.rs's built-in DllMain stub or user DllMain).
        if matches!(kind, BinaryKind::Exe | BinaryKind::WinGui)
            && !source_defines_ident(source, "__c5_entry")
        {
            let win_entry = src_entry.or(entry_symbol).unwrap_or_else(|| {
                if source_defines_ident(source, "main") {
                    "main"
                } else if source_defines_ident(source, "wmain") {
                    "wmain"
                } else if source_defines_ident(source, "WinMain") {
                    "WinMain"
                } else if source_defines_ident(source, "wWinMain") {
                    "wWinMain"
                } else {
                    "main"
                }
            });

            preamble.push_str(
                "#pragma binding(__badc_pg_msvcrt::__badc_pg_exit, \"exit\")\n\
                 extern void __badc_pg_exit(int);\n",
            );

            match win_entry {
                "WinMain" => {
                    preamble.push_str(
                        "#pragma dylib(__badc_pg_kernel32, \"kernel32.dll\")\n\
                         #pragma binding(__badc_pg_kernel32::__badc_pg_gmh, \"GetModuleHandleA\")\n\
                         #pragma binding(__badc_pg_kernel32::__badc_pg_gcla, \"GetCommandLineA\")\n\
                         extern void *__badc_pg_gmh(void *);\n\
                         extern char *__badc_pg_gcla(void);\n",
                    );
                    postamble.push_str(
                        "\nvoid __c5_entry(void *__sp, long __off) {\n\
                             (void)__sp; (void)__off;\n\
                             int (*__fn)(void *, void *, char *, int) = (int (*)(void *, void *, char *, int))WinMain;\n\
                             __badc_pg_exit(__fn(__badc_pg_gmh(0), 0, __badc_pg_gcla(), 1));\n\
                         }\n",
                    );
                }
                "wWinMain" => {
                    preamble.push_str(
                        "#pragma dylib(__badc_pg_kernel32, \"kernel32.dll\")\n\
                         #pragma binding(__badc_pg_kernel32::__badc_pg_gmh, \"GetModuleHandleA\")\n\
                         #pragma binding(__badc_pg_kernel32::__badc_pg_gclw, \"GetCommandLineW\")\n\
                         extern void *__badc_pg_gmh(void *);\n\
                         extern unsigned short *__badc_pg_gclw(void);\n",
                    );
                    postamble.push_str(
                        "\nvoid __c5_entry(void *__sp, long __off) {\n\
                             (void)__sp; (void)__off;\n\
                             int (*__fn)(void *, void *, unsigned short *, int) = (int (*)(void *, void *, unsigned short *, int))wWinMain;\n\
                             __badc_pg_exit(__fn(__badc_pg_gmh(0), 0, __badc_pg_gclw(), 1));\n\
                         }\n",
                    );
                }
                "wmain" => {
                    preamble.push_str(
                        "#pragma binding(__badc_pg_msvcrt::__badc_pg_wgetmainargs, \"__wgetmainargs\")\n\
                         extern int __badc_pg_wgetmainargs(int *, unsigned short ***, unsigned short ***, int, void *);\n",
                    );
                    postamble.push_str(
                        "\nvoid __c5_entry(void *__sp, long __off) {\n\
                             (void)__sp; (void)__off;\n\
                             int __argc = 0; unsigned short **__argv = 0; unsigned short **__envp = 0; int __si = 0;\n\
                             __badc_pg_wgetmainargs(&__argc, &__argv, &__envp, 0, &__si);\n\
                             int (*__fn)(int, unsigned short **) = (int (*)(int, unsigned short **))wmain;\n\
                             __badc_pg_exit(__fn(__argc, __argv));\n\
                         }\n",
                    );
                }
                entry => {
                    preamble.push_str(
                        "#pragma binding(__badc_pg_msvcrt::__badc_pg_getmainargs, \"__getmainargs\")\n\
                         extern int __badc_pg_getmainargs(int *, char ***, char ***, int, void *);\n",
                    );
                    postamble.push_str(&format!(
                        "\nvoid __c5_entry(void *__sp, long __off) {{\n\
                             (void)__sp; (void)__off;\n\
                             int __argc = 0; char **__argv = 0; char **__envp = 0; int __si = 0;\n\
                             __badc_pg_getmainargs(&__argc, &__argv, &__envp, 0, &__si);\n\
                             int (*__fn)(int, char **) = (int (*)(int, char **)){entry};\n\
                             __badc_pg_exit(__fn(__argc, __argv));\n\
                         }}\n"
                    ));
                }
            }
        }
    }

    if preamble.is_empty() && postamble.is_empty() {
        return source.to_string();
    }

    let mut out = String::with_capacity(preamble.len() + source.len() + postamble.len() + 32);
    if !preamble.is_empty() {
        out.push_str(&preamble);
        out.push_str("#line 1 ");
        push_json_str(&mut out, filename);
        out.push('\n');
    }
    out.push_str(source);
    out.push_str(&postamble);
    out
}

fn pack_response(meta_json: &str, binary: &[u8]) -> u64 {
    let meta = meta_json.as_bytes();
    let total = 4 + meta.len() + 4 + binary.len();
    let mut buf = Vec::with_capacity(total);
    buf.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    buf.extend_from_slice(meta);
    buf.extend_from_slice(&(binary.len() as u32).to_le_bytes());
    buf.extend_from_slice(binary);
    let boxed = buf.into_boxed_slice();
    let len = boxed.len();
    let ptr = Box::into_raw(boxed) as *mut u8 as usize;
    (ptr as u64) | ((len as u64) << 32)
}

fn read_lp_str<'a>(input: &'a [u8], pos: &mut usize) -> Option<&'a str> {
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

fn read_u32_le(input: &[u8], pos: &mut usize) -> Option<u32> {
    let end = pos.checked_add(4)?;
    if end > input.len() {
        return None;
    }
    let v = u32::from_le_bytes(input[*pos..end].try_into().ok()?);
    *pos = end;
    Some(v)
}

fn sanitize_project_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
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
                if !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
                {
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
    if name.ends_with(".S") || name.ends_with(".sx") {
        return UnitKind::AsmWithCpp;
    }
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
    if matches!(ext, "mod" | "m2" | "mi" | "def") {
        UnitKind::Modula2
    } else if ext == "ha" {
        UnitKind::Hare
    } else if matches!(ext, "c3" | "c3i") {
        UnitKind::C3
    } else if lower.ends_with(".c") {
        UnitKind::C
    } else if lower.ends_with(".s") || lower.ends_with(".asm") {
        UnitKind::Asm
    } else {
        UnitKind::HeaderOrData
    }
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
        pack_response(&obj.finish(), binary)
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

fn handle_request(req: &[u8]) -> u64 {
    fit_expr_depth_to_stack(WASM_STACK_BYTES);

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
    let default_target = Target::parse(Some(target_s)).unwrap_or(Target::LinuxX64);
    let req_binary_kind = BinaryKind::parse(binary_kind_s);

    // Optional multi-file section appended after `binary_kind`:
    //   active_file: lp_str, file_count: u32, then file_count * (name: lp_str, content: lp_str)
    let mut active_file_raw: Option<&str> = None;
    let mut raw_files: Vec<(String, String)> = Vec::new();
    if pos < req.len() {
        active_file_raw = read_lp_str(req, &mut pos);
        let Some(file_count) = read_u32_le(req, &mut pos) else {
            return error_response(
                req_mode.as_str(),
                default_target.id_str(),
                "malformed multi-file playground request",
                None,
            );
        };
        if file_count as usize > MAX_PROJECT_FILES {
            return error_response(
                req_mode.as_str(),
                default_target.id_str(),
                &format!("project exceeds maximum of {MAX_PROJECT_FILES} files"),
                None,
            );
        }
        for _ in 0..file_count {
            let (Some(name), Some(content)) =
                (read_lp_str(req, &mut pos), read_lp_str(req, &mut pos))
            else {
                return error_response(
                    req_mode.as_str(),
                    default_target.id_str(),
                    "truncated multi-file payload",
                    None,
                );
            };
            raw_files.push((name.to_string(), content.to_string()));
        }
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

    let mode = match req_mode {
        RequestMode::Build => RequestMode::Build,
        _ => parsed.mode_override.unwrap_or(req_mode),
    };
    let target = parsed.target;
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

    let mut project_files: Vec<ProjectFile> = Vec::new();
    let mut virtual_files: BTreeMap<String, String> = BTreeMap::new();
    let mut seen_names: BTreeSet<String> = BTreeSet::new();
    let mut total_bytes: usize = 0;

    if raw_files.is_empty() {
        total_bytes = source.len();
        let default_name = if copts.asm_source {
            "playground.s"
        } else {
            "playground.c"
        };
        let kind = classify_file(default_name, single_asm_override);
        virtual_files.insert(default_name.to_string(), source.to_string());
        project_files.push(ProjectFile {
            name: default_name.to_string(),
            content: source.to_string(),
            kind,
            group: Vec::new(),
            frontend: Default::default(),
        });
    } else {
        for (raw_name, content) in raw_files {
            let clean_name = match sanitize_project_path(&raw_name) {
                Ok(n) => n,
                Err(msg) => return error_response(mode.as_str(), target.id_str(), &msg, None),
            };
            if !seen_names.insert(clean_name.clone()) {
                return error_response(
                    mode.as_str(),
                    target.id_str(),
                    &format!("duplicate project filename `{clean_name}`"),
                    None,
                );
            }
            total_bytes = total_bytes.saturating_add(content.len());
            let kind = classify_file(&clean_name, single_asm_override);
            virtual_files.insert(clean_name.clone(), content.clone());
            project_files.push(ProjectFile {
                name: clean_name,
                content,
                kind,
                group: Vec::new(),
                frontend: Default::default(),
            });
        }
    }

    if total_bytes > MAX_SOURCE_BYTES {
        return error_response(
            mode.as_str(),
            target.id_str(),
            &format!(
                "source exceeds the {MAX_SOURCE_BYTES}-byte (32 KiB) playground limit ({total_bytes} bytes)"
            ),
            None,
        );
    }

    let files = virtual_files
        .into_iter()
        .map(|(name, text)| (name, text.into_bytes()));
    copts = copts.with_files(files.collect());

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
        if target_file.kind.is_frontend() {
            let msg = format!(
                "badc: error: `-E` preprocesses C and assembly; `{}` is a {} source",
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

    // Each frontend language's files compile together, as one unit.
    let frontend_units = link::frontend_units(&project_files, parsed.frontend);
    let units: Vec<&ProjectFile> = project_files
        .iter()
        .filter(|f| !matches!(f.kind, UnitKind::HeaderOrData) && !f.kind.is_frontend())
        .chain(&frontend_units)
        .collect();

    if units.is_empty() {
        return error_response(
            mode.as_str(),
            target.id_str(),
            "badc: error: no compilable source files (.c, .s, .S, .mod, .ha, .c3) in project",
            None,
        );
    }

    let has_asm_unit = units
        .iter()
        .any(|u| matches!(u.kind, UnitKind::Asm | UnitKind::AsmWithCpp));
    if mode == RequestMode::Run && has_asm_unit {
        return error_response(
            "run",
            target.id_str(),
            "badc: error: assembly source (.s/.S) cannot run in the C SSA interpreter; switch Output to Download Binary to assemble and link a native binary",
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
            let mut run_copts = copts.with_no_entry_point(true);
            let mut defines = vec![("__BADC_INTERP__".to_string(), "1".to_string())];
            defines.extend(run_copts.defines.iter().cloned());
            run_copts = run_copts.with_defines(defines);

            let mut programs: Vec<Program> = Vec::with_capacity(units.len());
            let mut all_diags: Vec<Diagnostic> = Vec::new();
            let mut entry_idx: Option<usize> = None;

            for unit in &units {
                match compile_unit(unit, target, &run_copts) {
                    Ok(p) => {
                        all_diags.extend(p.warnings.iter().cloned());
                        if p.entry_name.is_some() {
                            if entry_idx.is_some() {
                                return error_response(
                                    "run",
                                    target.id_str(),
                                    "badc: error: multiple source files define an entry function (`main`)",
                                    Some(&all_diags),
                                );
                            }
                            entry_idx = Some(programs.len());
                        }
                        programs.push(p);
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        all_diags.extend(e.diagnostics().iter().cloned());
                        return error_response("run", target.id_str(), &msg, Some(&all_diags));
                    }
                }
            }
            if all_diags.iter().any(|d| d.level == Level::Error) {
                return error_response(
                    "run",
                    target.id_str(),
                    "badc: error: warnings treated as errors",
                    Some(&all_diags),
                );
            }
            let Some(main_pos) = entry_idx else {
                return error_response(
                    "run",
                    target.id_str(),
                    "badc: error: main() not defined in any project source file",
                    Some(&all_diags),
                );
            };
            if main_pos != 0 {
                programs.swap(0, main_pos);
            }

            let compile_ms = (now_ms() - t_compile_start).max(0.0);
            let mut argv = vec!["playground".to_string()];
            argv.extend(parsed.prog_args);
            let host = BrowserHost::new();
            let primary = programs.remove(0);
            let sources = badc::OnDemandSources::new(target, run_copts).with_programs(programs);
            let mut vm = Vm::with_sources(primary, host, &sources)
                .with_args(argv)
                .with_memory_limit(VM_MEMORY_LIMIT);
            if parsed.track_pointers {
                vm = vm.with_pointer_tracking();
            }
            if parsed.trace {
                vm = vm.with_trace();
            }
            let t_run_start = now_ms();
            let run_res = vm.run();
            let run_ms = (now_ms() - t_run_start).max(0.0);

            let mut res = ResponseMeta::ok("run", target.id_str());
            res.compile_ms = compile_ms;
            res.run_ms = run_ms;
            res.binary_kind = binary_kind.as_str();
            res.linked_units_json = linked_units_json;
            res.diagnostics_json = render_diagnostics_json(&all_diags);
            match run_res {
                Ok(code) => {
                    res.exit_code = Some(code);
                    res.finish(&[])
                }
                Err(e) => {
                    let msg = e.to_string();
                    res.ok = false;
                    res.error = &msg;
                    res.finish(&[])
                }
            }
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
                let program = match compile_unit(unit, target, &unit_copts) {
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

        RequestMode::Build => {
            let name = binary_filename(target, binary_kind);
            let shared_name = binary_kind.is_shared().then_some(name.as_str());
            let fmt = binary_format_label(target, binary_kind, parsed.no_pie);

            // Fast single-TU path preserves exact single-file behavior (plus virtual headers).
            // A frontend's program links with the startup runtime and the
            // target's C library, as a project of several units does.
            if units.len() == 1 && !units[0].kind.is_frontend() {
                let unit = units[0];
                let is_asm = matches!(unit.kind, UnitKind::Asm | UnitKind::AsmWithCpp);
                let needs_entry = !is_asm
                    && !matches!(
                        binary_kind,
                        BinaryKind::Obj | BinaryKind::Shared | BinaryKind::MacosBundle
                    );
                let mut single_copts = copts.with_source_label(unit.name.clone());
                if !needs_entry {
                    single_copts = single_copts.with_no_entry_point(true);
                }
                if binary_kind.is_shared() || parsed.export_all {
                    single_copts = single_copts.with_export_all_functions(true);
                }

                let program = if is_asm {
                    match compile_unit(unit, target, &single_copts) {
                        Ok(p) => p,
                        Err(e) => {
                            let msg = e.to_string();
                            return error_response(
                                "build",
                                target.id_str(),
                                &msg,
                                Some(e.diagnostics()),
                            );
                        }
                    }
                } else {
                    let compile_source = prepare_build_source(
                        &unit.content,
                        &unit.name,
                        target,
                        binary_kind,
                        parsed.entry_symbol.as_deref(),
                    );
                    match Compiler::with_options(compile_source, target, single_copts).compile() {
                        Ok(p) => p,
                        Err(e) => {
                            let msg = e.to_string();
                            return error_response(
                                "build",
                                target.id_str(),
                                &msg,
                                Some(e.diagnostics()),
                            );
                        }
                    }
                };

                let mut all_diags = program.warnings.clone();
                if all_diags.iter().any(|d| d.level == Level::Error) {
                    return error_response(
                        "build",
                        target.id_str(),
                        "badc: error: warnings treated as errors",
                        Some(&all_diags),
                    );
                }

                nopts.output_kind = match binary_kind {
                    BinaryKind::Obj => OutputKind::Relocatable,
                    BinaryKind::Shared | BinaryKind::MacosBundle => OutputKind::SharedLibrary,
                    _ => OutputKind::Executable,
                };
                if binary_kind == BinaryKind::Freestanding {
                    nopts.exec_form = ExecForm::Freestanding;
                    nopts.pic_link = false;
                } else if parsed.no_pie {
                    nopts.exec_form = ExecForm::Placed;
                }
                if binary_kind == BinaryKind::MacosBundle {
                    nopts.mach_o.bundle = true;
                }
                nopts.listing = false;
                if parsed.dump_ssa {
                    nopts = nopts.with_dump_ssa();
                }

                match emit_native_reporting(program, target, nopts, shared_name) {
                    Ok(emitted) => {
                        let compile_ms = (now_ms() - t_compile_start).max(0.0);
                        all_diags.extend(emitted.diagnostics);
                        if all_diags.iter().any(|d| d.level == Level::Error) {
                            return error_response(
                                "build",
                                target.id_str(),
                                "badc: error: warnings treated as errors",
                                Some(&all_diags),
                            );
                        }
                        let mut res = ResponseMeta::ok("build", target.id_str());
                        res.ssa = &emitted.ssa_dump;
                        res.compile_ms = compile_ms;
                        res.binary_name = &name;
                        res.binary_format = &fmt;
                        res.binary_kind = binary_kind.as_str();
                        res.binary_size = emitted.image.len();
                        res.linked_units_json = linked_units_json;
                        res.diagnostics_json = render_diagnostics_json(&all_diags);
                        res.finish(&emitted.image)
                    }
                    Err(e) => {
                        let msg = e.to_string();
                        all_diags.extend(e.diagnostics().iter().cloned());
                        error_response("build", target.id_str(), &msg, Some(&all_diags))
                    }
                }
            } else {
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

#[unsafe(no_mangle)]
pub extern "C" fn wasm_version() -> u64 {
    let mut s = String::new();
    push_json_str(&mut s, badc::VERSION_LINE);
    let boxed = s.into_bytes().into_boxed_slice();
    let len = boxed.len();
    let ptr = Box::into_raw(boxed) as *mut u8 as usize;
    (ptr as u64) | ((len as u64) << 32)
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
    handle_request(req)
}
