//! Tests for the optional pointer-tracking mode.
//!
//! Tracking is opt-in via `Vm::with_pointer_tracking`. With it on, every
//! load/store into the heap region consults the allocations table and
//! turns dangling-pointer access into a `Runtime` error.

use super::{compile_str, run_str, try_run_fixture};
use crate::Vm;

fn expect_error_containing(name: &str, needle: &str) {
    match try_run_fixture(name) {
        Err(e) => {
            let msg = e.to_string();
            assert!(
                msg.contains(needle),
                "expected error containing {:?}, got {:?}",
                needle,
                msg,
            );
        }
        Ok(code) => panic!(
            "expected error containing {:?}, but program exited with {}",
            needle, code
        ),
    }
}

#[cfg(feature = "headers")]
#[test]
fn use_after_free_is_caught() {
    expect_error_containing("use_after_free.c", "use-after-free");
}

#[cfg(feature = "headers")]
#[test]
fn double_free_is_caught() {
    expect_error_containing("double_free.c", "double free");
}

#[cfg(feature = "headers")]
#[test]
fn heap_oob_read_is_caught() {
    // p[100] lands far past the 8-byte allocation -- not inside any live
    // allocation, so the access check rejects it.
    expect_error_containing("oob_read.c", "out-of-bounds");
}

#[cfg(feature = "headers")]
#[test]
fn correct_allocate_then_free_is_silent() {
    // bst_free.c builds a small tree, then frees every node post-order
    // and returns 0. No use-after-free; tracking should not trip.
    let result = try_run_fixture("bst_free.c");
    assert_eq!(result.unwrap(), 0);
}

#[cfg(feature = "headers")]
#[test]
fn long_lived_allocations_are_silent() {
    // binary_search_tree.c never frees -- every alloc stays live for the
    // whole run, so the access check should never see a freed entry.
    let result = try_run_fixture("binary_search_tree.c");
    assert_eq!(result.unwrap(), 0);
}

#[cfg(feature = "headers")]
#[test]
fn memset_overrunning_allocation_is_caught() {
    // memset(p, 0, 100) where p is an 8-byte alloc -- the block check sees
    // the run extends past the allocation and emits a single OOB error.
    expect_error_containing("memset_oob.c", "out-of-bounds");
}

#[cfg(feature = "headers")]
#[test]
fn memcpy_with_oversized_source_is_caught() {
    // memcpy reads 100 bytes from an 8-byte src -- flagged at the source
    // pointer before any bytes are copied.
    expect_error_containing("memcpy_oob_src.c", "out-of-bounds");
}

#[cfg(feature = "headers")]
#[test]
fn memcpy_with_oversized_destination_is_caught() {
    // memcpy writes 100 bytes into an 8-byte dst -- src is fine, dst trips
    // the block check.
    expect_error_containing("memcpy_oob_dst.c", "out-of-bounds");
}

// ---- Code/data segregation ----

fn expect_either(name: &str, a: &str, b: &str) {
    match super::try_run_fixture(name) {
        Err(e) => {
            let msg = e.to_string();
            assert!(
                msg.contains(a) || msg.contains(b),
                "expected error containing {:?} or {:?}, got {:?}",
                a,
                b,
                msg,
            );
        }
        Ok(code) => panic!(
            "expected error containing {:?} / {:?}, but program exited with {}",
            a, b, code
        ),
    }
}

#[test]
fn dereferencing_a_function_pointer_is_refused() {
    // *fp where fp = target. The function pointer carries the CODE_BASE
    // bias, so the load lands in the code segment and the access check
    // refuses it.
    expect_either(
        "code_as_data.c",
        "code is not data",
        "is not a data pointer",
    );
}

#[test]
fn calling_a_forged_code_pointer_is_refused() {
    // `fp = 42; fp(0);` -- 42 isn't in the code address space, so Jsri's
    // decode rejects it instead of jumping to a garbage PC.
    expect_either(
        "forge_code_pointer.c",
        "non-code address",
        "is not a code pointer",
    );
}

/// GNU C labels as values: `goto *` must reach a label of the function
/// that runs it. An integer whose bits decode to the entry block ran the
/// function again forever; one decoding past the last block indexed out
/// of range. A label of another function, a label's address moved by a
/// byte, and the block after the label's are no label addresses either.
#[test]
fn a_computed_goto_to_a_value_that_is_no_label_address_is_refused() {
    let elsewhere = "void *other;\n\
        void take(void) { other = &&there; there: return; }\n";
    for (setup, operand) in [
        ("", "(void *)(long)12345"),
        ("", "(void *)(long)(1 << 30)"),
        ("take();", "other"),
        ("", "(char *)&&here + 1"),
        ("", "(char *)&&here + (1 << 20)"),
    ] {
        let src = format!(
            "{elsewhere}int main(void) {{ {setup} void *p = {operand}; goto *p; \
             here: return 0; }}\n"
        );
        let err = Vm::new(compile_str(&src)).run().expect_err(operand);
        assert!(
            err.to_string().contains("is not the address of a label"),
            "{operand}: {err}"
        );
    }
}

