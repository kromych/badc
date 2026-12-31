//! End-to-end tests of relocatable WebAssembly `.o` (`linking` v2),
//! `ar(5)` archive indexing, built-in Wasm static linker, CLI flags, and
//! LLVM/Clang `--target=wasm32 -c` object interoperability, validated and
//! executed under Node.js V8.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn tempdir(name: &str) -> TempDir {
    TempDir::new(&format!("badc-wasm-link-{name}"))
}

fn write_src(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).expect("write source");
    p
}

fn run_badc(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(badc())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run badc")
}

fn must_badc(dir: &Path, args: &[&str]) -> std::process::Output {
    let out = run_badc(dir, args);
    assert!(
        out.status.success() && common::signatures_match(&out),
        "badc {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

#[test]
fn interp_links_heap_base_and_grows_linear_memory() {
    let dir = tempdir("interp-pages");
    write_src(
        &dir,
        "pages.c",
        r#"
#include <stddef.h>
extern unsigned char __heap_base[];
static unsigned char *saved = __heap_base + 17;
int main(int argc, char **argv) {
    unsigned char *heap = __heap_base;
    size_t pages = __builtin_wasm_memory_size(0);
    if (saved != heap + 17 || (size_t)heap % 16 || !heap) return 1;
    if (pages == 0 || (size_t)heap + 18 > pages * 65536) return 2;
    *saved = 45;
    if (__builtin_wasm_memory_grow(0, 0) != pages) return 3;
    if (__builtin_wasm_memory_grow(0, 2) != pages) return 4;
    if (__builtin_wasm_memory_size(0) != pages + 2 || heap[17] != 45) return 5;
    volatile unsigned char *chunk = (unsigned char *)(pages * 65536);
    if (chunk[0] || chunk[131071]) return 6;
    chunk[131071] = 99;
    if (__builtin_wasm_memory_grow(0, (size_t)-1) != (size_t)-1) return 7;
    if (__builtin_wasm_memory_size(0) != pages + 2 || chunk[131071] != 99) return 8;
    return 0;
}
"#,
    );
    for target in ["wasm32", "wasm32-wasi", "wasm64", "wasm64-wasi"] {
        let target = format!("--target={target}");
        must_badc(&dir, &[&target, "--interp", "pages.c"]);
        must_badc(
            &dir,
            &[
                &target,
                "--interp",
                "--track-pointers",
                "pages.c",
                "extra argument",
            ],
        );
    }
}

/// Run a short Node.js script with `wasm_path` as `process.argv[2]` and return stdout.
fn run_node(script: &str, wasm_path: &Path) -> String {
    let out = Command::new("node")
        .arg("-e")
        .arg(script)
        .arg(wasm_path)
        .output()
        .expect("run node");
    assert!(
        out.status.success(),
        "node failed for {}:\nstdout: {}\nstderr: {}",
        wasm_path.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Validate a `.wasm` binary with V8, run `__wasm_call_ctors` if exported, call
/// `entry` (default `main`), and return its `i32` result.
fn node_exec_i32(wasm_path: &Path, entry: &str) -> i32 {
    let script = format!(
        r#"
        const fs = require('fs');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) {{
            new WebAssembly.Module(bytes);
            process.exit(2);
        }}
        const mod = new WebAssembly.Module(bytes);
        const inst = new WebAssembly.Instance(mod, {{}});
        if (typeof inst.exports.__wasm_call_ctors === 'function') {{
            inst.exports.__wasm_call_ctors();
        }}
        const res = inst.exports[{entry:?}]();
        console.log(res === undefined ? 0 : (Number(res) | 0));
        "#
    );
    run_node(&script, wasm_path)
        .parse::<i32>()
        .expect("parse node i32 output")
}

/// Verify a relocatable `.o` passes V8 `WebAssembly.validate`.
fn node_validate_only(wasm_path: &Path) {
    let script = r#"
        const fs = require('fs');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) {
            new WebAssembly.Module(bytes);
            process.exit(2);
        }
        console.log('ok');
    "#;
    assert_eq!(run_node(script, wasm_path), "ok");
}

#[test]
fn relocatable_object_validates_and_roundtrips() {
    let dir = tempdir("reloc-obj");
    let src = write_src(
        &dir,
        "unit.c",
        r#"
        extern int ext_fn(int);
        __attribute__((import_module("host"), import_name("cb"))) extern int host_cb(int);
        __attribute__((weak)) extern int weak_opt(int);
        static int local_helper(int x) { return x + 3; }
        int shared_val = 10;
        static int private_val = 20;
        __attribute__((export_name("pub_api"))) int exported_fn(int x) {
            return ext_fn(x) + host_cb(x) + (weak_opt ? weak_opt(x) : 0)
                + local_helper(shared_val + private_val);
        }
        "#,
    );
    let obj = dir.join("unit.o");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "-c",
            src.to_str().unwrap(),
            "-o",
            obj.to_str().unwrap(),
        ],
    );
    if common::requires("node", common::node_runs()) {
        node_validate_only(&obj);
    }

    let bytes = std::fs::read(&obj).expect("read unit.o");
    assert!(badc::is_wasm_binary(&bytes));
    assert!(badc::is_wasm_object(&bytes));
    assert!(badc::is_native_object(&bytes));
    assert_eq!(
        badc::detect_binary_format(&bytes),
        Some(badc::BinaryFormat::Wasm)
    );

    let parsed = badc::parse_wasm_object(&bytes, "unit.o").expect("parse unit.o");
    assert_eq!(parsed.funcs.len(), 2);
    assert_eq!(parsed.func_imports.len(), 3);
    assert!(parsed.exports.iter().any(|e| e.name == "pub_api"));

    let ar_syms = badc::wasm_archive_symbols(&bytes).expect("archive symbols");
    assert!(ar_syms.contains(&String::from("exported_fn")));
    assert!(ar_syms.contains(&String::from("shared_val")));
    assert!(!ar_syms.contains(&String::from("local_helper")));
    assert!(!ar_syms.contains(&String::from("private_val")));
    assert!(!ar_syms.contains(&String::from("ext_fn")));
}

