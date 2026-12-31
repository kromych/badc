//! The Wasm ILP32 and LP64 data models, the Basic C ABI, `CallOperands`
//! signature metadata, the interpreter's 32-bit pointer and relocation parity,
//! the optimizer's pass policy on Wasm targets, and the frontends' Wasm objects.

use super::{Compiler, Vm, fixture_tables, load_fixture};
use crate::badc_codegen::abi_classify::{AggClass, RegClass, classify_aggregate};
use crate::badc_codegen::diag::{Code, Sink};
#[cfg(feature = "optimizer")]
use crate::badc_codegen::ir::BinOp;
use crate::badc_codegen::ir::Inst;
use crate::badc_codegen::ssa::pipeline::{OptimizedUnit, optimize_unit};
use crate::badc_codegen::target::Target;
use crate::badc_codegen::{LowerMode, NativeOptions, ResolvedImports};
use crate::c5::compiler::{
    AutoVarInit, CompileOptions, StructReturnAbi, host_abi_agg_desc, passes_by_reference,
    struct_return_abi,
};

fn compile_wasm(src: &str, target: Target, freestanding: bool) -> crate::Program {
    let opts = CompileOptions {
        freestanding,
        ..Default::default()
    };
    Compiler::with_options(src.to_string(), target, opts)
        .compile()
        .unwrap_or_else(|e| panic!("failed to compile for {target:?}: {e}"))
}

fn run_wasm_vm(src: &str, target: Target) -> i64 {
    let prog = compile_wasm(src, target, true);
    Vm::new(prog)
        .run()
        .unwrap_or_else(|e| panic!("VM run failed on {target:?}: {e}"))
}

fn optimize_wasm(src: &str, optimize: bool) -> OptimizedUnit {
    let prog = compile_wasm(src, Target::Wasm32, true);
    optimize_wasm_program(&prog, optimize)
}

fn optimize_wasm_program(prog: &crate::Program, optimize: bool) -> OptimizedUnit {
    let native = NativeOptions {
        optimize,
        ..Default::default()
    };
    let imports = ResolvedImports::default();
    let mut sink = Sink::new(Default::default(), prog.diag_control.clone());
    optimize_unit(
        crate::badc_backend::vm::run_ctfe_call,
        prog,
        prog.target,
        &native,
        &imports,
        None,
        LowerMode::Full,
        "wasm32",
        &[],
        &mut sink,
    )
    .expect("optimize_unit on wasm32")
}

/// A frontend supplying SSA can leave a call's declaration for the shared
/// lowering to resolve. In particular, argument counts alone cannot tell
/// the two one-argument calls apart.
#[test]
fn variadic_calls_with_no_extra_arguments_use_the_callee_signature() {
    use crate::badc_codegen::ir::FpMask;
    use crate::badc_codegen::ssa::bodies::{Bodies, SsaBodies};
    use crate::badc_codegen::ssa::build::SsaBuilder;
    use crate::badc_codegen::target::CallConv;

    let src = r#"
        #pragma dylib(lib, "lib.so")
        #pragma binding(lib::external, "external")
        #pragma binding(lib::record, "record")
        int external(int, ...);
        struct large { int fields[8]; };
        struct large record(int, ...);
        int main(void) { return external(42); }
    "#;
    for target in [
        Target::Wasm32,
        Target::Wasm64,
        Target::Wasm32Wasi,
        Target::Wasm64Wasi,
    ] {
        let mut prog = compile_wasm(src, target, true);
        let pc = prog.entry_pc;
        let mut b = SsaBuilder::hand_built(pc, 0, false);
        let n = b.imm(42);
        b.call_ext(0, vec![n], FpMask::EMPTY, false);
        let slot = b.alloc_synthetic_struct(32, 4);
        let ptr = b.local_addr(slot);
        let result = b.call_ext(1, vec![ptr, n], FpMask::EMPTY, false);
        b.set_call_out_slot(result, slot);
        b.call(pc + 2, vec![n], 1, false, FpMask::EMPTY, CallConv::Target);
        let v = b.call(pc + 4, vec![n], 1, false, FpMask::EMPTY, CallConv::Target);
        b.return_(v);
        let mut funcs = vec![b.finish()];
        for (entry, variadic) in [(pc + 2, true), (pc + 4, false)] {
            let mut b = SsaBuilder::hand_built(entry, 1, variadic);
            let v = b.imm(1);
            b.return_(v);
            funcs.push(b.finish());
        }
        prog.bodies = Bodies::new(SsaBodies(funcs));
        let unit = optimize_wasm_program(&prog, false);
        let f = unit.funcs.iter().find(|f| f.ent_pc == pc).unwrap();
        let calls: Vec<_> = f
            .insts
            .iter()
            .filter_map(Inst::call_operands)
            .map(|c| (c.callee_variadic, c.fixed_args))
            .collect();
        assert_eq!(
            calls,
            [(true, 1), (true, 2), (true, 1), (false, 1)],
            "{target:?}"
        );
    }
}

