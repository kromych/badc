//! gm2's `<* bytealignment (n) *>` on a type, a field, a record's default
//! and a variable: the sizes, offsets and alignments gm2 16.2.1 gives them,
//! and the forms badc refuses.

use std::process::Command;

use super::{TempDir, badc_bin, stdout_text};

/// `byte_alignment/Align.mod`, which `gen.py` writes, prints each aligned
/// object's record size, offset and alignment for every power of two up to
/// 1024; `Align.out` is gm2 16.2.1's output on x86-64 Linux.
#[test]
fn byte_alignment_lays_out_as_gm2_does() {
    let dir = TempDir::new("byte-alignment");
    let files = [
        dir.write("lay.def", include_str!("byte_alignment/lay.def")),
        dir.write("Align.mod", include_str!("byte_alignment/Align.mod")),
        dir.write("lay.c", include_str!("byte_alignment/lay.c")),
    ];
    let want = include_str!("byte_alignment/Align.out").replace("\r\n", "\n");
    let exe = dir
        .path
        .join(if cfg!(windows) { "align.exe" } else { "align" });
    let seen = |out: &std::process::Output| (out.status.code(), stdout_text(out));
    for dialect in ["pim", "iso", "gm2-pim", "gm2-iso"] {
        let d = format!("--m2-dialect={dialect}");
        for opt in ["-O0", "-O"] {
            let build = Command::new(badc_bin())
                .args([d.as_str(), opt])
                .args(&files)
                .arg("-o")
                .arg(&exe)
                .output()
                .expect("build");
            let err = String::from_utf8_lossy(&build.stderr);
            assert!(build.status.success(), "{dialect} {opt}: {err}");
            let out = Command::new(&exe).output().expect("run");
            assert_eq!(seen(&out), (Some(0), want.clone()), "{dialect} {opt}");
        }
        for mode in ["--jit", "--interp"] {
            let out = Command::new(badc_bin())
                .args([d.as_str(), mode])
                .args(&files)
                .output()
                .expect("run in process");
            assert_eq!(seen(&out), (Some(0), want.clone()), "{dialect} {mode}");
        }
    }
}

/// gm2's comma list of a field's pragmas: the first `bytealignment (n)`
/// applies and `unused` changes no layout. `Lists.out` is gm2 16.2.1's
/// output on x86-64 Linux.
#[test]
fn byte_alignment_lists_lay_out_as_gm2_does() {
    let dir = TempDir::new("byte-alignment-lists");
    let files = [
        dir.write("lay.def", include_str!("byte_alignment/lay.def")),
        dir.write("Lists.mod", include_str!("byte_alignment/Lists.mod")),
        dir.write("lay.c", include_str!("byte_alignment/lay.c")),
    ];
    let want = include_str!("byte_alignment/Lists.out").replace("\r\n", "\n");
    for dialect in ["pim", "iso", "gm2-pim", "gm2-iso"] {
        let d = format!("--m2-dialect={dialect}");
        for mode in ["--jit", "--interp"] {
            let out = Command::new(badc_bin())
                .args([d.as_str(), mode])
                .args(&files)
                .output()
                .expect("run in process");
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(stdout_text(&out), want, "{dialect} {mode}: {err}");
            assert!(out.status.success(), "{dialect} {mode}: {err}");
        }
    }
}

