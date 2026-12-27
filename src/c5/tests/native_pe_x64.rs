//! End-to-end Windows/x86_64 PE tests.
//!
//! Compile a c5 program to a PE32+ binary, drop it in `tmp`, and
//! execute it. Three host paths run the same surface:
//!
//! * On `windows-x86_64` the binary runs natively via
//!   `image_command(path.exe)`.
//! * On `macos` and `linux-x86_64` the binary runs through WINE,
//!   *but only when `BADC_RUN_WINE=1` is set in the environment*.
//!   The default `cargo test` skips the wine lane so a routine
//!   developer-laptop run doesn't shell out to wine for every PE
//!   fixture. CI sets `BADC_RUN_WINE=1` on the wine-installed
//!   `ubuntu-latest` job (the `linux-x86_64` -> wine -> PE lane is
//!   a cross-check against the native `windows-latest` runner --
//!   both should accept the same PE).
//!
//! Other host triples compile this module out; the linux-x86_64
//! ELF backend is exercised separately by [`super::native_elf_x64`].

#![cfg(any(
    target_os = "macos",
    all(target_os = "windows", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
))]

use std::io::Write;
use std::path::Path;
#[cfg(any(not(target_os = "windows"), feature = "assembler"))]
use std::path::PathBuf;

#[cfg(feature = "assembler")]
use super::fixture_tables::{BADC_FIXTURES, NATIVE_PE_X64_FIXTURES, at_level};
use crate::{Compiler, NativeOptions, Target};

/// On Windows we run the binary directly; on macOS / Linux we go
/// through WINE if the environment opts in via `BADC_RUN_WINE`.
/// Returns `None` when wine execution isn't enabled (so the test
/// skips gracefully instead of panicking) or when the binary
/// isn't on disk.
fn run_pe(path: &Path, args: &[&str]) -> Option<std::io::Result<std::process::Output>> {
    #[cfg(target_os = "windows")]
    {
        Some(super::image_command(path).args(args).output())
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        if !wine_enabled() {
            return None;
        }
        let wine = wine_binary()?;
        Some(super::image_command(&wine).arg(path).args(args).output())
    }
}

/// True iff the user explicitly opted in to running PE binaries
/// through WINE for this `cargo test` invocation. Off by default
/// so a casual `cargo test` on a wine-installed laptop doesn't
/// silently shell out to wine for half the suite.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn wine_enabled() -> bool {
    matches!(std::env::var("BADC_RUN_WINE"), Ok(v) if !v.is_empty() && v != "0")
}

/// Path resolution for `wine`. Homebrew puts it at
/// `/opt/homebrew/bin/wine` on Apple Silicon and
/// `/usr/local/bin/wine` on Intel macOS; the Ubuntu wine package
/// puts it at `/usr/bin/wine`. PATH is the final fallback.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn wine_binary() -> Option<PathBuf> {
    for candidate in [
        "/opt/homebrew/bin/wine",
        "/usr/local/bin/wine",
        "/usr/bin/wine",
    ] {
        let p = PathBuf::from(candidate);
        if p.exists() {
            return Some(p);
        }
    }
    std::process::Command::new("which")
        .arg("wine")
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if s.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(s))
                }
            } else {
                None
            }
        })
}

/// True when this host can actually execute the produced PE
/// binary. On Windows the answer is always yes; on macOS / Linux
/// it depends on whether `BADC_RUN_WINE` is set *and* WINE is
/// installed.
#[cfg(feature = "assembler")]
fn host_can_run_pe() -> bool {
    #[cfg(target_os = "windows")]
    {
        true
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        wine_enabled() && wine_binary().is_some()
    }
}

// Single-unit runtime links compile the on-demand Windows compiler runtime,
// including file-scope assembly in compiler_rt.c. Multi-unit links use
// runtime.c alone and can still test the image without the assembler.
#[cfg(feature = "assembler")]
#[derive(Debug)]
#[allow(dead_code)]
enum RunOutcome {
    Exit(i32),
    Signal(i32),
    BuildError(String),
    /// Host can't execute PE binaries (macOS without WINE); the
    /// test should be treated as a no-op rather than a failure.
    HostCannotRun,
}

#[cfg(feature = "assembler")]
impl RunOutcome {
    fn matches(&self, expected: i32) -> bool {
        matches!(self, RunOutcome::Exit(c) if *c == expected)
    }
}

#[cfg(feature = "assembler")]
fn build_and_run(src: &str, stem: &str, args: &[&str]) -> RunOutcome {
    build_and_run_with_options(src, stem, args, NativeOptions::default())
}