#[test]
fn multi_tu_globals_statics_fn_ptr_equality_and_tls() {
    let dir = tempdir("multi-tu");
    let a = write_src(
        &dir,
        "a.c",
        r#"
        extern int b_val;
        extern int b_add(int x);
        extern int (*b_get_fp(void))(int);
        extern int b_secret(void);
        extern _Thread_local int b_tls;

        static int counter = 100;
        static int secret(void) { return 7; }
        int shared_fn(int x) { return x * 3 + 1; }
        int *ptr_to_b = &b_val;
        int (*fp_to_b)(int) = b_add;

        int main(void) {
            int same_fp = (b_get_fp() == shared_fn) ? 1 : 0;
            int v1 = *ptr_to_b + fp_to_b(5) + b_secret() + secret() + counter + b_tls;
            return same_fp * 1000 + v1;
        }
        "#,
    );
    let b = write_src(
        &dir,
        "b.c",
        r#"
        extern int shared_fn(int x);

        static int counter = 999;
        static int secret(void) { return 11; }
        int b_val = 42;
        _Thread_local int b_tls = 13;

        int b_add(int x) { return shared_fn(x) + 2; }
        int (*b_get_fp(void))(int) { return shared_fn; }
        int b_secret(void) { return secret() + (counter == 999 ? 1 : 0); }
        "#,
    );

    for opt in [&[][..], &["-O"][..]] {
        let a_o = dir.join("a.o");
        let b_o = dir.join("b.o");
        let out_wasm = dir.join("app.wasm");

        let mut args_a = vec!["-q", "--target=wasm32", "-c"];
        args_a.extend_from_slice(opt);
        args_a.extend_from_slice(&[a.to_str().unwrap(), "-o", a_o.to_str().unwrap()]);
        must_badc(&dir, &args_a);

        let mut args_b = vec!["-q", "--target=wasm32", "-c"];
        args_b.extend_from_slice(opt);
        args_b.extend_from_slice(&[b.to_str().unwrap(), "-o", b_o.to_str().unwrap()]);
        must_badc(&dir, &args_b);

        must_badc(
            &dir,
            &[
                "-q",
                "--target=wasm32",
                a_o.to_str().unwrap(),
                b_o.to_str().unwrap(),
                "-o",
                out_wasm.to_str().unwrap(),
            ],
        );

        if common::requires("node", common::node_runs()) {
            // same_fp=1 -> 1000; b_val=42; fp_to_b(5)=18; b_secret=12; secret=7;
            // counter=100; b_tls=13 -> 1192
            assert_eq!(node_exec_i32(&out_wasm, "main"), 1192);
        }
    }
}

#[test]
fn archive_indexing_pull_group_and_whole_archive() {
    let dir = tempdir("archive");
    write_src(
        &dir,
        "add.c",
        "int my_add(int a, int b) { return a + b; }\n",
    );
    write_src(
        &dir,
        "mul.c",
        "int my_mul(int a, int b) { return a * b; }\n",
    );
    write_src(
        &dir,
        "unused.c",
        "extern int never_defined(void);\nint unused_fn(void) { return never_defined(); }\n",
    );
    let grp_a_c = write_src(
        &dir,
        "grp_a.c",
        "extern int grp_b(int x);\nint grp_a(int x) { return x <= 0 ? 1 : grp_b(x - 1) + 2; }\n",
    );
    let grp_b_c = write_src(
        &dir,
        "grp_b.c",
        "extern int grp_a(int x);\nint grp_b(int x) { return x <= 0 ? 3 : grp_a(x - 1) + 4; }\n",
    );
    let main_c = write_src(
        &dir,
        "main.c",
        r#"
        extern int my_add(int, int);
        extern int my_mul(int, int);
        extern int grp_a(int);
        int main(void) { return my_add(10, my_mul(3, 4)) + grp_a(3); }
        "#,
    );

    for name in ["add", "mul", "unused", "grp_a", "grp_b"] {
        must_badc(
            &dir,
            &[
                "-q",
                "--target=wasm32",
                "-c",
                &format!("{name}.c"),
                "-o",
                &format!("{name}.o"),
            ],
        );
    }

    // Build archives with both `badc --ar rcs` and `badc --ar --target=wasm32 -o`.
    must_badc(
        &dir,
        &["--ar", "rcs", "libmath.a", "add.o", "mul.o", "unused.o"],
    );
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--ar",
            "-o",
            "libga.a",
            grp_a_c.to_str().unwrap(),
        ],
    );
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--ar",
            "-o",
            "libgb.a",
            grp_b_c.to_str().unwrap(),
        ],
    );

    // Link with `-L . -lmath` and cyclic `-Wl,--start-group,-lgb,-lga,--end-group`.
    // `unused.o` references `never_defined`, so succeeding proves lazy pulling skipped it.
    let out_wasm = dir.join("ar_app.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            main_c.to_str().unwrap(),
            "-L",
            dir.to_str().unwrap(),
            "-lmath",
            "-Wl,--start-group,-lgb,-lga,--end-group",
            "-o",
            out_wasm.to_str().unwrap(),
        ],
    );
    if common::requires("node", common::node_runs()) {
        // my_add(10, 12)=22; grp_a(3)=grp_b(2)+2=(grp_a(1)+4)+2=((grp_b(0)+2)+4)+2=3+8=11 -> 33
        assert_eq!(node_exec_i32(&out_wasm, "main"), 33);
    }

    // `--whole-archive` forces `unused.o` in, and without section GC its
    // reference to `never_defined` is fatal, as wasm-ld's is.
    let fail = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--no-gc-sections",
            main_c.to_str().unwrap(),
            "-Wl,--whole-archive",
            dir.join("libmath.a").to_str().unwrap(),
            "-Wl,--no-whole-archive",
            "-L",
            dir.to_str().unwrap(),
            "-Wl,--start-group,-lgb,-lga,--end-group",
            "-o",
            dir.join("fail.wasm").to_str().unwrap(),
        ],
    );
    assert!(!fail.status.success());
    assert!(
        String::from_utf8_lossy(&fail.stderr).contains("never_defined"),
        "expected undefined symbol error for never_defined, got: {}",
        String::from_utf8_lossy(&fail.stderr)
    );
}

