//! Unit and end-to-end tests for the C3 frontend.

use super::*;
use crate::c3::lexer::lex;
use crate::c3::token::TokenKind;
use alloc::string::String;
use alloc::vec::Vec;

mod frame_slots;
mod sequence;

#[test]
fn nonnull_contracts_apply_to_nested_calls_and_allow_nullable_varargs() {
    let prelude = r#"
        module test;
        <* @param [&in] p *>
        fn void required(int* p) {}
        <* @param [in] p *>
        fn void nullable(int* p) {}
        <* @param [&in] p *>
        fn int*[] ptrs(int* p) => {};
        fn void take(int x, int*... args) {}
        fn int index(int* p) => 0;
        extern fn void stop() @noreturn;
        fn void set(int** addr, int* value) { *addr = value; }
    "#;
    let check = |body| analyze(&format!("{prelude} fn void demo(int* q) {{ {body} }}"));
    assert!(
        check("if (false) required(null);")
            .unwrap_err()
            .iter()
            .any(|e| e.message.contains("pass null"))
    );
    for body in [
        "int* p = null; take(1, ...ptrs(p));",
        "int* p; int* r = p; required(r);",
        "q = null; required(q);",
        "int* p = q; take(1, p = null); required(p);",
    ] {
        let errors = check(body).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("parameter must be non-null")),
            "{body}: {errors:?}"
        );
    }
    for body in [
        "int* p = null; nullable(p); take(1, p);",
        "int* p = null; if (p) required(p);",
        "int* p = null; stop(); required(p);",
        "int* p = null; set(&p, q); required(p);",
        "int* p = null; p = q; required(p);",
        "int* p = q; int*[1] a; a[index(p = q)] = p = null; required(p);",
        "int*[2] arr = { q, null }; take(1, ...arr[:1], q);",
    ] {
        check(body).unwrap();
    }
}

#[test]
fn addressing_a_field_still_checks_reads_in_the_subscript() {
    let src = r#"
        module std::core::builtin;
        alias PanicFn = fn void(String msg, String file, String fun, uint line, String fmt, any[] args);
        PanicFn panic;
        module test;
        struct Cell { int value; }
        Cell[4] cells;
        fn int* at(int* index) => &cells[*index].value;
    "#;
    for runtime_checks in [false, true] {
        let cfg = SemaConfig {
            runtime_checks,
            ..SemaConfig::default()
        };
        let program = analyze_with(src, &cfg).0.unwrap();
        let at = program.fns.iter().find(|f| f.name == "at").unwrap();
        assert_eq!(
            at.locals.iter().any(|l| l.name == "__chk_ptr"),
            runtime_checks
        );
    }
}

#[test]
fn checked_subscripts_preserve_parameter_contracts() {
    // A panic handler enables the same dereference and bounds checks as the stdlib.
    let checked = r#"
        module std::core::builtin;
        alias PanicFn = fn void(String msg, String file, String fun, uint line, String fmt, any[] args);
        PanicFn panic;
    "#;
    for prelude in ["", checked] {
        let valid = format!(
            r#"{prelude}
            module test;
            <* @param [in] p *>
            fn void read_array(int[2]* p) {{ int a = (*p)[0]; int b = p.[1]; }}
            <* @param [out] p *>
            fn void write_array(int[2]* p) {{ (*p)[0] = 1; p.[1] = 2; }}
            <* @param [in] p *>
            fn void write_slice(int[]* p) {{ (*p)[0] = 1; p.[1] = 2; }}
            <* @param [in] p *>
            fn void write_pointee(int** p) {{ (*p)[0] = 1; }}
            struct Foo {{ int[2] a; }}
            <* @param [in] p *>
            fn void write_field(Foo* p) {{ p.a[0] = 1; }}
            <* @param [in] p *>
            fn void write_nested(int[2]* p) {{ p[0][0] = 1; (*(p + 1))[0] = 2; }}
            "#
        );
        analyze(&valid).expect("access through the parameter is permitted");
        for (mode, ty, body) in [
            ("in", "int[2]*", "(*p)[0] = 1;"),
            ("in", "int[2]*", "p.[0] = 1;"),
            ("in", "int[]", "p[0] = 1;"),
            ("out", "int[2]*", "(*p)[0] = 1; p.[0];"),
            ("out", "int[2]*", "int x = (*p)[0];"),
            ("out", "int[]*", "p.[0];"),
            ("out", "int[]", "p[0];"),
            ("out", "int*", "int x = p[0];"),
        ] {
            let src = format!(
                "{prelude} module test; <* @param [{mode}] p *> fn void f({ty} p) {{ {body} }}"
            );
            let errors = analyze(&src).expect_err(&src);
            assert_eq!(errors.len(), 1, "{src}: {errors:?}");
            let expected = match mode {
                "in" => "'in' parameters may not be assigned to.",
                _ => "'out' parameters may not be read.",
            };
            assert_eq!(errors[0].message, expected, "{src}");
        }
    }
}

#[test]
fn lexer_comments_literals_and_ident_classes() {
    let src = r#"
        /* outer /* nested */ still outer */
        <* doc comment *>
        module demo::sub;
        const int MAX_VAL = 1_000ul;
        struct Point { double x; }
        fn int main() {
            String raw = `hello\nworld`;
            char[2] hx = x"dead";
            char[3] b64 = b64"YWJj";
            int v = 0x1a_2b + 0b1010 + 0o17;
            double f = 1.5e2 + 0x1.8p+1;
            $Typeof(v) $ct = 1;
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
fn literal_suffixes_use_letters_and_put_unsigned_first() {
    use crate::c3::token::{FloatSuffix, IntSuffix};
    for (suf, expected) in [
        ("l", IntSuffix::SignedLong),
        ("Ll", IntSuffix::I128),
        ("u", IntSuffix::Unsigned),
        ("uL", IntSuffix::UnsignedLong),
        ("UlL", IntSuffix::U128),
    ] {
        for prefix in ["1", "0x1", "0o1", "0b1"] {
            let literal = format!("{prefix}{suf}");
            assert_eq!(
                lex(&literal).unwrap()[0].kind,
                TokenKind::IntLit(1, expected)
            );
        }
    }
    for (literal, expected) in [
        ("1.0f", FloatSuffix::F32),
        ("1D", FloatSuffix::F64),
        ("0x1p0F", FloatSuffix::F32),
        ("0x1p0d", FloatSuffix::F64),
    ] {
        assert_eq!(
            lex(literal).unwrap()[0].kind,
            TokenKind::FloatLit(1.0, expected)
        );
    }
    for literal in [
        "1u8", "1i8", "1u16", "1i32", "1u32", "1u64", "1i128", "1lu", "1llu", "0x1u32", "0b1i8",
        "0o1u64", "1f32", "1.0f32", "1.0f64", "0x1p0f64",
    ] {
        let errors = lex(literal).expect_err(literal);
        assert_eq!(
            errors[0].message,
            "This doesn't seem to be a valid literal."
        );
        assert_eq!(errors[0].span, span::Span::new(0, literal.len() as u32));
    }
}

#[test]
fn type_queries_use_the_capitalized_typeof_keyword() {
    let src = "fn void f(int x) { $typeof(x) a = 2; }";
    let errs = analyze(src).expect_err("lowercase type");
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].message, "Expected ';'");
    assert_eq!(errs[0].span.start as usize, src.find(" a =").unwrap());
    let errs = analyze("fn void f() { int a = $sizeof(int); }").expect_err("unknown query");
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(
        errs[0].message.contains("'$sizeof' could not be found"),
        "{errs:?}"
    );
    analyze("fn void f(int x) { $Typeof(x) a = 2; }").expect("capitalized type");
}

#[test]
fn recursive_requirements_stop_at_the_function_declaration() {
    for src in [
        "<* @require test(3) *>\nfn void? test(int a) {}",
        "<* @require test(a) *>\nfn bool test(int a) => true;",
        "<* @require other(3) *>\nfn bool test(int a) => true;\n\
         <* @require test(3) *>\nfn bool other(int a) => true;",
    ] {
        let errors = analyze(src).expect_err(src);
        let mut cycles = errors.iter().filter(|e| {
            e.message
                .starts_with("Contract resolution exceeded the maximum depth")
        });
        let first = cycles.next().expect("recursive requirement");
        assert_eq!(first.span.start as usize, src.find("test(int").unwrap());
        assert!(cycles.next().is_none(), "{errors:?}");
    }
    analyze("<* @require a >= 0 *>\nfn int count(int a) => a ? count(a - 1) : 0;")
        .expect("ordinary recursion is outside the requirement");
}

#[test]
fn function_declarations_in_source_files_require_a_body_or_extern() {
    for (src, name) in [
        ("fn int abs(int x); fn int main() => abs(-3) - 3;", "abs"),
        ("struct Foo { int x; } fn int Foo.get(&self);", "get"),
    ] {
        let errors = analyze(src).expect_err(src);
        assert_eq!(errors.len(), 1, "{errors:?}");
        let err = &errors[0];
        assert!(err.message.starts_with("Expected a function body"));
        assert_eq!(&src[err.span.start as usize..err.span.end as usize], name);
    }
    analyze("extern fn int abs(int x); fn int main() => abs(-3) - 3;")
        .expect("an explicit external declaration");
    analyze("interface Reader { fn int read(); } fn int unused() @if(false);")
        .expect("interface methods and inactive declarations");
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
    use crate::badc_codegen::target::Target;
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

#[test]
fn struct_members_after_inner_aggregates_follow_their_padded_size() {
    // An inner struct or union is a type laid out by its own `@packed` and
    // `@align`; the next member starts past its padded size, and in a
    // `@packed` struct it keeps its own alignment, as c3c lays it out.
    let src = r#"
        struct InA { struct { int a; char b; } char c; }
        struct InB { char a; struct inner { int b; char c; } char d; }
        struct InU { union { long a; char[9] b; } char c; struct { short s; char t; } char u; }
        struct InP @packed { char a; struct { char b; int c; } char d; }
        struct InQ { char a; struct @align(8) @packed { char x; int y; } char c; }
        struct InR { char a; union @packed { char x; int y; } char c; }
        struct InF { char a; int b @align(2); char c; }
        fn int main() {
            if ($reflect(InA.c).offset != 8 || InA::size != 12) return 1;
            if ($reflect(InB.d).offset != 12 || InB::size != 16) return 2;
            if ($reflect(InU.c).offset != 16 || $reflect(InU.s).offset != 18) return 3;
            if ($reflect(InU.u).offset != 22 || InU::size != 24) return 4;
            if ($reflect(InP.c).offset != 8 || $reflect(InP.d).offset != 12 || InP::size != 16) return 5;
            if ($reflect(InQ.y).offset != 9 || $reflect(InQ.c).offset != 16 || InQ::size != 24) return 6;
            if ($reflect(InR.y).offset != 1 || $reflect(InR.c).offset != 5 || InR::size != 6) return 7;
            if ($reflect(InF.b).offset != 2 || InF::size != 8 || InF::alignment != 2) return 8;
            InB f;
            InB g;
            g.inner.b = 5;
            g.inner.c = 6;
            f.d = 7;
            f.inner = g.inner;
            if (f.d != 7 || f.inner.c != 6) return 9;
            InU u;
            u.c = 1;
            u.b[8] = 3;
            u.u = 2;
            u.t = 4;
            if (u.c != 1 || u.u != 2) return 10;
            return 0;
        }
    "#;
    assert_eq!(run_all(src), 0);
    for (bad, msg) in [
        (
            "struct Outer @nopadding { struct { int a; char b; } char c; } fn int main() => 0;",
            "3 bytes of padding would be added to the end of this struct.",
        ),
        (
            "struct Outer @nopadding { struct { char a; } int c; } fn int main() => 0;",
            "3 bytes of padding would be added to align this member.",
        ),
        (
            "struct Inner { int a; char b; } struct Outer @compact { Inner i; } fn int main() => 0;",
            "has padding and cannot be used in a '@compact' type.",
        ),
    ] {
        let errs = analyze(bad).expect_err(bad);
        assert!(
            errs.iter().any(|e| e.message.contains(msg)),
            "{bad}: {errs:?}"
        );
    }
    analyze("struct Outer @nopadding { struct { int a; int b; } long c; } fn int main() => 0;")
        .expect("no padding");
}

#[test]
fn c_char_signedness_follows_the_target_c_abi() {
    use crate::badc_codegen::target::Target;
    // Plain `char` is unsigned under AAPCS64 on Linux and signed on Apple
    // arm64 and Windows arm64, as the C frontend has it.
    for (target, signed) in [
        (Target::LinuxX64, true),
        (Target::LinuxAarch64, false),
        (Target::MacOSAarch64, true),
        (Target::WindowsX64, true),
        (Target::WindowsAarch64, true),
    ] {
        let src = alloc::format!(
            "fn int main() {{ $assert($$C_CHAR_IS_SIGNED == {signed}); return 0; }}"
        );
        let unit = SourceUnit {
            default_module: String::from("main"),
            file_name: String::from("main.c3"),
            external_only: false,
            is_stdlib: false,
            is_interface: false,
            file: parse(&src).expect("parses"),
        };
        assert!(analyze_units(&[unit], target).is_ok(), "{target:?}");
    }
}

#[test]
fn stringify_returns_the_source_text() {
    // `$stringify` of an expression is the source text between the
    // parentheses; of a `#` parameter, the text of the argument bound to it,
    // through `#` parameters passed on and parameter defaults.
    let src = r#"
        macro @inner(#x) => $stringify(#x);
        macro @outer(#e) => @inner(#e);
        macro @dflt(#e = 1 +  2) => $stringify(#e);
        fn bool same(String a, String b) {
            if (a.len != b.len) return false;
            for (usz i = 0; i < a.len; i++) {
                if (a[i] != b[i]) return false;
            }
            return true;
        }
        fn int main() {
            int a = 3;
            if (!same($stringify(abc), "abc")) return 1;
            if (!same($stringify(  a   +1  ), "  a   +1  ")) return 2;
            if ($stringify(foo + bar).len != 9) return 3;
            if (!same(@outer( a  *  (2 + 1) ), "a  *  (2 + 1)")) return 4;
            if (!same(@dflt(), "1 +  2")) return 5;
            if (!same(@inner(a/*c*/+ 1), "a/*c*/+ 1")) return 6;
            return 0;
        }
    "#;
    assert_eq!(run_all(src), 0);
}

/// Parse `src` as module `main` and analyze it for linux-x64.
fn analyze(src: &str) -> Result<hir::TypedProgram, Vec<C3Error>> {
    let unit = SourceUnit {
        default_module: String::from("main"),
        file_name: String::from("main.c3"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(src)?,
    };
    analyze_units(&[unit], crate::badc_codegen::target::Target::LinuxX64)
}

#[test]
fn only_library_units_supply_the_default_prelude_types() {
    let source = |is_stdlib| SourceUnit {
        default_module: String::from("core"),
        file_name: String::from("core.c3"),
        external_only: false,
        is_stdlib,
        is_interface: false,
        file: parse(
            "module std::core::string; typedef String = char; typedef ZString = char; \
             typedef WString = char; module std::core::mem::alloc; typedef Allocator = char;",
        )
        .unwrap(),
    };
    for is_stdlib in [false, true] {
        let (string_size, other_size) = if is_stdlib { (1, 1) } else { (16, 8) };
        let assertions = format!(
            "module demo; $assert String::size == {string_size}; \
             $assert ZString::size == {other_size}; $assert WString::size == {other_size}; \
             $assert Allocator::size == {other_size}; \
             $assert std::core::string::String::size == 1;"
        );
        let app = SourceUnit {
            default_module: String::from("demo"),
            file_name: String::from("app.c3"),
            external_only: false,
            is_stdlib: false,
            is_interface: false,
            file: parse(&assertions).unwrap(),
        };
        analyze_units(
            &[source(is_stdlib), app],
            crate::badc_codegen::target::Target::LinuxX64,
        )
        .unwrap();
    }
}

/// The 128-bit pattern of the `bits`-wide value `v`, sign-extended for a
/// signed type.
fn widen_bits(v: u128, bits: u32, signed: bool) -> u128 {
    let s = 128 - bits;
    if signed {
        (((v << s) as i128) >> s) as u128
    } else {
        (v << s) >> s
    }
}

/// The C3 spelling of the value `v` of the integer type `ty`.
fn int_lit(ty: &str, bits: u32, signed: bool, v: u128) -> String {
    let w = widen_bits(v, bits, signed);
    if signed && w as i128 == i128::MIN >> (128 - bits) {
        return format!("{ty}::min");
    }
    match signed {
        true => format!("(({ty}){})", w as i128),
        false if w >= 1 << 127 => format!("(({ty}){w}ULL)"),
        false => format!("(({ty}){w})"),
    }
}

#[test]
fn constant_initializers_wrap_to_their_type() {
    // Each operator, shift, comparison and cast on the edge values of every
    // integer type, and on float and double values, folded into a global
    // initializer; the expected bytes come from Rust's wrapping arithmetic
    // on the promoted operands.
    const INTS: [(&str, u32, bool); 10] = [
        ("ichar", 8, true),
        ("char", 8, false),
        ("short", 16, true),
        ("ushort", 16, false),
        ("int", 32, true),
        ("uint", 32, false),
        ("long", 64, true),
        ("ulong", 64, false),
        ("int128", 128, true),
        ("uint128", 128, false),
    ];
    let le = |v: u128, bits: u32| v.to_le_bytes()[..(bits / 8) as usize].to_vec();
    let mut src = String::new();
    let mut want: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |src: &mut String, e: String, bytes: Vec<u8>| {
        let name = format!("g{}", want.len());
        src.push_str(&format!("$Typeof({e}) {name} = {e};\n"));
        want.push((e, bytes));
    };
    for &(ty, bits, signed) in &INTS {
        let mask = |v: u128| widen_bits(v, bits, false);
        let (min, max) = match signed {
            true => (1u128 << (bits - 1), mask(!0) >> 1),
            false => (0, mask(!0)),
        };
        let mut edges = alloc::vec![min, max, max - 1, max / 2 + 1, 0, 1, 2];
        if signed {
            edges.extend([min + 1, mask(!0)]);
        }
        let (pbits, psigned) = if bits < 32 {
            (32, true)
        } else {
            (bits, signed)
        };
        let pmask = |v: u128| widen_bits(v, pbits, false);
        let lit = |v: u128| int_lit(ty, bits, signed, v);
        for &x in &edges {
            let a = widen_bits(x, bits, signed);
            for &y in &edges {
                let b = widen_bits(y, bits, signed);
                let (sa, sb) = (a as i128, b as i128);
                let mut ops = alloc::vec![
                    ("+", a.wrapping_add(b)),
                    ("-", a.wrapping_sub(b)),
                    ("*", a.wrapping_mul(b)),
                    ("&", a & b),
                    ("|", a | b),
                    ("^", a ^ b),
                ];
                if pmask(b) != 0 {
                    let (q, r) = match psigned {
                        true => (sa.wrapping_div(sb) as u128, sa.wrapping_rem(sb) as u128),
                        false => (a / b, a % b),
                    };
                    ops.extend([("/", q), ("%", r)]);
                }
                for (op, r) in ops {
                    add(
                        &mut src,
                        format!("{} {op} {}", lit(x), lit(y)),
                        le(pmask(r), pbits),
                    );
                }
                let cmps = [("<", if psigned { sa < sb } else { a < b }), ("==", a == b)];
                for (op, r) in cmps {
                    add(
                        &mut src,
                        format!("{} {op} {}", lit(x), lit(y)),
                        alloc::vec![u8::from(r)],
                    );
                }
            }
            for n in [0, 1, pbits - 1] {
                let shr = if psigned {
                    (a as i128 >> n) as u128
                } else {
                    a >> n
                };
                add(
                    &mut src,
                    format!("{} << {n}", lit(x)),
                    le(pmask(a << n), pbits),
                );
                add(
                    &mut src,
                    format!("{} >> {n}", lit(x)),
                    le(pmask(shr), pbits),
                );
            }
            add(
                &mut src,
                format!("-{}", lit(x)),
                le(pmask(a.wrapping_neg()), pbits),
            );
            add(&mut src, format!("~{}", lit(x)), le(pmask(!a), pbits));
            for &(to, tbits, _) in &INTS {
                add(
                    &mut src,
                    format!("({to}){}", lit(x)),
                    le(widen_bits(a, tbits, false), tbits),
                );
            }
            let f = if signed { a as i128 as f64 } else { a as f64 };
            let h = if signed { a as i128 as f32 } else { a as f32 };
            add(
                &mut src,
                format!("(double){}", lit(x)),
                f.to_le_bytes().to_vec(),
            );
            add(
                &mut src,
                format!("(float){}", lit(x)),
                h.to_le_bytes().to_vec(),
            );
        }
        for d in [0.0f64, 0.5, 1.75, 100.25] {
            let v = d as u128;
            add(&mut src, format!("({ty})(double){d:?}"), le(v, bits));
        }
    }
    let fl = [0.0f64, -0.0, 0.5, -1.5, 3.0e38, 1.0e-30];
    for &x in &fl {
        for &y in &fl {
            for (op, r) in [("+", x + y), ("-", x - y), ("*", x * y), ("/", x / y)] {
                let e = format!("((double){x:?}) {op} ((double){y:?})");
                add(&mut src, e, r.to_le_bytes().to_vec());
            }
            let (a, b) = (x as f32, y as f32);
            for (op, r) in [("+", a + b), ("-", a - b), ("*", a * b), ("/", a / b)] {
                let e = format!("((float){x:?}) {op} ((float){y:?})");
                add(&mut src, e, r.to_le_bytes().to_vec());
            }
        }
    }
    // Operands of different types and literals; the values are c3c's.
    let mixed: [(&str, u32, i128); 18] = [
        ("long::max + ~0u", 64, -9223372032559808514),
        ("1L - ~0u", 64, -4294967294),
        ("long::max * ~0u", 64, 9223372032559808513),
        ("ulong::max / ~0u", 64, 4294967297),
        ("long::max % ~0u", 64, 2147483647),
        ("long::max ^ ~0u", 64, 9223372032559808512),
        ("ulong::max & ~0u", 64, 4294967295),
        ("0xFFFF_FFFFu == ~0u", 8, 1),
        ("ulong::max < ~0u", 8, 0),
        ("(0xFFFF_FFFFu << 8) >> 24", 32, 255),
        ("(0u - 1) >> 31", 32, 1),
        ("(0u - 1) >> 30", 32, 3),
        ("int::max + 1 < 0", 8, 1),
        ("1 << 31", 32, -2147483648),
        ("65536 * 65536", 32, 0),
        ("~0u + 1", 32, 0),
        (
            "(uint128)((float)3.4028235e38)",
            128,
            340282346638528859811704183484516925440u128 as i128,
        ),
        (
            "(uint128)((double)3.4028235e38)",
            128,
            340282349999999991754788743781432688640u128 as i128,
        ),
    ];
    for (e, bits, v) in mixed {
        add(&mut src, String::from(e), le(v as u128, bits));
    }
    src.push_str("fn int main() => 0;\n");
    let prog = analyze(&src).unwrap_or_else(|e| panic!("{:?}", &e[..e.len().min(5)]));
    let mut bad = Vec::new();
    for (i, (e, bytes)) in want.iter().enumerate() {
        let g = prog.globals.iter().find(|g| g.name == format!("g{i}"));
        match g.and_then(|g| g.init.as_ref()) {
            Some(hir::GlobalInit::Bytes(b)) if b == bytes => {}
            other => bad.push(format!("{e}: {other:?}, want {bytes:?}")),
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {}:\n{}",
        bad.len(),
        want.len(),
        bad[..bad.len().min(20)].join("\n")
    );
}

#[test]
fn builtin_constants_preserve_the_checked_operand_types() {
    let src = r#"
        $assert $Typeof($$abs((short)-1)) == short;
        $assert $Typeof($$abs(-1.25f)) == float;
        $assert $Typeof($$ceil(3.2f)) == float;
        $assert $Typeof($$floor(3.2f)) == float;
        $assert $Typeof($$trunc(3.2f)) == float;
        $assert $Typeof($$round(3.2f)) == float;
        $assert $Typeof($$min((short)5, (short)3)) == short;
        $assert $Typeof($$max(5.2f, 3.2f)) == float;
        $assert $Typeof($$copysign(2.5f, -2.5f)) == float;
        $assert $Typeof($$fma(2.5f, 3.5f, 4.5f)) == float;
        const CEILING = $$ceil(3.2f);
        $assert $Typeof(CEILING) == float;
        $assert CEILING == 4.0f;
        // Rounding the product before the addition would produce zero.
        $assert $$fma(1.0000000000000002, 0.9999999999999998, -1.0) < 0.0;
    "#;
    analyze(src).unwrap();
}

#[test]
fn reflection_preserves_property_types_before_and_after_materialization() {
    let src = r#"
        enum Fruit : short { APPLE, BANANA }
        constdef Count : short { A = 0, B = 1 }
        $assert $Typeof(Fruit::names.len) == sz;
        $assert $Typeof(Fruit::values.len) == sz;
        $assert $Typeof(Fruit::members.len) == sz;
        $assert $Typeof(Fruit::values[0]) == Fruit;
        $assert $Typeof(Fruit::names[0]) == String;
        $assert !$defined(Fruit::min);
        $assert !$defined(Fruit::max);
        $assert $Typeof(Count::min) == Count;
        $assert $Typeof(Count::max) == Count;
        $assert $Typeof(Fruit::values) == Fruit[];
        $assert $Typeof(Fruit::names) == String[];
        $assert $Typeof(Fruit.APPLE) == Fruit;
        $assert $Typeof(Fruit::len) == sz;
    "#;
    analyze(src).unwrap();
}

#[test]
fn inferred_compile_time_variables_keep_checked_member_types() {
    analyze(
        r#"enum Fruit : short { APPLE, BANANA }
        struct Data { short kind; char len; }
        const int[4] ITEMS = { 3, 4, 5, 6 };
        fn void check() {
            var $text = "abc".len;
            var $items = ITEMS.len;
            var $part = ITEMS[1:2].len;
            var $names = Fruit::names.len;
            var $ordinal = Fruit.BANANA.ordinal;
            var $data = (Data){4, 2};
            var $kind = $data.kind;
            var $field = $data.len;
            var $bytes = { x"1122", x"3344" };
            typeid[] $types = {};
            $types = $types +++ $Typeof($field);
            $assert $Typeof($text) == sz && $text == 3;
            $assert $Typeof($items) == sz && $items == 4;
            $assert $Typeof($part) == sz && $part == 2;
            $assert $Typeof($names) == sz && $names == 2;
            $assert $Typeof($ordinal) == short && $ordinal == 1;
            $assert $Typeof($kind) == short && $kind == 4;
            $assert $Typeof($field) == char && $field == 2;
            $assert $bytes.len == 2;
            $assert $types[0] == char;
        }"#,
    )
    .unwrap();
}

#[test]
fn constant_slice_lengths_do_not_depend_on_dynamic_starts() {
    analyze(
        "fn void check(int k, int* p, int[] s) { int[4] a; \
         var $x = a[k:1+1].len; var $y = p[k:2].len; var $z = s[k:2].len; \
         $assert $x == 2 && $y == 2 && $z == 2; }",
    )
    .unwrap();
    for e in ["p[k..2].len", "p[0:k].len"] {
        let src = format!("fn void f(int* p, int k) {{ var $x = {e}; }}");
        analyze(&src).unwrap_err();
    }
    // A runtime use still evaluates the start expression exactly once.
    assert_eq!(
        run_all("fn int main() { int k = 0; int[4] a; int n = (int)a[k++:2].len; return k+n; }"),
        3
    );
}

#[test]
fn typeid_fields_use_checked_type_properties() {
    analyze(
        "enum Fruit { APPLE, BANANA } fn sz f(typeid t) => t.size; \
         fn void g() { $assert int::typeid.alignment == 4; (void)Fruit::typeid.names; }",
    )
    .unwrap();
    for (receiver, prop) in [
        ("t", "alignment"),
        ("t", "elements"),
        ("t", "parentof"),
        ("int[3]::typeid", "parentof"),
        ("int[3]::typeid", "elements"),
        ("int[3]::typeid", "names"),
    ] {
        let src = format!("fn void f(typeid t) {{ (void){receiver}.{prop}; }}");
        let errors = analyze(&src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains(prop)),
            "{src}: {errors:?}"
        );
    }
}

#[test]
fn compile_time_reads_obey_initialization_and_visibility() {
    let errors = analyze("fn void f() { var $x; var $copy = $x; }").unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("not been initialized")),
        "{errors:?}"
    );
    for member in [".len", "[0]"] {
        let src = format!(
            "module other; const int[3] HIDDEN @private = {{ 1, 2, 3 }}; \
             module demo; import other; fn void f() {{ var $x = other::HIDDEN{member}; }}"
        );
        let errors = analyze(&src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("@private")),
            "{errors:?}"
        );
    }
}

#[test]
fn compile_time_conditions_fold_with_their_operand_types() {
    // `$assert` and `$if` fold the checked condition, so arithmetic wraps to
    // the operands' type as in a constant; c3c 0.8.7 accepts each.
    let messages = |errs: Vec<C3Error>| errs.into_iter().map(|e| e.message).collect::<Vec<_>>();
    for cond in [
        "1 + int::max == int::min",
        "int::min / -1 == int::min",
        "uint::max + 1u == 0",
        "(ushort)1 - (ushort)2 == -1",
        "(char)200 + (char)100 == 300",
        "1 << 31 == int::min",
        "(ichar)-128 * (ichar)-1 == 128",
        "long::max * 2 == -2",
        "(uint)(1u << 31) * 2u == 0",
        // A float value is rounded to float; c3c keeps this one unrounded.
        "(double)(1.0f / 3.0f) != 1.0 / 3.0",
    ] {
        let src = format!(
            "$assert({cond});\nfn int main()\n{{\n\t$assert({cond});\n\t$if !({cond}):\n\t\t\
             $error(\"the other branch\");\n\t$endif\n\treturn 0;\n}}\n"
        );
        if let Err(errs) = analyze(&src) {
            panic!("{cond}: {:?}", messages(errs));
        }
    }
    let src = "const FT = 0.1f;\ndouble gd = (double)FT;\nfn int main() => 0;\n";
    let prog = analyze(src).unwrap_or_else(|errs| panic!("{:?}", messages(errs)));
    let gd = prog
        .globals
        .iter()
        .find(|g| g.name == "gd")
        .and_then(|g| g.init.as_ref());
    let want = f64::from(0.1f32).to_le_bytes();
    assert!(
        matches!(gd, Some(hir::GlobalInit::Bytes(b)) if b[..] == want[..]),
        "a float constant read as double keeps its float value: {gd:?}"
    );
}

/// A compile-time condition reads a constant slice, byte string, or
/// array of a distinct element type, and the target of a constant pointer.
#[test]
fn compile_time_conditions_read_slices_byte_strings_and_pointees() {
    let src = "typedef MyInt = int;\ntypedef Byte = char;\nconst int[] S = { -1, 2 };\n\
               const MyInt[] MS = { (MyInt)7, (MyInt)-8 };\nconst Byte[*] BY = (Byte[*])x\"0aff\";\n\
               const bool[<2>] BS = (bool[<2>])\"a\\0\";\nconst ichar* CP = (ichar*)\"\\xfe\";\n\
               fn int main()\n{\n\t$assert ((float[<2>])S)[0] == -1.0f;\n\t\
               $assert ((int[<2>])MS)[1] == -8;\n\t$assert (char)BY[1] == 255;\n\t\
               $assert BS[0] && !BS[1];\n\t$assert *CP == -2;\n\treturn 0;\n}\n";
    let msgs = |errs: Vec<C3Error>| errs.into_iter().map(|e| e.message).collect::<Vec<_>>();
    analyze(src).unwrap_or_else(|errs| panic!("{:?}", msgs(errs)));
}

/// `$error` and the message of `$assert` format their arguments with `%s`,
/// and `$echo` takes a constant; c3c 0.8.7's messages.
#[test]
fn compile_time_messages_format_their_constant_arguments() {
    for (src, line, want) in [
        (
            "$error \"x is %s, %s\", 5, int;\nfn int main() => 0;\n",
            1,
            "x is 5, int",
        ),
        (
            "fn int main()\n{\n\t$assert 1 == 2 : \"%s and %s\", 1 + 1, \"s\";\n\treturn 0;\n}\n",
            3,
            "2 and s",
        ),
        (
            "fn int main()\n{\n\t$error \"bad %d\", 1;\n\treturn 0;\n}\n",
            3,
            "Only '%s' is supported for compile time sprintf.",
        ),
        (
            "fn int main()\n{\n\tint x = 1;\n\t$echo x;\n\treturn 0;\n}\n",
            4,
            "Expected a constant value; a run-time variable here has none.",
        ),
    ] {
        let errs = analyze(src).expect_err(src);
        let at = LineMap::new(src).line_col(errs[0].span.start);
        assert_eq!((at.line, errs[0].message.as_str()), (line, want), "{src}");
    }
}

/// `@if` on a local declaration is a checked condition that must fold.
#[test]
fn a_local_if_attribute_is_a_checked_condition() {
    let main =
        |d: &str| alloc::format!("fn int main()\n{{\n\tint y = 1;\n\t{d}\n\treturn x;\n}}\n");
    assert_eq!(run_all(&main("int x @if(2) = 3;")), 3);
    assert_eq!(
        run_all(&main("int x @if((ichar)100 + (ichar)100 == 200) = 4;")),
        4
    );
    let src = main("int x @if(y > 0) = 3;");
    let errs = analyze(&src).expect_err(&src);
    let want = "Expected a boolean compile time constant; a run-time variable here has none.";
    assert!(errs.iter().any(|e| e.message == want), "{errs:?}");
}

/// A `$switch` folds its scrutinee and each `$case` with the scrutinee's
/// type; a range is for integers only, and a value may appear once.
#[test]
fn compile_time_switch_cases_take_the_scrutinee_type() {
    let body = |b: &str| alloc::format!("enum Ee {{ AA, BB, CC }}\nfn int main() {{ {b} }}\n");
    for (b, want) in [
        (
            "$switch 1 + int::max: $case int::min: return 1; $default: return 0; $endswitch",
            1,
        ),
        (
            "$switch (ichar)100 + (ichar)100: $case (ichar)-56: return 1; $case 200: return 2; \
             $default: return 0; $endswitch",
            2,
        ),
        (
            "$switch: $case 1 > 2: return 0; $case 2 > 1: return 1; $default: return 2; $endswitch",
            1,
        ),
        (
            "$switch int: $case float: return 0; $case int: return 1; $default: return 2; $endswitch",
            1,
        ),
        (
            "$switch 5: $case 1..3: return 0; $case 4..6: return 1; $default: return 2; $endswitch",
            1,
        ),
    ] {
        assert_eq!(run_all(&body(b)), want, "{b}");
    }
    for (b, want) in [
        (
            "$switch Ee.BB: $case Ee.AA..Ee.CC: return 1; $default: return 0; $endswitch",
            "$case ranges are only allowed for integers.",
        ),
        (
            "$switch 3: $case 3: return 1; $case 3: return 2; $endswitch return 0;",
            "'3' appears more than once.",
        ),
        (
            "$switch 5: $case 3..1: return 0; $default: return 2; $endswitch",
            "The end of a range must be less or equal to the beginning.",
        ),
    ] {
        let errs = analyze(&body(b)).expect_err(b);
        assert!(errs.iter().any(|e| e.message == want), "{b}: {errs:?}");
    }
}

#[test]
fn a_compile_time_condition_without_a_value_names_its_construct() {
    let src = "fn int foo() => 1;\nfn int main()\n{\n\tint x = 1;\n\t$if x > 0:\n\t\treturn 1;\n\t\
               $endif\n\t$assert(foo() == 1);\n\t$assert(1 == 1) : 5;\n\treturn 0;\n}\n";
    let errs = analyze(src).expect_err(src);
    let lines = LineMap::new(src);
    let found: Vec<(u32, u32, &str)> = errs
        .iter()
        .map(|e| {
            let at = lines.line_col(e.span.start);
            (at.line, at.col, e.message.as_str())
        })
        .collect();
    let base = "Compile time evaluation requires a compile time constant value";
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!((found[0].0, found[0].1), (5, 6));
    assert!(
        found[0].2.starts_with(base) && found[0].2.contains("a run-time variable"),
        "{found:?}"
    );
    assert_eq!(found[1].0, 8);
    assert!(
        found[1].2.starts_with(base) && found[1].2.contains("a function call"),
        "{found:?}"
    );
    assert_eq!(found[2].2, "Expected a string as the error message.");
}

#[test]
fn constant_shift_counts_and_divisors_are_checked_after_folding() {
    let bitsize = "The shift (32) is not less than the bitsize of 'int'.";
    for (body, msg) in [
        ("x << (40 - 8)", bitsize),
        ("(char)x >> 32", bitsize),
        ("x << -1", "A shift must be a positive number."),
        (
            "x / (3 - 3)",
            "This expression evaluates to zero and division by zero is not allowed.",
        ),
        ("x % (2 - 2)", "Cannot perform % with a constant zero."),
    ] {
        let src = format!("fn int f(int x) => {body};\nfn int main() => f(1);\n");
        let errs = analyze(&src).expect_err(body);
        assert!(errs.iter().any(|e| e.message == msg), "{body}: {errs:?}");
    }
}

/// A member, element, lane, or associated value of a constant is a
/// constant operand, a union member when the initializer set it; a member
/// of a variable is not.
#[test]
fn constant_members_elements_and_lanes_are_constant_operands() {
    let decls = "union Pun { int a; float f; }\n\
                 struct Pair { int a; int[2] b; }\n\
                 enum Wid : (int w) { A { 33 }, B { 0 } }\n\
                 const Pun P = { .a = 40 };\n\
                 const Pair[2] TT = { { 1, { 2, 40 } }, {} };\n\
                 const int[<2>] V = { 7, 0 };\n\
                 Pair g = { 40, { 0, 3 } };\n";
    let bitsize = |n: u32| format!("The shift ({n}) is not less than the bitsize of 'int'.");
    let div = "This expression evaluates to zero and division by zero is not allowed.";
    for (body, msg) in [
        ("x << TT[0].b[1]", bitsize(40)),
        ("x / TT[1].a", String::from(div)),
        (
            "x % V[1]",
            String::from("Cannot perform % with a constant zero."),
        ),
        ("x >> Wid.A.w", bitsize(33)),
        ("x / Wid.B.w", String::from(div)),
        ("x << (int)\"abcd\".len * 10", bitsize(40)),
        ("x << P.a", bitsize(40)),
    ] {
        let src = format!("{decls}fn int f(int x) => {body};\nfn int main() => f(1);\n");
        let errs = analyze(&src).expect_err(body);
        assert!(errs.iter().any(|e| e.message == msg), "{body}: {errs:?}");
    }
    for body in ["x << (int)P.f", "x << g.a"] {
        let src = format!("{decls}fn int f(int x) => {body};\nfn int main() => f(1);\n");
        analyze(&src).unwrap_or_else(|e| panic!("{body}: {e:?}"));
    }
}

/// A union member of a constant folds only when it is the direct member
/// the initializer set, by designator or position; an unset union reads
/// as zero. Outcomes as c3c 0.8.7 gives them.
#[test]
fn constant_union_reads_take_the_initialized_member() {
    let decls = "alias Fp = fn int(int);\n\
                 fn int id(int x) => x;\n\
                 union Un { struct { int a; int b; } int x; }\n\
                 union Ar { int[2] arr; int y; }\n\
                 union Same { int p; int r; }\n\
                 struct Wk { int q; union { int m; int k; } }\n\
                 union Zero { char i; struct { char a; } }\n\
                 struct Wf { Fp f; union { int m; int k; } }\n\
                 const Wf WF = { .f = &id, .m = 40 };\n\
                 const Wf WG = { &id, 40 };\n";
    let folded = [
        "x << ((Ar){ .arr = { 40, 1 } }).arr[0]",
        "x << ((Same){ .p = 40 }).p",
        "x << ((Wk){ .q = 40, .m = 40 }).q",
        "x << ((Wk){ .q = 1, .m = 40 }).m",
        "x / ((Zero){}).a",
        "x << ((Wk){ 1, 40 }).m",
        "x << ((Same){ 40 }).p",
        "x << WF.m",
        "x << WG.m",
    ];
    for (read, name) in [
        ("((Un){ .a = 40 }).a", "a"),
        ("((Un){ .a = 40 }).x", "x"),
        ("((Un){ .a = 40 }).b", "b"),
        ("((Ar){ .arr = { 40, 1 } }).y", "y"),
        ("((Same){ .p = 40 }).r", "r"),
        ("((Wk){ .q = 1, .m = 40 }).k", "k"),
        ("((Same){ 40 }).r", "r"),
    ] {
        let src = format!("{decls}fn int f(int x) => x << {read};");
        let errs = analyze(&src).expect_err(read);
        assert_eq!(errs.len(), 1, "{read}: {errs:?}");
        assert_eq!(
            errs[0].message,
            format!("Could not fold to member '{name}' -- it wasn't the last assigned member.")
        );
    }
    for read in [
        "((Same){ .p = x }).r",
        "((Same){ .p = g }).r",
        "((Ar){ .arr = { 40, x } }).y",
        "((Wk){ .q = 1 }).k",
        "WF.k",
        "WG.k",
    ] {
        let src = format!("{decls}int g; fn int f(int x) => x << {read};");
        analyze(&src).unwrap_or_else(|e| panic!("{read}: {e:?}"));
    }
    let checked = |body: &str| {
        let src = format!("{decls}fn int f(int x) => {body};\nfn int main() => f(1);\n");
        let errs = analyze(&src).err().unwrap_or_default();
        errs.iter().any(|e| {
            e.message.starts_with("The shift (40)") || e.message.starts_with("This expression")
        })
    };
    for body in folded {
        assert!(checked(body), "{body} folds");
    }
}

/// A compile-time read of a member of a union constant is a constant only
/// when it names the member the initializer set, as c3c 0.8.7 rules.
#[test]
fn compile_time_union_reads_take_the_initialized_member() {
    let decls = "union Un { struct { int a; int b; } int x; }\n\
                 union Ar { int[2] arr; int y; }\n\
                 union Same { int p; int r; }\n\
                 const Un U = { .a = 40 };\n\
                 const Ar A = { .arr = { 40, 1 } };\n\
                 const Same SM = { .p = 40 };\n";
    let not_const =
        "Compile time evaluation requires a compile time constant value; a member here has none.";
    for (cond, folds) in [
        ("SM.p", true),
        ("A.arr[0]", true),
        ("U.a", false),
        ("U.x", false),
        ("A.y", false),
        ("SM.r", false),
    ] {
        let src = format!("{decls}fn int main() {{ $assert {cond} == 40; return 0; }}\n");
        let res = analyze(&src);
        if folds {
            res.unwrap_or_else(|e| panic!("{cond}: {e:?}"));
        } else {
            let errs = res.expect_err(cond);
            assert!(
                errs.iter().any(|e| e.message == not_const),
                "{cond}: {errs:?}"
            );
        }
    }
}

#[test]
fn mutable_globals_are_not_synthetic_constant_storage() {
    for src in [
        "int aa = bb; int bb = 3;",
        "int aa = 3; int bb = aa;",
        "int aa = 3; const int BB = aa;",
        "int[*] aa = bb; int[*] bb = {1, 2};",
        "int[*] aa = {bb[0]}; int[*] bb = {1, 2};",
    ] {
        let errors = analyze(src).expect_err(src);
        assert_eq!(errors.len(), 1, "{src}: {errors:?}");
        assert!(
            errors[0].message.contains("constant value"),
            "{src}: {errors:?}"
        );
    }
    for src in [
        "int* aa = &bb; int bb = 3;",
        "int[] aa = &bb; int[*] bb = {1, 2};",
        "int[*] aa = BB; const int[*] BB = {1,2};",
        "int* bb = &&42;",
    ] {
        analyze(src).expect(src);
    }
}

#[test]
fn global_initializers_detect_dependency_cycles_and_allow_addresses() {
    for src in [
        "int[*] aa = bb; int[*] bb = aa;",
        "int[<*>] aa = bb; int[<*>] bb = aa;",
        "int[*] aa = aa;",
        "int[*] aa = {bb[0]}; int[*] bb = {aa[0]};",
        "int[*] aa = {bb.len}; int[*] bb = {aa.len};",
    ] {
        let errors = analyze(src).expect_err(src);
        assert_eq!(errors.len(), 1, "{src}: {errors:?}");
        assert_eq!(errors[0].message, "Recursive definition of 'aa'.", "{src}");
        assert_eq!(errors[0].span.start as usize, src.find("aa").unwrap());
    }
    let src = "int aa = bb; int bb = aa;";
    let errors = analyze(src).expect_err(src);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0]
            .message
            .contains("initialization of the variable was circular")
    );
    assert_eq!(errors[0].span.start as usize, src.rfind("aa").unwrap());
    for src in [
        "int* aa = &bb[0]; int[*] bb = {1, 2};",
        "int[*] aa = {bb.len}; int[*] bb = {1, 2};",
        "struct Node { Node* next; } Node aa = { &bb }; Node bb = { &aa };",
    ] {
        analyze(src).expect(src);
    }
}

/// A constant whose initializer uses, directly or through other constants,
/// the constant being resolved is circular. As c3c does, it is reported once:
/// at the use that closes the cycle when the constant has a declared type,
/// and at the constant's name otherwise. Taking an address is not a use.
#[test]
fn constant_cycles_are_reported_at_the_first_revisit() {
    let circular = "This looks like the initialization of the variable was circular.";
    for (src, line, col, msg) in [
        (
            "struct Abc { int a; int b; }\nconst Abc X = { 2, Y };\nconst Y = X.b;\n",
            3,
            11,
            circular,
        ),
        (
            "alias Fp = fn int();\nfn int z() => 0;\nstruct Abc { Fp f; int[4] b; }\n\
             const Abc X = { &z, { Y[0], Y[1], Y[2], Y[3] } };\nconst int[4] Y = X.b;\n",
            5,
            18,
            circular,
        ),
        (
            "const A = B + 1;\nconst B = C * 2;\nconst C = A;\n",
            1,
            7,
            "Recursive definition of 'A'.",
        ),
        (
            "const Y = X;\nconst X = Y;\n",
            1,
            7,
            "Recursive definition of 'Y'.",
        ),
    ] {
        let src = format!("{src}fn int main() => 0;\n");
        let errs = analyze(&src).expect_err(&src);
        assert_eq!(errs.len(), 1, "{src}: {errs:?}");
        assert_eq!(errs[0].message, msg, "{src}");
        let at = LineMap::new(&src).line_col(errs[0].span.start);
        assert_eq!((at.line, at.col), (line, col), "{src}");
    }
    for src in [
        "struct Node { void* p; }\nconst Node A = { &B };\nconst Node B = { &A };\n",
        "const void* P = &P;\n",
    ] {
        let src = format!("{src}fn int main() => 0;\n");
        analyze(&src).expect(&src);
    }
}

/// A constant is resolved on its first use, wherever it is declared: from
/// another constant, an array length, or an `$assert`. A constant naming an
/// aggregate constant has the value converted to its own type.
#[test]
fn constants_resolve_on_first_use() {
    let src = "const int A = B * 2;\nint[A] arr;\nconst B = C + 1;\nconst C = 3;\n\
               struct IntW { inline int v; int z; }\nconst int CII = CI;\n\
               const IntW CI = { 9, 10 };\n\
               fn int main() { $assert A == 8; $assert CII == 9; return arr.len; }\n";
    analyze(src).expect(src);
}

fn parsed_unit((name, src): (&str, &str)) -> SourceUnit {
    SourceUnit {
        default_module: String::new(),
        file_name: String::from(name),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(src).unwrap(),
    }
}

#[test]
fn constant_cycle_reports_the_original_declaration_in_another_file() {
    let first = "module t;\n\n\nconst FIRST = SECOND;\n";
    let units = [
        ("a.c3", first),
        ("b.c3", "module t;\nconst SECOND = FIRST;\n"),
    ]
    .map(parsed_unit);
    let errors = analyze_units(&units, crate::badc_codegen::target::Target::LinuxX64)
        .expect_err("circular definition");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "Recursive definition of 'FIRST'.");
    assert_eq!(errors[0].file.as_deref(), Some("a.c3"));
    assert_eq!(errors[0].span.start as usize, first.find("FIRST").unwrap());
}

// Deliberately corrupt the checked tree. Neither lowering path may turn
// an unsupported expression into a successful source-level zero.
fn lower_invalid_initializer(src: &str, invalid: hir::TypedExprKind) {
    let mut typed = analyze(src).unwrap();
    let main = typed.fns.iter_mut().find(|f| f.name == "main").unwrap();
    let hir::TypedStmtKind::VarInit {
        init: Some(value), ..
    } = &mut main.body[0].kind
    else {
        panic!("expected an initializer");
    };
    value.kind = invalid;
    lower_to_program(&typed, crate::Target::LinuxX64, LowerOptions::default());
}

#[test]
#[should_panic(expected = "internal compiler error: cannot lower an array literal as scalar")]
fn scalar_lowering_refuses_an_unhandled_form() {
    lower_invalid_initializer(
        "fn int main() { int x = 1; return x; }",
        hir::TypedExprKind::ArrayLit(Vec::new()),
    );
}

#[test]
#[should_panic(expected = "internal compiler error: cannot store a C string literal as aggregate")]
fn aggregate_lowering_refuses_an_unhandled_form() {
    lower_invalid_initializer(
        "fn int main() { int[2] x = {1, 2}; return x[0]; }",
        hir::TypedExprKind::CStringLit(Vec::new()),
    );
}

#[test]
#[should_panic(expected = "internal compiler error: associated value on non-enum")]
fn scalar_association_cannot_silently_read_a_non_enum() {
    let int = types::TypeId::INT;
    lower_invalid_initializer(
        "fn int main() { int x = 1; return x; }",
        hir::TypedExprKind::EnumAssoc {
            enum_ty: int,
            expr: alloc::boxed::Box::new(hir::TypedExpr {
                kind: hir::TypedExprKind::Const(types::ConstVal::Int(0)),
                ty: int,
                span: span::Span::DUMMY,
            }),
            assoc_idx: 0,
        },
    );
}

#[test]
#[should_panic(expected = "internal compiler error: missing associated value 0")]
fn aggregate_association_requires_all_variant_values() {
    let mut typed = analyze(
        "enum Mode : (int[2] pair) { A { {1,2} }, B { {3,4} } } \
         fn int get(Mode m) { int[2] x = m.pair; return x[0]; } \
         fn int main() => get(Mode.B);",
    )
    .unwrap();
    let layout = typed
        .types
        .entries
        .iter_mut()
        .find_map(|entry| match &mut entry.kind {
            types::TypeKind::Enum(layout) => Some(layout),
            _ => None,
        })
        .unwrap();
    layout.variants[1].assoc_values.clear();
    lower_to_program(&typed, crate::Target::LinuxX64, LowerOptions::default());
}

#[test]
fn imported_constant_spans_separate_the_read_from_its_initializer() {
    let app = "module app;\nimport library;\nfn int get() => library::NUMBER;\n\
               fn String pick(int index) => library::WORDS[index];\n";
    let library = "module library;\n\n\n\n\nconst int NUMBER = 42;\n\
                   const String[2] WORDS = { \"first\", \"second\" };\n";
    let files = [("app.c3", app), ("library.c3", library)];
    let units = files.map(parsed_unit);
    let target = crate::badc_codegen::target::Target::LinuxX64;
    let typed = analyze_units(&units, target).unwrap();
    let get = typed.fns.iter().find(|f| f.name == "get").unwrap();
    let hir::TypedStmtKind::Return(Some(value)) = &get.body[0].kind else {
        panic!("expected a return");
    };
    assert_eq!(get.source_file, 0);
    assert_eq!(
        value.span.start as usize,
        app.find("library::NUMBER").unwrap()
    );

    let opts = LowerOptions {
        runtime_checks: false,
        test_mode: false,
        object_group: None,
        debug_sources: files
            .map(|(name, src)| (String::from(name), LineMap::new(src)))
            .into(),
        primary_source_idx: 0,
    };
    let program = lower_to_program(&typed, target, opts);
    let funcs = crate::badc_codegen::ssa::bodies::prebuilt(&program);
    let init = funcs.iter().find(|f| f.name == "__c3_global_init").unwrap();
    assert!(
        init.inst_src
            .iter()
            .any(|src| src.file == 1 && src.line == 7),
        "{:?}",
        init.inst_src
    );
    assert!(
        init.inst_src
            .iter()
            .all(|src| src.line == 0 || src.file == 1)
    );
}

#[test]
fn imported_macro_debug_rows_belong_to_the_call_site() {
    let app = "module app;\nimport library;\nfn int run(int x)\n{\n\
               int y = library::twice(x);\nreturn y;\n}\n";
    // The definition offsets extend past the end of the calling file.
    let library = "module library;\n\
        macro int add(int x) { int a = x + 1; return a; }\n\
        macro int twice(int x)\n{\nint b = x - 1;\nreturn add(x) + b;\n}\n";
    for files in [
        [("app.c3", app), ("library.c3", library)],
        [("library.c3", library), ("app.c3", app)],
    ] {
        let units = files.map(parsed_unit);
        let target = crate::badc_codegen::target::Target::LinuxX64;
        let typed = analyze_units(&units, target).unwrap();
        let run = typed.fns.iter().find(|f| f.name == "run").unwrap();
        let caller = files.iter().position(|f| f.0 == "app.c3").unwrap();
        let call = app.find("library::twice").unwrap() as u32;
        assert_eq!(run.source_file, caller as u32);
        for name in ["a", "b"] {
            let local = run.locals.iter().find(|l| l.name == name).unwrap();
            assert_eq!(local.decl, call);
        }
        let opts = LowerOptions {
            runtime_checks: false,
            test_mode: false,
            object_group: None,
            debug_sources: files
                .map(|(name, src)| (String::from(name), LineMap::new(src)))
                .into(),
            primary_source_idx: caller,
        };
        let program = lower_to_program(&typed, target, opts);
        let funcs = crate::badc_codegen::ssa::bodies::prebuilt(&program);
        let body = funcs.iter().find(|f| f.name == run.link_name).unwrap();
        let rows = &body.inst_src;
        assert!(rows.iter().any(|src| src.offset == call), "{rows:?}");
        assert!(rows.iter().any(|src| src.line == 6), "{rows:?}");
        assert!(
            rows.iter().all(
                |src| src.line == 0 || (src.file == caller as u32 && matches!(src.line, 5 | 6))
            ),
            "{rows:?}"
        );
    }
}

/// A constant first used inside `$defined` is checked again after the
/// probe, so its own error is reported, once.
#[test]
fn a_constant_first_used_in_a_probe_reports_its_errors() {
    let src = "fn int z() => 0;\nbool g = $defined(F + 1);\n\
               const int F = (int)(iptr)&z + missing;\nfn int main() => (int)g;\n";
    let errs = analyze(src).expect_err(src);
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(LineMap::new(src).line_col(errs[0].span.start).line, 3);
}

/// A constant naming a `@weak` constant has the value of the declaration
/// that replaces it, in either order of the two and when an `@if` reads it.
#[test]
fn a_weak_constant_is_replaced_before_its_first_use() {
    for src in [
        "module m;\nconst X @weak = 0;\nconst Y = X;\n\
         fn int main() { $assert Y == 5; return g(); }\n\
         module m @if(Y == 5);\nfn int g() => 5;\nmodule m;\nconst X = 5;\n",
        "module m;\nconst X = 5;\nmodule m;\nconst X @weak = 0;\nconst Y = X;\n\
         fn int main() { $assert Y == 5; return g(); }\n\
         module m @if(Y == 5);\nfn int g() => 5;\n",
    ] {
        analyze(src).expect(src);
    }
}

/// c3c's C-backend spelling of an external name (`c_sanitize_name`).
fn c_sanitize(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            '.' => out.push_str("__"),
            '*' => out.push('p'),
            c if c.is_ascii_alphanumeric() || c == '_' => out.push(c),
            _ => out.push('_'),
        }
    }
    out
}

/// The external names and `cname` strings of `@export`, `@cname`, and the
/// module attributes across module depths, declaration kinds, and generic
/// instances are c3c's (`demos/c3/extern_names.py`); symbols compare in
/// c3c's C-backend spelling.
#[test]
fn external_names_and_cnames_follow_c3c() {
    let text = include_str!("../../tests/fixtures/c3/extern_names.txt");
    // Splitting on "\n== " would leave a trailing '\r' on each result in a CRLF checkout.
    let text = text.replace("\r\n", "\n");
    let mut cases = 0;
    for block in text.split("\n== ").skip(1) {
        let (name, rest) = block.split_once('\n').unwrap();
        let is_src = |l: &&str| !l.starts_with("-> ") && !l.starts_with(":: ");
        let mut src = rest.lines().filter(is_src).collect::<Vec<_>>().join("\n");
        if let Some(want) = rest.lines().find_map(|l| l.strip_prefix("-> ")) {
            let got = match analyze(&src) {
                Ok(typed) => {
                    let fns = (typed.fns.iter())
                        .filter(|f| f.is_exported)
                        .map(|f| &f.link_name);
                    let globals = (typed.globals.iter())
                        .filter(|g| g.is_exported)
                        .map(|g| &g.link_name);
                    let mut syms: Vec<String> = (fns.chain(globals))
                        .filter(|n| !n.starts_with("std") && !n.starts_with("__"))
                        .map(|n| c_sanitize(n))
                        .collect();
                    syms.sort();
                    syms.join(" ")
                }
                Err(errs) => (errs.iter())
                    .map(|e| format!("error: {}", e.message))
                    .find(|m| m == want)
                    .unwrap_or_else(|| format!("{errs:?}")),
            };
            assert_eq!(got, want, "{name}");
        }
        for (expr, value) in (rest.lines().filter_map(|l| l.strip_prefix(":: ")))
            .map(|l| l.split_once(" = ").unwrap())
        {
            src.push_str(&format!("\n$assert {expr} == \"{value}\";"));
        }
        if rest.lines().any(|l| l.starts_with(":: ")) {
            analyze(&src).unwrap_or_else(|errs| panic!("{name}: {errs:?}"));
        }
        cases += 1;
    }
    assert_eq!(cases, 72);
}

/// Generic value arguments that c3c names alike make one instance, `2` and
/// `2u`, `7` and `(char)7`; a typedef's value makes its own.
#[test]
fn generic_value_arguments_of_one_value_make_one_instance() {
    let src = "module gm <N>;\nstruct Box { int[N] a; }\nmodule gt <N>;\nstruct Tag { int v; }\n\
               module app;\nimport gm, gt;\ntypedef Dn = int;\n\
               alias Cs = gt::Tag{(char)7};\nalias Ds = gt::Tag{(Dn)7};\n\
               fn int main() {\n\
                 gm::Box{2} a; gm::Box{2u} b; a = b;\n\
                 int same = (gt::Tag{7}::typeid == Cs::typeid) ? 1 : 0;\n\
                 int other = (gt::Tag{7}::typeid == Ds::typeid) ? 1 : 0;\n\
                 return (int)a.a.len * 100 + same * 10 + other;\n\
               }\n";
    assert_eq!(run_all(src), 210);
    let different = src.replace("gm::Box{2u} b", "gm::Box{3u} b");
    let errs = analyze(&different).expect_err(&different);
    assert!(
        errs.iter()
            .any(|e| { e.message == "cannot implicitly convert `gm::Box{3}` to `gm::Box{2}`" }),
        "{errs:?}"
    );
}

#[test]
fn generic_instance_diagnostics_distinguish_named_values() {
    let head = "module gm <N>; struct Box { int value; } module app; import gm; \
                enum State { UP, DOWN } typedef Number = int; faultdef OOPS, OTHER;";
    for (left, right) in [
        ("2", "(Number)2"),
        ("State.UP", "State.DOWN"),
        ("OOPS", "OTHER"),
    ] {
        let src =
            format!("{head} fn void f() {{ gm::Box{{{left}}} a; gm::Box{{{right}}} b; a = b; }}");
        let errors = analyze(&src).expect_err(&src);
        let expected =
            format!("cannot implicitly convert `gm::Box{{{right}}}` to `gm::Box{{{left}}}`");
        assert!(errors.iter().any(|e| e.message == expected), "{errors:?}");
    }
    let src = format!(r#"{head} $assert false : "fault %s", OOPS;"#);
    let errors = analyze(&src).expect_err(&src);
    assert!(
        errors.iter().any(|e| e.message == "fault OOPS"),
        "{errors:?}"
    );
}

/// A generic value argument naming an enum value through its module, and a
/// property of a generic type written with its module path, are
/// expressions; a parenthesized type path before `{` stays a compound
/// literal.
#[test]
fn path_qualified_type_values_and_properties_parse_as_expressions() {
    let src = "module k <N>;\nfn int kf() => (int)N;\n\
               module h;\nenum En { AA, BB }\nstruct Pt { int x; int y; }\n\
               module g <Type>;\nstruct Box { Type v; }\n\
               module app;\nimport k, h, g;\n\
               fn int main() {\n\
                 typeid t = g::Box{int}::typeid;\n\
                 int n = (int)g::Box{int}::cname.len;\n\
                 int p = (h::Pt){ .x = 4, .y = 5 }.y;\n\
                 int q = (g::Box{int}){ .v = 6 }.v;\n\
                 return k::kf{h::En.BB}() * 100 + n + (t == int::typeid ? 1000 : 0) + p * 10 + q;\n\
               }\n";
    assert_eq!(run_all(src), 166);
}

/// A generic value argument is a compile-time integer, bool, enum, or fault
/// constant, a constdef value as its backing type; c3c 0.8.7 refuses the
/// others with these messages.
#[test]
fn generic_value_arguments_are_integer_bool_enum_or_fault_constants() {
    let head = "module k <N>;\nfn int kf() => 1;\nmodule h;\nenum En { AA, BB }\n\
                constdef Cd : int { X = 5 }\nconstdef Cs : String { P = \"p\" }\n\
                typedef Dn = int;\nfaultdef BAD;\nmodule app;\nimport k, h;\n";
    let only = "Only integer, bool, fault and enum values may be generic arguments.";
    for (arg, msg) in [
        ("1.5", only),
        ("\"s\"", only),
        ("h::Cs.P", only),
        ("null", only),
        ("(int*)null", only),
        ("ARR", only),
        ("v", "Expected a compile time expression."),
        ("(h::En)5", "The value '5' exceeds the max ordinal '1'."),
    ] {
        let src = format!(
            "{head}const int[2] ARR = {{ 1, 2 }};\n\
             fn int main() {{ int v = 3; return k::kf{{{arg}}}(); }}\n"
        );
        let errs = analyze(&src).expect_err(&src);
        assert!(errs.iter().any(|e| e.message == msg), "{arg}: {errs:?}");
    }
    let src = format!(
        "{head}const fault NF = {{}};\nfn int main() => k::kf{{3}}() + k::kf{{true}}() \
         + k::kf{{h::En.BB}}() + k::kf{{h::Cd.X}}() + k::kf{{(h::Dn)4}}() + k::kf{{h::BAD}}() \
         + k::kf{{NF}}() - 7;\n"
    );
    assert_eq!(run_all(&src), 0);
}

/// A compile-time variable and a generic value argument fold with their
/// operands' types and wrap as those types do (c3c 0.8.7).
#[test]
fn compile_time_variables_and_generic_values_wrap_to_their_types() {
    let src = "module gm <N>;\n\
         fn uint val() => N;\n\
         module m;\n\
         import gm;\n\
         macro int f()\n\
         {\n\
           var $x = 0u;\n\
           $x = $x - 1;\n\
           $if ($x == 4294967295):\n\
             return 1;\n\
           $else\n\
             return 2;\n\
           $endif\n\
         }\n\
         macro int g()\n\
         {\n\
           var $y = (char)255;\n\
           $y++;\n\
           $y += 1;\n\
           return $y;\n\
         }\n\
         macro int h()\n\
         {\n\
           char $z = 250;\n\
           $z += 10;\n\
           return $z;\n\
         }\n\
         fn int main() => f() + (int)gm::val{(0u - 1) >> 31}() + g() + h() - 263;\n";
    assert_eq!(run_all(src), 0);
}

#[test]
fn compile_time_loop_operands_and_messages_must_be_constant() {
    for body in [
        "$for var $i = 0; $i < n; $i++: $endfor",
        "$for var $i = n; $i < 4; $i++: $endfor",
        "$for var $i = 0; $i < 1; $i += n: $endfor",
        "$foreach $v : { 1, n }: $endforeach",
        "int[2] a = { 1, 2 }; $foreach $v : a: $endforeach",
        "String s = \"x\"; $assert(true) : s;",
    ] {
        let src = format!("fn int main() {{ int n = 3; {body} return 0; }}");
        analyze(&src).expect_err(&src);
    }
    analyze("int g = 5; constdef Bar : int { X = g }").unwrap_err();
}

#[test]
fn compile_time_loops_fold_values_with_their_types() {
    let src = r#"
        fn int main() {
            int total;
            $for var $i = (0u - 1) >> 31; $i < ((0u - 1) >> 30); $i++:
                total += (int)$i;
            $endfor
            $foreach $x : { (0u - 1) >> 30, 1 + int::max < 0 ? 4 : 5 }:
                total += (int)$x;
            $endforeach
            return total;
        }
    "#;
    assert_eq!(run_all(src), 10);
}

/// A layout first needed while a macro of another module expands, or while
/// a generic module is instantiated, is computed in its declaration's
/// context, before the declarations it reads.
#[test]
fn a_layout_first_needed_in_a_macro_or_a_generic_instance_is_computed_in_place() {
    let src = "module lib;\n\
               macro usz @sz($Type) => $Type::size * 2;\n\
               module gen <Type>;\n\
               struct Wrap { Type v; char tail; }\n\
               module app;\n\
               import lib, gen;\n\
               const K = lib::@sz(Big);\n\
               struct Holder { char[lib::@sz(Big)] h; }\n\
               alias Wb = gen::Wrap{Big};\n\
               const W = Wb::size;\n\
               fn int main() => (int)(K + Holder::size + W) - 66;\n\
               struct Big { char[Late::size + 1] a; }\n\
               struct Late { int x; int y; int z; }\n";
    assert_eq!(run_all(src), 0);
}

#[test]
fn layout_reads_resolve_chains_and_enclosing_offsets() {
    let mut src = String::from(
        "const SECOND = FIRST + 1;\n\
         const FIRST = Sx0::size;\n\
         struct Outer { Sx0 head; char tail; }\n",
    );
    for i in 0..24 {
        src.push_str(&format!(
            "struct Sx{i} {{ char[Sx{}::size + 1] a; }}\n",
            i + 1
        ));
    }
    src.push_str(
        r#"
        struct Sx24 { char a; }
        struct Direct { char[Late::size] x; }
        struct Late { int a; int b; }
        $assert(SECOND == 26);
        $assert(Outer::size == 26);
        $assert(Direct::size == 8);
        fn int main() {
            Outer s;
            s.tail = 41;
            s.head.a[24] = 7;
            return s.tail;
        }
    "#,
    );
    assert_eq!(run_all(&src), 41);
    for src in [
        "struct Node { char[Node::size] a; }",
        "alias Items = Node[2]; struct Node { Items data; }",
        "typedef Link = Node; struct Node { Link value; }",
        "struct Node { char[Other::size] a; } struct Other { Node b; }",
        "struct Node { int a; } const SIZE = $reflect(Node).size;",
    ] {
        analyze(src).expect_err(src);
    }
}

#[test]
fn layout_reads_in_aliases_and_conditions_use_completed_members() {
    let src = r#"
        struct Present @if(Marker::size == 4) { char c; }
        struct Marker { int n; }
        alias Values = int[Pair::size];
        struct Pair { Real a; Other b; }
        typedef Real = double;
        alias Other = double;
        $assert(Present::size == 1);
        fn int main() => (int)Values::size;
    "#;
    assert_eq!(run_all(src), 64);
}

#[test]
fn generic_alias_layout_waits_for_its_members_aliases() {
    analyze(
        r#"
        module test;
        import holder;
        alias Container = Pair{int};
        typedef Item = Later;
        alias Later = long[6];
        $assert Item::size == 48;
        $assert Container::size == 56;
        struct Link { Link[3]* previous; }

        module holder <Type>;
        import test;
        struct Pair { Type a; Item item; }
    "#,
    )
    .expect("the field uses the completed typedef");
}

#[test]
fn checked_arithmetic_in_array_lengths_macro_arguments_and_lists() {
    let src = r#"
        alias Arr = int[(0u - 1) >> 30];
        macro int get($n) => (int)$n;
        int enabled @if((0u - 1) >> 30 == 3) = 1;
        fn int main() {
            Arr a;
            var $xs = { (0u - 1) >> 30 };
            uint[1] $ys = { (0u - 1) >> 30 };
            uint[] $zs = { (0u - 1) >> 30 };
            int[5] selected = { [((0u - 1) >> 30)] = 7 };
            return (int)a.len + get((0u - 1) >> 30) + enabled +
                (int)$xs[0] + (int)$ys[0] + (int)$zs[0] + selected[3];
        }
    "#;
    assert_eq!(run_all(src), 23);
}

#[test]
fn checked_constants_do_not_skip_casts_or_unselected_operands() {
    for declaration in [
        "int[(int?)4] x;",
        "int[true] x;",
        "int[true ? 2 : (fault)1] x;",
        "int x @align((int?)4);",
        "int[4] x = { [(int?)2] = 1 };",
        "const VAL = take((int)int::typeid);",
        "const VAL = take(1 == (fault)1);",
        "const VAL = take(true ? 1 : (fault)1);",
        "const VAL = take((char[2]){256, 0});",
    ] {
        let src = format!("macro int take($value) => 1; {declaration}");
        analyze(&src).expect_err(declaration);
    }
}

#[test]
fn compile_time_arguments_and_elements_check_the_declared_type() {
    for declaration in [
        "macro int take(char $v) => 1; const VAL = take(256);",
        "macro int take(char $v = 256) => 1; const VAL = take();",
        "macro int take(int $v) => 1; const VAL = take(1.5);",
        "macro int take(bool $v) => 1; const VAL = take(2);",
        "macro void @emit(; @body(char $v)) { @body(256); } \
         fn void f() { @emit(;$x) { $echo $x; }; }",
        "macro void @emit(; @body(char $v)) { @body(1); } \
         fn void f() { @emit(;int $x) { $echo $x; }; }",
        "fn void f() { char[1] $a = { 256 }; }",
        "fn void f() { char[] $a = { 256 }; }",
        "fn void f() { char[1] $a = {}; $a[0] = 256; }",
        "fn void f() { char[1] $a = {}; $a[0] += 256; }",
    ] {
        analyze(declaration).expect_err(declaration);
    }
    analyze(
        "macro int take(char $v) => $v; const VAL = take(255); $assert VAL == 255; \
         macro void @emit(; @body(char $v)) { @body(255); } \
         fn void f() { char[1] $a = {}; $a[0] += 255; $assert $a[0] == 255; \
             @emit(;$x) { $assert $x == 255; }; }",
    )
    .expect("the largest char fits");
}

#[test]
fn compile_time_element_updates_resolve_the_slot_once() {
    analyze(
        r#"
        fn void f() {
            int[3] $a = { 4, 5, 6 };
            int $i = 0;
            int $old = $a[$i++]++;
            $assert $i == 1 && $old == 4 && $a[0] == 5;
            int $next = ++$a[$i++];
            $assert $i == 2 && $next == 6 && $a[1] == 6;
            int $value = ($a[^$i--] -= 2);
            $assert $i == 1 && $value == 4 && $a[1] == 4;
            $a[$i--] += ++$a[2];
            $assert $i == 0 && $a[1] == 11 && $a[2] == 7;
            int $stored = ($a[$i++] = 9);
            $assert $stored == 9 && $i == 1 && $a[0] == 9;
            char[3] $bytes = {};
            $assert $Typeof(($bytes[0] = 3)) == char;
            $assert $Typeof(($bytes[1] += 4)) == char;
        }
        "#,
    )
    .expect("a compile-time assignment reads, writes and returns the same element");
}

#[test]
fn distinct_integer_updates_check_the_same_operand_at_compile_time_and_runtime() {
    for name in ["n", "$n"] {
        let check = |body: &str| {
            let src =
                format!("typedef Count = int; fn void f() {{ Count {name} = (Count)2; {body} }}");
            analyze(&src)
        };
        check(&format!("{name} += (short)1; {name} -= 1;"))
            .expect("representable integer operands");
        check(&format!("{name} += 2147483648l;"))
            .expect_err("a wide constant cannot be narrowed to Count");
    }
    for decl in ["Count n = 2;", "Count $n = 2;"] {
        analyze(&format!("typedef Count = int; fn void f() {{ {decl} }}"))
            .expect_err("an integer initializer needs a cast to the distinct type");
    }
}

#[test]
fn vector_broadcasts_are_contextual() {
    for body in [
        "int[<2>] v; v = x;",
        "int[<3>] v; v.xy = x;",
        "take(x);",
        "int[<2>][1] array = { x };",
    ] {
        let src = format!("fn void take(int[<2>] v) {{}} fn void f(int x) {{ {body} }}");
        analyze(&src).expect_err(body);
    }
    analyze("fn int[<2>] f(int x) => x;").expect_err("returning a scalar as a vector");
    analyze(
        "fn void take(int[<2>] v) {} fn void f(int x) { \
             int[<3>] v = x; v += 3; v.xy += x; take((int[<2>])x); \
             int[<3>] shifted = 1 << v; }",
    )
    .expect("broadcasts in declarations, operators and explicit casts");
}

/// Type groups select the same rule in a cast and an implicit conversion.
/// Pointer-sized representations only convert to sufficiently wide integers.
#[test]
fn explicit_casts_require_a_rule_for_the_type_pair() {
    for body in [
        "void* p = (void*)1.5;",
        "int x; float f = (float)&x;",
        "int x = (int)OOPS;",
        "fault f = (fault)1;",
        "typeid t = (typeid)0;",
        "typeid t = (typeid)null;",
        "float f = (float)null;",
        "int[2] a; int[<4>] v = (int[<4>])a;",
        "int[<2>] v; long[2] a = (long[2])v;",
        "int[] a; long[] b = (long[])a;",
        "any a; int x = (int)a;",
        "int[<2>] v; long x = (long)v;",
        "int x = (int)int::typeid;",
        "var $x = (int?)5;",
        "void* p; any a = p;",
        "int[] s; int[2]* p = s;",
    ] {
        let src = format!("faultdef OOPS; fn void test() {{ {body} }}");
        analyze(&src).expect_err(body);
    }
    analyze(
        "faultdef OOPS; fn void test(int* p, int[] s) { \
             long t = (long)int::typeid; long f = (long)OOPS; long x = (long)p; \
             any a = p; int* q = s; int[2]* r = (int[2]*)s; }",
    )
    .expect("pointer-width integer casts and permitted pointer conversions");
}

#[test]
fn builtin_names_and_invocations_have_distinct_compile_time_semantics() {
    analyze(
        r#"
        $assert $defined($$sin);
        $assert !$defined($$bas);
        $assert $defined($$veccompeq, $$str_upper, $$atomic_fetch_add, $$sysclock);
        $assert $defined($$sin(1.0));
        $assert !$defined($$LINE());
        $assert $defined($$LINE, $$DATE);
        const VALUE = $$rnd();
        fn void f() {
            $Typeof($$sysclock()) t = $$sysclock();
            $assert $defined($$FUNCTION);
            (void)&$$FUNCTION;
            $if false: $$trap; $endif
        }
        "#,
    )
    .expect("an existence probe can name a function without calling it");
    for (src, message) in [
        (
            "fn void f() { $$trap; }",
            "A builtin must be followed by ().",
        ),
        (
            "fn void f() { $$sin; }",
            "A builtin must be followed by ().",
        ),
        ("const VALUE = $$rnd;", "A builtin must be followed by ()."),
        (
            "fn void f() { $Typeof($$sysclock) x; }",
            "A builtin function has no defined type.",
        ),
        ("fn void f() { $$bas.item; }", "Unsupported builtin 'bas'."),
        ("const VALUE = $$TIME();", "This value cannot be invoked"),
        (
            "fn void f() { (void)$$FILE(1); }",
            "This value cannot be invoked",
        ),
    ] {
        let errors = analyze(src).expect_err(src);
        assert!(errors[0].message.starts_with(message), "{src}: {errors:?}");
    }
}

#[test]
fn builtin_members_are_checked_before_the_if_body_layout() {
    let src = "module std::test;\nfn int main()\n{\n    if ($$veccompne.type == int::typeid)\n    return 0;\n}";
    let errors = analyze(src).expect_err("a builtin has no fields");
    let message = "Builtin functions have neither methods nor fields.";
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, message, "{errors:?}");
    assert_eq!(
        errors[0].span.start as usize,
        src.find("$$veccompne").unwrap()
    );
    let errors = analyze("fn void f() { if ($$popcount.item) return; else {} }").unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, message);
    for expr in [
        "$$popcount.item()",
        "($$popcount).item()",
        "$$sysclock.item",
    ] {
        let errors = analyze(&format!("fn void f() {{ (void){expr}; }}")).unwrap_err();
        assert_eq!(errors[0].message, message, "{expr}: {errors:?}");
    }
    analyze(
        "fn int int.plus(int self) => self + 1;
         fn void f() {
             (void)$$popcount(1).plus();
             (void)$$C_INT_SIZE.plus();
             (void)$$DATE.len;
             $assert(!$defined($$popcount.item));
             $assert(!$defined($$popcount.item()));
         }",
    )
    .expect("constants and call results are values, and failed probes are allowed");
    let errors = analyze("fn void f() { (void)$$sysclock().item; }").unwrap_err();
    assert!(!errors.iter().any(|e| e.message == message), "{errors:?}");
}

#[test]
fn single_line_if_and_switch_cases_observe_statement_boundaries() {
    for (stmt, message) in [
        ("if (true)\n unknown();", "The 'then' part"),
        (
            "if (true) unknown(); else {}",
            "if-statements with an 'else'",
        ),
        ("if (true) {} else unknown();", "An 'else' must"),
        (
            "if (true) {} else if (true) unknown();",
            "An 'else if' must",
        ),
        (
            "if (true) {} else if (true)\n unknown();",
            "The 'then' part",
        ),
    ] {
        let errors = analyze(&format!("fn void f() {{ {stmt} }}")).unwrap_err();
        assert_eq!(errors.len(), 1, "{stmt}: {errors:?}");
        assert!(errors[0].message.starts_with(message), "{stmt}: {errors:?}");
    }
    analyze("fn void f() { $if false: if (true)\n unknown(); $endif }")
        .expect("the body of an inactive compile-time branch is not analyzed");
    for (stmt, message) in [
        ("if (x > 1)\n return 1;", "The 'then' part"),
        (
            "switch (x) { case 1, 2: return 1; }",
            "Missing ':' after case",
        ),
    ] {
        let src = format!("fn int f(int x) {{ {stmt} return 0; }}");
        let errs = analyze(&src).expect_err(stmt);
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert!(errs[0].message.starts_with(message), "{errs:?}");
        assert!(src[errs[0].span.start as usize..].starts_with('1'));
    }
    analyze(
        "fn int f(int x) { if (\nx > 1) return 1; if (x < 0)\n { return -1; } \
             switch (x) { case 0: case 1: return 2; } return 0; }",
    )
    .expect("same-line statements, blocks and successive cases");
}

#[test]
fn pointer_offsets_and_constant_casts_observe_target_size() {
    for (stmt, message) in [
        ("p += n + 4;", "an explicit cast to 'sz' (long)"),
        ("p -= n + 4;", "widening"),
        (
            "p += u;",
            "'usz' (ulong) cannot implicitly be narrowed to 'sz' (long)",
        ),
        ("p -= u;", "narrowed"),
        ("p = p - u;", "narrowed"),
        ("p = (char*)(sz)-1;", "does not fit in a pointer"),
        ("Action a = (Action)(sz)-1;", "does not fit in a pointer"),
    ] {
        let src =
            format!("alias Action = fn void(void*); fn void f(char* p, int n, usz u) {{ {stmt} }}");
        let errs = analyze(&src).expect_err(stmt);
        assert_eq!(errs.len(), 1, "{stmt}: {errs:?}");
        assert!(errs[0].message.contains(message), "{stmt}: {errs:?}");
        if stmt.contains("(sz)-1") {
            assert!(src[errs[0].span.start as usize..].starts_with("(sz)-1"));
        }
    }
    analyze(
        "alias Action = fn void(void*); fn void f(char* p, int n, usz u, sz s) { \
             p += n; p += (sz)(n + 4); p += (sz)u; p = p + (n + 4); p = p + u; \
             Action a = (Action)s; Action b = (Action)uptr::max; }",
    )
    .expect("simple offsets, explicit casts and representable pointer values");
}

#[test]
fn attribute_macro_constants_use_the_defining_module() {
    let head = "module factors; const int FACTOR @private = 4; \
                attrmacro @Scaled(x) = @align(x * FACTOR); \
                module user; import factors;";
    analyze(&format!(
        "{head} const int FACTOR = 3; int x @Scaled(16) = 2;"
    ))
    .expect("the macro sees 4, which gives a power-of-two alignment");
    analyze(&format!("{head} int x @Scaled(FACTOR) = 2;"))
        .expect_err("the caller cannot name a private constant");
}

#[test]
fn built_in_attribute_names_must_be_known() {
    for src in [
        "fn int f() @nosuchattr => 1;",
        r#"extern fn int f() @extern("abs");"#,
        r#"int global @extern("x") = 1;"#,
        "struct Rec { int member @typo; }",
        "fn void f(int p @inlne) {}",
        "fn void f() { int x @noused; }",
    ] {
        let errors = parse(src).expect_err(src);
        assert_eq!(
            errors[0].message,
            "This is not a known valid attribute name."
        );
        assert_eq!(errors[0].span.start as usize, src.find('@').unwrap());
    }
    let p = analyze(
        r#"extern fn int f() @cname("external_fn");
                       int global @cname("external_var") = 1;"#,
    )
    .unwrap();
    assert!(p.extern_fns.iter().any(|f| f.link_name == "external_fn"));
    assert!(p.globals.iter().any(|g| g.link_name == "external_var"));
}

#[test]
fn attribute_operands_must_be_constant_at_the_declaration() {
    for declaration in [
        "alias Arr @if(g > 0) = int;",
        "fn int read() => 1; alias get @if(false) = read; fn int f() => get();",
        "fn int f() @if(g > 0) => 1;",
        "fn int f() @if => 1;",
        "fn int f() @align(g) => 1;",
        "fn void f(int a @align(g)) {}",
        "struct St @if(g > 0) { int x; }",
        "fn void f(int n) { int x @align(n); }",
        "struct St @align(g) { int x; }",
        "extern int x @cname(s);",
        "extern fn int f() @cname(s);",
        "fn void f(String fmt, ...) @format(g) { }",
        "fn void f(int x @tag(s, 1)) { }",
        "fn void f(int x @tag(\"k\", g)) { }",
        "struct St { int x @tag(s, 1); }",
        "struct St { int x @tag(\"k\", g); }",
        "fn void f() { int x @tag(s, 1); }",
        "fn void f() { int x @tag(\"k\", g); }",
    ] {
        let src = format!("int g = 2; String s = \"x\"; {declaration}");
        analyze(&src).expect_err(declaration);
    }
    for link in ["s", "g > 0, \"x\"", "false, s"] {
        let src = format!("module test @link({link}); String s = \"x\"; int g;");
        analyze(&src).expect_err(link);
    }
    analyze(
        r#"module test @link(false, "unused");
        const ALIGN = 4;
        struct St @align(ALIGN) { int x @tag("name", ALIGN); }
        fn int f() @if(false) => 0;
        extern fn int f() @cname("external_symbol");
    "#,
    )
    .expect("constant attribute arguments");
}

#[test]
fn signed_byte_array_and_c_string_elements_are_constant_operands() {
    analyze(
        r#"
        typedef SignedByte = ichar;
        const SignedByte[*] RAW = (SignedByte[*])x"80";
        const ichar* TEXT = (ichar*)"\xfe";
        fn int main() { $assert (ichar)RAW[0] == -128; $assert *TEXT == -2; return 0; }
    "#,
    )
    .expect("signed byte reads");
}

#[test]
fn type_kind_matches_the_core_enum_or_its_byte_backing() {
    for (prelude, ty) in [
        ("", "char"),
        (
            "module std::core::types; enum TypeKind : char { VOID, BOOL, SIGNED_INT }",
            "TypeKind",
        ),
    ] {
        let src = format!(
            "{prelude}\nmodule app;\nstruct Foo {{ int a; }}\nfn void f(typeid tid) {{\n\
                $assert $Typeof(int::kind) == {ty};\n\
                $assert $Typeof(int::typeid.kind) == {ty};\n\
                $assert $Typeof(int[2]::inner.kind) == {ty};\n\
                $assert $Typeof(untypedlist::kind) == {ty};\n\
                $assert $Typeof(tid.kind) == {ty};\n\
                $assert $Typeof(Foo::kind)::size == 1;\n\
            }}"
        );
        analyze(&src).expect(&src);
    }
    for value in ["int", "x", "Foo.a"] {
        let src = format!(
            "struct Foo {{ int a; }} fn void f(int x) {{ var $k = $reflect({value}).kind; }}"
        );
        let errors = analyze(&src).expect_err(&src);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].message.contains("no property 'kind'"),
            "{errors:?}"
        );
    }
}

#[test]
fn top_level_expansion_follows_generated_declarations_and_reports_cycles() {
    let mut src = String::new();
    for i in 0..12 {
        src.push_str(&format!("const NEXT_{i} = \"$expand(NEXT_{});\";\n", i + 1));
    }
    let valid = format!(
        "{src}const NEXT_12 = \"fn int get() => 42;\";\n\
                         $expand(NEXT_0);\nfn int main() => get();"
    );
    assert_eq!(run_all(&valid), 42);
    let invalid = format!(
        "{src}const NEXT_12 = \"fn int bad() => missing;\";\n\
                           $expand(NEXT_0);"
    );
    let errors = analyze(&invalid).expect_err("a generated function must still be checked");
    assert!(
        errors.iter().any(|e| e.message.contains("missing")),
        "{errors:?}"
    );
    for body in [
        "const A = \"$expand(A);\";\n$expand(A);",
        "const A = \"$expand(B);\";\nconst B = \"$expand(A);\";\n$expand(A);",
    ] {
        let errors = analyze(body).expect_err("direct and mutual cycles must stop");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].message.contains("Recursive top-level $expand"),
            "{errors:?}"
        );
        assert_eq!(
            errors[0].span.start as usize,
            body.rfind("$expand(A)").unwrap()
        );
    }
    analyze("const CHECK = \"$assert true;\"; $expand(CHECK); $expand(CHECK);")
        .expect("independent expansions");
}

#[test]
fn lifted_arguments_do_not_leak_between_macro_expansions() {
    for kind in ["fn", "macro"] {
        let decls = format!(
            "{kind} int? get(int x) @maydiscard => x;\n\
             macro int? @relay(#x) @maydiscard => get(#x);\n\
             fn int? maybe() => 42;\n"
        );
        let valid = format!(
            "{decls}fn void f() {{ (void)@relay(maybe()); @relay(42); @relay(maybe()); get(42); }}"
        );
        analyze(&valid).expect("only the argument of the inner call is lifted");
        let invalid = format!("{decls}fn void f() {{ @relay(42); get(maybe()); }}");
        let errors = analyze(&invalid).expect_err("a directly lifted call must be handled");
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("optional due to its argument"));
        assert_eq!(
            errors[0].span.start as usize,
            invalid.find("get(maybe())").unwrap()
        );
    }
}

#[test]
fn checked_constant_calls_preserve_their_types_across_nested_folds() {
    analyze(
        r#"enum Colour { RED, GREEN }
        struct Tagged @tag("n", (uint)1) { int i; }
        macro ordinal() => Tagged::get_tag("n");
        macro pick() => Colour::from_ordinal(ordinal());
        const VALUE = pick();
        $assert $Typeof(VALUE) == Colour;
        $assert VALUE == Colour.GREEN;
        fn void check() {
            var $x = pick();
            $assert $Typeof($x) == Colour;
            $assert $Typeof(ordinal()) == uint;
            $assert $x.ordinal == 1;
        }"#,
    )
    .expect("a nested call keeps its own checked type");

    // The built-in bitcast also backs the library form. Every constant
    // context must use the checked source and target representation.
    analyze(
        r#"const uint BITS = bitcast(1.0f, uint);
        $assert BITS == 0x3f800000;
        fn void check() {
            var $bits = bitcast(1.0f, uint);
            $assert $Typeof($bits) == uint;
            $assert $bits == BITS;
            $assert bitcast($bits, float) == 1.0f;
        }"#,
    )
    .expect("equal-size bitcasts fold in declarations, locals and assertions");
    let errors = analyze("const BAD = bitcast(1.0f, ulong);").unwrap_err();
    assert!(
        errors.iter().any(|e| e.message.contains("equal sizes")),
        "{errors:?}"
    );
}

#[test]
fn memory_builtins_require_pointer_operands() {
    for call in [
        "volatile_load(1)",
        "volatile_store(1, 2)",
        "unaligned_load(1, 1, false)",
        "unaligned_store(1, 2, 1, false)",
        "atomic_load(1, false, 2, 4)",
        "atomic_store(1, 2, false, 3, 4)",
        "atomic_fetch_add(1, 2, false, 5, 4)",
        "compare_exchange(1, 2, 3, false, false, 5, 2, 4)",
        "overflow_add(1, 2, 3)",
    ] {
        let src = format!("fn void test() {{ $${call}; }}");
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter().any(|e| e.message == "Expected a pointer."),
            "{src}: {errs:?}"
        );
    }
    for call in [
        "volatile_load(p)",
        "atomic_load(p, false, 2, 4)",
        "overflow_sub(1, 2, p)",
    ] {
        let src = format!("fn void test(void* p) {{ $${call}; }}");
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter()
                .any(|e| e.message == "Expected a typed pointer."),
            "{src}: {errs:?}"
        );
    }
    assert_eq!(
        run_all(
            "fn int main() { int n = 0; void* p = &n; \
                       $$volatile_store(p, 10); int old = $$atomic_fetch_add(p, 2, false, 5, 4); \
                       return old + $$volatile_load(&n); }"
        ),
        22
    );
}

#[test]
fn failed_builtin_arguments_and_expansions_are_diagnosed() {
    for (body, message) in [
        (
            r#"String s = $$str_replace("aaa", "a", "b", n);"#,
            "constant limit",
        ),
        (r#"String s = $$sprintf("%s", n);"#, "constant expression"),
        (r#"const S = $$sprintf("%s", n);"#, "constant expression"),
        (
            r#"const S = $$str_replace("aa", "a", "b", n);"#,
            "constant limit",
        ),
        (
            r#"const ushort[2] W = $$wstr16("a", n);"#,
            "boolean compile time constant",
        ),
        ("ushort[2] w = $$wstr16(str);", "constant string"),
        ("uint[2] w = $$wstr32(str);", "constant string"),
        (
            "int[<2>] a; int[<2>] b = $$swizzle(a, 0, n);",
            "compile time constants",
        ),
        (
            "int[<2>] a; int[<2>] b = $$swizzle2(a, a, 0, 4);",
            "range 0-3",
        ),
        (
            r#"uint[2] w = $$wstr32("a", n);"#,
            "boolean compile time constant",
        ),
        ("bool[<1>] m = $$int_to_mask(n, n);", "constant integer"),
        ("bool[<1>] m = $$int_to_mask(n, 0);", "positive"),
        (
            "int a = $$unaligned_load(p, n, false);",
            "constant power-of-two alignment",
        ),
        (
            "$$unaligned_store(p, 1, n, false);",
            "constant power-of-two alignment",
        ),
        ("$expand(n);", "constant string for $expand"),
        ("int a = $expand(n);", "constant string for $expand"),
        (r#"$expand("int x = ;");"#, "Invalid $expand source"),
        (
            r#"int x = $expand("1 2");"#,
            "Unexpected token after expression",
        ),
    ] {
        let src = format!("fn void f(int n, int* p, String str) {{ {body} }}");
        let errs = analyze(&src).expect_err(body);
        assert_eq!(errs.len(), 1, "{body}: {errs:?}");
        assert!(errs[0].message.contains(message), "{body}: {errs:?}");
    }
    analyze(
        r#"fn void f(int n, int* p) {
        String a = $$str_replace("aaa", "a", "b", 1);
        String b = $$sprintf("%s", "ok");
        ushort[2] wide = $$wstr16("a", true);
        uint[1] short_wide = $$wstr32("a", false);
        bool[<2>] m = $$int_to_mask(n, 2);
        int v = $$unaligned_load(p, 1, false);
        int k = $expand("1+2");
        $expand("int j = 4;");
    }"#,
    )
    .expect("valid compile-time arguments and expansions");
}

#[test]
fn inferred_lengths_designators_and_lane_indices_require_constants() {
    for body in [
        "int[3] a = { [i] = 5 };",
        "int[3] a = { [0..i] = 5 };",
        "int[3] a = { [i..2] = 5 };",
        "int[*] a = { [i] = 5 };",
        "int[*] a = { [0..i] = 5 };",
        "int[2] a = { [1] = 5, 6 };",
        "int[*] a = { ...i };",
        "var $a = { ...7 };",
        "int[] v; int[*] a = { ...v };",
        "int[*] a = i;",
        "int[<*>] a = i;",
        "String s = \"x\"; ushort[*] w = $$wstr16(s);",
        "int[2] $a = { 1, 2 }; $a[2] = 3;",
        "var $a = { 1, 2 }; $a[-1] = 3;",
        "int[<2>] v; int[<2>] w = $$swizzle(v, 0, 2);",
        "int[<2>] v; int[<2>] w = $$swizzle(v, 0, i);",
        "int[<2>] v; int[<2>] w = $$swizzle2(v, v, 0, 4);",
    ] {
        let src = format!("fn void test(int i) {{ {body} }}");
        analyze(&src).expect_err(body);
    }
}

#[test]
fn lengths_follow_the_checked_initializer_and_expanded_splats() {
    let src = r#"
        fn int main() {
            int[2] pair = { 1, 2 };
            int[*] a = { ...pair, 3 };
            int[*] b = { [4..6] = 7 };
            int[<*>] v = (int[<2>])pair;
            int[2] $xs = { 3, 4 };
            var $ys = { 2, ...$xs };
            $assert $ys.len == 3;
            var $sum = 0;
            $foreach $y : { ...$ys }: $sum += $y; $endforeach
            $assert $sum == 9;
            $xs[0] += 1;
            return (int)(a.len + b.len + v.len) + a[2] + b[6] + $xs[0];
        }
    "#;
    assert_eq!(run_all(src), 26);
}

#[test]
fn a_macro_can_edit_a_slice_of_structs_returned_by_another_macro() {
    let src = r#"
        struct Node { int[2] values; }
        macro Node[] nodes() {
            Node[] $nodes = { (Node){ { 1, 2 } } };
            return $nodes;
        }
        macro int read() {
            Node[] $values = {};
            $values = nodes();
            var $v = $values[0].values;
            $v[1]++;
            return $v[1];
        }
        $assert read() == 3;
        fn int main() => read();
    "#;
    assert_eq!(run_all(src), 3);
}

#[test]
fn a_forwarded_optional_expression_remains_absent_when_omitted() {
    analyze(
        "macro bool @present(#arg = ...) @const => $defined(#arg); \
         macro bool @forward(#arg = ...) @const => @present(...#arg); \
         $assert !@forward(); $assert @forward(42);",
    )
    .expect("forwarded optional expression");
}

/// A compiler-made global is live only through a reference: the storage an
/// attempt to evaluate a constant made and dropped is not emitted.
#[test]
fn unreferenced_compiler_made_globals_are_not_emitted() {
    let src = "struct Abc { int a; int b; }\nconst Abc X = { 2, (int)(iptr)Z };\n\
               const Z = &X.b;\nfn int main() => X.a;\n";
    let typed = analyze(src).expect("analysis");
    let reach = crate::c3::irgen::dce::ReachableSet::compute(&typed, false, 0, 0..0);
    let live: Vec<&str> = typed
        .globals
        .iter()
        .filter(|g| reach.globals.contains(&g.id))
        .map(|g| g.link_name.as_str())
        .collect();
    assert!(
        live.iter().all(|n| !n.starts_with("__c3_const_tmp")),
        "{live:?}"
    );
}

/// A constant's initializer is checked once: its error is reported once.
#[test]
fn a_constant_initializer_error_is_reported_once() {
    let src = "const F = 1 + missing;\nfn int main() => 0;\n";
    let errs = analyze(src).expect_err(src);
    assert_eq!(errs.len(), 1, "{errs:?}");
}

/// An interface or `any` member or element of a constant keeps the type id
/// its initializer gave it; the value is c3c 0.8.7's.
#[test]
fn a_constant_keeps_the_type_ids_of_its_any_and_interface_members() {
    let src = "interface Shower { fn int show(); }\n\
               struct Dummy (Shower) { int v; }\n\
               fn int Dummy.show(&self) @dynamic => self.v;\n\
               Dummy dummy = { 8 };\nint g1 = 5;\n\
               struct Holder { int pad; any m; Shower s; any[] ms; }\n\
               const Holder H = { 7, &g1, &dummy, { &g1 } };\n\
               const any[2] AA = { &g1, &dummy };\n\
               const Shower[] SS = { &dummy };\n\
               fn int main() {\n\
               any y = H.m; Shower w = H.s; any z = AA[1]; any u = H.ms[0];\n\
               return (y.type == int::typeid ? *(int*)y.ptr : 0) * 1000\n\
               + w.show() * 100 + SS[0].show() * 10\n\
               + (z.type == Dummy::typeid ? 1 : 0) + (u.type == int::typeid ? 2 : 0);\n}\n";
    assert_eq!(run_all(src), 5883);
}

/// `&C` names one object for constant `C`, in a function, in a static
/// initializer, and in a macro expanded in one; a macro returning it is a
/// constant initializer. The elements of a slice constant are one array,
/// whether reached through its value or its object.
#[test]
fn a_constant_has_one_address() {
    let src = "const int X = 5;\nconst int* P1 = &X;\nconst int* P2 = &X;\n\
               macro int* px() { return &X; }\nint* p3 = px();\n\
               struct Al { int x; }\nconst Al LA = { 7 };\nmacro Al* pa() { return &LA; }\n\
               Al* p4 = pa();\n\
               fn int main() => P1 == P2 && P2 == p3 && &X == P1 && *p3 == 5 ? p4.x : 0;\n";
    assert_eq!(run_all(src), 7);
    let src = "const int[] CS = { 4, 5 };\n\
               fn int main() { int i = 1; int[] v = CS; int[] t = CS[i..];\n\
               return (&CS[1] == &v[1] ? 1 : 0) + (&CS[1] == &CS[i] ? 2 : 0) + (&t[0] == &v[1] ? 4 : 0); }\n";
    assert_eq!(run_all(src), 7);
}

/// A global initialized at run time from a constant declared after it reads
/// the constant's value.
#[test]
fn a_global_initializer_runs_after_the_constants_it_reads() {
    let src = "int*[3] g = { &&5, B[0], B[1] };\nconst int*[2] B = { &&7, &&8 };\n\
               fn int main() { *g[0] = 99;\n\
               return (*g[0] == 99 ? 1 : 0) + (g[1] == B[0] ? 2 : 0) + (*g[2] == 8 ? 4 : 0); }\n";
    assert_eq!(run_all(src), 7);
}

/// An aggregate operand has the value it had when it was evaluated, when a
/// later operand writes it: a call, an assignment, or a macro body, in a
/// vector, bitstruct, and comparison operation and a compound assignment.
/// The values are c3c 0.8.7's.
#[test]
fn an_aggregate_operand_keeps_its_value_when_a_later_operand_writes_it() {
    let head = concat!(
        "alias Vec4 = int[<4>];\n",
        "fn Vec4 bump(Vec4* p) { *p = { 100, 100, 100, 100 }; return { 1, 2, 3, 4 }; }\n",
        "fn int bumps(Vec4* p) { *p = { 100, 100, 100, 100 }; return 2; }\n",
        "macro Vec4 @b(#x) { #x = { 100, 100, 100, 100 }; return { 1, 2, 3, 4 }; }\n",
        "fn int sum(Vec4 v) => v[0] + v[1] + v[2] + v[3];\n",
        "bitstruct Bits : char[4] { int x : 0..15; int y : 16..31; }\n",
        "fn Bits bb(Bits* p) { p.x = 100; p.y = 100; Bits r; r.x = 3; r.y = 6; return r; }\n",
    );
    for (body, want) in [
        ("Vec4 v = { 5, 5, 5, 5 }; return sum(v + bump(&v));", 30),
        ("Vec4 v = { 5, 5, 5, 5 }; return sum(v * bumps(&v));", 40),
        ("Vec4 v = { 5, 5, 5, 5 }; return sum(v & bump(&v));", 6),
        ("Vec4 v = { 5, 5, 5, 5 }; v += bump(&v); return sum(v);", 30),
        (
            "Vec4 v = { 5, 5, 5, 5 }; Vec4 u = { 1, 1, 1, 1 }; return sum(v + (v = u));",
            24,
        ),
        ("Vec4 v = { 5, 5, 5, 5 }; return sum(v - @b(v));", 10),
        (
            "Vec4 v = { 5, 5, 5, 5 }; v = v + bump(&v); return sum(v);",
            30,
        ),
        ("Vec4 v = { 1, 2, 3, 4 }; return v == bump(&v) ? 1 : 0;", 1),
        (
            "Bits b; b.x = 5; b.y = 7; Bits c = b | bb(&b); return c.x + c.y;",
            14,
        ),
    ] {
        let src = alloc::format!("{head}fn int main() {{ {body} }}\n");
        assert_eq!(run_all(&src), want, "{body}");
    }
}

#[test]
fn unresolved_binary_operands_report_each_missing_name_once() {
    for src in [
        "const F = 1 + missing;",
        "fn int z() => 1; fn void f() { var p @safeinfer = &z + missing; }",
        "fn int z() => 1; fn int f() => missing + &z;",
        "fn int z() => 1; fn bool f() => (&z + missing) > 1;",
        "fn int z() => 1; fn bool f() => &z && missing;",
    ] {
        let errs = analyze(src).expect_err(src);
        assert_eq!(errs.len(), 1, "{src}: {errs:?}");
        assert_eq!(errs[0].message, "undefined identifier `missing`", "{src}");
    }
    let errs = analyze("const F = missing + other;").unwrap_err();
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert_eq!(errs[0].message, "undefined identifier `missing`");
    assert_eq!(errs[1].message, "undefined identifier `other`");
}

/// An associated value is a checked constant: one naming a global holds its
/// address, also in a generic module and when read at run time; one that is
/// not a constant or names nothing is reported, as c3c 0.8.7 reports it.
#[test]
fn enum_associated_values_are_checked_constants() {
    let src = "module m;\nimport gm;\nint via_enum = 5;\n\
               enum Col : int (int* ptr) { RED { &via_enum }, BLUE { &via_enum } }\n\
               int ord = 1;\n\
               fn int main() => *Col.RED.ptr + *((Col)ord).ptr + gm::get{int}();\n\
               module gm <Type>;\nint gv = 7;\nenum Gc : int (int* ptr) { RED { &gv } }\n\
               fn int get() => *Gc.RED.ptr;\n";
    assert_eq!(run_all(src), 17);
    for (src, msg) in [
        (
            "int g = 1;\nenum Col : int (int p) { RED { g } }\nfn int main() => Col.RED.p;\n",
            "Associated values must be constant expressions.",
        ),
        (
            "enum Col : int (int p) { RED { nope } }\nfn int main() => Col.RED.p;\n",
            "undefined identifier `nope`",
        ),
    ] {
        let errs = analyze(src).expect_err(src);
        assert!(errs.iter().any(|e| e.message == msg), "{src}: {errs:?}");
    }
}

/// A constset member value names an earlier member by its bare name, before
/// a module constant of that name, or by the constset's name; naming a later
/// member, or a value that is not a constant, is refused, as c3c 0.8.7 rules.
#[test]
fn constset_members_name_earlier_members() {
    let src = "constdef Foo : int { A = 1 + 2, B = A * 2, C = Foo.B + A, D = Foo.A }\n\
               const int A = 9;\nconstdef Bar : int { E = 35, F = E }\n\
               fn int main() => (int)Foo.C * 10 + (int)Foo.D + (int)Bar.F - 35;\n";
    assert_eq!(run_all(src), 93);
    let forward = "Unable to properly resolve constset value, this can sometimes \
                   happen in recursive definitions.";
    for (src, msg) in [
        ("constdef Foo : int { A = B, B = 3 }\n", forward),
        ("constdef Foo : int { A = Foo.B + 1, B = 3 }\n", forward),
        (
            "int g = 1;\nconstdef Foo : int { A = g, B = 3 }\n",
            "Expected an constant enum value.",
        ),
    ] {
        let src = format!("{src}fn int main() => 0;\n");
        let errs = analyze(&src).expect_err(&src);
        assert!(errs.iter().any(|e| e.message == msg), "{src}: {errs:?}");
    }
}

/// A constset integer combined with a constant integer keeps the constset's
/// type; it does not convert to the underlying type implicitly.
#[test]
fn constset_integers_take_constant_operands() {
    let src = "constdef Foo : int { A = 3, B = 4 }\nconst Foo X = Foo.A * 2;\n\
               fn int main() { Foo y = 1 + Foo.B; return (int)X + (int)y; }\n";
    assert_eq!(run_all(src), 11);
    let src =
        "constdef Foo : int { A = 3 }\nfn int main() { Foo x = Foo.A; int y = x * 2; return y; }\n";
    analyze(src).expect_err(src);
}

/// A member whose `@if` or `@feat` does not hold is dropped, with its value
/// unevaluated, before the rest are numbered; dropping every member is an
/// error.
#[test]
fn members_under_a_false_condition_are_dropped() {
    let src = "$featdef ON;\nenum Opt : int (int v) { A { 1 }, B @if(false) { undefined_y },\n\
               C @feat(ON) { undefined_z }, D @feat(!ON) { 4 }, E { 5 } }\n\
               constset Mask : int { M1 = 1, M2 @if(false) = undefined_w, M3 = M1 + 2 }\n\
               fn int main() => (int)Opt.E * 100 + (int)Opt::values.len * 10 + (int)Mask.M3\n\
               + Opt.E.v - Opt.D.v;\n";
    assert_eq!(run_all(src), 234);
    let src = "enum Opt : int { A @if(false) }\nfn int main() => 0;\n";
    let errs = analyze(src).expect_err(src);
    let msg =
        "No enum values left in enum after @if and @feat resolution, there must be at least one.";
    assert_eq!(
        errs.iter().map(|e| e.message.as_str()).collect::<Vec<_>>(),
        [msg]
    );
}

/// An aggregate associated value or constset value is held as its bytes,
/// which a read at run time copies whole.
#[test]
fn aggregate_associated_and_constset_values_are_read_whole() {
    let src = "enum Ht : uint (uint w, ulong[3] st) { A { 1, { 0x6a09e667f3bcc908, 2, 3 } },\n\
               B { 2, { 4, 5, 0xbb67ae8584caa73b } } }\n\
               constset Arr : int[3] { X = { 7, 8, 9 } }\n\
               struct Sx { ulong[3] st; }\nint idx = 1;\n\
               fn int main() {\n  Sx s = { .st = Ht.A.st };\n  ulong[3] u = ((Ht)idx).st;\n\
               Arr a = Arr.X;\n\
               return (int)(s.st[0] == 0x6a09e667f3bcc908) + (int)(s.st[2] == 3) * 2\n\
               + (int)(u[2] == 0xbb67ae8584caa73b) * 4 + (int)(a[2] == 9) * 8;\n}\n";
    assert_eq!(run_all(src), 15);
}

/// A struct constant holding a string is a constant, here in a tag value.
#[test]
fn a_struct_constant_holding_a_string_is_a_constant() {
    let src = "attrmacro @Tagged(value) = @tag(\"foo\", (Vh[*]){ value });\n\
               struct Vh { int value; String thing; }\nconst Vh VS = { 32, \"lol\" };\n\
               struct Other @Tagged(VS) { int something; }\n\
               fn int main() => Other::get_tag(\"foo\")[0].value;\n";
    assert_eq!(run_all(src), 32);
}

/// A tag's value keeps the type of its expression, read at run time, in a
/// constant, and in `$if`, for every kind of tag owner.
#[test]
fn a_tag_value_keeps_its_type() {
    let pre = "struct Vh { int value; int thing; }\nconst Vh VS = { 30, 2 };\n\
               struct St @tag(\"k\", (Vh[*]){ { 30, 1 }, { 2, 3 } }) { int a; }\n\
               struct Sh @tag(\"k\", (short[*]){ 300, 2 }) { int a; }\n\
               enum En @tag(\"k\", (int[*]){ 7, 32 }) { A }\n\
               fn void f() @tag(\"k\", (Vh){ 30, 2 }) {}\n\
               struct Sm { int m @tag(\"k\", 32.5); }\n\
               macro int mc() @tag(\"k\", VS) { return 1; }\n";
    let uses = [
        (
            "St::get_tag(\"k\")[1].value + St::get_tag(\"k\")[0].thing",
            3,
        ),
        ("En::get_tag(\"k\")[1]", 32),
        ("Sh::get_tag(\"k\")[0] + Sh::get_tag(\"k\")[1]", 302),
        ("f.get_tag(\"k\").value + f.get_tag(\"k\").thing", 32),
        ("(int)$reflect(Sm.m).get_tag(\"k\")", 32),
        ("mc.get_tag(\"k\").thing + mc.get_tag(\"k\").value", 32),
    ];
    for (e, n) in uses {
        let run = format!("{pre}fn int main() {{ int r = {e}; return r == {n} ? 5 : 1; }}\n");
        let cnst = format!("{pre}const int R = {e};\nfn int main() => R == {n} ? 5 : 1;\n");
        let ct =
            format!("{pre}fn int main() {{ $if {e} == {n}: return 5; $else return 1; $endif }}\n");
        for src in [run, cnst, ct] {
            assert_eq!(run_all(&src), 5, "{src}");
        }
    }
}

/// A tag value is evaluated in the declaring module, so it may name that
/// module's private declarations.
#[test]
fn a_tag_value_is_evaluated_in_its_module() {
    let src = "module a;\nconst int HIDDEN @private = 32;\n\
               struct Vh { int value; }\n\
               struct Other @tag(\"k\", (Vh){ HIDDEN }) { int x; }\n\
               module m;\nimport a;\n\
               fn int main() => a::Other::get_tag(\"k\").value;\n";
    assert_eq!(run_all(src), 32);
}

/// A later tag with the same key replaces the earlier one in place.
#[test]
fn a_repeated_tag_key_takes_the_last_value() {
    let src = "struct Sg @tag(\"a\", 1) @tag(\"b\", 5) @tag(\"a\", 2) { int x; }\n\
               fn int main() => Sg::get_tag(\"a\") * 10 + Sg::get_tag(\"b\") + Sg::tags.len * 100;\n";
    assert_eq!(run_all(src), 225);
}

#[test]
fn constants_reject_tags_at_the_declaration() {
    for src in [
        r#"const int GO @tag("k", 32) = 1;"#,
        r#"fn int f() { const GO @tag("k", 32) = 1; return GO; }"#,
        r#"attrmacro @Mark = @tag("k", 32); const int GO @Mark = 1;"#,
    ] {
        let errs = analyze(src).expect_err(src);
        assert_eq!(
            errs[0].message, "'@tag' is not a valid constant attribute.",
            "{errs:?}"
        );
    }
}

#[test]
fn variable_tags_are_only_visible_through_reflection() {
    let errs = analyze(
        r#"macro bool @has(#x) => #x.has_tag("k");
           fn bool f() { int x @tag("k", 1); return @has(x); }"#,
    )
    .expect_err("a forwarded variable keeps its type");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("no member or method 'has_tag'"))
    );
    for name in ["gv", "lv"] {
        for method in ["get_tag", "has_tag"] {
            let src = format!(
                r#"int gv @tag("k", 3);
                fn void f() {{ int lv @tag("k", 2); {name}.{method}("k"); }}"#
            );
            let errs = analyze(&src).expect_err(&src);
            assert_eq!(
                errs[0].message,
                format!("There is no member or method '{method}' on 'int'")
            );
        }
    }
    analyze(
        r#"int gv @tag("k", 3); int plain;
        fn int f() {
            int lv @tag("k", 2);
            if ($reflect(plain).has_tag("k")) return 0;
            return $reflect(lv).get_tag("k") + $reflect(gv).get_tag("k");
        }"#,
    )
    .expect("reflected variable declarations");
}

#[test]
fn variable_tag_does_not_hide_a_method() {
    assert_eq!(
        run_all(
            r#"struct Box { int x; }
        fn int Box.get_tag(&self, String key) => 3;
        fn int main() { Box b @tag("k", 22); return b.get_tag("k"); }"#
        ),
        3
    );
}

/// `@tag` takes a constant string name and a constant value, and
/// `get_tag` of a key the owner lacks is an error.
#[test]
fn malformed_tags_and_missing_tag_keys_are_refused() {
    for (bad, msg) in [
        (
            "struct Sg @tag(\"a\") { int x; }",
            "'@tag' requires two arguments.",
        ),
        (
            "struct Sg @tag(1, 2) { int x; }",
            "Expected a constant string here",
        ),
        (
            "int g;\nstruct Sg @tag(\"a\", g) { int x; }",
            "Expected a constant value here",
        ),
        (
            "struct Sg { int x; }\nfn int f() => Sg::get_tag(\"a\");",
            "The tag 'a' is not defined",
        ),
    ] {
        let src = format!("{bad}\nfn int main() => 0;\n");
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(msg)),
            "{src}: {errs:?}"
        );
    }
}

/// A brace list with no type to take is an untyped list: indexed,
/// sliced, and measured at compile time, from a macro, a tag, or a constant.
#[test]
fn an_untyped_list_is_indexed_at_compile_time() {
    let pre = "macro m() => { 1, 31 };\nmacro mb() { return { 1, 31 }; }\n\
               macro mp($a) { return { $a, 31 }; }\nmacro mn() => { 1, { 2, 29 }, \"ab\" };\n\
               macro me() => {};\nstruct Ow @tag(\"k\", { 1, 31 }) { int a; }\n\
               enum En @tag(\"k\", { 1, 31 }) { A }\n\
               fn void f() @tag(\"k\", { 1, 31 }) {}\n\
               struct Sm { int m @tag(\"k\", { 1, 31 }); }\n\
               macro int mc() @tag(\"k\", { 1, 31 }) => 1;\n";
    for (e, n) in [
        ("m()[0] + m()[1]", 32),
        ("mb()[0] + mb()[1]", 32),
        ("mp(1)[0] + mp(1)[1]", 32),
        ("m()[^1] + 1", 32),
        ("(int)m().len + 30", 32),
        ("(int)me().len + 32", 32),
        (
            "mn()[1][1] + mn()[1][0] + mn()[0] + (int)mn()[2].len - 2",
            32,
        ),
        ("Ow::get_tag(\"k\")[0] + Ow::get_tag(\"k\")[1]", 32),
        ("En::get_tag(\"k\")[0] + En::get_tag(\"k\")[1]", 32),
        ("f.get_tag(\"k\")[0] + f.get_tag(\"k\")[1]", 32),
        (
            "$reflect(Sm.m).get_tag(\"k\")[0] + $reflect(Sm.m).get_tag(\"k\")[1]",
            32,
        ),
        ("mc.get_tag(\"k\")[0] + mc.get_tag(\"k\")[1]", 32),
        ("mn()[1..1][0][1] + (int)mn()[1:2].len + 1", 32),
        ("m()[^1..][0] + (int)m()[..0].len", 32),
    ] {
        let run = format!("{pre}fn int main() {{ int r = {e}; return r; }}\n");
        let cnst = format!("{pre}const int R = {e};\nfn int main() => R;\n");
        for src in [run, cnst] {
            assert_eq!(run_all(&src), n, "{src}");
        }
    }
    let typed = format!(
        "{pre}fn int main() {{ int[2] a = m(); int[] s = mb(); int[*] t = m()[1..1]; \
         return a[0] + s[1] + (int)t.len - 1; }}\n"
    );
    assert_eq!(run_all(&typed), 32);
}

#[test]
fn static_struct_splats_copy_the_parent_before_overrides() {
    let src = r#"
        struct Parent { int a; int b; }
        struct Child { inline Parent p; int c; }
        const Parent BASE = {1, 2};
        const Child WHOLE = { .a = 5, .b = 6, .c = 9 };
        Child one = { ...BASE, .b = 7, .c = 8 };
        Child two = { ...WHOLE, .b = 3 };
        fn int main() {
            Child obj = one;
            obj = { ...obj, .c = 4 };
            return obj.a + obj.b + obj.c + two.a + two.b + two.c;
        }
    "#;
    assert_eq!(run_all(src), 29);
    let mutable = src
        .replace("const Parent BASE", "Parent base")
        .replace("...BASE", "...base");
    let errors = analyze(&mutable).unwrap_err();
    assert!(
        errors.iter().any(|e| e.message.contains("constant value")),
        "{errors:?}"
    );
}

#[test]
fn appending_to_a_checked_array_checks_the_element_conversion() {
    analyze(
        "fn void f() { var $xs = (short[2]){4,2} +++ 5; \
         $assert $Typeof($xs) == short[3] && $xs[2] == 5; }",
    )
    .unwrap();
    for (value, msg) in [
        ("(short[2]){4,2} +++ 70000", "out of range"),
        ("x\"1122\" +++ 500", "out of range"),
        ("(int[2]){1,2} +++ true", "implicitly convert"),
        ("(int[2]){1,2} +++ 2.0f", "implicitly be converted"),
        ("(int[2]){1,2} +++ \"abc\"", "implicitly convert"),
        ("\"abc\" +++ (int[2]){1,2}", "char array"),
    ] {
        let src = format!("fn void f() {{ var $xs = {value}; }}");
        let errors = analyze(&src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains(msg)),
            "{src}: {errors:?}"
        );
    }
}

#[test]
fn untyped_list_elements_keep_their_checked_types() {
    let src = r#"
        struct Pack { short kind; char len; }
        fn int main() {
            var $xs = { (Pack){4,2}, (short[2]){4,2}, (short)3 };
            $assert $Typeof({ 1 }) == untypedlist;
            $assert $Typeof($xs) == untypedlist::typeid;
            $assert $Typeof($xs[0]) == Pack;
            $assert $Typeof($xs[1]) == short[2];
            $assert $Typeof($xs[2]) == short;
            $assert $xs[0].kind == 4 && $xs[0].len == 2 && $xs[1][1] == 2;
            $assert ({ (Pack){4,2} })[0].kind == 4;
            $foreach $x : { (short)1, (short)2 }:
                $assert $Typeof($x) == short;
            $endforeach
            var $ys = { 1 } +++ (short)2 +++ x"1122";
            $assert $ys.len == 3 && $Typeof($ys[1]) == short && $ys[2][1] == 0x22;
            return $xs[0].kind + $xs[0].len + $xs[1][1] + $xs[2];
        }
    "#;
    assert_eq!(run_all(src), 11);
    let src = "fn int main() { var $xs = { (short)12, (short)13 }; \
               int[] x = $xs; int[2] y = $xs; return x[0] + y[1]; }";
    assert_eq!(run_all(src), 25);
}

#[test]
fn constant_lists_do_not_discard_designators_or_pad_short_initializers() {
    for (value, msg) in [
        ("{ .kind = 1 }", "not a valid member of 'untypedlist'"),
        ("{ [0] = 1 }", "not a valid member of 'untypedlist'"),
        (
            "$Typeof({ .kind = 1 }) == untypedlist",
            "not a valid member of 'untypedlist'",
        ),
        (
            "$Typeof({ x }) == untypedlist",
            "only have constant elements",
        ),
        ("(short[2]){4} +++ (short)1", "Too few"),
    ] {
        let src = format!("fn void f(int x) {{ var $xs = {value}; }}");
        let errors = analyze(&src).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains(msg)),
            "{src}: {errors:?}"
        );
    }
}

/// A runtime macro argument prevents folding even if the return value
/// ignores it. The caller's destination cannot type the macro's list.
#[test]
fn a_macro_returning_an_untyped_list_must_fold_before_assignment() {
    let pre = "struct Test { struct { int a; } }\n";
    for body in ["{ return {{}}; }", "=> {{}};", "{ return {}; }"] {
        let src = format!(
            "{pre}macro make(int x) {body}\nfn int main() {{ Test t = make(3); return 0; }}\n"
        );
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("returns an untyped list")),
            "{src}: {errs:?}"
        );
    }
    let src = String::from(pre)
        + "macro Test make(int x) { return {{}}; }\n\
           macro pair($x) => { $x, 31 };\n\
           macro int[*] typed(int x) => { x, 31 };\n\
           macro pick(int x) { if (x == 0) return {}; int[2] r = {x, 31}; return r; }\n\
           fn int main() { Test t = make(3); Test u = {{}}; int[2] a = pair(1);\n\
                           int[2] b = pick(1); return a[1] + b[1] + typed(3)[0]; }\n";
    analyze(&src).expect(&src);
}

/// An untyped list needs compile-time indices and slice bounds within it
/// and constant elements, and two of them do not compare.
#[test]
fn untyped_list_misuse_is_refused() {
    let pre = "macro m() => { 1, 31 };\nmacro mr(int a) { return { a, 31 }; }\n";
    for (body, msg) in [
        (
            "int i = 1; return m()[i];",
            "To subscript an untyped list a compile time integer index",
        ),
        ("return m()[2];", "An index of '2' is out of range"),
        (
            "return m() == m() ? 1 : 0;",
            "Both sides are untyped and cannot be compared.",
        ),
        (
            "return mr(1)[0];",
            "An untyped list can only have constant elements",
        ),
        (
            "int i = 1; return (int)m()[i..1].len;",
            "You cannot slice 'untypedlist'.",
        ),
        (
            "return (int)m()[1..2].len;",
            "End index out of bounds, was 2, exceeding max index 1.",
        ),
    ] {
        let src = format!("{pre}fn int main() {{ {body} }}\n");
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(msg)),
            "{src}: {errs:?}"
        );
    }
}

/// A generic value parameter named in a constant's initializer has the
/// parameter's type.
#[test]
fn a_generic_value_parameter_keeps_its_type_in_a_constant() {
    let src = "module m;\nimport g;\nenum Abc { ONE, TWO }\n\
               fn int main() { Abc e = g::Z{Abc.TWO}; return (int)e; }\n\
               module g <FOO>;\nconst Z = FOO;\n";
    assert_eq!(run_all(src), 1);
}

#[test]
fn a_slice_checks_the_backing_storage_through_bounds_checks_and_subslices() {
    let decls = r#"
        module std::core::builtin;
        alias PanicFn = fn void(String msg, String file, String fun, uint line, String fmt, any[] args);
        PanicFn panic;
        module test;
        const int[] DATA = { 1, 2, 3 };
        int[3] buf;
        const int[] VIEW = &buf;
        const int[][] VIEWS = { &buf };
        extern const int[] EXT;
        <* @param [out] p *>
        fn void write(int* p) { *p = 42; }
        <* @param [inout] s *>
        fn void edit(int[] s) { s[0] = 42; }
    "#;
    for runtime_checks in [false, true] {
        let cfg = SemaConfig {
            runtime_checks,
            ..SemaConfig::default()
        };
        let check = |body: &str| {
            let src = format!("{decls}fn void f(int i) {{ {body} }}");
            analyze_with(&src, &cfg).0
        };
        check("VIEW[i] = 1; edit(VIEW); write(&VIEW[1]); VIEWS[i][0] = 2; write(&VIEWS[0][2]); EXT[i] = 3; write(&EXT[0]);")
            .expect("writable or external backing array");
        for (stmt, expected) in [
            ("DATA[0] = 3;", "cannot assign to an element of a constant"),
            ("DATA[i] = 2;", "cannot assign to an element of a constant"),
            ("write(&DATA[1]);", "const parameter may not be passed"),
            ("edit(DATA[i..]);", "const parameter may not be passed"),
        ] {
            let errors = check(stmt).expect_err(stmt);
            assert_eq!(errors.len(), 1, "{stmt}: {errors:?}");
            assert!(errors[0].message.contains(expected), "{stmt}: {errors:?}");
        }
    }
}

/// A constant slice initializes a constant or global array of its length,
/// as c3c's conversion of a constant slice to an array permits.
#[test]
fn a_constant_slice_initializes_an_array_of_its_length() {
    let src = "macro int[] mk() { int[] $a = { 1, 2 }; $a +++= { 3 }; return $a; }\n\
               const int[*] C = mk();\nint[*] g = mk();\n\
               fn int main() => C[2] + g[1] * 10 + (int)C.len * 50;\n";
    assert_eq!(run_all(src), 173);
}

/// A constant interface built from an address keeps its type id, also as
/// a member of a constant struct; c3c 0.8.7 runs this to 15.
#[test]
fn a_constant_interface_holds_its_address_and_type() {
    let src = "interface Show { fn int show(); }\nint dummy;\n\
               const Show S = (Show)&dummy;\nstruct Box { Show s; int n; }\n\
               const Box B = { .s = S, .n = 5 };\n\
               fn int main() { Box b = B; static Box c = B;\n\
               return (b.s == (Show)&dummy ? 5 : 20) + (c.s == (Show)&dummy ? 5 : 20) + b.n; }\n";
    assert_eq!(run_all(src), 15);
}

/// The address of a global array converts to a constant slice of its
/// length, also as an element of a constant slice; c3c 0.8.7 runs these to
/// 43 and 143.
#[test]
fn a_constant_slice_from_an_array_address_keeps_its_length() {
    let src = "int[4] g = { 1, 2, 3, 4 };\nconst int[] GS = &g;\n\
               fn int main() { int[] s = GS; return (int)s.len * 10 + s[2]; }\n";
    assert_eq!(run_all(src), 43);
    let src = "int[4] g = { 1, 2, 3, 4 };\nconst int[][] SS = { &g };\n\
               fn int main() { int[][] s = SS; return (int)s[0].len * 10 + s[0][2] + (int)SS.len * 100; }\n";
    assert_eq!(run_all(src), 143);
}

/// The zero of an aggregate is a constant of its type: an empty initializer
/// for an interface or a string constdef, and a typed compile-time variable
/// with no initializer; c3c 0.8.7 runs this to 47.
#[test]
fn an_aggregate_zero_is_a_constant_of_its_type() {
    let src = "interface Show { fn int show(); }\nstruct Holder { Show s; }\n\
               constdef Kind : String { PLAIN = \"plaintext\" }\nstruct Foo { int x, y; }\n\
               fn int main() { int v; Holder h = { .s = (Show)&v }; h.s = {};\n\
               Kind k = Kind.PLAIN; Kind* p = &k; *p = {};\n\
               Foo $y; Foo z = $y; Foo[2] $a; Foo[2] a = $a;\n\
               return (h.s == null ? 40 : 0) + (int)((String)k).len + z.x + z.y + a[1].y + 7; }\n";
    assert_eq!(run_all(src), 47);
}

/// A compile-time list of structs initializes a run-time slice member by
/// member; c3c 0.8.7 runs this to 5.
#[test]
fn a_compile_time_list_of_structs_initializes_a_slice() {
    let src = "struct OfStruct { int type; }\n\
               macro int f(OfStruct[] $self) { var a = $self; return a[1].type + (int)a.len; }\n\
               fn int main() => f({{1},{2},{3}});\n";
    assert_eq!(run_all(src), 5);
}

/// The length of a reflected member list is a constant, and the list itself
/// has no run-time type, as in c3c 0.8.7.
#[test]
fn a_reflected_member_list_is_compile_time_only() {
    let src = "struct Outer { Inner a; } struct Inner { int b; } \
               fn int main() { var $members = Outer::members; \
                   return (int)$members[0].type.members[0].type.size; }";
    assert_eq!(run_all(src), 4);
    analyze("struct Pair { int a; int b; } fn void f() { String[] x = Pair::members; }")
        .expect_err("a member reference cannot be materialized as a string");
    let src = "struct Bar { char a; struct baz { int foo; } }\n\
               fn int main() => (int)$reflect(Bar.baz).members.len * 10 + (int)Bar::members.len;\n";
    assert_eq!(run_all(src), 12);
    let src = "struct Bar { char a; }\nmacro usz f() { var m = Bar::members; return m.len; }\n\
               fn int main() => (int)f();\n";
    let errs = analyze(src).expect_err(src);
    let msg = "The type of an untyped list cannot be inferred, you can try adding an explicit type to solve this.";
    assert!(errs.iter().any(|e| e.message == msg), "{errs:?}");
}

#[test]
fn bitstruct_field_folding_distinguishes_initializers_from_integer_recasts() {
    let decl = "bitstruct Bits : char { char part : 0..2; } const Bits VALUE = (Bits)1;";
    for expr in ["((Bits)char::max).part", "VALUE.part"] {
        analyze(&format!("{decl} const FIELD = {expr};")).expect_err(expr);
        analyze(&format!("{decl} fn int f() => (int){expr};")).expect(expr);
    }
    analyze(&format!(
        "{decl} const FIELD = ((Bits){{3}}).part; $assert FIELD == 3;"
    ))
    .expect("an initialized field has a compile-time value");
}

/// A bitstruct built from an initializer, cast to an integer, is a constant
/// initializer and not a compile-time integer: c3c 0.8.7 refuses it in
/// `$if`, a constant, and a global's initializer, and runs it at run time.
/// One cast from an integer is folded everywhere, also through a constant,
/// and any constant bitstruct converts to bool.
#[test]
fn a_bitstruct_recast_to_an_integer_is_not_a_compile_time_integer() {
    let head = "bitstruct Bs : uint { uint val : 0..31; }\n\
                const Bs W = { .val = 1 };\nconst uint Z = (uint)(Bs){1};\n\
                const Bs ONE = (Bs)1u;\n";
    for (e, folds) in [
        ("(uint)(Bs){1} == 1", false),
        ("(uint)(Bs)1u == 1", true),
        ("(uint)W == 1", false),
        ("Z == 1", false),
        ("(uint)ONE == 1", true),
        ("(bool)W", true),
        ("!(W & (Bs)2u)", false),
    ] {
        for (place, src) in [
            (
                "$if",
                alloc::format!("fn int main() {{ $if {e}: return 1; $else return 0; $endif }}"),
            ),
            (
                "const",
                alloc::format!("const bool X = {e};\nfn int main() => X ? 1 : 0;"),
            ),
            (
                "global",
                alloc::format!("bool g = {e};\nfn int main() => g ? 1 : 0;"),
            ),
            (
                "run time",
                alloc::format!("fn int main() {{ bool r = {e}; return r ? 1 : 0; }}"),
            ),
        ] {
            let src = alloc::format!("{head}{src}\n");
            if folds || place == "run time" {
                assert_eq!(run_all(&src), 1, "{place}: {e}");
            } else {
                assert!(analyze(&src).is_err(), "{place}: {e} is accepted");
            }
        }
    }
    let ct_var = alloc::format!(
        "{head}fn int main() {{ Bs $a = {{ .val = 1 }}; $if (uint)$a == 1: return 1; $endif return 0; }}\n"
    );
    assert!(
        analyze(&ct_var).is_err(),
        "a compile-time variable's initializer"
    );
}

/// A compile-time bitstruct with an integer backing is that integer, read by
/// its members, casts, and run-time copies; the values are c3c 0.8.7's.
#[test]
fn a_compile_time_bitstruct_is_its_backing_integer() {
    let decl = "bitstruct Flags : int { bool a : 0; int b : 1..4; }\n";
    let cases = [
        (
            "Flags $f = { .b = 5, .a = true }; Flags $e = { .a = true }; Flags g = $f; \
          Flags e = $e; return (int)g.b * 10 + (g.a ? 100 : 0) + (e.a ? 1 : 0);",
            151,
        ),
        ("Flags $f = { .b = 5, .a = true }; return (int)$f;", 11),
        (
            "var $f = (Flags){ .b = 3 }; Flags g = $f; return (int)g;",
            6,
        ),
        ("Flags $f = { .b = 5 }; return $f.b;", 5),
        (
            "Flags $f = { .b = 5 }; Flags $g = $f; return (int)$g + ($g.a ? 100 : 0);",
            10,
        ),
    ];
    for (body, want) in cases {
        let src = alloc::format!("{decl}fn int main()\n{{\n{body}\n}}\n");
        assert_eq!(run_all(&src), want, "{body}");
    }
}

/// A macro whose body returns from a compile-time branch folds in a
/// constant's initializer, taking the branch the condition selects.
#[test]
fn a_macro_returning_from_a_branch_folds_in_a_constant() {
    let src = "struct ValueHere { int value; String thing; }\n\
               const ValueHere VALUE = { 32, \"lol\" };\n\
               struct Tagged @tag(\"foo\", (ValueHere[*]){ VALUE }) { int x; }\n\
               struct Plain { int x; }\n\
               macro int tag_value($Type)\n{\n\
               $if $Type::has_tag(\"foo\"):\n return $Type::get_tag(\"foo\")[0].value;\n\
               $else\n return -1;\n$endif\n}\n\
               const A = tag_value(Tagged);\nconst B = tag_value(Plain);\n\
               fn int main() => A * 10 + B;\n";
    assert_eq!(run_all(src), 319);
}

/// The address of a function is a constant wherever a static initializer has
/// it, and whether or not the function has a body (c3c's `decl_is_global_ref`).
#[test]
fn a_function_address_is_a_constant_in_every_static_initializer() {
    let src = r#"
        module lib;
        extern fn int magnitude(int x) @cname("abs");
        module test;
        import lib;
        extern fn int abs(int x);
        fn int twice(int x) => 2 * x;
        alias Op = fn int(int);

        struct Text { char[8] bytes; }
        fn usz Text.first(Text* self) => self.bytes[0];
        extern fn usz Text.length(Text* self) @cname("strlen");
        alias Measure = fn usz(Text*);

        struct Pair { Op first; Op second; }
        struct Table { int tag; Pair[2] pairs; Op[2] list; Measure[2] measures; }
        enum Kind : (Op op) { PLAIN { &abs }, DOUBLE { &twice } }

        Op alone = &abs;
        Op foreign = &lib::magnitude;
        void* raw = &abs;
        const Op FIXED = &abs;
        tlocal Op each = &abs;
        Pair pair = { &abs, &twice };
        Pair named = { .second = &abs, .first = &twice };
        Op[2] list = { &twice, &abs };
        Op[] view = { &abs, &twice, &abs };
        Measure method = &Text.first;
        Measure outside = &Text.length;
        Table nested = {
            1,
            { { &abs, &twice }, { .second = &abs, .first = &twice } },
            { &twice, &abs },
            { &Text.first, &Text.length },
        };

        fn int main() {
            static Op kept = &abs;
            Text text = { "abc" };
            int sum = alone(-1) + foreign(-2) + ((Op)raw)(-3) + FIXED(-4) + each(-5) + kept(-6);
            sum += pair.first(-7) + pair.second(8) + named.first(9) + named.second(-10);
            sum += list[0](11) + list[1](-12) + view[0](-13) + view[1](14) + (int)view.len;
            sum += Kind.PLAIN.op(-15) + Kind.DOUBLE.op(16);
            assert(sum == 1 + 2 + 3 + 4 + 5 + 6 + 7 + 16 + 18 + 10 + 22 + 12 + 13 + 28 + 3 + 15 + 32);
            assert(method(&text) == 'a' && outside(&text) == 3);
            int inner = nested.tag + nested.pairs[0].first(-1) + nested.pairs[0].second(2);
            inner += nested.pairs[1].first(3) + nested.pairs[1].second(-4);
            inner += nested.list[0](5) + nested.list[1](-6);
            assert(inner == 1 + 1 + 4 + 6 + 4 + 10 + 6);
            assert(nested.measures[0](&text) == 'a' && nested.measures[1](&text) == 3);
            return 42;
        }
    "#;
    assert_eq!(run_all(src), 42);
}

/// The address of a global is a constant too unless each thread has its own.
#[test]
fn an_extern_global_has_a_constant_address() {
    let head = "struct Box { int a; int[4] b; } extern Box outside; extern tlocal int each;";
    for init in [
        "&outside",
        "&outside.b",
        "&outside.b[2]",
        "&&outside == null",
    ] {
        let ok = init.starts_with("&outside");
        let src = format!("{head} void* place = {init};");
        assert_eq!(
            analyze(&src).is_ok(),
            ok,
            "{init}: {:?}",
            analyze(&src).err()
        );
    }
    analyze(&format!("{head} int* place = &each;")).expect_err("a thread-local global");
}

/// A constant's macro body holding a statement the fold does not run, a
/// condition that is not constant, or a loop is not a compile-time value;
/// a compile-time branch not taken is not run.
#[test]
fn a_macro_body_the_fold_cannot_run_is_not_a_constant() {
    let pre = "int g = 1;\nfn int f() => 3;\n";
    let refused = [
        "macro int m() { f(); return 1; }",
        "macro int m() { if (g > 0) return 1; return 2; }",
        "macro int m() { while (true) { return 9; } }",
    ];
    for body in refused {
        let src = alloc::format!("{pre}{body}\nconst C = m();\nfn int main() => C;\n");
        let errs = analyze(&src).expect_err(body);
        let msg = "The expression must be a constant value.";
        assert!(errs.iter().any(|e| e.message == msg), "{body}: {errs:?}");
    }
    let body = "macro int m() { $if false: f(); return 1; $else return 4; $endif }";
    let src = alloc::format!("{pre}{body}\nconst C = m();\nfn int main() => C;\n");
    assert_eq!(run_all(&src), 4);
}

#[test]
fn macro_constants_check_the_expanded_body_and_return_type() {
    for src in [
        "macro char m() => (char)255 + 2; const X = m();",
        "macro char m() @const { return (char)255 + 2; } const X = m();",
        "macro char m() { return (char)255 + 2; } alias Arr = int[m()];",
        "macro int m(int a) => 1; fn void f() { $assert(m(1) == 1); }",
        "macro ushort m(ushort a) => a - 2; const X = m(1);",
        "macro int m() { int x = 2; x *= 3; return x; } const X = m();",
        "macro int m() { assert(false); return 3; } const C = m();",
    ] {
        analyze(src).expect_err(src);
    }
    let src = "macro int m() { assert(true); return 3; } const C = m(); fn int main() => C;";
    assert_eq!(run_all(src), 3);
}

#[test]
fn enum_arithmetic_requires_an_operator_in_constants_and_functions() {
    let decl = "enum Foo { A, B, C, D }";
    for expr in ["Foo.A + 2", "Foo.D - Foo.B"] {
        let src = format!("{decl} const X = {expr};");
        analyze(&src).expect_err(&src);
    }
    for expr in ["a + 2", "a - b"] {
        let src = format!("{decl} fn int sub(Foo a, Foo b) => (int)({expr});");
        analyze(&src).expect_err(&src);
    }
    assert_eq!(
        run_all(&format!("{decl} fn int main() => Foo.D > Foo.B ? 3 : 0;")),
        3
    );
}

/// c3c folds an equality of constant vectors and no vector arithmetic, so
/// a static initializer computing a vector is not a constant.
#[test]
fn vector_arithmetic_is_not_a_constant() {
    let ops = ["+ (int[<2>]){3, 4}", "* 3", "<< 1", ">> 1", "& 3", "/ 1"];
    for op in ops {
        let src = format!("int[<2>] g = (int[<2>]){{1, 2}} {op};\nfn int main() => g[1];\n");
        let errs = analyze(&src).expect_err(&src);
        let msg = "The expression must be a constant value.";
        assert!(errs.iter().any(|e| e.message == msg), "{src}: {errs:?}");
    }
    let src = "const bool B = (int[<2>]){1, 2} == (int[<2>]){1, 2};\nfn int main() => B ? 1 : 2;\n";
    assert_eq!(run_all(src), 1);
}

/// A shift by a constant amount is a constant where safe mode guards the
/// amount, so it widens implicitly as c3c's folded constant does.
#[test]
fn a_guarded_shift_by_a_constant_amount_is_a_constant() {
    let src = r#"
        module std::core::builtin;
        alias PanicFn = fn void(String msg, String file, String fun, uint line, String fmt, any[] args);
        fn void on_panic(String msg, String file, String fun, uint line, String fmt, any[] args) {}
        PanicFn panic = &on_panic;
        module test;
        fn int main() { ulong sig = 5; ulong x = (1u << (10 - 1)) | sig; return (int)x; }
    "#;
    assert_eq!(run_all(src), 517);
}

#[test]
fn a_static_slice_of_a_constant_array_has_writable_backing() {
    let src = r#"
        const int[4] FOUR = { 1, 2, 3, 4 };
        int[] tail = FOUR[1..2];
        int[] head = FOUR[0..1];
        fn int main() {
            tail[0] = 10;
            head[0] = 20;
            return tail[0] + head[0] + FOUR[1] + FOUR[0] + tail[1] + head[1];
        }
    "#;
    assert_eq!(run_all(src), 38);
}

#[test]
fn a_static_slice_keeps_its_length_even_when_the_pointer_is_null() {
    let src = r#"
        module other;
        const String VIEW = (String)null[0..0];
        const String COPY = VIEW;
        enum Token : (String symbol) { INVALID { VIEW } }
        module app;
        import other;
        String data = other::COPY;
        fn int main() {
            Token t = Token.INVALID;
            return (int)data.len + (int)(data.ptr == null) + (int)(t.symbol.ptr == null);
        }
    "#;
    assert_eq!(run_all(src), 3);
}

#[test]
fn a_constant_c_string_has_an_address_even_when_empty() {
    let src = r#"
        const bool HAS_ADDRESS = (bool)(char*)"";
        const bool HAS_BYTES = (bool)"";
        fn int main() {
            ZString text = (ZString)"A" +++ "B" +++ '\0' +++ "C";
            if (!HAS_ADDRESS || HAS_BYTES) return 0;
            return text[0] + text[1] + text[2] + text[3];
        }
    "#;
    assert_eq!(run_all(src), 198);
}

#[test]
fn static_pointers_keep_their_strings_and_temporary_objects() {
    let src = r#"
        struct Point { int x; }
        enum Data : (Point pt, int* p, char* text) { A { { 5 }, &&3, "abc" } }
        Point* copy = &&Data.A.pt;
        constset Values : int* { TA = &&3, TB = &&4 }
        const ichar* SIGNED = (ichar*)"\xfe";
        char* label = "xyz";
        fn int main() {
            Data tag = Data.A;
            copy.x = 20;
            return copy.x + Data.A.pt.x + *tag.p + *(int*)Values.TB
                + (int)(tag.text[1] == 'b') + (int)(label[2] == 'z') + *SIGNED;
        }
    "#;
    assert_eq!(run_all(src), 32);
    analyze("int value = 1; int* copy = &&value;").expect_err("a mutable read is not constant");
}

/// A pointer constant is its address: a global initialized from it, from
/// an element address through it, or from its dereference holds an address
/// in the array it points into.
#[test]
fn a_pointer_constant_initializes_globals_with_its_address() {
    let src = "int[4] g = { 1, 2, 3, 4 };\nconst int* P = &g[1];\n\
               int* q_index = &P[1];\nint* q_deref = &(*P);\nint* q_copy = P;\n\
               fn int main() => (int)(q_index - &g[0]) * 100 + (int)(q_deref - &g[0]) * 10\n\
               + (int)(q_copy - &g[0]);\n";
    assert_eq!(run_all(src), 211);
}

/// Every form a constant takes, read back from every place a constant
/// reaches: the constant, a global and a static initialized from it, an
/// element, a member, and a compile-time variable taking the constant, an
/// element, or a member; c3c 0.8.7 runs each to the value given. An
/// optional constant that is not a fault is its value, and c3c refuses an
/// optional element or member.
#[test]
fn every_constant_form_reads_back_from_every_place() {
    const DECLS: &str = "int g1 = 5;\nint[4] garr = { 1, 2, 3, 4 };\n\
        struct Pt { int a; int b; }\nPt gpt = { 4, 6 };\nfn int seven() => 7;\n\
        alias Fnp = fn int();\ninterface Shower { fn int show(); }\n\
        struct Box (Shower) { int v; }\nfn int Box.show(&self) @dynamic => self.v;\n\
        Box gbox = { 8 };\nenum Color : char { RED, GREEN, BLUE }\n\
        constset Flag : int { LOW = 3, HIGH = 9 }\ntypedef Meters = int;\n\
        faultdef OOPS, OTHER;\nstruct Pair { int a; char b; long c; }\n\
        union Num { int i; float f; }\nbitstruct Bits : int { bool a : 0; int b : 1..4; }\n";
    let forms: &[(&str, &str, &str, i64)] = &[
        (
            "long",
            "0x1_0000_0007",
            "(int)(x >> 32) * 10 + (int)(x & 0xFF)",
            17,
        ),
        ("bool", "true", "x ? 5 : 6", 5),
        ("double", "2.5", "(int)(x * 10)", 25),
        ("Color", "Color.BLUE", "(int)x.ordinal + 10", 12),
        ("Flag", "Flag.HIGH", "(int)x", 9),
        ("Meters", "(Meters)42", "(int)x", 42),
        ("fault", "OOPS", "x == OOPS ? 1 : x == OTHER ? 2 : 3", 1),
        ("typeid", "double::typeid", "x == double::typeid ? 1 : 2", 1),
        ("int*", "&g1", "*x", 5),
        ("int*", "&garr[2]", "*x * 10 + (int)(x - &garr[0])", 32),
        ("int*", "&gpt.b", "*x", 6),
        ("Fnp", "&seven", "x()", 7),
        ("int[]", "{ 4, 5, 6 }", "(int)x.len * 10 + x[2]", 36),
        (
            "String",
            "\"hello\"",
            "(int)x.len * 10 + (x[1] == 'e' ? 1 : 0)",
            51,
        ),
        ("any", "&g1", "x.type == int::typeid ? *(int*)x.ptr : 0", 5),
        ("Shower", "&gbox", "x.show()", 8),
        ("int?", "5", "x", 5),
        ("int[3]", "{ 1, 2, 3 }", "x[0] + x[1] * 2 + x[2] * 4", 17),
        ("Pair", "{ 3, 4, 5 }", "x.a + x.b * 2 + (int)x.c * 4", 31),
        ("Num", "{ .i = 9 }", "x.i", 9),
        ("Bits", "{ .b = 5, .a = true }", "(int)x", 11),
        (
            "int[<4>]",
            "{ 1, 2, 3, 4 }",
            "x[0] + x[1] * 2 + x[2] * 4 + x[3] * 8",
            49,
        ),
    ];
    // (place, declarations, statements, the read)
    let places: &[(&str, &str, &str, &str)] = &[
        ("constant", "", "", "C"),
        ("global", "{T} g_t = C;", "", "g_t"),
        ("static", "", "static {T} s = C;", "s"),
        ("element", "const {T}[2] ARR = { C, C };", "", "ARR[1]"),
        (
            "member",
            "struct Holder { int pad; {T} m; }\nconst Holder H = { 7, C };",
            "",
            "H.m",
        ),
        ("variable", "", "{T} $x = C;\n{T} y = $x;", "y"),
        (
            "element variable",
            "const {T}[2] ARR = { C, C };",
            "{T} $x = ARR[1];\n{T} y = $x;",
            "y",
        ),
        (
            "member variable",
            "struct Holder { int pad; {T} m; }\nconst Holder H = { 7, C };",
            "{T} $x = H.m;\n{T} y = $x;",
            "y",
        ),
    ];
    for &(ty, val, check, want) in forms {
        let opt = ty.ends_with('?');
        for &(place, decl, body, read) in places {
            let skip = match place {
                "constant" | "global" | "static" => false,
                _ if opt => place != "variable",
                _ => false,
            };
            if skip {
                continue;
            }
            let (param, read) = match (opt, place) {
                (true, "constant") => ("int", read.to_string()),
                (true, _) => ("int", format!("{read} ?? 2")),
                _ => (ty, read.to_string()),
            };
            let src = format!(
                "{DECLS}const {ty} C = {val};\n{}\nfn int check({param} x) => {check};\n\
                 fn int main()\n{{\n{}\nreturn check({read});\n}}\n",
                decl.replace("{T}", ty),
                body.replace("{T}", ty)
            );
            assert_eq!(run_all(&src), want, "{ty} {val} in a {place}");
        }
    }
}

/// An `any`, an interface, a type id, a fault, and a function pointer as a
/// member, an element, a slice element, and a member two levels deep of an
/// aggregate initialized from an address or value, from a constant, or by
/// designators, read from a constant, a compile-time variable, a part of a
/// constant held by one, a global, and a local; c3c 0.8.7 gives 5 for each.
#[test]
fn every_boxed_and_id_member_reads_back_from_every_holder() {
    const DECLS: &str = "int g1 = 5;\nalias Fnp = fn int();\nfn int five() => 5;\n\
        interface Shower { fn int show(); }\nstruct Box (Shower) { int v; }\n\
        fn int Box.show(&self) @dynamic => self.v;\nBox gbox = { 5 };\n\
        faultdef OOPS, OTHER;\n";
    let types: &[(&str, &str, &str)] = &[
        ("any", "&g1", "x.type == int::typeid ? *(int*)x.ptr : 0"),
        ("Shower", "&gbox", "x.show()"),
        ("typeid", "int::typeid", "x == int::typeid ? 5 : 0"),
        ("fault", "OOPS", "x == OOPS ? 5 : 0"),
        ("Fnp", "&five", "x()"),
    ];
    // (position, aggregate, positional initializer, designated one, access)
    let positions: &[(&str, &str, &str, &str, &str)] = &[
        ("member", "Hold1", "{ 7, X }", "{ .pad = 7, .m = X }", ".m"),
        ("element", "{T}[2]", "{ X, X }", "{ [1] = X }", "[1]"),
        ("slice element", "{T}[]", "{ X, X }", "{ [1] = X }", "[1]"),
        (
            "deep member",
            "Hold2",
            "{ 1, { 7, X } }",
            "{ .a = 1, .inner = { .pad = 7, .m = X } }",
            ".inner.m",
        ),
    ];
    // (holder, declarations, statements, read)
    let holders: &[(&str, &str, &str, &str)] = &[
        ("constant", "const {A} K = {I};", "", "K{acc}"),
        ("variable", "", "{A} $k = {I};\n{T} y = $k{acc};", "y"),
        (
            "part variable",
            "const {A} K = {I};",
            "{T} $x = K{acc};\n{T} y = $x;",
            "y",
        ),
        ("global", "{A} gk = {I};", "", "gk{acc}"),
        ("local", "", "{A} rk = {I};", "rk{acc}"),
    ];
    for &(ty, val, check) in types {
        for &(pos, agg, by_pos, by_name, acc) in positions {
            let agg = agg.replace("{T}", ty);
            let inits = [
                ("a value", by_pos.replace('X', val)),
                ("a constant", by_pos.replace('X', "C")),
                ("designators", by_name.replace('X', val)),
            ];
            for (how, init) in &inits {
                for &(holder, decl, body, read) in holders {
                    let fill = |s: &str| {
                        (s.replace("{A}", &agg).replace("{I}", init))
                            .replace("{T}", ty)
                            .replace("{acc}", acc)
                    };
                    let src = format!(
                        "{DECLS}const {ty} C = {val};\nstruct Hold1 {{ int pad; {ty} m; }}\n\
                         struct Hold2 {{ int a; Hold1 inner; }}\n{}\n\
                         fn int check({ty} x) => {check};\n\
                         fn int main()\n{{\n{}\nreturn check({});\n}}\n",
                        fill(decl),
                        fill(body),
                        fill(read)
                    );
                    assert_eq!(run_all(&src), 5, "{ty} {pos} from {how} in a {holder}");
                }
            }
        }
    }
}

/// A slice literal of `any` or interface values in the initializer of a
/// constant or a compile-time variable keeps its elements in a constant, so a
/// compile-time variable holds the slice and an element of it; c3c gives 63.
#[test]
fn a_compile_time_variable_holds_a_slice_of_boxed_values_and_its_elements() {
    let src = "interface Shower { fn int show(); }\n\
        struct Box (Shower) { int v; }\n\
        fn int Box.show(&self) @dynamic => self.v;\n\
        int g1 = 2;\nBox b1 = { 3 };\n\
        const any[] K = { &g1, &g1 };\nconst Shower[] KS = { &b1, &b1 };\n\
        fn bool two(any y) => y.type == int::typeid && *(int*)y.ptr == 2;\n\
        fn int main() {\n\
            any $x = K[1];\n\
            any[] $k = { &g1, &g1 };\n\
            Shower $s = KS[1];\n\
            Shower[] $ks = { &b1 };\n\
            any y = $x;\nany z = $k[1];\nShower t = $s;\nShower u = $ks[0];\n\
            return (int)two(y) | (int)two(z) << 1 | (int)(t.show() == 3) << 2\n\
                | (int)(u.show() == 3) << 3 | (int)($k.len == 2) << 4 | (int)($ks.len == 1) << 5;\n\
        }\n";
    assert_eq!(run_all(src), 63);
}

/// A pointer cast of a type id is a compile-time value: the id, as a
/// run-time cast of it gives.
#[test]
fn a_type_id_cast_to_a_pointer_is_a_compile_time_value() {
    let src = "fn int main()\n{\n\
               long $b = (iptr)((uint*)bool::typeid);\n$b += 1;\n\
               typeid t = bool::typeid;\nreturn (int)($b - (iptr)(uint*)t);\n}\n";
    assert_eq!(run_all(src), 1);
}

/// A qualified name whose path more than one module declares it under
/// resolves to the module the unit imports before a std::core module, which
/// every unit sees, as c3c 0.8.7 resolves it: here the function, not the
/// macro.
#[test]
fn a_shared_module_path_prefers_the_imported_module() {
    let src = "module std::core::log;\nmacro int info(String fmt, ...) => 1;\n\
               module my::base::log;\nfn int info() => 7;\n\
               module my::thing;\nimport my::base;\nfn int main() => log::info();\n";
    assert_eq!(run_all(src), 7);
}

#[test]
fn qualified_aliases_share_their_declaring_scope_across_symbol_kinds() {
    let storage = r#"module storage;
        const int COUNT = 4;
        int value;
        fn int get() => 2;
        macro int one() => 1;
    "#;
    let facade = r#"module facade;
        import storage;
        alias TOTAL = storage::COUNT;
        alias indirect = storage::value;
        alias number = indirect;
        alias fetch = storage::get;
        alias delta = storage::one;
    "#;
    let app = r#"module app;
        import facade;
        $assert facade::TOTAL == 4;
        fn int main() {
            facade::number = 35;
            return facade::number + facade::TOTAL + facade::fetch() + facade::delta();
        }
    "#;
    for parts in [[storage, facade, app], [app, facade, storage]] {
        assert_eq!(run_all(&parts.join("\n")), 42);
    }
}

/// A macro call without an argument for a parameter that has no default
/// is refused with c3c 0.8.7's message.
#[test]
fn a_macro_call_missing_an_argument_is_refused() {
    let cases = [
        (
            "macro int f(int x) => x;",
            "f()",
            "This call expected a parameter of type 'int', did you forget it?",
        ),
        (
            "macro int f(x) => x;",
            "f()",
            "This call expected a parameter, did you forget it?",
        ),
        (
            "macro int f(int a, int b) => a + b;",
            "f()",
            "'f' expects 2 parameter(s), but none were provided.",
        ),
        (
            "macro int f(int a, int b = 2) => a + b;",
            "f()",
            "'f' expects 1-2 parameters, but none were provided.",
        ),
        (
            "macro int f(int a, int b, int c) => a + b + c;",
            "f(1)",
            "2 more arguments were expected after this one, did you forget them?",
        ),
        (
            "macro int f(int a, int b, int c = 3) => a + b + c;",
            "f(1)",
            "1-2 additional arguments were expected after this one, did you forget them?",
        ),
        (
            "macro int f(int a, int b) => a + b;",
            "f(a: 1)",
            "The parameter 'b' must be set, did you forget it?",
        ),
        (
            "macro int f(int a, ...) => a;",
            "f()",
            "'f' expects at least 1 parameter, but none were provided.",
        ),
        (
            "macro int f(int a, int b, ...) => a;",
            "f(1)",
            "1 more argument was expected after this one, did you forget it?",
        ),
    ];
    for (decl, call, msg) in cases {
        let src = alloc::format!("{decl}\nfn int main() => {call};\n");
        let errs = analyze(&src).expect_err(&src);
        assert_eq!(
            errs.iter().map(|e| e.message.as_str()).collect::<Vec<_>>(),
            [msg],
            "{src}"
        );
    }
}

/// A compile-time variable takes the value of a run-time constant: a
/// constant's member, whichever union member its initializer set, or an
/// address; c3c 0.8.7 runs these to 9 and 23.
#[test]
fn a_compile_time_variable_takes_a_run_time_constant() {
    let src = "struct Deep { union { struct { int x; int y; } long l; } }\n\
               const Deep D = { .y = 9 };\nfn int main() { int $y = D.y; return $y; }\n";
    assert_eq!(run_all(src), 9);
    let src = "int[4] g = { 1, 2, 3, 4 };\n\
               fn int main() { int* $p = &g[0] + 1; int*[2] $a = { &g[0] + 2, null };\n\
               return *$p * 10 + *$a[0]; }\n";
    assert_eq!(run_all(src), 23);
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
fn aliases_are_resolved_in_their_own_file_on_first_use() {
    let units = [
        (
            "use.c3",
            "module app; import second; struct Pair { Size x; Word y; } \
                    $assert Pair::size == 16;",
        ),
        ("alias.c3", "module app; import first; alias Size = Word;"),
        ("first.c3", "module first; alias Word = short;"),
        ("second.c3", "module second; alias Word = long;"),
    ]
    .map(parsed_unit);
    analyze_units(&units, crate::badc_codegen::target::Target::LinuxX64)
        .expect("the alias sees its own imports");
    let errs = analyze(
        "module a; alias Word = short; module b; alias Word = int; \
                        module client; import a, b; struct Cell { Word x; }",
    )
    .unwrap_err();
    assert!(
        errs.iter().any(|e| e.message.contains("defined in both")),
        "{errs:?}"
    );
    analyze(
        "alias Word @if(true) = short; alias Word @if(false) = int; \
             struct Cell { Word x; } $assert Cell::size == 2;",
    )
    .expect("a disabled alternative cannot shadow the selected alias");
}

#[test]
fn unused_type_aliases_still_report_cycles_and_invalid_typeids() {
    let units = [
        ("first.c3", "module a; import b; alias First = Second*;"),
        ("second.c3", "module b; import a; alias Second = a::First;"),
    ]
    .map(parsed_unit);
    let errs = analyze_units(&units, crate::badc_codegen::target::Target::LinuxX64)
        .expect_err("alias cycle");
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].file.as_deref(), Some("first.c3"));
    assert_eq!(errs[0].message, "Recursive definition of 'First'.");
    let errs = analyze("alias Unused = 42;").unwrap_err();
    assert!(
        errs.iter().any(|e| e.message.contains("constant typeid")),
        "{errs:?}"
    );
}

#[test]
fn typeof_demands_later_function_and_global_signatures() {
    let src = "alias Result = $Typeof(value()); \
               struct Pair { Result x; $Typeof(item) y; } \
               fn $Typeof(item) value() => item; \
               short item @if(true) = 7; int item @if(false); \
               $assert Pair::size == 4; fn int main() => value();";
    assert_eq!(run_all(src), 7);
    let units = [
        (
            "app.c3",
            "module app; import lib; \
                    alias Result = $Typeof(lib::value()); \
                    struct Cell { Result x; } $assert Cell::size == 2;",
        ),
        ("lib.c3", "module lib; import defs; fn Word value() => 1;"),
        ("defs.c3", "module defs; alias Word = short;"),
    ]
    .map(parsed_unit);
    analyze_units(&units, crate::badc_codegen::target::Target::LinuxX64)
        .expect("the signature uses its defining file's imports");
}

#[test]
fn typeof_signature_cycles_are_diagnosed_once() {
    for (src, name) in [
        ("alias Front = $Typeof(foo()); fn Front foo()=>1;", "Front"),
        ("alias Front = $Typeof(item); Front item;", "Front"),
        ("$Typeof(other) item; $Typeof(item) other;", "item"),
        (
            "fn $Typeof(other()) foo()=>1; fn $Typeof(foo()) other()=>1;",
            "foo",
        ),
    ] {
        let errs = analyze(src).expect_err(src);
        assert_eq!(errs.len(), 1, "{src}: {errs:?}");
        assert_eq!(
            errs[0].message,
            format!("Recursive definition of '{name}'.")
        );
    }
}

#[test]
fn conditional_aliases_and_layout_constants_cannot_default_on_failure() {
    let errs = analyze("alias Pick = MISSING ? int : Never; Pick x;").unwrap_err();
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(errs[0].message.contains("MISSING"), "{errs:?}");
    let errs = analyze("bool flag; alias Pick = flag ? int : long; Pick x;").unwrap_err();
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(errs[0].message.contains("constant condition"), "{errs:?}");
    analyze("alias Pick = LATER ??? int : Never; const LATER = true; Pick x;")
        .expect("a forward reference selects only its resolved branch");
    analyze("alias Pick = false ??? Never : long; Pick x;")
        .expect("a constant false condition selects the second branch");
    let errs = analyze("const N = Rec::size / (Rec::size - 4); struct Rec { int i; }")
        .expect_err("a failed check after layout must not retain a provisional value");
    assert!(
        errs.iter().any(|e| e.message.contains("division by zero")),
        "{errs:?}"
    );
}

#[test]
fn conditional_type_aliases_check_both_branches_except_for_triple_question() {
    analyze(
        "alias Word = Record::size == 4 ? int : long; \
             struct Record { int x; } $assert Word::size == 4;",
    )
    .expect("type property condition");
    analyze("alias Word = false ??? int[*] : short; $assert Word::size == 2;")
        .expect("lazy condition leaves the inferred type unchecked");
    analyze("alias Word = true ??? short : Word; $assert Word::size == 2;")
        .expect("unselected recursive name");
    let reexport = "module first; import lib; alias Word @weak = TARGET; \
                    module second; import lib; alias Word @weak = lib::Word; \
                    module lib; alias Word = short; module app; import first, second; \
                    $assert Word::size == 2;";
    analyze(&reexport.replace("TARGET", "lib::Word")).expect("same weak re-export");
    let errs = analyze(&reexport.replace("TARGET", "true ??? lib::Word : int")).unwrap_err();
    assert!(
        errs.iter().any(|e| e.message.contains("defined in both")),
        "{errs:?}"
    );
    for (src, msg) in [
        ("alias Word = true ? short : Never;", "Never"),
        ("alias Word = false ? Missing : short;", "Missing"),
        ("alias Word = true ? int : short[*];", "Inferred"),
        ("alias Word = false ??? int : short[*];", "Inferred"),
        ("alias Word = true ? short : Word;", "Recursive definition"),
    ] {
        let errs = analyze(src).expect_err(src);
        assert!(
            errs.iter().any(|e| e.message.contains(msg)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn generic_module_requires_distinguish_invalid_and_false_conditions() {
    let unit = |file: &str, src: &str| SourceUnit {
        default_module: String::from("main"),
        file_name: String::from(file),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(src).unwrap(),
    };
    let check = |cond: &str| {
        let decl =
            format!("<* @require {cond} *>\nmodule gm <N>; bool flag; struct Box {{ int x; }}");
        let units = [
            unit("gm.c3", &decl),
            unit("app.c3", "module app; import gm; gm::Box{2} b;"),
        ];
        analyze_units(&units, crate::badc_codegen::target::Target::LinuxX64)
    };
    check("N > 0").expect("a satisfied requirement");
    for (cond, file, message) in [
        ("N + MISSING > 0", "gm.c3", "MISSING"),
        ("flag", "gm.c3", "constant condition"),
        ("1 / 0 == 1", "gm.c3", "division by zero"),
        ("N < 0", "app.c3", "Parameter(s) failed validation"),
    ] {
        let errs = check(cond).expect_err(cond);
        assert_eq!(errs.len(), 1, "{cond}: {errs:?}");
        assert_eq!(errs[0].file.as_deref(), Some(file), "{cond}: {errs:?}");
        assert!(errs[0].message.contains(message), "{cond}: {errs:?}");
    }
}

#[test]
fn assert_messages_are_constant_strings_and_preserve_bytes() {
    for msg in ["s", "s, 1", "123", "x\"41\""] {
        let src = format!("fn void f(bool c, String s) {{ assert(c, {msg}); }}");
        let errs = analyze(&src).expect_err(msg);
        assert_eq!(errs.len(), 1, "{msg}: {errs:?}");
        assert_eq!(
            errs[0].span.start as usize,
            src.find("assert(c, ").unwrap() + "assert(c, ".len()
        );
    }
    let p = analyze(
        r#"const String MSG = "v=%d";
        fn void f(bool c, int v) { assert(c, "\xff"); assert(c, MSG, v); assert(c); }"#,
    )
    .expect("constant messages and runtime formatting arguments");
    assert!(p.fns[0].body.iter().any(
        |stmt| matches!(&stmt.kind, hir::TypedStmtKind::Assert { msg, .. } if msg == &[0xff])
    ));
}

/// A contract is lexed again from its doc comment; its expressions keep
/// their places in the file, so an error in one names its line and column,
/// after an `@ensure`'s `return` as before it.
#[test]
fn an_error_in_a_contract_names_its_place() {
    let src = "<*\n @require missing > 0\n*>\nfn int f(int a) => a;\n\
               <* @ensure return > absent *>\nfn int g() => 1;\n";
    let errs = analyze(src).expect_err("undeclared names");
    let map = LineMap::new(src);
    let places: Vec<(u32, u32)> = (errs.iter())
        .map(|e| {
            let at = map.line_col(e.span.start);
            (at.line, at.col)
        })
        .collect();
    assert!(places.contains(&(2, 11)), "{places:?}");
    assert!(places.contains(&(5, 21)), "{places:?}");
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

/// Declarations that name later ones resolve at any chain length: aliases,
/// global aliases, interface parents, and typedefs, whose size, implicit
/// conversion, and use as a switch operand reach the end of the chain.
#[test]
fn declaration_chains_resolve_at_any_length() {
    let n = 40;
    let chain = |decl: &dyn Fn(usize) -> String| (0..n).map(decl).collect::<Vec<_>>().join("\n");
    let aliases = chain(&|i| format!("alias Ta{i} = Ta{};", i + 1));
    let globals = chain(&|i| format!("alias g{i} = g{};", i + 1));
    let ifaces = chain(&|i| format!("interface Ifc{i} : Ifc{} {{}}", i + 1));
    let typedefs = chain(&|i| format!("typedef Td{i} = inline Td{};", i + 1));
    let src = format!(
        "{aliases}\nalias Ta{n} = int;\n{globals}\nint g{n} = 5;\n\
         {ifaces}\ninterface Ifc{n} {{ fn int f(); }}\n\
         struct Sx (Ifc0) {{ int v; }}\nfn int Sx.f(&self) @dynamic => self.v;\n\
         {typedefs}\nstruct Big {{ long a; long b; long c; }}\ntypedef Td{n} = inline Big;\n\
         typedef Te0 = inline Te1;\ntypedef Te1 = inline Te2;\n{}\ntypedef Te{n} = inline int;\n\
         fn int main() {{\n  Ta0 a = 1; Sx s = {{ 2 }}; Ifc0 x = &s; Te0 e = (Te0)3; int ei = e;\n\
         int sw; switch (e) {{ case (Te0)3: sw = 4; default: sw = 100; }}\n\
         return a + x.f() + ei + sw + g0 + (int)Td0::size;\n}}\n",
        (2..n)
            .map(|i| format!("typedef Te{i} = inline Te{};", i + 1))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert_eq!(run_all(&src), 1 + 2 + 3 + 4 + 5 + 24);
}

/// A declaration met again while it is being resolved is a recursive
/// definition: alias, global alias, interface parent, and typedef cycles.
#[test]
fn declaration_cycles_are_recursive_definitions() {
    for (bad, name) in [
        ("alias Ta = Tb;\nalias Tb = Ta;", "Ta"),
        ("alias Ta = Ta;", "Ta"),
        ("alias Ta = Tb*;\nalias Tb = Ta*;", "Ta"),
        ("alias Ta = Tc;\nalias Tb = Ta;\nalias Tc = Tb;", "Ta"),
        ("alias fa = fb;\nalias fb = fa;", "fa"),
        ("alias fa = fa;", "fa"),
        ("interface Ia : Ib {}\ninterface Ib : Ia {}", "Ia"),
        ("interface Ia : Ia {}", "Ia"),
        ("typedef Td = Tb;\ntypedef Tb = Td;", "Td"),
    ] {
        let src = format!("{bad}\nfn int main() => 0;\n");
        let errs = analyze(&src).expect_err(&src);
        let msg = format!("Recursive definition of '{name}'.");
        assert!(errs.iter().any(|e| e.message == msg), "{src}: {errs:?}");
    }
}

#[test]
fn declaration_names_observe_their_lexical_class() {
    for (decl, kind) in [
        ("enum NAME { X }", "enum"),
        ("struct NAME { int x; }", "struct"),
        ("union NAME { int x; }", "union"),
        ("bitstruct NAME : int { int x : 0..3; }", "bitstruct"),
        ("typedef NAME = int;", "distinct type"),
        ("interface NAME { fn void f(); }", "interface"),
        ("constset NAME : int { X = 1 }", "constset"),
        ("constdef NAME : int { X = 1 }", "constset"),
    ] {
        for (name, reason) in [
            ("ABC", "cannot be all uppercase"),
            ("_abc", "must start with an uppercase letter"),
        ] {
            let src = decl.replace("NAME", name);
            let errors = analyze(&src).expect_err(&src);
            assert_eq!(
                errors[0].message,
                format!("Names of {kind}s {reason}."),
                "{src}"
            );
        }
        for name in ["Abc", "_Abc"] {
            let src = decl.replace("NAME", name);
            analyze(&src).expect(&src);
        }
    }
    for (src, message) in [
        ("faultdef abc;", "Names of faults must be all uppercase."),
        (
            "faultdef ABC, Abc;",
            "Names of faults must be all uppercase.",
        ),
        (
            "enum Abc { X, x }",
            "Names of enum constants must be all uppercase.",
        ),
        (
            "constset Abc : int { X = 1, Yy = 2 }",
            "Names of enum constants must be all uppercase.",
        ),
        (
            "fn void __() {}",
            "An identifier may not consist of only '_' characters.",
        ),
        (
            "fn void Foo() {}",
            "A function name must start with lower case",
        ),
        ("fn void FOO() {}", "A type name was expected here."),
        (
            "macro void Foo() {}",
            "A function name must start with lower case",
        ),
        (
            "struct Foo { int x; } fn void Foo.Bar(&self) {}",
            "Expected a function name here",
        ),
        (
            "struct Foo { int x; } macro void Foo.Bar(&self) {}",
            "Expected a macro name here",
        ),
    ] {
        let errors = analyze(src).expect_err(src);
        assert!(errors[0].message.starts_with(message), "{src}: {errors:?}");
    }
}

#[test]
fn member_declarations_take_lower_case_names() {
    for (decl, msg) in [
        (
            "struct Foo { int MEMBER; }",
            "A valid member name was expected here.",
        ),
        (
            "union Foo { int MEMBER; }",
            "A valid member name was expected here.",
        ),
        (
            "struct Foo { union MEMBER { int x; } }",
            "The name of an inner struct or union must be a name starting with a lowercase letter.",
        ),
        (
            "bitstruct Foo : int { int MEMBER : 0..3; }",
            "Expected a field name with an initial lower case.",
        ),
        (
            "enum Ee : int (int MEMBER) { ONE { 1 } }",
            "Expected a name starting with a lower-case letter.",
        ),
    ] {
        for name in ["ABC", "Val"] {
            let src = decl.replace("MEMBER", name);
            let errors = analyze(&src).expect_err(&src);
            assert_eq!(errors[0].message, msg, "{src}");
        }
        for name in ["value", "_value"] {
            let src = decl.replace("MEMBER", name);
            analyze(&src).expect(&src);
        }
    }
    let errs = analyze("struct Foo { int first, Second; }").expect_err("case of second field");
    assert!(errs[0].message.contains("Did you accidentally use ','"));
}

#[test]
fn shared_variable_declarations_and_reserved_size_type() {
    for (src, message) in [
        ("int a = 1, b;", "Expected ';'"),
        (
            "int a, b = 2;",
            "Initialization is not allowed with multiple declarations.",
        ),
        (
            "fn void f() { int a = 1, b = 2; }",
            "Multiple variable declarations cannot use initialization.",
        ),
        (
            "fn void f() { int a, b, c = 2; }",
            "Multiple variable declarations cannot use initialization.",
        ),
        (
            "fn void f() { int a @noinit, b; }",
            "Multiple variable declarations must have attributes at the end.",
        ),
        (
            "fn void f() { int a, int b; }",
            "A type cannot be used as a variable name",
        ),
        ("fn void f() { isz n = 1; }", "Use 'sz'"),
        ("isz n = 1;", "Use 'sz'"),
        ("fn void f(isz n) {}", "Use 'sz'"),
        ("fn int f() => int.max;", "Use 'int::max'"),
        ("fn usz f() => uint.sizeof;", "Use 'uint::size'"),
    ] {
        let errs = analyze(src).expect_err(src);
        assert!(
            errs.iter().any(|e| e.message.contains(message)),
            "{src}: {errs:?}"
        );
    }
    analyze(
        r#"
        int a, b;
        fn sz add(sz isz) {
            int i, j @noinit;
            i = 1;
            j = 2;
            for (int x = i, int y = j; x < y; x++) isz += x;
            return isz;
        }
    "#,
    )
    .expect("shared attributes, separate for declarations, and isz as an identifier");
}

/// `Type::prop` names a type property and `Type.name` an enum constant, a
/// member, or a method; a method named like a property is reached by `.`.
#[test]
fn type_properties_and_type_members_take_their_own_separator() {
    let src = r#"
        struct Foo { int a; }
        fn usz Foo.size(&self) => 99;
        fn usz Foo.alignment(&self) => 15;
        fn int Foo.get(&self) => self.a;
        alias SizeFn = fn usz(Foo*);
        enum En { A, B }
        typedef Sl = inline int[];
        macro int count(...) => $vaarg.len;
        fn int main() {
            Foo f = { 3 };
            SizeFn m = &Foo.size;
            SizeFn align_fn = &Foo.alignment;
            if (align_fn(&f) != 15 || Foo::alignment != 4) return -1;
            if (int[2]::inner.kind != int::kind) return -2;
            int[2] a;
            Sl s = (Sl)a[..];
            $Typeof(f.a) t = 1;
            $Typefrom("int") u = 1;
            return (int)m(&f) + Foo.get(&f) + (int)Foo::size + En.B.ordinal
                + En::from_ordinal(1).ordinal + (int)s.len + t + u + count(1, 2)
                + (int)$Typeof(t)::size;
        }
    "#;
    assert_eq!(run_all(src), 99 + 3 + 4 + 1 + 1 + 2 + 1 + 1 + 2 + 4);
}

/// A property through `.`, a member or method through `::`, and the
/// compile-time builtins c3c no longer has are refused.
#[test]
fn misplaced_type_separators_and_removed_builtins_are_refused() {
    let pre = "struct Foo { int a; }\nfn int Foo.get(&self) => self.a;\n\
               struct Bar { int size; }\nenum En { A, B }\n\
               typedef Sl = inline int[];\nfn usz Sl.len(self) => 7;\n";
    for (body, msg) in [
        (
            "return (int)Foo.size;",
            "No method or inner struct/union 'Foo.size' found.",
        ),
        (
            "return int.max;",
            "'int' does not have a member or method 'max'.",
        ),
        (
            "return (int)Foo::nosuch;",
            "'nosuch' is not a valid property for 'Foo'.",
        ),
        (
            "return (int)Foo::sizeof;",
            "'sizeof' is not a valid property for 'Foo'.",
        ),
        (
            "Foo f; return Foo::get(&f);",
            "'get' is not a valid property for 'Foo'.",
        ),
        (
            "return En::B.ordinal;",
            "A type property, like 'name' or 'size' was expected",
        ),
        (
            "return Foo.typeid == Foo::typeid ? 1 : 0;",
            "A type can't appear here.",
        ),
        (
            "return En.from_ordinal(1).ordinal;",
            "No method or inner struct/union 'En.from_ordinal'",
        ),
        (
            "int[2] a; Sl s = (Sl)a[..]; return (int)s.len();",
            "This value cannot be invoked",
        ),
        ("return En.C.ordinal;", "'En' has no enumeration value 'C'."),
        (
            "return (int)Foo.a.offsetof;",
            "No member or property 'offsetof' was found.",
        ),
        (
            "return (int)Foo.a.size;",
            "No member or property 'size' was found.",
        ),
        (
            "typeid t = $Typeof(Bar.size)::typeid; return 0;",
            "Cannot get typeid of 'member_ref'",
        ),
        (
            "int x; return (int)$sizeof(x);",
            "'$sizeof' could not be found",
        ),
        (
            "int x; return $nameof(x).len;",
            "'$nameof' could not be found",
        ),
        (
            "int x; return $qnameof(x).len;",
            "'$qnameof' could not be found",
        ),
        (
            "int x; return (int)$typeof(x);",
            "'$typeof' could not be found",
        ),
        (
            "return (int)$alignof(int);",
            "'$alignof' could not be found",
        ),
    ] {
        let src = format!("{pre}fn int main() {{ {body} }}\n");
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(msg)),
            "{src}: {errs:?}"
        );
    }
    for (decl, msg) in [
        ("macro int f(...) => $vaarg(1);", "Expected '['."),
        (
            "macro int f(...) => $vacount;",
            "'$vacount' could not be found",
        ),
    ] {
        let src = format!("{decl}\nfn int main() => f(1, 2);\n");
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(msg)),
            "{src}: {errs:?}"
        );
    }
}

/// `@init` and `@finalizer` take one constant priority from 1 to 65535.
#[test]
fn init_and_finalizer_priorities_are_checked() {
    for (attr, msg) in [
        (
            "@init(0)",
            "The priority must be a value between 1 and 65535",
        ),
        (
            "@finalizer(70000)",
            "The priority must be a value between 1 and 65535",
        ),
        ("@finalizer(1, 2)", "Too many arguments for the attribute."),
        ("@init(1, 2)", "Too many arguments for the attribute."),
        (
            "@init(true)",
            "Expected an integer compile time constant value.",
        ),
        (
            "@finalizer(\"x\")",
            "Expected an integer compile time constant value.",
        ),
    ] {
        let src = format!("fn void a() {attr} {{}}\nfn int main() => 0;\n");
        let errs = analyze(&src).expect_err(&src);
        assert!(errs.iter().any(|e| e.message == msg), "{src}: {errs:?}");
    }
}

#[test]
fn vaarg_values_type_arguments_and_reflection_check_the_same_index() {
    for body in [
        "(int)$vaarg[1]",
        "@size($vaarg[1])",
        "(int)$reflect($vaarg[1]).size",
        "(int)$Typeof($vaarg[1])::size",
    ] {
        let src = format!(
            "macro int @size($Type) => (int)$Type::size; \
                           macro int probe(...) => {body}; fn int main() => probe(1);"
        );
        let errs = analyze(&src).expect_err(&src);
        assert_eq!(errs.len(), 1, "{src}: {errs:?}");
        assert!(errs[0].message.contains("out of bounds"), "{errs:?}");
    }
    let errs = analyze("fn int main() => (int)$reflect($vaarg[0]).size;").unwrap_err();
    assert!(errs[0].message.contains("inside of a macro"), "{errs:?}");
    analyze(
        "macro int probe(...) => (int)$reflect($vaarg[0]).size; \
             $assert probe((short)1) == 2; $assert probe(short) == typeid::size;",
    )
    .expect("reflection on the caller's value");
}

/// `...$vaarg[range]` splats the arguments in the range, its end included,
/// into an initializer list, a call, and a macro call.
#[test]
fn a_vaarg_range_includes_its_end() {
    let digits = |s: &str| s.bytes().fold(9, |r, b| r * 10 + i64::from(b - b'0'));
    for (range, args) in [
        ("1..2", "23"),
        ("1:2", "23"),
        ("..1", "12"),
        (":2", "12"),
        ("^2..", "34"),
        ("1..", "234"),
        ("^3..^2", "23"),
        ("0..^1", "1234"),
        ("1..1", "2"),
        ("1:1", "2"),
        ("1:0", ""),
        ("2..1", ""),
        ("..", "1234"),
        ("3..", "4"),
        ("^0..", ""),
    ] {
        let src = format!(
            "fn int digits(int... xs) {{ int r = 9; foreach (v : xs) r = r * 10 + v; return r; }}\n\
             macro int @mdigits(...) => digits(...$vaarg);\n\
             macro int @count(...) => $vaarg.len;\n\
             macro int list(...) {{ int[*] a = {{ 9, ...$vaarg[{range}] }}; int r; \
             foreach (v : a) r = r * 10 + v; return r; }}\n\
             macro int call(...) => digits(...$vaarg[{range}]);\n\
             macro int mcall(...) => @mdigits(...$vaarg[{range}]);\n\
             macro int count(...) => @count(...$vaarg[{range}]);\n\
             fn int main() {{\n\
               if (count(1, 2, 3, 4) != {}) return -3;\n\
               if (list(1, 2, 3, 4) != call(1, 2, 3, 4)) return -1;\n\
               if (call(1, 2, 3, 4) != mcall(1, 2, 3, 4)) return -2;\n\
               return call(1, 2, 3, 4);\n\
             }}\n",
            args.len()
        );
        assert_eq!(run_all(&src), digits(args), "{range}");
    }
}

#[test]
fn a_variadic_range_sets_the_length_of_a_macro_result() {
    let src = r#"
        macro int[*] @pair(...) => { 7, ...$vaarg[0..1], 8 };
        macro int[*] @empty(...) { return { 7, ...$vaarg[^0..], 8 }; }
        fn int main() {
            if (@pair(1, 2) != { 7, 1, 2, 8 }) return 1;
            if (@empty(1, 2) != { 7, 8 }) return 2;
            return 42;
        }
    "#;
    assert_eq!(run_all(src), 42);
}

/// A `$vaarg` range is checked against the arguments and is taken only after
/// `...`, which takes a range, not one argument.
#[test]
fn vaarg_ranges_outside_the_arguments_are_refused() {
    for (range, msg) in [
        ("1..5", "End index would exceed the number of parameters."),
        ("1:5", "End index would exceed the number of parameters."),
        ("5..", "Start index exceeds the number of parameters (4)."),
        ("..^5", "End index exceeds the number of parameters (4)."),
        ("3..1", "The end index is before the start index."),
        ("1", "...$vaarg expected a range."),
        ("^1", "...$vaarg expected a range."),
    ] {
        for call in ["g(...$vaarg[{}])", "(int)(int[*]){ ...$vaarg[{}] }.len"] {
            let call = call.replace("{}", range);
            let src = format!(
                "fn int g(int... xs) => (int)xs.len;\nmacro int f(...) => {call};\n\
                 fn int main() => f(1, 2, 3, 4);\n"
            );
            let errs = analyze(&src).expect_err(&src);
            assert!(errs.iter().any(|e| e.message == msg), "{src}: {errs:?}");
        }
    }
    for body in ["g($vaarg[1..2])", "g($vaarg[1:2])"] {
        let src = format!(
            "fn int g(int... xs) => (int)xs.len;\nmacro int f(...) => {body};\n\
             fn int main() => f(1, 2, 3, 4);\n"
        );
        let errs = analyze(&src).expect_err(&src);
        assert!(
            errs.iter().any(|e| e.message == "Expected ']'."),
            "{src}: {errs:?}"
        );
    }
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
        is_stdlib: false,
        is_interface: false,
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
    analyze_units(&all, crate::badc_codegen::target::Target::LinuxX64).expect("analyzes with std");
}

#[test]
fn bundled_diagnostics_locate_the_token_in_the_module_text() {
    let file = "<stdlib:std::io>";
    let text = super::stdlib::bundled_source(file).unwrap();
    let offset = text.find("data += size;").unwrap() + "data += ".len();
    let err = C3Error::new(
        super::diag::Phase::Sema,
        Span::new(offset as u32, offset as u32 + 4),
        "bad stride",
    )
    .with_file(file);
    let src = "import std::io;\nfn int main() => 0;\n";
    let diagnostic = err.to_diagnostic("main.c3", src, &LineMap::new(src));
    let loc = diagnostic.loc.unwrap();
    assert_eq!(loc.file, file);
    assert_eq!(loc.line as usize, text[..offset].lines().count());
    let line = diagnostic.source_line.unwrap();
    let columns = loc.columns.unwrap();
    assert_eq!(columns.start as usize, line.find("size").unwrap() + 1);
    assert_eq!(columns.width, 4);
}

#[test]
fn io_collection_stride_matches_the_targets_pointer_width() {
    let src = "import std::io; fn int main() { io::printfn(\"%d\", 42); return 0; }";
    for target in [Target::Wasm32Wasi, Target::Wasm64Wasi] {
        let opts = CompileOptions {
            target,
            ..Default::default()
        };
        compile_source_with_options(src, &opts)
            .unwrap_or_else(|errs| panic!("{target:?}: {errs:?}"));
    }
}

fn run_vm(src: &str) -> i64 {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.to_diagnostic("<test>", src, &map).to_string())
            .collect();
        panic!("C3 compile failed:\n{}", msg.join("\n"));
    });
    crate::Vm::new(prog)
        .run()
        .unwrap_or_else(|e| panic!("VM execution failed: {e}"))
}

#[cfg(all(feature = "std", feature = "optimizer"))]
fn run_all(src: &str) -> i64 {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.to_diagnostic("<test>", src, &map).to_string())
            .collect();
        panic!("C3 compile failed:\n{}", msg.join("\n"));
    });
    let vm_res = crate::Vm::new(prog.clone())
        .run()
        .unwrap_or_else(|e| panic!("VM execution failed: {e}"));
    let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
    let jit_o0 = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new().with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O0 failed: {e}"));
    let jit_opt = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O failed: {e}"));
    assert_eq!(vm_res as i32, jit_o0, "VM ({vm_res}) != JIT -O0 ({jit_o0})");
    assert_eq!(jit_o0, jit_opt, "JIT -O0 ({jit_o0}) != JIT -O ({jit_opt})");
    vm_res
}

#[cfg(not(all(feature = "std", feature = "optimizer")))]
fn run_all(src: &str) -> i64 {
    run_vm(src)
}

/// A cast of an integer to a narrower type takes its low bits, also of one
/// that a cast of a floating-point value made.
#[test]
fn a_narrowed_integer_from_a_float_keeps_its_low_bits() {
    let src = r#"
fn long low32(double d) @noinline => (int)(long)d;
fn long low16(double d) @noinline => (short)(long)d;
fn long low8(double d) @noinline => (ichar)(uint)d;
fn long direct(double d) @noinline => (int)d;
fn int main() {
    double d = 3000040136;
    double* p = &d;
    if (low32(*p) != -1294927160) return 1;
    if (low16(*p) != -1336) return 2;
    if (low8(*p) != -56) return 3;
    if (direct(-*p / 2) != -1500020068) return 4;
    return 0;
}
"#;
    assert_eq!(run_all(src), 0);
}

#[test]
fn arithmetic_control_flow_and_recursion() {
    let src = r#"
        fn int fib(int n) {
            if (n <= 1) return n;
            return fib(n - 1) + fib(n - 2);
        }
        fn int main() {
            int sum = 0;
            for (int i = 0; i < 10; i++) {
                if (i == 3) continue;
                sum += i;
            }
            int k = 0;
            int w = 0;
            while (k < 5) {
                w += k;
                k++;
            }
            int d = 0;
            do { d += 2; } while (d < 6);
            // sum = 45 - 3 = 42, w = 10, d = 6, fib(7) = 13 -> total = 71
            return sum + w + d + fib(7);
        }
    "#;
    assert_eq!(run_all(src), 71);
}

#[test]
fn labeled_loops_and_switch_ranges_nextcase() {
    let src = r#"
        fn int classify(int x) {
            int acc = 0;
            switch (x) {
                case 0..3:
                    acc += 10;
                    nextcase;
                case 4:
                    acc += 5;
                case 5:
                    acc += 20;
                    nextcase 99;
                case 99:
                    acc += 7;
                default:
                    acc += 1;
            }
            return acc;
        }
        fn int main() {
            int found = 0;
            OUTER: for (int i = 1; i <= 5; i++) {
                for (int j = 1; j <= 5; j++) {
                    if (i * j == 12) {
                        found = i * 10 + j;
                        break OUTER;
                    }
                }
            }
            // classify(2) = 10 + 5 = 15
            // classify(5) = 20 + 7 = 27
            // classify(42) = 1
            // found = 34 (i=3, j=4)
            return classify(2) + classify(5) + classify(42) + found;
        }
    "#;
    assert_eq!(run_all(src), 15 + 27 + 1 + 34);
}

#[test]
fn structs_unions_inline_and_methods() {
    let src = r#"
        struct Base {
            int id;
            int tag;
        }
        struct Derived {
            inline Base base;
            int extra;
        }
        union Word {
            uint u;
            char[4] bytes;
        }
        fn int Derived.total(&self) => self.id + self.tag + self.extra;
        fn void Derived.bump(&self, int d = 10) {
            self.extra += d;
        }
        fn int main() {
            Derived d = { .base = { 10, 20 }, .extra = 5 };
            d.bump();
            d.bump(d: 7);
            Word w = { .u = 0x01020304 };
            int low = (int)w.bytes[0];
            // d.total() = 10 + 20 + (5 + 10 + 7) = 52; low = 4
            return d.total() + low;
        }
    "#;
    assert_eq!(run_all(src), 56);
}

#[test]
fn slices_subscripting_and_foreach() {
    let src = r#"
        fn int sum_slice(int[] s) {
            int total = 0;
            foreach (i, v : s) {
                total += (int)i + v;
            }
            return total;
        }
        fn int main() {
            int[5] arr = { 10, 20, 30, 40, 50 };
            int[] mid = arr[1..3]; // {20, 30, 40}
            int[] tail = arr[2:2]; // {30, 40}
            foreach (&x : mid) {
                *x += 1;
            }
            int rev_first = 0;
            foreach_r (v : tail) {
                rev_first = rev_first * 10 + (v / 10);
            }
            // arr is now {10, 21, 31, 41, 50}
            // arr[^1] = 50, arr[^2] = 41
            // sum_slice(mid) = (0+21)+(1+31)+(2+41) = 96
            // tail sees mutated {31, 41}, rev_first = 4*10 + 3 = 43
            return sum_slice(mid) + arr[^1] - arr[^2] + rev_first;
        }
    "#;
    assert_eq!(run_all(src), 96 + 50 - 41 + 43);
}

#[test]
fn enums_associated_values_and_bitstructs() {
    let src = r#"
        enum Color : int (int weight) {
            RED = 3,
            GREEN = 7,
            BLUE = 11,
        }
        bitstruct Flags : uint {
            uint kind : 0..3;
            bool active : 4;
            uint level : 5..12;
        }
        fn int main() {
            Color c = Color.GREEN;
            Flags f;
            f.kind = 5;
            f.active = true;
            f.level = 42;
            int act = f.active ? 1 : 0;
            return c.weight + (int)c.ordinal + (int)f.kind + act + (int)f.level;
        }
    "#;
    // weight(7) + ordinal(1) + kind(5) + active(1) + level(42) = 56
    assert_eq!(run_all(src), 56);
}

#[test]
fn optionals_faults_and_defer_unwind() {
    let src = r#"
        faultdef DIV_ZERO, NEGATIVE;
        int log_val = 0;

        fn int? checked_div(int a, int b) {
            defer log_val += 1;
            defer try log_val += 10;
            defer catch log_val += 100;
            if (b == 0) return DIV_ZERO?;
            if (a < 0) return NEGATIVE?;
            return a / b;
        }

        fn int? compute(int a, int b) {
            int q = checked_div(a, b)!;
            return q * 2;
        }

        fn int main() {
            int r1 = compute(20, 4) ?? -1; // 10; log_val += 1 + 10 = 11
            int r2 = compute(20, 0) ?? 5;  // 5;  log_val += 1 + 100 = 112
            int r3 = 0;
            if (try v = checked_div(12, 3)) {
                r3 = v; // 4; log_val += 11 = 123
            }
            int caught = 0;
            if (catch err = checked_div(-1, 2)) {
                if (err == NEGATIVE) caught = 7; // log_val += 101 = 224
            }
            int r4 = checked_div(9, 3)!!; // 3; log_val += 11 = 235
            // Expected: 10 + 5 + 4 + 7 + 3 + 235 = 264 -> mod/return small
            return r1 + r2 + r3 + caught + r4 + (log_val - 200);
        }
    "#;
    // r1=10, r2=5, r3=4, caught=7, r4=3, log_val-200 = 35 -> sum = 64
    assert_eq!(run_all(src), 64);
}

#[test]
fn macros_lambdas_distinct_and_compile_time() {
    let src = r#"
        typedef Meters = int;
        alias IntOp = fn int(int, int);

        macro int @square(x) {
            return x * x;
        }

        macro @swap(#a, #b) {
            var tmp = #a;
            #a = #b;
            #b = tmp;
        }

        fn int apply(IntOp op, int x, int y) => op(x, y);

        fn int main() {
            $assert(Meters::size == 4);
            int a = 3;
            int b = 8;
            @swap(a, b);
            int sq = @square(a); // 64
            IntOp add_fn = fn int(int x, int y) => x + y;
            int s = apply(add_fn, a, b); // 11
            int ct = 0;
            $if (long::size == 8):
                ct = 5;
            $else
                ct = 99;
            $endif
            return sq + s + ct;
        }
    "#;
    assert_eq!(run_all(src), 80);
}

#[test]
fn int128_and_builtins() {
    let src = r#"
        fn int main() {
            int128 a = (int128)1000000000;
            int128 b = a * a;
            int128 c = b + (int128)7 - a * a;
            int n = (int)c; // 7
            uint clz = $$clz((uint)0x00000010); // 27
            uint ctz = $$ctz((uint)0x00000010); // 4
            uint pop = $$popcount((uint)0b101101); // 4
            int mn = $$min(12, 5); // 5
            int mx = $$max(12, 5); // 12
            int ab = $$abs(-9); // 9
            double sq = $$sqrt(81.0); // 9.0
            double fm = $$fma(2.0, 3.0, 4.0); // 10.0
            int atom = 10;
            int prev = $$atomic_fetch_add(&atom, 5); // prev=10, atom=15
            int old_cas = $$compare_exchange(&atom, 15, 22); // old=15, atom=22
            return n + (int)clz + (int)ctz + (int)pop + mn + mx + ab + (int)sq + (int)fm + prev + old_cas + atom;
        }
    "#;
    // 7 + 27 + 4 + 4 + 5 + 12 + 9 + 9 + 10 + 10 + 15 + 22 = 134
    assert_eq!(run_all(src), 134);
}

#[test]
fn generic_module_and_stdlib_list() {
    let src = r#"
        module pair{First, Second};
        struct Pair {
            First first;
            Second second;
        }
        fn First Pair.get_first(&self) => self.first;

        module app;
        import pair;
        import std::collections::list;
        import std::sort;

        alias IntPair = Pair{int, int};
        alias IntList = List{int};

        fn int main() {
            IntPair p = { 13, 29 };
            IntList xs;
            xs.push(30);
            xs.push(10);
            xs.push(20);
            sort::quicksort_ints(xs.array_view());
            int total = p.get_first() + xs.get(0) + xs.get(1) * 2 + xs.pop();
            xs.free();
            // 13 + 10 + 40 + 30 = 93
            return total;
        }
    "#;
    assert_eq!(run_all(src), 93);
}

#[test]
fn any_typeid_and_tlocal() {
    let any_src = r#"
        fn int inspect(any v) {
            switch (v.type) {
                case int:
                    return *(int*)v.ptr;
                case long:
                    return (int)(*(long*)v.ptr);
                default:
                    return -1;
            }
        }
        fn int main() {
            int x = 19;
            long y = 23;
            return inspect(&x) + inspect(&y);
        }
    "#;
    assert_eq!(run_all(any_src), 42);

    let tls_src = r#"
        tlocal int tls_counter = 5;
        fn int main() {
            tls_counter += 4;
            return tls_counter;
        }
    "#;
    assert_eq!(run_vm(tls_src), 9);
}

#[test]
fn init_and_multi_unit_compilation() {
    let lib_src = r#"
        module mathutil;
        int seed = 0;
        fn void setup() @init {
            seed = 17;
        }
        fn int add_seed(int x) => x + seed;
    "#;
    let main_src = r#"
        module app;
        import mathutil;
        fn int main() => mathutil::add_seed(25);
    "#;
    let u1 = SourceUnit {
        default_module: String::from("mathutil"),
        file_name: String::from("mathutil.c3"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(lib_src).expect("parse lib"),
    };
    let u2 = SourceUnit {
        default_module: String::from("app"),
        file_name: String::from("app.c3"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(main_src).expect("parse main"),
    };
    let prog = compile_units(&[u1, u2], &CompileOptions::default()).expect("compile multi-unit");
    let vm_res = crate::Vm::new(prog.clone()).run().expect("vm run");
    assert_eq!(vm_res, 42);
    #[cfg(feature = "std")]
    {
        let jit_res = crate::jit_run(&prog, &[String::from("app")]).expect("jit run");
        assert_eq!(jit_res, 42);
    }
}

#[test]
fn int128_full_ops_and_enum_struct_assoc() {
    let src = r#"
        struct Rgb { int r; int g; int b; }
        enum Palette : int (Rgb rgb) {
            RED = { { 10, 2, 1 } },
            CYAN = { { 0, 15, 20 } },
        }
        fn int main() {
            uint128 x = ((uint128)1 << 70) + (uint128)12345;
            uint128 q = x / ((uint128)1 << 66); // 16
            uint128 r = x % (uint128)1000;
            // 2^70 mod 1000 = (2^70 % 1000); 2^10 = 1024; 1024^7 mod 1000:
            // check simple exact div/mod + signed negative div/mod + shifts + float casts.
            uint128 big = ((uint128)1 << 80);
            uint128 shr_hi = big >> 76; // 16
            int128 neg = -((int128)1 << 70) - (int128)9;
            int128 neg_shr = neg >> 68; // -5 (arithmetic right shift rounds toward -inf)
            int128 sdiv = (-(int128)1000000000000000000 * (int128)100 - (int128)7) / (int128)1000000000000000000; // -100
            int128 smod = (-(int128)1000000000000000000 * (int128)100 - (int128)7) % (int128)1000000000000000000; // -7
            double d = (double)((int128)1 << 65);
            int128 back = (int128)d;
            int back_shift = (int)(back >> 64); // 2
            double nd = (double)(-((int128)42));
            int128 nback = (int128)nd; // -42
            Palette p = Palette.CYAN;
            Rgb col = p.rgb;
            int _unused = (int)r;
            // q(16) + shr_hi(16) + (neg_shr = -5) + (sdiv = -100) + (smod = -7) + back_shift(2) + (-nback = 42) + col.g(15) + col.b(20)
            // = 16 + 16 - 5 - 100 - 7 + 2 + 42 + 15 + 20 = -1 -> add 101 => 100
            return (int)q + (int)shr_hi + (int)neg_shr + (int)sdiv + (int)smod + back_shift - (int)nback + col.g + col.b + 101;
        }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn interfaces_and_dynamic_dispatch() {
    let src = r#"
        interface Shape {
            fn int area();
            fn int scaled(int k);
            fn int bonus() @optional;
        }

        struct Rect (Shape) {
            int w;
            int h;
        }

        fn int Rect.area(&self) => self.w * self.h;
        fn int Rect.scaled(&self, int k) => self.w * self.h * k;
        fn int Rect.bonus(&self) => 7;

        struct Square (Shape) {
            int side;
        }

        fn int Square.area(&self) => self.side * self.side;
        fn int Square.scaled(&self, int k) => self.side * self.side * k;

        fn int sum_areas(Shape[] shapes) {
            int total = 0;
            foreach (s : shapes) {
                total += s.area() + s.bonus();
            }
            return total;
        }

        fn int main() {
            Rect r = { 3, 4 };
            Square sq = { 5 };
            Shape s1 = &r;
            Shape s2 = &sq;
            Shape[2] arr = { s1, s2 };
            any a = s1;
            int same_type = (a.type == Rect::typeid) ? 1 : 0;
            // sum_areas: (12 + 7) + (25 + 0) = 44
            // s1.scaled(2) = 24, s2.scaled(1) = 25
            return sum_areas(&arr) + s1.scaled(2) + s2.scaled(1) + same_type;
        }
    "#;
    assert_eq!(run_all(src), 94);

    // Missing required interface method on declared impl must error.
    let bad_decl = r#"
        interface Greeter { fn int hi(); }
        struct Empty (Greeter) { int x; }
        fn int main() => 0;
    "#;
    let errs = compile_source(bad_decl).expect_err("missing method should fail");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("does not implement interface")),
        "unexpected errs: {errs:?}"
    );

    // Coercing non-implementing pointer to interface must also error.
    let bad_coerce = r#"
        interface Greeter { fn int hi(); }
        struct Other { int x; }
        fn int main() {
            Other o = { 1 };
            Greeter g = &o;
            return g.hi();
        }
    "#;
    let errs2 = compile_source(bad_coerce).expect_err("non-impl coercion should fail");
    assert!(
        errs2
            .iter()
            .any(|e| e.message.contains("does not implement interface")),
        "unexpected errs: {errs2:?}"
    );
}

#[test]
fn operator_overloading() {
    let src = r#"
        struct Vec2 {
            int x;
            int y;
        }

        fn Vec2 Vec2.add(self, Vec2 o) @operator(+) => { self.x + o.x, self.y + o.y };
        fn Vec2 Vec2.sub(self, Vec2 o) @operator(-) => { self.x - o.x, self.y - o.y };
        fn Vec2 Vec2.neg(self) @operator(-) => { -self.x, -self.y };
        fn Vec2 Vec2.scale(self, int k) @operator_s(*) => { self.x * k, self.y * k };
        fn bool Vec2.eq(self, Vec2 o) @operator(==) => self.x == o.x && self.y == o.y;
        fn void Vec2.add_eq(&self, Vec2 o) @operator(+=) {
            self.x += o.x;
            self.y += o.y;
        }

        struct IntBuf {
            int[4] data;
            usz count;
        }

        fn int IntBuf.get(&self, usz i) @operator([]) => self.data[i];
        fn void IntBuf.set(&self, usz i, int v) @operator([]=) { self.data[i] = v; }
        fn usz IntBuf.len_op(&self) @operator(len) => self.count;

        struct RefBuf {
            int[4] data;
        }

        fn int* RefBuf.get_ref(&self, usz i) @operator(&[]) => &self.data[i];

        fn int main() {
            Vec2 a = { 2, 3 };
            Vec2 b = { 5, 7 };
            Vec2 c = a + b;      // (7, 10)
            Vec2 d = c - a;      // (5, 7)
            Vec2 e = 3 * a;      // (6, 9) via @operator_s(*)
            Vec2 f = a * 2;      // (4, 6)
            Vec2 n = -a;         // (-2, -3)
            c += a;              // (9, 13)
            int eq_ok = (d == b && a != b) ? 10 : 0;

            IntBuf buf = { { 1, 2, 3, 4 }, 4 };
            buf[1] = 20;
            int bsum = buf[0] + buf[1] + (int)buf.len + (int)lengthof(buf); // 1 + 20 + 4 + 4 = 29

            RefBuf rb = { { 5, 6, 7, 8 } };
            rb[2] = 15;
            int rsum = rb[2]; // 15

            // (9 + 13) + (6 + 9) + (4 + 6) + (-2 + -3) + 10 + 29 + 15
            // = 22 + 15 + 10 - 5 + 10 + 29 + 15 = 96
            return c.x + c.y + e.x + e.y + f.x + f.y + n.x + n.y + eq_ok + bsum + rsum;
        }
    "#;
    assert_eq!(run_all(src), 96);
}

#[test]
fn visibility_private_and_local() {
    let mk = |name: &str, src: &str| SourceUnit {
        default_module: String::from(name),
        file_name: alloc::format!("{name}.c3"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(src).expect("parse"),
    };

    // Positive: @private visible across two files in the same module.
    let ok = compile_units(
        &[
            mk(
                "a",
                "module shared; fn int secret() @private => 40; fn int pub_fn() => secret() + 2;",
            ),
            mk("b", "module shared; fn int main() => secret() + 2;"),
        ],
        &CompileOptions::default(),
    )
    .expect("same-module @private should succeed");
    assert_eq!(crate::Vm::new(ok).run().expect("vm"), 42);

    // Negative: @private denied from another module.
    let err_priv = compile_units(
        &[
            mk("a", "module secret_mod; fn int hidden() @private => 1;"),
            mk(
                "b",
                "module caller; import secret_mod; fn int main() => secret_mod::hidden();",
            ),
        ],
        &CompileOptions::default(),
    )
    .expect_err("cross-module @private must fail");
    assert!(
        err_priv.iter().any(|e| e.message.contains("@private")),
        "unexpected errs: {err_priv:?}"
    );

    // Negative: @local denied across different source units even in the same module.
    let err_local = compile_units(
        &[
            mk("a", "module same; fn int file_only() @local => 1;"),
            mk("b", "module same; fn int main() => file_only();"),
        ],
        &CompileOptions::default(),
    )
    .expect_err("cross-unit @local must fail");
    assert!(
        err_local.iter().any(|e| e.message.contains("@local")),
        "unexpected errs: {err_local:?}"
    );
}

#[test]
fn macro_body_trailing_blocks_and_ct_params() {
    let src = r#"
        macro void @repeat(int n; @body(int idx)) {
            int factor = 999; // must not shadow caller's `factor`
            for (int i = 0; i < n; i++) {
                @body(i);
            }
            int _keep = factor;
        }

        macro void @twice(; @body) {
            @body();
            @body();
        }

        macro $Type @add_ct($Type, $k, #x) {
            return ($Type)(#x + $k);
        }

        struct Counter { int limit; }
        macro void Counter.@each(&self; @body(int v)) {
            for (int i = 1; i <= self.limit; i++) {
                @body(i);
            }
        }

        fn int main() {
            int factor = 2;
            int sum = 0;
            @repeat(5; int k) {
                sum += k * factor; // (0+1+2+3+4)*2 = 20
            }
            @twice() {
                sum += 7; // +14 -> 34
            }
            Counter c = { 4 };
            c.@each(; int v) {
                sum += v; // +1+2+3+4 = +10 -> 44
            }
            int base = 5;
            long lifted = @add_ct(long, 11, base); // 16
            return sum + (int)lifted; // 60
        }
    "#;
    assert_eq!(run_all(src), 60);
}

#[test]
fn typed_varargs_and_splat() {
    let src = r#"
        fn int sum_all(int base, int... nums) {
            int total = base;
            foreach (n : nums) {
                total += n;
            }
            return total;
        }

        fn int sum_any(any... items) {
            int total = 0;
            foreach (it : items) {
                if (it.type == int::typeid) {
                    total += *(int*)it.ptr;
                } else if (it.type == long::typeid) {
                    total += (int)(*(long*)it.ptr);
                }
            }
            return total;
        }

        fn int main() {
            int a = sum_all(5);              // 5
            int b = sum_all(5, 10, 20, 30);  // 65
            int[3] arr = { 2, 4, 6 };
            int[] sl = arr[0:2];             // length 2: { 2, 4 }
            int c = sum_all(1, ...sl);       // 1 + 2 + 4 = 7
            int d = sum_all(3, ...arr);      // 3 + 2 + 4 + 6 = 15
            int local_i = 11;
            long local_l = 9L;
            int e = sum_any(4, &local_i, local_l); // 4 + 11 + 9 = 24
            // 5 + 65 + 7 + 15 + 24 = 116
            return a + b + c + d + e;
        }
    "#;
    assert_eq!(run_all(src), 116);
}

#[test]
fn ct_for_foreach_switch_and_eval() {
    let src = r#"
        enum Mode : int {
            A = 2,
            B = 5,
            C = 8,
        }

        $switch (long::size):
            $case 4:
                const int WORD_TAG = 100;
            $case 8:
                const int WORD_TAG = 10;
            $default:
                const int WORD_TAG = 0;
        $endswitch

        fn int exported_helper() @export("my_ext_helper") => 1;

        fn int main() {
            $Typefrom("int") acc = 0;
            $for (var $i = 0; $i < 5; $i++):
                acc += $i * $i; // 0+1+4+9+16 = 30
            $endfor
            $foreach ($idx, $val : { 3, 5, 7 }):
                acc += $idx * $val; // 0 + 5 + 14 = 19 -> 49
            $endforeach
            $foreach ($m : Mode::values):
                acc += $m; // + 2 + 5 + 8 = +15 -> 64
            $endforeach
            $switch (int::typeid):
                $case double::typeid:
                    acc += 1000;
                $case int::typeid:
                    acc += WORD_TAG; // +10 -> 74
            $endswitch
            $switch:
                $case int::size == 2:
                    acc += 500;
                $case int::size == 4:
                    acc += 6; // +6 -> 80
            $endswitch
            int via_eval = $eval("acc"); // 80
            String ename = $reflect(exported_helper).cname;
            int ext_ok = (ename.len == 13) ? 2 : 0; // "my_ext_helper"
            return via_eval + ext_ok; // 82
        }
    "#;
    assert_eq!(run_all(src), 82);
}

#[test]
fn vector_shift_assignments_take_runtime_lane_counts() {
    let src = r#"
        fn int main() {
            int[<2>] z = { 1, 2 };
            int x = 1;
            z <<= { x, 2 };
            z >>= { 0, x };
            z <<= 1;
            return z.x * 10 + z.y;
        }
    "#;
    assert_eq!(run_all(src), 48);
    let errors = analyze(&src.replace("{ x, 2 }", "{ x, 2, 3 }")).unwrap_err();
    assert!(errors.iter().any(|e| {
        e.message
            .contains("Too many (3) elements in initializer, expected 2.")
    }));
}

#[test]
fn simd_vectors_broadcast_and_swizzles() {
    let src = r#"
        fn int main() {
            int[<4>] a = { 1, 2, 3, 4 };
            int[<4>] b = { 10, 20, 30, 40 };
            int[<4>] c = a + b;         // { 11, 22, 33, 44 }
            int[<4>] d = b - a * 2;     // { 8, 16, 24, 32 }
            int[<4>] s = 5;             // broadcast { 5, 5, 5, 5 }
            int[<4>] shifted = (s << 1) + 1; // { 11, 11, 11, 11 }
            int[<4>] neg = -a;          // { -1, -2, -3, -4 }

            int eq_ok = (c == { 11, 22, 33, 44 } && c != d) ? 10 : 0;

            // Swizzle reads & self-aliasing reversal
            int[<4>] rev = a.wzyx;      // { 4, 3, 2, 1 }
            rev = rev.yxwz;             // { 3, 4, 1, 2 }
            int[<2>] xy = rev.rg;       // { 3, 4 }

            // Swizzle writes & compound writes
            rev.x = 7;                  // { 7, 4, 1, 2 }
            rev.yz = { 8, 9 };          // { 7, 8, 9, 2 }
            rev.zw += { 1, 3 };         // { 7, 8, 10, 5 }

            // Float vector + broadcast + cast to int[<4>]
            float[<4>] fv = { 1.5f, 2.5f, 3.5f, 4.5f };
            fv = fv * 2.0f + 1.0f;      // { 4.0, 6.0, 8.0, 10.0 }
            int[<4>] fi = (int[<4>])fv; // { 4, 6, 8, 10 }

            // Sum selected lanes:
            // d.w(32) + shifted.x(11) + neg.x(-1) + eq_ok(10) + xy.x(3) + xy.y(4)
            // + rev.x(7) + rev.y(8) + rev.z(10) + rev.w(5) + fi.x(4) + fi.w(10)
            // = 32 + 11 - 1 + 10 + 3 + 4 + 7 + 8 + 10 + 5 + 4 + 10 = 103
            return d.w + shifted.x + neg.x + eq_ok + xy.x + xy.y
                + rev.x + rev.y + rev.z + rev.w + fi.x + fi.w;
        }
    "#;
    assert_eq!(run_all(src), 103);

    // Duplicate lane on LHS of swizzle assignment must fail.
    let bad = r#"
        fn int main() {
            int[<4>] v = { 1, 2, 3, 4 };
            v.xx = { 5, 6 };
            return v.x;
        }
    "#;
    let errs = compile_source(bad).expect_err("duplicate swizzle lane must error");
    assert!(
        errs.iter().any(|e| e.message.contains("duplicate lane")),
        "unexpected errs: {errs:?}"
    );
}

#[test]
#[cfg(all(feature = "std", feature = "inline-asm"))]
fn inline_asm_executes_on_the_host() {
    let asm_src = if cfg!(target_arch = "aarch64") {
        r#"
            fn int main() {
                int a = 19;
                int b = 23;
                int out = 0;
                asm("nop");
                asm { nop; }
                asm("add %w0, %w1, %w2" : "=r"(out) : "r"(a), "r"(b));
                return out;
            }
        "#
    } else {
        r#"
            fn int main() {
                int a = 19;
                int b = 23;
                int out = 0;
                asm("nop");
                asm { nop; }
                asm("addl %2, %0" : "=r"(out) : "0"(a), "r"(b));
                return out;
            }
        "#
    };
    let prog = compile_source(asm_src).expect("compile inline asm");
    let rc = crate::jit_run(&prog, &[String::from("asm_test")]).expect("jit run");
    assert_eq!(rc, 42);
}

#[test]
fn test_runner_executes_passing_and_failing_suites() {
    let pass_suite = r#"
        faultdef BOOM;
        fn void test_plain() @test {
            assert(2 + 2 == 4);
        }
        fn void? test_ok_opt() @test {
            assert(3 * 7 == 21);
        }
    "#;
    let opts = CompileOptions::default().with_test_mode(true);
    let pprog = compile_source_with_options(pass_suite, &opts).expect("compile pass suite");
    assert_eq!(crate::Vm::new(pprog.clone()).run().expect("vm"), 0);
    #[cfg(feature = "std")]
    assert_eq!(
        crate::jit_run(&pprog, &[String::from("t")]).expect("jit"),
        0
    );

    let fail_suite = r#"
        faultdef BOOM;
        fn void? test_fail_opt() @test {
            return BOOM?;
        }
    "#;
    let fprog = compile_source_with_options(fail_suite, &opts).expect("compile fail suite");
    assert_eq!(crate::Vm::new(fprog.clone()).run().expect("vm"), 1);
    #[cfg(feature = "std")]
    assert_eq!(
        crate::jit_run(&fprog, &[String::from("t")]).expect("jit"),
        1
    );
}

#[test]
fn stdlib_dstring_and_hashmap() {
    let src = r#"
        import std::core::dstring;
        import std::collections::map;

        fn int main() {
            DString ds;
            ds.init(16);
            defer ds.free();
            ds.append_str("hello");
            ds.append_char(' ');
            ds.append_cstr("world!");
            // "hello world!" len = 12, ds[0] = 'h' (104), ds[6] = 'w' (119)
            int ds_ok = (ds.len == 12 && ds[0] == 'h' && ds[6] == 'w') ? 10 : 0;

            HashMap{int, int} m;
            m.init(8);
            defer m.free();
            for (int i = 0; i < 30; i++) {
                m.set(i * 3, i * 10);
            }
            m.set(6, 999); // overwrite key 6
            bool had_9 = m.has_key(9);
            bool removed_9 = m.remove(9);
            bool still_9 = m.has_key(9);
            int v6 = m.get(6) ?? -1;      // 999
            int v9 = m.get(9) ?? 7;       // 7 (removed -> NOT_FOUND?)
            int v30 = m.get(30) ?? -1;    // 100
            int map_ok = (had_9 && removed_9 && !still_9 && m.len == 29 && v6 == 999 && v9 == 7 && v30 == 100) ? 32 : 0;
            return ds_ok + map_ok; // 42
        }
    "#;
    assert_eq!(run_all(src), 42);
}

#[test]
fn diagnostics_report_line_and_column() {
    let bad = "fn int main() {\n    int x = ;\n}\n";
    let errs = compile_source(bad).expect_err("must fail");
    let map = LineMap::new(bad);
    let rendered = errs[0].to_diagnostic("bad.c3", bad, &map).to_string();
    assert!(rendered.contains("bad.c3:2:"), "got:\n{rendered}");
    assert!(rendered.contains("error:"), "got:\n{rendered}");
}

#[test]
fn static_locals_block_defer_assignment_order_strings_nextcase_and_unary_promotion() {
    let src = r#"
        import std::core::dstring;

        int init_order = 0;
        int init_calls = 0;

        fn int seed_global() {
            int z = 0;
            return (z ?: 7) * 3;
        }
        int rt_global = 0;

        fn void seed_rt_global() @init(5) {
            rt_global = seed_global();
        }
        fn void early_init() @init(10) {
            init_order = init_order * 10 + 1;
        }
        fn void late_init() @init(20) {
            init_order = init_order * 10 + 2;
        }

        fn int next_counter() {
            static int count = 10;
            count++;
            return count;
        }

        fn int once_runtime(int x) {
            init_calls++;
            return x * 5;
        }

        fn int static_rt(int x) {
            static bool inited = false;
            static int cached = 0;
            if (!inited) {
                inited = true;
                cached = once_runtime(x);
            }
            static int bonus = 3;
            bonus += 2;
            return cached + bonus;
        }

        int defer_log = 0;
        macro int @with_defer(int x) {
            int out = x + 1;
            defer defer_log += 10;
            return out;
        }

        int side_effects = 0;
        fn int bump_idx() {
            side_effects++;
            return 1;
        }

        int vec_fetches = 0;
        int[<4>] g_vec = { 1, 2, 3, 4 };
        fn int[<4>]* get_vec() {
            vec_fetches++;
            return &g_vec;
        }

        fn int state_machine(int start) {
            int acc = 0;
            switch (start) {
                case 1:
                    acc += 10;
                    nextcase 3;
                case 2:
                    acc += 100;
                case 3:
                    acc += 5;
                    int dyn = 4;
                    nextcase dyn;
                case 4:
                    acc += 7;
                default:
                    acc += 1000;
            }
            return acc;
        }

        fn int match_str(String s) {
            switch (s) {
                case "alpha":
                    return 1;
                case "beta":
                    nextcase "gamma";
                case "gamma":
                    return 3;
                default:
                    return 99;
            }
        }

        fn int main() {
            // 1. Runtime global init (with Elvis temp local) + @init priority
            if (rt_global != 21) return 1;
            if (init_order != 12) return 2;

            // 2. static & tlocal local variables (const + once-only runtime init)
            if (next_counter() != 11) return 3;
            if (next_counter() != 12) return 4;
            if (static_rt(4) != 25) return 5; // cached=20, tl=5
            if (static_rt(99) != 27) return 6; // cached still 20, tl=7
            if (init_calls != 1) return 7;

            // 3. defer inside BlockExpr (macro + {| ... |})
            int v = @with_defer(5);
            if (v != 6 || defer_log != 10) return 8;
            int w = {|
                int r = 42;
                defer defer_log += 1;
                r;
            |};
            if (w != 42 || defer_log != 11) return 9;

            // 4. Compound assignment LHS evaluated once (array + swizzle)
            int[3] arr = { 10, 20, 30 };
            arr[bump_idx()] += 5;
            if (arr[1] != 25 || side_effects != 1) return 10;
            get_vec().xy += { 10, 20 };
            if (g_vec[0] != 11 || g_vec[1] != 22 || vec_fetches != 1) return 11;

            // 5. String/slice/array value equality & String switch + nextcase
            DString ds;
            ds.init();
            ds.append_str("be");
            ds.append_str("ta");
            String runtime_beta = ds.str_view();
            if (!(runtime_beta == "beta")) return 12;
            if (runtime_beta != "beta") return 13;
            if (runtime_beta == "betX") return 14;
            if (match_str(runtime_beta) != 3) return 15;
            if (match_str("alpha") != 1) return 16;
            if (match_str("other") != 99) return 17;
            int[3] a1 = { 1, 2, 3 };
            int[3] a2 = { 1, 2, 3 };
            int[3] a3 = { 1, 2, 4 };
            if (!(a1 == a2) || a1 == a3) return 18;
            ds.free();

            // 6. nextcase constant & dynamic expression
            if (state_machine(1) != 22) return 19;

            // 7. Unary ~ and - promotion/narrowing on narrow integer types
            char zc = 0;
            char not_zc = ~zc;
            if ((~zc) >> 4 != -1) return 20;
            if (not_zc != 255) return 21;
            if ((not_zc >> 4) != 15) return 23;
            uint u1 = 1;
            if ((ulong)(-u1) != 0xffffffffUL) return 22;

            return 0;
        }
    "#;
    let prog = compile_source(src).expect("compile");
    assert!(
        prog.init_funcs.len() >= 3,
        "expected global init + 2 @init constructors in Program::init_funcs"
    );
    assert_eq!(run_all(src), 0);

    // Also verify `tlocal` local variables persist in TLS (VM / native images).
    let tls_src = r#"
        fn int bump_tl() {
            tlocal int acc = 10;
            acc += 5;
            return acc;
        }
        fn int main() {
            if (bump_tl() != 15) return 1;
            if (bump_tl() != 20) return 2;
            return 0;
        }
    "#;
    assert_eq!(run_vm(tls_src), 0);
}

#[test]
fn types_optionals_operators_inline_methods_and_errors() {
    let src = r#"
        faultdef BAD_VAL, BOOM;

        fn int? maybe_val(int x) {
            if (x < 0) return BAD_VAL?;
            return x;
        }
        fn int add2(int a, int b) => a + b;

        fn int? lifted_ops(int x, int y) {
            int? a = maybe_val(x);
            int? b = maybe_val(y);
            int? neg = -a;
            int? sum = a + b + 10;
            int? called = add2(a, b);
            return neg! + sum! + called!;
        }

        fn int? flow_narrow(int x) {
            int? a = maybe_val(x);
            if (catch err = a) {
                return err?;
            }
            // `a` is flow-narrowed to `int` here
            int direct = a + 5;
            int? b = maybe_val(x + 1);
            int branch_v = 0;
            if (try b) {
                branch_v = b * 2;
            }
            int else_v = 0;
            int? c = maybe_val(x + 2);
            if (catch c) {
                else_v = -1;
            } else {
                else_v = c;
            }
            return direct + branch_v + else_v;
        }

        struct Vec2 { int x; int y; }
        fn Vec2 Vec2.mul_scalar(self, int s) @operator_s(*) => { self.x * s, self.y * s };
        fn int Vec2.dot(self, Vec2 o) @operator(*) => self.x * o.x + self.y * o.y;
        fn void Vec2.mul_assign_scalar(&self, int s) @operator(*=) {
            self.x *= s;
            self.y *= s;
        }
        fn void Vec2.mul_assign_vec(&self, Vec2 o) @operator(*=) {
            self.x *= o.x;
            self.y *= o.y;
        }

        interface Describable {
            fn int score();
        }
        struct Base { int val; }
        fn int Base.score(&self) => self.val * 3;
        fn int read_base(Base* b) => b.val;

        struct Derived (Describable) {
            int tag;
            inline Base base;
        }

        typedef InlineInt = inline int;
        typedef Meter = int;

        fn int main() {
            // 1. Optional expression lifting
            if ((lifted_ops(4, 5) ?? -999) != (-4 + 19 + 9)) return 1;
            if ((lifted_ops(-1, 5) ?? -999) != -999) return 2;

            // 2. Flow-sensitive narrowing
            if ((flow_narrow(3) ?? -1) != (8 + 8 + 5)) return 3;
            if ((flow_narrow(-5) ?? -77) != -77) return 4;

            // 3. Multi-overload @operator on same type
            Vec2 v1 = { 2, 3 };
            Vec2 v2 = { 4, 5 };
            Vec2 scaled = v1 * 3;
            Vec2 sym = 2 * v1;
            int dp = v1 * v2;
            if (scaled.x != 6 || scaled.y != 9) return 5;
            if (sym.x != 4 || sym.y != 6) return 6;
            if (dp != 23) return 7;
            v1 *= 2;
            if (v1.x != 4 || v1.y != 6) return 8;
            v1 *= v2;
            if (v1.x != 16 || v1.y != 30) return 9;

            // 4. Inline method inheritance, non-zero offset upcast, and interface dispatch
            Derived d = { .tag = 99, .base = { .val = 7 } };
            if (d.score() != 21) return 10;
            if (read_base(&d) != 7) return 11;
            Describable desc = &d;
            if (desc.score() != 21) return 12;

            // 5. Inline distinct vs strict distinct
            InlineInt ii = 12;
            int plain = ii;
            Meter m = (Meter)5;
            if (plain != 12 || (int)m != 5) return 13;

            // 6. Labeled `if` and nested loop break
            int acc = 0;
            OUTER: if (plain > 0) {
                acc += 10;
                if (plain == 12) break OUTER;
                acc += 100;
            }
            if (acc != 10) return 14;
            int loop_hits = 0;
            for (int i = 0; i < 5; i++) {
                SKIP: if (i == 2) {
                    break; // unlabeled break exits the loop, not SKIP
                }
                loop_hits++;
            }
            if (loop_hits != 2) return 15;

            return 0;
        }
    "#;
    assert_eq!(run_all(src), 0);

    // Negative diagnostics checks:
    let bad_cases = [
        // Distinct non-inline cannot convert implicitly to int
        "typedef Meter = int; fn int main() { Meter m = (Meter)5; int x = m; return x; }",
        // int cannot implicitly convert to distinct or inline distinct
        "typedef InlineInt = inline int; fn int main() { int x = 5; InlineInt m = x; return (int)m; }",
        // Float to int narrowing requires cast
        "fn int main() { double d = 1.5; int x = d; return x; }",
        // Unrelated pointer conversion
        "fn int main() { int a = 1; int* p = &a; float* q = p; return q != null ? 1 : 0; }",
        // Incompatible struct assignment
        "struct FooA { int x; } struct FooB { int x; } fn int main() { FooA a = { 1 }; FooB b = a; return b.x; }",
        // Optional cannot be assigned directly to non-optional
        "fn int? f() => 1; fn int main() { int x = f(); return x; }",
    ];
    for case in bad_cases {
        let errs =
            compile_source(case).expect_err(&alloc::format!("expected type error for: {case}"));
        assert!(
            errs.iter().any(|e| e.message.contains("cannot implicitly")),
            "unexpected error for `{case}`: {errs:?}"
        );
    }

    // Method @private visibility across modules + multi-file error file tracking
    let u_lib = SourceUnit {
        default_module: String::from("mylib"),
        file_name: String::from("mylib.c3"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(
            "module mylib; struct Boxed { int v; } fn int Boxed.secret(&self) @private => self.v;",
        )
        .expect("parse"),
    };
    let u_app = SourceUnit {
        default_module: String::from("app"),
        file_name: String::from("app.c3"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(
            "module app; import mylib; fn int main() { Boxed s = { 1 }; return s.secret(); }",
        )
        .expect("parse"),
    };
    let errs = compile_units(&[u_lib, u_app], &CompileOptions::default())
        .expect_err("expected @private method error");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("@private") && e.file.as_deref() == Some("app.c3")),
        "expected @private error attributed to app.c3, got: {errs:?}"
    );
}

/// `$$syscall` makes the call through the C library's variadic `syscall`
/// with every argument, as c3c's C backend does, and a Windows target,
/// whose C library has no `syscall`, refuses it.
#[test]
fn syscall_builtin_calls_the_c_library_syscall() {
    use crate::badc_codegen::target::Target;
    let src = "fn int main() => (int)$$syscall(39, 1, 2);";
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).expect("compiles");
        let bound =
            (prog.dylibs.iter()).any(|d| d.bindings.iter().any(|b| b.local_name == "syscall"));
        assert!(bound, "{target:?}");
    }
    let opts = CompileOptions::default()
        .with_target(Target::WindowsX64)
        .with_stdlib(false);
    assert!(compile_source_with_options(src, &opts).is_err());
    // On a POSIX host the call returns what the system call returns; the
    // interpreter has no `syscall`, so the program runs under the JIT.
    #[cfg(all(unix, feature = "std"))]
    {
        let getpid = if cfg!(target_os = "macos") {
            20
        } else if cfg!(target_arch = "x86_64") {
            39
        } else {
            172
        };
        // getrandom(buf, 16, 0) returns 16; macOS's getentropy(buf, 16), 0.
        let (random, filled) = if cfg!(target_os = "macos") {
            (500, 0)
        } else if cfg!(target_arch = "x86_64") {
            (318, 16)
        } else {
            (278, 16)
        };
        let src = alloc::format!(
            "extern fn int getpid();\n\
             fn int main()\n\
             {{\n\
                 if ($$syscall({getpid}) != (uptr)getpid()) return 1;\n\
                 ulong[2] buf;\n\
                 if ($$syscall({random}, (uptr)&buf, 16, 0) != {filled}) return 2;\n\
                 return buf[0] | buf[1] ? 100 : 3;\n\
             }}"
        );
        let prog = compile_source(&src).expect("compiles");
        let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
        let got = crate::jit_run_with_options(
            &prog,
            &[String::from("test")],
            crate::NativeOptions::new(),
            &mut ignore_diag,
        )
        .expect("JIT run");
        assert_eq!(got, 100);
    }
}

/// `$$sysclock` reads the processor's counter on every target, as c3c does,
/// with no library call: the interpreter's counter and, under the JIT, the
/// host processor's are nonzero and do not decrease.
#[test]
fn sysclock_reads_the_processors_counter() {
    use crate::badc_codegen::target::Target;
    let src = "fn int main() {\n\
                   ulong t1 = $$sysclock();\n\
                   int x;\n\
                   for (int i = 0; i < 10000; i++) x += i;\n\
                   ulong t2 = $$sysclock();\n\
                   if (t1 == 0) return 1;\n\
                   return t2 >= t1 ? 100 : 2;\n\
               }";
    for target in Target::ALL {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).expect("compiles");
        let bound: Vec<&str> = (prog.dylibs.iter())
            .flat_map(|d| d.bindings.iter().map(|b| b.local_name.as_str()))
            .collect();
        assert!(bound.is_empty(), "{target:?}: {bound:?}");
        let got = crate::Vm::new(prog).run().expect("runs");
        assert_eq!(got, 100, "{target:?}");
    }
    #[cfg(feature = "std")]
    for opts in [
        crate::NativeOptions::new(),
        #[cfg(feature = "optimizer")]
        crate::NativeOptions::new().with_optimize(),
    ] {
        let prog = compile_source(src).expect("compiles");
        let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
        let got =
            crate::jit_run_with_options(&prog, &[String::from("test")], opts, &mut ignore_diag)
                .expect("JIT run");
        assert_eq!(got, 100);
    }
}

/// The GNU C library exports no `atexit`, which its libc_nonshared.a
/// defines over `__cxa_atexit`: a Linux program takes it from the runtime
/// badc links, not as an import from libc.so.6, while macOS and Windows
/// import it from their C library.
#[test]
fn atexit_is_a_c_library_import_except_on_linux() {
    use crate::badc_codegen::target::Target;
    let src = "extern fn int atexit(void* func);\nfn void bye() {}\n\
               fn int main() { return atexit((void*)&bye); }";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
    ] {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).expect("compiles");
        let imported =
            (prog.dylibs.iter()).any(|d| d.bindings.iter().any(|b| b.local_name == "atexit"));
        let linux = matches!(target, Target::LinuxX64 | Target::LinuxAarch64);
        assert_eq!(imported, !linux, "{target:?}");
    }
}

/// An `extern` function binds as the target's headers bind its name, and a name
/// they bind to no library, `labs` on Linux and `fflush` on Windows, is an
/// external function the link takes from badc's C library.
#[test]
fn an_extern_function_binds_as_the_headers_bind_it() {
    use crate::badc_codegen::target::Target;
    let names = ["fflush", "labs", "pow", "strdup"];
    let src = "extern fn int fflush(void* f);\nextern fn long labs(long x);\n\
               extern fn double pow(double x, double y);\nextern fn char* strdup(char* s);\n\
               fn int main() { fflush(null); strdup(\"a\"); return (int)labs(-1) + (int)pow(2, 2); }";
    for target in Target::ALL {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).expect("compiles");
        for name in names {
            let bound = (prog.dylibs.iter())
                .flat_map(|d| d.bindings.iter().map(move |b| (d, b)))
                .find(|(_, b)| b.local_name == name)
                .map(|(d, b)| (d.path.as_str(), b.real_symbol.as_str()));
            let export = target.c_library_binding(name);
            assert_eq!(
                bound,
                export.map(|e| (e.path, e.symbol)),
                "{target:?} {name}"
            );
            let external = (prog.extern_function_imports.iter()).any(|(_, n)| n == name);
            assert_eq!(external, export.is_none(), "{target:?} {name}");
        }
    }
}

/// A `const` local holds the value its initializer has at compile time,
/// where signed division wraps: `long::min / -1` is `long::min`, and no
/// division is left to trap at run time on x86-64.
#[test]
fn const_locals_take_their_compile_time_value() {
    let src = r#"
    fn int main() {
        const int V = int::min / -1;
        const long L = long::min / -1;
        const long M = long::min % -1;
        if (V != int::min || V > 0) return 1;
        if (L != long::min || L > 0) return 2;
        if (M != 0) return 3;
        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

/// A call's integer result narrower than 64 bits is extended before use:
/// the return register's bits past the result's width are unspecified, and
/// an x86-64 callee that loads an `int` leaves them zero.
#[test]
fn narrow_call_results_are_extended() {
    let src = r#"
    bitstruct Bits : uint { int a : 0..7; }
    fn int neg3() { int x = -3; return x; }
    fn char hi() { char c = 200; return c; }
    fn int main() {
        Bits bits;
        if ((bits.a = neg3()) != -3) return 1;
        long w = (bits.a = neg3());
        if (w != -3) return 2;
        if (neg3() != -3) return 3;
        long v = neg3();
        if (v != -3) return 4;
        ulong u = hi();
        if (u != 200) return 5;
        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

/// `$$get_rounding_mode` and `$$set_rounding_mode` pass the C library's
/// fegetround and fesetround the FE_* values the bundled <fenv.h> defines
/// for the target.
#[cfg(feature = "headers")]
#[test]
fn rounding_modes_are_the_bundled_fenv_values() {
    use crate::badc_codegen::target::Target;
    let src = "#include <fenv.h>\nFE_TOWARDZERO FE_TONEAREST FE_UPWARD FE_DOWNWARD\n";
    for target in [
        Target::MacOSAarch64,
        Target::LinuxAarch64,
        Target::LinuxX64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let text = crate::Compiler::preprocess(src.into(), target, Default::default())
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let line = text
            .lines()
            .rfind(|l| l.contains("0x"))
            .expect("the values");
        let values: Vec<i64> = line
            .split_whitespace()
            .map(|v| i64::from_str_radix(v.trim_start_matches("0x"), 16).expect(v))
            .collect();
        let (zero, near, up, down) = crate::c3::irgen::fe_rounding_modes(target);
        assert_eq!(values, [zero, near, up, down], "{target:?}");
    }
}

#[test]
#[cfg(all(
    feature = "native-emit",
    feature = "optimizer",
    feature = "target-aarch64",
    feature = "target-x86_64"
))]
fn cross_target_relocatable_emit_all_five_targets() {
    let src = r#"
        struct Point { int x; int y; }
        fn int Point.norm2(&self) => self.x * self.x + self.y * self.y;
        fn int main() {
            Point p = { 3, 4 };
            return p.norm2();
        }
    "#;
    let targets = [
        crate::Target::MacOSAarch64,
        crate::Target::LinuxX64,
        crate::Target::LinuxAarch64,
        crate::Target::WindowsX64,
        crate::Target::WindowsAarch64,
    ];
    for target in targets {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile");
        let mut emit_opts = crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa();
        emit_opts.output_kind = crate::OutputKind::Relocatable;
        let bytes = crate::emit_native_with_options(&prog, target, emit_opts)
            .unwrap_or_else(|e| panic!("emit failed for {}: {e}", target.id_str()));
        assert!(
            bytes.starts_with(b"\x7fELF"),
            "expected ELF64 ET_REL for {}",
            target.id_str()
        );
    }
}

/// `@nostrip` keeps a private function and global nothing references in the
/// unit's object; a private function without it is dropped.
#[test]
#[cfg(all(feature = "native-emit", feature = "target-x86_64"))]
fn nostrip_keeps_an_unreferenced_private_definition() {
    let src = r#"
        module nsk;
        fn int keep_me() @private @nostrip { return 7; }
        int kept_global @private @nostrip = 5;
        fn int not_kept() @private { return 1; }
        fn int answer() { return 42; }
    "#;
    let target = crate::Target::LinuxX64;
    let opts = CompileOptions::default().with_target(target);
    let prog = compile_source_with_options(src, &opts).expect("compile");
    let mut emit_opts = crate::NativeOptions::new();
    emit_opts.output_kind = crate::OutputKind::Relocatable;
    let bytes = crate::emit_native_with_options(&prog, target, emit_opts).expect("emit");
    let has = |name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
    assert!(has("__c3_nsk_keep_me\0") && has("__c3_nsk_kept_global\0"));
    assert!(has("__c3_nsk_answer\0") && !has("__c3_nsk_not_kept\0"));
}

#[test]
fn ct_ops_variadic_macros_contracts_bitstructs_stdlib_and_dwarf() {
    let src = r#"
        import std::io;
        import std::collections::map;

        struct Pair {
            int a;
            int b;
        }

        enum Kind : short {
            ALPHA = 1,
            BETA = 4,
        }

        typedef Meter = int;

        bitstruct Wide128 : char[16] {
            char low_byte : 0..7;
            ushort cross_word : 60..75;
            int signed_hi : 100..111;
            uint top_bits : 112..127;
        }

        bitstruct Net32 : uint @bigendian {
            ushort lo : 0..15;
            ushort hi : 16..31;
        }

        bitstruct NetCross : ushort @bigendian {
            char mid : 4..11;
        }

        macro int @sum_va(...) {
            int acc = 0;
            $for (var $i = 0; $i < $vaarg.len; $i++):
                acc += $vaarg[$i];
            $endfor
            return acc;
        }

        fn int add3(int a, int b, int c) => a * 100 + b * 10 + c;

        macro int @fwd_add3(...) => add3(...$vaarg);

        macro int @outer_fwd(...) => @fwd_add3(...$vaarg);

        macro int @mid_pair(...) {
            int[*] arr = { ...$vaarg[1..3] };
            return arr[0] + arr[1];
        }

        <*
         @require x > 0 : "x must be positive"
         @ensure return >= x * 2 : "result must be at least 2*x"
        *>
        fn int guarded_double(int x) {
            return x * 2 + 1;
        }

        faultdef BAD_ARG;

        <*
         @require x >= 0
         @ensure return > 0
        *>
        fn int? maybe_inc(int x) {
            if (x == 0) return BAD_ARG?;
            return x + 1;
        }

        fn int main() {
            // 1. +++ / +++=, ???, &&&, |||, $feature, $Typefrom, $embed
            var $s = "ab";
            $s +++= "cd";
            String joined = "he" +++ "llo";
            if (joined != "hello") return 1;
            if ($s != "abcd") return 2;

            int ct_sel = (1 == 1) ??? 11 : UNDEFINED_SYMBOL_NOT_CHECKED;
            if (ct_sel != 11) return 3;
            bool ct_and = $defined(UNDEFINED_SYMBOL_NOT_CHECKED) &&& UNDEFINED_SYMBOL_NOT_CHECKED > 0;
            bool ct_or = $feature(MY_ENABLED_FEAT) ||| UNDEFINED_SYMBOL_NOT_CHECKED > 0;
            if (ct_and || !ct_or || $feature(MY_DISABLED_FEAT)) return 4;

            $Typefrom(Pair::typeid) tp = { 7, 8 };
            if (tp.a + tp.b != 15) return 5;

            char[3] emb = $embed("asset.bin");
            if (emb[0] != 'C' || emb[1] != '3' || emb[2] != '!') return 6;

            // 2. Variadic macros ($vaarg.len, $vaarg, ...$vaarg, nested, slice)
            int x = 2;
            int y = 5;
            if (@sum_va(x, y, 10, 3) != 20) return 7;
            if (@outer_fwd(1, 2, 3) != 123) return 8;
            if (@mid_pair(99, 14, 26, 77) != 40) return 9;

            // 3. Contracts (@require / @ensure)
            if (guarded_double(4) != 9) return 10;
            int? m0 = maybe_inc(0);
            if (!catch(m0)) return 11;
            int? m5 = maybe_inc(5);
            if ((m5 ?? -1) != 6) return 12;

            // 4. Wide (char[16]) and @bigendian bitstructs
            Wide128 w;
            w.low_byte = 0x5a;
            w.cross_word = 0xbeef;
            w.signed_hi = -123;
            w.top_bits = 0xcafe;
            if (w.low_byte != 0x5a || w.cross_word != 0xbeef
                || w.signed_hi != -123 || w.top_bits != 0xcafe) {
                return 13;
            }

            Net32 net;
            net.lo = 0xabcd;
            net.hi = 0x789a;
            char* raw = (char*)&net;
            if (raw[0] != 0x78 || raw[1] != 0x9a || raw[2] != 0xab || raw[3] != 0xcd) {
                return 14;
            }
            if (net.lo != 0xabcd || net.hi != 0x789a) return 15;

            NetCross nc;
            nc.mid = 0xe5;
            if (nc.mid != 0xe5) return 16;

            // 5. HashMap with String keys (distinct buffers) and struct keys
            HashMap{String, int} smap;
            smap.init();
            defer smap.free();
            smap.set("alpha", 10);
            smap.set("beta", 20);
            char[5] buf = { 'a', 'l', 'p', 'h', 'a' };
            String dyn_key = (String)buf[0:5];
            if ((smap.get(dyn_key) ?? -1) != 10) return 17;
            if ((smap.get("beta") ?? -1) != 20) return 18;
            if (smap.has_key("gamma")) return 19;

            HashMap{Pair, int} pmap;
            pmap.init();
            defer pmap.free();
            Pair k1 = { 3, 4 };
            Pair k2 = { 5, 6 };
            pmap.set(k1, 34);
            pmap.set(k2, 56);
            Pair k1_copy = { 3, 4 };
            if ((pmap.get(k1_copy) ?? -1) != 34) return 20;

            // 6. Real std::io::printfn (direct call with String)
            io::printfn("ok=%s n=%d", joined, 42);

            Kind kind = BETA;
            Meter m = (Meter)kind;
            return 80 + (int)m;
        }
    "#;
    let opts = CompileOptions::default()
        .with_feature("MY_ENABLED_FEAT")
        .with_embedded_file("asset.bin", b"C3!".to_vec());
    let prog = compile_source_with_options(src, &opts).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.to_diagnostic("<ct_ops>", src, &map).to_string())
            .collect();
        panic!("compile failed:\n{}", msg.join("\n"));
    });

    // Verify DWARF metadata tables are populated.
    assert!(
        prog.structs
            .iter()
            .any(|s| s.name == "main::Pair" && s.fields.len() == 2),
        "expected main::Pair in Program::structs, got: {:?}",
        prog.structs.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert!(
        prog.enums
            .iter()
            .any(|e| e.name == "main::Kind" && e.constants.len() == 2),
        "expected main::Kind in Program::enums"
    );
    assert!(
        prog.typedefs.iter().any(|t| t.name == "main::Meter"),
        "expected main::Meter in Program::typedefs"
    );
    assert!(
        prog.variables
            .iter()
            .any(|v| v.name == "joined" && !v.is_parameter),
        "expected local `joined` in Program::variables"
    );
    assert!(
        prog.variables
            .iter()
            .any(|v| v.name == "x" && v.is_parameter),
        "expected parameter `x` in Program::variables"
    );

    let vm_res = crate::Vm::new(prog.clone())
        .run()
        .unwrap_or_else(|e| panic!("VM run failed: {e}"));
    assert_eq!(vm_res, 84);
    #[cfg(feature = "std")]
    {
        let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
        let jit_o0 = crate::jit_run_with_options(
            &prog,
            &[String::from("test")],
            crate::NativeOptions::new().with_verify_ssa(),
            &mut ignore_diag,
        )
        .unwrap_or_else(|e| panic!("JIT -O0 run failed: {e}"));
        assert_eq!(jit_o0, 84);
        #[cfg(feature = "optimizer")]
        {
            let jit_opt = crate::jit_run_with_options(
                &prog,
                &[String::from("test")],
                crate::NativeOptions::new()
                    .with_optimize()
                    .with_verify_ssa(),
                &mut ignore_diag,
            )
            .unwrap_or_else(|e| panic!("JIT -O run failed: {e}"));
            assert_eq!(jit_opt, 84);
        }
    }

    // Negative contract checks: constant @require violation rejected at compile time;
    // dynamic @require and @ensure failures trap at runtime.
    let bad_req_ct = r#"
        <* @require x > 0 *>
        fn int f(int x) => x;
        fn int main() => f(-1);
    "#;
    assert!(
        compile_source(bad_req_ct).is_err(),
        "constant @require violation must fail at compile time"
    );
    let bad_req = r#"
        <* @require x > 0 *>
        fn int f(int x) => x;
        fn int neg() => -1;
        fn int main() => f(neg());
    "#;
    let p_req = compile_source(bad_req).expect("compile bad_req");
    assert!(
        crate::Vm::new(p_req).run().is_err(),
        "@require violation should trap"
    );

    let bad_ens = r#"
        <* @ensure return > 10 *>
        fn int g(int x) => x;
        fn int main() => g(3);
    "#;
    let p_ens = compile_source(bad_ens).expect("compile bad_ens");
    assert!(
        crate::Vm::new(p_ens).run().is_err(),
        "@ensure violation should trap"
    );

    // DWARF -g object emission check (verifies DWARF encoder accepts C3 structs/enums/vars).
    #[cfg(feature = "native-emit")]
    {
        let target = crate::Target::host();
        let mut emit_opts = crate::NativeOptions::new().with_verify_ssa();
        emit_opts.output_kind = crate::OutputKind::Relocatable;
        emit_opts.debug_info = true;
        let obj = crate::emit_native_with_options(&prog, target, emit_opts)
            .expect("DWARF -g relocatable emit failed");
        assert!(
            obj.windows(b"Pair".len()).any(|w| w == b"Pair")
                && obj.windows(b"Kind".len()).any(|w| w == b"Kind")
                && obj.windows(b"joined".len()).any(|w| w == b"joined"),
            "expected DWARF strings for Pair, Kind, and joined in emitted object"
        );
    }

    // Inline asm named clobbers + C3 `asm { ... }` block syntax (host arch).
    #[cfg(feature = "inline-asm")]
    {
        let asm_src = if crate::Target::host().is_aarch64() {
            r#"
            fn int main() {
                long a = 30;
                long b = 12;
                long out = 0;
                asm {
                    add $out, $a, $b;
                }
                long r = 0;
                asm("mov x9, %1\nadd %0, x9, #5" : "=r"(r) : "r"(out) : "x9");
                return (int)r;
            }
            "#
        } else {
            r#"
            fn int main() {
                long a = 30;
                long b = 12;
                long out = 0;
                asm {
                    movq $a, $out;
                    addq $b, $out;
                }
                long r = 0;
                asm("movq %1, %%r10\naddq $5, %%r10\nmovq %%r10, %0" : "=r"(r) : "r"(out) : "r10");
                return (int)r;
            }
            "#
        };
        assert_eq!(run_all(asm_src), 47);
    }
}

#[test]
fn bitstructs_lifted_calls_casts_defers_upcasts_and_operator_lookup() {
    // Covers:
    // (1) char[4] bitstruct OOB corruption, (2) void fn optional-lifted call dropped,
    // (3) explicit scalar->aggregate casts ((any)&x, (Iface)&d, (int?)42),
    // (4) switch case defer isolation & nextcase defer execution,
    // (5) BlockExpr defer on rethrow (`defer catch` + `defer`),
    // (6) null-preserving Child* -> Parent* upcast with non-zero offset,
    // (7) HashMap tombstone churn, (8) FnPtr typeid distinction,
    // (14) int128 -> bool upper 64 bits, (15) short-circuiting optional && / ||,
    // (16) left-to-right arg eval in lifted optional call,
    // (18) bitstruct literal { .field = val } + const bitstruct init,
    // (21) macro param shadowing (@sub(100, a)), (22) list[i] += 5 via @operator([])/([]=),
    // (23) contracts with `::`, ternary `? :`, char lit `':'`, `fn void?` fallthrough,
    // (25) null -> any/Interface, (27) $vaarg[idx] single index,
    // (28) typedef & bitstruct used inside struct & const typeid declared after,
    // (32) symmetric `!=` from @operator_s(==) & distinct @operator(*) with int literal.
    let src = r#"
        import std::collections::map;
        import std::collections::list;

        faultdef BOOM;

        // (28): typedef & bitstruct referenced in struct & const typeid
        typedef Meters = int;
        const typeid METERS_TID = Meters::typeid;
        bitstruct Small4 : char[4] {
            ushort a : 0..15;
            ushort b : 16..31;
        }
        const Small4 CONST_S4 = { .a = 0x1234, .b = 0x5678 };
        struct Wrap4 {
            Small4 s;
            int guard;
        }

        // (6): Child* -> Parent* non-zero offset upcast preserves null
        struct Base { int x; }
        struct Derived { int tag; inline Base b; }
        fn bool base_is_null(Base* p) => p == null;

        // (3) & (25): Interface & any explicit casts and null
        interface Valuer { fn int val(); }
        struct BoxVal (Valuer) { int v; }
        fn int BoxVal.val(&self) => self.v;

        // (2): void fn with lifted optional arg + fn void? returning void fn
        int void_log = 0;
        fn void record_val(int x) { void_log += x; }
        fn void? call_void_lifted(int base) {
            int? v = base;
            record_val(v)!;
        }

        // (5): BlockExpr defer & defer catch on rethrow
        int defer_trace = 0;
        fn int? fail_now() => BOOM?;
        macro int? @guarded_rethrow() {
            defer defer_trace += 10;
            defer catch defer_trace += 100;
            return fail_now()!;
        }
        fn int? run_guarded() {
            return @guarded_rethrow();
        }

        // (4): switch case defer isolation & nextcase
        fn int switch_defer(int x) {
            int acc = 0;
            switch (x) {
                case 1:
                    defer acc += 10;
                    nextcase 2;
                case 2:
                    defer acc += 1;
                    acc += 2;
            }
            return acc;
        }

        // (15) & (16): short-circuit optional && / || and left-to-right lifted call
        int eval_order = 0;
        fn int bump_and_ret(int d) {
            eval_order = eval_order * 10 + d;
            return d;
        }
        fn bool? boom_bool() {
            eval_order = eval_order * 10 + 9;
            return BOOM?;
        }
        fn int add2(int a, int b) => a + b;

        // (21) & (27): macro param shadowing & single-index $vaarg[idx]
        macro int @sub_m(int a, int b) => a - b;
        macro int @pick_second(...) => add2($vaarg[1], $vaarg[2]);

        // (23): contracts with `::`, ternary, char literal, and void? fallthrough
        fn int helper_pos(int v) => v;
        int contract_state = 0;
        <*
         @require main::helper_pos(x) > 0 && (x > 0 ? true : false) && ':' == 58 : "ok"
         @ensure return > 0
        *>
        fn int contract_complex(int x) => x;

        <* @ensure contract_state == 7 *>
        fn void? void_opt_contract() {
            contract_state = 7;
        }

        // (32): symmetric != from @operator_s(==) and distinct * int
        fn Meters Meters.scale(self, int k) @operator(*) => (Meters)((int)self * k);
        struct TagBox { int n; }
        fn bool TagBox.eq_int(&self, int k) @operator_s(==) => self.n == k;

        // (8): FnPtr typeid distinction
        alias FnOne = fn int(int);
        alias FnTwo = fn int(int, int);

        fn int main() {
            // (1) & (18): char[4] bitstruct must not corrupt adjacent guard; bitstruct literals
            Wrap4 w = { .s = { .a = 0x1111, .b = 0x2222 }, .guard = 0x12345678 };
            w.s.a = 0x3333;
            if (w.guard != 0x12345678 || w.s.a != 0x3333 || w.s.b != 0x2222) return 1;
            if (CONST_S4.a != 0x1234 || CONST_S4.b != 0x5678) return 2;

            // (2): void fn with optional-lifted arg actually executes
            call_void_lifted(42)!!;
            if (void_log != 42) return 3;

            // (3) & (25): explicit casts to any / Interface / T? and null -> any / Interface
            BoxVal bv = { 19 };
            any a1 = (any)&bv;
            if (a1.type != BoxVal::typeid) return 4;
            Valuer iv = (Valuer)&bv;
            if (iv.val() != 19) return 5;
            int? o1 = 77;
            if ((o1 ?? 0) != 77) return 6;
            any anull = null;
            if (anull.ptr != null || (uptr)anull.type != 0) return 7;
            Valuer inull = null;
            if (inull.ptr != null) return 8;

            // (4): switch case defer isolation
            if (switch_defer(2) != 3) return 9;   // case 1's defer must not run.
            if (switch_defer(1) != 13) return 10; // case 1's defer runs on nextcase + case 2

            // (5): BlockExpr defer + defer catch runs on rethrow
            int? rg = run_guarded();
            if (!catch(rg) || defer_trace != 110) return 11;

            // (6): null Child* -> Parent* upcast stays null
            Derived* dnull = null;
            if (!base_is_null(dnull)) return 12;
            Derived dval = { 99, { 55 } };
            Base* bp = &dval;
            if (bp == null || bp.x != 55) return 13;

            // (7): HashMap tombstone churn (64 insert+remove cycles on cap 16)
            HashMap{int, int} hm;
            hm.init(16);
            defer hm.free();
            for (int i = 0; i < 64; i++) {
                hm.set(i, i * 3);
                hm.remove(i);
            }
            hm.set(999, 42);
            if ((hm.get(999) ?? -1) != 42) return 14;

            // (8): FnPtr typeid distinction
            if (FnOne::typeid == FnTwo::typeid) return 15;

            // (14): int128 -> bool checks upper 64 bits
            int128 hi_only = ((int128)1) << 64;
            bool b_hi = (bool)hi_only;
            bool b_256 = (bool)((int128)256);
            bool b_zero = (bool)((int128)0);
            if (!b_hi || !b_256 || b_zero) return 16;

            // (15): short-circuit optional && and ||
            eval_order = 0;
            bool? sc1 = false && boom_bool();
            bool? sc2 = true || boom_bool();
            if (catch(sc1) || (sc1 ?? true) != false) return 17;
            if (catch(sc2) || (sc2 ?? false) != true) return 18;
            if (eval_order != 0) return 19;

            // (16): left-to-right arg eval in lifted optional call
            eval_order = 0;
            int? bad_arg = BOOM?;
            int? lc = add2(bump_and_ret(1), bad_arg);
            if (!catch(lc) || eval_order != 1) return 20;

            // (21) & (27): macro param shadowing & single-index $vaarg[idx]
            int a = 30;
            if (@sub_m(100, a) != 70) return 21;
            if (@pick_second(9, 12, 8, 99) != 20) return 22;

            // (22): list[i] += 5 via @operator([]) and @operator([]=)
            List{int} lst;
            lst.init();
            defer lst.free();
            lst.push(10);
            lst[0] += 5;
            if (lst[0] != 15) return 23;

            // (23): complex contracts & void? fallthrough contract
            if (contract_complex(5) != 5) return 24;
            void_opt_contract()!!;

            // (28) & (32): $Typefrom(METERS_TID), Meters * 3, symmetric 5 != TagBox
            $Typefrom(METERS_TID) m1 = (Meters)4;
            Meters m2 = m1 * 3;
            if ((int)m2 != 12) return 25;
            TagBox tb = { 5 };
            if ((5 != tb) || !(6 != tb)) return 26;

            return 100;
        }
    "#;
    assert_eq!(run_all(src), 100);

    // Refused programs:
    // (9): `+++` / `+++=` on non-$ variable must error (no panic)
    assert!(
        compile_source(r#"fn void main() { String s = "a"; s +++= "b"; }"#).is_err(),
        "`+++=` on non-$ local must produce a compile error"
    );
    // (17): Flow-sensitive optional narrowing soundness holes must be rejected.
    assert!(
        compile_source(
            r#"
            faultdef E;
            fn int main() {
                int? x = 1;
                if (try x) { x = E; int y = x; return y; }
                return 0;
            }
            "#
        )
        .is_err(),
        "reassigning FAULT to narrowed optional must invalidate narrowing"
    );
    assert!(
        compile_source(
            r#"
            faultdef E;
            fn int main() {
                int? x = 1;
                if (try x) {
                    if (x > 0) { x = E?; }
                    int y = x;
                    return y;
                }
                return 0;
            }
            "#
        )
        .is_err(),
        "conditional reassignment in nested if must invalidate narrowing"
    );
    assert!(
        compile_source(
            r#"
            faultdef E;
            fn int main() {
                int? x = E?;
                OUTER: if (catch x) { break OUTER; }
                int y = x;
                return y;
            }
            "#
        )
        .is_err(),
        "break targeting the if itself must NOT narrow optional after if"
    );
    // (19): interface method signature mismatch must be rejected
    assert!(
        compile_source(
            r#"
            interface BadI { fn double get(); }
            struct BadS (BadI) { int x; }
            fn int BadS.get(&self) => self.x;
            fn int main() => 0;
            "#
        )
        .is_err(),
        "interface method return type mismatch must be rejected"
    );
    // (26): FnPtr signature mismatch, distinct ptr bypass, bare int -> Enum must be rejected
    assert!(
        compile_source(
            r#"
            alias FnOne = fn int(int);
            alias FnTwo = fn double(int, int);
            fn int f(int x) => x;
            fn int main() { FnTwo p = &f; return 0; }
            "#
        )
        .is_err(),
        "incompatible FnPtr conversion must be rejected"
    );
    assert!(
        compile_source(
            r#"
            enum Color : int { RED = 1 }
            fn int main() { Color c = 99; return (int)c; }
            "#
        )
        .is_err(),
        "bare integer literal must not implicitly convert to Enum"
    );
    // (30): unsupported struct == struct and String < String must be rejected
    assert!(
        compile_source(
            r#"
            struct Pt { int x; int y; }
            fn int main() { Pt a = {1,2}; Pt b = {1,2}; return a == b ? 1 : 0; }
            "#
        )
        .is_err(),
        "struct == struct without @operator(==) must be rejected"
    );
    assert!(
        compile_source(
            r#"
            fn int main() { String a = "a"; String b = "b"; return a < b ? 1 : 0; }
            "#
        )
        .is_err(),
        "String < String must be rejected"
    );
}

#[test]
fn macro_returns_trap_and_parser_termination() {
    let src = r#"
    macro int factorial($n)
    {
        $if $n == 0:
            return 1;
        $else
            return $n * factorial($n - 1);
        $endif
    }

    macro int clamp_pos(int x)
    {
        if (x < 0) return 0;
        return x;
    }

    macro void @run_once(; @body())
    {
        @body();
    }

    fn int early_via_body(int x)
    {
        @run_once() {
            if (x > 5) return x * 10;
        };
        return 7;
    }

    fn void die_trap() @noreturn
    {
        $$trap();
    }

    fn int main()
    {
        int f5 = factorial(5); // 120
        int c0 = clamp_pos(-4); // 0
        int c9 = clamp_pos(9); // 9
        int b1 = early_via_body(6); // 60
        int b2 = early_via_body(2); // 7
        if (f5 == 0) die_trap();
        return f5 + c0 + c9 + b1 + b2; // 196
    }
    "#;
    assert_eq!(run_all(src), 196);
    // Malformed member blocks must terminate promptly without looping.
    assert!(parse("struct Bad ??? { int x; }").is_err());
    assert!(parse("bitstruct Bad : uint @unknown ???").is_err());
    assert!(parse("interface Bad ???").is_err());
}

#[test]
fn syntax_and_semantics_of_c3_0_8() {
    let src = r#"
    excuse
    {
        BAD_INPUT,
        OVERFLOW
    }

    constset Mode : inline int
    {
        FAST = 1,
        SAFE = 2,
    }

    bitstruct Flags : ushort
    {
        bool a;
        bool b;
        bool c;
    }

    struct Inner { int val; }
    struct Outer { Inner a; int[3] data; }

    fn int? may_fail(int x)
    {
        if (x < 0) return BAD_INPUT~;
        return x * 2;
    }

    fn int use_ptr(int* p) => *p + 1;

    fn int main()
    {
        // Trailing-dot float, inferred local const, `&&` temporary address-of
        const LIMIT = 2. * 3.;
        int tmp = use_ptr(&&((int)LIMIT)); // 7

        // Sequential bitstruct with boolean shorthand `.a` and splat `{ ...base, .c }`
        Flags f0 = { .a, .b = false };
        Flags f1 = { ...f0, .c };
        int bits = (f1.a ? 1 : 0) + (f1.b ? 2 : 0) + (f1.c ? 4 : 0); // 5

        // Nested designators `.a.val` and `.data[1]`
        Outer o = { .a.val = 10, .data[1] = 20 };
        int nested = o.a.val + o.data[1]; // 30

        // Slice-from-zero `[:n]`, comma `for` step, double logical not `!!`
        int[4] arr = { 1, 2, 3, 4 };
        int[] head = arr[:3];
        int sum = 0;
        for (int i = 0, int mult = 1; i < (int)head.len; i++, mult += 1) {
            sum += head[i] * mult; // 1*1 + 2*2 + 3*3 = 14
        }
        int dbl_not = !!sum ? 1 : 0; // 1

        // `if (var x = ..., cond)` and `foreach (i, T* &el : coll)`
        int cond_add = 0;
        if (var v = sum + 1, v == 15) cond_add = v; // 15
        foreach (i, int* &el : head) {
            *el += (int)i;
        }
        int after_fe = arr[0] + arr[1] + arr[2]; // 1 + 3 + 5 = 9

        // Postfix `~` fault return + `constset`
        int? bad = may_fail(-1);
        int ok = (may_fail(4) ?? 0) + (catch(bad) == BAD_INPUT ? 1 : 0); // 9

        // `$Typeof(...)::inner` and `int::max` / `int::size`
        int* ip = &tmp;
        $Typefrom($Typeof(ip)::inner) deref_copy = *ip; // 7
        int tprop = (int::size == 4 && !!int::max) ? 1 : 0; // 1

        return tmp + bits + nested + sum + dbl_not + cond_add + after_fe + ok + deref_copy + tprop + (int)Mode.SAFE;
        // 7 + 5 + 30 + 14 + 1 + 15 + 9 + 9 + 7 + 1 + 2 = 100
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn core_semantics_bitcast_slice_assign_rethrow_and_props() {
    let src = r#"
    module helper;
    int priv_secret @private = 7;
    macro int @read_secret() => priv_secret;
    const int BUILTIN_MAGIC @builtin = 13;
    excuse { BUILTIN_ERR @builtin }

    module main;
    import helper;

    constset Flags : inline int {
        A = 2,
        B = 4,
    }
    enum Color : int { RED, GREEN, BLUE }
    const Color CONST_GREEN = Color::from_ordinal(1);

    interface BaseIface { fn int base_val(); }
    interface ChildIface : BaseIface { fn int child_val(); }
    struct Impl (ChildIface) { int v; }
    fn int Impl.base_val(&self) => self.v;
    fn int Impl.child_val(&self) => self.v * 2;

    struct Ranged { int[4] c; }
    struct VecWrap { int[3] data; }
    fn usz VecWrap.len(&self) @operator(len) => 3;
    fn int* VecWrap.at_ref(&self, usz i) @operator(&[]) => &self.data[i];

    int mac_defer_cnt = 0;
    fn int? maybe_ok(int x) => x > 0 ? x : BUILTIN_ERR~;
    macro int? @opt_mac(int x) {
        defer mac_defer_cnt += 1;
        int v = maybe_ok(x)!;
        return v + 10;
    }
    fn void run_void_with_defer_mac(int x) {
        defer (void)@opt_mac(x);
    }

    fn int sum3(int a, int b, int c) => a + b + c;
    alias IntFn = fn int(int);
    fn int double_it(int x) => x * 2;
    fn int count_any_args(args...) => (int)args.len;

    // @feat(NONEXISTENT_FEAT) should exclude invalid decls
    fn void skip_me() @feat(NONEXISTENT_FEAT) {
        unknown_symbol_that_would_error();
    }

    const uint BITCAST_CONST = bitcast(1.0f, uint);

    fn int main() {
        // bitcast runtime & const
        float f = 1.0f;
        uint bits = bitcast(f, uint);
        if (bits != 0x3f80_0000 || BITCAST_CONST != 0x3f80_0000) return 1;
        float f2 = bitcast(bits, float);
        if (f2 != 1.0f) return 2;

        // Type properties: size, alignment, kind, name, is_ordered, has_equals, inf, nan
        if (int::size != 4 || int::alignment != 4 || int::kind != SIGNED_INT || (int)int::kind != 2) return 3;
        if (Color::kind != ENUM || Flags::kind != CONSTDEF || (int)Color::kind != 8 || (int)Flags::kind != 9) return 4;
        if (!int::is_ordered || !int::has_equals || Color::len != 3) return 5;
        if (CONST_GREEN != Color.GREEN || Color::from_ordinal(2) != Color.BLUE) return 6;

        // constset : inline implicit conversion to int
        int fl = Flags.A + Flags.B; // 6
        if (fl != 6) return 7;

        // Interface inheritance
        Impl im = { 5 };
        ChildIface ci = &im;
        if (ci.base_val() + ci.child_val() != 15) return 8;

        // any == any and typeid expression
        int x = 1;
        int y = 2;
        any a1 = &x;
        any a2 = &x;
        any a3 = &y;
        if (!(a1 == a2) || (a1 == a3) || (a1 != a2) || !(a1 != a3)) return 9;
        if (a1.type != int) return 10;

        // Slice copy & scalar fill assignment
        int[8] sl;
        sl[2..3] = { 1, 2 }[..];
        sl[5..7] = 5;
        if (sl[0] != 0 || sl[2] != 1 || sl[3] != 2 || sl[4] != 0 || sl[5] != 5 || sl[7] != 5) return 11;

        // Designator::IndexRange in struct & array init
        Ranged rg = { .c[1..2] = 7 };
        int[4] ar = { [1..3] = 4 };
        if (rg.c[0] != 0 || rg.c[1] != 7 || rg.c[2] != 7 || rg.c[3] != 0) return 12;
        if (ar[0] != 0 || ar[1] != 4 || ar[2] != 4 || ar[3] != 4) return 13;

        // Fixed array ...splat in regular function call & args... shorthand
        int[3] triple = { 3, 4, 5 };
        if (sum3(...triple) != 12) return 14;
        if (count_any_args(1, 2, 3, 4) != 4) return 15;

        // Optional FnPtr call lifting
        IntFn? opt_fn = &double_it;
        int? lifted = opt_fn(21);
        if ((lifted ?? 0) != 42) return 16;

        // Macro-scoped rethrow from non-optional fn + defer
        mac_defer_cnt = 0;
        run_void_with_defer_mac(0);
        run_void_with_defer_mac(5);
        if (mac_defer_cnt != 2) return 17;

        // foreach over pointer-to-array (mutating via &v) & @operator(len)/@operator(&[])
        int[3] nums = { 1, 2, 3 };
        foreach (&n : &nums) { *n += 10; }
        if (nums[0] != 11 || nums[1] != 12 || nums[2] != 13) return 18;
        VecWrap vw = { { 2, 4, 6 } };
        int vsum = 0;
        foreach (&el : vw) { *el += 1; }
        foreach (el : vw) { vsum += el; }
        if (vsum != 15) return 19;

        // Macro defining-module visibility & @builtin prelude auto-import
        if (helper::@read_secret() != 7 || BUILTIN_MAGIC != 13) return 20;

        // Always-failing BAD~! coercion
        int? div_res = (x > 0) ? 99 : BUILTIN_ERR~;
        if ((div_res ?? 0) != 99) return 21;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn item_level_generics_multi_section_and_generic_aliases() {
    let src = r#"
    module boxmod <Type>;
    struct Box { Type val; }
    fn Type Box.get(&self) => self.val;

    module boxmod <Type>;
    fn Type Box.get_plus(&self, Type delta) => self.val + delta;

    module boxmod <Type> @if(Type::size == 4);
    fn Type Box.only_32bit(&self) => self.val * 3;

    module items;
    struct Pair <First, Second> {
        First first;
        Second second;
    }
    fn First Pair.sum_as_a(&self) => self.first + (First)self.second;
    macro Second Pair.second_plus(&self, Second d) => self.second + d;

    struct Wrap <Elem, SCALE> {
        Elem v;
    }
    fn Elem Wrap.scaled(&self) => self.v * (Elem)SCALE;

    typedef DoubleWrap <Elem> = inline Wrap{Elem, 2};
    alias TripleWrap <Elem> = Wrap{Elem, 3};

    fn Elem add_const(Elem x) <Elem, K> => x + (Elem)K;
    macro Elem @mul_const(Elem x) <Elem, K> => x * (Elem)K;

    // `@foo` macro must not shadow non-@ `fn foo` of the same stem.
    fn int bump(int x) => x + 1;
    macro int @bump(int x) => bump(x) + 10;

    // Forward-referenced distinct typedef (`DString` -> `DStringOpaque*`)
    typedef OpaqueHandle = OpaqueBody*;
    typedef OpaqueBody = void;

    module main;
    import boxmod, items;

    alias add_ten = items::add_const{int, 10};

    interface Pingable { fn int ping(); }
    struct Pinger (Pingable) { int id; }
    fn int Pinger.ping(&self) => self.id;

    fn int main() {
        // Multi-section generic module + @if conditional section
        Box{int} b = { 5 };
        if (b.get() != 5 || b.get_plus(2) != 7 || b.only_32bit() != 15) return 1;

        // Item-level generic struct + fn method + macro method
        Pair{int, long} p = { 10, 20 };
        if (p.sum_as_a() != 30 || p.second_plus(5) != 25) return 2;

        // Generic typedef (`inline`) and generic alias
        DoubleWrap{int} dw = { 7 };
        TripleWrap{int} tw = { 7 };
        if (dw.scaled() != 14 || tw.scaled() != 21) return 3;

        // Generic free fn, generic macro, and concrete generic fn alias
        if (items::add_const{int, 4}(6) != 10) return 4;
        if (add_ten(32) != 42) return 5;
        if (items::@mul_const{int, 6}(7) != 42) return 6;

        // `@bump` calling `bump` without infinite macro recursion
        if (items::@bump(5) != 16 || items::bump(5) != 6) return 7;

        // Forward-referenced opaque distinct typedef
        OpaqueHandle h = (OpaqueHandle)null;
        if ((void*)h != null) return 8;

        // Slice / Any / Interface implicit bool truthiness
        String empty_s = "";
        String nonempty_s = "ok";
        if (empty_s || !nonempty_s) return 9;
        any a_null = null;
        int v = 1;
        any a_ok = &v;
        if (a_null || !a_ok) return 10;
        Pingable p_null = null;
        Pinger pg = { 9 };
        Pingable p_ok = &pg;
        if (p_null || !p_ok || p_ok.ping() != 9) return 11;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn double_dollar_builtins_constants_and_ct_macros() {
    let src = r#"
    module builtin_test;

    macro typeid signed_int_from_bits(sz $bits) @const {
        $switch $bits:
            $case 64: return long;
            $case 32: return int;
            $case 16: return short;
            $default: return ichar;
        $endswitch
    }
    alias CInt32 = signed_int_from_bits($$C_INT_SIZE);
    alias CShort16 = signed_int_from_bits($$C_SHORT_SIZE);

    const String UP = $$str_upper("hello");
    const String LO = $$str_lower("WORLD");
    const String PASCAL = $$str_pascalcase("foo_bar_baz");
    const String SNAKE = $$str_snakecase("FooBar");
    const String REPL = $$str_replace("a-b-c", "-", ":");
    const sz FOUND = $$str_find("abcdef", "cd");
    const sz NOTFOUND = $$str_find("abcdef", "zz");
    const String FMT = $$sprintf("x=%d,hex=%x,s=%s", 42, 255, "ok");

    fn int main() {
        // CT constants & type-returning CT macro alias
        if (CInt32::size != 4 || CShort16::size != 2) return 1;
        if ($$OS_TYPE <= 0 || $$ARCH_TYPE <= 0 || $$REGISTER_SIZE != 64) return 2;
        if ($$MAX_VECTOR_SIZE < 64 || $$MODULE != "builtin_test" || $$FUNC != "main") return 3;

        // CT string & wide-string builtins
        if (UP != "HELLO" || LO != "world") return 4;
        if (PASCAL != "FooBarBaz" || SNAKE != "foo_bar" || REPL != "a:b:c") return 5;
        if (FOUND != 2 || NOTFOUND != -1 || FMT != "x=42,hex=ff,s=ok") return 6;
        ushort[3] w16 = $$wstr16("AB");
        ushort[2] w16_nonul = $$wstr16("AB", false);
        uint[3] w32 = $$wstr32("AB");
        uint[2] w32_nonul = $$wstr32("AB", false);
        if (w16[0] != 65 || w16[1] != 66 || w16[2] != 0 || w16_nonul[1] != 66) return 7;
        if (w32[0] != 65 || w32[1] != 66 || w32[2] != 0 || w32_nonul[1] != 66) return 7;
        double r = $$rnd();
        if (r < 0.0 || r >= 1.0) return 8;

        // Funnel shift (rotl / rotr via fshl / fshr)
        uint x = 0x1234_5678;
        if ($$fshl(x, x, (uint)8) != 0x3456_7812) return 9;
        if ($$fshr(x, x, (uint)8) != 0x7812_3456) return 10;

        // Saturating arithmetic (unsigned & signed)
        char u8_max = $$sat_add((char)200, (char)100);
        char u8_min = $$sat_sub((char)10, (char)50);
        if (u8_max != 255 || u8_min != 0) return 11;
        int s32_max = $$sat_add(2_000_000_000, 2_000_000_000);
        int s32_min = $$sat_sub(-2_000_000_000, 2_000_000_000);
        if (s32_max != int::max || s32_min != int::min) return 12;

        // Overflow arithmetic
        int ov_out = 0;
        bool ov1 = $$overflow_add(int::max, 1, &ov_out);
        bool ov2 = $$overflow_add(10, 20, &ov_out);
        if (!ov1 || ov2 || ov_out != 30) return 13;

        // Vector builtins: veccomp, select, reverse, swizzle, swizzle2, reduce_*, mask<->int, elementwise abs/fshl
        int[<4>] va = { -1, 2, -3, 4 };
        int[<4>] vb = { 1, 1, 5, 4 };
        bool[<4>] lt = $$veccomplt(va, vb); // { true, false, true, false } -> bits 0b0101 = 5
        char m = $$mask_to_int(lt);
        if (m != 5) return 14;
        bool[<4>] m2 = $$int_to_mask(m, 4);
        int[<4>] sel = $$select(m2, va, vb); // { -1, 1, -3, 4 }
        if (sel[0] != -1 || sel[1] != 1 || sel[2] != -3 || sel[3] != 4) return 15;
        int[<4>] rev = $$reverse(va);
        if (rev[0] != 4 || rev[3] != -1) return 16;
        int[<4>] sw = $$swizzle(va, 3, 2, 1, 0);
        int[<4>] sw2 = $$swizzle2(va, vb, 0, 5, 2, 7);
        if (sw[0] != 4 || sw2[0] != -1 || sw2[1] != 1 || sw2[3] != 4) return 17;
        int[<4>] absv = $$abs(va); // { 1, 2, 3, 4 }
        if ($$reduce_add(absv) != 10 || $$reduce_mul(absv) != 24 || $$reduce_min(va) != -3 || $$reduce_max(va) != 4) return 18;
        float[<2>] fv = { 1.5f, 2.5f };
        if ($$reduce_fadd(fv, 1.0f) != 5.0f) return 19;

        // Column-major 2x2 matrix multiply: I * M == M
        int[<4>] id2 = { 1, 0, 0, 1 };
        int[<4>] m2x2 = { 2, 3, 4, 5 };
        int[<4>] prod = $$matrix_mul(id2, m2x2, 2, 2, 2);
        if (prod[0] != 2 || prod[1] != 3 || prod[2] != 4 || prod[3] != 5) return 20;

        // Atomics (4-argument load/store, fetch_or/and/xor/xchg/max/min/inc_wrap/dec_wrap, fence)
        int at = 10;
        $$atomic_store(&at, 12, false, 5, 4);
        if ($$atomic_load(&at, false, 5, 4) != 12) return 21;
        if ($$atomic_fetch_or(&at, 3) != 12 || at != 15) return 22;
        if ($$atomic_fetch_and(&at, 6) != 15 || at != 6) return 23;
        if ($$atomic_fetch_xor(&at, 5) != 6 || at != 3) return 24;
        if ($$atomic_fetch_max(&at, 9) != 3 || at != 9) return 25;
        if ($$atomic_fetch_min(&at, 4) != 9 || at != 4) return 26;
        if ($$atomic_fetch_inc_wrap(&at, 4) != 4 || at != 0) return 27;
        if ($$atomic_fetch_dec_wrap(&at, 7) != 0 || at != 7) return 28;
        if ($$atomic_fetch_exchange(&at, 99) != 7 || at != 99) return 29;
        $$fence(5);

        // any_make, expect, volatile/unaligned load/store, math builtins
        any a = $$any_make(&at, int::typeid);
        if (a.type != int || *(int*)a.ptr != 99) return 30;
        if (!$$expect(true, true)) return 31;
        $$volatile_store(&at, 77);
        if ($$volatile_load(&at) != 77) return 32;
        if ($$copysign(3.0, -1.0) != -3.0 || $$copysign(-3.0f, 1.0f) != 3.0f) return 33;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);

    #[cfg(all(feature = "std", feature = "optimizer"))]
    {
        let libm_src = r#"
        module libm_test;
        fn int main() {
            if ($$mod(7.5, 2.0) != 1.5) return 1;
            double e10 = $$exp10(2.0);
            if (e10 < 99.9 || e10 > 100.1) return 2;
            if ($$cos(0.0) != 1.0 || $$sin(0.0) != 0.0) return 3;
            if ($$log2(8.0) != 3.0 || $$exp2(4.0) != 16.0) return 4;
            if ($$pow(3.0, 4.0) != 81.0 || $$pow_int(2.0, 5) != 32.0) return 5;
            return 42;
        }
        "#;
        let prog = compile_source(libm_src).expect("libm compile ok");
        let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
        let o0 = crate::jit_run_with_options(
            &prog,
            &[String::from("test")],
            crate::NativeOptions::new().with_verify_ssa(),
            &mut ignore_diag,
        )
        .expect("JIT -O0 ok");
        let opt = crate::jit_run_with_options(
            &prog,
            &[String::from("test")],
            crate::NativeOptions::new()
                .with_optimize()
                .with_verify_ssa(),
            &mut ignore_diag,
        )
        .expect("JIT -O ok");
        assert_eq!(o0, 42);
        assert_eq!(opt, 42);
    }
}

#[test]
fn recursive_imports_at_if_bootstrap_and_wildcard_vectors() {
    let src = r#"
    module pkg::gated @if(cfg::DISABLED);
    import cfg;
    fn int platform_val() => 999;

    module pkg::gated @if(cfg::ENABLED);
    import cfg;
    fn int platform_val() => 40;

    module cfg;
    const bool ENABLED = FLAG_A || FLAG_B;
    const bool FLAG_A = false;
    const bool FLAG_B = true;
    const bool DISABLED = !ENABLED;

    module pkg::sub::leaf;
    fn int from_leaf() => 15;
    fn int secret_leaf() @private => 5;

    module pkg;
    import cfg;
    alias ChosenInt = cfg::ENABLED ? int : long;
    fn int from_parent() => 10;

    module vecops;
    macro int int[<*>].sum_elems(self) {
        return $$reduce_add(self);
    }

    module app;
    import pkg;
    import pkg::sub::leaf @public;
    import vecops;

    fn int main() {
        // Recursive import (`pkg` brings in `pkg::sub::leaf` and `pkg::gated`),
        // `@public` import exposes `secret_leaf`, `@if` selects ENABLED section,
        // conditional alias picks `int` (size 4) using forward-referenced `cfg::ENABLED`.
        if (ChosenInt::size != 4) return 1;
        int[<*>] v = { 5, 10, 15 };
        return pkg::from_parent() + leaf::from_leaf() + leaf::secret_leaf() + gated::platform_val() + v.sum_elems();
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn constinit_reflect_expand_optional_methods_and_global_aliases() {
    let src = r#"
    module lib;
    typedef Handle @constinit = void*;
    typedef MyStr @constinit = inline char[];
    typedef MyZStr @constinit = inline char*;
    enum Mode { ZERO, ONE }
    const int ZERO = 999;

    int backing_counter = 10;
    alias counter_alias = backing_counter;

    struct Counter { int n; }
    fn int Counter.add(&self, int d) => self.n + d;
    fn int? maybe_counter(bool ok, Counter* c) => ok ? c.n : 0;

    fn int take_mode(Mode m) => m == Mode.ZERO ? 5 : 0;
    fn bool has_ptr(void* p) => p != null;

    macro int use_reflect_and_expand(x) {
        var $sz = $reflect(x).size;
        var $Ty;
        $Ty = int;
        $expand("int expanded_val = ($Ty)$sz + 1;");
        return expanded_val;
    }

    module app;
    import lib;
    excuse MISSING;

    fn Counter*? get_counter(Counter* c, bool ok) {
        if (!ok) return MISSING~;
        return c;
    }

    fn int main() {
        // 1. `@constinit` typedefs & explicit-to-bool on non-inline distinct pointer
        Handle h = null;
        if (h) return 1;
        int dummy = 7;
        Handle h2 = (Handle)&dummy;
        if (!h2) return 2;

        // 2. `MyStr`/`MyZStr` string literals & `Slice -> void*`
        MyStr s = "hello";
        MyZStr z = "world";
        if (!lib::has_ptr(s) || !z) return 3;

        // 3. Expected enum variant `ZERO` beats module `const int ZERO = 999`
        if (lib::take_mode(ZERO) != 5) return 4;

        // 4. Global path alias (`counter_alias` -> `backing_counter`)
        lib::counter_alias += 5;
        if (lib::backing_counter != 15) return 5;

        // 5. Type-qualified method call
        Counter c = { 20 };
        if (Counter.add(&c, 7) != 27) return 6;

        // 6. Optional method call lifting (`get_counter(&c, true).add(3)`)
        int? lifted_ok = get_counter(&c, true).add(3);
        int? lifted_err = get_counter(&c, false).add(3);
        if ((lifted_ok ?? 0) != 23 || !catch(lifted_err)) return 7;

        // 7. `$reflect(x).size`, CT type var `$Ty = int;`, and `$expand(...)`
        if (lib::use_reflect_and_expand(c) != 5) return 8;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn macro_hygiene_chained_typedef_and_local_const_ct() {
    let src = r#"
    module helper;
    macro void @wrap(; @body()) {
        @body();
    }
    macro int @call_expr(#fn, int x) {
        return #fn(x);
    }
    macro int add_one_opt(int x) {
        return x + 1;
    }
    macro int scale_by_ct(int x, int $k) {
        return x * $k;
    }

    module app;
    import helper;

    typedef BaseStr @constinit = inline char[];
    typedef MidStr @constinit = inline BaseStr;
    typedef LeafStr @constinit = inline MidStr;
    typedef Fixed4 = char[4];

    fn usz BaseStr.my_len(self) => self.len;

    alias OpFn = fn int(int);
    struct Runner { OpFn run; }
    fn int double_it(int v) => v * 2;

    struct Accum { int v; }
    fn int Accum.plus(&self, int x) => self.v + x;

    int priv_secret @private = 7;

    excuse BAD;
    fn int? maybe_int(bool ok, int v) => ok ? v : BAD?;

    fn int main() {
        // 1. `@body()` executes in caller module & visibility scope (`priv_secret` is @private in `app`)
        int got = 0;
        helper::@wrap() {
            got = priv_secret;
        };
        if (got != 7) return 1;

        // 2. Chained `inline` typedef methods (`LeafStr -> MidStr -> BaseStr`) & slice type preservation
        LeafStr ls = "abcdef";
        LeafStr sub = ls[1..3];
        if (sub.my_len() != 3) return 2;

        // 3. `Distinct` array `::len`
        if (Fixed4::len != 4) return 3;

        // 4. `FnPtr` struct field call (`r.run(9)`)
        Runner r = { &double_it };
        if (r.run(9) != 18) return 4;

        // 5. `#expr` macro callee substitution with bound method (`acc.plus`)
        Accum acc = { 10 };
        if (helper::@call_expr(acc.plus, 5) != 15) return 5;

        // 6. Optional argument lifting on typed macro parameter
        int? m_ok = helper::add_one_opt(maybe_int(true, 41));
        int? m_err = helper::add_one_opt(maybe_int(false, 41));
        if ((m_ok ?? 0) != 42 || !catch(m_err)) return 6;

        // 7. Local `const` evaluated at compile-time for CT `$k` macro parameter
        const int FACTOR = 3;
        if (helper::scale_by_ct(10, FACTOR) != 30) return 7;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn named_self_default_arg_scope_iface_typeof_and_int_aliases() {
    let src = r#"
    module defs;
    const int DEFAULT_STEP = 15;
    interface Writer {
        fn int write_val(int x);
    }
    alias WriteMethodFn = $Typeof(Writer.write_val);
    struct Boxed (Writer) { int base; }
    fn int Boxed.write_val(&self, int x) => self.base + x;
    fn int Boxed.add_step(box_val, int step = DEFAULT_STEP) => box_val.base + step;

    macro uint ulong.mix_bits(self) => (uint)(self ^ 0x55);

    module caller;
    import defs;
    excuse FAIL_CODE;

    fn int main() {
        // 1. Named non-`self` receiver (`box_val`) + callee-module default arg (`DEFAULT_STEP`)
        Boxed b = { 25 };
        if (b.add_step() != 40) return 1;

        // 2. `$Typeof(Interface.method)` produces `fn int(void*, int)`
        if (WriteMethodFn::size != 8) return 2;

        // 3. Explicit `(Interface)&dummy` sentinel cast allowed without implementing interface
        int dummy = 0;
        Writer sentinel = (Writer)&dummy;
        if (sentinel.ptr != (void*)&dummy) return 3;

        // 4. `usz` / `uptr` dispatch to `ulong` methods (`usz.mix_bits()`)
        usz u = 0x50;
        if (u.mix_bits() != 0x05) return 4;

        // 5. `fault.description` returns a non-empty String
        fault f = FAIL_CODE;
        String desc = f.description;
        if (desc.len == 0) return 5;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn eval_order_eq_incdec_vec_cast_and_static_temp() {
    let src = r#"
    module aligned <ALIGN>;
    typedef AlignedInt = int @align(ALIGN);

    module app;
    import aligned;

    struct Item { int v; }
    fn bool Item.equals(self, Item o) @operator(==) => self.v == o.v;

    struct Box { int[3] a; }
    fn int Box.get(&self, usz i) @operator([]) => self.a[i];
    fn void Box.set(&self, usz i, int v) @operator([]=) { self.a[i] = v; }
    fn usz Box.len(&self) @operator(len) => 3;

    int[<2>][] g_vecs = { { 10, 20 }, { 30, 40 } };
    int eval_seq = 0;
    int rhs_seq = 0;
    int lhs_seq = 0;

    fn int get_lhs() { eval_seq++; lhs_seq = eval_seq; return 0; }
    fn int get_rhs() { eval_seq++; rhs_seq = eval_seq; return 77; }
    fn int[2] bump_arr(int[2]* p) { int[2] old = *p; (*p)[0] = 99; return old; }

    fn int main() {
        // 1. Float & vector inc/dec
        double d = 1.5;
        if (d++ != 1.5 || d != 2.5 || --d != 1.5) return 1;
        int[<3>] v = { 1, 2, 3 };
        int[<3>] prev = v--;
        if (prev != { 1, 2, 3 } || v != { 0, 1, 2 }) return 2;

        // 2. Recursive array/slice equality (floats, nested overloaded structs) & LHS-first snapshot
        double[2] f1 = { -0.0, 2.0 };
        double[2] f2 = { 0.0, 2.0 };
        if (!(f1 == f2)) return 3;
        int[2] arr = { 4, 5 };
        if (!(arr == bump_arr(&arr)) || arr[0] != 99) return 4;
        Item[][] s1 = { { { 7 } }, { { 8 }, { 9 } } };
        Item[][] s2 = { { { 7 } }, { { 8 }, { 9 } } };
        if (!(s1 == s2)) return 5;

        // 3. 128-bit switch range & float-array switch
        uint128 big = uint128::max - 5;
        int sw_ok = 0;
        switch (big) {
            case 0..uint128::max / 2: sw_ok = 1;
            case uint128::max / 2 + 1..uint128::max: sw_ok = 2;
        }
        if (sw_ok != 2) return 6;
        switch (f1) {
            case { 0.0, 2.0 }: sw_ok = 3;
            default: sw_ok = 0;
        }
        if (sw_ok != 3) return 7;

        // 4. Plain assign RHS-first vs compound assign LHS-first
        int[2] a2;
        eval_seq = 0;
        a2[get_lhs()] = get_rhs();
        if (rhs_seq != 1 || lhs_seq != 2 || a2[0] != 77) return 8;
        eval_seq = 0;
        a2[get_lhs()] += get_rhs();
        if (lhs_seq != 1 || rhs_seq != 2 || a2[0] != 154) return 9;

        // 5. Slice-to-vector cast & bool-vector-to-int mask cast
        int[] sl = { -3, 4, 5 };
        long[<2>] lv = (long[<2>])sl[:2];
        if (lv != { -3, 4 }) return 10;
        bool[<2>] bv = { true, false };
        int[<2>] iv = (int[<2>])bv;
        if (iv[0] != -1 || iv[1] != 0) return 11;

        // 6. From-end overloaded subscript inc/dec & generic typedef @align
        Box bx = { { 1, 2, 3 } };
        int old_b = bx[^1]++;
        if (old_b != 3 || bx.a[2] != 4) return 12;
        if (AlignedInt{8}::alignment != 8) return 13;

        // 7. Global vector slice storage persists after __c3_global_init
        if (g_vecs.len != 2 || g_vecs[0] != { 10, 20 } || g_vecs[1] != { 30, 40 }) return 14;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn defined_typefrom_ct_vectors_ranges_and_conversions() {
    let src = r#"
    module helper;
    macro int caller_line() => $$LINE;
    macro int nested_line() => caller_line();
    macro String caller_mod() => $$MODULE;

    module app;
    import helper;
    import std::collections::list;

    faultdef BAD_E;
    struct Pt { int x, y; }
    struct Wrap { inline Pt p; int z; }
    typedef MyInt = int;

    const Wrap CW = { { 11, 22 }, 33 };
    const Pt CP = CW;
    const bool[<2>] CB = { true, false };
    const uint[<2>] CU = (uint[<2>])CB;
    const int[<2>] CI = (int[<2>])CB;
    const int[] SPARSE = { [2] = 7 };
    const ichar[*] SB = x"ff01";

    macro int classify_range($x) {
        $switch $x:
            $case (MyInt)1..(MyInt)5: return 1;
            $case (MyInt)6..(MyInt)10: return 2;
            $default: return 3;
        $endswitch
    }

    fn Pt? make_pt(bool fail) {
        if (fail) return BAD_E~;
        return { 3, 4 };
    }

    fn int main() {
        // 1. Speculative `$defined` on var decls, casts, swizzles, and `$Typefrom`
        if ($defined(int bad = 12.0)) return 1;
        if (!$defined(int ok = 12)) return 2;
        if (!$defined(char[3] s = "hi")) return 3;
        if ($defined((int)"12")) return 4;
        if (!$defined($Typefrom("Pt")) || $defined($Typefrom("NoSuchType"))) return 5;
        int[<3>] v;
        if (!$defined(v.xy = { 1, 2 }) || !$defined(v.xy++)) return 6;
        v.xy++;
        if (v != { 1, 1, 0 }) return 7;

        // 2. Typed const vector/byte casts & indexing + sparse `$foreach`
        $assert CU[0] == uint::max && CU[1] == 0;
        $assert CI[0] == -1 && CI[1] == 0;
        $assert SB[0] == -1 && SB[^1] == 1;
        $assert CP.x == 11 && CP.y == 22;
        int[3] got;
        $foreach $i, $val : SPARSE:
            got[$i] = $val;
        $endforeach
        if (got != { 0, 0, 7 }) return 8;

        // 3. `$switch` inclusive range patterns with typedef casts
        if (classify_range((MyInt)3) != 1 || classify_range((MyInt)9) != 2 || classify_range((MyInt)12) != 3) return 9;

        // 4. `$$LINE` / `$$MODULE` expand to outermost macro caller
        if (helper::caller_line() != helper::nested_line()) return 10;
        if (helper::caller_line() != $$LINE) return 11;
        if (helper::caller_mod() != "app") return 12;

        // 5. Optional `{ ... }` init list, `BAD~ ?? val`, vector `!v`, `T[<N>]` <-> `T[N]`, `List.@operator(&[])`
        Pt? p_opt = make_pt(false);
        Pt p = p_opt!!;
        if (p.x != 3 || p.y != 4) return 13;
        int fallback = BAD_E~ ?? 42;
        if (fallback != 42) return 14;
        int[<2>] iv = { 5, 0 };
        bool[<2>] bv = !iv;
        if (bv[0] || !bv[1]) return 15;
        int[2] arr_from_vec = iv;
        int[<2>] vec_from_arr = arr_from_vec;
        if (vec_from_arr != { 5, 0 }) return 16;
        List{Pt} lst;
        defer lst.free();
        lst.push({ 8, 9 });
        int* px = &lst[0].x;
        *px = 55;
        if (lst[0].x != 55) return 17;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn stdlib_prelude_try_and_slice_coercions() {
    let src = r#"
    module app;
    import std::io;
    import std::math;
    import libc;

    faultdef BOOM;

    fn int? maybe_val(bool fail) {
        if (fail) return BOOM~;
        return 21;
    }

    fn int main() {
        // 1. Auto-imported `@catch`, `@ok`, `test::eq`, `int.popcount`, `v.comp_eq`, `mask_to_int`
        if (@catch(maybe_val(true)) != BOOM) return 1;
        if (@catch(maybe_val(false)) != {}) return 2;
        if (!@ok(maybe_val(false)) || @ok(maybe_val(true))) return 3;
        test::eq(7.popcount(), 3);
        int[<2>] a = { 1, 5 };
        int[<2>] b = { 1, 2 };
        bool[<2>] cmp = a.comp_eq(b);
        test::eq(cmp.mask_to_int(), 1);
        test::eq(math::select(cmp, a, b), { 1, 2 });

        // 2. `&&` optional lifting (`int?` -> `int*?`)
        int*? p_ok = &&maybe_val(false);
        if (*(p_ok!!) != 21) return 4;
        int*? p_err = &&maybe_val(true);
        if (@catch(p_err) != BOOM) return 5;

        // 3. `if (try v = lhs && rhs)` scopes `v` into `rhs`
        int matched = 0;
        if (try v = maybe_val(false) && v == 21) {
            matched = v;
        }
        if (matched != 21) return 6;
        if (try v2 = maybe_val(false) && v2 == 99) {
            return 7;
        }

        // 4. Heterogeneous pointer equality (`int[3]* == int*`) & const-length slice -> array/vector
        int[3] arr = { 10, 20, 30 };
        int* p0 = &arr[0];
        if (&arr != p0) return 8;
        int[2] sub_arr = arr[1:2];
        int[<2>] sub_vec = arr[1:2];
        if (sub_arr != { 20, 30 } || sub_vec != { 20, 30 }) return 9;

        // 5. `mem::alloc_array` (slice + implicit decay to `T*`), `DString.init(mem)`, `std::io::File`
        int[] sl = mem::alloc_array(int, 3);
        defer mem::free(sl);
        sl[0] = 4; sl[1] = 5; sl[2] = 6;
        int* raw = sl;
        if (raw[2] != 6) return 10;
        $assert $defined($Typefrom("std::io::File"));
        DString ds;
        ds.init(mem);
        defer ds.free();
        ds.append_repeat('a', 3);
        if (ds.str_view() != "aaa") return 11;
        if (libc::strlen(ds.zstr_view()) != 3) return 12;
        if ($Typeof(ds.str_view())::typeid != String::typeid) return 13;
        if ($Typeof(ds.zstr_view())::typeid != ZString::typeid) return 14;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn atomic_fetch_nand_returns_the_old_value_and_evaluates_inputs_once() {
    let src = r#"
        $assert $defined($$atomic_fetch_nand);
        fn int main() {
            int[2] xs = { 15, 5 };
            int i = 0;
            int y = 3;
            if ($$atomic_fetch_nand(&xs[i++], y++, false, 5, 4) != 15) return 1;
            if (xs[0] != -4 || xs[1] != 5 || i != 1 || y != 4) return 2;
            if ($$atomic_fetch_nand(&xs[0], 7, true, 5, 0) != -4 || xs[0] != -5) return 3;
            char v = 0xff;
            if ($$atomic_fetch_nand(&v, 0xf0, false, 5, 1) != 0xff || v != 15) return 4;
            long z = -1;
            if ($$atomic_fetch_nand(&z, 0x100000000, false, 5, 8) != -1 || z != -4294967297) return 5;
            bool b = true;
            if (!$$atomic_fetch_nand(&b, true, false, 5, 1) || b) return 6;
            if ($$atomic_fetch_nand(&b, false, false, 5, 1) || !b) return 7;
            return 42;
        }
    "#;
    assert_eq!(run_all(src), 42);
}

#[test]
fn atomic_fetch_nand_checks_the_operands() {
    for args in [
        "&x, 3",
        "x, 3, false, 5, 0",
        "&x, 3.0, false, 5, 0",
        "&x, 3, v, 5, 0",
        "&x, 3, false, order, 0",
        "&x, 3, false, 7, 0",
        "&x, 3, false, 5, 3",
        "&x, 3, false, 5, 0, 0",
        "&wide, 3, false, 5, 0",
    ] {
        let src = format!(
            "fn void f(bool v, int order) {{ int x; int128 wide; $$atomic_fetch_nand({args}); }}"
        );
        assert!(analyze(&src).is_err(), "unexpectedly accepted {src}");
    }
}

#[test]
fn atomics_copysign_vec_abi_inferred_consts_and_switch_eq() {
    let src = r#"
    module app;
    import std::math;
    import std::atomic;

    faultdef ERR_VOID;
    typedef MyB = bool;
    typedef Foo = inline int;
    typedef Bar = inline Foo;
    typedef Baz = inline Foo;
    typedef Mod10 = int;
    fn bool Mod10.eq(self, Mod10 o) @operator(==) => (int)self % 10 == (int)o % 10;

    bitstruct Bs : uint { uint a : 0..7; uint b : 8..15; }
    const Bs B1 = { .a = 1 };
    const Bs B2 = { .a = 1, .b = 2 };
    const Bs B3 = { .b = 2, .a = 1 };
    const bool[<2>] B = { true, false };
    const MyB[<2>] X = (MyB[<2>])B;
    const MyB[<2>] Y = { (MyB)true, (MyB)false };
    const ichar[*] RAW = x"ff01";
    const SOLAR = 4 * math::PI * math::PI;

    int[*] g_inferred = { 10, 20, 30 };
    int trace_n;
    int[4] trace;
    int void_hits;

    fn int rec(int id, int val) {
        trace[trace_n++] = id;
        return val;
    }

    fn void? maybe_fail(bool f) {
        if (f) return ERR_VOID~;
        void_hits += 10;
    }
    fn void on_err() => void_hits += 100;

    fn void dead_init(bool run) {
        if (run) {
            Bs b = { unreachable(), 1 };
            int[<2>]? v = { unreachable(), 2 };
            (void)b; (void)v;
        }
    }

    fn int main() {
        // 1. Typedef bool-vector const cast, $Typefrom("$Tt"), inferred const/global arrays, mixed int*float const
        var $Tt = double;
        $assert $defined($Typefrom("$Tt"));
        $assert X[0] && !X[1];
        $assert ((int[<2>])Y)[0] == -1;
        if (RAW[0] != -1 || RAW[1] != 1) return 1;
        if (g_inferred.len != 3 || g_inferred[2] != 30) return 2;
        if (SOLAR < 39.0 || SOLAR > 40.0) return 3;

        // 2. Scalar const bitstruct comparison
        if (B1 == B2 || B2 != B3) return 4;

        // 3. Vector ABI alignment, pointer vector arithmetic, swizzle/select, inferred locals
        int[<9>][2] npot;
        if ((sz)&npot[1] - (sz)&npot[0] != 9 * 4) return 5;
        int[4] arr = { 1, 2, 3, 4 };
        int*[<2>] pv = { &arr[0], &arr[3] };
        int[<2>] off = { 1, -1 };
        int*[<2>] pv2 = pv + off;
        if (pv2[0] != &arr[1] || pv2[1] != &arr[2]) return 6;
        sz[<2>] diff = pv2 - pv;
        if (diff != { 1, -1 }) return 7;
        int[<4>] va = { 1, 2, 3, 4 };
        if (swizzle(va, 0, 1, 1, 3) != { 1, 2, 2, 4 }) return 8;
        long[<4>] sel = math::select({ true, false, true, false }, (long[<4>]){ 1, 2, 3, 4 }, (long[<4>]){ 10, 20, 30, 40 });
        if (sel != { 1, 20, 3, 40 }) return 9;
        int[<2>] vx = { 4, 7 };
        int[*] a1 = vx;
        int[<*>] v1 = a1;
        if (v1 != { 4, 7 }) return 10;

        // 4. copysign mixed int/float, float atomics, vector .length_sq()
        float cf = math::copysign(3, -4.0f);
        if (cf != -3.0f) return 11;
        float fa = 2.0f;
        atomic::fetch_add(&fa, 3.0f);
        if (fa != 5.0f) return 12;
        double[<3>] dv = { 3.0, 4.0, 0.0 };
        if (dv.length() != 5.0) return 13;

        // 5. Common inline distinct ancestor, scalar switch @operator(==), slice eval order, void? ?? void
        $assert $Typeof((Baz)1 + (Bar)1)::typeid == Foo::typeid;
        int sw_hit = 0;
        switch ((Mod10)13) {
            case (Mod10)1: sw_hit = 1;
            case (Mod10)3: sw_hit = 2;
            default: sw_hit = 3;
        }
        if (sw_hit != 2) return 14;
        int[6] sa;
        trace_n = 0;
        sa[rec(1, 1)..rec(2, 3)] = rec(3, 9);
        if (trace_n != 3 || trace[0] != 3 || trace[1] != 1 || trace[2] != 2 || sa[2] != 9) return 15;
        void_hits = 0;
        maybe_fail(false) ?? on_err();
        if (void_hits != 10) return 16;
        maybe_fail(true) ?? on_err();
        if (void_hits != 110) return 17;
        dead_init(false);

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn malformed_programs_are_refused_and_edge_semantics_run() {
    // UTF-8 non-ASCII byte lexing returns clean error without panicking
    assert!(lex("fn int main() { return \u{00e9}; }").is_err());
    assert!(lex("b64\u{00e9}").is_err());

    // Missing builtin args rejected (no index panic)
    for bad in [
        "fn void f() { $$memcpy(); }",
        "fn void f() { $$abs(); }",
        "fn void f() { $$min(1); }",
        "fn void f() { $$overflow_add(1, 2); }",
        "fn void f() { $$atomic_cas(null, 1); }",
        // Out-of-bounds init-list designators rejected
        "fn void f() { int[2] a = { [100] = 1 }; }",
        "fn void f() { int[2] a = { [-1] = 1 }; }",
        "fn void f() { int[2] a = { [0..10] = 1 }; }",
        "const int[2] BAD_A = { [100] = 1 };",
        // Bitcast mismatched size rejected
        "fn long f(int x) => bitcast(x, long);",
        // `if (try ...)` requires optional non-void expression
        "fn void f() { if (try int v = 42) {} }",
        "fn void? vf() {} fn void f() { if (try int v = vf()) {} }",
    ] {
        assert!(
            compile_source(bad).is_err(),
            "expected compile error for: {bad}"
        );
    }

    let src = r#"
    module app;
    import std::collections::list;

    faultdef E_FAIL;

    interface Greeter {
        fn int greet();
        fn int bonus() @optional;
    }
    struct Plain (Greeter) { int n; }
    fn int Plain.greet(&self) @dynamic => self.n;
    struct Fancy (Greeter) { int n; }
    fn int Fancy.greet(&self) @dynamic => self.n;
    fn int Fancy.bonus(&self) @dynamic => self.n * 10;

    enum Scale : int (float factor) {
        HALF = { 0.5f },
        DOUBLE = { 2.0f },
    }

    int[] g_slice_lit = { 11, 22, 33 }[0..1];
    int[] g_from_arr = (int[3]){ 7, 8, 9 };

    fn int? maybe_neg(bool fail) {
        if (fail) return E_FAIL~;
        return -5;
    }

    fn int diverging_paths(int mode) {
        int[2] a = { 1, 2 };
        if (mode == 1) {
            bool b = (mode > 0) && {| return 11; false; |};
            return b ? 0 : 1;
        }
        if (mode == 2) {
            int x = a[{| return 22; 0; |}];
            return x;
        }
        if (mode == 3) {
            int y = (mode == 3) ? {| return 33; 0; |} : {| return 34; 0; |};
            return y;
        }
        if (mode == 4) {
            int z = maybe_neg(true) ?? {| return 44; 0; |};
            return z;
        }
        if (mode == 5) {
            int out = 0;
            {
                defer out = 55;
            }
            return out;
        }
        if (mode == 6) {
            int w = $$abs({| return 66; 0; |});
            return w;
        }
        return 0;
    }

    fn int main() {
        // `$defined(List{int})` does not poison subsequent `List{int}` instantiation
        $assert $defined(List{int});
        List{int} list;
        defer list.free();
        list.push(42);
        if (list.len() != 1 || list[0] != 42) return 1;

        // Diverging sub-expressions & defer-return never panic SSA builder
        if (diverging_paths(1) != 11) return 2;
        if (diverging_paths(2) != 22) return 3;
        if (diverging_paths(3) != 33) return 4;
        if (diverging_paths(4) != 44) return 5;
        if (diverging_paths(5) != 55) return 6;
        if (diverging_paths(6) != 66) return 21;

        // Signed 64-bit `(-1) * long::min` overflow & sat mul without SIGFPE/wrap
        long ov_out = 0;
        if (!$$overflow_mul(-1L, long::min, &ov_out)) return 7;
        if (ov_out != long::min) return 8;
        if ($$sat_mul(-1L, long::min) != long::max) return 9;

        // Unsigned <64-bit saturating arithmetic uses unsigned comparisons
        if ($$sat_mul(0xFFFF_FFFFu, 0xFFFF_FFFFu) != 0xFFFF_FFFFu) return 10;
        if ($$sat_add(0xFFFF_FFFFu, 1u) != 0xFFFF_FFFFu) return 11;
        if ($$sat_sub(5u, 10u) != 0u) return 12;

        // Global slice coercions/sub-slices use static storage and persist into main
        if (g_slice_lit.len != 2 || g_slice_lit[0] != 11 || g_slice_lit[1] != 22) return 13;
        if (g_from_arr.len != 3 || g_from_arr[2] != 9) return 14;

        // `iface.opt_method` resolves to null / valid fn ptr dynamically
        Plain pl = { 3 };
        Fancy fn_obj = { 4 };
        Greeter gp = &pl;
        Greeter gf = &fn_obj;
        if (gp.bonus != null) return 15;
        if (gf.bonus == null) return 16;

        // `if (try long v = maybe_neg(false))` sign-extends int -> long
        long widened = 0;
        if (try long v = maybe_neg(false)) {
            widened = v;
        }
        if (widened != -5L) return 17;

        // `$$copysign(scalar, vector)` lifts elementwise when arg 1 is a vector
        double[<2>] cs = $$copysign(1.0, (double[<2>]){ -2.0, 3.0 });
        if (cs[0] != -1.0 || cs[1] != 1.0) return 18;

        // Float switch cases and float32 enum associated values
        double fv = 1.5;
        int hit = 0;
        switch (fv) {
            case 1.5: hit = 1;
            default: hit = 2;
        }
        if (hit != 1) return 19;
        Scale sc = Scale.DOUBLE;
        if (sc.factor != 2.0f) return 20;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn depth_limits_layout_checks_and_slice_vector_edges() {
    // Cycles & recursion depth limits return clean errors (never stack overflow)
    let deep_parens = format!(
        "fn int main() {{ return {}1{}; }}",
        "(".repeat(300),
        ")".repeat(300)
    );
    let deep_blocks = format!(
        "fn int main() {{ {}return 0;{} }}",
        "{".repeat(300),
        "}".repeat(300)
    );
    for bad in [
        deep_parens.as_str(),
        deep_blocks.as_str(),
        "typedef Aa = Bb; typedef Bb = Aa; fn int main() => 0;",
        "alias foo = bar; alias bar = foo; fn int main() { foo(); return 0; }",
        r#"const String LOOP = "$expand(LOOP);"; fn int main() { $expand(LOOP); return 0; }"#,
        "struct Rec <N> { Rec{N + 1}* next; } fn int main() { Rec{0} r; (void)r; return 0; }",
        // Bitstruct range & alignment validation
        "bitstruct Bad : uint { int a : 0..40; } fn int main() => 0;",
        "bitstruct Bad2 : uint { int a : 5..2; } fn int main() => 0;",
        "struct BadA @align(3) { int x; } fn int main() => 0;",
        "typedef BadT = int @align(6); fn int main() => 0;",
        // Float bitwise/shift ops rejected
        "fn double f(double a, double b) => a & b;",
        "fn float[<2>] f(float[<2>] a) => a << 1;",
        // Mismatched array/vector/slice ops rejected
        "fn bool f(int[2] a, int[3] b) => a == b;",
        "fn int[<2>] f(int[<2>] a, int[<3>] b) => a + b;",
        "fn bool f(int[] a, double[] b) => a == b;",
        // Incompatible slice assignment rejected
        "struct Ss { int x; } fn void f(int[] a, Ss[] b) { a[0..1] = b[0..1]; }",
        // Post-if optional narrowing invalidated when else reassigns
        "faultdef E; fn int f(int a) { int? x = a; if (catch x) { return 1; } else { x = E~; } return x; }",
    ] {
        assert!(
            compile_source(bad).is_err(),
            "expected compile error for: {bad}"
        );
    }

    // Non-optional @test returning a large aggregate struct passes in test runner
    let agg_test_src = r#"
    module t;
    struct BigRet { long a, b, c, d; }
    fn BigRet test_big_ret() @test => { 1, 2, 3, 4 };
    "#;
    let prog_test = compile_source_with_options(
        agg_test_src,
        &CompileOptions {
            test_mode: true,
            ..Default::default()
        },
    )
    .expect("compile @test with large struct return");
    assert_eq!(crate::Vm::new(prog_test).run().unwrap(), 0);

    let src = r#"
    module helper;
    int def_val = 77;
    fn int with_default(int x = def_val) => x;
    macro int apply_fn(#fn_expr, int arg) @safemacro {
        int local_x = arg + 1;
        return #fn_expr(local_x);
    }
    macro int wrap_ret(#expr) @safemacro {
        int r = #expr;
        return r + 1;
    }

    module app;
    import helper;
    import std::io;

    // Conditional alias with parenthesized condition
    alias Pick = (1 == 1) ? int : long;

    // Distinct FnPtr
    typedef UnaryFn = fn int(int);
    fn int double_it(int x) => x * 2;

    // Aggregate switch with nextcase (requires @operator(==))
    struct Tag { int a, b; }
    fn bool Tag.eq(Tag self, Tag o) @operator(==) => self.a == o.a && self.b == o.b;

    // Const array/vector .len returns element count
    const int[4] CA = { 10, 20, 30, 40 };
    const double[<3>] CV = { 1.0, 2.0, 3.0 };

    // Over-aligned distinct typedef
    typedef Aligned16 = int @align(16);

    // Huge array inside struct does not stall ABI flattening
    struct HugeBuf { char[100000] data; }
    fn int touch_huge(HugeBuf* h) => h == null ? 0 : 1;

    int eval_hits = 0;
    int[4] shared_arr = { 10, 20, 30, 40 };
    fn int[] get_shared() {
        eval_hits++;
        return shared_arr[0..3];
    }
    fn int bump_val() {
        eval_hits++;
        return 5;
    }
    fn int caller_fn(int n) => n * 3;
    fn int early_ret_via_macro() {
        int x = helper::wrap_ret({| return 88; 0; |});
        return x;
    }

    fn int main(int argc, char** argv) {
        (void)argc; (void)argv;

        //
        Pick pv = 7;
        if (pv != 7 || touch_huge(null) != 0) return 1;

        // Distinct FnPtr direct + optional lifted call
        UnaryFn cb = (UnaryFn)&double_it;
        if (cb(21) != 42) return 2;
        UnaryFn? ocb = cb;
        if ((ocb(15)!!) != 30) return 3;

        // Scalar and vector float `%`
        double dm = 5.5 % 2.0;
        if (dm < 1.49 || dm > 1.51) return 4;
        float fm = 5.5f % 2.0f;
        if (fm < 1.49f || fm > 1.51f) return 5;
        double[<2>] vm = (double[<2>]){ 5.5, 7.25 } % (double[<2>]){ 2.0, 2.5 };
        if (vm[0] < 1.49 || vm[0] > 1.51 || vm[1] < 2.24 || vm[1] > 2.26) return 6;

        // Aggregate switch `nextcase <expr>`
        Tag t = { 1, 2 };
        int sw = 0;
        switch (t) {
            case { 1, 2 }:
                sw += 10;
                nextcase (Tag){ 3, 4 };
            case { 3, 4 }:
                sw += 20;
            default:
                sw += 100;
        }
        if (sw != 30) return 7;

        // Overlap-safe slice copy (`a[1..3] = a[0..2]`) & widening slice assign
        int[5] ov = { 1, 2, 3, 4, 5 };
        ov[1..3] = ov[0..2];
        if (ov != { 1, 1, 2, 3, 5 }) return 8;
        long[3] wid;
        int[3] nar = { -2, 4, 6 };
        wid[0..2] = nar[0..2];
        if (wid[0] != -2L || wid[1] != 4L || wid[2] != 6L) return 9;

        // Single evaluation in slice `[^1]`, slice `[1..^1]`, and `{ bump(), 2 }[0..1]`
        eval_hits = 0;
        int last_v = get_shared()[^1];
        if (eval_hits != 1 || last_v != 40) return 10;
        eval_hits = 0;
        int[] sub = get_shared()[1..^1];
        if (eval_hits != 1 || sub.len != 3 || sub[0] != 20) return 11;
        eval_hits = 0;
        int[] lit_sl = { bump_val(), 9 }[0..1];
        if (eval_hits != 1 || lit_sl[0] != 5 || lit_sl[1] != 9) return 12;

        // `int128[<2>]` vector ops (splat, binary, unary, swizzle, swizzle-assign, inc)
        int128[<2>] v1 = (int128[<2>])(int128)10;
        int128[<2>] v2 = { (int128)3, (int128)7 };
        int128[<2>] vsum = v1 + v2;
        int128[<2>] vsw = vsum.yx;
        if (vsw[0] != (int128)17 || vsw[1] != (int128)13) return 13;
        vsw.yx = { (int128)1, (int128)2 };
        vsw++;
        if (vsw[0] != (int128)3 || vsw[1] != (int128)2) return 14;
        int128[<2>] vneg = -vsw;
        if (vneg[0] != (int128)-3 || vneg[1] != (int128)-2) return 15;
        bool[<2>] vnot = !((int128[<2>]){ (int128)0, (int128)5 });
        if (!vnot[0] || vnot[1]) return 16;

        // Const array/vector `.len` is element count
        $assert CA.len == 4;
        $assert CV.len == 3;

        // Macro hygiene (`#callee(arg)`, `return` in `#expr`, default arg scope isolation)
        int def_val = 999;
        (void)def_val;
        if (helper::with_default() != 77) return 17;
        if (helper::apply_fn(caller_fn, 9) != 30) return 18;
        if (early_ret_via_macro() != 88) return 19;

        // `std::io::printf` with `char*` and `void*`
        char* cs = "ok";
        void* vp = (void*)&pv;
        if (cs == null || vp == null) return 20;

        // Over-aligned distinct typedef size & array stride
        $assert Aligned16::alignment == 16;
        $assert Aligned16::size == 16;
        Aligned16[2] al_arr;
        if ((sz)&al_arr[1] - (sz)&al_arr[0] != 16) return 21;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn flow_contract_and_ct_checks_refuse_programs() {
    for bad in [
        // Discarded optional and @nodiscard return values
        "faultdef E; fn int? f() => E~; fn void main() { f(); }",
        "fn int f() @nodiscard => 1; fn void main() { f(); }",
        // @param [in] write and @param [out] read
        "<* @param [in] p *> fn void f(int* p) { *p = 1; }",
        "<* @param [out] p *> fn int f(int* p) { return *p; }",
        // @return? undeclared fault
        "faultdef A, B; <* @return? A *> fn int? f() { return B~; }",
        // @format arity mismatch
        r#"fn void logf(String fmt, args...) @format(0) {} fn void main() { logf("%d %d", 1); }"#,
        r#"fn void logf(String fmt, args...) @format(0) {} fn void main() { logf("%d", 1, 2); }"#,
        // Macro lexical hygiene isolates caller locals
        "macro int peek() { return secret; } fn int main() { int secret = 7; return peek(); }",
        // Self-referential local initializer
        "fn int main() { int x = x + 1; return x; }",
        // Missing return & stack-escape return
        "fn int f(bool c) { if (c) return 1; } fn int main() => f(true);",
        "fn int* f() { int x = 5; return &x; } fn int main() => *f();",
        // Inferred-return lambda coerced to void function pointer
        "alias VoidFn = fn void(); fn void main() { VoidFn f = fn() => 0; f(); }",
    ] {
        assert!(
            compile_source(bad).is_err(),
            "expected a compile error for: {bad}"
        );
    }

    let src = r#"
    module w3;

    struct Pair2 { int a; int b; }

    macro int sum_pair_opt(int base, fill = ...) {
        return sum_pair_inner(base, fill: ...fill);
    }
    macro int sum_pair_inner(int base, fill = ...) {
        $if $defined(fill):
            return base + fill.a + fill.b;
        $else
            return base;
        $endif
    }

    macro pick_wide(bool z) {
        int128 m = int128::max;
        if (z) return 0;
        return m;
    }
    macro pick_byte(int mode, char c) {
        switch (mode) {
            case 1: return c;
            default: $$unreachable();
        }
        return 0;
    }

    fn int*[] slice_deref_arr(int*[2]* arr) {
        return (*arr)[..];
    }

    fn void run_void_cb(fn void() cb) {
        cb();
    }

    int side_effect = 0;
    fn int bump_side() {
        side_effect += 7;
        return side_effect;
    }

    fn int classify_u128(uint128 x) {
        switch (x) {
            case 0..uint128::max / 2: return 1;
            case uint128::max / 2 + 1..uint128::max: return 2;
        }
        return 0;
    }

    fn int main() {
        // 1. void*[] = void*[] slice copy preserves null & element pointers
        int v = 42;
        void*[2] src = { null, &v };
        void*[2] dst;
        dst[0:2] = src[..];
        if (dst[0] != null || dst[1] != &v) return 1;

        // 2. (*arr)[..] returns live caller array slice (not stack temp)
        int a = 11;
        int b = 22;
        int*[2] backing = { &a, &b };
        int*[] sl = slice_deref_arr(&backing);
        if (sl.len != 2 || *sl[0] != 11 || *sl[1] != 22) return 2;

        // 3. Untyped macro return unification (`0` + `int128`, switch `char` + fallback `0`)
        int128 wide = pick_wide(false);
        int128 wide_zero = pick_wide(true);
        if (wide != int128::max || wide_zero != 0) return 3;
        char ch = pick_byte(1, 'Z');
        if (ch != 'Z') return 4;

        // 4. uint128 full-width switch ranges
        if (classify_u128(5) != 1 || classify_u128(uint128::max) != 2) return 5;

        // 5. Bound `= ...` macro parameter forwards struct without field splatting
        Pair2 p = { 10, 20 };
        if (sum_pair_opt(5) != 5 || sum_pair_opt(5, p) != 35) return 6;

        // 6. Compile-time float rounding builtins
        $assert $$ceil(-123.1) == -123.0;
        $assert $$ceil(0.1) == 1.0;
        $assert $$floor(-0.1) == -1.0;
        $assert $$trunc(-3.9) == -3.0;
        $assert $$round(-2.5) == -3.0;

        // 7. Explicit `fn void() => expr` short-body lambda
        side_effect = 0;
        run_void_cb(fn void() => bump_side());
        if (side_effect != 7) return 7;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

#[test]
fn malformed_literals_and_declarations_are_refused() {
    let deep_parens = format!(
        "int a = {}0{};\nint b = 1;\n",
        "(".repeat(140),
        ")".repeat(140)
    );
    assert!(compile_source(&deep_parens).is_err());

    for bad in [
        // Malformed lexer literals
        "fn int main() { return 0x; }",
        "fn int main() { return 0b_; }",
        "fn int main() { double d = 0x1p; return (int)d; }",
        "fn int main() { char c = ''; return (int)c; }",
        "fn int main() { ulong c = '123456789'; return (int)c; }",
        // Multi-field recursive struct (no u64 overflow)
        "struct Ss { int x; Ss a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t; } fn void main() { Ss v; }",
        // Cyclic generic fn alias & cyclic/optional typedefs
        "module foo; alias a = foo::a{int}; fn void main() { var x = a; }",
        "typedef Aa = Aa[2]; fn void main() { Aa x; }",
        "typedef Aa = int?; fn void main() { Aa x; }",
        // Oversized CT array & splat (no multi-GiB OOM)
        "fn void main() { char[1073741824] $x; }",
        "fn void main() { int[] s = { ...((int*)null)[:0x1000000000] }; }",
        // Unsound optional narrowing via labeled `if`
        "faultdef BAD; fn int f(bool c) { int? x = BAD~; if (catch x) { if LBL: (c) { break LBL; } else { return -1; } } return x; } fn int main() => f(true);",
        // Missing-return bypasses (`opt ?? break` in VarInit, `continue` in `do-while(false)`)
        "faultdef E; fn int f(int? opt) { while (true) { int x = opt ?? break; } } fn int main() => f(E~);",
        "fn int f(bool c) { do { if (c) continue; return 42; } while (false); } fn int main() => f(true);",
        // `[in]` / `[out]` contract bypasses
        "<* @param [out] p *> fn void wr(int* p) { *p = 1; } <* @param [in] s *> fn void bad(int* s) { wr(s); } fn void main() {}",
        "<* @param [out] p *> fn int bad(int* p) { return *(p + 1); } fn void main() {}",
        "<* @param [in] s *> fn void bad(int[] s) { s[0..1][0] = 1; } fn void main() {}",
        // Circular local init inside `&(...)`
        "fn int main() { int[4] arr; usz x = (usz)&arr[x]; return (int)x; }",
        "struct Node { Node* next; } fn int main() { Node* n = (Node*)&n.next; return 0; }",
        // Stack-escape via ternary and `1 + &local`
        "fn int* leak(bool c) { int x = 1; return c ? &x : null; } fn int main() => 0;",
        "fn int* leak() { int x = 1; return 1 + &x; } fn int main() => 0;",
        // 64-bit wraparound on compile-time `uint128` index
        "const int[2] A = { 42, 99 }; const int Y = A[(uint128)1 << 64]; fn int main() => Y;",
    ] {
        assert!(
            compile_source(bad).is_err(),
            "expected a compile error for: {bad}"
        );
    }

    let src = r#"
    module adv_ok;

    macro void @inner_chk(#x) { assert(#x > 0, "%d", #x); }
    macro void @outer_chk(#x) { @inner_chk(#x); }
    macro bool @has_t(#x) { return $reflect(#x).has_tag("k"); }
    macro bool @wrap_t(#x) { return @has_t(#x); }

    struct BaseIdx { int v; }
    fn int BaseIdx.get(BaseIdx self, int i) @operator([]) { return self.v + i; }
    struct ChildIdx { inline BaseIdx b; }
    fn void ChildIdx.set(ChildIdx* self, int i, int val) @operator([]=) { self.b.v = val + i; }

    bitstruct BigBits : char[32] {
        int hi : 128..159;
    }
    const BigBits BIG_B = { .hi = -77 };
    const int BIG_HI = BIG_B.hi;

    struct Box1 { int x; }
    Box1 g_box;
    fn Box1* bump_box_rt(int* calls) {
        *calls += 1;
        return &g_box;
    }
    macro Box1* bump_box(int* calls) {
        var dummy_lam = fn int() => 1;
        (void)dummy_lam;
        return bump_box_rt(calls);
    }

    int g_mut = 5;
    <* @pure *>
    fn int pure_typeof() {
        $Typeof(g_mut) local_v = 12;
        return local_v;
    }

    enum BigAssoc : int (int128 val) {
        A = { -99 },
        B = { 12345678901234567890 },
    }

    fn int main() {
        // 1. Nested `#x` macro forwarding in assert and tag queries
        int tagged @tag("k", 1) = 7;
        @outer_chk(tagged);
        if (!@wrap_t(tagged)) return 1;

        // 2. Inline operator([]) + Child operator([]=) compound assignment
        ChildIdx c = { { 10 } };
        c[2] += 5;
        if (c.b.v != 19) return 2;

        // 3. char[32] bitstruct constant extraction at bit >= 128
        if (BIG_HI != -77) return 3;

        // 4. Single-pass LHS evaluation (`rt_calls == 1`)
        int rt_calls = 0;
        bump_box(&rt_calls).x = 33;
        if (rt_calls != 1 || g_box.x != 33) return 4;

        // 5. `$defined` local side-table rollback (`NonExistentType` -> false; `int?[4]` is fatal above)
        bool ok1 = $defined({| const int TMP_C = 1; return TMP_C; |});
        int mutable_after_probe = 10;
        mutable_after_probe = 20;
        bool ok2 = $defined(NonExistentType);
        if (!ok1 || ok2 || mutable_after_probe != 20) return 5;

        // 6. Unevaluated `$Typeof` in `@pure` function
        if (pure_typeof() != 12) return 6;

        // 7. `$switch` on `uint128` full range
        const uint128 UX = uint128::max;
        int hit_u = 0;
        $switch (UX):
            $case 0 .. uint128::max - 1: hit_u = 1;
            $case uint128::max: hit_u = 2;
        $endswitch
        if (hit_u != 2) return 7;

        // 8. `int128` enum associated values
        BigAssoc ba = BigAssoc.A;
        BigAssoc bb = BigAssoc.B;
        if (ba.val != -99 || bb.val != 12345678901234567890) return 8;

        // 9. `double[<2>] <-> int128[<2>]` vector casts
        double[<2>] dv = { -7.0, 9.0 };
        int128[<2>] iv = (int128[<2>])dv;
        double[<2>] back = (double[<2>])iv;
        if (iv[0] != -7 || iv[1] != 9 || back[0] != -7.0 || back[1] != 9.0) return 9;

        // 10. Narrow signed atomics & bswap
        int ax = -1;
        if (!($$atomic_load(&ax, false, 5) < 0)) return 10;
        if (!($$atomic_fetch_add(&ax, 0, false, 5) < 0)) return 11;
        if (!($$bswap((short)0x0080) < 0)) return 12;
        if ($$bswap((char)0x12) != 0x12) return 13;

        return 100;
    }
    "#;
    assert_eq!(run_all(src), 100);
}

/// `@link` on a function, a global or the module section requests its
/// libraries once the declaration is emitted, as c3c links them: an uncalled
/// function's and a `false` condition's are left out. The target is one with
/// no libraries of its own.
#[test]
fn link_attributes_request_the_libraries_of_emitted_declarations() {
    let src = "module m @link(\"lib_section\");\n\
               extern fn int used(int x) @link(\"lib_a\", \"lib_b\");\n\
               extern fn int unused(int x) @link(\"lib_unused\");\n\
               extern fn int off(int x) @link(false, \"lib_off\");\n\
               extern int counter @link(true, \"lib_data\");\n\
               fn int main() { return used(1) + off(2) + counter; }\n";
    let opts = CompileOptions::default().with_target(Target::LinuxX64);
    let prog = compile_source_with_options(src, &opts).expect("compiles");
    assert_eq!(
        prog.default_libs,
        ["lib_a", "lib_b", "lib_section", "lib_data"]
    );
}

/// On Windows a program also requests the system DLLs c3c links every
/// program with, once each whatever the case of an `@link` naming one.
#[test]
fn a_windows_program_requests_the_libraries_c3c_links_by_default() {
    let src = "extern fn int f() @link(\"Kernel32\", \"lib_a\");\nfn int main() => f();\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compiles");
        assert_eq!(
            prog.default_libs,
            [
                "Kernel32", "lib_a", "ntdll", "user32", "shell32", "shlwapi", "ws2_32", "dbghelp"
            ],
            "{target:?}"
        );
    }
    let opts = CompileOptions::default().with_target(Target::LinuxX64);
    let linux = compile_source_with_options(src, &opts).expect("compiles");
    assert_eq!(linux.default_libs, ["Kernel32", "lib_a"]);
}

/// Windows x64 returns an `@simd` vector of 16 bytes and an `int128` in xmm0,
/// and a structure of a vector and a plain vector, which crosses as an array,
/// through the hidden pointer.
#[test]
fn results_of_16_bytes_in_a_register_on_windows_x64() {
    let src = "typedef Lanes = float[<4>] @simd;\n\
               struct Held { Lanes v; }\n\
               fn Lanes bare(Lanes v) @export(\"bare\") => v;\n\
               fn Held held(Lanes v) @export(\"held\") => { v };\n\
               fn float[<4>] plain(float[<4>] v) @export(\"plain\") => v;\n\
               fn int128 integer(int128 v) @export(\"integer\") => v;\n\
               fn int main() => 0;\n";
    let target = Target::WindowsX64;
    let opts = CompileOptions::default().with_target(target);
    let prog = compile_source_with_options(src, &opts).expect("compiles");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&prog, target, false, true)
        .expect("ssa");
    for (name, in_register) in [
        ("bare", true),
        ("held", false),
        ("plain", false),
        ("integer", true),
    ] {
        let f = funcs.iter().find(|f| f.name == name).expect(name);
        assert_eq!(f.ret_agg.is_some(), in_register, "{name}");
    }
}

/// The `(gpr, fpr)` masks an `asm { }` block's template takes as clobbers.
#[cfg(feature = "inline-asm")]
fn asm_writes(target: crate::badc_codegen::target::Target, t: &str) -> (u32, u32) {
    crate::badc_codegen::asm_template_writes(target, t.as_bytes())
}

/// SYSCALL writes RCX and R11, CPUID the four accumulators, a one-operand
/// multiply RDX:RAX, a repeated string op RCX beside its pointers (SDM vol. 2).
#[test]
#[cfg(feature = "inline-asm")]
fn asm_block_x86_instructions_write_their_implicit_registers() {
    let x = crate::badc_codegen::target::Target::LinuxX64;
    let gprs = |t| asm_writes(x, t).0;
    let (ax, cx, dx, bx, si, di) = (1, 1 << 1, 1 << 2, 1 << 3, 1 << 6, 1 << 7);
    assert_eq!(gprs("movq $39, %%rax\nsyscall"), ax | cx | 1 << 11);
    assert_eq!(gprs("cpuid"), ax | bx | cx | dx);
    assert_eq!(gprs("rdtsc"), ax | dx);
    assert_eq!(gprs("mulq %0"), ax | dx);
    assert_eq!(gprs("mulb %0"), ax);
    assert_eq!(gprs("imulq %1, %0"), 0);
    assert_eq!(gprs("cqto; idivq %1"), ax | dx);
    assert_eq!(gprs("rep movsb"), si | di | cx);
    assert_eq!(gprs("rep; stosq"), di | cx);
    assert_eq!(gprs("lodsb"), si | ax);
    assert_eq!(gprs("lock cmpxchgq %1, (%0)"), ax);
    assert_eq!(gprs("1: loop 1b"), cx);
    // A named register is written or may be; the stack and frame pointers
    // and operand references are not taken.
    assert_eq!(gprs("xchgq %%rbx, %%r12"), bx | 1 << 12);
    assert_eq!(gprs("movq %%rsp, %0\nmovq %%rbp, %1"), 0);
    assert_eq!(gprs("movsd %1, %0"), 0);
    assert_eq!(asm_writes(x, "vzeroupper").1, u32::MAX);
    assert_eq!(asm_writes(x, "movaps %%xmm3, %0").1, 1 << 3);
}

/// A branch with link writes x30 (Arm ARM C6.2); a named register other than
/// sp and the frame pointer is taken, an operand reference is not.
#[test]
#[cfg(feature = "inline-asm")]
fn asm_block_aarch64_instructions_write_their_implicit_registers() {
    let a = crate::badc_codegen::target::Target::LinuxAarch64;
    assert_eq!(asm_writes(a, "bl f"), (1 << 30, 0));
    assert_eq!(asm_writes(a, "mov x8, #93\nsvc #0"), (1 << 8, 0));
    assert_eq!(asm_writes(a, "add %0, %1, %2"), (0, 0));
    assert_eq!(asm_writes(a, "ldr %x0, [sp, #8]\nmov x29, sp"), (0, 0));
    assert_eq!(asm_writes(a, "fmov d2, %d0"), (0, 1 << 2));
}

/// An `asm { }` block's operand syntax is the target's: on AArch64 the
/// operands keep their written order, the destination first, and a plain
/// identifier binds its variable as `$name` does, read-write.
#[test]
#[cfg(feature = "inline-asm")]
fn asm_block_aarch64_operands_bind_in_written_order() {
    use crate::badc_codegen::ir::{AsmConstraint, Inst};
    use crate::badc_codegen::target::Target;
    for target in [Target::LinuxAarch64, Target::MacOSAarch64] {
        let lower = |body: &str| {
            let src = alloc::format!(
                "fn ulong f(ulong a, ulong b) {{ ulong out; asm {{ {body} }} return out; }}"
            );
            let opts = CompileOptions::default()
                .with_target(target)
                .with_stdlib(false);
            let prog = compile_source_with_options(&src, &opts).expect("compiles");
            let asm = (crate::badc_codegen::ssa::bodies::prebuilt(&prog)
                .iter()
                .flat_map(|f| &f.insts))
            .find_map(|i| match i {
                Inst::InlineAsm { asm, .. } => Some(asm.clone()),
                _ => None,
            })
            .expect("an asm statement");
            let rw = (asm.operands.iter())
                .all(|o| o.is_output && o.is_rw && o.constraint == AsmConstraint::Reg);
            (String::from_utf8(asm.template).unwrap(), rw)
        };
        let expected = (String::from("add %0, %1, %2"), true);
        assert_eq!(lower("add out, a, b;"), expected, "{target:?}");
        assert_eq!(lower("add $out, $a, $b;"), expected, "{target:?}");
    }
    let src = if Target::host().is_aarch64() {
        "fn ulong f(ulong a, ulong b) { ulong out; asm { add out, a, b; } return out; }\n\
         fn int main() => (int)f(20, 22);"
    } else {
        "fn ulong f(ulong a, ulong b) { ulong out; asm { movq out, a; addq out, b; } return out; }\n\
         fn int main() => (int)f(20, 22);"
    };
    assert_eq!(run_all(src), 42);
}

/// `std::core::env` carries the target's constants, which `$if` selects
/// on; a `$if` condition naming no constant is an error, not a false one.
#[test]
fn env_constants_follow_the_target_and_ct_if_diagnoses_an_unresolved_path() {
    use crate::badc_codegen::target::Target;
    for (target, os, arch) in [
        (Target::LinuxX64, "LINUX", "X86_64"),
        (Target::LinuxAarch64, "LINUX", "AARCH64"),
        (Target::MacOSAarch64, "MACOS", "AARCH64"),
        (Target::WindowsX64, "WIN32", "X86_64"),
    ] {
        let linux = os == "LINUX";
        let src = alloc::format!(
            "module t;\nconst bool D = env::LINUX;\n\
             fn int main()\n{{\n\
             $assert(D == {linux} && env::DARWIN == {} && env::WIN32 == {});\n\
             $assert(env::OS_TYPE == env::OsType.{os});\n\
             $assert(env::ARCH_TYPE == env::ArchType.{arch} && env::ARCH_64_BIT);\n\
             $if env::LINUX:\n    return 1;\n$else\n    return 2;\n$endif\n}}\n",
            os == "MACOS",
            os == "WIN32",
        );
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(&src, &opts);
        assert!(prog.is_ok(), "{target:?}: {:?}", prog.err());
    }
    let src = "module t;\nfn int main()\n{\n$if nosuch::THING:\n    return 1;\n\
               $else\n    return 2;\n$endif\n}\n";
    let errs = compile_source(src).expect_err("an unresolved `$if` condition");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("unresolved path `nosuch::THING`")),
        "{errs:?}"
    );
    let host = if Target::host().binary_format() == crate::BinaryFormat::Elf {
        1
    } else {
        2
    };
    let run = "fn int main()\n{\n$if env::LINUX:\n    return 1;\n$else\n    return 2;\n$endif\n}\n";
    assert_eq!(run_all(run), host);
}

/// The C99 printf family is badc's libc's on Windows, as for C: msvcrt.dll
/// exports no `snprintf`, so a Windows program takes it from the link, and
/// the other targets import it from their C library.
#[test]
fn snprintf_is_a_c_library_import_except_on_windows() {
    use crate::badc_codegen::target::Target;
    let src = "extern fn int snprintf(char* buf, usz size, char* fmt, ...);\n\
               fn int main() { char[8] buf; return snprintf(&buf, 8, \"%d\", 7); }";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default()
            .with_target(target)
            .with_stdlib(false);
        let prog = compile_source_with_options(src, &opts).expect("compiles");
        let imported =
            (prog.dylibs.iter()).any(|d| d.bindings.iter().any(|b| b.local_name == "snprintf"));
        assert_eq!(imported, !target.is_windows(), "{target:?}");
    }
}

/// Flushing the `File` with no handle, `io::stdout()`, flushes the C
/// library's `stdout`, not every stream of the process: the JIT runs a
/// program in a process that holds the lock of a stream the program does
/// not own.
#[test]
#[cfg(all(unix, feature = "std"))]
fn flushing_stdout_leaves_other_streams() {
    use core::ffi::c_void;
    unsafe extern "C" {
        fn tmpfile() -> *mut c_void;
        fn flockfile(f: *mut c_void);
        fn funlockfile(f: *mut c_void);
        fn fclose(f: *mut c_void) -> i32;
    }
    let src = "module t;\nimport std::io;\nfn int main() {\n    io::stdout().flush();\n    return 3;\n}\n";
    let prog = compile_source(src).expect("compile");
    assert_eq!(crate::Vm::new(prog.clone()).run().expect("VM failed"), 3);
    let held = unsafe { tmpfile() };
    assert!(!held.is_null(), "tmpfile");
    unsafe { flockfile(held) };
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let status = crate::jit_run(&prog, &[String::from("t")]);
        let _ = done.send(status.map_err(|e| alloc::format!("{e}")));
    });
    let status = ended.recv_timeout(std::time::Duration::from_secs(20));
    unsafe {
        funlockfile(held);
        fclose(held);
    }
    let status = status.expect("the flush waited on a stream the program does not own");
    assert_eq!(status, Ok(3));
}

#[test]
fn bundled_in_checks_every_constant_candidate_without_imports() {
    assert_eq!(
        run_all("fn int main() { if (@in(1, 1, 2)) return 0; return 1; }"),
        0
    );
    let src = r#"
        import std::io;
        enum Arch { ARM, AARCH64, X86 }
        fn int main() {
            $assert !@in(1);
            $assert !@in(3, 1, 2, );
            $assert @in(Arch.AARCH64, ARM, AARCH64);
            $assert @in(TIMEOUT, NO_MORE_ELEMENT, NOT_IMPLEMENTED, CAPACITY_EXCEEDED, TIMEOUT);
            return 0;
        }
    "#;
    assert_eq!(run_all(src), 0);
    for args in ["v, 1", "1, v", "1, 1, v", "1, true"] {
        let src = format!("fn bool test(int v) => @in({args});");
        compile_source(&src).expect_err(&src);
    }
}

#[test]
fn variadic_candidates_keep_the_callers_compile_time_bindings() {
    let src = r#"
        macro bool @forward($needle, ...) @const => @in($needle, ...$vaarg);
        fn int main() {
            var $i = 2;
            var $found = 4;
            var $needle = 5;
            $assert @in(2, $i, 9);
            $assert @in(4, $found);
            $assert !@in(1, $needle);
            $assert @forward(5, $i, $found, $needle);
            return $i + $found + $needle;
        }
    "#;
    assert_eq!(run_all(src), 11);
}

#[test]
fn bundled_builtin_inventory() {
    use alloc::collections::{BTreeMap, BTreeSet};
    use ast::TopDecl;
    use sema::{Visibility, has_attr, visibility_of};

    fn public_builtins(file: &ast::ModuleFile) -> BTreeSet<&str> {
        let mut names = BTreeSet::new();
        for section in &file.sections {
            for decl in &section.decls {
                let (name, attrs) = match decl {
                    TopDecl::FaultDef(d) => {
                        if visibility_of(&d.attrs, &section.attrs) == Visibility::Public {
                            for ((name, _), attrs) in d.names.iter().zip(&d.item_attrs) {
                                if visibility_of(attrs, &d.attrs) == Visibility::Public
                                    && (has_attr(attrs, "builtin") || has_attr(&d.attrs, "builtin"))
                                {
                                    names.insert(name.as_str());
                                }
                            }
                        }
                        continue;
                    }
                    TopDecl::Macro(d) => (&d.name, &d.attrs),
                    TopDecl::Fn(d) => (&d.name, &d.attrs),
                    TopDecl::Const(d) => (&d.name, &d.attrs),
                    TopDecl::GlobalVar(d) => (&d.name, &d.attrs),
                    TopDecl::Struct(d) => (&d.name, &d.attrs),
                    TopDecl::Bitstruct(d) => (&d.name, &d.attrs),
                    TopDecl::Enum(d) => (&d.name, &d.attrs),
                    TopDecl::Interface(d) => (&d.name, &d.attrs),
                    TopDecl::Alias(d) => (&d.name, &d.attrs),
                    TopDecl::Typedef(d) => (&d.name, &d.attrs),
                    _ => continue,
                };
                if has_attr(attrs, "builtin")
                    && visibility_of(attrs, &section.attrs) == Visibility::Public
                {
                    names.insert(name.as_str());
                }
            }
        }
        names
    }

    // Compare the header tokens, including defaults, parameter names and
    // attributes. The implementation and whitespace may differ.
    fn signatures<'a>(
        file: &'a ast::ModuleFile,
        source: &str,
        shared: &BTreeSet<&str>,
    ) -> BTreeMap<&'a str, Vec<TokenKind>> {
        let mut signatures = BTreeMap::new();
        for decl in file.sections.iter().flat_map(|s| &s.decls) {
            if let TopDecl::Macro(m) = decl
                && shared.contains(m.name.as_str())
                && has_attr(&m.attrs, "builtin")
            {
                let end = m.attrs.last().unwrap().span.end;
                let header = &source[m.span.start as usize..end as usize];
                let tokens = lex(header).unwrap().into_iter().map(|t| t.kind).collect();
                signatures.insert(m.name.as_str(), tokens);
            }
        }
        signatures
    }

    let documented = |row: &str| {
        include_str!("README.md")
            .lines()
            .filter(|line| line.starts_with(row))
            .flat_map(|line| line.split('`').skip(1).step_by(2))
            .collect::<BTreeSet<_>>()
    };
    let bundled = documented("| Bundled library |");
    let external = documented("| External library |");
    let compiler = documented("| Compiler |");
    let extra = documented("| badc only |");
    assert_eq!(compiler, BTreeSet::from(["bitcast"]));
    let all = &(&bundled | &external) | &compiler;
    assert_eq!(all.len(), 44, "public names in c3c 0.8.7's builtin.c3");
    let builtin = resolve_stdlib_units(&[])
        .into_iter()
        .find(|u| u.default_module == "std::core::builtin")
        .unwrap();
    let declared = public_builtins(&builtin.file);
    assert_eq!(&declared & &all, bundled);
    assert_eq!(&declared - &all, extra);
    assert!(external.is_disjoint(&declared));

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("demos/c3/src/lib/std/core/builtin.c3");
    if path.is_file() {
        let source = std::fs::read_to_string(path).unwrap();
        let reference = parse(&source).unwrap();
        let upstream = public_builtins(&reference);
        assert_eq!(
            all, upstream,
            "update the builtin inventory in src/c3/README.md"
        );
        let ours = stdlib::bundled_source(&builtin.file_name).unwrap();
        let shared = signatures(&reference, &source, &bundled);
        assert_eq!(shared.len(), 10);
        assert_eq!(signatures(&builtin.file, ours, &bundled), shared);
    }
}

/// A bare enum constant passed through `$vaarg` takes the enum type of the
/// value it is compared with, in folding and in `$defined`; a `$if` whose
/// condition does not fold is an error, not the `$else` branch.
#[test]
fn ct_if_folds_enum_constants_through_vaarg_and_refuses_a_non_constant() {
    let in_macro = "module t;\nenum Arch { ARM, AARCH64, X86 }\n\
        macro bool @in($needle, ...) @const\n{\n\
        $for var $x = 0; $x < $vaarg.len; $x++:\n\
        $assert $defined($needle == $vaarg[$x]) : \"not equatable\";\n\
        $if $needle == $vaarg[$x]: return true; $endif\n\
        $endfor\nreturn false;\n}\n";
    let run = alloc::format!(
        "{in_macro}fn int main()\n{{\n\
         $if @in(Arch.AARCH64, ARM, AARCH64):\n    return 1;\n$else\n    return 2;\n$endif\n}}\n"
    );
    assert_eq!(run_all(&run), 1);
    let mixed = alloc::format!(
        "{in_macro}fn int main()\n{{\n\
         $if @in(Arch.AARCH64, 1, 2):\n    return 1;\n$endif\n    return 2;\n}}\n"
    );
    let errs = compile_source(&mixed).expect_err("an enum compared with an int");
    assert!(
        errs.iter().any(|e| e.message.contains("not equatable")),
        "{errs:?}"
    );
    let runtime = "module t;\nfn int main()\n{\nint x = 1;\n$if x > 0:\n    return 1;\n\
                   $endif\n    return 2;\n}\n";
    let errs = compile_source(runtime).expect_err("a run-time `$if` condition");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("requires a compile time constant value")),
        "{errs:?}"
    );
}

/// Analyze `src` as module `main` for linux-x64 under `cfg`, with the warnings.
fn analyze_with(
    src: &str,
    cfg: &SemaConfig,
) -> (
    Result<hir::TypedProgram, Vec<C3Error>>,
    Vec<crate::diag::Diagnostic>,
) {
    let unit = SourceUnit {
        default_module: String::from("main"),
        file_name: String::from("main.c3"),
        external_only: false,
        is_stdlib: false,
        is_interface: false,
        file: parse(src).expect("parses"),
    };
    analyze_units_with_warnings(&[unit], crate::badc_codegen::target::Target::LinuxX64, cfg)
}

fn feature_config(set: &[&str], removed: &[&str]) -> SemaConfig {
    SemaConfig {
        features: set.iter().map(|s| String::from(*s)).collect(),
        removed_features: removed.iter().map(|s| String::from(*s)).collect(),
        ..SemaConfig::default()
    }
}

/// `$featdef NAME;` declares a feature `-D` sets; `$featdef NAME = expr;`
/// derives one from features joined by `!`, `&` and `|`, whatever the
/// order of the declarations.
#[test]
fn featdef_declares_features_and_derives_them_from_others() {
    let src = "$featdef D = A & B;\n$featdef A;\n$featdef B = !A | LINUX;\n\
               $featdef C = A & !LINUX;\n\
               fn void t() { $assert $feat(B); $assert !$feat(C); $assert $feat(A) == $feat(D); }\n";
    for set in [&[][..], &["A"][..]] {
        let (r, w) = analyze_with(src, &feature_config(set, &[]));
        r.unwrap_or_else(|e| panic!("{set:?}: {e:?}"));
        assert!(w.is_empty(), "{w:?}");
    }
    let (r, _) = analyze_with(
        "$featdef A;\nfn void t() { $assert !$feat(A); }\n",
        &feature_config(&[], &["A"]),
    );
    r.expect("-U of a declared feature");
}

#[test]
fn featdef_refuses_redeclarations_cycles_and_non_feature_terms() {
    for (src, set, removed, want) in [
        ("$featdef LINUX;", &[][..], &[][..], "is a built-in feature"),
        (
            "$featdef A;\n$featdef A = LINUX;",
            &[],
            &[],
            "may only be declared once",
        ),
        (
            "$featdef A = B;\n$featdef B = A;",
            &[],
            &[],
            "depends on itself",
        ),
        (
            "$featdef A = NOPE;",
            &[],
            &[],
            "'NOPE' is not a defined feature",
        ),
        (
            "$featdef A = true;",
            &[],
            &[],
            "may only refer to other features",
        ),
        (
            "$featdef A = LINUX && WIN32;",
            &[],
            &[],
            "Only feature names",
        ),
        (
            "$featdef A = LINUX;",
            &["A"],
            &[],
            "cannot be set with '-D'",
        ),
        (
            "$featdef A = LINUX;",
            &[],
            &["A"],
            "cannot be removed with '-U'",
        ),
        (
            "$if true:\n$featdef A;\n$endif",
            &[],
            &[],
            "only valid at the top level",
        ),
    ] {
        let (r, _) = analyze_with(src, &feature_config(set, removed));
        let errs = r.expect_err(src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
    for (src, want) in [
        ("fn void f() { $featdef A; }", "only valid at the top level"),
        ("$featdef a;", "Expected a feature name"),
        (
            "<* @require true *>\n$featdef A;",
            "Contracts are only used for",
        ),
        ("$featdef A;\nmodule m;", "auto-generated module"),
        (
            "fn bool f() => $feat(-LINUX);",
            "One or more feature names were expected",
        ),
        ("fn void f() @feat(env::LINUX) {}", "cannot have a path"),
        ("fn void f() @feat(linux) {}", "features are all uppercase"),
    ] {
        let errs = parse(src).expect_err(src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
}

/// Testing a feature nothing declares warns once per name, at the level
/// `-W` gives it; a `-D` naming no declared feature warns too, and a
/// library file's `$featdef` declares its feature for every program.
#[test]
fn undeclared_and_unknown_features_warn() {
    let src = "fn void t()\n{\n  $assert !$feat(UNDECLARED);\n  $assert !$feat(UNDECLARED);\n}\n";
    let located = SemaConfig {
        unit_line_maps: alloc::vec![LineMap::new(src)],
        unit_sources: alloc::vec![String::from(src)],
        ..SemaConfig::default()
    };
    let (r, w) = analyze_with(src, &located);
    r.expect("a warning only");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].code, crate::diag::Code::UNDECLARED_FEATURE);
    assert_eq!(w[0].loc.as_ref().map(|l| l.line), Some(3));
    let mut quiet = SemaConfig::default();
    quiet
        .diag
        .apply_option("-Wno-deprecated")
        .expect("an alias");
    assert!(analyze_with(src, &quiet).1.is_empty());
    let lib = SemaConfig {
        library_feature_defs: match &parse("$featdef UNDECLARED;").expect("parses").sections[0]
            .decls[0]
        {
            ast::TopDecl::FeatDef(fd) => alloc::vec![fd.clone()],
            d => panic!("{d:?}"),
        },
        ..SemaConfig::default()
    };
    assert!(analyze_with(src, &lib).1.is_empty());
    let (_, w) = analyze_with("fn void t() {}", &feature_config(&["NEVER_DECLARED"], &[]));
    assert!(
        w.len() == 1 && w[0].code == crate::diag::Code::UNKNOWN_FEATURE && w[0].loc.is_none(),
        "{w:?}"
    );
}

/// `lengthof` counts an untyped list's elements and does not look through
/// an `inline` member; `assert(...)` takes a trailing comma.
#[test]
fn lengthof_counts_untyped_lists_and_not_inline_members() {
    let src = "fn int main()\n{\n  $assert lengthof({ 1, 2, 3 }) == 3;\n  $assert lengthof({}) == 0;\n\
               assert(lengthof({ 4, 5 }) == 2, \"two\", );\n  return (int)lengthof({ 7, 8, 9, 10 });\n}\n";
    assert_eq!(run_all(src), 4);
    let errs = analyze("struct Foo { inline int[4] a; }\nfn usz f(Foo x) => lengthof(x);")
        .expect_err("an inline member");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("does not support lengthof")),
        "{errs:?}"
    );
}

/// `.ordinal` of an enum vector and `Enum::from_ordinal` of an integer
/// vector convert lane by lane; a constant lane out of range is refused.
#[test]
fn enum_vectors_convert_to_and_from_ordinals() {
    let src = "enum Foo { ABC, DEF, GHI, JKL }\nint[<3>] ords = { 1, 3, 2 };\n\
               fn int main()\n{\n  Foo[<3>] f = Foo::from_ordinal(ords);\n\
               int[<3>] o = f.ordinal;\n  const Foo[<2>] C = { DEF, GHI };\n\
               $assert C.ordinal == { 1, 2 };\n\
               $assert Foo::from_ordinal((int[<2>]){ 0, 3 }) == { ABC, JKL };\n\
               Foo[<3>] g = (Foo[<3>])ords;\n  int[<3>] p = (int[<3>])g;\n\
               return o[0] * 100 + o[1] * 10 + p[2];\n}\n";
    assert_eq!(run_all(src), 132);
    for (bad, want) in [
        (
            "Foo[<2>] f = Foo::from_ordinal((int[<2>]){ 1, 4 });",
            "exceeds the max ordinal",
        ),
        (
            "Foo[<2>] f = Foo::from_ordinal((int[<2>]){ -1, 0 });",
            "negative numbers",
        ),
        (
            "Foo[<2>] f = Foo::from_ordinal((float[<2>]){ 1, 0 });",
            "should be an integer",
        ),
        (
            "Foo[<2>] f = (Foo[<2>])(int[<2>]){ 1, 99 };",
            "The value '99' exceeds",
        ),
        (
            "Foo[<2>] f = (Foo[<2>])(char[<2>]){ [1] = 9 };",
            "The value '9' exceeds",
        ),
        (
            "Foo[<2>] f = (Foo[<2>])(int[<2>]){ -1, 0 };",
            "cannot yield a valid enum",
        ),
    ] {
        let src = alloc::format!("enum Foo {{ ABC, DEF, GHI, JKL }}\nfn void t() {{ {bad} }}\n");
        let errs = analyze(&src).expect_err(bad);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{bad}: {errs:?}"
        );
    }
}

/// The members of a generic group are instantiated together: inside an
/// instance, a call to a member whose parameters its arguments do not
/// determine takes the instance's.
#[test]
fn a_grouped_generic_call_takes_the_instance_parameters() {
    let src = "struct Box <Type> { Type v; }\nfn int width(int x) <Type> => x + (int)Type::size;\n\
               fn int Box.get(&self) => width(1);\n\
               fn int main() { Box{long} b; Box{short} s; return b.get() * 10 + s.get(); }\n";
    assert_eq!(run_all(src), 93);
}

/// An `@operator` argument is one operator; `float128` is an identifier.
#[test]
fn operator_arguments_are_one_operator_and_float128_is_a_name() {
    let errs = parse("struct Foo { int x; }\nfn int Foo.a(&self) @operator(&x) => 0;")
        .expect_err("an operand after the operator");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("requires an operator type argument")),
        "{errs:?}"
    );
    assert_eq!(
        run_all("fn int main() { int float128 = 3; return float128; }"),
        3
    );
}

/// `$defined` of a macro, by name or by module path, holds when the module
/// may call it, as for a function.
#[test]
fn defined_holds_for_a_macro_the_module_may_call() {
    let src = "module m;\nmacro int twice(x) => x * 2;\nmacro int hidden() @private => 1;\n\
               fn int f() => 1;\nmodule main;\nimport m;\nmacro int local_mac() => 7;\n\
               fn int main() => ($defined(m::twice) ? 1 : 0) + ($defined(local_mac) ? 2 : 0)\n\
               + ($defined(m::hidden) ? 4 : 0) + ($defined(m::absent) ? 8 : 0)\n\
               + ($defined(m::f) ? 16 : 0) + ($defined(m::twice, m::f) ? 32 : 0);\n";
    assert_eq!(run_all(src), 51);
}

/// A case condition that diverges ends the dispatch: no jump to the default
/// or the exit follows `case $$trap():`, and the cases before it still match.
#[test]
fn a_case_condition_that_diverges_ends_the_dispatch() {
    let src = r#"
        fn int pick(int x) {
            switch {
                case x == 1: return 5;
                case $$trap(): return 1;
                default: return 0;
            }
        }
        fn int main() { return pick(1); }
    "#;
    assert_eq!(run_all(src), 5);
}

/// `F~!!` unwraps an optional that holds the fault `F`, so it always panics:
/// it diverges and takes the type its context expects, also where a safe-mode
/// panic handler reports the fault.
#[test]
fn a_fault_made_an_optional_and_force_unwrapped_takes_the_expected_type() {
    let src = r#"
        module std::core::builtin;
        alias PanicFn = fn void(String msg, String file, String fun, uint line, String fmt, any[] args);
        fn void on_panic(String msg, String file, String fun, uint line, String fmt, any[] args) {}
        PanicFn panic = &on_panic;
        module test;
        faultdef BAD, WORST;
        fn int[3] never() { int[3] x = BAD~!!; return x; }
        fn bool differs(int a) { return a != BAD~!!; }
        fn int classify(fault f) {
            switch {
                case f == BAD: return 1;
                case WORST~!!: return 2;
                default: return 3;
            }
        }
        fn int main() { return classify(BAD); }
    "#;
    assert_eq!(run_all(src), 1);
}

#[test]
fn inferred_lambdas_need_a_function_pointer_context() {
    for sig in ["fn (x)", "fn int (x)", "fn (int x)"] {
        let src = format!("fn void f() {{ var op = {sig} => x + 1; }}");
        let errs = analyze(&src).expect_err(&src);
        assert_eq!(
            errs[0].message,
            "Inferred lambda expressions cannot be used unless the type can be determined."
        );
        assert_eq!(errs.len(), 1, "{errs:?}");
    }
    let head = "alias Op = fn long(long);";
    analyze(&format!("{head} fn void f() {{ Op op = fn (x) => x; }}")).expect("target signature");
    analyze("fn void f() { var op = fn int(int x) => x + 1; }").expect("explicit signature");
    let src = format!("{head} fn void f() {{ Op op = fn(x, y) => x + y; }}");
    let errors = analyze(&src).expect_err("parameter count");
    assert!(
        errors[0]
            .message
            .contains("doesn't match the required type")
    );
}

#[test]
fn an_interface_method_needs_a_receiver_to_supply_a_value() {
    let decl = "interface Ifc { fn int f(); }";
    for (expr, msg) in [
        ("Ifc.f", "A function name cannot be used as a value"),
        (
            "&Ifc.f",
            "You may not take the address of an interface method.",
        ),
    ] {
        let src = format!("{decl} fn bool test() => {expr} == null;");
        let errs = analyze(&src).expect_err(&src);
        assert!(errs[0].message.starts_with(msg), "{errs:?}");
        assert_eq!(errs.len(), 1, "{errs:?}");
    }
    analyze(&format!("{decl} alias Op = $Typeof(Ifc.f); fn int test(Ifc x) {{ $assert $defined(Ifc.f); return x.f(); }}")).expect("type query and call through a receiver");
}

#[test]
fn constset_reads_diagnose_the_value_once_in_declaration_order() {
    let forward = "Unable to properly resolve constset value, this can sometimes happen in recursive definitions.";
    let recursive = "Recursive resolution of expression.";
    for (members, value, msg) in [
        ("X = Y, Z = 1, Y = X", "Y", forward),
        ("P = 1, Q = R, R = 5", "R", forward),
        ("X = X", "X", recursive),
        ("X = Foo.X + 1", "Foo.X + 1", recursive),
        ("X = Foo.Y + 1, Y = Foo.X", "Foo.Y + 1", forward),
    ] {
        let src = format!("constdef Foo : int {{ {members} }}");
        let errors = analyze(&src).expect_err(&src);
        assert_eq!(errors.len(), 1, "{src}: {errors:?}");
        let err = &errors[0];
        assert_eq!(err.message, msg, "{src}");
        assert_eq!(&src[err.span.start as usize..err.span.end as usize], value);
        assert_eq!(
            err.span.start as usize,
            src.find(&format!("= {value}")).unwrap() + 2
        );
    }
}

#[test]
fn declarations_cannot_infer_an_element_type_from_an_untyped_list() {
    let msg = "The type of an untyped list cannot be inferred, you can try adding an explicit type to solve this.";
    for init in ["{ 1, 31 }", "{}", "make()"] {
        for decl in [
            format!("const L = {init};"),
            format!("fn void f() {{ const L = {init}; }}"),
        ] {
            let src = format!("macro make() => {{1, 31}}; {decl}");
            let errors = analyze(&src).expect_err(&src);
            assert_eq!(errors.len(), 1, "{src}: {errors:?}");
            assert_eq!(errors[0].message, msg, "{src}");
            let span = errors[0].span;
            assert_eq!(&src[span.start as usize..span.end as usize], init);
        }
    }
    analyze("macro make() => {1, 31}; const int[*] L = make(); const T = (int[*]){1, 31}; fn void f() { const int[*] K = {1, 31}; var $values = {1, 31}; }").expect("typed arrays and compile-time lists");
}

#[test]
fn macho_section_bounds_use_the_assembly_spelling() {
    use crate::badc_codegen::{mach_o_symbol_name, target::Target};
    let src = r#"
        extern int first @asmname("section$start$__DATA$__items");
        extern int limit @asmname("section$end$__DATA$__items");
        int item @section("__DATA,__items") @nostrip;
        fn int main() => (int)(&limit - &first);
    "#;
    let opts = CompileOptions::default()
        .with_target(Target::MacOSAarch64)
        .with_stdlib(false);
    let p = compile_source_with_options(src, &opts).expect("compile section references");
    assert!(
        p.symbols
            .iter()
            .any(|s| s.section_name.as_deref() == Some("__DATA,__items") && s.is_used)
    );
    for bound in ["section$start$__DATA$__items", "section$end$__DATA$__items"] {
        let wanted = mach_o_symbol_name(bound);
        assert!(p.symbols.iter().any(|s| s.name == wanted), "{bound}");
    }
}

#[test]
fn untypedlist_is_a_reserved_type_name() {
    for src in [
        "int untypedlist = 1;",
        "fn void f(){ int untypedlist = 1; }",
        "fn void f(int untypedlist) {}",
        "fn void untypedlist() {}",
        "macro untypedlist() => 1;",
        "struct Foo { int untypedlist; }",
    ] {
        let errors = parse(src).expect_err(src);
        assert_eq!(errors.len(), 1, "{src}: {errors:?}");
        assert_eq!(
            errors[0].span.start as usize,
            src.find("untypedlist").unwrap()
        );
    }
    analyze("fn void f() { untypedlist $x = {1, 2}; $assert $x.len == 2; }")
        .expect("the type is available for compile-time lists");
}

#[test]
fn type_properties_distinguish_builtin_and_user_defined_receivers() {
    for prop in ["cname", "is_anonymous", "is_nested", "tags", "is_generic"] {
        let src = format!("fn void f() {{ var $x = int::{prop}; }}");
        let errs = analyze(&src).expect_err(&src);
        assert_eq!(errs.len(), 1, "{src}: {errs:?}");
        let expected = match prop {
            "tags" => "'tags' is not defined for builtin types like 'int'.",
            "is_generic" => "A tag name must be given.",
            _ => "is not a valid property for 'int'",
        };
        assert!(errs[0].message.contains(expected), "{src}: {errs:?}");
    }
    analyze(
        r#"struct Row { int value; }
           fn void f() {
               $assert int::generic_qname == "";
               $assert int::generic_args.len == 0;
               $assert Row::generic_qname == "";
               $assert Row::generic_args.len == 0;
               $assert !Row::is_anonymous && !Row::is_nested;
               $assert $defined(Row::cname) && $defined(Row::tags);
               $assert !$defined(int::cname);
           }"#,
    )
    .expect("non-generic types have no type arguments");
}

#[test]
fn terminal_type_properties_require_an_applicable_receiver() {
    for source in [
        "alias Bad = int::inner;",
        "fn void f() { var $x = (int::\n inner); }",
    ] {
        let errors = analyze(source).expect_err(source);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].span.start as usize, source.find("inner").unwrap());
    }
    for member in ["typeid", "int"] {
        let source = format!("fn void f() {{ var $x = int.{member}; }}");
        let errors = parse(&source).expect_err(&source);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].message, "A type can't appear here.");
        assert_eq!(errors[0].span.start as usize, source.rfind(member).unwrap());
    }
    for (ty, prop) in [
        ("int", "inner"),
        ("int", "returns"),
        ("int", "type"),
        ("int", "base"),
        ("int", "sizeof"),
        ("int", "alignof"),
    ] {
        let src = format!("fn void f() {{ var $x = {ty}::{prop}; }}");
        let errors = analyze(&src).expect_err(&src);
        let expected = format!("'{prop}' is not a valid property for '{ty}'.");
        assert_eq!(errors.len(), 1, "{src}: {errors:?}");
        assert_eq!(errors[0].message, expected, "{src}");
        assert_eq!(errors[0].span.start as usize, src.find(prop).unwrap());
    }
    for stmt in ["int[2]::inner x;", "var $x = int[2]::inner::size;"] {
        let src = format!("fn void f() {{ {stmt} }}");
        analyze(&src).expect_err("a typeid property is a value");
    }
    analyze("alias Op = fn int(); alias Ret = Op::returns; alias Elem = int[2]::inner; fn void f() { var $x = int[2]::inner; var $y = Op::returns; }")
        .expect("array element and function return types");
}

#[test]
fn a_computed_type_property_supplies_a_generic_argument() {
    let src = "fn int width() <Type> => (int)Type::size; \
               fn int main() { int* ip; return width{$Typeof(ip)::inner}(); }";
    assert_eq!(run_all(src), 4);
}