#[cfg(feature = "headers")]
#[test]
fn ilp32_type_sizes_alignments_and_struct_layouts() {
    let src = r#"
        #include <stddef.h>
        #include <stdint.h>

        struct S1 { char a; void *p; };
        struct S2 { int a; void *p; long b; };
        struct S3 { void *p; long long x; };
        struct S4 { char c; long double ld; };

        int main(void) {
            if (sizeof(void *) != 4 || _Alignof(void *) != 4) return 1;
            if (sizeof(int *) != 4 || sizeof(int (*)(void)) != 4) return 2;
            if (sizeof(long) != 4 || _Alignof(long) != 4) return 3;
            if (sizeof(long long) != 8 || _Alignof(long long) != 8) return 4;
            if (sizeof(size_t) != 4 || sizeof(ptrdiff_t) != 4) return 5;
            if (sizeof(intptr_t) != 4 || sizeof(uintptr_t) != 4) return 6;
            if (sizeof(wchar_t) != 4) return 7;
            if (sizeof(long double) != 16 || _Alignof(long double) != 16) return 8;

            if (sizeof(struct S1) != 8 || offsetof(struct S1, p) != 4) return 9;
            if (sizeof(struct S2) != 12 || offsetof(struct S2, b) != 8) return 10;
            if (sizeof(struct S3) != 16 || offsetof(struct S3, x) != 8) return 11;
            if (sizeof(struct S4) != 32 || offsetof(struct S4, ld) != 16) return 12;

            int **pp = (int **)0;
            if ((uintptr_t)(pp + 1) != 4) return 13;
            long *lp = (long *)0;
            if ((uintptr_t)(lp + 1) != 4) return 14;
            long double *ldp = (long double *)0;
            if ((uintptr_t)(ldp + 1) != 16) return 15;

            // C17 6.3.1.8 ILP32 usual arithmetic conversions.
            long s_neg = -1L;
            unsigned int u_one = 1U;
            if (!(s_neg > u_one)) return 16;
            long long ll_neg = -1LL;
            unsigned long ul_one = 1UL;
            if (!(ll_neg < ul_one)) return 17;

            return 0;
        }
    "#;
    assert_eq!(run_wasm_vm(src, Target::Wasm32), 0);
    assert_eq!(run_wasm_vm(src, Target::Wasm32Wasi), 0);
}

#[cfg(feature = "headers")]
#[test]
fn wasm_predefines_and_freestanding_headers() {
    let common = r#"
        #include <stddef.h>
        #include <stdint.h>
        #include <limits.h>
        #include <stdarg.h>
        #include <stdbool.h>
        #include <stdalign.h>
        #include <float.h>
        #include <iso646.h>
        #include <stdnoreturn.h>
        #include <stdatomic.h>

        #if !defined(__wasm__) || !defined(__wasm) || !defined(__wasm32__) || !defined(__wasm32)
        #error missing wasm32 predefines
        #endif
        #if !defined(__ILP32__) || !defined(_ILP32)
        #error missing ILP32 predefines
        #endif
        #if __SIZEOF_POINTER__ != 4 || __SIZEOF_LONG__ != 4 || __SIZEOF_SIZE_T__ != 4
        #error wrong ILP32 sizeof predefines
        #endif
        #if !defined(__wasm_sign_ext__) || !defined(__wasm_bulk_memory__) || !defined(__wasm_nontrapping_fptoint__)
        #error missing wasm baseline feature predefines
        #endif
        #if LONG_MAX != 2147483647L || ULONG_MAX != 4294967295UL
        #error wrong 32-bit long limits
        #endif
        #if SIZE_MAX != 4294967295UL || INTPTR_MAX != 2147483647L || UINTPTR_MAX != 4294967295UL
        #error wrong 32-bit pointer/size limits
        #endif
    "#;
    let freestanding_src = format!(
        "{common}\n#ifdef __wasi__\n#error __wasi__ set on wasm32\n#endif\nint main(void) {{ return 0; }}\n"
    );
    let wasi_src = format!(
        "{common}\n#ifndef __wasi__\n#error __wasi__ missing on wasm32-wasi\n#endif\nint main(void) {{ return 0; }}\n"
    );
    assert_eq!(run_wasm_vm(&freestanding_src, Target::Wasm32), 0);
    assert_eq!(run_wasm_vm(&wasi_src, Target::Wasm32Wasi), 0);
}

