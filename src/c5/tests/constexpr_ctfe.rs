//! Tests for C23 `constexpr` objects (6.7.1, 6.6, 6.7.10) and deterministic
//! compile-time function execution (CTFE) through the SSA VM.

use crate::{CStd, CompileOptions, Compiler, Target, Vm};

fn compile_std(std: u32, src: &str) -> Result<crate::Program, crate::C5Error> {
    let opts = CompileOptions::default()
        .with_std(CStd(Some(std)))
        .with_no_entry_point(true);
    Compiler::with_options(src.to_string(), Target::host(), opts).compile()
}

fn run_c23(src: &str) -> i64 {
    let opts = CompileOptions::default().with_std(CStd(Some(202311)));
    let prog = Compiler::with_options(src.to_string(), Target::host(), opts)
        .compile()
        .unwrap_or_else(|e| panic!("compile failed: {e}\nsource:\n{src}"));
    Vm::new(prog)
        .run()
        .unwrap_or_else(|e| panic!("vm run failed: {e}\nsource:\n{src}"))
}

fn assert_c23_err(src: &str, needle: &str) {
    let err = compile_std(202311, src)
        .err()
        .map(|e| e.to_string())
        .unwrap_or_else(|| panic!("expected error containing `{needle}`, but compiled:\n{src}"));
    assert!(
        err.contains(needle),
        "expected error containing `{needle}`, got:\n{err}\nsource:\n{src}"
    );
}

#[test]
fn c23_constexpr_keyword_gating() {
    // Under C17, `constexpr` is an ordinary identifier.
    assert!(
        compile_std(
            201710,
            "int constexpr = 4; int f(void) { return constexpr; }\n"
        )
        .is_ok()
    );

    // Under C23, `constexpr` is a storage-class specifier.
    let rc = run_c23(
        "constexpr int n = 4;\n\
         int a[n];\n\
         int main(void) { return sizeof a == 16 ? 0 : 1; }\n",
    );
    assert_eq!(rc, 0);
}

#[test]
fn c23_constexpr_scalars_file_and_block_scope() {
    let rc = run_c23(
        "constexpr int A = 3;\n\
         constexpr int B = A * 2 + 1;\n\
         static constexpr double PI = 3.5;\n\
         constexpr int *NP = 0;\n\
         static_assert(B == 7);\n\
         static_assert((int)(PI * 2.0) == 7);\n\
         static_assert(NP == 0);\n\
         enum { E = B + 3 };\n\
         static_assert(E == 10);\n\
         struct Bits { int x : A; };\n\
         int main(void) {\n\
             constexpr int loc = 5;\n\
             constexpr int loc2 = loc + A;\n\
             int arr[loc2];\n\
             static_assert(sizeof(arr) == 8 * sizeof(int));\n\
             const int *p = &loc;\n\
             int res = 0;\n\
             switch (loc) {\n\
                 case loc: res = *p + B; break;\n\
                 default: res = -1; break;\n\
             }\n\
             return res == 12 ? 0 : 1;\n\
         }\n",
    );
    assert_eq!(rc, 0);
}

#[test]
fn c23_constexpr_aggregates_and_arrays() {
    let rc = run_c23(
        "struct Pair { int x; int y; };\n\
         constexpr struct Pair GP = { 4, 6 };\n\
         constexpr int GT[] = { 2, 5, 9 };\n\
         int ga[GP.y];\n\
         int gb[GT[1]];\n\
         static_assert(sizeof(ga) == 6 * sizeof(int));\n\
         static_assert(sizeof(gb) == 5 * sizeof(int));\n\
         int main(void) {\n\
             constexpr struct Pair lp = { 3, 7 };\n\
             constexpr int lt[] = { 1, 4, 8 };\n\
             int la[lp.y];\n\
             int lb[lt[2]];\n\
             static_assert(sizeof(la) == 7 * sizeof(int));\n\
             static_assert(sizeof(lb) == 8 * sizeof(int));\n\
             static constexpr struct Pair sp = { 2, 3 };\n\
             int lc[sp.x + sp.y];\n\
             static_assert(sizeof(lc) == 5 * sizeof(int));\n\
             return (lp.x + lt[1] + GP.x + GT[2] == 20) ? 0 : 1;\n\
         }\n",
    );
    assert_eq!(rc, 0);
}

