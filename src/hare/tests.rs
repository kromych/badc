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
    let prog = compile_source(src, target).expect("compile hare");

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

type _rt_slice = struct {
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

export fn main() int = {
    match (compute()) {
    case let n: int => return n;
    case err_neg => return -1;
    };
};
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

export fn main() int = {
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
    m_opts.defines = vec![String::from("SCALE: int = 5")];
    let (_, calc_td) = parse_and_check(&[("calc.ha", mod_src)], m_opts).expect("check calc");
    assert!(calc_td.contains("export def calc::SCALE: int = 5;"));

    let main_src = r#"
use calc;
export fn main() int = {
    static assert(calc::SCALE == 5);
    let p = calc::pair { a = 2, b = 3 };
    return calc::combine(p);
};
"#;
    let mut main_opts = CheckOptions::new(Target::LinuxX64);
    main_opts.read_env_tds = false;
    main_opts.module_tds.insert(String::from("calc"), calc_td);
    let out = compile(&[("main.ha", main_src)], main_opts).expect("compile main");
    assert!(out.program.entry_pc != 0);
}

#[cfg(feature = "std")]
#[test]
fn parses_cached_hare_corpus_if_present() {
    let cache = std::path::Path::new("demos/hare/.cache");
    if !cache.exists() {
        return;
    }
    let mut files = Vec::new();
    let mut stack = vec![cache.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("ha") {
                files.push(p);
            }
        }
    }
    assert!(
        !files.is_empty(),
        "expected .ha files under demos/hare/.cache"
    );
    let mut failed = Vec::new();
    for path in &files {
        let src = std::fs::read_to_string(path).expect("read .ha");
        if let Err(e) = Parser::new(&src, 0).parse_subunit(0) {
            failed.push(format!("{}: {}", path.display(), e));
        }
    }
    assert!(
        failed.is_empty(),
        "{}/{} .ha files failed to parse:\n{}",
        failed.len(),
        files.len(),
        failed.join("\n")
    );
}

#[cfg(all(feature = "std", feature = "native-emit"))]
#[test]
fn compiles_and_emits_elf64_for_harec_suite_if_present() {
    let root = std::path::Path::new("demos/hare/.cache/harec-0.26.3");
    if !root.exists() {
        return;
    }
    let opt_levels: &[bool] = if cfg!(feature = "optimizer") {
        &[false, true]
    } else {
        &[false]
    };
    for (target, syscallno) in [
        (Target::LinuxX64, "rt/+linux/syscallno+x86_64.ha"),
        (Target::LinuxAarch64, "rt/+linux/syscallno+aarch64.ha"),
    ] {
        let rt_files = [
            "rt/abort.ha",
            "rt/compile.ha",
            "rt/cstrings.ha",
            "rt/ensure.ha",
            "rt/initfini.ha",
            "rt/memcpy.ha",
            "rt/memmove.ha",
            "rt/memset.ha",
            "rt/strcmp.ha",
            "rt/+linux/errno.ha",
            "rt/+linux/syscalls.ha",
            "rt/+linux/start.ha",
            "rt/malloc.ha",
            syscallno,
            "rt/+linux/segmalloc.ha",
        ];
        let rt_owned: Vec<(String, String)> = rt_files
            .iter()
            .map(|p| {
                (
                    String::from(*p),
                    std::fs::read_to_string(root.join(p)).unwrap(),
                )
            })
            .collect();
        let rt_refs: Vec<(&str, &str)> = rt_owned
            .iter()
            .map(|(p, s)| (p.as_str(), s.as_str()))
            .collect();
        let mut rt_opts = CheckOptions::new(target);
        rt_opts.ns = vec![String::from("rt")];
        rt_opts.read_env_tds = false;
        let rt_out = compile(&rt_refs, rt_opts).expect("compile rt");

        for &opt in opt_levels {
            let nopts = NativeOptions {
                output_kind: crate::OutputKind::Relocatable,
                optimize: opt,
                verify_ssa: true,
                ..NativeOptions::default()
            };
            let img = crate::emit_native_with_options(&rt_out.program, target, nopts)
                .unwrap_or_else(|e| panic!("emit rt ({target:?}, opt={opt}): {e}"));
            assert!(img.starts_with(b"\x7fELF"), "rt not ELF64");
        }

        let tm_owned: Vec<(String, String)> = ["testmod/measurement.ha", "testmod/testmod.ha"]
            .iter()
            .map(|p| {
                (
                    String::from(*p),
                    std::fs::read_to_string(root.join(p)).unwrap(),
                )
            })
            .collect();
        let tm_refs: Vec<(&str, &str)> = tm_owned
            .iter()
            .map(|(p, s)| (p.as_str(), s.as_str()))
            .collect();
        let mut tm_opts = CheckOptions::new(target);
        tm_opts.ns = vec![String::from("testmod")];
        tm_opts.read_env_tds = false;
        tm_opts
            .module_tds
            .insert(String::from("rt"), rt_out.typedefs.clone());
        let tm_out = compile(&tm_refs, tm_opts).expect("compile testmod");
        for &opt in opt_levels {
            let nopts = NativeOptions {
                output_kind: crate::OutputKind::Relocatable,
                optimize: opt,
                verify_ssa: true,
                ..NativeOptions::default()
            };
            let img = crate::emit_native_with_options(&tm_out.program, target, nopts)
                .unwrap_or_else(|e| panic!("emit testmod ({target:?}, opt={opt}): {e}"));
            assert!(img.starts_with(b"\x7fELF"), "testmod not ELF64");
        }

        let mut tests: Vec<_> = std::fs::read_dir(root.join("tests"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("ha"))
            .collect();
        tests.sort();
        let mut failures = Vec::new();
        for t in &tests {
            let src = std::fs::read_to_string(t).unwrap();
            let name = t.file_name().unwrap().to_str().unwrap();
            let mut opts = CheckOptions::new(target);
            opts.read_env_tds = false;
            opts.module_tds
                .insert(String::from("rt"), rt_out.typedefs.clone());
            opts.module_tds
                .insert(String::from("testmod"), tm_out.typedefs.clone());
            let out = match compile(&[(name, &src)], opts) {
                Ok(o) => o,
                Err(e) => {
                    failures.push(format!("{name} ({target:?}): check: {e}"));
                    continue;
                }
            };
            for &opt in opt_levels {
                let nopts = NativeOptions {
                    output_kind: crate::OutputKind::Relocatable,
                    optimize: opt,
                    verify_ssa: true,
                    ..NativeOptions::default()
                };
                match crate::emit_native_with_options(&out.program, target, nopts) {
                    Ok(img) => {
                        if !img.starts_with(b"\x7fELF") {
                            failures.push(format!("{name} ({target:?}, opt={opt}): not ELF"));
                        }
                    }
                    Err(e) => {
                        failures.push(format!("{name} ({target:?}, opt={opt}): emit: {e}"));
                    }
                }
            }
        }
        assert!(
            failures.is_empty(),
            "{}/{} harec tests failed emit on {target:?}:\n{}",
            failures.len(),
            tests.len(),
            failures.join("\n")
        );
    }
}
