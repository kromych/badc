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

/// The alignments gm2 refuses, and the packing of `<* bytealignment (0) *>`,
/// which badc does not implement, are refused with the reason; the pragma
/// where no declaration admits it is a syntax error.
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
            "TYPE R = RECORD <* bytealignment (0) *> c: CHAR END;",
            "bit by bit",
        ),
        ("TYPE S = [0..63] <* bytealignment (0) *>;", "bit by bit"),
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
