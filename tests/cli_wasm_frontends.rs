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
    let script = format!(
        r#"
        const fs = require('node:fs');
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
    if !common::requires("node", common::node_runs()) {
        return;
    }
    let free_out = run_node_js(
        &dir.join("free.wasm"),
        "console.log(inst.exports.h_entry(2));",
    );
    assert_eq!(free_out.exit, 0, "stderr: {}", free_out.stderr);
    // sum([2,3,4])=9 + 10 + 20 + 5 + size(size)=4 => 48
    assert_eq!(free_out.stdout.trim(), "48");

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
            if !common::engine_runs(&dir.join(&out_wasm)) {
                continue;
            }
            let run = run_wasi(&dir.join(&out_wasm), &["hare_app"], &[], &[]);
            assert_eq!(run.exit, 0, "{tag} stderr: {}", run.stderr);
            assert_eq!(
                run.stdout.trim(),
                format!("hare=45 out=15 sz={want_sz}"),
                "{tag} stdout mismatch"
            );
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
    let direct_run = run_wasi(&dir.join("direct.wasm"), &["direct"], &[], &[]);
    assert_eq!(direct_run.exit, 0, "stderr: {}", direct_run.stderr);
    assert_eq!(direct_run.stdout.trim(), "ok");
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

#[test]
fn jit_and_interpreter_refuse_wasm_targets_for_the_frontends() {
    let dir = tempdir("wasm-refusals");
    write_src(&dir, "r.ha", "export fn main() void = void;\n");
    let rejected: &[&[&str]] = &[
        &["--hare", "--jit", "--target=wasm32-wasi", "r.ha"],
        &["--hare", "--interp", "--target=wasm32-wasi", "r.ha"],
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
