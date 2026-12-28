//! Standalone WebAssembly (`wasm32`) binary emission tests:
//! WAT `-S` listing, V8 validation (`WebAssembly.validate` / `WebAssembly.Module`),
//! execution under Node.js, edge cases, and freestanding fixture corpus parity
//! at `-O0` and `-O`.

use super::node::{CallResult, NodeWorker};
use super::{Compiler, fixture_tables, load_fixture};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::target::Target;
use crate::badc_codegen::{NativeOptions, OutputKind};
use crate::c5::compiler::{AutoVarInit, CompileOptions};
use crate::{NativeEmit, emit_native_reporting};

fn emit_wasm(src: &str, optimize: bool, listing: bool) -> NativeEmit {
    emit_wasm_opts(src, optimize, false, listing)
}

fn emit_wasm_opts(src: &str, optimize: bool, simd128: bool, listing: bool) -> NativeEmit {
    let opts = CompileOptions {
        freestanding: true,
        wasm_simd128: simd128,
        ..Default::default()
    };
    let prog = Compiler::with_options(src.to_string(), Target::Wasm32, opts)
        .compile()
        .unwrap_or_else(|e| panic!("failed to compile wasm32 source: {e}"));
    let native = NativeOptions {
        output_kind: OutputKind::Executable,
        optimize,
        wasm_simd128: simd128,
        listing,
        ..Default::default()
    };
    emit_native_reporting(prog, Target::Wasm32, native, None)
        .unwrap_or_else(|e| panic!("failed to emit wasm32 (opt={optimize}, simd={simd128}): {e}"))
}

fn check_wasm_src(runner: &mut Option<NodeWorker>, src: &str) {
    for optimize in [false, true] {
        let emitted = emit_wasm(src, optimize, false);
        if let Some(runner) = runner {
            assert_eq!(
                run_wasm(runner, &emitted, src, optimize),
                0,
                "opt={optimize}"
            );
        }
    }
}

fn run_wasm(runner: &mut NodeWorker, emitted: &NativeEmit, src: &str, optimize: bool) -> i32 {
    match runner.call(&emitted.image, "main", &["test"], None, "") {
        CallResult::Ok(v) => v,
        CallResult::Err { kind, msg } => {
            let wat = emit_wasm(src, optimize, true).listing;
            panic!("wasm32 execution failed (opt={optimize}): {kind}: {msg}\nWAT:\n{wat}");
        }
    }
}

/// A variadic call nested in another call's arguments finishes with the
/// shared outgoing area before the outer call fills it.
#[test]
fn nested_calls_share_the_outgoing_varargs_area() {
    let src = r#"
        #include <stdarg.h>
        __attribute__((noinline)) int sum(int n, ...) {
            va_list ap;
            va_start(ap, n);
            int s = 0;
            while (n--) s += va_arg(ap, int);
            va_end(ap);
            return s;
        }
        __attribute__((noinline)) long long wide(int n, ...) {
            va_list ap;
            va_start(ap, n);
            long long s = 0;
            while (n--) s += va_arg(ap, long long);
            va_end(ap);
            return s;
        }
        int main(void) {
            int (*volatile indirect)(int, ...) = sum;
            if (sum(0) != 0 || indirect(0) != 0) return 4;
            if (sum(2, 7, sum(1, 42)) != 49) return 1;
            if (sum(3, 7, 16, 2 * indirect(1, 42)) != 107) return 2;
            if (wide(2, 10LL, wide(2, 15LL, 19LL)) != 44) return 3;
            return 0;
        }
    "#;
    let mut runner = NodeWorker::spawn();
    check_wasm_src(&mut runner, src);
}

#[test]
fn wasm32_smoke_leaf_zero_stack_pointer_and_determinism() {
    let src = r#"
        __attribute__((export_name("add")))
        int add(int a, int b) {
            return a + b;
        }
        int main(void) {
            return add(19, 23);
        }
    "#;
    let mut runner = NodeWorker::spawn();
    for opt in [false, true] {
        let e1 = emit_wasm(src, opt, true);
        let e2 = emit_wasm(src, opt, true);
        assert_eq!(
            e1.image, e2.image,
            "wasm binary must be deterministic (opt={opt})"
        );
        assert_eq!(
            e1.listing, e2.listing,
            "WAT listing must be deterministic (opt={opt})"
        );
        assert!(
            e1.listing.starts_with("(module\n"),
            "WAT header missing:\n{}",
            e1.listing
        );
        // Extract `$add` function body from WAT and verify zero $__stack_pointer traffic.
        let add_start = e1
            .listing
            .find("(func $add ")
            .unwrap_or_else(|| panic!("missing $add in WAT:\n{}", e1.listing));
        let add_slice = &e1.listing[add_start..];
        let add_end = add_slice.find("\n  )\n").expect("end of $add");
        let add_body = &add_slice[..add_end];
        assert!(
            !add_body.contains("$__stack_pointer"),
            "leaf function $add must not touch $__stack_pointer (opt={opt}):\n{add_body}"
        );
        let Some(runner) = runner.as_mut() else {
            continue;
        };
        assert_eq!(
            match runner.call(&e1.image, "main", &["test"], None, "") {
                CallResult::Ok(v) => v,
                CallResult::Err { kind, msg } => panic!("{kind}: {msg}\n{}", e1.listing),
            },
            42
        );
        assert_eq!(
            match runner.call(&e1.image, "add", &[], Some(&[100, -58]), "") {
                CallResult::Ok(v) => v,
                CallResult::Err { kind, msg } => panic!("{kind}: {msg}"),
            },
            42
        );
    }

    // Also verify `-S` path (`OutputKind::Relocatable` + `listing: true`) succeeds with WAT.
    let copts = CompileOptions {
        freestanding: true,
        ..Default::default()
    };
    let prog = Compiler::with_options(src.to_string(), Target::Wasm32, copts)
        .compile()
        .expect("compile");
    let nopts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        listing: true,
        ..Default::default()
    };
    let s_out = emit_native_reporting(prog, Target::Wasm32, nopts, None).expect("-S listing");
    assert!(s_out.listing.contains("(func $add "));
}

#[test]
fn wasm32_control_flow_irreducible_and_computed_goto() {
    let src = r#"
        static int irreducible(int enter_mid, int n) {
            int sum = 0;
            if (enter_mid) goto mid;
            while (n > 0) {
                sum += 10;
            mid:
                sum += n;
                n -= 1;
            }
            return sum;
        }

        static int vm_dispatch(const int *ops, int len) {
            static void *const table[] = { &&op_add, &&op_sub, &&op_mul, &&op_done };
            int acc = 1;
            int i = 0;
            goto *table[ops[i]];
        op_add:
            acc += ops[i + 1];
            i += 2;
            goto *table[ops[i]];
        op_sub:
            acc -= ops[i + 1];
            i += 2;
            goto *table[ops[i]];
        op_mul:
            acc *= ops[i + 1];
            i += 2;
            goto *table[ops[i]];
        op_done:
            return acc;
        }

        static int switch_phi(int x) {
            int r = 0;
            switch (x) {
                case -2: r = 11; break;
                case 0: r = 22; break;
                case 1: r = 33; break;
                case 3: r = 44; break;
                case 100: r = 55; break;
                default: r = 99; break;
            }
            return r;
        }

        int main(void) {
            if (irreducible(0, 3) != (10 + 3 + 10 + 2 + 10 + 1)) return 1;
            if (irreducible(1, 3) != (3 + 10 + 2 + 10 + 1)) return 2;
            int prog[] = { 0, 5, 2, 7, 1, 2, 3 }; // ((1 + 5) * 7) - 2 = 40
            if (vm_dispatch(prog, 7) != 40) return 3;
            if (switch_phi(-2) != 11) return 4;
            if (switch_phi(0) != 22) return 5;
            if (switch_phi(2) != 99) return 6;
            if (switch_phi(3) != 44) return 7;
            if (switch_phi(100) != 55) return 8;
            return 0;
        }
    "#;
    let mut runner = NodeWorker::spawn();
    check_wasm_src(&mut runner, src);
}

