//! WebAssembly extended proposals (`-mtail-call`, `-fwasm-exceptions`,
//! `-matomics`) and 64-bit WebAssembly (`wasm64`, `wasm64-wasi`) tests.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::OnceLock;

use super::node::{CallResult, NodeWorker, Unsupported, WasiRunResult};
use super::wasm32::{object_reloc_types, read_u32_leb};
use super::{
    Compiler, fixture_tables, link_wasm_items, link_wasm_objects, load_fixture, unique_temp_path,
};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::target::Target;
use crate::badc_codegen::{NativeOptions, OutputKind};
use crate::c5::compiler::{AutoVarInit, CompileOptions};
use crate::runtime::embedded_runtime;
use crate::{NativeEmit, emit_native_reporting};
use crate::{
    WasmIndexTypes, WasmLinkItem, WasmLinkOptions, WasmObject, parse_wasm_object, wasm_index_types,
};

#[derive(Clone, Copy, Default)]
struct WasmExtFlags {
    optimize: bool,
    simd128: bool,
    tail_call: bool,
    exceptions: bool,
    atomics: bool,
    listing: bool,
}

fn compile_emit_wasm(
    src: &str,
    target: Target,
    output_kind: OutputKind,
    flags: WasmExtFlags,
) -> Result<NativeEmit, crate::badc_codegen::C5Error> {
    let copts = CompileOptions {
        freestanding: !target.is_wasi(),
        no_entry_point: true,
        wasm_simd128: flags.simd128,
        wasm_tail_call: flags.tail_call,
        wasm_exceptions: flags.exceptions,
        wasm_atomics: flags.atomics,
        ..Default::default()
    };
    let prog = Compiler::with_options(src.to_string(), target, copts).compile()?;
    let nopts = NativeOptions {
        output_kind,
        optimize: flags.optimize,
        listing: flags.listing,
        wasm_simd128: flags.simd128,
        wasm_tail_call: flags.tail_call,
        wasm_exceptions: flags.exceptions,
        wasm_atomics: flags.atomics,
        ..Default::default()
    };
    emit_native_reporting(prog, target, nopts, None)
}

fn wasm_section_ids(bytes: &[u8]) -> Vec<u8> {
    let mut ids = Vec::new();
    let mut pos = 8usize;
    while pos < bytes.len() {
        let id = bytes[pos];
        pos += 1;
        let len = read_u32_leb(bytes, &mut pos) as usize;
        ids.push(id);
        pos += len;
    }
    ids
}

#[test]
fn wasm_object_checks_local_indices_before_tracing_relocations() {
    let bytes = compile_emit_wasm(
        "static int local_value = 7;
         static int read_value(void) { return local_value; }
         static int (*const callbacks[])(void) = {read_value};
         int run(unsigned i) { return callbacks[i](); }",
        Target::Wasm32,
        OutputKind::Relocatable,
        WasmExtFlags::default(),
    )
    .unwrap()
    .image;
    let options = WasmLinkOptions {
        no_entry: true,
        gc_sections: true,
        exports: vec!["run".to_string()],
        pull_compiler_rt: false,
        ..Default::default()
    };
    let link = |bytes: &[u8]| {
        let obj = parse_wasm_object(bytes, "unit.o")?;
        link_wasm_objects(vec![obj], &options)
    };
    link(&bytes).unwrap();
    // The segment follows the data name. The function index precedes
    // the one-byte length of the function name.
    for (name, data) in [("callbacks", true), ("read_value", false)] {
        let start = bytes
            .windows(name.len())
            .position(|w| w == name.as_bytes())
            .unwrap();
        let mut damaged = bytes.clone();
        damaged[if data { start + name.len() } else { start - 2 }] = 0x1c;
        let err = parse_wasm_object(&damaged, "unit.o").unwrap_err();
        assert_eq!(err.diagnostics()[0].code, Code::MALFORMED_INPUT);
        let message = err.to_string();
        assert!(
            message.contains("unit.o") && message.contains(name),
            "{message}"
        );
    }

    let mut seed = 42u32;
    for i in 0..bytes.len() {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let mut damaged = bytes.clone();
        damaged[i] ^= (seed >> 24) as u8;
        if let Ok(module) = link(&damaged) {
            assert!(module.starts_with(b"\0asm"));
        }
    }
}

#[test]
fn wasm_extern_arrays_have_no_storage_in_declaring_objects() {
    let mut runner = NodeWorker::spawn();
    for target in [Target::Wasm32, Target::Wasm64] {
        for optimize in [false, true] {
            let object = |source, name| {
                let emitted = compile_emit_wasm(
                    source,
                    target,
                    OutputKind::Relocatable,
                    WasmExtFlags {
                        optimize,
                        ..Default::default()
                    },
                )
                .unwrap();
                if name != "defs.o" {
                    assert!(
                        emitted.image.len() < 4096,
                        "{target:?} {name}: {} bytes",
                        emitted.image.len()
                    );
                }
                parse_wasm_object(&emitted.image, name).unwrap()
            };
            let decls = object(
                "extern const int table[250000]; extern int counts[250000];
                 extern int unused[250000];
                 static const int *const ref = table + 1;
                 static const char marker[] = \"OK\";
                 int read_entry(int i) { counts[i] = table[i]; return *ref + marker[i]; }",
                "decls.o",
            );
            let main = object(
                "extern int counts[250000]; extern const int table[250000];
                 int read_entry(int);
                 int main(void) { return read_entry(0) != 42 + 'O' || counts[0] != 17 || table[1] != 42; }",
                "main.o",
            );
            let defs = object(
                "extern const int table[250000]; const int table[250000] = {17, 42};
                 int counts[250000]; extern int counts[250000];",
                "defs.o",
            );
            let wasm = link_wasm_objects(
                vec![main, decls, defs],
                &WasmLinkOptions {
                    target,
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(wasm.len() < 65536, "{target:?} {} bytes", wasm.len());
            if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&wasm)) {
                assert_eq!(
                    runner.call_main(&wasm, target.is_wasm64(), &["extern"]),
                    CallResult::Ok(0)
                );
            }
        }
    }
}

#[test]
fn wasm_gc_traces_individual_data_objects_and_their_relocations() {
    let lib = "
        static const unsigned table[4] __attribute__((aligned(64))) = {0x11223344, 42, 0x99aabbcc, 17};
        static const unsigned dead_table[4] = {0xabcdef01, 0xabcdef02, 0xabcdef03, 0xabcdef04};
        static const unsigned retained __attribute__((used)) = 0x1a2b3c4d;
        static const unsigned *volatile past = table + 4;
        unsigned read_table(int i) {
            return past[-1] == 17 && !((unsigned long)table % 64) ? table[i & 3] : 0;
        }
        unsigned read_unused(int i) { return dead_table[i & 3]; }";
    let main = "unsigned read_table(int); int main(void) { return read_table(1) != 42; }";
    let mut runner = NodeWorker::spawn();
    let contains = |bytes: &[u8], word: u32| bytes.windows(4).any(|w| w == word.to_le_bytes());
    for target in [Target::Wasm32, Target::Wasm64] {
        for optimize in [false, true] {
            let object = |src, name| {
                let emitted = compile_emit_wasm(
                    src,
                    target,
                    OutputKind::Relocatable,
                    WasmExtFlags {
                        optimize,
                        ..Default::default()
                    },
                )
                .unwrap();
                parse_wasm_object(&emitted.image, name).unwrap()
            };
            let objects = vec![object(main, "main.o"), object(lib, "lib.o")];
            for gc_sections in [false, true] {
                let wasm = link_wasm_objects(
                    objects.clone(),
                    &WasmLinkOptions {
                        target,
                        gc_sections,
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(
                    contains(&wasm, 0xabcdef01),
                    !gc_sections,
                    "{target:?} opt={optimize}"
                );
                assert!(contains(&wasm, 0x11223344), "the referenced data is live");
                assert!(contains(&wasm, 0x1a2b3c4d), "a local used object is a root");
                if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&wasm)) {
                    assert_eq!(
                        runner.call_main(&wasm, target.is_wasm64(), &["gc"]),
                        CallResult::Ok(0)
                    );
                }
            }
        }
    }
}

