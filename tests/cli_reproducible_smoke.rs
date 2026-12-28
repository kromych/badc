//! An emitted image is a function of its declared inputs: the sources,
//! the flags, the target, and the environment variables the driver
//! documents. Each case here builds the same command under two states
//! of something the command line never named and requires the same
//! bytes, or names the input and requires the difference.

use std::path::{Path, PathBuf};
use std::process::Command;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn tempdir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("badc-reproducible-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("create parent dir");
    }
    std::fs::write(&p, body).expect("write file");
    p
}

/// Run badc in `dir` with `args` and the given environment on top of
/// the test's own, with the variables the cases toggle cleared first.
fn run(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> std::process::Output {
    let mut cmd = Command::new(badc());
    cmd.args(args).current_dir(dir);
    for var in [
        "SOURCE_DATE_EPOCH",
        "BADC_HOME",
        "SDKROOT",
        "MACOSX_DEPLOYMENT_TARGET",
    ] {
        cmd.env_remove(var);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output().expect("run badc")
}

fn stderr(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Link `src` for linux-x64 into `dir/<name>` and return the image.
fn image(dir: &Path, name: &str, src: &Path, flags: &[&str], env: &[(&str, &str)]) -> Vec<u8> {
    let exe = dir.join(name);
    let mut args = vec!["-q", "--target=linux-x64"];
    args.extend_from_slice(flags);
    args.push("-o");
    args.push(exe.to_str().unwrap());
    args.push(src.to_str().unwrap());
    let out = run(dir, &args, env);
    assert!(
        out.status.success(),
        "link of {name} failed: {}",
        stderr(&out)
    );
    std::fs::read(&exe).expect("read image")
}

const DATED: &str = "const char *d = __DATE__;\nconst char *t = __TIME__;\n\
                     int main(void) { return d[3] == ' ' && t[2] == ':' ? 0 : 1; }\n";

// C99 6.10.8p1 wants the date and time of translation; the
// reproducible-build convention fixes them through SOURCE_DATE_EPOCH,
// so two builds under one value are one image, and a value that names
// no instant is refused rather than read as one.
#[test]
fn source_date_epoch_fixes_date_and_time() {
    let dir = tempdir("epoch");
    let src = write(&dir, "d.c", DATED);
    let epoch = [("SOURCE_DATE_EPOCH", "0")];
    let out = run(&dir, &["-E", src.to_str().unwrap()], &epoch);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("\"Jan  1 1970\"") && text.contains("\"00:00:00\""),
        "SOURCE_DATE_EPOCH=0 must render as the epoch in UTC: {text}"
    );
    assert_eq!(
        image(&dir, "a", &src, &[], &epoch),
        image(&dir, "b", &src, &[], &epoch),
        "one SOURCE_DATE_EPOCH must give one image"
    );
    let later = [("SOURCE_DATE_EPOCH", "86400")];
    assert_ne!(
        image(&dir, "c", &src, &[], &epoch),
        image(&dir, "d", &src, &[], &later),
        "the instant is an input: a different one must change `__DATE__`"
    );
    for bad in ["yesterday", "-1", "253402300800"] {
        let out = run(
            &dir,
            &["-E", src.to_str().unwrap()],
            &[("SOURCE_DATE_EPOCH", bad)],
        );
        assert!(!out.status.success(), "`{bad}` must be refused");
        assert!(
            stderr(&out).contains("SOURCE_DATE_EPOCH"),
            "the refusal must name the variable: {}",
            stderr(&out)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--install` the embedded set under `home` and stamp a marker into
/// its `<stdbool.h>`, which the embedded copy does not define.
fn install_marked(dir: &Path, home: &Path) {
    let out = run(dir, &["--install", home.to_str().unwrap()], &[]);
    assert!(out.status.success(), "--install failed: {}", stderr(&out));
    write(
        home,
        "include/stdbool.h",
        "#define bool _Bool\n#define true 1\n#define false 0\n#define BADC_OVERLAY_OK 1\n",
    );
}

const MARKED: &str = "#include <stdbool.h>\nint main(void) { return BADC_OVERLAY_OK ? 0 : 1; }\n";

// The installed tree is an input only where the build names it, through
// the flag or the variable; a `~/.badc` the machine happens to carry is
// not read, and an empty flag withdraws the variable.
#[test]
fn installed_tree_is_read_only_where_named() {
    let dir = tempdir("home");
    let home = dir.join("home");
    install_marked(&dir, &home);
    let src = write(&dir, "m.c", MARKED);
    let home_flag = format!("--badc-home={}", home.display());
    let compiles = |flags: &[&str], env: &[(&str, &str)]| {
        let mut args = vec!["-q", "--target=linux-x64", "-o", "m"];
        args.extend_from_slice(flags);
        args.push(src.to_str().unwrap());
        run(&dir, &args, env).status.success()
    };
    let home_var = [("BADC_HOME", home.to_str().unwrap())];
    assert!(compiles(&[&home_flag], &[]), "--badc-home names the tree");
    assert!(compiles(&[], &home_var), "BADC_HOME names the tree");
    assert!(
        !compiles(&["--badc-home="], &home_var),
        "an empty --badc-home withdraws BADC_HOME"
    );
    assert!(!compiles(&[], &[]), "no tree named, no marker");
    // A `.badc` under $HOME is machine state, not a declaration.
    let user_home = dir.join("user");
    install_marked(&dir, &user_home.join(".badc"));
    assert!(
        !compiles(&[], &[("HOME", user_home.to_str().unwrap())]),
        "~/.badc must not be read on its own"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// Where the installed copies are the embedded ones, a build reading
// them is the same image to the byte: the runtime keeps its bare label
// and a bundled header its bare name, so no path of the tree reaches
// the DWARF unit names, the line tables or the file symbols.
#[test]
fn installed_tree_leaves_no_path_in_the_image() {
    let dir = tempdir("home-image");
    let home = dir.join("home");
    let out = run(&dir, &["--install", home.to_str().unwrap()], &[]);
    assert!(out.status.success(), "--install failed: {}", stderr(&out));
    let src = write(
        &dir,
        "g.c",
        "#include <stdio.h>\nint main(void) { puts(\"x\"); return 0; }\n",
    );
    let home_flag = format!("--badc-home={}", home.display());
    let installed = image(&dir, "a", &src, &["-g", &home_flag], &[]);
    let embedded = image(&dir, "b", &src, &["-g"], &[]);
    assert_eq!(
        installed, embedded,
        "the installed tree's location reached the image"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// The target's standard directories exist only under a declared root:
// `--sysroot=<dir>` supplies `usr/lib` to `-l` and `usr/include` to
// `#include`, after the bundled headers; without it no directory the
// command line did not name is read, on a native link too.
#[test]
fn sysroot_supplies_the_standard_directories() {
    let dir = tempdir("sysroot");
    let root = dir.join("root");
    let lib_src = write(&dir, "demo.c", "int demo_fn(void) { return 7; }\n");
    let so = root.join("usr/lib/libdemo.so");
    std::fs::create_dir_all(so.parent().unwrap()).unwrap();
    let out = run(
        &dir,
        &[
            "-q",
            "--target=linux-x64",
            "--shared",
            "--export-all",
            "-o",
            so.to_str().unwrap(),
            lib_src.to_str().unwrap(),
        ],
        &[],
    );
    assert!(out.status.success(), "build libdemo.so: {}", stderr(&out));
    write(&root, "usr/include/demo.h", "int demo_fn(void);\n");
    // A standard header in the root must not shadow the embedded copy.
    write(
        &root,
        "usr/include/stdio.h",
        "#error the sysroot's stdio.h shadowed the bundled one\n",
    );
    let src = write(
        &dir,
        "m.c",
        "#include <demo.h>\n#include <stdio.h>\nint main(void) { return demo_fn() == 7 ? 0 : 1; }\n",
    );
    let sysroot = format!("--sysroot={}", root.display());
    let linked = image(&dir, "m", &src, &[&sysroot, "-ldemo"], &[]);
    assert!(
        linked.windows(10).any(|w| w == b"libdemo.so"),
        "the library the root supplied must be the image's dependency"
    );
    let exe = dir.join("m2");
    let out = run(
        &dir,
        &[
            "-q",
            "--target=linux-x64",
            "-o",
            exe.to_str().unwrap(),
            "-ldemo",
            src.to_str().unwrap(),
        ],
        &[],
    );
    assert!(!out.status.success(), "no root declared, no library");
    let err = stderr(&out);
    assert!(
        err.contains("libdemo.so") && err.contains("--sysroot"),
        "the refusal must name the library and the flag: {err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// POSIX's <sys/shm.h> includes <sys/ipc.h> for struct ipc_perm, so the
// pair a unit includes resolves to one library's headers: the root's
// <sys/ipc.h>, which defines the structure as glibc's does, is not read
// beside the bundled <sys/shm.h>.
#[test]
fn sysroot_ipc_header_does_not_pair_with_the_bundled_shm_header() {
    let dir = tempdir("sysroot-ipc");
    let root = dir.join("root");
    write(
        &root,
        "usr/include/sys/ipc.h",
        "struct ipc_perm { int __key; };\n",
    );
    let src = write(
        &dir,
        "s.c",
        "#include <sys/ipc.h>\n#include <sys/shm.h>\n\
         int main(void) { return sizeof(struct ipc_perm) == 48 ? 0 : 1; }\n",
    );
    let sysroot = format!("--sysroot={}", root.display());
    image(&dir, "with", &src, &[&sysroot], &[]);
    image(&dir, "without", &src, &[], &[]);
    let _ = std::fs::remove_dir_all(&dir);
}

const DEMO_TBD: &str = "\
--- !tapi-tbd
tbd-version:     4
targets:         [ arm64-macos ]
install-name:    '/usr/lib/libdemo.dylib'
exports:
  - targets:         [ arm64-macos ]
    symbols:         [ _demo_fn ]
...
";

// A Mach-O target takes `$SDKROOT` as its root, the platform's own
// declaration of the SDK; an empty `--sysroot=` withdraws it, and an
// ELF target never reads it.
#[test]
fn sdkroot_is_the_mach_o_default_root() {
    let dir = tempdir("sdkroot");
    let sdk = dir.join("sdk");
    write(&sdk, "usr/lib/libdemo.tbd", DEMO_TBD);
    let src = write(
        &dir,
        "m.c",
        "int demo_fn(void);\nint main(void) { return demo_fn(); }\n",
    );
    let link = |target: &str, flags: &[&str], env: &[(&str, &str)]| {
        let mut args = vec!["-q", target, "-o", "m", "-ldemo"];
        args.extend_from_slice(flags);
        args.push(src.to_str().unwrap());
        run(&dir, &args, env)
    };
    let sdkroot = [("SDKROOT", sdk.to_str().unwrap())];
    let out = link("--target=macos-aarch64", &[], &sdkroot);
    assert!(
        out.status.success(),
        "SDKROOT names the root: {}",
        stderr(&out)
    );
    assert!(
        !link("--target=macos-aarch64", &["--sysroot="], &sdkroot)
            .status
            .success(),
        "an empty --sysroot withdraws SDKROOT"
    );
    assert!(
        !link("--target=macos-aarch64", &[], &[]).status.success(),
        "no root declared, no library"
    );
    assert!(
        !link("--target=linux-x64", &[], &sdkroot).status.success(),
        "SDKROOT is a Mach-O declaration only"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// `LC_BUILD_VERSION` records the version the declared SDK's
// `SDKSettings.json` names, by `--sysroot` or `$SDKROOT`; with none
// declared, or none readable, the image claims SDK 26.0. The minimum OS is
// the deployment target `-mmacosx-version-min=` or, without it,
// `$MACOSX_DEPLOYMENT_TARGET` gives, and 11.0, the first macOS on arm64,
// for none or one before it, as ld64 records it.
#[test]
fn mach_o_build_version_records_the_declared_sdk() {
    const LC_BUILD_VERSION: u32 = 0x32;
    let dir = tempdir("sdk-version");
    let src = write(&dir, "m.c", "int main(void) { return 0; }\n");
    let settings = |name: &str, version: &str| {
        let body =
            format!("{{\"DisplayName\":\"x\",\"Version\" : \"{version}\",\"VersionMap\":{{}}}}");
        write(&dir, &format!("{name}/SDKSettings.json"), &body);
        dir.join(name).to_str().unwrap().to_owned()
    };
    let (sdk15, sdk14, bad) = (
        settings("a", "15.4"),
        settings("b", "14.2.1"),
        settings("c", "15.x"),
    );
    let u32le = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let stamped = |flags: &[&str], env: &[(&str, &str)]| {
        let mut args = vec!["-q", "--target=macos-aarch64", "-o", "m"];
        args.extend_from_slice(flags);
        args.push(src.to_str().unwrap());
        let out = run(&dir, &args, env);
        assert!(out.status.success(), "{flags:?} {env:?}: {}", stderr(&out));
        let image = std::fs::read(dir.join("m")).expect("read the image");
        let mut off = 32;
        for _ in 0..u32le(&image, 16) {
            if u32le(&image, off) == LC_BUILD_VERSION {
                return (u32le(&image, off + 12), u32le(&image, off + 16));
            }
            off += u32le(&image, off + 4) as usize;
        }
        panic!("{flags:?} {env:?}: no LC_BUILD_VERSION");
    };
    assert_eq!(stamped(&[], &[]), (11 << 16, 26 << 16));
    assert_eq!(
        stamped(&[], &[("SDKROOT", &sdk15)]),
        (11 << 16, 0x000f_0400)
    );
    let sysroot = format!("--sysroot={sdk14}");
    assert_eq!(
        stamped(&[&sysroot], &[("SDKROOT", &sdk15)]),
        (11 << 16, 0x000e_0201)
    );
    assert_eq!(
        stamped(&["--sysroot="], &[("SDKROOT", &sdk15)]),
        (11 << 16, 26 << 16)
    );
    assert_eq!(stamped(&[], &[("SDKROOT", &bad)]), (11 << 16, 26 << 16));
    let target = |v| [("MACOSX_DEPLOYMENT_TARGET", v)];
    assert_eq!(
        stamped(&["-mmacosx-version-min=12.3.1"], &[]).0,
        0x000c_0301
    );
    assert_eq!(
        stamped(&["-mmacos-version-min=13"], &target("12.3")).0,
        13 << 16
    );
    assert_eq!(stamped(&[], &target("12.3")).0, 0x000c_0300);
    assert_eq!(stamped(&["-mmacosx-version-min=10.15"], &[]).0, 11 << 16);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Static data the image can drop and a wholly-zero object the writer
/// can move to `.bss`: what the two data knobs decide.
const KNOBBED: &str = "static int unused[64] = { 1, 2, 3 };\nstatic char zeros[4096];\n\
                       int main(void) { return zeros[1]; }\n";

// The data-DCE and bss-segregation knobs are test hooks: a production
// build never consults the environment, so the same command emits the
// same bytes whatever the variables say. Under the `codegen_test`
// feature they are live, the way the pressure caps are, and the
// measurement log is written; without it the log file never appears.
#[test]
fn environment_knobs_do_not_reach_a_production_build() {
    let dir = tempdir("knobs");
    let src = write(&dir, "k.c", KNOBBED);
    let log = dir.join("dce.log");
    let knobs = [
        ("BADC_NO_DATA_DCE", "1"),
        ("BADC_NO_BSS_SEGREGATE", "1"),
        ("BADC_DATA_DCE_LOG", log.to_str().unwrap()),
    ];
    let plain = image(&dir, "a", &src, &[], &[]);
    let knobbed = image(&dir, "b", &src, &[], &knobs);
    if cfg!(feature = "codegen_test") {
        assert_ne!(
            plain, knobbed,
            "the test hooks must still act under codegen_test"
        );
        assert!(
            log.is_file(),
            "the measurement log is written under codegen_test"
        );
    } else {
        assert_eq!(
            plain, knobbed,
            "an environment knob reached a production build"
        );
        assert!(
            !log.exists(),
            "a production build wrote the measurement log"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The sum overflows with an argument, which C17 6.5p5 leaves undefined.
const OVERFLOWING: &str = "#include <limits.h>\n\
                           __attribute__((noinline)) long long next(int x) { return x + 1; }\n\
                           int main(int argc, char **argv) {\n\
                           return next(argc > 1 ? INT_MAX : 41) == 42 ? 0 : 3; }\n";

// `BADC_CHECK_MARKS` makes a program stop where a value does not fit its type
// although the named pass leaves it marked as one that does.
#[test]
fn a_marked_value_that_does_not_fit_stops_a_checked_program() {
    let dir = tempdir("marks");
    let src = write(&dir, "m.c", OVERFLOWING);
    for pass in ["drop_redundant_extend::run", "layout::run"] {
        let exe = dir.join(format!("m{}{}", pass.len(), std::env::consts::EXE_SUFFIX));
        let args = [
            "-q",
            "-O",
            "-o",
            exe.to_str().unwrap(),
            src.to_str().unwrap(),
        ];
        let out = run(&dir, &args, &[("BADC_CHECK_MARKS", pass)]);
        assert!(out.status.success(), "{}", stderr(&out));
        let end = |args: &[&str]| Command::new(&exe).args(args).status().expect("run").code();
        assert_eq!(end(&[]), Some(0), "{pass}");
        let checked = cfg!(feature = "codegen_test");
        assert_eq!(end(&["overflow"]) != Some(3), checked, "{pass}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multi_tu_wasm32_build_is_byte_for_byte_deterministic() {
    let dir = tempdir("wasm32-multi");
    let a = write(
        &dir,
        "a.c",
        "extern int helper(int);\nint table_fn(int x) { return x + 1; }\n\
         int (*fp)(int) = table_fn;\nint main(void) { return helper(fp(10)); }\n",
    );
    let b = write(
        &dir,
        "b.c",
        "static int scale = 3;\nint helper(int x) { return x * scale; }\n",
    );
    let build = |tag: &str, jobs: &str| -> (Vec<u8>, Vec<u8>) {
        let ao = dir.join(format!("a_{tag}.o"));
        let bo = dir.join(format!("b_{tag}.o"));
        let ar = dir.join(format!("libb_{tag}.a"));
        let out = dir.join(format!("out_{tag}.wasm"));
        for (src, obj) in [(&a, &ao), (&b, &bo)] {
            let r = run(
                &dir,
                &[
                    "-q",
                    "--target=wasm32",
                    "-O",
                    "-c",
                    src.to_str().unwrap(),
                    "-o",
                    obj.to_str().unwrap(),
                ],
                &[("SOURCE_DATE_EPOCH", "0")],
            );
            assert!(r.status.success(), "{}", stderr(&r));
        }
        let r = run(
            &dir,
            &["--ar", "rcs", ar.to_str().unwrap(), bo.to_str().unwrap()],
            &[],
        );
        assert!(r.status.success(), "{}", stderr(&r));
        let r = run(
            &dir,
            &[
                "-q",
                "--target=wasm32",
                "-O",
                jobs,
                "--gc-sections",
                ao.to_str().unwrap(),
                ar.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ],
            &[("SOURCE_DATE_EPOCH", "0")],
        );
        assert!(r.status.success(), "{}", stderr(&r));
        (
            std::fs::read(&ao).expect("read .o"),
            std::fs::read(&out).expect("read .wasm"),
        )
    };
    let (o1, w1) = build("1", "-j1");
    let (o2, w2) = build("2", "-j4");
    assert_eq!(o1, o2, "wasm32 relocatable .o must be deterministic");
    assert_eq!(w1, w2, "wasm32 linked .wasm must be deterministic");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wasm32_wasi_hosted_and_dwarf_builds_are_byte_identical() {
    let dir = tempdir("wasm32-wasi-repro");
    let a = write(
        &dir,
        "a.c",
        "#include <stdio.h>\nextern int calc(int);\nint main(void) { printf(\"%d\\n\", calc(20)); return 0; }\n",
    );
    let b = write(&dir, "b.c", "int calc(int x) { return x * 2 + 2; }\n");
    let build = |tag: &str, jobs: &str| -> Vec<u8> {
        let out = dir.join(format!("wasi_{tag}.wasm"));
        let r = run(
            &dir,
            &[
                "-q",
                "--target=wasm32-wasi",
                "-O",
                "-g",
                jobs,
                "--gc-sections",
                a.to_str().unwrap(),
                b.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ],
            &[("SOURCE_DATE_EPOCH", "0")],
        );
        assert!(r.status.success(), "{}", stderr(&r));
        std::fs::read(&out).expect("read .wasm")
    };
    let w1 = build("1", "-j1");
    let w2 = build("2", "-j4");
    assert_eq!(w1, w2, "wasm32-wasi -g linked .wasm must be deterministic");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wasm64_wasi_and_extended_proposals_are_byte_identical() {
    let dir = tempdir("wasm64-wasi-repro");
    let a = write(
        &dir,
        "a.c",
        "#include <setjmp.h>\n#include <stdatomic.h>\n#include <stdio.h>\n\
         extern int step(int n, int acc);\n\
         _Thread_local int tl = 3;\n_Atomic int g = 1;\n\
         int main(void) { jmp_buf jb; int r = setjmp(jb); if (!r) longjmp(jb, step(10, 0)); \
         printf(\"%d\\n\", r + tl + atomic_fetch_add(&g, 2)); return 0; }\n",
    );
    let b = write(
        &dir,
        "b.c",
        "int step(int n, int acc) { return n <= 0 ? acc : step(n - 1, acc + 1); }\n",
    );
    let build = |tag: &str, jobs: &str| -> Vec<u8> {
        let out = dir.join(format!("wasi64_{tag}.wasm"));
        let r = run(
            &dir,
            &[
                "-q",
                "--target=wasm64-wasi",
                "-O",
                "-g",
                "-msimd128",
                "-mtail-call",
                "-fwasm-exceptions",
                "-matomics",
                jobs,
                "--gc-sections",
                a.to_str().unwrap(),
                b.to_str().unwrap(),
                "-o",
                out.to_str().unwrap(),
            ],
            &[("SOURCE_DATE_EPOCH", "0")],
        );
        assert!(r.status.success(), "{}", stderr(&r));
        std::fs::read(&out).expect("read .wasm")
    };
    let w1 = build("1", "-j1");
    let w2 = build("2", "-j4");
    assert_eq!(
        w1, w2,
        "wasm64-wasi extended linked .wasm must be deterministic"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
