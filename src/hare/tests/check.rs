//! Type checking, constant evaluation and typedef emission.

use alloc::format;
use alloc::string::String;
use alloc::vec;

use crate::Target;
use crate::hare::parse::Parser;
use crate::hare::{CheckOptions, parse_and_check};

#[test]
fn checks_core_hare_program_and_emits_typedefs() {
    let src = r#"
export type point = struct { x: int, y: int };
export type color = enum u8 { RED = 1, GREEN, BLUE = 10 };
export type err_bad = !void;
export def LIMIT: size = 16;

let counter: int = 0;

export fn add(a: int, b: int = 1) int = a + b;

fn maybe(x: int) (int | err_bad) = {
    if (x < 0) return err_bad;
    return x * 2;
};

export fn main() void = {
    let p = point { x = 3, y = 4 };
    let v = maybe(p.x)!;
    assert(v == 6);
    static assert(size(point) == 8);
    static assert(LIMIT == 16);
    let arr: [_]int = [1, 2, 3];
    let s: []int = arr[1..];
    for (let elem .. s) {
        counter += elem;
    };
    let c = color::GREEN;
    switch (c) {
    case color::RED => void;
    case color::GREEN, color::BLUE => void;
    };
};
"#;
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    let (hir, td) = parse_and_check(&[("core.ha", src)], opts).expect("check");
    assert!(hir.main_sym.is_some());
    assert!(td.contains("export type point = struct"));
    assert!(td.contains("export fn add(") || td.contains("fn add("));
    assert!(td.contains("export def LIMIT: size = 16;"));
}

#[test]
fn rejects_invalid_hare_programs() {
    let bad_cases = [
        ("dup_decl", "let a = 1; let a = 2;"),
        ("type_mismatch", "fn f() int = \"nope\";"),
        ("non_bool_if", "fn f() void = { if (1) void; };"),
        ("bad_static_assert", "static assert(1 + 1 == 3);"),
        (
            "same_size_int_promote",
            "fn f() void = { let a = 0z + 0u64; _ = a; };",
        ),
        (
            "same_size_signed_promote",
            "fn f() void = { let a = 0i + 0i32; _ = a; };",
        ),
        (
            "non_error_propagate",
            "fn f() (int | void) = 1; fn g() void = { f()!; };",
        ),
        ("deref_nullable", "fn f(p: nullable *int) int = *p;"),
        ("circular_const", "def A: int = B; def B: int = A;"),
        ("unterminated_str", "let s = \"unterminated;"),
        ("exp_underscore_dec", "let x = 2e1_6;"),
        ("exp_underscore_hex", "let x = 0x2p1_0;"),
        ("layout_overflow", "type huge = [3000000000000000000]u64;"),
        ("err_done", "type bad = !done;"),
        ("err_never", "type bad = !never;"),
        ("ptr_void", "type bad = *void;"),
        ("slice_void", "type bad = []void;"),
        ("array_void", "type bad = [2]void;"),
        (
            "ptr_alias_mismatch",
            "type myint = int; fn f() void = { let x = 0; let p: *int = &x; let q: *myint = p; _ = q; };",
        ),
        (
            "slice_alias_mismatch",
            "type myint = int; fn f() void = { let a: []int = []; let b: []myint = a; _ = b; };",
        ),
        (
            "unexported_type_in_export",
            "type priv = int; export fn f(x: priv) void = { _ = x; };",
        ),
        ("hosted_main_ret", "export fn main() int = 0;"),
        (
            "hosted_main_params",
            "export fn main(x: int) void = { _ = x; };",
        ),
        ("hosted_main_unexported", "fn main() void = void;"),
        ("defer_return", "fn f() void = { defer return; };"),
        (
            "defer_break",
            "fn f() void = { for (true) { defer break; }; };",
        ),
        (
            "defer_propagate",
            "type e = !void; fn g() (int | e) = 1; fn f() (void | e) = { defer g()?; };",
        ),
        (
            "switch_non_exhaustive",
            "fn f(b: bool) void = { switch (b) { case true => void; }; };",
        ),
        (
            "switch_dup_case",
            "fn f(x: int) void = { switch (x) { case 1 => void; case 1 => void; case => void; }; };",
        ),
        (
            "iter_slice_append",
            "fn f(xs: []int) void = { for (let x .. xs) { _ = x; append(xs, 1)!; }; };",
        ),
        (
            "iter_slice_delete",
            "fn f(xs: []int) void = { for (let x .. xs) { _ = x; delete(xs[0]); }; };",
        ),
        (
            "iter_slice_free",
            "fn f(xs: []int) void = { for (let x .. xs) { _ = x; free(xs); }; };",
        ),
        (
            "unhandled_error_stmt",
            "type e = !void; fn g() (void | e) = void; fn f() void = { g(); };",
        ),
        (
            "struct_autofill_no_default",
            "type s = struct { p: *int, x: int }; fn f() void = { let _ = s { x = 1, ... }; };",
        ),
        (
            "struct_dup_field",
            "type s = struct { x: int }; fn f() void = { let _ = s { x = 1, x = 2 }; };",
        ),
        (
            "anon_struct_missing_type",
            "fn f() void = { let _ = struct { x = 1 }; };",
        ),
        (
            "eval_div_min_neg1",
            "def X: i64 = -9223372036854775808i64 / -1;",
        ),
        (
            "eval_ptr_eq",
            "let a = 1; let b = 2; static assert(&a == &b);",
        ),
        (
            "eval_narrow_tagged_cast",
            "def X: (int | str) = 1; def Y: int = X: int;",
        ),
        (
            "eval_ptr_is",
            "let a: (int | void) = 1; static assert(&a is *int);",
        ),
    ];
    for (name, src) in bad_cases {
        let mut opts = CheckOptions::new(Target::LinuxX64);
        opts.read_env_tds = false;
        let res = parse_and_check(&[(name, src)], opts);
        assert!(res.is_err(), "expected error for negative case '{name}'");
    }
}

#[test]
fn checks_ident_max_and_cli_define_rules() {
    // Identifier exceeding IDENT_MAX (255) is rejected.
    let long_name = "a".repeat(256);
    let long_src = format!("let {long_name}: int = 1;");
    assert!(Parser::new(&long_src, 0).parse_subunit(0).is_err());

    // Incompatible -D type override and non-def collision are rejected.
    let mut opts1 = CheckOptions::new(Target::LinuxX64);
    opts1.read_env_tds = false;
    opts1.defines = vec![String::from("X: str = \"bad\"")];
    assert!(parse_and_check(&[("d1.ha", "def X: int = 1;")], opts1).is_err());

    let mut opts2 = CheckOptions::new(Target::LinuxX64);
    opts2.read_env_tds = false;
    opts2.defines = vec![String::from("G: int = 2")];
    assert!(parse_and_check(&[("d2.ha", "let G: int = 1;")], opts2).is_err());

    // Distinct ABI FNV-1a hashes for core built-in types and structural composites.
    let (hir, _) = parse_and_check(
        &[("h.ha", "export type pair = struct { a: i32, b: u64 };")],
        {
            let mut o = CheckOptions::new(Target::LinuxX64);
            o.read_env_tds = false;
            o
        },
    )
    .expect("check hashes");
    assert_ne!(
        hir.types.hash_of(crate::hare::types::TypeId::INT),
        hir.types.hash_of(crate::hare::types::TypeId::I32)
    );
    assert_ne!(
        hir.types.hash_of(crate::hare::types::TypeId::VOID),
        hir.types.hash_of(crate::hare::types::TypeId::DONE)
    );
}