/// Compile and link `src` as a Windows x64 executable at a temporary path.
#[cfg(feature = "assembler")]
fn build_pe(src: &str, stem: &str, opts: NativeOptions) -> Result<std::path::PathBuf, String> {
    // Compile with the same target the codegen will lower for, so
    // the per-target header (`headers/badc-windows-x64.h`) is the
    // one whose `#pragma dylib` / `#pragma binding` directives end
    // up on `program.dylibs` and whose `#define __BADC_WINDOWS__` reaches
    // any conditional source.
    // Compile as a relocatable TU (no entry-point synthesis), matching
    // the CLI's user-source path, so `environ` stays an extern
    // reference resolved by the runtime rather than a tentative def
    // that collides with `runtime.c` at link time.
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::with_options(super::with_prelude(src), Target::WindowsX64, copts)
        .compile()
        .map_err(|e| format!("compile: {e}"))?;
    let bytes = super::link_executable_with_runtime(&program, Target::WindowsX64, opts)
        .map_err(|e| format!("emit_native: {e}"))?;
    let path = super::unique_temp_path("badc-pe64-test", stem, ".exe");
    let mut f = std::fs::File::create(&path).expect("create temp file");
    f.write_all(&bytes).expect("write temp file");
    f.sync_all().expect("sync temp file");
    Ok(path)
}

#[cfg(feature = "assembler")]
fn build_and_run_with_options(
    src: &str,
    stem: &str,
    args: &[&str],
    opts: NativeOptions,
) -> RunOutcome {
    let path = match build_pe(src, stem, opts) {
        Ok(p) => p,
        Err(e) => return RunOutcome::BuildError(e),
    };
    let output = match run_pe(&path, args) {
        Some(r) => r,
        None => {
            let _ = std::fs::remove_file(&path);
            return RunOutcome::HostCannotRun;
        }
    };
    let _ = std::fs::remove_file(&path);
    match output {
        Ok(o) => {
            if let Some(code) = o.status.code() {
                RunOutcome::Exit(code)
            } else {
                #[cfg(unix)]
                {
                    use std::os::unix::process::ExitStatusExt;
                    RunOutcome::Signal(o.status.signal().unwrap_or(0))
                }
                #[cfg(not(unix))]
                {
                    RunOutcome::Signal(0)
                }
            }
        }
        Err(e) => panic!("could not exec PE binary: {e}"),
    }
}

/// Runs the build-and-run path, asserting on the expected exit
/// code. Skips silently when the host can't execute PE binaries
/// (macOS without WINE).
#[cfg(feature = "assembler")]
fn assert_exit(src: &str, stem: &str, args: &[&str], expected: i32) {
    match build_and_run(src, stem, args) {
        RunOutcome::Exit(c) => {
            assert_eq!(c, expected, "{stem}: exit {c} != expected {expected}");
        }
        RunOutcome::Signal(s) => panic!("{stem}: exited via signal {s}"),
        RunOutcome::BuildError(e) => panic!("{stem}: {e}"),
        RunOutcome::HostCannotRun => eprintln!("skip {stem}: no PE runner on this host"),
    }
}

// ---------------- smoke tests ----------------

#[cfg(feature = "assembler")]
#[test]
fn return_zero() {
    assert_exit("int main() { return 0; }", "ret0", &[], 0);
}

/// The zero-filled thread-local storage past the template is the TLS
/// directory's `SizeOfZeroFill`.
#[cfg(feature = "assembler")]
#[test]
fn zero_filled_thread_local_storage_runs() {
    assert_exit(
        super::zero_filled_thread_local_source(),
        "zero_filled_tls",
        &[],
        0,
    );
}

#[cfg(feature = "assembler")]
#[test]
fn string_literal_store_faults() {
    // The literal lives in `.rdata`; the store hits a page mapped
    // without write access and dies with STATUS_ACCESS_VIOLATION.
    // Windows-native only: WINE's crash handling blocks in winedbg
    // instead of terminating the process, hanging the runner.
    #[cfg(target_os = "windows")]
    {
        let src = "int main(void) { char *p = \"immutable\"; p[0] = 'X'; return 0; }";
        match build_and_run(src, "lit_store", &[]) {
            RunOutcome::Exit(0) => panic!("store through a string literal must not exit 0"),
            RunOutcome::Exit(_) | RunOutcome::Signal(_) => {}
            RunOutcome::BuildError(e) => panic!("lit_store: {e}"),
            RunOutcome::HostCannotRun => eprintln!("skip lit_store: no PE runner on this host"),
        }
    }
    // The pointer read crosses from the writable `.data` slot into
    // `.rdata`; the loader's base relocation of the slot must land on
    // the literal.
    assert_exit(
        "const char *const cp = \"readback\"; \
         int main(void) { return cp[0] == 'r' ? 0 : 1; }",
        "lit_readback",
        &[],
        0,
    );
}

