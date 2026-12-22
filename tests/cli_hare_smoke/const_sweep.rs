//! Each operator and cast on the edge values of each Hare scalar type,
//! flexible constants included, evaluated as a `def`, as a global initializer
//! and at run time without and with `-O`. They agree when they give equal
//! bits, or when the constant is refused where the specification makes the
//! operation an error: an integer division or modulus by zero, or one whose
//! signed result is outside its type (6.7.37.4), whose run-time form is
//! undefined and is not run. `const_sweep_divergences_<arch>.txt` lists the
//! cases that do not agree on the host's architecture; `BADC_SWEEP_UPDATE=1`
//! rewrites it. With `BADC_HAREC_REF` naming a directory holding `harec` and
//! `qbe` for an `aarch64-darwin` host, the cases harec compiles are also built
//! by harec, QBE and `cc` and compared with badc's run without `-O`, against
//! `const_sweep_harec.txt`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{badc_bin, temp_dir};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Signed,
    Unsigned,
    Float,
    Bool,
    Rune,
    Enum,
    /// A flexible integer or float constant, written in place.
    Flex,
}

struct Ty {
    /// The name of the edge constants and run-time operands.
    id: &'static str,
    /// The Hare type; a flexible constant's result is declared as this type.
    hare: &'static str,
    kind: Kind,
    /// Constant expressions of the type, with the integer each denotes.
    edges: &'static [(&'static str, i128)],
}

const I64_MIN: i128 = i64::MIN as i128;

