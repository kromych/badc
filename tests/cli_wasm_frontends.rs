//! End-to-end WebAssembly (`wasm32`, `wasm32-wasi`, `wasm64`, `wasm64-wasi`)
//! compilation, linking, and C interop tests for the non-C frontends,
//! validated and executed under Node.js (`WebAssembly.Instance` and
//! `node:wasi`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn tempdir(name: &str) -> TempDir {
    TempDir::new(&format!("badc-wasm-fe-{name}"))
}

fn write_src(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("create parent dir");
    }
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

struct NodeOut {
    exit: i32,
    stdout: String,
    stderr: String,
}

fn run_wasi(
    wasm_path: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    preopens: &[(&str, &Path)],
) -> NodeOut {
    let args_json = {
        let mut s = String::from("[");
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{a:?}"));
        }
        s.push(']');
        s
    };
    let env_json = {
        let mut s = String::from("{");
        for (i, (k, v)) in env.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{k:?}:{v:?}"));
        }
        s.push('}');
        s
    };
    let preopens_json = {
        let mut s = String::from("{");
        for (i, (k, p)) in preopens.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let ps = p.to_string_lossy();
            s.push_str(&format!("{k:?}:{ps:?}"));
        }
        s.push('}');
        s
    };
    let script = format!(
        r#"
        const fs = require('node:fs');
        const {{ WASI }} = require('node:wasi');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) {{
            new WebAssembly.Module(bytes);
            process.exit(2);
        }}
        const mod = new WebAssembly.Module(bytes);
        const wasi = new WASI({{
            version: 'preview1',
            returnOnExit: true,
            args: {args_json},
            env: {env_json},
            preopens: {preopens_json},
        }});
        const inst = new WebAssembly.Instance(mod, wasi.getImportObject());
        const rc = wasi.start(inst);
        process.exit(rc & 0xff);
        "#
    );
    let output = Command::new("node")
        .arg("--no-warnings")
        .arg("-e")
        .arg(&script)
        .arg(wasm_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run node WASI");
    NodeOut {
        exit: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn run_node_js(wasm_path: &Path, js_body: &str) -> NodeOut {
    run_module(wasm_path, js_body, false)
}

fn run_module(wasm_path: &Path, js_body: &str, wasi: bool) -> NodeOut {
    let script = format!(
        r#"
        const fs = require('node:fs');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) {{
            new WebAssembly.Module(bytes);
            process.exit(2);
        }}
        const mod = new WebAssembly.Module(bytes);
        const wasi = {wasi} ? new (require('node:wasi').WASI)({{ version: 'preview1', returnOnExit: true }}) : null;
        const inst = new WebAssembly.Instance(mod, wasi ? wasi.getImportObject() : {{}});
        if (wasi) {{
            wasi.initialize(inst);
        }} else if (typeof inst.exports.__wasm_call_ctors === 'function') {{
            inst.exports.__wasm_call_ctors();
        }}
        {js_body}
        "#
    );
    let output = Command::new("node")
        .arg("--no-warnings")
        .arg("-e")
        .arg(&script)
        .arg(wasm_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run node freestanding");
    NodeOut {
        exit: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

#[test]
fn hare_wasm_freestanding_wasi_and_c_interop() {
    let dir = tempdir("hare");

    write_src(
        &dir,
        "free.ha",
        r#"
type pair = struct { a: int, b: int };
type box = struct { x: int };

export @symbol("rt.abort_fixed") fn _abort(p: *str, l: u64, c: u64, r: u64) void = {
    _ = p; _ = l; _ = c; _ = r;
};

fn sum_slice(xs: []int) int = {
    let total = 0;
    for (let i = 0z; i < len(xs); i += 1z) {
        total += xs[i];
    };
    return total;
};

export @symbol("h_entry") fn entry(k: int) int = {
    let arr: [3]int = [k, k + 1, k + 2];
    let p = pair { a = 10, b = 20 };
    let b = box { x = 5 };
    return sum_slice(arr[..]) + p.a + p.b + b.x + (size(size): int);
};
"#,
    );
    must_badc(
        &dir,
        &["--hare", "-c", "--target=wasm32", "free.ha", "-o", "free.o"],
    );
    must_badc(
        &dir,
        &["--target=wasm32", "--no-entry", "free.o", "-o", "free.wasm"],
    );
    if common::requires("node", common::node_runs()) {
        let free_out = run_node_js(
            &dir.join("free.wasm"),
            "console.log(inst.exports.h_entry(2));",
        );
        assert_eq!(free_out.exit, 0, "stderr: {}", free_out.stderr);
        // sum([2,3,4])=9 + 10 + 20 + 5 + size(size)=4 => 48
        assert_eq!(free_out.stdout.trim(), "48");
    }

    write_src(
        &dir,
        "c_side.c",
        r#"
#include <stdio.h>
#include <stddef.h>

typedef struct { int v; } Single;
typedef struct { int a; int b; } Pair;

extern int hare_combine(Single s, Pair p, int *out_ptr);
extern size_t hare_size_of_size(void);

int c_scale(Single s, Pair p, int factor) {
    return (s.v + p.a + p.b) * factor;
}

int c_driver(void) {
    Single s = { 7 };
    Pair p = { 3, 5 };
    int out = 0;
    int r = hare_combine(s, p, &out);
    printf("hare=%d out=%d sz=%zu\n", r, out, hare_size_of_size());
    return (r == 45 && out == 15 && hare_size_of_size() == sizeof(size_t)) ? 0 : 1;
}
"#,
    );
    write_src(
        &dir,
        "h_side.ha",
        r#"
export type single = struct { v: int };
export type pair = struct { a: int, b: int };

@symbol("c_scale") fn c_scale(s: single, p: pair, factor: int) int;
@symbol("c_driver") fn c_driver() int;
@symbol("exit") fn c_exit(code: int) never;

export @symbol("rt.abort_fixed") fn _abort(p: *str, l: u64, c: u64, r: u64) void = {
    _ = p; _ = l; _ = c; _ = r;
    c_exit(99);
};

let init_ran: int = 0;

@init fn setup() void = {
    init_ran = 1;
};

export @symbol("hare_size_of_size") fn hare_size_of_size() size = size(size);

export @symbol("hare_combine") fn hare_combine(s: single, p: pair, out_ptr: *int) int = {
    *out_ptr = s.v + p.a + p.b;
    return c_scale(s, p, 3);
};

export fn main() void = {
    assert(init_ran == 1);
    const rc = c_driver();
    c_exit(rc);
};
"#,
    );

    for (tgt, want_sz) in [("wasm32-wasi", 4usize), ("wasm64-wasi", 8usize)] {
        for opt in [false, true] {
            let tag = format!("{tgt}-{}", if opt { "O" } else { "O0" });
            let c_obj = format!("c_{tag}.o");
            let h_obj = format!("h_{tag}.o");
            let out_wasm = format!("hare_{tag}.wasm");
            let mut c_args = vec![
                "-c",
                "--verify-ssa",
                "--target",
                tgt,
                "c_side.c",
                "-o",
                &c_obj,
            ];
            let mut h_args = vec![
                "--hare",
                "-c",
                "--verify-ssa",
                "--target",
                tgt,
                "h_side.ha",
                "-o",
                &h_obj,
            ];
            if opt {
                c_args.push("-O");
                h_args.push("-O");
            }
            must_badc(&dir, &c_args);
            must_badc(&dir, &h_args);
            must_badc(&dir, &["--target", tgt, &h_obj, &c_obj, "-o", &out_wasm]);
            if common::engine_runs(&dir.join(&out_wasm)) {
                let run = run_wasi(&dir.join(&out_wasm), &["hare_app"], &[], &[]);
                assert_eq!(run.exit, 0, "{tag} stderr: {}", run.stderr);
                assert_eq!(
                    run.stdout.trim(),
                    format!("hare=45 out=15 sz={want_sz}"),
                    "{tag} stdout mismatch"
                );
            }
        }
    }

    // Direct `badc --hare --target=wasm32-wasi` executable build.
    write_src(
        &dir,
        "direct.ha",
        r#"
@symbol("puts") fn puts(s: *const u8) int;
@symbol("exit") fn c_exit(code: int) never;

export fn main() void = {
    const msg: [3]u8 = ['o', 'k', 0u8];
    _ = puts(&msg[0]);
    c_exit(if ((size(uintptr): int) == 4) 0 else 1);
};
"#,
    );
    must_badc(
        &dir,
        &[
            "--hare",
            "--target=wasm32-wasi",
            "-O",
            "direct.ha",
            "-o",
            "direct.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let direct_run = run_wasi(&dir.join("direct.wasm"), &["direct"], &[], &[]);
        assert_eq!(direct_run.exit, 0, "stderr: {}", direct_run.stderr);
        assert_eq!(direct_run.stdout.trim(), "ok");
    }
}

/// The Hare driver passes link options and `-Wl,` / `-Xlinker` groups to the
/// link it runs: `--allow-undefined` makes an undefined function an `env`
/// import, as the C driver does.
#[test]
fn hare_driver_passes_link_options_to_the_wasm_link() {
    let dir = tempdir("hare-link-options");
    write_src(
        &dir,
        "imp.ha",
        "@symbol(\"host_add\") fn host_add(a: int, b: int) int;\n\
         export @symbol(\"call_host\") fn call_host(x: int) int = host_add(x, 1);\n",
    );
    let base = ["--hare", "--target=wasm32", "imp.ha", "-o", "imp.wasm"];
    let out = run_badc(&dir, &[&base[..], &["-Wl,--no-entry"]].concat());
    assert!(!out.status.success(), "the undefined host function links");
    let groups: [&[&str]; 3] = [
        &["-Wl,--no-entry,--allow-undefined"],
        &["-Xlinker", "--no-entry", "-Xlinker", "--allow-undefined"],
        &["--no-entry", "--allow-undefined"],
    ];
    for opts in groups {
        must_badc(&dir, &[&base[..], opts].concat());
        let wasm = std::fs::read(dir.join("imp.wasm")).expect("read imp.wasm");
        let import = b"\x03env\x08host_add";
        assert!(
            wasm.windows(import.len()).any(|w| w == import),
            "{opts:?}: no env.host_add import"
        );
    }
}

/// Arrays in the variadic part of a C call pass the address of their first
/// element under WASI as on the native targets:
/// `cli_modula2/variadic_arrays/VArr.mod`.
#[test]
fn modula2_wasm_arrays_in_a_c_variadic_part_pass_their_address() {
    let dir = tempdir("m2-variadic-arrays");
    let src = |name: &str, body: &str| write_src(&dir, name, body);
    src("CV.def", include_str!("cli_modula2/variadic_arrays/CV.def"));
    src(
        "VArr.mod",
        include_str!("cli_modula2/variadic_arrays/VArr.mod"),
    );
    src("cv.c", include_str!("cli_modula2/variadic_arrays/cv.c"));
    let want = include_str!("cli_modula2/variadic_arrays/VArr.out").replace("\r\n", "\n");
    for opt in ["-O0", "-O"] {
        must_badc(
            &dir,
            &[
                "--target=wasm32-wasi",
                opt,
                "CV.def",
                "VArr.mod",
                "cv.c",
                "-o",
                "varr.wasm",
            ],
        );
        if common::requires("node", common::node_runs()) {
            let run = run_wasi(&dir.join("varr.wasm"), &["varr"], &[], &[]);
            assert_eq!((run.exit, run.stdout), (0, want.clone()), "{opt}");
        }
    }
}

/// Each kind of constant in the variadic part of a C call takes the width of
/// its type in a 4-byte slot as in an 8-byte one:
/// `cli_modula2/variadic_constants/VConst.mod`.
#[test]
fn modula2_wasm_constants_in_a_c_variadic_part_pass_as_their_type() {
    let dir = tempdir("m2-variadic-constants");
    let src = |name: &str, body: &str| write_src(&dir, name, body);
    src(
        "CP.def",
        include_str!("cli_modula2/variadic_constants/CP.def"),
    );
    src(
        "VConst.mod",
        include_str!("cli_modula2/variadic_constants/VConst.mod"),
    );
    let want = include_str!("cli_modula2/variadic_constants/VConst.out").replace("\r\n", "\n");
    for opt in ["-O0", "-O"] {
        must_badc(
            &dir,
            &[
                "--target=wasm32-wasi",
                "--m2-dialect=gm2-pim",
                opt,
                "CP.def",
                "VConst.mod",
                "-o",
                "vconst.wasm",
            ],
        );
        if common::requires("node", common::node_runs()) {
            let run = run_wasi(&dir.join("vconst.wasm"), &["vconst"], &[], &[]);
            assert_eq!((run.exit, run.stdout), (0, want.clone()), "{opt}");
        }
    }
}

/// gm2's `<* bytealignment (n) *>` lays out and aligns in linear memory as
/// on x86-64 Linux, for both address sizes.
#[test]
fn modula2_wasm_byte_alignment_lays_out_as_gm2_does() {
    let dir = tempdir("m2-byte-alignment");
    let src = |name: &str, body: &str| write_src(&dir, name, body);
    src(
        "lay.def",
        include_str!("cli_modula2/byte_alignment/lay.def"),
    );
    src(
        "Align.mod",
        include_str!("cli_modula2/byte_alignment/Align.mod"),
    );
    src("lay.c", include_str!("cli_modula2/byte_alignment/lay.c"));
    let want = include_str!("cli_modula2/byte_alignment/Align.out").replace("\r\n", "\n");
    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            let out = format!("align-{tgt}{opt}.wasm");
            let args = [
                "--target",
                tgt,
                opt,
                "lay.def",
                "Align.mod",
                "lay.c",
                "-o",
                &out,
            ];
            must_badc(&dir, &args);
            if common::engine_runs(&dir.join(&out)) {
                let run = run_wasi(&dir.join(&out), &["align"], &[], &[]);
                assert_eq!((run.exit, run.stdout), (0, want.clone()), "{tgt} {opt}");
            }
        }
    }
}

#[test]
fn modula2_wasm_freestanding_wasi_and_c_interop() {
    let dir = tempdir("m2");

    write_src(
        &dir,
        "FreeMod.def",
        r#"
DEFINITION MODULE FreeMod;
PROCEDURE Compute(x: INTEGER): INTEGER;
END FreeMod.
"#,
    );
    write_src(
        &dir,
        "FreeMod.mod",
        r#"
IMPLEMENTATION MODULE FreeMod;
FROM SYSTEM IMPORT ADDRESS;
PROCEDURE Compute(x: INTEGER): INTEGER;
BEGIN
  RETURN x * 3 + VAL(INTEGER, SIZE(ADDRESS))
END Compute;
END FreeMod.
"#,
    );
    must_badc(
        &dir,
        &["-c", "--target=wasm32", "FreeMod.mod", "-o", "FreeMod.o"],
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "--no-entry",
            "FreeMod.o",
            "-o",
            "FreeMod.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let free_out = run_node_js(
            &dir.join("FreeMod.wasm"),
            "console.log(inst.exports.FreeMod__Compute(10));",
        );
        assert_eq!(free_out.exit, 0, "stderr: {}", free_out.stderr);
        assert_eq!(free_out.stdout.trim(), "34");
    }

    write_src(
        &dir,
        "CBridge.def",
        r#"
<*+ CSTDLIB *>
<*+ M2EXTENSIONS *>
DEFINITION MODULE [2] CBridge;
FROM SYSTEM IMPORT int;

TYPE
  Single = RECORD v: int END;
  Pair = RECORD a, b: int END;

PROCEDURE c_pair_sum(VAR s: Single; VAR p: Pair; VAR out_val: int): int;
END CBridge.
"#,
    );
    write_src(
        &dir,
        "c_m2.c",
        r#"
typedef struct { int v; } Single;
typedef struct { int a; int b; } Pair;

extern int M2Export__DoubleIt(int x);

int c_pair_sum(const Single *s, const Pair *p, int *out_val) {
    *out_val = M2Export__DoubleIt(p->a + p->b);
    return s->v + p->a + p->b;
}
"#,
    );
    write_src(
        &dir,
        "M2Export.def",
        r#"
DEFINITION MODULE M2Export;
PROCEDURE DoubleIt(x: INTEGER): INTEGER;
END M2Export.
"#,
    );
    write_src(
        &dir,
        "M2Export.mod",
        r#"
IMPLEMENTATION MODULE M2Export;
PROCEDURE DoubleIt(x: INTEGER): INTEGER;
BEGIN
  RETURN x * 2
END DoubleIt;
END M2Export.
"#,
    );
    write_src(
        &dir,
        "M2App.mod",
        r#"
MODULE M2App;
IMPORT CBridge, M2Export, ProgramArgs, LongMath, Storage, TextIO, STextIO, SWholeIO;
FROM SYSTEM IMPORT ADDRESS;

VAR
  s: CBridge.Single;
  p: CBridge.Pair;
  outVal, total, rootInt: INTEGER;
  argBuf: ARRAY [0..63] OF CHAR;
  heapPtr: POINTER TO INTEGER;
BEGIN
  s.v := 7;
  p.a := 10;
  p.b := 5;
  total := CBridge.c_pair_sum(s, p, outVal);
  rootInt := TRUNC(LongMath.sqrt(81.0));
  Storage.ALLOCATE(heapPtr, SIZE(INTEGER));
  heapPtr^ := total + outVal + rootInt;
  STextIO.WriteString("m2=");
  SWholeIO.WriteInt(heapPtr^, 1);
  STextIO.WriteString(" ptr=");
  SWholeIO.WriteInt(VAL(INTEGER, SIZE(ADDRESS)), 1);
  STextIO.WriteString(" argc=");
  SWholeIO.WriteInt(ProgramArgs.ArgCount(), 1);
  IF ProgramArgs.IsArgPresent() THEN
    TextIO.ReadRestLine(ProgramArgs.ArgChan(), argBuf);
    STextIO.WriteString(" arg1=");
    STextIO.WriteString(argBuf);
  END;
  STextIO.WriteLn;
  Storage.DEALLOCATE(heapPtr, SIZE(INTEGER));
  IF (total = 22) AND (outVal = 30) AND (rootInt = 9) THEN
    HALT(0)
  ELSE
    HALT(1)
  END
END M2App.
"#,
    );

    for (tgt, want_ptr) in [("wasm32-wasi", 4), ("wasm64-wasi", 8)] {
        for opt in [false, true] {
            let tag = format!("{tgt}-{}", if opt { "O" } else { "O0" });
            let c_o = format!("cm2_{tag}.o");
            let out_wasm = format!("m2_{tag}.wasm");
            let mut c_args = vec!["-c", "--verify-ssa", "--target", tgt, "c_m2.c", "-o", &c_o];
            let mut m2_args = vec![
                "--target",
                tgt,
                "--verify-ssa",
                "M2App.mod",
                "M2Export.mod",
                &c_o,
                "-o",
                &out_wasm,
            ];
            if opt {
                c_args.push("-O");
                m2_args.push("-O");
            }
            must_badc(&dir, &c_args);
            must_badc(&dir, &m2_args);
            if common::engine_runs(&dir.join(&out_wasm)) {
                let run = run_wasi(&dir.join(&out_wasm), &["m2app", "hello", "world"], &[], &[]);
                assert_eq!(run.exit, 0, "{tag} stderr: {}", run.stderr);
                assert_eq!(
                    run.stdout.trim(),
                    format!("m2=61 ptr={want_ptr} argc=3 arg1=hello"),
                    "{tag} stdout mismatch"
                );
            }
        }
    }
}

#[test]
fn c3_wasm_freestanding_wasi_and_c_interop() {
    let dir = tempdir("c3");

    write_src(
        &dir,
        "free.c3",
        r#"
module free_mod;

faultdef NEGATIVE;

fn int? safe_double(int x) {
    if (x < 0) return NEGATIVE?;
    return x * 2;
}

fn int c3_free_entry(int x) @export("c3_free_entry") {
    int a = safe_double(x) ?? 0;
    int b = safe_double(-1) ?? 7;
    int[] arr = { 1, 2, 3 };
    int sum = 0;
    foreach (v : arr) sum += v;
    return a + b + sum + (int)usz::size + (int)any::size;
}
"#,
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "--freestanding",
            "--no-entry",
            "free.c3",
            "-o",
            "free.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let free_out = run_node_js(
            &dir.join("free.wasm"),
            "console.log(inst.exports.c3_free_entry(10));",
        );
        assert_eq!(free_out.exit, 0, "stderr: {}", free_out.stderr);
        // 20 + 7 + 6 + usz(4) + any(8) = 45
        assert_eq!(free_out.stdout.trim(), "45");
    }

    write_src(
        &dir,
        "c_c3.c",
        r#"
#include <stdint.h>

typedef struct { int v; } Single;
typedef struct { int a; int b; } Pair;

extern Pair c3_make_pair(Single s, Pair p);
extern __int128 c3_add128(__int128 a, __int128 b);

Pair c_roundtrip(Single s, Pair p, long k) {
    Pair r = c3_make_pair(s, p);
    r.a += (int)k;
    r.b += (int)(sizeof(long));
    return r;
}

long long c_sum128_low(long long lo, long long hi) {
    __int128 x = ((__int128)hi << 64) | (unsigned long long)lo;
    __int128 y = c3_add128(x, (__int128)5);
    return (long long)y;
}
"#,
    );
    write_src(
        &dir,
        "app.c3",
        r#"
module app;
import std::io;
import std::core::env;
import libc;

struct Single { int v; }
struct Pair { int a; int b; }

extern fn Pair c_roundtrip(Single s, Pair p, CLong k);
extern fn long c_sum128_low(long lo, long hi);

fn Pair c3_make_pair(Single s, Pair p) @export("c3_make_pair") {
    return { p.a + s.v, p.b * 2 };
}

fn int128 c3_add128(int128 a, int128 b) @export("c3_add128") {
    return a + b;
}

fn int main(String[] args) {
    Pair r = c_roundtrip({ 3 }, { 10, 4 }, (CLong)2);
    long v128 = c_sum128_low(37, 0);
    int* hp = (int*)libc::malloc(int::size);
    *hp = r.a + r.b;
    int heap_val = *hp;
    libc::free(hp);
    io::printfn(
        "c3=%d,%d sum=%d v128=%d ptr=%d long=%d wasi=%d argc=%d arg1=%s",
        r.a,
        r.b,
        heap_val,
        v128,
        (int)void*::size,
        (int)CLong::size,
        env::WASI ? 1 : 0,
        (int)args.len,
        args.len > 1 ? args[1] : ""
    );
    return (r.a == 15 && v128 == 42 && env::WASI && args.len == 2) ? 0 : 1;
}
"#,
    );

    for (tgt, want_w) in [("wasm32-wasi", 4), ("wasm64-wasi", 8)] {
        for opt in [false, true] {
            let tag = format!("{tgt}-{}", if opt { "O" } else { "O0" });
            let c_o = format!("cc3_{tag}.o");
            let out_wasm = format!("c3_{tag}.wasm");
            let mut c_args = vec!["-c", "--verify-ssa", "--target", tgt, "c_c3.c", "-o", &c_o];
            let mut c3_args = vec![
                "--target",
                tgt,
                "--verify-ssa",
                "app.c3",
                &c_o,
                "-o",
                &out_wasm,
            ];
            if opt {
                c_args.push("-O");
                c3_args.push("-O");
            }
            must_badc(&dir, &c_args);
            must_badc(&dir, &c3_args);
            if common::engine_runs(&dir.join(&out_wasm)) {
                let run = run_wasi(&dir.join(&out_wasm), &["c3app", "wasm_ok"], &[], &[]);
                assert_eq!(run.exit, 0, "{tag} stderr: {}", run.stderr);
                let want_rb = 8 + want_w;
                assert_eq!(
                    run.stdout.trim(),
                    format!(
                        "c3=15,{want_rb} sum={} v128=42 ptr={want_w} long={want_w} wasi=1 argc=2 arg1=wasm_ok",
                        15 + want_rb
                    ),
                    "{tag} stdout mismatch"
                );
            }
        }
    }
}

/// A required indirect tail call uses the proposal even at -O0. Without
/// the proposal an ordinary call would grow the WebAssembly call stack.
#[test]
fn zig_wasm_required_tail_calls() {
    let dir = tempdir("zig-tail");
    write_src(
        &dir,
        "tail.zig",
        r#"
const Pair = struct { x: u32, y: u32 };
var next: *const fn (u32, Pair) u32 = down;
fn step(n: u32, p: Pair) u32 {
    return @call(.always_tail, next, .{ n, p });
}
fn down(n: u32, p: Pair) u32 {
    if (n == 0) return p.x + 2 * p.y;
    return @call(.always_tail, step, .{ n - 1, Pair{ .x = p.y, .y = p.x } });
}
export fn check(n: u32) u32 { return down(n, .{ .x = 12, .y = 15 }); }
"#,
    );
    for target in ["wasm32", "wasm64"] {
        let mut args = vec!["--target", target, "--no-entry", "--verify-ssa", "tail.zig"];
        let fail = run_badc(&dir, &args);
        let stderr = String::from_utf8_lossy(&fail.stderr);
        assert!(
            !fail.status.success() && stderr.contains("-mtail-call"),
            "{target}: {stderr}"
        );
        args.push("-mtail-call");
        let mut wat = args.clone();
        wat.extend(["-S", "-o", "tail.wat"]);
        must_badc(&dir, &wat);
        let listing = std::fs::read_to_string(dir.join("tail.wat")).unwrap();
        assert!(
            listing.contains("return_call_indirect") && listing.contains("return_call "),
            "{target}: {listing}"
        );
        args.extend(["-O", "-o", "tail.wasm"]);
        must_badc(&dir, &args);
        if common::engine_runs(&dir.join("tail.wasm")) {
            let run = run_node_js(
                &dir.join("tail.wasm"),
                "console.log(inst.exports.check(1000000));",
            );
            assert_eq!(run.exit, 0, "{target}: {}", run.stderr);
            assert_eq!(run.stdout.trim(), "42");
        }
    }
}

/// Both products round to 1 before subtraction if multiplication and
/// addition are emitted separately. Supply the operands from the host
/// so the frontend cannot fold them.
#[test]
fn zig_wasm_mul_add_rounds_only_once() {
    let dir = tempdir("zig-fma");
    write_src(
        &dir,
        "fma.zig",
        r#"
export fn fused32(x: f32, y: f32, z: f32) f32 {
    return @mulAdd(f32, x, y, z);
}
export fn fused64(x: f64, y: f64, z: f64) f64 {
    return @mulAdd(f64, x, y, z);
}
export fn half(x: u16, y: u16, z: u16) u16 {
    return @bitCast(@mulAdd(f16, @bitCast(x), @bitCast(y), @bitCast(z)));
}
export fn vector(x: f32, y: f32, z: f32) f32 {
    const V = @Vector(2, f32);
    return @mulAdd(V, V{1, x}, V{1, y}, V{1, z})[1];
}
"#,
    );
    for target in ["wasm32", "wasm64", "wasm32-wasi", "wasm64-wasi"] {
        for level in ["-O0", "-O"] {
            let output = format!("fma-{target}{level}.wasm");
            must_badc(
                &dir,
                &[
                    "--target",
                    target,
                    "--no-entry",
                    level,
                    "--verify-ssa",
                    "fma.zig",
                    "-o",
                    &output,
                ],
            );
            let path = dir.join(&output);
            if common::engine_runs(&path) {
                let run = run_module(
                    &path,
                    r#"
const {fused32, fused64, vector, half} = inst.exports;
if (half(0x3c10, 0x3c20, 1) !== 0x3c31) throw Error("double-rounded an f16 midpoint");
for (const f of [fused32, vector]) {
    if (f(1 + 2**-13, 1 - 2**-13, -1) !== -(2**-26)) throw Error("lost f32 residual");
    if (f(1.000244140625, 1.000244140625, 2**-60) !== 1 + 4097 * 2**-23)
        throw Error("double-rounded a result just above an f32 midpoint");
}
if (fused64(1 + 2**-27, 1 - 2**-27, -1) !== -(2**-54)) throw Error("lost f64 residual");
"#,
                    target.ends_with("-wasi"),
                );
                assert_eq!(run.exit, 0, "{output}: {}", run.stderr);
            }
        }
    }
}

/// `@wasmMemorySize` gives the memory's size in 64 KiB pages, and
/// `@wasmMemoryGrow` the size before it grows, or -1 when it cannot.
#[test]
fn zig_wasm_memory_size_and_grow() {
    let dir = tempdir("zig-memory");
    write_src(
        &dir,
        "mem.zig",
        r#"
pub fn main() u8 {
    const pages = @wasmMemorySize(0);
    if (pages == 0) return 1;
    const prev = @wasmMemoryGrow(0, 1);
    if (prev < 0 or @as(usize, @intCast(prev)) != pages) return 2;
    if (@wasmMemorySize(0) != pages + 1) return 3;
    if (@TypeOf(@wasmMemorySize(0)) != usize or @TypeOf(@wasmMemoryGrow(0, 1)) != isize) return 4;
    if (@wasmMemoryGrow(0, ~@as(usize, 0) >> 1) != -1) return 5;
    if (@wasmMemorySize(0) != pages + 1) return 6;
    return 0;
}
"#,
    );
    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        for opt in [&[][..], &["-O", "--verify-ssa"][..]] {
            let out = format!("mem_{tgt}_{}.wasm", opt.len());
            let mut args = vec!["--target", tgt];
            args.extend(opt);
            args.extend(["mem.zig", "-o", &out]);
            must_badc(&dir, &args);
            if common::engine_runs(&dir.join(&out)) {
                let run = run_wasi(&dir.join(&out), &["mem"], &[], &[]);
                assert_eq!(run.exit, 0, "{tgt} {opt:?} stderr: {}", run.stderr);
            }
        }
    }
}