#[test]
fn c23_constexpr_constraints_and_representability() {
    // Storage-class combinations (C23 6.7.1p2).
    assert_c23_err("extern constexpr int x = 1;\n", "extern");
    assert_c23_err("_Thread_local constexpr int x = 1;\n", "_Thread_local");
    assert_c23_err("typedef constexpr int t;\n", "typedef");

    // Missing initializer (C23 6.7.1p3).
    assert_c23_err("constexpr int x;\n", "initializer");
    assert_c23_err("void f(void) { constexpr int x; }\n", "initializer");

    // Forbidden qualifiers / types (C23 6.7.1p5).
    assert_c23_err("constexpr volatile int x = 1;\n", "volatile");
    assert_c23_err("constexpr _Atomic int x = 1;\n", "_Atomic");
    assert_c23_err(
        "struct V { volatile int a; }; constexpr struct V v = { 1 };\n",
        "volatile",
    );

    // Representability (C23 6.7.10p4-p7).
    assert_c23_err("constexpr unsigned int u = -1;\n", "not representable");
    assert_c23_err("constexpr signed char c = 200;\n", "not representable");
    assert_c23_err("constexpr int x = 1.5;\n", "not representable");
    assert_c23_err(
        "constexpr long x = 9223372036854775808.0;\n",
        "out of range",
    );
    assert_c23_err(
        "constexpr unsigned int a[1] = { -1 };\n",
        "not representable",
    );
    assert_c23_err(
        "constexpr signed char b[] = { 200 };\n",
        "not representable",
    );
    assert_c23_err("int g = 1; constexpr int *p = &g;\n", "null pointer");

    // Block-scope non-constant initializer.
    assert_c23_err("void f(int n) { constexpr int x = n; }\n", "constant");

    // Implicit `const` prevents assignment.
    assert_c23_err("void f(void) { constexpr int x = 1; x = 2; }\n", "const");
}

#[test]
fn ctfe_recursive_and_iterative_functions() {
    let rc = run_c23(
        "constexpr int fact(int n) {\n\
             return n <= 1 ? 1 : n * fact(n - 1);\n\
         }\n\
         constexpr int sq(int x) { return x * x; }\n\
         constexpr int sum_sq(int n) {\n\
             int acc = 0;\n\
             for (int i = 1; i <= n; i++) acc += sq(i);\n\
             return acc;\n\
         }\n\
         constexpr int F5 = fact(5);\n\
         constexpr int S4 = sum_sq(4);\n\
         static_assert(F5 == 120);\n\
         static_assert(S4 == 30);\n\
         int arr[fact(4)];\n\
         static_assert(sizeof(arr) == 24 * sizeof(int));\n\
         enum { E_FACT = fact(6) };\n\
         static_assert(E_FACT == 720);\n\
         int main(void) {\n\
             // Also callable at runtime.\n\
             int r = fact(5) + sum_sq(4);\n\
             int res = 0;\n\
             switch (r) {\n\
                 case fact(5) + sum_sq(4): res = 0; break;\n\
                 default: res = 1; break;\n\
             }\n\
             return res;\n\
         }\n",
    );
    assert_eq!(rc, 0);
}

#[test]
fn ctfe_float_and_const_data_reads() {
    let rc = run_c23(
        "constexpr int TABLE[4] = { 10, 20, 30, 40 };\n\
         constexpr int sum_table(void) {\n\
             int s = 0;\n\
             for (int i = 0; i < 4; i++) s += TABLE[i];\n\
             return s;\n\
         }\n\
         constexpr double hypot2(double a, double b) {\n\
             return a * a + b * b;\n\
         }\n\
         static_assert(sum_table() == 100);\n\
         static_assert((int)hypot2(3.0, 4.0) == 25);\n\
         int main(void) {\n\
             constexpr int t = sum_table();\n\
             constexpr double h = hypot2(3.0, 4.0);\n\
             return (t == 100 && h == 25.0) ? 0 : 1;\n\
         }\n",
    );
    assert_eq!(rc, 0);
}