#[test]
fn wasm_omits_zero_runs_only_in_fresh_memory() {
    let src = "
        static volatile unsigned char a[131072] = { [16384] = 17, [98304] = 25 };
        static volatile unsigned char b[8192];
        int main(void) {
            return a[0] || a[16384] != 17 || a[65536] || a[98304] != 25 || a[131071] || b[8191];
        }";
    let mut runner = NodeWorker::spawn();
    for target in [Target::Wasm32, Target::Wasm64] {
        let emit = |kind| {
            compile_emit_wasm(src, target, kind, WasmExtFlags::default())
                .unwrap()
                .image
        };
        let standalone = emit(OutputKind::Executable);
        let object = emit(OutputKind::Relocatable);
        let link = |import_memory| {
            let obj = parse_wasm_object(&object, "sparse.o").unwrap();
            link_wasm_objects(
                vec![obj],
                &WasmLinkOptions {
                    target,
                    import_memory,
                    no_entry: true,
                    exports: vec!["main".to_string()],
                    ..Default::default()
                },
            )
            .unwrap()
        };
        assert!(
            link(true).len() >= 131072 + 8192,
            "imported memory needs explicit zeros"
        );
        for module in [standalone, link(false)] {
            assert!(module.len() < 4096, "{target:?}: {} bytes", module.len());
            if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&module)) {
                assert_eq!(
                    runner.call_main(&module, target.is_wasm64(), &["sparse"]),
                    CallResult::Ok(0)
                );
            }
        }
    }
}

#[test]
fn wasm_overlapping_segments_still_clear_previous_bytes() {
    use crate::badc_codegen::wasm::{WasmDataSeg, compact_active_data};

    let segment = |offset, value| WasmDataSeg {
        offset,
        bytes: vec![value; 32],
        passive: false,
        relocs: Vec::new(),
    };
    let mut segments = vec![segment(0, 1), segment(16, 0)];
    compact_active_data(&mut segments);
    assert_eq!(segments[1].bytes, [0; 32]);

    let mut segments = vec![segment(0, 0), segment(32, 1), segment(64, 0)];
    compact_active_data(&mut segments);
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].offset, 32);
    assert_eq!(segments[0].bytes, [1; 32]);
}

/// Modules that declare one 64-bit memory, and one 64-bit funcref table, as
/// wasm64 output does: limits flag 0x04 of the memory64 proposal, minimum 0.
const MEMORY64_MODULE: [u8; 13] = [0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 5, 3, 1, 4, 0];
const TABLE64_MODULE: [u8; 14] = [0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 4, 4, 1, 0x70, 4, 0];

/// Whether `node` validates `module`.
fn node_validates(module: &[u8]) -> bool {
    let js = format!("process.exit(WebAssembly.validate(new Uint8Array({module:?})) ? 0 : 1)");
    let out = Command::new("node").arg("-e").arg(js).output();
    out.is_ok_and(|o| o.status.success())
}

fn node_runs_memory64() -> bool {
    static RUNS: OnceLock<bool> = OnceLock::new();
    *RUNS.get_or_init(|| node_validates(&MEMORY64_MODULE))
}

fn node_runs_table64() -> bool {
    static RUNS: OnceLock<bool> = OnceLock::new();
    *RUNS.get_or_init(|| node_validates(&TABLE64_MODULE))
}

/// The 64-bit index feature `module` declares and `node` rejects, if any.
fn engine_lacks(module: &[u8]) -> Option<&'static str> {
    let index = wasm_index_types(module).expect("a WebAssembly module");
    if index.memory64 && !node_runs_memory64() {
        Some("memory64")
    } else if index.table64 && !node_runs_table64() {
        Some("table64")
    } else {
        None
    }
}

/// Whether `node` runs `module`; a module it cannot run is recorded by
/// [`super::requires`].
#[track_caller]
fn engine_runs(module: &[u8]) -> bool {
    match engine_lacks(module) {
        None => true,
        Some(feature) => super::requires(&format!("node with {feature}"), false),
    }
}

/// Records the modules of a corpus run that `node` cannot run, one count per
/// missing feature, and requires that none be skipped when `node` has both.
#[track_caller]
fn record_lacking(lacking: &BTreeMap<&str, usize>, built: usize, ran: usize, config: &str) {
    for (feature, n) in lacking {
        let tool = format!("node with {feature}: {n} of {built} modules skipped ({config})");
        super::requires(&tool, false);
    }
    if super::node_runs() && node_runs_memory64() && node_runs_table64() {
        assert_eq!(ran, built, "every module built runs ({config})");
    }
}

fn wasi64_crt1_obj() -> &'static WasmObject {
    static CRT1: OnceLock<WasmObject> = OnceLock::new();
    CRT1.get_or_init(|| {
        let (_, body) = embedded_runtime()[0];
        let copts = CompileOptions {
            defines: vec![
                ("__BADC_C5_START__".into(), "1".into()),
                ("__BADC_ENTRY__".into(), "main".into()),
            ],
            no_entry_point: true,
            ..Default::default()
        };
        let prog = Compiler::with_options(body.to_string(), Target::Wasm64Wasi, copts)
            .compile()
            .expect("compile wasm64-wasi crt1");
        let nopts = NativeOptions {
            output_kind: OutputKind::Relocatable,
            optimize: true,
            ..Default::default()
        };
        let emitted = emit_native_reporting(prog, Target::Wasm64Wasi, nopts, None)
            .expect("emit wasm64-wasi crt1");
        parse_wasm_object(&emitted.image, "crt1.o").expect("parse wasm64-wasi crt1")
    })
}

fn link_wasi64(objs: Vec<WasmObject>) -> Result<Vec<u8>, crate::badc_codegen::C5Error> {
    let mut items = Vec::with_capacity(objs.len() + 1);
    items.push(WasmLinkItem::Object(Box::new(wasi64_crt1_obj().clone())));
    for o in objs {
        items.push(WasmLinkItem::Object(Box::new(o)));
    }
    let opts = WasmLinkOptions {
        target: Target::Wasm64Wasi,
        entry: Some("_start".into()),
        pull_compiler_rt: true,
        pull_wasi_libc: true,
        ..Default::default()
    };
    link_wasm_items(items, &opts)
}