/// `Io.random` asks the WASI runtime. A module without a system has no random
/// bytes, which is an error where a program asks for them.
#[test]
#[cfg(feature = "zig")]
fn zig_wasi_random_bytes_are_those_of_the_runtime() {
    let dir = tempdir("zig-random");
    write_src(&dir, "random.zig", include_str!("cli_zig/random_bytes.zig"));
    let mut seen = std::collections::HashSet::new();
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        let args = [
            target,
            "-O",
            "--verify-ssa",
            "random.zig",
            "-o",
            "random.wasm",
        ];
        must_badc(&dir, &args);
        if common::engine_runs(&dir.join("random.wasm")) {
            let out = run_wasi(&dir.join("random.wasm"), &["random"], &[], &[]);
            assert_eq!((out.exit, &*out.stderr), (0, ""), "{target}");
            assert_eq!(out.stdout.lines().count(), 3, "{target}: {}", out.stdout);
            for line in out.stdout.lines() {
                assert!(seen.insert(line.to_string()), "{target}: {line} again");
            }
        }
    }
    let fail = run_badc(&dir, &["--target=wasm32", "random.zig", "-o", "none.wasm"]);
    let text = String::from_utf8_lossy(&fail.stderr);
    let want = "random.zig:18:9: error: this target has no system that gives random bytes";
    assert!(!fail.status.success() && text.contains(want), "{text}");
}

