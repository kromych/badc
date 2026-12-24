//! Each operator, conversion and set operation on the edge values of each
//! type, evaluated as a constant and at run time without and with `-O`. The
//! two agree when they give equal results, or when the constant is refused
//! where the run-time form traps or the language defines the result as an
//! error. `const_sweep_divergences.txt` lists the cases that do not agree;
//! `BADC_SWEEP_UPDATE=1` rewrites it.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::{TempDir, badc_bin, run_with_stdin};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Signed,
    Unsigned,
    Char,
    Bool,
    Enum,
    Subrange,
    Real32,
    Real64,
    Set,
}

struct Ty {
    name: &'static str,
    kind: Kind,
    /// Constant expressions of the type, with the value a real one rounds to.
    edges: &'static [(&'static str, f64)],
}

const TYPES: &[Ty] = &[
    Ty {
        name: "SHORTINT",
        kind: Kind::Signed,
        edges: &[
            ("MIN(SHORTINT)", 0.0),
            ("VAL(SHORTINT, -1)", 0.0),
            ("VAL(SHORTINT, 0)", 0.0),
            ("VAL(SHORTINT, 1)", 0.0),
            ("MAX(SHORTINT)", 0.0),
        ],
    },
    Ty {
        name: "SHORTCARD",
        kind: Kind::Unsigned,
        edges: &[
            ("MIN(SHORTCARD)", 0.0),
            ("VAL(SHORTCARD, 1)", 0.0),
            ("MAX(SHORTCARD)", 0.0),
        ],
    },
    Ty {
        name: "INTEGER",
        kind: Kind::Signed,
        edges: &[
            ("MIN(INTEGER)", 0.0),
            ("VAL(INTEGER, -1)", 0.0),
            ("VAL(INTEGER, 0)", 0.0),
            ("VAL(INTEGER, 1)", 0.0),
            ("MAX(INTEGER)", 0.0),
        ],
    },
    Ty {
        name: "CARDINAL",
        kind: Kind::Unsigned,
        edges: &[
            ("MIN(CARDINAL)", 0.0),
            ("VAL(CARDINAL, 1)", 0.0),
            ("VAL(CARDINAL, 2147483648)", 0.0),
            ("MAX(CARDINAL)", 0.0),
        ],
    },
    Ty {
        name: "LONGINT",
        kind: Kind::Signed,
        edges: &[
            ("MIN(LONGINT)", 0.0),
            ("VAL(LONGINT, -1)", 0.0),
            ("VAL(LONGINT, 0)", 0.0),
            ("VAL(LONGINT, 1)", 0.0),
            ("MAX(LONGINT)", 0.0),
        ],
    },
    Ty {
        name: "LONGCARD",
        kind: Kind::Unsigned,
        edges: &[
            ("MIN(LONGCARD)", 0.0),
            ("VAL(LONGCARD, 1)", 0.0),
            ("VAL(LONGCARD, 9223372036854775808)", 0.0),
            ("MAX(LONGCARD)", 0.0),
        ],
    },
    Ty {
        name: "CHAR",
        kind: Kind::Char,
        edges: &[
            ("0C", 0.0),
            ("101C", 0.0),
            ("177C", 0.0),
            ("200C", 0.0),
            ("377C", 0.0),
        ],
    },
    Ty {
        name: "BOOLEAN",
        kind: Kind::Bool,
        edges: &[("FALSE", 0.0), ("TRUE", 0.0)],
    },
    Ty {
        name: "E",
        kind: Kind::Enum,
        edges: &[("e0", 0.0), ("e1", 0.0), ("e2", 0.0)],
    },
    Ty {
        name: "S",
        kind: Kind::Subrange,
        edges: &[("VAL(S, 1)", 0.0), ("VAL(S, 10)", 0.0)],
    },
    Ty {
        name: "SHORTREAL",
        kind: Kind::Real32,
        edges: &[
            ("VAL(SHORTREAL, 0.0)", 0.0),
            ("VAL(SHORTREAL, 1.0)", 1.0),
            ("VAL(SHORTREAL, -1.0)", -1.0),
            ("VAL(SHORTREAL, 0.1)", 0.1),
            ("VAL(SHORTREAL, 16777217.0)", 16777217.0),
            ("MAX(SHORTREAL)", f32::MAX as f64),
        ],
    },
    Ty {
        name: "REAL",
        kind: Kind::Real64,
        edges: &[
            ("VAL(REAL, 0.0)", 0.0),
            ("VAL(REAL, 1.0)", 1.0),
            ("VAL(REAL, -1.0)", -1.0),
            ("VAL(REAL, 0.1)", 0.1),
            ("VAL(REAL, 1.0E308)", 1.0e308),
            ("MAX(REAL)", f64::MAX),
        ],
    },
    Ty {
        name: "LONGREAL",
        kind: Kind::Real64,
        edges: &[
            ("VAL(LONGREAL, 0.0)", 0.0),
            ("VAL(LONGREAL, 1.0)", 1.0),
            ("VAL(LONGREAL, -1.0)", -1.0),
            ("VAL(LONGREAL, 0.1)", 0.1),
            ("VAL(LONGREAL, 1.0E308)", 1.0e308),
            ("MAX(LONGREAL)", f64::MAX),
        ],
    },
    Ty {
        name: "BITSET",
        kind: Kind::Set,
        edges: &[
            ("BITSET{}", 0.0),
            ("BITSET{0}", 0.0),
            ("BITSET{31}", 0.0),
            ("BITSET{0..31}", 0.0),
        ],
    },
];

