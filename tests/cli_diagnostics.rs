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

/// A parameter without a name is a symbol that no name finds. The functions after its function
/// declare new names in every scope, which the standards before C23 accept with a warning.
#[test]
fn names_that_are_new_after_an_unnamed_parameter_are_declared() {
    let dir = TempDir::new("badc-after-unnamed-param");
    let src = "typedef struct { long long first, second; } pair;\n\
        static int one(int, int named) { return named; }\n\
        static int sum(int left, int right) {\n\
          int total = left + right, step;\n\
          { int inner = total; for (step = 0; step < 3; step++) { int twice = 2 * step; inner += twice; }\n\
            total = inner; }\n\
          return total;\n\
        }\n\
        static long long none(pair, double, const char *) { enum { constant = 4 }; return constant; }\n\
        static pair both(long long begin, pair) { pair result; result.first = begin; result.second = begin + 1; return result; }\n\
        int object = 5;\n\
        static int largest(const int *items, unsigned length) {\n\
          static int calls;\n\
          unsigned at;\n\
          int most = 0;\n\
          for (at = 0; at < length; at++) { int item = items[at]; if (item > most) { int old = most; most = item + 0 * old; } }\n\
          calls++;\n\
          return most + calls;\n\
        }\n\
        int main(void) {\n\
          int numbers[] = { 3, 9, 4 };\n\
          pair given = { 1, 2 }, returned;\n\
          returned = both(6, given);\n\
          { int first = one(0, 7) - 7, second = sum(1, 2) - 9; if (first || second) return 1; }\n\
          if (none(given, 1.5, \"text\") != 4 || returned.first != 6 || returned.second != 7) return 2;\n\
          return largest(numbers, 3) != 10 || largest(numbers, 1) != 5 || object != 5 ? 3 : 0;\n\
        }\n";
    std::fs::write(dir.join("after.c"), src).unwrap();
    let run = |flags: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_badc"))
            .current_dir(&dir)
            .args(flags)
            .arg("after.c")
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{flags:?}: {:?} {err}", out.status);
        err.matches("omitting the parameter name").count()
    };
    let before = "c89 c90 gnu89 gnu90 c99 gnu99 c11 gnu11 c17 gnu17".split(' ');
    let since = "c23 gnu23".split(' ');
    for (std, warnings) in before.map(|s| (s, 3)).chain(since.map(|s| (s, 0))) {
        let std = format!("-std={std}");
        assert_eq!(run(&[&std, "--interp"]), warnings, "{std}");
    }
    assert_eq!(run(&["--interp"]), 3);
    assert_eq!(run(&["-O", "--jit"]), 3);
}

#[test]
fn uninitialized_reads_use_the_source_site_and_the_requested_level() {
    let dir = TempDir::new("badc-uninitialized");
    let src = "int main(void) {\n  int *a;\n  *a\n  = 1;\n  return 0;\n}\n\
               int maybe(int flag) { int x; if (flag) x = 1; return x; }\n\
               int moved(void) { int z; return z\n#line 1000 \"other.h\"\n; }\n";
    std::fs::write(dir.join("read.c"), src).unwrap();
    let check = |flags: &[&str], success| {
        let out = Command::new(env!("CARGO_BIN_EXE_badc"))
            .current_dir(&dir)
            .args(flags)
            .arg("read.c")
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.success(), success, "{flags:?}: {err}");
        assert!(!err.contains("B7012"), "{err}");
        err
    };
    let off = check(&["-fsyntax-only"], true);
    assert!(!off.contains("uninitialized"), "{off}");
    for mode in [&["-fsyntax-only"][..], &["-c", "-O"]] {
        let all = check(&[mode, &["-Wall"]].concat(), true);
        assert!(
            all.contains(
                "read.c:3:4: warning: `a` is used uninitialized [B2027] [-Wuninitialized]"
            ),
            "{all}"
        );
        assert!(
            all.contains(
                "read.c:7:54: warning: `x` may be used uninitialized [B2028] [-Wmaybe-uninitialized]"
            ),
            "{all}"
        );
        assert!(
            all.contains("read.c:8:33: warning: `z` is used uninitialized"),
            "{all}"
        );
    }
    let promoted = check(&["-fsyntax-only", "-Werror=uninitialized"], false);
    assert!(
        promoted.contains("read.c:3:4: error:") && !promoted.contains("B2028"),
        "{promoted}"
    );
    let maybe = check(&["-fsyntax-only", "-Wmaybe-uninitialized"], true);
    assert!(
        !maybe.contains("B2027") && maybe.contains("B2028"),
        "{maybe}"
    );
    let disabled = check(
        &[
            "-fsyntax-only",
            "-Wall",
            "-Wno-uninitialized",
            "-Wno-maybe-uninitialized",
        ],
        true,
    );
    assert!(!disabled.contains("uninitialized"), "{disabled}");
}

