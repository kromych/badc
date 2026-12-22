//! Type hints (6.7.3): each kind of constant, inside each construct that
//! passes a hint on to its operands, at each position that provides one.
//! Each case binds the position's result to `x` and reports the member of
//! `any_t` that `x` assigns to, the size of `x`'s type, and the member's
//! bits. A second family puts a constant or a fixed-type value in one
//! branch of an if, switch, match, or for whose other branches leave
//! without a value (abort, return, break, continue, a call of a function
//! returning never, an endless loop), first, last, or in no branch, under
//! a hint the value is assignable to and one it is not, at a typed binding,
//! a cast, and a binary operand, each inside a one-pass loop; a construct
//! with no branch giving a value is checked and not run. `type_hints.txt`
//! holds per case the outcome the specification gives and that of harec
//! 0.26.3, and names the clause where they differ. `BADC_HINT_UPDATE=1`
//! rewrites the specification column from badc's results; with
//! `BADC_HAREC_REF` naming a directory holding `harec` and `qbe` for an
//! `aarch64-darwin` host, harec's column is checked, or rewritten under
//! `BADC_HINT_UPDATE`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::const_sweep::{STUB, badc_refused, harec_refused};
use super::{badc_bin, temp_dir};

struct ConstKind {
    name: &'static str,
    k: &'static str,
    k2: &'static str,
    /// A run-time operand whose type is not assignable to the first hint,
    /// and the same operand in the translation-compatible subset (6.9).
    v: [&'static str; 2],
    /// Hint types, each with a value of that type.
    hints: [(&'static str, &'static str); 2],
}

const KINDS: &[ConstKind] = &[
    ConstKind {
        name: "integer",
        k: "200",
        k2: "100",
        v: ["VI", "DVI"],
        hints: [("u32", "0u32"), ("(u8 | str)", "\"z\"")],
    },
    ConstKind {
        name: "rune",
        k: "'a'",
        k2: "'b'",
        v: ["VI", "DVI"],
        hints: [("u32", "0u32"), ("(rune | str)", "\"z\"")],
    },
    ConstKind {
        name: "float",
        k: "0.5",
        k2: "0.25",
        v: ["VF", "DVF"],
        hints: [("f32", "0.0f32"), ("(f32 | str)", "\"z\"")],
    },
    ConstKind {
        name: "null",
        k: "null",
        k2: "null",
        v: ["VP", "&BYTE"],
        hints: [
            ("nullable *int", "null"),
            ("(nullable *int | str)", "\"z\""),
        ],
    },
    ConstKind {
        name: "oversized",
        k: "5000000000",
        k2: "5000000001",
        v: ["VI", "DVI"],
        hints: [("u32", "0u32"), ("(u32 | i64)", "0u32")],
    },
];

/// Constructs over `$K`, `$K2`, the operand `$V`, the condition `$C`, which
/// is true, `$N`, which is 1, and `$U`, which holds an i32.
const CONSTRUCTS: &[(&str, &str)] = &[
    ("constant", "$K"),
    ("parentheses", "($K)"),
    ("negation", "-$K"),
    ("sum", "$K + $K2"),
    ("if", "if ($C) $K else $K2"),
    ("if-operand", "if ($C) $K else $V"),
    ("if-operand-first", "if (!$C) $V else $K"),
    (
        "switch",
        "switch ($N) { case 1 => yield $K; case => yield $K2; }",
    ),
    (
        "switch-operand",
        "switch ($N) { case 1 => yield $K; case => yield $V; }",
    ),
    (
        "match",
        "match ($U) { case i32 => yield $K; case => yield $K2; }",
    ),
    (
        "match-operand",
        "match ($U) { case i32 => yield $K; case => yield $V; }",
    ),
    ("block", "{ yield $K; }"),
    ("labeled-yield", ":l { if ($C) yield :l, $K; yield $K2; }"),
    (
        "labeled-yield-operand",
        ":l { if ($C) yield :l, $K; yield $V; }",
    ),
    (
        "for",
        "for (let i = 0; i < 2; i += 1) { if ($C) break $K; } else $K2",
    ),
    (
        "for-operand",
        "for (let i = 0; i < 2; i += 1) { if ($C) break $K; } else $V",
    ),
];

/// The values of the second family, each under a hint it is assignable
/// to and one it is not.
const LONE_KINDS: &[ConstKind] = &[
    ConstKind {
        name: "integer",
        k: "200",
        k2: "",
        v: ["", ""],
        hints: [("u32", "0u32"), ("i8", "0i8")],
    },
    ConstKind {
        name: "rune",
        k: "'a'",
        k2: "",
        v: ["", ""],
        hints: [("u32", "0u32"), ("str", "\"z\"")],
    },
    ConstKind {
        name: "float",
        k: "0.5",
        k2: "",
        v: ["", ""],
        hints: [("f32", "0.0f32"), ("u32", "0u32")],
    },
    ConstKind {
        name: "fixed",
        k: "VI",
        k2: "",
        v: ["", ""],
        hints: [("i64", "0i64"), ("u32", "0u32")],
    },
];

/// Branches that give no value (`$X`).
const NEVERS: &[(&str, &str)] = &[
    ("abort", "abort()"),
    ("return", "return"),
    ("break", "break"),
    ("continue", "continue"),
    ("never-call", "nv()"),
    ("endless-for", "(for (true) void)"),
];

/// Each construct with the value first, last, and in no branch.
const LONE_SHAPES: &[(&str, [&str; 3])] = &[
    (
        "if",
        [
            "if ($C) $K else $X",
            "if (!$C) $X else $K",
            "if ($C) $X else $X",
        ],
    ),
    (
        "switch",
        [
            "switch ($N) { case 1 => yield $K; case => $X; }",
            "switch ($N) { case 2 => $X; case => yield $K; }",
            "switch ($N) { case 1 => $X; case => $X; }",
        ],
    ),
    (
        "match",
        [
            "match ($U) { case i32 => yield $K; case => $X; }",
            "match ($U) { case str => $X; case => yield $K; }",
            "match ($U) { case i32 => $X; case => $X; }",
        ],
    ),
    (
        "for",
        [
            "for (let i = 0; i < 2; i += 1) { if ($C) break $K; } else $X",
            "for (let i = 0; i < 2; i += 1) { if (!$C) $X; } else $K",
            "for (let i = 0; i < 2; i += 1) { if ($C) $X; } else $X",
        ],
    ),
];

const PLACEMENTS: [&str; 3] = ["value-first", "value-last", "no-value"];

struct Position {
    name: &'static str,
    /// Whether `$E` must be translation compatible (6.9).
    constant: bool,
    /// Declarations before the case's function, over `$E`, `$T` and `$I`.
    top: &'static str,
    /// Statements binding `x`, over `$E`, `$T`, `$Z` (a value of `$T`) and `$I`.
    body: &'static str,
}

/// An operand of a binary operator, which gives its operand no hint and
/// promotes a flexible one to the other operand's type (6.8, 6.11).
const OPERAND: Position = Position {
    name: "operand",
    constant: false,
    top: "",
    body: "let x = $Z + ($E);",
};

const POSITIONS: &[Position] = &[
    Position {
        name: "cast",
        constant: false,
        top: "",
        body: "let x = ($E): $T;",
    },
    Position {
        name: "type-test",
        constant: false,
        top: "",
        body: "let x = ($E) is $T;",
    },
    Position {
        name: "type-assertion",
        constant: false,
        top: "",
        body: "let x = ($E) as $T;",
    },
    Position {
        name: "let",
        constant: false,
        top: "",
        body: "let x: $T = $E;",
    },
    Position {
        name: "let-untyped",
        constant: false,
        top: "",
        body: "let x = $E;",
    },
    Position {
        name: "def",
        constant: true,
        top: "def D$I: $T = $E;",
        body: "let x = D$I;",
    },
    Position {
        name: "assignment",
        constant: false,
        top: "",
        body: "let x: $T = $Z; x = $E;",
    },
    Position {
        name: "return",
        constant: false,
        top: "fn f$I() $T = { return $E; };",
        body: "let x = f$I();",
    },
    Position {
        name: "function-body",
        constant: false,
        top: "fn f$I() $T = $E;",
        body: "let x = f$I();",
    },
    Position {
        name: "argument",
        constant: false,
        top: "fn f$I(a: $T) $T = a;",
        body: "let x = f$I($E);",
    },
    Position {
        name: "variadic-argument",
        constant: false,
        top: "fn f$I(a: $T...) $T = a[0];",
        body: "let x = f$I($E);",
    },
    Position {
        name: "default-argument",
        constant: true,
        top: "fn f$I(a: $T = $E) $T = a;",
        body: "let x = f$I();",
    },
    Position {
        name: "struct-field",
        constant: false,
        top: "",
        body: "let s = struct { a: $T = $E, b: u8 = 1 }; let x = s.a;",
    },
    Position {
        name: "tuple-item",
        constant: false,
        top: "",
        body: "let p: ($T, u8) = ($E, 1); let x = p.0;",
    },
    Position {
        name: "array-member",
        constant: false,
        top: "",
        body: "let a: [2]$T = [$E, $E]; let x = a[1];",
    },
    Position {
        name: "slice-member",
        constant: false,
        top: "",
        body: "let a: []$T = [$E, $E]; let x = a[1];",
    },
];

/// The members of `any_t`, in the order `obs` numbers them.
const MEMBERS: &[&str] = &[
    "i8",
    "i16",
    "i32",
    "i64",
    "int",
    "u8",
    "u16",
    "u32",
    "u64",
    "uint",
    "size",
    "f32",
    "f64",
    "rune",
    "str",
    "bool",
    "nullable *int",
    "*int",
    "nullable *u8",
    "*u8",
];

/// The bits of `v`, bound to member `m`, as a u64.
fn member_bits(m: &str) -> &'static str {
    match m {
        "i8" | "i16" | "i32" | "i64" | "int" => "v: i64: u64",
        "f32" => "*(&v: *u32): u64",
        "f64" => "*(&v: *u64)",
        "rune" => "v: u32: u64",
        "str" => "len(v): u64",
        "bool" => "if (v) 1u64 else 0u64",
        "nullable *int" | "nullable *u8" => "if (v == null) 0u64 else 1u64",
        "*int" | "*u8" => "1u64",
        _ => "v: u64",
    }
}