#[test]
fn enforces_strict_const_mutability_and_undefined_size_assign() {
    let check_with = |src: &str, strict_const: bool| {
        let mut opts = CheckOptions::new(Target::LinuxX64);
        opts.read_env_tds = false;
        opts.strict_const = strict_const;
        parse_and_check(&[("const_test.ha", src)], opts)
    };

    // Undefined-size lvalue assignment is always rejected.
    let undef_assign = r#"
export fn f(p: *[*]int) void = {
    *p = [1, 2];
};
"#;
    assert!(check_with(undef_assign, false).is_err());

    // Direct const mutations are rejected under `--strict-const`:
    let cases = [
        // const local reassignment
        "export fn f() void = { const x = 1; x = 2; };",
        // const local compound assignment
        "export fn f() void = { const x = 1; x += 2; };",
        // const global reassignment
        "const g: int = 1; export fn f() void = { g = 2; };",
        // const struct value field mutation
        "type s = struct { a: int }; export fn f() void = { const x = s { a = 1 }; x.a = 2; };",
        // const array value element mutation
        "export fn f() void = { const a = [1, 2]; a[0] = 3; };",
        // const array slice element mutation
        "export fn f() void = { const a = [1, 2]; a[0..1] = [3]; };",
        // mutable element pointer into const array
        "export fn f() void = { const a = [1, 2]; for (let p &.. a) { *p = 0; }; };",
        // append/insert/delete on const slice header
        "export fn f() void = { const s: []int = []; _ = append(s, 1); };",
        "export fn f() void = { const s: []int = []; _ = insert(s[0], 1); };",
        "export fn f() void = { const s: []int = []; delete(s[0]); };",
    ];
    for src in cases {
        assert!(
            check_with(src, true).is_err(),
            "expected strict_const rejection for: {src}"
        );
    }

    // Mutating through a const pointer or const slice backing store IS allowed under strict_const.
    let allowed = r#"
type box = struct { v: int };
export fn f(buf: []int) void = {
    let b = box { v = 1 };
    const p = &b;
    p.v = 2;
    const x = &b.v;
    *x = 3;
    const sl = buf;
    sl[0] = 4;
};
"#;
    assert!(
        check_with(allowed, true).is_ok(),
        "mutations through const pointer/slice indirection must succeed"
    );

    // Default mode permits const local reassignment for compatibility.
    let compat_const = "export fn f() void = { const x = 1; x += 2; };";
    assert!(check_with(compat_const, false).is_ok());
}

#[test]
fn renders_caret_diagnostics_and_recovers_across_top_level_errors() {
    let src = "static assert(false, \"first\");\nexport fn f1() int = {\n\treturn \"bad1\";\n};\nexport fn f2() int = {\n    let x: bool = 123;\n    return 0;\n};\n";
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    let err = parse_and_check(&[("multi.ha", src)], opts)
        .err()
        .expect("expected check errors");
    assert_eq!(err.exit_code(), 4);
    let all = err.all_errors();
    assert_eq!(
        all.len(),
        3,
        "expected 3 recovered errors (static assert + f1 + f2), got: {all:?}"
    );
    let rendered = err.render_with_sources(&[("multi.ha", src)]);
    assert!(
        rendered.contains(" 1 | static assert(false, \"first\");"),
        "missing line 1 excerpt:\n{rendered}"
    );
    assert!(
        rendered.contains(" 3 | \treturn \"bad1\";"),
        "missing line 3 excerpt:\n{rendered}"
    );
    assert!(
        rendered.contains(" 6 |     let x: bool = 123;"),
        "missing line 6 excerpt:\n{rendered}"
    );
    assert!(
        rendered.matches('^').count() >= 3,
        "expected carets for all 3 errors:\n{rendered}"
    );

    // A reference to a top-level declaration that failed during recovery ends
    // in a diagnostic, not a panic.
    let bad_ref = "type priv_s = struct { x: int };\nexport fn bad(a: priv_s) void = { _ = a; };\nexport fn main() void = { bad(priv_s { x = 1 }); };\n";
    let mut ropts = CheckOptions::new(Target::LinuxX64);
    ropts.read_env_tds = false;
    let rerr = parse_and_check(&[("bad_ref.ha", bad_ref)], ropts)
        .err()
        .expect("expected non-exported type error without panicking");
    assert_eq!(rerr.exit_code(), 4);
}

