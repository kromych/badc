//! Zig expressions a translation builds, rendered as `zig fmt` lays them
//! out: an operand of a binary operator, an `if`, a concatenation or an
//! address-of is parenthesized.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Debug)]
pub(super) enum E {
    /// A literal, an identifier or a type, rendered as is.
    Atom(String),
    Builtin(&'static str, Vec<E>),
    Helper(&'static str, Vec<E>),
    Call(Box<E>, Vec<E>),
    Bin(&'static str, Box<E>, Box<E>),
    Cat(Box<E>, Box<E>),
    Prefix(&'static str, Box<E>),
    AddrOf(Box<E>),
    Deref(Box<E>),
    Field(Box<E>, String),
    Index(Box<E>, Box<E>),
    If(Box<E>, Box<E>, Box<E>),
    /// `blk: { _ = a; ...; break :blk last; }`, the C comma operator, and
    /// its label.
    Block(String, Vec<E>, Box<E>),
    ZeroInit(Box<E>, Vec<(Option<String>, E)>),
}

impl E {
    pub(super) fn atom(s: impl Into<String>) -> E {
        E::Atom(s.into())
    }

    pub(super) fn bin(op: &'static str, l: E, r: E) -> E {
        E::Bin(op, Box::new(l), Box::new(r))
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
            E::Atom(s) => s.clone(),
            E::Builtin(n, args) => format!("@{n}({})", list(args)),
            E::Helper(n, args) => format!("__helpers.{n}({})", list(args)),
            E::Call(f, args) => format!("{}({})", f.grouped(indent), list(args)),
            E::Bin(op, l, r) => format!("{} {op} {}", l.grouped(indent), r.grouped(indent)),
            E::Cat(l, r) => format!("{} ++ {}", l.render(indent), r.render(indent)),
            E::Prefix(op, x) => format!("{op}{}", x.grouped(indent)),
            E::AddrOf(x) => format!("&{}", x.grouped(indent)),
            E::Deref(x) => format!("{}.*", x.grouped(indent)),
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
                    s.push_str(&format!("{pad}_ = {};\n", st.render(indent + 4)));
                }
                s.push_str(&format!(
                    "{pad}break :{label} {};\n",
                    last.render(indent + 4)
                ));
                s.push_str(&" ".repeat(indent));
                s.push('}');
                s
            }
            E::ZeroInit(t, inits) => {
                let items: Vec<String> = inits
                    .iter()
                    .map(|(n, v)| match n {
                        Some(n) => format!(".{} = {}", super::names::field_id(n), v.render(indent)),
                        None => v.render(indent),
                    })
                    .collect();
                format!(
                    "@import(\"std\").mem.zeroInit({}, .{{ {} }})",
                    t.render(indent),
                    items.join(", ")
                )
            }
        }
    }

    /// The expression as an operand, parenthesized where `zig fmt`
    /// requires it.
    fn grouped(&self, indent: usize) -> String {
        match self {
            E::Bin(..) | E::Cat(..) | E::AddrOf(_) | E::If(..) | E::Block(..) => {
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
