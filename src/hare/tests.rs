//! Comprehensive unit, negative, execution (VM + native JIT), and cross-target ELF64 tests
//! for the Hare frontend.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::{NativeOptions, Target, Vm, jit_run_with_options};

use super::parse::Parser;
use super::{CheckOptions, compile, compile_source, parse_and_check};

fn run_vm_and_jit(src: &str, expected: i64) {
    let target = Target::host();
    let mut prog = compile_source(src, target).expect("compile hare");
    if let Some(sym) = prog
        .symbols
        .iter()
        .find(|s| s.defined_here && s.name == "test_main")
    {
        prog.entry_pc = sym.val as usize;
        prog.entry_name = Some(sym.name.clone());
    }

    let vm_rc = Vm::new(prog.clone()).run().expect("vm run");
    assert_eq!(vm_rc, expected, "VM mismatch");

    let opt_levels: &[bool] = if cfg!(feature = "optimizer") {
        &[false, true]
    } else {
        &[false]
    };
    for &opt in opt_levels {
        let nopts = NativeOptions {
            optimize: opt,
            verify_ssa: true,
            ..NativeOptions::default()
        };
        let mut diags = Vec::new();
        let jit_rc = jit_run_with_options(&prog, &[], nopts, &mut |d| {
            diags.push(format!("{d}"));
        })
        .unwrap_or_else(|e| panic!("JIT (opt={opt}) failed: {e} (diags={diags:?})"));
        assert_eq!(
            i64::from(jit_rc),
            expected,
            "JIT (opt={opt}) mismatch (diags={diags:?})"
        );
    }
}

/// Minimal pure-Hare runtime (bump allocator + memcpy/memmove/strcmp/ensure/unensure/abort)
/// so standalone Hare programs exercising alloc/append/insert/delete/str==/assert run
/// directly in both `badc::Vm` and native JIT without external libraries.
const MINI_RT: &str = r#"
let _rt_heap: [4096]u8 = [0...];
let _rt_bump: size = 0z;
let _rt_aborts: int = 0;

export @symbol("rt.abort_fixed") fn _rt_abort_fixed(p: *str, l: u64, c: u64, r: u64) void = {
    _ = p; _ = l; _ = c; _ = r;
    _rt_aborts += 1;
};

export @symbol("rt.abort") fn _rt_abort(p: *str, l: u64, c: u64, msg: str) void = {
    _ = p; _ = l; _ = c; _ = msg;
    _rt_aborts += 1;
};

export @symbol("rt.memcpy") fn _rt_memcpy(dst: *opaque, src: *opaque, amt: size) void = {
    let d = dst: *[*]u8, s = src: *[*]u8;
    for (let i = 0z; i < amt; i += 1) d[i] = s[i];
};

export @symbol("rt.memmove") fn _rt_memmove(dst: *opaque, src: *opaque, amt: size) void = {
    let d = dst: *[*]u8, s = src: *[*]u8;
    if ((dst: uintptr) < (src: uintptr)) {
        for (let i = 0z; i < amt; i += 1) d[i] = s[i];
    } else {
        for (let i = amt; i > 0; i -= 1) d[i - 1] = s[i - 1];
    };
};

export @symbol("rt.memset") fn _rt_memset(dst: *opaque, val: u8, amt: size) void = {
    let d = dst: *[*]u8;
    for (let i = 0z; i < amt; i += 1) d[i] = val;
};

export @symbol("rt.strcmp") fn _rt_strcmp(a: str, b: str) bool = {
    if (len(a) != len(b)) return false;
    let ap = *(&a: **[*]u8), bp = *(&b: **[*]u8);
    for (let i = 0z; i < len(a); i += 1) {
        if (ap[i] != bp[i]) return false;
    };
    return true;
};

export @symbol("rt.malloc") fn _rt_malloc(n: size) nullable *opaque = {
    if (n == 0) return null;
    let aligned = (n + 7z) & ~7z;
    if (_rt_bump + aligned > len(_rt_heap)) return null;
    let p = &_rt_heap[_rt_bump]: *opaque;
    _rt_bump += aligned;
    return p;
};

export @symbol("rt.free") fn _rt_free(p: nullable *opaque) void = {
    _ = p;
};

export type _rt_slice = struct {
    data: nullable *opaque,
    length: size,
    capacity: size,
};

export @symbol("rt.ensure") fn _rt_ensure(s: *_rt_slice, membsz: size) bool = {
    if (s.capacity >= s.length) return true;
    let new_cap = if (s.capacity == 0) s.length else s.capacity * 2;
    for (new_cap < s.length) new_cap *= 2;
    let new_p = _rt_malloc(new_cap * membsz);
    if (new_p == null) return false;
    if (s.data != null && s.capacity > 0) {
        _rt_memcpy(new_p: *opaque, s.data: *opaque, s.capacity * membsz);
    };
    s.data = new_p;
    s.capacity = new_cap;
    return true;
};

export @symbol("rt.unensure") fn _rt_unensure(s: *_rt_slice, membsz: size) void = {
    _ = s; _ = membsz;
};
"#;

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
fn executes_core_language_features_in_vm_and_jit() {
    let src = format!(
        "{MINI_RT}\n{}",
        r#"
type point = struct { x: int, y: int };
type big = struct { a: i64, b: i64, c: i64, d: i64 };
type err_neg = !void;
type color = enum u8 { RED = 1, GREEN = 2, BLUE = 5 };

let g_acc: int = 10;

@init fn bump_init() void = {
    g_acc += 5;
};

fn add_pts(a: point, b: point) point = point { x = a.x + b.x, y = a.y + b.y };

fn make_big(v: i64) big = big { a = v, b = v + 1, c = v + 2, d = v + 3 };
fn sum_big(x: big) i64 = x.a + x.b + x.c + x.d;

fn checked_div(a: int, b: int) (int | err_neg) = {
    if (b <= 0) return err_neg;
    return a / b;
};

fn sum_slice(xs: []int) int = {
    let total = 0;
    for (let x .. xs) total += x;
    return total;
};

fn defer_test() int = {
    let x = 1;
    {
        defer x += 10;
        defer x *= 3;
        x += 1;
    };
    return x;
};

fn vararg_sum(nums: int...) int = {
    let s = 0;
    for (let n .. nums) s += n;
    return s;
};

fn compute() (int | err_neg) = {
    let p = add_pts(point { x = 3, y = 4 }, point { x = 5, y = 6 });
    let d = checked_div(p.x + p.y, 2)?;
    let arr = [1, 2, 3, 4];
    let s = sum_slice(arr[1..]);
    let tup = (10, 20);
    let (t0, t1) = tup;
    let sw = switch (color::BLUE) {
    case color::RED => yield 100;
    case color::GREEN => yield 200;
    case color::BLUE => yield 5;
    };
    let u: (int | str | void) = 7;
    let m = match (u) {
    case let n: int => yield n * 2;
    case str => yield 0;
    case void => yield 1;
    };
    let il = if (let n: int = u) n else 0;
    let lp = for (let i = 0; i < 5; i += 1) {
        if (i == 3) break 4;
    } else 0;
    // sum_big(make_big(1)) = 1+2+3+4 = 10
    let bsum = sum_big(make_big(1)): int;
    return g_acc + d + s + t0 + t1 + sw + m + il + lp + defer_test() + vararg_sum(1, 2, 3) + bsum;
};

export fn test_main() int = {
    match (compute()) {
    case let n: int => return n;
    case err_neg => return -1;
    };
};
export fn main() void = { _ = test_main(); };
"#
    );
    // 115 + 10 = 125
    run_vm_and_jit(&src, 125);
}