#[test]
fn invalid_inputs_are_refused_and_edge_cases_check() {
    let check_src = |src: &str| {
        let mut opts = CheckOptions::new(Target::LinuxX64);
        opts.read_env_tds = false;
        parse_and_check(&[("adv.ha", src)], opts)
    };

    // Each invalid input ends in a diagnostic, not a panic, exhausted memory or an
    // endless loop.
    let reject_cases = [
        ("bad_int_suffix", "let x = 123is;"),
        ("bad_hex_suffix", "let x = 0x10g;"),
        ("u8_lit_overflow", "let x: u8 = 256;"),
        ("i8_lit_overflow", "let x: i8 = 128;"),
        ("i8_neg_overflow", "let x: i8 = -129;"),
        ("u64_lit_overflow", "let x = 18446744073709551616u64;"),
        ("unterminated_adj_str", "let s = \"ok\" \"bad;"),
        ("unterminated_sym_str", "@symbol(\"a\" \"bad) fn f() void;"),
        (
            "ctfe_div_huge_zero",
            "def X = 1u64 / ((1u64 << 32) * (1u64 << 32));",
        ),
        (
            "ctfe_mod_huge_zero",
            "def X = 1u64 % ((1u64 << 32) * (1u64 << 32));",
        ),
        ("ctfe_const_arr_oom", "def A: [1000000000]u8 = [0u8...];"),
        (
            "ctfe_tls_addr",
            "@threadlocal let t: int = 1; const P: *int = &t;",
        ),
        (
            "ctfe_nullable_is_null",
            "let x = null: nullable *int is null;",
        ),
        (
            "cyclic_ptr_autoderef",
            "type P = *P; fn f(p: P) void = { _ = p.x; };",
        ),
        (
            "cyclic_ptr_call",
            "type P = *P; fn f(p: P) void = { p(); };",
        ),
        (
            "cyclic_val_via_ptr",
            "type A = *struct { b: B }; type B = struct { b: B };",
        ),
        ("fwd_ptr_to_void", "type P = *Z; type Z = void;"),
        ("fwd_slice_to_void", "type S = []Z; type Z = void;"),
        ("err_void_conflation", "fn f() (!void | int) = void;"),
        ("u64_to_uintptr", "fn f(x: u64) uintptr = x;"),
        (
            "bad_type_test_narrow",
            "fn f(x: (f64 | str)) bool = x is f32;",
        ),
        (
            "bad_type_assert_arr",
            "fn f(x: ([]int | str)) [2]int = x as [2]int;",
        ),
        (
            "for_each_bad_bind_ty",
            "fn f(xs: []str) void = { for (let x: int .. xs) _ = x; };",
        ),
        ("dup_enum_variant", "type E = enum int { A = 1, A = 2 };"),
        ("invalid_rune_enum", "type E = enum rune { BAD = 0xD800 };"),
        ("dup_fn_param", "fn f(a: int, a: int) void = { _ = a; };"),
        (
            "const_union_lit_two_fields",
            "type U = union { a: int, b: f64 }; const u: U = U { a = 1, b = 2.0 };",
        ),
        (
            "union_lit_empty",
            "type U = union { a: int, b: f64 }; fn f() U = U {};",
        ),
        (
            "anon_struct_embed_dup",
            "type A = struct { x: int }; fn f() void = { let a = A { x = 1 }; let _ = struct { x: int = 2, a }; };",
        ),
        ("ptr_eq_mismatch", "fn f(a: *int, b: *str) bool = a == b;"),
        ("non_nullable_eq_null", "fn f(a: *int) bool = a == null;"),
        ("rune_add", "fn f(a: rune, b: rune) rune = a + b;"),
        ("rune_lt", "fn f(a: rune, b: rune) bool = a < b;"),
        ("alloc_void", "fn f() void = { _ = alloc(void); };"),
        ("alloc_null_no_hint", "fn f() void = { _ = alloc(null); };"),
        (
            "append_temp_slice",
            "fn mk() []int = []; fn f() void = { _ = append(mk(), 1); };",
        ),
        (
            "delete_temp_slice",
            "fn f(a: [4]int) void = { delete(a[0..2][0]); };",
        ),
        (
            "match_dup_default",
            "fn f(x: (int | void)) void = { match (x) { case => void; case => void; }; };",
        ),
        (
            "match_bind_null",
            "fn f(x: nullable *int) void = { match (x) { case let n: null => _ = n; case => void; }; };",
        ),
        (
            "ptr_cross_alias",
            "type A = int; type B = int; fn f(a: *A) *B = a;",
        ),
        (
            "struct_sub_alias",
            "type A = struct { x: int }; type B = struct { x: int }; type D = struct { B, y: int }; fn f(d: *D) *A = d;",
        ),
    ];
    for (name, src) in reject_cases {
        assert!(
            check_src(src).is_err(),
            "expected case '{name}' to be refused"
        );
    }

    // An annotation's brackets are skipped without recursion, however deep.
    let deep_ann = format!(
        "#[a({}{})] fn f() void = void;",
        "(".repeat(2000),
        ")".repeat(2000)
    );
    assert!(Parser::new(&deep_ann, 0).parse_subunit(0).is_ok());

    // Trailing `::` in `-D` define must be rejected.
    let mut def_opts = CheckOptions::new(Target::LinuxX64);
    def_opts.read_env_tds = false;
    def_opts.defines = vec![String::from("foo:: = 1")];
    assert!(parse_and_check(&[("d.ha", "export fn main() void = void;")], def_opts).is_err());

    // Cyclic `.td` imports must return an error instead of recursing forever.
    let mut cyc_opts = CheckOptions::new(Target::LinuxX64);
    cyc_opts.read_env_tds = false;
    cyc_opts.module_tds.insert(
        String::from("a"),
        String::from("use b;\nexport def X: int = 1;\n"),
    );
    cyc_opts.module_tds.insert(
        String::from("b"),
        String::from("use a;\nexport def Y: int = 2;\n"),
    );
    assert!(
        parse_and_check(
            &[("m.ha", "use a;\nexport fn main() void = void;")],
            cyc_opts
        )
        .is_err()
    );

    // Valid edge cases: min signed literals, forward union/tagged layouts, typedef round-trip,
    // `@defined` without triggering resolution, braceless `if (let ...) yield`, switch mixed yield/fallthrough,
    // `-M` path boundary check, EOF trailing-newline error rendering.
    let valid_src = r#"
export type fwd_u = union { h: holder, x: u8 };
export type fwd_t = (holder | i64);
export type holder = struct { a: [12]u8 };
export type json_obj = struct { buckets: [4][](str, json_val), count: size };
export type json_val = (f64 | str | bool | []json_val | json_obj);
export type ev_req = struct { file: nullable *ev_file, tag: int };
export type ev_file = struct { sock: nullable *ev_sockreq };
export type ev_sockreq = struct { ev_req, flags: u32 };
type err_v = void;
static assert(size(fwd_u) == 12);
static assert(size(fwd_t) == 16);
static assert(size(json_obj) == 4 * 24 + 8);

export def MIN_I8: i8 = -128i8;
export def MIN_I16: i16 = -32768i16;
export def MIN_I32: i32 = -2147483648i32;
export def MIN_I64: i64 = -9223372036854775808i64;
export def BIG_U64: u64 = 18446744073709551615u64;
export type big_e = enum u64 { TOP = 18446744073709551615u64 };
export def BIG_F = 1.0e20;
export def ESC_STR: str = "a\"b\\c\nd";
export def SLICE_TAIL: []int = [10, 20, 30, 40][1..3];
export type inner_s = struct { a: int, b: int };
export type outer_s = struct { inner_s, c: int };
def SVAL = outer_s { inner_s { a = 11, b = 22 }, c = 33 };
static assert(SVAL.a == 11 && SVAL.b == 22 && SVAL.c == 33);
static assert(@defined(MIN_I8) && !@defined(NO_SUCH_SYM));
def BIG_DIV = 1 / ((1 << 32) * (1 << 32));
def BIG_MOD = 1 % ((1 << 32) * (1 << 32));
static assert(BIG_DIV == 0 && BIG_MOD == 1);

export @symbol("pkg.custom_sym") fn custom_sym() void;

fn switch_yield_or_void(x: int) (int | void) = switch (x) {
case 1 => yield 42;
case => void;
};

fn if_let_yield(u: (int | void)) int = {
    let r: int = {
        if (let n: int = u) yield n + 1;
        yield 0;
    };
    return r;
};

export fn main() void = {
    _ = switch_yield_or_void(1);
    assert(if_let_yield(41) == 42);
    assert(if_let_yield(void) == 0);
    let adj_kw = if (true) 5else 10;
    assert(adj_kw == 5);
    let u32_sum: u32 = 0;
    for (let x: u32 .. [1, 2, 3]) { u32_sum += x; };
    assert(u32_sum == 6);
    static assert(300u8 < 200u16 && 300u8: f64 == 44.0);
    let ev: (void | !err_v) = err_v;
    assert(ev is err_v && ev is !err_v);
    let rt_u = fwd_u { x = 1, h = holder { a = [9...] } };
    assert(rt_u.x == 9 && rt_u.h.a[11] == 9);
};
"#;
    let (_, td) = check_src(valid_src).expect("valid edge cases");
    assert!(td.contains("export def BIG_F = 1.0e20;"), "td={td}");
    assert!(td.contains("[20, 30]"), "sliced inline const in td={td}");
    assert!(
        td.contains("TOP = 18446744073709551615,"),
        "u64 enum in td={td}"
    );
    assert!(
        td.contains("@symbol(\"pkg.custom_sym\")"),
        "symbol in td={td}"
    );
    assert!(td.contains("\"a\\\"b\\\\c\\nd\""), "escaped str in td={td}");
    // Re-parse emitted typedefs to verify round-trip validity.
    Parser::new(&td, 0).parse_subunit(0).expect("re-parse td");

    // `-M /repo` must NOT strip `/repo2/a.ha`.
    let mut mp_opts = CheckOptions::new(Target::LinuxX64);
    mp_opts.read_env_tds = false;
    mp_opts.mod_path = Some(String::from("/repo"));
    let (hir, _) = parse_and_check(&[("/repo2/a.ha", "export fn main() void = void;")], mp_opts)
        .expect("mod_path boundary");
    assert_eq!(hir.source_files, vec![String::from("/repo2/a.ha")]);

    // An EOF diagnostic after a trailing newline renders its excerpt.
    let eof_src = "let x = 1\n";
    let err = Parser::new(eof_src, 0)
        .parse_subunit(0)
        .unwrap_err()
        .with_file("eof.ha");
    let rendered = err.render_with_sources(&[("eof.ha", eof_src)]);
    assert!(
        rendered.contains("eof.ha:2:1:") && rendered.contains(" 2 | ") && rendered.contains('^'),
        "rendered={rendered}"
    );
}

/// Binary, cast and postfix chains are built in loops, so the nesting limit
/// does not bound their height: one with more operators than the Hare depth
/// limit is refused with a diagnostic, and a short one is checked. Both are
/// walked on a thread with the stack the CLI grants.
#[cfg(feature = "std")]
#[test]
fn a_long_operator_chain_is_refused_not_walked() {
    let most = crate::hare::parse::depth_limit() as usize;
    let chains = [
        ("fn f(x: int) int = x", " + x"),
        ("fn f(x: int) int = x", ": int"),
        ("type s = struct { x: *s };\nfn f(v: *s) *s = v", ".x"),
    ];
    for (head, link) in chains {
        let long = format!("{head}{};\n", link.repeat(most + 2));
        let short = format!("{head}{};\n", link.repeat(100));
        let (msg, short_res) = std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn(move || {
                let check = |src: &str| {
                    parse_and_check(&[("c.ha", src)], CheckOptions::new(Target::LinuxX64))
                        .map(|_| ())
                        .map_err(|e| format!("{e}"))
                };
                let msg = match check(&long) {
                    Ok(()) => String::from("the chain past the limit checked"),
                    Err(e) => e,
                };
                (msg, check(&short))
            })
            .unwrap()
            .join()
            .unwrap();
        assert!(msg.contains("levels of operands"), "{link}: {msg}");
        short_res.unwrap_or_else(|e| panic!("{link}: {e}"));
    }
}

/// A chain of integer constants is typed in one walk, so the longest one the
/// depth limit admits checks in linear time. The tree is walked on a thread
/// with the stack the CLI grants.
#[cfg(feature = "std")]
#[test]
fn a_long_constant_chain_checks_in_linear_time() {
    let n = crate::hare::parse::depth_limit() as usize;
    let sum = alloc::vec!["1"; n].join(" + ");
    let src =
        format!("def S = {sum};\nfn f() int = {{ static assert(S == {n}); return S + {sum}; }};\n");
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || {
            parse_and_check(
                &[("c.ha", src.as_str())],
                CheckOptions::new(Target::LinuxX64),
            )
            .map(|_| ())
            .map_err(|e| format!("{e}"))
        })
        .unwrap()
        .join()
        .unwrap()
        .unwrap_or_else(|e| panic!("{e}"));
}

/// `vastart` reads a C-style variadic function's `...`, so it is refused,
/// at the call, in any other function.
#[test]
fn vastart_outside_a_c_variadic_function_is_refused() {
    let src = "fn f(x: int) int = {\n\tlet ap = vastart();\n\tdefer vaend(ap);\n\treturn x;\n};\n";
    let err = parse_and_check(&[("va.ha", src)], CheckOptions::new(Target::LinuxAarch64))
        .map(|_| ())
        .expect_err("vastart in a function without `...`");
    let text = format!("{err}");
    assert!(
        text.contains("va.ha:2:11:")
            && text.contains("vastart is only valid in a C-style variadic function"),
        "{text}"
    );
    let ok =
        "fn g(n: int, ...) int = {\n\tlet ap = vastart();\n\tdefer vaend(ap);\n\treturn n;\n};\n";
    parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxAarch64))
        .unwrap_or_else(|e| panic!("{e}"));
}

