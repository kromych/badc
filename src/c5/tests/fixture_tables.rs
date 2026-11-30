//! The fixtures, registered once for the backend test modules.
//!
//! [`FIXTURES`] has a row per file of `tests/fixtures/c`: its expected exit
//! status, and the runners it stays off. Each backend module (`native`, `native_elf`,
//! `native_elf_x64`, `native_pe_x64`, `native_pe_arm64`, `jit`) reads the
//! table derived for it, so two runners cannot disagree about a status.
//! The modules are `cfg`-gated to the hosts that run them; the manifest
//! lives here, outside those gates, so [`every_registered_fixture_exists`]
//! validates it on every host. The rows are in `fixture_manifest.rs`, which
//! `tests/cli_fixture_smoke.rs`, a separate crate, includes as well.
//!
//! An expected value is derived, never guessed: every registration
//! added from the compile-only sweep was first run under `cc` (Apple
//! clang) on macOS/arm64 and `gcc` on linux/aarch64 and linux/x86_64,
//! at `-O0` and `-O2`, twice each. A fixture that does not resolve to
//! one value across those runs is excluded here with its reason rather
//! than pinned to whatever the current host happens to produce:
//!
//!   * `syscall_ptr_table.c` -- writes a fixed path under `/tmp` and
//!     its result depends on what an earlier run left there (the
//!     reference compiler returns 0 then 1); it also calls variadic
//!     `open` / `fcntl` through non-variadic prototypes, undefined per
//!     C99 6.5.2.2p9.
//!   * `computed_include_pp_number.c` -- its computed `#include`
//!     resolves against the fixture's own directory, which these
//!     runners cannot offer: they pass the source as a string with no
//!     path. `tests/cli_fixture_smoke.rs` compiles and runs it as a
//!     file.
//!   * `getopt_unistd_globals.c` -- the exit code encodes each libc's
//!     unspecified startup value for `optopt` (0 on the BSD-derived
//!     libc, `'?'` on glibc), so no single value fits. TODO: on ELF,
//!     `emit_native_with_options` also faults on a store to a
//!     `#pragma binding(data ..)` import and reads one back wrong,
//!     where the object-then-link path is correct.
//!   * `inline_asm_section_label.c` -- a label defined inside a
//!     file-scope `asm` section resolves only once the objects are
//!     merged; direct lowering and the JIT loader both report the
//!     symbol the template names as undefined. It is registered in
//!     `NATIVE_PE_X64_FIXTURES`, which links, and run by the CLI list
//!     in `tests/cli_fixture_smoke.rs`.
//!   * `atomic_operators_two_threads.c` in the ELF tables -- on Linux its
//!     3-byte `_Atomic` structure calls the generic atomic functions, which
//!     the single-image writer links no runtime to define; the CLI list
//!     runs it.
//!   * `byteswap_glibc.c`, `sysexits_codes.c`, `fd_set_macros.c`,
//!     `posix_unix_headers.c`, `netinet_addr_class_macros.c`,
//!     `get_cpuid_leaf_checks.c` and
//!     `xlocale_extended_functions_take_a_locale.c` -- each includes a
//!     header only some targets ship (glibc's `<byteswap.h>`, the POSIX
//!     `<sysexits.h>`, `<sys/select.h>`, `<grp.h>` and `<netinet/in.h>`,
//!     gcc's x86 `<cpuid.h>`, the macOS SDK's `<xlocale.h>`), so the tables
//!     of the others leave it out.
//!   * `aarch64_hwcap_auxv.c` -- `<sys/auxv.h>` and the `HWCAP_*`
//!     macros are Linux-only: the macOS-hosted tables reject the
//!     compile, and on Windows every check sits behind `__linux__` /
//!     `__aarch64__`, leaving a row that asserts nothing.
//!   * `asm_template_names_renamed_static.c` -- TODO: the x86-64
//!     single-image ELF writer and the JIT report a function the unit
//!     defines and an inline-asm `sym(%rip)` names undefined.
//!   * the fixtures of [`BADC_FIXTURES`], whose values are badc's own.
//!

include!("fixture_manifest.rs");

/// How many of [`FIXTURES`] run on `runner`.
const fn count(runner: u8) -> usize {
    let (mut i, mut n) = (0, 0);
    while i < FIXTURES.len() {
        if FIXTURES[i].runs_on(runner) {
            n += 1;
        }
        i += 1;
    }
    n
}

