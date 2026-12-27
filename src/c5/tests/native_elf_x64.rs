//! End-to-end Linux/x86_64 ELF tests. Mirror of
//! [`super::native_elf`] (the Linux/aarch64 suite) for the x86_64
//! target.
//!
//! Gated to `linux + x86_64` because the produced binary is an ELF
//! that the host kernel must agree to load and execute. CI runs this
//! module on the `ubuntu-latest` runner (x86_64 by default); macOS
//! / arm64 / Windows lanes compile it out entirely.

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::io::Write;
use std::path::Path;
use std::process::Command;

#[cfg(feature = "inline-asm")]
use super::fixture_tables::BADC_FIXTURES;
#[cfg(any(
    feature = "assembler",
    all(feature = "optimizer", feature = "inline-asm")
))]
use super::fixture_tables::NATIVE_ELF_X64_FIXTURES;
#[cfg(feature = "assembler")]
use super::fixture_tables::at_level;
use crate::{Compiler, NativeOptions, Target, emit_native, emit_native_with_options};

#[derive(Debug)]
#[allow(dead_code)]
enum RunOutcome {
    Exit(i32),
    Signal(i32),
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

fn build_and_run(src: &str, stem: &str) -> i32 {
    match build_and_run_outcome(src, stem) {
        RunOutcome::Exit(c) => c,
        other => panic!("expected normal exit, got {other:?}"),
    }
}

fn build_and_run_outcome(src: &str, stem: &str) -> RunOutcome {
    build_and_run_outcome_with_options(src, stem, NativeOptions::default())
}

fn build_and_run_outcome_with_options(src: &str, stem: &str, opts: NativeOptions) -> RunOutcome {
    let program = match Compiler::new(super::with_prelude(src)).compile() {
        Ok(p) => p,
        Err(e) => return RunOutcome::BuildError(format!("compile: {e}")),
    };
    let bytes = match super::single_image_or_linked(&program, Target::LinuxX64, opts) {
        Ok(b) => b,
        Err(e) => return RunOutcome::BuildError(e),
    };

    let path = super::unique_temp_path("badc-elf64-test", stem, ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        // sync_all + retry-on-ETXTBUSY mirror the aarch64 module --
        // see [`super::native_elf::build_and_run_outcome`] for why.
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);

    let output = exec_with_retry(&path);
    let _ = std::fs::remove_file(&path);
    match output {
        Ok(o) => {
            if let Some(code) = o.status.code() {
                RunOutcome::Exit(code)
            } else {
                use std::os::unix::process::ExitStatusExt;
                let signal = o.status.signal().unwrap_or(0);
                RunOutcome::Signal(signal)
            }
        }
        Err(e) => panic!("could not exec the produced binary: {e}"),
    }
}

pub(super) fn exec_with_retry(path: &Path) -> std::io::Result<std::process::Output> {
    exec_with_retry_args(path, &[])
}

/// `exec_with_retry` for a caller that needs to configure the command
/// (environment, working directory). The closure is called afresh per
/// attempt because `Command` is consumed by `output`.
fn exec_with_retry_cmd(
    mut build: impl FnMut() -> super::ImageCommand,
) -> std::io::Result<std::process::Output> {
    let mut run = || build().output();
    for attempt in 0..10 {
        match run() {
            Ok(o) => return Ok(o),
            Err(e) if e.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(10 * (attempt + 1)));
            }
            Err(e) => return Err(e),
        }
    }
    run()
}

fn exec_with_retry_args(path: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    for attempt in 0..10 {
        match super::image_command(path).args(args).output() {
            Ok(o) => return Ok(o),
            Err(e) if e.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(10 * (attempt + 1)));
            }
            Err(e) => return Err(e),
        }
    }
    super::image_command(path).args(args).output()
}

pub(super) fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path).unwrap();
    let mut perms = meta.permissions();
    perms.set_mode(perms.mode() | 0o111);
    std::fs::set_permissions(path, perms).unwrap();
}

/// Build through the multi-object link path (ET_REL merge +
/// `write_native_image_from_merged`) and run the produced image.
/// Exercises the merged stream layout -- the direct
/// `emit_native` path above never produces a relro region.
#[cfg(feature = "inline-asm")]
fn link_and_run_outcome(src: &str, stem: &str) -> RunOutcome {
    let program = match Compiler::with_target(src.to_string(), Target::LinuxX64).compile() {
        Ok(p) => p,
        Err(e) => return RunOutcome::BuildError(format!("compile: {e}")),
    };
    let bytes = match super::link_executable_with_runtime(
        &program,
        Target::LinuxX64,
        NativeOptions::default(),
    ) {
        Ok(b) => b,
        Err(e) => return RunOutcome::BuildError(format!("link: {e}")),
    };
    let path = super::unique_temp_path("badc-elf64-test", stem, ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path);
    let _ = std::fs::remove_file(&path);
    match output {
        Ok(o) => {
            if let Some(code) = o.status.code() {
                RunOutcome::Exit(code)
            } else {
                use std::os::unix::process::ExitStatusExt;
                RunOutcome::Signal(o.status.signal().unwrap_or(0))
            }
        }
        Err(e) => panic!("could not exec the produced binary: {e}"),
    }
}

/// A relocated `const` initializer routes its unit's read-only
/// content to the relro region; after the loader's fixups the pages
/// are re-protected (PT_GNU_RELRO), so a store faults while a
/// writable global stays writable.
#[test]
#[cfg(feature = "inline-asm")]
fn relro_const_store_faults() {
    let decls = "const unsigned char tab[2048] = {7, 7, 7, 7};\n\
                 const char *const cp = \"hello\";\n\
                 int wglobal = 5;\n";
    let read = format!("{decls}int main(void) {{ return cp[0] == 'h' && tab[3] == 7 ? 0 : 1; }}");
    match link_and_run_outcome(&read, "relro_read") {
        RunOutcome::Exit(0) => {}
        other => panic!("relocated-pointer read must exit 0, got {other:?}"),
    }
    let tab_store =
        format!("{decls}int main(void) {{ *(unsigned char *)&tab[5] = 9; return tab[5]; }}");
    match link_and_run_outcome(&tab_store, "relro_tab_store") {
        RunOutcome::Signal(_) => {}
        other => panic!("store to relro const table must fault, got {other:?}"),
    }
    let slot_store = format!(
        "{decls}int main(void) {{ *(const char **)&cp = (const char *)tab; return cp == 0; }}"
    );
    match link_and_run_outcome(&slot_store, "relro_slot_store") {
        RunOutcome::Signal(_) => {}
        other => panic!("store to the relocated pointer slot must fault, got {other:?}"),
    }
    let control = format!("{decls}int main(void) {{ wglobal = 6; return wglobal == 6 ? 0 : 2; }}");
    match link_and_run_outcome(&control, "relro_control") {
        RunOutcome::Exit(0) => {}
        other => panic!("writable global must stay writable, got {other:?}"),
    }
}

/// The zero-filled thread-local storage past the template is in the block
/// variant II places below the thread pointer, through the direct image and
/// through a relocatable object's `.tbss`.
#[test]
fn zero_filled_thread_local_storage_runs() {
    let src = super::zero_filled_thread_local_source();
    assert_eq!(build_and_run(src, "zero_filled_tls"), 0);
    #[cfg(feature = "inline-asm")]
    match link_and_run_outcome(src, "zero_filled_tls_linked") {
        RunOutcome::Exit(0) => {}
        other => panic!("the linked image must exit 0, got {other:?}"),
    }
}

