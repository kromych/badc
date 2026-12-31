use super::*;
use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
use crate::badc_codegen::target::Target;
use crate::{CompileOptions, Compiler};

/// The library calls that the pass leaves of those of function `g`.
fn calls_left(body: &str, target: Target) -> Vec<LibraryFn> {
    let size = if target.is_wasm() || target.is_windows() {
        "unsigned long long"
    } else {
        "unsigned long"
    };
    let src = alloc::format!(
        "typedef {size} size;
         void *malloc(size); void *calloc(size, size); void free(void *); void *realloc(void *, size);
         void h(void *); extern int *kept;
         {body}"
    );
    let opts = CompileOptions::default()
        .with_no_entry_point(true)
        .with_optimize(true);
    let program = Compiler::with_options(src.clone(), target, opts)
        .compile()
        .unwrap_or_else(|e| panic!("{e}: {src}"));
    let mut funcs = produce_ssa_funcs(&program, target, true, true).expect(&src);
    let library = LibraryCalls::of(&program);
    let f = funcs.iter_mut().find(|f| f.name == "g").expect("g");
    crate::badc_codegen::ssa::mem2reg::run(f);
    crate::badc_codegen::passes::constfold::run_one(f);
    run(f, &library);
    crate::badc_codegen::ssa::verify::after_pass(core::slice::from_ref(f), &src);
    let insts = f.blocks.iter().flat_map(|b| b.inst_range.clone());
    insts
        .filter_map(|v| Some(library.get(f, &f.insts[v as usize])?.0))
        .collect()
}

const TARGETS: [Target; 3] = [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64];

/// The function reads and writes the block, tests its address, and frees it.
#[test]
fn a_small_block_that_stays_in_its_function_is_an_object_of_the_frame() {
    for body in [
        "long g(long x) { long *p = malloc(16); p[0] = x; p[1] = x + 1; long r = p[0] * p[1]; free(p); return r; }",
        "int g(int x) { int *p = malloc(4); if (!p) return -1; *p = x; int r = *p; free(p); return r; }",
        "int g(int i) { int *p = calloc(4, 8); p[i & 7] = 3; int r = p[1]; free(p); return r; }",
        // Pointers that a loop steps through the block, one block for each iteration.
        "long g(long n) {
           long s = 0;
           for (long i = 0; i < n; i++) {
             long *p = malloc(32);
             for (long *q = p, k = 0; k < 4; k++) *q++ = i * k;
             for (long k = 0; k < 4; k++) s += p[k];
             free(p);
           }
           return s;
         }",
        // Freed on one of two paths.
        "int g(int x) { int *p = malloc(8); p[1] = x; if (x) { free(p); return 0; } return p[1]; }",
    ] {
        for target in TARGETS {
            assert_eq!(calls_left(body, target), [], "{target:?}: {body}");
        }
    }
}

/// The address leaves the function, or the block is no object of the frame.
#[test]
fn a_block_that_is_needed_as_one_stays_in_the_heap() {
    for body in [
        "void *g(int x) { int *p = malloc(4); *p = x; return p; }",
        "int g(int x) { int *p = malloc(4); *p = x; h(p); return *p; }",
        "int g(int x) { int *p = malloc(4); *p = x; kept = p; return *p; }",
        "int g(int x) { int *p = malloc(4); *p = x; p = realloc(p, 8); p[1] = x; int r = *p; free(p); return r; }",
        "long g(int x) { int *p = malloc(4); *p = x; long r = (long long)p >> 4; free(p); return r; }",
        // One of two blocks, or a null pointer.
        "int g(int x, int *q) { int *p = x ? malloc(4) : q; *p = x; int r = *p; if (x) free(p); return r; }",
        "int g(int x) { int *p = 0; if (x) p = malloc(4); if (p) *p = x; int r = p ? *p : 0; free(p); return r; }",
        // A size that is large, none, or not known.
        "int g(int i) { char *p = malloc(4096); p[i] = 1; int r = p[1]; free(p); return r; }",
        "int g(int i) { char *p = malloc(i); p[0] = 1; int r = p[0]; free(p); return r; }",
        // A block of each iteration is live in the next one.
        "long g(long n) {
           long *last = 0, s = 0;
           for (long i = 0; i < n; i++) {
             long *p = malloc(8);
             *p = i;
             if (last) s += *last;
             last = p;
           }
           return s;
         }",
    ] {
        for target in TARGETS {
            let left = calls_left(body, target);
            assert!(left.contains(&LibraryFn::Malloc), "{target:?}: {body}");
        }
    }
}

/// What the function takes of the frame is bounded.
#[test]
fn the_blocks_of_a_function_share_a_limit() {
    let mut body = alloc::string::String::from("long g(long x) { long s = 0;");
    for k in 0..6 {
        body.push_str(&alloc::format!(
            "{{ long *p = malloc(512); p[x & 63] = x; s += p[{k}]; free(p); }}"
        ));
    }
    body.push_str("return s; }");
    let left = calls_left(&body, Target::LinuxX64);
    assert_eq!(left, [LibraryFn::Malloc, LibraryFn::Free].repeat(2));
}
