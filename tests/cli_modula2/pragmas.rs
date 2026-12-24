//! A pragma badc does not implement: an error naming it in the gm2
//! dialects, as gm2 16.2.1 gives in every place it was probed, a warning
//! naming it in the ISO and PIM dialects, and nothing in a skipped group or
//! for the pragmas badc evaluates or reads.

use std::process::Command;

use super::{TempDir, badc_bin};

fn check(dir: &TempDir, src: &str, flags: &[&str]) -> (bool, String) {
    let file = dir.write("M.mod", src);
    let out = Command::new(badc_bin())
        .arg("-fsyntax-only")
        .args(flags)
        .arg(&file)
        .output()
        .expect("run");
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    (out.status.success(), err)
}

/// The places gm2 was probed in, as the text before and after the pragma:
/// between declarations, after a statement, after a procedure heading,
/// after a formal parameter's type, after a field's type, after a type, and
/// as a record's default.
const PLACES: [(&str, &str); 7] = [
    (
        "MODULE M;\n",
        "\nVAR x: INTEGER;\nBEGIN\n  x := 1\nEND M.\n",
    ),
    (
        "MODULE M;\nVAR x: INTEGER;\nBEGIN\n  x := 1; ",
        "\n  x := 2\nEND M.\n",
    ),
    (
        "MODULE M;\nPROCEDURE P ",
        " ;\nEND P;\nBEGIN\n  P\nEND M.\n",
    ),
    (
        "MODULE M;\nPROCEDURE P (x: INTEGER ",
        ");\nEND P;\nBEGIN\n  P (1)\nEND M.\n",
    ),
    (
        "MODULE M;\nTYPE R = RECORD a: CHAR ",
        " ; b: CHAR END;\nVAR r: R;\nBEGIN\n  r.a := \"x\"\nEND M.\n",
    ),
    (
        "MODULE M;\nTYPE T = INTEGER ",
        ";\nVAR t: T;\nBEGIN\n  t := 1\nEND M.\n",
    ),
    (
        "MODULE M;\nTYPE R = RECORD ",
        " a: CHAR END;\nVAR r: R;\nBEGIN\n  r.a := \"x\"\nEND M.\n",
    ),
];

const UNKNOWN: &str = "<* nosuch (4) *>";

/// In the ISO and PIM dialects an unknown pragma in each place is named in
/// a warning that `-Werror` makes an error and `-Wno-unknown-pragmas`
/// silences.
#[test]
fn an_unknown_pragma_warns_by_name() {
    let dir = TempDir::new("unknown-pragma");
    for (before, after) in PLACES {
        let src = format!("{before}{UNKNOWN}{after}");
        for d in ["--m2-dialect=iso", "--m2-dialect=pim"] {
            let (ok, err) = check(&dir, &src, &[d]);
            assert!(ok, "{d} {src}: {err}");
            let want = "warning: unknown pragma 'nosuch' ignored";
            assert!(err.contains(want), "{d} {src}: {err}");
            assert!(err.contains("[-Wunknown-pragmas]"), "{d} {src}: {err}");
            let (ok, err) = check(&dir, &src, &[d, "-Werror"]);
            assert!(!ok, "{d} {src}: {err}");
            let (ok, err) = check(&dir, &src, &[d, "-Wno-unknown-pragmas"]);
            assert!(ok && err.is_empty(), "{d} {src}: {err}");
        }
    }
}

/// gm2 16.2.1 refuses a pragma it does not define in each place, so the gm2
/// dialects refuse it, and no warning option relaxes that.
#[test]
fn the_gm2_dialects_refuse_an_unknown_pragma() {
    let dir = TempDir::new("unknown-pragma-gm2");
    for (before, after) in PLACES {
        let src = format!("{before}{UNKNOWN}{after}");
        for d in ["--m2-dialect=gm2-pim", "--m2-dialect=gm2-iso"] {
            for flags in [&[d][..], &[d, "-Wno-unknown-pragmas"][..]] {
                let (ok, err) = check(&dir, &src, flags);
                assert!(!ok, "{flags:?} {src}: {err}");
                let want = "error: unknown pragma 'nosuch'";
                assert!(err.contains(want), "{flags:?} {src}: {err}");
            }
        }
    }
}

/// An unknown pragma in a skipped conditional group draws nothing in any
/// place or dialect, and neither do the pragmas badc evaluates, `LINK`, and
/// gm2's `noreturn` and `unused`.
#[test]
fn skipped_and_known_pragmas_draw_nothing() {
    let dir = TempDir::new("known-pragmas");
    let skipped = format!("<* IF FALSE THEN *> {UNKNOWN} <* END *>");
    let known = "\
MODULE M;
<* DEFINE DEBUG := FALSE *> <* SET TRACE *>
<* +CHECKS *> <* -CHECKS *> <* ALIGN = 8 *> <* WIDTH := 4 *> <* *>
<* IF DEBUG THEN *> <* nosuch *> <* ELSIF TRACE THEN *> <* ELSE *> <* END *>
<* LINK \"m\" *>
PROCEDURE Stop <* noreturn *> ;
BEGIN
  HALT
END Stop;
PROCEDURE Spare (x: INTEGER <* unused *>);
END Spare;
BEGIN
END M.
";
    let sources = PLACES
        .iter()
        .map(|(before, after)| format!("{before}{skipped}{after}"));
    for src in sources.chain([String::from(known)]) {
        for d in ["iso", "pim", "gm2-pim", "gm2-iso"] {
            let flag = format!("--m2-dialect={d}");
            let (ok, err) = check(&dir, &src, &[flag.as_str()]);
            assert!(ok && err.is_empty(), "{d} {src}: {err}");
        }
    }
}

/// gm2 names are case-sensitive, and each item of a field's list is
/// checked: `BYTEALIGNMENT` and the `nosuch` after `unused` are unknown.
#[test]
fn a_capitalized_name_and_an_unknown_list_item_are_unknown() {
    let dir = TempDir::new("unknown-pragma-names");
    for (pragma, name) in [
        ("<* BYTEALIGNMENT (8) *>", "BYTEALIGNMENT"),
        ("<* unused, nosuch *>", "nosuch"),
    ] {
        let src = format!("MODULE M;\nTYPE R = RECORD a: CHAR {pragma} ; b: CHAR END;\nEND M.\n");
        let (ok, err) = check(&dir, &src, &["--m2-dialect=iso"]);
        let want = format!("warning: unknown pragma '{name}' ignored");
        assert!(ok && err.contains(&want), "{src}: {err}");
        let (ok, err) = check(&dir, &src, &["--m2-dialect=gm2-pim"]);
        let want = format!("error: unknown pragma '{name}'");
        assert!(!ok && err.contains(&want), "{src}: {err}");
    }
}