/// `leaq %P[var]` of a memory operand is the operand's address, held in its
/// register once the transfers ran: the address arrives in `%rax`, which
/// the `"+a"` operand's transfer then takes.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn lea_of_a_memory_operand_reads_its_address_register() {
    let src = "struct pair { unsigned long low, high; };\n\
        __attribute__((noinline)) struct pair *get(struct pair *p) { return p; }\n\
        int main(void) {\n\
            struct pair x = {1, 2};\n\
            struct pair *v = get(&x);\n\
            unsigned long lo = 5, hi = 6, got;\n\
            __asm__ volatile(\"leaq %P[var], %%rsi\\n\\tmovq %%rsi, %[got]\"\n\
                : [var] \"+m\"(*v), \"+a\"(lo), \"+d\"(hi), [got] \"=r\"(got) : : \"rsi\");\n\
            return got == (unsigned long)&x && lo == 5 && hi == 6 ? 0 : 1;\n\
        }\n";
    let opts = NativeOptions::default().with_optimize();
    let got = build_and_run_outcome_with_options(src, "lea_mem_operand", opts);
    assert!(matches!(got, RunOutcome::Exit(0)), "{got:?}");
}

// ---- Smoke tests -- mirror the aarch64 module's shapes. ----

/// [`super::ATEXIT_BY_ADDRESS`]: `atexit` is the C library member that
/// registers the handler under the image's `__dso_handle`.
#[test]
#[cfg(feature = "inline-asm")]
fn atexit_is_a_function_a_program_may_take_the_address_of() {
    assert_eq!(build_and_run(super::ATEXIT_BY_ADDRESS, "atexit-fn"), 0);
}

#[test]
fn return_42() {
    assert_eq!(build_and_run("int main() { return 42; }", "ret42"), 42);
}

#[test]
fn return_zero() {
    assert_eq!(build_and_run("int main() { return 0; }", "ret0"), 0);
}

#[test]
fn return_value_truncates_to_byte() {
    assert_eq!(build_and_run("int main() { return 257; }", "ret257"), 1);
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
    assert_eq!(build_and_run(src, "locals"), 42);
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
    assert_eq!(build_and_run(src, "while"), 45);
}

#[test]
fn function_call_returns_value() {
    let src = r#"
        int square(int n) { return n * n; }
        int main() { return square(6) + square(2); }
    "#;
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
    assert_eq!(build_and_run(src, "fact"), 120);
}

/// C99 5.1.2.2.3: a return from `main` calls `exit`, which flushes the
/// streams. The unit declares no `exit`, and its stdout is a pipe, so
/// `puts` buffers the line until then.
#[test]
fn main_return_flushes_stdout() {
    let src = "#include <stdio.h>\nint main(void) { puts(\"flushed\"); return 3; }\n";
    let program = Compiler::new(src.to_string()).compile().expect("compile");
    let bytes = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::default())
        .expect("emit");
    let path = super::unique_temp_path("badc-elf-x64-flush", "run", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec");
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "flushed\n");
}

/// A `#pragma binding(data ...)` object the unit does not define is the C
/// library's: the image binds every reference to it, asm operands included,
/// and a definition under the binding's name is the unit's own object.
#[test]
#[cfg(feature = "inline-asm")]
fn a_data_binding_reaches_the_library_object_or_the_units_definition() {
    let imported = r#"
        #pragma binding(data libc::my_env, "environ")
        extern char **my_env;
        int main(void) {
            char ***p;
            __asm__("lea my_env(%%rip), %0" : "=r"(p));
            return !(p == &my_env && *p == environ && environ[0] != 0);
        }
    "#;
    let defined = r#"
        #pragma binding(data libc::dup_env, "environ")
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

#[test]
fn printf_through_libc_got() {
    let src = r#"int main() { printf("%d\n", 42); return 0; }"#;
    assert_eq!(build_and_run(src, "printf"), 0);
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
                return 1;
            }
            return 0;
        }
    "#;
    assert_eq!(build_and_run(src, "malloc"), 1);
}

/// The full-runtime startup publishes the process environment vector
/// through `environ` (POSIX 8.3). `__c5_entry` reads envp off the initial
/// stack (`&argv[argc + 1]`) and assigns it; without that the global is
/// NULL and `environ[i]` faults. The self-contained `emit_native` stub
/// used by the fixture parity table does not link the runtime, so this is
/// linked through `link_executable_with_runtime` and run.
#[test]
#[cfg(feature = "inline-asm")]
fn environ_populated_through_runtime() {
    use crate::{CompileOptions, Compiler, NativeOptions, Target};
    // Compile for the exact link target with the driver's default
    // options (mirroring the CLI), no header prelude: the program's
    // `extern char **environ` resolves to the runtime's single
    // definition as a plain undefined reference.
    let program = Compiler::with_options(
        "extern char **environ; \
         int main(void) { \
             if (environ == 0) { return 1; } \
             int n = 0; \
             for (char **e = environ; *e != 0; e++) { n++; } \
             return n > 0 ? 0 : 2; \
         }"
        .to_string(),
        Target::LinuxX64,
        // `no_entry_point` matches the CLI's `-c` path: the program is a
        // relocatable unit, so `extern char **environ` stays an undefined
        // reference resolved at link against the runtime's definition,
        // rather than a tentative definition that would collide.
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .expect("compile environ program");
    let bytes =
        super::link_executable_with_runtime(&program, Target::LinuxX64, NativeOptions::default())
            .expect("link LinuxX64 with runtime");
    let path = super::unique_temp_path("badc-environ", "env", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec environ binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "environ must be non-null and non-empty under the full runtime",
    );
}

/// A `static` constructor runs before `main` (sets a global main
/// returns). Full link path: runtime.c walks the linker's `.init_array`.
#[test]
#[cfg(feature = "inline-asm")]
fn constructor_runs_before_main() {
    use crate::{Compiler, NativeOptions, Target};
    let program = Compiler::new(super::with_prelude(
        "static int g;\n\
         __attribute__((constructor)) static void ctor(void) { g = 42; }\n\
         int main(void) { return g; }\n",
    ))
    .compile()
    .expect("compile constructor program");
    let bytes =
        super::link_executable_with_runtime(&program, Target::LinuxX64, NativeOptions::default())
            .expect("link with runtime");
    let path = super::unique_temp_path("badc-ctor", "run", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec constructor binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(42),
        "the constructor must run before main and set the global",
    );
}

/// Constructor priority ordering plus a destructor firing at exit; the
/// stdout sequence pins the whole order.
#[test]
#[cfg(feature = "inline-asm")]
fn constructor_priority_and_destructor_order() {
    use crate::{Compiler, NativeOptions, Target};
    let program = Compiler::new(super::with_prelude(
        "#include <stdio.h>\n\
         __attribute__((constructor(102))) static void c2(void) { printf(\"c2\\n\"); }\n\
         __attribute__((constructor(101))) static void c1(void) { printf(\"c1\\n\"); }\n\
         __attribute__((constructor)) static void c3(void) { printf(\"c3\\n\"); }\n\
         __attribute__((destructor)) static void d1(void) { printf(\"d1\\n\"); }\n\
         int main(void) { printf(\"main\\n\"); return 0; }\n",
    ))
    .compile()
    .expect("compile ctor/dtor program");
    let bytes =
        super::link_executable_with_runtime(&program, Target::LinuxX64, NativeOptions::default())
            .expect("link with runtime");
    let path = super::unique_temp_path("badc-ctor-order", "run", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec ctor/dtor binary");
    let _ = std::fs::remove_file(&path);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        stdout, "c1\nc2\nc3\nmain\nd1\n",
        "constructors run priority-ascending then unprioritized, main, then the destructor at exit",
    );
}

// ---- Fixture parity. Same table as the aarch64 module so a drift
//      in either backend shows up as an arch-specific failure. ----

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
    build_and_run_outcome_with_options(&src, &format!("fixture-{stem}{suffix}"), opts)
}

