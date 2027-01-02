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

fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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

fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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

fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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
unsafe extern "C" {
    fn c_add_and_double(a: i32, b: i32) -> i32;
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_double(x: i32) -> i32 {
    x * 2
}

fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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

/// The conventions of C for vectors and for values that consist of several scalars, against the
/// C frontend. The expected output is that of rustc and clang, or gcc.
#[test]
fn aggregates_cross_to_c_functions_by_value() {
    let dir = TempDir::new("badc-cli-rust-c-values");
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cli_rust/c_values");
    let lines = |text: &str| text.replace("\r\n", "\n");
    for name in ["values", "vectors"] {
        let expected = sources.join(name).with_extension("out");
        let expected = lines(&std::fs::read_to_string(expected).unwrap());
        for flags in [&[][..], &["-O"]] {
            let bin = exe_path(&dir, name);
            let files = ["rs", "c"].map(|kind| sources.join(name).with_extension(kind));
            let mut build = badc();
            build.args(["--edition", "2024"]).args(flags).args(files);
            let out = build.arg("-o").arg(&bin).output().unwrap();
            let errors = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{errors}");
            let run = Command::new(&bin).output().unwrap();
            let printed = lines(&String::from_utf8_lossy(&run.stdout));
            assert_eq!(printed, expected, "{name} {flags:?}");
        }
    }
}

#[test]
fn rust_compile_only_asm_and_syntax_only() {
    let dir = TempDir::new("badc-cli-rust-modes");
    let src = dir.join("lib.rs");
    std::fs::write(
        &src,
        r#"
#[unsafe(no_mangle)]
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

/// Without a `main`, what others can use of the file is a part of the object, although nothing in
/// it does.
#[test]
fn an_object_of_a_file_without_an_entry() {
    let dir = TempDir::new("badc-rust-no-entry");
    let src = dir.join("parts.rs");
    let text = r#"
pub static COUNT: u8 = 1;
static HIDDEN: [fn() -> u8; 1] = [one];
fn one() -> u8 { static INNER: u32 = 9; 1 }
pub mod inner {
    pub static DEEP: &[u8] = &[1, 2];
    pub static LOCK: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
    thread_local!(static LOCAL: u8 = 3);
}
unsafe extern "C" { static elsewhere: u8; }
#[unsafe(no_mangle)]
pub extern "C" fn seven() -> i32 { 7 }
"#;
    std::fs::write(&src, text).unwrap();
    let main = dir.join("main.c");
    std::fs::write(&main, "int seven(void); int main(void) { return seven(); }").unwrap();
    for level in ["-O0", "-O"] {
        let object = dir.join("parts.o");
        let exe = exe_path(&dir, "parts");
        let mut compile = badc();
        compile.args(["-c", level, "-o"]).arg(&object).arg(&src);
        let mut link = badc();
        link.arg("-o").arg(&exe).args([&main, &object]);
        for mut command in [compile, link] {
            let out = command.output().unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        assert_eq!(Command::new(&exe).status().unwrap().code(), Some(7));
    }
}

/// The names of the functions in the listing of `src`.
fn listed_functions(src: &std::path::Path, options: &[&str]) -> Vec<String> {
    let args = ["-S", "-o", "-"];
    let out = badc().args(options).args(args).arg(src).output().unwrap();
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{options:?}: {errors}");
    let text = String::from_utf8_lossy(&out.stdout);
    let labels = text.lines().filter_map(|l| l.strip_suffix(':'));
    let labels = labels.filter(|l| !l.starts_with(['.', ' ', '\t']));
    labels.map(String::from).collect()
}

/// The object of a library has the public functions and what they need. How a panic goes on is
/// not a part of that if there is none.
#[test]
fn the_object_of_a_library_has_its_public_functions() {
    const LARGEST: &str = "pub fn largest(x: &[f64]) -> f64 {
        let mut m = f64::MIN;
        for &v in x { if v > m { m = v; } }
        m
    }";
    const SQUARE: &str = "#[unsafe(no_mangle)] pub fn square(num: i32) -> i32 { num * num }";
    let dir = TempDir::new("badc-rust-public");
    for (file, text, name) in [
        ("largest.rs", LARGEST, "_RNvC7largest7largest"),
        ("square.rs", SQUARE, "square"),
    ] {
        let src = dir.join(file);
        std::fs::write(&src, text).unwrap();
        for target in ["linux-x64", "linux-aarch64", "windows-x64", "macos-aarch64"] {
            let target = format!("--target={target}");
            for panics in ["--rust-panic=unwind", "--rust-panic=abort"] {
                let found = listed_functions(&src, &["-O", &target, panics]);
                assert_eq!(found, [name], "{target} {panics}");
            }
        }
        let found = listed_functions(&src, &["-O0"]);
        assert!(found.iter().any(|f| f == name), "{found:?}");
    }
    let src = dir.join("largest.rs");
    let found = listed_functions(&src, &["-O", "--crate-name", "other"]);
    assert_eq!(found, ["_RNvC5other7largest"]);
}

/// Each object has its own instances of the library, and of the functions of other crates, which
/// it does not give a symbol. Each finds the frames of its own functions when a panic leaves them.
#[test]
fn objects_of_libraries_are_linked_into_one_program() {
    let dir = TempDir::new("badc-rust-libraries");
    let files = [
        ("dep.rs", "pub fn twice(x: u32) -> u32 { x * 2 } pub static TEN: u32 = 10;"),
        (
            "one.rs",
            "pub use dep::{TEN, twice};
            pub fn add(a: u32, b: u32) -> u32 { twice(a) + b + std::env::args().count() as u32 }
            #[unsafe(no_mangle)] pub extern \"C\" fn caught(a: u32) -> u32 {
                std::panic::catch_unwind(|| if a > 3 { panic!(\"{a}\") } else { a }).unwrap_or(50)
            }",
        ),
        (
            "two.rs",
            "pub use dep::{TEN, twice};
            pub struct Count(u32);
            impl Count { pub fn start() -> u32 { Count(TEN).next() } fn next(self) -> u32 { self.0 + 1 } }
            pub static LIMIT: u32 = 7;",
        ),
        (
            "main.c",
            "extern unsigned _RNvC3one3add(unsigned, unsigned), caught(unsigned);
            extern unsigned _RNvMC3twoNtC3two5Count5start(void);
            extern const unsigned _RNvC3two5LIMIT;
            int main(void) {
                if (_RNvC3one3add(4, 1) < 9) return 1;
                if (caught(3) != 3 || caught(4) != 50) return 2;
                if (_RNvMC3twoNtC3two5Count5start() != 11) return 3;
                return _RNvC3two5LIMIT;
            }",
        ),
        (
            "main.rs",
            "unsafe extern \"C\" { safe fn caught(a: u32) -> u32; }
            unsafe extern \"Rust\" {
                #[link_name = \"_RNvC3one3add\"] safe fn add(a: u32, b: u32) -> u32;
                #[link_name = \"_RNvC3two5LIMIT\"] safe static LIMIT: u32;
            }
            fn main() -> std::process::ExitCode {
                let own = std::panic::catch_unwind(|| panic!(\"own\")).is_err();
                let is_right = own && add(4, 1) >= 9 && caught(4) == 50;
                std::process::ExitCode::from(if is_right { LIMIT as u8 } else { 1 })
            }",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let run = |command: &mut Command| {
        let out = command.current_dir(&dir).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{command:?}: {errors}");
    };
    let dep = format!("dep={}", dir.join("dep.rs").display());
    for level in ["-O0", "-O"] {
        for name in ["one", "two"] {
            let (object, src) = (format!("{name}.o"), format!("{name}.rs"));
            run(badc().args(["-c", level, "--extern", &dep, "-o", &object, &src]));
            let found = listed_functions(&dir.join(&src), &[level, "--extern", &dep]);
            assert!(!found.iter().any(|f| f == "_RNvC3dep5twice"), "{found:?}");
        }
        for main in ["main.c", "main.rs"] {
            let exe = exe_path(&dir, "program");
            run(badc().args([level, main, "one.o", "two.o", "-o"]).arg(&exe));
            let out = Command::new(&exe).output().unwrap();
            let errors = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(7), "{level} {main}: {errors}");
        }
    }
}

/// A shared library gives others the functions with a symbol of their own. It has the public ones
/// if it exports all.
#[test]
fn a_shared_library_exports_what_the_program_says() {
    let dir = TempDir::new("badc-rust-shared");
    let src = dir.join("parts.rs");
    let text = "pub fn open() -> u32 { 1 } #[unsafe(no_mangle)] pub extern \"C\" fn named() {}";
    std::fs::write(&src, text).unwrap();
    let image = dir.join("parts.so");
    for (options, has_open) in [
        (&["-shared"][..], false),
        (&["-shared", "--export-all"], true),
    ] {
        let mut link = badc();
        link.args(["-O", "--target=linux-x64"]).args(options);
        let out = link.arg("-o").arg(&image).arg(&src).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{errors}");
        let bytes = std::fs::read(&image).unwrap();
        let has = |name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
        assert!(has("named"), "{options:?}");
        assert_eq!(has("_RNvC5parts4open"), has_open, "{options:?}");
    }
}

/// The unwinder in an object is its own: two objects with one are linked into a program.
#[test]
fn objects_that_catch_panics_are_linked_into_one_program() {
    let dir = TempDir::new("badc-rust-catching");
    for name in ["one", "two"] {
        let text = format!(
            "#[unsafe(no_mangle)] pub extern \"C\" fn {name}(a: u32) -> u32 {{
                std::panic::catch_unwind(|| if a > 3 {{ panic!() }} else {{ a }}).unwrap_or(50)
            }}"
        );
        std::fs::write(dir.join(format!("{name}.rs")), text).unwrap();
    }
    let main = "extern unsigned one(unsigned), two(unsigned);
        int main(void) { return one(3) + one(4) + two(2) + two(5); }";
    std::fs::write(dir.join("main.c"), main).unwrap();
    for level in ["-O0", "-O"] {
        for args in [
            &["-c", "-o", "one.o", "one.rs"][..],
            &["-c", "-o", "two.o", "two.rs"],
            &["-o", "program.exe", "main.c", "one.o", "two.o"],
        ] {
            let out = badc().current_dir(&dir).arg(level).args(args).output();
            let out = out.unwrap();
            let errors = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{level} {args:?}: {errors}");
        }
        let status = Command::new(dir.join("program.exe")).status().unwrap();
        assert_eq!(status.code(), Some(105), "{level}");
    }
}

/// A panic finds the frames of a program that starts without `lang_start`, whose function would
/// come after the table of the frames.
#[test]
fn a_panic_is_caught_in_a_program_with_an_exported_main() {
    let dir = TempDir::new("badc-rust-no-main");
    let src = dir.join("program.rs");
    let text = "#![no_main]
#[unsafe(no_mangle)] pub extern \"C\" fn main() -> i32 {
    if std::panic::catch_unwind(|| panic!()).is_err() { 7 } else { 1 }
}";
    std::fs::write(&src, text).unwrap();
    for level in ["-O0", "-O"] {
        let exe = exe_path(&dir, "program");
        let out = badc().args([level, "-o"]).arg(&exe).arg(&src).output();
        let out = out.unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{errors}");
        let out = Command::new(&exe).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(7), "{level}: {errors}");
    }
}

/// A program of the firmware without `std`: what `cfg` says of the target, the ABI `efiapi`,
/// and the functions that the compiler calls for copies.
#[test]
fn a_program_for_uefi() {
    const PROGRAM: &str = r#"
#![no_std]
#![no_main]
#[cfg(not(all(target_os = "uefi", not(unix), not(windows), panic = "abort")))]
compile_error!("what the target is");
#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
compile_error!("the vector registers");
#[panic_handler]
fn panicked(_: &core::panic::PanicInfo) -> ! { loop {} }
#[derive(Clone, Copy)]
struct Big([u64; 300]);
#[inline(never)]
fn next(b: &Big) -> Big { let mut n = *b; n.0[7] += 1; n }
#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: usize, table: *mut Big) -> usize {
    let big = next(unsafe { &*table });
    unsafe { *table = big };
    image + big.0[7] as usize
}
"#;
    let dir = TempDir::new("badc-cli-rust-uefi");
    let src = dir.join("app.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    for target in ["uefi-x64", "uefi-aarch64"] {
        let app = dir.join(format!("{target}.efi"));
        let target = format!("--target={target}");
        let args = ["--edition", "2024", "-O", "--rust-panic=abort", &target];
        let out = badc()
            .args(args)
            .arg("-o")
            .arg(&app)
            .arg(&src)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(std::fs::read(&app).unwrap().starts_with(b"MZ"));
    }
}

/// A function hands a large argument on where it is, and a large result is built in the memory
/// that it is for: no function here copies the value or has a frame for it.
#[test]
fn large_values_are_passed_and_built_in_place() {
    const PROGRAM: &str = r#"
pub struct Big { a: [u64; 500], b: u64 }
impl Default for Big {
    #[inline(never)]
    fn default() -> Big { Big { a: [0; 500], b: 1 } }
}
#[inline(never)]
fn take(b: Big) -> u64 { b.a[3] + b.b }
#[inline(never)]
#[unsafe(export_name = "pass")]
pub fn pass(b: Big) -> u64 { take(b) }
#[inline(never)]
#[unsafe(export_name = "make")]
pub fn make(n: u64) -> Big { let mut x = Big::default(); x.b = n; x }
#[inline(never)]
#[unsafe(export_name = "wrap")]
pub fn wrap(n: u64) -> Option<Big> { if n > 3 { Some(make(n)) } else { None } }
#[inline(never)]
#[unsafe(export_name = "boxed")]
pub fn boxed() -> Box<Big> { Box::default() }
const TABLE: Big = Big { a: { let mut a = [3; 500]; a[1] = 4; a }, b: 2 };
#[unsafe(export_name = "look")]
pub fn look(i: usize) -> u64 { TABLE.a[i] + TABLE.b }
fn main() {}
"#;
    let dir = TempDir::new("badc-cli-rust-large");
    let src = dir.join("l.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    for target in ["linux-x64", "linux-aarch64", "windows-x64"] {
        let target = format!("--target={target}");
        let args = ["--edition", "2024", "-O", &target, "-S", "-o", "-"];
        let out = badc().args(args).arg(&src).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        for name in ["pass", "make", "wrap", "boxed", "look"] {
            let label = format!("{name}:");
            let body = text.lines().skip_while(|l| l.trim() != label).skip(1);
            let body: Vec<&str> = body
                .take_while(|l| !l.ends_with(':') || l.starts_with('.'))
                .filter(|l| !l.contains("nop"))
                .collect();
            // The copies and the frames of values with 4008 bytes.
            let is_large = |l: &&str| {
                ["4008", "0xfa8", "501", "0x1f5"]
                    .iter()
                    .any(|n| l.contains(n))
            };
            assert!(
                !body.is_empty() && body.len() < 60,
                "{target} {name}: {body:#?}"
            );
            assert!(
                !body.iter().any(is_large) || name == "boxed",
                "{target} {name}: {body:#?}"
            );
        }
    }
}

/// The vector functions of x86-64 are single instructions on registers, also through functions of
/// the program that are inlined: nothing here goes through the stack.
#[test]
fn vector_functions_are_instructions_on_registers() {
    const PROGRAM: &str = r#"
use std::arch::x86_64::*;
#[target_feature(enable = "sse2")]
fn rotate<const N: i32, const M: i32>(a: __m128i) -> __m128i {
    _mm_or_si128(_mm_slli_epi32::<N>(a), _mm_srli_epi32::<M>(a))
}
#[target_feature(enable = "sse2")]
#[unsafe(export_name = "mix")]
pub fn mix([a, b, c, d]: [__m128i; 4]) -> __m128i {
    let a = _mm_add_epi32(a, b);
    let d = rotate::<16, 16>(_mm_xor_si128(d, a));
    let c = _mm_add_epi32(c, d);
    rotate::<12, 20>(_mm_xor_si128(b, c))
}
#[target_feature(enable = "avx,fma")]
#[unsafe(export_name = "dot")]
pub fn dot(a: &[__m256; 2], b: &[__m256; 2]) -> f32 {
    let s = _mm256_fmadd_ps(a[0], b[0], _mm256_mul_ps(a[1], b[1]));
    let s = _mm_add_ps(_mm256_castps256_ps128(s), _mm256_extractf128_ps::<1>(s));
    let s = _mm_add_ps(s, _mm_movehl_ps(s, s));
    _mm_cvtss_f32(_mm_add_ss(s, _mm_shuffle_ps::<1>(s, s)))
}
#[target_feature(enable = "avx2")]
#[unsafe(export_name = "find")]
pub unsafe fn find(mut p: *const u8, end: *const u8, byte: u8) -> u32 {
    let wanted = _mm256_set1_epi8(byte as i8);
    while p < end {
        let part = unsafe { _mm256_loadu_si256(p.cast()) };
        let mask = _mm256_movemask_epi8(_mm256_cmpeq_epi8(part, wanted)) as u32;
        if mask != 0 { return mask; }
        p = unsafe { p.add(32) };
    }
    0
}
#[target_feature(enable = "avx")]
#[unsafe(export_name = "is_zero")]
pub fn is_zero(a: &__m256i) -> bool { _mm256_testz_si256(*a, *a) != 0 }
#[target_feature(enable = "sse4.1")]
#[unsafe(export_name = "make")]
pub fn make(n: i32, x: f32) -> __m128i {
    let n = _mm_insert_epi32::<2>(_mm_cvtsi32_si128(n), n);
    _mm_xor_si128(_mm_shuffle_epi8(n, _mm_setr_epi8(1, 0, 3, 2, 5, 4, 7, 6, 9, 8, 11, 10, 13, 12, 15, 14)),
        _mm_castps_si128(_mm_set1_ps(x)))
}
fn main() {}
"#;
    let dir = TempDir::new("badc-cli-rust-vectors");
    let src = dir.join("v.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    let args = [
        "--edition",
        "2024",
        "-O",
        "--target=linux-x64",
        "-S",
        "-o",
        "-",
    ];
    let out = badc().args(args).arg(&src).output().unwrap();
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{errors}");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    // The instructions that each function needs, with the loads, the loop, and the return.
    for (name, most) in [
        ("mix", 18),
        ("dot", 16),
        ("find", 18),
        ("is_zero", 8),
        ("make", 9),
    ] {
        let label = format!("{name}:");
        let body = text.lines().skip_while(|l| l.trim() != label).skip(1);
        let body: Vec<&str> = body
            .take_while(|l| !l.ends_with(':') || l.starts_with('.'))
            .filter(|l| !l.trim().is_empty() && !l.ends_with(':') && !l.contains("nop"))
            .collect();
        assert!((3..=most).contains(&body.len()), "{name}: {body:#?}");
        let uses_stack = |l: &&str| l.contains("sp)") || l.contains("bp)") || l.contains("call");
        assert!(!body.iter().any(uses_stack), "{name}: {body:#?}");
    }
}

/// Where each access has to be aligned, a value at any address is read and written by bytes:
/// `read_unaligned`, `write_unaligned`, and the parts of packed structs and unions.
#[test]
fn an_unaligned_place_is_read_by_bytes_with_strict_alignment() {
    const PROGRAM: &str = r#"
#[repr(C, packed)]
pub struct Packed { first: u8, pair: [u16; 2] }
#[unsafe(export_name = "field")]
pub fn field(p: &Packed, to: &mut [u16; 2]) { *to = p.pair; }
#[unsafe(export_name = "set_field")]
pub fn set_field(p: &mut Packed, from: &[u16; 2]) { p.pair = *from; }
#[unsafe(export_name = "element")]
pub fn element(p: &Packed, i: usize) -> u16 { p.pair[i] }
#[repr(C, packed)]
pub struct Tagged { first: u8, value: Option<u32> }
#[unsafe(export_name = "tag")]
pub fn tag(p: &Tagged) -> bool { matches!(p.value, Some(_)) }
#[repr(C, packed)]
pub union Either { word: u32, float: f32 }
#[unsafe(export_name = "set_union")]
pub fn set_union(p: &mut Either, x: u32) { p.word = x; }
#[unsafe(export_name = "get")]
pub unsafe fn get(p: *const u32) -> u32 { unsafe { p.read_unaligned() } }
#[unsafe(export_name = "pair")]
pub unsafe fn pair(p: *const [u16; 2], to: &mut [u16; 2]) { *to = unsafe { std::ptr::read_unaligned(p) } }
#[unsafe(export_name = "set")]
pub unsafe fn set(p: *mut u32, x: u32) { unsafe { p.write_unaligned(x) } }
#[unsafe(export_name = "aligned")]
pub unsafe fn aligned(p: *const u32) -> u32 { unsafe { p.read() } }
fn main() {}
"#;
    let dir = TempDir::new("badc-cli-rust-unaligned");
    let src = dir.join("u.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    for level in ["-O0", "-O"] {
        let args = "--edition 2024 --target=linux-aarch64 -mstrict-align -S -o -";
        let mut command = badc();
        let out = command.args(args.split(' ')).arg(level).arg(&src);
        let out = out.output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{errors}");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        for (name, instruction, count) in [
            ("get", "ldrb", 4),
            ("pair", "ldrb", 4),
            ("field", "ldrb", 4),
            ("set_field", "strb", 4),
            ("element", "ldrb", 2),
            ("tag", "ldrb", 4),
            ("set_union", "strb", 4),
            ("set", "strb", 4),
            ("aligned", "ldrb", 0),
        ] {
            let label = format!("{name}:");
            let body = text.lines().skip_while(|l| l.trim() != label).skip(1);
            let body: Vec<&str> = (body.take_while(|l| !l.ends_with(':') || l.starts_with('.')))
                .map(|l| l.trim())
                .collect();
            // Accesses to variables on the stack do not count.
            let is_by_pointer = |l: &&&str| l.contains(instruction) && l.contains("[x");
            let found = body.iter().filter(is_by_pointer).count();
            assert_eq!(found, count, "{name} with {level}: {body:#?}");
        }
    }
}