#[test]
fn ctfe_rejects_impure_and_nonterminating_calls() {
    // Mutating a global is rejected.
    assert_c23_err(
        "int g = 0;\n\
         constexpr int impure_write(void) { g = 1; return 1; }\n\
         constexpr int x = impure_write();\n",
        "CTFE",
    );

    // Reading a non-const global is rejected.
    assert_c23_err(
        "int g = 5;\n\
         constexpr int impure_read(void) { return g; }\n\
         constexpr int x = impure_read();\n",
        "CTFE",
    );

    // Infinite loop hits the step limit cleanly instead of hanging.
    assert_c23_err(
        "constexpr int spin(void) { while (1) {} return 0; }\n\
         constexpr int x = spin();\n",
        "step limit",
    );

    // Unbounded recursion hits the depth limit cleanly.
    assert_c23_err(
        "constexpr int inf(int n) { return inf(n + 1); }\n\
         constexpr int x = inf(0);\n",
        "recursion depth",
    );

    // Forward-declared constexpr function without a body yet.
    assert_c23_err(
        "constexpr int later(int x);\n\
         constexpr int v = later(1);\n\
         constexpr int later(int x) { return x; }\n",
        "not defined yet",
    );
}

/// A compile-time evaluation that reaches a function of another unit or of
/// the C library, directly, through the library's binding or through a
/// pointer, is refused as the external call it is.
#[cfg(feature = "headers")]
#[test]
fn ctfe_refuses_an_external_call_by_any_path() {
    for body in [
        "extern int ext_inc(int x);\n\
         constexpr int f(int x) { return ext_inc(x); }",
        "#include <stdlib.h>\n\
         constexpr int f(int x) { return atoi(\"12\") + x; }",
        "extern int ext(int x);\n\
         constexpr int twice(int x) { return x * 2; }\n\
         constexpr int f(int x) { return ext(x); }",
        "constexpr int later(int x);\n\
         constexpr int f(int x) { return later(x); }\n\
         constexpr int twice(int x) { return x * 2; }",
        "#include <string.h>\n\
         constexpr int f(int x) {\n\
             int (*fp)(const char *, const char *) = strcmp;\n\
             return fp(\"a\", \"b\") + x;\n\
         }",
    ] {
        assert_c23_err(
            &format!("{body}\nconstexpr int g = f(1);\n"),
            "CTFE: cannot call external function",
        );
    }
}

fn compile_and_ipsccp(
    src: &str,
) -> (
    crate::Program,
    Vec<crate::badc_codegen::ir::FunctionSsa>,
    usize,
) {
    let opts = CompileOptions::default()
        .with_std(CStd(Some(202311)))
        .with_optimize(true);
    let prog = Compiler::with_options(src.to_string(), Target::host(), opts)
        .compile()
        .unwrap_or_else(|e| panic!("compile failed: {e}\nsource:\n{src}"));
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&prog, Target::host(), false, true)
            .expect("produce_ssa_funcs");
    for f in &mut funcs {
        crate::badc_codegen::ssa::mem2reg::run(f);
    }
    let res = crate::badc_codegen::passes::ipsccp::run(
        crate::badc_backend::vm::run_ctfe_call,
        &mut funcs,
        &prog,
        Target::host(),
        &Default::default(),
        Default::default(),
    );
    for f in &funcs {
        crate::badc_codegen::ssa::verify::check(f)
            .unwrap_or_else(|e| panic!("SSA verify failed on `{}`: {e}", f.name));
    }
    (prog, funcs, res.touched.len())
}

#[test]
fn ipsccp_opportunistic_ctfe_fixed_point_chain() {
    // Plain C functions (not marked `constexpr`), marked `noinline` so the
    // inliner cannot fold them; IPSCCP folds `h(3) -> g(...) -> f(...)` to a
    // fixed point and settles the dead branch guarding an undefined canary.
    let src = "\
        extern void unreachable_canary(void);\n\
        __attribute__((noinline)) static int h(int x) { return x * 2 + 1; }\n\
        __attribute__((noinline)) static int g(int x) {\n\
            int acc = 0;\n\
            for (int i = 1; i <= x; i++) acc += i;\n\
            return acc;\n\
        }\n\
        __attribute__((noinline)) static int f(int n) {\n\
            return n <= 1 ? 1 : n + f(n - 1);\n\
        }\n\
        int main(void) {\n\
            int r = f(g(h(2)));\n\
            if (r != 120) unreachable_canary();\n\
            return r;\n\
        }\n";
    let (_prog, funcs, touched) = compile_and_ipsccp(src);
    assert!(touched > 0, "expected IPSCCP to rewrite a function");
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let has_call_to_fgh = main_fn.insts.iter().any(|inst| {
        matches!(inst, crate::badc_codegen::ir::Inst::Call { target_pc, .. }
            if funcs.iter().any(|f| f.ent_pc == *target_pc && matches!(f.name.as_str(), "f" | "g" | "h")))
    });
    assert!(
        !has_call_to_fgh,
        "expected chained calls f(g(h(2))) to be opportunistically CTFE-folded"
    );
}

