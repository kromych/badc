//! End-to-end CLI tests for `wasm64`, `wasm64-wasi`, `-mtail-call`,
//! `-fwasm-exceptions`, and `-matomics`, validated and executed under Node.js.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn tempdir(name: &str) -> TempDir {
    TempDir::new(&format!("badc-wasm-ext-cli-{name}"))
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
        out.status.success(),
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

fn run_wasi(wasm_path: &Path, args: &[&str], env: &[(&str, &str)]) -> NodeOut {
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

fn run_freestanding(wasm_path: &Path) -> NodeOut {
    let script = r#"
        const fs = require('node:fs');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) {
            new WebAssembly.Module(bytes);
            process.exit(2);
        }
        const mod = new WebAssembly.Module(bytes);
        const inst = new WebAssembly.Instance(mod, {});
        if (typeof inst.exports.__wasm_call_ctors === 'function') {
            inst.exports.__wasm_call_ctors();
        }
        const rc = Number(inst.exports.main()) | 0;
        process.exit(rc & 0xff);
    "#;
    let output = Command::new("node")
        .arg("--no-warnings")
        .arg("-e")
        .arg(script)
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
fn wasm64_wasi_cli_hosted_archive_ctors_dtors_and_dwarf() {
    let dir = tempdir("wasi64");
    write_src(
        &dir,
        "helper.c",
        r#"
#include <stdio.h>
#include <stdlib.h>

static void at_end(void) { puts("atexit64"); }
__attribute__((constructor(150))) static void init_helper(void) { puts("ctor64"); }
__attribute__((destructor)) static void fini_helper(void) { puts("dtor64"); }

long double helper_ld(long double a, long double b) {
    atexit(at_end);
    return a * b + 0.5L;
}
"#,
    );
    write_src(
        &dir,
        "main.c",
        r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

extern long double helper_ld(long double a, long double b);

int main(int argc, char **argv) {
    if (sizeof(void *) != 8 || sizeof(long) != 8 || sizeof(long double) != 16) return 1;
    const char *env = getenv("W64_KEY");
    if (!env || strcmp(env, "val64") != 0) return 2;
    struct timespec ts;
    if (clock_gettime(CLOCK_REALTIME, &ts) != 0 || ts.tv_sec < 1000000000) return 3;
    long *buf = calloc(1024, sizeof(long));
    if (!buf) return 4;
    buf[0] = 10000000000L;
    buf[1023] = 2345678901L;
    long sum = buf[0] + buf[1023];
    free(buf);
    long double ld = helper_ld(3.0L, 4.0L);
    printf("argc=%d arg1=%s sum=%ld ld=%.2Lf\n", argc, argv[1], sum, ld);
    return 0;
}
"#,
    );

    // Compile helper into an ar(5) archive and link with main under -g.
    must_badc(
        &dir,
        &[
            "--target=wasm64-wasi",
            "-O",
            "-g",
            "-c",
            "helper.c",
            "-o",
            "helper.o",
        ],
    );
    must_badc(&dir, &["--ar", "rcs", "libhelper.a", "helper.o"]);
    must_badc(
        &dir,
        &[
            "--target=wasm64-wasi",
            "-O",
            "-g",
            "-o",
            "app.wasm",
            "main.c",
            "-L.",
            "-lhelper",
        ],
    );
    must_badc(
        &dir,
        &[
            "--target=wasm64-wasi",
            "-O",
            "-g",
            "--strip-debug",
            "-o",
            "stripped.wasm",
            "main.c",
            "-L.",
            "-lhelper",
        ],
    );

    let dbg_bytes = std::fs::read(dir.join("app.wasm")).unwrap();
    let strip_bytes = std::fs::read(dir.join("stripped.wasm")).unwrap();
    assert!(
        dbg_bytes.len() > strip_bytes.len(),
        "debug sections must exist"
    );
    assert!(
        dbg_bytes
            .windows(b".debug_info".len())
            .any(|w| w == b".debug_info"),
        "missing .debug_info in wasm64 -g output"
    );
    assert!(
        !strip_bytes
            .windows(b".debug_info".len())
            .any(|w| w == b".debug_info"),
        "--strip-debug must remove .debug_info"
    );

    // Verify DWARF integrity via llvm-dwarfdump when available on the host.
    let dwarfdump = Command::new("xcrun")
        .args(["llvm-dwarfdump", "--verify"])
        .arg(dir.join("app.wasm"))
        .output();
    if let Ok(out) = dwarfdump
        && out.status.code().is_some()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !stderr.contains("unable to find utility") {
            assert!(
                out.status.success(),
                "llvm-dwarfdump --verify failed on wasm64 app.wasm:\n{stdout}\n{stderr}"
            );
        }
    }

    if !common::engine_runs(&dir.join("app.wasm")) {
        return;
    }
    let res = run_wasi(
        &dir.join("app.wasm"),
        &["app", "hi64"],
        &[("W64_KEY", "val64")],
    );
    assert_eq!(res.exit, 0, "stderr={}", res.stderr);
    let lines: Vec<&str> = res.stdout.lines().collect();
    assert_eq!(
        lines,
        vec![
            "ctor64",
            "argc=2 arg1=hi64 sum=12345678901 ld=12.50",
            "atexit64",
            "dtor64"
        ]
    );
}

