//! End-to-end native-codegen tests: compile a C source, write a
//! Mach-O, exec it, check the exit code. The writer signs the image
//! ad hoc, so it runs as written.
//!
//! Gated to macOS because the produced binary is a Mach-O that links
//! libSystem, which nothing else can load. CI on other OSes skips these.

#![cfg(target_os = "macos")]

use std::io::Write;
use std::path::Path;

#[cfg(feature = "inline-asm")]
use super::fixture_tables::BADC_FIXTURES;
#[cfg(feature = "assembler")]
use super::fixture_tables::{NATIVE_FIXTURES, at_level};
use crate::{Compiler, NativeOptions, Target, emit_native, emit_native_with_options};

/// Outcome of compiling-and-running a native binary. The fine-grained
/// variants let the parity test report which kind of failure each
/// fixture hit instead of panicking at the first crash.
#[derive(Debug)]
#[allow(dead_code)] // payloads are read via the derived Debug fmt only
enum RunOutcome {
    /// Process exited normally with this code.
    Exit(i32),
    /// Process was killed by a signal -- typically SIGSEGV (11) when
    /// our codegen produces something the CPU rejects.
    Signal(i32),
    /// Compiling or emit_native returned an error.
    BuildError(String),
}

impl RunOutcome {
    /// A negative status is the signal that ends the program.
    fn matches(&self, expected: i32) -> bool {
        match *self {
            RunOutcome::Exit(c) => c == expected,
            RunOutcome::Signal(s) => expected < 0 && s == -expected,
            _ => false,
        }
    }
}

/// Convenience wrapper for tests that expect a normal `exit(N)`
/// result. Panics on anything else (signal, build error, ...).
fn build_and_run(src: &str, stem: &str) -> i32 {
    match build_and_run_outcome(src, stem) {
        RunOutcome::Exit(c) => c,
        other => panic!("expected normal exit, got {other:?}"),
    }
}

/// Compile inline C source, emit native, sign, run. Returns a
/// [`RunOutcome`] describing what happened.
fn build_and_run_outcome(src: &str, stem: &str) -> RunOutcome {
    build_and_run_outcome_with_options(src, stem, NativeOptions::default())
}

fn build_and_run_outcome_with_options(src: &str, stem: &str, opts: NativeOptions) -> RunOutcome {
    let program = match Compiler::new(super::with_prelude(src)).compile() {
        Ok(p) => p,
        Err(e) => return RunOutcome::BuildError(format!("compile: {e}")),
    };
    emit_sign_run(&program, stem, opts)
}

/// [`build_and_run_outcome`] without [`super::TEST_PRELUDE`], for
/// sources whose binding scope is part of what the test asserts.
fn build_and_run_outcome_bare(src: &str, stem: &str) -> RunOutcome {
    let program = match Compiler::new(src.to_string()).compile() {
        Ok(p) => p,
        Err(e) => return RunOutcome::BuildError(format!("compile: {e}")),
    };
    emit_sign_run(&program, stem, NativeOptions::default())
}

/// Emit `program` for macOS arm64, write, ad-hoc-sign, exec, classify.
fn emit_sign_run(
    program: &crate::badc_codegen::Program,
    stem: &str,
    opts: NativeOptions,
) -> RunOutcome {
    match emit_native_with_options(program, Target::MacOSAarch64, opts) {
        Ok(bytes) => sign_run(&bytes, stem),
        Err(e) => RunOutcome::BuildError(format!("emit_native: {e}")),
    }
}

/// [`emit_sign_run`] through the link the driver runs, which joins the
/// on-demand runtime sources a fixture's library calls may need.
fn link_sign_run(
    program: &crate::badc_codegen::Program,
    stem: &str,
    opts: NativeOptions,
) -> RunOutcome {
    match super::link_executable_with_runtime(program, Target::MacOSAarch64, opts) {
        Ok(bytes) => sign_run(&bytes, stem),
        Err(e) => RunOutcome::BuildError(format!("link: {e}")),
    }
}

/// Write the image `bytes`, ad-hoc-sign it, exec it, classify the outcome.
fn sign_run(bytes: &[u8], stem: &str) -> RunOutcome {
    let path = super::unique_temp_path("badc-test", stem, ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(bytes).expect("write temp file");
    }
    set_executable(&path);

    let output = super::output_when_not_busy(|| super::image_command(&path));
    let _ = std::fs::remove_file(&path);
    if let Some(code) = output.status.code() {
        RunOutcome::Exit(code)
    } else {
        use std::os::unix::process::ExitStatusExt;
        let signal = output.status.signal().unwrap_or(0);
        RunOutcome::Signal(signal)
    }
}

fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path).unwrap();
    let mut perms = meta.permissions();
    perms.set_mode(perms.mode() | 0o111);
    std::fs::set_permissions(path, perms).unwrap();
}

#[test]
fn return_42() {
    assert_eq!(build_and_run("int main() { return 42; }", "ret42"), 42);
}

/// The zero-filled storage past `.data` reaches the image as `.bss` and
/// holds what the program stores.
#[test]
fn zero_filled_static_storage_runs() {
    let src = super::zero_filled_storage_source();
    assert_eq!(build_and_run(src, "zero_filled_storage"), 0);
}

/// The zero-filled thread-local storage past the template is each thread's,
/// zeroed, in the image's thread-local block.
#[test]
fn zero_filled_thread_local_storage_runs() {
    let src = super::zero_filled_thread_local_source();
    assert_eq!(build_and_run(src, "zero_filled_thread_local"), 0);
}

/// Return-address signing on the host CPU: every frame shape the
/// signing decision distinguishes returns through `autiasp` and
/// produces its value. The signature itself is inert in a plain arm64
/// macOS process -- the keys are an arm64e facility -- so this pins
/// that the pair executes and the epilogue leaves sp where `paciasp`
/// salted with it, which is what the emitted-code assertions cannot
/// establish on their own.
#[test]
fn pac_ret_signed_frames_return_natively() {
    const SRC: &str = "
        int g(int x) { return x + 1; }
        int framed(int x) { return g(x) * 2; }
        int recur(int n) { return n <= 1 ? 1 : n * recur(n - 1); }
        int vla(int n) { int a[n]; a[0] = n; for (int i = 1; i < n; i++) a[i] = a[i-1] + i;
                         return a[n-1]; }
        int leaf(void) { return 1; }
        int many(long a, long b, long c, long d, long e, long f, long g_, long h, long i) {
            return (int)(a + b + c + d + e + f + g_ + h + i);
        }
        int main(void) {
            int bad = 0;
            if (framed(20) != 42) bad++;
            if (recur(6) != 720) bad++;
            if (vla(5) != 15) bad++;
            if (leaf() != 1) bad++;
            if (many(1,2,3,4,5,6,7,8,9) != 45) bad++;
            return bad == 0 ? 42 : bad;
        }
    ";
    let opts = NativeOptions {
        hardening: crate::Hardening {
            pac_ret: true,
            ..crate::Hardening::NONE
        },
        ..NativeOptions::default()
    };
    let outcome = build_and_run_outcome_with_options(SRC, "pac_ret_native", opts);
    assert!(
        outcome.matches(42),
        "signed frames must return their values, got {outcome:?}"
    );
}

/// `__builtin_return_address` stages the slot through x30 so
/// `xpaclri` can strip it. x30 holds the live link register, so this
/// pins that the epilogue's reload puts it back: a caller that keeps
/// running after the read would otherwise return through the loaded
/// value. Also checks the result carries no authentication bits, at
/// level 0 and read from a caller's record.
#[test]
fn return_address_reads_a_bare_pointer_and_keeps_the_return_path() {
    const SRC: &str = "
        void *ra(void) { return __builtin_return_address(0); }
        int add1(int x) { return x + 1; }
        /* Reads the slot, then calls and returns: x30 must survive. */
        int mixed(int x) {
            void *p = __builtin_return_address(0);
            int y = add1(x);
            return p == 0 ? -1 : y;
        }
        int canonical(void *p) {
            /* A signed pointer sets bits above the 48-bit address range. */
            return ((unsigned long)p >> 48) == 0;
        }
        /* Level 1 reads the caller's slot, signed under pac-ret since the
           caller stored its link register; it takes the same strip. */
        __attribute__((noinline)) void *ra1(void) {
            return __builtin_return_address(1);
        }
        __attribute__((noinline)) int walked_matches_own(void) {
            void *own = __builtin_return_address(0);
            void *up = ra1();
            return canonical(up) && up == own;
        }
        int main(void) {
            int bad = 0;
            void *a = ra();
            if (a == 0) bad++;
            if (!canonical(a)) bad++;
            if (!canonical(__builtin_return_address(0))) bad++;
            if (mixed(10) != 11) bad++;
            if (add1(41) != 42) bad++;
            if (!walked_matches_own()) bad++;
            return bad == 0 ? 42 : bad;
        }
    ";
    for hardening in [
        crate::Hardening::NONE,
        crate::Hardening {
            pac_ret: true,
            ..crate::Hardening::NONE
        },
    ] {
        let opts = NativeOptions {
            hardening,
            ..NativeOptions::default()
        };
        let outcome = build_and_run_outcome_with_options(SRC, "ra_strip_native", opts);
        assert!(
            outcome.matches(42),
            "pac_ret={}: got {outcome:?}",
            hardening.pac_ret
        );
    }
}

