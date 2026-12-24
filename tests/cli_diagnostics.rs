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