#[test]
fn executes_alloc_append_insert_delete_strings_floats_and_iterators() {
    let src = format!(
        "{MINI_RT}\n{}",
        r#"
type base = struct { x: int };
type derived = struct { base, y: int };
type box_u = union { i: u32, bytes: [4]u8 };

let iter_state: int = 0;
fn next_item() (int | done) = {
    if (iter_state >= 4) return done;
    let v = iter_state;
    iter_state += 1;
    return v;
};

fn bump_static() int = {
    static let (a, b) = (1, 2);
    a += 1;
    b += 2;
    return a + b;
};

fn add_f64(a: f64, b: f32) f64 = a + b: f64;

export fn test_main() int = {
    // 1. Dynamic slice alloc + append + insert + delete + free
    let xs: []int = alloc([10, 40])!;
    defer free(xs);
    append(xs, 50)!;
    insert(xs[1], [20, 30]...)!;
    // xs = [10, 20, 30, 40, 50]
    assert(len(xs) == 5);
    assert(xs[0] == 10 && xs[1] == 20 && xs[2] == 30 && xs[3] == 40 && xs[4] == 50);
    delete(xs[2]);
    // xs = [10, 20, 40, 50]
    assert(len(xs) == 4 && xs[2] == 40);
    // Slice element copy assignment
    xs[1..3] = [2, 4];
    assert(xs[1] == 2 && xs[2] == 4);

    // 2. Strings + switch on str
    let greet = "hello" " " "hare";
    assert(greet == "hello hare");
    assert(greet != "world");
    let sw = switch (greet) {
    case "world" => yield 0;
    case "hello hare" => yield 7;
    case => yield 99;
    };
    assert(sw == 7);

    // 3. Embedded struct + pointer subtyping + union
    let d = derived { x = 11, y = 22 };
    let bp: *base = &d;
    assert(bp.x == 11);
    let u = box_u { i = 0x01020304u32 };
    assert(u.bytes[0] == 4u8 || u.bytes[0] == 1u8);

    // 4. Floats + wrapping narrow arithmetic + shifts
    let f = add_f64(1.5, 2.5f32);
    assert(f == 4.0);
    assert(0xFFu8 << 8u8 == 0u8);
    assert(0xFFu8 << 8u16 == 0xFF00u16);
    assert(0xFFu8 << 32u32 == 0xFFu32);

    // 5. Pointer-to-tagged-union match and `is`/`as`
    let tv: (int | void) = 10;
    assert(&tv is *int);
    match (&tv) {
    case let p: *int => *p += 5;
    case void => abort();
    };
    assert(tv as int == 15);

    // 6. Iterator for-loop `for (let v => next_item())`
    let isum = 0;
    for (let v => next_item()) isum += v;
    assert(isum == 6); // 0+1+2+3

    // 7. Static tuple unpacking across calls
    let s1 = bump_static(); // (2, 4) -> 6
    let s2 = bump_static(); // (3, 6) -> 9
    assert(s1 == 6 && s2 == 9);

    // 8. Function pointer with default args + multi-level auto-deref
    let fn_def: *fn(x: int = 13) int = &id_def;
    let fp = &fn_def;
    let fpp = &fp;
    assert(fpp() == 13 && fpp(5) == 5);

    assert(_rt_aborts == 0);
    return if (_rt_aborts == 0) 42 else -1;
};

export fn main() void = { _ = test_main(); };

fn id_def(x: int = 13) int = x;
"#
    );
    run_vm_and_jit(&src, 42);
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
fn round_trips_multi_module_typedefs_and_defines() {
    let mod_src = r#"
export type pair = struct { a: int, b: int };
export def SCALE: int = 2;
export fn combine(p: pair, bonus: int = 1) int = (p.a + p.b) * SCALE + bonus;
"#;
    let mut m_opts = CheckOptions::new(Target::LinuxX64);
    m_opts.ns = vec![String::from("calc")];
    m_opts.read_env_tds = false;
    m_opts.defines = vec![String::from("calc::SCALE: int = 5")];
    let (_, calc_td) = parse_and_check(&[("calc.ha", mod_src)], m_opts).expect("check calc");
    assert!(calc_td.contains("export def calc::SCALE: int = 5;"));

    // Unqualified `-D SCALE` must not leak into `-N calc`.
    let mut leak_opts = CheckOptions::new(Target::LinuxX64);
    leak_opts.ns = vec![String::from("calc")];
    leak_opts.read_env_tds = false;
    leak_opts.defines = vec![String::from("SCALE: int = 99")];
    let (_, leak_td) = parse_and_check(&[("calc.ha", mod_src)], leak_opts).expect("no leak");
    assert!(leak_td.contains("export def calc::SCALE: int = 2;"));

    let main_src = r#"
use calc;
export fn main() void = {
    static assert(calc::SCALE == 5);
    let p = calc::pair { a = 2, b = 3 };
    assert(calc::combine(p) == 26);
};
"#;
    let mut main_opts = CheckOptions::new(Target::LinuxX64);
    main_opts.read_env_tds = false;
    main_opts.module_tds.insert(String::from("calc"), calc_td);
    let out = compile(&[("main.ha", main_src)], main_opts).expect("compile main");
    assert!(out.program.entry_pc != 0);
}

#[test]
fn executes_parity_regressions_in_vm_and_jit() {
    let src = format!(
        "{MINI_RT}\n{}",
        r#"
// 1. Nested error-wrapped tagged union.
type err_a = !void;
type err_b = !void;
type combined_err = !(err_a | err_b);

fn make_err_a() (void | err_a) = err_a;
fn make_combined(flag: bool) (void | combined_err) = {
    if (flag) {
        make_err_a()?;
    };
    return void;
};

// 2. Void-alias nested tagged union + flexible rune coercion.
type tok_end = void;
type tok_star = void;
type token = (rune | tok_end | tok_star);
type tok_invalid = !void;

fn next_tok(k: int) (token | tok_invalid) = {
    if (k == 0) return tok_end;
    if (k == 1) return if (true) '\\' else 'x';
    return 'a';
};

// 3. `for (let x => ...)` with `done` alias.
type my_eof = done;
let eof_idx: int = 0;
fn next_eof() (int | my_eof) = {
    if (eof_idx >= 3) return my_eof;
    let v = eof_idx + 10;
    eof_idx += 1;
    return v;
};

// 4. Compile-time expandable array cast to bounded array and slice.
type key_case = struct { key: []u8, tag: [4]u8 };
const KEY_CASES: []key_case = [
    key_case {
        key = [0x5au8...]: [16]u8,
        tag = [1u8, 2u8...],
    },
];

// 5. Large array (> 64 bytes) inside struct returned from inlined helper.
type big_sponge = struct {
    rate: size,
    ds: u8,
    s: [25]u64,
    pos: size,
};

type big_hash = struct {
    sz: size,
    e: big_sponge,
};

fn init_big_hash(sz: size, rate: size) big_hash = {
    return big_hash {
        sz = sz,
        e = big_sponge {
            rate = rate,
            ds = 6u8,
            s = [0u64...],
            pos = 0z,
        },
    };
};

fn make_big_hash() big_hash = init_big_hash(32z, 136z);

// 6. Fresh default slice argument per invocation.
fn bump_default(s: []int = [1, 2]) int = {
    s[0] += 10;
    return s[0] + s[1];
};

// 7. Superset/subset tagged union narrowing/widening cast.
fn narrow_tagged(x: (size | int | void)) (size | void) = {
    return x: (size | void);
};

// 8. C variadic `vastart` / `vaarg`.
fn sum_var(n: int, ...) int = {
    let ap = vastart();
    defer vaend(ap);
    let acc = 0;
    for (let i = 0; i < n; i += 1) {
        acc += vaarg(ap, int);
    };
    return acc;
};

export fn test_main() int = {
    // 1. Nested error tagged union
    assert(make_combined(false) is void);
    assert(make_combined(true) is err_a);
    assert(!(make_combined(true) is void));

    // 2. Void-alias nested tagged union + flexible rune coercion
    let t0 = next_tok(0)!;
    assert(t0 is tok_end);
    let t1 = next_tok(1)!;
    assert(t1 is rune && (t1 as rune) == '\\');

    // 3. `done` alias iterator
    let esum = 0;
    for (let v => next_eof()) esum += v;
    assert(esum == 33); // 10 + 11 + 12

    // 4. Const expandable array cast to slice
    assert(len(KEY_CASES[0].key) == 16);
    assert(KEY_CASES[0].key[0] == 0x5au8 && KEY_CASES[0].key[15] == 0x5au8);
    assert(KEY_CASES[0].tag[0] == 1u8 && KEY_CASES[0].tag[3] == 2u8);

    // 5. Large inlined aggregate return at -O
    let h = make_big_hash();
    assert(h.sz == 32z && h.e.rate == 136z && h.e.ds == 6u8 && h.e.pos == 0z);
    for (let i = 0z; i < 25z; i += 1) {
        assert(h.e.s[i] == 0u64);
    };

    // 6. Fresh default slice argument on every call
    assert(bump_default() == 13);
    assert(bump_default() == 13);

    // 7. Tagged union subset cast + slice expandable assignment
    let n = narrow_tagged(7z);
    assert(n is size && (n as size) == 7z);
    let buf: [4]int = [0...];
    buf[..] = [3, 5...];
    assert(buf[0] == 3 && buf[1] == 5 && buf[3] == 5);

    // 8. C variadic vaarg
    assert(sum_var(3, 10, 20, 30) == 60);

    assert(_rt_aborts == 0);
    return if (_rt_aborts == 0) 77 else -1;
};

export fn main() void = { _ = test_main(); };
"#
    );
    run_vm_and_jit(&src, 77);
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
        hir.types.hash_of(super::types::TypeId::INT),
        hir.types.hash_of(super::types::TypeId::I32)
    );
    assert_ne!(
        hir.types.hash_of(super::types::TypeId::VOID),
        hir.types.hash_of(super::types::TypeId::DONE)
    );
}