/// Link + run a source through the startup runtime (`__c5_entry`),
/// signing before exec. Mirrors `build_and_run` but takes the full
/// link path so `__attribute__((constructor))` functions run: dyld
/// enters `__c5_entry` via `LC_MAIN`, which walks the linker's
/// `.init_array`. Returns (exit code, stdout).
fn link_run_capture(src: &str, stem: &str) -> (i32, String) {
    let path = link_image(src, stem);
    let output = super::output_when_not_busy(|| super::image_command(&path));
    let _ = std::fs::remove_file(&path);
    let code = output.status.code().unwrap_or(-1);
    (code, String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The executable [`link_run_capture`] runs, written to a temporary file.
fn link_image(src: &str, stem: &str) -> std::path::PathBuf {
    use crate::{Compiler, NativeOptions, Target};
    let program = Compiler::new(super::with_prelude(src))
        .compile()
        .expect("compile");
    let bytes = super::link_executable_with_runtime(
        &program,
        Target::MacOSAarch64,
        NativeOptions::default(),
    )
    .expect("link with runtime");
    let path = super::unique_temp_path("badc-test", stem, ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
    }
    set_executable(&path);
    path
}

// The linked runtime builds float128.c, whose floating-point status helpers use inline assembly.
#[test]
#[cfg(feature = "inline-asm")]
fn constructor_runs_before_main() {
    // A `static` constructor sets a global `main` returns; a non-zero
    // exit proves it ran first, through `LC_MAIN` -> `__c5_entry` ->
    // `.init_array`.
    let (code, _) = link_run_capture(
        "static int g;\n\
         __attribute__((constructor)) static void ctor(void) { g = 42; }\n\
         int main(void) { return g; }\n",
        "mac-ctor",
    );
    assert_eq!(code, 42, "constructor must run before main");
}

/// ld64 names the image's Mach-O header `___dso_handle`, the address a C++
/// unit passes `__cxa_atexit` for its static destructors, and
/// `__mh_execute_header` in an executable; a pointer to it in data is
/// rebased with the image.
#[test]
#[cfg(feature = "inline-asm")]
fn dso_handle_names_the_mach_o_header_a_destructor_registers_under() {
    let (code, stdout) = link_run_capture(
        "#include <stdio.h>\n\
         extern void *__dso_handle;\n\
         extern const char _mh_execute_header[];\n\
         int __cxa_atexit(void (*)(void *), void *, void *);\n\
         #pragma binding(libc::__cxa_atexit, \"___cxa_atexit\")\n\
         static void bye(void *p) { puts(p); }\n\
         void *slot = &__dso_handle;\n\
         int main(void) {\n\
             if ((const char *)slot != _mh_execute_header) return 1;\n\
             if (*(const unsigned *)_mh_execute_header != 0xfeedfacf) return 2;\n\
             return __cxa_atexit(bye, \"bye\", &__dso_handle);\n\
         }\n",
        "mac-dso-handle",
    );
    assert_eq!((code, stdout.as_str()), (0, "bye\n"));
}

#[test]
#[cfg(feature = "assembler")]
fn constructors_run_beside_writable_named_sections() {
    let src = super::init_fini_beside_named_sections_source();
    assert_eq!(link_run_capture(src, "init-fini-named").0, 0);
}

#[test]
#[cfg(feature = "inline-asm")]
fn constructor_priority_and_destructor_order() {
    // Prioritized constructors run ascending, unprioritized last, then
    // main, then the destructor via the atexit chain at exit.
    let (_, stdout) = link_run_capture(
        "#include <stdio.h>\n\
         __attribute__((constructor(102))) static void c2(void) { printf(\"c2\\n\"); }\n\
         __attribute__((constructor(101))) static void c1(void) { printf(\"c1\\n\"); }\n\
         __attribute__((constructor)) static void c3(void) { printf(\"c3\\n\"); }\n\
         __attribute__((destructor)) static void d1(void) { printf(\"d1\\n\"); }\n\
         int main(void) { printf(\"main\\n\"); return 0; }\n",
        "mac-ctor-order",
    );
    assert_eq!(stdout, "c1\nc2\nc3\nmain\nd1\n");
}

#[test]
#[cfg(feature = "inline-asm")]
fn constructor_on_prototype_runs_before_main() {
    // The attribute sits on a separate prototype and the definition is
    // bare; the declaration's attributes merge onto the definition, so
    // the `.init_array` entry is still emitted.
    let (code, _) = link_run_capture(
        "static int g;\n\
         static void ctor(void) __attribute__((constructor));\n\
         static void ctor(void) { g = 42; }\n\
         int main(void) { return g; }\n",
        "mac-ctor-proto",
    );
    assert_eq!(
        code, 42,
        "prototype-declared constructor must run before main"
    );
}

#[test]
#[cfg(feature = "inline-asm")]
fn constructor_prototype_priority_and_destructor_order() {
    // Priority and destructor forms declared on prototypes, defined
    // bare: prioritized constructors ascending, unprioritized last,
    // main, then the destructor at exit.
    let (_, stdout) = link_run_capture(
        "#include <stdio.h>\n\
         static void c2(void) __attribute__((constructor(102)));\n\
         static void c2(void) { printf(\"c2\\n\"); }\n\
         static void c1(void) __attribute__((constructor(101)));\n\
         static void c1(void) { printf(\"c1\\n\"); }\n\
         static void c3(void) __attribute__((constructor));\n\
         static void c3(void) { printf(\"c3\\n\"); }\n\
         static void d1(void) __attribute__((destructor));\n\
         static void d1(void) { printf(\"d1\\n\"); }\n\
         int main(void) { printf(\"main\\n\"); return 0; }\n",
        "mac-ctor-proto-order",
    );
    assert_eq!(stdout, "c1\nc2\nc3\nmain\nd1\n");
}

#[test]
fn return_zero() {
    assert_eq!(build_and_run("int main() { return 0; }", "ret0"), 0);
}

#[test]
fn return_arbitrary_small_int() {
    // Pick a number unlikely to collide with a kernel signal exit
    // (which would surface as `status.code() == None` and trip the
    // panic in build_and_run).
    assert_eq!(build_and_run("int main() { return 7; }", "ret7"), 7);
}

#[test]
fn return_value_truncates_to_byte() {
    // `wait()` reports the low 8 bits of main's return. 256 -> 0,
    // 257 -> 1, 0xFF -> 255. We pick 0x101 (257) so a buggy codegen
    // that, say, only stored the low 16 bits would still pass the
    // 0/42 tests but flunk this one.
    assert_eq!(build_and_run("int main() { return 257; }", "ret257"), 1);
}

#[test]
fn string_literal_store_faults() {
    // C99 6.4.5p6 leaves the store undefined; the literal lives in
    // `__TEXT,__const`, so the write hits a non-writable mapping.
    let src = "int main(void) { char *p = \"immutable\"; p[0] = 'X'; return 0; }";
    match build_and_run_outcome(src, "lit_store") {
        RunOutcome::Signal(_) => {}
        other => panic!("store through a string literal must fault, got {other:?}"),
    }
    // Writable storage a literal initializes stays writable: the
    // array is the object, the literal is only its initializer image.
    let src = "char buf[] = \"abc\"; \
               int main(void) { buf[0] = 'X'; return buf[0] == 'X' ? 0 : 1; }";
    assert_eq!(build_and_run(src, "lit_copy_store"), 0);
    // Reading a literal through a relocated const pointer crosses
    // from the writable slot into the read-only region.
    let src = "const char *const cp = \"readback\"; \
               int main(void) { return cp[0] == 'r' ? 0 : 1; }";
    assert_eq!(build_and_run(src, "lit_readback"), 0);
    #[cfg(feature = "inline-asm")]
    {
        // The multi-TU link path (object merge -> Mach-O) enforces the
        // same mapping; a signal surfaces as a `None` exit code here.
        let (code, _) = link_run_capture(
            "int main(void) { char *p = \"immutable\"; p[0] = 'X'; return 0; }",
            "lit_store_linked",
        );
        assert_eq!(code, -1, "linked-image literal store must die on a signal");
    }
}

/// The read-only prefix of the data image maps without write
/// permission on Mach-O: `__TEXT,__const` rides the segment's R+X
/// mapping, so a store through a cast-away `const` faults while a read
/// of the same object succeeds.
#[test]
fn const_object_store_faults() {
    let src = "static const int table[4] = {1,2,3,4}; \
               int main(void) { int *p = (int *)table; *p = 9; return 0; }";
    match build_and_run_outcome(src, "const_store") {
        RunOutcome::Signal(_) => {}
        other => panic!("store into const storage must fault, got {other:?}"),
    }
    let src = "static const int table[4] = {1,2,3,4}; \
               int main(void) { return table[3] == 4 ? 0 : 1; }";
    assert_eq!(build_and_run(src, "const_read"), 0);
    // A named section in the read-only family maps the same way.
    let src = "static const int t __attribute__((section(\"myro\"), used)) = 5; \
               int main(void) { int *p = (int *)&t; *p = 9; return 0; }";
    match build_and_run_outcome(src, "named_const_store") {
        RunOutcome::Signal(_) => {}
        other => panic!("store into a read-only named section must fault, got {other:?}"),
    }
    #[cfg(feature = "inline-asm")]
    {
        // The multi-TU link path enforces it too; a signal surfaces as a
        // `None` exit code, which `link_run_capture` reports as -1.
        let (code, _) = link_run_capture(
            "static const int table[4] = {1,2,3,4}; \
         int main(void) { int *p = (int *)table; *p = 9; return 0; }",
            "const_store_linked",
        );
        assert_eq!(code, -1, "linked-image const store must die on a signal");
    }
}

/// The fault that ends a fixture must not depend on the spawning
/// thread's mask: `exec` keeps the mask, and a blocked `SIGBUS` stays
/// pending while the kernel restarts the faulting store, so the fixture
/// spins at 100% CPU. Bounded so a regression reports instead of
/// wedging the run.
#[test]
fn faulting_fixture_dies_with_the_fault_signal_blocked() {
    use std::os::unix::process::ExitStatusExt;

    let src = "static const int table[4] = {1,2,3,4}; \
               int main(void) { int *p = (int *)table; *p = 9; return 0; }";
    let program = Compiler::new(super::with_prelude(src))
        .compile()
        .expect("compile");
    let bytes = emit_native(&program, Target::MacOSAarch64).expect("emit_native");
    let path = super::unique_temp_path("badc-test", "const_store_blocked", ".bin");
    std::fs::write(&path, &bytes).expect("write temp file");
    set_executable(&path);

    let saved = super::signals::block_on_this_thread(super::signals::STORE_TO_READ_ONLY);
    let spawned = super::image_command(&path).spawn();
    super::signals::set_thread_mask(&saved);

    let mut child = spawned.expect("spawn the produced binary");
    let status = super::wait_within(&mut child, std::time::Duration::from_secs(20));
    let _ = std::fs::remove_file(&path);
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        panic!("the faulting store restarted instead of terminating the fixture");
    };
    assert_eq!(status.signal(), Some(super::signals::STORE_TO_READ_ONLY));
}

/// A const pointer object initialized with another unit's symbol folds
/// at `-O` to that symbol's address plus the displacement; the bound
/// reference the fold records must reach the emitter under the fold's
/// own value id, with the addend applied.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn const_pointer_to_extern_object_folds_across_units() {
    use crate::{CompileOptions, Program};
    const UNIT_A: &str = "\
extern int shared[4];\n\
static int *const third = &shared[2];\n\
int main(void) { return *third == 30 ? 0 : 1; }\n";
    const UNIT_B: &str = "int shared[4] = {10, 20, 30, 40};\n";
    let compile = |src: &str| -> Program {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::MacOSAarch64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let (a, b) = (compile(UNIT_A), compile(UNIT_B));
    let bytes = super::link_executable_with_runtime_multi(
        &[&a, &b],
        Target::MacOSAarch64,
        NativeOptions::default().with_optimize(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));
    let path = super::unique_temp_path("badc-test", "const_ptr_extern_fold", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
    }
    set_executable(&path);
    let output = super::output_when_not_busy(|| super::image_command(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0));
}

/// C11 6.7.5: 8 and 16 KiB objects, the widest a Mach-O image keeps, land on
/// their boundary through the single image, the executable and two units.
#[test]
fn over_aligned_objects_keep_their_alignment() {
    let (defs, main) = super::over_aligned_objects_units(Target::MacOSAarch64);
    let one = format!("{defs}{main}");
    let got = build_and_run_outcome(&one, "over_aligned_single");
    assert!(got.matches(0), "single image: {got:?}");
    #[cfg(feature = "inline-asm")]
    {
        use crate::CompileOptions;
        assert_eq!(link_run_capture(&one, "over_aligned_linked").0, 0, "linked");
        let compile = |src: &str| {
            let opts = CompileOptions::default().with_no_entry_point(true);
            Compiler::with_options(src.to_string(), Target::MacOSAarch64, opts)
                .compile()
                .unwrap_or_else(|e| panic!("compile: {e}"))
        };
        let bytes = super::link_executable_with_runtime_multi(
            &[&compile(main), &compile(&defs)],
            Target::MacOSAarch64,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("link two units: {e}"));
        let path = super::unique_temp_path("badc-test", "over_aligned_two_units", ".bin");
        std::fs::write(&path, &bytes).expect("write temp file");
        set_executable(&path);
        let output = super::output_when_not_busy(|| super::image_command(&path));
        let _ = std::fs::remove_file(&path);
        assert_eq!(output.status.code(), Some(0), "two units");
    }
}

/// An `extern` declaration of an object aligned past what the image keeps
/// places nothing, so an image that never defines it builds.
#[test]
fn an_extern_declaration_past_the_images_alignment_builds() {
    let src = "struct big { _Alignas(32768) char c; };\n\
               extern struct big never_defined;\n\
               int main(void) { return 0; }\n";
    let got = build_and_run_outcome(src, "extern_past_limit_single");
    assert!(got.matches(0), "single image: {got:?}");
    #[cfg(feature = "inline-asm")]
    assert_eq!(
        link_run_capture(src, "extern_past_limit_linked").0,
        0,
        "linked"
    );
}

#[test]
fn bss_segregation_maps_and_zero_fills() {
    // With segregation on, wholly-zero globals leave `__data` for the
    // `__DATA` segment's `vmsize > filesize` zero-fill tail. The array
    // is larger than the page padding, so without the vmsize tail its
    // trailing reads fault; the pointer initializer must also resolve
    // to the global's runtime address in the tail.
    let opts = NativeOptions {
        bss_segregate: true,
        ..NativeOptions::default()
    };
    let src = "static long zeros[4096]; long *const p = &zeros[3000]; \
               int main(void){ int ok = 1; \
               for (int i = 0; i < 4096; i++) ok &= (zeros[i] == 0); \
               zeros[3000] = 99; ok &= (zeros[3000] == 99); \
               ok &= (p == &zeros[3000]); ok &= (*p == 99); \
               return ok ? 0 : 1; }";
    match build_and_run_outcome_with_options(src, "bss_segregate", opts) {
        RunOutcome::Exit(0) => {}
        other => panic!("segregated .bss program must exit 0, got {other:?}"),
    }
}

/// Executed companion to the `-mstrict-align` marshalling encoding
/// checks: composing an eightbyte or HFA member from narrower accesses
/// must reproduce the value the whole-width load would have read. Every
/// aggregate here has alignment 1 and sits at an odd address, so each
/// access the marshalling emits is under-aligned at its natural width.
/// Covers the caller-side argument gather (direct and indirect calls,
/// integer eightbytes, HFA members, System V SSE eightbytes), the
/// by-value return gather, and the oversize by-stack / indirect-result
/// transfers.
#[test]
fn strict_align_marshals_an_under_aligned_aggregate() {
    const SRC: &str = "struct __attribute__((packed)) P9 { char c; int a, b; };\n\
         struct __attribute__((packed)) H2 { float a, b; };\n\
         struct __attribute__((packed)) P25 { char c; long a, b, d; };\n\
         static int sum_of(const char *p, int n) {\n\
         \tint s = 0;\n\
         \tfor (int i = 0; i < n; i++) s += (int)(unsigned char)p[i];\n\
         \treturn s;\n\
         }\n\
         static int bytes_equal(const char *x, const char *y, int n) {\n\
         \tfor (int i = 0; i < n; i++) if (x[i] != y[i]) return 0;\n\
         \treturn 1;\n\
         }\n\
         int sink_p(struct P9 v) { return sum_of((const char *)&v, (int)sizeof v); }\n\
         int sink_h(struct H2 v) { return sum_of((const char *)&v, (int)sizeof v); }\n\
         int sink_big(struct P25 v) { return sum_of((const char *)&v, (int)sizeof v); }\n\
         struct P9 fetch_p(struct P9 *q) { return *q; }\n\
         struct H2 fetch_h(struct H2 *q) { return *q; }\n\
         struct P25 fetch_big(struct P25 *q) { return *q; }\n\
         int (*volatile vp)(struct P9) = sink_p;\n\
         int (*volatile vh)(struct H2) = sink_h;\n\
         int main(void) {\n\
         \tchar buf[80];\n\
         \tchar *raw = buf + 1;\n\
         \tfor (int i = 0; i < 79; i++) raw[i] = (char)(i * 7 + 3);\n\
         \tstruct P9 *p = (struct P9 *)raw;\n\
         \tstruct H2 *h = (struct H2 *)(raw + 32);\n\
         \tstruct P25 *b = (struct P25 *)(raw + 40);\n\
         \tif (sink_p(*p) != sum_of(raw, (int)sizeof *p)) return 1;\n\
         \tif (sink_h(*h) != sum_of(raw + 32, (int)sizeof *h)) return 2;\n\
         \tif (sink_big(*b) != sum_of(raw + 40, (int)sizeof *b)) return 3;\n\
         \tif (vp(*p) != sum_of(raw, (int)sizeof *p)) return 4;\n\
         \tif (vh(*h) != sum_of(raw + 32, (int)sizeof *h)) return 5;\n\
         \tstruct P9 rp = fetch_p(p);\n\
         \tstruct H2 rh = fetch_h(h);\n\
         \tstruct P25 rb = fetch_big(b);\n\
         \tif (!bytes_equal((const char *)&rp, raw, (int)sizeof rp)) return 6;\n\
         \tif (!bytes_equal((const char *)&rh, raw + 32, (int)sizeof rh)) return 7;\n\
         \tif (!bytes_equal((const char *)&rb, raw + 40, (int)sizeof rb)) return 8;\n\
         \treturn 42;\n\
         }\n";
    for &optimize in super::optimization_levels() {
        let opts = NativeOptions {
            strict_align: true,
            optimize,
            ..NativeOptions::default()
        };
        match build_and_run_outcome_with_options(SRC, "strict_align_marshal", opts) {
            RunOutcome::Exit(42) => {}
            other => panic!("strict-align marshalling (optimize={optimize}): {other:?}"),
        }
    }
}

#[test]
fn strict_align_splits_every_access_to_an_under_aligned_object() {
    for &optimize in super::optimization_levels() {
        let opts = NativeOptions {
            strict_align: true,
            optimize,
            ..NativeOptions::default()
        };
        let src = super::alignment::UNDER_ALIGNED;
        match build_and_run_outcome_with_options(src, "strict_align_places", opts) {
            RunOutcome::Exit(42) => {}
            other => panic!("strict-align places (optimize={optimize}): {other:?}"),
        }
    }
}

/// Executed companion to the under-aligned member-access encoding
/// check: composing a member, a bitfield storage unit or a float from
/// narrower accesses must reproduce the value the whole-width access
/// would have moved, in both directions. The object sits at an odd
/// address, so every access the lowering emits is under-aligned at its
/// natural width.
#[test]
fn strict_align_round_trips_an_under_aligned_member() {
    const SRC: &str = "struct __attribute__((packed)) P {\n\
         \tchar c;\n\
         \tint a;\n\
         \tlong b;\n\
         \tfloat f;\n\
         \tdouble d;\n\
         };\n\
         struct __attribute__((packed)) B { char c; unsigned x : 24; int y : 20; };\n\
         typedef long __attribute__((aligned(4))) l4;\n\
         struct R { int a; l4 b; };\n\
         int main(void) {\n\
         \tchar buf[96];\n\
         \tstruct P *p = (struct P *)(buf + 1);\n\
         \tstruct B *q = (struct B *)(buf + 33);\n\
         \tstruct R *r = (struct R *)(buf + 49);\n\
         \tfor (int i = 0; i < 95; i++) buf[i + 1] = (char)(i * 5 + 1);\n\
         \tp->a = -123456789;\n\
         \tp->b = -1234567890123456789L;\n\
         \tp->f = 12.5f;\n\
         \tp->d = -1e300;\n\
         \tif (p->a != -123456789) return 1;\n\
         \tif (p->b != -1234567890123456789L) return 2;\n\
         \tif (p->f != 12.5f) return 3;\n\
         \tif (p->d != -1e300) return 4;\n\
         \tp->a += 1;\n\
         \tif (p->a != -123456788) return 5;\n\
         \tq->c = 3;\n\
         \tq->x = 0xabcdef;\n\
         \tq->y = -12345;\n\
         \tif (q->c != 3 || q->x != 0xabcdefu || q->y != -12345) return 6;\n\
         \tq->x += 1;\n\
         \tif (q->x != 0xabcdf0u) return 7;\n\
         \tr->b = 0x1122334455667788L;\n\
         \tif (r->b != 0x1122334455667788L) return 8;\n\
         \t/* a too-wide store would reach the preceding member */\n\
         \tp->c = 0x5a;\n\
         \tp->a = 7;\n\
         \tif (p->c != 0x5a || p->a != 7) return 9;\n\
         \treturn 42;\n\
         }\n";
    for &optimize in super::optimization_levels() {
        let opts = NativeOptions {
            strict_align: true,
            optimize,
            ..NativeOptions::default()
        };
        match build_and_run_outcome_with_options(SRC, "strict_align_member", opts) {
            RunOutcome::Exit(42) => {}
            other => panic!("strict-align member access (optimize={optimize}): {other:?}"),
        }
    }
}

/// The AAPCS64 indirect-result copy addresses both endpoints through
/// scaled immediates, whose reach is 4095 bytes for the byte form and
/// 32760 for the eightbyte one. An aggregate past the narrower reach
/// must advance the base pointers instead of encoding an out-of-range
/// offset, and still return the caller's original buffer pointer.
/// Independent of `-mstrict-align`, which only lowers the unit width.
#[test]
fn oversize_by_value_return_advances_its_bases() {
    const SRC: &str = "struct Big { char x[8003]; };\n\
         struct Big fetch(struct Big *p) { return *p; }\n\
         int main(void) {\n\
         \tstatic struct Big src, out;\n\
         \tfor (int i = 0; i < 8003; i++) src.x[i] = (char)(i * 3 + 1);\n\
         \tout = fetch(&src);\n\
         \tfor (int i = 0; i < 8003; i++) if (out.x[i] != (char)(i * 3 + 1)) return 1;\n\
         \treturn 42;\n\
         }\n";
    for strict_align in [false, true] {
        let opts = NativeOptions {
            strict_align,
            ..NativeOptions::default()
        };
        match build_and_run_outcome_with_options(SRC, "oversize_ret", opts) {
            RunOutcome::Exit(42) => {}
            other => panic!("oversize by-value return (strict_align={strict_align}): {other:?}"),
        }
    }
}

#[test]
fn bss_segregation_coexists_with_thread_local() {
    // Zero-fill must be the segment's tail. `__thread_bss`/thread storage
    // already sits past `__data`, so regular bss is laid out past the
    // thread storage and addressed through `data_off_to_vaddr`. The second
    // `_Thread_local` has a non-zero block offset: the `.data` compaction
    // must not remap a TLS symbol's tls-image offset, or the TLV
    // descriptor points past the per-thread block and dyld aborts.
    let opts = NativeOptions {
        bss_segregate: true,
        ..NativeOptions::default()
    };
    let src = "_Thread_local int t0; _Thread_local int t1; \
               static long zeros[4096]; long *const p = &zeros[3000]; \
               int main(void){ int ok = 1; \
               for (int i = 0; i < 4096; i++) ok &= (zeros[i] == 0); \
               t0 = 5; t1 = 6; zeros[3000] = 9; \
               ok &= (t0 == 5); ok &= (t1 == 6); ok &= (zeros[3000] == 9); \
               ok &= (p == &zeros[3000]); ok &= (*p == 9); \
               return ok ? 0 : 1; }";
    match build_and_run_outcome_with_options(src, "bss_tls", opts) {
        RunOutcome::Exit(0) => {}
        other => panic!("segregated .bss with _Thread_local must exit 0, got {other:?}"),
    }
}

#[test]
fn thread_local_without_exit_binding_in_scope() {
    // `_Thread_local` with only `<stdio.h>` included: libSystem is
    // resolved through the `printf` import and no `exit` binding
    // exists. The TLV libSystem anchor must ride the dylib list, not
    // a forced `exit` import.
    let src = "#include <stdio.h>\n\
               _Thread_local int t = 5;\n\
               int main(void) { printf(\"%d\\n\", t); return t + 37; }\n";
    match build_and_run_outcome_bare(src, "tls_no_exit") {
        RunOutcome::Exit(42) => {}
        other => panic!("TLS without an `exit` binding must run, got {other:?}"),
    }
}

#[test]
fn thread_local_headerless_pulls_libsystem() {
    // No headers at all: no import resolves any dylib, so the TLV
    // anchor must add libSystem itself or dyld cannot bind
    // `__tlv_bootstrap` for the descriptors.
    let src = "_Thread_local int t = 5;\n\
               int main(void) { t = t + 37; return t; }\n";
    match build_and_run_outcome_bare(src, "tls_headerless") {
        RunOutcome::Exit(42) => {}
        other => panic!("header-free TLS must run, got {other:?}"),
    }
}

// ---- Every non-intrinsic op exercised end-to-end. ----

#[test]
fn add_subtract_multiply() {
    // 5 + 3 = 8, 10 - 4 = 6, 7 * 6 = 42 -- pick the last one.
    assert_eq!(build_and_run("int main() { return 7 * 6; }", "mul42"), 42);
    assert_eq!(build_and_run("int main() { return 5 + 3; }", "add"), 8);
    assert_eq!(build_and_run("int main() { return 100 - 58; }", "sub"), 42);
}

#[test]
fn integer_div_and_mod() {
    assert_eq!(build_and_run("int main() { return 84 / 2; }", "div"), 42);
    assert_eq!(build_and_run("int main() { return 100 % 9; }", "mod"), 1);
}

#[test]
fn comparison_returns_zero_or_one() {
    assert_eq!(build_and_run("int main() { return 5 < 7; }", "lt"), 1);
    assert_eq!(build_and_run("int main() { return 5 > 7; }", "gt"), 0);
    assert_eq!(build_and_run("int main() { return 5 == 5; }", "eq"), 1);
    assert_eq!(build_and_run("int main() { return 5 != 5; }", "ne"), 0);
}

#[test]
fn local_variable_round_trips() {
    let src = r#"
        int main() {
            int x;
            x = 41;
            x = x + 1;
            return x;
        }
    "#;
    assert_eq!(build_and_run(src, "local"), 42);
}

#[test]
fn if_else_routes_correctly() {
    let src = r#"
        int main() {
            int x;
            x = 10;
            if (x > 5) return 42;
            else return 7;
        }
    "#;
    assert_eq!(build_and_run(src, "ifelse"), 42);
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
    // 0+1+2+...+9 = 45
    assert_eq!(build_and_run(src, "while45"), 45);
}

#[test]
fn function_call_returns_value() {
    let src = r#"
        int square(int n) { return n * n; }
        int main() { return square(6) + square(2); }
    "#;
    // 6*6 + 2*2 = 40
    assert_eq!(build_and_run(src, "fncall"), 40);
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
    // 5! = 120
    assert_eq!(build_and_run(src, "fact"), 120);
}

// ---- libc intrinsics through the GOT. The cases here avoid string
//      literals; the data-segment fixtures further down cover that
//      path.

#[test]
fn exit_with_value() {
    // exit(N) lowers to a libc `_exit` call.
    assert_eq!(
        build_and_run("int main() { exit(7); return 0; }", "exit7"),
        7
    );
}

#[test]
fn malloc_returns_nonzero_pointer() {
    let src = r#"
        int main() {
            int *p;
            p = malloc(64);
            return p != 0;
        }
    "#;
    assert_eq!(build_and_run(src, "malloc-nonzero"), 1);
}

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
                return 42;
            }
            return 1;
        }
    "#;
    assert_eq!(build_and_run(src, "memset-cmp"), 42);
}

