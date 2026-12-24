//! `--jit` over object, archive and library inputs: the sources and the
//! inputs link into a temporary shared library of the host, which is loaded
//! in-process and whose `main(argc, argv)` runs.

use std::path::{Path, PathBuf};

use badc::{BinaryFormat, Compiler, NativeObject, emit_native_with_options, parse_native_elf};

use super::args::Cli;
use super::diag::{eprint_diagnostic, eprint_error};
use super::inputs::{Inputs, StdinSource};
use super::options::Mode;

/// The entry of a Mach-O or PE image. Its constructor, of an implementation
/// priority, registers the `.fini_array` with `atexit` before any other
/// constructor runs, so a handler a constructor or `main` installs runs
/// before the destructors, as the C library orders them. dyld runs the
/// `.init_array` when it loads a Mach-O image; the PE loader does not, so
/// the entry runs it when that constructor has not run.
const INIT_ENTRY_SRC: &str = "\
typedef void (*__badc_fn)(void);\n\
extern __badc_fn __init_array_start[];\n\
extern __badc_fn __init_array_end[];\n\
extern __badc_fn __fini_array_start[];\n\
extern __badc_fn __fini_array_end[];\n\
extern int atexit(void (*)(void));\n\
extern int main(int argc, char **argv, char **envp);\n\
static int __badc_init_ran = 0;\n\
static void __badc_run_fini(void) {\n\
    for (__badc_fn *p = __fini_array_end; p > __fini_array_start; ) {\n\
        --p;\n\
        if (*p) (*p)();\n\
    }\n\
}\n\
__attribute__((constructor(100))) static void __badc_register_fini(void) {\n\
    __badc_init_ran = 1;\n\
    atexit(__badc_run_fini);\n\
}\n\
int __badc_jit_entry(int argc, char **argv, char **envp) {\n\
    if (!__badc_init_ran) {\n\
        for (__badc_fn *p = __init_array_start; p < __init_array_end; ++p) {\n\
            if (*p) (*p)();\n\
        }\n\
    }\n\
    return main(argc, argv, envp);\n\
}\n";

/// `program` as a position-independent relocatable object named `name`.
pub(crate) fn emit_object(cli: &Cli, program: &badc::Program, name: &str) -> NativeObject {
    let mut opts = cli
        .codegen
        .relocatable_options(cli.front.optimize, true, &cli.front.diag);
    opts.pic = true;
    opts.pie = false;
    opts.dump_ssa = cli.codegen.dump_ssa;
    if cli.codegen.verify_ssa {
        opts = opts.with_verify_ssa();
    }
    let bytes = emit_native_with_options(program, cli.target, opts).unwrap_or_else(|e| {
        eprint_error("badc: ", &e);
        std::process::exit(1);
    });
    let mut obj = parse_native_elf(&bytes).unwrap_or_else(|e| {
        eprint_diagnostic(format!("badc: error: parse relocatable object: {e}"));
        std::process::exit(1);
    });
    obj.source = name.to_string();
    obj.undefined_notes = program.undefined_notes();
    obj
}

/// Link the sources and link inputs of `inputs`, with `prebuilt` objects
/// ahead of them, into a temporary host shared library and load it, for
/// the initial thread to run its `main` with `argv` and exit with its status.
pub(crate) fn run_jit_linked(
    mut cli: Cli,
    mut inputs: Inputs,
    stdin: &StdinSource,
    mut prebuilt: Vec<NativeObject>,
    default_stem: Option<&str>,
    argv: &[String],
) -> super::Exec {
    let format = cli.target.binary_format();
    // The image stands in for an executable, so it takes an executable's C library.
    inputs.target_libc = super::inputs::executable_c_library(&cli);
    // The loader finds a library by the path it was given; on Windows a
    // DLL loaded first satisfies the image's import of it.
    let mut preload_dlls: Vec<PathBuf> = Vec::new();
    for (lib, raw) in inputs.shared_libs.iter_mut().zip(&inputs.shared_lib_paths) {
        if raw.ends_with(".tbd") {
            continue;
        }
        let abs = std::path::absolute(Path::new(raw)).unwrap_or_else(|_| PathBuf::from(raw));
        if format == BinaryFormat::Pe {
            preload_dlls.push(abs);
        } else {
            lib.soname = abs.to_string_lossy().into_owned();
        }
    }
    let tmp_dir = private_dir().unwrap_or_else(|e| {
        eprint_diagnostic(format!("badc: error: {e}"));
        std::process::exit(1);
    });
    let tmp_path = tmp_dir.join(format!("jit_image.{}", format.shared_lib_ext()));
    cli.mode = Mode::SharedLibrary;
    cli.output_path = Some(tmp_path.clone());
    cli.quiet = true;
    cli.link.export_all = true;
    cli.link.export_data = true;
    if !cli.link.required.iter().any(|s| s == "main") {
        cli.link.required.push(String::from("main"));
    }
    let entry_sym = if format == BinaryFormat::Elf {
        c"main"
    } else {
        let copts = badc::CompileOptions::default().with_no_entry_point(true);
        let entry = Compiler::with_options(INIT_ENTRY_SRC.to_string(), cli.target, copts)
            .compile()
            .unwrap_or_else(|e| {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                eprint_error("", &e);
                std::process::exit(1);
            });
        prebuilt.push(emit_object(&cli, &entry, "<jit-entry>"));
        c"__badc_jit_entry"
    };
    super::native_link::link_image_with_prebuilt(&cli, inputs, stdin, prebuilt, default_stem);
    exec_image(&tmp_dir, &tmp_path, &preload_dlls, entry_sym, argv)
}

