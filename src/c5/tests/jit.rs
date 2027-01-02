//! End-to-end JIT tests. The lowering and relocation paths are the
//! same as the AOT ELF backend (see [`super::native_elf`] /
//! [`super::native_elf_x64`]); the only thing that's different is
//! how the produced code is loaded -- mmap + mprotect + a transmuted
//! function pointer, instead of an ELF on disk + exec.
//!
//! Gated to the OS / arch combinations where `jit_run` is
//! implemented: Linux (aarch64 + x86_64), macOS arm64 and Windows
//! (x86_64 + arm64). The `host_target()` helper inside `jit.rs` picks
//! the right backend at runtime, so the test body is platform-agnostic;
//! the parity tests take the host's fixture table ([`PARITY`]).
//!
//! Output from the JIT'd program (printf, etc.) goes to the test
//! process's stdout. Tests assert only on the exit code, so the
//! interleaving with `cargo test`'s output is cosmetic.

#![cfg(any(
    all(
        target_os = "linux",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ),
    all(target_os = "macos", target_arch = "aarch64"),
    all(
        target_os = "windows",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ),
))]

#[cfg(all(feature = "headers", feature = "inline-asm"))]
use super::fixture_tables::BADC_FIXTURES;

use crate::{Compiler, NativeOptions, jit_run, jit_run_with_options};

/// The fixtures with their exit codes the host runs, less [`HOST_GAPS`].
const PARITY: &[(&str, i32)] = super::fixture_tables::JIT_FIXTURES;

/// The fixtures the host's runner runs and its JIT does not, with the
/// reason: what holds on every host is the manifest's `.skip(JIT, why)`.
#[cfg(windows)]
const HOST_GAPS: &[(&str, &str)] = &[
    ("winmain_command_line.c", WINMAIN),
    ("wwinmain_command_line.c", WINMAIN),
    ("constructor_table_entry_names_its_slot.c", TLS_CALLBACKS),
    ("tls_callbacks_run.c", TLS_CALLBACKS),
    ("scanf_reads_the_standard_input.c", STDIN),
    ("inline_asm_section_symbol_minus_label.c", ASM_DATA),
    ("seh_except_constant_filter.c", SEH),
    ("seh_except_filter.c", SEH),
    ("seh_finally.c", SEH),
    ("seh_nested_funclets.c", SEH),
    ("seh_in_named_code_section.c", SEH),
    ("unwind_from_epilogue.c", UNWIND),
    ("unwind_from_a_fault_in_each_frame_shape.c", UNWIND),
    ("unwind_restores_callee_saved.c", UNWIND),
    ("windows_unwind_api_walks_to_the_caller.c", UNWIND),
    ("inline_asm_section_label.c", ASM_SECTION),
    ("pthread_lifecycle.c", THREADS),
    ("seh_context_record.c", PROCESS_WIDE),
];
#[cfg(windows)]
const WINMAIN: &str = "the run calls its entry as `main(argc, argv)`";
#[cfg(windows)]
const TLS_CALLBACKS: &str = "the loader calls TLS callbacks, and only those of an image";
#[cfg(windows)]
const ASM_DATA: &str = "the JIT does not resolve an asm section's relocation against data";
#[cfg(windows)]
const STDIN: &str =
    "it reads the standard input, which a program the JIT runs shares with the test process";
#[cfg(windows)]
const SEH: &str = "structured exception handling is not implemented under the JIT";
#[cfg(windows)]
const UNWIND: &str = "the JIT registers no function table for its code (RtlAddFunctionTable)";
#[cfg(windows)]
const ASM_SECTION: &str = "an asm section's data reference needs a load-time relocation";
#[cfg(windows)]
const PROCESS_WIDE: &str = "a vectored handler is the process's, so it sees the exceptions \
    of the programs that run beside it";
#[cfg(windows)]
const THREADS: &str = "an in-process run calls main on a thread whose exit runs the \
    destructors main's keys leave set";
/// `badc --jit` runs these as the process's own (`cli_fixture_smoke`).
#[cfg(not(windows))]
const MAIN_THREAD: &str =
    "an in-process run calls main on a thread of its own in a process with others";
#[cfg(target_os = "macos")]
const HOST_GAPS: &[(&str, &str)] = &[("pthread_lifecycle.c", MAIN_THREAD)];
#[cfg(target_os = "linux")]
const HOST_GAPS: &[(&str, &str)] = &[
    ("pthread_rwlock_spin_barrier_and_attributes.c", MAIN_THREAD),
    ("vfork_shared_stack_slot_reuse.c", MAIN_THREAD),
];

/// The rows the JIT runs on this host: [`PARITY`] less [`HOST_GAPS`] and
/// the rows this build's JIT cannot join to their library.
pub(super) fn parity() -> Vec<(&'static str, i32)> {
    (PARITY.iter())
        .filter(|(name, _)| !HOST_GAPS.iter().any(|(gap, _)| gap == name))
        .filter(|(name, _)| runs_without_linker(name))
        .copied()
        .collect()
}

/// The fixtures calling a name that only the embedded C library defines on
/// the host. The JIT joins that library through the linker, which is built
/// only under `full`.
#[cfg(all(target_os = "macos", not(feature = "linker")))]
const EMBEDDED_LIBC_FIXTURES: &[&str] = &[
    "string_gnu_ext.c",
    "copy_file_range_posix.c",
    "c17_library_interfaces.c",
];
#[cfg(not(all(target_os = "macos", not(feature = "linker"))))]
const EMBEDDED_LIBC_FIXTURES: &[&str] = &[];

/// Whether the JIT of this build can run fixture `name`.
pub(super) fn runs_without_linker(name: &str) -> bool {
    !EMBEDDED_LIBC_FIXTURES.contains(&name)
}

/// The locale (C17 7.11.1.1), the working directory, the standard streams
/// (C17 7.21.3p7), the signal actions and, on macOS, where `sigprocmask`
/// applies to the process, the signal mask are the program's, and the
/// programs the JIT runs share one process: a program that sets any of them
/// runs with no other beside it. So does one that starts
/// a process, which inherits the inheritable handles of every program open
/// then; on Windows a file a child holds open cannot be removed. A program
/// that runs alone starts with no signal blocked: the macOS C library saves
/// and restores the mask around `tmpfile`, `longjmp` and others, and two
/// programs doing so beside each other can leave every signal blocked.
static C_LIBRARY_STATE: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// The sources running now. A fixture names its files by process, and the
/// parity runs share the process, so one source runs once at a time.
static RUNNING: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());
static FINISHED: std::sync::Condvar = std::sync::Condvar::new();

/// A source's turn, given back when its run ends, a panicking one too.
struct Turn(u64);

impl Turn {
    fn take(src: &str) -> Turn {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        src.hash(&mut h);
        let key = h.finish();
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        while running.contains(&key) {
            running = FINISHED.wait(running).unwrap_or_else(|e| e.into_inner());
        }
        running.push(key);
        Turn(key)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        running.retain(|&k| k != self.0);
        FINISHED.notify_all();
    }
}

/// Run the program `src` under [`C_LIBRARY_STATE`] and its own turn: alone
/// when it sets the process's C library state, else beside the others. A
/// program that ran alone leaves the C locale, in which each program starts
/// (C17 7.11.1.1p4).
pub(super) fn beside_others<R>(src: &str, run: impl FnOnce() -> R) -> R {
    let _turn = Turn::take(src);
    if [
        "setlocale(",
        "chdir(",
        "stdin =",
        "stdout =",
        "stderr =",
        "freopen(",
        "SetCurrentDirectory",
        "sigprocmask(",
        "sigaction(",
        "signal(",
        "popen(",
        "system(",
        "_spawn",
        "posix_spawn",
        "CreateProcess",
        "fork(",
    ]
    .iter()
    .any(|call| src.contains(call))
    {
        let _alone = C_LIBRARY_STATE.write().unwrap_or_else(|e| e.into_inner());
        let _locale = CLocale;
        #[cfg(unix)]
        super::signals::set_process_mask(&super::signals::Set::empty());
        run()
    } else {
        let _shared = C_LIBRARY_STATE.read().unwrap_or_else(|e| e.into_inner());
        run()
    }
}

/// Sets the locale of each C library the programs bind to "C" when dropped.
struct CLocale;

impl Drop for CLocale {
    fn drop(&mut self) {
        use core::ffi::{c_char, c_int};
        type SetLocale = unsafe extern "C" fn(c_int, *const c_char) -> *mut c_char;
        #[cfg(unix)]
        let libraries: [SetLocale; 1] = {
            unsafe extern "C" {
                fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
            }
            [setlocale]
        };
        #[cfg(windows)]
        let libraries = [c"msvcrt.dll", c"ucrtbase.dll"]
            .into_iter()
            .filter_map(|dll| {
                use core::ffi::c_void;
                unsafe extern "system" {
                    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
                    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
                }
                let module = unsafe { GetModuleHandleA(dll.as_ptr()) };
                let f = (!module.is_null())
                    .then(|| unsafe { GetProcAddress(module, c"setlocale".as_ptr()) });
                // SAFETY: the C library's `setlocale` has this signature.
                f.filter(|f| !f.is_null())
                    .map(|f| unsafe { core::mem::transmute::<*mut c_void, SetLocale>(f) })
            });
        #[cfg(target_os = "linux")]
        const LC_ALL: c_int = 6;
        #[cfg(not(target_os = "linux"))]
        const LC_ALL: c_int = 0;
        for setlocale in libraries {
            unsafe { setlocale(LC_ALL, c"C".as_ptr()) };
        }
    }
}

/// Compile `src` and run it through the JIT with `args` as argv.
/// Panics on compile or JIT-load failure -- the call sites here
/// expect both phases to succeed.
fn jit_exit(src: &str, args: &[&str]) -> i32 {
    if in_own_process(src) {
        return beside_others(src, || jit_exit_in_child(src, args, false));
    }
    beside_others(src, || jit_exit_held(src, args))
}

/// A program that changes the environment runs in a process of its own:
/// the environment is the process's, and every child the tests start
/// afterwards inherits it, so `clearenv` here would leave the system C
/// driver no `PATH`. On Windows every child a test thread creates also
/// inherits each inheritable handle open in the process, and the C runtime
/// opens files inheritable without delete sharing: a file a program in this
/// process just closed can still be open in such a child, which makes
/// deleting or renaming it fail. A program that does either runs alone too.
pub(super) fn in_own_process(src: &str) -> bool {
    let environment = ["setenv(", "unsetenv(", "putenv(", "clearenv("];
    let files = ["remove(", "unlink(", "rmdir(", "rename("];
    environment.iter().any(|call| src.contains(call))
        || (cfg!(windows) && files.iter().any(|call| src.contains(call)))
}

const CHILD_SRC: &str = "BADC_JIT_CHILD_SRC";
const CHILD_ARGS: &str = "BADC_JIT_CHILD_ARGS";
const CHILD_OPTIMIZE: &str = "BADC_JIT_CHILD_OPTIMIZE";
const CHILD_BARE: &str = "BADC_JIT_CHILD_BARE";
/// The child blocks every signal before it runs the program; Windows has no
/// signal mask and ignores it.
const CHILD_BLOCKED: &str = "BADC_JIT_CHILD_BLOCKED";
const CHILD_STARTED: &str = "jit child started";
const CHILD_RAN: &str = "jit child ran";

/// The exit status of `src` run by the JIT in a child test process.
fn jit_exit_in_child(src: &str, args: &[&str], optimize: bool) -> i32 {
    child_exit(src, args, optimize, false)
}

/// The exit status of `src`, compiled without the test prelude, run by the
/// JIT in a child test process, so a fault ends the child and not the run.
#[cfg(target_arch = "x86_64")]
pub(super) fn jit_exit_bare_in_child(src: &str, optimize: bool) -> i32 {
    child_exit(src, &[], optimize, true)
}

fn child_exit(src: &str, args: &[&str], optimize: bool, bare: bool) -> i32 {
    let (mut cmd, dir) = child_command(src, args, optimize, bare);
    let out = cmd.output().expect("spawn the child");
    let _ = std::fs::remove_dir_all(&dir);
    let stdout = String::from_utf8_lossy(&out.stdout);
    // A program the JIT started and a signal ended has the signal's negative
    // as its status, as the native runners take it.
    #[cfg(unix)]
    if let Some(sig) = std::os::unix::process::ExitStatusExt::signal(&out.status)
        && stdout.contains(CHILD_STARTED)
    {
        return -sig;
    }
    assert!(
        stdout.contains(CHILD_RAN),
        "the child ran no program: {stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.status.code().expect("the child exited")
}

/// The test binary run as the child that runs `src`, and the directory
/// holding the source, which the caller removes.
fn child_command(
    src: &str,
    args: &[&str],
    optimize: bool,
    bare: bool,
) -> (std::process::Command, std::path::PathBuf) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (src, optimize, bare).hash(&mut h);
    let dir = std::env::temp_dir().join(format!(
        "badc-jit-child-{}-{:x}",
        std::process::id(),
        h.finish()
    ));
    std::fs::create_dir_all(&dir).expect("child directory");
    let path = dir.join("program.c");
    std::fs::write(&path, src).expect("write the program");
    let mut cmd = std::process::Command::new(std::env::current_exe().expect("test binary"));
    cmd.args(["c5::tests::jit::jit_exit_child", "--exact", "--ignored"])
        .args(["--test-threads=1", "--nocapture"])
        .env(CHILD_SRC, &path)
        .env(CHILD_ARGS, args.join("\u{1f}"));
    if optimize {
        cmd.env(CHILD_OPTIMIZE, "1");
    }
    if bare {
        cmd.env(CHILD_BARE, "1");
    }
    (cmd, dir)
}

/// The child half of [`jit_exit_in_child`].
#[test]
#[ignore = "runs as the child of jit_exit_in_child"]
fn jit_exit_child() {
    let Some(path) = std::env::var_os(CHILD_SRC) else {
        return;
    };
    let src = std::fs::read_to_string(path).expect("read the program");
    let args = std::env::var(CHILD_ARGS).unwrap_or_default();
    let argv: Vec<String> = args.split('\u{1f}').map(String::from).collect();
    let src = if std::env::var_os(CHILD_BARE).is_some() {
        src
    } else {
        super::with_prelude(&src)
    };
    #[cfg(unix)]
    if std::env::var_os(CHILD_BLOCKED).is_some() {
        super::signals::set_thread_mask(&super::signals::Set::full());
    }
    let program = Compiler::new(src.clone())
        .compile()
        .expect("compile failed");
    println!("{CHILD_STARTED}");
    let code = beside_others(&src, || {
        if std::env::var_os(CHILD_OPTIMIZE).is_some() {
            let opts = NativeOptions::new().with_optimize();
            jit_run_with_options(&program, &argv, opts, &mut |_| {})
        } else {
            jit_run(&program, &argv)
        }
    })
    .expect("jit_run failed");
    println!("{CHILD_RAN}");
    std::process::exit(code);
}

/// The status a process whose `main` returns `code` exits with, which the
/// fixture rows state: a POSIX parent sees its low eight bits, a Windows
/// one all 32.
pub(super) fn exit_status(code: i32) -> i32 {
    if cfg!(windows) { code } else { code & 0xff }
}

/// `main`'s value past eight bits reaches a POSIX parent truncated.
#[test]
fn a_status_past_eight_bits_is_the_one_the_process_exits_with() {
    let src = "int main(void) { return 300; }\n";
    let want = if cfg!(windows) { 300 } else { 44 };
    assert_eq!(exit_status(jit_exit(src, &[])), want);
    assert_eq!(jit_exit_in_child(src, &[], false), want);
}

/// A program the JIT runs in a child and a signal ends returns the
/// signal's negative, as the native runners report it.
#[cfg(unix)]
#[cfg(feature = "headers")]
#[test]
fn a_program_a_signal_ends_returns_the_signals_negative() {
    let src = "#include <stdlib.h>\nint main(void) { abort(); }\n";
    assert_eq!(jit_exit_in_child(src, &[], false), -6);
}

/// A program that runs alone starts with no signal blocked, whatever mask
/// the programs before it left (see [`C_LIBRARY_STATE`]).
#[cfg(unix)]
#[cfg(feature = "headers")]
#[test]
fn a_program_run_alone_starts_with_no_signal_blocked() {
    let src = "#include <signal.h>\n\
        int main(void) {\n\
            sigset_t now;\n\
            if (sigprocmask(SIG_BLOCK, 0, &now)) return 1;\n\
            return sigismember(&now, SIGUSR1) ? 2 : 0;\n\
        }\n";
    let (mut cmd, dir) = child_command(src, &[], false, false);
    let out = cmd
        .env(CHILD_BLOCKED, "1")
        .output()
        .expect("spawn the child");
    let _ = std::fs::remove_dir_all(&dir);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{stderr}");
}

/// A fault in a thread a program starts ends the process by the fault, with
/// every signal blocked too, the state the C library's save and restore of
/// the mask can leave when programs run beside each other (see
/// `fault_delivery`). The program runs in a child test process.
#[cfg(feature = "headers")]
#[test]
fn a_fault_in_a_programs_thread_ends_the_process_with_every_signal_blocked() {
    let src = "#ifdef _WIN32\n\
        #include <windows.h>\n\
        static int *volatile target;\n\
        static DWORD WINAPI fault(void *arg) { *target = 1; return 0; }\n\
        int main(void) {\n\
            HANDLE t = CreateThread(0, 0, fault, 0, 0, 0);\n\
            if (!t) return 1;\n\
            WaitForSingleObject(t, INFINITE);\n\
            return 2;\n\
        }\n\
        #else\n\
        #include <pthread.h>\n\
        static int *volatile target;\n\
        static void *fault(void *arg) { *target = 1; return arg; }\n\
        int main(void) {\n\
            pthread_t t;\n\
            if (pthread_create(&t, 0, fault, 0)) return 1;\n\
            pthread_join(t, 0);\n\
            return 2;\n\
        }\n\
        #endif\n";
    let (mut cmd, dir) = child_command(src, &[], false, false);
    cmd.env(CHILD_BLOCKED, "1")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = cmd.spawn().expect("spawn the child");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait for the child") {
            break Some(status);
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let _ = std::fs::remove_dir_all(&dir);
    let status = status.expect("the faulting store restarted instead of ending the process");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(status.signal(), Some(11), "{status:?}");
    }
    #[cfg(windows)]
    assert_eq!(status.code(), Some(0xC000_0005_u32 as i32), "{status:?}");
}