#[test]
fn argc_threads_through_main() {
    // No args passed -- argc should be 1 (just the binary path).
    let src = r#"
        int main(int argc, char **argv) { return argc; }
    "#;
    assert_eq!(build_and_run(src, "argc"), 1);
}

// ---- Fixture parity. Compile each named fixture through the native
//      pipeline and confirm the exit code matches what the VM would
//      have produced. The suite spans the data segment (string
//      literals, globals), function pointers, libc calls, and
//      multi-arg variadic shapes.

fn build_and_run_fixture(name: &str) -> RunOutcome {
    build_and_run_fixture_with_options(name, NativeOptions::default(), "")
}

fn build_and_run_fixture_with_options(name: &str, opts: NativeOptions, suffix: &str) -> RunOutcome {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push(name);
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let stem = name.trim_end_matches(".c");
    let program = match Compiler::new(super::with_prelude(&src)).compile() {
        Ok(p) => p,
        Err(e) => return RunOutcome::BuildError(format!("compile: {e}")),
    };
    link_sign_run(&program, &format!("{stem}{suffix}"), opts)
}

/// Build a fixture, sign it, run it with the given args, and return
/// the outcome. Like [`build_and_run_fixture`] but exposes the binary
/// to a `main(argc, argv)` it can act on.
fn build_and_run_fixture_with_args<I, S>(name: &str, args: I) -> RunOutcome
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push(name);
    let src =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let stem = name.trim_end_matches(".c");

    let program = match Compiler::new(src).compile() {
        Ok(p) => p,
        Err(e) => return RunOutcome::BuildError(format!("compile: {e}")),
    };
    let bytes = match emit_native(&program, Target::MacOSAarch64) {
        Ok(b) => b,
        Err(e) => return RunOutcome::BuildError(format!("emit_native: {e}")),
    };

    let bin_path = super::unique_temp_path("badc-test", stem, ".bin");
    {
        let mut f = std::fs::File::create(&bin_path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
    }
    set_executable(&bin_path);

    let args: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    let output = super::output_when_not_busy(|| {
        let mut cmd = super::image_command(&bin_path);
        cmd.args(&args);
        cmd
    });
    let _ = std::fs::remove_file(&bin_path);
    if let Some(code) = output.status.code() {
        RunOutcome::Exit(code)
    } else {
        use std::os::unix::process::ExitStatusExt;
        let signal = output.status.signal().unwrap_or(0);
        RunOutcome::Signal(signal)
    }
}