#[test]
fn uninitialized_tracks_scalar_reads_through_expressions_and_scopes() {
    let dir = TempDir::new("badc-uninitialized-uses");
    std::fs::write(
        dir.join("uses.c"),
        r#"
        int rhs(void) { int x; int y = x; x = 2; return y; }
        int compound(void) { int a; a += 1; return a; }
        int update(void) { int b; return b++; }
        int subscript(void) { int *p; return p[1]; }
        int shadow(void) { int v; { int v = 1; if (v > 2) return v; } return v; }
        int select(int c) { int m; c && (m = 1); return m; }
    "#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_badc"))
        .current_dir(&dir)
        .args([
            "-fsyntax-only",
            "-Wuninitialized",
            "-Wmaybe-uninitialized",
            "uses.c",
        ])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    for name in ["x", "a", "b", "p", "v"] {
        assert!(
            err.contains(&format!("`{name}` is used uninitialized")),
            "{err}"
        );
    }
    assert!(err.contains("`m` may be used uninitialized"), "{err}");
    assert_eq!(err.matches("warning:").count(), 6, "{err}");
}

#[test]
fn uninitialized_ignores_escaped_addresses_and_guarded_writes() {
    let dir = TempDir::new("badc-uninitialized-flow");
    std::fs::write(
        dir.join("safe.c"),
        r#"
        void fill(int *);
        int store(void) { int x; x = 1; return x; }
        int branches(int c) { int x; if (c) x = 1; else x = 2; return x; }
        int exits(int c) { int x; if (c) return 0; else x = 1; return x; }
        int guarded(int c) { int x; if (c) x = 1; return c ? x : 0; }
        int repeated(int c) { int x; if (c) x = 1; if (c) return x; return 0; }
        int complementary(int c) { int x; if (c) x = 1; else if (!c) x = 2; return x; }
        int escape(void) { int x; fill(&x); return x; }
        int indirect(void) { int x; int *p = &x; *p = 2; return x; }
        int array(void) { int a[2]; a[1] = 3; return a[1]; }
        int bound(int n) { int (*p)[n]; return sizeof *p; }
        int shadow(void) { int v = 7; { int v; fill(&v); } return v; }
        int not_read(void) { int x; (void)x; return sizeof x + (0 && x) + (1 ? 0 : x); }
        int not_reached(void) { int x; return 4; return x; }
        int initialized(void) { static int s; return s; }
        int self_init(int k) { int x = x; x = k; return x; }
        int known(void) { int x; if (1) x = 1; return x; }
        int real(void) { int x; if (0.0) return x; if (1.0) x = 2; return x; }
        int named(void) { int x; const int yes = 1; if (yes) x = 1; return x; }
        int checked(int c) { int x; if (!c) return 1; if (c) x = 2; return x; }
        int unreachable(int c) { int x; if (c) return 0; return c ? x : 1; }
        int tautology(int c) { int x; if (c || !c) x = 2; return x; }
        int modified(int c) { int x; c = 2; if (c) x = 4; return x; }
        int stored(void) { int x, c; c = 1; if (c) x = 2; return x; }
    "#,
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_badc"))
        .current_dir(&dir)
        .args([
            "-fsyntax-only",
            "-Werror=uninitialized",
            "-Werror=maybe-uninitialized",
            "safe.c",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn c_diagnostics_underline_the_written_name() {
    let dir = TempDir::new("badc-carets");
    for (src, name, code) in [
        (
            "int f(void) {\n\treturn 1 + missing_name;\n}",
            "missing_name",
            "B2022",
        ),
        ("int f(void) { return nope(1, 2); }", "nope", "B2022"),
        (
            "#define BROKEN missing_name\nint f(void) { /* folded */ return BROKEN; }",
            "BROKEN",
            "B2022",
        ),
        (
            "int f(void) { return missing_var\n#line 13 \"other.h\"\n; }",
            "missing_var",
            "B2022",
        ),
        (
            "int f(void) { int x; int x = 2; return x; }",
            "x =",
            "B2021",
        ),
        (
            "int f(int param) { int unused; return 0; }",
            "param",
            "B2002",
        ),
        (
            "int f(int param) { int unused; return 0; }",
            "unused",
            "B2001",
        ),
    ] {
        std::fs::write(dir.join("caret.c"), src).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_badc"))
            .current_dir(&dir)
            .args(["-Wall", "-Wextra", "-fsyntax-only", "caret.c"])
            .output()
            .unwrap();
        let text = String::from_utf8(output.stderr).unwrap();
        let (line, source) = src
            .lines()
            .enumerate()
            .filter(|(_, s)| s.contains(name))
            .last()
            .unwrap();
        let at = source.find(name).unwrap();
        let padding: String = source[..at]
            .chars()
            .map(|c| if c == '\t' { c } else { ' ' })
            .collect();
        let marker = format!(
            "{padding}^{}",
            "~".repeat(name.split_whitespace().next().unwrap().len() - 1)
        );
        let mut lines = text.lines().skip_while(|line| !line.contains(code));
        let want = format!("caret.c:{}:{}:", line + 1, at + 1);
        assert!(
            lines.next().is_some_and(|s| s.starts_with(&want)),
            "{want} in {text}"
        );
        assert_eq!(lines.next(), Some(source), "{text}");
        assert_eq!(lines.next(), Some(marker.as_str()), "{text}");
    }
}