fn ty(name: &str) -> usize {
    TYPES.iter().position(|t| t.name == name).expect("type")
}

/// One evaluation: `expr` over `a` (and `b`), operands of types `x` and `y`,
/// giving a value of type `res`.
struct Case {
    expr: String,
    x: (usize, usize),
    y: Option<(usize, usize)>,
    res: usize,
    /// The language defines the result as an error, whether or not the
    /// run-time form traps: a real result outside its type.
    lang_error: bool,
}

impl Case {
    fn edge_name(t: usize, e: usize) -> String {
        format!("{}_{e}", TYPES[t].name)
    }

    fn with(&self, a: &str, b: &str) -> String {
        self.expr.replace("{a}", a).replace("{b}", b)
    }

    fn const_expr(&self) -> String {
        let b = self
            .y
            .map(|(t, e)| Self::edge_name(t, e))
            .unwrap_or_default();
        self.with(&Self::edge_name(self.x.0, self.x.1), &b)
    }

    fn key(&self) -> String {
        let b = self.y.map(|(t, e)| TYPES[t].edges[e].0).unwrap_or("");
        self.with(TYPES[self.x.0].edges[self.x.1].0, b)
    }

    fn run_expr(&self) -> String {
        let b = self
            .y
            .map(|(t, _)| format!("b_{}", TYPES[t].name))
            .unwrap_or_default();
        self.with(&format!("a_{}", TYPES[self.x.0].name), &b)
    }
}

fn real_value(t: usize, e: usize) -> f64 {
    let v = TYPES[t].edges[e].1;
    if TYPES[t].kind == Kind::Real32 {
        v as f32 as f64
    } else {
        v
    }
}

/// Whether a real operation's exact result lies outside the type `res`.
fn real_out_of_range(v: f64, res: usize) -> bool {
    match TYPES[res].kind {
        Kind::Real32 => !v.is_finite() || v.abs() > f32::MAX as f64,
        _ => !v.is_finite(),
    }
}

const BINARY: &[&str] = &[
    "+", "-", "*", "/", "DIV", "MOD", "REM", "AND", "OR", "=", "#", "<", "<=", ">", ">=", "IN",
];
const UNARY: &[&str] = &[
    "-{a}", "+{a}", "NOT {a}", "ABS({a})", "ODD({a})", "CAP({a})",
];

/// The type arithmetic on a value of type `t` gives: a subrange's host type.
fn host(t: usize) -> usize {
    if TYPES[t].kind == Kind::Subrange {
        ty("INTEGER")
    } else {
        t
    }
}

/// `x op y`, typed BOOLEAN for a relation and as `x`'s host type otherwise.
fn binary(x: (usize, usize), y: (usize, usize), op: &str) -> Case {
    let relation = matches!(op, "=" | "#" | "<" | "<=" | ">" | ">=" | "IN");
    let real = matches!(TYPES[x.0].kind, Kind::Real32 | Kind::Real64);
    let lang_error = real && x.0 == y.0 && matches!(op, "+" | "-" | "*" | "/") && {
        let (a, b) = (real_value(x.0, x.1), real_value(y.0, y.1));
        let v = match op {
            "+" => a + b,
            "-" => a - b,
            "*" => a * b,
            _ => a / b,
        };
        real_out_of_range(v, x.0)
    };
    Case {
        expr: format!("{{a}} {op} {{b}}"),
        x,
        y: Some(y),
        res: if relation { ty("BOOLEAN") } else { host(x.0) },
        lang_error,
    }
}