const TYPES: &[Ty] = &[
    Ty {
        id: "i8",
        hare: "i8",
        kind: Kind::Signed,
        edges: &[("-128", -128), ("-1", -1), ("0", 0), ("1", 1), ("127", 127)],
    },
    Ty {
        id: "i16",
        hare: "i16",
        kind: Kind::Signed,
        edges: &[
            ("-32768", -32768),
            ("-1", -1),
            ("0", 0),
            ("1", 1),
            ("32767", 32767),
        ],
    },
    Ty {
        id: "i32",
        hare: "i32",
        kind: Kind::Signed,
        edges: &[
            ("-2147483648", -2147483648),
            ("-1", -1),
            ("0", 0),
            ("1", 1),
            ("2147483647", 2147483647),
        ],
    },
    Ty {
        id: "i64",
        hare: "i64",
        kind: Kind::Signed,
        edges: &[
            ("-9223372036854775807 - 1", I64_MIN),
            ("-1", -1),
            ("0", 0),
            ("1", 1),
            ("9223372036854775807", i64::MAX as i128),
        ],
    },
    Ty {
        id: "int",
        hare: "int",
        kind: Kind::Signed,
        edges: &[
            ("-2147483648", -2147483648),
            ("-1", -1),
            ("0", 0),
            ("2147483647", 2147483647),
        ],
    },
    Ty {
        id: "u8",
        hare: "u8",
        kind: Kind::Unsigned,
        edges: &[("0", 0), ("1", 1), ("128", 128), ("255", 255)],
    },
    Ty {
        id: "u16",
        hare: "u16",
        kind: Kind::Unsigned,
        edges: &[("0", 0), ("1", 1), ("32768", 32768), ("65535", 65535)],
    },
    Ty {
        id: "u32",
        hare: "u32",
        kind: Kind::Unsigned,
        edges: &[
            ("0", 0),
            ("1", 1),
            ("2147483648", 2147483648),
            ("4294967295", 4294967295),
        ],
    },
    Ty {
        id: "u64",
        hare: "u64",
        kind: Kind::Unsigned,
        edges: &[
            ("0", 0),
            ("1", 1),
            ("9223372036854775808", 1 << 63),
            ("18446744073709551615", u64::MAX as i128),
        ],
    },
    Ty {
        id: "uint",
        hare: "uint",
        kind: Kind::Unsigned,
        edges: &[("0", 0), ("1", 1), ("4294967295", 4294967295)],
    },
    Ty {
        id: "size",
        hare: "size",
        kind: Kind::Unsigned,
        edges: &[
            ("0", 0),
            ("1", 1),
            ("18446744073709551615", u64::MAX as i128),
        ],
    },
    Ty {
        id: "uintptr",
        hare: "uintptr",
        kind: Kind::Unsigned,
        edges: &[
            ("0", 0),
            ("1", 1),
            ("18446744073709551615u64: uintptr", u64::MAX as i128),
        ],
    },
    Ty {
        id: "f32",
        hare: "f32",
        kind: Kind::Float,
        edges: &[
            ("0.0", 0),
            ("-0.0", 0),
            ("1.0", 0),
            ("-1.0", 0),
            ("0.1", 0),
            ("16777217.0", 0),
            ("3.4028234e38", 0),
            ("1.0 / 0.0", 0),
            ("-1.0 / 0.0", 0),
            ("0.0 / 0.0", 0),
        ],
    },
    Ty {
        id: "f64",
        hare: "f64",
        kind: Kind::Float,
        edges: &[
            ("0.0", 0),
            ("-0.0", 0),
            ("1.0", 0),
            ("-1.0", 0),
            ("0.1", 0),
            ("1.0e19", 0),
            ("1.7976931348623157e308", 0),
            ("1.0 / 0.0", 0),
            ("-1.0 / 0.0", 0),
            ("0.0 / 0.0", 0),
        ],
    },
    Ty {
        id: "bool",
        hare: "bool",
        kind: Kind::Bool,
        edges: &[("false", 0), ("true", 1)],
    },
    Ty {
        id: "rune",
        hare: "rune",
        kind: Kind::Rune,
        edges: &[("'\\0'", 0), ("'a'", 97), ("'\\U0010ffff'", 0x10ffff)],
    },
    Ty {
        id: "e",
        hare: "e",
        kind: Kind::Enum,
        edges: &[("e::A", 0), ("e::B", 1), ("e::C", 255)],
    },
    Ty {
        id: "iconst",
        hare: "i64",
        kind: Kind::Flex,
        edges: &[
            ("0", 0),
            ("1", 1),
            ("-1", -1),
            ("255", 255),
            ("2147483648", 2147483648),
            ("9223372036854775807", i64::MAX as i128),
        ],
    },
    Ty {
        id: "fconst",
        hare: "f64",
        kind: Kind::Flex,
        edges: &[("0.5", 0), ("1.0e300", 0)],
    },
    // Shift amounts, as typed operands and as flexible constants.
    Ty {
        id: "amt_u8",
        hare: "u8",
        kind: Kind::Unsigned,
        edges: &[
            ("0", 0),
            ("1", 1),
            ("7", 7),
            ("8", 8),
            ("31", 31),
            ("32", 32),
            ("63", 63),
            ("64", 64),
            ("65", 65),
        ],
    },
    Ty {
        id: "amt_i32",
        hare: "i32",
        kind: Kind::Signed,
        edges: &[("-1", -1), ("1", 1), ("8", 8), ("32", 32), ("64", 64)],
    },
    Ty {
        id: "amt_iconst",
        hare: "i64",
        kind: Kind::Flex,
        edges: &[
            ("0", 0),
            ("1", 1),
            ("8", 8),
            ("31", 31),
            ("32", 32),
            ("63", 63),
            ("64", 64),
        ],
    },
];

fn ty(id: &str) -> usize {
    TYPES.iter().position(|t| t.id == id).expect("type")
}

fn is_int(t: usize) -> bool {
    matches!(TYPES[t].kind, Kind::Signed | Kind::Unsigned | Kind::Enum)
        || (TYPES[t].kind == Kind::Flex && TYPES[t].hare == "i64")
}

const ARITH: &[&str] = &["+", "-", "*", "/", "%", "&", "|", "^"];
const RELATION: &[&str] = &["==", "!=", "<", "<=", ">", ">="];
const LOGICAL: &[&str] = &["&&", "||", "^^"];
const SHIFT: &[&str] = &["<<", ">>"];
const UNARY: &[&str] = &["-", "~", "!"];

/// One evaluation of `expr` over `a` (and `b`), operands given as (type,
/// edge), declared as a value of type `res`.
struct Case {
    expr: String,
    x: (usize, usize),
    y: Option<(usize, usize)>,
    res: usize,
    /// The specification makes the constant an error and the run-time form
    /// undefined.
    lang_error: bool,
}

