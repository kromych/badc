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
    /// `l op r`, an assignment.
    Assign(&'static str, Box<E>, Box<E>),
    /// `const name = v`.
    Const(String, Box<E>),
    /// `_ = v`.
    Discard(Box<E>),
    /// `label: { s; ... }`, its statements, which end in a `break`, as
    /// lines rendered at indent 0.
    Labeled(String, String),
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
            E::Discard(v) => format!("_ = {}", v.render(indent)),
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

/// `s` with `"` and `\` escaped, for a Zig string literal.
pub(super) fn escape_str(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out
}
