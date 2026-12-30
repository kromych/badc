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
    link_by(dir, target, src, flags, sub, &mut Command::new(badc()))
}

/// The runtime compiled from its sources (`None`) or taken from the sets
/// under a directory.
fn provided(sets: Option<&Path>) -> Command {
    let mut cmd = Command::new(badc());
    match sets {
        None => cmd
            .env("BADC_RUNTIME_SOURCE", "1")
            .env_remove("BADC_RUNTIME_SETS_DIR"),
        Some(d) => cmd
            .env("BADC_RUNTIME_SETS_DIR", d)
            .env_remove("BADC_RUNTIME_SOURCE"),
    };
    cmd
}

/// As [`link`], with `cmd` as the driver.
fn link_by(
    dir: &Path,
    target: &str,
    src: &str,
    flags: &[&str],
    sub: &str,
    cmd: &mut Command,
) -> Vec<u8> {
    let out = dir.join(sub);
    std::fs::create_dir_all(&out).expect("create output directory");
    let status = cmd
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

/// The runtime's sets link as its sources compile: for every target, level
/// and image kind, and startup shape on Windows, the images are identical,
/// debug information kept at `-O0 -g` and dropped at `-O0`.
#[test]
fn a_runtime_set_links_as_the_sources_compile() {
    let dir = TempDir::new("badc-runtime-set");
    let sets = dir.join("sets");
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    std::fs::write(
        dir.join("w.c"),
        "extern char __addtf3[];\nint wmain(void) { return __addtf3 == 0; }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("k.c"),
        "extern char __addtf3[];\n\
         int WinMain(void *i, void *p, char *c, int s) { return __addtf3 == 0; }\n",
    )
    .unwrap();
    for target in TARGETS {
        let mut inputs: Vec<(&str, &[&str])> = vec![("p.c", &[]), ("p.c", &["-shared"])];
        if target.starts_with("linux") {
            inputs.push(("p.c", &["-no-pie"]));
        }
        if target.starts_with("windows") {
            inputs.extend([("w.c", &[][..]), ("k.c", &[])]);
        }
        for level in [&["-O0"][..], &["-O0", "-g"], &["-O"], &["-O", "-g"]] {
            for (src, kind) in &inputs {
                let flags = [level, kind].concat();
                let source = link_by(&dir, target, src, &flags, "x", &mut provided(None));
                let set = link_by(&dir, target, src, &flags, "x", &mut provided(Some(&sets)));
                assert!(
                    source == set,
                    "{target} {src} {flags:?}: the set's image differs"
                );
            }
        }
    }
}

/// The entry `#pragma entrypoint` names binds in the set's startup code as
/// in the sources': the images are identical on every target, and the
/// host's runs the named function, not `main`.
#[test]
fn a_named_entry_binds_in_the_sets_runtime() {
    let dir = TempDir::new("badc-runtime-set-entry");
    let sets = dir.join("sets");
    std::fs::write(
        dir.join("e.c"),
        "#pragma entrypoint(custom_entry)\n\
         int main(void) { return 1; }\n\
         int custom_entry(void) { return 23; }\n",
    )
    .unwrap();
    for target in TARGETS {
        for level in ["-O0", "-O"] {
            let source = link_by(&dir, target, "e.c", &[level], "x", &mut provided(None));
            let set = link_by(
                &dir,
                target,
                "e.c",
                &[level],
                "x",
                &mut provided(Some(&sets)),
            );
            assert!(source == set, "{target} {level}: the set's image differs");
        }
    }
    let exe = dir.join(if cfg!(windows) { "e.exe" } else { "e" });
    for level in ["-O0", "-O"] {
        let status = provided(Some(&sets))
            .args(["-q", level])
            .arg(dir.join("e.c"))
            .arg("-o")
            .arg(&exe)
            .status()
            .expect("run badc");
        assert!(status.success(), "{level}: link failed");
        let run = Command::new(&exe).status().expect("run the image");
        assert_eq!(
            run.code(),
            Some(23),
            "{level}: the entry is not the named function"
        );
    }
}

/// A link whose options change the runtime's code, or that reads installed
/// headers, compiles the runtime's sources and generates no set.
#[test]
fn a_link_the_set_does_not_serve_compiles_the_sources() {
    let dir = TempDir::new("badc-runtime-set-keyed");
    let sets = dir.join("sets");
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    std::fs::create_dir_all(dir.join("home/include")).unwrap();
    let home = format!("--badc-home={}", dir.join("home").display());
    for flags in [&["-O", "-fno-omit-frame-pointer"][..], &["-O", &home]] {
        let source = link_by(&dir, "linux-x64", "p.c", flags, "x", &mut provided(None));
        let set = link_by(
            &dir,
            "linux-x64",
            "p.c",
            flags,
            "x",
            &mut provided(Some(&sets)),
        );
        assert!(source == set, "{flags:?}: the images differ");
        assert!(!sets.exists(), "{flags:?}: a set was generated");
    }
}

/// WASI links take the same optimized pool at both levels. The source
/// path and the prebuilt path must select the same objects in order.
#[test]
fn wasi_runtime_sets_match_the_source_link() {
    let dir = TempDir::new("badc-wasi-set");
    let sets = dir.join("sets");
    std::fs::write(
        dir.join("p.c"),
        r#"
#include <stdio.h>
#include <math.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    double x = argc > 1 ? atof(argv[1]) : 1.0;
    printf("%.3f", sin(x) + log(x));
    return 0;
}
"#,
    )
    .unwrap();
    for arch in [badc::Target::Wasm32Wasi, badc::Target::Wasm64Wasi] {
        let target = arch.id_str();
        for flags in [["-O0"], ["-O"]] {
            let src = link_by(&dir, target, "p.c", &flags, "src", &mut provided(None));
            let set = link_by(
                &dir,
                target,
                "p.c",
                &flags,
                "set",
                &mut provided(Some(&sets)),
            );
            assert!(set == src, "different WASI modules for {target} {flags:?}");
        }
        if badc::embedded_runtime_set(arch, true).is_none() {
            let path = sets
                .join(badc::SOURCE_FINGERPRINT)
                .join(format!("{target}-O.a"));
            let bytes = std::fs::read(path).expect("generated WASI runtime set");
            let set = badc::RuntimeSet::read(&bytes, arch, true).expect("read WASI runtime set");
            assert!(!set.pool.is_empty());
        }
    }
}