#[test]
fn extern_globals_keep_unmangled_link_name_and_tls_splits_tdata_tbss() {
    let src = r#"
let stack_buf: [16]u8;
const init_tbl: [4]i64 = [0...];
@threadlocal let tls_init: i64 = 12345;
@threadlocal let tls_zero: i64 = 0;

export fn probe() i64 = {
    let p = &stack_buf[0];
    let _ = p;
    return init_tbl[0] + tls_init + tls_zero;
};
"#;
    let mut opts = CheckOptions::new(Target::LinuxAarch64);
    opts.read_env_tds = false;
    opts.ns = vec![String::from("pkg")];
    let (hir, _) = parse_and_check(&[("tls.ha", src)], opts).expect("check");
    let sym = hir
        .symbols
        .iter()
        .find(|s| s.ident.0.last().map(String::as_str) == Some("stack_buf"))
        .expect("stack_buf sym");
    assert_eq!(sym.link_name, "pkg.stack_buf");

    let prog = super::lower::lower_unit(&hir, Target::LinuxAarch64);
    let tbl_sym = prog
        .symbols
        .iter()
        .find(|s| s.name.contains("init_tbl"))
        .expect("init_tbl c5 sym");
    assert!(
        !tbl_sym.storage_is_const,
        "Hare const globals live in writable .data so @init may initialize them via &g"
    );
    assert_eq!(prog.tls_init_size, 8, "only non-zero TLS lives in .tdata");
    assert_eq!(prog.tls_data.len(), 16, ".tdata (8B) + .tbss (8B) = 16B");
}