impl Case {
    fn operand(&self, (t, e): (usize, usize), run: &str) -> String {
        if TYPES[t].kind == Kind::Flex {
            format!("({})", TYPES[t].edges[e].0)
        } else if run.is_empty() {
            edge_name(t, e)
        } else {
            format!("{run}_{}", TYPES[t].id)
        }
    }

    fn with(&self, a: &str, b: &str) -> String {
        self.expr.replace("{a}", a).replace("{b}", b)
    }

    fn const_expr(&self) -> String {
        let b = self.y.map(|y| self.operand(y, "")).unwrap_or_default();
        self.with(&self.operand(self.x, ""), &b)
    }

    fn run_expr(&self) -> String {
        let b = self.y.map(|y| self.operand(y, "B")).unwrap_or_default();
        self.with(&self.operand(self.x, "A"), &b)
    }

    /// The case as source, with the edge values in place and their types.
    fn key(&self) -> String {
        let show = |(t, e): (usize, usize)| match TYPES[t].kind {
            Kind::Flex => TYPES[t].edges[e].0.to_string(),
            _ => format!("({}: {})", TYPES[t].edges[e].0, TYPES[t].hare),
        };
        let b = self.y.map(show).unwrap_or_default();
        format!("{}: {}", self.with(&show(self.x), &b), TYPES[self.res].hare)
    }

    /// The run-time assignments of the operands.
    fn operands_init(&self) -> String {
        let mut s = String::new();
        for (p, o) in [("A", Some(self.x)), ("B", self.y)] {
            if let Some((t, e)) = o
                && TYPES[t].kind != Kind::Flex
            {
                let _ = write!(s, "{p}_{} = {}; ", TYPES[t].id, edge_name(t, e));
            }
        }
        s
    }
}

fn edge_name(t: usize, e: usize) -> String {
    format!("E_{}_{e}", TYPES[t].id)
}

/// `x op y`: typed bool for a relation, as the typed operand otherwise.
fn binary(x: (usize, usize), y: (usize, usize), op: &str) -> Case {
    let res = if RELATION.contains(&op) || LOGICAL.contains(&op) {
        ty("bool")
    } else if TYPES[x.0].kind != Kind::Flex || SHIFT.contains(&op) {
        x.0
    } else {
        y.0
    };
    let lang_error = matches!(op, "/" | "%") && is_int(x.0) && is_int(y.0) && {
        let (a, b) = (TYPES[x.0].edges[x.1].1, TYPES[y.0].edges[y.1].1);
        let signed = matches!(TYPES[res].kind, Kind::Signed | Kind::Flex);
        let min = match TYPES[res].hare {
            "i8" => -128,
            "i16" => -32768,
            "i32" | "int" => -2147483648,
            _ => I64_MIN,
        };
        b == 0 || (signed && a == min && b == -1)
    };
    Case {
        expr: format!("{{a}} {op} {{b}}"),
        x,
        y: Some(y),
        res,
        lang_error,
    }
}

fn edges(t: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..TYPES[t].edges.len()).map(move |e| (t, e))
}

fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    let operand = |flex: bool| {
        (0..TYPES.len())
            .filter(move |&t| {
                !TYPES[t].id.starts_with("amt_") && (TYPES[t].kind == Kind::Flex) == flex
            })
            .collect::<Vec<_>>()
    };
    let (typed, flex) = (operand(false), operand(true));
    let all_ops = || ARITH.iter().chain(RELATION).chain(LOGICAL);
    // Every operator on every pair of edge values of one type.
    for &t in typed.iter().chain(&flex) {
        for x in edges(t) {
            for y in edges(t) {
                out.extend(all_ops().map(|op| binary(x, y, op)));
            }
        }
    }
    // A flexible constant with each typed operand, on either side.
    for &f in &flex {
        for &t in &typed {
            for x in edges(f) {
                let y = (t, TYPES[t].edges.len() - 1);
                for op in ARITH.iter().chain(RELATION) {
                    out.push(binary(x, y, op));
                    out.push(binary(y, x, op));
                }
            }
        }
    }
    // Shifts of each integer by each amount, typed and flexible.
    let amounts = [ty("amt_u8"), ty("amt_i32"), ty("amt_iconst")];
    for &t in typed.iter().filter(|&&t| is_int(t)) {
        let n = TYPES[t].edges.len();
        for x in [(t, 1), (t, n - 1)] {
            for &a in &amounts {
                for y in edges(a) {
                    out.extend(SHIFT.iter().map(|op| binary(x, y, op)));
                }
            }
        }
    }
    // The unary operators and the casts to each scalar type.
    for &t in typed.iter().chain(&flex) {
        for x in edges(t) {
            for u in UNARY {
                out.push(Case {
                    expr: format!("{u}{{a}}"),
                    x,
                    y: None,
                    res: if *u == "!" { ty("bool") } else { t },
                    lang_error: false,
                });
            }
            for &to in &typed {
                out.push(Case {
                    expr: format!("{{a}}: {}", TYPES[to].hare),
                    x,
                    y: None,
                    res: to,
                    lang_error: false,
                });
            }
        }
    }
    out
}