/// An @init, @fini or @test function takes no parameters, returns void and
/// is not exported, as the runtime calls it with nothing to pass or receive.
#[test]
fn init_fini_and_test_signatures_are_checked() {
    for (src, msg) in [
        (
            "@init fn i(x: int) void = void;\n",
            "@init, @fini, and @test functions take no parameters",
        ),
        (
            "@fini fn f() int = 0;\n",
            "@init, @fini, and @test functions must return void",
        ),
        (
            "export @test fn t() void = void;\n",
            "@init, @fini, and @test functions cannot be exported",
        ),
    ] {
        let err = parse_and_check(&[("s.ha", src)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(src);
        let text = format!("{err}");
        assert!(text.contains(msg), "{src}: {text}");
    }
    let ok = "@init fn i() void = void;\n@fini fn f() void = void;\n@test fn t() void = void;\n";
    parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
}

/// A hexadecimal float literal rounds once to the nearest double, ties to
/// even, including below the normal range and past 53 significant bits.
#[test]
fn hex_float_literals_round_to_nearest_even() {
    let src = "static assert(0x1.00000000000008000001p0 == 0x1.0000000000001p0);\n\
               static assert(0x1.00000000000008p0 == 1.0);\n\
               static assert(0x1.00000000000018p0 == 0x1.0000000000002p0);\n\
               static assert(0x1p-1074 > 0.0);\n\
               static assert(0x1p-1075 == 0.0);\n\
               static assert(0x1.8p-1075 == 0x1p-1074);\n";
    parse_and_check(&[("hf.ha", src)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
}

/// `never` has no size or alignment, so `size(never)` and `align(never)`
/// are refused rather than evaluating to 0.
#[test]
fn size_and_align_of_never_are_refused() {
    for src in [
        "def S: size = size(never);\n",
        "def A: size = align(never);\n",
    ] {
        let err = parse_and_check(&[("n.ha", src)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(src);
        let text = format!("{err}");
        assert!(
            text.contains("n.ha:1:15:") && text.contains("cannot take"),
            "{text}"
        );
    }
}

/// Nesting is bounded by the shared expression depth limit, each level
/// charged `NESTING_COST` levels of it: 1,000 nested parentheses, blocks
/// and embedded structs check, and nesting past the limit is refused with a
/// diagnostic rather than overflowing the stack.
#[cfg(feature = "std")]
#[test]
fn nesting_is_bounded_by_the_shared_depth_limit() {
    let n = 1000;
    let mut embedded = String::from("type s0 = struct { x: int };\n");
    for i in 1..=n {
        embedded.push_str(&format!(
            "type s{i} = struct {{ s{}, y{i}: int }};\n",
            i - 1
        ));
    }
    embedded.push_str(&format!("fn g(v: s{n}) int = v.x;\n"));
    let sources = [
        format!("fn f() int = {}1{};\n", "(".repeat(n), ")".repeat(n)),
        format!(
            "fn f() int = {{\n{}yield 1;\n{}return 0;\n}};\n",
            "if (true) {\n".repeat(n),
            "};\n".repeat(n)
        ),
        embedded,
    ];
    let most = crate::hare::parse::depth_limit() as usize;
    let deep = format!("fn f() int = {}1;\n", "(".repeat(most + 1));
    // The walks recurse once a level: run them on the stack the CLI grants.
    let msg = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || {
            for src in &sources {
                parse_and_check(
                    &[("n.ha", src.as_str())],
                    CheckOptions::new(Target::LinuxX64),
                )
                .unwrap_or_else(|e| panic!("{e}"));
            }
            match parse_and_check(
                &[("n.ha", deep.as_str())],
                CheckOptions::new(Target::LinuxX64),
            ) {
                Ok(_) => String::from("nesting past the limit checked"),
                Err(e) => format!("{e}"),
            }
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(
        msg.contains(&format!("nesting too deep: more than {most} levels")),
        "{msg}"
    );
}

/// A position the parser takes before reading a token is where the token
/// starts, past the whitespace and comments before it.
#[test]
fn parser_positions_point_at_the_token() {
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    let src = "use   // m\n  nosuchmod;\nexport fn main() void = void;\n";
    let err = parse_and_check(&[("p.ha", src)], opts)
        .map(|_| ())
        .expect_err("unknown module");
    let text = format!("{err}");
    assert!(
        text.contains(":2:3: error: could not open module 'nosuchmod'"),
        "{text}"
    );
}

/// A diagnostic names the source it lies in: the importing file for a
/// module that cannot be opened, the typedef file for an error in it, and
/// the `-D` definition for an error in that.
#[test]
fn diagnostics_name_typedef_files_and_definitions() {
    let main = "use bad;\nexport fn main() void = { bad::f(); };\n";
    let check = |opts: CheckOptions| {
        let err = parse_and_check(&[("m.ha", main)], opts)
            .map(|_| ())
            .expect_err(main);
        format!("{err}")
    };
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    let text = check(opts.clone());
    assert!(
        text.starts_with("m.ha:1:5: error: could not open module 'bad'"),
        "{text}"
    );
    opts.module_tds.insert(
        String::from("bad"),
        String::from("export fn f() int = 1 +;\n"),
    );
    let text = check(opts.clone());
    assert!(text.starts_with("<td:bad>:1:24: syntax error"), "{text}");
    opts.module_tds
        .insert(String::from("bad"), String::from("export fn f() void;\n"));
    opts.defines = alloc::vec![String::from("X: int = 1 +")];
    let text = check(opts);
    assert!(
        text.starts_with("-D X: int = 1 +:1:13: syntax error"),
        "{text}"
    );
}

/// A constant array an expansion or a default fills keeps one stored
/// element and its length: elements read back as written, the typedef
/// file writes the expansion, and the object holds every element.
#[test]
fn a_filled_constant_array_stores_its_written_elements() {
    let src = "export def A: [1000000]u64 = [1, 7...];\n\
               static assert(A[0] == 1 && A[1] == 7 && A[999999] == 7);\n\
               static assert(len(A) == 1000000);\n\
               export let G: [1000]u32 = [3...];\n";
    let (hir, td) = parse_and_check(&[("ca.ha", src)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
    let stored = |name: &str| {
        hir.symbols
            .iter()
            .find(|s| s.ident.last() == name)
            .and_then(|s| match &s.kind {
                crate::hare::hir::SymKind::Const { val, .. } => Some(val.clone()),
                crate::hare::hir::SymKind::Global { init, .. } => init.clone(),
                _ => None,
            })
            .map(|v| match v {
                crate::hare::hir::ConstVal::Array(arr) => (arr.elems.len(), arr.len),
                other => panic!("{name}: {other:?}"),
            })
    };
    assert_eq!(stored("A"), Some((2, 1_000_000)));
    assert_eq!(stored("G"), Some((1, 1000)));
    assert!(td.contains("[1, 7...]"), "{td}");
}

/// The cases of a match, or its default case, cover every type of the
/// matching expression (Hare specification 6.7.46.8): each member of a tagged
/// union, and within a member that is itself a tagged union each of its
/// members, or `null` and the non-null pointer of a nullable pointer. A match
/// that leaves one is reported as `match-not-exhaustive`, a warning unless
/// the options lower or raise it; the value reaches the abort of 6.7.46.9.
#[test]
fn a_match_that_leaves_a_type_unselected_is_reported() {
    use crate::diag::{Code, Level};
    let types = "type foo = void;\ntype bar = void;\ntype foobar = (foo | bar);\n\
                 type nested = (foobar | int);\ntype deep = (nested | str);\n\
                 type signed = (i8 | int);\ntype unsigned = (u8 | uint);\n\
                 type integer = (...signed | ...unsigned);\n";
    let check_with = |body: &str, option: Option<&str>| {
        let src = format!("{types}fn f{body}\n");
        let mut opts = CheckOptions::new(Target::LinuxX64);
        if let Some(option) = option {
            opts.diag.apply_option(option).unwrap();
        }
        let (hir, _) = parse_and_check(&[("m.ha", &src)], opts).unwrap_or_else(|e| panic!("{e}"));
        hir.warnings
    };
    let check = |body: &str| check_with(body, None);
    for (body, missing) in [
        (
            "(p: nullable *int) int = { match (p) { case null => void; }; return 1; };",
            "*int",
        ),
        (
            "(p: nullable *int) void = match (p) { case let q: *int => _ = q; };",
            "null",
        ),
        (
            "(x: (int | str | void)) void = match (x) { case int => void; case str => void; };",
            "void",
        ),
        (
            "(x: nested) void = match (x) { case int => void; case foo => void; };",
            "bar",
        ),
        (
            "(x: deep) void = match (x) { case str => void; case int => void; case bar => void; };",
            "foo",
        ),
        (
            "(x: deep) void = match (x) { case nested => void; };",
            "str",
        ),
        (
            "(x: integer) void = match (x) { case signed => void; case u8 => void; };",
            "uint",
        ),
        (
            "(x: *(int | f64 | void)) void = match (x) { case void => void; case *int => void; };",
            "*f64",
        ),
        (
            "(x: *(int | f64 | void)) void = match (x) { case *(int | f64) => void; };",
            "void",
        ),
        (
            "(x: nullable *(int | void)) void = match (x) { case *(int | void) => void; };",
            "null",
        ),
        (
            "(x: nullable *(int | void)) void = match (x) { case null => void; case void => void; };",
            "*int",
        ),
        (
            "(x: (void | !void)) void = match (x) { case void => void; };",
            "!void",
        ),
    ] {
        let want = format!("match expression is not exhaustive: no case for '{missing}'");
        for (option, level) in [
            (None, Level::Warning),
            (Some("-Werror=match-not-exhaustive"), Level::Error),
        ] {
            let got = check_with(body, option);
            assert!(
                got.len() == 1
                    && got[0].code == Code::MATCH_NOT_EXHAUSTIVE
                    && got[0].level == level
                    && got[0].text == want
                    && got[0]
                        .loc
                        .as_ref()
                        .is_some_and(|l| l.file == "m.ha" && l.line == 9),
                "{body} {option:?}: {got:?}"
            );
        }
        let silenced = check_with(body, Some("-Wno-match-not-exhaustive"));
        assert!(silenced.is_empty(), "{body}: {silenced:?}");
    }
    for body in [
        "(p: nullable *int) void = match (p) { case null => void; case let q: *int => _ = q; };",
        "(p: nullable *int) void = match (p) { case null => void; case => void; };",
        "(x: (int | void)) void = match (x) { case => void; };",
        "(x: nested) void = match (x) { case int => void; case foo => void; case bar => void; };",
        "(x: nested) void = match (x) { case int => void; case foo => void; case foobar => void; };",
        "(x: nested) void = match (x) { case let z: (foo | bar) => _ = z; case int => void; };",
        "(x: deep) void = match (x) { case str => void; case int => void; case foobar => void; };",
        "(x: integer) void = match (x) { case signed => void; case unsigned => void; };",
        "(x: *(int | f64 | void)) void = match (x) { case void => void; case *(int | f64) => void; };",
        "(x: *(int | f64 | void)) void = match (x) { case *(int | f64 | void) => void; };",
        "(x: nullable *(int | void)) void = match (x) { case null => void; case *(int | void) => void; };",
        "(x: nullable *(int | void)) void = match (x) { case null => void; case *int => void; case void => void; };",
        "(x: (void | !void)) void = match (x) { case void => void; case !void => void; };",
    ] {
        let got = check(body);
        assert!(got.is_empty(), "{body}: {got:?}");
    }
}

#[test]
fn a_failed_check_keeps_the_warnings_reported_before_it() {
    use crate::diag::Code;
    let warned = "fn f(p: nullable *int) int = {\n\tmatch (p) {\n\tcase null => void;\n\t};\n\treturn 1;\n};\n";
    let wrong = "export fn main() void = { let x: int = \"s\"; };\n";
    for (src, warning_line, error_line) in [
        (format!("{warned}{wrong}"), 2, 7),
        (format!("{wrong}{warned}"), 3, 1),
    ] {
        let Err(e) = parse_and_check(&[("m.ha", &src)], CheckOptions::new(Target::LinuxX64)) else {
            panic!("the initializer is a type error: {src}");
        };
        assert_eq!(e.loc.line, error_line, "{e}");
        let w = &e.warnings;
        assert!(
            w.len() == 1
                && w[0].code == Code::MATCH_NOT_EXHAUSTIVE
                && (w[0].loc.as_ref()).is_some_and(|l| l.file == "m.ha" && l.line == warning_line)
                && w[0].source_line.as_deref() == Some("\tmatch (p) {"),
            "{src}: {w:?}"
        );
    }
}

/// `null` compares with a nullable pointer only: the null type promotes to
/// a nullable pointer type and to no other pointer type (specification
/// 6.7.41.6, 6.8.8). harec 0.26.3 also accepts `p == null` for a `*u8` p.
#[test]
fn null_compares_with_a_nullable_pointer_only() {
    let ok = "fn f(p: *u8, q: nullable *u8) bool = null != q || q == p;\n";
    parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
    for bad in [
        "fn f(p: *u8) bool = p == null;\n",
        "fn f(p: *u8, q: *i32) bool = p == q;\n",
    ] {
        let err = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(bad);
        assert!(
            format!("{err}").contains("incompatible pointer comparison"),
            "{err}"
        );
    }
}

/// A type test or match case selects the member its type equals when both
/// are dealiased (specification 6.7.36.14, 6.7.46.3): `int` against two
/// aliases of `int` selects two and is refused, and against one it selects
/// that alias.
#[test]
fn a_type_test_equal_to_two_members_is_refused() {
    let ok = "type myint = int;\n\
              fn f(v: (myint | str)) bool = v is int;\n\
              fn g(v: (myint | str)) int = match (v) { case int => yield 1; case => yield 2; };\n";
    parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
    let two = "type myint = int;\ntype yourint = int;\n";
    for (bad, msg) in [
        (
            "fn f(v: (myint | yourint | str)) bool = v is int;\n",
            "invalid type test",
        ),
        (
            "fn f(v: (myint | yourint | str)) int = match (v) { case int => yield 1; case => yield 2; };\n",
            "invalid match case type",
        ),
    ] {
        let src = format!("{two}{bad}");
        let err = parse_and_check(&[("bad.ha", &src)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(bad);
        assert!(format!("{err}").contains(msg), "{err}");
    }
}

/// A constant read of a union member whose bytes hold an address, known only
/// once linked, is refused rather than folded to a value.
#[test]
fn a_constant_read_over_an_address_is_refused() {
    let src = "let G: int = 1;\n\
               type u = union { p: *int, n: uintptr };\n\
               def U: u = u { p = &G };\n\
               def N: uintptr = U.n;\n";
    let err = parse_and_check(&[("a.ha", src)], CheckOptions::new(Target::LinuxX64))
        .map(|_| ())
        .expect_err("address read");
    assert!(
        format!("{err}").contains("cannot reinterpret constant bytes as 'uintptr'"),
        "{err}"
    );
}

/// Only an append, insert, delete or free of the for-each subject itself is
/// refused (specification 6.7.44.15): the elements it holds, other slices,
/// and a subject that is an element may change.
#[test]
fn a_for_each_refuses_only_mutation_of_its_subject() {
    for ok in [
        "fn f(s: [][]int) void = { for (let r .. s) append(s[0], len(r): int)!; };",
        "fn f(s: [][]int) void = { for (let r .. s) free(s[0]); };",
        "fn f(s: [][]int) void = { for (let r .. s) insert(s[0][0], 1)!; };",
        "fn f(s: [][]int) void = { for (let x .. s[0]) delete(s[1]); };",
        "fn f(s: [][]int) void = { for (let x .. s[0]) append(s, s[1])!; };",
    ] {
        parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
            .unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    for (bad, msg) in [
        (
            "fn f(s: []int) void = { for (let x .. s) append(s, x)!; };",
            "cannot modify slice while iterating over it",
        ),
        (
            "fn f(s: []int) void = { for (let x .. s) insert(s[0], x)!; };",
            "cannot modify slice while iterating over it",
        ),
        (
            "fn f(s: []int) void = { for (let x .. s) delete(s[0]); };",
            "cannot delete from slice while iterating over it",
        ),
        (
            "fn f(s: []int) void = { for (let x .. s) delete(s[1..]); };",
            "cannot delete from slice while iterating over it",
        ),
        (
            "fn f(s: []int) void = { for (let x .. s) free(s); };",
            "cannot free slice while iterating over it",
        ),
        (
            "fn f(p: *[]int) void = { for (let x .. p) append(p, x)!; };",
            "cannot modify slice while iterating over it",
        ),
    ] {
        let err = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(bad);
        assert!(format!("{err}").contains(msg), "{bad}: {err}");
    }
}

/// Only the last expression of a compound expression or a case body may have
/// the type never (6.7.50.6); a yield or return there, or a never-typed
/// branch of an if, is not followed.
#[test]
fn an_expression_of_type_never_ends_its_expression_list() {
    for ok in [
        "fn f() void = { abort(); };",
        "fn f(x: int) int = { if (x > 0) return 1; return 0; };",
        "fn f(x: int) int = { let y = { if (x > 0) yield 1; yield 2; }; return y; };",
        "fn f(x: int) void = switch (x) { case 1 => abort(); case => void; };",
    ] {
        parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
            .unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    for bad in [
        "fn f() void = { abort(); abort(); };",
        "fn f() int = { return 1; return 2; };",
        "fn f(x: int) int = { let y = { yield 1; x; }; return y; };",
        "fn f(x: int) void = switch (x) { case 1 => abort(); x; case => void; };",
        "fn f(x: (int | str)) void = match (x) { case let i: int => abort(); i; case str => void; };",
        "fn f() void = for (true) { break; void; };",
    ] {
        let err = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(bad);
        assert!(
            format!("{err}").contains("type never may not be followed"),
            "{bad}: {err}"
        );
    }
}

/// `e1 op= e2` is `e1 = e1 op e2` with `e2` assignable to `e1` (6.7.47); a
/// switch value is an integer, str, bool, or rune (6.7.45.2).
#[test]
fn an_enum_value_is_assignable_as_its_storage_type() {
    let r = "type r = enum rune { A = 'a', B = 'b' };";
    let u = "type u = enum u8 { A = 7, B = 9 };";
    for ok in [
        format!("{r} fn f() rune = {{ let x: rune = r::A; return x; }};"),
        format!("{r} fn f() r = {{ let x: r = 'b'; return x; }};"),
        format!("{u} fn f() u16 = {{ let x: u16 = u::A; return x; }};"),
        format!("{u} fn f() u = {{ let x: u = 9; return x; }};"),
        "type i = enum { A = 5 }; fn f() i64 = { let x: i64 = i::A; return x; };".into(),
    ] {
        parse_and_check(&[("ok.ha", &ok)], CheckOptions::new(Target::LinuxX64))
            .unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    for bad in [
        format!("{r} fn f() u32 = {{ let x: u32 = r::A; return x; }};"),
        format!("{r} fn f(c: rune) r = {{ let x: r = c; return x; }};"),
        format!("{u} fn f() i8 = {{ let x: i8 = u::A; return x; }};"),
        "type i = enum { A = 5 }; fn f(n: int) i = { let x: i = n; return x; };".into(),
    ] {
        let err = parse_and_check(&[("bad.ha", &bad)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(&bad);
        assert!(format!("{err}").contains("not assignable"), "{bad}: {err}");
    }
}

#[test]
fn a_compound_assignment_takes_a_value_assignable_to_the_object() {
    for ok in [
        "fn f(y: i8) i64 = { let x: i64 = 1; x += y; return x; };",
        "fn f(g: f32) f64 = { let x = 0.5; x += g; return x; };",
        "fn f(b: bool) int = { let x = 1; if (b) x += return 7; return x; };",
        "type e = enum uint { A = 1, B = 2 }; fn f() e = { let x = e::A; x |= e::B; return x; };",
        "fn f() u32 = { let x: u32 = 8; x <<= -1; return x; };",
        "fn f(n: u8) u64 = { let x: u64 = 1; x <<= n; return x; };",
    ] {
        parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
            .unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    for (bad, msg) in [
        (
            "fn f(n: u64) void = { let x: u8 = 1; x <<= n; };",
            "not assignable",
        ),
        (
            "fn f(n: i32) void = { let x: u32 = 1; x <<= n; };",
            "not assignable",
        ),
        (
            "fn f(y: i64) void = { let x: i32 = 1; x += y; };",
            "not assignable",
        ),
        (
            "fn f() void = { let b = true; b &&= 1; };",
            "not assignable",
        ),
        (
            "fn f() void = { let x = 0.5; x %= 2.0; };",
            "invalid type 'f64'",
        ),
        (
            "fn f() void = { let x = 1; x &&= true; };",
            "invalid type 'int'",
        ),
        (
            "fn f(p: nullable *int) int = switch (p) { case null => yield 1; case => yield 2; };",
            "cannot switch on type",
        ),
    ] {
        let err = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(bad);
        assert!(format!("{err}").contains(msg), "{bad}: {err}");
    }
}

/// `HirExpr::for_each_child_mut` visits each child of each variant once, in
/// order: every child of the samples is a distinct constant, and `variant`
/// has no wildcard arm, so a new variant does not compile until it is added.
#[test]
fn the_hir_walker_visits_every_child_of_every_variant() {
    use crate::hare::ast::{AllocKind, BinOp, CastKind, ForKind, UnOp};
    use crate::hare::hir::{
        ConstVal, FixedAbort, HirBindDest, HirBinding, HirExpr, HirExprKind as K, HirIterTarget,
        HirMatchCase, HirSwitchCase, LocalId, ScopeId, SymId,
    };
    use crate::hare::types::TypeId;
    use alloc::boxed::Box;
    use alloc::vec::Vec;

    fn variant(k: &K) -> usize {
        match k {
            K::Const(_) => 0,
            K::GlobalRef(_) => 1,
            K::FuncRef(_) => 2,
            K::LocalRef(_) => 3,
            K::Field { .. } => 4,
            K::TupleIndex { .. } => 5,
            K::Index { .. } => 6,
            K::Slice { .. } => 7,
            K::Unary { .. } => 8,
            K::Binary { .. } => 9,
            K::Cast { .. } => 10,
            K::Assign { .. } => 11,
            K::Call { .. } => 12,
            K::ArrayLit { .. } => 13,
            K::TupleLit(_) => 14,
            K::StructLit { .. } => 15,
            K::Compound { .. } => 16,
            K::Binding(_) => 17,
            K::If { .. } => 18,
            K::IfLet { .. } => 19,
            K::For { .. } => 20,
            K::Switch { .. } => 21,
            K::Match { .. } => 22,
            K::Break { .. } => 23,
            K::Continue { .. } => 24,
            K::Yield { .. } => 25,
            K::Return { .. } => 26,
            K::Defer(_) => 27,
            K::Assert { .. } => 28,
            K::Alloc { .. } => 29,
            K::Free(_) => 30,
            K::Append { .. } => 31,
            K::Insert { .. } => 32,
            K::Delete { .. } => 33,
            K::Len(_) => 34,
            K::VaStart => 35,
            K::VaArg { .. } => 36,
            K::VaEnd(_) => 37,
        }
    }
    let next = core::cell::Cell::new(0i128);
    let e = || {
        next.set(next.get() + 1);
        HirExpr {
            loc: Default::default(),
            ty: TypeId::INT,
            kind: K::Const(ConstVal::Int(next.get())),
        }
    };
    let b = || Box::new(e());
    let s = ScopeId(0);
    let samples: Vec<K> = vec![
        K::Const(ConstVal::Void),
        K::GlobalRef(SymId(0)),
        K::FuncRef(SymId(0)),
        K::LocalRef(LocalId(0)),
        K::Field {
            obj: b(),
            offset: 0,
            auto_deref: false,
            packed: false,
        },
        K::TupleIndex {
            obj: b(),
            offset: 0,
            auto_deref: false,
            packed: false,
        },
        K::Index {
            obj: b(),
            index: b(),
            bounds_checked: false,
            packed: false,
        },
        K::Slice {
            obj: b(),
            start: Some(b()),
            end: Some(b()),
            bounds_checked: false,
        },
        K::Unary {
            op: UnOp::Neg,
            operand: b(),
        },
        K::Binary {
            op: BinOp::Add,
            lhs: b(),
            rhs: b(),
        },
        K::Cast {
            kind: CastKind::Cast,
            value: b(),
            target: TypeId::INT,
            tag: None,
            conv: None,
        },
        K::Assign {
            op: None,
            target: Some(b()),
            value: b(),
        },
        K::Call {
            callee: b(),
            args: vec![e(), e()],
        },
        K::ArrayLit {
            elems: vec![e(), e()],
            expand: false,
        },
        K::TupleLit(vec![(0, e()), (8, e())]),
        K::StructLit {
            fields: vec![(0, e()), (8, e())],
            autofill_zero: false,
        },
        K::Compound {
            scope: s,
            stmts: vec![e(), e()],
        },
        K::Binding(vec![
            HirBinding {
                dest: HirBindDest::Discard,
                init: e(),
            },
            HirBinding {
                dest: HirBindDest::Discard,
                init: e(),
            },
        ]),
        K::If {
            cond: b(),
            then_br: b(),
            else_br: Some(b()),
        },
        K::IfLet {
            local: None,
            expected_ty: TypeId::INT,
            tag: None,
            init: b(),
            then_br: b(),
            else_br: Some(b()),
        },
        K::For {
            scope: s,
            kind: ForKind::EachValue,
            bindings: Some(b()),
            iter_target: Some(HirIterTarget {
                dest: HirBindDest::Discard,
                elem_ty: TypeId::INT,
                source: b(),
                bind: Some(b()),
                done_tag: None,
                elem_tag: None,
            }),
            cond: Some(b()),
            afterthought: Some(b()),
            body: b(),
            else_br: Some(b()),
        },
        K::Switch {
            scope: s,
            value: b(),
            cases: vec![
                HirSwitchCase {
                    options: Vec::new(),
                    body: e(),
                },
                HirSwitchCase {
                    options: Vec::new(),
                    body: e(),
                },
            ],
        },
        K::Match {
            scope: s,
            value: b(),
            cases: vec![
                HirMatchCase {
                    local: None,
                    ty: None,
                    tag: None,
                    body: e(),
                },
                HirMatchCase {
                    local: None,
                    ty: None,
                    tag: None,
                    body: e(),
                },
            ],
        },
        K::Break {
            target: s,
            value: Some(b()),
        },
        K::Continue { target: s },
        K::Yield {
            target: s,
            value: Some(b()),
        },
        K::Return { value: Some(b()) },
        K::Defer(b()),
        K::Assert {
            cond: Some(b()),
            message: Some(b()),
            fixed: FixedAbort::Unreachable,
        },
        K::Alloc {
            kind: AllocKind::Object,
            init: b(),
            cap: Some(b()),
            expand_len: false,
        },
        K::Free(b()),
        K::Append {
            object: b(),
            value: b(),
            length: Some(b()),
            is_static: false,
            is_multi: false,
        },
        K::Insert {
            object: b(),
            index: b(),
            value: b(),
            length: Some(b()),
            is_static: false,
            is_multi: false,
        },
        K::Delete {
            expr: b(),
            is_static: false,
        },
        K::Len(b()),
        K::VaStart,
        K::VaArg { ap: b() },
        K::VaEnd(b()),
    ];
    let mut covered = [false; 38];
    let mut seen = Vec::new();
    for kind in samples {
        covered[variant(&kind)] = true;
        let mut node = HirExpr {
            loc: Default::default(),
            ty: TypeId::INT,
            kind,
        };
        node.for_each_child_mut(&mut |c| match c.kind {
            K::Const(ConstVal::Int(n)) => seen.push(n),
            _ => panic!("a child that is not a sample constant"),
        });
    }
    assert!(covered.iter().all(|&c| c), "a variant has no sample");
    assert_eq!(seen, (1..=next.get()).collect::<Vec<_>>());
}

/// A member access records whether it may be misaligned: a member of a packed
/// struct, of a less aligned container, or of such a member, not through a pointer.
#[test]
fn an_access_records_whether_it_may_be_misaligned() {
    use crate::hare::hir::{HirExpr, HirExprKind as K};
    use alloc::vec::Vec;
    let src = "\
type pk = struct @packed { a: u8, x: u32, arr: [2]u32, n: nest };
type nest = struct { y: u64 };
type pl = struct { a: u8, x: u32 };
fn f1(p: pk) u32 = p.x;
fn f2(p: pk) u32 = p.arr[1];
fn f3(p: pk) u64 = p.n.y;
fn f4(p: *pk) u32 = p.x;
fn f5(p: pl) u32 = p.x;
fn f6(q: *pk) u64 = { let r = &q.n; yield r.y; };
fn f7(t: (u8, u32)) u32 = t.1;
fn f8(a: [2]pl) u32 = a[1].x;
";
    fn visit(e: &mut HirExpr, out: &mut Vec<bool>) {
        if matches!(
            e.kind,
            K::Field { .. } | K::TupleIndex { .. } | K::Index { .. }
        ) {
            out.push(e.is_packed());
        }
        e.for_each_child_mut(&mut |c| visit(c, out));
    }
    let (mut unit, _) = parse_and_check(&[("p.ha", src)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
    let got: Vec<Vec<bool>> = unit
        .funcs
        .iter_mut()
        .map(|f| {
            let mut out = Vec::new();
            visit(&mut f.body, &mut out);
            out
        })
        .collect();
    let want = [
        vec![true],
        vec![true, true],
        vec![true, true],
        vec![true],
        vec![false],
        vec![true, false],
        vec![false],
        vec![false, false],
    ];
    assert_eq!(got, want);
}

/// A type test or match case records the members it reaches in a tagged union:
/// one, one within another, or those a case that is a tagged union holds.
#[test]
fn a_type_test_records_the_members_it_reaches() {
    use crate::hare::ast::CastKind;
    use crate::hare::hir::{HirExpr, HirExprKind as K};
    use crate::hare::types::{CaseMember, TagPath, TypeStore};
    use alloc::vec::Vec;
    let src = "\
type ab = (int | str);
type nest = (ab | void | f64);
type deep = (nest | u8);
type pv = (int | f64 | void);
fn t1(x: nest) bool = x is int;
fn t2(x: nest) bool = x is (void | f64);
fn t3(x: deep) bool = x is str;
fn t4(x: deep) bool = x is (void | f64);
fn t5(x: *pv) bool = x is *int;
fn t6(x: *pv) bool = x is *pv;
fn t7(x: nest) int = match (x) { case ab => yield 1; case => yield 0; };
";
    fn members(ts: &TypeStore, ms: &[CaseMember]) -> String {
        let mut v: Vec<String> = (ms.iter())
            .map(|c| match c {
                CaseMember::Is(m) => ts.format_type(*m),
                CaseMember::Holds(m, inner) => {
                    format!("{} {{{}}}", ts.format_type(*m), members(ts, inner))
                }
            })
            .collect();
        v.sort();
        v.join(", ")
    }
    fn show(ts: &TypeStore, p: Option<&TagPath>) -> String {
        match p {
            None => "-".into(),
            Some(TagPath::Member(m)) => ts.format_type(*m),
            Some(TagPath::Within(m, inner)) => {
                format!("{} > {}", ts.format_type(*m), show(ts, Some(inner)))
            }
            Some(TagPath::Any(ms)) => format!("{{{}}}", members(ts, ms)),
        }
    }
    fn visit(e: &mut HirExpr, out: &mut Vec<Option<TagPath>>) {
        match &e.kind {
            K::Cast {
                kind: CastKind::Test,
                tag,
                ..
            } => out.push(tag.clone()),
            K::Match { cases, .. } => out.extend(cases.iter().map(|c| c.tag.clone())),
            _ => {}
        }
        e.for_each_child_mut(&mut |c| visit(c, out));
    }
    let (mut unit, _) = parse_and_check(&[("t.ha", src)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut paths = Vec::new();
    for f in &mut unit.funcs {
        visit(&mut f.body, &mut paths);
    }
    let got: Vec<String> = paths
        .iter()
        .map(|p| show(&unit.types, p.as_ref()))
        .collect();
    let want = [
        "ab > int",
        "{f64, void}",
        "nest > ab > str",
        "{nest {f64, void}}",
        "int",
        "-",
        "ab",
        "-",
    ];
    assert_eq!(got, want);
}

/// A for loop whose condition evaluates to true as a constant has type never
/// unless it breaks.
#[test]
fn a_loop_whose_condition_is_constant_true_never_ends() {
    for ok in [
        "fn f(n: int) int = { for (!false) { if (n > 3) return n; }; };",
        "def T = true; fn f(n: int) int = { for (T && 1 < 2) { if (n > 3) return n; }; };",
        "fn f(n: int) int = { let i = 0; for (!false) { i += 1; if (i > n) break; }; return i; };",
    ] {
        parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
            .unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    let bad = "fn f(n: int) int = { for (!false) { if (n > 3) break; }; };";
    let err = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
        .map(|_| ())
        .expect_err(bad);
    assert!(format!("{err}").contains("not assignable"), "{bad}: {err}");
}

/// A flexible constant casts as its promotion to the target (6.7.36.7), a
/// flexible integer to a float or rune and a flexible float to an integer
/// through its default type; a negated flexible integer stays within a
/// flexible integer's range (6.7.35.3).
#[test]
fn a_flexible_constant_casts_as_its_promotion() {
    for ok in [
        "fn f() u32 = -1: u32;",
        "fn f() f64 = 1: f64;",
        "fn f() rune = 65: rune;",
        "fn f() int = 2.5: int;",
        "fn f() (u8 | str) = 5: (u8 | str);",
        "fn f() u64 = 18446744073709551615: u64;",
        "fn f() i64 = -(9223372036854775808);",
    ] {
        parse_and_check(&[("ok.ha", ok)], CheckOptions::new(Target::LinuxX64))
            .unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    for (bad, msg) in [
        ("fn f() u32 = 5000000001: u32;", "cannot cast"),
        ("fn f() u8 = 256: u8;", "cannot cast"),
        ("fn f() i64 = 9223372036854775808: i64;", "cannot cast"),
        ("fn f() u8 = '\\u1234': u8;", "cannot cast"),
        (
            "fn f() void = { let x = -18446744073709551615; };",
            "negation overflow",
        ),
    ] {
        let err = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(bad);
        assert!(format!("{err}").contains(msg), "{bad}: {err}");
    }
}

/// `@defined` and an access search the same scopes, command-line definitions
/// included, and `@defined` resolves no declaration: a definition that the
/// type it tests depends on is not a cycle.
#[test]
fn defined_and_access_search_the_same_scopes() {
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    opts.defines = vec![String::from("foo::X: int = 3"), String::from("Y: int = 4")];
    let src = "\
def D: [2]bool = [@defined(T::P), @defined(B::Q)];
type T = [len(D)]int;
type B = A;
type A = E;
type E = enum { P = 2, Q };
def G: [3]bool = [@defined(F::R), @defined(F::S), @defined(T)];
type F = enum { R = len(G): int };
fn f(l: int) void = {
\tstatic assert(@defined(l) && @defined(f) && @defined(E::P) && E::P: int == 2);
\tstatic assert(@defined(B::Q) && B::Q: int == 3 && !@defined(B::Z));
\tstatic assert(@defined(foo::X) && foo::X == 3 && @defined(Y) && Y == 4);
\tstatic assert(!D[0] && D[1] && G[0] && !G[1] && G[2] && F::R: int == 3);
\tstatic assert(!@defined(nothing) && !@defined(foo::nothing) && !@defined(T::P));
};
";
    parse_and_check(&[("d.ha", src)], opts).expect("check");
}

/// A block's type reduces the types of the values yielded to it; its type
/// hint types those values but is not its result type (6.7.50.2, 6.7.50.8),
/// unlike that of an if, for, switch, or match.
#[test]
fn a_block_type_reduces_its_yields_without_its_hint() {
    let opts = || {
        let mut o = CheckOptions::new(Target::LinuxX64);
        o.read_env_tds = false;
        o
    };
    for ok in [
        "fn f(c: bool) void = { let x: (u8 | str) = { if (c) yield 3u8; yield \"a\"; }; };",
        "fn f() void = { let x: (u8 | str) = { yield 3; }; };",
        "fn f() void = { let x: []u8 = { yield []; }; };",
        "fn f() void = { let x: u16 = { yield 5u8; }; };",
        "fn f(c: bool) void = { let x: (u8 | str) = if (c) { yield 3; } else { yield \"a\"; }; };",
        "fn f(c: bool) void = { let x: (u8 | str) = for (true) { if (c) break 3; break \"a\"; }; };",
    ] {
        parse_and_check(&[("ok.ha", ok)], opts()).unwrap_or_else(|e| panic!("{ok}: {e}"));
    }
    for bad in [
        "fn f(c: bool) void = { let x: (u8 | str) = { if (c) yield 3; yield \"a\"; }; };",
        "fn f(c: bool) void = { let x: u16 = { if (c) yield 1u8; yield 2u16; }; };",
        "fn f(c: bool) void = { let x: (u8 | str) = :o { if (c) { yield :o, 3; }; yield :o, \"a\"; }; };",
        "fn r(c: bool) (u8 | str) = { if (c) yield 3; yield \"a\"; };",
    ] {
        let err = parse_and_check(&[("bad.ha", bad)], opts())
            .map(|_| ())
            .expect_err(bad);
        assert!(format!("{err}").contains("not assignable"), "{bad}: {err}");
    }
}

/// A tagged branch value whose members the result type reduction (6.10) takes into
/// the construct's type converts member by member, each to its image there.
#[test]
fn a_branch_value_records_each_members_image_in_its_reduced_type() {
    use crate::hare::hir::{HirExpr, HirExprKind as K};
    use crate::hare::types::{TagConv, TypeStore};
    use alloc::vec::Vec;
    let src = "\
type ab = (int | str);
fn f(c: bool, a: (*int | void), b: nullable *int) void = { let r = if (c) a else b; };
fn g(c: bool, x: (ab | *int), y: nullable *int) void = { let r = if (c) x else y; };
fn h(x: (*int | nullable *int | void)) void = {
\tlet y = match (x) { case let p: (*int | nullable *int) => yield p; case void => abort(); };
};
";
    fn visit(ts: &TypeStore, e: &mut HirExpr, out: &mut Vec<String>) {
        if let K::Cast {
            conv: Some(TagConv::Remap(pairs)),
            ..
        } = &e.kind
        {
            let mut v: Vec<String> = (pairs.iter())
                .map(|&(m, t)| format!("{} -> {}", ts.format_type(m), ts.format_type(t)))
                .collect();
            v.sort();
            out.push(v.join(", "));
        }
        e.for_each_child_mut(&mut |c| visit(ts, c, out));
    }
    let (mut unit, _) = parse_and_check(&[("t.ha", src)], CheckOptions::new(Target::LinuxX64))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut got = Vec::new();
    for f in &mut unit.funcs {
        visit(&unit.types, &mut f.body, &mut got);
    }
    let want = [
        "*int -> nullable *int, void -> void",
        "*int -> nullable *int, ab -> ab",
        "*int -> nullable *int, nullable *int -> nullable *int",
    ];
    assert_eq!(got, want);
}

/// Shift operands of different signedness do not promote (6.8.4), so the
/// shift is refused, as in harec 0.26.3.
#[test]
fn a_shift_of_operands_of_different_signedness_is_refused() {
    for (l, r) in [("i8", "u8"), ("u32", "i32"), ("u8", "int")] {
        let src = format!("fn f(x: {l}, n: {r}) void = {{ let y = x << n; }};\n");
        let err = parse_and_check(&[("t.ha", &src)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(&src);
        assert!(
            format!("{err}").contains(&format!("incompatible operand types '{l}' and '{r}'")),
            "{src}: {err}"
        );
    }
}

/// An if expression is outside the translation compatible subset (6.9.1), with or
/// without a branch that the result type reduction converts member by member.
#[test]
fn an_if_expression_in_a_global_initializer_is_refused() {
    let srcs = [
        "def A: (*int | void) = void;\ndef B: nullable *int = null;\n\
         let r: (void | nullable *int) = if (true) A else B;\n",
        "def A: (int | void) = 5;\ndef B: u8 = 2;\n\
         let r: (int | void | u8) = if (true) A else B;\n",
    ];
    for src in srcs {
        let err = parse_and_check(&[("t.ha", src)], CheckOptions::new(Target::LinuxX64))
            .map(|_| ())
            .expect_err(src);
        assert!(
            format!("{err}").contains("cannot be evaluated at compile time"),
            "{src}: {err}"
        );
    }
}

/// A type test on a nullable pointer names null or a pointer to the same
/// type (specification 6.7.36.14).
#[test]
fn a_nullable_pointer_type_test_names_its_referent() {
    for bad in [
        "fn f(p: nullable *int) bool = p is *u8;",
        "fn f(p: nullable *int) bool = p is nullable *u8;",
        "fn f(p: nullable *int) nullable *u8 = p as nullable *u8;",
    ] {
        let Err(err) = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
        else {
            panic!("{bad}: accepted");
        };
        assert!(format!("{err}").contains("invalid type"), "{bad}: {err}");
    }
}

/// A constant takes a hint's type only where a hint reaches it: a binding
/// without a type gives none, a block reduces its yields' types without
/// the hint (specification 6.7.50.8), a float literal is flexible whatever
/// the hint (6.7.6), and a constant outside the hint's range keeps its
/// default type.
#[test]
fn a_constant_without_a_hint_keeps_its_default_type() {
    for (bad, msg) in [
        (
            "fn f(r: i32) u32 = { const x = if (r < 0) 0 else r; return x: u32; };",
            "'(i32 | int)'",
        ),
        (
            "fn f(r: i32) i32 = { const x = if (r < 0) 0 else r; return x; };",
            "'(i32 | int)'",
        ),
        (
            "fn f(r: i32) u32 = (if (r < 0) 5000000000 else r): u32;",
            "cannot cast '(i32 | i64)' to 'u32'",
        ),
        (
            "fn f(c: bool, v: f64) bool = (:l { if (c) yield :l, 0.5; yield v; }) is f32;",
            "invalid type test",
        ),
    ] {
        let Err(err) = parse_and_check(&[("bad.ha", bad)], CheckOptions::new(Target::LinuxX64))
        else {
            panic!("{bad}: accepted");
        };
        assert!(format!("{err}").contains(msg), "{bad}: {err}");
    }
}