/// The clocks of `std.Io` are those of the WASI runtime. A module without a system has none.
#[test]
#[cfg(feature = "zig")]
fn zig_wasi_clocks_are_those_of_the_runtime() {
    let dir = tempdir("zig-clocks");
    write_src(&dir, "clocks.zig", include_str!("cli_zig/clocks.zig"));
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        let args = [
            target,
            "-O",
            "--verify-ssa",
            "clocks.zig",
            "-o",
            "clocks.wasm",
        ];
        must_badc(&dir, &args);
        if common::engine_runs(&dir.join("clocks.wasm")) {
            let out = run_wasi(&dir.join("clocks.wasm"), &["clocks"], &[], &[]);
            assert_eq!((out.exit, &*out.stderr), (0, ""), "{target}");
            common::check_zig_clocks(target, &out.stdout);
        }
    }
    let fail = run_badc(&dir, &["--target=wasm32", "clocks.zig", "-o", "none.wasm"]);
    let text = String::from_utf8_lossy(&fail.stderr);
    let want = "clocks.zig:24:9: error: this target has no system that gives the time";
    assert!(!fail.status.success() && text.contains(want), "{text}");
}

/// `std.process.Init` has the arguments, the environment, and the names of the
/// directories that a WASI runtime gives, and `main` ends the module with what
/// it returns.
#[test]
#[cfg(feature = "zig")]
fn zig_wasi_main_receives_the_state_of_the_process() {
    let dir = tempdir("zig-init");
    write_src(&dir, "init.zig", include_str!("cli_zig/process_init.zig"));
    write_src(
        &dir,
        "preopens.zig",
        r#"const std = @import("std");
pub fn main(init: std.process.Init) !void {
    for (init.preopens.map.keys(), 0..) |name, i| std.log.info("{d}: {s}", .{ i, name });
    return error.Done;
}
"#,
    );
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        for level in ["-O0", "-O"] {
            must_badc(
                &dir,
                &[target, level, "--verify-ssa", "init.zig", "-o", "init.wasm"],
            );
            if !common::engine_runs(&dir.join("init.wasm")) {
                continue;
            }
            let args = ["init", "a", "b c", "", "gr\u{fc}n"];
            let envs = [
                ("GREETING", "hello there"),
                ("EMPTY", ""),
                ("UNICODE", "\u{fc}"),
            ];
            let out = run_wasi(&dir.join("init.wasm"), &args, &envs, &[]);
            let want = "Hello, World!\n1: 'a' 1\n2: 'b c' 3\n3: '' 0\n4: 'gr\u{fc}n' 5\n\
                 true 9 false\nGREETING [hello there]\nEMPTY []\nUNICODE [\u{fc}]\n\
                 ABSENT [(none)]\ntrue false false\ngetAlloc [hello there]\n\
                 EnvironmentVariableMissing\n1 changed true false\na=a c=c d=d 3\n4950 499500\n";
            assert_eq!(out.stdout, want, "{target} {level}: {}", out.stderr);
            assert_eq!((out.exit, &*out.stderr), (5, ""), "{target} {level}");

            must_badc(
                &dir,
                &[target, level, "preopens.zig", "-o", "preopens.wasm"],
            );
            let dirs = [("/data", &*dir as &Path)];
            let out = run_wasi(&dir.join("preopens.wasm"), &["preopens"], &[], &dirs);
            let want = "info: 0: stdin\ninfo: 1: stdout\ninfo: 2: stderr\ninfo: 3: /data\n\
                 error: Done\n";
            assert_eq!((out.exit, &*out.stderr), (1, want), "{target} {level}");
        }
    }
}