#[cfg(feature = "full")]
#[test]
fn linux_elf_objects_emit_only_hare_init_fini_arrays() {
    use crate::{OutputKind, emit_native_with_options};

    let src = r#"
let counter: int = 0;
@init fn my_init() void = { counter += 1; };
@fini fn my_fini() void = { counter -= 1; };
export fn main() void = { _ = counter; };
"#;
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let out = compile(&[("initfini.ha", src)], opts).expect("compile");
        assert!(
            out.program.init_funcs.is_empty(),
            "{target:?}: Linux ELF relocatable must not also populate .init_array/.fini_array"
        );
        let bytes = emit_native_with_options(
            &out.program,
            target,
            NativeOptions {
                output_kind: OutputKind::Relocatable,
                verify_ssa: true,
                ..NativeOptions::default()
            },
        )
        .expect("emit elf64 .o");
        assert_eq!(&bytes[0..4], b"\x7fELF");
        // Parse ELF64 section header names and verify only `.data.hare_*_array` exist.
        let shoff = u64::from_le_bytes(bytes[40..48].try_into().unwrap()) as usize;
        let shentsize = u16::from_le_bytes(bytes[58..60].try_into().unwrap()) as usize;
        let shnum = u16::from_le_bytes(bytes[60..62].try_into().unwrap()) as usize;
        let shstrndx = u16::from_le_bytes(bytes[62..64].try_into().unwrap()) as usize;
        let str_sh = shoff + shstrndx * shentsize;
        let str_off =
            u64::from_le_bytes(bytes[str_sh + 24..str_sh + 32].try_into().unwrap()) as usize;
        let str_sz =
            u64::from_le_bytes(bytes[str_sh + 32..str_sh + 40].try_into().unwrap()) as usize;
        let strtab = &bytes[str_off..str_off + str_sz];
        let mut names = Vec::new();
        for i in 0..shnum {
            let sh = shoff + i * shentsize;
            let noff = u32::from_le_bytes(bytes[sh..sh + 4].try_into().unwrap()) as usize;
            let end = strtab[noff..].iter().position(|&b| b == 0).unwrap_or(0);
            names.push(String::from_utf8_lossy(&strtab[noff..noff + end]).into_owned());
        }
        assert!(
            names.iter().any(|n| n == ".data.hare_init_array"),
            "{target:?}: missing .data.hare_init_array in {names:?}"
        );
        assert!(
            names.iter().any(|n| n == ".data.hare_fini_array"),
            "{target:?}: missing .data.hare_fini_array in {names:?}"
        );
        assert!(
            !names
                .iter()
                .any(|n| n == ".init_array" || n == ".fini_array"),
            "{target:?}: unexpected duplicate .init_array/.fini_array in {names:?}"
        );
    }

    // Mach-O, Windows, and compile_source (VM/JIT) still populate `program.init_funcs`.
    let mut mac_opts = CheckOptions::new(Target::MacOSAarch64);
    mac_opts.read_env_tds = false;
    let mac_out = compile(&[("initfini.ha", src)], mac_opts).expect("mac compile");
    assert_eq!(mac_out.program.init_funcs.len(), 2);

    let vm_prog = compile_source(src, Target::LinuxX64).expect("compile_source");
    assert_eq!(vm_prog.init_funcs.len(), 2);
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
fn executes_aggregate_vaarg_and_verifies_cross_target_descriptors() {
    use crate::c5::op::VaArgDesc;

    let src = r#"
type pair_i64 = struct { a: i64, b: i64 };
type mixed_if = struct { a: i64, b: f64 };
type hfa2_f32 = struct { x: f32, y: f32 };
type hfa3_f64 = struct { x: f64, y: f64, z: f64 };
type big_agg = struct { a: i64, b: i64, c: i64, d: i64 };

fn consume(tag: int, ...) i64 = {
    let ap = vastart();
    defer vaend(ap);
    let p = vaarg(ap, pair_i64);
    let m = vaarg(ap, mixed_if);
    let h2 = vaarg(ap, hfa2_f32);
    let h3 = vaarg(ap, hfa3_f64);
    let s = vaarg(ap, str);
    let b = vaarg(ap, big_agg);
    let sum: i64 = (tag: i64)
        + p.a + p.b
        + m.a + (m.b: i64)
        + (h2.x: i64) + (h2.y: i64)
        + (h3.x: i64) + (h3.y: i64) + (h3.z: i64)
        + (len(s): i64)
        + b.a + b.b + b.c + b.d;
    return sum;
};

export fn test_main() int = {
    let total = consume(
        1,
        pair_i64 { a = 2, b = 3 },
        mixed_if { a = 4, b = 5.0 },
        hfa2_f32 { x = 6.0f32, y = 7.0f32 },
        hfa3_f64 { x = 8.0, y = 9.0, z = 10.0 },
        "hello",
        big_agg { a = 11, b = 12, c = 13, d = 14 },
    );
    // 1 + 2+3 + 4+5 + 6+7 + 8+9+10 + 5 + 11+12+13+14 = 110
    return total: int;
};

export fn main() void = { _ = test_main(); };
"#;
    // 1. Execute in VM and native JIT at -O0 and -O on host.
    run_vm_and_jit(src, 110);

    // 2. Verify exact VaArgDesc classification on all 5 targets AND native object emission.
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let (hir, _) = parse_and_check(&[("va.ha", src)], opts).expect("check va");
        let find_ty = |name: &str| {
            hir.symbols
                .iter()
                .find_map(|s| match s.kind {
                    super::hir::SymKind::Type(tid)
                        if s.ident.0.last().map(String::as_str) == Some(name) =>
                    {
                        Some(tid)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let mixed_ty = find_ty("mixed_if");
        let hfa2_ty = find_ty("hfa2_f32");
        let hfa3_ty = find_ty("hfa3_f64");
        let big_ty = find_ty("big_agg");
        let (d_mixed, tmp_mixed) =
            super::lower::abi::build_va_arg_desc(&hir.types, target, mixed_ty);
        let (d_hfa2, tmp_hfa2) = super::lower::abi::build_va_arg_desc(&hir.types, target, hfa2_ty);
        let (d_hfa3, tmp_hfa3) = super::lower::abi::build_va_arg_desc(&hir.types, target, hfa3_ty);
        let (d_big, _) = super::lower::abi::build_va_arg_desc(&hir.types, target, big_ty);

        match target {
            Target::LinuxX64 => {
                assert_eq!(d_mixed.kind, VaArgDesc::EIGHTBYTES);
                assert!(tmp_mixed);
                assert_eq!(
                    d_mixed.eightbytes,
                    VaArgDesc::EB_INTEGER | (VaArgDesc::EB_SSE << 2)
                );
                assert_eq!(d_hfa2.kind, VaArgDesc::FLOAT);
                assert!(!tmp_hfa2);
                assert_eq!(d_hfa3.kind, VaArgDesc::MEMORY);
                assert_eq!(d_big.kind, VaArgDesc::MEMORY);
                assert!(!d_big.by_ref);
            }
            Target::LinuxAarch64 => {
                assert_eq!(d_mixed.kind, VaArgDesc::INT);
                assert!(!d_mixed.by_ref);
                assert_eq!(d_hfa2.kind, VaArgDesc::HOMOGENEOUS);
                assert_eq!(d_hfa2.elements, 2);
                assert!(tmp_hfa2);
                assert_eq!(d_hfa3.kind, VaArgDesc::HOMOGENEOUS);
                assert_eq!(d_hfa3.elements, 3);
                assert!(tmp_hfa3);
                assert!(d_big.by_ref);
            }
            Target::MacOSAarch64 => {
                assert!(!d_hfa3.by_ref);
                assert!(!tmp_hfa3);
                assert!(d_big.by_ref);
            }
            Target::WindowsX64 => {
                assert!(d_mixed.by_ref);
                assert!(!d_hfa2.by_ref);
                assert!(d_hfa3.by_ref);
                assert!(d_big.by_ref);
            }
            Target::WindowsAarch64 => {
                assert!(!d_mixed.by_ref);
                assert!(d_hfa3.by_ref);
                assert!(d_big.by_ref);
            }
        }

        #[cfg(feature = "full")]
        {
            use crate::{OutputKind, emit_native_with_options};
            let prog = super::lower::lower_unit(&hir, target);
            for opt in [false, true] {
                let bytes = emit_native_with_options(
                    &prog,
                    target,
                    NativeOptions {
                        optimize: opt,
                        verify_ssa: true,
                        output_kind: OutputKind::Relocatable,
                        ..NativeOptions::default()
                    },
                )
                .unwrap_or_else(|e| panic!("emit vaarg {target:?} opt={opt}: {e}"));
                assert!(!bytes.is_empty());
            }
        }
    }
}

#[test]
fn emits_align_1_for_packed_struct_field_accesses() {
    use crate::c5::ir::{Inst, LoadKind, StoreKind};

    let src = format!(
        "{MINI_RT}\n{}",
        r#"
type inner = struct { x: u64, y: u32 };
type pkt = struct @packed {
    tag: u8,
    big: u64,
    in_s: inner,
    arr: [2]u64,
};

fn read_write_packed(p: *pkt) u64 = {
    p.big += 10u64;
    p.in_s.x = 7u64;
    p.arr[1] = 3u64;
    let copy = p.in_s;
    p.in_s = copy;
    return (p.tag: u64) + p.big + copy.x + copy.y + p.arr[0] + p.arr[1];
};

export fn test_main() int = {
    let p = pkt {
        tag = 1u8,
        big = 20u64,
        in_s = inner { x = 100u64, y = 4u32 },
        arr = [5u64, 99u64],
    };
    let r = read_write_packed(&p);
    // 1 + 30 + 7 + 4 + 5 + 3 = 50
    return r: int;
};

export fn main() void = { _ = test_main(); };
"#
    );
    // 1. Inspect lowered SSA for `read_write_packed`: every multi-byte Load/Store/Mcpy
    //    on `@packed` fields must carry `align = 1`.
    let prog = compile_source(&src, Target::LinuxX64).expect("compile packed");
    let f = prog
        .user_ssa_funcs
        .iter()
        .find(|f| f.name.contains("read_write_packed"))
        .expect("read_write_packed SSA");
    let mut saw_load1 = false;
    let mut saw_store1 = false;
    let mut mcpy1_count = 0usize;
    for inst in &f.insts {
        match *inst {
            Inst::Load {
                kind: LoadKind::I64 | LoadKind::U32 | LoadKind::I32,
                align: 1,
                ..
            } => {
                saw_load1 = true;
            }
            Inst::Store {
                kind: StoreKind::I64 | StoreKind::I32,
                align,
                ..
            } => {
                assert_eq!(
                    align, 1,
                    "packed struct scalar store must have align=1 in read_write_packed"
                );
                saw_store1 = true;
            }
            Inst::Mcpy { align: 1, .. } => {
                mcpy1_count += 1;
            }
            _ => {}
        }
    }
    assert!(saw_load1, "expected align=1 Load for packed fields");
    assert!(saw_store1, "expected align=1 Store for packed fields");
    assert!(
        mcpy1_count >= 2,
        "expected align=1 Mcpy for both reading and writing packed nested struct, got {mcpy1_count}"
    );

    // 2. Execute in VM and JIT (-O0 and -O).
    run_vm_and_jit(&src, 50);

    // 3. Emit verified native objects on x86_64 and aarch64 at -O0 and -O.
    #[cfg(feature = "full")]
    {
        use crate::{OutputKind, emit_native_with_options};
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let p = compile_source(&src, target).expect("compile packed target");
            for opt in [false, true] {
                emit_native_with_options(
                    &p,
                    target,
                    NativeOptions {
                        optimize: opt,
                        verify_ssa: true,
                        output_kind: OutputKind::Relocatable,
                        ..NativeOptions::default()
                    },
                )
                .expect("emit packed");
            }
        }
    }
}

#[test]
fn mod_path_strips_prefix_from_abort_strings_and_diagnostics() {
    let ok_src = r#"
export fn main() void = {
    assert(1 == 2, "boom");
};
"#;
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    opts.mod_path = Some(String::from("/repo/root/"));
    let (hir, _) = parse_and_check(&[("/repo/root/pkg/mod.ha", ok_src)], opts).expect("check ok");
    assert_eq!(hir.source_files, vec![String::from("pkg/mod.ha")]);
    assert_eq!(
        hir.full_source_files,
        vec![String::from("/repo/root/pkg/mod.ha")]
    );
    let prog = super::lower::lower_unit(&hir, Target::LinuxX64);
    let data = &prog.data;
    assert!(
        data.windows(b"pkg/mod.ha".len())
            .any(|w| w == b"pkg/mod.ha"),
        "expected stripped abort path 'pkg/mod.ha' in static data"
    );
    assert!(
        !data
            .windows(b"/repo/root/pkg/mod.ha".len())
            .any(|w| w == b"/repo/root/pkg/mod.ha"),
        "unexpected unstripped '/repo/root/pkg/mod.ha' in static data"
    );

    // Diagnostics also report the stripped path.
    let mut err_opts = CheckOptions::new(Target::LinuxX64);
    err_opts.read_env_tds = false;
    err_opts.mod_path = Some(String::from("/repo/root/"));
    let err = parse_and_check(
        &[("/repo/root/pkg/bad.ha", "export fn f() int = \"oops\";")],
        err_opts,
    )
    .err()
    .expect("type error");
    let msg = format!("{err}");
    assert!(
        msg.starts_with("pkg/bad.ha:"),
        "expected stripped path in diagnostic, got: {msg}"
    );
}

#[cfg(feature = "full")]
#[test]
fn emits_dwarf_debug_sections_with_multi_file_source_locations() {
    use crate::{OutputKind, emit_native_with_options};

    let src_a = "\n\nexport fn add_one(x: int) int = {\n    let y = x + 1;\n    return y;\n};\n";
    let src_b = "\n\n\nexport fn main() void = {\n    let r = add_one(41);\n    _ = r;\n};\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let out = compile(&[("alpha.ha", src_a), ("beta.ha", src_b)], opts).expect("compile");
        assert_eq!(out.program.source_path, "alpha.ha");
        assert_eq!(
            out.program.source_files,
            vec![String::from("<source>"), String::from("beta.ha")]
        );
        // Verify lowered SSA carries non-zero line/file rows for both subunits.
        let mut saw_file0 = false;
        let mut saw_file1 = false;
        for f in &out.program.user_ssa_funcs {
            for s in &f.inst_src {
                if s.line > 0 && s.file == 0 {
                    saw_file0 = true;
                }
                if s.line > 0 && s.file == 1 {
                    saw_file1 = true;
                }
            }
        }
        assert!(
            saw_file0 && saw_file1,
            "expected SSA inst_src for both files"
        );

        for opt in [false, true] {
            let bytes = emit_native_with_options(
                &out.program,
                target,
                NativeOptions {
                    optimize: opt,
                    debug_info: true,
                    verify_ssa: true,
                    output_kind: OutputKind::Relocatable,
                    ..NativeOptions::default()
                },
            )
            .expect("emit dwarf");
            assert_eq!(&bytes[0..4], b"\x7fELF");
            assert!(
                bytes
                    .windows(b".debug_line".len())
                    .any(|w| w == b".debug_line"),
                "{target:?} opt={opt}: missing .debug_line"
            );
            assert!(
                bytes
                    .windows(b".debug_info".len())
                    .any(|w| w == b".debug_info"),
                "{target:?} opt={opt}: missing .debug_info"
            );
            assert!(
                bytes.windows(b"alpha.ha".len()).any(|w| w == b"alpha.ha"),
                "{target:?} opt={opt}: missing alpha.ha in DWARF"
            );
            assert!(
                bytes.windows(b"beta.ha".len()).any(|w| w == b"beta.ha"),
                "{target:?} opt={opt}: missing beta.ha in DWARF"
            );
        }
    }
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

    // Referencing a failed top-level declaration during recovery must return
    // a clean error instead of panicking.
    let bad_ref = "type priv_s = struct { x: int };\nexport fn bad(a: priv_s) void = { _ = a; };\nexport fn main() void = { bad(priv_s { x = 1 }); };\n";
    let mut ropts = CheckOptions::new(Target::LinuxX64);
    ropts.read_env_tds = false;
    let rerr = parse_and_check(&[("bad_ref.ha", bad_ref)], ropts)
        .err()
        .expect("expected non-exported type error without panicking");
    assert_eq!(rerr.exit_code(), 4);
}

#[cfg(feature = "full")]
#[test]
fn windows_x64_and_aarch64_abi_and_reloc_verification() {
    use crate::{OutputKind, emit_native_reporting};

    let src = r#"
export type s3 = struct { a: u8, b: u8, c: u8 };
export type s8 = struct { a: u32, b: u32 };
export type hfa2 = struct { a: f64, b: f64 };
export type hfa3 = struct { a: f64, b: f64, c: f64 };
export type big = struct { a: i64, b: i64, c: i64, d: i64 };
export type tagged_t = (int | str | f64);

@threadlocal let tls_init: i64 = 77;
@threadlocal let tls_zero: i64 = 0;

let init_ran: int = 0;
let fini_ran: int = 0;

@init fn do_init() void = { init_ran = 1; };
@fini fn do_fini() void = { fini_ran = 1; };

export fn ret_s3(x: s3) s3 = s3 { a = x.a + 1, b = x.b, c = x.c };
export fn ret_s8(x: s8) s8 = s8 { a = x.a + 1, b = x.b + 2 };
export fn ret_hfa3(x: hfa3) hfa3 = hfa3 { a = x.a + 1.0, b = x.b + 2.0, c = x.c + 3.0 };
export fn ret_big(x: big) big = big { a = x.a + 1, b = x.b, c = x.c, d = x.d };
export fn take_str(s: str) size = len(s);
export fn make_tagged(k: int) tagged_t = {
    if (k == 0) return 42;
    if (k == 1) return "win";
    return 3.5;
};

export fn var_callee(fixed_d: f64, fixed_h: hfa3, ...) f64 = {
    let ap = vastart();
    defer vaend(ap);
    let d1 = vaarg(ap, f64);
    let d2 = vaarg(ap, f64);
    let p3 = vaarg(ap, s3);
    let p8 = vaarg(ap, s8);
    let h2 = vaarg(ap, hfa2);
    let h3 = vaarg(ap, hfa3);
    let s = vaarg(ap, str);
    return fixed_d + fixed_h.a + fixed_h.c + d1 + d2
        + (p3.a: f64) + (p8.b: f64) + h2.b + h3.b + (len(s): f64);
};

export fn call_var() f64 = {
    let h = hfa3 { a = 1.0, b = 2.0, c = 3.0 };
    let h2 = hfa2 { a = 4.0, b = 5.0 };
    let p3 = s3 { a = 6, b = 7, c = 8 };
    let p8 = s8 { a = 9, b = 10 };
    let f: f32 = 1.5;
    return var_callee(0.5, h, 2.5, f, p3, p8, h2, h, "hello");
};

export fn main() void = {
    let a = ret_s3(s3 { a = 1, b = 2, c = 3 });
    let b = ret_s8(s8 { a = 4, b = 5 });
    let c = ret_hfa3(hfa3 { a = 1.0, b = 2.0, c = 3.0 });
    let d = ret_big(big { a = 1, b = 2, c = 3, d = 4 });
    let t = make_tagged(1);
    let v = call_var() + c.a + (a.a: f64) + (b.a: f64) + (d.a: f64)
        + (take_str("ok"): f64) + ((tls_init + tls_zero): f64);
    _ = t;
    _ = v;
    _ = init_ran;
    _ = fini_ran;
};
"#;

    let extract_fn = |asm: &str, name: &str| -> String {
        let header = format!("{name}:");
        let mut out = String::new();
        let mut active = false;
        for line in asm.lines() {
            if line == header {
                active = true;
            } else if active
                && line.ends_with(':')
                && !line.starts_with('.')
                && !line.starts_with(' ')
                && !line.starts_with('\t')
            {
                break;
            }
            if active {
                out.push_str(line);
                out.push('\n');
            }
        }
        out
    };

    for (target, expected_em) in [
        (Target::WindowsX64, 62u16),
        (Target::WindowsAarch64, 183u16),
    ] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let out = compile(&[("win_abi.ha", src)], opts).expect("compile win_abi");
        // Both Windows targets keep `init_funcs` populated for PE CRT `.CRT$XCU`.
        assert_eq!(out.program.init_funcs.len(), 2, "{target:?} init/fini");

        for opt in [false, true] {
            let emitted = emit_native_reporting(
                out.program.clone(),
                target,
                NativeOptions {
                    optimize: opt,
                    debug_info: true,
                    verify_ssa: true,
                    output_kind: OutputKind::Relocatable,
                    listing: true,
                    ..NativeOptions::default()
                },
                None,
            )
            .expect("emit windows relocatable + listing");
            assert_eq!(&emitted.image[0..4], b"\x7fELF");
            let em = u16::from_le_bytes([emitted.image[18], emitted.image[19]]);
            assert_eq!(em, expected_em, "{target:?} e_machine");

            if opt {
                let call_var_asm = extract_fn(&emitted.listing, "call_var");
                let ret_hfa3_asm = extract_fn(&emitted.listing, "ret_hfa3");
                if target == Target::WindowsX64 {
                    // Win64 variadic float mirroring: xmm0->rcx, xmm2->r8, xmm3->r9.
                    assert!(
                        call_var_asm.contains("movq\t%xmm0, %rcx")
                            && call_var_asm.contains("movq\t%xmm2, %r8")
                            && call_var_asm.contains("movq\t%xmm3, %r9"),
                        "missing Win64 variadic XMM/GPR mirrors:\n{call_var_asm}"
                    );
                    // First stack arg (5th arg, p3 by-ref) lands past 32-byte shadow space.
                    assert!(
                        call_var_asm.contains("0x20(%rsp)"),
                        "missing Win64 shadow-space stack arg at 0x20(%rsp):\n{call_var_asm}"
                    );
                } else {
                    // Windows ARM64: variadic calls pass fixed & variadic floats/HFA>16B in x0..x7
                    // (no v0..v7 argument registers), while non-variadic ret_hfa3 uses d0..d2.
                    assert!(
                        call_var_asm.contains("mov\tx0, #0x3fe0000000000000")
                            && call_var_asm.contains("mov\tx2, #0x4004000000000000")
                            && call_var_asm.contains("mov\tx3, #0x3ff8000000000000"),
                        "expected WinArm64 variadic floats in x0/x2/x3:\n{call_var_asm}"
                    );
                    assert!(
                        ret_hfa3_asm.contains("fadd\td0, d0")
                            && ret_hfa3_asm.contains("fadd\td1, d1")
                            && ret_hfa3_asm.contains("fadd\td2, d2"),
                        "expected WinArm64 non-variadic HFA in d0..d2:\n{ret_hfa3_asm}"
                    );
                }
            }
        }
    }
}