/// A construct's name and text; one whose branches all leave without a
/// value is checked and not run.
#[derive(Clone)]
struct Construct {
    name: String,
    text: String,
    runs: bool,
}

struct Case {
    position: &'static Position,
    construct: Construct,
    kind: &'static ConstKind,
    /// The hint's index in the kind's hints; None at an untyped binding.
    hint: Option<usize>,
    /// Whether the case runs inside a one-pass loop.
    in_loop: bool,
}

impl Case {
    fn key(&self) -> String {
        let hint = self.hint.map_or("none", |h| self.kind.hints[h].0);
        format!(
            "{}; {}; {}; {hint}",
            self.position.name, self.construct.name, self.kind.name
        )
    }

    /// The case's declarations and function on one line.
    fn line(&self, i: usize) -> String {
        let p = self.position;
        let k = self.kind;
        let env = if p.constant {
            [("$C", "DC"), ("$N", "DN"), ("$U", "DU"), ("$V", k.v[1])]
        } else {
            [("$C", "C"), ("$N", "N"), ("$U", "U"), ("$V", k.v[0])]
        };
        let mut e = self.construct.text.replace("$K2", k.k2).replace("$K", k.k);
        for (from, to) in env {
            e = e.replace(from, to);
        }
        let (t, z) = self.hint.map_or(("", ""), |h| k.hints[h]);
        let fill = |s: &str| {
            s.replace("$E", &e)
                .replace("$T", t)
                .replace("$Z", z)
                .replace("$I", &i.to_string())
        };
        let mut body = format!(
            "{} let t: any_t = x; let q = [x, x]; \
             obs({i}, t, (&q[1]: uintptr - &q[0]: uintptr): size);",
            fill(p.body)
        );
        if self.in_loop {
            body = format!("for (let w = 0; w < 1; w += 1) {{ {body} }};");
        }
        if !self.construct.runs {
            body = format!("if (SKIP) {{ {body} }}; skipped({i});");
        }
        format!("{} fn c{i}() void = {{ {body} }};", fill(p.top))
    }
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    for p in POSITIONS {
        let hints: &[Option<usize>] = if p.name == "let-untyped" {
            &[None]
        } else {
            &[Some(0), Some(1)]
        };
        for (name, text) in CONSTRUCTS {
            let construct = Construct {
                name: String::from(*name),
                text: String::from(*text),
                runs: true,
            };
            for kind in KINDS {
                for &hint in hints {
                    out.push(Case {
                        position: p,
                        construct: construct.clone(),
                        kind,
                        hint,
                        in_loop: false,
                    });
                }
            }
        }
    }
    let lone_positions = POSITIONS
        .iter()
        .filter(|p| matches!(p.name, "let" | "cast"))
        .chain([&OPERAND]);
    for p in lone_positions {
        for (shape, texts) in LONE_SHAPES {
            for (placement, text) in PLACEMENTS.iter().zip(texts) {
                for (never, x) in NEVERS {
                    let construct = Construct {
                        name: format!("{shape}-{placement}-{never}"),
                        text: text.replace("$X", x),
                        runs: *placement != "no-value",
                    };
                    // A construct without a value does not depend on the kind.
                    let kinds = if construct.runs {
                        LONE_KINDS
                    } else {
                        &LONE_KINDS[..1]
                    };
                    for kind in kinds {
                        for hint in [Some(0), Some(1)] {
                            out.push(Case {
                                position: p,
                                construct: construct.clone(),
                                kind,
                                hint,
                                in_loop: true,
                            });
                        }
                    }
                }
            }
        }
    }
    out
}

