//! The Zig frontend's contract with the shared frame passes.

use super::{CompileOptions, Target, compile_source_with_options, format_errors, run_zig_both};
use crate::badc_codegen::ssa;

#[test]
fn unoptimized_disjoint_locals_share_storage_but_the_parameter_keeps_its_home() {
    let src = r#"
export fn chain(n: u32) u32 {
    const a = n +% 1;
    const b = a +% 2;
    const c = b +% 3;
    const d = c +% 4;
    return d +% 5;
}
pub fn main() u8 { return @intCast(chain(27)); }
"#;
    run_zig_both(src, 42);
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let mut funcs = ssa::bodies::prebuilt(&prog).to_vec();
        let idx = funcs.iter().position(|f| f.name == "chain").unwrap();
        let pc = funcs[idx].ent_pc;
        let before = funcs[idx].locals;
        let param = prog
            .variables
            .iter()
            .find(|v| v.function_bc_pc as usize == pc && v.is_parameter && v.name == "n")
            .unwrap();
        let moves = ssa::slot_coalesce::run_with_parameters(
            &mut funcs,
            false,
            Default::default(),
            &prog.variables,
        );
        assert!(funcs[idx].locals < before, "{target:?}: {before} cells");
        assert_ne!(moves[&pc].get(param.fp_slot), Some(None), "{target:?}");
    }
}

#[test]
fn captured_and_over_aligned_aggregates_survive_calls() {
    run_zig_both(
        r#"
const Wide = extern struct { a: u64, b: u64, c: u64, d: u64 };
noinline fn make(n: u64) Wide {
    return .{ .a = n, .b = n + 1, .c = n + 2, .d = n + 3 };
}
noinline fn read(value: Wide, ptr: *const Wide) u64 {
    return value.a + value.d + ptr.b + ptr.c;
}
pub fn main() u8 {
    var item: ?Wide = make(1);
    const other: Wide align(32) = make(3);
    if (item) |*p| {
        p.a += 10;
        const x = read(p.*, &other);
        const y = read(other, p);
        if (@intFromPtr(&other) % 32 != 0) return 100;
        return @intCast(x + y);
    }
    return 101;
}
"#,
        38,
    );
}

#[test]
fn volatile_pointers_slices_and_naked_functions_keep_their_own_frames() {
    let src = r#"
export fn plain(x: *u32) u32 { return x.*; }
export fn castRead(x: *u32) u32 { return @as(*volatile u32, x).*; }
export fn sliceRead(x: *[4]u32, i: usize) u32 {
    const s: []volatile u32 = x;
    return s[i];
}
export fn raw() callconv(.naked) void { asm volatile ("ret"); }
pub fn main() void {}
"#;
    let opts = CompileOptions::default().with_target(Target::LinuxX64);
    let prog = compile_source_with_options(src, &opts)
        .unwrap_or_else(|errs| panic!("{}", format_errors(src, &errs)));
    let funcs = ssa::bodies::prebuilt(&prog);
    let body = |name: &str| funcs.iter().find(|f| f.name == name).unwrap();
    for name in ["castRead", "sliceRead", "raw"] {
        let f = body(name);
        assert!(f.synthetic_base < 0 && f.is_noinline, "{name}");
    }
    assert_eq!(body("plain").synthetic_base, 0);
    assert!(!body("plain").is_noinline);
}

#[test]
fn generated_entry_and_test_wrappers_use_the_builder_frame() {
    for (test, src) in [
        (false, "pub fn main() void {}"),
        (true, "test \"entry\" {}"),
    ] {
        let opts = CompileOptions::default().with_test_mode(test);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let entry = ssa::bodies::prebuilt(&prog)
            .iter()
            .find(|f| f.ent_pc == prog.entry_pc)
            .expect("entry wrapper");
        assert_eq!(entry.synthetic_base, 0);
    }
}