fn prelude() -> String {
    let mut s = String::from(
        "type e = enum u8 { A = 0, B = 1, C = 255 };\n\
         @symbol(\"putchar\") fn putchar(c: int) int;\n\
         @symbol(\"fflush\") fn fflush(f: nullable *opaque) int;\n",
    );
    for (t, ty) in TYPES.iter().enumerate() {
        if ty.kind == Kind::Flex {
            continue;
        }
        for (e, (text, _)) in ty.edges.iter().enumerate() {
            let _ = writeln!(s, "def {}: {} = {text};", edge_name(t, e), ty.hare);
        }
        let _ = writeln!(
            s,
            "let A_{0}: {1} = {2};\nlet B_{0}: {1} = {2};",
            ty.id,
            ty.hare,
            edge_name(t, 0)
        );
    }
    s.push_str(
        "fn hex(v: u64) void = {\n\
         \tlet d: [16]u8 = [0...];\n\tlet n = 0z;\n\tlet w = v;\n\
         \tfor (true) {\n\t\tlet x = (w & 15): u8;\n\
         \t\td[n] = if (x < 10) x + 48 else x + 87;\n\
         \t\tn += 1;\n\t\tw >>= 4;\n\t\tif (w == 0) break;\n\t};\n\
         \tfor (n > 0) {\n\t\tn -= 1;\n\t\tputchar(d[n]: int);\n\t};\n};\n\
         fn out(i: u64, r: u64, k: (u64 | void), g: (u64 | void)) void = {\n\
         \thex(i);\n\tputchar(32);\n\thex(r);\n\
         \tmatch (k) {\n\tcase let v: u64 =>\n\t\tputchar(32);\n\t\thex(v);\n\tcase void => void;\n\t};\n\
         \tmatch (g) {\n\tcase let v: u64 =>\n\t\tputchar(32);\n\t\thex(v);\n\tcase void => void;\n\t};\n\
         \tputchar(10);\n};\n",
    );
    s
}

/// The bits of `v`, an lvalue of type `t`, as a u64.
fn bits(v: &str, t: usize) -> String {
    match TYPES[t].hare {
        "f32" => format!("*(&{v}: *u32): u64"),
        "f64" => format!("*(&{v}: *u64)"),
        "bool" => format!("(if ({v}) 1u64 else 0u64)"),
        "rune" => format!("{v}: u32: u64"),
        "e" => format!("{v}: u8: u64"),
        "i8" | "i16" | "i32" | "i64" | "int" => format!("{v}: i64: u64"),
        _ => format!("{v}: u64"),
    }
}

/// Which forms of each case the checker accepts.
#[derive(Clone, Copy, Default)]
struct Forms {
    def: bool,
    global: bool,
    run: bool,
}

/// The checking module, with the forms `on` holds: line `3 * i + k` after
/// the prelude declares case `i`'s `def` (k = 0), its global (1) or its
/// run-time form (2), or is empty.
fn check_module(prelude: &str, all: &[Case], on: &[bool]) -> (String, usize) {
    let mut s = String::from(prelude);
    let first = s.lines().count() + 1;
    for (i, c) in all.iter().enumerate() {
        let r = TYPES[c.res].hare;
        let k = c.const_expr();
        let forms = [
            format!("def K{i}: {r} = {k};"),
            format!("let G{i}: {r} = {k};"),
            format!(
                "fn c{i}() void = {{ {}let r: {r} = {}; }};",
                c.operands_init(),
                c.run_expr()
            ),
        ];
        for (f, text) in forms.iter().enumerate() {
            let _ = writeln!(s, "{}", if on[3 * i + f] { text.as_str() } else { "" });
        }
    }
    (s, first)
}