/// glibc exports `strlcpy` and `strlcat` only above the version floor, so a
/// Linux image takes them from `libc/lib/string_ext.c`, which joins the link
/// because the fixture leaves them undefined. This builds the fixture
/// without the test prelude through the object-then-link writer.
#[test]
#[cfg(feature = "inline-asm")]
fn string_extensions_join_the_linux_link() {
    let src = super::load_fixture("self_declared_string_and_ctype_extensions.c");
    let program = super::compile_str_bare_for(&src, Target::LinuxX64);
    for opts in [
        NativeOptions::default(),
        #[cfg(feature = "optimizer")]
        NativeOptions::new().with_optimize(),
    ] {
        let bytes = super::link_executable_with_runtime(&program, Target::LinuxX64, opts)
            .expect("link the fixture");
        let path = super::unique_temp_path("badc-elf64-test", "string-ext-link", ".bin");
        {
            let mut f = std::fs::File::create(&path).expect("create temp file");
            f.write_all(&bytes).expect("write temp file");
            f.sync_all().expect("sync temp file");
        }
        set_executable(&path);
        let output = exec_with_retry(&path).expect("run the fixture");
        let _ = std::fs::remove_file(&path);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
    }
}

#[test]
#[cfg(feature = "assembler")]
fn fixture_parity() {
    let failures = super::parity_failures(
        &at_level(NATIVE_ELF_X64_FIXTURES, false),
        |name, expected| {
            let outcome = build_and_run_fixture(name);
            (!outcome.matches(*expected))
                .then(|| format!("{name}: expected exit {expected}, got {outcome:?}"))
        },
    );
    assert!(
        failures.is_empty(),
        "{} of {} ELF fixtures regressed:\n  {}",
        failures.len(),
        NATIVE_ELF_X64_FIXTURES.len(),
        failures.join("\n  ")
    );
}

/// A code-stream `.align` boundary above the section default is
/// accepted (it was rejected before the writers honored a raised text
/// alignment), and the executable PT_LOAD keeps p_offset == p_vaddr
/// modulo the page size, so the raised in-segment placement holds at
/// the mapped address. The absolute-boundary semantics are locked at
/// run time by the `inline_asm_x64_align_above_section.c` fixture.
#[test]
#[cfg(feature = "inline-asm")]
fn inline_asm_align_beyond_section_default_accepted() {
    let program = Compiler::new(super::with_prelude(
        "int main(void) { __asm__(\".align 64\"); return 0; }\n",
    ))
    .compile()
    .expect("compile");
    let bytes = emit_native(&program, Target::LinuxX64).expect("emit_native");
    let rd_u16 = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let rd_u64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_phoff = rd_u64(0x20) as usize;
    let e_phnum = rd_u16(0x38) as usize;
    use crate::badc_backend::object::elf_abi::PF_X;
    let mut exec_seen = false;
    for i in 0..e_phnum {
        let ph = e_phoff + i * 56;
        let p_type = u32::from_le_bytes(bytes[ph..ph + 4].try_into().unwrap());
        let p_flags = u32::from_le_bytes(bytes[ph + 4..ph + 8].try_into().unwrap());
        if p_type == 1 && p_flags & PF_X != 0 {
            let p_offset = rd_u64(ph + 8);
            let p_vaddr = rd_u64(ph + 16);
            assert_eq!(p_offset % 4096, p_vaddr % 4096, "offset/vaddr congruence");
            exec_seen = true;
        }
    }
    assert!(exec_seen, "no executable PT_LOAD");
}

/// When a dynamic import binds a versioned default symbol, the writer
/// wires DT_VERSYM / DT_VERNEED into `.dynamic` and must also give the
/// `.gnu.version` / `.gnu.version_r` payloads real section headers so
/// section-based tooling (readelf -V, objcopy) can find them. Ties the
/// expectation to DT_VERSYM so the check is non-vacuous only when the
/// host glibc actually resolves a versioned default.
#[test]
fn versioned_import_emits_gnu_version_section_headers() {
    use crate::badc_backend::object::elf_abi::{
        SHT_DYNAMIC, SHT_DYNSYM, SHT_GNU_VERNEED, SHT_GNU_VERSYM, SHT_STRTAB,
    };
    let src = super::load_fixture("elf_symbol_version_default.c");
    let program = Compiler::new(super::with_prelude(&src))
        .compile()
        .expect("compile");
    let bytes = emit_native(&program, Target::LinuxX64).expect("emit_native");
    let rd_u16 = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap());
    let rd_u32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd_u64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd_u64(0x28) as usize;
    let e_shnum = rd_u16(0x3C) as usize;
    let e_shstrndx = rd_u16(0x3E) as usize;
    let shdr = |i: usize| e_shoff + i * 64;
    let sh_name = |i: usize| rd_u32(shdr(i));
    let sh_type = |i: usize| rd_u32(shdr(i) + 4);
    let sh_offset = |i: usize| rd_u64(shdr(i) + 24) as usize;
    let sh_size = |i: usize| rd_u64(shdr(i) + 32) as usize;
    let sh_link = |i: usize| rd_u32(shdr(i) + 40) as usize;
    let sh_entsize = |i: usize| rd_u64(shdr(i) + 56);
    let shstr_off = sh_offset(e_shstrndx);
    let name_at = |noff: u32| -> String {
        let start = shstr_off + noff as usize;
        let len = bytes[start..].iter().position(|&b| b == 0).unwrap();
        String::from_utf8_lossy(&bytes[start..start + len]).into_owned()
    };
    // Does `.dynamic` carry DT_VERSYM (0x6fff_fff0)? If so, the payloads
    // exist and their section headers are required.
    let mut has_dt_versym = false;
    if let Some(dyn_i) = (0..e_shnum).find(|&i| sh_type(i) == SHT_DYNAMIC) {
        let (off, size) = (sh_offset(dyn_i), sh_size(dyn_i));
        let mut p = off;
        while p + 16 <= off + size {
            let d_tag = rd_u64(p);
            if d_tag == 0x6fff_fff0 {
                has_dt_versym = true;
                break;
            }
            if d_tag == 0 {
                break;
            }
            p += 16;
        }
    }
    if !has_dt_versym {
        return; // no versioned import resolved on this host
    }
    let versym = (0..e_shnum)
        .find(|&i| sh_type(i) == SHT_GNU_VERSYM)
        .expect("DT_VERSYM present but no SHT_GNU_versym header");
    let verneed = (0..e_shnum)
        .find(|&i| sh_type(i) == SHT_GNU_VERNEED)
        .expect("DT_VERNEED present but no SHT_GNU_verneed header");
    assert_eq!(name_at(sh_name(versym)), ".gnu.version");
    assert_eq!(name_at(sh_name(verneed)), ".gnu.version_r");
    assert_eq!(sh_entsize(versym), 2);
    assert_eq!(
        sh_type(sh_link(versym)),
        SHT_DYNSYM,
        "versym.sh_link -> .dynsym"
    );
    assert_eq!(sh_type(sh_link(verneed)), SHT_STRTAB);
    assert_eq!(name_at(sh_name(sh_link(verneed))), ".dynstr");
    assert_eq!(e_shstrndx, e_shnum - 1, "shstrtab must be the last section");

    // The version sections shift .text's index; the PLT .symtab's
    // function symbols (e.g. `main`) must name the shifted .text index,
    // not the pre-shift one, or a debugger / objdump attributes them to
    // the wrong section.
    use crate::badc_backend::object::elf_abi::SHT_SYMTAB;
    let text_idx = (0..e_shnum)
        .find(|&i| sh_type(i) == 1 && name_at(sh_name(i)) == ".text") // SHT_PROGBITS
        .expect(".text section present") as u16;
    let symtab = (0..e_shnum)
        .find(|&i| sh_type(i) == SHT_SYMTAB)
        .expect(".symtab present when a versioned import resolves");
    let (sym_off, sym_size) = (sh_offset(symtab), sh_size(symtab));
    let str_off = sh_offset(sh_link(symtab));
    let sym_name = |noff: u32| -> String {
        let start = str_off + noff as usize;
        let len = bytes[start..].iter().position(|&b| b == 0).unwrap();
        String::from_utf8_lossy(&bytes[start..start + len]).into_owned()
    };
    let mut saw_main = false;
    let mut p = sym_off;
    while p + 24 <= sym_off + sym_size {
        let st_name = rd_u32(p);
        let st_shndx = rd_u16(p + 6);
        if sym_name(st_name) == "main" {
            saw_main = true;
            assert_eq!(st_shndx, text_idx, "`main` st_shndx must name .text");
        }
        p += 24;
    }
    assert!(saw_main, "`main` must appear in the PLT .symtab");
}

