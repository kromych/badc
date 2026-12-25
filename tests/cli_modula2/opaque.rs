//! Opaque types: what a client sees, what may implement one, and how they
//! relate to ADDRESS and pointer types.

use super::{TempDir, badc_bin, stdout_text};
use std::path::Path;
use std::process::Command;

const DIALECTS: [&str; 4] = ["pim", "iso", "gm2-pim", "gm2-iso"];

/// Whether badc accepts `files` in `dir` under `dialect` with `args`.
fn accepts(dir: &Path, dialect: &str, args: &[&str], files: &[&str]) -> bool {
    Command::new(badc_bin())
        .current_dir(dir)
        .arg(format!("--m2-dialect={dialect}"))
        .args(["-I", "."])
        .args(args)
        .args(files)
        .output()
        .expect("run badc")
        .status
        .success()
}

const OP1_DEF: &str = "DEFINITION MODULE Op1;
TYPE T;
PROCEDURE New(): T;
END Op1.
";

const OP1_MOD: &str = "IMPLEMENTATION MODULE Op1;
FROM Storage IMPORT ALLOCATE;
TYPE T = POINTER TO RECORD x: INTEGER END;
PROCEDURE New(): T;
VAR t: T;
BEGIN
  NEW(t); t^.x := 1; RETURN t
END New;
END Op1.
";

const REF_OP1_DEF: &str = "DEFINITION MODULE Op1;
FROM SYSTEM IMPORT ADDRESS;
TYPE T;
PROCEDURE TakeA(a: ADDRESS);
PROCEDURE TakeVarA(VAR a: ADDRESS);
END Op1.
";

const REF_OP2_DEF: &str = "DEFINITION MODULE Op2;
IMPORT Op1;
TYPE U;
PROCEDURE TakeT(t: Op1.T);
PROCEDURE TakeVarT(VAR t: Op1.T);
PROCEDURE TakeU(u: U);
PROCEDURE TakeVarU(VAR u: U);
END Op2.
";

/// The declarations of a client of Op1 and Op2, and of Op1's implementation
/// module, where `T` is `Op1.T`.
const REF_DECLS: &str = "TYPE P = POINTER TO INTEGER; PA = PROCEDURE (ADDRESS): ADDRESS;
  PP = PROCEDURE (P): P; PV = PROCEDURE (VAR ADDRESS); PA1 = PROCEDURE (ADDRESS);
  PT = PROCEDURE (T): T;
PROCEDURE HP(x: P): P; BEGIN RETURN x END HP;
PROCEDURE HT(x: T): T; BEGIN RETURN x END HT;
PROCEDURE HU(x: Op2.U): Op2.U; BEGIN RETURN x END HU;
PROCEDURE HA(x: ADDRESS): ADDRESS; BEGIN RETURN x END HA;
PROCEDURE HVP(VAR x: P); BEGIN END HVP;
PROCEDURE HC(x: CARDINAL); BEGIN END HC;
PROCEDURE TakeP(x: P); BEGIN END TakeP;
PROCEDURE TakeVarP(VAR x: P); BEGIN END TakeVarP;
PROCEDURE TakePA(f: PA); BEGIN END TakePA;
";

/// Each statement's verdict in a client of Op1 and Op2 and in Op1's
/// implementation module, which implements `T` by a pointer: `+` accepted,
/// `-` refused, under pim, iso, gm2-pim, and gm2-iso. The gm2 columns are
/// gm2's verdicts under -fpim and -fiso. A client's verdict holds whether it
/// is checked alone, with the implementations on the search path, or with
/// them in one run in either order.
const REFERENCES: &[(&str, &str, &str)] = &[
    ("a := t", "--++", "++++"),
    ("t := a", "--++", "++++"),
    ("u := t", "----", "--++"),
    ("t := u", "----", "--++"),
    ("p := t", "--++", "----"),
    ("t := p", "--++", "----"),
    ("IF t = a THEN END", "++++", "++++"),
    ("IF a # t THEN END", "++++", "++++"),
    ("IF t = u THEN END", "----", "--++"),
    ("IF t = p THEN END", "--++", "----"),
    ("IF t = NIL THEN END", "++++", "++++"),
    ("Op1.TakeA(t)", "--++", "++++"),
    ("Op2.TakeT(a)", "--++", "++++"),
    ("Op2.TakeU(t)", "----", "----"),
    ("Op2.TakeT(u)", "----", "----"),
    ("Op2.TakeT(p)", "----", "----"),
    ("TakeP(t)", "----", "----"),
    ("TakeP(a)", "++++", "++++"),
    ("Op1.TakeVarA(t)", "--++", "++++"),
    ("Op2.TakeVarT(a)", "--++", "++++"),
    ("Op2.TakeVarU(t)", "----", "----"),
    ("Op2.TakeVarT(u)", "----", "----"),
    ("Op2.TakeVarT(p)", "----", "----"),
    ("TakeVarP(t)", "----", "----"),
    ("TakeVarP(a)", "++++", "++++"),
    ("pa := HP", "--++", "--++"),
    ("pa := HT", "--++", "--++"),
    ("pa := HU", "--++", "--++"),
    ("pa := pp", "--++", "--++"),
    ("pp := HA", "--++", "--++"),
    ("pt := HA", "--++", "--++"),
    ("pt := HP", "----", "----"),
    ("pt := HU", "----", "----"),
    ("pv := HVP", "--++", "--++"),
    ("TakePA(HP)", "--++", "--++"),
    ("TakePA(HT)", "--++", "--++"),
    ("pa1 := HC", "+-+-", "+-+-"),
];