/// The lines of a module a checker refuses, or None when it stops without
/// a diagnostic.
type Checker<'a> = &'a dyn Fn(&str) -> Option<BTreeSet<usize>>;

pub(super) fn badc_refused(src: &str) -> Option<BTreeSet<usize>> {
    let mut opts = badc::hare::CheckOptions::new(badc::Target::host());
    opts.read_env_tds = false;
    opts.max_errors = usize::MAX;
    Some(
        match badc::hare::parse_and_check(&[("sweep.ha", src)], opts) {
            Ok(_) => BTreeSet::new(),
            Err(e) => core::iter::once(&e)
                .chain(&e.extra)
                .map(|d| d.loc.line as usize)
                .collect(),
        },
    )
}

/// Removes the forms the checker refuses, or stops on, until it accepts
/// the rest.
fn accepted_forms(prelude: &str, all: &[Case], check: Checker<'_>) -> Vec<Forms> {
    let mut on = vec![true; 3 * all.len()];
    loop {
        let (src, first) = check_module(prelude, all, &on);
        let Some(lines) = check(&src) else {
            let live: Vec<usize> = (0..on.len()).filter(|&k| on[k]).collect();
            for k in stopping(prelude, all, &live, check) {
                on[k] = false;
            }
            continue;
        };
        if lines.is_empty() {
            return on
                .chunks(3)
                .map(|f| Forms {
                    def: f[0],
                    global: f[1],
                    run: f[2],
                })
                .collect();
        }
        for line in lines {
            let Some(k) = line.checked_sub(first) else {
                panic!("the prelude is refused at line {line}");
            };
            on[k] = false;
        }
    }
}

/// The forms among `forms` on which the checker stops, found by halving.
fn stopping(prelude: &str, all: &[Case], forms: &[usize], check: Checker<'_>) -> Vec<usize> {
    let mut on = vec![false; 3 * all.len()];
    for &k in forms {
        on[k] = true;
    }
    if check(&check_module(prelude, all, &on).0).is_some() {
        return Vec::new();
    }
    if forms.len() == 1 {
        return forms.to_vec();
    }
    let (a, b) = forms.split_at(forms.len() / 2);
    let mut out = stopping(prelude, all, a, check);
    out.extend(stopping(prelude, all, b, check));
    if out.is_empty() { forms.to_vec() } else { out }
}

/// The program printing, for each case with a run-time form, its result
/// and those of its constant forms, as `i r [k [g]]` in hexadecimal.
fn program(prelude: &str, all: &[Case], forms: &[Forms]) -> String {
    let mut s = String::from(prelude);
    let mut calls = String::new();
    for (i, (c, f)) in all.iter().zip(forms).enumerate() {
        if !f.run || c.lang_error {
            continue;
        }
        let r = TYPES[c.res].hare;
        let (mut k, mut g) = (String::from("void"), String::from("void"));
        if f.def {
            let _ = writeln!(s, "def K{i}: {r} = {};", c.const_expr());
        }
        if f.global {
            let _ = writeln!(s, "let G{i}: {r} = {};", c.const_expr());
            g = bits(&format!("G{i}"), c.res);
        }
        let _ = write!(
            s,
            "fn c{i}() void = {{ {}let r: {r} = {};",
            c.operands_init(),
            c.run_expr()
        );
        if f.def {
            let _ = write!(s, " let k: {r} = K{i};");
            k = bits("k", c.res);
        }
        let _ = writeln!(s, " out({i}, {}, {k}, {g}); }};", bits("r", c.res));
        let _ = writeln!(calls, "\tc{i}();");
    }
    let _ = write!(
        s,
        "export fn main() void = {{\n{calls}\tputchar(46);\n\tputchar(10);\n\tfflush(null);\n}};\n"
    );
    s
}