#[cfg(feature = "inline-asm")]
#[test]
fn wasm_import_export_attributes_and_asm_guards() {
    let src = r#"
        __attribute__((import_module("env"), import_name("host_log")))
        extern void log_msg(int x);

        __attribute__((export_name("entry_run")))
        int run(int x) {
            asm volatile("" ::: "memory");
            asm volatile("" :: "r"(&x) : "memory");
            return x + 1;
        }

        int main(void) { return run(41); }
    "#;
    let prog = compile_wasm(src, Target::Wasm32, true);
    let imp = prog
        .symbols
        .iter()
        .find(|s| s.name == "log_msg")
        .expect("import symbol");
    assert_eq!(imp.wasm_import_module.as_deref(), Some("env"));
    assert_eq!(imp.wasm_import_name.as_deref(), Some("host_log"));
    let exp = prog
        .symbols
        .iter()
        .find(|s| s.name == "run")
        .expect("export symbol");
    assert_eq!(exp.wasm_export_name.as_deref(), Some("entry_run"));
    assert_eq!(Vm::new(prog).run().expect("run"), 42);

    for bad in [
        "int main(void) { asm(\"nop\"); return 0; }",
        "int main(void) { asm volatile(\"\" ::: \"eax\"); return 0; }",
        "int main(void) { register int x asm(\"r0\") = 1; return x; }",
        "asm(\".text\\nnop\"); int main(void) { return 0; }",
    ] {
        let opts = CompileOptions {
            freestanding: true,
            ..Default::default()
        };
        let err = Compiler::with_options(bad.to_string(), Target::Wasm32, opts)
            .compile()
            .expect_err(&format!("expected wasm asm error for: {bad}"));
        let code = err.diagnostics().first().map(|d| d.code);
        assert!(
            matches!(
                code,
                Some(Code::UNSUPPORTED | Code::ASM_SYNTAX | Code::ASSEMBLER)
            ),
            "unexpected diagnostic for `{bad}`: {err}"
        );
    }
}

#[cfg(feature = "headers")]
#[test]
fn wasm_pointer_casts_zero_extension_and_high_bit() {
    let src = r#"
        #include <stdint.h>

        struct Box { int x; };

        static void *g_hi = (void *)0x80000000U;

        int main(void) {
            void *p = (void *)0x80000000U;
            uintptr_t u = (uintptr_t)p;
            if (u != 0x80000000UL) return 1;
            unsigned long long ull = (unsigned long long)u;
            if (ull != 0x80000000ULL) return 2;
            if ((unsigned long long)(uintptr_t)g_hi != 0x80000000ULL) return 3;

            unsigned long long wide = 0x100000001ULL;
            void *narrow = (void *)wide;
            if (narrow != (void *)1U) return 4;

            int signed_p = (int)p;
            if (!(signed_p < 0)) return 5;
            if ((long long)signed_p != -2147483648LL) return 6;

            struct Box *bp = (struct Box *)0x100000004ULL;
            if ((uintptr_t)bp != 4UL) return 7;

            void *slot = p;
            void *volatile vslot = p;
            if ((unsigned long long)(uintptr_t)slot != 0x80000000ULL) return 8;
            if ((unsigned long long)(uintptr_t)vslot != 0x80000000ULL) return 9;
            return 0;
        }
    "#;
    assert_eq!(run_wasm_vm(src, Target::Wasm32), 0);
}

#[cfg(feature = "headers")]
#[test]
fn wasm_four_byte_static_and_tls_relocations() {
    let src = r#"
        #include <stdint.h>

        int a = 11;
        int b = 22;
        int *p1 = &a;
        int *p2 = &b;
        int *arr[3] = { &a, &b, &a };

        struct Pair { int *x; int *y; int tag; };
        struct Pair pair = { &b, &a, 7 };

        static int inc(int v) { return v + 1; }
        static int dec(int v) { return v - 1; }
        int (*fns[2])(int) = { inc, dec };

        const char *s1 = "hi";
        const char *s2 = "lo";

        _Thread_local int *tp1 = &a;
        _Thread_local int *tp2 = &b;

        static int dispatch(int idx) {
            static void *tabs[2] = { &&L0, &&L1 };
            goto *tabs[idx];
        L0:
            return 100;
        L1:
            return 200;
        }

        int main(void) {
            if (*p1 != 11 || *p2 != 22) return 1;
            if (*arr[0] + *arr[1] + *arr[2] != 44) return 2;
            if (*pair.x != 22 || *pair.y != 11 || pair.tag != 7) return 3;
            if (fns[0](10) != 11 || fns[1](10) != 9) return 4;
            if (s1[0] != 'h' || s2[0] != 'l') return 5;
            if (*tp1 != 11 || *tp2 != 22) return 6;
            if (dispatch(0) != 100 || dispatch(1) != 200) return 7;
            if (sizeof(arr) != 12 || sizeof(fns) != 8 || sizeof(pair) != 12) return 8;
            return 0;
        }
    "#;
    let prog = compile_wasm(src, Target::Wasm32, true);
    let arr_sym = prog.symbols.iter().find(|s| s.name == "arr").unwrap();
    let arr_off = arr_sym.val as u64;
    let arr_relocs: Vec<u64> = prog
        .data_relocs
        .iter()
        .map(|r| r.data_offset)
        .filter(|&o| o >= arr_off && o < arr_off + 12)
        .collect();
    assert_eq!(arr_relocs, vec![arr_off, arr_off + 4, arr_off + 8]);

    let fns_sym = prog.symbols.iter().find(|s| s.name == "fns").unwrap();
    let fns_off = fns_sym.val as u64;
    let fns_relocs: Vec<u64> = prog
        .code_relocs
        .iter()
        .map(|r| r.data_offset)
        .filter(|&o| o >= fns_off && o < fns_off + 8)
        .collect();
    assert_eq!(fns_relocs, vec![fns_off, fns_off + 4]);

    assert_eq!(Vm::new(prog).run().expect("run"), 0);
}

