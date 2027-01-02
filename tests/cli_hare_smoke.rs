//! CLI end-to-end tests for `badc --hare`, `badc --hare build|run|test`, and direct `.ha` inputs.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[path = "cli_hare_smoke/const_sweep.rs"]
mod const_sweep;
#[path = "cli_hare_smoke/type_hints.rs"]
mod type_hints;

fn badc_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("badc_hare_cli_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

/// A program's standard output with each CRLF read as LF: on Windows the C
/// runtime writes LF to a console or pipe in text mode as CRLF.
fn stdout_text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn run_hare_stdin(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(badc_bin())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn badc --hare");
    child.stdin.as_mut().unwrap().write_all(input).unwrap();
    child.wait_with_output().expect("wait badc --hare")
}

fn assert_pe_machine(bytes: &[u8], expected_machine: u16, label: &str) {
    assert_eq!(&bytes[0..2], b"MZ", "{label}: missing MZ header");
    let off = u32::from_le_bytes(bytes[0x3C..0x40].try_into().unwrap()) as usize;
    assert_eq!(&bytes[off..off + 4], b"PE\0\0", "{label}: missing PE sig");
    let got = u16::from_le_bytes([bytes[off + 4], bytes[off + 5]]);
    assert_eq!(got, expected_machine, "{label}: unexpected PE machine");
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

    // 1. Direct `.ha` invocation with `--vm`.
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

    // 2. Direct `.ha` invocation with `--jit -- <prog-args>`.
    let jit = Command::new(badc_bin())
        .arg(&src)
        .args(["--jit", "-O", "--verify-ssa", "--", "arg1", "arg2"])
        .output()
        .expect("run jit");
    assert_eq!(
        jit.status.code(),
        Some(0),
        "fib(9) == 34 in JIT failed: {}",
        String::from_utf8_lossy(&jit.stderr)
    );

    // 3. Cross-target `--jit` is rejected.
    let wrong_target = if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
        "--target=linux-aarch64"
    } else {
        "--target=linux-x64"
    };
    let bad_jit = Command::new(badc_bin())
        .args(["--hare", wrong_target, "--jit"])
        .arg(&src)
        .output()
        .expect("run cross-target jit");
    assert_eq!(bad_jit.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&bad_jit.stderr).contains("cannot JIT target"),
        "expected cross-target JIT error, got: {}",
        String::from_utf8_lossy(&bad_jit.stderr)
    );

    // 4. `badc --hare -S --target=linux-x64 -o -`.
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
        asm_txt.contains("main:"),
        "expected main label in assembly listing:\n{asm_txt}"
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
fn cli_hare_stdin_exit_codes_and_multi_error_recovery() {
    let dir = temp_dir("exit_codes");
    let obj = dir.join("err.o");
    let obj_str = obj.to_str().unwrap();

    let quiet = run_hare_stdin(
        &[
            "--hare",
            "-q",
            "-c",
            "--target=linux-x64",
            "-o",
            obj_str,
            "-",
        ],
        b"export fn main() void = void;",
    );
    assert!(quiet.status.success(), "-q is an option of every driver");
    assert!(quiet.stdout.is_empty() && quiet.stderr.is_empty());

    // Lex error -> exit code 2.
    let lex_out = run_hare_stdin(
        &["--hare", "-c", "--target=linux-x64", "-o", obj_str, "-"],
        b"let s = \"unterminated;",
    );
    assert_eq!(lex_out.status.code(), Some(2), "expected lex exit code 2");

    // Parse error -> exit code 3.
    let parse_out = run_hare_stdin(
        &["--hare", "-c", "--target=linux-x64", "-o", obj_str, "-"],
        b"fn broken( = 1;",
    );
    assert_eq!(
        parse_out.status.code(),
        Some(3),
        "expected parse exit code 3"
    );

    // Type-check error -> exit code 4.
    let check_out = run_hare_stdin(
        &["--hare", "-c", "--target=linux-x64", "-o", obj_str, "-"],
        b"export fn main() void = { let x: int = \"bad\"; _ = x; };",
    );
    assert_eq!(
        check_out.status.code(),
        Some(4),
        "expected check exit code 4"
    );

    // Multi-error recovery + source-line caret excerpts.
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
fn cli_hare_defines_typedef_roundtrip_and_macho_align() {
    let dir = temp_dir("defines_macho");

    // 1. `-D` override, `-T`, `-m` custom entry, and `.td` NaN/Inf round-trip.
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
            "-Dfpmod::LIMIT:int=42",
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

    let use_ha = dir.join("usefp.ha");
    let use_o = dir.join("usefp.o");
    std::fs::write(
        &use_ha,
        r#"
use fpmod;
static assert(fpmod::LIMIT == 42);
@test fn check_inf() void = {
    let p = fpmod::POS_INF;
    let n = fpmod::NEG_INF;
    let z = fpmod::NOT_A_NUM;
    _ = (p, n, z);
};
export @symbol("custom_entry") fn entry() void = {
    let r = fpmod::rec { a = 1u8, b = 2u64 };
    _ = r;
};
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
    assert!(!std::fs::read(&use_o).unwrap().is_empty());

    // 2. Standalone Mach-O arm64 `-O` executable with mixed 1-byte and 8-byte
    //    anonymous data constants (exercises Mach-O low-12 page-offset alignment).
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
        "expected MH_MAGIC_64 Mach-O"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_mod_path_and_dwarf_debug_info() {
    let dir = temp_dir("modpath_dwarf");

    // 1. `-M <prefix>` strips module path prefix from diagnostic file paths.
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
    let stripped = format!("subpkg{}err.ha:", std::path::MAIN_SEPARATOR);
    assert!(
        stderr_m.contains(&stripped),
        "expected stripped {stripped} in stderr, got: {stderr_m}"
    );
    assert!(
        !stderr_m.contains(&dir.display().to_string()),
        "did not expect unstripped prefix in stderr, got: {stderr_m}"
    );

    // 2. `-g` emits DWARF `.debug_info`/`.debug_line`, and `-g -g0` disables it.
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
    assert!(dbg_bytes.windows(11).any(|w| w == b".debug_line"));
    assert!(dbg_bytes.windows(11).any(|w| w == b".debug_info"));
    if let Ok(dd) = Command::new("dwarfdump")
        .args(["--debug-line", "--debug-info"])
        .arg(&dbg_o)
        .output()
        && dd.status.success()
    {
        let text = String::from_utf8_lossy(&dd.stdout);
        assert!(text.contains("dbg_a.ha"), "dwarfdump missing dbg_a.ha");
        assert!(text.contains("dbg_b.ha"), "dwarfdump missing dbg_b.ha");
        assert!(text.contains("helper"), "dwarfdump missing helper DIE");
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
    assert!(!nodbg_bytes.windows(11).any(|w| w == b".debug_line"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_build_run_test_multi_module() {
    let dir = temp_dir("hare_build_driver");
    let lib_dir = dir.join("mylib");
    let lib_extra_dir = lib_dir.join("+extra");
    let app_dir = dir.join("app");
    std::fs::create_dir_all(&lib_extra_dir).unwrap();
    std::fs::create_dir_all(&app_dir).unwrap();

    // Cross-directory build-tag specificity override (`+extra/val.ha` overrides `val.ha`).
    std::fs::write(lib_dir.join("val.ha"), "export fn tag_val() int = 10;\n").unwrap();
    std::fs::write(
        lib_extra_dir.join("val.ha"),
        "export fn tag_val() int = 32;\n",
    )
    .unwrap();
    std::fs::write(
        lib_dir.join("math.ha"),
        "export fn add_tag(x: int) int = x + tag_val();\n",
    )
    .unwrap();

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

    // 1. `badc --hare build` with bare relative directory name (finds sibling `mylib`
    //    and writes `app.out` instead of colliding with directory `app`).
    let build_rel = Command::new(badc_bin())
        .current_dir(&dir)
        .args(["--hare", "build", "-O", "--verify-ssa", "app"])
        .output()
        .expect("run badc --hare build app");
    assert!(
        build_rel.status.success(),
        "badc --hare build app failed: {}",
        String::from_utf8_lossy(&build_rel.stderr)
    );
    let rel_exe = dir.join(if cfg!(windows) { "app.exe" } else { "app.out" });
    let run_built = Command::new(&rel_exe).output().expect("exec built binary");
    assert!(run_built.status.success());
    assert_eq!(stdout_text(&run_built), "A\n");

    // 2. `badc --hare run` with `-T +extra` (`+extra/val.ha` overrides `val.ha`: 63 -> 'W')
    //    and `-DBONUS:int=7` (69 -> ']').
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
    assert_eq!(stdout_text(&run_tag), "W\n");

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
    assert_eq!(stdout_text(&run_def), "]\n");

    // 3. `badc --hare test` runs `@test` alongside `export fn main()`.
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

    // 4. Standalone `@test` file with NO `export fn main()` passes.
    let ok_ha = dir.join("ok_test.ha");
    std::fs::write(&ok_ha, "@test fn works() void = { assert(2 + 2 == 4); };\n").unwrap();
    let ok_out = Command::new(badc_bin())
        .args(["--hare", "test"])
        .arg(&ok_ha)
        .output()
        .expect("run standalone ok test");
    assert!(
        ok_out.status.success(),
        "standalone @test without main failed: {}",
        String::from_utf8_lossy(&ok_out.stderr)
    );
    assert!(String::from_utf8_lossy(&ok_out.stdout).contains("1 test(s) passed"));

    // 5. A failing `@test` compiles and fails at runtime.
    let fail_ha = dir.join("fail_test.ha");
    std::fs::write(&fail_ha, "@test fn boom() void = { assert(false); };\n").unwrap();
    let fail_out = Command::new(badc_bin())
        .args(["--hare", "test"])
        .arg(&fail_ha)
        .output()
        .expect("run failing hare test");
    assert!(!fail_out.status.success());
    let fail_stderr = String::from_utf8_lossy(&fail_out.stderr);
    assert!(
        !fail_stderr.contains("error:"),
        "expected runtime abort rather than compile error, got: {fail_stderr}"
    );

    // 6. `@test` alongside user `export @symbol("main") fn entry() void` does not collide.
    let sym_main_ha = dir.join("sym_main_test.ha");
    std::fs::write(
        &sym_main_ha,
        "export @symbol(\"main\") fn entry() void = void;\n@test fn t() void = { assert(true); };\n",
    )
    .unwrap();
    let sym_out = Command::new(badc_bin())
        .args(["--hare", "test"])
        .arg(&sym_main_ha)
        .output()
        .expect("run @symbol(main) test");
    assert!(
        sym_out.status.success(),
        "@symbol(\"main\") test failed: {}",
        String::from_utf8_lossy(&sym_out.stderr)
    );

    // 7. Ambiguous build-tag tie and invalid `-T` modifier are rejected.
    let tie_dir = dir.join("tie_mod");
    std::fs::create_dir_all(&tie_dir).unwrap();
    std::fs::write(tie_dir.join("dup+t1.ha"), "export fn main() void = void;\n").unwrap();
    std::fs::write(tie_dir.join("dup+t2.ha"), "export fn main() void = void;\n").unwrap();
    let tie_out = Command::new(badc_bin())
        .args(["--hare", "build", "-T", "+t1+t2", "-o"])
        .arg(dir.join("tie_bin"))
        .arg(&tie_dir)
        .output()
        .expect("run build-tag conflict");
    assert!(!tie_out.status.success());
    assert!(
        String::from_utf8_lossy(&tie_out.stderr).contains("conflicting build-tag candidates"),
        "expected tie conflict error, got: {}",
        String::from_utf8_lossy(&tie_out.stderr)
    );

    let bad_tag = Command::new(badc_bin())
        .args(["--hare", "build", "-T", "missing_sign"])
        .arg(&app_dir)
        .output()
        .expect("run invalid -T");
    assert!(!bad_tag.status.success());
    assert!(String::from_utf8_lossy(&bad_tag.stderr).contains("invalid build-tag modifier"));

    // 8. Self-importing module reports circular dependency.
    let self_dir = dir.join("selfmod");
    std::fs::create_dir_all(&self_dir).unwrap();
    std::fs::write(
        self_dir.join("a.ha"),
        "use selfmod;\nexport fn main() void = void;\n",
    )
    .unwrap();
    let cyc_out = Command::new(badc_bin())
        .args(["--hare", "build", "-L"])
        .arg(&dir)
        .arg("-o")
        .arg(dir.join("self_bin"))
        .arg(&self_dir)
        .output()
        .expect("run self-import cycle");
    assert!(!cyc_out.status.success());
    assert!(
        String::from_utf8_lossy(&cyc_out.stderr).contains("circular module dependency"),
        "expected circular dependency error, got: {}",
        String::from_utf8_lossy(&cyc_out.stderr)
    );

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
        assert_pe_machine(&std::fs::read(&single_exe).unwrap(), pe_machine, target);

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
        assert_pe_machine(&std::fs::read(&mm_exe).unwrap(), pe_machine, target);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// `--jit` and `--interp` both refuse a module with no `main`, with the
/// same diagnostic, rather than the JIT running its first function.
#[test]
fn cli_hare_jit_and_vm_refuse_a_module_without_main() {
    let src = b"export fn a() int = 3;\nexport fn b() int = 7;\n";
    for mode in ["--jit", "--interp"] {
        let out = run_hare_stdin(&["--hare", mode, "-"], src);
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{mode}: {err}");
        assert!(err.contains("no `main` function to run"), "{mode}: {err}");
    }
}

/// Without the Hare runtime, an abort, a failed bounds check, and a match or
/// switch that no case takes write the runtime's "Abort: path:line:col:
/// message" line and end the process abnormally.
#[test]
fn cli_hare_fallback_abort_writes_its_message() {
    let dir = temp_dir("fallback_abort");
    let cases = [
        (
            "abort.ha",
            "export fn main() void = {\n\tabort(\"it went wrong\");\n};\n",
            ":2:2: it went wrong",
        ),
        (
            "oob.ha",
            "export fn main() void = {\n\tlet a: [3]int = [1, 2, 3];\n\tlet i = len(a);\n\ta[i] = 4;\n};\n",
            ":4:3: slice or array access out of bounds",
        ),
        (
            "match.ha",
            "fn pick(n: int) (int | str | bool) = if (n == 0) 1 else true;\n\
             export fn main() void = {\n\tmatch (pick(2)) {\n\tcase int => void;\n\
             \tcase str => void;\n\t};\n};\n",
            ":3:13: no match case selects the value's type",
        ),
        (
            "switch.ha",
            "type e = enum { A, B };\nfn pick(n: int) e = n: e;\n\
             export fn main() void = {\n\tswitch (pick(5)) {\n\tcase e::A => void;\n\
             \tcase e::B => void;\n\t};\n};\n",
            ":4:14: no switch case matches the value",
        ),
    ];
    for (name, src, want) in cases {
        let ha = dir.join(name);
        std::fs::write(&ha, src).unwrap();
        let exe = dir.join(format!("{name}.exe"));
        let build = Command::new(badc_bin())
            .args(["--hare", "build", "-o"])
            .arg(&exe)
            .arg(&ha)
            .output()
            .expect("build");
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(&exe).output().expect("run");
        let err = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{name}: {err}");
        assert!(
            err.starts_with("Abort: ") && err.contains(want),
            "{name}: {err}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A single module run under `--interp` or `--jit`, or built as an
/// executable, has no Hare runtime: a bounds-checked access links against
/// the library's fallback, which reports an out-of-bounds index in the
/// runtime's form and aborts.
#[test]
fn cli_hare_without_the_runtime_reports_an_abort() {
    let dir = temp_dir("run_fallback");
    let body = |i: u32| {
        format!(
            "export fn main() void = {{\n\tlet a: [3]int = [1, 2, 3];\n\tlet i = {i}z;\n\ta[i] = 5;\n}};\n"
        )
    };
    let (good, bad) = (dir.join("good.ha"), dir.join("bad.ha"));
    std::fs::write(&good, body(1)).unwrap();
    std::fs::write(&bad, body(7)).unwrap();
    for mode in ["--interp", "--jit"] {
        let run = |path: &Path| {
            Command::new(badc_bin())
                .args(["--hare", mode])
                .arg(path)
                .output()
                .expect("run")
        };
        let ok = run(&good);
        assert!(
            ok.status.success(),
            "{mode}: {}",
            String::from_utf8_lossy(&ok.stderr)
        );
        let out = run(&bad);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{mode}: {err}");
        assert!(
            err.starts_with("Abort: ") && err.contains(":4:3: slice or array access out of bounds"),
            "{mode}: {err}"
        );
    }
    // An executable links the target's C library, which the fallback calls.
    for (src, ok) in [(&good, true), (&bad, false)] {
        let exe = src.with_extension("exe");
        let build = Command::new(badc_bin())
            .arg("--hare")
            .arg(src)
            .arg("-o")
            .arg(&exe)
            .output()
            .expect("build");
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(&exe).output().expect("run");
        let err = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.success(), ok, "{err}");
        assert_eq!(
            err.contains(":4:3: slice or array access out of bounds"),
            !ok,
            "{err}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A test build links the `test` module from the search path, so a test
/// source may declare one of its functions without importing it.
#[test]
fn cli_hare_test_build_links_the_test_module() {
    let dir = temp_dir("test_module");
    let lib = dir.join("lib");
    std::fs::create_dir_all(lib.join("test")).unwrap();
    std::fs::write(
        lib.join("test").join("util.ha"),
        "export fn require(keywords: str...) void = void;\n",
    )
    .unwrap();
    let root = dir.join("app");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("t+test.ha"),
        "fn test::require(keywords: str...) void;\n@test fn t() void = test::require(\"slow\");\n",
    )
    .unwrap();
    let exe = dir.join("t.exe");
    let out = Command::new(badc_bin())
        .args(["--hare", "test", "-L"])
        .arg(&lib)
        .arg("-o")
        .arg(&exe)
        .arg(&root)
        .output()
        .expect("badc --hare test");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe).output().expect("run");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The root module takes the namespace `-N` names, or, without `-N`, the
/// namespace of the module of the graph its directory holds; its
/// prototypes then bind to that namespace's symbols.
#[test]
fn cli_hare_root_module_takes_its_namespace() {
    let dir = temp_dir("root_namespace");
    let lib = dir.join("lib");
    for (module, ns) in [("foo", "foo"), ("test", "test")] {
        std::fs::create_dir_all(lib.join(module)).unwrap();
        std::fs::write(
            lib.join(module).join("m.ha"),
            "use defs;\nfn impl() int;\n@test fn t() void = assert(impl() == 7);\n",
        )
        .unwrap();
        let defs = lib.join("defs");
        std::fs::create_dir_all(&defs).unwrap();
        std::fs::write(
            defs.join(format!("{ns}.ha")),
            format!("export @symbol(\"{ns}.impl\") fn {ns}_impl() int = 7;\n"),
        )
        .unwrap();
    }
    for (module, ns_args) in [("foo", &["-N", "foo"][..]), ("test", &[][..])] {
        let exe = dir.join(format!("{module}.exe"));
        let out = Command::new(badc_bin())
            .args(["--hare", "test", "-L"])
            .arg(&lib)
            .args(ns_args)
            .arg("-o")
            .arg(&exe)
            .arg(lib.join(module))
            .output()
            .expect("badc --hare test");
        assert!(
            out.status.success(),
            "{module}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&exe).output().expect("run");
        assert!(
            run.status.success(),
            "{module}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    let bad = Command::new(badc_bin())
        .args(["--hare", "test", "-N", "a::1b", "x.ha"])
        .output()
        .expect("badc --hare test -N");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("invalid namespace 'a::1b'"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A module's `hare.ini` lists its sources for the active tags, in place of
/// the directory scan, and its `def` lines define the module's constants.
#[test]
fn cli_hare_module_config_selects_sources_and_definitions() {
    let dir = temp_dir("module_config");
    let cfg = dir.join("lib").join("cfg");
    std::fs::create_dir_all(cfg.join("extra")).unwrap();
    std::fs::write(
        cfg.join("hare.ini"),
        "# sources by tag\nsources = a.ha\ndef cfg::FLAVOR = 2\n\n[+extra]\nsources = extra/b.ha\n\n[^]\nsources = plain.ha\n",
    )
    .unwrap();
    std::fs::write(
        cfg.join("a.ha"),
        "export def FLAVOR: int = 1;\nexport fn get() int = FLAVOR + which();\n",
    )
    .unwrap();
    std::fs::write(cfg.join("extra").join("b.ha"), "fn which() int = 100;\n").unwrap();
    std::fs::write(cfg.join("plain.ha"), "fn which() int = 10;\n").unwrap();
    std::fs::write(cfg.join("unlisted.ha"), "this is not Hare\n").unwrap();
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(
        app.join("main.ha"),
        "use cfg;\n@symbol(\"exit\") fn c_exit(status: int) never;\nexport fn main() void = c_exit(cfg::get());\n",
    )
    .unwrap();
    for (tags, want) in [(&[][..], 12), (&["-T", "+extra"][..], 102)] {
        let out = Command::new(badc_bin())
            .args(["--hare", "run", "-L"])
            .arg(dir.join("lib"))
            .args(tags)
            .arg(&app)
            .output()
            .expect("badc --hare run");
        assert_eq!(
            out.status.code(),
            Some(want),
            "{tags:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// With the runtime and the `test` module on the search path, a test build
/// selects every module's sources with the `test` tag, as `hare test`
/// does, so the runtime's test entry and the `test` module's runner are
/// compiled; without the runtime only the root's are.
#[test]
fn cli_hare_test_build_selects_every_modules_test_sources() {
    let dir = temp_dir("module_runner");
    let lib = dir.join("lib");
    for (module, files) in [
        (
            "rt",
            &[
                ("hare.ini", "sources = a.ha\n[+test]\nsources = t.ha\n"),
                ("a.ha", "export fn rt_a() void = void;\n"),
                ("t.ha", "export fn rt_t() void = void;\n"),
            ][..],
        ),
        (
            "test",
            &[
                ("util.ha", "export fn require(k: str...) void = void;\n"),
                ("run+test.ha", "export fn run() void = void;\n"),
            ][..],
        ),
    ] {
        std::fs::create_dir_all(lib.join(module)).unwrap();
        for (name, text) in files {
            std::fs::write(lib.join(module).join(name), text).unwrap();
        }
    }
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("m.ha"), "@test fn t() void = void;\n").unwrap();
    let out = Command::new(badc_bin())
        .args(["--hare", "test", "-v", "--target=linux-x64", "-L"])
        .arg(&lib)
        .arg("-o")
        .arg(dir.join("t.out"))
        .arg(&app)
        .output()
        .expect("badc --hare test");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("compiling rt (2 .ha"), "{err}");
    assert!(err.contains("compiling test (2 .ha"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// On macOS Hare's runtime starts from the C library's `main`, as the
/// `hare` driver's platform table has it: the `libc` tag selects its
/// sources, the root's `main` is `.main`, and the runtime runs the `@init`
/// table and, in a test build without the `test` module, badc's runner the
/// `@test` table, both bounded by ld64's section symbols.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn cli_hare_macos_runtime_starts_from_the_c_main() {
    let dir = temp_dir("macos_libc_rt");
    let rt = dir.join("lib").join("rt");
    std::fs::create_dir_all(&rt).unwrap();
    std::fs::write(
        rt.join("start+libc.ha"),
        r#"@symbol(".main") fn hare_main() void;
@symbol("section$start$__DATA$__hare_init") const init_start: [*]*fn() void;
@symbol("section$end$__DATA$__hare_init") const init_end: [*]*fn() void;
export @symbol("main") fn start(argc: int, argv: nullable *opaque) int = {
	const n = (&init_end: uintptr - &init_start: uintptr): size / size(*fn() void);
	for (let i = 0z; i < n; i += 1) init_start[i]();
	hare_main();
	return 0;
};
"#,
    )
    .unwrap();
    std::fs::write(rt.join("start-libc.ha"), "this is not Hare\n").unwrap();
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(
        app.join("m.ha"),
        r#"@symbol("exit") fn c_exit(status: int) never;
let x: int = 0;
@init fn setup() void = { x += 5; };
@test fn t() void = c_exit(x + 2);
export fn main() void = c_exit(x);
"#,
    )
    .unwrap();
    for (subcmd, want) in [("run", 5), ("test", 7)] {
        let out = Command::new(badc_bin())
            .args(["--hare", subcmd, "--target=macos-aarch64", "-L"])
            .arg(dir.join("lib"))
            .arg(&app)
            .output()
            .expect("badc --hare");
        assert_eq!(
            out.status.code(),
            Some(want),
            "{subcmd}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Hare code keeps the x86-64 frame pointer at `-O` too, since the
/// runtime's backtraces walk the chain of frame records.
#[test]
fn cli_hare_x86_64_code_keeps_the_frame_pointer() {
    let src = b"fn h() void;\nexport fn f(x: int) int = {\n\th();\n\treturn x + 1;\n};\n";
    let out = run_hare_stdin(
        &["--hare", "-S", "-O", "--target=linux-x64", "-o", "-", "-"],
        src,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let listing = String::from_utf8_lossy(&out.stdout);
    assert!(
        listing.contains("pushq\t%rbp") && listing.contains("movq\t%rsp, %rbp"),
        "{listing}"
    );
}

/// `badc --hare run` reports a program a signal ended as a POSIX shell
/// does, 128 plus the signal number: an abort without the runtime ends in
/// SIGABRT, 134.
#[cfg(unix)]
#[test]
fn cli_hare_run_reports_a_signal_as_the_shell_does() {
    let dir = temp_dir("run_signal");
    let ha = dir.join("abort.ha");
    std::fs::write(&ha, "export fn main() void = {\n\tabort(\"stop\");\n};\n").unwrap();
    let out = Command::new(badc_bin())
        .args(["--hare", "run"])
        .arg(&ha)
        .output()
        .expect("badc --hare run");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(128 + 6), "{err}");
    assert!(err.contains("Abort: "), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A C library function that a `@symbol` declaration names binds under
/// `--jit` with an object input, as in a native link, and the object's own
/// definition of it wins.
#[test]
fn cli_hare_a_symbol_declaration_of_a_c_function_binds_under_the_jit_with_an_object() {
    let dir = temp_dir("jit_c_library");
    let ha = dir.join("p.ha");
    std::fs::write(
        &ha,
        "@symbol(\"cbrt\") fn cbrt(x: f64) f64;\n\
         @symbol(\"exit\") fn c_exit(code: int) never;\n\
         export fn main() void = {\n\tlet x: f64 = 8.0;\n\tc_exit(cbrt(x): int);\n};\n",
    )
    .unwrap();
    let object = |name: &str, text: &str| {
        let (c, o) = (dir.join(format!("{name}.c")), dir.join(format!("{name}.o")));
        std::fs::write(&c, text).unwrap();
        let out = Command::new(badc_bin())
            .arg("-c")
            .arg(&c)
            .arg("-o")
            .arg(&o)
            .output()
            .expect("badc -c");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        o
    };
    let helper = object("u", "int unused_helper(void) { return 0; }\n");
    let own = object("own", "double cbrt(double x) { return x + 1.0; }\n");
    for (obj, want) in [(&helper, 2), (&own, 9)] {
        let out = Command::new(badc_bin())
            .arg("--jit")
            .arg(&ha)
            .arg(obj)
            .output()
            .expect("badc --jit");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(want), "{}: {err}", obj.display());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A match whose cases leave a type of its value unselected is reported as
/// `match-not-exhaustive`: a warning by default, an error under
/// `-Werror=match-not-exhaustive`, nothing under `-Wno-match-not-exhaustive`,
/// in single-module mode, whether it checks or compiles, and in
/// `badc --hare build`.
#[test]
fn cli_hare_reports_a_non_exhaustive_match() {
    let dir = temp_dir("match_not_exhaustive");
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    let main = app.join("main.ha");
    std::fs::write(
        &main,
        "fn f(p: nullable *int) int = {\n\
         \tmatch (p) {\n\
         \tcase null => void;\n\
         \t};\n\
         \treturn 1;\n\
         };\n\
         export fn main() void = {\n\
         \tlet x = 5;\n\
         \tassert(f(&x) == 1);\n\
         };\n",
    )
    .unwrap();
    let run = |args: &[&str], input: &Path| {
        Command::new(badc_bin())
            .args(args)
            .arg(input)
            .output()
            .expect("run badc --hare")
    };
    let text = "match expression is not exhaustive: no case for '*int' [B3035] \
                [-Wmatch-not-exhaustive]";
    let obj = dir.join("main.o");
    let exe = dir.join("app.out");
    let (obj, exe) = (obj.to_str().unwrap(), exe.to_str().unwrap());
    let modes: [(&[&str], &Path); 3] = [
        (&["--hare", "-fsyntax-only"], &main),
        (&["--hare", "-c", "-o", obj], &main),
        (&["--hare", "build", "-o", exe], &app),
    ];
    for (mode, input) in modes {
        let warned = run(mode, input);
        let err = String::from_utf8_lossy(&warned.stderr);
        assert!(warned.status.success(), "{mode:?}: {err}");
        assert!(
            err.contains(&format!("main.ha:2: warning: {text}")),
            "{mode:?}: {err}"
        );

        let raised = run(
            &[mode, &["-Werror=match-not-exhaustive"][..]].concat(),
            input,
        );
        let err = String::from_utf8_lossy(&raised.stderr);
        assert!(!raised.status.success(), "{mode:?}: {err}");
        assert!(
            err.contains(&format!("main.ha:2: error: {text}")),
            "{mode:?}: {err}"
        );

        let silenced = run(&[mode, &["-Wno-match-not-exhaustive"][..]].concat(), input);
        let err = String::from_utf8_lossy(&silenced.stderr);
        assert!(silenced.status.success(), "{mode:?}: {err}");
        assert!(!err.contains("match expression"), "{mode:?}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A module that draws a warning and then fails a check reports both.
#[test]
fn cli_hare_reports_the_warnings_of_a_module_that_fails() {
    let dir = temp_dir("warning_then_error");
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    let main = app.join("main.ha");
    std::fs::write(
        &main,
        "fn f(p: nullable *int) int = {\n\
         \tmatch (p) {\n\
         \tcase null => void;\n\
         \t};\n\
         \treturn 1;\n\
         };\n\
         export fn main() void = { let x: int = \"s\"; };\n",
    )
    .unwrap();
    let obj = dir.join("main.o");
    let exe = dir.join("app.out");
    let (obj, exe) = (obj.to_str().unwrap(), exe.to_str().unwrap());
    let modes: [(&[&str], &Path); 3] = [
        (&["--hare", "-fsyntax-only"], &main),
        (&["--hare", "-c", "-o", obj], &main),
        (&["--hare", "build", "-o", exe], &app),
    ];
    for (mode, input) in modes {
        let out = Command::new(badc_bin())
            .args(mode)
            .arg(input)
            .output()
            .expect("run badc --hare");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{mode:?}: {err}");
        let warning = err.find("main.ha:2: warning: match expression is not exhaustive");
        let error = err.find("main.ha:7:40: error: type 'str' is not assignable to 'int'");
        assert!(
            warning.zip(error).is_some_and(|(w, e)| w < e),
            "{mode:?}: {err}"
        );
    }
}

/// The Hare drivers take the C driver's target spellings, link the libraries
/// `-l` names, and print the interpreted SSA for `--dump-ssa` under
/// `--interp`.
#[test]
fn cli_hare_takes_target_spellings_libraries_and_interp_dump() {
    let dir = temp_dir("spellings");
    let ha = dir.join("root.ha");
    std::fs::write(
        &ha,
        "@symbol(\"sqrt\") fn c_sqrt(x: f64) f64;\n\
         export fn main() void = {\n\tif (c_sqrt(49.0) != 7.0) abort(\"sqrt\");\n};\n",
    )
    .unwrap();
    let pe = dir.join("root_arm64.exe");
    let out = Command::new(badc_bin())
        .args(["--hare", "--target=windows-arm64", "-o"])
        .arg(&pe)
        .arg(&ha)
        .output()
        .expect("link");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_pe_machine(&std::fs::read(&pe).unwrap(), 0xAA64, "windows-arm64");

    for (i, args) in [["build", "-lm"], ["build", "-l"]].iter().enumerate() {
        let exe = dir.join(format!("root{i}.exe"));
        let mut cmd = Command::new(badc_bin());
        cmd.arg("--hare").args(args);
        if args[1] == "-l" {
            cmd.arg("m");
        }
        let out = cmd.arg("-o").arg(&exe).arg(&ha).output().expect("build");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&exe).output().expect("run");
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    let exe = dir.join("single.exe");
    let out = Command::new(badc_bin())
        .args(["--hare", "-lm", "-o"])
        .arg(&exe)
        .arg(&ha)
        .output()
        .expect("link");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(Command::new(&exe).status().expect("run").success());

    // The Linux runtime bounds its tables by an INSERT script, which a link
    // with the C library does not take.
    let rt = dir.join("lib").join("rt");
    std::fs::create_dir_all(&rt).unwrap();
    std::fs::write(rt.join("rt.ha"), "export fn init() void = void;\n").unwrap();
    std::fs::write(
        rt.join("hare.sc"),
        "SECTIONS { .x : { *(.x) } } INSERT AFTER .data;\n",
    )
    .unwrap();
    let out = Command::new(badc_bin())
        .args(["--hare", "build", "--target=linux-x64", "-lm", "-L"])
        .arg(dir.join("lib"))
        .arg("-o")
        .arg(dir.join("linux.out"))
        .arg(&ha)
        .output()
        .expect("build");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("INSERT linker script"),
        "{err}"
    );

    let vm = Command::new(badc_bin())
        .args(["--hare", "--interp", "--dump-ssa"])
        .arg(dir.join("root.ha"))
        .output()
        .expect("interp");
    assert!(String::from_utf8_lossy(&vm.stderr).contains("; name=main\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Declare the lowered signature in C to observe RAX directly. An ordinary
/// aggregate call could ignore it and read only the caller's buffer.
#[test]
fn cli_hare_x64_returns_the_hidden_result_pointer() {
    let dir = temp_dir("x64-out-pointer");
    let ha = dir.join("lib.ha");
    std::fs::write(
        &ha,
        r#"
export type big = struct { a: u64, b: u64, c: u64 };
export fn make_big(n: u64) big = big { a = n, b = n + 1, c = n + 2 };
fn record(n: u64) void;
export fn forward_big(n: u64) big = {
    defer record(n);
    if (n == 0) return make_big(10);
    return make_big(n + 1);
};
export type large = struct { words: [1024]u64 };
export fn make_large(n: u64) large = large { words = [n...] };

// A separately compiled object leaves the large aggregate copy to the runtime.
export @symbol("rt.memcpy") fn copy_bytes(dst: *opaque, src: *opaque, n: size) void = {
    let d = dst: *[*]u8, s = src: *[*]u8;
    for (let i = 0z; i < n; i += 1) d[i] = s[i];
};
"#,
    )
    .unwrap();
    let c = dir.join("main.c");
    std::fs::write(
        &c,
        r#"
struct big { unsigned long long a, b, c; };
struct large { unsigned long long words[1024]; };
extern void *make_big(struct big *, unsigned long long);
extern void *forward_big(struct big *, unsigned long long);
extern void *make_large(struct large *, unsigned long long);
static unsigned long long seen = 99;
void record(unsigned long long n) { seen = n; }
int main(void) {
    struct big x;
    struct large y;
    if (make_big(&x, 40) != &x) return 1;
    if (x.a != 40 || x.b != 41 || x.c != 42) return 2;
    if (forward_big(&x, 0) != &x || x.a != 10 || x.c != 12 || seen != 0) return 3;
    if (forward_big(&x, 6) != &x || x.a != 7 || x.c != 9 || seen != 6) return 4;
    if (make_large(&y, 73) != &y) return 5;
    return y.words[0] != 73 || y.words[1023] != 73;
}
"#,
    )
    .unwrap();
    for (target, native) in [
        (
            "linux-x64",
            cfg!(all(target_os = "linux", target_arch = "x86_64")),
        ),
        (
            "windows-x64",
            cfg!(all(target_os = "windows", target_arch = "x86_64")),
        ),
    ] {
        for opt in ["-O0", "-O"] {
            let obj = dir.join(format!("{target}{opt}.o"));
            let exe = dir.join(format!("{target}{opt}.exe"));
            let flag = format!("--target={target}");
            let out = Command::new(badc_bin())
                .args(["--hare", &flag, opt, "--verify-ssa", "-c", "-o"])
                .arg(&obj)
                .arg(&ha)
                .output()
                .expect("compile Hare");
            assert!(
                out.status.success(),
                "{target} {opt}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let out = Command::new(badc_bin())
                .args([&flag[..], "-o"])
                .arg(&exe)
                .arg(&c)
                .arg(&obj)
                .output()
                .expect("link C caller");
            assert!(
                out.status.success(),
                "{target} {opt}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            if native {
                let status = Command::new(&exe).status().expect("run C caller");
                assert_eq!(status.code(), Some(0), "{target} {opt}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// `harec` puts `@init` and `@fini` only in the tables Hare's runtime runs,
/// on every target, so a Hare object linked into a C program without that
/// runtime runs no `@init`.
#[test]
fn cli_hare_object_in_a_c_program_runs_no_init() {
    let dir = temp_dir("init-in-c");
    let ha = dir.join("lib.ha");
    std::fs::write(
        &ha,
        "let x: int = 0;\n@init fn setup() void = { x = 1; };\nexport fn get() int = x;\n",
    )
    .unwrap();
    let obj = dir.join("lib.o");
    let out = Command::new(badc_bin())
        .args(["--hare", "-c", "-o"])
        .arg(&obj)
        .arg(&ha)
        .output()
        .expect("compile");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let c = dir.join("main.c");
    std::fs::write(&c, "int get(void);\nint main(void) { return get(); }\n").unwrap();
    let exe = dir.join("main.exe");
    let out = Command::new(badc_bin())
        .arg("-o")
        .arg(&exe)
        .arg(&c)
        .arg(&obj)
        .output()
        .expect("link");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe).status().expect("run");
    assert_eq!(run.code(), Some(0), "@init ran outside Hare's runtime");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A module's `hare.ini` `libs` reaches the link and, with the runtime, adds
/// the C library, as `hare build` does; a `hare.ini` without `sources` keeps
/// the directory's files.
#[test]
fn cli_hare_module_ini_libs_link_the_c_library() {
    let dir = temp_dir("ini-libs");
    let lib = dir.join("lib");
    let mathy = lib.join("mathy");
    std::fs::create_dir_all(&mathy).unwrap();
    std::fs::write(
        mathy.join("mathy.ha"),
        "@symbol(\"sqrt\") fn c_sqrt(x: f64) f64;\n\
         export fn root(x: f64) f64 = c_sqrt(x);\n",
    )
    .unwrap();
    let ini = mathy.join("hare.ini");
    std::fs::write(
        &ini,
        "[+windows]\nlibs = -lbcrypt\n[-windows]\nlibs = -l m\n",
    )
    .unwrap();
    let ha = dir.join("main.ha");
    std::fs::write(
        &ha,
        "use mathy;\nexport fn main() void = {\n\tif (mathy::root(49.0) != 7.0) abort(\"sqrt\");\n};\n",
    )
    .unwrap();
    let build = |args: &[&str], out: &str| {
        Command::new(badc_bin())
            .args(["--hare", "build", "-L"])
            .arg(&lib)
            .args(args)
            .arg("-o")
            .arg(dir.join(out))
            .arg(&ha)
            .output()
            .expect("build")
    };
    let out = build(&[], "main.exe");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        Command::new(dir.join("main.exe"))
            .status()
            .expect("run")
            .success()
    );

    // With the Linux runtime the library selects the C library, whose link
    // does not take the runtime's INSERT script.
    let rt = lib.join("rt");
    std::fs::create_dir_all(&rt).unwrap();
    std::fs::write(rt.join("rt.ha"), "export fn init() void = void;\n").unwrap();
    std::fs::write(
        rt.join("hare.sc"),
        "SECTIONS { .x : { *(.x) } } INSERT AFTER .data;\n",
    )
    .unwrap();
    let out = build(&["--target=linux-x64"], "linux.out");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("INSERT linker script"),
        "{err}"
    );

    std::fs::write(&ini, "libs = -Wl,-z\n").unwrap();
    let out = build(&[], "bad.exe");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("invalid link flag"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A global array indexed in a loop, directly and through a slice, links on
/// every target at -O0 and -O: an executable this driver links is position
/// independent, and a `-c` object takes the form such a link needs. The
/// checked accesses link the runtime fallback, so the separate link takes the
/// unchecked form. Each host runs the programs built for it.
#[test]
fn cli_hare_indexed_globals_link_as_position_independent_code() {
    let dir = temp_dir("pie_globals");
    let decls = "@symbol(\"exit\") fn cexit(v: int) void;\n\
                 let zeros: [256]int = [0...];\n\
                 let ones: [256]int = [1...];\n\
                 const twos: [256]int = [2...];\n\
                 let k: int = 3;\n";
    let checked = dir.join("checked.ha");
    std::fs::write(
        &checked,
        format!(
            "{decls}export fn main() void = {{\n\
             \tconst sl: []int = ones[..];\n\
             \tfor (let i = 0; i < 256; i += 1) {{ zeros[i] = i * k; sl[i] += twos[i]; }};\n\
             \tcexit(zeros[k] - 9 + ones[k] - 3 + twos[k] - 2 + sl[k] - 3);\n}};\n"
        ),
    )
    .unwrap();
    let unchecked = dir.join("unchecked.ha");
    std::fs::write(
        &unchecked,
        format!(
            "{decls}export fn main() void = {{\n\
             \tconst z = &zeros: *[*]int, o = &ones: *[*]int, t = &twos: *[*]int;\n\
             \tfor (let i = 0; i < 256; i += 1) {{ z[i] = i * k; o[i] += t[i]; }};\n\
             \tcexit(z[k] - 9 + o[k] - 3 + t[k] - 2);\n}};\n"
        ),
    )
    .unwrap();
    let host = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-aarch64",
        ("macos", "aarch64") => "macos-aarch64",
        ("windows", "x86_64") => "windows-x64",
        ("windows", "aarch64") => "windows-aarch64",
        _ => "",
    };
    let check = |cmd: &mut Command, what: &str| {
        let out = cmd.output().expect("run badc");
        assert!(
            out.status.success(),
            "{what}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    for target in [
        "linux-x64",
        "linux-aarch64",
        "macos-aarch64",
        "windows-x64",
        "windows-aarch64",
    ] {
        let ext = if target.starts_with("windows") {
            ".exe"
        } else {
            ""
        };
        for opt in ["-O0", "-O"] {
            let tf = format!("--target={target}");
            let one = dir.join(format!("one_{target}{opt}{ext}"));
            let obj = dir.join(format!("two_{target}{opt}.o"));
            let two = dir.join(format!("two_{target}{opt}{ext}"));
            let what = format!("{target} {opt}");
            let mut c = Command::new(badc_bin());
            check(
                c.args(["--hare", opt, &tf, "-o"]).arg(&one).arg(&checked),
                &what,
            );
            let mut c = Command::new(badc_bin());
            check(
                c.args(["--hare", opt, &tf, "-c", "-o"])
                    .arg(&obj)
                    .arg(&unchecked),
                &what,
            );
            let mut c = Command::new(badc_bin());
            check(c.args([&tf, "-o"]).arg(&two).arg(&obj), &what);
            if target == host {
                for exe in [&one, &two] {
                    let st = Command::new(exe).status().expect("run the program");
                    assert_eq!(st.code(), Some(0), "{what}: {}", exe.display());
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A shared library exports the module's `export`ed functions, and a program that loads it runs
/// the `@init` functions first.
#[test]
fn cli_hare_links_a_shared_library() {
    let dir = temp_dir("shared");
    let source = dir.join("counter.ha");
    std::fs::write(
        &source,
        "let calls: int = 0;\n\
         @init fn start() void = { calls = 10; };\n\
         export fn square(x: int) int = { calls += 1; return x * x; };\n\
         export fn count() int = calls;\n\
         fn hidden(x: int) int = x + 1;\n",
    )
    .unwrap();
    let hare = |args: &[&str]| {
        let out = Command::new(badc_bin())
            .args(["--hare", "-q"])
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.success(), text)
    };
    for (target, magic) in [
        ("linux-x64", &b"\x7fELF"[..]),
        ("linux-aarch64", b"\x7fELF"),
        ("macos-aarch64", b"\xcf\xfa\xed\xfe"),
        ("windows-x64", b"MZ"),
        ("windows-aarch64", b"MZ"),
    ] {
        let target_arg = format!("--target={target}");
        let (linked, text) = hare(&[&target_arg, "--shared", "counter.ha", "-o", target]);
        assert!(linked, "{target}: {text}");
        let image = std::fs::read(dir.join(target)).unwrap();
        assert!(image.starts_with(magic), "{target}");
        let has = |name: &[u8]| image.windows(name.len()).any(|w| w == name);
        assert!(has(b"square\0") && has(b"count\0"), "{target}");
    }
    let (linked, text) = hare(&["--shared", "counter.ha"]);
    assert!(linked, "{text}");
    let suffix = std::env::consts::DLL_SUFFIX;
    let library = dir.join(format!("counter{suffix}"));
    assert!(library.exists(), "the default name ends in {suffix}");

    if cfg!(unix) {
        let program = dir.join("use.c");
        std::fs::write(
            &program,
            "#include <dlfcn.h>\n\
             int main(int n, char **args) {\n\
             void *l = dlopen(args[1], RTLD_NOW);\n\
             if (!l || dlsym(l, \"hidden\")) return 1;\n\
             int (*square)(int) = (int (*)(int))dlsym(l, \"square\");\n\
             int (*count)(void) = (int (*)(void))dlsym(l, \"count\");\n\
             return square(7) == 49 && count() == 11 ? 42 : 2;\n}\n",
        )
        .unwrap();
        let exe = dir.join("use");
        let built = Command::new(badc_bin())
            .arg("-q")
            .arg(&program)
            .arg("-o")
            .arg(&exe)
            .status()
            .unwrap();
        assert!(built.success());
        let ran = Command::new(&exe).arg(&library).status().unwrap();
        assert_eq!(ran.code(), Some(42));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_hare_takes_the_options_of_the_vm_and_of_the_colors() {
    let dir = temp_dir("vm_options");
    let freed =
        "export fn main() void = {\n\tlet p: *int = alloc(42)!;\n\tfree(p);\n\t*p = 7;\n};\n";
    std::fs::write(dir.join("freed.ha"), freed).unwrap();
    std::fs::write(
        dir.join("bad.ha"),
        "export fn main() void = { let y: str = 1; };\n",
    )
    .unwrap();
    let hare = |args: &[&str]| {
        let out = Command::new(badc_bin())
            .args(["--hare", "-q"])
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.success(), text)
    };
    let (passed, text) = hare(&["--interp", "--track-pointers", "freed.ha"]);
    assert!(!passed && text.contains("use-after-free: write"), "{text}");
    let (passed, text) = hare(&["--track-pointers", "freed.ha", "-o", "x"]);
    assert!(!passed && text.contains("require --interp"), "{text}");
    let (_, text) = hare(&["--interp", "--trace", "freed.ha"]);
    assert!(text.contains("main b0 "), "{text}");

    let error = |color: &str| hare(&[color, "-fsyntax-only", "bad.ha"]).1;
    assert!(error("-fdiagnostics-color=always").contains("\x1b["));
    assert!(error("-fdiagnostics-color").contains("\x1b["));
    assert!(!error("-fdiagnostics-color=never").contains("\x1b["));
    assert!(!error("-fno-diagnostics-color").contains("\x1b["));
    let (passed, text) = hare(&["-fdiagnostics-color=some", "bad.ha"]);
    assert!(!passed && text.contains("`always`, `never`"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