/// Each case's printed values.
fn parse_out(text: &str) -> BTreeMap<usize, Vec<u64>> {
    assert!(
        text.ends_with(".\n"),
        "the sweep program stopped: {}",
        text.lines().last().unwrap_or("")
    );
    text.lines()
        .filter_map(|l| {
            let mut v = l.split(' ').map(|w| u64::from_str_radix(w, 16));
            let i = v.next()?.ok()? as usize;
            Some((i, v.map(|w| w.expect("hex")).collect()))
        })
        .collect()
}

fn run_badc(dir: &Path, src: &str, flags: &[&str]) -> BTreeMap<usize, Vec<u64>> {
    let path = dir.join("sweep.ha");
    std::fs::write(&path, src).expect("write the sweep program");
    let out = Command::new(badc_bin())
        .args(["--hare", "--jit"])
        .args(flags)
        .arg(&path)
        .output()
        .expect("run badc");
    assert!(
        out.status.success(),
        "{flags:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    parse_out(&String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"))
}

/// The divergences of one run of the program.
fn compare(
    all: &[Case],
    forms: &[Forms],
    got: &BTreeMap<usize, Vec<u64>>,
    mode: &str,
    out: &mut BTreeSet<String>,
) {
    for (i, (c, f)) in all.iter().zip(forms).enumerate() {
        if !f.run || c.lang_error {
            continue;
        }
        let v = &got[&i];
        let mut what = Vec::new();
        if f.def && v[1] != v[0] {
            what.push(format!("def {:#x}", v[1]));
        }
        if f.global && v[v.len() - 1] != v[0] {
            what.push(format!("global {:#x}", v[v.len() - 1]));
        }
        if !what.is_empty() {
            out.insert(format!(
                "{} | run time {:#x} {mode}, {}",
                c.key(),
                v[0],
                what.join(", ")
            ));
        }
    }
}

/// The divergences that need no run: forms the checker treats apart.
fn acceptance(all: &[Case], forms: &[Forms], out: &mut BTreeSet<String>) {
    for (c, f) in all.iter().zip(forms) {
        let what = match (f.def, f.global, f.run, c.lang_error) {
            (true, _, _, true) => "constant accepted, the language defines an error",
            (false, _, true, false) => "constant refused, run-time form accepted",
            (true, _, false, false) => "constant accepted, run-time form refused",
            _ if f.def != f.global => "def and global initializer differ in acceptance",
            _ => continue,
        };
        out.insert(format!("{} | {what}", c.key()));
    }
}

fn hold(list: &str, actual: &BTreeSet<String>, cases: usize) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/cli_hare_smoke")
        .join(list);
    let text: String = actual.iter().map(|d| format!("{d}\n")).collect();
    if std::env::var_os("BADC_SWEEP_UPDATE").is_some() {
        std::fs::write(&path, text).expect("write the divergence list");
        eprintln!("{list}: {cases} cases, {} divergences", actual.len());
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    let expected: BTreeSet<&str> = expected.lines().collect();
    let added: Vec<_> = actual
        .iter()
        .filter(|d| !expected.contains(d.as_str()))
        .collect();
    let removed: Vec<_> = expected.iter().filter(|d| !actual.contains(**d)).collect();
    assert!(
        added.is_empty() && removed.is_empty(),
        "{list}: {cases} cases, {} divergences; new: {added:#?}\nno longer diverging (remove them): {removed:#?}",
        actual.len()
    );
}

#[test]
fn cli_hare_constant_and_run_time_evaluation_agree() {
    let prelude = prelude();
    let refused = badc_refused(&prelude).unwrap_or_default();
    assert!(
        refused.is_empty(),
        "the prelude is refused at {refused:?}:\n{prelude}"
    );
    let all = cases();
    let forms = accepted_forms(&prelude, &all, &badc_refused);
    let mut divergences = BTreeSet::new();
    acceptance(&all, &forms, &mut divergences);
    let src = program(&prelude, &all, &forms);
    if let Some(keep) = std::env::var_os("BADC_SWEEP_KEEP") {
        std::fs::write(keep, &src).expect("write the sweep program");
    }
    let dir = temp_dir("const_sweep");
    let mut o0 = BTreeMap::new();
    for (flags, mode) in [(&[][..], "-O0"), (&["-O"][..], "-O")] {
        let got = run_badc(&dir, &src, flags);
        compare(&all, &forms, &got, mode, &mut divergences);
        if mode == "-O0" {
            o0 = got;
        }
    }
    let arch = std::env::consts::ARCH;
    hold(
        &format!("const_sweep_divergences_{arch}.txt"),
        &divergences,
        all.len(),
    );
    if let Some(reference) = std::env::var_os("BADC_HAREC_REF") {
        let harec = harec_divergences(&PathBuf::from(reference), &dir, &prelude, &all, &forms, &o0);
        hold("const_sweep_harec.txt", &harec, all.len());
    }
}

