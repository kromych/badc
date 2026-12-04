//! Unit and end-to-end tests for the C3 frontend.

use super::*;
use crate::c3::lexer::lex;
use crate::c3::token::TokenKind;

#[test]
fn lexer_comments_literals_and_ident_classes() {
    let src = r#"
        /* outer /* nested */ still outer */
        <* doc comment *>
        module demo::sub;
        const int MAX_VAL = 1_000u64;
        struct Point { double x; }
        fn int main() {
            String raw = `hello\nworld`;
            char[2] hx = x"dead";
            char[3] b64 = b64"YWJj";
            int v = 0x1a_2b + 0b1010 + 0o17;
            double f = 1.5e2 + 0x1.8p+1;
            $typeof(v) $ct = 1;
            @my_macro(#expr, $$sqrt(4.0));
            return 0;
        }
    "#;
    let toks = lex(src).expect("lex ok");
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::ConstIdent(s) if s == "MAX_VAL"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::TypeIdent(s) if s == "Point"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::Ident(s) if s == "main"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::CtIdent(s) if s == "ct"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::AtIdent(s) if s == "my_macro"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::HashIdent(s) if s == "expr"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::BuiltinIdent(s) if s == "sqrt"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::BytesLit(b) if b == &[0xde, 0xad]))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::BytesLit(b) if b == b"abc"))
    );
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::StringLit(b) if b == br"hello\nworld"))
    );
}

#[test]
fn parser_and_ast_dump() {
    let src = r#"
        module sample;
        struct Vec2 { int x; int y; }
        fn int Vec2.dot(&self, Vec2 o) => self.x * o.x + self.y * o.y;
        fn int main() {
            Vec2 a = { 3, 4 };
            return a.dot({ 2, 5 });
        }
    "#;
    let ast = parse(src).expect("parse ok");
    let dumped = dump_file(&ast);
    assert!(dumped.contains("module sample"));
    assert!(dumped.contains("struct Vec2"));
    assert!(dumped.contains("fn"));
}
