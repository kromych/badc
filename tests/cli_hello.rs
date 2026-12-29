//! The programs in the root of the repository: the same one in each language.

use std::process::{Command, Output};

mod common;
use common::TempDir;

/// The program of each language that this build has, and its greeting.
fn programs() -> Vec<(&'static str, &'static str)> {
    let mut all = vec![("hello.c", "Hello 123\n")];
    let mut add = |has_language: bool, name| {
        if has_language {
            all.push((name, "Hello, 123\n"));
        }
    };
    add(cfg!(feature = "modula2"), "hello.mod");
    add(cfg!(feature = "hare"), "hello.ha");
    add(cfg!(feature = "c3"), "hello.c3");
    add(cfg!(feature = "zig"), "hello.zig");
    add(cfg!(feature = "fortran"), "hello.f90");
    add(cfg!(feature = "rust"), "hello.rs");
    all
}

fn badc(args: &[&str], program: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_badc"));
    command.current_dir(env!("CARGO_MANIFEST_DIR"));
    command
        .env_remove("BADC_MAX_GPR")
        .env_remove("BADC_MAX_FPR");
    command.args(args).arg(program);
    command
}

/// What the program has printed. Zig's `std.debug.print` writes to the standard error.
fn text(out: &Output) -> String {
    let both = [&out.stdout[..], &out.stderr[..]].concat();
    String::from_utf8_lossy(&both).replace("\r\n", "\n")
}

#[test]
fn the_program_of_each_language_greets_in_every_way_to_run_it() {
    let dir = TempDir::new("badc-cli-hello");
    let exe = dir.join(format!("hello{}", std::env::consts::EXE_SUFFIX));
    for (program, greeting) in programs() {
        for level in ["-O0", "-O"] {
            let built = badc(&[level], program)
                .arg("-o")
                .arg(&exe)
                .output()
                .unwrap();
            assert!(
                built.status.success(),
                "{program} {level}: {}",
                text(&built)
            );
            let out = Command::new(&exe).output().unwrap();
            assert_eq!(text(&out), greeting, "{program} {level}");
            std::fs::remove_file(&exe).unwrap();
        }
        for way in ["--jit", "--interp"] {
            let out = badc(&[way], program).output().unwrap();
            assert_eq!(text(&out), greeting, "{program} {way}");
        }
    }
}

/// A listing is for people: the tables of a program are not printed in one line.
#[test]
fn no_line_of_a_listing_is_long() {
    let dir = TempDir::new("badc-cli-hello-listing");
    let list = dir.join("hello.s");
    for (program, _) in programs() {
        let built = badc(&["-S"], program)
            .arg("-o")
            .arg(&list)
            .output()
            .unwrap();
        assert!(built.status.success(), "{program}: {}", text(&built));
        let longest = std::fs::read_to_string(&list).unwrap();
        let longest = longest.lines().max_by_key(|line| line.len()).unwrap();
        assert!(longest.len() < 400, "{program}: {:.200}", longest);
    }
}
