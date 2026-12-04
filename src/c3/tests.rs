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

#[test]
fn type_table_layouts_follow_the_c3_type_sizes() {
    use crate::c5::codegen::Target;
    use types::{TypeId, TypeTable};
    // C3 fixes `int` at 32 bits, `long` at 64 and `int128` at 128; `usz` is
    // pointer sized; a slice is a pointer and a length, and `any` a pointer
    // and a `typeid`.
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64] {
        let mut t = TypeTable::new(target);
        assert_eq!((t.size_of(TypeId::INT), t.align_of(TypeId::INT)), (4, 4));
        assert_eq!(t.size_of(TypeId::LONG), 8);
        assert_eq!(t.size_of(TypeId::INT128), 16);
        assert_eq!(t.size_of(TypeId::USZ), t.size_of(TypeId::VOID_PTR));
        assert_eq!(t.size_of(TypeId::STRING), 2 * t.size_of(TypeId::VOID_PTR));
        assert_eq!(t.size_of(TypeId::ANY), 2 * t.size_of(TypeId::VOID_PTR));
        let arr = t.make_array(TypeId::SHORT, 5);
        assert_eq!((t.size_of(arr), t.align_of(arr)), (10, 2));
        let slice = t.make_slice(TypeId::DOUBLE);
        assert_eq!(t.size_of(slice), t.size_of(TypeId::STRING));
        assert_eq!(t.make_slice(TypeId::DOUBLE), slice);
    }
}
