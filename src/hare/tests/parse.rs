//! The lexer and the parser.

use alloc::format;

use crate::hare::HareError;
use crate::hare::ast::Subunit;
use crate::hare::parse::Parser;

/// `src` parsed as one subunit, a diagnostic naming `file`.
fn parse(file: &str, src: &str) -> Result<Subunit, HareError> {
    Parser::new(src, 0)
        .parse_subunit(0)
        .map_err(|e| e.with_file(file))
}

#[test]
fn parses_core_hare_syntax() {
    let src = r#"
use fmt;
use io = os::io;
use math::{sin, cos,};
use rt::*;

export type point = struct {
    x: i32,
    y: i32,
};

type color = enum u8 {
    RED = 1,
    GREEN,
    BLUE = 10,
};

def MAGIC: int = 42;
let g: [3]int = [1, 2, 3...];

#[test::annotation(nested({[()]}))]
export @init fn startup() void = {
    let (a, _) = (1, 2);
    let p = point { x = 1, ... };
    let v: (int | str | void) = 42;
    match (v) {
    case let n: int =>
        assert(n == 42, "ok");
    case str =>
        void;
    case void =>
        void;
    };
    for :outer (let i = 0z; i < len(g); i += 1) {
        if (i == 2) break :outer;
    };
    for (let x .. g) {
        _ = x;
    };
    for (let p &.. g) {
        *p += 1;
    };
};
"#;
    let sub = Parser::new(src, 0).parse_subunit(0).expect("parse");
    assert_eq!(sub.imports.len(), 4);
    assert_eq!(sub.decls.len(), 5);
}

/// Each character outside ASCII is decoded from its own bytes, so a long
/// literal of them lexes in linear time.
#[test]
fn a_long_non_ascii_literal_lexes_in_linear_time() {
    let text = "\u{e9}".repeat(1_000_000);
    let src = format!("let x: str = \"{text}\";\n");
    parse("s.ha", &src).unwrap_or_else(|e| panic!("{e}"));
}

/// A syntax error names the token it found by its source text, or by its
/// class for a name, a literal and the end of the file.
#[test]
fn syntax_errors_name_the_token_found() {
    for (src, want) in [
        (
            "fn f() void = { let x = 1 +; };\n",
            "t.ha:1:28: syntax error: expected expression, got ';'",
        ),
        (
            "use fmt\nfn f() void = void;\n",
            "t.ha:2:1: syntax error: expected ';', got 'fn'",
        ),
        (
            "fn f() void = { let x: [2 int = void; };\n",
            "t.ha:1:27: syntax error: expected ']', got 'int'",
        ),
        (
            "fn f() void = { g(1) x; };\n",
            "t.ha:1:22: syntax error: expected ';', got identifier 'x'",
        ),
        (
            "fn f() void = { let x = ; };\n",
            "t.ha:1:25: syntax error: expected expression, got ';'",
        ),
        (
            "export fn f() int = 1 2;\n",
            "t.ha:1:23: syntax error: expected ';', got integer literal",
        ),
        (
            "fn f() void = {\n",
            "t.ha:2:1: syntax error: expected expression, got end of file",
        ),
    ] {
        let err = parse("t.ha", src).map(|_| ()).expect_err(src);
        let text = format!("{err}");
        assert!(text.contains(want), "{src}: {text}");
    }
}

/// A character the lexer refuses is printed as the character the source
/// holds, not as the Latin-1 reading of its first byte.
#[test]
fn a_refused_character_is_printed_as_written() {
    for (src, want) in [
        (
            "fn f() int = 1 \u{e9} 2;\n",
            "u.ha:1:16: syntax error: unexpected character '\u{e9}'",
        ),
        (
            "fn g() str = \"\\\u{e9}\";\n",
            "u.ha:1:15: syntax error: unknown escape '\\\u{e9}'",
        ),
        (
            "fn h() int = 1 \u{1} 2;\n",
            "u.ha:1:16: syntax error: unexpected character '\\u{1}'",
        ),
    ] {
        let err = parse("u.ha", src).map(|_| ()).expect_err(src);
        let text = format!("{err}");
        assert!(text.contains(want), "{text}");
    }
}