#[test]
fn wasm32_function_pointers_null_trap_and_stack_overflow_trap() {
    let mut runner = NodeWorker::spawn();

    // Function pointer equality and indirect dispatch.
    let fp_src = r#"
        static int f1(int x) { return x + 1; }
        static int f2(int x) { return x + 2; }
        static int (*g_fn)(int) = f1;
        int main(void) {
            int (*p)(int) = g_fn;
            int (*q)(int) = &f1;
            int (*r)(int) = &f2;
            if (p != q) return 1;
            if (p == r) return 2;
            if (p(10) != 11) return 3;
            if (r(10) != 12) return 4;
            return 0;
        }
    "#;
    check_wasm_src(&mut runner, fp_src);

    // Indirect call through NULL must trap at table slot 0.
    let null_src = r#"
        int (*volatile g_null)(int) = 0;
        int main(void) { return g_null(5); }
    "#;
    let null_wasm = emit_wasm(null_src, false, false).image;
    // Stack overflow must trap at address 0 instead of corrupting static data.
    let stack_src = r#"
        int sink(volatile int *p) { return *p; }
        int blow(int n) {
            volatile int buf[256];
            buf[0] = n;
            return sink(buf) + blow(n + 1);
        }
        int main(void) { return blow(1); }
    "#;
    let stack_wasm = emit_wasm(stack_src, false, false).image;
    let Some(runner) = runner.as_mut() else {
        return;
    };
    match runner.call(&null_wasm, "main", &["null"], None, "") {
        CallResult::Err { kind, .. } => {
            assert_eq!(kind, "RuntimeError", "NULL call must raise RuntimeError");
        }
        CallResult::Ok(v) => panic!("NULL indirect call must trap, got {v}"),
    }

    match runner.call(&stack_wasm, "main", &["stack"], None, "") {
        CallResult::Err { kind, .. } => {
            assert_eq!(
                kind, "RuntimeError",
                "stack overflow must raise RuntimeError"
            );
        }
        CallResult::Ok(v) => panic!("stack overflow must trap, got {v}"),
    }
}

#[test]
fn wasm32_variadic_structs_and_wide_arity_calls() {
    let src = r#"
        #include <stdarg.h>

        struct One { int v; };
        struct Big { int a; long long b; int c; };

        static long long sum_mixed(int tag, ...) {
            va_list ap, cp;
            va_start(ap, tag);
            va_copy(cp, ap);
            int a = va_arg(ap, int);
            long b = va_arg(ap, long);
            long long c = va_arg(ap, long long);
            double d = va_arg(ap, double);
            int *p = va_arg(ap, int *);
            struct One o = va_arg(ap, struct One);
            struct Big big = va_arg(ap, struct Big);
            int a2 = va_arg(cp, int);
            va_end(cp);
            va_end(ap);
            return tag + a + a2 + b + c + (long long)d + *p + o.v + big.a + big.b + big.c;
        }

        static int sum_zero(int base, ...) {
            va_list ap;
            va_start(ap, base);
            va_end(ap);
            return base;
        }

        static struct Big make_big(int x) {
            struct Big r;
            r.a = x;
            r.b = (long long)x * 100LL;
            r.c = x + 1;
            return r;
        }

        static long long sum70(
            int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9,
            int b0, int b1, int b2, int b3, int b4, int b5, int b6, int b7, int b8, int b9,
            long long c0, long long c1, long long c2, long long c3, long long c4,
            long long c5, long long c6, long long c7, long long c8, long long c9,
            double d0, double d1, double d2, double d3, double d4,
            double d5, double d6, double d7, double d8, double d9,
            int e0, int e1, int e2, int e3, int e4, int e5, int e6, int e7, int e8, int e9,
            int f0, int f1, int f2, int f3, int f4, int f5, int f6, int f7, int f8, int f9,
            int g0, int g1, int g2, int g3, int g4, int g5, int g6, int g7, int g8, int g9
        ) {
            return (long long)(a0+a1+a2+a3+a4+a5+a6+a7+a8+a9)
                 + (long long)(b0+b1+b2+b3+b4+b5+b6+b7+b8+b9)
                 + c0+c1+c2+c3+c4+c5+c6+c7+c8+c9
                 + (long long)(d0+d1+d2+d3+d4+d5+d6+d7+d8+d9)
                 + (long long)(e0+e1+e2+e3+e4+e5+e6+e7+e8+e9)
                 + (long long)(f0+f1+f2+f3+f4+f5+f6+f7+f8+f9)
                 + (long long)(g0+g1+g2+g3+g4+g5+g6+g7+g8+g9);
        }

        int main(void) {
            int val = 7;
            struct One one = { 13 };
            struct Big big = make_big(5);
            long long s = sum_mixed(1, 2, 3L, 4000000000LL, 6.0, &val, one, big);
            // 1 + 2 + 2 + 3 + 4000000000 + 6 + 7 + 13 + 5 + 500 + 6 = 4000000545
            if (s != 4000000545LL) return 1;
            if (sum_zero(77) != 77) return 2;
            long long s70 = sum70(
                1,1,1,1,1,1,1,1,1,1,
                2,2,2,2,2,2,2,2,2,2,
                3,3,3,3,3,3,3,3,3,3,
                4.0,4.0,4.0,4.0,4.0,4.0,4.0,4.0,4.0,4.0,
                5,5,5,5,5,5,5,5,5,5,
                6,6,6,6,6,6,6,6,6,6,
                7,7,7,7,7,7,7,7,7,7
            );
            if (s70 != 280LL) return 3;
            return 0;
        }
    "#;
    let mut runner = NodeWorker::spawn();
    check_wasm_src(&mut runner, src);
}

/// `--dump-ssa` prints each function of a Wasm unit under the header the
/// native targets print, and nothing without the flag.
#[test]
fn wasm32_dump_ssa_prints_each_function() {
    let src = "static int twice(int x) { return 2 * x; }\nint main(void) { return twice(3); }\n";
    for optimize in [false, true] {
        let prog = Compiler::with_options(
            src.to_string(),
            Target::Wasm32,
            CompileOptions {
                freestanding: true,
                ..Default::default()
            },
        )
        .compile()
        .expect("compile the dump test");
        let native = NativeOptions {
            output_kind: OutputKind::Executable,
            optimize,
            dump_ssa: true,
            ..Default::default()
        };
        let dump = emit_native_reporting(prog, Target::Wasm32, native, None)
            .expect("emit wasm32")
            .ssa_dump;
        assert!(dump.contains("; --- SSA dump (wasm) ent_pc="), "{dump}");
        assert!(dump.contains("; name=main\n"), "{dump}");
        assert!(optimize || dump.contains("; name=twice\n"), "{dump}");
    }
    assert!(emit_wasm(src, true, false).ssa_dump.is_empty());
}

/// `__builtin_wasm_memory_size` and `__builtin_wasm_memory_grow` lower to
/// `memory.size` and `memory.grow`: the size in 64 KiB pages, and the size
/// before a grow.
#[test]
fn wasm32_memory_size_and_grow_builtins() {
    let mut runner = NodeWorker::spawn();
    let src = r#"
        #include <stddef.h>
        int main(void) {
            size_t pages = __builtin_wasm_memory_size(0);
            if (pages == 0) return 1;
            size_t prev = __builtin_wasm_memory_grow(0, 1);
            if (prev != pages) return 2;
            if (__builtin_wasm_memory_size(0) != pages + 1) return 3;
            return 0;
        }
    "#;
    check_wasm_src(&mut runner, src);
}

