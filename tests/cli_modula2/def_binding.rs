//! What a definition module's procedures and variables bind to: the names
//! its implementation module defines, whether or not that is compiled with
//! the caller, or C's names when the module is declared foreign.

use super::{TempDir, badc_bin, stdout_text};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const DIALECTS: [&str; 4] = ["pim", "iso", "gm2-pim", "gm2-iso"];

fn badc(dir: &Path, args: &[&str]) -> Output {
    let out = Command::new(badc_bin())
        .current_dir(dir)
        .args(args)
        .output();
    out.expect("run badc")
}

/// `module` of `dir` compiled alone to `<module>.o` in `dir`'s parent.
fn object(dir: &Path, dialect: &str, opt: &str, module: &str) -> PathBuf {
    let obj = dir.parent().unwrap().join(format!("{module}.o"));
    let (d, src) = (format!("--m2-dialect={dialect}"), format!("{module}.mod"));
    let out = badc(dir, &[&d, "-c", opt, &src, "-o", obj.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{dialect} {opt} {module}: {err}");
    obj
}

/// The output of the image linked from `objs`, or the link's diagnostics.
fn linked(dir: &Path, objs: &[&PathBuf]) -> Result<String, String> {
    let exe = dir.join(if cfg!(windows) { "a.exe" } else { "a" });
    let mut args: Vec<&str> = objs.iter().map(|o| o.to_str().unwrap()).collect();
    args.extend(["-o", exe.to_str().unwrap()]);
    let link = badc(dir, &args);
    if !link.status.success() {
        return Err(String::from_utf8_lossy(&link.stderr).into_owned());
    }
    let run = Command::new(&exe).output().expect("run");
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    Ok(stdout_text(&run))
}

/// `impl/` holds the definition and implementation modules, `use/` the
/// programs with the definition modules only.
fn split_tree(tag: &str) -> TempDir {
    let dir = TempDir::new(tag);
    for (name, text) in [
        ("conv.def", include_str!("def_binding/conv.def")),
        ("Bump.def", include_str!("def_binding/Bump.def")),
        ("fc.def", include_str!("def_binding/fc.def")),
    ] {
        dir.write(&format!("impl/{name}"), text);
        dir.write(&format!("use/{name}"), text);
    }
    for (name, text) in [
        ("impl/conv.mod", include_str!("def_binding/conv.mod")),
        ("impl/Bump.mod", include_str!("def_binding/Bump.mod")),
        ("impl/fc.mod", include_str!("def_binding/fc.mod")),
        ("use/T.mod", include_str!("def_binding/T.mod")),
        ("use/Count.mod", include_str!("def_binding/Count.mod")),
        ("use/U.mod", include_str!("def_binding/U.mod")),
    ] {
        dir.write(name, text);
    }
    dir
}

/// Whether an ELF or Mach-O object's string table holds `name` as a whole
/// entry, with or without Mach-O's leading underscore.
fn names_symbol(obj: &Path, name: &str) -> bool {
    let bytes = std::fs::read(obj).expect("read object");
    [format!("\0{name}\0"), format!("\0_{name}\0")]
        .iter()
        .any(|n| bytes.windows(n.len()).any(|w| w == n.as_bytes()))
}

/// A program compiled where only `conv.def` is found calls the procedure
/// `conv.mod` defines and shares its variable, in every dialect, at -O0,
/// -O and -g; C's `strtold`, which a bare name would reach, is not named.
#[test]
fn a_plain_module_built_apart_binds_to_its_implementation() {
    let dir = split_tree("def-binding-plain");
    let (imp, user) = (dir.path.join("impl"), dir.path.join("use"));
    for dialect in DIALECTS {
        for opt in ["-O0", "-O", "-g"] {
            let conv = object(&imp, dialect, opt, "conv");
            let bump = object(&imp, dialect, opt, "Bump");
            let t = object(&user, dialect, opt, "T");
            let count = object(&user, dialect, opt, "Count");
            let what = format!("{dialect} {opt}");
            if !cfg!(windows) {
                assert!(!names_symbol(&t, "strtold"), "{what}");
            }
            let want = "ORD(e)=0 overwritten bytes=0 result=7 calls=11\n";
            assert_eq!(
                linked(&dir.path, &[&t, &conv]).as_deref(),
                Ok(want),
                "{what}"
            );
            let shared = linked(&dir.path, &[&count, &bump, &conv]);
            assert_eq!(shared.as_deref(), Ok("calls=12\n"), "{what}");
            let alone = linked(&dir.path, &[&t]).expect_err(&what);
            assert!(
                alone.contains("undefined reference to `conv__strtold`"),
                "{what}: {alone}"
            );
            assert!(
                alone.contains("undefined reference to `conv__calls`"),
                "{what}: {alone}"
            );
        }
    }
}

/// The Modula-2 implementation of a `FOR "C"` module defines the C names,
/// which a program compiled apart binds to.
#[test]
fn a_foreign_module_written_in_modula2_defines_the_c_names() {
    let dir = split_tree("def-binding-foreign");
    let (imp, user) = (dir.path.join("impl"), dir.path.join("use"));
    for dialect in DIALECTS {
        let fc = object(&imp, dialect, "-O0", "fc");
        let u = object(&user, dialect, "-O0", "U");
        let out = linked(&dir.path, &[&u, &fc]);
        assert_eq!(out.as_deref(), Ok("twice=42 count=1\n"), "{dialect}");
    }
}

/// A missing implementation module is an undefined reference whose message
/// says how to bind C.
#[test]
fn a_missing_implementation_is_undefined_with_a_note() {
    let dir = split_tree("def-binding-missing");
    let user = dir.path.join("use");
    let exe = dir.path.join(if cfg!(windows) { "t.exe" } else { "t" });
    for dialect in DIALECTS {
        let d = format!("--m2-dialect={dialect}");
        for mode in [
            &["-o", exe.to_str().unwrap()][..],
            &["--jit"],
            &["--interp"],
        ] {
            let out = badc(&user, &[&[d.as_str(), "T.mod"], mode].concat());
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{dialect} {mode:?}");
            assert!(
                err.contains("undefined reference to `conv__"),
                "{dialect} {mode:?}: {err}"
            );
            assert!(
                err.contains("DEFINITION MODULE FOR \"C\""),
                "{dialect} {mode:?}: {err}"
            );
        }
    }
}

/// Units compiled apart keep what only another unit reaches: a definition
/// module's variable that only the program names, a `FOR "C"` module's
/// variable that only C names, a module body and FINALLY part that nothing
/// calls, and a procedure reached only through a constant.
#[test]
fn an_object_built_apart_keeps_what_only_other_units_reach() {
    let dir = TempDir::new("def-binding-keep");
    for (name, text) in [
        ("keep/Keep.def", include_str!("def_binding/Keep.def")),
        ("keep/Keep.mod", include_str!("def_binding/Keep.mod")),
        (
            "keep/KeepMain.mod",
            include_str!("def_binding/KeepMain.mod"),
        ),
        ("keep/cvar.def", include_str!("def_binding/cvar.def")),
        ("keep/cvar.mod", include_str!("def_binding/cvar.mod")),
        ("keep/cio.def", include_str!("def_binding/cio.def")),
        ("keep/cio.c", include_str!("def_binding/cio.c")),
    ] {
        dir.write(name, text);
    }
    let src = dir.path.join("keep");
    let cio = dir.path.join("cio.o");
    let out = badc(&src, &["-c", "cio.c", "-o", cio.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    for dialect in ["iso", "gm2-iso"] {
        for opt in ["-O0", "-O"] {
            let [main, keep, cvar] =
                ["KeepMain", "Keep", "cvar"].map(|m| object(&src, dialect, opt, m));
            let out = linked(&dir.path, &[&main, &keep, &cvar, &cio]);
            let want = "body\nhook\nmain\nfinally\n";
            assert_eq!(out.as_deref(), Ok(want), "{dialect} {opt}");
        }
    }
}

/// A procedure of a foreign module written in Modula-2 takes no open
/// array: a C caller passes no HIGH.
#[test]
fn a_foreign_module_written_in_modula2_takes_no_open_array() {
    let dir = TempDir::new("def-binding-open");
    dir.write(
        "fo.def",
        "DEFINITION MODULE FOR \"C\" fo;\nPROCEDURE len (s: ARRAY OF CHAR) : INTEGER;\nEND fo.\n",
    );
    dir.write("fo.mod", "IMPLEMENTATION MODULE fo;\nPROCEDURE len (s: ARRAY OF CHAR) : INTEGER;\nBEGIN\n  RETURN HIGH(s)\nEND len;\nEND fo.\n");
    for dialect in DIALECTS {
        let out = badc(
            &dir.path,
            &[&format!("--m2-dialect={dialect}"), "-c", "fo.mod"],
        );
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{dialect}");
        assert!(
            err.contains("parameter 's' of 'len' is an open array"),
            "{dialect}: {err}"
        );
    }
}

/// The output and diagnostics of `Main.mod` run with `Ctw.def` holding
/// `head` before its heading and `inner` after it.
fn run_ctw(dir: &TempDir, dialect: &str, (head, inner): (&str, &str)) -> (String, String) {
    let def = "PROCEDURE twice(n: INTEGER): INTEGER;\nEND Ctw.\n";
    dir.write(
        "Ctw.def",
        &format!("{head}\nDEFINITION MODULE Ctw;\n{inner}\n{def}"),
    );
    let d = format!("--m2-dialect={dialect}");
    let out = badc(&dir.path, &[&d, "--interp", "Main.mod", "twice.c"]);
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    (stdout_text(&out), err)
}

/// ACK's `(*$Foreign*)`, the last comment before `DEFINITION MODULE`,
/// binds the module to C under `pim`, in each spelling ACK's library uses;
/// placed elsewhere it is an unknown pragma, and in the other dialects a
/// comment.
#[test]
fn an_ack_foreign_directive_binds_the_module_to_c() {
    let dir = TempDir::new("def-binding-ack-foreign");
    dir.write("twice.c", "int twice(int n) { return 2 * n; }\n");
    dir.write(
        "Main.mod",
        "MODULE Main;\nFROM InOut IMPORT WriteInt, WriteLn;\nFROM Ctw IMPORT twice;\n\
         BEGIN\n  WriteInt(twice(21), 0); WriteLn\nEND Main.\n",
    );
    let unbound = "undefined reference to `Ctw__twice`";
    for head in [
        "(*$Foreign*)",
        "(*$Foreign *)",
        "(*$Foreign language module *)",
        "(* A module C implements. *)\n\n(*$Foreign*)\n",
    ] {
        let (out, err) = run_ctw(&dir, "pim", (head, ""));
        assert_eq!(out, "42\n", "{head}: {err}");
        assert!(!err.contains("pragma"), "{head}: {err}");
        for dialect in ["iso", "gm2-pim", "gm2-iso"] {
            let (_, err) = run_ctw(&dir, dialect, (head, ""));
            assert!(err.contains(unbound), "{dialect} {head}: {err}");
            assert!(!err.contains("pragma"), "{dialect} {head}: {err}");
        }
    }
    for head in ["(*$ForeignX*)", "(*$foreign*)"] {
        let (_, err) = run_ctw(&dir, "pim", (head, ""));
        assert!(
            err.contains(unbound) && !err.contains("pragma"),
            "{head}: {err}"
        );
    }
    for placed in [
        ("(*$Foreign*)\n(* A module C implements. *)", ""),
        ("", "(*$Foreign*)"),
    ] {
        let (_, err) = run_ctw(&dir, "pim", placed);
        assert!(
            err.contains("unknown pragma '$Foreign' ignored"),
            "{placed:?}: {err}"
        );
        assert!(err.contains(unbound), "{placed:?}: {err}");
    }
}
