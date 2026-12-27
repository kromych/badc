//! End-to-end Windows/AArch64 PE tests.
//!
//! Compile a c5 program to a PE32+ binary with `Machine =
//! IMAGE_FILE_MACHINE_ARM64`, drop it in `tmp`, and execute it.
//! Two host paths run the same surface:
//!
//! * On `windows-aarch64` the binary runs natively via
//!   `image_command(path.exe)`.
//! * On `linux-aarch64` the binary runs through WINE 10's
//!   `aarch64-windows` DLL set, *but only when `BADC_RUN_WINE=1`
//!   is set in the environment*. The default `cargo test` skips
//!   the wine lane; CI sets `BADC_RUN_WINE=1` on the wine-installed
//!   `ubuntu-24.04-arm` job so the cross-check still runs.
//!
//! On the GitHub Actions matrix the `windows-11-arm` runner runs
//! the suite natively. WINE on Apple Silicon ships only the
//! `x86_64-windows` and `i386-windows` DLL sets, not
//! `aarch64-windows`, so macOS hosts only get the format-
//! validation check in [`crate::badc_codegen::pe::tests`].

#![cfg(any(
    all(target_os = "windows", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "aarch64"),
))]

use std::io::Write;
use std::path::Path;
#[cfg(any(not(target_os = "windows"), feature = "assembler"))]
use std::path::PathBuf;

#[cfg(feature = "assembler")]
use super::fixture_tables::{BADC_FIXTURES, NATIVE_PE_ARM64_FIXTURES, at_level};
use crate::{Compiler, NativeOptions, Target};