#[test]
fn ipsccp_per_site_ctfe_with_distinct_arguments() {
    // Two distinct constant arguments to one `noinline` function: single-constant
    // parameter propagation cannot fold either, but per-site CTFE folds both.
    let src = "\
        __attribute__((noinline)) static int fib(int n) {\n\
            return n <= 1 ? n : fib(n - 1) + fib(n - 2);\n\
        }\n\
        int main(void) {\n\
            return fib(10) + fib(8);\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let any_call = main_fn
        .insts
        .iter()
        .any(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Call { .. }));
    assert!(!any_call, "expected both fib(10) and fib(8) to fold");
    assert!(
        main_fn
            .insts
            .iter()
            .any(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Imm(76))),
        "expected fib(10) + fib(8) == 76"
    );
}

#[test]
fn ipsccp_path_sensitive_purity_preserves_impure_call() {
    // `maybe_mutate(0)` takes the pure path and folds to 42;
    // `maybe_mutate(1)` writes global `g` and MUST remain a runtime call.
    let src = "\
        int g = 0;\n\
        __attribute__((noinline)) static int maybe_mutate(int flag) {\n\
            if (flag) { g = 7; return 10; }\n\
            return 42;\n\
        }\n\
        int main(void) {\n\
            int a = maybe_mutate(0);\n\
            int b = maybe_mutate(1);\n\
            return (a == 42 && b == 10 && g == 7) ? 0 : 1;\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let call_count = main_fn
        .insts
        .iter()
        .filter(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Call { .. }))
        .count();
    assert_eq!(
        call_count, 1,
        "expected pure call maybe_mutate(0) to fold while impure maybe_mutate(1) stays"
    );
    // Also verify runtime execution produces 0.
    assert_eq!(run_c23(src), 0);
}

#[test]
fn ipsccp_trapping_call_does_not_error_or_fold() {
    let src = "\
        __attribute__((noinline)) static int safe_div(int a, int b) {\n\
            return a / b;\n\
        }\n\
        int main(void) {\n\
            int ok = safe_div(20, 4);\n\
            int bad = 0;\n\
            if (ok != 5) bad = safe_div(1, 0);\n\
            return ok + bad == 5 ? 0 : 1;\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    assert!(
        main_fn
            .insts
            .iter()
            .any(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Imm(5))),
        "expected safe_div(20, 4) to fold to 5"
    );
    assert_eq!(run_c23(src), 0);
}

#[test]
fn ipsccp_parameter_range_lattice_settles_guard() {
    let src = "\
        extern void unreachable_canary(void);\n\
        int sink;\n\
        __attribute__((noinline)) static int check(int x) {\n\
            if (x > 10) unreachable_canary();\n\
            sink = x;\n\
            return x + 1;\n\
        }\n\
        int main(void) {\n\
            return check(2) + check(5);\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let check_fn = funcs.iter().find(|f| f.name == "check").expect("check");
    // The entry block's branch `if (x > 10)` must be folded to an unconditional Jmp.
    assert!(
        matches!(
            check_fn.blocks[0].terminator,
            crate::badc_codegen::ir::Terminator::Jmp(_)
        ),
        "expected parameter range [2, 5] to fold `x > 10` to an unconditional jump"
    );
}

/// A byte load carries [0, 255] and the add [2, 257] into the return of
/// `len`, which bounds the parameter of `check`: both guards settle.
#[test]
fn ipsccp_return_range_of_a_loaded_byte_settles_the_callee_guards() {
    let src = "\
        extern void unreachable_canary(void);\n\
        int sink;\n\
        __attribute__((noinline)) static int len(const unsigned char *c) { return 2 + c[1]; }\n\
        __attribute__((noinline)) static void check(int n) {\n\
            if (n < 2 || n > 257) unreachable_canary();\n\
            sink = n;\n\
        }\n\
        int main(int argc, char **argv) {\n\
            (void)argc;\n\
            check(len((const unsigned char *)argv[0]));\n\
            return 0;\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let check_fn = funcs.iter().find(|f| f.name == "check").expect("check");
    let mut b = 0;
    for _ in 0..check_fn.blocks.len() {
        match check_fn.blocks[b].terminator {
            crate::badc_codegen::ir::Terminator::Jmp(t) => b = t as usize,
            crate::badc_codegen::ir::Terminator::Return(_) => return,
            t => panic!("block {b} of `check` ends in {t:?}"),
        }
    }
    panic!("`check` does not reach its return");
}