#[test]
fn wasm_all_extended_flags_combined_and_native_rejection() {
    let dir = tempdir("combined");
    write_src(
        &dir,
        "combo.c",
        r#"
#include <setjmp.h>
#include <stdatomic.h>
#include <stdint.h>

typedef int v4i32 __attribute__((vector_size(16)));

_Thread_local int tl_acc = 11;
_Atomic int g_counter = 5;

static int tail_b(int n, int acc);
static int tail_a(int n, int acc) {
    if (n == 0) return acc;
    return tail_b(n - 1, acc + 1);
}
static int tail_b(int n, int acc) {
    if (n == 0) return acc;
    return tail_a(n - 1, acc + 1);
}

static int cgoto_eval(int op) {
    static void *const dispatch[3] = { &&op0, &&op1, &&op2 };
    goto *dispatch[op];
op0: return 10;
op1: return 20;
op2: return 30;
}

static int sj_test(void) {
    jmp_buf jb;
    volatile int state = 0;
    int r = setjmp(jb);
    if (r != 0) return r + state;
    state = 7;
    longjmp(jb, 35);
    return 0;
}

int main(void) {
    if (tail_a(200000, 0) != 200000) return 1;
    if (cgoto_eval(2) != 30) return 2;
    if (sj_test() != 42) return 3;
    int old = atomic_fetch_add(&g_counter, 9);
    if (old != 5 || atomic_load(&g_counter) != 14) return 4;
    tl_acc += 3;
    if (tl_acc != 14) return 5;
    v4i32 a = { 1, 2, 3, 4 }, b = { 5, 6, 7, 8 };
    v4i32 c = a + b;
    if (c[0] + c[1] + c[2] + c[3] != 36) return 6;
    return 0;
}
"#,
    );

    for target in ["wasm32", "wasm64"] {
        let out_wasm = format!("combo_{target}.wasm");
        let out_wat = format!("combo_{target}.wat");
        must_badc(
            &dir,
            &[
                &format!("--target={target}"),
                "-O",
                "-g",
                "-msimd128",
                "-mtail-call",
                "-fwasm-exceptions",
                "-matomics",
                "-o",
                &out_wasm,
                "combo.c",
            ],
        );
        must_badc(
            &dir,
            &[
                &format!("--target={target}"),
                "-O",
                "-msimd128",
                "-mtail-call",
                "-fwasm-exceptions",
                "-matomics",
                "-S",
                "-o",
                &out_wat,
                "combo.c",
            ],
        );
        let wat = std::fs::read_to_string(dir.join(&out_wat)).unwrap();
        assert!(
            wat.contains("return_call "),
            "missing return_call in {target} WAT"
        );
        assert!(
            wat.contains("try_table"),
            "missing try_table in {target} WAT"
        );
        assert!(
            wat.contains("atomic.rmw"),
            "missing atomic.rmw in {target} WAT"
        );
        assert!(
            wat.contains(" shared)"),
            "missing shared memory in {target} WAT"
        );
        if target == "wasm64" {
            assert!(
                wat.contains("(memory (;0;) i64 "),
                "missing memory64 in WAT"
            );
        }
        if !common::requires("node", common::node_runs()) {
            return;
        }
        if !common::engine_runs(&dir.join(&out_wasm)) {
            continue;
        }
        let res = run_freestanding(&dir.join(&out_wasm));
        assert_eq!(res.exit, 0, "target={target} stderr={}", res.stderr);
    }

    // Extended Wasm flags must be rejected on native targets.
    write_src(&dir, "trivial.c", "int main(void) { return 0; }\n");
    for flag in ["-mtail-call", "-fwasm-exceptions", "-matomics"] {
        let out = run_badc(
            &dir,
            &["--target=linux-x64", flag, "-o", "out_native", "trivial.c"],
        );
        assert!(
            !out.status.success(),
            "flag `{flag}` should be rejected on --target=linux-x64"
        );
    }
}

