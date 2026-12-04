//! Unit and end-to-end tests for the C3 frontend.

use super::*;
use crate::c3::lexer::lex;
use crate::c3::token::TokenKind;
use alloc::string::String;
use alloc::vec::Vec;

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

/// Parse `src` as module `main` and analyze it for linux-x64.
fn analyze(src: &str) -> Result<hir::TypedProgram, Vec<C3Error>> {
    let unit = SourceUnit {
        default_module: String::from("main"),
        file_name: String::from("main.c3"),
        external_only: false,
        file: parse(src)?,
    };
    analyze_units(&[unit], crate::c5::codegen::Target::LinuxX64)
}

#[test]
fn analysis_accepts_typed_programs_and_refuses_ill_typed_ones() {
    analyze("fn int add(int a, int b) => a + b;\nfn int main() { return add(1, 2); }")
        .expect("a well-typed program analyzes");
    for bad in [
        "fn int main() { return missing; }",
        "fn void main() { int x = 1.5; }",
        "fn int f() @nodiscard => 1;\nfn void main() { f(); }",
        "fn int main() { return 1 }",
    ] {
        let errs = analyze(bad).expect_err(bad);
        assert!(!errs.is_empty(), "{bad}");
    }
    let errs = analyze("fn int main() {\n  return missing;\n}").expect_err("undeclared name");
    assert_eq!(errs[0].phase, Phase::Sema);
    let at = LineMap::new("fn int main() {\n  return missing;\n}").line_col(errs[0].span.start);
    assert_eq!(at.line, 2);
}

#[test]
fn constant_pointer_arithmetic_counts_elements() {
    // Pointer +- integer moves by whole elements and pointer - pointer is
    // the distance in elements, in constant evaluation as at run time.
    analyze(
        "const sz G = (long*)0 - (long*)8;\n\
         const long* P = (long*)8 + 2;\n\
         fn int main() {\n\
           $assert(G == -1);\n\
           $assert((int*)16 - (int*)4 == 3);\n\
           $assert((char*)1 - (char*)3 == -2);\n\
           $assert((uptr)P == 24);\n\
           return 0;\n\
         }",
    )
    .expect("constant pointer arithmetic");
}

#[test]
fn self_referencing_defaults_and_tags_are_refused() {
    // A default value whose check calls back into the same default, and a
    // type tag whose value queries the type's own tags, have no value: each
    // is an error, not an unbounded recursion.
    for bad in [
        "fn int test(int a = test()) => a;\nfn int main() => test();",
        "fn int f(int a = g()) => a;\nfn int g(int b = f()) => b;\nfn int main() => f();",
        "struct Foo @tag(\"\", Foo::get_tag(\"\")) { int x; }\nfn int main() => 1;",
    ] {
        let errs = analyze(bad).expect_err(bad);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{bad}: {errs:?}"
        );
    }
}

#[test]
fn imports_pull_the_bundled_standard_library_modules() {
    let file = parse("import std::collections::list;\nfn int main() { return 0; }").unwrap();
    assert!(
        collect_unit_imports(&file)
            .iter()
            .any(|m| m == "std::collections::list")
    );
    let unit = SourceUnit {
        default_module: String::from("main"),
        file_name: String::from("main.c3"),
        external_only: false,
        file,
    };
    let std_units = resolve_stdlib_units(core::slice::from_ref(&unit));
    let modules: Vec<&str> = std_units
        .iter()
        .map(|u| u.default_module.as_str())
        .collect();
    assert!(
        modules.iter().any(|m| m.starts_with("std::collections")),
        "{modules:?}"
    );
    assert!(is_stdlib_module("std::io"));
    assert!(!is_stdlib_module("app::io"));
    let mut all = std_units;
    all.push(unit);
    analyze_units(&all, crate::c5::codegen::Target::LinuxX64).expect("analyzes with std");
}