#[test]
fn opaque_address_and_pointer_types_relate_as_in_each_dialect() {
    let dir = TempDir::new("opaque-refs");
    for unit in ["client", "full", "impl"] {
        dir.write(&format!("{unit}/Op1.def"), REF_OP1_DEF);
        dir.write(&format!("{unit}/Op2.def"), REF_OP2_DEF);
    }
    dir.write(
        "full/Op1.mod",
        "IMPLEMENTATION MODULE Op1;\nFROM SYSTEM IMPORT ADDRESS;\n\
         TYPE T = POINTER TO RECORD x: INTEGER END;\n\
         PROCEDURE TakeA(a: ADDRESS); BEGIN END TakeA;\n\
         PROCEDURE TakeVarA(VAR a: ADDRESS); BEGIN END TakeVarA;\nEND Op1.\n",
    );
    dir.write(
        "full/Op2.mod",
        "IMPLEMENTATION MODULE Op2;\nIMPORT Op1;\nTYPE U = POINTER TO CHAR;\n\
         PROCEDURE TakeT(t: Op1.T); BEGIN END TakeT;\n\
         PROCEDURE TakeVarT(VAR t: Op1.T); BEGIN END TakeVarT;\n\
         PROCEDURE TakeU(u: U); BEGIN END TakeU;\n\
         PROCEDURE TakeVarU(VAR u: U); BEGIN END TakeVarU;\nEND Op2.\n",
    );
    let ways: [(&str, &[&str]); 5] = [
        ("client", &["Client.mod"]),
        ("full", &["Client.mod"]),
        ("full", &["Client.mod", "Op1.mod", "Op2.mod"]),
        ("full", &["Op1.mod", "Op2.mod", "Client.mod"]),
        ("impl", &["Op1.mod"]),
    ];
    let vars = "VAR t: T; u: Op2.U; a: ADDRESS; p: P; pa: PA; pp: PP; pv: PV; pa1: PA1; pt: PT;";
    let mut wrong = Vec::new();
    for &(stmt, client, imp) in REFERENCES {
        let client_mod = format!(
            "MODULE Client;\nFROM SYSTEM IMPORT ADDRESS;\nIMPORT Op1, Op2;\n\
             TYPE T = Op1.T;\n{REF_DECLS}{vars}\nBEGIN\n  a := NIL;\n  {stmt}\nEND Client.\n"
        );
        dir.write("full/Client.mod", &client_mod);
        dir.write("client/Client.mod", &client_mod);
        dir.write(
            "impl/Op1.mod",
            &format!(
                "IMPLEMENTATION MODULE Op1;\nFROM SYSTEM IMPORT ADDRESS;\nIMPORT Op2;\n\
                 TYPE T = POINTER TO RECORD x: INTEGER END;\n\
                 PROCEDURE TakeA(a: ADDRESS); BEGIN END TakeA;\n\
                 PROCEDURE TakeVarA(VAR a: ADDRESS); BEGIN END TakeVarA;\n{REF_DECLS}\
                 PROCEDURE Probe;\n{vars}\nBEGIN\n  a := NIL;\n  {}\nEND Probe;\nEND Op1.\n",
                stmt.replace("Op1.", "")
            ),
        );
        for (unit, files) in ways {
            let want = if unit == "impl" { imp } else { client };
            let got: String = DIALECTS
                .iter()
                .map(|d| {
                    if accepts(&dir.path.join(unit), d, &["-fsyntax-only"], files) {
                        '+'
                    } else {
                        '-'
                    }
                })
                .collect();
            if got != want {
                wrong.push(format!("{unit} {files:?} `{stmt}`: {got}, expected {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A client's verdict on each statement is the same whether the client is
/// compiled alone, checked with the implementation module on the search path,
/// or built with it in one run in either order: outside its implementation
/// module an opaque type is opaque, as PIM4 and ISO 10514-1 define opaque
/// export.
#[test]
fn an_opaque_type_is_opaque_outside_its_implementation_module() {
    let dir = TempDir::new("opaque-view");
    dir.write("Op1.def", OP1_DEF);
    dir.write("Op1.mod", OP1_MOD);
    let ways: [(&str, &[&str], &[&str]); 4] = [
        ("alone", &["-c", "-o", "c.o"], &["Client.mod"]),
        ("syntax", &["-fsyntax-only"], &["Client.mod"]),
        ("client first", &["-o", "c1"], &["Client.mod", "Op1.mod"]),
        (
            "implementation first",
            &["-o", "c2"],
            &["Op1.mod", "Client.mod"],
        ),
    ];
    for (stmt, ok) in [
        ("t := Op1.New(); IF t = NIL THEN HALT(1) END", true),
        ("t := Op1.New(); t^.x := 2", false),
        ("NEW(t)", false),
    ] {
        dir.write(
            "Client.mod",
            &format!(
                "MODULE Client;\nFROM Storage IMPORT ALLOCATE;\nIMPORT Op1;\n\
                 VAR t: Op1.T;\nBEGIN\n  {stmt}\nEND Client.\n"
            ),
        );
        for d in DIALECTS {
            for (way, args, files) in ways {
                assert_eq!(accepts(&dir.path, d, args, files), ok, "{stmt}: {d}, {way}");
            }
        }
    }
}

/// An implementation module implements an opaque type by a pointer type,
/// ADDRESS, or another module's opaque type, as GNU Modula-2 requires
/// without -fextended-opaque.
#[test]
fn an_opaque_type_is_implemented_by_a_pointer_or_address() {
    let dir = TempDir::new("opaque-impl");
    dir.write("Op1.def", "DEFINITION MODULE Op1;\nTYPE T;\nEND Op1.\n");
    dir.write("Op2.def", "DEFINITION MODULE Op2;\nTYPE U;\nEND Op2.\n");
    for (ty, ok) in [
        ("POINTER TO RECORD x: INTEGER END", true),
        ("ADDRESS", true),
        ("Op2.U", true),
        ("P", true),
        ("RECORD x, y: INTEGER END", false),
        ("CARDINAL", false),
        ("PROCEDURE (INTEGER)", false),
    ] {
        dir.write(
            "Op1.mod",
            &format!(
                "IMPLEMENTATION MODULE Op1;\nFROM SYSTEM IMPORT ADDRESS;\nIMPORT Op2;\n\
                 TYPE P = POINTER TO CHAR; T = {ty};\nEND Op1.\n"
            ),
        );
        for d in DIALECTS {
            assert_eq!(
                accepts(&dir.path, d, &["-c", "-o", "o.o"], &["Op1.mod"]),
                ok,
                "{ty}: {d}"
            );
        }
    }
}

#[test]
fn extended_opaque_uses_the_implementation_type_in_clients() {
    let dir = TempDir::new("extended-opaque");
    dir.write("Op1.def", OP1_DEF);
    dir.write(
        "Op1.mod",
        "IMPLEMENTATION MODULE Op1;
IMPORT Op2;
TYPE T = RECORD a, b, c: INTEGER END;
PROCEDURE New(): T;
VAR t: T;
BEGIN t.a := 5; t.b := 10; t.c := 20; RETURN t END New;
END Op1.",
    );
    dir.write(
        "Op2.def",
        "DEFINITION MODULE Op2;
TYPE U; Pair = RECORD left, right: U END;
PROCEDURE Bump(VAR u: U);
END Op2.",
    );
    dir.write(
        "Op2.mod",
        "IMPLEMENTATION MODULE Op2;
IMPORT Op1;
TYPE U = Op1.T;
PROCEDURE Bump(VAR u: U);
BEGIN INC(u.c) END Bump;
END Op2.",
    );
    dir.write(
        "Client.mod",
        "MODULE Client;
IMPORT Op1, Op2;
VAR t: Op1.T; u: Op2.U; p: Op2.Pair;
BEGIN
  t := Op1.New(); Op2.Bump(t); u := t;
  p.left := t; p.right := u;
  IF (SIZE(Op2.U) # 12) OR (SIZE(Op2.Pair) # 24)
    OR (p.left.a + p.right.b + p.left.c # 36) THEN HALT(1) END
END Client.",
    );
    for d in DIALECTS {
        for args in [
            &["-fsyntax-only"][..],
            &["-fextended-opaque", "-fno-extended-opaque", "-fsyntax-only"],
        ] {
            assert!(!accepts(&dir.path, d, args, &["Client.mod"]), "{d}");
        }
        for mode in ["--interp", "--jit"] {
            assert!(
                accepts(&dir.path, d, &["-fextended-opaque", mode], &["Client.mod"]),
                "{d} {mode}"
            );
        }
    }
    // Read imported type declarations during -c without emitting another
    // definition of either procedure in the client's object.
    for name in ["Op1", "Op2", "Client"] {
        assert!(
            accepts(
                &dir.path,
                "gm2-iso",
                &["-fextended-opaque", "-c", "-o", &format!("{name}.o")],
                &[&format!("{name}.mod")]
            ),
            "{name}"
        );
    }
    let exe = dir.path.join(if cfg!(windows) {
        "client.exe"
    } else {
        "client"
    });
    let link = Command::new(badc_bin())
        .current_dir(&dir.path)
        .args(["Client.o", "Op1.o", "Op2.o", "-o"])
        .arg(&exe)
        .output()
        .expect("link separately compiled program");
    assert!(
        link.status.success(),
        "{}",
        String::from_utf8_lossy(&link.stderr)
    );
    assert!(Command::new(exe).status().expect("run client").success());
}

#[test]
fn extended_opaque_needs_a_concrete_implementation() {
    let dir = TempDir::new("extended-opaque-missing");
    dir.write("Op1.def", "DEFINITION MODULE Op1; TYPE T; END Op1.");
    dir.write(
        "Client.mod",
        "MODULE Client; IMPORT Op1; VAR t: Op1.T; END Client.",
    );
    let args = &["-fextended-opaque", "-c", "-o", "client.o"];
    assert!(!accepts(&dir.path, "iso", args, &["Client.mod"]));
    dir.write("Op1.mod", "IMPLEMENTATION MODULE Op1; TYPE T = T; END Op1.");
    assert!(!accepts(&dir.path, "iso", args, &["Client.mod"]));
    dir.write(
        "Op1.mod",
        "IMPLEMENTATION MODULE Op1; TYPE T = CARDINAL; END Op1.",
    );
    assert!(accepts(&dir.path, "iso", args, &["Client.mod"]));
}

#[test]
fn extended_opaque_follows_aliases_but_keeps_distinct_types_apart() {
    let dir = TempDir::new("extended-opaque-alias");
    dir.write("Op1.def", OP1_DEF);
    dir.write("Op1.mod", OP1_MOD);
    dir.write("Op2.def", "DEFINITION MODULE Op2; TYPE U; END Op2.");
    dir.write(
        "Client.mod",
        "MODULE Client;
IMPORT Op1, Op2;
VAR t: Op1.T; u: Op2.U;
PROCEDURE Take(x: Op1.T); BEGIN END Take;
BEGIN t := u; Take(u); IF u # t THEN HALT(1) END END Client.",
    );
    for (ty, ok) in [("Op1.T", true), ("POINTER TO INTEGER", false)] {
        dir.write(
            "Op2.mod",
            &format!("IMPLEMENTATION MODULE Op2; IMPORT Op1; TYPE U = {ty}; END Op2."),
        );
        for d in DIALECTS {
            assert!(!accepts(&dir.path, d, &["-fsyntax-only"], &["Client.mod"]));
            assert_eq!(
                accepts(
                    &dir.path,
                    d,
                    &["-fextended-opaque", "-fsyntax-only"],
                    &["Client.mod"]
                ),
                ok,
                "{d} {ty}"
            );
        }
    }
}

/// The bundled ISO library's opaque types are opaque to a client, which may
/// compare them with `NIL`; an invalid channel is `NIL` and an allocated one
/// is not.
#[test]
fn bundled_opaque_types_compare_with_nil() {
    let dir = TempDir::new("opaque-iso");
    let src = dir.write(
        "Ids.mod",
        "MODULE Ids;
IMPORT EXCEPTIONS, IOChan, IOLink, StdChans, STextIO;
VAR s: EXCEPTIONS.ExceptionSource; d: IOLink.DeviceId; c: IOChan.ChanId;
PROCEDURE F(b: BOOLEAN);
BEGIN
  IF b THEN STextIO.WriteString('T') ELSE STextIO.WriteString('F') END
END F;
BEGIN
  EXCEPTIONS.AllocateSource(s); IOLink.AllocateDeviceId(d); IOLink.MakeChan(d, c);
  F(IOChan.InvalidChan() = NIL); F(StdChans.StdOutChan() = NIL);
  F(s = NIL); F(d = NIL); F(c = NIL); F(IOLink.IsDevice(c, d));
  STextIO.WriteLn
END Ids.
",
    );
    for d in DIALECTS {
        let exe = dir.path.join(format!("ids-{d}"));
        let out = Command::new(badc_bin())
            .arg(format!("--m2-dialect={d}"))
            .arg(&src)
            .arg("-o")
            .arg(&exe)
            .output()
            .expect("run badc");
        assert!(
            out.status.success(),
            "{d}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&exe).output().expect("run program");
        assert_eq!(stdout_text(&run), "TFFFFT\n", "{d}");
    }
}