/// The functions of <string.h> that have an instruction, and those that a freestanding
/// program gets from the compiler without a C library.
#[cfg(feature = "linker")]
#[test]
fn wasm32_memory_functions_are_instructions_or_come_with_the_compiler() {
    let mut runner = NodeWorker::spawn();
    let src = r#"
typedef __SIZE_TYPE__ size_t;
void *memcpy(void *, const void *, size_t);
void *memmove(void *, const void *, size_t);
void *memset(void *, int, size_t);
int memcmp(const void *, const void *, size_t);
size_t strlen(const char *);
volatile size_t zero;
__attribute__((noinline)) void *copy_twice(char *a, char *b, const char *from, size_t n) {
    return __builtin_memcpy(b, __builtin_memcpy(a, from, n), n);
}
int main(void) {
    char a[40] = "abcdefghijklmnopqrstuvwxyz", b[40] = "", c[40] = "";
    void *(*volatile copy)(void *, const void *, size_t) = memcpy;
    if (copy_twice(b, c, a, 20 + zero) != c || memcmp(a, c, 20 + zero) || c[20]) return 1;
    // The ranges overlap in both directions.
    if ((char *)__builtin_memmove(a + 2, a, 10 + zero) != a + 2 || memcmp(a, "ababcdefghijm", 13)) return 2;
    if ((char *)memmove(a, a + 2, 10 + zero) != a || memcmp(a, "abcdefghijijm", 13)) return 3;
    if (__builtin_memset(b, 'x' + 256, 3 + zero) != b || memcmp(b, "xxxdefgh", 8 + zero)) return 4;
    if (copy(b, "12345", 6) != b || strlen(b) != 5 || memset(b, 0, zero) != b) return 5;
    if (memcmp("abcdefghij", "abcdefghik", 10 + zero) >= 0) return 6;
    if (memcmp("\xff" "bcdefghi", "abcdefghi", 9 + zero) <= 0) return 7;
    return 0;
}
"#;
    check_wasm_src(&mut runner, src);
    for optimize in [false, true] {
        let wat = emit_wasm(src, optimize, true).listing;
        let body = wat.split("(func $copy_twice").nth(1).expect("copy_twice");
        let body = body.split("\n  )").next().unwrap();
        assert_eq!(body.matches("memory.copy").count(), 2, "{optimize}: {body}");
        assert!(!body.contains("call"), "{optimize}: {body}");
        assert!(wat.contains("memory.fill"), "{optimize}: {wat}");
    }
}

#[cfg(feature = "linker")]
#[test]
fn wasm32_int128_and_long_double_runtime() {
    let src = r#"
        int main(void) {
            __int128 a = ((__int128)1 << 80) + 12345;
            __int128 b = ((__int128)1 << 40) + 7;
            __int128 q = a / b;
            __int128 r = a % b;
            if (q * b + r != a) return 1;
            if (r < 0 || r >= b) return 2;

            unsigned __int128 ua = ((unsigned __int128)1 << 100) + 99;
            unsigned __int128 ub = 1000000007ULL;
            if ((ua / ub) * ub + (ua % ub) != ua) return 3;

            long double x = 1.5L;
            long double y = 2.25L;
            long double z = (x + y) * 4.0L;
            if (z != 15.0L) return 4;
            if ((int)(z / 3.0L) != 5) return 5;
            return 0;
        }
    "#;
    let mut runner = NodeWorker::spawn();
    check_wasm_src(&mut runner, src);
}

#[test]
fn wasm32_imports_exports_and_constructors() {
    let src = r#"
        __attribute__((import_module("host"), import_name("add_pair")))
        extern int host_add(int a, int b);

        __attribute__((import_module("host"), import_name("mul_d")))
        extern double host_mul(double a, double b);

        static int g_order = 0;

        __attribute__((constructor(200)))
        static void init_second(void) {
            g_order = g_order * 10 + 2;
        }

        __attribute__((constructor(101)))
        static void init_first(void) {
            g_order = g_order * 10 + 1;
        }

        __attribute__((export_name("entry_run")))
        int run(int x) {
            int s = host_add(x, g_order);
            double d = host_mul(3.0, 4.0);
            return s + (int)d;
        }

        int main(void) { return run(10); }
    "#;
    let mut runner = NodeWorker::spawn();
    for opt in [false, true] {
        let emitted = emit_wasm(src, opt, false);
        let Some(runner) = runner.as_mut() else {
            continue;
        };
        match runner.call(&emitted.image, "entry_run", &[], Some(&[10]), "host_add") {
            CallResult::Ok(v) => assert_eq!(v, 10 + 12 + 12, "opt={opt}"),
            CallResult::Err { kind, msg } => panic!("opt={opt}: {kind}: {msg}"),
        }
    }
}

#[test]
#[cfg(feature = "linker")]
fn wasm32_relocatable_object_and_unsupported_return_address() {
    let copts = CompileOptions {
        freestanding: true,
        ..Default::default()
    };
    let prog = Compiler::with_options(
        "int main(void) { return 0; }".to_string(),
        Target::Wasm32,
        copts.clone(),
    )
    .compile()
    .expect("compile");
    let nopts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        ..Default::default()
    };
    let emitted = emit_native_reporting(prog, Target::Wasm32, nopts, None)
        .expect("relocatable wasm .o emission");
    assert!(
        crate::badc_backend::linker::is_wasm_object(&emitted.image),
        "relocatable wasm .o must carry linking v2 custom section"
    );
    let parsed = crate::badc_backend::linker::parse_wasm_object(&emitted.image, "unit.o")
        .expect("parse relocatable wasm .o");
    assert_eq!(parsed.funcs.len(), 1);
    assert_eq!(parsed.funcs[0].name, "main");

    let ra_prog = Compiler::with_options(
        "int main(void) { return __builtin_return_address(0) != 0; }".to_string(),
        Target::Wasm32,
        copts,
    )
    .compile()
    .expect("compile");
    let exec_opts = NativeOptions {
        output_kind: OutputKind::Executable,
        ..Default::default()
    };
    let err = emit_native_reporting(ra_prog, Target::Wasm32, exec_opts, None)
        .err()
        .expect("__builtin_return_address must return UNSUPPORTED on wasm32");
    assert_eq!(
        err.diagnostics().first().map(|d| d.code),
        Some(Code::UNSUPPORTED)
    );
}

/// The `reloc.*` relocation types of the WebAssembly Tool Conventions linking
/// format, and those among them that carry an addend.
const TOOL_CONVENTIONS_RELOC_TYPES: core::ops::RangeInclusive<u8> = 0..=26;
const TOOL_CONVENTIONS_ADDEND_TYPES: &[u8] = &[3, 4, 5, 8, 9, 11, 14, 15, 16, 17, 21, 22, 23, 25];