/// The lines of `src` harec refuses, or None when it stops without one.
pub(super) fn harec_refused(reference: &Path, dir: &Path, src: &str) -> Option<BTreeSet<usize>> {
    let path = dir.join("harec_check.ha");
    std::fs::write(&path, src).expect("write");
    let out = Command::new(reference.join("harec"))
        .args(["-a", "aarch64-darwin", "-o"])
        .arg(dir.join("harec_check.ssa"))
        .arg(&path)
        .output()
        .expect("run harec");
    let lines: BTreeSet<usize> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.contains(": error: ") || l.contains(": syntax error: "))
        .filter_map(|l| l.split(':').nth(1)?.parse().ok())
        .collect();
    (out.status.success() || !lines.is_empty()).then_some(lines)
}

pub(super) const STUB: &str = "#include <stdlib.h>\n#include <string.h>\n\
void abort_fixed(void) __asm__(\"_rt.abort_fixed\");\nvoid abort_fixed(void) { abort(); }\n\
void abort_(void) __asm__(\"_rt.abort\");\nvoid abort_(void) { abort(); }\n\
void *rt_memcpy(void *d, const void *s, size_t n) __asm__(\"_rt.memcpy\");\n\
void *rt_memcpy(void *d, const void *s, size_t n) { return memcpy(d, s, n); }\n\
void *rt_memset(void *d, int c, size_t n) __asm__(\"_rt.memset\");\n\
void *rt_memset(void *d, int c, size_t n) { return memset(d, c, n); }\n";

/// The cases harec compiles whose constant or run-time result differs from
/// badc's without `-O`, and those whose acceptance differs.
fn harec_divergences(
    reference: &Path,
    dir: &Path,
    prelude: &str,
    all: &[Case],
    badc_forms: &[Forms],
    badc: &BTreeMap<usize, Vec<u64>>,
) -> BTreeSet<String> {
    let refused = |src: &str| harec_refused(reference, dir, src);
    let forms = accepted_forms(prelude, all, &refused);
    let mut out = BTreeSet::new();
    let both: Vec<Forms> = forms
        .iter()
        .zip(badc_forms)
        .map(|(h, b)| Forms {
            def: h.def && b.def,
            global: h.global && b.global,
            run: h.run && b.run,
        })
        .collect();
    let src = program(prelude, all, &both);
    let ha = dir.join("harec_sweep.ha");
    std::fs::write(&ha, &src).expect("write");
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
    let run = Command::new(&exe)
        .output()
        .expect("run the harec-built sweep");
    let got = parse_out(&String::from_utf8_lossy(&run.stdout));
    for (i, (c, (h, b))) in all.iter().zip(forms.iter().zip(badc_forms)).enumerate() {
        if h.def != b.def || h.run != b.run {
            out.insert(format!(
                "{} | harec {} the constant and {} the run-time form",
                c.key(),
                if h.def { "accepts" } else { "refuses" },
                if h.run { "accepts" } else { "refuses" }
            ));
        }
        let (Some(hv), Some(bv)) = (got.get(&i), badc.get(&i)) else {
            continue;
        };
        if hv[0] != bv[0] {
            out.insert(format!(
                "{} | harec run time {:#x}, badc {:#x}",
                c.key(),
                hv[0],
                bv[0]
            ));
        }
        if both[i].def && hv[1] != bv[1] {
            out.insert(format!(
                "{} | harec def {:#x}, badc {:#x}",
                c.key(),
                hv[1],
                bv[1]
            ));
        }
    }
    out
}