#[test]
fn wasm_basic_c_abi_classification_and_wide_arity() {
    let src = r#"
        struct Empty {};
        struct OneInt { int x; };
        struct OneFloat { struct { float f; } inner; };
        union OneUnion { double d; };
        union TwoUnion { int a; float b; };
        struct TwoInt { int a, b; };
        struct __attribute__((aligned(8))) Padded { int x; };
        typedef int v4i __attribute__((vector_size(16)));

        struct Empty e;
        struct OneInt oi;
        struct OneFloat of;
        union OneUnion ou;
        union TwoUnion tu;
        struct TwoInt ti;
        struct Padded pd;
        __int128 i128v;
        long double ldv;
        v4i vecv;

        int sum70(
            int a0, int a1, int a2, int a3, int a4, int a5, int a6, int a7, int a8, int a9,
            int a10, int a11, int a12, int a13, int a14, int a15, int a16, int a17, int a18, int a19,
            int a20, int a21, int a22, int a23, int a24, int a25, int a26, int a27, int a28, int a29,
            int a30, int a31, int a32, int a33, int a34, int a35, int a36, int a37, int a38, int a39,
            int a40, int a41, int a42, int a43, int a44, int a45, int a46, int a47, int a48, int a49,
            int a50, int a51, int a52, int a53, int a54, int a55, int a56, int a57, int a58, int a59,
            int a60, int a61, int a62, int a63, int a64, long long a65, int a66, long long a67, int a68, int a69
        ) {
            return a0 + a63 + a64 + (int)a65 + a66 + (int)a67 + a68 + a69;
        }

        struct TwoInt make_pair(int x, int y) { struct TwoInt r = { x, y }; return r; }

        int main(void) {
            struct TwoInt p = make_pair(10, 20);
            int s = sum70(
                1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 2, 3, 4LL, 5, 6LL, 7, 8
            );
            return (p.a == 10 && p.b == 20 && s == 36) ? 0 : 1;
        }
    "#;
    let prog = compile_wasm(src, Target::Wasm32, true);
    let abi = Target::Wasm32.abi();
    let ty_of = |name: &str| prog.symbols.iter().find(|s| s.name == name).unwrap().type_;

    let empty_desc = host_abi_agg_desc(&prog.structs, Target::Wasm32, ty_of("e")).unwrap();
    assert_eq!(
        classify_aggregate(&empty_desc, abi, false),
        AggClass::Regs(vec![])
    );
    assert!(!passes_by_reference(
        &prog.structs,
        Target::Wasm32,
        Default::default(),
        ty_of("e"),
        false
    ));

    let oi_desc = host_abi_agg_desc(&prog.structs, Target::Wasm32, ty_of("oi")).unwrap();
    assert_eq!(
        classify_aggregate(&oi_desc, abi, false),
        AggClass::Regs(vec![RegClass::Integer])
    );
    assert!(matches!(
        struct_return_abi(&prog.structs, Target::Wasm32, ty_of("oi")),
        StructReturnAbi::Regs(_)
    ));

    let of_desc = host_abi_agg_desc(&prog.structs, Target::Wasm32, ty_of("of")).unwrap();
    assert_eq!(
        classify_aggregate(&of_desc, abi, false),
        AggClass::Regs(vec![RegClass::Sse])
    );

    let ou_desc = host_abi_agg_desc(&prog.structs, Target::Wasm32, ty_of("ou")).unwrap();
    assert_eq!(
        classify_aggregate(&ou_desc, abi, true),
        AggClass::Regs(vec![RegClass::Sse])
    );

    for indirect in ["tu", "ti", "pd"] {
        let t = ty_of(indirect);
        assert!(
            host_abi_agg_desc(&prog.structs, Target::Wasm32, t).is_none(),
            "{indirect}"
        );
        assert!(
            passes_by_reference(&prog.structs, Target::Wasm32, Default::default(), t, false),
            "{indirect}"
        );
        assert!(
            passes_by_reference(&prog.structs, Target::Wasm32, Default::default(), t, true),
            "{indirect}"
        );
        assert!(
            matches!(
                struct_return_abi(&prog.structs, Target::Wasm32, t),
                StructReturnAbi::OutPtr
            ),
            "{indirect}"
        );
    }

    for wide in ["i128v", "ldv"] {
        let t = ty_of(wide);
        let d = host_abi_agg_desc(&prog.structs, Target::Wasm32, t).unwrap();
        assert_eq!(
            classify_aggregate(&d, abi, false),
            AggClass::Regs(vec![RegClass::Integer, RegClass::Integer])
        );
        assert!(matches!(
            struct_return_abi(&prog.structs, Target::Wasm32, t),
            StructReturnAbi::OutPtr
        ));
    }

    let vec_desc = host_abi_agg_desc(&prog.structs, Target::Wasm32, ty_of("vecv")).unwrap();
    assert_eq!(
        classify_aggregate(&vec_desc, abi, false),
        AggClass::Regs(vec![RegClass::Vector])
    );

    // Verify CallOperands::ret_type_tag and >64 arg/param widths on SSA.
    let opt = optimize_wasm(src, false);
    let sum70 = opt.funcs.iter().find(|f| f.name == "sum70").unwrap();
    assert_eq!(sum70.param_width_bytes(64), 4);
    assert_eq!(sum70.param_width_bytes(65), 8);
    assert_eq!(sum70.param_width_bytes(66), 4);
    assert_eq!(sum70.param_width_bytes(67), 8);
    let main_fn = opt.funcs.iter().find(|f| f.name == "main").unwrap();
    let mut saw_wide_call = false;
    let mut saw_outptr_void = false;
    for inst in main_fn.insts.iter() {
        if let Inst::Call { call, .. } = inst {
            assert!(
                call.ret_type_tag.is_some(),
                "every call must record ret_type_tag"
            );
            if call.args.len() == 70 {
                assert_eq!(call.arg_width_bytes(64), 4);
                assert_eq!(call.arg_width_bytes(65), 8);
                assert_eq!(call.arg_width_bytes(67), 8);
                saw_wide_call = true;
            }
            if call.ret_slot_local != 0 {
                assert!(crate::badc_codegen::types::is_void_ty(
                    call.ret_type_tag.unwrap()
                ));
                saw_outptr_void = true;
            }
        }
    }
    assert!(saw_wide_call && saw_outptr_void);
    assert_eq!(Vm::new(prog).run().expect("run"), 0);
}