#[test]
fn ipsccp_addr_const_data_and_string_ctfe() {
    // `const` table load inside IPSCCP + `const char *` argument to a `noinline`
    // pure function both fold in the same fixed point.
    let src = "\
        static const int TAB[4] = { 3, 5, 7, 11 };\n\
        __attribute__((noinline)) static int cstrlen(const char *s) {\n\
            int n = 0;\n\
            while (s[n]) n++;\n\
            return n;\n\
        }\n\
        __attribute__((noinline)) static int dbl(int x) { return x * 2; }\n\
        int main(void) {\n\
            int a = dbl(TAB[2]);\n\
            int b = cstrlen(\"hello\");\n\
            return a + b;\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let any_call = main_fn
        .insts
        .iter()
        .any(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Call { .. }));
    assert!(
        !any_call,
        "expected dbl(TAB[2]) and cstrlen(\"hello\") to fold"
    );
    assert!(
        main_fn
            .insts
            .iter()
            .any(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Imm(19))),
        "expected dbl(7) + cstrlen(\"hello\") == 19"
    );
}

#[test]
fn ipsccp_known_bits_alignment_and_flags() {
    // `(x << 3) & 7` is proven 0 and `(flags | 4) & 4` is proven 4 even when
    // `x` and `flags` are unknown runtime parameters.
    let src = "\
        extern void unreachable_canary(void);\n\
        int check_align(int x, int flags) {\n\
            int low = (x << 3) & 7;\n\
            if (low != 0) unreachable_canary();\n\
            int set = (flags | 4) & 4;\n\
            if (set == 0) unreachable_canary();\n\
            return low + set;\n\
        }\n\
        int main(int argc, char **argv) { (void)argv; return check_align(argc, argc); }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let f = funcs
        .iter()
        .find(|f| f.name == "check_align")
        .expect("check_align");
    assert!(
        matches!(
            f.blocks[0].terminator,
            crate::badc_codegen::ir::Terminator::Jmp(_)
        ),
        "expected KnownBits to fold `((x << 3) & 7) != 0` to unconditional Jmp"
    );
    assert!(
        f.insts
            .iter()
            .any(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Imm(4))),
        "expected `low + set` to fold to 4"
    );
}

#[test]
fn ipsccp_a_kept_call_passes_its_arguments_to_the_callee() {
    // `f(x, 1)` takes `f`'s unknown return while `x` is still unsettled;
    // once `h` returns 0 the call evaluates to 0 at compile time, but its
    // value is already unknown, so the call stays and `f`'s first parameter
    // is not the 17188 the other call passes.
    let src = "\
        static volatile long vol = 3;\n\
        __attribute__((noinline)) static long f(long a, long b) { return a * b; }\n\
        __attribute__((noinline)) static long h(long p) { return p & 0; }\n\
        int main(void) {\n\
            long x = h(vol);\n\
            long r1 = f(17188, vol);\n\
            long r2 = f(x, 1);\n\
            return r1 == 51564 && r2 == 0;\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let f = funcs.iter().find(|f| f.name == "f").expect("f");
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let calls_f = (main_fn.insts.iter())
        .filter(
            |i| matches!(i, crate::badc_codegen::ir::Inst::Call { target_pc, .. } if *target_pc == f.ent_pc),
        )
        .count();
    assert_eq!(calls_f, 2, "both calls of `f` stay");
    assert_eq!(
        f.const_params & 1,
        0,
        "`f`'s first parameter is not constant"
    );
    assert_eq!(run_c23(src), 1);
}

#[test]
fn ipsccp_replaces_uses_of_constant_returning_impure_call() {
    // `bump_and_zero` has a side effect (`counter++`) so the call must stay,
    // but it always returns 0 so `return bump_and_zero();` redirects to `Imm(0)`.
    let src = "\
        int counter = 0;\n\
        __attribute__((noinline)) static int bump_and_zero(void) {\n\
            counter++;\n\
            return 0;\n\
        }\n\
        int main(void) {\n\
            int r = bump_and_zero();\n\
            return r;\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let call_v = main_fn
        .insts
        .iter()
        .position(|inst| matches!(inst, crate::badc_codegen::ir::Inst::Call { .. }))
        .expect("impure call must be preserved") as u32;
    // The return terminator must no longer read `call_v` directly.
    let reads_call = main_fn
        .blocks
        .iter()
        .any(|b| b.terminator.operand() == Some(call_v));
    assert!(
        !reads_call,
        "expected uses of constant-returning impure call to be redirected to Imm(0)"
    );
    assert_eq!(run_c23(src), 0);
}