#[test]
fn frontend_adversarial_regressions_reject_and_roundtrip_cleanly() {
    let check_src = |src: &str| {
        let mut opts = CheckOptions::new(Target::LinuxX64);
        opts.read_env_tds = false;
        parse_and_check(&[("adv.ha", src)], opts)
    };

    // Hostile/invalid inputs must return clean errors (no panics, OOM, or infinite loops).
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
            "expected adversarial case '{name}' to be rejected"
        );
    }

    // Deep nesting must return a clean parse error instead of overflowing the stack.
    let deep = format!("fn f() int = {}1{};", "(".repeat(200), ")".repeat(200));
    assert!(Parser::new(&deep, 0).parse_subunit(0).is_err());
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

    // EOF diagnostic on trailing newline renders excerpt cleanly.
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

#[test]
fn lowering_and_abi_adversarial_regressions() {
    use crate::c5::codegen::abi_classify::{AggClass, classify_aggregate};
    use crate::c5::ir::Inst;

    // 1. SysV AMD64 @packed classification (MEMORY) & AAPCS64 HFA union detection.
    let abi_src = r#"
type packed_unaligned = struct @packed { pad: u8, x: u32, y: u32 };
type hfa_union_f64 = union { a: f64, b: [2]f64 };
type hfa_union_f32 = union { a: [2]f32, b: struct { x: f32, y: f32 } };
type non_hfa_mixed = union { a: f32, b: f64 };
type non_hfa_int = union { a: f64, b: i64 };
export type emb_packed = struct @packed { pad: u8, val: u64, arr: [2]i64 };
export type outer_emb = struct { emb_packed };

export fn read_emb(o: *outer_emb) i64 = {
    let s: i64 = o.val: i64;
    for (let x .. o.arr) {
        s += x;
    };
    return s;
};
"#;
    let find_ty = |hir: &super::hir::HirUnit, name: &str| {
        hir.symbols
            .iter()
            .find_map(|s| match s.kind {
                super::hir::SymKind::Type(tid)
                    if s.ident.0.last().map(String::as_str) == Some(name) =>
                {
                    Some(tid)
                }
                _ => None,
            })
            .unwrap()
    };
    let mut x64_opts = CheckOptions::new(Target::LinuxX64);
    x64_opts.read_env_tds = false;
    let (hir_x64, _) = parse_and_check(&[("abi.ha", abi_src)], x64_opts).expect("check x64");
    let pu_ty = find_ty(&hir_x64, "packed_unaligned");
    let pu_desc = super::lower::abi::build_agg_desc(&hir_x64.types, Target::LinuxX64, pu_ty);
    assert!(
        matches!(
            classify_aggregate(&pu_desc, Target::LinuxX64.abi(), false),
            AggClass::ByStack
        ),
        "unaligned @packed struct param must classify as ByStack (MEMORY) on SysV AMD64"
    );
    assert!(
        matches!(
            classify_aggregate(&pu_desc, Target::LinuxX64.abi(), true),
            AggClass::ReturnIndirect
        ),
        "unaligned @packed struct return must classify as ReturnIndirect (MEMORY) on SysV AMD64"
    );

    for target in [Target::LinuxAarch64, Target::MacOSAarch64] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let (hir, _) = parse_and_check(&[("abi.ha", abi_src)], opts).expect("check arm64");
        let u64_hfa =
            super::lower::abi::build_agg_desc(&hir.types, target, find_ty(&hir, "hfa_union_f64"));
        assert_eq!(u64_hfa.homogeneous.map(|h| h.count()), Some(2));
        let u32_hfa =
            super::lower::abi::build_agg_desc(&hir.types, target, find_ty(&hir, "hfa_union_f32"));
        assert_eq!(u32_hfa.homogeneous.map(|h| h.count()), Some(2));
        let mix =
            super::lower::abi::build_agg_desc(&hir.types, target, find_ty(&hir, "non_hfa_mixed"));
        assert!(mix.homogeneous.is_none());
        let bad =
            super::lower::abi::build_agg_desc(&hir.types, target, find_ty(&hir, "non_hfa_int"));
        assert!(bad.homogeneous.is_none());
    }

    // Embedded @packed fields and packed array iteration must emit align=1 loads.
    let prog_emb = super::lower::lower_unit(&hir_x64, Target::LinuxX64);
    let read_emb_fn = prog_emb
        .user_ssa_funcs
        .iter()
        .find(|f| f.name == "read_emb")
        .expect("read_emb");
    let align1_loads = read_emb_fn
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::Load { align: 1, .. }))
        .count();
    assert!(
        align1_loads >= 2,
        "expected align=1 loads for embedded @packed field and array iter, got {align1_loads}"
    );

    // 2. TLS alignment padding + non-null zero-length global slice in .tdata.
    let tls_src = r#"