#[cfg(feature = "linker")]
#[test]
fn wasm_va_arg_argv_and_long_double_vm() {
    let src = r#"
        #include <stdarg.h>

        struct Big { int a, b, c; };

        static int sum_va(int n, ...) {
            va_list ap, cp;
            va_start(ap, n);
            va_copy(cp, ap);
            int a = va_arg(ap, int);
            long b = va_arg(ap, long);
            long long c = va_arg(ap, long long);
            double d = va_arg(ap, double);
            int *p = va_arg(ap, int *);
            struct Big big = va_arg(ap, struct Big);
            va_end(ap);
            int a2 = va_arg(cp, int);
            va_end(cp);
            if (a != a2) return -1;
            return a + (int)b + (int)c + (int)d + *p + big.a + big.b + big.c;
        }

        static long double add_ld(long double x, long double y) {
            return x + y;
        }

        int main(int argc, char **argv) {
            if (argc != 3) return 1;
            if (argv[0][0] != 'p' || argv[1][0] != 'a' || argv[2][0] != 'b') return 2;
            if (argv[3] != 0) return 3;
            int v = 5;
            struct Big b = { 10, 20, 30 };
            int s = sum_va(6, 1, 2L, 3LL, 4.0, &v, b);
            if (s != 75) return 4;
            long double r = add_ld(1.5L, 2.5L);
            if ((int)r != 4) return 5;
            return 0;
        }
    "#;
    let prog = compile_wasm(src, Target::Wasm32, true);
    let vm = Vm::new(prog).with_args(["prog", "alpha", "beta"]);
    assert_eq!(vm.run().expect("run"), 0);
}

