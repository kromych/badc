//! Enumeration, CHAR, and BOOLEAN values where a whole number is expected.

use super::{TempDir, badc_bin, stdout_text};
use std::process::Command;

const DIALECTS: [&str; 4] = ["pim", "iso", "gm2-pim", "gm2-iso"];

/// A declaration, statements, the value printed, and what each of pim, iso,
/// gm2-pim, and gm2-iso prints, `-` for a refusal. The gm2 columns are gm2's
/// output under -fpim and -fiso.
const ROWS: &[(&str, &str, &str, [&str; 4])] = &[
    (
        "",
        "j := 0; INC(j, one); DEC(j, two); INC(j, one); INC(j, one)",
        "j",
        G1,
    ),
    ("", "i := 0; z := two; INC(i, z)", "i", G2),
    ("", "c := 0; INC(c, two)", "VAL(INTEGER, c)", G2),
    ("", "i := 0; INC(i, 'A')", "i", ["-", "-", "65", "65"]),
    ("", "i := 0; INC(i, TRUE)", "i", G1),
    ("", "z := zero; y := two; INC(z, y)", "ORD(z)", G2),
    (
        "",
        "ch := 'A'; INC(ch, 'A')",
        "ORD(ch)",
        ["-", "-", "130", "130"],
    ),
    ("", "i := 0; INC(i, 1.0)", "i", NONE),
    ("", "i := i + one", "i", ["-", "-", "11", "11"]),
    ("", "i := i + z", "i", ["-", "-", "12", "12"]),
    ("", "i := z + 1", "i", ["-", "-", "3", "3"]),
    ("", "i := 10 + z", "i", ["-", "-", "12", "12"]),
    ("", "i := i - z", "i", ["-", "-", "8", "8"]),
    ("", "i := i * z", "i", ["-", "-", "20", "20"]),
    ("", "i := i DIV z", "i", ["-", "-", "5", "5"]),
    ("", "i := i MOD z", "i", ["-", "-", "0", "0"]),
    ("", "c := z + 1", "VAL(INTEGER, c)", ["-", "-", "3", "3"]),
    ("CONST K = one + 1;", "i := K", "i", G2),
    ("", "b := i < z", "ORD(b)", ["-", "-", "0", "0"]),
    ("", "b := z < i", "ORD(b)", G1),
    ("", "b := i = z", "ORD(b)", ["-", "-", "0", "0"]),
    ("", "b := z # i", "ORD(b)", G1),
    ("", "b := i >= two", "ORD(b)", G1),
    ("", "i := one", "i", NONE),
    ("", "c := c + z", "VAL(INTEGER, c)", NONE),
    ("", "l := l + z", "VAL(INTEGER, l)", NONE),
    ("", "r := r + z", "TRUNC(r)", NONE),
    ("", "i := i + 'A'", "i", NONE),
    ("", "i := i + TRUE", "i", NONE),
];
const G1: [&str; 4] = ["-", "-", "1", "1"];
const G2: [&str; 4] = ["-", "-", "2", "2"];
const NONE: [&str; 4] = ["-", "-", "-", "-"];

#[test]
fn ordinal_values_as_whole_numbers_in_each_dialect() {
    let dir = TempDir::new("ordinal-operands");
    let mut wrong = Vec::new();
    for (n, &(decl, stmts, value, want)) in ROWS.iter().enumerate() {
        let src = dir.write(
            &format!("O{n}.mod"),
            &format!(
                "MODULE O{n};\nFROM SYSTEM IMPORT INTEGER8;\nIMPORT STextIO, SWholeIO;\n\
                 TYPE E = (zero, one, two);\n{decl}\n\
                 VAR i: INTEGER; c: CARDINAL; l: LONGINT; j: INTEGER8; z, y: E; b: BOOLEAN;\n\
                 r: REAL; ch: CHAR;\nBEGIN\n  i := 10; c := 10; l := 10; z := two; r := 10.0;\n  \
                 {stmts};\n  SWholeIO.WriteInt({value}, 0); STextIO.WriteLn\nEND O{n}.\n"
            ),
        );
        for (d, want) in DIALECTS.iter().zip(want) {
            let out = Command::new(badc_bin())
                .arg(format!("--m2-dialect={d}"))
                .arg("--jit")
                .arg(&src)
                .output()
                .expect("run badc");
            let got = if out.status.success() {
                stdout_text(&out).trim_end().to_string()
            } else {
                String::from("-")
            };
            if got != want {
                wrong.push(format!("{d} `{stmts}`: {got}, expected {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn gm2_set_shift_counts_warn_beyond_the_set_width() {
    let dir = TempDir::new("set-shift-range");
    let src = dir.write(
        "Shifts.mod",
        "MODULE Shifts;
         FROM SYSTEM IMPORT SHIFT, ROTATE;
         CONST tooFar = 2 + 2;
         TYPE T = SET OF [5..7];
         VAR s: T; n: INTEGER;
         BEGIN
           s := SHIFT(s, 3); s := ROTATE(s, -3); s := SHIFT(s, n);
           s := SHIFT(s, tooFar); s := SHIFT(s, -4);
           s := ROTATE(s, tooFar); s := ROTATE(s, -4)
         END Shifts.",
    );
    for dialect in DIALECTS {
        let run = |flags: &[&str]| {
            Command::new(badc_bin())
                .arg(format!("--m2-dialect={dialect}"))
                .arg("-fsyntax-only")
                .args(flags)
                .arg(&src)
                .output()
                .expect("run badc")
        };
        let out = run(&[]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{dialect} {err}");
        let gm2 = dialect.starts_with("gm2-");
        assert_eq!(
            err.matches("[-Wrange-exception]").count(),
            if gm2 { 4 } else { 0 },
            "{dialect} {err}"
        );
        assert_eq!(run(&["-Werror"]).status.success(), !gm2);
        assert!(run(&["-Werror", "-Wno-range-exception"]).status.success());
    }
}
