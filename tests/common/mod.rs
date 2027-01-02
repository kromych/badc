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

/// The threads on which a test that has many cases runs them: as many as
/// `RUST_TEST_THREADS` allows for tests, else one for each `share` processors.
#[allow(dead_code)]
pub fn threads(share: usize) -> usize {
    let allowed = std::env::var("RUST_TEST_THREADS").ok();
    match allowed.and_then(|n| n.parse().ok()) {
        Some(n) => usize::max(n, 1),
        None => std::thread::available_parallelism().map_or(2, |n| n.get().div_ceil(share)),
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

/// Whether the output of a WebAssembly link reports no call whose signature is another one
/// than its callee's.
#[allow(dead_code)]
pub fn signatures_match(link: &std::process::Output) -> bool {
    !String::from_utf8_lossy(&link.stderr).contains("signature mismatch")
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

/// Checks the lines of `cli_zig/clocks.zig`, which `system` ran: `real` shows the present, and the
/// clocks go on in parts of a second. Those of a processor began with the process, and Windows
/// counts them in ticks of its scheduler and does not tell their length.
#[allow(dead_code)]
pub fn check_zig_clocks(system: &str, text: &str) {
    let now = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)).unwrap();
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split(' ').collect()).collect();
    let names: Vec<&str> = lines.iter().map(|l| l[0]).collect();
    let all = ["real", "awake", "boot", "cpu_process", "cpu_thread"];
    assert_eq!(names, all, "{system}: {text}");
    for line in &lines {
        let number = |i: usize| -> i128 { line[i].parse().unwrap_or(-1) };
        let (value, step, resolution) = (number(1), number(2), number(3));
        let of_processor = line[0].starts_with("cpu");
        let most = if of_processor || system.contains("wasi") || system.contains("interp") {
            100_000_000
        } else {
            1_000_000
        };
        assert!((1..most).contains(&step), "{system}: {text}");
        match line[0] {
            "real" => {
                let age = now.as_nanos() as i128 - value;
                assert!(
                    (0..60_000_000_000).contains(&age),
                    "{system}: {age}: {text}"
                );
            }
            _ if of_processor => assert!((0..60_000_000_000).contains(&value), "{system}: {text}"),
            _ => assert!(value > 0, "{system}: {text}"),
        }
        if of_processor && system.contains("windows") {
            assert_eq!(line[3], "ClockUnavailable", "{system}: {text}");
        } else if of_processor && system.contains("wasi") {
            // Node 22 gives the time of the thread's clock as its resolution.
            assert!(resolution > 0, "{system}: {text}");
        } else {
            assert!((1..most).contains(&resolution), "{system}: {text}");
        }
    }
}

/// Aliases of weak, static, and strong definitions, a unit that replaces the
/// weak ones, and one that prints what each name reaches.
#[allow(dead_code)]
pub const ALIASES_OF_WEAK: [(&str, &str); 3] = [
    (
        "def.c",
        "__attribute__((weak)) int w(void) { return 1; }\n\
         int strong(void) __attribute__((alias(\"w\")));\n\
         static int local(void) __attribute__((alias(\"w\")));\n\
         int weak(void) __attribute__((weak, alias(\"w\")));\n\
         int chain(void) __attribute__((alias(\"strong\")));\n\
         int early(void) __attribute__((alias(\"late\")));\n\
         int before(void) { return early(); }\n\
         __attribute__((weak)) int late(void) { return 1; }\n\
         static int s(void) { return 4; }\n\
         int of_static(void) __attribute__((alias(\"s\")));\n\
         int g(void) { return 5; }\n\
         int of_strong(void) __attribute__((alias(\"g\")));\n\
         __attribute__((weak)) int v = 1;\n\
         extern int of_object __attribute__((alias(\"v\")));\n\
         int called(int i) {\n\
           switch (i) {\n\
           case 0: return w(); case 1: return strong(); case 2: return local();\n\
           case 3: return weak(); case 4: return chain(); case 5: return before();\n\
           case 6: return of_static(); case 7: return of_strong();\n\
           case 8: return v; default: return of_object;\n\
           }\n\
         }\n\
         int (*slots[])(void) = {w, strong, local, weak, chain, early, of_static, of_strong};\n",
    ),
    (
        "over.c",
        "int w(void) { return 2; }\nint weak(void) { return 3; }\n\
         int late(void) { return 2; }\nint v = 2;\n",
    ),
    (
        "main.c",
        "#include <stdio.h>\nint called(int);\nextern int (*slots[])(void);\n\
         int main(void) {\n\
           for (int i = 0; i < 10; i++) printf(\"%d\", called(i));\n\
           printf(\" \");\n\
           for (int i = 0; i < 8; i++) printf(\"%d\", slots[i]());\n\
           return 0;\n\
         }\n",
    ),
];

/// Weak constructors and a weak destructor, and the unit that replaces them.
#[allow(dead_code)]
pub const WEAK_CONSTRUCTORS: [(&str, &str); 2] = [
    (
        "weak.c",
        "void say(const char *);\n\
         __attribute__((weak, constructor(200))) void first(void) { say(\"weak first\"); }\n\
         __attribute__((weak, constructor)) void ctor(void) { say(\"weak ctor\"); }\n\
         __attribute__((constructor)) static void own(void) { say(\"own\"); }\n\
         __attribute__((weak, constructor)) void only(void) { say(\"only\"); }\n\
         __attribute__((weak, destructor)) void dtor(void) { say(\"weak dtor\"); }\n",
    ),
    (
        "strong.c",
        "#include <stdio.h>\n\
         void say(const char *s) { puts(s); fflush(stdout); }\n\
         void first(void) { say(\"first\"); }\n\
         void ctor(void) { say(\"ctor\"); }\n\
         void dtor(void) { say(\"dtor\"); }\n\
         int main(void) { say(\"main\"); return 0; }\n",
    ),
];