pub(super) fn read_u32_leb(bytes: &[u8], pos: &mut usize) -> u32 {
    let mut res = 0u32;
    let mut shift = 0u32;
    while *pos < bytes.len() {
        let b = bytes[*pos];
        *pos += 1;
        res |= u32::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    res
}

/// The relocation types the `reloc.*` sections of object `bytes` use.
pub(super) fn object_reloc_types(bytes: &[u8], what: &str) -> std::collections::BTreeSet<u8> {
    object_relocs(bytes, what)
        .into_iter()
        .map(|(_, kind)| kind)
        .collect()
}

/// The offset and type of each entry of the `reloc.*` sections of object
/// `bytes`; panics on a type outside the Tool Conventions set or an entry
/// that does not end where its section does.
fn object_relocs(bytes: &[u8], what: &str) -> Vec<(usize, u8)> {
    let mut relocs = Vec::new();
    let mut pos = 8usize;
    while pos < bytes.len() {
        let id = bytes[pos];
        pos += 1;
        let len = read_u32_leb(bytes, &mut pos) as usize;
        let end = pos + len;
        if id == 0 {
            let mut p = pos;
            let name_len = read_u32_leb(bytes, &mut p) as usize;
            let name = &bytes[p..p + name_len];
            p += name_len;
            if name.starts_with(b"reloc.") {
                read_u32_leb(bytes, &mut p);
                for _ in 0..read_u32_leb(bytes, &mut p) {
                    let kind = bytes[p];
                    relocs.push((p, kind));
                    p += 1;
                    assert!(
                        TOOL_CONVENTIONS_RELOC_TYPES.contains(&kind),
                        "{what}: relocation type {kind} is not a Tool Conventions type"
                    );
                    read_u32_leb(bytes, &mut p);
                    read_u32_leb(bytes, &mut p);
                    if TOOL_CONVENTIONS_ADDEND_TYPES.contains(&kind) {
                        while bytes[p] & 0x80 != 0 {
                            p += 1;
                        }
                        p += 1;
                    }
                }
                assert_eq!(p, end, "{what}: `reloc.*` entries end inside their section");
            }
        }
        pos = end;
    }
    relocs
}

/// A static initializer holding a function's address plus an offset, in
/// `.data` and in `.tdata`, survives a relocatable object and a link: the
/// table index relocation carries no addend, so the object adds it at startup.
#[test]
#[cfg(feature = "linker")]
fn wasm32_function_address_plus_offset_survives_an_object_and_a_link() {
    const SRC: &str = r#"
        static int f(void) { return 7; }
        int g(void) { return 9; }
        __attribute__((weak)) int absent_fn(void);
        char *p = (char *)&f + 4;
        char *q = (char *)g + 12;
        char *absent_4 = (char *)absent_fn + 4;
        int (*fp)(void) = f;
        _Thread_local char *tp = (char *)&g + 8;
        int entry_run(void) {
            if (p - 4 != (char *)&f) return 1;
            if (q - 12 != (char *)g) return 2;
            if (fp() != 7) return 3;
            if (tp - 8 != (char *)&g) return 4;
            if (absent_4 != (char *)0 + 4) return 5;
            return 0;
        }
    "#;
    let mut runner = NodeWorker::spawn();
    for optimize in [false, true] {
        let copts = CompileOptions {
            freestanding: true,
            no_entry_point: true,
            ..Default::default()
        };
        let prog = Compiler::with_options(SRC.to_string(), Target::Wasm32, copts)
            .compile()
            .expect("compile");
        let nopts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize,
            ..Default::default()
        };
        let obj = emit_native_reporting(prog, Target::Wasm32, nopts, None)
            .unwrap_or_else(|e| panic!("optimize={optimize}: {e}"));
        let seen = object_reloc_types(&obj.image, &format!("optimize={optimize}"));
        for kind in [2, 4] {
            assert!(
                seen.contains(&kind),
                "optimize={optimize}: no type {kind} in {seen:?}"
            );
        }
        let mut unknown = obj.image.clone();
        unknown[object_relocs(&obj.image, "unit.o")[0].0] = 0x7E;
        assert!(
            crate::badc_backend::linker::parse_wasm_object(&unknown, "unknown.o").is_err(),
            "a relocation type outside the Tool Conventions set was accepted"
        );
        let parsed = crate::badc_backend::linker::parse_wasm_object(&obj.image, "unit.o")
            .expect("parse relocatable wasm .o");
        let options = crate::badc_backend::linker::WasmLinkOptions {
            no_entry: true,
            exports: vec!["entry_run".to_string(), "__wasm_call_ctors".to_string()],
            ..Default::default()
        };
        let module = crate::link_wasm_objects(vec![parsed], &options)
            .unwrap_or_else(|e| panic!("optimize={optimize}: link: {e}"));
        let Some(runner) = runner.as_mut() else {
            continue;
        };
        match runner.call(&module, "entry_run", &[], Some(&[]), "") {
            CallResult::Ok(v) => assert_eq!(v, 0, "optimize={optimize}"),
            CallResult::Err { kind, msg } => panic!("optimize={optimize}: {kind}: {msg}"),
        }
    }
}

#[test]
fn wasm32_adversarial_edge_cases() {
    let src = r#"
        #include <stdint.h>
        #include <stddef.h>
        #include <stdalign.h>

        struct WideBf {
            unsigned long long u63 : 63;
            unsigned long long top : 1;
            long long s63 : 63;
            long long stop : 1;
        };

        __attribute__((noinline)) static unsigned long long read_u63(struct WideBf *p) {
            return p->u63;
        }
        __attribute__((noinline)) static long long read_s63(struct WideBf *p) {
            return p->s63;
        }

        __attribute__((noinline)) static int check_overaligned_and_alloca(int n) {
            alignas(64) int aligned_var = 99;
            int *dyn = __builtin_alloca((size_t)n * sizeof(int));
            for (int i = 0; i < n; i++) dyn[i] = i + 1;
            if (((uintptr_t)&aligned_var & 63U) != 0) return 1;
            if (aligned_var != 99) return 2;
            int sum = 0;
            for (int i = 0; i < n; i++) sum += dyn[i];
            if (sum != n * (n + 1) / 2) return 3;
            return 0;
        }

        __attribute__((noinline)) static int check_phi_cycle(int n) {
            int a = 1, b = 2, c = 3, tail = 0;
            for (int i = 0; i < n; i++) {
                int na = b;
                int nb = c;
                int nc = a;
                tail = a;
                a = na;
                b = nb;
                c = nc;
            }
            return a * 1000 + b * 100 + c * 10 + tail;
        }

        __attribute__((noinline)) static int check_clrsb_and_frame_addr(void) {
            volatile int z = 0, neg1 = -1, imin = (-2147483647 - 1), one = 1, neg2 = -2;
            if (__builtin_clrsb(z) != 31) return 1;
            if (__builtin_clrsb(neg1) != 31) return 2;
            if (__builtin_clrsb(imin) != 0) return 3;
            if (__builtin_clrsb(one) != 30) return 4;
            if (__builtin_clrsb(neg2) != 30) return 5;
            volatile long long lz = 0, lneg1 = -1, lmin = (-9223372036854775807LL - 1LL);
            if (__builtin_clrsbll(lz) != 63) return 6;
            if (__builtin_clrsbll(lneg1) != 63) return 7;
            if (__builtin_clrsbll(lmin) != 0) return 8;
            if (__builtin_frame_address(0) == 0) return 9;
            if (__builtin_frame_address(1) != 0) return 10;
            return 0;
        }

        __attribute__((noinline)) static unsigned long long check_nested_scratches(
            unsigned long long a, unsigned long long b,
            unsigned long long c, unsigned long long d) {
            // Tree-inlined nested 128-bit mulh / udiv128 / bswap / atomics
            // exercise scratch-local reuse when inner operands also need scratches.
            unsigned __int128 p1 = ((unsigned __int128)a * (unsigned __int128)b) >> 64;
            unsigned __int128 p2 = ((unsigned __int128)c * (unsigned __int128)d) >> 64;
            unsigned __int128 p3 = (p1 * p2) >> 64;
            __int128 sp1 = ((__int128)(long long)a * (__int128)(long long)b) >> 64;
            __int128 sp2 = ((__int128)(long long)c * (__int128)(long long)d) >> 64;
            __int128 sp3 = (sp1 * sp2) >> 64;

            unsigned __int128 num = (((unsigned __int128)a << 64) | b)
                / ((((unsigned __int128)c << 64) | (d | 1ULL)) / ((c | 1ULL)));
            unsigned long long q = (unsigned long long)num;

            unsigned long long cell = __builtin_bswap64(a);
            unsigned long long prev = __atomic_fetch_add(
                &cell,
                (unsigned long long)(((unsigned __int128)b * (unsigned __int128)c) >> 64),
                __ATOMIC_SEQ_CST);
            unsigned long long exp = cell;
            int ok = __atomic_compare_exchange_n(
                &cell,
                &exp,
                __builtin_bswap64((unsigned long long)p3),
                0,
                __ATOMIC_SEQ_CST,
                __ATOMIC_SEQ_CST);
            unsigned short s = (unsigned short)a;
            unsigned short sexp = s;
            int ok16 = __atomic_compare_exchange_n(
                &s,
                &sexp,
                (unsigned short)(__builtin_bswap16((unsigned short)b) + (unsigned short)c),
                0,
                __ATOMIC_SEQ_CST,
                __ATOMIC_SEQ_CST);
            return (unsigned long long)p3 ^ (unsigned long long)sp3 ^ q ^ prev ^ cell
                ^ ((unsigned long long)ok << 32) ^ ((unsigned long long)ok16 << 40) ^ s;
        }

        int main(void) {
            struct WideBf bf = { 0, 1, 0, 0 };
            bf.u63 = (1ULL << 63) - 1ULL;
            bf.s63 = -12345LL;
            if (read_u63(&bf) != ((1ULL << 63) - 1ULL)) return 1;
            if (read_s63(&bf) != -12345LL) return 2;
            if (check_overaligned_and_alloca(16) != 0) return 3;
            // After 4 rotations: (a,b,c) = (2,3,1), tail = previous a = 1 -> 2311
            if (check_phi_cycle(4) != 2311) return 4;
            if (check_clrsb_and_frame_addr() != 0) return 5;
            volatile unsigned long long a = 0x123456789ABCDEF1ULL;
            volatile unsigned long long b = 0xFEDCBA9876543217ULL;
            volatile unsigned long long c = 0x8000000100000003ULL;
            volatile unsigned long long d = 0x7FFFFFFEFFFFFFFDULL;
            unsigned long long r = check_nested_scratches(a, b, c, d);
            return 100 + (int)(r & 0x7FFFU);
        }
    "#;
    let o0 = emit_wasm(src, false, false);
    let o1 = emit_wasm(src, true, false);
    let Some(mut runner) = NodeWorker::spawn() else {
        return;
    };
    let r_o0 = run_wasm(&mut runner, &o0, src, false);
    let r_o1 = run_wasm(&mut runner, &o1, src, true);
    assert!(r_o0 >= 100, "unexpected early check failure: {r_o0}");
    assert_eq!(r_o1, r_o0, "-O nested scratch result must match -O0");
}

