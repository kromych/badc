//! Zig expressions a translation builds, rendered as `zig fmt` lays them
//! out: an operand of a binary operator, an `if`, a concatenation or an
//! address-of is parenthesized.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug)]
pub(super) enum E {
    /// A literal or a type, rendered as is.
    Atom(String),
    /// An identifier, rendered as is.
    Ident(String),
    Builtin(&'static str, Vec<E>),
    Helper(&'static str, Vec<E>),
    Call(Box<E>, Vec<E>),
    Bin(&'static str, Box<E>, Box<E>),
    Cat(Box<E>, Box<E>),
    Prefix(&'static str, Box<E>),
    AddrOf(Box<E>),
    Deref(Box<E>),
    /// `x.?`, an optional pointer unwrapped.
    Unwrap(Box<E>),
    Field(Box<E>, String),
    Index(Box<E>, Box<E>),
    If(Box<E>, Box<E>, Box<E>),
    /// `blk: { _ = a; ...; break :blk last; }`, the C comma operator, and
    /// its label.
    Block(String, Vec<E>, Box<E>),
    ZeroInit(Box<E>, Vec<(Option<String>, E)>),
    /// `T{ .f = v, ... }`, a record's initializer.
    Init(String, Vec<(String, E)>),
    /// `[n]T{ v, ... }`, an array's initializer.
    Array(String, Vec<E>),
    /// `l op r`, an assignment.
    Assign(&'static str, Box<E>, Box<E>),
    /// `const name = v`.
    Const(String, Box<E>),
    /// `_ = v`.
    Discard(Box<E>),
    /// `label: { s; ... }`, its statements, which end in a `break`, as
    /// lines rendered at indent 0.
    Labeled(String, String),
    /// `struct { var compound_literal: T = v; }.compound_literal`, an
    /// object of static storage duration of type `T` initialized to `v`.
    Static(String, Box<E>),
}

impl E {
    pub(super) fn atom(s: impl Into<String>) -> E {
        E::Atom(s.into())
    }

    pub(super) fn bin(op: &'static str, l: E, r: E) -> E {
        E::Bin(op, Box::new(l), Box::new(r))
    }

    /// `label: { s; ... }` of expression statements `stmts`.
    pub(super) fn labeled(label: String, stmts: &[E]) -> E {
        let body = stmts.iter().map(|s| format!("{};\n", s.render(0)));
        E::Labeled(label, body.collect())
    }

    /// Whether the expression has type `bool`.
    pub(super) fn is_bool(&self) -> bool {
        match self {
            E::Bin(op, ..) => matches!(*op, "or" | "and" | "==" | "!=" | "<" | "<=" | ">" | ">="),
            E::Prefix(op, _) => *op == "!",
            E::Atom(s) => s == "true" || s == "false",
            _ => false,
        }
    }

    pub(super) fn is_string(&self) -> bool {
        matches!(self, E::Atom(s) if s.starts_with('"'))
    }

    pub(super) fn render(&self, indent: usize) -> String {
        let list = |args: &[E]| {
            args.iter()
                .map(|a| a.render(indent))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match self {
            E::Atom(s) | E::Ident(s) => s.clone(),
            E::Builtin(n, args) => format!("@{n}({})", list(args)),
            E::Helper(n, args) => format!("__helpers.{n}({})", list(args)),
            E::Call(f, args) => format!("{}({})", f.grouped(indent), list(args)),
            E::Bin(op, l, r) => format!("{} {op} {}", l.grouped(indent), r.grouped(indent)),
            E::Cat(l, r) => format!("{} ++ {}", l.render(indent), r.render(indent)),
            E::Prefix(op, x) => format!("{op}{}", x.grouped(indent)),
            E::AddrOf(x) => format!("&{}", x.grouped(indent)),
            E::Deref(x) => format!("{}.*", x.grouped(indent)),
            E::Unwrap(x) => format!("{}.?", x.grouped(indent)),
            E::Field(x, f) => format!("{}.{}", x.grouped(indent), super::names::field_id(f)),
            E::Index(x, i) => format!("{}[{}]", x.grouped(indent), i.render(indent)),
            E::If(c, a, b) => format!(
                "if ({}) {} else {}",
                c.render(indent),
                a.render(indent),
                b.render(indent)
            ),
            E::Block(label, stmts, last) => {
                let pad = " ".repeat(indent + 4);
                let mut s = format!("{label}: {{\n");
                for st in stmts {
                    let amp = if matches!(st, E::Ident(_)) { "&" } else { "" };
                    s.push_str(&format!("{pad}_ = {amp}{};\n", st.render(indent + 4)));
                }
                s.push_str(&format!(
                    "{pad}break :{label} {};\n",
                    last.render(indent + 4)
                ));
                s.push_str(&" ".repeat(indent));
                s.push('}');
                s
            }
            E::Assign(op, l, r) => format!("{} {op} {}", l.render(indent), r.render(indent)),
            E::Const(n, v) => format!("const {n} = {}", v.render(indent)),
            // An identifier is discarded by address, which Zig neither calls
            // pointless nor takes for a use of a never-mutated `var` (ast.zig).
            E::Discard(v) if matches!(**v, E::Ident(_)) => format!("_ = &{}", v.render(indent)),
            E::Discard(v) => format!("_ = {}", v.render(indent)),
            E::Static(t, v) => format!(
                "struct {{\n{}var compound_literal: {t} = {};\n{}}}.compound_literal",
                " ".repeat(indent + 4),
                v.render(indent + 4),
                " ".repeat(indent)
            ),
            E::Labeled(label, body) => {
                let pad = " ".repeat(indent + 4);
                let mut s = format!("{label}: {{\n");
                for line in body.lines() {
                    if !line.is_empty() {
                        s.push_str(&pad);
                    }
                    s.push_str(line);
                    s.push('\n');
                }
                s + &" ".repeat(indent) + "}"
            }
            E::Init(t, fields) if fields.is_empty() => format!("{t}{{}}"),
            E::Init(t, fields) => {
                let pad = " ".repeat(indent + 4);
                let mut s = format!("{t}{{\n");
                for (n, v) in fields {
                    let n = super::names::field_id(n);
                    s.push_str(&format!("{pad}.{n} = {},\n", v.render(indent + 4)));
                }
                s + &" ".repeat(indent) + "}"
            }
            E::Array(t, items) if items.is_empty() => format!("{t}{{}}"),
            E::Array(t, items) => {
                let pad = " ".repeat(indent + 4);
                let mut s = format!("{t}{{\n");
                for v in items {
                    s.push_str(&format!("{pad}{},\n", v.render(indent + 4)));
                }
                s + &" ".repeat(indent) + "}"
            }
            E::ZeroInit(t, inits) => {
                let head = format!("@import(\"std\").mem.zeroInit({}, .{{", t.render(indent));
                if inits.iter().any(|(n, _)| n.is_some()) {
                    let pad = " ".repeat(indent + 4);
                    let mut s = head + "\n";
                    for (n, v) in inits {
                        let n = super::names::field_id(n.as_deref().unwrap_or_default());
                        s.push_str(&format!("{pad}.{n} = {},\n", v.render(indent + 4)));
                    }
                    return s + &" ".repeat(indent) + "})";
                }
                let items: Vec<String> = inits.iter().map(|(_, v)| v.render(indent)).collect();
                match items.len() {
                    1 => format!("{head}{}}})", items[0]),
                    _ => format!("{head} {} }})", items.join(", ")),
                }
            }
        }
    }

    /// The expression as an operand, parenthesized where `zig fmt`
    /// requires it.
    fn grouped(&self, indent: usize) -> String {
        match self {
            E::Bin(..) | E::Cat(..) | E::AddrOf(_) | E::If(..) | E::Block(..) | E::Labeled(..) => {
                format!("({})", self.render(indent))
            }
            _ => self.render(indent),
        }
    }
}

/// `s` in a Zig string literal.
pub(super) fn escape_str(s: &str) -> String {
    string_escape(s.as_bytes())
}

/// `bytes` in a Zig string literal (std.zig.stringEscape): a UTF-8
/// sequence as is but for the line and byte-order marks, and every other
/// byte outside printable ASCII as `\xNN`.
pub(super) fn string_escape(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let (n, raw) = match bytes[i] {
            0x80..=0xff => utf8_run(&bytes[i..]),
            b => (
                1,
                (0x20..=0x7e).contains(&b) || matches!(b, b'\t' | b'\n' | b'\r'),
            ),
        };
        let run = &bytes[i..i + n];
        match (raw, run[0]) {
            (true, b'\t') => out.push_str("\\t"),
            (true, b'\n') => out.push_str("\\n"),
            (true, b'\r') => out.push_str("\\r"),
            (true, b'\\' | b'"') => out.extend(['\\', run[0] as char]),
            (true, _) => out.push_str(core::str::from_utf8(run).unwrap_or_default()),
            (false, _) => run
                .iter()
                .for_each(|b| out.push_str(&format!("\\x{b:02x}"))),
        }
        i += n;
    }
    out
}

/// The bytes std.zig.stringEscape takes together at the head of `s`, a
/// byte of 0x80 or above, and whether it writes them as is: a valid UTF-8
/// sequence but U+0085, U+2028, U+2029 and U+FEFF, with a code point above
/// U+10FFFF escaped whole and any other invalid sequence one byte at a time.
fn utf8_run(s: &[u8]) -> (usize, bool) {
    let n = match s[0] {
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => return (1, false),
    };
    if s.len() < n || s[1..n].iter().any(|&c| c & 0xc0 != 0x80) {
        return (1, false);
    }
    let lead = u32::from(s[0]) & (0x7f >> n);
    let cp = (s[1..n].iter()).fold(lead, |cp, &c| cp << 6 | u32::from(c & 0x3f));
    let least = [0, 0, 0x80, 0x800, 0x10000][n];
    match cp {
        _ if cp < least || (0xd800..0xe000).contains(&cp) => (1, false),
        0x11_0000.. => (n, false),
        0x85 | 0x2028 | 0x2029 | 0xfeff => (n, false),
        _ => (n, true),
    }
}
