//! The driver's diagnostics as they reach stderr.

use std::process::Command;

mod common;
use common::TempDir;

/// `-fdiagnostics-color=always` colors a diagnostic and `never` does not,
/// on each path that reports one: a compile, `-E`, and the interpreter.
#[test]
fn every_path_honors_the_diagnostics_color_choice() {
    let dir = TempDir::new("badc-diag-color");
    std::fs::write(
        dir.join("e.c"),
        "#error boom\nint main(void) { return 0; }\n",
    )
    .unwrap();
    for mode in [&["-c", "-o", "e.o"][..], &["-E"], &["--interp"]] {
        for (choice, colored) in [("always", true), ("never", false)] {
            let out = Command::new(env!("CARGO_BIN_EXE_badc"))
                .arg(format!("-fdiagnostics-color={choice}"))
                .args(mode)
                .arg("e.c")
                .current_dir(&dir)
                .output()
                .expect("badc");
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(stderr.contains("boom"), "{mode:?}: {stderr}");
            let has_color = stderr.contains("\u{1b}[");
            assert_eq!(has_color, colored, "{mode:?} {choice}: {stderr}");
        }
    }
}

#[test]
fn a_literal_ends_before_an_unspliced_newline() {
    let dir = TempDir::new("badc-unclosed-literal");
    let check = |source: &str| {
        std::fs::write(dir.join("literal.c"), source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_badc"))
            .current_dir(&dir)
            .args(["-std=c17", "-fsyntax-only", "literal.c"])
            .output()
            .unwrap()
    };
    for prefix in ["", "L", "u", "U", "u8"] {
        for quote in ['"', '\''] {
            if quote == '\'' && prefix == "u8" {
                continue;
            }
            for tail in [format!("\nb{quote}; }}"), String::new()] {
                let out = check(&format!("void f(void) {{\n(void){prefix}{quote}a{tail}"));
                let err = String::from_utf8_lossy(&out.stderr);
                assert!(
                    !out.status.success()
                        && err.contains("literal.c:2:")
                        && err.contains("missing terminating"),
                    "{prefix}{quote}: {err}"
                );
            }
        }
    }
    let out = check("void f(void) { (void)\"a\\\nb\"\n\"c\"; (void)'\\n'; }\n");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn unnamed_parameters_are_standard_from_c23() {
    let dir = TempDir::new("badc-unnamed-param");
    std::fs::write(
        dir.join("param.c"),
        "static int f(int, int b) { return b; }\nint main(void) { return f(1, 7) - 7; }\n",
    )
    .unwrap();
    for (flags, ok, warn) in [
        (&["-std=c23", "-Werror"][..], true, false),
        (&["-std=c17"][..], true, true),
        (&["-std=c17", "-Werror=c23-extensions"][..], false, true),
        (&["-std=c17", "-Wno-c23-extensions"][..], true, false),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_badc"))
            .current_dir(&dir)
            .args(flags)
            .args(["--interp", "param.c"])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), ok, "{flags:?}: {err}");
        assert_eq!(err.contains("B2025"), warn, "{flags:?}: {err}");
    }
}