/// Record-level zero packs bits. On an individual field gm2 16.2.1
/// leaves natural alignment and still permits ADR.
#[test]
fn packed_ordinals_preserve_neighbors_and_evaluate_the_base_once() {
    let dir = TempDir::new("packed-ordinals");
    let file = dir.write(
        "Bits.mod",
        "MODULE Bits;
FROM SYSTEM IMPORT ADR, ADDRESS;
TYPE
  Colour = (white, black);
  Six = [0..63] <* bytealignment(0) *>;
  Byte = RECORD <* bytealignment(0) *> b: BOOLEAN; c: Colour; n: Six END;
  Wide = RECORD <* bytealignment(0) *>
    b: BOOLEAN; c: Colour; delta: [-8..7]; n: [0..1023]; last: BOOLEAN
  END;
  Raw = ARRAY [0..2] OF CHAR;
  Natural = RECORD a, b: BOOLEAN <* bytealignment(0) *> END;
VAR
  small: Byte; arr: ARRAY [0..1] OF Wide; raw: POINTER TO Raw;
  calls: INTEGER; s: Six; a: ADDRESS; natural: Natural;
PROCEDURE Index(): INTEGER;
BEGIN INC(calls); RETURN 0 END Index;
PROCEDURE Check(n: Six);
BEGIN IF n # s THEN HALT(1) END END Check;
PROCEDURE Identity(w: Wide): Wide;
BEGIN RETURN w END Identity;
BEGIN
  IF (SIZE(Byte) # 1) OR (SIZE(Six) # 1) OR (SIZE(Wide) # 3) THEN HALT(2) END;
  a := ADR(natural.b);
  IF (SIZE(Natural) # 2) OR (a = ADR(natural.a)) THEN HALT(3) END;
  small.b := TRUE; small.c := black;
  FOR s := MIN(Six) TO MAX(Six) DO small.n := s; Check(small.n) END;
  IF NOT small.b OR (small.c # black) THEN HALT(4) END;
  WITH arr[0] DO
    b := TRUE; c := black; delta := -3; INC(delta); n := 514; last := TRUE
  END;
  calls := 0; DEC(arr[Index()].n);
  arr[1] := Identity(arr[0]);
  IF (calls # 1) OR (arr[1].n # 513) OR (arr[1].delta # -2)
    OR NOT arr[1].last THEN HALT(5) END;
  raw := ADR(arr[0]);
  IF (ORD(raw^[0]) # 123) OR (ORD(raw^[1]) # 128) THEN HALT(6) END
END Bits.",
    );
    for dialect in ["pim", "iso", "gm2-pim", "gm2-iso"] {
        for mode in ["--interp", "--jit"] {
            for opt in ["-O0", "-O"] {
                let out = Command::new(badc_bin())
                    .args([&format!("--m2-dialect={dialect}"), mode, opt])
                    .arg(&file)
                    .output()
                    .expect("run");
                assert_eq!(
                    out.status.code(),
                    Some(0),
                    "{dialect} {mode} {opt}: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
    }
}

#[test]
fn packed_constant_and_runtime_constructors_agree() {
    let dir = TempDir::new("packed-ctor");
    let file = dir.write(
        "Ctor.mod",
        "MODULE Ctor;
TYPE R = RECORD <* bytealignment(0) *> a: BOOLEAN; n: [-9..8]; b: BOOLEAN END;
CONST value = R{TRUE, -9, TRUE};
VAR x, y: R; i: INTEGER;
BEGIN
  i := -9; x := value; y := R{TRUE, i, TRUE};
  IF NOT x.a OR NOT x.b OR (x.n # -9) OR NOT y.a OR NOT y.b OR (y.n # x.n)
    THEN HALT(1) END
END Ctor.",
    );
    for mode in ["--interp", "--jit"] {
        let out = Command::new(badc_bin())
            .args([mode, "-O"])
            .arg(&file)
            .output()
            .expect("run");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{mode}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn bit_packed_fields_have_no_address() {
    let dir = TempDir::new("packed-address");
    for stmt in ["a := ADR(r.b)", "Take(r.b)", "WITH r DO Take(b) END"] {
        let file = dir.write(
            "Bad.mod",
            &format!(
                "MODULE Bad;
FROM SYSTEM IMPORT ADDRESS, ADR;
TYPE R = RECORD <* bytealignment(0) *> b: BOOLEAN END;
VAR r: R; a: ADDRESS;
PROCEDURE Take(VAR b: BOOLEAN); BEGIN END Take;
BEGIN {stmt} END Bad."
            ),
        );
        let out = Command::new(badc_bin())
            .arg("-fsyntax-only")
            .arg(&file)
            .output()
            .expect("run");
        let message = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && message.contains("bit-packed field"),
            "{stmt}: {message}"
        );
    }
}

/// Invalid alignments and pragmas where no declaration admits them.
#[test]
fn byte_alignment_refusals() {
    let dir = TempDir::new("byte-alignment-refusals");
    let cases = [
        (
            "TYPE R = RECORD c: CHAR <* bytealignment (3) *> END;",
            "not a power of 2",
        ),
        ("VAR v: CHAR <* bytealignment (16384) *>;", "exceeds 8192"),
        (
            "VAR v: CHAR <* bytealignment ('x') *>;",
            "not a whole-number constant",
        ),
        (
            "TYPE R = RECORD <* bytealignment (0) *> f: REAL END;",
            "must have ordinal type",
        ),
        (
            "TYPE T = INTEGER <* bytealignment (8) *>; A = ARRAY [0..1] OF T;",
            "alignment of array elements is greater than element size",
        ),
        (
            "PROCEDURE P(x: CHAR <* bytealignment (8) *>); END P;",
            "only pragma 'unused' is allowed here, found 'bytealignment'",
        ),
        (
            "TYPE R = RECORD a: CHAR <* bytealignment (8), *> END;",
            "expected identifier, found '*>'",
        ),
        (
            "TYPE R = RECORD a: CHAR <* unused, bytealignment *> END;",
            "expecting an expression with the pragma 'bytealignment'",
        ),
        (
            "TYPE R = RECORD a: CHAR <* bytealignment (8), unused (3) *> END;",
            "not expecting pragma 'unused' to contain an expression",
        ),
        (
            "TYPE R = RECORD a: CHAR <* bytealignment (8), nosuch *> END;",
            "unknown pragma 'nosuch'",
        ),
        (
            "TYPE R = RECORD a: CHAR <* bytealignment (8) unused *> END;",
            "expected '*>'",
        ),
        (
            "TYPE R = RECORD <* bytealignment (8), unused *> a: CHAR END;",
            "expected '*>'",
        ),
        (
            "TYPE T = CHAR <* bytealignment (8), unused *>;",
            "expected '*>'",
        ),
        (
            "VAR v: CHAR <* unused, bytealignment (8) *>;",
            "expecting bytealignment identifier, rather than unused",
        ),
    ];
    for (decls, want) in cases {
        let src = format!("MODULE M;\n{decls}\nBEGIN\nEND M.\n");
        let file = dir.write("M.mod", &src);
        let out = Command::new(badc_bin())
            .args(["--m2-dialect=gm2-pim", "-fsyntax-only"])
            .arg(&file)
            .output()
            .expect("run");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(want),
            "{decls}: {err}"
        );
    }
}