/// On Windows we run the binary directly; on Linux we go through
/// WINE if the environment opts in via `BADC_RUN_WINE`. Returns
/// `None` when wine execution isn't enabled (so the test skips
/// gracefully instead of panicking) or when the binary isn't on
/// disk.
fn run_pe(path: &Path, args: &[&str]) -> Option<std::io::Result<std::process::Output>> {
    #[cfg(target_os = "windows")]
    {
        Some(super::image_command(path).args(args).output())
    }
    #[cfg(target_os = "linux")]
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
/// so a casual `cargo test` on a wine-installed Linux box doesn't
/// silently shell out to wine for half the suite.
#[cfg(target_os = "linux")]
fn wine_enabled() -> bool {
    matches!(std::env::var("BADC_RUN_WINE"), Ok(v) if !v.is_empty() && v != "0")
}

/// `which wine` on Linux. The Ubuntu wine 10 package puts it at
/// `/usr/bin/wine`; we also fall back to PATH.
#[cfg(target_os = "linux")]
fn wine_binary() -> Option<PathBuf> {
    let p = PathBuf::from("/usr/bin/wine");
    if p.exists() {
        return Some(p);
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
/// binary. On Windows the answer is always yes; on Linux it
/// depends on whether `BADC_RUN_WINE` is set *and* WINE is
/// installed.
#[cfg(feature = "assembler")]
fn host_can_run_pe() -> bool {
    #[cfg(target_os = "windows")]
    {
        true
    }
    #[cfg(target_os = "linux")]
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
    /// Host can't execute PE binaries (Linux without wine
    /// installed). The test should skip rather than fail.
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

#[cfg(feature = "assembler")]
fn build_and_run_with_options(
    src: &str,
    stem: &str,
    args: &[&str],
    opts: NativeOptions,
) -> RunOutcome {
    // Compile with the same target the codegen will lower for, so
    // the per-target header (`headers/badc-windows-arm64.h`) is the
    // one whose `#pragma dylib` / `#pragma binding` directives end
    // up on `program.dylibs` and whose `#define __BADC_WINDOWS__` reaches
    // any conditional source. Using the default `Compiler::new` would
    // load the macOS header and silently feed the wrong bindings
    // to the codegen.
    // Compile as a relocatable TU (no entry-point synthesis), matching
    // the CLI's user-source path, so `environ` stays an extern
    // reference resolved by the runtime rather than a tentative def
    // that collides with `runtime.c` at link time.
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let program =
        match Compiler::with_options(super::with_prelude(src), Target::WindowsAarch64, copts)
            .compile()
        {
            Ok(p) => p,
            Err(e) => return RunOutcome::BuildError(format!("compile: {e}")),
        };
    let bytes = match super::link_executable_with_runtime(&program, Target::WindowsAarch64, opts) {
        Ok(b) => b,
        Err(e) => return RunOutcome::BuildError(format!("emit_native: {e}")),
    };

    let path = super::unique_temp_path("badc-pe-arm64-test", stem, ".exe");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }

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

/// The block offset each TEB thread-local access in `text` adds: the
/// `add x?, x16, #hi12, lsl 12` / `add x?, x?, #lo12` pair ending the
/// sequence its `ldr x16, [x18, #0x58]` begins.
fn teb_offsets(text: &[u8]) -> Vec<u32> {
    const TEB_LOAD: u32 = 0xF940_2E50;
    let word = |at: usize| u32::from_le_bytes(text[at..at + 4].try_into().unwrap());
    (0..text.len().saturating_sub(23))
        .step_by(4)
        .filter(|&i| word(i) == TEB_LOAD)
        .map(|i| (word(i + 16), word(i + 20)))
        .filter(|&(hi, _)| (hi & 0xFFC0_0000) == 0x9140_0000 && ((hi >> 5) & 0x1F) == 16)
        .map(|(hi, lo)| (((hi >> 10) & 0xFFF) << 12) | ((lo >> 10) & 0xFFF))
        .collect()
}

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
fn return_42() {
    assert_exit("int main() { return 42; }", "ret42", &[], 42);
}

/// Windows on AArch64 keeps the TEB pointer in x18, which a file-scope
/// register variable reads as mingw-w64's `NtCurrentTeb` does; `__getReg(18)`
/// is the MSVC spelling of the same read. The TEB's `NtTib.Self` (offset 0x30)
/// points back at it, and its `ClientId` (0x40, 0x48) names this process and
/// thread, as kernel32 reports them.
#[cfg(feature = "assembler")]
#[test]
fn a_platform_register_variable_reads_the_teb() {
    let src = r#"
#include <windows.h>
#include <intrin.h>
register char *teb_x18 __asm__("x18");
int main(void) {
    char *teb = teb_x18;
    if (teb == 0) return 1;
    if (*(char **)(teb + 0x30) != teb) return 2;
    if ((char *)__getReg(18) != teb) return 3;
    if ((DWORD)*(unsigned long long *)(teb + 0x40) != GetCurrentProcessId()) return 4;
    if ((DWORD)*(unsigned long long *)(teb + 0x48) != GetCurrentThreadId()) return 5;
    return 0;
}
"#;
    assert_exit(src, "teb_x18", &[], 0);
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
fn c5_internal_variadic_sum_runs() {
    // End-to-end correctness of the Windows-on-ARM64 host variadic ABI
    // (Microsoft ARM64 calling convention): a c5-internal variadic sum
    // over one named and three variadic integer arguments returns their
    // total. The caller places the arguments in x0..x7 by position, the
    // callee spills x0..x7 into its gr-save area, and va_arg walks the
    // 8-byte-stride region. Skips without a PE host (no wine); the
    // parent drives the Windows-on-ARM64 run.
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

#[cfg(feature = "assembler")]
#[test]
fn c5_internal_variadic_sum_crosses_stack_overflow_runs() {
    // The variadic tail spans the gr-save area and the incoming stack
    // overflow: with one named argument and ten variadic ones the first
    // seven variadic arguments ride x1..x7 (the gr-save area) and the
    // last three ride the incoming stack. A correct va_arg cursor walks
    // the gr-save area then crosses into the stack arguments with no gap
    // (the save-area top edge meets the incoming arguments). Sum of
    // 1..10 is 55.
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
        int main(void) { return vsum(10, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10); }
    "#;
    assert_exit(src, "c5varsum_overflow", &[], 55);
}

#[cfg(feature = "assembler")]
#[test]
fn printf_through_iat() {
    // Exits with the byte count printf returned for "42\n" -- 3 on
    // Windows since msvcrt's printf returns the printed-char count.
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
    let (defs, main) = super::over_aligned_objects_units(Target::WindowsAarch64);
    #[cfg(feature = "assembler")]
    assert_exit(&format!("{defs}{main}"), "overaligned", &[], 0);
    let compile = |src: &str| {
        let opts = crate::CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::WindowsAarch64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let bytes = super::link_executable_with_runtime_multi(
        &[&compile(main), &compile(&defs)],
        Target::WindowsAarch64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link two units: {e}"));
    let path = super::unique_temp_path("badc-pe-arm64-test", "overaligned_two_units", ".exe");
    std::fs::write(&path, &bytes).expect("write temp file");
    let output = run_pe(&path, &[]);
    let _ = std::fs::remove_file(&path);
    match output {
        Some(o) => assert_eq!(o.expect("run").status.code(), Some(0), "two units"),
        None => eprintln!("skip overaligned_two_units: no PE runner on this host"),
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

#[cfg(feature = "assembler")]
#[test]
fn argc_argv_round_trip_through_getmainargs() {
    let src = r#"int main(int argc, char **argv) { return argc; }"#;
    assert_exit(src, "argc", &["one", "two", "three"], 4);
}

/// Locate the `.text` section bytes in a PE32+ image by walking the
/// section table. Used to inspect the emitted TLS access sequence.
fn pe_text_section(bytes: &[u8]) -> &[u8] {
    let pe_off = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
    let coff_off = pe_off + 4;
    let n_sections = u16::from_le_bytes([bytes[coff_off + 2], bytes[coff_off + 3]]) as usize;
    let optional_size = u16::from_le_bytes([bytes[coff_off + 16], bytes[coff_off + 17]]) as usize;
    let sections_off = coff_off + 20 + optional_size;
    for i in 0..n_sections {
        let h = sections_off + i * 40;
        if &bytes[h..h + 5] == b".text" {
            let v_size = u32::from_le_bytes(bytes[h + 8..h + 12].try_into().unwrap()) as usize;
            let raw_size = u32::from_le_bytes(bytes[h + 16..h + 20].try_into().unwrap()) as usize;
            let p_off = u32::from_le_bytes(bytes[h + 20..h + 24].try_into().unwrap()) as usize;
            let n = v_size.min(raw_size);
            return &bytes[p_off..p_off + n];
        }
    }
    panic!(".text section not found in PE image");
}

/// Cross-unit `extern _Thread_local` on Windows/AArch64. One unit
/// defines the thread-local storage; `main` in another reads it through
/// an `extern` declaration (the cross-unit access the codegen lowers to
/// a TEB-indexed sequence with a link-patched offset) and through the
/// defining unit's accessor (a unit-local access). The linker resolves
/// the extern access's `add` immediates against the merged TLS layout. The
/// test asserts the link succeeds, that the emitted access reads the TEB
/// TLS array at `[x18, #0x58]` and ends in an `add` pair off x16 whose
/// offset the linker filled to a non-zero value, and -- when a PE
/// runner is available -- that the program exits 0 (its exit code is a
/// failure bitmask over the checks).
#[test]
fn cross_unit_thread_local() {
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let compile = |src: &str| -> crate::Program {
        Compiler::with_options(
            super::with_prelude(src),
            Target::WindowsAarch64,
            copts.clone(),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile: {e}"))
    };

    const UNIT_DEF: &str = "\
_Thread_local int g_a = 11;\n\
_Thread_local int g_b = 22;\n\
int read_a(void) { return g_a; }\n\
void set_a(int v) { g_a = v; }\n";

    const UNIT_MAIN: &str = "\
extern _Thread_local int g_a;\n\
extern _Thread_local int g_b;\n\
int read_a(void); void set_a(int);\n\
int main(void) {\n\
    int f = 0;\n\
    if (g_a != 11) f |= 1;\n\
    if (g_b != 22) f |= 2;\n\
    if (read_a() != 11) f |= 4;\n\
    set_a(99);\n\
    if (g_a != 99) f |= 8;\n\
    if (read_a() != 99) f |= 16;\n\
    return f;\n\
}\n";

    let prog_main = compile(UNIT_MAIN);
    let prog_def = compile(UNIT_DEF);

    let bytes = super::link_executable_with_runtime_multi(
        &[&prog_main, &prog_def],
        Target::WindowsAarch64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link cross-unit TLS: {e}"));

    // The extern access leaves the offset at 0 for the linker to patch, so
    // at least one TEB-indexed access must carry a non-zero offset after
    // the link.
    let text = pe_text_section(&bytes);
    let offsets = teb_offsets(text);
    assert!(
        !offsets.is_empty(),
        "expected at least one TEB TLS-array load `ldr x16, [x18, #0x58]`"
    );
    assert!(
        offsets.iter().any(|&o| o != 0),
        "expected a TEB-indexed `add` pair with a link-patched non-zero offset"
    );

    let path = super::unique_temp_path("badc-pe-arm64-test", "cross_unit_tls", ".exe");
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
            "cross-unit thread-local mismatch (failure bitmask in exit code); stderr: {}",
            String::from_utf8_lossy(&o.stderr)
        ),
        Some(Err(e)) => panic!("exec cross-unit TLS PE: {e}"),
        None => eprintln!("skip cross_unit_thread_local run: no PE runner on this host"),
    }
}

/// The `main` over [`super::PARTIAL_TLS_PAD`] and [`super::PARTIAL_TLS_T`]:
/// exits 0 when `t` lies past the end of `pad`, both keep their values and
/// the access by name reaches the one by address.
const PARTIAL_TLS_MAIN: &str = "char *pa(void);\nint *pt(void);\n\
     extern _Thread_local int t;\n\
     int main(void) {\n\
         int f = 0;\n\
         if ((char *)pt() - pa() < 5000) f |= 1;\n\
         if (pa()[0] != 1 || pa()[4999] != 0 || *pt() != 7) f |= 2;\n\
         if (&t != pt()) f |= 4;\n\
         t = 9;\n\
         if (*pt() != 9 || pa()[8] != 0) f |= 8;\n\
         return f;\n\
     }\n";

/// A thread-local past 4 KB in the merged block, behind another unit's
/// partly initialized one: its accesses' `add` pairs take both
/// immediates, and the object ahead of it stays whole.
#[test]
fn a_thread_local_past_4_kb_takes_both_add_immediates() {
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let compile = |src: &str| -> crate::Program {
        Compiler::with_options(
            super::with_prelude(src),
            Target::WindowsAarch64,
            copts.clone(),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let bytes = super::link_executable_with_runtime_multi(
        &[
            &compile(PARTIAL_TLS_MAIN),
            &compile(super::PARTIAL_TLS_PAD),
            &compile(super::PARTIAL_TLS_T),
        ],
        Target::WindowsAarch64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));
    let offsets = teb_offsets(pe_text_section(&bytes));
    assert!(
        offsets.iter().any(|&o| o >> 12 != 0 && o & 0xFFF != 0),
        "no TEB-indexed `add` pair past 4 KB with both immediates: {offsets:x?}"
    );
    let path = super::unique_temp_path("badc-pe-arm64-test", "tls_past_4k", ".exe");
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
            "thread-locals overlap (failure bitmask in exit code); stderr: {}",
            String::from_utf8_lossy(&o.stderr)
        ),
        Some(Err(e)) => panic!("could not exec PE binary: {e}"),
        None => eprintln!("skip tls_past_4k: no PE runner on this host"),
    }
}

/// A `_Thread_local` defined in a TU that is not first in TLS layout must
/// have its LOCAL accesses (writes and reads within the defining TU)
/// resolve to the same merged offset as EXTERN accesses from other TUs. A
/// pad TU with its own TLS data forces the definer off TLS base 0; if the
/// local path baked the raw block offset while the extern path rebased to
/// the merged offset, a local write and an extern read hit different slots.
#[test]
fn cross_unit_thread_local_rebased() {
    let copts = crate::CompileOptions::default().with_no_entry_point(true);
    let compile = |src: &str| -> crate::Program {
        Compiler::with_options(
            super::with_prelude(src),
            Target::WindowsAarch64,
            copts.clone(),
        )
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
        Target::WindowsAarch64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link cross-unit TLS rebased: {e}"));

    // The pad pushes the definer's vars to offset >= 16, so at least one
    // TEB-indexed `add` pair must carry an offset >= 16. The pad's own
    // accesses sit at offsets 0 and 8, so this is unique to the rebase.
    let text = pe_text_section(&bytes);
    assert!(
        teb_offsets(text).iter().any(|&o| o >= 16),
        "expected a TEB-indexed `add` pair with an offset >= 16 (definer rebased past the pad)"
    );

    let path = super::unique_temp_path("badc-pe-arm64-test", "cross_unit_tls_rebased", ".exe");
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
        Some(Err(e)) => panic!("exec rebased cross-unit TLS PE: {e}"),
        None => eprintln!("skip cross_unit_thread_local_rebased run: no PE runner on this host"),
    }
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
        &at_level(NATIVE_PE_ARM64_FIXTURES, false),
        |name, expected| {
            let outcome = build_and_run_fixture(name);
            (!outcome.matches(*expected))
                .then(|| format!("{name}: expected {expected}, got {outcome:?}"))
        },
    );
    assert!(
        failures.is_empty(),
        "{} of {} PE/aarch64 fixtures regressed:\n  {}",
        failures.len(),
        NATIVE_PE_ARM64_FIXTURES.len(),
        failures.join("\n  ")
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
    let failures = failures_under(NATIVE_PE_ARM64_FIXTURES, label, optimize, crowd);
    assert!(
        failures.is_empty(),
        "{} of {} PE/aarch64 fixtures regressed under {label}:\n  {}",
        failures.len(),
        NATIVE_PE_ARM64_FIXTURES.len(),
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

/// `RtlVirtualUnwind` walks frames built under `-mbranch-protection=bti`,
/// `standard` and `pac-ret+leaf+bti`, at -O0 and -O, from a call and from
/// each instruction of an epilogue: each function's `.xdata` record
/// describes its `bti c` and `paciasp`, and each epilogue's `autiasp`.
#[cfg(feature = "assembler")]
#[test]
fn unwind_walks_branch_protected_frames() {
    if !host_can_run_pe() {
        super::skip("no PE runner on this host");
        return;
    }
    let bti = crate::Hardening {
        bti: true,
        ..crate::Hardening::NONE
    };
    let standard = crate::Hardening {
        pac_ret: true,
        ..bti
    };
    let leaf = crate::Hardening {
        pac_ret_leaf: true,
        ..standard
    };
    let mut failures = Vec::new();
    for (label, hardening) in [("bti", bti), ("standard", standard), ("leaf", leaf)] {
        for &optimize in super::optimization_levels() {
            let opts = NativeOptions {
                hardening,
                optimize,
                ..NativeOptions::new()
            };
            let suffix = format!("-{label}{}", if optimize { "-O" } else { "" });
            for fixture in ["unwind_restores_callee_saved.c", "unwind_from_epilogue.c"] {
                let outcome = build_and_run_fixture_with_options(fixture, opts.clone(), &suffix);
                if !outcome.matches(0) {
                    failures.push(format!("{fixture}{suffix}: {outcome:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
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

/// AAPCS64 / Win64 leave the upper bits of X0 (or RAX)
/// unspecified for sub-word libc returns; c5's 64-bit
/// accumulator needs the post-call `sxtw` / `movsxd` emitted by
/// `emit_extend_x19_for_return` so a downstream `acc != -17`
/// compare matches. The same fixture runs on every native lane
/// (Mach-O, ELF, PE); this is the PE/AArch64 instance.
#[cfg(feature = "assembler")]
#[test]
fn atoi_negative_sign_extends() {
    if !host_can_run_pe() {
        super::skip("no PE runner on this host");
        return;
    }
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("atoi_negative.c");
    let src = std::fs::read_to_string(&path).expect("read fixture");
    let outcome = build_and_run(&src, "atoi-negative", &[]);
    match outcome {
        RunOutcome::Exit(c) => assert_eq!(c, 0, "atoi('-17') should sign-extend to -1 in i64"),
        RunOutcome::Signal(s) => panic!("atoi-negative killed by signal {s}"),
        RunOutcome::BuildError(e) => panic!("atoi-negative build error: {e}"),
        RunOutcome::HostCannotRun => {}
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
        RunOutcome::Exit(c) => assert_eq!(c, 0, "c4 self-host PE-arm64 exited {c}"),
        RunOutcome::Signal(s) => panic!("c4 self-host PE-arm64 killed by signal {s}"),
        RunOutcome::BuildError(e) => panic!("c4 self-host PE-arm64 build error: {e}"),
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
    let dll_prog = Compiler::with_target(dll_src.to_string(), Target::WindowsAarch64)
        .compile()
        .expect("compile dll");
    let dll_name = format!("badc-pe-arm64-ansdll-{uniq}.dll");
    // Record the DLL's own name in its export directory, as the CLI
    // does from the `-o` basename. Native Windows validates the
    // export-directory Name pointer at load and rejects a DLL emitted
    // without one (ERROR_INVALID_PARAMETER); wine tolerates it.
    let dll_bytes = crate::emit::emit_native_with_options_named(
        dll_prog,
        Target::WindowsAarch64,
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
        Target::WindowsAarch64,
        crate::CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile loader");
    let loader_bytes = super::link_executable_with_runtime(
        &loader_prog,
        Target::WindowsAarch64,
        NativeOptions::default(),
    )
    .expect("emit loader");
    let loader_path = std::env::temp_dir().join(format!("badc-pe-arm64-ansloader-{uniq}.exe"));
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