#[test]
fn weak_override_weak_undef_duplicate_and_undefined_errors() {
    let dir = tempdir("weak-strong");
    let weak_tu = write_src(
        &dir,
        "weak.c",
        r#"
        __attribute__((weak)) int over_fn(void) { return 1; }
        __attribute__((weak)) int over_data = 5;
        __attribute__((weak)) extern int missing_fn(void);
        __attribute__((weak)) extern int missing_data;

        int *ptr_over_data = &over_data;
        int (*ptr_missing_fn)(void) = missing_fn;
        int *ptr_missing_data = &missing_data;

        int run_from_weak_tu(void) {
            int fn_null = (missing_fn == 0 && ptr_missing_fn == 0) ? 1 : 0;
            int data_null = (&missing_data == 0 && ptr_missing_data == 0) ? 1 : 0;
            return over_fn() * 10 + over_data + *ptr_over_data + fn_null * 100 + data_null * 1000;
        }
        "#,
    );
    let strong_tu = write_src(
        &dir,
        "strong.c",
        r#"
        extern int run_from_weak_tu(void);
        int over_fn(void) { return 7; }
        int over_data = 20;
        int main(void) { return run_from_weak_tu(); }
        "#,
    );
    let out_wasm = dir.join("weak.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            weak_tu.to_str().unwrap(),
            strong_tu.to_str().unwrap(),
            "-o",
            out_wasm.to_str().unwrap(),
        ],
    );
    if common::requires("node", common::node_runs()) {
        // over_fn()=7 -> 70; over_data=20; *ptr_over_data=20; fn_null=100; data_null=1000 -> 1210
        assert_eq!(node_exec_i32(&out_wasm, "main"), 1210);
    }

    // Duplicate strong symbol must fail cleanly.
    let dup1 = write_src(
        &dir,
        "d1.c",
        "int collide(void) { return 1; }\nint main(void) { return collide(); }\n",
    );
    let dup2 = write_src(&dir, "d2.c", "int collide(void) { return 2; }\n");
    let dup_out = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            dup1.to_str().unwrap(),
            dup2.to_str().unwrap(),
            "-o",
            dir.join("dup.wasm").to_str().unwrap(),
        ],
    );
    assert!(!dup_out.status.success());
    let dup_err = String::from_utf8_lossy(&dup_out.stderr);
    assert!(
        dup_err.contains("duplicate symbol") && dup_err.contains("collide"),
        "expected duplicate symbol diagnostic: {dup_err}"
    );

    // Unresolved strong symbol must fail cleanly.
    let undef = write_src(
        &dir,
        "undef.c",
        "extern int nope(void);\nint main(void) { return nope(); }\n",
    );
    let undef_out = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            undef.to_str().unwrap(),
            "-o",
            dir.join("undef.wasm").to_str().unwrap(),
        ],
    );
    assert!(!undef_out.status.success());
    let undef_err = String::from_utf8_lossy(&undef_out.stderr);
    assert!(
        undef_err.contains("undefined symbol") && undef_err.contains("nope"),
        "expected undefined symbol diagnostic: {undef_err}"
    );
}