#[test]
fn wasm32_simd128_autovec_slp_gnu_vectors_and_gating() {
    let src = r#"
        typedef signed char i8;
        typedef unsigned char u8;
        typedef short i16;
        typedef unsigned short u16;
        typedef int i32;
        typedef unsigned int u32;
        typedef long long i64;
        typedef unsigned long long u64;

        typedef int v4i __attribute__((vector_size(16)));
        typedef int v2i __attribute__((vector_size(8)));
        typedef float v4f __attribute__((vector_size(16)));
        typedef double v2d __attribute__((vector_size(16)));
        typedef unsigned char v16u8 __attribute__((vector_size(16)));
        typedef int v8i __attribute__((vector_size(32)));

        __attribute__((noinline))
        static int has_simd_macro(void) {
        #ifdef __wasm_simd128__
            return __wasm_simd128__;
        #else
            return 0;
        #endif
        }

        __attribute__((noinline))
        static void add_i32(i32 *dst, const i32 *a, const i32 *b, int n) {
            for (int i = 0; i < n; i++) dst[i] = a[i] + b[i] * 3 - (a[i] >> 1);
        }

        __attribute__((noinline))
        static void mul_i8(u8 *dst, const u8 *a, const u8 *b, int n) {
            for (int i = 0; i < n; i++) dst[i] = (u8)(a[i] * b[i] + (u8)(a[i] << 2));
        }

        __attribute__((noinline))
        static void mul_i16(i16 *dst, const i16 *a, const i16 *b, int n) {
            for (int i = 0; i < n; i++) dst[i] = (i16)(a[i] * b[i] - a[i]);
        }

        __attribute__((noinline))
        static void mul_i64(i64 *dst, const i64 *a, const i64 *b, int n) {
            for (int i = 0; i < n; i++) dst[i] = a[i] * b[i] + (a[i] ^ b[i]);
        }

        __attribute__((noinline))
        static i32 reduce_sum_i32(const i32 *a, int n) {
            i32 s = 0;
            for (int i = 0; i < n; i++) s += a[i];
            return s;
        }

        __attribute__((noinline))
        static u32 reduce_xor_u16(const u16 *a, int n) {
            u16 s = 0;
            for (int i = 0; i < n; i++) s ^= a[i];
            return s;
        }

        __attribute__((noinline))
        static u64 reduce_bytes_u64(const u8 *a, int n) {
            u64 s = 0;
            for (int i = 0; i < n; i++) s += a[i];
            return s;
        }

        __attribute__((noinline))
        static void blend_i32(i32 *dst, const i32 *a, const i32 *b, int n) {
            for (int i = 0; i < n; i++) dst[i] = (a[i] > b[i]) ? (a[i] - b[i]) : (b[i] - a[i]);
        }

        __attribute__((noinline))
        static void blend_u64(u64 *dst, const u64 *a, const u64 *b, int n) {
            for (int i = 0; i < n; i++) dst[i] = (a[i] >= b[i]) ? a[i] : b[i];
        }

        __attribute__((noinline))
        static void blend_f32(float *dst, const float *a, const float *b, int n) {
            for (int i = 0; i < n; i++) {
                float av = a[i], bv = b[i];
                dst[i] = (av > bv) ? av : bv;
            }
        }

        __attribute__((noinline))
        float cvt_i32_f32_sum(const float *u, int k, int n) {
            float sum = 0.0f;
            for (int j = 0; j < n; j++) {
                sum += u[j] / (float)(((k + j) * (k + j + 1)) / 2 + k + 1);
            }
            return sum;
        }

        __attribute__((noinline))
        double cvt_i32_f64_sum(const double *u, int k, int n) {
            double sum = 0.0;
            for (int j = 0; j < n; j++) {
                sum += u[j] / (double)(((k + j) * (k + j + 1)) / 2 + k + 1);
            }
            return sum;
        }

        __attribute__((noinline))
        static void slp_f32_4(float *restrict out, const float *restrict a, const float *restrict b, const float *restrict c) {
            out[0] = a[0] * b[0] + c[0];
            out[1] = a[1] * b[1] + c[1];
            out[2] = a[2] * b[2] + c[2];
            out[3] = a[3] * b[3] + c[3];
        }

        __attribute__((noinline))
        static int test_gnu_vectors(int k) {
            v4i a = { k + 1, k - 2, k + 3, -k - 4 };
            v4i b = { 10, 20, -30, 40 };
            v4i c = (a + b) * (v4i){ 2, 3, 4, 5 };
            v4i d = -c + (~a) + (b >> 1);
            v4i cmp = (a > b);
            v4f fa = { 1.5f, -2.5f, 3.0f, 4.25f };
            v4f fb = { 0.5f, 4.0f, -1.5f, 2.0f };
            v4f fc = (fa + fb) * fb;
            v2d da = { 10.0, -3.5 };
            v2d db = { 2.5, 4.0 };
            v2d dc = da / db + da - db;
            v16u8 ba = { 1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16 };
            v16u8 bb = { 20,19,18,17,16,15,14,13,12,11,10,9,8,7,6,5 };
            v16u8 bc = ba * bb + (ba ^ bb);
            v8i wa = { 1,2,3,4,5,6,7,8 };
            v8i wb = { 8,7,6,5,4,3,2,1 };
            v8i wc = wa * wb + wa;
            v2i va8 = { k + 11, -k - 7 };
            v2i vb8 = { 3, 5 };
            v2i vc8 = va8 * vb8 + va8;

            int sum = d[0] + d[1] + d[2] + d[3];
            sum += cmp[0] + cmp[1] + cmp[2] + cmp[3];
            sum += (int)(fc[0] * 4.0f) + (int)(fc[1] * 4.0f) + (int)(fc[2] * 4.0f) + (int)(fc[3] * 4.0f);
            sum += (int)(dc[0] * 8.0) + (int)(dc[1] * 8.0);
            for (int i = 0; i < 16; i++) sum += bc[i];
            for (int i = 0; i < 8; i++) sum += wc[i];
            sum += vc8[0] + vc8[1];
            return sum;
        }

        int main(void) {
            i32 a32[37], b32[37], d32[37];
            u8 a8[67], b8[67], d8[67];
            i16 a16[41], b16[41], d16[41];
            u16 u16a[41];
            i64 a64[19], b64[19], d64[19];
            u64 ua64[19], ub64[19], ud64[19];
            float fa[35], fb[35], fd[35];
            double dd[37];

            for (int i = 0; i < 37; i++) {
                a32[i] = i * 7 - 40;
                b32[i] = (i & 1) ? (i * 3 - 10) : (25 - i * 2);
            }
            add_i32(d32, a32, b32, 37);
            for (int i = 0; i < 37; i++) {
                i32 exp = a32[i] + b32[i] * 3 - (a32[i] >> 1);
                if (d32[i] != exp) return 1;
            }
            // Aliased overlap must match scalar order (`dst == a + 1`).
            i32 alias_buf[20], alias_ref[20];
            for (int i = 0; i < 20; i++) alias_buf[i] = alias_ref[i] = i + 1;
            add_i32(alias_buf + 1, alias_buf, alias_buf, 18);
            for (int i = 0; i < 18; i++) alias_ref[i + 1] = alias_ref[i] + alias_ref[i] * 3 - (alias_ref[i] >> 1);
            for (int i = 0; i < 20; i++) if (alias_buf[i] != alias_ref[i]) return 2;

            for (int i = 0; i < 67; i++) {
                a8[i] = (u8)(i * 13 + 5);
                b8[i] = (u8)(251 - i * 3);
            }
            mul_i8(d8, a8, b8, 67);
            for (int i = 0; i < 67; i++) {
                u8 exp = (u8)(a8[i] * b8[i] + (u8)(a8[i] << 2));
                if (d8[i] != exp) return 3;
            }

            for (int i = 0; i < 41; i++) {
                a16[i] = (i16)(i * 111 - 1500);
                b16[i] = (i16)(200 - i * 7);
                u16a[i] = (u16)(i * 257 + 19);
            }
            mul_i16(d16, a16, b16, 41);
            for (int i = 0; i < 41; i++) {
                if (d16[i] != (i16)(a16[i] * b16[i] - a16[i])) return 4;
            }

            for (int i = 0; i < 19; i++) {
                a64[i] = (i64)i * 1000003LL - 5000000LL;
                b64[i] = (i64)(19 - i) * 70001LL;
                ua64[i] = (i & 1) ? (0xFFFFFFFF00000000ULL + (u64)i) : (u64)(i * 17);
                ub64[i] = (i & 2) ? (0x8000000000000005ULL + (u64)i) : (u64)(i * 19 + 1);
            }
            mul_i64(d64, a64, b64, 19);
            for (int i = 0; i < 19; i++) {
                if (d64[i] != a64[i] * b64[i] + (a64[i] ^ b64[i])) return 5;
            }

            i32 exp_sum32 = 0;
            for (int i = 0; i < 37; i++) exp_sum32 += a32[i];
            if (reduce_sum_i32(a32, 37) != exp_sum32) return 6;

            u16 exp_xor16 = 0;
            for (int i = 0; i < 41; i++) exp_xor16 ^= u16a[i];
            if (reduce_xor_u16(u16a, 41) != (u32)exp_xor16) return 7;

            u64 exp_bytes = 0;
            for (int i = 0; i < 67; i++) exp_bytes += a8[i];
            if (reduce_bytes_u64(a8, 67) != exp_bytes) return 8;

            blend_i32(d32, a32, b32, 37);
            for (int i = 0; i < 37; i++) {
                i32 exp = (a32[i] > b32[i]) ? (a32[i] - b32[i]) : (b32[i] - a32[i]);
                if (d32[i] != exp) return 9;
            }

            blend_u64(ud64, ua64, ub64, 19);
            for (int i = 0; i < 19; i++) {
                u64 exp = (ua64[i] >= ub64[i]) ? ua64[i] : ub64[i];
                if (ud64[i] != exp) return 10;
            }

            for (int i = 0; i < 35; i++) {
                fa[i] = (float)(i - 17) * 0.5f;
                fb[i] = (float)(10 - i) * 0.25f;
            }
            blend_f32(fd, fa, fb, 35);
            for (int i = 0; i < 35; i++) {
                float exp = (fa[i] > fb[i]) ? fa[i] : fb[i];
                if (fd[i] != exp) return 11;
            }

            for (int i = 0; i < 37; i++) dd[i] = (double)(i + 1) * 0.25;
            float fsum = cvt_i32_f32_sum(fa, 3, 35);
            float fref = 0.0f;
            for (int j = 0; j < 35; j++) {
                fref += fa[j] / (float)(((3 + j) * (4 + j)) / 2 + 4);
            }
            if (fsum != fref) return 12;
            double dsum = cvt_i32_f64_sum(dd, 3, 37);
            double dref = 0.0;
            for (int j = 0; j < 37; j++) {
                dref += dd[j] / (double)(((3 + j) * (4 + j)) / 2 + 4);
            }
            if (dsum != dref) return 13;

            float slp_out[4], slp_c[4] = { 1.0f, -2.0f, 3.5f, 4.25f };
            slp_f32_4(slp_out, fa, fb, slp_c);
            for (int i = 0; i < 4; i++) {
                if (slp_out[i] != fa[i] * fb[i] + slp_c[i]) return 14;
            }

            int gv = test_gnu_vectors(5);
            // Reference value computed by hand / cross-checked against `-O0`.
            if (gv == 0) return 15;
            return 100 + has_simd_macro() + (gv & 63);
        }
    "#;

    let no_simd_o0 = emit_wasm_opts(src, false, false, true);
    let no_simd_o1 = emit_wasm_opts(src, true, false, true);
    let simd_o0 = emit_wasm_opts(src, false, true, true);
    let simd_o1 = emit_wasm_opts(src, true, true, true);

    // Without `-msimd128`, no 0xFD-prefixed instruction is emitted.
    for (label, wat) in [("-O0", &no_simd_o0.listing), ("-O", &no_simd_o1.listing)] {
        assert!(
            !wat.contains("v128.") && !wat.contains("i32x4.") && !wat.contains("f32x4."),
            "wasm32 {label} without -msimd128 must emit no v128 instructions"
        );
    }

    // With `-O -msimd128`, auto-vectorization and GNU vectors emit real v128 ops.
    for expected in [
        "v128.load",
        "v128.store",
        "i32x4.add",
        "i16x8.mul",
        "i16x8.extmul_low_i8x16_u",
        "i8x16.shuffle",
        "i64x2.mul",
        "v128.bitselect",
        "f32x4.convert_i32x4_s",
        "f64x2.convert_low_i32x4_s",
        "i16x8.extadd_pairwise_i8x16_u",
    ] {
        assert!(
            simd_o1.listing.contains(expected),
            "expected `{expected}` in `-O -msimd128` WAT output:\n{}",
            simd_o1.listing
        );
    }

    let Some(mut runner) = NodeWorker::spawn() else {
        return;
    };
    let r_no_o0 = match runner.call(&no_simd_o0.image, "main", &["test"], None, "") {
        CallResult::Ok(v) => v,
        CallResult::Err { kind, msg } => panic!("no-simd -O0 failed: {kind}: {msg}"),
    };
    let r_no_o1 = match runner.call(&no_simd_o1.image, "main", &["test"], None, "") {
        CallResult::Ok(v) => v,
        CallResult::Err { kind, msg } => panic!("no-simd -O failed: {kind}: {msg}"),
    };
    let r_simd_o0 = match runner.call(&simd_o0.image, "main", &["test"], None, "") {
        CallResult::Ok(v) => v,
        CallResult::Err { kind, msg } => {
            panic!("simd -O0 failed: {kind}: {msg}\nWAT:\n{}", simd_o0.listing)
        }
    };
    let r_simd_o1 = match runner.call(&simd_o1.image, "main", &["test"], None, "") {
        CallResult::Ok(v) => v,
        CallResult::Err { kind, msg } => {
            panic!("simd -O failed: {kind}: {msg}\nWAT:\n{}", simd_o1.listing)
        }
    };

    assert!(r_no_o0 >= 100, "unexpected failure code {r_no_o0}");
    assert_eq!(r_no_o1, r_no_o0, "-O without -msimd128 must match -O0");
    assert_eq!(
        r_simd_o0,
        r_no_o0 + 1,
        "-O0 -msimd128 must match scalar results and define __wasm_simd128__=1"
    );
    assert_eq!(
        r_simd_o1,
        r_no_o0 + 1,
        "-O -msimd128 must match scalar results and define __wasm_simd128__=1"
    );
}