#[test]
fn file_io_natively() {
    // Native counterpart of `tests::programs::file_io`. The fixture
    // hard-codes the filename `test_dummy.txt`, resolved against the
    // CWD, so the binary runs in a per-process directory holding it.
    let cwd = super::unique_temp_path("badc-test", "file_io-cwd", "");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::write(cwd.join("test_dummy.txt"), "1234567890").unwrap();
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("file_io.c");
    let src = std::fs::read_to_string(&path).unwrap();
    let program = Compiler::new(src).compile().expect("compile file_io.c");
    let bytes = emit_native(&program, Target::MacOSAarch64).expect("emit_native");
    let bin_path = super::unique_temp_path("badc-test", "file_io", ".bin");
    std::fs::write(&bin_path, &bytes).unwrap();
    set_executable(&bin_path);

    let output = super::output_when_not_busy(|| {
        let mut cmd = super::image_command(&bin_path);
        cmd.current_dir(&cwd);
        cmd
    });
    let _ = std::fs::remove_file(&bin_path);
    let _ = std::fs::remove_dir_all(&cwd);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn getenv_value_natively() {
    // Set the env var the fixture reads, then exec. The binary
    // returns the first byte of the value, so 'V' (86) confirms the
    // libc getenv path threads through correctly.
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("getenv_value.c");
    let src = std::fs::read_to_string(&path).unwrap();
    let program = Compiler::new(src)
        .compile()
        .expect("compile getenv_value.c");
    let bytes = emit_native(&program, Target::MacOSAarch64).expect("emit_native");
    let bin_path = super::unique_temp_path("badc-test", "getenv", ".bin");
    std::fs::write(&bin_path, &bytes).unwrap();
    set_executable(&bin_path);

    let output = super::output_when_not_busy(|| {
        let mut cmd = super::image_command(&bin_path);
        cmd.env("C4RS_TEST_GETENV", "Vox");
        cmd
    });
    let _ = std::fs::remove_file(&bin_path);
    assert_eq!(output.status.code(), Some('V' as i32));
}

#[test]
fn original_c4_compiles_and_runs_hello_natively() {
    // Native counterpart of `tests::programs::original_c4_compiles_and_runs_hello`.
    // The native build of c4.c reads its first user argv entry as the
    // source file to compile-and-run; we hand it the absolute path to
    // the c4-subset self-host fixture and let c4.c (running natively)
    // parse + execute it. The expected output is "Hello 123" with
    // exit 0.
    //
    // Unlike the VM-side test, the native binary's argv[0] is set by
    // `Command::new` to the binary path -- so we only need to pass
    // the fixture's absolute path; c4.c does `--argc; ++argv;` itself.
    let outcome = build_and_run_fixture_with_args(
        "c4.c",
        [concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/c/c4_selfhost_hello.c"
        )],
    );
    assert!(
        matches!(outcome, RunOutcome::Exit(0)),
        "expected clean exit, got {outcome:?}"
    );
}