#[test]
fn cross_tu_ctors_priority_order() {
    let dir = tempdir("ctors");
    let c1 = write_src(
        &dir,
        "c1.c",
        r#"
        int log_val = 0;
        __attribute__((constructor(200))) static void init_200(void) { log_val = log_val * 10 + 3; }
        __attribute__((constructor)) static void init_def_1(void) { log_val = log_val * 10 + 4; }
        int main(void) { return log_val; }
        "#,
    );
    let c2 = write_src(
        &dir,
        "c2.c",
        r#"
        extern int log_val;
        __attribute__((constructor(101))) static void init_101(void) { log_val = log_val * 10 + 1; }
        __attribute__((constructor(150))) static void init_150(void) { log_val = log_val * 10 + 2; }
        __attribute__((constructor)) static void init_def_2(void) { log_val = log_val * 10 + 5; }
        "#,
    );
    let out_wasm = dir.join("ctors.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            c1.to_str().unwrap(),
            c2.to_str().unwrap(),
            "-o",
            out_wasm.to_str().unwrap(),
        ],
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    assert_eq!(node_exec_i32(&out_wasm, "main"), 12345);
}

/// The link collects unreached functions and data segments by default,
/// as wasm-ld does, and keeps them under `--no-gc-sections`.
#[test]
fn a_link_collects_unreached_code_and_data_unless_told_not_to() {
    let dir = tempdir("gc");
    let dead_c = write_src(
        &dir,
        "dead.c",
        r#"
        unsigned char dead_blob[8192] = { [0 ... 8191] = 1 };
        int dead_fn(int i) { return dead_blob[i & 8191] + 99; }
        "#,
    );
    let main_c = write_src(&dir, "main.c", "int main(void) { return 42; }\n");
    let link = |name: &str, flags: &[&str]| {
        let out = dir.join(name);
        let mut args = vec!["-q", "--target=wasm32"];
        args.extend_from_slice(flags);
        args.extend([
            main_c.to_str().unwrap(),
            dead_c.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
        ]);
        must_badc(&dir, &args);
        let size = std::fs::metadata(&out).unwrap().len();
        (out, size)
    };
    let (default, sz_default) = link("default.wasm", &[]);
    let (gc, sz_gc) = link("gc.wasm", &["--gc-sections"]);
    let (no_gc, sz_no_gc) = link("no_gc.wasm", &["--no-gc-sections"]);
    let (wl_no_gc, sz_wl_no_gc) = link("wl_no_gc.wasm", &["-Wl,--no-gc-sections"]);
    assert_eq!(sz_default, sz_gc, "the default is --gc-sections");
    assert_eq!(sz_no_gc, sz_wl_no_gc);
    assert!(
        sz_no_gc > sz_gc + 4096,
        "--no-gc-sections keeps the 8 KiB segment (no_gc={sz_no_gc}, gc={sz_gc})"
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    for out in [&default, &gc, &no_gc, &wl_no_gc] {
        assert_eq!(node_exec_i32(out, "main"), 42, "{}", out.display());
    }
}

#[test]
fn on_demand_compiler_rt_in_multi_tu_link() {
    let dir = tempdir("rt");
    let math_c = write_src(
        &dir,
        "math.c",
        r#"
        long double add_ld(long double a, long double b) { return a + b; }
        __int128 div_128(__int128 a, __int128 b) { return a / b; }
        "#,
    );
    let main_c = write_src(
        &dir,
        "main.c",
        r#"
        extern long double add_ld(long double, long double);
        extern __int128 div_128(__int128, __int128);
        int main(void) {
            __int128 big = ((__int128)1 << 70) + 12345;
            __int128 q = div_128(big, (__int128)1 << 64);
            long double s = add_ld(12.5L, 29.5L);
            return (int)q + (int)s;
        }
        "#,
    );
    let out_wasm = dir.join("rt.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            main_c.to_str().unwrap(),
            math_c.to_str().unwrap(),
            "-o",
            out_wasm.to_str().unwrap(),
        ],
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    // q = 64, s = 42 -> 106
    assert_eq!(node_exec_i32(&out_wasm, "main"), 106);
}

#[test]
fn cli_flags_exports_memory_stack_and_default_path() {
    let dir = tempdir("flags");
    // 1. Default output path is `<stem>.wasm` and NOT executable on Unix.
    let def_c = write_src(&dir, "hello.c", "int main(void) { return 7; }\n");
    must_badc(&dir, &["-q", "--target=wasm32", def_c.to_str().unwrap()]);
    let def_wasm = dir.join("hello.wasm");
    assert!(def_wasm.is_file(), "default output must be hello.wasm");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&def_wasm).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0, ".wasm output must not have +x bits");
    }
    let engine = common::requires("node", common::node_runs());
    if engine {
        assert_eq!(node_exec_i32(&def_wasm, "main"), 7);
    }

    // 2. `--export`, `--no-entry`, `--export-all`, visibility("hidden"), export_name.
    let lib_c = write_src(
        &dir,
        "lib.c",
        r#"
        int main(void) { return 1; }
        int pub_fn(int x) { return x + 10; }
        __attribute__((visibility("hidden"))) int hid_fn(int x) { return x + 20; }
        __attribute__((export_name("custom_api"))) int raw_api(int x) { return x * 2; }
        "#,
    );
    let reactor = dir.join("reactor.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--no-entry",
            "--export=pub_fn",
            lib_c.to_str().unwrap(),
            "-o",
            reactor.to_str().unwrap(),
        ],
    );
    let check_reactor = r#"
        const fs = require('fs');
        const inst = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(process.argv[1])), {});
        const keys = Object.keys(inst.exports);
        if (keys.includes('main')) throw new Error('main must not be exported under --no-entry');
        if (keys.includes('hid_fn')) throw new Error('hid_fn must not be exported');
        console.log([inst.exports.pub_fn(5), inst.exports.custom_api(9)].join(','));
    "#;
    if engine {
        assert_eq!(run_node(check_reactor, &reactor), "15,18");
    }

    let exp_all = dir.join("exp_all.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--export-all",
            lib_c.to_str().unwrap(),
            "-o",
            exp_all.to_str().unwrap(),
        ],
    );
    let check_all = r#"
        const fs = require('fs');
        const inst = new WebAssembly.Instance(new WebAssembly.Module(fs.readFileSync(process.argv[1])), {});
        const keys = Object.keys(inst.exports);
        if (!keys.includes('pub_fn') || !keys.includes('main')) throw new Error('missing default export');
        if (keys.includes('hid_fn')) throw new Error('hidden symbol must not be exported by --export-all');
        console.log('ok');
    "#;
    if engine {
        assert_eq!(run_node(check_all, &exp_all), "ok");
    }

    // 3. `--import-memory`, `--initial-memory`, `--max-memory`, and `--stack-size`
    // or `-Wl,-z,stack-size=`.
    let mem_c = write_src(
        &dir,
        "mem.c",
        "int data_cell = 55;\nint main(void) { return data_cell; }\n",
    );
    let imp_mem = dir.join("imp_mem.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--import-memory",
            "--initial-memory=262144",
            "--max-memory=524288",
            "-Wl,-z,stack-size=131072",
            mem_c.to_str().unwrap(),
            "-o",
            imp_mem.to_str().unwrap(),
        ],
    );
    let check_imp_mem = r#"
        const fs = require('fs');
        const mod = new WebAssembly.Module(fs.readFileSync(process.argv[1]));
        const imps = WebAssembly.Module.imports(mod);
        if (!imps.some(i => i.module === 'env' && i.name === 'memory' && i.kind === 'memory')) {
            throw new Error('expected env.memory import');
        }
        const memory = new WebAssembly.Memory({ initial: 4, maximum: 8 });
        const inst = new WebAssembly.Instance(mod, { env: { memory } });
        if (inst.exports.memory) throw new Error('memory must not be exported when imported');
        const hb = inst.exports.__heap_base.value >>> 0;
        if (hb >= 262144) throw new Error('expected smaller stack_size heap_base, got ' + hb);
        console.log(inst.exports.main());
    "#;
    if engine {
        assert_eq!(run_node(check_imp_mem, &imp_mem), "55");
    }

    // 4. `--allow-undefined` turns unresolved C externs into `env.*` host imports.
    let host_c = write_src(
        &dir,
        "host.c",
        "extern int host_mul(int, int);\nint main(void) { return host_mul(6, 7); }\n",
    );
    let host_wasm = dir.join("host.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--allow-undefined",
            host_c.to_str().unwrap(),
            "-o",
            host_wasm.to_str().unwrap(),
        ],
    );
    let check_host = r#"
        const fs = require('fs');
        const mod = new WebAssembly.Module(fs.readFileSync(process.argv[1]));
        const inst = new WebAssembly.Instance(mod, { env: { host_mul: (a, b) => (a | 0) * (b | 0) } });
        console.log(inst.exports.main());
    "#;
    if engine {
        assert_eq!(run_node(check_host, &host_wasm), "42");
    }

    // 5. Invalid memory alignment & initial > max are rejected cleanly.
    let bad_align = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--initial-memory=1000",
            mem_c.to_str().unwrap(),
            "-o",
            dir.join("bad1.wasm").to_str().unwrap(),
        ],
    );
    assert!(!bad_align.status.success());

    let bad_order = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--initial-memory=262144",
            "--max-memory=131072",
            mem_c.to_str().unwrap(),
            "-o",
            dir.join("bad2.wasm").to_str().unwrap(),
        ],
    );
    assert!(!bad_order.status.success());

    // 6. Native ELF object rejected cleanly on Wasm link.
    let elf_o = dir.join("elf.o");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=linux-x64",
            "-c",
            def_c.to_str().unwrap(),
            "-o",
            elf_o.to_str().unwrap(),
        ],
    );
    let bad_fmt = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            elf_o.to_str().unwrap(),
            "-o",
            dir.join("bad3.wasm").to_str().unwrap(),
        ],
    );
    assert!(!bad_fmt.status.success());
    assert!(
        String::from_utf8_lossy(&bad_fmt.stderr).contains("ELF"),
        "expected ELF format mismatch error: {}",
        String::from_utf8_lossy(&bad_fmt.stderr)
    );
}