/// A label address and a return address are positions in a function's
/// code, not functions: none equals a function pointer, and a call through
/// one stops instead of running the function whose pointer has its bits.
#[test]
fn a_call_through_a_label_or_return_address_is_refused() {
    // The calls in `first`'s entry block return to offsets that span the
    // functions' entry points, which the first function's positions in its
    // first block once shared their bits with.
    let defs = "typedef int fn(int);\n\
        void *code[18];\n\
        void *ret(void);\n\
        void first(void) {\n\
          code[0] = ret(); code[1] = ret(); code[2] = ret(); code[3] = ret();\n\
          code[4] = ret(); code[5] = ret(); code[6] = ret(); code[7] = ret();\n\
          code[8] = ret(); code[9] = ret(); code[10] = ret(); code[11] = ret();\n\
          code[12] = ret(); code[13] = ret(); code[14] = ret(); code[15] = ret();\n\
          code[16] = &&here;\n\
          here: code[17] = &&there;\n\
          there: return;\n\
        }\n\
        void *ret(void) { return __builtin_return_address(0); }\n\
        #define F(n) int f##n(int x) { return x + n; }\n\
        F(0) F(1) F(2) F(3) F(4) F(5) F(6) F(7) F(8) F(9) F(10) F(11) F(12) F(13)\n\
        F(14) F(15) F(16) F(17) F(18) F(19) F(20) F(21) F(22) F(23) F(24) F(25)\n\
        F(26) F(27) F(28) F(29) F(30) F(31) F(32) F(33) F(34) F(35) F(36) F(37)\n\
        fn *const fns[] = {f0, f1, f2, f3, f4, f5, f6, f7, f8, f9, f10, f11, f12,\n\
          f13, f14, f15, f16, f17, f18, f19, f20, f21, f22, f23, f24, f25, f26, f27,\n\
          f28, f29, f30, f31, f32, f33, f34, f35, f36, f37};\n";
    let compare = "int main(void) {\n\
          first();\n\
          int equal = 0;\n\
          for (int i = 0; i < 18; i++)\n\
            for (int j = 0; j < 38; j++)\n\
              equal += code[i] == (void *)fns[j] || code[i] == (void *)first;\n\
          return equal;\n\
        }\n";
    assert_eq!(run_str(&format!("{defs}{compare}")), 0);
    for which in [0, 15, 16] {
        let call = format!("int main(void) {{ first(); return ((fn *)code[{which}])(0); }}\n");
        let err = Vm::new(compile_str(&format!("{defs}{call}")))
            .run()
            .expect_err("a call through a code position");
        assert!(
            err.to_string()
                .contains("is a label or return address, not a function"),
            "code[{which}]: {err}"
        );
    }
}

#[cfg(feature = "headers")]
#[test]
fn negative_size_argument_is_caught() {
    // memset(p, 0, -1) used to walk the address space (and accidentally
    // trip the code-segment guard). With the new size validation it
    // surfaces a clear "negative size" error at the intrinsic boundary.
    expect_error_containing("negative_size_memset.c", "negative size");
}

// ---- Allocation functions ----

/// C99 7.20.3: space that cannot be allocated is a null pointer, with
/// `errno` set to ENOMEM as the C libraries set it, and a failed `realloc`
/// leaves the old object as it was. The guest memory stops at 4 GiB, so
/// the terabyte `calloc` a native C library grants lazily is refused too.
#[cfg(feature = "headers")]
#[test]
fn an_allocation_the_interpreter_cannot_hold_is_a_null_pointer() {
    let src = "#include <errno.h>\n\
        int main(void) {\n\
            errno = 0;\n\
            if (malloc((size_t)-1 / 2) || errno != ENOMEM) return 1;\n\
            errno = 0;\n\
            if (malloc((size_t)-1) || errno != ENOMEM) return 2;\n\
            errno = 0;\n\
            if (calloc((size_t)-1 / 2, 4) || errno != ENOMEM) return 3;\n\
            errno = 0;\n\
            if (calloc(1, (size_t)1 << 40) || errno != ENOMEM) return 4;\n\
            unsigned char *q = calloc(4, 4);\n\
            if (!q) return 5;\n\
            for (int i = 0; i < 16; i++) if (q[i]) return 6;\n\
            memcpy(q, \"keep\", 5);\n\
            errno = 0;\n\
            if (realloc(q, (size_t)-1 / 2) || errno != ENOMEM) return 7;\n\
            if (memcmp(q, \"keep\", 5)) return 8;\n\
            unsigned char *r = realloc(q, 64);\n\
            if (!r || memcmp(r, \"keep\", 5)) return 9;\n\
            unsigned char *s = realloc(0, 8);\n\
            void *z1 = malloc(0), *z2 = malloc(0);\n\
            if (!s || (z1 && z1 == z2)) return 10;\n\
            if (read(-1, r, (size_t)-1 / 2) != -1) return 11;\n\
            free(r); free(s); free(z1); free(z2);\n\
            return 0;\n\
        }\n";
    assert_eq!(run_str(src), 0);
}