/// Stack arguments past the scaled offsets reach their slots, at -O0 and -O.
// Release-only: the call is large and its cost is in the emit.
#[test]
#[cfg_attr(debug_assertions, ignore = "release builds run it")]
fn far_stack_arguments_reach_their_slots() {
    let src = super::far_stack_args_source();
    for (opts, stem) in [
        (NativeOptions::default(), "far-stack-args"),
        #[cfg(feature = "optimizer")]
        (NativeOptions::new().with_optimize(), "far-stack-args-O"),
    ] {
        let outcome = build_and_run_outcome_with_options(&src, stem, opts);
        assert!(outcome.matches(42), "{stem}: {outcome:?}");
    }
}

/// An offset in an inline-asm reference counts from its symbol's own address,
/// in the single image and the linked executable.
#[test]
#[cfg(feature = "inline-asm")]
fn asm_offsets_count_from_the_symbols_own_address() {
    let src = format!("#define WITH_TLS 1\n{}", super::asm_region_edges_source());
    for opts in [
        NativeOptions::new(),
        #[cfg(feature = "optimizer")]
        NativeOptions::new().with_optimize(),
    ] {
        let outcome = build_and_run_outcome_with_options(&src, "asm-edges", opts);
        assert!(outcome.matches(0), "single image: {outcome:?}");
    }
    assert_eq!(link_run_capture(&src, "asm-edges-linked").0, 0, "linked");
}

/// A single-file image places the unit's asm: a call to a function a
/// file-scope block defines, and the address of it, of a label in a function
/// body and of a word in a file-scope data section, bind to them.
#[test]
#[cfg(feature = "assembler")]
fn asm_defined_names_bind_to_their_definitions() {
    let src = super::asm_defined_names_source();
    for opts in [
        NativeOptions::new(),
        #[cfg(feature = "optimizer")]
        NativeOptions::new().with_optimize(),
    ] {
        let outcome = build_and_run_outcome_with_options(src, "asm-defined", opts);
        assert!(outcome.matches(0), "{outcome:?}");
    }
}

/// A static slot naming what the unit's C does not define binds as a link binds it.
#[test]
#[cfg(feature = "assembler")]
fn a_slot_naming_what_the_unit_does_not_define_binds_to_it() {
    let src = super::named_slots_source();
    for opts in [
        NativeOptions::new(),
        #[cfg(feature = "optimizer")]
        NativeOptions::new().with_optimize(),
    ] {
        let outcome = build_and_run_outcome_with_options(src, "named-slots", opts);
        assert!(outcome.matches(0), "{outcome:?}");
    }
    assert_eq!(link_run_capture(src, "named-slots-linked").0, 0, "linked");
}

/// A single-file image reaches an imported object through its GOT slot, a C
/// read and an inline-asm address alike; an asm load or store in place is
/// refused, as the slot stands in for the object's address alone.
#[test]
#[cfg(feature = "inline-asm")]
fn asm_reaches_an_imported_object_through_its_slot() {
    for opts in [
        NativeOptions::new(),
        #[cfg(feature = "optimizer")]
        NativeOptions::new().with_optimize(),
    ] {
        let src = super::asm_library_object_source(1);
        let outcome = build_and_run_outcome_with_options(&src, "asm-import", opts.clone());
        assert!(outcome.matches(0), "{outcome:?}");
        for form in [2, 3] {
            let src = super::asm_library_object_source(form);
            let outcome = build_and_run_outcome_with_options(&src, "asm-import", opts.clone());
            assert!(
                matches!(&outcome, RunOutcome::BuildError(m)
                    if m.contains("uses the imported object `optind` in place")),
                "form {form}: {outcome:?}"
            );
        }
    }
}

/// A grouped section name past the 16 bytes of a Mach-O name field, cut
/// there inside a character, names the image's section by its whole
/// characters.
#[test]
fn a_long_section_name_is_cut_between_characters() {
    let src = "__attribute__((section(\"ab$aaaaaaaaaaaa\u{e9}\"), used)) int x = 1;\n\
               int main(void) { return x - 1; }\n";
    let outcome =
        build_and_run_outcome_with_options(src, "long-section-name", NativeOptions::default());
    assert!(outcome.matches(0), "{outcome:?}");
}

/// Asm text names a symbol as Mach-O spells it, and only a symbol takes
/// badc's name: `.pushsection __DATA,__badc_words` keeps its segment and
/// section names while `_pushed_word` is the C object `pushed_word`.
#[test]
#[cfg(feature = "assembler")]
fn a_pushed_section_keeps_its_segment_and_section_names() {
    let src = r#"
extern const int pushed_word[];
__asm__(".pushsection __DATA,__badc_words\n.globl _pushed_word\n.p2align 2\n"
        "_pushed_word: .long 42\n.popsection\n");
int main(void) { return pushed_word[0] == 42 ? 0 : 1; }
"#;
    let outcome =
        build_and_run_outcome_with_options(src, "pushed-section", NativeOptions::default());
    assert!(outcome.matches(0), "{outcome:?}");
}