/// [`jit_exit`] for a program the caller runs under its own hold on
/// [`C_LIBRARY_STATE`].
fn jit_exit_held(src: &str, args: &[&str]) -> i32 {
    let program = Compiler::new(super::with_prelude(src))
        .compile()
        .expect("compile failed");
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let name = args.first().unwrap_or(&"the program");
    jit_run(&program, &argv).unwrap_or_else(|e| panic!("{name}: jit_run failed: {e:?}"))
}

/// JIT-run with the native optimizer on (the same pipeline that
/// `--optimize` / `-O` triggers from the CLI). Used to guard parity
/// between the default and optimized lowerings.
fn jit_exit_native_optimized(src: &str, args: &[&str]) -> i32 {
    if in_own_process(src) {
        return beside_others(src, || jit_exit_in_child(src, args, true));
    }
    let program = Compiler::new(super::with_prelude(src))
        .compile()
        .expect("compile failed");
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let opts = NativeOptions::new().with_optimize();
    let name = args.first().unwrap_or(&"the program");
    beside_others(src, || {
        jit_run_with_options(&program, &argv, opts, &mut |_| {})
    })
    .unwrap_or_else(|e| panic!("{name}: jit_run_with_options failed: {e:?}"))
}

/// Exercise every optimization level present in this build.
#[cfg(any(feature = "headers", target_arch = "aarch64"))]
fn jit_options() -> impl IntoIterator<Item = NativeOptions> {
    [
        NativeOptions::new(),
        #[cfg(feature = "optimizer")]
        NativeOptions::new().with_optimize(),
    ]
}

/// The JIT walks a unit's ASTs into SSA once: the bodies its data-liveness
/// probe builds are the ones it lowers, moved to the packed data layout, as
/// in the native lowering. The data a dropped function alone names is
/// packed away either way, so the string the kept one reads still prints.
#[cfg(feature = "headers")]
#[test]
fn the_jit_builds_a_units_ssa_once() {
    let src = "static int unused(void) { return printf(\"%s\", \"dropped\"); }\n\
               static const char *word(int i) { return i ? \"kept\" : \"none\"; }\n\
               int main(int argc, char **argv) { return word(argc)[0] == 'k' ? 42 : 1; }\n";
    let program = Compiler::new(super::with_prelude(src))
        .compile()
        .expect("compile failed");
    for opts in jit_options() {
        let before = crate::badc_codegen::ssa::thread_state::work().ssa_builds;
        let exit = beside_others(src, || {
            jit_run_with_options(&program, &["once".to_string()], opts, &mut |_| {})
        })
        .expect("jit_run_with_options failed");
        assert_eq!(exit, 42);
        assert_eq!(
            crate::badc_codegen::ssa::thread_state::work().ssa_builds - before,
            1
        );
    }
}

// ---- Smoke tests, same shapes as src/c5/tests/native_elf.rs but
//      driven through the JIT loader. ----

// Release-only: the call is large and its cost is in the emit.
#[cfg(target_arch = "aarch64")]
#[test]
#[cfg_attr(debug_assertions, ignore = "release builds run it")]
fn far_stack_arguments_reach_their_slots() {
    let src = super::far_stack_args_source();
    assert_eq!(jit_exit(&src, &["jit-far-stack-args"]), 42);
    assert_eq!(
        jit_exit_native_optimized(&src, &["jit-far-stack-args-O"]),
        42
    );
}

/// Values past the allocator's graph bound share slots only with values
/// not live beside them, at -O0 and -O. Release-only: the function is
/// large and its cost is in the allocation.
#[cfg_attr(debug_assertions, ignore = "release builds run it")]
#[test]
fn crowded_values_keep_their_slots() {
    let src = super::crowded_values_source();
    assert_eq!(jit_exit(&src, &["jit-crowded"]), 0);
    assert_eq!(jit_exit_native_optimized(&src, &["jit-crowded-O"]), 0);
}