/// `--jit` of the C sources with object or archive inputs: all of them
/// link, the first source is `argv[0]` and the inputs after the last link
/// input are the rest of `argv`.
pub(crate) fn run_sources_linked(mut cli: Cli, inputs: Inputs, stdin: &StdinSource) -> super::Exec {
    let mut argv: Vec<String> = inputs.sources.first().cloned().into_iter().collect();
    argv.extend(cli.positional.iter().skip(inputs.prog_args_start).cloned());
    let defines = &mut cli.front.defines;
    defines.insert(0, (String::from("__BADC_JIT__"), String::from("1")));
    run_jit_linked(cli, inputs, stdin, Vec::new(), None, &argv)
}

/// A new directory only this process may write, for the image.
fn private_dir() -> Result<PathBuf, std::io::Error> {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for _ in 0..64 {
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = base.join(format!("badc_jit_{pid}_{nanos:x}_{seq}"));
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
                }
                return Ok(dir);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not allocate temporary JIT directory",
    ))
}

/// The initial thread's run of the loaded `main` at `sym`.
#[cfg(any(unix, windows))]
fn run_main(sym: *mut std::ffi::c_void, argv: &[String]) -> super::Exec {
    let (sym, argv) = (sym as usize, argv.to_vec());
    Box::new(move || std::process::exit(invoke_main(sym as *mut std::ffi::c_void, &argv)))
}

#[cfg(any(unix, windows))]
fn invoke_main(sym: *mut std::ffi::c_void, argv: &[String]) -> i32 {
    use std::ffi::{c_char, c_int, c_void};
    use std::io::Write;

    let mut bufs: Vec<Vec<u8>> = argv
        .iter()
        .map(|arg| {
            let mut b: Vec<u8> = arg.bytes().filter(|&c| c != 0).collect();
            b.push(0);
            b
        })
        .collect();
    let mut ptrs: Vec<*mut c_char> = bufs
        .iter_mut()
        .map(|b| b.as_mut_ptr() as *mut c_char)
        .collect();
    ptrs.push(std::ptr::null_mut());
    type MainFn = extern "C" fn(c_int, *mut *mut c_char, *const *const c_char) -> c_int;
    let main_fn: MainFn = unsafe { core::mem::transmute::<*mut c_void, MainFn>(sym) };
    let rc = main_fn(
        bufs.len() as c_int,
        ptrs.as_mut_ptr(),
        badc::host_environment(),
    );
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    rc
}

#[cfg(unix)]
fn exec_image(
    tmp_dir: &Path,
    path: &Path,
    _preload_dlls: &[PathBuf],
    entry_sym: &std::ffi::CStr,
    argv: &[String],
) -> super::Exec {
    use std::ffi::{CStr, CString, c_char, c_int, c_void};

    const RTLD_NOW: c_int = 2;
    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlerror() -> *const c_char;
    }
    let Ok(c_path) = CString::new(path.to_string_lossy().as_bytes()) else {
        let _ = std::fs::remove_dir_all(tmp_dir);
        eprint_diagnostic("badc: error: temporary JIT library path contains NUL byte");
        std::process::exit(1);
    };
    let handle = unsafe { dlopen(c_path.as_ptr(), RTLD_NOW) };
    // The mapping outlives the file, so nothing is left behind on exit.
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(tmp_dir);
    if handle.is_null() {
        let err = unsafe { dlerror() };
        let detail = if err.is_null() {
            String::from("dlopen failed")
        } else {
            unsafe { CStr::from_ptr(err) }
                .to_string_lossy()
                .into_owned()
        };
        eprint_diagnostic(format!("badc: error: JIT load failed: {detail}"));
        std::process::exit(1);
    }
    let sym = unsafe { dlsym(handle, entry_sym.as_ptr()) };
    if sym.is_null() {
        eprint_diagnostic("badc: error: no main() entry point defined across inputs");
        std::process::exit(1);
    }
    // The image stays mapped through exit, for `atexit` handlers and
    // `.fini_array` entries.
    run_main(sym, argv)
}

#[cfg(windows)]
fn exec_image(
    tmp_dir: &Path,
    path: &Path,
    preload_dlls: &[PathBuf],
    entry_sym: &std::ffi::CStr,
    argv: &[String],
) -> super::Exec {
    use std::ffi::{c_char, c_void};
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    let wide = |p: &Path| -> Vec<u16> {
        p.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    for dll in preload_dlls {
        let _ = unsafe { LoadLibraryW(wide(dll).as_ptr()) };
    }
    let handle = unsafe { LoadLibraryW(wide(path).as_ptr()) };
    if handle.is_null() {
        let err = std::io::Error::last_os_error();
        let _ = std::fs::remove_dir_all(tmp_dir);
        eprint_diagnostic(format!("badc: error: JIT load failed: {err}"));
        std::process::exit(1);
    }
    let sym = unsafe { GetProcAddress(handle, entry_sym.as_ptr()) };
    if sym.is_null() {
        eprint_diagnostic("badc: error: no main() entry point defined across inputs");
        std::process::exit(1);
    }
    run_main(sym, argv)
}

#[cfg(not(any(unix, windows)))]
fn exec_image(
    tmp_dir: &Path,
    _path: &Path,
    _preload_dlls: &[PathBuf],
    _entry_sym: &std::ffi::CStr,
    _argv: &[String],
) -> super::Exec {
    let _ = std::fs::remove_dir_all(tmp_dir);
    eprint_diagnostic(
        "badc: error: --jit with object or archive inputs is unsupported on this host",
    );
    std::process::exit(1);
}