/// The reference that an iterator returns in `Some` is not tested again: the loop, which begins at
/// the first label, tests its end and what its body tests. A reference that comes from elsewhere is
/// tested.
#[test]
fn a_loop_over_a_slice_tests_no_reference() {
    const PROGRAM: &str = r#"
#[unsafe(export_name = "find")]
pub fn find(xs: &[u32], k: u32) -> usize {
    let mut n = 0;
    for x in xs {
        if *x == k { break; }
        n += 1;
    }
    n
}
#[unsafe(export_name = "given")]
pub fn given(x: Option<&u32>) -> u32 { match x { Some(x) => *x, None => 7 } }
#[unsafe(export_name = "checked")]
pub unsafe fn checked(x: *const u32) -> u32 { match unsafe { x.as_ref() } { Some(x) => *x, None => 7 } }
fn main() {}
"#;
    let dir = TempDir::new("badc-cli-rust-some");
    let src = dir.join("s.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    for target in ["linux-x64", "linux-aarch64"] {
        let target = format!("--target={target}");
        let args = ["--edition", "2024", "-O", &target, "-S", "-o", "-"];
        let out = badc().args(args).arg(&src).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        for (name, expected) in [("find", 2), ("given", 1), ("checked", 1)] {
            let label = format!("{name}:");
            let body = text.lines().skip_while(|l| l.trim() != label).skip(1);
            let body: Vec<&str> = body
                .take_while(|l| !l.ends_with(':') || l.starts_with('.'))
                .skip_while(|l| name == "find" && !l.starts_with('.'))
                .collect();
            let is_test = |l: &&&str| {
                l.split_whitespace().any(|w| {
                    let jumps = w.starts_with('j') && w != "jmp" && w.len() < 5;
                    jumps
                        || w.starts_with("b.")
                        || w.starts_with("cb")
                        || w.starts_with("tb")
                        || w.starts_with("csel")
                })
            };
            let tests = body.iter().filter(is_test).count();
            assert_eq!(tests, expected, "{target} {name}: {body:#?}");
        }
    }
}

/// `black_box` has its argument computed although nothing uses the result, and nothing is known
/// about what it returns.
#[test]
fn a_black_box_keeps_the_work_for_its_argument() {
    const PROGRAM: &str = r#"
use std::hint::black_box;
#[unsafe(export_name = "unused")]
pub fn unused(n: u64) { let mut x = n; for i in 0..n { x = (x ^ i) * 0x9e37_79b9; } black_box(x); }
#[unsafe(export_name = "behind")]
pub fn behind(n: u64) { let x = [n * 77, 1]; black_box(&x); }
#[unsafe(export_name = "known")]
pub fn known() -> u64 { black_box(3) * black_box(5) }
#[unsafe(export_name = "constant")]
pub fn constant() -> u64 { const N: u64 = black_box(6) * 7; N }
fn main() {}
"#;
    let dir = TempDir::new("badc-cli-rust-black-box");
    let src = dir.join("b.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    for target in ["linux-x64", "linux-aarch64"] {
        let target = format!("--target={target}");
        let args = [
            "--edition",
            "2024",
            "-O",
            "--rust-no-debug-assertions",
            &target,
        ];
        let mut command = badc();
        let out = command
            .args(args)
            .args(["-S", "-o", "-"])
            .arg(&src)
            .output();
        let out = out.unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{errors}");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        for (name, products) in [("unused", 1), ("behind", 1), ("known", 1), ("constant", 0)] {
            let label = format!("{name}:");
            let body = text.lines().skip_while(|l| l.trim() != label).skip(1);
            let body: Vec<&str> = body
                .take_while(|l| !l.ends_with(':') || l.starts_with('.'))
                .collect();
            let is_product = |l: &&&str| {
                let mut words = l.split_whitespace();
                words.any(|w| w.starts_with("imul") || w == "mul" || w == "madd")
            };
            let found = body.iter().filter(is_product).count();
            assert_eq!(found, products, "{target} {name}: {body:#?}");
        }
    }
}

/// A function that takes a part of a slice has the part in registers, although the library builds
/// the `Option` on two paths, and a loop over an array has its elements one after the other, also
/// of an array that the loop consumes: no function here has a frame or a branch back.
#[test]
fn small_values_and_loops_of_the_library_leave_no_trace() {
    const PROGRAM: &str = r#"
#[unsafe(export_name = "rest")]
pub fn rest(xs: &[i32], from: usize) -> usize { xs.get(from..).map_or(9, |r| r.len()) }
#[unsafe(export_name = "value_at")]
pub fn value_at(c: &[f64; 6], x: f64) -> f64 { c.iter().rev().fold(0.0, |sum, c| sum * x + c) }
#[unsafe(export_name = "dot")]
pub fn dot(a: &[f64; 3], b: &[f64; 3]) -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() }
#[unsafe(export_name = "digits")]
pub fn digits(a: usize, b: usize) -> usize {
    let mut n = 0;
    for x in [a, 0, b] { n = n * 10 + x; }
    n
}
fn main() {}
"#;
    let dir = TempDir::new("badc-cli-rust-trace");
    let src = dir.join("t.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    for target in ["linux-x64", "linux-aarch64"] {
        let target = format!("--target={target}");
        let args = ["--edition", "2024", "-O", &target, "-S", "-o", "-"];
        let out = badc().args(args).arg(&src).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        for name in ["rest", "value_at", "dot", "digits"] {
            let label = format!("{name}:");
            let body = text.lines().skip_while(|l| l.trim() != label).skip(1);
            let body: Vec<&str> = body
                .take_while(|l| !l.ends_with(':') || l.starts_with('.'))
                .collect();
            let in_frame = |l: &&str| ["%rsp", "%rbp", "[sp"].iter().any(|r| l.contains(r));
            let jumps = |l: &&str| l.contains(".LBB") && !l.ends_with(':');
            assert!(!body.is_empty(), "{target} {name}: {text}");
            assert!(
                !body.iter().any(in_frame) && (name == "rest" || !body.iter().any(jumps)),
                "{target} {name}: {body:#?}"
            );
        }
    }
}