/// `--emit-runtime-sets` writes every supported set and a link reads
/// them as written.
#[test]
fn emitted_runtime_sets_serve_every_target() {
    let dir = TempDir::new("badc-runtime-set-emit");
    let sets = dir.join("sets");
    let status = Command::new(badc())
        .arg("--emit-runtime-sets")
        .arg(&sets)
        .status()
        .expect("run badc");
    assert!(status.success(), "--emit-runtime-sets failed");
    let listing = || -> Vec<(String, std::time::SystemTime)> {
        let mut out = Vec::new();
        for sub in std::fs::read_dir(&sets).unwrap().flatten() {
            for f in std::fs::read_dir(sub.path()).unwrap().flatten() {
                let modified = f.metadata().unwrap().modified().unwrap();
                out.push((f.file_name().to_string_lossy().into_owned(), modified));
            }
        }
        out.sort();
        out
    };
    let written = listing();
    let mut want: Vec<String> = (TARGETS.iter())
        .flat_map(|t| [format!("{t}-O.a"), format!("{t}-O0.a")])
        .collect();
    want.extend(["wasm32-wasi-O.a".to_owned(), "wasm64-wasi-O.a".to_owned()]);
    #[cfg(feature = "rust")]
    for target in [badc::Target::host(), badc::Target::Wasm32Wasi] {
        let options = badc::rust::CompileOptions {
            target,
            ..Default::default()
        };
        let key = options.image_key();
        let names = [true, false].map(|checks| badc::rust::Key { checks, ..key }.file_name());
        want.extend(names);
    }
    want.sort();
    let names: Vec<&str> = written.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, want);
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    for target in TARGETS {
        link_by(
            &dir,
            target,
            "p.c",
            &["-O"],
            "x",
            &mut provided(Some(&sets)),
        );
    }
    assert!(listing() == written, "a link rewrote the sets");
}

