//! C units joined in memory by `--interp` and `--jit` resolve a name as the
//! link of their objects does: a strong definition over a weak one, wherever
//! the reference is, and the first of several weak ones.

use std::process::Command;

use super::{TempDir, badc_bin};

/// What one C unit after another holds, and the exit status of the program.
type Case = (&'static str, &'static [&'static str], i32);

const WEAK_AND_STRONG: &[Case] = &[
    (
        "no weak definition beside the call",
        &[
            "int f(void); int main(void) { return f(); }",
            "__attribute__((weak)) int f(void) { return 1; }",
            "int f(void) { return 2; }",
        ],
        2,
    ),
    (
        "a weak function in main's unit",
        &[
            "__attribute__((weak)) int f(void) { return 1; } int main(void) { return f(); }",
            "int f(void) { return 2; }",
        ],
        2,
    ),
    (
        "a weak variable in main's unit",
        &[
            "__attribute__((weak)) int v = 1; int main(void) { return v; }",
            "int v = 2;",
        ],
        2,
    ),
    (
        "a weak function called beside its definition",
        &[
            "int show(void); int main(void) { return show(); }",
            "__attribute__((weak)) int f(void) { return 1; } int show(void) { return f(); }",
            "int f(void) { return 2; }",
        ],
        2,
    ),
    (
        "the strong definition first",
        &[
            "int show(void); int main(void) { return show(); }",
            "int f(void) { return 2; }",
            "__attribute__((weak)) int f(void) { return 1; } int show(void) { return f(); }",
        ],
        2,
    ),
    (
        "a weak function in main's unit called from another",
        &[
            "int show(void); __attribute__((weak)) int f(void) { return 1; }\n\
             int main(void) { return show(); }",
            "int f(void); int show(void) { return f(); }",
            "int f(void) { return 2; }",
        ],
        2,
    ),
    (
        "two weak functions, each called beside its definition",
        &[
            "int g(void), h(void); int main(void) { return 10 * g() + h(); }",
            "__attribute__((weak)) int f(void) { return 1; } int g(void) { return f(); }",
            "__attribute__((weak)) int f(void) { return 2; } int h(void) { return f(); }",
        ],
        11,
    ),
    (
        "the first weak function by the order of the files",
        &[
            "__attribute__((weak)) int f(void) { return 1; }",
            "__attribute__((weak)) int f(void) { return 2; } int main(void) { return f(); }",
        ],
        1,
    ),
    (
        "two weak variables are one object",
        &[
            "extern int v; void set(void); int main(void) { set(); return v; }",
            "__attribute__((weak)) int v = 1; int get(void) { return v; }",
            "__attribute__((weak)) int v = 2; void set(void) { v = 7; }",
        ],
        7,
    ),
    (
        "static functions of one name",
        &[
            "int g(void), h(void); int main(void) { return 10 * g() + h(); }",
            "static int f(void) { return 1; } int g(void) { return f(); }",
            "static int f(void) { return 2; } int h(void) { return f(); }",
        ],
        12,
    ),
    (
        "static initializers",
        &[
            "#define W __attribute__((weak))\n\
             W int f(void) { return 1; } W int v = 1; W int a[3] = { 1, 1, 1 };\n\
             W struct { int x, y; } s = { 1, 1 }; W int z;\n\
             int (*const table[])(void) = { 0, f }; int (*fp)(void) = f;\n\
             int *ptrs[] = { &v, &a[2], &s.y, &z };\n\
             int main(void) {\n\
               static int (*sf)(void) = f; static int *sp = a + 1; int n = 0;\n\
               for (int i = 0; i < 4; i++) n += *ptrs[i];\n\
               return table[1]() + fp() + sf() + *sp + n + (fp == f && ptrs[0] == &v);\n\
             }",
            "int f(void) { return 2; } int v = 2; int a[3] = { 2, 2, 2 };\n\
             struct { int x, y; } s = { 2, 2 }; int z = 2;",
        ],
        17,
    ),
    (
        "constants and calls with a known result",
        &[
            "__attribute__((weak)) const int c = 1; __attribute__((weak)) int one(void) { return 1; }\n\
             __attribute__((weak)) int same(int x) { return x; }\n\
             int main(void) { return (c == 1) + (one() == 1) + 10 * c + one() + same(3); }",
            "const int c = 2; int one(void) { return 2; } int same(int x) { return x + 1; }",
        ],
        26,
    ),
    (
        "an array through a local pointer",
        &[
            "extern int get(void); int main(void) { return get(); }",
            "__attribute__((weak)) int v[2] = { 1, 1 }; int get(void) { int *p = v; return p[1]; }",
            "int v[2] = { 2, 2 };",
        ],
        2,
    ),
    (
        "a weak reference to a function of another unit",
        &[
            "__attribute__((weak)) int f(void); int (*p)(void) = f;\n\
             int main(void) { return f && p == f ? f() : 9; }",
            "int f(void) { return 2; }",
        ],
        2,
    ),
    (
        "a struct returned in memory",
        &[
            "struct s { long a[4]; }; __attribute__((weak)) struct s f(void) { return (struct s){{1}}; }\n\
             int main(void) { return (int)f().a[0]; }",
            "struct s { long a[4]; }; struct s f(void) { return (struct s){{2}}; }",
        ],
        2,
    ),
    (
        "an alias of a replaced function keeps its body",
        &[
            "int g(int), f(int); int main(void) { return 10 * g(3) + f(0); }",
            "__attribute__((weak)) int f(int n) { return 1; }\n\
             int g(int) __attribute__((alias(\"f\")));",
            "int f(int n) { return 2; }",
        ],
        12,
    ),
    (
        "a weak alias of a static function",
        &[
            "static int impl(void) { return 1; }\n\
             __attribute__((weak, alias(\"impl\"))) int f(void);\n\
             int main(void) { return 10 * impl() + f(); }",
            "int f(void) { return 2; }",
        ],
        12,
    ),
    (
        "an alias of a static function called from another unit",
        &[
            "int g(void); int main(void) { return g(); }",
            "static int impl(void) { return 3; } int g(void) __attribute__((alias(\"impl\")));",
        ],
        3,
    ),
    (
        "an alias of a weak alias keeps the function it denotes",
        &[
            "static int impl(void) { return 1; }\n\
             __attribute__((weak, alias(\"impl\"))) int f(void);\n\
             int g(void) __attribute__((alias(\"f\"))); int h(void);\n\
             int main(void) { return 100 * h() + 10 * g() + f(); }",
            "int f(void) { return 2; } int g(void); int h(void) { return g(); }",
        ],
        112,
    ),
    (
        "an alias of a weak alias of an object",
        &[
            "static int s = 1; extern int v __attribute__((weak, alias(\"s\")));\n\
             extern int w __attribute__((alias(\"v\"))); int *p[] = { &w, &v };\n\
             int main(void) { return 100 * *p[0] + 10 * w + v + (*p[1] == 2); }",
            "int v = 2;",
        ],
        113,
    ),
    (
        "a weak alias of an object",
        &[
            "extern int v; int own(void); int main(void) { return 10 * own() + v; }",
            "static int s = 1; extern int v __attribute__((weak, alias(\"s\")));\n\
             int own(void) { return v; }",
            "int v = 2;",
        ],
        22,
    ),
];

/// Runs `files` beside a Modula-2 module, which `--interp` and `--jit` take
/// C units with; `None` for the native link.
fn status(dir: &TempDir, mode: Option<&str>, opt: &str, files: &[&str]) -> (Option<i32>, String) {
    let mut args = vec!["-w"];
    args.extend(mode);
    args.extend(Some(opt).filter(|o| !o.is_empty()));
    args.push("Unit.mod");
    args.extend(files);
    let exe = dir
        .path
        .join(format!("out{}", std::env::consts::EXE_SUFFIX));
    let out = exe.to_str().expect("path");
    if mode.is_none() {
        args.extend(["-o", out]);
    }
    let mut run = (Command::new(badc_bin()).args(&args).current_dir(&dir.path))
        .output()
        .expect("badc");
    if mode.is_none() && run.status.success() {
        run = Command::new(&exe).output().expect("program");
    }
    let text = String::from_utf8_lossy(&run.stderr).into_owned();
    (run.status.code(), text)
}

fn with_units(units: &[&str], check: impl Fn(&TempDir, &[&str])) {
    let dir = TempDir::new("joined");
    dir.write("Unit.def", "DEFINITION MODULE Unit;\nEND Unit.\n");
    dir.write("Unit.mod", "IMPLEMENTATION MODULE Unit;\nEND Unit.\n");
    let names = ["a.c", "b.c", "c.c"];
    for (name, text) in names.iter().zip(units) {
        dir.write(name, &format!("{text}\n"));
    }
    check(&dir, &names[..units.len()]);
}

const JOINED: [(&str, &str); 3] = [("--interp", ""), ("--jit", ""), ("--jit", "-O")];

#[test]
fn a_strong_definition_replaces_a_weak_one_as_in_a_link() {
    for &(what, units, want) in WEAK_AND_STRONG {
        with_units(units, |dir, files| {
            for opt in ["", "-O"] {
                let got = status(dir, None, opt, files);
                assert_eq!(got.0, Some(want), "native {opt}: {what}: {}", got.1);
            }
            for (mode, opt) in JOINED {
                let got = status(dir, Some(mode), opt, files);
                assert_eq!(got.0, Some(want), "{mode} {opt}: {what}: {}", got.1);
            }
        });
    }
}

/// The JIT has no thread-local storage, and the native link of a Mach-O
/// constructor differs: its entry holds the weak body.
#[test]
fn thread_locals_and_constructors_follow_the_strong_definition() {
    let tls = [
        "__attribute__((weak)) _Thread_local int v = 1; int main(void) { return v; }",
        "_Thread_local int v = 2;",
    ];
    with_units(&tls, |dir, files| {
        let got = status(dir, Some("--interp"), "", files);
        assert_eq!(got.0, Some(2), "{}", got.1);
    });
    let constructor = [
        "int n; __attribute__((weak, constructor)) void init(void) { n = 1; }\n\
         int main(void) { return n; }",
        "extern int n; void init(void) { n = 2; }",
    ];
    with_units(&constructor, |dir, files| {
        for (mode, opt) in JOINED {
            let got = status(dir, Some(mode), opt, files);
            assert_eq!(got.0, Some(2), "{mode} {opt}: {}", got.1);
        }
    });
}

/// C17 6.9p5: an identifier with external linkage has at most one external
/// definition in the program.
#[test]
fn two_strong_definitions_are_refused_as_by_a_link() {
    for (what, units) in [
        (
            "functions",
            &[
                "int f(void); int main(void) { return f(); }",
                "int f(void) { return 1; }",
                "int f(void) { return 2; }",
            ][..],
        ),
        (
            "a function beside main",
            &[
                "int f(void) { return 1; } int main(void) { return f(); }",
                "int f(void) { return 2; }",
            ],
        ),
        (
            "variables",
            &[
                "extern int f; int main(void) { return f; }",
                "int f = 1;",
                "int f = 2;",
            ],
        ),
        (
            "a variable beside main",
            &["int f = 1; int main(void) { return f; }", "int f = 2;"],
        ),
        (
            "tentative definitions",
            &["int f; int main(void) { return f; }", "int f;"],
        ),
        (
            "a function and a variable",
            &[
                "int f(void); int main(void) { return f(); }",
                "int f(void) { return 1; }",
                "int f = 2;",
            ],
        ),
        (
            "names nothing refers to",
            &["int main(void) { return 0; }", "int f;", "int f;"],
        ),
    ] {
        with_units(units, |dir, files| {
            for (mode, opt) in [(None, "")]
                .into_iter()
                .chain(JOINED.map(|(m, o)| (Some(m), o)))
            {
                let (code, text) = status(dir, mode, opt, files);
                assert_ne!(code, Some(0), "{mode:?} {opt}: {what}");
                assert!(
                    text.contains("multiple definition of `f`") && text.contains("[B6011]"),
                    "{mode:?} {opt}: {what}: {text}"
                );
            }
        });
    }
}

/// The program's definition of a library function replaces the library's,
/// for the program and for the library itself.
#[test]
fn a_definition_of_a_library_function_is_no_duplicate() {
    let units = [
        "#include <stdlib.h>\nint main(void) { return atoi(\"7\"); }",
        "int atoi(const char *s) { return 42; }",
    ];
    with_units(&units, |dir, files| {
        for (mode, opt) in [(None, "")]
            .into_iter()
            .chain(JOINED.map(|(m, o)| (Some(m), o)))
        {
            let got = status(dir, mode, opt, files);
            assert_eq!(got.0, Some(42), "{mode:?} {opt}: {}", got.1);
        }
    });
}