#[test]
fn wasm_flag_gating_default_emits_pure_wasm2() {
    let src = r#"
#include <stdatomic.h>
_Thread_local int tls_v = 7;
_Atomic int counter = 10;
static int helper(int n) { return n <= 0 ? 1 : helper(n - 1); }
int main(void) {
    int old = atomic_fetch_add(&counter, 5);
    atomic_thread_fence(memory_order_seq_cst);
    return (old == 10 && atomic_load(&counter) == 15 && tls_v == 7 && helper(4) == 1) ? 0 : 1;
}
"#;
    let emitted = compile_emit_wasm(
        src,
        Target::Wasm32,
        OutputKind::Executable,
        WasmExtFlags {
            optimize: true,
            listing: true,
            ..Default::default()
        },
    )
    .expect("compile default wasm32");
    let sections = wasm_section_ids(&emitted.image);
    assert!(
        !sections.contains(&13),
        "default wasm32 must not emit Tag section (13): {sections:?}"
    );
    assert!(
        !sections.contains(&12),
        "default wasm32 must not emit DataCount section (12): {sections:?}"
    );
    let wat = &emitted.listing;
    for forbidden in [
        "return_call",
        "try_table",
        "throw ",
        "atomic.",
        "shared",
        "__tls_base",
        "__wasm_init_tls",
        "(memory (;0;) i64",
    ] {
        assert!(
            !wat.contains(forbidden),
            "default wasm32 WAT unexpectedly emitted `{forbidden}`:\n{wat}"
        );
    }
    if let Some(mut runner) = NodeWorker::spawn() {
        match runner.call_main(&emitted.image, false, &["gate"]) {
            CallResult::Ok(0) => {}
            other => panic!("default wasm32 failed: {other:?}"),
        }
    }

    // `setjmp`/`longjmp` without `-fwasm-exceptions` must fail with `Code::UNSUPPORTED`.
    let sj_src = r#"
#include <setjmp.h>
jmp_buf jb;
int main(void) { if (setjmp(jb)) return 0; longjmp(jb, 1); return 1; }
"#;
    let err = compile_emit_wasm(
        sj_src,
        Target::Wasm32,
        OutputKind::Executable,
        WasmExtFlags::default(),
    )
    .err()
    .expect("setjmp without -fwasm-exceptions must be rejected");
    assert_eq!(err.diagnostics()[0].code, Code::UNSUPPORTED);

    // Lock-free 16-byte CAS (`__sync_bool_compare_and_swap` on `__int128`) under `-matomics`
    // must fail cleanly with `Code::UNSUPPORTED`.
    let cas16_src = r#"
__int128 big = 1;
int main(void) {
    return __sync_bool_compare_and_swap(&big, (__int128)1, (__int128)2) ? 0 : 1;
}
"#;
    let err = compile_emit_wasm(
        cas16_src,
        Target::Wasm32,
        OutputKind::Executable,
        WasmExtFlags {
            atomics: true,
            ..Default::default()
        },
    )
    .err()
    .expect("16-byte CAS under -matomics must be rejected");
    assert_eq!(err.diagnostics()[0].code, Code::UNSUPPORTED);

    // Mixing wasm32 and wasm64 `.o` objects in the linker must fail cleanly.
    let o32 = parse_wasm_object(
        &compile_emit_wasm(
            "int a(void) { return 1; }",
            Target::Wasm32,
            OutputKind::Relocatable,
            WasmExtFlags::default(),
        )
        .unwrap()
        .image,
        "a32.o",
    )
    .unwrap();
    let o64 = parse_wasm_object(
        &compile_emit_wasm(
            "int a(void); int main(void) { return a() - 1; }",
            Target::Wasm64,
            OutputKind::Relocatable,
            WasmExtFlags::default(),
        )
        .unwrap()
        .image,
        "m64.o",
    )
    .unwrap();
    let mix_err = link_wasm_objects(
        vec![o32, o64],
        &WasmLinkOptions {
            target: Target::Wasm64,
            ..Default::default()
        },
    )
    .expect_err("mixing wasm32 and wasm64 objects must fail");
    assert_eq!(mix_err.diagnostics()[0].code, Code::LINK);
}

#[test]
fn wasm_tail_call_mutual_recursion_and_indirect() {
    let src = r#"
#ifndef __wasm_tail_call__
#error "__wasm_tail_call__ must be defined under -mtail-call"
#endif

static int odd(int n, int acc);
static int even(int n, int acc) {
    if (n == 0) return acc;
    return odd(n - 1, acc + 1);
}
static int odd(int n, int acc) {
    if (n == 0) return acc + 100;
    return even(n - 1, acc + 1);
}

typedef int (*step_fn)(int n, int acc);
static int ind_b(int n, int acc);
static int ind_a(int n, int acc) {
    if (n == 0) return acc;
    step_fn next = ind_b;
    return next(n - 1, acc + 2);
}
static int ind_b(int n, int acc) {
    if (n == 0) return acc;
    step_fn next = ind_a;
    return next(n - 1, acc + 3);
}

static int read_ptr(int *p) { return *p + 1; }
static int local_addr_guard(int x) {
    int local = x + 5;
    return read_ptr(&local);
}

int main(void) {
    if (even(1000000, 0) != 1000000) return 1;
    if (odd(999999, 0) != 999999) return 2;
    if (ind_a(400000, 0) != 1000000) return 3;
    if (local_addr_guard(36) != 42) return 4;
    return 0;
}
"#;
    let mut runner = NodeWorker::spawn();
    for target in [Target::Wasm32, Target::Wasm64] {
        for optimize in [false, true] {
            let emitted = compile_emit_wasm(
                src,
                target,
                OutputKind::Executable,
                WasmExtFlags {
                    optimize,
                    tail_call: true,
                    listing: true,
                    ..Default::default()
                },
            )
            .unwrap_or_else(|e| {
                panic!("tail-call compile failed ({target:?} opt={optimize}): {e}")
            });
            let wat = &emitted.listing;
            assert!(
                wat.contains("return_call "),
                "expected return_call in WAT ({target:?} opt={optimize}):\n{wat}"
            );
            assert!(
                wat.contains("return_call_indirect"),
                "expected return_call_indirect in WAT ({target:?} opt={optimize}):\n{wat}"
            );
            if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&emitted.image)) {
                match runner.call_main(&emitted.image, target.is_wasm64(), &["tc"]) {
                    CallResult::Ok(0) => {}
                    other => panic!("tail-call failed ({target:?} opt={optimize}): {other:?}"),
                }
            }
        }
    }

    // Multi-TU cross-object mutual tail recursion.
    let tu1 = r#"
extern int tu2_odd(int n, int acc);
int tu1_even(int n, int acc) {
    if (n == 0) return acc;
    return tu2_odd(n - 1, acc + 1);
}
int main(void) { return tu1_even(500000, 0) == 500000 ? 0 : 1; }
"#;
    let tu2 = r#"
extern int tu1_even(int n, int acc);
int tu2_odd(int n, int acc) {
    if (n == 0) return acc;
    return tu1_even(n - 1, acc + 1);
}
"#;
    for target in [Target::Wasm32, Target::Wasm64] {
        let flags = WasmExtFlags {
            optimize: true,
            tail_call: true,
            ..Default::default()
        };
        let o1 = parse_wasm_object(
            &compile_emit_wasm(tu1, target, OutputKind::Relocatable, flags)
                .unwrap()
                .image,
            "tu1.o",
        )
        .unwrap();
        let o2 = parse_wasm_object(
            &compile_emit_wasm(tu2, target, OutputKind::Relocatable, flags)
                .unwrap()
                .image,
            "tu2.o",
        )
        .unwrap();
        let wasm = link_wasm_objects(
            vec![o1, o2],
            &WasmLinkOptions {
                target,
                ..Default::default()
            },
        )
        .unwrap();
        if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&wasm)) {
            match runner.call_main(&wasm, target.is_wasm64(), &["tc_link"]) {
                CallResult::Ok(0) => {}
                other => panic!("multi-TU tail-call failed ({target:?}): {other:?}"),
            }
        }
    }
}