fn prelude() -> String {
    let mut s = String::from(
        "@symbol(\"putchar\") fn putchar(c: int) int;\n\
         @symbol(\"fflush\") fn fflush(f: nullable *opaque) int;\n\
         let C: bool = true;\ndef DC: bool = true;\n\
         let N: int = 1;\ndef DN: int = 1;\n\
         let U: (i32 | str) = 3i32;\ndef DU: (i32 | str) = 3i32;\n\
         let VI: i32 = 7;\ndef DVI: i32 = 7;\n\
         let VF: f64 = 1.5;\ndef DVF: f64 = 1.5;\n\
         let BYTE: u8 = 0;\nlet VP: *u8 = &BYTE;\n\
         let SKIP: bool = false;\nfn nv() never = abort();\n\
         fn hex(v: u64) void = {\n\
         \tlet d: [16]u8 = [0...];\n\tlet n = 0z;\n\tlet w = v;\n\
         \tfor (true) {\n\t\tlet x = (w & 15): u8;\n\
         \t\td[n] = if (x < 10) x + 48 else x + 87;\n\
         \t\tn += 1;\n\t\tw >>= 4;\n\t\tif (w == 0) break;\n\t};\n\
         \tfor (n > 0) {\n\t\tn -= 1;\n\t\tputchar(d[n]: int);\n\t};\n};\n\
         fn put(i: size, m: u64, sz: size, b: u64) void = {\n\
         \thex(i: u64);\n\tputchar(32);\n\thex(m);\n\tputchar(32);\n\thex(sz: u64);\n\
         \tputchar(32);\n\thex(b);\n\tputchar(10);\n\tfflush(null);\n};\n\
         fn skipped(i: size) void = {\n\thex(i: u64);\n\tputchar(32);\n\tputchar(115);\n\
         \tputchar(10);\n\tfflush(null);\n};\n",
    );
    let _ = writeln!(s, "type any_t = ({});", MEMBERS.join(" | "));
    s.push_str("fn obs(i: size, t: any_t, sz: size) void = match (t) {\n");
    for (m, name) in MEMBERS.iter().enumerate() {
        let _ = writeln!(
            s,
            "case let v: {name} => put(i, {m}, sz, {});",
            member_bits(name)
        );
    }
    s.push_str("};\n");
    s
}

