//! Lowering to SSA, run in the VM and the JIT and emitted as objects.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::hare::{CheckOptions, compile, compile_source, parse_and_check};
use crate::{NativeOptions, Target, Vm, jit_run_with_options};

fn run_vm_and_jit(src: &str, expected: i64) {
    let prog = compile_source(src, Target::host()).expect("compile hare");
    run_program_vm_and_jit(prog, expected);
}

fn run_program_vm_and_jit(mut prog: crate::badc_codegen::program::Program, expected: i64) {
    enter_test_main(&mut prog);
    let vm_rc = Vm::new(prog.clone()).run().expect("vm run");
    assert_eq!(vm_rc, expected, "VM mismatch");
    run_program_jit(&prog, expected);
}

fn enter_test_main(prog: &mut crate::badc_codegen::program::Program) {
    if let Some(sym) = prog
        .symbols
        .iter()
        .find(|s| s.defined_here && s.name == "test_main")
    {
        prog.entry_pc = sym.val as usize;
        prog.entry_name = Some(sym.name.clone());
    }
}

fn run_program_jit(prog: &crate::badc_codegen::program::Program, expected: i64) {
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
        let jit_rc = jit_run_with_options(prog, &[], nopts, &mut |d| {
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
fn executes_tagged_unions_iterators_and_c_variadics_in_vm_and_jit() {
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

    let prog = crate::hare::lower::lower_unit(&hir, Target::LinuxAarch64).expect("lower");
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

/// Without optimization these scalar values still live in memory, but
/// their disjoint lifetimes let the frame reuse the locals' storage.
#[cfg(feature = "full")]
#[test]
fn disjoint_hare_locals_share_frame_cells() {
    let src = "export fn chain(n: int) int = {
        let a = n + 1;
        let b = a + 2;
        let c = b + 3;
        let d = c + 4;
        let e = d + 5;
        return e;
    };";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let out = compile(&[("chain.ha", src)], opts).expect("compile");
        let native = NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            ..NativeOptions::default().with_dump_ssa().with_verify_ssa()
        };
        let dump = crate::badc_codegen::lower_for(&out.program, target, native)
            .expect("lower")
            .ssa_dump;
        let pc = out
            .program
            .symbols
            .iter()
            .find(|s| s.defined_here && s.name == "chain")
            .unwrap()
            .val;
        let head = format!("fn ent_pc={pc} ");
        let chain = dump.lines().find(|l| l.starts_with(&head)).expect("chain");
        let (_, count) = chain.split_once("locals=").unwrap();
        let cells = count
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(cells < 6, "{target:?}: {dump}");
    }
}

#[cfg(feature = "full")]
#[test]
fn by_reference_argument_copies_share_storage_after_the_call() {
    use crate::badc_codegen::{ir::Inst, ssa};
    let src = r#"
type wide = struct { x: int, y: int, z: i64, w: i64 };
fn change(p: *wide) int = { p.x += 1; return 5; };
fn read(a: wide, b: int) int = a.x + b;
export fn test_main() int = {
    let w = wide { x = 1, y = 0, z = 0, w = 0 };
    let a = read(w, change(&w));
    let b = read(w, 1);
    let c = read(w, change(&w));
    return a + b + c + read(w, 1);
};
"#;
    run_vm_and_jit(src, 6 + 3 + 7 + 4);
    for target in [
        Target::LinuxAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let mut prog = compile_source(src, target).expect("compile");
        enter_test_main(&mut prog);
        let mut funcs = ssa::bodies::prebuilt(&prog).to_vec();
        let f = funcs.iter().find(|f| f.ent_pc == prog.entry_pc).unwrap();
        let copies: Vec<_> = f
            .insts
            .iter()
            .filter_map(|inst| match inst {
                Inst::LifetimeEnd(slot) => Some(*slot),
                _ => None,
            })
            .collect();
        assert_eq!(copies.len(), 4, "{target:?}");
        // The optimized pass uses end markers to bound escaped pointers.
        // At -O0 the coalescer keeps those objects pinned.
        let moves = ssa::slot_coalesce::run(&mut funcs, true, Default::default());
        for slot in copies {
            assert_eq!(moves[&prog.entry_pc].get(slot), Some(None), "{target:?}");
        }
    }
}

/// A `void` function whose body only returns has no instructions; it lowers
/// under either alignment mode on every target.
#[cfg(feature = "full")]
#[test]
fn a_function_without_instructions_lowers_under_either_alignment() {
    use crate::OutputKind;

    let src = "export fn empty() void = void;\nexport fn calls() void = empty();\n";
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
    ] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let out = compile(&[("empty.ha", src)], opts).expect("compile");
        let pc = (out.program.symbols.iter())
            .find(|s| s.defined_here && s.name == "empty")
            .expect("`empty`")
            .val;
        for strict_align in [false, true] {
            let native = NativeOptions {
                output_kind: OutputKind::Relocatable,
                strict_align,
                ..NativeOptions::default().with_dump_ssa()
            };
            let build = crate::badc_codegen::lower_for(&out.program, target, native)
                .unwrap_or_else(|e| panic!("{target:?} strict_align={strict_align}: {e}"));
            let head = format!("fn ent_pc={pc} ");
            let empty = build
                .ssa_dump
                .split_inclusive("\n")
                .skip_while(|l| !l.starts_with(&head));
            let empty: String = empty
                .take_while(|l| !l.starts_with("fn ") || l.starts_with(&head))
                .collect();
            assert!(
                empty.contains("terminator Return") && !empty.contains(" v0 "),
                "{target:?}: `empty` is not a lone return:\n{}",
                build.ssa_dump
            );
        }
    }
}

/// An unexported function nothing reachable names is dropped before
/// lowering; one a live object names stays.
#[test]
fn unreferenced_internal_functions_are_dropped() {
    use crate::OutputKind;

    let src = "fn dead() int = 1;\n\
               fn viadata() int = 7;\n\
               let table: [1]*fn() int = [&viadata];\n\
               export fn live() int = table[0]();\n";
    for target in [
        #[cfg(any(feature = "target-x86_64", target_arch = "x86_64"))]
        Target::LinuxX64,
        #[cfg(any(feature = "target-aarch64", target_arch = "aarch64"))]
        Target::MacOSAarch64,
    ] {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        let out = compile(&[("prune.ha", src)], opts).expect("compile");
        // An unexported function's link name takes a `.N` suffix.
        let pc = |name: &str| {
            (out.program.symbols.iter())
                .find(|s| s.defined_here && s.name.split('.').next() == Some(name))
                .unwrap_or_else(|| panic!("`{name}`"))
                .val
        };
        let native = NativeOptions {
            output_kind: OutputKind::Relocatable,
            ..NativeOptions::default().with_dump_ssa()
        };
        let build = crate::badc_codegen::lower_for(&out.program, target, native).expect("lower");
        let lowered = |name: &str| build.ssa_dump.contains(&format!("fn ent_pc={} ", pc(name)));
        assert!(
            lowered("live") && lowered("viadata"),
            "{target:?}:\n{}",
            build.ssa_dump
        );
        assert!(
            !lowered("dead"),
            "{target:?}: `dead` lowered:\n{}",
            build.ssa_dump
        );
    }
}