/// The rows of [`FIXTURES`] that run on `runner`, as the runners read them.
const fn on<const LEN: usize>(runner: u8) -> [(&'static str, i32); LEN] {
    let mut out = [("", 0); LEN];
    let (mut i, mut n) = (0, 0);
    while i < FIXTURES.len() {
        if FIXTURES[i].runs_on(runner) {
            out[n] = (FIXTURES[i].name, FIXTURES[i].exit);
            n += 1;
        }
        i += 1;
    }
    out
}

/// Native-runnable subset of the fixture suite. Each entry is the
/// fixture's filename plus the exit code it yields under the VM
/// (cross-checked in `tests::programs`).
///
/// Fixtures that need argv, a CWD-relative input file, or an env var
/// set by the harness are exercised by their own `*_natively` tests
/// (see `file_io_natively`, `getenv_value_natively`,
/// `original_c4_compiles_and_runs_hello_natively`). Everything else
/// that runs the same way on both backends lives in the table below.
///
/// The remaining excluded fixtures are the **safety-net checks**
/// (`oob_*`, `mprotect_blocks_*`, `forge_code_pointer`,
/// `use_after_free`, `double_free`, `negative_size_memset`,
/// `code_as_data`, `memcpy_oob_*`, `memset_oob`). The VM has dedicated
/// guards that exit -1 on a violation; the native binary either hits
/// the OS's protections (SIGSEGV / SIGABRT) or silently smashes
/// memory and exits 0, so the two backends genuinely diverge by
/// design.
///
/// String literals flow through __DATA via `DataFixup` and function
/// pointers resolve to native offsets via `FuncFixup`, so fixtures
/// that exercise those paths run end-to-end.
pub(super) const NATIVE_FIXTURES: &[(&str, i32)] = &on::<{ count(NATIVE) }>(NATIVE);

/// The fixtures the `native_elf` runner takes.
pub(super) const NATIVE_ELF_FIXTURES: &[(&str, i32)] = &on::<{ count(ELF) }>(ELF);

/// The fixtures the `native_elf_x64` runner takes.
pub(super) const NATIVE_ELF_X64_FIXTURES: &[(&str, i32)] = &on::<{ count(ELF_X64) }>(ELF_X64);

/// Subset of the cross-arch fixture corpus that doesn't lean on
/// POSIX-only semantics.
pub(super) const NATIVE_PE_X64_FIXTURES: &[(&str, i32)] = &on::<{ count(PE_X64) }>(PE_X64);

/// Same fixture set as `native_pe_x64`, since the Windows-flavored
/// limitations (POSIX-only setenv shape, dlopen-against-libc-soname)
/// are arch-independent.
pub(super) const NATIVE_PE_ARM64_FIXTURES: &[(&str, i32)] = &on::<{ count(PE_ARM64) }>(PE_ARM64);

/// The runner whose images hold the code this host's JIT runs. The JIT
/// takes that runner's rows, so an architecture's or a C library's
/// exclusion is stated once; [`JIT`] keeps off the rows the JIT itself
/// does not run.
#[cfg(target_os = "macos")]
pub(super) const JIT_HOST: u8 = NATIVE;
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub(super) const JIT_HOST: u8 = ELF;
#[cfg(all(windows, target_arch = "x86_64"))]
pub(super) const JIT_HOST: u8 = PE_X64;
#[cfg(all(windows, target_arch = "aarch64"))]
pub(super) const JIT_HOST: u8 = PE_ARM64;
#[cfg(not(any(
    target_os = "macos",
    windows,
    all(target_os = "linux", target_arch = "aarch64")
)))]
pub(super) const JIT_HOST: u8 = ELF_X64;

/// The fixtures the `jit` runner takes on this host.
pub(super) const JIT_FIXTURES: &[(&str, i32)] = &on::<{ count(JIT_HOST | JIT) }>(JIT_HOST | JIT);

/// Fixtures not yet run on each runner, in the order of the masks. A row
/// that adds one says so here; a row that is shown to run takes one away.
const UNVERIFIED: [(u8, usize); 6] = [
    (NATIVE, 97),
    (ELF, 96),
    (ELF_X64, 96),
    (PE_X64, 101),
    (PE_ARM64, 102),
    (JIT, 223),
];

/// The rows with a status that `runner` has not been shown to return. The
/// JIT's are the ones the host runner runs.
fn unverified_on(runner: u8) -> Vec<(&'static str, i32)> {
    let host = if runner == JIT { JIT_HOST } else { 0 };
    (FIXTURES.iter())
        .filter(|f| f.unverified & runner != 0 && f.exit != NO_STATUS && f.runs_on(host))
        .map(|f| (f.name, f.exit))
        .collect()
}