fn module(prelude: &str, all: &[Case], on: &[bool]) -> (String, usize) {
    let mut s = String::from(prelude);
    let first = s.lines().count() + 1;
    for (i, c) in all.iter().enumerate() {
        let _ = writeln!(s, "{}", if on[i] { c.line(i) } else { String::new() });
    }
    (s, first)
}

type Checker<'a> = &'a dyn Fn(&str) -> Option<BTreeSet<usize>>;

/// Which cases the checker accepts: refused lines are removed until the
/// rest is accepted.
fn accepted(prelude: &str, all: &[Case], check: Checker<'_>) -> Vec<bool> {
    let mut on = vec![true; all.len()];
    loop {
        let (src, first) = module(prelude, all, &on);
        let lines = check(&src).expect("the checker stopped without a diagnostic");
        if lines.is_empty() {
            return on;
        }
        for line in lines {
            let Some(k) = line.checked_sub(first) else {
                panic!("the prelude is refused at line {line}");
            };
            on[k] = false;
        }
    }
}

/// The program calling each case in `on`, ending its output with `.`.
fn program(prelude: &str, all: &[Case], on: &[bool]) -> String {
    let (mut s, _) = module(prelude, all, on);
    s.push_str("export fn main() void = {\n");
    for i in (0..all.len()).filter(|&i| on[i]) {
        let _ = writeln!(s, "\tc{i}();");
    }
    s.push_str("\tputchar(46);\n\tputchar(10);\n\tfflush(null);\n};\n");
    s
}

