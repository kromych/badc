//! Opaque types: what a client sees, what may implement one, and how they
//! relate to ADDRESS and pointer types.

use super::{TempDir, badc_bin};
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
/// gm2's verdicts under -fpim and -fiso.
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
    // TODO(#3271): gm2 -fpim takes a CARDINAL formal for an ADDRESS one.
    ("pa1 := HC", "----", "----"),
];

#[test]
fn opaque_address_and_pointer_types_relate_as_in_each_dialect() {
    let dir = TempDir::new("opaque-refs");
    for unit in ["client", "impl"] {
        dir.write(&format!("{unit}/Op1.def"), REF_OP1_DEF);
        dir.write(&format!("{unit}/Op2.def"), REF_OP2_DEF);
    }
    let vars = "VAR t: T; u: Op2.U; a: ADDRESS; p: P; pa: PA; pp: PP; pv: PV; pa1: PA1; pt: PT;";
    let mut wrong = Vec::new();
    for &(stmt, client, imp) in REFERENCES {
        dir.write(
            "client/Client.mod",
            &format!(
                "MODULE Client;\nFROM SYSTEM IMPORT ADDRESS;\nIMPORT Op1, Op2;\n\
                 TYPE T = Op1.T;\n{REF_DECLS}{vars}\nBEGIN\n  a := NIL;\n  {stmt}\nEND Client.\n"
            ),
        );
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
        for (unit, file, want) in [("client", "Client.mod", client), ("impl", "Op1.mod", imp)] {
            let got: String = DIALECTS
                .iter()
                .map(|d| {
                    if accepts(&dir.path.join(unit), d, &["-fsyntax-only"], &[file]) {
                        '+'
                    } else {
                        '-'
                    }
                })
                .collect();
            if got != want {
                wrong.push(format!("{unit} `{stmt}`: {got}, expected {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