/// A runner's `#[ignore]`d report: the rows of [`unverified_on`] built at
/// -O0 and at -O, each also the way [`super::crowded`] compiles, by
/// `failures`, whose messages begin with the fixture's name. Prints `RUNS
/// name` for a row that returns its status every way, which can leave the
/// runner's unverified list, and `FAILS` with the first message of each
/// other row, which is the reason its skip states.
pub(super) fn report_unverified(
    runner: u8,
    failures: impl Fn(&[(&str, i32)], &'static str, bool, Option<(usize, usize)>) -> Vec<String>,
) {
    let corpus = unverified_on(runner);
    let crowd = Some((4, 6));
    let levels = [
        ("-O0u", false, None),
        ("-Ou", true, None),
        ("-O0cu", false, crowd),
        ("-Ocu", true, crowd),
    ];
    let failed: Vec<String> = (levels.into_iter())
        .flat_map(|(label, optimize, crowd)| failures(&corpus, label, optimize, crowd))
        .collect();
    for (name, _) in &corpus {
        let named = |m: &&String| {
            m.strip_prefix(name)
                .is_some_and(|rest| rest.starts_with(' '))
        };
        match failed.iter().find(named) {
            None => println!("RUNS {name}"),
            Some(m) => println!("FAILS {}", m.replace('\n', " | ")),
        }
    }
}

/// Fixtures the JIT declines rather than runs, so the exit-code tables
/// above cannot express them. Each must fail to load with a diagnostic
/// naming the construct; `super::jit::unsupported_fixtures_are_refused`
/// drives them. A construct that gains JIT support moves to
/// [`JIT_FIXTURES`] with its expected exit code.
pub(super) const JIT_UNSUPPORTED_FIXTURES: &[(&str, &str)] = &[
    ("thread_local_reads_a_code_slot.c", "thread-local storage"),
    (
        "thread_local_slot_escapes_a_function.c",
        "thread-local storage",
    ),
    (
        "weak_thread_local_definition_by_symbol.c",
        "thread-local storage",
    ),
    // The executing thread's TLS block belongs to the host runtime, so a
    // thread-pointer-relative access has nothing to reach.
    ("block_scope_thread_local.c", "thread-local storage"),
    ("deferred_jit_thread_local.c", "thread-local storage"),
    ("thread_local_address_init.c", "thread-local storage"),
    (
        "thread_local_fn_pointer_defined_later.c",
        "thread-local storage",
    ),
    (
        "thread_local_library_function_slot.c",
        "thread-local storage",
    ),
    ("thread_local_address_per_thread.c", "thread-local storage"),
    ("thread_local_basic.c", "thread-local storage"),
    ("thread_local_gnu.c", "thread-local storage"),
    ("thread_local_initializer.c", "thread-local storage"),
    ("thread_local_object_alignment.c", "thread-local storage"),
    ("thread_local_image_alignment.c", "thread-local storage"),
    ("thread_local_tentative_array.c", "thread-local storage"),
    (
        "thread_local_tentative_completed_later.c",
        "thread-local storage",
    ),
    ("thread_local_block_static_shadow.c", "thread-local storage"),
    ("thread_local_zero_images.c", "thread-local storage"),
    (
        "thread_local_aggregate_initializers.c",
        "thread-local storage",
    ),
    ("block_scope_object_alignment.c", "thread-local storage"),
    ("thread_local_per_thread.c", "thread-local storage"),
];

/// Every table above, named so a failure points at the stale entry's table.
fn registration_tables() -> &'static [(&'static str, &'static [(&'static str, i32)])] {
    &[
        ("BADC_FIXTURES", BADC_FIXTURES),
        ("NATIVE_FIXTURES", NATIVE_FIXTURES),
        ("NATIVE_ELF_FIXTURES", NATIVE_ELF_FIXTURES),
        ("NATIVE_ELF_X64_FIXTURES", NATIVE_ELF_X64_FIXTURES),
        ("NATIVE_PE_X64_FIXTURES", NATIVE_PE_X64_FIXTURES),
        ("NATIVE_PE_ARM64_FIXTURES", NATIVE_PE_ARM64_FIXTURES),
        ("JIT_FIXTURES", JIT_FIXTURES),
    ]
}