/// Volatile accesses all happen, as often and in the order that the program states, each with
/// the width of its type, and a loop reads again each time.
#[test]
fn volatile_accesses_are_in_the_code_as_written() {
    const PROGRAM: &str = r#"
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pair { a: u16, b: u16 }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reads(p: *const u32) -> u32 {
    unsafe {
        p.read_volatile();
        let _ = std::ptr::read_volatile(p);
        while p.read_volatile() == 0 {}
        p.read_volatile()
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn writes(p: *mut u32) {
    unsafe {
        p.write_volatile(1);
        p.write_volatile(1);
        std::ptr::write_volatile(p, 2)
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn swap(p: *mut Pair) {
    unsafe {
        let v = p.read_volatile();
        p.write_volatile(Pair { a: v.b, b: v.a })
    }
}
fn main() {}
"#;
    let dir = TempDir::new("badc-cli-rust-volatile");
    let src = dir.join("v.rs");
    std::fs::write(&src, PROGRAM).unwrap();
    let args = [
        "--edition",
        "2024",
        "-O",
        "--target=linux-x64",
        "-S",
        "-o",
        "-",
    ];
    let out = badc().args(args).arg(&src).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    // The instructions of the function that name its argument's memory.
    let accesses = |name: &str| -> Vec<&str> {
        let label = format!("{name}:");
        let body = text.lines().skip_while(|l| l.trim() != label).skip(1);
        let body = body.take_while(|l| !l.contains("ret"));
        body.filter(|l| l.contains("(%rdi)"))
            .filter_map(|l| l.split_whitespace().find(|w| w.starts_with("mov")))
            .collect()
    };
    assert_eq!(accesses("reads"), ["movl"; 4], "{text}");
    assert_eq!(accesses("writes"), ["movl"; 3], "{text}");
    let swap = accesses("swap");
    assert_eq!(swap.len(), 4, "{text}");
    assert_eq!(swap[2..], ["movw"; 2], "{text}");
}

#[test]
fn rust_non_exhaustive_cli_error() {
    let dir = TempDir::new("badc-cli-rust-err");
    let src = dir.join("bad.rs");
    std::fs::write(
        &src,
        r#"
enum Dir { N, S, E, W }
fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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

impl<T: Copy, const N: usize> FixedBuf<T, N> {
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

fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct OpFlags(u32);

impl OpFlags {
    pub const COND: OpFlags = OpFlags(1 << 0);
    pub const BRANCH: OpFlags = OpFlags(1 << 1);

    pub const fn union(self, other: OpFlags) -> OpFlags {
        OpFlags(self.0 | other.0)
    }

    pub const fn contains(self, other: OpFlags) -> bool {
        self.0 & other.0 == other.0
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
    flags: OpFlags::COND.union(OpFlags::BRANCH),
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

fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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

/// Cargo builds a package twice if this machine and the target need different features. A crate is
/// its file with its options and dependencies; a renamed dependency is the same crate.
#[test]
fn one_file_with_other_features_is_another_crate() {
    let dir = TempDir::new("badc-cli-rust-features");
    let (dep, user, main) = (dir.join("dep.rs"), dir.join("user.rs"), dir.join("main.rs"));
    let of_dep =
        "pub struct Tag; #[cfg(feature = \"long\")] pub fn name() -> &'static str { \"long\" }
        #[cfg(not(feature = \"long\"))] pub fn name() -> &'static str { \"short\" }";
    std::fs::write(&dep, of_dep).unwrap();
    std::fs::write(&user, "pub use dep::{Tag, name};").unwrap();
    let source = "fn main() { let _: a::Tag = b::Tag; let _: a::Tag = with_a::Tag;
        println!(\"{} {} {} {} {}\", a::name(), b::name(), c::name(), with_a::name(), with_c::name()); }";
    std::fs::write(&main, source).unwrap();
    let mut command = badc();
    command.args(["--edition", "2024"]).arg(&main);
    for name in ["a", "b", "c"] {
        command.args(["--extern", &format!("{name}={}", dep.display())]);
    }
    command.args(["--extern-cfg", "c:feature=\"long\""]);
    for (name, uses) in [("with_a", "a"), ("with_c", "c")] {
        command.args(["--extern", &format!("{name}={}", user.display())]);
        command.args(["--extern-edition", &format!("{name}:2024")]);
        command.args(["--extern-dep", &format!("{name}:dep={uses}")]);
    }
    let exe = exe_path(&dir, "main");
    let built = command.arg("-o").arg(&exe).output().unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&exe).output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout).trim(),
        "short short long short long"
    );
}

/// The options for the processor and for panics apply to the code of all crates, which is one
/// program. A name that `--cfg` sets belongs to the crate to compile. Procedural macros and the
/// crates that they use run in the compiler, on another processor.
#[test]
fn a_dependency_has_the_features_and_the_panics_of_the_program() {
    let dir = TempDir::new("badc-cli-rust-configuration");
    let path = |name: &str| dir.join(name);
    let targets = [("--target=linux-x64", "-mavx2", "avx2")];
    for (target, option, feature) in targets {
        let has =
            format!("[cfg!(target_feature = \"{feature}\"), cfg!(panic = \"abort\"), cfg!(own)]");
        let of_crate = format!("pub const HAS: [bool; 3] = {has};");
        let of_macros = format!(
            "extern crate proc_macro;
            #[proc_macro]
            pub fn has(_: proc_macro::TokenStream) -> proc_macro::TokenStream {{
                format!(\"({{:?}}, {{:?}})\", {has}, used::HAS).parse().unwrap()
            }}"
        );
        let of_main = format!(
            "const _: () = assert!(matches!(({has}, dep::HAS), ([true, true, true], [true, true, false])));
            const _: () = assert!(matches!(mac::has!(), ([false, false, false], [false, false, false])));
            fn main() {{}}"
        );
        std::fs::write(path("dep.rs"), &of_crate).unwrap();
        std::fs::write(path("used.rs"), &of_crate).unwrap();
        std::fs::write(path("mac.rs"), of_macros).unwrap();
        std::fs::write(path("main.rs"), of_main).unwrap();
        let mut command = badc();
        command.args(["-fsyntax-only", target, option, "--rust-panic=abort"]);
        command.args(["--cfg", "own"]);
        for name in ["dep", "used", "mac"] {
            let file = path(&format!("{name}.rs"));
            command.args(["--extern", &format!("{name}={}", file.display())]);
        }
        let out = command.arg(path("main.rs")).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{feature}: {errors}");
    }
}

/// The folders with the libraries of another target say nothing about the program that runs the
/// macros here: one program serves for all of them.
#[test]
fn macros_do_not_depend_on_the_folders_of_another_target() {
    let dir = TempDir::new("badc-cli-rust-macro-folders");
    let path = |name: &str| dir.join(name);
    let of_macros = "extern crate proc_macro;
        #[proc_macro]
        pub fn three(_: proc_macro::TokenStream) -> proc_macro::TokenStream {
            \"3\".parse().unwrap()
        }";
    std::fs::write(path("mac.rs"), of_macros).unwrap();
    let source = "#![no_std] #![no_main] const _: () = assert!(mac::three!() == 3);";
    std::fs::write(path("main.rs"), source).unwrap();
    let programs = path("programs");
    for name in ["libraries", "root"] {
        std::fs::create_dir(path(name)).unwrap();
    }
    let folder = |option: &str, name: &str| format!("{option}{}", path(name).display());
    let folders = [
        vec![],
        vec![folder("-L", "libraries")],
        vec![folder("-F", "libraries"), folder("--sysroot=", "root")],
    ];
    for options in folders {
        let out = badc()
            .env("BADC_PROC_MACRO_CACHE", &programs)
            .args(["-fsyntax-only", "--target=wasm32"])
            .args(&options)
            .args(["--extern", &format!("mac={}", path("mac.rs").display())])
            .arg(path("main.rs"))
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{options:?}: {errors}");
    }
    let made = std::fs::read_dir(&programs).unwrap().map(|entry| {
        let name = entry.unwrap().file_name();
        name.to_string_lossy().into_owned()
    });
    let made = made.filter(|name| !name.ends_with(".lock"));
    // One program, and one record of what it was made from.
    let (records, made): (Vec<_>, Vec<_>) = made.partition(|name| name.ends_with(".rec"));
    assert_eq!((made.len(), records.len()), (1, 1), "{made:?} {records:?}");
}

/// The body of a function of another crate is parsed when the program uses it, and in the crate
/// itself in any case. Only then its errors are reported.
#[test]
fn a_body_of_another_crate_is_parsed_when_it_is_used() {
    let dir = TempDir::new("badc-cli-rust-later");
    let path = |name: &str| dir.join(name);
    let of_crate = "pub fn right(x: i32) -> i32 { let y = x + 1; let z = y * 2; z + y }
        pub fn wrong(x: i32) -> i32 { let y = x + 1; let z = ; z + y }";
    std::fs::write(path("dep.rs"), of_crate).unwrap();
    let main = |name: &str| format!("fn main() {{ assert_eq!(dep::{name}(1), 6) }}");
    std::fs::write(path("right.rs"), main("right")).unwrap();
    std::fs::write(path("wrong.rs"), main("wrong")).unwrap();
    let check = |options: &[&str], name: &str| {
        let dep = format!("dep={}", path("dep.rs").display());
        let mut command = badc();
        command
            .args(["-fsyntax-only", "--extern", &dep])
            .args(options);
        let out = command.arg(path(name)).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.success(), errors)
    };
    let (is_right, errors) = check(&[], "right.rs");
    assert!(is_right, "{errors}");
    for (options, name) in [(&[][..], "wrong.rs"), (&["-c"], "dep.rs")] {
        let (is_right, errors) = check(options, name);
        assert!(
            !is_right && errors.contains("dep.rs:2:62"),
            "{name}: {errors}"
        );
    }
}

/// Each of two crates has an impl of a foreign trait for a type of the other, which neither sees.
/// The first may not have it, as the parameter stands alone before the first local type
/// (Reference, `items.impl.trait.orphan-rule`). A value would change its type between them.
#[test]
fn two_crates_have_no_impl_for_one_type() {
    let dir = TempDir::new("badc-cli-rust-orphan");
    let sources = [
        (
            "base",
            "pub trait Holds<A, B> { type Value; }
            pub struct Held<S: Holds<A, B>, A, B>(pub S::Value);",
        ),
        (
            "first",
            "pub struct Mine;
            pub trait Same { type Is; }
            impl<T> Same for T { type Is = T; }
            impl<T> base::Holds<Mine, T> for <T as Same>::Is { type Value = usize; }
            pub fn hold<T>(n: usize) -> base::Held<T, Mine, T> { base::Held(n) }",
        ),
        (
            "second",
            "pub struct Other;
            impl<A, B> base::Holds<A, B> for Other { type Value = &'static u8; }
            pub fn value<A, B>(held: base::Held<Other, A, B>) -> &'static u8 { held.0 }",
        ),
        (
            "main",
            "fn main() { println!(\"{}\", second::value(first::hold::<second::Other>(8))); }",
        ),
    ];
    let mut command = badc();
    command.arg("-fsyntax-only");
    for (name, source) in sources {
        let path = dir.join(format!("{name}.rs"));
        std::fs::write(&path, source).unwrap();
        match name {
            "main" => command.arg(&path),
            _ => command.args(["--extern", &format!("{name}={}", path.display())]),
        };
    }
    let out = command.output().unwrap();
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{errors}");
    let message = "first.rs:4:18: error: type parameter `T` must be covered by another type when \
                   it appears before the first local type (`Mine`)";
    assert!(errors.contains(message), "{errors}");
}

/// Two versions of a crate have the same name for themselves.
#[test]
fn a_crate_with_another_key_keeps_its_name() {
    let dir = TempDir::new("badc-cli-rust-crate-name");
    let (dep, main) = (dir.join("dep.rs"), dir.join("main.rs"));
    let of_dep = "pub struct Tag; pub fn path() -> &'static str { module_path!() }";
    std::fs::write(&dep, of_dep).unwrap();
    let source =
        "fn main() { println!(\"{} {}\", dep::path(), std::any::type_name::<dep::Tag>()); }";
    std::fs::write(&main, source).unwrap();
    let exe = exe_path(&dir, "main");
    let built = badc()
        .args(["--extern", &format!("dep__v1={}", dep.display())])
        .args(["--extern-crate-name", "dep__v1:real_name"])
        .args(["--extern-dep", ":dep=dep__v1"])
        .arg(&main)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&exe).output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout).trim(),
        "real_name real_name::Tag"
    );
}

/// Cargo lists a crate twice if its builds differ in what badc does not ask for. A user of the
/// second one is parsed after the first.
#[test]
fn a_crate_can_be_given_twice() {
    let dir = TempDir::new("badc-cli-rust-crate-twice");
    for (name, text) in [
        ("leaf", "pub fn one() -> i32 { 1 }"),
        ("mid", "pub fn two() -> i32 { leaf::one() + 1 }"),
        ("top", "pub fn three() -> i32 { mid::two() + 1 }"),
        (
            "main",
            "fn main() { assert!(top::three() + leaf::one() == 4); }",
        ),
    ] {
        std::fs::write(dir.join(format!("{name}.rs")), text).unwrap();
    }
    let mut command = badc();
    command
        .current_dir(&dir)
        .args(["-q", "main.rs", "-o", "main.exe"]);
    for file in ["leaf=leaf.rs", "leaf_2=leaf.rs", "mid=mid.rs", "top=top.rs"] {
        command.args(["--extern", file]);
    }
    command.args(["--extern-crate-name", "leaf_2:leaf"]);
    command.args(["--extern-dep", "mid:leaf=leaf_2"]);
    for uses in ["leaf:", "leaf_2:", "mid:", "top:mid", ":top,leaf"] {
        command.args(["--extern-deps", uses]);
    }
    let built = command.output().unwrap();
    let text = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{text}");
    let ran = Command::new(dir.join("main.exe")).status().unwrap();
    assert!(ran.success());
}

/// What a macro makes can use the unstable items that the macro allows, in each crate.
#[test]
fn a_macro_allows_unstable_items_in_other_crates() {
    let dir = TempDir::new("badc-cli-rust-allowed");
    let rules = "#![feature(allow_internal_unstable)]
        #[macro_export]
        #[allow_internal_unstable(structural_match)]
        macro_rules! one {
            () => {
                pub struct One;
                impl PartialEq for One {
                    fn eq(&self, _: &Self) -> bool { true }
                }
                impl ::std::marker::StructuralPartialEq for One {}
                pub const ONE: One = One;
            };
        }";
    let main = "fn main() { assert!(matches!(user::One, user::ONE)); }";
    for (name, text) in [("rules", rules), ("user", "rules::one! {}"), ("main", main)] {
        std::fs::write(dir.join(format!("{name}.rs")), text).unwrap();
    }
    let mut command = badc();
    command
        .current_dir(&dir)
        .args(["-q", "main.rs", "-o", "main.exe"]);
    command.args(["--extern", "rules=rules.rs", "--extern", "user=user.rs"]);
    // The second time, the crates can be from the cache.
    for _ in 0..2 {
        let built = command.output().unwrap();
        let text = String::from_utf8_lossy(&built.stderr);
        assert!(built.status.success(), "{text}");
    }
}

/// A library that an option names for a crate is linked if the program uses the crate, and
/// nothing looks for it otherwise. An attribute with the name of the library gets that of the
/// option.
#[test]
fn the_library_of_a_crate_is_linked_if_the_program_uses_the_crate() {
    let dir = TempDir::new("badc-cli-rust-extern-link");
    let file = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    };
    let whole = "int number(void) { return 41; }\n";
    let archive = |name: &str, text: &str| {
        let c = file("n.c", text);
        let made = badc()
            .args(["--ar", "-o"])
            .args([dir.join(name), c])
            .output()
            .unwrap();
        assert!(
            made.status.success(),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );
    };
    archive("libplain.a", whole);
    archive("libnamed.a", whole);
    archive("liblower.a", "int lower(void) { return 41; }\n");
    let upper = "int lower(void); int number(void) { return lower(); }\n";
    archive("libupper.a", upper);
    let block =
        "unsafe extern \"C\" { safe fn number() -> i32; }\npub fn next() -> i32 { number() + 1 }";
    let plain = file("plain.rs", block);
    let named = file("named.rs", &format!("#[link(name = \"other\")]\n{block}"));
    let uses = |name: &str| format!("fn main() {{ println!(\"{{}}\", {name}); }}");
    let run = |main: &str, options: &[&str]| {
        let exe = exe_path(&dir, "main");
        let _ = std::fs::remove_file(&exe);
        let built = badc()
            .args(["--extern", &format!("plain={}", plain.display())])
            .args(["--extern", &format!("named={}", named.display())])
            .args(options)
            .arg(format!("-L{}", dir.display()))
            .arg(file("main.rs", main))
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        match built.status.success() {
            true => String::from_utf8(Command::new(&exe).output().unwrap().stdout).unwrap(),
            false => String::from_utf8_lossy(&built.stderr).into_owned(),
        }
    };
    // What `cfg` removes is no use.
    let removed = "#[cfg(nothing)] use named::next;\n#[cfg(nothing)] fn f() { named::next(); }\n";
    let missing = ["--extern-link", "named:static=missing"];
    let of_plain = ["--extern-link", "plain:static=plain"];
    let both = [of_plain, missing].concat();
    assert_eq!(run(&uses("plain::next()"), &both).trim(), "42");
    let main = format!("{removed}{}", uses("plain::next()"));
    assert_eq!(run(&main, &both).trim(), "42");
    let text = run(&uses("named::next()"), &both);
    assert!(
        text.contains("cannot find") && text.contains("missing"),
        "{text}"
    );
    // The order of the libraries has no meaning.
    for (a, b) in [("lower", "upper"), ("upper", "lower")] {
        let (a, b) = (format!("plain:static={a}"), format!("plain:static={b}"));
        let two = ["--extern-link", &a, "--extern-link", &b];
        assert_eq!(run(&uses("plain::next()"), &two).trim(), "42");
    }
    let renamed = ["--extern-link", "named:static=other:named"];
    assert_eq!(run(&uses("named::next()"), &renamed).trim(), "42");
    let wrong = run("fn main() {}", &["--extern-link", "plain:odd=x"]);
    assert!(wrong.contains("unknown library kind `odd`"), "{wrong}");
    let own = "unsafe extern \"C\" { safe fn number() -> i32; }\nfn main() { println!(\"{}\", number()); }";
    assert_eq!(run(own, &["--extern-link", ":plain"]).trim(), "41");
}

/// Two crates can have libraries of one name, as those that two build scripts make. Each crate
/// gets that of its own folder, also if an attribute names the library.
#[test]
fn two_crates_have_libraries_of_the_same_name() {
    let dir = TempDir::new("badc-cli-rust-extern-search");
    let mut options = Vec::new();
    for (krate, number) in [("one", 1), ("two", 2), ("main", 4)] {
        let folder = dir.join(krate);
        std::fs::create_dir(&folder).unwrap();
        let c = folder.join("n.c");
        std::fs::write(&c, format!("int of_{krate}(void) {{ return {number}; }}\n")).unwrap();
        let archive = folder.join("libparser.a");
        let made = badc()
            .arg("--ar")
            .arg("-o")
            .args([&archive, &c])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&made.stderr);
        assert!(made.status.success(), "{text}");
        let attribute = match krate {
            "two" => "#[link(name = \"parser\", kind = \"static\")]\n",
            _ => "",
        };
        let rust = folder.join("lib.rs");
        let block = format!("unsafe extern \"C\" {{ safe fn of_{krate}() -> i32; }}\n");
        let public = format!("pub fn number() -> i32 {{ of_{krate}() }}\n");
        std::fs::write(&rust, format!("{attribute}{block}{public}")).unwrap();
        let key = if krate == "main" { "" } else { krate };
        if !key.is_empty() {
            options.extend(["--extern".into(), format!("{krate}={}", rust.display())]);
        }
        if attribute.is_empty() {
            options.extend(["--extern-link".into(), format!("{key}:static=parser")]);
        }
        let search = format!("{key}:{}", folder.display());
        options.extend(["--extern-search".into(), search]);
    }
    let main = dir.join("main.rs");
    let text = "unsafe extern \"C\" { safe fn of_main() -> i32; }\n\
                fn main() { println!(\"{}\", one::number() + two::number() + of_main()); }\n";
    std::fs::write(&main, text).unwrap();
    let exe = exe_path(&dir, "program");
    let build = |options: &[String]| {
        let built = badc().args(options).arg(&main).arg("-o").arg(&exe).output();
        let built = built.unwrap();
        (
            built.status.success(),
            String::from_utf8_lossy(&built.stderr).into_owned(),
        )
    };
    let (is_built, text) = build(&options);
    assert!(is_built, "{text}");
    let out = Command::new(&exe).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "7");
    let (is_built, text) = build(&["--extern-search".into(), "one:".into()]);
    assert!(
        !is_built && text.contains("requires <crate>:<folder>"),
        "{text}"
    );
}

/// A native library can refer to what only code that the program does not reach needs: rustc links
/// an ELF program with `--gc-sections`.
#[test]
fn an_elf_program_leaves_unreached_code_of_a_library_out() {
    let dir = TempDir::new("badc-cli-rust-gc-sections");
    let asm = dir.join("n.s");
    let text = "\t.section .text.used,\"ax\"\n\t.globl used\nused:\tret\n\
                \t.section .text.unused,\"ax\"\n\t.globl unused\nunused:\tcall nosuch\n\tret\n";
    std::fs::write(&asm, text).unwrap();
    let main = dir.join("main.rs");
    let text = "unsafe extern \"C\" { safe fn used(); }\nfn main() { used(); }\n";
    std::fs::write(&main, text).unwrap();
    for (option, is_linked) in [("-O", true), ("--no-gc-sections", false)] {
        let mut built = badc();
        built.args(["--target=linux-x64", option]);
        built.args([&main, &asm]).arg("-o").arg(dir.join("main"));
        let built = built.output().unwrap();
        let text = String::from_utf8_lossy(&built.stderr);
        assert_eq!(built.status.success(), is_linked, "{text}");
        assert!(
            is_linked || text.contains("undefined reference to `nosuch`"),
            "{text}"
        );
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

fn main() -> std::process::ExitCode {
    (status() as u8).into()
}

fn status() -> i32 {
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
fn rust_test_of_a_function_that_is_none() {
    let dir = TempDir::new("badc-cli-rust-no-test");
    let src = dir.join("prog.rs");
    let cases = [
        (
            "fn a(_: u8) {}",
            "functions used as tests can not have any arguments",
        ),
        (
            "fn a<T>() {}",
            "can not have any non-lifetime generic parameters",
        ),
        (
            "#[should_panic] fn a() -> Result<(), u8> { Ok(()) }",
            "functions using `#[should_panic]` must return `()`",
        ),
        (
            "#[unsafe(naked)] extern \"C\" fn a() { std::arch::naked_asm!(\"ret\") }",
            "cannot use `#[unsafe(naked)]` with testing attributes",
        ),
    ];
    for (function, message) in cases {
        std::fs::write(&src, format!("#[test] {function}\n")).unwrap();
        let mut cmd = badc();
        cmd.args(["--edition", "2024", "--rust-test", "-o"]);
        let out = cmd.arg(exe_path(&dir, "prog")).arg(&src).output();
        let out = out.expect("badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(message),
            "{function}: {err}"
        );
    }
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

#[test]
#[cfg(target_os = "macos")]
fn rust_link_section_linkme_and_macos_frameworks() {
    let dir = TempDir::new("badc-cli-rust-linkme-fw");
    let src = dir.join("linkme_fw.rs");
    std::fs::write(
        &src,
        r#"
#[repr(C)]
struct Entry {
    tag: u64,
    handler: fn(u64) -> u64,
}

fn h1(x: u64) -> u64 { x + 10 }
fn h2(x: u64) -> u64 { x * 3 }
fn h3(x: u64) -> u64 { x + 7 }

#[used]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__linkmeTest01,regular,no_dead_strip"))]
static E1: Entry = Entry { tag: 1, handler: h1 };

#[used]
#[unsafe(link_section = "__DATA,__linkmeTest01,regular,no_dead_strip")]
static E2: Entry = Entry { tag: 2, handler: h2 };

mod nested {
    use super::{Entry, h3};
    #[used]
    #[unsafe(link_section = "__DATA,__linkmeTest01,regular,no_dead_strip")]
    static E3: Entry = Entry { tag: 3, handler: h3 };
}

unsafe extern "C" {
    #[link_name = "\x01section$start$__DATA$__linkmeTest01"]
    static SLICE_START: Entry;
    #[link_name = "\x01section$end$__DATA$__linkmeTest01"]
    static SLICE_END: Entry;

    #[link_name = "\x01section$start$__DATA$__linkmeEmpty0"]
    static EMPTY_START: u64;
    #[link_name = "\x01section$end$__DATA$__linkmeEmpty0"]
    static EMPTY_END: u64;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFAllocatorDefault: *const u8;
    fn CFStringCreateWithBytes(
        alloc: *const u8,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external: u8,
    ) -> *const u8;
    fn CFStringGetLength(s: *const u8) -> isize;
    fn CFRelease(cf: *const u8);
}

#[link(name = "Hypervisor", kind = "framework")]
unsafe extern "C" {
    fn hv_vm_config_get_max_ipa_size(ipa_size: *mut u32) -> i32;
}

#[link(name = "sqlite3")]
unsafe extern "C" {
    fn sqlite3_libversion_number() -> i32;
}

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const std::ffi::c_char) -> *const u8;
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

fn main() {
    // 1. Populated linkme-style distributed slice with fn pointers across modules.
    let start = &raw const SLICE_START as usize;
    let end = &raw const SLICE_END as usize;
    let elem_sz = core::mem::size_of::<Entry>();
    assert!(end >= start);
    assert_eq!((end - start) % elem_sz, 0);
    let count = (end - start) / elem_sz;
    assert_eq!(count, 3);
    let entries = unsafe { core::slice::from_raw_parts(&raw const SLICE_START, count) };
    let mut tag_sum: u64 = 0;
    let mut call_sum: u64 = 0;
    for e in entries {
        tag_sum += e.tag;
        call_sum += (e.handler)(5);
    }
    assert_eq!(tag_sum, 6);
    assert_eq!(call_sum, (5 + 10) + (5 * 3) + (5 + 7));

    // 2. Empty distributed slice resolves start == end.
    let es = &raw const EMPTY_START as usize;
    let ee = &raw const EMPTY_END as usize;
    assert_eq!(es, ee);

    // 3. CoreFoundation.framework call + imported framework data symbol.
    let msg = b"hello_openvmm";
    let cf = unsafe {
        CFStringCreateWithBytes(
            kCFAllocatorDefault,
            msg.as_ptr(),
            msg.len() as isize,
            0x0800_0100, // kCFStringEncodingUTF8
            0,
        )
    };
    assert!(!cf.is_null());
    let len = unsafe { CFStringGetLength(cf) };
    unsafe { CFRelease(cf) };
    assert_eq!(len, 13);

    // 4. Hypervisor.framework call. A system that is in a virtual machine may not support guests.
    const HV_UNSUPPORTED: i32 = 0xFAE9_400F_u32 as i32;
    let mut max_ipa: u32 = 0;
    let hv_rc = unsafe { hv_vm_config_get_max_ipa_size(&mut max_ipa) };
    let is_answer = hv_rc == HV_UNSUPPORTED || hv_rc == 0 && max_ipa >= 36;
    assert!(is_answer, "{hv_rc:#x} {max_ipa}");

    // 5. libsqlite3.dylib auto-linked from #[link(name = "sqlite3")].
    let sq_ver = unsafe { sqlite3_libversion_number() };
    assert!(sq_ver >= 3_000_000);

    // 6. A framework of which the program uses no symbol, but a class by its name.
    assert!(!unsafe { objc_getClass(c"NSWindow".as_ptr()) }.is_null());
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("linkme_fw_{tag}"));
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
            "run ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

#[test]
fn rust_async_suspending_multithreaded_waker_executor() {
    let dir = TempDir::new("badc-cli-rust-async-waker");
    let src = dir.join("async_waker.rs");
    std::fs::write(
        &src,
        r#"
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
use std::thread;

struct WakeState {
    notified: AtomicBool,
    wake_count: AtomicUsize,
}

fn wake_clone(ptr: *const ()) -> RawWaker {
    let arc = unsafe { Arc::from_raw(ptr as *const WakeState) };
    let cloned = Arc::clone(&arc);
    std::mem::forget(arc);
    RawWaker::new(Arc::into_raw(cloned) as *const (), &WAKE_VTABLE)
}

fn wake_consume(ptr: *const ()) {
    let arc = unsafe { Arc::from_raw(ptr as *const WakeState) };
    arc.wake_count.fetch_add(1, Ordering::SeqCst);
    arc.notified.store(true, Ordering::Release);
}

fn wake_by_ref(ptr: *const ()) {
    let st = unsafe { &*(ptr as *const WakeState) };
    st.wake_count.fetch_add(1, Ordering::SeqCst);
    st.notified.store(true, Ordering::Release);
}

fn wake_drop(ptr: *const ()) {
    let _ = unsafe { Arc::from_raw(ptr as *const WakeState) };
}

static WAKE_VTABLE: RawWakerVTable =
    RawWakerVTable::new(wake_clone, wake_consume, wake_by_ref, wake_drop);

fn make_waker(st: &Arc<WakeState>) -> Waker {
    let ptr = Arc::into_raw(Arc::clone(st)) as *const ();
    unsafe { Waker::from_raw(RawWaker::new(ptr, &WAKE_VTABLE)) }
}

struct SharedSlot {
    value: Mutex<Option<String>>,
    waker: Mutex<Option<Waker>>,
}

struct OneshotRecv {
    slot: Arc<SharedSlot>,
}

impl Future for OneshotRecv {
    type Output = String;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<String> {
        if let Some(v) = self.slot.value.lock().unwrap().take() {
            return Poll::Ready(v);
        }
        *self.slot.waker.lock().unwrap() = Some(cx.waker().clone());
        if let Some(v) = self.slot.value.lock().unwrap().take() {
            return Poll::Ready(v);
        }
        Poll::Pending
    }
}

fn block_on_waker<F: Future>(mut fut: F) -> (F::Output, usize) {
    let st = Arc::new(WakeState {
        notified: AtomicBool::new(true),
        wake_count: AtomicUsize::new(0),
    });
    let waker = make_waker(&st);
    let mut cx = Context::from_waker(&waker);
    loop {
        while !st.notified.swap(false, Ordering::Acquire) {
            thread::yield_now();
        }
        let pin = unsafe { Pin::new_unchecked(&mut fut) };
        if let Poll::Ready(v) = Future::poll(pin, &mut cx) {
            return (v, st.wake_count.load(Ordering::SeqCst));
        }
    }
}

async fn async_pipeline(r1: OneshotRecv, r2: OneshotRecv) -> String {
    let prefix = String::from("vm:");
    let a = r1.await;
    let b = r2.await;
    format!("{prefix}{a}+{b}")
}

fn main() {
    let s1 = Arc::new(SharedSlot {
        value: Mutex::new(None),
        waker: Mutex::new(None),
    });
    let s2 = Arc::new(SharedSlot {
        value: Mutex::new(None),
        waker: Mutex::new(None),
    });

    let p1 = Arc::clone(&s1);
    let p2 = Arc::clone(&s2);
    let t = thread::spawn(move || {
        // Wait for task to suspend and register waker 1, then wake it.
        loop {
            if let Some(w) = p1.waker.lock().unwrap().take() {
                *p1.value.lock().unwrap() = Some(String::from("hvf"));
                w.wake();
                break;
            }
            thread::yield_now();
        }
        // Wait for task to suspend and register waker 2, then wake it.
        loop {
            if let Some(w) = p2.waker.lock().unwrap().take() {
                *p2.value.lock().unwrap() = Some(String::from("linux"));
                w.wake();
                break;
            }
            thread::yield_now();
        }
    });

    let boxed: Pin<Box<dyn Future<Output = String>>> = Box::pin(async_pipeline(
        OneshotRecv { slot: s1 },
        OneshotRecv { slot: s2 },
    ));
    let (out, wakes) = block_on_waker(boxed);
    t.join().unwrap();
    assert_eq!(out, "vm:hvf+linux");
    assert_eq!(wakes, 2);
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("async_waker_{tag}"));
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
            "run ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

#[test]
fn rust_inline_asm_and_asm_goto() {
    let dir = TempDir::new("badc-cli-rust-asm");
    let src = dir.join("asm_test.rs");
    std::fs::write(
        &src,
        r#"
use core::arch::asm;

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
extern "C" fn asm_helper_add7(x: u64) -> u64 {
    x + 7
}

#[cfg(target_arch = "aarch64")]
fn test_arch_asm() {
    // 1. System register read + barrier (matches virt_hvf & safe_intrinsics).
    let freq: u64;
    unsafe {
        asm!("mrs {}, cntfrq_el0", out(reg) freq, options(nomem, nostack, preserves_flags));
        asm!("dsb st", options(nostack, preserves_flags));
    }
    assert!(freq > 0);

    // 2. Named operands, modifiers (:w, :x), const, lateout("x0"), inout, and brace-delimited asm! {}.
    let a: u32 = 19;
    let b: u32 = 23;
    let mut acc: u64 = 100;
    let sum32: u32;
    let x0_out: u64;
    unsafe {
        asm! {
            "add {sum:w}, {lhs:w}, {rhs:w}",
            "add {acc:x}, {acc:x}, #{k}",
            "mov x0, {acc:x}",
            sum = out(reg) sum32,
            lhs = in(reg) a,
            rhs = in(reg) b,
            acc = inout(reg) acc,
            k = const core::mem::size_of::<u64>(),
            lateout("x0") x0_out,
            options(nomem, nostack),
        }
    }
    assert_eq!(sum32, 42);
    assert_eq!(acc, 108);
    assert_eq!(x0_out, 108);

    // 3. vreg (SIMD q view) copy & zero-fill (matches trycopy).
    let src_buf: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    let mut dst_buf: [u8; 16] = [0xAA; 16];
    unsafe {
        asm!(
            "ldr {tmp:q}, [{src}]",
            "str {tmp:q}, [{dst}]",
            src = in(reg) src_buf.as_ptr(),
            dst = in(reg) dst_buf.as_mut_ptr(),
            tmp = out(vreg) _,
            options(nostack),
        );
    }
    assert_eq!(dst_buf, src_buf);

    let mut zero_buf: [u8; 16] = [0xFF; 16];
    unsafe {
        asm!(
            "str {z:q}, [{dst}]",
            dst = in(reg) zero_buf.as_mut_ptr(),
            z = in(vreg) 0u64,
            options(nostack),
        );
    }
    assert_eq!(zero_buf, [0u8; 16]);

    // 4. sym operand + clobber_abi("C").
    let call_res: u64;
    unsafe {
        asm!(
            "bl {target}",
            target = sym asm_helper_add7,
            inout("x0") 35u64 => call_res,
            clobber_abi("C"),
        );
    }
    assert_eq!(call_res, 42);

    // 5. label { ... } (asm goto) with both fallthrough and branch taken.
    fn check_branch(flag: u64) -> i32 {
        unsafe {
            asm!(
                "cbnz {f}, {bail}",
                f = in(reg) flag,
                bail = label { return -9; },
                options(nomem, nostack),
            );
        }
        11
    }
    assert_eq!(check_branch(0), 11);
    assert_eq!(check_branch(1), -9);

    // 6. Local labels + .irp/.ifc register encoding inside .pushsection (trycopy pattern).
    let val: u64 = 0x1234_5678_9abc_def0;
    let loaded: u64;
    unsafe {
        asm!(
            "1:",
            "ldr {out:x}, [{ptr}]",
            "2:",
            concat!(
                ".pushsection __TEXT,__trycopy_test,regular,no_dead_strip\n",
                ".balign 4\n",
                ".long 1b - .\n",
                ".long 2b - .\n",
                ".set .Ltc_m, 0\n",
                ".irp r,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30\n",
                ".ifc {ptr},x\\r\n",
                ".byte \\r\n",
                ".set .Ltc_m, .Ltc_m + 1\n",
                ".endif\n",
                ".endr\n",
                ".if .Ltc_m != 1\n",
                ".error \"bad reg\"\n",
                ".endif\n",
                ".byte {w}\n",
                ".popsection\n",
            ),
            out = out(reg) loaded,
            ptr = in(reg) &val as *const u64,
            w = const core::mem::size_of::<u64>(),
            options(nostack, readonly, preserves_flags),
        );
    }
    assert_eq!(loaded, 0x1234_5678_9abc_def0);
}

#[cfg(target_arch = "x86_64")]
fn test_arch_asm() {
    let mut x: u64 = 10;
    let y: u64;
    unsafe {
        asm!(
            "add {0}, {k}",
            "mov {out}, {0}",
            inout(reg) x,
            out = out(reg) y,
            k = const 32u64,
            options(nomem, nostack),
        );
    }
    assert_eq!(x, 42);
    assert_eq!(y, 42);
}

fn main() {
    test_arch_asm();
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("asm_{tag}"));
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
            "run ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

/// Procedural macros run in the compiler. The `cfg`s of their crate and of the crates that only it
/// uses are about the host, also in a program for another target, and a change of a file that only
/// the host reads makes another macro.
#[test]
fn macro_crates_have_the_configuration_of_the_host() {
    let dir = TempDir::new("badc-cli-rust-macros-of-the-host");
    let (host, target, other) = match std::env::consts::OS {
        "linux" => ("linux", "--target=windows-x64", "windows"),
        host => (host, "--target=linux-x64", "linux"),
    };
    let write = |name: &str, text: &str| {
        let text = text.replace("HOST", host).replace("OTHER", other);
        std::fs::write(dir.join(name), text).unwrap();
    };
    write(
        "mac.rs",
        r#"extern crate proc_macro;
#[cfg(target_os = "HOST")] #[path = "on_host.rs"] mod system;
#[cfg(target_os = "OTHER")] #[path = "on_target.rs"] mod system;
macro_rules! number { ($name:ident, $value:expr) => {
    #[proc_macro]
    pub fn $name(_: proc_macro::TokenStream) -> proc_macro::TokenStream {
        ($value).to_string().parse().unwrap()
    }
} }
used::for_host!(number!(number, system::N + used::N););
#[cfg(target_os = "HOST")] number!(only_host, 7);
#[cfg(target_os = "OTHER")] number!(only_target, 8);
"#,
    );
    write("on_target.rs", "pub const N: u32 = 3;");
    write(
        "used.rs",
        r#"#[cfg(target_os = "HOST")] #[macro_export]
macro_rules! for_host { ($($item:tt)*) => { $($item)* } }
pub const N: u32 = if cfg!(target_os = "HOST") { 10 } else { 20 };
"#,
    );
    let build = |main: &str| {
        write("main.rs", main);
        let mut command = badc();
        command.args(["-fsyntax-only", target]);
        command.args(["--extern", "used=used.rs", "--extern", "mac=mac.rs"]);
        command.args(["--extern-deps", ":mac", "--extern-deps", "mac:used"]);
        command.env("BADC_PROC_MACRO_CACHE", dir.join("cache"));
        let out = command.arg("main.rs").current_dir(&dir).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.success(), errors)
    };
    for n in [1, 2] {
        write("on_host.rs", &format!("pub const N: u32 = {n};"));
        let sum = n + 10;
        let main =
            "const _: () = assert!(mac::number!() == SUM && mac::only_host!() == 7); fn main() {}";
        let (is_right, errors) = build(&main.replace("SUM", &sum.to_string()));
        assert!(is_right, "{sum}: {errors}");
    }
    let (is_found, errors) = build("fn main() { mac::only_target!(); }");
    let message = "cannot find macro `mac::only_target`";
    assert!(!is_found && errors.contains(message), "{errors}");
}

/// One name cannot stand for two crates.
#[test]
fn a_crate_has_one_file() {
    let dir = TempDir::new("badc-cli-rust-extern-twice");
    for (file, value) in [("a.rs", 1), ("b.rs", 2)] {
        std::fs::write(dir.join(file), format!("pub const N: u32 = {value};")).unwrap();
    }
    let main = "const _: () = assert!(one::N == 1 && two::N == 1); fn main() {}";
    std::fs::write(dir.join("main.rs"), main).unwrap();
    let check = |externs: &[&str]| {
        let externs = externs.iter().flat_map(|of| ["--extern", of]);
        let mut command = badc();
        command.args(externs).args(["-fsyntax-only", "main.rs"]);
        let out = command.current_dir(&dir).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.success(), errors)
    };
    let (is_right, errors) = check(&["one=a.rs", "two=a.rs", "one=a.rs"]);
    assert!(is_right, "{errors}");
    let (is_right, errors) = check(&["one=a.rs", "two=a.rs", "one=b.rs"]);
    let message = "--extern gives the crate `one` twice, as `a.rs` and `b.rs`";
    assert!(!is_right && errors.contains(message), "{errors}");
}

/// A crate whose record is in the cache is parsed again when something that its parse has read is
/// different, or the macros and names in a crate that it uses.
#[test]
fn a_crate_that_is_the_same_is_not_parsed_again() {
    let dir = TempDir::new("badc-cli-rust-crate-records");
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    // A small crate has no record.
    let many = |prefix: &str| -> String {
        let one = |n| format!("pub fn {prefix}{n}(x: u32) -> u32 {{ let y = x + {n}; y * 2 }}\n");
        (0..100).map(one).collect()
    };
    let low = "#[macro_export] macro_rules! low { () => { $crate::low1(1) } }
#[path = \"part.rs\"] pub mod part;
";
    let high = "pub fn high() -> String {
    format!(\"{} {} {}\", low::low!(), option_env!(\"HIGH\").unwrap_or(\"-\"), include_str!(\"text\"))
}
";
    write("low.rs", &(low.to_string() + &many("low")));
    write("part.rs", "pub fn part() -> u32 { 1 }");
    write("high.rs", &(high.to_string() + &many("high")));
    write("text", "text");
    write("small.rs", "pub fn small() {}");
    write(
        "main.rs",
        "fn main() { small::small(); print!(\"{} {}\", high::high(), low::part::part()); }",
    );
    // Returns what the program prints, and the number of the crates that were parsed.
    let run = |variable: Option<&str>, options: &[&str]| {
        let mut command = badc();
        for name in ["small", "low", "high"] {
            command.args(["--extern", &format!("{name}={name}.rs")]);
        }
        command
            .args(["-q", "main.rs", "-o", "main.exe"])
            .args(options);
        command.env("BADC_PROC_MACRO_CACHE", dir.join("cache"));
        command.env("BADC_RUST_STATS", "1").env_remove("HIGH");
        command.envs(variable.map(|value| ("HIGH", value)));
        let out = command.current_dir(&dir).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{errors}");
        let parsed = errors.split(" parsed=").nth(1).unwrap().split(' ').next();
        let out = Command::new(dir.join("main.exe")).output().unwrap();
        let out = String::from_utf8_lossy(&out.stdout).into_owned();
        (out, parsed.unwrap().parse::<usize>().unwrap())
    };
    let is = |text: &str, parsed: usize| (String::from(text), parsed);
    // What nothing has used for long goes when there is something new.
    let old = dir.join("cache/rs_old.crate");
    std::fs::create_dir_all(dir.join("cache")).unwrap();
    std::fs::write(&old, "old").unwrap();
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
    let file = std::fs::File::options().write(true).open(&old).unwrap();
    file.set_modified(long_ago).unwrap();
    drop(file);
    // The program itself is always parsed, and so is the small crate.
    assert_eq!(run(None, &[]), is("4 - text 1", 4));
    assert!(!old.exists());
    assert_eq!(run(None, &[]), is("4 - text 1", 2));
    // The body of a function concerns no other crate, but a macro does.
    write("part.rs", "pub fn part() -> u32 { let two = 2; two }");
    assert_eq!(run(None, &[]), is("4 - text 2", 3));
    assert_eq!(run(None, &[]), is("4 - text 2", 2));
    write("low.rs", &(low.replace("(1)", "(2)") + &many("low")));
    assert_eq!(run(None, &[]), is("6 - text 2", 4));
    // What the crate reads besides its source.
    write("text", "other");
    assert_eq!(run(None, &[]), is("6 - other 2", 3));
    assert_eq!(run(Some("set"), &[]), is("6 set other 2", 3));
    assert_eq!(run(Some("set"), &[]), is("6 set other 2", 2));
    assert_eq!(
        run(Some("set"), &["--extern-cfg", "high:new"]),
        is("6 set other 2", 3)
    );

    for record in std::fs::read_dir(dir.join("cache")).unwrap() {
        let record = record.unwrap().path();
        let mut bytes = std::fs::read(&record).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        std::fs::write(record, bytes).unwrap();
    }
    assert_eq!(run(Some("set"), &[]), is("6 set other 2", 4));
    assert_eq!(run(Some("set"), &[]), is("6 set other 2", 2));
}

/// A crate of macros whose program is in the cache is not parsed again, nor is what only the
/// macros are made of, until something that the parse has read is different.
#[test]
fn macros_in_the_cache_are_used_without_a_parse_of_their_crates() {
    let dir = TempDir::new("badc-cli-rust-macro-records");
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let mac = "extern crate proc_macro;
mod part;
const ALL: &[Option<&str>] = &[Some(part::TEXT), Some(low::TEXT), option_env!(\"MACRO_TEXT\")];
#[proc_macro]
pub fn all(_: proc_macro::TokenStream) -> proc_macro::TokenStream {
    format!(\"{:?}\", ALL.iter().flatten().copied().collect::<String>()).parse().unwrap()
}
";
    write("mac.rs", mac);
    write("part.rs", "pub const TEXT: &str = \"part\";");
    write("low.rs", "pub const TEXT: &str = \" low\";");
    // Compiles `main.rs`. Returns the number of the files that were read, and the messages.
    let compile = |main: &str, text: Option<&str>| {
        write("main.rs", main);
        let mut command = badc();
        command.args(["--extern", "low=low.rs", "--extern", "mac=mac.rs"]);
        command.args(["--extern-deps", "low:", "--extern-deps", "mac:low"]);
        command.args(["--extern-deps", ":mac", "-q", "main.rs", "-o", "main.exe"]);
        command.env("BADC_PROC_MACRO_CACHE", dir.join("cache"));
        command.env("BADC_RUST_STATS", "1").env_remove("MACRO_TEXT");
        command.envs(text.map(|text| ("MACRO_TEXT", text)));
        let _ = std::fs::remove_file(dir.join("main.exe"));
        let out = command.current_dir(&dir).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr).into_owned();
        let files = errors.split(" files=").nth(1).unwrap_or("0 ");
        let files: usize = files.split(' ').next().unwrap().parse().unwrap();
        let is_message = |line: &&str| !line.starts_with("rust-");
        let errors: Vec<&str> = errors.lines().filter(is_message).collect();
        (files, errors.join("\n"))
    };
    let program = "fn main() { print!(\"{}\", mac::all!()); }";
    // The program prints `want`. Returns the number of the files that were read.
    let expect = |text: Option<&str>, want: &str| {
        let (files, errors) = compile(program, text);
        let out = Command::new(dir.join("main.exe")).output();
        let out = out.unwrap_or_else(|e| panic!("{want}: {e}: {errors}"));
        assert_eq!(String::from_utf8_lossy(&out.stdout), want);
        files
    };
    let all = expect(None, "part low");
    let without_macros = all - 3;
    assert_eq!(expect(None, "part low"), without_macros);
    // A variable that was not set, one that is not set any more, and a file of each crate.
    assert_eq!(expect(Some("!"), "part low!"), all);
    assert_eq!(expect(Some("!"), "part low!"), without_macros);
    write("part.rs", "pub const TEXT: &str = \"other\";");
    assert_eq!(expect(None, "other low"), all);
    write("low.rs", "pub const TEXT: &str = \" one\";");
    assert_eq!(expect(None, "other one"), all);
    assert_eq!(expect(None, "other one"), without_macros);

    // Another macro in the crate, whose record does not have it.
    let more = "#[proc_macro]
pub fn more(_: proc_macro::TokenStream) -> proc_macro::TokenStream { \"7\".parse().unwrap() }
";
    let program = "const _: () = assert!(mac::more!() == 7); fn main() { mac::all!(); }";
    let expect_new_record = || {
        assert_eq!(compile(program, None), (all, String::new()));
        assert_eq!(compile(program, None), (without_macros, String::new()));
    };
    assert!(!compile(program, None).1.is_empty());
    write("mac.rs", &(mac.to_string() + more));
    expect_new_record();

    // Damaged records are made again, and so are records without their program.
    let cached = |is_record: bool| {
        let files = std::fs::read_dir(dir.join("cache")).unwrap();
        let files = files.map(|file| file.unwrap().path());
        let files = files.filter(|file| file.extension().is_some_and(|e| e == "rec") == is_record);
        files.collect::<Vec<_>>()
    };
    for record in cached(true) {
        let mut bytes = std::fs::read(&record).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        std::fs::write(record, bytes).unwrap();
    }
    expect_new_record();
    for file in cached(false) {
        std::fs::remove_file(file).unwrap();
    }
    expect_new_record();

    // The errors of a program are the same with the record.
    for wrong in [
        "use low::TEXT; fn main() { mac::all!(); mac::none!(); lov::a(); }",
        "use low::TEXT; fn main() { let n: u8 = mac::all!(); mac::part::a(); macc::b(); }",
    ] {
        let with_record = compile(wrong, None).1;
        for record in cached(true) {
            std::fs::remove_file(record).unwrap();
        }
        assert!(!with_record.is_empty(), "{wrong}");
        assert_eq!(compile(wrong, None).1, with_record);
    }

    // A file that the parse has looked for and that is there now.
    write("part/mod.rs", "pub const TEXT: &str = \"\";");
    let (_, errors) = compile(program, None);
    let message = "ambiguous file for module `part`: both `part.rs` and `part/mod.rs` exist";
    assert!(errors.contains(message), "{errors}");
}

/// The tokens that a procedural macro gets and gives keep their positions, their spacing, and the
/// contexts of their names.
#[test]
fn rust_procedural_macros_keep_places_and_contexts() {
    let dir = TempDir::new("badc-cli-rust-pm-places");
    let file = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        path
    };
    let macros = file(
        "places.rs",
        r##"extern crate proc_macro;
use proc_macro::*;

fn ident(name: &str, span: Span) -> TokenTree { Ident::new(name, span).into() }

/// The line, the column, and the text of the first token, and all of them printed.
#[proc_macro]
pub fn place(args: TokenStream) -> TokenStream {
    let span = args.clone().into_iter().next().unwrap().span();
    let text = span.source_text().unwrap_or_default();
    let all = args.to_string();
    format!("({}, {}, {text:?}, {all:?})", span.line(), span.column()).parse().unwrap()
}

#[proc_macro]
pub fn same(args: TokenStream) -> TokenStream { args }

fn with_local(span: Span, args: TokenStream) -> TokenStream {
    let mut body: TokenStream = "let".parse().unwrap();
    body.extend([ident("x", span)]);
    body.extend("= 100;".parse::<TokenStream>().unwrap());
    body.extend(args);
    body.extend("+".parse::<TokenStream>().unwrap());
    body.extend([ident("x", span)]);
    TokenTree::from(Group::new(Delimiter::Brace, body)).into()
}

/// `{ let x = 100; args + x }`, where `x` is seen only by the macro, or by everybody.
#[proc_macro]
pub fn own_local(args: TokenStream) -> TokenStream { with_local(Span::mixed_site(), args) }
#[proc_macro]
pub fn shared_local(args: TokenStream) -> TokenStream { with_local(Span::call_site(), args) }

/// The names of the parameters as they are given, and the literals that the macro makes.
#[proc_macro]
pub fn literals(_: TokenStream) -> TokenStream {
    let all = [
        Literal::f64_unsuffixed(2.5), Literal::f32_suffixed(1.0), Literal::i64_suffixed(-7), Literal::string("a\"\n\u{e9}"),
        Literal::character('\''), Literal::byte_string(b"\0\xff'"), "0x1F_u8".parse().unwrap(),
    ];
    let mut out = TokenStream::new();
    for literal in all {
        out.extend([TokenTree::from(literal), Punct::new(',', Spacing::Alone).into()]);
    }
    TokenTree::from(Group::new(Delimiter::Parenthesis, out)).into()
}

/// Counts what `>>`, a lifetime, and a group are to a macro.
#[proc_macro]
pub fn kinds(args: TokenStream) -> TokenStream {
    let kind = |t: TokenTree| match t {
        TokenTree::Group(g) => format!("{:?}({})", g.delimiter(), g.stream().into_iter().count()),
        TokenTree::Ident(i) => format!("i:{i}"),
        TokenTree::Punct(p) => format!("{p}{}", if p.spacing() == Spacing::Joint { "+" } else { "" }),
        TokenTree::Literal(l) => format!("l:{l}"),
    };
    let text = args.into_iter().map(kind).collect::<Vec<_>>().join(" ");
    TokenTree::from(Literal::string(&text)).into()
}

#[proc_macro_derive(Fields, attributes(name))]
pub fn fields(item: TokenStream) -> TokenStream {
    let text = item.to_string();
    let is_joined = text.contains(">>");
    format!("impl S {{ const JOINED: bool = {is_joined}; }}").parse().unwrap()
}

/// Has the name of the attribute that belongs to the derive.
#[proc_macro_attribute]
pub fn name(_: TokenStream, item: TokenStream) -> TokenStream {
    let mut out: TokenStream = "#[derive(::places::Fields)] #[name(again)]".parse().unwrap();
    out.extend(item);
    out
}
"##,
    );
    let main = file(
        "main.rs",
        r##"use places::*;

macro_rules! through {
    ($e:expr) => {{ let x = 10; same!($e + x) }};
}
macro_rules! nested {
    ($e:expr) => {{ let x = 10; own_local!($e + x) }};
}
macro_rules! path {
    () => { same!($crate::VALUE) };
}
const VALUE: i32 = 5;

#[name(first)]
struct S(Option<std::ops::Range<Vec<u8>>>);

fn main() {
    let x = 1;
    let first = place!(x  +  self::VALUE, 'a' );
    assert_eq!(first, (19, 24, "x", "x + self::VALUE, 'a'"));
    assert_eq!(through!(x), 11);
    assert_eq!(own_local!(x), 101);
    assert_eq!(shared_local!(x), 200);
    assert_eq!(nested!(x), 111);
    assert_eq!(path!(), 5);
    assert_eq!(literals!(), (2.5, 1f32, -7i64, "a\"\n\u{e9}", '\'', b"\0\xff'", 0x1Fu8));
    assert_eq!(kinds!(a>>=b 'c { } r#fn _ -1.5), "i:a >+ >+ = i:b '+ i:c Brace(0) i:r#fn i:_ - l:1.5");
    assert!(S::JOINED);
    let _ = S(None).0;
    std::process::exit(42)
}
"##,
    );
    let error = file(
        "error.rs",
        r##"use places::same;
fn main() {
    same! {
        let _a = 1;
        let _b: u8 = "text";
    }
}
"##,
    );
    let run = |root: &std::path::Path, out: &std::path::Path, options: &[&str]| {
        let mut command = badc();
        command.args(options).arg("--extern");
        command.arg(format!("places={}", macros.display()));
        command.arg("-o").arg(out).arg(root).output().unwrap()
    };
    let exe = exe_path(&dir, "places_main");
    for options in [&[][..], &["--rust-optimize-macros"]] {
        let built = run(&main, &exe, options);
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert!(built.status.success(), "{options:?}: {stderr}");
        let code = Command::new(&exe).status().unwrap().code();
        assert_eq!(code, Some(42), "{options:?}");
    }

    // An error in the expansion is at the token of the invocation that has it.
    let failed = run(&error, &exe, &[]);
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(!failed.status.success());
    assert!(stderr.contains("error.rs:5:22: error"), "{stderr}");
}

#[test]
fn rust_func_proc_macro_and_multiversion_extern_dep() {
    let dir = TempDir::new("badc-cli-rust-pm-mv");

    // Function-like proc-macro crate.
    let pm_src = dir.join("my_pm.rs");
    std::fs::write(
        &pm_src,
        r#"
extern crate proc_macro;
use proc_macro::TokenStream;

#[proc_macro]
pub fn make_fn(input: TokenStream) -> TokenStream {
    let s = input.to_string();
    let name = s.trim();
    let code = format!("pub fn {name}() -> i32 {{ 123 }}");
    code.parse().unwrap()
}

#[proc_macro]
pub fn double_expr(input: TokenStream) -> TokenStream {
    let s = input.to_string();
    let code = format!("(({s}) * 2)");
    code.parse().unwrap()
}

#[proc_macro]
pub fn int_ty(_input: TokenStream) -> TokenStream {
    "i32".parse().unwrap()
}

#[proc_macro]
pub fn pat_lit(input: TokenStream) -> TokenStream {
    input
}

#[proc_macro]
pub fn doc_str(input: TokenStream) -> TokenStream {
    let s = input.to_string();
    format!("\"generated: {}\"", s.trim()).parse().unwrap()
}

#[proc_macro]
pub fn shown(input: TokenStream) -> TokenStream {
    format!("{:?}", input.to_string()).parse().unwrap()
}
"#,
    )
    .unwrap();

    // Two incompatible versions of crate `dep`.
    let dep1_src = dir.join("dep_v1.rs");
    std::fs::write(
        &dep1_src,
        r#"
pub fn version() -> i32 { 1 }
pub struct Tag { pub v1_field: i32 }

#[macro_export]
macro_rules! dep_ver {
    () => { $crate::version() + 100 };
}
"#,
    )
    .unwrap();

    let dep2_src = dir.join("dep_v2.rs");
    std::fs::write(
        &dep2_src,
        r#"
pub fn version() -> i32 { 2 }
pub struct Tag { pub v2_a: i32, pub v2_b: i32 }

#[macro_export]
macro_rules! dep_ver {
    () => { $crate::version() + 200 };
}
"#,
    )
    .unwrap();

    // Middle crate depends on `dep` mapped to `dep_v1`.
    let mid_src = dir.join("mid.rs");
    std::fs::write(
        &mid_src,
        r#"
pub fn from_mid() -> i32 {
    let t = dep::Tag { v1_field: dep::version() };
    t.v1_field + dep::dep_ver!()
}
"#,
    )
    .unwrap();

    // Primary crate depends on `dep` mapped to `dep_v2`, calls `mid`, and invokes all function-like proc macros.
    let main_src = dir.join("main.rs");
    std::fs::write(
        &main_src,
        r#"
use my_pm::double_expr as dbl;

#[doc = my_pm::doc_str!(hello)]
my_pm::make_fn!(generated_answer);

fn main() {
    let x: my_pm::int_ty!() = dbl!(21);
    assert_eq!(x, 42);
    assert_eq!(generated_answer(), 123);

    let matched = match x {
        my_pm::pat_lit!(42) => 1,
        _ => 0,
    };
    assert_eq!(matched, 1);

    // A float literal that ends in a dot stays one token.
    assert_eq!(my_pm::shown!(x / 256., y).replace(' ', ""), "x/256.,y");

    // Multi-version dep isolation: mid sees dep_v1 (1 + 101 = 102), main sees dep_v2 (2 + 202 = 204).
    let t2 = dep::Tag { v2_a: dep::version(), v2_b: dep::dep_ver!() };
    assert_eq!(t2.v2_a + t2.v2_b, 204);
    assert_eq!(mid::from_mid(), 102);
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("pm_mv_{tag}"));
        let out = badc()
            .args(&flags)
            .arg("--extern")
            .arg(format!("my_pm={}", pm_src.display()))
            .arg("--extern")
            .arg(format!("dep_v1={}", dep1_src.display()))
            .arg("--extern")
            .arg(format!("dep_v2={}", dep2_src.display()))
            .arg("--extern")
            .arg(format!("mid={}", mid_src.display()))
            .arg("--extern-dep")
            .arg("mid:dep=dep_v1")
            .arg("--extern-dep")
            .arg(":dep=dep_v2")
            .arg(&main_src)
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
            "run ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

#[test]
fn cli_rust_named_thread_tls_and_transparent_abi() {
    let dir = TempDir::new("badc-cli-rust-thread-tls-abi");
    let src = dir.join("main.rs");
    std::fs::write(
        &src,
        r#"
use std::sync::mpsc;

#[repr(transparent)]
#[derive(Copy, Clone)]
struct PairF32([f32; 2]);

extern "C" fn sum_pair(p: PairF32) -> f32 {
    p.0[0] + p.0[1]
}

fn main() {
    assert_eq!(std::thread::current().name(), Some("main"));
    let main_id = std::thread::current().id();
    let (tx, rx) = mpsc::channel();
    let jh = std::thread::Builder::new()
        .name(String::from("badc-worker"))
        .spawn(move || {
            let cur = std::thread::current();
            assert_eq!(cur.name(), Some("badc-worker"));
            assert_ne!(cur.id(), main_id);
            tx.send(sum_pair(PairF32([1.5, 2.5]))).unwrap();
            42i32
        })
        .unwrap();
    assert_eq!(jh.thread().name(), Some("badc-worker"));
    assert_eq!(jh.join().unwrap(), 42);
    assert_eq!(rx.recv().unwrap(), 4.0);
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("th_{tag}"));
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
            "run ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

#[cfg(unix)]
#[test]
fn cli_rust_variadic_fcntl_nonblocking_sockets() {
    let dir = TempDir::new("badc-cli-rust-fcntl-nonblock");
    let src = dir.join("nb.rs");
    std::fs::write(
        &src,
        r#"
use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;
use std::os::unix::net::UnixStream;

fn main() {
    // External variadic `fcntl(fd, F_SETFL, ...)` must pass varargs per host ABI
    // (on the stack on Apple Silicon macOS arm64) so non-blocking sockets return WouldBlock.
    let (mut rx, mut tx) = UnixStream::pair().unwrap();
    rx.set_nonblocking(true).unwrap();
    let mut tmp = [0u8; 8];
    assert_eq!(rx.read(&mut tmp).unwrap_err().kind(), ErrorKind::WouldBlock);
    tx.write_all(b"ping").unwrap();
    let n = rx.read(&mut tmp).unwrap();
    assert_eq!(&tmp[..n], b"ping");

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    assert_eq!(listener.accept().unwrap_err().kind(), ErrorKind::WouldBlock);
}
"#,
    )
    .unwrap();

    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("nb_{tag}"));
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
            "run ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

#[test]
fn cli_rust_reexported_use_as_main_and_freestanding_extern_asm() {
    let dir = TempDir::new("badc-cli-rust-reexported-main");

    // 1. Re-exported `use path::to::fn as main;` entry point returning `Result<(), &str>`.
    let use_main_src = dir.join("use_as_main.rs");
    std::fs::write(
        &use_main_src,
        r#"
mod entry {
    pub fn real_main() -> Result<(), &'static str> {
        println!("USE_AS_MAIN_PASS");
        Ok(())
    }
}

use entry::real_main as main;
"#,
    )
    .unwrap();
    for (tag, flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("use_as_main_{tag}"));
        let out = badc()
            .args(&flags)
            .arg(&use_main_src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "use_as_main build ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert!(
            run.status.success(),
            "use_as_main run ({tag}) failed (rc={:?}):\nstdout={}\nstderr={}",
            run.status.code(),
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(
            String::from_utf8_lossy(&run.stdout).contains("USE_AS_MAIN_PASS"),
            "unexpected stdout ({tag}): {}",
            String::from_utf8_lossy(&run.stdout)
        );
    }

    // 2. Freestanding bare-metal ELF `.o` emission with `.extern` in `global_asm!`
    //    for both Linux x86_64 and Linux aarch64 (used by openhcl_boot and sidecar).
    let fs_src = dir.join("freestanding_boot.rs");
    std::fs::write(
        &fs_src,
        r#"
#![no_std]

core::arch::global_asm!(
    ".extern __boot_ext_sym",
    ".globl _boot_stub",
    "_boot_stub:",
    "nop",
);

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    loop {}
}
"#,
    )
    .unwrap();
    for target in ["linux-x64", "linux-aarch64"] {
        for (tag, opt_flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
            let obj = dir.join(format!("boot_{target}_{tag}.o"));
            let out = badc()
                .arg("-c")
                .arg("--freestanding")
                .arg(format!("--target={target}"))
                .args(&opt_flags)
                .arg(&fs_src)
                .arg("-o")
                .arg(&obj)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "freestanding {target} ({tag}) failed:\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let bytes = std::fs::read(&obj).unwrap();
            assert!(
                bytes.len() > 64 && &bytes[0..4] == b"\x7fELF",
                "expected ELF object for {target} ({tag})"
            );
        }
        // The library of the crate `std`, which the program has not, is not looked for.
        let image = dir.join(format!("boot_{target}"));
        let linked = badc()
            .args(["-q", "--freestanding", "--entry=_start"])
            .arg(format!("--target={target}"))
            .arg(&fs_src)
            .arg("-o")
            .arg(&image)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&linked.stderr);
        assert!(linked.status.success(), "{target}: {text}");
    }
}

/// A system that `std` does not know has `core` and `alloc` only (Reference,
/// `names.preludes.extern.no_std`).
#[test]
fn cli_rust_a_system_without_std() {
    let dir = TempDir::new("badc-cli-rust-no-std");
    let compile = |target: &str, text: &str| {
        let src = dir.join("a.rs");
        std::fs::write(&src, text).unwrap();
        let mut badc = Command::new(env!("CARGO_BIN_EXE_badc"));
        badc.arg("-c").arg(format!("--target={target}"));
        badc.arg("-o").arg(dir.join("a.o")).arg(&src);
        badc.output().unwrap()
    };
    let program = r#"
#![no_std]
#![no_main]
extern crate alloc;
use alloc::{collections::BTreeMap, format, vec::Vec};
use core::alloc::{GlobalAlloc, Layout};

const _: () = assert!(cfg!(target_os = "corgos") && !cfg!(unix) && !cfg!(windows));

struct None;
unsafe impl GlobalAlloc for None {
    unsafe fn alloc(&self, _: Layout) -> *mut u8 {
        core::ptr::null_mut()
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[global_allocator]
static ALLOCATOR: None = None;

#[panic_handler]
fn stop(info: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::black_box(info.location());
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start(n: usize) -> ! {
    let map: BTreeMap<usize, Vec<u8>> = (0..n).map(|i| (i, format!("{i}").into())).collect();
    panic!("{:?} {}", map, "1.5".parse::<f64>().unwrap());
}
"#;
    for target in ["corgos-x64", "corgos-aarch64"] {
        let made = compile(target, program);
        assert!(made.status.success(), "{made:?}");
        let refused = compile(target, "fn main() {}\n");
        let message = String::from_utf8_lossy(&refused.stderr);
        assert!(!refused.status.success());
        assert!(message.contains("can't find crate for `std`"), "{message}");
    }
}

/// A program with a `#[panic_handler]` has no other one (Reference, `panic.panic_handler`), so
/// it refers to neither `std` nor the C library.
#[test]
fn cli_rust_a_panic_handler_does_not_unwind() {
    let dir = TempDir::new("badc-cli-rust-handler");
    let (src, object) = (dir.join("a.rs"), dir.join("a.o"));
    let text = r#"
#![no_std]
#![no_main]

struct Guard<'a>(&'a mut i32);
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        *self.0 = 0;
    }
}

#[panic_handler]
fn stop(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
pub extern "C" fn start(values: &[i32; 4], i: usize, busy: &mut i32) -> i32 {
    let _guard = Guard(busy);
    values[i]
}
"#;
    std::fs::write(&src, text).unwrap();
    let targets = [
        "linux-x64",
        "linux-aarch64",
        "macos-aarch64",
        "windows-x64",
        "windows-arm64",
    ];
    for (target, level) in targets.iter().flat_map(|t| [(t, "-O0"), (t, "-O")]) {
        let mut badc = Command::new(env!("CARGO_BIN_EXE_badc"));
        badc.args(["-c", level, "-o"]).arg(&object).arg(&src);
        let made = badc.arg(format!("--target={target}")).output().unwrap();
        assert!(made.status.success(), "{made:?}");
        let text = String::from_utf8_lossy(&std::fs::read(&object).unwrap()).into_owned();
        let found = ["malloc", "abort", "Stderr"]
            .into_iter()
            .find(|name| text.contains(name));
        assert_eq!(found, None, "{target} {level}");
    }
}

/// `raw-dylib` is a kind of Windows only (Reference, `items.extern.attributes.link.raw-dylib`).
#[test]
fn cli_rust_raw_dylib_is_for_windows_targets() {
    let dir = TempDir::new("badc-cli-rust-raw-dylib");
    let src = dir.join("a.rs");
    let text =
        "#[link(name = \"a\", kind = \"raw-dylib\")]\nunsafe extern \"C\" {}\nfn main() {}\n";
    std::fs::write(&src, text).unwrap();
    let check = |target: &str| {
        let mut badc = Command::new(env!("CARGO_BIN_EXE_badc"));
        badc.arg("-fsyntax-only").arg(format!("--target={target}"));
        badc.arg(&src).output().unwrap()
    };
    assert!(check("windows-x64").status.success());
    let refused = check("linux-x64");
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success());
    let wanted = "link kind `raw-dylib` is only supported on Windows targets";
    assert!(message.contains(wanted), "{message}");
}

#[test]
fn cli_rust_windows_pe_linkme_trycopy_raw_dylib_and_should_panic() {
    let dir = TempDir::new("badc-cli-rust-win-pe");

    // 1. Cross-link PE binaries for both windows-x64 and windows-arm64 with:
    //    - `raw-dylib` System32 DLL imports (`kernel32.dll`)
    //    - zero-sized `#[link_section]` `.linkme_*$a`/`$b`/`$c` markers
    //    - custom dot-prefixed `.trycopy` section via inline asm `.pushsection`
    //    - locally exported `extern "C"` anchor resolution
    let pe_src = dir.join("win_pe_features.rs");
    std::fs::write(
        &pe_src,
        r#"
#[link(name = "kernel32.dll", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
}

#[unsafe(no_mangle)]
pub extern "C" fn __win_local_anchor() -> u32 {
    7
}

unsafe extern "C" {
    #[link_name = "__win_local_anchor"]
    fn call_anchor() -> u32;
}

#[unsafe(link_section = ".linkme_PROBES$a")]
static PROBES_START: [u64; 0] = [];
#[used]
#[unsafe(link_section = ".linkme_PROBES$b")]
static PROBE_ENTRY: u64 = 0x1122_3344_5566_7788;
#[unsafe(link_section = ".linkme_PROBES$c")]
static PROBES_END: [u64; 0] = [];

fn emit_trycopy_entry() {
    unsafe {
        core::arch::asm!(
            "2:",
            "nop",
            "3:",
            ".pushsection .trycopy,\"dr\"\n.balign 4\n.long 2b - .\n.long 3b - .\n.long 0\n.popsection",
            options(nostack)
        );
    }
}

fn main() {
    emit_trycopy_entry();
    let pid = unsafe { GetCurrentProcessId() };
    let anchor = unsafe { call_anchor() };
    let start = PROBES_START.as_ptr() as usize;
    let end = PROBES_END.as_ptr() as usize;
    if pid == 0 || anchor != 7 || end.wrapping_sub(start) != 8 {
        std::process::exit(1);
    }
}
"#,
    )
    .unwrap();

    for (target, expected_machine) in [("windows-x64", 0x8664u16), ("windows-arm64", 0xaa64u16)] {
        for (tag, opt_flags) in [("o0", vec!["-O0"]), ("opt", vec!["-O", "--verify-ssa"])] {
            let exe = dir.join(format!("win_pe_{target}_{tag}.exe"));
            let out = badc()
                .arg(format!("--target={target}"))
                .args(&opt_flags)
                .arg(&pe_src)
                .arg("-o")
                .arg(&exe)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "PE build {target} ({tag}) failed:\n{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let bytes = std::fs::read(&exe).unwrap();
            assert!(bytes.len() > 0x200 && &bytes[0..2] == b"MZ");
            let pe_off = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
            assert_eq!(&bytes[pe_off..pe_off + 4], b"PE\0\0");
            let machine = u16::from_le_bytes(bytes[pe_off + 4..pe_off + 6].try_into().unwrap());
            assert_eq!(machine, expected_machine);
            let nsec =
                u16::from_le_bytes(bytes[pe_off + 6..pe_off + 8].try_into().unwrap()) as usize;
            let opt_sz =
                u16::from_le_bytes(bytes[pe_off + 20..pe_off + 22].try_into().unwrap()) as usize;
            let sec_off = pe_off + 24 + opt_sz;
            let mut trycopy_vsize = None;
            let mut linkme_vsize = None;
            for i in 0..nsec {
                let off = sec_off + i * 40;
                let name = &bytes[off..off + 8];
                let vsize = u32::from_le_bytes(bytes[off + 8..off + 12].try_into().unwrap());
                if name == b".trycopy" {
                    trycopy_vsize = Some(vsize);
                } else if name == b".linkme_" {
                    linkme_vsize = Some(vsize);
                }
            }
            assert_eq!(
                trycopy_vsize,
                Some(12),
                "expected 12-byte .trycopy PE section for {target} ({tag})"
            );
            assert_eq!(
                linkme_vsize,
                Some(8),
                "expected 8-byte .linkme_ PE section (0-byte $a/$c markers) for {target} ({tag})"
            );
        }
    }

    // 2. Cross-link `--rust-test` binary with `#[should_panic]` for both Windows targets.
    let sp_src = dir.join("win_should_panic.rs");
    std::fs::write(
        &sp_src,
        r#"
#[test]
fn passes_normally() {
    assert_eq!(2 + 2, 4);
}

#[test]
#[should_panic]
fn panics_as_expected() {
    panic!("expected boom");
}
"#,
    )
    .unwrap();
    for target in ["windows-x64", "windows-arm64"] {
        let exe = dir.join(format!("win_sp_{target}.exe"));
        let out = badc()
            .arg("--rust-test")
            .arg(format!("--target={target}"))
            .arg("-O")
            .arg("--verify-ssa")
            .arg(&sp_src)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "Windows --rust-test should_panic build {target} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let bytes = std::fs::read(&exe).unwrap();
        assert!(bytes.len() > 0x200 && &bytes[0..2] == b"MZ");
    }
}

#[test]
fn cli_rust_typed_catch_unwind_and_bufwriter_file_drop() {
    let dir = TempDir::new("badc-cli-rust-typed-catch-unwind-bw");
    let src = dir.join("main.rs");
    let out_file = dir.join("bw_out.txt");
    let out_file_lit = out_file.display().to_string().replace('\\', "\\\\");
    std::fs::write(
        &src,
        format!(
            r#"
use std::fs::File;
use std::io::{{BufWriter, Write}};
use std::panic::{{AssertUnwindSafe, catch_unwind, panic_any, resume_unwind}};

struct FatalMarker(u32);

fn main() {{
    let caught = catch_unwind(AssertUnwindSafe(|| {{
        let inner = catch_unwind(AssertUnwindSafe(|| {{
            panic_any(FatalMarker(77));
        }}));
        if let Err(payload) = inner {{
            resume_unwind(payload);
        }}
    }}));
    let ok = match caught {{
        Err(p) => p.downcast_ref::<FatalMarker>().is_some_and(|m| m.0 == 77),
        Ok(()) => false,
    }};
    assert!(ok, "typed panic payload mismatch");
    // Cross-thread panic propagation: main holds a catch_unwind while a worker
    // thread panics with a typed payload, returned via JoinHandle::join() and
    // rethrown on the main thread (mirrors rustc's catch_fatal_errors + worker).
    let cross = catch_unwind(AssertUnwindSafe(|| {{
        let h = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {{
                panic_any(FatalMarker(99));
            }})
            .unwrap();
        if let Err(payload) = h.join() {{
            resume_unwind(payload);
        }}
    }}));
    let cross_ok = match cross {{
        Err(p) => p.downcast_ref::<FatalMarker>().is_some_and(|m| m.0 == 99),
        Ok(()) => false,
    }};
    assert!(cross_ok, "cross-thread panic payload mismatch");
    {{
        let f = File::create("{out_file_lit}").unwrap();
        let mut bw = BufWriter::new(f);
        bw.write_all(b"flushed-on-drop").unwrap();
    }}
}}
"#,
        ),
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let _ = std::fs::remove_file(&out_file);
        let bin = exe_path(&dir, &format!("test_{tag}"));
        let mut cmd = badc();
        for a in extra {
            cmd.arg(a);
        }
        let build = cmd.arg(&src).arg("-o").arg(&bin).output().unwrap();
        assert!(
            build.status.success(),
            "build {tag} failed:\n{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert!(
            run.status.success(),
            "run {tag} failed (status {:?}):\n{}",
            run.status,
            String::from_utf8_lossy(&run.stderr)
        );
        let text = std::fs::read_to_string(&out_file).unwrap();
        assert_eq!(text, "flushed-on-drop");
    }
}

#[test]
fn cli_rust_binary_include_bytes_and_windows_catch_unwind_link() {
    let dir = TempDir::new("badc-cli-rust-bin-include-bytes");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let payload: Vec<u8> = vec![0x00, 0xFF, 0xFE, 0x80, 0xC3, 0x28, 0x42, 0x13, 0x37];
    std::fs::write(dir.join("raw.bin"), &payload).unwrap();
    std::fs::write(sub.join("nested.bin"), &payload).unwrap();
    std::fs::write(
        sub.join("inc.rs"),
        r#"static NESTED: &[u8] = include_bytes!("nested.bin");"#,
    )
    .unwrap();
    let src = dir.join("main.rs");
    std::fs::write(
        &src,
        r#"
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any, resume_unwind};

static DIRECT: &[u8] = include_bytes!("raw.bin");
include!("sub/inc.rs");

struct Code(u32);

fn main() {
    let expected: [u8; 9] = [0x00, 0xFF, 0xFE, 0x80, 0xC3, 0x28, 0x42, 0x13, 0x37];
    assert_eq!(DIRECT.len(), expected.len());
    assert_eq!(NESTED.len(), expected.len());
    let mut i = 0usize;
    while i < expected.len() {
        assert_eq!(DIRECT[i], expected[i]);
        assert_eq!(NESTED[i], expected[i]);
        i += 1;
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        let inner = catch_unwind(AssertUnwindSafe(|| panic_any(Code(42))));
        if let Err(p) = inner {
            resume_unwind(p);
        }
    }));
    assert!(matches!(res, Err(p) if p.downcast_ref::<Code>().is_some_and(|c| c.0 == 42)));
}
"#,
    )
    .unwrap();

    // Build and execute on host.
    let host_bin = exe_path(&dir, "bin_host");
    let build = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&host_bin)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "host build failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&host_bin).output().unwrap();
    assert!(
        run.status.success(),
        "host run failed:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );

    // Cross-compile to COFF object AND link to PE executable for both Windows targets.
    for target in ["windows-x64", "windows-arm64"] {
        let obj = dir.join(format!("bin_{target}.obj"));
        let exe = dir.join(format!("bin_{target}.exe"));
        let c_out = badc()
            .args(["--target", target, "-c", "-O", "--verify-ssa"])
            .arg(&src)
            .arg("-o")
            .arg(&obj)
            .output()
            .unwrap();
        assert!(
            c_out.status.success(),
            "Windows -c {target} failed:\n{}",
            String::from_utf8_lossy(&c_out.stderr)
        );
        let l_out = badc()
            .args(["--target", target])
            .arg(&obj)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            l_out.status.success(),
            "Windows link {target} failed:\n{}",
            String::from_utf8_lossy(&l_out.stderr)
        );
        let pe = std::fs::read(&exe).unwrap();
        assert!(pe.len() > 0x200 && &pe[0..2] == b"MZ");
    }
}

#[test]
fn cli_rust_module_path_external_mod_and_track_caller() {
    let dir = TempDir::new("cli_rust_modpath_tc");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(
        dir.join("sub").join("mod.rs"),
        r#"
pub mod leaf;
pub fn here() -> &'static str {
    module_path!()
}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("sub").join("leaf.rs"),
        r#"
use std::panic::Location;

pub fn here() -> &'static str {
    module_path!()
}

#[track_caller]
pub fn caller_info() -> (&'static str, u32) {
    let loc = Location::caller();
    (loc.file(), loc.line())
}

#[track_caller]
pub fn caller_panic() -> ! {
    panic!("boom at {}", Location::caller().line());
}
"#,
    )
    .unwrap();
    let src = dir.join("main.rs");
    std::fs::write(
        &src,
        r#"
mod sub;

fn main() {
    assert_eq!(module_path!(), "main");
    assert_eq!(sub::here(), "main::sub");
    assert_eq!(sub::leaf::here(), "main::sub::leaf");
    let (file, line) = sub::leaf::caller_info();
    assert!(file.ends_with("main.rs"), "unexpected caller file: {file}");
    assert_eq!(line, 8);
    let caught = std::panic::catch_unwind(|| sub::leaf::caller_panic()).is_err();
    assert!(caught);
    let (file2, line2) = sub::leaf::caller_info();
    assert!(file2.ends_with("main.rs"), "unexpected caller file after catch: {file2}");
    assert_eq!(line2, 13);
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "modpath_tc");
    let build = badc()
        .args(["-O", "--verify-ssa", "--crate-name", "main"])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert!(
        run.status.success(),
        "run failed:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn cli_rust_pub_use_extern_crate_alias_macro() {
    let dir = TempDir::new("cli_rust_crate_alias_macro");
    let dep_sys = dir.join("dep_sys.rs");
    let dep_strings = dir.join("dep_strings.rs");
    let dep_core_dir = dir.join("dep_core");
    std::fs::create_dir_all(&dep_core_dir).unwrap();
    let dep_core = dep_core_dir.join("lib.rs");
    let dep_core_inc = dep_core_dir.join("inc.rs");
    let dep_win = dir.join("dep_win.rs");
    let src = dir.join("main.rs");

    std::fs::write(
        &dep_sys,
        r#"
#[macro_export]
macro_rules! w {
    ($s:literal) => { 0usize as *const u16 };
}
"#,
    )
    .unwrap();
    std::fs::write(
        &dep_strings,
        r#"
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct WideStr(pub usize);
impl WideStr {
    pub const fn from_len(n: usize) -> Self { Self(n) }
}
#[macro_export]
macro_rules! w {
    ($s:literal) => { $crate::WideStr::from_len($s.len()) };
}
"#,
    )
    .unwrap();
    std::fs::write(&dep_core_inc, "pub use dep_strings::*;\n").unwrap();
    std::fs::write(&dep_core, "include!(\"inc.rs\");\n").unwrap();
    std::fs::write(&dep_win, "pub use dep_core as core;\n").unwrap();
    std::fs::write(
        &src,
        r#"
use dep_win::core::{WideStr, w};

fn take_wide(ws: WideStr) -> usize {
    ws.0
}

fn main() {
    let _ = dep_sys::w!("raw");
    assert_eq!(take_wide(w!("hello")), 5);
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "crate_alias_macro");
    let build = badc()
        .args(["-O", "--verify-ssa"])
        .arg("--extern")
        .arg(format!("dep_sys={}", dep_sys.display()))
        .arg("--extern")
        .arg(format!("dep_strings__v1={}", dep_strings.display()))
        .arg("--extern")
        .arg(format!("dep_core__v1={}", dep_core.display()))
        .arg("--extern")
        .arg(format!("dep_win={}", dep_win.display()))
        .args([
            "--extern-dep",
            "dep_core__v1:dep_strings=dep_strings__v1",
            "--extern-dep",
            "dep_win:dep_core=dep_core__v1",
        ])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert!(
        run.status.success(),
        "run failed:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// `--install` writes the Rust library under `lib/rust`, and a build that names the tree reads
/// each file from there.
/// A program without `main` is an error of its crate in each mode that starts it.
#[test]
fn rust_program_without_main() {
    let dir = TempDir::new("badc-cli-rust-no-main");
    let missing = dir.join("missing.rs");
    std::fs::write(&missing, "mod inner { fn main() {} }\nfn start() {}\n").unwrap();
    let out = exe_path(&dir, "out");
    let link: &[&str] = &["-o", out.to_str().unwrap()];
    let named = [&["--crate-name", "other"], link].concat();
    for (args, name) in [
        (link, "missing"),
        (&named, "other"),
        (&["--jit"], "missing"),
        (&["--interp"], "missing"),
    ] {
        let run = badc().args(args).arg(&missing).output().unwrap();
        let text = String::from_utf8_lossy(&run.stderr);
        let message = format!("`main` function not found in crate `{name}`");
        assert_eq!(run.status.code(), Some(1), "{args:?}: {text}");
        assert!(text.contains(&message), "{args:?}: {text}");
    }
    let checked = badc().arg("-fsyntax-only").arg(&missing).status();
    assert!(checked.unwrap().success());
}

#[test]
fn rust_library_files_are_read_from_an_installed_tree() {
    let dir = TempDir::new("badc-cli-rust-library");
    let home = dir.join("home");
    let installed = badc().arg("--install").arg(&home).status().unwrap();
    assert!(installed.success());
    let misc = home.join("lib").join("rust").join("core").join("misc.rs");
    let mut text = std::fs::read_to_string(&misc).unwrap();
    text.push_str("\npub mod installed { pub fn answer() -> i32 { 42 } }\n");
    std::fs::write(&misc, text).unwrap();
    let src = dir.join("prog.rs");
    std::fs::write(
        &src,
        "fn main() { std::process::exit(core::installed::answer()) }\n",
    )
    .unwrap();
    let exe = exe_path(&dir, "prog");
    let build = |home_flag: String| {
        let mut cmd = badc();
        cmd.arg(home_flag).arg("-o").arg(&exe).arg(&src);
        cmd.output().unwrap()
    };
    let bundled = build(String::from("--badc-home="));
    assert!(
        !bundled.status.success(),
        "the bundled library has no such module"
    );
    let out = build(format!("--badc-home={}", home.display()));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&exe).status().unwrap().code(), Some(42));
}

/// The interpreter gives a program the interfaces of each system: its streams, arguments,
/// environment, clocks, and the jumps that end a panic. It has no threads. The processor's
/// instructions in `asm!` are in either syntax.
#[test]
fn interp_runs_a_rust_program_of_every_target() {
    let dir = TempDir::new("badc-cli-rust-interp-targets");
    let src = dir.join("prog.rs");
    std::fs::write(
        &src,
        r#"
use std::io::{IsTerminal, Read, Write};
use std::panic;
use std::time::{Duration, Instant, SystemTime};

fn deep(n: u32) -> u32 {
    if n == 0 {
        panic!("bottom");
    }
    deep(n - 1) + 1
}

#[cfg(target_arch = "x86_64")]
fn difference(mut a: u64, b: u64) -> u64 {
    let (one, two);
    unsafe {
        std::arch::asm!("sub {a}, {b}", "mov {one}, 1", a = inout(reg) a, b = in(reg) b, one = out(reg) one);
        std::arch::asm!("mov $1, {0}", "add {0}, {0}", out(reg) two, options(att_syntax));
    }
    let (one, two): (u64, u64) = (one, two);
    a * one * two / 2
}

#[cfg(target_arch = "aarch64")]
fn difference(a: u64, b: u64) -> u64 {
    let c;
    unsafe { std::arch::asm!("sub {c}, {a}, {b}", a = in(reg) a, b = in(reg) b, c = out(reg) c) };
    c
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    println!("{args:?}");
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    println!("{input:?} {}", std::io::stdout().is_terminal());

    panic::set_hook(Box::new(|_| eprintln!("a panic")));
    let caught = panic::catch_unwind(|| deep(3)).unwrap_err();
    println!("{:?} {}", caught.downcast_ref::<&str>(), panic::catch_unwind(|| 7).unwrap());

    let start = Instant::now();
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
    let years = since.as_secs() / (365 * 24 * 60 * 60);
    println!("{} {}", start.elapsed() < Duration::from_secs(60), (50..500).contains(&years));

    println!("{:?}", std::env::var("BADC_NO_SUCH_VARIABLE"));
    println!("{:?}", std::env::var("BADC_TEST_VARIABLE"));
    let thread = std::thread::Builder::new().spawn(|| ());
    println!("{} {:?}", thread.is_err(), std::thread::available_parallelism());
    println!("{}", difference(50, 8));
    std::io::stdout().write_all(b"no line end").unwrap();
    std::process::ExitCode::from(3)
}
"#,
    )
    .unwrap();
    let want = "[\"a b\", \"c\\\"d\\\\\", \"\"]\n\
                \"some\\ntext\" false\n\
                Some(\"bottom\") 7\n\
                true true\n\
                Err(NotPresent)\n\
                Ok(\"a value\")\n\
                true Ok(1)\n\
                42\n\
                no line end";
    for target in [
        "linux-x64",
        "linux-aarch64",
        "windows-x64",
        "windows-aarch64",
        "macos-aarch64",
    ] {
        let mut command = badc();
        command.env("BADC_TEST_VARIABLE", "a value");
        command.args(["--target", target, "--interp"]).arg(&src);
        command.args(["a b", "c\"d\\", ""]);
        command.stdin(std::process::Stdio::piped());
        command.stdout(std::process::Stdio::piped());
        command.stderr(std::process::Stdio::piped());
        let mut child = command.spawn().unwrap();
        let mut input = child.stdin.take().unwrap();
        std::io::Write::write_all(&mut input, b"some\ntext").unwrap();
        drop(input);
        let out = child.wait_with_output().unwrap();
        let messages = String::from_utf8_lossy(&out.stderr);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            want,
            "{target}: {messages}"
        );
        assert_eq!(out.status.code(), Some(3), "{target}: {messages}");
        assert_eq!(messages.matches("a panic").count(), 1, "{target}");
    }
}

/// `debug_assertions` and the checks for overflow go with `-O`, unless an option says otherwise.
#[test]
fn debug_assertions_can_be_chosen() {
    let dir = TempDir::new("badc-cli-rust-debug-assertions");
    let src = dir.join("prog.rs");
    std::fs::write(
        &src,
        r#"
fn main() {
    let sum = std::panic::catch_unwind(|| std::hint::black_box(255u8) + 1);
    println!("{} {}", cfg!(debug_assertions), sum.is_err());
}
"#,
    )
    .unwrap();
    for (flags, want) in [
        (&[][..], true),
        (&["-O"][..], false),
        (&["--rust-no-debug-assertions"][..], false),
        (&["-O", "--rust-debug-assertions"][..], true),
    ] {
        let mut command = badc();
        let out = command
            .args(flags)
            .arg("--interp")
            .arg(&src)
            .output()
            .unwrap();
        let messages = String::from_utf8_lossy(&out.stderr);
        let found = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_eq!(
            found.trim_end(),
            format!("{want} {want}"),
            "{flags:?}: {messages}"
        );
    }
}

/// The allocator of macOS keeps freed memory unless the environment says otherwise at the start of
/// the process, so the driver starts itself again for a unit of many crates.
#[test]
#[cfg(target_os = "macos")]
fn a_unit_of_many_crates_gives_freed_memory_back() {
    let dir = TempDir::new("many-crates");
    let setting = |crates: usize| {
        let main = dir.join("main.rs");
        let source = "fn main() { print!(\"{:?}\", option_env!(\"MallocLargeCache\")); }\n";
        std::fs::write(&main, source).unwrap();
        let mut command = badc();
        command.env_remove("MallocLargeCache");
        for i in 0..crates {
            let file = dir.join(format!("c{i}.rs"));
            std::fs::write(&file, "pub fn f() {}\n").unwrap();
            command
                .arg("--extern")
                .arg(format!("c{i}={}", file.display()));
        }
        let program = exe_path(&dir, "main");
        let out = command.arg(&main).arg("-o").arg(&program).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(program).output().unwrap();
        String::from_utf8(run.stdout).unwrap()
    };
    assert_eq!(setting(2), "None");
    assert_eq!(setting(40), "Some(\"0\")");
}

/// A panic ends the program after the destructors of `main`, or at once where it cannot go on:
/// at the border of a function whose ABI does not unwind, in a cleanup, without memory, and
/// everywhere with `--rust-panic=abort`.
#[test]
fn panics_that_end_the_program() {
    let dir = TempDir::new("panic-ends");
    let source = dir.join("main.rs");
    let text = r#"
struct Drops;
impl Drop for Drops {
    fn drop(&mut self) {
        println!("dropped");
    }
}
struct Panics;
impl Drop for Panics {
    fn drop(&mut self) {
        panic!("second")
    }
}
extern "C" fn border() {
    let _inside = Drops;
    panic!("at the border")
}
fn main() {
    let which = std::env::args().nth(1).unwrap();
    let _outer = Drops;
    match which.as_str() {
        "main" => panic!("in main"),
        "border" => border(),
        "cleanup" => {
            let _panics = Panics;
            panic!("first")
        }
        _ => std::alloc::handle_alloc_error(std::alloc::Layout::new::<[u8; 123]>()),
    }
}
"#;
    std::fs::write(&source, text).unwrap();
    let unwinds: [(&str, &str, &[&str]); 4] = [
        ("main", "dropped\n", &["in main"]),
        (
            "border",
            "dropped\n",
            &["at the border", "panic in a function that cannot unwind"],
        ),
        (
            "cleanup",
            "",
            &["first", "second", "panic in a destructor during cleanup"],
        ),
        ("memory", "", &["memory allocation of 123 bytes failed"]),
    ];
    let aborts: [(&str, &str, &[&str]); 1] = [("main", "", &["in main"])];
    for flags in [&[][..], &["-O"], &["--rust-panic=abort"]] {
        let program = exe_path(&dir, "main");
        let mut command = badc();
        let out = command.args(flags).arg(&source).arg("-o").arg(&program);
        let out = out.output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{flags:?}: {errors}");
        let aborting = flags.contains(&"--rust-panic=abort");
        for &(which, printed, messages) in if aborting { &aborts[..] } else { &unwinds } {
            let run = Command::new(&program).arg(which).output().unwrap();
            let errors = String::from_utf8_lossy(&run.stderr);
            let at = format!("{flags:?} {which}: {:?} {errors}", run.status);
            let returns = which == "main" && !aborting;
            assert_eq!(run.status.code() == Some(101), returns, "{at}");
            assert!(!run.status.success(), "{at}");
            assert_eq!(String::from_utf8_lossy(&run.stdout), printed, "{at}");
            let mut rest = &*errors;
            for message in messages {
                let found = rest
                    .find(message)
                    .unwrap_or_else(|| panic!("{message}? {at}"));
                rest = &rest[found..];
            }
        }
    }
}

/// A panic shows its frames as `RUST_BACKTRACE` asks for it: each with the name of the function,
/// and with `-g` the file, the line, and the column of the call, which for a method are those of
/// its name. rustc gives the same places.
#[test]
fn panics_show_the_frames_of_the_program() {
    const PROGRAM: &str = r#"use std::hint::black_box;
struct Chain(u32);
impl Chain {
    #[inline(never)]
    fn next(self) -> Self { black_box(Chain(self.0 + 1)) }
    #[inline(never)]
    fn end(self) -> u32 {
        let n: Option<u32> = black_box(None);
        n.expect("no number") + self.0
    }
}
#[inline(never)]
fn run(n: u32) -> u32 {
    let sum = Chain(n)
        .next()
        .next()
        .end();
    black_box(sum)
}
struct Late;
impl Drop for Late {
    fn drop(&mut self) { panic!("in a destructor") }
}
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("thread") => {
            let inner = std::thread::spawn(|| black_box(run(1)));
            println!("{}", inner.join().is_err());
        }
        Some("twice") => {
            let _late = Late;
            run(1);
        }
        _ => { black_box(run(1)); }
    }
}
"#;
    let dir = TempDir::new("badc-rust-backtrace");
    std::fs::write(dir.join("main.rs"), PROGRAM).unwrap();
    let program = exe_path(&dir, "main");
    let run = |which: &str, style: Option<&str>| {
        let mut run = Command::new(&program);
        run.arg(which)
            .current_dir(&dir)
            .env_remove("RUST_BACKTRACE");
        let out = run.envs(style.map(|s| ("RUST_BACKTRACE", s))).output();
        String::from_utf8_lossy(&out.unwrap().stderr).into_owned()
    };
    // The frames of the program in the order of the text, with their places if there are any.
    let frames = |text: &str| {
        let mut found: Vec<String> = Vec::new();
        for line in text.lines().map(str::trim_start) {
            let number = |n: &str| n.parse::<u32>().is_ok();
            if let Some((_, name)) = line.split_once(": ").filter(|(n, _)| number(n)) {
                let name = name.split_once(" - ").map_or(name, |(_, name)| name);
                found.push(name.into());
            } else if let (Some(place), Some(last)) = (line.strip_prefix("at "), found.last_mut()) {
                let at = place.find("main.rs").map_or(place, |at| &place[at..]);
                last.push_str(&format!(" {at}"));
            }
        }
        found.retain(|name| name.contains("main"));
        found
    };
    let advice = "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    let details = "run with `RUST_BACKTRACE=full` for a verbose backtrace.\n";
    for flags in [&["-g"][..], &["-g", "-O"], &["-O"], &["--rust-panic=abort"]] {
        let mut command = badc();
        let out = command.args(flags).arg(dir.join("main.rs")).arg("-o");
        let out = out.arg(&program).output().unwrap();
        assert!(
            out.status.success(),
            "{flags:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let places = [
            "<main::Chain>::end main.rs:9:11",
            "main::run main.rs:17:10",
            "main::main main.rs:34:26",
        ];
        let has_places = flags.contains(&"-g");
        let known = |all: &[&str]| -> Vec<String> {
            let name = |place: &&str| match has_places {
                true => place.to_string(),
                false => place.split(' ').next().unwrap().into(),
            };
            all.iter().map(name).collect()
        };
        let text = run("", None);
        assert!(
            text.ends_with(advice) && frames(&text).is_empty(),
            "{flags:?}: {text}"
        );
        assert!(run("", Some("0")).ends_with(advice), "{flags:?}");
        let text = run("", Some("1"));
        assert_eq!(frames(&text), known(&places), "{flags:?}: {text}");
        assert!(
            text.contains("stack backtrace:\n   0: ") && text.ends_with(details),
            "{text}"
        );
        let text = run("", Some("full"));
        assert_eq!(frames(&text)[..3], known(&places), "{flags:?}: {text}");
        assert!(
            text.contains(" - std::panicking::default_hook"),
            "{flags:?}: {text}"
        );
        let text = run("thread", Some("1"));
        let of_thread = ["main::main::{closure#0} main.rs:27:57"];
        let of_thread: Vec<&str> = places[..2].iter().chain(&of_thread).copied().collect();
        // With `-O` the closure can be a part of its caller, and has no frame then.
        let n = if flags.contains(&"-O") { 2 } else { 3 };
        assert_eq!(
            frames(&text)[..n],
            known(&of_thread)[..n],
            "{flags:?}: {text}"
        );
        if !flags.contains(&"--rust-panic=abort") {
            // The second panic shows all frames, and the end of the program none.
            let text = run("twice", None);
            let messages = ["in a destructor", "panic in a destructor during cleanup"];
            assert!(
                messages.iter().all(|m| text.contains(m)),
                "{flags:?}: {text}"
            );
            assert_eq!(
                text.matches("stack backtrace:").count(),
                1,
                "{flags:?}: {text}"
            );
            assert!(
                text.contains("<main::Late as core::ops::drop::Drop>::drop"),
                "{text}"
            );
        }
    }
}

/// The table of the frames is behind the code, and a listing shows its size, not its bytes. All
/// lines before it are of functions.
#[test]
fn a_listing_shows_the_size_of_the_table_of_the_frames() {
    let dir = TempDir::new("badc-rust-listing");
    let src = dir.join("main.rs");
    let text = "fn main() { println!(\"{:?}\", std::env::args().nth(1)); }";
    std::fs::write(&src, text).unwrap();
    for (target, flag) in [("linux-x64", "-O"), ("linux-aarch64", "-g")] {
        let mut command = badc();
        command.args(["-S", "-o", "-", flag, &format!("--target={target}")]);
        let out = command.arg(&src).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{target}: {errors}");
        let table = " bytes: the frames, names, and lines of the functions, for backtraces";
        let lines: Vec<&str> = text.lines().collect();
        let of_table: Vec<_> = lines.iter().filter(|l| l.ends_with(table)).collect();
        assert_eq!(of_table.len(), 1, "{target}");
        let size = of_table[0].trim_end_matches(table).rsplit(' ').next();
        assert!(size.unwrap().parse::<u32>().unwrap() > 1000, "{size:?}");
        let longest = lines.iter().map(|l| l.len()).max().unwrap();
        assert!(longest < 1000, "{target}: a line of {longest} characters");
        assert!(lines.iter().any(|l| l.ends_with("main:")), "{target}");
        assert!(!text.contains("# no text"), "{target}");
    }
}

/// A thread whose stack is used up says so, also if one frame is larger than the page behind the
/// stack, and ends the program. Another access that fails does not say that. A program without
/// standard streams gets others in their place.
#[test]
fn a_thread_says_that_its_stack_is_used_up() {
    const PROGRAM: &str = r#"
use std::hint::black_box;
#[inline(never)]
fn deep() { let buf = [0u8; 1000]; black_box(&buf); deep(); black_box(&buf); }
#[inline(never)]
fn wide() { let buf = [0u8; 1_000_000]; black_box(&buf); wide(); black_box(&buf); }
fn thread(f: fn()) {
    let builder = std::thread::Builder::new().name("other".into()).stack_size(1 << 21);
    builder.spawn(f).unwrap().join().unwrap();
}
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("deep") => deep(),
        Some("wide") => wide(),
        Some("other deep") => thread(deep),
        Some("other wide") => thread(wide),
        Some("null") => println!("{}", unsafe { black_box(8 as *const u32).read_volatile() }),
        _ => {
            (0..50).for_each(|_| thread(|| ()));
            let file = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
            #[cfg(unix)]
            std::process::exit(std::os::fd::AsRawFd::as_raw_fd(&file).min(3));
            #[cfg(not(unix))]
            std::process::exit(3 + 0 * file.metadata().unwrap().len() as i32);
        }
    }
}
"#;
    let dir = TempDir::new("badc-rust-stack");
    std::fs::write(dir.join("main.rs"), PROGRAM).unwrap();
    let program = exe_path(&dir, "main");
    for level in ["-O0", "-O"] {
        let mut command = badc();
        let out = command.arg(level).arg(dir.join("main.rs")).arg("-o");
        let out = out.arg(&program).output().unwrap();
        assert!(
            out.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        for (which, thread) in [
            ("deep", Some("'main'")),
            ("wide", Some("'main'")),
            ("other deep", Some("'other'")),
            ("other wide", Some("'other'")),
            ("null", None),
        ] {
            let out = Command::new(&program).arg(which).output().unwrap();
            let text = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{level} {which}: {text}");
            let is_said = text.contains("has overflowed its stack");
            assert_eq!(is_said, thread.is_some(), "{level} {which}: {text}");
            assert!(
                thread.is_none_or(|t| text.contains(t)),
                "{level} {which}: {text}"
            );
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                let is_abort = out.status.signal() == Some(6);
                assert_eq!(
                    is_abort,
                    thread.is_some(),
                    "{level} {which}: {:?}",
                    out.status
                );
            }
        }
        assert_eq!(
            Command::new(&program).status().unwrap().code(),
            Some(3),
            "{level}"
        );
        #[cfg(unix)]
        {
            let shell = format!("'{}' <&- >&- 2>&-", program.display());
            let status = Command::new("sh").arg("-c").arg(shell).status().unwrap();
            assert_eq!(status.code(), Some(3), "{level}: without streams");
        }
    }
}

/// A program names the library that has a function which it declares, unless badc's C library
/// defines the function. Without one, it does not name the library.
#[test]
fn a_function_of_mathematics_has_its_library_or_a_definition() {
    let dir = TempDir::new("badc-cli-rust-math-library");
    let (src, exe) = (dir.join("prog.rs"), dir.join("prog"));
    let link = |target: &str, text: String| {
        std::fs::write(&src, text).unwrap();
        let mut cmd = badc();
        cmd.arg(format!("--target={target}")).arg(&src);
        let out = cmd.arg("-o").arg(&exe).output().unwrap();
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{target}: {errors}");
        std::fs::read(&exe).unwrap()
    };
    // The symbols of `.dynsym` that the program does not define.
    let undefined = |image: &[u8]| -> Vec<String> {
        let int = |at: usize, len: usize| {
            let bytes = image[at..][..len].iter().rev();
            bytes.fold(0, |value, byte| value << 8 | usize::from(*byte))
        };
        let section = |i: usize| {
            let header = int(40, 8) + 64 * i;
            let field = |at: usize, len: usize| int(header + at, len);
            (field(4, 4), field(24, 8), field(32, 8), field(40, 4))
        };
        const SHT_DYNSYM: usize = 11;
        let dynsym = (0..int(60, 2)).map(section).find(|s| s.0 == SHT_DYNSYM);
        let (_, start, size, names) = dynsym.unwrap();
        let symbols = (start..start + size).step_by(24);
        let name = |symbol: usize| {
            let name = &image[section(names).1 + int(symbol, 4)..];
            let len = name.iter().position(|byte| *byte == 0).unwrap();
            String::from_utf8_lossy(&name[..len]).into_owned()
        };
        symbols.filter(|s| int(s + 6, 2) == 0).map(name).collect()
    };
    let names_library = |image: &[u8]| image.windows(10).any(|w| w == b"libm.so.6\0");
    for target in ["linux-x64", "linux-aarch64"] {
        for (name, params, args) in [
            ("fma", "x: f64, y: f64, z: f64", "x, x, x"),
            ("sqrt", "x: f64", "x"),
            ("fdim", "x: f64, y: f64", "x, x"),
            ("scalbln", "x: f64, n: std::ffi::c_long", "x, 2"),
            ("copysign", "x: f64, y: f64", "x, x"),
            ("cbrt", "x: f64", "x"),
        ] {
            let text = format!(
                "unsafe extern \"C\" {{ fn {name}({params}) -> f64; }}\n\
                 fn main() {{ let x = std::env::args().count() as f64; \
                 println!(\"{{}}\", unsafe {{ {name}({args}) }}); }}"
            );
            let image = link(target, text);
            // The `scalbln` of badc's C library calls `ldexp`.
            let foreign = [name, "ldexp"];
            let is_foreign = undefined(&image)
                .iter()
                .any(|symbol| foreign.contains(&symbol.as_str()));
            assert_eq!(names_library(&image), is_foreign, "{target}: {name}");
            assert!(
                is_foreign || !matches!(name, "sqrt" | "cbrt"),
                "{target}: {name}"
            );
        }
        let image = link(target, "fn main() { println!(\"none\"); }".into());
        assert!(!names_library(&image), "{target}");
    }
}

/// A crate can be there for the program and for its procedural macros. If both are made of the
/// same, they are one crate with two names, whose dependencies have two names as well.
#[test]
fn a_crate_with_two_names_finds_its_dependencies_in_a_macro() {
    let dir = TempDir::new("badc-cli-rust-two-names");
    let main = "fn main() { print!(\"{} {}\", mid::number(), mac::number!()); }";
    let files = [
        (
            "low",
            "#[macro_export] macro_rules! number { () => { 40 } }",
        ),
        ("mid", "pub fn number() -> u32 { low::number!() + 2 }"),
        (
            "mac",
            "extern crate proc_macro; use proc_macro::TokenStream; #[proc_macro] \
             pub fn number(_: TokenStream) -> TokenStream { \
                 mid::number().to_string().parse().unwrap() \
             }",
        ),
        ("main", main),
    ];
    let path = |name: &str| dir.join(format!("{name}.rs"));
    for (name, text) in files {
        std::fs::write(path(name), text).unwrap();
    }
    let mut command = badc();
    let mut add = |name: String, of: &str| {
        let extern_crate = format!("{name}={}", path(of).display());
        command.args(["--extern", &extern_crate]);
        command.args(["--extern-edition", &format!("{name}:2021")]);
        command.args(["--extern-crate-name", &format!("{name}:{of}")]);
    };
    for i in ["1", "2"] {
        add(format!("low{i}"), "low");
        add(format!("mid{i}"), "mid");
    }
    add("mac".into(), "mac");
    for uses in [
        "mid1:low=low1",
        "mid2:low=low2",
        "mac:mid=mid2",
        ":mid=mid1",
    ] {
        command.args(["--extern-dep", uses]);
    }
    let bin = exe_path(&dir, "main");
    let out = command.arg(path("main")).arg("-o").arg(&bin).output();
    let out = out.unwrap();
    let messages = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{messages}");
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "42 42");
}

/// The library is Rust that the compiler checks. For a program it checks only what that uses, and
/// takes the rest as it is.
#[cfg(feature = "codegen_test")]
#[test]
fn the_whole_library_passes_the_checks_for_each_target() {
    let dir = TempDir::new("badc-cli-rust-library");
    let (hosted, bare) = (dir.join("hosted.rs"), dir.join("bare.rs"));
    std::fs::write(&hosted, "fn main() {}").unwrap();
    let source = "#![no_std] #![no_main] #[panic_handler] \
                  fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }";
    std::fs::write(&bare, source).unwrap();
    let check = |target: &'static str| {
        let is_bare = ["wasm32", "uefi-x64", "corgos-aarch64"].contains(&target);
        let mut badc = badc();
        badc.env("BADC_RUST_SURVEY", "1").arg("-fsyntax-only");
        badc.arg(format!("--target={target}"));
        badc.arg(if is_bare { &bare } else { &hosted });
        std::thread::spawn(move || (target, badc.output().unwrap()))
    };
    let targets = [
        "linux-x64",
        "linux-aarch64",
        "macos-aarch64",
        "windows-x64",
        "windows-arm64",
        "wasm32-wasi",
        "wasm32",
        "uefi-x64",
        "corgos-aarch64",
    ];
    for run in targets.map(check) {
        let (target, out) = run.join().unwrap();
        let text = String::from_utf8_lossy(&out.stderr);
        let (passed, others): (Vec<_>, Vec<_>) =
            text.lines().partition(|l| l.starts_with("survey: ok"));
        assert!(
            passed.len() > 10_000 && others.is_empty(),
            "{target}: {} functions pass\n{}",
            passed.len(),
            others.join("\n")
        );
    }
}