/// An object whose address goes to an inlined function or into a pointer
/// variable is a value in locals: the read of a 32-bit pointer takes the low
/// word of the address, which is all of it.
#[test]
fn wasm32_objects_behind_an_address_are_in_locals() {
    let src = r#"
        struct V { long long x, y; };
        struct W { int n; struct V v; };
        static inline long long sum(const struct V *v) { return v->x + v->y; }
        long long inlined(long long a, long long b) {
            struct V v = { a, b };
            return sum(&v);
        }
        long long member(long long a, long long b) {
            struct W w = { 1, { a, b } };
            return sum(&w.v) + w.n;
        }
        long long variable(long long a, long long b) {
            struct V v = { a, b }, *p = &v;
            return p->x * p->y;
        }
        int main(void) {
            volatile long long five = 5;
            return inlined(five, 6) != 11 || member(five, 6) != 12 || variable(five, 6) != 30;
        }"#;
    let listing = emit_wasm(src, true, true).listing;
    for name in ["inlined", "member", "variable"] {
        let body = listing
            .split_once(&format!("(func ${name} "))
            .expect(name)
            .1;
        let body = body.split_once("\n  )").expect("the end of a function").0;
        for op in ["global.set", ".load", ".store", "memory."] {
            assert!(!body.contains(op), "{name} has {op}:\n{body}");
        }
    }
    check_wasm_src(&mut NodeWorker::spawn(), src);
}