#[test]
fn wasm_exceptions_setjmp_longjmp_suite() {
    let mut runner = NodeWorker::spawn();

    // 1. Recursive frames, multiple sites,
    //    `longjmp(env, 0) == 1`, negative codes, `alloca` SP restoration, and Phi merge.
    let adv_src = r#"
#ifndef __wasm_exception_handling__
#error "__wasm_exception_handling__ must be defined under -fwasm-exceptions"
#endif
#include <setjmp.h>

static jmp_buf outer_jb;
static volatile int trace;

static int recursive_frame(int depth, int target_depth) {
    jmp_buf local_jb;
    volatile int seen = 0;
    int r = setjmp(local_jb);
    if (r != 0) {
        return r + depth * 100;
    }
    if (depth == target_depth) {
        if (depth == 0) {
            int r2 = setjmp(outer_jb);
            if (r2 != 0) return r2;
            return recursive_frame(1, 3);
        }
        trace += 1;
        longjmp(outer_jb, 77);
    }
    seen = depth + 1;
    int sub = recursive_frame(depth + 1, target_depth);
    return sub + seen;
}

static int multi_site(int which) {
    jmp_buf e1, e2;
    volatile int step = 0;
    int a = setjmp(e1);
    int b = setjmp(e2);
    if (a != 0) return a * 10 + step;
    if (b != 0) return b * 100 + step;
    step = 3;
    if (which == 1) longjmp(e1, 4);
    if (which == 2) longjmp(e2, -5);
    if (which == 3) longjmp(e1, 0);
    return 999;
}

static int phi_after_setjmp(int cond) {
    jmp_buf jb;
    int r = cond ? setjmp(jb) : 0;
    if (r == 0 && cond) {
        longjmp(jb, 19);
    }
    return r;
}

static int alloca_sp_restore(void) {
    jmp_buf jb;
    volatile int iter = 0;
    volatile char *pre = (volatile char *)__builtin_alloca(64);
    pre[0] = 42;
    pre[63] = 99;
    if (setjmp(jb) != 0) {
        if (pre[0] != 42 || pre[63] != 99) return -1;
    }
    if (iter < 400) {
        iter += 1;
        volatile char *tmp = (volatile char *)__builtin_alloca(8192);
        tmp[0] = (char)iter;
        tmp[8191] = (char)(iter + 1);
        longjmp(jb, iter);
    }
    return iter == 400 && pre[0] == 42 && pre[63] == 99 ? 0 : 1;
}

static long neg_long_code(void) {
    jmp_buf jb;
    long r = setjmp(jb);
    if (r != 0) return r;
    longjmp(jb, -1);
    return 0;
}

int main(void) {
    trace = 0;
    if (recursive_frame(0, 0) != 77) return 1;
    if (trace != 1) return 2;
    if (multi_site(1) != 43) return 3;
    if (multi_site(2) != -497) return 4;
    if (multi_site(3) != 13) return 5;
    if (phi_after_setjmp(1) != 19) return 6;
    if (phi_after_setjmp(0) != 0) return 7;
    if (alloca_sp_restore() != 0) return 8;
    if (neg_long_code() != -1L) return 9;
    return 0;
}
"#;
    for target in [Target::Wasm32, Target::Wasm64] {
        for optimize in [false, true] {
            let emitted = compile_emit_wasm(
                adv_src,
                target,
                OutputKind::Executable,
                WasmExtFlags {
                    optimize,
                    exceptions: true,
                    listing: true,
                    ..Default::default()
                },
            )
            .unwrap_or_else(|e| panic!("EH compile failed ({target:?} opt={optimize}): {e}"));
            let wat = &emitted.listing;
            assert!(wat.contains("(tag (;0;)"), "missing Tag section in WAT");
            assert!(wat.contains("try_table"), "missing try_table in WAT");
            assert!(wat.contains("throw 0"), "missing throw in WAT");
            if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&emitted.image)) {
                match runner.call_main(&emitted.image, target.is_wasm64(), &["eh"]) {
                    CallResult::Ok(0) => {}
                    other => {
                        panic!("EH test failed ({target:?} opt={optimize}): {other:?}")
                    }
                }
            }
        }
    }

    // 2. Repository portable setjmp/longjmp freestanding fixtures.
    let fixtures = [
        "setjmp_basic_stack.c",
        "setjmp_longjmp.c",
        "setjmp_longjmp_roundtrip.c",
        "sigsetjmp_roundtrip.c",
        "volatile_setjmp_longjmp.c",
        "noreturn_calls_end_their_block.c",
        "pointer_to_array_typedef_deref_decays.c",
        "sroa_block_copies.c",
    ];
    for target in [Target::Wasm32, Target::Wasm64] {
        for optimize in [false, true] {
            for name in fixtures {
                let src = load_fixture(name);
                let emitted = compile_emit_wasm(
                    &src,
                    target,
                    OutputKind::Executable,
                    WasmExtFlags {
                        optimize,
                        exceptions: true,
                        ..Default::default()
                    },
                )
                .unwrap_or_else(|e| panic!("{name} ({target:?} opt={optimize}) failed: {e}"));
                if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&emitted.image)) {
                    match runner.call_main(&emitted.image, target.is_wasm64(), &[name]) {
                        CallResult::Ok(0) => {}
                        other => panic!("{name} ({target:?} opt={optimize}) failed: {other:?}"),
                    }
                }
            }
        }
    }

    // 3. Hosted fixtures using `<stdlib.h>`/`<stdio.h>` + `setjmp` under WASI64.
    for (name, expect_stdout) in [
        ("setjmp_value_live_across.c", None),
        ("setjmp_spill_slots_unshared.c", Some("ok")),
    ] {
        let src = load_fixture(name);
        let emitted = compile_emit_wasm(
            &src,
            Target::Wasm64Wasi,
            OutputKind::Relocatable,
            WasmExtFlags {
                optimize: true,
                exceptions: true,
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("compile {name} for wasm64-wasi failed: {e}"));
        let obj = parse_wasm_object(&emitted.image, name).unwrap();
        let wasm = link_wasi64(vec![obj]).unwrap_or_else(|e| panic!("link {name} failed: {e}"));
        let Some(wasi) = runner.as_mut().filter(|_| engine_runs(&wasm)) else {
            continue;
        };
        let (exit, stdout) = match wasi.wasi(&wasm, &[name], &[], &[], expect_stdout.is_some()) {
            WasiRunResult::Ok { exit, stdout, .. } => (exit, stdout),
            WasiRunResult::Err { kind, msg, .. } => panic!("run {name} failed: {kind}: {msg}"),
        };
        assert_eq!(exit, 0, "{name} returned non-zero exit {exit}");
        if let Some(exp) = expect_stdout {
            assert_eq!(stdout.trim(), exp, "{name} stdout mismatch");
        }
    }

    // 4. Multi-TU cross-object `setjmp` (tu1.o) + `longjmp` (tu2.o) linking.
    let tu1 = r#"
#include <setjmp.h>
jmp_buf shared_env;
extern void remote_jump(int code);
int main(void) {
    int r = setjmp(shared_env);
    if (r == 0) {
        remote_jump(55);
        return 1;
    }
    return r == 55 ? 0 : 2;
}
"#;
    let tu2 = r#"
#include <setjmp.h>
extern jmp_buf shared_env;
void remote_jump(int code) {
    longjmp(shared_env, code);
}
"#;
    for target in [Target::Wasm32, Target::Wasm64] {
        let flags = WasmExtFlags {
            optimize: true,
            exceptions: true,
            ..Default::default()
        };
        let o1 = parse_wasm_object(
            &compile_emit_wasm(tu1, target, OutputKind::Relocatable, flags)
                .unwrap()
                .image,
            "sj_tu1.o",
        )
        .unwrap();
        let o2 = parse_wasm_object(
            &compile_emit_wasm(tu2, target, OutputKind::Relocatable, flags)
                .unwrap()
                .image,
            "sj_tu2.o",
        )
        .unwrap();
        let wasm = link_wasm_objects(
            vec![o1, o2],
            &WasmLinkOptions {
                target,
                ..Default::default()
            },
        )
        .unwrap();
        if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&wasm)) {
            match runner.call_main(&wasm, target.is_wasm64(), &["sj_link"]) {
                CallResult::Ok(0) => {}
                other => panic!("multi-TU setjmp/longjmp failed ({target:?}): {other:?}"),
            }
        }
    }
}

