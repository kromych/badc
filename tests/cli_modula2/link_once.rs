//! A bundled module that several units compiled apart import is linked once:
//! its procedures, variables, and initialization appear once in the program,
//! whichever objects carry it, in either link order, through a relocatable
//! link or an archive, and under `--jit`. Its body runs once, when the first
//! importer is initialized, as in one compilation.

use super::{TempDir, badc_bin};
use std::process::{Command, Output};

const A_DEF: &str = "DEFINITION MODULE a;
VAR entry: BOOLEAN;
PROCEDURE Hello;
END a.
";

const A_MOD: &str = "IMPLEMENTATION MODULE a;
IMPORT InOut, STextIO;
PROCEDURE Hello;
BEGIN STextIO.WriteString(\"a\") END Hello;
BEGIN
  entry := InOut.Done;
  InOut.Done := FALSE
END a.
";

const B_DEF: &str = "DEFINITION MODULE b;
PROCEDURE Done (): BOOLEAN;
PROCEDURE Hello;
END b.
";

const B_MOD: &str = "IMPLEMENTATION MODULE b;
IMPORT InOut, STextIO;
PROCEDURE Done (): BOOLEAN;
BEGIN RETURN InOut.Done END Done;
PROCEDURE Hello;
BEGIN STextIO.WriteString(\"b\"); STextIO.WriteLn END Hello;
END b.
";

/// InOut's body sets `Done` before `a`'s body clears it; a second run of
/// InOut's body before `b` reads it would set it again.
const M_MOD: &str = "MODULE m;
IMPORT a, b;
BEGIN
  a.Hello; b.Hello;
  HALT(ORD(a.entry) + 2 * ORD(b.Done()))
END m.
";

const DIALECTS: [&str; 4] = ["pim", "iso", "gm2-pim", "gm2-iso"];

fn badc(dir: &TempDir, args: &[&str]) -> Output {
    let out = Command::new(badc_bin())
        .current_dir(&dir.path)
        .args(args)
        .output();
    out.expect("run badc")
}

fn ok(out: &Output, what: &str) {
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{what}: {err}");
}

fn units(tag: &str) -> TempDir {
    let dir = TempDir::new(tag);
    for (name, text) in [
        ("a.def", A_DEF),
        ("a.mod", A_MOD),
        ("b.def", B_DEF),
        ("b.mod", B_MOD),
    ] {
        dir.write(name, text);
    }
    dir.write("m.mod", M_MOD);
    dir
}

/// Each unit compiled apart under `dialect` with `flags`; the objects' names.
fn compile(dir: &TempDir, dialect: &str, flags: &[(&str, &[&str])]) -> Vec<String> {
    let mut objects = Vec::new();
    for &(unit, extra) in flags {
        let obj = format!("{unit}{}.o", extra.join(""));
        let mut args = vec![
            format!("--m2-dialect={dialect}"),
            "-c".into(),
            format!("{unit}.mod"),
        ];
        args.extend(extra.iter().map(|s| s.to_string()));
        args.extend(["-o".into(), obj.clone()]);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        ok(&badc(dir, &refs), &format!("{dialect} -c {unit}"));
        objects.push(obj);
    }
    objects
}

fn run(dir: &TempDir, exe: &str) -> (Option<i32>, String) {
    let out = Command::new(dir.path.join(exe))
        .output()
        .expect("run program");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
    )
}

fn link_and_run(dir: &TempDir, objects: &[&str], exe: &str) -> (Option<i32>, String) {
    let mut args: Vec<&str> = objects.to_vec();
    args.extend(["-o", exe]);
    ok(&badc(dir, &args), &format!("link {objects:?}"));
    run(dir, exe)
}

const EXPECTED: (Option<i32>, &str) = (Some(1), "ab\n");

#[test]
fn a_bundled_module_imported_by_units_compiled_apart_links_once_in_either_order() {
    for dialect in DIALECTS {
        let dir = units(&format!("link_once_{dialect}"));
        let none: &[&str] = &[];
        compile(&dir, dialect, &[("m", none), ("a", none), ("b", none)]);
        for order in [["m.o", "a.o", "b.o"], ["b.o", "a.o", "m.o"]] {
            let (code, out) = link_and_run(&dir, &order, "p.exe");
            assert_eq!((code, out.as_str()), EXPECTED, "{dialect} {order:?}");
        }
        let together = badc(
            &dir,
            &[
                &format!("--m2-dialect={dialect}"),
                "m.mod",
                "a.mod",
                "b.mod",
                "-o",
                "t.exe",
            ],
        );
        ok(&together, "one compilation");
        assert_eq!(
            run(&dir, "t.exe"),
            (EXPECTED.0, EXPECTED.1.to_string()),
            "{dialect}"
        );
    }
}

/// The main unit uses a bundled module both directly and through an
/// implementation compiled apart.
#[test]
fn a_main_module_and_an_import_share_text_io() {
    let dir = TempDir::new("link_once_main");
    dir.write("e.def", "DEFINITION MODULE e; PROCEDURE hi; END e.");
    dir.write(
        "e.mod",
        r#"IMPLEMENTATION MODULE e;
        FROM STextIO IMPORT WriteString, WriteLn;
        PROCEDURE hi; BEGIN WriteString("e"); WriteLn END hi;
        END e."#,
    );
    dir.write(
        "c.mod",
        r#"MODULE c;
        FROM STextIO IMPORT WriteString, WriteLn;
        IMPORT e;
        BEGIN WriteString("c"); WriteLn; e.hi END c."#,
    );
    for dialect in DIALECTS {
        compile(&dir, dialect, &[("c", &[]), ("e", &[])]);
        assert_eq!(
            link_and_run(&dir, &["c.o", "e.o"], "text.exe"),
            (Some(0), "c\ne\n".to_string()),
            "{dialect}"
        );
    }
}

/// The kept copy of a member may come from an object built at another
/// optimization level than its caller's.
#[test]
fn optimized_and_unoptimized_copies_of_a_bundled_module_link_in_either_order() {
    let dir = units("link_once_opt");
    let (o0, o2): (&[&str], &[&str]) = (&[], &["-O"]);
    compile(&dir, "iso", &[("m", o0), ("a", o2), ("b", o0)]);
    compile(&dir, "iso", &[("a", o0), ("b", o2)]);
    for order in [
        ["m.o", "a-O.o", "b.o"],
        ["b.o", "a-O.o", "m.o"],
        ["m.o", "a.o", "b-O.o"],
        ["b-O.o", "a.o", "m.o"],
    ] {
        let (code, out) = link_and_run(&dir, &order, "p.exe");
        assert_eq!((code, out.as_str()), EXPECTED, "{order:?}");
    }
}

#[test]
fn a_relocatable_link_and_an_archive_keep_one_copy_of_a_bundled_module() {
    let dir = units("link_once_r_ar");
    let g: &[&str] = &["-g"];
    compile(&dir, "iso", &[("m", g), ("a", g), ("b", g)]);
    ok(
        &badc(&dir, &["--ld", "-r", "a-g.o", "b-g.o", "-o", "ab.o"]),
        "ld -r",
    );
    assert_eq!(
        link_and_run(&dir, &["m-g.o", "ab.o"], "r.exe"),
        (EXPECTED.0, EXPECTED.1.to_string())
    );
    ok(
        &badc(&dir, &["--ar", "rcs", "libab.a", "a-g.o", "b-g.o"]),
        "ar",
    );
    assert_eq!(
        link_and_run(&dir, &["m-g.o", "libab.a"], "l.exe"),
        (EXPECTED.0, EXPECTED.1.to_string())
    );
}

#[test]
fn the_jit_links_a_bundled_module_once_with_objects_that_carry_it() {
    let dir = units("link_once_jit");
    let none: &[&str] = &[];
    compile(&dir, "iso", &[("a", none), ("b", none)]);
    // The JIT follows source imports too. Supply only the definitions
    // and the implementation objects for this link.
    for name in ["a.mod", "b.mod"] {
        std::fs::rename(dir.path.join(name), dir.path.join(format!("{name}.saved"))).unwrap();
    }
    let out = badc(&dir, &["--m2-dialect=iso", "--jit", "m.mod", "a.o", "b.o"]);
    let text = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!((out.status.code(), text.as_str()), EXPECTED, "{err}");
}

/// The linked JIT exports the shared image's code and data. The bundled
/// members coalesce within that image and belong to its own runtime.
#[test]
fn shared_images_export_the_user_modules_and_keep_their_bundled_state_private() {
    let dir = units("link_once_shared");
    for target in ["linux-aarch64", "linux-x64"] {
        let out = badc(
            &dir,
            &[
                &format!("--target={target}"),
                "--m2-dialect=iso",
                "--shared",
                "--export-all",
                "--export-data",
                "a.mod",
                "b.mod",
                "-o",
                "lib.so",
            ],
        );
        ok(&out, target);
        let bytes = std::fs::read(dir.path.join("lib.so")).unwrap();
        let lib = badc::parse_shared_library(&bytes).unwrap();
        for name in ["a__Hello", "a__entry", "b__Done"] {
            assert!(lib.exports.contains(name), "{target}: missing {name}");
        }
        for name in [
            "STextIO__WriteString",
            "InOut__Done",
            "InOut____inited",
            "__badc_m2_active",
        ] {
            assert!(!lib.exports.contains(name), "{target}: exported {name}");
        }
    }
}

/// A user's module with a bundled module's name, compiled apart, still
/// conflicts with the bundled copy another object carries.
#[test]
fn a_user_module_named_as_a_bundled_one_conflicts_with_its_copy() {
    let dir = TempDir::new("link_once_user");
    dir.write(
        "u/STextIO.def",
        "DEFINITION MODULE STextIO;\nPROCEDURE WriteString (s: ARRAY OF CHAR);\nEND STextIO.\n",
    );
    dir.write("u/STextIO.mod", "IMPLEMENTATION MODULE STextIO;\nPROCEDURE WriteString (s: ARRAY OF CHAR);\nBEGIN\nEND WriteString;\nEND STextIO.\n");
    dir.write(
        "v/n.mod",
        "MODULE n;\nIMPORT STextIO;\nBEGIN\n  STextIO.WriteString(\"n\")\nEND n.\n",
    );
    ok(
        &badc(
            &dir,
            &["--m2-dialect=iso", "-c", "u/STextIO.mod", "-o", "s.o"],
        ),
        "user module",
    );
    ok(
        &badc(&dir, &["--m2-dialect=iso", "-c", "v/n.mod", "-o", "n.o"]),
        "importer",
    );
    let out = badc(&dir, &["n.o", "s.o", "-o", "ns.exe"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("multiple definition of `STextIO__WriteString`"),
        "{err}"
    );
}

/// The host linker keeps one copy through the objects' COMDAT groups and
/// reports nothing for the discarded copies' unwind and debug data.
#[cfg(target_os = "linux")]
#[test]
fn the_host_linker_keeps_one_copy_of_a_bundled_module() {
    let dir = units("link_once_host");
    let g: &[&str] = &["-g"];
    compile(&dir, "iso", &[("m", g), ("a", g), ("b", g)]);
    let lld = Command::new("ld.lld")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    let linkers: &[&[&str]] = if lld {
        &[&[], &["-fuse-ld=lld"]]
    } else {
        &[&[]]
    };
    for extra in linkers {
        let out = Command::new("cc")
            .current_dir(&dir.path)
            .args(*extra)
            .args(["m-g.o", "a-g.o", "b-g.o", "-o", "h"])
            .output()
            .expect("run cc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && err.trim().is_empty(),
            "cc {extra:?}: {err}"
        );
        assert_eq!(
            run(&dir, "h"),
            (EXPECTED.0, EXPECTED.1.to_string()),
            "cc {extra:?}"
        );
    }
}

/// Each compiled program has a body for InOut. The interpreter and JIT
/// must redirect either unit's references to the other unit's copy.
#[test]
fn units_joined_in_memory_share_the_bundled_modules_data() {
    use badc::m2::{CompileOptions, compile_modules, compile_parsed_modules, parse};
    let def = "DEFINITION MODULE a; PROCEDURE set; END a.";
    let set = "IMPLEMENTATION MODULE a; IMPORT InOut;
               PROCEDURE set; BEGIN InOut.Done := TRUE END set; END a.";
    let read = "MODULE m; IMPORT a, InOut;
                BEGIN InOut.Done := FALSE; a.set; HALT(ORD(InOut.Done)) END m.";
    let main = compile_modules(&[def], &[], read, CompileOptions::default()).unwrap();
    let part = compile_parsed_modules(
        &[parse(def).unwrap()],
        &[parse(set).unwrap()],
        None,
        CompileOptions::default(),
    )
    .unwrap();
    for ahead in [0, 1] {
        let units = badc::OnDemandSources::new(badc::Target::host(), Default::default())
            .with_programs(vec![part.clone()], ahead);
        let vm = badc::Vm::with_sources(main.clone(), badc::StdHost::default(), &units);
        assert_eq!(vm.run().unwrap(), 1);
        let jit = badc::jit_run_with_sources(&main, &[], Default::default(), &units, &mut |_| {});
        assert_eq!(jit.unwrap(), 1);
    }
}