#[test]
fn zig_wasm_freestanding_wasi_tests_and_c_interop() {
    let dir = tempdir("zig");

    write_src(
        &dir,
        "free.zig",
        r#"
const builtin = @import("builtin");

const Tag = union(enum) {
    num: i32,
    pair: struct { a: i32, b: i32 },
};

fn sumSlice(xs: []const i32) i32 {
    var acc: i32 = 0;
    for (xs) |v| acc += v;
    return acc;
}

export fn z_free_entry(k: i32) i32 {
    const arr = [_]i32{ k, k + 1, k + 2 };
    const t: Tag = .{ .pair = .{ .a = 4, .b = 6 } };
    const tv: i32 = switch (t) {
        .num => |n| n,
        .pair => |p| p.a + p.b,
    };
    const fma: f64 = @mulAdd(f64, 2.0, 3.0, 4.0);
    const ra: usize = @returnAddress();
    const fa_ok: i32 = if (@frameAddress() != 0) 0 else 100;
    const arch_ok: i32 = if (builtin.cpu.arch == .wasm32) 1 else 0;
    const sizes: i32 = @intCast(@sizeOf(usize) + @sizeOf(*u8) + @sizeOf([]const u8));
    return sumSlice(&arr) + tv + @as(i32, @intFromFloat(fma)) + arch_ok + sizes + fa_ok + @as(i32, @intCast(ra));
}
"#,
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "--no-entry",
            "free.zig",
            "-o",
            "free.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let free_out = run_node_js(
            &dir.join("free.wasm"),
            "console.log(inst.exports.z_free_entry(3));",
        );
        assert_eq!(free_out.exit, 0, "stderr: {}", free_out.stderr);
        // sum([3,4,5])=12 + 10 + 10 + 1 + (4+4+8=16) + 0 = 49, with a nonzero frame address
        assert_eq!(free_out.stdout.trim(), "49");
    }

    write_src(
        &dir,
        "c_zig.c",
        r#"
typedef struct { int v; } Single;
typedef struct { int a; int b; } Pair;

extern Pair zig_make_pair(Single s, Pair p);
extern __int128 zig_add128(__int128 a, __int128 b);

Pair c_zig_roundtrip(Single s, Pair p, long k) {
    Pair r = zig_make_pair(s, p);
    r.a += (int)k;
    r.b += (int)sizeof(long);
    return r;
}

long long c_zig_add128(long long a, long long b) {
    return (long long)zig_add128((__int128)a, (__int128)b);
}
"#,
    );
    write_src(
        &dir,
        "app.zig",
        r#"
const std = @import("std");
const builtin = @import("builtin");

const Single = extern struct { v: i32 };
const Pair = extern struct { a: i32, b: i32 };

extern fn c_zig_roundtrip(s: Single, p: Pair, k: c_long) Pair;
extern fn c_zig_add128(a: i64, b: i64) i64;
extern fn puts(s: [*:0]const u8) c_int;

export fn zig_make_pair(s: Single, p: Pair) Pair {
    return .{ .a = p.a + s.v, .b = p.b * 3 };
}

export fn zig_add128(a: i128, b: i128) i128 {
    return a + b;
}

pub fn main() !void {
    const r = c_zig_roundtrip(.{ .v = 5 }, .{ .a = 7, .b = 4 }, 3);
    const s128 = c_zig_add128(20, 22);
    const f128_a: f128 = 1.5;
    const f128_b: f128 = 2.5;
    const fsum: i32 = @intFromFloat(f128_a + f128_b);
    var buf: [128]u8 = undefined;
    const msg = try std.fmt.bufPrintZ(
        &buf,
        "zig={d},{d} s128={d} f128={d} ptr={d} long={d} wasi={d}",
        .{
            r.a,
            r.b,
            s128,
            fsum,
            @sizeOf(usize),
            @sizeOf(c_long),
            @as(u8, if (builtin.os.tag == .wasi) 1 else 0),
        },
    );
    _ = puts(msg.ptr);
}
"#,
    );

    for (tgt, want_w) in [("wasm32-wasi", 4), ("wasm64-wasi", 8)] {
        for opt in [false, true] {
            let tag = format!("{tgt}-{}", if opt { "O" } else { "O0" });
            let c_o = format!("czig_{tag}.o");
            let out_wasm = format!("zig_{tag}.wasm");
            let mut c_args = vec!["-c", "--verify-ssa", "--target", tgt, "c_zig.c", "-o", &c_o];
            let mut z_args = vec![
                "--target",
                tgt,
                "--verify-ssa",
                "app.zig",
                &c_o,
                "-o",
                &out_wasm,
            ];
            if opt {
                c_args.push("-O");
                z_args.push("-O");
            }
            must_badc(&dir, &c_args);
            must_badc(&dir, &z_args);
            if common::engine_runs(&dir.join(&out_wasm)) {
                let run = run_wasi(&dir.join(&out_wasm), &["zigapp"], &[], &[]);
                assert_eq!(run.exit, 0, "{tag} stderr: {}", run.stderr);
                assert_eq!(
                    run.stdout.trim(),
                    format!(
                        "zig=15,{} s128=42 f128=4 ptr={want_w} long={want_w} wasi=1",
                        12 + want_w
                    ),
                    "{tag} stdout mismatch"
                );
            }
        }
    }

    // Zig `--zig-test` runner compiled to `wasm32-wasi` and executed under Node WASI.
    write_src(
        &dir,
        "unit.zig",
        r#"
const std = @import("std");
test "math" {
    try std.testing.expectEqual(@as(i32, 42), 20 + 22);
}
test "pointer width" {
    try std.testing.expectEqual(@as(usize, 4), @sizeOf(usize));
}
"#,
    );
    must_badc(
        &dir,
        &[
            "--zig-test",
            "--target=wasm32-wasi",
            "unit.zig",
            "-o",
            "unit_test.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let test_run = run_wasi(&dir.join("unit_test.wasm"), &["unit_test"], &[], &[]);
        assert_eq!(test_run.exit, 0, "zig test stderr: {}", test_run.stderr);
        assert!(
            test_run.stdout.contains("2/2 passed"),
            "expected zig test pass summary, got: {}",
            test_run.stdout
        );
    }
}

/// A crate without `std`: the names of its imports and exports, 4-byte pointers, trait objects,
/// memory of its own, and a trap at a panic.
#[test]
fn rust_wasm_freestanding_module() {
    let dir = tempdir("rust-free");
    write_src(&dir, "free.rs", include_str!("cli_wasm_frontends/free.rs"));
    for opt in ["-O0", "-O"] {
        let base = ["--target=wasm32", "--no-entry", "--verify-ssa", opt];
        must_badc(&dir, &[&base[..], &["free.rs", "-o", "free.wasm"]].concat());
        if !common::requires("node", common::node_runs()) {
            return;
        }
        let run = run_node_raw(
            &dir.join("free.wasm"),
            r#"
            let out = [], memory;
            const text = (at, n) => Buffer.from(memory.buffer, at, n).toString();
            const { exports } = new WebAssembly.Instance(mod, {
                host: { log: (at, n) => out.push(text(at, n)), twice: (n) => 2n * n },
            });
            memory = exports.memory;
            const before = exports.pages();
            out.push(exports.areas(3), exports.list(2000), exports.element(2));
            out.push(exports.pages() > before);
            try { exports.element(3); } catch (e) { out.push(e.constructor.name); }
            console.log(out.join('; '));
            "#,
        );
        assert_eq!(run.exit, 0, "{opt}: {}", run.stderr);
        let panic =
            "panicked at free.rs:N:M:\nindex out of bounds: the len is 3 but the index is 3";
        let found = run.stdout.trim();
        let (head, place) = found.split_once("free.rs:").expect("a panic");
        let place = place.split_once('\n').expect("a message").1;
        assert_eq!(
            format!("{head}free.rs:N:M:\n{place}"),
            format!("square=9; rect=7.5; 16.5; 3998000; 30; true; {panic}; RuntimeError"),
            "{opt}"
        );
    }
}

/// `std` on WASI Preview 1: arguments, variables, streams, files, times, and random numbers.
/// Threads and processes are `Unsupported`, and a panic ends the program behind its message.
#[test]
fn rust_wasm_std_on_wasi() {
    let dir = tempdir("rust-hosted");
    let hosted = include_str!("cli_wasm_frontends/hosted.rs");
    write_src(&dir, "hosted.rs", hosted);
    let expect = hosted
        .lines()
        .position(|l| l.contains("none.expect"))
        .expect("a panic")
        + 1;
    for opt in ["-O0", "-O"] {
        let args = [
            "--target=wasm32-wasi",
            "--verify-ssa",
            opt,
            "hosted.rs",
            "-o",
            "h.wasm",
        ];
        must_badc(&dir, &args);
        if !common::requires("node", common::node_runs()) {
            return;
        }
        // Node lists no directories on Windows.
        let listed = if cfg!(windows) { "skip" } else { "list" };
        for last in [None, Some("the end")] {
            let data = TempDir::new("badc-wasm-fe-data");
            let args: Vec<&str> = ["hosted", listed].into_iter().chain(last).collect();
            let env = [("GREETING", "hello")];
            let run = run_wasi(&dir.join("h.wasm"), &args, &env, &[("/data", &data)]);
            let want = format!(
                "{:?} Ok(\"hello\")\nwasm32  32\nOk(0) \"\"\n{}\ntrue\n81 100\ntrue\ntrue\ntrue\n2\n",
                &args[1..],
                if cfg!(windows) {
                    "not listed"
                } else {
                    "[\"moved.txt\"]"
                },
            );
            assert_eq!(run.stdout, want, "{opt}: {}", run.stderr);
            let stderr = match last {
                None => "ends\n".to_string(),
                Some(m) => {
                    format!("ends\n\nthread 'main' (1) panicked at hosted.rs:{expect}:14:\n{m}\n")
                }
            };
            assert_eq!(
                (run.exit, run.stderr),
                (if last.is_some() { 134 } else { 7 }, stderr)
            );
        }
    }
}

/// The C calling convention of WebAssembly in both directions, and the tests of a crate.
#[test]
fn rust_wasm_c_interop_and_tests() {
    let dir = tempdir("rust-calls");
    write_src(&dir, "calls.c", include_str!("cli_wasm_frontends/calls.c"));
    write_src(
        &dir,
        "calls.rs",
        include_str!("cli_wasm_frontends/calls.rs"),
    );
    write_src(
        &dir,
        "unit.rs",
        "#[test]\nfn width() { assert_eq!(usize::BITS, 32); }\n\
         #[test]\n#[should_panic]\nfn panics() { panic!(); }\n",
    );
    for (target, long) in [("wasm32-wasi", 4), ("wasm64-wasi", 8)] {
        let target = format!("--target={target}");
        for opt in ["-O0", "-O"] {
            must_badc(&dir, &[&target, opt, "-c", "calls.c", "-o", "c.o"]);
            must_badc(
                &dir,
                &[
                    &target,
                    opt,
                    "--verify-ssa",
                    "calls.rs",
                    "c.o",
                    "-o",
                    "calls.wasm",
                ],
            );
            if common::engine_runs(&dir.join("calls.wasm")) {
                let run = run_wasi(&dir.join("calls.wasm"), &["calls"], &[], &[]);
                let want = format!(
                    "15,{} {} -8,126 3.5 -9 [255, 2, 251] 28:7 2.50 word -5 1099511627776 {}\n",
                    12 + long,
                    i64::MAX,
                    2 * long
                );
                assert_eq!(
                    (run.exit, run.stdout),
                    (0, want),
                    "{target} {opt}: {}",
                    run.stderr
                );
            }
        }
    }
    let test = [
        "--rust-test",
        "--target=wasm32-wasi",
        "unit.rs",
        "-o",
        "unit.wasm",
    ];
    must_badc(&dir, &test);
    if common::requires("node", common::node_runs()) {
        let run = run_wasi(&dir.join("unit.wasm"), &["unit"], &[], &[]);
        assert_eq!(run.exit, 0, "{}", run.stderr);
        assert!(
            run.stdout.contains("ok. 1 passed; 0 failed; 1 ignored"),
            "{}",
            run.stdout
        );
    }
    write_src(&dir, "u.rs", "fn main() {}\n");
    let out = run_badc(
        &dir,
        &["--target=wasm32-wasi", "--rust-panic=unwind", "u.rs"],
    );
    let message = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && message.contains("unwind"),
        "{message}"
    );
}