/// A declaration of another's symbol binds to that unexported definition,
/// which stays though nothing else names it, whichever comes first. The VM
/// binds no reference by name.
#[test]
fn a_definition_named_through_another_declaration_is_kept() {
    let src = "@symbol(\"bound_val\") let val: int = 40;\n\
               @symbol(\"bound_val\") let ext: int;\n\
               @symbol(\"bound_fn\") fn proto() int;\n\
               @symbol(\"bound_fn\") fn impl() int = 2;\n\
               export fn test_main() int = ext + proto();\n";
    let mut prog = compile_source(src, Target::host()).expect("compile hare");
    enter_test_main(&mut prog);
    run_program_jit(&prog, 42);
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

    // compile_source (VM/JIT) populates `program.init_funcs`.
    let vm_prog = compile_source(src, Target::LinuxX64).expect("compile_source");
    assert_eq!(vm_prog.init_funcs.len(), 2);
}

#[test]
fn executes_aggregate_vaarg_and_verifies_cross_target_descriptors() {
    use crate::badc_codegen::op::VaArgDesc;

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
                    crate::hare::hir::SymKind::Type(tid)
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
            crate::hare::lower::abi::build_va_arg_desc(&hir.types, target, mixed_ty);
        let (d_hfa2, tmp_hfa2) =
            crate::hare::lower::abi::build_va_arg_desc(&hir.types, target, hfa2_ty);
        let (d_hfa3, tmp_hfa3) =
            crate::hare::lower::abi::build_va_arg_desc(&hir.types, target, hfa3_ty);
        let (d_big, _) = crate::hare::lower::abi::build_va_arg_desc(&hir.types, target, big_ty);

        match target {
            Target::ElfX64(_) => {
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
            Target::ElfAarch64(_) => {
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
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {}
        }

        #[cfg(feature = "full")]
        {
            use crate::{OutputKind, emit_native_with_options};
            let prog = crate::hare::lower::lower_unit(&hir, target).expect("lower");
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
    use crate::badc_codegen::ir::{Inst, LoadKind, StoreKind};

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
    let f = crate::badc_codegen::ssa::bodies::prebuilt(&prog)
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
    let prog = crate::hare::lower::lower_unit(&hir, Target::LinuxX64).expect("lower");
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
        for f in crate::badc_codegen::ssa::bodies::prebuilt(&out.program) {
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
        // Hare's `rt` runs the `@init`/`@fini` tables, with no `.CRT$XCU` entry.
        assert_eq!(out.program.init_funcs.len(), 0, "{target:?} init/fini");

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
fn hidden_result_pointer_is_returned_on_x64_and_void_on_wasm() {
    use crate::badc_codegen::ir::{Inst, Terminator};
    use crate::badc_codegen::types::{void_ptr_ty, void_ty};

    let src = r#"
export type big = struct { a: u64, b: u64, c: u64 };
fn foreign_big() big;
export fn forward_big() big = foreign_big();
"#;
    for target in [
        Target::LinuxX64,
        Target::WindowsX64,
        Target::Wasm32,
        Target::Wasm32Wasi,
        Target::Wasm64,
        Target::Wasm64Wasi,
    ] {
        let prog = compile_source(src, target).expect("compile Hare");
        let tag = if target.is_wasm() {
            void_ty()
        } else {
            void_ptr_ty()
        };
        let foreign = prog
            .symbols
            .iter()
            .find(|s| s.name == "foreign_big")
            .unwrap();
        assert_eq!(foreign.type_, tag, "{target:?}");
        let f = crate::badc_codegen::ssa::bodies::prebuilt(&prog)
            .iter()
            .find(|f| f.name == "forward_big")
            .unwrap();
        assert_eq!(f.ret_type_tag, Some(tag), "{target:?}");
        let call = f
            .insts
            .iter()
            .find_map(|inst| match inst {
                Inst::Call { call, .. } | Inst::CallExt { call, .. } => Some(call),
                _ => None,
            })
            .expect("call to foreign_big");
        assert_eq!(call.ret_type_tag, Some(tag), "{target:?}");
        assert!(
            f.blocks.iter().any(|block| matches!(
                block.terminator, Terminator::Return(value) if value.is_some() != target.is_wasm()
            )),
            "{target:?}"
        );
    }
}

#[test]
fn aggregate_abi_classes_and_lowering_edge_cases() {
    use crate::badc_codegen::abi_classify::{AggClass, classify_aggregate};
    use crate::badc_codegen::ir::Inst;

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
    let find_ty = |hir: &crate::hare::hir::HirUnit, name: &str| {
        hir.symbols
            .iter()
            .find_map(|s| match s.kind {
                crate::hare::hir::SymKind::Type(tid)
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
    let pu_desc = crate::hare::lower::abi::build_agg_desc(&hir_x64.types, Target::LinuxX64, pu_ty);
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
        let u64_hfa = crate::hare::lower::abi::build_agg_desc(
            &hir.types,
            target,
            find_ty(&hir, "hfa_union_f64"),
        );
        assert_eq!(u64_hfa.homogeneous.map(|h| h.count()), Some(2));
        let u32_hfa = crate::hare::lower::abi::build_agg_desc(
            &hir.types,
            target,
            find_ty(&hir, "hfa_union_f32"),
        );
        assert_eq!(u32_hfa.homogeneous.map(|h| h.count()), Some(2));
        let mix = crate::hare::lower::abi::build_agg_desc(
            &hir.types,
            target,
            find_ty(&hir, "non_hfa_mixed"),
        );
        assert!(mix.homogeneous.is_none());
        let bad = crate::hare::lower::abi::build_agg_desc(
            &hir.types,
            target,
            find_ty(&hir, "non_hfa_int"),
        );
        assert!(bad.homogeneous.is_none());
    }

    // Embedded @packed fields and packed array iteration must emit align=1 loads.
    let prog_emb = crate::hare::lower::lower_unit(&hir_x64, Target::LinuxX64).expect("lower");
    let read_emb_fn = crate::badc_codegen::ssa::bodies::prebuilt(&prog_emb)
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
    let tls_prog = crate::hare::lower::lower_unit(&tls_hir, Target::LinuxX64).expect("lower");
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

fn nullable_member(x: nullable *(int | void)) int = match (x) {
case null => yield 0;
case *int => yield 1;
case void => yield 2;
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
    // A case names the zero-sized member of the union a nullable pointer refers to.
    let w: (int | void) = void;
    let pw: nullable *(int | void) = &w;
    assert(pw is void && !(pw is *int));
    assert(nullable_member(pw) == 2 && nullable_member(null) == 0);
    w = 5;
    assert(!(pw is void) && nullable_member(pw) == 1);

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

/// The program's file table names the source the caller gave: `<source>`
/// stands for `source_path`, which DWARF's file 1 and a listing read.
#[test]
fn the_file_table_names_the_callers_source() {
    let src = "export fn main() void = {\n\tlet x = 3;\n\tx += 1;\n};\n";
    let opts = crate::hare::CheckOptions::new(Target::LinuxX64);
    let out = crate::hare::compile(&[("prog.ha", src)], opts).expect("compiles");
    assert_eq!(out.program.source_file_name(0), "prog.ha");
}

/// A program linked without Hare's runtime takes every runtime function the
/// lowering calls from the fallback, through the C library: an array
/// initializer copies with `rt.memcpy`, an `append` grows the slice with
/// `rt.ensure`.
#[test]
fn the_runtime_fallback_supplies_every_entry_point() {
    let src = "export fn test_main() int = {\n\
               \tlet digits: [4]u8 = [1, 2, 3, 4];\n\
               \tlet xs: []int = [];\n\
               \tfor (let i = 0z; i < len(digits); i += 1) append(xs, digits[i]: int)!;\n\
               \treturn xs[0] + xs[3] + len(xs): int;\n};\n";
    run_vm_and_jit(src, 9);
}

/// A runtime function another module of the program defines is not in the
/// fallback: the module's calls go to that one.
#[test]
fn the_runtime_fallback_leaves_out_what_another_module_defines() {
    let fallback_joins = |elsewhere: &[&str]| {
        let mut opts = CheckOptions::new(Target::LinuxX64);
        opts.runtime_fallback = true;
        opts.runtime_elsewhere = elsewhere.iter().map(|s| s.to_string()).collect();
        let src = "export fn f(a: str, b: str) bool = a == b;\n";
        let program = crate::hare::compile(&[("prog.ha", src)], opts)
            .expect("compiles")
            .program;
        (program.source_files.iter()).any(|f| f == "<badc_rt_fallback>")
    };
    assert!(fallback_joins(&["rt.memcpy"]));
    assert!(!fallback_joins(&["rt.strcmp"]));
}

/// The fallback defines only the runtime functions the program calls: one
/// that calls none, as a UEFI image or a driver may, takes no fallback and
/// so none of its references to the C library.
#[test]
fn the_runtime_fallback_joins_only_what_the_program_calls() {
    let compile = |src: &str| {
        let mut opts = crate::hare::CheckOptions::new(Target::LinuxX64);
        opts.runtime_fallback = true;
        crate::hare::compile(&[("prog.ha", src)], opts)
            .expect("compiles")
            .program
    };
    let plain = compile("export fn f(x: int) int = x * 3;\n");
    assert!(!plain.source_files.iter().any(|f| f == "<badc_rt_fallback>"));
    assert!(
        !plain
            .symbols
            .iter()
            .any(|s| s.link_name().starts_with("__badc_"))
    );
    // An index the checker cannot bound calls the fixed abort, and only it.
    let indexes =
        compile("export fn f(i: size) u8 = {\n\tlet a: [16]u8 = [7...];\n\treturn a[i];\n};\n");
    let defined = |name: &str| indexes.symbols.iter().any(|s| s.link_name() == name);
    assert!(
        indexes
            .source_files
            .iter()
            .any(|f| f == "<badc_rt_fallback>")
    );
    assert!(defined("rt.abort_fixed") && !defined("rt.memcpy") && !defined("rt.ensure"));
}

/// A match on a nullable pointer with a `null` case and a pointer case
/// covers every value: no case-not-matched abort is lowered, so a program
/// that calls no runtime function, as a driver must not, names none.
#[test]
fn a_complete_nullable_match_lowers_no_abort() {
    let opts = crate::hare::CheckOptions::new(Target::WindowsX64);
    let src = "export fn f(p: nullable *int) int = match (p) {\n\
               case null => yield 0;\n\
               case let q: *int => yield *q;\n\
               };\n";
    let prog = crate::hare::compile(&[("prog.ha", src)], opts)
        .expect("compiles")
        .program;
    assert!(
        !prog
            .symbols
            .iter()
            .any(|s| s.link_name() == "rt.abort_fixed")
    );
}

/// A match case selects a whole member, or within a member that is itself a
/// tagged union one of its members, on the value and through a pointer; the
/// first case that selects the value's type runs.
#[test]
fn match_cases_select_within_a_nested_tagged_union() {
    let src = format!(
        "{MINI_RT}\n{}",
        r#"
type foo = void;
type bar = void;
type foobar = (foo | bar);
type nested = (foobar | int);

fn pick(x: nested) int = match (x) {
case foo => yield 1;
case let n: int => yield n;
case foobar => yield 2;
};

fn pick_ptr(x: *nested) int = match (x) {
case bar => yield 3;
case let n: *int => yield *n;
case foo => yield 4;
};

export fn test_main() int = {
    let a: nested = bar;
    let b: nested = foo;
    let c: nested = 5;
    let ok = pick(a) == 2 && pick(b) == 1 && pick(c) == 5
        && pick_ptr(&a) == 3 && pick_ptr(&b) == 4 && pick_ptr(&c) == 5;
    return if (ok && _rt_aborts == 0) 77 else -1;
};

export fn main() void = { _ = test_main(); };
"#
    );
    run_vm_and_jit(&src, 77);
}

/// The runtime fallback's definitions are the program's own: an optimized
/// object keeps only those its code still calls. A bounds check `-O` folds
/// away takes `rt.abort_fixed`, and with it the C library's `abort` and
/// `_write`, out of a UEFI image's object.
#[cfg(feature = "full")]
#[test]
fn an_optimized_program_keeps_only_the_fallback_it_calls() {
    use crate::{OutputKind, emit_native_with_options, parse_native_elf};

    let src = "const hello: [_]u16 = ['h', 'i', 0];\n\
               @symbol(\"put\") fn put(s: *const u16) void;\n\
               export @symbol(\"efi_main\") fn efi_main() u64 = {\n\
               \tput(&hello[0]);\n\
               \treturn 0;\n\
               };\n";
    let mut opts = CheckOptions::new(Target::WindowsX64);
    opts.runtime_fallback = true;
    let out = compile(&[("uefi.ha", src)], opts).expect("compile");
    let emit = |optimize| {
        let nopts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize,
            ..NativeOptions::default()
        };
        let bytes = emit_native_with_options(&out.program, Target::WindowsX64, nopts).unwrap();
        let obj = parse_native_elf(&bytes).expect("parse object");
        obj.symbols
            .into_iter()
            .map(|s| s.name)
            .collect::<Vec<String>>()
    };
    let calls_libc = |names: &[String]| names.iter().any(|n| n == "abort" || n == "_write");
    assert!(calls_libc(&emit(false)));
    assert!(!calls_libc(&emit(true)), "{:?}", emit(true));
}

#[test]
fn debug_declaration_lines_come_from_each_global_and_parameter() {
    let globals = "\nexport let total: int = 0;\n";
    let funcs = "\n\nexport fn add(\n    x: int,\n    y: int\n) void = { total = x + y; };\n";
    let prog = compile(
        &[("globals.ha", globals), ("funcs.ha", funcs)],
        CheckOptions::new(Target::LinuxX64),
    )
    .expect("compile")
    .program;
    let total = prog.symbols.iter().find(|s| s.name == "total").unwrap();
    assert_eq!((total.binding.decl_file, total.binding.decl_line), (0, 2));
    let params: Vec<_> = prog
        .variables
        .iter()
        .filter(|v| v.is_parameter)
        .map(|v| (v.name.as_str(), v.decl_file, v.decl_line, v.scope_end_line))
        .collect();
    assert_eq!(params, [("x", 1, 4, 0), ("y", 1, 5, 0)]);
}

/// Read the emitted DWARF back so the test covers the symbol-to-DIE mapping
/// as well as the difference between a source result and its ABI.
#[cfg(feature = "debuginfo")]
#[test]
fn debug_info_uses_declared_function_results() {
    use crate::badc_backend::debug_model::Type;
    let src = "\
export type count = u32;
export type point = struct { x: int, y: int };
export let total: count = 5;
export fn plus(x: count, y: count) count = x + y;
export fn pair(x: int, y: int) point = point { x = x, y = y };
export fn next() *count = &total;
export fn numbers() [2]int = [1, 2];
export fn double(i: int) int = i * 2;
export fn callback() *fn(x: int) int = &double;
export fn main() void = { total = plus(total, 1); };
";
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    let prog = compile(&[("results.ha", src)], opts)
        .expect("compile")
        .program;
    let info = crate::badc_backend::elf_debug_info(&prog, Target::LinuxX64);
    let result = |name: &str| {
        let f = info.units[0]
            .functions
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        let Type::Function { ret, .. } = &info.types[f.ty] else {
            panic!("expected function {name}")
        };
        ret.map(|id| &info.types[id])
    };
    assert_eq!(result("main"), None);
    assert!(matches!(result("double"), Some(Type::Base { name, .. }) if name == "int"));
    assert!(matches!(result("plus"), Some(Type::Typedef { name, .. }) if name == "count"));
    assert!(matches!(result("pair"), Some(Type::Aggregate { name: Some(n), .. }) if n == "point"));
    assert!(
        matches!(result("next"), Some(Type::Pointer { pointee: Some(t), .. }) if Some(&info.types[*t]) == result("plus"))
    );
    assert!(
        matches!(result("numbers"), Some(Type::Array { element: Some(t), dims }) if dims == &[Some(2)] && Some(&info.types[*t]) == result("double"))
    );
    let Some(Type::Typedef {
        inner: Some(ptr), ..
    }) = result("callback")
    else {
        panic!("expected callback typedef")
    };
    let Type::Pointer {
        pointee: Some(f), ..
    } = info.types[*ptr]
    else {
        panic!("expected function pointer")
    };
    assert!(
        matches!(&info.types[f], Type::Function { ret: Some(t), params, .. } if params == &[Some(*t)] && Some(&info.types[*t]) == result("double"))
    );
}

/// `-g` describes a Hare unit's variables: a global under its source name,
/// each function's parameters and locals with a frame location, a local
/// declared with an alias by the alias's typedef, and a struct-typed one
/// by the alias that names the struct.
#[cfg(feature = "debuginfo")]
#[test]
fn debug_info_describes_globals_and_locals_by_declared_type() {
    use crate::badc_backend::debug_model::{Location, Type};
    let src = "\
type myint = int;
type pt = struct { x: int, y: int };
let g_count: int = 7;
fn add(a: int, b: myint) int = {
\tlet sum: myint = a + b;
\tlet p = pt { x = sum, y = g_count };
\treturn p.x + p.y;
};
export fn main() void = {
\tg_count = add(1, 2);
};
";
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    let prog = compile(&[("main.ha", src)], opts).expect("compile").program;
    let info = crate::badc_backend::elf_debug_info(&prog, Target::LinuxX64);
    let unit = &info.units[0];
    assert!(
        unit.globals.iter().any(|g| g.name == "g_count"),
        "{:?}",
        unit.globals
    );
    let add = (unit.functions.iter())
        .find(|f| f.name.starts_with("add"))
        .expect("`add`");
    let vars: Vec<(&str, bool)> = (add.scope.variables.iter())
        .map(|v| (v.name.as_str(), v.is_parameter))
        .collect();
    assert_eq!(
        vars,
        [("a", true), ("b", true), ("sum", false), ("p", false)]
    );
    let var = |name: &str| add.scope.variables.iter().find(|v| v.name == name).unwrap();
    // Sharing a cell gives neither local a single location for its
    // entire scope. Parameter homes must always remain available.
    let mut funcs = crate::badc_codegen::ssa::bodies::prebuilt(&prog).to_vec();
    let moves = crate::badc_codegen::ssa::slot_coalesce::run_with_parameters(
        &mut funcs,
        false,
        Default::default(),
        &prog.variables,
    );
    for v in &add.scope.variables {
        let original = prog.variables.iter().find(|x| x.name == v.name).unwrap();
        let moved = moves
            .get(&(original.function_bc_pc as usize))
            .and_then(|m| m.get(original.fp_slot));
        if !v.is_parameter && moved == Some(None) {
            assert!(matches!(v.location, Location::Unavailable), "{v:?}");
        } else {
            assert!(
                matches!(v.location, Location::RegisterRelative { .. }),
                "{v:?}"
            );
        }
    }
    let ty = |name: &str| &info.types[var(name).ty.expect("typed")];
    assert!(
        matches!(ty("sum"), Type::Typedef { name, .. } if name == "myint"),
        "{:?}",
        ty("sum")
    );
    assert!(
        matches!(ty("p"), Type::Aggregate { name: Some(n), .. } if n == "pt"),
        "{:?}",
        ty("p")
    );
}

/// A tagged union case type selects a value it can be assigned from
/// (specification 6.7.46.4): one whose type is among its members, held
/// directly or in a member that is itself a tagged union, bound with its tag
/// and payload. A `c` held in the `fe` member falls to `case fe`, and a `b`
/// held directly selects `(a | b)`; harec 0.26.3 selects `(a | b)` for the
/// first and no case for the second.
#[test]
fn a_tagged_union_case_matches_its_members_at_any_depth() {
    let src = "\
type a = !void;
type b = !u64;
type c = !void;
type ab = !(a | b);
type fe = !(a | b | c);
type outer = !(...ab | fe | str);
fn pick(n: int) outer = {
\tif (n == 0) return 7u64: b;
\tif (n == 1) { let x: fe = 9u64: b; return x; };
\tif (n == 2) { let x: fe = c; return x; };
\tif (n == 3) { let x: fe = a; return x; };
\treturn \"s\";
};
fn val(v: outer) int = match (v) {
case let e: (a | b) =>
\tyield match (e) {
\tcase a => yield 1;
\tcase let n: b => yield n: int;
\t};
case fe => yield 100;
case str => yield 200;
};
export fn test_main() int = {
\tif (val(pick(0)) != 7 || val(pick(1)) != 9 || val(pick(2)) != 100) return 1;
\tif (val(pick(3)) != 1 || val(pick(4)) != 200) return 2;
\tif (!(pick(1) is (a | b)) || pick(2) is (a | b)) return 3;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A type test and a type assertion on a constant select as at run time:
/// `u8` is found within the `bc` member of a `t` constant, and `as` yields
/// the inner value or the member.
#[test]
fn constant_type_tests_select_within_nested_members() {
    let src = "\
type bc = (u8 | u16);
type t = (str | bc);
def W: bc = 5u8;
def V: t = W;
def T: bool = V is u8;
def U: bool = V is u16;
def A: u8 = V as u8;
def B: bc = V as bc;
fn rt(v: t) bool = v is u8;
export fn test_main() int = {
\tif (!T || U || !rt(V)) return 1;
\tif (A != 5 || !(B is u8) || (B as u8) != 5) return 2;
\tlet g: t = V;
\tif (!(g is u8) || (g as u8) != 5) return 3;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A value stored in a tagged union whose member is itself a tagged union
/// holds both tags, in a global, a `def`, a `-D` define and a local alike
/// (specification 6.7.47.9, 6.9). A `:` cast to that member extracts it, and
/// a cast to a type a member is assignable to extracts that member first.
#[test]
fn nested_tagged_values_hold_the_inner_member() {
    let src = "\
type bc = (u8 | u16);
type t = (str | bc);
let G: t = 5u8;
def D: t = 6u8;
def DB: bc = 7u16;
let H: t = DB;
type bs = (u8 | str);
type t2 = (bool | bs);
def Y: t2 = true;
fn which(v: t) int = match (v) {
case let x: bc =>
\tyield match (x) {
\tcase let y: u8 => yield y: int;
\tcase let z: u16 => yield 100 + z: int;
\t};
case str => yield 300;
};
fn which2(v: t2) int = match (v) {
case let s: bs =>
\tyield match (s) {
\tcase let n: u8 => yield n: int;
\tcase str => yield 50;
\t};
case bool => yield 60;
};
fn inner(v: t) bc = v: bc;
fn narrow(v: (i64 | str)) int = v: int;
export fn test_main() int = {
\tif (which(G) != 5 || which(D) != 6 || which(H) != 107 || which2(Y) != 9) return 1;
\tlet l: t = 8u8;
\tlet c = 3u8: t;
\tif (which(l) != 8 || which(c) != 3 || !(D is u8) || (D as u8) != 6) return 2;
\tmatch (inner(l)) {
\tcase let y: u8 => if (y != 8) return 3;
\tcase u16 => return 4;
\t};
\tif (narrow(40i64) != 40) return 5;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    let mut opts = CheckOptions::new(Target::host());
    opts.read_env_tds = false;
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    opts.defines = vec![String::from("Y = 9")];
    let out = compile(&[("n.ha", src)], opts).expect("compile hare");
    run_program_vm_and_jit(out.program, 0);
}

/// A constant read of a union member other than the one initialized, or of
/// a field `...` left zero, yields the stored bytes as run time reads them
/// (specification 6.9.7).
#[test]
fn constant_field_reads_reinterpret_the_stored_bytes() {
    let src = "\
type u = union { a: u32, b: u8, f: f32, c: [4]u8 };
type v = union { a: u64, p: struct { lo: u32, hi: u32 } };
type w = union { a: u16, i: i8 };
type s = struct { x: int, y: u16, z: f64 };
def U: u = u { a = 0x3f801234 };
def F: u = u { a = 0x3f800000 };
def V: v = v { a = 0x500000007 };
def W: w = w { a = 0xff };
def S: s = s { x = 1, ... };
def B: u8 = U.b;
def C3: u8 = U.c[3];
def ONE: f32 = F.f;
def HI: u32 = V.p.hi;
def LO: u32 = V.p.lo;
def I: i8 = W.i;
def Z: f64 = S.z;
let G: u8 = U.b;
export fn test_main() int = {
\tif (B != 0x34 || C3 != 0x3f || G != 0x34) return 1;
\tif (ONE != 1.0f32) return 2;
\tif (HI != 5 || LO != 7) return 3;
\tif (I != -1 || S.y != 0 || Z != 0.0) return 4;
\tlet r = U;
\tif (r.b != B || r.c[3] != C3) return 5;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// An exported constant holding an address in, or a slice of, an exported
/// object is written to the typedef as an expression naming that object; one
/// whose object other modules cannot name is refused at its declaration.
#[test]
fn exported_address_constants_name_their_object() {
    let lib = r#"
export type pt = struct { x: int, y: (int, u8) };
export let G: [4]int = [1, 2, 3, 4];
export let Q: pt = pt { x = 1, y = (2, 3) };
export fn f() int = 7;
export def P: *int = &G[1];
export def S: []int = G[1..3];
export def W: *u8 = &Q.y.1;
export def R: *opaque = &G[2]: *opaque;
export def FP: *fn() int = &f;
"#;
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.ns = vec![String::from("lib")];
    opts.read_env_tds = false;
    let (_, td) = parse_and_check(&[("lib.ha", lib)], opts.clone()).expect("check lib");
    for want in [
        "export def lib::P: *int = &lib::G[1];",
        "export def lib::S: []int = lib::G[1..3];",
        "export def lib::W: *u8 = &lib::Q.y.1;",
        "export def lib::R: *opaque = &lib::G[2]: *opaque;",
        "export def lib::FP: *fn() int = &lib::f;",
    ] {
        assert!(td.contains(want), "{want} in\n{td}");
    }
    let main_src = r#"
use lib;
export fn main() void = {
    let s: []int = lib::S;
    assert(*lib::P == 2 && len(s) == 2 && s[0] == 2 && *lib::W == 3);
};
"#;
    let mut main_opts = CheckOptions::new(Target::LinuxX64);
    main_opts.read_env_tds = false;
    main_opts.module_tds.insert(String::from("lib"), td);
    compile(&[("main.ha", main_src)], main_opts).expect("compile main");

    for (bad, msg) in [
        (
            "let G: int = 1;\nexport def P: *int = &G;\n",
            "exported constant refers to 'lib::G', which is not exported",
        ),
        (
            "let G: [2]int = [1, 2];\nexport fn f(p: []int = G[..]) void = void;\n",
            "exported constant refers to 'lib::G', which is not exported",
        ),
    ] {
        let err = parse_and_check(&[("bad.ha", bad)], opts.clone())
            .map(|_| ())
            .expect_err(bad);
        assert!(format!("{err}").contains(msg), "{err}");
    }
}

/// A construct the checker should have refused, here a type test of an
/// `int` and an if-let on one, is reported by lowering as an internal
/// compiler error, not lowered to a fixed value.
#[test]
fn lowering_reports_a_checker_defect_as_an_internal_error() {
    use crate::hare::ast::CastKind;
    use crate::hare::error::ErrorKind;
    use crate::hare::hir::{ConstVal, HirExpr, HirExprKind};
    use crate::hare::lower::lower_unit;
    use crate::hare::types::TypeId;

    let cases: [(&str, &str); 2] = [
        (
            "fn f(v: (int | str)) bool = v is int;\n",
            "type test of 'int' for 'int'",
        ),
        (
            "fn f(v: (int | str)) int = if (let n: int = v) n else 0;\n",
            "if-let on 'int'",
        ),
    ];
    for (src, msg) in cases {
        let mut opts = CheckOptions::new(Target::LinuxX64);
        opts.read_env_tds = false;
        let (mut hir, _) = parse_and_check(&[("d.ha", src)], opts).expect("check");
        let body = &mut hir.funcs[0].body;
        let value = match &mut body.kind {
            HirExprKind::Cast {
                kind: CastKind::Test,
                value,
                ..
            } => value,
            HirExprKind::IfLet { init, .. } => init,
            _ => panic!("body: {body:?}"),
        };
        **value = HirExpr {
            loc: value.loc,
            ty: TypeId::INT,
            kind: HirExprKind::Const(ConstVal::Int(1)),
        };
        let err = lower_unit(&hir, Target::LinuxX64)
            .map(|_| ())
            .expect_err(src);
        assert_eq!(err.kind, ErrorKind::Internal);
        assert!(format!("{err}").contains(msg), "{err}");
    }
    // An expression left with a flexible type (6.6.10.5).
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    let src = "fn f() int = 5;\n";
    let (mut hir, _) = parse_and_check(&[("d.ha", src)], opts).expect("check");
    hir.funcs[0].body.ty = hir.types.mk_iconst(5, 5);
    let err = lower_unit(&hir, Target::LinuxX64)
        .map(|_| ())
        .expect_err(src);
    assert_eq!(err.kind, ErrorKind::Internal);
    assert!(format!("{err}").contains("flexible type"), "{err}");
}

/// An if whose only branch with a value is a constant has its flexible type,
/// which the other operand of `+` settles in both branches (6.11).
#[test]
fn an_if_of_a_flexible_type_takes_its_settled_type_in_both_branches() {
    let src = "
fn a(c: bool) u32 = 0u32 + (if (c) 200 else return 1);
fn b(c: bool) u8 = { let r = 1u8 + (if (c) return 2 else 200); return r; };
export fn test_main() int = {
\tif (a(true) != 200 || a(false) != 1) return 1;
\tif (b(true) != 2 || b(false) != 201) return 2;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// Branches that all end are assignable to a hint, which is then the result
/// type (specification 6.7.43.11, 6.7.45.10, 6.7.46.12).
#[test]
fn branches_that_all_end_take_the_hint_as_their_type() {
    let src = "
fn e(c: bool) u32 = { let y = (if (c) return 4 else return 5): u32; return y + 1; };
fn w(n: int) u32 = { let y = (switch (n) { case 1 => return 6; case => return 7; }): u32; return y; };
fn m(v: (int | str)) u32 = { let y = (match (v) { case int => return 8; case str => return 9; }): u32; return y; };
export fn test_main() int = {
\tif (e(true) != 4 || e(false) != 5) return 1;
\tif (w(1) != 6 || w(2) != 7) return 2;
\tif (m(1) != 8 || m(\"a\") != 9) return 3;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A construct whose branches all end has its hint's type and no value: the
/// block after it is unreachable and reads no result.
#[cfg(feature = "full")]
#[test]
fn branches_that_all_end_leave_no_result_to_read() {
    use crate::OutputKind;

    let src = "export fn f(x: (int | str)) (size | str) = match (x) {
case let i: int => return i: size;
case let s: str => return s;
};
";
    let mut opts = CheckOptions::new(Target::LinuxX64);
    opts.read_env_tds = false;
    let out = compile(&[("f.ha", src)], opts).expect("compile");
    let native = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..NativeOptions::default().with_dump_ssa()
    };
    let build =
        crate::badc_codegen::lower_for(&out.program, Target::LinuxX64, native).expect("lower");
    let returns = build.ssa_dump.matches("terminator Return").count();
    assert_eq!(returns, 2, "one return per case:\n{}", build.ssa_dump);
    assert!(
        build.ssa_dump.contains("terminator Unreachable"),
        "{}",
        build.ssa_dump
    );
}

/// On Mach-O the `@init`, `@fini` and `@test` tables go to the `__DATA`
/// sections ld64's `section$start$` / `section$end$` symbols bound, which
/// keep their spelling without the C underscore, and no native initializer
/// runs the functions a second time. On PE they go to sections with
/// C-identifier names, which the linker's `__start_` / `__stop_` bound.
#[test]
fn hare_tables_go_to_the_sections_each_object_format_bounds() {
    let src = r#"
@symbol("section$start$__DATA$__hare_init") const init_start: [*]*fn() void;
@symbol("section$end$__DATA$__hare_init") const init_end: [*]*fn() void;
let counter: int = 0;
@init fn my_init() void = { counter += 1; };
@fini fn my_fini() void = { counter -= 1; };
@test fn my_test() void = void;
export fn main() void = {
    _ = (&init_end: uintptr - &init_start: uintptr) + counter: uintptr;
};
"#;
    let sections = |target: Target| {
        let mut opts = CheckOptions::new(target);
        opts.read_env_tds = false;
        opts.is_test = true;
        let prog = compile(&[("tables.ha", src)], opts)
            .expect("compile")
            .program;
        let mut names: Vec<String> = (prog.symbols.iter())
            .filter_map(|s| s.section_name.clone())
            .collect();
        names.sort();
        names.dedup();
        let bound = (prog.symbols.iter())
            .find(|s| s.name.contains("section$start$__DATA$__hare_init"))
            .map(|s| s.name.clone());
        (names, bound, prog.init_funcs.len())
    };
    let (names, bound, natives) = sections(Target::MacOSAarch64);
    assert_eq!(
        names,
        [
            "__DATA,__hare_fini",
            "__DATA,__hare_init",
            "__DATA,__hare_test"
        ]
    );
    let raw = crate::badc_codegen::mach_o_symbol_name("section$start$__DATA$__hare_init");
    assert_eq!(bound.as_deref(), Some(&*raw));
    assert_eq!(natives, 0);
    let (names, bound, _) = sections(Target::LinuxX64);
    assert_eq!(
        names,
        [
            ".data.hare_fini_array",
            ".data.hare_init_array",
            ".data.hare_test_array"
        ]
    );
    assert_eq!(bound.as_deref(), Some("section$start$__DATA$__hare_init"));
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        let (names, _, natives) = sections(target);
        assert_eq!(names, ["hare_fini", "hare_init", "hare_test"]);
        assert_eq!(natives, 0);
    }
}

/// A shift by an amount at or past the width takes the amount modulo the
/// width it is done at, 32 bits for values up to 32 bits and 64 otherwise,
/// and a negative signed amount shifts the other way (6.7.39.2); constant
/// evaluation and run time give the same results (6.9.7).
#[test]
fn shifts_past_the_width_and_by_negative_amounts_fold_as_they_run() {
    let src = "\
def A: u32 = 1;
def S32: u32 = A << 33;
def H: u16 = 1;
def S16: u16 = H >> 32;
def M: i32 = -1;
def N: i32 = M << -1;
def Q: i64 = 256;
def R: i64 = Q << (-4: i64);
def T: i64 = Q >> (-4: i64);
def W: u64 = 1u64 << 64;
export fn test_main() int = {
\tlet a = A;
\tlet h = H;
\tlet m = M;
\tlet q = Q;
\tlet s: u32 = 33;
\tlet n: i32 = -1;
\tlet k: i64 = -4;
\tif (S32 != 2 || a << s != S32) return 1;
\tif (S16 != 1 || h >> 32 != S16) return 2;
\tif (N != -1 || m << n != N) return 3;
\tif (R != 16 || q << k != R) return 4;
\tif (T != 4096 || q >> k != T) return 5;
\tif (W != 1 || 1u64 << (s + 31): u64 != W) return 6;
\tlet c = q;
\tc <<= k;
\tif (c != R) return 7;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// An operand holds the value it had when evaluated: an aggregate argument
/// and a str operand of `==` are copied before a later operand modifies them
/// (6.7.23.6, 6.7.41.11, 5.4.7.2), whether or not the argument converts.
/// Literal members, `op=`, the callee, and a slice base are read in order; an
/// index reads the array object after the index (6.7.26), an assignment
/// evaluates its target first (6.7.47.12), and append and insert act on the
/// object after their values (6.7.28, 6.7.29).
#[test]
fn an_operand_holds_the_value_it_had_when_evaluated() {
    let src = format!(
        "{MINI_RT}\n{}",
        r#"
type pair = struct { x: int, y: int };
type wide = struct { x: int, y: int, z: i64, w: i64 };
type pick = *fn(n: int) int;
let others: [1]int = [100];
fn mod_pair(p: *pair) int = { p.x = 100; return 5; };
fn mod_wide(p: *wide) int = { p.x = 100; return 5; };
fn mod_str(p: *str) str = { *p = "xyz"; return "abc"; };
fn mod_tag(p: *(int | str)) int = { *p = "s"; return 5; };
fn mod_int(p: *int) int = { *p = 100; return 5; };
fn mod_arr(p: *[3]int) size = { p[0] = 100; return 0; };
fn reseat(p: *[]int) size = { *p = others[..]; return 0; };
fn regrow(p: *[]int) int = { *p = alloc(others[..]...)!; return 5; };
fn mod_first(p: *[]int) int = { (*p)[0] = 100; return 5; };
fn step(p: *int, k: int) size = { *p = *p * 10 + k; return 0; };
fn by_pair(a: pair, b: int) int = a.x + b;
fn by_wide(a: wide, b: int) int = a.x + b;
fn by_str(a: str, b: int) int = len(a): int + b;
fn by_tag(a: (int | str), b: int) int = match (a) {
case let i: int => yield i + b;
case str => yield 100 + b;
};
fn by_wider(a: (int | str | bool), b: int) int = match (a) {
case let i: int => yield i + b;
case => yield 100 + b;
};
fn one(n: int) int = n + 5;
fn two(n: int) int = n + 100;
fn mod_fn(p: *pick) int = { *p = &two; return 1; };
export fn test_main() int = {
	let p = pair { x = 1, y = 0 };
	if (by_pair(p, mod_pair(&p)) != 6) return 1;
	let w = wide { x = 1, y = 0, z = 0, w = 0 };
	if (by_wide(w, mod_wide(&w)) != 6) return 2;
	let s = "a";
	if (by_str(s, len(mod_str(&s)): int + 2) != 6) return 3;
	s = "abc";
	if (!(s == mod_str(&s))) return 4;
	let t: (int | str) = 1;
	if (by_tag(t, mod_tag(&t)) != 6) return 5;
	t = 1;
	if (by_wider(t, mod_tag(&t)) != 6) return 6;
	p = pair { x = 1, y = 0 };
	let lit = (p, mod_pair(&p));
	if (lit.0.x + lit.1 != 6) return 7;
	p = pair { x = 1, y = 0 };
	let arr = [p, pair { x = mod_pair(&p), y = 0 }];
	if (arr[0].x + arr[1].x != 6) return 8;
	let i = 1;
	if (i + mod_int(&i) != 6) return 9;
	i = 1;
	i += mod_int(&i);
	if (i != 6) return 10;
	let f: pick = &one;
	if (f(mod_fn(&f)) != 6) return 11;
	let a: [3]int = [1, 2, 3];
	let sl: []int = a[..];
	if (sl[reseat(&sl)] != 1) return 12;
	if (a[mod_arr(&a)] != 100) return 13;
	let n = 0;
	let c: [1]int = [0];
	c[step(&n, 1)] = step(&n, 2): int;
	if (n != 12) return 14;
	let g: []int = alloc([1], 4)!;
	append(g, regrow(&g))!;
	if (len(g) != 2 || g[0] != 100 || g[1] != 5) return 15;
	let h: []int = alloc([1, 2], 4)!;
	insert(h[0], mod_first(&h))!;
	if (h[0] != 5 || h[1] != 100) return 16;
	return 0;
};
export fn main() void = { _ = test_main(); };
"#
    );
    run_vm_and_jit(&src, 0);
}

/// A shift's operands promote as arithmetic operands do (6.8), as harec 0.26.3
/// types them: a narrower first operand widens to the amount's type, and a
/// flexible one takes it.
#[test]
fn a_shift_takes_the_promoted_type_of_its_operands() {
    let src = "\
def P16: u16 = 0xFFu8 << 8u16;
export fn test_main() int = {
\tlet x: u8 = 0x80;
\tlet n: u32 = 1;
\tlet y = x << n;
\tlet py: *u32 = &y;
\tif (*py != 0x100) return 1;
\tlet k: u64 = 32;
\tlet z = 0xFFu8 << k;
\tlet pz: *u64 = &z;
\tif (*pz != 0xFF00000000) return 2;
\tlet v: u8 = 0xF0;
\tlet s: size = 4;
\tlet w = v >> s;
\tlet pw: *size = &w;
\tif (*pw != 0xF) return 3;
\tlet b: size = 4;
\tlet sz = if (b == 0) 0z else 1 << (b - 1);
\tlet ps: *size = &sz;
\tif (*ps != 8) return 4;
\tif (P16 != 0xFF00) return 5;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A float out of the type's range saturates to 64 bits, a NaN giving 0, and
/// wraps to the type (6.7.36.11), as a constant and at run time.
#[test]
fn float_conversions_out_of_range_saturate_to_64_bits_then_wrap() {
    let src = "\
def BIG: f64 = 1.0e300;
def NEG: f64 = -1.0e300;
def NAN: f64 = 0.0 / 0.0;
def BIG64: i64 = BIG: i64;
def BIG32: i32 = BIG: i32;
def NEG64: i64 = NEG: i64;
def M1U8: u8 = (-1.0): u8;
def NAN32: i32 = NAN: i32;
def HUGEU: u64 = 1.9e19: u64;
fn chk(x: u64) int = if (x == 0xffffffffffffffff) 0 else 1;
export fn test_main() int = {
\tlet big = BIG;
\tlet neg = NEG;
\tlet nan = NAN;
\tlet m1 = -1.0;
\tlet huge = 1.9e19;
\tif (BIG64 != 0x7fffffffffffffff || big: i64 != BIG64) return 1;
\tif (BIG32 != -1 || big: i32 != BIG32) return 2;
\tif ((NEG64: u64) != 0x8000000000000000 || neg: i64 != NEG64) return 3;
\tif (M1U8 != 0 || m1: u8 != 0 || m1: u64 != 0) return 4;
\tif (NAN32 != 0 || nan: i32 != 0 || nan: u64 != 0 || nan: i64 != 0) return 5;
\tif (HUGEU != 0xffffffffffffffff || huge: u64 != HUGEU) return 6;
\tlet r: i32 = big: i32;
\tif (chk(r: i64: u64) != 0) return 7;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A block, switch, match, or loop whose only result is a flexible constant
/// keeps the flexible type for promotion (6.10); a flexible value left
/// unlowered is lowered to its default type (6.6.10.5), a for loop's else
/// branch included.
#[test]
fn a_flexible_result_is_promoted_or_lowered_to_its_default() {
    let src = "\
fn blk() u8 = 5u8 + { yield 1; };
fn sw(c: bool) u16 = 1000u16 + switch (c) { case => yield 2; };
fn mt(x: (int | str)) u8 = 1u8 + match (x) { case => yield 9; };
fn nested() u8 = { let x = { yield 7; }; return x: u8; };
fn for_else(n: int) int = {
\tlet x = for (let i = 0; i < n; i += 1) { if (i == 10) yield 3; } else 5;
\treturn x;
};
fn brk() u8 = 1u8 + { yield for (true) { break 4; }; };
export fn test_main() int = {
\t{ yield 5; };
\tif (blk() != 6 || sw(false) != 1002 || mt(1) != 10) return 1;
\tif (nested() != 7 || for_else(2) != 5 || brk() != 5) return 2;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// Negation folds by the operand's type, parenthesized or not: a flexible
/// integer negates its range, a typed one wraps.
#[test]
fn negation_folds_by_type_not_by_syntax() {
    let src = "\
export fn test_main() int = {
\tlet a = -9223372036854775808;
\tlet b = -(9223372036854775808);
\tif (a >= 0 || b != a) return 1;
\tlet c = 18446744073709551615;
\tif (c >> 60 != 15) return 2;
\tlet d = -128i8;
\tlet e = -(128i8);
\tlet f = -5u8;
\tif (d != -128 || e != d || f != 251) return 3;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A for loop whose condition is always true ends only by a break; its break
/// values fill a tagged union, and its else branch is never reached.
#[test]
fn a_loop_that_never_ends_yields_its_break_values() {
    let src = "\
fn t(x: (u8 | str)) int = match (x) {
case let v: u8 => yield v: int;
case str => yield 100;
};
export fn test_main() int = {
\tlet c = true;
\tlet a: (u8 | str) = for (true) { if (c) break 3; break \"a\"; };
\tlet b: (u8 | str) = for (!false) { if (c) break 4u8; break \"a\"; } else 5;
\tlet d: (u8 | str) = for (let i = 0; true; i += 1) { if (!c) break 9; break \"a\"; };
\tlet e: (u8 | str) = for (let i = 0z; i < 2; i += 1) { if (!c) break 9; } else \"e\";
\tif (t(a) != 3 || t(b) != 4 || t(d) != 100 || t(e) != 100) return 1;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// Each value a construct can produce is converted to its result type: an
/// else branch, a break value, a bare yield, and the void a block that falls
/// through yields.
#[test]
fn every_branch_value_converts_to_its_construct_type() {
    let src = "\
fn t(x: (u8 | str)) int = match (x) {
case let v: u8 => yield v: int;
case str => yield 100;
};
fn v(x: (u8 | void)) int = match (x) {
case let y: u8 => yield y: int;
case void => yield 200;
};
fn np(x: (*int | nullable *int | void)) int = {
\tlet y = match (x) { case let p: (*int | nullable *int) => yield p; case void => yield; };
\tmatch (y) {
\tcase let p: nullable *int =>
\t\tmatch (p) { case null => return 1; case let q: *int => return *q; };
\tcase void => return 2;
\t};
};
fn nr(x: (*int | nullable *int | void)) int = {
\tlet y = match (x) { case let p: (*int | nullable *int) => yield p; case void => abort(); };
\tmatch (y) { case null => return 1; case let q: *int => return *q; };
};
export fn test_main() int = {
\tlet c = true;
\tlet n = false;
\tlet a: (u8 | str) = for (false) { if (c) break 3; break \"a\"; } else 7;
\tlet b: (u8 | str) = for (let i = 0; i < 2; i += 1) { if (n) break \"a\"; } else 8;
\tif (t(a) != 7 || t(b) != 8) return 1;
\tlet d: (u8 | void) = { if (c) yield 4u8; };
\tlet e: (u8 | void) = { if (n) yield 4u8; };
\tlet f: (u8 | void) = { if (n) yield 4u8; yield; };
\tlet g: (u8 | void) = for (let i = 0; i < 2; i += 1) { if (n) break 5u8; };
\tlet h: (u8 | void) = for (let i = 0; i < 2; i += 1) { if (c) break 6u8; };
\tif (v(d) != 4 || v(e) != 200 || v(f) != 200 || v(g) != 200 || v(h) != 6) return 2;
\tlet k: (u8 | void) = if (c) 9u8;
\tlet m: (u8 | str) = switch (2) { case 2 => yield 10; case => yield \"a\"; };
\tif (v(k) != 9 || t(m) != 10) return 3;
\tlet i = 8;
\tif (np(&i) != 8 || np(null: nullable *int) != 1 || np(void) != 2) return 4;
\tif (nr(&i) != 8 || nr(null: nullable *int) != 1) return 5;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A tagged branch value, a variable or a def, converts member by member to the
/// type the result type reduction (6.10) gives its construct: a pointer to the
/// nullable pointer that removed it, and a member that is a tagged union as itself.
#[test]
fn a_branch_value_converts_member_by_member_to_its_reduced_type() {
    let src = "\
type ab = (int | str);
fn deref(r: (void | nullable *int)) int = match (r) {
case let p: nullable *int =>
\tyield match (p) { case null => yield 2; case let q: *int => yield *q; };
case void => yield 3;
};
fn pick(c: bool, a: (*int | void), b: nullable *int) int = {
\tlet r = if (c) a else b;
\treturn deref(r);
};
let g: int = 5;
def P: (*int | void) = &g;
def V: (*int | void) = void;
def N: nullable *int = null;
fn fromdef(c: bool) int = { let r = if (c) P else N; return deref(r); };
fn fromvoid(c: bool) int = { let r = if (c) V else N; return deref(r); };
fn nest(c: bool, x: (ab | *int), y: nullable *int) int = {
\tlet r = if (c) x else y;
\tmatch (r) {
\tcase let a: ab =>
\t\tmatch (a) { case let i: int => return i; case let s: str => return len(s): int; };
\tcase let p: nullable *int =>
\t\tmatch (p) { case null => return 2; case let q: *int => return *q; };
\t};
};
export fn test_main() int = {
\tlet i = 7;
\tif (pick(true, &i, null) != 7 || pick(true, void, &i) != 3) return 1;
\tif (pick(false, void, null) != 2 || pick(false, &i, &i) != 7) return 2;
\tlet a: (*int | void) = &i;
\tlet r = if (i > 3) a else null: nullable *int;
\tif (deref(r) != 7) return 3;
\tlet n: (*int | void) = void;
\tlet r = if (i > 3) n else null: nullable *int;
\tif (deref(r) != 3) return 4;
\tlet x: (ab | *int) = \"abc\";
\tlet y: (ab | *int) = 9;
\tlet z: (ab | *int) = &i;
\tif (nest(true, x, null) != 3 || nest(true, y, null) != 9) return 5;
\tif (nest(true, z, null) != 7 || nest(false, x, null) != 2) return 6;
\tif (fromdef(true) != 5 || fromdef(false) != 2 || fromvoid(true) != 3) return 7;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A type test or assertion on a nullable pointer may name the pointer's own
/// type, which selects a value that is not null (specification 6.7.36.14).
#[test]
fn a_nullable_pointer_tests_against_its_own_type() {
    let src = "
let I: int = 5;
fn own(p: nullable *int) bool = p is nullable *int;
fn take(p: nullable *int) nullable *int = p as nullable *int;
export fn test_main() int = {
\tlet p: nullable *int = &I;
\tif (!own(p) || own(null)) return 1;
\tmatch (take(p)) {
\tcase null => return 2;
\tcase let q: *int => if (*q != 5) return 3;
\t};
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A cast, type test, or assertion gives its type as the hint to its operand
/// (specification 6.7.36.2), and an if, switch, or for promotes a constant
/// branch assignable to the hint before it reduces the branch types
/// (6.7.43.11, 6.7.44.19, 6.7.45.10): `if (r < 0) 0 else r` under `u32` is a
/// `(i32 | u32)`, whichever branch comes first.
#[test]
fn a_cast_gives_its_type_to_the_constants_it_converts() {
    let src = "
fn f(r: i32) u32 = (if (r < 0) 0 else if (r > 255) 255 else r): u32;
fn g(r: i32) u32 = (if (r >= 0) r else 0): u32;
fn s(r: i32) u32 = (switch (r) { case 1 => yield 0; case => yield r; }): u32;
fn l(r: i32) u32 = (for (let i = 0; i < 1; i += 1) { if (r < 0) break 0; } else r): u32;
fn t(r: i32) bool = (if (r < 0) 0 else r) is u32;
export fn test_main() int = {
\tlet ins: [6]i32 = [-5, 0, 7, 255, 256, 100000];
\tlet outs: [6]u32 = [0, 0, 7, 255, 255, 255];
\tfor (let i = 0z; i < len(ins); i += 1) {
\t\tif (f(ins[i]) != outs[i]) return 1 + i: int;
\t};
\tif (g(-5) != 0 || g(7) != 7) return 10;
\tif (s(1) != 0 || s(9) != 9) return 11;
\tif (l(-5) != 0 || l(9) != 9) return 12;
\tif (!t(-5) || t(7)) return 13;
\tlet x: f32 = 0.1;
\tif (x != 0.1f32) return 14;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// A hint every branch is assignable to is the result type (specification
/// 6.7.43.11, 6.7.45.10, 6.7.46.12), also when one constant is the only
/// branch with a value.
#[test]
fn a_hint_types_the_only_constant_branch() {
    let src = "
fn m(x: (int | uint | str)) int = {
\tfor (true) {
\t\tlet y: int = match (x) { case int => yield 42; case uint => abort(); case str => break; };
\t\treturn y;
\t};
\treturn 0;
};
fn i(c: bool) u8 = { let y: u8 = if (c) 200 else return 1; return y; };
fn s(n: int) f32 = { let y: f32 = switch (n) { case 1 => yield 0.5; case => return 0.0; }; return y; };
export fn test_main() int = {
\tif (m(1) != 42 || m(\"a\") != 0) return 1;
\tif (i(true) != 200 || i(false) != 1) return 2;
\tif (s(1) != 0.5f32 || s(2) != 0.0f32) return 3;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}

/// An unsuffixed literal above the maximum of i64 is a flexible integer
/// (specification 6.7.10, 6.6.10.4): its negation fits i64 (6.7.35.3), and
/// one less spans both operands (6.11.2), so its default type is u64.
#[test]
fn a_literal_above_the_maximum_of_i64_is_flexible() {
    let src = "
export fn test_main() int = {
\tlet b: i64 = -9223372036854775808;
\tif (b != -9223372036854775807 - 1) return 1;
\tlet c = 9223372036854775808 - 1;
\tlet t: (i64 | u64) = c;
\tif (!(t is u64)) return 2;
\tif (c != 9223372036854775807) return 3;
\treturn 0;
};
export fn main() void = { _ = test_main(); };
";
    run_vm_and_jit(src, 0);
}