#[test]
fn objects_use_only_the_tool_conventions_relocation_types() {
    const CODE_AND_DATA: &str = r#"
        #include <stdio.h>
        extern int ext_counter;
        static int local_tab[4] = {1, 2, 3, 4};
        static _Thread_local int tls_count;
        static int twice(int x) { return 2 * x; }
        __attribute__((weak)) int absent_fn(void);
        char *absent_4 = (char *)absent_fn + 4;
        int (*const fp_tab[2])(int) = {twice, 0};
        int *const data_ptrs[2] = {&local_tab[1], &ext_counter};
        const char *const greeting = "hello";
        int main(void) {
            int (*volatile f)(int) = twice;
            tls_count += local_tab[2];
            printf("%s %d\n", greeting, f(tls_count) + *data_ptrs[0]);
            return fp_tab[0](ext_counter);
        }
    "#;
    let fixtures = [
        "code_address_plus_offset_initializer.c",
        "code_slot_read_by_a_later_initializer.c",
        "thread_local_fn_pointer_defined_later.c",
    ];
    let mut sources: Vec<(&str, String)> = vec![("code and data", CODE_AND_DATA.to_string())];
    sources.extend(fixtures.iter().map(|&n| (n, load_fixture(n))));
    for target in [Target::Wasm32Wasi, Target::Wasm64Wasi] {
        let mut seen = std::collections::BTreeSet::new();
        for (name, src) in &sources {
            for optimize in [false, true] {
                let copts = CompileOptions {
                    no_entry_point: true,
                    ..Default::default()
                };
                let prog = Compiler::with_options(src.clone(), target, copts)
                    .compile()
                    .unwrap_or_else(|e| panic!("{name} ({target:?}): {e}"));
                let nopts = NativeOptions {
                    output_kind: OutputKind::Relocatable,
                    optimize,
                    debug_info: true,
                    ..Default::default()
                };
                let emitted = emit_native_reporting(prog, target, nopts, None)
                    .unwrap_or_else(|e| panic!("{name} ({target:?}): {e}"));
                let what = format!("{name} ({target:?}, optimize={optimize})");
                seen.extend(object_reloc_types(&emitted.image, &what));
            }
        }
        let expected: &[u8] = if target.is_wasm64() {
            &[0, 6, 7, 9, 15, 16, 18, 19, 20, 22]
        } else {
            &[0, 1, 2, 4, 5, 6, 7, 8, 9, 20]
        };
        let missing: Vec<u8> = expected
            .iter()
            .copied()
            .filter(|k| !seen.contains(k))
            .collect();
        assert!(
            missing.is_empty(),
            "{target:?}: no relocation of type {missing:?} in {seen:?}"
        );
    }
}

#[test]
fn a_thread_local_function_offset_is_refused_in_an_atomics_object() {
    let flags = WasmExtFlags {
        atomics: true,
        ..Default::default()
    };
    let src = load_fixture("thread_local_fn_pointer_defined_later.c");
    let err = match compile_emit_wasm(&src, Target::Wasm32Wasi, OutputKind::Relocatable, flags) {
        Ok(_) => panic!("a TLS slot holding a function address plus an offset was accepted"),
        Err(e) => e,
    };
    assert!(
        err.diagnostics()
            .iter()
            .any(|d| d.code == Code::UNSUPPORTED),
        "unexpected error: {err}"
    );
}

#[test]
fn wasm_atomics_and_tls_isolation() {
    let mut runner = NodeWorker::spawn();

    // 1. All 0xFE atomic ops across 1, 2, 4, and 8 byte widths + atomic.fence.
    let atomic_src = r#"
#ifndef __wasm_atomics__
#error "__wasm_atomics__ must be defined under -matomics"
#endif
#include <stdatomic.h>
#include <stdint.h>

_Atomic uint8_t  a1 = 10;
_Atomic uint16_t a2 = 1000;
_Atomic uint32_t a4 = 100000;
_Atomic uint64_t a8 = 10000000000ULL;

int main(void) {
    atomic_thread_fence(memory_order_seq_cst);
    if (atomic_fetch_add(&a1, 5) != 10) return 1;
    if (atomic_fetch_sub(&a1, 3) != 15) return 2;
    if (atomic_fetch_or(&a1, 0x20) != 12) return 3;
    if (atomic_fetch_and(&a1, 0x2F) != 44) return 4;
    if (atomic_fetch_xor(&a1, 0x05) != 44) return 5;
    if (atomic_exchange(&a1, 99) != 41) return 6;
    uint8_t e1 = 99;
    if (!atomic_compare_exchange_strong(&a1, &e1, 77)) return 7;
    if (atomic_load(&a1) != 77) return 8;

    if (atomic_fetch_add(&a2, 234) != 1000) return 9;
    uint16_t e2 = 1234;
    if (!atomic_compare_exchange_strong(&a2, &e2, 4321)) return 10;
    if (atomic_load(&a2) != 4321) return 11;

    if (atomic_fetch_add(&a4, 500) != 100000) return 12;
    if (atomic_fetch_sub(&a4, 250) != 100500) return 13;
    uint32_t e4 = 100250;
    if (!atomic_compare_exchange_strong(&a4, &e4, 777777)) return 14;
    if (atomic_load(&a4) != 777777) return 15;

    if (atomic_fetch_add(&a8, 5000000000ULL) != 10000000000ULL) return 16;
    if (atomic_fetch_xor(&a8, 0xFFULL) != 15000000000ULL) return 17;
    uint64_t e8 = 15000000000ULL ^ 0xFFULL;
    if (!atomic_compare_exchange_strong(&a8, &e8, 42ULL)) return 18;
    if (atomic_load(&a8) != 42ULL) return 19;

    atomic_store(&a4, 123);
    if (atomic_load(&a4) != 123) return 20;
    return 0;
}
"#;
    for target in [Target::Wasm32, Target::Wasm64] {
        for optimize in [false, true] {
            let emitted = compile_emit_wasm(
                atomic_src,
                target,
                OutputKind::Executable,
                WasmExtFlags {
                    optimize,
                    atomics: true,
                    listing: true,
                    ..Default::default()
                },
            )
            .unwrap_or_else(|e| panic!("atomics compile failed ({target:?} opt={optimize}): {e}"));
            let wat = &emitted.listing;
            assert!(wat.contains(" shared)"), "missing shared memory in WAT");
            assert!(wat.contains("atomic.fence"), "missing atomic.fence in WAT");
            assert!(wat.contains("atomic.rmw"), "missing atomic.rmw in WAT");
            assert!(wat.contains("cmpxchg"), "missing atomic cmpxchg in WAT");
            if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&emitted.image)) {
                match runner.call_main(&emitted.image, target.is_wasm64(), &["atomics"]) {
                    CallResult::Ok(0) => {}
                    other => panic!("atomics failed ({target:?} opt={optimize}): {other:?}"),
                }
            }
        }
    }

    // 2. Standalone & multi-TU TLS isolation via `__wasm_init_tls` and `$__tls_base`.
    let tls_standalone = r#"