/// C17 7.21.3p7: stderr is not fully buffered, so what a program wrote to
/// it survives the program's fault, as under the UCRT. msvcrt.dll buffers a
/// stderr that is not a console unless the startup code says otherwise.
/// Windows-native only, as `string_literal_store_faults`.
#[cfg(feature = "assembler")]
#[test]
fn stderr_written_before_a_fault_reaches_the_pipe() {
    #[cfg(target_os = "windows")]
    {
        let src = "#include <stdio.h>\n\
                   int main(int argc, char **argv) {\n\
                       (void)argv;\n\
                       fputs(\"before the fault\\n\", stderr);\n\
                       return *(volatile int *)(argc - 1);\n\
                   }\n";
        let path = build_pe(src, "stderr_fault", NativeOptions::default()).expect("build");
        let o = run_pe(&path, &[]).expect("PE runner").expect("run");
        let _ = std::fs::remove_file(&path);
        assert!(!o.status.success(), "{o:?}");
        assert_eq!(
            String::from_utf8_lossy(&o.stderr),
            "before the fault\r\n",
            "{o:?}"
        );
    }
}

#[cfg(feature = "assembler")]
#[test]
fn return_42() {
    assert_exit("int main() { return 42; }", "ret42", &[], 42);
}

#[cfg(feature = "assembler")]
#[test]
fn return_257_round_trips() {
    // Windows surfaces the full 32-bit DWORD that ExitProcess was
    // handed; WINE bridges it back through the host's POSIX exit
    // convention, which truncates to 8 bits (257 % 256 == 1). The
    // test accepts either, since both are correct on their host.
    let outcome = build_and_run("int main() { return 257; }", "ret257", &[]);
    match outcome {
        RunOutcome::Exit(c) => {
            assert!(
                c == 257 || c == 1,
                "expected 257 (Windows) or 1 (WINE-truncated), got {c}"
            );
        }
        RunOutcome::HostCannotRun => eprintln!("skip ret257: no PE runner on this host"),
        other => panic!("ret257: {other:?}"),
    }
}

#[cfg(feature = "assembler")]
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
    assert_exit(src, "locals", &[], 42);
}

#[cfg(feature = "assembler")]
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
    assert_exit(src, "while", &[], 45);
}

#[cfg(feature = "assembler")]
#[test]
fn function_call_returns_value() {
    let src = r#"
        int square(int n) { return n * n; }
        int main() { return square(6) + square(2); }
    "#;
    assert_exit(src, "fncall", &[], 40);
}

#[cfg(feature = "assembler")]
#[test]
fn recursion_factorial() {
    let src = r#"
        int fact(int n) {
            if (n < 2) return 1;
            return n * fact(n - 1);
        }
        int main() { return fact(5); }
    "#;
    assert_exit(src, "fact", &[], 120);
}

#[cfg(feature = "assembler")]
#[test]
fn indirect_call_through_fn_ptr_max_int_args() {
    // Win64 passes the first four integer arguments in rcx, rdx, r8,
    // r9 (x64 calling convention). An indirect call whose target
    // pointer competes with those argument registers used to stage
    // the target into either SCRATCH_R10 (the marshal's parallel-move
    // scratch) or an argument-destination register, both of which the
    // argument marshal overwrites before the `call`, sending control
    // to a clobbered pointer (access violation). The fix stages the
    // target into a register disjoint from every arg source, every
    // arg destination, and r10 -- spilling to the stack when none is
    // free. Four register arguments plus the live function pointer
    // exercises the tight-pressure path that surfaced the bug.
    let src = r#"
        long add4(long a, long b, long c, long d) { return a + b + c + d; }
        long call_it(long (*p)(long, long, long, long),
                     long a, long b, long c, long d) {
            return p(a, b, c, d);
        }
        int main() {
            long (*p)(long, long, long, long);
            p = add4;
            return (int)call_it(p, 10, 11, 12, 9);
        }
    "#;
    assert_exit(src, "icall4", &[], 42);
}

#[cfg(feature = "assembler")]
#[test]
fn printf_through_iat() {
    // Exits with the number of chars printf returned (4: "42\n" on
    // Linux / macOS, but Windows printf returns the byte count too,
    // including the LF, so 3). Compare against 3 to keep the test
    // platform-honest.
    let src = r#"int main() { return printf("%d\n", 42); }"#;
    assert_exit(src, "printf", &[], 3);
}

/// An offset reaching below the image base keeps its sign through the
/// data, read-only and function fixups.
#[cfg(feature = "assembler")]
#[test]
fn asm_offsets_below_the_image_base_resolve() {
    let src = super::asm_below_image_base_source();
    for &optimize in super::optimization_levels() {
        let opts = NativeOptions {
            optimize,
            ..NativeOptions::default()
        };
        let outcome = build_and_run_with_options(src, "below-base", &[], opts);
        if matches!(outcome, RunOutcome::HostCannotRun) {
            super::skip("below-base: no PE runner on this host");
            return;
        }
        assert!(outcome.matches(0), "wrong addresses: {outcome:?}");
    }
}

/// The init/fini arrays a writable named section precedes stay in `.data`.
#[cfg(feature = "assembler")]
#[test]
fn constructors_run_beside_writable_named_sections() {
    let src = super::init_fini_beside_named_sections_source();
    assert_exit(src, "init-fini-named", &[], 0);
}