let backing: [4]int = [1, 2, 3, 4];
@threadlocal let t_byte: u8 = 7;
@threadlocal let t_zero_slice: []int = backing[0..0];
@threadlocal let t_tbss: [2]i64 = [0, 0];

export fn probe_tls() i64 = (t_byte: i64) + (len(t_zero_slice): i64) + t_tbss[0];
"#;
    let mut tls_opts = CheckOptions::new(Target::LinuxX64);
    tls_opts.read_env_tds = false;
    let (tls_hir, _) = parse_and_check(&[("tls.ha", tls_src)], tls_opts).expect("check tls");
    let tls_prog = super::lower::lower_unit(&tls_hir, Target::LinuxX64);
    assert_eq!(
        tls_prog.tls_init_size % tls_prog.tls_align.max(8),
        0,
        "tls_init_size must align to TLS block alignment"
    );
    assert!(
        !tls_prog.tls_data_relocs.is_empty(),
        "non-null zero-length slice in TLS must stay in .tdata with relocation"
    );
    let tbss_sym = tls_prog
        .symbols
        .iter()
        .find(|s| s.name.contains("t_tbss"))
        .expect("t_tbss");
    assert!(
        (tbss_sym.val as usize) >= tls_prog.tls_init_size && tbss_sym.val % 8 == 0,
        "t_tbss offset {} must start at/after aligned tls_init_size {}",
        tbss_sym.val,
        tls_prog.tls_init_size
    );

    // 3. End-to-end VM & native JIT (-O0 and -O) runtime regressions.
    let rt_src = r#"