/// Every operator on every pair of edge values of one type, and on one
/// value each of two types.
fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    let all = |t: usize| (0..TYPES[t].edges.len()).map(move |e| (t, e));
    for t in 0..TYPES.len() {
        for x in all(t) {
            for y in all(t) {
                out.extend(BINARY.iter().map(|op| binary(x, y, op)));
            }
            for u in UNARY {
                let res = match *u {
                    "ODD({a})" => ty("BOOLEAN"),
                    _ => host(t),
                };
                out.push(Case {
                    expr: u.to_string(),
                    x,
                    y: None,
                    res,
                    lang_error: false,
                });
            }
        }
        for (u, other) in TYPES.iter().enumerate().filter(|&(u, _)| u != t) {
            let last = (u, other.edges.len() - 1);
            out.extend(BINARY.iter().map(|op| binary((t, 1), last, op)));
        }
    }
    conversions(&mut out);
    out
}

fn conversions(out: &mut Vec<Case>) {
    use Kind::*;
    let sources: Vec<(usize, usize)> = (0..TYPES.len())
        .filter(|&t| !matches!(TYPES[t].kind, Set | Subrange))
        .flat_map(|t| (0..TYPES[t].edges.len()).map(move |e| (t, e)))
        .collect();
    let push = |out: &mut Vec<Case>, expr: String, x: (usize, usize), res: usize| {
        let lang_error = matches!(TYPES[x.0].kind, Real32 | Real64)
            && matches!(TYPES[res].kind, Real32 | Real64)
            && real_out_of_range(real_value(x.0, x.1), res);
        out.push(Case {
            expr,
            x,
            y: None,
            res,
            lang_error,
        });
    };
    for &x in &sources {
        let k = TYPES[x.0].kind;
        for (t, target) in TYPES.iter().enumerate() {
            if target.kind != Set {
                push(out, format!("VAL({}, {{a}})", target.name), x, t);
            }
        }
        if matches!(k, Signed | Unsigned) {
            push(out, "CHR({a})".to_string(), x, ty("CHAR"));
        }
        if !matches!(k, Real32 | Real64) {
            push(out, "ORD({a})".to_string(), x, ty("CARDINAL"));
        }
        push(out, "INT({a})".to_string(), x, ty("INTEGER"));
        if matches!(k, Signed | Unsigned | Real32 | Real64) {
            push(out, "FLOAT({a})".to_string(), x, ty("REAL"));
            push(out, "LFLOAT({a})".to_string(), x, ty("LONGREAL"));
        }
        if matches!(k, Real32 | Real64) {
            push(out, "TRUNC({a})".to_string(), x, ty("LONGINT"));
        }
    }
    let groups: [&[&str]; 3] = [
        &["SHORTINT", "SHORTCARD", "CHAR"],
        &["INTEGER", "CARDINAL", "SHORTREAL", "BITSET"],
        &["LONGINT", "LONGCARD", "REAL", "LONGREAL"],
    ];
    for group in groups {
        for from in group {
            let f = ty(from);
            for to in group.iter().filter(|&&to| to != *from) {
                for e in 0..TYPES[f].edges.len() {
                    push(out, format!("CAST({to}, {{a}})"), (f, e), ty(to));
                }
            }
        }
    }
}

fn prelude() -> String {
    let mut s = String::from("TYPE E = (e0, e1, e2); S = [1..10];\nCONST\n");
    for (t, ty) in TYPES.iter().enumerate() {
        for (e, (text, _)) in ty.edges.iter().enumerate() {
            let _ = writeln!(s, "  {} = {text};", Case::edge_name(t, e));
        }
    }
    s
}

fn accepted(src: &str) -> bool {
    badc::m2::parse(src).is_ok_and(|u| badc::m2::analyze_unit(&u).is_ok())
}