/// Copies and fills of up to eight words are loads and stores, longer ones
/// the instructions for them. A move may overlap.
#[test]
fn wasm32_short_copies_are_loads_and_stores() {
    let src = r#"
        struct P { int a, b, c, d; };
        void assign(struct P *to, const struct P *from) { *to = *from; }
        void copy7(char *to, const char *from) { __builtin_memcpy(to, from, 7); }
        void copy64(char *to, const char *from) { __builtin_memcpy(to, from, 64); }
        void move16(char *to, const char *from) { __builtin_memmove(to, from, 16); }
        void clear24(char *to) { __builtin_memset(to, 0, 24); }
        void copy65(char *to, const char *from) { __builtin_memcpy(to, from, 65); }
        void clear65(char *to) { __builtin_memset(to, 0, 65); }

        static char from[80], to[80];
        static int check(int copied, char past) {
            for (int i = 0; i < 80; i++) {
                if (to[i] != (i < copied ? from[i] : past)) return 1;
                to[i] = past;
            }
            return 0;
        }
        int main(void) {
            for (int i = 0; i < 80; i++) from[i] = (char)(i + 1), to[i] = -1;
            int failures = 0;
            assign((struct P *)to, (const struct P *)from), failures += check(16, -1);
            copy7(to, from), failures += check(7, -1);
            copy64(to, from), failures += check(64, -1);
            copy65(to, from), failures += check(65, -1);
            move16(to, from), failures += check(16, -1);
            move16(from + 3, from);
            for (int i = 0; i < 16; i++) failures += from[i + 3] != i + 1;
            clear24(to);
            for (int i = 0; i < 80; i++) failures += to[i] != (i < 24 ? 0 : -1);
            clear65(to);
            for (int i = 0; i < 80; i++) failures += to[i] != (i < 65 ? 0 : -1);
            return failures;
        }"#;
    let listing = emit_wasm(src, true, true).listing;
    for (name, bulk) in [
        ("assign", None),
        ("copy7", None),
        ("copy64", None),
        ("move16", None),
        ("clear24", None),
        ("copy65", Some("memory.copy")),
        ("clear65", Some("memory.fill")),
    ] {
        let body = listing
            .split_once(&format!("(func ${name} "))
            .expect(name)
            .1;
        let body = body.split_once("\n  )").expect("the end of a function").0;
        let found = ["memory.copy", "memory.fill"]
            .into_iter()
            .find(|op| body.contains(op));
        assert_eq!(found, bulk, "{name}:\n{body}");
    }
    check_wasm_src(&mut NodeWorker::spawn(), src);
}

/// The golden fib.c module folds to a constant at -O. Keep a separate
/// execution check whose recursive calls depend on a runtime load.
#[test]
fn wasm32_fibonacci_with_a_runtime_input() {
    check_wasm_src(
        &mut NodeWorker::spawn(),
        r#"
        static long fib(int n) {
            return n < 2 ? n : fib(n - 1) + fib(n - 2);
        }
        int main(void) {
            volatile int input = 20;
            return fib(input) != 6765;
        }"#,
    );
}

#[test]
fn wasm32_wat_golden_snapshots() {
    const CURATED: &[&str] = &[
        "fib.c",
        "duff_switch_into_loop.c",
        "inline_switch_jump_table.c",
        "computed_goto_const_static_table.c",
        "struct_by_value_return.c",
        "indirect_call_through_global_fn_ptr.c",
    ];
    let update = std::env::var("UPDATE_WAT_SNAPSHOTS").is_ok();
    let snap_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("snapshots")
        .join("wat");
    if update {
        std::fs::create_dir_all(&snap_dir).expect("create tests/snapshots/wat");
    }
    let mut runner = NodeWorker::spawn();
    for &name in CURATED {
        let src = load_fixture(name);
        let emitted = emit_wasm(&src, true, true);
        let stem = name.strip_suffix(".c").unwrap_or(name);
        let path = snap_dir.join(format!("{stem}.wasm32.wat"));
        if update {
            std::fs::write(&path, &emitted.listing).expect("write WAT snapshot");
        } else {
            let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                panic!(
                    "missing WAT snapshot {}: {e} (run with UPDATE_WAT_SNAPSHOTS=1)",
                    path.display()
                )
            });
            assert_eq!(
                emitted.listing, expected,
                "WAT snapshot mismatch for {name} (run with UPDATE_WAT_SNAPSHOTS=1 to refresh)"
            );
        }
        let Some(runner) = runner.as_mut() else {
            continue;
        };
        let fx = fixture_tables::FIXTURES
            .iter()
            .find(|f| f.name == name)
            .expect("curated fixture in manifest");
        match runner.call(&emitted.image, "main", &[name], None, "") {
            CallResult::Ok(got) => assert_eq!(got, fx.exit, "snapshot fixture {name} exit code"),
            CallResult::Err { kind, msg } => panic!("snapshot fixture {name}: {kind}: {msg}"),
        }
    }
}

