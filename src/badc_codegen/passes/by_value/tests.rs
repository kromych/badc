use super::*;
use crate::badc_codegen::passes::ipa_const_param::escaping_functions;
use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
use crate::{CompileOptions, Compiler};

/// The functions of `src` ahead of the pass.
fn lowered(src: &str, target: Target) -> (Vec<FunctionSsa>, Program) {
    let opts = CompileOptions::default()
        .with_no_entry_point(true)
        .with_optimize(true);
    let program = Compiler::with_options(src.into(), target, opts)
        .compile()
        .unwrap_or_else(|e| panic!("{e}: {src}"));
    let mut funcs = produce_ssa_funcs(&program, target, true, true).expect(src);
    for f in funcs.iter_mut() {
        f.short_addresses = target.is_ilp32();
        mem2reg::run(f);
    }
    (funcs, program)
}

fn pass(funcs: &mut [FunctionSsa], program: &Program, target: Target) {
    let escaping = escaping_functions(funcs, program, target);
    let objects = crate::badc_codegen::ssa::alias::data_objects(program);
    let budget = sroa::Budget {
        usable: 8,
        fields: 8,
        caller: 4,
        unaligned: true,
    };
    run(funcs, &escaping, program, &objects, target, budget);
    crate::badc_codegen::ssa::verify::after_pass(funcs, "by_value");
}

/// The functions of `src` as the pass leaves them.
fn passed(src: &str, target: Target) -> Vec<FunctionSsa> {
    let (mut funcs, program) = lowered(src, target);
    pass(&mut funcs, &program, target);
    funcs
}

fn body(funcs: &[FunctionSsa], name: &str) -> alloc::string::String {
    let f = funcs.iter().find(|f| f.name == name).expect(name);
    alloc::format!("{:#?}", f.insts)
}

/// Whether function `f` reads through the address in its first parameter.
fn by_address(funcs: &[FunctionSsa]) -> bool {
    let f = funcs.iter().find(|f| f.name == "f").expect("f");
    let at = param_addresses(f);
    f.insts.iter().any(|i| match i {
        Inst::Load { addr, .. } | Inst::AtomicLoad { addr, .. } => {
            matches!(at[*addr as usize], Some((0, _)))
        }
        _ => false,
    })
}

const TARGETS: [Target; 4] = [
    Target::LinuxX64,
    Target::LinuxAarch64,
    Target::WindowsX64,
    Target::Wasm32,
];

/// The scalar is read whenever the function runs, or the address at each call
/// is that of an object which holds it.
#[test]
fn a_scalar_that_is_only_read_is_passed_by_value() {
    for src in [
        "static long f(const long *p) { return *p * 2; }
         long g(long x, long *q) { return f(&x) + f(q); }",
        // Read behind a test, at objects of the caller and of the unit.
        "static int f(const int *p, int c) { return c ? p[1] : 0; }
         static int t[2];
         int g(int c) { int a[2] = { c, 7 }; t[1] = c; return f(a, c) + f(t, c); }",
        // Read again after a call.
        "int h(void);
         static int f(const int *restrict p) { int a = *p; h(); return a + *p; }
         int g(int x) { return f(&x); }",
        // The function itself and another pass the address on.
        "static int f(const int *p, int n) { return n ? f(p, n - 1) : *p; }
         static int e(const int *p, int n) { return f(p, n) + 1; }
         int g(int x) { return e(&x, 3) + e(&x, 4); }",
        "static int f(const int *n) {
           int a = *n - 1, b = *n - 2;
           return a < 1 ? *n : f(&a) + f(&b);
         }
         int g(int x) { return f(&x); }",
        // Writes that cannot reach the scalar, and one behind the read.
        "static int f(const int *p, int *q) { int t[2]; t[*q & 1] = 1; int a = *p; *q = a; return t[0]; }
         int g(int x) { int y = x; return f(&x, &y) + y; }",
    ] {
        for target in TARGETS {
            let funcs = passed(src, target);
            assert!(!by_address(&funcs), "{target:?}: {src}\n{}", body(&funcs, "f"));
        }
    }
}