#[test]
fn clang_wasm32_object_interop() {
    // Check whether a host `clang` supports `--target=wasm32 -c`.
    let dir = tempdir("clang-interop");
    let clang_src = write_src(
        &dir,
        "clang_helper.c",
        r#"
        extern int badc_cb(int x);
        extern int badc_global;

        int clang_data = 100;
        int clang_bss;
        static int local_scale(int x) { return x * 2; }
        int (*clang_fp)(int) = local_scale;

        int clang_compute(int x) {
            clang_bss += x;
            return clang_data + clang_bss + badc_global + clang_fp(x) + badc_cb(x + 1);
        }
        "#,
    );
    let clang_o = dir.join("clang_helper.o");
    let clang_probe = Command::new("clang")
        .args([
            "--target=wasm32",
            "-O1",
            "-c",
            clang_src.to_str().unwrap(),
            "-o",
            clang_o.to_str().unwrap(),
        ])
        .output();
    let built = clang_probe.is_ok_and(|out| out.status.success());
    if !common::requires("clang --target=wasm32", built) {
        return;
    }

    let badc_src = write_src(
        &dir,
        "badc_main.c",
        r#"
        extern int clang_compute(int x);
        extern int clang_data;

        int badc_global = 30;
        int badc_cb(int x) { return x * 5; }

        int main(void) {
            int a = clang_compute(4);
            // clang_data=100, clang_bss=4, badc_global=30, clang_fp(4)=8, badc_cb(5)=25 -> 167
            clang_data += 10;
            int b = clang_compute(3);
            // clang_data=110, clang_bss=7, badc_global=30, clang_fp(3)=6, badc_cb(4)=20 -> 173
            return a + b;
        }
        "#,
    );
    let badc_o = dir.join("badc_main.o");
    let linked = dir.join("interop.wasm");

    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "-O",
            "-c",
            badc_src.to_str().unwrap(),
            "-o",
            badc_o.to_str().unwrap(),
        ],
    );
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            badc_o.to_str().unwrap(),
            clang_o.to_str().unwrap(),
            "-o",
            linked.to_str().unwrap(),
        ],
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    assert_eq!(node_exec_i32(&linked, "main"), 340);
}