_Thread_local int t_init = 100;
_Thread_local int t_bss;
_Thread_local long long t_wide = 1000;

__attribute__((export_name("check_and_bump")))
int check_and_bump(int delta) {
    int before = t_init + t_bss + (int)t_wide;
    t_init += delta;
    t_bss += delta * 2;
    t_wide += delta * 3;
    return before;
}

__attribute__((export_name("read_sum")))
int read_sum(void) {
    return t_init + t_bss + (int)t_wide;
}
"#;
    for target in [Target::Wasm32, Target::Wasm64] {
        let emitted = compile_emit_wasm(
            tls_standalone,
            target,
            OutputKind::Executable,
            WasmExtFlags {
                optimize: true,
                atomics: true,
                listing: true,
                ..Default::default()
            },
        )
        .unwrap();
        let wat = &emitted.listing;
        assert!(
            wat.contains("memory.init "),
            "missing memory.init in __wasm_init_tls"
        );
        assert!(
            wat.contains("\"__wasm_init_tls\""),
            "missing __wasm_init_tls export"
        );
        assert!(wat.contains("\"__tls_base\""), "missing __tls_base export");
        if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&emitted.image)) {
            let vals = runner
                .tls_switch(&emitted.image, target.is_wasm64())
                .unwrap_or_else(|e| panic!("standalone TLS switch failed ({target:?}): {e}"));
            // Main thread: 100+0+1000=1100, bump(+10) -> 1100+60=1160.
            // Thread 2 after __wasm_init_tls: 1100, bump(+20) -> 1220, bump(+30) -> 1400.
            assert_eq!(&vals[..5], &[1100, 1100, 1220, 1160, 1400]);
            assert!(vals[5] >= 16, "tls_size too small: {}", vals[5]);
            assert!(vals[6] >= 16, "tls_align too small: {}", vals[6]);
        }
    }

    // Multi-TU TLS across two objects with `.tdata` and `.tbss`.
    let tls_tu1 = r#"
_Thread_local int t_a = 100;
_Thread_local int t_a_bss;
extern _Thread_local int t_b;
extern _Thread_local int t_b_bss;
extern int bump_b(int d);

__attribute__((export_name("check_and_bump")))
int check_and_bump(int delta) {
    int before = t_a + t_a_bss + t_b + t_b_bss;
    t_a += delta;
    t_a_bss += delta * 2;
    bump_b(delta);
    return before;
}

__attribute__((export_name("read_sum")))
int read_sum(void) {
    return t_a + t_a_bss + t_b + t_b_bss;
}
"#;
    let tls_tu2 = r#"
_Thread_local int t_b = 1000;
_Thread_local int t_b_bss;
int bump_b(int d) {
    t_b += d * 3;
    t_b_bss += 0;
    return t_b;
}
"#;
    for target in [Target::Wasm32, Target::Wasm64] {
        let flags = WasmExtFlags {
            optimize: true,
            atomics: true,
            ..Default::default()
        };
        let o1 = parse_wasm_object(
            &compile_emit_wasm(tls_tu1, target, OutputKind::Relocatable, flags)
                .unwrap()
                .image,
            "tls1.o",
        )
        .unwrap();
        let o2 = parse_wasm_object(
            &compile_emit_wasm(tls_tu2, target, OutputKind::Relocatable, flags)
                .unwrap()
                .image,
            "tls2.o",
        )
        .unwrap();
        let wasm = link_wasm_objects(
            vec![o1, o2],
            &WasmLinkOptions {
                target,
                no_entry: true,
                shared_memory: true,
                ..Default::default()
            },
        )
        .unwrap();
        if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&wasm)) {
            let vals = runner
                .tls_switch(&wasm, target.is_wasm64())
                .unwrap_or_else(|e| panic!("multi-TU TLS switch failed ({target:?}): {e}"));
            assert_eq!(&vals[..5], &[1100, 1100, 1220, 1160, 1400]);
        }
    }
}

#[test]
fn index_types_name_the_64_bit_memories_and_tables_defined_or_imported() {
    fn module(sections: &[(u8, &[u8])]) -> Vec<u8> {
        let mut m = MEMORY64_MODULE[..8].to_vec();
        for (id, payload) in sections {
            m.push(*id);
            m.push(payload.len() as u8);
            m.extend_from_slice(payload);
        }
        m
    }
    let index = |memory64, table64| WasmIndexTypes { memory64, table64 };
    let memory32_import = [1, 3, b'e', b'n', b'v', 1, b'm', 2, 0, 1];
    let table32 = [1, 0x70, 0, 0];
    let both_imports = [
        2, 3, b'e', b'n', b'v', 1, b'm', 2, 4, 1, 3, b'e', b'n', b'v', 1, b't', 1, 0x70, 4, 0,
    ];
    let cases = [
        (
            module(&[(2, &memory32_import), (4, &table32)]),
            index(false, false),
        ),
        (MEMORY64_MODULE.to_vec(), index(true, false)),
        (TABLE64_MODULE.to_vec(), index(false, true)),
        (module(&[(2, &both_imports)]), index(true, true)),
    ];
    for (bytes, want) in cases {
        assert_eq!(wasm_index_types(&bytes).unwrap(), want, "{bytes:?}");
    }
    let src = "static int one(void) { return 1; }\nint (*f)(void) = one;\nint main(void) { return f() - 1; }\n";
    for (target, want) in [
        (Target::Wasm32, index(false, false)),
        (Target::Wasm64, index(true, true)),
    ] {
        let image = compile_emit_wasm(src, target, OutputKind::Executable, WasmExtFlags::default())
            .unwrap()
            .image;
        assert_eq!(wasm_index_types(&image).unwrap(), want, "{target:?}");
    }
}