/// Post-call sub-word extension on the libc return register.
/// See the matching test in `super::native::atoi_negative_sign_extends`.
/// The x86_64 ELF backend uses `movsxd` for `Sign32`; glibc
/// happens to zero the upper bits today but the contract isn't
/// binding.
#[test]
fn atoi_negative_sign_extends() {
    let outcome = build_and_run_fixture("atoi_negative.c");
    assert!(
        matches!(outcome, RunOutcome::Exit(0)),
        "atoi('-17') should sign-extend to -1 in i64, got {outcome:?}"
    );
}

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
    let failures = failures_under(NATIVE_ELF_X64_FIXTURES, label, optimize, crowd);
    assert!(
        failures.is_empty(),
        "{} of {} ELF/x64 fixtures regressed under {label}:\n  {}",
        failures.len(),
        NATIVE_ELF_X64_FIXTURES.len(),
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

/// Under -mno-red-zone, a frame with no pointer keeps the registers its
/// lowerings borrow in slots of its own: the fixtures whose -O code keeps
/// one in the red zone, which their committed snapshot shows as an access
/// below rsp, and the one written for the option run at -O with it.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn fixtures_that_borrow_below_rsp_run_without_a_red_zone() {
    let snapshots = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/asm");
    let borrows = |name: &&(&str, i32)| {
        let asm = snapshots.join(format!("{}.x64.asm", name.0.trim_end_matches(".c")));
        let below = |t: &str| t.starts_with("-0x") && t.ends_with("(%rsp)");
        std::fs::read_to_string(asm).is_ok_and(|a| a.split([' ', '\t', ',']).any(below))
    };
    let picked: Vec<(&str, i32)> = NATIVE_ELF_X64_FIXTURES
        .iter()
        .filter(|f| borrows(f) || f.0 == "frame_slots_without_a_red_zone.c")
        .copied()
        .collect();
    assert!(
        picked.len() >= 8,
        "{} fixtures borrow below rsp",
        picked.len()
    );
    let opts = NativeOptions {
        red_zone: false,
        ..NativeOptions::new().with_optimize()
    };
    let failures = super::parity_failures(&picked, |name, expected| {
        let outcome = build_and_run_fixture_with_options(name, opts.clone(), "-O-no-red-zone");
        (!outcome.matches(*expected)).then(|| {
            format!("{name} (-O -mno-red-zone): expected exit {expected}, got {outcome:?}")
        })
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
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

/// A `%c` RIP-relative operand whose `i`-class value arrives through an
/// always_inline helper's parameter resolves only under -O: the inliner
/// relocates the parameter cell into the caller and store-forwarding
/// carries the address into the asm input capture. gcc likewise
/// rejects the shape at -O0, so no -O0 parity entry exists.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn riprel_param_fixture_runs_under_optimize() {
    let outcome = build_and_run_fixture_with_options(
        "inline_asm_x64_riprel_param.c",
        NativeOptions::new().with_optimize(),
        "-O",
    );
    assert!(
        matches!(outcome, RunOutcome::Exit(42)),
        "expected exit 42, got {outcome:?}"
    );
}

/// An offset in an inline-asm reference counts from its symbol's own address,
/// in the single image and the linked executable, position-independent and placed.
#[test]
#[cfg(feature = "inline-asm")]
fn asm_offsets_count_from_the_symbols_own_address() {
    let src = format!("#define WITH_TLS 1\n{}", super::asm_region_edges_source());
    for opts in [
        NativeOptions::new(),
        #[cfg(feature = "optimizer")]
        NativeOptions::new().with_optimize(),
    ] {
        let outcome = build_and_run_outcome_with_options(&src, "asm-edges", opts.clone());
        assert!(outcome.matches(0), "single image: {outcome:?}");
        let linked = format!("#define WITH_WORDS 1\n{src}");
        let program = Compiler::with_target(super::with_prelude(&linked), Target::LinuxX64)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"));
        for form in [crate::ExecForm::Pie, crate::ExecForm::Placed] {
            let bytes = super::link_executable_with_runtime_as(
                &program,
                Target::LinuxX64,
                opts.clone(),
                form,
            )
            .unwrap_or_else(|e| panic!("link {form:?}: {e}"));
            let path = super::unique_temp_path("badc-elf64-test", "asm-edges-linked", ".bin");
            std::fs::write(&path, &bytes).expect("write temp file");
            set_executable(&path);
            let output = exec_with_retry(&path).expect("exec produced binary");
            let _ = std::fs::remove_file(&path);
            assert_eq!(output.status.code(), Some(0), "linked {form:?}");
        }
    }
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

/// A single-file image is the unit: inline asm naming its definitions binds to them.
#[test]
#[cfg(all(feature = "assembler", feature = "optimizer"))]
fn asm_pcrel_reference_binds_to_the_units_definition() {
    let src = format!(
        "#define FILE_SCOPE_ASM 1\n#define ASM_DATA_END 1\n{}",
        super::asm_pcrel_unit_definitions_source()
    );
    assert_eq!(build_and_run(&src, "asm-pcrel-defs"), 0);
    let opts = NativeOptions::new().with_optimize();
    let outcome = build_and_run_outcome_with_options(&src, "asm-pcrel-defs-opt", opts);
    assert!(outcome.matches(0), "{outcome:?}");
}

// ---- Standalone tests for fixtures that need argv / env / CWD
//      setup the parity harness can't provide. ----

#[test]
fn file_io_natively() {
    // The fixture opens `test_dummy.txt` relative to the CWD, so the
    // binary runs in a per-process directory holding that file.
    let cwd = super::unique_temp_path("badc-elf64-test", "file_io-cwd", "");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::write(cwd.join("test_dummy.txt"), "1234567890").unwrap();

    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("file_io.c");
    let src = std::fs::read_to_string(&path).unwrap();
    let program = Compiler::new(src).compile().expect("compile file_io.c");
    let bytes = emit_native(&program, Target::LinuxX64).expect("emit_native");
    let bin_path = super::unique_temp_path("badc-elf64-test", "file_io", ".bin");
    std::fs::write(&bin_path, &bytes).unwrap();
    set_executable(&bin_path);

    let output = (|| {
        for attempt in 0..10 {
            match super::image_command(&bin_path).current_dir(&cwd).output() {
                Ok(o) => return Ok(o),
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(10 * (attempt + 1)));
                }
                Err(e) => return Err(e),
            }
        }
        super::image_command(&bin_path).current_dir(&cwd).output()
    })()
    .expect("exec native binary");
    let _ = std::fs::remove_file(&bin_path);
    let _ = std::fs::remove_dir_all(&cwd);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn getenv_value_natively() {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("getenv_value.c");
    let src = std::fs::read_to_string(&path).unwrap();
    let program = Compiler::new(src)
        .compile()
        .expect("compile getenv_value.c");
    let bytes = emit_native(&program, Target::LinuxX64).expect("emit_native");
    let bin_path = super::unique_temp_path("badc-elf64-test", "getenv", ".bin");
    std::fs::write(&bin_path, &bytes).unwrap();
    set_executable(&bin_path);

    let output = (|| {
        for attempt in 0..10 {
            match super::image_command(&bin_path)
                .env("C4RS_TEST_GETENV", "Vox")
                .output()
            {
                Ok(o) => return Ok(o),
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(10 * (attempt + 1)));
                }
                Err(e) => return Err(e),
            }
        }
        super::image_command(&bin_path)
            .env("C4RS_TEST_GETENV", "Vox")
            .output()
    })()
    .expect("exec native binary");
    let _ = std::fs::remove_file(&bin_path);
    assert_eq!(output.status.code(), Some('V' as i32));
}