#[cfg(feature = "optimizer")]
#[test]
fn wasm_optimize_unit_pass_policy() {
    let src = r#"
        int branch_phi(int c, int x) {
            int r = 1;
            if (c) r = x + 2;
            return r;
        }
        int load_neg(int *p, int i) {
            return p[i] + p[-1] + p[2];
        }
        long long div64(long long x) {
            return x / 7LL + x % 7LL;
        }
        int div32(int x) {
            return x / 10 + x / 8;
        }
        double fma_cand(double a, double b, double c) {
            return a * b + c;
        }
        int main(void) {
            int a[4] = { 1, 2, 3, 4 };
            return branch_phi(1, 3) + load_neg(a + 1, 1) + (int)div64(20) + div32(40) + (int)fma_cand(2.0, 3.0, 1.0);
        }
    "#;
    // -O0: split_crit_edges runs on Wasm so no critical edge enters a phi block.
    let opt0 = optimize_wasm(src, false);
    for f in &opt0.funcs {
        let succ_graph = crate::badc_codegen::ssa::mem2reg::SuccGraph::current(f);
        let preds = succ_graph.preds();
        for (bi, _) in f.blocks.iter().enumerate() {
            let succs = succ_graph.of(bi as u32);
            if succs.len() > 1 {
                for &s in succs {
                    let has_phi = f.blocks[s as usize]
                        .inst_range
                        .clone()
                        .any(|i| matches!(f.insts[i as usize], Inst::Phi { .. }));
                    if has_phi {
                        assert!(
                            preds[s as usize].len() <= 1,
                            "critical edge {bi}->{s} left unsplit at -O0 in {}",
                            f.name
                        );
                    }
                }
            }
        }
    }

    // -O: no indexed loads/stores, no negative memarg disp, no 64-bit Mulh/Mulhu,
    // no FMA, and no ParamPart/RetPart/AggParts on Wasm.
    let opt1 = optimize_wasm(src, true);
    for f in &opt1.funcs {
        for inst in f.insts.iter() {
            match inst {
                Inst::LoadIndexed { .. } | Inst::StoreIndexed { .. } => {
                    panic!("indexed access emitted on wasm32 in {}", f.name);
                }
                Inst::Load { disp, .. } | Inst::Store { disp, .. } => {
                    assert!(
                        *disp >= 0,
                        "negative displacement {disp} on wasm32 in {}",
                        f.name
                    );
                }
                Inst::Binop {
                    op: BinOp::Mulh | BinOp::Mulhu,
                    ..
                } => {
                    panic!("64-bit Mulh/Mulhu emitted on wasm32 in {}", f.name);
                }
                Inst::Fma { .. } => {
                    panic!("FMA emitted on wasm32 in {}", f.name);
                }
                Inst::ParamPart { .. } | Inst::RetPart { .. } | Inst::AggParts { .. } => {
                    panic!("agg_parts node emitted on wasm32 in {}", f.name);
                }
                _ => {}
            }
        }
    }
}

#[cfg(all(feature = "headers", feature = "optimizer"))]
#[test]
fn wasm_ilp32_offsetof_object_size_and_wide_enum() {
    let src = r#"
        #include <stddef.h>
        #include <stdint.h>

        static uintptr_t first_bss[4];
        static uintptr_t before_bss1 = (uintptr_t)&first_bss - 1;
        static uintptr_t before_bss16 = (uintptr_t)&first_bss - 16;

        struct Mat { char tag; short m[4][5]; };

        enum wide_u { TOP = 0x100000000 };
        enum wide_s { LOW = -1, HIGH = 0x100000000 };

        #define KIND(x) _Generic((x), \
            int: 1, unsigned int: 2, long: 3, unsigned long: 4, \
            long long: 5, unsigned long long: 6, default: 0)

        __attribute__((noinline)) static int check_bos(unsigned char *data) {
            unsigned char *p = data;
            if (__builtin_object_size(*(&p), 0) != (size_t)-1) return 1;
            if (__builtin_object_size(*(&p), 1) != 0xFFFFFFFFUL) return 2;
            if (__builtin_object_size(*(&p), 2) != 0) return 3;
            return 0;
        }

        int main(void) {
            if ((uintptr_t)&first_bss - before_bss1 != 1) return 10;
            if ((uintptr_t)&first_bss - before_bss16 != 16) return 11;

            int neg = -2;
            size_t got = __builtin_offsetof(struct Mat, m[1][neg]);
            size_t want = __builtin_offsetof(struct Mat, m[1]) - 2 * sizeof(short);
            if (got != want) return 12;

            if (KIND((enum wide_u)0) != 6 || KIND(TOP) != 6) return 13;
            if (KIND((enum wide_s)0) != 5 || KIND(HIGH) != 5) return 14;
            if (sizeof(enum wide_u) != 8 || LOW >= 0 || HIGH <= 0) return 15;

            unsigned char buf[8];
            if (check_bos(buf) != 0) return 16;
            return 0;
        }
    "#;
    assert_eq!(run_wasm_vm(src, Target::Wasm32), 0);

    // Also verify `-O` deferred `__builtin_object_size` resolves to 32-bit
    // `(size_t)-1` (`0xFFFF_FFFF`) so all three guards fold away to `return 0`.
    let opt = optimize_wasm(src, true);
    let check_bos = opt.funcs.iter().find(|f| f.name == "check_bos").unwrap();
    assert_eq!(
        check_bos.blocks.len(),
        1,
        "expected check_bos guards to fold at -O on wasm32, blocks: {:?}",
        check_bos.blocks
    );
    match check_bos.blocks[0].terminator {
        crate::badc_codegen::ir::Terminator::Return(Some(v)) => {
            assert!(
                matches!(check_bos.insts[v as usize], Inst::Imm(0)),
                "expected check_bos to fold to Imm(0), got {:?}",
                check_bos.insts[v as usize]
            );
        }
        other => panic!("expected check_bos to fold to Return(0), got {other:?}"),
    }
    // Also verify `-O` folds both a 4-byte relocated pointer in a const struct
    // and the adjacent 4-byte scalar field at offset 4 (`const_global_fold`).
    let const_pair_src = r#"
        struct ConstPair { const char *msg; int tag; };
        static const struct ConstPair CP = { "ok", 42 };
        int read_const_pair(void) {
            if (!CP.msg) return -1;
            return CP.tag + (CP.msg[0] == 'o' ? 1 : 0);
        }
        int main(void) { return read_const_pair() == 43 ? 0 : 1; }
    "#;
    assert_eq!(run_wasm_vm(const_pair_src, Target::Wasm32), 0);
    let opt_cp = optimize_wasm(const_pair_src, true);
    let reader = opt_cp
        .funcs
        .iter()
        .find(|f| f.name == "read_const_pair")
        .unwrap();
    assert_eq!(
        reader.blocks.len(),
        1,
        "expected const_pair null check to fold"
    );
    match reader.blocks[0].terminator {
        crate::badc_codegen::ir::Terminator::Return(Some(v)) => {
            assert!(
                matches!(reader.insts[v as usize], Inst::Imm(43)),
                "expected read_const_pair to fold to Imm(43), got {:?}",
                reader.insts[v as usize]
            );
        }
        other => panic!("expected read_const_pair to fold to Return(43), got {other:?}"),
    }
}