#[test]
fn fortran_wasm_freestanding_wasi_io_and_c_interop() {
    let dir = tempdir("fortran");

    write_src(
        &dir,
        "free.f90",
        r#"
integer(c_int) function f_add_free(a, b) bind(c, name='f_add_free')
  use iso_c_binding, only: c_int, c_long, c_size_t
  implicit none
  integer(c_int), value :: a, b
  f_add_free = a + b + int(c_long, c_int) + int(c_size_t, c_int)
end function f_add_free
"#,
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "--no-entry",
            "free.f90",
            "-o",
            "free.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let free_out = run_node_js(
            &dir.join("free.wasm"),
            "console.log(inst.exports.f_add_free(10, 20));",
        );
        assert_eq!(free_out.exit, 0, "stderr: {}", free_out.stderr);
        // 10 + 20 + c_long(4) + c_size_t(4) = 38
        assert_eq!(free_out.stdout.trim(), "38");
    }

    write_src(
        &dir,
        "c_f90.c",
        r#"
#include <stddef.h>

typedef struct {
    int *ptr;
    int tag;
} CBox;

typedef struct {
    double re;
    double im;
} Complex8;

extern int f_use_box(CBox *box);
extern Complex8 f_make_cplx(double re, double im);

int c_check_fortran(int *val_ptr, int tag) {
    CBox b = { val_ptr, tag };
    int r = f_use_box(&b);
    Complex8 z = f_make_cplx(3.0, 4.0);
    return r + (int)z.re + (int)z.im;
}
"#,
    );
    write_src(
        &dir,
        "app.f90",
        r#"
module f_interop
  use iso_c_binding
  implicit none
  type, bind(c) :: c_box
    type(c_ptr) :: ptr
    integer(c_int) :: tag
  end type c_box
contains
  integer(c_int) function f_use_box(b) bind(c, name='f_use_box')
    type(c_box), intent(in) :: b
    integer(c_int), pointer :: fp
    call c_f_pointer(b%ptr, fp)
    f_use_box = fp + b%tag
  end function f_use_box

  complex(c_double_complex) function f_make_cplx(re, im) bind(c, name='f_make_cplx')
    real(c_double), value :: re, im
    f_make_cplx = cmplx(re * 2.0d0, im + 1.0d0, kind=c_double)
  end function f_make_cplx
end module f_interop

program wasm_app
  use iso_c_binding
  use f_interop
  implicit none
  interface
    integer(c_int) function c_check_fortran(p, tag) bind(c, name='c_check_fortran')
      import :: c_int, c_ptr
      type(c_ptr), value :: p
      integer(c_int), value :: tag
    end function c_check_fortran
  end interface

  integer(c_int), target :: val
  integer(c_int) :: interop_res, parsed_i, nargs, ios
  real(c_double) :: parsed_r, mval
  complex(c_double_complex) :: z
  integer, allocatable :: arr(:)
  character(len=32) :: arg1, line1, line2, envv, text

  val = 19
  interop_res = c_check_fortran(c_loc(val), 11_c_int)
  ! 19 + 11 + (3*2) + (4+1) = 41
  z = f_make_cplx(1.5d0, 2.5d0)

  allocate(arr(4))
  arr = (/ 2, 4, 6, 8 /)

  text = '123'
  read(text, *, iostat=ios) parsed_i
  if (ios /= 0 .or. parsed_i /= 123) stop 11
  text = '3.5d0'
  read(text, *, iostat=ios) parsed_r
  if (ios /= 0 .or. abs(parsed_r - 3.5d0) > 1.0d-9) stop 12

  mval = hypot(3.0d0, 4.0d0) + sqrt(16.0d0)

  nargs = command_argument_count()
  call get_command_argument(1, arg1)
  call get_environment_variable('F90_ENV', envv)

  open(unit=20, file='/work/f90_io.txt', status='replace', action='readwrite')
  write(20, '(A)') 'first'
  write(20, '(A)') 'second'
  backspace(20)
  read(20, '(A)') line2
  rewind(20)
  read(20, '(A)') line1
  close(20)

  write(*, '(A,I0,A,I0,A,I0,A,I0,A,I0,A,I0,A,A,A,A,A,A,A,A)') &
    'f90=', interop_res, &
    ' arr=', sum(arr), &
    ' math=', nint(mval), &
    ' z=', nint(real(z) + aimag(z)), &
    ' clong=', c_long, &
    ' argc=', nargs, &
    ' arg1=', trim(arg1), &
    ' env=', trim(envv), &
    ' io=', trim(line1), '/', trim(line2)

  deallocate(arr)
  if (interop_res /= 41) stop 13
end program wasm_app
"#,
    );

    let io_dir = dir.join("work");
    std::fs::create_dir_all(&io_dir).expect("create io preopen dir");
    for (tgt, want_w) in [("wasm32-wasi", 4), ("wasm64-wasi", 8)] {
        for opt in [false, true] {
            let tag = format!("{tgt}-{}", if opt { "O" } else { "O0" });
            let c_o = format!("cf90_{tag}.o");
            let out_wasm = format!("f90_{tag}.wasm");
            let mut c_args = vec!["-c", "--verify-ssa", "--target", tgt, "c_f90.c", "-o", &c_o];
            let mut f_args = vec![
                "--target",
                tgt,
                "--verify-ssa",
                "app.f90",
                &c_o,
                "-o",
                &out_wasm,
            ];
            if opt {
                c_args.push("-O");
                f_args.push("-O");
            }
            must_badc(&dir, &c_args);
            must_badc(&dir, &f_args);
            if common::engine_runs(&dir.join(&out_wasm)) {
                let run = run_wasi(
                    &dir.join(&out_wasm),
                    &["f90app", "fort_arg"],
                    &[("F90_ENV", "hi_wasi")],
                    &[("/work", &io_dir)],
                );
                assert_eq!(run.exit, 0, "{tag} stderr: {}", run.stderr);
                assert_eq!(
                    run.stdout.trim(),
                    format!(
                        "f90=41 arr=20 math=9 z=7 clong={want_w} argc=1 arg1=fort_arg env=hi_wasi io=first/second"
                    ),
                    "{tag} stdout mismatch"
                );
            }
        }
    }
}

#[test]
fn multi_frontend_wasm_archive_gc_sections_and_dwarf() {
    let dir = tempdir("multi-fe-link");

    write_src(
        &dir,
        "h_lib.ha",
        "export @symbol(\"h_mul\") fn h_mul(a: int, b: int) int = a * b;\n\
         export @symbol(\"h_dead\") fn h_dead(x: int) int = x + 999;\n",
    );
    write_src(
        &dir,
        "z_lib.zig",
        "export fn z_inc(x: i32) i32 { return x + 1; }\n\
         export fn z_dead(x: i32) i32 { return x + 777; }\n",
    );
    write_src(
        &dir,
        "c3_lib.c3",
        "module c3lib;\n\
         fn int c3_sub(int a, int b) @export(\"c3_sub\") => a - b;\n",
    );
    write_src(
        &dir,
        "f_lib.f90",
        "integer(c_int) function f_add(a, b) bind(c, name='f_add')\n\
           use iso_c_binding, only: c_int\n\
           integer(c_int), value :: a, b\n\
           f_add = a + b\n\
         end function f_add\n",
    );
    write_src(
        &dir,
        "M2Lib.def",
        "DEFINITION MODULE M2Lib;\nPROCEDURE Scale(x: INTEGER): INTEGER;\nEND M2Lib.\n",
    );
    write_src(
        &dir,
        "M2Lib.mod",
        "IMPLEMENTATION MODULE M2Lib;\nPROCEDURE Scale(x: INTEGER): INTEGER;\nBEGIN RETURN x * 2 END Scale;\nEND M2Lib.\n",
    );
    write_src(
        &dir,
        "main.c",
        r#"
#include <stdio.h>

extern int h_mul(int a, int b);
extern int z_inc(int x);
extern int c3_sub(int a, int b);
extern int f_add(int a, int b);
extern int M2Lib__Scale(int x);

int main(void) {
    int v = M2Lib__Scale(f_add(c3_sub(z_inc(h_mul(3, 4)), 2), 10));
    printf("all5=%d\n", v);
    return v == 42 ? 0 : 1;
}
"#,
    );

    must_badc(
        &dir,
        &[
            "--hare",
            "-c",
            "-g",
            "--target=wasm32-wasi",
            "h_lib.ha",
            "-o",
            "h_lib.o",
        ],
    );
    must_badc(
        &dir,
        &[
            "-c",
            "-g",
            "--target=wasm32-wasi",
            "z_lib.zig",
            "-o",
            "z_lib.o",
        ],
    );
    must_badc(
        &dir,
        &[
            "-c",
            "-g",
            "--target=wasm32-wasi",
            "c3_lib.c3",
            "-o",
            "c3_lib.o",
        ],
    );
    must_badc(
        &dir,
        &[
            "-c",
            "-g",
            "--target=wasm32-wasi",
            "f_lib.f90",
            "-o",
            "f_lib.o",
        ],
    );
    must_badc(
        &dir,
        &[
            "-c",
            "-g",
            "--target=wasm32-wasi",
            "M2Lib.mod",
            "-o",
            "m2_lib.o",
        ],
    );
    must_badc(
        &dir,
        &[
            "--ar",
            "--target=wasm32-wasi",
            "-o",
            "libpoly.a",
            "h_lib.o",
            "z_lib.o",
            "c3_lib.o",
            "f_lib.o",
            "m2_lib.o",
        ],
    );
    must_badc(
        &dir,
        &[
            "-g",
            "-O",
            "--gc-sections",
            "--target=wasm32-wasi",
            "main.c",
            "libpoly.a",
            "-o",
            "polyglot.wasm",
        ],
    );

    if common::requires("node", common::node_runs()) {
        let run = run_wasi(&dir.join("polyglot.wasm"), &["polyglot"], &[], &[]);
        assert_eq!(run.exit, 0, "stderr: {}", run.stderr);
        assert_eq!(run.stdout.trim(), "all5=42");
    }

    // Verify DWARF debug sections exist in the polyglot Wasm binary.
    let wasm_bytes = std::fs::read(dir.join("polyglot.wasm")).expect("read polyglot.wasm");
    assert!(
        wasm_bytes
            .windows(b".debug_info".len())
            .any(|w| w == b".debug_info"),
        "expected .debug_info custom section in -g polyglot.wasm"
    );
    assert!(
        wasm_bytes
            .windows(b".debug_line".len())
            .any(|w| w == b".debug_line"),
        "expected .debug_line custom section in -g polyglot.wasm"
    );
}