#[test]
fn original_c4_compiles_and_runs_hello_natively() {
    let mut path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push("c");
    path.push("c4.c");
    let src = std::fs::read_to_string(&path).unwrap();
    let program = Compiler::new(src).compile().expect("compile c4.c");
    let bytes = emit_native(&program, Target::LinuxX64).expect("emit_native");
    let bin_path = super::unique_temp_path("badc-elf64-test", "c4", ".bin");
    std::fs::write(&bin_path, &bytes).unwrap();
    set_executable(&bin_path);

    let output = exec_with_retry_args(
        &bin_path,
        &[concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/c/c4_selfhost_hello.c"
        )],
    )
    .expect("exec native binary");
    let _ = std::fs::remove_file(&bin_path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "c4 self-host failed:\nSTDOUT:\n{}\nSTDERR:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Two units with over-aligned thread-locals on Linux/x86_64: the images
/// are 24 and 80 bytes with 16- and 32-byte objects, so the second block
/// has to start on its alignment and the thread pointer offsets have to
/// take the block size rounded up to `p_align`. Both threads check the
/// addresses; `main` returns a bitmask of failures.
#[test]
#[cfg(feature = "inline-asm")]
fn over_aligned_thread_locals_across_units() {
    use crate::{CompileOptions, Program};

    const UNIT_MAIN: &str = "\
#include <dlfcn.h>\n\
typedef struct __attribute__((aligned(16))) { long a, b; } S16;\n\
_Thread_local S16 wa;\n\
_Thread_local char a;\n\
int check_other(void);\n\
static int check(void) {\n\
    int f = check_other();\n\
    if ((unsigned long)&wa & 15) f |= 1;\n\
    wa.a = 1; a = 2;\n\
    if (wa.a + a != 3) f |= 2;\n\
    return f;\n\
}\n\
static int *thread_main(int *arg) { return (int *)(long)check(); }\n\
int main(void) {\n\
    int *handle; int *create; int *join; long tid; int *retval;\n\
    int f = check();\n\
    handle = dlopen(0, 2);\n\
    create = dlsym(handle, \"pthread_create\");\n\
    join = dlsym(handle, \"pthread_join\");\n\
    create(&tid, 0, thread_main, 0);\n\
    join(tid, &retval);\n\
    return f | ((int)(long)retval << 4);\n\
}\n";

    const UNIT_OTHER: &str = "\
typedef struct __attribute__((aligned(32))) { long a, b, c, d; } S32;\n\
_Thread_local char b;\n\
_Thread_local S32 wb;\n\
_Thread_local char c;\n\
_Thread_local char d;\n\
int check_other(void) {\n\
    int f = 0;\n\
    if ((unsigned long)&wb & 31) f |= 4;\n\
    wb.a = 3; b = 1; c = 1; d = 1;\n\
    if (wb.a + b + c + d != 6) f |= 8;\n\
    return f;\n\
}\n";

    let compile = |src: &str| -> Program {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let prog_main = compile(UNIT_MAIN);
    let prog_other = compile(UNIT_OTHER);
    let bytes = super::link_executable_with_runtime_multi(
        &[&prog_main, &prog_other],
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));

    let path = super::unique_temp_path("badc-elf64-tls-align", "over_aligned_tls", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec produced binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "over-aligned thread-locals across units: failure mask {:?}",
        output.status.code()
    );
}

/// C11 6.7.5: 8 and 16 KiB objects land on their boundary through the single
/// image, the linked executable (PIE and placed) and a two-unit link.
#[test]
fn over_aligned_objects_keep_their_alignment() {
    let (defs, main) = super::over_aligned_objects_units(Target::LinuxX64);
    let one = format!("{defs}{main}");
    let got = build_and_run_outcome(&one, "over_aligned_single");
    assert!(got.matches(0), "single image: {got:?}");
    #[cfg(feature = "inline-asm")]
    {
        use crate::{CompileOptions, ExecForm};
        let run = |bytes: Vec<u8>, stem: &str| -> Option<i32> {
            let path = super::unique_temp_path("badc-elf64-overaligned", stem, ".bin");
            std::fs::write(&path, &bytes).expect("write temp file");
            set_executable(&path);
            let output = exec_with_retry(&path).expect("exec produced binary");
            let _ = std::fs::remove_file(&path);
            output.status.code()
        };
        let compile = |src: &str| {
            let opts = CompileOptions::default().with_no_entry_point(true);
            Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
                .compile()
                .unwrap_or_else(|e| panic!("compile: {e}"))
        };
        let program = compile(&one);
        for form in [ExecForm::Pie, ExecForm::Placed] {
            let bytes = super::link_executable_with_runtime_as(
                &program,
                Target::LinuxX64,
                NativeOptions::default(),
                form,
            )
            .unwrap_or_else(|e| panic!("link {form:?}: {e}"));
            assert_eq!(run(bytes, "over_aligned_linked"), Some(0), "{form:?}");
        }
        let bytes = super::link_executable_with_runtime_multi(
            &[&compile(main), &compile(&defs)],
            Target::LinuxX64,
            NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("link two units: {e}"));
        assert_eq!(run(bytes, "over_aligned_two_units"), Some(0), "two units");
    }
}

/// Cross-unit `extern _Thread_local` on Linux/x86_64. Two translation
/// units each define TLS storage; `main` reads its own and the other
/// unit's thread-locals both directly (extern) and through the defining
/// unit's accessors (local), then mutates one and re-reads it. Exercises
/// the merged-TLS layout, the `NT_BADC_ELF_TPOFF` note round-trip, the
/// PT_TLS alignment, and the branch-relaxation fixup bookkeeping (a TLS
/// access gated by a prior conditional read). `main` returns a bitmask
/// of failures, so exit 0 means every access resolved correctly.
#[test]
#[cfg(feature = "inline-asm")]
fn cross_unit_thread_local() {
    use crate::{CompileOptions, Program};

    const UNIT_A: &str = "\
_Thread_local int g_a = 11;\n\
_Thread_local int g_b = 22;\n\
int read_a(void) { return g_a; }\n\
int read_b(void) { return g_b; }\n\
void set_a(int v) { g_a = v; }\n";

    const UNIT_B: &str = "\
extern _Thread_local int g_a;\n\
extern _Thread_local int g_b;\n\
_Thread_local int g_c = 33;\n\
int read_a(void); int read_b(void); void set_a(int);\n\
int main(void) {\n\
    int f = 0;\n\
    if (g_a != 11) f |= 1;\n\
    if (g_b != 22) f |= 2;\n\
    if (g_c != 33) f |= 4;\n\
    if (read_a() != 11) f |= 8;\n\
    if (read_b() != 22) f |= 16;\n\
    set_a(99);\n\
    if (g_a != 99) f |= 32;\n\
    if (read_a() != 99) f |= 64;\n\
    return f;\n\
}\n";

    // Both units compile as relocatable objects (`-c` semantics:
    // no entry-point synthesis); the runtime supplies startup and calls
    // `main` by name. `programs[0]` (UNIT_B) names the entry.
    let compile = |src: &str| -> Program {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let prog_b = compile(UNIT_B);
    let prog_a = compile(UNIT_A);

    let bytes = super::link_executable_with_runtime_multi(
        &[&prog_b, &prog_a],
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));

    let path = super::unique_temp_path("badc-elf64-tls2", "cross_unit_tls", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec produced binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "cross-unit thread-local mismatch (failure bitmask in exit code)"
    );
}

/// An inline candidate that returns the address of an extern (cross-TU)
/// data object must keep that symbol reference after the splice. The
/// optimizer inlines `get_shared` into `main`; the spliced `ImmData`
/// has to resolve to `shared_value`, not the caller's local data base.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn cross_unit_inlined_extern_data_ref() {
    use crate::{CompileOptions, Program};

    const UNIT_A: &str = "long shared_value = 0x12345678;\n";

    const UNIT_B: &str = "\
extern long shared_value;\n\
static long *get_shared(void) { return &shared_value; }\n\
long read_shared(void) { long *p = get_shared(); return *p; }\n\
int main(void) { return (read_shared() == 0x12345678) ? 0 : 1; }\n";

    let compile = |src: &str| -> Program {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let prog_b = compile(UNIT_B);
    let prog_a = compile(UNIT_A);

    let bytes = super::link_executable_with_runtime_multi(
        &[&prog_b, &prog_a],
        Target::LinuxX64,
        NativeOptions::default().with_optimize(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));

    let path = super::unique_temp_path("badc-elf64-inl-extref", "cross_unit_inline_extref", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec produced binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "inlined extern-data reference resolved to the wrong symbol under -O"
    );
}

/// Two distinct extern data symbols both lower to `Inst::ImmData(0)`.
/// The value numbering must not merge them: each binds to a different
/// cross-TU symbol. `sym_a` is read in the entry block and `sym_b` only
/// in a dominated one; a merge makes the later reference read `sym_a`.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn cross_unit_address_values_keep_their_symbols() {
    use crate::{CompileOptions, Program};

    const UNIT_A: &str = "long sym_a = 100;\nlong sym_b = 7;\n";

    const UNIT_B: &str = "\
extern long sym_a;\n\
extern long sym_b;\n\
long combine(int c) { long r = sym_a; if (c) { r += sym_b; } return r; }\n\
int main(void) { return (combine(1) == 107) ? 0 : 1; }\n";

    let compile = |src: &str| -> Program {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let prog_b = compile(UNIT_B);
    let prog_a = compile(UNIT_A);

    let bytes = super::link_executable_with_runtime_multi(
        &[&prog_b, &prog_a],
        Target::LinuxX64,
        NativeOptions::default().with_optimize(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));

    let path = super::unique_temp_path("badc-elf64-addr-vn", "cross_unit_addr_vn", ".bin");
    {
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec produced binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "distinct extern data symbols were merged under -O"
    );
}

/// A foreign (system-cc) caller that keeps a live value in r13 across a
/// call into a badc-compiled callee must find it intact on return. r13
/// is callee-saved under System V AMD64. badc reserves r10 / r11 (both
/// caller-saved) as its fixed scratch, so r13 is an ordinary
/// callee-saved allocation target: the prologue / epilogue save and
/// restore it exactly when the allocator colors a value into it, via the
/// same callee-save loop that covers rbx / r12 / r14 / r15. The badc
/// callee here computes `x + <large immediate>`; whether r13 ends up
/// untouched or holding an allocated value, a miss in the save loop would
/// corrupt the caller's r13. The cc caller pins a sentinel in r13 across
/// the call via inline asm and checks it survives. Links a badc
/// relocatable object with a cc-compiled `main` through the system
/// `-mno-sse` (`NativeOptions::no_fp_regs`): a System V variadic callee's
/// prologue normally spills xmm0..xmm7 behind a `test al, al` gate.
/// Freestanding x86_64 environments fault on any XMM access and their
/// callers do not maintain the `al` convention, so under `no_fp_regs` the
/// object must contain neither the register stores (`movups`, 0f 11 84
/// 25 for the first slot) nor the gate (84 c0 0f 84); the default object
/// contains both. The psABI gives each of the eight SSE registers a
/// 16-byte slot, so the store is the full-width one.
#[test]
fn variadic_prologue_no_fp_regs_omits_xmm_save() {
    use crate::{CompileOptions, OutputKind};

    const SRC: &str = "int sum(int n, ...) {\n\
         \t__builtin_va_list ap;\n\
         \t__builtin_va_start(ap, n);\n\
         \tint t = 0;\n\
         \tfor (int i = 0; i < n; i++) t += __builtin_va_arg(ap, int);\n\
         \t__builtin_va_end(ap);\n\
         \treturn t;\n\
         }\n";
    let emit = |no_fp_regs: bool| -> Vec<u8> {
        let prog = Compiler::with_options(
            SRC.to_string(),
            Target::LinuxX64,
            CompileOptions::default().with_no_entry_point(true),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile variadic callee: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            no_fp_regs,
            ..NativeOptions::default()
        };
        emit_native_with_options(&prog, Target::LinuxX64, opts)
            .unwrap_or_else(|e| panic!("emit object (no_fp_regs={no_fp_regs}): {e}"))
    };
    let contains = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).any(|w| w == needle);

    // `movups %xmm0, disp(%rbp)`, the first save-area slot, at either
    // displacement width and with no `movsd` / `movss` prefix: a longer
    // needle than the bare opcode, which two bytes would match anywhere.
    let xmm_spill = |obj: &[u8]| {
        obj.windows(4).any(|w| {
            !matches!(w[0], 0xf2 | 0xf3 | 0x66)
                && w[1..3] == [0x0f, 0x11]
                && matches!(w[3], 0x45 | 0x85)
        })
    };
    let default_obj = emit(false);
    assert!(
        xmm_spill(&default_obj),
        "default object lacks the XMM spill"
    );
    assert!(
        contains(&default_obj, &[0x84, 0xc0, 0x74]),
        "default object lacks the al gate"
    );
    let no_fp_regs_obj = emit(true);
    assert!(
        !xmm_spill(&no_fp_regs_obj),
        "no_fp_regs object still contains XMM stores"
    );
    assert!(
        !contains(&no_fp_regs_obj, &[0x84, 0xc0, 0x0f, 0x84]),
        "no_fp_regs object still contains the al gate"
    );
}

