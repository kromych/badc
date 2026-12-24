//! Zig identifier spelling: a name that is a keyword, a primitive or not
//! an identifier is written `@"..."` (Zig language reference, Identifiers).

use alloc::format;
use alloc::string::String;

const KEYWORDS: &[&str] = &[
    "addrspace",
    "align",
    "allowzero",
    "and",
    "anyframe",
    "anytype",
    "asm",
    "break",
    "callconv",
    "catch",
    "comptime",
    "const",
    "continue",
    "defer",
    "else",
    "enum",
    "errdefer",
    "error",
    "export",
    "extern",
    "fn",
    "for",
    "if",
    "inline",
    "noalias",
    "noinline",
    "nosuspend",
    "opaque",
    "or",
    "orelse",
    "packed",
    "pub",
    "resume",
    "return",
    "linksection",
    "struct",
    "suspend",
    "switch",
    "test",
    "threadlocal",
    "try",
    "union",
    "unreachable",
    "var",
    "volatile",
    "while",
];

const PRIMITIVES: &[&str] = &[
    "anyerror",
    "anyframe",
    "anyopaque",
    "bool",
    "c_int",
    "c_long",
    "c_longdouble",
    "c_longlong",
    "c_char",
    "c_short",
    "c_uint",
    "c_ulong",
    "c_ulonglong",
    "c_ushort",
    "comptime_float",
    "comptime_int",
    "f128",
    "f16",
    "f32",
    "f64",
    "f80",
    "false",
    "isize",
    "noreturn",
    "null",
    "true",
    "type",
    "undefined",
    "usize",
    "void",
];

/// A primitive type or value name, an integer type name included.
pub(super) fn is_primitive(name: &str) -> bool {
    if PRIMITIVES.contains(&name) {
        return true;
    }
    let b = name.as_bytes();
    b.len() >= 2 && matches!(b[0], b'i' | b'u') && b[1..].iter().all(u8::is_ascii_digit)
}

fn is_valid_id(name: &str) -> bool {
    let b = name.as_bytes();
    !b.is_empty()
        && name != "_"
        && !b[0].is_ascii_digit()
        && b.iter().all(|&c| c == b'_' || c.is_ascii_alphanumeric())
        && !KEYWORDS.contains(&name)
}

/// `name` as a Zig identifier token.
pub(super) fn id(name: &str) -> String {
    match is_primitive(name) {
        true => quote(name),
        false => field_id(name),
    }
}

/// `name` as a field name, which may be a primitive's.
pub(super) fn field_id(name: &str) -> String {
    match is_valid_id(name) {
        true => String::from(name),
        false => quote(name),
    }
}

fn quote(name: &str) -> String {
    let mut s = String::from("@\"");
    for c in name.bytes() {
        match c {
            b'"' => s.push_str("\\\""),
            b'\\' => s.push_str("\\\\"),
            b'\n' => s.push_str("\\n"),
            b'\r' => s.push_str("\\r"),
            b'\t' => s.push_str("\\t"),
            0x20..=0x7e => s.push(c as char),
            _ => s.push_str(&format!("\\x{c:02x}")),
        }
    }
    s.push('"');
    s
}