/// The address stays where the call could not read the scalar, or could read
/// another value.
#[test]
fn an_address_that_is_needed_is_passed() {
    for src in [
        // The function tests the pointer, or what says that it is one.
        "static int f(const int *p) { return p ? *p : 0; }
         int g(int x) { return f(&x) + f(0); }",
        "static int f(const int *p, int c) { return c ? *p : 0; }
         int g(int x) { return f(&x, 1) + f(0, 0); }",
        "static int f(const int *p, int c) { return c ? *p : 0; }
         int g(const int *q, int c) { return f(q, c); }",
        // Outside of the object, or not all in it.
        "static int f(const int *p, int c) { return c ? *p : 0; }
         int g(int c) { int a[2] = { 1, 2 }; return f(a + 2, c); }",
        "static int f(const long long *p, int c) { return c ? *p : 0; }
         static int t;
         int g(int c) { return f((const long long *)&t, c); }",
        // The object changes ahead of the read.
        "static int f(const int *p, int *q) { *q = 1; return *p; }
         int g(int x) { return f(&x, &x); }",
        "int h(void);
         static int f(const int *p) { h(); return *p; }
         int g(int *q) { return f(q); }",
        "static int f(const int *p) { __asm__ volatile(\"\" : : : \"memory\"); return *p; }
         int g(int *q) { return f(q); }",
        "static int f(const int *p, int *q) { int s = 0; for (int i = 0; i < 9; i++) { s += *p; *q = s; } return s; }
         int g(int x) { return f(&x, &x); }",
        // The function may not come to the read.
        "_Noreturn void h(void);
         static int f(const int *p, int c) { if (c) h(); return *p; }
         int g(const int *q, int c) { return f(q, c); }",
        "static int f(const int *p, int c) { while (c) {} return *p; }
         int g(const int *q, int c) { return f(q, c); }",
        // An access that has to stay as it is.
        "static int f(const volatile int *p) { return *p; }
         int g(int *q) { return f(q); }",
        "static int f(_Atomic int *p) { return *p; }
         int g(_Atomic int *q) { return f(q); }",
        // More than one scalar.
        "static int f(const int *p) { return p[0] + p[1]; }
         int g(const int *q) { return f(q); }",
        // Calls that are not in sight.
        "int f(const int *p) { return *p; }
         int g(int x) { return f(&x); }",
        "static int f(const int *p) { return *p; }
         int (*h)(const int *) = f;
         int g(int x) { return f(&x); }",
        "static __attribute__((used)) int f(const int *p) { return *p; }
         int g(int x) { return f(&x); }",
        "static int f(const int *p, ...) { return *p; }
         int g(int x) { return f(&x, x); }",
    ] {
        for target in TARGETS {
            let (mut funcs, program) = lowered(src, target);
            let before = body(&funcs, "f");
            pass(&mut funcs, &program, target);
            assert_eq!(before, body(&funcs, "f"), "{target:?}: {src}");
        }
    }
}

/// An address also goes to a parameter that is not read, by a function that takes
/// the scalar itself. That parameter stays an integer, and gets no floating value.
#[test]
fn an_argument_that_is_not_read_is_a_zero() {
    let src =
        "static double f(int n, const float *p, const float *q) { return n ? f(n - 1, p, p) : *p; }
               double g(float x) { return f(3, &x, &x); }";
    for target in TARGETS {
        let funcs = passed(src, target);
        assert!(!by_address(&funcs), "{target:?}");
        for f in &funcs {
            for call in f.insts.iter().filter_map(Inst::call_operands) {
                let arg = &f.insts[call.args[2] as usize];
                assert!(matches!(arg, Inst::Imm(0)), "{target:?}: {arg:?}");
                assert!(!call.fp_arg_mask.has(2), "{target:?}");
            }
        }
    }
}

/// The source language has an object of the given size at each address.
#[test]
fn a_scalar_of_a_promised_object_is_passed_by_value() {
    let src = "static int f(const int *p, int c) { return c ? p[1] : 0; }
               int g(const int *q, int c) { return f(q, c); }";
    for target in TARGETS {
        for (size, is_enough) in [(8, true), (7, false), (0, false)] {
            let (mut funcs, program) = lowered(src, target);
            let f = funcs.iter_mut().find(|f| f.name == "f").expect("f");
            f.param_objects = alloc::vec![size].into();
            pass(&mut funcs, &program, target);
            assert_eq!(!by_address(&funcs), is_enough, "{target:?}: {size}");
            let f = funcs.iter().find(|f| f.name == "f").expect("f");
            assert_eq!(f.param_objects, [if is_enough { 0 } else { size }]);
        }
    }
}

/// A constant that the caller stores to an object of its own is the argument.
#[test]
fn a_constant_stored_for_the_call_is_passed() {
    for src in [
        "static long long f(const long long *p, int n) { return n ? f(p, n - 1) : *p; }
         long long g(void) { long long t = 7; return f(&t, 3); }",
        "static long long f(const long long *p, int n) { return n ? f(p, n - 1) : p[1]; }
         long long g(void) { long long t[2] = { 3, 7 }; return f(t, 3); }",
        "struct s { int a; long long b; };
         static long long f(const struct s *p, int n) { return n ? f(p, n - 1) : p->b; }
         long long g(void) { struct s t = { 3, 7 }; return f(&t, 3); }",
    ] {
        for target in TARGETS {
            let funcs = passed(src, target);
            let g = funcs.iter().find(|f| f.name == "g").expect("g");
            let is_seven = |v: ValueId| matches!(g.insts[v as usize], Inst::Imm(7));
            let mut calls = g.insts.iter().filter_map(Inst::call_operands);
            assert!(calls.all(|c| is_seven(c.args[0])), "{target:?} {src}");
        }
    }
}