type Outcomes = BTreeMap<usize, String>;

/// Runs the program until it ends. A case after the last one that reported
/// aborted, and the program runs again without it; a case that reported
/// nothing gave no value.
fn run_all(prelude: &str, all: &[Case], on: &[bool], run: &dyn Fn(&str) -> String) -> Outcomes {
    let mut on = on.to_vec();
    let mut out = Outcomes::new();
    loop {
        let text = run(&program(prelude, all, &on));
        let mut last = None;
        for l in text.lines() {
            let w: Vec<&str> = l.split(' ').collect();
            let Some(i) = w.first().and_then(|w| usize::from_str_radix(w, 16).ok()) else {
                continue;
            };
            let v: Vec<u64> = w[1..]
                .iter()
                .filter_map(|w| u64::from_str_radix(w, 16).ok())
                .collect();
            let o = match (&w[1..], &v[..]) {
                (["s"], _) => String::from("not run"),
                (_, [m, sz, b]) => format!("{} {sz} {b:#x}", MEMBERS[*m as usize]),
                _ => continue,
            };
            out.insert(i, o);
            last = Some(i);
        }
        let stop = (!text.ends_with(".\n")).then(|| {
            (last.map_or(0, |l| l + 1)..all.len())
                .find(|&i| on[i])
                .expect("the program stopped after the last case")
        });
        for i in (0..stop.unwrap_or(all.len())).filter(|&i| on[i]) {
            out.entry(i).or_insert_with(|| String::from("no value"));
        }
        let Some(stop) = stop else {
            return out;
        };
        out.insert(stop, String::from("aborts"));
        on[stop] = false;
    }
}