#[test]
fn wasm64_lp64_abi_linking_and_clang_interop() {
    let mut runner = NodeWorker::spawn();

    // 1. LP64 layout, varargs, table64 indirect calls, alloca, memory.grow, v128 SIMD.
    let lp64_src = r#"
#if !defined(__wasm64__) || !defined(__wasm_memory64__) || !defined(__LP64__)
#error "wasm64 predefined macros missing"
#endif
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>

typedef int v4i32 __attribute__((vector_size(16)));

struct Pair { long a; long b; };

static long sum_va(int count, ...) {
    va_list ap;
    va_start(ap, count);
    long total = 0;
    for (int i = 0; i < count; i++) {
        if (i == 0) total += va_arg(ap, int);
        else if (i == 1) total += va_arg(ap, long);
        else if (i == 2) total += (long)va_arg(ap, double);
        else if (i == 3) total += *va_arg(ap, long *);
        else {
            struct Pair p = va_arg(ap, struct Pair);
            total += p.a + p.b;
        }
    }
    va_end(ap);
    return total;
}

static long add_fn(long a, long b) { return a + b; }
static long (*global_fp)(long, long) = add_fn;

int main(void) {
    if (sizeof(void *) != 8) return 1;
    if (sizeof(long) != 8) return 2;
    if (sizeof(size_t) != 8) return 3;
    if (sizeof(long double) != 16) return 4;

    long x = 100;
    struct Pair pr = { 20, 30 };
    if (sum_va(5, 1, 2L, 3.0, &x, pr) != 156) return 5;

    long (*fp)(long, long) = global_fp;
    if (fp(10000000000L, 2345678901L) != 12345678901L) return 6;

    size_t pages = __builtin_wasm_memory_size(0);
    if (pages < 1) return 7;
    size_t prev = __builtin_wasm_memory_grow(0, 1);
    if (prev != pages || __builtin_wasm_memory_size(0) != pages + 1) return 8;

    int *dyn = (int *)__builtin_alloca(64);
    dyn[0] = 7;
    dyn[15] = 35;
    if (dyn[0] + dyn[15] != 42) return 9;

    v4i32 va = { 1, 2, 3, 4 };
    v4i32 vb = { 10, 20, 30, 40 };
    v4i32 vc = va + vb;
    if (vc[0] + vc[1] + vc[2] + vc[3] != 110) return 10;

    return 0;
}
"#;
    for (optimize, simd128) in [(false, false), (true, false), (true, true)] {
        let emitted = compile_emit_wasm(
            lp64_src,
            Target::Wasm64,
            OutputKind::Executable,
            WasmExtFlags {
                optimize,
                simd128,
                listing: true,
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("wasm64 LP64 failed (opt={optimize}, simd={simd128}): {e}"));
        let wat = &emitted.listing;
        assert!(
            wat.contains("(memory (;0;) i64 "),
            "expected memory64 in WAT"
        );
        assert!(wat.contains("(table (;0;) i64 "), "expected table64 in WAT");
        if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&emitted.image)) {
            match runner.call_main(&emitted.image, true, &["lp64"]) {
                CallResult::Ok(0) => {}
                other => panic!("wasm64 LP64 failed (opt={optimize}, simd={simd128}): {other:?}"),
            }
        }
    }

    // 2. Multi-TU wasm64 linking with static data pointers, function pointers, ctors, and GC.
    let tu1 = r#"
extern long remote_val;
extern long *remote_ptr;
extern long (*remote_fn)(long);
extern int ctor_ran;
static long dead_fn(void) { return 999; }
int main(void) {
    if (ctor_ran != 1) return 1;
    if (remote_val != 42 || *remote_ptr != 42) return 2;
    if (remote_fn(10) != 25) return 3;
    return 0;
}
"#;
    let tu2 = r#"