#[test]
fn ctfe_intra_vm_memoization_and_struct_returns() {
    // `fib(40)` would take 331M calls without intra-VM memoization; with
    // memoization it completes in 41 calls well within the step budget.
    // Also exercises both small (register-returned) and large (indirect
    // out-pointer) struct-returning `constexpr` functions.
    let rc = run_c23(
        "constexpr long fib(int n) {\n\
             return n <= 1 ? (long)n : fib(n - 1) + fib(n - 2);\n\
         }\n\
         static_assert(fib(40) == 102334155L);\n\
         struct Small { int x; int y; };\n\
         constexpr struct Small make_small(int a, int b) {\n\
             struct Small s = { a + 1, b * 2 };\n\
             return s;\n\
         }\n\
         static_assert(make_small(3, 5).x == 4);\n\
         static_assert(make_small(3, 5).y == 10);\n\
         struct Big { long a; long b; long c; long d; };\n\
         constexpr struct Big make_big(long k) {\n\
             struct Big r = { k, k + 1, k + 2, k + 3 };\n\
             return r;\n\
         }\n\
         static_assert(make_big(10).d == 13);\n\
         int arr[make_small(3, 5).y];\n\
         static_assert(sizeof(arr) == 10 * sizeof(int));\n\
         int main(void) {\n\
             return (fib(10) == 55 && make_small(2, 4).y == 8 && make_big(5).c == 7) ? 0 : 1;\n\
         }\n",
    );
    assert_eq!(rc, 0);
}

#[test]
fn ctfe_memo_does_not_skip_forwarded_pointer_mutation() {
    // `fwd` has no Load/Store of its own, only calls `inc(p)`. Calling `fwd(&x)`
    // twice with the same stack address must mutate `x` both times (not hit memo).
    let rc = run_c23(
        "constexpr void inc(int *p) { *p += 1; }\n\
         constexpr int fwd(int *p) { inc(p); return 1; }\n\
         constexpr int run_twice(void) {\n\
             int x = 0;\n\
             fwd(&x);\n\
             fwd(&x);\n\
             return x;\n\
         }\n\
         static_assert(run_twice() == 2);\n\
         int main(void) { return run_twice() == 2 ? 0 : 1; }\n",
    );
    assert_eq!(rc, 0);
}

#[test]
fn ctfe_rejects_reading_relocated_pointer_slot_in_const_struct() {
    // `TAB` holds a relocated pointer to `"hello"`; reading `TAB.s` through CTFE
    // must not silently read raw unrelocated bytes.
    let src = "\
        struct S { const char *s; };\n\
        static const struct S TAB = { \"hello\" };\n\
        __attribute__((noinline)) static int first_ch(const struct S *p) {\n\
            return p->s[0];\n\
        }\n\
        int main(void) { return first_ch(&TAB) == 'h' ? 0 : 1; }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let has_call = main_fn
        .insts
        .iter()
        .any(|i| matches!(i, crate::badc_codegen::ir::Inst::Call { .. }));
    assert!(
        has_call,
        "CTFE must not fold a call that reads a relocated pointer slot"
    );
    assert_eq!(run_c23(src), 0);
}

#[test]
fn ipsccp_ctfe_does_not_fold_pointer_returning_helpers() {
    let src = r#"
        static const char TAG[] = "hello";
        static const char *get_tag(void) { return TAG; }
        static const char *id_ptr(const char *p) { return p + 1; }
        int main(void) {
            const char *a = get_tag();
            const char *b = id_ptr(TAG);
            return (a[0] == 'h' && b[0] == 'e') ? 0 : 1;
        }
    "#;
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let has_call = main_fn
        .insts
        .iter()
        .any(|i| matches!(i, crate::badc_codegen::ir::Inst::Call { .. }));
    assert!(
        has_call,
        "CTFE must not fold a pointer-returning call into a raw integer Imm"
    );
    assert_eq!(run_c23(src), 0);
}