#[test]
fn hare_and_modula2_wasm_globals_unions_fn_pointers_and_c_variadics() {
    let dir = tempdir("hare-m2-edges");

    write_src(
        &dir,
        "h_edges.ha",
        r#"
@symbol("printf") fn printf(fmt: *const u8, ...) int;

let G_VAL: int = 17;
let G_PTR: *int = &G_VAL;
const G_STR: str = "hare_ok";
const G_ARR: [3]int = [10, 20, 30];
let G_SLICE: []int = G_ARR[..];

type val = (int | str | *int);

fn add1(x: int) int = x + 1;
fn mul2(x: int) int = x * 2;
let G_FN: *fn(_: int) int = &mul2;
fn apply(f: *fn(_: int) int, x: int) int = f(x);

fn sum_var(nums: int...) int = {
    let s = 0;
    for (let i = 0z; i < len(nums); i += 1z) s += nums[i];
    return s;
};

fn many_h(
    a0: int, a1: int, a2: int, a3: int, a4: int, a5: int, a6: int, a7: int,
    a8: int, a9: int, a10: int, a11: int, a12: int, a13: int, a14: int, a15: int,
    a16: int, a17: int, a18: int, a19: int, a20: int, a21: int, a22: int, a23: int,
    a24: int, a25: int, a26: int, a27: int, a28: int, a29: int, a30: int, a31: int,
    a32: int, a33: int, a34: int, a35: int, a36: int, a37: int, a38: int, a39: int,
    a40: int, a41: int, a42: int, a43: int, a44: int, a45: int, a46: int, a47: int,
    a48: int, a49: int, a50: int, a51: int, a52: int, a53: int, a54: int, a55: int,
    a56: int, a57: int, a58: int, a59: int, a60: int, a61: int, a62: int, a63: int,
    a64: int, a65: i64
) int = a0 + a63 + a64 + (a65: int);

@fini fn on_exit() void = {
    const msg: [6]u8 = ['f', 'i', 'n', 'i', '\n', 0u8];
    _ = printf(&msg[0]);
};

export fn main() void = {
    let u: val = G_PTR;
    let from_u = match (u) {
    case let p: *int => yield *p;
    case let i: int => yield i;
    case let s: str => yield len(s): int;
    };
    let dyn: []int = [];
    append(dyn, 3)!;
    append(dyn, 4)!;
    append(dyn, 5)!;
    delete(dyn[0]);
    let dyn_sum = 0;
    for (let i = 0z; i < len(dyn); i += 1z) dyn_sum += dyn[i];
    free(dyn);
    let many = many_h(
        1,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,2,
        3, 4i64
    );
    let total = from_u + G_SLICE[1] + apply(&add1, 5) + apply(G_FN, 6)
        + sum_var(1, 2, 3) + dyn_sum + (len(G_STR): int) + many;
    const fmt: [10]u8 = ['t', 'o', 't', '=', '%', 'd', '\n', 0u8, 0u8, 0u8];
    _ = printf(&fmt[0], total);
    assert(total == 87);
};
"#,
    );
    write_src(&dir, "h_mix_c.c", "int c_inc(int x) { return x + 100; }\n");
    write_src(
        &dir,
        "h_mix.ha",
        "@symbol(\"c_inc\") fn c_inc(x: int) int;\n\
         @symbol(\"exit\") fn c_exit(code: int) never;\n\
         export fn main() void = c_exit(if (c_inc(5) == 105) 0 else 1);\n",
    );

    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        let out = format!("h_edges_{tgt}.wasm");
        must_badc(
            &dir,
            &[
                "--hare",
                "--target",
                tgt,
                "-O",
                "--verify-ssa",
                "h_edges.ha",
                "-o",
                &out,
            ],
        );
        if common::engine_runs(&dir.join(&out)) {
            let run = run_wasi(&dir.join(&out), &["h_edges"], &[], &[]);
            assert_eq!(run.exit, 0, "{tgt} stderr: {}", run.stderr);
            assert_eq!(run.stdout.trim(), "tot=87\nfini");
        }
    }
    must_badc(
        &dir,
        &[
            "--target=wasm32-wasi",
            "h_mix.ha",
            "h_mix_c.c",
            "-o",
            "h_mix.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let mix_run = run_wasi(&dir.join("h_mix.wasm"), &["h_mix"], &[], &[]);
        assert_eq!(mix_run.exit, 0, "stderr: {}", mix_run.stderr);
    }

    write_src(
        &dir,
        "M2AdvBridge.def",
        r#"
<*+ CSTDLIB *>
<*+ M2EXTENSIONS *>
DEFINITION MODULE [2] M2AdvBridge;
FROM SYSTEM IMPORT int, size_t, BYTE;
PROCEDURE snprintf(VAR buf: ARRAY OF CHAR; n: size_t; fmt-: ARRAY OF CHAR; SEQ x: BYTE): int;
END M2AdvBridge.
"#,
    );
    write_src(
        &dir,
        "M2Adv.mod",
        r#"
MODULE M2Adv;
IMPORT M2AdvBridge, EXCEPTIONS, StreamFile, TextIO, STextIO, SWholeIO;
FROM ChanConsts IMPORT OpenResults;

TYPE Fn = PROCEDURE(INTEGER): INTEGER;

VAR
  src: EXCEPTIONS.ExceptionSource;
  buf, line: ARRAY [0..63] OF CHAR;
  cid: StreamFile.ChanId;
  res: OpenResults;
  caught, n, acc, many: INTEGER;
  s: BITSET;

PROCEDURE TopAdd(x: INTEGER): INTEGER;
BEGIN RETURN x + 10 END TopAdd;

PROCEDURE Outer(base: INTEGER): INTEGER;
  VAR local: INTEGER;
  PROCEDURE Inner(delta: INTEGER): INTEGER;
  BEGIN local := local + delta; RETURN local + base END Inner;
  PROCEDURE CallVia(f: Fn; x: INTEGER): INTEGER;
  BEGIN RETURN f(x) END CallVia;
BEGIN
  local := 5;
  RETURN Inner(3) + CallVia(TopAdd, 7)
END Outer;

PROCEDURE Many(
  a0,a1,a2,a3,a4,a5,a6,a7, a8,a9,a10,a11,a12,a13,a14,a15,
  a16,a17,a18,a19,a20,a21,a22,a23, a24,a25,a26,a27,a28,a29,a30,a31,
  a32,a33,a34,a35,a36,a37,a38,a39, a40,a41,a42,a43,a44,a45,a46,a47,
  a48,a49,a50,a51,a52,a53,a54,a55, a56,a57,a58,a59,a60,a61,a62,a63,
  a64,a65: INTEGER): INTEGER;
BEGIN RETURN a0 + a63 + a64 + a65 END Many;

PROCEDURE RaiseTest;
BEGIN EXCEPTIONS.RAISE(src, 42, "boom") END RaiseTest;

PROCEDURE CatchTest(VAR outCaught: INTEGER);
BEGIN
  outCaught := 0;
  RaiseTest;
EXCEPT
  IF EXCEPTIONS.IsCurrentSource(src) THEN
    outCaught := VAL(INTEGER, EXCEPTIONS.CurrentNumber(src));
    RETURN
  END;
END CatchTest;

BEGIN
  EXCEPTIONS.AllocateSource(src);
  CatchTest(caught);
  s := BITSET{1, 3, 5};
  acc := Outer(4);
  IF (3 IN s) AND ~(2 IN s) THEN acc := acc + 1 END;
  many := Many(
    1,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,2,
    3, 4);
  n := M2AdvBridge.snprintf(buf, SIZE(buf), "a=%d c=%d m=%d", acc, caught, many);
  StreamFile.Open(cid, "/work/m2_adv.txt", StreamFile.write + StreamFile.old + StreamFile.text, res);
  IF res # opened THEN HALT(11) END;
  TextIO.WriteString(cid, buf);
  TextIO.WriteLn(cid);
  StreamFile.Close(cid);
  StreamFile.Open(cid, "/work/m2_adv.txt", StreamFile.read + StreamFile.text, res);
  IF res # opened THEN HALT(12) END;
  TextIO.ReadRestLine(cid, line);
  StreamFile.Close(cid);
  STextIO.WriteString(line);
  STextIO.WriteString(" n=");
  SWholeIO.WriteInt(n, 1);
  STextIO.WriteLn;
FINALLY
  STextIO.WriteString("m2_finally");
  STextIO.WriteLn;
END M2Adv.
"#,
    );
    let m2_work = dir.join("m2work");
    std::fs::create_dir_all(&m2_work).expect("create m2work");
    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        let out = format!("m2_adv_{tgt}.wasm");
        must_badc(
            &dir,
            &[
                "--target",
                tgt,
                "-O",
                "--verify-ssa",
                "M2Adv.mod",
                "-o",
                &out,
            ],
        );
        if common::engine_runs(&dir.join(&out)) {
            let run = run_wasi(&dir.join(&out), &["m2_adv"], &[], &[("/work", &m2_work)]);
            assert_eq!(run.exit, 0, "{tgt} stderr: {}", run.stderr);
            assert_eq!(run.stdout.trim(), "a=30 c=42 m=10 n=14\nm2_finally");
        }
    }
}