/// driver, so it exercises the real ABI boundary the c5-to-c5 lanes
/// cannot.
#[test]
fn foreign_caller_r13_preserved() {
    use crate::{CompileOptions, OutputKind};

    // Locate a system C driver; without one the ABI boundary can't be
    // built, so skip rather than fail (the demo lanes cover it
    // where a compiler is present).
    let cc = host_cc();
    let Some(cc) = cc else {
        super::skip("no system C compiler");
        return;
    };

    const CALLEE: &str = "long badc_cb(long x) { return x + 0x1234567890ABL; }\n";
    let prog = Compiler::with_options(
        CALLEE.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_no_entry_point(true),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile callee: {e}"));
    let reloc = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::default()
    };
    let obj = emit_native_with_options(&prog, Target::LinuxX64, reloc)
        .unwrap_or_else(|e| panic!("emit callee object: {e}"));

    let obj_path = super::unique_temp_path("badc-elf64-r13", "callee_obj", ".bin");
    let main_path = super::unique_temp_path("badc-elf64-r13", "caller_main", ".c");
    let exe_path = super::unique_temp_path("badc-elf64-r13", "r13_exe", ".bin");
    std::fs::write(&obj_path, &obj).expect("write callee object");
    std::fs::write(
        &main_path,
        "extern long badc_cb(long);\n\
         int main(void) {\n\
         \tlong out;\n\
         \t__asm__ volatile(\"movq $0x1122334455667788, %%r13\" ::: \"r13\");\n\
         \tlong r = badc_cb(5);\n\
         \t__asm__ volatile(\"movq %%r13, %0\" : \"=r\"(out));\n\
         \treturn (out == 0x1122334455667788L && r == 5 + 0x1234567890ABL) ? 0 : 1;\n\
         }\n",
    )
    .expect("write caller main");

    let status = Command::new(cc)
        .arg(&main_path)
        .arg(&obj_path)
        .arg("-o")
        .arg(&exe_path)
        .status()
        .expect("invoke system C driver");
    assert!(
        status.success(),
        "system C driver failed to link badc object"
    );

    set_executable(&exe_path);
    let output = exec_with_retry(&exe_path).expect("run linked binary");
    let _ = std::fs::remove_file(&obj_path);
    let _ = std::fs::remove_file(&main_path);
    let _ = std::fs::remove_file(&exe_path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "foreign caller's r13 was clobbered by the badc callee (callee-save violation)"
    );
}

