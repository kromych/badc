//! The test programs under the reference compiler. With `BADC_RUST_REFERENCE` set to the path of
//! a rustc, a test runs its program there instead, which shows whether the program is valid Rust
//! and whether the expected result is the reference's.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, process};

use crate::Target;

pub(crate) fn requested() -> bool {
    env::var_os("BADC_RUST_REFERENCE").is_some()
}

/// A directory that is removed at the end of the test.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!("badc-rust-reference-{}-{n}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn rustc(src: &str, dir: &Path, flags: &[&str]) -> Result<PathBuf, String> {
    let (input, output) = (dir.join("main.rs"), dir.join("main.out"));
    fs::write(&input, src).unwrap();
    let run = Command::new(env::var_os("BADC_RUST_REFERENCE").unwrap())
        // The tests also cover features that need a nightly compiler.
        .env("RUSTC_BOOTSTRAP", "1")
        .args(["--edition", "2024", "--cap-lints", "allow", "--cfg", "badc"])
        .args(flags)
        .arg("-o")
        .args([&output, &input])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&run.stderr).into_owned();
    run.status.success().then_some(output).ok_or(errors)
}

/// Compile and run `src`, which exits with `expected`.
pub(super) fn run(src: &str, expected: i64) {
    let dir = Scratch::new();
    let program = rustc(src, &dir.0, &[]).unwrap_or_else(|e| panic!("rustc rejects it:\n{e}"));
    let run = Command::new(program).current_dir(&dir.0).output().unwrap();
    let errors = String::from_utf8_lossy(&run.stderr);
    assert_eq!(run.status.code().map(i64::from), Some(expected), "{errors}");
}

/// The errors `src` gives for `target`, or for the host.
pub(crate) fn check(src: &str, target: Option<Target>, flags: &[&str]) -> Result<(), String> {
    let triple = target.map(|target| match target {
        Target::MacOSAarch64 => "aarch64-apple-darwin",
        Target::LinuxX64 => "x86_64-unknown-linux-gnu",
        Target::LinuxAarch64 => "aarch64-unknown-linux-gnu",
        Target::WindowsX64 => "x86_64-pc-windows-msvc",
        Target::WindowsAarch64 => "aarch64-pc-windows-msvc",
        // The nearest that rustc has.
        Target::CorgosX64 => "x86_64-unknown-none",
        Target::CorgosAarch64 => "aarch64-unknown-none",
        Target::UefiX64 => "x86_64-unknown-uefi",
        Target::UefiAarch64 => "aarch64-unknown-uefi",
        Target::Wasm32 => "wasm32-unknown-unknown",
        Target::Wasm32Wasi => "wasm32-wasip1",
        Target::Wasm64 => "wasm64-unknown-unknown",
        Target::Wasm64Wasi => "wasm64-wasip1",
    });
    let mut all = vec!["--emit=metadata"];
    all.extend(triple.iter().flat_map(|triple| ["--target", triple]));
    all.extend(flags);
    rustc(src, &Scratch::new().0, &all).map(drop)
}