fn run_node_raw(wasm_path: &Path, js_body: &str) -> NodeOut {
    let script = format!(
        r#"
        const fs = require('node:fs');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) {{
            new WebAssembly.Module(bytes);
            process.exit(2);
        }}
        const mod = new WebAssembly.Module(bytes);
        {js_body}
        "#
    );
    let output = Command::new("node")
        .arg("--no-warnings")
        .arg("-e")
        .arg(&script)
        .arg(wasm_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run node raw");
    NodeOut {
        exit: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

#[test]
fn c3_and_zig_wasm_dynamic_interfaces_callbacks_initializers_and_wide_arity() {
    let dir = tempdir("c3-zig-edges");

    write_src(
        &dir,
        "c3_cb.c",
        r#"
typedef struct { long a; long b; } PairL;
typedef PairL (*PairCb)(PairL p, int k);
int c_triple(int x) { return 3 * x; }
long c_invoke_cb(PairCb cb, PairL p, int k) {
    PairL r = cb(p, k);
    return r.a + r.b;
}
"#,
    );
    write_src(
        &dir,
        "c3_edges.c3",
        r#"
module c3edges;
import std::io;
import std::io::file;
import std::core::env;
import libc;

interface Adder { fn int add_it(int x); }
struct Bias (Adder) { int k; }
fn int Bias.add_it(&self, int x) @dynamic => self.k + x;

struct PairL { CLong a; CLong b; }
alias PairCb = fn PairL(PairL p, int k);
extern fn CLong c_invoke_cb(PairCb cb, PairL p, int k);
fn PairL cb_fn(PairL p, int k) => { p.a * (CLong)k, p.b + (CLong)k };

extern fn int c_triple(int x);
alias IntOp = fn int(int);
fn int own(int x) => x + 1;
struct Ops { PairCb pair; IntOp[2] list; }
IntOp alone = &c_triple;
Ops ops = { &cb_fn, { &c_triple, &own } };

tlocal int tl_acc = 5;
fn void init_fn() @init { tl_acc += 10; }
fn void fini_fn() @finalizer { io::printn("c3_fini"); }

fn int many_args(
    int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7,
    int a8, int a9, int a10, int a11, int a12, int a13, int a14, int a15,
    int a16, int a17, int a18, int a19, int a20, int a21, int a22, int a23,
    int a24, int a25, int a26, int a27, int a28, int a29, int a30, int a31,
    int a32, int a33, int a34, int a35, int a36, int a37, int a38, int a39,
    int a40, int a41, int a42, int a43, int a44, int a45, int a46, int a47,
    int a48, int a49, int a50, int a51, int a52, int a53, int a54, int a55,
    int a56, int a57, int a58, int a59, int a60, int a61, int a62, int a63,
    int a64, int a65, long a66
) => a0 + a63 + a64 + a65 + (int)a66;

fn int main() {
    Bias b = { 12 };
    Adder iface = &b;
    any a = &b;
    ulong clk = $$sysclock();
    CLong cb_r = c_invoke_cb(&cb_fn, { 10, 5 }, 3);
    int[<4>] v = { 1, 2, 3, 4 };
    int[<4>] v2 = v.wzyx + 1;
    std::io::File f = file::open("/work/c3.txt", "w")!!;
    f.write("hello_c3");
    f.close();
    char[16] buf;
    std::io::File f2 = file::open("/work/c3.txt", "r")!!;
    usz n = f2.read(buf[..]);
    f2.close();
    int many = many_args(
        1,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,2,
        3, 4, 5
    );
    int arch_ok = (((int)$$ARCH_TYPE == 47 && env::ARCH_32_BIT)
        || ((int)$$ARCH_TYPE == 48 && env::ARCH_64_BIT)) ? 1 : 0;
    io::printfn(
        "v1=%d tl=%d any=%d clk=%d cb=%d vec=%d file=%s many=%d arch=%d os=%d fns=%d",
        iface.add_it(8), tl_acc, (a.type == Bias::typeid) ? 1 : 0, (clk > 0) ? 1 : 0,
        (int)cb_r, v2.x, (String)buf[:n], many, arch_ok, (int)$$OS_TYPE,
        alone(5) + ops.list[0](4) + ops.list[1](4) + (int)c_invoke_cb(ops.pair, { 1, 2 }, 3)
    );
    return 0;
}
"#,
    );
    let c3_work = dir.join("c3work");
    std::fs::create_dir_all(&c3_work).expect("create c3work");
    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        let co = format!("c3_cb_{tgt}.o");
        let out = format!("c3_edges_{tgt}.wasm");
        must_badc(&dir, &["-c", "--target", tgt, "-O", "c3_cb.c", "-o", &co]);
        must_badc(
            &dir,
            &[
                "--target",
                tgt,
                "-O",
                "--verify-ssa",
                "c3_edges.c3",
                &co,
                "-o",
                &out,
            ],
        );
        if common::engine_runs(&dir.join(&out)) {
            let run = run_wasi(&dir.join(&out), &["c3_edges"], &[], &[("/work", &c3_work)]);
            assert_eq!(run.exit, 0, "{tgt} stderr: {}", run.stderr);
            assert_eq!(
                run.stdout.trim(),
                "v1=20 tl=15 any=1 clk=1 cb=38 vec=5 file=hello_c3 many=15 arch=1 os=34 fns=40\nc3_fini"
            );
        }
    }

    write_src(
        &dir,
        "c3_ut.c3",
        "module c3ut;\nfn void t1() @test { assert(1 + 1 == 2); }\n\
         fn void t2() @test { assert(usz::size == 4); }\n",
    );
    must_badc(
        &dir,
        &[
            "--c3-test",
            "--target=wasm32-wasi",
            "c3_ut.c3",
            "-o",
            "c3_ut.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let c3_ut = run_wasi(&dir.join("c3_ut.wasm"), &["c3_ut"], &[], &[]);
        assert_eq!(c3_ut.exit, 0, "c3-test stderr: {}", c3_ut.stderr);
        assert!(
            c3_ut.stdout.contains('2'),
            "c3-test stdout: {}",
            c3_ut.stdout
        );
    }

    write_src(&dir, "c3_sys.c3", "fn long f() { return $$syscall(1); }\n");
    let bad_sys = run_badc(
        &dir,
        &["-c", "--target=wasm32-wasi", "c3_sys.c3", "-o", "s.o"],
    );
    assert!(
        !bad_sys.status.success(),
        "$$syscall must be rejected on Wasm"
    );

    write_src(
        &dir,
        "z_union.c",
        r#"
typedef union { int i; double d; } NumU;
extern NumU zig_flip_u(NumU u, int as_int);
int c_test_union(void) {
    NumU u;
    u.i = 21;
    NumU r = zig_flip_u(u, 1);
    return r.i;
}
"#,
    );
    write_src(
        &dir,
        "z_edges.zig",
        r#"
const std = @import("std");
const NumU = extern union { i: i32, d: f64 };
extern fn c_test_union() c_int;
extern fn puts(s: [*:0]const u8) c_int;

export fn zig_flip_u(u: NumU, as_int: c_int) NumU {
    if (as_int != 0) return .{ .i = u.i * 2 };
    return .{ .d = u.d + 1.0 };
}

const Color = enum(u8) { red, green, blue };
const MyErr = error{ BadInput };
var g_num: i32 = 33;
const g_ptr: *const i32 = &g_num;
const g_slice: []const u8 = "zig_global";

fn mightFail(x: i32) MyErr!i32 {
    if (x < 0) return error.BadInput;
    return x + 1;
}

fn manyArgs(
    a0: i32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32,
    a8: i32, a9: i32, a10: i32, a11: i32, a12: i32, a13: i32, a14: i32, a15: i32,
    a16: i32, a17: i32, a18: i32, a19: i32, a20: i32, a21: i32, a22: i32, a23: i32,
    a24: i32, a25: i32, a26: i32, a27: i32, a28: i32, a29: i32, a30: i32, a31: i32,
    a32: i32, a33: i32, a34: i32, a35: i32, a36: i32, a37: i32, a38: i32, a39: i32,
    a40: i32, a41: i32, a42: i32, a43: i32, a44: i32, a45: i32, a46: i32, a47: i32,
    a48: i32, a49: i32, a50: i32, a51: i32, a52: i32, a53: i32, a54: i32, a55: i32,
    a56: i32, a57: i32, a58: i32, a59: i32, a60: i32, a61: i32, a62: i32, a63: i32,
    a64: i32, a65: i64,
) i32 {
    _ = .{a1,a2,a3,a4,a5,a6,a7,a8,a9,a10,a11,a12,a13,a14,a15,a16,a17,a18,a19,a20,a21,a22,a23,a24,a25,a26,a27,a28,a29,a30,a31,a32,a33,a34,a35,a36,a37,a38,a39,a40,a41,a42,a43,a44,a45,a46,a47,a48,a49,a50,a51,a52,a53,a54,a55,a56,a57,a58,a59,a60,a61,a62};
    return a0 + a63 + a64 + @as(i32, @intCast(a65));
}

pub fn main() !void {
    const ename = if (mightFail(-1)) |_| "ok" else |e| @errorName(e);
    var c: Color = .green;
    _ = &c;
    const tname = @tagName(c);
    var map = std.StringHashMap(i32).init(std.heap.c_allocator);
    defer map.deinit();
    try map.put("alpha", 100);
    try map.put("beta", 200);
    const mval = (map.get("alpha") orelse 0) + (map.get("beta") orelse 0);
    const many = manyArgs(
        1,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0,
        0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,2,
        3, 4
    );
    var buf: [128]u8 = undefined;
    const msg = try std.fmt.bufPrintZ(&buf, "g={d} s={s} err={s} tag={s} map={d} u={d} many={d}", .{
        g_ptr.*, g_slice, ename, tname, mval, c_test_union(), many
    });
    _ = puts(msg.ptr);
}
"#,
    );
    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        let co = format!("zu_{tgt}.o");
        let out = format!("z_edges_{tgt}.wasm");
        must_badc(&dir, &["-c", "--target", tgt, "-O", "z_union.c", "-o", &co]);
        must_badc(
            &dir,
            &[
                "--target",
                tgt,
                "-O",
                "--verify-ssa",
                "z_edges.zig",
                &co,
                "-o",
                &out,
            ],
        );
        if common::engine_runs(&dir.join(&out)) {
            let run = run_wasi(&dir.join(&out), &["z_edges"], &[], &[]);
            assert_eq!(run.exit, 0, "{tgt} stderr: {}", run.stderr);
            assert_eq!(
                run.stdout.trim(),
                "g=33 s=zig_global err=BadInput tag=green map=300 u=42 many=10"
            );
        }
    }

    write_src(
        &dir,
        "z_imp.zig",
        "extern \"myhost\" fn host_add(a: i32, b: i32) i32;\n\
         export fn call_host(x: i32) i32 { return host_add(x, 7); }\n",
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "--no-entry",
            "z_imp.zig",
            "-o",
            "z_imp.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let imp_out = run_node_raw(
            &dir.join("z_imp.wasm"),
            "const inst = new WebAssembly.Instance(mod, { myhost: { host_add: (a, b) => a + b } });\n\
             console.log(inst.exports.call_host(35));",
        );
        assert_eq!(imp_out.exit, 0, "stderr: {}", imp_out.stderr);
        assert_eq!(imp_out.stdout.trim(), "42");
    }

    write_src(
        &dir,
        "z_trap.zig",
        "export fn boom(x: i32) i32 { if (x == 0) @panic(\"zero\"); return x + 1; }\n",
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "--no-entry",
            "z_trap.zig",
            "-o",
            "z_trap.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let trap_out = run_node_raw(
            &dir.join("z_trap.wasm"),
            "const inst = new WebAssembly.Instance(mod, {});\n\
             try { inst.exports.boom(0); process.exit(3); }\n\
             catch (e) { process.exit(e instanceof WebAssembly.RuntimeError ? 0 : 4); }",
        );
        assert_eq!(
            trap_out.exit, 0,
            "expected RuntimeError trap, stderr: {}",
            trap_out.stderr
        );
    }
}

#[test]
fn fortran_wasm_procedure_arguments_alternate_returns_namelists_and_wide_arity() {
    let dir = tempdir("f90-edges-rej");

    write_src(
        &dir,
        "f_c4.c",
        r#"
typedef struct { float re; float im; } Complex4;
extern Complex4 f_make_c4(float r, float i);
int c_check_c4(void) {
    Complex4 z = f_make_c4(2.0f, 3.0f);
    return (int)(z.re * 10.0f) + (int)z.im;
}
"#,
    );
    write_src(
        &dir,
        "f_edges.f90",
        r#"
module f_edge_mod
  use iso_c_binding
  implicit none
contains
  integer function apply_fn(fn, x)
    interface
      integer function fn(v)
        integer, intent(in) :: v
      end function fn
    end interface
    integer, intent(in) :: x
    apply_fn = fn(x)
  end function apply_fn

  character(len=8) function make_tag(k)
    integer, intent(in) :: k
    if (k > 0) then
      make_tag = 'POS_TAG '
    else
      make_tag = 'NEG_TAG '
    end if
  end function make_tag

  complex(c_float_complex) function f_make_c4(r, i) bind(c, name='f_make_c4')
    real(c_float), value :: r, i
    f_make_c4 = cmplx(r + 1.0_c_float, i * 2.0_c_float, kind=c_float)
  end function f_make_c4

  subroutine pick_branch(k, *, *)
    integer, intent(in) :: k
    if (k == 1) return 1
    if (k == 2) return 2
  end subroutine pick_branch

  integer function many_f( &
    a0,a1,a2,a3,a4,a5,a6,a7, a8,a9,a10,a11,a12,a13,a14,a15, &
    a16,a17,a18,a19,a20,a21,a22,a23, a24,a25,a26,a27,a28,a29,a30,a31, &
    a32,a33,a34,a35,a36,a37,a38,a39, a40,a41,a42,a43,a44,a45,a46,a47, &
    a48,a49,a50,a51,a52,a53,a54,a55, a56,a57,a58,a59,a60,a61,a62,a63, &
    a64,a65)
    integer, value :: a0,a1,a2,a3,a4,a5,a6,a7,a8,a9,a10,a11,a12,a13,a14,a15
    integer, value :: a16,a17,a18,a19,a20,a21,a22,a23,a24,a25,a26,a27,a28,a29,a30,a31
    integer, value :: a32,a33,a34,a35,a36,a37,a38,a39,a40,a41,a42,a43,a44,a45,a46,a47
    integer, value :: a48,a49,a50,a51,a52,a53,a54,a55,a56,a57,a58,a59,a60,a61,a62,a63
    integer, value :: a64,a65
    many_f = a0 + a63 + a64 + a65
  end function many_f
end module f_edge_mod

program f_edges
  use iso_c_binding
  use f_edge_mod
  implicit none
  interface
    integer(c_int) function c_check_c4() bind(c, name='c_check_c4')
      import :: c_int
    end function c_check_c4
  end interface
  integer :: bias, thunk_res, nx, ny, dt_vals(8), many, ca, cb, eq_a, eq_b, br, c4r
  real(4) :: f4, n4
  real(8) :: f8, cpu_t, se8
  character(len=8) :: tag, date_s
  character(len=10) :: time_s
  character(len=64) :: nml_buf
  common /blk/ ca, cb
  equivalence (eq_a, eq_b)
  data ca / 10 /, cb / 20 /
  namelist /cfg/ nx, ny

  bias = 100
  thunk_res = apply_fn(add_bias, 23)
  tag = make_tag(1)
  eq_a = 7
  br = 0
  call pick_branch(2, *10, *20)
  goto 30
10 br = 100
  goto 30
20 br = 200
30 continue
  c4r = c_check_c4()
  f4 = 1.0_4
  n4 = nearest(f4, 1.0_4)
  if (n4 <= f4) stop 21
  f8 = fraction(6.0d0)
  se8 = set_exponent(f8, 3)
  if (abs(se8 - 6.0d0) > 1.0d-12) stop 22
  call cpu_time(cpu_t)
  call date_and_time(date=date_s, time=time_s, values=dt_vals)
  if (dt_vals(1) < 2000) stop 23
  nx = 0; ny = 0
  nml_buf = '&cfg nx = 11, ny = 29 /'
  read(nml_buf, nml=cfg)
  many = many_f( &
    1,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, &
    0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,0, 0,0,0,0,0,0,0,2, &
    3, 4)
  write(*, '(A,I0,A,A,A,I0,A,I0,A,I0,A,I0,A,I0,A,I0)') &
    'th=', thunk_res, ' tag=', trim(tag), ' c4=', c4r, ' br=', br, &
    ' cmn=', ca + cb, ' eq=', eq_b, ' nml=', nx + ny, ' many=', many
contains
  integer function add_bias(v)
    integer, intent(in) :: v
    add_bias = v + bias
  end function add_bias
end program f_edges
"#,
    );
    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        let co = format!("fc4_{tgt}.o");
        let out = format!("f_edges_{tgt}.wasm");
        must_badc(&dir, &["-c", "--target", tgt, "-O", "f_c4.c", "-o", &co]);
        must_badc(
            &dir,
            &[
                "--target",
                tgt,
                "-O",
                "--verify-ssa",
                "f_edges.f90",
                &co,
                "-o",
                &out,
            ],
        );
        if common::engine_runs(&dir.join(&out)) {
            let run = run_wasi(&dir.join(&out), &["f_edges"], &[], &[]);
            assert_eq!(run.exit, 0, "{tgt} stderr: {}", run.stderr);
            assert_eq!(
                run.stdout.trim(),
                "th=123 tag=POS_TAG c4=36 br=200 cmn=30 eq=7 nml=40 many=10"
            );
        }
    }
}