fn run_badc(dir: &Path, flags: &[&str], src: &str) -> String {
    let path = dir.join("hints.ha");
    std::fs::write(&path, src).expect("write the program");
    let out = Command::new(badc_bin())
        .args(["--hare", "--jit"])
        .args(flags)
        .arg(&path)
        .output()
        .expect("run badc");
    let stdout = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert!(
        out.status.success() || !stdout.is_empty(),
        "{flags:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

fn run_harec(reference: &Path, dir: &Path, src: &str) -> String {
    let ha = dir.join("harec_hints.ha");
    std::fs::write(&ha, src).expect("write");
    let (ssa, asm, exe) = (dir.join("h.ssa"), dir.join("h.s"), dir.join("h"));
    let stub = dir.join("stub.c");
    std::fs::write(&stub, STUB).expect("write");
    let ok = |c: &mut Command| c.status().is_ok_and(|s| s.success());
    assert!(ok(Command::new(reference.join("harec"))
        .args(["-a", "aarch64-darwin", "-o"])
        .arg(&ssa)
        .arg(&ha)));
    assert!(ok(Command::new(reference.join("qbe"))
        .args(["-t", "arm64_apple", "-o"])
        .arg(&asm)
        .arg(&ssa)));
    assert!(ok(Command::new("cc")
        .arg("-o")
        .arg(&exe)
        .arg(&asm)
        .arg(&stub)));
    let run = Command::new(&exe).output().expect("run the harec program");
    String::from_utf8_lossy(&run.stdout).into_owned()
}

/// The clause by which the specification's outcome departs from harec's
/// where harec departs: its switch and match take the hint as their result
/// type and refuse a case not assignable to it, and its match takes the
/// one type of all its cases, never included, without the hint; its if and
/// for test the branches against the hint only until one is not assignable,
/// leaving a flexible constant in a later branch unpromoted; its result
/// type reduction keeps two null types and two flexible floats apart, and
/// lowers a flexible type beside never to its default type; and its parser
/// reads `return :` as a return without a value.
fn departure(c: &Case) -> Option<&'static str> {
    let construct = c.construct.name.as_str();
    if c.position.name == "return" && construct.starts_with("labeled") {
        return Some("6.7.51.5");
    }
    if c.in_loop {
        let shape = construct.split('-').next()?;
        return match (c.position.name, shape) {
            ("operand", _) => Some("6.10.1"),
            ("cast", "switch") => Some("6.7.45.10"),
            ("cast", "match") => Some("6.7.46.12"),
            ("cast", "for") if construct == "for-value-last-break" => Some("6.7.44.19"),
            ("cast", "if" | "for") => Some("6.10.1"),
            _ => None,
        };
    }
    match construct {
        "if-operand-first" => Some("6.7.43.11"),
        "for-operand" => Some("6.7.44.19"),
        "switch" | "switch-operand" => Some("6.7.45.10"),
        "match" | "match-operand" => Some("6.7.46.12"),
        "labeled-yield" if matches!(c.kind.name, "null" | "float") => Some("6.10.1"),
        _ => None,
    }
}

fn outcome(o: &Outcomes, on: &[bool], i: usize) -> String {
    if on[i] {
        o[&i].clone()
    } else {
        String::from("refused")
    }
}

struct Row {
    spec: String,
    harec: String,
}

const TABLE: &str = "type_hints.txt";

fn read_table(path: &Path) -> BTreeMap<String, Row> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split("; ").collect();
            let key = f.get(..4)?.join("; ");
            let spec = f.get(4)?.strip_prefix("spec ")?.to_string();
            let harec = f.get(5)?.strip_prefix("harec ")?.to_string();
            Some((key, Row { spec, harec }))
        })
        .collect()
}