#[test]
fn nested_calls_share_the_outgoing_varargs_area() {
    let dir = tempdir("nested-varargs");
    write_src(
        &dir,
        "nested.c",
        r#"
        #include <stdarg.h>
        __attribute__((noinline)) int sum(int n, ...) {
            va_list ap;
            va_start(ap, n);
            int s = 0;
            while (n--) s += va_arg(ap, int);
            va_end(ap);
            return s;
        }
        __attribute__((noinline)) long long wide(int n, ...) {
            va_list ap;
            va_start(ap, n);
            long long s = 0;
            while (n--) s += va_arg(ap, long long);
            va_end(ap);
            return s;
        }
        int main(void) {
            int (*volatile indirect)(int, ...) = sum;
            if (sum(2, 7, sum(1, 42)) != 49) return 1;
            if (sum(3, 7, 16, 2 * indirect(1, 42)) != 107) return 2;
            if (wide(2, 10LL, wide(2, 15LL, 19LL)) != 44) return 3;
            return 0;
        }
        "#,
    );
    for target in ["wasm32", "wasm64"] {
        for opt in ["-O0", "-O"] {
            must_badc(
                &dir,
                &[
                    &format!("--target={target}"),
                    opt,
                    "nested.c",
                    "-o",
                    "nested.wasm",
                ],
            );
            if !common::requires("node", common::node_runs()) {
                return;
            }
            if !common::engine_runs(&dir.join("nested.wasm")) {
                continue;
            }
            let out = run_freestanding(&dir.join("nested.wasm"));
            assert_eq!(out.exit, 0, "{target} {opt} {}", out.stderr);
        }
    }
}

#[test]
fn large_functions_recycle_locals_across_temporaries() {
    let dir = tempdir("large-locals");
    let mut src = String::from("volatile unsigned g;\nunsigned check(unsigned n) {\n");
    src.push_str("unsigned x = n + 13; for (unsigned j = 0; j != 2; ++j) {\n");
    for _ in 0..10000 {
        src.push_str("g += (n ^ 7u) + j;\n");
    }
    src.push_str("} return (g == 90000 && x == 16) ? 0 : 3; }\n");
    src.push_str("int main(void) { return check(3); }\n");
    write_src(&dir, "large.c", &src);
    for opt in ["-O0", "-O"] {
        must_badc(
            &dir,
            &["--target=wasm32", opt, "large.c", "-o", "large.wasm"],
        );
        if !common::requires("node", common::node_runs()) {
            return;
        }
        let out = run_freestanding(&dir.join("large.wasm"));
        assert_eq!(out.exit, 0, "{opt} {}", out.stderr);
    }
}

#[test]
fn a_function_of_65536_diamonds_loads_and_runs() {
    let dir = tempdir("diamonds");
    let mut src = String::from("volatile unsigned g;\nunsigned f(unsigned x) {\nunsigned r = 0;\n");
    let mut want = 0u32;
    for i in 0..65536u32 {
        let (add, xor) = (i % 97 + 1, i % 89 + 3);
        src.push_str(&format!(
            "if ((x >> {}) & 1) r += {add}u; else r ^= {xor}u;\n",
            i % 31
        ));
        want ^= xor;
    }
    src.push_str("return r;\n}\nint main(void) { return (int)(f(g) & 0x3f); }\n");
    write_src(&dir, "diamonds.c", &src);
    for opt in ["-O0", "-O"] {
        must_badc(
            &dir,
            &["--target=wasm32", opt, "diamonds.c", "-o", "diamonds.wasm"],
        );
        if common::requires("node", common::node_runs()) {
            let out = run_freestanding(&dir.join("diamonds.wasm"));
            assert_eq!(out.exit, (want & 0x3f) as i32, "{opt} {}", out.stderr);
        }
    }
}

/// The flags, minimum, and maximum of the first memory `wasm` defines.
fn memory_limits(wasm: &[u8]) -> (u8, u64, Option<u64>) {
    fn uleb(b: &[u8], at: &mut usize) -> u64 {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let byte = b[*at];
            *at += 1;
            v |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return v;
            }
            shift += 7;
        }
    }
    let mut at = 8;
    while at < wasm.len() {
        let id = wasm[at];
        at += 1;
        let size = uleb(wasm, &mut at) as usize;
        if id == 5 {
            let mut p = at;
            assert!(uleb(wasm, &mut p) >= 1, "a defined memory");
            let flags = wasm[p];
            p += 1;
            let min = uleb(wasm, &mut p);
            let max = (flags & 1 != 0).then(|| uleb(wasm, &mut p));
            return (flags, min, max);
        }
        at += size;
    }
    panic!("no memory section");
}

#[test]
fn wasm64_wasi_memory_ends_at_the_four_gib_wasi_pointers_address() {
    let dir = tempdir("w64-wasi-memory");
    write_src(&dir, "m.c", "int main(void) { return 0; }\n");
    must_badc(&dir, &["-q", "--target=wasm64-wasi", "m.c", "-o", "m.wasm"]);
    let (flags, _, max) = memory_limits(&std::fs::read(dir.join("m.wasm")).unwrap());
    assert_eq!(flags & 4, 4, "a memory64 memory");
    assert_eq!(
        max,
        Some(1 << 16),
        "65536 pages: WASI Preview 1 pointers are u32"
    );
    must_badc(&dir, &["-q", "--target=wasm64", "m.c", "-o", "free.wasm"]);
    let (_, _, max) = memory_limits(&std::fs::read(dir.join("free.wasm")).unwrap());
    assert_eq!(max, None, "a freestanding memory64 module has no maximum");
    let out = run_badc(
        &dir,
        &[
            "-q",
            "--target=wasm64-wasi",
            "--max-memory=4294967296",
            "m.c",
        ],
    );
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("32-bit byte size"), "{err}");
}