/// C11 6.7.5: 8 and 16 KiB objects land on their boundary through the linked
/// executable and a two-unit link.
#[test]
fn over_aligned_objects_keep_their_alignment() {
    let (defs, main) = super::over_aligned_objects_units(Target::WindowsX64);
    #[cfg(feature = "assembler")]
    assert_exit(&format!("{defs}{main}"), "overaligned", &[], 0);
    let compile = |src: &str| {
        let opts = crate::CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::WindowsX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let bytes = super::link_executable_with_runtime_multi(
        &[&compile(main), &compile(&defs)],
        Target::WindowsX64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link two units: {e}"));
    let path = super::unique_temp_path("badc-pe64-test", "overaligned_two_units", ".exe");
    std::fs::write(&path, &bytes).expect("write temp file");
    let output = run_pe(&path, &[]);
    let _ = std::fs::remove_file(&path);
    match output {
        Some(o) => assert_eq!(o.expect("run").status.code(), Some(0), "two units"),
        None => eprintln!("skip overaligned_two_units: no PE runner on this host"),
    }
}

/// PE/COFF specification 4.2: the `.lk$*` sections of both units join one
/// `.lk` section ordered by suffix, then link order, so the `$a` and `$c`
/// entries bracket both units' `$b` ones, beside a named code section or
/// none; every section starts where the one before it ends.
#[test]
fn grouped_sections_join_their_base_across_units() {
    let entries = r#"
        __attribute__((used, section(".lk$c"))) const int lk_last = 0;
        __attribute__((used, section(".lk$b"))) const int lk_one = 1;
        __attribute__((used, section(".lk$a"))) const int lk_first = 0;
        int count(void);
        CODE
        int main(void) { return count() + other(); }
    "#;
    let counter = r#"
        extern const int lk_first, lk_last;
        __attribute__((used, section(".lk$b"))) const int lk_two = 2;
        int count(void) { return (int)(&lk_last - &lk_first); }
    "#;
    let compile = |src: &str| {
        let opts = crate::CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::WindowsX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    for code in [
        "static int other(void) { return 0; }",
        "__attribute__((section(\"hot_code\"))) int other(void) { return 0; }",
    ] {
        let main = compile(&entries.replace("CODE", code));
        let bytes = super::link_executable_with_runtime_multi(
            &[&main, &compile(counter)],
            Target::WindowsX64,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("link: {e}"));
        let at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let pe = at(0x3c) as usize;
        let count = usize::from(u16::from_le_bytes([bytes[pe + 6], bytes[pe + 7]]));
        let table = pe + 24 + usize::from(u16::from_le_bytes([bytes[pe + 20], bytes[pe + 21]]));
        let align = at(pe + 24 + 32);
        let headers: Vec<(&[u8], u32, u32, usize)> = (0..count)
            .map(|i| table + i * 40)
            .map(|h| (&bytes[h..h + 8], at(h + 8), at(h + 12), at(h + 20) as usize))
            .collect();
        let lk = headers.iter().find(|h| h.0 == b".lk\0\0\0\0\0");
        let (_, _, _, raw) = lk.unwrap_or_else(|| panic!("no `.lk` section: {code}"));
        assert_eq!(
            bytes[*raw..raw + 16],
            [0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]
        );
        for w in headers.windows(2) {
            assert_eq!(w[0].2 + w[0].1.next_multiple_of(align), w[1].2, "{code}");
        }
        let path = super::unique_temp_path("badc-pe64-test", "grouped_sections", ".exe");
        std::fs::write(&path, &bytes).expect("write temp file");
        let output = run_pe(&path, &[]);
        let _ = std::fs::remove_file(&path);
        match output {
            Some(o) => assert_eq!(o.expect("run").status.code(), Some(3), "{code}"),
            None => eprintln!("skip grouped_sections: no PE runner on this host"),
        }
    }
}

#[cfg(feature = "assembler")]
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
    assert_exit(src, "malloc", &[], 1);
}

#[test]
fn windows_crt_open_flags_defined() {
    // The Windows CRT open() flags must match ucrt corecrt_io.h; _open
    // and the underscore-less O_* aliases programs expect depend on these
    // exact values. The _Static_asserts fail the compile if one drifts.
    let src = r#"
        #include <fcntl.h>
        _Static_assert(O_TEMPORARY == 0x0040, "O_TEMPORARY");
        _Static_assert(O_BINARY == 0x8000, "O_BINARY");
        _Static_assert(O_TEXT == 0x4000, "O_TEXT");
        _Static_assert(O_RANDOM == 0x0010, "O_RANDOM");
        _Static_assert(O_SEQUENTIAL == 0x0020, "O_SEQUENTIAL");
        _Static_assert(O_SHORT_LIVED == 0x1000, "O_SHORT_LIVED");
        _Static_assert(O_NOINHERIT == 0x0080, "O_NOINHERIT");
        _Static_assert(_O_BINARY == O_BINARY, "_O_BINARY alias");
        int main(void) { return (O_TEMPORARY | O_BINARY) == 0x8040 ? 0 : 1; }
    "#;
    #[cfg(feature = "assembler")]
    assert_exit(src, "win_open_flags", &[], 0);
    #[cfg(not(feature = "assembler"))]
    Compiler::with_target(src.to_string(), Target::WindowsX64)
        .compile()
        .expect("check the Windows CRT flag definitions");
}

#[test]
fn cross_unit_thread_local_rebased() {
    crate::badc_codegen::ssa::reg_alloc::with_default_registers(|| {
        // A cross-unit `extern _Thread_local` on Windows/x86_64 reads the
        // variable at its offset within the merged TLS block. When a padding
        // unit's TLS precedes the definer's, the definer's vars move past
        // offset 0, so the extern read's `lea [r10+disp32]` must rebase the
        // displacement to the merged offset; baking the raw per-unit offset
        // read the wrong slot (NULL) and crashed.
        let copts = crate::CompileOptions::default().with_no_entry_point(true);
        let compile = |src: &str| -> crate::Program {
            Compiler::with_options(super::with_prelude(src), Target::WindowsX64, copts.clone())
                .compile()
                .unwrap_or_else(|e| panic!("compile: {e}"))
        };

        const UNIT_PAD: &str = "\
    _Thread_local long long pad0 = 0x100;\n\
    _Thread_local long long pad1 = 0x200;\n\
    long long read_pad(void) { return pad0 + pad1; }\n";

        const UNIT_DEF: &str = "\
    _Thread_local int g_a = 11;\n\
    _Thread_local int g_b = 22;\n\
    int read_a(void) { return g_a; }\n\
    void set_a(int v) { g_a = v; }\n";

        const UNIT_MAIN: &str = "\
    extern _Thread_local int g_a;\n\
    extern _Thread_local int g_b;\n\
    int read_a(void); void set_a(int);\n\
    long long read_pad(void);\n\
    int main(void) {\n\
        int f = 0;\n\
        if (read_pad() != 0x300) f |= 32;\n\
        if (g_a != 11) f |= 1;\n\
        if (g_b != 22) f |= 2;\n\
        if (read_a() != 11) f |= 4;\n\
        set_a(99);\n\
        if (g_a != 99) f |= 8;\n\
        if (read_a() != 99) f |= 16;\n\
        return f;\n\
    }\n";

        let prog_main = compile(UNIT_MAIN);
        let prog_pad = compile(UNIT_PAD);
        let prog_def = compile(UNIT_DEF);

        // Link order places the pad TU's TLS (16 bytes) before the definer's,
        // so the definer's block starts at merged offset 16.
        let bytes = super::link_executable_with_runtime_multi(
            &[&prog_main, &prog_pad, &prog_def],
            Target::WindowsX64,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("link cross-unit TLS rebased: {e}"));

        // The pad pushes the definer's vars to offset >= 16, so at least one
        // TEB-indexed `lea rd, [r10 + disp32]` must carry disp32 >= 16. The
        // gs:[0x58] TEB load anchors the sequence; the pad's own accesses sit
        // at offsets 0 and 8, so disp >= 16 is unique to the rebased extern.
        const TEB_LOAD: &[u8] = &[0x65, 0x4C, 0x8B, 0x14, 0x25, 0x58, 0, 0, 0];
        let mut rebased_lea = false;
        let mut i = 0;
        while i + TEB_LOAD.len() <= bytes.len() {
            if &bytes[i..i + TEB_LOAD.len()] == TEB_LOAD {
                // lea rd, [r10 + disp32]: REX.WB (0x49 or 0x4D) 8D ModRM disp32,
                // ModRM mod=10 rm=010 -> (byte & 0xC7) == 0x82.
                let mut j = i + TEB_LOAD.len();
                let end = (j + 28).min(bytes.len().saturating_sub(7));
                while j <= end {
                    if (bytes[j] == 0x49 || bytes[j] == 0x4D)
                        && bytes[j + 1] == 0x8D
                        && (bytes[j + 2] & 0xC7) == 0x82
                    {
                        let disp = i32::from_le_bytes(bytes[j + 3..j + 7].try_into().unwrap());
                        if disp >= 16 {
                            rebased_lea = true;
                        }
                        break;
                    }
                    j += 1;
                }
            }
            i += 1;
        }
        assert!(
            rebased_lea,
            "expected a TEB-indexed `lea rd, [r10 + disp32]` with disp32 >= 16 (definer rebased past the pad)"
        );

        let path = super::unique_temp_path("badc-pe-x64-test", "cross_unit_tls_rebased", ".exe");
        {
            let mut f = std::fs::File::create(&path).expect("create temp file");
            f.write_all(&bytes).expect("write temp file");
            f.sync_all().expect("sync temp file");
        }
        let outcome = run_pe(&path, &[]);
        let _ = std::fs::remove_file(&path);
        match outcome {
            Some(Ok(o)) => assert_eq!(
                o.status.code(),
                Some(0),
                "rebased cross-unit thread-local mismatch (failure bitmask in exit code); stderr: {}",
                String::from_utf8_lossy(&o.stderr)
            ),
            Some(Err(e)) => panic!("run cross-unit TLS rebased: {e}"),
            None => {}
        }
    })
}

#[cfg(feature = "assembler")]
#[test]
fn argc_argv_round_trip_through_getmainargs() {
    // The PE entry stub pumps argc / argv out of msvcrt's
    // __getmainargs. Pass three extra args and verify the count
    // (argv[0] is the program path, plus the three).
    let src = r#"int main(int argc, char **argv) { return argc; }"#;
    assert_exit(src, "argc", &["one", "two", "three"], 4);
}

#[cfg(feature = "assembler")]
#[test]
fn variadic_printf_with_six_args_uses_stack_slots() {
    // Win64 only passes the first 4 ints in registers; args 5 and
    // 6 land at [rsp+0x20] and [rsp+0x28]. This exercises that
    // copy path in emit_libc_call.
    let src = r#"
        int main() {
            return printf("%d %d %d %d %d\n", 1, 2, 3, 4, 5);
        }
    "#;
    // printf returns the number of printed chars: "1 2 3 4 5\n" = 10.
    assert_exit(src, "printf6", &[], 10);
}

/// Emit a c5 program as a Win64 PE and return the raw bytes,
/// without running it. Lets a test assert on the emitted machine
/// code on any host (the run-based tests skip without WINE).
fn build_pe_bytes(src: &str) -> Vec<u8> {
    let program = Compiler::with_target(super::with_prelude(src), Target::WindowsX64)
        .compile()
        .expect("compile");
    // Byte-exact assertions hold only with the full register file; pin
    // the allocator to the full pool so the codegen_test pressure knobs
    // (BADC_MAX_GPR / BADC_MAX_FPR) do not perturb the encoding.
    crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(usize::MAX, usize::MAX, || {
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            Target::WindowsX64,
            NativeOptions::default(),
        )
        .expect("emit_native")
    })
}

#[test]
fn c5_internal_variadic_lowers_to_win64_host_abi() {
    // A c5-internal variadic call on Win64 follows the Microsoft x64
    // calling convention rather than the c5 cdecl 16-byte stack push:
    // named and variadic arguments ride rcx/rdx/r8/r9 by position, the
    // callee spills the named register arguments into the caller's
    // home area, and the va_list is an 8-byte-stride cursor. This locks
    // the three byte-level signatures so a regression that reverts the
    // call site to the 16-byte push, drops the home spill, or restores
    // the 16-byte va_arg stride is caught on any host.
    let src = r#"
        #include <stdarg.h>
        int vsum(int count, ...) {
            va_list ap;
            int total;
            int i;
            total = 0;
            va_start(ap, count);
            for (i = 0; i < count; i = i + 1)
                total = total + va_arg(ap, int);
            va_end(ap);
            return total;
        }
        int main(void) { return vsum(3, 10, 20, 30); }
    "#;
    let bytes = build_pe_bytes(src);

    // Callee prologue home spill: `mov [rbp+0x10], rcx` spills the
    // first named register argument into the caller-reserved home slot
    // at `[rbp + 16]`. Encoding: REX.W 89 4D 10.
    let home_spill = [0x48u8, 0x89, 0x4D, 0x10];
    assert!(
        contains(&bytes, &home_spill),
        "Win64 variadic callee must spill rcx into the home slot [rbp+16]"
    );

    // va_start points the cursor at the home slot past the one named
    // parameter, and va_arg advances it by 8 (the Win64 va_list stride),
    // not 16. `lea r10, [reg + disp8]` with the c5 emit's reserved r10
    // scratch encodes as REX.WR 8D, ModRM 0x40 | reg, disp8.
    let va_start = [0x4Cu8, 0x8D, 0x55, 0x18]; // lea r10, [rbp+24]
    assert!(
        contains(&bytes, &va_start),
        "Win64 va_start must start past the named parameter's home slot"
    );
    let va_stride8 = [0x4Cu8, 0x8D, 0x51, 0x08]; // lea r10, [rcx+8]
    assert!(
        contains(&bytes, &va_stride8),
        "Win64 va_arg must advance the cursor by 8"
    );
    let va_stride16 = [0x4Cu8, 0x8D, 0x51, 0x10]; // lea r10, [rcx+16]
    assert!(
        !contains(&bytes, &va_stride16),
        "Win64 must not emit the 16-byte c5 cdecl va_list stride"
    );
}

/// True when `needle` appears as a contiguous subslice of `hay`.
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[cfg(feature = "assembler")]
#[test]
fn c5_internal_variadic_sum_runs() {
    // End-to-end correctness of the Win64 host variadic ABI: a
    // c5-internal variadic sum over one named and three variadic
    // integer arguments returns their total. Skips without a PE host
    // (no WINE); the parent drives the Windows-box run.
    let src = r#"
        #include <stdarg.h>
        int vsum(int count, ...) {
            va_list ap;
            int total;
            int i;
            total = 0;
            va_start(ap, count);
            for (i = 0; i < count; i = i + 1)
                total = total + va_arg(ap, int);
            va_end(ap);
            return total;
        }
        int main(void) { return vsum(3, 10, 20, 30); }
    "#;
    assert_exit(src, "c5varsum", &[], 60);
}

// ---------------- fixture parity ----------------

#[cfg(feature = "assembler")]
fn build_and_run_fixture(name: &str) -> RunOutcome {
    build_and_run_fixture_with_options(name, NativeOptions::default(), "")
}

#[cfg(feature = "assembler")]
fn build_and_run_fixture_with_options(name: &str, opts: NativeOptions, suffix: &str) -> RunOutcome {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push(name);
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let stem = name.trim_end_matches(".c");
    build_and_run_with_options(&src, &format!("fixture-{stem}{suffix}"), &[], opts)
}

#[cfg(feature = "assembler")]
#[test]
fn fixture_parity() {
    if !host_can_run_pe() {
        super::skip("no PE runner on this host");
        return;
    }
    let failures = super::parity_failures(
        &at_level(NATIVE_PE_X64_FIXTURES, false),
        |name, expected| {
            let outcome = build_and_run_fixture(name);
            (!outcome.matches(*expected))
                .then(|| format!("{name}: expected {expected}, got {outcome:?}"))
        },
    );
    assert!(
        failures.is_empty(),
        "{} of {} PE/x86_64 fixtures regressed:\n  {}",
        failures.len(),
        NATIVE_PE_X64_FIXTURES.len(),
        failures.join("\n  ")
    );
}

/// Post-call sub-word extension on the libc return register.
/// See the matching test in
/// `super::native::atoi_negative_sign_extends`. PE/x86_64
/// against msvcrt is the strictest variant: msvcrt leaves the
/// upper 32 bits of RAX unspecified for `int` returns, so
/// without the post-call `movsxd` the c5 accumulator sees
/// garbage above EAX.
#[cfg(feature = "assembler")]
#[test]
fn atoi_negative_sign_extends() {
    if !host_can_run_pe() {
        super::skip("no PE runner on this host");
        return;
    }
    let outcome = build_and_run_fixture("atoi_negative.c");
    assert!(
        matches!(outcome, RunOutcome::Exit(0)),
        "atoi('-17') should sign-extend to -1 in i64, got {outcome:?}"
    );
}

#[cfg(all(feature = "assembler", feature = "optimizer"))]
#[test]
fn fixture_parity_native_optimized() {
    parity_under("-O", true, None);
}

/// The fixtures at both levels the way [`super::crowded`] compiles.
#[cfg(feature = "assembler")]
#[test]
fn fixture_parity_with_values_crowded_out() {
    parity_under("-O0c", false, Some((4, 6)));
    #[cfg(feature = "optimizer")]
    parity_under("-Oc", true, Some((4, 6)));
}

/// Every fixture at -O0 or -O, built under `label`, with the crowd bounds
/// of `crowd` when it gives them.
#[cfg(feature = "assembler")]
fn parity_under(label: &'static str, optimize: bool, crowd: Option<(usize, usize)>) {
    if !host_can_run_pe() {
        super::skip(&format!(
            "fixture parity ({label}): no PE runner on this host"
        ));
        return;
    }
    let failures = failures_under(NATIVE_PE_X64_FIXTURES, label, optimize, crowd);
    assert!(
        failures.is_empty(),
        "{} of {} PE/x86_64 fixtures regressed under {label}:\n  {}",
        failures.len(),
        NATIVE_PE_X64_FIXTURES.len(),
        failures.join("\n  ")
    );
}

/// The failures of `corpus` at -O0 or -O, built under `label`, with the
/// crowd bounds of `crowd` when it gives them.
#[cfg(feature = "assembler")]
fn failures_under(
    corpus: &[(&str, i32)],
    label: &'static str,
    optimize: bool,
    crowd: Option<(usize, usize)>,
) -> Vec<String> {
    let corpus = &at_level(corpus, optimize);
    let opts = match optimize {
        true => NativeOptions::new().with_optimize(),
        false => NativeOptions::default(),
    };
    super::parity_failures(corpus, |name, expected| {
        let build = || build_and_run_fixture_with_options(name, opts.clone(), label);
        let outcome = match crowd {
            Some(bounds) => super::crowded(bounds, build),
            None => build(),
        };
        (!outcome.matches(*expected))
            .then(|| format!("{name} ({label}): expected exit {expected}, got {outcome:?}"))
    })
}

/// [`BADC_FIXTURES`], at -O0 and -O.
#[cfg(feature = "assembler")]
#[test]
fn badc_fixtures() {
    if !host_can_run_pe() {
        super::skip("no PE runner on this host");
        return;
    }
    for (opts, suffix) in [
        (NativeOptions::default(), "-O0"),
        #[cfg(feature = "optimizer")]
        (NativeOptions::new().with_optimize(), "-O"),
    ] {
        let failures = super::parity_failures(BADC_FIXTURES, |name, expected| {
            let outcome = build_and_run_fixture_with_options(name, opts.clone(), suffix);
            (!outcome.matches(*expected))
                .then(|| format!("{name} ({suffix}): expected exit {expected}, got {outcome:?}"))
        });
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}

#[cfg(feature = "assembler")]
#[test]
fn original_c4_compiles_and_runs_hello_pe() {
    if !host_can_run_pe() {
        super::skip("c4 self-host: no PE runner on this host");
        return;
    }
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("c4.c");
    let src = std::fs::read_to_string(&path).expect("read c4.c");
    // c4.c reads its first user argv entry as the source file to
    // compile-and-run. Hand it the c4-subset self-host fixture and
    // expect the c4-VM to print "Hello 123" and exit 0.
    let mut hello_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    hello_path.push("tests");
    hello_path.push("fixtures");
    hello_path.push("c");
    hello_path.push("c4_selfhost_hello.c");
    let outcome = build_and_run(
        &src,
        "c4-self-host",
        &[hello_path.to_str().expect("hello.c path is utf-8")],
    );
    match outcome {
        RunOutcome::Exit(c) => assert_eq!(c, 0, "c4 self-host PE exited {c}"),
        RunOutcome::Signal(s) => panic!("c4 self-host PE killed by signal {s}"),
        RunOutcome::BuildError(e) => panic!("c4 self-host PE build error: {e}"),
        RunOutcome::HostCannotRun => {} // already logged above
    }
}

#[cfg(feature = "assembler")]
#[test]
fn dll_export_load_unload_reload_cycle() {
    // A c5-built loader EXE resolves a c5-built DLL at runtime through
    // LoadLibraryA + GetProcAddress, calls the export, FreeLibrary's
    // it, then repeats the load / call / unload once more. Exercises
    // the PE export directory (GetProcAddress by name) and a clean
    // unload followed by a reload of a c5 shared library. The DLL sits
    // beside the loader in the temp directory and is loaded by bare
    // name, which the loader's application directory resolves.
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let uniq = format!(
        "{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    );

    let dll_src = "int answer(void) { return 42; }\n#pragma export(answer)\n";
    let dll_prog = Compiler::with_target(dll_src.to_string(), Target::WindowsX64)
        .compile()
        .expect("compile dll");
    let dll_name = format!("badc-pe64-ansdll-{uniq}.dll");
    // Record the DLL's own name in its export directory, as the CLI
    // does from the `-o` basename.
    let dll_bytes = crate::emit::emit_native_with_options_named(
        dll_prog.clone(),
        Target::WindowsX64,
        NativeOptions::new().with_shared_library(),
        Some(&dll_name),
    )
    .expect("emit dll");
    let dll_path = std::env::temp_dir().join(&dll_name);
    std::fs::write(&dll_path, &dll_bytes).expect("write dll");

    let loader_src = format!(
        r#"#include <windows.h>
typedef int (*answer_fn)(void);
int main(void) {{
    HANDLE h = LoadLibraryA("{dll}");
    if (!h) return 1;
    answer_fn f = (answer_fn)GetProcAddress(h, "answer");
    if (!f) {{ FreeLibrary(h); return 2; }}
    int r = f();
    if (!FreeLibrary(h)) return 3;
    HANDLE h2 = LoadLibraryA("{dll}");
    if (!h2) return 4;
    answer_fn f2 = (answer_fn)GetProcAddress(h2, "answer");
    if (!f2) {{ FreeLibrary(h2); return 5; }}
    r += f2();
    FreeLibrary(h2);
    return r;
}}
"#,
        dll = dll_name
    );
    let loader_prog = Compiler::with_options(
        loader_src,
        Target::WindowsX64,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile loader");
    let loader_bytes = super::link_executable_with_runtime(
        &loader_prog,
        Target::WindowsX64,
        NativeOptions::default(),
    )
    .expect("emit loader");
    let loader_path = std::env::temp_dir().join(format!("badc-pe64-ansloader-{uniq}.exe"));
    std::fs::write(&loader_path, &loader_bytes).expect("write loader");

    let outcome = run_pe(&loader_path, &[]);
    let _ = std::fs::remove_file(&dll_path);
    let _ = std::fs::remove_file(&loader_path);
    match outcome {
        Some(Ok(o)) => {
            let code = o.status.code();
            assert_eq!(
                code,
                Some(84),
                "loader exit {:?} != 84 (42 + 42 over a load / unload / reload cycle); stderr: {}",
                code,
                String::from_utf8_lossy(&o.stderr)
            );
        }
        Some(Err(e)) => panic!("exec loader PE: {e}"),
        None => eprintln!("skip dll_export_load_unload_reload_cycle: no PE runner on this host"),
    }
}

fn _link_path(_path: &Path) {} // keep the Path import in use even on hosts that skip