type myint = int;
type ps_box = struct @packed { tag: u8, sl: []int, arr: [3]i64 };

fn va_sum_f32(n: int, ...) f32 = {
    let ap = vastart();
    defer vaend(ap);
    let total: f32 = 0.0f32;
    for (let i = 0; i < n; i += 1) {
        total += vaarg(ap, f32);
    };
    return total;
};

fn def_sliced(s: []int = [10, 20, 30, 40][1..3]) int = {
    let out = s[0] * 100 + s[1];
    s[0] = 999;
    return out;
};

let sw_g1: int = 11;
let sw_g2: int = 22;
fn sw_fa() int = 1;
fn sw_fb() int = 2;

fn switch_ptr(p: *int) int = switch (p) {
case &sw_g1 => yield 10;
case &sw_g2 => yield 20;
case => yield 30;
};

fn switch_fn(fp: *fn() int) int = switch (fp) {
case &sw_fa => yield 100;
case &sw_fb => yield 200;
case => yield 300;
};

fn die() never = abort("boom");

fn guarded_never(x: int) int = {
    if (x < 0) {
        die();
    };
    return x + 1;
};

let iter_step: int = 0;
fn next_multi() (int | str | done) = {
    iter_step += 1;
    if (iter_step == 1) { return 7; };
    if (iter_step == 2) { return "ok"; };
    return done;
};