/// The parsed library of Rust is a file among the sets, made at the first use and again when it is
/// damaged. The program is the same as with the library's sources.
#[cfg(feature = "rust")]
#[test]
fn the_parsed_library_is_made_once() {
    let key = badc::rust::CompileOptions::default().image_key();
    if badc::rust::embedded_bytes(key).is_some() {
        return;
    }
    let dir = TempDir::new("badc-runtime-set-rust");
    let sets = dir.join("sets");
    let source = "use std::collections::BTreeMap;
        fn main() { println!(\"{:?}\", BTreeMap::from([(1, \"one\"), (2, \"two\")])); }";
    std::fs::write(dir.join("p.rs"), source).unwrap();
    let link = |sets: Option<&Path>| {
        let sub = if sets.is_some() { "x" } else { "src" };
        link_by(&dir, host(), "p.rs", &["-O0"], sub, &mut provided(sets))
    };
    let image = sets.join(badc::SOURCE_FINGERPRINT).join(key.file_name());
    let made_at = || std::fs::metadata(&image).unwrap().modified().unwrap();

    let of_sources = link(None);
    assert!(!image.exists(), "a file was made for the sources");
    let first = link(Some(&sets));
    let (bytes, at) = (std::fs::read(&image).unwrap(), made_at());
    assert!(link(Some(&sets)) == first);
    assert_eq!(made_at(), at, "the file was made again");
    let mut damaged = bytes.clone();
    let middle = damaged.len() / 2;
    damaged[middle] ^= 0x55;
    for wrong in [&damaged[..], &bytes[..middle], &[]] {
        std::fs::write(&image, wrong).unwrap();
        assert!(link(Some(&sets)) == first);
        let now = std::fs::read(&image).unwrap();
        assert!(now == bytes, "the damaged file is still there");
    }
    assert!(of_sources == first, "the programs differ");
}

/// A damaged set is generated again and serves the link.
#[test]
fn a_damaged_runtime_set_is_generated_again() {
    let dir = TempDir::new("badc-runtime-set-damaged");
    let sets = dir.join("sets");
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    let first = link_by(
        &dir,
        "linux-x64",
        "p.c",
        &["-O"],
        "x",
        &mut provided(Some(&sets)),
    );
    let sub = std::fs::read_dir(&sets)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let set = sub.join("linux-x64-O.a");
    let good = std::fs::read(&set).unwrap();
    std::fs::write(&set, &good[..good.len() / 2]).unwrap();
    let again = link_by(
        &dir,
        "linux-x64",
        "p.c",
        &["-O"],
        "x",
        &mut provided(Some(&sets)),
    );
    assert!(first == again, "the image differs");
    assert!(
        std::fs::read(&set).unwrap() == good,
        "the set was not written again"
    );
}

/// A function of the startup runtime.
const RUNTIME_FUNCTION: &str = "__c5_exit";

/// `--dump-ssa` prints the runtime's functions where a set serves the link.
#[test]
fn a_runtime_set_keeps_the_runtime_in_the_ssa_dump() {
    let dir = TempDir::new("badc-runtime-set-dump");
    let sets = dir.join("sets");
    std::fs::write(dir.join("p.c"), POOL_USER).unwrap();
    let dump = |sets: Option<&Path>| {
        let out = provided(sets)
            .args(["--target=linux-x64", "-O", "--dump-ssa", "p.c", "-o", "img"])
            .current_dir(&*dir)
            .output()
            .expect("run badc");
        assert!(out.status.success(), "link failed");
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let source = dump(None);
    assert!(
        source.contains(RUNTIME_FUNCTION),
        "no runtime function in the dump"
    );
    assert_eq!(dump(Some(&sets)), source);
}

/// `--verify-runtime-sets` passes a binary whose embedded sets its own
/// build reproduces, and refuses one that embeds none.
#[test]
fn the_embedded_sets_check_names_what_the_binary_holds() {
    let out = Command::new(badc())
        .arg("--verify-runtime-sets")
        .output()
        .expect("run badc");
    let (stdout, stderr) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    if out.status.success() {
        assert!(
            stdout.contains("12 embedded runtime sets match"),
            "{stdout}"
        );
    } else {
        assert!(stderr.contains("not embedded"), "{stderr}");
    }
}