#[test]
fn wasm32_freestanding_fixture_corpus_o0_and_o() {
    const SKIP_NON_ILP32_OR_NATIVE: &[&str] = &[
        // 64-bit pointer / long / size_t / address-space assertions:
        "alignof_operator.c",
        "builtin_object_size.c",
        "c99_qualifiers.c",
        "enum_wide_compatible_long.c",
        "offsetof_multi_runtime_subscript.c",
        "pointer_difference_wide.c",
        "pointer_relational_unsigned.c",
        "size_t_is_unsigned.c",
        "sizeof_basic.c",
        "sizeof_expr.c",
        "strict_flex_arrays.c",
        "struct_sizeof.c",
        "typedef_aligned_layout.c",
        "unnamed_field_tagged_type.c",
        // Native machine-code, inline asm, or ELF/Mach-O linker section bounds:
        "asm_template_names_renamed_static.c",
        "function_address_offset_outside_the_text.c",
        "function_alignment_attribute.c",
        "named_code_section_bounds.c",
        "named_data_section_bounds.c",
        // Native frame-pointer-chain walking (`__builtin_frame_address(N > 0)`):
        "builtin_frame_address_levels.c",
        "always_inline_frame_address.c",
        // C17 6.5.2.2p9 UB: indirect call through incompatible `u64` prototype
        // (native register-width test; Wasm `call_indirect` enforces signatures):
        "param_home_width.c",
        "param_entry_conversion.c",
        // VLA exceeds the default 1 MiB wasm32 shadow stack:
        "vla_large_runtime.c",
        "vla_loop_stack_restore.c",
    ];

    let mut runner = NodeWorker::spawn();
    for (optimize, simd128) in [(false, false), (true, false), (true, true)] {
        let mut built = 0usize;
        let mut ran = 0usize;
        let mut mismatches = Vec::new();
        for fx in fixture_tables::FIXTURES {
            if fx.exit == fixture_tables::NO_STATUS || SKIP_NON_ILP32_OR_NATIVE.contains(&fx.name) {
                continue;
            }
            let skip_ilp32 = fx.skipped.iter().any(|&(_, why)| {
                why.contains("LLP64")
                    || why.contains("assembly")
                    || why.contains("SVE")
                    || why.contains("Windows")
                    || why.contains("Mach-O")
                    || why.contains("glibc")
                    || why.contains("Linux")
                    || (!optimize && why.contains("only once -O"))
            });
            if skip_ilp32 {
                continue;
            }
            let src = load_fixture(fx.name);
            let mut opts = CompileOptions {
                freestanding: true,
                wasm_simd128: simd128,
                ..Default::default()
            };
            if src.contains("-ftrivial-auto-var-init=zero") {
                opts.auto_var_init = AutoVarInit::Zero;
            }
            let Ok(prog) = Compiler::with_options(src, Target::Wasm32, opts).compile() else {
                continue;
            };
            let has_host_extern = prog.symbols.iter().any(|s| {
                s.binding.was_referenced
                    && !s.defined_here
                    && !s.name.ends_with(".libcall")
                    && !s.name.starts_with("__")
            });
            if has_host_extern {
                continue;
            }
            let native = NativeOptions {
                output_kind: OutputKind::Executable,
                optimize,
                wasm_simd128: simd128,
                ..Default::default()
            };
            let emitted = match emit_native_reporting(prog, Target::Wasm32, native, None) {
                Ok(e) => e,
                Err(e) => {
                    // Skip fixtures that use unsupported native-only ops
                    // (e.g. target-specific SIMD intrinsics, setjmp, __builtin_return_address).
                    if e.diagnostics()
                        .first()
                        .is_some_and(|d| d.code == Code::UNSUPPORTED)
                    {
                        continue;
                    }
                    mismatches.push(format!(
                        "{} (opt={optimize}, simd={simd128}): emit error: {e}",
                        fx.name
                    ));
                    continue;
                }
            };
            built += 1;
            let Some(runner) = runner.as_mut() else {
                continue;
            };
            ran += 1;
            match runner.call(&emitted.image, "main", &[fx.name], None, "") {
                CallResult::Ok(got) => {
                    if got != fx.exit {
                        mismatches.push(format!(
                            "{} (opt={optimize}, simd={simd128}): expected {}, got {got}",
                            fx.name, fx.exit
                        ));
                    }
                }
                CallResult::Err { kind, msg } => {
                    mismatches.push(format!(
                        "{} (opt={optimize}, simd={simd128}): V8 {kind}: {msg}",
                        fx.name
                    ));
                }
            }
        }
        eprintln!(
            "wasm32 Node.js V8 corpus (opt={optimize}, simd={simd128}): built {built} fixtures, ran {ran}, {} mismatches",
            mismatches.len()
        );
        assert!(
            built >= 1000,
            "expected >=1000 freestanding fixtures to build (opt={optimize}, simd={simd128}), only built {built}"
        );
        assert!(
            mismatches.is_empty(),
            "wasm32 Node.js V8 mismatches (opt={optimize}, simd={simd128}, {} of {ran} ran):\n{}",
            mismatches.len(),
            mismatches
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}

#[test]
fn wasm32_narrowing_keeps_high_words_in_branches_selects_and_unsigned_compares() {
    let src = r#"
#include <stdint.h>

__attribute__((noinline))
static int test_branch_hi64(uint64_t x) {
    if (x) return 11;
    return 22;
}

__attribute__((noinline))
static int test_select_hi64(uint64_t x) {
    return x ? 10 : 20;
}

__attribute__((noinline))
static uint64_t test_shru_hi64(uint64_t x) {
    return x >> 1;
}

__attribute__((noinline))
static uint64_t test_shru_hi64_8(uint64_t x) {
    return x >> 8;
}

__attribute__((noinline))
static int64_t test_shr_zext32_as_i64(uint32_t u) {
    int64_t x = (int64_t)u;
    return x >> 1;
}

__attribute__((noinline))
static int32_t test_shr_sext32(int32_t s) {
    return s >> 1;
}

__attribute__((noinline))
static uint32_t test_shru_u32(uint32_t u) {
    return u >> 1;
}

__attribute__((noinline))
static uint64_t test_var_shru_u32_wide(uint32_t u, unsigned k) {
    return ((uint64_t)u) >> k;
}

__attribute__((noinline))
static uint32_t test_var_shru_masked(uint32_t u, unsigned k) {
    return u >> (k & 31u);
}

__attribute__((noinline))
static uint64_t test_var_shl_wide(unsigned k) {
    return 1ULL << k;
}

__attribute__((noinline))
static uint64_t test_unbounded_phi_overflow(int n) {
    uint64_t acc = 0xFFFFFFFEULL;
    for (int i = 0; i < n; i++) {
        acc += 1ULL;
    }
    return acc >> 1;
}

__attribute__((noinline))
static double test_i64_to_f64_from_u32(uint32_t u) {
    int64_t x = (int64_t)u;
    return (double)x;
}

__attribute__((noinline))
static double test_i32_to_f64(int32_t s) {
    return (double)s;
}

__attribute__((noinline))
static double test_u32_to_f64(uint32_t u) {
    return (double)u;
}

__attribute__((noinline))
static int test_ule_zero_u32(uint32_t x) {
    return x <= 0u ? 1 : 0;
}

__attribute__((noinline))
static int test_ule_zero_u64(uint64_t x) {
    return x <= 0ULL ? 1 : 0;
}

__attribute__((noinline))
static int test_local_addr_fold(int a, int b) {
    struct { int pad[4]; int x; int y; } s;
    s.x = a;
    s.y = b;
    int *p = &s.x;
    return p[0] + p[1];
}

int main(void) {
    if (test_branch_hi64(0x100000000ULL) != 11) return 1;
    if (test_branch_hi64(0ULL) != 22) return 2;
    if (test_select_hi64(0x100000000ULL) != 10) return 3;
    if (test_select_hi64(0ULL) != 20) return 4;
    if (test_shru_hi64(0x100000000ULL) != 0x80000000ULL) return 5;
    if (test_shru_hi64_8(0xFFFFFFFF00000000ULL) != 0x00FFFFFFFF000000ULL) return 6;
    if (test_shr_zext32_as_i64(0x80000000u) != 0x40000000LL) return 7;
    if (test_shr_sext32((int32_t)0x80000000u) != (int32_t)0xC0000000u) return 8;
    if (test_shru_u32(0x80000000u) != 0x40000000u) return 9;
    if (test_var_shru_u32_wide(0x12345678u, 32u) != 0ULL) return 10;
    if (test_var_shru_u32_wide(0x12345678u, 4u) != 0x01234567ULL) return 11;
    if (test_var_shru_masked(0x80000000u, 33u) != 0x40000000u) return 12;
    if (test_var_shl_wide(40u) != (1ULL << 40)) return 13;
    if (test_unbounded_phi_overflow(5) != 0x80000001ULL) return 14;
    if (test_i64_to_f64_from_u32(0x80000000u) != 2147483648.0) return 15;
    if (test_i32_to_f64((int32_t)0x80000000u) != -2147483648.0) return 16;
    if (test_u32_to_f64(0x80000000u) != 2147483648.0) return 17;
    if (test_ule_zero_u32(0u) != 1 || test_ule_zero_u32(1u) != 0) return 18;
    if (test_ule_zero_u32(0x80000000u) != 0 || test_ule_zero_u32(0xFFFFFFFFu) != 0) return 19;
    if (test_ule_zero_u64(0ULL) != 1 || test_ule_zero_u64(0x100000000ULL) != 0) return 20;
    if (test_local_addr_fold(19, 23) != 42) return 21;
    return 0;
}
"#;
    let mut runner = NodeWorker::spawn();
    for optimize in [false, true] {
        let opts = CompileOptions {
            freestanding: true,
            ..Default::default()
        };
        let prog = Compiler::with_options(src.to_string(), Target::Wasm32, opts)
            .compile()
            .expect("compile the ext32 narrowing test");
        let native = NativeOptions {
            output_kind: OutputKind::Executable,
            optimize,
            dump_ssa: optimize,
            ..Default::default()
        };
        let emitted =
            emit_native_reporting(prog, Target::Wasm32, native, None).expect("emit wasm32");
        if optimize {
            assert!(
                emitted.ssa_dump.contains("name=main"),
                "expected --dump-ssa output for wasm32, got:\n{}",
                emitted.ssa_dump
            );
        }
        let Some(runner) = runner.as_mut() else {
            continue;
        };
        assert_eq!(
            runner.call(&emitted.image, "main", &["ext32_adv"], None, ""),
            CallResult::Ok(0),
            "wasm32 ext32 narrowing test failed (opt={optimize})"
        );
    }
}
