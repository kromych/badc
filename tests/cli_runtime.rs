//! The startup runtime and the on-demand C library the driver links into
//! an image: one build of them per target and optimization level serves
//! every image kind, whatever the link tunes.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

const TARGETS: [&str; 5] = [
    "macos-aarch64",
    "linux-x64",
    "linux-aarch64",
    "windows-x64",
    "windows-arm64",
];

/// The target the tests run images on.
fn host() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", _) => "macos-aarch64",
        ("windows", "aarch64") => "windows-arm64",
        ("windows", _) => "windows-x64",
        (_, "aarch64") => "linux-aarch64",
        _ => "linux-x64",
    }
}

/// A unit taking the address of a binary128 helper, which the on-demand
/// C library defines on every target.
const POOL_USER: &str = "extern char __addtf3[];\nint main(void) { return __addtf3 == 0; }\n";

/// Link `src` in `dir` for `target` under `flags` to `dir/<sub>/img`, and
/// return the image. Every image of a test has one file name, which a
/// Mach-O signature and a PE's debug directory record.
fn link(dir: &Path, target: &str, src: &str, flags: &[&str], sub: &str) -> Vec<u8> {
    let out = dir.join(sub);
    std::fs::create_dir_all(&out).expect("create output directory");
    let status = Command::new(badc())
        .arg(format!("--target={target}"))
        .args(["-q"])
        .args(flags)
        .arg(dir.join(src))
        .args(["-o", "img"])
        .current_dir(&out)
        .status()
        .expect("run badc");
    assert!(status.success(), "{target} {flags:?}: link failed");
    std::fs::read(out.join("img")).expect("read image")
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

/// Optimization options that leave the runtime's code alone: it is built
/// with the defaults, and a link that tunes its own units keeps it. The
/// program has no call to inline and no branch to place.
#[test]
fn the_runtime_is_built_alike_whatever_the_link_tunes() {
    let dir = TempDir::new("badc-runtime-tuning");
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    for target in TARGETS {
        let base = link(&dir, target, "p.c", &["-O"], "a");
        let mut tuned = vec![
            "-O",
            "--inline-cap=1000",
            "-funroll-loops",
            "-ftree-vectorize",
        ];
        if target.ends_with("x64") {
            tuned.extend(["-mavx2", "-mbranches-within-32B-boundaries"]);
        }
        let tuned = link(&dir, target, "p.c", &tuned, "b");
        assert!(
            base == tuned,
            "{target}: the tuning options changed the image"
        );
    }
}

/// An option that changes what code may assume of the image compiles the
/// runtime under it: the program's object is the same with and without
/// it, and the image differs.
#[test]
fn an_abi_option_compiles_the_runtime_under_it() {
    let dir = TempDir::new("badc-runtime-abi");
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    for (target, option) in [
        ("linux-x64", "-mno-red-zone"),
        ("linux-aarch64", "-mstrict-align"),
    ] {
        let object =
            |flags: &[&str], sub: &str| link(&dir, target, "p.c", &[flags, &["-c"]].concat(), sub);
        assert!(
            object(&["-O"], "a") == object(&["-O", option], "b"),
            "{target} {option}: the program's object differs"
        );
        let base = link(&dir, target, "p.c", &["-O"], "a");
        let abi = link(&dir, target, "p.c", &["-O", option], "b");
        assert!(
            base != abi,
            "{target} {option}: the runtime was not compiled under it"
        );
    }
}

/// The runtime carries debug information at `-O0` and none at `-O`: an
/// optimized debug image describes the program's own units only.
#[test]
fn the_runtime_carries_debug_information_at_o0_only() {
    let dir = TempDir::new("badc-runtime-debug");
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    for target in ["linux-x64", "linux-aarch64"] {
        let plain = link(&dir, target, "p.c", &["-O"], "plain");
        assert!(
            !contains(&plain, "compiler-rt/float128.c"),
            "{target}: a unit's name outside debug information"
        );
        let debug = link(&dir, target, "p.c", &["-O0", "-g"], "O0g");
        assert!(
            contains(&debug, "p.c"),
            "{target} -O0 -g: no unit of the program"
        );
        assert!(
            contains(&debug, "compiler-rt/float128.c"),
            "{target} -O0 -g: no runtime unit"
        );
        let optimized = link(&dir, target, "p.c", &["-O", "-g"], "Og");
        assert!(
            contains(&optimized, "p.c"),
            "{target} -O -g: no unit of the program"
        );
        assert!(
            !contains(&optimized, "compiler-rt/float128.c"),
            "{target} -O -g: the runtime carries debug information"
        );
    }
}

/// One position-independent build of the runtime links into a position-
/// independent executable, a position-dependent one and a shared library.
#[test]
fn the_runtime_links_into_every_image_kind() {
    let dir = TempDir::new("badc-runtime-kinds");
    let target = host();
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    // A PE DLL exports only its `dllexport` definitions.
    let export = if target.starts_with("windows") {
        "__declspec(dllexport) "
    } else {
        ""
    };
    std::fs::write(
        dir.join("lib.c"),
        format!("extern char __addtf3[];\n{export}int f(void) {{ return __addtf3 != 0; }}\n"),
    )
    .unwrap();
    std::fs::write(
        dir.join("m.c"),
        "int f(void);\nint main(void) { return f() != 1; }\n",
    )
    .unwrap();
    let run = |exe: &Path| {
        Command::new(exe)
            .env("LD_LIBRARY_PATH", &*dir)
            .env("DYLD_LIBRARY_PATH", &*dir)
            .current_dir(&*dir)
            .status()
            .expect("run the image")
            .code()
    };
    for level in ["-O0", "-O"] {
        let mut kinds: Vec<&[&str]> = vec![&[]];
        if target.starts_with("linux") {
            kinds.push(&["-no-pie"]);
        }
        for kind in kinds {
            let exe = dir.join(format!("p{level}{}", kind.concat()));
            let status = Command::new(badc())
                .args(["-q", level])
                .args(kind)
                .arg(dir.join("p.c"))
                .arg("-o")
                .arg(&exe)
                .status()
                .expect("run badc");
            assert!(status.success(), "{level} {kind:?}: link failed");
            assert_eq!(run(&exe), Some(0), "{level} {kind:?}");
        }
        let lib = match target {
            t if t.starts_with("windows") => "v.dll",
            "macos-aarch64" => "libv.dylib",
            _ => "libv.so",
        };
        let status = Command::new(badc())
            .args(["-q", level, "-shared", "lib.c", "-o", lib])
            .current_dir(&*dir)
            .status()
            .expect("run badc");
        assert!(status.success(), "{level} -shared: link failed");
        let exe = dir.join(format!("m{level}"));
        let status = Command::new(badc())
            .args(["-q", level, "m.c", "-L.", "-lv", "-o"])
            .arg(&exe)
            .current_dir(&*dir)
            .status()
            .expect("run badc");
        assert!(
            status.success(),
            "{level}: linking against the library failed"
        );
        assert_eq!(run(&exe), Some(0), "{level} shared library");
    }
}