#[test]
fn weak_undefined_calls_conflicting_imports_data_entries_and_malformed_objects() {
    let dir = tempdir("adv");

    // 1. A direct conditional call to an undefined weak function, a function alias,
    // and an empty __wasm_call_ctors.
    let a = write_src(
        &dir,
        "a.c",
        r#"
        __attribute__((weak)) extern int maybe_hook(int x);
        extern int aliased_add(int x);
        extern void __wasm_call_ctors(void);
        int main(void) {
            __wasm_call_ctors();
            int r = aliased_add(10);
            if (maybe_hook) {
                r += maybe_hook(5);
            }
            return r;
        }
        "#,
    );
    let b = write_src(
        &dir,
        "b.c",
        r#"
        int real_add(int x) { return x + 32; }
        int aliased_add(int x) __attribute__((alias("real_add")));
        "#,
    );
    let out1 = dir.join("adv1.wasm");
    must_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            a.to_str().unwrap(),
            b.to_str().unwrap(),
            "-o",
            out1.to_str().unwrap(),
        ],
    );
    if common::requires("node", common::node_runs()) {
        assert_eq!(node_exec_i32(&out1, "main"), 42);
    }

    // 2. Conflicting host import signatures across TUs must fail cleanly.
    let m1 = write_src(
        &dir,
        "m1.c",
        r#"
        __attribute__((import_module("h"), import_name("f"))) extern int hf(int);
        extern int m2(void);
        int main(void) { return hf(1) + m2(); }
        "#,
    );
    let m2 = write_src(
        &dir,
        "m2.c",
        r#"
        __attribute__((import_module("h"), import_name("f"))) extern int hf(int, int);
        int m2(void) { return hf(1, 2); }
        "#,
    );
    let mismatch = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            m1.to_str().unwrap(),
            m2.to_str().unwrap(),
            "-o",
            dir.join("mismatch.wasm").to_str().unwrap(),
        ],
    );
    assert!(!mismatch.status.success());
    assert!(
        String::from_utf8_lossy(&mismatch.stderr).contains("conflicting WebAssembly import"),
        "expected conflicting import diagnostic: {}",
        String::from_utf8_lossy(&mismatch.stderr)
    );

    // 3. `--entry` naming a data symbol must fail cleanly.
    let data_only = write_src(&dir, "data_only.c", "int not_a_func = 9;\n");
    let bad_entry = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm32",
            "--entry=not_a_func",
            data_only.to_str().unwrap(),
            "-o",
            dir.join("bad_entry.wasm").to_str().unwrap(),
        ],
    );
    assert!(!bad_entry.status.success());
    assert!(
        String::from_utf8_lossy(&bad_entry.stderr).contains("not a function"),
        "expected data-entry diagnostic: {}",
        String::from_utf8_lossy(&bad_entry.stderr)
    );

    // 4. Malformed / truncated / count-overflow Wasm objects must return Err without panic or OOM.
    let bogus_cases: &[&[u8]] = &[
        b"",
        b"\x00asm",
        b"\x00asm\x01\x00\x00\x00", // valid module without linking section
        // Type section claiming count = 0x0FFFFFFF inside a 5-byte section
        b"\x00asm\x01\x00\x00\x00\x01\x05\xff\xff\xff\x7f\x60",
        // Overlong u32 LEB128 overflow
        b"\x00asm\x01\x00\x00\x00\x01\x06\x80\x80\x80\x80\x10\x00",
        // Truncated custom linking section (declares 10 bytes, provides 9)
        b"\x00asm\x01\x00\x00\x00\x00\x0a\x07linking\x02",
        // Truncated WASM_SYMBOL_TABLE subsection inside linking v2
        b"\x00asm\x01\x00\x00\x00\x00\x0c\x07linking\x02\x08\x05\x01",
    ];
    for (i, blob) in bogus_cases.iter().enumerate() {
        assert!(
            badc::parse_wasm_object(blob, &format!("bogus_{i}.o")).is_err(),
            "bogus case {i} must fail parse cleanly"
        );
    }
}

