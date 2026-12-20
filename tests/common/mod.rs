//! Helpers shared by the driver-level test binaries.

use std::path::{Path, PathBuf};

/// A directory under the system temporary directory, `<name>-<pid>-<n>`,
/// removed with its contents when the value drops, so a test that panics
/// leaves nothing behind. `n` counts the values a test binary made, so two
/// tests that pick the same name do not share one.
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> TempDir {
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("create temp dir");
        TempDir(d)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<std::ffi::OsStr> for TempDir {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.0.as_os_str()
    }
}

/// Records that the running test leaves checks out, and `reason`, a missing
/// external tool or an unmet condition: the test and the reason go to stderr
/// and to the file `$BADC_SKIP_LOG` names, which scripts/cargo_test.py lists
/// in its summary.
#[track_caller]
#[allow(dead_code)]
pub fn skip(reason: &str) {
    let at = std::panic::Location::caller();
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("main");
    let line = format!("{test} ({}:{}): {reason}\n", at.file(), at.line());
    eprint!("skipped: {line}");
    if let Some(log) = std::env::var_os("BADC_SKIP_LOG") {
        use std::io::Write;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log);
        let _ = file.and_then(|mut f| f.write_all(line.as_bytes()));
    }
}

/// `present`, the presence of the external tool `tool`; its absence is
/// recorded by [`skip`].
#[track_caller]
#[allow(dead_code)]
pub fn requires(tool: &str, present: bool) -> bool {
    if !present {
        skip(&format!("no {tool}"));
    }
    present
}

/// Whether `node` runs here, the WebAssembly engine the Wasm tests use.
#[allow(dead_code)]
pub fn node_runs() -> bool {
    static RUNS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *RUNS.get_or_init(|| {
        let out = std::process::Command::new("node").arg("--version").output();
        out.is_ok_and(|o| o.status.success())
    })
}

/// Modules that declare one 64-bit memory, and one 64-bit funcref table, as
/// wasm64 output does: limits flag 0x04 of the memory64 proposal, minimum 0.
#[cfg(all(feature = "linker", feature = "std", feature = "target-wasm"))]
const MEMORY64_MODULE: [u8; 13] = [0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 5, 3, 1, 4, 0];
#[cfg(all(feature = "linker", feature = "std", feature = "target-wasm"))]
const TABLE64_MODULE: [u8; 14] = [0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 4, 4, 1, 0x70, 4, 0];

/// Whether `node` validates `module`.
#[cfg(all(feature = "linker", feature = "std", feature = "target-wasm"))]
fn node_validates(module: &[u8]) -> bool {
    let js = format!("process.exit(WebAssembly.validate(new Uint8Array({module:?})) ? 0 : 1)");
    let out = std::process::Command::new("node")
        .arg("-e")
        .arg(js)
        .output();
    out.is_ok_and(|o| o.status.success())
}

/// Whether `node` runs the module at `path`; a module it cannot run, for
/// want of `node` or of a 64-bit index feature the module declares, is
/// recorded by [`requires`].
#[cfg(all(feature = "linker", feature = "std", feature = "target-wasm"))]
#[track_caller]
#[allow(dead_code)]
pub fn engine_runs(path: &std::path::Path) -> bool {
    use std::sync::OnceLock;
    static MEMORY64: OnceLock<bool> = OnceLock::new();
    static TABLE64: OnceLock<bool> = OnceLock::new();
    if !requires("node", node_runs()) {
        return false;
    }
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let index = badc::wasm_index_types(&bytes).expect("a WebAssembly module");
    if index.memory64 && !*MEMORY64.get_or_init(|| node_validates(&MEMORY64_MODULE)) {
        return requires("node with memory64", false);
    }
    if index.table64 && !*TABLE64.get_or_init(|| node_validates(&TABLE64_MODULE)) {
        return requires("node with table64", false);
    }
    true
}
