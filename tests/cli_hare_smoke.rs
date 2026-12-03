//! CLI end-to-end tests for `badc --hare`, `badc --hare build|run|test`, and direct `.ha` inputs.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn badc_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("badc_hare_cli_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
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

    // 3. Cross-target `--jit` is rejected cleanly.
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
    assert!(
        stderr_m.contains("subpkg/err.ha:"),
        "expected stripped subpkg/err.ha in stderr, got: {stderr_m}"
    );
    assert!(
        !stderr_m.contains(&format!("{prefix}subpkg/err.ha")),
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
    assert_eq!(String::from_utf8_lossy(&run_built.stdout), "A\n");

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

    // 5. Failing `@test` compiles cleanly and fails at runtime (not compile time).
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