#[test]
fn jit_and_interpreter_refuse_wasm_targets_for_every_frontend() {
    let dir = tempdir("wasm-refusals");
    write_src(&dir, "r.ha", "export fn main() void = void;\n");
    write_src(&dir, "R.mod", "MODULE R; BEGIN END R.\n");
    write_src(&dir, "r.c3", "fn int main() => 0;\n");
    write_src(&dir, "r.zig", "pub fn main() void {}\n");
    write_src(&dir, "r.f90", "program r\nend program\n");
    write_src(&dir, "r.rs", "fn main() {}\n");
    let rejected: &[&[&str]] = &[
        &["--hare", "--jit", "--target=wasm32-wasi", "r.ha"],
        &["--hare", "--interp", "--target=wasm32-wasi", "r.ha"],
        &["--jit", "--target=wasm32-wasi", "R.mod"],
        &["--interp", "--target=wasm32-wasi", "R.mod"],
        &["--jit", "--target=wasm32-wasi", "r.c3"],
        &["--interp", "--target=wasm32-wasi", "r.c3"],
        &["--jit", "--target=wasm32-wasi", "r.zig"],
        &["--interp", "--target=wasm32-wasi", "r.zig"],
        &["--jit", "--target=wasm32-wasi", "r.f90"],
        &["--interp", "--target=wasm32-wasi", "r.f90"],
        &["--jit", "--target=wasm32-wasi", "r.rs"],
        &["--interp", "--target=wasm32-wasi", "r.rs"],
    ];
    for args in rejected {
        let out = run_badc(&dir, args);
        assert!(!out.status.success(), "expected failure for {args:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !err.to_lowercase().contains("panicked"),
            "panic on {args:?}: {err}"
        );
    }
}

/// A VALUE dummy of an interoperable derived type of a BIND(C) procedure crosses the
/// call as C passes the structure on WebAssembly, both ways: a structure of one scalar
/// as that scalar, any other as the address of a copy.
#[test]
fn fortran_wasm_bind_c_structures_cross_by_value_both_ways() {
    let dir = tempdir("f90-c-struct");
    write_src(&dir, "cs.f90", include_str!("cli_fortran/c_struct/cs.f90"));
    write_src(
        &dir,
        "cside.c",
        include_str!("cli_fortran/c_struct/cside.c"),
    );
    for tgt in ["wasm32-wasi", "wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            let co = format!("cside_{tgt}{opt}.o");
            let out = format!("cs_{tgt}{opt}.wasm");
            must_badc(&dir, &["-c", "--target", tgt, opt, "cside.c", "-o", &co]);
            must_badc(
                &dir,
                &[
                    "--target",
                    tgt,
                    opt,
                    "--verify-ssa",
                    "cs.f90",
                    &co,
                    "-o",
                    &out,
                ],
            );
            if common::engine_runs(&dir.join(&out)) {
                let run = run_wasi(&dir.join(&out), &["cs"], &[], &[]);
                assert_eq!(run.exit, 0, "{tgt} {opt} stderr: {}", run.stderr);
                assert_eq!(run.stdout.trim(), "c=0 f=0", "{tgt} {opt}");
            }
        }
    }
}

#[test]
fn mixed_program_groups_compile_and_link() {
    let dir = tempdir("mixed-groups");
    let sources = [
        ("M.mod", "MODULE M; BEGIN END M."),
        (
            "funcs.c3",
            r#"module funcs; fn int c3_fn() @export("c3_fn") { return 2; }"#,
        ),
        ("za.zig", "export fn zig_fn() i32 { return 3; }"),
        ("fa.f90", "subroutine fsub()\nend subroutine fsub\n"),
    ];
    for (name, text) in sources {
        write_src(&dir, name, text);
    }
    must_badc(
        &dir,
        &["-fsyntax-only", "za.zig", "fa.f90", "M.mod", "funcs.c3"],
    );
    must_badc(&dir, &["-c", "M.mod", "funcs.c3", "za.zig", "fa.f90"]);
    for (name, _) in sources {
        assert!(dir.join(name).with_extension("o").is_file(), "{name}");
    }
    write_src(
        &dir,
        "caller.c",
        "int c3_fn(void), zig_fn(void); void fsub_(void);\n\
         int main(void) { fsub_(); return c3_fn() + zig_fn() - 5; }\n",
    );
    let exe = if cfg!(windows) { "mixed.exe" } else { "mixed" };
    must_badc(
        &dir,
        &["caller.c", "fa.f90", "za.zig", "funcs.c3", "-o", exe],
    );
    assert!(Command::new(dir.join(exe)).status().unwrap().success());

    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "--freestanding",
            "--no-entry",
            "funcs.c3",
            "za.zig",
            "-o",
            "mixed.wasm",
        ],
    );
    if common::requires("node", common::node_runs()) {
        let out = run_node_js(
            &dir.join("mixed.wasm"),
            "console.log(inst.exports.c3_fn() + inst.exports.zig_fn());",
        );
        assert_eq!(out.exit, 0, "{}", out.stderr);
        assert_eq!(out.stdout.trim(), "5");
    }
}

#[test]
fn unsupported_mixed_modes_fail_before_emitting_objects() {
    let dir = tempdir("mixed-options");
    write_src(&dir, "one.zig", "export fn one() i32 { return 1; }");
    write_src(&dir, "two.c3", "module two; fn int two() => 2;");
    for flags in [
        &["-c", "-o", "only.o"][..],
        &["-c", "-MMD", "-MF", "missing.d"],
        &["--interp"],
        &["--jit"],
        &["--ar"],
    ] {
        let mut args = vec!["one.zig", "two.c3"];
        args.extend_from_slice(flags);
        let out = run_badc(&dir, &args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.code() == Some(1) && err.contains("cannot combine"),
            "{args:?}: {err}"
        );
        for obj in ["only.o", "one.o", "two.o"] {
            assert!(!dir.join(obj).exists(), "{args:?}: {obj}");
        }
    }
}

/// Each language can declare a C function with another signature than its definition has. The link
/// of a mixed program in one command says so, with the source file of the caller.
#[test]
fn a_foreign_function_with_another_signature_warns_in_every_language() {
    let dir = tempdir("foreign-signatures");
    write_src(&dir, "twice.c", "int twice(int x) { return 2 * x; }\n");
    write_src(
        &dir,
        "Wrong.def",
        "DEFINITION MODULE Wrong;\nPROCEDURE Call(): INTEGER;\nEND Wrong.\n",
    );
    write_src(
        &dir,
        "CSide.def",
        "<*+ CSTDLIB *>\n<*+ M2EXTENSIONS *>\nDEFINITION MODULE [\"C\"] CSide;\n\
         PROCEDURE twice(x: LONGREAL): LONGREAL;\nEND CSide.\n",
    );
    let callers = [
        (
            "wrong.c",
            "double twice(double); int call(void) { return (int)twice(21); }\n",
            "call",
        ),
        (
            "wrong.c3",
            "module wrong;\nextern fn double twice(double x);\n\
             fn int call() @export(\"call\") { return (int)twice(21); }\n",
            "call",
        ),
        (
            "wrong.zig",
            "extern fn twice(x: f64) f64;\n\
             export fn call() i32 { return @intFromFloat(twice(21)); }\n",
            "call",
        ),
        (
            "wrong.rs",
            "#![no_std]\n#![no_main]\n\
             #[panic_handler] fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }\n\
             unsafe extern \"C\" { fn twice(x: f64) -> f64; }\n\
             #[unsafe(no_mangle)] pub extern \"C\" fn call() -> i32 { unsafe { twice(21.0) as i32 } }\n",
            "call",
        ),
        (
            "wrong.f90",
            "integer(c_int) function call() bind(c)\n\
             use iso_c_binding\n\
             interface\n\
             real(c_double) function twice(x) bind(c)\n\
             use iso_c_binding\n\
             real(c_double), value :: x\n\
             end function\n\
             end interface\n\
             call = int(twice(21.0d0))\n\
             end function\n",
            "call",
        ),
        (
            "wrong.ha",
            "@symbol(\"twice\") fn twice(x: f64) f64;\n\
             export @symbol(\"call\") fn call() int = twice(21.0): int;\n",
            "call",
        ),
        (
            "Wrong.mod",
            "IMPLEMENTATION MODULE Wrong;\nFROM CSide IMPORT twice;\n\
             PROCEDURE Call(): INTEGER;\nBEGIN\n  RETURN TRUNC(twice(21.0))\nEND Call;\nEND Wrong.\n",
            "Wrong__Call",
        ),
    ];
    for (file, source, call) in callers {
        write_src(&dir, file, source);
        let export = format!("--export={call}");
        let args = [
            "-q",
            "--target=wasm32",
            "--no-entry",
            &export,
            file,
            "twice.c",
            "-o",
            "wrong.wasm",
        ];
        let out = run_badc(&dir, &args);
        let err = String::from_utf8_lossy(&out.stderr);
        let text = format!(
            "function signature mismatch: `twice` is `(i32) -> i32` in `twice.c`, and `{file}` \
             calls it as `(f64) -> f64`; the call traps"
        );
        assert!(out.status.success() && err.contains(&text), "{file}: {err}");
        if common::requires("node", common::node_runs()) {
            let js =
                format!("try {{ inst.exports.{call}(); }} catch (e) {{ console.log(e.message); }}");
            let run = run_node_js(&dir.join("wrong.wasm"), &js);
            assert_eq!(run.stdout.trim(), "unreachable", "{file}: {}", run.stderr);
        }
    }
}

/// The error code of a failed test is a variadic argument of the runner's report: an `int`, of four
/// bytes in the buffer on every target.
#[test]
fn zig_wasm_test_runner_reports_the_error_code() {
    let dir = tempdir("zig-test-code");
    write_src(
        &dir,
        "failing.zig",
        "const E = error{ One, Two, Three };\ntest \"good\" {}\ntest \"bad\" { return E.Three; }\n",
    );
    for target in ["wasm32-wasi", "wasm64-wasi"] {
        let target = format!("--target={target}");
        must_badc(
            &dir,
            &[
                "-q",
                "--zig-test",
                &target,
                "failing.zig",
                "-o",
                "failing.wasm",
            ],
        );
        if common::engine_runs(&dir.join("failing.wasm")) {
            let run = run_wasi(&dir.join("failing.wasm"), &["failing"], &[], &[]);
            assert_eq!(run.exit, 1, "{target}: {}", run.stderr);
            assert!(
                run.stdout.contains("[FAIL] bad (error code 3)"),
                "{target}: {}",
                run.stdout
            );
        }
    }
}