fn write_table(path: &Path, all: &[Case], rows: &BTreeMap<String, Row>) {
    let mut s = String::from(
        "# position; construct; constant kind; hint; specification's outcome; harec's outcome[; clause]\n\
         # An outcome is `refused`, `aborts`, `no value`, `not run`, or the member of any_t the\n\
         # result assigns to, its size and bits.\n",
    );
    for (name, text) in CONSTRUCTS {
        let _ = writeln!(s, "# construct {name}: {text}");
    }
    for (shape, texts) in LONE_SHAPES {
        for (placement, text) in PLACEMENTS.iter().zip(texts) {
            let _ = writeln!(s, "# construct {shape}-{placement}-$X: {text}");
        }
    }
    for (name, x) in NEVERS {
        let _ = writeln!(s, "# $X {name}: {x}");
    }
    for p in POSITIONS {
        let _ = writeln!(s, "# position {}: {} {}", p.name, p.top, p.body);
    }
    for c in all {
        let key = c.key();
        let r = &rows[&key];
        let _ = write!(s, "{key}; spec {}; harec {}", r.spec, r.harec);
        if r.spec != r.harec {
            let clause = departure(c).unwrap_or("unexplained");
            let _ = write!(s, "; {clause}");
        }
        s.push('\n');
    }
    std::fs::write(path, s).expect("write the table");
}

#[test]
fn cli_hare_type_hints_follow_the_specification() {
    let prelude = prelude();
    let refused = badc_refused(&prelude).unwrap_or_default();
    assert!(refused.is_empty(), "the prelude is refused at {refused:?}");
    let all = cases();
    let dir = temp_dir("type_hints");
    let on = accepted(&prelude, &all, &badc_refused);
    let o0 = run_all(&prelude, &all, &on, &|src| run_badc(&dir, &[], src));
    let o1 = run_all(&prelude, &all, &on, &|src| run_badc(&dir, &["-O"], src));
    let mut failures = Vec::new();
    for i in (0..all.len()).filter(|&i| on[i] && o0[&i] != o1[&i]) {
        failures.push(format!("{}: -O0 {}, -O {}", all[i].key(), o0[&i], o1[&i]));
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/cli_hare_smoke")
        .join(TABLE);
    let mut rows = read_table(&path);
    let update = std::env::var_os("BADC_HINT_UPDATE").is_some();
    let harec = std::env::var_os("BADC_HAREC_REF").map(|r| {
        let r = PathBuf::from(r);
        let check = |src: &str| harec_refused(&r, &dir, src);
        let hon = accepted(&prelude, &all, &check);
        // A construct without a value is only checked: for a cast of an if
        // or for without one, harec 0.26.3 emits a store QBE refuses (TODO(#3323)).
        let runs: Vec<bool> = all
            .iter()
            .zip(&hon)
            .map(|(c, &on)| on && c.construct.runs)
            .collect();
        let mut got = run_all(&prelude, &all, &runs, &|src| run_harec(&r, &dir, src));
        for i in (0..all.len()).filter(|&i| hon[i] && !runs[i]) {
            got.insert(i, String::from("not run"));
        }
        (hon, got)
    });
    for (i, c) in all.iter().enumerate() {
        let key = c.key();
        let badc = outcome(&o0, &on, i);
        let h = harec.as_ref().map(|(hon, got)| outcome(got, hon, i));
        if update {
            let old = rows.get(&key).map(|r| r.harec.clone());
            let harec = h.or(old).unwrap_or_else(|| String::from("unknown"));
            rows.insert(key, Row { spec: badc, harec });
            continue;
        }
        let Some(row) = rows.get(&key) else {
            failures.push(format!("{key}: not in {TABLE}"));
            continue;
        };
        if badc != row.spec {
            failures.push(format!(
                "{key}: badc {badc}, the specification {}",
                row.spec
            ));
        }
        if let Some(h) = h
            && h != row.harec
        {
            failures.push(format!("{key}: harec {h}, the table {}", row.harec));
        }
    }
    if update {
        write_table(&path, &all, &rows);
    }
    for c in &all {
        let r = &rows[&c.key()];
        if r.spec != r.harec && departure(c).is_none() {
            failures.push(format!(
                "{}: the specification {} and harec {} differ by no named clause",
                c.key(),
                r.spec,
                r.harec
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} cases, {} failures:\n{}",
        all.len(),
        failures.len(),
        failures.join("\n")
    );
}