/// The frame holds every slot of the vectors past the allocator's graph
/// bound, the two 8-byte units of the topmost one included, so a call
/// they live across leaves their lanes alone.
#[test]
fn crowded_vectors_live_across_a_call_keep_their_lanes() {
    let src = super::crowded_vectors_across_a_call_source();
    assert_eq!(jit_exit(&src, &["jit-crowded-vectors"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(
        jit_exit_native_optimized(&src, &["jit-crowded-vectors-O"]),
        0
    );
}

#[test]
fn return_42() {
    assert_eq!(jit_exit("int main() { return 42; }", &["jit-ret42"]), 42);
}

/// A program ends with its status and the runner goes on, however it
/// ends: `exit` from a nested call, `_exit` past a handler, a handler's
/// `_exit` after `main` returns, `exit` in a constructor (C99 7.20.4.3,
/// 5.1.2.2.3; POSIX `_exit`).
#[cfg(feature = "headers")]
#[test]
fn exit_returns_to_the_runner() {
    let nested = "#include <stdlib.h>\n\
        int f(int n) { if (!n) exit(7); return f(n - 1) + 1; }\n\
        int main(void) { return f(5); }";
    assert_eq!(jit_exit(nested, &["jit-exit-nested"]), 7);
    let immediate = "#include <stdlib.h>\n#include <unistd.h>\n\
        static void h(void) { _exit(9); }\n\
        int main(void) { atexit(h); _exit(8); }";
    assert_eq!(jit_exit(immediate, &["jit-exit-immediate"]), 8);
    let handler = "#include <stdlib.h>\n#include <unistd.h>\n\
        static void h(void) { _exit(9); }\n\
        int main(void) { atexit(h); return 4; }";
    assert_eq!(jit_exit(handler, &["jit-exit-handler"]), 9);
    let ctor = "#include <stdlib.h>\n\
        __attribute__((constructor)) static void c(void) { exit(6); }\n\
        int main(void) { return 1; }";
    assert_eq!(jit_exit(ctor, &["jit-exit-ctor"]), 6);
}

/// A program's end leaves the C library's streams alone: they belong to the
/// process, which every program it runs shares. One program blocked reading
/// a stream holds that stream's lock while another one ends. POSIX-only:
/// the program opens the pipe by its descriptor with `fdopen`.
#[cfg(unix)]
#[cfg(feature = "headers")]
#[test]
fn a_program_ends_while_another_holds_a_stream() {
    use std::io::Write;
    use std::os::fd::{IntoRawFd, OwnedFd};
    let (reader, mut writer) = std::io::pipe().expect("pipe");
    let fd = OwnedFd::from(reader).into_raw_fd();
    // One hold for both programs: a writer queued behind the blocked reader
    // would hold up a second shared request until the reader ends.
    let _shared = C_LIBRARY_STATE.read().unwrap_or_else(|e| e.into_inner());
    let blocked = std::thread::spawn(move || {
        let reads = "#include <stdio.h>\n#include <stdlib.h>\n\
            int main(int argc, char **argv) {\n\
              char line[16]; FILE *f = fdopen(atoi(argv[1]), \"r\");\n\
              if (!f || !fgets(line, sizeof line, f)) return 1;\n\
              fclose(f); return line[0] == 'g' ? 0 : 2; }";
        jit_exit_held(reads, &["jit-reads", &fd.to_string()])
    });
    std::thread::sleep(std::time::Duration::from_millis(500));
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(jit_exit_held("int main(void) { return 7; }", &["jit-ends"]));
    });
    let status = ended.recv_timeout(std::time::Duration::from_secs(20));
    writer.write_all(b"go\n").expect("write the line");
    assert_eq!(
        status.expect("the program's end waited on a stream another program holds"),
        7
    );
    assert_eq!(blocked.join().expect("reader thread"), 0);
}

/// Raw-byte inline asm executes natively: the literal bytes `B8 25 00 00 00`
/// are `mov eax, 0x25`, and the `"=a"` output ties the result to the return
/// value. x86_64 host only -- the bytes are x86 machine code, and the VM
/// (which cannot model opaque bytes) is bypassed by the JIT path.
#[cfg(target_arch = "x86_64")]
#[test]
fn raw_byte_inline_asm_executes() {
    let src = r#"
        int main() {
            int x = 1;
            __asm__ volatile(".byte 0xb8, 0x25, 0x00, 0x00, 0x00" : "=a"(x));
            return x;
        }
    "#;
    assert_eq!(jit_exit(src, &["jit-raw-bytes"]), 0x25);
}

/// A unit run in process places its own data: a program a library caller
/// compiles keeps a 64 KiB alignment, past what a Mach-O image keeps.
#[cfg(feature = "headers")]
#[test]
fn a_unit_run_in_process_keeps_a_64k_alignment() {
    let src = "#include <stdint.h>\n\
               _Alignas(65536) unsigned char d[3] = {1};\n\
               _Alignas(65536) unsigned char b[3];\n\
               int main(void) {\n\
               static _Alignas(65536) unsigned char s[3];\n\
               uintptr_t all = (uintptr_t)d | (uintptr_t)b | (uintptr_t)s;\n\
               return all % 65536 != 0 || d[0] + b[0] + s[0] != 1;\n\
               }\n";
    assert_eq!(jit_exit(src, &["align-64k"]), 0, "the JIT");
    assert_eq!(super::run_str(src), 0, "the interpreter");
}

/// An offset in an inline-asm reference counts from its symbol's own address.
#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn asm_offsets_count_from_the_symbols_own_address() {
    let src = super::asm_region_edges_source();
    assert_eq!(jit_exit(src, &["asm-region-edges"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(src, &["asm-region-edges-opt"]), 0);
}

/// The JIT places the unit's asm with its code: a call to a function a
/// file-scope block defines, and the address of it, of a label in a function
/// body and of a word in a file-scope data section, bind as in an image.
#[cfg(all(feature = "assembler", feature = "headers"))]
#[test]
fn asm_defined_names_bind_to_their_definitions() {
    let src = super::asm_defined_names_source();
    assert_eq!(jit_exit(src, &["asm-defined"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(src, &["asm-defined-opt"]), 0);
}

/// A static slot naming what the unit's C does not define binds as an image's.
#[cfg(all(feature = "assembler", feature = "headers"))]
#[test]
fn a_slot_naming_what_the_unit_does_not_define_binds_to_it() {
    let src = super::named_slots_source();
    assert_eq!(jit_exit(src, &["named-slots"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(src, &["named-slots-opt"]), 0);
}

/// A pointer initializer naming what the unit's asm defines binds to it, at
/// the start and past the end of a read-only and a writable table; one
/// naming nothing defined is an undefined reference.
#[cfg(feature = "assembler")]
#[test]
fn an_initializer_naming_an_asm_definition_binds_to_it() {
    let src = r#"
#if defined(__APPLE__)
#define CSYM(name) "_" name
#else
#define CSYM(name) name
#endif
__asm__(".section .rodata\n.globl " CSYM("ro_t") ", " CSYM("ro_t_end") "\n.p2align 3\n"
        CSYM("ro_t") ": .quad 1, 2\n" CSYM("ro_t_end") ":\n"
        ".data\n.globl " CSYM("rw_t") ", " CSYM("rw_t_end") "\n.p2align 3\n"
        CSYM("rw_t") ": .quad 3, 4\n" CSYM("rw_t_end") ":\n.text\n");
extern const long long ro_t[], ro_t_end[];
extern long long rw_t[], rw_t_end[];
const long long *const ptrs[] = {ro_t, ro_t_end - 1, rw_t, rw_t_end - 1};
int main(void) {
    return (*ptrs[0] != 1) + (*ptrs[1] != 2) + (*ptrs[2] != 3) + (*ptrs[3] != 4);
}
"#;
    assert_eq!(jit_exit(src, &["asm-init"]), 0);
    let undefined =
        "extern int nowhere_obj;\nint *p = &nowhere_obj;\nint main(void) { return *p; }\n";
    let program = Compiler::new(super::with_prelude(undefined))
        .compile()
        .expect("compile failed");
    let err = jit_run(&program, &[]).expect_err("an undefined name");
    assert!(
        err.to_string()
            .contains("undefined reference to `nowhere_obj`"),
        "{err}"
    );
}

/// A program starts in the C locale (C17 7.11.1.1p4) when one run before it
/// in the test process set another.
#[cfg(feature = "headers")]
#[test]
fn a_program_starts_in_the_c_locale_another_left() {
    let set = "#include <locale.h>\nint main(void) {\n\
        return !setlocale(LC_ALL, \"C.UTF-8\") && !setlocale(LC_ALL, \"en_US.UTF-8\")\n\
            && !setlocale(LC_ALL, \".1252\");\n}\n";
    assert_eq!(jit_exit(set, &[]), 0, "no locale besides C to set");
    let read = "#include <locale.h>\n#include <string.h>\n\
        int main(void) { return strcmp(setlocale(LC_ALL, 0), \"C\") != 0; }\n";
    assert_eq!(jit_exit(read, &[]), 0);
}

/// A program's exception handlers end with its run: the vectored handlers it
/// leaves registered are removed and the top-level filter it replaced is
/// restored as its code is freed, so an exception the process raises later
/// reaches none of them.
#[cfg(windows)]
#[test]
fn a_programs_exception_handlers_end_with_its_run() {
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: usize) -> usize;
    }
    let filter = || unsafe {
        let current = SetUnhandledExceptionFilter(0);
        SetUnhandledExceptionFilter(current);
        current
    };
    let src = "#include <windows.h>\n\
        #pragma binding(kernel32::AddVectoredContinueHandler, \"AddVectoredContinueHandler\")\n\
        PVOID AddVectoredContinueHandler(ULONG, PVECTORED_EXCEPTION_HANDLER);\n\
        static LONG WINAPI pass(EXCEPTION_POINTERS *e) { return EXCEPTION_CONTINUE_SEARCH; }\n\
        int main(void) {\n\
            if (!AddVectoredExceptionHandler(1, pass)) return 1;\n\
            if (!AddVectoredContinueHandler(1, pass)) return 2;\n\
            SetUnhandledExceptionFilter(pass);\n\
            return 0;\n\
        }\n";
    // Reading the filter swaps it out and back: no other program runs
    // between the reads, so they see only this program's effect.
    let alone = C_LIBRARY_STATE.write().unwrap_or_else(|e| e.into_inner());
    let before = filter();
    assert_eq!(jit_exit_held(src, &["jit-handlers"]), 0);
    assert_eq!(filter(), before, "the program's filter outlived its run");
    drop(alone);
    // A panic raises an exception, which the process's vectored handlers see.
    let caught = std::panic::catch_unwind(|| panic!("after the run"));
    assert!(caught.is_err());
}

/// The system removes a vectored handler without waiting for the calls to
/// it, and another thread can be in one when the program's run ends: the
/// program's code is freed once the call has returned.
#[cfg(windows)]
#[test]
fn a_programs_code_outlasts_a_call_to_its_handler() {
    use crate::badc_backend::RELEASE_WAITS;
    use std::ffi::c_void;
    use std::sync::atomic::Ordering::SeqCst;
    unsafe extern "system" {
        fn CreateEventA(attributes: usize, manual: i32, set: i32, name: usize) -> *mut c_void;
        fn SetEvent(event: *mut c_void) -> i32;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn RaiseException(code: u32, flags: u32, count: u32, arguments: usize);
    }
    let [added, entered, go] = [(); 3].map(|_| unsafe { CreateEventA(0, 1, 0, 0) });
    let src = format!(
        "#include <windows.h>\n\
        static LONG WINAPI hold(EXCEPTION_POINTERS *e) {{\n\
            if (e->ExceptionRecord->ExceptionCode != 0xE0002977)\n\
                return EXCEPTION_CONTINUE_SEARCH;\n\
            SetEvent((HANDLE){entered:p});\n\
            WaitForSingleObject((HANDLE){go:p}, INFINITE);\n\
            return EXCEPTION_CONTINUE_EXECUTION;\n\
        }}\n\
        int main(void) {{\n\
            if (!AddVectoredExceptionHandler(1, hold)) return 1;\n\
            SetEvent((HANDLE){added:p});\n\
            WaitForSingleObject((HANDLE){entered:p}, INFINITE);\n\
            return 0;\n\
        }}\n"
    );
    let alone = C_LIBRARY_STATE.write().unwrap_or_else(|e| e.into_inner());
    let waits = RELEASE_WAITS.load(SeqCst);
    let run = std::thread::spawn(move || jit_exit_held(&src, &["jit-handler-call"]));
    while unsafe { WaitForSingleObject(added, 10) } != 0 {
        assert!(
            !run.is_finished(),
            "the program ended before adding its handler"
        );
    }
    let raise = std::thread::spawn(|| unsafe { RaiseException(0xE000_2977, 0, 0, 0) });
    while RELEASE_WAITS.load(SeqCst) == waits {
        assert!(
            !run.is_finished(),
            "the run ended with a call to its handler in progress"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    unsafe { SetEvent(go) };
    raise.join().expect("the raising thread");
    assert_eq!(run.join().expect("the run"), 0);
    drop(alone);
    for event in [added, entered, go] {
        unsafe { CloseHandle(event) };
    }
}

/// The destructor of a thread-specific value runs when the thread of the caller ends.
#[cfg(all(unix, feature = "headers"))]
#[test]
fn a_programs_code_outlasts_the_values_of_its_thread() {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    static ENDED: AtomicU64 = AtomicU64::new(0);
    let src = format!(
        "#include <pthread.h>\n\
        static void at_end(void *arg) {{ ++*(volatile long long *)arg; }}\n\
        int main(void) {{\n\
            pthread_key_t key;\n\
            if (pthread_key_create(&key, at_end)) return 1;\n\
            return pthread_setspecific(key, (void *){:p});\n\
        }}\n",
        ENDED.as_ptr()
    );
    let run = move || jit_exit(&src, &["jit-key"]);
    assert_eq!(std::thread::spawn(run).join().expect("the run panicked"), 0);
    assert_eq!(ENDED.load(SeqCst), 1);
}

/// A detached thread goes on in the program's code after `main` has returned.
/// The code and the data live until it has ended.
#[cfg(feature = "headers")]
#[test]
fn a_programs_code_outlasts_its_threads() {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    static STEPS: AtomicU64 = AtomicU64::new(0);
    let src = format!(
        "#include <pthread.h>\n#include <sched.h>\n#include <unistd.h>\n\
        static volatile int started;\n\
        static void *late(void *arg) {{\n\
            volatile long long *steps = (volatile long long *){:p};\n\
            started = 1;\n\
            for (int i = 0; i < 20; i++) {{ usleep(5000); ++*steps; }}\n\
            return arg;\n\
        }}\n\
        int main(void) {{\n\
            pthread_t t;\n\
            if (pthread_create(&t, 0, late, 0) || pthread_detach(t)) return 1;\n\
            while (!started) sched_yield();\n\
            return 0;\n\
        }}\n",
        STEPS.as_ptr()
    );
    assert_eq!(jit_exit(&src, &["jit-late-thread"]), 0);
    assert!(STEPS.load(SeqCst) < 20, "the run waited for the thread");
    let start = std::time::Instant::now();
    while STEPS.load(SeqCst) < 20 {
        assert!(start.elapsed().as_secs() < 60, "the thread did not go on");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// A function that calls `run` on a thread of its own and waits for it.
#[cfg(feature = "headers")]
const ON_A_THREAD: &str = if cfg!(windows) {
    "#include <windows.h>\n\
     static DWORD WINAPI thread(void *run) { ((void (*)(void))run)(); return 0; }\n\
     static void on_a_thread(void (*run)(void)) {\n\
         HANDLE t = CreateThread(0, 0, thread, (void *)run, 0, 0);\n\
         WaitForSingleObject(t, INFINITE);\n\
         CloseHandle(t);\n\
     }\n"
} else {
    "#include <pthread.h>\n\
     static void *thread(void *run) { ((void (*)(void))run)(); return 0; }\n\
     static void on_a_thread(void (*run)(void)) {\n\
         pthread_t t;\n\
         if (!pthread_create(&t, 0, thread, (void *)run)) pthread_join(t, 0);\n\
     }\n"
};

/// C17 7.22.4.4p3: `exit` calls every function registered with `atexit`, in
/// the reverse order, whichever thread of the program registered it.
#[cfg(feature = "headers")]
#[test]
fn exit_runs_the_handlers_that_other_threads_registered() {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    static TRAIL: AtomicU64 = AtomicU64::new(0);
    let src = format!(
        "#include <stdlib.h>\n{ON_A_THREAD}\
         #define trail (*(volatile long long *){:p})\n\
         static void one(void) {{ trail = trail * 10 + 1; }}\n\
         static void two(void) {{ trail = trail * 10 + 2; }}\n\
         static void three(void) {{ trail = trail * 10 + 3; atexit(two); }}\n\
         static void add(void) {{ atexit(three); }}\n\
         __attribute__((destructor)) static void last(void) {{ trail = trail * 10 + 4; }}\n\
         int main(void) {{ atexit(one); on_a_thread(add); atexit(one); return 5; }}\n",
        TRAIL.as_ptr()
    );
    assert_eq!(jit_exit(&src, &["jit-thread-atexit"]), 5);
    assert_eq!(TRAIL.load(SeqCst), 13214);
}

/// Dropping a module runs the handlers it registered, on any thread, and no
/// other module's.
#[cfg(feature = "headers")]
#[test]
fn a_dropped_module_runs_its_own_handlers() {
    let load = || {
        let src = format!(
            "#include <stdlib.h>\n{ON_A_THREAD}\
             int *seen;\n\
             static void one(void) {{ *seen = *seen * 10 + 1; }}\n\
             static void two(void) {{ *seen = *seen * 10 + 2; }}\n\
             static void add(void) {{ atexit(two); }}\n\
             void start(int *at) {{ seen = at; atexit(one); on_a_thread(add); }}\n\
             __attribute__((destructor)) static void last(void) {{ *seen = *seen * 10 + 3; }}\n"
        );
        let front = crate::CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src, crate::Target::host(), front);
        let program = program.compile().expect("compiles");
        let module = crate::jit_load(&program, NativeOptions::default(), &mut |_| {});
        module.expect("loads")
    };
    let start = |module: &crate::JitModule, at: *mut i32| {
        let f: extern "C" fn(*mut i32) =
            unsafe { core::mem::transmute(module.symbol("start").expect("start")) };
        f(at)
    };
    let seen: [core::cell::Cell<i32>; 2] = Default::default();
    let modules = [load(), load()];
    for (module, seen) in modules.iter().zip(&seen) {
        start(module, seen.as_ptr());
    }
    let [first, second] = modules;
    drop(first);
    assert_eq!(seen.each_ref().map(|s| s.get()), [213, 0]);
    drop(second);
    assert_eq!(seen.each_ref().map(|s| s.get()), [213, 213]);
}

/// A call to a program's vectored handler that ends its thread, as `exit` in
/// one does, holds back no run's end.
#[cfg(windows)]
#[test]
fn a_handler_call_that_ends_its_thread_holds_back_no_run() {
    let src = "#include <windows.h>\n#include <stdlib.h>\n\
        static DWORD owner;\n\
        static LONG WINAPI leave(EXCEPTION_POINTERS *e) {\n\
            if (GetCurrentThreadId() != owner) return EXCEPTION_CONTINUE_SEARCH;\n\
            exit(3);\n\
        }\n\
        int main(void) {\n\
            owner = GetCurrentThreadId();\n\
            if (!AddVectoredExceptionHandler(1, leave)) return 1;\n\
            RaiseException(0xE0002978, 0, 0, NULL);\n\
            return 2;\n\
        }\n";
    let run = std::thread::spawn(|| {
        let _shared = C_LIBRARY_STATE.read().unwrap_or_else(|e| e.into_inner());
        jit_exit_held(src, &["jit-handler-exit"])
    });
    let start = std::time::Instant::now();
    while !run.is_finished() {
        let waited = start.elapsed();
        assert!(
            waited.as_secs() < 60,
            "the run has waited {waited:?} for its handler's call"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(run.join().expect("the run"), 3);
}

/// Inline asm reaches an imported object through its GOT slot, which stands
/// in for its address alone; a load or store in place is refused. POSIX-only:
/// the object is `<unistd.h>`'s `optind`.
#[cfg(unix)]
#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn asm_reaches_an_imported_object_through_its_slot() {
    let src = super::asm_library_object_source(1);
    assert_eq!(jit_exit(&src, &["asm-import"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(&src, &["asm-import-opt"]), 0);
    for form in [2, 3] {
        let src = super::with_prelude(&super::asm_library_object_source(form));
        let program = Compiler::new(src).compile().expect("compile");
        let err = jit_run(&program, &[]).expect_err("an in-place use");
        assert!(
            err.to_string()
                .contains("uses the imported object `optind` in place"),
            "form {form}: {err}"
        );
    }
}

/// C11 7.22.4.7 under the JIT, which keeps the handler chains of its own:
/// `quick_exit` runs the `at_quick_exit` handlers and no atexit handler.
/// msvcrt.dll defines neither function.
#[cfg(not(windows))]
#[cfg(feature = "headers")]
#[test]
fn quick_exit_runs_its_handlers() {
    let src = include_str!("../../../tests/fixtures/c/quick_exit_runs_its_handlers.c");
    assert_eq!(jit_exit(src, &["quick-exit"]), 5);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(src, &["quick-exit-opt"]), 5);
}

/// The JIT image is the unit: inline asm naming its definitions binds to them.
#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn asm_pcrel_reference_binds_to_the_units_definition() {
    let src = super::asm_pcrel_unit_definitions_source();
    assert_eq!(jit_exit(src, &["asm-pcrel-defs"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(src, &["asm-pcrel-defs-opt"]), 0);
}

#[test]
fn external_int_return_is_sign_extended() {
    // C99 6.3.1.1 + AAPCS64: a callee returning `int` leaves only the low
    // 32 bits defined; the caller must extend the result before using it
    // at 64-bit width. c5 keeps accumulator values extended to 64 bits and
    // its own callees honor that, but an external (defined-elsewhere)
    // callee compiled by another toolchain need not, so a narrow return
    // used at 64 bits must be extended at the call site. libc `atoi`
    // (resolved via dlsym) returns -1 for "-1"; the `== -1` compare is a
    // 64-bit signed compare and fails unless the result is sign-extended.
    let src = "int atoi(const char *); \
               int main(void) { return atoi(\"-1\") == -1 ? 0 : 1; }";
    assert_eq!(jit_exit(src, &["t"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(src, &["t"]), 0);
}

#[cfg(feature = "optimizer")]
#[test]
fn dead_branch_call_to_undefined_symbol_is_pruned() {
    // At -O, `constfold_branch` folds `if (0)` to an unconditional jump
    // and `prune_unreachable` deletes the orphaned arm, so the
    // never-taken call to the undefined `u` produces no reference and
    // the program loads and runs. Without the prune the JIT loader
    // would fail to resolve `u`.
    let src = "extern void u(void); int main(void) { if (0) { u(); } return 7; }";
    assert_eq!(
        jit_exit_native_optimized(src, &["jit-dead-branch-prune"]),
        7
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn struct_returning_always_inline_folds_parameter_guards() {
    // A struct-returning always_inline helper is spliced at every call
    // site, so its parameter-dependent guard folds per site and the
    // never-taken call to the undefined `bug` leaves no reference. The
    // returned fields then reach the caller as constants -- including
    // `r.reg`, read past an intervening call and a branch, which decides
    // a switch whose default arm also calls `bug`. Without either fold
    // the JIT loader would fail to resolve `bug`.
    let src = "
        extern void bug(void);
        struct R { unsigned function; int reg; };
        static const struct R table[2] = { {1u, 3}, {7u, 1} };
        static __attribute__((always_inline)) struct R reg_of(unsigned f) {
            unsigned leaf = f / 32u;
            if (leaf >= 2u) bug();
            if (table[leaf].function == 0u) bug();
            return table[leaf];
        }
        int pick(const int *e, int reg);
        int pick(const int *e, int reg) { return e[reg & 3]; }
        static __attribute__((always_inline)) int probe(const int *e, unsigned f) {
            const struct R r = reg_of(f);
            int slot = pick(e, (int)r.function);
            if (slot < 0) return -1;
            switch (r.reg) {
            case 1: return slot + 1;
            case 3: return slot + 3;
            default: bug(); return 0;
            }
        }
        int main(void) {
            static const int e[4] = {10, 20, 30, 40};
            return probe(e, 0u) + probe(e, 32u) == (20 + 3) + (40 + 1) ? 5 : 1;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-struct-ret-guard"]), 5);
}

#[cfg(feature = "optimizer")]
#[test]
fn always_inline_callee_passing_an_aggregate_by_value_is_spliced() {
    // A body that hands a structure to another function by value is
    // still inlinable: the argument address is one more value operand
    // and the callee's aggregate layout re-interns into the caller. The
    // request here is mandatory, and honoring it is what folds the
    // per-site guards on the constant `sr` -- the undefined `bug` would
    // otherwise fail the JIT load.
    //
    // The nested call takes both a register-class aggregate and one the
    // System V AMD64 classification puts in memory, which the caller
    // copies to its outgoing argument area. Only the callee's own
    // parameters have to pass by value in registers for the splice to
    // redirect their frame copies; what a nested call marshals is the
    // per-arch call plan's business, out of line or inlined alike. Both
    // must arrive at `sink` intact.
    let src = "
        extern void bug(void);
        struct resx { unsigned long lo, hi; };
        struct wide { unsigned long w[5]; };
        struct ctx { unsigned long v[4]; };
        static unsigned long seen_lo, seen_hi, seen_w;
        void sink(struct ctx *c, int sr, struct resx r, struct wide w);
        void sink(struct ctx *c, int sr, struct resx r, struct wide w) {
            c->v[sr] = r.lo + r.hi + (unsigned long) sr;
            seen_lo = r.lo;
            seen_hi = r.hi;
            seen_w = w.w[0] + w.w[1] + w.w[2] + w.w[3] + w.w[4];
        }
        static __attribute__((always_inline))
        void set_masks(struct ctx *c, int sr, struct resx r,
                       const struct wide *wp) {
            if (!__builtin_constant_p(sr)) bug();
            if (sr < 0 || sr >= 4) bug();
            sink(c, sr, r, *wp);
        }
        int main(void) {
            struct ctx c = {{0, 0, 0, 0}};
            struct resx r = {10ul, 20ul};
            struct wide w = {{1ul, 2ul, 3ul, 4ul, 5ul}};
            set_masks(&c, 0, r, &w);
            set_masks(&c, 1, r, &w);
            set_masks(&c, 2, r, &w);
            set_masks(&c, 3, r, &w);
            if (seen_lo != 10ul || seen_hi != 20ul || seen_w != 15ul) return 1;
            for (int i = 0; i < 4; i++)
                if (c.v[i] != 30ul + (unsigned long) i) return 2;
            return 9;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-agg-arg-inline"]), 9);
}

#[cfg(feature = "optimizer")]
#[test]
fn always_inline_callee_returning_a_large_struct_is_spliced() {
    // A callee returning an aggregate too large for the return registers
    // gets a caller-provided destination -- the hidden out-pointer
    // argument (System V AMD64 MEMORY class, Win64 over the by-value
    // size) or the indirect-result register (AAPCS64 above 16 bytes).
    // Both are mandatory-request shapes the splice has to reproduce.
    //
    // `mk_state` also reaches its result through another function, which
    // has to see the redirected destination, and `wrap` returns the
    // result of a second by-address callee -- the nested shape whose
    // whole-object copy the splice drops.
    //
    // The guards call a defined `bug` rather than an undefined one so the
    // values are checked at whatever register budget is in effect: which
    // of them fold is the scalar-promotion budget's business (see the
    // linker test), while the value each field carries is not.
    let src = "
        static int bug_calls;
        static void bug(void) { bug_calls++; }
        struct state { void *base; void *table; unsigned long span;
                       unsigned long off; unsigned int level;
                       unsigned short idx; unsigned char kind; };
        static void tag(struct state *s, unsigned char k) { s->kind = k; }
        static __attribute__((always_inline))
        struct state mk_state(void *base, unsigned int level) {
            struct state s = { .base = base, .level = level, .span = 4096ul };
            tag(&s, 7);
            return s;
        }
        static __attribute__((always_inline))
        struct state wrap(void *base) { return mk_state(base, 0u); }
        static unsigned long sink;
        int main(void) {
            struct state a = mk_state(&sink, 3u);
            if (a.level != 3u) bug();
            if (a.kind != 7) bug();
            if (a.span != 4096ul) bug();
            if (a.table != 0 || a.off != 0ul || a.idx != 0) bug();
            struct state b = wrap(&sink);
            if (b.level != 0u) bug();
            if (b.base != (void *) &sink) bug();
            sink = a.span + b.span + a.level + a.kind;
            if (sink != 4096ul + 4096ul + 3ul + 7ul) bug();
            return bug_calls == 0 ? 6 : 2;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-sret-inline"]), 6);
}

#[cfg(feature = "optimizer")]
#[test]
fn a_dominating_condition_decides_the_comparison_it_implies() {
    // Three shapes whose answer follows from the condition guarding the
    // block rather than from any immediate: a loop guard settling the
    // sign of the induction variable (the query a widely used min()/max()
    // macro set puts to `__builtin_constant_p`), a masked switch operand
    // whose value set the labels cover, and an enumerated state the loop
    // condition excludes. The undefined `bug` fails the JIT load if any
    // guarded arm survives.
    let src = "
        extern void bug(void);
        #define statically_true(x) (__builtin_constant_p(x) && (x))
        #define is_signed_type(type) (((type)(-1)) < (type)1)
        #define __is_nonneg(ux) statically_true((long long)(ux) >= 0)
        #define __sign_use(ux) (is_signed_type(typeof(ux)) ? \
            (2 + __is_nonneg(ux)) : (1 + 2 * (sizeof(ux) < 4)))
        #define __types_ok(ux, uy) (__sign_use(ux) & __sign_use(uy))
        #define MIN(x, y) ({                    \
            __auto_type ux = (x);               \
            __auto_type uy = (y);               \
            if (!__types_ok(ux, uy)) bug();     \
            ux < uy ? ux : uy;                  \
        })
        static unsigned long chunks;
        static void drain(int len) {
            while (len > 0) {
                unsigned int n = MIN(len, 4096UL);
                chunks += n;
                len -= n;
            }
        }
        static int masked(unsigned int flags) {
            switch (flags & 3u) {
            case 0: return 10;
            case 1: return 20;
            case 2: return 30;
            case 3: return 40;
            default: bug(); return 0;
            }
        }
        static int stage(int v) {
            if (v > 4) {
                if (v <= 4) bug();
                if (v < 0) bug();
                return 1;
            }
            if (v > 4) bug();
            return 0;
        }
        int main(void) {
            drain(10000);
            if (chunks != 10000ul) return 1;
            if (masked(0u) != 10 || masked(5u) != 20) return 2;
            if (masked(6u) != 30 || masked(7u) != 40) return 3;
            if (stage(9) != 1 || stage(4) != 0) return 4;
            return 7;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-implied-cmp"]), 7);
}

#[cfg(feature = "optimizer")]
#[test]
fn a_taken_branch_says_its_condition_is_nonzero_not_one() {
    // A branch tests its condition against zero, so the taken edge says
    // only that the value is not zero. Reading it as 1 would decide the
    // comparisons below wrongly -- a masked flag word arrives holding
    // the mask, and a subtraction arrives holding whatever it computed.
    let src = "
        static int sink;
        static volatile unsigned int in_u;
        static volatile int in_a, in_b;
        int flags(void);
        int flags(void) {
            unsigned int m = in_u & 0x24u;
            if (m) {
                if (m == 1u) sink |= 1;
                if (m > 0x24u) sink |= 2;
                return (int) m;
            }
            return 0;
        }
        int spread(void);
        int spread(void) {
            int d = in_a - in_b;
            if (d) {
                if (d == 1) sink |= 4;
                if (d < -100 || d > 100) return 99;
                return d;
            }
            return 0;
        }
        int main(void) {
            in_u = 0xffu; if (flags() != 0x24) return 1;
            in_u = 0x20u; if (flags() != 0x20) return 2;
            in_u = 0x04u; if (flags() != 4) return 3;
            in_u = 0x08u; if (flags() != 0) return 4;
            in_a = 10; in_b = 3;   if (spread() != 7) return 5;
            in_a = 3;  in_b = 10;  if (spread() != -7) return 6;
            in_a = 5;  in_b = 5;   if (spread() != 0) return 7;
            in_a = 500; in_b = 1;  if (spread() != 99) return 8;
            if (sink != 0) return 9;
            return 6;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-nonzero-cond"]), 6);
}

#[cfg(feature = "optimizer")]
#[test]
fn select_of_two_constants_folds_its_guard() {
    // A value produced by a runtime `?:` between two constants keeps a
    // guard on it live unless the guard is evaluated per incoming: the
    // comparison `> 3ul` is false for both 1 and 0, and the mask selects
    // neither the bit the two arms differ in nor any bit either sets, so
    // the build-time asserts are unreachable whichever arm runs -- also
    // through a nested `?:`, whose value set is the union of both levels.
    // The undefined `bug` would fail the JIT load if any survived.
    let src = "
        extern void bug(void);
        #define FAIL_IF(c) do { if (!(!(c))) bug(); } while (0)
        static __attribute__((always_inline)) unsigned long
        encode(unsigned long page, unsigned long flags) {
            FAIL_IF(flags > 3ul);
            return flags | page;
        }
        static int delay_rmap;
        unsigned long add_page(unsigned long page);
        unsigned long add_page(unsigned long page) {
            return encode(page, delay_rmap ? 1ul : 0ul);
        }
        static unsigned long personality;
        #define DATA_FLAGS (0x1ul | 0x2ul | ((personality & 0x400000ul) ? 0x4ul : 0ul) \
                            | 0x10ul | 0x20ul | 0x40ul)
        #define STACK_FLAGS (0x100ul | DATA_FLAGS | 0x100000ul)
        static unsigned long stack_flags(void) {
            FAIL_IF(STACK_FLAGS & (0x10000ul | 0x8000ul));
            return STACK_FLAGS;
        }
        static int tier;
        static unsigned long tier_bits(void) {
            unsigned long v = tier ? (delay_rmap ? 1ul : 2ul) : 3ul;
            FAIL_IF(v > 3ul);
            FAIL_IF(v == 0ul);
            return v;
        }
        int main(void) {
            delay_rmap = 0;
            if (add_page(0x1000ul) != 0x1000ul) return 1;
            delay_rmap = 1;
            if (add_page(0x1000ul) != 0x1001ul) return 2;
            personality = 0ul;
            if (stack_flags() != 0x100173ul) return 3;
            personality = 0x400000ul;
            if (stack_flags() != 0x100177ul) return 4;
            tier = 1;
            if (tier_bits() != 1ul) return 5;
            delay_rmap = 0;
            if (tier_bits() != 2ul) return 7;
            tier = 0;
            if (tier_bits() != 3ul) return 8;
            return 6;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-select-guard"]), 6);
}

#[cfg(feature = "optimizer")]
#[test]
fn const_trip_loop_unrolls_so_its_index_folds_a_guard() {
    // A counted loop with a constant trip count hands its induction
    // variable to an always_inline helper that asserts the index is in
    // range. The guard resolves only once each iteration's index is a
    // literal, which full unrolling produces. The body is wide enough
    // (five member stores through an array-of-struct subscript reached
    // via a pointer parameter, plus two calls) that gating on the
    // rolled body size instead of on the expansion keeps it rolled and
    // leaves the undefined `bug`, which would fail the JIT load. The
    // exit code checks the values the copies compute, including the
    // rolled loop's over a runtime bound.
    let src = "
        extern void bug(void);
        #define FAIL_IF(c) do { if (!(!(c))) bug(); } while (0)
        #define NR_FIXED 3
        #define BASE_IDX 32
        struct counter {
            unsigned int kind; unsigned int idx; unsigned long long count;
            unsigned long long eventsel; void *event; void *owner;
            unsigned long long config;
        };
        struct bank { struct counter fixed[NR_FIXED]; };
        static const int event_ids[NR_FIXED] = { 11, 22, 33 };
        static __attribute__((always_inline)) unsigned long long sel_of(unsigned int i) {
            FAIL_IF(i >= NR_FIXED);
            return (unsigned long long)event_ids[i] << 8;
        }
        static __attribute__((always_inline)) unsigned int slot_of(unsigned int i) {
            FAIL_IF(BASE_IDX + i >= 64u);
            return i + BASE_IDX;
        }
        static void bank_init(struct bank *b, void *owner) {
            int i;
            for (i = 0; i < NR_FIXED; i++) {
                b->fixed[i].kind = 2;
                b->fixed[i].owner = owner;
                b->fixed[i].idx = slot_of((unsigned int)i);
                b->fixed[i].config = 0;
                b->fixed[i].eventsel = sel_of((unsigned int)i);
            }
        }
        static int runtime_bound = NR_FIXED;
        static struct bank the_bank;
        int main(void) {
            int i; unsigned long long acc = 0, rolled = 0; static char token;
            bank_init(&the_bank, &token);
            for (i = 0; i < NR_FIXED; i++) {
                if (the_bank.fixed[i].kind != 2) return 1;
                if (the_bank.fixed[i].owner != &token) return 2;
                if (the_bank.fixed[i].idx != (unsigned int)(i + BASE_IDX)) return 3;
                if (the_bank.fixed[i].config != 0) return 4;
                acc += the_bank.fixed[i].eventsel;
            }
            if (acc != ((11ull + 22ull + 33ull) << 8)) return 5;
            for (i = 0; i < runtime_bound; i++)
                rolled += (unsigned long long)event_ids[i] << 8;
            if (rolled != acc) return 6;
            return 9;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-unroll-guard"]), 9);
}

#[cfg(feature = "optimizer")]
#[test]
fn const_scalar_load_folds_to_its_initializer() {
    // C99 6.7.3p5: modifying an object defined with a const-qualified
    // type is undefined, so a file-scope `const` scalar's load folds to
    // its initializer and a guard on it resolves -- including the
    // zero-initialized flag, whose object the data compaction moves to
    // the zero-filled bss region, and a block-scope static, whose object
    // model is the same. The qualifier must reach the object:
    // `const char *names[2]` has writable elements, so `names[0]` keeps
    // its load and observes the store. The undefined `bug` would fail
    // the JIT load if any guard survived.
    let src = "
        extern void bug(void);
        #define FAIL_IF(c) do { if (!(!(c))) bug(); } while (0)
        static const _Bool is_conditional = 1;
        static const _Bool is_unconditional = 0;
        static const int depth = 3;
        static const unsigned char kind = 200;
        static const long mask = -4;
        static int guard(void) {
            FAIL_IF(!is_conditional);
            FAIL_IF(is_unconditional);
            FAIL_IF(depth != 3);
            FAIL_IF(kind != 200);
            FAIL_IF(mask >= 0);
            return depth;
        }
        static int block_guard(void) {
            static const _Bool outer = 1;
            { static const int inner = 5; FAIL_IF(inner != 5); }
            FAIL_IF(!outer);
            return 5;
        }
        static const char *names[2] = {(const char *)1, (const char *)2};
        static long first(void) { return (long)names[0]; }
        int main(void) {
            if (guard() != 3) return 1;
            if (block_guard() != 5) return 2;
            if (first() != 1) return 3;
            names[0] = (const char *)99;
            if (first() != 99) return 4;
            return 8;
        }
    ";
    assert_eq!(jit_exit_native_optimized(src, &["jit-const-scalar"]), 8);
}

/// A vector built lane by lane from loads and read back lane by lane leaves
/// its inserts unread: each load is still performed for the scalar reader,
/// not left to a lane insert that emits nothing.
#[test]
fn a_lane_load_whose_insert_is_unread_is_performed() {
    let src = "typedef float f4 __attribute__((vector_size(16)));\n\
        static const float in[4] = {1.5f, -2.25f, 3.125f, 0.5f};\n\
        __attribute__((noinline)) static int lanes(const float *p) {\n\
            f4 v;\n\
            v[0] = p[0]; v[1] = p[1]; v[2] = p[2]; v[3] = p[3];\n\
            return (v[0] == 1.5f) | (v[1] == -2.25f) << 1 | (v[2] == 3.125f) << 2\n\
                | (v[3] == 0.5f) << 3;\n\
        }\n\
        int main(void) { return lanes(in); }\n";
    assert_eq!(jit_exit(src, &["jit-unread-lane-insert"]), 15);
    #[cfg(feature = "optimizer")]
    assert_eq!(
        jit_exit_native_optimized(src, &["jit-unread-lane-insert-O"]),
        15
    );
}

#[test]
fn return_zero() {
    assert_eq!(jit_exit("int main() { return 0; }", &["jit-ret0"]), 0);
}

#[test]
fn constructors_run_before_main_in_priority_order() {
    // The JIT runs `__attribute__((constructor))` functions before the
    // entry, ordered as `.init_array` does (prioritized ascending, then
    // unprioritized). `main` returns an encoding of the observed order.
    let src = "
        static int order[8];
        static int n;
        __attribute__((constructor(102))) static void c2(void) { order[n++] = 2; }
        __attribute__((constructor(101))) static void c1(void) { order[n++] = 1; }
        __attribute__((constructor)) static void c3(void) { order[n++] = 3; }
        int main(void) {
            if (n != 3) return 100;
            return order[0] * 100 + order[1] * 10 + order[2];
        }
    ";
    assert_eq!(jit_exit(src, &["jit-ctor-order"]), 123);
}

#[cfg(feature = "linker")]
#[test]
fn destructor_runs_through_atexit_chain() {
    // The JIT registers destructors on its atexit chain, drained after
    // main. A destructor that observably runs would need stdout capture;
    // here assert the program with a constructor + destructor completes
    // and returns the constructor-set value (the destructor drains
    // without disturbing the exit code).
    let src = "
        static int n;
        __attribute__((constructor)) static void ctor(void) { n = 9; }
        __attribute__((destructor)) static void dtor(void) { n = 0; }
        int main(void) { return n; }
    ";
    assert_eq!(jit_exit(src, &["jit-dtor"]), 9);
}

#[test]
fn arithmetic_and_locals() {
    let src = r#"
        int main() {
            int x;
            x = 41;
            x = x + 1;
            return x;
        }
    "#;
    assert_eq!(jit_exit(src, &["jit-locals"]), 42);
}

#[test]
fn while_loop_terminates() {
    let src = r#"
        int main() {
            int i;
            int s;
            i = 0;
            s = 0;
            while (i < 10) {
                s = s + i;
                i = i + 1;
            }
            return s;
        }
    "#;
    assert_eq!(jit_exit(src, &["jit-while"]), 45);
}

/// Cross-block reassigned loop counter: `i` is stored at the for-
/// init block and re-stored in the post (step) block; its load in
/// the head block sees two reaching defs and would otherwise stay
/// in the frame slot. With phi promotion the slot promotes
/// through an `Inst::Phi` at the head block; the per-arch emit
/// places the predecessor-exit moves before each branch so the
/// counter survives in a register.
///
/// Locks three things at once:
/// 1. With the gate off, the SSA IR for `main` contains no
///    `Inst::Phi` for the counter slot (the slot stays in memory).
/// 2. With the gate on, the same source produces at least one
///    `Inst::Phi` in `main`'s IR -- proving the rename actually
///    inserted the merge rather than falling back to the
///    in-memory slot.
/// 3. The compiled-and-run program returns the expected sum
///    (0 + 1 + ... + 9 = 45) under both modes -- proving the
///    per-arch lowering of `Inst::Phi` plus the predecessor-exit
///    moves still evaluates the loop correctly.
#[cfg(feature = "optimizer")]
#[test]
#[cfg(feature = "std")]
fn while_loop_promotes_counter_through_phi_under_phi_promote() {
    use crate::Target;
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    let src = r#"
        int main() {
            int i;
            int s;
            i = 0;
            s = 0;
            while (i < 10) {
                s = s + i;
                i = i + 1;
            }
            return s;
        }
    "#;
    let count_phis_in_main = || -> usize {
        let program = Compiler::new(super::with_prelude(src))
            .compile()
            .expect("compile failed");
        let mut funcs =
            produce_ssa_funcs(&program, Target::host(), false, true).expect("produce_ssa_funcs");
        for f in &mut funcs {
            crate::badc_codegen::ssa::mem2reg::run(f);
        }
        let main = funcs
            .iter()
            .find(|f| f.name == "main")
            .expect("main not found");
        main.insts
            .iter()
            .filter(|i| matches!(i, crate::badc_codegen::ir::Inst::Phi { .. }))
            .count()
    };
    // Scope the promotion flag to the current test thread so a
    // concurrent test on a different thread is not affected.
    let phis_off =
        crate::badc_codegen::ssa::mem2reg::with_phi_promote_override(false, count_phis_in_main);
    let (phis_on, result) =
        crate::badc_codegen::ssa::mem2reg::with_phi_promote_override(true, || {
            (
                count_phis_in_main(),
                jit_exit_native_optimized(src, &["jit-phi-promote"]),
            )
        });
    assert_eq!(
        phis_off, 0,
        "no Inst::Phi expected in main's IR with phi promotion forced off"
    );
    // The loop has two cross-block reassigned scalars (`i` and
    // `s`); the IDF places exactly one phi per slot at the loop
    // header, so the post-rename count is two.
    assert_eq!(
        phis_on, 2,
        "phi promotion expected exactly 2 Inst::Phi in main \
         (one each for `i` and `s` at the loop header); got {phis_on}",
    );
    assert_eq!(result, 45);
}

#[test]
fn function_call_returns_value() {
    let src = r#"
        int square(int n) { return n * n; }
        int main() { return square(6) + square(2); }
    "#;
    assert_eq!(jit_exit(src, &["jit-fncall"]), 40);
}

#[test]
fn recursion_factorial() {
    let src = r#"
        int fact(int n) {
            if (n < 2) return 1;
            return n * fact(n - 1);
        }
        int main() { return fact(5); }
    "#;
    assert_eq!(jit_exit(src, &["jit-fact"]), 120);
}

/// Regression for the dead-phi predecessor-exit move collision under
/// phi promotion. This is a reduced getline-style shape: a loop with
/// several loop-carried scalars (`zLine` pointer, `nLine`, `n`) and
/// multiple exit edges, so the
/// function-exit block is a join carrying a phi for every scalar.
/// Only `zLine` is returned; the phis for `nLine` and `n` at the join
/// are dead. A naive allocator reuses one register across those dead
/// phis and the live `zLine` phi (the dead ranges are empty), so their
/// predecessor-exit moves clobber the return register -- the function
/// returns `nLine` (100) instead of `zLine`. The interference-checked
/// phi congruence coalesces each dead phi into its own operand class
/// (a dead phi interferes with nothing), turning its exit-moves into
/// dropped self-moves, so the return register is never clobbered.
/// Without the fix the returned pointer is the small integer 100 and
/// the guard below returns 2; with it the round-trip returns 0.
#[cfg(all(feature = "headers", feature = "optimizer"))]
#[test]
#[cfg(feature = "std")]
fn dead_phi_exit_move_does_not_clobber_return_under_phi_promote() {
    let src = r#"
        char *getline_like(char *zLine, char *src) {
            int nLine = zLine == 0 ? 0 : 100;
            int n = 0;
            int slen = 0;
            while (src[slen]) slen++;
            while (1) {
                if (n + 100 > nLine) {
                    nLine = nLine * 2 + 100;
                    zLine = realloc(zLine, nLine);
                    if (zLine == 0) return 0;
                }
                int k = 0;
                while (src[n + k] && k < 99) { zLine[n + k] = src[n + k]; k++; }
                zLine[n + k] = 0;
                if (n + k >= slen) { n += k; break; }
                n += k;
            }
            return zLine;
        }
        int main() {
            char *r = getline_like(0, "abcdefghij");
            if (r == 0) return 1;
            if (((unsigned long long)r) < 4096) return 2;
            if (r[0] != 'a') return 3;
            if (r[9] != 'j') return 4;
            return 0;
        }
    "#;
    let result = crate::badc_codegen::ssa::mem2reg::with_phi_promote_override(true, || {
        jit_exit_native_optimized(src, &["jit-dead-phi"])
    });
    assert_eq!(result, 0, "dead-phi exit-move clobbered the return value");
}

#[test]
fn phi_predecessor_parallel_copy_handles_reg_spill_conflict() {
    // The phi predecessor-exit copy must schedule register and
    // spill-slot operands as one parallel copy. A phi whose
    // destination is a spill slot and whose source is a register can
    // otherwise have that source register clobbered by a sibling phi's
    // reg-to-reg move emitted in a separate pass. The SHA-512-shaped
    // loop in ssa_call_result_spill.c, compiled with the integer bank
    // capped to three registers per class, forces eight loop-carried
    // u64 phis to span both registers and spill slots and reproduces
    // the conflict on both backends.
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("ssa_call_result_spill.c");
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(3, 2, || {
        jit_exit(&src, &["phi-parallel-copy"])
    });
    assert_eq!(
        result, 0,
        "phi parallel copy clobbered a spilled loop-carried value under register pressure"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn spill_slot_beyond_imm12_reach() {
    // aarch64 LDR/STR (unsigned offset) reaches a byte displacement of
    // `4095 * size`; for 8-byte spill slots that caps SP-relative
    // access at 0x7FF8. A function that spills more than ~4096 values
    // pushes its lowest-numbered (deepest) spill slots past that reach.
    // The encoders only `debug_assert` the bound, so in release the
    // scaled imm12 overflowed into the opcode's load/store bit and a
    // spill store silently became a load (and vice versa), leaving the
    // slot uninitialised. The SP-relative spill helpers now materialize
    // the base into a scratch register for out-of-reach offsets.
    //
    // With the integer bank capped to one register, every local spills,
    // producing well over 4096 slots. The function stores each local to
    // its slot, then reloads all of them in a sum -- exercising the
    // store-to-slot and reload-from-slot paths at out-of-reach offsets.
    const N: u64 = 5000;
    let mut src = String::from("long f() {\n");
    for i in 0..N {
        src.push_str(&format!("  long a{i} = {};\n", i + 1));
    }
    src.push_str("  long s = 0;\n");
    for i in 0..N {
        src.push_str(&format!("  s = s + a{i};\n"));
    }
    // Sum of 1..=N. Return a small sentinel so the value survives the
    // exit-code byte truncation while still depending on every slot.
    let expected: u64 = N * (N + 1) / 2;
    src.push_str(&format!("  return s == {expected} ? 7 : 0;\n"));
    src.push_str("}\n");
    src.push_str("int main() { return (int)f(); }\n");
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit_native_optimized(&src, &["spill-imm12-reach"])
    });
    assert_eq!(
        result, 7,
        "an out-of-reach spill slot was accessed with a corrupt LDR/STR encoding"
    );
}

#[test]
fn modulo_with_spilled_divisor_under_pressure() {
    // The modulo lowering computes `rem = n - (n / d) * d`. The
    // quotient must occupy a register distinct from the divisor; when
    // the divisor spills and is reloaded into a scratch register, the
    // divide must not reuse that same register for the quotient, or the
    // multiply reads the quotient as the divisor and computes
    // `n - (n/d) * (n/d)`. With the integer bank capped to one register
    // per class the constant divisor spills, reproducing the conflict.
    let src = r#"
        int main() {
            int s = 0;
            int i;
            for (i = 0; i < 6; i++) {
                if (i % 2 == 1) s = s + i;
            }
            return s; // 1 + 3 + 5 = 9
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["mod-spill"])
    });
    assert_eq!(
        result, 9,
        "modulo lowering reused the divisor's reload register for the quotient under pressure"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn aggregate_parts_under_pressure() {
    // `take_many` reads its register aggregates as `ParamPart`s and stores
    // them to their objects. The entry parallel copy wrote every part at
    // entry while the allocator reckoned each from its own position, so a
    // store address the allocator gave the register of a later part
    // overwrote that part (`c` in r8 on System V, homed in rax).
    let src = r#"
        struct p1 { int a; };
        struct p2 { int a, b; };
        struct p3 { int a, b, c; };
        struct p4 { int a, b, c, d; };
        struct p6 { int a, b, c, d, e, f; };
        static long long g_sum;
        static void take_many(struct p2 a, int s0, struct p3 b, struct p1 c,
                              struct p4 d, int s1, struct p6 e, int s2) {
            g_sum = a.a + a.b + s0 + b.a + b.b + b.c + c.a
                  + d.a + d.b + d.c + d.d + s1
                  + e.a + e.b + e.c + e.d + e.e + e.f + s2;
        }
        int main(void) {
            struct p2 a = {10, 20};
            struct p3 b = {3, 4, 5};
            struct p1 c = {7};
            struct p4 d = {1, 2, 3, 4};
            struct p6 e = {100, 101, 102, 103, 104, 105};
            take_many(a, 1000, b, c, d, 2000, e, 3000);
            return g_sum == 6674 ? 0 : 1;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        jit_exit_native_optimized(src, &["aggregate-parts-pressure"])
    });
    assert_eq!(
        result, 0,
        "an aggregate part was overwritten before it was read"
    );
}

#[test]
fn fp_param_incoming_reg_clobber_under_pressure() {
    // Each Inst::ParamRef reads its incoming FP argument register, which
    // stays live from function entry until that ParamRef materializes.
    // Under FP register pressure the hint that homes each parameter in
    // its own incoming register is rejected (the register lies beyond the
    // truncated bank), so the colorer could park an earlier ParamRef on a
    // later ParamRef's incoming register; the earlier parameter's
    // materialization then overwrote the later parameter's argument before
    // it was read. sum4 mixes float and double parameters: the double in
    // d3 is routed through d0, the float parameter a's incoming register,
    // clobbering a before its spill. The allocator now forbids placing a
    // ParamRef on a later same-bank ParamRef's incoming register.
    let src = r#"
        static double sum4(float a, double b, float c, double d) {
            return a + b + c + d;
        }
        int main(void) {
            return sum4(1.0f, 2.0, 3.0f, 4.0) == 10.0 ? 0 : 5;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        jit_exit(src, &["fp-param-incoming-clobber"])
    });
    assert_eq!(
        result, 0,
        "a float parameter in an earlier FP argument register was clobbered \
         by a later double routed through it under register pressure"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn indirect_call_spilled_target_under_pressure() {
    // A six-argument indirect call. Under register pressure the target
    // pointer is spilled to a stack slot above the marshal's scratch
    // window; the marshaller reloads spilled argument sources relative to
    // the adjusted stack pointer, and that shift must include the target
    // slot. Without it a reloaded pointer argument reads the wrong stack
    // offset and the callee dereferences a corrupt pointer (x86_64 only;
    // surfaces under the low-GPR pressure CI exercises).
    let src = r#"
        typedef long (*cmp)(void *, int *, long *, long, long *, long);
        struct task { cmp fn; };
        static long do_cmp(void *t, int *cached, long *k1, long n1, long *k2, long n2) {
            (void)t; *cached = 1;
            return *k1 * 1000 + *k2 * 10 + n1 + n2;
        }
        static long run(struct task *pt, long *p1, long n1, long *p2, long n2) {
            int cached = 0;
            long r = pt->fn(pt, &cached, p1 + 2, n1, p2 + 2, n2);
            return r + cached;
        }
        int main(void) {
            struct task t; t.fn = do_cmp;
            long a[4]; long b[4];
            a[2] = 3; b[2] = 7;
            return run(&t, a, 5, b, 9) == 3085 ? 0 : 1;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(3, 3, || {
        jit_exit_native_optimized(src, &["indirect-spill-target"])
    });
    assert_eq!(
        result, 0,
        "indirect-call target-slot spill desynced a spilled argument reload under pressure"
    );
}

#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
#[test]
fn inline_asm_operands_under_pressure() {
    // Six inline-asm operands (one output address + five inputs). Under a
    // 2-register cap most places spill to sp-relative slots; the asm block
    // adjusts sp before capturing each operand, so the captures must read
    // spilled places through the sp-shifted form. Without the shift a later
    // operand reads the block's own capture area (a garbage value at -O0,
    // a corrupt output address at -O).
    let src = r#"
        static int asm_sum5(int a, int b, int c, int d, int e) {
            int r;
        #if defined(__aarch64__)
            __asm__("add %w0, %w1, %w2\n\t"
                    "add %w0, %w0, %w3\n\t"
                    "add %w0, %w0, %w4\n\t"
                    "add %w0, %w0, %w5"
                    : "=r"(r)
                    : "r"(a), "r"(b), "r"(c), "r"(d), "r"(e));
        #elif defined(__x86_64__)
            __asm__("movl %1, %0\n\t"
                    "addl %2, %0\n\t"
                    "addl %3, %0\n\t"
                    "addl %4, %0\n\t"
                    "addl %5, %0"
                    : "=r"(r)
                    : "r"(a), "r"(b), "r"(c), "r"(d), "r"(e));
        #else
            r = a + b + c + d + e;
        #endif
            return r;
        }
        int main(void) {
            return asm_sum5(6, 7, 8, 9, 12) == 42 ? 0 : 1;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        jit_exit(src, &["asm-operands-pressure"])
    });
    assert_eq!(result, 0, "asm operand captured from a shifted spill slot");
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        jit_exit_native_optimized(src, &["asm-operands-pressure-opt"])
    });
    assert_eq!(
        result, 0,
        "asm operand capture under -O read a corrupt place through the moved sp"
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn register_asm_variable_pinned_to_staging_scratch_neighbor() {
    // A local register variable bound to the register neighboring the
    // emitter's asm-staging scratch (x86-64 r11, next to r10; AArch64 x0,
    // used through GCC's `r0` spelling) must be honored as a `+r` operand:
    // the value loads into the named register and the store-back reads it
    // there, so the staging cannot use that register as its own scratch.
    // Run under a 2-register cap so the operands spill and the staging
    // exercises the scratch path.
    let src = r#"
        static long long rt(long long a, long long b) {
        #if defined(__aarch64__)
            register long long v asm("r0") = a;
            __asm__ volatile("add %0, %0, %1" : "+r"(v) : "r"(b));
        #elif defined(__x86_64__)
            register long long v asm("r11") = a;
            __asm__ volatile("addq %1, %0" : "+r"(v) : "r"(b) : "cc");
        #else
            long long v = a + b;
        #endif
            return v;
        }
        int main(void) { return rt(40, 2) == 42 ? 0 : 1; }
    "#;
    assert_eq!(
        jit_exit(src, &["reg-asm-scratch-neighbor"]),
        0,
        "bound register not honored across asm staging"
    );
    #[cfg(feature = "optimizer")]
    assert_eq!(
        jit_exit_native_optimized(src, &["reg-asm-scratch-neighbor-opt"]),
        0,
        "bound register not honored across asm staging (-O)"
    );
    // Under a 2-register cap the operands spill, so the staging exercises
    // the scratch path that must not reuse the bound register.
    let capped = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        jit_exit(src, &["reg-asm-scratch-neighbor-cap"])
    });
    assert_eq!(
        capped, 0,
        "bound register not honored under register pressure"
    );
    #[cfg(feature = "optimizer")]
    {
        let capped_opt = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
            jit_exit_native_optimized(src, &["reg-asm-scratch-neighbor-cap-opt"])
        });
        assert_eq!(
            capped_opt, 0,
            "bound register not honored under pressure (-O)"
        );
    }
}

#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
#[test]
fn inline_asm_memory_output_to_local_under_pressure() {
    // Four memory outputs to locals (`=m`, aarch64 `=Q`) and four register
    // inputs: eight operands. Under a 2-register cap the operands spill to
    // sp-relative slots, and a memory output carries its destination address
    // as the operand. Reading a spilled place unshifted let a later operand
    // capture the block's own scratch, corrupting an output address: a wrong
    // store at -O0, a store through a bad pointer (SIGSEGV) at -O. The sibling
    // above covers register outputs; this covers the memory-output address.
    let src = r#"
        static int asm_store4(int a, int b, int c, int d) {
            int p = 0, q = 0, r = 0, s = 0;
        #if defined(__aarch64__)
            __asm__("str %w4, %0\n\t"
                    "str %w5, %1\n\t"
                    "str %w6, %2\n\t"
                    "str %w7, %3"
                    : "=Q"(p), "=Q"(q), "=Q"(r), "=Q"(s)
                    : "r"(a), "r"(b), "r"(c), "r"(d));
        #elif defined(__x86_64__)
            __asm__("movl %4, %0\n\t"
                    "movl %5, %1\n\t"
                    "movl %6, %2\n\t"
                    "movl %7, %3"
                    : "=m"(p), "=m"(q), "=m"(r), "=m"(s)
                    : "r"(a), "r"(b), "r"(c), "r"(d));
        #else
            p = a; q = b; r = c; s = d;
        #endif
            return p + q * 10 + r * 100 + s * 1000;
        }
        int main(void) {
            return asm_store4(6, 7, 8, 9) == 9876 ? 0 : 1;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        jit_exit(src, &["asm-mem-output-pressure"])
    });
    assert_eq!(
        result, 0,
        "inline-asm memory output captured a corrupt destination address under pressure"
    );
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 2, || {
        jit_exit_native_optimized(src, &["asm-mem-output-pressure-opt"])
    });
    assert_eq!(
        result, 0,
        "inline-asm memory output address read a corrupt place through the moved sp under -O"
    );
}

#[test]
fn division_with_spilled_dividend_under_pressure() {
    // On x86_64 the divmod lowering stages the dividend into the
    // destination register; when the allocator reuses the divisor's
    // register for the result and the dividend spills, that store
    // overwrites the divisor before IDIV reads it -- computing
    // `dividend / dividend`. With the integer bank capped to one
    // register per class the operands spill and the destination
    // reuses an operand register, reproducing the conflict.
    let src = r#"
        int main() {
            int s = 0;
            int i;
            for (i = 1; i <= 6; i++) {
                s = s + 100 / i;
            }
            return s; // 100+50+33+25+20+16 = 244
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["div-spill"])
    });
    assert_eq!(
        result, 244,
        "division lowering took the dividend register as the divisor under pressure"
    );
}

#[cfg(feature = "headers")]
#[test]
fn variadic_va_list_survives_spilled_operands_under_pressure() {
    // VaStart / VaArg / VaCopy each take their `va_list` pointer
    // operands -- and VaArg its result -- from the allocator. With
    // the integer bank capped to one register per class the cursor
    // pointer (`&ap`), the source / destination pointers (VaCopy),
    // the `&last` pointer (VaStart) and the VaArg result all land in
    // spill slots. The x86_64 emit previously required each to be a
    // register and bailed the whole function to an ICE otherwise.
    // The handlers must instead materialize a spilled operand into a
    // reserved scratch (r10 / r13, outside both pools) and store a
    // spilled result back to its slot. `sum` walks three ints twice
    // (once through the original list, once through a va_copy) and
    // returns 2 * (11 + 22 + 33) = 132.
    let src = r#"
        #include <stdarg.h>
        static int sum(int n, ...) {
            va_list ap;
            va_list bp;
            int total = 0;
            int i;
            va_start(ap, n);
            va_copy(bp, ap);
            for (i = 0; i < n; i++) {
                total = total + va_arg(ap, int);
            }
            for (i = 0; i < n; i++) {
                total = total + va_arg(bp, int);
            }
            va_end(ap);
            va_end(bp);
            return total;
        }
        int main() {
            return sum(3, 11, 22, 33); // 2 * 66 = 132
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["va-spill"])
    });
    assert_eq!(
        result, 132,
        "variadic emit bailed or miscompiled when va_list operands / result spilled under pressure"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn paramref_pointer_arg_survives_shared_register_packing() {
    // A `ParamRef` materializes its parameter from the incoming host
    // argument register. When the allocator packs several
    // sequentially-live parameters into one register -- each consumed
    // by an intervening store before the next is produced -- the
    // destination register it picks for an earlier parameter can be a
    // later parameter's incoming argument register. The earlier
    // `ParamRef`'s write then clobbers the later parameter's argument
    // value before it is read; on System V the fourth integer argument
    // is rcx, which the allocator readily reuses for earlier params.
    // This mirrors a real-world shape where two int parameters (`base`,
    // `n`) are stored, then a pointer parameter (`zAff`) is dereferenced,
    // and the corrupted `zAff` (a small integer) faulted on deref. The
    // first parameter is kept live so the allocator packs parameters
    // 1, 2 and 3 into the second integer register, which on System V
    // is rcx -- the incoming register of the fourth argument. The
    // non-elidable parameters must be read from their prologue home
    // cells, which survive the clobber, not from the live argument
    // register. The -O pipeline produces the packing on its own.
    // The trailing `while` loop over `zAff` is load-bearing: it is the
    // register pressure that drives the allocator to pack the three
    // stored parameters into the second integer register (rcx) instead
    // of leaving them in distinct registers. Without it the allocator
    // colors them apart and the entry parallel-copy batch -- which is
    // always correct -- handles the placement, hiding the per-inst bug.
    let src = r#"
        static int g[8];
        static int apply(int *keep, int base, int n, int *zAff) {
            g[5] = keep[0];
            g[0] = base;
            g[1] = n;
            if (zAff == 0) return -1;
            g[2] = keep[1];
            while (n > 0 && zAff[0] <= 64) { n--; base++; zAff++; }
            return base * 100 + n + keep[2];
        }
        int main() {
            int keep[3];
            int z[4];
            keep[0] = 11; keep[1] = 22; keep[2] = 33;
            z[0] = 100; z[1] = 100; z[2] = 100; z[3] = 0;
            // zAff[0]=100 > 64 so the loop never runs; the result is
            // base*100 + n + keep[2] = 5*100 + 1 + 33 = 534. A clobbered
            // `zAff` dereferences a small integer in the loop guard and
            // faults or yields nonsense.
            return apply(keep, 5, 1, z);
        }
    "#;
    let result = jit_exit_native_optimized(src, &["paramref-pack"]);
    assert_eq!(
        result, 534,
        "a pointer parameter was clobbered by an earlier ParamRef sharing its argument register"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn division_with_call_result_divisor_and_spilled_dst_under_pressure() {
    // The x86_64 divmod lowering must marshal a divisor that the
    // allocator placed in rax or rdx out of those registers before the
    // dividend setup overwrites them. The copy target was always
    // SCRATCH_R10; when the destination is itself a spill, rd resolves
    // to SCRATCH_R10 and the spilled dividend is staged there, so the
    // divisor copy and the dividend collide and the function bailed out
    // of the implemented subset. The divisor must
    // go to a second reserved scratch (r13) in that case.
    //
    // Reproducing the exact place triple (dividend Spill, divisor in the
    // rax result register, dst Spill) needs: a non-inlinable callee so
    // the divisor stays a live call result in rax; a loop-carried
    // (phi'd) quotient so the allocator spills the destination; and the
    // capped bank so the dividend spills too. 1000 / 3 six times is 1.
    let src = r#"
        long dv(long x) { if (x > 1000000) return x; return x + 1; }
        long g[8];
        int main() {
            g[0] = 1000; g[1] = 0; g[2] = 2; g[3] = 0;
            long acc = g[0];
            int i;
            for (i = 0; i < 6; i++) {
                long t = acc + g[1];
                acc = t / dv(g[2]);
            }
            return (int)(acc + g[3]); // 1000/3/3/3/3/3/3 = 1
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit_native_optimized(src, &["div-call-spill"])
    });
    assert_eq!(
        result, 1,
        "divmod lowering failed to marshal a call-result divisor away from a spilled dividend/dst"
    );
}

#[test]
fn multiply_by_immediate_with_spilled_result_under_pressure() {
    // `BinopI { op: Mul }` by a non-power-of-two constant. The x86_64
    // lowering must not depend on a free caller-saved scratch to
    // materialize the immediate: with the bank capped to one register
    // the product spills and no scratch is free, so the three-operand
    // `imul rd, rn, imm32` form is required. The earlier scratch path
    // bailed the whole function out of the implemented subset here.
    let src = r#"
        int main() {
            int s = 0;
            int i;
            for (i = 0; i < 6; i++) {
                s = s + i * 7;
            }
            return s; // 7 * (0+1+2+3+4+5) = 105
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["mul-imm-spill"])
    });
    assert_eq!(
        result, 105,
        "multiply by an immediate with a spilled result was not lowered under pressure"
    );
}

#[test]
fn and_with_low_32_bit_mask_lowers_without_scratch() {
    // `x & 0xffffffff` is a 32-bit zero-extension. The immediate does
    // not fit a signed i32 (the `and r64, imm32` form sign-extends, so
    // 0xffffffff would mask nothing), and the rcx-scratch fallback for a
    // 64-bit immediate bailed the whole function out of the implemented
    // subset when no caller-saved register was free under pressure. The
    // lowering must emit a 32-bit `mov rd, rn`, which clears the upper
    // half with no scratch. Capping the integer bank to one register
    // spills the masked result and removes any free scratch, reproducing
    // the bail (a real-world little-endian load-helper shape hits it at
    // -O on x86_64).
    let src = r#"
        unsigned long g[8];
        int main() {
            g[0] = 0x1122334455667788UL;
            g[1] = 0xaabbccddeeff0011UL;
            unsigned long s = 0;
            int i;
            for (i = 0; i < 2; i++) {
                s = s + (g[i] & 0xffffffffUL);
            }
            // 0x55667788 + 0xeeff0011 = 0x144657799
            return (int)(s & 0xffffffffUL); // 0x44657799
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["and-lo32-mask"])
    });
    assert_eq!(
        result, 0x4465_7799,
        "x & 0xffffffff was not lowered as a 32-bit zero-extension under pressure"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn long_lived_base_pointer_survives_shift_count_and_store_scratch() {
    // A base pointer kept live across many indexed loads while the body
    // also runs 64-bit rotations and stores under register pressure. On
    // x86_64 a shift reads its count from cl (rcx). When the destination
    // is a spill the shift's spilled count was materialized straight into
    // rcx through the rhs scratch -- before the shift arm's push / pop
    // could preserve a long-lived SSA value the allocator had parked in
    // rcx -- so the base pointer was overwritten by a shift count and the
    // next indexed load faulted. The shift now stages a spilled count
    // through r13 (reserved outside both allocator banks) instead of rcx,
    // so the rcx-preserving push / pop in the shift arm covers the move.
    // This is the BLAKE2b compress shape (a 16-word work vector plus the
    // `input` pointer, all live across an unrolled mixing round) reached
    // at -O once the rotate helper is inlined.
    let src = r#"
        static unsigned long rotr64(unsigned long x, unsigned long n) {
            return (x >> n) ^ (x << (64 - n));
        }
        unsigned long out[8];
        unsigned long in[16];
        static void mix(unsigned long *h, unsigned long *m) {
            unsigned long v0=h[0],v1=h[1],v2=h[2],v3=h[3];
            unsigned long v4=h[4],v5=h[5],v6=h[6],v7=h[7];
            unsigned long a=v0,b=v4,c=v0^v4,d=v0+v4;
            a += b + m[0];  d = rotr64(d ^ a, 32);
            c += d;         b = rotr64(b ^ c, 24);
            a += b + m[1];  d = rotr64(d ^ a, 16);
            c += d;         b = rotr64(b ^ c, 63);
            a += b + m[2];  d = rotr64(d ^ a, 32);
            c += d;         b = rotr64(b ^ c, 24);
            a += b + m[3];  d = rotr64(d ^ a, 16);
            c += d;         b = rotr64(b ^ c, 63);
            h[0] = a ^ v1; h[1] = b ^ v2; h[2] = c ^ v3; h[3] = d ^ v5;
            h[4] = a ^ m[4]; h[5] = b ^ m[5]; h[6] = c ^ m[6]; h[7] = d ^ m[7];
        }
        int main() {
            int i;
            for (i = 0; i < 8; i++) out[i] = 0x0101010101010101UL * (i + 1);
            for (i = 0; i < 16; i++) in[i] = 0xfedcba9876543210UL * (i + 3);
            mix(out, in);
            unsigned long acc = 0;
            for (i = 0; i < 8; i++) acc ^= out[i] + i;
            return (int)(acc & 0xffffffffUL);
        }
    "#;
    // The -O path inlines `rotr64`, which raises register pressure to the
    // level that forces the clobber; the interpreter and the unoptimised
    // path both compute the reference value.
    let expected = jit_exit(src, &["mix-ref"]);
    let optimized = jit_exit_native_optimized(src, &["mix-opt"]);
    assert_eq!(
        optimized, expected,
        "a long-lived base pointer was clobbered by a shift-count or store scratch under pressure"
    );
}

/// `always_inline` is a mandatory request -- one that cannot be honored is
/// diagnosed rather than declined -- so the inliner's size and frame
/// budgets do not apply to it, and the splice
/// relocates the callee's own slots into the caller's frame. Every
/// relocated slot must still address correctly past the single-instruction
/// and scaled-immediate reaches. The index comes from the parameter so the
/// buffer survives store forwarding; the frame stays under the guest main
/// thread's 8 MiB stack. Reach past the 24-bit immediate form is covered by
/// the encoder and image tests.
#[cfg(feature = "optimizer")]
#[test]
fn always_inline_frame_growth_runs_correctly() {
    const COPIES: usize = 20;
    let mut src = String::from(
        "static __attribute__((always_inline)) inline long helper(long n) {\n\
             char buf[300000];\n\
             long i = n & 0xffff;\n\
             buf[i] = (char)n;\n\
             if (n > 0) { buf[i + 1] = 2; } else { buf[i + 1] = 0; }\n\
             return (long)buf[i] + (long)buf[i + 1];\n\
         }\n\
         int main(void) {\n\
             long s = 0;\n",
    );
    for _ in 0..COPIES {
        src.push_str("    s += helper(1);\n");
    }
    src.push_str("    return (int)s;\n}\n");
    // helper(1) == 1 + 2.
    let want = (COPIES * 3) as i32;
    assert_eq!(
        jit_exit_native_optimized(&src, &["always-inline-frame"]),
        want,
        "an always_inline chain that grew the caller frame miscomputed"
    );
}

#[test]
fn large_stack_frame_is_page_probed() {
    // A function whose frame exceeds one 4 KiB page. On Win64 the
    // prologue must touch every page it allocates, in descending order,
    // so the OS guard-page mechanism commits the next page before the
    // frame reaches it; a single `sub rsp, bytes` that jumps past the
    // guard page faults on the first access into an uncommitted page.
    // System V Linux grows the stack on demand. The large local arrays
    // force a multi-page frame; the loops touch the high and low ends so
    // an unprobed frame faults on the first write. (Heavily-spilled -O
    // functions reach this frame size on their own -- a BLAKE2b compress
    // allocates tens of kilobytes after the rotate helper inlines.)
    let src = r#"
        int main() {
            volatile int a[3000];
            volatile int b[3000];
            int i;
            for (i = 0; i < 3000; i++) { a[i] = i; b[i] = 3000 - i; }
            long sum = 0;
            for (i = 0; i < 3000; i++) sum += a[i] + b[i];
            return (int)(sum % 100000); // 3000 * 3000 = 9000000 -> 0
        }
    "#;
    assert_eq!(
        jit_exit(src, &["large-frame"]),
        0,
        "a multi-page stack frame was not page-probed; the prologue skipped a guard page"
    );
    #[cfg(feature = "optimizer")]
    assert_eq!(
        jit_exit_native_optimized(src, &["large-frame-opt"]),
        0,
        "a multi-page stack frame was not page-probed under -O"
    );
}

#[test]
fn fp_diamond_phi_under_pressure() {
    // A double-valued local assigned on both arms of an if/else: the
    // slot merges two FP definitions at the join, so mem2reg promotes
    // it through an FP-classed `Phi { kind: F64 }`. The predecessor-exit
    // move runs over the FP register / spill file. Capping the FP bank
    // to one register forces the merged value across registers and spill
    // slots, exercising the spilled-FP-phi edge.
    let src = r#"
        double pick(int c, double a, double b) {
            double x;
            if (c) { x = a * 2.0; }
            else   { x = b + 1.0; }
            return x * 3.0;
        }
        int main() {
            // c=1: (2.5*2)*3 = 15.0 ; c=0: (4.0+1)*3 = 15.0
            double t = pick(1, 2.5, 99.0) + pick(0, 99.0, 4.0);
            return (int)t; // 15 + 15 = 30
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(8, 1, || {
        jit_exit(src, &["fp-diamond"])
    });
    assert_eq!(
        result, 30,
        "FP diamond phi miscomputed under FP register pressure"
    );
}

#[test]
fn fp_loop_carried_phi_under_pressure() {
    // A double accumulator carried across a loop back-edge: the slot's
    // reaching value at the head block merges the entry seed with the
    // body's update, so mem2reg promotes it through an FP-classed phi
    // whose operand on the back edge is the in-body sum. With the FP
    // bank capped to one register the accumulator and the per-iteration
    // operands compete for registers and spill, exercising the FP-phi
    // predecessor move on a back edge.
    let src = r#"
        int main() {
            double a[5];
            a[0] = 1.5; a[1] = 2.5; a[2] = 3.0; a[3] = 4.0; a[4] = 9.0;
            double sum = 0.0;
            int i;
            for (i = 0; i < 5; i++) {
                sum = sum + a[i];
            }
            return (int)sum; // 1.5+2.5+3+4+9 = 20
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(8, 1, || {
        jit_exit(src, &["fp-loop-acc"])
    });
    assert_eq!(
        result, 20,
        "FP loop-carried accumulator phi miscomputed under FP register pressure"
    );
}

#[test]
fn fp_store_f32_preserves_live_numerator() {
    // A single `float` numerator reused as the dividend of two
    // consecutive `float` stores: `1.0f` is computed once and divided
    // by two different denominators, each result stored to a `float`
    // lvalue. The aarch64 `float` store narrows the f64 result with
    // `fcvt Sd, Dn`; writing the S view zeroes the rest of the V
    // register per AAPCS64, so narrowing over a pooled d-register
    // would destroy the still-live numerator before the second store.
    // The narrow must land in a scratch register outside the allocator
    // pool (mirrors a real-world JPEG quantization-table build, where the
    // second `1 / (table[..] * a * a)` came out zero).
    let src = r#"
        int main() {
            float a[2];
            float b[2];
            float t[2];
            t[0] = 4.0f; t[1] = 8.0f;
            int k;
            for (k = 0; k < 2; ++k) {
                // The `1` is an int divided by a float: the dividend is an
                // IntToFp cast (scvtf) materialized once and reused for both
                // stores. The first store's narrow must not clobber it.
                a[k] = 1 / (t[k] * 2.0f);
                b[k] = 1 / (t[k] * 4.0f);
            }
            // a[0]=1/8=0.125, a[1]=1/16=0.0625, b[0]=1/16=0.0625, b[1]=1/32=0.03125
            // *10000: 1250 + 625 + 625 + 312 = 2812
            return (int)(a[0]*10000.0f) + (int)(a[1]*10000.0f)
                 + (int)(b[0]*10000.0f) + (int)(b[1]*10000.0f);
        }
    "#;
    assert_eq!(
        jit_exit(src, &["fp-f32-store-numerator"]),
        2812,
        "float store narrowing clobbered a live FP numerator"
    );
    #[cfg(feature = "optimizer")]
    assert_eq!(
        jit_exit_native_optimized(src, &["fp-f32-store-numerator-opt"]),
        2812,
        "float store narrowing clobbered a live FP numerator (-O)"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn fp_load_into_spill_preserves_live_operand_under_pressure() {
    // `a*b - c*d`: the first product is live in a pooled d-register
    // across the loads of the second multiply's operands. On aarch64 a
    // `float`/`double` load whose allocator destination is a spill slot
    // stages through a d-register before storing to the slot; staging
    // through d0 (inside the allocator's d0..d15 pool) overwrites the
    // still-live first product. The staging register must be a reserved
    // scratch (d16/d17) outside the pool. With the FP bank capped to one
    // register the second operand spills, reproducing the clobber (a
    // real-world complex-multiply butterfly `(a).r*(b).r - (a).i*(b).i`).
    let src = r#"
        float mul_sub(float a, float b, float c, float d) {
            return a * b - c * d;
        }
        int main() {
            // 10*3 - 2*4 = 30 - 8 = 22
            float r = mul_sub(10.0f, 3.0f, 2.0f, 4.0f);
            return (int)r;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["fp-load-spill-operand"])
    });
    assert_eq!(
        result, 22,
        "an FP load into a spill slot staged through a pooled d-register and clobbered a live operand"
    );
    let result_opt = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit_native_optimized(src, &["fp-load-spill-operand-opt"])
    });
    assert_eq!(
        result_opt, 22,
        "FP load-into-spill clobbered a live operand under pressure (-O)"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn mcpy_src_scratch_preserves_live_pointer_under_pressure() {
    // A zero-initialized local aggregate (`swc s = {0}`) lowers to an
    // `Inst::Mcpy` from a zero-filled `ImmData` blob. On x86_64 the Mcpy
    // emit materializes its destination base into SCRATCH_R10 and, when
    // the destination spilled (so its base already occupies r10), needs a
    // second scratch for the source base. rcx is in the LinuxX64
    // `caller_gprs` pool, so under raised register pressure the allocator
    // parks SSA values there; here it holds the `context` pointer (the
    // second parameter) that is live across the copy and threaded into a
    // later call argument. Using rcx as the source scratch overwrote that
    // pointer, so the callee saw the `ImmData` blob address instead.
    // The source scratch must be SCRATCH_R13, outside both pools. This is
    // a real-world JPEG-writer shape: the `context` passed to the
    // write-callback setup came out as the quant-table blob address, so
    // every JPEG byte was written to the wrong buffer.
    let src = r#"
        struct ctx { long *buf; int len; int cap; };
        typedef struct { void *func; void *context; unsigned char buf[64]; int used; } swc;
        struct ctx *g_seen;
        void start_cb(swc *s, void *f, void *c) { s->func = f; s->context = c; }
        int core(swc *s, int w, int h, int comp, int q) {
            g_seen = (struct ctx *)s->context;
            return w + h + comp + q;
        }
        int run(void *f, struct ctx *c, int w, int h, int comp, int q) {
            swc s = {0};
            start_cb(&s, f, c);
            return core(&s, w, h, comp, q);
        }
        int main() {
            struct ctx ctx;
            ctx.buf = 0; ctx.len = 0; ctx.cap = 0;
            g_seen = 0;
            run((void *)0x1234, &ctx, 8, 8, 3, 90);
            // 42 when the callee saw the real context pointer; a clobbered
            // context yields the blob address and a mismatch.
            return (g_seen == &ctx) ? 42 : 7;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 8, || {
        jit_exit(src, &["mcpy-src-scratch"])
    });
    assert_eq!(
        result, 42,
        "Mcpy source scratch clobbered a live pointer the allocator parked in rcx"
    );
    let result_opt = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(2, 8, || {
        jit_exit_native_optimized(src, &["mcpy-src-scratch-opt"])
    });
    assert_eq!(
        result_opt, 42,
        "Mcpy source scratch clobbered a live pointer parked in rcx (-O)"
    );
}

#[test]
fn fp_load_f64_into_spill_preserves_live_operand_under_pressure() {
    // Same shape as the f32 case but with `double`, exercising the
    // F64 (no-widen) branch of the spill-staging load.
    let src = r#"
        double mul_sub(double a, double b, double c, double d) {
            return a * b - c * d;
        }
        int main() {
            double r = mul_sub(10.0, 3.0, 2.0, 4.0); // 22
            return (int)r;
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["fp-load-f64-spill-operand"])
    });
    assert_eq!(
        result, 22,
        "an F64 load into a spill slot staged through a pooled d-register and clobbered a live operand"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn fp_inttofp_cast_into_spill_preserves_live_operand_under_pressure() {
    // `-PI * ((double)(i+1)/n + 0.5)`: the negated constant is live in
    // a pooled d-register while the `(double)(i+1)` and `(double)n`
    // IntToFp casts run. On aarch64 an `scvtf` whose allocator
    // destination is a spill slot stages through a d-register; staging
    // through d0 (inside the allocator's d0..d15 pool) overwrites the
    // negated constant before the final multiply. The staging register
    // must be a reserved scratch (d16) outside the pool. With the FP
    // bank capped to one register the second cast spills, reproducing
    // the clobber (a real-world twiddle-phase build
    // `-PI * ((double)(i+1)/nfft + .5)`).
    let src = r#"
        double g_phase[4];
        void build(int n) {
            int i;
            for (i = 0; i < n / 2; ++i) {
                g_phase[i] = -3.141592653589793 * ((double)(i + 1) / n + 0.5);
            }
        }
        int main() {
            build(8);
            // phase[2] = -PI * (3/8 + 0.5) = -PI * 0.875 = -2.74889...
            // *(-1000) truncated = 2748
            return (int)(g_phase[2] * -1000.0);
        }
    "#;
    let result = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit(src, &["fp-inttofp-spill-operand"])
    });
    assert_eq!(
        result, 2748,
        "an IntToFp cast into a spill slot staged through a pooled d-register and clobbered a live operand"
    );
    let result_opt = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(1, 1, || {
        jit_exit_native_optimized(src, &["fp-inttofp-spill-operand-opt"])
    });
    assert_eq!(
        result_opt, 2748,
        "IntToFp cast into spill clobbered a live operand under pressure (-O)"
    );
}

#[test]
fn float_struct_field_const_init() {
    // C99 6.7.9: a `float`-typed struct member initialized from a
    // floating constant stores the narrowed f32 pattern. Writing the
    // f64 pattern's low four bytes instead yields +0.0f for any
    // non-tiny value. Covers positional, designated, nested-struct,
    // and array-of-struct field writes (all route through
    // write_init_value).
    let src = r#"
        typedef struct { float r; float i; } cpx;
        typedef struct { cpx a; int n; } box;
        typedef struct { float v; } w;
        int main() {
            cpx p = {3.0f, 4.0f};
            cpx d = {.r = 1.0f, .i = 2.0f};
            box b = {{1.5f, 2.5f}, 7};
            w a[2] = {{6.0f}, {0.5f}};
            return (int)(p.r * 10 + p.i)        /* 34 */
                 + (int)(d.r * 10 + d.i)        /* 12 */
                 + (int)(b.a.r * 10 + b.a.i)    /* 17 */
                 + b.n                          /* 7  */
                 + (int)(a[0].v + a[1].v * 10); /* 11 */
            /* 34 + 12 + 17 + 7 + 11 = 81 */
        }
    "#;
    assert_eq!(jit_exit(src, &["fstruct-const"]), 81);
}

#[cfg(feature = "headers")]
#[test]
fn printf_through_libc_got() {
    // printf's libc address is dlsym'd at JIT time and patched into
    // the fake GOT region; the codegen's adrp+ldr+blr (aarch64) or
    // call qword [rip+disp32] (x86_64) reads through it.
    let src = r#"int main() { printf("%d\n", 42); return 0; }"#;
    assert_eq!(jit_exit(src, &["jit-printf"]), 0);
}

#[cfg(feature = "headers")]
#[test]
fn malloc_memset_memcmp_roundtrip() {
    let src = r#"
        int main() {
            int *a;
            int *b;
            a = malloc(16);
            b = malloc(16);
            memset(a, 7, 16);
            memset(b, 7, 16);
            if (memcmp(a, b, 16) == 0) {
                free(a);
                free(b);
                return 1;
            }
            return 0;
        }
    "#;
    assert_eq!(jit_exit(src, &["jit-malloc"]), 1);
}

// ---- Fixture parity. Same fixture set as `super::native_elf`'s
//      NATIVE_ELF_FIXTURES; if either backend drifts, the failure
//      pinpoints which loader path broke. ----

fn jit_fixture(name: &str) -> i32 {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push(name);
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    jit_exit(&src, &[name])
}

/// The zero-filled storage past `.data` is mapped, zeroed and addressed
/// under the JIT.
#[test]
fn zero_filled_static_storage_runs() {
    assert_eq!(jit_exit(super::zero_filled_storage_source(), &[]), 0);
}

/// The C runtime's `.CRT$X*` tables run under the JIT as in an image: the
/// C initializers, then the constructors, each in section-name order.
#[test]
fn crt_tables_run_in_section_name_order() {
    let src = "#pragma section(\".CRT$XCU\", read)\n\
               #pragma section(\".CRT$XIU\", read)\n\
               #pragma section(\".CRT$XCA\", read)\n\
               static int order;\n\
               static void c(void) { order = order * 10 + 2; }\n\
               static void c0(void) { order = order * 10 + 3; }\n\
               static int i(void) { order = order * 10 + 1; return 0; }\n\
               __declspec(allocate(\".CRT$XCU\")) void (*pc)(void) = c;\n\
               __declspec(allocate(\".CRT$XIU\")) int (*pi)(void) = i;\n\
               __declspec(allocate(\".CRT$XCA\")) void (*pc0)(void) = c0;\n\
               int main(void) { return order == 132 ? 0 : 1; }\n";
    assert_eq!(jit_exit(src, &["crt"]), 0);
}

#[cfg(all(feature = "assembler", feature = "linker"))]
#[test]
fn fixture_parity() {
    let table = super::fixture_tables::at_level(&parity(), false);
    let failures = super::parity_failures(&table, |name, expected| {
        let got = if *expected < 0 {
            let src = super::load_fixture(name);
            beside_others(&src, || jit_exit_in_child(&src, &[name], false))
        } else {
            exit_status(jit_fixture(name))
        };
        (got != *expected).then(|| format!("{name}: expected {expected}, got {got}"))
    });
    assert!(
        failures.is_empty(),
        "{} of {} JIT fixtures regressed:\n  {}",
        failures.len(),
        table.len(),
        failures.join("\n  ")
    );
}

/// Parity for the native optimizer (the pipeline that `--optimize`
/// turns on): every fixture in the same table must produce the same
/// exit code with the optimizer enabled as without. Catches lowering
/// regressions in the register-eligible Psh path, the prologue /
/// epilogue save shape, the cmp+branch fusion peephole, or any
/// per-arch helper (binop_with_pop, cmp_with_pop, etc).
#[cfg(all(feature = "assembler", feature = "linker", feature = "optimizer"))]
#[test]
fn fixture_parity_native_optimized() {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    let table = parity();
    let failures = super::parity_failures(&table, |name, expected| {
        let mut p = path.clone();
        p.push(name);
        let src =
            std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        // A program a signal ends ends its process: it runs in a child.
        let got = if *expected < 0 {
            beside_others(&src, || jit_exit_in_child(&src, &[name], true))
        } else {
            exit_status(jit_exit_native_optimized(&src, &[name]))
        };
        (got != *expected)
            .then(|| format!("{name} (native optimizer on): expected {expected}, got {got}"))
    });
    assert!(
        failures.is_empty(),
        "{} of {} JIT fixtures regressed under the native optimizer:\n  {}",
        failures.len(),
        table.len(),
        failures.join("\n  ")
    );
}

/// A call through a declaration whose asm label names a function the unit
/// defines reaches that function, at block scope and at file scope, in the
/// JIT and in a single ELF image. On Mach-O the label names the raw symbol,
/// not the function's underscored one, as with ld64.
#[test]
fn an_asm_label_naming_a_unit_function_binds_to_it() {
    let at = |decl_in_main: bool| {
        let decl = "ll other(ll, ll) __asm__(\"sv_ext\");\n";
        let (outer, inner) = if decl_in_main { ("", decl) } else { (decl, "") };
        alloc::format!(
            "typedef long long ll;\nll sv_ext(ll a, ll b) {{ return a * 7 - b; }}\n{outer}\
             int main(void) {{\n{inner}    return (int)other(2, 4) == 10 ? 0 : 1;\n}}\n"
        )
    };
    for src in [at(true), at(false)] {
        if !cfg!(target_os = "macos") {
            assert_eq!(jit_exit(&src, &[]), 0, "{src}");
        }
        #[cfg(feature = "native-emit")]
        for target in [crate::Target::LinuxAarch64, crate::Target::LinuxX64] {
            if !super::native_target_enabled(target) {
                continue;
            }
            let program =
                Compiler::with_options(super::with_prelude(&src), target, Default::default())
                    .compile()
                    .expect("compile");
            let image = crate::emit_native_with_options(&program, target, NativeOptions::default());
            assert!(image.is_ok(), "{target:?}: {:?}", image.err());
        }
    }
}

/// A declaration whose asm label names an internal definition of the unit
/// binds to it, as an assembler binds a reference within its file, and the
/// definition is kept though nothing else names it.
#[test]
fn an_asm_label_naming_an_internal_definition_keeps_it() {
    let src = "static int val __asm__(\"il_val\") = 40;\n\
               extern int ext __asm__(\"il_val\");\n\
               static int impl(void) __asm__(\"il_impl\");\n\
               static int impl(void) { return 2; }\n\
               extern int proto(void) __asm__(\"il_impl\");\n\
               int main(void) { return ext + proto() == 42 ? 0 : 1; }\n";
    if !cfg!(target_os = "macos") {
        assert_eq!(jit_exit(src, &[]), 0);
    }
    #[cfg(feature = "native-emit")]
    for target in [crate::Target::LinuxAarch64, crate::Target::LinuxX64] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let program = Compiler::with_options(super::with_prelude(src), target, Default::default())
            .compile()
            .expect("compile");
        for &optimize in super::optimization_levels() {
            let opts = NativeOptions {
                optimize,
                ..NativeOptions::default()
            };
            let image = crate::emit_native_with_options(&program, target, opts);
            assert!(image.is_ok(), "{target:?} -O={optimize}: {:?}", image.err());
        }
    }
}

/// On Mach-O the image defines ld64's `section$start$seg$sect` and
/// `section$end$seg$sect` for each `seg,sect` section the unit names, and
/// keeps the section's objects and functions contiguous between them.
#[cfg(target_os = "macos")]
#[test]
fn ld64_section_bounds_enclose_a_named_section() {
    let src = "__attribute__((used, section(\"__DATA,__mysect\"))) static int a = 1;\n\
               int gap = 5;\n\
               __attribute__((used, section(\"__DATA,__mysect\"))) static int b = 2;\n\
               extern int ds __asm(\"section$start$__DATA$__mysect\");\n\
               extern int de __asm(\"section$end$__DATA$__mysect\");\n\
               __attribute__((noinline, section(\"__TEXT,__mytext\"))) int f(void) { return 1; }\n\
               int h(void) { return gap; }\n\
               __attribute__((noinline, section(\"__TEXT,__mytext\"))) int g(void) { return 2; }\n\
               extern char ts __asm(\"section$start$__TEXT$__mytext\");\n\
               extern char te __asm(\"section$end$__TEXT$__mytext\");\n\
               int main(void) {\n\
                   if ((char *)&de - (char *)&ds != 8 || ds + (&ds)[1] != 3) return 1;\n\
                   char *lo = (char *)f < (char *)g ? (char *)f : (char *)g;\n\
                   char *hi = (char *)f < (char *)g ? (char *)g : (char *)f;\n\
                   if (lo != &ts || hi >= &te) return 2;\n\
                   return f() + g() + h() == 8 ? 0 : 3;\n\
               }\n";
    assert_eq!(jit_exit(src, &[]), 0);
}

/// A program that empties the environment runs in a process of its own, so
/// the test process keeps the `PATH` the system C driver it starts needs.
#[cfg(feature = "headers")]
#[test]
fn a_program_that_clears_the_environment_leaves_the_tests_theirs() {
    let path = std::env::var_os("PATH");
    assert_eq!(jit_fixture("clearenv_empties_the_environment.c"), 0);
    assert_eq!(std::env::var_os("PATH"), path);
}

/// A call, and a function's address, taken through a block-scope
/// declaration before a header binds the name to the library reach the
/// library's function: every declaration of the name denotes one function
/// (C17 6.2.2p2). The source has no prelude, so the binding comes later.
#[cfg(feature = "headers")]
#[test]
fn a_block_scope_declaration_reaches_a_binding_made_later() {
    let src = "static int called(void) { int atoi(const char *); return atoi(\"42\"); }\n\
               static int (*taken(void))(const char *) { int atoi(const char *); return atoi; }\n\
               #include <stdlib.h>\n\
               int main(void) { return called() == 42 && taken()(\"7\") == 7 ? 0 : 1; }\n";
    let program = Compiler::new(src.into()).compile().expect("compile");
    for opts in jit_options() {
        let got = jit_run_with_options(&program, &[], opts, &mut |_| {});
        assert_eq!(got.expect("run"), 0);
    }
}

/// [`BADC_FIXTURES`], at -O0 and -O.
#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn badc_fixtures() {
    for (name, expected) in BADC_FIXTURES {
        assert_eq!(jit_fixture(name), *expected, "{name} (-O0)");
        #[cfg(feature = "optimizer")]
        let src = super::load_fixture(name);
        #[cfg(feature = "optimizer")]
        assert_eq!(
            jit_exit_native_optimized(&src, &[name]),
            *expected,
            "{name} (-O)"
        );
    }
}

// ---- Standalone tests for fixtures that need argv setup the
//      parity harness can't provide. setenv / file_io are skipped:
//      they touch process-global state (env vars / cwd) and would
//      be flaky against parallel `cargo test` threads -- the
//      AOT-ELF suite covers them via per-test subprocesses. ----

#[cfg(feature = "headers")]
#[test]
fn original_c4_compiles_and_runs_hello_jit() {
    // c4.c reads its first user argv entry as the source file to
    // compile-and-run; we hand it the c4-subset self-host fixture
    // via JIT argv and expect the resulting c4-VM run to print
    // "Hello 123" and exit 0.
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("c4.c");
    let src = std::fs::read_to_string(&path).expect("read c4.c");
    let hello = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/c/c4_selfhost_hello.c"
    );
    let exit = jit_exit(&src, &["c4", hello]);
    assert_eq!(exit, 0, "c4 self-host JIT exited {exit}");
}

#[cfg(all(feature = "headers", feature = "optimizer"))]
#[test]
fn original_c4_compiles_and_runs_hello_jit_native_optimized() {
    // Same as above but with the native optimizer on. c4.c is the
    // most complex program in the fixture set; if anything in the
    // register-pool lowering or cmp+branch fusion breaks under
    // heavy code-emit load, this is the test that catches it first.
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("c4.c");
    let src = std::fs::read_to_string(&path).expect("read c4.c");
    let hello = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/c/c4_selfhost_hello.c"
    );
    let exit = jit_exit_native_optimized(&src, &["c4", hello]);
    assert_eq!(
        exit, 0,
        "c4 self-host JIT (native optimizer on) exited {exit}"
    );
}

#[cfg(feature = "optimizer")]
#[test]
fn const_time_des_round_wide_imm_native_optimized() {
    // A constant-time DES round-function shape,
    // tests/fixtures/c/const_time_des_round_wide_imm.c. At -O the
    // optimizer folds each `y = const ^ (x & mask)` line into a
    // `BinopI{Xor}` against a 32-bit constant outside i32 range; the
    // ~30 `y` temporaries are all live at once, saturating the
    // caller-saved registers so the wide-immediate Xor lowering finds
    // no free scratch and previously bailed with "op outside the
    // implemented subset" at ent_pc 113 on x86_64. The reserved r13
    // scratch closes that hole. The fixture self-folds its result into
    // one byte; 24 is the known answer (verified against the
    // non-optimized lowering, which agrees).
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("const_time_des_round_wide_imm.c");
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let opt = jit_exit_native_optimized(&src, &["round-O"]);
    assert_eq!(opt, 24, "DES round miscompiled at -O (wide-imm scratch)");
    let noopt = jit_exit(&src, &["round-noO"]);
    assert_eq!(noopt, 24, "DES round diverged between -O and default");
}

#[cfg(feature = "optimizer")]
#[test]
fn variable_shift_to_spill_under_pressure() {
    // A variable-count shift whose value-to-shift and result spill, and
    // whose destination can land in rcx (the shift-count register). The
    // x86_64 lowering previously bailed when rd was rcx and no
    // caller-saved scratch was free; it now stages through the reserved
    // r13 scratch. The eight live accumulators saturate the registers
    // so the shift's working register is contended.
    let src = r#"
        unsigned do_shifts(unsigned a, unsigned b, unsigned c, unsigned d,
                           unsigned e, unsigned f, unsigned g, unsigned h) {
            unsigned s = (b ^ 0xAC74D1D4u) & 31u;
            unsigned x0 = (a << s) >> s;
            unsigned x1 = c + d + e + f + g + h;
            return x0 + (x1 & 0u);
        }
        int main() {
            // (a << s) >> s with a's high bits clear is a.
            unsigned r = do_shifts(200u, 3u, 7u, 8u, 9u, 10u, 11u, 12u);
            return (int)(r & 0xffu); // 200
        }
    "#;
    let cap = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(3, 2, || {
        jit_exit(src, &["shift-spill-cap"])
    });
    assert_eq!(
        cap, 200,
        "variable shift miscompiled under register-pool cap"
    );
    let opt = jit_exit_native_optimized(src, &["shift-spill-O"]);
    assert_eq!(opt, 200, "variable shift miscompiled at -O");
}

#[test]
fn dead_strip_drops_unused_static_function() {
    // C99 6.2.2: an internal-linkage function that no reachable code or data
    // references is dropped before codegen. The entry, a called static, and
    // an external function all survive; only the unreferenced static is gone.
    use crate::Target;
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    let src = "static int never_called(int x){return x+100;}\n\
               static int helper(int x){return x*2;}\n\
               int used_export(int x){return x-1;}\n\
               int main(void){return helper(3);}";
    let program = Compiler::new(src.to_string())
        .compile()
        .expect("compile failed");
    let funcs =
        produce_ssa_funcs(&program, Target::host(), false, true).expect("produce_ssa_funcs");
    let names: Vec<&str> = funcs.iter().map(|f| f.name.as_str()).collect();
    assert!(names.contains(&"main"), "entry must survive: {names:?}");
    assert!(
        names.contains(&"helper"),
        "called static must survive: {names:?}"
    );
    assert!(
        names.contains(&"used_export"),
        "external fn must survive: {names:?}"
    );
    assert!(
        !names.contains(&"never_called"),
        "unused static must be dead-stripped: {names:?}"
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_template_leading_token_is_not_a_reference() {
    // A statement's leading token is a label, mnemonic or directive, so it
    // does not reference a same-named static; a name in operand position
    // does. `8:` covers the mnemonic that leads its statement behind a label.
    // The operand spells the static as the host's assembly does.
    use crate::Target;
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    let callee = if cfg!(target_vendor = "apple") {
        "_target"
    } else {
        "target"
    };
    let src = format!(
        "static int nop(int x){{return x+1;}}\n\
         static int target(int x){{return x+2;}}\n\
         void user(void){{__asm__ __volatile__(\"nop\\n8: nop\\ncall {callee}\\n\");}}\n\
         int main(void){{user();return 0;}}"
    );
    let program = Compiler::new(src).compile().expect("compile failed");
    let funcs =
        produce_ssa_funcs(&program, Target::host(), false, true).expect("produce_ssa_funcs");
    let names: Vec<&str> = funcs.iter().map(|f| f.name.as_str()).collect();
    assert!(
        !names.contains(&"nop"),
        "a leading mnemonic must not keep a same-named static: {names:?}"
    );
    assert!(
        names.contains(&"target"),
        "a name in operand position must keep its definition: {names:?}"
    );
}

// A pointer-to-extern-data initializer (`&extern_g`) must resolve to the
// symbol's runtime address under --jit, not be left NULL. `environ` is a
// libc data export reachable via dlsym in the host process. POSIX-only:
// the Windows resolver is best-effort and msvcrt's environ export is not
// uniform.
#[cfg(unix)]
#[test]
fn jit_resolves_pointer_to_extern_data() {
    let src = "extern char **environ;\n\
               char ***p = &environ;\n\
               int main(void) { return (*p == 0) ? 1 : 0; }\n";
    assert_eq!(jit_exit(src, &[]), 0);
}

/// `__dso_handle`, the Itanium C++ ABI's image handle, resolves under the JIT
/// as a native link defines it: the host executable's Mach-O header on
/// macOS, where `__cxa_atexit` takes it, the runtime's self-pointing object
/// on Linux.
#[cfg(unix)]
#[test]
fn jit_defines_dso_handle_as_a_native_link_does() {
    let src = "extern char __dso_handle;\n\
               void *slot = &__dso_handle;\n\
               #ifdef __APPLE__\n\
               int __cxa_atexit(void (*)(void *), void *, void *);\n\
               static void bye(void *p) { (void)p; }\n\
               #endif\n\
               int main(void) {\n\
                   if (slot != (void *)&__dso_handle) return 1;\n\
               #ifdef __APPLE__\n\
                   if (*(const unsigned *)slot != 0xfeedfacf) return 2;\n\
                   return __cxa_atexit(bye, 0, &__dso_handle);\n\
               #else\n\
                   return *(void **)slot != slot;\n\
               #endif\n\
               }\n";
    assert_eq!(jit_exit(src, &[]), 0);
}

// A `#pragma binding(data ...)` global read from code (not just a
// static initializer) must patch like the AOT path: the site loads
// the host cell's address from the fake GOT. Previously the
// UserExternDataRef sites were never patched and the read faulted.
#[cfg(unix)]
#[cfg(feature = "headers")]
#[test]
fn jit_reads_binding_data_global() {
    let src = "#include <unistd.h>\n\
               int main(void) {\n\
                   int n = 0;\n\
                   for (char **e = environ; *e; e++) n++;\n\
                   return n > 0 ? 0 : 1;\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect("compile");
    assert_eq!(
        jit_run(&program, &["jit-environ".to_string()]).expect("jit_run"),
        0
    );
}

/// A call to a function the unit declares, neither defines nor binds, and
/// the loaded C library exports takes that export through a veneer, as a
/// direct call and as a tail call; a native link takes it the same way.
#[test]
fn a_declared_c_library_function_runs_without_a_binding() {
    let program = Compiler::new(
        "int puts(const char *);\n\
         int abs(int);\n\
         static int tail(int x) { return abs(x); }\n\
         int main(void) { return puts(\"\") < 0 || tail(-3) != 3; }"
            .to_string(),
    )
    .compile()
    .expect("compile");
    assert_eq!(
        jit_run(&program, &["jit-unbound-call".to_string()]).expect("run"),
        0
    );
}

/// Mirror the linker: a call to a declared-but-undefined extern must
/// refuse to run instead of dispatching to whatever function sits at
/// the placeholder-colliding ent_pc.
#[test]
fn undefined_extern_call_is_a_link_error() {
    let program = Compiler::new(
        "int bar(int);\n\
         int helper(int x) { return x + 1; }\n\
         int main(void) { return bar(41); }"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let err = jit_run(&program, &["jit-undef-call".to_string()]).expect_err("must not run");
    let msg = err.to_string();
    assert!(msg.contains("undefined reference to `bar`"), "{msg}");
}

/// A function-pointer initializer naming an undefined function refuses to
/// run, as a call to one does, rather than branch through its placeholder.
/// A never-defined `static` function refuses to run (C99 6.9p3).
#[test]
fn undefined_static_function_is_a_link_error() {
    for src in [
        "static long g(void);\nint main(void) { return g() == 0; }",
        "static long g(void);\nstatic long (*dp)(void) = g;\nint main(void) { return dp != 0; }",
    ] {
        let program = Compiler::new(src.to_string()).compile().expect("compile");
        let err = jit_run(&program, &["jit-undef-static".to_string()]).expect_err("must not run");
        let msg = err.to_string();
        assert!(msg.contains("undefined reference to `g`"), "{src}: {msg}");
    }
}

#[test]
fn undefined_function_in_an_initializer_is_a_link_error() {
    let program = Compiler::new(
        "int svd(void);\n\
         int (*gsd)(void) = svd;\n\
         int helper(void) { return 3; }\n\
         int main(void) { return gsd(); }"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let err = jit_run(&program, &["jit-undef-slot".to_string()]).expect_err("must not run");
    let msg = err.to_string();
    assert!(msg.contains("undefined reference to `svd`"), "{msg}");
}

/// A weak name nothing defines is the null address, as a link resolves it:
/// its address in code and in a static initializer is 0 and the call it
/// guards is not made; `#pragma weak` declares one, a weak definition binds.
#[test]
fn an_undefined_weak_name_is_the_null_address() {
    let src = "extern int wv __attribute__((weak));\n\
               extern int wf(void) __attribute__((weak));\n\
               extern long pv;\n#pragma weak pv\n\
               int dv __attribute__((weak)) = 5;\n\
               int *pw = &wv;\nint (*fw)(void) = wf;\nlong *pp = &pv;\n\
               int main(void) {\n\
                 if (&wv || wf || &pv || pw || fw || pp) return 1;\n\
                 if (wf) return wf();\n\
                 return dv == 5 ? 0 : 2;\n\
               }\n";
    assert_eq!(jit_exit(src, &["weak-undef"]), 0);
    #[cfg(feature = "optimizer")]
    assert_eq!(jit_exit_native_optimized(src, &["weak-undef-opt"]), 0);
}

#[test]
fn undefined_extern_object_is_a_link_error() {
    let program = Compiler::new(
        "extern int missing_obj;\n\
         int main(void) { return missing_obj + 7; }"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let err = jit_run(&program, &["jit-undef-obj".to_string()]).expect_err("must not run");
    let msg = err.to_string();
    assert!(
        msg.contains("undefined reference to `missing_obj`"),
        "{msg}"
    );
}

/// [`super::ATEXIT_BY_ADDRESS`]: the JIT serves `atexit` by name.
#[cfg(feature = "headers")]
#[test]
fn atexit_is_a_function_under_the_jit() {
    assert_eq!(jit_exit(super::ATEXIT_BY_ADDRESS, &[]), 0);
}

/// C99 7.20.4.3p2: `exit` runs the registered atexit handlers, and the
/// program ends with the status `exit` was given. The JIT intercepts both
/// `atexit` and `exit`, so the handler chain drains before the run returns
/// the status to the runner.
#[cfg(feature = "headers")]
#[test]
fn atexit_handlers_run_on_libc_exit() {
    let marker = std::env::temp_dir().join(format!("badc_jit_exit_{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let src = format!(
        "#include <stdio.h>\n\
         #include <stdlib.h>\n\
         static void h(void) {{\n\
             FILE *f = fopen(\"{}\", \"w\");\n\
             if (f) {{ fputs(\"ran\", f); fclose(f); }}\n\
         }}\n\
         int main(void) {{ atexit(h); exit(42); }}\n",
        marker.display().to_string().replace('\\', "/")
    );
    let program = Compiler::new(src).compile().expect("compile");
    assert_eq!(
        jit_run(&program, &["jit-exit".to_string()]).expect("jit_run"),
        42
    );
    let contents = std::fs::read_to_string(&marker).expect("atexit handler must write the marker");
    let _ = std::fs::remove_file(&marker);
    assert_eq!(contents, "ran");
}

/// A file-scope address constant cast to a pointer-width integer slot is a
/// link-time relocation, not a compile-time integer (C99 6.6 / 6.3.2.3):
/// an object address, a bare array name, a `&arr[i]` element designator, and
/// a function name must each resolve to the same value the runtime `&` /
/// array decay yields.
#[test]
fn addr_constant_cast_to_integer_slot() {
    let src = "typedef __UINTPTR_TYPE__ uptr;\n\
               static int obj;\n\
               static int arr[4];\n\
               static int callee(void) { return 7; }\n\
               uptr p_obj = (uptr)&obj;\n\
               uptr p_arr = (uptr)arr;\n\
               uptr p_elt = (uptr)&arr[2];\n\
               uptr p_fn = (uptr)callee;\n\
               int main(void) {\n\
                   if (p_obj != (uptr)&obj) return 1;\n\
                   if (p_arr != (uptr)arr) return 2;\n\
                   if (p_elt != (uptr)&arr[2]) return 3;\n\
                   if (p_fn != (uptr)callee) return 4;\n\
                   return 0;\n\
               }\n";
    assert_eq!(jit_exit(src, &["jit-addr-const"]), 0);
}

/// A string literal is a static-storage array whose address is a link-time
/// constant (C99 6.4.5p6 / 6.6p9), so `&"..."` and `&"..."[i]` are valid
/// static initializers. Each must resolve to the string's runtime address
/// with its bytes intact -- as a struct member (via a constant `?:`), as an
/// array element, and cast to a pointer-width integer.
#[test]
fn addr_of_string_literal_static_init() {
    let src = "typedef __UINTPTR_TYPE__ uptr;\n\
               struct e { int a; uptr d; };\n\
               static struct e t = { 5, (0 ? 0 : (uptr)&\"example\") };\n\
               static const char *arr[] = { &\"abc\"[1], \"xy\" };\n\
               static int eq(const char *a, const char *b) {\n\
                   while (*a && *a == *b) { a++; b++; }\n\
                   return *a == *b;\n\
               }\n\
               int main(void) {\n\
                   if (t.a != 5) return 1;\n\
                   if (!eq((const char *)t.d, \"example\")) return 2;\n\
                   if (!eq(arr[0], \"bc\")) return 3;\n\
                   if (!eq(arr[1], \"xy\")) return 4;\n\
                   return 0;\n\
               }\n";
    assert_eq!(jit_exit(src, &["jit-addr-str"]), 0);
}

/// A label may carry an attribute-specifier (C23 6.9 / GNU:
/// `L: __attribute__((unused)) stmt;`). The attribute appertains to the
/// label and must be discarded without disturbing the labeled statement,
/// which still runs when reached by fallthrough or `goto`.
#[test]
fn attribute_specifier_on_label() {
    let src = "int main(void) {\n\
                   int x = 0;\n\
                   goto skip;\n\
                   x = 100;\n\
               skip: __attribute__((__unused__)) x += 7;\n\
               done: __attribute__((unused)) __attribute__((cold)) x += 35;\n\
                   return x;\n\
               }\n";
    assert_eq!(jit_exit(src, &["jit-label-attr"]), 42);
}

/// C99 6.7.8p6: a designator list may chain a `[i]` / `.sub` step onto a
/// `.member` designator (`.extent[0] = { ... }`), including when the member
/// lives in an anonymous struct nested in an anonymous union. Each addressed
/// sub-object must receive its value.
#[test]
fn member_then_index_designator_in_anon_group() {
    let src = "struct ext { int first; unsigned count; };\n\
               struct map { union { struct { struct ext extent[4]; unsigned nr; }; \
                                     struct { void *f; void *r; }; }; };\n\
               static struct map m = { { .extent[0] = { .first = 7, .count = 4294967295U }, \
                                         .nr = 1, }, };\n\
               int main(void) {\n\
                   if (m.extent[0].first != 7) return 1;\n\
                   if (m.extent[0].count != 4294967295U) return 2;\n\
                   if (m.nr != 1) return 3;\n\
                   return 0;\n\
               }\n";
    assert_eq!(jit_exit(src, &["jit-desig-chain"]), 0);
}

/// C99 6.5.2.5: an array-of-struct member may take compound-literal
/// elements (`.hook = { (struct call){...}, (struct call){...} }`), the same
/// as a top-level array of struct. Each element's fields land at its stride,
/// and an omitted field zero-fills.
#[test]
fn struct_array_member_compound_literal_elements() {
    let src = "struct call { int key; int tramp; };\n\
               struct table { struct call hook[2]; int n; };\n\
               static struct table t = { .hook = { (struct call){ .key = 11, .tramp = 22 }, \
                                                   (struct call){ .key = 33 } }, .n = 5 };\n\
               int main(void) {\n\
                   if (t.hook[0].key != 11) return 1;\n\
                   if (t.hook[0].tramp != 22) return 2;\n\
                   if (t.hook[1].key != 33) return 3;\n\
                   if (t.hook[1].tramp != 0) return 4;\n\
                   if (t.n != 5) return 5;\n\
                   return 0;\n\
               }\n";
    assert_eq!(jit_exit(src, &["jit-cl-array-member"]), 0);
}

/// Under `-O` a non-constant `__builtin_constant_p` operand is evaluated
/// late: after inlining and constant propagation a parameter fed a literal
/// answers 1, while a runtime value still answers 0. Without `-O` the
/// early conservative 0 stands. Locks the deferred `Intrinsic::ConstantP`
/// resolution through the whole pipeline: walker -> inliner substitution
/// -> constant fold -> the branch-fold fixed point's resolve-to-0.
#[test]
fn constant_p_defers_to_post_inline_fold() {
    let src = "static inline int is_const(int x) { return __builtin_constant_p(x); }\n\
               static inline int is_const2(int x) { return is_const(x); }\n\
               static inline int arith_const(int x) { return __builtin_constant_p(x + 1); }\n\
               int main(void) {\n\
                   volatile int rt = 5;\n\
                   int lit = __builtin_constant_p(3);\n\
                   int run = __builtin_constant_p(rt);\n\
                   int se = 1;\n\
                   int sideeff = __builtin_constant_p(se++);\n\
                   int local = 7;\n\
                   return is_const(9) | (arith_const(9) << 1) | (is_const2(9) << 2)\n\
                        | (__builtin_constant_p(local) << 3) | (lit << 4) | (run << 5)\n\
                        | (sideeff << 6) | ((se == 1) << 7) | (is_const(rt) << 8);\n\
               }\n";
    // Unoptimized: only the literal answers 1; the operand of the
    // side-effecting form is never evaluated (se stays 1).
    assert_eq!(jit_exit(src, &["jit-constp-O0"]), (1 << 4) | (1 << 7));
    // Optimized: the inlined parameters and the propagated local fold
    // to 1; runtime and side-effecting operands stay 0 and unevaluated.
    #[cfg(feature = "optimizer")]
    assert_eq!(
        jit_exit_native_optimized(src, &["jit-constp-O"]),
        1 | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 7)
    );
}

/// An indirect call whose target no register can hold -- the marshal
/// writes x0..x7 and x16 / x17, `-ffixed-` keeps the others -- stages the
/// target in a cell above its stack arguments and still reaches the
/// callee with every argument in place, at -O0 and -O.
/// `perf_codegen::a64_indirect_call_without_a_free_register_stages_its_target`
/// pins the staged shape.
#[cfg(target_arch = "aarch64")]
#[test]
fn staged_indirect_call_target_reaches_its_callee() {
    const NAME: &str = "indirect_call_staged_target.c";
    let program = Compiler::new(super::with_prelude(&super::load_fixture(NAME)))
        .compile()
        .expect("compile failed");
    let fixed_regs = super::fixture_fixed_regs(NAME, crate::Target::host());
    for opts in jit_options() {
        let optimize = opts.optimize;
        let opts = NativeOptions { fixed_regs, ..opts };
        let exit = jit_run_with_options(&program, &[], opts, &mut |_| {})
            .expect("jit_run_with_options failed");
        assert_eq!(
            exit, 0,
            "optimize {optimize}: the staged call returned {exit}"
        );
    }
}

/// An address constant below its object -- `buf - 1` for one-based
/// indexing, which compilers accept as a relocation -- names a target
/// before the data image's start when the object sits near it; the
/// relocation wraps as the image writers apply it.
#[test]
fn an_address_constant_below_its_object_relocates() {
    let src = "static char buf[4] = \"abc\";\n\
               static char *one_based = buf - 4096;\n\
               int main(void) { return one_based + 4097 == buf + 1 ? 0 : 1; }\n";
    assert_eq!(jit_exit(src, &[]), 0);
}

/// A program whose static storage this process cannot hold, or that lies
/// past the reach of the code addressing it, is refused with a limit. The
/// interpreter and the JIT materialized the zero-filled storage with an
/// allocation whose failure ended the process, and the JIT reported 64 GiB
/// of it as an internal error at the fixup that could not reach.
#[test]
fn static_storage_past_what_a_run_can_hold_is_a_limit() {
    let front = crate::CompileOptions::default();
    let program = |src: &str| {
        Compiler::with_options(src.into(), crate::Target::host(), front.clone())
            .compile()
            .expect("compiles")
    };
    let huge = "static char big[0x400000000000];\nint main(void) { return big[5]; }\n";
    // A host that hands out the address space runs the program instead.
    match crate::Vm::new(program(huge)).run() {
        Err(refused) => assert!(format!("{refused}").contains("static storage"), "{refused}"),
        Ok(status) => assert_eq!(status, 0),
    }
    for src in [
        huge,
        "int main(void) { static char b[1LL << 36]; b[1LL << 35] = 3; return b[1LL << 35] - 3; }\n",
    ] {
        let refused = crate::jit_run(&program(src), &[]).expect_err("ran");
        let text = format!("{refused}");
        assert!(
            text.contains("static storage") && text.contains("[B4002]"),
            "{text}"
        );
    }
    // An object nothing reads takes no storage in the JIT's image.
    let dead = "extern char a[0x7fffffffffff];\nint main(void) { return sizeof a == 0; }\n";
    assert_eq!(crate::jit_run(&program(dead), &[]).expect("runs"), 0);
}

/// A load that fails leaves the thread as it was. On macOS the write mode
/// of the `MAP_JIT` regions is the thread's ("Porting Just-In-Time
/// Compilers to Apple Silicon", `pthread_jit_write_protect_np`): a load
/// that ended after its units were mapped left it on, and a call into a
/// module already loaded on the thread faulted.
#[test]
fn a_failed_load_leaves_the_loaded_modules_callable() {
    let load = |src: &str| {
        let front = crate::CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.into(), crate::Target::host(), front)
            .compile()
            .expect("compiles");
        crate::jit_load(&program, NativeOptions::default(), &mut |_| {})
    };
    let module = load("int add(int a, int b) { return a + b; }").expect("loads");
    let add: extern "C" fn(i32, i32) -> i32 =
        unsafe { core::mem::transmute(module.symbol("add").expect("add")) };
    assert_eq!(add(2, 3), 5);
    crate::badc_backend::FAIL_ONCE_PLACED.with(|f| f.set(true));
    let failed = load("int one(void) { return 1; }");
    assert!(failed.is_err(), "the load was to fail once placed");
    assert_eq!(add(2, 3), 5);
}

/// A program loaded without running `main` -- it has none -- exposes each
/// function and object it defines with external linkage: its constructor
/// ran before `jit_load` returned, a call through a returned address reads
/// an object the host wrote through another, an internal name is not
/// listed, and dropping the module runs its destructor.
#[cfg(feature = "linker")]
#[test]
fn a_loaded_program_exposes_its_external_definitions() {
    const SRC: &str = "int bias; int *seen;\n\
        static int hidden(int x) { return x; }\n\
        int add(int a, int b) { return hidden(a) + b + bias; }\n\
        __attribute__((constructor)) static void start(void) { bias = 100; }\n\
        __attribute__((destructor)) static void stop(void) { if (seen) *seen = 7; }\n";
    for &optimize in super::optimization_levels() {
        let front = crate::CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(SRC.into(), crate::Target::host(), front)
            .compile()
            .expect("compiles");
        let options = NativeOptions {
            optimize,
            ..NativeOptions::default()
        };
        let module = crate::jit_load(&program, options, &mut |_| {}).expect("loads");
        let names: Vec<&str> = module.symbols().map(|(n, _)| n).collect();
        assert!(
            names.contains(&"add") && names.contains(&"bias"),
            "{names:?}"
        );
        assert!(module.symbol("hidden").is_none(), "{names:?}");
        assert!(!module.code().is_empty());
        let add: extern "C" fn(i32, i32) -> i32 =
            unsafe { core::mem::transmute(module.symbol("add").expect("add")) };
        assert_eq!(add(2, 3), 105, "the constructor set `bias`");
        let bias = module.symbol("bias").expect("bias") as *mut i32;
        unsafe { bias.write(1) };
        assert_eq!(add(2, 3), 6);
        let mut seen = 0i32;
        let slot = module.symbol("seen").expect("seen") as *mut *mut i32;
        unsafe { slot.write(&mut seen) };
        drop(module);
        assert_eq!(seen, 7, "dropping the module ran the destructor");
    }
}

/// `__builtin_exp10` and `__builtin_exp10f` raise 10 to the operand through
/// `pow` and `powf`, and the `float` forms of the C99 math functions (7.12)
/// call the host library under their `__builtin_` spellings.
#[test]
fn exp10_and_float_math_builtins_call_the_library() {
    let src = "int main(void) {\n\
                   volatile double d = 2.0;\n\
                   volatile float f = 3.0f, z = 0.0f, eight = 8.0f, v = 2.75f;\n\
                   float ip = 0.0f;\n\
                   if (__builtin_exp10(d) != 100.0) return 1;\n\
                   if (__builtin_exp10f(f) != 1000.0f) return 2;\n\
                   if (__builtin_coshf(z) != 1.0f || __builtin_sinhf(z) != 0.0f) return 3;\n\
                   if (__builtin_tanhf(z) != 0.0f || __builtin_log2f(eight) != 3.0f) return 4;\n\
                   if (__builtin_modff(v, &ip) != 0.75f || ip != 2.0f) return 5;\n\
                   if (__builtin_lrintf(v) != 3 || __builtin_llrintf(v) != 3) return 6;\n\
                   if (__builtin_lroundf(v) != 3 || __builtin_llroundf(v) != 3) return 7;\n\
                   return 0;\n\
               }\n";
    assert_eq!(jit_exit(src, &[]), 0);
}