/// The functions of `callee.c` that `caller.c` calls with another signature: the name, the
/// signature of the definition, and that of the call.
const MISMATCHES: [(&str, &str, &str); 8] = [
    ("other_type", "(i32) -> i32", "(f64) -> f64"),
    ("too_few", "(i32, i32) -> i32", "(i32) -> i32"),
    ("too_many", "(i32) -> i32", "(i32, i32) -> i32"),
    ("longer", "(i32) -> i32", "(i64) -> i64"),
    ("single", "(f64) -> f64", "(f32) -> f32"),
    ("no_result", "(i32) -> void", "(i32) -> i32"),
    ("a_result", "(i32) -> i32", "(i32) -> void"),
    ("replaced", "(f64, i32) -> f64", "(i32) -> i32"),
];

fn write_mismatches(dir: &Path) {
    write_src(
        dir,
        "callee.c",
        "int same(int a) { return a + 1; }\n\
         int other_type(int x) { return 2 * x; }\n\
         int too_few(int a, int b) { return a + b; }\n\
         int too_many(int a) { return a; }\n\
         int longer(int a) { return a; }\n\
         double single(double a) { return a; }\n\
         void no_result(int a) { (void)a; }\n\
         int a_result(int a) { return a; }\n\
         int by_pointer(int a) { return a; }\n\
         double replaced(double a, int b) { return a * b; }\n",
    );
    write_src(
        dir,
        "caller.c",
        "int same(int), too_few(int), too_many(int, int), no_result(int), by_pointer(int, int);\n\
         double other_type(double); long long longer(long long); float single(float);\n\
         void a_result(int);\n\
         __attribute__((weak, noinline)) int replaced(int a) { return a + 1; }\n\
         int (*volatile pointer)(int, int) = by_pointer;\n\
         int (*volatile taken)(int) = (int (*)(int))other_type;\n\
         int call_same(void) { return same(4) + same(5); }\n\
         int call_other_type(void) { return (int)other_type(21); }\n\
         int call_too_few(void) { return too_few(1); }\n\
         int call_too_many(void) { return too_many(1, 2); }\n\
         int call_longer(void) { return (int)longer(-5); }\n\
         int call_single(void) { return (int)single(5); }\n\
         int call_no_result(void) { return no_result(1); }\n\
         int call_a_result(void) { a_result(1); return 1; }\n\
         int call_replaced(void) { return replaced(1); }\n\
         int call_by_pointer(void) { return pointer(1, 2); }\n\
         int call_taken(void) { return taken(21); }\n",
    );
}

/// A direct call has the signature that its unit declares. Where the definition has another one
/// (C17 6.5.2.2p9 leaves the call undefined), WebAssembly has no way to make it: the linker warns
/// and has the call trap, as lld does, for units compiled in the same command, objects, and members
/// of archives alike. A function pointer reaches the definition, whose signature the engine checks.
#[test]
fn a_call_with_another_signature_than_the_definition_warns_and_traps() {
    let dir = tempdir("signatures");
    write_mismatches(&dir);
    let base = ["--target=wasm32", "--no-entry", "--export-all"];
    for opt in ["-O0", "-O"] {
        must_badc(&dir, &["-q", "--target=wasm32", opt, "-c", "callee.c"]);
        must_badc(&dir, &["-q", "--target=wasm32", opt, "-c", "caller.c"]);
        must_badc(&dir, &["-q", "--ar", "callee.o", "-o", "libcallee.a"]);
        let inputs: [(&[&str], &str); 3] = [
            (&["caller.c", "callee.c"], "caller.c"),
            (&["callee.o", "caller.o"], "caller.o"),
            (&["caller.o", "libcallee.a"], "caller.o"),
        ];
        for (inputs, caller) in inputs {
            let out = dir.join("mismatches.wasm");
            let link = |flags: &[&str]| {
                let _ = std::fs::remove_file(&out);
                let output = ["-o", "mismatches.wasm"];
                run_badc(&dir, &[&base[..], &[opt], flags, inputs, &output].concat())
            };
            let linked = link(&[]);
            let err = String::from_utf8_lossy(&linked.stderr).into_owned();
            assert!(linked.status.success(), "{inputs:?}: {err}");
            let callee = if caller.ends_with(".c") {
                "callee.c"
            } else if inputs.contains(&"libcallee.a") {
                "libcallee.a(callee.o)"
            } else {
                "callee.o"
            };
            for (name, own, call) in MISMATCHES {
                let text = format!(
                    "warning: function signature mismatch: `{name}` is `{own}` in `{callee}`, \
                     and `{caller}` calls it as `{call}`; the call traps"
                );
                assert_eq!(err.matches(&text).count(), 1, "{inputs:?}: {text}\n{err}");
            }
            let reported = err.matches("function signature mismatch").count();
            assert_eq!(reported, MISMATCHES.len(), "{inputs:?}: {err}");

            if common::requires("node", common::node_runs()) {
                let script = r#"
                    const bytes = require('fs').readFileSync(process.argv[1]);
                    const { exports } = new WebAssembly.Instance(new WebAssembly.Module(bytes), {});
                    const outcome = (name) => {
                        try { return exports[name](); } catch (e) { return e.message; }
                    };
                    const calls = Object.keys(exports).filter((name) => name.startsWith('call_'));
                    console.log(calls.map((name) => `${name}: ${outcome(name)}`).sort().join('\n'));
                "#;
                let ran = run_node(script, &out);
                let outcomes: std::collections::BTreeMap<&str, &str> =
                    ran.lines().filter_map(|l| l.split_once(": ")).collect();
                assert_eq!(outcomes["call_same"], "11", "{inputs:?}: {ran}");
                assert_eq!(outcomes["call_taken"], "42", "{inputs:?}: {ran}");
                assert!(outcomes["call_by_pointer"].contains("signature mismatch"));
                for (name, ..) in MISMATCHES {
                    let got = outcomes[format!("call_{name}").as_str()];
                    assert_eq!(got, "unreachable", "{inputs:?}: {name}");
                }
            }

            for flag in ["-w", "-Wno-signature-mismatch"] {
                let quiet = link(&[flag]);
                assert!(quiet.status.success() && common::signatures_match(&quiet));
            }
            let failed = link(&["-Wl,--fatal-warnings"]);
            let err = String::from_utf8_lossy(&failed.stderr);
            assert!(
                !failed.status.success() && err.contains("error: function signature mismatch"),
                "{inputs:?}: {err}"
            );
            assert!(!out.exists(), "{inputs:?}: a failed link writes no module");
        }
    }
}