/// A section attribute's or an asm directive's `segname,sectname[,type]` is
/// the image's section, which `getsectiondata` finds, in the segment named,
/// with a `cstring_literals` type.
#[test]
#[cfg(feature = "assembler")]
fn a_section_specifier_names_the_images_segment_and_section() {
    let src = r#"
#include <mach-o/getsect.h>
extern const struct mach_header_64 _mh_execute_header;
extern const int pushed[];
__asm__(".pushsection __DATA,__pushed,regular\n.globl _pushed\n.p2align 2\n"
        "_pushed: .long 3\n.popsection\n");
__attribute__((section("__DATA,__mine"), used)) int mine[2] = {7, 9};
__attribute__((section("__DATA_CONST,__ro"), used)) const long ro = 5;
__attribute__((section(" __TEXT , __strs , cstring_literals "), used))
static const char s1[] = "abc";
__attribute__((section("__TEXT,__strs,cstring_literals"), used)) static const char s2[] = "de";
static int within(const void *p, const char *seg, const char *sect) {
    unsigned long n = 0;
    const char *at = (const char *)getsectiondata(&_mh_execute_header, seg, sect, &n);
    return at && (const char *)p >= at && (const char *)p < at + n;
}
int main(void) {
    if (!within(mine, "__DATA", "__mine") || !within(&mine[1], "__DATA", "__mine"))
        return 1;
    if (!within(&ro, "__DATA_CONST", "__ro") || !within(pushed, "__DATA", "__pushed"))
        return 2;
    if (!within(s1, "__TEXT", "__strs") || !within(s2, "__TEXT", "__strs"))
        return 3;
    const struct section_64 *strs = getsectbyname("__TEXT", "__strs");
    if (!strs || (strs->flags & 0xff) != 2)
        return 4;
    return mine[1] + ro + pushed[0] == 17 ? 0 : 5;
}
"#;
    assert_eq!(link_run_capture(src, "mach-o-section-specifier").0, 0);
}

/// A function's `__TEXT,sect` section attribute is a code section of the
/// image, which `getsectiondata` finds and ld64's bounds delimit, as ld64
/// lays it out; the other code stays in `__text`.
#[test]
#[cfg(feature = "inline-asm")]
fn a_named_code_section_is_a_section_of_the_image() {
    let src = r#"
#include <dlfcn.h>
#include <mach-o/getsect.h>
#include <string.h>
extern const struct mach_header_64 _mh_execute_header;
extern char start[] __asm("section$start$__TEXT$__mytext");
extern char end[] __asm("section$end$__TEXT$__mytext");
__attribute__((section("__TEXT,__mytext"))) int f(void) { return 42; }
__attribute__((section("__TEXT,__mytext"))) int g(void) { return 7; }
static int within(const void *p, const char *sect) {
    unsigned long n = 0;
    const char *at = (const char *)getsectiondata(&_mh_execute_header, "__TEXT", sect, &n);
    return at && (const char *)p >= at && (const char *)p < at + n;
}
int main(void) {
    unsigned long n = 0;
    const char *at = (const char *)getsectiondata(&_mh_execute_header, "__TEXT", "__mytext", &n);
    if (at != start || at + n != end)
        return 1;
    if (!within((void *)f, "__mytext") || !within((void *)g, "__mytext"))
        return 2;
    if (within((void *)main, "__mytext") || !within((void *)main, "__text"))
        return 3;
    Dl_info info;
    if (!dladdr((void *)g, &info) || !info.dli_sname || strcmp(info.dli_sname, "g"))
        return 4;
    return f() + g() == 49 ? 0 : 5;
}
"#;
    assert_eq!(link_run_capture(src, "named-code-section").0, 0);
}

/// `<os/log.h>` calls its entry point as the SDK's macros do: the format in
/// `__TEXT,__oslogstring`, a `cstring_literals` section the log reader
/// finds it in, the arguments laid out, and `__dso_handle`, the image's
/// header, naming the caller.
#[test]
#[cfg(feature = "inline-asm")]
fn os_log_passes_the_image_header_and_an_oslogstring_format() {
    let src = r#"#include <os/log.h>
#include <mach-o/getsect.h>
#include <string.h>
extern const struct mach_header_64 _mh_execute_header;
static int calls, fail;
static void capture(void *dso, os_log_t log, os_log_type_t type, const char *fmt,
                    uint8_t *buf, uint32_t size) {
    static const os_log_type_t types[] = {OS_LOG_TYPE_DEFAULT, OS_LOG_TYPE_ERROR};
    static const uint8_t args[] = {0x00, 0x01, 0x00, 0x04, 42, 0, 0, 0};
    unsigned long n = 0;
    const char *strs = (const char *)getsectiondata(&_mh_execute_header, "__TEXT",
                                                    "__oslogstring", &n);
    if (dso != (void *)&_mh_execute_header || log != OS_LOG_DEFAULT || calls > 1 ||
        type != types[calls])
        fail |= 1;
    if (!strs || fmt < strs || fmt >= strs + n || strcmp(fmt, "value %d"))
        fail |= 2;
    if (size != sizeof args || memcmp(buf, args, size))
        fail |= 4;
    calls++;
}
#define _os_log_impl capture
#define _os_log_error_impl capture
int main(void) {
    os_log(OS_LOG_DEFAULT, "value %d", 42);
    os_log_error(OS_LOG_DEFAULT, "value %d", 42);
    const struct section_64 *s = getsectbyname("__TEXT", "__oslogstring");
    if (!s || (s->flags & 0xff) != 2)
        fail |= 8;
    return calls == 2 ? fail : 16;
}
"#;
    assert_eq!(link_run_capture(src, "os-log-image").0, 0);
}

/// A message logged through `<os/log.h>` reaches the unified log composed.
/// The image stays until the log is read: the reader takes the formats
/// from it.
#[cfg(feature = "inline-asm")]
#[test]
#[ignore = "reads the unified log with `log show`, which needs the admin group, \
            and waits on logd"]