fn bump_slice(p: *[]int, calls: *int) *[]int = {
    *calls += 1;
    return p;
};

export fn test_main() int = {
    // vaarg(ap, f32) promoted through f64.
    let fsum = va_sum_f32(3, 1.5f32, 2.25f32, -3.5f32);
    assert((fsum * 4.0f32): int == 1);

    // nullable *(A | B) with `is` and `as`.
    let u: (int | i64) = 42i64;
    let p: nullable *(int | i64) = &u;
    assert(!(p is null));
    assert(!(p is *int));
    assert(p is *i64);
    assert(p is *(int | i64));
    assert(*(p as *i64) == 42i64);
    let np: nullable *(int | i64) = null;
    assert(np is null);
    assert(!(np is *int));
    assert(!(np is *i64));

    // Inline sliced ConstVal::Slice with start > 0 (fresh copy each call).
    assert(def_sliced() == 2030);
    assert(def_sliced() == 2030);

    // Overflow checks in alloc and append.
    let huge: size = (~0z) / 2z + 1z;
    assert(alloc([0i32...], huge) is nomem);
    let ov_s: []i32 = alloc([1i32, 2i32])!;
    defer free(ov_s);
    assert(append(ov_s, [0i32...], huge) is nomem);
    assert(len(ov_s) == 2 && ov_s[0] == 1 && ov_s[1] == 2);

    // Self-append and self-insert aliasing (single agg, multi realloc, multi overlap, static).
    let ss: []str = alloc(["aa", "bb"])!;
    defer free(ss);
    append(ss, ss[0])!;
    insert(ss[0], ss[2])!;
    assert(len(ss) == 4 && ss[0] == "aa" && ss[1] == "aa" && ss[2] == "bb" && ss[3] == "aa");

    let nums: []int = alloc([1, 2, 3, 4])!;
    defer free(nums);
    append(nums, nums...)!;
    append(nums, nums...)!;
    assert(len(nums) == 16);
    assert(nums[0] == 1 && nums[4] == 1 && nums[7] == 4 && nums[12] == 1 && nums[15] == 4);

    let ins: []int = alloc([10, 20, 30])!;
    defer free(ins);
    insert(ins[1], ins...)!;
    assert(len(ins) == 6 && ins[0] == 10 && ins[1] == 10 && ins[2] == 20 && ins[3] == 30 && ins[4] == 20 && ins[5] == 30);

    let sbuf: [8]int = [1, 2, 3, 0...];
    let st = sbuf[..3];
    static insert(st[1], st...)!;
    assert(len(st) == 6 && st[0] == 1 && st[1] == 1 && st[2] == 2 && st[3] == 3 && st[4] == 2 && st[5] == 3);

    // for-each coercions (f32->f64, [2]int->[]int, &.. to (*int|void), multi-variant =>).
    let f32s: [2]f32 = [1.5f32, 2.5f32];
    let f64_acc: f64 = 0.0;
    for (let d: f64 .. f32s) {
        f64_acc += d;
    };
    assert(f64_acc: int == 4);

    let mat: [2][2]int = [[1, 2], [3, 4]];
    let msum = 0;
    for (let row: []int .. mat) {
        msum += row[0] + row[1];
    };
    assert(msum == 10);

    let parr: [2]int = [5, 6];
    for (let tp: (*int | void) &.. parr) {
        *(tp as *int) += 10;
    };
    assert(parr[0] == 15 && parr[1] == 16);

    iter_step = 0;
    let it_sum = 0;
    for (let item: (int | str | void) => next_multi()) {
        match (item) {
        case let n: int => it_sum += n;
        case let s: str => it_sum += len(s): int;
        case void => void;
        };
    };
    assert(it_sum == 9);

    // [N]Alias -> [N]T cast.
    let ma: [3]myint = [10: myint, 20: myint, 30: myint];
    let mb = ma: [3]int;
    assert(mb[0] + mb[1] + mb[2] == 60);

    // switch on global and function pointers.
    assert(switch_ptr(&sw_g1) == 10 && switch_ptr(&sw_g2) == 20);
    assert(switch_fn(&sw_fa) == 100 && switch_fn(&sw_fb) == 200);

    // never-returning helper.
    assert(guarded_never(41) == 42);

    // delete evaluates target lvalue once.
    let dsl: []int = alloc([10, 20, 30, 40])!;
    defer free(dsl);
    let dcalls = 0;
    delete((*bump_slice(&dsl, &dcalls))[1..]);
    assert(dcalls == 1 && len(dsl) == 1 && dsl[0] == 10);

    // Packed struct with slice & array fields.
    let psl: []int = alloc([100, 200])!;
    defer free(psl);
    let pb = ps_box { tag = 1, sl = psl, arr = [10i64, 20i64, 30i64] };
    append(pb.sl, 300)!;
    delete(pb.sl[0]);
    let ps_sub = pb.sl[0..2];
    let p_acc: i64 = (ps_sub[0] + ps_sub[1]): i64;
    for (let v .. pb.arr) {
        p_acc += v;
    };
    psl = pb.sl;
    assert(p_acc == 560);
    if (_rt_aborts != 0) return -1;

    return 77;
};

export fn main() void = { _ = test_main(); };
"#;
    let full_rt_src = format!("{MINI_RT}\n{rt_src}");
    run_vm_and_jit(&full_rt_src, 77);
}