/// C17 7.22.3p1: an allocation's address suits any object of fundamental
/// alignment, whatever the length of the argument strings stored ahead of
/// the heap; a pointer's low bit is then free to carry a tag.
#[cfg(feature = "headers")]
#[test]
fn every_allocation_is_aligned_for_any_fundamental_type() {
    let src = "#include <stddef.h>\n#include <stdint.h>\n#include <stdlib.h>\n\
        static int misaligned(void *p) { return (uintptr_t)p % _Alignof(max_align_t) != 0; }\n\
        int main(void) {\n\
            if (misaligned(malloc(1)) || misaligned(malloc(24))) return 1;\n\
            if (misaligned(calloc(3, 5)) || misaligned(realloc(0, 9))) return 2;\n\
            long *p = malloc(sizeof *p);\n\
            *(long *)(((uintptr_t)p | 1) & ~(uintptr_t)1) = 42;\n\
            return *p != 42;\n\
        }\n";
    for len in 1..=16 {
        let vm = Vm::new(compile_str(src)).with_pointer_tracking();
        let exit = vm.with_args(["a".repeat(len)]).run().expect("run");
        assert_eq!(exit, 0, "an argument of {len} bytes");
    }
}

#[cfg(feature = "headers")]
#[test]
fn a_fill_or_resize_past_the_interpreters_memory_is_a_runtime_error() {
    // The size is checked against the memory before anything is built for
    // it; an unknown pointer is as `free` reports it.
    for (body, needle) in [
        (
            "char *p = malloc(8); memset(p, 0, (size_t)-1 / 2);",
            "past memory len",
        ),
        ("char c; realloc(&c, 8);", "realloc of unknown pointer"),
    ] {
        let src = format!("int main(void) {{ {body} return 0; }}\n");
        let err = Vm::new(compile_str(&src)).run().expect_err(body);
        assert!(err.to_string().contains(needle), "{body}: {err}");
    }
}

#[test]
fn the_null_page_protects_member_offsets_and_low_integer_addresses() {
    for body in [
        "struct node { long long x; int y; }; struct node *p = 0; return p->y;",
        "int *p = (void *)2; *p = 1; return 0;",
        "return *(volatile unsigned char *)4095;",
    ] {
        let src = format!("int main(void) {{ {body} }}");
        for tracked in [false, true] {
            for target in crate::Target::ALL {
                let p = crate::Compiler::with_target(src.clone(), target)
                    .compile()
                    .expect("compile");
                let vm = Vm::new(p);
                let vm = if tracked {
                    vm.with_pointer_tracking()
                } else {
                    vm
                };
                let err = vm.run().expect_err(body).to_string();
                assert!(
                    err.contains("null pointer dereference"),
                    "{target:?}, tracked={tracked}, {body}: {err}"
                );
            }
        }
    }
}

#[test]
fn linked_data_and_thread_local_initializers_move_above_the_null_page() {
    let src = r#"
        int a[3] = { 41, 42, 43 };
        int *p = a + 1;
        static const char *text = "hello" + 1;
        _Thread_local int *t = a + 2;
        int main(void) {
            if ((__UINTPTR_TYPE__)a < 4096) return 1;
            if (p != a + 1 || *p != 42) return 2;
            if (t != a + 2 || *t != 43) return 3;
            return text[0] != 'e';
        }
    "#;
    for target in crate::Target::ALL {
        let program = crate::Compiler::with_target(src.to_string(), target)
            .compile()
            .expect("compile");
        assert_eq!(
            Vm::new(program).with_pointer_tracking().run().unwrap(),
            0,
            "{target:?}"
        );
    }
}

/// A load, a store or a copy through a null pointer is a run-time error in
/// every run. A zero-length copy touches no byte.
#[cfg(feature = "headers")]
#[test]
fn a_null_pointer_dereference_is_caught() {
    let run = |body: &str| {
        let src = format!("#include <string.h>\nint main(void) {{ int *p = 0; {body} }}\n");
        Vm::new(compile_str(&src)).run().map_err(|e| e.to_string())
    };
    for (body, what) in [
        ("*p = 1; return 0;", "store of 4 bytes at 0x0"),
        ("return *p;", "load of 4 bytes at 0x0"),
        (
            "int q = 2; memcpy(p, &q, 4); return 0;",
            "copy to of 4 bytes at 0x0",
        ),
        ("memset(p, 0, 4); return 0;", "store of 4 bytes at 0x0"),
        ("return (int)strlen((char *)8);", "load of 1 bytes at 0x8"),
    ] {
        let err = run(body).expect_err(body);
        assert!(
            err.contains(&format!("null pointer dereference: {what}")),
            "{body}: {err}"
        );
    }
    assert_eq!(run("memcpy(p, p, 0); return 3;"), Ok(3));
}
