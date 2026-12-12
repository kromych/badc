//! CLI integration tests for the Rust frontend (`--features "full rust"`).

use std::path::PathBuf;
use std::process::Command;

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
fn rust_native_exe_o0_and_opt() {
    let dir = TempDir::new("badc-cli-rust-native");
    let src = dir.join("prog.rs");
    std::fs::write(
        &src,
        r#"
macro_rules! sum {
    ($x:expr) => { $x };
    ($h:expr, $($t:expr),+) => { $h + sum!($($t),+) };
}

enum Expr {
    Lit(i32),
    Add(i32, i32),
    Scale { factor: i32, val: i32 },
}

fn eval(e: Expr) -> i32 {
    match e {
        Expr::Lit(v) => v,
        Expr::Add(a, b) => a + b,
        Expr::Scale { factor, val } => factor * val,
    }
}

fn main() -> i32 {
    let total = sum!(
        eval(Expr::Lit(5)),
        eval(Expr::Add(10, 7)),
        eval(Expr::Scale { factor: 4, val: 5 })
    );
    println!("total={}", total);
    total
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

        let run = Command::new(&bin).output().unwrap();
        assert_eq!(
            run.status.code(),
            Some(42),
            "unexpected exit status ({tag}), stdout={}, stderr={}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&run.stdout), "total=42\n");
    }
}

#[test]
fn rust_interp_and_jit() {
    let dir = TempDir::new("badc-cli-rust-jit");
    let src = dir.join("fib.rs");
    std::fs::write(
        &src,
        r#"
fn fib(n: i32) -> i32 {
    match n {
        0 => 0,
        1 => 1,
        k => fib(k - 1) + fib(k - 2),
    }
}

fn main() -> i32 {
    fib(9)
}
"#,
    )
    .unwrap();

    let interp = badc().arg("--interp").arg(&src).output().unwrap();
    assert_eq!(
        interp.status.code(),
        Some(34),
        "interp failed: {}",
        String::from_utf8_lossy(&interp.stderr)
    );

    let jit = badc().arg("--jit").arg(&src).output().unwrap();
    assert_eq!(
        jit.status.code(),
        Some(34),
        "jit failed: {}",
        String::from_utf8_lossy(&jit.stderr)
    );
}

#[test]
fn rust_multi_file_modules_and_cfg() {
    let dir = TempDir::new("badc-cli-rust-mods");
    std::fs::write(
        dir.join("helper.rs"),
        r#"
#[cfg(bonus)]
pub const EXTRA: i32 = 12;

#[cfg(not(bonus))]
pub const EXTRA: i32 = 0;

pub fn add_extra(x: i32) -> i32 {
    x + EXTRA
}
"#,
    )
    .unwrap();
    let main_rs = dir.join("main.rs");
    std::fs::write(
        &main_rs,
        r#"
mod helper;

fn main() -> i32 {
    helper::add_extra(30)
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "mods");
    let out = badc()
        .args(["--cfg", "bonus"])
        .arg(&main_rs)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "multi-file build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn rust_test_runner() {
    let dir = TempDir::new("badc-cli-rust-test");
    let src = dir.join("suite.rs");
    std::fs::write(
        &src,
        r#"
enum Kind { A(i32), B(i32) }

fn val(k: Kind) -> i32 {
    match k {
        Kind::A(x) => x + 1,
        Kind::B(x) => x * 2,
    }
}

#[test]
fn test_a() {
    assert_eq!(val(Kind::A(41)), 42);
}

#[test]
fn test_b() {
    assert_eq!(val(Kind::B(21)), 42);
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "suite");
    let out = badc()
        .arg("--rust-test")
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "badc --rust-test build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(0),
        "test runner failed: stdout={}, stderr={}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("test test_a ... ok"), "stdout: {stdout}");
    assert!(stdout.contains("test test_b ... ok"), "stdout: {stdout}");
    assert!(
        stdout.contains("test result: ok. 2 passed"),
        "stdout: {stdout}"
    );
}

#[test]
fn rust_mixed_with_c_ffi() {
    let dir = TempDir::new("badc-cli-rust-ffi");
    let c_src = dir.join("c_part.c");
    let rs_src = dir.join("rs_part.rs");
    std::fs::write(
        &c_src,
        r#"
extern int rust_double(int x);

int c_add_and_double(int a, int b) {
    return rust_double(a + b);
}
"#,
    )
    .unwrap();
    std::fs::write(
        &rs_src,
        r#"
extern "C" {
    fn c_add_and_double(a: i32, b: i32) -> i32;
}

#[no_mangle]
pub extern "C" fn rust_double(x: i32) -> i32 {
    x * 2
}

fn main() -> i32 {
    unsafe { c_add_and_double(10, 11) }
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "mixed");
    let out = badc()
        .arg(&c_src)
        .arg(&rs_src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mixed C+Rust link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn rust_compile_only_asm_and_syntax_only() {
    let dir = TempDir::new("badc-cli-rust-modes");
    let src = dir.join("lib.rs");
    std::fs::write(
        &src,
        r#"
#[no_mangle]
pub extern "C" fn add(a: i32, b: i32) -> i32 {
    a + b
}
"#,
    )
    .unwrap();

    let syn = badc().arg("-fsyntax-only").arg(&src).output().unwrap();
    assert!(
        syn.status.success(),
        "-fsyntax-only failed: {}",
        String::from_utf8_lossy(&syn.stderr)
    );

    let obj = dir.join("lib.o");
    let c_out = badc()
        .args(["-c", "-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&obj)
        .output()
        .unwrap();
    assert!(
        c_out.status.success(),
        "-c failed: {}",
        String::from_utf8_lossy(&c_out.stderr)
    );
    let bytes = std::fs::read(&obj).unwrap();
    assert!(bytes.starts_with(b"\x7fELF"));

    let asm = badc().args(["-S", "-o", "-"]).arg(&src).output().unwrap();
    assert!(
        asm.status.success(),
        "-S failed: {}",
        String::from_utf8_lossy(&asm.stderr)
    );
    assert!(String::from_utf8_lossy(&asm.stdout).contains("add"));
}

#[test]
fn rust_non_exhaustive_cli_error() {
    let dir = TempDir::new("badc-cli-rust-err");
    let src = dir.join("bad.rs");
    std::fs::write(
        &src,
        r#"
enum Dir { N, S, E, W }
fn main() -> i32 {
    let d = Dir::N;
    match d {
        Dir::N => 1,
        Dir::S => 2,
    }
}
"#,
    )
    .unwrap();

    let out = badc().arg("-fsyntax-only").arg(&src).output().unwrap();
    assert!(!out.status.success(), "expected non-exhaustive error");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("non-exhaustive") && stderr.contains("Dir::E"),
        "unexpected stderr:\n{stderr}"
    );
}

#[test]
fn rust_generics_const_generics_and_closures_native() {
    let dir = TempDir::new("badc-cli-rust-gen");
    let src = dir.join("gen.rs");
    std::fs::write(
        &src,
        r#"
enum Option<T> {
    None,
    Some(T),
}

impl<T> Option<T> {
    fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Option<U> {
        match self {
            Option::Some(v) => Option::Some(f(v)),
            Option::None => Option::None,
        }
    }

    fn unwrap_or(self, def: T) -> T {
        match self {
            Option::Some(v) => v,
            Option::None => def,
        }
    }
}

struct FixedBuf<T, const N: usize> {
    data: [T; N],
}

impl<T, const N: usize> FixedBuf<T, N> {
    fn fold<A, F: FnMut(A, T) -> A>(&self, mut acc: A, mut f: F) -> A {
        let mut i: usize = 0;
        while i < N {
            acc = f(acc, self.data[i]);
            i += 1;
        }
        acc
    }
}

fn make_adder(k: i32) -> impl Fn(i32) -> i32 {
    move |x| x + k
}

fn main() -> i32 {
    let buf = FixedBuf { data: [2, 4, 6, 8] };
    let sum = buf.fold(0, |a, x| a + x);
    let add = make_adder(2);
    let ans = Option::Some(sum).map(|v| add(v * 2)).unwrap_or(0);
    println!("ans={}", ans);
    ans
}
"#,
    )
    .unwrap();

    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("gen_{tag}"));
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
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(
            run.status.code(),
            Some(42),
            "unexpected exit status ({tag}), stdout={}, stderr={}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&run.stdout), "ans=42\n");
    }
}

#[test]
fn rust_extern_multi_crate_traits_and_formatting() {
    let dir = TempDir::new("badc-cli-rust-extern");
    let defn_dir = dir.join("defn");
    std::fs::create_dir_all(&defn_dir).unwrap();
    std::fs::write(
        defn_dir.join("types.rs"),
        r#"
pub trait OpInfo {
    fn name(&self) -> &'static str;
    fn code(&self) -> u32;
}
"#,
    )
    .unwrap();
    let defn_lib = defn_dir.join("lib.rs");
    std::fs::write(
        &defn_lib,
        r#"
#![no_std]
pub mod types;

bitflags! {
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct OpFlags: u32 {
        const COND = 1 << 0;
        const BRANCH = 1 << 1;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Desc {
    pub mnemonic: &'static str,
    pub flags: OpFlags,
}
"#,
    )
    .unwrap();

    let main_rs = dir.join("main.rs");
    std::fs::write(
        &main_rs,
        r#"
use core::fmt::{Display, Formatter, Result as FmtResult, Write};
use defn::types::OpInfo;
use defn::{Desc, OpFlags};

struct StrBuf {
    data: [u8; 64],
    len: usize,
}

impl StrBuf {
    fn new() -> Self {
        Self { data: [0u8; 64], len: 0 }
    }
    fn eq_str(&self, s: &str) -> bool {
        let sb = s.as_bytes();
        if self.len != sb.len() {
            return false;
        }
        let mut i: usize = 0;
        while i < self.len {
            if self.data[i] != sb[i] {
                return false;
            }
            i += 1;
        }
        true
    }
}

impl Write for StrBuf {
    fn write_str(&mut self, s: &str) -> FmtResult {
        let sb = s.as_bytes();
        let mut i: usize = 0;
        while i < sb.len() && self.len < 64 {
            self.data[self.len] = sb[i];
            self.len += 1;
            i += 1;
        }
        Ok(())
    }
}

const DESC_B: Desc = Desc {
    mnemonic: "b.eq",
    flags: OpFlags::from_bits_retain(OpFlags::COND.bits() | OpFlags::BRANCH.bits()),
};

struct Op {
    desc: &'static Desc,
    raw: u32,
}

impl OpInfo for Op {
    fn name(&self) -> &'static str {
        self.desc.mnemonic
    }
    fn code(&self) -> u32 {
        self.raw
    }
}

impl Display for Op {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        write!(f, "{}:{:#010x}", self.name(), self.code())
    }
}

fn main() -> i32 {
    let op = Op { desc: &DESC_B, raw: 0x54000000 };
    assert!(op.desc.flags.contains(OpFlags::COND));
    assert!(op.desc.flags.contains(OpFlags::BRANCH));
    let mut b = StrBuf::new();
    write!(&mut b, "{}", op).unwrap();
    assert!(b.eq_str("b.eq:0x54000000"));
    42
}
"#,
    )
    .unwrap();

    let extern_arg = format!("defn={}", defn_lib.display());
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("ext_{tag}"));
        let out = badc()
            .args(&extra)
            .args(["--extern", &extern_arg])
            .arg(&main_rs)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc --extern ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(42));
    }
}

#[test]
fn rust_cross_crate_macro_export_dollar_crate_and_include() {
    let dir = TempDir::new("badc-cli-rust-xmacro");
    let lib_dir = dir.join("maclib");
    let out_dir = dir.join("gen_out");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    // Generated file loaded via `include!(concat!(env!("OUT_DIR"), "/extra.rs"))`.
    std::fs::write(
        out_dir.join("extra.rs"),
        r#"
pub const GENERATED_BIAS: i32 = 12;
"#,
    )
    .unwrap();

    // Child module loaded via `#[macro_use] mod helper;`.
    std::fs::write(
        lib_dir.join("helper.rs"),
        r#"
#[macro_export]
macro_rules! __make_inner {
    ($Name:ident, $val:expr) => {
        const _: () = {
            pub struct Hidden(pub i32);
            impl $crate::HasInner for $Name {
                type Inner = Hidden;
            }
            impl $Name {
                pub const fn new() -> Self {
                    Self(Hidden($val + $crate::GENERATED_BIAS))
                }
                pub const fn get(&self) -> i32 {
                    self.0.0
                }
            }
        };
    };
}
"#,
    )
    .unwrap();

    // Extern crate exporting `$crate`-hygienic and `local_inner_macros` macros, plus a
    // `#[cfg(test)]` block that must NOT be compiled when a downstream crate runs `--rust-test`.
    let lib_rs = lib_dir.join("lib.rs");
    std::fs::write(
        &lib_rs,
        r#"
include!(concat!(env!("OUT_DIR"), "/extra.rs"));

pub trait HasInner {
    type Inner;
}

#[macro_use]
mod helper;

#[macro_export(local_inner_macros)]
macro_rules! define_box {
    ($Name:ident = $val:expr) => {
        pub struct $Name(<$Name as $crate::HasInner>::Inner);
        __make_inner!($Name, $val);
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn dep_internal_test_must_not_run() {
        nonexistent_macro!();
    }
}
"#,
    )
    .unwrap();

    // Primary crate importing and invoking the extern crate's macros twice in the same module
    // (verifying `const _: () = { struct Hidden; }` scopes do not collide).
    let main_rs = dir.join("main.rs");
    std::fs::write(
        &main_rs,
        r#"
use maclib::define_box;

define_box!(Alpha = 10);
define_box!(Beta = 8);

#[test]
fn check_cross_crate_macros() {
    let a = Alpha::new();
    let b = Beta::new();
    // (10 + 12) + (8 + 12) = 42
    assert_eq!(a.get() + b.get(), 42);
}

fn main() -> i32 {
    Alpha::new().get() + Beta::new().get()
}
"#,
    )
    .unwrap();

    let extern_arg = format!("maclib={}", lib_rs.display());

    // 1. Native executable build + run at -O --verify-ssa.
    let bin = exe_path(&dir, "xmacro_bin");
    let out = badc()
        .env("OUT_DIR", &out_dir)
        .args(["-O", "--verify-ssa", "--extern", &extern_arg])
        .arg(&main_rs)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "xmacro build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));

    // 2. `--rust-test` on primary crate must pass without activating `#[cfg(test)]` in `maclib`.
    let test_bin = exe_path(&dir, "xmacro_test");
    let tout = badc()
        .env("OUT_DIR", &out_dir)
        .args(["--rust-test", "--extern", &extern_arg])
        .arg(&main_rs)
        .arg("-o")
        .arg(&test_bin)
        .output()
        .unwrap();
    assert!(
        tout.status.success(),
        "xmacro --rust-test build failed:\n{}",
        String::from_utf8_lossy(&tout.stderr)
    );
    let trun = Command::new(&test_bin).output().unwrap();
    assert_eq!(trun.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&trun.stdout);
    assert!(
        stdout.contains("test check_cross_crate_macros ... ok"),
        "unexpected test stdout:\n{stdout}"
    );
}

#[test]
fn rust_test_should_panic_ignore_and_result() {
    let dir = TempDir::new("badc-cli-rust-test-attrs");
    let src = dir.join("attrs.rs");
    std::fs::write(
        &src,
        r#"
#[test]
fn ok_plain() {
    assert_eq!(2 + 2, 4);
}

#[test]
fn ok_result() -> Result<(), &'static str> {
    Ok(())
}

#[test]
#[should_panic]
fn panics_as_expected() {
    panic!("boom");
}

#[test]
#[should_panic(expected = "specific reason")]
fn panics_with_expected_msg() {
    panic!("failed for specific reason here");
}

#[test]
#[ignore]
fn skipped_test() {
    panic!("must not run");
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "attrs_test");
    let out = badc()
        .args(["--rust-test", "-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "--rust-test build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(0),
        "test runner failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("test ok_plain ... ok"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("test ok_result ... ok"),
        "stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("test panics_as_expected - should panic ... ok"),
        "stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("test panics_with_expected_msg - should panic ... ok"),
        "stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("test skipped_test ... ignored"),
        "stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("test result: ok. 4 passed"),
        "stdout:\n{stdout}"
    );
}

#[test]
fn cli_rust_unbounded_stderr_eprint() {
    let dir = TempDir::new("badc-cli-rust-unbounded-stderr");
    let src = dir.join("stderr_long.rs");
    std::fs::write(
        &src,
        r#"
fn main() {
    let big = "A".repeat(800) + "END_REF";
    let rbig: &String = &big;
    eprint!("{rbig}");
    eprintln!("|FMT:{}|END_FMT", big);
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("stderr_long_{tag}"));
        let out = badc()
            .args(&flags)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "build ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(0));
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(
            stderr.contains("END_REF"),
            "stderr ({tag}) truncated: len={}",
            stderr.len()
        );
        assert!(
            stderr.contains("END_FMT"),
            "stderr ({tag}) truncated: len={}",
            stderr.len()
        );
        assert_eq!(
            stderr.len(),
            807 + 5 + 807 + 9,
            "stderr ({tag}) length mismatch"
        );
    }
}

#[test]
fn rust_multithreaded_scope_tls_atomics_and_mpsc() {
    let dir = TempDir::new("badc-cli-rust-mt");
    let src = dir.join("mt.rs");
    std::fs::write(
        &src,
        r#"
use std::cell::{Cell, RefCell};
use std::sync::{Arc, Barrier, Mutex, OnceLock, RwLock, mpsc};
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    static WORKER_ID: Cell<usize> = const { Cell::new(0) };
    static WORKER_LOG: RefCell<Vec<usize>> = RefCell::new(Vec::new());
}

fn main() {
    let workers: usize = 8;
    let iters: usize = 25_000;
    let atomic_sum = AtomicUsize::new(0);
    let mtx = Mutex::new(0usize);
    let rw = RwLock::new(0usize);
    let once_val: OnceLock<usize> = OnceLock::new();
    let once_runs = AtomicUsize::new(0);
    let barrier = Barrier::new(workers);
    let shared_arc = Arc::new(AtomicUsize::new(0));

    // 1. std::thread::scope + Builder::spawn_scoped + mpsc + atomics + Mutex + RwLock + TLS.
    let (tx, rx) = mpsc::channel::<(usize, usize)>();
    let cursor = AtomicUsize::new(0);
    let total_tasks: usize = 64;

    std::thread::scope(|s| {
        for wid in 1..=workers {
            let tx = tx.clone();
            let atomic_sum = &atomic_sum;
            let mtx = &mtx;
            let rw = &rw;
            let once_val = &once_val;
            let once_runs = &once_runs;
            let barrier = &barrier;
            let cursor = &cursor;
            let arc = Arc::clone(&shared_arc);

            std::thread::Builder::new()
                .stack_size(2 * 1024 * 1024)
                .spawn_scoped(s, move || {
                    // Per-thread TLS isolation: set unique id, sync at barrier, verify no cross-thread clobber.
                    WORKER_ID.set(wid);
                    WORKER_LOG.with_borrow_mut(|v| {
                        v.push(wid * 10);
                        v.push(wid * 10 + 1);
                    });
                    let _ = barrier.wait();
                    assert_eq!(WORKER_ID.get(), wid);
                    WORKER_LOG.with_borrow(|v| {
                        assert_eq!(v.len(), 2);
                        assert_eq!(v[0], wid * 10);
                        assert_eq!(v[1], wid * 10 + 1);
                    });

                    // OnceLock race across all workers: initializer runs exactly once.
                    let v = *once_val.get_or_init(|| {
                        once_runs.fetch_add(1, Ordering::SeqCst);
                        777
                    });
                    assert_eq!(v, 777);

                    // Heavy atomic + Arc contention.
                    let mut i: usize = 0;
                    while i < iters {
                        atomic_sum.fetch_add(1, Ordering::Relaxed);
                        let local_arc = Arc::clone(&arc);
                        local_arc.fetch_add(1, Ordering::Relaxed);
                        drop(local_arc);
                        i += 1;
                    }

                    // Mutex + RwLock contention.
                    let mut j: usize = 0;
                    while j < 500 {
                        {
                            let mut g = mtx.lock().unwrap();
                            *g += 1;
                        }
                        {
                            let mut w = rw.write().unwrap();
                            *w += 1;
                        }
                        j += 1;
                    }

                    // Pull work off shared atomic cursor and send via mpsc (mirrors badc compile driver).
                    loop {
                        let idx = cursor.fetch_add(1, Ordering::Relaxed);
                        if idx >= total_tasks {
                            break;
                        }
                        tx.send((idx, idx * idx)).unwrap();
                    }
                    assert_eq!(WORKER_ID.get(), wid);
                })
                .expect("spawn_scoped");
        }
        drop(tx);
        let mut results = vec![0usize; total_tasks];
        let mut got: usize = 0;
        for (idx, sq) in rx {
            results[idx] = sq;
            got += 1;
        }
        assert_eq!(got, total_tasks);
        for i in 0..total_tasks {
            assert_eq!(results[i], i * i);
        }
    });

    assert_eq!(WORKER_ID.get(), 0);
    assert_eq!(atomic_sum.load(Ordering::SeqCst), workers * iters);
    assert_eq!(shared_arc.load(Ordering::SeqCst), workers * iters);
    assert_eq!(Arc::strong_count(&shared_arc), 1);
    assert_eq!(*mtx.lock().unwrap(), workers * 500);
    assert_eq!(*rw.read().unwrap(), workers * 500);
    assert_eq!(once_runs.load(Ordering::SeqCst), 1);

    // 2. scope.spawn returning values via ScopedJoinHandle::join (mirrors native_link/on_demand).
    let outs: Vec<usize> = std::thread::scope(|s| {
        let mut handles: Vec<std::thread::ScopedJoinHandle<usize>> = Vec::new();
        for k in 0..8usize {
            handles.push(s.spawn(move || (k + 1) * 100));
        }
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(outs.as_slice(), &[100, 200, 300, 400, 500, 600, 700, 800]);
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("mt_{tag}"));
        let out = badc()
            .args(&flags)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "build ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert!(
            run.status.success(),
            "mt ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}