/// A 32-byte vector argument or result crosses a call in a ymm register,
/// counted with the xmm argument registers (System V AMD64 3.2.3 under
/// AVX, which the x86-64 baseline has): a cc-compiled `-mavx2` caller and
/// callee meet badc's at -O0 and -O. Each went through memory.
#[test]
#[cfg(feature = "inline-asm")]
fn ymm_vectors_cross_calls_with_cc() {
    let Some(cc) = host_cc() else {
        super::skip("no system C compiler");
        return;
    };
    const BADC: &str = "#include <immintrin.h>\n\
__m256i badc_mix(__m256i v, double d, __m128i k, __m256i w) {\n\
    __m256i s = _mm256_add_epi64(v, _mm256_set1_epi64x((long long)d));\n\
    return _mm256_xor_si256(s, _mm256_add_epi64(w, _mm256_zextsi128_si256(k)));\n\
}\n\
extern __m256i cc_mix(__m256i a, double d, __m256i b);\n\
long long badc_calls(long long x) {\n\
    __m256i r = cc_mix(_mm256_set1_epi64x(x), 2.0, _mm256_set_epi64x(4, 3, 2, 1));\n\
    return _mm256_extract_epi64(r, 0) + _mm256_extract_epi64(r, 3) * 1000;\n\
}\n";
    const MAIN: &str = "#include <immintrin.h>\n\
extern __m256i badc_mix(__m256i v, double d, __m128i k, __m256i w);\n\
extern long long badc_calls(long long x);\n\
__m256i cc_mix(__m256i a, double d, __m256i b) {\n\
    return _mm256_add_epi64(_mm256_add_epi64(a, b), _mm256_set1_epi64x((long long)(d * 10)));\n\
}\n\
int main(void) {\n\
    __m256i r = badc_mix(_mm256_set_epi64x(40, 30, 20, 10), 5.0, _mm_set_epi64x(7, 6),\n\
                         _mm256_set_epi64x(400, 300, 200, 100));\n\
    long long l[4];\n\
    _mm256_storeu_si256((__m256i *)l, r);\n\
    if (l[0] != (15 ^ 106) || l[1] != (25 ^ 207) || l[2] != (35 ^ 300) || l[3] != (45 ^ 400))\n\
        return 1;\n\
    return badc_calls(5) == (5 + 1 + 20) + (5 + 4 + 20) * 1000 ? 0 : 2;\n\
}\n";
    ymm_units_agree_with_cc(&cc, BADC, MAIN);
}

/// A structure or union whose only member is a 32-byte vector is that
/// vector to the calling convention (System V AMD64 3.2.3: SSE and three
/// SSEUP eightbytes), nested or not, and one of eight floats is MEMORY.
/// The wrappers went through memory, where a cc-compiled `-mavx2` unit
/// does not look.
#[test]
fn structures_of_one_ymm_vector_cross_calls_with_cc() {
    let Some(cc) = host_cc() else {
        super::skip("no system C compiler");
        return;
    };
    const TYPES: &str = "typedef float v8sf __attribute__((vector_size(32)));\n\
typedef double v4df __attribute__((vector_size(32)));\n\
typedef struct { v8sf v; } S;\n\
typedef union { v4df v; } U;\n\
typedef struct { S s; } N;\n\
typedef struct { float f[8]; } A;\n";
    const BADC: &str = "S badc_s(S a, int k, U b, N c, A d, S e) {\n\
    S r; r.v = a.v + c.s.v + e.v; r.v[0] += k + (float)b.v[3] + d.f[5]; return r;\n\
}\n\
extern U cc_u(U a, S b, double x);\n\
double badc_calls(double x) {\n\
    U a; a.v = (v4df){1, 2, 3, 4};\n\
    S b; b.v = (v8sf){1, 2, 3, 4, 5, 6, 7, 8};\n\
    U r = cc_u(a, b, x);\n\
    return r.v[0] + r.v[3] * 100;\n\
}\n";
    const MAIN: &str = "extern S badc_s(S a, int k, U b, N c, A d, S e);\n\
extern double badc_calls(double x);\n\
U cc_u(U a, S b, double x) { U r; r.v = a.v * 2; r.v[0] += b.v[7] + x; return r; }\n\
int main(void) {\n\
    S a, e; N c; U b; A d;\n\
    for (int i = 0; i < 8; i++) {\n\
        a.v[i] = i; c.s.v[i] = 10 * i; e.v[i] = 100 * i; d.f[i] = 1000 + i;\n\
    }\n\
    for (int i = 0; i < 4; i++) b.v[i] = 0.5 + i;\n\
    S r = badc_s(a, 7, b, c, d, e);\n\
    if (r.v[0] != 1015.5f || r.v[1] != 111 || r.v[7] != 777) return 1;\n\
    return badc_calls(0.25) == 810.25 ? 0 : 2;\n\
}\n";
    let (badc_unit, main_unit) = (format!("{TYPES}{BADC}"), format!("{TYPES}{MAIN}"));
    ymm_units_agree_with_cc(&cc, &badc_unit, &main_unit);
}