/// A weak definition may be replaced at link time by a strong one in another
/// object, so neither its result nor an evaluation that reaches it through a
/// strong caller is a constant of this unit.
#[test]
fn ipsccp_keeps_the_calls_that_reach_a_weak_definition() {
    let src = "\
        __attribute__((weak, noinline)) int pick(int x) { return x + 1; }\n\
        __attribute__((noinline)) static int twice(int x) { return 2 * pick(x); }\n\
        int main(void) { return pick(41) + twice(41); }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let calls: Vec<&str> = main_fn
        .insts
        .iter()
        .filter_map(|inst| match inst {
            crate::badc_codegen::ir::Inst::Call { target_pc, .. } => funcs
                .iter()
                .find(|f| f.ent_pc == *target_pc)
                .map(|f| f.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(calls, ["pick", "twice"], "both calls stay");
}

/// The size of an `Inst::Mcpy` is its byte count: a copy of more bytes than
/// the callee has values is evaluated, and the evaluation folds the call.
#[test]
fn ctfe_evaluates_a_copy_larger_than_the_frame() {
    let src = "\
        struct big { int a[1024]; };\n\
        __attribute__((noinline)) static int f(int k) {\n\
            struct big x = {{0}};\n\
            x.a[k] = 7;\n\
            struct big y = x;\n\
            return y.a[k];\n\
        }\n\
        int main(void) { return f(3); }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let f = funcs.iter().find(|f| f.name == "f").expect("f");
    assert!(
        f.insts
            .iter()
            .any(|i| matches!(i, crate::badc_codegen::ir::Inst::Mcpy { size: 4096, .. })),
        "the copy reaches the evaluation"
    );
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    assert!(
        !main_fn
            .insts
            .iter()
            .any(|i| matches!(i, crate::badc_codegen::ir::Inst::Call { .. })),
        "f(3) folds"
    );
}

/// A zero-initialized object lies past the initialized bytes of the image;
/// it is still a mutable object the evaluation does not read, so a call
/// that reads one keeps its call.
#[test]
fn ctfe_does_not_read_a_zero_initialized_mutable_object() {
    let src = "\
        static long table[180];\n\
        __attribute__((noinline)) static long sum3(long a, int k) {\n\
            long s = a + k;\n\
            for (int i = 0; i < 3; i++) s += table[i];\n\
            return s;\n\
        }\n\
        long ext(long p) { return sum3(p, 3); }\n\
        int main(void) {\n\
            for (int i = 0; i < 180; i++) table[i] = i + 1;\n\
            return (int)ext(7);\n\
        }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    assert!(
        main_fn
            .insts
            .iter()
            .any(|i| matches!(i, crate::badc_codegen::ir::Inst::Call { .. })),
        "ext(7) reads `table` and stays a call"
    );
}

/// A bit-field store into an uninitialized word leaves the word's other bits
/// indeterminate and the field defined, so a branch on the field read back
/// is no branch the solver may settle: the loop keeps its exit test.
#[cfg(feature = "linker")]
#[test]
#[cfg(feature = "optimizer")]
fn ipsccp_does_not_settle_a_branch_on_an_indeterminate_word() {
    let src = "\
        struct bits { int s : 11; unsigned u : 13; };\n\
        static long long nums[24];\n\
        static void fill(void) {\n\
            unsigned long long s = 0x9E3779B97F4A7C15ULL;\n\
            for (int i = 0; i < 24; i++) {\n\
                s = s * 6364136223846793005ULL + 1442695040888963407ULL;\n\
                nums[i] = (long long)s;\n\
            }\n\
        }\n\
        static int places(void) {\n\
            struct bits b, vb;\n\
            for (int i = 0; i < 24; i++) {\n\
                volatile int vd = 3;\n\
                b.s = vb.s = (int)nums[i];\n\
                b.s /= 3;\n\
                vb.s /= vd;\n\
                if (b.s != vb.s) return 1;\n\
            }\n\
            return 0;\n\
        }\n\
        int main(void) { fill(); return places(); }\n";
    let (body, _) = super::codegen::optimized_function_with(
        src,
        "main",
        super::test_elf_target(),
        CompileOptions::default(),
    );
    assert_eq!(
        body.matches("op=lt").count(),
        2,
        "both loops keep their exit tests:\n{body}"
    );
}

/// A function with a `__try` region does not run under the interpreter; an
/// evaluation at translation time that reaches one gives up and leaves the
/// call, where it had stopped the compiler.
#[cfg(feature = "linker")]
#[test]
#[cfg(all(feature = "optimizer", feature = "inline-asm"))]
fn ctfe_gives_up_at_a_try_region() {
    let src = super::load_fixture("seh_finally.c");
    for &target in super::PE_TARGETS {
        let (body, _) = super::codegen::optimized_function_with(
            &src,
            "main",
            target,
            CompileOptions::default(),
        );
        assert!(!body.is_empty(), "{target:?}");
    }
}

/// `_ReturnAddress` reads the machine's call stack, not an operand: a call
/// of a function returning it stays a call, where the evaluation had folded
/// the interpreter's own frame record in its place.
#[cfg(feature = "linker")]
#[test]
#[cfg(all(feature = "optimizer", badc_x86_64))]
fn ctfe_does_not_run_an_intrinsic_that_reads_the_machine() {
    let src = super::load_fixture("msvc_intrinsics_self_declared.c");
    let (body, _) = super::codegen::optimized_function_with(
        &src,
        "main",
        Target::WindowsX64,
        CompileOptions::default(),
    );
    assert_eq!(body.matches(" Call {").count(), 2, "{body}");
}

/// An object defined in another unit is that unit's: a function that reads
/// one and writes another keeps its call, where the evaluation had read the
/// first as zero, skipped the store and deleted the call.
#[test]
fn ctfe_does_not_touch_another_units_objects() {
    let src = "\
        extern int flag;\n\
        extern int out;\n\
        __attribute__((noinline)) static void touch(void) { if (flag) out = 1; }\n\
        int main(void) { touch(); return out; }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    assert!(
        main_fn
            .insts
            .iter()
            .any(|i| matches!(i, crate::badc_codegen::ir::Inst::Call { .. })),
        "touch() stays a call"
    );
}

/// A function whose entry runs a profiling hook or carries a patch site does
/// more than its body at each call: its calls stay, while those of a function
/// without one fold.
#[test]
fn ipsccp_keeps_the_calls_of_a_hooked_entry() {
    let src = "\
        __attribute__((noinline)) static int add(int a, int b) { return a + b; }\n\
        __attribute__((noinline)) static int mul(int a, int b) { return a * b; }\n\
        int main(void) { return add(2, 3) + mul(4, 5); }\n";
    let opts = CompileOptions::default().with_optimize(true);
    let prog = Compiler::with_options(src.to_string(), Target::host(), opts)
        .compile()
        .expect("compile");
    let mut funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&prog, Target::host(), false, true)
            .expect("produce_ssa_funcs");
    for f in &mut funcs {
        crate::badc_codegen::ssa::mem2reg::run(f);
    }
    let ent = |name: &str| funcs.iter().find(|f| f.name == name).expect(name).ent_pc;
    let (add, mul) = (ent("add"), ent("mul"));
    let hooked = alloc::collections::BTreeSet::from([add]);
    crate::badc_codegen::passes::ipsccp::run(
        crate::badc_backend::vm::run_ctfe_call,
        &mut funcs,
        &prog,
        Target::host(),
        &hooked,
        Default::default(),
    );
    let main_fn = funcs.iter().find(|f| f.name == "main").expect("main");
    let calls: Vec<usize> = (main_fn.insts.iter())
        .filter_map(|i| match i {
            crate::badc_codegen::ir::Inst::Call { target_pc, .. } => Some(*target_pc),
            _ => None,
        })
        .collect();
    assert!(calls.contains(&add), "the hooked call stays");
    assert!(!calls.contains(&mul), "the other folds");
}

/// A call whose result is floating point still reaches its callee, so the
/// arguments the callee passes on join their callees' parameters.
#[test]
fn ipsccp_a_call_with_a_floating_point_result_reaches_its_callee() {
    let src = "\
        extern int sink(int);\n\
        __attribute__((noinline)) static int shared(int x) { return sink(x) + x; }\n\
        __attribute__((noinline)) static double via_fp(int y) { return (double)shared(y); }\n\
        int main(void) { return shared(123) + (int)via_fp(456); }\n";
    let (_prog, funcs, _touched) = compile_and_ipsccp(src);
    let shared = funcs.iter().find(|f| f.name == "shared").expect("shared");
    assert!(
        (shared.insts.iter())
            .any(|i| matches!(i, crate::badc_codegen::ir::Inst::ParamRef { idx: 0, .. })),
        "`shared` keeps its parameter: via_fp passes it 456"
    );
}