/// `v`, a value of type `t`, as the LONGCARD holding its bits.
fn bits(v: &str, t: usize) -> String {
    match TYPES[t].kind {
        Kind::Signed => format!("CAST(LONGCARD, VAL(LONGINT, {v}))"),
        Kind::Unsigned => format!("VAL(LONGCARD, {v})"),
        Kind::Real32 | Kind::Set => format!("VAL(LONGCARD, CAST(CARDINAL, {v}))"),
        Kind::Real64 => format!("CAST(LONGCARD, {v})"),
        _ => format!("VAL(LONGCARD, ORD({v}))"),
    }
}

const CHUNK: usize = 200;

/// The program evaluating `cases` at run time; a case with `Some(k)` also
/// assigns the constant `k` and reports when the two differ.
fn program(prelude: &str, cases: &[(usize, &Case, bool)]) -> String {
    let mut s = String::from(
        "MODULE Sweep;\nIMPORT M2EXCEPTION;\nFROM SYSTEM IMPORT CAST;\n\
         FROM STextIO IMPORT WriteString, WriteChar, WriteLn;\n\
         FROM SWholeIO IMPORT WriteCard;\n",
    );
    s.push_str(prelude);
    for &(i, c, with_const) in cases {
        if with_const {
            let _ = writeln!(s, "  k{i} = {};", c.const_expr());
        }
    }
    s.push_str("VAR\n");
    for t in TYPES {
        let n = t.name;
        let _ = writeln!(s, "  a_{n}, b_{n}, r_{n}, k_{n}: {n};");
    }
    s.push_str(
        "PROCEDURE Hex(v: LONGCARD);\nVAR d: ARRAY [0..15] OF CHAR; n: CARDINAL;\nBEGIN\n\
         n := 0;\n  REPEAT d[n] := CHR(VAL(CARDINAL, v MOD 16) + (ORD('0')));\n\
         IF d[n] > '9' THEN d[n] := CHR(ORD(d[n]) + 7) END;\n\
         v := v DIV 16; INC(n)\n  UNTIL v = 0;\n\
         REPEAT DEC(n); WriteChar(d[n]) UNTIL n = 0\nEND Hex;\n\
         PROCEDURE Out(i: CARDINAL; r, k: LONGCARD);\nBEGIN\n\
         IF r # k THEN WriteCard(i, 0); WriteString(' d '); Hex(r); WriteChar(' '); Hex(k); WriteLn END\n\
         END Out;\n\
         PROCEDURE Val(i: CARDINAL; r: LONGCARD);\nBEGIN\n\
         WriteCard(i, 0); WriteString(' v '); Hex(r); WriteLn\nEND Val;\n",
    );
    for (n, chunk) in cases.chunks(CHUNK).enumerate() {
        let _ = writeln!(s, "PROCEDURE Run{n}(i: CARDINAL);\nBEGIN\n  CASE i OF");
        for &(i, c, with_const) in chunk {
            let (xt, rt) = (TYPES[c.x.0].name, TYPES[c.res].name);
            let _ = write!(s, "  | {i}: a_{xt} := {};", Case::edge_name(c.x.0, c.x.1));
            if let Some((t, e)) = c.y {
                let _ = write!(s, " b_{} := {};", TYPES[t].name, Case::edge_name(t, e));
            }
            let _ = write!(s, " r_{rt} := {};", c.run_expr());
            if with_const {
                let _ = writeln!(
                    s,
                    " k_{rt} := k{i}; Out(i, {}, {})",
                    bits(&format!("r_{rt}"), c.res),
                    bits(&format!("k_{rt}"), c.res)
                );
            } else {
                let _ = writeln!(s, " Val(i, {})", bits(&format!("r_{rt}"), c.res));
            }
        }
        let _ = writeln!(
            s,
            "  ELSE\n  END\nEXCEPT\n  WriteCard(i, 0); WriteString(' t'); WriteLn; RETURN\nEND Run{n};"
        );
    }
    s.push_str("VAR i: CARDINAL;\nBEGIN\n");
    let _ = writeln!(s, "  FOR i := 0 TO {} DO", cases.len().saturating_sub(1));
    for n in 0..cases.len().div_ceil(CHUNK) {
        let _ = writeln!(s, "    IF i DIV {CHUNK} = {n} THEN Run{n}(i) END;");
    }
    s.push_str("  END;\n  WriteString('done'); WriteLn\nEND Sweep.\n");
    s
}