long remote_val = 42;
long *remote_ptr = &remote_val;
int ctor_ran = 0;
__attribute__((constructor)) static void init_tu2(void) { ctor_ran = 1; }
static long add15(long x) { return x + 15; }
long (*remote_fn)(long) = add15;
"#;
    let o1 = parse_wasm_object(
        &compile_emit_wasm(
            tu1,
            Target::Wasm64,
            OutputKind::Relocatable,
            WasmExtFlags {
                optimize: true,
                ..Default::default()
            },
        )
        .unwrap()
        .image,
        "w64_tu1.o",
    )
    .unwrap();
    let o2 = parse_wasm_object(
        &compile_emit_wasm(
            tu2,
            Target::Wasm64,
            OutputKind::Relocatable,
            WasmExtFlags {
                optimize: true,
                ..Default::default()
            },
        )
        .unwrap()
        .image,
        "w64_tu2.o",
    )
    .unwrap();
    let wasm = link_wasm_objects(
        vec![o1, o2],
        &WasmLinkOptions {
            target: Target::Wasm64,
            gc_sections: true,
            ..Default::default()
        },
    )
    .expect("link wasm64 multi-TU");
    if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&wasm)) {
        match runner.call_main(&wasm, true, &["w64_link"]) {
            CallResult::Ok(0) => {}
            other => panic!("wasm64 multi-TU failed: {other:?}"),
        }
    }

    // Interoperability with clang's `--target=wasm64 -c` objects.
    let clang_src = unique_temp_path("badc-w64-clang", "helper", ".c");
    let clang_obj = unique_temp_path("badc-w64-clang", "helper", ".o");
    std::fs::write(
        &clang_src,
        "long clang_acc(const long *p, long n) { long s = 0; for (long i = 0; i < n; i++) s += p[i]; return s; }\n",
    )
    .unwrap();
    let status = Command::new("clang")
        .args(["--target=wasm64", "-O2", "-c"])
        .arg(&clang_src)
        .arg("-o")
        .arg(&clang_obj)
        .status();
    if super::requires("clang --target=wasm64", status.is_ok_and(|s| s.success())) {
        let clang_bytes = std::fs::read(&clang_obj).unwrap();
        let co = parse_wasm_object(&clang_bytes, "clang_helper.o").expect("parse clang wasm64 .o");
        assert!(
            co.is_wasm64,
            "parsed clang wasm64 .o must have is_wasm64=true"
        );
        let caller = r#"
extern long clang_acc(const long *p, long n);
int main(void) {
    long arr[4] = { 10, 20, 30, 40 };
    return clang_acc(arr, 4) == 100 ? 0 : 1;
}
"#;
        let bo = parse_wasm_object(
            &compile_emit_wasm(
                caller,
                Target::Wasm64,
                OutputKind::Relocatable,
                WasmExtFlags {
                    optimize: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .image,
            "badc_caller.o",
        )
        .unwrap();
        let linked = link_wasm_objects(
            vec![bo, co],
            &WasmLinkOptions {
                target: Target::Wasm64,
                ..Default::default()
            },
        )
        .expect("link badc + clang wasm64 objects");
        if let Some(runner) = runner.as_mut().filter(|_| engine_runs(&linked)) {
            match runner.call_main(&linked, true, &["clang64"]) {
                CallResult::Ok(0) => {}
                other => panic!("badc + clang wasm64 interop failed: {other:?}"),
            }
        }
    }
    let _ = std::fs::remove_file(&clang_src);
    let _ = std::fs::remove_file(&clang_obj);
}

#[test]
fn wasm64_freestanding_corpus_parity() {
    // Skipped: fixtures of native machine code, of x86 or AArch64, or that
    // overflow a 1 MiB stack. The LP64 fixtures (`sizeof_basic.c`,
    // `pointer_difference_wide.c`, and the like) run.
    const SKIP_NON_WASM64: &[&str] = &[
        "asm_template_names_renamed_static.c",
        "function_address_offset_outside_the_text.c",
        "function_alignment_attribute.c",
        "named_code_section_bounds.c",
        "named_data_section_bounds.c",
        "builtin_frame_address_levels.c",
        "always_inline_frame_address.c",
        "param_home_width.c",
        "param_entry_conversion.c",
        "vla_large_runtime.c",
        "vla_loop_stack_restore.c",
        // Fixture assumes GCC (non-Clang) bit-field layout under `#else`.
        "bitfield_typedef_alignment.c",
    ];

    let mut runner = NodeWorker::spawn();
    for (optimize, simd128) in [(false, false), (true, false), (true, true)] {
        let mut built = 0usize;
        let mut ran = 0usize;
        let mut lacking = BTreeMap::new();
        let mut mismatches = Vec::new();
        for fx in fixture_tables::FIXTURES {
            if fx.exit == fixture_tables::NO_STATUS || SKIP_NON_WASM64.contains(&fx.name) {
                continue;
            }
            let skip = fx.skipped.iter().any(|&(_, why)| {
                why.contains("LLP64")
                    || why.contains("assembly")
                    || why.contains("SVE")
                    || why.contains("Windows")
                    || why.contains("Mach-O")
                    || why.contains("glibc")
                    || why.contains("Linux")
                    || (!optimize && why.contains("only once -O"))
            });
            if skip {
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
            let Ok(prog) = Compiler::with_options(src, Target::Wasm64, opts).compile() else {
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
            let nopts = NativeOptions {
                output_kind: OutputKind::Executable,
                optimize,
                wasm_simd128: simd128,
                ..Default::default()
            };
            let emitted = match emit_native_reporting(prog, Target::Wasm64, nopts, None) {
                Ok(e) => e,
                Err(e) => {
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
            if let Some(feature) = engine_lacks(&emitted.image) {
                *lacking.entry(feature).or_insert(0) += 1;
                continue;
            }
            ran += 1;
            match runner.call_main(&emitted.image, true, &[fx.name]) {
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
        record_lacking(
            &lacking,
            built,
            ran,
            &format!("opt={optimize}, simd={simd128}"),
        );
        eprintln!(
            "wasm64 Node.js V8 corpus (opt={optimize}, simd={simd128}): built {built} fixtures, ran {ran}, {} mismatches",
            mismatches.len()
        );
        assert!(
            built >= 1200,
            "expected >=1200 freestanding fixtures on wasm64 (opt={optimize}, simd={simd128}), built {built}"
        );
        assert!(
            mismatches.is_empty(),
            "wasm64 V8 mismatches (opt={optimize}, simd={simd128}, {} of {ran} ran):\n{}",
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
fn wasm64_wasi_corpus_parity() {
    const SKIP_NON_WASI64: &[&str] = &[
        "asm_template_names_renamed_static.c",
        "function_address_offset_outside_the_text.c",
        "function_alignment_attribute.c",
        "named_code_section_bounds.c",
        "named_data_section_bounds.c",
        "builtin_frame_address_levels.c",
        "always_inline_frame_address.c",
        "param_home_width.c",
        "param_entry_conversion.c",
        "conditional_operations_raise_no_exception.c",
        "float_relational_raises_invalid.c",
        "signaling_nan_float_copy_keeps_its_bits.c",
        "alloca_large.c",
        "alloca_call_args.c",
        "vla_large_runtime.c",
        "vla_loop_stack_restore.c",
        "bitfield_typedef_alignment.c",
        "libc_struct_return.c",
        "assert_writes_to_stderr_and_aborts.c",
        "chmod_mktemp_file_mode.c",
    ];

    let tmp_dir = unique_temp_path("badc-wasi64", "corpus", "");
    std::fs::create_dir_all(&tmp_dir).expect("create wasi64 corpus tmp dir");
    std::fs::write(tmp_dir.join("sentinel"), b"").expect("create sentinel file");
    let tmp_str = tmp_dir.to_string_lossy().into_owned();

    let mut runner = NodeWorker::spawn();
    for optimize in [false, true] {
        let mut built = 0usize;
        let mut ran = 0usize;
        let mut lacking = BTreeMap::new();
        let mut skipped_undef = 0usize;
        let mut undef_syms: BTreeMap<String, usize> = BTreeMap::new();
        let mut mismatches = Vec::new();
        let mut unsupported = Unsupported::default();

        for fx in fixture_tables::FIXTURES {
            if fx.exit == fixture_tables::NO_STATUS || SKIP_NON_WASI64.contains(&fx.name) {
                continue;
            }
            let skip = fx.skipped.iter().any(|&(_, why)| {
                why.contains("LLP64")
                    || why.contains("assembly")
                    || why.contains("SVE")
                    || why.contains("Windows")
                    || why.contains("Mach-O")
                    || why.contains("glibc")
                    || why.contains("Linux")
                    || (!optimize && why.contains("only once -O"))
            });
            if skip {
                continue;
            }
            let src = load_fixture(fx.name);
            let mut copts = CompileOptions::default();
            if src.contains("-ftrivial-auto-var-init=zero") {
                copts.auto_var_init = AutoVarInit::Zero;
            }
            let Ok(prog) = Compiler::with_options(src, Target::Wasm64Wasi, copts).compile() else {
                continue;
            };
            let nopts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                optimize,
                ..Default::default()
            };
            let emitted = match emit_native_reporting(prog, Target::Wasm64Wasi, nopts, None) {
                Ok(e) => e,
                Err(e) => {
                    if e.diagnostics().iter().any(|d| d.code == Code::UNSUPPORTED) {
                        continue;
                    }
                    mismatches.push(format!("{} (opt={optimize}): emit error: {e}", fx.name));
                    continue;
                }
            };
            let obj = parse_wasm_object(&emitted.image, fx.name).unwrap();
            let wasm = match link_wasi64(vec![obj]) {
                Ok(w) => w,
                Err(e) => {
                    if e.diagnostics()
                        .iter()
                        .any(|d| d.code == Code::UNDEFINED_SYMBOL)
                    {
                        skipped_undef += 1;
                        let msg = e.to_string();
                        if let Some(s) = msg.split('`').nth(1) {
                            *undef_syms.entry(s.to_string()).or_insert(0) += 1;
                        }
                        continue;
                    }
                    mismatches.push(format!("{} (opt={optimize}): link error: {e}", fx.name));
                    continue;
                }
            };
            built += 1;
            let Some(runner) = runner.as_mut() else {
                continue;
            };
            if let Some(feature) = engine_lacks(&wasm) {
                *lacking.entry(feature).or_insert(0) += 1;
                continue;
            }
            ran += 1;
            let res = runner.wasi(
                &wasm,
                &[fx.name],
                &[("PATH", "/usr/bin")],
                &[("/", &tmp_str), ("/tmp", &tmp_str), (".", &tmp_str)],
                false,
            );
            if let Some(why) = res.exit_mismatch(fx.exit)
                && !unsupported.record(&res, fx.name)
            {
                mismatches.push(format!("{} (opt={optimize}): {why}", fx.name));
            }
        }
        record_lacking(&lacking, built, ran, &format!("opt={optimize}"));
        unsupported.report(&format!("opt={optimize}"));
        eprintln!(
            "wasm64-wasi corpus (opt={optimize}): built {built}, ran {ran}, skipped_undef={skipped_undef}, mismatches={}",
            mismatches.len()
        );
        assert!(
            built >= 1500,
            "expected >=1500 wasm64-wasi fixtures to link (opt={optimize}), built {built}"
        );
        assert!(
            mismatches.is_empty(),
            "wasm64-wasi mismatches (opt={optimize}, {} of {ran} ran):\n{}",
            mismatches.len(),
            mismatches
                .iter()
                .take(40)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