fn os_log_messages_reach_the_unified_log_composed() {
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let subsystem = format!("org.badc.test.os-log.{}.{nanos}", std::process::id());
    let src = format!(
        r#"#include <os/log.h>
int main(void) {{
    os_log_t log = os_log_create("{subsystem}", "test");
    os_log(log, "plain");
    os_log(log, "default %d %s", 42, "str");
    os_log_with_type(log, OS_LOG_TYPE_DEFAULT, "public %{{public}}s", "pub");
    os_log_info(log, "info %ld", 5L);
    os_log_error(log, "error %c", 'x');
    return 0;
}}
"#
    );
    let path = link_image(&src, "os-log");
    let ran = super::output_when_not_busy(|| super::image_command(&path));
    let want = ["plain", "default 42 str", "public pub", "info 5", "error x"];
    let predicate = format!("subsystem == \"{subsystem}\"");
    let deadline = Instant::now() + Duration::from_secs(30);
    let logged = loop {
        let out = std::process::Command::new("/usr/bin/log")
            .args(["show", "--last", "5m", "--style", "compact", "--info"])
            .args(["--predicate", &predicate])
            .output()
            .expect("run log show");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let seen = |m: &str| {
            text.lines()
                .any(|l| l.ends_with(&format!("[{subsystem}:test] {m}")))
        };
        if want.iter().all(|m| seen(m)) || !out.status.success() || Instant::now() >= deadline {
            break (want.iter().all(|m| seen(m)), out.status, text);
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    let _ = std::fs::remove_file(&path);
    assert_eq!(ran.status.code(), Some(0));
    let (all, status, text) = logged;
    assert!(all, "log show ({status}) lacks some of {want:?}:\n{text}");
}

/// A `#pragma binding(data ...)` object the unit does not define is the C
/// library's: the image binds every reference to it, asm operands included,
/// and a definition under the binding's name is the unit's own object.
#[test]
#[cfg(feature = "inline-asm")]
fn a_data_binding_reaches_the_library_object_or_the_units_definition() {
    let imported = r#"
        #pragma binding(data libc::my_env, "_environ")
        extern char **my_env;
        int main(void) {
            char ***p;
            __asm__("adrp %0, _my_env\n\tadd %0, %0, :lo12:_my_env" : "=r"(p));
            return !(p == &my_env && *p == environ && environ[0] != 0);
        }
    "#;
    let defined = r#"
        #pragma binding(data libc::dup_env, "_environ")
        char **dup_env = (char **)0x1234;
        int main(void) { return dup_env != (char **)0x1234; }
    "#;
    for (src, stem) in [
        (imported, "data-binding-import"),
        (defined, "data-binding-def"),
    ] {
        for opts in [
            NativeOptions::default(),
            #[cfg(feature = "optimizer")]
            NativeOptions::new().with_optimize(),
        ] {
            let outcome = build_and_run_outcome_with_options(src, stem, opts);
            assert!(outcome.matches(0), "{stem}: {outcome:?}");
        }
    }
}

/// A single-file image is the unit: inline asm naming its definitions binds to them.
#[test]
#[cfg(feature = "assembler")]
fn asm_pcrel_reference_binds_to_the_units_definition() {
    let src = format!(
        "#define ASM_DATA_END 1\n{}",
        super::asm_pcrel_unit_definitions_source()
    );
    for (opts, stem) in [
        (NativeOptions::default(), "asm-pcrel-defs"),
        #[cfg(feature = "optimizer")]
        (NativeOptions::new().with_optimize(), "asm-pcrel-defs-O"),
    ] {
        let outcome = build_and_run_outcome_with_options(&src, stem, opts);
        assert!(outcome.matches(0), "{stem}: {outcome:?}");
    }
}

/// Under `-mgeneral-regs-only` the population count takes the
/// general-register reduction; the edge fixture checks every count against
/// its references at `-O0` and `-O`.
#[test]
fn bit_counts_without_fp_registers_run() {
    for (base, suffix) in [
        (NativeOptions::default(), "-gro"),
        #[cfg(feature = "optimizer")]
        (NativeOptions::new().with_optimize(), "-gro-O"),
    ] {
        let opts = NativeOptions {
            no_fp_regs: true,
            ..base
        };
        let outcome = build_and_run_fixture_with_options("builtin_bit_count_edges.c", opts, suffix);
        assert!(outcome.matches(0), "{suffix}: {outcome:?}");
    }
}

#[test]
#[cfg(feature = "assembler")]
fn fixture_parity() {
    let failures = super::parity_failures(&at_level(NATIVE_FIXTURES, false), |name, expected| {
        let outcome = build_and_run_fixture(name);
        (!outcome.matches(*expected))
            .then(|| format!("{name}: expected exit {expected}, got {outcome:?}"))
    });
    assert!(
        failures.is_empty(),
        "{} of {} native fixtures regressed:\n  {}",
        failures.len(),
        NATIVE_FIXTURES.len(),
        failures.join("\n  ")
    );
}

/// AAPCS64 / Win64: the libc return-register sign-extension
/// contract leaves the upper bits unspecified for sub-word
/// returns. `emit_extend_x19_for_return` / its x86_64 sibling
/// emit `sxtw` / `movsxd` after every libc call so an
/// `int`-returning libc fn (`atoi("-17")`) widens to i64
/// correctly. Run on every native lane (Mach-O / ELF / PE)
/// since each backend emits its own post-call extension and
/// the failure manifests differently per platform-libc pair.
#[test]
#[cfg(feature = "inline-asm")]
fn atoi_negative_sign_extends() {
    let outcome = build_and_run_fixture("atoi_negative.c");
    assert!(
        matches!(outcome, RunOutcome::Exit(0)),
        "atoi('-17') should sign-extend to -1 in i64, got {outcome:?}"
    );
}

/// `-O` parity for the macOS Mach-O backend: every fixture must
/// produce the same exit code with the optimizer enabled as
/// without. Mirrors `super::jit::fixture_parity_native_optimized`
/// so any optimizer regression specific to the Mach-O lowering
/// shows up here rather than only on the JIT lane.
#[test]
#[cfg(all(feature = "assembler", feature = "optimizer"))]
fn fixture_parity_native_optimized() {
    parity_under("-O", true, None);
}

/// The fixtures at both levels the way [`super::crowded`] compiles.
#[test]
#[cfg(feature = "assembler")]
fn fixture_parity_with_values_crowded_out() {
    parity_under("-O0c", false, Some((4, 6)));
    #[cfg(feature = "optimizer")]
    parity_under("-Oc", true, Some((4, 6)));
}

/// Every fixture at -O0 or -O, built under `label`, with the crowd bounds
/// of `crowd` when it gives them.
#[cfg(feature = "assembler")]
fn parity_under(label: &'static str, optimize: bool, crowd: Option<(usize, usize)>) {
    let failures = failures_under(NATIVE_FIXTURES, label, optimize, crowd);
    assert!(
        failures.is_empty(),
        "{} of {} native fixtures regressed under {label}:\n  {}",
        failures.len(),
        NATIVE_FIXTURES.len(),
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
#[test]
#[cfg(feature = "inline-asm")]
fn badc_fixtures() {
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

/// A `static __always_inline` `asm goto` whose `"i"` operand is a
/// parameter compiles only once inlined: out of line the operand is not
/// a link-time constant, so the section-data emit rejects it. -O inlines
/// it at the constant-argument call site, folding the operand, and routes
/// the two returns through a join-block phi. It is verified only at -O
/// since the out-of-line body is (correctly) unencodable at -O0.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn param_operand_asm_goto_inlines_at_opt() {
    let src = r#"
        static inline __attribute__((always_inline)) int
        branch(const int key) {
        #if defined(__x86_64__)
            __asm__ goto("jmp %l[yes]\n"
                         ".pushsection .discard.b,\"a\"\n"
                         ".long %c0\n"
                         ".popsection\n" : : "i"(key) : : yes);
        #elif defined(__aarch64__)
            __asm__ goto("b %l[yes]\n"
                         ".pushsection .discard.b,\"a\"\n"
                         ".long %c0\n"
                         ".popsection\n" : : "i"(key) : : yes);
        #else
            goto yes;
        #endif
            return 1;
        yes:
            return 2;
        }
        int main(void) { return branch(40) == 2 ? 42 : 0; }
    "#;
    let opts = NativeOptions::new().with_optimize();
    let outcome = build_and_run_outcome_with_options(src, "param_asm_goto", opts);
    assert!(
        outcome.matches(42),
        "param-operand asm-goto callee must inline and fold at -O, got {outcome:?}"
    );
}

/// A leaf returning an aggregate in the floating-point registers -- a
/// pair of doubles -- inlines at -O like one returned in the integer
/// pair: the splice writes the caller's return slot whatever the class
/// that delivers it out of line. The values pass through `volatile` so
/// nothing folds ahead of the splice, and a callee that writes its
/// by-value parameter leaves the caller's argument untouched.
#[test]
#[cfg(feature = "optimizer")]
fn register_class_aggregate_returns_inline_at_opt() {
    let src = r#"
        struct P { double x, y; };
        struct L { long a, b; };
        static inline struct P padd(struct P a, struct P b) {
            struct P r = { a.x + b.x, a.y + b.y };
            return r;
        }
        static inline struct L ladd(struct L a, struct L b) {
            a.a += b.a;
            a.b += b.b;
            return a;
        }
        int main(void) {
            volatile double d = 1.5;
            volatile long n = 5;
            struct P p = { d, d + 1 }, q = { d * 2, d * 3 };
            struct P s = padd(padd(p, q), q);
            struct L l = { n, n + 1 }, m = { n * 2, n * 3 };
            struct L t = ladd(ladd(l, m), m);
            if (l.a != 5 || l.b != 6) return 1;
            if (s.x != 7.5 || s.y != 11.5) return 2;
            if (t.a != 25 || t.b != 36) return 3;
            return 42;
        }
    "#;
    let opts = NativeOptions::new().with_optimize();
    let outcome = build_and_run_outcome_with_options(src, "regclass_agg_inline", opts);
    assert!(
        outcome.matches(42),
        "register-class aggregate returns must inline and compute at -O, got {outcome:?}"
    );
}

/// A caller that owns an `asm goto` (so it carries a `jump_table`) must
/// still absorb a multi-block `always_inline` callee. The callee is itself
/// an `asm goto` whose `%c0` section operand is a constant argument, so it
/// only folds to a link-time value when inlined into the caller; left out
/// of line the operand is a parameter and the section value is
/// non-constant, so the unit fails to encode. The multi-block splice
/// shifts the caller's own asm-goto `jump_table` row across the block-id
/// shift, so entering it for a caller that already holds one is safe.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn asm_goto_callee_inlines_into_asm_goto_caller() {
    let src = r#"
        static inline __attribute__((always_inline)) int
        branch(const int key) {
        #if defined(__x86_64__)
            __asm__ goto("jmp %l[yes]\n"
                         ".pushsection .discard.b,\"a\"\n"
                         ".long %c0\n"
                         ".popsection\n" : : "i"(key) : : yes);
        #elif defined(__aarch64__)
            __asm__ goto("b %l[yes]\n"
                         ".pushsection .discard.b,\"a\"\n"
                         ".long %c0\n"
                         ".popsection\n" : : "i"(key) : : yes);
        #else
            goto yes;
        #endif
            return 1;
        yes:
            return 2;
        }
        int caller_owns_asm_goto(int a) {
            int r = 0;
        #if defined(__x86_64__)
            __asm__ goto("test %0,%0\n\t"
                         "jnz %l[nz]" : : "r"(a) : : nz);
        #elif defined(__aarch64__)
            __asm__ goto("cbnz %w0, %l[nz]" : : "r"(a) : : nz);
        #else
            if (a) goto nz;
        #endif
            r = 10;
        nz:
            r += branch(40);
            return r;
        }
        int main(void) {
            return (caller_owns_asm_goto(0) == 12
                    && caller_owns_asm_goto(1) == 2) ? 42 : 0;
        }
    "#;
    let opts = NativeOptions::new().with_optimize();
    let outcome = build_and_run_outcome_with_options(src, "asm_goto_caller", opts);
    assert!(
        outcome.matches(42),
        "asm-goto callee must inline into an asm-goto caller and fold at -O, got {outcome:?}"
    );
}

/// End-to-end Mach-O dylib smoke test: compile a c5 source
/// that exports `answer()` returning 42 via `#pragma export`,
/// build it as a `.dylib` (MH_DYLIB + LC_ID_DYLIB + symbol-
/// table N_EXT|N_SECT entry), ad-hoc-sign it, then `dlopen`
/// + `dlsym` + call into it from the test process.
///
/// Verifies the entire shared-library pipeline -- including
/// that the Mach-O symbol-table entry's `n_value` is the
/// function's runtime VA, not its ent_pc identifier.
#[test]
fn dylib_export_dlopen_call_returns_42() {
    use crate::{NativeOptions, emit_native_with_options};
    use std::ffi::CString;
    use std::os::raw::{c_int, c_void};

    let src = "
        int answer() { return 42; }
        #pragma export(answer)
        int main() { return 0; }
    ";
    let program = Compiler::with_target(super::with_prelude(src), Target::MacOSAarch64)
        .compile()
        .expect("compile");
    let bytes = emit_native_with_options(
        &program,
        Target::MacOSAarch64,
        NativeOptions::new().with_shared_library(),
    )
    .expect("emit_native dylib");

    let path = super::unique_temp_path("badc-dylib", "export", ".dylib");
    std::fs::write(&path, &bytes).unwrap();

    unsafe extern "C" {
        fn dlopen(filename: *const std::os::raw::c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const std::os::raw::c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn dlerror() -> *const std::os::raw::c_char;
    }
    const RTLD_NOW: c_int = 2;

    let path_c = CString::new(path.to_str().unwrap()).unwrap();
    let answer_c = CString::new("answer").unwrap();
    let exit_code: c_int;
    unsafe {
        let handle = dlopen(path_c.as_ptr(), RTLD_NOW);
        if handle.is_null() {
            let err = dlerror();
            let msg = if err.is_null() {
                "(no message)".to_string()
            } else {
                std::ffi::CStr::from_ptr(err).to_string_lossy().into_owned()
            };
            let _ = std::fs::remove_file(&path);
            panic!("dlopen failed: {msg}");
        }
        let sym = dlsym(handle, answer_c.as_ptr());
        if sym.is_null() {
            let err = dlerror();
            let msg = if err.is_null() {
                "(no message)".to_string()
            } else {
                std::ffi::CStr::from_ptr(err).to_string_lossy().into_owned()
            };
            dlclose(handle);
            let _ = std::fs::remove_file(&path);
            panic!("dlsym(answer) failed: {msg}");
        }
        let answer: extern "C" fn() -> c_int = std::mem::transmute(sym);
        exit_code = answer();
        dlclose(handle);
    }
    let _ = std::fs::remove_file(&path);
    assert_eq!(exit_code, 42, "dylib export returned wrong value");
}

/// The symbols this process publishes for the shared library below to
/// bind against. `#[used]` keeps each in the executable's export table
/// -- the scope a flat-namespace bind resolves against -- past the
/// linker's dead-strip; a function needs a `#[used]` reference of its
/// own since the attribute applies to statics.
#[used]
#[unsafe(no_mangle)]
pub static badc_host_var: std::os::raw::c_int = 0x5eed;

#[unsafe(no_mangle)]
pub extern "C" fn badc_host_fn() -> std::os::raw::c_int {
    0xbeef
}

#[used]
static BADC_HOST_FN_KEEP: extern "C" fn() -> std::os::raw::c_int = badc_host_fn;

/// A shared library reads a data symbol only the host defines. The read
/// has to reach the host's object; binding it to the library's own call
/// stub returns the stub's instruction bytes instead, which no
/// diagnostic catches -- the load succeeds and the value is wrong. The
/// paired call proves the stub path still works.
#[test]
fn dylib_reads_host_data_symbol_through_its_import_slot() {
    use crate::NativeOptions;
    use std::ffi::CString;
    use std::os::raw::{c_int, c_void};

    let src = "
        extern int badc_host_var;
        extern int badc_host_fn(void);
        #pragma export(read_host_var)
        int read_host_var(void) { return badc_host_var; }
        #pragma export(call_host_fn)
        int call_host_fn(void) { return badc_host_fn(); }
    ";
    let program = Compiler::with_target(src.to_string(), Target::MacOSAarch64)
        .compile()
        .expect("compile");
    let bytes =
        super::link_shared_library(&program, Target::MacOSAarch64, NativeOptions::default())
            .expect("link shared library");

    let path = super::unique_temp_path("badc-dylib", "host-data", ".dylib");
    std::fs::write(&path, &bytes).unwrap();

    unsafe extern "C" {
        fn dlopen(filename: *const std::os::raw::c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const std::os::raw::c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
        fn dlerror() -> *const std::os::raw::c_char;
    }
    // RTLD_NOW | RTLD_GLOBAL: bind every reference up front so a
    // misrouted one shows up here rather than at first use.
    const RTLD_NOW_GLOBAL: c_int = 2 | 8;

    let path_c = CString::new(path.to_str().unwrap()).unwrap();
    let fail = |what: &str| -> String {
        let err = unsafe { dlerror() };
        let msg = if err.is_null() {
            "(no message)".to_string()
        } else {
            unsafe { std::ffi::CStr::from_ptr(err) }
                .to_string_lossy()
                .into_owned()
        };
        format!("{what}: {msg}")
    };
    let (read_var, call_fn);
    unsafe {
        let handle = dlopen(path_c.as_ptr(), RTLD_NOW_GLOBAL);
        if handle.is_null() {
            let msg = fail("dlopen");
            let _ = std::fs::remove_file(&path);
            panic!("{msg}");
        }
        let r = dlsym(handle, c"read_host_var".as_ptr());
        let c = dlsym(handle, c"call_host_fn".as_ptr());
        if r.is_null() || c.is_null() {
            let msg = fail("dlsym");
            dlclose(handle);
            let _ = std::fs::remove_file(&path);
            panic!("{msg}");
        }
        let rf: extern "C" fn() -> c_int = std::mem::transmute(r);
        let cf: extern "C" fn() -> c_int = std::mem::transmute(c);
        read_var = rf();
        call_fn = cf();
        dlclose(handle);
    }
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        read_var, badc_host_var,
        "the data import read {read_var:#x} instead of the host's object",
    );
    assert_eq!(call_fn, 0xbeef, "the call import returned {call_fn:#x}");
}

/// A direct emission takes the executable form and the Mach-O container
/// options `NativeOptions` names, as a link takes them from `ImageOptions`:
/// a freestanding ELF executable asks for no program interpreter, and a
/// Mach-O shared library under `bundle` is file type `MH_BUNDLE`.
#[test]
fn direct_emission_takes_the_image_form() {
    let program = Compiler::new(String::from("int main(void) { return 0; }"))
        .compile()
        .expect("compile");
    let emit = |target, opts| emit_native_with_options(&program, target, opts).expect("emit");
    let interpreted = |elf: &[u8]| {
        let at =
            |o: usize, n: usize| (0..n).fold(0usize, |v, k| v | (elf[o + k] as usize) << (8 * k));
        let (phoff, size, count) = (at(0x20, 8), at(0x36, 2), at(0x38, 2));
        (0..count).any(|i| at(phoff + i * size, 4) == 3)
    };
    assert!(interpreted(&emit(
        super::test_elf_target(),
        NativeOptions::default()
    )));
    let free = NativeOptions {
        exec_form: crate::ExecForm::Freestanding,
        ..NativeOptions::default()
    };
    assert!(!interpreted(&emit(super::test_elf_target(), free)));
    let file_type = |macho: &[u8]| u32::from_le_bytes(macho[12..16].try_into().expect("header"));
    assert_eq!(
        file_type(&emit(Target::MacOSAarch64, NativeOptions::default())),
        2
    );
    let dylib = NativeOptions {
        output_kind: crate::OutputKind::SharedLibrary,
        ..NativeOptions::default()
    };
    let mut bundle = dylib.clone();
    bundle.mach_o.bundle = true;
    assert_eq!(file_type(&emit(Target::MacOSAarch64, dylib)), 6);
    assert_eq!(file_type(&emit(Target::MacOSAarch64, bundle)), 8);
}

/// A relocatable object's listing names each instruction's source line, as
/// the line program places it, and no line for a label or section header;
/// the map has one entry per line of the text.
#[cfg(feature = "listing")]
#[test]
fn the_listing_names_each_instructions_source_line() {
    let src = "int f(int x)\n{\n    int y = x * 3;\n    return y + 1;\n}\n";
    for &target in super::ELF_TARGETS {
        let options = crate::CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            listing: true,
            ..NativeOptions::default()
        };
        let e = crate::emit_native_reporting(program, target, opts, None).expect("emit");
        assert_eq!(
            e.listing.lines().count(),
            e.listing_lines.len(),
            "{target:?}"
        );
        assert!(!e.listing_files.is_empty(), "{target:?}");
        let lines: Vec<u32> = e.listing_lines.iter().flatten().map(|&(_, l)| l).collect();
        assert!(
            lines.iter().all(|l| (1..=5).contains(l)),
            "{target:?}: {lines:?}"
        );
        assert!(
            lines.contains(&3) && lines.contains(&4),
            "{target:?}: {lines:?}"
        );
        for (text, src) in e.listing.lines().zip(&e.listing_lines) {
            if text.is_empty() || text.ends_with(':') || text.contains(".section") {
                assert_eq!(*src, None, "{target:?}: {text}");
            }
        }
    }
}

/// Under `-O` the blocks of `return y;` hold no instruction of their own:
/// the value was computed before, and the return is the terminator. The
/// terminator carries its statement's position, so the line program and
/// the listing map the return's code to its line.
#[cfg(all(feature = "listing", feature = "optimizer"))]
#[test]
fn a_return_keeps_its_line_under_optimization() {
    let src = "int f(int x)\n{\n    int y = x * 3;\n    if (y > 10)\n        return 7;\n    \
               for (int i = 0; i < x; i++)\n        y += i;\n    return y;\n}\n";
    for &target in super::ELF_TARGETS {
        let options = crate::CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let program = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .expect("compile");
        let opts = NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            listing: true,
            optimize: true,
            ..NativeOptions::default()
        };
        let e = crate::emit_native_reporting(program, target, opts, None).expect("emit");
        let lines: alloc::collections::BTreeSet<u32> =
            e.listing_lines.iter().flatten().map(|&(_, l)| l).collect();
        assert!(
            lines.contains(&5) && lines.contains(&8),
            "{target:?}: {lines:?}"
        );
    }
}
