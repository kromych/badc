//! Compile-error / diagnostic tests. Each case feeds a small malformed
//! snippet through the full compiler and asserts the error contains the
//! expected substring (so we don't pin exact wording of line numbers).

use super::Compiler;
use crate::badc_codegen::asm::asm_symbol_spelling;

fn expect_compile_error(src: &str, needle: &str) {
    match Compiler::new(src.to_string()).compile() {
        Err(e) => {
            let msg = e.to_string();
            assert!(
                msg.contains(needle),
                "expected error containing {:?}, got {:?}",
                needle,
                msg,
            );
        }
        Ok(_) => panic!(
            "expected compile error containing {:?}, but compile succeeded",
            needle
        ),
    }
}

/// [`expect_compile_error`] for x86-64 Linux: the incomplete-enum rules the
/// PE targets relax, where MSVC completes an enum named before its
/// definition as `int`.
fn expect_compile_error_off_pe(src: &str, needle: &str) {
    let msg = match Compiler::with_target(src.to_string(), crate::Target::LinuxX64).compile() {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected a compile error containing {needle:?} for {src:?}"),
    };
    assert!(msg.contains(needle), "expected {needle:?}, got {msg:?}");
}

#[test]
fn empty_source_has_no_main() {
    expect_compile_error("", "main() not defined");
}

/// C99 6.10.3.4p3: a `#` in program text, one an expansion puts first on
/// a line included, is no directive; it is named, not skipped with the
/// rest of its line.
#[test]
fn a_hash_in_program_text_is_diagnosed() {
    for (src, spelling) in [
        ("int z = 1 # 2\n;\n", "`#`"),
        ("int z = 1 ## 2\n;\n", "`##`"),
        ("int w = 1 %: 2\n;\n", "`%:`"),
        ("#define H #\nH pragma pack(1)\n", "`#`"),
    ] {
        let src = alloc::format!("{src}int main(void) {{ return 0; }}\n");
        expect_compile_error(&src, &alloc::format!("stray {spelling} in program"));
    }
}

/// GNU C's cast to a union takes a member of the operand's own type,
/// signedness included, and yields a value: the union, a member of it and
/// a structure a call returns are no lvalue (C99 6.3.2.1p1, 6.5.2.3p3).
#[test]
fn a_cast_to_a_union_and_a_call_result_are_values() {
    let decls = "union IL { int i; long l; };\n\
                 union S { unsigned u; double d; };\n\
                 struct T { int i; };\n\
                 struct T f(void);\n";
    for (body, needle) in [
        (
            "union IL *p = &(union IL)x; return p != 0;",
            "bad address-of",
        ),
        ("(union IL)x = v;", "bad lvalue in assignment"),
        ("((union IL)x).i = 5;", "bad lvalue in assignment"),
        ("++((union IL)x).i;", "bad lvalue in pre-increment"),
        (
            "int *q = &((union IL)x).i; return q != 0;",
            "bad address-of",
        ),
        (
            "union S s = (union S)x; return s.u;",
            "invalid cast from `int` to `union S`",
        ),
        ("f().i = 5;", "bad lvalue in assignment"),
        ("struct T *t = &f(); return t != 0;", "bad address-of"),
        ("f() = f();", "bad lvalue in assignment"),
    ] {
        let src = format!(
            "{decls}int main(void) {{ int x = 1; union IL v = {{0}}; (void)v; {body} return 0; }}\n"
        );
        expect_compile_error(&src, needle);
    }
}

/// A member of a value is no lvalue (C99 6.5.2.3p3) for any store: a
/// bit-field, a 128-bit integer or a vector member, and a vector a call
/// returns, under `=`, `op=`, `++` and `--`.
#[test]
fn no_store_takes_a_member_of_a_value() {
    let decls = "typedef int v4 __attribute__((vector_size(16)));\n\
                 struct B { int m; unsigned bf : 3; __int128 w; v4 v; };\n\
                 union U { unsigned bf : 3; int i; };\n\
                 struct B g(void);\n\
                 v4 fv(void);\n";
    for (body, needle) in [
        ("g().bf = 1;", "bad lvalue in assignment"),
        ("g().bf += 1;", "bad lvalue in compound assignment"),
        ("++g().bf;", "bad lvalue in pre-increment"),
        ("g().bf--;", "bad lvalue in post-increment"),
        ("(g().bf)++;", "bad lvalue in post-increment"),
        ("(x ? b1 : b2).bf = 1;", "bad lvalue in assignment"),
        ("(0, b1).bf = 1;", "bad lvalue in assignment"),
        ("({ b1; }).bf = 1;", "bad lvalue in assignment"),
        ("(b1 = b2).bf = 1;", "bad lvalue in assignment"),
        ("((union U)x).bf = 1;", "bad lvalue in assignment"),
        ("g().w += 1;", "bad lvalue in compound assignment"),
        ("++g().w;", "bad lvalue in pre-increment"),
        ("g().v += w4;", "bad lvalue in compound assignment"),
        ("fv() += w4;", "bad lvalue in compound assignment"),
        ("fv() = w4;", "bad lvalue in assignment"),
    ] {
        let src = format!(
            "{decls}int main(void) {{ int x = 1; struct B b1 = {{0}}, b2 = {{0}}; \
             v4 w4 = {{0}}; (void)w4; {body} return 0; }}\n"
        );
        expect_compile_error(&src, needle);
    }
}

/// C11 6.7.5p2: no alignment specifier in the declaration of a bit-field,
/// whether it leads the member group or names one declarator of it; the
/// `aligned` attribute on a bit-field stays accepted.
#[test]
fn alignas_on_a_bit_field_is_diagnosed() {
    for (src, needle) in [
        (
            "struct S { _Alignas(8) int b : 4; };",
            "alignment specified for bit-field `b`",
        ),
        (
            "struct S { int _Alignas(8) b : 4; };",
            "alignment specified for bit-field `b`",
        ),
        (
            "struct S { _Alignas(8) int a, b : 4; };",
            "alignment specified for bit-field `b`",
        ),
        (
            "struct S { _Alignas(8) int : 4; int c; };",
            "alignment specified for an unnamed bit-field",
        ),
    ] {
        expect_compile_error(
            &alloc::format!("{src}\nint main(void) {{ return 0; }}"),
            needle,
        );
    }
    let ok = "struct S { _Alignas(8) int a; int b : 4 __attribute__((aligned(8))); };\n\
              int main(void) { return sizeof(struct S) != 16; }";
    assert!(Compiler::new(ok.to_string()).compile().is_ok());
}

/// GNU C requires the stack pointer to hold its value across an `asm`
/// statement: listing it as clobbered, or writing an output bound to it,
/// warns. A template that only names sp is a stack switch the frame
/// handling covers.
#[cfg(feature = "inline-asm")]
#[test]
fn an_asm_declared_to_change_sp_warns() {
    use crate::badc_codegen::Target;
    let warns = |body: &str, target: Target| {
        let src = alloc::format!("{body}\nint main(void) {{ return 0; }}\n");
        Compiler::with_options(src, target, crate::CompileOptions::default())
            .compile()
            .expect("compile")
            .warnings
            .iter()
            .any(|w| w.code == crate::badc_codegen::diag::Code::INLINE_ASM)
    };
    let (a64, x64) = (Target::LinuxAarch64, Target::LinuxX64);
    for name in ["sp", "#wsp", "31", "63", "077"] {
        let body = alloc::format!(
            "void f(void) {{ __asm__ volatile(\"sub sp, sp, #64\" ::: \"{name}\"); }}"
        );
        assert!(warns(&body, a64), "{name}");
    }
    for name in ["rsp", "%esp", "7"] {
        let body = alloc::format!(
            "void f(void) {{ __asm__ volatile(\"subq $64, %%rsp\" ::: \"{name}\"); }}"
        );
        assert!(warns(&body, x64), "{name}");
    }
    assert!(warns(
        "void f(void) { register void *sp __asm__(\"rsp\");\n\
         __asm__ volatile(\"sub $16, %0\" : \"=r\"(sp)); }",
        x64
    ));
    assert!(!warns(
        "void f(void *p) { __asm__ volatile(\"mov sp, %0\" : : \"r\"(p)); }",
        a64
    ));
    // The warning names the statement's first line.
    let src = "void f(void) {\n  __asm__ volatile(\"sub sp, sp, #64\"\n    \"\"\n    ::: \"sp\");\n}\n\
               int main(void) { return 0; }\n";
    let lines: Vec<u32> = Compiler::with_options(src.to_string(), a64, Default::default())
        .compile()
        .expect("compile")
        .warnings
        .iter()
        .filter(|w| w.code == crate::badc_codegen::diag::Code::INLINE_ASM)
        .filter_map(|w| w.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [2]);
}

#[test]
fn overaligned_automatic_beside_a_vla_compiles() {
    // The realigned region (alignment above 16) and a variable-length array
    // (C99 6.7.6.2) share a frame: the region is addressed from a base
    // register while sp moves.
    Compiler::new(
        "int use(void *, void *);\n\
         int f(int n) { int v[n]; _Alignas(32) char c[32]; return use(v, c); }\n\
         int main(void) { return 0; }"
            .to_string(),
    )
    .compile()
    .expect("32-aligned automatic and VLA share a frame");
    // An alignment of exactly 16 is met at a static frame offset, so it
    // coexists with a VLA; a VLA whose own element needs 16 is met by the
    // 16-byte-rounded sp carve.
    Compiler::new(
        "int use(void *, void *);\n\
         int f(int n) { int v[n]; _Alignas(16) char c[16]; return use(v, c); }\n\
         int g(int n) { __int128 w[n]; w[0] = n; return (int)(long)w[0]; }\n\
         int main(void) { return g(1) - 1; }"
            .to_string(),
    )
    .compile()
    .expect("16-aligned automatic and VLA share a frame");
    // A VLA aligned above 16 rounds its base up within its own allocation.
    Compiler::new(
        "int use(void *);\n\
         int f(int n) { _Alignas(32) char v[n]; return use(v); }\n\
         int main(void) { return 0; }"
            .to_string(),
    )
    .compile()
    .expect("32-aligned VLA");
}

#[test]
fn overaligned_automatic_above_cap_is_rejected() {
    // An automatic object's alignment above the 8-byte frame slot is honored by
    // realigning the stack in the prologue (C11 6.7.5), up to a one-page cap. A
    // request past the cap must use static storage rather than a page-sized
    // frame slack.
    expect_compile_error(
        "int main(void) { int __attribute__((aligned(8192))) a; return (int)(long)&a; }",
        "exceeds the maximum for an automatic object",
    );
    // A non-power-of-two request is a diagnostic (C11 6.7.5 requires a power
    // of two).
    expect_compile_error(
        "int main(void) { int __attribute__((aligned(48))) a; return (int)(long)&a; }",
        "not a power of two",
    );
}

#[test]
fn thread_local_alignment_follows_the_loader() {
    // The ELF image carries the objects' alignment in `PT_TLS`, so any
    // power of two is placed; dyld and the Windows loader allocate the
    // block from the heap, a 16-byte boundary.
    use crate::badc_codegen::Target;
    let src = "typedef struct __attribute__((aligned(32))) { long a, b, c, d; } S32;\n\
               _Thread_local S32 w; _Thread_local _Alignas(16) int x;\n\
               int main(void) { w.a = 1; x = 2; return w.a + x; }";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        assert_eq!(program.tls_align, 32, "{target:?}");
    }
    for target in [
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let err = Compiler::with_target(src.to_string(), target)
            .compile()
            .err()
            .unwrap_or_else(|| panic!("{target:?}: a 32-byte thread-local must be rejected"));
        assert!(
            err.to_string().contains("16-byte boundary"),
            "{target:?}: {err}"
        );
        let ok = "_Thread_local _Alignas(16) int x; int main(void) { x = 2; return x; }";
        let program = Compiler::with_target(ok.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        assert_eq!(program.tls_align, 16, "{target:?}");
    }
}

#[test]
fn static_alignment_follows_the_loader() {
    // C11 6.7.5p3: an alignment the loaded image cannot keep is diagnosed:
    // past 64 KiB, and on Mach-O, which slides by 16 KiB pages, past that.
    use crate::badc_codegen::Target;
    let sources = |align: usize| {
        let s = format!("struct S {{ _Alignas({align}) char c; }};\n");
        [
            format!("_Alignas({align}) char g[4]; int main(void) {{ return g[0]; }}"),
            format!("{s}struct S t; int main(void) {{ return t.c; }}"),
            format!("int main(void) {{ static _Alignas({align}) char s[4]; return s[0]; }}"),
            format!("{s}struct S *p = &(struct S){{1}}; int main(void) {{ return p->c; }}"),
        ]
    };
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        for src in sources(65536) {
            let program = Compiler::with_target(src.clone(), target)
                .compile()
                .unwrap_or_else(|e| panic!("{target:?}: {src}: {e}"));
            assert_eq!(program.data_align, 65536, "{target:?}: {src}");
            assert!(program.image_align_error.is_none(), "{target:?}: {src}");
        }
    }
    for src in sources(16384) {
        let program = Compiler::with_target(src.clone(), Target::MacOSAarch64)
            .compile()
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        assert_eq!(program.data_align, 16384, "{src}");
        assert!(program.image_align_error.is_none(), "{src}");
    }
    for src in sources(32768) {
        let program = Compiler::with_target(src.clone(), Target::MacOSAarch64)
            .compile()
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        let err = program
            .image_align_error
            .unwrap_or_else(|| panic!("a 32 KiB alignment must be held for an image: {src}"));
        assert!(
            err.to_string()
                .contains("exceeds the 16384-byte boundary a Mach-O image keeps at load"),
            "{src}: {err}"
        );
    }
}

#[test]
fn an_extern_declaration_waits_for_the_definitions_alignment_check() {
    // C99 6.9.2: a declaration without an initializer defines nothing, so an
    // alignment past what the Mach-O image keeps is diagnosed at the
    // definition and the declaration places no storage the image would hold.
    use crate::badc_codegen::Target;
    let s = "struct S { _Alignas(32768) char c; };\n\
             struct T { _Alignas(32) char c; };\n";
    for decl in [
        "extern struct S never_defined;\nint main(void) { return 0; }",
        "extern struct S tbl[];\nint main(void) { return 0; }",
        "extern _Thread_local struct T tl;\nint main(void) { return 0; }",
        "extern struct S named;\nint main(void) { return named.c; }",
    ] {
        let src = format!("{s}{decl}");
        let program = Compiler::with_target(src.clone(), Target::MacOSAarch64)
            .compile()
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        assert!(program.data_align < 32768, "{src}: {}", program.data_align);
        assert!(program.image_align_error.is_none(), "{src}");
    }
    let src = format!("{s}extern struct S x;\nstruct S x;\nint main(void) {{ return x.c; }}");
    let program = Compiler::with_target(src.clone(), Target::MacOSAarch64)
        .compile()
        .unwrap_or_else(|e| panic!("{src}: {e}"));
    let err = program
        .image_align_error
        .unwrap_or_else(|| panic!("the definition must be held for an image: {src}"));
    assert!(
        err.to_string().contains("exceeds the 16384-byte boundary"),
        "{err}"
    );
}

#[test]
fn overaligned_automatic_is_realigned() {
    use crate::badc_codegen::Target;
    // An over-aligned automatic object -- an explicit declarator request or
    // one inherited from an over-aligned type -- is now placed on its
    // boundary rather than rejected. Both shapes compile.
    Compiler::with_target(
        "int main(void) { int __attribute__((aligned(64))) a; a = 1; return (int)((long)&a & 63); }"
            .to_string(),
        Target::LinuxX64,
    )
    .compile()
    .expect("aligned(64) automatic compiles");
    Compiler::with_target(
        "struct __attribute__((aligned(64))) S { int x; };\n\
         int main(void) { struct S a; a.x = 1; return (int)((long)&a.x & 63); }"
            .to_string(),
        Target::LinuxAarch64,
    )
    .compile()
    .expect("over-aligned struct automatic compiles");
}

#[test]
fn source_with_only_a_global_has_no_main() {
    expect_compile_error("int x;", "main() not defined");
}

#[test]
fn bare_return_in_non_void_function_is_rejected() {
    // C23 6.8.6.4 + current toolchains: `return;` with no value in a
    // function returning non-void. C99 leaves the value indeterminate
    // (6.9.1p12).
    expect_compile_error(
        "int f(int x) { if (x) return x; return; } int main(void) { return f(0); }",
        "`return` with no value in a function returning non-void",
    );
}

#[test]
fn bare_return_in_void_function_is_allowed() {
    // The converse stays legal: `return;` in a `void` function.
    Compiler::new(
        "void g(int x) { if (x) return; } int main(void) { g(1); return 0; }".to_string(),
    )
    .compile()
    .expect("bare return in a void function must compile");
}

#[test]
fn block_scope_array_and_vector_typedef_keep_dimension() {
    // A block-scope array or vector typedef must keep its dimension across
    // several declarations. The dimension used to be dropped after the first
    // use: `A4 a = {..}` compiled but a following `A4 b = {..}` saw a scalar
    // (the file-scope path preserved it; the block-scope path did not).
    Compiler::new(
        "int main(void) { \
             typedef int A4[4]; A4 a = {1, 2, 3, 4}; A4 b = {5, 6, 7, 8}; \
             typedef int v4 __attribute__((vector_size(16))); \
             v4 x = {1, 2, 3, 4}; v4 y = {5, 6, 7, 8}; \
             return a[0] + b[0] + ((int *) &x)[0] + ((int *) &y)[0]; }"
            .to_string(),
    )
    .compile()
    .expect("block-scope array / vector typedefs must keep their dimension across decls");
}

/// An element or member of vector type takes one whole-vector expression,
/// a cast to the vector type among them: `(v2)a` is a cast (C99 6.5.4),
/// not a compound literal, since no `{` follows its `)`, and the value
/// fills the vector rather than eliding into its lanes; `(v2){...}` stays
/// a compound literal.
#[test]
fn a_cast_initializes_a_vector_element_or_member_whole() {
    let src = "typedef long long v2 __attribute__((vector_size(16)));\n\
        int main(void) {\n\
            v2 a = {3, -4};\n\
            v2 b[2] = {(v2)a, ((v2){5, 6})};\n\
            struct { int k; v2 x; } s = {7, (v2)a};\n\
            struct { v2 x; } t = {(v2)(a + a)};\n\
            return b[0][1] == -4 && b[1][0] == 5 && s.k == 7 && s.x[0] == 3\n\
                && t.x[1] == -8 ? 0 : 1;\n\
        }\n";
    for optimize in [false, true] {
        let opts = crate::CompileOptions::default().with_optimize(optimize);
        let program = Compiler::with_options(src.to_string(), crate::Target::LinuxX64, opts)
            .compile()
            .expect("compile");
        assert_eq!(
            crate::Vm::new(program).run().expect("run"),
            0,
            "optimize={optimize}"
        );
    }
}

/// Prefix declaring the vector typedefs the operand-rule tests operate on.
const VEC_DECLS: &str = "typedef __attribute__((vector_size(16))) unsigned char u8x16; \
     typedef __attribute__((vector_size(8))) unsigned char u8x8; \
     typedef __attribute__((vector_size(16))) unsigned int u32x4; \
     typedef __attribute__((vector_size(16))) int i32x4; \
     typedef __attribute__((vector_size(16))) float f32x4; \
     u8x16 a; u8x8 h; u32x4 u4; i32x4 i4; f32x4 e; int n;";

fn expect_vector_error(body: &str, needle: &str) {
    expect_compile_error(&alloc::format!("{VEC_DECLS} {body}"), needle);
}

#[test]
fn vector_comparison_operand_mismatches_are_rejected() {
    // The comparisons take the arithmetic operand rule: same byte width
    // and element width and kind, or a broadcast scalar. A mismatched
    // pair rejects with the operator's name.
    expect_vector_error(
        "int main(void) { u8x8 q = h; return (a == q)[0]; }",
        "invalid operands to binary `==`",
    );
    expect_vector_error(
        "int main(void) { return (i4 < e)[0]; }",
        "invalid operands to binary `<`",
    );
    expect_vector_error(
        "int main(void) { return (a > u4)[0]; }",
        "invalid operands to binary `>`",
    );
}

#[test]
fn vector_logical_operators_are_rejected() {
    // C99 6.5.3.3p1 / 6.5.13: `!`, `&&` and `||` need a scalar operand, and
    // the extension does not extend them to a vector. `!v` used to compare
    // the vector's address against zero.
    expect_vector_error(
        "int main(void) { return !a; }",
        "operand of unary `!` has type",
    );
    expect_vector_error(
        "int main(void) { return a && n; }",
        "invalid operands to binary `&&`",
    );
}

#[test]
fn vector_operand_shape_mismatches_are_rejected() {
    // Two vector operands must agree on byte width and on element width and
    // kind; a pointer is not a broadcast scalar, and an integer-element
    // vector does not take a floating scalar.
    expect_vector_error(
        "int main(void) { u8x8 q = h; u8x16 r = a + q; return r[0]; }",
        "invalid operands to binary `+`",
    );
    expect_vector_error(
        "int main(void) { i32x4 r = i4 + e; return r[0]; }",
        "invalid operands to binary `+`",
    );
    expect_vector_error(
        "int main(void) { i32x4 r = i4 * 2.5; return r[0]; }",
        "invalid operands to binary `*`",
    );
    expect_vector_error(
        "int main(void) { char *p = 0; u8x16 r = a + p; return r[0]; }",
        "invalid operands to binary `+`",
    );
    expect_vector_error(
        "int main(void) { u8x16 v = a; v += h; return v[0]; }",
        "invalid operands to vector compound `+=`",
    );
    // Same byte width, different element width: the bitwise operators used
    // to admit this pair because the chunked lowering only needed the byte
    // count, but it is not a legal operand pair.
    expect_vector_error(
        "int main(void) { u8x16 r = a ^ u4; return r[0]; }",
        "invalid operands to binary `^`",
    );
}

#[test]
fn vector_of_float_rejects_the_integer_only_operators() {
    // `%`, the bitwise operators and the shifts are not defined on a
    // floating-element vector.
    expect_vector_error(
        "int main(void) { f32x4 r = e % e; return (int) r[0]; }",
        "invalid operands to binary `%`",
    );
    expect_vector_error(
        "int main(void) { f32x4 r = e & e; return (int) r[0]; }",
        "invalid operands to binary `&`",
    );
    expect_vector_error(
        "int main(void) { f32x4 r = e << 1; return (int) r[0]; }",
        "invalid operands to binary `<<`",
    );
    expect_vector_error(
        "int main(void) { f32x4 r = ~e; return (int) r[0]; }",
        "invalid operand to unary `~` (vector of float)",
    );
    expect_vector_error(
        "int main(void) { f32x4 v = e; v %= e; return (int) v[0]; }",
        "invalid operands to vector compound `%=`",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_memory_operand_rvalue_is_rejected() {
    // A memory (`"m"`) operand is reached through its address, so it must be an
    // lvalue. An rvalue (here a call result) is not directly addressable; the
    // compiler must reject it, not reach the address path as an internal error.
    expect_compile_error(
        "int g(void); \
         int main(void) { int r = 0; __asm__(\"mov %1, %0\" : \"=r\"(r) : \"m\"(g())); return r; }",
        "not directly addressable",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_register_pair_operand_rvalue_is_rejected() {
    // An rvalue memory operand is refused in the register-pair templates too.
    expect_compile_error(
        "typedef struct { long lo, hi; } pair; pair g(void); \
         int main(void) { long lo, hi; \
           __asm__(\"ldp %0, %1, %2\" : \"=r\"(lo), \"=r\"(hi) : \"m\"(g())); \
           return lo + hi; }",
        "not directly addressable",
    );
    for operand in ["arr[1] + 0", "x + 1"] {
        let src = alloc::format!(
            "long arr[4]; int main(void) {{ long v, x = 5; \
               __asm__(\"ldr %0, %1\" : \"=r\"(v) : \"m\"({operand})); return (int)v; }}"
        );
        expect_compile_error(&src, "not directly addressable");
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_output_operand_rvalue_is_rejected() {
    // An output operand names where the result is written, so an rvalue output
    // is likewise rejected with a diagnostic rather than an internal error.
    expect_compile_error(
        "int g(void); int main(void) { __asm__(\"mov %%eax, %0\" : \"=m\"(g())); return 0; }",
        "output operand must be an lvalue",
    );
}

#[test]
fn call_through_pointer_to_array_of_function_pointers_yields_the_return_type() {
    // `(*pp)[1]` and `pe[1]` reach the function pointer (C99 6.5.2.1p2),
    // so the call's result is the struct pointer the function returns: an
    // operand of `!=` and `->`, not an aggregate.
    super::compile_str_bare(
        "struct T { int a; };\n\
         typedef struct T *sel_t(int, int);\n\
         static sel_t *arr[3];\n\
         int f(void) { sel_t *(*pp)[3] = &arr; return (*pp)[1](2, 1) != 0; }\n\
         int g(void) { sel_t **pe = arr; return pe[1](2, 1)->a + (*pe[0])(1, 1)->a; }\n\
         int main(void) { return 0; }",
    );
}

#[test]
fn function_pointer_initializer_over_a_prototype_is_quiet() {
    // C99 6.7p7: a prototype declares the function; the definition may
    // live in another unit, so its address in a file-scope initializer
    // is an ordinary undefined symbol the link resolves.
    let prog = super::compile_str_bare_with_diags(
        "int f(int); int (*p)(int) = f; int main(void) { return p != 0 ? 0 : 1; }",
        &["all"],
    );
    assert!(
        !prog
            .warnings
            .iter()
            .any(|w| w.code == crate::badc_codegen::diag::Code::UNDEFINED_FUNCTION),
        "a declared function needs no undefined-function warning, got {:?}",
        prog.warnings,
    );
}

#[test]
fn function_pointer_initializer_over_an_undefined_static_warns() {
    // Internal linkage means no other unit can supply the definition,
    // so the reference cannot be resolved anywhere.
    let prog = super::compile_str_bare_with_diags(
        "static int f(int); int (*p)(int) = f; int main(void) { return 0; }",
        &["all"],
    );
    assert!(
        prog.warnings
            .iter()
            .any(|w| w.code == crate::badc_codegen::diag::Code::UNDEFINED_FUNCTION),
        "expected an undefined-function warning, got {:?}",
        prog.warnings,
    );
}

#[test]
fn fall_off_end_of_non_void_function_warns() {
    // C99 6.9.1p12: control reaching the closing brace of a
    // value-returning function with no `return value;` leaves the value
    // indeterminate. This is undefined behavior if the result is used,
    // not a constraint violation, so it is a warning and the codegen
    // synthesizes a `return 0`.
    let prog = super::compile_str_bare_with_diags(
        "int f(int x) { if (x) return x; } int main(void) { return f(1); }",
        &["all"],
    );
    assert!(
        prog.warnings.iter().any(|w| w
            .to_string()
            .contains("control reaches end of non-void function")),
        "expected a fall-off-end warning, got {:?}",
        prog.warnings,
    );
}

#[test]
fn fall_off_end_with_both_if_arms_returning_is_allowed() {
    // Every path returns, so control cannot reach the end.
    Compiler::new(
        "int f(int x) { if (x) return 1; else return 0; } \
         int main(void) { return f(1); }"
            .to_string(),
    )
    .compile()
    .expect("a function whose if/else both return must compile");
}

#[test]
fn fall_off_end_after_noreturn_call_is_allowed() {
    // A call to a `_Noreturn` function does not reach its continuation,
    // so a function whose last statement is such a call does not fall
    // off its end.
    Compiler::new(
        "_Noreturn void die(void); \
         int f(int x) { if (x) return x; die(); } \
         int main(void) { return f(1); }"
            .to_string(),
    )
    .compile()
    .expect("a function ending in a _Noreturn call must compile");
}

#[test]
fn fall_off_end_of_infinite_loop_is_allowed() {
    // `for (;;)` with no break never reaches the end.
    Compiler::new("int f(void) { for (;;) { } } int main(void) { f(); return 0; }".to_string())
        .compile()
        .expect("a function whose body is an infinite loop must compile");
}

#[test]
fn fall_off_end_of_main_is_allowed() {
    // C99 5.1.2.2.3: `main` returns 0 by default, so it is exempt.
    Compiler::new("int main(void) { }".to_string())
        .compile()
        .expect("main may fall off its end");
}

#[test]
fn missing_semicolon_after_statement() {
    expect_compile_error(
        "int main() { int a; a = 1 return a; }",
        "semicolon expected",
    );
}

#[test]
fn keyword_or_literal_after_operand_is_a_syntax_error() {
    for src in [
        "int f(int x) { return x .0; }",
        "int f(int x) { return x sizeof(int); }",
        "int f(int x) { return x 'a'; }",
        "int f(int x) { return x do; }",
    ] {
        expect_compile_error(src, "[B2020] [syntax]");
    }
}

#[test]
fn duplicate_global_definition() {
    // Two defining declarations -- both have an initializer -- must
    // fail. The tentative-definition merge (`int x; int x = 5;`) is
    // now allowed; only an actual redefinition with conflicting
    // initializers trips the duplicate check.
    expect_compile_error(
        "int x = 1; int x = 2; int main() { return 0; }",
        "duplicate global definition",
    );
}

#[test]
fn prototype_after_definition_at_pc_zero() {
    // A prototype following a function definition used to
    // clobber the symbol's val (= ent_pc) when val happened
    // to be 0 -- exactly the case for the *first* function in
    // the source. The reset would point every later call site
    // at the buffer's current pc, sending the call to a stale
    // address. Pin the fix.
    let src = "int foo_fn(int x) { return x + 1; } \
               int foo_fn(int x); \
               int main() { return foo_fn(41); }";
    let prog = crate::c5::Compiler::new(src.to_string()).compile().unwrap();
    let vm_result = crate::badc_backend::Vm::new(prog).run().unwrap();
    assert_eq!(vm_result, 42);
}

#[test]
fn undeclared_identifier_in_initializer_errors() {
    // C99 6.5.1: an identifier must be declared before use. An undeclared
    // identifier as an initializer element (a missing header or a typo) is
    // rejected, not bound to a placeholder that resolves to a silent zero.
    let src = "typedef void (*fp)(void); fp t[] = { undeclared_xyz }; int main(void) { return 0; }";
    let err = crate::c5::Compiler::new(src.to_string()).compile();
    assert!(
        err.is_err(),
        "expected a compile error for the undeclared initializer element",
    );
    // A function declared by a prior prototype and defined later in the same
    // unit is a valid forward reference (C99 6.7p7) and compiles silently.
    let ok = "typedef int (*fp)(void); int fwd(void); fp t[] = { fwd }; \
              int fwd(void) { return 0; } int main(void) { return 0; }";
    let prog = crate::c5::Compiler::new(ok.to_string()).compile().unwrap();
    assert!(
        prog.warnings.is_empty(),
        "valid forward reference should be silent, got {:?}",
        prog.warnings,
    );
}

#[test]
fn tentative_definition_merge() {
    // `int x;` + `int x = 5;` -- the prior declaration is tentative
    // (no initializer); the second one supplies the initializer.
    // Allowed by C11 6.9.2; amalgamated translation units rely
    // on this when each `#include`-ed unit re-emits the same
    // tentative-then-defined globals.
    let src = "int x; int x = 5; int main() { return x; }";
    let prog = crate::c5::Compiler::new(src.to_string()).compile().unwrap();
    let vm_result = crate::badc_backend::Vm::new(prog).run().unwrap();
    assert_eq!(vm_result, 5);
}

#[test]
fn duplicate_parameter_definition() {
    expect_compile_error(
        "int f(int a, int a) { return a; } int main() { return 0; }",
        "duplicate parameter definition",
    );
}

#[test]
fn undefined_variable_used_in_expression() {
    expect_compile_error(
        "int main() { return missing; }",
        "undefined variable missing",
    );
}

/// A probe that is parsed again stages nothing that survives it: the
/// literal an initializer pre-scan or a `sizeof` operand probe lexes is
/// staged by the parse that keeps it, not by the probe as well.
#[test]
fn a_probed_literal_is_staged_by_the_parse_alone() {
    let src = "int g(void) { const char *a[] = { \"scanned-element\" }; return a[0][0]; }\n\
               struct S { int n; const char *c; };\n\
               int h(void) { struct S s = { 1, \"struct-element\" }; return s.c[0]; }\n\
               unsigned long f(void) { return sizeof(\"probed-operand\"); }\n\
               static char pc[12] = (\"paren-chars\");\n\
               static char pd[12] = \"plain-chars\";\n\
               static const char *tp = (\"trailing-op\") + 1;\n\
               int cp(int v) { return __builtin_constant_p(*\"constant-p-lit\" + v); }\n\
               int main(void) { return 0; }\n";
    let program = Compiler::new(src.into()).compile().expect("compile");
    let count = |t: &[u8]| program.data.windows(t.len()).filter(|w| *w == t).count();
    assert_eq!(count(b"scanned-element"), 1);
    assert_eq!(count(b"struct-element"), 1);
    assert!(count(b"probed-operand") <= 1);
    // A parenthesized string initializes an array as the plain one does.
    assert_eq!(count(b"paren-chars"), count(b"plain-chars"));
    assert_eq!(count(b"trailing-op"), 1);
    assert_eq!(count(b"constant-p-lit"), 1);
}

/// A `__builtin_constant_p` operand in a constant expression is folded and
/// not evaluated: the literals and compound literals the fold and the skip
/// past it read, its first token's included, stage no storage.
#[test]
fn a_constant_p_operand_stages_no_storage() {
    let src = "_Static_assert(__builtin_constant_p(\"cp-operand-one\"), \"m\");\n\
               int k = __builtin_constant_p((int[]){1, 2}[0]) + __builtin_constant_p(*\"cp-operand-two\" + 1);\n\
               int main(void) { return k - 1; }\n";
    let program = Compiler::new(src.into()).compile().expect("compile");
    for lit in ["cp-operand-one", "cp-operand-two"] {
        let found = program.data.windows(lit.len()).any(|w| w == lit.as_bytes());
        assert!(!found, "`{lit}` staged");
    }
    assert_eq!(crate::badc_backend::Vm::new(program).run().unwrap(), 0);
}

/// A tag an initializer defines -- in a compound literal's or a cast's type
/// name, or in a statement expression -- is read twice when a pre-scan
/// rewinds: the second reading is the entity the first made (C99 6.7.2.3),
/// so the definition is not a redefinition and the `__auto_type` object
/// and its initializer have one type.
#[test]
fn a_tag_a_pre_scan_defined_is_one_entity() {
    let src = "int f(int x) {\n\
                   __auto_type t = (struct P { int a; }){ x }.a;\n\
                   __auto_type s = (struct P2 { int a; }){ x };\n\
                   struct P2 q = s;\n\
                   __auto_type e = (enum Q { QA = 3, QB }) x + QB;\n\
                   int a[] = { 1, (enum S { SA = 7 }) SA };\n\
                   __auto_type v = ({ struct T { struct U { int b; } u; enum { TA = 5 } k; } \
                                      w = { { x }, TA }; w; });\n\
                   __auto_type an = (struct { int z; }){ 2 };\n\
                   return t + q.a + e + a[1] + SA + v.u.b + v.k + an.z;\n\
               }\n\
               int main(void) { return f(1) == 29 ? 0 : 1; }\n";
    let program = Compiler::new(src.into()).compile().expect("compile");
    assert_eq!(crate::badc_backend::Vm::new(program).run().unwrap(), 0);
}

/// An enumeration a pre-scan read in a statement expression whose scope then
/// closed is read again into the same type: the `__auto_type` object and its
/// value convert between no two enumerated types.
#[test]
fn an_enumeration_a_pre_scan_defined_is_one_type() {
    let src = "#pragma GCC diagnostic warning \"-Wenum-conversion\"\n\
               int f(int x) {\n\
                   __auto_type v = ({ enum E { EA = 4, EB } e = x ? EA : EB; e; });\n\
                   return (int)v;\n\
               }\n\
               int main(void) { return f(1) == 4 && f(0) == 5 ? 0 : 1; }\n";
    let program = Compiler::new(src.into()).compile().expect("compile");
    let warned: Vec<String> = program.warnings.iter().map(|w| w.to_string()).collect();
    assert!(!warned.iter().any(|w| w.contains("[B3017]")), "{warned:?}");
    assert_eq!(crate::badc_backend::Vm::new(program).run().unwrap(), 0);
}

/// A label and a jump in a statement expression that a pre-scan parses and
/// rewinds -- the `__auto_type` type probe, the unsized array's element
/// count -- are the real parse's alone: C99 6.8.1p3 sees each label
/// defined once, and the computed `goto` reaches only its own labels.
#[test]
fn a_pre_scan_leaves_no_label_behind() {
    let src = "int f(int x) {\n\
                   __auto_type v = ({ int r = x; if (r) goto out; r = 2; out: r; });\n\
                   int a[] = { 1, ({ int s = x; if (s) goto done; s = 5; done: s; }) };\n\
                   __auto_type w = ({ void *p = x ? &&yes : &&no; goto *p; yes: 7; no: 8; });\n\
                   return v * 100 + a[1] * 10 + w;\n\
               }\n\
               int main(void) { return f(3) == 338 && f(0) == 258 ? 0 : 1; }\n";
    let program = Compiler::new(src.into()).compile().expect("compile");
    assert_eq!(crate::badc_backend::Vm::new(program).run().unwrap(), 0);
}

/// The `__auto_type` pre-scan parses the initializer to learn its type
/// and rewinds: a `static _Thread_local` object its statement expression
/// defines is the real parse's alone, once in the template, named as if
/// the pre-scan had not run.
#[test]
fn an_auto_type_pre_scan_leaves_no_object_behind() {
    let src = "int main(void) {\n\
                   __auto_type n = ({ static _Thread_local int t = 7; t; });\n\
                   int a[] = { 1, ({ static _Thread_local int u = 9; u; }) };\n\
                   return n + a[1];\n\
               }\n";
    let program = Compiler::new(src.into()).compile().expect("compile");
    assert_eq!(program.tls_data, [7, 0, 0, 0, 9, 0, 0, 0]);
    let records: Vec<&str> = (program.symbols.iter())
        .filter(|s| s.defined_here && s.is_thread_local)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(records, ["t.0", "u.1"]);
}

#[test]
fn sizeof_rejects_undeclared_identifier() {
    // C99 6.5.3.4 admits two operand shapes: a parenthesized
    // type-name and a unary-expression. The unary-expression path
    // folds back to 6.5.1p2, which requires every primary
    // identifier to be declared. Prior to the fix the bare-id
    // shortcut in `sizeof_expr.rs` read `Symbol::type_` directly
    // for any `Token::Id` operand, so an undeclared name silently
    // resolved to `Symbol::default()` (type_ = `Ty::Char` = 0) and
    // `sizeof(undeclared)` evaluated to 1 instead of erroring.
    expect_compile_error(
        "int main() { return sizeof(no_such_type); }",
        "undefined variable no_such_type",
    );
}

#[test]
fn sizeof_in_array_dim_rejects_undeclared_identifier() {
    // Same constraint surfacing through a constant-expression
    // `sizeof` (C99 6.6 + 6.7.6.2): the array-dimension parser
    // runs `parse_constant_int` -> `sizeof_operand_bytes`. An
    // undeclared operand must fail there, not silently fold to
    // the `Ty::Char` placeholder size and produce a positive
    // dimension or a confusing "array dimension must be positive"
    // downstream message.
    expect_compile_error(
        "int main() { char x[sizeof(no_such_type) == 1 ? 1 : -1]; return 0; }",
        "undefined variable no_such_type",
    );
}

#[test]
fn break_outside_loop() {
    expect_compile_error(
        "int main() { break; return 0; }",
        "break outside of loop or switch",
    );
}

#[test]
fn continue_outside_loop() {
    expect_compile_error(
        "int main() { continue; return 0; }",
        "continue outside of loop",
    );
}

#[test]
fn unresolved_goto_label() {
    expect_compile_error("int main() { goto nowhere; return 0; }", "unresolved label");
}

// GNU C local labels (`__label__`). The accept/reject split below is
// gcc's; clang differs on one case, noted at that test.

#[test]
fn local_label_binds_within_its_block() {
    expect_compiles(
        "int main() { __label__ done; if (1) goto done; done: return 0; }",
        "a `__label__` defined in the declaring block",
    );
}

#[test]
fn local_label_same_name_in_sibling_blocks() {
    // The point of the extension: each block's `l` is a separate label,
    // so this is not a redefinition.
    expect_compiles(
        "int main() { { __label__ l; goto l; l: ; } { __label__ l; goto l; l: ; } return 0; }",
        "one name declared `__label__` by two sibling blocks",
    );
}

#[test]
fn local_label_declaration_shadows_outer_one() {
    expect_compiles(
        "int main() { __label__ l; { __label__ l; goto l; l: ; } goto l; l: return 0; }",
        "an inner `__label__` shadowing an outer one",
    );
}

#[test]
fn local_label_declaration_lists_several_names() {
    expect_compiles(
        "int main() { __label__ a, b; if (1) goto a; goto b; a: ; b: return 0; }",
        "several names in one `__label__` declaration",
    );
}

#[test]
fn consecutive_local_label_declarations() {
    expect_compiles(
        "int main() { __label__ a; __label__ b; goto a; a: ; goto b; b: return 0; }",
        "two `__label__` declarations leading one block",
    );
}

#[test]
fn local_label_reachable_from_nested_block() {
    expect_compiles(
        "int main() { __label__ l; { { goto l; } } l: return 0; }",
        "a `goto` in a nested block targeting an enclosing local label",
    );
}

#[test]
fn address_of_local_label() {
    expect_compiles(
        "int main() { __label__ l; void *p = &&l; if (p) goto *p; l: return 0; }",
        "`&&label` naming a local label",
    );
}

#[test]
fn local_label_declared_but_unused() {
    // A local label that is never referenced is accepted (clang rejects
    // it): the declaration alone constrains nothing.
    expect_compiles(
        "int main() { __label__ l; return 0; }",
        "an unreferenced `__label__` declaration",
    );
}

#[test]
fn local_label_in_a_statement_expression() {
    // The motivating case: two expansions of one macro in a function,
    // each defining the label its own body declares.
    expect_compiles(
        "int main(void) { int a = ({ __label__ o; int r = 0; goto o; o: ; r; }); \
         int b = ({ __label__ o; int r = 1; goto o; o: ; r; }); return a + b - 1; }",
        "a `__label__` in each of two statement expressions",
    );
}

#[test]
fn local_label_declared_but_not_defined() {
    expect_compile_error(
        "int main() { __label__ done; if (1) goto done; return 0; }",
        "unresolved label: done",
    );
}

#[test]
fn goto_local_label_from_outside_its_block() {
    // The declaration's scope ended with the block, so the `goto` names
    // a function-scoped label that no statement defines.
    expect_compile_error(
        "int main() { { __label__ l; l: ; } goto l; return 0; }",
        "unresolved label: l",
    );
}

#[test]
fn local_label_defined_twice_within_its_scope() {
    expect_compile_error(
        "int main() { __label__ l; { l: ; } l: return 0; }",
        "redefinition of label `l`",
    );
}

#[test]
fn duplicate_local_label_declaration() {
    expect_compile_error(
        "int main() { __label__ l; __label__ l; goto l; l: return 0; }",
        "duplicate local label declaration `l`",
    );
}

#[test]
fn duplicate_local_label_declaration_far_apart_in_one_block() {
    // The duplicate is against the whole declaring block, not a recent
    // window of it: the two `l`s are separated by 400 other names.
    let n = 200;
    let mut src = alloc::string::String::from("int main() { __label__ l");
    for i in 0..n {
        src.push_str(&alloc::format!(", a{i}, b{i}"));
    }
    src.push_str("; __label__ l; goto l; l: return 0; }");
    expect_compile_error(&src, "duplicate local label declaration `l`");
}

#[test]
fn local_label_and_function_scoped_label_share_a_name() {
    // The two name spaces are disjoint: the block's `l` is its own
    // label, and the function-scoped `l` defined outside it is another.
    expect_compiles(
        "int main() { { __label__ l; goto l; l: ; } goto l; l: return 0; }",
        "a `__label__` and a function-scoped label of the same name",
    );
}

#[test]
fn local_label_declaration_reopens_an_outer_name_on_block_exit() {
    // The inner block's binding is undone at its `}`, so the second
    // sibling block redeclares the name rather than colliding with the
    // first, and the trailing `goto` reaches the outer declaration.
    expect_compiles(
        "int main() { __label__ l; { __label__ l; goto l; l: ; } \
         { __label__ l; goto l; l: ; } goto l; l: return 0; }",
        "a `__label__` name rebound by each of two sibling blocks",
    );
}

#[test]
fn local_label_declaration_after_a_statement() {
    expect_compile_error(
        "int main() { int x = 0; __label__ l; goto l; l: return x; }",
        "`__label__` must appear at the start of its block",
    );
}

#[test]
fn local_label_declaration_after_a_nested_statement() {
    expect_compile_error(
        "int main() { { ; __label__ l; goto l; l: ; } return 0; }",
        "`__label__` must appear at the start of its block",
    );
}

#[test]
fn address_of_undefined_label() {
    // Taking the address of a label that no statement defines is an
    // error.
    expect_compile_error(
        "int main() { void *p = &&nowhere; return p != 0; }",
        "unresolved label: nowhere",
    );
}

// A jump may not pass a VLA or cleanup declaration into its scope, nor
// enter a statement expression.

fn with_cleanup(body: &str) -> String {
    alloc::format!(
        "static void f(int *p) {{ (void)p; }}\n#define CL __attribute__((cleanup(f)))\n\
         {body}\nint main(void) {{ return 0; }}\n"
    )
}

#[test]
fn goto_into_a_cleanup_scope_is_reported_at_the_goto() {
    let src = with_cleanup("void t(int c) {\n if (c)\n  goto in;\n { int a CL = 0;\n in: ; }\n}");
    expect_compile_error(
        &src,
        ":5: error: `goto` jumps into the scope of `a`, declared with a cleanup function at line 6",
    );
}

#[test]
fn goto_past_a_cleanup_declaration_in_its_scope() {
    expect_compile_error(
        &with_cleanup("void t(int c) { { if (c) goto in; int a CL = 0; in: ; } }"),
        "`goto` jumps into the scope of `a`, declared with a cleanup function",
    );
}

#[test]
fn goto_into_a_vla_scope() {
    expect_compile_error(
        "void t(int c, int n) { if (c) goto in; { char v[n]; in: v[0] = 0; } }\n\
         int main(void) { return 0; }",
        "`goto` jumps into the scope of `v`, declared with a variably modified type",
    );
}

#[test]
fn switch_into_a_cleanup_scope() {
    expect_compile_error(
        &with_cleanup("void t(int k) { switch (k) { int a CL; case 1: break; } }"),
        "`switch` jumps into the scope of `a`, declared with a cleanup function",
    );
}

#[test]
fn switch_into_a_vla_scope() {
    expect_compile_error(
        "void t(int k, int n) { switch (k) { char v[n]; default: v[0] = 0; } }\n\
         int main(void) { return 0; }",
        "`switch` jumps into the scope of `v`, declared with a variably modified type",
    );
}

#[test]
fn computed_goto_into_a_cleanup_scope() {
    expect_compile_error(
        &with_cleanup("void t(int c) { void *p = &&in; if (c) goto *p; { int a CL = 0; in: ; } }"),
        "computed `goto` jumps into the scope of `a`, declared with a cleanup function",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_into_a_cleanup_scope() {
    expect_compile_error(
        &with_cleanup("void t(void) { asm goto(\"\" :::: in); { int a CL = 0; in: ; } }"),
        "`asm goto` jumps into the scope of `a`, declared with a cleanup function",
    );
}

#[test]
fn goto_into_a_statement_expression() {
    expect_compile_error(
        "int t(int c) { if (c) goto in; return ({ in: 1; }); }\nint main(void) { return 0; }",
        "`goto` jumps into a statement expression",
    );
}

#[test]
fn computed_goto_whose_cleanups_depend_on_its_target() {
    // `out` leaves the scope of `a`, `mid` does not.
    expect_compile_error(
        &with_cleanup(
            "void t(int c) { void *p = c ? &&out : &&mid; { int a CL = 0; goto *p; mid: ; } out: ; }",
        ),
        "computed `goto` leaves scopes whose cleanup functions depend on its target",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn jumps_that_enter_no_protected_scope() {
    // The fifth jumps from a statement expression in a `for` clause into
    // the loop body.
    let cases = [
        "void t(int c, int n) { { char v[n]; v[0] = 0; if (c) goto out; } out: ; }",
        "void t(void) { int k = 0; { again: ; int a CL = 0; (void)a; if (k++ < 2) goto again; } }",
        "void t(int k, int n) { switch (k) { case 1: { char v[n]; v[0] = 0; } } }",
        "int t(void) { return ({ int r = 0; goto o; o: r; }); }",
        "void t(void) { for (int s CL = 0; ; ({ goto l; })) if (0) { l: break; } else { (void)s; } }",
        "void t(void) { { int a CL = 0; (void)a; asm goto(\"\" :::: out); } out: ; }",
    ];
    for body in cases {
        expect_compiles(&with_cleanup(body), body);
    }
}

// The label table is keyed by name, so its size does not change what a
// label diagnostic names or where it points. The two diagnostic cases
// below run wide enough that a table-order dependency would show.

#[test]
fn duplicate_label_is_reported_at_its_second_definition() {
    let n = 200;
    let mut src = alloc::string::String::from("int f(void) {\n");
    for i in 0..n {
        src.push_str(&alloc::format!("L{i}: ;\n"));
    }
    src.push_str("L37: return 0;\n}\n");
    // Line 1 is the function head and label `Li` sits on line i + 2, so
    // the second `L37` is on line n + 2 -- not the first one's line.
    expect_compile_error(
        &src,
        &alloc::format!(":{}:1: error: redefinition of label `L37`", n + 2),
    );
}

#[test]
fn the_first_undefined_goto_target_is_the_one_reported() {
    let n = 200;
    let mut src = alloc::string::String::from("int f(void) {\n");
    for i in 0..n {
        src.push_str(&alloc::format!("goto M{i};\ngoto N{i};\nN{i}: ;\n"));
    }
    src.push_str("return 0;\n}\n");
    // Every `M` is undefined and every `N` resolves; the check runs at
    // the closing brace and names the first undefined target in source
    // order.
    expect_compile_error(
        &src,
        &alloc::format!(":{}:1: error: unresolved label: M0", 3 * n + 3),
    );
}

#[test]
fn local_label_lookup_cost_is_independent_of_declaration_count() {
    // A block's `__label__` declarations are keyed by the name's
    // symbol-table index, so a declaration and a reference each examine
    // one binding whatever the block declares. Measured in bindings
    // examined, so the claim holds exactly rather than to within timer
    // noise; the control below is what the per-block scan this replaced
    // would have examined at the same lookups.
    fn unit(decls: usize) -> alloc::string::String {
        let mut src = alloc::string::String::from("int main(void) {\n__label__ L0");
        for i in 1..decls {
            src.push_str(&alloc::format!(", L{i}"));
        }
        src.push_str(";\ngoto L0;\n");
        for i in 0..decls - 1 {
            src.push_str(&alloc::format!("L{i}: goto L{};\n", i + 1));
        }
        src.push_str(&alloc::format!("L{}: return 0;\n}}\n", decls - 1));
        src
    }
    let once = |decls: usize| -> (usize, usize, usize) {
        let src = unit(decls);
        crate::c5::compiler::LOCAL_LABEL_LOOKUP.with(|c| c.set((0, 0, 0)));
        assert!(Compiler::new(src).compile().is_ok());
        crate::c5::compiler::LOCAL_LABEL_LOOKUP.with(|c| c.get())
    };
    let (small_n, small_examined, small_scope) = once(50);
    let (large_n, large_examined, large_scope) = once(1600);
    assert!(small_n > 0 && large_n > 0, "no label lookups to compare");
    assert!(
        small_examined <= small_n && large_examined <= large_n,
        "a label lookup examined more than one binding \
         ({small_examined}/{small_n}, {large_examined}/{large_n}); \
         resolution is scanning the declaring block again",
    );
    assert!(
        large_scope / large_n >= (small_scope / small_n) * 8,
        "32x the declarations no longer grow what a per-block scan would \
         examine per lookup ({} -> {}); the bound above proves nothing",
        small_scope / small_n,
        large_scope / large_n,
    );
}

#[test]
fn missing_close_paren_in_if() {
    expect_compile_error("int main() { if (1 return 0; }", "close paren expected");
}

#[test]
fn missing_open_paren_after_while() {
    expect_compile_error("int main() { while 1) return 0; }", "open paren expected");
}

#[test]
fn bad_lvalue_in_assignment() {
    expect_compile_error(
        "int main() { 1 = 2; return 0; }",
        "bad lvalue in assignment",
    );
}

// Emits a native image for every target, so it needs `native-emit`.
#[cfg(feature = "native-emit")]
#[test]
fn thread_local_compiles_to_op_tlslea() {
    // `_Thread_local` lexes as Token::ThreadLocal, the parser
    // accepts it as a global storage-class prefix, the symbol
    // carries the flag, and reads/writes route through the TLS
    // segment rather than the regular data segment. The
    // contract surfaces through `Program::tls_data` (parser-side
    // slot allocation) and through the per-target codegen
    // accepting the lowered form below; a regression that
    // collapses the access onto the data segment trips one of
    // those gates.
    let src = "_Thread_local int counter;\n\
               int main() { counter = 42; return counter; }";
    // Every supported target now lowers `_Thread_local`. Linux
    // and Windows have full code paths; macOS arm64 routes
    // through the Mach-O `__thread_vars` + `__tlv_bootstrap`
    // pipeline, which needs libSystem in the dylib set -- so
    // compile per target rather than re-emitting a host-compiled
    // program whose dylib bindings are the host's.
    for target in [
        crate::badc_codegen::target::Target::LinuxAarch64,
        crate::badc_codegen::target::Target::LinuxX64,
        crate::badc_codegen::target::Target::WindowsX64,
        crate::badc_codegen::target::Target::WindowsAarch64,
        crate::badc_codegen::target::Target::MacOSAarch64,
    ] {
        if !super::native_target_enabled(target) {
            continue;
        }
        let p = super::Compiler::with_target(super::with_prelude(src), target)
            .compile()
            .unwrap_or_else(|e| panic!("`{target:?}` compile failed: {e}"));
        assert_eq!(p.tls_len(), 4, "single 4-byte TLS slot for {target:?}");
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &p,
            target,
            crate::badc_codegen::NativeOptions::default(),
        )
        .unwrap_or_else(|e| panic!("`{target:?}` rejected `_Thread_local`: {e}"));
    }
}

#[test]
fn struct_to_struct_assignment_type_mismatch_rejected() {
    // Struct copy works for matching types, but the LHS and RHS
    // must agree -- you can't assign a `Bar` value to a `Foo`
    // local even if the field layouts happen to match.
    expect_compile_error(
        "struct Foo { int x; }; struct Bar { int x; }; \
         int main() { struct Foo a; struct Bar b; a = b; return 0; }",
        "struct types differ on either side of `=`",
    );
}

/// C23 6.8 permits an attribute specifier sequence before any statement.
#[test]
fn an_attribute_may_precede_every_statement() {
    use super::run_str;
    const SRC: &str = "int f(int x) {\n\
            if (x) [[]] return 1;\n\
            else __attribute__(()) return 2;\n\
        }\n\
        int g(int n) {\n\
            int s = 0;\n\
            while (n > 0) [[]] s += n--;\n\
            for (int i = 0; i < 3; i++) __attribute__(()) { s += i; }\n\
            do [[]] s++; while (0);\n\
            switch (n) [[]] { case 0: [[]] s += 100; }\n\
            lab: [[]] s += 1000;\n\
            return s;\n\
        }\n\
        int main(void) { return f(0) - 2 + (g(3) != 1110); }\n";
    assert_eq!(run_str(SRC), 0);
}

#[test]
fn a_statement_attribute_is_diagnosed_as_on_a_block_item() {
    use crate::badc_codegen::diag::Code;
    for (spec, names) in [
        ("[[gnu::hot, gnu::unused]]", &["hot", "unused"][..]),
        ("__attribute__((__hot__, unused))", &["hot", "unused"]),
        (
            "[[gnu::aligned(8)]] [[deprecated]]",
            &["aligned", "deprecated"],
        ),
        ("[[gnu::packed]]", &["packed"]),
        ("[[fallthrough]]", &["fallthrough"]),
    ] {
        for prefix in ["", "if (x)", "while (x)", "for (;;)"] {
            let src = format!(
                "int main(void) {{ int x = 0; [[maybe_unused]] int a; {prefix}\n{spec}\nx++; return 0; }}\n"
            );
            let warnings = Compiler::new(src).compile().expect("compile").warnings;
            assert_eq!(warnings.len(), names.len(), "{prefix} {spec}: {warnings:?}");
            for (w, name) in warnings.iter().zip(names) {
                assert_eq!(w.code, Code::ATTRIBUTES);
                assert_eq!(w.loc.as_ref().unwrap().line, 2);
                assert_eq!(w.text, format!("`{name}` attribute ignored on a statement"));
            }
        }
    }
}

#[test]
fn forward_declared_struct_pointer_compiles() {
    // A `struct Foo *p` mention before any body is a forward
    // declaration -- the struct stays opaque (size 0, no fields)
    // but pointer types and typedefs can refer to it. This is
    // the C standard's behavior and a hard requirement for
    // common `typedef struct Foo Foo;`-before-body shapes.
    use super::run_str;
    let exit = run_str("int main() { struct Forward *p; p = 0; return 7; }");
    assert_eq!(exit, 7);
}

#[test]
fn field_access_on_opaque_struct_is_rejected() {
    // The pointer mention above auto-forward-declares; touching
    // a field on the opaque value is still an error -- the
    // struct has no fields to look up. We don't pin the exact
    // wording, just that compilation fails.
    match Compiler::new("int main() { struct Forward *p; p = 0; return p->x; }".to_string())
        .compile()
    {
        Err(_) => {}
        Ok(_) => panic!("expected compile error on field access through opaque struct"),
    }
}

#[test]
fn extern_and_static_keywords_are_no_op_at_global_scope() {
    use super::run_str;
    // `static` (and the accepted `static extern` combination)
    // before the type prefix produce a tentative definition (C99
    // 6.9.2p2): the global lives in .data with zero init.
    let src = "
        static int b;
        static extern int c;
        int main() {
            b = 2; c = 3;
            return b + c;
        }
    ";
    assert_eq!(run_str(src), 5);
    // A file-scope `extern int a;` defines no storage (C99 6.2.2p4
    // / 6.9.2); with no defining TU anywhere, a program that uses
    // it fails with the linker's undefined-reference diagnosis
    // instead of reading phantom zeroed storage.
    let src = "
        extern int a;
        int main() { a = 1; return a; }
    ";
    let err = crate::Vm::new(super::compile_str(src))
        .run()
        .expect_err("undefined extern object must not run");
    assert!(
        err.to_string().contains("undefined reference to `a`"),
        "{err}"
    );
}

#[test]
fn extern_and_static_on_functions_compile() {
    let src = "
        static int helper(int n) { return n + 1; }
        extern int main() { return helper(41); }
    ";
    assert_eq!(super::run_str(&super::with_prelude(src)), 42);
}

#[test]
fn extern_and_static_on_locals_and_params_compile() {
    let src = "
        int f(static int n) {
            static int x;
            x = n;
            return x;
        }
        int main() { return f(42); }
    ";
    assert_eq!(super::run_str(&super::with_prelude(src)), 42);
}

#[test]
fn pragma_export_records_function_on_program() {
    // `#pragma export(<name>)` is the c5 directive that
    // marks a function as externally callable from another
    // image (dlsym / GetProcAddress). The preprocessor
    // recognizes it, the compiler validates the name
    // resolves to a function defined here, and the result
    // lands on `Program::exports` for the per-format
    // shared-object writers to consume.
    let src = "
        int answer() { return 42; }
        int helper() { return 1; }
        #pragma export(answer)
        int main() { return 0; }
    ";
    let p = super::Compiler::new(super::with_prelude(src))
        .compile()
        .expect("compile");
    assert_eq!(p.exports.len(), 1, "expected one export");
    assert_eq!(p.exports[0].name, "answer");
    // The recorded PC must point at one of the finished
    // functions' entry positions; the export-resolution path
    // refuses any other value, so this asserts the same
    // invariant from the caller's side.
    assert!(
        crate::c5::irgen::bodies::finished(&p)
            .iter()
            .any(|f| f.ent_pc == p.exports[0].ent_pc),
        "exported PC {} should match one of the finished functions' ent_pc values: {:?}",
        p.exports[0].ent_pc,
        crate::c5::irgen::bodies::finished(&p)
            .iter()
            .map(|f| (&f.name, f.ent_pc))
            .collect::<alloc::vec::Vec<_>>(),
    );
}

#[test]
fn export_all_functions_exports_non_static() {
    // The `--export-all` driver flag sets `export_all_functions`, so
    // every non-static function defined in the unit is exported without
    // an explicit `#pragma export` -- a runtime `dlopen` consumer
    // resolves it by name. Applies to shared-library and executable
    // output on every native target. A `static` function keeps internal
    // linkage and is not exported.
    let src = "
        static int helper() { return 1; }
        int answer() { return 42 + helper(); }
        int entry() { return answer(); }
    ";
    let opts = crate::c5::compiler::CompileOptions::default()
        .with_export_all_functions(true)
        .with_no_entry_point(true);
    let target = crate::badc_codegen::target::Target::default_target();
    let p = super::Compiler::with_options(super::with_prelude(src), target, opts)
        .compile()
        .expect("compile");
    let names: alloc::vec::Vec<&str> = p.exports.iter().map(|e| e.name.as_str()).collect();
    assert!(
        names.contains(&"answer"),
        "non-static `answer` must export: {names:?}"
    );
    assert!(
        names.contains(&"entry"),
        "non-static `entry` must export: {names:?}"
    );
    assert!(
        !names.contains(&"helper"),
        "static `helper` must not export: {names:?}"
    );
}

#[test]
fn pragma_export_with_unknown_name_is_refused() {
    let src = "
        int main() { return 0; }
        #pragma export(missing)
    ";
    let res = super::Compiler::new(super::with_prelude(src)).compile();
    let err = res.expect_err("expected unknown-export to fail");
    let msg = err.to_string();
    assert!(
        msg.contains("no such symbol") || msg.contains("missing"),
        "expected unknown-symbol diagnostic, got: {msg}"
    );
}

/// A struct passed by value to a libc binding's struct parameter compiles;
/// the runtime ABI is locked in by libc_struct_arg_by_value.c. A struct
/// passed to a parameter of another type violates C99 6.5.2.2p2.
#[cfg(feature = "headers")]
#[test]
fn libc_call_with_struct_arg_compiles() {
    let ok = "#ifdef _WIN32\n#include <winsock2.h>\n#else\n#include <arpa/inet.h>\n#endif\n\
              int main(void) { struct in_addr a; a.s_addr = 1; return inet_ntoa(a) != 0; }\n";
    if let Err(e) = Compiler::new(ok.to_string()).compile() {
        panic!("struct-by-value to a struct parameter: {e}");
    }
    let mut bad = super::with_prelude(
        "struct P { int x; int y; };\n\
         int main() {\n\
             struct P p;\n\
             p.x = 1; p.y = 2;\n\
             write(1, p, sizeof(p));\n\
             return 0;\n\
         }",
    );
    bad.push('\0');
    let err = Compiler::new(bad)
        .compile()
        .expect_err("struct to a pointer parameter");
    assert!(err.to_string().contains("argument 2 of `write`"), "{err}");
}

#[test]
fn libc_call_returning_struct_compiles() {
    // A Token::Sys binding declared to return a struct by value is
    // lowered through the native SSA path: the walker tags the CallExt
    // with `ret_agg` and the emitter gathers the result from the
    // platform-ABI return registers (HFA in v-regs, x0/x1 for a small
    // aggregate, or x8 indirect for > 16 bytes) into the result temp.
    // The binding's symbol need not resolve for the parse + codegen to
    // succeed.
    let src = "\
        #pragma dylib(libc, \"libc.so.6\")\n\
        #pragma binding(libc::make_pair, \"make_pair\")\n\
        struct Pair { int a; int b; };\n\
        struct Pair make_pair();\n\
        int main() { struct Pair p; p = make_pair(); return p.a; }\n";
    assert!(
        Compiler::new(src.to_string()).compile().is_ok(),
        "struct-return from a libc binding should compile"
    );
}

#[test]
fn float_modulo_rejected() {
    // `%` on floats is not legal C either; we surface our own error
    // so the message points at the operand rather than at the op.
    expect_compile_error(
        "int main() { float x; x = 1.0; x = x % 2; return 0; }",
        "invalid operands to binary `%`",
    );
}

#[test]
fn float_increment_compiles() {
    // C99 6.5.3.1 / 6.5.2.4: `++` / `--` apply to any real floating type,
    // adding or subtracting 1. The lowering routes a floating lvalue
    // through the FP add path (runtime values pinned by the
    // float_increment_decrement fixture).
    assert!(
        Compiler::new("int main() { float x = 1.0f; x++; --x; return 0; }".to_string())
            .compile()
            .is_ok()
    );
}

#[test]
fn float_int_mixed_addition_auto_promotes() {
    // Mixed int / float operands now auto-promote -- the int side
    // is lifted to f64 (via int-to-float cast for the RHS-int
    // case, or via the spill-recover-cast sequence using a
    // store-local for the LHS-int case). `(double)i + 1.0` and
    // bare `i + 1.0` both compile and produce the same result.
    let src = "int main() { int i; double y; i = 3; y = i + 1.5; return (int)y; }";
    let prog = crate::c5::Compiler::new(src.to_string()).compile().unwrap();
    let vm_result = crate::badc_backend::Vm::new(prog).run().unwrap();
    assert_eq!(vm_result, 4);
}

#[test]
fn duplicate_case_value_is_rejected() {
    // C99 6.8.4.2p3: case constant expressions in one switch must be
    // distinct. Pre-fix this deduped to one block and re-terminated it
    // (debug panic / release silent miscompile).
    expect_compile_error(
        "int main(){ switch(1){ case 1: return 1; case 1: return 2; } return 0; }",
        "duplicate case value",
    );
}

/// C99 6.8.4.2p5 converts each case label to the promoted type of the
/// controlling expression, and p3 requires the converted values to be
/// distinct: `-1` and `0xffffffffu` collide for an `unsigned` controlling
/// expression and stay apart for an `__int128` one, and a GNU range is
/// ordered in that type.
#[test]
fn case_labels_compare_in_the_promoted_controlling_type() {
    expect_compile_error(
        "int f(unsigned u){ switch(u){ case -1: return 1; case 0xffffffffu: return 2; } \
         return 0; } int main(void){ return 0; }",
        "duplicate case value 4294967295",
    );
    expect_compile_error(
        "int f(unsigned __int128 x){ switch(x){ case -1: return 1; \
         case ~(unsigned __int128)0: return 2; } return 0; } int main(void){ return 0; }",
        "duplicate case value 340282366920938463463374607431768211455",
    );
    for src in [
        "int f(__int128 x){ switch(x){ case -1: return 1; case 0xffffffffffffffffULL: \
         return 2; } return 0; } int main(void){ return 0; }",
        "int f(unsigned u){ switch(u){ case 1 ... -1: return 1; } return 0; } \
         int main(void){ return 0; }",
        "int f(unsigned char c){ switch(c){ case 1: return 1; case 257: return 2; } \
         return 0; } int main(void){ return 0; }",
    ] {
        Compiler::new(src.to_string())
            .compile()
            .unwrap_or_else(|e| panic!("{src}: {e}"));
    }
}

/// A GNU case range takes part in the distinctness C99 6.8.4.2p3 requires
/// with every value it covers. A range whose bounds are out of order in the
/// promoted type is empty: B3009 warns and the label is dropped. A label
/// value outside the range of the controlling expression's own type warns,
/// B3008 (`-Wswitch-outside-range`): it never matches, or its conversion to
/// the promoted type discarded value bits. A sign reinterpretation at the same width does not warn.
#[test]
fn case_labels_check_ranges_against_each_other_and_the_controlling_type() {
    use crate::Target;
    use crate::diag::Code;
    let unit = |body: &str| {
        format!(
            "int f(int x, unsigned char c, signed char s, _Bool b, char pc, unsigned u) \
             {{ {body} return 0; }}\nint main(void) {{ return 0; }}\n"
        )
    };
    for (body, text) in [
        (
            "switch (x) { case 1 ... 5: return 1; case 3: return 2; }",
            "duplicate case value 3 in switch",
        ),
        (
            "switch (x) { case 3: return 1; case 1 ... 5: return 2; }",
            "duplicate case value 3 in switch",
        ),
        (
            "switch (x) { case 1 ... 5: return 1; case 4 ... 8: return 2; }",
            "duplicate case value 4 in switch",
        ),
        (
            "switch (u) { case 4294967290u ... -1: return 1; case 4294967295u: return 2; }",
            "duplicate case value 4294967295 in switch",
        ),
    ] {
        expect_compile_error(&unit(body), text);
    }
    let warnings = |target: Target, body: &str| -> Vec<(Code, String)> {
        let program = Compiler::with_target(unit(body), target)
            .compile()
            .unwrap_or_else(|e| panic!("`{body}`: {e}"));
        program
            .warnings
            .iter()
            .map(|w| (w.code, w.text.clone()))
            .collect()
    };
    let outside = |label: &str, ty: &str| {
        (
            Code::SWITCH_OUTSIDE_RANGE,
            format!(
                "{label} is not within the range of `{ty}`, the type of the controlling expression"
            ),
        )
    };
    let empty = |bounds: &str| {
        (
            Code::EMPTY_CASE_RANGE,
            format!("case range `{bounds}` is empty; the label is dropped"),
        )
    };
    for (target, body, want) in [
        (
            Target::LinuxX64,
            "switch (x) { case 5 ... 1: return 1; case 1: return 2; }",
            vec![empty("5 ... 1")],
        ),
        (
            Target::LinuxX64,
            "switch (u) { case -1 ... 5: return 1; }",
            vec![empty("4294967295 ... 5")],
        ),
        (
            Target::LinuxX64,
            "switch (c) { case 257: return 1; case -1: return 2; case 255: return 3; }",
            vec![
                outside("case value 257", "unsigned char"),
                outside("case value -1", "unsigned char"),
            ],
        ),
        (
            Target::LinuxX64,
            "switch (c) { case -5 ... 3: return 1; case 4 ... 255: return 2; }",
            vec![outside("case range `-5 ... 3`", "unsigned char")],
        ),
        (
            Target::LinuxX64,
            "switch (s) { case 200: return 1; case -129: return 2; case -128 ... 127: return 3; }",
            vec![
                outside("case value 200", "signed char"),
                outside("case value -129", "signed char"),
            ],
        ),
        (
            Target::LinuxX64,
            "switch (b) { case 0: case 1: return 1; case 2: return 2; }",
            vec![
                outside("case value 2", "_Bool"),
                (
                    Code::SWITCH_BOOL,
                    "switch condition has boolean value".to_string(),
                ),
            ],
        ),
        (
            Target::LinuxX64,
            "switch (u) { case -1: return 1; case 0x100000000LL: return 2; case 0xfffffffeu: return 3; }",
            vec![outside("case value 4294967296", "unsigned int")],
        ),
        (
            Target::LinuxX64,
            "switch (x) { case 0xffffffffu: return 1; case 0x7fffffff: return 2; }",
            vec![],
        ),
        (
            Target::LinuxX64,
            "switch (pc) { case -1: return 1; case 255: return 2; }",
            vec![outside("case value 255", "char")],
        ),
        (
            Target::LinuxAarch64,
            "switch (pc) { case -1: return 1; case 255: return 2; }",
            vec![outside("case value -1", "char")],
        ),
    ] {
        assert_eq!(warnings(target, body), want, "`{body}`");
    }
    // The dropped range matches nothing; the labels around it still do.
    let src = "int f(int x) { switch (x) { case 5 ... 1: return 1; case 3: return 2; \
               case 6 ... 9: return 3; } return 0; }\n\
               int main(void) { return f(3) * 100 + f(5) * 10 + f(7); }\n";
    let program = Compiler::new(src.to_string())
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(crate::badc_backend::Vm::new(program).run().unwrap(), 203);
}

/// C99 6.7.5 and 6.7.6: a declarator, abstract or not, begins with `*`,
/// `(`, `[` or an identifier, so a type qualifier cannot lead one: not
/// inside a parenthesized declarator, not in a later declarator of a list,
/// and not in a type name's group. Each form is rejected; a
/// calling-convention keyword and an attribute may still lead a group.
#[test]
fn a_type_qualifier_cannot_begin_a_declarator() {
    for (unit, qual) in [
        ("int *(volatile *c) = 0;", "volatile"),
        ("int *(const *c) = 0;", "const"),
        ("int *(restrict *c) = 0;", "restrict"),
        ("int (volatile x)[2];", "volatile"),
        ("void (const *fp)(void);", "const"),
        ("int x, const y;", "const"),
        ("int x, volatile *p;", "volatile"),
        ("typedef int T, const U;", "const"),
        ("struct S { int a, const b; };", "const"),
        ("void f(void) { int x, const y = 0; }", "const"),
        (
            "void f(void) { for (int i = 0, const j = 0; i < j; i++) {} }",
            "const",
        ),
        ("void f(int *(const *x));", "const"),
        ("void *v = (int (const *))0;", "const"),
    ] {
        expect_compile_error(
            &format!("{unit}\nint main(void) {{ return 0; }}\n"),
            &format!("expected identifier or `(` before `{qual}`"),
        );
    }
    for unit in [
        "int (__stdcall *sp)(void);",
        "void *cv = (int (__cdecl *)(void))0;",
        "int (__attribute__((unused)) *ap) = 0;",
        "int x __attribute__((unused)), __attribute__((unused)) y;",
        "struct T { int a; } const t = {0};",
        "typedef int I; I const i = 0;",
        "int const *pc, *const cp = 0, *volatile vp;",
        "void *g = (int (*const)(void))0;",
    ] {
        Compiler::new(format!("{unit}\nint main(void) {{ return 0; }}\n"))
            .compile()
            .unwrap_or_else(|e| panic!("`{unit}`: {e}"));
    }
}

/// C99 6.9.1p10: on entry to a function, the size expressions of its
/// parameters are evaluated, in order, although each such parameter is
/// adjusted to a pointer (6.7.5.3p7): once per call, through a prototype
/// list and an old-style declaration list, at -O0 and -O. A declaration
/// that is no definition evaluates none, nor does a parameter's own
/// parameter list.
#[cfg(all(feature = "headers", feature = "optimizer"))]
#[test]
fn a_parameter_array_size_is_evaluated_on_entry() {
    let fns = "void g(int n, int a[next()]) { (void)n; (void)a; }\n\
               void o(int a[first()], int b[second()]) { (void)a; (void)b; }\n\
               int kr(n, a) int n; int a[n + next()]; { return n + a[0]; }\n\
               void cb(void (*f)(int x[next()])) { (void)f; }\n\
               void proto(int n, int a[next()]);\n";
    let src = format!(
        "static int calls, order;\n\
         static int next(void) {{ return ++calls; }}\n\
         static int first(void) {{ order = order * 10 + 1; return 2; }}\n\
         static int second(void) {{ order = order * 10 + 2; return 3; }}\n\
         {fns}\
         int main(void) {{\n\
         \tint buf[4] = {{ 7 }};\n\
         \tg(1, buf);\n\
         \tg(2, buf);\n\
         \to(buf, buf);\n\
         \tcb(0);\n\
         \treturn kr(3, buf) == 10 && calls == 3 && order == 12;\n\
         }}\n"
    );
    let program = Compiler::new(src.clone())
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        crate::badc_backend::Vm::new(program).run().unwrap(),
        1,
        "{src}"
    );
    // Textual SSA dumps require the std feature.
    #[cfg(feature = "std")]
    {
        use crate::{CompileOptions, NativeOptions, OutputKind};
        // Helpers defined elsewhere stay calls under -O.
        let src = format!("int next(void);\nint first(void);\nint second(void);\n{fns}");
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true);
        let target = crate::badc_codegen::test_targets::test_elf_target();
        let program = Compiler::with_options(src, target, opts)
            .compile()
            .expect("compile");
        let nopts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::new().with_optimize().with_dump_ssa()
        };
        let text = crate::badc_codegen::lower_for(&program, target, nopts)
            .expect("lower")
            .ssa_dump;
        for name in ["g", "o", "kr"] {
            let body = text
                .split("; name=")
                .find(|f| f.starts_with(&format!("{name}\n")))
                .unwrap_or_else(|| panic!("no `{name}` in the dump:\n{text}"));
            let body = body.split("\n; ").next().unwrap_or(body);
            let calls = body.matches("Call {").count();
            assert_eq!(calls, if name == "o" { 2 } else { 1 }, "{name}:\n{body}");
        }
    }
}

/// `-Wswitch-bool`: B3012 warns on a `switch` whose controlling
/// expression has a boolean value -- `_Bool`, or a comparison, `!`, `&&` or
/// `||`, seen through a comma -- when a case label lies outside 0 and 1, or
/// a `default` stands beside labels that cover both. A cast to another
/// integer type marks a deliberate integer. The lines are the ones gcc
/// 16.2.1 reports.
#[test]
fn a_switch_on_a_boolean_value_warns_for_a_label_it_cannot_take() {
    use crate::Target;
    use crate::diag::Code;
    let src = "int f(int a, int b, _Bool c) {\n\
               \tswitch (a < b) { case 2: return 1; }\n\
               \tswitch (c) { case 0: return 2; case 1: return 3; case 2: return 4; }\n\
               \tswitch (c) { case 0: return 5; case 1: return 6; }\n\
               \tswitch (a < b) { case 0: return 7; case 1: return 8; }\n\
               \tswitch ((int)(a < b)) { case 2: return 9; }\n\
               \tswitch (!a) { case -1: return 10; }\n\
               \tswitch (a && b) { default: return 11; }\n\
               \tswitch ((a, a < b)) { case 3: return 12; }\n\
               \tswitch (a || b) { case 0 ... 2: return 13; }\n\
               \tswitch ((_Bool)a) { case 5: return 14; }\n\
               \tswitch (a) { case 5: return 15; }\n\
               \tswitch (a == b) { case 1: return 16; case 0: return 17; default: return 18; }\n\
               \tswitch ((unsigned char)(a < b)) { case 7: return 19; }\n\
               \treturn 0;\n\
               }\n\
               int main(void) { return 0; }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<u32> = program
        .warnings
        .iter()
        .filter(|w| w.code == Code::SWITCH_BOOL)
        .filter_map(|w| w.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [2, 3, 7, 9, 10, 11, 13], "{:?}", program.warnings);
    assert!(
        program
            .warnings
            .iter()
            .filter(|w| w.code == Code::SWITCH_BOOL)
            .all(|w| w.text == "switch condition has boolean value"),
        "{:?}",
        program.warnings
    );
}

/// C99 6.2.1p4; a K&R declaration list's tags join the block.
#[test]
fn a_definitions_parameter_tags_are_in_its_block() {
    use crate::Target;
    expect_compile_error(
        "struct s { char c; }; \
         int f(struct s { int a; } *p) { struct s { int b; } x; return p->a + x.b; } \
         int main(void) { return 0; }",
        "struct `s` already defined",
    );
    let src = "struct v { char c; };\n\
               int kr(p) struct v { int x, y; } *p; { struct v w = { 3, 4 }; return p->x + w.y; }\n\
               int main(void) { return sizeof(struct v) - 1; }\n";
    Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
}

/// A tag a parameter list declares has prototype scope (C99 6.2.1p4), so
/// each such declaration warns under `-Wvisibility`.
#[test]
fn a_tag_declared_in_a_parameter_list_is_reported() {
    use crate::Target;
    use crate::diag::Code;
    let src = "struct t { char c; };\n\
               void p(struct t { int a; } *);\n\
               void q(struct u *);\n\
               int r(struct v { int x; } *pv) { return pv->x; }\n\
               void s(struct t *, struct { int y; } *);\n\
               int main(void) { return 0; }\n";
    let program = Compiler::with_target(src.to_string(), Target::LinuxX64)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<u32> = program
        .warnings
        .iter()
        .filter(|w| w.code == Code::VISIBILITY)
        .filter_map(|w| w.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [2, 3, 4], "{:?}", program.warnings);
}

#[test]
fn duplicate_case_value_in_inner_switch_only() {
    // Distinct values across nested switches are fine; the duplicate is
    // detected per switch.
    let src = "int main(){ switch(1){ case 1: switch(2){ case 1: return 1; } return 2; \
               case 1: return 3; } return 0; }";
    expect_compile_error(src, "duplicate case value");
}

#[test]
fn multiple_default_labels_rejected() {
    // C99 6.8.4.2p3: at most one default per switch.
    expect_compile_error(
        "int main(){ switch(1){ default: return 1; default: return 2; } }",
        "multiple default labels",
    );
}

#[test]
fn redefined_goto_label_is_rejected() {
    // C99 6.8.1p3: a label name is unique within its function.
    expect_compile_error(
        "int main(){ goto a; a: a: return 0; }",
        "redefinition of label",
    );
}

#[test]
fn distinct_cases_default_and_per_function_labels_compile() {
    // No false positive: distinct case values, a single default, and the
    // same label name reused in separate functions are all valid.
    let src = "int f(int x){ if(x) goto a; b: return 1; a: goto b; }\n\
               int g(int x){ a: return x; }\n\
               int main(){ int x = 2;\n\
               switch(x){ case 1: return 1; case 2: return 2; default: return 9; }\n\
               return f(0) + g(0); }";
    let prog = crate::c5::Compiler::new(src.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 2);
}

#[test]
fn invalid_numeric_literal_with_embedded_underscore_is_rejected() {
    // C99 6.4.8: `1_000` is a single invalid preprocessing number, not a
    // number plus an identifier. Pre-fix it lexed as `1` followed by
    // `_000` and silently set the variable to 1.
    expect_compile_error(
        "int main(){ int a = 1_000; return a; }",
        "invalid numeric constant",
    );
    expect_compile_error(
        "int main(){ long long c = 0x1_0000_0005LL; return (int)c; }",
        "invalid numeric constant",
    );
    expect_compile_error(
        "int main(){ int b = 0b1_01; return b; }",
        "invalid numeric constant",
    );
    expect_compile_error(
        "int main(){ int a = 1abc; return a; }",
        "invalid numeric constant",
    );
}

#[test]
fn valid_numeric_literals_still_compile() {
    // No false positive: every well-formed integer / float form compiles.
    let src = "int main(){ int d=1000; unsigned u=0xFFu; long l=5L; long long e=1ULL;\n\
               int o=010; int b=0b101; double f=1.5e3; float g=2.5f; double h=0x1.8p1;\n\
               return (d==1000 && o==8 && b==5 && f==1500.0 && h==3.0 && u==255) ? 0 : 1; }";
    let prog = crate::c5::Compiler::new(src.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

/// MSVC's sized integer suffixes on the PE targets: `[u]i8` ... `[u]i64`
/// name `char` (unsigned `char`), `short`, `int` and `long long`, the value
/// must fit the width and is read at the suffix's signedness, and `#if`
/// takes them unchanged.
/// The four erroneous constants are rejected; the other targets reject the
/// suffixes.
#[test]
fn microsoft_sized_integer_suffixes_type_the_constant_on_the_pe_targets() {
    use crate::badc_codegen::Target;
    let src = "#define T(x) _Generic((x), char: 1, unsigned char: 3, short: 4,\\\n\
                 unsigned short: 5, int: 6, unsigned int: 7, long long: 10,\\\n\
                 unsigned long long: 11, default: 99)\n\
               #define UCHAR_C(x) (x##ui8)\n\
               _Static_assert(T(1i8) == 1 && T(1ui8) == 3 && T(UCHAR_C(7)) == 3, \"8\");\n\
               _Static_assert(T(1i16) == 4 && T(07ui16) == 5 && T(1I32) == 6, \"16, 32\");\n\
               _Static_assert(T(1ui32) == 7 && T(1i64) == 10 && T(1Ui64) == 11, \"32, 64\");\n\
               _Static_assert(0xffi8 == -1 && 0xffui8 == 255 && 4000000000i32 < 0, \"value\");\n\
               _Static_assert(0b101i8 == 5 && 0x8000000000000000i64 < 0, \"bases\");\n\
               #if !(0xffffffffffffffffui64 > 0 && -1i64 < 0 && 300i8 == 300 && -1ui8 > 0)\n\
               #error \"#if\"\n\
               #endif\n\
               int main(void) { unsigned long long m = 0xffffffffffffffffui64;\n\
                 return m + 1 == 0 && -1i64 < 0 && sizeof(1i8) == 1 ? 0 : 1; }\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        let prog = crate::c5::Compiler::with_target(src.to_string(), target)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        assert_eq!(
            crate::badc_backend::Vm::new(prog).run().unwrap(),
            0,
            "{target:?}"
        );
        for (bad, text) in [
            ("300i8", "does not fit the 8 bits of its `i8` suffix"),
            ("1i64u", "unexpected `u` after the number"),
            ("1Li64", "unexpected `i` after the number"),
            ("1.0i64", "unexpected `i` after the number"),
        ] {
            let unit = format!("long long v = {bad};\n");
            let err = crate::c5::Compiler::with_target(unit, target)
                .compile()
                .expect_err(bad)
                .to_string();
            assert!(err.contains(text), "{target:?} {bad}: {err}");
        }
    }
    for target in [Target::LinuxX64, Target::MacOSAarch64] {
        let err = crate::c5::Compiler::with_target("long long v = 1i64;\n".to_string(), target)
            .compile()
            .expect_err("1i64")
            .to_string();
        assert!(
            err.contains("unexpected `i` after the number"),
            "{target:?}: {err}"
        );
    }
}

#[test]
fn deeply_nested_if_expression_is_rejected_not_a_stack_overflow() {
    // A deeply nested `#if` controlling expression must yield a
    // diagnostic, not overflow the native stack (SIGABRT). The bound is
    // checked in parse_unary, the choke point of every recursive cycle.
    let deep = format!(
        "#if {}1{}\nint x;\n#endif\nint main(void){{ return 0; }}\n",
        "(".repeat(5000),
        ")".repeat(5000),
    );
    expect_compile_error(&deep, "nested too deeply");
    let deep_unary = format!(
        "#if {}1\nint x;\n#endif\nint main(void){{ return 0; }}\n",
        "!".repeat(5000),
    );
    expect_compile_error(&deep_unary, "nested too deeply");
}

#[test]
fn deeply_nested_macro_expansion_does_not_overflow_the_stack() {
    // A chain of macros each referencing the previous expands to a depth
    // proportional to the chain length. The substitution bound must keep
    // it from overflowing the stack; the result terminates (the
    // over-deep tail is left unexpanded) rather than aborting.
    let mut src = String::from("#define A0 1\n");
    for i in 1..3000 {
        src.push_str(&format!("#define A{i} (A{}+1)\n", i - 1));
    }
    src.push_str("int main(void){ return 0; }\n");
    // Must return (Ok or Err), not crash the test process.
    let _ = crate::c5::Compiler::new(src).compile();
}

// C99 6.6p4: a zero divisor in an evaluated constant expression is a
// compile error, not a silent fold to 0; a short-circuited or
// not-taken operand stays unevaluated and must compile.
#[test]
fn constant_expression_division_by_zero_is_diagnosed() {
    expect_compile_error(
        "int x[1/0];\nint main(void){ return 0; }",
        "division by zero in a constant expression",
    );
    expect_compile_error(
        "enum { A = 1 % 0 };\nint main(void){ return 0; }",
        "division by zero in a constant expression",
    );
    expect_compile_error(
        "static int g = 8 / (4 - 4);\nint main(void){ return 0; }",
        "division by zero in a constant expression",
    );
    crate::c5::Compiler::new(
        "int a[1 ? 2 : 1/0];\nint b[0 || 1 ? 2 : 5/0];\nenum { K = 0 && 1/0 };\n\
         int main(void){ return 0; }"
            .to_string(),
    )
    .compile()
    .expect("unevaluated zero divisors must compile");
}

// C99 6.5.5 with the both-operands-wrap model: LLONG_MIN / -1 and
// LLONG_MIN % -1 fold (wrapping) instead of aborting the compiler.
#[test]
fn constant_expression_llong_min_div_neg_one_folds() {
    crate::c5::Compiler::new(
        "static long long k = (-9223372036854775807LL - 1) / -1;\n\
         static long long r = (-9223372036854775807LL - 1) % -1;\n\
         int main(void){ return r == 0 && k != 0 ? 0 : 1; }"
            .to_string(),
    )
    .compile()
    .expect("LLONG_MIN / -1 must fold, not panic");
}

/// Run on a thread with the same explicit stack reservation the CLI
/// driver uses: deeply nested source costs more native stack in debug
/// builds than the default test-thread allotment provides.
fn on_big_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(f)
        .expect("spawn compile thread")
        .join()
        .expect("join compile thread");
}

fn expect_compile_error_on_big_stack(src: String, needle: &'static str) {
    on_big_stack(move || expect_compile_error(&src, needle));
}

#[test]
fn deep_expression_nesting_is_diagnosed() {
    let n = 2000;
    let src = format!(
        "int main(void) {{ return {}1{}; }}",
        "(".repeat(n),
        ")".repeat(n)
    );
    expect_compile_error_on_big_stack(src, "expression nesting too deep");
}

/// An operator or postfix chain is parsed in a loop, so the nesting limit
/// does not count it, and its tree is as deep as the chain is long: the
/// height each node records bounds it, where a walk of the tree overflowed
/// the stack. An `int` addition takes two levels, a `->` one.
#[test]
fn an_operator_chain_past_the_tree_depth_limit_is_diagnosed() {
    let sum = alloc::vec!["x"; 40_000].join(" + ");
    let chain = "->n".repeat(70_000);
    for src in [
        format!("int f(int x) {{ return {sum}; }}"),
        format!("struct S {{ struct S *n; int v; }}; int f(struct S *s) {{ return s{chain}->v; }}"),
    ] {
        expect_compile_error_on_big_stack(src, "expression nesting too deep: more than 65536");
    }
}

/// The driver's full reservation holds the tallest tree accepted, and a
/// smaller stack, which a system that refuses the full one gives, bounds
/// the trees to what it holds: 16 KiB a level.
#[test]
fn the_tree_depth_limit_follows_the_compile_stack() {
    use crate::depth::{MAX_EXPR_DEPTH, expr_depth_for_stack};
    assert_eq!(expr_depth_for_stack(1 << 30), MAX_EXPR_DEPTH);
    assert_eq!(expr_depth_for_stack(4 << 30), MAX_EXPR_DEPTH);
    assert_eq!(expr_depth_for_stack(256 << 20), 16_384);
    assert_eq!(expr_depth_for_stack(64 << 20), 4_096);
}

/// A type takes 49 levels of pointer (C17 5.2.4.1 asks for 12): a level
/// is a step of 2 in a type tag's band of 100, so a 50th read as another
/// type -- `char` with 50 `*` as a 4-byte object -- and the 500th of a
/// structure pointer indexed past the structure table. The level past the
/// limit is refused however it is reached.
#[test]
fn a_type_past_the_pointer_level_limit_is_refused() {
    let stars = |n: usize| "*".repeat(n);
    let limit = "a type has more than 49 levels of pointer";
    expect_compiles(
        &format!(
            "char {0}p; struct S {{ int a; }} {0}q; typedef int {1}T; T {2}r;\n\
             _Static_assert(sizeof p == sizeof(void *), \"a pointer\");\n\
             _Static_assert(sizeof {0}p == 1, \"the char under it\");\n\
             int main(void) {{ return p != 0 || q != 0 || r != 0; }}\n",
            stars(49),
            stars(30),
            stars(19)
        ),
        "49 levels",
    );
    for src in [
        format!("char {}p;", stars(50)),
        format!("struct S {{ int a; }} {}p;", stars(500)),
        format!("typedef int {0}T; T {0}p;", stars(30)),
        format!("int f(void *v) {{ return (int {})v != 0; }}", stars(50)),
        format!("int {}f(void);", stars(50)),
        format!("int {}p; int f(void) {{ return &p != 0; }}", stars(49)),
        format!("int {}a[2]; int f(void) {{ return a != 0; }}", stars(49)),
    ] {
        expect_compile_error(&src, limit);
    }
}

/// A run of adjacent string literals is one literal with the encoding
/// prefix any part carries (C99 6.4.5p4), so the first part surveys the
/// run. A run found to carry none is remembered, and its later parts do
/// not survey its rest again; a run after it is surveyed on its own.
#[cfg(feature = "headers")]
#[test]
fn a_string_run_after_an_unprefixed_run_keeps_its_own_prefix() {
    expect_compiles(
        "#include <stddef.h>\n\
         _Static_assert(sizeof(\"ab\" \"cd\" \"ef\") == 7, \"narrow\");\n\
         _Static_assert(sizeof(\"ab\" L\"cd\") == 5 * sizeof(wchar_t), \"wide later\");\n\
         _Static_assert(sizeof(L\"ab\" \"cd\") == 5 * sizeof(wchar_t), \"wide first\");\n\
         _Static_assert(sizeof(\"ab\" \"cd\") == 5, \"narrow again\");\n\
         _Static_assert(sizeof(\"a\" u\"b\" \"c\") == 4 * 2, \"char16\");\n\
         int main(void) { return 0; }\n",
        "string runs",
    );
}

#[test]
fn a_parenthesized_constant_initializer_is_parsed_once_per_level() {
    // Tokens advanced over, rewinds included, grow with the depth of the
    // parentheses rather than with a power of it.
    on_big_stack(|| {
        let advanced = |shape: &str, depth: usize| {
            let nest = format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
            let src = format!(
                "{}\nint main(void) {{ return 0; }}",
                shape.replace('@', &nest)
            );
            crate::c5::compiler::TOKENS_ADVANCED.with(|c| c.set(0));
            super::compile_str_bare(&src);
            crate::c5::compiler::TOKENS_ADVANCED.with(|c| c.get())
        };
        for shape in [
            "int x = @;",
            "int x = @ + 2;",
            "double d = @ * 2.5;",
            "int a[] = { 3, @, 4 };",
            "struct s { int a; long b; } v = { .b = @ };",
            "int f(void) { static int x = @; return x; }",
            "int g; int *p = @ ? &g : 0;",
        ] {
            let (small, large) = (advanced(shape, 30), advanced(shape, 480));
            assert!(
                large < small * 32,
                "`{shape}`: 16x the depth advanced {:.1}x the tokens ({small} -> {large})",
                large as f64 / small as f64
            );
        }
    });
}

#[test]
fn deep_global_initializer_expression_nesting_is_diagnosed() {
    let n = 2000;
    let src = format!("int x = {}1{};", "(".repeat(n), ")".repeat(n));
    expect_compile_error_on_big_stack(src, "nesting too deep");
}

#[test]
fn deep_declarator_nesting_is_diagnosed() {
    let n = 2000;
    let src = format!("int {}x{};", "(".repeat(n), ")".repeat(n));
    expect_compile_error_on_big_stack(src, "declarator nesting too deep");
}

#[test]
fn deep_initializer_brace_nesting_is_diagnosed() {
    let n = 2000;
    let src = format!(
        "int main(void) {{ int q[1] = {}1{}; return q[0]; }}",
        "{".repeat(n),
        "}".repeat(n)
    );
    expect_compile_error_on_big_stack(src, "initializer nesting too deep");
}

#[test]
fn deep_statement_block_nesting_is_diagnosed() {
    let n = 2000;
    let src = format!(
        "int main(void) {{ {}{} return 0; }}",
        "{".repeat(n),
        "}".repeat(n)
    );
    expect_compile_error_on_big_stack(src, "statement nesting too deep");
}

#[test]
fn c99_minimum_expression_nesting_compiles() {
    // C99 5.2.4.1: 63 nesting levels of parenthesized expressions
    // must be accepted; the depth bound sits far above this.
    let n = 63;
    let src = format!(
        "int main(void) {{ return {}0{}; }}",
        "(".repeat(n),
        ")".repeat(n)
    );
    on_big_stack(move || assert_eq!(super::run_str(&src), 0));
}

#[test]
fn constructor_attribute_is_recorded() {
    // GNU `__attribute__((constructor))` in leading and trailing
    // position, with and without a priority, plus a destructor. Each
    // defined function lands in `Program::init_funcs`; a plain function
    // does not.
    let src = "
        __attribute__((constructor)) void a(void) {}
        void b(void) __attribute__((constructor(101))) {}
        __attribute__((destructor)) void c(void) {}
        void plain(void) {}
        int main(void) { return 0; }
    ";
    // A Mach-O target registers its destructors from constructors instead.
    let prog = Compiler::with_options(
        src.into(),
        crate::badc_codegen::Target::LinuxX64,
        crate::CompileOptions::default().with_diag(super::diag_config(&["all"])),
    )
    .compile()
    .unwrap();
    let by_name = |n: &str| prog.init_funcs.iter().find(|f| f.name == n);
    let a = by_name("a").expect("a is a constructor");
    assert!(!a.is_destructor && a.priority.is_none());
    let b = by_name("b").expect("b is a constructor");
    assert!(!b.is_destructor && b.priority == Some(101));
    let c = by_name("c").expect("c is a destructor");
    assert!(c.is_destructor && c.priority.is_none());
    assert!(
        by_name("plain").is_none(),
        "plain function is not an init func"
    );
    assert!(by_name("main").is_none(), "main is not an init func");
}

#[test]
fn constructor_attribute_on_prototype_reaches_definition() {
    // The attribute on a separate declaration merges onto the later
    // definition, as part of the composite type, for the bare, priority
    // and destructor forms. A repeat on both declarations registers
    // once, and a static prototype-form constructor is not unused.
    let src = "
        void a(void) __attribute__((constructor));
        void a(void) {}
        void b(void) __attribute__((constructor(101)));
        void b(void) {}
        void c(void) __attribute__((destructor));
        void c(void) {}
        void d(void) __attribute__((constructor));
        __attribute__((constructor)) void d(void) {}
        static void e(void) __attribute__((constructor));
        static void e(void) {}
        int main(void) { return 0; }
    ";
    let prog = super::compile_str_bare_for(src, crate::badc_codegen::Target::LinuxX64);
    let by_name = |n: &str| prog.init_funcs.iter().find(|f| f.name == n);
    let a = by_name("a").expect("a is a constructor");
    assert!(!a.is_destructor && a.priority.is_none());
    let b = by_name("b").expect("b is a constructor");
    assert!(!b.is_destructor && b.priority == Some(101));
    let c = by_name("c").expect("c is a destructor");
    assert!(c.is_destructor && c.priority.is_none());
    assert_eq!(
        prog.init_funcs.iter().filter(|f| f.name == "d").count(),
        1,
        "attribute on both declarations registers once"
    );
    assert!(by_name("e").is_some(), "e is a constructor");
    let warns = prog
        .warnings
        .iter()
        .map(|w| w.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !warns.contains("unused function `e`"),
        "prototype-declared constructor must not be flagged unused; got:\n{warns}"
    );
}

#[test]
fn constructor_is_not_reported_unused() {
    // A `static` constructor / destructor has no in-source call site but
    // runs at startup / exit, so it must not draw the unused-function
    // diagnostic.
    let prog = super::compile_str_bare_with_diags(
        "__attribute__((constructor)) static void a(void) {}\n\
         __attribute__((destructor)) static void b(void) {}\n\
         static void really_unused(void) {}\n\
         int main(void) { return 0; }\n",
        &["all"],
    );
    let warns = prog
        .warnings
        .iter()
        .map(|w| w.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !warns.contains("unused function `a`") && !warns.contains("unused function `b`"),
        "constructor/destructor must not be flagged unused; got:\n{warns}"
    );
    assert!(
        warns.contains("unused function `really_unused`"),
        "a genuinely unused static function should still be flagged; got:\n{warns}"
    );
}

/// A `static` `main` is no program entry point: it is reported unused under
/// `-Wall`, hosted or freestanding, and clang's `-Wmain`, on by default,
/// flags each hosted `static` declaration of it. An external
/// `main` draws neither. `-Wno-main` and `-Wno-unused-function` silence
/// their rows.
#[test]
fn a_static_main_is_reported_and_an_external_one_is_not() {
    use crate::badc_codegen::diag::{Code, Level};
    use crate::{CompileOptions, Target};
    let codes = |src: &str, freestanding: bool, off: Option<Code>| -> Vec<Code> {
        let mut diag = super::diag_config(&["all"]);
        if let Some(code) = off {
            diag.set_level(code, Level::Ignore);
        }
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_freestanding(freestanding)
            .with_diag(diag);
        let program = Compiler::with_options(src.to_string(), Target::default_target(), opts)
            .compile()
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        program.warnings.iter().map(|w| w.code).collect()
    };
    let st = "static int main(void);\nstatic int main(void) { return 0; }\n";
    let ext = "int main(void);\nint main(void) { return 0; }\n";
    let (m, u) = (Code::MAIN, Code::UNUSED_FUNCTION);
    for (src, freestanding, off, want) in [
        (st, false, None, alloc::vec![m, m, u]),
        (st, true, None, alloc::vec![u]),
        (st, false, Some(m), alloc::vec![u]),
        (st, false, Some(u), alloc::vec![m, m]),
        (ext, false, None, alloc::vec![]),
        (ext, true, None, alloc::vec![]),
    ] {
        let got = codes(src, freestanding, off);
        assert_eq!(got, want, "{src} freestanding={freestanding} off={off:?}");
    }
}

#[test]
fn a_report_about_a_function_points_at_its_definition() {
    // A prototype ahead of the definition does not keep the position: a
    // report about the function names the line its body starts on.
    let prog = super::compile_str_bare_with_diags(
        "static int f(void);\n\
         int main(void) { return 0; }\n\
         static int f(void) { return 1; }\n",
        &["all"],
    );
    let warns = prog
        .warnings
        .iter()
        .map(|w| w.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        warns.contains(":3:12: warning: unused function `f`"),
        "the definition's line, not the prototype's; got:\n{warns}"
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_accepts_output_operands() {
    // GNU C `asm goto` outputs: valid on every exit path (the emitters
    // store outputs on the fall-through and each label trampoline).
    Compiler::new(
        "int f(int x) { int o; \
             __asm__ goto(\"nop\" : \"=r\"(o) : \"r\"(x) : : out); \
             return 1; out: return 2; } \
         int main(void) { return f(0); }"
            .to_string(),
    )
    .compile()
    .expect("asm goto with an output operand must compile");
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_rejects_unknown_label_name() {
    expect_compile_error(
        "int f(int x) { \
             __asm__ goto(\"jmp %l[nope]\" : : \"r\"(x) : : out); \
             return 1; out: return 2; } \
         int main(void) { return f(0); }",
        "`%l[nope]` names no listed label",
    );
}

/// An asm statement's operand names and `asm goto` labels are one
/// namespace: a repeat is an error.
#[cfg(feature = "inline-asm")]
#[test]
fn asm_repeated_operand_name_or_label_is_diagnosed() {
    for body in [
        "__asm__ goto(\"jz %l[out]\" : : \"r\"(x) : : out, out); return 1; out: return 0;",
        "__asm__ goto(\"jz %l[out]\" : : [out] \"r\"(x) : : out); return 1; out: return 0;",
        "int y; __asm__(\"mov %[a], %[a]\" : [a] \"=r\"(y) : [a] \"r\"(x)); return y;",
    ] {
        expect_compile_error(
            &alloc::format!("int f(int x) {{ {body} }}\nint main(void) {{ return f(0); }}"),
            "duplicate operand name",
        );
    }
    Compiler::new(
        "int f(int x) { __asm__ goto(\"\" : : [v] \"r\"(x) : : out, in); \
             return 1; in: return 2; out: return 0; } \
         int main(void) { return f(0); }"
            .to_string(),
    )
    .compile()
    .expect("distinct operand and label names compile");
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_rejects_label_number_out_of_range() {
    // One input operand: the only valid reference is `%l1`.
    expect_compile_error(
        "int f(int x) { \
             __asm__ goto(\"jmp %l5\" : : \"r\"(x) : : out); \
             return 1; out: return 2; } \
         int main(void) { return f(0); }",
        "`%l5` is out of range",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_rejects_label_number_below_operand_count() {
    // `%l0` names operand 0, not a label (labels number after all
    // operands, so the first label is `%l1` here).
    expect_compile_error(
        "int f(int x) { \
             __asm__ goto(\"jmp %l0\" : : \"r\"(x) : : out); \
             return 1; out: return 2; } \
         int main(void) { return f(0); }",
        "`%l0` is out of range",
    );
}

#[test]
fn auto_type_constraints() {
    // GNU `__auto_type` requires a single plain-identifier declarator
    // with an expression initializer.
    expect_compile_error(
        "int main(void) { __auto_type x = 1, y = 2; return x + y; }",
        "single declarator",
    );
    expect_compile_error(
        "int main(void) { __auto_type r = ({ __auto_type x = 1, y = 2; x; }); return r; }",
        "single declarator",
    );
    expect_compile_error(
        "int main(void) { __auto_type *p = 0; return 0; }",
        "plain identifier declarator",
    );
    expect_compile_error(
        "int main(void) { __auto_type z; return 0; }",
        "requires an initializer",
    );
    expect_compile_error(
        "int main(void) { __auto_type b = { 1 }; return b; }",
        "single expression",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_requires_a_label() {
    expect_compile_error(
        "int f(int x) { __asm__ goto(\"nop\" : : \"r\"(x) : :); return 1; } \
         int main(void) { return f(0); }",
        "at least one label is required",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_undefined_label_is_diagnosed() {
    // A listed label with no matching `name:` in the function body
    // rides the same unresolved-goto check as `goto name;`.
    expect_compile_error(
        "int f(int x) { \
             __asm__ goto(\"jmp %l[nowhere]\" : : \"r\"(x) : : nowhere); \
             return 1; } \
         int main(void) { return f(0); }",
        "unresolved label: nowhere",
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_goto_accepts_forward_and_backward_labels() {
    // Acceptance only (no native emit): both reference spellings and a
    // backward label parse and lower.
    super::compile_str_bare(
        "int f(int n) { int c = 0; \
         loop: c++; n--; \
             __asm__ goto(\"nop\" : : \"r\"(n) : : loop, done); \
             return c; \
         done: return c + 1; } \
         int main(void) { return f(1); }",
    );
}

#[test]
fn declarator_asm_label_renames_the_emitted_symbol() {
    // A GNU asm-label sets the assembler symbol name, as written; the
    // identifier keeps its own identity, so it stays the lookup key and the
    // only spelling the source may use.
    super::compile_str_bare("int g asm(\"g\"); int main(void) { return g; }");
    let p = super::compile_str_bare("int g asm(\"real_g\"); int main(void) { return g; }");
    let g = p
        .symbols
        .iter()
        .find(|s| s.name == "g")
        .expect("identifier stays the symbol-table key");
    let format = p.target.binary_format();
    assert_eq!(asm_symbol_spelling(format, g.link_name()), "real_g");
    // One identifier, one assembler name: restating it is fine, changing it
    // is not.
    super::compile_str_bare(
        "int f(void) asm(\"r\"); int f(void) asm(\"r\"); int f(void) { return 0; } \
         int main(void) { return f(); }",
    );
    expect_compile_error(
        "int f(void) asm(\"a\"); int f(void) asm(\"b\"); int main(void) { return 0; }",
        "conflicting assembler name `b` for `f`, already declared as `a`",
    );
}

/// An asm label belongs to the binding that states it: a declaration in an
/// inner scope takes its own and the enclosing binding's comes back at the
/// scope's exit (C99 6.2.1p4). A block-scope declaration with linkage names
/// the entity outside the function and shares its assembler name, which a
/// label it states gives that entity for the rest of the unit (6.2.2p4).
#[test]
fn an_asm_label_belongs_to_the_binding_that_states_it() {
    let p = super::compile_str_bare_for(
        "int y = 1;\n\
         int y2 asm(\"lbl_y2\") = 1;\n\
         int f(void) { { static int y asm(\"a_y\") = 2; return y++; } }\n\
         int g(void) { static int y asm(\"b_y\") = 3; return y++; }\n\
         int h(void) { { static int y2 asm(\"inner\") = 2; return y2++; } }\n\
         int k(void) { { static int y2 = 2; return y2++; } }\n\
         int e asm(\"E\");\n\
         int m(void) { int e = 1; { extern int e; return e; } }\n\
         int q(void);\n\
         int r(void) { int q(void) asm(\"Q\"); return q(); }\n\
         int q(void) { return 0; }\n\
         int main(void) { return f() + g() + h() + k() + y + y2 + m() + r(); }",
        crate::Target::LinuxX64,
    );
    let format = p.target.binary_format();
    let links = |name: &str| {
        let named = p.symbols.iter().filter(|s| s.name == name);
        named
            .map(|s| asm_symbol_spelling(format, s.link_name()).into_owned())
            .collect::<alloc::vec::Vec<_>>()
    };
    for (name, link) in [("y", "y"), ("y2", "lbl_y2"), ("e", "E"), ("q", "Q")] {
        assert_eq!(links(name), [link], "{name}");
    }
    for name in ["a_y", "b_y", "inner"] {
        assert_eq!(links(name), [name], "{name}");
    }
    assert!(p.symbols.iter().any(|s| s.name.starts_with("y2.")));
}

/// A file-scope function declaration records where it is, as an object's
/// does: a prototype in a bundled header, bound to the C library or not,
/// names that header and its line.
#[cfg(feature = "headers")]
#[test]
fn a_function_declaration_records_its_file_and_line() {
    let p = super::compile_str_bare_for(
        "#include <aio.h>\nint local(void);\nint main(void) { return local(); }\n",
        crate::Target::LinuxX64,
    );
    let site = |name: &str| {
        let s = p.symbols.iter().find(|s| s.name == name).expect("declared");
        let file = p.source_files[s.binding.decl_file as usize].clone();
        (file, s.binding.decl_line)
    };
    let (file, line) = site("aio_read");
    assert!(file == "aio.h" && line > 0, "{file}:{line}");
    assert_eq!(site("local").1, 2);
}

/// Every declarator of a declaration that derives nothing from its `void`
/// base type is bare `void`, wherever it stands in the list: a typedef of
/// it makes `(T)` the empty parameter list (C99 6.7.5.3p10) at file and
/// block scope, past a pointer and a function declarator before it.
#[test]
fn every_bare_void_declarator_of_a_list_is_a_void_typedef() {
    let p = super::compile_str_bare(
        "typedef void *P, V;\n\
         typedef void F(int), W;\n\
         int f(V);\n\
         int f(void) { return 3; }\n\
         int g(W) { return 4; }\n\
         int h(void);\n\
         int main(void) {\n\
           typedef void *Q, X;\n\
           int h(X);\n\
           return f() + g() + h();\n\
         }\n\
         int h(void) { return 5; }\n",
    );
    assert_eq!(super::Vm::new(p).run().unwrap(), 12);
}

/// A block-scope object that hides a file-scope register variable is an
/// ordinary object: only the outer binding names the register.
#[test]
fn a_local_hiding_a_global_register_variable_is_not_bound_to_it() {
    use crate::Target;
    for (t, reg) in [(Target::LinuxX64, "rsp"), (Target::LinuxAarch64, "sp")] {
        let src = alloc::format!(
            "register unsigned long sp asm(\"{reg}\");\n\
             long g(long a) {{ long r = 0; {{ long sp = a; r += sp; }}\n\
               {{ {{ long sp = a * 2; r += sp * 100; }} }} return r; }}\n\
             int main(void) {{ return g(4) == 804 ? 0 : 1; }}\n"
        );
        let program = Compiler::with_target(src, t).compile().unwrap();
        assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{t:?}");
    }
}

#[test]
fn register_asm_binding_constraints() {
    // `register T name asm("reg")` requires the `register` storage
    // class, a bindable register for the target, automatic storage,
    // and (for the stack / frame pointer) read-only use.
    // Without `register` the suffix is an asm-label, which an automatic
    // object has no symbol to carry; it is ignored with a warning.
    super::compile_str_bare("int main(void) { long x asm(\"rax\"); return 0; }");
    expect_compile_error(
        "int main(void) { register long x asm(\"nosuch\"); return (int)x; }",
        "is not a bindable register",
    );
    expect_compile_error(
        "int main(void) { static register long x asm(\"rax\"); return 0; }",
        "cannot be `static` or `extern`",
    );
    #[cfg(target_arch = "x86_64")]
    {
        expect_compile_error(
            "int main(void) { register long x asm(\"rsp\"); x = 5; return 0; }",
            "cannot write register variable",
        );
    }
    #[cfg(target_arch = "aarch64")]
    {
        expect_compile_error(
            "int main(void) { register long x asm(\"sp\"); x = 5; return 0; }",
            "cannot write register variable",
        );
        expect_compile_error(
            "int main(void) { register long x asm(\"x16\"); return 0; }",
            "reserved and cannot hold a register variable",
        );
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn register_asm_binding_target_specific_registers() {
    use crate::badc_codegen::target::Target;
    // x86-64: every GPR is bindable, including r10 / r11 (the asm
    // emitter picks its staging scratch around bound operands; a
    // hypercall-style ABI names r10 for an argument).
    let bind = |reg: &str| {
        format!(
            "int main(void) {{ register long v asm(\"{reg}\") = 1; long o; __asm__(\"movq %1, %0\" : \"=r\"(o) : \"r\"(v)); return (int)o; }}"
        )
    };
    for reg in ["r10", "r11"] {
        assert!(
            compile_for_target(&bind(reg), Target::LinuxX64).is_ok(),
            "x86-64 `{reg}` must be bindable"
        );
    }

    // AArch64: GCC's `rN` spelling aliases `xN` (the SMCCC headers spell
    // hypercall operands `asm("r0")`); x16/x17 stay reserved either way.
    for reg in ["r0", "r7", "x0"] {
        assert!(
            compile_for_target(&bind(reg), Target::LinuxAarch64).is_ok(),
            "aarch64 `{reg}` must be bindable"
        );
    }
    for reg in ["r16", "x16"] {
        let e = compile_for_target(&bind(reg), Target::LinuxAarch64).unwrap_err();
        assert!(
            e.contains("reserved and cannot hold a register variable"),
            "{e}"
        );
    }
}

#[test]
fn register_asm_binding_concatenates_adjacent_literals() {
    // C99 5.1.1.2 phase 6: the register-name operand of a register-asm
    // declarator joins adjacent string literals before resolving the
    // register. Macro-pasted headers spell the name in pieces, e.g.
    // `asm("%" "rdx")`.
    use crate::badc_codegen::target::Target;
    let x64 = Target::LinuxX64;
    let a64 = Target::LinuxAarch64;
    // Block-scope binding: `%`-prefixed and unprefixed splits, two and
    // three pieces, all equivalent to the single-literal spelling.
    for (form, target) in [
        ("\"%\" \"rdx\"", x64),
        ("\"r\" \"dx\"", x64),
        ("\"%\" \"r\" \"dx\"", x64),
        ("\"rd\" \"x\"", x64),
        ("\"x\" \"9\"", a64),
        ("\"x\" \"1\" \"9\"", a64),
    ] {
        let src =
            alloc::format!("int main(void){{ register long v asm({form}); return (int)v; }}\n");
        assert!(
            compile_for_target(&src, target).is_ok(),
            "split register name {form} should compile: {:?}",
            compile_for_target(&src, target).err()
        );
    }
    // File-scope stack-pointer binding uses the same suffix parser.
    assert!(
        compile_for_target(
            "register unsigned long sp asm(\"r\" \"sp\");\n\
             unsigned long f(void) { return sp; }\n\
             int main(void) { return 0; }\n",
            x64
        )
        .is_ok(),
        "file-scope split stack-pointer binding should compile"
    );
    // A split that joins to an unknown register is rejected, and the
    // diagnostic names the joined text rather than a partial piece.
    let err = compile_for_target(
        "int main(void) { register long v asm(\"no\" \"such\"); return (int)v; }\n",
        x64,
    )
    .expect_err("unknown joined register must be rejected");
    assert!(
        err.contains("nosuch") && err.contains("not a bindable register"),
        "diagnostic must name the joined register text: {err}"
    );
}

#[test]
fn file_scope_register_asm_binding() {
    // `register T name asm("reg")` at file scope: stack- / frame-pointer
    // bindings are accepted, repeatable, shadowable, and read-only; a
    // general-purpose register or a storage-class conflict is rejected.
    #[cfg(target_arch = "x86_64")]
    let (sp, fp, gp) = ("rsp", "rbp", "r12");
    #[cfg(target_arch = "aarch64")]
    let (sp, fp, gp) = ("sp", "x29", "x9");
    let ok = |src: &str| {
        Compiler::new(src.to_string())
            .compile()
            .unwrap_or_else(|e| panic!("expected accept, got {e}"))
    };
    // Repeat declaration (header re-inclusion), reads from several
    // functions, shadowing by a local and by a parameter.
    let prog = ok(&format!(
        "register unsigned long sp_reg asm(\"{sp}\");\n\
         register unsigned long sp_reg asm(\"{sp}\");\n\
         unsigned long f(void) {{ return sp_reg; }}\n\
         unsigned long g(int sp_reg) {{ return (unsigned long)sp_reg; }}\n\
         int main(void) {{ unsigned long v = sp_reg; {{ long sp_reg = 3; v += (unsigned long)sp_reg; }} return (int)(v == 0); }}\n"
    ));
    // No storage and no symbol: the binding is not a data global.
    assert!(
        !prog
            .symbols
            .iter()
            .any(|s| s.name == "sp_reg" && s.class == crate::c5::token::Token::Glo as i64),
        "file-scope register variable must not become a data global"
    );
    expect_compile_error(
        &format!("register long x asm(\"{gp}\"); int main(void) {{ return (int)x; }}"),
        &format!("register `{gp}` unsuitable for global register variables on this target"),
    );
    expect_compile_error(
        &format!("static register long x asm(\"{sp}\"); int main(void) {{ return 0; }}"),
        "cannot be `static` or `extern`",
    );
    expect_compile_error(
        &format!("register long x asm(\"{sp}\") = 1; int main(void) {{ return 0; }}"),
        "cannot be initialized",
    );
    expect_compile_error(
        &format!("register long x asm(\"{sp}\"); int main(void) {{ x = 1; return 0; }}"),
        "cannot write register variable",
    );
    expect_compile_error(
        &format!(
            "register long x asm(\"{sp}\"); register long x asm(\"{fp}\"); int main(void) {{ return 0; }}"
        ),
        "conflicts with a prior declaration",
    );
    expect_compile_error(
        &format!("int x; register long x asm(\"{sp}\"); int main(void) {{ return 0; }}"),
        "conflicts with a prior declaration",
    );
    // Without `register` the declarator asm suffix is a GNU asm-label, which
    // renames the emitted symbol rather than binding a register.
    let p = super::compile_str_bare("long x asm(\"renamed\"); int main(void) { return 0; }");
    let x = p.symbols.iter().find(|s| s.name == "x").expect("x");
    let format = p.target.binary_format();
    assert_eq!(asm_symbol_spelling(format, x.link_name()), "renamed");
}

/// Windows and Darwin reserve x18, AAPCS64's platform register (Windows
/// keeps the TEB pointer there), so a file-scope variable may name it, and
/// a read is a move from x18 (`add x0, x18, #0`).
#[cfg(feature = "native-emit")]
#[test]
fn a_platform_register_variable_reads_x18() {
    use crate::{CompileOptions, NativeOptions, OutputKind, Target, emit_native_with_options};
    let src = "register void *teb __asm__(\"x18\");\nvoid *current(void) { return teb; }\n";
    let move_from_x18 = 0x9100_0240u32.to_le_bytes();
    for target in [Target::WindowsAarch64, Target::MacOSAarch64] {
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        let nopts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..Default::default()
        };
        let obj = emit_native_with_options(&program, target, nopts).expect("emit");
        assert!(
            obj.windows(4).any(|w| w == move_from_x18),
            "{target:?}: no move from x18"
        );
    }
}

#[test]
fn a_file_scope_register_variable_names_the_reserved_platform_register() {
    // Every register a function may allocate is refused, x18 on Linux
    // included.
    use crate::Target;
    // The 32-bit view.
    compile_for_target(
        "register unsigned int lo asm(\"w18\"); int main(void) { return (int)lo; }",
        Target::WindowsAarch64,
    )
    .expect("w18");
    let unsuitable = "unsuitable for global register variables on this target";
    for (target, decl, needle) in [
        (
            Target::LinuxAarch64,
            "register void *r asm(\"x18\");",
            unsuitable,
        ),
        (
            Target::WindowsAarch64,
            "register void *r asm(\"x17\");",
            unsuitable,
        ),
        (
            Target::MacOSAarch64,
            "register void *r asm(\"x9\");",
            unsuitable,
        ),
        (
            Target::WindowsX64,
            "register void *r asm(\"rbx\");",
            unsuitable,
        ),
        (
            Target::WindowsAarch64,
            "register void *r asm(\"x18\") = 0;",
            "cannot be initialized",
        ),
        (
            Target::WindowsAarch64,
            "register char r asm(\"x18\");",
            "size of register `x18` does not match variable size",
        ),
        (
            Target::WindowsAarch64,
            "register void *r asm(\"x18\"); void w(void) { r = 0; }",
            "cannot write register variable",
        ),
        // A block-scope binding is an operand binding, which the emitters
        // cannot give x18.
        (
            Target::WindowsAarch64,
            "void l(void) { register void *r asm(\"x18\"); (void)r; }",
            "reserved and cannot hold a register variable",
        ),
    ] {
        let err = compile_for_target(decl, target).expect_err(decl);
        assert!(err.contains(needle), "{target:?} {decl}: {err}");
    }
}

#[test]
fn two_identifiers_in_declarator_position_are_rejected() {
    // C99 6.7p1: the declarators of one declaration are comma-separated
    // and the list ends at `;`. A second identifier after a declarator is
    // a syntax error at both file and block scope; a bare identifier that
    // is not a recognized type qualifier must not be read as one.
    for src in [
        "int foo bar; int main(void) { return 0; }",
        "int a b c; int main(void) { return 0; }",
        "extern int foo bar; int main(void) { return 0; }",
        "static int foo bar; int main(void) { return 0; }",
        "int *p q; int main(void) { return 0; }",
        "int a = 1 b; int main(void) { return 0; }",
        "int main(void) { int foo bar; return 0; }",
        "int main(void) { int a = 1 b; return 0; }",
    ] {
        expect_compile_error(src, "expected `,` or `;` after declarator");
    }
}

#[test]
fn seg_address_space_qualifiers_parse_as_qualifiers() {
    // `__seg_gs` / `__seg_fs` are x86 named-address-space qualifiers, valid
    // wherever `const` / `volatile` are: on a base type, in a cast, and
    // trailing a `typeof` operand. None of these shapes access the segment
    // (address computation only), so they lower on any target.
    for src in [
        "int __seg_gs g; int main(void){ return 0; }",
        "int __seg_fs f; int main(void){ return 0; }",
        "void f(unsigned long *p){ unsigned long __seg_gs *q = \
         (unsigned long __seg_gs *)p; (void)q; } int main(void){ return 0; }",
        "extern unsigned long v; void g(void){ unsigned long __seg_gs *q = \
         (typeof(v) __seg_gs *)(__UINTPTR_TYPE__)&v; (void)q; } int main(void){ return 0; }",
    ] {
        Compiler::new(src.to_string())
            .compile()
            .unwrap_or_else(|e| panic!("expected `{src}` to compile, got {e}"));
    }
}

#[test]
fn seg_qualified_automatic_storage_is_rejected() {
    // TR 18037 5.1.2: an object in a named address space needs static
    // storage. A local or parameter object in `__seg_gs` is rejected; a
    // pointer *into* the space carries the qualifier on the pointee and
    // stays valid automatic storage (asserted by the accept cases above).
    for src in [
        "int f(void){ int __seg_gs x; x = 1; return x; } int main(void){ return 0; }",
        "int f(int __seg_gs x){ return x; } int main(void){ return 0; }",
    ] {
        let err = Compiler::new(src.to_string())
            .compile()
            .expect_err("seg-qualified automatic storage must be rejected")
            .to_string();
        assert!(
            err.contains("a named address space requires static storage"),
            "unexpected diagnostic for `{src}`: {err}"
        );
    }
}

// Reaches the SSA walk (via native emit), so it needs `native-emit`.
#[cfg(feature = "native-emit")]
#[test]
fn direct_seg_access_lowers_on_x86_and_is_rejected_elsewhere() {
    use crate::{NativeOptions, Target};
    // A direct read / write through a `__seg_gs` / `__seg_fs` pointer lowers to
    // a segment-prefixed access on x86 (the encoding is asserted in the linker
    // tests). A target without segment registers has no lowering and rejects
    // rather than dropping the qualifier (a silent wrong-address access).
    let emit = |src: &str, target: Target| {
        let program = Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("parse");
        crate::badc_backend::object::emit_native_single_tu_for_test(
            &program,
            target,
            NativeOptions::default(),
        )
    };
    let read = "extern unsigned long v; unsigned long r(void){ \
         return *(unsigned long __seg_gs *)(__UINTPTR_TYPE__)&v; } int main(void){ return 0; }";
    let write = "extern unsigned long v; void w(unsigned long x){ \
         *(unsigned long __seg_gs *)(__UINTPTR_TYPE__)&v = x; } int main(void){ return 0; }";
    if cfg!(badc_x86_64) {
        emit(read, Target::LinuxX64).expect("x86 seg read lowers");
        emit(write, Target::LinuxX64).expect("x86 seg write lowers");
    }
    if cfg!(badc_aarch64) {
        let read_err = emit(read, Target::LinuxAarch64)
            .expect_err("aarch64 rejects a direct seg read")
            .to_string();
        let write_err = emit(write, Target::LinuxAarch64)
            .expect_err("aarch64 rejects a direct seg write")
            .to_string();
        assert!(read_err.contains("__seg_gs/__seg_fs access (x86 only)"));
        assert!(write_err.contains("__seg_gs/__seg_fs access (x86 only)"));
    }
}

#[test]
fn declaration_lists_still_parse() {
    // The separator check must not disturb the legitimate shapes: multiple
    // declarators, initializers, pointers, arrays and their designators,
    // prototypes, typedef and tag names, attributes and old-style
    // parameter declarations.
    let ok = |src: &str| {
        Compiler::new(src.to_string())
            .compile()
            .unwrap_or_else(|e| panic!("expected accept for {src:?}, got {e}"))
    };
    ok("int a, b; int main(void) { return a + b; }");
    ok("int *p, q = 3; int main(void) { return q; }");
    ok("int a[3] = {1, 2, 3}, b = 4; int main(void) { return a[0] + b; }");
    ok("int m[2][2] = {[0][1] = 3, [1][0] = 4}; int main(void) { return m[0][1]; }");
    ok(
        "struct P { int x, y; }; struct P a[2] = {{1, 2}, {3, 4}}, b = {5, 6}; \
        int main(void) { return a[0].x + b.x; }",
    );
    ok("int f(int), g(void); int main(void) { return g(); }");
    ok("typedef int mi; mi v; int main(void) { return v; }");
    ok("typedef int A, B; int main(void) { A a = 1; B b = 2; return a + b; }");
    ok("typedef int (*F)(int); F a, b; int main(void) { return a == b; }");
    ok("struct S { int m; }; struct S s; int main(void) { return s.m; }");
    ok("enum E { A, B }; enum E e; int main(void) { return e; }");
    ok("int x __attribute__((unused)); int main(void) { return 0; }");
    ok("extern int e; int main(void) { return e; }");
    ok("char *s = \"a\", *t = \"b\"; int main(void) { return s[0] + t[0]; }");
    // Old-style definition: the parameter declarations are their own
    // declarations, each ending at its `;`.
    ok("int f(a, b) int a; int b; { return a + b; } int main(void) { return f(1, 2); }");
    ok("int main(void) { int a = 1, *p = &a, c[2] = {1, 2}; return a + *p + c[0]; }");
    ok("int main(void) { typedef int T; T v = 1; return v; }");
    ok("int main(void) { static int s = 5; return s; }");
}

#[cfg(feature = "inline-asm")]
#[test]
fn asm_output_operand_lvalue_matrix() {
    // A stack- / frame-pointer register variable names a register, not an
    // object: it is a valid output operand even though it has no address.
    // Everything else keeps the lvalue requirement, including
    // `__builtin_frame_address`, which reads back as the same intrinsic a
    // frame-pointer register variable does but is not an lvalue.
    #[cfg(target_arch = "x86_64")]
    let (sp, fp, gp) = ("rsp", "rbp", "r12");
    #[cfg(target_arch = "aarch64")]
    let (sp, fp, gp) = ("sp", "x29", "x9");
    let ok = |src: &str| {
        Compiler::new(src.to_string())
            .compile()
            .unwrap_or_else(|e| panic!("expected accept for {src:?}, got {e}"))
    };
    // A stack- / frame-pointer operand binds on x86_64. AArch64's asm
    // surface is pattern-matched rather than constraint-driven, so it
    // diagnoses the operand instead of binding it.
    #[cfg(target_arch = "x86_64")]
    let sp_fp_operand = ok;
    #[cfg(target_arch = "aarch64")]
    let sp_fp_operand = |src: &str| {
        expect_compile_error(src, "register variable operand is not supported");
    };
    // File-scope binding used as a read-write output: a template that
    // perturbs the stack pointer declares it this way.
    sp_fp_operand(&format!(
        "register unsigned long sp_reg asm(\"{sp}\");\n\
         int main(void) {{ return 0; }} void f(void) {{ __asm__ __volatile__(\"\" : \"+r\"(sp_reg) : : \"memory\"); }}"
    ));
    // Block-scope bindings, write-only and read-write, stack and frame.
    sp_fp_operand(&format!(
        "int main(void) {{ return 0; }} void f(void) {{ register unsigned long s asm(\"{sp}\"); \
         __asm__ __volatile__(\"\" : \"=r\"(s) : : \"memory\"); }}"
    ));
    sp_fp_operand(&format!(
        "int main(void) {{ return 0; }} void f(void) {{ register unsigned long b asm(\"{fp}\"); \
         __asm__ __volatile__(\"\" : \"+r\"(b) : : \"memory\"); }}"
    ));
    // A general-purpose register variable and the ordinary lvalue forms
    // keep working as outputs.
    ok(&format!(
        "int main(void) {{ return 0; }} void f(void) {{ register long r asm(\"{gp}\"); \
         __asm__ __volatile__(\"\" : \"=r\"(r)); }}"
    ));
    ok("struct S { int m; }; \
        int main(void) { return 0; } void f(struct S *p, int *q, int a[2]) { int v; \
        __asm__(\"\" : \"=r\"(v)); __asm__(\"\" : \"=r\"(p->m)); \
        __asm__(\"\" : \"=r\"(*q)); __asm__(\"\" : \"=r\"(a[1])); }");
    // Genuine rvalues stay rejected: a call result, a cast, and the
    // frame-address intrinsic.
    expect_compile_error(
        "int g(void); int main(void) { return 0; } void f(void) { __asm__(\"\" : \"=r\"(g())); }",
        "output operand must be an lvalue",
    );
    expect_compile_error(
        "int main(void) { return 0; } void f(long a) { __asm__(\"\" : \"=r\"((int)a)); }",
        "output operand must be an lvalue",
    );
    expect_compile_error(
        "int main(void) { return 0; } void f(void) { __asm__(\"\" : \"=r\"(__builtin_frame_address(0))); }",
        "output operand must be an lvalue",
    );
    // A memory operand still needs an address.
    expect_compile_error(
        "int g(void); int main(void) { return 0; } void f(void) { int r; __asm__(\"\" : \"=r\"(r) : \"m\"(g())); }",
        "not directly addressable",
    );
}

/// A file-scope `asm` the assembler rejects is reported at its own line,
/// not at the line after the `;` that ends it.
#[test]
fn a_file_scope_asm_error_names_its_line() {
    let src =
        "int x;\n__asm__(\".section .data\\n.bogus 1\\n.text\");\nint main(void) { return 0; }\n";
    let e = Compiler::new(src.to_string()).compile().unwrap_err();
    let lines: Vec<u32> = (e.diagnostics().iter())
        .filter_map(|d| d.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [2], "{e}");
}

#[cfg(feature = "assembler")]
#[test]
fn file_scope_asm_constraints() {
    // `asm("...")` between declarations accepts section data
    // directives (and an empty template); instructions, operands,
    // `goto`, and malformed section stacks are rejected.
    let ok = |src: &str| {
        Compiler::new(src.to_string())
            .compile()
            .unwrap_or_else(|e| panic!("expected accept, got {e}"));
    };
    ok("asm(\"\"); int main(void) { return 0; }");
    ok(
        "__asm__(\".pushsection .note.x,\\\"a\\\"\\n.long 1\\n.popsection\");\n\
        int main(void) { return 0; }",
    );
    ok(
        "asm volatile(\".section .modinfo,\\\"a\\\"\\n.asciz \\\"v=1\\\"\\n.previous\");\n\
        int main(void) { return 0; }",
    );
    // `.globl` / `.global` outside a section gives the named symbol
    // external linkage; a name this unit does not define has no effect.
    ok("static int f(void) { return 0; } asm(\".globl f\"); int main(void) { return f(); }");
    ok("static int v = 1; __asm__(\".global v\"); int main(void) { return v - 1; }");
    ok("asm(\".globl f\"); static int f(void) { return 0; } int main(void) { return f(); }");
    ok("asm(\".globl nosuchsymbol\"); int main(void) { return 0; }");
    ok("static int f(void) { return 0; }\n\
         asm(\".pushsection .a,\\\"a\\\"\\n.quad 1\\n.popsection\\n.globl f\");\n\
         int main(void) { return f(); }");
    // A bare instruction at file scope assembles into the current section,
    // `.text` (`asm("nop")` emits a nop there). File-scope
    // instruction assembly is x86-only, so pin the target rather than the host.
    Compiler::with_target(
        "asm(\"nop\"); int main(void) { return 0; }".to_string(),
        crate::badc_codegen::Target::LinuxX64,
    )
    .compile()
    .unwrap_or_else(|e| panic!("expected accept, got {e}"));
    // `.globl` with no operand is not a directive this accepts.
    expect_compile_error(
        "asm(\".globl\"); int main(void) { return 0; }",
        "bad `.globl` operand",
    );
    expect_compile_error(
        "asm(\".pushsection .a,\\\"a\\\"\\n.quad 1\\n.popsection\" : : \"r\"(1));\n\
         int main(void) { return 0; }",
        "operands are not supported at file scope",
    );
    expect_compile_error(
        "asm goto(\"x\"); int main(void) { return 0; }",
        "`asm goto` is not supported at file scope",
    );
    expect_compile_error(
        "asm(\".pushsection .a,\\\"a\\\"\\n.long %0\\n.popsection\");\n\
         int main(void) { return 0; }",
        "no operands at file scope",
    );
    expect_compile_error(
        "asm(\".pushsection .a,\\\"a\\\"\\n.popsection\\n.popsection\");\n\
         int main(void) { return 0; }",
        "`.popsection` without `.pushsection`",
    );
    expect_compile_error(
        "asm(\".pushsection .a,\\\"a\\\"\\n.unknowndir 1\\n.popsection\");\n\
         int main(void) { return 0; }",
        "unsupported directive",
    );
}

#[test]
fn section_and_alias_operand_constraints() {
    // `section` / `alias` take a string-literal operand; an alias
    // target must be defined somewhere in the unit (the definition may
    // follow the alias declarator).
    expect_compile_error(
        "__attribute__((section(data))) int x; int main(void) { return x; }",
        "must be a string literal",
    );
    expect_compile_error(
        "int aka(void) __attribute__((alias(\"missing\")));\n\
         int main(void) { return aka(); }",
        "not a function defined in this unit",
    );
    expect_compile_error(
        "int aka __attribute__((alias(\"missing_obj\")));\n\
         int main(void) { return aka; }",
        "not an object defined in this unit",
    );
}

fn expect_compiles(src: &str, what: &str) {
    assert!(
        Compiler::new(src.to_string()).compile().is_ok(),
        "{} should compile, got {:?}",
        what,
        Compiler::new(src.to_string()).compile().err(),
    );
}

#[test]
fn empty_declaration_accepted_where_gcc_accepts_it() {
    // A stray `;` declares nothing. An empty declaration in a struct/union
    // member list and at file scope is accepted as an extension (diagnosed
    // only under `-pedantic`).
    expect_compiles(
        "struct S { void *lock;; };\n\
         int main(void) { struct S s; s.lock = 0; return s.lock != 0; }",
        "a trailing `;` in a member list",
    );
    expect_compiles(
        "struct S { ; int x; };\n\
         int main(void) { struct S s; s.x = 0; return s.x; }",
        "a leading `;` in a member list",
    );
    expect_compiles(
        "struct S { ; };\n\
         int main(void) { struct S s; (void)s; return 0; }",
        "a member list holding only `;`",
    );
    expect_compiles(
        "union U { int a;;; long b; };\n\
         int main(void) { union U u; u.a = 0; return u.a; }",
        "repeated `;` in a union member list",
    );
    expect_compiles(
        "int a;;\n; int b;\n\
         int main(void) { a = 0; b = 0; return a + b; }",
        "an empty declaration at file scope",
    );
}

#[test]
fn empty_declaration_in_enum_list_rejected() {
    // A `;` in an enumerator list is rejected ("expected ',' or '}'"):
    // the member-list extension does not extend here.
    expect_syntax_error(
        "enum E { A;, B };\n\
         int main(void) { return A; }",
        "expected `,` or `}` after enumerator (got `;`)",
    );
}

#[test]
fn conditional_pointer_arm_result_type() {
    // C99 6.5.15p6, checked through `sizeof` of the dereferenced
    // result. A null pointer constant is a value, not a spelling:
    // `(void *)0` yields the other arm's type but `(void *)(x * 0)`
    // does not. Contrasted against gcc and clang.
    let cases: &[(&str, &str)] = &[
        (
            "void* vs int* yields void*",
            "sizeof(*(8 ? ((void *)((long)(g) * 0l)) : (int *)8)) == 1",
        ),
        (
            "arm order does not matter",
            "sizeof(*(8 ? (int *)8 : ((void *)((long)(g) * 0l)))) == 1",
        ),
        (
            "(void*)0 is a null pointer constant",
            "sizeof(*(8 ? (void *)0 : (int *)8)) == sizeof(int)",
        ),
        (
            "folded zero is a null pointer constant",
            "sizeof(*(8 ? (void *)((long)0 * 0l) : (int *)8)) == sizeof(int)",
        ),
        (
            "struct* survives a null pointer constant",
            "sizeof(*(g ? (struct s *)&g : (void *)0)) == 2 * sizeof(int)",
        ),
        (
            "struct* survives a plain 0",
            "sizeof(*(g ? (struct s *)&g : 0)) == 2 * sizeof(int)",
        ),
        (
            "void* beats struct*",
            "sizeof(*(g ? (void *)&g : (struct s *)&g)) == 1",
        ),
    ];
    for (what, cond) in cases {
        let src = alloc::format!(
            "struct s {{ int a; int b; }};\n\
             int g;\n\
             int main(void) {{ return !({cond}); }}\n"
        );
        expect_compiles(&src, what);
    }
}

#[test]
fn aggregate_with_no_named_member_is_zero_sized() {
    // GNU C gives a struct with no named member size 0 (C++ floors it
    // at 1). The compile-time assertion idiom
    // `sizeof(struct { int:-!!(e); })` depends on the 0.
    expect_compiles(
        "int main(void) { return sizeof(struct {}) + sizeof(struct { int : 0; }); }",
        "a struct with no named member",
    );
}

#[test]
fn member_of_incomplete_aggregate_type_rejected() {
    // C99 6.7.2.1p2: a member has complete type; 6.7.5.2p1: so has the
    // element of an array.
    expect_compile_error(
        "struct fwd; struct s { struct fwd f; }; int main(void) { return 0; }",
        "incomplete type",
    );
    expect_compile_error(
        "struct fwd; struct s { struct fwd f[2]; }; int main(void) { return 0; }",
        "array has incomplete element type `struct fwd`",
    );
    // A complete but zero-sized member stays accepted.
    expect_compiles(
        "struct s { struct {} e; int x; };\n\
         int main(void) { struct s v; v.x = 0; return v.x; }",
        "an empty struct member",
    );
}

/// Compile `src` for `target`, returning the error text on failure.
fn compile_for_target(
    src: &str,
    target: crate::badc_codegen::target::Target,
) -> Result<(), alloc::string::String> {
    super::Compiler::with_target(alloc::string::String::from(src), target)
        .compile()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[test]
fn static_float_initializers_read_const_objects_at_target_precision() {
    use crate::Target;
    let src = r#"
        static const float one = 1.0f;
        static const double a = one / 2.0, c = a;
        static const long double b = 0x1p-70L, d = b + a;
        static const struct { long double x; } table[] = {{ 0x1p-70L }};
        static const long double from_member = table[0].x;
        _Static_assert(c == 0.5, "double");
        _Static_assert(d == 0x1p-70L + 0.5, "sum");
        _Static_assert(from_member == 0x1p-70L, "member");
        int main(void) { return 0; }
    "#;
    for target in Target::ALL {
        compile_for_target(src, target).unwrap_or_else(|e| panic!("{target:?}: {e}"));
    }
    for decl in [
        "static double",
        "extern const double",
        "static const volatile double",
    ] {
        let src =
            format!("{decl} value; static double copy = value; int main(void) {{ return 0; }}");
        let err = compile_for_target(&src, Target::LinuxX64).unwrap_err();
        assert!(err.contains("constant expression expected"), "{err}");
    }
}

#[test]
fn floating_initializer_diagnostics_follow_the_destination() {
    for src in [
        "static int n = 1; static double y = n;",
        "static const volatile int n = 1; static double y = n;",
        "static const volatile struct { double x; } s = {1}; static double y = s.x;",
        "static const struct { volatile double x; } s = {1}; static double y = s.x;",
        "struct S { double x; }; static const struct { volatile struct S s; } a = {{1}}; static double y = a.s.x;",
        "static int n = 1; static struct { double y; } s = {n};",
        "int f(void) { const volatile double x = 1; static double y = x; return y; }",
    ] {
        let err = compile_for_target(src, crate::Target::LinuxX64).unwrap_err();
        assert!(err.contains("constant expression expected"), "{src}: {err}");
    }
    let src = "static const struct { volatile double x; double y; } s = {1, 2};
               static const double y = s.y; _Static_assert(y == 2, \"value\");
               int main(void) { return 0; }";
    compile_for_target(src, crate::Target::LinuxX64).unwrap();
}

#[test]
fn typedef_aligned_type_attribute_layout_linux_x64() {
    // A GNU `aligned(N)` type attribute on a typedef sets the aliased
    // type's alignment. Pinned to LinuxX64 (LP64) so the exact ABI sizes
    // and offsets are locked: a reducing `aligned(4)` lowers an 8-byte
    // type's field to a 4-byte boundary; an increasing `aligned(16)`
    // raises it. Any layout drift fails the `_Static_assert`s below.
    let src = "\
        typedef unsigned long long __attribute__((aligned(4))) u64a4;\n\
        typedef int __attribute__((aligned(16))) i16;\n\
        struct SR { int a; u64a4 b; };\n\
        struct SI { char a; i16 b; };\n\
        _Static_assert(__alignof__(u64a4) == 4, \"reduce\");\n\
        _Static_assert(__alignof__(i16) == 16, \"increase\");\n\
        _Static_assert(sizeof(struct SR) == 12, \"SR size\");\n\
        _Static_assert(__builtin_offsetof(struct SR, b) == 4, \"SR off\");\n\
        _Static_assert(sizeof(struct SI) == 32, \"SI size\");\n\
        _Static_assert(__builtin_offsetof(struct SI, b) == 16, \"SI off\");\n\
        int main(void) {\n\
            typedef unsigned long long __attribute__((aligned(4))) lu64;\n\
            struct BR { int a; lu64 b; };\n\
            struct After { int a; unsigned long long b; };\n\
            _Static_assert(sizeof(struct BR) == 12, \"block reduce\");\n\
            _Static_assert(sizeof(struct After) == 16, \"no attribute leak\");\n\
            return 0;\n\
        }\n";
    assert!(
        compile_for_target(src, crate::badc_codegen::target::Target::LinuxX64).is_ok(),
        "aligned-typedef layout must match the LP64 ABI: {:?}",
        compile_for_target(src, crate::badc_codegen::target::Target::LinuxX64).err()
    );
}

#[cfg(feature = "inline-asm")]
#[test]
fn stack_pointer_register_variable_as_asm_operand() {
    // An `r` operand naming a register variable binds to that
    // register. The stack and frame pointers have no storage behind
    // them, so such an operand transfers no value: `"+r"` marks the
    // block as reading and disturbing the register rather than
    // requesting a new one be installed.
    let x64 = crate::badc_codegen::target::Target::LinuxX64;
    let decl = "register unsigned long csp asm(\"rsp\");\n\
                register unsigned long cfp asm(\"rbp\");\n\
                void ext(void);\n";
    for (what, body) in [
        (
            "a read-write stack-pointer marker",
            "asm volatile(\"call ext\" : \"+r\"(csp) :: \"memory\");",
        ),
        (
            "a stack-pointer input",
            "unsigned long o; asm(\"movq %1, %0\" : \"=r\"(o) : \"r\"(csp)); (void)o;",
        ),
        (
            "a stack-pointer output",
            "asm volatile(\"nop\" : \"=r\"(csp));",
        ),
        (
            "a frame-pointer input",
            "unsigned long o; asm(\"movq %1, %0\" : \"=r\"(o) : \"r\"(cfp)); (void)o;",
        ),
        (
            "a non-bare stack-pointer expression",
            "unsigned long o; asm(\"movq %1, %0\" : \"=r\"(o) : \"r\"(csp + 8)); (void)o;",
        ),
    ] {
        let src = alloc::format!("{decl}int main(void) {{ {body} return 0; }}\n");
        assert!(
            compile_for_target(&src, x64).is_ok(),
            "{what} should compile: {:?}",
            compile_for_target(&src, x64).err(),
        );
    }

    // Assigning to a storage-less register variable stays rejected:
    // the frame layout owns the stack pointer, so badc will not emit a
    // write it cannot honor.
    let src = alloc::format!("{decl}int main(void) {{ csp = 0; return 0; }}\n");
    let err = compile_for_target(&src, x64).expect_err("assignment must be rejected");
    assert!(
        err.contains("cannot write register variable"),
        "unexpected error: {err}"
    );
}

#[test]
fn nested_block_declaration_diagnostics_match_the_function_body() {
    // A declaration inside a nested block goes through the same parser as
    // one at the function-body top level, so it is held to the same
    // constraints.

    // C99 6.7p3: an identifier with no linkage is declared once per scope.
    expect_compile_error(
        "int main(void) { { int a = 1; int a = 2; return a; } }",
        "duplicate local definition",
    );
    // A second identifier after a declarator ends the declaration; it is a
    // syntax error, not another declarator. This is how an unrecognized
    // type qualifier reads, so accepting it silently declares an extra
    // object of the base type.
    expect_compile_error(
        "int main(void) { { int a b; return 0; } }",
        "expected `,` or `;` after declarator",
    );
    // Redeclaring in an inner scope stays legal (C99 6.2.1p4).
    let shadowing = "int main(void) { int a = 1; { int a = 2; if (a != 2) return 1; } \
                     return a == 1 ? 0 : 2; }";
    assert!(
        Compiler::new(shadowing.to_string()).compile().is_ok(),
        "an inner-scope redeclaration must stay accepted"
    );
}

#[test]
fn enum_redeclaration_in_same_scope_is_diagnosed() {
    // C99 6.2.1p4: parameters share the function body's outermost scope,
    // and 6.7p3 allows one no-linkage declaration per scope, so an
    // enumerator there redeclares the parameter.
    expect_compile_error(
        "int f(int x) { enum { x = 3 }; return 0; } int main(void) { return f(1); }",
        "redeclaration of `x` in the same scope",
    );
    // Same constraint between two function-body declarations, in either
    // order, and inside one nested block.
    expect_compile_error(
        "int main(void) { int y = 1; enum { y }; return y; }",
        "redeclaration of `y` in the same scope",
    );
    expect_compile_error(
        "int main(void) { enum { y }; int y = 1; return y; }",
        "duplicate local definition",
    );
    expect_compile_error(
        "int main(void) { { int z = 1; enum { z }; return z; } }",
        "redeclaration of `z` in the same scope",
    );
}

#[test]
fn enum_constant_unbinds_at_scope_exit() {
    // C99 6.2.1p4: the enumerator shadows the file-scope object inside
    // its block and the object returns at block exit.
    let block = "int x = 7;\n\
                 int f(void) { { enum { x = 3 }; if (x != 3) return 1; } return x == 7 ? 0 : 2; }\n\
                 int main(void) { return f(); }";
    let prog = Compiler::new(block.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
    // Function-body scope: restored at function exit, so the next
    // function reads the file-scope object again.
    let body = "int x = 7;\n\
                int f(void) { enum { x = 3 }; return x; }\n\
                int g(void) { return x; }\n\
                int main(void) { return f() == 3 && g() == 7 ? 0 : 1; }";
    let prog = Compiler::new(body.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

#[test]
fn block_fn_declaration_unbinds_at_scope_exit() {
    // In scope, the declaration resolves the call against the later
    // definition (C99 6.2.2p4: one entity with external linkage).
    let ok = "int f(void) { int one8(void); return one8(); }\n\
              int one8(void) { return 8; }\n\
              int main(void) { return f() == 8 ? 0 : 1; }";
    let prog = Compiler::new(ok.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
    // Out of scope the name is undeclared again (C99 6.2.1p4).
    expect_compile_error(
        "void f(void) { { int q8(void); } } int main(void) { return q8 != 0; }",
        "undefined variable q8",
    );
    // A later declarator of the same name in the same scope is a
    // no-linkage redeclaration (C99 6.7p3).
    expect_compile_error(
        "int main(void) { int q9(void); int q9 = 1; return q9; }",
        "duplicate local definition",
    );
    // A bare-function-type declarator (`F g;`) binds the same way and
    // unbinds with its block.
    let td = "typedef int F(void);\n\
              int f(void) { F one9; return one9(); }\n\
              int one9(void) { return 9; }\n\
              int main(void) { return f() == 9 ? 0 : 1; }";
    let prog = Compiler::new(td.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
    expect_compile_error(
        "typedef int F(void); void f(void) { { F q10; } } int main(void) { return q10 != 0; }",
        "undefined variable q10",
    );
}

#[test]
fn block_typedef_redeclaration_rules() {
    // C11 6.7p3 admits a same-scope typedef redeclared as a typedef;
    // only the first save is kept, so the scope exit still restores
    // the outer binding once.
    let ok = "typedef char T;\n\
              int f(void) { typedef int T; typedef int T; T v = 3; return v; }\n\
              int main(void) { T w = 4; return f() == 3 && sizeof(w) == 1 ? 0 : 1; }";
    let prog = Compiler::new(ok.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
    // Any other same-scope binding is a redeclaration.
    expect_compile_error(
        "int main(void) { int T = 1; typedef int T; return T; }",
        "redeclaration of `T` in the same scope",
    );
}

/// An aggregate's type attributes apply when they follow the keyword or the
/// body; an `aligned` ahead of the keyword aligns the declared typedef name
/// or object and leaves the aggregate's own alignment natural.
#[test]
fn an_alignment_ahead_of_the_struct_keyword_aligns_the_declarators() {
    let src = "struct __attribute__((aligned(16))) A { int x; };\n\
               struct B { int x; } __attribute__((aligned(16)));\n\
               typedef __attribute__((aligned(16))) struct C { int x; } CT;\n\
               __attribute__((aligned(16))) struct D { int x; } dv;\n\
               _Alignas(32) struct E { int x; } ev;\n\
               int main(void) {\n\
                 return _Alignof(struct A) == 16 && _Alignof(struct B) == 16\n\
                   && _Alignof(struct C) == 4 && _Alignof(CT) == 16 && sizeof(CT) == 4\n\
                   && _Alignof(struct D) == 4 && _Alignof(dv) == 16\n\
                   && _Alignof(struct E) == 4 && (unsigned long)&ev % 32 == 0 ? 0 : 1;\n\
               }";
    let prog = Compiler::new(src.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

/// C17 6.7p3: a file-scope typedef may be redefined only to the type it
/// already names, an array's length part of that type.
#[test]
fn a_typedef_redefined_with_another_array_length_is_rejected() {
    let ok = "typedef int A[4];\ntypedef int A[4];\ntypedef int B[];\ntypedef int B[];\n\
              typedef A C;\ntypedef int C[4];\nint main(void) { return sizeof(C) == 16 ? 0 : 1; }";
    let prog = Compiler::new(ok.to_string()).compile().unwrap();
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
    for src in [
        "typedef int A[48];\ntypedef int B[49];\ntypedef A B;\nint main(void) { return 0; }",
        "typedef int A[4];\ntypedef int A[5];\nint main(void) { return 0; }",
        "typedef int A[4];\ntypedef int A;\nint main(void) { return 0; }",
    ] {
        expect_compile_error(src, "typedef `");
    }
}

/// A library function another input defines loses the header's `#pragma
/// binding` and keeps the header's declaration: an ordinary external
/// function returning `double`.
#[cfg(feature = "headers")]
#[test]
fn a_link_defined_library_function_keeps_its_declaration_without_its_binding() {
    use crate::c5::token::Token;
    use crate::{CompileOptions, Target};
    let src = "#include <time.h>\nint main(void) { return difftime(7, 2) == 5.0 ? 0 : 1; }";
    for target in Target::NATIVE {
        let id = target.id_str();
        let compile = |opts: CompileOptions| {
            let prog = (Compiler::with_options(src.into(), target, opts).compile())
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            let s = (prog.symbols.iter().find(|s| s.name == "difftime")).expect("declared");
            let binds =
                (prog.dylibs.iter()).any(|d| d.bindings.iter().any(|b| b.local_name == "difftime"));
            (s.class, s.type_, binds)
        };
        let (class, ty, binds) = compile(CompileOptions::default());
        assert!(class == Token::Sys as i64 && binds, "{id}");
        let defined =
            CompileOptions::default().with_link_defined_fns(alloc::vec!["difftime".into()]);
        let (class, link_ty, binds) = compile(defined);
        assert!(class == Token::Fun as i64 && !binds, "{id}");
        assert_eq!(link_ty, ty, "{id}: the declared return type");
    }
}

#[test]
fn object_of_incomplete_type_is_diagnosed() {
    // C99 6.7p7: an object with no linkage must have a complete type by
    // the end of its declarator.
    expect_compile_error(
        "struct never_defined;\n\
         int main(void) { struct never_defined local_obj; return (int)(long)&local_obj; }",
        "object `local_obj` has incomplete type",
    );
    // A block-scope `static` has no linkage either.
    expect_compile_error(
        "struct never_defined;\n\
         int main(void) { static struct never_defined s; return (int)(long)&s; }",
        "object `s` has incomplete type",
    );
    // C99 6.9.2p3: a file-scope definition the unit never completes.
    expect_compile_error(
        "struct never_defined;\n\
         static struct never_defined file_scope_obj;\n\
         int main(void) { return (int)(long)&file_scope_obj; }",
        "object `file_scope_obj` has incomplete type",
    );
    // C99 6.7.5.2p1: the element type is complete where the array is
    // declared.
    expect_compile_error(
        "struct never_defined;\n\
         struct never_defined arr[4];\n\
         int main(void) { return (int)(long)&arr; }",
        "array has incomplete element type `struct never_defined`",
    );
    // C99 6.7.2.3p2: an enum used before its definition is incomplete, for
    // an automatic and a block-scope `static` object alike.
    expect_compile_error_off_pe(
        "enum later;\n\
         int main(void) { enum later e; enum later { A, B = 0x100000000 }; return 0; }",
        "object `e` has incomplete type",
    );
    expect_compile_error_off_pe(
        "enum later;\n\
         int main(void) { static enum later e; return 0; }\n\
         enum later { A };",
        "object `e` has incomplete type",
    );
    // A tentative definition the unit completes later stands, as do a
    // block-scope `extern` (it has linkage and defines nothing) and a
    // pointer to an incomplete tag.
    Compiler::new(
        "struct later;\n\
         struct later tentative;\n\
         struct later { int x; };\n\
         struct undef;\n\
         struct undef *p;\n\
         int main(void) { extern struct undef e; tentative.x = 1;\n\
         return tentative.x - 1 + (int)(long)(&p == 0) + (int)(long)(&e == 0); }"
            .to_string(),
    )
    .compile()
    .expect("a completed tentative definition, a block extern, and a pointer stay legal");
}

#[test]
fn parameter_of_incomplete_type_in_a_definition_is_diagnosed() {
    // C99 6.7.5.3p4: the parameters of a function definition have complete
    // types; the definition passes and reads them by value.
    expect_compile_error(
        "struct later;\n\
         long f(struct later s) { return 0; }\n\
         struct later { long a, b, c; };\n\
         int main(void) { return 0; }",
        "parameter `s` has incomplete type",
    );
    expect_compile_error_off_pe(
        "enum later;\n\
         long f(enum later e) { enum later { A, B = 0x100000000 }; return e; }\n\
         int main(void) { return 0; }",
        "parameter `e` has incomplete type",
    );
    // An old-style definition declares its parameters after the list.
    expect_compile_error(
        "struct later;\n\
         long f(s) struct later s; { return 0; }\n\
         int main(void) { return 0; }",
        "parameter `s` has incomplete type",
    );
    // A declaration that is not a definition, and a pointer parameter of a
    // definition, stay legal.
    Compiler::new(
        "struct later;\n\
         enum tag;\n\
         long f(struct later s, enum tag e);\n\
         long g(struct later *s, enum tag *e) { return s == 0 && e == 0; }\n\
         struct later { long a; };\n\
         enum tag { T };\n\
         int main(void) { return (int)g(0, 0) - 1; }"
            .to_string(),
    )
    .compile()
    .expect("a prototype and pointer parameters may name incomplete types");
}

#[test]
fn tags_share_one_scoped_name_space() {
    // C99 6.7.2.3p2: a tag's declarations all use the keyword that declared
    // it, whether they name the tag or define it (6.2.3: one name space).
    for (src, msg) in [
        (
            "struct T { int a; }; union T *p;",
            "`union T` does not match the earlier `struct T`",
        ),
        (
            "struct T { int a; }; enum T { A };",
            "`enum T` does not match the earlier `struct T`",
        ),
        (
            "enum T { A }; struct T *p;",
            "`struct T` does not match the earlier `enum T`",
        ),
        (
            "struct T; union T { int a; };",
            "`union T` does not match the earlier `struct T`",
        ),
        ("enum E { A }; enum E { B };", "enum `E` already defined"),
        ("enum *p;", "enum name or `{` expected"),
    ] {
        expect_compile_error(
            &alloc::format!("{src}\nint main(void) {{ return 0; }}"),
            msg,
        );
    }
    // 6.2.1p4: a block's enum definition declares a type of its own, so the
    // file-scope declaration it shares a name with stays incomplete.
    expect_compile_error_off_pe(
        "enum E;\n\
         int f(void) { enum E { BIG = 0x100000000 }; return (int)sizeof(enum E); }\n\
         int main(void) { return (int)sizeof(enum E); }",
        "`sizeof` applied to an incomplete type",
    );
    // 6.7.2.3p7: `struct S;` declares S in its block whatever is outside.
    expect_compile_error(
        "struct S { int a; };\n\
         int main(void) { struct S; return (int)sizeof(struct S); }",
        "`sizeof` applied to an incomplete type",
    );
    // A block's tag hides an outer one of any kind, and the outer one is
    // back when the block ends.
    expect_compiles(
        "struct T { int a; };\n\
         enum U { U0 };\n\
         int f(void) { enum T { A = 4 }; struct U; struct U *p = 0; return A + (p != 0); }\n\
         struct T s;\n\
         enum U u = U0;\n\
         int main(void) { return f() - 4 + s.a + (int)u; }",
        "tags of another kind in a block",
    );
}

#[test]
fn incomplete_enum_is_rejected_where_an_incomplete_struct_is() {
    // C99 6.7.2.2p4: an enum is incomplete until its list closes. A use of
    // the tag before then (a GNU extension) names a type that takes the
    // incomplete-type checks of a struct declared without its body.
    for (src, msg) in [
        (
            "enum E; struct S { enum E m; };",
            "field `m` has incomplete type",
        ),
        (
            "enum E; struct S { enum E m[2]; };",
            "array has incomplete element type `enum E`",
        ),
        (
            "enum E; int n = sizeof(enum E);",
            "`sizeof` applied to an incomplete type",
        ),
        (
            "enum E; int n = _Alignof(enum E);",
            "`_Alignof` applied to an incomplete type",
        ),
        (
            "enum E; int f(enum E *p) { return (int)sizeof *p; }",
            "`sizeof` applied to an incomplete type",
        ),
        (
            "enum E; enum E *f(enum E *p) { return p + 1; }",
            "a pointer to an incomplete type",
        ),
        (
            "enum E; enum E a[3];",
            "array has incomplete element type `enum E`",
        ),
        ("enum E; static enum E x;", "object `x` has incomplete type"),
        ("enum E; enum E x;", "object `x` has incomplete type"),
    ] {
        expect_compile_error_off_pe(
            &alloc::format!("{src}\nint main(void) {{ return 0; }}"),
            msg,
        );
    }
    // A declaration that needs no complete type stands, and the definition
    // completes the objects declared before it.
    expect_compiles(
        "enum E;\n\
         extern enum E x;\n\
         enum E *px = &x;\n\
         enum E tentative;\n\
         typedef enum E T;\n\
         enum E f(enum E);\n\
         enum E { A = 3 };\n\
         enum E x = A;\n\
         int main(void) { T t = A; return (int)(t + tentative + *px) - 6; }",
        "declarations of an incomplete enum",
    );
}

#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn incomplete_type_is_rejected_where_its_object_is_needed() {
    // C99 6.9.1p3 and 6.5.2.2p1: a definition's and a call's result, 6.3.2.1p2:
    // a value read from an lvalue, 6.5.2.5p1: a compound literal, 7.15.1.1p2:
    // `va_arg`'s type -- each a complete object type, for a struct declared
    // without its body and an enum used before its list (GNU) alike.
    for tag in ["struct E", "enum E"] {
        for (src, msg) in [
            (
                "@; @ *g(void); @ f(void) { return *g(); }",
                "incomplete result type `@` in the definition of `f`",
            ),
            (
                "@; @ g(void); void f(void) { g(); }",
                "calling `g` with incomplete return type `@`",
            ),
            (
                "@; @ (*fp)(void); void f(void) { (*fp)(); }",
                "calling a function with incomplete return type `@`",
            ),
            (
                "@; extern @ a, b; void f(void) { a = b; }",
                "incomplete type `@` where a complete type is required",
            ),
            (
                "@; void f(@ *p) { *p; }",
                "incomplete type `@` where a complete type is required",
            ),
            (
                "@; int f(@ *p) { return (*p, 0); }",
                "incomplete type `@` where a complete type is required",
            ),
            (
                "int printf(const char *, ...); @; void f(@ *p) { printf(\"\", *p); }",
                "incomplete type `@` where a complete type is required",
            ),
            (
                "@; void f(void) { (@){0}; }",
                "compound literal has incomplete type `@`",
            ),
            (
                "#include <stdarg.h>\n@; void f(int n, ...) { va_list ap; va_start(ap, n); va_arg(ap, @); va_end(ap); }",
                "has incomplete type `@`",
            ),
        ] {
            let src = alloc::format!("{}\nint main(void) {{ return 0; }}", src.replace('@', tag));
            expect_compile_error_off_pe(&src, &msg.replace('@', tag));
        }
        // The lvalue itself stands where no value is read: its address, the
        // type of it, and an asm memory operand.
        expect_compiles(
            &"@; @ *p;\n\
              int main(void) { typeof(*p) *q = &*p; __asm__ volatile(\"\" : : \"m\"(*p)); return q != p; }"
                .replace('@', tag),
            "designating an object of incomplete type",
        );
    }
}

#[test]
fn sizeof_of_an_incomplete_type_is_diagnosed() {
    // C99 6.5.3.4p1 / C11 6.5.3.4p1: neither operator applies to an
    // incomplete type, whether the operand is a type name, an identifier,
    // or an expression.
    expect_compile_error(
        "struct Undef;\n\
         int a[sizeof(struct Undef)];\n\
         int main(void) { return a[0]; }",
        "`sizeof` applied to an incomplete type",
    );
    expect_compile_error(
        "union Undef;\n\
         int main(void) { return (int)sizeof(union Undef); }",
        "`sizeof` applied to an incomplete type",
    );
    // An array declared with an unspecified bound (C99 6.7.5.2p4).
    expect_compile_error(
        "extern int x[];\n\
         int main(void) { return (int)sizeof(x); }",
        "`sizeof` applied to an incomplete type",
    );
    // Through an expression operand.
    expect_compile_error(
        "struct Undef;\n\
         struct Undef *p;\n\
         int main(void) { return (int)sizeof(*p); }",
        "`sizeof` applied to an incomplete type",
    );
    expect_compile_error(
        "struct Undef;\n\
         int main(void) { return (int)_Alignof(struct Undef); }",
        "`_Alignof` applied to an incomplete type",
    );
    // A pointer to an incomplete type is complete, as is an array of a
    // complete tag and a tag completed before the operator is applied.
    Compiler::new(
        "struct Undef;\n\
         struct Later;\n\
         struct Later { int a; int b; };\n\
         extern int x[];\n\
         int main(void) { return (int)(sizeof(struct Undef *) + sizeof(x[0])\n\
         + sizeof(struct Later) + _Alignof(struct Undef *) + _Alignof(struct Later)) - 25; }"
            .to_string(),
    )
    .compile()
    .expect("pointers to an incomplete tag and completed tags stay legal");
}

#[test]
fn sizeof_of_an_incomplete_array_reached_through_an_expression_is_diagnosed() {
    // C99 6.5.3.4p1, 6.7.5.2p4: an array whose outer bound is unspecified
    // is incomplete however it is reached -- the pointee of `T (*)[]`, a
    // flexible array member, directly or through `*&` -- while a
    // zero-length array and a row of a pointer to `T[][N]` are complete.
    for operand in ["*pa", "s->fa", "*&s->fa", "(*pa)"] {
        expect_compile_error(
            &alloc::format!(
                "struct S {{ int n; int fa[]; }};\n\
                 int main(void) {{ int (*pa)[] = 0; struct S *s = 0;\n\
                 return (int)sizeof({operand}) + (pa != 0) + (s != 0); }}"
            ),
            "`sizeof` applied to an incomplete type",
        );
    }
    Compiler::new(
        "struct Z { int n; int z[0]; };\n\
         int main(void) { int (*pr)[][3] = 0; struct Z *p = 0;\n\
         return (int)(sizeof(p->z) + sizeof((*pr)[0]) + _Alignof(p->z)) - 16; }"
            .to_string(),
    )
    .compile()
    .expect("a zero-length member and a complete row stay legal");
}

#[test]
fn address_of_a_block_scope_compound_literal_is_not_constant() {
    // C99 6.5.2.5p5: a compound literal inside a function body has
    // automatic storage duration, so its address is not an address
    // constant (6.6p9) and cannot initialize a static-duration object.
    expect_compile_error(
        "struct s { int a; int b; };\n\
         int main(void) { static struct s *p = &(struct s){ 77, 88 }; return p->a - 77; }",
        "address of a compound literal with automatic storage duration",
    );
    // The array form decays to the same address.
    expect_compile_error(
        "int main(void) { static int *q = (int[]){ 3, 4 }; return *q - 3; }",
        "address of a compound literal with automatic storage duration",
    );
    // A member of the literal is part of the same automatic object.
    expect_compile_error(
        "struct s { int a; int b; };\n\
         int main(void) { static int *p = &((struct s){ 77, 88 }).b; return *p - 88; }",
        "address of a compound literal with automatic storage duration",
    );
    // A file-scope literal has static storage duration; an automatic
    // object's initializer need not be constant at all; and reading a
    // staged element back is a value, not an address.
    let prog = Compiler::new(
        "struct s { int a; int b; };\n\
         static struct s *fp = &(struct s){ 1, 2 };\n\
         int main(void) {\n\
             struct s *ap = &(struct s){ 3, 4 };\n\
             struct s arr[1] = { { .a = (int)(long)&(struct s){ 5, 6 }, .b = 7 } };\n\
             static int v = (int[]){ 8, 9 }[1];\n\
             return fp->a + ap->b + (arr[0].b - 7) + v - 14;\n\
         }"
        .to_string(),
    )
    .compile()
    .expect("static-duration and automatic-object compound literals stay legal");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

#[test]
fn multi_dim_compound_literal_dimension_constraints() {
    // C99 6.7.5.2: only the outermost dimension of an array type may be
    // omitted; an inner `[]` leaves the element type incomplete. Both the
    // block-scope and the static-initializer literal paths reject it.
    expect_compile_error(
        "int main(void) { int (*p)[3] = (int[2][]){ { 1, 2, 3 } }; return p[0][0]; }",
        "array has incomplete element type: an array of unknown size",
    );
    expect_compile_error(
        "static int (*p)[3] = (int[2][]){ { 1, 2, 3 } };\n\
         int main(void) { return p[0][0]; }",
        "array has incomplete element type: an array of unknown size",
    );
    // A const-qualified object is not an integer constant expression
    // (C99 6.6p6), so the dimension makes the literal variably sized,
    // which 6.5.2.5p1 forbids; the static-initializer path masks its
    // const-object fold so it stays rejected.
    expect_compile_error(
        "int main(void) { const int h = 2; int *p = (int[h]){ 1, 2 }; return p[0]; }",
        "a compound literal may not have a variably modified type",
    );
    expect_compile_error(
        "int main(void) { const int h = 2; static int *p = (int[h]){ 1, 2 }; return p[0]; }",
        "constant integer expected",
    );
}

#[test]
fn bounds_after_a_parenthesized_variable_length_array_are_rejected() {
    // The bounds would be the rows of the variable-length array, whose
    // element the group has already formed.
    expect_compile_error(
        "int main(int c, char **v) { (void)v; int (a[c])[2]; return (int)sizeof a; }",
        "bounds after a parenthesized variable-length array are not supported",
    );
}

#[test]
fn a_variably_modified_type_name_is_diagnosed_where_c99_forbids_it() {
    // C99 6.7.5.2p2 admits a variably modified type only at block scope,
    // 6.5.2.5p1 no variable-length array compound literal, and C11
    // 6.5.1.1p2 no variably modified generic association.
    for (src, needle) in [
        (
            "int n = 3;\nint a = sizeof(int[n]);\nint main(void) { return a; }",
            "a variably modified type is only allowed at block scope",
        ),
        (
            "int main(int c, char **v) { (void)v; int *p = (int[c]){1}; return *p; }",
            "a compound literal may not have a variably modified type",
        ),
        (
            "int main(int c, char **v) { (void)v; return _Generic(0, int[c]: 1, default: 0); }",
            "a generic association type may not be variably modified",
        ),
    ] {
        expect_compile_error(src, needle);
    }
    Compiler::new(
        "int main(int c, char **v) { (void)v; int b[4];\n\
         return (int)(sizeof(int[c]) + sizeof(int (*)[c]) + sizeof(int[3][c])) \
         + ((int (*)[c])b)[0][0] * 0; }"
            .to_string(),
    )
    .compile()
    .expect("variably modified type names at block scope");
}

#[test]
fn an_unknown_size_struct_array_is_counted_without_repeating_its_diagnostics() {
    // C99 6.7.8p22: the count comes from the fill itself, run once to
    // measure and once for good; what it reports is reported once.
    for decl in [
        "struct S a[] = {300, \"abc\", 2, \"d\"};\nint main(void) { return sizeof a; }",
        "int main(void) { static struct S a[] = {300, \"abc\", 2, \"d\"}; return sizeof a; }",
        "int main(void) { struct S a[] = {300, \"abc\", 2, \"d\"}; return sizeof a; }",
        "int main(void) { struct S *p = (struct S[]){300, \"abc\", 2, \"d\"}; return p->c; }",
    ] {
        let src = alloc::format!("struct S {{ unsigned char c; char m[2]; }};\n{decl}\n");
        let prog = super::compile_str_bare_with_diags(&src, &["all"]);
        for text in ["from 300 to 44", "too long for an array of 2"] {
            let reported = prog.warnings.iter().filter(|w| w.text.contains(text));
            assert_eq!(reported.count(), 1, "{decl}: {:?}", prog.warnings);
        }
    }
}

#[test]
fn struct_array_compound_literal_counts_elements_not_leaves() {
    // C99 6.5.2.5p3: the literal is an unnamed object initialized by its
    // brace list, so an array-of-struct bound is measured in elements.
    // Four leaves fill the two elements of a `[2]` literal, and brace
    // elision folds a flat run into one element apiece (6.7.8p20).
    let prog = Compiler::new(
        "struct s { int a; int b; };\n\
         int main(void) {\n\
             const struct s *p = (const struct s[2]){ { 1, 2 }, { 3, 4 } };\n\
             const struct s *q = (const struct s[]){ 7, 8, 9, 10 };\n\
             return p[0].a + p[0].b + p[1].a + p[1].b + q[1].b - 20;\n\
         }"
        .to_string(),
    )
    .compile()
    .expect("an array-of-struct literal takes one element per brace group");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);

    // The excess is counted in elements: three brace groups, and six
    // elided leaves folding into three elements, both over a bound of 2,
    // drop the third (C17 6.7.9p2).
    for groups in ["{1,2},{3,4},{5,6}", "1,2,3,4,5,6"] {
        let src = format!(
            "struct s {{ int a; int b; }};\n\
             int main(void) {{ const struct s *p = (const struct s[2]){{ {groups} }};\n\
                 return p[1].b; }}"
        );
        assert_eq!(run_main(&src), 4, "{src}");
    }
    // A designator past the bound keeps its own diagnostic, as the named
    // array declaration reports it.
    expect_compile_error(
        "struct s { int a; int b; };\n\
         int main(void) { const struct s *p = (const struct s[2]){ [5] = {1,2} };\n\
             return p[0].a; }",
        "array designator index 5 out of bounds [0, 2)",
    );
}

#[test]
fn union_initializer_list_drops_a_second_positional_value() {
    // C99 6.7.8p17: a union's initializer list initializes its first
    // named member, so a second positional value has no object (6.7.8p2):
    // it is dropped, not stored over the first member's storage.
    assert_eq!(
        run_main("int main(void) { union u { int a; int b; } x = {1, 2}; return x.a; }"),
        1
    );
    assert_eq!(
        run_main("int main(void) { union u { int a; int b; } x = {.a = 1, 2}; return x.a; }"),
        1
    );
    // 6.7.8p19: a later designator overrides; brace elision inside a
    // struct still hands the union exactly one value.
    let prog = Compiler::new(
        "struct s { union u { int a; int b; } m; int n; };\n\
         int main(void) {\n\
             union u x = {.a = 1, .b = 2};\n\
             struct s v = {1, 2};\n\
             return (x.b == 2 && x.a == 2 && v.m.a == 1 && v.n == 2) ? 0 : 1;\n\
         }"
        .to_string(),
    )
    .compile()
    .expect("designated overrides and brace elision stay legal");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

#[test]
fn address_of_a_thread_local_is_not_a_constant_expression() {
    // C11 6.7.9p4: an object with static storage duration is initialized
    // by constant expressions, and a thread-local object's address is not
    // one -- it has no value until a thread's block is materialized, which
    // is after image relocation. Each of these is rejected.
    for src in [
        "__thread int tv = 7;\nint *p = &tv;",
        "__thread int tv = 7;\nint *p = &tv + 1;",
        "__thread int a_tls[4];\nint *p = &a_tls[2];",
        // The array name decays to the address of its first element.
        "__thread int a_tls[4];\nint *p = a_tls;",
        "struct s { int a; int b; };\n__thread struct s s_tls;\nint *p = &s_tls.b;",
        "extern __thread int tv;\nint *p = &tv;",
        "__thread int tv = 7;\nint *arr[2] = { &tv, 0 };",
        "struct s { int *q; };\n__thread int tv = 7;\nstruct s v = { .q = &tv };",
        // A compound literal at file scope has static storage duration.
        "struct s { int *q; };\n__thread int tv = 7;\nstruct s v = (struct s){ &tv };",
        "__thread int tv = 7;\nvoid f(void) { static int *p = &tv; (void)p; }",
        // The rule keys on the object whose address is taken, so a
        // thread-local slot is no exemption.
        "__thread int tv;\n__thread int *tp = &tv;",
    ] {
        expect_compile_error(src, "address of thread-local");
    }
    // The opposite direction is an address constant and stays accepted:
    // the thread-local is the object being initialized and the object
    // whose address is taken has static storage duration. An automatic
    // object's initializer need not be constant at all.
    let prog = Compiler::new(
        "int g = 3;\n\
         static int arr[4] = { 1, 2, 3, 4 };\n\
         __thread int *tp = &g;\n\
         __thread int *tq = &arr[2];\n\
         int main(void) {\n\
             int *ap = &g;\n\
             return (tp == &g ? 0 : 1) + (tq == &arr[2] ? 0 : 2) + (ap == &g ? 0 : 4);\n\
         }"
        .to_string(),
    )
    .compile()
    .expect("a thread-local initialized with an ordinary object's address stays legal");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

/// A statement expression the parser scans ahead over and then parses
/// applies the pragmas inside it once: the matching pop after it leaves
/// the state as before the push, for `#pragma`, `_Pragma` and `GCC
/// visibility` alike.
#[test]
fn a_rescanned_statement_expression_applies_its_pragmas_once() {
    let packed = Compiler::new(
        "#define PUSH1 _Pragma(\"pack(push, 1)\")\n\
         #define POP _Pragma(\"pack(pop)\")\n\
         int main(void) {\n\
             __auto_type n = ({\n\
         #pragma pack(push, 1)\n\
                 struct T { char c; int i; }; (int)sizeof(struct T); });\n\
         #pragma pack(pop)\n\
             struct S { char c; int i; };\n\
             int a[] = { 1, ({\n\
         #pragma pack(push, 1)\n\
                 struct U { char c; int i; }; (int)sizeof(struct U); }) };\n\
         #pragma pack(pop)\n\
             struct V { char c; int i; };\n\
             __auto_type m = ({ PUSH1 struct W { char c; int i; }; (int)sizeof(struct W); });\n\
             POP\n\
             struct X { char c; int i; };\n\
             return (n != 5) + 2 * (sizeof(struct S) != 8) + 4 * (a[1] != 5)\n\
                 + 8 * (sizeof(struct V) != 8) + 16 * (m != 5) + 32 * (sizeof(struct X) != 8);\n\
         }\n"
        .to_string(),
    )
    .compile()
    .expect("compile");
    assert_eq!(crate::badc_backend::Vm::new(packed).run().unwrap(), 0);
    let hidden = Compiler::new(
        "int f(void) {\n\
             __auto_type n = ({\n\
         #pragma GCC visibility push(hidden)\n\
                 1; });\n\
         #pragma GCC visibility pop\n\
             return n;\n\
         }\n\
         int after(void) { return 2; }\n\
         int main(void) { return f() + after(); }\n"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let after = hidden
        .symbols
        .iter()
        .find(|s| s.name == "after")
        .expect("after");
    assert_eq!(after.visibility, None, "the pop restored the default");
}

/// An `__int128` constant keeps its high half where it decides a condition
/// -- `_Static_assert`, `__builtin_choose_expr` in an initializer and in an
/// expression -- and an unsigned one converts to floating as unsigned when
/// a `const` local folds (C17 6.3.1.4p2).
#[test]
fn int128_constants_keep_their_high_half() {
    let program = Compiler::new(
        "_Static_assert((__int128)1 << 64, \"the high half is non-zero\");\n\
         static int chosen = __builtin_choose_expr((__int128)1 << 64, 1, 2);\n\
         int main(void) {\n\
             const double d = (unsigned __int128)-1;\n\
             int r = 0;\n\
             switch (1) { case (d > 0): r = 1; }\n\
             int e = __builtin_choose_expr((__int128)1 << 64, 1, 2);\n\
             return (chosen != 1) + 2 * (e != 1) + 4 * (r != 1);\n\
         }\n"
        .to_string(),
    )
    .compile()
    .expect("compile");
    assert_eq!(crate::badc_backend::Vm::new(program).run().unwrap(), 0);
}

#[test]
fn visibility_takes_gccs_four_operands() {
    // The `visibility` attribute and `#pragma GCC visibility push`:
    // default, hidden, internal or protected, kept as stated; another
    // operand is refused.
    use crate::badc_codegen::program::SymVisibility as V;
    let program = Compiler::new(
        "__attribute__((visibility(\"protected\"))) int p = 1;\n\
         __attribute__((visibility(\"internal\"))) int i = 1;\n\
         #pragma GCC visibility push(protected)\nint q = 1;\n\
         __attribute__((visibility(\"default\"))) int d = 1;\n\
         #pragma GCC visibility pop\nint main(void) { return 0; }\n"
            .to_string(),
    )
    .compile()
    .expect("compile");
    let vis = |n: &str| {
        program
            .symbols
            .iter()
            .find(|s| s.name == n)
            .expect(n)
            .visibility
    };
    assert_eq!(
        ["p", "i", "q", "d", "main"].map(vis),
        [
            Some(V::Protected),
            Some(V::Internal),
            Some(V::Protected),
            None,
            None
        ]
    );
    expect_compile_error(
        "__attribute__((visibility(\"bogus\"))) int b;\nint main(void) { return 0; }\n",
        "`visibility` operand `bogus` is not one of default, hidden, protected or internal",
    );
}

#[test]
fn pragma_export_names_a_function_or_an_object_this_unit_defines() {
    // An object with external linkage the unit defines is exported by its
    // link name; a `static` one, an `extern` declaration and a thread-local
    // are not objects a shared library exports.
    let program = Compiler::new(
        "int g = 1;\nint *pg = &g;\n#pragma export(g)\n#pragma export(pg)\n\
         int main(void) { return 0; }\n"
            .to_string(),
    )
    .compile()
    .expect("compile");
    assert_eq!(program.exported_objects, ["g", "pg"]);
    for src in [
        "static int s = 1;\n#pragma export(s)\n",
        "extern int e;\n#pragma export(e)\n",
        "_Thread_local int t;\n#pragma export(t)\n",
    ] {
        expect_compile_error(
            &alloc::format!("{src}int main(void) {{ return 0; }}\n"),
            "is not a function or an object with external linkage",
        );
    }
}

#[test]
fn dllexport_exports_from_the_unit_that_defines_the_entity() {
    // As with MSVC, `__declspec(dllexport)` on a declaration exports the
    // entity from the unit that defines it, a later definition without the
    // attribute included; a unit that only declares it exports nothing.
    let src = "extern __declspec(dllexport) int declared;\n\
               __declspec(dllexport) int prototyped(void);\n\
               extern __declspec(dllexport) int defined;\n\
               __declspec(dllexport) int body(void);\n\
               int defined = 1;\n\
               int body(void) { return declared + prototyped(); }\n";
    let opts = crate::c5::compiler::CompileOptions::default().with_no_entry_point(true);
    let program = Compiler::with_options(src.to_string(), crate::Target::WindowsX64, opts)
        .compile()
        .expect("compile");
    let functions: alloc::vec::Vec<&str> =
        program.exports.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(functions, ["body"]);
    assert_eq!(program.exported_objects, ["defined"]);
}

#[test]
fn msvc_gives_a_parameter_list_tag_the_enclosing_scope() {
    // C17 6.2.1p4 scopes a tag a parameter list declares to the list, so the
    // later definition's `struct tv` is another type; cl gives the tag the
    // enclosing scope (its warning C4115), and `--msvc` follows cl.
    let src = "int f(struct tv *p);\nstruct tv { long s; };\n\
               int f(struct tv *p) { return (int)p->s; }\n";
    let compile = |msvc: bool| {
        let opts = crate::c5::compiler::CompileOptions::default()
            .with_no_entry_point(true)
            .with_msvc(msvc);
        Compiler::with_options(src.to_string(), crate::Target::WindowsX64, opts).compile()
    };
    let program = compile(true).expect("cl's scope compiles");
    assert!(program.warnings.is_empty(), "{:?}", program.warnings);
    let err = compile(false)
        .expect_err("C17's scope conflicts")
        .to_string();
    assert!(err.contains("conflicting types for `f`"), "{err}");
}

#[test]
fn msvc_takes_an_undeclared_alloca_for_the_intrinsic() {
    // cl lowers `_alloca` as its intrinsic with no declaration in scope;
    // under `--msvc` the call is the stack allocation, as declared, and on
    // `-nostdlibinc` no bundled header is reached for it.
    let src = "int f(int n) { char *p = (char *)_alloca(n); p[0] = 7; return p[0]; }\n";
    let compile = |msvc: bool| {
        let opts = crate::c5::compiler::CompileOptions::default()
            .with_no_entry_point(true)
            .with_msvc(msvc)
            .with_nostdlibinc(true);
        Compiler::with_options(src.to_string(), crate::Target::WindowsX64, opts).compile()
    };
    let program = compile(true).expect("cl's intrinsic compiles");
    assert!(program.warnings.is_empty(), "{:?}", program.warnings);
    let err = compile(false)
        .expect_err("an undeclared function")
        .to_string();
    assert!(err.contains("unknown function `_alloca`"), "{err}");
}

#[cfg(all(feature = "headers", feature = "inline-asm"))]
#[test]
fn vector_headers_hold_against_an_attribute_macro() {
    // Code written for compilers without GNU attributes defines
    // `__attribute__` away; the intrinsic headers included after it keep
    // their vector types, and the unit's macro stands again after them.
    let tail = "#ifndef __attribute__\n#error lost\n#endif\nint main(void) { return 0; }\n";
    for (target, body) in [
        (
            crate::Target::LinuxAarch64,
            "#include <arm_neon.h>\n\
             uint64x2_t f(uint64x1_t a, uint64x1_t b) { return vcombine_u64(a, b); }\n",
        ),
        (
            crate::Target::WindowsX64,
            "#include <emmintrin.h>\n__m128i f(__m128i a) { return _mm_add_epi32(a, a); }\n",
        ),
    ] {
        let src = format!("#define __attribute__(x)\n{body}{tail}");
        let opts = crate::c5::compiler::CompileOptions::default();
        Compiler::with_options(src, target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
    }
}

#[test]
fn a_named_section_holds_one_kind_of_definition() {
    // GNU `section`: the first definition in a section sets its kind --
    // code, writable data or read-only data -- and a definition of another
    // kind is a section type conflict; a declaration places nothing. A
    // `const` object a relocation writes sits with data of either kind.
    let unit = |a: &str, b: &str| {
        format!(
            "int w0;\n__attribute__((section(\".tsec\"))) {a}\n\
             __attribute__((section(\".tsec\"))) {b}\nint main(void) {{ return 0; }}\n"
        )
    };
    let code = "int fn_a(void) { return 1; }";
    let writable = "int w_b = 1;";
    let zero = "int z_b;";
    let read_only = "const int c_b = 2;";
    let relocated = "int *const r_b = &w0;";
    for (a, b) in [
        (code, writable),
        (writable, code),
        (code, read_only),
        (zero, code),
        (writable, read_only),
        (read_only, zero),
        (code, relocated),
    ] {
        expect_compile_error(&unit(a, b), "section type conflict");
    }
    for (a, b) in [
        (writable, zero),
        ("int fd_a(void);", writable),
        ("extern const int ec_a;", writable),
        (read_only, relocated),
        (relocated, writable),
        (code, "int fn_b(void) { return 2; }"),
    ] {
        Compiler::new(unit(a, b))
            .compile()
            .unwrap_or_else(|e| panic!("{a} {b}: {e}"));
    }
}

#[test]
fn derived_type_spellings_agree_and_a_cast_names_no_array() {
    // C99 6.7.7p3: a typedef's spelling and the abstract one denote the same
    // pointer to an array of function pointers; 6.5.4p2: a cast names a
    // scalar type, and 6.5.15p6 types `?:` by its non-null-constant arm.
    let src = "typedef void (*fp)(void);\ntypedef fp arr4[4];\nextern arr4 *pa;\n\
               extern void (*(*pa)[4])(void);\nvoid (*(*pb)[4])(void);\narr4 *pc = 0;\n\
               struct T { int a; };\n\
               int f(int c) { __typeof__(c ? (void *)0 : (struct T *)0) p = 0;\n\
               struct T **q = &p; pb = pc; pc = pb; return q != 0; }\n\
               int main(void) { return f(1) - 1; }\n";
    assert_eq!(super::run_str(src), 0);
    for src in [
        "typedef int A[2]; int main(void) { int x[2]; (void)(A)x; return 0; }",
        "int x[2]; int main(void) { (void)(int[2])x; return 0; }",
    ] {
        expect_compile_error(src, "cast specifies array type");
    }
}

#[test]
fn a_comma_operator_of_constants_folds_to_its_right_operand() {
    // C99 6.6p3 keeps an evaluated comma out of a constant expression;
    // one of constant operands is accepted (6.6p10), and its discarded
    // operands may be cast to `void`. A `void` value is no
    // constant, and neither is a call.
    for src in [
        "enum { E = 1 ? 2 : (3, 4) }; int main(void) { return E - 2; }",
        "int g = 0 ? (1, 2) : 3; int main(void) { return g - 3; }",
        "int a[1 ? 2 : (3, 4)]; int main(void) { return sizeof a / sizeof a[0] - 2; }",
        "int k = 1 || (2, 3); int main(void) { return k - 1; }",
        "int main(void) { switch (2) { case 0 ? (1, 2) : 2: return 0; } return 1; }",
        "enum { F = (3, 4) }; int main(void) { return F - 4; }",
        "int h = (1, 2); int main(void) { return h - 2; }",
        "int main(void) { static int h = ((void)1, 2); return h - 2; }",
        "int h[] = { ((void)0, 1, 2) }; int main(void) { return h[0] - 2; }",
    ] {
        assert_eq!(super::run_str(src), 0, "{src}");
    }
    for src in [
        "int h = (1, (void)2); int main(void) { return h; }",
        "int h[] = { (void)2 }; int main(void) { return h[0]; }",
        "enum { F = (void)3 }; int main(void) { return F; }",
    ] {
        expect_compile_error(src, "`void` expression used as a value");
    }
    expect_compile_error(
        "int f(void); int h = (f(), 2); int main(void) { return h; }",
        "constant integer expected",
    );
}

/// An error at the end of the input names the input's last line. The end
/// token stood on the line after the final newline, one the file does not
/// have: a one-line file reported line 2.
#[test]
fn an_error_at_the_end_of_input_names_the_last_line() {
    for (src, line, column) in [
        ("int x = (", 1, 10),
        ("int x = (\n", 1, 10),
        ("int x = (\n\n\n", 3, 1),
        ("int f(void) {\n    return (", 2, 13),
        ("int f(void) {\n    return (\n", 2, 13),
    ] {
        let refused = Compiler::new(src.to_string())
            .compile()
            .expect_err("compiles")
            .to_string();
        assert!(
            refused.contains(&format!(":{line}:{column}: error:")),
            "{src:?}: {refused}"
        );
    }
}

/// A block-scope static in the controlling expression of `_Generic`, or in an
/// association that it does not select, is no object of the unit: the next one
/// has its offset. That of a thread is not in the same storage.
#[test]
fn a_static_that_generic_drops_is_no_object() {
    let src = "extern int x0; int f(int x) { static int kept = 3;\n\
        return kept + _Generic(x, int: 1, long: ({ static long q = 5; static _Thread_local int t; q + t; }),\n\
        default: ({ static long r[9] = {7}; r[x]; }))\n\
        + _Generic(({ static int *s = &x0; *s; }), int: 2, default: 3); }\n\
        static long tail[6] = {1, 2};\n\
        int main(void) { return f(0) + (int)tail[0]; }\n";
    let program = Compiler::new(src.to_string()).compile().expect("compiles");
    let objects: Vec<&str> = (program.symbols.iter())
        .filter(|s| s.class == crate::c5::token::Token::Glo as i64)
        .filter(|s| s.defined_here && !s.is_thread_local)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(objects, ["kept.0", "tail"]);
}

/// Input that ends inside any construct ends the parse with a diagnostic.
/// Loops that skip tokens to a closing one did not ask for the end of
/// input: a `_Generic` association's expression and the operand list of
/// an `asm` hint, barrier or system-register statement left open at the
/// end of the file never ended. Every prefix of a program holding those
/// constructs is parsed, for each instruction set.
#[cfg(feature = "inline-asm")]
#[test]
fn input_that_ends_inside_a_construct_ends_the_parse() {
    const BODY: &str = "struct S { int a : 3; int (*p)(void); struct { int b; }; };\n\
        typedef int (*T)(int);\n\
        enum E { E0, E1 = sizeof(struct S) };\n\
        static int g(int x) { return x + 1; }\n\
        int f(int x) {\n\
        __label__ out;\n\
        int v[] = { [1] = 2, [0] = _Generic(x, int: ({ static int (*q)(int) = g; q(1); }), default: 0) };\n\
        struct S s = { .a = 1, .p = 0, .b = (int)sizeof(struct S) };\n\
        for (;;) { ASM if (x) goto out; }\n\
        out:\n\
        switch (x) { case 1: x += v[0]; __attribute__((fallthrough)); default: x -= s.a; }\n\
        return x ? x : _Generic((T)0, T: __builtin_choose_expr(1, E1, (x)), default: 2);\n\
        }\n\
        int main(void) { return f(1) == 0; }\n";
    let x86 = "__asm__(\"pause\" : : : \"memory\");";
    let arm = "unsigned long tp; __asm__(\"yield\" : : : \"memory\"); \
        __asm__(\"isb\" : : : \"memory\"); __asm__(\"mrs %0, tpidr_el0\" : \"=r\"(tp)); \
        __asm__(\"msr tpidr_el0, %0\" : : \"r\"(tp));";
    for (target, asm) in [
        (crate::Target::LinuxX64, x86),
        (crate::Target::LinuxAarch64, arm),
    ] {
        let src = BODY.replace("ASM", asm);
        Compiler::with_target(src.clone(), target)
            .compile()
            .expect("the whole program compiles");
        let (parsed, progress) = std::sync::mpsc::channel();
        let prefixes = src.clone();
        std::thread::spawn(move || {
            for cut in 0..prefixes.len() {
                let _ = Compiler::with_target(prefixes[..cut].to_string(), target).compile();
                let _ = parsed.send(cut);
            }
        });
        for cut in 0..src.len() {
            let ended = progress.recv_timeout(std::time::Duration::from_secs(30));
            assert!(ended.is_ok(), "the parse of {:?} did not end", &src[..cut]);
        }
    }
}

/// A declaration's declarator, a member's and a typedef's name what they
/// declare (C17 6.7.6p1); the abstract form belongs to a type name and a
/// prototype's parameter (6.7.7, 6.7.6.3). A grouped abstract declarator
/// in a declaration reached the symbol table with no symbol and indexed
/// out of bounds, at file scope, in a block, in a member list and in a
/// typedef; an old-style parameter declaration skipped it.
#[test]
fn a_declaration_whose_declarator_names_nothing_is_refused() {
    for src in [
        "int (*)[3];",
        "int (void);",
        "static int (*)(int) = 0;",
        "typedef int (*);",
        "struct S { int (*)(void); int a; };",
        "void f(void) { int (*)[3]; }",
        "void f(void) { extern int (*); }",
        "void f(void) { typedef int (*)(void); }",
        "int f(a) int (*); { return 0; }",
    ] {
        expect_compile_error(src, "identifier expected in declaration");
    }
    let named = "struct S { int : 3; int a : 2; struct { int b; }; int (*p)(void); int (q); };\n\
                 int g(int (*)[3], int[4], int(void), int (*)(int), int(int));\n\
                 int h(a, b) int (*a)(void); int(b); { return b + (a == 0); }\n\
                 int (y) = sizeof(int (*)[3]) == sizeof(int (*)(void));\n\
                 int main(void) { int (z) = 1; typedef int (*T)(void); T t = 0;\n\
                 return h(t, y - z) - 1; }\n";
    assert_eq!(super::run_str(named), 0);
}

/// A source file does not end in a partial comment (C17 5.1.1.2p1, phase
/// 3). A comment left open took the rest of the file with it and the unit
/// compiled from what stood before; it is an error at the line that opens
/// it. A comment closed by the file's last bytes, a line comment on the
/// last line and `/*` in a string literal are none.
#[test]
fn a_comment_left_open_at_the_end_of_a_file_is_an_error() {
    expect_compile_error(
        "int main(void) { return 0; }\n/* never closed\nint y;\n",
        "unterminated comment",
    );
    expect_compile_error("int main(void) { return 0; } /*", "unterminated comment");
    for src in [
        "int main(void) { return 0; } /* closed at the end */",
        "const char *s = \"/* not a comment\";\nint main(void) { return s[0] - 47; } // the last line",
        "int main(void) { return 0; } /**/",
    ] {
        assert_eq!(super::run_str(src), 0, "{src}");
    }
}

/// An object type holds at most the lower half of a 48-bit address space.
/// A product of bounds or a sum of member sizes past that wrapped, so
/// `sizeof` and the layout were wrong, a debug build overflowed, and an
/// `extern` array of `PTRDIFF_MAX` bytes ended the compile in an allocation
/// failure. Each form is refused, and a type at the bound is taken.
#[test]
fn a_type_past_the_object_size_limit_is_refused() {
    for src in [
        "extern char a[0x4000000000000000][4]; int main(void) { return (int)sizeof a; }",
        "typedef char T[0x4000000000000000]; typedef T U[8]; int main(void) { return 0; }",
        "struct A { char x[0x400000000000]; }; struct B { struct A a[8]; }; int main(void) { return 0; }",
        "struct A { char x[0x400000000000]; }; struct B { struct A a, b, c; }; int main(void) { return 0; }",
        "union U { char c; long long x[0x100000000000]; }; int main(void) { return 0; }",
        "extern char a[0x7fffffffffffffff]; int main(void) { return (int)sizeof a; }",
        "int main(void) { return (int)sizeof(long long[0x10000000][0x10000000]); }",
        "int f(short (*p)[0x400000000000][2]) { return (int)sizeof *p; } int main(void) { return 0; }",
        "int main(void) { static long long a[0x100000000000]; return (int)sizeof a; }",
        "char g[0x800000000000]; int main(void) { return 0; }",
    ] {
        expect_compile_error(src, "is too large");
    }
    let at_the_bound = "extern char a[0x7fffffffffff];
        struct S { char x[0x3fffffffffff]; char y[0x400000000000]; };
        _Static_assert(sizeof a == 0x7fffffffffff, \"an array at the bound\");
        _Static_assert(sizeof(struct S) == 0x7fffffffffff, \"a structure at the bound\");
        int main(void) { return 0; }";
    let _ = super::compile_str(at_the_bound);
}

/// A statement expression whose last item is not an expression statement has
/// type `void` (GCC manual, "Statements and Declarations in Expressions"): a
/// generic selection sees `void`, the value is no initializer (C17 6.5.16.1p1
/// through 6.7.9p11), and the form stands where a `void` expression may. It
/// had type `int` and value 0.
#[test]
fn a_statement_expression_without_a_value_expression_is_void() {
    let src = "int g;
        int main(void) {
            int a = _Generic(({ int x = 1; }), int: 1, default: 0);
            ({ int x = 1; g += x; });
            ({ if (g) g++; });
            ({ });
            (void)({ int k = 3; });
            g ? ({ g++; int z = 0; }) : (void)0;
            int v = ({ g += 2; g; });
            int w = ({ l: g; });
            return a == 0 && g == 5 && v == 5 && w == 5 ? 0 : 1;
        }";
    assert_eq!(super::run_str(src), 0);
    for value in [
        "int y = ({ int x = 1; });",
        "int y = 1 + ({ if (y) y++; });",
    ] {
        let src = format!("int main(void) {{ int y = 0; {{ {value} }} return y; }}");
        expect_compile_error(&src, "`void` expression used as a value");
    }
}

#[test]
fn every_conversion_to_a_pointer_takes_the_same_null_pointer_constants() {
    // C99 6.3.2.3p3 with 6.6p6: an integer constant expression of value 0,
    // whatever its spelling, converts to a pointer in an assignment, an
    // argument, a return and an initializer, as it does in `?:`; a value
    // read through a pointer cast is no integer constant expression, and a
    // floating constant cast to an integer type is one.
    use crate::diag::{Code, Config, Level};
    // The row lowered to a warning, so each body's report is collected.
    let mut lowered = Config::new();
    lowered.set_level(Code::INT_CONVERSION, Level::Warning);
    let warns = |body: &str| {
        let src =
            format!("int *ip; void take(int *); int x;\n{body}\nint main(void) {{ return 0; }}\n");
        let opts = crate::CompileOptions::default().with_diag(lowered.clone());
        let program = Compiler::with_options(src, crate::Target::default_target(), opts)
            .compile()
            .unwrap_or_else(|e| panic!("{body}: {e}"));
        program
            .warnings
            .iter()
            .any(|w| w.code == Code::INT_CONVERSION)
    };
    for body in [
        "void f(void) { ip = 1 - 1; }",
        "void f(void) { ip = (char)0; }",
        "void f(void) { take((unsigned char)256); }",
        "int *g(void) { return 0 * 5; }",
        "void f(void) { ip = sizeof(int) - 4; }",
        "void f(void) { ip = (1 ? 0 : 1); }",
        "void f(void) { ip = (int)0.5; }",
        "void f(void) { int *lp = 2 - 2; (void)lp; }",
    ] {
        assert!(!warns(body), "{body}");
    }
    for body in [
        "void f(void) { int z = 0; ip = z; }",
        "void f(void) { ip = x * 0; }",
        "void f(void) { ip = (long)(char *)0; }",
    ] {
        assert!(warns(body), "{body}");
    }
    expect_compile_error(
        "int *f(int c) { __typeof__(c ? (void *)((long)(char *)0) : (int *)0) q = 0;\n\
         int **r = &q; return *r; }\nint main(void) { return 0; }",
        "incompatible pointer types",
    );
    Compiler::new(
        "int *f(int c) { __typeof__(c ? (void *)((int)0.5) : (int *)0) q = 0;\n\
         int **r = &q; return *r; }\nint main(void) { return 0; }"
            .to_string(),
    )
    .compile()
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn redeclarations_compare_the_function_types_pointers_lead_to() {
    // C99 6.7p4: the declarations of one object or function have compatible
    // types, which extends through the function types pointers lead to
    // (6.7.5.3p15): their parameters, their variadic tails, their results
    // and their calling conventions. The verdicts are clang's on x86-64.
    use crate::Target;
    let compile = |src: &str| {
        Compiler::with_target(
            format!("{src}\nint main(void) {{ return 0; }}\n"),
            Target::LinuxX64,
        )
        .compile()
        .map(|_| ())
    };
    for src in [
        "extern int (*x)(int); extern int (*x)(long);",
        "void take(int (*p)(int)); void take(int (*p)(long));",
        "extern int (__attribute__((ms_abi)) **y)(int); extern int (**y)(int);",
        "extern int (*a)(int, ...); extern int (*a)(int);",
        "extern int (*b)(int); extern int (*b)(int, int);",
        "extern int (*c)(void (*)(int)); extern int (*c)(void (*)(long));",
        "extern int (*(*g)(void))(int); extern int (*(*g)(void))(long);",
        "int (*h(void))(int); int (*h(void))(long);",
        "extern int (*k[2])(int); extern int (*k[2])(long);",
        "typedef int (*fp)(long); extern fp n; extern int (*n)(int);",
        "int f(void) { extern int (*bx)(int); return 0; } extern int (*bx)(long);",
        "enum E2; typedef int cb2(enum E2); void r2(cb2 *p); enum E2 { B }; \
         void r2(int (*p)(long)) {}",
    ] {
        let err = compile(src).expect_err(src).to_string();
        assert!(err.contains("conflicting types"), "{src}: {err}");
    }
    for src in [
        "extern int (*d)(int); extern int (*d)(const int);",
        "extern int (*e)(int *); extern int (*e)(int[]);",
        "extern int (*f)(int); extern int (*f)();",
        "typedef int (*fp)(int); extern fp m; extern int (*m)(int);",
        "void q(int (*)(int)); void q(int (*p)(int));",
        // C99 6.7.2.3p1: an enum declared ahead of its definition is one type
        // with it, inside a function type too.
        "enum E; typedef int cb(enum E); void r(cb *p); enum E { A }; void r(cb *p) {}",
    ] {
        compile(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    }
    // The attribute is inert off x86-64.
    Compiler::with_target(
        "extern int (__attribute__((ms_abi)) **y)(int); extern int (**y)(int);\n\
         int main(void) { return 0; }\n"
            .to_string(),
        Target::LinuxAarch64,
    )
    .compile()
    .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn the_address_of_a_call_result_is_refused() {
    // C99 6.5.3.2p1: a call's value is no lvalue, of pointer type too.
    for src in [
        "int *g(void); int main(void) { int **p = &g(); return p != 0; }",
        "char **g(void); int main(void) { char ***p = &(g()); return p != 0; }",
    ] {
        expect_compile_error(src, "bad address-of");
    }
}

#[test]
fn thread_local_is_in_every_declaration_of_an_object_or_in_none() {
    // C11 6.7.1p3, at file and block scope, in either order.
    for (src, needle) in [
        (
            "long tv; extern __thread long tv;",
            "thread-local declaration of `tv` follows non-thread-local declaration",
        ),
        (
            "__thread long tv; extern long tv;",
            "non-thread-local declaration of `tv` follows thread-local declaration",
        ),
        (
            "long tv; long f(void) { extern __thread long tv; return tv; }",
            "thread-local declaration of `tv` follows non-thread-local declaration",
        ),
        (
            "long f(void) { extern __thread long tv; return tv; } long tv;",
            "non-thread-local declaration of `tv` follows thread-local declaration",
        ),
    ] {
        expect_compile_error(&format!("{src} int main(void) {{ return 0; }}"), needle);
    }
    let prog = Compiler::new(
        "__thread long tv; extern __thread long tv;\n\
         long f(void) { extern __thread long tv; return tv; }\n\
         __thread long tv = 3;\nint main(void) { return f() != 3; }\n"
            .to_string(),
    )
    .compile();
    assert!(prog.is_ok(), "{:?}", prog.err());
}

#[test]
fn static_local_array_surplus_stays_out_of_the_next_object() {
    // C99 6.7.8p2: an initializer may not provide a value for an object
    // outside the entity being initialized. The static-local allocator
    // reserves storage from the declared bound; the surplus is dropped, so
    // nothing is written past it into the object the next declaration
    // reserves, nor off the end of `.data`.
    assert_eq!(
        run_main("int main(void) { static int a[1] = {1, 2, 3, 4}; return a[0]; }"),
        1
    );
    assert_eq!(
        run_main(
            "int main(void) { static int a[1] = {1, 2}; static int b[2] = {3, 4};\n\
             return a[0] * 10 + b[0]; }"
        ),
        13
    );
    // The exactly-filling and short forms stay legal: 6.7.8p14 drops the
    // terminator on an exact fit, 6.7.8p21 zero-fills the tail.
    let prog = Compiler::new(
        "int main(void) { static int a[2] = {1, 2}; static char c[3] = \"abc\";\n\
         static char d[4] = \"ab\";\n\
         return a[1] + c[2] + d[2] + d[3] - 101; }"
            .to_string(),
    )
    .compile()
    .expect("an exactly-filling or short static-local initializer stays legal");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

/// C99 6.7.8p2: a string longer than the array, member or row it
/// initializes is reported as `-Wexcess-initializers`, on by default, and
/// truncated, once for each literal; an exact fit leaves the terminator
/// out silently (6.7.8p14).
#[cfg(feature = "headers")]
#[test]
fn a_string_longer_than_its_array_warns_and_is_truncated() {
    let types = "#include <wchar.h>\n\
                 struct M { char m[2]; int n; };\n\
                 struct D { char m[2][3]; int n; };\n";
    for (globals, body, warned) in [
        ("char g[2] = \"abc\";", "return g[1] != 'b';", 1),
        ("char *q = (char[2]){\"abc\"};", "return q[1] != 'b';", 1),
        ("", "static char a[2] = \"abc\"; return a[1] != 'b';", 1),
        ("", "char a[2] = {\"abc\"}; return a[1] != 'b';", 1),
        (
            "",
            "static struct M s = {\"abc\", 5}; return s.m[1] != 'b' || s.n != 5;",
            1,
        ),
        (
            "",
            "int x = 7; struct M s = {\"abc\", x}; return s.m[1] != 'b' || s.n != 7;",
            1,
        ),
        (
            "",
            "static char r[2][2] = {\"abc\", \"d\"}; return r[0][1] != 'b' || r[1][0] != 'd';",
            1,
        ),
        (
            "",
            "int x = 7; char r[2][2] = {\"abc\", {x}}; return r[0][1] != 'b' || r[1][0] != 7;",
            1,
        ),
        (
            "",
            "static char b[2][3] = {{\"abcd\"}, {\"e\"}}; return b[0][2] != 'c' || b[1][0] != 'e';",
            1,
        ),
        (
            "",
            "static struct D d = {\"abcd\", \"e\"}; return d.m[0][2] != 'c' || d.m[1][0] != 'e';",
            1,
        ),
        ("", "char *p = (char[2]){\"abc\"}; return p[1] != 'b';", 1),
        (
            "",
            "static wchar_t w[2] = L\"abc\"; return w[1] != L'b';",
            1,
        ),
        ("", "static char e[3] = \"abc\"; return e[2] != 'c';", 0),
        (
            "",
            "__auto_type p = (char[2]){\"abc\"}; return p[1] != 'b';",
            1,
        ),
        (
            "",
            "__typeof__((char[2]){\"abc\"}) t = {'x', 'y'}; return t[1] != 'y';",
            1,
        ),
        ("", "return sizeof((char[2]){\"abc\"}) != 2;", 1),
        (
            "#define L (char[2]){\"abc\"}",
            "__auto_type q = L; __auto_type r = L; return q[1] != r[1];",
            2,
        ),
    ] {
        let src = format!("{types}{globals}\nint main(void) {{ {body} }}\n");
        let prog = Compiler::new(src.clone())
            .compile()
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        let warnings = prog.warnings.iter().map(|w| w.to_string());
        let n = warnings.filter(|w| w.contains("[B3013]")).count();
        assert_eq!(n, warned, "{src}");
        assert_eq!(
            crate::badc_backend::Vm::new(prog).run().unwrap(),
            0,
            "{src}"
        );
    }
}

/// C17 6.7.9p2: an initializer element with no object of the entity to
/// initialize -- past an array's, a row's, a struct's or a scalar's end, a
/// union's second, an element after a braced string -- is reported once per
/// list as `-Wexcess-initializers`, at file and block scope, in a compound
/// literal, and dropped unevaluated.
#[test]
fn a_surplus_initializer_element_warns_and_is_dropped() {
    let types = "struct S { int x, y; }; union U { int i; char c; };\n\
                 int side; int bump(void) { return ++side; }\n";
    for (globals, body) in [
        ("int a[2] = {1, 2, 3};", "return a[1] != 2;"),
        ("struct S s = {1, 2, 3};", "return s.y != 2;"),
        ("union U u = {1, 2};", "return u.i != 1;"),
        (
            "int m[2][2] = {{1, 2, 3}, {4}};",
            "return m[0][1] != 2 || m[1][0] != 4;",
        ),
        ("int n[2][2] = {1, 2, 3, 4, 5};", "return n[1][1] != 4;"),
        ("struct S sa[1] = {{1, 2}, {3, 4}};", "return sa[0].y != 2;"),
        (
            "char c[] = {\"ab\", \"cd\"};",
            "return sizeof c != 3 || c[1] != 'b';",
        ),
        ("int i = {1, 2};", "return i != 1;"),
        (
            "",
            "int la[2] = {1, 2, bump()}; return la[1] != 2 || side != 0;",
        ),
        ("", "static int ls[2] = {1, 2, 3}; return ls[1] != 2;"),
        (
            "",
            "struct S l = {1, 2, bump()}; return l.y != 2 || side != 0;",
        ),
        (
            "",
            "int *p = (int[2]){1, 2, bump()}; return p[1] != 2 || side != 0;",
        ),
        (
            "",
            "struct S l[1] = {{1, 2}, {3, bump()}}; return l[0].y != 2 || side != 0;",
        ),
        ("", "union U l = {7, bump()}; return l.i != 7 || side != 0;"),
        (
            "",
            "int l[2][2] = {{1, 2, bump()}, {4}}; return l[0][1] != 2 || side != 0;",
        ),
        ("", "int j = {5, bump()}; return j != 5 || side != 0;"),
    ] {
        let src = format!("{types}{globals}\nint main(void) {{ {body} }}\n");
        let prog = Compiler::new(src.clone())
            .compile()
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        let warnings = prog.warnings.iter().map(|w| w.to_string());
        let n = warnings
            .filter(|w| w.contains("excess elements in") && w.contains("[B3013]"))
            .count();
        assert_eq!(n, 1, "{src}");
        assert_eq!(
            crate::badc_backend::Vm::new(prog).run().unwrap(),
            0,
            "{src}"
        );
    }
}

#[cfg(feature = "headers")]
#[test]
fn wide_string_array_initializer_requires_matching_element_width() {
    // C99 6.7.8p15: a wide string literal initializes an array whose element
    // type is compatible with the literal's. A wider element stored one
    // decoded code point per element at the element's own width and ran past
    // the array; the struct-member sinks already applied the rule.
    for src in [
        "int main(void) { static long long a[1] = L\"abc\"; return (int)a[0]; }",
        "int main(void) { static long long a[] = L\"abc\"; return (int)a[0]; }",
        "int main(void) { static char a[] = L\"abc\"; return a[0]; }",
        "int main(void) { static char a[] = { L\"abc\" }; return a[0]; }",
        "int main(void) { static int a[4] = u\"abc\"; return a[0]; }",
    ] {
        expect_compile_error(
            src,
            "wide string initializer requires a wchar_t-width array",
        );
    }
    // The matching-width forms stay legal, bounded and unbounded alike.
    let prog = Compiler::new(
        "#include <stddef.h>\n\
         int main(void) { static wchar_t a[] = L\"ab\"; static wchar_t b[4] = L\"cd\";\n\
         static wchar_t c[2] = L\"ef\";\n\
         return (int)(a[2] + b[2] + b[3] + (c[0] - L'e')); }"
            .to_string(),
    )
    .compile()
    .expect("a wchar_t-width array takes a wide string literal");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

#[cfg(feature = "headers")]
#[test]
fn mixed_prefix_string_concatenation_is_rejected() {
    // C99 6.4.5p5 leaves a run carrying two encoding prefixes undefined.
    // The initializer sees one staged literal by then, so the width the
    // first part happens to match cannot hide the mismatch: the lexer
    // rejects the run while both prefixes are visible.
    expect_compile_error(
        "#include <stddef.h>\n\
         int main(void) { static wchar_t a[] = L\"ab\" u\"cd\"; return (int)a[0]; }",
        "different encoding prefixes",
    );
    expect_compile_error(
        "int main(void) { return sizeof(u\"a\" U\"b\"); }",
        "different encoding prefixes",
    );
    // An unprefixed part is defined and folds at the run's width.
    let prog = Compiler::new(
        "#include <stddef.h>\n\
         int main(void) { static wchar_t a[] = L\"ab\" \"cd\";\n\
         static wchar_t b[] = \"ab\" L\"cd\";\n\
         return (int)(a[2] - 'c') + (int)(b[3] - 'd')\n\
         + (int)(sizeof a - sizeof b); }"
            .to_string(),
    )
    .compile()
    .expect("an unprefixed part joins the run");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

#[test]
fn utf8_prefix_concatenation_is_diagnosed() {
    // C11 6.4.5p5: `u8` is narrow, so it pairs only with itself and with
    // an unprefixed part; every wider pairing has no defined result.
    for src in [
        r#"int main(void) { return sizeof(u8"a" L"b"); }"#,
        r#"int main(void) { return sizeof(u8"a" u"b"); }"#,
        r#"int main(void) { return sizeof(u8"a" U"b"); }"#,
        r#"int main(void) { return sizeof(L"a" u8"b"); }"#,
        r#"int main(void) { return sizeof(u"a" u8"b"); }"#,
        r#"int main(void) { return sizeof(U"a" u8"b"); }"#,
    ] {
        expect_compile_error(src, "different encoding prefixes");
    }
    // The three cells 6.4.5p5 defines compile and run.
    let prog = Compiler::new(
        r#"int main(void) { static char a[] = u8"ab" u8"cd";
         static char b[] = u8"ab" "cd";
         static char c[] = "ab" u8"cd";
         return (int)(sizeof a - 5) + (int)(sizeof b - 5) + (int)(sizeof c - 5)
         + (a[3] - 'd') + (b[3] - 'd') + (c[3] - 'd'); }"#
            .to_string(),
    )
    .compile()
    .expect("u8 pairs with itself and with an unprefixed part");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

#[test]
fn invalid_universal_character_names_are_diagnosed() {
    // C11 6.4.3p2 constrains the code points a universal character name
    // may denote, in a narrow, `u8` and wide literal alike.
    for src in [
        r#"char *s = "\uD800";"#,
        r#"char *s = u8"\uD800";"#,
        r#"char *s = (char *)L"\uDFFF";"#,
        r#"char *s = "\u0041";"#,
        r#"char *s = "\U00110000";"#,
        r#"char c = '\u009F';"#,
    ] {
        expect_compile_error(src, "not a valid universal character name");
    }
    // 6.4.3p1 fixes the digit count at four for `\u` and eight for `\U`.
    for src in [r#"char *s = "\u12";"#, r#"char *s = (char *)U"\U0001F60";"#] {
        expect_compile_error(src, "incomplete universal character name");
    }
    // A name inside the permitted set encodes as UTF-8 and runs.
    let prog = Compiler::new(
        r#"int main(void) { static char a[] = u8"\u00E9\U0001F600";
         return (int)(sizeof a - 7) + ((unsigned char)a[0] - 0xC3)
         + ((unsigned char)a[2] - 0xF0) + ((unsigned char)a[5] - 0x80); }"#
            .to_string(),
    )
    .compile()
    .expect("a permitted universal character name encodes as UTF-8");
    assert_eq!(crate::badc_backend::Vm::new(prog).run().unwrap(), 0);
}

/// A static initializer element that does not fold is diagnosed by what
/// failed: a builtin's non-constant operand is named as such, and only a
/// name with no declaration is reported undeclared.
#[test]
fn static_initializer_diagnostic_names_what_failed() {
    let msg = |src: &str| match Compiler::new(src.to_string()).compile() {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected a compile error for {src:?}"),
    };
    let m = msg(
        "static int rt; static int x = __builtin_choose_expr(rt, 1, 2); int main(void) { return x; }",
    );
    assert!(
        m.contains("constant integer expected (got identifier `rt`)"),
        "{m}"
    );
    assert!(!m.contains("undeclared"), "{m}");
    let m = msg("static int x = __builtin_alloca(4); int main(void) { return x; }");
    assert!(
        m.contains("constant integer expected (got identifier `__builtin_alloca`)"),
        "{m}"
    );
    assert!(!m.contains("undeclared"), "{m}");
    expect_compile_error(
        "static int x = missing; int main(void) { return x; }",
        "use of undeclared identifier `missing`",
    );
    expect_compile_error(
        "static int x = missing(1); int main(void) { return x; }",
        "use of undeclared identifier `missing`",
    );
    expect_compile_error(
        "enum e { A = B }; int main(void) { return A; }",
        "use of undeclared identifier `B`",
    );
    // A name a bundled header declares carries the include hint.
    #[cfg(feature = "headers")]
    expect_compile_error(
        "static int x = getchar(); int main(void) { return x; }",
        "use of undeclared identifier `getchar` -- try `#include <stdio.h>`",
    );
}

/// The include hint and the auto-include retry name a header only on a
/// target served it: `epoll_create1` is declared by `<sys/epoll.h>`, which
/// glibc alone ships.
#[cfg(feature = "headers")]
#[test]
fn the_include_hint_names_only_a_header_the_target_ships() {
    use crate::{CompileOptions, Target};
    for target in Target::ALL {
        let linux = matches!(target, Target::LinuxX64 | Target::LinuxAarch64);
        let id = target.id_str();
        let src = "static int x = epoll_create1(0); int main(void) { return x; }";
        let opts = CompileOptions::default();
        let err = Compiler::with_options(src.into(), target, opts.clone())
            .compile()
            .expect_err("not a constant expression");
        let hinted = err.to_string().contains("try `#include <sys/epoll.h>`");
        assert_eq!(hinted, linux, "{id}: {err}");
        let src = "int main(void) { return epoll_create1(0); }";
        let recorded = crate::AutoInclude {
            name: "epoll_create1".into(),
            header: "sys/epoll.h".into(),
            bound: true,
        };
        match Compiler::with_options(src.into(), target, opts).compile() {
            Ok(program) => assert!(linux && program.auto_includes == [recorded], "{id}"),
            Err(e) => assert!(
                !linux && !e.to_string().contains("sys/epoll.h"),
                "{id}: {e}"
            ),
        }
    }
}

/// A served header declaring a name under another target's conditions is
/// not hinted, and the retry does not include it: `<unistd.h>` declares
/// `pipe2` on Linux alone, also where the unit includes it already, and
/// `<intrin.h>` `__cpuid` on x86-64 and `_CountLeadingZeros` on AArch64.
#[cfg(feature = "headers")]
#[test]
fn the_include_hint_names_a_header_declaring_the_name_on_the_target() {
    use crate::{CompileOptions, Target};
    let cases: [(&str, &str, &str, &[Target]); 4] = [
        (
            "",
            "pipe2(0, 0)",
            "unistd.h",
            &[Target::LinuxX64, Target::LinuxAarch64],
        ),
        ("#include <unistd.h>\n", "pipe2(0, 0)", "unistd.h", &[]),
        ("", "__cpuid(0, 0)", "intrin.h", &[Target::WindowsX64]),
        (
            "",
            "_CountLeadingZeros(1)",
            "intrin.h",
            &[Target::WindowsAarch64],
        ),
    ];
    for (prefix, call, header, hinted) in cases {
        for target in Target::ALL {
            let id = target.id_str();
            let src =
                alloc::format!("{prefix}static int x = {call}; int main(void) {{ return x; }}");
            let opts = CompileOptions::default();
            let msg = match Compiler::with_options(src, target, opts.clone()).compile() {
                Ok(_) => continue,
                Err(e) => e.to_string(),
            };
            let hint = msg.contains(&alloc::format!("try `#include <{header}>`"));
            assert_eq!(hint, hinted.contains(&target), "{id} {call}: {msg}");
            let src = alloc::format!("{prefix}int main(void) {{ return {call}; }}");
            if let Ok(program) = Compiler::with_options(src, target, opts).compile() {
                let retried = !program.auto_includes.is_empty();
                assert!(!retried || hinted.contains(&target), "{id} {call}");
            }
        }
    }
}

#[test]
fn an_address_constant_initializes_only_an_object_that_holds_it() {
    // A static object narrower than a pointer, a floating one and a
    // bit-field have no relocation for an address and are rejected, where
    // the relocation used to overrun the object.
    for (decl, what) in [
        ("int x = (int)(long)&g;", "an object of type `int`"),
        (
            "struct { int a, b, c; } x = {1, (int)(long)&g, 3};",
            "an object of type `int`",
        ),
        (
            "short a[2] = {1, (short)(long)&g};",
            "an object of type `short`",
        ),
        ("double x = (double)(long)&g;", "an object of type `double`"),
        (
            "unsigned char c = (unsigned char)(long)\"abc\";",
            "an object of type `unsigned char`",
        ),
        ("int x = (int)(long)main;", "an object of type `int`"),
        (
            "_Thread_local int x = (int)(long)&g;",
            "an object of type `int`",
        ),
        (
            "struct { unsigned long long w : 40; } x = {(unsigned long long)&g};",
            "a bit-field",
        ),
        (
            "void h(void) { static int x = (int)(long)&g; }",
            "an object of type `int`",
        ),
    ] {
        expect_compile_error(
            &format!("int g; int main(void);\n{decl}\nint main(void) {{ return 0; }}"),
            &format!("an address constant does not fit {what}"),
        );
    }
}

#[test]
fn addresses_in_distinct_objects_have_no_constant_difference() {
    // C99 6.5.6p9 and 6.5.8p5 define the difference and order of two
    // addresses only within one object; the fold used their `.data`
    // offsets. Within one object both fold; elsewhere the expression
    // evaluates at run time, and an array bound over it is variable.
    for init in [
        "long x = (char *)&a - (char *)&b;",
        "int x = &a < &b;",
        "long x = \"ab\" - \"cd\";",
    ] {
        expect_compile_error(
            &format!("int a, b;\n{init}\nint main(void) {{ return 0; }}"),
            "addresses in distinct objects have no constant difference or order",
        );
    }
    let src = "int a, b, arr[4];\n\
               long within = &arr[3] - &arr[1];\n\
               int before = &arr[1] < &arr[2];\n\
               int main(void) {\n\
               \tlong d = (char *)&a - (char *)&b;\n\
               \tchar vla[(char *)&a - (char *)&b != 0 ? 4 : 8];\n\
               \tif (d != (long)((char *)&a - (char *)&b) || d == 0) return 1;\n\
               \tif (sizeof vla != 4) return 3;\n\
               \treturn within == 2 && before == 1 ? 0 : 2;\n\
               }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{src}");
}

#[test]
fn a_member_read_through_an_address_is_not_a_constant() {
    // `(&g)->p` reads `g.p` from storage (C99 6.5.2.3): no constant for a
    // static initializer, which named the `->` a syntax error, and an
    // ordinary read in an automatic one.
    for init in ["void *x = (&g)->p;", "long x = ((struct S *)&g)->b;"] {
        expect_compile_error(
            &format!(
                "struct S {{ int a; long b; void *p; }} g;\n{init}\nint main(void) {{ return 0; }}"
            ),
            "a member read through an address is not a constant expression",
        );
    }
    let src = "struct S { int a; long b; void *p; } g = { 1, 2, &g };\n\
               int main(void) { void *y = (&g)->p; long z = ((struct S *)&g)->b; \
               return y == &g && z == 2 ? 0 : 1; }\n";
    let program = Compiler::new(src.to_string()).compile().expect(src);
    assert_eq!(super::Vm::new(program).run().unwrap(), 0, "{src}");
}

#[test]
fn a_braced_scalar_initializer_holds_one_value() {
    // C99 6.7.8p11: the braces around a scalar initializer hold a single
    // expression, at file scope, at block scope and in a member; a further
    // one is reported and dropped (6.7.8p2).
    for (decl, value) in [
        ("int x = {1, 2};", "x"),
        ("int f(void) { static int x = {1, 2}; return x; }", "f()"),
        ("struct { int a; } x = {{1, 2}};", "x.a"),
    ] {
        let src = format!("{decl}\nint main(void) {{ return {value}; }}");
        let prog = Compiler::new(src.clone()).compile().expect(&src);
        let warned = prog.warnings.iter().any(|w| {
            w.to_string()
                .contains("excess elements in scalar initializer")
        });
        assert!(warned, "{src}");
        assert_eq!(
            crate::badc_backend::Vm::new(prog).run().unwrap(),
            1,
            "{src}"
        );
    }
}

#[test]
fn sizeof_of_an_incomplete_array_type_name_is_rejected() {
    // C99 6.5.3.4p1: `sizeof` does not apply to an incomplete type. An
    // array type name with an unspecified bound is one, written out or
    // through a typedef; a pointer to it is complete, and `_Alignof`
    // reads the element's alignment.
    expect_compile_error(
        "int main(void) { return (int)sizeof(int[]); }",
        "applied to an incomplete type",
    );
    expect_compile_error(
        "typedef int open[];\n\
         int main(void) { return (int)sizeof(open); }",
        "applied to an incomplete type",
    );
    Compiler::new(
        "typedef int open[];\n\
         int main(void) {\n\
             return (int)(sizeof(open *) + sizeof(int (*)[]) + _Alignof(open)) - 20;\n\
         }"
        .to_string(),
    )
    .compile()
    .expect("a pointer to an incomplete array is a complete type");
}

#[test]
fn type_name_abstract_declarators_parse_in_every_consumer() {
    // C99 6.7.6: one type-name grammar serves the cast, `sizeof`,
    // `_Alignof`, a `_Generic` association and `__builtin_va_arg`, with
    // the pointer, array, pointer-to-array and function-pointer abstract
    // declarators and qualifiers before and after the `*`.
    Compiler::new(
        "typedef __builtin_va_list va_list;\n\
         struct s { int a; };\n\
         typedef int row[3];\n\
         int f(int x) { return x; }\n\
         long g(int n, ...) {\n\
             va_list ap; long t = 0;\n\
             __builtin_va_start(ap, n);\n\
             while (n-- > 0) {\n\
                 const char *s = __builtin_va_arg(ap, const char *);\n\
                 int (*h)(int) = __builtin_va_arg(ap, int (*)(int));\n\
                 int (*r)[3] = __builtin_va_arg(ap, int (*)[3]);\n\
                 t += h(s[0]) + (*r)[1];\n\
             }\n\
             __builtin_va_end(ap);\n\
             return t;\n\
         }\n\
         int main(void) {\n\
             int (*rp)[3] = (int (*)[3])0;\n\
             int (*fp)(int) = (int (*)(int))f;\n\
             const char *const *cp = (const char *const *)0;\n\
             unsigned long ul = (unsigned long const)1;\n\
             row *pr = (row *)0;\n\
             char a[sizeof(int[4][2]) == 32 && sizeof(int (*)[4]) == sizeof(void *) ? 1 : -1];\n\
             char b[_Alignof(struct s *) == _Alignof(void *) && _Alignof(row) == _Alignof(int) ? 1 : -1];\n\
             int sel = _Generic(fp, int (*)(int): 0, default: 1)\n\
                 + _Generic(rp, int (*)[3]: 0, default: 1)\n\
                 + _Generic(pr, row *: 0, default: 1);\n\
             return sel + (rp == 0 && fp(0) == 0 && cp == 0 && ul == 1 && a[0] + b[0] == 0 ? 0 : 1);\n\
         }"
            .to_string(),
    )
    .compile()
    .expect("every type-name consumer takes an abstract declarator");
}

#[test]
fn type_name_array_bound_constraints() {
    // C99 6.7.5.2p1: a bound in a type name is a constant expression
    // greater than zero, only the outermost bound may be omitted, and the
    // element type is complete.
    expect_compile_error(
        "int main(void) { return (int)sizeof(int[-1]); }",
        "must not be negative",
    );
    expect_compile_error(
        "int main(void) { return (int)sizeof(int[3][]); }",
        "array has incomplete element type: an array of unknown size",
    );
    expect_compile_error(
        "struct t;\n\
         int main(void) { return (int)_Alignof(struct t[2]); }",
        "array has incomplete element type `struct t`",
    );
    // A bound inside a group derives the same array, of pointers here
    // (C99 6.7.6); 6.7.5.2p1 and 6.7.5.3p1 rule out an array of functions
    // and a function returning an array.
    for (type_name, needle) in [
        ("int *[]", "`sizeof` applied to an incomplete type"),
        ("int (*[])(int)", "`sizeof` applied to an incomplete type"),
        ("int (*[3][])(int)", "an array of unknown size"),
        ("int (*[-1])(int)", "must not be negative"),
        ("int (*([3])(int))", "array of functions"),
        (
            "int (*)(void)[3]",
            "function returning an array or a function",
        ),
    ] {
        expect_compile_error(
            &alloc::format!("int main(void) {{ return (int)sizeof({type_name}); }}"),
            needle,
        );
    }
    // A typedef base takes the function suffix as well, and a function or
    // an array is no result for it.
    for base in ["typedef int t(int);", "typedef int t[3];"] {
        expect_compile_error(
            &alloc::format!("{base}\nint main(void) {{ return (int)sizeof(t (void)); }}"),
            "function returning an array or a function",
        );
    }
}

/// C99 6.7.5.2p1: the element type of an array is complete and no function
/// type wherever the array is formed: an object, a member, a parameter
/// before its adjustment, a typedef composition, a type name, a compound
/// literal and a variable-length array. Only the outermost bound may be
/// omitted, and a pointer to an incomplete type is complete.
#[test]
fn an_array_of_an_incomplete_element_type_is_rejected() {
    const UNKNOWN_SIZE: &str = "array has incomplete element type: an array of unknown size";
    const STRUCT_S: &str = "array has incomplete element type `struct S`";
    const VOID: &str = "array has incomplete element type `void`";
    let compile = |src: &str| {
        let src = alloc::format!(
            "struct S; enum E; typedef int T[]; typedef int Z[0]; typedef int F(void);\n\
             typedef void V;\n{src}\nint main(void) {{ return 0; }}\n"
        );
        // The PE targets complete an enum named before its definition.
        Compiler::with_target(src, crate::Target::LinuxX64).compile()
    };
    for (src, needle) in [
        ("int a[2][];", UNKNOWN_SIZE),
        ("extern int a[][2][];", UNKNOWN_SIZE),
        ("void f(void) { int a[2][]; }", UNKNOWN_SIZE),
        ("extern struct S s[2];", STRUCT_S),
        ("extern struct S s[];", STRUCT_S),
        ("void f(void) { struct S a[2]; }", STRUCT_S),
        ("extern void v[2];", VOID),
        ("V v[2];", VOID),
        (
            "extern enum E e[2];",
            "array has incomplete element type `enum E`",
        ),
        ("struct M { int m[2][]; };", UNKNOWN_SIZE),
        ("struct M { struct S s[2]; };", STRUCT_S),
        ("struct M { int n; struct S fam[]; };", STRUCT_S),
        ("struct L { struct L self[2]; };", "`struct L`"),
        ("void f(int a[][]);", UNKNOWN_SIZE),
        ("void f(int [][]);", UNKNOWN_SIZE),
        ("void f(struct S a[]);", STRUCT_S),
        ("void f(struct S []);", STRUCT_S),
        ("int f(a) int a[][]; { return 0; }", UNKNOWN_SIZE),
        ("T x[2];", UNKNOWN_SIZE),
        ("typedef int TT[2][];", UNKNOWN_SIZE),
        ("typedef struct S SA[];", STRUCT_S),
        ("T (*p)[2];", UNKNOWN_SIZE),
        ("void f(T a[2]);", UNKNOWN_SIZE),
        ("void f(T [2]);", UNKNOWN_SIZE),
        ("__typeof__(int[]) x[2];", UNKNOWN_SIZE),
        ("struct M { int n; T m[2]; };", UNKNOWN_SIZE),
        (
            "int f(void) { return (int)sizeof(int[2][]); }",
            UNKNOWN_SIZE,
        ),
        (
            "int f(void) { return (int)sizeof(int (*)[3][]); }",
            UNKNOWN_SIZE,
        ),
        (
            "int f(void) { return (int)sizeof(struct S (*)[2]); }",
            STRUCT_S,
        ),
        ("int f(void) { return (int)sizeof(void[2]); }", VOID),
        ("int f(void) { return (int)sizeof(T[2]); }", UNKNOWN_SIZE),
        ("void *p = (struct S[2]){ 0 };", STRUCT_S),
        (
            "int f(void) { void *p = (struct S[2]){ 0 }; return p != 0; }",
            STRUCT_S,
        ),
        ("void f(int n) { int a[n][]; }", UNKNOWN_SIZE),
        ("void f(int n) { struct S a[n]; }", STRUCT_S),
        ("void f(int n) { T a[n]; }", UNKNOWN_SIZE),
        (
            "int f(int n) { return (int)sizeof(int[n][]); }",
            UNKNOWN_SIZE,
        ),
        (
            "int f(int n) { return (int)sizeof(struct S[n]); }",
            STRUCT_S,
        ),
    ] {
        let msg = compile(src)
            .err()
            .unwrap_or_else(|| panic!("`{src}` compiled"))
            .to_string();
        assert!(
            msg.contains(needle) && msg.contains("[incomplete-element-type]"),
            "`{src}`: {msg}"
        );
    }
    let Err(e) = compile("extern F fa[2];") else {
        panic!("an array of functions compiled");
    };
    assert!(e.to_string().contains("array of functions"), "{e}");
    for src in [
        "extern int ok[][3];",
        "struct M { int n; int fam[]; };",
        "int (*p)[];",
        "int (*pp)[][3];",
        "struct S *ps[2];",
        "struct S *(*q)[2];",
        "T *tp[2];",
        "void f(T); void g(T a);",
        "void f(int (*a)[][2]);",
        "extern int (*fa[])(int);",
        "Z zz[2];",
        "struct D; struct D *dp; struct D { int x; }; struct D d[2];",
        "int f(void) { return (int)sizeof(T *[2]); }",
    ] {
        compile(src).unwrap_or_else(|e| panic!("`{src}`: {e}"));
    }
}

/// A diagnostic that names the brace an initializer or a member's aggregate
/// type expects spells it once.
#[test]
fn a_diagnostic_spells_an_expected_brace_once() {
    for (src, needle) in [
        (
            "struct S { int x; }; struct S b = 1;",
            "struct initializer must start with `{`",
        ),
        (
            "int a[2] = 1;",
            "array initializer must be a string literal or `{ ... }`",
        ),
        (
            "struct S { int x; }; struct S s[2] = 1;",
            "array initializer must start with `{`",
        ),
        (
            "struct S { int x; }; struct S s[] = 1;",
            "array initializer must start with `{`",
        ),
        (
            "struct S { int x; }; void f(void) { static struct S s[] = 1; }",
            "array initializer must start with `{`",
        ),
        (
            "struct T { struct 5 x; };",
            "aggregate name or `{` expected in field type",
        ),
    ] {
        let src = alloc::format!("{src}\nint main(void) {{ return 0; }}\n");
        let msg = Compiler::new(src.clone())
            .compile()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(msg.contains(needle) && !msg.contains("{{"), "{src}: {msg}");
    }
}

#[test]
fn binary_operator_operand_constraints() {
    // C99 6.5.5p2: `%` takes integer operands, on either side; 6.5.6p2:
    // an aggregate is not an operand of `+`.
    expect_compile_error(
        "int main(void) { double d = 1; int x = 2; return (int)(d % x); }",
        "invalid operands to binary `%`",
    );
    expect_compile_error(
        "int main(void) { double d = 1; int x = 2; return (int)(x % d); }",
        "invalid operands to binary `%`",
    );
    expect_compile_error(
        "struct s { int a; };\n\
         int main(void) { struct s x = {1}, y = {2}; return (x + y).a; }",
        "invalid operands to binary `+`",
    );
}

/// Compile `src` and run it under the VM, returning `main`'s value.
fn run_main(src: &str) -> i64 {
    let prog = Compiler::new(src.to_string())
        .compile()
        .unwrap_or_else(|e| panic!("compile failed: {e}\nsource: {src}"));
    crate::badc_backend::Vm::new(prog).run().unwrap()
}

#[test]
fn declaration_specifier_order_reads_the_same_in_every_scope() {
    // C99 6.7.1p1 / 6.7.2p2: the storage-class specifiers, type qualifiers,
    // function specifiers and type specifiers of a declaration may be
    // written in any order. File scope, block scope and a parameter list
    // read them through one parser, so every spelling below is accepted
    // wherever it is legal and declares the same object.

    // A `const` integer object folds its initializer into a later constant
    // expression, so the array bound reads the value back.
    for spec in [
        "static const int",
        "static int const",
        "const static int",
        "const int static",
        "int static const",
        "int const static",
    ] {
        let file = alloc::format!(
            "{spec} K = 4;\nint main(void) {{ int a[K]; return (int)(sizeof a / sizeof a[0]); }}"
        );
        assert_eq!(run_main(&file), 4, "{file}");
        let block = alloc::format!(
            "int main(void) {{ {spec} K = 4; int a[K]; return (int)(sizeof a / sizeof a[0]); }}"
        );
        assert_eq!(run_main(&block), 4, "{block}");
    }

    // C99 6.9.2p1: an `extern` declaration with an initializer defines the
    // object at file scope. C11 6.7.9p5 forbids the initializer at block
    // scope, so that combination is file-scope only.
    for spec in [
        "extern const int",
        "extern int const",
        "const extern int",
        "int extern const",
    ] {
        let file = alloc::format!(
            "{spec} K = 4;\nint main(void) {{ int a[K]; return (int)(sizeof a / sizeof a[0]); }}"
        );
        assert_eq!(run_main(&file), 4, "{file}");
    }

    // C99 6.7.5.3p2: `register` is the only storage class a parameter
    // declaration takes.
    for spec in [
        "register const int",
        "register int const",
        "const register int",
        "int register const",
    ] {
        let block = alloc::format!(
            "int main(void) {{ {spec} K = 4; int a[K]; return (int)(sizeof a / sizeof a[0]); }}"
        );
        assert_eq!(run_main(&block), 4, "{block}");
        let param =
            alloc::format!("int f({spec} k) {{ return k; }}\nint main(void) {{ return f(4); }}");
        assert_eq!(run_main(&param), 4, "{param}");
    }

    // A qualifier that folds no value still qualifies the object in every
    // position (C99 6.7.3, C11 6.7.2.4).
    for qual in ["volatile", "_Atomic"] {
        for spec in [
            alloc::format!("static {qual} int"),
            alloc::format!("static int {qual}"),
            alloc::format!("{qual} static int"),
            alloc::format!("{qual} int static"),
            alloc::format!("int static {qual}"),
            alloc::format!("int {qual} static"),
        ] {
            let file = alloc::format!("{spec} v = 4;\nint main(void) {{ return v; }}");
            assert_eq!(run_main(&file), 4, "{file}");
            // TODO: the block-scope specifier run consumes the storage
            // classes itself instead of routing through
            // `parse_decl_specifiers`, and its token set omits `_Atomic`, so
            // the two orders that put a storage class between `_Atomic` and
            // the type keyword are still rejected there.
            if spec == "_Atomic static int" || spec == "int static _Atomic" {
                continue;
            }
            let block = alloc::format!("int main(void) {{ {spec} v = 4; return v; }}");
            assert_eq!(run_main(&block), 4, "{block}");
        }
        let param = alloc::format!(
            "int f({qual} int k) {{ return k; }}\nint main(void) {{ return f(4); }}"
        );
        assert_eq!(run_main(&param), 4, "{param}");
    }

    // C99 6.7.5.1: `restrict` qualifies the pointer, so it follows the `*`
    // while the storage class stays among the declaration specifiers.
    for spec in [
        "static int *restrict",
        "int static *restrict",
        "static int *const restrict",
        "static int *restrict const",
    ] {
        let file = alloc::format!("int t = 4;\n{spec} p = &t;\nint main(void) {{ return *p; }}");
        assert_eq!(run_main(&file), 4, "{file}");
    }

    // A function specifier is one more specifier of the declaration.
    for spec in [
        "static inline int",
        "inline static int",
        "int static inline",
        "int inline static",
    ] {
        let src =
            alloc::format!("{spec} f(void) {{ return 4; }}\nint main(void) {{ return f(); }}");
        assert_eq!(run_main(&src), 4, "{src}");
    }

    // A `_Thread_local` object needs a thread pointer the VM does not
    // install, so the assertion here is the declaration's acceptance.
    for spec in [
        "static _Thread_local int",
        "_Thread_local static int",
        "int static _Thread_local",
        "_Thread_local int",
        "int _Thread_local",
    ] {
        let src = alloc::format!("{spec} t = 4;\nint main(void) {{ return t; }}");
        Compiler::new(src.clone())
            .compile()
            .unwrap_or_else(|e| panic!("compile failed: {e}\nsource: {src}"));
    }
}

#[test]
fn a_trailing_int_modifier_folds_into_the_base_type() {
    // C99 6.7.2p2: the type specifiers of a declaration are a multiset, so
    // `int unsigned` is `unsigned int` and `int long` is `long int` at file
    // scope as at block scope. An unsigned object compares above zero where
    // the signed one does not.
    assert_eq!(
        run_main("int unsigned x = 4294967295u;\nint main(void) { return x > 0; }"),
        1
    );
    assert_eq!(
        run_main("int main(void) { int unsigned x = 4294967295u; return x > 0; }"),
        1
    );
    // `long` is 4 bytes on LLP64 and 8 on LP64, so compare the folded
    // declaration with `long` itself rather than with a width.
    assert_eq!(
        run_main(
            "int long x = 4;\n\
             int main(void) { return (int)(sizeof x == sizeof(long)); }"
        ),
        1
    );
    assert_eq!(
        run_main("char unsigned c = 200;\nint main(void) { return c > 100; }"),
        1
    );
    assert_eq!(
        run_main("double long d = 4.0;\nint main(void) { return (int)d; }"),
        4
    );
    // The modifier folds with a storage-class specifier between it and the
    // type keyword.
    assert_eq!(
        run_main("int static unsigned x = 4;\nint main(void) { return (int)x; }"),
        4
    );
}

#[test]
fn the_typedef_storage_class_may_follow_the_type_specifier() {
    // C99 6.7.1p1 lists `typedef` among the storage-class specifiers, which
    // may appear anywhere in the declaration specifiers.
    assert_eq!(
        run_main("int typedef X;\nX v = 4;\nint main(void) { return v; }"),
        4
    );
    assert_eq!(
        run_main("struct S { int a; } typedef T;\nT t = { 4 };\nint main(void) { return t.a; }"),
        4
    );
    assert_eq!(
        run_main("enum { A = 4 } typedef E;\nE e = A;\nint main(void) { return (int)e; }"),
        4
    );
}

#[test]
fn a_trailing_noreturn_specifier_is_recorded() {
    // C11 6.7.4: `_Noreturn` on any declaration of the function marks it,
    // and the reachability analysis then treats a call to it as not
    // reaching its continuation. Either spelling of the declaration
    // records it, so neither leaves the fall-off diagnostic behind.
    for spec in ["_Noreturn void", "void _Noreturn"] {
        let src = alloc::format!(
            "{spec} die(void);\nint f(int x) {{ if (x) return x; die(); }}\n\
             int main(void) {{ return f(1); }}"
        );
        let prog = super::compile_str_bare_with_diags(&src, &["all"]);
        assert!(
            !prog.warnings.iter().any(|w| w
                .to_string()
                .contains("control reaches end of non-void function")),
            "{src}: {:?}",
            prog.warnings,
        );
    }
}

/// A block-scope declaration marks a function noreturn as a file-scope one
/// does, through `_Noreturn` among its specifiers or a leading or trailing
/// attribute, and the mark reaches no other declarator. A constant
/// condition's dead branch neither falls through nor ends a loop: a call
/// through a block-scope noreturn declaration, and a `for` whose only
/// `break` sits in a constant-false branch reached by a `goto` from its
/// third clause, do not warn. The warnings match clang's.
#[test]
fn fall_off_end_sees_block_scope_noreturn_and_constant_conditions() {
    let quiet = [
        "int f(void) { _Noreturn extern void d(void); d(); }",
        "int f(void) { extern _Noreturn void d(void); d(); }",
        "int f(void) { extern void d(void) __attribute__((noreturn)); d(); }",
        "int f(void) { do { __attribute__((__noreturn__)) extern void d(void) \
         __attribute__((__error__(\"x\"))); if (!(!(1))) d(); } while (0); }",
        "int f(int x) { for (int g = x; ; ({ goto out; })) if (0) { out: break; } \
         else return g; }",
        "int f(int x) { if (1) return x; }",
    ];
    let warned = [
        "int f(void) { __attribute__((noreturn)) extern void a(void); \
         extern void b(void); b(); }",
        "int f(void) { extern void a(void) __attribute__((noreturn)), b(void); b(); }",
        "_Noreturn void g(void) { extern void h(void); h(); for (;;); }\n\
         int f(void) { extern void h(void); h(); }",
        "int f(int x) { if (0) return x; }",
    ];
    for (src, warns) in quiet
        .iter()
        .map(|s| (s, false))
        .chain(warned.iter().map(|s| (s, true)))
    {
        let src = alloc::format!("{src}\nint main(void) {{ return 0; }}");
        let prog = super::compile_str_bare_with_diags(&src, &["all"]);
        let fell = prog.warnings.iter().any(|w| {
            w.to_string()
                .contains("control reaches end of non-void function `f`")
        });
        assert_eq!(fell, warns, "{src}: {:?}", prog.warnings);
    }
}

/// A condition whose known operands decide it leaves the other branch
/// dead for the fall-off analysis (checked against gcc 16.2.1's
/// -Wreturn-type at -O0 and -O2): `x || 1`, `x | 1`, `!(x && 0)`,
/// `(x & 0) == 0`, `!(x * 0)`, `x | ~0u`, `(x ^ x) == 0`, `x - x + 1` and
/// `(x, 1)` are true whatever `x`; `x && 0` and `x * 0` false; `x || 0`,
/// `x | 0` and `!x` undecided.
#[test]
fn fall_off_end_folds_conditions_their_known_operands_decide() {
    let quiet = [
        "x || 1",
        "0 == 0 || x < 4",
        "x | 1",
        "!(0 && x)",
        "(x & 0) == 0",
        "!(x * 0)",
        "x | 0xffffffff",
        "(x ^ x) == 0",
        "(x - x) + 1",
        "(x, 1)",
    ];
    let warned = ["x && 0", "x * 0", "x || 0", "x | 0", "!x"];
    for (cond, warns) in (quiet.iter().map(|s| (s, false))).chain(warned.iter().map(|s| (s, true)))
    {
        let src = alloc::format!(
            "int f(unsigned x) {{ if ({cond}) return 0; }}\nint main(void) {{ return 0; }}"
        );
        let prog = super::compile_str_bare_with_diags(&src, &["all"]);
        let fell = prog.warnings.iter().any(|w| {
            w.to_string()
                .contains("control reaches end of non-void function `f`")
        });
        assert_eq!(fell, warns, "{cond}: {:?}", prog.warnings);
    }
}

#[test]
fn a_typedef_name_after_an_int_modifier_is_not_a_type_specifier() {
    // C99 6.7.2p2: a typedef-name does not combine with `unsigned` /
    // `signed` / `short` / `long`, so the identifier after one is the
    // declarator's name, which then redeclares the alias as an object.
    // Both scopes read the declaration the same way.
    expect_compile_error(
        "typedef int Foo;\nunsigned Foo x;\nint main(void) { return 0; }",
        "duplicate global definition",
    );
    expect_compile_error(
        "int main(void) { typedef int Foo; unsigned Foo x; return 0; }",
        "duplicate local definition",
    );
}

#[test]
fn a_qualifier_may_follow_the_pointer_in_a_type_name() {
    // C99 6.7.6: the pointer part of an abstract declarator takes the same
    // qualifiers as a named declarator's, in every context that reads a type
    // name. One parser consumes that pointer run for all of them; the atomic
    // type specifier refuses the qualified type it then names (C11 6.7.2.4p3).
    assert_eq!(
        run_main("int g = 4;\nint main(void) { typeof(int *const) p = &g; return *p; }"),
        4
    );
    assert_eq!(
        run_main("int g = 4;\nint main(void) { int *p = (int *const)&g; return *p; }"),
        4
    );
    assert_eq!(
        run_main(
            "struct s { _Alignas(int *const) char c; int n; };\n\
             int main(void) { return (int)sizeof(struct s); }"
        ),
        8
    );
    assert_eq!(
        run_main("int main(void) { return (int)sizeof(int *const); }"),
        8
    );
}

#[test]
fn an_array_designator_reads_the_same_at_every_scope() {
    // C99 6.7.8p6: `[constant-expression]`, and the GNU `[lo ... hi]` range,
    // select the element the following value initializes. File scope, block
    // scope, a block-scope static and a compound literal read the subscript
    // through one parser, so each form is accepted the same way and a later
    // designator overrides what an earlier range wrote (6.7.8p19).
    assert_eq!(
        run_main(
            "int g[6] = { [0 ... 3] = 7, [2] = 9 };\n\
             int main(void) { return g[0] + g[2] + g[3] + g[4]; }"
        ),
        23
    );
    assert_eq!(
        run_main(
            "int main(void) { int a[6] = { [0 ... 3] = 7, [2] = 9 };\n\
                 return a[0] + a[2] + a[3] + a[4]; }"
        ),
        23
    );
    assert_eq!(
        run_main(
            "int main(void) { static int a[6] = { [0 ... 3] = 7, [2] = 9 };\n\
                 return a[0] + a[2] + a[3] + a[4]; }"
        ),
        23
    );
    assert_eq!(
        run_main(
            "int main(void) { int *a = (int[6]){ [0 ... 3] = 7, [2] = 9 };\n\
                 return a[0] + a[2] + a[3] + a[4]; }"
        ),
        23
    );
    // A nested array of struct indexes every dimension, then continues into
    // the element with a `.field` step.
    assert_eq!(
        run_main(
            "struct s { int a, b; };\n\
             struct s g2[2][3] = { [1][2].a = 5, [0][1] = { 3, 4 }, [1][2].b = 6 };\n\
             int main(void) {\n\
                 return g2[1][2].a + g2[1][2].b + g2[0][1].a + g2[0][1].b; }"
        ),
        18
    );
    assert_eq!(
        run_main(
            "struct s { int a, b; };\n\
             int main(void) {\n\
                 struct s v[2][3] = { [1][2].a = 5, [0][1] = { 3, 4 }, [1][2].b = 6 };\n\
                 return v[1][2].a + v[1][2].b + v[0][1].a + v[0][1].b; }"
        ),
        18
    );
    // A range over the outer dimension of an array of struct, and a member
    // array's own designator inside a struct initializer.
    assert_eq!(
        run_main(
            "struct s { int a, b; };\n\
             struct s g3[4] = { [0 ... 2] = { 1, 2 }, [1].b = 9 };\n\
             int main(void) { return g3[0].b + g3[1].b + g3[2].b + g3[3].b; }"
        ),
        13
    );
    assert_eq!(
        run_main(
            "struct s { int v[4]; };\n\
             int main(void) { struct s x = { .v[1 ... 2] = 3, .v[2] = 4 };\n\
                 return x.v[0] + x.v[1] + x.v[2] + x.v[3]; }"
        ),
        7
    );
}

#[test]
fn a_rejected_array_designator_reports_one_diagnostic() {
    // C99 6.7.8p6 requires a constant expression naming an element of the
    // array. Every scope applies the same three checks -- non-negative,
    // ordered range, in extent -- so the diagnostics do not vary with where
    // the initializer was written.
    for scope in [
        "int a[4] = { DESIG };",
        "int f(void) { int a[4] = { DESIG }; return a[0]; }",
        "int f(void) { static int a[4] = { DESIG }; return a[0]; }",
        "int f(void) { return (int[4]){ DESIG }[0]; }",
    ] {
        expect_compile_error(
            &scope.replace("DESIG", "[-1] = 1"),
            "array designator index must be non-negative (got -1)",
        );
        expect_compile_error(
            &scope.replace("DESIG", "[3 ... 1] = 1"),
            "array range designator high 1 below low 3",
        );
        expect_compile_error(
            &scope.replace("DESIG", "[1 = 1"),
            "`]` expected after array designator index",
        );
        expect_compile_error(&scope.replace("DESIG", "[1] 1"), "`=` expected after `[N]`");
    }
    // A non-constant index reaches the same constant-expression evaluator at
    // every scope; at file scope the object has no value to fold either.
    expect_compile_error(
        "int n; int a[4] = { [n] = 1 };",
        "constant integer expected (got identifier `n`)",
    );
    expect_compile_error(
        "int f(int n) { int a[4] = { [n] = 1 }; return a[0]; }",
        "constant integer expected (got identifier `n`)",
    );
    expect_compile_error(
        "int f(int n) { static int a[4] = { [n] = 1 }; return a[0]; }",
        "constant integer expected (got identifier `n`)",
    );
    expect_compile_error(
        "int f(int n) { return (int[4]){ [n] = 1 }[0]; }",
        "constant integer expected (got identifier `n`)",
    );
    // An index past the declared extent is reported against its bound, an
    // inner subscript's against its row's.
    expect_compile_error(
        "int a[4] = { [9] = 1 };",
        "array designator index 9 out of bounds [0, 4)",
    );
    expect_compile_error(
        "int f(void) { return (int[4]){ [9] = 1 }[0]; }",
        "array designator index 9 out of bounds [0, 4)",
    );
    expect_compile_error(
        "int a[2][2] = { [0][3] = 1 };",
        "array designator index 3 out of bounds [0, 2)",
    );
    for scope in [
        "struct s { int v[3]; }; struct s x = { DESIG };",
        "struct s { int v[3]; }; int f(void) { struct s x = { DESIG }; return x.v[0]; }",
        "struct s { int v[3]; };\n\
         int f(void) { static struct s x = { DESIG }; return x.v[0]; }",
    ] {
        expect_compile_error(
            &scope.replace("DESIG", ".v[7] = 1"),
            "array designator index 7 out of bounds [0, 3)",
        );
        expect_compile_error(
            &scope.replace("DESIG", ".v[1 ... 7] = 1"),
            "array designator index 1..7 out of bounds [0, 3)",
        );
    }
    for scope in [
        "struct s { int a; }; struct s x[2][3] = { DESIG };",
        "struct s { int a; }; int f(void) { struct s x[2][3] = { DESIG }; return x[0][0].a; }",
    ] {
        expect_compile_error(
            &scope.replace("DESIG", "[1][9].a = 1"),
            "array designator index 9 out of bounds [0, 3)",
        );
        expect_compile_error(
            &scope.replace("DESIG", "[1][-1].a = 1"),
            "array designator index -1 out of bounds [0, 3)",
        );
        // A subscript past the last dimension names a struct element, which
        // takes a `.field` step instead.
        expect_compile_error(
            &scope.replace("DESIG", "[1][2][0].a = 1"),
            "`[` designator on a non-array element",
        );
    }
    // Only the last subscript of a designator list may be a range.
    expect_compile_error(
        "struct s { int v[2][2]; }; struct s x = { .v[0 ... 1][0 ... 1] = 1 };",
        "two `[lo ... hi]` designators in one designator list",
    );
    expect_compile_error(
        "int a[2][2] = { [0 ... 1][0 ... 1] = 1 };",
        "range designator must be the last subscript",
    );
    // A `[N]` designator needs an array to index.
    expect_compile_error(
        "struct s { int v; }; struct s x = { .v[0] = 1 };",
        "`[N]` designator on a non-array field",
    );
}

/// `expect_compile_error` that also requires the `syntax` row.
fn expect_syntax_error(src: &str, needle: &str) {
    expect_compile_error(src, needle);
    expect_compile_error(src, "[B2020] [syntax]");
}

#[test]
fn call_arguments_are_separated_by_commas() {
    // C99 6.5.2p1: only `,` or `)` follows an argument, whatever the callee.
    for src in [
        "int printf(const char *, ...); int main(void) { printf(\"a\" 7 \"b\\n\"); return 0; }",
        "int f(int, int); int main(void) { return f(1 2); }",
        "int f(); int main(void) { return f(1 2); }",
        "int (*fp)(int, int); int main(void) { return fp(1 2); }",
        "int (*fp)(int, int); int main(void) { return (*fp)(1 2); }",
        "int main(void) { char c; __builtin_prefetch(&c 0); return 0; }",
    ] {
        expect_syntax_error(
            src,
            "expected `,` or `)` after argument (got integer literal)",
        );
    }
    for src in [
        "int f(int, int); int main(void) { return f(1, 2,); }",
        "int (*fp)(int); int main(void) { return fp(1,); }",
    ] {
        expect_syntax_error(src, "bad expression: got `)`");
    }
}

#[cfg(feature = "headers")]
#[test]
fn call_arguments_keep_adjacent_literals_and_parenthesized_commas() {
    // Adjacent literals are one argument (C99 5.1.1.2 phase 6), a macro may
    // supply several, and a parenthesized comma is an operator (6.5.17).
    let src = "#include <inttypes.h>\n\
               #define FMT \"%d\"\n\
               #define TWO 2, 3\n\
               static int pick(int a, int b) { return a * 10 + b; }\n\
               static int len(const char *s, int n) { int k = 0; while (s[k]) k++; return k * n; }\n\
               int main(void) {\n\
                   char buf[4];\n\
                   int x = 1;\n\
                   int (*fp)(int, int) = pick;\n\
                   char *p = buf;\n\
                   if (len(\"x=%\" PRIu64 \"\\n\", 1) != sizeof(\"x=%\\n\" PRIu64) - 1) return 1;\n\
                   if (len(\"v=\" FMT \";\", 2) != 10) return 2;\n\
                   if (pick((x++, x), (x, 3)) != 23 || fp((x, 1), 2) != 12) return 3;\n\
                   __builtin_prefetch(p++, 0, 3);\n\
                   return pick(TWO) == 23 && p == buf + 1 ? 0 : 4;\n\
               }";
    assert_eq!(super::run_str(src), 0);
}

#[test]
fn initializers_are_separated_by_commas() {
    // C99 6.7.8p1: an initializer-list is comma-separated. The check holds
    // for static and automatic objects, constant and runtime elements,
    // positional and designated entries, nested and brace-elided lists.
    let types = "struct S { int x, y; };\n\
                 struct T { char c[4]; int n; };\n\
                 struct N { struct S s; int z; };\n\
                 union U { int i; float f; };\n";
    let decls = [
        ("int a[] = { V 2 }", "integer literal"),
        ("int a[3] = { V, 2 3 }", "integer literal"),
        ("struct S s = { V 2 }", "integer literal"),
        ("int a[2][2] = { { V, 2 } { 3, 4 } }", "`{`"),
        ("int a[2][2] = { V, 2, 3 4 }", "integer literal"),
        ("struct S a[] = { { V, 2 } { 3, 4 } }", "`{`"),
        ("struct S a[2] = { V, 2, 3 4 }", "integer literal"),
        ("struct S a[] = { [0] = { V, 2 } [1] = { 3, 4 } }", "`[`"),
        ("struct T t = { V, 2, 3, 4 5 }", "integer literal"),
        ("struct N n = { { V, 2 } 3 }", "integer literal"),
        ("union U u = { V 2 }", "integer literal"),
        ("char c[4] = { V 'b' }", "integer literal"),
        ("int *p = (int[]){ V 2 }", "integer literal"),
    ];
    for (decl, got) in decls {
        let needle = format!("expected `,` or `}}` after initializer (got {got})");
        let constant = decl.replace('V', "1");
        let runtime = decl.replace('V', "v");
        for src in [
            format!("{types}{constant};\nint main(void) {{ return 0; }}"),
            format!("{types}int main(void) {{ {constant}; return 0; }}"),
            format!(
                "{types}int f(int v) {{ {runtime}; return 0; }}\nint main(void) {{ return f(1); }}"
            ),
        ] {
            expect_syntax_error(&src, &needle);
        }
    }
    // An element parsed as an assignment-expression reads a following
    // designator as a postfix operator on it (C99 6.5.2.1, 6.5.2.3), which
    // its operand type rejects; a constant element stops before it.
    let member = ". requires a struct value [B3020]";
    let separator = |got: &str| format!("expected `,` or `}}` after initializer (got {got})");
    for (decl, got, block, runtime) in [
        (
            "struct S s = { .x = V .y = 2 }",
            "`.`",
            member.to_string(),
            member,
        ),
        (
            "struct N n = { .s.x = V .z = 3 }",
            "`.`",
            member.to_string(),
            member,
        ),
        (
            "int a[4] = { [0] = V [1] = 2 }",
            "`[`",
            separator("`[`"),
            "subscripted value has type `int`, not a pointer or an array [B3020]",
        ),
    ] {
        let constant = decl.replace('V', "1");
        let runtime_decl = decl.replace('V', "v");
        expect_syntax_error(
            &format!("{types}{constant};\nint main(void) {{ return 0; }}"),
            &separator(got),
        );
        expect_compile_error(
            &format!("{types}int main(void) {{ {constant}; return 0; }}"),
            &block,
        );
        expect_compile_error(
            &format!(
                "{types}int f(int v) {{ {runtime_decl}; return 0; }}\nint main(void) {{ return f(1); }}"
            ),
            runtime,
        );
    }
    for src in [
        "struct F { int n; int v[]; }; struct F f = { 1, { 2 3 } }; int main(void) { return 0; }",
        "struct S { int x, y; }; int main(void) { static struct S a[] = { { 1, 2 } { 3, 4 } }; return 0; }",
        "struct S { int x, y; }; int main(void) { return ((struct S){ 1 2 }).x; }",
        "int main(void) { static void *t[] = { &&a 0 }; a: return 0; }",
    ] {
        expect_syntax_error(src, "expected `,` or `}` after initializer");
    }
}

#[test]
fn initializer_lists_keep_trailing_commas_and_elision() {
    // C99 6.7.8p1 permits one trailing `,` in each brace list; a brace-elided
    // run (6.7.8p20) shares the separators of the list around it.
    let src = "struct S { int x, y; };\n\
               struct T { char c[4]; int n; };\n\
               struct N { struct S s; int z; };\n\
               static int g1[] = { 1, 2, };\n\
               static struct S g2[2] = { 1, 2, 3, 4, };\n\
               static struct T g3 = { 1, 2, 3, 4, 5, };\n\
               static struct N g4 = { .s.x = 1, .z = 3, };\n\
               static int g5[2][2] = { { 1, 2, }, { 3, 4, }, };\n\
               static char g6[] = { \"ab\" \"cd\", };\n\
               static const char *g7[] = { \"a\" \"b\", \"c\", };\n\
               static int f(int v) {\n\
                   int a[] = { v, 2, };\n\
                   struct S s = { v, 2, };\n\
                   struct S b[2] = { v, 2, 3, 4, };\n\
                   struct T t = { v, 2, 3, 4, 5, };\n\
                   struct N n = { .s.x = v, .z = 3, };\n\
                   int c[2][2] = { { v, 2, }, { 3, 4, }, };\n\
                   int *p = (int[]){ v, 2, };\n\
                   int k = { v, };\n\
                   if (a[1] + s.y + b[1].y + t.n + n.z + c[1][1] + p[1] + k != 23) return 1;\n\
                   if (g1[1] + g2[1].y + g3.n + g4.z + g5[1][1] != 18) return 2;\n\
                   return sizeof g6 == 5 && g7[0][1] == 'b' && g7[1][0] == 'c' ? 0 : 3;\n\
               }\n\
               int main(void) { return f(1); }";
    assert_eq!(super::run_str(src), 0);
}

#[test]
fn enumerators_are_separated_by_commas() {
    // C99 6.7.2.2p1: enumerators are comma-separated; one `,` may trail.
    for src in [
        "enum E { A B }; int main(void) { return A; }",
        "enum E { A = 1 B }; int main(void) { return A; }",
        "int main(void) { enum E { A B }; return A; }",
    ] {
        expect_syntax_error(src, "expected `,` or `}` after enumerator (got identifier)");
    }
    assert_eq!(
        super::run_str("enum E { A, B = 5, C, }; int main(void) { return C - 6; }"),
        0
    );
}

/// gcc 16 and clang ignore an attribute they do not know, operands and all,
/// in the GNU and `__declspec` forms: an operand spelled as an attribute
/// applies nothing, on every target.
#[test]
fn an_unmodeled_attributes_operands_name_no_attribute() {
    use crate::{CompileOptions, Compiler, Target};
    let src = "struct __attribute__((no_such_attribute(packed))) S { char c; int i; };\n\
               struct __attribute__((no_such_attribute(aligned))) A { char c; };\n\
               struct __declspec(no_such_modifier(align(64))) D { char c; };\n\
               _Static_assert(sizeof(struct S) == 2 * sizeof(int), \"packed\");\n\
               _Static_assert(_Alignof(struct A) == 1, \"aligned\");\n\
               _Static_assert(_Alignof(struct D) == 1, \"align\");\n\
               void f(void) __attribute__((availability(ios, introduced=8.0, deprecated=13.0)));\n\
               enum { E __attribute__((availability(tvos, deprecated=9.0))) = 1 };\n\
               int main(void) { f(); return E - 1; }\n\
               void f(void) {}\n";
    for target in Target::ALL {
        let opts = CompileOptions::default();
        let program = Compiler::with_options(src.to_string(), target, opts).compile();
        let program = program.unwrap_or_else(|e| panic!("{target:?}: {e}"));
        assert!(
            program.warnings.is_empty(),
            "{target:?}: {:?}",
            program.warnings
        );
    }
}

#[test]
fn enumerators_take_attributes_after_their_names() {
    // C23 6.7.2.2p1 and GNU C: an attribute specifier may follow the
    // enumeration constant, before its `=`; a C23 redefinition takes it too.
    let src = "enum E { A __attribute__((deprecated)) = 2, B [[deprecated]], \
               C __attribute__((availability(macosx, introduced = 10.12))) = 7 };\n\
               int main(void) { enum F { X [[maybe_unused]] }; return A + B + C - 12 + X; }";
    assert_eq!(super::run_str(src), 0);
    let src = "enum E { A, B __attribute__((deprecated)) = 4 };\n\
               enum E { A [[deprecated]], B = 4 };\n\
               int main(void) { return B - 4; }";
    let std = crate::CStd::from_dialect("c23").unwrap();
    let opts = crate::CompileOptions::default().with_std(std);
    let program = Compiler::with_options(src.to_string(), crate::Target::LinuxX64, opts).compile();
    assert_eq!(super::Vm::new(program.unwrap()).run().unwrap(), 0);
}

#[test]
fn a_deprecated_enumerator_warns_where_it_is_used() {
    // GNU C `deprecated`, C23 `[[deprecated]]`: a use of an enumerator so declared
    // is diagnosed on its own line, with the attribute's message, in a value
    // or a constant expression; an inner scope's enumerator of that name is not.
    let src = "enum E { A __attribute__((deprecated)) = 2, B [[deprecated(\"use C\")]], C };\n\
               int a[B\n\
               ];\n\
               int main(void) {\n\
               int x = A\n\
               + C;\n\
               { enum { A = 5 }; x += A; }\n\
               return x + a[0] - 11;\n\
               }\n";
    let prog = super::compile_str_bare_with_diags(src, &[]);
    let uses: Vec<_> = (prog.warnings.iter())
        .filter(|w| w.code == crate::badc_codegen::diag::Code::DEPRECATED_DECLARATIONS)
        .map(|w| (w.loc.as_ref().map(|l| l.line), w.text.as_str()))
        .collect();
    let expected = [
        (Some(2), "`B` is deprecated: use C"),
        (Some(5), "`A` is deprecated"),
    ];
    assert_eq!(uses, expected);
    assert_eq!(super::Vm::new(prog).run().unwrap(), 0);
}

/// clang's `availability` on macOS: a use of a declaration deprecated at or
/// before the deployment target warns, and one obsoleted at or before it,
/// unavailable there, or `strict` and introduced after it is an error.
/// Another platform's clauses, and every clause on another target, leave
/// the use alone; clang's `unavailable` makes a use of a function, object,
/// typedef, tag, or enumerator an error on every target. The
/// operands of an attribute badc does not model name no attribute.
#[test]
fn availability_is_checked_against_the_deployment_target() {
    use crate::badc_codegen::diag::Code;
    use crate::{CompileOptions, Compiler, Target};
    let decls = "void dep(void) __attribute__((availability(macos,introduced=10.4,\
                     deprecated=10.10,message=\"use g\")));\n\
                 void dep3(void) __attribute__((availability(macosx, introduced = 10_4, \
                     deprecated = 10.12.4)));\n\
                 void obs(void) __attribute__((availability(macos,obsoleted=10.15)));\n\
                 void una(void) __attribute__((availability(macos,unavailable,message=\"gone\")));\n\
                 void ios(void) __attribute__((availability(ios,unavailable), \
                     availability(macos,introduced=14.0,deprecated=100000)));\n\
                 void late(void) __attribute__((availability(macos,strict,introduced=12.0)));\n\
                 void plain(void) __attribute__((unavailable(\"no\")));\n\
                 void other(void) __attribute__((no_such_attribute(deprecated, unavailable)));\n\
                 enum { OLD __attribute__((availability(macos,deprecated=10.0))) = 1 };\n\
                 typedef int T __attribute__((unavailable(\"t\")));\n\
                 struct __attribute__((unavailable)) S { int a; };\n\
                 enum { E __attribute__((unavailable)) = 1 };\n\
                 extern int v __attribute__((availability(macos,unavailable)));\n";
    let compile = |body: &str, target: Target, min: Option<u32>| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_macos_min(min);
        let src = alloc::format!("{decls}int f(void) {{ {body} return 0; }}\n");
        Compiler::with_options(src, target, opts).compile()
    };
    // The rows of `code`: an unavailable use is an error the parse goes past.
    let rows = |body: &str, target: Target, min: Option<u32>, code| -> Vec<String> {
        let program = compile(body, target, min).expect(body);
        (program.warnings.iter())
            .filter(|w| w.code == code)
            .inspect(|w| assert_eq!(w.level, code.default_level(), "{w:?}"))
            .map(|w| w.text.clone())
            .collect()
    };
    let deprecated = |body: &str, min: Option<u32>| {
        rows(
            body,
            Target::MacOSAarch64,
            min,
            Code::DEPRECATED_DECLARATIONS,
        )
    };
    let unavailable = |body: &str, target: Target, min: Option<u32>| {
        rows(body, target, min, Code::UNAVAILABLE_DECLARATIONS)
    };
    let all = "dep(); dep3(); ios(); other(); (void)OLD;";
    assert_eq!(
        deprecated(all, None),
        [
            "`dep` is deprecated: first deprecated in macOS 10.10 - use g",
            "`dep3` is deprecated: first deprecated in macOS 10.12.4",
            "`OLD` is deprecated: first deprecated in macOS 10.0",
        ]
    );
    let at_10_11 = Some(10 << 16 | 11 << 8);
    assert_eq!(
        deprecated(all, at_10_11),
        [
            "`dep` is deprecated: first deprecated in macOS 10.10 - use g",
            "`OLD` is deprecated: first deprecated in macOS 10.0",
        ]
    );
    for (body, min, error) in [
        (
            "obs();",
            None,
            Some("`obs` is unavailable: obsoleted in macOS 10.15"),
        ),
        ("obs();", at_10_11, None),
        (
            "una();",
            None,
            Some("`una` is unavailable: not available on macOS - gone"),
        ),
        (
            "late();",
            None,
            Some("`late` is unavailable: introduced in macOS 12.0"),
        ),
        ("late();", Some(12 << 16), None),
        ("plain();", None, Some("`plain` is unavailable: no")),
        ("T t = 0; (void)t;", None, Some("`T` is unavailable: t")),
        (
            "struct S *s = 0; (void)s;",
            None,
            Some("`S` is unavailable"),
        ),
        ("(void)E;", None, Some("`E` is unavailable")),
        (
            "(void)&v;",
            None,
            Some("`v` is unavailable: not available on macOS"),
        ),
    ] {
        let want: Vec<&str> = error.into_iter().collect();
        assert_eq!(unavailable(body, Target::MacOSAarch64, min), want, "{body}");
    }
    assert_eq!(
        unavailable("una(); obs();", Target::MacOSAarch64, None).len(),
        2
    );
    for target in [Target::LinuxX64, Target::WindowsAarch64] {
        let all = "dep(); obs(); una(); late(); plain();";
        assert_eq!(
            rows(all, target, None, Code::DEPRECATED_DECLARATIONS),
            [""; 0]
        );
        assert_eq!(
            unavailable(all, target, None),
            ["`plain` is unavailable: no"]
        );
    }
}

#[test]
fn deprecated_declarations_warn_where_they_are_used() {
    // GNU C `deprecated`, as gcc 16 diagnoses these sources: a use of a
    // function, object, member, typedef, or tag so declared warns, once for
    // each declarator whose specifiers name a deprecated type unless the
    // declarator is itself deprecated, and inside a deprecated function too;
    // a designator names a member without using it.
    let deprecated_uses = |src: &str| -> Vec<(u32, String)> {
        let prog = super::compile_str_bare_with_diags(src, &[]);
        (prog.warnings.iter())
            .filter(|w| w.code == crate::badc_codegen::diag::Code::DEPRECATED_DECLARATIONS)
            .map(|w| (w.loc.as_ref().map_or(0, |l| l.line), w.text.clone()))
            .collect()
    };
    let src = "struct __attribute__((deprecated)) S { int a; };\n\
               typedef int T __attribute__((deprecated(\"use int\")));\n\
               int g __attribute__((deprecated));\n\
               int f(void) __attribute__((deprecated));\n\
               enum __attribute__((deprecated)) E { E1 };\n\
               struct S;\n\
               struct S a1, b1;\n\
               T a2, b2 __attribute__((deprecated));\n\
               T a3 __attribute__((deprecated)), b3;\n\
               __attribute__((deprecated)) T a4, b4;\n\
               struct S *h1(void) __attribute__((deprecated));\n\
               T h2(void) __attribute__((deprecated));\n\
               void p(struct S *q, T r);\n\
               struct X { struct S m; T n, o; };\n\
               typedef struct S U __attribute__((deprecated));\n\
               typedef struct S V;\n\
               enum E e;\n\
               int k __attribute__((deprecated)) = 1, m = 2;\n\
               int (*fp)(void) = f;\n\
               int *gp = &g;\n\
               int z = sizeof(T) + sizeof(struct S);\n\
               __attribute__((deprecated)) int h3(void) { return f() + g; }\n\
               int use(void) {\n\
                 T t = (T)1;\n\
                 int g = 2;\n\
                 return t + g + k + m + f();\n\
               }\n\
               int f(void) { return 0; }\n\
               int main(void) { return use() - 6; }\n";
    let expected: Vec<(u32, String)> = [
        (7, "`S` is deprecated"),
        (7, "`S` is deprecated"),
        (8, "`T` is deprecated: use int"),
        (9, "`T` is deprecated: use int"),
        (13, "`S` is deprecated"),
        (13, "`T` is deprecated: use int"),
        (14, "`S` is deprecated"),
        (14, "`T` is deprecated: use int"),
        (14, "`T` is deprecated: use int"),
        (16, "`S` is deprecated"),
        (17, "`E` is deprecated"),
        (19, "`f` is deprecated"),
        (20, "`g` is deprecated"),
        (21, "`T` is deprecated: use int"),
        (21, "`S` is deprecated"),
        (22, "`f` is deprecated"),
        (22, "`g` is deprecated"),
        (24, "`T` is deprecated: use int"),
        (24, "`T` is deprecated: use int"),
        (26, "`k` is deprecated"),
        (26, "`f` is deprecated"),
    ]
    .map(|(l, t)| (l, t.to_string()))
    .into();
    assert_eq!(deprecated_uses(src), expected);
    let src = "struct __attribute__((deprecated)) S { int a; };\n\
               typedef int T __attribute__((deprecated));\n\
               int g __attribute__((deprecated));\n\
               enum E { E1 } __attribute__((deprecated));\n\
               struct R { int a; } __attribute__((deprecated(\"old\")));\n\
               T h4(void) { return 0; }\n\
               int q(int x __attribute__((deprecated))) { return x; }\n\
               int use(void) {\n\
                 int n = 0;\n\
                 for (T i = 0; i < 2; i++) n += i;\n\
                 typedef T T2;\n\
                 typedef T T3 __attribute__((deprecated));\n\
                 struct S s = {1};\n\
                 static T st;\n\
                 enum E e2 = E1;\n\
                 struct R r = {2};\n\
                 extern int g;\n\
                 n += sizeof g;\n\
                 n += (T){1};\n\
                 n += sizeof(typeof(T));\n\
                 n += ((struct S *)0 == 0);\n\
                 return n + s.a + st + e2 + r.a + g;\n\
               }\n\
               int main(void) { return use() - 13; }\n";
    let expected: Vec<(u32, String)> = [
        (6, "`T` is deprecated"),
        (7, "`x` is deprecated"),
        (10, "`T` is deprecated"),
        (11, "`T` is deprecated"),
        (13, "`S` is deprecated"),
        (14, "`T` is deprecated"),
        (15, "`E` is deprecated"),
        (16, "`R` is deprecated: old"),
        (18, "`g` is deprecated"),
        (19, "`T` is deprecated"),
        (20, "`T` is deprecated"),
        (21, "`S` is deprecated"),
        (22, "`g` is deprecated"),
    ]
    .map(|(l, t)| (l, t.to_string()))
    .into();
    assert_eq!(deprecated_uses(src), expected);
    let src = "struct M { int a __attribute__((deprecated)); int b, c __attribute__((deprecated(\"use b\"))); };\n\
               struct M gm = { .a = 1 };\n\
               int *ga = &gm.a;\n\
               struct N { struct M in; int d; } gn;\n\
               int *gc = &gn.in.c;\n\
               int use(struct M *p) {\n\
                 struct M m = { 1, 2, 3 };\n\
                 m.a = 4;\n\
                 int x = p->c + m.b;\n\
                 int s = sizeof m.a;\n\
                 return x + s + m.a + __builtin_offsetof(struct M, c) + gn.in.a;\n\
               }\n\
               int main(void) { return use(&gm) * 0; }\n";
    let expected: Vec<(u32, String)> = [
        (3, "`a` is deprecated"),
        (5, "`c` is deprecated: use b"),
        (8, "`a` is deprecated"),
        (9, "`c` is deprecated: use b"),
        (10, "`a` is deprecated"),
        (11, "`a` is deprecated"),
        (11, "`c` is deprecated: use b"),
        (11, "`a` is deprecated"),
    ]
    .map(|(l, t)| (l, t.to_string()))
    .into();
    assert_eq!(deprecated_uses(src), expected);
}

#[test]
fn unnamed_definition_parameters_keep_their_argument_positions() {
    expect_compile_error(
        "int f(a, int) int a; { return a; } int main(void) { return f(1, 2); }",
        "parameter declarations cannot follow a prototype [B2021]",
    );
    for src in [
        "int f(int) { return 0; } int main(void) { return f(1); }",
        "int f(int, ...) { return 0; } int main(void) { return f(1, 2); }",
        "int f(int a, char *) { return a; } int main(void) { return f(0, 0); }",
        "int f(int (*)(int), int b) { return b - 7; } int main(void) { return f(0, 7); }",
        "int f(int, int b, int, int d) { return b + d - 6; } int main(void) { return f(1, 2, 3, 4); }",
    ] {
        assert_eq!(super::run_str(src), 0, "{src}");
    }
    let src = "int f(int, char *);\n\
               int f(int a, char *b) { return a + !b; }\n\
               int main(void) { return f(-1, 0); }";
    assert_eq!(super::run_str(src), 0);
}

#[test]
fn parameter_declarations_are_separated_by_commas() {
    // C99 6.7.5p1: a parameter-type-list or identifier-list is
    // comma-separated, with a declaration (or `...`) after every `,`. One
    // parser serves prototypes, definitions, function-pointer declarators,
    // type names and old-style identifier lists.
    for src in [
        "int f(int a int b);",
        "int f(int a int b) { return a; }",
        "int (*fp)(int a int b);",
        "typedef int F(int a int b);",
        "struct S { int (*cb)(int a int b); };",
        "int g(int (*cb)(int a int b));",
        "unsigned long n = sizeof(int (*)(int a int b));",
        "int g(void *p) { return ((int (*)(int a int b))p)(1, 2); }",
        "int g(void) { int f(int a int b); return 0; }",
        "int f(a b) int a, b; { return a; }",
        "int f(int a ...);",
    ] {
        expect_syntax_error(
            &format!("{src}\nint main(void) {{ return 0; }}"),
            "expected `,` or `)` after parameter declaration (got ",
        );
    }
    for (src, got) in [
        ("int f(int a,);", "`)`"),
        ("int f(int,);", "`)`"),
        ("int f(a,) int a; { return a; }", "`)`"),
        ("int f(, int a);", "`,`"),
        ("int f(,);", "`,`"),
        ("int f(a,, b) int a, b; { return a; }", "`,`"),
    ] {
        expect_syntax_error(
            &format!("{src}\nint main(void) {{ return 0; }}"),
            &format!("parameter declaration expected (got {got})"),
        );
    }
    let src = "int f(void);\n\
               int g(int, char *, ...);\n\
               int (*h)(int a, int b);\n\
               int k(int (*)(int, int), int);\n\
               int kr(a, b) int a; char *b; { return a + !b; }\n\
               int main(void) { return kr(-1, 0); }";
    assert_eq!(super::run_str(src), 0);
}

#[test]
fn attributes_are_separated_by_commas() {
    // GNU and C23 attribute lists are comma-separated.
    for src in [
        "int x __attribute__((unused used));",
        "int x __attribute__((section(\"a\") used));",
        "int x __attribute__((aligned(8) used));",
        "__attribute__((noinline unused)) static void f(void) {}",
        "void f(int a __attribute__((unused used)));",
    ] {
        expect_syntax_error(
            &format!("{src}\nint main(void) {{ return 0; }}"),
            "expected `,` or `)` after attribute (got identifier)",
        );
    }
    expect_syntax_error(
        "[[gnu::unused gnu::used]] int x;\nint main(void) { return 0; }",
        "expected `,` or `]]` after attribute (got identifier)",
    );
    // Empty positions are permitted; `__declspec` modifiers are space-separated.
    let src = "int x __attribute__((unused, used));\n\
               int y __attribute__(());\n\
               int z __attribute__((, unused,));\n\
               [[gnu::unused, gnu::used]] int w;\n\
               [[]] int v;\n\
               [[, gnu::unused,]] int u;\n\
               __declspec(noinline noreturn) void g(void);\n\
               void f(const char *, ...) __attribute__((format(printf, 1, 2), nonnull(1)));\n\
               int h(void) __attribute__((availability(macos, introduced=10.10.2)));\n\
               int main(void) { return 0; }";
    Compiler::new(src.to_string())
        .compile()
        .expect("comma-separated attribute lists");
}

#[test]
fn a_declaration_ends_at_a_semicolon_and_a_definition_at_its_body() {
    // C17 6.7p1: a declaration ends at `;`; only a function definition
    // (6.9.1p1) ends at the `}` of its body.
    for src in [
        "int f}",
        "int f } int g;",
        "int x = 1 }",
        "int(f)}",
        "int f",
        "int main(void) { int x } ",
    ] {
        expect_syntax_error(src, "expected `,` or `;` after declarator (got ");
    }
    let src = "int a, b;\n\
               int f(void) { return a; } int g;\n\
               int h(c) int c; { return c; }\n\
               int main(void) { return f() + h(b) + g; }";
    assert_eq!(super::run_str(src), 0);
}

#[test]
fn block_declarators_are_separated_by_commas() {
    // C99 6.7p1: declarators are comma-separated in every declaration form.
    for src in [
        "int main(void) { typedef int A B; return 0; }",
        "int f(a, b) int a b; { return a; } int main(void) { return 0; }",
        "int main(void) { int foo(int) bar(int); return 0; }",
        "int main(void) { int foo(int) 1 2 3; return 0; }",
        "int main(void) { int foo(int), x = 1 y; return x; }",
    ] {
        expect_syntax_error(src, "expected `,` or `;` after declarator (got ");
    }
    let src = "int foo(int v) { return v + 1; }\n\
               int bar(int v) { return v * 2; }\n\
               int main(void) {\n\
                   int foo(int), bar(int);\n\
                   int x = 1, baz(int);\n\
                   int qux(int), y = foo(x);\n\
                   typedef int A, *B;\n\
                   A a = 3;\n\
                   B b = &a;\n\
                   return foo(1) + bar(2) + y + *b == 2 + 4 + 2 + 3 ? 0 : 1;\n\
               }";
    assert_eq!(super::run_str(src), 0);
}

#[test]
fn a_qualifier_inside_an_abstract_declarator_group_is_kept() {
    // C99 6.7.5.1p1: the `const` after a `*` qualifies that pointer inside
    // the parentheses of an abstract declarator too; the type prints it.
    expect_compile_error(
        "int main(void) { return (int)((int (*const *)[3])0 * 2); }",
        "`int (* const *)[3]`",
    );
}

#[test]
fn generic_associations_are_separated_by_commas() {
    // C11 6.5.1.1p1: a generic-assoc-list is comma-separated. The check holds
    // whichever association is selected and whether the selection is folded
    // into a static initializer, an aggregate element or an enumerator.
    for (assocs, got) in [
        ("int: 1 default: 2", "`default`"),
        ("double: 1 int: 2", "`int`"),
        ("default: 1 int: 2", "`int`"),
        ("double: 1 x: 2, int: 3", "`:`"),
        ("int: 1 2", "integer literal"),
    ] {
        let needle = format!("expected `,` or `)` after generic association (got {got})");
        for src in [
            format!("int x = _Generic(1, {assocs});\nint main(void) {{ return 0; }}"),
            format!("int a[] = {{ _Generic(1, {assocs}) }};\nint main(void) {{ return 0; }}"),
            format!("enum {{ E = _Generic(1, {assocs}) }};\nint main(void) {{ return 0; }}"),
            format!("int main(void) {{ int y = 1; return _Generic(y, {assocs}); }}"),
        ] {
            expect_syntax_error(&src, &needle);
        }
    }
    let src = "typedef long L;\n\
               int g = _Generic(1L, L: 1, default: 2);\n\
               int main(void) {\n\
                   int y = 2;\n\
                   int a = _Generic(y, default: 0, int: y > 1 ? 3 : 4);\n\
                   int b = _Generic(y, int: y ?: 5, char *: 6);\n\
                   int c = _Generic((char)y, char: (int){ 7 }, default: sizeof(int));\n\
                   int d = _Generic(y, int: _Generic(y, long: 1, default: 8), default: 0);\n\
                   return g + a + b + c + d == 21 ? 0 : 1;\n\
               }";
    assert_eq!(super::run_str(src), 0);
}

#[test]
fn static_init_reads_only_a_const_object_in_bounds() {
    // A static initializer reads an element or member of a `const` object
    // with static storage and an initializer; one of a writable object, one
    // past the object, or one of an object whose initializer comes later is
    // not a constant expression -- not the element's address either.
    let decls = "int a[3] = {1, 2, 3}; struct S { int x; } s[2]; int m[2][3]; \
                 static const int c3[3] = {1, 2, 3}; static const int tent[2];";
    for (init, name) in [
        ("int v = a[1];", "a"),
        ("int v = s[1].x;", "s"),
        ("struct T { int y; } t = { s[0].x };", "s"),
        ("int v = m[1][2];", "m"),
        ("int v = c3[3];", "c3"),
        ("int v = tent[1];", "tent"),
    ] {
        expect_compile_error(
            &format!("{decls} {init}"),
            &format!("constant integer expected (got identifier `{name}`)"),
        );
    }
}

/// The value builtins take gcc's operands: their arity, the conversion of
/// each operand to its parameter type, and integer constants for
/// `__builtin_prefetch`'s access kind and locality, which outside their
/// range warn and are taken as 0.
#[test]
fn value_builtins_check_their_operands() {
    let with_main = |body: &str| alloc::format!("{body}\nint main(void) {{ return 0; }}\n");
    for (body, needle) in [
        (
            "long f(int x) { return __builtin_expect(x); }",
            "too few arguments to `__builtin_expect` (expected 2, got 1)",
        ),
        (
            "void f(void) { __builtin_prefetch(); }",
            "too few arguments to `__builtin_prefetch` (expected 1 to 3, got 0)",
        ),
        (
            "double f(void) { return __builtin_inf(1); }",
            "too many arguments to `__builtin_inf` (expected 0)",
        ),
        (
            "void *f(int *p) { return __builtin_assume_aligned(p, 8, 1, 2); }",
            "too many arguments to `__builtin_assume_aligned` (expected 2 to 3)",
        ),
        (
            "void f(int *p, int r) { __builtin_prefetch(p, r); }",
            "argument 2 of `__builtin_prefetch` is not an integer constant expression",
        ),
        (
            "struct s { int a; } v; int f(void) { return __builtin_isdigit(v); }",
            "incompatible struct types in argument 1 of `__builtin_isdigit`",
        ),
        (
            "int f(void) { return __builtin_toascii((void)0); }",
            "`void` expression used as a value",
        ),
        (
            "static double d = __builtin_nan(\"abc\");",
            "`__builtin_nan` is constant only for a literal spelling a number",
        ),
    ] {
        expect_compile_error(&with_main(body), needle);
    }
    let warnings = |body: &str| -> Vec<(crate::badc_codegen::diag::Code, String)> {
        Compiler::new(with_main(body))
            .compile()
            .expect("compile")
            .warnings
            .iter()
            .map(|w| (w.code, w.to_string()))
            .collect()
    };
    let w = warnings("void f(int *p) { __builtin_prefetch(p, 2, 4); }");
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(
        w[0].0,
        crate::badc_codegen::diag::Code::BUILTIN_ARGUMENT_RANGE
    );
    assert!(
        w[0].1
            .contains("argument 3 of `__builtin_prefetch` is 4, not 0 to 3"),
        "{w:?}"
    );
    // -Wint-conversion is an error by default.
    expect_compile_error(
        &with_main("long f(int *p) { return __builtin_expect(p, 0); }"),
        "pointer assigned to integer in argument 1 of `__builtin_expect`",
    );
    // Any alignment value is taken, constant or not.
    assert!(
        warnings("void *f(int *p, int a) { return __builtin_assume_aligned(p, a); }").is_empty()
    );
}

/// The classification builtins take one real floating operand, which
/// `signbitf` and `signbitl` convert as a parameter would; `fpclassify`
/// takes its five classes as integer constants first.
#[test]
fn classification_builtins_check_their_operands() {
    let with_main = |body: &str| alloc::format!("{body}\nint main(void) {{ return 0; }}\n");
    for (body, needle) in [
        (
            "int f(int i) { return __builtin_isnan(i); }",
            "non-floating-point argument in call to `__builtin_isnan`",
        ),
        (
            "int f(double *p) { return __builtin_signbit(p); }",
            "non-floating-point argument in call to `__builtin_signbit`",
        ),
        (
            "int f(void) { return __builtin_fpclassify(0, 1, 2, 3, 4, 5); }",
            "non-floating-point argument in call to `__builtin_fpclassify`",
        ),
        (
            "static int s = __builtin_isinf_sign(1);",
            "non-floating-point argument in call to `__builtin_isinf_sign`",
        ),
        (
            "int f(double x, int k) { return __builtin_fpclassify(k, 1, 2, 3, 4, x); }",
            "argument 1 of `__builtin_fpclassify` is not an integer constant expression",
        ),
        (
            "int f(double x) { return __builtin_isinf(x, x); }",
            "too many arguments to `__builtin_isinf` (expected 1)",
        ),
        (
            "int f(void) { return __builtin_fpclassify(0, 1, 2, 3, 4); }",
            "too few arguments to `__builtin_fpclassify` (expected 6, got 5)",
        ),
    ] {
        expect_compile_error(&with_main(body), needle);
    }
    let converted = "static int s = __builtin_signbitf(-1) + __builtin_signbitl(-1);\n\
                     int f(int i) { return __builtin_signbitf(i) + __builtin_signbitl(i); }";
    Compiler::new(with_main(converted))
        .compile()
        .expect("compile");
}

/// `__builtin_classify_type` classifies a type name as it stands, as gcc 14
/// does, and an expression as a variadic argument converts it, unevaluated.
/// `__builtin_assume` takes a scalar it does not evaluate.
#[test]
fn type_class_and_assume_builtins_check_their_operands() {
    let src = "typedef int v4 __attribute__((vector_size(16)));\n\
               struct s { int a; }; union u { int a; }; enum e { E0 };\n\
               _Static_assert(__builtin_classify_type(void) == 0, \"void\");\n\
               _Static_assert(__builtin_classify_type(char) == 1, \"char\");\n\
               _Static_assert(__builtin_classify_type(enum e) == 3, \"enum\");\n\
               _Static_assert(__builtin_classify_type(_Bool) == 4, \"bool\");\n\
               _Static_assert(__builtin_classify_type(void *) == 5, \"pointer\");\n\
               _Static_assert(__builtin_classify_type(long double) == 8, \"real\");\n\
               _Static_assert(__builtin_classify_type(int(void)) == 10, \"function\");\n\
               _Static_assert(__builtin_classify_type(struct s) == 12, \"record\");\n\
               _Static_assert(__builtin_classify_type(union u) == 13, \"union\");\n\
               _Static_assert(__builtin_classify_type(int[3]) == 14, \"array\");\n\
               _Static_assert(__builtin_classify_type(v4) == 19, \"vector\");\n\
               _Static_assert(__builtin_classify_type((_Bool)1) == 1, \"promoted\");\n\
               int main(void) { int i = 0; __builtin_assume(i++ == 0); return i; }\n";
    assert_eq!(super::run_str(src), 0);
    let with_main = |body: &str| alloc::format!("{body}\nint main(void) {{ return 0; }}\n");
    for (body, needle) in [
        (
            "int f(void) { return __builtin_classify_type((void)0); }",
            "`void` expression used as a value",
        ),
        (
            "struct s { int a; } v; void f(void) { __builtin_assume(v); }",
            "argument 1 of `__builtin_assume` is not of scalar type",
        ),
        (
            "int f(void) { return __builtin_flt_rounds(1); }",
            "too many arguments to `__builtin_flt_rounds` (expected 0)",
        ),
        (
            "double f(char *s) { return __builtin_nans(s); }\n\
             static double d = __builtin_nans(\"x\");",
            "`__builtin_nans` is constant only for a literal spelling a number",
        ),
    ] {
        expect_compile_error(&with_main(body), needle);
    }
}

/// `__builtin_dynamic_object_size` answers as `__builtin_object_size` does,
/// and a diagnostic about either names the spelling the call used.
#[test]
fn dynamic_object_size_answers_the_object_size() {
    let src = "int main(void) {\n\
                   char buf[16];\n\
                   return __builtin_dynamic_object_size(buf + 4, 1) == 12\n\
                       && __builtin_dynamic_object_size(buf, 2) == 16 ? 0 : 1;\n\
               }\n";
    assert_eq!(super::run_str(src), 0);
    expect_compile_error(
        "int f(char *p) { return __builtin_dynamic_object_size(p, 4); }",
        "`__builtin_dynamic_object_size` type must be 0..=3",
    );
}

/// `__builtin_va_arg_pack()` is the last argument of a call, past the named
/// parameters of a variadic prototype, in a variadic function; the count
/// needs a variadic function as well.
#[test]
fn va_arg_pack_is_a_variadic_call_s_last_argument() {
    let bad = "is valid only as the last argument of a call";
    for body in [
        "return sum(__builtin_va_arg_pack(), 1);",
        "return sum(n, 1 + __builtin_va_arg_pack());",
        "return two(n, __builtin_va_arg_pack());",
        "int x = __builtin_va_arg_pack(); return x;",
    ] {
        let src = alloc::format!(
            "int sum(int n, ...);
int two(int a, int b);
int f(int n, ...) {{ {body} }}
"
        );
        expect_compile_error(&src, bad);
    }
    for builtin in ["__builtin_va_arg_pack", "__builtin_va_arg_pack_len"] {
        expect_compile_error(
            &alloc::format!(
                "int sum(int n, ...);
int f(int n) {{ return sum(n, {builtin}()); }}
"
            ),
            &alloc::format!("`{builtin}` used in function with fixed arguments"),
        );
    }
}

/// clang's `__builtin_sponentry()` is an AArch64 builtin: a `void *` with no
/// operand there, and an unknown function on x86-64.
#[test]
fn sponentry_is_an_aarch64_builtin() {
    use crate::{CompileOptions, Compiler, Target};
    let compile = |src: &str, target: Target| {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.into(), target, opts)
            .compile()
            .map(|_| ())
    };
    let ok = "void *f(void) { return __builtin_sponentry(); }\n";
    for target in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::LinuxAarch64,
        Target::WindowsAarch64,
        Target::MacOSAarch64,
    ] {
        let at = alloc::format!("{target:?}");
        if !target.is_aarch64() {
            let err = compile(ok, target).expect_err(&at).to_string();
            assert!(
                err.contains("unknown function `__builtin_sponentry`"),
                "{at}: {err}"
            );
            continue;
        }
        compile(ok, target).expect(&at);
        for (src, want) in [
            (
                "void *f(void) { return __builtin_sponentry(1); }\n",
                "too many arguments",
            ),
            (
                "int f(void) { int x = __builtin_sponentry(); return x; }\n",
                "pointer assigned to integer",
            ),
        ] {
            let err = compile(src, target).expect_err(&at).to_string();
            assert!(err.contains(want), "{at}: {err}");
        }
    }
}

/// clang's os_log builtins take a string literal format with no `%n` and
/// a mask type of 1 to 8 characters, and scalar arguments; the size
/// builtin, which clang does not check the format for, accepts `%n`.
#[test]
fn os_log_builtins_check_the_format_and_arguments() {
    for (call, want) in [
        ("__builtin_os_log_format(b, g, 1)", "is a string literal"),
        (
            "__builtin_os_log_format(b, \"%n\", &i)",
            "`%n` is not allowed",
        ),
        (
            "__builtin_os_log_format(b, \"%{mask.abcdefghi}d\", 1)",
            "mask type is 1 to 8 characters",
        ),
        (
            "__builtin_os_log_format(b, \"%{mask.}d\", 1)",
            "mask type is 1 to 8 characters",
        ),
        (
            "__builtin_os_log_format(b, \"%d\", p)",
            "argument 3 of `__builtin_os_log_format` is not a scalar",
        ),
        (
            "__builtin_os_log_format_buffer_size(\"%d\", p)",
            "argument 2 of `__builtin_os_log_format_buffer_size` is not a scalar",
        ),
        ("__builtin_os_log_format(b)", "too few arguments"),
    ] {
        let src = alloc::format!(
            "struct P {{ int a; }};
const char *g;
void f(unsigned char *b, struct P p, int i) {{ {call}; }}
"
        );
        expect_compile_error(&src, want);
    }
    expect_compiles(
        "int i;
_Static_assert(__builtin_os_log_format_buffer_size(\"%n %d\", &i, 1) == 2 + 10 + 6, \"\");
int main(void) { return 0; }
",
        "a %n in the size builtin's format",
    );
}

/// On Mach-O a `section` operand with a comma is a section specifier, read
/// as clang reads it; elsewhere it names an ELF or COFF section.
#[test]
fn a_mach_o_section_attribute_is_a_section_specifier() {
    use crate::{CompileOptions, Compiler, Target};
    let compile = |spec: &str, target: Target| {
        let src = alloc::format!("int v __attribute__((section(\"{spec}\"))) = 1;\n");
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src, target, opts)
            .compile()
            .map(|_| ())
    };
    for (spec, want) in [
        ("__DATA,__x,bogus", "uses an unknown section type"),
        ("__DATA,__x,regular,bogus", "has invalid attribute"),
        ("__DATA,__x,symbol_stubs", "requires a size specifier"),
        (",__x", "requires a segment whose length"),
        (
            "__DATA,__0123456789abcdefg",
            "requires a section whose length",
        ),
        (
            "__DATA,__term,mod_term_funcs",
            "which badc's images do not model",
        ),
        (
            "__FOO,__x",
            "segment `__FOO`, which badc's images do not model",
        ),
        (
            "__TEXT,__z,zerofill",
            "where badc's images do not model one",
        ),
        ("__DATA_CONST,__z,zerofill", "`__DATA_CONST`, where"),
    ] {
        let err = compile(spec, Target::MacOSAarch64)
            .expect_err(spec)
            .to_string();
        assert!(err.contains(want), "{spec}: {err}");
        compile(spec, Target::LinuxX64).expect(spec);
    }
    for spec in [
        " __TEXT , __s , cstring_literals ",
        "__DATA,__x,regular,no_dead_strip",
        "plain",
    ] {
        compile(spec, Target::MacOSAarch64).expect(spec);
    }
}

/// Under the interpreter a checking builtin makes its plain function's call
/// when the write fits the object size, and aborts the program when not.
#[cfg(feature = "headers")]
#[test]
fn checking_builtins_check_the_object_size_under_the_interpreter() {
    let src = "#include <stdio.h>\n\
               #include <string.h>\n\
               int main(int argc, char **argv) {\n\
                   char b[8];\n\
                   size_t n = (size_t)argc + 3;\n\
                   if (__builtin___memcpy_chk(b, \"abcd\", n, sizeof b) != b) return 1;\n\
                   if (__builtin___strcpy_chk(b, \"xy\", sizeof b) != b || strcmp(b, \"xy\")) return 2;\n\
                   if (__builtin___strncat_chk(b, \"zzzz\", 2, sizeof b) != b || strcmp(b, \"xyzz\")) return 3;\n\
                   if (__builtin___sprintf_chk(b, 1, sizeof b, \"%d\", 1234567) != 7) return 4;\n\
                   if (__builtin___snprintf_chk(b, 3, 1, sizeof b, \"%d\", 99999) != 5 || strcmp(b, \"99\")) return 5;\n\
                   return argc > 1 ? __builtin___memcpy_chk(b, argv[0], n + 8, sizeof b) == b : 0;\n\
               }\n";
    assert_eq!(super::run_str(src), 0);
    let overflow = "#include <stdio.h>\n\
                    int main(void) {\n\
                        char b[4];\n\
                        return __builtin___sprintf_chk(b, 1, sizeof b, \"%d\", 12345);\n\
                    }\n";
    let aborted = if cfg!(windows) { 3 } else { 134 };
    assert_eq!(super::run_str(overflow), aborted);
}

/// A diagnostic about a `__builtin_` call names the spelling the call used:
/// a library builtin (`__builtin_strlen` binds `strlen`, whether a header
/// declares it or not) and an intrinsic one, for the argument count and an
/// argument's type.
#[test]
fn a_builtin_call_is_named_as_written() {
    use crate::{CompileOptions, Target};
    let report = |src: &str, freestanding: bool| -> String {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_freestanding(freestanding);
        match Compiler::with_options(src.to_string(), Target::LinuxX64, opts).compile() {
            Ok(p) => p.warnings.iter().map(|w| w.to_string() + "\n").collect(),
            Err(e) => e.to_string(),
        }
    };
    let s = "struct S { int x; };\n";
    for (body, needle) in [
        (
            "unsigned long f(void) { return __builtin_strlen(\"a\", 1); }",
            "too many arguments to `__builtin_strlen` (expected 1, got at least 2)",
        ),
        (
            "unsigned long f(void) { return __builtin_strlen(); }",
            "too few arguments to `__builtin_strlen` (expected 1, got 0)",
        ),
        (
            "unsigned long f(void) { return __builtin_strlen(5); }",
            "integer assigned to pointer in argument 1 of `__builtin_strlen`",
        ),
        (
            "unsigned long f(struct S s) { return __builtin_strlen(s); }",
            "incompatible struct types in argument 1 of `__builtin_strlen`",
        ),
        (
            "int f(void *p) { return __builtin_memcmp(p, p); }",
            "too few arguments to `__builtin_memcmp` (expected 3, got 2)",
        ),
        (
            "int f(void) { return __builtin_printf(); }",
            "too few arguments to `__builtin_printf` (expected at least 1, got 0)",
        ),
        (
            "double f(void) { return __builtin_sqrt(); }",
            "too few arguments to `__builtin_sqrt` (expected at least 1, got 0)",
        ),
        (
            "double f(struct S s) { return __builtin_sqrt(s); }",
            "incompatible struct types in argument 1 of `__builtin_sqrt`",
        ),
        (
            "int f(void) { return __builtin_popcount(1, 2); }",
            "too many arguments to `__builtin_popcount`",
        ),
        (
            "int f(int *p) { return __builtin_popcount(p); }",
            "pointer assigned to integer in argument 1 of `__builtin_popcount`",
        ),
        (
            "double f(double x) { return __builtin_fma(x, x); }",
            "too few arguments to `__builtin_fma` (expected 3, got 2)",
        ),
    ] {
        for freestanding in [false, true] {
            let got = report(&format!("{s}{body}\n"), freestanding);
            let what = format!("{body} freestanding={freestanding}\n{got}");
            assert!(got.contains(needle) && !got.contains(".builtin"), "{what}");
        }
    }
}

/// `-Wstrict-prototypes` under C99's rules: a function declarator
/// whose empty or identifier list declares no prototype (C99 6.7.5.3p14),
/// in a declaration, a pointer, a typedef, a parameter, a member and a
/// type name, but not in a cast's type name; a definition reports only
/// when no earlier declaration gave the function a prototype. The lines
/// are gcc 16.2.1's under `-std=gnu17` for the same unit.
#[test]
fn strict_prototypes_reports_where_gcc_does() {
    let src = "int f();\n\
               int g(void);\n\
               int g() { return 0; }\n\
               int h() { return 0; }\n\
               int k(a) int a; { return a; }\n\
               int (*fp)();\n\
               typedef int T();\n\
               void u(int (*cb)());\n\
               struct s { int (*op)(); };\n\
               int w(void) { int (*lp)() = 0; extern int e(); (void)lp; return sizeof(int (*)()); }\n\
               void c(void) { (void)(int (*)(void))(int (*)())0; }\n\
               void l(void) { int (*const *p)() = (int (*const[1])()){0}; (void)p; }\n\
               int main(void) { return 0; }\n";
    let lines = |selectors: &[&str]| -> Vec<u32> {
        super::compile_str_bare_with_diags(src, selectors)
            .warnings
            .iter()
            .filter(|w| w.code == crate::badc_codegen::diag::Code::STRICT_PROTOTYPES)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect()
    };
    assert_eq!(lines(&["all", "extra"]), Vec::<u32>::new());
    assert_eq!(
        lines(&["strict-prototypes"]),
        [1, 4, 5, 6, 7, 8, 9, 10, 10, 10, 12, 12]
    );
}

/// `-Wmissing-prototypes` / `-Wmissing-declarations`: an external
/// definition, neither `inline` nor `main`, with no earlier file-scope
/// declaration having a prototype / at all. A block-scope declaration does
/// not count. The lines are gcc 16.2.1's for the same units, and the
/// declaration forms of the second unit each count.
#[test]
fn missing_prototypes_and_declarations_report_where_gcc_does() {
    use crate::badc_codegen::diag::Code;
    let lines = |src: &str, code: Code| -> Vec<u32> {
        let selectors = ["missing-prototypes", "missing-declarations"];
        super::compile_str_bare_with_diags(src, &selectors)
            .warnings
            .iter()
            .filter(|w| w.code == code)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect()
    };
    let src = "int a(void) { return 0; }\n\
               static int b(void) { return 0; }\n\
               inline int c(void) { return 0; }\n\
               extern inline int d(void) { return 0; }\n\
               static inline int e(void) { return 0; }\n\
               int main(void) { return 0; }\n\
               int f();\n\
               int f(void) { return 0; }\n\
               int g(void);\n\
               int g(void) { return 0; }\n\
               void h(void) { extern int i(void); }\n\
               int i(void) { return 0; }\n\
               int j(x) int x; { return x; }\n\
               __attribute__((weak)) int k(void) { return 0; }\n\
               int l(void);\n\
               static int l2(void);\n\
               int m() { return 0; }\n";
    assert_eq!(
        lines(src, Code::MISSING_PROTOTYPES),
        [1, 8, 11, 12, 13, 14, 17]
    );
    assert_eq!(
        lines(src, Code::MISSING_DECLARATIONS),
        [1, 11, 12, 13, 14, 17]
    );
    let declared = "typedef int fn_t(void);\n\
                    fn_t foo1;\n\
                    int foo1(void) { return 0; }\n\
                    int x, foo2(void);\n\
                    int foo2(void) { return 0; }\n\
                    int (foo5)(void);\n\
                    int (foo5)(void) { return 0; }\n\
                    int foo6(void) __asm__(\"foo6_alias\");\n\
                    int foo6(void) { return 0; }\n\
                    int (*foo10(void))(void);\n\
                    int (*foo10(void))(void) { return 0; }\n\
                    __typeof__(foo1) foo11;\n\
                    int foo11(void) { return 0; }\n\
                    int main(void) { return 0; }\n";
    assert_eq!(lines(declared, Code::MISSING_PROTOTYPES), Vec::<u32>::new());
    assert_eq!(
        lines(declared, Code::MISSING_DECLARATIONS),
        Vec::<u32>::new()
    );
}

/// `-Wcast-function-type` (in `-Wextra`): a cast between pointers to
/// functions whose returns or common leading parameters differ other than
/// as pointers, as integers of one precision, or in qualifiers;
/// `void (*)(void)`, a variadic tail and a list without a prototype match.
/// The lines are gcc 16.2.1's for the same unit on x86-64 and AArch64
/// Linux; under LLP64 `long` has `int`'s precision, so 26 and 41 match.
#[test]
fn cast_function_type_reports_where_gcc_does() {
    use crate::badc_codegen::Target;
    let src = "typedef void (*v_v)(void);\n\
               typedef int (*i_i)(int);\n\
               typedef long (*l_l)(long);\n\
               typedef int (*i_ii)(int, int);\n\
               typedef int (*i_iv)(int, ...);\n\
               typedef int (*i_u)();\n\
               typedef void (*v_c)(char);\n\
               typedef void (*v_uc)(unsigned char);\n\
               typedef void (*v_s)(short);\n\
               typedef void (*v_us)(unsigned short);\n\
               typedef void (*v_u)(unsigned);\n\
               typedef void (*v_i)(int);\n\
               typedef void (*v_p)(void *);\n\
               typedef void (*v_cp)(const char *);\n\
               typedef double (*d_d)(double);\n\
               typedef float (*f_f)(float);\n\
               typedef void (*v_ll)(long long);\n\
               typedef int (*i_ci)(const int);\n\
               struct S { int a; };\n\
               typedef void (*v_st)(struct S);\n\
               typedef void (*v_st2)(struct S *);\n\
               int fi(int x) { return x; }\n\
               void use(void) {\n\
               (void)(v_v)fi;          /* 24 */\n\
               (void)(i_i)(v_v)0;      /* 25 */\n\
               (void)(l_l)fi;          /* 26 */\n\
               (void)(i_ii)fi;         /* 27 */\n\
               (void)(i_iv)fi;         /* 28 */\n\
               (void)(i_u)fi;          /* 29 */\n\
               (void)(v_c)(v_uc)0;     /* 30 */\n\
               (void)(v_s)(v_us)0;     /* 31 */\n\
               (void)(v_u)(v_i)0;      /* 32 */\n\
               (void)(v_p)(v_cp)0;     /* 33 */\n\
               (void)(d_d)(f_f)0;      /* 34 */\n\
               (void)(v_ll)(v_i)0;     /* 35 */\n\
               (void)(i_ci)fi;         /* 36 */\n\
               (void)(v_st)(v_st2)0;   /* 37 */\n\
               (void)(v_i)fi;          /* 38 */\n\
               (void)(i_i)(void *)fi;  /* 39 */\n\
               (void)(int (*)(int, char))(int (*)(int, ...))0; /* 40 */\n\
               (void)(long (*)(int))(int (*)(int))0; /* 41 */\n\
               (void)(_Bool (*)(int))(char (*)(int))0; /* 42 */\n\
               (void)(int (*)(int))(unsigned (*)(int))0; /* 43 */\n\
               }\n\
               int main(void){return 0;}\n";
    let lines = |target: Target, selectors: &[&str]| -> Vec<u32> {
        let opts = crate::CompileOptions::default().with_diag(super::diag_config(selectors));
        Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .expect("compile")
            .warnings
            .iter()
            .filter(|w| w.code == crate::badc_codegen::diag::Code::CAST_FUNCTION_TYPE)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect()
    };
    let lp64 = [26, 27, 34, 35, 37, 38, 41, 42];
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        assert_eq!(lines(target, &["cast-function-type"]), lp64, "{target:?}");
        assert_eq!(lines(target, &["extra"]), lp64, "{target:?}");
        assert_eq!(lines(target, &["all"]), Vec::<u32>::new(), "{target:?}");
    }
    let llp64 = lines(Target::WindowsX64, &["cast-function-type"]);
    assert_eq!(llp64, [27, 34, 35, 37, 38, 42]);
}

/// GNU `designated_init` on a struct type: each initializer element with
/// no designator for one of its members reports, braced or brace-elided,
/// in a static, an automatic and a compound-literal initializer. The lines
/// warned are gcc 16.2.1's for the same unit; it counts some elements on
/// lines 16 and 17 differently but warns on the same lines.
#[test]
fn designated_init_reports_a_positional_member() {
    let src = "struct s { int a, b; } __attribute__((designated_init));\n\
               struct s x1 = { 1, 2 };\n\
               struct s x2 = { .a = 1, 2 };\n\
               struct s x3 = { 0 };\n\
               struct s x4 = { };\n\
               struct s x5 = { .a = 1, .b = 2 };\n\
               struct t { struct s in; int c; };\n\
               struct t y1 = { { 1, 2 }, 3 };\n\
               struct s arr[2] = { { 1, 2 }, [1] = { 3 } };\n\
               void f(void) { struct s l = { 5 }; struct s m = (struct s){ 6 }; (void)l; (void)m; }\n\
               struct u { int a; };\n\
               typedef struct __attribute__((designated_init)) { int q; } V;\n\
               V v1 = { 1 };\n\
               struct w { int z; } __attribute__((designated_init)) ww = { 4 };\n\
               struct t y2 = { 1, 2, 3 };\n\
               struct t y3 = { .in.a = 1, 2, 3 };\n\
               struct s arr2[2] = { 1, 2, 3, 4 };\n\
               struct t y4 = { .in = { .a = 1 }, 3 };\n\
               #if __has_attribute(designated_init)\n\
               int main(void) { return 0; }\n\
               #endif\n";
    let mut lines: Vec<u32> = super::compile_str_bare(src)
        .warnings
        .iter()
        .filter(|w| w.code == crate::badc_codegen::diag::Code::DESIGNATED_INIT)
        .filter_map(|w| w.loc.as_ref().map(|l| l.line))
        .collect();
    lines.dedup();
    assert_eq!(lines, [2, 3, 4, 8, 9, 10, 13, 14, 15, 16, 17]);
    expect_compile_error(
        "union __attribute__((designated_init)) u { int i; float f; };\nint main(void) { return 0; }\n",
        "`designated_init` applies to a struct type only",
    );
}

/// `longjmp` does not return on any target, whether the header binds it to
/// the C library or lowers it as an intrinsic (C99 7.13.2.1p4).
#[cfg(feature = "headers")]
#[test]
fn longjmp_ends_control_flow_on_every_target() {
    let src = "#include <setjmp.h>\njmp_buf jb;\n\
               int f(int x) { switch (x) { case 0: longjmp(jb, 1); case 1: return 2; } return 0; }\n\
               int h(int x) { if (x) return 1; longjmp(jb, 2); }\n\
               int main(void) { return 0; }\n";
    for target in [
        crate::Target::LinuxX64,
        crate::Target::LinuxAarch64,
        crate::Target::MacOSAarch64,
        crate::Target::WindowsX64,
        crate::Target::WindowsAarch64,
    ] {
        let options = crate::CompileOptions::default().with_diag(super::diag_config(&[
            "implicit-fallthrough=5",
            "return-type",
        ]));
        let prog = Compiler::with_options(src.to_string(), target, options)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"));
        assert!(prog.warnings.is_empty(), "{target:?}: {:?}", prog.warnings);
    }
}

/// `-Wimplicit-fallthrough=5`: a statement completing into the label
/// after it, unless a `fallthrough` attribute statement ends it. The lines
/// are gcc 16.2.1's for the same units: an endless loop does not complete,
/// whatever `break` it holds, a `do` loop completes when its body does, a
/// nested switch when it breaks or its last statement completes, and a
/// label landing on `break`, `goto`, a bare `return` or the switch's end is
/// passed over.
#[cfg(feature = "headers")]
#[test]
fn implicit_fallthrough_reports_where_gcc_does() {
    let units = [
        (
            "void g(void);\n\
               __attribute__((noreturn)) void die(void);\n\
               int f(int x, int y) {\n\
               switch (x) {\n\
               case 0:\n\
               g();\n\
               case 1:\n\
               g();\n\
               break;\n\
               case 2:\n\
               g();\n\
               __attribute__((fallthrough));\n\
               case 3:\n\
               case 4:\n\
               if (y) return 1;\n\
               case 5:\n\
               if (y) return 1; else return 2;\n\
               case 6:\n\
               if (y) { g(); break; } else { return 2; }\n\
               case 7:\n\
               while (1) { if (y) return 3; }\n\
               case 8:\n\
               while (1) { if (y) break; }\n\
               case 9:\n\
               for (;;) { g(); }\n\
               case 10:\n\
               do { return 4; } while (0);\n\
               case 11:\n\
               do { if (y) continue; return 5; } while (0);\n\
               case 12:\n\
               die();\n\
               case 13:\n\
               __builtin_unreachable();\n\
               case 14:\n\
               { g(); }\n\
               case 15:\n\
               { g(); return 7; }\n\
               case 16:\n\
               switch (y) { case 1: return 1; default: return 2; }\n\
               case 17:\n\
               switch (y) { case 1: return 1; }\n\
               case 18:\n\
               goto out;\n\
               case 19:\n\
               ;\n\
               case 20:\n\
               g();\n\
               lab:\n\
               case 21:\n\
               return 9;\n\
               default:\n\
               g();\n\
               }\n\
               out:\n\
               return 0;\n\
               }\n",
            &[6, 15, 35, 47][..],
        ),
        (
            "#include <stdlib.h>\n\
               #include <setjmp.h>\n\
               void g(void);\n\
               jmp_buf jb;\n\
               int f(int x, int y) {\n\
               switch (x) {\n\
               case 0:\n\
               exit(1);\n\
               case 1:\n\
               abort();\n\
               case 2:\n\
               longjmp(jb, 1);\n\
               case 3:\n\
               do { g(); __builtin_unreachable(); } while (0);\n\
               case 4:\n\
               if (y) { g(); __attribute__((fallthrough)); } else { return 1; }\n\
               case 5:\n\
               { int z = 1; (void)z; }\n\
               case 6:\n\
               while (1) { switch (y) { case 0: break; } }\n\
               case 7:\n\
               for (int i = 0; ; i++) { if (i > y) return i; }\n\
               case 8:\n\
               do { g(); } while (y);\n\
               case 9:\n\
               __builtin_trap();\n\
               case 10:\n\
               if (y) return 1; else if (x) return 2; else return 3;\n\
               case 11:\n\
               g(); { case 12: g(); }\n\
               case 13:\n\
               return 0;\n\
               }\n\
               return -1;\n\
               }\n",
            &[18, 24, 30, 30],
        ),
        (
            "void g(void);\n\
               int f(int x, int y, int n) {\n\
               int i;\n\
               switch (x) {\n\
               case 0:\n\
               while (y) { g(); }\n\
               case 1:\n\
               for (i = 0; i < n; i++) g();\n\
               case 2:\n\
               while (1) { if (y) break; g(); }\n\
               case 3:\n\
               for (;;) { if (y) break; }\n\
               case 4:\n\
               do { g(); } while (0);\n\
               case 5:\n\
               do { if (y) break; g(); } while (1);\n\
               case 6:\n\
               switch (y) { case 1: g(); }\n\
               case 7:\n\
               switch (y) { case 1: return 1; default: g(); }\n\
               case 8:\n\
               g();\n\
               case 9:\n\
               break;\n\
               case 10:\n\
               g();\n\
               case 11:\n\
               return 3;\n\
               case 12:\n\
               g();\n\
               case 13:\n\
               goto out;\n\
               case 14:\n\
               if (y) g();\n\
               case 15:\n\
               g();\n\
               default:\n\
               g();\n\
               case 16:\n\
               { g(); }\n\
               case 17:\n\
               g();\n\
               }\n\
               out:\n\
               return 0;\n\
               }\n",
            &[6, 8, 14, 18, 20, 26, 34, 36, 38, 40],
        ),
        // The C23 spellings annotate as the GNU one does, and an attribute
        // before an `if` or loop body leaves the statement it precedes.
        (
            "void g(void);\n\
               int f(int x, int y) {\n\
               switch (x) {\n\
               case 0:\n\
               g();\n\
               [[fallthrough]];\n\
               case 1:\n\
               g();\n\
               [[gnu::fallthrough]];\n\
               case 2:\n\
               g();\n\
               __attribute__((fallthrough));\n\
               case 3:\n\
               if (y) [[]] g();\n\
               case 4:\n\
               g();\n\
               while (y) [[]] y--;\n\
               case 5:\n\
               return 1;\n\
               }\n\
               return 0;\n\
               }\n",
            &[14, 17],
        ),
        // A nested switch completes only through a `break` control reaches
        // or a value no label matches: the unreachable `break` after an
        // `if` whose arms both return does not end it, and a switch with
        // no `default` does (line 16 alone reports).
        (
            "int g(int);\n\
               int f(int a, int b) {\n\
               switch (a) {\n\
               case 1: {\n\
               switch (b) {\n\
               case 1:\n\
               if (g(b)) { return 1; } else { return 2; }\n\
               break;\n\
               default:\n\
               return 3;\n\
               }\n\
               }\n\
               case 2:\n\
               return 4;\n\
               case 3:\n\
               switch (b) { case 1: return 1; }\n\
               case 4:\n\
               return 5;\n\
               case 5:\n\
               switch (b) { case 1: return 1; default: return 2; }\n\
               case 6:\n\
               return 6;\n\
               }\n\
               return 0;\n\
               }\n",
            &[16],
        ),
        // What precedes a switch body's first label is never reached, so it
        // falls into nothing; none of these reports.
        (
            "void g(void);\n\
               int a(int x) { switch (x) { int c; case 1: c = 2; return c; default: return 0; } }\n\
               int b(int x) { switch (x) { static const char s[] = \"x\"; default: return s[0]; } }\n\
               int d(int x) { switch (x) { g(); case 1: return 1; } return 0; }\n\
               int e(int x) { switch (x) { int c = 3; case 1: return c; } return 0; }\n",
            &[],
        ),
        // A `return` that leaves `cleanup` scopes runs their calls and
        // leaves; none of these reports.
        (
            "void unlock(int *p);\n\
               int g(int);\n\
               int f(int x) {\n\
               int m __attribute__((cleanup(unlock))) = 0;\n\
               switch (x) {\n\
               case 0:\n\
               if (g(x)) return 1;\n\
               return 3;\n\
               case 1:\n\
               return 2;\n\
               default:\n\
               break;\n\
               }\n\
               return 0;\n\
               }\n\
               int h(int x) {\n\
               switch (x) {\n\
               case 0: { int m __attribute__((cleanup(unlock))) = 0; return g(m); }\n\
               case 1: { int m __attribute__((cleanup(unlock))) = 0; (void)m; return 5; }\n\
               case 2:\n\
               return 2;\n\
               }\n\
               return 0;\n\
               }\n",
            &[],
        ),
    ];
    for (src, want) in units {
        let lines = |selectors: &[&str]| -> Vec<u32> {
            let src = format!("{src}int main(void) {{ return 0; }}\n");
            super::compile_str_bare_with_diags(&src, selectors)
                .warnings
                .iter()
                .filter(|w| w.code == crate::badc_codegen::diag::Code::IMPLICIT_FALLTHROUGH)
                .filter_map(|w| w.loc.as_ref().map(|l| l.line))
                .collect()
        };
        assert_eq!(lines(&["implicit-fallthrough=5"]), want);
        assert_eq!(lines(&["all", "extra"]), Vec::<u32>::new());
    }
}

/// `-Wvla-larger-than=N` reports a variable-length array whose size the
/// size expression does not bound by N bytes, under optimization; gcc 16
/// -O2 reports the same declarations (measured). A signed size may be
/// negative, so it bounds nothing.
#[test]
fn vla_larger_than_reports_the_arrays_gcc_does() {
    let src = "void use(char *, ...);\n\
               void a(int n) { char v[n]; use(v); }\n\
               void b(unsigned char n) { char v[n]; use(v); }\n\
               void d(int n) { int v[n][4]; use((char *)v); }\n\
               void e(unsigned n) { char v[n % 8]; use(v); }\n\
               void g(int n) { use(0, sizeof(char[n])); }\n\
               void sc(signed char n) { char v[n]; use(v); }\n\
               void sh(unsigned short n) { char v[n]; use(v); }\n\
               void un(unsigned n) { char v[n]; use(v); }\n\
               void an(unsigned n) { char v[n & 15]; use(v); }\n\
               void tr(unsigned n) { char v[n > 4 ? 4 : n]; use(v); }\n\
               void pl(unsigned char n) { char v[n + 1]; use(v); }\n\
               void mu(unsigned char n) { int v[n]; use((char *)v); }\n\
               void bo(_Bool n) { char v[n]; use(v); }\n\
               int main(void) { return 0; }\n";
    let lines = |bound: Option<u64>, optimize: bool| -> Vec<u32> {
        let options = crate::CompileOptions::default()
            .with_optimize(optimize)
            .with_vla_larger_than(bound)
            .with_diag(super::diag_config(&["vla-larger-than"]));
        Compiler::with_options(src.to_string(), crate::Target::LinuxX64, options)
            .compile()
            .expect("compile")
            .warnings
            .iter()
            .filter(|w| w.code == crate::badc_codegen::diag::Code::VLA_LARGER_THAN)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect()
    };
    for (bound, want) in [
        (1, &[2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13][..]),
        (100, &[2, 3, 4, 7, 8, 9, 12, 13]),
        (255, &[2, 4, 7, 8, 9, 12, 13]),
        (300, &[2, 4, 7, 8, 9, 13]),
        (70000, &[2, 4, 7, 9]),
        (1 << 40, &[2, 4, 7]),
    ] {
        assert_eq!(lines(Some(bound), true), want, "-Wvla-larger-than={bound}");
    }
    assert!(lines(Some(1), false).is_empty() && lines(None, true).is_empty());
}

/// The expressions of the associations `_Generic` does not select are
/// unevaluated (C11 6.5.1.1p3) but checked: gcc 16.2.1 reports the same
/// lines (-Wint-conversion, -Wenum-conversion), at file scope and in a
/// function, whichever association is selected. None of them runs.
#[test]
fn unselected_generic_associations_are_checked_not_evaluated() {
    let src = "enum A { A0, A1 };\n\
               enum B { B0, B1 };\n\
               int *gp; static int calls;\n\
               int gi = _Generic(0, int: 1, long: (gp = 5));\n\
               static int side(void) { return ++calls; }\n\
               int f(int *p, int i, enum A a, enum B b) {\n\
                 i = _Generic(0, int: 0, long: (p = 5));\n\
                 b = _Generic(0, int: 0, long: (b = a));\n\
                 i += _Generic(0, default: (p = 6), int: 3);\n\
                 i += _Generic(0, long: \"str\", default: i, char: (p = 7));\n\
                 i += _Generic(0, long: ({ int t = side(); t; }), default: 4);\n\
                 return i + (int)b; }\n\
               int main(void) { int x; return f(&x, 1, A1, B0) == 10 && calls == 0 && gi == 1 ? 0 : 1; }\n";
    let options = crate::CompileOptions::default()
        .with_diag(super::diag_config(&["int-conversion", "enum-conversion"]));
    let program = Compiler::with_options(src.to_string(), crate::Target::LinuxX64, options)
        .compile()
        .expect("compile");
    let lines: Vec<u32> = program
        .warnings
        .iter()
        .filter_map(|w| w.loc.as_ref().map(|l| l.line))
        .collect();
    assert_eq!(lines, [4, 7, 8, 9, 10]);
    assert_eq!(crate::badc_backend::Vm::new(program).run().unwrap(), 0);
}

/// A diagnostic in an initializer of static storage duration is reported
/// once, though the initializer may be parsed twice (as an address
/// constant first, then as arithmetic): the checkpoint the first parse is
/// undone to also drops what it reported.
#[test]
fn a_static_initializers_diagnostic_is_reported_once() {
    let src = "int *gp;\n\
               int gi = sizeof(gp = 5);\n\
               void f(void) { static int s = sizeof(gp = 5); (void)s; }\n\
               int *ga = &gi + sizeof(gp = 5);\n\
               struct S { int a, b; } gs = { sizeof(gp = 5), 2 };\n\
               int garr[] = { 1, sizeof(gp = 5) };\n\
               static unsigned char uc = (unsigned char){ 300 };\n\
               int main(void) { return 0; }\n";
    let options = crate::CompileOptions::default().with_diag(super::diag_config(&[
        "int-conversion",
        "constant-conversion",
    ]));
    let program = Compiler::with_options(src.to_string(), crate::Target::LinuxX64, options)
        .compile()
        .expect("compile");
    let lines = |code| -> Vec<u32> {
        program
            .warnings
            .iter()
            .filter(|w| w.code == code)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect()
    };
    assert_eq!(
        lines(crate::badc_codegen::diag::Code::INT_CONVERSION),
        [2, 3, 4, 5, 6]
    );
    // The arithmetic parse reports the compound literal's conversion as the
    // undone one did.
    assert_eq!(
        lines(crate::badc_codegen::diag::Code::CONSTANT_CONVERSION),
        [7]
    );
}

/// An object declared through a variably modified typedef is bounded by
/// the typedef's size expression, so `-Wvla-larger-than=` reports it where
/// it reports the array that expression declares directly. (gcc 16 -O2
/// reports either form or neither depending on how the array's address
/// is passed on, so its lines are not the reference here.)
#[test]
fn vla_larger_than_reads_a_typedef_bound() {
    let src = "void use(char *);\n\
               void b(unsigned char n) { char v[n]; use(v); }\n\
               void tb(unsigned char n) { typedef char U[n]; U v; use(v); }\n\
               void mu(unsigned char n) { int v[n]; use((char *)v); }\n\
               void tm(unsigned char n) { typedef int U[n]; U v; use((char *)v); }\n\
               int main(void) { return 0; }\n";
    let lines = |bound: u64| -> Vec<u32> {
        let options = crate::CompileOptions::default()
            .with_optimize(true)
            .with_vla_larger_than(Some(bound))
            .with_diag(super::diag_config(&["vla-larger-than"]));
        Compiler::with_options(src.to_string(), crate::Target::LinuxX64, options)
            .compile()
            .expect("compile")
            .warnings
            .iter()
            .filter(|w| w.code == crate::badc_codegen::diag::Code::VLA_LARGER_THAN)
            .filter_map(|w| w.loc.as_ref().map(|l| l.line))
            .collect()
    };
    for (bound, want) in [(100, &[2, 3, 4, 5][..]), (255, &[4, 5]), (1020, &[])] {
        assert_eq!(lines(bound), want, "-Wvla-larger-than={bound}");
    }
}

#[test]
fn untagged_parameters_without_an_alias_name_the_definition() {
    for kind in ["struct", "union"] {
        let src =
            format!("\nvoid f({kind} {{ int a; }} *); void f(int *); int main(void) {{return 0;}}");
        let err = compile_for_target(&src, crate::Target::LinuxX64).unwrap_err();
        assert!(
            err.contains(&format!("{kind} (unnamed at <source>:2:8)*")),
            "{err}"
        );
    }
}

#[test]
fn diagnostic_names_of_untagged_types_use_the_first_direct_typedef() {
    let src = "typedef enum { A0, A1 } *APtr, a_t;\n\
               typedef a_t alias_t; enum { B0, B1 };\n\
               void f(a_t); void g(void) { f(B1); }\n\
               int main(void) { typedef enum { L0 } local_t; local_t l = A1; return l; }";
    let p = super::compile_str_bare_with_diags(src, &["enum-conversion"]);
    let warnings: Vec<_> = p.warnings.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(
        warnings,
        [
            "implicit conversion from `enum <anonymous>` to `a_t`",
            "implicit conversion from `a_t` to `local_t`",
        ]
    );
    for kind in ["struct", "union"] {
        let src = format!(
            "typedef {kind} {{ int a; }} *Ptr, T; void f(T *); void f(int *); int main(void) {{return 0;}}"
        );
        let err = compile_for_target(&src, crate::Target::LinuxX64).unwrap_err();
        assert!(err.contains("T*") && !err.contains("__anon_"), "{err}");
    }
}

/// `-Wenum-conversion` (in `-Wextra`): an assignment, initializer,
/// prototyped argument or return converting a value of one enumerated type
/// to another, the type compared being the original one: an enumeration
/// constant's enumeration (C99 6.7.2.2p3 types the constant `int`), a
/// bit-field's declared type, two conditional arms' common enumeration.
/// A bit-field narrower than its type has an integer type of its own as
/// the target of a conversion or the value of a store, and an initializer
/// of a type compatible with the object's, as the promoted `i ? a : a`
/// is, initializes it as it is. The lines are gcc 16.2.1's for the same
/// unit on x86-64 and AArch64 Linux; it reports 22 and 23 twice.
#[test]
fn enum_conversion_reports_where_gcc_does() {
    use crate::badc_codegen::Target;
    let src = "enum A { A0, A1 };\n\
               enum B { B0, B1 };\n\
               typedef enum B tb;\n\
               typedef tb tb2;\n\
               typedef enum A ta;\n\
               enum { K0, K1 };\n\
               enum __attribute__((packed)) P { P0, P1 };\n\
               void takeb(enum B);\n\
               void takevar(enum B, ...);\n\
               void kd(b) enum B b; { (void)b; }\n\
               struct s { enum B f; };\n\
               struct bf { enum B f : 2; enum A g : 3; enum B h : 32; enum A k : 32; };\n\
               struct pk { enum P f : 8; enum P g : 4; };\n\
               enum A ra(void);\n\
               enum A (*fpa)(void);\n\
               enum B gb = A1;\n\
               enum B gc = (enum A)0;\n\
               enum B gd = 0 ? A1 : B1;\n\
               enum B ge = 1 ? (enum A)0 : A1;\n\
               enum B gf = +A1;\n\
               enum B gg = 1 ? A1 : A1;\n\
               struct bf gs = { A1, A0, A1, B1 };\n\
               enum B ga[] = { A1, [2] = A0 };\n\
               enum B rb(enum A a) { return a; }\n\
               enum B rc(void) { return A1; }\n\
               void f(enum A a, enum B b, int i, enum A *p, struct bf *pbf, struct s *ps, ta t, struct pk *pp) {\n\
               enum B c = a;\n\
               tb2 d = A1;\n\
               enum B e = i ? a : a;\n\
               enum B g = i ? A1 : A1;\n\
               enum B h = i ? (enum A)0 : A1;\n\
               struct s x = { a };\n\
               enum B l = { a };\n\
               static enum B sb = (A1);\n\
               b = a;\n\
               b = A0;\n\
               b = (a);\n\
               b = *p;\n\
               b = p[0];\n\
               b = ra();\n\
               b = fpa();\n\
               b = pbf->g;\n\
               pbf->f = a;\n\
               pbf->h = a;\n\
               b = i ? a : A1;\n\
               b = i ? A1 : K1;\n\
               b = a ?: a;\n\
               b = (i, A1);\n\
               b = a++;\n\
               b = (a = A0);\n\
               b = ({ a; });\n\
               b = ({ A1; });\n\
               b = _Generic(0, int: a);\n\
               b = __builtin_choose_expr(1, a, b);\n\
               b = t;\n\
               b = (ta)i;\n\
               b = (enum B)a;\n\
               b = i;\n\
               i = a;\n\
               b = +a;\n\
               b += a;\n\
               b = -a;\n\
               b = K1;\n\
               takeb(a);\n\
               takeb(A1);\n\
               takevar(B0, a);\n\
               kd(a);\n\
               (void)sizeof(b = a);\n\
               i = 0 ? (b = a) : 0;\n\
               ps->f = a;\n\
               pp->f = a;\n\
               pp->g = a;\n\
               enum P q = a;\n\
               {\n\
               enum Z { A1 = 5 };\n\
               a = A1;\n\
               }\n\
               a = A1;\n\
               b = pbf->k++;\n\
               b = (pbf->k = A0);\n\
               b = (pbf->g = A0);\n\
               b = pbf->g++;\n\
               enum B m = 1 ? pbf->g : pbf->g;\n\
               (void)c; (void)d; (void)e; (void)g; (void)h; (void)x; (void)l; (void)sb; (void)q; (void)m;\n\
               }\n\
               int main(void) { return 0; }\n";
    let rows = |target: Target, selectors: &[&str]| -> Vec<(u32, String)> {
        let opts = crate::CompileOptions::default().with_diag(super::diag_config(selectors));
        Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{target:?}: {e}"))
            .warnings
            .iter()
            .filter(|w| w.code == crate::badc_codegen::diag::Code::ENUM_CONVERSION)
            .filter_map(|w| w.loc.as_ref().map(|l| (l.line, w.text.clone())))
            .collect()
    };
    let gcc = [
        16, 17, 21, 22, 22, 23, 23, 24, 25, 27, 28, 30, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42,
        44, 45, 48, 49, 50, 51, 53, 54, 55, 56, 63, 64, 65, 68, 69, 70, 71, 73, 76, 79, 80, 83,
    ];
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let found = rows(target, &["enum-conversion"]);
        let lines: Vec<u32> = found.iter().map(|r| r.0).collect();
        assert_eq!(lines, gcc, "{target:?}");
        assert_eq!(rows(target, &["extra"]).len(), gcc.len(), "{target:?}");
        assert!(rows(target, &["all"]).is_empty(), "{target:?}");
        let text = |line: u32| found.iter().find(|r| r.0 == line).map(|r| r.1.as_str());
        assert_eq!(
            text(16),
            Some("implicit conversion from `enum A` to `enum B`")
        );
        assert_eq!(
            text(63),
            Some("implicit conversion from `enum <anonymous>` to `enum B`")
        );
        assert_eq!(
            text(76),
            Some("implicit conversion from `enum Z` to `enum A`")
        );
    }
}

/// C23 6.7.7.4p13: from C23 on an empty parameter list declares no
/// parameters, as `(void)` does, and an identifier list is no parameter
/// list, C23 having removed K&R definitions; C17 keeps both meanings.
#[test]
fn c23_empty_parameter_list_declares_no_parameters() {
    use crate::{CStd, CompileOptions, Target};
    let compile = |std: u32, src: &str| {
        let opts = CompileOptions::default()
            .with_std(CStd(Some(std)))
            .with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::host(), opts).compile()
    };
    let call = "int f();\nint g(void) { return f(1); }\nint f(void) { return 0; }\n";
    assert!(compile(201710, call).is_ok());
    let err = compile(202311, call)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("too many arguments to `f`"), "{err}");
    let knr = "int h(a) int a; { return a; }\n";
    assert!(compile(201710, knr).is_ok());
    let err = compile(202311, knr)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    assert!(err.contains("identifier list"), "{err}");
    assert!(
        compile(
            202311,
            "int k() { return 1; }\nint m(void) { return k(); }\n"
        )
        .is_ok()
    );
}

/// Before C99 a call to an undeclared function declares it as
/// `extern int f();` (C90 6.3.2.2) and a declaration without a type
/// specifier takes `int` (C90 6.5.2); `-Wall` reports both. C99 removed
/// both rules, and a later declaration conflicting with the implicit one
/// is an error in every edition.
#[test]
fn pre_c99_editions_declare_implicitly_and_take_implicit_int() {
    use crate::{CStd, CompileOptions, Target, diag};
    let compile = |std: Option<u32>, wall: bool, src: &str| {
        let mut config = diag::Config::new();
        if wall {
            config.enable_group(diag::Groups::ALL);
        }
        let opts = CompileOptions::default()
            .with_std(CStd(std))
            .with_diag(config)
            .with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::host(), opts).compile()
    };
    let err = |r: Result<crate::Program, crate::C5Error>| {
        r.err().map(|e| e.to_string()).unwrap_or_default()
    };
    let warnings =
        |r: &crate::Program| -> Vec<String> { r.warnings.iter().map(|w| w.to_string()).collect() };
    let call = "int g(void) { return h(1); }\nint h(int x) { return x; }\n";
    let implicit_int = "f(void) { return 0; }\n";
    for std in [None, Some(199409)] {
        let quiet = compile(std, false, call).expect("C90 call");
        assert!(warnings(&quiet).is_empty(), "{:?}", warnings(&quiet));
        let wall = compile(std, true, call).expect("C90 call under -Wall");
        assert!(
            warnings(&wall)
                .iter()
                .any(|w| w.contains("implicit declaration of function `h`")),
            "{:?}",
            warnings(&wall)
        );
        assert!(compile(std, false, implicit_int).is_ok());
        let wall = compile(std, true, implicit_int).expect("C90 implicit int under -Wall");
        assert!(
            warnings(&wall)
                .iter()
                .any(|w| w.contains("defaults to `int`")),
            "{:?}",
            warnings(&wall)
        );
        let conflict = "int g(void) { return (int)h(1); }\ndouble h(int x) { return x; }\n";
        assert!(err(compile(std, false, conflict)).contains("conflicting types for `h`"));
    }
    for std in [199901, 201710] {
        assert!(err(compile(Some(std), false, call)).contains("unknown function `h`"));
        assert!(err(compile(Some(std), false, implicit_int)).contains("defaults to `int`"));
    }
}

/// C11 6.7.2.4p3 and 6.7.3p3: `_Atomic` names no array, function, atomic or
/// qualified type, through a type name or a typedef; an atomic pointer to a
/// function is an atomic type.
#[test]
fn atomic_names_no_array_function_atomic_or_qualified_type() {
    use crate::{CompileOptions, Target};
    let compile = |src: &str| {
        let opts = CompileOptions::default().with_no_entry_point(true);
        Compiler::with_options(src.to_string(), Target::host(), opts).compile()
    };
    let refused = [
        (
            "_Atomic(int[3]) a;\n",
            "`_Atomic(type-name)` names an array type",
        ),
        (
            "_Atomic(int (void)) *p;\n",
            "`_Atomic(type-name)` names a function type",
        ),
        (
            "typedef int F(void);\n_Atomic(F) *p;\n",
            "`_Atomic(type-name)` names a function type",
        ),
        (
            "_Atomic(const int) a;\n",
            "`_Atomic(type-name)` names a qualified type",
        ),
        (
            "int g;\n_Atomic(int *const) p = &g;\n",
            "`_Atomic(type-name)` names a qualified type",
        ),
        (
            "_Atomic(_Atomic int) a;\n",
            "`_Atomic(type-name)` names an atomic type",
        ),
        (
            "typedef int F(void);\n_Atomic F *p;\n",
            "`_Atomic` qualifies a function type",
        ),
        (
            "typedef int F(void);\nF _Atomic *p;\n",
            "`_Atomic` qualifies a function type",
        ),
        (
            "typedef int A[3];\n_Atomic A x;\n",
            "`_Atomic` qualifies an array type",
        ),
    ];
    for (src, want) in refused {
        let err = compile(src)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(err.contains(want), "{src}: {err}");
    }
    let accepted = "_Atomic(int (*)(void)) p;\ntypedef int F(void);\n_Atomic(F *) q;\n\
                    _Atomic(int *) r;\nint s(void) { return q == p; }\n";
    assert!(compile(accepted).is_ok(), "{:?}", compile(accepted).err());
}

/// A weak name has external linkage: a `static` function or object and a
/// block-scope `static` are refused, while an `extern`, a plain and an
/// `inline` declaration take the attribute.
#[test]
fn a_weak_declaration_must_be_public() {
    let refused = [
        ("static int w __attribute__((weak));\n", "`w`"),
        ("static void f(void) __attribute__((weak));\n", "`f`"),
        ("__attribute__((weak)) static void g(void) {}\n", "`g`"),
        (
            "void k(void) { static int s __attribute__((weak)); (void)s; }\n",
            "`s`",
        ),
    ];
    for (decl, name) in refused {
        let src = format!("{decl}int main(void) {{ return 0; }}\n");
        expect_compile_error(&src, &format!("weak declaration of {name} must be public"));
    }
    let accepted = "void f(void) __attribute__((weak));\n\
                    extern int e __attribute__((weak));\n\
                    inline int h(void) __attribute__((weak));\n\
                    inline int h(void) { return 1; }\n\
                    int w __attribute__((weak)) = 3;\n\
                    void k(void) { extern int b __attribute__((weak)); }\n\
                    int main(void) { return 0; }\n";
    Compiler::new(accepted.into())
        .compile()
        .expect("public weak declarations");
}

/// C17 7.23p2: `<stdnoreturn.h>` defines the macro `noreturn`; without it,
/// `noreturn` is an ordinary identifier (6.4.2.1). `_Noreturn` is the
/// keyword (6.4.1), and the GNU and C23 attributes take either spelling.
#[cfg(feature = "headers")]
#[test]
fn noreturn_is_an_identifier_without_stdnoreturn_h() {
    let as_ident = "struct flags { unsigned noreturn : 1; };\n\
                    int f(int noreturn) {\n\
                        struct flags s = { .noreturn = (unsigned)noreturn };\n\
                        return (int)s.noreturn;\n\
                    }\n\
                    __attribute__((noreturn)) void die(void) { for (;;) {} }\n\
                    [[noreturn]] void halt(void) { for (;;) {} }\n\
                    int g(void) { die(); }\n\
                    int h(void) { halt(); }\n\
                    int main(void) { return f(1); }\n";
    assert_eq!(super::run_str(as_ident), 1);

    let with_header = "#include <stdnoreturn.h>\n\
                       noreturn void die_kw(void);\n\
                       __attribute__((noreturn)) void die_attr(void);\n\
                       int g(int x) { if (x) die_kw(); die_attr(); }\n\
                       int main(void) { return 0; }\n";
    Compiler::new(with_header.into())
        .compile()
        .expect("the <stdnoreturn.h> macro and the attribute");
}

/// C23 7.20: `<stdckdint.h>`'s macros store the result wrapped to the type
/// of `*r` and yield whether the mathematical result does not fit. gcc and
/// clang define them in every language mode.
#[cfg(feature = "headers")]
#[test]
fn stdckdint_h_checks_integer_arithmetic() {
    let src = "#include <stdckdint.h>\n\
               int main(void) {\n    \
               int r; unsigned char u; long long w;\n    \
               int a = ckd_add(&r, 0x7fffffff, 1) * (r == -0x7fffffff - 1);\n    \
               int b = ckd_sub(&u, 1, 2) * (u == 255);\n    \
               int c = !ckd_mul(&w, 1 << 30, 8) * (w == 8589934592LL);\n    \
               return a + 2 * b + 4 * c + 8 * (__STDC_VERSION_STDCKDINT_H__ == 202311L);\n\
               }\n";
    assert_eq!(super::run_str(src), 15);
}

/// clang's `<ptrcheck.h>` where no bounds are checked: the annotations
/// expand to nothing, and a forge or conversion to its pointer operand.
/// It is served on macOS, where clang is the platform compiler; gcc has
/// none.
#[cfg(feature = "headers")]
#[test]
fn ptrcheck_h_annotations_expand_without_bounds_checking() {
    let src = "#include <ptrcheck.h>\n\
               struct buf { int n; int *__counted_by(n) p; };\n\
               static int first(const char *__null_terminated s) { return s[0]; }\n\
               int main(void) {\n    \
               int v[2] = { 3, 4 };\n    \
               struct buf b = { 2, __unsafe_forge_bidi_indexable(int *, v, sizeof v) };\n    \
               const char *__null_terminated c = __unsafe_null_terminated_from_indexable(\"x\");\n    \
               return b.p[1] + first(__unsafe_forge_null_terminated(const char *, \"a\")) - 'a' + (c[0] == 'x') + __has_ptrcheck;\n\
               }\n";
    use crate::{CompileOptions, Target};
    let compile = |t| Compiler::with_options(src.into(), t, CompileOptions::default()).compile();
    compile(Target::MacOSAarch64).expect("<ptrcheck.h> on macOS");
    let err = compile(Target::LinuxX64)
        .err()
        .map(|e| alloc::format!("{e}"));
    assert!(
        err.as_deref().is_some_and(|e| e.contains("[B1010]")),
        "{err:?}"
    );
}

/// gcc's and clang's `<stdarg.h>`: `__need___va_list` asks for
/// `__gnuc_va_list` alone, a later include brings `va_list` and the
/// macros, and `__va_copy` copies as `va_copy` does.
#[cfg(feature = "headers")]
#[test]
fn stdarg_h_gives_gnuc_va_list_alone_on_request() {
    let src = "#define __need___va_list\n\
               #include <stdarg.h>\n\
               #ifdef va_arg\n\
               #error \"va_arg before the full include\"\n\
               #endif\n\
               typedef __gnuc_va_list list;\n\
               #include <stdarg.h>\n\
               static int sum(int n, list ap) { int s = 0; while (n--) s += va_arg(ap, int); return s; }\n\
               static int total(int n, ...) {\n    \
               va_list ap, aq;\n    \
               va_start(ap, n);\n    \
               __va_copy(aq, ap);\n    \
               int s = sum(n, aq) + sum(n, ap);\n    \
               va_end(aq);\n    \
               va_end(ap);\n    \
               return s;\n\
               }\n\
               int main(void) { return total(3, 1, 2, 3); }\n";
    assert_eq!(super::run_str(src), 12);
}

/// gcc's and clang's `<varargs.h>` reject the interface before C89 for
/// `<stdarg.h>`; badc serves none, as for every header its reference
/// toolchain carries but refuses to compile.
#[test]
fn varargs_h_is_not_served() {
    let src = "#include <varargs.h>\nint main(void) { return 0; }\n";
    let err = match Compiler::new(src.into()).compile() {
        Ok(_) => panic!("<varargs.h> compiled"),
        Err(e) => alloc::format!("{e}"),
    };
    assert!(err.contains("[B1010]"), "{err}");
}