/// Each case's run-time outcome under `flags`: `t` for a trap, `d` for a
/// value other than the constant's, `v` for a value of a case without one.
fn run(dir: &TempDir, src: &str, flags: &[&str], n: usize) -> Vec<Option<char>> {
    let path = dir.write("Sweep.mod", src);
    let mut args = flags.to_vec();
    args.extend(["--jit", path.to_str().unwrap()]);
    let out = run_with_stdin(badc_bin(), &args, "");
    let text = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert!(
        text.ends_with("done\n"),
        "{flags:?}: {}\n{}",
        String::from_utf8_lossy(&out.stderr),
        text.lines().rev().take(5).collect::<Vec<_>>().join("\n")
    );
    let mut res = vec![None; n];
    for line in text.lines() {
        let mut it = line.split(' ');
        if let (Some(i), Some(tag)) = (it.next(), it.next())
            && let Ok(i) = i.parse::<usize>()
        {
            res[i] = tag.chars().next();
        }
    }
    res
}

#[test]
fn cli_modula2_constant_and_run_time_evaluation_agree() {
    let prelude = prelude();
    let module =
        |body: &str| format!("MODULE C;\nFROM SYSTEM IMPORT CAST;\n{prelude}{body}END C.\n");
    assert!(accepted(&module("")), "the edge constants are refused");
    let all = cases();
    let mut divergences = BTreeSet::new();
    let mut runnable = Vec::new();
    for c in &all {
        let const_ok = accepted(&module(&format!("  k = {};\n", c.const_expr())));
        let (xt, rt) = (TYPES[c.x.0].name, TYPES[c.res].name);
        let mut decls = format!("VAR a: {xt}; r: {rt};");
        let mut init = format!("a := {};", Case::edge_name(c.x.0, c.x.1));
        if let Some((t, e)) = c.y {
            let _ = write!(decls, " b: {};", TYPES[t].name);
            let _ = write!(init, " b := {};", Case::edge_name(t, e));
        }
        let body = format!("{decls}\nBEGIN {init} r := {}\n", c.with("a", "b"));
        if !accepted(&module(&body)) {
            if const_ok {
                divergences.insert(format!(
                    "{} | constant accepted, run-time form refused",
                    c.key()
                ));
            }
            continue;
        }
        if const_ok
            && !accepted(&module(&format!(
                "  k = {};\nVAR r: {rt};\nBEGIN r := k\n",
                c.const_expr()
            )))
        {
            divergences.insert(format!("{} | constant not assignable to its type", c.key()));
            continue;
        }
        runnable.push((runnable.len(), c, const_ok));
    }
    let src = program(&prelude, &runnable);
    if let Some(keep) = std::env::var_os("BADC_SWEEP_KEEP") {
        std::fs::write(keep, &src).expect("write the sweep program");
    }
    let dir = TempDir::new("const-sweep");
    for flags in [&[][..], &["-O"][..]] {
        let outcome = run(&dir, &src, flags, runnable.len());
        let mode = if flags.is_empty() { "-O0" } else { "-O" };
        for &(i, c, const_ok) in &runnable {
            let what = match (const_ok, outcome[i]) {
                (true, None) if c.lang_error => "constant accepted, the language defines an error",
                (true, None) => continue,
                (true, Some('d')) => "constant differs from run time",
                (true, _) => "constant accepted, run time traps",
                (false, Some('t')) => continue,
                (false, _) if c.lang_error => continue,
                (false, _) => "constant refused, run time gives a value",
            };
            divergences.insert(format!("{} | {what} {mode}", c.key()));
        }
    }
    let actual: String = divergences.iter().map(|d| format!("{d}\n")).collect();
    let list = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/cli_modula2/const_sweep_divergences.txt");
    if std::env::var_os("BADC_SWEEP_UPDATE").is_some() {
        std::fs::write(&list, &actual).expect("write divergences");
        eprintln!(
            "{} cases, {} run, {} divergences",
            all.len(),
            runnable.len(),
            divergences.len()
        );
        return;
    }
    let expected = std::fs::read_to_string(&list).unwrap_or_default();
    let expected: BTreeSet<&str> = expected.lines().collect();
    let added: Vec<_> = divergences
        .iter()
        .filter(|d| !expected.contains(d.as_str()))
        .collect();
    let removed: Vec<_> = expected
        .iter()
        .filter(|d| !divergences.contains(**d))
        .collect();
    assert!(
        added.is_empty() && removed.is_empty(),
        "{} cases, {} divergences; new: {added:#?}\nno longer diverging (remove them): {removed:#?}",
        all.len(),
        divergences.len()
    );
}