/// Build `badc_unit` with badc at -O0 and -O and `main_unit` with the
/// system compiler under `-mavx2`, link each pair, and run it to exit 0.
fn ymm_units_agree_with_cc(cc: &std::ffi::OsStr, badc_unit: &str, main_unit: &str) {
    use crate::{CompileOptions, OutputKind};
    let dir = super::unique_temp_path("badc-elf64-ymm", "dir", "");
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let main_path = dir.join("main.c");
    std::fs::write(&main_path, main_unit).expect("write main");
    for &optimize in super::optimization_levels() {
        let prog = Compiler::with_options(
            badc_unit.to_string(),
            Target::LinuxX64,
            CompileOptions::default()
                .with_no_entry_point(true)
                .with_optimize(optimize),
        )
        .compile()
        .unwrap_or_else(|e| panic!("compile badc unit: {e}"));
        let opts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..if optimize {
                NativeOptions::new().with_optimize()
            } else {
                NativeOptions::default()
            }
        };
        let obj = emit_native_with_options(&prog, Target::LinuxX64, opts)
            .unwrap_or_else(|e| panic!("emit badc object: {e}"));
        let obj_path = dir.join(format!("badc{}.o", u8::from(optimize)));
        let exe_path = dir.join(format!("ymm{}", u8::from(optimize)));
        std::fs::write(&obj_path, &obj).expect("write badc object");
        let status = Command::new(cc)
            .args(["-O2", "-mavx2"])
            .arg(&main_path)
            .arg(&obj_path)
            .arg("-o")
            .arg(&exe_path)
            .status()
            .expect("invoke system C driver");
        assert!(
            status.success(),
            "system C driver failed (optimize={optimize})"
        );
        set_executable(&exe_path);
        let output = exec_with_retry(&exe_path).expect("run linked binary");
        assert_eq!(output.status.code(), Some(0), "optimize={optimize}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A badc caller into a foreign (cc-compiled) callee that returns a 24-byte
/// aggregate by value. System V AMD64 3.2.3 returns an aggregate larger than
/// 16 bytes (MEMORY class) through a hidden pointer the caller passes in the
/// first integer-argument register (rdi); the callee writes the result there
/// and returns the pointer in rax. badc must allocate the result buffer and
/// pass its address ahead of the declared arguments. Links a badc executable
/// against a cc-built shared object, exercising the real ABI boundary the
/// c5-to-c5 struct-return lanes cannot.
#[test]
fn badc_caller_oversize_struct_return_from_foreign() {
    use crate::CompileOptions;

    let cc = host_cc();
    let Some(cc) = cc else {
        super::skip("no system C compiler");
        return;
    };

    let dir = super::unique_temp_path("badc-elf64-outptr", "dir", "");
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let callee_c = dir.join("callee.c");
    let so_path = dir.join("libbig24.so");
    std::fs::write(
        &callee_c,
        "typedef struct { long a; long b; long c; } Big24;\n\
         Big24 make_big24(long x) { Big24 r; r.a = x; r.b = x + 1; r.c = x + 2; return r; }\n",
    )
    .expect("write callee source");
    let st = Command::new(cc)
        .args(["-shared", "-fPIC", "-o"])
        .arg(&so_path)
        .arg(&callee_c)
        .status()
        .expect("invoke system C driver");
    assert!(st.success(), "cc failed to build the shared object");

    let caller_src = format!(
        "#pragma dylib(ext, \"{}\")\n\
         #pragma binding(ext::make_big24, \"make_big24\")\n\
         typedef struct {{ long a; long b; long c; }} Big24;\n\
         Big24 make_big24(long x);\n\
         int main(void) {{\n\
         \tBig24 r = make_big24(10);\n\
         \treturn (r.a == 10 && r.b == 11 && r.c == 12) ? 0 : 1;\n\
         }}\n",
        so_path.display()
    );
    let prog = Compiler::with_options(caller_src, Target::LinuxX64, CompileOptions::default())
        .compile()
        .unwrap_or_else(|e| panic!("compile caller: {e}"));
    let exe =
        emit_native(&prog, Target::LinuxX64).unwrap_or_else(|e| panic!("emit caller exe: {e}"));
    let exe_path = dir.join("caller_exe");
    std::fs::write(&exe_path, &exe).expect("write caller exe");
    set_executable(&exe_path);

    // ETXTBSY: the image was just written, and a concurrent test in
    // this process may still hold a writable handle to its own output.
    let output = exec_with_retry_cmd(|| {
        let mut c = super::image_command(&exe_path);
        c.env("LD_LIBRARY_PATH", &dir);
        c
    })
    .expect("run linked binary");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        output.status.code(),
        Some(0),
        "badc mis-returned a > 16-byte aggregate from a foreign callee (System V sret ABI)"
    );
}

/// A weak function definition is overridden by a strong definition in
/// a sibling unit (ELF STB_WEAK semantics), with no
/// multiple-definition error; calls resolve to the strong body.
#[test]
#[cfg(feature = "inline-asm")]
fn weak_definition_overridden_by_strong_at_runtime() {
    use crate::{CompileOptions, Program};

    const WEAK_UNIT: &str = "\
int pick(void) __attribute__((weak));\n\
int pick(void) { return 1; }\n\
int main(void) { return pick(); }\n";
    const STRONG_UNIT: &str = "int pick(void) { return 2; }\n";

    let compile = |src: &str| -> Program {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let prog_main = compile(WEAK_UNIT);
    let prog_strong = compile(STRONG_UNIT);
    let bytes = super::link_executable_with_runtime_multi(
        &[&prog_main, &prog_strong],
        Target::LinuxX64,
        NativeOptions::default(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));

    let path = super::unique_temp_path("badc-elf64-weak", "weak_override", ".bin");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec produced binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(2),
        "the strong definition must win over the weak one"
    );
}

/// The same override under `-O`: the weak body is small enough to inline,
/// but a weak definition is replaceable, so the call has to stay out of
/// line for the linker to bind it to the strong definition.
#[test]
#[cfg(all(feature = "inline-asm", feature = "optimizer"))]
fn weak_definition_overridden_by_strong_under_optimize() {
    use crate::{CompileOptions, Program};

    const WEAK_UNIT: &str = "\
int pick(void) __attribute__((weak));\n\
int pick(void) { return 1; }\n\
int main(void) { return pick(); }\n";
    const STRONG_UNIT: &str = "int pick(void) { return 2; }\n";

    let compile = |src: &str| -> Program {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
            .compile()
            .unwrap_or_else(|e| panic!("compile: {e}"))
    };
    let prog_main = compile(WEAK_UNIT);
    let prog_strong = compile(STRONG_UNIT);
    let bytes = super::link_executable_with_runtime_multi(
        &[&prog_main, &prog_strong],
        Target::LinuxX64,
        NativeOptions::default().with_optimize(),
    )
    .unwrap_or_else(|e| panic!("link: {e}"));

    let path = super::unique_temp_path("badc-elf64-weak", "weak_override_opt", ".bin");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&path).expect("create temp file");
        f.write_all(&bytes).expect("write temp file");
        f.sync_all().expect("sync temp file");
    }
    set_executable(&path);
    let output = exec_with_retry(&path).expect("exec produced binary");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        output.status.code(),
        Some(2),
        "the inliner must not splice a weak body: the strong definition wins"
    );
}

/// An undefined weak function reference resolves to address 0; the
/// `if (fn) fn();` guard therefore skips the call.
#[test]
fn undefined_weak_function_guard() {
    let code = build_and_run(
        "extern void optional_hook(void) __attribute__((weak));\n\
         int main(void) {\n\
             if (optional_hook) {\n\
                 optional_hook();\n\
                 return 1;\n\
             }\n\
             return 0;\n\
         }\n",
        "undef_weak_guard",
    );
    assert_eq!(code, 0, "undefined weak must read as a null pointer");
}

/// A block-scope `extern typeof(x) x
/// __attribute__((weak, visibility("hidden")))` redeclaration takes the
/// address of an already-known name. Undefined, it must read as null so the
/// guard skips the call. Locks the block-scope carry of weak+hidden that a
/// file-scope `__attribute__((weak))` already exercised above.
#[test]
fn weak_hidden_redeclaration_undef_reads_null() {
    let code = build_and_run(
        "extern void optional_hook(void);\n\
         #define weak_addr(x) \
         ({ extern typeof(x) x __attribute__((weak, visibility(\"hidden\"))); &(x); })\n\
         int main(void) {\n\
             void (*fn)(void) = weak_addr(optional_hook);\n\
             if (fn) {\n\
                 fn();\n\
                 return 1;\n\
             }\n\
             return 0;\n\
         }\n",
        "weak_hidden_redecl",
    );
    assert_eq!(code, 0, "weak hidden undefined address must read as null");
}

/// The weak-hidden redeclaration guard again, under `-O`: the address
/// comparison folds must leave the weak-undefined case to the link,
/// which resolves it to null.
#[test]
#[cfg(feature = "optimizer")]
fn weak_hidden_redeclaration_undef_reads_null_optimized() {
    let outcome = build_and_run_outcome_with_options(
        "extern void optional_hook(void);\n\
         #define weak_addr(x) \
         ({ extern typeof(x) x __attribute__((weak, visibility(\"hidden\"))); &(x); })\n\
         int main(void) {\n\
             void (*fn)(void) = weak_addr(optional_hook);\n\
             if (fn) {\n\
                 fn();\n\
                 return 1;\n\
             }\n\
             return 0;\n\
         }\n",
        "weak_hidden_redecl_opt",
        NativeOptions::new().with_optimize(),
    );
    assert!(
        outcome.matches(0),
        "weak hidden undefined address must read as null under -O, got {outcome:?}"
    );
}

/// The system C compiler: `$CC` when set, else `cc`, provided it runs.
fn host_cc() -> Option<std::ffi::OsString> {
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    Command::new(&cc)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
        .then_some(cc)
}
