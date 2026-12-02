//! CLI end-to-end tests for `badc --hare` and direct `.ha` inputs.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn badc_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("badc_hare_cli_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

#[test]
fn cli_hare_help_and_version() {
    let out = Command::new(badc_bin())
        .args(["--hare", "--help"])
        .output()
        .expect("run badc --hare --help");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Usage: badc --hare"));
}

#[test]
fn cli_hare_jit_vm_and_listing() {
    let dir = temp_dir("jit_vm");
    let src = dir.join("calc.ha");
    std::fs::write(
        &src,
        r#"
export @symbol("rt.abort_fixed") fn _rt_abort(p: *str, l: u64, c: u64, r: u64) never = {
    _ = p; _ = l; _ = c; _ = r;
    *(0: uintptr: *int) = 1;
    for (true) void;
};
fn fib(n: int) int = {
    if (n <= 1) return n;
    return fib(n - 1) + fib(n - 2);
};
export fn main() void = {
    assert(fib(9) == 34);
};
"#,
    )
    .expect("write calc.ha");

    // 1. Direct `.ha` invocation with `--vm`
    let vm = Command::new(badc_bin())
        .arg(&src)
        .arg("--vm")
        .output()
        .expect("run vm");
    assert_eq!(
        vm.status.code(),
        Some(0),
        "fib(9) == 34 in VM failed: {}",
        String::from_utf8_lossy(&vm.stderr)
    );

    // 2. `badc --hare --jit -O --verify-ssa`
    let jit = Command::new(badc_bin())
        .args(["--hare", "--jit", "-O", "--verify-ssa"])
        .arg(&src)
        .output()
        .expect("run jit");
    assert_eq!(
        jit.status.code(),
        Some(0),
        "fib(9) == 34 in JIT failed: {}",
        String::from_utf8_lossy(&jit.stderr)
    );

    // 3. `badc --hare -S --target=linux-x64 -o -`
    let asm = Command::new(badc_bin())
        .args(["--hare", "-S", "--target=linux-x64", "-o", "-"])
        .arg(&src)
        .output()
        .expect("run -S");
    assert!(
        asm.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&asm.stderr)
    );
    let asm_txt = String::from_utf8_lossy(&asm.stdout);
    assert!(
        asm_txt.contains("main"),
        "expected main in assembly listing"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_multi_module_object_and_ld_link() {
    let dir = temp_dir("multimod");
    let lib_ha = dir.join("math.ha");
    let lib_td = dir.join("math.td");
    let lib_o = dir.join("math.o");
    let app_ha = dir.join("app.ha");
    let app_o = dir.join("app.o");
    let exe = dir.join("app.elf");

    std::fs::write(
        &lib_ha,
        r#"
export def FACTOR: int = 3;
export fn triple_plus(x: int, add: int = 1) int = x * FACTOR + add;
"#,
    )
    .expect("write math.ha");

    std::fs::write(
        &app_ha,
        r#"
use math;
export @symbol("_start") fn start() int = math::triple_plus(13);
"#,
    )
    .expect("write app.ha");

    // Compile `math` module to Linux x64 ELF64 `.o` + `.td`.
    let out1 = Command::new(badc_bin())
        .args([
            "--hare",
            "-c",
            "-O",
            "--verify-ssa",
            "--target=linux-x64",
            "-N",
            "math",
            "-t",
        ])
        .arg(&lib_td)
        .arg("-o")
        .arg(&lib_o)
        .arg(&lib_ha)
        .output()
        .expect("compile math");
    assert!(
        out1.status.success(),
        "compile math failed: {}",
        String::from_utf8_lossy(&out1.stderr)
    );
    assert!(std::fs::read(&lib_o).unwrap().starts_with(b"\x7fELF"));
    let td_text = std::fs::read_to_string(&lib_td).unwrap();
    assert!(td_text.contains("export def math::FACTOR: int = 3;"));

    // Compile `app` importing `math` via HARE_TD_math.
    let out2 = Command::new(badc_bin())
        .env("HARE_TD_math", &lib_td)
        .args([
            "--hare",
            "-c",
            "-O",
            "--verify-ssa",
            "--target=linux-x64",
            "-o",
        ])
        .arg(&app_o)
        .arg(&app_ha)
        .output()
        .expect("compile app");
    assert!(
        out2.status.success(),
        "compile app failed: {}",
        String::from_utf8_lossy(&out2.stderr)
    );

    // Link both objects into a static ELF64 executable using `badc --ld`.
    let link = Command::new(badc_bin())
        .args(["--ld", "--gc-sections", "-z", "noexecstack", "-o"])
        .arg(&exe)
        .arg(&app_o)
        .arg(&lib_o)
        .output()
        .expect("link with badc --ld");
    assert!(
        link.status.success(),
        "badc --ld failed: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let elf = std::fs::read(&exe).unwrap();
    assert!(elf.starts_with(b"\x7fELF"));
    assert_eq!(elf[16], 2, "expected ET_EXEC");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_links_upstream_rt_and_harec_test_if_cached() {
    let root = PathBuf::from("demos/hare/.cache/harec-0.26.3");
    if !root.exists() {
        return;
    }
    let dir = temp_dir("upstream_link");
    let rt_td = dir.join("rt.td");
    let rt_o = dir.join("rt.o");
    let start_o = dir.join("start.o");
    let sys_o = dir.join("syscall.o");
    let tm_td = dir.join("testmod.td");
    let tm_o = dir.join("testmod.o");
    let test_o = dir.join("00-literals.o");
    let exe = dir.join("00-literals.elf");

    let rt_ha: Vec<PathBuf> = [
        "rt/abort.ha",
        "rt/compile.ha",
        "rt/cstrings.ha",
        "rt/ensure.ha",
        "rt/initfini.ha",
        "rt/memcpy.ha",
        "rt/memmove.ha",
        "rt/memset.ha",
        "rt/strcmp.ha",
        "rt/+linux/errno.ha",
        "rt/+linux/syscalls.ha",
        "rt/+linux/start.ha",
        "rt/malloc.ha",
        "rt/+linux/syscallno+x86_64.ha",
        "rt/+linux/segmalloc.ha",
    ]
    .iter()
    .map(|p| root.join(p))
    .collect();

    // 1. Compile Hare `rt` module via `badc --hare`.
    let out = Command::new(badc_bin())
        .args([
            "--hare",
            "-c",
            "-O",
            "--verify-ssa",
            "--target=linux-x64",
            "-N",
            "rt",
            "-t",
        ])
        .arg(&rt_td)
        .arg("-o")
        .arg(&rt_o)
        .args(&rt_ha)
        .output()
        .expect("compile rt");
    assert!(
        out.status.success(),
        "compile rt failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 2. Assemble `rt/+linux/start+x86_64.s` and `syscall+x86_64.s` with `badc -c`.
    for (src, obj) in [
        ("rt/+linux/start+x86_64.s", &start_o),
        ("rt/+linux/syscall+x86_64.s", &sys_o),
    ] {
        let out = Command::new(badc_bin())
            .args(["--target=linux-x64", "-c", "-o"])
            .arg(obj)
            .arg(root.join(src))
            .output()
            .expect("assemble rt asm");
        assert!(
            out.status.success(),
            "assemble {src} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // 3. Compile `testmod` via `badc --hare`.
    let out = Command::new(badc_bin())
        .env("HARE_TD_rt", &rt_td)
        .args([
            "--hare",
            "-c",
            "-O",
            "--verify-ssa",
            "--target=linux-x64",
            "-N",
            "testmod",
            "-t",
        ])
        .arg(&tm_td)
        .arg("-o")
        .arg(&tm_o)
        .arg(root.join("testmod/measurement.ha"))
        .arg(root.join("testmod/testmod.ha"))
        .output()
        .expect("compile testmod");
    assert!(
        out.status.success(),
        "compile testmod failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 4. Compile `tests/00-literals.ha` via `badc --hare`.
    let out = Command::new(badc_bin())
        .env("HARE_TD_rt", &rt_td)
        .env("HARE_TD_testmod", &tm_td)
        .args([
            "--hare",
            "-c",
            "-O",
            "--verify-ssa",
            "--target=linux-x64",
            "-o",
        ])
        .arg(&test_o)
        .arg(root.join("tests/00-literals.ha"))
        .output()
        .expect("compile 00-literals.ha");
    assert!(
        out.status.success(),
        "compile 00-literals.ha failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 5. Link everything with `badc --ld` and Hare's `rt/hare.sc` linker script!
    let link = Command::new(badc_bin())
        .args(["--ld", "--gc-sections", "-z", "noexecstack", "-T"])
        .arg(root.join("rt/hare.sc"))
        .arg("-o")
        .arg(&exe)
        .args([&test_o, &tm_o, &rt_o, &start_o, &sys_o])
        .output()
        .expect("link 00-literals.elf");
    assert!(
        link.status.success(),
        "badc --ld link of 00-literals failed: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let elf = std::fs::read(&exe).unwrap();
    assert!(elf.starts_with(b"\x7fELF"));
    assert_eq!(elf[16], 2, "expected ET_EXEC");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_stdin_exit_codes_defines_td_and_macho_align() {
    let dir = temp_dir("parity_cli");

    // 1. Stdin `-` with lex error -> exit code 2 (matching harec).
    let mut child = Command::new(badc_bin())
        .args(["--hare", "-c", "--target=linux-x64", "-o"])
        .arg(dir.join("lex_err.o"))
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn lex err");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"let s = \"unterminated;")
        .unwrap();
    let lex_out = child.wait_with_output().expect("wait lex err");
    assert_eq!(lex_out.status.code(), Some(2), "expected harec lex exit 2");

    // 2. Stdin `-` with parse error -> exit code 3 (matching harec).
    let mut child = Command::new(badc_bin())
        .args(["--hare", "-c", "--target=linux-x64", "-o"])
        .arg(dir.join("parse_err.o"))
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn parse err");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"fn broken( = 1;")
        .unwrap();
    let parse_out = child.wait_with_output().expect("wait parse err");
    assert_eq!(
        parse_out.status.code(),
        Some(3),
        "expected harec parse exit 3"
    );

    // 2. Stdin `-` with type-check error -> exit code 4 (matching harec).
    let mut child = Command::new(badc_bin())
        .args(["--hare", "-c", "--target=linux-x64", "-o"])
        .arg(dir.join("check_err.o"))
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn check err");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"export fn main() void = { let x: int = \"bad\"; _ = x; };")
        .unwrap();
    let check_out = child.wait_with_output().expect("wait check err");
    assert_eq!(
        check_out.status.code(),
        Some(4),
        "expected harec check exit 4"
    );

    // 3. `-D` override, `-T`, `-m` custom entry, and `.td` NaN/Inf round-trip.
    let fp_ha = dir.join("fpmod.ha");
    let fp_td = dir.join("fpmod.td");
    let fp_o = dir.join("fpmod.o");
    std::fs::write(
        &fp_ha,
        r#"
export def POS_INF: f64 = 1.0 / 0.0;
export def NEG_INF: f64 = -1.0 / 0.0;
export def NOT_A_NUM: f64 = 0.0 / 0.0;
export def LIMIT: int = 10;
export type rec = struct { a: u8, b: u64 };
"#,
    )
    .expect("write fpmod.ha");
    let out = Command::new(badc_bin())
        .args([
            "--hare",
            "-c",
            "-O",
            "--verify-ssa",
            "--target=macos-aarch64",
            "-N",
            "fpmod",
            "-DLIMIT:int=42",
            "-t",
        ])
        .arg(&fp_td)
        .arg("-o")
        .arg(&fp_o)
        .arg(&fp_ha)
        .output()
        .expect("compile fpmod");
    assert!(
        out.status.success(),
        "fpmod failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let td_txt = std::fs::read_to_string(&fp_td).unwrap();
    assert!(td_txt.contains("LIMIT: int = 42;"), "td={td_txt}");

    // 4. Import fpmod, test `-T` + `-m custom_entry` + Mach-O arm64 `-O` anonymous data alignment.
    let use_ha = dir.join("usefp.ha");
    let use_o = dir.join("usefp.o");
    std::fs::write(
        &use_ha,
        r#"
use fpmod;
const A: u8 = 1;
const B: str = "align-check";
const C: [3]u64 = [1u64, 2u64, 3u64];
@test fn check_td() void = {
    static assert(fpmod::LIMIT == 42);
    let r = fpmod::rec { a = A, b = C[2] };
    assert(r.a == 1u8 && r.b == 3u64 && len(B) == 11);
    let x = fpmod::POS_INF;
    let y = fpmod::NEG_INF;
    let z = fpmod::NOT_A_NUM;
    assert(x > 0.0 && y < 0.0 && z != z);
};
export @symbol("custom_entry") fn entry() void = void;
"#,
    )
    .expect("write usefp.ha");
    let out2 = Command::new(badc_bin())
        .env("HARE_TD_fpmod", &fp_td)
        .args([
            "--hare",
            "-c",
            "-T",
            "-O",
            "--verify-ssa",
            "--target=macos-aarch64",
            "-m",
            "custom_entry",
            "-o",
        ])
        .arg(&use_o)
        .arg(&use_ha)
        .output()
        .expect("compile usefp");
    assert!(
        out2.status.success(),
        "usefp Mach-O -O failed: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    let obj = std::fs::read(&use_o).unwrap();
    assert!(!obj.is_empty(), "expected non-empty relocatable object");

    // 5. Standalone Mach-O arm64 `-O` executable with mixed 1-byte and 8-byte anonymous
    // data constants (guards against B9001 Mach-O low-12 alignment regression).
    let macho_ha = dir.join("macho_align.ha");
    let macho_bin = dir.join("macho_align");
    std::fs::write(
        &macho_ha,
        r#"
export @symbol("rt.abort_fixed") fn _abort(p: *str, l: u64, c: u64, r: u64) void = {
    _ = p; _ = l; _ = c; _ = r;
};
const S1: str = "a";
const S2: str = "bc";
const ARR: [3]u64 = [1u64, 2u64, 3u64];
export fn main() void = {
    let x = ARR[1] + (len(S1): u64) + (len(S2): u64);
    assert(x == 5u64);
};
"#,
    )
    .expect("write macho_align.ha");
    let out3 = Command::new(badc_bin())
        .args([
            "--hare",
            "-O",
            "--verify-ssa",
            "--target=macos-aarch64",
            "-o",
        ])
        .arg(&macho_bin)
        .arg(&macho_ha)
        .output()
        .expect("compile macho_align");
    assert!(
        out3.status.success(),
        "macho_align -O failed: {}",
        String::from_utf8_lossy(&out3.stderr)
    );
    let macho = std::fs::read(&macho_bin).unwrap();
    assert_eq!(
        &macho[..4],
        &[0xcf, 0xfa, 0xed, 0xfe],
        "expected 64-bit Mach-O executable"
    );

    // 6. `-M <prefix>` strips module path prefix from diagnostics and abort strings.
    let sub_dir = dir.join("subpkg");
    std::fs::create_dir_all(&sub_dir).unwrap();
    let bad_m = sub_dir.join("err.ha");
    std::fs::write(&bad_m, "export fn f() int = \"bad\";\n").unwrap();
    let prefix = format!("{}/", dir.display());
    let out_m = Command::new(badc_bin())
        .args(["--hare", "-fsyntax-only", "-M", &prefix])
        .arg(&bad_m)
        .output()
        .expect("run -M diagnostic");
    assert_eq!(out_m.status.code(), Some(4));
    let stderr_m = String::from_utf8_lossy(&out_m.stderr);
    assert!(
        stderr_m.contains("subpkg/err.ha:"),
        "expected stripped subpkg/err.ha in stderr, got: {stderr_m}"
    );
    assert!(
        !stderr_m.contains(&format!("{prefix}subpkg/err.ha")),
        "did not expect unstripped prefix in stderr, got: {stderr_m}"
    );

    // 7. `-g` emits DWARF `.debug_info`/`.debug_line` (verifiable by `dwarfdump`),
    //    and `-g -g0` disables debug info (last-flag-wins).
    let dbg_a = dir.join("dbg_a.ha");
    let dbg_b = dir.join("dbg_b.ha");
    let dbg_o = dir.join("dbg.o");
    let nodbg_o = dir.join("nodbg.o");
    std::fs::write(
        &dbg_a,
        "export fn helper(x: int) int = {\n    return x + 1;\n};\n",
    )
    .unwrap();
    std::fs::write(
        &dbg_b,
        "export fn main() void = {\n    let v = helper(41);\n    _ = v;\n};\n",
    )
    .unwrap();
    let out_g = Command::new(badc_bin())
        .args(["--hare", "-g", "-c", "--target=linux-x64", "-o"])
        .arg(&dbg_o)
        .arg(&dbg_a)
        .arg(&dbg_b)
        .output()
        .expect("compile -g");
    assert!(
        out_g.status.success(),
        "-g failed: {}",
        String::from_utf8_lossy(&out_g.stderr)
    );
    let dbg_bytes = std::fs::read(&dbg_o).unwrap();
    assert!(
        dbg_bytes
            .windows(b".debug_line".len())
            .any(|w| w == b".debug_line")
    );
    assert!(
        dbg_bytes
            .windows(b".debug_info".len())
            .any(|w| w == b".debug_info")
    );
    if let Ok(dd) = Command::new("dwarfdump")
        .args(["--debug-line", "--debug-info"])
        .arg(&dbg_o)
        .output()
        && dd.status.success()
    {
        let text = String::from_utf8_lossy(&dd.stdout);
        assert!(
            text.contains("dbg_a.ha"),
            "dwarfdump missing dbg_a.ha:\n{text}"
        );
        assert!(
            text.contains("dbg_b.ha"),
            "dwarfdump missing dbg_b.ha:\n{text}"
        );
        assert!(
            text.contains("helper"),
            "dwarfdump missing helper DIE:\n{text}"
        );
    }

    let out_g0 = Command::new(badc_bin())
        .args(["--hare", "-g", "-g0", "-c", "--target=linux-x64", "-o"])
        .arg(&nodbg_o)
        .arg(&dbg_a)
        .arg(&dbg_b)
        .output()
        .expect("compile -g -g0");
    assert!(out_g0.status.success());
    let nodbg_bytes = std::fs::read(&nodbg_o).unwrap();
    assert!(
        !nodbg_bytes
            .windows(b".debug_line".len())
            .any(|w| w == b".debug_line")
    );

    // 8. Multi-error recovery + source-line caret excerpts in CLI diagnostics.
    let multi_ha = dir.join("multi_err.ha");
    std::fs::write(
        &multi_ha,
        "export fn a() int = \"nope\";\nexport fn b() bool = 99;\n",
    )
    .unwrap();
    let out_me = Command::new(badc_bin())
        .args(["--hare", "-fsyntax-only"])
        .arg(&multi_ha)
        .output()
        .expect("run multi_err");
    assert_eq!(out_me.status.code(), Some(4));
    let stderr_me = String::from_utf8_lossy(&out_me.stderr);
    assert!(
        stderr_me.contains(" 1 | export fn a() int = \"nope\";")
            && stderr_me.contains(" 2 | export fn b() bool = 99;")
            && stderr_me.matches('^').count() >= 2,
        "expected both recovered errors with source lines and carets, got:\n{stderr_me}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_build_run_test_multi_module() {
    let dir = temp_dir("hare_build_driver");
    let lib_dir = dir.join("mylib");
    let app_dir = dir.join("app");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&app_dir).unwrap();

    // Multi-module library with build-tag specificity override (`val+extra.ha` overrides `val.ha`).
    std::fs::write(lib_dir.join("val.ha"), "export fn tag_val() int = 10;\n").unwrap();
    std::fs::write(
        lib_dir.join("val+extra.ha"),
        "export fn tag_val() int = 32;\n",
    )
    .unwrap();
    std::fs::write(
        lib_dir.join("math.ha"),
        "export fn add_tag(x: int) int = x + tag_val();\n",
    )
    .unwrap();

    // Application module using `mylib`, `-D` override, and `assert` (exercises fallback rt.abort).
    std::fs::write(
        app_dir.join("main.ha"),
        r#"use mylib;

@symbol("putchar") fn c_putchar(c: int) int;
@symbol("exit") fn c_exit(code: int) never;

def BONUS: int = 1;

fn helper(x: int) int = mylib::add_tag(x) + BONUS;

export fn main() void = {
    const v = helper(30);
    assert(v > 0);
    // Print ASCII digit/letter encoding (65 + v - 41) for easy output check.
    _ = c_putchar(65 + (v - 41));
    _ = c_putchar(10);
    if (v == 41 || v == 63 || v == 69) {
        c_exit(0);
    };
    c_exit(2);
};
"#,
    )
    .unwrap();

    // Test-only subunit exercising private `helper` and `mylib` alongside `export fn main()`.
    std::fs::write(
        app_dir.join("check+test.ha"),
        r#"use mylib;

@test fn check_default() void = {
    assert(helper(30) == 41);
    assert(mylib::tag_val() == 10);
};
"#,
    )
    .unwrap();

    // 1. `badc --hare build` on host target and execute the resulting binary.
    let exe = dir.join(if cfg!(windows) { "app.exe" } else { "app_bin" });
    let build_out = Command::new(badc_bin())
        .args(["--hare", "build", "-O", "--verify-ssa", "-L"])
        .arg(&dir)
        .arg("-o")
        .arg(&exe)
        .arg(&app_dir)
        .output()
        .expect("run badc --hare build");
    assert!(
        build_out.status.success(),
        "badc --hare build failed: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    let run_built = Command::new(&exe).output().expect("exec built binary");
    assert!(run_built.status.success());
    assert_eq!(String::from_utf8_lossy(&run_built.stdout), "A\n");

    // 2. `badc --hare run` with `-T +extra` (tag override: 30 + 32 + 1 = 63 -> 'W')
    //    and `-DBONUS:int=7` (30 + 32 + 7 = 69 -> ']').
    let run_tag = Command::new(badc_bin())
        .args(["--hare", "run", "-T", "+extra", "-L"])
        .arg(&dir)
        .arg(&app_dir)
        .output()
        .expect("run badc --hare run -T +extra");
    assert!(
        run_tag.status.success(),
        "badc --hare run -T +extra failed: {}",
        String::from_utf8_lossy(&run_tag.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run_tag.stdout), "W\n");

    let run_def = Command::new(badc_bin())
        .args(["--hare", "run", "-T", "+extra", "-DBONUS:int=7", "-L"])
        .arg(&dir)
        .arg(&app_dir)
        .output()
        .expect("run badc --hare run -D");
    assert!(
        run_def.status.success(),
        "badc --hare run -D failed: {}",
        String::from_utf8_lossy(&run_def.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run_def.stdout), "]\n");

    // 3. `badc --hare test` runs `@test` functions even alongside `export fn main()`.
    let test_out = Command::new(badc_bin())
        .args(["--hare", "test", "-L"])
        .arg(&dir)
        .arg(&app_dir)
        .output()
        .expect("run badc --hare test");
    assert!(
        test_out.status.success(),
        "badc --hare test failed: stdout={} stderr={}",
        String::from_utf8_lossy(&test_out.stdout),
        String::from_utf8_lossy(&test_out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&test_out.stdout).contains("1 test(s) passed"),
        "expected summary, got: {}",
        String::from_utf8_lossy(&test_out.stdout)
    );

    // 4. Failing `@test` exits non-zero.
    let fail_ha = dir.join("fail_test.ha");
    std::fs::write(&fail_ha, "@test fn boom() void = { assert(false); };\n").unwrap();
    let fail_out = Command::new(badc_bin())
        .args(["--hare", "test"])
        .arg(&fail_ha)
        .output()
        .expect("run failing hare test");
    assert!(
        !fail_out.status.success(),
        "expected failing @test to exit non-zero"
    );

    // 5. Cross-compilation of upstream 48-module `cmd/hare` when cached locally.
    let hare_root = std::path::Path::new("demos/hare/.cache/hare-0.26.3");
    let cmd_hare = hare_root.join("cmd/hare");
    if cmd_hare.is_dir() {
        let elf_out = dir.join("cmd_hare_arm64");
        let cross = Command::new(badc_bin())
            .args([
                "--hare",
                "build",
                "--target=linux-aarch64",
                "-L",
                hare_root.to_str().unwrap(),
                "-o",
            ])
            .arg(&elf_out)
            .arg(&cmd_hare)
            .output()
            .expect("cross-build cmd/hare");
        assert!(
            cross.status.success(),
            "cross-build cmd/hare failed: {}",
            String::from_utf8_lossy(&cross.stderr)
        );
        let elf = std::fs::read(&elf_out).unwrap();
        assert!(elf.starts_with(b"\x7fELF"), "expected ELF64 header");
        let e_machine = u16::from_le_bytes([elf[18], elf[19]]);
        assert_eq!(e_machine, 183, "expected EM_AARCH64 (183)");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_windows_targets_pe_and_listing() {
    let dir = temp_dir("hare_windows_pe");
    let lib_dir = dir.join("wlib");
    let app_dir = dir.join("wapp");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&app_dir).unwrap();

    std::fs::write(
        lib_dir.join("math.ha"),
        "export fn scale(x: int) int = x * 2 + 1;\n",
    )
    .unwrap();
    std::fs::write(
        app_dir.join("main.ha"),
        r#"use wlib;

@threadlocal let tls_v: i64 = 123;
let inited: int = 0;
@init fn setup() void = { inited = 1; };

export fn main() void = {
    assert(wlib::scale(20) == 41);
    _ = tls_v;
    _ = inited;
};
"#,
    )
    .unwrap();
    let single_ha = dir.join("single.ha");
    std::fs::write(
        &single_ha,
        "export fn main() void = { let x = 1 + 2; _ = x; };\n",
    )
    .unwrap();

    for (target, pe_machine) in [("windows-x64", 0x8664u16), ("windows-aarch64", 0xAA64u16)] {
        // 1. `-S` emits textual assembly listing (not raw binary).
        let asm_path = dir.join(format!("{target}.s"));
        let asm_out = Command::new(badc_bin())
            .args([
                "--hare",
                "-S",
                "-O",
                "--verify-ssa",
                &format!("--target={target}"),
                "-o",
            ])
            .arg(&asm_path)
            .arg(&single_ha)
            .output()
            .expect("emit windows listing");
        assert!(
            asm_out.status.success(),
            "{target} -S failed: {}",
            String::from_utf8_lossy(&asm_out.stderr)
        );
        let asm_text = std::fs::read_to_string(&asm_path).expect("listing must be valid UTF-8");
        assert!(
            asm_text.contains("main:"),
            "{target} listing missing main::\n{asm_text}"
        );

        // 2. Single-file `badc --hare --target=windows-*` links a valid PE32+ executable.
        let single_exe = dir.join(format!("single_{target}.exe"));
        let pe1 = Command::new(badc_bin())
            .args([
                "--hare",
                "-O",
                "--verify-ssa",
                &format!("--target={target}"),
                "-o",
            ])
            .arg(&single_exe)
            .arg(&single_ha)
            .output()
            .expect("emit single windows PE");
        assert!(
            pe1.status.success(),
            "{target} single PE failed: {}",
            String::from_utf8_lossy(&pe1.stderr)
        );
        let bytes1 = std::fs::read(&single_exe).unwrap();
        assert_eq!(&bytes1[0..2], b"MZ", "{target} single PE missing MZ");
        let off1 = u32::from_le_bytes(bytes1[0x3C..0x40].try_into().unwrap()) as usize;
        assert_eq!(&bytes1[off1..off1 + 4], b"PE\0\0");
        assert_eq!(
            u16::from_le_bytes([bytes1[off1 + 4], bytes1[off1 + 5]]),
            pe_machine
        );

        // 3. Multi-module `badc --hare build --target=windows-*` links a valid PE32+ executable.
        let mm_exe = dir.join(format!("mm_{target}.exe"));
        let pe2 = Command::new(badc_bin())
            .args([
                "--hare",
                "build",
                "-O",
                "--verify-ssa",
                &format!("--target={target}"),
                "-L",
            ])
            .arg(&dir)
            .arg("-o")
            .arg(&mm_exe)
            .arg(&app_dir)
            .output()
            .expect("build multi-module windows PE");
        assert!(
            pe2.status.success(),
            "{target} multi-module PE failed: {}",
            String::from_utf8_lossy(&pe2.stderr)
        );
        let bytes2 = std::fs::read(&mm_exe).unwrap();
        assert_eq!(&bytes2[0..2], b"MZ", "{target} multi-module PE missing MZ");
        let off2 = u32::from_le_bytes(bytes2[0x3C..0x40].try_into().unwrap()) as usize;
        assert_eq!(&bytes2[off2..off2 + 4], b"PE\0\0");
        assert_eq!(
            u16::from_le_bytes([bytes2[off2 + 4], bytes2[off2 + 5]]),
            pe_machine
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