#[test]
fn wasm_jit_rejects_freestanding_and_wasi() {
    let prog = compile_wasm("int main(void) { return 0; }", Target::Wasm32, true);
    let err = crate::jit_run_with_options(&prog, &[], NativeOptions::default(), &mut |_| {})
        .expect_err("JIT must reject Target::Wasm32");
    assert_eq!(
        err.diagnostics().first().map(|d| d.code),
        Some(Code::UNSUPPORTED)
    );

    let prog_wasi = compile_wasm("int main(void) { return 0; }", Target::Wasm32Wasi, true);
    let err_wasi =
        crate::jit_run_with_options(&prog_wasi, &[], NativeOptions::default(), &mut |_| {})
            .expect_err("JIT must reject Target::Wasm32Wasi");
    assert_eq!(
        err_wasi.diagnostics().first().map(|d| d.code),
        Some(Code::UNSUPPORTED)
    );
}

#[cfg(any(
    feature = "c3",
    feature = "hare",
    feature = "modula2",
    feature = "zig",
    feature = "fortran"
))]
#[test]
fn frontends_compile_wasm_and_check_objects_when_linking() {
    let targets = [
        Target::Wasm32,
        Target::Wasm32Wasi,
        Target::Wasm64,
        Target::Wasm64Wasi,
    ];
    let emit_obj = |prog: crate::Program, tgt: Target, label: &str| {
        #[cfg(all(feature = "linker", feature = "target-wasm"))]
        {
            let nopts = NativeOptions {
                output_kind: crate::OutputKind::Relocatable,
                ..Default::default()
            };
            let emitted =
                crate::emit_native_reporting(prog, tgt, nopts, None).expect("emit wasm object");
            assert!(
                emitted.image.starts_with(b"\0asm"),
                "{label} ({tgt:?}) did not emit a WebAssembly object"
            );
            crate::parse_wasm_object(&emitted.image, label).expect("parse emitted wasm object");
        }
        #[cfg(not(all(feature = "linker", feature = "target-wasm")))]
        {
            let _ = (prog, tgt, label);
        }
    };

    for tgt in targets {
        #[cfg(feature = "c3")]
        {
            let mut opts = crate::c3::CompileOptions {
                target: tgt,
                ..Default::default()
            };
            if !tgt.is_wasi() {
                opts = opts.with_feature("NO_LIBC");
            }
            let prog = crate::c3::compile_source_with_options(
                "fn int add(int a, int b) @export(\"c3_add\") => a + b;\n",
                &opts,
            )
            .expect("compile c3 for wasm");
            emit_obj(prog, tgt, "c3");
        }
        #[cfg(feature = "hare")]
        {
            let opts = crate::hare::CheckOptions::new(tgt);
            let src = "let n: int = 0;\n@init fn setup() void = { n = 1; };\n\
                       export @symbol(\"h_add\") fn add(a: int, b: int) int = a + b + n;\n";
            let out =
                crate::hare::compile(&[("add.ha", src)], opts).expect("compile hare for wasm");
            assert_eq!(
                out.program.init_funcs.len(),
                1,
                "{tgt:?}: @init is an init function"
            );
            emit_obj(out.program, tgt, "hare");
        }
        #[cfg(feature = "modula2")]
        {
            let opts = crate::m2::CompileOptions {
                target: tgt,
                ..Default::default()
            };
            let prog = crate::m2::compile_with_options(
                "MODULE Main; VAR x: INTEGER; BEGIN x := 7 END Main.\n",
                opts,
            )
            .expect("compile modula-2 for wasm");
            emit_obj(prog, tgt, "modula2");
        }
        #[cfg(feature = "zig")]
        {
            let opts = crate::zig::CompileOptions {
                target: tgt,
                ..Default::default()
            };
            let prog = crate::zig::compile_source_with_options(
                "export fn z_add(a: i32, b: i32) i32 { return a + b; }\n",
                &opts,
            )
            .expect("compile zig for wasm");
            emit_obj(prog, tgt, "zig");
        }
        #[cfg(feature = "fortran")]
        {
            let opts = crate::fortran::CompileOptions::default().with_target(tgt);
            let prog = crate::fortran::compile_source_with_options(
                "integer function f_add(a, b) bind(c, name='f_add')\n  use iso_c_binding\n  integer(c_int), value :: a, b\n  f_add = a + b\nend function\n",
                &opts,
            )
            .expect("compile fortran for wasm");
            emit_obj(prog, tgt, "fortran");
        }
    }
}