/// A call without a prototype passes promoted arguments (C17 6.5.2.2p6), and an old-style
/// definition takes them (6.9.1p10): what is declared `float`, `char`, or `short` has the
/// signature of a `double` or an `int` on both sides.
#[test]
fn calls_without_a_prototype_match_old_style_definitions() {
    let dir = tempdir("old-style");
    write_src(
        &dir,
        "calls.c",
        "double sum(); float twice(); int narrow(); long long wide(); char ret_char();\n\
         struct pair { int a, b; }; struct one { float f; };\n\
         int by_value(); double one(); struct one make_one(); int no_params(); int untyped();\n\
         int main(void) {\n\
             float v = 1.5f; char c = 3; short s = -4; unsigned char u = 200;\n\
             struct pair p; struct one o; p.a = 5; p.b = 6; o.f = 2.5f;\n\
             if (sum(v, c) != 4.5 || twice(v) != 3 || narrow(c, s, u) != 199) return 1;\n\
             if (wide(7LL, c) != 73 || ret_char(300) != 44 || by_value(p, c) != 59) return 2;\n\
             if (one(o, v) != 4 || make_one(v).f != 4.5) return 3;\n\
             return no_params() + untyped(8) == 18 ? 0 : 4;\n\
         }\n",
    );
    write_src(
        &dir,
        "old.c",
        "struct pair { int a, b; }; struct one { float f; };\n\
         double sum(x, c) float x; char c; { return x + c; }\n\
         float twice(x) float x; { return x * 2; }\n\
         int narrow(c, s, u) char c; short s; unsigned char u; { return c + s + u; }\n\
         long long wide(l, c) long long l; char c; { return l * 10 + c; }\n\
         char ret_char(x) int x; { return (char)x; }\n\
         int by_value(p, c) struct pair p; char c; { return p.a * 10 + p.b + c; }\n\
         double one(o, x) struct one o; float x; { return o.f + x; }\n\
         struct one make_one(x) float x; { struct one o; o.f = x * 3; return o; }\n\
         int no_params() { return 9; }\n\
         untyped(x) { return x + 1; }\n",
    );
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            let args = [
                "-q",
                "-std=gnu89",
                target,
                opt,
                "calls.c",
                "old.c",
                "-o",
                "old.wasm",
            ];
            must_badc(&dir, &args);
            let wasm = dir.join("old.wasm");
            if common::engine_runs(&wasm) {
                let script = "const { WASI } = require('node:wasi');\n\
                    const bytes = require('fs').readFileSync(process.argv[1]);\n\
                    const wasi = new WASI({ version: 'preview1', returnOnExit: true });\n\
                    const module = new WebAssembly.Module(bytes);\n\
                    const imports = { wasi_snapshot_preview1: wasi.wasiImport };\n\
                    console.log(wasi.start(new WebAssembly.Instance(module, imports)));";
                assert_eq!(run_node(script, &wasm).trim(), "0", "{target} {opt}");
            }
        }
    }
}

/// The linker's own `__wasm_call_ctors` has a signature as well.
#[test]
fn a_call_of_the_constructors_with_another_signature_traps() {
    let dir = tempdir("ctors-signature");
    write_src(
        &dir,
        "a.c",
        "int __wasm_call_ctors(int); int main(void) { return __wasm_call_ctors(1); }\n",
    );
    let out = run_badc(&dir, &["-q", "--target=wasm32", "a.c", "-o", "a.wasm"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success()
            && err.contains("`__wasm_call_ctors` is `() -> void` in `<linker>`, and `a.c` calls it as `(i32) -> i32`"),
        "{err}"
    );
    if common::requires("node", common::node_runs()) {
        node_validate_only(&dir.join("a.wasm"));
    }
}
