//! CLI integration tests for C3 (`.c3` / `.c3i`) compilation, execution,
//! multi-module imports, and mixed C + C3 single-command linking.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

mod common;
use common::TempDir;

fn badc() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_badc"));
    cmd.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
    cmd
}

fn exe_path(dir: &std::path::Path, stem: &str) -> PathBuf {
    if cfg!(windows) {
        dir.join(format!("{stem}.exe"))
    } else {
        dir.join(stem)
    }
}

#[test]
fn c3_native_exe_o0_and_opt() {
    let dir = TempDir::new("badc-cli-c3-native");
    let src = dir.join("prog.c3");
    std::fs::write(
        &src,
        r#"
        import std::io;

        faultdef BAD_INPUT;

        fn int? double_pos(int x) {
            if (x < 0) return BAD_INPUT?;
            return x * 2;
        }

        fn int main(String[] args) {
            int n = (int)args.len;
            int v = double_pos(20) ?? 0;
            int e = double_pos(-3) ?? 2;
            io::printfn("res=%d argc=%d", v + e, n);
            return v + e + n;
        }
        "#,
    )
    .unwrap();

    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("prog_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );

        let run = Command::new(&bin).args(["alpha", "beta"]).output().unwrap();
        assert_eq!(
            run.status.code(),
            Some(45),
            "unexpected exit status ({tag}), stdout={}, stderr={}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        let stdout = String::from_utf8_lossy(&run.stdout);
        assert!(
            stdout.contains("res=42 argc=3"),
            "unexpected stdout ({tag}): {stdout:?}"
        );
    }
}

#[test]
fn c3_jit_interp_and_stdin() {
    let dir = TempDir::new("badc-cli-c3-jit");
    let src = dir.join("calc.c3");
    std::fs::write(
        &src,
        r#"
        fn int main(String[] args) {
            return 30 + (int)args.len;
        }
        "#,
    )
    .unwrap();

    let jit = badc()
        .args(["--jit", "-O", "--verify-ssa"])
        .arg(&src)
        .args(["one", "two"])
        .output()
        .unwrap();
    assert_eq!(
        jit.status.code(),
        Some(33),
        "jit failed: {}",
        String::from_utf8_lossy(&jit.stderr)
    );

    let interp = badc()
        .arg("--interp")
        .arg(&src)
        .args(["one"])
        .output()
        .unwrap();
    assert_eq!(
        interp.status.code(),
        Some(32),
        "interp failed: {}",
        String::from_utf8_lossy(&interp.stderr)
    );

    // `-x c3 -` reading C3 source from stdin
    let mut child = badc()
        .args(["--interp", "-x", "c3", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"fn int main() => 27;\n")
        .unwrap();
    let stdin_out = child.wait_with_output().unwrap();
    assert_eq!(
        stdin_out.status.code(),
        Some(27),
        "stdin failed: {}",
        String::from_utf8_lossy(&stdin_out.stderr)
    );
}

#[test]
fn c3_mixed_with_c_single_command_link() {
    let dir = TempDir::new("badc-cli-c3-mixed");
    let c_file = dir.join("chelper.c");
    let c3_file = dir.join("main.c3");

    std::fs::write(
        &c_file,
        r#"
        extern int c3_triple(int x);

        int c_combine(int a, int b) {
            return c3_triple(a) + b;
        }
        "#,
    )
    .unwrap();

    std::fs::write(
        &c3_file,
        r#"
        extern fn int c_combine(int a, int b);

        fn int c3_triple(int x) @export("c3_triple") {
            return x * 3;
        }

        fn int main() {
            return c_combine(12, 6);
        }
        "#,
    )
    .unwrap();

    let bin = exe_path(&dir, "mixed");
    let out = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&c3_file)
        .arg(&c_file)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mixed C+C3 link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn c3_multi_module_include_discovery_and_flags() {
    let dir = TempDir::new("badc-cli-c3-modules");
    let lib_dir = dir.join("libs");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::write(
        lib_dir.join("geom.c3"),
        r#"
        module geom;
        struct Rect { int w; int h; }
        fn int Rect.area(&self) => self.w * self.h;
        "#,
    )
    .unwrap();
    let app = dir.join("app.c3");
    std::fs::write(
        &app,
        r#"
        module app;
        import geom;
        fn int main() {
            Rect r = { 6, 7 };
            return r.area();
        }
        "#,
    )
    .unwrap();

    // -fsyntax-only
    let syn = badc()
        .args(["-fsyntax-only", "--c3-no-stdlib", "--c3-no-checks", "-I"])
        .arg(&lib_dir)
        .arg(&app)
        .output()
        .unwrap();
    assert!(
        syn.status.success(),
        "-fsyntax-only failed: {}",
        String::from_utf8_lossy(&syn.stderr)
    );

    // -c and -S
    let obj = dir.join("app.o");
    let c_out = badc()
        .args(["-c", "-I"])
        .arg(&lib_dir)
        .arg(&app)
        .arg("-o")
        .arg(&obj)
        .output()
        .unwrap();
    assert!(
        c_out.status.success(),
        "-c failed: {}",
        String::from_utf8_lossy(&c_out.stderr)
    );
    assert!(std::fs::read(&obj).unwrap().starts_with(b"\x7fELF"));

    let asm_out = badc()
        .args(["-S", "-o", "-", "-I"])
        .arg(&lib_dir)
        .arg(&app)
        .output()
        .unwrap();
    assert!(
        asm_out.status.success(),
        "-S failed: {}",
        String::from_utf8_lossy(&asm_out.stderr)
    );
    assert!(!asm_out.stdout.is_empty());

    // Link & run discovered module
    let bin = exe_path(&dir, "app");
    let link = badc()
        .arg("-I")
        .arg(&lib_dir)
        .arg(&app)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "link failed: {}",
        String::from_utf8_lossy(&link.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn c3_cross_target_object_emit_and_error_reporting() {
    let dir = TempDir::new("badc-cli-c3-cross");
    let src = dir.join("ok.c3");
    std::fs::write(&src, "fn int add(int a, int b) @export => a + b;\n").unwrap();

    for target in [
        "macos-aarch64",
        "linux-x64",
        "linux-aarch64",
        "windows-x64",
        "windows-arm64",
    ] {
        let obj = dir.join(format!("ok_{target}.o"));
        let out = badc()
            .args(["-c", "-O", "--verify-ssa", &format!("--target={target}")])
            .arg(&src)
            .arg("-o")
            .arg(&obj)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "-c --target={target} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(std::fs::read(&obj).unwrap().starts_with(b"\x7fELF"));
    }

    let bad = dir.join("bad.c3");
    std::fs::write(&bad, "fn int main() {\n    return unknown_sym;\n}\n").unwrap();
    let err = badc().args(["-fsyntax-only"]).arg(&bad).output().unwrap();
    assert!(!err.status.success());
    let stderr = String::from_utf8_lossy(&err.stderr);
    assert!(stderr.contains("error:"), "expected diagnostic: {stderr}");
}

#[test]
fn c3_tlocal_and_archive_link() {
    let dir = TempDir::new("badc-cli-c3-tls-ar");
    let lib_src = dir.join("counter.c3");
    std::fs::write(
        &lib_src,
        r#"
        module counter;
        tlocal int tl_val = 15;
        fn int bump_tls(int delta) @export("bump_tls") {
            tl_val += delta;
            return tl_val;
        }
        "#,
    )
    .unwrap();
    let archive = dir.join("libcounter.a");
    let ar_out = badc()
        .args(["--ar", "-O", "--verify-ssa"])
        .arg(&lib_src)
        .arg("-o")
        .arg(&archive)
        .output()
        .unwrap();
    assert!(
        ar_out.status.success(),
        "--ar failed:\n{}",
        String::from_utf8_lossy(&ar_out.stderr)
    );

    let main_src = dir.join("main.c3");
    std::fs::write(
        &main_src,
        r#"
        extern fn int bump_tls(int delta);
        fn int main() {
            int a = bump_tls(5);
            int b = bump_tls(22);
            return b - (a - 20);
        }
        "#,
    )
    .unwrap();
    let bin = exe_path(&dir, "tls_app");
    let link_out = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&main_src)
        .arg(&archive)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link_out.status.success(),
        "archive link failed:\n{}",
        String::from_utf8_lossy(&link_out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}