/// A registration whose fixture is gone is otherwise inert, so a
/// fixture and its registration can both be lost unnoticed.
#[test]
fn every_registered_fixture_exists() {
    let mut missing: Vec<String> = Vec::new();
    let mut checked = 0usize;
    for (table, entries) in registration_tables() {
        assert!(!entries.is_empty(), "{table} is empty");
        for (name, _) in *entries {
            checked += 1;
            if !super::fixture_path(name).exists() {
                missing.push(format!("{table}: {name}"));
            }
        }
    }
    for (name, _) in JIT_UNSUPPORTED_FIXTURES {
        checked += 1;
        if !super::fixture_path(name).exists() {
            missing.push(format!("JIT_UNSUPPORTED_FIXTURES: {name}"));
        }
    }
    assert!(
        missing.is_empty(),
        "{} of {} fixture registrations name a file absent from tests/fixtures/c:\n  {}",
        missing.len(),
        checked,
        missing.join("\n  ")
    );
}

/// Names in a row commented out of a table above. A disabled row is
/// invisible to [`every_registered_fixture_exists`] -- the compiler
/// never sees it -- so the fixture it names can be renamed or deleted
/// while the row stays behind describing a file that no longer exists.
fn disabled_registrations(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let Some(rest) = line.trim_start().strip_prefix("//") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = (rest.strip_prefix("row(\"")).or_else(|| rest.strip_prefix("(\"")) else {
            continue;
        };
        let Some(name) = rest.split('"').next() else {
            continue;
        };
        if name.ends_with(".c") {
            found.push((i + 1, name.to_string()));
        }
    }
    found
}

/// Hold every disabled row to the same existence rule as a live one, so
/// a row parked for a known interaction cannot rot into one that names
/// nothing. Zero disabled rows is a valid state.
#[test]
fn every_disabled_registration_names_a_fixture() {
    let rows = disabled_registrations(include_str!("fixture_tables.rs"));
    let missing: Vec<String> = rows
        .iter()
        .filter(|(_, name)| !super::fixture_path(name).exists())
        .map(|(line, name)| format!("line {line}: {name}"))
        .collect();
    assert!(
        missing.is_empty(),
        "{} of {} disabled registrations name a file absent from tests/fixtures/c:\n  {}",
        missing.len(),
        rows.len(),
        missing.join("\n  ")
    );
}

/// Every fixture file has a row, so a file added without one is a failure
/// here and not a fixture no runner was asked about.
#[test]
fn every_fixture_file_has_a_row() {
    let dir = super::fixture_path("x.c");
    let dir = dir.parent().expect("the fixture directory");
    let mut unlisted: Vec<String> = std::fs::read_dir(dir)
        .expect("tests/fixtures/c")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".c") && !FIXTURES.iter().any(|f| f.name == n))
        .collect();
    unlisted.sort();
    assert!(unlisted.is_empty(), "no row in `FIXTURES`: {unlisted:?}");
}

/// A fixture has one row: a second would let two statuses stand.
#[test]
fn no_fixture_is_listed_twice() {
    let mut names: Vec<&str> = FIXTURES.iter().map(|f| f.name).collect();
    names.sort_unstable();
    let twice: Vec<&&str> = (names.windows(2).filter(|w| w[0] == w[1]).map(|w| &w[0])).collect();
    assert!(twice.is_empty(), "listed twice: {twice:?}");
}

/// A row keeps a fixture off a runner either for a stated reason or
/// because no one has run it there, and the second kind is counted: a new
/// row that adds to a count, or a fixture shown to run that takes from it,
/// changes [`UNVERIFIED`] in the same commit.
#[test]
fn the_unverified_counts_are_the_pinned_ones() {
    for (runner, pinned) in UNVERIFIED {
        let n = (FIXTURES.iter())
            .filter(|f| f.unverified & runner != 0)
            .count();
        assert_eq!(n, pinned, "runner mask {runner:#x}");
    }
    for f in FIXTURES {
        let unrun = f.exit == NO_STATUS;
        assert!(
            !unrun || f.unverified == ALL,
            "{}: runs with no status",
            f.name
        );
        let mut seen = f.unverified;
        for (runners, why) in f.skipped {
            let stated = runners == 0 || !why.is_empty();
            assert!(stated, "{}: a skip states its reason", f.name);
            assert_eq!(seen & runners, 0, "{}: a runner is off it twice", f.name);
            seen |= runners;
        }
    }
}