#[test]
fn freestanding_fixture_corpus_matches_manifest_under_wasm32_vm() {
    // Fixtures whose C source explicitly asserts 64-bit pointer/long/size_t
    // widths, native ELF/Mach-O layout/asm behavior, or >256 KiB VM stack.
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
        // VLA exceeds the SSA VM's 256 KiB stack window:
        "vla_large_runtime.c",
        "vla_loop_stack_restore.c",
    ];
    let mut ran = 0usize;
    let mut mismatches = Vec::new();
    for fx in fixture_tables::FIXTURES {
        if fx.exit == fixture_tables::NO_STATUS || SKIP_NON_ILP32_OR_NATIVE.contains(&fx.name) {
            continue;
        }
        // Skip fixtures that assume 64-bit `long` or 64-bit `size_t`, or
        // target-specific assembly/JIT/OS features.
        let skip_ilp32 = fx.skipped.iter().any(|&(_, why)| {
            why.contains("LLP64")
                || why.contains("assembly")
                || why.contains("SVE")
                || why.contains("Windows")
                || why.contains("Mach-O")
                || why.contains("glibc")
                || why.contains("Linux")
                || why.contains("only once -O")
        });
        if skip_ilp32 {
            continue;
        }
        let src = load_fixture(fx.name);
        // Only run strictly freestanding fixtures (those that compile cleanly
        // with `freestanding = true` for `Target::Wasm32`).
        let mut opts = CompileOptions {
            freestanding: true,
            ..Default::default()
        };
        if src.contains("-ftrivial-auto-var-init=zero") {
            opts.auto_var_init = AutoVarInit::Zero;
        }
        let Ok(prog) = Compiler::with_options(src, Target::Wasm32, opts).compile() else {
            continue;
        };
        // Skip fixtures that reference undefined external symbols other than
        // freestanding compiler-rt helpers.
        let has_host_extern = prog.symbols.iter().any(|s| {
            s.binding.was_referenced
                && !s.defined_here
                && !s.name.ends_with(".libcall")
                && !s.name.starts_with("__")
        });
        if has_host_extern {
            continue;
        }
        match Vm::new(prog).with_args([fx.name]).run() {
            Ok(got) => {
                ran += 1;
                if (got as i32) != fx.exit {
                    mismatches.push(format!("{}: expected {}, got {}", fx.name, fx.exit, got));
                }
            }
            // The walker introduces binary128 helpers while lowering, after
            // the source-level extern check. Without the bundled runtime only
            // an unresolved helper from that exact set can be skipped.
            #[cfg(not(feature = "linker"))]
            Err(crate::C5Error::Runtime(ref msg))
                if crate::badc_codegen::types::LONG_DOUBLE_LIBCALLS
                    .iter()
                    .any(|(name, _, _)| msg == &format!("undefined reference to `{name}`")) =>
            {
                continue;
            }
            Err(e) => {
                mismatches.push(format!("{}: VM error: {e}", fx.name));
            }
        }
    }
    eprintln!("wasm32 freestanding VM corpus: ran {ran} fixtures");
    assert!(
        ran >= 100,
        "expected a substantial freestanding corpus under wasm32 VM, only ran {ran}"
    );
    assert!(
        mismatches.is_empty(),
        "wasm32 freestanding VM mismatches ({} of {ran} ran):\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// Each bundled header the registry serves on wasm32-wasi compiles there on
/// its own.
#[test]
fn every_header_served_on_wasm32_wasi_compiles_there() {
    let mut failures = Vec::new();
    for &(name, targets, _) in crate::c5::headers::embedded_headers() {
        if !targets.contains(Target::Wasm32Wasi) {
            continue;
        }
        let src = format!("#include <{name}>\n");
        let opts = CompileOptions::default().with_no_entry_point(true);
        if let Err(e) = Compiler::with_options(src, Target::Wasm32Wasi, opts).compile() {
            failures.push(format!("<{name}>: {e}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
