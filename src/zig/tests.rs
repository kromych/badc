//! End-to-end tests of the Zig frontend: programs compiled to a `Program`,
//! run under the VM and the JIT, and emitted as objects.

#[cfg(feature = "std")]
use crate::jit_run;
use crate::{Program, StdHost, Target, Vm};

use super::*;

mod frame_slots;

/// The interpreter of `prog`, which checks that an address has the alignment that an access
/// through it states.
fn vm(mut prog: Program) -> Vm<StdHost> {
    prog.strict_align = true;
    Vm::new(prog)
}

fn run_zig_vm(src: &str) -> i64 {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        panic!("Zig compile failed:\n{}", format_errors(src, &errs));
    });
    vm(prog).run().expect("VM execution failed")
}

#[cfg(feature = "std")]
fn run_zig_jit(src: &str) -> i64 {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        panic!("Zig compile failed:\n{}", format_errors(src, &errs));
    });
    i64::from(jit_run(&prog, &[]).expect("JIT execution failed"))
}

fn run_zig_both(src: &str, expected: i64) {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        panic!("Zig compile failed:\n{}", format_errors(src, &errs));
    });
    let vm_res = vm(prog.clone()).run().expect("VM failed");
    assert_eq!(vm_res, expected, "VM mismatch");
    #[cfg(feature = "std")]
    {
        let jit_res = i64::from(jit_run(&prog, &[]).expect("JIT failed"));
        assert_eq!(jit_res, expected, "JIT mismatch");
        assert_eq!(run_zig_opt(src), expected, "JIT -O mismatch");
    }
}

/// The exit status of `src` run under the JIT at `-O`, or at `-O0` in a
/// build without the optimizer, its SSA verified.
#[cfg(feature = "std")]
fn run_zig_opt(src: &str) -> i64 {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        panic!("Zig compile failed:\n{}", format_errors(src, &errs));
    });
    let opts = crate::NativeOptions::new().with_verify_ssa();
    #[cfg(feature = "optimizer")]
    let opts = opts.with_optimize();
    let res = crate::jit_run_with_options(&prog, &[], opts, &mut |_| {});
    i64::from(res.expect("JIT -O failed"))
}

fn format_errors(src: &str, errs: &[ZigError]) -> alloc::string::String {
    let map = LineMap::new(src);
    let mut out = alloc::string::String::new();
    for e in errs {
        out.push_str(&e.to_diagnostic(|_| ("<test>", src, &map)).to_string());
        out.push('\n');
    }
    out
}

#[test]
fn basic_arithmetic_and_loops() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var sum: u32 = 0;
    var i: u32 = 1;
    while (i <= 10) : (i += 1) {
        sum += i;
    }
    return @intCast(sum);
}
"#,
        55,
    );
}

#[test]
fn structs_methods_and_generics() {
    run_zig_both(
        r#"
fn Pair(comptime T: type) type {
    return struct {
        a: T,
        b: T,

        const Self = @This();

        pub fn init(a: T, b: T) Self {
            return .{ .a = a, .b = b };
        }

        pub fn sum(self: Self) T {
            return self.a + self.b;
        }

        pub fn addToA(self: *Self, delta: T) void {
            self.a += delta;
        }
    };
}

pub fn main() u8 {
    var p = Pair(u32).init(10, 20);
    p.addToA(12);
    return @intCast(p.sum());
}
"#,
        42,
    );
}

#[test]
fn optionals_and_error_unions() {
    run_zig_both(
        r#"
const CalcError = error{ DivByZero };

fn safeDiv(a: i32, b: i32) CalcError!i32 {
    if (b == 0) return error.DivByZero;
    return @divTrunc(a, b);
}

fn findEven(slice: []const i32) ?i32 {
    for (slice) |x| {
        if (@mod(x, 2) == 0) return x;
    }
    return null;
}

pub fn main() u8 {
    const arr = [_]i32{ 3, 5, 14, 9 };
    const even = findEven(&arr) orelse 0;
    const q = safeDiv(even, 2) catch 99;
    const fail = safeDiv(10, 0) catch 35;
    return @intCast(q + fail);
}
"#,
        42,
    );
}

#[test]
fn tagged_union_and_switch() {
    run_zig_both(
        r#"
const Expr = union(enum) {
    num: i32,
    pair: struct { a: i32, b: i32 },
    none: void,

    fn eval(self: Expr) i32 {
        return switch (self) {
            .num => |n| n,
            .pair => |p| p.a + p.b,
            .none => 0,
        };
    }
};

pub fn main() u8 {
    const e1 = Expr{ .num = 12 };
    const e2 = Expr{ .pair = .{ .a = 13, .b = 17 } };
    const e3: Expr = .none;
    return @intCast(e1.eval() + e2.eval() + e3.eval());
}
"#,
        42,
    );
}

#[test]
fn int128_and_arbitrary_width() {
    run_zig_both(
        r#"
fn swap48(v: u48) u48 {
    return ((v >> 40) & 0xff) | ((v << 40) & 0xff0000000000);
}

pub fn main() u8 {
    const a: u128 = (@as(u128, 1) << 80) | 42;
    const lo: u8 = @intCast(a & 0xff);
    const hi: u8 = @intCast((a >> 80) & 0xff);
    const s = swap48(0x010000000002);
    const low_byte: u8 = @intCast(s & 0xff);
    return lo + hi - low_byte;
}
"#,
        42,
    );
}

#[test]
fn select_and_shuffle_coerce_inputs_and_use_the_selected_lanes() {
    run_zig_both(
        r#"
fn check(a: [2]u8, b: @Vector(3, u8), p: @Vector(2, bool)) u8 {
    const v = @shuffle(u16, a, b, [4]i8{ 1, -3, -1, 0 });
    if (@TypeOf(v) != @Vector(4, u16)) return 1;
    if (v[0] != 2 or v[1] != 5 or v[2] != 3 or v[3] != 1) return 2;
    const s = @select(u16, p, a, @Vector(2, u16){ 30, 40 });
    if (s[0] != 1 or s[1] != 40) return 3;
    const t = @select(u8, [2]bool{ false, true }, a, [2]u8{ 5, 6 });
    if (t[0] != 5 or t[1] != 2) return 4;
    const r = @shuffle(u8, undefined, b, @Vector(3, i32){ -2, undefined, -3 });
    if (r[0] != 4 or r[2] != 5) return 5;
    const empty = @shuffle(u8, [0]u8{}, undefined, [1]i32{ undefined });
    if (@TypeOf(empty) != @Vector(1, u8)) return 6;
    if (@TypeOf(@shuffle(u8, a, b, [2]i32{ 0, -1 })) != @Vector(2, u8)) return 7;
    if (@TypeOf(@select(u8, p, a, a)) != @Vector(2, u8)) return 8;
    return 0;
}
pub fn main() u8 {
    const folded = comptime check(.{ 1, 2 }, .{ 3, 4, 5 }, .{ true, false });
    if (folded != 0) return folded;
    return check(.{ 1, 2 }, .{ 3, 4, 5 }, .{ true, false });
}
"#,
        0,
    );
}

#[test]
fn vectors_splat_shuffle_select_reduce() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const a: @Vector(4, i32) = .{ 1, 2, 3, 4 };
    const b: @Vector(4, i32) = @splat(10);
    const c = a + b;
    const rev = @shuffle(i32, c, undefined, [4]i32{ 3, 2, 1, 0 });
    const sum = @reduce(.Add, rev);
    // (11 + 12 + 13 + 14) = 50; minus rev[3] (11) = 39; plus 3 = 42
    return @intCast(sum - rev[3] + 3);
}
"#,
        42,
    );
}

#[test]
fn the_calling_convention_is_evaluated_once_across_specializations() {
    let errors = compile_errors(
        r#"
fn identity(comptime T: type, value: T) callconv(cc: {
    @compileLog("convention");
    break :cc .auto;
}) T { return value; }
pub fn main() u8 { return identity(u8, 21) + identity(u6, 21); }
"#,
    );
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message.matches("convention").count(),
        1,
        "{errors:?}"
    );
}

#[test]
fn a_checked_function_alias_compares_by_declaration() {
    run_zig_both(
        r#"
fn empty() void {}
fn other() void {}
fn one(x: u8) u8 { return x; }
fn two(x: u8) u8 { return x; }
pub fn main() u8 {
    const alias = empty;
    const copied = one;
    if (comptime empty != alias or alias != empty or alias == other) return 1;
    if (comptime one != copied or copied != one or copied == two) return 2;
    return copied(42);
}
"#,
        42,
    );
}

#[test]
fn a_known_initializer_preserves_the_effects_of_each_lane_once() {
    run_zig_both(
        r#"
var count: u8 = 0;
fn tick() void { count += 1; }
inline fn mark(comptime n: u8) u8 {
    tick();
    const value: u8 = n;
    return value;
}
pub fn main() u8 {
    const lanes: @Vector(2, u8) = .{ mark(250), mark(9) };
    const sum = @addWithOverflow(lanes[0], lanes[1]);
    comptime if (sum[0] != 3 or sum[1] != 1) @compileError("incorrect sum");
    const src: *const [4:0]u8 = &.{ 40, 1, 2, 3 };
    const view: []const i8 = @ptrCast(src);
    comptime if (view.len != 4) @compileError("sentinel counted as data");
    return @as(u8, @intCast(view[0])) + count;
}
"#,
        42,
    );
}

#[test]
fn an_inferred_switch_result_keeps_the_known_integer_sign() {
    run_zig_both(
        r#"
const Payload = union(enum) { u: u64, i: i64 };
fn make(value: anytype) Payload {
    const sign = switch (@typeInfo(@TypeOf(value))) {
        .int => |info| info.signedness,
        .comptime_int => if (value < 0) .signed else .unsigned,
        else => unreachable,
    };
    return if (sign == .signed) .{ .i = value } else .{ .u = value };
}
fn read(x: i64, y: u64) u8 {
    return if (make(x).i == -1 and make(y).u == 4) 42 else 1;
}
pub fn main() u8 { return read(-1, 4); }
"#,
        42,
    );
}

/// A comptime `@reduce` gives the run-time one's value and the scalar fold of
/// its lanes, for lanes of any width. Integer `.Add` and `.Mul` wrap at the
/// lane width, and float `.Min` and `.Max` skip NaN.
#[test]
fn a_comptime_reduce_gives_the_run_time_value() {
    run_zig_both(
        r#"
const ReduceOp = @import("std").builtin.ReduceOp;
fn same(a: anytype, b: @TypeOf(a)) bool {
    return a == b or (@typeInfo(@TypeOf(a)) == .float and a != a and b != b);
}
fn fold(comptime op: ReduceOp, comptime T: type, comptime x: [3]T) T {
    var acc = x[0];
    for (x[1..]) |e| acc = switch (op) {
        .Add => acc +% e,
        .Mul => acc *% e,
        .And => acc & e,
        .Or => acc | e,
        .Xor => acc ^ e,
        .Min => @min(acc, e),
        .Max => @max(acc, e),
    };
    return acc;
}
fn folds(comptime T: type, comptime x: [3]T) u8 {
    var bad: u8 = 0;
    inline for (.{ .Add, .Mul, .And, .Or, .Xor, .Min, .Max }, 0..) |op, k| {
        const c = comptime @reduce(op, @as(@Vector(3, T), x));
        if (c != comptime fold(op, T, x)) bad |= 1 << k;
    }
    return bad;
}
fn check(comptime T: type, comptime x: [3]T) u8 {
    var v: @Vector(3, T) = x;
    _ = &v;
    var bad: u8 = 0;
    const ops = switch (@typeInfo(T)) {
        .int => .{ .Add, .Mul, .And, .Or, .Xor, .Min, .Max },
        .float => .{ .Add, .Mul, .Min, .Max },
        else => .{ .And, .Or, .Xor },
    };
    inline for (ops, 0..) |op, k| {
        const c = comptime @reduce(op, @as(@Vector(3, T), x));
        var m = @reduce(op, v);
        _ = &m;
        if (!same(@reduce(op, v), c) or !same(m, c)) bad |= 1 << k;
    }
    return bad;
}
pub fn main() u8 {
    const nan = @as(f64, 0) / 0;
    var bad: u8 = 0;
    bad |= check(u8, .{ 200, 100, 7 }) | folds(u8, .{ 200, 100, 7 });
    bad |= check(i8, .{ -128, 3, -1 });
    bad |= check(u65, .{ (1 << 60) | 5, 12345, 3 }) | folds(u65, .{ (1 << 60) | 5, 12345, 3 });
    bad |= check(i100, .{ -(1 << 98), 3, -7 }) | folds(i100, .{ -(1 << 98), 3, -7 });
    bad |= check(u256, .{ 5, 6, 7 }) | folds(u256, .{ 5, 6, 7 });
    bad |= check(i256, .{ -5, 6, 7 }) | folds(i256, .{ -5, 6, 7 });
    bad |= check(u256, .{ (1 << 250) | 9, 12345, 1 << 200 }) | folds(u256, .{ (1 << 250) | 9, 12345, 1 << 200 });
    bad |= check(i256, .{ -(1 << 254), 77, -3 }) | folds(i256, .{ -(1 << 254), 77, -3 });
    bad |= check(bool, .{ true, false, true });
    bad |= check(bool, .{ true, true, true });
    bad |= check(f64, .{ 1.5, -2.0, 4.0 });
    bad |= check(f64, .{ nan, 1.0, -2.0 });
    bad |= check(f64, .{ 1.0, 2.0, nan });
    bad |= check(f32, .{ 3.0, @floatCast(nan), -1.0 });
    bad |= check(f16, .{ -0.0, 0.5, @floatCast(nan) });
    const w = comptime @reduce(.Add, @Vector(2, u8){ 200, 100 });
    if (w != 44) bad |= 128;
    return bad;
}
"#,
        0,
    );
}

/// `@reduce` takes its operation as an enum literal or as a value of
/// `std.builtin.ReduceOp`, at comptime and at run time.
#[test]
fn reduce_takes_a_std_builtin_reduce_op() {
    run_zig_both(
        r#"
const std = @import("std");
fn red(comptime op: std.builtin.ReduceOp, v: @Vector(4, u8)) u8 {
    return @reduce(op, v);
}
pub fn main() u8 {
    var v: @Vector(4, u8) = .{ 1, 2, 3, 4 };
    _ = &v;
    var r: u8 = 0;
    if (red(.Add, v) == 10) r |= 1;
    if (red(.Mul, v) == 24) r |= 2;
    if (red(.Max, v) == 4) r |= 4;
    if (red(.Min, v) == 1) r |= 8;
    if (red(.Xor, v) == 4) r |= 16;
    if (red(.Or, v) == 7) r |= 32;
    if (red(.And, v) == 0) r |= 64;
    const ops = [_]std.builtin.ReduceOp{ .Mul, .Max };
    const c = comptime @reduce(ops[0], @Vector(2, u8){ 3, 5 });
    if (c == 15 and @reduce(ops[1], v) == 4) r |= 128;
    return r;
}
"#,
        255,
    );
    for src in [
        "pub fn main() u8 { var v: @Vector(2, u8) = .{ 1, 2 }; _ = &v; return @reduce(.Foo, v); }",
        "pub fn main() u8 { return comptime @reduce(.Foo, @Vector(2, u8){ 1, 2 }); }",
    ] {
        let errs = compile_errors(src);
        let want = "enum `std.builtin.ReduceOp` has no member named `Foo`";
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
        assert_eq!(errs.len(), 1, "{src}: {errs:?}");
    }
}

#[test]
fn defer_and_errdefer() {
    run_zig_both(
        r#"
fn work(fail: bool, acc: *u32) !void {
    defer acc.* += 10;
    errdefer acc.* += 5;
    if (fail) return error.Boom;
    acc.* += 1;
}

pub fn main() u8 {
    var acc: u32 = 0;
    work(false, &acc) catch {};
    work(true, &acc) catch {};
    // false: +1 +10 = 11; true: +5 +10 = 15; total = 26
    return @intCast(acc);
}
"#,
        26,
    );
}

#[test]
fn a_known_union_tag_in_a_loop_condition_skips_the_dead_body() {
    run_zig_both(
        r#"
fn f(v: u8) u8 {
    while (@typeInfo(@TypeOf(v)) == .pointer) { @compileError("unexpected pointer"); }
    while (.int != @typeInfo(@TypeOf(v))) { @compileError("expected integer"); }
    return v;
}
pub fn main() u8 { return f(42); }
"#,
        42,
    );
}

#[test]
fn comptime_type_info_and_inline_for() {
    run_zig_both(
        r#"
const S = struct {
    a: u32,
    b: u32,
    c: u32,
};

fn sumFields(s: anytype) u32 {
    var total: u32 = 0;
    inline for (@typeInfo(@TypeOf(s)).@"struct".field_names) |name| {
        total += @field(s, name);
    }
    return total;
}

pub fn main() u8 {
    const s = S{ .a = 10, .b = 12, .c = 20 };
    return @intCast(sumFields(s));
}
"#,
        42,
    );
}

#[test]
fn packed_struct_bitfields() {
    run_zig_both(
        r#"
const Flags = packed struct(u8) {
    lo: u4,
    hi: u4,
};

pub fn main() u8 {
    var f = Flags{ .lo = 10, .hi = 2 };
    const raw: u8 = @bitCast(f);
    // 2 << 4 | 10 = 32 + 10 = 42
    _ = &f;
    return raw;
}
"#,
        42,
    );
}

#[test]
fn std_arraylist_and_mem() {
    run_zig_both(
        r#"
const std = @import("std");

pub fn main() !u8 {
    var list: std.ArrayList(u32) = .empty;
    defer list.deinit(std.testing.allocator);
    try list.append(std.testing.allocator, 10);
    try list.append(std.testing.allocator, 12);
    try list.append(std.testing.allocator, 20);
    var total: u32 = 0;
    for (list.items) |x| {
        total += x;
    }
    return @intCast(total);
}
"#,
        42,
    );
}

#[test]
fn test_runner_mode() {
    let src = r#"
const std = @import("std");

test "addition" {
    try std.testing.expectEqual(@as(u32, 42), 20 + 22);
}

test "strings" {
    try std.testing.expectEqualStrings("hello", "hello");
}
"#;
    let opts = CompileOptions::default().with_test_mode(true);
    let prog = compile_source_with_options(src, &opts).unwrap_or_else(|e| {
        panic!("test compile failed:\n{}", format_errors(src, &e));
    });
    #[cfg(feature = "std")]
    assert_eq!(jit_run(&prog, &[]).expect("JIT test runner failed"), 0);
    assert_eq!(vm(prog).run().expect("VM test runner failed"), 0);
}

#[test]
#[cfg(all(
    feature = "native-emit",
    feature = "optimizer",
    feature = "target-aarch64",
    feature = "target-x86_64"
))]
fn cross_target_relocatable_emit() {
    let src = r#"
export fn zig_add(a: i32, b: i32) i32 {
    return a + b;
}
"#;
    for target in [
        Target::MacOSAarch64,
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile failed");
        let nopts = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            optimize: true,
            verify_ssa: true,
            ..crate::NativeOptions::default()
        };
        let bytes = crate::emit_native_with_options(&prog, target, nopts).expect("emit failed");
        assert!(!bytes.is_empty());
    }
}

/// A constant declared `align(64)` keeps the boundary when the object
/// moves its constant data to `.rodata` beside a string literal: the
/// section is aligned to it and the constant sits on it.
#[test]
#[cfg(all(feature = "linker", feature = "optimizer"))]
fn an_over_aligned_constant_keeps_its_alignment_in_rodata() {
    let src = r#"
const t: [4]u32 align(64) = .{ 0x11111111, 0x22222222, 0x33333333, 0x44444444 };
export fn name() [*:0]const u8 {
    return "abc";
}
export fn get(i: usize) u32 {
    return t[i & 3];
}
export fn addr() usize {
    return @intFromPtr(&t);
}
"#;
    let image: Vec<u8> = [0x11111111u32, 0x22222222, 0x33333333, 0x44444444]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile failed");
        for optimize in [false, true] {
            let nopts = crate::NativeOptions {
                output_kind: crate::OutputKind::Relocatable,
                optimize,
                ..crate::NativeOptions::default()
            };
            let bytes = crate::emit_native_with_options(&prog, target, nopts).expect("emit");
            let obj = crate::parse_et_rel(&bytes, "t.o").expect("parse");
            let ro = (obj.sections.iter().find(|s| s.name == ".rodata")).expect(".rodata");
            let at = (ro.bytes.windows(16).position(|w| w == image)).expect("the constant");
            assert!(ro.addralign >= 64, "{target:?}: align {}", ro.addralign);
            assert_eq!(
                at % 64,
                0,
                "{target:?} -O {optimize}: at {at}: {:02x?}",
                ro.bytes
            );
        }
    }
}

#[test]
fn vm_only_check_std_math_and_sha1() {
    let res = run_zig_vm(
        r#"
const std = @import("std");

pub fn main() u8 {
    var digest: [20]u8 = undefined;
    std.crypto.hash.Sha1.hash("abc", &digest, .{});
    // SHA-1("abc") starts with 0xa9
    return if (digest[0] == 0xa9) 42 else 1;
}
"#,
    );
    assert_eq!(res, 42);
}

fn run_zig_opt_verified(src: &str, expected: i64) {
    let prog = compile_source(src).unwrap_or_else(|errs| {
        panic!("Zig compile failed:\n{}", format_errors(src, &errs));
    });
    let vm_res = vm(prog.clone()).run().expect("VM failed");
    assert_eq!(vm_res, expected, "VM mismatch");
    #[cfg(all(feature = "native-emit", feature = "optimizer"))]
    {
        let nopts = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            optimize: true,
            verify_ssa: true,
            ..crate::NativeOptions::default()
        };
        let bytes = crate::emit_native_with_options(&prog, Target::host(), nopts)
            .expect("optimized native emit failed");
        assert!(!bytes.is_empty());
    }
    #[cfg(feature = "std")]
    {
        let jit_res = i64::from(jit_run(&prog, &[]).expect("JIT failed"));
        assert_eq!(jit_res, expected, "JIT mismatch");
    }
}

#[test]
fn overflow_wrapping_and_saturating_ops() {
    run_zig_opt_verified(
        r#"
pub fn main() u8 {
    const m1 = @mulWithOverflow(@as(u16, 1024), @as(u16, 1024));
    const m2 = @mulWithOverflow(@as(i8, 16), @as(i8, 8));
    const m3 = @mulWithOverflow(@as(i32, 100), @as(i32, 200));
    const a1 = @addWithOverflow(@as(u8, 250), @as(u8, 10));
    const s1 = @subWithOverflow(@as(u8, 5), @as(u8, 10));
    const sat: u8 = @as(u8, 250) +| @as(u8, 20);
    const wrap: u8 = @as(u8, 250) +% @as(u8, 10);
    var score: u8 = 0;
    if (m1[1] == 1 and m1[0] == 0) score += 10;
    if (m2[1] == 1) score += 10;
    if (m3[1] == 0 and m3[0] == 20000) score += 10;
    if (a1[1] == 1 and a1[0] == 4) score += 5;
    if (s1[1] == 1) score += 5;
    if (sat == 255 and wrap == 4) score += 2;
    return score;
}
"#,
        42,
    );
}

#[test]
fn large_aggregate_vector_return_and_sroa_wrapper() {
    run_zig_opt_verified(
        r#"
const F32x16 = @Vector(16, f32);

fn makePair(x: f32) [2]F32x16 {
    return .{ @splat(x), @splat(x + 1.0) };
}

const State = struct {
    acc: u32,
};

const Handle = struct {
    ctx: *State,

    fn add(self: Handle, v: u32) void {
        self.ctx.acc += v;
    }
};

pub fn main() u8 {
    const pair = makePair(2.0);
    var st = State{ .acc = 0 };
    const h = Handle{ .ctx = &st };
    h.add(20);
    h.add(17);
    const vf: i32 = @intFromFloat(pair[0][0] + pair[1][15]);
    return @intCast(st.acc + @as(u32, @intCast(vf)));
}
"#,
        42,
    );
}

#[test]
fn comptime_mutable_slice_print_and_struct_reification() {
    run_zig_opt_verified(
        r#"
const std = @import("std");

fn fillBuf(out: []u8) usize {
    var pos: usize = 0;
    const sub = out[pos..];
    @memcpy(sub[0..3], "abc");
    pos += 3;
    @memset(out[pos .. pos + 2], 'z');
    pos += 2;
    return pos;
}

fn MakeRecord(comptime n: usize) type {
    var names: [2][]const u8 = undefined;
    var types: [2]type = undefined;
    var attrs: [2]std.builtin.Type.Struct.FieldAttributes = undefined;
    const d0: u32 = @intCast(n);
    const d1: u32 = 12;
    names[0] = "alpha";
    types[0] = u32;
    attrs[0] = .{ .@"comptime" = false, .@"align" = @alignOf(u32), .default_value_ptr = @ptrCast(&d0) };
    names[1] = "beta";
    types[1] = u32;
    attrs[1] = .{ .@"comptime" = false, .@"align" = @alignOf(u32), .default_value_ptr = @ptrCast(&d1) };
    return @Struct(.auto, null, &names, &types, &attrs);
}

pub fn main() u8 {
    const made = comptime blk: {
        var buf: [16]u8 = undefined;
        const n = fillBuf(&buf);
        break :blk buf[0..n].*;
    };
    const printed = comptime std.fmt.comptimePrint("{s}-{}", .{ &made, 7 });
    const R = MakeRecord(23);
    const r = R{};
    // r.alpha(23) + r.beta(12) + printed.len("abczz-7" == 7) = 42
    return @intCast(r.alpha + r.beta + printed.len);
}
"#,
        42,
    );
}

#[test]
fn destructuring_inline_for_continue_and_peer_block_breaks() {
    run_zig_opt_verified(
        r#"
fn splitPair(x: u32) struct { u32, u32 } {
    return .{ x / 2, x - x / 2 };
}

fn pickSlice(flag: bool, ch: *const u8) []const u8 {
    return blk: {
        if (flag) break :blk @as(*const [1]u8, ch);
        break :blk "hello";
    };
}

pub fn main() u8 {
    const a, const b = splitPair(21);
    const items = [_]u32{ 1, 2, 3, 4, 5, 6 };
    var sum: u32 = 0;
    inline for (items) |v| {
        if (v % 2 == 1) continue;
        sum += v;
    }
    // sum of evens = 2 + 4 + 6 = 12
    const c: u8 = 'X';
    var s = pickSlice(false, &c);
    s.len -= 1; // "hell" -> len 4
    const s2 = pickSlice(true, &c); // "X" -> len 1
    // a(10) + b(11) + sum(12) + s.len(4) + s2.len(1) + 4 = 42
    return @intCast(a + b + sum + s.len + s2.len + 4);
}
"#,
        42,
    );
}

#[test]
fn explicit_union_tag_and_vtable_field_parent_ptr() {
    run_zig_opt_verified(
        r#"
const Tag = enum(u8) { a = 1, b = 2 };
const Val = union(Tag) { a: u32, b: u32 };

const Iface = struct {
    vtable: *const VTable,
    const VTable = struct {
        read: *const fn (*Iface) u32,
    };
};

const Impl = struct {
    value: u32,
    iface: Iface = .{
        .vtable = &.{ .read = readImpl },
    },

    fn readImpl(p: *Iface) u32 {
        const self: *Impl = @alignCast(@fieldParentPtr("iface", p));
        return self.value;
    }
};

pub fn main() u8 {
    var imp = Impl{ .value = 30 };
    const got = imp.iface.vtable.read(&imp.iface);
    const u = Val{ .b = 10 };
    const t: u8 = @intFromEnum(u);
    return @intCast(got + u.b + t);
}
"#,
        42,
    );
}

#[test]
fn malformed_inputs_never_panic() {
    let bad_cases = [
        "",
        "pub fn",
        "pub fn main( {}",
        "const x = @unknownBuiltin(1, 2);",
        "const S = struct { a: UndefinedType }; pub fn main() void { var s: S = undefined; _ = s.a; }",
        "pub fn main() u8 { return 1 + ; }",
        "const a = \"unterminated",
        "comptime { var i: usize = 0; while (true) : (i += 1) {} }",
        "const U = union(enum) { a: u32 }; pub fn main() u8 { const u = U{ .missing = 1 }; return 0; }",
    ];
    for src in bad_cases {
        let _ = parse(src);
        let _ = compile_source(src);
    }
}

/// Each ended the compiler -- a panic in lowering, a stack overflow in
/// sema -- and is a diagnostic. The driver's stack holds the deepest nesting.
#[test]
fn i128_div_rem_floor_mod_and_comptime_int_rhs() {
    run_zig_opt_verified(
        r#"
fn calc(x: i128, y: i128) i32 {
    const q = @divTrunc(x, y);
    const r = @rem(x, y);
    const f = @divFloor(x, 1_000);
    const m = @mod(-7, @as(i128, 5));
    return @intCast(q + r + f + m);
}
pub fn main() u8 {
    // x=-10050, y=300: q=-33, r=-150, f=-11, m=3 -> -191; add 233 = 42
    return @intCast(calc(-10_050, 300) + 233);
}
"#,
        42,
    );
}

#[test]
fn switch_ptr_captures_labeled_continue_and_non_exhaustive_enum() {
    run_zig_opt_verified(
        r#"
const U = union(enum) { a: i32, b: i32 };
const Tag = enum(u8) { zero = 0, _ };
fn run(u: *U, raw: u8) i32 {
    switch (u.*) {
        .a => |*p| p.* += 10,
        else => |*whole| whole.* = .{ .a = 7 },
    }
    var state: i32 = 0;
    const step: i32 = loop: switch (state) {
        0 => { state = 1; continue :loop 1; },
        1 => 20,
        else => 0,
    };
    const tag_score: i32 = switch (@as(Tag, @enumFromInt(raw))) {
        .zero => 5,
        _ => @intFromEnum(@as(Tag, @enumFromInt(raw))),
    };
    const v: i32 = switch (u.*) { .a => |x| x, .b => |x| x };
    return v + step + tag_score;
}
pub fn main() u8 {
    var ua = U{ .a = 2 };
    var ub = U{ .b = 99 };
    // run(&ua, 0): 12 + 20 + 5 = 37; run(&ub, 3): 7 + 20 + 3 = 30 -> 37 + 30 - 25 = 42
    return @intCast(run(&ua, 0) + run(&ub, 3) - 25);
}
"#,
        42,
    );
}

/// A labeled switch's `continue` replaces the operand its prongs capture:
/// by value in `else` and in a named prong, as a whole tagged union, and
/// by reference when a prong captures a pointer.
#[test]
fn labeled_switch_continue_rebinds_the_captured_operand() {
    run_zig_opt_verified(
        r#"
const U = union(enum) { a: u32, b: u32, c: u32 };
fn halve(start: u32) u32 {
    return s: switch (start) {
        0...3 => |y| y,
        else => |x| continue :s x / 2,
    };
}
fn halveNamed(start: u32) u32 {
    return s: switch (start) {
        0...3 => |y| y,
        4...100 => |x| continue :s x / 2,
        else => 99,
    };
}
fn bump(start: U) u32 {
    return s: switch (start) {
        .a => |x| continue :s .{ .b = x + 1 },
        .b => |y| if (y < 9) continue :s .{ .a = y * 2 } else y,
        .c => 0,
    };
}
fn byRef() u32 {
    var a: U = .{ .a = 100 };
    var b: U = .{ .b = 200 };
    var c: U = .{ .c = 300 };
    inc: switch (a) {
        .a => |*x| {
            x.* += 1;
            continue :inc b;
        },
        .b => |*x| {
            x.* += 10;
            continue :inc c;
        },
        .c => |*x| x.* += 50,
    }
    return (a.a - 100) + (b.b - 200) + (c.c - 300);
}
pub fn main() u8 {
    var n: u32 = undefined;
    n = 32;
    var u: U = undefined;
    u = .{ .a = 1 };
    // 2 + 2 * 4 + 11 * 8 = 98, and 1 + 10 + 50 when each capture wrote its own operand
    return @intCast(halve(n) + halveNamed(n) * 4 + bump(u) * 8 + byRef() - 61);
}
"#,
        98,
    );
}

/// A `_` prong takes a non-exhaustive enum's unnamed values and `else`
/// its named tags, at runtime, at comptime and in a switch loop.
#[test]
fn underscore_prong_takes_unnamed_values_and_else_named_tags() {
    run_zig_opt_verified(
        r#"
const E = enum(u8) { a, b, c, _ };
fn score(e: E) u8 {
    return switch (e) {
        .a => 1,
        .b, .c => 2,
        _ => 100,
    };
}
fn score2(e: E) u8 {
    return switch (e) {
        .a => 1,
        else => 2,
        _ => 100,
    };
}
fn score3(e: E) u8 {
    return switch (e) {
        .a => 1,
        .b, _ => 50,
        .c => 3,
    };
}
fn loop(start: E) u8 {
    return s: switch (start) {
        .a => continue :s .c,
        else => continue :s @enumFromInt(123),
        .b, _ => |x| @intFromEnum(x),
    };
}
comptime {
    if (score2(@enumFromInt(7)) != 100) @compileError("unnamed");
    if (score2(.c) != 2) @compileError("named");
    if (loop(.a) != 123) @compileError("loop");
}
pub fn main() u8 {
    var x: u8 = undefined;
    x = 7;
    var e: E = undefined;
    e = .a;
    // 100 + 100 + 2 + 50 + 3 + 123 = 378
    const total: u32 = @as(u32, score(@enumFromInt(x))) + score2(@enumFromInt(x)) + score2(.c) +
        score3(@enumFromInt(x)) + score3(.c) + loop(e);
    return @intCast(total - 300);
}
"#,
        78,
    );
}

/// A tag capture is comptime-known in a one-case prong and in each arm an
/// `inline else` expands to, and reads the operand's tag in a prong with
/// several cases.
#[test]
fn tag_captures_in_single_multi_and_inline_prongs() {
    run_zig_opt_verified(
        r#"
const U = union(enum) { a, b: i32, c: u8, d: i32 };
fn tagOf(u: U) u32 {
    return switch (u) {
        .a => |_, tag| if (comptime tag == .a) 1 else 0,
        .b, .d => |_, tag| @as(u32, @intFromEnum(tag)) * 10,
        inline else => |payload, tag| @as(u32, payload) + @as(u32, @intFromEnum(tag)) * 100,
    };
}
pub fn main() u8 {
    var u: U = undefined;
    u = .a;
    var total = tagOf(u);
    u = .{ .b = 5 };
    total += tagOf(u);
    u = .{ .d = 5 };
    total += tagOf(u);
    u = .{ .c = 7 };
    total += tagOf(u);
    // 1 + 10 + 30 + 207 = 248
    return @intCast(total);
}
"#,
        248,
    );
}

#[test]
fn switch_captures_narrow_the_error_set_and_keep_the_address_of_an_if_branch() {
    run_zig_both(
        r#"
fn value(e: error{A, B, C}) u8 {
    var x: error{A}!u8 = 8;
    const ptr = &(if (x) |*v| v.* else |err| switch (err) {
        error.A => return 0,
        error.B => comptime unreachable,
    });
    comptime if (@TypeOf(ptr) != *u8) unreachable;
    ptr.* += 1;
    switch (e) {
        error.A, error.B => |s| {
            comptime if (@TypeOf(s) != error{A,B}) unreachable;
            return x catch unreachable;
        },
        else => |s| {
            comptime if (@TypeOf(s) != error{C}) unreachable;
            return 3;
        },
    }
}
pub fn main() u8 {
    return value(error.B) + value(error.C) + comptime (value(error.A) + value(error.C));
}
"#,
        24,
    );
}

#[test]
fn switch_captures_preserve_union_field_alignment_and_else_holds_the_union() {
    run_zig_both(
        r#"
const U = union(enum) { a: u8 align(8), b: u8 align(4), c: u8, empty: enum {}, impossible: noreturn };
fn value(u: U) u8 {
    if (u == .impossible) @compileError("impossible");
    switch (u) {
        .a, .b => |*v| {
            comptime if (@TypeOf(v) != *align(4) const u8) unreachable;
            return v.*;
        },
        .empty, .impossible => comptime unreachable,
        else => |whole| return whole.c,
    }
}
pub fn main() u8 {
    return value(.{.a=2}) + value(.{.c=4}) + comptime (value(.{.b=3}) + value(.{.c=4}));
}
"#,
        13,
    );
}

#[test]
fn packed_union_switch_uses_backing_bits_and_extern_union_preserves_bytes() {
    run_zig_both(
        r#"
const P = packed union(u2) { x: u2, y: i2 };
fn choose(p: P) u8 {
    return switch (p) {
        .{ .x = 0 }, .{ .x = 1 } => 4,
        .{ .y = -2 } => 7,
        .{ .y = -1 } => 9,
    };
}
const E = extern union { word: u32, byte: u8 };
const bytes = [_]u8{1, 2, 3, 4};
const e = @as(*align(1) const E, @ptrCast(&bytes)).*;
pub fn main() u8 {
    return choose(.{ .x = 2 }) + comptime choose(.{ .x = 3 }) + e.byte;
}
"#,
        17,
    );
}

#[test]
fn known_result_keeps_exits_before_and_after_the_single_break() {
    run_zig_both(
        r#"
fn f(t: bool) u8 {
    const x: comptime_int = a: { if (!t) return 4; break :a 2; };
    const y: comptime_int = b: { if (t) break :b 3; return 7; };
    comptime if (x + y != 5) unreachable;
    return x + y;
}
pub fn main() u8 { return f(true) + f(false); }
"#,
        9,
    );
}

#[test]
fn splat_appends_the_sentinel_and_vector_conversion_uses_only_the_elements() {
    run_zig_both(
        r#"
fn value(n: u24) u8 {
    const a: [4:42]u24 = @splat(n);
    const v: @Vector(4, u24) = a;
    const p: [*]const u24 = &a;
    const b: [0:9]u24 = @splat(n);
    const q: [*]const u24 = &b;
    comptime if (q[0] != 9) unreachable;
    return @intCast(v[3] + p[4] + q[0]);
}
pub fn main() u8 { return value(3) + comptime value(4); }
"#,
        109,
    );
}

#[test]
fn select_accepts_array_masks_and_exact_shifts_apply_to_each_lane() {
    run_zig_both(
        r#"
fn value(m: [3]bool, x: @Vector(3,u8)) u8 {
    const counts = @Vector(3, u3){1, 0, 2};
    const mask = @as(@Vector(3,bool), m);
    const flags = ~mask ^ @Vector(3,bool){true,false,true};
    const v = @select(u8, m, @shlExact(x, counts), x);
    const z = @select(u8, @Vector(0, bool){}, undefined, undefined);
    comptime if (@as(u0, @bitCast(z)) != 0) unreachable;
    if (!flags[0] or !flags[1] or !flags[2]) return 0;
    return v[0] + v[1] + v[2];
}
pub fn main() u8 {
    const m = [3]bool{ true, false, true };
    return value(m, .{1,2,3}) + comptime value(m, .{2,3,4});
}
"#,
        39,
    );
}

#[test]
fn from_backing_int_preserves_every_limb_of_a_packed_union() {
    run_zig_both(
        r#"
const U = packed union(i200) { bits: u200 };
fn check(bits: i200) u8 {
    const u: U = @fromBackingInt(bits);
    return @intFromBool(u == U{ .bits = (1 << 199) + 10 });
}
pub fn main() u8 {
    const bits = @as(i200, @bitCast(@as(u200, (1 << 199) + 10)));
    return check(bits) + comptime check(bits);
}
"#,
        2,
    );
}

#[test]
fn a_large_global_buffer_preserves_alignment_through_a_packed_field() {
    run_zig_both(
        r#"
var byte: u8 = 1;
var data: [256]u8 = undefined;
const S = packed struct { a: i32, b: u8 };
pub fn main() u8 {
    const p: *align(16) S = @alignCast(@as(*align(1) S, @ptrCast(&data[0])));
    if (@intFromPtr(p) != @intFromPtr(&p.a)) return 0;
    p.a = 25;
    return @intCast(p.a + byte);
}
"#,
        26,
    );
}

#[test]
fn c_pointer_access_does_not_propagate_the_null_address_to_the_pointee() {
    run_zig_both(
        r#"
fn read(p: [*c]const u8, n: usize) u8 {
    const s = p[0..n];
    if (@TypeOf(s) != []const u8) return 1;
    if (@TypeOf(&p.*) != *const u8) return 2;
    if (@TypeOf(p[0..1]) != *const [1]u8) return 3;
    if (@TypeOf(&@as(*allowzero u8, @ptrFromInt(1)).*) != *allowzero u8) return 4;
    return s[0];
}
pub fn main() u8 {
    const p: [*c]const u8 = "a";
    if (comptime @TypeOf(&p.*) != *const u8) return 5;
    if (comptime @TypeOf(p[0..1]) != *const [1]u8) return 6;
    return read("a", 1);
}
"#,
        97,
    );
}

#[test]
fn reified_pointer_attributes_keep_the_c_null_address_and_typed_null_sentinel() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const p = @typeInfo([*c]const u8).pointer;
    if (!p.attrs.@"allowzero") return 1;
    if ([*c]const u8 != @Pointer(.c, p.attrs, p.child, null)) return 2;
    const S = @Pointer(.slice, .{}, ?*i32, @as(?*i32, null));
    if (S != [:null]?*i32 or S == []?*i32) return 3;
    if (@typeInfo(enum {}).@"enum".tag_type != noreturn) return 4;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn defer_errdefer_lifo_and_while_err_union_opt_ptr() {
    run_zig_opt_verified(
        r#"
const E = error{ Done, Beta };
var log_val: i32 = 0;
fn work(fail: bool) E!i32 {
    errdefer |err| {
        log_val = if (err == E.Beta) 20 else 1;
    }
    defer log_val += 2;
    if (fail) return E.Beta;
    return 10;
}
const Iter = struct {
    n: i32,
    fn next(self: *Iter) E!i32 {
        if (self.n >= 3) return E.Done;
        const v = self.n;
        self.n += 1;
        return v;
    }
};
pub fn main() u8 {
    const a = work(false) catch 0;
    const b = work(true) catch 2;
    var it = Iter{ .n = 1 };
    var sum: i32 = 0;
    while (it.next()) |v| {
        sum += v;
    } else |err| {
        if (err == E.Done) sum += 3;
    }
    var opt: ?i32 = 2;
    while (opt) |*p| {
        p.* += 2;
        sum += p.*;
        if (p.* >= 4) opt = null;
    }
    // a=10, b=2, log_val=20 (defer +2 then errdefer =20), sum=(1+2+3)+4=10 -> 42
    return @intCast(a + b + log_val + sum);
}
"#,
        42,
    );
}

#[test]
fn comptime_live_mut_for_inline_while_and_pointer_arith() {
    run_zig_opt_verified(
        r#"
const Item = struct { a: i32, b: i32 };
fn run(skip: usize, items: []Item) i32 {
    comptime var arr = [3]i32{ 1, 2, 3 };
    comptime {
        for (&arr) |*item| item.* *= 2;
    }
    comptime var i: usize = 0;
    var acc: i32 = 0;
    const tail = inline while (i < 5) : (i += 1) {
        if (i != skip) acc += @intCast(i);
    } else @as(i32, 3);
    var p: [*]Item = items.ptr;
    p += 2;
    const v2 = p[0].a + p[0].b;
    p -= 1;
    const v1 = p[0].a + p[0].b;
    // arr sum=12; acc=(0+1+3+4)=8, tail=3; v1=9, v2=10 -> 12+8+3+9+10 = 42
    return arr[0] + arr[1] + arr[2] + acc + tail + v1 + v2;
}
pub fn main() u8 {
    var arr = [_]Item{ .{ .a = 1, .b = 1 }, .{ .a = 4, .b = 5 }, .{ .a = 3, .b = 7 } };
    return @intCast(run(2, &arr));
}
"#,
        42,
    );
}

/// `@truncate` takes the low bits of an integer that `@intFromFloat` made;
/// `@intFromFloat` on its own needs a value that fits its type.
#[test]
fn a_truncated_integer_from_a_float_keeps_its_low_bits() {
    run_zig_both(
        r#"
noinline fn low32(d: f64) i64 {
    const wide: i64 = @intFromFloat(d);
    return @as(i32, @truncate(wide));
}
noinline fn low16(d: f64) i64 {
    return @as(i16, @truncate(@as(i64, @intFromFloat(d))));
}
noinline fn direct(d: f64) i64 {
    return @as(i32, @intFromFloat(d));
}
pub fn main() u8 {
    var d: f64 = 3000040136;
    _ = &d;
    if (low32(d) != -1294927160) return 1;
    if (low16(d) != -1336) return 2;
    if (direct(-d / 2) != -1500020068) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn f16_runtime_ops_nested_packed_structs_and_bitops() {
    run_zig_opt_verified(
        r#"
const Inner = packed struct(u8) { lo: u3, hi: i5 };
const Outer = packed struct(u16) { a: Inner, b: u4, c: i4 };
fn calc(n: i32, o: Outer) i32 {
    const h: f16 = @floatFromInt(n);
    const v: @Vector(2, f16) = .{ h, -h + @as(f16, 12.0) };
    const fv: i32 = @intFromFloat(@as(f64, @floatCast(@reduce(.Add, v))));
    const raw: u16 = @bitCast(o);
    const back: Outer = @bitCast(raw);
    const lz: i32 = @intCast(@clz(@as(u16, 0x00ff)));
    const tz: i32 = @intCast(@ctz(@as(u16, 0x0100)));
    // fv=12, lz=8, tz=8, lo=5, hi=-3, b=11, c=-4 -> 12+8+8+5-3+11-4 = 37; + 5 = 42
    return fv + lz + tz + @as(i32, back.a.lo) + @as(i32, back.a.hi) + @as(i32, back.b) + @as(i32, back.c) + 5;
}
pub fn main() u8 {
    const o = Outer{ .a = .{ .lo = 5, .hi = -3 }, .b = 11, .c = -4 };
    return @intCast(calc(5, o));
}
"#,
        42,
    );
}

#[test]
fn struct_init_if_else_does_not_swallow_next_field() {
    run_zig_opt_verified(
        r#"
const Box = struct { a: i32, b: i32, c: i32 };
fn make(flag: bool, x: i32, y: i32) Box {
    return .{
        .a = if (flag) x else 0,
        .b = y,
        .c = if (!flag) x else y,
    };
}
pub fn main() u8 {
    const b1 = make(true, 10, 15);
    const b2 = make(false, 2, 0);
    // b1 = {10, 15, 15} (sum 40), b2 = {0, 0, 2} (sum 2) -> 42
    return @intCast(b1.a + b1.b + b1.c + b2.a + b2.b + b2.c);
}
"#,
        42,
    );
}

#[test]
fn runtime_global_branch_and_comptime_global_addr() {
    run_zig_opt_verified(
        r#"
var counter: i32 = 0;
const counter_ptr: *i32 = &counter;

fn bump() i32 {
    if (counter == 0) {
        counter_ptr.* = 1;
    }
    if (counter == 1) {
        counter += 41;
    }
    return counter;
}

pub fn main() u8 {
    return @intCast(bump());
}
"#,
        42,
    );
}

#[test]
fn inline_asm_and_source_line_tracking() {
    let src = r#"
extern "user32" fn dummy_win_api(x: i32) callconv(.c) i32;

fn add_asm(a: u64, b: u64) u64 {
    return asm ("add %[b], %[a]"
        : [ret] "=r" (-> u64),
        : [a] "0" (a),
          [b] "r" (b),
    );
}

pub fn main() u8 {
    _ = &dummy_win_api;
    return @intCast(add_asm(19, 23));
}
"#;
    let prog = compile_source_with_options(
        src,
        &CompileOptions {
            target: Target::LinuxX64,
            ..CompileOptions::default()
        },
    )
    .expect("inline asm zig compile");
    assert!(
        prog.default_libs.iter().any(|l| l == "user32"),
        "expected user32 in default_libs: {:?}",
        prog.default_libs
    );
    assert!(
        crate::badc_codegen::ssa::bodies::prebuilt(&prog)
            .iter()
            .any(|f| f.inst_src.iter().any(|s| s.line > 0)),
        "expected non-zero source lines in Zig SSA functions"
    );
    let vm_src = r#"
fn add_asm(a: u64, b: u64) u64 {
    return asm ("add %[b], %[a]"
        : [ret] "=r" (-> u64),
        : [a] "0" (a),
          [b] "r" (b),
    );
}
pub fn main() u8 {
    return @intCast(add_asm(19, 23));
}
"#;
    let vm_prog = compile_source_with_options(
        vm_src,
        &CompileOptions {
            target: Target::LinuxX64,
            ..CompileOptions::default()
        },
    )
    .expect("inline asm vm compile");
    assert_eq!(vm(vm_prog).run().expect("inline asm vm run"), 42);
}

/// Enum and union tags of types wider than 128 bits keep their values: run-time
/// stores, `@tagName`, `@intFromEnum` and `switch` read them exactly.
#[test]
fn tags_wider_than_128_bits_keep_their_values() {
    run_zig_both(
        r#"
fn eql(a: []const u8, b: []const u8) bool {
    if (a.len != b.len) return false;
    for (a, b) |x, y| if (x != y) return false;
    return true;
}
fn check(comptime T: type) u8 {
    const max = ~@as(T, 0);
    const E = enum(T) { a = max - 125, b = 125, c = 0, d = max };
    var r: u8 = 0;
    var e: E = .a;
    _ = &e;
    if (eql(@tagName(e), "a")) r |= 1;
    e = .c;
    if (eql(@tagName(e), "c")) r |= 2;
    e = .d;
    if (eql(@tagName(e), "d")) r |= 4;
    if (@intFromEnum(E.d) == max) r |= 8;
    return r;
}
const max257 = ~@as(u257, 0);
const U = union(enum(u257)) { a: u8 = max257, b: u16 = 3 };
const S = enum(i257) { a = -(1 << 256), b = -1, c };
pub fn main() u8 {
    var r: u8 = 0;
    if (check(u127) == 15) r |= 1;
    if (check(u257) == 15) r |= 2;
    var u: U = .{ .a = 7 };
    _ = &u;
    if (@intFromEnum(u) == max257 and u.a == 7 and eql(@tagName(u), "a")) r |= 4;
    u = .{ .b = 9 };
    if (@intFromEnum(u) == 3 and eql(@tagName(u), "b")) r |= 8;
    var s: S = .a;
    _ = &s;
    if (eql(@tagName(s), "a") and @intFromEnum(s) == -(1 << 256)) r |= 16;
    s = .c;
    if (@intFromEnum(s) == 0 and @intFromEnum(S.b) == -1) r |= 32;
    switch (s) {
        .a, .b => {},
        .c => r |= 64,
    }
    return r;
}
"#,
        127,
    );
}

/// `@Union` lays out a declared tag enum before it reads the enum's fields.
#[test]
fn union_builtin_lays_out_a_declared_tag_enum() {
    run_zig_both(
        r#"
const E = enum { a, b };
const U = @Union(.auto, E, &.{ "a", "b" }, &.{ u32, u8 }, &.{ .{}, .{} });
pub fn main() u8 {
    var u: U = .{ .b = 7 };
    _ = &u;
    return switch (u) {
        .a => |v| @intCast(v),
        .b => |v| v,
    };
}
"#,
        7,
    );
}

#[test]
fn type_builtins_construct_the_types_their_arguments_name() {
    run_zig_opt_verified(
        r#"
const E = @Enum(u8, .exhaustive, &.{ "x", "y" }, &.{ 4, 9 });
const N = @Enum(u4, .nonexhaustive, &.{"z"}, &.{1});
const U = @Union(.auto, E, &.{ "x", "y" }, &.{ u32, void }, &.{ .{}, .{} });
const P = @Pointer(.many, .{ .@"const" = true }, u16, null);
const F = @Fn(&.{ u8, u8 }, &.{ .{}, .{} }, u8, .{});
fn add(a: u8, b: u8) u8 {
    return a + b;
}
comptime {
    if (@Int(.unsigned, 8) != u8) @compileError("unsigned");
    if (@Int(.signed, 3) != i3) @compileError("signed");
    if (P != [*]const u16) @compileError("pointer");
    if (F != fn (u8, u8) u8) @compileError("fn");
    if (@EnumLiteral() != @TypeOf(.foo)) @compileError("enum literal");
}
pub fn main() u8 {
    const f: *const F = &add;
    var u: U = .{ .x = 30 };
    _ = &u;
    const n: N = @enumFromInt(5);
    const payload: u8 = switch (u) {
        .x => |v| @intCast(v),
        .y => 0,
    };
    return @intFromEnum(E.y) + @intFromEnum(n) + payload + f(1, 2);
}
"#,
        47,
    );
}

#[test]
fn div_floor_and_div_ceil_round_toward_their_infinities() {
    run_zig_opt_verified(
        r#"
comptime {
    if (@divFloor(7, -2) != -4) @compileError("floor 7 -2");
    if (@divFloor(-7, -2) != 3) @compileError("floor -7 -2");
    if (@divCeil(7, 2) != 4) @compileError("ceil 7 2");
    if (@divCeil(-7, 2) != -3) @compileError("ceil -7 2");
    if (@divCeil(7, -2) != -3) @compileError("ceil 7 -2");
    if (@divCeil(-7, -2) != 4) @compileError("ceil -7 -2");
    if (@divCeil(6, 3) != 2) @compileError("ceil exact");
}
pub fn main() u8 {
    var a: i32 = -7;
    var b: i32 = 2;
    var u: u32 = 7;
    var v: u32 = 2;
    var w: i128 = -7;
    var x: i128 = -2;
    var y: u128 = 9;
    var z: u128 = 4;
    var f: f64 = 7.5;
    _ = .{ &a, &b, &u, &v, &w, &x, &y, &z, &f };
    const s: i64 = @as(i64, @divCeil(a, b)) + @as(i64, @divCeil(u, v)) +
        @as(i64, @intCast(@divCeil(w, x))) + @as(i64, @intCast(@divCeil(y, z))) +
        @as(i64, @divFloor(a, b));
    return @intCast(s + 40 + @as(i64, @intFromFloat(@divCeil(f, 2.0))));
}
"#,
        48,
    );
}

#[test]
fn union_fields_take_explicit_tag_values() {
    run_zig_opt_verified(
        r#"
const T = union(enum(u8)) { a: u8 = 5, b: u16, c = 9 };
const Tag = @typeInfo(T).@"union".tag_type.?;
pub fn main() u8 {
    var t: T = .{ .b = 2 };
    _ = &t;
    return @intFromEnum(Tag.a) + @intFromEnum(Tag.b) + @intFromEnum(Tag.c) + @intFromEnum(@as(Tag, t));
}
"#,
        26,
    );
}

#[test]
fn return_and_break_take_no_operand_before_a_token_that_starts_none() {
    run_zig_opt_verified(
        r#"
fn early(c: bool, out: *u8) void {
    out.* = if (c) return else 7;
}
fn probe(o: ?(anyerror!u8)) u8 {
    var r: u8 = 50;
    done: {
        const v = (o orelse break :done catch break :done);
        r = v;
    }
    return r;
}
pub fn main() u8 {
    var a: u8 = 1;
    var b: u8 = 1;
    early(true, &a);
    early(false, &b);
    return a + b + probe(null) + probe(error.Fail) + probe(7);
}
"#,
        115,
    );
}

#[test]
fn orelse_and_catch_bind_tighter_than_comparisons() {
    run_zig_both(
        r#"
var o: ?u8 = null;
var e: anyerror!u8 = error.X;
pub fn main() u8 {
    var r: u8 = 0;
    if (o orelse 3 == 3) r += 1;
    if ((e catch 4 + 1) == 5) r += 2;
    if (o orelse 2 < 3 and true) r += 4;
    return r;
}
"#,
        7,
    );
}

#[test]
fn integer_types_reach_65535_bits_with_zig_layout() {
    run_zig_opt_verified(
        r#"
comptime {
    if (@sizeOf(u256) != 32) @compileError("u256");
    if (@sizeOf(u129) != 32) @compileError("u129");
    if (@alignOf(u384) != 16) @compileError("align");
    if (@bitSizeOf(u384) != 384) @compileError("bits");
    if (@sizeOf(u65535) != 8192) @compileError("u65535");
}
pub fn main() u8 {
    return @intCast(@typeInfo(u4000).int.bits % 256);
}
"#,
        160,
    );
}

fn compile_errors(src: &str) -> alloc::vec::Vec<ZigError> {
    match compile_source(src) {
        Ok(_) => panic!("expected a compile error:\n{src}"),
        Err(errs) => errs,
    }
}

#[test]
fn comptime_nosuspend_and_resume_take_a_whole_expression() {
    run_zig_both(
        r#"
const a: u8 = 20;
pub fn main() u8 {
    const x = comptime a + a + 1;
    return nosuspend x + 1;
}
"#,
        42,
    );
}

#[test]
fn std_meta_reads_fields_tags_and_declarations() {
    run_zig_both(
        r#"
const std = @import("std");
const S = struct { a: u8 = 3, b: u16, pub const k = 1; pub fn m() void {} };
const E = enum(u8) { x = 4, y = 9 };
pub fn main() u8 {
    const fe = std.meta.FieldEnum(S);
    const de = std.meta.DeclEnum(S);
    const fi = comptime std.meta.fieldInfo(S, .b);
    const ei = comptime std.meta.fieldInfo(E, .y);
    const t = comptime std.meta.tags(E);
    var r: u8 = 0;
    if (@typeInfo(fe).@"enum".field_names.len == 2) r += 1;
    if (@intFromEnum(de.m) == 1) r += 2;
    if (@bitSizeOf(fi.type) == 16) r += 4;
    if (ei.value == 9) r += 8;
    if (t[0] == .x) r += 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn scalar_token_iterators_keep_independent_delimiters() {
    run_zig_both(
        r#"
const std = @import("std");
fn check(a: u8, b: u8) u8 {
    var lines = std.mem.tokenizeScalar(u8, "\n\none\ntwo\n\n", a);
    var words = std.mem.tokenizeScalar(u8, " red   blue", b);
    const one = lines.next() orelse return 1;
    if (!std.mem.eql(u8, one, "one")) return 2;
    if (!std.mem.eql(u8, words.next() orelse return 3, "red")) return 4;
    if (!std.mem.eql(u8, lines.rest(), "\ntwo\n\n")) return 5;
    if (!std.mem.eql(u8, lines.next() orelse return 6, "two")) return 7;
    if (lines.next() != null) return 8;
    if (!std.mem.eql(u8, words.next() orelse return 9, "blue")) return 10;
    var either: std.mem.TokenIterator(u8) = std.mem.tokenizeAny(u8, ",;item;", ",;");
    if (!std.mem.eql(u8, either.next() orelse return 11, "item")) return 12;
    if (either.next() != null) return 13;
    return 42;
}
pub fn main() u8 {
    comptime {
        var wide = std.mem.tokenizeScalar(u16, &.{ 1000, 42, 1000 }, 1000);
        if (wide.next().?[0] != 42 or wide.next() != null) @compileError("wrong delimiter");
    }
    return check('\n', ' ');
}
"#,
        42,
    );
}

#[test]
fn reified_structs_take_arguments_of_their_declared_types() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    comptime {
        var names: []const []const u8 = &.{};
        var it = std.mem.tokenizeScalar(u8, "f1\nf2\nf3", '\n');
        while (it.next()) |name| names = names ++ @as([]const []const u8, &.{name});
        const T = @Struct(.auto, null, names, &@splat(usize), &@splat(.{}));
        const got = @typeInfo(T).@"struct".field_names;
        if (got.len != 3 or !std.mem.eql(u8, got[1], "f2")) @compileError("fields");
    }
    return 0;
}
"#,
        0,
    );
}

#[test]
fn a_reference_to_a_generic_function_instantiates_nothing() {
    run_zig_both(
        r#"
const std = @import("std");
const Api = struct {
    pub fn generic(comptime T: type, x: T) T { return x; }
    pub fn plain() u8 { return 5; }
};
pub fn main() u8 {
    inline for (comptime std.meta.declarations(Api)) |name| {
        _ = &@field(Api, name);
    }
    return Api.plain();
}
"#,
        5,
    );
}

#[test]
fn return_inside_a_builtin_argument_leaves_the_comptime_call() {
    run_zig_both(
        r#"
fn get(sp: ?*const anyopaque) ?u8 {
    const q: *const u8 = @ptrCast(@alignCast(sp orelse return null));
    return q.*;
}
pub fn main() u8 {
    const v = comptime get(null);
    return if (v) |x| x else 7;
}
"#,
        7,
    );
}

#[test]
fn comptime_errors_name_the_calls_that_led_to_them() {
    let errs = compile_errors(
        r#"
fn check(comptime n: u32) void {
    if (n > 2) @compileError("too big");
}
fn outer(comptime n: u32) void {
    check(n);
}
pub fn main() void {
    outer(3);
}
"#,
    );
    let e = errs.iter().find(|e| e.message == "too big").expect("error");
    let lines: alloc::vec::Vec<_> = (e.notes.iter())
        .filter(|n| n.message == "called from here")
        .map(|n| n.span.start)
        .collect();
    assert_eq!(lines.len(), 2, "{errs:?}");
}

#[test]
fn comptime_evaluation_failures_note_where_evaluation_stopped() {
    for (global, local, msg) in [
        (
            "",
            "const v = comptime outer();",
            "unable to evaluate comptime expression",
        ),
        (
            "const v = outer();",
            "",
            "unable to evaluate the value of `v`",
        ),
        (
            "var v: u32 = outer();",
            "",
            "unable to evaluate comptime expression",
        ),
    ] {
        let src = format!(
            r#"
fn inner() u32 {{
    const p: *u8 = @ptrFromInt(0x1000);
    return p.*;
}}
fn outer() u32 {{
    return inner() + 1;
}}
{global}
pub fn main() u8 {{
    {local}
    return @intCast(v);
}}
"#
        );
        let errs = compile_errors(&src);
        let e = (errs.iter()).find(|e| e.message == msg).expect("error");
        let stop = (e.notes.iter())
            .find(|n| n.message == "evaluation stopped here")
            .expect("note");
        assert_eq!(
            stop.span.start as usize,
            src.find("p.*").unwrap(),
            "{errs:?}"
        );
    }
}

#[test]
fn a_failed_comptime_declaration_is_reported_once() {
    let errs = compile_errors(
        r#"
fn inner() u32 {
    var x: u32 = 0;
    _ = @atomicRmw(u32, &x, .Add, 1, .unordered);
    return x;
}
fn a() u32 {
    const v = comptime inner();
    return v;
}
fn b() u32 {
    comptime var w = inner();
    _ = &w;
    return 0;
}
pub fn main() u8 {
    return @intCast(a() + b());
}
"#,
    );
    let n = errs
        .iter()
        .filter(|e| {
            e.message
                .contains("@atomicRmw atomic ordering must not be unordered")
        })
        .count();
    assert_eq!(n, 2, "{errs:?}");
}

/// A declaration first analyzed while a speculative comptime evaluation runs
/// keeps what it reported when the evaluation is taken back: its result is
/// kept too.
#[test]
fn a_unit_begun_in_a_failed_speculation_keeps_its_reports() {
    let errs = compile_errors(
        r#"
const v = blk: {
    @compileLog("seen");
    break :blk 1;
};
var g: u8 = 2;
fn rt() u8 {
    return g;
}
pub fn main() u8 {
    const t = .{ v, rt() };
    return t[0] + t[1];
}
"#,
    );
    assert!(
        errs[0].message.starts_with("found compile log statement"),
        "{errs:?}"
    );
}

/// As in Zig, an analysis unit reports its first error, and a unit that uses
/// a declaration whose analysis failed fails with no report of its own.
#[test]
fn a_failed_unit_reports_once_and_its_users_fail_silently() {
    let msgs = |src: &str| -> Vec<String> {
        let errs = compile_errors(src);
        errs.iter().map(|e| e.message.clone()).collect()
    };
    let import = msgs(
        r#"
const m = @import("missing.zig");
const d = m.value;
fn helper() u8 {
    return d + m.other;
}
pub fn main() u8 {
    m.f();
    const n = m.g("x");
    return @intCast(n) + helper();
}
"#,
    );
    assert_eq!(import, ["cannot find `@import(\"missing.zig\")`"]);
    let undeclared = msgs(
        r#"
pub fn main() u8 {
    foo.bar(1);
    const x: u8 = foo.baz;
    return x + foo.q.r;
}
"#,
    );
    assert_eq!(undeclared, ["undeclared identifier `foo`"]);
}

/// An undeclared name is an error in every declaration of a file analysis
/// reaches, referenced or not, as Zig's AstGen resolves names before Sema;
/// a referenced one is reported once.
#[test]
fn an_undeclared_name_in_an_unreferenced_declaration_is_an_error() {
    for use_it in ["", "    _ = Bad;\n"] {
        let src = format!(
            "const Bad = struct {{ x: DoesNotExist, y: u8 }};\npub fn main() u8 {{\n{use_it}    return 0;\n}}\n"
        );
        let errs = compile_errors(&src);
        let at = |e: &ZigError| &src[e.span.start as usize..e.span.end as usize];
        let got: Vec<(&str, &str)> = errs.iter().map(|e| (e.message.as_str(), at(e))).collect();
        let want = [("undeclared identifier `DoesNotExist`", "DoesNotExist")];
        assert_eq!(got, want, "{}", format_errors(&src, &errs));
    }
}

/// A name of the form of an integer type past Zig's widths is reported as
/// Zig reports it, not as an undeclared identifier.
#[test]
fn an_integer_type_name_zig_rejects_is_reported_as_such() {
    let errs = compile_errors(
        r#"
fn a() void {
    _ = u65536;
}
fn b() void {
    _ = i0;
}
fn c() void {
    _ = u08;
}
pub fn main() void {
    a();
    b();
    c();
    _ = u65535;
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "primitive integer type `u65536` exceeds maximum bit width of 65535",
            "signed integer cannot have bit width 0",
            "primitive integer type `u08` has leading zero"
        ]
    );
}

#[test]
fn inline_calls_keep_comptime_known_arguments_comptime_known() {
    run_zig_both(
        r#"
inline fn twice(args: anytype) u32 {
    return comptime blk: {
        break :blk args[0] * 2;
    };
}
pub fn main() u8 {
    comptime var n = 0;
    inline for (.{ 1, 2, 3 }) |v| n += v;
    return @intCast(twice(.{n}) + twice(.{@as(u32, 15)}));
}
"#,
        42,
    );
}

#[test]
fn inline_loops_unroll_no_further_than_a_comptime_break() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var k: u32 = 0;
    comptime var lhs: u2 = 0;
    inline while (true) : (lhs += 1) {
        k += 1;
        if (lhs == 3) break;
    }
    var j: u32 = 0;
    inline for (.{ 1, 2, 3, 4 }) |v| {
        if (v == 3) break;
        j += v;
    }
    return @intCast(k * 10 + j);
}
"#,
        43,
    );
}

#[test]
fn vector_casts_and_coercions_convert_each_element() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: @Vector(2, u32) = .{ 30, 67 };
    var a: @Vector(2, u16) = .{ 140, 40 };
    _ = .{ &x, &a };
    const y: @Vector(2, u8) = @intCast(x);
    const w: @Vector(2, u32) = a;
    return y[0] + y[1] + @as(u8, @intCast(w[0] - w[1]));
}
"#,
        197,
    );
}

#[test]
fn bit_builtins_preserve_the_type_of_undefined_inputs_and_known_neighboring_lanes() {
    run_zig_both(
        r#"
inline fn write(buffer: *[4]u8, value: u32, big: bool) void {
    buffer.* = if (big) @bitCast(@byteSwap(value)) else @bitCast(value);
}
pub fn main() u8 {
    var buffer: [4]u8 = undefined;
    write(&buffer, undefined, true);
    write(&buffer, 0x2a000000, true);
    const v: @Vector(2, u16) = .{ undefined, 0x2a00 };
    const swapped = comptime @byteSwap(v);
    if (swapped[1] != 42) return 1;
    return buffer[0];
}
"#,
        42,
    );
}

#[test]
fn bit_builtins_apply_to_each_vector_element() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var r: u8 = 0;
    const v: @Vector(4, u16) = .{ 1, 0xff00, 3, 0x8000 };
    const pc = comptime @popCount(v);
    if (pc[1] == 8 and @TypeOf(pc) == @Vector(4, u5)) r += 1;
    const br = comptime @bitReverse(v);
    if (br[0] == 0x8000 and br[3] == 1) r += 2;
    if ((comptime @byteSwap(v))[1] == 0x00ff) r += 4;
    if (comptime @shlExact(@as(u8, 3), 6) == 192) r += 8;
    if (comptime @shrExact(@as(i8, -64), 3) == -8) r += 16;
    if (comptime @clz(@as(u0, 0)) == 0) r += 32;
    return r;
}
"#,
        63,
    );
}

#[test]
fn comparisons_with_out_of_range_constants_fold() {
    run_zig_both(
        r#"
var x: u8 = 100;
var y: i8 = -5;
pub fn main() u8 {
    var r: u8 = 0;
    if (x < 300) r += 1;
    if (300 > x) r += 2;
    if (x != 356) r += 4;
    if (y > -200) r += 8;
    if (x >= -1) r += 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn comptime_u128_values_above_i128_max_divide_and_order() {
    run_zig_both(
        r#"
const c: u128 = @as(u128, 1) << 127;
var rt: u128 = @as(u128, 1) << 127;
pub fn main() u8 {
    const k = comptime c + (c - 1);
    const d = comptime k / 3;
    var r: u8 = 0;
    if (k == 0xffff_ffff_ffff_ffff_ffff_ffff_ffff_ffff) r += 1;
    if (d == 0x5555_5555_5555_5555_5555_5555_5555_5555) r += 2;
    if (comptime (1 << 100) >> 99 == 2) r += 4;
    if (comptime @as(u8, 200) << 1 == 144) r += 8;
    if (comptime c > 1 and c >= c - 1) r += 16;
    if (rt > 1 and comptime @max(c, 1) == c and comptime c % 10 == 8) r += 32;
    return r;
}
"#,
        63,
    );
}

#[test]
fn arithmetic_operands_do_not_take_the_result_type() {
    run_zig_both(
        r#"
const S = struct { n: u16 };
const s: S = .{ .n = 4000 };
pub fn main() u8 {
    return s.n / 100 + @typeInfo(u4000).int.bits / 100;
}
"#,
        80,
    );
}

#[test]
fn min_and_max_narrow_their_result_to_the_values_it_can_take() {
    run_zig_both(
        r#"
var ra: i32 = -5;
var rb: u32 = 7;
var rc: u8 = 200;
pub fn main() u8 {
    var r: u8 = 0;
    if (@TypeOf(@min(ra, rb)) == i32 and @min(ra, rb) == -5) r += 1;
    if (@TypeOf(@max(ra, rb)) == u32 and @max(ra, rb) == 7) r += 2;
    if (@TypeOf(@min(rc, 5)) == u3 and @min(rc, 5) == 5) r += 4;
    var x: @Vector(2, u16) = .{ 140, 40 };
    var y: @Vector(2, u32) = .{ 20, 500 };
    var z: @Vector(2, u8) = .{ 60, 15 };
    _ = .{ &x, &y, &z };
    const min = @min(x, y, z);
    const max = @max(x, y, z);
    if (@TypeOf(min) == @Vector(2, u8) and min[0] == 20 and min[1] == 15) r += 8;
    if (@TypeOf(max) == @Vector(2, u32) and max[0] == 140 and max[1] == 500) r += 16;
    const a: @Vector(2, i32) = .{ -2147483648, 2147483647 };
    const b: @Vector(2, u32) = .{ 4294967295, 0 };
    const cm = comptime @max(a, b);
    if (cm[0] == 4294967295 and cm[1] == 2147483647) r += 32;
    if (@TypeOf(@max(3, 9)) == comptime_int) r += 64;
    return r;
}
"#,
        127,
    );
}

#[test]
fn address_of_try_points_into_the_error_union() {
    run_zig_both(
        r#"
fn bump(p: *align(1) (anyerror!u32)) !void {
    const q = &(try p.*);
    q.* += 1;
}
pub fn main() u8 {
    var e: anyerror!u32 = 10;
    bump(&e) catch return 99;
    return @intCast(e catch 0);
}
"#,
        11,
    );
}

/// A run-time value coerces only as Zig's `coerceExtra` allows: in memory,
/// as a number or a payload, between a union and its tag, and element by
/// element between arrays and vectors of one length.
#[test]
fn a_run_time_value_coerces_only_as_zig_allows() {
    for (src, want) in [
        (
            "fn f(x: error{Bad}) u32 { return x; } pub fn main() void { _ = f(error.Bad); }",
            "expected type `u32`, found `error{Bad}`",
        ),
        (
            "const E = enum { a, b }; const F = enum { a, b }; var e: E = .a;\n\
             pub fn main() void { const g: F = e; _ = g; }",
            "expected type `root.F`, found `root.E`",
        ),
        (
            "const U = union(enum) { a: u8 }; const V = union(enum) { a: u8 };\n\
             var u: U = .{ .a = 1 }; pub fn main() void { const v: V = u; _ = v; }",
            "expected type `root.V`, found `root.U`",
        ),
        (
            "var s: error{ A, B } = error.A; pub fn main() void { const x: error{A} = s; _ = x; }",
            "expected type `error{A}`, found `error{A,B}`",
        ),
        (
            "var e: anyerror = error.A; pub fn main() void { const x: error{A} = e; _ = x; }",
            "expected type `error{A}`, found `anyerror`",
        ),
        (
            "var a: [2]u8 = .{ 1, 2 }; pub fn main() void { const b: [2]u16 = a; _ = b; }",
            "expected type `[2]u16`, found `[2]u8`",
        ),
        (
            "var v: @Vector(2, u8) = .{ 1, 2 }; pub fn main() void { const w: @Vector(4, u8) = v; _ = w; }",
            "expected type `@Vector(4, u8)`, found `@Vector(2, u8)`",
        ),
        (
            "var o: ?u8 = 1; pub fn main() void { const p: ?u16 = o; _ = p; }",
            "expected type `?u16`, found `?u8`",
        ),
        (
            "var n: u32 = 1; pub fn main() void { const x: void = n; _ = x; }",
            "expected type `void`, found `u32`",
        ),
        (
            "var n: u32 = 1; pub fn main() void { const x: error{E}!void = n; _ = &x; }",
            "expected type `error{E}!void`, found `u32`",
        ),
        (
            "var x: u32 = 1; pub fn main() void { var p: ?*u32 = &x; _ = &p; const q: ?*u64 = p; _ = q; }",
            "expected type `?*u64`, found `?*u32`",
        ),
    ] {
        assert_rejects(src, want);
    }
    run_zig_both(
        r#"
const E = enum { a, b };
const T = union(E) { a, b };
const U = union(E) { a: u8, b };
var a: [2]u8 = .{ 1, 2 };
var z: [2:0]u8 = .{ 3, 4 };
var v: @Vector(2, u8) = .{ 5, 6 };
var e: E = .b;
var u: U = .{ .a = 1 };
var x: u32 = 7;
var o: ?u8 = 8;
pub fn main() u8 {
    const w: @Vector(2, u16) = a;
    const y: [2]u8 = z;
    const k: [2]u16 = v;
    const t: T = e;
    const f: E = u;
    var p: *u32 = &x;
    _ = &p;
    const q: ?*const u32 = p;
    const c: [*c]u32 = p;
    const oo: ??u8 = o;
    const s: anyerror!?u8 = a[0];
    var r: u32 = w[1] + y[0] + k[1] + q.?.* + c[0] + (oo.?.? - 8) + ((s catch 0).? - 1);
    if (t == .b) r += 1;
    if (f == .a) r += 1;
    return @intCast(r);
}
"#,
        27,
    );
}

/// A comptime-known value coerces by the run-time rule but for its value:
/// a number coerces to a type that holds it, and an enum to a union whose
/// selected field has one possible value. A vector coerced to an array
/// coerces each element, so a `u128` at or above 2^127 keeps its value.
#[test]
fn a_comptime_known_value_coerces_by_the_run_time_rule() {
    for (src, want) in [
        (
            "pub fn main() void { const e: error{ A, B } = error.A; const x: error{A} = e; _ = x; }",
            "expected type `error{A}`, found `error{A,B}`",
        ),
        (
            "pub fn main() void { const o: ?u8 = 1; const p: ?u16 = o; _ = p; }",
            "expected type `?u16`, found `?u8`",
        ),
        (
            "const E = error{Bad};\n\
             pub fn main() void { const x: E!u8 = 1; const y: E!u16 = x; _ = &y; }",
            "expected type `error{Bad}!u16`, found `error{Bad}!u8`",
        ),
        (
            "pub fn main() void { const a: [2]u8 = .{ 1, 2 }; const b: [2]u16 = a; _ = b; }",
            "expected type `[2]u16`, found `[2]u8`",
        ),
        (
            "pub fn main() void { const n: u32 = 1; const x: void = n; _ = x; }",
            "expected type `void`, found `u32`",
        ),
        (
            "const E = enum { a, b }; const F = enum { a, b };\n\
             pub fn main() void { const e: E = .a; const f: F = e; _ = f; }",
            "expected type `root.F`, found `root.E`",
        ),
        (
            "pub fn main() void { const n: u32 = 300; const q: ?u8 = n; _ = q; }",
            "expected type `?u8`, found `u32`",
        ),
        (
            "pub fn main() void { const v: @Vector(2, u32) = .{ 1, 300 }; const a: [2]u8 = v; _ = a; }",
            "type `u8` cannot represent integer value `300`",
        ),
        (
            "pub fn main() void { const x: void = 7; _ = x; }",
            "expected type `void`, found `comptime_int`",
        ),
        (
            "pub fn main() void { const x: u32 = error.Bad; _ = x; }",
            "expected type `u32`, found `error{Bad}`",
        ),
        (
            "var c = true; pub fn main() void { const x: u32 = if (c) null else 5; _ = x; }",
            "expected type `u32`, found `@TypeOf(null)`",
        ),
    ] {
        assert_rejects(src, want);
    }
    run_zig_both(
        r#"
const E = enum { a, b };
const U = union(E) { a: u8, b };
fn g() u8 {
    return 3;
}
pub fn main() u8 {
    const n: u32 = 5;
    const q: ?u8 = n;
    const f: f64 = 2.0;
    const i: u8 = f;
    const v: @Vector(2, u32) = .{ 1, 4 };
    const a: [2]u8 = v;
    const e: E = .b;
    const u: U = e;
    const w: U = .b;
    const p: *const fn () u8 = g;
    const wv: @Vector(1, u128) = .{(1 << 127) + 5};
    const wa: [1]u256 = wv;
    var r: u8 = q.? + i + a[0] + a[1] + p();
    if (u == .b and w == .b) r += 1;
    if (wa[0] >> 128 == 0 and wa[0] == (1 << 127) + 5) r += 1;
    return r;
}
"#,
        17,
    );
}

/// `bool`, numbers, pointers other than C pointers and structs other than
/// tuples coerce to no other of these kinds, at run time or at comptime.
#[test]
fn a_coercion_between_kinds_zig_never_coerces_is_an_error() {
    let errs = compile_errors(
        r#"
const S = struct { a: u32 };
const k: bool = 1;
fn a() u32 {
    return true;
}
fn b() u32 {
    const s = S{ .a = 1 };
    return s;
}
fn c() bool {
    return 5;
}
fn d() *u32 {
    return 5;
}
fn e(x: u32) S {
    return x;
}
fn f() []const u8 {
    return 5;
}
fn g() ?u8 {
    const x: u8 = true;
    return x;
}
fn h(p: *u32) usize {
    return p;
}
pub fn main() void {
    _ = .{ a(), b(), c(), d(), e(1), f(), g(), h(undefined), k };
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "expected type `bool`, found `comptime_int`",
            "expected type `u32`, found `bool`",
            "expected type `u32`, found `root.S`",
            "expected type `bool`, found `comptime_int`",
            "expected type `*u32`, found `comptime_int`",
            "expected type `root.S`, found `u32`",
            "expected type `[]const u8`, found `comptime_int`",
            "expected type `u8`, found `bool`",
            "expected type `usize`, found `*u32`"
        ],
        "{errs:?}"
    );
}

/// Destructuring and tuple conversion use the same checks as an initializer,
/// even when there is no syntax node for the individual element.
#[test]
fn a_destructured_element_must_coerce_to_its_target() {
    for body in [
        "const a, const b: u8 = [2]u16{ u, u }; _ = .{ a, b };",
        "var b: u8 = undefined; _, b = [2]u16{ u, u };",
        "const a, const b: u8 = if (u == 0) .{ u, u } else .{ u, u }; _ = .{ a, b };",
        "const t: struct { u16, u16 } = .{ u, u }; const b: [2]u8 = t; _ = b;",
        "const t: struct { u16, u16 } = .{ u, u }; const b: struct { u16, u8 } = t; _ = b;",
    ] {
        let src = format!("export fn f(u: u16) void {{ {body} }}");
        let errs = compile_errors(&src);
        let ok = errs.len() == 1 && errs[0].message == "expected type `u8`, found `u16`";
        assert!(ok, "{}", format_errors(&src, &errs));
    }
}

/// A comptime destination, type operand or known element is checked before
/// it is converted, even if the value has no run-time representation.
#[test]
fn known_operands_are_checked_before_conversion() {
    assert_rejects(
        "export fn f() void { _ = @Int(.bogus, 8); }",
        "has no member named `bogus`",
    );
    for (body, msg) in [
        (
            "_ = @Int(.signed, 0);",
            "signed integer cannot have bit width 0",
        ),
        (
            "const v: comptime_int = null; _ = v;",
            "expected type `comptime_int`, found `@TypeOf(null)`",
        ),
        (
            "const v: comptime_float = true; _ = v;",
            "expected type `comptime_float`, found `bool`",
        ),
        (
            "const v: comptime_int = 1.5; _ = v;",
            "fractional component prevents float value `1.5` from coercion to type `comptime_int`",
        ),
        (
            "var v: u3 = 'A'; _ = &v;",
            "type `u3` cannot represent integer value `65`",
        ),
        (
            "var b: u8 = undefined; _, b = [2]u16{ 1, 333 };",
            "type `u8` cannot represent integer value `333`",
        ),
        (
            "const t: struct { u16, u16 } = .{ 1, 2 }; const b: [1]u16 = t; _ = b;",
            "expected type `[1]u16`, found `struct { u16, u16 }`",
        ),
    ] {
        let src = format!("export fn f() void {{ {body} }}");
        let errs = compile_errors(&src);
        let ok = errs.len() == 1 && errs[0].message == msg;
        assert!(ok, "{}", format_errors(&src, &errs));
    }
}

/// A known result can be narrower than an operand's run-time type.
#[test]
fn a_coercion_preserves_the_known_value_that_made_it_possible() {
    run_zig_both(
        r#"
const S = struct { x: bool, y: u8 };
fn known(c: bool) u8 {
    const n: u8 = @typeInfo(S).@"struct".field_names.len;
    var b: u8 = undefined;
    _, b = [2]u16{ 1, 7 };
    const t: struct { u16, u16 } = .{ 4, 5 };
    const v: [2]u8 = t;
    const left, const right: u8 = if (c) [2]u16{ 4, 5 } else t;
    if (left != 4 or right != 5) return 0;
    const a: u8, const d: u8 = switch (c) {
        true => @Vector(2, u16){ 6, 3 },
        false => [2]u16{ 2, 7 },
    };
    if (a + d != 9) return 0;
    var sum: u8 = 0;
    inline for (0..2) |i| {
        const k: u8 = 9 + i * 2;
        sum += k;
    }
    const x: u16 = 4;
    const y: u8 = if (c) x else 1;
    return n + b + v[0] + v[1] + sum + y;
}
pub fn main() u8 {
    const i: comptime_int = @as(f64, 2.0);
    const f: comptime_float = @as(u16, 2);
    if (@TypeOf(i) != comptime_int or @TypeOf(f) != comptime_float) return 1;
    if (i != 2 or f != 2) return 2;
    if (known(false) != 39) return 3;
    return known(true);
}
"#,
        42,
    );
}

/// Each literal in a destructured branch keeps the type supplied by its
/// target, including a declaration literal and an optional union.
#[test]
fn a_destructured_literal_keeps_each_elements_result_type() {
    run_zig_both(
        r#"
const A = struct { n: u8, pub const none: @This() = .{ .n = 1 }; };
const B = struct { read: bool, write: bool = false };
const C = union(enum) { none: void, value: u8 };
noinline fn pick(c: bool) u8 {
    const a: A, const b: B = if (c)
        .{ .none, .{ .read = true } }
    else
        .{ .{ .n = 3 }, .{ .read = false } };
    var x: ?C = null;
    var y: ?C = null;
    x, y = switch (c) {
        true => .{ .{ .none = {} }, .{ .none = {} } },
        false => .{ .{ .value = 2 }, .{ .value = 3 } },
    };
    if (c) {
        if (!b.read or x.? != .none or y.? != .none) return 0;
        return a.n;
    }
    if (b.read) return 0;
    return a.n + x.?.value + y.?.value;
}
pub fn main() u8 {
    return 34 * pick(true) + pick(false);
}
"#,
        42,
    );
}

/// A value that does not coerce to the payload of an optional or error
/// union is a mismatch with the optional or error union, as Zig's
/// `coerceExtra` tries the payload without reporting.
#[test]
fn a_failed_payload_coercion_names_the_destination() {
    let errs = compile_errors(
        r#"
const S = struct { a: u8 };
fn g() ?u8 {
    return true;
}
fn h() error{X}!u8 {
    return true;
}
fn k() ??u8 {
    return true;
}
fn m() ?u8 {
    return 300;
}
fn q() ?S {
    return 5;
}
fn n(p: *const u8) ?*u8 {
    return p;
}
pub fn main() void {
    var b: u8 = 1;
    _ = .{ g(), h(), k(), m(), q(), n(&b) };
}
"#,
    );
    let msgs: Vec<(&str, usize)> = (errs.iter())
        .map(|e| (e.message.as_str(), e.notes.len()))
        .collect();
    assert_eq!(
        msgs,
        [
            ("expected type `?u8`, found `bool`", 1),
            ("expected type `error{X}!u8`, found `bool`", 1),
            ("expected type `??u8`, found `bool`", 1),
            ("expected type `?u8`, found `comptime_int`", 1),
            ("expected type `?root.S`, found `comptime_int`", 1),
            ("expected type `?*u8`, found `*const u8`", 2),
        ],
        "{errs:?}"
    );
}

/// A run-time number coerces only to a type holding all its values, a
/// comptime-known one only to a type holding it exactly; an `if` branch is
/// checked against the result type, and enums, optionals and unions coerce
/// only where Zig has a rule for them.
#[test]
fn a_number_coerces_only_to_a_type_holding_its_value() {
    const SRC: &str = r#"
const E = enum(u8) { a, b };
const U = union(enum) { x: u8, z };
var y: u32 = 3;
var en: E = .a;
var o: ?u8 = 3;
fn ret(x: u32) u8 {
    return x;
}
fn assign() void {
    var z: u8 = 0;
    z = y;
    _ = &z;
}
fn take(v: u8) u8 {
    return v;
}
fn arg() void {
    _ = take(y);
}
fn branch(c: bool, x: u32) u8 {
    return if (c) x else 1;
}
fn toFloat(x: u64) f64 {
    return x;
}
fn narrowFloat(x: f64) f32 {
    return x;
}
fn inexactInt() void {
    const big: u64 = (1 << 53) + 1;
    const f: f64 = big;
    _ = f;
}
fn inexactLit() void {
    const f: f32 = 16777217;
    _ = f;
}
fn inexactFloat() void {
    const d: f64 = 0.1;
    const f: f32 = d;
    _ = f;
}
fn enumToInt() void {
    const n: u8 = en;
    _ = n;
}
fn unwrap() void {
    const m: u8 = o;
    _ = m;
}
fn floatToInt(x: f64) u8 {
    return x;
}
fn fractional() u8 {
    const x: f64 = 2.5;
    return x;
}
fn outOfRange() u8 {
    return @intFromFloat(300.5);
}
fn widen(x: u8, s: i8, h: f16) i64 {
    const a: u32 = x;
    const b: f32 = h;
    const c: i16 = s;
    const d: i9 = x;
    const e: f32 = 16777216;
    const f: f32 = 0.1;
    const g: f64 = 0.5;
    const k: f32 = g;
    const l: ?E = .b;
    const m: U = .z;
    const n: u8 = if (y == 3) 200 else 1;
    const p: u8 = 2.0;
    const q: i8 = @intFromFloat(-128.7);
    _ = .{ b, c, d, e, f, k, l, m, n, p, q };
    return a;
}
pub fn main() void {
    _ = .{ ret(1), assign(), arg(), branch(true, 1), toFloat(1), narrowFloat(1) };
    _ = .{ inexactInt(), inexactLit(), inexactFloat(), enumToInt(), unwrap() };
    _ = .{ floatToInt(1), fractional(), outOfRange(), widen(1, 1, 1) };
}
"#;
    let errs = compile_errors(SRC);
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let expected = [
        "expected type `u8`, found `u32`",
        "expected type `u8`, found `u32`",
        "expected type `u8`, found `u32`",
        "expected type `u8`, found `u32`",
        "expected type `f64`, found `u64`",
        "expected type `f32`, found `f64`",
        "type `f64` cannot represent integer value `9007199254740993`",
        "type `f32` cannot represent integer value `16777217`",
        "type `f32` cannot represent float value `0.1`",
        "expected type `u8`, found `root.E`",
        "expected type `u8`, found `?u8`",
        "expected type `u8`, found `f64`",
        "fractional component prevents float value `2.5` from coercion to type `u8`",
        "float value `300.5` cannot be stored in integer type `u8`",
    ];
    assert_eq!(msgs, expected, "{}", format_errors(SRC, &errs));
}

/// `@floor`, `@ceil`, `@trunc` and `@round` with an integer result type
/// convert the rounded value, at run time and at comptime.
#[test]
fn rounding_to_an_integer_result_type_converts_the_rounded_float() {
    run_zig_both(
        r#"
fn t(k: i32) u8 {
    const f = @as(f32, @floatFromInt(k));
    var bad: u8 = 0;
    if (@as(i32, @round(f)) != k) bad |= 1;
    if (@as(i32, @floor(f - 0.5)) != k - 1) bad |= 2;
    if (@as(i32, @ceil(f + 0.5)) != k + 1) bad |= 4;
    if (@as(i32, @trunc(@floor(f))) != k) bad |= 8;
    const c: i32 = @round(-2.5);
    if (c != -3) bad |= 16;
    const z: u0 = @floor(0.7);
    _ = z;
    return bad;
}
pub fn main() u8 {
    return t(-2) + comptime t(-2) * 32;
}
"#,
        0,
    );
}

/// An array coerces to an array of the same length only when its elements
/// coerce in memory and its sentinel is kept or dropped.
#[test]
fn an_array_coerces_to_an_array_only_in_memory() {
    const SRC: &str = r#"
var arr = [_]u8{ 1, 2 };
var wide = [_]u32{ 1, 2 };
fn length() void {
    const z: [3]u8 = arr;
    _ = z;
}
fn sentinel() void {
    const z: [2:0]u8 = arr;
    _ = z;
}
fn narrow() void {
    const z: [2]u8 = wide;
    _ = z;
}
fn widen() void {
    const z: [2]u16 = arr;
    _ = z;
}
pub fn main() void {
    _ = .{ length(), sentinel(), narrow(), widen() };
}
"#;
    let errs = compile_errors(SRC);
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let expected = [
        "expected type `[3]u8`, found `[2]u8`",
        "expected type `[2:0]u8`, found `[2]u8`",
        "expected type `[2]u8`, found `[2]u32`",
        "expected type `[2]u16`, found `[2]u8`",
    ];
    assert_eq!(msgs, expected, "{}", format_errors(SRC, &errs));
}

/// A pointer coerces to another pointer type only when its element type
/// coerces in memory, its size, sentinel and alignment allow it, or by
/// one of Zig's pointer rules: `*T` to `*[1]T`, `*[N]T` to a slice or a
/// many-item pointer, and a non-pointer element to `*anyopaque`; a
/// function returning `noreturn` coerces to one of any return type.
#[test]
fn a_pointer_coerces_only_to_a_pointer_its_element_coerces_to_in_memory() {
    const SRC: &str = r#"
var y: u32 = 3;
var y8: u32 align(8) = 3;
var arr = [_]u8{ 1, 2 };
var sz = [_:0]u8{ 1, 2 };
var s: []u8 = &arr;
var pp: *u32 = &y;
var opt: ?*u32 = null;
fn wider() void {
    const p: *u64 = &y;
    _ = p;
}
fn signedness() void {
    const p: *i32 = &y;
    _ = p;
}
fn manyOfOne() void {
    const p: [*]const u8 = &y;
    _ = p;
}
fn sliceElem() void {
    const p: []u16 = s;
    _ = p;
}
fn arrayLen() void {
    const p: *const [3]u8 = &arr;
    _ = p;
}
fn alignment() void {
    const p: *align(8) u32 = &y;
    _ = p;
}
fn optional() void {
    const p: ?*u64 = opt;
    _ = p;
}
fn sentinel() void {
    const p: [*:0]const u8 = &arr;
    _ = p;
}
fn doublePtrToOpaque() void {
    const p: *const anyopaque = &pp;
    _ = p;
}
fn mutableInner() void {
    const p: **const u32 = &pp;
    _ = p;
}
fn give() u8 {
    return 1;
}
fn stop() noreturn {
    while (true) {}
}
fn otherReturn() void {
    const p: *const fn () u16 = &give;
    _ = p;
}
fn accepted() void {
    const a: *align(8) u32 = &y8;
    const b: *align(2) u32 = &y;
    const c: *anyopaque = &y;
    const d: ?*anyopaque = opt;
    const e: [*]u8 = &arr;
    const f: *[1]u32 = &y;
    const g: *const [2]u8 = &sz;
    const h: [*:0]const u8 = &sz;
    const i: [*:0]const u8 = "hi";
    const j: []const u8 = &.{ 1, 2 };
    const k: *const ?*u32 = &pp;
    const l: *const *const u32 = &pp;
    const m: *const fn () void = &stop;
    _ = .{ a, b, c, d, e, f, g, h, i, j, k, l, m };
}
pub fn main() void {
    _ = .{ wider(), signedness(), manyOfOne(), sliceElem(), arrayLen(), alignment() };
    _ = .{ optional(), sentinel(), doublePtrToOpaque(), mutableInner(), otherReturn() };
    accepted();
}
"#;
    let errs = compile_errors(SRC);
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let expected = [
        "expected type `*u64`, found `*u32`",
        "expected type `*i32`, found `*u32`",
        "expected type `[*]const u8`, found `*u32`",
        "expected type `[]u16`, found `[]u8`",
        "expected type `*const [3]u8`, found `*[2]u8`",
        "expected type `*align(8) u32`, found `*u32`",
        "expected type `?*u64`, found `?*u32`",
        "expected type `[*:0]const u8`, found `*[2]u8`",
        "expected type `*const anyopaque`, found `**u32`",
        "expected type `**const u32`, found `**u32`",
        "expected type `*const fn () u16`, found `*const fn () u8`",
    ];
    assert_eq!(msgs, expected, "{}", format_errors(SRC, &errs));
}

/// `@addWithOverflow` and its kin compute on every bit of an integer
/// wider than 64 bits and on every lane of a vector, and the saturating
/// operators saturate such integers.
#[test]
fn overflow_builtins_cover_wide_integers_and_vectors() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var a: u128 = (1 << 100) + 5;
    var b: u128 = 1 << 100;
    var m: u128 = ~@as(u128, 0);
    var s: i128 = -(1 << 120);
    var w: u100 = 1 << 99;
    var smax: i128 = (1 << 126) + ((1 << 126) - 1);
    var va: @Vector(4, u8) = .{ 250, 1, 128, 0 };
    var vb: @Vector(4, u8) = .{ 10, 2, 128, 0 };
    _ = .{ &a, &b, &m, &s, &w, &smax, &va, &vb };
    var bad: u16 = 0;
    const r1 = @addWithOverflow(a, b);
    if (r1[0] != (1 << 101) + 5 or r1[1] != 0) bad |= 1;
    const r2 = @addWithOverflow(m, 1);
    if (r2[0] != 0 or r2[1] != 1) bad |= 2;
    if (@subWithOverflow(b, a)[1] != 1) bad |= 4;
    const r4 = @mulWithOverflow(a, 4);
    if (r4[0] != (1 << 102) + 20 or r4[1] != 0) bad |= 8;
    if (@mulWithOverflow(b, b)[1] != 1) bad |= 16;
    if (@addWithOverflow(s, s)[0] != -(1 << 121)) bad |= 32;
    if (@shlWithOverflow(b, 30)[1] != 1) bad |= 64;
    if (m +| 1 != m or b -| a != 0 or smax +| 1 != smax) bad |= 128;
    if (-smax -| 2 != -smax - 1 or m *| 2 != m) bad |= 256;
    if (w *| 2 != ~@as(u100, 0) or w <<| 1 != ~@as(u100, 0)) bad |= 512;
    const rv = @addWithOverflow(va, vb);
    const sum: @Vector(4, u8) = .{ 4, 3, 0, 0 };
    const ov: @Vector(4, u1) = .{ 1, 0, 1, 0 };
    if (!@reduce(.And, rv[0] == sum) or !@reduce(.And, rv[1] == ov)) bad |= 1024;
    return @intCast(@popCount(bad));
}
"#,
        0,
    );
}

/// `@mod` of integers takes the sign of the divisor at run time as at
/// comptime; that of floats adds the divisor to a negative remainder and
/// takes the remainder of the sum.
#[test]
fn mod_follows_the_sign_of_a_negative_divisor() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var a: [4]i32 = .{ 5, -5, -6, 7 };
    var b: [4]i32 = .{ -3, -3, -3, 3 };
    var w: [2]i128 = .{ 5, -5 };
    var v: @Vector(2, i16) = .{ 5, -5 };
    var f: [2]f64 = .{ 5, -5 };
    _ = .{ &a, &b, &w, &v, &f };
    const want = [4]i32{ -1, -2, 0, 1 };
    var bad: u8 = 0;
    for (a, b, want) |x, y, z| {
        if (@mod(x, y) != z) bad |= 1;
    }
    if (@mod(w[0], -3) != -1 or @mod(w[1], -3) != -2) bad |= 2;
    const m = @mod(v, @as(@Vector(2, i16), @splat(-3)));
    if (m[0] != -1 or m[1] != -2) bad |= 4;
    if (@mod(f[0], -3) != 2 or @mod(f[1], -3) != -2) bad |= 8;
    if (@mod(@as(f32, 5), -3) != 2 or @mod(@as(i64, 5), -3) != -1) bad |= 16;
    return bad;
}
"#,
        0,
    );
}

/// Every integer operator, builtin, and conversion on integers of 65, 100,
/// 127, 128, 129, and 256 bits, signed and unsigned, as scalars and as the
/// lanes of a vector, gives its comptime result at run time; so do @reduce,
/// @select, @shuffle, and @splat.
#[test]
fn integer_operations_wider_than_64_bits_in_scalars_and_vector_lanes() {
    run_zig_both(
        r#"
const std = @import("std");
const zig_llvm = false;

fn add(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a + b; }
fn sub(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a - b; }
fn mul(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a * b; }
fn addw(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a +% b; }
fn subw(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return b -% a; }
fn mulw(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a *% a *% b; }
fn adds(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a +| a +| a +| a +| a +| a +| b; }
fn subs(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return b -| a; }
fn muls(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a *| a *| b; }
fn band(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a & b; }
fn bor(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a | b; }
fn bxor(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return a ^ b; }
fn eq(a: anytype, b: @TypeOf(a)) @TypeOf(a == b) { return a == b; }
fn ne(a: anytype, b: @TypeOf(a)) @TypeOf(a == b) { return a != b; }
fn lt(a: anytype, b: @TypeOf(a)) @TypeOf(a == b) { return a < b; }
fn le(a: anytype, b: @TypeOf(a)) @TypeOf(a == b) { return a <= b; }
fn gt(a: anytype, b: @TypeOf(a)) @TypeOf(a == b) { return a > b; }
fn ge(a: anytype, b: @TypeOf(a)) @TypeOf(a == b) { return a >= b; }
fn min(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @min(a, b); }
fn max(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @max(a, b); }
fn divt(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @divTrunc(a, b); }
fn divf(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @divFloor(a, b); }
fn divx(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @divExact(a * b, b); }
fn rem(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @rem(a, b); }
fn mod(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @mod(a, b); }
fn addo0(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @addWithOverflow(a *% a, b)[0]; }
fn addo1(a: anytype, b: @TypeOf(a)) @TypeOf(@addWithOverflow(a, b)[1]) { return @addWithOverflow(a *% a, b)[1]; }
fn subo0(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @subWithOverflow(b, a)[0]; }
fn subo1(a: anytype, b: @TypeOf(a)) @TypeOf(@addWithOverflow(a, b)[1]) { return @subWithOverflow(b, a)[1]; }
fn mulo0(a: anytype, b: @TypeOf(a)) @TypeOf(a) { return @mulWithOverflow(a, a)[0] *% b; }
fn mulo1(a: anytype, b: @TypeOf(a)) @TypeOf(@addWithOverflow(a, b)[1]) { return @mulWithOverflow(a, a)[1]; }
const binary = .{ add, sub, mul, addw, subw, mulw, adds, subs, muls, band, bor, bxor, eq, ne, lt, le, gt, ge, min, max, divt, divf, divx, rem, mod, addo0, addo1, subo0, subo1, mulo0, mulo1 };

fn shl(a: anytype, n: anytype) @TypeOf(a) { return a << n; }
fn shr(a: anytype, n: anytype) @TypeOf(a) { return a >> n; }
fn shls(a: anytype, n: anytype) @TypeOf(a) { return a <<| n; }
fn shlx(a: anytype, n: anytype) @TypeOf(a) { return @shlExact(a >> n, n); }
fn shrx(a: anytype, n: anytype) @TypeOf(a) { return @shrExact(a >> n << n, n); }
fn shlo0(a: anytype, n: anytype) @TypeOf(a) { return @shlWithOverflow(a, n)[0]; }
fn shlo1(a: anytype, n: anytype) @TypeOf(@shlWithOverflow(a, n)[1]) { return @shlWithOverflow(a, n)[1]; }
const shifts = .{ shl, shr, shls, shlx, shrx, shlo0, shlo1 };

fn Lanes(comptime V: type, comptime T: type) type {
    return switch (@typeInfo(V)) {
        .vector => |v| @Vector(v.len, T),
        else => T,
    };
}
fn Elem(comptime V: type) type {
    return switch (@typeInfo(V)) {
        .vector => |v| v.child,
        else => V,
    };
}
fn Other(comptime V: type) type {
    const t = @typeInfo(Elem(V)).int;
    return Lanes(V, @Int(if (t.signedness == .signed) .unsigned else .signed, t.bits));
}
fn Sized(comptime V: type, comptime n: u16) type {
    return Lanes(V, @Int(@typeInfo(Elem(V)).int.signedness, n));
}
fn top(a: anytype, comptime k: u16) @TypeOf(a) {
    const N = Lanes(@TypeOf(a), std.math.Log2Int(Elem(@TypeOf(a))));
    const n: N = switch (@typeInfo(N)) {
        .vector => @splat(@bitSizeOf(Elem(@TypeOf(a))) - k),
        else => @bitSizeOf(Elem(@TypeOf(a))) - k,
    };
    return a >> n;
}
fn negw(a: anytype) @TypeOf(a) { return -%a; }
fn bnot(a: anytype) @TypeOf(a) { return ~a; }
fn abs(a: anytype) @TypeOf(@abs(a)) { return @abs(a); }
fn clz(a: anytype) @TypeOf(@clz(a)) { return @clz(a); }
fn ctz(a: anytype) @TypeOf(@ctz(a)) { return @ctz(a); }
fn pop(a: anytype) @TypeOf(@popCount(a)) { return @popCount(a); }
fn rev(a: anytype) @TypeOf(a) { return @bitReverse(a); }
fn trunc(a: anytype) Sized(@TypeOf(a), 37) { return @truncate(a); }
fn widen(a: anytype) Sized(@TypeOf(a), @bitSizeOf(Elem(@TypeOf(a))) + 44) { return a; }
fn narrow(a: anytype) Lanes(@TypeOf(a), i50) { return @intCast(top(a, 45)); }
fn bits(a: anytype) Other(@TypeOf(a)) { return @bitCast(a); }
fn tofloat(a: anytype) Lanes(@TypeOf(a), f64) { return @floatFromInt(top(a, 50)); }
fn fromfloat(a: anytype) @TypeOf(a) {
    const f: Lanes(@TypeOf(a), f64) = @floatFromInt(top(a, 50));
    return @intFromFloat(f);
}
fn fromint(a: anytype) @TypeOf(a) { return @intFromBool(a == a); }
const unary = .{ negw, bnot, abs, clz, ctz, pop, rev, trunc, widen, narrow, bits, tofloat, fromfloat, fromint };

fn neg(a: anytype) @TypeOf(a) { return -a; }
fn swap(a: anytype) @TypeOf(a) { return @byteSwap(a); }

fn stored(a: anytype) @TypeOf(a) {
    var m = a;
    _ = &m;
    return @as(*volatile @TypeOf(a), &m).*;
}
fn same(a: anytype, b: @TypeOf(a)) bool {
    return switch (@typeInfo(@TypeOf(a))) {
        .vector => @reduce(.And, a == b),
        else => a == b,
    };
}

fn checkPair(comptime T: type, comptime x: [2]T, comptime y: [2]T, comptime n: [2]std.math.Log2Int(T)) u32 {
    const V = @Vector(2, T);
    var bad: u32 = 0;
    var vx: V = x;
    var vy: V = y;
    var vn: @Vector(2, std.math.Log2Int(T)) = n;
    _ = .{ &vx, &vy, &vn };
    inline for (binary) |f| {
        const r = f(vx, vy);
        inline for (0..2) |i| {
            const c = comptime f(x[i], y[i]);
            var sx = x[i];
            var sy = y[i];
            _ = .{ &sx, &sy };
            if (f(sx, sy) != c) bad += 1;
            if (stored(f(sx, sy)) != c) bad += 1;
            if (r[i] != c) bad += 1;
            if (f(vx, vy)[i] != c) bad += 1;
        }
    }
    inline for (shifts) |f| {
        const vector = !(zig_llvm and f == shls and @typeInfo(T).int.signedness == .signed);
        const r = if (vector) f(vx, vn) else x;
        inline for (0..2) |i| {
            const c = comptime f(x[i], n[i]);
            var sx = x[i];
            var sn = n[i];
            _ = .{ &sx, &sn };
            if (f(sx, sn) != c) bad += 1;
            if (stored(f(sx, sn)) != c) bad += 1;
            if (vector and r[i] != c) bad += 1;
            if (vector and f(vx, vn)[i] != c) bad += 1;
        }
    }
    const extra = if (@typeInfo(T).int.signedness == .signed) .{neg} else .{};
    const swaps = if (@bitSizeOf(T) % 8 == 0) .{swap} else .{};
    inline for (unary ++ extra ++ swaps) |f| {
        if (!(zig_llvm and (f == tofloat or f == fromfloat) and @bitSizeOf(T) > 128)) {
            const r = f(vx);
            inline for (0..2) |i| {
                const c = comptime f(x[i]);
                var sx = x[i];
                _ = &sx;
                if (f(sx) != c) bad += 1;
                if (stored(f(sx)) != c) bad += 1;
                if (r[i] != c) bad += 1;
                if (f(vx)[i] != c) bad += 1;
            }
        }
    }
    inline for (.{ .Add, .Mul, .And, .Or, .Xor, .Min, .Max }) |op| {
        const c = comptime @reduce(op, @as(V, x));
        if (@reduce(op, vx) != c) bad += 1;
        if (stored(@reduce(op, vx)) != c) bad += 1;
    }
    var p: @Vector(2, bool) = .{ true, false };
    _ = &p;
    if (!same(@select(T, p, vx, vy), V{ x[0], y[1] })) bad += 1;
    if (!same(@shuffle(T, vx, vy, [2]i32{ 1, -1 }), V{ x[1], y[0] })) bad += 1;
    var s = x[1];
    _ = &s;
    if (!same(@as(V, @splat(s)), V{ x[1], x[1] })) bad += 1;
    if (!same(V{ s, x[0] }, V{ x[1], x[0] })) bad += 1;
    return bad;
}

fn check(comptime T: type) u32 {
    const w = @bitSizeOf(T);
    const big: T = std.math.maxInt(T) >> 5 | 5;
    const small: T = 12345;
    const n = [2]std.math.Log2Int(T){ 3, w - 7 };
    if (@typeInfo(T).int.signedness == .signed) {
        return checkPair(T, .{ big, -big }, .{ 7, -3 }, n) + checkPair(T, .{ -small, small }, .{ -3, 9 }, n);
    }
    return checkPair(T, .{ big, small }, .{ 7, 3 }, n);
}

pub fn main() u8 {
    var bad: u32 = 0;
    inline for (.{ u65, i65, u100, i100, u127, i127, u128, i128, u129, i129, u256, i256 }) |T| {
        const b = check(T);
        if (b != 0) std.debug.print("{s}: {d}\n", .{ @typeName(T), b });
        bad += b;
    }
    return @intCast(@min(bad, 255));
}
"#,
        0,
    );
}

/// The safe modes check each lane of a vector operation, a lane wider than
/// 64 bits included: overflow, division by zero, an inexact division, a
/// shift amount past the width, bits lost by @shlExact, and @intCast.
#[test]
fn safe_modes_check_each_vector_lane() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn f(w: u100, z: u100, s: u7, m: i100, n: u32, nz: u32) u8 {{\n    _ = .{{ w, z, s, m, n, nz }};\n{body}\n}}\npub fn main() u8 {{\n    return f(~@as(u100, 0), 0, 100, -(1 << 99), ~@as(u32, 0), 0);\n}}\n"
        )
    };
    let cases = [
        (
            "    const v: @Vector(2, u100) = .{ 1, w };\n    return @truncate((v + v)[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, z };\n    return @truncate((v - @as(@Vector(2, u100), @splat(1)))[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, w };\n    return @truncate((v * v)[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, i100) = .{ 1, m };\n    return @truncate(@as(u100, @bitCast((-v)[0])));",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, 2 };\n    return @truncate(@divTrunc(v, @Vector(2, u100){ 1, z })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, 2 };\n    return @truncate(@rem(v, @Vector(2, u100){ 1, z })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, s };\n    return @truncate(@divExact(v, @Vector(2, u100){ 1, 3 })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, 1 };\n    return @truncate((v << @Vector(2, u7){ 0, s })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, 1 };\n    return @truncate((v >> @Vector(2, u7){ 0, s })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, w };\n    return @truncate(@shlExact(v, @Vector(2, u7){ 0, 1 })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, w };\n    return @as(@Vector(2, u8), @intCast(v))[0];",
            aborted,
        ),
        (
            "    const v: @Vector(2, u32) = .{ 1, n };\n    return @truncate((v + v)[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u32) = .{ 1, 2 };\n    return @truncate(@divTrunc(v, @Vector(2, u32){ 1, nz })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u32) = .{ 1, n - 1 };\n    return @truncate(@divExact(v, @Vector(2, u32){ 1, 3 })[0]);",
            aborted,
        ),
        (
            "    const v: @Vector(2, u7) = .{ 1, 1 };\n    return (v << @Vector(2, u3){ 0, @truncate(s - 93) })[0];",
            aborted,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, w >> 1 };\n    return @truncate((v + v)[0] + @as(u100, @intCast((v + v)[1] >> 99)));",
            3,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 21, @as(u100, s) - 98 };\n    return @truncate(@divExact(v, @Vector(2, u100){ 7, 2 })[0] + @divTrunc(v, @Vector(2, u100){ 1, 2 })[1]);",
            4,
        ),
        (
            "    const v: @Vector(2, u100) = .{ 1, 1 };\n    return @truncate((v << @Vector(2, u7){ 2, s - 1 })[0]);",
            4,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// `@enumFromInt` and a `switch` with an `else` on an exhaustive enum check
/// that the value is one of the enum's fields at the full width of the
/// operand and of the tag type.
#[test]
fn an_enum_value_is_checked_at_the_tag_type_width() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let prelude = "const E = enum(u100) { a = 0, b = 1 << 90 };\nconst F = enum(u200) { a = 0, b = 1 << 150 };\nconst S = enum(u8) { a = 0, b = 1 };\n";
    let cases = [
        (
            "var x: u100 = 1 << 64; _ = &x; const e: E = @enumFromInt(x); return @intFromBool(e == .a);",
            aborted,
        ),
        (
            "var x: u200 = 1 << 128; _ = &x; const e: F = @enumFromInt(x); return @intFromBool(e == .a);",
            aborted,
        ),
        (
            "var x: u200 = (1 << 150) | (1 << 64); _ = &x; const e: F = @enumFromInt(x); return @intFromBool(e == .b);",
            aborted,
        ),
        (
            "var x: u100 = 7; _ = &x; const e: S = @enumFromInt(x); return @intFromEnum(e);",
            aborted,
        ),
        (
            "var x: u8 = 3; _ = &x; const e: E = @enumFromInt(x); return @intFromBool(e == .a);",
            aborted,
        ),
        (
            "var x: u100 = 1 << 90; _ = &x; const e: E = @enumFromInt(x); return @intFromBool(e == .b);",
            1,
        ),
        (
            "var x: u200 = 1 << 150; _ = &x; const e: F = @enumFromInt(x); return @intFromBool(e == .b);",
            1,
        ),
        (
            "var x: u8 = 0; _ = &x; const e: E = @enumFromInt(x); return @intFromBool(e == .a);",
            1,
        ),
        (
            "var x: u100 = 1; _ = &x; const e: S = @enumFromInt(x); return @intFromEnum(e);",
            1,
        ),
        (
            "var x: u100 = 1 << 64; _ = &x; const p: *E = @ptrCast(&x); return switch (p.*) { .a => 1, else => 2 };",
            aborted,
        ),
        (
            "var x: u200 = 1 << 128; _ = &x; const p: *F = @ptrCast(&x); return switch (p.*) { .a => 1, else => 2 };",
            aborted,
        ),
        (
            "var x: u100 = 1 << 90; _ = &x; const p: *E = @ptrCast(&x); return switch (p.*) { .a => 1, else => 2 };",
            2,
        ),
    ];
    for (body, want) in cases {
        let src = format!("{prelude}pub fn main() u8 {{\n    {body}\n}}\n");
        assert_eq!(vm_status_in(&src, BuildMode::Debug), want, "{body}");
    }
}

/// The low word alone cannot identify a tag wider than a register.
#[test]
fn tag_name_checks_the_full_enum_value() {
    for (ty, raw) in [
        ("u8", "3"),
        ("i64", "-1"),
        ("u65", "1 << 64"),
        ("u257", "1 << 256"),
    ] {
        let src = format!(
            r#"
const std = @import("std");
fn onPanic(msg: []const u8, _: ?usize) noreturn {{
    std.process.exit(if (std.mem.eql(u8, msg, "invalid enum value")) 42 else 1);
}}
pub const panic = std.debug.FullPanic(onPanic);
const E = enum({ty}) {{ a = 0, b = 9 }};
var raw: {ty} = {raw};
pub fn main() u8 {{
    const p: *E = @ptrCast(&raw);
    return @intCast(@tagName(p.*).len);
}}
"#
        );
        run_zig_both(&src, 42);
    }
}

/// The safety check of a union field compares the tags at their full width
/// and passes the active and the accessed tags to the panic handler by
/// value when the tag is wider than 64 bits, as for a narrower one.
#[test]
fn an_inactive_union_field_reports_a_wide_tag() {
    for which in 1..6 {
        let src = format!(
            r#"
const std = @import("std");
fn onPanic(msg: []const u8, _: ?usize) noreturn {{
    const want = "access of union field 'b' while field 'a' is active";
    std.process.exit(if (std.mem.eql(u8, msg, want)) 42 else 1);
}}
pub const panic = std.debug.FullPanic(onPanic);
const U = union(enum(u257)) {{ a: u8 = ~@as(u257, 0), b: u16 = 3 }};
const D = union(enum(i100)) {{ a: u8 = -5, b: u16 = -4 }};
const N = union(enum(u8)) {{ a: u8 = 200, b: u16 = 3 }};
const H = union(enum(u100)) {{ a: u32 = 0, b: u32 = 1 << 90 }};
const G = union(enum(u200)) {{ a: u32 = 0, b: u32 = 1 << 150 }};
pub fn main() u8 {{
    var u: U = .{{ .a = 7 }};
    var d: D = .{{ .a = 7 }};
    var n: N = .{{ .a = 7 }};
    var h: H = .{{ .a = 7 }};
    var g: G = .{{ .a = 7 }};
    var which: u8 = {which};
    _ = .{{ &u, &d, &n, &h, &g, &which }};
    const ph = &h;
    const pg = &g;
    switch (which) {{
        1 => return @truncate(u.b),
        2 => return @truncate(d.b),
        3 => return @truncate(n.b),
        4 => ph.b += 1,
        else => pg.b += 1,
    }}
    return 0;
}}
"#
        );
        run_zig_both(&src, 42);
    }
}

/// Each operand of an operation is read when it is evaluated: a later
/// operand that writes an earlier one's variable does not change the value
/// the operation takes. Indexing and slicing read the element after the
/// index, as Zig does.
#[test]
fn an_operand_is_read_when_it_is_evaluated() {
    run_zig_both(
        r#"
const V = @Vector(2, u32);
const VF = @Vector(2, f32);
const P = packed struct { a: u16, b: u16 };
const S = struct { a: u128, b: u128 };
fn bump(p: *u128) u128 {
    p.* = 100;
    return 1;
}
fn bumpv(p: *V) V {
    p.* = .{ 100, 100 };
    return .{ 1, 2 };
}
fn bumpvf(p: *VF) VF {
    p.* = .{ 100, 100 };
    return .{ 1, 2 };
}
fn bumpo(p: *?u128) ?u128 {
    p.* = 100;
    return 5;
}
fn bumpp(p: *P) P {
    p.* = .{ .a = 100, .b = 100 };
    return .{ .a = 5, .b = 6 };
}
fn bumpe(p: *anyerror!u128) u128 {
    p.* = 100;
    return 7;
}
fn bumpa(p: *[2]u64) usize {
    p.* = .{ 100, 100 };
    return 1;
}
fn bumpa2(p: *[2]u64) [2]u64 {
    p.* = .{ 100, 100 };
    return .{ 1, 2 };
}
fn bumpb(p: *V) @Vector(2, bool) {
    p.* = .{ 100, 100 };
    return .{ true, false };
}
fn add2(a: u128, b: u128) u128 {
    return a + b;
}
fn addv(a: V, b: V) V {
    return a + b;
}
fn eqv(a: V, b: V) bool {
    return @reduce(.And, a == b);
}
pub fn main() u8 {
    var bad: u8 = 0;
    { var x: u128 = 5; if (x + bump(&x) != 6) bad += 1; }
    { var x: u128 = 5; if (!(x < bump(&x) + 9)) bad += 1; }
    { var x: u128 = 5; if (x *| bump(&x) != 5) bad += 1; }
    { var v: V = .{ 5, 6 }; if (!eqv(v + bumpv(&v), .{ 6, 8 })) bad += 1; }
    { var v: V = .{ 1, 2 }; if (!@reduce(.And, v == bumpv(&v))) bad += 1; }
    { var o: ?u128 = 5; if (o != bumpo(&o)) bad += 1; }
    { var p: P = .{ .a = 5, .b = 6 }; if (p != bumpp(&p)) bad += 1; }
    { var o: ?u128 = null; if ((o orelse bump2(&o)) != 7) bad += 1; }
    { var e: anyerror!u128 = error.X; if ((e catch bumpe(&e)) != 7) bad += 1; }
    { var v: V = .{ 5, 6 }; var p: @Vector(2, bool) = .{ true, true }; _ = &p; if (!eqv(@select(u32, p, v, bumpv(&v)), .{ 5, 6 })) bad += 1; }
    { var v: V = .{ 5, 6 }; if (!eqv(@select(u32, bumpb(&v), v, V{ 9, 9 }), .{ 100, 9 })) bad += 1; }
    { var a: VF = .{ 5, 6 }; if (@reduce(.Add, @mulAdd(VF, a, VF{ 2, 2 }, bumpvf(&a))) != 25) bad += 1; }
    { var v: V = .{ 5, 6 }; if (!eqv(@shuffle(u32, v, bumpv(&v), [2]i32{ 0, -1 }), .{ 5, 1 })) bad += 1; }
    { var x: u128 = 5; if (@addWithOverflow(x, bump(&x))[0] != 6) bad += 1; }
    { var v: V = .{ 5, 6 }; if (!eqv(@addWithOverflow(v, bumpv(&v))[0], .{ 6, 8 })) bad += 1; }
    { var x: u128 = 50; if (@divTrunc(x, bump(&x)) != 50) bad += 1; }
    { var x: u128 = 5; if (@min(x, bump(&x) + 9) != 5) bad += 1; }
    { var v: V = .{ 5, 6 }; if (!eqv(@max(v, bumpv(&v)), .{ 5, 6 })) bad += 1; }
    { var a: [2]u64 = .{ 5, 6 }; if (a[bumpa(&a)] != 100) bad += 1; }
    { var a: [2]u64 = .{ 5, 6 }; if (a[0..bumpa(&a)][0] != 100) bad += 1; }
    { var a: [2]u64 = .{ 5, 6 }; const c = a ++ bumpa2(&a); if (c[0] != 5 or c[2] != 1) bad += 1; }
    { var x: u128 = 5; const t = .{ x, bump(&x) }; if (t[0] != 5) bad += 1; }
    { var x: u128 = 5; const t = [2]u128{ x, bump(&x) }; if (t[0] != 5) bad += 1; }
    { var x: u128 = 5; const t = S{ .a = x, .b = bump(&x) }; if (t.a != 5) bad += 1; }
    { var x: u128 = 5; if (add2(x, bump(&x)) != 6) bad += 1; }
    { var v: V = .{ 5, 6 }; if (!eqv(addv(v, bumpv(&v)), .{ 6, 8 })) bad += 1; }
    { var x: u128 = 5; x += bump(&x); if (x != 6) bad += 1; }
    { var v: V = .{ 5, 6 }; v += bumpv(&v); if (!eqv(v, .{ 6, 8 })) bad += 1; }
    { var x: u128 = 5; x <<= @intCast(bump(&x)); if (x != 10) bad += 1; }
    { var y: P = .{ .a = 5, .b = 6 }; var p: P = .{ .a = 5, .b = 6 }; if (@cmpxchgStrong(P, &y, p, bumpp(&p), .seq_cst, .seq_cst) != null) bad += 1; }
    return bad;
}
fn bump2(p: *?u128) u128 {
    p.* = 100;
    return 7;
}
"#,
        0,
    );
}

/// Binary128 comparisons require the bundled compiler runtime.
#[cfg(feature = "linker")]
#[test]
fn a_binary128_operand_is_read_when_it_is_evaluated() {
    run_zig_both(
        r#"
fn bumpf(p: *f128) f128 {
    p.* = 100;
    return 1;
}
pub fn main() u8 {
    var bad: u8 = 0;
    { var f: f128 = 5; if (f + bumpf(&f) != 6) bad += 1; }
    { var f: f128 = 5; if (!(f < bumpf(&f) + 9)) bad += 1; }
    { var f: f128 = 5; if (@mulAdd(f128, f, 2, bumpf(&f)) != 11) bad += 1; }
    { var f: f128 = 5; f += bumpf(&f); if (f != 6) bad += 1; }
    return bad;
}
"#,
        0,
    );
}

/// `@shlExact` and `@shrExact` on an integer wider than 64 bits shift
/// across its limbs, and shifting back restores the operand.
#[test]
fn exact_shifts_of_integers_wider_than_64_bits() {
    run_zig_both(
        r#"
const std = @import("std");
fn check(comptime T: type) u8 {
    const w = @bitSizeOf(T);
    var bad: u8 = 0;
    inline for (.{ 3, -3 }) |x0| {
        if (@typeInfo(T).int.signedness == .signed or x0 >= 0) {
            inline for (.{ 0, 1, 31, 63, 64, 65, w - 3 }) |n| if (n <= w - 3) {
                const x: T = x0;
                const y: T = comptime @shlExact(x, n);
                var rx = x;
                var ry = y;
                var rn: std.math.Log2Int(T) = n;
                _ = .{ &rx, &ry, &rn };
                if (@shlExact(rx, rn) != y) bad += 1;
                if (@shrExact(ry, rn) != x) bad += 1;
            };
        }
    }
    return bad;
}
pub fn main() u8 {
    var bad: u8 = 0;
    inline for (.{ u65, i65, u100, i100, u127, i127, u128, i128, u129, i129, u256, i256 }) |T| {
        bad += check(T);
    }
    return bad;
}
"#,
        0,
    );
}

/// A saturating shift by a run-time amount at or past the operand's width
/// saturates, or stays 0 for a 0 operand, at every width: the amount is not
/// taken modulo the register width. An amount wider than 64 bits counts in
/// full. Each result is checked against the comptime result.
#[test]
fn a_saturating_shift_by_its_width_or_more_saturates() {
    run_zig_both(
        r#"
const std = @import("std");
fn sweep(comptime T: type) u32 {
    const w = @bitSizeOf(T);
    const signed = @typeInfo(T).int.signedness == .signed;
    var bad: u32 = 0;
    inline for (.{ 0, 1, 3, -1, -2, (1 << (w - 2)) - 1 }) |x0| {
        if (signed or x0 >= 0) {
            const x: T = x0;
            var rx = x;
            _ = &rx;
            inline for (.{ w - 1, w, 63, 64, 65, 127, 128, 255 }) |n| {
                var rn: u8 = n;
                _ = &rn;
                const want = comptime (x <<| n);
                if (rx <<| rn != want) bad += 1;
                const v: @Vector(2, T) = .{ rx, 1 };
                const vn: @Vector(2, u8) = .{ rn, rn };
                if (w <= 64 and (v <<| vn)[0] != want) bad += 1;
            }
            var wide: u128 = 1 << 64;
            _ = &wide;
            const sat: T = if (x == 0) 0 else if (x < 0) std.math.minInt(T) else std.math.maxInt(T);
            if (rx <<| wide != sat) bad += 1;
        }
    }
    return bad;
}
pub fn main() u8 {
    var bad: u32 = 0;
    inline for (.{ u7, i7, u8, i8, u16, i16, u32, i32, u33, u63, i63, u64, i64, u65, u100, i100, u128, i128 }) |T| {
        bad += sweep(T);
    }
    return @intCast(@min(bad, 255));
}
"#,
        0,
    );
}

/// A comptime number has no run-time type of its own. A shift needs a
/// fixed-size left operand unless its amount is comptime-known, a
/// saturating shift takes a comptime amount clamped to the bit count and
/// rejects a signed run-time one, as Zig's `zirShl`, and `@min` and `@max`
/// of comptime-known operands fold.
#[test]
fn a_comptime_number_takes_no_run_time_default_type() {
    let lhs = "LHS of shift must be a fixed-width integer type, or RHS must be comptime-known";
    // `at` is the source text the error is located at.
    for (body, at, want) in [
        (
            "const y = @shlExact(1, x);\n    return y;",
            "@shlExact",
            lhs.into(),
        ),
        (
            "const y = @shrExact(1, x);\n    return y;",
            "@shrExact",
            lhs.into(),
        ),
        (
            "x = x <<| i;\n    return x;",
            "i;",
            "shift by signed type `i8`".into(),
        ),
        (
            "x = x <<| -1;\n    return x;",
            "-1",
            "shift by negative amount `-1`".to_string(),
        ),
    ] {
        let src = format!(
            "pub fn main() u8 {{\n    var x: u8 = 3;\n    var i: i8 = -1;\n    _ = .{{ &x, &i }};\n    {body}\n}}\n"
        );
        let errs = compile_errors(&src);
        let found = |e: &ZigError| src[e.span.start as usize..].starts_with(at);
        assert!(
            errs.iter().any(|e| e.message.contains(&want) && found(e)),
            "{body}: {errs:?}"
        );
    }
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: u8 = 3;
    _ = &x;
    const a = x <<| 200;
    const b = x <<| 2;
    const c = x <<| 0;
    const d = x <<| 1000000000000000000000000000000000000000000;
    const e = @divExact(x, 3) + @min(x, 300) + @max(5, 6);
    const f: u8 = @intFromFloat(@max(5.5, 6.0));
    const g = @min(x, 5) + @max(@as(u8, 4), 9) + @min(300, x);
    const v: @Vector(2, u8) = .{ x, 1 };
    const r = v <<| @as(@Vector(2, u8), .{ 1, 200 });
    return a +% b +% c +% d +% e +% f +% g +% r[0] +% r[1];
}
"#,
        49,
    );
}

/// The bit-count, byte-order, overflow, and float math builtins take an
/// operand of a fixed-size integer or float type, or a vector of one, as
/// Zig's `checkIntOrVector`, `zirOverflowArithmetic`, `unaryMath`, and
/// `zirRoundCast` have it; a comptime number has no such type.
#[test]
fn operation_builtins_take_operands_of_fixed_size_types() {
    let int_or_vector = |t: &str| format!("expected integer or vector, found `{t}`");
    let overflow =
        |t: &str| format!("expected vector of integers or integer tag type, found `{t}`");
    let float = |t: &str| format!("expected vector of floats or float type, found `{t}`");
    // `at` is the source text the error is located at.
    for (body, at, want) in [
        ("_ = @clz(5);", "5", int_or_vector("comptime_int")),
        ("_ = @ctz(5);", "5", int_or_vector("comptime_int")),
        ("_ = @popCount(5);", "5", int_or_vector("comptime_int")),
        ("_ = @byteSwap(5);", "5", int_or_vector("comptime_int")),
        ("_ = @bitReverse(5);", "5", int_or_vector("comptime_int")),
        ("_ = @clz(f);", "f", int_or_vector("f32")),
        (
            "_ = @popCount(@as(@Vector(2, f32), @splat(1.0)));",
            "@as",
            "expected vector of integers; found vector of `f32`".into(),
        ),
        (
            "_ = @addWithOverflow(5, 6);",
            "@add",
            overflow("comptime_int"),
        ),
        (
            "_ = @subWithOverflow(5, 6);",
            "@sub",
            overflow("comptime_int"),
        ),
        (
            "_ = @mulWithOverflow(5, 6);",
            "@mul",
            overflow("comptime_int"),
        ),
        (
            "_ = @shlWithOverflow(5, 1);",
            "@shl",
            overflow("comptime_int"),
        ),
        ("_ = @addWithOverflow(f, f);", "@add", overflow("f32")),
        ("_ = @sqrt(2);", "2", float("comptime_int")),
        ("_ = @floor(2);", "2", float("comptime_int")),
        ("_ = @sin(2);", "2", float("comptime_int")),
        ("_ = @sqrt(u);", "u", float("u8")),
        ("const x: u8 = @sqrt(f);\n    _ = x;", "f", float("u8")),
        (
            "const x: u8 = @floor(2);\n    _ = x;",
            "2",
            "expected float or vector type, found `comptime_int`".into(),
        ),
        (
            "const x: f32 = @floor(u);\n    _ = x;",
            "u",
            "expected float or vector type, found `u8`".into(),
        ),
        (
            "comptime {\n        _ = @clz(5);\n    }",
            "5",
            int_or_vector("comptime_int"),
        ),
        (
            "comptime {\n        _ = @byteSwap(5);\n    }",
            "5",
            int_or_vector("comptime_int"),
        ),
        (
            "comptime {\n        _ = @addWithOverflow(5, 6);\n    }",
            "@add",
            overflow("comptime_int"),
        ),
        (
            "comptime {\n        _ = @sqrt(2);\n    }",
            "2",
            float("comptime_int"),
        ),
    ] {
        let src = format!(
            "pub fn main() u8 {{\n    var f: f32 = 2.0;\n    var u: u8 = 3;\n    _ = .{{ &f, &u }};\n    {body}\n    return 0;\n}}\n"
        );
        let errs = compile_errors(&src);
        let found = |e: &ZigError| src[e.span.start as usize..].starts_with(at);
        assert!(
            errs.iter().any(|e| e.message.contains(&want) && found(e)),
            "{body}: {errs:?}"
        );
    }
    run_zig_both(
        r#"
pub fn main() u8 {
    var u: u8 = 1;
    _ = &u;
    const y: f32 = @sqrt(16);
    const z: f64 = @floor(2.5);
    const c = @clz(u) + @popCount(@as(u8, 7)) + @ctz(@as(u16, 8));
    const o = @addWithOverflow(u, 255);
    const s = @shlWithOverflow(u, 7);
    const r: u8 = @floor(2.5);
    const t = comptime @sqrt(9.0) + @floor(@as(f32, 1.5));
    return @as(u8, @intFromFloat(y)) + @as(u8, @intFromFloat(z)) + c + o[0] + o[1] + s[0] + r + @as(u8, @intFromFloat(t));
}
"#,
        154,
    );
    // A rounding builtin gives its operand the float result type.
    run_zig_both(
        r#"
pub fn main() u8 {
    var i: u8 = 3;
    _ = &i;
    const w: f32 = @floor(@floatFromInt(i));
    const v: @Vector(2, f32) = @floor(.{ 1.5, 2.5 });
    const c: f32 = @floor(if (i > 2) 1.5 else 2.5);
    return @as(u8, @intFromFloat(w + v[0] + v[1] + c));
}
"#,
        7,
    );
}

#[test]
fn exported_and_extern_variables_use_the_symbol_abi() {
    for (ty, why) in [
        ("struct { a: u8 }", "struct with automatic layout"),
        ("[]const u8", "slices have no guaranteed"),
        ("[2][]const u8", "slices have no guaranteed"),
        ("@Vector(4, u8)", "vectors have no guaranteed"),
        ("void", "zero bit type"),
        ("noreturn", "only allowed as a return type"),
    ] {
        for (decl, msg) in [
            (
                format!("export var g: {ty} = undefined;"),
                "unable to export type",
            ),
            (
                format!("extern var g: {ty};"),
                "extern variable cannot have type",
            ),
        ] {
            let src = format!("{decl} pub fn main() void {{ _ = &g; }}");
            let errs = compile_errors(&src);
            assert!(errs[0].message.starts_with(msg), "{src}: {errs:?}");
            assert!(
                errs[0].notes.iter().any(|n| n.message.contains(why)),
                "{src}: {errs:?}"
            );
        }
    }
    run_zig_both(
        "export var a: [2]u8 = .{ 4, 6 }; pub fn main() u8 { return a[1]; }",
        6,
    );
}

/// A container-level variable needs an initializer, which gives a `var`
/// its type unless one is stated, and the type must not be comptime-only,
/// as Zig's `validateVarType` has it. An `extern` variable states its type
/// and has no initializer, and an exported one has a type it can export.
#[test]
fn a_global_needs_an_initializer_and_a_run_time_type() {
    let comptime_only = |t: &str| format!("variable of type `{t}` must be const or comptime");
    for (decl, want) in [
        ("var g = 5;", comptime_only("comptime_int")),
        ("var g = 1.5;", comptime_only("comptime_float")),
        ("var g = .foo;", comptime_only("@EnumLiteral()")),
        ("var g = u8;", comptime_only("type")),
        ("var g: comptime_int = 5;", comptime_only("comptime_int")),
        ("pub var g = 5;", comptime_only("comptime_int")),
        ("export var g = 5;", comptime_only("comptime_int")),
        ("threadlocal var g = 5;", comptime_only("comptime_int")),
        ("var g: u32;", "variables must be initialized".into()),
        ("var g;", "variables must be initialized".into()),
        ("extern var g;", "unable to infer variable type".into()),
        (
            "extern var g: u32 = 5;",
            "extern variables have no initializers".into(),
        ),
        (
            "export const g = 5;",
            "unable to export type `comptime_int`".into(),
        ),
    ] {
        let src = format!("{decl}\npub fn main() u8 {{\n    _ = &g;\n    return 0;\n}}\n");
        let errs = compile_errors(&src);
        assert_eq!(errs.len(), 1, "{decl}: {errs:?}");
        assert!(errs[0].message.contains(&want), "{decl}: {errs:?}");
    }
    run_zig_both(
        r#"
var g: u8 = 5;
var h = @as(u16, 300);
export var e: u32 = 7;
pub fn main() u8 {
    g += 1;
    h += 1;
    return g + @as(u8, @truncate(h)) + @as(u8, @truncate(e));
}
"#,
        58,
    );
}

/// A compound assignment `a op= b` stores `a op b` with `b` coerced to
/// its result type: `Log2Int` of `a`'s type for a shift amount, any
/// integer for a saturating one, `usize` added to a many-item pointer,
/// and `a`'s type otherwise. A shift amount of `a << b` has the same type.
#[test]
fn a_compound_assignment_is_its_operator_with_a_coerced_operand() {
    for (body, want) in [
        ("x = x << n;", "expected type `u5`, found `u32`"),
        ("y <<= 9;", "type `u3` cannot represent integer value `9`"),
        ("y <<= m;", "expected type `u3`, found `u8`"),
        ("y >>= m;", "expected type `u3`, found `u8`"),
        ("x >>= 32;", "type `u5` cannot represent integer value `32`"),
        (
            "v += 1;",
            "expected type `@Vector(2, u32)`, found `comptime_int`",
        ),
        (
            "v <<= 1;",
            "expected type `@Vector(2, u5)`, found `comptime_int`",
        ),
        (
            "v = v << 1;",
            "expected type `@Vector(2, u5)`, found `comptime_int`",
        ),
        (
            "v <<|= 1;",
            "mixed scalar and vector operands: `@Vector(2, u32)` and `comptime_int`",
        ),
        (
            "comptime {\n        var c: u8 = 1;\n        c <<= 9;\n    }",
            "type `u3` cannot represent integer value `9`",
        ),
    ] {
        let src = format!(
            "pub fn main() u8 {{\n    var x: u32 = 1;\n    var y: u8 = 1;\n    var n: u32 = 3;\n    var m: u8 = 3;\n    var v: @Vector(2, u32) = .{{ 1, 2 }};\n    _ = .{{ &x, &y, &n, &m, &v }};\n    {body}\n    return 0;\n}}\n"
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
    }
    run_zig_both(
        r#"
var rt: u32 = 5;
fn ct() u32 {
    comptime var c: u32 = 1;
    c <<= 4;
    c >>= 1;
    c +%= 0xffff_ffff;
    return c;
}
pub fn main() u8 {
    var x: u32 = 1;
    var y: u8 = 0x81;
    var s: i16 = -64;
    var amt: u5 = 3;
    _ = &amt;
    x <<= 4;
    x <<= amt;
    x >>= @intCast(rt);
    y >>= 7;
    y <<|= rt;
    s >>= 3;
    x +%= 0xffff_fffe;
    x *= 3;
    var buf = [_]u8{ 10, 20, 30, 40 };
    var p: [*]u8 = &buf;
    p += 3;
    p -= 1;
    var v: @Vector(2, u32) = .{ 1, 2 };
    v <<= @splat(2);
    v += @splat(1);
    const r = @as(i32, @intCast(x)) + y + s + p[0] + @as(i32, @intCast(v[0] + v[1])) + @as(i32, @intCast(ct()));
    return @intCast(r);
}
"#,
        81,
    );
    let aborted = if cfg!(windows) { 3 } else { 134 };
    for shift in ["x <<= @intCast(rt);", "x = x >> @intCast(rt);"] {
        let src = format!(
            "var rt: u32 = 40;\npub fn main() u8 {{\n    var x: u32 = 1;\n    {shift}\n    return @truncate(x);\n}}\n"
        );
        assert_eq!(vm_status_in(&src, BuildMode::Debug), aborted, "{shift}");
    }
}

/// The safe modes panic on a zero divisor, on a quotient of the minimum
/// by -1, and on an inexact `@divExact`; a remainder by -1 is 0.
#[test]
fn safe_modes_check_integer_division() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn f(a: i64, b: i64, z: i64, w: i128, wz: i128, u: u32) i64 {{\n    _ = .{{ a, b, z, w, wz, u }};\n{body}\n}}\npub fn main() u8 {{\n    return @truncate(@as(u64, @bitCast(f(-0x7fffffffffffffff - 1, -1, 0, -(1 << 126) * 2, 0, 0))));\n}}\n"
        )
    };
    let cases = [
        ("    return @divTrunc(a, b);", aborted),
        ("    return @divFloor(a, z);", aborted),
        ("    return @divExact(7, b - 1);", aborted),
        ("    return @rem(a, z);", aborted),
        ("    return @intCast(u / u);", aborted),
        ("    return @truncate(@divTrunc(w, -1));", aborted),
        ("    return @truncate(@mod(w, wz));", aborted),
        ("    return @truncate(@divExact(w + 1, 2));", aborted),
        (
            "    const v: @Vector(2, i32) = .{ 6, @intCast(z) };\n    return @divTrunc(@as(@Vector(2, i32), @splat(6)), v)[0];",
            aborted,
        ),
        ("    return @rem(a, b) + @mod(a, b) + 5;", 5),
        ("    return @truncate(@rem(w, -1) + 6);", 6),
        ("    return @divExact(a, 4) + 0x2000000000000007;", 7),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
    run_zig_both(
        r#"
pub fn main() u8 {
    var a: i64 = -0x7fffffffffffffff - 1;
    var b: i64 = -1;
    _ = .{ &a, &b };
    return @intCast(@rem(a, b) + @mod(a, b));
}
"#,
        0,
    );
}

/// The safe modes check an index against the length, one past it with a
/// sentinel, and a slice's start against its end and its end against the
/// length.
#[test]
fn safe_modes_check_bounds() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn f(s: []u8, z: [:0]const u8, i: usize, j: usize) u8 {{\n    var a: [4]u8 = .{{ 1, 2, 3, 4 }};\n    var st: [3:0]u8 = .{{ 7, 8, 9 }};\n    _ = .{{ &a, &st, s, z, i, j }};\n{body}\n}}\npub fn main() u8 {{\n    var buf: [5]u8 = .{{ 10, 11, 12, 13, 14 }};\n    return f(&buf, \"hey\", 5, 2);\n}}\n"
        )
    };
    let cases = [
        ("    return a[i];", aborted),
        ("    return s[i];", aborted),
        ("    return s[i - 1];", 14),
        ("    return z[i - 2];", 0),
        ("    return z[i - 1];", aborted),
        ("    return st[i - 2];", 0),
        ("    return s[i..j][0];", aborted),
        ("    return s[j..i + 1][0];", aborted),
        ("    return s[j..i - 1][0];", 12),
        ("    return @intCast(z[0..i :0].len);", aborted),
        ("    return @intCast(a[j..i].len);", aborted),
        (
            "    const p: [*]u8 = s.ptr;\n    return p[i..j][0];",
            aborted,
        ),
        ("    return s[1..6][1];", aborted),
        ("    @setRuntimeSafety(false);\n    return s[1..3][1];", 12),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// The safe modes panic on `.?` of null, on an `@intCast` operand its
/// result type does not hold, and on an `@intFromFloat` operand whose
/// integer part that type does not hold.
#[test]
fn safe_modes_check_null_and_casts() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn f(o: ?u8, p: ?*u8, x: i64, y: u64, w: i128, fl: f64, h: f32) u8 {{\n    _ = .{{ o, p, x, y, w, fl, h }};\n{body}\n}}\npub fn main() u8 {{\n    return f(null, null, -1, 0xffffffffffffffff, -(1 << 100), 255.5, -0.75);\n}}\n"
        )
    };
    let cases = [
        ("    return o.?;", aborted),
        ("    return p.?.*;", aborted),
        ("    var q = o;\n    q.? = 3;\n    return 1;", aborted),
        ("    if (o) |v| return v;\n    return 7;", 7),
        ("    return @intCast(x);", aborted),
        (
            "    const z: i64 = @intCast(y);\n    return @truncate(@as(u64, @bitCast(z)));",
            aborted,
        ),
        (
            "    const z: i8 = @intCast(x);\n    return @bitCast(z);",
            255,
        ),
        (
            "    const z: u64 = @intCast(w);\n    return @truncate(z);",
            aborted,
        ),
        (
            "    const z: i100 = @intCast(w >> 20);\n    return @truncate(@as(u100, @bitCast(z)));",
            0,
        ),
        (
            "    const z: i128 = @intCast(y);\n    return @truncate(@as(u128, @bitCast(z)));",
            255,
        ),
        (
            "    const v: @Vector(2, i64) = .{ 1, x };\n    const u: @Vector(2, u8) = @intCast(v);\n    return u[0];",
            aborted,
        ),
        ("    return @intFromFloat(fl);", 255),
        ("    return @intFromFloat(fl + 0.5);", aborted),
        ("    return @intFromFloat(h);", 0),
        ("    return @intFromFloat(h - 0.25);", aborted),
        (
            "    const z: i64 = @intFromFloat(fl * 1e30);\n    return @truncate(@as(u64, @bitCast(z)));",
            aborted,
        ),
        ("    const z: u8 = @floor(fl + 1);\n    return z;", aborted),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// The safe modes panic on a shift amount of the operand's width or more,
/// which only a width that is not a power of two admits, and on bits that
/// `@shlExact` or `@shrExact` shifts out.
#[test]
fn safe_modes_check_shifts() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn f(a: u7, k: u3, b: u8, m: u3, w: u100, wk: u7) u8 {{\n    _ = .{{ a, k, b, m, w, wk }};\n{body}\n}}\npub fn main() u8 {{\n    return f(3, 7, 0x81, 1, 1, 100);\n}}\n"
        )
    };
    let cases = [
        ("    return a << k;", aborted),
        ("    return a >> k;", aborted),
        ("    return a << (k - 1);", 64),
        ("    return a <<| k;", 127),
        ("    return @shlExact(b, m);", aborted),
        ("    return @shlExact(b >> 1, m);", 128),
        ("    return @shrExact(b, m);", aborted),
        ("    return @shrExact(b - 1, m);", 64),
        ("    return @truncate(w << wk);", aborted),
        ("    return @truncate(w << (wk - 1));", 0),
        (
            "    const v: @Vector(2, u7) = .{ 1, a };\n    const s: @Vector(2, u3) = .{ 0, k };\n    return (v << s)[0];",
            aborted,
        ),
        ("    return @truncate(@shlExact(w, wk));", aborted),
        ("    return @truncate(@shlExact(w << 99, 1));", aborted),
        ("    return @truncate(@shlExact(w, wk - 1) >> 97);", 4),
        ("    return @truncate(@shrExact(w | 2, 1));", aborted),
        ("    return @truncate(@shrExact(w << 99, wk - 2));", 2),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// The safe modes panic on an `@enumFromInt` operand that is not a value
/// of the enum, on `for` operands of unequal lengths, and on `@memcpy`
/// arguments of unequal lengths or that overlap.
#[test]
fn safe_modes_check_enums_for_lengths_and_memcpy() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "const E = enum(u8) {{ a, b, c }};\nconst S = enum(i8) {{ x = -5, y = 7, z = 100 }};\nconst N = enum(u4) {{ p, q, _ }};\nfn f(a: []u8, b: []u8, n: usize, i: u8, j: i32, k: u16) u8 {{\n    _ = .{{ a, b, n, i, j, k }};\n{body}\n}}\npub fn main() u8 {{\n    var x: [4]u8 = .{{ 1, 2, 3, 4 }};\n    var y: [3]u8 = .{{ 5, 6, 7 }};\n    return f(&x, &y, 3, 2, -5, 300);\n}}\n"
        )
    };
    let cases = [
        ("    return @intFromEnum(@as(E, @enumFromInt(i)));", 2),
        (
            "    return @intFromEnum(@as(E, @enumFromInt(i + 1)));",
            aborted,
        ),
        (
            "    return @bitCast(@intFromEnum(@as(S, @enumFromInt(j))));",
            251,
        ),
        (
            "    return @bitCast(@intFromEnum(@as(S, @enumFromInt(j + 1))));",
            aborted,
        ),
        ("    return @intFromEnum(@as(N, @enumFromInt(i + 10)));", 12),
        ("    return @intFromEnum(@as(N, @enumFromInt(k)));", aborted),
        (
            "    var s: u8 = 0;\n    for (a, b) |p, q| s += p + q;\n    return s;",
            aborted,
        ),
        (
            "    var s: u8 = 0;\n    for (a[0..3], b) |p, q| s += p + q;\n    return s;",
            24,
        ),
        (
            "    var s: usize = 0;\n    for (a, 0..n) |_, q| s += q;\n    return @intCast(s);",
            aborted,
        ),
        ("    @memcpy(a, b);\n    return a[0];", aborted),
        ("    @memcpy(a[0..3], b);\n    return a[0];", 5),
        ("    @memcpy(a[1..4], a[0..3]);\n    return a[3];", aborted),
        ("    @memmove(a[1..4], a[0..3]);\n    return a[3];", 3),
        (
            "    var v: [3]void = @splat({});\n    const sv: []void = &v;\n    @memcpy(sv, sv);\n    return 4;",
            4,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// In the safe modes a bare union carries a hidden tag, as Zig's safety
/// tag: initialization and whole-union stores set it, reading or writing
/// another field panics, and the union is larger; the unsafe modes keep the
/// payload alone and do not check.
#[test]
fn a_bare_union_is_checked_in_the_safe_modes() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "const B = union {{ p: u8, q: u16 }};\npub fn main() u8 {{\n    var b: B = .{{ .p = 7 }};\n    _ = &b;\n{body}\n}}\n"
        )
    };
    let cases = [
        ("    return @truncate(b.q);", aborted, 7),
        (
            "    b = .{ .q = 300 };\n    b.q += 1;\n    return @truncate(b.q);",
            45,
            45,
        ),
        ("    b.q = 3;\n    return b.p;", aborted, 3),
        ("    return @sizeOf(B);", 4, 2),
        (
            "    const E = extern union { p: u8, q: u16 };\n    return @sizeOf(E);",
            2,
            2,
        ),
    ];
    for (body, safe, fast) in cases {
        let src = program(body);
        for (mode, want) in [
            (BuildMode::Debug, safe),
            (BuildMode::ReleaseSafe, safe),
            (BuildMode::ReleaseFast, fast),
        ] {
            assert_eq!(vm_status_in(&src, mode), want, "{mode:?}: {body}");
        }
    }
}

/// The safe modes panic on reading or writing a field of a tagged union
/// while another is active; a switch capture and a whole-union store are
/// not field accesses.
#[test]
fn safe_modes_check_the_active_union_field() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "const U = union(enum) {{ alpha: u8, beta: u16, gamma: void }};\nconst E = enum(u8) {{ x = 10, y = 20 }};\nconst V = union(E) {{ x: u8, y: u8 }};\nfn f(u: U, v: *V) u8 {{\n    _ = .{{ u, v }};\n{body}\n}}\npub fn main() u8 {{\n    var v: V = .{{ .y = 4 }};\n    return f(.{{ .beta = 300 }}, &v);\n}}\n"
        )
    };
    let cases = [
        ("    return u.alpha;", aborted),
        ("    return @truncate(u.beta);", 44),
        ("    _ = u.gamma;\n    return 3;", aborted),
        ("    return v.x;", aborted),
        ("    return v.y;", 4),
        ("    v.x = 5;\n    return 6;", aborted),
        ("    v.* = .{ .x = 5 };\n    return v.x;", 5),
        (
            "    switch (u) {\n        .beta => |b| return @truncate(b),\n        else => return 0,\n    }",
            44,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// The safe modes panic on a pointer cast or C pointer coercion that gives
/// a null address to a pointer that cannot be null, on a cast to an
/// alignment the address does not have, and on a slice cast whose bytes do
/// not divide into whole elements; an empty slice and a pointee with no
/// bits are not checked. A function takes an instruction's alignment.
#[test]
fn safe_modes_check_pointer_casts() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "const builtin = @import(\"builtin\");\nvar buf: [16]u8 align(8) = @splat(0);\nfn g() u8 {{\n    return 5;\n}}\nfn f(k: usize) u8 {{\n    const c: [*c]u8 = if (k == 1) null else &buf[0];\n    _ = &c;\n{body}\n}}\npub fn main() u8 {{\n    return f(1);\n}}\n"
        )
    };
    let cases = [
        (
            "    const p: *u32 = @ptrCast(@alignCast(&buf[k]));\n    _ = p;\n    return 1;",
            aborted,
        ),
        (
            "    const p: *u32 = @ptrCast(@alignCast(&buf[4 * k]));\n    _ = p;\n    return 2;",
            2,
        ),
        (
            "    const p: *align(1) u32 = @ptrCast(&buf[k]);\n    _ = p;\n    return 3;",
            3,
        ),
        (
            "    const p: *u8 = @ptrFromInt(k - 1);\n    _ = p;\n    return 4;",
            aborted,
        ),
        (
            "    const p: ?*u8 = @ptrFromInt(k - 1);\n    _ = p;\n    return 5;",
            5,
        ),
        (
            "    const p: *u32 = @ptrFromInt(k + 1);\n    _ = p;\n    return 6;",
            aborted,
        ),
        (
            "    const p: *void = @ptrFromInt(k - 1);\n    _ = p;\n    return 7;",
            7,
        ),
        (
            "    const s: []u8 = buf[k..k];\n    const t: []u32 = @ptrCast(@alignCast(s));\n    return @intCast(t.len + 8);",
            8,
        ),
        (
            "    const s: []u8 = buf[k .. k + 4];\n    const t: []u32 = @ptrCast(@alignCast(s));\n    return @intCast(t.len);",
            aborted,
        ),
        ("    const q: *u8 = c;\n    return q.*;", aborted),
        (
            "    const q: ?*u8 = c;\n    return if (q == null) 9 else 0;",
            9,
        ),
        (
            "    const q: *allowzero u8 = c;\n    _ = q;\n    return 10;",
            10,
        ),
        (
            "    const p: *const fn () u8 = @ptrFromInt(@intFromPtr(&g) + 2 * k);\n    return p();",
            aborted,
        ),
        (
            "    const s: []u8 = buf[0 .. 4 * k + 1];\n    const t: []u32 = @ptrCast(@alignCast(s));\n    return @intCast(t.len);",
            aborted,
        ),
        (
            "    const s: []u8 = buf[0 .. 4 * k + 4];\n    const t: []u32 = @ptrCast(@alignCast(s));\n    return @intCast(t.len + 12);",
            14,
        ),
        (
            "    const s: [][3]u8 = @ptrCast(buf[0 .. 3 * k]);\n    const t: [][2]u8 = @ptrCast(s);\n    return @intCast(t.len);",
            aborted,
        ),
        (
            "    const s: [][3]u8 = @ptrCast(buf[0 .. 6 * k]);\n    const t: [][2]u8 = @ptrCast(s);\n    return @intCast(t.len + 12);",
            15,
        ),
        (
            "    const want = if (builtin.cpu.arch == .aarch64) 4 else 1;\n    return if (@alignOf(fn () void) == want) 11 else 0;",
            11,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// An `extern "c"` function binds as the target's headers bind its name, and a
/// name they bind to no library, `fflush` on Windows, is an external function
/// the link takes from badc's C library.
#[test]
fn an_extern_c_function_binds_as_the_headers_bind_it() {
    let src = "extern \"c\" fn fflush(f: ?*anyopaque) c_int;\n\
               extern \"c\" fn copysign(x: f64, y: f64) f64;\n\
               pub fn main() u8 {\n    _ = fflush(null);\n    \
               return if (copysign(1.0, -1.0) < 0) 0 else 1;\n}\n";
    for target in Target::ALL {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile");
        for name in ["fflush", "copysign"] {
            let bound = (prog.dylibs.iter())
                .flat_map(|d| d.bindings.iter().map(move |b| (d, b)))
                .find(|(_, b)| b.local_name == name)
                .map(|(d, b)| (d.path.as_str(), b.real_symbol.as_str()));
            let export = target.c_library_binding(name);
            assert_eq!(
                bound,
                export.map(|e| (e.path, e.symbol)),
                "{target:?} {name}"
            );
            let external = (prog.extern_function_imports.iter()).any(|(_, n)| n == name);
            assert_eq!(external, export.is_none(), "{target:?} {name}");
        }
    }
}

/// A Windows program's panic writes through kernel32's `WriteFile`, which
/// the interpreter supplies on every host.
#[test]
fn a_windows_panic_runs_under_the_interpreter() {
    let opts = CompileOptions::default()
        .with_build_mode(BuildMode::Debug)
        .with_target(Target::WindowsX64);
    let src = "fn f(x: u8) u8 {\n    return x + 255;\n}\npub fn main() u8 {\n    return f(1);\n}\n";
    let prog = compile_source_with_options(src, &opts).expect("compile");
    let names = |lib: &str| {
        let d = prog.dylibs.iter().find(|d| d.path == lib);
        d.map(|d| {
            d.bindings
                .iter()
                .map(|b| b.local_name.clone())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        names("kernel32.dll").unwrap(),
        ["GetStdHandle", "WriteFile"]
    );
    assert_eq!(vm(prog).run().expect("run"), 3);
}

/// `x catch unreachable` reaching its handler panics in the safe modes,
/// as at any `unreachable`; ReleaseFast takes it as unreachable.
#[test]
fn catch_unreachable_follows_the_build_mode() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn g(k: u8) error{{Boom}}!u8 {{\n    return if (k == 1) error.Boom else k;\n}}\nfn f(k: u8) u8 {{\n{body}\n}}\npub fn main() u8 {{\n    return f(1);\n}}\n"
        )
    };
    let cases = [
        ("    return g(k) catch unreachable;", aborted),
        ("    return g(k + 1) catch unreachable;", 2),
        ("    return g(k) catch (unreachable);", aborted),
        (
            "    return g(k) catch {\n        unreachable;\n    };",
            aborted,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
    let safe = "    @setRuntimeSafety(false);\n    return g(k + 1) catch unreachable;";
    assert_eq!(vm_status_in(&program(safe), BuildMode::Debug), 2);
}

/// The safe modes panic when a slice that names a sentinel ends at an
/// element other than it, after checking its bounds.
#[test]
fn safe_modes_check_sentinels() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "var buf: [8]u8 = .{{ 1, 2, 0, 4, 5, 0, 7, 0 }};\nvar ibuf: [4]i8 = .{{ 3, -1, -5, 0 }};\nfn f(k: usize) u8 {{\n{body}\n}}\npub fn main() u8 {{\n    return f(1);\n}}\n"
        )
    };
    let cases = [
        (
            "    const s: [:0]u8 = buf[0 .. k + 1 :0];\n    return @intCast(s.len);",
            2,
        ),
        (
            "    const s: [:0]u8 = buf[0 .. k + 2 :0];\n    return @intCast(s.len);",
            aborted,
        ),
        (
            "    const s: [:4]u8 = buf[0 .. k + 2 :4];\n    return @intCast(s.len);",
            3,
        ),
        (
            "    const s: [:-1]i8 = ibuf[0..k :-1];\n    return @intCast(s.len);",
            1,
        ),
        (
            "    const s: [:-1]i8 = ibuf[0 .. k + 1 :-1];\n    return @intCast(s.len);",
            aborted,
        ),
        (
            "    const p: [*]u8 = &buf;\n    const s: [:0]u8 = p[0 .. k + 2 :0];\n    return @intCast(s.len);",
            aborted,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// The safe modes panic on `@errorCast` of an error outside the result's
/// set, and on `@errorFromInt` of a code that names no error.
#[test]
fn safe_modes_check_error_codes() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "const A = error{{ X, Y }};\nconst B = error{{ Y, Z }};\nfn f(k: u8) u8 {{\n{body}\n}}\npub fn main() u8 {{\n    return f(1);\n}}\n"
        )
    };
    let cases = [
        (
            "    const e: A = if (k == 1) error.X else error.Y;\n    const b: B = @errorCast(e);\n    return if (b == error.Y) 3 else 4;",
            aborted,
        ),
        (
            "    const e: A = if (k == 1) error.Y else error.X;\n    const b: B = @errorCast(e);\n    return if (b == error.Y) 3 else 4;",
            3,
        ),
        (
            "    const r: A!u8 = if (k == 1) error.X else 5;\n    const s: B!u8 = @errorCast(r);\n    return s catch 6;",
            aborted,
        ),
        (
            "    const r: A!u8 = if (k == 1) 5 else error.X;\n    const s: B!u8 = @errorCast(r);\n    return s catch 6;",
            5,
        ),
        (
            "    const e: A = if (k == 1) error.X else error.Y;\n    const w: anyerror = @errorCast(e);\n    return if (w == error.X) 7 else 0;",
            7,
        ),
        (
            "    const c = @intFromError(error.Y) * k;\n    return if (@errorFromInt(c) == error.Y) 8 else 0;",
            8,
        ),
        (
            "    const c: u16 = k - 1;\n    return if (@errorFromInt(c) == error.Y) 8 else 0;",
            aborted,
        ),
        (
            "    const c = @intFromError(error.Y) + 1000 * @as(u16, k);\n    return if (@errorFromInt(c) == error.Y) 8 else 0;",
            aborted,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// The safe modes panic on a switch operand no prong names: with no
/// `else`, and before the `else` of a switch on an exhaustive enum.
#[test]
fn safe_modes_check_switch_operands() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "const E = enum(u8) {{ a, b, c }};\nconst N = enum(u8) {{ a, b, _ }};\nfn corrupt(k: u8) E {{\n    @setRuntimeSafety(false);\n    return @enumFromInt(k);\n}}\nfn f(k: u8) u8 {{\n{body}\n}}\npub fn main() u8 {{\n    return f(7);\n}}\n"
        )
    };
    let cases = [
        (
            "    return switch (corrupt(k)) {\n        .a => 1,\n        .b => 2,\n        .c => 3,\n    };",
            aborted,
        ),
        (
            "    return switch (corrupt(k)) {\n        .a => 1,\n        else => 4,\n    };",
            aborted,
        ),
        (
            "    return switch (corrupt(k - 6)) {\n        .a => 1,\n        .b => 2,\n        .c => 3,\n    };",
            2,
        ),
        (
            "    return switch (corrupt(k - 5)) {\n        .a => 1,\n        else => 4,\n    };",
            4,
        ),
        (
            "    const n: N = @enumFromInt(k);\n    return switch (n) {\n        .a => 1,\n        else => 5,\n    };",
            5,
        ),
        (
            "    const x: u2 = @intCast(k - 5);\n    return switch (x) {\n        0 => 1,\n        1 => 2,\n        2 => 7,\n        3 => 3,\n    };",
            7,
        ),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// A call through a pointer to a `noreturn` function that returns panics
/// in the safe modes; a direct call of an extern `noreturn` function ends
/// the program as the function does.
#[test]
fn a_noreturn_call_does_not_continue() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let through_pointer = "var hits: u8 = 0;\nfn back() callconv(.c) void {\n    hits += 1;\n}\nfn f(k: u8) u8 {\n    const p: *const fn () callconv(.c) noreturn = @ptrCast(&back);\n    if (k == 1) p();\n    return 3;\n}\npub fn main() u8 {\n    return f(1) + hits * 10;\n}\n";
    assert_eq!(vm_status_in(through_pointer, BuildMode::Debug), aborted);
    let exits = "extern fn exit(c: c_int) noreturn;\nfn f(k: u8) u8 {\n    if (k == 2) exit(9);\n    return 3;\n}\npub fn main() u8 {\n    return f(2) + f(1);\n}\n";
    assert_eq!(vm_status_in(exits, BuildMode::Debug), 9);
}

/// The safe modes store and return `undefined` as 0xaa bytes: a local's
/// initializer, an assignment, and a returned scalar or aggregate.
#[test]
fn safe_modes_fill_undefined_with_0xaa() {
    let src = "const R = struct {\n    x: f32,\n    fn s() @This() {\n        return undefined;\n    }\n    fn i() u32 {\n        return undefined;\n    }\n};\npub fn main() u8 {\n    var a: u16 = undefined;\n    _ = &a;\n    var arr: [100]u8 = undefined;\n    _ = &arr;\n    var ok: u8 = 0;\n    if (@as(u32, @bitCast(R.s().x)) == 0xAAAAAAAA) ok += 1;\n    if (R.i() == 0xAAAAAAAA) ok += 2;\n    if (a == 0xAAAA) ok += 4;\n    if (arr[99] == 0xaa and arr[0] == 0xaa) ok += 8;\n    var b: u64 = 5;\n    b = undefined;\n    if (b == 0xAAAAAAAAAAAAAAAA) ok += 16;\n    return ok;\n}\n";
    assert_eq!(vm_status_in(src, BuildMode::Debug), 31);
    assert_eq!(vm_status_in(src, BuildMode::ReleaseSafe), 31);
}

/// Zig 0.17.1's tokenizer has no `usingnamespace`: it names a local, and a
/// container member it would begin does not parse.
#[test]
fn usingnamespace_is_an_identifier() {
    run_zig_both(
        "pub fn main() u8 {\n    const usingnamespace: u8 = 5;\n    return usingnamespace;\n}\n",
        5,
    );
    let src = "const A = struct {\n    pub const x: u8 = 4;\n};\nusingnamespace A;\npub fn main() u8 {\n    return x;\n}\n";
    assert!(!compile_errors(src).is_empty());
}

/// `Allocator` fills with `undefined` what `alloc` returns and what `free`
/// and a moving `realloc` release, and leaves the new tail of a moved
/// `realloc` as the backing allocator returned it, as Zig's std does.
#[test]
fn the_allocator_fills_undefined_as_zig_std_does() {
    let src = r#"
const std = @import("std");
var buf: [64]u8 = @splat(7);
var used: usize = 0;
fn alloc(_: *anyopaque, len: usize, _: std.mem.Alignment, _: usize) ?[*]u8 {
    used += len;
    return buf[used - len ..].ptr;
}
fn resize(_: *anyopaque, _: []u8, _: std.mem.Alignment, _: usize, _: usize) bool {
    return false;
}
fn remap(_: *anyopaque, _: []u8, _: std.mem.Alignment, _: usize, _: usize) ?[*]u8 {
    return null;
}
fn free(_: *anyopaque, _: []u8, _: std.mem.Alignment, _: usize) void {}
const vtable: std.mem.Allocator.VTable = .{ .alloc = alloc, .resize = resize, .remap = remap, .free = free };
pub fn main() u8 {
    var ctx: u8 = 0;
    const a: std.mem.Allocator = .{ .ptr = &ctx, .vtable = &vtable };
    var ok: u8 = 0;
    const s = a.alloc(u8, 8) catch return 99;
    if (buf[0] == 0xaa and buf[7] == 0xaa) ok += 1;
    s[0] = 1;
    const t = a.realloc(s, 16) catch return 99;
    if (buf[0] == 0xaa and t[0] == 1 and buf[23] == 7) ok += 2;
    a.free(t);
    if (buf[8] == 0xaa and buf[23] == 0xaa) ok += 4;
    return ok;
}
"#;
    assert_eq!(vm_status_in(src, BuildMode::Debug), 7);
    assert_eq!(vm_status_in(src, BuildMode::ReleaseSafe), 7);
    assert_eq!(vm_status_in(src, BuildMode::ReleaseFast), 0);
}

/// A labeled block with no result type resolves the peer type of its
/// `break` operands, a tuple's field by field, before it is destructured;
/// typed targets give the elements of the destructured value their types.
#[test]
fn a_labeled_block_resolves_the_peer_type_of_its_breaks() {
    run_zig_both(
        r#"
fn f(a: []align(16) const u8, b: []const u8, k: bool) usize {
    const x, const y = blk: {
        if (k) break :blk .{ a, a };
        break :blk .{ a, b };
    };
    const t = blk: {
        if (!k) break :blk .{ b, a };
        break :blk .{ a, a };
    };
    const p: u32, const q: u8 = blk: {
        if (k) break :blk .{ 1, 2 };
        break :blk .{ 4, 5 };
    };
    return x.len * 100 + y.len * 10 + t[0].len + p + q;
}
var buf: [4]u8 align(16) = .{ 1, 2, 3, 4 };
pub fn main() u8 {
    return @intCast(f(&buf, buf[1..], false) - 400);
}
"#,
        42,
    );
}

/// A labeled block whose end is reachable leaves it as `break :l {}`, which
/// joins the peer type of its `break`s: an error union whose payload is
/// `void` holds no error there.
#[test]
fn a_labeled_block_end_breaks_with_void() {
    run_zig_both(
        r#"
const E = error{ SelectFailed, OutOfMemory };
fn get(x: u32) E!u32 {
    if (x == 98) return error.OutOfMemory;
    return x + 1;
}
fn lower(float: ?u8, x: u32) error{ OutOfMemory, Fail }!u32 {
    var res: [1]u32 = undefined;
    (if (float) |_| err: {
        break :err if (x == 99) error.SelectFailed;
    } else err: {
        res[0] = get(x) catch |err| break :err err;
    }) catch |err| switch (err) {
        error.SelectFailed => return error.Fail,
        else => |e| return e,
    };
    return res[0];
}
pub fn main() u8 {
    var n: u32 = 0;
    const r = blk: {
        n = get(5) catch |err| break :blk err;
    };
    r catch return 1;
    const s: E!void = blk: {
        n += get(98) catch |err| break :blk err;
    };
    s catch {};
    const a = lower(null, 41) catch return 2;
    const b = if (lower(null, 98)) |_| 3 else |e| @intFromError(e) - @intFromError(error.OutOfMemory);
    return @intCast(a + n - 6 + b);
}
"#,
        42,
    );
}

/// The `break :l {}` at a reachable block end is checked against the
/// result type and the peer type, as zig 0.17.1 reports.
#[test]
fn a_reachable_labeled_block_end_yields_void() {
    let errs = compile_errors(
        r#"
pub fn main() u8 {
    var n: u32 = 0;
    const r: ?u32 = blk: {
        n += 1;
        if (n == 3) break :blk 7;
    };
    return @intCast(r.?);
}
"#,
    );
    assert!(
        errs.iter()
            .any(|e| e.message == "expected type `?u32`, found `void`"),
        "{errs:?}"
    );
    let errs = compile_errors(
        r#"
pub fn main() u8 {
    var n: u32 = 0;
    const r = blk: {
        n += 1;
        if (n == 3) break :blk n;
    };
    _ = r;
    return 0;
}
"#,
    );
    assert!(
        errs.iter()
            .any(|e| e.message == "incompatible types: `u32` and `void`"),
        "{errs:?}"
    );
}

/// A labeled block that ends in `return` has the type of its `break`s.
#[test]
fn a_labeled_block_end_after_return_is_not_reached() {
    run_zig_both(
        r#"
fn f(c: bool) u32 {
    const x: u32 = blk: {
        if (c) break :blk 5;
        return 1;
    };
    return x;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    return @intCast(f(c) * 10 + f(!c));
}
"#,
        51,
    );
}

/// A labeled block that ends in `unreachable` has the type of its `break`s.
#[test]
fn a_labeled_block_end_after_unreachable_is_not_reached() {
    run_zig_both(
        r#"
fn f(c: bool) u32 {
    const x: u32 = blk: {
        if (c) break :blk 5;
        unreachable;
    };
    return x;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    return @intCast(f(c));
}
"#,
        5,
    );
}

/// A labeled block that ends in a `noreturn` call has the type of its `break`s.
#[test]
fn a_labeled_block_end_after_a_noreturn_call_is_not_reached() {
    run_zig_both(
        r#"
fn h() noreturn {
    @panic("h");
}
fn f(c: bool) u32 {
    const x: u32 = blk: {
        if (c) break :blk 5;
        h();
    };
    return x;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    return @intCast(f(c));
}
"#,
        5,
    );
}

/// A labeled block that ends in a loop with no exit has the type of its `break`s.
#[test]
fn a_labeled_block_end_after_an_infinite_loop_is_not_reached() {
    run_zig_both(
        r#"
fn f(c: bool) u32 {
    const x: u32 = blk: {
        if (c) break :blk 5;
        while (true) {}
    };
    return x;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    return @intCast(f(c));
}
"#,
        5,
    );
}

/// A labeled block that ends in a `break` to an outer block or a `continue`
/// has the type of its own `break`s.
#[test]
fn a_labeled_block_end_after_a_jump_out_is_not_reached() {
    run_zig_both(
        r#"
fn f(c: bool, d: bool) u32 {
    var r: u32 = 1;
    outer: {
        const x: u32 = blk: {
            if (c) break :blk 5;
            break :outer;
        };
        r = x;
    }
    var n: u32 = 0;
    for (0..3) |_| {
        const y: u32 = blk: {
            if (d) break :blk 2;
            continue;
        };
        n += y;
    }
    return r * 10 + n;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    return @intCast(f(c, c) + f(!c, !c));
}
"#,
        66,
    );
}

/// A labeled block that ends in an `if` whose comptime-known condition
/// takes a `break` has the type of that `break`.
#[test]
fn a_labeled_block_end_after_a_comptime_known_branch_is_not_reached() {
    run_zig_both(
        r#"
fn f(comptime k: bool) u32 {
    const x: u32 = blk: {
        if (k) break :blk 5;
        if (!k) break :blk 7;
    };
    const y: u32 = blk: {
        if (true) break :blk 30;
    };
    return x + y;
}
pub fn main() u8 {
    return @intCast(f(true) + f(false));
}
"#,
        72,
    );
}

/// A labeled block that ends in an `if` or `switch` whose branches all
/// diverge has the type of its `break`s.
#[test]
fn a_labeled_block_end_after_an_if_or_switch_that_diverges_is_not_reached() {
    run_zig_both(
        r#"
fn f(c: bool) u32 {
    const x: u32 = blk: {
        if (c) break :blk 5 else return 1;
    };
    const y: u32 = blk: {
        switch (c) {
            true => break :blk 20,
            false => return 2,
        }
    };
    return x + y;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    return @intCast(f(c) + f(!c));
}
"#,
        26,
    );
}

/// A labeled block whose `break`s give `{}` and whose end is reachable is `void`.
#[test]
fn a_labeled_block_end_joins_void_breaks() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var n: u32 = 40;
    blk: {
        if (n == 3) break :blk;
        n += 1;
    }
    const v = blk: {
        if (n == 41) break :blk {};
        n += 5;
    };
    _ = v;
    return @intCast(n + 1);
}
"#,
        42,
    );
}

/// A labeled loop whose condition fails leaves it with `{}`.
#[test]
fn a_labeled_loop_whose_condition_fails_leaves_with_void() {
    run_zig_both(
        r#"
const E = error{A};
fn g(x: u32) E!u32 {
    if (x == 98) return error.A;
    return x + 1;
}
pub fn main() u8 {
    var res: u32 = 0;
    var i: u32 = 0;
    const r: E!void = outer: while (i < 3) : (i += 1) {
        for (0..2) |k| {
            res += g(i + @as(u32, @intCast(k))) catch |err| break :outer err;
        }
    };
    r catch return 10;
    const s = outer: for (0..3) |k| {
        if (k == 7) break :outer @as(u32, 5);
    } else 30;
    return @intCast(res + s);
}
"#,
        45,
    );
}

/// A labeled `else` block of an `if` or `while` leaves with `{}` at its end.
#[test]
fn a_labeled_else_block_end_breaks_with_void() {
    run_zig_both(
        r#"
const E = error{A};
fn g(x: u32) E!u32 {
    if (x == 98) return error.A;
    return x + 1;
}
pub fn main() u8 {
    var res: u32 = 0;
    var c = false;
    _ = &c;
    const r: E!void = if (c) blk: {
        break :blk error.A;
    } else blk: {
        res = g(5) catch |err| break :blk err;
    };
    r catch return 10;
    var i: u32 = 0;
    const s: E!void = while (i < 2) : (i += 1) {
        res += 1;
    } else blk: {
        res += g(i) catch |err| break :blk err;
    };
    s catch return 11;
    return @intCast(res + 31);
}
"#,
        42,
    );
}

/// A labeled block evaluated at comptime leaves with `{}` at its end.
#[test]
fn a_comptime_labeled_block_end_breaks_with_void() {
    run_zig_both(
        r#"
fn pick(comptime n: u32) u32 {
    return comptime blk: {
        if (n > 3) break :blk n * 2;
        break :blk n;
    };
}
const T = blk: {
    var t: u32 = 0;
    for (0..4) |k| t += k;
    break :blk t;
};
pub fn main() u8 {
    const v = comptime blk: {
        var x: u32 = 1;
        inner: {
            if (x == 2) break :inner;
            x += 1;
        }
        break :blk x;
    };
    return @intCast(pick(5) + pick(2) + T + v + 18);
}
"#,
        38,
    );
}

/// An `if` without `else` has an implicit `else {}`: the `if` takes the
/// result type, or else the peer type of its branch and `void`.
#[test]
fn an_if_without_else_joins_void() {
    run_zig_both(
        r#"
const E = error{Bad};
fn inferred(b: bool) E!void {
    const r = if (b) error.Bad;
    return r;
}
fn typed(b: bool) E!void {
    const r: E!void = if (b) error.Bad;
    return r;
}
fn returned(b: bool) E!void {
    return if (b) error.Bad;
}
pub fn main() u8 {
    var a: u8 = 0;
    for ([_]bool{ true, false }, 0..) |b, i| {
        const bit: u8 = @as(u8, 1) << @intCast(i);
        inferred(b) catch {
            a += bit;
        };
        typed(b) catch {
            a += bit << 2;
        };
        returned(b) catch {
            a += bit << 4;
        };
    }
    return a;
}
"#,
        21,
    );
}

/// An optional `if` without `else` joins `void` as a plain one does.
#[test]
fn an_optional_if_without_else_joins_void() {
    run_zig_both(
        r#"
const E = error{Bad};
fn returned(o: ?u8) E!void {
    return if (o) |v| (if (v == 3) error.Bad);
}
fn typed(o: ?u8) E!void {
    const r: E!void = if (o) |v| (if (v == 3) error.Bad);
    return r;
}
fn inferred(o: ?u8) E!void {
    const r = if (o) |v| (if (v == 3) error.Bad);
    return r;
}
fn pointer(o: *?u8) E!void {
    return if (o.*) |*v| (if (v.* == 3) error.Bad);
}
pub fn main() u8 {
    var a: u8 = 0;
    for ([_]?u8{ 3, 4, null }, 0..) |o, i| {
        const bit: u8 = @as(u8, 1) << @intCast(i);
        returned(o) catch {
            a += bit;
        };
        typed(o) catch {
            a += bit << 3;
        };
        inferred(o) catch {
            a += bit << 6;
        };
        var p = o;
        pointer(&p) catch {
            a += 100;
        };
    }
    return a;
}
"#,
        173,
    );
}

/// The implicit `else {}` is checked against the result type and the peer
/// type, as zig 0.17.1 reports, in a statement as well.
#[test]
fn an_if_without_else_rejects_a_value_void_does_not_join() {
    let cases = [
        (
            "var c = true;\n_ = &c;\nconst r: ?u32 = if (c) 5;\n_ = r;",
            "expected type `?u32`, found `void`",
        ),
        (
            "var c = true;\n_ = &c;\nconst r = if (c) @as(u32, 5);\n_ = r;",
            "incompatible types: `u32` and `void`",
        ),
        (
            "var c = true;\n_ = &c;\nif (c) three();",
            "incompatible types: `u32` and `void`",
        ),
        (
            "var o: ?u8 = 3;\n_ = &o;\nconst r: ?u8 = if (o) |v| v + 1;\n_ = r;",
            "expected type `?u8`, found `void`",
        ),
    ];
    for (body, msg) in cases {
        let src =
            format!("fn three() u32 {{\n    return 3;\n}}\npub fn main() void {{\n{body}\n}}\n");
        let errs = compile_errors(&src);
        assert!(errs.iter().any(|e| e.message == msg), "{body}: {errs:?}");
    }
}

/// `_ =` discards the value of each branch of an `if` without `else`, so
/// no peer type is resolved with the implicit `else {}`.
#[test]
fn a_discarded_if_without_else_drops_its_branch_value() {
    run_zig_both(
        r#"
fn pop(n: *u32) ?u32 {
    if (n.* == 0) return null;
    n.* -= 1;
    return n.*;
}
fn f(n: *u32, fail: bool) error{Fail}!void {
    errdefer _ = if (n.* > 1) pop(n);
    if (fail) return error.Fail;
}
pub fn main() u8 {
    var n: u32 = 9;
    var c = true;
    _ = &c;
    _ = if (c) pop(&n);
    _ = if (!c) pop(&n);
    _ = if (c) @as(u32, 1) else {};
    f(&n, true) catch {};
    f(&n, false) catch {};
    return @intCast(n);
}
"#,
        7,
    );
}

/// A loop without `else` leaves with `{}` when its condition fails, which
/// joins the type of its `break`s.
#[test]
fn a_loop_without_else_leaves_with_void() {
    run_zig_both(
        r#"
const E = error{Bad};
fn whileLoop(n: u32) E!void {
    var i: u32 = 0;
    return while (i < n) : (i += 1) {
        if (i == 2) break error.Bad;
    };
}
fn forLoop(xs: []const u8) E!void {
    return for (xs) |x| {
        if (x == 3) break error.Bad;
    };
}
fn whileOptional(o: ?u8) E!void {
    var p = o;
    return while (p) |v| : (p = null) {
        if (v == 3) break error.Bad;
    };
}
pub fn main() u8 {
    var a: u8 = 0;
    whileLoop(5) catch {
        a |= 1;
    };
    whileLoop(1) catch {
        a |= 2;
    };
    forLoop(&.{ 1, 3 }) catch {
        a |= 4;
    };
    forLoop(&.{1}) catch {
        a |= 8;
    };
    whileOptional(3) catch {
        a |= 16;
    };
    whileOptional(null) catch {
        a |= 32;
    };
    return a;
}
"#,
        21,
    );
}

/// The elements of a tuple concatenated with an array are coerced to the
/// array's element type, an enum literal to its enum value.
#[test]
fn concatenation_coerces_tuple_elements_to_the_array_element_type() {
    run_zig_both(
        r#"
const F = enum(u8) { strp = 0x0e, ref_addr = 0x10, data4 = 0x06 };
const x = [_]F{.strp} ++ .{.data4};
const y: [2]struct { F } = [_]struct { F }{.{.strp}} ++ .{.{.data4}};
const z = .{.ref_addr} ++ [_]F{.strp};
pub fn main() u8 {
    var i: usize = 1;
    _ = &i;
    return @intFromEnum(x[i]) * 10 + @intFromEnum(y[i][0]) + @intFromEnum(z[i - 1]) - 16;
}
"#,
        66,
    );
}

/// The result of `++` has the peer type of the operands' element types and
/// each element is coerced to it.
#[test]
fn concatenation_takes_the_peer_type_of_the_element_types() {
    run_zig_both(
        r#"
const x = [_]u8{1} ++ [_]u16{300};
const o = [_]?u8{null} ++ .{5};
pub fn main() u8 {
    var i: usize = 1;
    _ = &i;
    const t: u8 = if (@TypeOf(x) == [2]u16) 0 else 100;
    return @intCast(x[i] - 300 + x[0] + t + o[i].? + @as(u8, if (o[0] == null) 30 else 60));
}
"#,
        36,
    );
}

/// The result of `++` keeps the sentinel either operand has, and none when
/// the two differ.
#[test]
fn concatenation_keeps_the_sentinel_either_operand_has() {
    run_zig_both(
        r#"
const s = "ab" ++ [_]u8{'c'};
const t = [_:0]u8{ 1, 2 } ++ [_]u8{3};
const u = [_]u8{3} ++ [_:0]u8{ 1, 2 };
const v = [_:7]u8{1} ++ [_:7]u16{2};
const w = [_:0]u8{1} ++ [_:1]u8{2};
fn sent(comptime T: type) i32 {
    const info = @typeInfo(switch (@typeInfo(T)) {
        .pointer => |p| p.child,
        else => T,
    }).array;
    return if (info.sentinel()) |x| x else -1;
}
pub fn main() u8 {
    return @intCast(sent(@TypeOf(s)) + 10 * sent(@TypeOf(t)) + 100 * (sent(@TypeOf(u)) + 1) + sent(@TypeOf(v)) + 3 * (sent(@TypeOf(w)) + 1) + 2);
}
"#,
        109,
    );
}

/// With a run-time operand, the comptime-known elements of `++` are coerced
/// to the element type before they are lowered.
#[test]
fn concatenation_with_a_run_time_operand_coerces_known_elements() {
    run_zig_both(
        r#"
const F = enum(u8) { strp = 0x0e, ref_addr = 0x10, data4 = 0x06 };
pub fn main() u8 {
    var r: F = .strp;
    _ = &r;
    const x = [_]F{r} ++ .{.data4};
    const o = [_]?u8{null} ++ .{@as(u8, 5)};
    var i: usize = 1;
    _ = &i;
    return @intFromEnum(x[i]) * 10 + o[i].?;
}
"#,
        65,
    );
}

/// An array of structs concatenates with a tuple of struct values and with
/// itself.
#[test]
fn concatenation_of_struct_arrays_and_tuples() {
    run_zig_both(
        r#"
const P = struct { a: u8, b: ?u16 };
const xs = [_]P{.{ .a = 1, .b = null }} ++ .{ P{ .a = 2, .b = 40 }, P{ .a = 3, .b = 7 } };
const ys = xs ++ xs;
pub fn main() u8 {
    var i: usize = 4;
    _ = &i;
    return @intCast(ys[i].a + ys[i].b.? + xs[2].a + @as(u16, if (xs[0].b == null) 0 else 50) + ys.len);
}

"#,
        51,
    );
}

#[test]
fn concatenation_keeps_typed_elements_and_runs_operands_once() {
    run_zig_both(
        r#"
inline fn one(p: *u8) [1]u8 {
    p.* += 1;
    return .{ 20 };
}
fn first(comptime name: []const u8) u8 {
    var text: []const u8 = "--" ++ name;
    _ = &text;
    return text[2];
}
pub fn main() u8 {
    const a, const b = [_]u16{20} ++ [_]u16{22};
    const small: u8 = a + b;
    var hits: u8 = 0;
    const x, const y = one(&hits) ++ one(&hits);
    if (x + y + hits != small or small != first("*")) return 0;
    return small;
}
"#,
        42,
    );
}

/// Element types with no peer type are rejected, as zig 0.17.1 reports.
#[test]
fn concatenation_of_incompatible_element_types_is_rejected() {
    let errs = compile_errors(
        r#"
pub fn main() u8 {
    const x = [_]u8{1} ++ [_]bool{true};
    return x[0];
}
"#,
    );
    assert!(
        errs.iter()
            .any(|e| e.message == "incompatible types: `u8` and `bool`"),
        "{errs:?}"
    );
}

/// A struct literal in a tuple has its own type, which an array of a
/// struct type does not take, as zig 0.17.1 reports.
#[test]
fn concatenation_does_not_coerce_an_anonymous_struct_to_a_struct_type() {
    let errs = compile_errors(
        r#"
const P = struct { a: u8, b: ?u16 };
const xs = [_]P{.{ .a = 1, .b = null }} ++ .{ .{ .a = 2, .b = 40 }, P{ .a = 3, .b = 7 } };
const ys = xs ++ xs;
pub fn main() u8 {
    var i: usize = 4;
    _ = &i;
    return @intCast(ys[i].a + ys[i].b.? + xs[2].a + @as(u16, if (xs[0].b == null) 0 else 50) + ys.len);
}
"#,
    );
    assert!(
        errs.iter().any(|e| e
            .message
            .starts_with("expected type `root.P`, found `root.xs__struct_")),
        "{errs:?}"
    );
}

/// A run-time array concatenated with a string keeps the string's sentinel,
/// and tuples concatenate with their field types kept.
#[test]
fn concatenation_with_a_run_time_array_keeps_the_sentinel() {
    run_zig_both(
        r#"
const F = enum(u8) { strp = 0x0e, ref_addr = 0x10, data4 = 0x06 };
pub fn main() u8 {
    var b: [1]u8 = .{3};
    _ = &b;
    const s = "ab" ++ b;
    const t = .{ .data4, @as(u8, 1) } ++ .{.ref_addr};
    const u: struct { F, u8, F } = t;
    var i: usize = 2;
    _ = &i;
    const sent: u8 = if (@typeInfo(@TypeOf(s.*)).array.sentinel()) |z| z + 10 else 20;
    return s[i] + s[3] + sent + @intFromEnum(u[0]) + @intFromEnum(u[2]) + u[1];
}
"#,
        36,
    );
}

/// A root file that declares `panic` receives `@panic` through its `call`
/// and each safety check through the function of `std.builtin.panic` that
/// names it: `std.debug.FullPanic` formats the message, and a function of
/// the deprecated form is wrapped in it.
#[test]
fn the_root_panic_handler_receives_every_panic() {
    let program = |handler: &str, body: &str| {
        format!(
            "const std = @import(\"std\");\n{handler}\nconst U = union(enum) {{ a: u8, b: u16 }};\nfn get(k: usize) usize {{\n    return k;\n}}\npub fn main() u8 {{\n{body}\n}}\n"
        )
    };
    let full = "pub const panic = std.debug.FullPanic(lengthOf);\nfn lengthOf(msg: []const u8, ra: ?usize) noreturn {\n    _ = ra;\n    std.process.exit(@intCast(msg.len));\n}";
    let cases = [
        ("    @panic(\"abcd\");", "abcd"),
        (
            "    var x: u8 = 200;\n    _ = &x;\n    return x * 2;",
            "integer overflow",
        ),
        (
            "    const a = [3]u8{ 1, 2, 3 };\n    return a[get(5)];",
            "index out of bounds: index 5, len 3",
        ),
        (
            "    var u: U = .{ .a = 1 };\n    _ = &u;\n    return @truncate(u.b);",
            "access of union field 'b' while field 'a' is active",
        ),
        (
            "    var e: anyerror!u8 = error.Boom;\n    _ = &e;\n    return e catch unreachable;",
            "attempt to unwrap error: Boom",
        ),
        (
            "    const s = [_:0]i8{ 1, -2, 3, 4 };\n    const p: [*]const i8 = &s;\n    return @intCast(p[0..get(1) :4][0]);",
            "sentinel mismatch: expected 4, found -2",
        ),
    ];
    for (body, msg) in cases {
        let status = vm_status_in(&program(full, body), BuildMode::Debug);
        assert_eq!(status, msg.len() as i64, "{msg}");
    }
    let fast = vm_status_in(&program(full, cases[0].0), BuildMode::ReleaseFast);
    assert_eq!(fast, 4);
    let deprecated = "pub fn panic(msg: []const u8, trace: ?*std.builtin.StackTrace, ra: ?usize) noreturn {\n    _ = trace;\n    _ = ra;\n    std.process.exit(@intCast(msg.len + 100));\n}";
    let status = vm_status_in(&program(deprecated, cases[2].0), BuildMode::Debug);
    assert_eq!(status, 135);
    let partial = program(
        "pub const panic = struct {\n    pub fn call(_: []const u8, _: ?usize) noreturn {\n        @trap();\n    }\n};",
        cases[0].0,
    );
    let errs = compile_errors(&partial);
    assert_eq!(
        errs[0].message,
        "std.builtin.panic missing sentinelMismatch"
    );
}

/// `packed union(T)` declares the union's backing integer, which gives its
/// size, alignment and bit size and is what `@backingInt` reads, at run
/// time and at comptime; `@typeInfo` reports a packed container's backing
/// integer, declared or inferred.
#[test]
fn a_packed_union_takes_its_declared_backing_integer() {
    run_zig_both(
        r#"
const U1 = packed union(u8) { a: u8, b: i8 };
const U2 = packed union(i20) { a: u20, b: enum(i20) { x, y, z } };
const U3 = packed union(i32) {
    a: packed struct(u32) { x: u18, y: i14 },
    b: packed union(u32) { x: i32, y: enum(u32) { u, v } },
};
const S = packed struct { a: u3, b: u5 };
fn get(k: i8) i8 {
    return k;
}
pub fn main() u8 {
    var bad: u8 = 0;
    const v1: U1 = .{ .b = get(-123) };
    if (@backingInt(v1) != @as(u8, @bitCast(@as(i8, -123)))) bad |= 1;
    const v2: U2 = .{ .b = .z };
    if (@backingInt(v2) != 2) bad |= 2;
    var v3: U3 = .{ .b = .{ .y = .v } };
    _ = &v3;
    if (@backingInt(v3) != 1) bad |= 4;
    if (@typeInfo(U2).@"union".backing_integer.? != i20) bad |= 8;
    if (@typeInfo(S).@"struct".backing_integer.? != u8) bad |= 16;
    if (@sizeOf(U3) != 4 or @sizeOf(U2) != 4 or @bitSizeOf(U2) != 20) bad |= 32;
    if (@sizeOf(U1) != 1 or @alignOf(U3) != 4) bad |= 64;
    return bad;
}
"#,
        0,
    );
}

/// `@addWithOverflow`, `@subWithOverflow`, `@mulWithOverflow` and
/// `@shlWithOverflow` evaluate at comptime, per lane of a vector, to the
/// wrapped result and an overflow bit.
#[test]
fn overflow_builtins_evaluate_at_comptime() {
    run_zig_both(
        r#"
fn sub(comptime T: type, x: T, y: T) error{Overflow}!T {
    const ov = @subWithOverflow(x, y);
    if (ov[1] != 0) return error.Overflow;
    return ov[0];
}
const a = @addWithOverflow(@as(u8, 200), 100);
const s = @subWithOverflow(@as(i8, -100), 100);
const m = @mulWithOverflow(@as(u16, 300), 300);
const l = @shlWithOverflow(@as(i8, 0x30), 2);
const l2 = @shlWithOverflow(@as(u8, 0x30), 2);
const v = @addWithOverflow(@Vector(2, u8){ 250, 1 }, @Vector(2, u8){ 10, 1 });
const c = @addWithOverflow(@as(u64, 5), 7);
comptime {
    if (sub(u32, 3, 5) != error.Overflow) unreachable;
    if ((sub(u32, 5, 3) catch unreachable) != 2) unreachable;
}
pub fn main() u8 {
    var bad: u8 = 0;
    if (a[0] != 44 or a[1] != 1) bad |= 1;
    if (s[0] != 56 or s[1] != 1) bad |= 2;
    if (m[0] != @as(u16, @truncate(90000)) or m[1] != 1) bad |= 4;
    if (l[0] != -64 or l[1] != 1) bad |= 8;
    if (l2[0] != 0xc0 or l2[1] != 0) bad |= 16;
    if (v[0][0] != 4 or v[0][1] != 2 or v[1][0] != 1 or v[1][1] != 0) bad |= 32;
    if (c[0] != 12 or c[1] != 0 or @TypeOf(c) != struct { u64, u1 }) bad |= 64;
    return bad;
}
"#,
        0,
    );
}

/// An untyped initializer builds the type under every optional and error
/// union of its result type, as Zig's `optEuBaseType`.
#[test]
fn an_untyped_initializer_takes_the_type_under_every_wrapper() {
    run_zig_both(
        r#"
const S = struct { n: u32 };
pub fn main() u8 {
    var a: ?(error{X}!S) = .{ .n = 1 };
    _ = &a;
    var b: error{X}!?S = .{ .n = 2 };
    _ = &b;
    var c: ??S = .{ .n = 3 };
    _ = &c;
    var bad: u8 = 0;
    if ((a.? catch unreachable).n != 1) bad |= 1;
    if ((b catch unreachable).?.n != 2) bad |= 2;
    if (c.?.?.n != 3) bad |= 4;
    return bad;
}
"#,
        0,
    );
}

/// `&` takes each operand of a chain of `try`, `catch` and `orelse` by
/// reference: the pointer is into the payload of the place the chain starts
/// at.
#[test]
fn the_address_of_an_unwrap_chain_points_into_its_operand() {
    run_zig_both(
        r#"
const S = struct { n: u32 };
const M = struct { a: ?(error{X}!S), b: error{X}!?S };
fn bump(m: *M) error{X}!void {
    const p = &((try m.b) orelse return);
    p.n += 30;
}
pub fn main() u8 {
    var m: M = .{ .a = .{ .n = 1 }, .b = .{ .n = 2 } };
    blk: {
        const u = &(m.a orelse break :blk catch break :blk);
        u.n += 10;
    }
    bump(&m) catch return 8;
    var bad: u8 = 0;
    if ((m.a.? catch unreachable).n != 11) bad |= 1;
    if ((m.b catch unreachable).?.n != 32) bad |= 2;
    return bad;
}
"#,
        0,
    );
}

/// A comptime-known integer or float coerced to `comptime_int` or
/// `comptime_float` takes that type, so a type function's instance does not
/// depend on the type of its argument.
#[test]
fn a_number_coerced_to_a_comptime_type_takes_that_type() {
    run_zig_both(
        r#"
fn G(comptime n: comptime_int, comptime T: type) type {
    return struct { d: [n]T };
}
fn Of(comptime n: comptime_int) type {
    return @TypeOf(n);
}
fn OfF(comptime x: comptime_float) type {
    return @TypeOf(x);
}
pub fn main() u8 {
    const k: usize = 2;
    var bad: u8 = 0;
    if (G(2, f32) != G(k, f32)) bad |= 1;
    if (G(2, f32) != G(@as(u8, 2), f32)) bad |= 2;
    if (Of(k) != comptime_int or Of(@as(u128, 1 << 127)) != comptime_int) bad |= 4;
    if (OfF(@as(f32, 1.5)) != comptime_float) bad |= 8;
    return bad;
}
"#,
        0,
    );
}

/// A comptime call is memoized by its arguments coerced to the parameter
/// types, a pointer to a constant included: only an argument that reaches a
/// `comptime var` is evaluated anew.
#[test]
fn a_comptime_call_is_memoized_by_its_coerced_arguments() {
    run_zig_both(
        r#"
const P = struct { name: [:0]const u8 };
fn Args(comptime params: []const P) type {
    var names: [params.len][:0]const u8 = undefined;
    var types: [params.len]type = undefined;
    for (params, 0..) |p, i| {
        names[i] = p.name;
        types[i] = u32;
    }
    return @Struct(.auto, null, &names, &types, &@splat(.{}));
}
fn Count(comptime p: *const u32) type {
    return [p.*]u8;
}
const ps = [_]P{ .{ .name = "x" }, .{ .name = "y" } };
pub fn main() u8 {
    var bad: u8 = 0;
    if (Args(&ps) != Args(&ps)) bad |= 1;
    const sl: []const P = &ps;
    if (Args(sl) != Args(&ps)) bad |= 2;
    const a: Args(&ps) = .{ .x = 1, .y = 2 };
    if (a.x + a.y != 3) bad |= 4;
    comptime var n: u32 = 1;
    const A = Count(&n);
    n = 2;
    if (A == Count(&n) or @sizeOf(Count(&n)) != 2) bad |= 8;
    return bad;
}
"#,
        0,
    );
}

/// Zig coerces one struct type to another only tuple to tuple: a named or
/// untyped struct value of another type does not coerce, at run time or at
/// comptime. An untyped struct literal has one type for each evaluation that
/// gives its fields the same types and comptime values, named for its scope.
#[test]
fn a_struct_does_not_coerce_to_another_struct_type() {
    let errs = compile_errors(
        r#"
const S = struct { n: u32 };
const T = struct { n: u32 };
const g = .{ .n = 1 };
const k: S = g;
fn a() S {
    const t = .{ .n = 1 };
    return t;
}
fn b() ?S {
    const t: T = .{ .n = 1 };
    return t;
}
fn c(x: u32) error{X}!S {
    const t = .{ .n = x };
    return t;
}
pub fn main() void {
    _ = .{ a(), b(), c(1), k };
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(msgs.len(), 4, "{msgs:?}");
    for (m, (to, from)) in msgs.iter().zip([
        ("root.S", "root.g__struct_"),
        ("root.S", "root.a__struct_"),
        ("?root.S", "root.T"),
        ("error{X}!root.S", "root.c__struct_"),
    ]) {
        assert!(
            m.starts_with(&format!("expected type `{to}`, found `{from}")),
            "{msgs:?}"
        );
    }
    run_zig_both(
        r#"
const std = @import("std");
fn get() u32 {
    return 7;
}
fn same(comptime x: comptime_int) type {
    return @TypeOf(.{ .n = x });
}
pub fn main() u8 {
    const t = .{ .n = 1 };
    const r = .{ .n = get() };
    var bad: u8 = 0;
    if (!std.mem.startsWith(u8, @typeName(@TypeOf(t)), "root.main__struct_")) bad |= 1;
    if (t.n != 1 or r.n != 7) bad |= 2;
    if (same(1) != same(1) or same(1) == same(2)) bad |= 4;
    return bad;
}
"#,
        0,
    );
}

/// `.?` is a place: `&(x.? catch ...)` points into the optional's payload.
#[test]
fn the_address_of_an_unwrap_of_an_optional_payload_points_into_it() {
    run_zig_both(
        r#"
const S = struct { buf: [2]u32, len: usize };
const M = struct { u: ?(error{X}!S) };
fn get(m: *M) error{X}![]u32 {
    const us = &(m.u.? catch |err| return err);
    return us.buf[0..us.len];
}
pub fn main() u8 {
    var m: M = .{ .u = .{ .buf = .{ 1, 2 }, .len = 2 } };
    const s = get(&m) catch return 9;
    s[1] = 7;
    return @intCast((m.u.? catch unreachable).buf[1]);
}
"#,
        7,
    );
}

/// A prong's capture over an error set holds the prong's errors, and an
/// `else` capture the errors no other prong lists, so neither adds the
/// handled errors to an inferred error set.
#[test]
fn an_error_switch_capture_holds_only_its_prong_errors() {
    run_zig_both(
        r#"
const E = error{ A, B, C };
fn f(x: u8) E!void {
    return switch (x) {
        0 => error.A,
        1 => error.B,
        2 => error.C,
        else => {},
    };
}
fn g(x: u8) !void {
    f(x) catch |err| switch (err) {
        error.A => {},
        else => |e| return e,
    };
}
fn k(x: u8) !void {
    f(x) catch |err| switch (err) {
        error.A, error.B => |e| return e,
        error.C => {},
    };
}
fn h(x: u8) u8 {
    g(x) catch |err| switch (err) {
        error.B => return 1,
        error.C => return 2,
    };
    k(x) catch |err| switch (err) {
        error.A => return 3,
        error.B => return 4,
    };
    return 0;
}
pub fn main() u8 {
    return h(0) + h(1) * 10 + h(2) * 100;
}
"#,
        213,
    );
}

/// A tuple coerces to another tuple type field by field, as Zig's
/// `coerceTupleToTuple`; a comptime field takes only its own value, a
/// missing field must be one, and a longer tuple does not coerce.
#[test]
fn a_tuple_coerces_to_another_tuple_type_field_by_field() {
    run_zig_both(
        r#"
fn get(v: u8) u8 {
    return v;
}
pub fn main() u8 {
    const p = .{ get(1), get(2) };
    var q: struct { u64, u8 } = p;
    _ = &q;
    const c = .{ 7, get(3) };
    var r: struct { u32, u16 } = c;
    _ = &r;
    var bad: u8 = 0;
    if (q[0] != 1 or q[1] != 2) bad |= 1;
    if (r[0] != 7 or r[1] != 3) bad |= 2;
    return bad;
}
"#,
        0,
    );
    let errs = compile_errors(
        r#"
fn get(v: u8) u8 {
    return v;
}
fn a() struct { u8, u8 } {
    const t = .{ get(1), get(2), get(3) };
    return t;
}
fn b() struct { u8, u8 } {
    const u = .{get(1)};
    return u;
}
fn c() struct { comptime u8 = 2, u8 } {
    const v = .{ 1, get(2) };
    return v;
}
pub fn main() void {
    _ = .{ a(), b(), c() };
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(msgs.len(), 3, "{msgs:?}");
    assert!(
        msgs[0].starts_with("expected type `struct { u8, u8 }`"),
        "{msgs:?}"
    );
    assert_eq!(msgs[1], "missing tuple field: 1");
    assert_eq!(
        msgs[2],
        "value stored in comptime field does not match the default value of the field"
    );
}

/// A destructured `const` whose one store is comptime-known, with no
/// run-time control flow before it, is comptime-known: through a labeled
/// block's one `break` and the prong a comptime-known operand selects.
#[test]
fn a_destructured_const_from_a_comptime_known_store_is_comptime_known() {
    run_zig_both(
        r#"
const Sg = enum { signed, unsigned };
fn f(comptime s: Sg, x: u8) u8 {
    const a: u7, var fits: bool = switch (s) {
        .unsigned => blk: {
            const ok = x < 100;
            break :blk .{ 0, ok };
        },
        .signed => .{ @truncate(x), false },
    };
    switch (s) {
        .unsigned => comptime if (a != 0) unreachable,
        .signed => {},
    }
    const b: u8, const c: bool = .{ 5, x > 3 };
    comptime if (b != 5) unreachable;
    const d: u8, const e: bool = blk: {
        break :blk .{ 6, x > 3 };
    };
    comptime if (d != 6) unreachable;
    if (x == 7) fits = false;
    return @as(u8, a) + @intFromBool(fits) + @intFromBool(c) + d + @intFromBool(e);
}
pub fn main() u8 {
    return f(.unsigned, 7) + f(.signed, 9) * 10;
}
"#,
        178,
    );
}

/// An `extern "c"` function is imported from the target's C library, by
/// any name the bundled libc does not define.
#[test]
fn an_extern_c_function_is_a_c_library_import() {
    let src = r#"
extern "c" fn getppid() c_int;
pub fn main() u8 {
    return @intFromBool(getppid() < 0);
}
"#;
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile failed");
        let imported =
            (prog.dylibs.iter()).any(|d| d.bindings.iter().any(|b| b.local_name == "getppid"));
        assert!(imported, "{target:?}");
    }
}

/// The capture of an `inline` prong over a `bool` is comptime-known, as
/// over an integer or an enum.
#[test]
fn an_inline_prong_capture_over_a_bool_is_comptime_known() {
    run_zig_both(
        r#"
fn size(b: bool) usize {
    switch (b) {
        inline true, false => |is_64| {
            const T = if (is_64) u64 else u32;
            return @sizeOf(T);
        },
    }
}
fn both(b: bool) u8 {
    return switch (b) {
        inline else => |v| if (v) 10 else 20,
    };
}
pub fn main() u8 {
    return @intCast(size(true) + size(false) * 10 + both(true) + both(false));
}
"#,
        78,
    );
}

/// A run-time `if` or `switch` that merges two or more results of a
/// comptime-only type is an error, as in Zig; a result type, a run-time
/// peer, or one result with the other branches `noreturn`, leaves a
/// run-time value. A comptime-known operand of `*` gives the other none.
#[test]
fn a_comptime_only_value_does_not_depend_on_runtime_control_flow() {
    let errs = compile_errors(
        r#"
fn a(b: bool) usize {
    const T = if (b) u64 else u32;
    return @sizeOf(T);
}
fn c(b: bool) u8 {
    const x = if (b) 1 else 2;
    return x;
}
fn d(k: u8) usize {
    const T = switch (k) {
        0 => u8,
        else => u16,
    };
    return @sizeOf(T);
}
fn e(b: bool, x: u8) u8 {
    return x + if (b) 10 else 20;
}
fn g(b: bool) u8 {
    return 8 * if (b) 1 else 2;
}
pub fn main() void {
    _ = .{ a(true), c(true), d(0), e(true, 1), g(true) };
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let ct =
        |t: &str| format!("value with comptime-only type `{t}` depends on runtime control flow");
    assert_eq!(
        msgs,
        [
            ct("type"),
            ct("comptime_int"),
            ct("type"),
            ct("comptime_int"),
            ct("comptime_int")
        ]
    );
    run_zig_both(
        r#"
fn f(b: bool) u8 {
    const x: u8 = if (b) 1 else 2;
    const y = switch (b) {
        true => @as(u8, 3),
        false => 4,
    };
    return x + y + @as(u8, if (b) 10 else 20);
}
fn h(o: ?usize) usize {
    return @sizeOf(u16) * if (o) |l| 1 + l else 3;
}
pub fn main() u8 {
    return f(true) + f(false) + @as(u8, @intCast(h(4) + h(null)));
}
"#,
        56,
    );
}

/// A `return` whose operand, coerced to the error union, is a wrapped
/// payload or a constant holding no error runs no errdefer, which is then
/// not analyzed; a run-time choice of an error still runs it.
#[test]
fn a_return_known_to_hold_no_error_runs_no_errdefer() {
    run_zig_both(
        r#"
const E = error{ Other, Third };
var n: u8 = 0;
fn opt(s: []const u8) E!?[]const u8 {
    errdefer comptime unreachable;
    if (s.len == 9) return null;
    return s;
}
fn pick(x: bool) E!bool {
    errdefer n += 10;
    return if (x) x else error.Other;
}
pub fn main() u8 {
    const v = (opt("abc") catch return 1) orelse return 2;
    _ = pick(true) catch {};
    _ = pick(false) catch {};
    return @intCast(v.len + n);
}
"#,
        13,
    );
}

/// Peer pointers resolve to their lower alignment, stated when either
/// states one, a slice or a pointer to an array included, and with each
/// qualifier either has.
#[test]
fn peer_slices_keep_their_common_alignment_and_qualifiers() {
    run_zig_both(
        r#"
var buf: [64]u8 align(16) = undefined;
fn get(n: usize) []align(16) u8 {
    return buf[0..n];
}
fn f(n: usize) usize {
    const m: []align(16) const u8 = blk: {
        break :blk get(n);
    };
    return m.len;
}
pub fn main() u8 {
    var r: u8 = 0;
    const a: []align(16) u8 = get(3);
    const b: []align(16) const u8 = get(4);
    const c: []u8 = buf[1..2];
    if (@TypeOf(a, b) != []align(16) const u8) r |= 1;
    if (@TypeOf(a, c) != []align(1) u8) r |= 2;
    if (@TypeOf(a, &buf) != []align(16) u8) r |= 4;
    if (@TypeOf(b, @as(*align(16) volatile [64]u8, &buf)) != []align(16) const volatile u8) r |= 8;
    return r + @as(u8, @intCast(f(5)));
}
"#,
        5,
    );
}

/// `&f` of an `extern` function is the function's address, also when a
/// run-time choice selects it.
#[test]
fn the_address_of_an_extern_function_is_the_function() {
    run_zig_both(
        r#"
extern "c" fn strlen(s: [*:0]const u8) usize;
extern "c" fn abs(x: c_int) c_int;
fn pick(k: u8) *const fn ([*:0]const u8) callconv(.c) usize {
    return switch (k) {
        0 => &strlen,
        else => &strlen,
    };
}
pub fn main() u8 {
    const f = &strlen;
    const g = &abs;
    return @intCast(f("abcd") + pick(1)("xy") + @as(usize, @intCast(g(-3))));
}
"#,
        9,
    );
}

/// The peer type of two optionals is the optional of their children's
/// peer type.
#[test]
fn two_optionals_resolve_to_the_optional_of_their_peer() {
    run_zig_both(
        r#"
var zbuf = [_:0]u16{ 1, 2 };
fn o1(b: bool) ?[]const u16 {
    return if (b) &.{ 5, 6 } else null;
}
fn o2(b: bool) ?[:0]u16 {
    return if (b) zbuf[0..2 :0] else null;
}
pub fn main() u8 {
    var b = false;
    _ = &b;
    const x = if (b) o1(b) else o2(true);
    const t = if (b) .{o1(b)} else .{o2(true)};
    const n: ??u8 = 4;
    const y = if (b) n else @as(?u8, 5);
    var r: u8 = 0;
    if (@TypeOf(x) != ?[]const u16 or @TypeOf(t[0]) != ?[]const u16) r |= 1;
    if (@TypeOf(y) != ??u8) r |= 2;
    if (x.?.len != 2 or t[0].?[1] != 2) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A C pointer is the peer type of itself and `null` or an optional
/// pointer, so `p == null` compares its address with zero.
#[test]
fn a_c_pointer_is_its_own_peer_with_null_and_an_optional() {
    run_zig_both(
        r#"
fn isNull(p: [*c]c_int) bool {
    return p == null;
}
pub fn main() u8 {
    var x: c_int = 7;
    var p: [*c]c_int = null;
    var o: ?*c_int = &x;
    _ = &o;
    var r: u8 = 0;
    if (@TypeOf(p, null) != [*c]c_int or @TypeOf(o, p) != [*c]c_int) r |= 1;
    if (!isNull(p) or !(null == p) or p != null) r |= 2;
    p = &x;
    if (isNull(p) or p == null or !(p != null)) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A byte array coerced to a vector at comptime holds its bytes as lanes,
/// which element-wise operators then take.
#[test]
fn a_byte_array_coerces_to_a_vector_at_comptime() {
    run_zig_both(
        r#"
fn ascii(s: []const u8) bool {
    const Chunk = @Vector(4, u8);
    const chunk: Chunk = s[0..4].*;
    const mask: Chunk = @splat(0x80);
    return !@reduce(.Or, chunk & mask == mask);
}
fn widen(s: []const u8) [4]u16 {
    const Chunk = @Vector(4, u8);
    const chunk: Chunk = s[0..4].*;
    const w: @Vector(4, u16) = chunk;
    return w;
}
pub fn main() u8 {
    const a = comptime ascii("abcd");
    const b = comptime ascii("ab\xc3d");
    const w = comptime widen("abcd");
    var r: u8 = 0;
    if (!a) r |= 1;
    if (b) r |= 2;
    if (w[3] != 'd') r |= 4;
    return r;
}
"#,
        0,
    );
}

/// The length of an array place reached through fields, elements or a
/// pointer from a run-time local is comptime-known.
#[test]
fn the_length_of_an_array_place_is_comptime_known() {
    run_zig_both(
        r#"
const Space = struct { len: usize, data: [40:0]u16 };
fn f(x: u32) u32 {
    return x;
}
pub fn main() u8 {
    var s: Space = undefined;
    s.len = 0;
    var a: [10]u16 = undefined;
    _ = &a;
    const p = &s;
    return @intCast(f(a.len * 2) + f(s.data.len * 2) + f(p.data.len) - 100);
}
"#,
        40,
    );
}

/// `catch` of an error set takes its handler, as Zig's `is_non_err`
/// decides at compile time; a capture of the error is rejected.
#[test]
fn catch_of_an_error_set_takes_its_handler() {
    run_zig_both(
        r#"
const E = error{Unexpected};
var hits: u8 = 0;
fn unexpected(code: u32) E {
    hits += @intCast(code);
    return error.Unexpected;
}
pub fn main() u8 {
    switch (@as(u32, 3)) {
        0 => {},
        else => |c| unexpected(c) catch {},
    }
    const v: u8 = unexpected(4) catch 30;
    return hits + v;
}
"#,
        37,
    );
    let errs = compile_errors(
        r#"
fn unexpected() error{Unexpected} {
    return error.Unexpected;
}
pub fn main() void {
    unexpected() catch |e| {
        _ = e;
    };
}
"#,
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(
        errs[0].message.starts_with("expected error union type"),
        "{errs:?}"
    );
}

/// The right operand of `catch` or `orelse` takes the expression's result
/// type, not the payload's, and the two are peers: `null` makes an optional.
#[test]
fn catch_and_orelse_resolve_their_operands_as_peers() {
    run_zig_both(
        r#"
var words = [_]u32{ 1, 2, 3 };
fn take(i: usize) error{End}!*align(1) u32 {
    if (i >= words.len) return error.End;
    return &words[i];
}
pub fn main() u8 {
    var i: usize = 0;
    var sum: u32 = 0;
    while (take(i) catch null) |p| : (i += 1) sum += p.*;
    const q = take(9) catch null;
    if (q != null) sum += 100;
    return @intCast(sum);
}
"#,
        6,
    );
    run_zig_both(
        r#"
const Color = enum { red, green };
const P = struct {
    x: u8 = 1,
    y: u8 = 2,
    fn origin() P {
        return .{ .x = 0, .y = 0 };
    }
};
fn c(ok: bool) error{No}!Color {
    return if (ok) .green else error.No;
}
fn o(ok: bool) ?P {
    return if (ok) P{ .x = 5, .y = 6 } else null;
}
fn n(ok: bool) error{No}!u8 {
    return if (ok) 200 else error.No;
}
pub fn main() u8 {
    var r: u8 = 0;
    const a = c(false) catch .red;
    if (a != .red or @TypeOf(a) != Color) r |= 1;
    const b: P = o(false) orelse .{};
    if (b.x != 1) r |= 2;
    const e: P = o(false) orelse .origin();
    if (e.y != 0) r |= 4;
    const f = n(false) catch 7;
    if (f != 7 or @TypeOf(f) != u8) r |= 8;
    const g = o(true) orelse P{};
    if (g.x != 5) r |= 16;
    const h = n(false) catch |err| switch (err) {
        error.No => 9,
    };
    if (h != 9) r |= 32;
    return r;
}
"#,
        0,
    );
}

/// A run-time `switch` whose one value is a number literal, every other
/// prong `noreturn`, has that comptime-known value, as Zig's block with one
/// result: a `catch` handler of that form takes the payload's type.
#[test]
fn a_switch_with_one_literal_value_has_that_value() {
    run_zig_both(
        r#"
const E = error{ Missing, Bad };
fn addr(k: u8) E!u64 {
    return switch (k) {
        0 => error.Missing,
        1 => error.Bad,
        else => 1 << 40,
    };
}
fn base(k: u8) E!u64 {
    const b = addr(k) catch |err| switch (err) {
        error.Missing => 0,
        else => return err,
    };
    if (@TypeOf(b) != u64) @compileError("type");
    return b;
}
fn shifted(k: u8) u64 {
    const v = switch (k) {
        0 => 7,
        else => unreachable,
    };
    if (@TypeOf(v) != comptime_int) @compileError("type");
    return v << 61;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (shifted(0) != 7 << 61) r |= 8;
    if ((base(0) catch 9) != 0) r |= 1;
    if ((base(1) catch 9) != 9) r |= 2;
    if ((base(2) catch 9) != 1 << 40) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A labeled block or `switch` that a `break` with no operand leaves
/// completes with `{}`, also when its body ends in a `noreturn` statement:
/// the code after it runs.
#[test]
fn a_labeled_block_left_by_a_valueless_break_completes() {
    run_zig_both(
        r#"
var trace: u32 = 0;
fn endResize() void {
    trace += 100;
}
fn f(a: ?u32, b: ?u32, c: bool) u32 {
    var iters: u32 = 0;
    retry: while (true) {
        iters += 1;
        if (iters > 5) return 99;
        const first: ?u32, const prev: u32 = first: {
            const x = a orelse break :first .{ null, 0 };
            break :first .{ x, 1 };
        };
        _ = prev;
        resize: {
            const v = first orelse break :resize;
            defer endResize();
            if (v == 1) continue :retry;
        }
        from_free: {
            const fl = b orelse break :from_free;
            switch (c) {
                true => return fl,
                false => continue :retry,
            }
        }
        return 7;
    }
}
fn main0() u8 {
    var r: u8 = 0;
    if (f(null, null, true) != 7) r |= 1;
    if (f(null, 4, true) != 4) r |= 2;
    if (f(2, null, true) != 7) r |= 4;
    if (f(null, 4, false) != 99) r |= 8;
    return r;
}
fn sw(b: ?u32, c: u8) u32 {
    s: switch (c) {
        0 => {
            const x = b orelse break :s;
            return x;
        },
        else => return 5,
    }
    return 7;
}
fn lp(b: ?u32) u32 {
    l: while (true) {
        const x = b orelse break :l;
        return x;
    }
    return 7;
}
fn fr(b: ?u32) u32 {
    var i: u32 = 0;
    l: for (0..3) |_| {
        i += 1;
        const x = b orelse break :l;
        return x;
    }
    return 7 + i;
}
fn nested(b: ?u32, c: ?u32) u32 {
    outer: {
        inner: {
            const x = b orelse break :inner;
            const y = c orelse break :outer;
            return x + y;
        }
        return 3;
    }
    return 7;
}
fn main1() u8 {
    var r: u8 = 0;
    if (sw(null, 0) != 7 or sw(4, 0) != 4 or sw(null, 1) != 5) r |= 1;
    if (lp(null) != 7 or lp(4) != 4) r |= 2;
    if (fr(null) != 8 or fr(4) != 4) r |= 4;
    if (nested(null, 1) != 3 or nested(1, null) != 7 or nested(1, 2) != 3) r |= 8;
    return r;
}
pub fn main() u8 {
    return main0() | main1() << 4;
}
"#,
        0,
    );
}

/// `@atomicStore`, `@atomicRmw`, `@atomicLoad` and `@cmpxchgStrong` take a
/// packed struct by the integer its bits form, of the struct's width.
#[test]
fn atomic_operations_take_a_packed_struct_by_its_bits() {
    run_zig_both(
        r#"
const Size = packed struct(usize) {
    resizing: bool,
    _: @Int(.unsigned, @bitSizeOf(usize) - 1) = 0,
    fn toInt(size: Size) usize {
        var int = size;
        int.resizing = false;
        return @bitCast(int);
    }
};
const P32 = packed struct(u32) { lo: u8, hi: u24 };
const Pair = extern struct { p: P32, guard: u32 };
pub fn main() u8 {
    var r: u8 = 0;
    var s: Size = @bitCast(@as(usize, 96));
    const old = @atomicRmw(Size, &s, .Or, .{ .resizing = true }, .acquire);
    if (old.resizing or old.toInt() != 96) r |= 1;
    if (!s.resizing or s.toInt() != 96) r |= 2;
    @atomicStore(Size, &s, @bitCast(@as(usize, 200)), .release);
    if (s.resizing or s.toInt() != 200) r |= 4;
    var pair: Pair = .{ .p = @bitCast(@as(u32, 0)), .guard = 0x5a5a5a5a };
    @atomicStore(P32, &pair.p, .{ .lo = 1, .hi = 2 }, .seq_cst);
    if (@as(u32, @bitCast(pair.p)) != 0x201 or pair.guard != 0x5a5a5a5a) r |= 8;
    const l = @atomicLoad(P32, &pair.p, .seq_cst);
    if (l.lo != 1 or l.hi != 2) r |= 16;
    const want: P32 = .{ .lo = 1, .hi = 2 };
    if (@cmpxchgStrong(P32, &pair.p, want, .{ .lo = 3, .hi = 4 }, .seq_cst, .seq_cst) != null) r |= 32;
    if (pair.p.lo != 3 or pair.p.hi != 4 or pair.guard != 0x5a5a5a5a) r |= 64;
    if (@cmpxchgStrong(P32, &pair.p, want, want, .seq_cst, .seq_cst)) |o| {
        if (o.lo != 3) r |= 128;
    } else r |= 128;
    return r;
}
"#,
        0,
    );
}

/// `p[a..]` of a many-item or C pointer is the pointer `a` elements on, of
/// the same kind and sentinel; a sentinel it names must be the pointer's.
#[test]
fn slicing_a_many_item_pointer_without_an_end_advances_it() {
    run_zig_both(
        r#"
const H = extern struct { a: u32, b: u32, n: u32 };
fn tail(h: *H) []u8 {
    const raw: [*]u8 = @ptrCast(h);
    return raw[@sizeOf(H)..][0..h.n];
}
pub fn main() u8 {
    var buf align(4) = @as([12]u8, @splat(0)) ++ [_]u8{ 5, 6, 7, 8 };
    const h: *H = @ptrCast(&buf);
    h.n = 3;
    var r: u8 = 0;
    const p: [*]u8 = &buf;
    const q = p[2..];
    if (@TypeOf(q) != [*]u8) r |= 1;
    if (q[0..3][1] != 0) r |= 2;
    const t = tail(h);
    if (t.len != 3 or t[1] != 6) r |= 4;
    return r | more() << 3;
}
fn more() u8 {
    var buf = [_:0]u8{ 1, 2, 3, 4 };
    const p: [*:0]u8 = &buf;
    const q = p[1..];
    var r: u8 = 0;
    if (@TypeOf(q) != [*:0]u8) r |= 1;
    if (q[0] != 2 or q[3] != 0) r |= 2;
    const c: [*c]const u8 = &buf;
    const d = c[2..];
    if (@TypeOf(d) != [*c]const u8 or d[0] != 3) r |= 4;
    var ints = [_]u32{ 10, 20, 30 };
    const ip: [*]u32 = &ints;
    if (ip[2..][0] != 30) r |= 8;
    return r;
}
"#,
        0,
    );
    let errs = compile_errors(
        r#"
pub fn main() void {
    var buf = [_:0]u8{ 1, 2 };
    const p: [*:0]u8 = &buf;
    _ = p[1.. :1];
}
"#,
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(
        errs[0].message.starts_with("sentinel-terminated slicing"),
        "{errs:?}"
    );
}

/// The `std` module is analyzed whether or not the program refers to it, as
/// its comptime logic in `std.start` decides the entry point.
#[test]
fn std_is_analyzed_when_the_program_does_not_refer_to_it() {
    let mut graph = root_graph("pub fn main() u8 {\n    return 0;\n}\n").unwrap();
    let std_src = "comptime {\n    @compileError(\"std analyzed\");\n}\n";
    add_module(&mut graph, "std", "<std>", std_src, parse(std_src).unwrap());
    let errs = match compile_graph(graph, &CompileOptions::default()) {
        Ok(_) => panic!("std was not analyzed"),
        Err(errs) => errs,
    };
    assert!(errs.iter().any(|e| e.message == "std analyzed"), "{errs:?}");
}

/// `@ptrCast` of a single-item pointer to a slice has the length the
/// pointee's bytes hold, exactly: `*T` is one `T`, `*[N]E` is `N` `E`s.
#[test]
fn ptr_cast_of_a_single_item_pointer_to_a_slice_takes_its_length() {
    run_zig_both(
        r#"
const P = extern struct { a: u64, b: u64, c: u64 };
pub fn main() u8 {
    var p: P = .{ .a = 1, .b = 2, .c = 3 };
    var r: u8 = 0;
    const bytes: []u8 = @ptrCast(&p);
    if (bytes.len != 24) r |= 1;
    const words: []const u64 = @ptrCast(&p);
    if (words.len != 3 or words[2] != 3) r |= 2;
    var arr = [_]u16{ 1, 2, 3, 4 };
    const halves: []u32 = @ptrCast(&arr);
    if (halves.len != 2) r |= 4;
    const one: []u8 = @ptrCast(&arr[1]);
    if (one.len != 2) r |= 8;
    return r;
}
"#,
        0,
    );
    for (src, msg) in [
        (
            "pub fn main() void {\n    var a = [_]u8{ 1, 2, 3 };\n    const p: [*]u8 = &a;\n    const s: []u8 = @ptrCast(p);\n    _ = s;\n}\n",
            "cannot infer length of slice from many-item pointer",
        ),
        (
            "pub fn main() void {\n    var a = [_]u8{ 1, 2, 3 };\n    const s: []u16 = @ptrCast(&a);\n    _ = s;\n}\n",
            "type '[3]u8' does not divide exactly into destination elements",
        ),
    ] {
        let errs = compile_errors(src);
        assert_eq!(errs.len(), 1, "{errs:?}");
        assert_eq!(errs[0].message, msg, "{errs:?}");
    }
}

#[test]
fn pointer_arithmetic_narrows_explicit_alignment_by_the_byte_offset() {
    run_zig_both(
        r#"
fn check(n: usize) u8 {
    const p: [*]align(8) [3]u8 = @ptrFromInt(0x1000);
    const a = p + 4;
    const b = p - 8;
    const c = p + n;
    if (@typeInfo(@TypeOf(a)).pointer.attrs.@"align" != 4) return 1;
    if (@typeInfo(@TypeOf(b)).pointer.attrs.@"align" != 8) return 2;
    if (@typeInfo(@TypeOf(c)).pointer.attrs.@"align" != 1) return 3;
    return 42;
}
pub fn main() u8 {
    if (comptime check(1) != 42) return 4;
    return check(1);
}
"#,
        42,
    );
}

#[test]
fn converting_an_integer_to_a_c_pointer_keeps_the_source_load_width() {
    run_zig_both(
        r#"
const Pair = extern struct { addr: i32, next: i32 };
fn check(pair: *Pair) u8 {
    const p: [*c]u8 = pair.addr;
    if (p != 42 or pair.addr >= p + 1) return 1;
    return @intCast(@intFromPtr(p));
}
pub fn main() u8 {
    var pair: Pair = .{ .addr = 42, .next = 7 };
    return check(&pair);
}
"#,
        42,
    );
}

#[test]
fn a_comptime_pointer_cast_keeps_the_slice_length_and_address() {
    run_zig_both(
        r#"
fn check(comptime T: type, p: *const T) void {
    const s: []const T = @ptrCast(p);
    if (s.len != 1 or &s[0] != p) @compileError("single item");
    const b: []const u8 = @ptrCast(p);
    if (b.len != @sizeOf(T)) @compileError("byte count");
}
pub fn main() u8 {
    comptime check(u8, &42);
    comptime check(void, &{});
    comptime check(struct { x: u32 }, &.{ .x = 42 });
    const empty: *const anyopaque = &.{};
    const tuple: *const @TypeOf(.{}) = @ptrCast(@alignCast(empty));
    if (@TypeOf(tuple.*) != @TypeOf(.{})) return 1;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn a_comptime_pointer_cast_regroups_elements_without_a_byte_layout() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const a: [3][2]comptime_int = .{ .{ 1, 2 }, .{ 3, 4 }, .{ 5, 6 } };
    const middle: *const [3]comptime_int = @ptrCast(a[1..]);
    comptime {
        if (middle[0] != 3 or middle[2] != 5) @compileError("offset");
        var b = a;
        const p: *[2][3]comptime_int = @ptrCast(&b);
        p[0][2] = 42;
        if (b[1][0] != 42 or b[1][1] != 4) @compileError("alias");
        b[2][0] = 7;
        if (p[1][1] != 7) @compileError("read");
    }
    return 42;
}
"#,
        42,
    );
}

#[test]
fn a_comptime_pointer_cast_keeps_offsets_in_the_enclosing_allocation() {
    run_zig_both(
        r#"
pub fn main() u8 {
    comptime {
        var a: [3]u32 = .{ 1, 2, 3 };
        var p: [*]i32 = @ptrCast(&a[2]);
        p -= 2;
        p[2] = -1;
        if (a[2] != 0xffffffff) @compileError("write");
        const bytes: *align(4) [12]u8 = @ptrCast(&a);
        const q: *u32 = @ptrCast(bytes[4..8]);
        if (q != &a[1] or q == &a[0] or q.* != 2) @compileError("address");
        const Pair = extern struct { x: [2]u8, y: u8 };
        const pair: Pair = .{ .x = .{ 1, 2 }, .y = 42 };
        const data: [*c]const u8 = @ptrCast(&pair.x[0]);
        if (data[2] != 42) @compileError("field offset");
        var rows: [2][2]u8 = .{ .{ 1, 2 }, .{ 3, 4 } };
        const many: [*][2]u8 = @ptrCast(&rows[0]);
        const row: *[2]u8 = @ptrCast(&many[1]);
        const s: []u8 = row;
        if (s.len != 2 or s[1] != 4) @compileError("row");
    }
    return 42;
}
"#,
        42,
    );
}

#[test]
fn a_comptime_pointer_slice_keeps_its_qualifiers_and_sentinel() {
    run_zig_both(
        r#"
fn check() u8 {
    var buf: [2:0]u8 = .{ 1, 42 };
    const p: [*:0]u8 = &buf;
    const tail = p[1..];
    if (@TypeOf(tail) != [*:0]u8 or @TypeOf(p[1.. :0]) != [*:0]u8) return 1;
    var x: u8 = 1;
    const item = &x;
    item[0..1][0] = tail[0];
    const T = struct { items: [4]void };
    const a: T = .{ .items = undefined };
    if (@TypeOf(a.items[0..]) != *const [4]void) return 2;
    return x;
}
pub fn main() u8 {
    if (comptime check() != 42) return 3;
    return check();
}
"#,
        42,
    );
    let errors = compile_errors(
        r#"
pub fn main() u8 {
    const bad = comptime blk: {
        const ptr: [*:0]const u8 = "abc";
        break :blk ptr[1.. :1];
    };
    return bad[0];
}
"#,
    );
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("must match existing sentinel")),
        "{errors:?}"
    );
}

/// A slice with a sentinel coerces to the many-item pointer with that
/// sentinel and, when it is 0, to a C pointer: the slice's pointer, at a
/// call's argument as at a declaration.
#[test]
fn a_sentinel_slice_coerces_to_a_many_item_pointer() {
    run_zig_both(
        r#"
fn first(p: [*:0]const u8) u8 {
    return p[0];
}
fn second(p: [*c]const u8) u8 {
    return p[1];
}
pub fn main() u8 {
    var buf = [_:0]u8{ 'a', 'b', 'c' };
    const s: [:0]u8 = buf[1..];
    var r: u8 = 0;
    const p: [*:0]const u8 = s;
    if (p[0] != 'b') r |= 1;
    if (first(s) != 'b') r |= 2;
    if (second(s) != 'c') r |= 4;
    const f = first;
    if (f(s) != 'b') r |= 8;
    return r;
}
"#,
        0,
    );
    let errs = compile_errors(
        "fn f(p: [*]const u8) u8 {\n    return p[0];\n}\npub fn main() u8 {\n    var a = [_]u8{ 1, 2 };\n    const s: []u8 = &a;\n    return f(s);\n}\n",
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
}

/// `@intFromBool` of a vector of `bool` is the vector of `u1` of its lanes,
/// at run time and at comptime.
#[test]
fn int_from_bool_of_a_vector_converts_each_lane() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var n: @Vector(3, i32) = .{ -2, 0, 5 };
    _ = &n;
    const zero: @Vector(3, i32) = @splat(0);
    const b = @intFromBool(n > zero);
    var r: u8 = 0;
    if (@TypeOf(b) != @Vector(3, u1)) r |= 1;
    const pos: @Vector(3, i32) = @intCast(b);
    const neg: @Vector(3, i32) = @intCast(@intFromBool(n < zero));
    const s = pos - neg;
    if (s[0] != -1 or s[1] != 0 or s[2] != 1) r |= 2;
    const c = comptime @intFromBool(@Vector(3, bool){ true, false, true });
    if (@TypeOf(c) != @Vector(3, u1) or c[0] != 1 or c[1] != 0 or c[2] != 1) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A unary operator's operand has no result type: `-x` of a comptime
/// integer negates it before the result coerces.
#[test]
fn a_unary_operand_takes_no_result_type() {
    run_zig_both(
        r#"
inline fn minInt(comptime T: type) comptime_int {
    return -(1 << (@bitSizeOf(T) - 1));
}
fn k() comptime_int {
    return -5;
}
pub fn main() u8 {
    var r: u8 = 0;
    const a = @as(u32, -minInt(i32));
    if (a != 2147483648) r |= 1;
    const m = minInt(i8);
    const b: u8 = -m;
    if (b != 128) r |= 2;
    const c: u8 = -k();
    if (c != 5) r |= 4;
    const d: u8 = ~@as(u8, 0x0f);
    if (d != 0xf0) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// `@memmove` evaluates at comptime, overlapping ranges included.
#[test]
fn memmove_evaluates_at_comptime() {
    run_zig_both(
        r#"
fn shift() [5]u8 {
    var parts = [_]u8{ 1, 2, 3, 0, 0 };
    @memmove(parts[2..5], parts[0..3]);
    return parts;
}
pub fn main() u8 {
    const a = comptime shift();
    const b = shift();
    var r: u8 = 0;
    if (a[2] != 1 or a[3] != 2 or a[4] != 3) r |= 1;
    if (b[2] != 1 or b[3] != 2 or b[4] != 3) r |= 2;
    return r;
}
"#,
        0,
    );
}

/// A call whose result type is comptime-only runs at comptime, so a `const`
/// bound to it is comptime-known, whether or not the result type's fields
/// were resolved before the call.
#[test]
fn a_call_returning_a_comptime_only_struct_is_comptime_known() {
    run_zig_both(
        r#"
const Info = struct { name: [:0]const u8, type: type };
fn info(comptime T: type) Info {
    return .{ .name = "a", .type = T };
}
const Bare = struct { type: type };
fn bare(comptime T: type) Bare {
    return .{ .type = T };
}
pub fn main() u8 {
    const sf = info(u8);
    const b = bare(u16);
    var r: u8 = 0;
    if (comptime sf.type != u8) r |= 1;
    if (comptime b.type != u16) r |= 2;
    if (sf.name[0] != 'a') r |= 4;
    return r;
}
"#,
        0,
    );
}

/// Comptime `@memcpy` and `@memmove` copy as many elements as the
/// operands hold: a pointer to an array holds its type's length, not the
/// rest of the array it points into.
#[test]
fn comptime_memcpy_copies_the_operands_length() {
    run_zig_both(
        r#"
fn copy() [6]u8 {
    var buf: [6]u8 = "abcdef".*;
    var src: [6]u8 = "012345".*;
    _ = &src;
    @memcpy(buf[0..2], src[2..4]);
    return buf;
}
fn move() [10]u8 {
    var buf: [10]u8 = "0123456789".*;
    @memmove(buf[4..9], buf[2..7]);
    return buf;
}
pub fn main() u8 {
    const a = comptime copy();
    const b = comptime move();
    var r: u8 = 0;
    if (a[0] != '2' or a[1] != '3' or a[2] != 'c' or a[5] != 'f') r |= 1;
    if (b[4] != '2' or b[8] != '6' or b[9] != '9') r |= 2;
    return r;
}
"#,
        0,
    );
}

/// The numeric cast builtins convert a vector lane by lane at comptime, as
/// they do at run time.
#[test]
fn comptime_numeric_casts_convert_each_lane_of_a_vector() {
    run_zig_both(
        r#"
fn casts() u8 {
    const a: @Vector(3, i32) = .{ -2, 0, 300 };
    const b: @Vector(3, i64) = @intCast(a);
    const c: @Vector(3, u8) = @truncate(@as(@Vector(3, u32), @bitCast(a)));
    const d: @Vector(3, f32) = @floatFromInt(a);
    const e: @Vector(3, i16) = @intFromFloat(d);
    const f: @Vector(3, f64) = @floatCast(d);
    var r: u8 = 0;
    if (b[0] != -2 or b[2] != 300) r |= 1;
    if (c[0] != 0xfe or c[2] != 44) r |= 2;
    if (d[0] != -2.0 or d[2] != 300.0) r |= 4;
    if (e[0] != -2 or e[2] != 300) r |= 8;
    if (f[2] != 300.0) r |= 16;
    return r;
}
pub fn main() u8 {
    return casts() | comptime casts();
}
"#,
        0,
    );
}

/// A comptime write into a part of an aggregate that holds `undefined`
/// gives it elements the write reaches, as an undefined variable has.
#[test]
fn a_comptime_write_into_an_undefined_field_reaches_its_element() {
    run_zig_both(
        r#"
const Hasher = struct {
    buf: [8]u8,
    pair: struct { a: u16, b: u16 },
    len: u8,
    fn init() Hasher {
        return .{ .buf = undefined, .pair = undefined, .len = 0 };
    }
    fn put(d: *Hasher, b: []const u8) void {
        @memcpy(d.buf[d.len..][0..b.len], b);
        d.len += @intCast(b.len);
    }
};
fn run() u64 {
    var d = Hasher.init();
    d.put("abc");
    d.buf[d.len] = 0x80;
    @memset(d.buf[d.len + 1 ..], 0);
    d.pair.b = 7;
    const v: u64 = @bitCast(d.buf);
    return v + d.pair.b;
}
pub fn main() u8 {
    return if (comptime run() == run()) 0 else 1;
}
"#,
        0,
    );
}

/// A container type captures only the values it names: the same
/// expression is the same type wherever it is evaluated, as a parameter's
/// type through `@typeInfo` and at a call.
#[test]
fn a_container_type_captures_only_the_values_it_names() {
    run_zig_both(
        r#"
const S = struct {
    fn f(x: u8, p: struct { a: u32, b: u32 }) u32 {
        return x + p.a + p.b;
    }
};
fn Args(comptime F: type) type {
    const ps = @typeInfo(F).@"fn".param_types;
    var types: [ps.len]type = undefined;
    for (ps, &types) |p, *t| t.* = p.?;
    return @Tuple(&types);
}
fn call(comptime fun: anytype, args: Args(@TypeOf(fun))) u32 {
    return @call(.auto, fun, args);
}
fn Box(comptime n: u32) type {
    _ = n;
    return struct { v: u8 };
}
fn Sized(comptime n: u32) type {
    return struct { v: [n]u8 };
}
pub fn main() u8 {
    var r: u8 = 0;
    if (call(S.f, .{ 1, .{ .a = 2, .b = 3 } }) != 6) r |= 1;
    if (Box(1) != Box(2)) r |= 2;
    if (Sized(1) == Sized(2) or Sized(3) != Sized(3)) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// The operands of the type-constructing builtins are comptime
/// expressions: a call among them runs at comptime, and a run-time value
/// there is an error.
#[test]
fn type_constructor_operands_are_comptime() {
    run_zig_both(
        r#"
fn h(x: u16) !u16 {
    if (x > 100) return error.Big;
    return x * 2;
}
fn twice(x: u32) u32 {
    return x * 2;
}
fn a() !u8 {
    const N = @Int(.unsigned, try h(4));
    return @bitSizeOf(N);
}
pub fn main() u8 {
    var r: u8 = 0;
    if ((a() catch 0) != 8) r |= 1;
    const M = @Int(.signed, h(8) catch unreachable);
    if (@bitSizeOf(M) != 16) r |= 2;
    const V = @Vector(twice(2), u8);
    if (@typeInfo(V).vector.len != 4) r |= 4;
    return r;
}
"#,
        0,
    );
    let errs = compile_errors(
        "fn h(x: u16) u16 {\n    return x * 2;\n}\npub fn main() u8 {\n    const n = h(4);\n    return @bitSizeOf(@Int(.unsigned, n));\n}\n",
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message, "unable to resolve comptime value",
        "{errs:?}"
    );
}

/// A comptime pointer cast to another element type views the same bytes:
/// reads take them from the value it points into, and writes change it.
#[test]
fn a_comptime_pointer_cast_views_the_same_bytes() {
    run_zig_both(
        r#"
const Foo = packed struct { a: u4, b: u4 };
fn packedWrite() u8 {
    var foo: Foo = .{ .a = 0, .b = 0 };
    const p: [*]u8 = @ptrCast(@as(*[1]Foo, &foo));
    p[0] = 0x13;
    return @as(u8, foo.a) * 16 + foo.b;
}
fn wordsAsBytes() u32 {
    var h = [_]u32{ 0x04030201, 0x08070605 };
    const b = @as(*[8]u8, @ptrCast(&h)).*;
    return @as(u32, b[0]) + b[7];
}
fn sliceView() u8 {
    const w = [_]u16{ 0x0201, 0x0403 };
    const s: []const u16 = &w;
    const bytes: []const u8 = @ptrCast(s);
    return @as(u8, @intCast(bytes.len)) * 10 + bytes[1] + bytes[3];
}
fn aliasing() u32 {
    var x: u32 = 0;
    const b: *[4]u8 = @ptrCast(&x);
    b[1] = 2;
    x += 1;
    return @as(u32, b[0]) * 1000 + x;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime packedWrite() != 0x31 or packedWrite() != 0x31) r |= 1;
    if (comptime wordsAsBytes() != 9 or wordsAsBytes() != 9) r |= 2;
    if (comptime sliceView() != 46 or sliceView() != 46) r |= 4;
    if (comptime aliasing() != 1513 or aliasing() != 1513) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// `@fromBackingInt` gives its operand the destination's backing integer
/// as its result type.
#[test]
fn from_backing_int_operand_takes_the_backing_type() {
    run_zig_both(
        r#"
const E = enum(usize) { zero = 0, _ };
const P = packed struct(u16) { lo: u8, hi: u8 };
fn maxOf(comptime T: type) comptime_int {
    return (1 << @typeInfo(T).int.bits) - 1;
}
pub fn main() u8 {
    var r: u8 = 0;
    const e: E = @fromBackingInt(@intCast(maxOf(usize)));
    if (@intFromEnum(e) != maxOf(usize)) r |= 1;
    var w: u32 = 0x1234;
    _ = &w;
    const p: P = @fromBackingInt(@intCast(w));
    if (p.lo != 0x34 or p.hi != 0x12) r |= 2;
    const c: P = comptime @fromBackingInt(@intCast(0xabcd));
    if (c.hi != 0xab) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A comptime `@bitCast` to a type with one possible value gives that
/// value, even from an undefined operand.
#[test]
fn bitcast_to_a_one_value_type_gives_its_value() {
    run_zig_both(
        r#"
fn readZero() u0 {
    var bytes: [0]u8 = undefined;
    _ = &bytes;
    const x: u0 = @bitCast(bytes);
    const y: u0 = @truncate(x);
    return y;
}
const Unit = struct { a: u0, b: void };
fn unit() Unit {
    const v: [0]u8 = undefined;
    return @bitCast(v);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime readZero() != 0 or readZero() != 0) r |= 1;
    if (comptime unit().a != 0) r |= 2;
    return r;
}
"#,
        0,
    );
}

/// A comptime `@bitCast` between types of equal bit size converts even
/// when their ABI sizes differ.
#[test]
fn comptime_bitcast_matches_bit_sizes() {
    run_zig_both(
        r#"
fn toInt(v: u8) u40 {
    var b: [5]u8 = undefined;
    for (&b, 0..) |*x, i| x.* = v + @as(u8, @intCast(i));
    return @bitCast(b);
}
fn toBytes(x: u40) [5]u8 {
    return @bitCast(x);
}
fn signed() i33 {
    const u: u33 = 0x1ffffffff;
    return @bitCast(u);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime toInt(1) != 0x0504030201 or toInt(1) != 0x0504030201) r |= 1;
    if ((comptime toBytes(0x0a04030201))[4] != 10) r |= 2;
    if (comptime signed() != -1 or signed() != -1) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// Slicing a comptime constant array of integers wider than a byte keeps
/// its elements.
#[test]
fn slicing_a_comptime_constant_keeps_wide_elements() {
    run_zig_both(
        r#"
const E = enum(i4) { a = -2, c = 6, b = 4 };
fn values() [3]comptime_int {
    var v = @typeInfo(E).@"enum".field_values[0..3].*;
    _ = &v;
    return v;
}
pub fn main() u8 {
    var r: u8 = 0;
    const v = comptime values();
    if (v[0] != -2 or v[1] != 6 or v[2] != 4) r |= 1;
    const s = comptime @typeInfo(E).@"enum".field_values[1..];
    if (s.len != 2 or s[0] != 6) r |= 2;
    return r;
}
"#,
        0,
    );
}

/// The largest value of `u127` is a value of the type: an `@intCast` to it
/// is accepted and a switch whose ranges end there covers the type.
#[test]
fn the_largest_u127_value_fits_the_type() {
    run_zig_both(
        r#"
const max = (1 << 127) - 1;
fn classify(x: u127) u8 {
    return switch (x) {
        0 => 0,
        1...max - 1 => 1,
        max => 2,
    };
}
const E = enum(u127) { a = 0, _ };
pub fn main() u8 {
    var r: u8 = 0;
    const b: u127 = @intCast(@as(u128, max));
    if (b != max) r |= 1;
    var v: u127 = max;
    _ = &v;
    if (classify(v) != 2 or classify(0) != 0) r |= 2;
    const e: E = @enumFromInt(max);
    if (@intFromEnum(e) != max) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A run-time `switch` on an integer wider than 64 bits compares all of
/// its bits against each item and range.
#[test]
fn a_switch_on_a_wide_integer_compares_all_its_bits() {
    run_zig_both(
        r#"
fn unsignedWide(x: u128) u8 {
    return switch (x) {
        0 => 0,
        5 => 1,
        1 << 64 => 2,
        (1 << 64) + 1...(1 << 100) => 3,
        else => 4,
    };
}
fn signedWide(x: i100) u8 {
    return switch (x) {
        -(1 << 80)...-1 => 1,
        0 => 0,
        else => 2,
    };
}
const E = enum(u128) { small = 1, big = 1 << 90 };
fn tag(e: E) u8 {
    return switch (e) {
        .small => 1,
        .big => 2,
    };
}
pub fn main() u8 {
    var v: [5]u128 = .{ 0, 5, 1 << 64, 1 << 70, (1 << 100) + 1 };
    _ = &v;
    var r: u8 = 0;
    for (v, 0..) |x, i| {
        if (unsignedWide(x) != i) r |= 1;
    }
    var s: i100 = -(1 << 70);
    _ = &s;
    if (signedWide(s) != 1 or signedWide(-s) != 2) r |= 2;
    var e: E = .big;
    _ = &e;
    if (tag(e) != 2) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// An enum whose backing integer is wider than 64 bits keeps all of its
/// bits: through a call, `@intFromEnum`, `@enumFromInt`, `==` and
/// `@tagName`.
#[test]
fn an_enum_wider_than_64_bits_keeps_all_its_bits() {
    run_zig_both(
        r#"
const E = enum(u128) { small = 1, big = 1 << 90 };
const S = enum(i100) { neg = -(1 << 80), zero = 0 };
fn pass(e: E) E {
    return e;
}
fn eql(a: []const u8, b: []const u8) bool {
    if (a.len != b.len) return false;
    for (a, b) |x, y| if (x != y) return false;
    return true;
}
pub fn main() u8 {
    var r: u8 = 0;
    var e: E = .big;
    _ = &e;
    const i = @intFromEnum(pass(e));
    if (i != 1 << 90) r |= 1;
    const back: E = @enumFromInt(i);
    if (back != .big or back == .small) r |= 2;
    var s: S = .neg;
    _ = &s;
    if (!eql(@tagName(s), "neg") or !eql(@tagName(e), "big")) r |= 4;
    if (@intFromEnum(s) != -(1 << 80)) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// A comptime `@bitCast` of an integer wider than 128 bits keeps all of
/// its bytes, in both directions and for negative values.
#[test]
fn comptime_bitcast_of_a_wide_integer_keeps_its_bytes() {
    run_zig_both(
        r#"
const x: u256 = 48439561293906451759052585252797914202762949526041747995844080717082404635286;
fn toBytes(v: u256) [32]u8 {
    return @bitCast(v);
}
fn fromBytes(b: [32]u8) u256 {
    return @bitCast(b);
}
fn negative() [25]u8 {
    const v: i200 = -2;
    return @bitCast(v);
}
pub fn main() u8 {
    var r: u8 = 0;
    const b = comptime toBytes(x);
    if (b[0] != 0x96 or b[31] != 0x6b) r |= 1;
    if (comptime fromBytes(toBytes(x)) != x) r |= 2;
    if ((comptime toBytes(1 << 200))[25] != 1) r |= 4;
    const n = comptime negative();
    if (n[0] != 0xfe or n[24] != 0xff) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// A `noinline` function stays out of line at `-O`: `@returnAddress()` in
/// it is its own call site's.
#[test]
#[cfg(feature = "std")]
fn a_noinline_function_stays_out_of_line() {
    let src = r#"
noinline fn ra() usize {
    return @returnAddress();
}
pub fn main() u8 {
    const a = ra();
    const b = ra();
    return if (a != 0 and b != 0 and a != b) 42 else 1;
}
"#;
    assert_eq!(run_zig_opt(src), 42);
}

/// `@frameAddress()` is the frame of the function it appears in: non-zero,
/// the same throughout one call, and another one in a function it calls.
#[test]
fn frame_address_is_the_current_functions_frame() {
    run_zig_both(
        r#"
noinline fn inner() usize {
    return @frameAddress();
}
noinline fn outer() u8 {
    const here = @frameAddress();
    const callee = inner();
    if (here == 0 or callee == 0) return 1;
    if (here != @frameAddress()) return 2;
    return if (callee != here) 42 else 3;
}
pub fn main() u8 {
    return outer();
}
"#,
        42,
    );
}

/// The caller widens a `u32` call result: at `-O` the callee leaves the
/// return register's bits above the value as they fall.
#[test]
#[cfg(feature = "std")]
fn a_sub_word_call_result_is_widened_by_the_caller() {
    let src = r#"
fn f(a: ?u32, b: ?u32) u32 {
    const first: ?u32, const prev: u32 = first: {
        const x = a orelse break :first .{ null, 0 };
        break :first .{ x, 1 };
    };
    _ = prev;
    if (first) |v| {
        if (v == 1) return 5;
    }
    const fl = b orelse return 7;
    return fl;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (f(null, 4) != 4) r |= 2;
    if (f(1, null) != 5) r |= 4;
    return r;
}
"#;
    assert_eq!(run_zig_opt(src), 0);
}

/// A `packed struct` of 24 bytes returned from a call the inliner splices
/// keeps every byte.
#[test]
#[cfg(feature = "std")]
fn a_packed_struct_wider_than_16_bytes_returns_whole() {
    let src = r#"
const P = packed struct { a: u64, b: u64, c: u64 };
fn mk(x: u64) P {
    return .{ .a = x, .b = x + 1, .c = x + 2 };
}
pub fn main() u8 {
    var x: u64 = 5;
    _ = &x;
    const p = mk(x);
    return @intCast(p.c);
}
"#;
    assert_eq!(run_zig_opt(src), 7);
}

/// Comptime integer division builtins are exact on a `u128` at or above
/// 2^127 and on operands outside the `i128` range.
#[test]
fn comptime_integer_division_is_exact_past_the_i128_encoding() {
    run_zig_both(
        r#"
const s: i256 = -0x1_0000_0000_0000_0000_0000_0000_0000_0005;
const t: i256 = 0x1234_5678_9abc;
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime @divTrunc(@as(u128, 1 << 127), 3) != 56713727820156410577229101238628035242) r |= 1;
    if (comptime @rem(@as(u128, 1 << 127) + 1, 3) != 0) r |= 2;
    if (comptime @divFloor(s, t) != -17000519338331462644531201) r |= 4;
    if (comptime @rem(s, t) != -644513529861) r |= 8;
    if (comptime @mod(s, t) != 19371484814007) r |= 16;
    if (comptime @divCeil(s, t) != -17000519338331462644531200) r |= 32;
    return r;
}
"#,
        0,
    );
}

/// Comptime `~` and the bit builtins cover integers wider than 128 bits.
#[test]
fn comptime_bit_operations_cover_integers_wider_than_128_bits() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime ~@as(u256, 5) != (1 << 256) - 6) r |= 1;
    if (comptime @bitReverse(@as(u256, 1)) != 1 << 255) r |= 2;
    if (comptime @byteSwap(@as(u256, 0xab)) != 0xab << 248) r |= 4;
    if (comptime @clz(@as(u256, 1) << 200) != 55) r |= 8;
    if (comptime @ctz(@as(u256, 1) << 200) != 200) r |= 16;
    if (comptime @popCount(~@as(u256, 0)) != 256) r |= 32;
    if (comptime @bitReverse(@as(u130, 1)) != 1 << 129) r |= 64;
    return r;
}
"#,
        0,
    );
}

/// Run-time arithmetic, bitwise, shift, comparison, division and bit
/// builtins on integers wider than 128 bits agree with comptime.
#[test]
fn run_time_integers_wider_than_128_bits_compute_as_at_comptime() {
    run_zig_both(
        r#"
const P = struct { a: u256, b: i256 };
fn ops(x: u256, y: u256, s: i256, t: i256) [24]u256 {
    return .{
        x + y,            x -% y,          x *% y,          x / y,
        x % y,            x << 7,          x >> 70,         x & y,
        x | y,            x ^ y,           ~x,              @intFromBool(x < y),
        @bitCast(@divFloor(s, t)), @bitCast(@mod(s, t)), @bitCast(@divTrunc(s, t)), @bitCast(@rem(s, t)),
        @clz(x),          @ctz(y),          @popCount(x),    @byteSwap(x),
        @bitReverse(y),   @bitCast(s >> 100), @as(u256, @intCast(@as(u64, @truncate(x)))), @bitCast(-%s),
    };
}
fn pass(p: P) P {
    return .{ .a = p.a *% 3, .b = p.b - 1 };
}
pub fn main() u8 {
    const x: u256 = 0x1234_5678_9abc_def0_0fed_cba9_8765_4321_1111_2222_3333_4444_5555_6666_7777_8888;
    const y: u256 = 0x0000_0000_0000_0001_ffff_ffff_ffff_ffff_0000_0000_0000_0003;
    const s: i256 = -0x1_0000_0000_0000_0000_0000_0000_0000_0005;
    const t: i256 = 0x1234_5678_9abc;
    const want = comptime ops(x, y, s, t);
    var vx = x;
    var vy = y;
    var vs = s;
    var vt = t;
    _ = .{ &vx, &vy, &vs, &vt };
    const got = ops(vx, vy, vs, vt);
    var r: u8 = 0;
    for (want, got) |w, g| {
        if (w != g) r |= 1;
    }
    var p: P = .{ .a = vx, .b = vs };
    p = pass(p);
    if (p.a != x *% 3 or p.b != s - 1) r |= 2;
    const ov = @addWithOverflow(vx, ~@as(u256, 0));
    if (ov[1] != 1 or ov[0] != x - 1) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A `comptime_int` outside the `i128` range, or a `u128`-range one,
/// coerces to a run-time integer type wider than 128 bits exactly.
#[test]
fn a_wide_comptime_int_coerces_to_a_run_time_type() {
    run_zig_both(
        r#"
const n = 115792089237316195423570985008687907852837564279074904382605163141518161494337;
fn id(comptime T: type, x: T) T {
    return x;
}
pub fn main() u8 {
    var r: u8 = 0;
    const xs = [_]u256{ 1, n - 1, (1 << 128) - 1 };
    var i: usize = 1;
    _ = &i;
    if (xs[i] != n - 1) r |= 1;
    if (id(i333, -(1 << 332)) != -(1 << 332)) r |= 2;
    if (id(u256, ~@as(u256, 0)) != (1 << 256) - 1) r |= 4;
    var w: i256 = -(1 << 200);
    _ = &w;
    if (-w != 1 << 200) r |= 8;
    i = 2;
    if (xs[i] >> 127 != 1 or xs[i] >> 128 != 0) r |= 16;
    if (id(u256, 340282366920938463463374607431768211455) >> 128 != 0) r |= 32;
    return r;
}
"#,
        0,
    );
}

/// Integers of widths that are not a multiple of 64 wrap, extend and shift
/// within their own width, and `@truncate` takes the low bits.
#[test]
fn wide_integers_of_odd_widths_keep_their_width() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var r: u8 = 0;
    var a: u129 = (1 << 129) - 1;
    _ = &a;
    a +%= 1;
    if (a != 0) r |= 1;
    var s: i64 = -3;
    _ = &s;
    const w: i200 = s;
    if (w >> 150 != -1 or @as(u200, @bitCast(w)) != (1 << 200) - 3) r |= 2;
    var x: u200 = 1;
    _ = &x;
    if (x << 199 != 1 << 199 or (x << 199) >> 198 != 2) r |= 4;
    var k: u256 = 1 << 200;
    _ = &k;
    const t: u8 = @truncate(k + 0xab);
    if (t != 0xab) r |= 8;
    var m: i256 = -1;
    _ = &m;
    if (@as(i256, @intCast(@as(i8, -1))) != m or m > 0 or !(m < 1 << 200)) r |= 16;
    // A u200 permits shifts through 199. Shift a set bit out of the
    // top of the last word without using an invalid shift count.
    const ov = @shlWithOverflow(x + x, 199);
    if (ov[1] != 1 or ov[0] != 0) r |= 32;
    return r;
}
"#,
        0,
    );
}

/// `@floatFromInt` of an integer wider than 64 bits rounds to the nearest
/// `f64` or `f32`, ties to even, and `@intFromFloat` to one truncates.
#[test]
fn float_conversions_of_wide_integers_round_and_truncate() {
    run_zig_both(
        r#"
fn f64of(x: anytype) f64 {
    return @floatFromInt(x);
}
fn f32of(x: anytype) f32 {
    return @floatFromInt(x);
}
pub fn main() u8 {
    var r: u16 = 0;
    var a: u128 = ((1 << 53) + 1) << 20;
    var b: u128 = (((1 << 53) + 1) << 20) + 1;
    var c: u256 = (1 << 200) + (1 << 147) + 1;
    var d: i128 = -(1 << 90);
    var e: u256 = ((1 << 24) + 1) << 40;
    var f: u256 = (1 << 256) - 1;
    _ = .{ &a, &b, &c, &d, &e, &f };
    if (f64of(a) != 0x1p73) r |= 1;
    if (f64of(b) != 0x1.0000000000001p73) r |= 2;
    if (f64of(c) != 0x1.0000000000001p200) r |= 4;
    if (f64of(d) != -0x1p90) r |= 8;
    if (f32of(e) != 0x1p64) r |= 16;
    if (f64of(f) != 0x1p256) r |= 32;
    var g: f64 = 0x1.fffffffffffffp+127;
    var h: f64 = -0x1.8p+200;
    var k: f32 = 0x1.fffffep+100;
    var m: f64 = -2.75;
    _ = .{ &g, &h, &k, &m };
    if (@as(u128, @intFromFloat(g)) != 0xfffffffffffff8 << 72) r |= 64;
    if (@as(i256, @intFromFloat(h)) != -(3 << 199)) r |= 128;
    if (@as(u200, @intFromFloat(k)) != 0xffffff << 77) r |= 256;
    if (@as(i130, @intFromFloat(m)) != -2) r |= 512;
    return @intCast(@popCount(r));
}
"#,
        0,
    );
}

/// `@abs` of an unsigned integer, scalar or vector, is the integer itself,
/// including a `u64` with its top bit set.
#[test]
fn abs_of_an_unsigned_integer_is_the_integer() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var v: u64 = 0xc590000000000000;
    var y: u8 = 0xc5;
    var q: u128 = 1 << 127;
    var vv: @Vector(2, u64) = .{ 0xc590000000000000, 5 };
    var s: @Vector(2, i64) = .{ -3, 4 };
    _ = .{ &v, &y, &q, &vv, &s };
    var r: u8 = 0;
    if (@abs(v) != 0xc590000000000000) r |= 1;
    if (@abs(y) != 0xc5 or @abs(q) != 1 << 127) r |= 2;
    const a = @abs(vv);
    if (a[0] != 0xc590000000000000 or a[1] != 5) r |= 4;
    const b = @abs(s);
    if (b[0] != 3 or b[1] != 4) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// A declaration reached through a single-item pointer to a type is the
/// type's own, at run time and at comptime.
#[test]
fn a_declaration_is_reached_through_a_pointer_to_a_type() {
    run_zig_both(
        r#"
const A = struct {
    const K = 3;
    fn get() u8 {
        return 4;
    }
};
const B = struct {
    const K = 5;
    fn get() u8 {
        return 6;
    }
};
fn use(comptime t: anytype) u8 {
    return t.K + t.get();
}
fn k(comptime t: anytype) comptime_int {
    return t.K * 2;
}
const x = k(&A);
pub fn main() u8 {
    const p = &A;
    const direct: u8 = p.K;
    var r: u8 = 0;
    if (use(&A) != 7 or use(&B) != 11) r |= 1;
    if (direct != 3) r |= 2;
    if (x != 6 or comptime k(&B) != 10) r |= 4;
    const tables = if (direct == 3) &A else &B;
    if (tables.K != 3) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// A comparison that every value of the integer operand's type decides is
/// comptime-known: the branch it rules out is not analyzed, and the operands
/// are still evaluated.
#[test]
fn a_comparison_the_operand_type_decides_is_comptime_known() {
    run_zig_both(
        r#"
var g: u8 = 0;
fn f() u8 {
    g += 1;
    return g;
}
fn pick(comptime T: type, x: T) T {
    if (x == -1) return -1;
    return x;
}
fn nonneg(x: u8) u8 {
    if (x < 0) @compileError("unsigned");
    return x;
}
fn one(comptime T: type, x: T) ?u8 {
    if (x == 0) return null;
    const y = x - 1;
    _ = y;
    return 1;
}
pub fn main() u8 {
    var v: u8 = 3;
    var z: u0 = 0;
    var s: i8 = -5;
    _ = .{ &v, &z, &s };
    var r: u8 = 0;
    if (pick(u8, v) != 3 or pick(i8, s) != -5 or nonneg(v) != 3) r |= 1;
    if (one(u0, z) != null) r |= 2;
    if (f() == 300) r |= 4;
    if (f() != 300 and g == 2) {} else r |= 8;
    if (v >= 0 and v <= 255) {} else r |= 16;
    if (s < -128 or s > 127) r |= 32;
    const k = f() > 255 or f() == 4;
    if (!k or g != 4) r |= 64;
    return r;
}
"#,
        0,
    );
}

/// A comptime `for`, and an `inline for`, over a slice with comptime-known
/// bounds take the slice's length, not the rest of the array it points into.
#[test]
fn a_comptime_loop_over_a_bounded_slice_takes_its_length() {
    run_zig_both(
        r#"
const tbl = [8]u8{ 1, 2, 3, 4, 5, 6, 7, 8 };
fn count() usize {
    var buf: [8]u8 = .{ 1, 2, 3, 4, 5, 6, 7, 8 };
    var n: usize = 0;
    for (buf[2..4]) |_| n += 1;
    const s = buf[2..4];
    var sum: usize = 0;
    for (s) |x| sum += x;
    const p: [*]align(1) const u32 = @ptrCast(&buf);
    for (p[0..1]) |_| n += 10;
    return n * 1000 + sum * 10 + s.*.len;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime count() != 12072) r |= 1;
    var n: usize = 0;
    inline for (tbl[5..7]) |x| n += x;
    if (n != 13) r |= 2;
    return r;
}
"#,
        0,
    );
}

/// A comptime `@ptrCast` of a pointer to an array element, to a many-item
/// pointer or a pointer to an array, reaches the elements that follow it.
#[test]
fn a_comptime_cast_element_pointer_reaches_the_following_elements() {
    run_zig_both(
        r#"
inline fn offsetPtr(ptr: [*]const u8, offset: usize) [*]const u8 {
    return @as([*]const u8, @ptrCast(&ptr[offset]));
}
fn fetch32(ptr: [*]const u8, offset: usize) u32 {
    return @bitCast(offsetPtr(ptr, offset)[0..4].*);
}
fn probe(k: u8) u32 {
    var buf: [8]u8 = undefined;
    for (0..8) |i| buf[i] = @intCast(i + 1);
    const str: []const u8 = buf[0..6];
    const m: [*]const u8 = @ptrCast(&str[1]);
    return switch (k) {
        0 => m[0],
        1 => m[2],
        2 => m[0..4].*[3],
        3 => fetch32(str.ptr, 0),
        4 => fetch32(str.ptr, 2),
        else => @as(*const [4]u8, @ptrCast(&str[2])).*[0],
    };
}
pub fn main() u8 {
    var r: u8 = 0;
    const want = [_]u32{ 2, 4, 5, 0x04030201, 0x06050403, 3 };
    inline for (want, 0..) |w, k| {
        if (comptime probe(k) != w) r |= 1 << k;
        if (probe(k) != w) r |= 64;
    }
    return r;
}
"#,
        0,
    );
}

/// A labeled block's one `break` of a constant gives the block the constant,
/// of its comptime-only type; merged `break`s take the result type.
#[test]
fn a_labeled_block_yields_the_constant_of_its_one_break() {
    run_zig_both(
        r#"
fn get(c: bool) ?u8 {
    return if (c) 3 else null;
}
fn id(x: u8) u8 {
    return x;
}
fn width(args: anytype) usize {
    comptime var cnt: usize = 0;
    const w = blk: {
        cnt += 1;
        break :blk @field(args, "1");
    };
    const o: ?usize = w;
    return (o orelse 0) + cnt;
}
fn one(c: bool) u8 {
    const v = blk: {
        if (c) break :blk 5;
        return 1;
    };
    return v + 1;
}
fn two(c: bool) i64 {
    const v: i64 = blk: {
        if (c) break :blk 7;
        break :blk 9;
    };
    return v;
}
fn merged(c: bool) u16 {
    const v = blk: {
        _ = id(get(c) orelse break :blk @as(u8, 1));
        break :blk @as(u16, 300);
    };
    return v;
}
pub fn main() u8 {
    var a: usize = 5;
    var c = true;
    _ = .{ &a, &c };
    var r: u8 = 0;
    if (width(.{ a, 16 }) != 17) r |= 1;
    if (one(c) != 6 or one(!c) != 1) r |= 2;
    if (two(c) != 7 or two(!c) != 9) r |= 4;
    if (merged(c) != 300 or merged(!c) != 1) r |= 8;
    const f = blk: {
        var t: u8 = 0;
        t += 1;
        break :blk 2.5;
    };
    if (@TypeOf(f) != comptime_float or f != 2.5) r |= 16;
    return r;
}
"#,
        0,
    );
}

/// A run-time `if`, `switch` or labeled block whose one result is a comptime
/// number yields that number after its control flow, as Zig's block with
/// one merge does, at any depth.
#[test]
fn a_branch_with_one_constant_result_yields_the_constant() {
    run_zig_both(
        r#"
const E = error{ EndOfStream, ReadFailed };
fn rd(k: u8) E!usize {
    return switch (k) {
        0 => error.EndOfStream,
        1 => error.ReadFailed,
        else => k,
    };
}
fn read(n: usize, k: u8) E!usize {
    return n + (rd(k) catch |err| switch (err) {
        error.EndOfStream => if (n == 0) return error.EndOfStream else 0,
        error.ReadFailed => |e| return e,
    });
}
fn prong(n: usize, k: u8) usize {
    return n + switch (k) {
        0 => if (n == 0) return 1 else 0,
        else => return 2,
    };
}
fn local(n: usize, k: u8) u8 {
    const v = if (k == 0) return 1 else 4;
    const w = switch (k) {
        1 => return 2,
        else => blk: {
            if (n == 0) return 3;
            break :blk if (n == 1) return 4 else 5;
        },
    };
    return v + w;
}
fn index(comptime K: type, p: [*]const K, q: [*]const K) usize {
    const idx = if (@sizeOf(K) > 0) p - q else 0;
    return idx;
}
pub fn main() u8 {
    var r: u8 = 0;
    if ((read(5, 0) catch 99) != 5 or (read(5, 7) catch 99) != 12) r |= 1;
    if (read(0, 0) != error.EndOfStream or read(5, 1) != error.ReadFailed) r |= 2;
    if (prong(5, 0) != 5 or prong(0, 0) != 1 or prong(5, 3) != 2) r |= 4;
    if (local(5, 0) != 1 or local(5, 1) != 2 or local(0, 2) != 3) r |= 8;
    if (local(1, 2) != 4 or local(5, 2) != 9) r |= 16;
    const a = [_]u16{ 1, 2, 3 };
    const z = [_]void{ {}, {} };
    if (index(u16, a[2..].ptr, &a) != 2 or index(void, z[1..].ptr, &z) != 0) r |= 32;
    return r;
}
"#,
        0,
    );
}

/// The operands of an arithmetic operator have no result type: they
/// resolve as peers, and a `comptime_int` shifted by a comptime-known amount
/// stays comptime-known.
#[test]
fn arithmetic_operands_resolve_as_peers() {
    run_zig_both(
        r#"
const N: usize = 256;
const D: u32 = 13;
fn size(comptime g: u8) usize {
    return ((g + 1) * N) / 8;
}
fn round(a: u32) u32 {
    var a0 = a & ((1 << D) - 1);
    a0 +%= @as(u32, @bitCast(@as(i32, @bitCast(a0)) >> 31)) & (1 << D);
    return a0;
}
fn mix(x: f32, y: f64) f64 {
    return x * y;
}
fn wide(x: u8, y: u16) u16 {
    return x + y;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (size(17) != 576) r |= 1;
    var x: u32 = 0x12345;
    _ = &x;
    if (round(x) != 0x345) r |= 2;
    if (mix(1.5, 0.1) != @as(f64, 1.5) * 0.1) r |= 4;
    if (wide(200, 300) != 500) r |= 8;
    return r;
}
"#,
        0,
    );
    let errs = compile_errors(
        r#"
fn sh(n: u5) u32 {
    return 1 << n;
}
pub fn main() void {
    _ = sh(3);
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        ["LHS of shift must be a fixed-width integer type, or RHS must be comptime-known"]
    );
}

/// A float literal of type `f32` or `f16` holds a value of that type, so a
/// coercion to a wider float keeps the rounded value.
#[test]
fn a_narrow_float_literal_is_rounded_to_its_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var r: u8 = 0;
    const a: f32 = 0.1;
    const b: f64 = a;
    if (b == 0.1) r |= 1;
    if (@as(f64, @as(f32, 0.1)) == 0.1) r |= 2;
    if (@as(f64, 0.1) * @as(f32, 0.1) == @as(f64, 0.1) * 0.1) r |= 4;
    const c: f32 = 1.0 / 3.0;
    if (@as(f64, c) * 3 == 1.0) r |= 8;
    const d: f32 = 16777216;
    if (@as(f64, d) + 1 != 16777217) r |= 16;
    var e: f32 = 0.1;
    _ = &e;
    if (e * @as(f64, 0.1) != @as(f64, 0.1) * @as(f32, 0.1)) r |= 32;
    var g: f16 = 0.1;
    _ = &g;
    const k = @as(f64, 1) * @as(f16, 0.1);
    if (@as(f64, g) != k or k != 0.0999755859375) r |= 64;
    return r;
}
"#,
        0,
    );
}

/// Vector operands of different element types resolve as peers element by
/// element; a scalar beside a vector is an error, as in Zig.
#[test]
fn vector_operands_resolve_as_peers() {
    run_zig_both(
        r#"
const order = [_]u8{ 3, 0, 1, 2 };
fn f(a: @Vector(4, bool)) u16 {
    const m: @Vector(4, u16) = comptime blk: {
        var x: [4]u16 = undefined;
        for (order, 0..) |i, n| {
            x[i] = n + 299;
        }
        break :blk x;
    };
    return @reduce(.Max, @intFromBool(a) * m);
}
fn g(a: @Vector(2, f32), b: @Vector(2, f64)) f64 {
    return @reduce(.Add, a * b);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (f(.{ true, false, true, false }) != 302) r |= 1;
    if (f(.{ false, true, false, false }) != 301) r |= 2;
    if (g(.{ 1.5, 0.1 }, .{ 2, 0.1 }) != 3 + @as(f64, 0.1) * @as(f32, 0.1)) r |= 4;
    return r;
}
"#,
        0,
    );
    let mixed = "mixed scalar and vector operands: `@Vector(2, u8)` and `comptime_int`";
    for value in ["v * 3", "@reduce(.And, v == 2)"] {
        let errs = compile_errors(&format!(
            "pub fn main() u8 {{\n    var v: @Vector(2, u8) = .{{ 1, 2 }};\n    _ = &v;\n    \
             const w = {value};\n    _ = w;\n    return 0;\n}}\n"
        ));
        let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(msgs, [mixed], "{value}");
    }
}

/// A `catch`, `orelse`, `switch` or labeled block with a run-time result
/// type coerces each result to it instead of resolving them as peers.
#[test]
fn a_merge_takes_its_result_type() {
    run_zig_both(
        r#"
var b = [_]bool{ true, false };
fn get(f: bool) error{A}![]bool {
    return if (f) error.A else &b;
}
fn opt(f: bool) ?[]bool {
    return if (f) null else &b;
}
fn small(f: bool) ?u8 {
    return if (f) null else 200;
}
pub fn main() u8 {
    var k = true;
    _ = &k;
    var r: u8 = 0;
    const s1: []bool = get(k) catch &.{};
    const s2: []bool = opt(k) orelse &.{};
    const s3: []bool = switch (k) {
        true => &.{},
        false => &b,
    };
    const s4: []bool = blk: {
        if (k) break :blk &.{};
        break :blk &b;
    };
    if (s1.len + s2.len + s3.len + s4.len != 0) r |= 1;
    const t1: []bool = get(!k) catch &.{};
    const t2: []bool = opt(!k) orelse &.{};
    t1[1] = true;
    if (!t2[1] or t1.len != 2) r |= 2;
    const w: u16 = small(!k) orelse 1000;
    const x: u16 = small(k) orelse 1000;
    if (w != 200 or x != 1000) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// The peer type of two arrays of one length and element type keeps a
/// sentinel only when both have it.
#[test]
fn array_peers_keep_only_a_shared_sentinel() {
    run_zig_both(
        r#"
fn same(comptime A: type, comptime B: type) bool {
    return A == B;
}
pub fn main() u8 {
    var r: u8 = 0;
    var a: [3]u8 = "foo".*;
    _ = &a;
    const T = @TypeOf("foo".*, a);
    if (!same(T, [3]u8)) r |= 1;
    if (!same(@TypeOf("foo".*, "bar".*), [3:0]u8)) r |= 2;
    const z: [3:1]u8 = .{ 1, 2, 3 };
    if (!same(@TypeOf("foo".*, z), [3]u8)) r |= 4;
    var k = true;
    _ = &k;
    const m = if (k) "abc".* else a;
    if (!same(@TypeOf(m), [3]u8) or m[2] != 'c') r |= 8;
    return r;
}
"#,
        0,
    );
}

/// An `if` or `switch` on a comptime-known condition is comptime-known
/// when the branch it takes is, whatever the other branches read.
#[test]
fn an_untaken_branch_does_not_keep_a_branch_from_comptime() {
    run_zig_both(
        r#"
fn Fit(comptime v: comptime_int) type {
    return if (v < 256) u8 else u16;
}
fn width(a: anytype, b: anytype) u16 {
    const N = switch (@TypeOf(a, b)) {
        comptime_int => Fit(@max(a, b)),
        else => |T| T,
    };
    if (@typeInfo(N) != .int) @compileError("not an integer");
    return @bitSizeOf(N);
}
fn pick(a: anytype) u16 {
    const N = if (@TypeOf(a) == comptime_int) Fit(a) else @TypeOf(a);
    return @bitSizeOf(N);
}
pub fn main() u8 {
    var x: u32 = 5;
    _ = &x;
    var r: u8 = 0;
    if (width(x, 7) != 32 or width(3, 300) != 16 or width(3, 4) != 8) r |= 1;
    if (pick(x) != 32 or pick(1000) != 16) r |= 2;
    return r;
}
"#,
        0,
    );
}

/// `@abs`, and a float math builtin, of a comptime-known operand is
/// comptime-known at any width; `@abs` gives its operand no result type.
#[test]
fn abs_of_a_comptime_known_operand_is_comptime_known() {
    run_zig_both(
        r#"
fn limbs(comptime scalar: comptime_int) usize {
    const w_value = @abs(scalar);
    var n: usize = 0;
    comptime var v = w_value;
    inline while (v != 0) : (v >>= 64) n += 1;
    return n;
}
fn same(comptime A: type, comptime B: type) bool {
    return A == B;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (limbs(-(1 << 200)) != 4 or limbs(1 << 64) != 2 or limbs(-5) != 1) r |= 1;
    const m = @abs(@as(i8, -128));
    if (!same(@TypeOf(m), u8) or m != 128) r |= 2;
    const x: u8 = @abs(-5);
    var y: i16 = -300;
    _ = &y;
    if (x != 5 or @abs(y) != 300 or !same(@TypeOf(@abs(y)), u16)) r |= 4;
    const v = @abs(@Vector(2, i8){ -3, 4 });
    if (!same(@TypeOf(v), @Vector(2, u8)) or v[0] != 3 or v[1] != 4) r |= 8;
    if (!same(@TypeOf(@sqrt(4.0)), comptime_float) or @sqrt(4.0) != 2) r |= 16;
    if (@abs(-(1 << 130)) != 1 << 130) r |= 32;
    var vi: @Vector(2, i8) = .{ -128, 4 };
    _ = &vi;
    const va = @abs(vi);
    if (!same(@TypeOf(va), @Vector(2, u8)) or va[0] != 128 or va[1] != 4) r |= 64;
    return r;
}
"#,
        0,
    );
}

/// A destructuring declaration's element types reach the tuple literals in
/// the branches of an `if` or `switch` and in `break` operands, as Zig's
/// `destructure` result location does.
#[test]
fn destructuring_element_types_reach_branch_tuples() {
    run_zig_both(
        r#"
const E = enum { a, b, c };
fn count(k: bool, n: u8) u8 {
    const fields, const skipped: [3]bool = if (k) b: {
        break :b .{ @as(u8, 3), @splat(false) };
    } else b: {
        var fields: u8 = 3;
        var skipped: [3]bool = @splat(false);
        for (&skipped, 0..) |*s, i| {
            if (i < n) {
                s.* = true;
                fields -= 1;
            }
        }
        break :b .{ fields, skipped };
    };
    return fields + @as(u8, @intFromBool(skipped[2])) * 10;
}
fn pick(e: E) u8 {
    const x, const y: [2]u8 = switch (e) {
        .a => .{ @as(u8, 1), @splat(7) },
        .b => .{ @as(u8, 2), .{ 3, 4 } },
        .c => if (@intFromEnum(e) > 0) .{ @as(u8, 5), @splat(1) } else .{ @as(u8, 6), @splat(2) },
    };
    return x + y[0] + y[1];
}
fn label(e: E, m: []const u8) u8 {
    const len, const tag: E = done: switch (e) {
        .a => {
            if (m.len == 0) break :done .{ 0, .a };
            break :done .{ m.len - 1, @enumFromInt(m[m.len - 1]) };
        },
        else => break :done .{ m.len, e },
    };
    return @as(u8, @intCast(len)) * 10 + @intFromEnum(tag);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (count(true, 2) != 3 or count(false, 2) != 1 or count(false, 3) != 10) r |= 1;
    if (pick(.a) != 15 or pick(.b) != 9 or pick(.c) != 7) r |= 2;
    if (label(.a, &.{ 7, 2 }) != 12 or label(.a, "") != 0 or label(.c, "xyz") != 32) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// The overflow and division builtins resolve their operands as peers; an
/// exact shift's operand has no result type and its amount a `Log2Int`.
#[test]
fn arithmetic_builtin_operands_resolve_as_peers() {
    run_zig_both(
        r#"
fn same(comptime A: type, comptime B: type) bool {
    return A == B;
}
fn rotl(x: u64, r: anytype) u64 {
    const ar: u6 = @intCast(@mod(r, @typeInfo(u64).int.bits));
    return x << ar | x >> 1 +% ~ar;
}
pub fn main() u8 {
    var r: u8 = 0;
    var x: u8 = 1;
    _ = &x;
    // Overflow arithmetic resolves its operands as peers.
    const s = @addWithOverflow(255, x);
    if (!same(@TypeOf(s[0]), u8) or s[0] != 0 or s[1] != 1) r |= 1;
    var w: u16 = 300;
    _ = &w;
    const t = @subWithOverflow(x, w);
    if (!same(@TypeOf(t[0]), u16) or t[0] != 65237 or t[1] != 1) r |= 2;
    const u = @shlWithOverflow(x, 7);
    if (!same(@TypeOf(u[0]), u8) or u[0] != 128 or u[1] != 0) r |= 4;
    // Division builtins resolve their operands as peers.
    var k: u6 = 1;
    _ = &k;
    if (rotl(0x8000_0000_0000_0000, k) != 1) r |= 8;
    if (!same(@TypeOf(@mod(k, @as(u16, 64))), u16)) r |= 16;
    const m: u8 = @mod(300, 7);
    const q: u8 = @divFloor(-600, -3);
    if (m != 6 or q != 200) r |= 32;
    if (@divTrunc(1 << 100, 1 << 98) != 4 or !same(@TypeOf(@rem(7, 3)), comptime_int)) r |= 64;
    // The operand of an exact shift has no result type.
    const h: u8 = @shrExact(256, 1);
    if (h != 128 or @shlExact(1 << 70, 2) != 1 << 72) r |= 128;
    return r;
}
"#,
        0,
    );
}

/// A pointer to a tuple coerced to a slice at comptime points to the
/// tuple's elements as an array of the slice's element type.
#[test]
fn a_tuple_pointer_coerces_to_a_slice_of_its_elements() {
    run_zig_both(
        r#"
fn sumLen(comptime pairs: anytype) usize {
    var keys: [pairs.len][]const u8 = undefined;
    for (pairs, 0..) |kv, i| keys[i] = kv.@"0";
    var n: usize = 0;
    for (keys) |k| n += k.len;
    return n;
}
fn keyByte(comptime kv: anytype, i: usize) u8 {
    const k: []const u8 = kv.@"0";
    return k[i];
}
fn varTupleSlice() usize {
    var t = .{ 4, 5, 6 };
    _ = &t;
    const s: []const u16 = &t;
    return s.len * 1000 + s[2];
}
const kvs = .{
    .{ &.{ 0x2A, 0x86, 0x48 }, 1 },
    .{ &.{ 0x2B, 0x65, 0x70, 0x71, 0x72 }, 2 },
    .{ &.{0x2B}, 3 },
};
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime sumLen(kvs) != 9) r |= 1;
    if (comptime keyByte(kvs[0], 1) != 0x86) r |= 2;
    if (comptime keyByte(kvs[1], 4) != 0x72) r |= 4;
    if (comptime varTupleSlice() != 3 * 1000 + 6) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// A branch a comptime-known condition or operand takes that reads a
/// run-time element is analyzed at run time, not read at index 0.
#[test]
fn a_taken_branch_that_reads_a_run_time_value_is_not_folded() {
    run_zig_both(
        r#"
fn pick(i: usize) u8 {
    const params = [_]u8{ 5, 7 };
    var r: u8 = 0;
    if (if (true) params[i] == 5 else false) r |= 1;
    if (switch (2) {
        2 => params[i] == 5,
        else => false,
    }) r |= 2;
    const v = if (true) params[i] else 0;
    if (v != 7) r |= 4;
    const w = switch (@as(u8, 1)) {
        0 => 0,
        else => params[i],
    };
    if (w != 7) r |= 8;
    return r;
}
pub fn main() u8 {
    var i: usize = 1;
    _ = &i;
    return pick(i);
}
"#,
        0,
    );
}

/// `and` and `or` decided by a comptime-known right operand are
/// comptime-known, as Zig's `zirBoolBr` makes them; the left operand runs.
#[test]
fn a_deciding_comptime_operand_makes_and_or_comptime_known() {
    run_zig_both(
        r#"
fn pick(init: bool, p: *const u8, q: *u8) u8 {
    const new = b: {
        if (init and !@typeInfo(@TypeOf(p)).pointer.attrs.@"const") break :b p;
        break :b q;
    };
    new.* += 1;
    return new.*;
}
fn width(init: bool) u8 {
    const T = if (init or true) u16 else u8;
    return @sizeOf(T);
}
var calls: u8 = 0;
fn tick(v: bool) bool {
    calls += 1;
    return v;
}
fn effects(init: bool) u8 {
    const c = tick(init) or true;
    const d = tick(init) and false;
    return @as(u8, @intFromBool(c)) + @as(u8, @intFromBool(d)) * 2 + calls * 4;
}
fn widths(init: bool) u8 {
    const c = init or true;
    const T = if (c) u16 else u8;
    const U = if (true or init) u32 else u8;
    const V = if (init and false) u16 else u8;
    return @sizeOf(T) + @sizeOf(U) + @sizeOf(V);
}
pub fn main() u8 {
    var r: u8 = 0;
    var init = true;
    _ = &init;
    var a: u8 = 1;
    var b: u8 = 10;
    _ = &a;
    if (pick(init, &a, &b) != 11) r |= 1;
    if (width(init) != 2) r |= 2;
    if (effects(init) != 1 + 8) r |= 4;
    if (widths(init) != 2 + 4 + 1) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// A store to a comptime field is checked at comptime: the field's own
/// value is accepted and changes nothing.
#[test]
fn a_store_of_its_value_to_a_comptime_field_is_accepted() {
    run_zig_both(
        r#"
const Vec2 = struct { x: f32, comptime y: f32 = 1.5 };
const Pair = struct { u8, comptime u8 = 7 };
fn fill(out: anytype) void {
    @field(out, "x") = 2.5;
    @field(out, "y") = 1.5;
}
fn fillTuple(out: anytype) void {
    out.*[0] = 3;
    @field(out.*, "1") = 7;
    out[1] = 7;
}
pub fn main() u8 {
    var r: u8 = 0;
    var v: Vec2 = undefined;
    fill(&v);
    v.y = 1.5;
    if (v.x != 2.5 or v.y != 1.5) r |= 1;
    var p: Pair = undefined;
    fillTuple(&p);
    if (p[0] != 3 or p[1] != 7) r |= 2;
    return r;
}
"#,
        0,
    );
}

/// A store to a comptime field of another value, or of a run-time one, is
/// an error.
#[test]
fn a_store_of_another_value_to_a_comptime_field_is_an_error() {
    let vec2 = "const Vec2 = struct { x: f32, comptime y: f32 = 1.5 };\n";
    let other = "value stored in comptime field does not match the default value of the field";
    let runtime = "unable to resolve comptime value";
    for (body, want) in [
        ("var w: Vec2 = undefined;\n    w.y = 2.5;", other),
        (
            "var w: Vec2 = undefined;\n    var k: f32 = 1.5;\n    _ = &k;\n    w.y = k;",
            runtime,
        ),
    ] {
        let errs = compile_errors(&format!(
            "{vec2}pub fn main() u8 {{\n    {body}\n    return 0;\n}}\n"
        ));
        let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(msgs, [want]);
    }
}

/// A loop with an `else` takes the peer type of its `break` operands and the
/// `else` value: a literal operand takes the `else` value's type. An inline
/// loop that ends at a `break` leaves its `else` unanalyzed.
#[test]
fn a_literal_break_of_a_loop_with_else_takes_the_else_type() {
    run_zig_both(
        r#"
fn useSize(n: usize) usize {
    return n * 2;
}
fn f(xs: []const usize, lim: usize) usize {
    var i: usize = 0;
    var l = lim;
    const v = while (i < xs.len) {
        if (xs[i] > l) break 1;
        l -= xs[i];
        i += 1;
    } else blk: {
        const q = l / 2;
        break :blk q;
    };
    if (@TypeOf(v) != usize) return 1000;
    return useSize(v);
}
fn g(xs: []const usize, k: usize) usize {
    const v = for (xs) |x| {
        if (x == k) break 1;
    } else k * 3;
    if (@TypeOf(v) != usize) return 1000;
    return useSize(v);
}
fn h(comptime xs: []const u8, k: u8) u8 {
    const v = inline for (xs) |x| {
        if (x == k) break 2;
    } else k;
    if (@TypeOf(v) != u8) return 200;
    return v;
}
fn hw(k: u8) u8 {
    comptime var i = 0;
    const v = inline while (i < 3) : (i += 1) {
        if (i == k) break 4;
    } else k;
    if (@TypeOf(v) != u8) return 200;
    return v;
}
fn ia(k: u8) u8 {
    comptime var i = 0;
    const v: u8 = inline while (i < 3) : (i += 1) {
        if (i == 1) break 4;
        if (i == k) break 6;
    } else 9;
    return v;
}
fn ib() i32 {
    var v: i32 = inline for (.{ 1, 2, 3 }) |x| {
        if (x == 2) break x * 10;
    } else 0;
    _ = &v;
    return v;
}
fn ic() u8 {
    const v = inline for (.{ 1, 2, 3 }) |x| {
        if (x == 2) break x * 10;
    } else 0;
    return @intCast(v + 1);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (f(&.{ 1, 2 }, 2) != 2) r |= 1;
    if (f(&.{ 1, 2 }, 9) != 6) r |= 2;
    if (g(&.{ 1, 2 }, 2) != 2 or g(&.{ 1, 2 }, 5) != 30) r |= 4;
    if (h(&.{ 1, 2 }, 2) != 2 or h(&.{ 1, 2 }, 9) != 9) r |= 8;
    if (hw(1) != 4 or hw(7) != 7) r |= 16;
    if (ia(0) != 6 or ia(2) != 4 or ib() != 20 or ic() != 21) r |= 32;
    return r;
}
"#,
        0,
    );
}

/// A loop whose one merge is its `else` value, when nothing breaks out of
/// it, or its one `break` operand, when it does not complete, has that
/// value, comptime-known, as Zig's block with one merge.
#[test]
fn a_loop_with_one_merge_yields_its_comptime_value() {
    run_zig_both(
        r#"
var rt: u32 = 0;
var n: usize = 3;
fn w() u32 {
    rt = 0;
    const x = while (rt < 9) : (rt += 1) {} else 4;
    if (@TypeOf(x) != comptime_int) return 100;
    const arr: [x]u8 = @splat(1);
    return @as(u32, arr.len) + rt;
}
fn f() u32 {
    const x = for (0..n) |_| {} else 4;
    if (@TypeOf(x) != comptime_int) return 100;
    return x;
}
fn wb() u32 {
    rt = 0;
    const x = while (rt < 9) : (rt += 1) {
        if (rt == 5) break 7;
    } else unreachable;
    if (@TypeOf(x) != comptime_int) return 100;
    return x + rt;
}
fn fb() u32 {
    const x = for (0..n) |i| {
        if (i == 1) break 7;
    } else unreachable;
    if (@TypeOf(x) != comptime_int) return 100;
    return x;
}
fn iw() u32 {
    comptime var i = 0;
    const x = inline while (i < 2) : (i += 1) {} else 4;
    if (@TypeOf(x) != comptime_int) return 100;
    return x;
}
fn ifr() u32 {
    const x = inline for (.{ 1, 2 }) |v| {
        if (v == 9) break 7;
    } else 4;
    if (@TypeOf(x) != comptime_int) return 100;
    return x;
}
fn fl() u32 {
    rt = 0;
    const x = while (rt < 9) : (rt += 1) {} else 1.5;
    if (@TypeOf(x) != comptime_float) return 100;
    return @intFromFloat(x * 2.0);
}
fn side() u32 {
    rt = 0;
    const x = while (rt < 9) : (rt += 1) {} else blk: {
        rt += 100;
        break :blk 4;
    };
    if (@TypeOf(x) != comptime_int) return 100;
    return x + rt;
}
fn ret() u32 {
    rt = 0;
    const x = while (rt < 9) : (rt += 1) {
        if (rt == 5) break 7;
    } else return 50;
    if (@TypeOf(x) != comptime_int) return 100;
    return x;
}
pub fn main() u8 {
    const s = w() + f() + wb() + fb() + iw() + ifr() + fl() + side() + ret();
    return @intCast(s);
}
"#,
        167,
    );
}

/// An inline loop that a `break` with a comptime number operand ends, its
/// one merge, has that operand as its comptime-known value.
#[test]
fn a_break_that_ends_an_inline_loop_gives_its_comptime_value() {
    run_zig_both(
        r#"
fn take(x: u8) u8 {
    return x;
}
fn a(k: u8) u8 {
    comptime var i = 0;
    const v = inline while (i < 4) : (i += 1) {
        if (i == 2) break i * 3;
    } else 0;
    const arr: [v]u8 = @splat(k);
    return take(v) + arr[v - 1];
}
fn b(cond: bool) u8 {
    const v = inline for (.{ 1, 2 }) |x| {
        if (x == 2) {
            if (cond) break 5;
            return 1;
        }
    } else 0;
    return take(v);
}
fn wa() u8 {
    comptime var i = 0;
    const v = inline while (i < 3) : (i += 1) {
        if (i == 1) break 4;
    } else 9;
    return take(v);
}
fn wb() u8 {
    const v = inline for (.{ 1, 2, 3 }) |x| {
        if (x == 2) break x * 10;
    } else 0;
    return take(v);
}
fn c(xs: []const u8, k: u8) u8 {
    const v = for (xs) |x| {
        if (x == k) break x;
    } else unreachable;
    return v;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (a(7) != 13) r |= 1;
    if (b(true) != 5 or b(false) != 1) r |= 2;
    if (wa() != 4 or wb() != 20) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// A block's or loop's one `break` whose operand is a known number or
/// `bool` gives a comptime-known value, as Zig yields a comptime-known
/// sole merge after its block.
#[test]
fn a_known_value_that_is_a_blocks_one_merge_is_comptime_known() {
    run_zig_both(
        r#"
fn e(c: bool) u8 {
    const idx = blk: {
        if (c) break :blk @as(usize, 1);
        return 9;
    };
    return idx;
}
fn d(comptime T: type) u8 {
    const idx = inline for (.{ u8, u16, T }, 0..) |U, i| {
        if (U == T) break i;
    } else @compileError("absent");
    return idx;
}
fn w(c: bool) u8 {
    var n: u8 = 0;
    const v = while (true) {
        n += 1;
        if (c or n == 3) break 5;
    };
    const arr: [v]u8 = @splat(n);
    return arr[4] * 10 + v;
}
fn t(c: bool) u8 {
    var n: u8 = 1;
    const ok = blk: {
        n += 1;
        if (c) break :blk true;
        return n;
    };
    if (!ok) @compileError("ok is comptime-known true");
    return n;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (e(true) != 1 or e(false) != 9) r |= 1;
    if (d(u16) != 1 or d(u32) != 2) r |= 2;
    if (w(true) != 15 or w(false) != 35) r |= 4;
    if (t(true) != 2 or t(false) != 2) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// `++` of a tuple and an indexable operand is an array of that operand's
/// element type, a tuple's `comptime` fields included; two tuples give a
/// tuple.
#[test]
fn a_tuple_concatenated_with_an_array_is_an_array() {
    run_zig_both(
        r#"
fn int(comptime T: type, x: T) [@sizeOf(T)]u8 {
    var b: [@sizeOf(T)]u8 = undefined;
    var i: usize = 0;
    while (i < @sizeOf(T)) : (i += 1) b[i] = @truncate(x >> @intCast(8 * (@sizeOf(T) - 1 - i)));
    return b;
}
pub fn main() u8 {
    var n: u16 = 0x0102;
    _ = &n;
    const buf = .{@as(u8, 7)} ++ int(u16, n) ++ [_]u8{ 9, 10 };
    if (@TypeOf(buf) != [5]u8) return 100;
    const s = buf[0 .. buf.len - 1];
    const t = [_]u8{ 1, 2 } ++ .{ 3, 4 };
    if (@TypeOf(t) != [4]u8) return 101;
    var x: u8 = 5;
    _ = &x;
    const rt = .{ x, 3 };
    const u = rt ++ [_]u8{4};
    if (@TypeOf(u) != [3]u8 or u[0] != 5 or u[1] != 3 or u[2] != 4) return 102;
    const v = rt ++ .{ x, true };
    if (@typeInfo(@TypeOf(v)) != .@"struct" or v.len != 4 or v[2] != 5 or !v[3]) return 103;
    var a: [2:0]u8 = .{ 'a', 'b' };
    _ = &a;
    const z = a ++ .{x};
    if (@TypeOf(z) != [3:0]u8 or z[2] != 5 or z[3] != 0) return 104;
    const m = rt ++ rt;
    if (@typeInfo(@TypeOf(m)) != .@"struct" or m.len != 4 or m[2] != 5 or m[3] != 3) return 105;
    return s[0] + s[1] + s[2] + s[3] - 19 + t[3] - 4;
}
"#,
        0,
    );
}

/// An explicit ABI alignment is part of a pointer type. A coercion uses
/// the effective alignment of each pointer, including nested pointers.
#[test]
fn an_explicit_pointer_alignment_survives_type_interning() {
    run_zig_both(
        r#"
fn Aligned(comptime T: type, comptime a: ?usize) type {
    return *align(if (a) |x| x else @alignOf(T)) T;
}
const S = struct { a: u64, b: u8 };
const Node = struct { next: ?*align(64) const @This() };
pub fn main() u8 {
    if (*align(1) [3]u8 == *[3]u8) return 1;
    if (*align(4) u32 == *u32) return 2;
    if (*align(2) u32 == *u32) return 3;
    if (Aligned(S, null) == *S or Aligned([3]u8, null) == *[3]u8) return 4;
    if (Aligned(S, 16) == *S) return 5;
    if (@typeInfo(*align(1) u8).pointer.attrs.@"align".? != 1) return 6;
    if (@typeInfo(*u8).pointer.attrs.@"align" != null) return 7;
    if ([]align(1) u8 == []u8 or [*]align(8) u64 == [*]u64) return 8;
    var x: [3]u8 = .{ 1, 2, 3 };
    const p: Aligned([3]u8, null) = &x;
    const q: *[3]u8 = p;
    const pp: *const Aligned([3]u8, null) = &q;
    if (pp != &q or pp.* != p or q != &x) return 9;
    if (@sizeOf(Node) != @sizeOf(usize)) return 10;
    return p[2] - 3;
}
"#,
        0,
    );
}

/// The address of a `const` local that states an alignment is a pointer
/// with that alignment, one address however often it is taken, readable
/// at comptime; Zig's `alloc` keeps the declared alignment.
#[test]
fn the_address_of_an_aligned_const_local_has_its_alignment() {
    run_zig_both(
        r#"
fn sum(p: *align(16) const [4]u64) u64 {
    return p[0] + p[3];
}
pub fn main() u8 {
    const zero: [4]u64 align(16) = @splat(1);
    if (@TypeOf(&zero) != *align(16) const [4]u64) return 1;
    if (@intFromPtr(&zero) % 16 != 0) return 2;
    const k: u32 align(8) = 5;
    if (@TypeOf(&k) != *align(8) const u32) return 3;
    const p1 = &zero;
    const p2 = &zero;
    if (p1 != p2) return 4;
    if (comptime (&zero)[2] != 1) return 5;
    var v: [4]u64 align(16) = @splat(2);
    _ = &v;
    return @intCast(sum(&zero) + sum(&v) - 6 + k - 5);
}
"#,
        0,
    );
}

#[test]
fn a_comptime_argument_can_select_a_runtime_global_without_replaying_the_call() {
    let src = r#"
var byte: u8 = 0;
var buffer: [1]u8 = .{ 0 };
inline fn indirect(comptime p: *u8) *u8 {
    p.* += 1;
    byte += 1;
    return &byte;
}
inline fn array(comptime p: *u8) *[1]u8 {
    p.* += 1;
    return &buffer;
}
fn run(n: u8) u8 {
    comptime var count: u8 = 0;
    indirect(&count).* = n;
    const v = indirect(&count).*;
    @atomicStore(u8, indirect(&count), v + 1, .seq_cst);
    @memset(array(&count), v);
    array(&count)[0] += 1;
    comptime if (count != 5) @compileError("repeated destination");
    return byte + buffer[0];
}
pub fn main() u8 { return run(19); }
"#;
    run_zig_both(src, 42);
}

#[test]
fn an_inline_comptime_pointer_result_preserves_the_calls_runtime_effects() {
    let src = r#"
var calls: u8 = 0;
inline fn same(comptime p: *u8) *u8 {
    calls += 1;
    return p;
}
inline fn buf(p: *[1]u8) *[1]u8 {
    calls += 1;
    return p;
}
pub fn main() u8 {
    comptime var byte: u8 = 0;
    comptime var data = [_]u8{0};
    same(&byte).* = 12;
    @atomicStore(u8, same(&byte), 17, .seq_cst);
    @memset(buf(&data), 22);
    comptime if (byte != 17 or data[0] != 22) @compileError("store lost");
    return byte + data[0] + calls;
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn an_inline_for_checks_each_source_once_and_retains_known_fields() {
    let src = r#"
const layout = struct { sizes: [2]usize }{ .sizes = .{ 19, 23 } };
fn inspect(x: u8) u8 {
    comptime var count: usize = 0;
    var total: u8 = 0;
    inline for (blk: {
        comptime count += 1;
        break :blk [_]u8{ x, 1 };
    }) |v| total += v;
    comptime if (count != 1) @compileError("replayed sequence");
    comptime var size: usize = 0;
    inline for (layout.sizes) |n| size += n;
    comptime if (size != 42) @compileError("lost array");
    return total;
}
pub fn main() u8 { return inspect(41); }
"#;
    run_zig_both(src, 42);
}

/// An `inline for` over a pointer into a `comptime var` captures, by
/// reference, comptime pointers to its elements, typed from the sequence
/// pointer, which store into the variable.
#[test]
fn an_inline_for_over_a_comptime_var_captures_its_elements() {
    run_zig_both(
        r#"
fn Gen(comptime iv: [2]u64) type {
    return struct {
        const sum = iv[0] + iv[1];
    };
}
fn f() u64 {
    comptime var p = [2]u64{ 1, 2 };
    inline for (&p) |*x| {
        if (@TypeOf(x) != *u64) @compileError("capture type");
        x.* ^= 0xf0;
    }
    return Gen(p).sum;
}
pub fn main() u8 {
    return @intCast(f() - 0x1e3);
}
"#,
        0,
    );
}

/// A by-reference capture takes a pointer operand, in a run-time and in an
/// inline loop.
#[test]
fn a_pointer_capture_of_a_value_operand_is_an_error() {
    let errs = compile_errors(
        r#"
fn tuple() void {
    const t = .{ 1, 2 };
    inline for (t) |*y| {
        _ = y;
    }
}
pub fn main() u8 {
    var a = [3]u8{ 1, 2, 3 };
    for (&a) |*x| {
        x.* += 1;
    }
    tuple();
    for (a) |*x| {
        x.* += 1;
    }
    return a[0];
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "pointer capture of non pointer type `[3]u8`",
            "pointer capture of non pointer type `struct { comptime comptime_int, comptime comptime_int }`",
        ]
    );
}

/// A type-building builtin reads a list given as a pointer to an array into
/// a longer one, a slice of a comptime variable, to the length its type
/// gives.
#[test]
fn a_reified_type_reads_a_sub_slice_of_a_comptime_variable() {
    run_zig_both(
        r#"
fn E1() type {
    var names: [3][]const u8 = undefined;
    var vals: [3]u2 = undefined;
    var n = 0;
    for ([_][]const u8{ "a", "b" }) |name| {
        names[n] = name;
        vals[n] = n;
        n += 1;
    }
    return @Enum(u2, .exhaustive, names[0..n], vals[0..n]);
}
fn T() type {
    var tys: [3]type = undefined;
    tys[0] = u8;
    tys[1] = u16;
    return @Tuple(tys[0..2]);
}
pub fn main() u8 {
    if (@typeInfo(E1()).@"enum".field_names.len != 2) return 1;
    if (@intFromEnum(E1().b) != 1) return 2;
    return @intCast(@sizeOf(T()) - 4);
}
"#,
        0,
    );
}

/// A function that returns a comptime-only type has no run-time body: a
/// reference to it analyzes none, as Zig's `fnHasRuntimeBits` has it, and
/// only its comptime calls run it.
#[test]
fn a_reference_to_a_function_returning_a_type_analyzes_no_run_time_body() {
    run_zig_both(
        r#"
fn E1() type {
    var vals: [3]u2 = undefined;
    var n = 0;
    vals[n] = n;
    n += 1;
    return [vals[0] + 1]u8;
}
pub fn main() u8 {
    _ = E1;
    return @sizeOf(E1()) - 1;
}
"#,
        0,
    );
}

/// A `var` in a run-time block has a run-time type: an inferred or stated
/// comptime-only type is an error, a `comptime var` is not.
#[test]
fn a_run_time_var_of_a_comptime_only_type_is_an_error() {
    let errs = compile_errors(
        r#"
fn typed() void {
    var T: type = u8;
    _ = &T;
}
pub fn main() u8 {
    comptime var k = 0;
    k += 1;
    typed();
    var n = 0;
    n += k;
    return @intCast(n - 1);
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "variable of type `comptime_int` must be const or comptime",
            "variable of type `type` must be const or comptime",
        ]
    );
}

/// The division builtins of comptime-known vectors work lane by lane, each
/// lane by the scalar rule.
#[test]
fn a_comptime_division_builtin_of_vectors_works_lane_by_lane() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const V = @Vector(4, i32);
    const a = V{ -3, 5, 7, -8 };
    const b: V = @splat(2);
    const f = comptime @divFloor(a, b);
    const t = comptime @divTrunc(a, b);
    const m = comptime @mod(a, b);
    const r = comptime @rem(a, b);
    const c = comptime @divCeil(a, b);
    const e = comptime @divExact(V{ 4, -6, 8, 0 }, b);
    if (f[0] != -2 or f[3] != -4 or t[0] != -1 or m[0] != 1 or r[0] != -1) return 1;
    if (c[0] != -1 or c[1] != 3 or e[1] != -3) return 2;
    const fl = comptime @divFloor(@Vector(2, f32){ -3.0, 5.0 }, @as(@Vector(2, f32), @splat(2.0)));
    if (fl[0] != -2.0 or fl[1] != 2.0) return 3;
    return 0;
}
"#,
        0,
    );
}

/// A unary operator on a comptime-known vector applies the scalar rule to
/// each lane: `-%` wraps in the lane's type, `~` complements it.
#[test]
fn a_comptime_unary_operator_of_a_vector_applies_the_scalar_rule_per_lane() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const a = comptime ~@Vector(2, i32){ 1, 2 };
    if (a[1] != -3) return 1;
    const b = comptime -%@Vector(2, u8){ 1, 2 };
    if (b[1] != 254) return 2;
    const w: u16 = b[0];
    if (w != 255) return 3;
    const c = comptime -@Vector(2, i8){ 5, -2 };
    if (c[0] != -5 or c[1] != 2) return 4;
    const d = comptime !@Vector(2, bool){ true, false };
    if (d[0] or !d[1]) return 5;
    const e = comptime ~@Vector(2, u4){ 0, 5 };
    if (e[0] != 15 or e[1] != 10) return 6;
    return 0;
}
"#,
        0,
    );
}

/// A lane that overflows a comptime negation is an error.
#[test]
fn a_comptime_negation_that_overflows_a_vector_lane_is_an_error() {
    let errs = compile_errors(
        r#"
pub fn main() u8 {
    const v = comptime -@Vector(2, i8){ -128, 2 };
    return @intCast(v[1] + 2);
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(msgs, ["overflow of integer type `i8` with value `128`"]);
}

/// A comptime pointer cast to a struct that is not laid out yet reads and
/// writes the struct's fields in the bytes it views.
#[test]
fn a_comptime_pointer_cast_to_a_struct_views_its_fields() {
    run_zig_both(
        r#"
const B = extern struct { a: u32, b: u32 };
pub fn main() u8 {
    const v = comptime blk: {
        var bytes: [8]u8 = .{ 1, 0, 0, 0, 2, 0, 0, 0 };
        const p: *B = @ptrCast(&bytes);
        p.a = 7;
        break :blk p.b * 10 + bytes[0];
    };
    return @intCast(v - 27);
}
"#,
        0,
    );
}

/// A comptime pointer cast of an element pointer to a larger type reads on
/// into the array that holds the element.
#[test]
fn a_comptime_pointer_cast_past_its_element_reads_the_holding_array() {
    run_zig_both(
        r#"
const B = extern struct { raw: [16]u8 };
pub fn main() u8 {
    const v = comptime blk: {
        var bytes: [32]u8 = undefined;
        for (&bytes, 0..) |*b, i| b.* = @intCast(i);
        const words: []const u64 = @ptrCast(&bytes);
        const p: *const B = @ptrCast(&words[2]);
        break :blk p.raw[1];
    };
    return v - 17;
}
"#,
        0,
    );
}

/// The amount of a comptime `<<` or `>>` has the result type
/// `Log2Int(@TypeOf(lhs))`, which a `@splat` takes its type from.
#[test]
fn a_comptime_shift_amount_has_the_log2_int_result_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const V = @Vector(2, u64);
    const v = comptime @as(V, .{ 0x100000005, 7 }) >> @splat(32);
    const w = comptime @as(V, .{ 1, 3 }) << @splat(4);
    if (v[0] != 1 or v[1] != 0 or w[1] != 48) return 1;
    return 0;
}
"#,
        0,
    );
}

/// `p + n` and `p - n` of a comptime many-item pointer move it by elements,
/// within a comptime variable, a global and a string.
#[test]
fn comptime_many_pointer_arithmetic_moves_by_elements() {
    run_zig_both(
        r#"
const s = "hello";
var g = [_]u16{ 10, 20, 30 };
pub fn main() u8 {
    const v = comptime blk: {
        var words = [_]u32{ 1, 2, 3, 4 };
        const p: [*]u32 = &words;
        const q = p + 3;
        (q - 1)[0] = 9;
        break :blk q[0] + words[2] + @as(u32, @intCast(q - p));
    };
    const c = comptime (@as([*]const u8, s) + 1)[0];
    const gp = comptime @as([*]u16, &g) + 2;
    if (v != 16 or c != 'e' or gp[0] != 30) return 1;
    return 0;
}
"#,
        0,
    );
}

/// A comptime store to a slice's `ptr` or `len` changes that field of the
/// slice in place, an undefined slice's included.
#[test]
fn a_comptime_store_to_a_slice_field_changes_the_slice() {
    run_zig_both(
        r#"
const L = struct { items: []u8 };
fn grow(l: *L, m: []u8) void {
    l.items.ptr = m.ptr;
    l.items.len += 1;
}
pub fn main() u8 {
    const v = comptime blk: {
        var a: [4]u8 = .{ 1, 2, 3, 4 };
        var b: [4]u8 = .{ 5, 6, 7, 8 };
        var l = L{ .items = a[0..2] };
        grow(&l, &b);
        var sl: []u8 = undefined;
        sl.ptr = &a;
        sl.len = 4;
        break :blk l.items[2] + sl[3] + @as(u8, @intCast(l.items.len));
    };
    return v - 14;
}
"#,
        0,
    );
}

/// `@field(x, name)` names the field place of a comptime variable, or of
/// the value a pointer to one points to, for a store.
#[test]
fn a_comptime_store_through_at_field_writes_the_field() {
    run_zig_both(
        r#"
const P = struct { x: u8 = 0, y: u8 = 0 };
fn set(p: *P, comptime name: []const u8, v: u8) void {
    @field(p, name) = v;
}
pub fn main() u8 {
    const r = comptime blk: {
        var p = P{};
        @field(p, "x") = 3;
        set(&p, "y", 4);
        inline for (.{ "x", "y" }) |n| @field(p, n) += 1;
        break :blk p.x * 10 + p.y;
    };
    return r - 45;
}
"#,
        0,
    );
}

/// The float builtins give the same values at every width: an `f16` held
/// as its bits and an `f80` or `f128` held as an `f64` included.
#[test]
#[cfg(feature = "linker")]
fn float_builtins_agree_across_widths() {
    run_zig_both(
        r#"
fn check(comptime T: type) u8 {
    var a: T = 2.25;
    _ = &a;
    const got = [_]T{
        @sqrt(a),           @floor(a),          @sin(a),
        @log2(a),           @mulAdd(T, a, 0.5, 0.25),
        @abs(-a),           @mod(-a, 1.0),      @rem(-a, 1.0),
        @divFloor(-a, 1.0), @min(a, 0.5),
    };
    const want = [_]f32{ 1.5, 2.0, 0.7781, 1.1699, 1.375, 2.25, 0.75, -0.25, -3.0, 0.5 };
    for (got, want, 0..) |g, w, i| {
        if (@abs(@as(f32, @floatCast(g)) - w) > 0.002) return @intCast(i + 1);
    }
    return 0;
}
pub fn main() u8 {
    const r = [_]u8{ check(f16), check(f32), check(f64), check(f80), check(f128) };
    for (r, 0..) |x, k| {
        if (x != 0) return @intCast(k * 16 + x);
    }
    return 0;
}
"#,
        0,
    );
}

/// The exit status of `src` built in `mode`, run under the VM.
fn vm_status_in(src: &str, mode: BuildMode) -> i64 {
    let opts = CompileOptions::default().with_build_mode(mode);
    let prog = compile_source_with_options(src, &opts).unwrap_or_else(|errs| {
        panic!("Zig compile failed:\n{}", format_errors(src, &errs));
    });
    vm(prog).run().expect("VM execution failed")
}

/// Debug and ReleaseSafe panic on integer overflow and at `unreachable`;
/// ReleaseFast, the wrapping operators and `@setRuntimeSafety(false)` do
/// not check. An inlined callee checks as its mode does, not as its caller.
#[test]
fn safe_modes_panic_on_overflow_and_unreachable() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn f(x: u8, y: i8, z: u32) u8 {{\n    _ = .{{ x, y, z }};\n{body}\n}}\npub fn main() u8 {{\n    return f(255, -128, 1 << 31);\n}}\n"
        )
    };
    let panics = [
        "    return x + 1;",
        "    return x * 2;",
        "    var v = x;\n    v -= 255;\n    v -= 1;\n    return v;",
        "    return @intCast(-y);",
        "    return @intCast((z * 2) >> 31);",
        "    if (x == 255) unreachable;\n    return 0;",
    ];
    for body in panics {
        let src = program(body);
        assert_eq!(vm_status_in(&src, BuildMode::Debug), aborted, "{body}");
        assert_eq!(
            vm_status_in(&src, BuildMode::ReleaseSafe),
            aborted,
            "{body}"
        );
    }
    let wraps = [
        ("    return x +% 1;", 0),
        ("    return x *% 2;", 254),
        ("    return @bitCast(-%y);", 128),
        ("    @setRuntimeSafety(false);\n    return x + 1;", 0),
    ];
    for (body, want) in wraps {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
    let fast = program("    return x + 2;");
    assert_eq!(vm_status_in(&fast, BuildMode::ReleaseFast), 1);
    let scoped = program(
        "    {\n        @setRuntimeSafety(false);\n        _ = x + 1;\n    }\n    return x + 1;",
    );
    assert_eq!(vm_status_in(&scoped, BuildMode::Debug), aborted);
    let inlined = "inline fn add(x: u8) u8 {\n    return x + 1;\n}\nfn f(x: u8) u8 {\n    @setRuntimeSafety(false);\n    return add(x);\n}\npub fn main() u8 {\n    var x: u8 = 255;\n    _ = &x;\n    return f(x);\n}\n";
    assert_eq!(vm_status_in(inlined, BuildMode::Debug), aborted);
}

/// Each check Debug makes panics with safety on and is left out under
/// `@setRuntimeSafety(false)`: bounds, null unwraps, casts, enum and union
/// tags, overflow, exact operations, `@memcpy`, `for` lengths, pointer
/// casts, error codes, and sentinels. Without the check the operation is
/// illegal behavior, so the test asserts only that the program ends without
/// a panic, not what it computes; no operand reaches outside its object.
#[test]
fn runtime_safety_off_leaves_out_each_check() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let cases = [
        "var a = [_]u8{ 1, 2, 3, 4 };\n    const s: []u8 = a[0..3];\n    _ = s[x - 252];",
        "var a = [_]u8{ 1, 2, 3 };\n    _ = a[0 .. x - 251];",
        "var a = [_]u8{ 1, 2, 3 };\n    _ = a[x - 253 .. 1];",
        "var o: ?u8 = null;\n    _ = &o;\n    _ = x;\n    _ = o.?;",
        "var p: ?*u8 = null;\n    _ = &p;\n    _ = x;\n    _ = p.?;",
        "var w: u16 = @as(u16, x) * 4;\n    _ = &w;\n    _ = @as(u8, @intCast(w));",
        "var y: i8 = @bitCast(x);\n    _ = &y;\n    _ = @as(u8, @intCast(y));",
        "_ = @as(E, @enumFromInt(x));",
        "var u: U = .{ .b = x };\n    _ = &u;\n    _ = u.a;",
        "_ = x + 1;",
        "_ = x - 255 - 1;",
        "_ = x * 2;",
        "var y: i8 = @bitCast(x +% 129);\n    _ = &y;\n    _ = -y;",
        "_ = @shlExact(x, 1);",
        "_ = @shrExact(x, 1);",
        "_ = @divExact(x, 2);",
        "var fv: f32 = 300.5 + @as(f32, @floatFromInt(x));\n    _ = &fv;\n    _ = @as(u8, @intFromFloat(fv));",
        "var a = [_]u8{ 1, 2, 3, 4 };\n    var b = [_]u8{ 0, 0, 0, 0 };\n    @memcpy(b[0 .. x - 252], a[0..4]);",
        "var a = [_]u8{ 1, 2, 3, 4 };\n    const n: usize = x - 254;\n    @memcpy(a[0..2], a[n .. n + 2]);",
        "const a = [_]u8{ 1, 2, 3, 4 };\n    var b = [_]u8{ 1, 2, 3, 4 };\n    _ = &b;\n    for (a[0..3], b[0 .. x - 251]) |p, q| _ = p +% q;",
        "var a = [_]u8{ 1, 2, 3 };\n    const s: []u8 = a[0 .. x - 252];\n    const t: []align(1) u16 = @ptrCast(s);\n    _ = t;",
        "const p: *u8 = @ptrFromInt(@as(usize, x - 255));\n    _ = p;",
        "const p: *u32 = @ptrFromInt(@as(usize, x - 254));\n    _ = p;",
        "const e: anyerror = @errorFromInt(@as(u16, x) + 1000);\n    _ = @intFromError(e);",
        "var a = [_]u8{ 1, 2, 3, 4 };\n    _ = a[0 .. x - 253 :0];",
    ];
    let pre = "const E = enum(u8) { a, b };\nconst U = union(enum) { a: u8, b: u16 };\n";
    let main =
        "pub fn main() u8 {\n    var x: u8 = 255;\n    _ = &x;\n    f(x);\n    return 0;\n}\n";
    for case in cases {
        for (off, want) in [("", aborted), ("    @setRuntimeSafety(false);\n", 0)] {
            let src = format!("{pre}fn f(x: u8) void {{\n{off}    {case}\n}}\n{main}");
            assert_eq!(vm_status_in(&src, BuildMode::Debug), want, "{off}{case}");
        }
    }
}

/// The overflow checks of the safe modes cover integers of 65 to 128 bits.
#[test]
fn safe_modes_check_overflow_of_wide_integers() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |body: &str| {
        format!(
            "fn f(m: u128, s: i128, w: u100) u128 {{\n    _ = .{{ m, s, w }};\n{body}\n}}\npub fn main() u8 {{\n    return @truncate(f(~@as(u128, 0), -(1 << 126) * 2, 1 << 99));\n}}\n"
        )
    };
    let cases = [
        ("    return m + 1;", aborted),
        ("    return m * 2;", aborted),
        ("    return w + w;", aborted),
        ("    _ = s - 1;\n    return 5;", aborted),
        ("    _ = -s;\n    return 5;", aborted),
        ("    return (m - 1) * 1;", 254),
        ("    return w *| 2;", 255),
        ("    return m +% 1;", 0),
        ("    _ = -%s;\n    return 6;", 6),
    ];
    for (body, want) in cases {
        assert_eq!(
            vm_status_in(&program(body), BuildMode::Debug),
            want,
            "{body}"
        );
    }
}

/// `std.meta.eql` and `std.testing.expectEqual` compare vectors element by
/// element, as Zig's `meta.eql` reduces `a == b` with `.And`.
#[test]
fn std_eql_compares_every_element_of_a_vector() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    var a: @Vector(3, u32) = .{ 1, 2, 3 };
    _ = &a;
    const b: @Vector(3, u32) = .{ 1, 2, 3 };
    const c: @Vector(3, u32) = .{ 1, 5, 3 };
    if (!std.meta.eql(a, b)) return 1;
    if (std.meta.eql(a, c)) return 2;
    std.testing.expectEqual(b, a) catch return 3;
    return 0;
}
"#,
        0,
    );
}

/// `!v` of a vector of `bool` negates each element and keeps the vector type.
#[test]
fn not_of_a_bool_vector_is_a_bool_vector() {
    run_zig_both(
        r#"
const c: @Vector(2, bool) = .{ true, false };
const d = !c;
pub fn main() u8 {
    var x: @Vector(4, bool) = .{ true, false, true, false };
    _ = &x;
    const y = !x;
    if (@TypeOf(y) != @Vector(4, bool) or @TypeOf(d) != @Vector(2, bool)) return 1;
    const a: [4]bool = y;
    if (a[0] or !a[1] or a[2] or !a[3]) return 2;
    if (d[0] or !d[1]) return 3;
    return 0;
}
"#,
        0,
    );
}

/// `p - q` of two pointers is the `usize` count of elements between them, of
/// the child type or of the array a single pointer points to.
#[test]
fn pointer_subtraction_counts_elements_as_usize() {
    run_zig_both(
        r#"
pub fn main() u8 {
    {
        const a: *u8 = @ptrFromInt(100);
        const b: *u8 = @ptrFromInt(50);
        if (a - b != 50) return 1;
    }
    {
        var ptr: [*]const u8 = "abc";
        _ = &ptr;
        if (&ptr[1] - &ptr[0] != 1 or &ptr[2] - &ptr[0] != 2) return 2;
    }
    {
        const a: *[100]u16 = @ptrFromInt(100);
        const b: *[100]u16 = @ptrFromInt(50);
        if (comptime a - b != 25) return 3;
    }
    var x: struct { a: u32, b: u32 } = undefined;
    _ = &x;
    const a = &x.a;
    const b = &x.b;
    if (a - a != 0 or b - b != 0 or b - a != 1) return 4;
    if (@TypeOf(b - a) != usize) return 5;
    var arr: [8]u64 = undefined;
    var i: usize = 5;
    _ = &i;
    const p: [*]u64 = &arr;
    if (&p[i] - p != 5) return 6;
    return 0;
}
"#,
        0,
    );
    let errs = compile_errors(
        r#"
var w: u16 = 0;
var v: void = {};
fn mixed(a: *u8) usize {
    return a - &w;
}
fn empty(a: *void) usize {
    return a - &v;
}
pub fn main() void {
    var b: u8 = 0;
    _ = mixed(&b);
    _ = empty(&v);
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "incompatible pointer arithmetic operands `*u8` and `*u16`",
            "pointer subtraction requires element type `void` to have runtime bits"
        ]
    );
}

/// Slicing with comptime-known bounds gives a pointer to an array, at
/// comptime as at run time, with the place's alignment and qualifiers, and
/// the sequence's sentinel when the slice ends at its length.
#[test]
fn slicing_with_comptime_known_bounds_gives_a_pointer_to_an_array() {
    run_zig_both(
        r#"
var g: [4]u32 align(16) = .{ 1, 2, 3, 4 };
var z: [3:0]u8 = .{ 1, 2, 3 };
fn sum(s: []const u32) u32 {
    var t: u32 = 0;
    for (s) |x| t += x;
    return t;
}
pub fn main() u8 {
    const c = [_]u8{ 5, 6, 7 };
    const v: *volatile [4]u32 = &g;
    const s: []const u8 = "hello";
    if (@TypeOf(g[0..2]) != *align(16) [2]u32) return 1;
    if (@TypeOf(g[1..]) != *align(4) [3]u32) return 2;
    if (@TypeOf(c[0..]) != *const [3]u8) return 3;
    if (@TypeOf(v[1..3]) != *volatile [2]u32) return 4;
    if (@TypeOf(z[0..]) != *[3:0]u8 or @TypeOf(z[1..2]) != *[1]u8) return 5;
    if (@TypeOf("abc"[1..]) != *const [2:0]u8) return 6;
    if (@TypeOf(s[1..3]) != *const [2]u8) return 7;
    const a = g[1..3];
    const b = c[1..];
    if (@TypeOf(a) != @TypeOf(g[1..3]) or @TypeOf(b) != @TypeOf(c[1..])) return 8;
    g[1] = 10;
    if (a[0] != 10 or sum(a) != 13 or sum(g[1..]) != 17) return 9;
    const k = comptime c[1..];
    if (k.len != 2 or k.*[1] != 7 or b[0] != 6) return 10;
    const w: []const u8 = comptime "hello"[1..4];
    if (w.len != 3 or w[2] != 'l') return 11;
    const p = comptime g[2..];
    if (@intFromPtr(p) != @intFromPtr(&g[2])) return 12;
    return 0;
}
"#,
        0,
    );
    run_zig_both(
        r#"
fn fill() [6]u8 {
    comptime var a: [6]u8 = .{ 1, 2, 3, 4, 5, 6 };
    const p = a[1..4];
    if (@TypeOf(p) != *[3]u8) @compileError("type");
    p[0] = 20;
    p.*[2] = 40;
    const q = p[1..];
    if (@TypeOf(q) != *[2]u8 or q.len != 2) @compileError("q");
    q[0] = 30;
    const r: []u8 = a[4..];
    r[1] = 60;
    var i: usize = 0;
    _ = &i;
    return a;
}
pub fn main() u8 {
    const a = comptime fill();
    if (a[0] != 1 or a[1] != 20 or a[2] != 30 or a[3] != 40 or a[4] != 5 or a[5] != 60) return 1;
    const t = comptime blk: {
        var b = [_]u16{ 7, 8, 9 };
        const s = b[0..2];
        break :blk s.*;
    };
    if (@TypeOf(t) != [2]u16 or t[1] != 8) return 2;
    const o = comptime blk: {
        var a1: [3]usize = .{ 0, 1, 2 };
        a1[1..3].* = a1[0..2].*;
        break :blk a1;
    };
    if (o[0] != 0 or o[1] != 0 or o[2] != 1) return 3;
    return 0;
}
"#,
        0,
    );
}

/// A `comptime` declaration whose value is known only at run time is an
/// error; the address of a global is comptime-known.
#[test]
fn a_comptime_declaration_of_a_run_time_value_is_an_error() {
    let errs = compile_errors(
        r#"
var h: u32 = 7;
var g: [4]u32 = .{ 1, 2, 3, 4 };
fn a() u32 {
    const y = comptime h;
    return y;
}
fn b() u32 {
    comptime var z = g[1..3][0];
    _ = &z;
    return z;
}
fn c() *[2]u32 {
    const p = comptime g[1..3];
    return p;
}
pub fn main() void {
    _ = a();
    _ = b();
    _ = c();
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(msgs, ["unable to resolve comptime value"; 2]);
}

/// A comptime evaluation in a function body sees its `comptime var`s in
/// place: `&v` is a mutable pointer, and a speculative evaluation does not
/// repeat a store that the analysis performs.
#[test]
fn a_comptime_evaluation_sees_comptime_variables_in_place() {
    run_zig_both(
        r#"
fn id(x: u32) u32 {
    return x;
}
var r: u32 = 0;
pub fn main() u8 {
    comptime var buf: [3:0]u8 = @splat(0);
    if (@TypeOf(&buf) != *[3:0]u8 or @TypeOf(&buf[1]) != *u8) return 1;
    comptime var n: u32 = 0;
    const a = id(comptime blk: {
        n += 1;
        break :blk n;
    });
    const b = r + comptime blk: {
        n += 10;
        break :blk n;
    };
    if (a != 1 or b != 11 or n != 11) return 2;
    return 0;
}
"#,
        0,
    );
}

/// A pointer to a `comptime var` is comptime-known: a store or a load
/// through it happens at comptime, and using it at run time is an error.
#[test]
fn a_pointer_to_a_comptime_var_is_comptime_known() {
    run_zig_both(
        r#"
pub fn main() u8 {
    comptime var buf: [3:0]u8 = @splat(0);
    const p = &buf;
    p[1] = 'b';
    comptime {
        p[2] = 'c';
    }
    _ = &buf;
    if (buf[1] != 'b' or buf[2] != 'c' or p[1] != 'b' or p.*[2] != 'c') return 1;
    return 0;
}
"#,
        0,
    );
    let errs = compile_errors(
        r#"
fn set(p: *[3:0]u8) void {
    p[0] = 'x';
}
fn direct() void {
    comptime var buf: [3:0]u8 = @splat(0);
    set(&buf);
}
fn through_const() void {
    comptime var buf: [3:0]u8 = @splat(0);
    const q = &buf;
    set(q);
}
pub fn main() void {
    direct();
    through_const();
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        ["runtime value contains reference to comptime var"; 2]
    );
}

/// The bundled `std.fmt.comptimePrint` gives a pointer to a constant
/// zero-terminated array, as Zig's does, holding no reference to the
/// `comptime var` it prints into.
#[test]
fn comptime_print_gives_a_pointer_to_a_constant_array() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    const a = std.fmt.comptimePrint("{}", .{100});
    if (@TypeOf(a) != *const [3:0]u8) return 1;
    if (!std.mem.eql(u8, a, "100")) return 2;
    comptime var m = 0;
    m += 7;
    const f = std.fmt.comptimePrint("--{{s: <{}}}  {{s}}", .{m});
    var buf: [64]u8 = undefined;
    const out = std.fmt.bufPrint(&buf, f, .{ "ab", "c" }) catch return 3;
    if (!std.mem.eql(u8, out, "--ab       c")) return 4;
    return 0;
}
"#,
        0,
    );
}

/// `align(N)` on a function places its code at a multiple of N, and `&f`
/// has the type `*align(N) const fn ...`.
#[test]
fn a_function_alignment_places_its_code_and_types_its_address() {
    let src = r#"
fn overaligned_fn() align(0x1000) i32 {
    return 42;
}
const S = struct {
    fn alignExpr() align(@sizeOf(usize) * 2) i32 {
        return 1234;
    }
};
pub fn main() u8 {
    if (@TypeOf(&S.alignExpr) != *align(@sizeOf(usize) * 2) const fn () i32) return 1;
    if (@TypeOf(&overaligned_fn) == *const fn () i32) return 2;
    const f: *const fn () i32 = &S.alignExpr;
    if (overaligned_fn() != 42 or f() != 1234) return 3;
    return 0;
}
"#;
    run_zig_both(src, 0);
    let addr = r#"
fn other() i32 {
    return 1;
}
fn overaligned_fn() align(0x1000) i32 {
    return 42;
}
pub fn main() u8 {
    if (other() + overaligned_fn() != 43) return 2;
    return @intFromBool(@intFromPtr(&overaligned_fn) & (0x1000 - 1) != 0);
}
"#;
    run_zig_both(addr, 0);
}

/// `if (eu) |*v|` binds `v` to a pointer into the error union's payload.
#[test]
fn an_error_union_pointer_capture_points_into_the_operand() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var a: anyerror!usize = 3;
    _ = &a;
    const p = if (a) |*v| v else |_| return 1;
    comptime @import("std").debug.assert(@TypeOf(p) == *usize);
    p.* += 1;
    if (a) |*v| v.* *= 10 else |_| return 2;
    return @intCast(a catch 0);
}
"#,
        40,
    );
}

/// Under `&`, each branch of an `if`, each prong of a `switch` and each
/// `break` operand of a labeled block yields a pointer to its own place.
#[test]
fn address_of_a_branching_expression_reaches_each_branch_place() {
    run_zig_both(
        r#"
const assert = @import("std").debug.assert;
fn run(sel: u8) !u8 {
    var a: anyerror!usize = 0;
    _ = &a;
    const ptr = &(if (a) |*v| v.* else |e| switch (e) {
        else => return e,
    });
    comptime assert(@TypeOf(ptr) == *usize);
    ptr.* += 1;
    var x: u8 = 10;
    var y: u8 = 20;
    const p = &(switch (sel) {
        0 => x,
        else => y,
    });
    comptime assert(@TypeOf(p) == *u8);
    p.* += 1;
    const q = &(blk: {
        if (sel == 0) break :blk y;
        break :blk x;
    });
    comptime assert(@TypeOf(q) == *u8);
    q.* += 2;
    const r = &(if (sel == 0) x else y);
    r.* += 4;
    return x + y + @as(u8, @intCast(a catch 0));
}
pub fn main() u8 {
    return run(0) catch 255;
}
"#,
        38,
    );
}

/// The operand of a chain of pointer casts takes no result type, as
/// AstGen's `ptrCast`: only a cast of the chain takes its destination.
#[test]
fn a_pointer_cast_operand_takes_no_result_type() {
    run_zig_both(
        r#"
var buf: [32]u8 align(16) = undefined;
pub fn main() u8 {
    var c = true;
    _ = &c;
    const a: [*]u8 = &buf;
    const b: [*]u8 = buf[16..];
    const p: [*]align(16) u8 = @alignCast(if (c) a else b);
    p[0] = 40;
    const q: *align(16) [2]u8 = @constCast(@alignCast(if (c) a[0..2] else b[0..2]));
    q[1] = 2;
    return buf[0] + buf[1];
}
"#,
        42,
    );
}

#[test]
fn discarded_while_needs_no_common_result_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var i: u32 = 0;
    _ = while (i < 3) : (i += 1) {
        if (i == 7) break @as(u32, 5);
    };
    return @intCast(i);
}
"#,
        3,
    );
}

#[test]
fn discarded_for_needs_no_common_result_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var n: u8 = 0;
    _ = for (0..3) |i| {
        n += 1;
        if (i == 1) break @as(u32, 5);
    } else false;
    return n;
}
"#,
        2,
    );
}

#[test]
fn discarded_inline_while_needs_no_common_result_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    comptime var i: u32 = 0;
    var n: u8 = 0;
    _ = inline while (i < 3) : (i += 1) {
        n += 1;
        if (i == 1) break @as(u32, 5);
    } else false;
    return n;
}
"#,
        2,
    );
}

#[test]
fn discarded_inline_for_needs_no_common_result_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var n: u8 = 0;
    _ = inline for (0..3) |i| {
        n += 1;
        if (i == 1) break @as(u32, 5);
    } else false;
    return n;
}
"#,
        2,
    );
}

#[test]
fn discarded_unrolled_for_needs_no_common_result_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var n: u8 = 0;
    _ = inline for (.{ 1, true, 3 }) |v| {
        n += 1;
        if (@TypeOf(v) == bool) break @as(u32, 5);
    } else false;
    return n;
}
"#,
        2,
    );
}

/// A loop passes its result location to its `break` operands and `else`:
/// under `&` each yields a pointer to its place, a destructuring joins them
/// element by element, and under `_ =` they join no peer type.
#[test]
fn a_loop_passes_its_result_location_to_breaks_and_else() {
    run_zig_both(
        r#"
const assert = @import("std").debug.assert;
var c: bool = true;
pub fn main() u8 {
    var v: u32 = 1;
    var w: u32 = 2;
    var n: u32 = 0;
    const p = &(while (n < 3) : (n += 1) {
        if (n == 1 and c) break v;
    } else w);
    comptime assert(@TypeOf(p) == *u32);
    p.* = 5;
    const q = &(for (0..2) |i| {
        if (i == 7) break v;
    } else w);
    q.* = 9;
    const a, const b = while (n < 9) : (n += 1) {
        if (n == 4) break .{ @as(u8, 200), 2 };
    } else .{ 3, @as(u16, 400) };
    comptime assert(@TypeOf(a) == u8 and @TypeOf(b) == u16);
    _ = while (n < 20) : (n += 1) {
        if (c) break @as(u8, 7);
    } else true;
    _ = for (0..2) |_| {
        if (c) break null;
    } else 7;
    return @intCast(v + w + a / 100 + b);
}
"#,
        18,
    );
    // A store to the place after `&` is seen through the pointer.
    run_zig_both(
        r#"
var c: bool = true;
pub fn main() u8 {
    var v: u32 = 1;
    const w: u32 = 2;
    var n: u32 = 0;
    const p = &(while (n < 3) : (n += 1) {
        if (n == 1 and c) break v;
    } else w);
    v = 40;
    var k: u32 = 0;
    const q = &(for (0..2) |i| {
        if (i == 1 and c) break k;
    } else w);
    k = 2;
    return @intCast(p.* + q.*);
}
"#,
        42,
    );
}

#[test]
fn overlapping_array_assignment_reads_the_source_first() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var a: [3]u8 = .{ 1, 2, 3 };
    a[1..3].* = a[0..2].*;
    var b: [3]u8 = .{ 1, 2, 3 };
    b[0..2].* = b[1..3].*;
    return a[0] * 100 + a[1] * 10 + a[2] + b[0] + b[1] + b[2];
}
"#,
        120,
    );
}

#[test]
fn tuple_literals_hold_comptime_known_elements_as_comptime_fields() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var runtime: u32 = 42;
    _ = &runtime;
    const a, const b, const c, const d = .{ 123, runtime, 456, runtime };
    var r: u8 = 0;
    if (@TypeOf(a) == comptime_int and @TypeOf(c) == comptime_int) r += 1;
    if (@TypeOf(b) == u32) r += 2;
    if (b == 42 and d == 42) r += 4;
    if (comptime a == 123) r += 8;
    const t = .{ 7, runtime };
    if (t[0] == 7 and t[1] == 42) r += 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn values_of_one_possible_value_types_are_comptime_known() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var v: @Vector(4, u0) = @splat(0);
    var e: enum { only } = .only;
    _ = .{ &v, &e };
    comptime if (v[2] != 0 or e != .only) unreachable;
    return 3;
}
"#,
        3,
    );
}

#[test]
fn comptime_destructures_and_statements_run_at_comptime() {
    run_zig_both(
        r#"
const std = @import("std");
const assert = std.debug.assert;
pub fn main() u8 {
    comptime var x: f32 = undefined;
    comptime x, const y, var z, const w: u32 = .{ 0.5, 123, 456, 789 };
    _ = &z;
    comptime assert(@TypeOf(y) == comptime_int and @TypeOf(z) == comptime_int);
    comptime assert(@TypeOf(w) == u32 and x == 0.5 and w == 789);
    comptime var p, var q = .{ 1, 2 };
    comptime p, q = .{ q, p };
    // `p` is stored before `q` takes its value.
    comptime assert(p == 2 and q == 2);
    return 0;
}
"#,
        0,
    );
}

#[test]
fn concatenating_through_a_pointer_yields_a_pointer() {
    run_zig_both(
        r#"
const names: []const []const u8 = &.{ "ab", "c" };
pub fn main() u8 {
    const more = names ++ names;
    const arr = [_]u8{ 1, 2 } ++ [_]u8{ 1, 2 };
    comptime {
        if (@TypeOf(more) != *const [4][]const u8) @compileError("type");
        if (more[2].len != 2 or more[3][0] != 'c') @compileError("value");
        if (@TypeOf(arr) != [4]u8) @compileError("array");
        if (@TypeOf("ab" ++ "c") != *const [3:0]u8) @compileError("both sentinels");
        if (@TypeOf("ab" ++ [_]u8{1}) != *const [3:0]u8) @compileError("one sentinel");
        if (@TypeOf("ab" ++ [_:1]u8{1}) != *const [3]u8) @compileError("two sentinels");
        if (@TypeOf([_]u8{1} ++ [_]u8{2}) != [2]u8) @compileError("arrays");
        if (@TypeOf("ab" ++ "ab") != *const [4:0]u8) @compileError("sentinel");
    }
    return @intCast(more.len + arr[3]);
}
"#,
        6,
    );
}

#[test]
fn stores_into_comptime_vars_run_at_comptime() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const in: [4]type = .{ u8, u16, u32, u64 };
    comptime var out: [4]type = undefined;
    @memcpy(&out, &in);
    comptime var one: [2]type = undefined;
    one[1] = i8;
    comptime var s: []const []const u8 = &.{};
    s = s ++ @as([]const []const u8, &.{"x"});
    s = s ++ @as([]const []const u8, &.{"y"});
    if (comptime out[3] != u64 or one[1] != i8 or s.len != 2) @compileError("stores");
    return 0;
}
"#,
        0,
    );
}

#[test]
fn deferred_comptime_stores_see_their_block() {
    run_zig_both(
        r#"
const v = switch (block: {
    var x = 0;
    defer x = 1;
    break :block x;
}) {
    else => |i| i,
};
pub fn main() u8 {
    return v + 4;
}
"#,
        4,
    );
}

#[test]
fn comptime_conditions_that_are_not_known_are_errors() {
    for src in [
        "var rt: u8 = 3;\ncomptime { if (rt == 3) @compileError(\"read\"); }\npub fn main() void {}",
        "const std = @import(\"std\");\nvar rt: u8 = 3;\npub fn main() void { _ = comptime std.debug.assert(rt == 3); }",
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter()
                .any(|e| e.message == "unable to resolve comptime value"),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn comptime_method_calls_reach_functions_through_constant_declarations() {
    run_zig_both(
        r#"
const m = @This();
pub fn P(comptime T: type) type {
    return struct {
        parse: *const fn (u8) T,
        pub const twice = m.twice;
        pub const plus = m.plus;
    };
}
fn id(x: u8) u8 {
    return x;
}
pub const base: P(u8) = .{ .parse = id };
pub fn twice(comptime parser: anytype) P(u16) {
    return .{ .parse = struct {
        fn parse(x: u8) u16 {
            return @as(u16, parser.parse(x)) * 2;
        }
    }.parse };
}
pub fn plus(comptime parser: anytype, comptime n: u8) u8 {
    return parser.parse(n) + 1;
}
pub fn main() u8 {
    const p = comptime base.twice();
    return @intCast(p.parse(20) + comptime base.plus(1));
}
"#,
        42,
    );
}

#[test]
fn a_known_pointer_to_a_generic_function_calls_the_template() {
    run_zig_both(
        r#"
fn id(x: anytype) @TypeOf(x) { return x; }
const global = &id;
var result: u8 = 0;
fn write(x: anytype) void { result = x; }
pub fn main() u8 {
    const local = &write;
    const n = comptime global(@as(u8, 12));
    var x: u8 = 15;
    _ = &x;
    local(global(x) + n);
    return result + @call(.auto, global, .{x});
}
"#,
        42,
    );

    let errors = compile_errors(
        r#"
fn accept(_: anytype) void {}
pub fn main() void {
    var p = &accept;
    _ = &p;
    p(42);
}
"#,
    );
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("unable to resolve comptime value")),
        "{errors:?}"
    );
}

#[test]
fn a_coerced_generic_function_uses_its_signature_at_the_call() {
    run_zig_both(
        r#"
fn fixed(_: anytype, x: u8) u8 { return x; }
fn inferred(_: anytype, x: anytype) @TypeOf(x) {
    comptime if (@TypeOf(x) != u8) @compileError("parameter type");
    return x;
}
fn dependent(noalias _: *u8, x: usize) struct { x } {}
const alias: fn (anytype, u8) u16 = inferred;
pub fn main() u8 {
    _ = dependent;
    comptime if (@TypeOf(alias) != @TypeOf(inferred)) @compileError("alias");
    const a: fn (anytype, anytype) u8 = fixed;
    const b: fn (comptime_int, u8) u8 = a;
    const c: fn (anytype, u8) u16 = inferred;
    const n = comptime c({}, 10);
    var x: u8 = 12;
    _ = &x;
    return @intCast(b(0, 20) + n + c({}, x));
}
"#,
        42,
    );
}

#[test]
fn generic_function_coercion_checks_fixed_parameters_and_attributes() {
    for (params, dst) in [
        ("_: anytype", "u8"),
        ("_: u8", "anytype"),
        ("_: anytype", "comptime anytype"),
        ("_: type", "comptime type"),
        ("_: anytype, _: u8", "anytype, u16"),
        ("_: anytype, noalias _: *u8", "anytype, *u8"),
    ] {
        let src = alloc::format!(
            "fn g({params}) void {{}} pub fn main() void {{ const f: fn ({dst}) void = g; _ = f; }}"
        );
        let errors = compile_errors(&src);
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("expected type `fn")),
            "{src}: {errors:?}"
        );
    }
}

#[test]
fn an_optional_receiver_takes_an_address_and_an_inline_type_result_keeps_effects() {
    run_zig_both(
        r#"
const S = struct {
    n: u8,
    fn inc(self: ?*@This()) void { self.?.n += 1; }
};
inline fn bump(p: *u8) type {
    p.* += 1;
    return u8;
}
pub fn main() u8 {
    var s: S = .{ .n = 39 };
    s.inc();
    (&s).inc();
    const T = bump(&s.n);
    return @as(T, s.n);
}
"#,
        42,
    );
}

#[test]
fn an_optional_slice_uses_its_pointer_as_the_null_indicator() {
    run_zig_both(
        r#"
fn choose(p: ?[]const u8) ?[]const u8 { return p; }
pub fn main() u8 {
    if (@sizeOf(?[]u8) != 2 * @sizeOf(usize)) return 1;
    if (@sizeOf(?[]allowzero u8) != 3 * @sizeOf(usize)) return 2;
    if (choose(null) != null or choose("") == null) return 3;
    const p = choose("abc") orelse return 4;
    return @intCast(p.len + 39);
}
"#,
        42,
    );
}

#[test]
fn a_comptime_slice_preserves_its_address_and_length() {
    run_zig_both(
        r#"
fn save(comptime s: []const u8) *const []const u8 {
    return &struct { const data = s; }.data;
}
const a: []const u8 = @as(*const [2]u8, @ptrFromInt(0x1000));
pub fn main() u8 {
    const s = "abab";
    if (save(s[0..2]) == save(s[2..4])) return 1;
    if (save(s[2..4]) != save(s[2..4])) return 2;
    if (@intFromPtr(a.ptr) != 0x1000) return 3;
    return @intCast(a.len + 40);
}
"#,
        42,
    );
}

#[test]
fn a_c_pointer_orelse_takes_only_the_selected_branch() {
    run_zig_both(
        r#"
const Holder = struct { const @"void": ?*const type = &void; };
pub fn main() u8 {
    comptime if (Holder.void.?.* != void) @compileError("primitive");
    const p: [*c]const u8 = "*";
    const q: [*c]const u8 = null;
    if (q) |_| @compileError("null");
    const r = q orelse (p orelse @compileError("unreachable"));
    if (r) |ptr| return ptr[0] else @compileError("present");
}
"#,
        42,
    );
}

#[test]
fn type_info_preserves_function_alignment_and_error_name_order() {
    run_zig_both(
        r#"
extern fn aligned() align(32) callconv(.c) void;
pub fn main() u8 {
    const attrs = @typeInfo(@TypeOf(&aligned)).pointer.attrs;
    if (attrs.@"align" != 32 or attrs.@"addrspace" != .generic) return 1;
    if (@TypeOf(@breakpoint()) != void) return 2;
    if (@TypeOf(if (true) @panic("") else {}) != noreturn) return 3;
    const a: error{ Zebra, Ant } = undefined;
    const b: error{Bear} = undefined;
    const names = @typeInfo(@TypeOf(a, b)).error_set.error_names.?;
    if (names[0][0] != 'Z' or names[1][0] != 'A' or names[2][0] != 'B') return 4;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn generic_functions_have_function_types_with_generic_slots() {
    run_zig_both(
        r#"
const std = @import("std");
fn d(_: anytype) void {}
fn g(comptime T: type, x: T) T {
    return x;
}
fn h(comptime n: u8, x: anytype) [n]u8 {
    _ = x;
    return undefined;
}
fn ReturnType(comptime F: type) type {
    return @typeInfo(F).@"fn".return_type.?;
}
pub fn main() u8 {
    const fd = @typeInfo(@TypeOf(d)).@"fn";
    const fg = @typeInfo(@TypeOf(g)).@"fn";
    const fh = @typeInfo(@TypeOf(h)).@"fn";
    var ok = fd.is_generic and fd.param_types[0] == null and ReturnType(@TypeOf(d)) == void;
    ok = ok and fg.is_generic and fg.return_type == null and fg.param_types[0].? == type and fg.param_types[1] == null;
    ok = ok and fh.is_generic and fh.param_types[0].? == u8 and !@typeInfo(@TypeOf(main)).@"fn".is_generic;
    ok = ok and std.mem.eql(u8, @typeName(@TypeOf(g)), "fn (comptime type, anytype) anytype");
    ok = ok and std.mem.eql(u8, @typeName(@TypeOf(h)), "fn (comptime u8, anytype) anytype");
    ok = ok and std.mem.eql(u8, @typeName(fn (u8, ...) callconv(.c) void), "fn (u8, ...) callconv(.c) void");
    return if (ok) 42 else 1;
}
"#,
        42,
    );
}

#[test]
fn reading_an_inactive_field_of_a_comptime_known_union_is_diagnosed() {
    let want = "access of union field `fn` while field `pointer` is active";
    for src in [
        "pub fn main() u8 { return if (@typeInfo(*u8).@\"fn\".is_generic) 1 else 2; }",
        "pub fn main() u8 { return if (comptime @typeInfo(*u8).@\"fn\".is_generic) 1 else 2; }",
        "const U = union(enum) { pointer: u8, @\"fn\": u8 };\n\
         pub fn main() u8 { const u: U = .{ .pointer = 3 }; return comptime u.@\"fn\"; }",
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn in_comptime_is_true_only_in_a_comptime_scope() {
    run_zig_both(
        r#"
fn where() u8 {
    if (@inComptime()) {
        return 1;
    } else {
        return 2;
    }
}
fn guarded() u8 {
    if (@inComptime()) @compileError("reached at runtime");
    return 4;
}
const at_decl = where();
pub fn main() u8 {
    const folded = where();
    const forced = comptime where();
    return at_decl * 100 + forced * 10 + folded + guarded();
}
"#,
        116,
    );
}

#[test]
fn decl_literals_resolve_through_try_optionals_and_pointers() {
    run_zig_both(
        r#"
const S = struct {
    v: u8,
    var shared: S = .{ .v = 7 };
    fn start() error{Busy}!S {
        return .{ .v = 30 };
    }
    fn of(n: u8) S {
        return .{ .v = n };
    }
    fn get() *S {
        return &shared;
    }
};
fn run() !u8 {
    const a: S = try .start();
    const b: ?S = .of(4);
    const c: *S = .get();
    const d = comptime blk: {
        const x: S = try .start();
        break :blk x.v;
    };
    return a.v + b.?.v + c.v + d - 29;
}
pub fn main() u8 {
    return run() catch 0;
}
"#,
        42,
    );
}

#[test]
fn a_condition_decided_by_its_comptime_left_operand_selects_one_branch() {
    run_zig_both(
        r#"
const O = struct { a: u8 };
fn flags(rt: bool) u8 {
    var o: O = .{ .a = 1 };
    if (@hasField(O, "missing") and rt) o.missing = 5;
    if (!(@hasField(O, "a") or rt)) o.missing = 6;
    return o.a;
}
pub fn main() u8 {
    var rt = true;
    _ = &rt;
    return flags(rt) + 41;
}
"#,
        42,
    );
}

#[test]
fn a_while_continue_expression_sees_the_payload_capture() {
    run_zig_both(
        r#"
fn next(s: []const u8, from: usize) ?usize {
    var k = from;
    while (k < s.len) : (k += 1) {
        if (s[k] == ',') return k - from;
    }
    return null;
}
pub fn main() u8 {
    const s = "ab,cde,f,";
    var i: usize = 0;
    var n: u8 = 0;
    while (next(s, i)) |len| : (i += len + 1) {
        n = n * 10 + @as(u8, @intCast(len));
    }
    var m: u8 = 0;
    comptime var it: ?u8 = 0;
    inline while (it) |v| : (it = if (v < 2) v + 1 else null) m += 10;
    return n - 231 + m + 12;
}
"#,
        42,
    );
}

#[test]
fn return_address_is_the_callers_at_runtime_and_zero_at_comptime() {
    run_zig_both(
        r#"
noinline fn ra() usize {
    return @returnAddress();
}
pub fn main() u8 {
    const a = ra();
    const b = ra();
    const z = comptime @returnAddress();
    return if (a != 0 and b != 0 and a != b and z == 0) 42 else 1;
}
"#,
        42,
    );
}

#[test]
fn analysis_stops_after_a_loop_that_never_completes() {
    run_zig_both(
        r#"
const on = true;
fn f(x: u8) u8 {
    if (on or x == 0) {
        while (true) {
            if (x > 1) return 40;
            return 2;
        }
    }
    comptime unreachable;
}
fn g(x: u8) u8 {
    while (true) {
        if (x > 100) break;
        return 2;
    }
    return 7;
}
pub fn main() u8 {
    var x: u8 = 5;
    _ = &x;
    return f(x) + g(x);
}
"#,
        42,
    );
}

#[test]
fn an_errdefer_is_analyzed_only_on_returns_that_can_be_errors() {
    run_zig_both(
        r#"
fn make(fail: bool) !*const u8 {
    if (fail) return error.Nope;
    const p: *const u8 = &@as(u8, 40);
    errdefer comptime unreachable;
    return p;
}
fn count(fail: bool, n: *u8) !u8 {
    errdefer n.* += 1;
    if (fail) return error.Nope;
    return n.*;
}
pub fn main() u8 {
    var n: u8 = 1;
    _ = count(true, &n) catch {};
    const v = count(false, &n) catch 0;
    const p = make(false) catch return 1;
    return p.* + v;
}
"#,
        42,
    );
}

#[test]
fn a_comptime_known_function_value_is_called_directly() {
    run_zig_both(
        r#"
var total: u8 = 0;
fn defaultLog(comptime level: u8, comptime fmt: []const u8, args: anytype) void {
    _ = fmt;
    total += level + @as(u8, args.len);
}
fn twice(x: u8) u8 {
    return x * 2;
}
fn inc(x: u8) u8 {
    return x + 1;
}
const Options = struct {
    level: u8 = 2,
    logFn: fn (comptime level: u8, comptime fmt: []const u8, args: anytype) void = defaultLog,
    mapFn: fn (u8) u8 = twice,
};
const options: Options = .{};
const table = [_]fn (u8) u8{ twice, inc };
pub fn main() u8 {
    var x: u8 = 3;
    _ = &x;
    options.logFn(24, "x", .{});
    options.logFn(options.level, "y", .{ 1, 2 });
    total += options.mapFn(x) + table[1](x);
    return total + (if (options.level == 2) inc else twice)(x);
}
"#,
        42,
    );
}

#[test]
fn a_switch_on_a_comptime_operand_selects_a_generic_function() {
    run_zig_both(
        r#"
fn addT(comptime T: type, a: T, b: T) error{Overflow}!T {
    return a + b;
}
fn subT(comptime T: type, a: T, b: T) error{Overflow}!T {
    return a - b;
}
fn acc(comptime sign: enum { pos, neg }, x: u8) !u8 {
    const op = switch (sign) {
        .pos => addT,
        .neg => subT,
    };
    return try op(u8, x, 2);
}
pub fn main() u8 {
    var x: u8 = 21;
    _ = &x;
    return (acc(.pos, x) catch 0) + (acc(.neg, x) catch 0);
}
"#,
        42,
    );
}

#[test]
fn a_switch_prong_on_a_noreturn_union_field_is_not_analyzed() {
    run_zig_both(
        r#"
const Never = if (false) struct { x: u8 } else noreturn;
const Mode = union(enum) {
    plain: u8,
    fancy: Never,
    other: Never,
};
fn get(m: Mode) u8 {
    switch (m) {
        .plain => |v| return v,
        .fancy => |f| return f.x,
        inline .other => |o| return o.x,
    }
}
fn get2(m: Mode) u8 {
    return switch (m) {
        .plain => |v| v + 2,
        else => |f| f.x,
    };
}
pub fn main() u8 {
    var m: Mode = .{ .plain = 20 };
    _ = &m;
    return get(m) + get2(m);
}
"#,
        42,
    );
}

#[test]
fn a_switch_on_a_call_result_captures_the_payload_type() {
    run_zig_both(
        r#"
const Instruction = union(enum) {
    nop,
    register: struct {
        index: u8,
        rule: union(enum) {
            restore,
            offset: i64,
        },
    },
};
fn make(b: u8) !Instruction {
    if (b == 0) return error.Bad;
    return .{ .register = .{ .index = b, .rule = .{ .offset = 2 } } };
}
fn step(b: u8) !u8 {
    switch (try make(b)) {
        .nop => return 0,
        .register => |reg| return reg.index + switch (reg.rule) {
            .restore => 0,
            .offset => |o| @as(u8, @intCast(o)),
        },
    }
}
pub fn main() u8 {
    var b: u8 = 40;
    _ = &b;
    return step(b) catch 99;
}
"#,
        42,
    );
}

#[test]
fn a_labeled_switch_without_continue_selects_one_prong_of_a_comptime_operand() {
    run_zig_both(
        r#"
fn shl(comptime T: type, a: T, shift_amt: anytype) T {
    const casted: u8 = casted: switch (@typeInfo(T)) {
        .int => |info| {
            if (shift_amt < info.bits) break :casted @intCast(shift_amt);
            return 0;
        },
        .vector => |info| {
            const child_info = @typeInfo(info.child).int;
            if (shift_amt < child_info.bits) break :casted 1;
            return 0;
        },
        else => @compileError("unsupported type"),
    };
    return a << @intCast(casted);
}
fn pick(comptime n: u8) u8 {
    return sw: switch (n) {
        0 => 1,
        1 => break :sw 30,
        else => @compileError("unreachable prong"),
    };
}
pub fn main() u8 {
    var a: usize = 5;
    _ = &a;
    return @as(u8, @intCast(shl(usize, a, @as(usize, 2)))) + pick(1) + pick(0) - 9;
}
"#,
        42,
    );
}

#[test]
fn a_comptime_expression_that_writes_a_comptime_var_runs_once() {
    run_zig_both(
        r#"
const ArgState = struct {
    next_arg: usize = 0,
    fn nextArg(self: *@This(), pos: ?usize) ?usize {
        return pos orelse blk: {
            const a = self.next_arg;
            self.next_arg += 1;
            break :blk a;
        };
    }
};
fn pick(comptime n: usize, args: anytype) u8 {
    comptime var st: ArgState = .{};
    comptime var next: usize = 0;
    var sum: u8 = 0;
    comptime var k = 0;
    inline while (k < n) : (k += 1) {
        const idx = comptime st.nextArg(null) orelse @compileError("too few");
        const same = comptime blk: {
            const x = next;
            next += 1;
            break :blk x;
        };
        if (idx != same) return 0;
        sum = sum * 10 + args[idx];
    }
    return sum;
}
pub fn main() u8 {
    var a: u8 = 4;
    _ = &a;
    return pick(2, .{ a, @as(u8, 2) });
}
"#,
        42,
    );
}

#[test]
fn a_tuple_index_is_a_comptime_known_field_number() {
    for (src, msg) in [
        (
            "fn get(args: anytype, i: usize) u8 { return args[i]; }\npub fn main() u8 { var i: usize = 1; _ = &i; return get(.{ @as(u8, 4), @as(u8, 2) }, i); }",
            "a tuple index must be a comptime-known integer",
        ),
        (
            "pub fn main() u8 { const t = .{ @as(u8, 4), @as(u8, 2) }; return t[2]; }",
            "index 2 outside tuple of length 2",
        ),
        (
            "const S = struct { a: u8 };\npub fn main() u8 { var s: S = .{ .a = 1 }; _ = &s; return s[0]; }",
            "` does not support indexing",
        ),
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter().any(|e| e.message.ends_with(msg)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn a_comptime_tuple_field_is_known_through_a_runtime_tuple() {
    run_zig_both(
        r#"
fn scale(comptime k: u8, x: u8) u8 {
    return k * x;
}
fn spread(args: anytype) u8 {
    return scale(args[0], args[1]);
}
pub fn main() u8 {
    var x: u8 = 3;
    _ = &x;
    return spread(.{ 14, x });
}
"#,
        42,
    );
}

#[test]
fn comptime_slice_of_a_global_var_refers_to_the_global() {
    run_zig_both(
        r#"
const S = struct {
    var array: [2]u8 = .{ 1, 7 };
    const slice: []u8 = &array;
    const ptr: *[2]u8 = &array;
};
pub fn main() u8 {
    const same_slice: u8 = @intFromBool(@intFromPtr(S.slice.ptr) == @intFromPtr(&S.array));
    const same_ptr: u8 = @intFromBool(@intFromPtr(S.ptr) == @intFromPtr(&S.array));
    S.ptr[1] = 9;
    S.slice[0] = 4;
    return same_slice * 20 + same_ptr * 10 + S.array[0] + S.array[1] - 1;
}
"#,
        42,
    );
}

#[test]
fn memset_through_an_array_pointer_fills_elements_of_the_array() {
    run_zig_both(
        r#"
const S = struct { x: bool };
pub fn main() u8 {
    var bytes: [20]u8 = undefined;
    @memset(&bytes, 'A');
    var words: [20]u32 = undefined;
    @memset(&words, 1234);
    var structs: [5]S = undefined;
    @memset(&structs, .{ .x = true });
    var arrays: [5][1]u8 = undefined;
    @memset(&arrays, .{9});
    var guard: [3]u8 = .{ 1, 2, 3 };
    _ = &guard;
    if (bytes[0] != 'A' or bytes[19] != 'A') return 1;
    if (words[0] != 1234 or words[19] != 1234) return 2;
    if (!structs[2].x or !structs[4].x) return 3;
    if (arrays[0][0] != 9 or arrays[4][0] != 9) return 4;
    return guard[0] + guard[1] + guard[2] + 36;
}
"#,
        42,
    );
}

#[test]
fn builtin_call_applies_a_function_to_an_argument_tuple() {
    run_zig_both(
        r#"
var calls: u8 = 0;
fn add(a: u8, b: u8) u8 {
    return a + b;
}
fn scale(comptime k: u8, x: u8) u8 {
    return k * x;
}
fn makeArgs(x: u8) struct { u8, u8 } {
    calls += 1;
    return .{ x, 1 };
}
fn spread(f: anytype, args: anytype) u8 {
    return @call(.auto, f, args);
}
pub fn main() u8 {
    var x: u8 = 3;
    _ = &x;
    const a = @call(.auto, add, .{ x, 4 });
    const b = spread(scale, .{ 2, x });
    const c = @call(.never_inline, add, makeArgs(x));
    const d = @call(.compile_time, scale, .{ 3, 5 });
    return a + b + c + d + calls * 8 + 2;
}
"#,
        42,
    );
}

/// A required call cannot depend on the optimizer recognizing a sibling call.
/// Large and aliased arguments must be read before the parameter slots change.
#[test]
fn required_tail_calls_reuse_the_frame_with_stack_and_struct_arguments() {
    let src = r#"
const P = struct { x: u64, y: u64 };
const T = struct { x: u64, y: u64, z: u64 };
fn deep(n: u64, a: u64, p: P) u64 {
    if (n == 0) return a +% p.x +% 3 *% p.y;
    const q: P = .{ .x = p.y, .y = p.x +% 1 };
    return @call(.always_tail, deep, .{ n - 1, a +% n, q });
}
fn cycle(n: u64, a: T, b: T) u64 {
    if (n == 0) return a.x +% a.y *% 2 +% a.z *% 3 +% b.x *% 4;
    return @call(.always_tail, back, .{ n - 1, b, a });
}
fn back(n: u64, a: T, b: T) u64 {
    return bridge(n, a, b);
}
inline fn bridge(n: u64, a: T, b: T) u64 {
    return @call(.always_tail, cycle, .{ n, a, b });
}
fn reorder(a: T) T {
    return @call(.always_tail, finish, .{ T{ .x = a.z, .y = a.y, .z = a.x } });
}
fn finish(a: T) T {
    return a;
}
fn swap(a: P) P {
    return @call(.always_tail, pair, .{ P{ .x = a.y, .y = a.x } });
}
fn pair(a: P) P {
    return a;
}
fn rot(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64, i: u64) u64 {
    if (n == 0) return a +% b *% 2 +% c *% 3 +% d *% 4 +% e *% 5 +% f *% 6 +% g *% 7 +% h *% 8 +% i *% 9;
    return @call(.always_tail, rev, .{ n - 1, b, c, d, e, f, g, h, i, a +% n });
}
fn rev(n: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64, i: u64) u64 {
    return @call(.always_tail, rot, .{ n, a, b, c, d, e, f, g, h, i });
}
var count: u64 = 1_000_000;
pub fn main() u8 {
    const n = count;
    if (@as(u8, @truncate(deep(n, 1, .{ .x = 2, .y = 5 }))) != 178) return 1;
    const a: T = .{ .x = 1, .y = 2, .z = 3 };
    const b: T = .{ .x = 4, .y = 5, .z = 6 };
    if (cycle(n + 1, a, b) != 36) return 2;
    if (reorder(b).x != 6) return 4;
    if (swap(.{ .x = n, .y = 11 }).y != n) return 5;
    if (@as(u8, @truncate(rot(n, 1, 2, 3, 4, 5, 6, 7, 8, 9))) != 245) return 3;
    return 0;
}
"#;
    let target = Target::LinuxX64;
    let opts = CompileOptions::default().with_target(target);
    let prog = compile_source_with_options(src, &opts).expect("compile tail calls");
    let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&prog, target, false, true)
        .expect("verify tail calls");
    let calls = || {
        funcs
            .iter()
            .flat_map(|f| &f.insts)
            .filter_map(|i| i.call_operands())
            .filter(|c| c.must_tail)
    };
    assert!(calls().any(|c| c.args.len() == 10));
    assert!(calls().any(|c| c.arg_aggs.iter().any(Option::is_some)));
    #[cfg(feature = "std")]
    {
        assert_eq!(run_zig_jit(src), 0);
        assert_eq!(run_zig_opt(src), 0);
    }
    let shorter = src
        .replace("1_000_000", "16_384")
        .replace("!= 178", "!= 18")
        .replace("!= 245", "!= 31");
    assert_eq!(run_zig_vm(&shorter), 0);
    let bad = r#"
fn first(n: u64) u64 { return n; }
fn second(n: u64, a: u64) u64 { return @call(.always_tail, first, .{ n +% a }); }
pub fn main() u8 { return @truncate(second(30, 2)); }
"#;
    let errs = compile_errors(bad);
    assert!(
        errs.iter()
            .any(|e| e.message.contains("unable to perform tail call")),
        "{errs:?}"
    );
}

/// The modifier of `@call` is a comptime `std.builtin.CallModifier`, read by
/// value: a literal, a constant, a container member, or a comptime parameter.
/// `.compile_time` calls at comptime, `.always_inline` inlines the call, so
/// a result of comptime-known arguments is comptime-known, and `.always_tail`
/// returns the call's result from the caller, a million levels deep in
/// constant stack.
#[test]
fn call_modifiers_act_by_their_value() {
    run_zig_both(
        r#"
const std = @import("std");
const Mod = std.builtin.CallModifier;
const T = struct {
    const ct: Mod = .compile_time;
    const ai: Mod = .always_inline;
};
fn f(n: u32) u32 {
    return n * 3;
}
fn h() u8 {
    return if (@inComptime()) 1 else 2;
}
fn w(p: *u32) void {
    p.* = 1;
}
fn v(p: *u32) void {
    defer p.* += 10;
    _ = @call(.always_tail, w, .{p});
    p.* += 100;
}
fn tail(comptime m: Mod, n: u32) u32 {
    return @call(m, f, .{n});
}
fn run(comptime m: Mod, k: u32) u32 {
    return @call(m, f, .{k});
}
fn ict(comptime m: Mod) u8 {
    return @call(m, h, .{});
}
fn len(comptime m: Mod) usize {
    const a: [@call(m, f, .{4})]u8 = undefined;
    return a.len;
}
pub fn main() u8 {
    var k: u32 = 4;
    _ = &k;
    var bad: u8 = 0;
    const named: Mod = .compile_time;
    const a: [@call(named, f, .{4})]u8 = undefined;
    const b: [@call(T.ai, f, .{4})]u8 = undefined;
    const c: [@call(.always_inline, f, .{4})]u8 = undefined;
    if (a.len + b.len + c.len + len(.compile_time) + len(.always_inline) != 60) bad |= 1;
    inline for (.{ .auto, .never_tail, .never_inline, .no_suspend, .always_inline }) |m| {
        if (run(m, k) != 12) bad |= 2;
    }
    inline for (.{ .auto, .never_tail, .never_inline, .no_suspend, .always_tail, .always_inline }) |m| {
        if (tail(m, k) != 12) bad |= 4;
        if (ict(m) != 2) bad |= 8;
    }
    if (ict(.compile_time) != 1 or @call(T.ct, h, .{}) != 1 or @call(named, h, .{}) != 1) bad |= 16;
    var x: u32 = 0;
    v(&x);
    if (x != 1) bad |= 32;
    if (comptime @call(.always_tail, f, .{4}) + @call(.always_inline, f, .{4}) != 24) bad |= 64;
    return bad;
}
"#,
        0,
    );
    #[cfg(feature = "std")]
    let deep = r#"
fn deep(n: u64, a: u64, b: u64, c: u64) u64 {
    if (n == 0) return a +% b *% 3 +% c *% 5;
    return @call(.always_tail, deep, .{ n - 1, b, c, a +% n });
}
pub fn main() u8 {
    var n: u64 = 1_000_000;
    _ = &n;
    return @intFromBool(deep(n, 1, 2, 3) != 1500002166684);
}
"#;
    #[cfg(feature = "std")]
    {
        assert_eq!(run_zig_jit(deep), 0, "JIT mismatch");
        assert_eq!(run_zig_opt(deep), 0, "JIT -O mismatch");
    }
    let pre = "const std = @import(\"std\");\nfn f(n: u32) u32 { return n * 3; }\ninline fn g(n: u32) u32 { return n; }\n";
    for (body, want) in [
        (
            "const m: std.builtin.CallModifier = .compile_time; var k: u32 = 4; _ = &k; return @intCast(@call(m, f, .{k}));",
            "unable to resolve comptime value",
        ),
        (
            "const r = @call(.never_inline, f, .{4}); const a: [r]u8 = undefined; return @intCast(a.len);",
            "unable to resolve comptime value",
        ),
        (
            "var k: u32 = 4; _ = &k; return @intCast(@call(.always_tail, f, .{k}));",
            "expected type `u8`, found `u32`",
        ),
        (
            "var k: u32 = 4; _ = &k; return @intCast(@call(.never_inline, g, .{k}));",
            "cannot perform inline call with 'never_inline' modifier",
        ),
        (
            "return @intCast(@call(.sometimes, f, .{4}));",
            "has no member named `sometimes`",
        ),
        (
            "const M = enum { auto }; return @intCast(@call(M.auto, f, .{4}));",
            "expected type `std.builtin.CallModifier`",
        ),
        (
            "var m: std.builtin.CallModifier = .auto; _ = &m; return @intCast(@call(m, f, .{4}));",
            "unable to resolve comptime value",
        ),
    ] {
        let errs = compile_errors(&format!("{pre}pub fn main() u8 {{ {body} }}"));
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
        assert_eq!(errs.len(), 1, "{body}: {errs:?}");
    }
}

/// An enum literal coerces to an enum only when it names one of its tags:
/// in a comptime constant, a struct initializer, a field default, a comptime
/// argument, and an optional, as in a run-time body.
#[test]
fn an_enum_literal_coerces_only_to_a_tag_it_names() {
    let pre = "const E = enum { a, b };\nconst T = struct { e: E = .a };\nfn mk(comptime t: T) u8 {\n    return @intFromEnum(t.e);\n}\n";
    for body in [
        "const x: E = .bogus;\npub fn main() u8 {\n    return @intFromEnum(x);\n}\n",
        "const v: T = .{ .e = .bogus };\npub fn main() u8 {\n    return @intFromEnum(v.e);\n}\n",
        "const D = struct { e: E = .bogus };\npub fn main() u8 {\n    const d: D = .{};\n    return @intFromEnum(d.e);\n}\n",
        "pub fn main() u8 {\n    return mk(.{ .e = .bogus });\n}\n",
        "pub fn main() u8 {\n    const x: ?E = .bogus;\n    return @intFromEnum(x.?);\n}\n",
    ] {
        let errs = compile_errors(&format!("{pre}{body}"));
        let want = "enum `root.E` has no member named `bogus`";
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
        assert_eq!(errs.len(), 1, "{body}: {errs:?}");
    }
}

/// The bundled `std.builtin` declares what Zig 0.17.1's `std.lang` does,
/// and the types of the builtins' options are usable by name.
#[test]
fn std_builtin_declares_the_lang_declarations() {
    run_zig_both(
        r#"
const std = @import("std");
const builtin = @import("builtin");
const B = std.builtin;
const names = [_][]const u8{
    "assembly", "StackTrace", "GlobalLinkage", "SymbolVisibility", "AtomicOrder", "ReduceOp",
    "AtomicRmwOp", "CodeModel", "OptimizeMode", "Optimize", "CallingConvention", "AddressSpace",
    "SourceLocation", "TypeId", "Type", "FloatMode", "Endian", "Signedness", "OutputMode",
    "LinkMode", "UnwindTables", "WasiExecModel", "CallModifier", "VaListAarch64", "VaListAlpha",
    "VaListArm", "VaListHexagon", "VaListPowerPc", "VaListS390x", "VaListSh", "VaListX86_64",
    "VaListXtensa", "VaList", "PrefetchOptions", "ExportOptions", "ExternOptions", "BranchHint",
    "CompilerBackend", "TestFn", "panic",
};
pub fn main() u8 {
    var bad: u8 = 0;
    const decls = @typeInfo(B).@"struct".decl_names;
    if (decls.len != names.len) bad |= 1;
    inline for (names) |n| {
        if (!@hasDecl(B, n)) bad |= 2;
    }
    const m: B.Optimize = .ReleaseFast;
    if (m != .fast or B.OptimizeMode != B.Optimize or !std.mem.eql(u8, @tagName(builtin.mode), "debug")) bad |= 4;
    switch (builtin.mode) {
        .debug => {},
        .safe, .fast, .small => bad |= 4,
    }
    const e: B.ExternOptions = .{ .name = "x", .decoration = .{ .descriptor = .{ .set = 1, .binding = 2 } } };
    if (e.decoration.?.descriptor.binding != 2 or e.linkage != .strong) bad |= 8;
    const c: B.assembly.Clobbers = .{ .memory = true };
    const bits = switch (builtin.cpu.arch) {
        .x86_64 => 195,
        .aarch64 => 310,
        else => 1,
    };
    if (@bitSizeOf(@TypeOf(c)) != bits or !c.memory) bad |= 16;
    const p: B.PrefetchOptions = .{};
    if (p.locality != 3 or p.rw != .read or p.cache != .data) bad |= 32;
    if (@intFromEnum(B.CodeModel.kernel) + @intFromEnum(B.BranchHint.cold) != 5) bad |= 64;
    return bad;
}
"#,
        0,
    );
}

/// The options of `@atomicLoad`, `@atomicStore`, `@atomicRmw`, `@reduce`,
/// `@setFloatMode`, `@setRuntimeSafety`, `@branchHint`, `@prefetch`, and
/// `@export` are read by value: named constants act as the literals do, at
/// run time and at comptime.
#[test]
fn builtin_options_are_read_by_value() {
    run_zig_both(
        r#"
const std = @import("std");
const B = std.builtin;
const S = struct {
    const off = false;
    const cold: B.BranchHint = .cold;
    const op: B.ReduceOp = .Add;
    const fm: B.FloatMode = .optimized;
};
var g: u32 = 7;
fn h() callconv(.c) c_int {
    return 1;
}
comptime {
    const o: B.ExportOptions = .{ .name = "named_export_options", .linkage = .weak };
    @export(&h, o);
}
fn k(c: bool) u8 {
    if (c) {
        @branchHint(S.cold);
        return 1;
    }
    return 0;
}
fn sum(v: @Vector(4, u8)) u8 {
    @setFloatMode(S.fm);
    @setRuntimeSafety(S.off);
    return @reduce(S.op, v);
}
pub fn main() u8 {
    const acq: B.AtomicOrder = .acquire;
    const rel: B.AtomicOrder = .release;
    const add: B.AtomicRmwOp = .Add;
    @atomicStore(u32, &g, 9, rel);
    _ = @atomicRmw(u32, &g, add, 1, .monotonic);
    const po: B.PrefetchOptions = .{ .rw = .write, .locality = 1 };
    @prefetch(&g, po);
    var v: @Vector(4, u8) = .{ 1, 2, 3, 4 };
    _ = &v;
    const folded = comptime sum(.{ 10, 20, 30, 40 });
    var r: u32 = @atomicLoad(u32, &g, acq) + sum(v) + k(false);
    r += folded;
    return @intCast(r - 120);
}
"#,
        0,
    );
}

/// Each option is coerced to its `std.builtin` type and must be
/// comptime-known, and the atomic orders follow Zig's rules for each builtin.
#[test]
fn builtin_options_are_checked_by_value() {
    let pre = "const std = @import(\"std\");\nconst B = std.builtin;\nconst O = enum { seq_cst, cold };\nvar g: u32 = 7;\nfn f(x: u8) u8 { return x; }\nfn id(comptime T: type, x: T) T { return x; }\nfn h() callconv(.c) void {}\n";
    for (body, want) in [
        (
            "_ = @atomicLoad(u32, &g, .release);",
            "@atomicLoad atomic ordering must not be release or acq_rel",
        ),
        (
            "@atomicStore(u32, &g, 4, .acq_rel);",
            "@atomicStore atomic ordering must not be acquire or acq_rel",
        ),
        (
            "_ = @atomicRmw(u32, &g, .Add, 1, .unordered);",
            "@atomicRmw atomic ordering must not be unordered",
        ),
        (
            "_ = @cmpxchgStrong(u32, &g, 3, 4, .monotonic, .seq_cst);",
            "failure atomic ordering must be no stricter than success",
        ),
        (
            "_ = @cmpxchgWeak(u32, &g, 3, 4, .unordered, .unordered);",
            "success atomic ordering must be monotonic or stricter",
        ),
        (
            "_ = @cmpxchgWeak(u32, &g, 3, 4, .seq_cst, .release);",
            "failure atomic ordering must not be release or acq_rel",
        ),
        (
            "_ = @atomicLoad(u32, &g, O.seq_cst);",
            "expected type `std.builtin.AtomicOrder`, found `root.O`",
        ),
        (
            "_ = @atomicLoad(u32, &g, .bogus);",
            "has no member named `bogus`",
        ),
        (
            "var o: B.AtomicOrder = .seq_cst; _ = &o; _ = @atomicLoad(u32, &g, o);",
            "unable to resolve comptime value",
        ),
        (
            "var o: B.AtomicRmwOp = .Add; _ = &o; _ = @atomicRmw(u32, &g, o, 1, .seq_cst);",
            "unable to resolve comptime value",
        ),
        (
            "var v: @Vector(2, u8) = .{ 1, 2 }; _ = &v; var o: B.ReduceOp = .Add; _ = &o; _ = @reduce(o, v);",
            "unable to resolve comptime value",
        ),
        (
            "@setFloatMode(O.seq_cst);",
            "expected type `std.builtin.FloatMode`, found `root.O`",
        ),
        (
            "var m: B.FloatMode = .strict; _ = &m; @setFloatMode(m);",
            "unable to resolve comptime value",
        ),
        (
            "@setRuntimeSafety(id(bool, false));",
            "unable to resolve comptime value",
        ),
        ("@setRuntimeSafety(1);", "expected type `bool`"),
        (
            "@branchHint(O.cold);",
            "expected type `std.builtin.BranchHint`",
        ),
        (
            "@prefetch(&g, .{ .locality = 4 });",
            "cannot represent integer value",
        ),
        (
            "@prefetch(&g, .{ .rw = .bogus });",
            "has no member named `bogus`",
        ),
        ("@prefetch(g, .{});", "expected pointer, found `u32`"),
        (
            "comptime { @export(&h, .{ .name = \"\" }); }",
            "exported symbol name cannot be empty",
        ),
        (
            "const a = comptime @call(.never_inline, f, .{1}); _ = a;",
            "unable to perform 'never_inline' call at compile-time",
        ),
        (
            "const a = comptime @call(.never_tail, f, .{1}); _ = a;",
            "unable to perform 'never_tail' call at compile-time",
        ),
    ] {
        let errs = compile_errors(&format!("{pre}pub fn main() void {{ {body} }}"));
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
        assert_eq!(errs.len(), 1, "{body}: {errs:?}");
    }
    let rt = "_ = @call(.never_inline, f, .{1}); const a = @call(.never_tail, f, .{2}); _ = a;";
    run_zig_both(&format!("{pre}pub fn main() u8 {{ {rt} return 0; }}"), 0);
}

/// `@FieldType` names a field's type wherever it stands, and reports an
/// error of its operands as itself.
#[test]
fn field_type_is_a_comptime_builtin() {
    run_zig_both(
        "const S = struct { a: u8 = 0, b: u16 = 0 };\npub fn main() u8 {\n    _ = @FieldType(S, \"a\");\n    return @sizeOf(@FieldType(S, \"b\")) - 2;\n}\n",
        0,
    );
    for (arg, want) in [
        ("\"c\"", "no field named `c`"),
        ("@compileError(\"probe\")", "probe"),
    ] {
        let src = format!(
            "const S = struct {{ a: u8 }};\npub fn main() void {{\n    _ = @FieldType(S, {arg});\n}}\n"
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{arg}: {errs:?}"
        );
    }
}

#[test]
fn comptime_bitcast_reinterprets_the_bytes_of_the_source() {
    run_zig_both(
        r#"
const P = extern struct { a: u16, b: u16 };
pub fn main() u8 {
    const w = comptime @as(u32, @bitCast(P{ .a = 0x1234, .b = 0x5678 }));
    const arr = comptime @as([4]u8, @bitCast(@as(u32, 0x04030201)));
    const back = comptime @as(P, @bitCast(@as(u32, 0x00020001)));
    const v = comptime @as(@Vector(2, u16), @bitCast(@as(u32, 0x00090008)));
    const f = comptime @as(f32, @bitCast([4]u8{ 0, 0, 0x80, 0x3f }));
    if (w != 0x56781234) return 1;
    if (arr[0] != 1 or arr[3] != 4) return 2;
    if (back.a != 1 or back.b != 2) return 3;
    if (v[0] != 8 or v[1] != 9) return 4;
    if (f != 1.0) return 5;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn f16_constants_round_to_nearest_even() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var d: f64 = 0.3;
    _ = &d;
    const h: f16 = 0.3;
    const from_d: f16 = @floatCast(d);
    if (@as(u16, @bitCast(h)) != 0x34cd or h != from_d) return 1;
    if (@as(u16, @bitCast(@as(f16, 65519.0))) != 0x7bff) return 2;
    if (@as(u16, @bitCast(@as(f16, 65520.0))) != 0x7c00) return 3;
    if (@as(u16, @bitCast(@as(f16, 2.98023223876953125e-8))) != 0) return 4;
    if (@as(u16, @bitCast(@as(f16, 2.99e-8))) != 1) return 5;
    if (@as(u16, @bitCast(@as(f16, 6.1e-5))) != 0x03ff) return 6;
    return 42;
}
"#,
        42,
    );
}

/// A run-time `f32` or `f64` narrows to `f16` once, to nearest even, as a
/// conversion instruction does: a tie in the subnormal range goes to even,
/// an `f64` is not rounded to `f32` first, and a NaN becomes the quiet NaN
/// with its sign and leading payload. Widening follows the target.
/// The `f16` operations, which run in `f32`, give the quiet NaN.
#[test]
fn a_runtime_f16_conversion_rounds_once_and_quiets_a_nan() {
    run_zig_both(
        r#"
fn h(v: anytype) u16 {
    return @bitCast(@as(f16, @floatCast(v)));
}
fn w(b: u16) u32 {
    return @bitCast(@as(f32, @as(f16, @bitCast(b))));
}
pub fn main() u8 {
    const x64 = @import("builtin").cpu.arch == .x86_64;
    var halves = [_][2]u32{
        .{ 0x7c01, if (x64) 0x7f802000 else 0x7fc02000 },
        .{ 0xfd55, if (x64) 0xffaaa000 else 0xffeaa000 }, .{ 0x0001, 0x33800000 },
        .{ 0x03ff, 0x387fc000 }, .{ 0x8400, 0xb8800000 },
    };
    var singles = [_][2]u32{
        .{ 0x7fc00000, 0x7e00 }, .{ 0x7f800001, 0x7e00 }, .{ 0xffc12345, 0xfe09 },
        .{ 0x7f800000, 0x7c00 }, .{ 0x33000000, 0x0000 }, .{ 0x33400000, 0x0001 },
        .{ 0x33c00000, 0x0002 }, .{ 0x3f801000, 0x3c00 }, .{ 0x3f803000, 0x3c02 },
        .{ 0x477ff000, 0x7c00 }, .{ 0x477fefff, 0x7bff }, .{ 0x80000001, 0x8000 },
    };
    var doubles = [_][2]u64{
        .{ 0x3ff0020000010000, 0x3c01 }, .{ 0x3ff0020000000000, 0x3c00 },
        .{ 0x7ff8000000000000, 0x7e00 }, .{ 0xfff0000000000001, 0xfe00 },
        .{ 0x3e60000000000000, 0x0000 }, .{ 0x3e60000000000001, 0x0001 },
        .{ 0x40effdffffffffff, 0x7bff },
    };
    var n: f16 = @import("std").math.nan(f16);
    var x: f16 = -9.69;
    _ = .{ &halves, &singles, &doubles, &n, &x };
    for (halves, 31..) |c, i| if (w(@intCast(c[0])) != c[1]) return @intCast(i);
    for (singles, 1..) |c, i| if (h(@as(f32, @bitCast(c[0]))) != c[1]) return @intCast(i);
    for (doubles, 20..) |c, i| if (h(@as(f64, @bitCast(c[0]))) != c[1]) return @intCast(i);
    if (@as(u16, @bitCast(n * x)) != 0x7e00 or @as(u16, @bitCast(n + x)) != 0x7e00) return 30;
    return 42;
}
"#,
        42,
    );
}

/// Check both targets on every host, including the signaling bit in the
/// widened payload. An intermediate conversion through `f32` could quiet
/// the NaN when converting again to `f64`.
#[test]
fn widening_a_signaling_f16_follows_the_target_at_runtime_and_comptime() {
    const SRC: &str = r#"
const x64 = @import("builtin").cpu.arch == .x86_64;
fn check(bits: u16, single: u32, double: u64) bool {
    const h: f16 = @bitCast(bits);
    const f: f32 = @floatCast(h);
    const d: f64 = @floatCast(h);
    return @as(u32, @bitCast(f)) == single and @as(u64, @bitCast(d)) == double;
}
fn verify(bits: u16) bool {
    const single = if (x64) 0xff802000 else 0xffc02000;
    const double = if (x64) 0xfff0040000000000 else 0xfff8040000000000;
    return check(bits, single, double);
}
pub fn main() u8 {
    var bits: u16 = 0xfc01;
    _ = &bits;
    if (!verify(bits)) return 1;
    if (comptime !verify(0xfc01)) return 2;
    if (!check(0xfe01, 0xffc02000, 0xfff8040000000000)) return 3;
    if (!check(0x0001, 0x33800000, 0x3e70000000000000)) return 4;
    return 42;
}
"#;
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let prog = compile_source_with_options(SRC, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(SRC, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), 42, "{target:?}");
    }
    run_zig_both(SRC, 42);
}

/// A typed float coerces only to a type that gives back its bits, so a NaN
/// that loses its payload or its signaling bit is rejected.
#[test]
fn a_comptime_float_conversion_quiets_a_nan() {
    run_zig_both(
        r#"
fn n16(v: anytype) u16 {
    return @bitCast(@as(f16, @floatCast(v)));
}
pub fn main() u8 {
    const s32: f32 = @bitCast(@as(u32, 0x7f800001));
    const s64: f64 = @bitCast(@as(u64, 0x7ff0000000000001));
    const s128: f128 = @bitCast(@as(u128, 0x7fff0000000000000000000000000001));
    const q16: f16 = @bitCast(@as(u16, 0x7e01));
    const same: f32 = @floatCast(s32);
    const wide: f64 = @floatCast(s32);
    const coerced: f32 = q16;
    if (comptime n16(s32) != 0x7e00 or n16(s64) != 0x7e00 or n16(s128) != 0x7e00) return 1;
    if (@as(u32, @bitCast(same)) != 0x7f800001) return 2;
    if (@as(u64, @bitCast(wide)) != 0x7ff8000020000000) return 3;
    if (@as(u32, @bitCast(coerced)) != 0x7fc02000) return 4;
    return 42;
}
"#,
        42,
    );
    const SRC: &str = r#"
fn signaling() f32 {
    const s: f16 = @bitCast(@as(u16, 0x7c01));
    return s;
}
fn payload() f32 {
    const d: f64 = @bitCast(@as(u64, 0x7ff8000000000001));
    return d;
}
pub fn main() void {
    _ = .{ signaling(), payload() };
}
"#;
    let errs = compile_errors(SRC);
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let expected = ["type `f32` cannot represent float value `nan`"; 2];
    assert_eq!(msgs, expected, "{}", format_errors(SRC, &errs));
}

/// The transcendental builtins compute with Zig's compiler-rt routines at run
/// time, on scalars and vector lanes, and at comptime: `@exp` and `@tan` of
/// these `f32` operands give compiler-rt's results, which differ in the last
/// place from a correctly rounded one. An `f16` goes through the `f32` routine.
#[test]
fn float_builtins_compute_with_compiler_rt() {
    run_zig_both(
        r#"
fn bits(x: f32) u32 {
    return @bitCast(x);
}
pub fn main() u8 {
    var v: @Vector(2, f32) = .{ 0.3, 4.4 };
    var s: f32 = 0.4;
    var h: f16 = 0.3;
    _ = .{ &v, &s, &h };
    const e = @exp(v);
    const t = @tan(v);
    if (bits(e[0]) != 0x3facc82c or bits(@exp(s)) != 0x3fbef41c) return 1;
    if (bits(t[1]) != 0x40462a2f) return 2;
    if (bits(comptime @exp(@as(f32, 0.3))) != 0x3facc82c) return 3;
    if (bits(comptime @tan(@as(f32, 1.1))) != 0x3ffb7d40) return 4;
    if (@as(u16, @bitCast(@exp(h))) != @as(u16, @bitCast(comptime @exp(@as(f16, 0.3))))) return 5;
    return 42;
}
"#,
        42,
    );
}

/// The bundled compiler-rt parses and declares the routine of each
/// transcendental builtin for every width that computes through one.
#[test]
fn bundled_compiler_rt_declares_every_float_routine() {
    let src = crate::zig::stdlib::COMPILER_RT_SOURCE;
    assert!(crate::zig::parser::parse(src).is_ok());
    for family in ["sin", "cos", "tan", "exp", "exp2", "log", "log2", "log10"] {
        for bits in [32, 64, 80, 128] {
            assert!(
                src.contains(&format!("pub fn {family}_f{bits}(")),
                "{family}_f{bits}"
            );
        }
    }
    use crate::zig::rt_routines::{RtOp, conversion, routine};
    use RtOp::*;
    let target = crate::badc_codegen::target::Target::LinuxAarch64;
    let ops = [
        Add, Sub, Mul, Div, Fmod, Sqrt, Floor, Ceil, Trunc, Round, Fma,
    ];
    let names = ops
        .iter()
        .flat_map(|&op| [80, 128].map(|b| routine(op, b, target)));
    let casts = [
        (16, 128),
        (32, 128),
        (64, 128),
        (80, 128),
        (16, 80),
        (64, 80),
        (128, 80),
    ];
    let casts = casts.map(|(f, t)| conversion(f, t, target));
    for name in names.chain(casts) {
        let name = name.expect("a routine for every operation and conversion");
        assert!(src.contains(&format!("pub fn {name}(")), "{name}");
    }
    let x64 = crate::badc_codegen::target::Target::LinuxX64;
    let narrow = ops
        .iter()
        .flat_map(|&op| [32, 64].map(|b| routine(op, b, x64)));
    for name in narrow.flatten() {
        assert!(src.contains(&format!("pub fn {name}(")), "{name}");
    }
}

/// `f32` and `f64` NaN results at run time and at comptime follow the
/// target's instructions: on aarch64 a signaling NaN operand propagates and
/// a fused multiply-add takes its addend first; on x86-64 the first NaN
/// propagates, the default NaN is negative, and compiler-rt's routines
/// round to an integer, keeping a NaN unchanged, and compute fused
/// multiply-adds. The remainder is compiler-rt's on both.
#[test]
fn narrow_float_nans_follow_the_target_at_run_time_and_comptime() {
    run_zig_both(
        r#"
const std = @import("std");
const builtin = @import("builtin");
fn Other(comptime T: type) type {
    return if (T == f32) f64 else f32;
}
fn ops(comptime T: type, qn: T, q2: T, sn: T, zero: T, one: T, inf: T) [29]T {
    return .{
        zero / zero, qn + sn, sn + qn, one - qn, sn - zero, qn * sn, sn / qn, qn / sn,
        @rem(one, zero), @rem(sn, one), @rem(qn, sn), @sqrt(sn), @sqrt(-one),
        @floor(sn), @ceil(sn), @trunc(sn), @round(sn),
        @mulAdd(T, qn, sn, one), @mulAdd(T, one, one, sn), @mulAdd(T, sn, one, qn),
        @mulAdd(T, qn, one, sn), @mulAdd(T, zero, inf, qn), @mulAdd(T, zero, inf, one),
        @floatCast(@as(Other(T), @floatCast(sn))), -one * inf + inf, qn + one, one + sn, sn * qn,
        @mulAdd(T, qn, one, q2),
    };
}
fn want(comptime T: type, x64: bool) [29]u64 {
    const fb = std.math.floatFractionalBits(T);
    const top: u64 = ((1 << std.math.floatExponentBits(T)) - 1) << fb;
    const quiet: u64 = 1 << (fb - 1);
    const q = top | quiet | 0x123 << (fb - 12);
    const q2 = top | quiet | 0x89a << (fb - 12);
    const s = top | 0x567 << (fb - 12);
    const sq = s | quiet;
    const d = top | quiet;
    if (x64) {
        const nd = d | 1 << (@bitSizeOf(T) - 1);
        const z_sn = if (T == f32) sq else s;
        return .{ nd, q, sq, q, sq, q, sq, q, nd, sq, q, sq, nd, s, s, s, s, q, z_sn, sq, q, nd, nd, sq, nd, q, sq, sq, q };
    }
    return .{ d, sq, sq, q, sq, sq, sq, sq, d, sq, sq, sq, d, sq, sq, sq, sq, sq, sq, sq, sq, d, d, sq, d, q, sq, sq, q2 };
}
fn check(comptime T: type) u8 {
    const U = @Int(.unsigned, @bitSizeOf(T));
    const fb = std.math.floatFractionalBits(T);
    const top: U = ((1 << std.math.floatExponentBits(T)) - 1) << fb;
    const qn_c: T = @bitCast(top | 1 << (fb - 1) | 0x123 << (fb - 12));
    const q2_c: T = @bitCast(top | 1 << (fb - 1) | 0x89a << (fb - 12));
    const sn_c: T = @bitCast(top | 0x567 << (fb - 12));
    var qn = qn_c;
    var q2 = q2_c;
    var sn = sn_c;
    var zero: T = 0.0;
    var one: T = 1.0;
    var inf = std.math.inf(T);
    _ = .{ &qn, &q2, &sn, &zero, &one, &inf };
    const rt = ops(T, qn, q2, sn, zero, one, inf);
    const ct = comptime ops(T, qn_c, q2_c, sn_c, 0.0, 1.0, std.math.inf(T));
    const w = want(T, builtin.cpu.arch == .x86_64);
    for (rt, ct, w, 0..) |r, c, e, i| {
        if (@as(U, @bitCast(r)) != e) return @intCast(i + 1);
        if (@as(U, @bitCast(c)) != e) return @intCast(i + 31);
    }
    return 0;
}
pub fn main() u8 {
    const a = check(f32);
    if (a != 0) return a;
    const b = check(f64);
    if (b != 0) return b + 100;
    return 42;
}
"#,
        42,
    );
}

/// `f80` and `f128` NaN results at run time and at comptime match Zig's:
/// compiler-rt's routines compute them, but for the x87 instructions that
/// compute `f80` arithmetic, square roots and widenings on x86-64. A NaN
/// operand gives the first one quieted (the x87: the greater fraction), an
/// invalid operation the positive default NaN (the x87: the negative one),
/// rounding and conversions into `f80` and `f128` keep a signaling NaN.
#[test]
#[cfg(feature = "linker")]
fn wide_float_nans_match_compiler_rt_at_run_time_and_comptime() {
    run_zig_both(
        r#"
const std = @import("std");
const builtin = @import("builtin");
fn Other(comptime T: type) type {
    return if (T == f80) f128 else f80;
}
fn ops(comptime T: type, qn: T, sn: T, zero: T, one: T, inf: T, d: f64) [17]T {
    return .{
        zero / zero, qn + sn, sn + qn, one - qn, @rem(one, zero), @sqrt(sn), @sqrt(-one),
        @floatCast(d), @floor(sn), @round(sn), @mulAdd(T, qn, sn, one),
        @mulAdd(T, zero, inf, one), @mulAdd(T, one, one, sn),
        @floatCast(@as(Other(T), @floatCast(sn))), sn - zero, qn * sn, sn / qn,
    };
}
fn want(comptime T: type, x87: bool) [17]u128 {
    const fb = std.math.floatFractionalBits(T);
    const top: u128 = if (T == f80) 0xffff << 63 else 0x7fff << 112;
    const sign: u128 = 1 << (@bitSizeOf(T) - 1);
    const quiet: u128 = 1 << (fb - 1);
    const q = top | quiet | 0x1234 << (fb - 20);
    const s = top | 0x5678 << (fb - 20);
    const sq = s | quiet;
    const def = top | quiet;
    const d = top | 0x5678 << (fb - 52);
    if (x87) return .{ def | sign, q, q, q, def | sign, sq, def | sign, d | quiet, s, s, q, def, s, s, sq, q, q };
    const sqrt_sn = if (T == f128) def else sq;
    return .{ def, q, sq, q | sign, def, sqrt_sn, def, d, s, s, q, def, s, s, sq, q, sq };
}
fn check(comptime T: type) u8 {
    const U = @Int(.unsigned, @bitSizeOf(T));
    const fb = std.math.floatFractionalBits(T);
    const top: U = if (T == f80) 0xffff << 63 else 0x7fff << 112;
    const qn_c: T = @bitCast(top | 1 << (fb - 1) | 0x1234 << (fb - 20));
    const sn_c: T = @bitCast(top | 0x5678 << (fb - 20));
    const d_c: f64 = @bitCast(@as(u64, 0x7ff0000000005678));
    var qn = qn_c;
    var sn = sn_c;
    var zero: T = 0.0;
    var one: T = 1.0;
    var inf = std.math.inf(T);
    var d = d_c;
    _ = .{ &qn, &sn, &zero, &one, &inf, &d };
    const rt = ops(T, qn, sn, zero, one, inf, d);
    const ct = comptime ops(T, qn_c, sn_c, 0.0, 1.0, std.math.inf(T), d_c);
    const w = want(T, T == f80 and builtin.cpu.arch == .x86_64);
    for (rt, ct, w, 0..) |r, c, e, i| {
        if (@as(U, @bitCast(r)) != e) return @intCast(i + 1);
        if (@as(U, @bitCast(c)) != e) return @intCast(i + 21);
    }
    return 0;
}
pub fn main() u8 {
    const a = check(f128);
    if (a != 0) return a;
    const b = check(f80);
    if (b != 0) return b + 50;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn std_math_float_constants_cover_f16() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    if (@as(u16, @bitCast(std.math.inf(f16))) != 0x7c00) return 1;
    if (@as(u16, @bitCast(std.math.floatMax(f16))) != 0x7bff) return 2;
    if (@as(u16, @bitCast(std.math.floatEps(f16))) != 0x1400) return 3;
    if (@as(u16, @bitCast(std.math.floatMin(f16))) != 0x0400) return 4;
    if (@as(u16, @bitCast(std.math.floatTrueMin(f16))) != 0x0001) return 5;
    if (@as(u32, @bitCast(std.math.floatTrueMin(f32))) != 1) return 6;
    if (@as(u64, @bitCast(std.math.floatTrueMin(f64))) != 1) return 7;
    if (!std.math.isNan(std.math.nan(f16))) return 8;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn float_min_max_and_reduce_return_the_operand_that_is_not_nan() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    var nan = std.math.nan(f32);
    var one: f32 = 1.0;
    var h: f16 = 2.0;
    var g: f16 = -1.0;
    var hn = std.math.nan(f16);
    var v: @Vector(4, f64) = .{ std.math.nan(f64), 3.0, -1.0, std.math.nan(f64) };
    _ = .{ &nan, &one, &h, &g, &hn, &v };
    if (@min(nan, one) != 1.0 or @min(one, nan) != 1.0) return 1;
    if (@max(one, nan) != 1.0 or @max(nan, one) != 1.0) return 2;
    if (@min(h, hn) != 2.0 or @max(hn, h) != 2.0) return 3;
    if (@min(h, g) != -1.0 or @max(h, g) != 2.0) return 4;
    if (@reduce(.Min, v) != -1.0 or @reduce(.Max, v) != 3.0) return 5;
    if (comptime @min(std.math.nan(f64), 2.0) != 2.0) return 6;
    if (comptime @max(2.0, std.math.nan(f64)) != 2.0) return 7;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn bit_size_of_an_array_counts_the_value_bits_of_each_element() {
    run_zig_both(
        r#"
pub fn main() u8 {
    if (@bitSizeOf([3]u7) != 21) return 1;
    if (@bitSizeOf([2:0]u8) != 24) return 2;
    if (@bitSizeOf([0]u32) != 0) return 3;
    if (@bitSizeOf([2]u0) != 0) return 4;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn bitcast_skips_element_padding_in_nested_arrays_and_vectors() {
    run_zig_both(
        r#"
fn check(n: u20, input: [2][4]bool) u8 {
    const v: @Vector(4, u5) = @bitCast(n);
    const a: [5]u4 = @bitCast(v);
    if (a[0] != 2 or a[1] != 14 or a[2] != 5 or a[3] != 6 or a[4] != 0) return 1;
    const b: u20 = @bitCast(a);
    if (b != n) return 2;
    const bits: u8 = @bitCast(input);
    if (bits != 0xa3) return 3;
    const flags: [2][4]bool = @bitCast(bits);
    if (!flags[0][0] or flags[0][2] or !flags[1][3]) return 4;
    const c: [2]@Vector(2, u5) = @bitCast(a);
    if (@as(u20, @bitCast(c)) != n or c[0][1] != v[1] or c[1][0] != v[2]) return 5;
    return 0;
}
pub fn main() u8 {
    const flags = [2][4]bool{ .{true, true, false, false}, .{false, true, false, true} };
    if (@bitSizeOf([3]u7) != 21) return 6;
    if (comptime check(0x065e2, flags) != 0) return 7;
    var x: u20 = 0x065e2;
    _ = &x;
    return check(x, flags);
}
"#,
        0,
    );
}

#[test]
fn ordered_nan_comparisons_and_fused_vector_operations_at_comptime() {
    run_zig_both(
        r#"
fn check(comptime T: type) !void {
    const nan: T = @floatCast(@as(f32, @bitCast(@as(u32, 0x7fc01234))));
    const V = @Vector(2, T);
    const x = V{ nan, 1.5 };
    const y = V{ 5.0, nan };
    if (nan < nan or nan <= 5 or 5 >= nan or nan > 5) return error.Ordered;
    if (@reduce(.Or, x <= y) or @reduce(.Or, x > y)) return error.Ordered;
    const a = V{ 5.5, 2.0 };
    const b = V{ 2.5, -1.5 };
    const c = V{ 6.25, 2.0 };
    const r = @mulAdd(V, a, b, c);
    if (r[0] != 20 or r[1] != -1) return error.Value;
}
pub fn main() u8 {
    comptime {
        for (.{f16, f32, f64, f80, f128}) |T| check(T) catch unreachable;
    }
    return 0;
}
"#,
        0,
    );
}

#[test]
fn a_wide_packed_value_uses_its_entire_backing_integer() {
    run_zig_both(
        r#"
const S = packed struct(u200) { a: u129, b: i71 };
const U = packed union(u200) { x: u200, y: i200 };
const E = enum(i200) { min = -(1 << 199) };

fn check() u8 {
    const raw: u200 = (1 << 200) - 1;
    const s: S = .{ .a = (1 << 129) - 1, .b = -1 };
    const t: S = @fromBackingInt(raw);
    if (@backingInt(s) != raw or t.a != s.a or t.b != -1 or t != s) return 1;
    const x: U = .{ .x = raw };
    const y: U = .{ .y = -1 };
    if (x != y or @backingInt(y) != raw or @as(U, @fromBackingInt(raw)) != y) return 2;
    if (@as(E, @fromBackingInt(@as(i200, -(1 << 199)))) != .min) return 3;
    return 0;
}
pub fn main() u8 { return comptime check(); }
"#,
        0,
    );
}

#[test]
fn bitcast_between_different_bit_sizes_is_an_error() {
    for src in [
        "pub fn main() u8 { var x: u16 = 1; _ = &x; const y: u32 = @bitCast(x); return @truncate(y); }",
        "pub fn main() u8 { const y = comptime @as(u32, @bitCast(@as(u16, 1))); return @truncate(y); }",
        "pub fn main() u8 { var a: [3]u8 = .{ 1, 2, 3 }; _ = &a; const y: u32 = @bitCast(a); return @truncate(y); }",
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("@bitCast size mismatch")),
            "{errs:?}"
        );
    }
}

#[test]
fn parameters_of_comptime_only_aggregate_types_are_comptime() {
    run_zig_both(
        r#"
const std = @import("std");
const U = union(enum) { t: type, n: u32 };
fn size(u: U) usize {
    return switch (u) {
        .t => |t| @sizeOf(t),
        .n => |n| n,
    };
}
fn second(us: [2]U) usize {
    return size(us[1]);
}
fn payload(e: error{X}!U) usize {
    return size(e catch return 0);
}
fn childIsStruct(t: std.builtin.Type) bool {
    return t == .pointer and @typeInfo(t.pointer.child) == .@"struct";
}
const S = struct { a: u32 };
pub fn main() u8 {
    if (size(.{ .t = u64 }) != 8 or size(.{ .n = 5 }) != 5) return 1;
    if (second(.{ .{ .n = 1 }, .{ .t = u16 } }) != 2) return 2;
    if (payload(U{ .t = u32 }) != 4) return 3;
    if (!childIsStruct(@typeInfo(*S)) or childIsStruct(@typeInfo(*u8))) return 4;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn comptime_call_arguments_take_the_parameter_type_as_result_type() {
    run_zig_both(
        r#"
const U = union(enum) { t: type, n: u32 };
fn opt(o: ?U) usize {
    const u = o orelse return 100;
    return switch (u) {
        .t => |t| @sizeOf(t),
        .n => |n| n,
    };
}
fn eu(e: error{X}!U) usize {
    const u = e catch return 100;
    return switch (u) {
        .t => |t| @sizeOf(t),
        .n => |n| n,
    };
}
pub fn main() u8 {
    if (comptime opt(.{ .t = u16 }) != 2) return 1;
    if (opt(.{ .t = u32 }) != 4 or opt(null) != 100) return 2;
    if (comptime eu(.{ .n = 7 }) != 7) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn slice_len_and_ptr_reach_through_a_pointer() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var arr = [_]u8{ 1, 2, 3 };
    var s: []u8 = &arr;
    const p = &s;
    const pp = &p;
    if (p.len != 3) return 1;
    if (p.ptr[1] != 2) return 2;
    if (pp.*.len != 3) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn typeof_reads_the_signature_of_an_extern_or_indirect_call() {
    run_zig_both(
        r#"
const File = extern struct {
    field: u8,
    extern fn status([*c]const @This(), code: c_int) c_short;
};
extern fn open([*c]const u8, ...) [*c]File;
extern fn read([*c]File) c_int;
fn testReturnType(comptime F: type, f: F) @TypeOf(f(1)) {
    return 42;
}
fn id(x: u8) u8 { return x; }
pub fn main() u8 {
    comptime {
        if (@TypeOf(open("x", @as(c_int, 1)).*) != File) @compileError("file");
        if (@TypeOf(open("y").*.field) != u8) @compileError("field");
        if (@TypeOf((&File{ .field = 3 }).status(1)) != c_short) @compileError("status");
        if (@TypeOf(read(null)) != c_int) @compileError("read");
        if (@TypeOf(@as([*c]u8, null).*) != u8) @compileError("null");
    }
    var f: *const fn(u8) u8 = &id;
    _ = &f;
    return testReturnType(@TypeOf(f), f) - 42;
}
"#,
        0,
    );
}

#[test]
fn typeof_does_not_run_a_call_on_a_run_time_value() {
    run_zig_both(
        r#"
const It = struct {
    items: []u32,
    i: usize = 0,
    fn next(self: *It) ?*u32 {
        if (self.i >= self.items.len) return null;
        self.i += 1;
        return &self.items[self.i - 1];
    }
};
pub fn main() u8 {
    var data = [_]u32{ 7, 8 };
    var it = It{ .items = &data };
    const info = @typeInfo(@TypeOf(it.next().?.*));
    if (info != .int or info.int.bits != 32) return 1;
    if (@sizeOf(@TypeOf(it.next().?.*)) != 4) return 2;
    if (it.i != 0) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn std_fmt_formats_floats() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    var x: f32 = 0.1;
    var y: f64 = -1234.5e10;
    var w: f64 = 1.5e-7;
    var h: f16 = 0.3;
    _ = .{ &x, &y, &w, &h };
    var buf: [128]u8 = undefined;
    const s = std.fmt.bufPrint(&buf, "{d} {d} {d} {d} {d:.2} {e} {d} {d}", .{ x, y, w, h, @as(f64, 2.719), y, @as(f64, 100.0), std.math.inf(f64) }) catch return 1;
    if (!std.mem.eql(u8, s, "0.1 -12345000000000 0.00000015 0.3 2.72 -1.2345e13 100 inf")) return 2;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn std_fmt_takes_a_leading_zero_in_the_width_as_the_fill() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    var buf: [64]u8 = undefined;
    const s = std.fmt.bufPrint(&buf, "{d:02}:{d:03}|{d:>3}|{d:0<3}", .{ @as(u8, 5), @as(u32, 7), @as(u8, 1), @as(u8, 9) }) catch return 1;
    if (!std.mem.eql(u8, s, "05:007|  1|900")) return 2;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn std_hash_map_iterators_sort_unstable_and_math_cast() {
    run_zig_both(
        r#"
const std = @import("std");
fn lt(_: void, a: u32, b: u32) bool {
    return a < b;
}
pub fn main() u8 {
    var m = std.StringHashMap(u32).init(std.heap.page_allocator);
    defer m.deinit();
    m.put("x", 1) catch return 1;
    m.put("y", 2) catch return 1;
    var sum: u32 = 0;
    var ki = m.keyIterator();
    while (ki.next()) |k| sum += k.*[0];
    var vi = m.valueIterator();
    while (vi.next()) |v| sum += v.*;
    if (sum != 'x' + 'y' + 3) return 2;
    const kv = m.fetchRemove("x") orelse return 3;
    if (kv.value != 1 or m.count() != 1 or m.fetchRemove("x") != null) return 4;
    var xs = [_]u32{ 3, 1, 2 };
    std.mem.sortUnstable(u32, &xs, {}, lt);
    if (xs[0] != 1 or xs[2] != 3) return 5;
    if (std.math.cast(u8, @as(u32, 300)) != null) return 6;
    if (std.math.cast(u8, @as(i32, -1)) != null) return 7;
    if (std.math.cast(u8, @as(u32, 200)).? != 200) return 8;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn std_io_file_reads_through_a_reader_and_send_file_all() {
    let src = r#"
const std = @import("std");
pub fn main() !u8 {
    var threaded: std.Io.Threaded = .init_single_threaded;
    const io = threaded.io();
    const file = std.Io.Dir.cwd().openFile(io, "/nonexistent/badc-test", .{}) catch return 42;
    defer file.close(io);
    var rbuf: [16]u8 = undefined;
    var reader = file.reader(io, &rbuf);
    var obuf: [64]u8 = undefined;
    var w = std.Io.Writer.fixed(&obuf);
    _ = try w.sendFileAll(&reader, .unlimited);
    return 1;
}
"#;
    if let Err(errs) = compile_source(src) {
        panic!("Zig compile failed:\n{}", format_errors(src, &errs));
    }
}

#[test]
fn std_fmt_formats_u128_above_the_i128_range() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    var c: u128 = 0xffffffffffffffffffffffffffffffff;
    var d: i128 = -170141183460469231731687303715884105728;
    _ = .{ &c, &d };
    var buf: [128]u8 = undefined;
    const s = std.fmt.bufPrint(&buf, "{} {x} {}", .{ c, c >> 64, d }) catch return 1;
    if (!std.mem.eql(u8, s, "340282366920938463463374607431768211455 ffffffffffffffff -170141183460469231731687303715884105728")) return 2;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn a_comptime_int_outside_the_i64_range_takes_i128_at_run_time() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    const k = -170141183460469231731687303715884105728;
    const m = 0x7fff_ffff_ffff_ffff_ffff;
    var buf: [96]u8 = undefined;
    const s = std.fmt.bufPrint(&buf, "{} {x}", .{ k, m }) catch return 1;
    if (!std.mem.eql(u8, s, "-170141183460469231731687303715884105728 7fffffffffffffffffff")) return 2;
    return 42;
}
"#,
        42,
    );
}

/// The operand of `-` has no result type, so a comptime-known
/// `comptime_int` operand negates exactly whatever its magnitude, and the
/// result takes the other operand's type in a comparison, as in Zig.
#[test]
fn negating_a_comptime_int_expression_is_exact() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var v: i128 = -(1 << 127);
    _ = &v;
    if (v != -(1 << 127)) return 1;
    var w: i64 = 0;
    _ = &w;
    if (w == -(1 << 63)) return 2;
    const c = -((1 << 127) - 1);
    if (v >= c) return 3;
    if (-(1 << 128) + (1 << 128) != 0) return 4;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn comptime_integers_beyond_i128_are_exact() {
    run_zig_both(
        r#"
const std = @import("std");
const wide: u256 = (1 << 255) | 7;
const low: u8 = @truncate(wide);
const big = 0b1_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000_0000;
pub fn main() u8 {
    const shifted: u8 = (1 << 200) >> 195;
    const back: u128 = std.math.maxInt(u128) * 3 / 3;
    const top: u64 = @truncate((1 << 128) >> 64);
    if (low != 7 or shifted != 32 or top != 0 or !(big > 0)) return 1;
    if (-(1 << 130) + (1 << 130) - 1 != -1) return 2;
    if (back != std.math.maxInt(u128) or (1 << 127) != @as(u128, 1) << 127) return 3;
    if (@as(f64, 1 << 128) != 3.402823669209385e38) return 4;
    const k = std.math.minInt(i128);
    var buf: [128]u8 = undefined;
    const s = std.fmt.bufPrint(&buf, "{} {}", .{ std.math.maxInt(u128), k }) catch return 5;
    if (!std.mem.eql(u8, s, "340282366920938463463374607431768211455 -170141183460469231731687303715884105728")) return 6;
    return 42;
}
"#,
        42,
    );
    for (src, want) in [
        (
            "pub fn main() u8 { const x: u128 = 1 << 128; _ = x; return 0; }",
            "type `u128` cannot represent integer value `340282366920938463463374607431768211456`",
        ),
        (
            "pub fn main() u8 { const x: u8 = @intCast((1 << 140) >> 132); return x; }",
            "type `u8` cannot represent integer value `256`",
        ),
        (
            "pub fn main() u8 { const x = (1 << 200) << 70000; _ = x; return 0; }",
            "shift amount `70000` is too large",
        ),
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn a_container_constant_that_cannot_be_evaluated_is_reported_at_its_declaration() {
    for (init, want) in [
        (
            "@truncate(@as(f32, 1.0))",
            "expected integer or vector, found `f32`",
        ),
        ("@truncate(source)", "unable to evaluate the value of `low`"),
    ] {
        let src = format!(
            "extern var source: u32; const low: u8 = {init}; pub fn main() u8 {{ return low; }}"
        );
        let errs = compile_errors(&src);
        assert!(errs.iter().any(|e| e.message.contains(want)), "{errs:?}");
        assert!(
            !errs.iter().any(|e| e.message.contains("undeclared")),
            "{errs:?}"
        );
    }
}

#[test]
fn comptime_vector_operations_follow_the_scalar_rules_in_each_lane() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const a: @Vector(3, u32) = .{ 3, 40, 7 };
    const b: @Vector(3, u32) = .{ 1, 3, 7 };
    const s = comptime a << @as(@Vector(3, u5), .{ 2, 1, 0 });
    const q = comptime a / b;
    const r = comptime a % b;
    const m = comptime a * @as(@Vector(3, u32), @splat(2));
    const eq = comptime a == b;
    if (@TypeOf(eq) != @Vector(3, bool)) return 1;
    if (comptime @reduce(.And, a == a) != true) return 2;
    if (comptime @reduce(.Or, a < b) != false) return 3;
    if (!eq[2] or eq[0]) return 4;
    return @intCast(s[0] + s[1] + s[2] + q[1] + r[1] + m[2] - 60);
}
"#,
        12 + 80 + 7 + 13 + 1 + 14 - 60,
    );
}

#[test]
fn a_break_from_a_loops_else_branch_leaves_the_loop() {
    run_zig_both(
        r#"
fn find(arr: []const u32, x: u32) bool {
    return label: for (arr) |y| {
        if (y == x) break :label false;
    } else {
        break :label true;
    };
}
fn count(n: u32) u32 {
    var i: u32 = 0;
    return w: while (i < n) : (i += 1) {
        if (i == 100) break :w 0;
    } else {
        break :w i + 1;
    };
}
pub fn main() u8 {
    const arr: []const u32 = &.{ 1, 3, 10 };
    if (!find(arr, 5) or find(arr, 3)) return 1;
    if (comptime !find(&.{ 1, 3, 10 }, 5)) return 2;
    if (count(4) != 5 or comptime count(4) != 5) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn comptime_break_leaves_a_run_time_block() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var c = true;
    _ = &c;
    var reached = false;
    blk: {
        if (c) {
            comptime break :blk;
        }
        reached = true;
    }
    if (reached) return 1;
    const v: u8 = b: {
        if (c) comptime break :b 40 + 2;
        break :b 0;
    };
    return v;
}
"#,
        42,
    );
}

#[test]
fn std_math_rotates_integers_of_any_width() {
    run_zig_both(
        r#"
const std = @import("std");
const math = std.math;
pub fn main() u8 {
    if (math.Log2Int(u1) != u0 or math.Log2Int(u8) != u3 or math.Log2Int(u9) != u4) return 1;
    if (math.Log2Int(u128) != u7 or math.Log2Int(u256) != u8) return 2;
    var x: u128 = 0x40000000000000000000000000000000;
    _ = &x;
    if (math.rotl(u128, x, @as(u8, 1)) != 0x80000000000000000000000000000000) return 3;
    if (math.rotl(u128, x, @as(u8, 2)) != 1) return 4;
    if (math.rotr(u7, 0b0000011, @as(u8, 1)) != 0b1000001) return 5;
    if (math.rotl(u8, 0x81, @as(u8, 9)) != 0x03) return 6;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn a_field_of_a_tagged_union_type_is_its_tag_value() {
    run_zig_both(
        r#"
const U = union(enum) { One: void, Two: bool, Three: u32 };
fn pick(u: U) u32 {
    return switch (u) {
        U.One => 1,
        U.Two => |x| if (x) 2 else 0,
        U.Three => |n| n,
    };
}
pub fn main() u8 {
    if (pick(.{ .One = {} }) != 1 or pick(.{ .Two = true }) != 2 or pick(.{ .Three = 30 }) != 30) return 1;
    if (@field(U, "Two") != U.Two or U.Three != .Three) return 2;
    const t: @typeInfo(U).@"union".tag_type.? = U.Three;
    if (t != .Three) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn a_containers_backing_and_tag_types_see_its_declarations() {
    run_zig_both(
        r#"
const U = union(Tag) {
    pub const Tag = enum { a, b };
    a: u8,
    b: u16,
};
const E = enum(Int) {
    pub const Int = u8;
    x,
    y,
};
const P = packed struct(Backing) {
    pub const Backing = u16;
    lo: u8,
    hi: u8,
};
pub fn main() u8 {
    var u = U{ .b = 7 };
    _ = &u;
    switch (u) {
        .a => return 1,
        .b => |v| if (v != 7) return 2,
    }
    if (@sizeOf(E) != 1 or @bitSizeOf(P) != 16 or @typeInfo(P).@"struct".backing_integer.? != u16) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn std_meta_args_tuple_and_mem_order_z() {
    run_zig_both(
        r#"
const std = @import("std");
fn add(a: u8, b: u16) u32 {
    return a + b;
}
pub fn main() u8 {
    const Args = std.meta.ArgsTuple(@TypeOf(add));
    if (@typeInfo(Args).@"struct".field_types[1] != u16) return 1;
    const args: Args = .{ 30, 12 };
    const r = @call(.auto, add, args);
    if (std.mem.orderZ(u8, "abc", "abd") != .lt or std.mem.orderZ(u8, "ab", "ab") != .eq) return 2;
    if (std.mem.orderZ(u8, "abc", "ab") != .gt) return 3;
    return @intCast(r);
}
"#,
        42,
    );
}

#[test]
fn a_copy_of_a_one_possible_value_local_is_comptime_known() {
    run_zig_both(
        r#"
const assert = @import("std").debug.assert;
pub fn main() u8 {
    var x: u0 = 0;
    _ = &x;
    const y = @as(u8, x);
    const z = @as(u8, @truncate(x));
    comptime assert(y == 0 and z == 0);
    return 42;
}
"#,
        42,
    );
}

#[test]
fn typeof_analyzes_its_operand_without_evaluating_it() {
    run_zig_both(
        r#"
const assert = @import("std").debug.assert;
var calls: u8 = 0;
fn bump() anyerror!i32 {
    calls += 1;
    return 5;
}
pub fn main() u8 {
    var c: u8 = 1;
    _ = &c;
    const T = @TypeOf(bump() catch undefined);
    comptime assert(T == i32);
    const U = @TypeOf(if (c == 0) @as(u16, 1) else undefined);
    comptime assert(U == u16);
    const V = @TypeOf(if (c == 0) @as(u8, 1) else @as(u32, 2));
    comptime assert(V == u32);
    var o: ?u64 = 3;
    _ = &o;
    comptime assert(@TypeOf(if (o) |v| v else 0) == u64);
    return if (calls == 0) 42 else 1;
}
"#,
        42,
    );
}

#[test]
fn comparisons_of_types_are_comptime_known_as_arguments() {
    run_zig_both(
        r#"
fn f(b: bool) u8 {
    return if (b) 1 else 0;
}
pub fn main() u8 {
    const T = struct { u32 };
    var k: u8 = 38;
    _ = &k;
    return k + f(u8 != u16) + f(!(u8 == u16)) + f(T == T) + f(u8 == u16) + f(.a != .b);
}
"#,
        42,
    );
}

#[test]
fn a_known_length_slice_dereferences_and_coerces_as_an_array_pointer() {
    run_zig_both(
        r#"
fn sum(p: *const [3]u16) u16 { return p[0] + p[1] + p[2]; }
pub fn main() u8 {
    const a: []const u16 = &.{ 1, 2, 3 };
    const b: [:0]const u16 = &.{ 4, 5, 6 };
    const x = a.*;
    const y = &b.*;
    const z: *const [3]u16 = b;
    if (@TypeOf(x) != [3]u16 or @TypeOf(y) != *const [3:0]u16) return 1;
    if (x[1] != 2 or y[2] != 6 or y[3] != 0 or z[1] != 5) return 2;
    if (sum(a) != 6 or sum(b) != 15) return 3;
    comptime {
        var data: [3]u16 = .{ 1, 2, 3 };
        const view: []u16 = &data;
        const ptr: *[3]u16 = view;
        ptr[2] = 11;
        if (view[2] != 11) @compileError("write through alias");
    }
    return 0;
}
"#,
        0,
    );
    for ty in ["*const [2]u16", "*[3]u16", "*const [3:0]u16"] {
        let src = format!(
            "pub fn main() void {{ const s: []const u16 = &.{{1,2,3}}; const a: {ty} = s; _ = a; }}"
        );
        assert!(!compile_errors(&src).is_empty(), "{src}");
    }
}

#[test]
fn dereferencing_a_slice_or_a_non_pointer_is_an_error() {
    for (src, want) in [
        (
            "pub fn main() u8 { var n: usize = 2; _ = &n; const s: []const u8 = \"abc\"[0..n]; return s.*; }",
            "index syntax required for slice type `[]const u8`",
        ),
        (
            "pub fn main() u8 { const p: [*]const u8 = \"abc\"; return p.*; }",
            "index syntax required for unknown-length pointer type `[*]const u8`",
        ),
        (
            "pub fn main() u8 { var x: u8 = 1; _ = &x; return x.*; }",
            "cannot dereference non-pointer type `u8`",
        ),
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn the_length_of_a_runtime_array_is_comptime_known() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var s = "abc";
    _ = &s;
    const with_sentinel = s[0 .. s.len + 1].*;
    comptime if (@TypeOf(with_sentinel) != [4]u8) unreachable;
    return with_sentinel[3] + 42;
}
"#,
        42,
    );
}

#[test]
fn runtime_operands_concatenate_by_their_comptime_lengths() {
    run_zig_both(
        r#"
const assert = @import("std").debug.assert;
fn side(n: *u8) [2]u8 {
    n.* += 1;
    return .{ n.*, 9 };
}
pub fn main() u8 {
    var a: [2]u3 = .{ 1, 7 };
    var b: [3:69]u8 = .{ 200, 225, 255 };
    _ = .{ &a, &b };
    const c = a ++ b;
    comptime assert(@TypeOf(c) == [5:69]u8);
    if (c[1] != 7 or c[4] != 255 or @as([*]const u8, &c)[5] != 69) return 1;
    var n: u8 = 0;
    const d = side(&n) ++ side(&n);
    if (n != 2 or d[0] != 1 or d[2] != 2) return 2;
    const p = &a ++ "xy".*;
    comptime assert(@TypeOf(p) == *const [4:0]u8);
    if (p[3] != 'y') return 3;
    var t: struct { u32, []const u8 } = .{ 1, "foo" };
    _ = &t;
    const tt = t ++ .{ @as(u8, 5), true };
    if (tt.len != 4 or tt[0] != 1 or tt[2] != 5 or !tt[3] or tt[1][2] != 'o') return 4;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn string_literal_types_keep_their_sentinels() {
    run_zig_both(
        r#"
const std = @import("std");
const E = enum { first };
pub fn main() u8 {
    const tag = @tagName(E.first);
    const err = @errorName(error.Bad);
    const s = "something";
    comptime std.debug.assert(@TypeOf(tag) == *const [5:0]u8 and @TypeOf(err) == *const [3:0]u8);
    comptime std.debug.assert(@TypeOf(s.ptr) == [*:0]const u8);
    if (!std.mem.eql(u8, @typeName([*:0]const u8), "[*:0]const u8")) return 1;
    if (!std.mem.eql(u8, @typeName(*align(4) volatile u8), "*align(4) volatile u8")) return 2;
    if (!std.mem.eql(u8, @typeName([3:0]u8), "[3:0]u8")) return 3;
    if (s.ptr[9] != 0 or tag[4] != 't') return 4;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn src_names_the_module_and_the_enclosing_function() {
    run_zig_both(
        r#"
const std = @import("std");
const S = struct {
    fn inner() std.builtin.SourceLocation {
        return @src();
    }
};
fn outer() std.builtin.SourceLocation {
    const loc = @src();
    return loc;
}
pub fn main() u8 {
    const a = S.inner();
    const b = outer();
    comptime std.debug.assert(@TypeOf(a.fn_name) == [:0]const u8);
    if (!std.mem.eql(u8, a.fn_name, "inner") or !std.mem.eql(u8, b.fn_name, "outer")) return 1;
    if (!std.mem.eql(u8, a.module, "root") or a.line != 5 or b.line != 9 or a.fn_name[5] != 0) return 2;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn the_address_of_a_field_of_a_constant_is_inside_the_constant() {
    run_zig_both(
        r#"
const S = struct { a: u8, b: u8 };
pub fn main() u8 {
    const c = S{ .a = 1, .b = 2 };
    const pb = &c.b;
    if (pb != &c.b) return 1;
    if (@intFromPtr(pb) - @intFromPtr(&c) != @offsetOf(S, "b")) return 2;
    const pc: *const S = @fieldParentPtr("b", pb);
    if (pc != &c or pb.* != 2) return 3;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn field_parent_ptr_of_a_union_field_is_the_union() {
    run_zig_both(
        r#"
const C = union(enum) { a: bool, b: f32, c: struct { u8 }, d: i32 };
pub fn main() u8 {
    var c: C = .{ .d = 7 };
    _ = &c;
    const pc: *C = @alignCast(@fieldParentPtr("d", &c.d));
    if (pc != &c) return 1;
    const k: C = .{ .a = true };
    const pk: *const C = @alignCast(@fieldParentPtr("a", &k.a));
    return if (pk == &k) 42 else 2;
}
"#,
        42,
    );
    let errs = compile_errors(
        "const S = struct { a: u8 };\npub fn main() u8 { var s = S{ .a = 1 }; const p: *S = @fieldParentPtr(\"b\", &s.a); return p.a; }",
    );
    assert!(
        errs.iter()
            .any(|e| e.message.contains("no field named `b` in struct")),
        "{errs:?}"
    );
}

#[test]
fn an_aggregate_with_a_runtime_element_is_built_at_run_time() {
    run_zig_both(
        r#"
const S = struct {
    var n: u8 = 1;
    var a: [1]u8 = .{1};
};
pub fn main() u8 {
    S.n = 5;
    const p = &[1]u8{S.n + 1};
    @memcpy(&S.a, &[1]u8{S.a[0] + 2});
    const t = .{ S.n, @as(u8, 30) };
    return p[0] + S.a[0] + t[0] + t[1] - 2;
}
"#,
        42,
    );
}

#[test]
fn orelse_takes_its_right_operand_for_null_and_a_null_c_pointer() {
    run_zig_both(
        r#"
var g: u8 = 7;
fn get(n: bool) [*c]u8 {
    return if (n) null else &g;
}
pub fn main() u8 {
    const x: i32 = null orelse 1;
    const y = (null orelse @as(i32, 2)) + 3;
    var fallback: u8 = 30;
    _ = &fallback;
    const a: [*c]u8 = get(true) orelse &fallback;
    const b: [*c]u8 = get(false) orelse &fallback;
    return @intCast(x + y + a[0] + b[0] - 1);
}
"#,
        42,
    );
    let errs = compile_errors("pub fn main() u8 { var v: u8 = 5; _ = &v; return v orelse 1; }");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("expected optional type, found `u8`")),
        "{errs:?}"
    );
}

#[test]
fn has_decl_sees_public_declarations_only() {
    run_zig_both(
        r#"
const Bar = struct {
    nope: i32,
    const hi = 1;
    pub var blah = "xxx";
    pub fn f() void {}
};
pub fn main() u8 {
    if (@hasDecl(Bar, "hi") or @hasDecl(Bar, "nope") or @hasDecl(Bar, "none")) return 1;
    if (!@hasDecl(Bar, "blah") or !@hasDecl(Bar, "f")) return 2;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn signaling_nans_keep_their_bits_in_f16_and_f32() {
    run_zig_both(
        r#"
const std = @import("std");
const math = std.math;
const mem = std.mem;
const qnan_u16: u16 = 0x7E00;
const snan_u16: u16 = 0x7D00;
const qnan_u32: u32 = 0x7FC00000;
const snan_u32: u32 = 0x7FA00000;
const qnan_u64: u64 = 0x7FF8000000000000;
const snan_u64: u64 = 0x7FF4000000000000;
const qnan_f16: f16 = math.nan(f16);
const snan_f16: f16 = math.snan(f16);
const qnan_f32: f32 = math.nan(f32);
const snan_f32: f32 = math.snan(f32);
const qnan_f64: f64 = math.nan(f64);
const snan_f64: f64 = math.snan(f64);
pub fn main() u8 {
    var r: u8 = 0;
    if (!mem.eql(u8, mem.asBytes(&snan_u16), mem.asBytes(&snan_f16))) r |= 1;
    if (!mem.eql(u8, mem.asBytes(&snan_u32), mem.asBytes(&snan_f32))) r |= 2;
    if (!mem.eql(u8, mem.asBytes(&snan_u64), mem.asBytes(&snan_f64))) r |= 4;
    if (!mem.eql(u8, mem.asBytes(&qnan_u16), mem.asBytes(&qnan_f16))) r |= 8;
    if (!mem.eql(u8, mem.asBytes(&qnan_u32), mem.asBytes(&qnan_f32))) r |= 16;
    if (!mem.eql(u8, mem.asBytes(&qnan_u64), mem.asBytes(&qnan_f64))) r |= 32;
    return r;
}
"#,
        0,
    );
}

/// `f80` and `f128` objects hold the x87 extended and the binary128 image,
/// through calls, arrays and structure fields.
#[test]
#[cfg(feature = "linker")]
fn f80_and_f128_objects_hold_their_storage_images() {
    run_zig_opt_verified(
        r#"
fn half(x: f128) f128 {
    return x / 2;
}
fn twice(x: f80) f80 {
    return x * 2;
}
const S = struct { x: f80, y: f128 };
pub fn main() u8 {
    var a: f128 = 3.0;
    var c: f80 = 1.5;
    _ = &a;
    _ = &c;
    if (@as(u128, @bitCast(a)) != 0x4000_8000_0000_0000_0000_0000_0000_0000) return 1;
    if (@as(u80, @bitCast(c)) != 0x3fff_c000_0000_0000_0000) return 2;
    if (@sizeOf(f80) != 16 or @bitSizeOf(f80) != 80) return 3;
    const h = half(a);
    const t = twice(c);
    if (h != 1.5 or t != 3.0) return 4;
    if (@as(f64, @floatCast(h + t)) != 4.5) return 5;
    var arr: [3]f128 = .{ 1, 2, 3 };
    _ = &arr;
    if (arr[0] + arr[1] + arr[2] != 6) return 6;
    var st = S{ .x = -2.5, .y = 0.25 };
    st.x -= 1;
    if (st.x != -3.5 or st.y * 4 != 1) return 7;
    if (@as(i64, @intFromFloat(-a)) != -3) return 8;
    if (@as(f128, @floatFromInt(@as(i32, 7))) != 7) return 9;
    return 42;
}
"#,
        42,
    );
}

/// `f128` arithmetic, comparisons, conversions, rounding builtins and
/// vector lanes round once to binary128, as Zig defines them on every
/// target.
#[test]
#[cfg(feature = "linker")]
fn f128_computes_in_binary128_on_every_target() {
    let src = r#"
fn bits(x: f128) u128 {
    return @bitCast(x);
}
fn q(v: u128) f128 {
    return @bitCast(v);
}
pub fn main() u8 {
    var a = q(0x3fff_0000_0000_0000_0000_0000_0000_0001);
    var big: u128 = (1 << 100) + 1;
    var three: f128 = 3;
    var x32 = q(0x3fff_0000_0100_0000_0000_1000_0000_0000);
    var x16 = q(0x3fff_0020_0000_0000_0000_1000_0000_0000);
    _ = .{ &a, &big, &three, &x32, &x16 };
    if (bits(-a) != 0xbfff_0000_0000_0000_0000_0000_0000_0001) return 1;
    if (bits(a + a) != 0x4000_0000_0000_0000_0000_0000_0000_0001) return 2;
    if (!(a > 1) or a == 1 or !(a != 1) or a <= 1) return 3;
    const fb: f128 = @floatFromInt(big);
    if (bits(fb) != 0x4063_0000_0000_0000_0000_0000_0000_1000) return 4;
    if (@as(u128, @intFromFloat(fb)) != big) return 5;
    if (bits(1 / three) != 0x3ffd_5555_5555_5555_5555_5555_5555_5555) return 6;
    if (bits(fb / three) != 0x4061_5555_5555_5555_5555_5555_5555_6aab) return 7;
    if (bits(@sqrt(three - 1)) != 0x3fff_6a09_e667_f3bc_c908_b2fb_1366_ea95) return 8;
    if (bits(@mulAdd(f128, a, three, -three)) != 0x3f90_8000_0000_0000_0000_0000_0000_0000) return 9;
    if (@rem(fb, three) != 2 or @mod(-fb, three) != 1 or @rem(-fb, three) != -2) return 10;
    const h = q(0x403b_0000_0000_0000_0000_0000_0000_0000) + 0.5;
    if (@as(i64, @intFromFloat(@floor(-h))) != -(1 << 60) - 1) return 11;
    if (@as(i64, @intFromFloat(@ceil(-h))) != -(1 << 60)) return 12;
    if (@as(i64, @intFromFloat(@round(h))) != (1 << 60) + 1) return 13;
    if (@as(i64, @intFromFloat(@trunc(-h))) != -(1 << 60)) return 14;
    if (bits(@abs(-a)) != bits(a)) return 15;
    if (@as(u32, @bitCast(@as(f32, @floatCast(x32)))) != 0x3f80_0001) return 16;
    if (@as(u16, @bitCast(@as(f16, @floatCast(x16)))) != 0x3c01) return 17;
    const nan = std_nan();
    if (@min(nan, a) != a or @max(a, nan) != a or @min(a, three) != a or @max(a, three) != 3) return 18;
    if (nan == nan or !(nan != nan) or nan < a or nan >= a) return 19;
    if (@divFloor(-fb, three) != @floor(-fb / three) or @divTrunc(-fb, three) != @trunc(-fb / three)) return 20;
    if (@as(i128, @intFromFloat(q(0xc07e_0000_0000_0000_0000_0000_0000_0000))) != -0x8000_0000_0000_0000_0000_0000_0000_0000) return 21;
    var m: i64 = -(1 << 62) - 1;
    _ = &m;
    if (bits(@floatFromInt(m)) != 0xc03d_0000_0000_0000_0004_0000_0000_0000) return 22;
    var s = a;
    s -= 1;
    s *= 2;
    if (bits(s) != 0x3f90_0000_0000_0000_0000_0000_0000_0000) return 23;
    var v: @Vector(2, f128) = .{ a, three };
    _ = &v;
    const w = v + v;
    if (bits(w[0]) != 0x4000_0000_0000_0000_0000_0000_0000_0001 or w[1] != 6) return 24;
    const nv = -v;
    if (bits(nv[0]) != 0xbfff_0000_0000_0000_0000_0000_0000_0001) return 25;
    const sv = @sqrt(v);
    if (bits(sv[0]) != 0x3fff_0000_0000_0000_0000_0000_0000_0000) return 26;
    if (bits(@reduce(.Add, v)) != 0x4001_0000_0000_0000_0000_0000_0000_0000 or @reduce(.Max, v) != 3) return 27;
    const lt = v < @as(@Vector(2, f128), @splat(2));
    if (!lt[0] or lt[1]) return 28;
    var o1: ?f128 = a;
    var o2: ?f128 = q(0x3fff_0000_0000_0000_0000_0000_0000_0000);
    _ = .{ &o1, &o2 };
    if (o1 == o2) return 29;
    return 0;
}
fn std_nan() f128 {
    return q(0x7fff_8000_0000_0000_0000_0000_0000_0000);
}
"#;
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let prog = compile_source_with_options(src, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(src, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), 0, "{target:?}");
    }
    run_zig_both(src, 0);
}

/// `f80` arithmetic, comparisons, conversions, rounding builtins and
/// vector lanes round once to the x87 extended format, as Zig defines them
/// on every target; the expected images are gcc's x87 results.
#[test]
#[cfg(feature = "linker")]
fn f80_computes_in_the_x87_extended_format_on_every_target() {
    let src = r#"
fn bits(x: f80) u80 {
    return @bitCast(x);
}
fn q(v: u80) f80 {
    return @bitCast(v);
}
pub fn main() u8 {
    var a = q(0x3fff_8000_0000_0000_0001);
    var big: u128 = (1 << 100) + 1;
    var three: f80 = 3;
    var x32 = q(0x3fff_8000_0080_0000_0001);
    var x16 = q(0x3fff_8010_0000_0000_0001);
    _ = .{ &a, &big, &three, &x32, &x16 };
    if (bits(-a) != 0xbfff_8000_0000_0000_0001) return 1;
    if (bits(a + a) != 0x4000_8000_0000_0000_0001) return 2;
    if (!(a > 1) or a == 1 or !(a != 1) or a <= 1) return 3;
    const fb: f80 = @floatFromInt(big);
    if (bits(fb) != 0x4063_8000_0000_0000_0000) return 4;
    if (@as(u128, @intFromFloat(fb)) != 1 << 100) return 5;
    if (bits(1 / three) != 0x3ffd_aaaa_aaaa_aaaa_aaab) return 6;
    if (bits(fb / three) != 0x4061_aaaa_aaaa_aaaa_aaab) return 7;
    if (bits(@sqrt(three - 1)) != 0x3fff_b504_f333_f9de_6484) return 8;
    if (bits(@mulAdd(f80, a, three, -three)) != 0x3fc1_c000_0000_0000_0000) return 9;
    if (@rem(fb, three) != 1 or @mod(-fb, three) != 2 or @rem(-fb, three) != -1) return 10;
    const h = q(0x403b_8000_0000_0000_0000) + 0.5;
    if (@as(i64, @intFromFloat(@floor(-h))) != -(1 << 60) - 1) return 11;
    if (@as(i64, @intFromFloat(@ceil(-h))) != -(1 << 60)) return 12;
    if (@as(i64, @intFromFloat(@round(h))) != (1 << 60) + 1) return 13;
    if (@as(i64, @intFromFloat(@trunc(-h))) != -(1 << 60)) return 14;
    if (bits(@abs(-a)) != bits(a)) return 15;
    if (@as(u32, @bitCast(@as(f32, @floatCast(x32)))) != 0x3f80_0001) return 16;
    if (@as(u16, @bitCast(@as(f16, @floatCast(x16)))) != 0x3c01) return 17;
    const nan = q(0x7fff_c000_0000_0000_0000);
    if (@min(nan, a) != a or @max(a, nan) != a or @min(a, three) != a or @max(a, three) != 3) return 18;
    if (nan == nan or !(nan != nan) or nan < a or nan >= a) return 19;
    if (@divFloor(-fb, three) != @floor(-fb / three) or @divTrunc(-fb, three) != @trunc(-fb / three)) return 20;
    if (@as(i128, @intFromFloat(q(0xc07e_8000_0000_0000_0000))) != -0x8000_0000_0000_0000_0000_0000_0000_0000) return 21;
    var m: i64 = -(1 << 62) - 1;
    _ = &m;
    if (bits(@floatFromInt(m)) != 0xc03d_8000_0000_0000_0002) return 22;
    var s = a;
    s -= 1;
    s *= 2;
    if (bits(s) != 0x3fc1_8000_0000_0000_0000) return 23;
    var v: @Vector(2, f80) = .{ a, three };
    _ = &v;
    const w = v + v;
    if (bits(w[0]) != 0x4000_8000_0000_0000_0001 or w[1] != 6) return 24;
    if (bits(@sqrt(v)[0]) != 0x3fff_8000_0000_0000_0000) return 25;
    if (bits(@reduce(.Add, v)) != 0x4001_8000_0000_0000_0000 or @reduce(.Max, v) != 3) return 26;
    const wide: f128 = a;
    if (@as(u128, @bitCast(wide)) != 0x3fff_0000_0000_0000_0002_0000_0000_0000) return 27;
    const back: f80 = @floatCast(wide + 0x1p-64 + 0x1p-90);
    if (bits(back) != 0x3fff_8000_0000_0000_0002) return 28;
    return 0;
}
"#;
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let prog = compile_source_with_options(src, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(src, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), 0, "{target:?}");
    }
    run_zig_both(src, 0);
}

/// A widening store and a narrowing load of `f80` and `f128` agree with
/// `softfp` bit for bit, through the backend's conversion of the target's
/// `long double` format, the integer sequences for the other, and
/// compiler-rt's widenings, which keep a NaN signaling where the x87 does not.
#[test]
fn f80_and_f128_images_convert_as_softfp_on_every_target() {
    use crate::badc_codegen::softfp;
    let widen_in: [u64; 17] = [
        0,
        1 << 63,
        1.0f64.to_bits(),
        1.5f64.to_bits(),
        (-core::f64::consts::E).to_bits(),
        f64::MAX.to_bits(),
        f64::MIN_POSITIVE.to_bits(),
        1,
        0x000f_ffff_ffff_ffff,
        0x8008_0000_0000_0001,
        f64::INFINITY.to_bits(),
        f64::NEG_INFINITY.to_bits(),
        0x7ff8_0000_0000_0000,
        0x7ff0_0000_0000_0001,
        0xfff4_0000_0000_dead,
        1e300f64.to_bits(),
        1e-310f64.to_bits(),
    ];
    let f128_img = |(lo, hi): (u64, u64)| u128::from(hi) << 64 | u128::from(lo);
    let f80_img = |(frac, se): (u64, u16)| u128::from(se) << 64 | u128::from(frac);
    let snan = |b: u64| b & 0x7ff8 << 48 == 0x7ff << 52 && b & ((1 << 52) - 1) != 0;
    let widen_128 = |b: u64| f128_img(softfp::f64_to_f128(b)) & !(u128::from(snan(b)) << 111);
    let widen_80 =
        |b: u64, x87: bool| f80_img(softfp::f64_to_f80(b)) & !(u128::from(snan(b) && !x87) << 62);
    let mut narrow_128: Vec<u128> = widen_in
        .iter()
        .map(|&b| f128_img(softfp::f64_to_f128(b)))
        .collect();
    narrow_128.extend([
        0x3fff_0000_0000_0000_0800_0000_0000_0000,
        0x3fff_0000_0000_0000_0800_0000_0000_0001,
        0x3fff_0000_0000_0000_1800_0000_0000_0000,
        0x7ffe_ffff_ffff_ffff_ffff_ffff_ffff_ffff,
        0x43fe_ffff_ffff_ffff_ffff_ffff_ffff_ffff,
        0x3bf6_8000_0000_0001_8000_0000_0000_0000,
        0x3bcc_0000_0000_0000_0000_0000_0000_0000,
        0x3bcc_0000_0000_0000_0000_0000_0000_0001,
        0x3bcb_ffff_ffff_ffff_ffff_ffff_ffff_ffff,
        0x0000_0000_0000_0001_0000_0000_0000_0000,
        0x7fff_0000_0000_0000_0000_0000_0000_0001,
    ]);
    let mut narrow_80: Vec<u128> = widen_in
        .iter()
        .map(|&b| f80_img(softfp::f64_to_f80(b)))
        .collect();
    narrow_80.extend([
        0x3fff_4000_0000_0000_0000,
        0x7fff_0000_0000_0000_0000,
        0xffff_4000_0000_0000_0001,
        0x0000_0000_0000_0000_0001,
        0x0000_8000_0000_0000_0000,
        0x3fff_8000_0000_0000_0400,
        0x3fff_8000_0000_0000_0401,
        0x3fff_8000_0000_0000_0c00,
        0x43fe_ffff_ffff_ffff_ffff,
        0x3bf6_c000_0000_0000_0801,
        0xffff_c000_0000_0000_0800,
    ]);
    let list = |xs: &mut dyn Iterator<Item = u128>| {
        xs.map(|x| format!("0x{x:x}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let src_for = |x87: bool| {
        format!(
            r#"
const widen_in = [_]u64{{ {} }};
const widen_128 = [_]u128{{ {} }};
const widen_80 = [_]u80{{ {} }};
const narrow_128_in = [_]u128{{ {} }};
const narrow_128 = [_]u64{{ {} }};
const narrow_80_in = [_]u80{{ {} }};
const narrow_80 = [_]u64{{ {} }};
pub fn main() u8 {{
    for (widen_in, 0..) |bits, i| {{
        var x: f64 = @bitCast(bits);
        _ = &x;
        const q: f128 = x;
        if (@as(u128, @bitCast(q)) != widen_128[i]) return @intCast(1 + i);
        const e: f80 = x;
        if (@as(u80, @bitCast(e)) != widen_80[i]) return @intCast(64 + i);
    }}
    for (narrow_128_in, 0..) |img, i| {{
        var v = img;
        _ = &v;
        const d: f64 = @floatCast(@as(f128, @bitCast(v)));
        if (@as(u64, @bitCast(d)) != narrow_128[i]) return @intCast(128 + i);
    }}
    for (narrow_80_in, 0..) |img, i| {{
        var v = img;
        _ = &v;
        const d: f64 = @floatCast(@as(f80, @bitCast(v)));
        if (@as(u64, @bitCast(d)) != narrow_80[i]) return @intCast(192 + i);
    }}
    return 0;
}}
"#,
            list(&mut widen_in.iter().map(|&b| u128::from(b))),
            list(&mut widen_in.iter().map(|&b| widen_128(b))),
            list(&mut widen_in.iter().map(|&b| widen_80(b, x87))),
            list(&mut narrow_128.iter().copied()),
            list(
                &mut narrow_128
                    .iter()
                    .map(|&x| u128::from(softfp::f128_to_f64(x as u64, (x >> 64) as u64)))
            ),
            list(&mut narrow_80.iter().copied()),
            list(
                &mut narrow_80
                    .iter()
                    .map(|&x| u128::from(softfp::f80_to_f64(x as u64, (x >> 64) as u16)))
            ),
        )
    };
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let src = src_for(target.is_x86_64());
        let prog = compile_source_with_options(&src, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(&src, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), 0, "{target:?}");
    }
    run_zig_opt_verified(&src_for(CompileOptions::default().target.is_x86_64()), 0);
}

/// `c_longdouble` is a type of its own with the width of the target's C
/// `long double`.
#[test]
#[cfg(feature = "linker")]
fn c_longdouble_is_the_targets_long_double() {
    for (target, bits, size) in [
        (Target::LinuxX64, 80, 16),
        (Target::LinuxAarch64, 128, 16),
        (Target::MacOSAarch64, 64, 8),
    ] {
        let src = format!(
            r#"
const std = @import("std");
pub fn main() u8 {{
    if (c_longdouble == f64 or c_longdouble == f80 or c_longdouble == f128) return 1;
    if (@typeInfo(c_longdouble).float.bits != {bits} or @sizeOf(c_longdouble) != {size}) return 2;
    if (!std.mem.eql(u8, @typeName(c_longdouble), "c_longdouble")) return 3;
    var x: c_longdouble = 2.5;
    _ = &x;
    if (@as(f64, @floatCast(x * 2)) != 5) return 4;
    return 0;
}}
"#
        );
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let prog = compile_source_with_options(&src, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(&src, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), 0, "{target:?}");
    }
}

/// A coercion or `@floatCast` between `c_longdouble` and the float type of its
/// width keeps every bit: the two share one representation.
#[test]
fn c_longdouble_converts_exactly_to_the_float_of_its_width() {
    for (target, float, bits, image) in [
        (Target::LinuxX64, "f80", "u80", "0x3fff800000000000091a"),
        (
            Target::LinuxAarch64,
            "f128",
            "u128",
            "0x3fff0000000000001234000000000000",
        ),
    ] {
        let src = format!(
            r#"
pub fn main() u8 {{
    var x: c_longdouble = 0x1.0000000000001234p0;
    _ = &x;
    const f: {float} = x;
    if (@as({bits}, @bitCast(f)) != {image}) return 1;
    var g: {float} = f;
    _ = &g;
    const back: c_longdouble = g;
    if (@as({bits}, @bitCast(back)) != {image}) return 2;
    const c: {float} = @floatCast(x);
    if (@as({bits}, @bitCast(c)) != {image}) return 3;
    return 0;
}}
"#
        );
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let prog = compile_source_with_options(&src, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(&src, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), 0, "{target:?}");
    }
}

#[test]
fn bit_operations_take_the_width_of_their_operand() {
    run_zig_both(
        r#"
fn t(comptime I: type, comptime op: u8, x: I, want: I) u8 {
    const got = switch (op) {
        's' => @byteSwap(x),
        else => @bitReverse(x),
    };
    return @intFromBool(got != want);
}
fn c(comptime I: type, x: I) [3]u8 {
    return .{ @popCount(x), @clz(x), @ctz(x) };
}
pub fn main() u8 {
    var r: u8 = 0;
    r += t(u8, 's', 0x12, 0x12);
    r += t(i8, 's', -50, -50);
    r += t(u24, 's', 0x123456, 0x563412);
    r += t(i24, 's', @bitCast(@as(u24, 0xf23456)), 0x5634f2);
    r += t(u40, 's', 0x123456789a, 0x9a78563412);
    r += t(u128, 's', 0x123456789abcdef11121314151617181, 0x8171615141312111f1debc9a78563412);
    r += t(i96, 's', 0x123456789abcdef111213141, 0x41312111f1debc9a78563412);
    r += t(u5, 'r', 0x12, 0x9);
    r += t(i24, 'r', @bitCast(@as(u24, 0x12345f)), @bitCast(@as(u24, 0xfa2c48)));
    r += t(u97, 'r', 0x1123456789abcdef111213141, 0x1051909111ef67ab23cd45891);
    r += t(u128, 'r', 0x123456789abcdef11121314151617181, 0x818e868a828c84888f7b3d591e6a2c48);
    const a = c(u128, 0x123456789abcdef11121314151617181);
    if (a[0] != 54 or a[1] != 3 or a[2] != 0) r += 1;
    const b = c(i128, -2);
    if (b[0] != 127 or b[1] != 0 or b[2] != 1) r += 1;
    const e = c(u65, 0x1_0000_0000_0000_0000);
    if (e[0] != 1 or e[1] != 0 or e[2] != 64) r += 1;
    const z = c(u100, 0);
    if (z[0] != 0 or z[1] != 100 or z[2] != 100) r += 1;
    return r;
}
"#,
        0,
    );
}

#[test]
fn bit_counts_of_a_vector_are_a_vector() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: @Vector(4, u32) = .{ 0xffffffff, 1, 0, 0x80000000 };
    var y: @Vector(4, i16) = .{ -1, 1, 3, 7 };
    _ = .{ &x, &y };
    const p: [4]u6 = @popCount(x);
    const l: [4]u6 = @clz(x);
    const q: [4]u5 = @popCount(y);
    var r: u8 = 0;
    if (p[0] != 32 or p[1] != 1 or p[2] != 0 or p[3] != 1) r |= 1;
    if (l[0] != 0 or l[1] != 31 or l[2] != 32 or l[3] != 0) r |= 2;
    if (q[0] != 16 or q[1] != 1 or q[2] != 2 or q[3] != 3) r |= 4;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_65_to_127_bit_integer_is_extended_from_its_width_when_read() {
    run_zig_both(
        r#"
fn same(a: i96, b: i96) bool {
    return a == b;
}
pub fn main() u8 {
    var u: u96 = 0x828c84888f7b3d591e6a2c48;
    _ = &u;
    const s: i96 = @bitCast(u);
    var r: u8 = 0;
    if (!same(s, -0x7d737b777084c2a6e195d3b8)) r |= 1;
    if (@as(i128, s) != -0x7d737b777084c2a6e195d3b8) r |= 2;
    if (s >= 0) r |= 4;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_tuple_built_at_comptime_keeps_its_comptime_field_values() {
    run_zig_both(
        r#"
fn first(t: anytype) i64 {
    return @field(t, "0");
}
fn viaConst(args: anytype) i64 {
    const v = @field(args, "1");
    return first(v);
}
fn viaIndex(args: anytype) i64 {
    const v = args[1];
    return v[0];
}
pub fn main() u8 {
    var b = true;
    _ = &b;
    var r: u8 = 0;
    if (viaConst(.{ b, .{ 5, true } }) != 5) r |= 1;
    if (viaIndex(.{ b, .{ 6, true } }) != 6) r |= 2;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_comptime_field_of_a_run_time_tuple_is_comptime_known() {
    run_zig_both(
        r#"
const std = @import("std");
fn size(args: anytype) usize {
    const T = @field(args, "0");
    return @sizeOf(T);
}
fn name(buf: []u8, args: anytype) []const u8 {
    _ = buf;
    return @typeName(args[0]);
}
pub fn main() u8 {
    var buf: [4]u8 = undefined;
    var r: u8 = @intCast(size(.{u16}) + size(.{u32}) * 10);
    if (!std.mem.eql(u8, name(&buf, .{u32}), "u32")) r += 100;
    return r;
}
"#,
        42,
    );
}

#[test]
fn std_fmt_formats_every_kind_of_value() {
    run_zig_both(
        r#"
const std = @import("std");
const E = enum { a, b };
const U = union(enum) { i: i32, f: bool };
const P = struct { x: i32, y: ?u8, e: E };
const F = struct {
    v: u8,
    pub fn format(self: F, w: *std.Io.Writer) std.Io.Writer.Error!void {
        try w.print("F<{d}>", .{self.v});
    }
};
fn check(comptime f: []const u8, args: anytype, want: []const u8) u8 {
    var buf: [256]u8 = undefined;
    const s = std.fmt.bufPrint(&buf, f, args) catch return 1;
    return @intFromBool(!std.mem.eql(u8, s, want));
}
pub fn main() u8 {
    var v: @Vector(3, u8) = .{ 1, 2, 3 };
    _ = &v;
    const s: []const u16 = &.{ 7, 8 };
    const o: ?i32 = null;
    const eu: anyerror!u8 = error.Bad;
    var r: u8 = 0;
    r += check("{any} {any}", .{ v, s }, "{ 1, 2, 3 } { 7, 8 }");
    r += check("{any} {?} {any}", .{ o, @as(?i32, 4), eu }, "null 4 error.Bad");
    r += check("{} {t} {d}", .{ E.a, E.b, E.b }, ".a b 1");
    r += check("{any}", .{P{ .x = -1, .y = 5, .e = .b }}, ".{ .x = -1, .y = 5, .e = .b }");
    r += check("{any} {f} {any}", .{ U{ .i = 3 }, F{ .v = 9 }, .{ 1, true } }, ".{ .i = 3 } F<9> .{ 1, true }");
    r += check("{} {d:.2} {e} {}", .{ 1.5, 2.0, 1.5, 1e-7 }, "1.5 2.00 1.5e0 0.0000001");
    r += check("{d:^5}|{x}|{any:2}", .{ 7, "hi", [2]u8{ 1, 2 } }, "  7  |6869|{  1,  2 }");
    r += check("{} {} {any}", .{ u8, {}, error.Oops }, "u8 void error.Oops");
    var text: ?[]const u8 = "ab";
    var z: ?[*:0]const u8 = "cd";
    var e: anyerror![]const u8 = "ef";
    _ = .{ &text, &z, &e };
    r += check("{?s} {?s} {!s} {any}", .{ text, z, e, text }, "ab cd ef { 97, 98 }");
    text = null;
    r += check("{?s} {any}", .{ text, text }, "null null");
    return r;
}
"#,
        0,
    );
}

/// Placeholders with positions, names, and widths and precisions from
/// arguments, and the conversions of each kind of value, as Zig's
/// `std.Io.Writer.print` writes them.
#[test]
fn std_fmt_prints_as_zig_does() {
    run_zig_both(
        r#"
const std = @import("std");
const E = enum(u8) { a, bc, _ };
const U = union(enum) { i: i32, s: []const u8 };
const F = struct {
    v: u8,
    pub fn format(f: F, w: *std.Io.Writer) std.Io.Writer.Error!void {
        try w.print("F<{d}>", .{f.v});
    }
    pub fn other(f: F, w: *std.Io.Writer) std.Io.Writer.Error!void {
        try w.writeByte(f.v);
    }
};
fn check(comptime format: []const u8, args: anytype, want: []const u8) u32 {
    var buf: [400]u8 = undefined;
    const got = std.fmt.bufPrint(&buf, format, args) catch return 1;
    return @intFromBool(!std.mem.eql(u8, got, want) or std.fmt.count(format, args) != want.len);
}
pub fn main() u8 {
    var bad: u32 = 0;
    var i: i32 = 5;
    var u: u32 = 250;
    var x: f64 = 9.999;
    var w: usize = 7;
    var text: []const u8 = "ab\n\"\x01\u{e9}\xff";
    var name: ?[]const u8 = "abc";
    var e: anyerror!u32 = error.Bad;
    _ = .{ &i, &u, &x, &w, &text, &name, &e };
    // Arguments by their position and their name.
    bad += check("{1d} {0d} {}", .{ i, u }, "250 5 5");
    bad += check("{[b]d} {[a]d}", .{ .a = i, .b = u }, "250 5");
    bad += check("{d:[1]}|{d:<[1]}|{0d:.[2]}", .{ u, w, 2 }, "    250|7      |250");
    bad += check("{[v]d:[w].[p]}", .{ .v = x, .w = w, .p = 2 }, "  10.00");
    // A signed integer has a plus sign when it has a width.
    bad += check("{d:4}|{d:<4}|{d:0>4}|{d:0}|{d}|{d:4}", .{ i, i, i, i, i, u }, "  +5|+5  |00+5|5|5| 250");
    bad += check("{x} {X} {b} {o} {c} {u}", .{ u, u, i, u, @as(u8, 'z'), @as(u21, 0x20ac) }, "fa FA 101 372 z \u{20ac}");
    bad += check("{t} {t} {t} {}", .{ error.Bad, E.bc, U{ .i = 1 }, @as(E, @fromBackingInt(9)) }, "Bad bc i @fromBackingInt(9)");
    bad += check("{?s} {?s} {!d} {!d} {any}", .{ name, @as(?[]const u8, null), e, @as(anyerror!u32, 3), name }, "abc null error.Bad 3 { 97, 98, 99 }");
    bad += check("{q} {b64} {x} {s:-^9}", .{ text, "abcd", "\x01\xab", "mid" }, "\"ab\\n\\\"\\x01\u{e9}\\xff\" YWJjZA== 01ab ---mid---");
    bad += check("{d} {d} {e} {E} {d:.0} {d:.3} {}", .{ 0.1, @as(f32, 0.1), 1234.5, @as(f16, 2), 2.5, 0.0005, 1e21 }, "0.1 0.1 1.2345e3 2e0 3 0.001 1000000000000000000000");
    bad += check("{d} {d} {d}", .{ @as(f128, 1) / 3, @as(f80, 0.1), std.math.floatMin(f64) * 0x1p1000 }, "0.3333333333333333333333333333333333 0.1 0.0000002384185791015625");
    bad += check("{x} {x:.2} {X} {d} {d}", .{ @as(f64, 1.5), @as(f32, -3.14159), std.math.inf(f32), std.math.nan(f64), -std.math.inf(f64) }, "0x1.8p0 -0x1.92p1 INF nan -inf");
    bad += check("{B} {Bi} {B:.2} {B}", .{ @as(u64, 999), @as(u64, 1536), @as(u64, 1234567), @as(u64, 0) }, "0.999kB 1.5KiB 1.23MB 0B");
    bad += check("{f} {any} {f} {}", .{ F{ .v = 9 }, F{ .v = 9 }, std.fmt.alt(F{ .v = 'k' }, .other), .{ 1, .x } }, "F<9> .{ .v = 9 } k .{ 1, .x }");
    bad += check("{{{d}}} {any:3} {}", .{ i, [2]u8{ 1, 2 }, @as(@Vector(2, i8), .{ -1, 1 }) }, "{5} {   1,   2 } { -1, 1 }");
    bad += check("{any}", .{U{ .s = "q" }}, ".{ .s = { 113 } }");
    const at_comptime = std.fmt.comptimePrint("{d:.2} {s} {d}", .{ 1.005, "z", 1e-7 });
    bad += @intFromBool(!std.mem.eql(u8, at_comptime, "1.01 z 0.0000001"));
    const hex = std.fmt.bytesToHex("\x01\xab", .upper) ++ std.fmt.hex(@as(u32, 0xdeadbeef));
    bad += @intFromBool(!std.mem.eql(u8, &hex, "01ABefbeadde"));
    return @truncate(bad);
}
"#,
        0,
    );
}

/// A text is as long as its parts make it.
#[test]
fn std_fmt_has_no_limit_of_length() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() !u8 {
    const long: [5000]u8 = @splat('a');
    const s = try std.fmt.allocPrint(std.heap.c_allocator, "[{s:>6000}]{d}", .{ &long, 12 });
    defer std.heap.c_allocator.free(s);
    var bad: u8 = 0;
    if (s.len != 6004 or s[1000] != ' ' or s[1001] != 'a' or s[6001] != ']') bad += 1;
    if (std.fmt.count("{s}{d}", .{ &long, 12 }) != 5002) bad += 2;
    var small: [8]u8 = undefined;
    if (std.fmt.bufPrint(&small, "{s}", .{&long})) |_| bad += 4 else |e| if (e != error.NoSpaceLeft) {
        bad += 8;
    }
    var out: std.Io.Writer.Allocating = .init(std.heap.c_allocator);
    defer out.deinit();
    for (0..2000) |i| try out.writer.print("{d:0>5}", .{i});
    if (out.written().len != 10000 or !std.mem.eql(u8, out.written()[9995..], "01999")) bad += 16;
    return bad;
}
"#,
        0,
    );
}

/// The message says what is wrong, and stands at the program's call.
#[test]
fn a_format_that_does_not_fit_is_an_error_at_its_call() {
    for (call, message) in [
        (r#""{d} {d}", .{1}"#, "too few arguments"),
        (r#""{d}", .{ 1, 2 }"#, "unused argument in '{d}'"),
        (r#""", .{ 1, 2 }"#, "2 unused arguments in ''"),
        (r#""{[x]d}", .{ .y = 1 }"#, "no argument with name 'x'"),
        (
            r#""{s}", .{1}"#,
            "invalid format string 's' for type 'comptime_int'",
        ),
        (
            r#""{zz}", .{@as(u32, 1)}"#,
            "invalid format string 'zz' for type 'u32'",
        ),
        (
            r#""{}", .{"abc"}"#,
            "cannot format slice without a specifier (i.e. {s}, {x}, {b64}, or {any})",
        ),
        (
            r#""{}", .{@as(?u8, 1)}"#,
            "cannot print optional without a specifier (i.e. {?} or {any})",
        ),
        (
            r#""{qf}", .{main}"#,
            "the bundled library does not have the conversion 'qf'",
        ),
        (r#""{d", .{1}"#, "missing closing }"),
        (r#""d}", .{}"#, "missing opening {"),
        (
            r#""{d}", 5"#,
            "expected tuple or struct argument, found comptime_int",
        ),
    ] {
        let head = "const std = @import(\"std\");\npub fn main() void {\n    ";
        let errs = compile_errors(&format!("{head}std.debug.print({call});\n}}\n"));
        let e = errs.iter().find(|e| e.message == message);
        let e = e.unwrap_or_else(|| panic!("{call}: {errs:?}"));
        assert_eq!(
            (e.file.as_deref(), e.span.start as usize),
            (Some("<zig>"), head.len()),
            "{call}"
        );
    }
}

/// `zeroes` makes empty slices, and leaves the comptime fields alone.
#[test]
fn std_functions_that_ask_for_a_type_or_a_sign() {
    run_zig_both(
        r#"
const std = @import("std");
const S = struct {
    comptime k: u8 = 5,
    s: []const u8,
    z: [:0]const u8,
    o: ?u32,
    p: [*c]u8,
    a: [2]f32,
    v: @Vector(2, bool),
    n: struct { x: i7, e: enum(u8) { a, b } },
};
const M = struct {
    f: u8,
    const g = 1;
    pub fn m(_: M) void {}
};
pub fn main() u8 {
    var bad: u8 = 0;
    const s = std.mem.zeroes(S);
    if (s.k != 5 or s.s.len != 0 or s.z.len != 0 or s.z[0] != 0 or s.o != null or s.p != null) bad |= 1;
    if (s.a[1] != 0 or s.v[1] or s.n.x != 0 or s.n.e != .a) bad |= 2;
    if ((std.math.mod(i32, 5, -3) catch |e| @as(i32, if (e == error.NegativeDenominator) -1 else 0)) != -1) bad |= 4;
    if ((std.math.mod(i32, -5, 3) catch 0) != 1) bad |= 8;
    const has = std.meta.hasMethod;
    if (!has(M, "m") or !has(*M, "m") or has(M, "g") or has(M, "f") or has([]M, "m") or has(u32, "m")) bad |= 16;
    return bad;
}
"#,
        0,
    );
}

/// Memory has the alignment of its type, beyond that of `malloc` as well.
#[test]
fn allocations_have_the_alignment_of_their_type() {
    run_zig_both(
        r#"
const std = @import("std");
fn check(a: std.mem.Allocator, comptime alignment: u29) !u8 {
    const T = struct { x: u8 align(alignment) };
    var bad: u8 = 0;
    var kept: [4][]T = undefined;
    for (&kept, 1..) |*k, n| {
        k.* = try a.alloc(T, n);
        for (k.*, 0..) |*t, i| t.x = @truncate(i + n);
        if (@intFromPtr(k.ptr) % alignment != 0) bad = 1;
    }
    kept[1] = try a.realloc(kept[1], 9);
    if (@intFromPtr(kept[1].ptr) % alignment != 0 or kept[1][1].x != 3) bad = 1;
    const one = try a.create(T);
    if (@intFromPtr(one) % alignment != 0) bad = 1;
    a.destroy(one);
    for (kept) |k| a.free(k);
    return bad;
}
pub fn main() !u8 {
    var bad: u8 = 0;
    var memory: [90000]u8 align(64) = undefined;
    inline for (.{ 1, 8, 16, 32, 64, 128, 4096 }) |alignment| {
        bad += try check(std.heap.page_allocator, alignment);
        var fixed: std.heap.FixedBufferAllocator = .init(memory[1..]);
        if (alignment < 4096) bad += try check(fixed.allocator(), alignment);
    }
    return bad;
}
"#,
        0,
    );
}

/// The code points that UTF-8 has, each in its shortest form.
/// What an inline call does at run time stays, also when the run time does
/// not have its result.
#[test]
fn an_inline_call_with_a_comptime_only_result_keeps_its_effects() {
    run_zig_both(
        r#"
var n: u32 = 0;
var on = true;
inline fn int(comptime by: u32) comptime_int {
    n += by;
    return by;
}
inline fn kind(comptime by: u32) type {
    defer n += by;
    return u8;
}
inline fn none() @TypeOf(null) {
    n += 1;
    return null;
}
inline fn nested() ?type {
    _ = int(1);
    defer _ = kind(1);
    return kind(1);
}
inline fn pair() struct { type, comptime_int } {
    return .{ kind(1), int(1) };
}
inline fn loop() comptime_int {
    while (true) {
        n += 1;
        if (n % 2 == 0) return 5;
    }
}
fn discarded() u32 {
    n = 0;
    _ = int(1);
    _ = kind(1);
    _ = none();
    _ = nested(); // 6
    _ = pair();
    _ = loop(); // 10
    _ = int(1) + -int(1);
    _ = .{ int(1), .{ .T = kind(1), .p = pair() } }; // 16
    _ = [_]type{ kind(1), nested().?, u8 }; // 20
    _ = if (on) int(1) else int(100);
    _ = @as(type, if (on) kind(1) else return 1);
    _ = b: {
        if (!on) return 2;
        break :b nested();
    }; // 25
    _ = switch (n % 2) {
        0 => kind(100),
        else => pair(),
    }; // 27
    for (0..2) |_| _ = nested(); // 33
    _ = for (0..2) |_| {
        if (!on) break pair();
    } else pair(); // 35
    {
        defer _ = int(1);
        defer n *= 2;
    } // 71
    _ = @TypeOf(kind(100), nested());
    return n;
}
fn used() u32 {
    n = 0;
    const T = kind(1);
    const x: T = int(1); // 2
    const U = nested().?; // 5
    const y: U = pair()[1]; // 7
    const p = pair(); // 9
    const z: p[0] = p[1];
    const t = .{ int(1), @as(u32, @intCast(n)), kind(1) }; // 11
    return n * 10 + x + y + z + t[0] + t[1]; // 124
}
pub fn main() u8 {
    if (discarded() != 71) return 1;
    return @intCast(used());
}
"#,
        124,
    );
}

/// `f().len` of an array calls `f`, though the type gives the length.
#[test]
fn a_call_is_made_when_its_type_gives_the_result() {
    run_zig_both(
        r#"
var n: u32 = 0;
const K = struct { comptime k: u8 = 7, v: u8 };
fn list() [4]u8 {
    n += 1;
    return @splat(0);
}
fn text() *const [2]u8 {
    n += 1;
    return "ab";
}
fn keyed() K {
    n += 1;
    return .{ .v = 1 };
}
fn known() usize {
    n = 0;
    const len = list().len + text().len + text()[0..1].len + (&list()).len; // 11
    const k = keyed().k + (.{ keyed(), 5 })[1]; // 12
    _ = list().len; // 7
    return n * 10 + len + k; // 93
}
pub fn main() u8 {
    return @intCast(known());
}
"#,
        93,
    );
}

/// An index and `.?` are checked, also when only the length of what they name
/// is asked for, or nothing.
#[test]
fn the_length_of_an_array_does_not_leave_out_a_check() {
    let program = |body: &str| {
        format!(
            r#"
const std = @import("std");
pub const panic = std.debug.FullPanic(lengthOf);
fn lengthOf(msg: []const u8, ra: ?usize) noreturn {{
    _ = ra;
    std.process.exit(@intCast(msg.len));
}}
var three: usize = 3;
var none: ?[4]u8 = null;
var table: [3][4]u8 = undefined;
inline fn missing() ?type {{
    return null;
}}
fn discarded() [2]u8 {{
    _ = missing().?;
    return @splat(0);
}}
pub fn main() u8 {{
    return @intCast({body}.len);
}}
"#
        )
    };
    for (place, message) in [
        ("table[three]", "index out of bounds: index 3, len 3"),
        ("none.?", "attempt to use null value"),
        ("table[three - 1]", "four"),
        ("discarded()", "attempt to use null value"),
    ] {
        let status = vm_status_in(&program(place), BuildMode::Debug);
        assert_eq!(status, message.len() as i64, "{place}");
    }
}

/// The type of an array gives the number of its elements, also when only the
/// run time has them.
#[test]
fn a_comptime_loop_needs_the_length_of_its_list() {
    let count = r#"
inline fn count(x: anytype) u8 {
    comptime {
        var n: u8 = 0;
        for (x) |_| n += 1;
        return n;
    }
}
"#;
    run_zig_both(
        &format!(
            r#"{count}
pub fn main() u8 {{
    var a = [_]u8{{ 1, 2, 3 }};
    _ = &a;
    const none = count(@as([]const []const u8, &.{{}})) + count(@as([]const u32, &.{{}}));
    return none + count(a) * 10 + count(&a) + count(@as([]const []const u8, &.{{ "", "" }}));
}}
"#
        ),
        35,
    );
    // The type of a tuple gives the values of its comptime fields.
    run_zig_both(
        r#"
fn names(list: anytype) u8 {
    return comptime blk: {
        var n = 0;
        for (list, 0..) |name, i| n += @tagName(name).len * (i + 1);
        break :blk n;
    };
}
pub fn main() u8 {
    var x: u8 = 1;
    _ = &x;
    return names(.{ .ab, .cde }) * 10 + names(&.{.a});
}
"#,
        81,
    );
    let errs = compile_errors(&format!(
        r#"{count}
pub fn main() u8 {{
    var a = [_]u8{{ 1, 2, 3 }};
    const list: []const u8 = &a;
    return count(list);
}}
"#
    ));
    assert!(
        errs.iter().any(|e| e.message.starts_with("unable to ")),
        "{errs:?}"
    );
    // A round reads one element, so the quota ends a loop over a large list.
    let errs = compile_errors(
        r#"
inline fn walk(x: anytype) void {
    comptime {
        for (x) |_| {}
    }
}
var large: [1 << 40]u8 = undefined;
pub fn main() u8 {
    walk(&large);
    return 0;
}
"#,
    );
    assert!(errs.iter().any(|e| e.message.contains("quota")), "{errs:?}");
}

/// The null of a C pointer is not that of an optional that holds it.
#[test]
fn an_optional_holds_a_c_pointer_that_is_null() {
    run_zig_both(
        r#"
fn held() u8 {
    const c: [*c]const u8 = null;
    const x: ?[*c]const u8 = c;
    const y: ??[*c]const u8 = x;
    if (x == null or y == null) return 1;
    if (x.? != null or y.?.? != null) return 2;
    const z: ?[*c]const u8 = null;
    return if (z == null) 5 else 3;
}
pub fn main() u8 {
    return comptime held() * 10 + held();
}
"#,
        55,
    );
}

/// A container that only the type of a function names has no layout.
#[test]
fn an_error_union_of_a_type_without_a_layout_has_no_debug_information() {
    run_zig_both(
        r#"
const State = enum { a, b };
const Pair = struct { s: State };
const Table = struct {
    f: *const fn () anyerror!State,
    g: *const fn (?Pair, State) error{Bad}![2]Pair,
    h: ?*const fn ([2]State, *const Pair) ?State,
    n: u8,
};
fn count(t: *const Table) u8 {
    return t.n;
}
pub fn main() u8 {
    const t: Table = .{ .f = undefined, .g = undefined, .h = null, .n = 3 };
    return count(&t);
}
"#,
        3,
    );
}

/// A pointer to a part of an array has the length of the part.
#[test]
fn a_part_of_a_comptime_string_ends_where_it_does() {
    run_zig_both(
        r#"
inline fn letters(comptime first: u8) *const [6:0]u8 {
    comptime {
        var buf: [6:0]u8 = undefined;
        for (&buf, 0..) |*b, i| b.* = first + i;
        buf[6] = 0;
        const all = buf;
        return &all;
    }
}
const S = struct { x: u8 = 0, bc: u8 = 1, bcdef: u8 = 2, c: u8 = 4, cdef: u8 = 8 };
const U = union { bc: u8, bcdef: u16 };
fn joined(comptime f: []const u8) []const u8 {
    return "<" ++ f[1..3] ++ ">" ++ f[2..3];
}
fn named(comptime f: []const u8) u8 {
    const u = @unionInit(U, f[1..3], 16);
    return @field(S{}, f[1..3]) + @field(S{}, f[2..3]) + u.bc + @offsetOf(S, f[1..3]);
}
pub fn main() u8 {
    const f = letters('a');
    const text = comptime joined(f);
    if (text.len != 5 or text[1] != 'b' or text[3] != '>' or text[4] != 'c') return 101;
    if (@FieldType(U, f[1..3]) != u8 or !@hasField(S, f[1..3]) or @hasField(S, f[1..4])) return 102;
    return named(f);
}
"#,
        22,
    );
}

/// `&p.*` is `p`, also where `p` points to a part of an array.
#[test]
fn the_address_of_a_part_of_a_comptime_array_is_that_of_the_part() {
    run_zig_both(
        r#"
fn last(x: *const [2]u8) u8 {
    return x[1];
}
fn read() u8 {
    const a = [_]u8{ 1, 2, 3 };
    const x = a[1..];
    return (&x.*)[0] * 10 + last(&x.*);
}
fn write() u8 {
    var a = [_]u8{ 1, 2, 3 };
    const x = a[1..];
    const p = &x.*;
    p[0] = 9;
    return a[1] * 10 + p[1];
}
pub fn main() u8 {
    if (comptime read() != 23 or write() != 93) return 1;
    return read() + write();
}
"#,
        116,
    );
}

#[test]
fn std_unicode_takes_only_utf_8() {
    run_zig_both(
        r#"
const std = @import("std");
const valid = std.unicode.utf8ValidateSlice;
pub fn main() u8 {
    var bad: u8 = 0;
    for ([_][]const u8{ "", "a", "\u{7ff}", "\u{800}", "\u{ffff}", "\u{10ffff}", "\xed\x9f\xbf" }) |s| {
        if (!valid(s)) bad += 1;
    }
    for ([_][]const u8{
        "\x80", "\xc0\x80", "\xc1\xbf", "\xe0\x9f\xbf", "\xed\xa0\x80", "\xf0\x8f\xbf\xbf", "\xf4\x90\x80\x80", "\xe2\x82", "\xff",
    }) |s| {
        if (valid(s)) bad += 1;
    }
    var out: [4]u8 = undefined;
    if (std.unicode.utf8Encode(0xd800, &out)) |_| bad += 1 else |_| {}
    return bad;
}
"#,
        0,
    );
}

#[test]
fn min_and_max_narrow_by_a_comptime_known_vector_operand() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: @Vector(2, u16) = .{ 140, 40 };
    const y: @Vector(2, u64) = .{ 5, 100 };
    var z: @Vector(2, u32) = .{ 10, 300 };
    _ = .{ &x, &z };
    const min = @min(x, y, z);
    const max = @max(x, y, z);
    var r: u8 = 0;
    if (@TypeOf(min) != @Vector(2, u7)) r |= 1;
    if (@TypeOf(max) != @Vector(2, u32)) r |= 2;
    if (min[0] != 5 or min[1] != 40 or max[0] != 140 or max[1] != 300) r |= 4;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_comptime_known_optional_equals_an_equal_payload_value() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const c: ?u32 = 1;
    const n: ?u32 = null;
    const k: u32 = 1;
    const cc: ??u32 = @as(?u32, 1);
    var r: u8 = 0;
    if (!(c == 1)) r |= 1;
    if (c != 1) r |= 2;
    if (n == 1) r |= 4;
    if (!(c == k)) r |= 8;
    if (!(k == c)) r |= 16;
    if (c == 2) r |= 32;
    if (!(cc == 1)) r |= 64;
    comptime {
        if (c != 1 or n == 1 or !(cc == c)) @compileError("ct");
    }
    return r;
}
"#,
        0,
    );
}

#[test]
fn type_info_reports_only_a_declared_field_alignment() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const T = struct { comptime u32 = 1, []const u8 };
    const S = struct { a: u8, b: u8 align(4) };
    const U = union { a: u8, b: u16 align(8) };
    const t = @typeInfo(T).@"struct";
    const s = @typeInfo(S).@"struct";
    const u = @typeInfo(U).@"union";
    var r: u8 = 0;
    if (t.field_attrs[0].@"align" != null or t.field_attrs[1].@"align" != null) r |= 1;
    if (s.field_attrs[0].@"align" != null or s.field_attrs[1].@"align" != 4) r |= 2;
    if (u.field_attrs[0].@"align" != null or u.field_attrs[1].@"align" != 8) r |= 4;
    if (@offsetOf(S, "b") != 0 or @alignOf(S) != 4 or @alignOf(U) != 8) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// The types of an enum literal, `null`, `undefined`, and an empty tuple are
/// named as Zig prints them: `@EnumLiteral()`, and `@TypeOf` of the others.
#[test]
fn builtin_types_take_the_names_zig_prints() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    const eql = std.mem.eql;
    if (!eql(u8, @typeName(@TypeOf(.a)), "@EnumLiteral()")) return 1;
    if (!eql(u8, @typeName(@TypeOf(null)), "@TypeOf(null)")) return 2;
    if (!eql(u8, @typeName(@TypeOf(undefined)), "@TypeOf(undefined)")) return 3;
    if (!eql(u8, @typeName(?@TypeOf(.a)), "?@EnumLiteral()")) return 4;
    if (!eql(u8, @typeName(@TypeOf(&.{})), "*const @TypeOf(.{})")) return 5;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn containers_take_the_names_of_what_declares_them() {
    run_zig_both(
        r#"
const std = @import("std");
const A = struct {};
const B = struct {
    const C = enum { a };
};
fn F(comptime T: type, comptime n: u32) type {
    return struct {
        t: T,
        const k = n;
    };
}
fn Named() type {
    return union { a: u8 };
}
fn inner() []const u8 {
    return struct {
        const name = @typeName(@This());
    }.name;
}
fn local() []const u8 {
    const S = struct { x: u8 };
    return @typeName(S);
}
pub fn main() u8 {
    const L = union { a: u32 };
    const t = .{ .T = struct {} };
    const eql = std.mem.eql;
    const starts = std.mem.startsWith;
    if (!eql(u8, @typeName(A), "root.A")) return 1;
    if (!eql(u8, @typeName(B.C), "root.B.C")) return 2;
    if (!eql(u8, @typeName(F(u8, 3)), "root.F(u8,3)")) return 3;
    if (!eql(u8, @typeName(F(A, 1)), "root.F(root.A,1)")) return 4;
    if (!eql(u8, @typeName(Named()), "root.Named()")) return 5;
    if (!eql(u8, @typeName(L), "root.main.L")) return 6;
    if (!starts(u8, @typeName(t.T), "root.main__struct_")) return 7;
    if (!starts(u8, inner(), "root.inner__struct_")) return 8;
    if (!eql(u8, @typeName(@This()), "root")) return 9;
    if (!eql(u8, comptime local(), "root.local.S")) return 10;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn a_function_type_keeps_its_noalias_parameters() {
    run_zig_both(
        r#"
fn g(a: u8, noalias p: []u8) void {
    p[0] = a;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (@TypeOf(g) != fn (u8, noalias []u8) void) r |= 1;
    const f: *const fn (u8, noalias []u8) void = &g;
    var buf = [_]u8{0};
    f(7, &buf);
    if (buf[0] != 7) r |= 2;
    const pa = @typeInfo(@TypeOf(g)).@"fn".param_attrs;
    if (pa[0].@"noalias" or !pa[1].@"noalias") r |= 4;
    const R = @Fn(&.{ u8, []u8 }, &.{ .{}, .{ .@"noalias" = true } }, void, .{});
    if (R != @TypeOf(g)) r |= 8;
    const std = @import("std");
    if (!std.mem.eql(u8, @typeName(R), "fn (u8, noalias []u8) void")) r |= 16;
    return r;
}
"#,
        0,
    );
}

#[test]
fn if_and_while_take_the_payload_of_a_c_pointer() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: u8 = 5;
    var p: [*c]u8 = &x;
    _ = &p;
    var r: u8 = 0;
    if (p) |q| { if (q.* != 5) r |= 1; } else r |= 2;
    var n: [*c]u8 = null;
    _ = &n;
    if (n) |_| { r |= 4; }
    while (p) |q| : (p = null) { q.* += 1; }
    if (x != 6) r |= 8;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_payload_capture_needs_an_optional_or_error_union_condition() {
    let errs = compile_errors(
        r#"
var x: u32 = 1;
fn optional() void {
    if (x) |v| {
        _ = v;
    }
}
fn loop() void {
    while (x) |v| {
        _ = v;
    }
}
fn error_union() void {
    if (x) |v| {
        _ = v;
    } else |e| {
        _ = e;
    }
}
pub fn main() void {
    optional();
    loop();
    error_union();
}
"#,
    );
    let msgs: alloc::vec::Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    let opt = "expected optional type, found `u32`";
    let eu = "expected error union type, found `u32`";
    assert_eq!(msgs, [opt, opt, eu], "{errs:?}");
}

#[test]
fn splat_needs_an_array_or_vector_result_type() {
    let errs = compile_errors(
        r#"
fn untyped() void {
    var v = @splat(1);
    _ = &v;
}
fn scalar() u32 {
    return @splat(1);
}
pub fn main() void {
    untyped();
    _ = scalar();
}
"#,
    );
    let msgs: alloc::vec::Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "@splat must have a known result type",
            "expected array or vector type, found `u32`"
        ],
        "{errs:?}"
    );
}

#[test]
fn a_scalar_local_takes_its_declared_alignment() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var a: u8 align(16) = 1;
    var b: u16 align(32) = 2;
    var c: u32 align(64) = 3;
    _ = .{ &a, &b, &c };
    var r: u8 = 0;
    if (@intFromPtr(&a) % 16 != 0) r |= 1;
    if (@intFromPtr(&b) % 32 != 0) r |= 2;
    if (@intFromPtr(&c) % 64 != 0) r |= 4;
    a += 1;
    c += b;
    if (a + b + c != 2 + 2 + 5) r |= 16;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_destructuring_target_takes_align() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var a: u8 align(16), var b: u16 align(8), const c: u8 align(64) = .{ 1, 2, 3 };
    var y: u64 align(128), _ = .{ 5, 6 };
    _ = .{ &a, &b, &y };
    var r: u8 = 0;
    if (@intFromPtr(&a) % 16 != 0 or @intFromPtr(&b) % 8 != 0) r |= 1;
    if (@intFromPtr(&y) % 128 != 0) r |= 2;
    if (a + b + c + y != 11) r |= 4;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_local_takes_no_address_space_or_section() {
    let errs = compile_errors(
        r#"
pub fn main() void {
    var x: u8 linksection(".a") = 0;
    var y: u8 addrspace(.generic), var z: u8 = .{ 1, 2 };
    _ = .{ &x, &y, &z };
}
"#,
    );
    let msgs: alloc::vec::Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "cannot set section of local variable `x`",
            "cannot set address space of local variable `y`"
        ],
        "{errs:?}"
    );
}

#[test]
fn destructured_literal_elements_take_their_targets_types() {
    run_zig_both(
        r#"
const E = enum { a, b };
pub fn main() u8 {
    var arr: [3]u8, const e: E, var w: u16 = .{ @splat(7), .b, @intCast(300) };
    _ = .{ &arr, &w };
    var r: u8 = 0;
    if (arr[0] + arr[2] != 14) r |= 1;
    if (e != .b) r |= 2;
    if (w != 300) r |= 4;
    return r;
}
"#,
        0,
    );
}

/// An assigned target's type is the result type of its element in each
/// branch of an `if` and each prong of a `switch`, so a tuple literal of
/// comptime-known numbers there takes runtime element types.
#[test]
fn an_assigned_targets_type_reaches_its_element_in_each_branch() {
    run_zig_both(
        r#"
const E = enum { a, b, c };
fn pick(e: E, wide: bool) u8 {
    var hi: ?u16 = null;
    var lo: ?u16 = null;
    hi, lo = switch (e) {
        .a => .{ 4, 0 },
        .b => if (wide) .{ 5, 2 } else .{ 5, 1 },
        else => .{ null, null },
    };
    return @intCast(hi.? * 8 + lo.?);
}
pub fn main() u8 {
    var w = true;
    _ = &w;
    var x: u32 = 0;
    var y: u8 = 0;
    x, _, y = if (w) .{ 1000, 9, 2 } else .{ 3, 9, 4 };
    if (x != 1000 or y != 2) return 1;
    return pick(.b, w);
}
"#,
        42,
    );
}

/// An optional pointer result type gives `@fieldParentPtr` its child as
/// the parent pointer type: in a returned value, an `if` branch, under
/// `@alignCast` and at comptime.
#[test]
fn a_field_parent_pointer_takes_an_optional_pointer_result_type() {
    run_zig_both(
        r#"
const Tag = enum { a, b };
const Node = struct {
    tag: Tag,
    id: u64 = 0,
    fn cast(base: *Node, comptime T: type) ?*T {
        if (base.tag != T.base_tag) return null;
        return @fieldParentPtr("base", base);
    }
    fn castConst(base: *const Node, comptime T: type) ?*const T {
        return if (base.tag == T.base_tag) @fieldParentPtr("base", base) else null;
    }
    fn castAligned(base: *Node, comptime T: type) ?*T {
        switch (base.tag) {
            .b => return @alignCast(@fieldParentPtr("base", base)),
            else => return null,
        }
    }
};
const A = struct {
    const base_tag: Tag = .a;
    x: u64,
    base: Node,
};
const B = struct {
    const base_tag: Tag = .b;
    y: u64,
    base: Node,
};
const ca = A{ .x = 7, .base = .{ .tag = .a } };
const cp: ?*const A = @fieldParentPtr("base", &ca.base);
comptime {
    if (cp.?.x != 7) @compileError("comptime parent");
}
pub fn main() u8 {
    var a = A{ .x = 40, .base = .{ .tag = .a } };
    var b = B{ .y = 2, .base = .{ .tag = .b } };
    var r: u64 = 0;
    if (a.base.cast(A)) |p| r += p.x;
    if (a.base.cast(B) != null) r += 100;
    if (b.base.castConst(B)) |p| r += p.y;
    if (b.base.castAligned(B) == null) r += 100;
    if (a.base.castAligned(B) != null) r += 100;
    return @intCast(r);
}
"#,
        42,
    );
}

/// A destructuring assignment evaluates each target's place first, as
/// AstGen's assignDestructure takes the targets' pointers ahead of the
/// value: an element's index, and the pointer a field or a dereference
/// goes through, are those before the value is evaluated. Zig 0.17.1
/// records the calls in the order 1 to 6.
#[test]
fn a_destructuring_assignment_evaluates_its_targets_places_first() {
    run_zig_both(
        r#"
var log: [8]u8 = @splat(0);
var n: usize = 0;
fn note(v: u8) u8 {
    log[n] = v;
    n += 1;
    return v;
}
const S = struct { a: u8 = 0, b: u8 = 0 };
const P = packed struct { lo: u4 = 0, hi: u4 = 0 };
fn aim(s: **S, to: *S, v: u8) u8 {
    s.* = to;
    return note(v);
}
fn point(p: **u8, to: *u8, v: u8) u8 {
    p.* = to;
    return note(v);
}
pub fn main() u8 {
    var arr: [3]u8 = .{ 0, 0, 0 };
    var x: u8 = 0;
    // An element's index is evaluated before the value's elements.
    arr[note(1)], x = .{ note(2), note(3) };
    // An index stays as the place took it when the value assigns it.
    var i: usize = 0;
    i, arr[i] = .{ 2, 7 };
    // A field and a dereference go through the pointer the place read.
    var s: S = .{};
    var t: S = .{};
    var ps: *S = &s;
    var y: u8 = 0;
    var z: u8 = 0;
    var pz: *u8 = &z;
    ps.a, pz.*, y = .{ note(4), point(&pz, &y, 5), aim(&ps, &t, 6) };
    // A packed field takes its bits.
    var pk: P = .{};
    pk.hi, pk.lo = .{ 9, 3 };
    const want = [_]u8{ 1, 2, 3, 4, 5, 6 };
    var r: u8 = 0;
    for (want, 0..) |w, k| {
        if (log[k] != w) r |= 1;
    }
    if (n != want.len) r |= 2;
    if (arr[1] != 2 or x != 3) r |= 4;
    if (i != 2 or arr[0] != 7 or arr[2] != 0) r |= 8;
    if (s.a != 4 or t.a != 0 or z != 5 or y != 6) r |= 16;
    if (@as(u8, @bitCast(pk)) != 0x93) r |= 32;
    return if (r == 0) 42 else r;
}
"#,
        42,
    );
}

/// `@fieldParentPtr` may not increase the pointer's alignment unless an
/// `@alignCast` in its cast chain asserts it: the field pointer the parent
/// pointer type implies is aligned to the lesser of the parent's alignment
/// and the field's (a default-layout aggregate), the alignment its offset
/// leaves (an extern struct), or the parent's (a packed one).
#[test]
fn a_field_parent_pointer_does_not_increase_alignment_unasserted() {
    run_zig_both(
        r#"
const Base = struct { tag: u8 };
const A = struct { x: u32, base: Base };
const E = extern struct { a: u64, b: u64, c: u32 };
fn up(b: *Base) *A {
    return @alignCast(@fieldParentPtr("base", b));
}
fn upConst(b: *const Base) *const A {
    return @constCast(@alignCast(@fieldParentPtr("base", b)));
}
fn loose(b: *Base) *align(1) A {
    return @fieldParentPtr("base", b);
}
fn fromB(b: *u64) *E {
    return @fieldParentPtr("b", b);
}
const ca = A{ .x = 5, .base = .{ .tag = 1 } };
const cp: *const A = @alignCast(@fieldParentPtr("base", &ca.base));
pub fn main() u8 {
    var a = A{ .x = 30, .base = .{ .tag = 2 } };
    var e = E{ .a = 1, .b = 2, .c = 3 };
    const n = up(&a.base).x + upConst(&a.base).x / 10 + loose(&a.base).x / 30;
    return @intCast(n + fromB(&e.b).c + cp.x);
}
"#,
        42,
    );
    let a = "const Base = struct { tag: u8 }; const A = struct { x: u32, base: Base };";
    for body in [
        format!(
            r#"{a} fn up(b: *Base) *A {{ return @fieldParentPtr("base", b); }}
pub fn main() u8 {{ var x = A{{ .x = 1, .base = .{{ .tag = 2 }} }}; return @intCast(up(&x.base).x); }}"#
        ),
        String::from(
            r#"const E = extern struct { a: u64, c: u32, d: u32 };
fn up(d: *u32) *E { return @fieldParentPtr("d", d); }
pub fn main() u8 { var e = E{ .a = 1, .c = 2, .d = 3 }; return @intCast(up(&e.d).c); }"#,
        ),
        format!(
            r#"{a} const ca = A{{ .x = 5, .base = .{{ .tag = 1 }} }};
const cp: *const A = @fieldParentPtr("base", &ca.base);
pub fn main() u8 {{ return @intCast(cp.x); }}"#
        ),
        String::from(
            r#"const U = union { a: u8, b: u64 };
fn up(a: *u8) *U { return @fieldParentPtr("a", a); }
pub fn main() u8 { var u = U{ .a = 1 }; return up(&u.a).a; }"#,
        ),
    ] {
        let errs = compile_errors(&body);
        let want = "@fieldParentPtr increases pointer alignment";
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
    }
}

#[test]
fn the_builtin_target_lists_zigs_architectures_and_systems() {
    run_zig_both(
        r#"
const builtin = @import("builtin");
const std = @import("std");
pub fn main() u8 {
    const a = builtin.cpu.arch;
    var r: u8 = 0;
    if (a.isAarch64() != (a == .aarch64) or a.isAARCH64() != a.isAarch64()) r |= 1;
    if (a.isX86() != (a == .x86_64)) r |= 2;
    if (a.isWasm() or a.isMIPS() or a.isRISCV() or a.isPowerPC64() or a.isSpirV() or a.isArm()) r |= 4;
    if (a.endian() != .little or std.Target.Cpu.Arch.mips.endian() != .big) r |= 8;
    if (builtin.os.tag.isDarwin() != (builtin.os.tag == .macos)) r |= 16;
    if (builtin.os.tag == .haiku or !std.Target.Os.Tag.freebsd.isBSD()) r |= 32;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_loop_with_else_takes_the_peer_type_of_its_breaks_and_else() {
    run_zig_both(
        r#"
fn find(slice: []const u8, x: u8) ?u8 {
    if (for (slice) |item| {
        if (item == x) break item;
    } else null) |v| return v;
    return null;
}
fn findWhile(slice: []const u8, x: u8) ?u8 {
    var i: usize = 0;
    return while (i < slice.len) : (i += 1) {
        if (slice[i] == x) break slice[i];
    } else null;
}
pub fn main() u8 {
    const s = [_]u8{ 1, 2, 10 };
    var r: u8 = 0;
    if (find(&s, 10) != 10 or find(&s, 3) != null) r |= 1;
    if (findWhile(&s, 2) != 2 or findWhile(&s, 3) != null) r |= 2;
    if (comptime find(&s, 3) != null) r |= 4;
    var i: usize = 0;
    _ = &i;
    const t = for (s[i..]) |item| {
        if (item == 7) break item;
    } else null;
    if (@TypeOf(t) != ?u8 or t != null) r |= 8;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_for_loop_takes_pointers_vectors_and_comptime_lengths() {
    run_zig_both(
        r#"
fn sum(comptime a: u8, b: usize) usize {
    return a + b;
}
pub fn main() u8 {
    var buf: [10]u8 = undefined;
    const slice: []const u8 = "blah";
    const ptr: [*]u8 = buf[0..4];
    var r: u8 = 0;
    for (ptr, slice) |*a, b| a.* = b;
    if (buf[0] != 'b' or buf[3] != 'h') r |= 1;
    for (ptr, 0..4) |*a, i| a.* = @intCast('A' + i);
    if (buf[0] != 'A' or buf[3] != 'D') r |= 2;
    const v: @Vector(3, u8) = .{ 1, 2, 3 };
    var n: usize = 0;
    for (v) |x| n += x;
    if (n != 6) r |= 4;
    for (slice) |*c| {
        if (@TypeOf(c) != *const u8) r |= 8;
    }
    const empty: []const u8 = &.{};
    for (empty, 0..empty.len) |_, _| comptime unreachable;
    var start: usize = 3;
    _ = &start;
    n = 0;
    inline for ("hello"[3..5], start..5) |a, b| n += sum(a, b);
    if (n != 'l' + 'o' + 7) r |= 16;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_for_loop_rejects_operands_without_a_matching_length() {
    let errs = compile_errors(
        r#"
const a = [_]u8{ 1, 2, 3 };
fn int() void {
    const x: u32 = 5;
    for (x) |c| _ = c;
}
fn many() void {
    var p: [*]const u8 = "ab";
    _ = &p;
    for (p) |c| _ = c;
}
fn arrays() void {
    const b = [_]u8{ 1, 2 };
    for (a, b) |c, d| _ = c + d;
}
fn range() void {
    inline for (a, 0..2) |c, i| _ = c + i;
}
pub fn main() void {
    int();
    many();
    arrays();
    range();
}
"#,
    );
    let msgs: alloc::vec::Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "type `u32` is not indexable and not a range",
            "unbounded for loop",
            "non-matching for loop lengths",
            "non-matching for loop lengths"
        ],
        "{errs:?}"
    );
    let notes: alloc::vec::Vec<&str> = errs[2].notes.iter().map(|n| n.message.as_str()).collect();
    assert_eq!(
        notes,
        ["length 3 here", "length 2 here", "called from here"]
    );
}

#[test]
fn an_assignment_needs_a_variable_and_a_coercion_keeps_const() {
    let errs = compile_errors(
        r#"
var g: u8 = 1;
const k: u8 = 2;
const s: []const u8 = "abc";
fn local() void {
    const x: u8 = 1;
    x = 2;
}
fn global() void {
    k = 3;
}
fn element() void {
    s[0] = 1;
}
fn capture() void {
    for (s) |*c| c.* = 'z';
}
fn coerce(c: *const u8) void {
    const q: *u8 = c;
    q.* = 1;
}
fn param(n: u8) void {
    n = 3;
}
pub fn main() void {
    local();
    global();
    element();
    capture();
    coerce(&g);
    param(1);
}
"#,
    );
    let msgs: alloc::vec::Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "cannot assign to constant",
            "cannot assign to constant",
            "cannot assign to constant",
            "cannot assign to constant",
            "expected type `*u8`, found `*const u8`",
            "cannot assign to constant"
        ],
        "{errs:?}"
    );
    assert_eq!(errs[4].notes[0].message, "cast discards const qualifier");
}

#[test]
fn variables_and_mutable_pointers_take_assignments() {
    run_zig_both(
        r#"
var g: u8 = 1;
const S = struct { a: u8, b: [2]u8 };
fn set(p: *S, v: u8) void {
    p.a = v;
    p.b[1] = v;
}
pub fn main() u8 {
    var s: S = .{ .a = 0, .b = .{ 0, 0 } };
    set(&s, 4);
    var empty: []u8 = &[_]u8{};
    empty = &.{};
    var buf = [_]u8{ 1, 2 };
    const m: []u8 = &buf;
    m[0] = 7;
    const c: *const u8 = &g;
    @constCast(c).* = 9;
    var a: u8, var b: u8 = .{ 1, 2 };
    a, b = .{ b, 3 };
    return s.a + s.b[1] + @as(u8, @intCast(empty.len)) + buf[0] + g + b - a;
}
"#,
        4 + 4 + 7 + 9 + 1,
    );
}

#[test]
fn a_while_loop_with_a_comptime_false_condition_skips_its_body() {
    run_zig_both(
        r#"
fn f(v: *const u8) u8 {
    while (@typeInfo(@TypeOf(v)) == .int) : (@compileError("continue")) {
        @compileError("body");
    }
    return while (false) {} else v.*;
}
pub fn main() u8 {
    const x: u8 = 5;
    return f(&x);
}
"#,
        5,
    );
}

#[test]
fn as_bytes_keeps_the_pointer_attributes() {
    run_zig_both(
        r#"
const std = @import("std");
const U = struct { a: u32, b: u16 };
pub fn main() u8 {
    var x: U = .{ .a = 0, .b = 0 };
    const c: U = .{ .a = 1, .b = 2 };
    const s = std.mem.asBytes(&x);
    var r: u8 = 0;
    if (@TypeOf(s) != *align(4) [8]u8) r |= 1;
    if (@TypeOf(std.mem.asBytes(&c)) != *align(4) const [8]u8) r |= 2;
    const b: []u8 = s;
    b[0] = 7;
    if (x.a != 7) r |= 4;
    return r;
}
"#,
        0,
    );
}

#[test]
fn const_and_volatile_casts_drop_their_qualifier() {
    run_zig_both(
        r#"
var g: u8 = 1;
pub fn main() u8 {
    const c: *const u8 = &g;
    const v: ?*volatile u8 = &g;
    var r: u8 = 0;
    if (@TypeOf(@constCast(c)) != *u8) r |= 1;
    if (@TypeOf(@volatileCast(v)) != ?*u8) r |= 2;
    @constCast(c).* = 9;
    if (g != 9) r |= 4;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_many_item_pointer_and_an_array_pointer_have_a_peer_type() {
    run_zig_both(
        r#"
const E = error{Foo};
pub fn main() u8 {
    var a: E = error.Foo;
    var b: *const [5:0]u8 = "hello";
    var c: ?[*:0]u8 = null;
    var x: u8 = 2;
    _ = .{ &a, &b, &c, &x };
    var r: u8 = 0;
    if (@TypeOf(a, b, c) != E!?[*:0]const u8) r |= 1;
    if (@TypeOf(c.?, b) != [*:0]const u8) r |= 2;
    const s = switch (x) {
        0 => a,
        1 => c,
        else => b,
    } catch unreachable;
    if (s.?[4] != 'o') r |= 4;
    return r;
}
"#,
        0,
    );
}

#[test]
fn a_comptime_var_takes_a_store_through_its_payload() {
    run_zig_both(
        r#"
pub fn main() u8 {
    comptime var m: ?u8 = null;
    inline for ("ab") |_| {
        m = 0;
        m.? += 5;
    }
    return comptime m.?;
}
"#,
        5,
    );
}

#[test]
fn try_and_catch_need_an_error_union() {
    let errs = compile_errors(
        r#"
var o: ?u8 = 1;
fn c() u8 {
    return o catch 2;
}
fn t() !u8 {
    return try o;
}
fn f() !u8 {
    return c() + try t();
}
pub fn main() u8 {
    return f() catch 0;
}
"#,
    );
    let msgs: alloc::vec::Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        msgs,
        [
            "expected error union type, found `?u8`",
            "expected error union type, found `?u8`"
        ],
        "{errs:?}"
    );
}

#[test]
fn the_address_of_a_place_takes_its_constness_and_alignment() {
    run_zig_both(
        r#"
const E = extern struct { a: u32, b: u16, c: u16 };
const S = struct { a: u32, b: u8 align(8) };
var g: u32 align(16) = 0;
var ge: E align(16) = .{ .a = 0, .b = 0, .c = 0 };
fn id(p: anytype) @TypeOf(p) {
    return p;
}
pub fn main() u8 {
    var x: u8 = 0;
    const p: @TypeOf(&x) = &x;
    p.* = 3;
    const c: u8 = 1;
    var arr: [4]u32 align(16) = .{ 0, 0, 0, 0 };
    var s: S align(16) = .{ .a = 0, .b = 0 };
    _ = &s;
    var r: u8 = 0;
    if (@TypeOf(&c) != *const u8) r |= 1;
    if (@TypeOf(id(&x)) != *u8) r |= 2;
    if (@TypeOf(&g) != *align(16) u32) r |= 4;
    if (@TypeOf(&ge.b) != *align(4) u16 or @TypeOf(&ge.c) != *align(2) u16) r |= 8;
    if (@TypeOf(&arr[0]) != *align(16) u32 or @TypeOf(&arr[1]) != *align(4) u32) r |= 16;
    if (@TypeOf(&s.a) != *u32 or @TypeOf(&s.b) != *align(8) u8) r |= 32;
    arr[1] = r;
    return x + @as(u8, @intCast(arr[1])) + c;
}
"#,
        4,
    );
}

#[test]
fn a_field_or_element_address_has_a_type_without_reading_the_storage() {
    run_zig_both(
        r#"
var data: [256]u8 align(16) = undefined;
const S = packed struct { a: i32, b: u8 };
pub fn main() u8 {
    const s: []align(128) const u16 = undefined;
    if (@TypeOf(&s[0]) != *align(128) const u16) return 1;
    if (@TypeOf(&s[2]) != *align(4) const u16) return 2;
    const a: *align(16) [4]u8 = undefined;
    if (@TypeOf(&a[2]) != *align(2) u8) return 3;
    const b: [*]align(64) const u16 = @ptrFromInt(4096);
    if (@TypeOf(&b[4]) != *align(8) const u16) return 4;
    const p: *align(16) S = @alignCast(@as(*align(1) S, @ptrCast(&data[0])));
    if (@typeInfo(@TypeOf(&p.a)).pointer.attrs.@"align" != 16) return 5;
    return 42;
}
"#,
        42,
    );

    for (ty, msg) in [
        ("[2]u8", "index 2 outside array"),
        ("*[2]u8", "index 2 outside array"),
        ("[*]u8", "use of undefined value"),
    ] {
        let src = format!(
            "pub fn main() u8 {{ const a: {ty} = undefined; return if (@TypeOf(&a[2]) == *u8) 0 else 1; }}"
        );
        let errors = compile_errors(&src);
        assert!(errors.iter().any(|e| e.message.contains(msg)), "{errors:?}");
    }
}

#[test]
fn a_slice_keeps_the_alignment_and_qualifiers_of_what_it_slices() {
    run_zig_both(
        r#"
var g: [4]u32 align(16) = .{ 1, 2, 3, 4 };
pub fn main() u8 {
    var smaller align(2) = [_]u32{ 1, 2, 3, 4 };
    var zero: usize = 0;
    _ = &zero;
    const c = [_]u8{ 5, 6 };
    const v: *volatile [4]u32 = &g;
    var r: u8 = 0;
    const g02 = g[0..2];
    const g1 = g[1..];
    const c0 = c[0..];
    const v13 = v[1..3];
    if (@TypeOf(g02) != *align(16) [2]u32) r |= 1;
    if (@TypeOf(g1) != *align(4) [3]u32) r |= 2;
    if (@TypeOf(smaller[zero..]) != []align(2) u32) r |= 4;
    if (@TypeOf(smaller[zero..].ptr) != [*]align(2) u32) r |= 8;
    if (@TypeOf(c0) != *const [2]u8) r |= 16;
    if (@TypeOf(v13) != *volatile [2]u32 or @TypeOf(v[zero..]) != []volatile u32) r |= 32;
    const s = smaller[zero..];
    return r + @as(u8, @intCast(s[3])) + c[1];
}
"#,
        10,
    );
}

#[test]
fn pointer_casts_of_slices_keep_both_words() {
    run_zig_both(
        r#"
fn f(slice: []align(1) u32) usize {
    const s: []align(4) u32 = @alignCast(slice);
    return s.len * 10 + s[1];
}
pub fn main() u8 {
    var array align(4) = [_]u32{ 1, 7 };
    var bytes = [_]u8{ 1, 0, 2, 0, 3, 0 };
    const b: []u8 = &bytes;
    const h: []align(1) u16 = @ptrCast(b);
    const c: []const u32 = &array;
    const m: []u32 = @constCast(c);
    m[0] = 4;
    const o: ?[]align(1) u32 = &array;
    const oa: ?[]align(4) u32 = @alignCast(o);
    return @intCast(f(&array) + h.len * 10 + h[2] + oa.?[0]);
}
"#,
        27 + 30 + 3 + 4,
    );
}

#[test]
fn zero_size_fields_and_locals_take_their_alignment() {
    run_zig_both(
        r#"
const S = extern struct { x: u8, a: [0]u16 = .{}, y: u8 };
const T = struct { arr: [0]usize = .{} };
pub fn main() u8 {
    var v32: void align(32) = {};
    var t32: T align(32) = .{};
    _ = &v32;
    _ = &t32;
    var r: u8 = 0;
    if (@alignOf(S) != 2 or @sizeOf(S) != 4) r |= 1;
    if (@offsetOf(S, "a") != 2 or @offsetOf(S, "y") != 2) r |= 2;
    if (@alignOf(T) != @alignOf(usize)) r |= 4;
    if (@intFromPtr(&v32) % 32 != 0 or @intFromPtr(&t32.arr) % 32 != 0) r |= 8;
    return r;
}
"#,
        0,
    );
}

/// The C99 printf family is badc's libc's on Windows, as for C: msvcrt.dll
/// exports no `snprintf`, so a Windows program takes it from the link, and
/// the other targets import it from their C library.
#[test]
fn snprintf_is_a_c_library_import_except_on_windows() {
    let src = r#"
extern "c" fn snprintf(buf: [*]u8, size: usize, fmt: [*:0]const u8, ...) c_int;
pub fn main() u8 {
    var buf: [8]u8 = undefined;
    return @intCast(snprintf(&buf, buf.len, "%d", @as(c_int, 7)));
}
"#;
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile failed");
        let imported =
            (prog.dylibs.iter()).any(|d| d.bindings.iter().any(|b| b.local_name == "snprintf"));
        assert_eq!(imported, !target.is_windows(), "{target:?}");
    }
}

fn run_variadic(src: &str, expected: i64) {
    run_zig_both(src, expected);
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
        Target::Wasm32Wasi,
        Target::Wasm64Wasi,
    ] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile");
        let got = vm(prog)
            .run()
            .unwrap_or_else(|e| panic!("{target:?}: {e:?}"));
        assert_eq!(got, expected, "{target:?}");
    }
}

#[test]
fn variadic_definitions_advance_and_copy_the_target_list() {
    let src = r#"
fn first(...) callconv(.c) c_int {
    var ap = @cVaStart();
    defer @cVaEnd(&ap);
    _ = @cVaArg(&ap, c_int);
    return @cVaArg(&ap, c_int);
}
fn sum(count: usize, ...) callconv(.c) c_int {
    var ap = @cVaStart();
    defer @cVaEnd(&ap);
    var copy = @cVaCopy(&ap);
    defer @cVaEnd(&copy);
    var result: c_int = 0;
    for (0..count) |_| {
        result += @cVaArg(&ap, c_int);
        result += @cVaArg(&copy, c_int) * 2;
    }
    return result;
}
fn mixed(x: c_int, ...) callconv(.c) c_int {
    var ap = @cVaStart();
    defer @cVaEnd(&ap);
    const a = @cVaArg(&ap, f32);
    const b = @cVaArg(&ap, f64);
    const p = @cVaArg(&ap, *c_int);
    if (a != 2.25 or b != -7.125) return 0;
    return x + p.*;
}
pub fn main() u8 {
    if (first(@as(c_int, -9), @as(c_int, 7)) != 7) return 1;
    if (sum(9, @as(i8, -1), @as(u8, 2), @as(c_int, 3), @as(c_int, 4), @as(c_int, 5),
        @as(c_int, 6), @as(c_int, 7), @as(c_int, 8), @as(c_int, 9)) != 129) return 2;
    var x: c_int = 37;
    if (mixed(5, @as(f32, 2.25), @as(f64, -7.125), &x) != 42) return 3;
    return 0;
}
"#;
    run_variadic(src, 0);
}

#[test]
fn variadic_aggregate_arguments_use_the_target_register_classes() {
    let src = r#"
const std = @import("std");
const Mix = extern struct { x: f64, y: c_int };
const Hom = extern struct { a: f64, b: f64 };
const Big = extern struct { x: i64, y: i64, z: i64 };
fn read(ap: *std.builtin.VaList) c_int {
    const a = @cVaArg(ap, Mix);
    const b = @cVaArg(ap, Hom);
    const c = @cVaArg(ap, Big);
    if (a.x != 1.25 or a.y != 10) return 1;
    if (b.a != -7.5 or b.b != 0.75) return 2;
    if (c.x != 111 or c.y != 222 or c.z != 333) return 3;
    return @cVaArg(ap, c_int);
}
fn records(...) callconv(.c) c_int {
    var ap = @cVaStart();
    defer @cVaEnd(&ap);
    return read(&ap);
}
pub fn main() u8 {
    const v = records(Mix{ .x = 1.25, .y = 10 }, Hom{ .a = -7.5, .b = 0.75 },
        Big{ .x = 111, .y = 222, .z = 333 }, @as(c_int, 42));
    return @intCast(v);
}
"#;
    run_variadic(src, 42);
}

#[test]
fn a_required_tail_call_checks_the_variadic_part_of_the_signature() {
    for (outer, inner) in [(", ...", ""), ("", ", ..."), (", ...", ", ...")] {
        let source = format!(
            r#"
fn target(n: u32{inner}) callconv(.c) u32 {{ return n; }}
fn caller(n: u32{outer}) callconv(.c) u32 {{ return @call(.always_tail, target, .{{n}}); }}
pub fn main() u8 {{ return @truncate(caller(7)); }}
"#
        );
        let errors = compile_errors(&source);
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("unable to perform tail call")),
            "{source}: {errors:?}"
        );
    }
}

#[test]
fn variadic_builtins_require_a_variadic_callee_and_a_c_parameter_type() {
    for (src, text) in [
        (
            "pub fn main() void { _ = @cVaStart(); }",
            "non-variadic function",
        ),
        (
            r#"fn get(...) callconv(.c) void {
            var ap = @cVaStart();
            _ = @cVaArg(&ap, []const u8);
        }
        pub fn main() void { get(); }"#,
            "from variadic argument",
        ),
        (
            r#"fn get(...) callconv(.c) void { }
        pub fn main() void { get(1.0); }"#,
            "must be casted",
        ),
    ] {
        let Err(errors) = compile_source(src) else {
            panic!("{src} compiled")
        };
        assert!(
            errors.iter().any(|e| e.message.contains(text)),
            "{errors:?}"
        );
    }
}

/// A variadic argument passes as Zig's `coerceVarArgParam` takes it: a
/// float narrower than `f64` as `f64`, an integer as `c_int` or `c_uint`
/// when one holds it; a literal needs a fixed-size type.
#[test]
fn variadic_arguments_widen_to_double_and_c_int() {
    run_zig_both(
        r#"
extern "c" fn snprintf(buf: [*]u8, size: usize, fmt: [*:0]const u8, ...) c_int;
extern "c" fn strcmp(a: [*:0]const u8, b: [*:0]const u8) c_int;
pub fn main() u8 {
    var buf: [64]u8 = undefined;
    var h: f16 = 0.5;
    var f: f32 = 1.5;
    var b: u8 = 200;
    var s: i16 = -3;
    var w: u64 = 1 << 40;
    _ = .{ &h, &f, &b, &s, &w };
    const n = snprintf(&buf, buf.len, "%.1f %.1f %u %d %llu", h, f, b, s, w);
    if (n != 28) return 1;
    if (strcmp(@ptrCast(&buf), "0.5 1.5 200 -3 1099511627776") != 0) return 2;
    return 42;
}
"#,
        42,
    );
    // Under SysV and AAPCS64 a variadic double travels in a vector register,
    // which the host's own convention may not show.
    let src = r#"
extern "c" fn snprintf(buf: [*]u8, size: usize, fmt: [*:0]const u8, ...) c_int;
pub fn main() u8 {
    var buf: [64]u8 = undefined;
    var f: f32 = 1.5;
    var b: u8 = 200;
    _ = .{ &f, &b };
    return @intCast(snprintf(&buf, buf.len, "%.1f %u %f", f, b, @as(f64, 2.5)));
}
"#;
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile failed");
        let funcs = crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&prog, target, false, true)
            .expect("ssa");
        let mask = (funcs.iter().flat_map(|f| f.insts.iter()))
            .find_map(|i| match i {
                crate::badc_codegen::ir::Inst::Call { call, .. }
                | crate::badc_codegen::ir::Inst::CallExt { call, .. }
                    if call.args.len() == 6 =>
                {
                    Some(call.fp_arg_mask.clone())
                }
                _ => None,
            })
            .expect("the snprintf call");
        let fp: Vec<usize> = (0..6).filter(|&i| mask.has(i)).collect();
        assert_eq!(fp, [3, 5], "{target:?}");
    }
    let Err(errs) = compile_source(
        r#"
extern "c" fn printf(fmt: [*:0]const u8, ...) c_int;
fn int() void {
    _ = printf("%d", 5);
}
fn float() void {
    _ = printf("%f", 1.5);
}
pub fn main() void {
    int();
    float();
}
"#,
    ) else {
        panic!("a literal passed to a variadic function compiled");
    };
    let msgs: Vec<String> = errs.iter().map(|e| e.message.clone()).collect();
    assert_eq!(msgs.len(), 2, "{msgs:?}");
    assert!(
        msgs.iter()
            .all(|m| m.contains("must be casted to a fixed-size number type"))
    );
}

/// A `|*x|` capture at comptime points into the comptime variable switched
/// or branched on, and `continue :s v` of a labeled switch makes `v` the
/// place its next prong captures. A pointer capture of a prong with several
/// cases has the peer type of their field pointers, whose alignment is the
/// lowest of theirs.
#[test]
fn comptime_pointer_captures_point_into_the_operand() {
    run_zig_both(
        r#"
const U = union(enum) { a: u32, b: u32, c: u8 };
const V = union(enum) { a: u8 align(8), b: u8 align(4), c: u8 };
fn bump() [4]u32 {
    var u: U = .{ .a = 1 };
    switch (u) {
        .a => |*x| x.* += 10,
        else => {},
    }
    var o: ?u32 = 5;
    if (o) |*x| x.* *= 3;
    var e: anyerror!u32 = 7;
    if (e) |*x| x.* += 1 else |_| {}
    var p: U = .{ .a = 100 };
    var q: U = .{ .b = 200 };
    s: switch (p) {
        .a => |*x| {
            x.* += 1;
            continue :s q;
        },
        .b => |*x| x.* += 2,
        .c => {},
    }
    const v = V{ .a = 1 };
    const ok = switch (v) {
        .a, .b => |*ptr| @TypeOf(ptr) == *align(4) const u8,
        .c => false,
    };
    return .{ u.a, o.?, (e catch 0) + @intFromBool(ok), p.a * 1000 + q.b };
}
pub fn main() u8 {
    const r = comptime bump();
    if (r[0] != 11) return 1;
    if (r[1] != 15) return 2;
    if (r[2] != 9) return 3;
    if (r[3] != 101 * 1000 + 202) return 4;
    var x: u32 align(8) = 1;
    var y: u32 align(2) = 2;
    var flag = true;
    _ = .{ &x, &y, &flag };
    const pa: *align(8) u32 = &x;
    const pb: *align(2) u32 = &y;
    if (@TypeOf(if (flag) pa else pb) != *align(2) u32) return 5;
    return 42;
}
"#,
        42,
    );
}

/// A block or a labeled switch whose result comes from comptime-known
/// values is comptime-known, as Zig analyzes it; a run-time `var` it
/// declares makes it run-time.
#[test]
fn blocks_and_labeled_switches_of_comptime_values_are_comptime_known() {
    run_zig_both(
        r#"
fn check(comptime ok: bool) void {
    if (!ok) @compileError("not ok");
}
pub fn main() u8 {
    const a = blk: {
        const t = 3;
        break :blk t == 3;
    };
    check(a);
    const b = s: switch (@as(u32, 6)) {
        0...4 => break :s false,
        6 => continue :s 7,
        7 => break :s true,
        else => break :s false,
    };
    check(b);
    const c = switch (@as(u8, 1)) {
        1 => blk: {
            break :blk true;
        },
        else => false,
    };
    check(c);
    return 42;
}
"#,
        42,
    );
    let errs = compile_errors(
        r#"
fn check(comptime ok: bool) void {
    _ = ok;
}
pub fn main() void {
    const x = blk: {
        var t: u32 = 0;
        t += 1;
        break :blk t == 1;
    };
    check(x);
}
"#,
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].message, "unable to resolve comptime value");
}

/// A run-time argument to a `comptime` parameter is an error at the
/// argument, as Zig reports it, not inside the callee.
#[test]
fn a_comptime_parameter_needs_a_comptime_known_argument() {
    let errs = compile_errors(
        r#"
fn check(comptime ok: bool) u8 {
    return if (ok) 1 else 0;
}
pub fn main() u8 {
    var v = true;
    _ = &v;
    return check(v);
}
"#,
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].message, "unable to resolve comptime value");
    let notes: Vec<&str> = errs[0].notes.iter().map(|n| n.message.as_str()).collect();
    assert_eq!(
        notes,
        ["argument to comptime parameter must be comptime-known"]
    );
}

/// A call of a function that returns `type` gives each argument its
/// parameter's type, one that depends on an earlier argument included.
#[test]
fn an_argument_of_a_function_returning_a_type_takes_its_parameters_type() {
    let src = r#"
fn Options(comptime T: type) type {
    return struct { item: type, len: T = 3 };
}
fn List(comptime T: type, comptime o: Options(T)) type {
    return struct {
        pub const Item = o.item;
        pub const len = o.len;
    };
}
const E = enum(u8) { a = 1, b = 9 };
fn Tag(comptime T: type, comptime e: T) type {
    return struct { pub const n: u8 = @intFromEnum(e); };
}
fn six() usize { return 6; }
fn Bytes(n: usize) type { return [n]u8; }
pub fn main() u8 {
    const A = List(u8, .{ .item = u64 });
    const B = List(u16, .{ .item = u32, .len = 7 });
    if (@TypeOf(B.len) != u16) return 1;
    return @sizeOf(A.Item) + A.len + @sizeOf(B.Item) + B.len + Tag(E, .b).n + @sizeOf(Bytes(six())) + 5;
}
"#;
    run_zig_both(src, 42);
}

/// A comptime call through a function pointer gives each argument the
/// parameter's type in the pointer's type.
#[test]
fn an_argument_of_a_comptime_call_through_a_pointer_takes_its_parameters_type() {
    let src = r#"
const Point = struct { x: u8, y: u8 = 2 };
const Node = union(enum) { move: Point, close: struct {} };
fn count(n: *u8, node: Node) error{Full}!void {
    n.* += switch (node) { .move => |p| p.x + p.y, .close => 30 };
}
fn walk(E: type, handler: *const fn (*u8, Node) E!void, n: *u8) !void {
    try handler(n, .{ .move = .{ .x = 10 } });
    try handler(n, .{ .close = .{} });
}
fn total() !u8 {
    var n: u8 = 0;
    try walk(error{Full}, count, &n);
    return n;
}
pub fn main() u8 {
    const len = comptime total() catch unreachable;
    var nodes: [len]u8 = undefined;
    nodes[41] = 0;
    return nodes.len;
}
"#;
    run_zig_both(src, 42);
}

/// AstGen takes the operand of a pointer capture, a store, a slice, and a
/// method call by reference, through `orelse`, `catch`, `try` and branches.
#[test]
fn a_place_is_reached_through_an_unwrap_and_a_branch() {
    let src = r#"
const P = struct {
    n: u32,
    a: [2]u8 = .{ 0, 0 },
    fn inc(p: *P) void { p.n += 1; }
};
const U = union(enum) { a: u32, b: u8 };
var o: ?P = .{ .n = 1 };
var e: anyerror!P = .{ .n = 1 };
var oo: ??u32 = @as(?u32, 5);
var u: ?U = .{ .a = 5 };
fn stores() !u8 {
    (o orelse return 1).n = 7;
    (e catch return 1).n = 8;
    (try e).a[1] = 3;
    (e catch return 1).a[1] += 3;
    (o orelse return 1).inc();
    if (o.?.n != 8 or (try e).n != 8 or (try e).a[1] != 6) return 1;
    (o orelse return 1) = .{ .n = 20 };
    (try e) = .{ .n = 21 };
    return if (o.?.n == 20 and (try e).n == 21) 0 else 1;
}
fn captures() u8 {
    switch (u orelse return 2) {
        .a => |*v| v.* += 1,
        .b => {},
    }
    if (oo orelse return 2) |*p| p.* += 1;
    while (oo orelse return 2) |*p| {
        p.* += 1;
        if (p.* > 8) break;
    }
    return if (u.?.a == 6 and oo.?.? == 9) 0 else 2;
}
fn branches(c: bool) u8 {
    var x: U = .{ .a = 1 };
    var y: U = .{ .a = 2 };
    var q: ?u32 = 4;
    var r: ?u32 = 5;
    switch (if (c) x else y) {
        .a => |*v| v.* = 30,
        .b => {},
    }
    if (if (c) q else r) |*v| v.* = 40;
    switch (blk: {
        break :blk x;
    }) {
        .a => |*v| v.* += 50,
        .b => {},
    }
    return if (x.a == 51 and y.a == 30 and q.? == 4 and r.? == 40) 0 else 4;
}
fn slices(n: usize) u8 {
    var arr: ?[3]u8 = .{ 1, 2, 3 };
    (arr orelse return 8)[n..][0] = 9;
    return if (arr.?[1] == 9) 0 else 8;
}
const W = struct { p: P = .{ .n = 1 }, e: [2]P = .{ .{ .n = 1 }, .{ .n = 1 } }, q: ?U = .{ .a = 1 } };
fn parts(w: *?W, i: usize) u8 {
    (w.* orelse return 32).p.inc();
    (w.* orelse return 32).e[1].inc();
    (w.* orelse return 32).e[i].inc();
    if ((w.* orelse return 32).q) |*q| q.a += 5;
    switch ((w.* orelse return 32).q.?) {
        .a => |*v| v.* += 1,
        .b => {},
    }
    const s = (w.* orelse return 32).p.a[1..];
    s[0] = 9;
    const r = w.*.?;
    return if (r.p.n == 2 and r.e[1].n == 3 and r.q.?.a == 7 and r.p.a[1] == 9) 0 else 32;
}
fn knownParts() u8 {
    var w: ?W = .{};
    return parts(&w, 1);
}
fn known() u8 {
    var x: ?P = .{ .n = 1 };
    var v: ?U = .{ .a = 1 };
    (x orelse unreachable).inc();
    (x orelse unreachable).n += 1;
    switch (v orelse unreachable) {
        .a => |*w| w.* += 1,
        .b => {},
    }
    const n = x.?.n;
    (x orelse unreachable) = .{ .n = 11 };
    return if (n == 3 and v.?.a == 2 and x.?.n == 11) 0 else 16;
}
pub fn main() u8 {
    var c = false;
    var n: usize = 1;
    _ = .{ &c, &n };
    const s = stores() catch 1;
    var w: ?W = .{};
    const at_comptime = comptime known() | knownParts();
    return s | captures() | branches(c) | slices(n) | known() | parts(&w, n) | at_comptime;
}
"#;
    run_zig_both(src, 0);
}

/// A method that takes a pointer to mutable gets the address of the receiver,
/// which is constant for a constant, a parameter, and a value no variable
/// holds. Zig reports it at the `.` of the call.
#[test]
fn a_method_does_not_change_a_constant_receiver() {
    let decls = "const P = struct { n: u32, fn inc(p: *P) void { p.n += 1; } };
        fn f() P { return .{ .n = 1 }; } fn g() ?P { return f(); }\n";
    for (body, at) in [
        ("f().inc();", ".inc"),
        ("const p: P = .{ .n = 1 }; p.inc();", ".inc"),
        ("const p = f(); p.inc();", ".inc"),
        ("(g() orelse return).inc();", ".inc"),
        ("comptime { const p: P = .{ .n = 1 }; p.inc(); }", ".inc"),
    ] {
        let src = format!("{decls}pub fn main() void {{ {body} }}");
        let errs = compile_errors(&src);
        assert_eq!(errs.len(), 1, "{body}: {errs:?}");
        assert_eq!(
            errs[0].message, "expected type `*root.P`, found `*const root.P`",
            "{body}"
        );
        if !body.starts_with("comptime") {
            let dot = decls.len() + src[decls.len()..].find(at).unwrap();
            assert_eq!(errs[0].span.start as usize, dot, "{body}");
        }
    }
    let param = format!("{decls}fn h(p: P) void {{ p.inc(); }} pub fn main() void {{ h(f()); }}");
    assert_eq!(compile_errors(&param).len(), 1);
}

/// A call through a type that a branch or an unwrap gives, and a method on a
/// variable that one of them, or a labeled block, selects.
#[test]
fn a_branch_supplies_the_namespace_or_the_receiver_of_a_call() {
    let src = r#"
const A = struct { fn make() u8 { return 3; } };
const B = struct { fn make() u8 { return 4; } };
const P = struct { n: u8, fn inc(p: *P) void { p.n += 1; } };
pub fn main() u8 {
    var bad: u8 = 0;
    if ((if (true) A else B).make() != 3) bad |= 1;
    if ((switch (@as(u8, 2)) { 1 => A, else => B }).make() != 4) bad |= 2;
    if ((@as(?type, B) orelse A).make() != 4) bad |= 8;
    var x: P = .{ .n = 1 };
    var y: P = .{ .n = 1 };
    var c = false;
    _ = .{ &x, &y, &c };
    (if (c) x else y).inc();
    (blk: { break :blk x; }).inc();
    if (x.n != 2 or y.n != 2) bad |= 16;
    var arr: ?[2]P = .{ x, y };
    (arr orelse return 32)[1].inc();
    if (arr.?[1].n != 3) bad |= 64;
    return bad;
}
"#;
    run_zig_both(src, 0);
}

/// The payload of a constant, and of a value no variable holds, is constant.
#[test]
fn an_unwrapped_constant_is_no_place_to_store() {
    for src in [
        "const o: ?u32 = 3; pub fn main() void { (o orelse return) = 4; }",
        "const U = union(enum) { a: u32 }; fn f() ?U { return .{ .a = 1 }; }
         pub fn main() void { switch (f() orelse return) { .a => |*v| v.* = 1 } }",
    ] {
        let errs = compile_errors(src);
        let texts: Vec<_> = errs.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(texts, ["cannot assign to constant"], "{src}");
    }
}

/// AstGen evaluates the base of an element or a slice, a place, before the
/// index and the bounds, and reads its pointer after them.
#[test]
fn a_base_is_evaluated_before_its_index() {
    let src = r#"
const Trace = struct {
    s: [8]u8 = @splat(0),
    n: usize = 0,
    fn at(t: *Trace, k: u8, v: usize) usize {
        t.s[t.n] = k;
        t.n += 1;
        return v;
    }
    fn is(t: *const Trace, want: []const u8) bool {
        for (want, 0..) |k, i| if (t.s[i] != k) return false;
        return t.n == want.len;
    }
};
const S = struct {
    a: [3]u8 = .{ 1, 2, 3 },
    b: [2][2]u8 = .{ .{ 4, 5 }, .{ 6, 7 } },
    p: []const u8 = "abc",
    fn move(s: *S) usize {
        s.p = "xyz";
        return 1;
    }
};
const table = [2]S{ .{}, .{} };
fn order() u32 {
    var local = [2]S{ .{}, .{} };
    const slice: []S = &local;
    const many: [*]S = &local;
    var bad: u32 = 0;
    var t: Trace = .{};
    var sum: u32 = table[t.at('a', 1)].a[t.at('b', 1)];
    if (!t.is("ab")) bad |= 1;
    t = .{};
    sum += local[t.at('a', 1)].b[t.at('b', 0)][t.at('c', 1)];
    if (!t.is("abc")) bad |= 2;
    t = .{};
    slice[t.at('a', 0)].a[t.at('b', 2)] = @intCast(t.at('c', 9));
    if (!t.is("abc")) bad |= 4;
    t = .{};
    many[t.at('a', 1)].a[t.at('b', 2)] += @intCast(t.at('c', 9));
    if (!t.is("abc")) bad |= 8;
    t = .{};
    const part = local[t.at('a', 0)].a[t.at('b', 1)..t.at('c', 3)];
    if (!t.is("abc")) bad |= 16;
    t = .{};
    const tail = slice[t.at('a', 0)..][t.at('b', 1)].p[t.at('c', 1)..];
    if (!t.is("abc")) bad |= 32;
    if (sum != 2 + 5 or part[1] != 9 or local[1].a[2] != 12 or tail.len != 2) bad |= 64;
    var s: S = .{};
    if (s.p[s.move()] != 'y') bad |= 128;
    s = .{};
    if (s.p[s.move()..2][0] != 'y') bad |= 256;
    s = .{};
    if ((&s.p[s.move()]).* != 'y') bad |= 512;
    return bad;
}
pub fn main() u8 {
    const known = comptime order();
    if (known != 0) return 1;
    const bad = order();
    return if (bad > 255) 255 else @intCast(bad);
}
"#;
    run_zig_both(src, 0);
}

/// The capture of a prong for several fields of a union has the peer type of
/// the payloads, and takes the active one coerced to it.
#[test]
fn a_capture_of_several_fields_is_coerced_to_one_type() {
    let src = r#"
const U = union(enum) { a: u8, b: u16, c: u32, s: []const u8, p: *const [3]u8, o: ?u8, n };
fn number(u: U) u32 {
    return switch (u) {
        .c, .b, .a => |x| x,
        else => 0,
    };
}
fn last(u: U) u8 {
    return switch (u) {
        .s, .p => |x| x[x.len - 1],
        .o, .a => |x| x orelse 99,
        else => 0,
    };
}
fn add(u: *U) void {
    switch (u.*) {
        .a => |*x| x.* += 1,
        inline .b, .c => |*x| x.* += 2,
        else => {},
    }
}
fn check() u8 {
    var u: U = .{ .c = 0xffff_ffff };
    if (number(u) != 0xffff_ffff) return 1;
    u = .{ .a = 200 };
    if (number(u) != 200 or last(u) != 200) return 2;
    u = .{ .b = 60000 };
    add(&u);
    if (number(u) != 60002) return 3;
    u = .{ .s = "slice" };
    if (last(u) != 'e') return 4;
    u = .{ .p = "abc" };
    if (last(u) != 'c') return 5;
    u = .{ .o = null };
    if (last(u) != 99) return 6;
    return 0;
}
pub fn main() u8 {
    const known = comptime check();
    return if (known != 0) known + 100 else check();
}
"#;
    run_zig_both(src, 0);
    let errs = compile_errors(
        "const U = union(enum) { a: u8, d: i8, n };\n\
         pub fn main() void { var u: U = .n; _ = &u; switch (u) { .d, .a => |x| _ = x, .n => {} } }",
    );
    let texts: Vec<_> = errs.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(texts, ["capture group with incompatible types"]);
}

/// Zig's `resolveUnionLayout` puts the tag or the payload first, whichever has
/// the larger alignment, and pads only the whole.
#[test]
fn a_union_orders_its_tag_and_payload_by_alignment() {
    let src = r#"
const A = union(enum) { a: [39]u8, b: u64 };
const B = union(enum) { a: [38]u8, b: u64 };
const C = union(enum) { a: [3]u8, b: u16 };
const D = union(enum) { a: struct { x: [5]u8 }, b: u32, c };
const E = union(enum(u16)) { a: [5]u8, b: u32 };
const F = union(enum(u64)) { a: [5]u8, b: u32 };
const G = union(enum) { a: u8, b: void };
const H = union(enum) { a: u128, b: [17]u8 };
const J = union(enum) { a: [0]u64, b: u8 };
const K = union(enum(u32)) { a: [3]u8, b: u16 };
const L = union(enum) { a: u8 align(4), b: [6]u8 };
const Bare = union { a: [39]u8, b: u64 };
const sizes = [_][2]u8{
    .{ 40, 8 }, .{ 40, 8 }, .{ 4, 2 }, .{ 8, 4 }, .{ 8, 4 },  .{ 16, 8 },
    .{ 2, 1 },  .{ 32, 16 }, .{ 8, 8 }, .{ 8, 4 }, .{ 8, 4 }, .{ 40, 8 },
};
const known = [3]A{ .{ .b = 5 }, .{ .a = @splat(3) }, .{ .b = 7 } };
var moved: E = .{ .a = .{ 1, 2, 3, 4, 5 } };
fn sum(u: A) u64 {
    return switch (u) {
        .a => |x| @as(u64, x[0]) + x[38],
        .b => |x| x,
    };
}
fn next(u: A) A {
    return switch (u) {
        .a => .{ .b = sum(u) },
        .b => |x| .{ .a = @splat(@intCast(x)) },
    };
}
pub fn main() u8 {
    inline for (.{ A, B, C, D, E, F, G, H, J, K, L, Bare }, sizes, 1..) |T, want, i| {
        if (@sizeOf(T) != want[0] or @alignOf(T) != want[1]) return i;
    }
    var us = known;
    for (&us, 0..) |*u, i| switch (u.*) {
        .a => |*x| x[38] = @intCast(i),
        .b => |*x| x.* += i,
    };
    if (us[0] != .b or us[1] != .a or us[2] != .b) return 20;
    if (sum(us[0]) != 5 or sum(us[1]) != 4 or sum(us[2]) != 9) return 21;
    const round = next(next(us[2]));
    if (round != .b or round.b != 18) return 22;
    if (moved != .a or moved.a[4] != 5) return 23;
    const p = &moved.a[4];
    p.* = 9;
    if (moved != .a or moved.a[4] != 9) return 24;
    moved = .{ .b = 0x01020304 };
    if (moved != .b or moved.b != 0x01020304) return 25;
    var bare: Bare = .{ .a = @splat(6) };
    bare.a[38] = 2;
    if (bare.a[37] + bare.a[38] != 8) return 26;
    bare = .{ .b = 8 };
    if (bare.b != 8) return 27;
    if (comptime sum(known[1]) + sum(next(known[0])) != 6 + 10) return 28;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// The operand of `@TypeOf` is analyzed as any other expression: its branches
/// are coerced to their type, which only a comptime branch has comptime-only.
#[test]
fn the_branches_of_a_typeof_operand_are_coerced_to_its_type() {
    let merged = |t| format!("value with comptime-only type `{t}` depends on runtime control flow");
    let int = || merged("comptime_int");
    for (operand, want) in [
        ("if (yes) 39 else 17", int()),
        (
            "switch (n) { 0 => 1, else => 7.5 }",
            merged("comptime_float"),
        ),
        ("if (yes) u8 else u16", merged("type")),
        ("blk: { if (yes) break :blk 1; break :blk 2; }", int()),
        ("while (yes) { break 1; } else 2", int()),
        (
            "if (yes) @as(usize, 97) else i",
            "expected type `usize`, found `i16`".into(),
        ),
        (
            "o orelse 300",
            "type `u8` cannot represent integer value `300`".into(),
        ),
    ] {
        let src = format!(
            "var yes = true;\nvar n: u8 = 1;\nvar i: i16 = 2;\nvar o: ?u8 = 3;\n\
             pub fn main() u8 {{ return @sizeOf(@TypeOf({operand})); }}\n"
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(&want)),
            "{operand}: {}",
            format_errors(&src, &errs)
        );
    }
    let src = r#"
var yes = true;
var n: u8 = 1;
var i: i16 = 2;
var o: ?u8 = 3;
pub fn main() u8 {
    if (@TypeOf(o orelse i) != i16) return 1;
    if (@TypeOf(@as(u8, if (yes) 1 else 2)) != u8) return 2;
    if (@TypeOf(if (yes) @as(u8, 1) else 2) != u8) return 3;
    if (@TypeOf(if (yes) 1 else unreachable) != comptime_int) return 4;
    if (@TypeOf(for ([_]u8{ 1, 2 }) |x| { if (x == n) break x; } else 5) != u8) return 5;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// A block, an `if`, a loop, or a `switch` that is a statement ends at its
/// last brace: a `(` after it begins the next statement.
#[test]
fn a_statement_ends_at_its_last_brace() {
    let src = r#"
const S = struct { n: u8 = 0 };
var a: S = .{};
var b: S = .{};
var o: ?S = .{};
fn steps(k: u8) u8 {
    var n: u8 = 0;
    if (k == 0) { n += 1; }
    (if (k == 1) a else b).n += 1;
    if (k == 0) { n += 1; } else { n += 2; }
    (o orelse return 99).n += 1;
    if (k == 9) n += 1 else switch (k) { 0 => n += 4, else => n += 8 }
    (a).n += 1;
    switch (k) { 0 => {}, else => n += 1 }
    (a).n += 1;
    while (n < 3) { n += 1; }
    (b).n += 1;
    for (0..2) |_| { n += 1; }
    (b.n) += 1;
    for (0..2) |_| { n += 1; } else switch (k) { else => n += 1 }
    (b).n += 1;
    { n += 1; }
    (b).n += 1;
    done: { if (k == 2) break :done; n += 1; }
    (&b).n += 1;
    again: switch (k) { 7 => continue :again 8, else => n += 1 }
    (&b).*.n += 1;
    defer { n += 1; }
    (b).n += 1;
    inline for (0..2) |_| { n += 1; }
    (b).n += 1;
    const v = switch (k) { 0 => a, else => b }.n + (blk: { break :blk n; });
    return v;
}
pub fn main() u8 {
    if (comptime check()) return 1;
    const x = steps(0);
    const y = steps(1);
    if (a.n != 5 or b.n != 17 or o.?.n != 2) return 2;
    return x ^ y;
}
fn check() bool {
    var c: S = .{};
    if (c.n == 0) { c.n = 1; }
    (c).n += 1;
    switch (c.n) { else => {} }
    (c).n += 1;
    return c.n != 3;
}
"#;
    run_zig_both(src, 52);
}

/// The operand whose field gives the function of a call is evaluated once,
/// before the arguments.
#[test]
fn the_operand_of_a_called_field_is_evaluated_once() {
    let src = r#"
const S = struct { n: u8 = 1, call: *const fn (u8) u8 = &g };
fn g(x: u8) u8 {
    return x;
}
fn next(p: *u8) S {
    p.* += 1;
    return .{ .n = p.* };
}
fn made(p: *u8) type {
    p.* += 1;
    return struct {
        const held: *const fn (u8) u8 = &g;
    };
}
fn fields() u8 {
    var n: u8 = 0;
    const a = next(&n).call(n * 10);
    const b = @call(.auto, next(&n).call, .{n * 10});
    return a + b + n;
}
fn declarations() u8 {
    var n: u8 = 0;
    const a = made(&n).held(n);
    return a * 100 + n;
}
pub fn main() u8 {
    if (fields() != 32 or comptime fields() != 32) return 1;
    return if (comptime declarations() == 101) 0 else 2;
}
"#;
    run_zig_both(src, 0);
}

/// AstGen takes the operand of a store, `&`, a pointer capture, and a method
/// call by reference: a comptime one, too, is evaluated once, in the order it
/// is written, and gives the place that its branches, `try`, or `catch` select.
#[test]
fn a_comptime_operand_is_evaluated_to_its_place_once() {
    let src = r#"
const E = error{ Gone, Left };
const Trace = struct {
    s: [8]u8 = @splat(0),
    n: usize = 0,
    fn at(t: *Trace, k: u8, v: usize) usize {
        t.s[t.n] = k;
        t.n += 1;
        return v;
    }
    fn is(t: *const Trace, want: []const u8) bool {
        for (want, 0..) |k, i| if (t.s[i] != k) return false;
        return t.n == want.len;
    }
};
const C = struct {
    n: u8 = 1,
    a: [3]u8 = .{ 1, 2, 3 },
    fn part(c: *C, t: *Trace) *C {
        _ = t.at('p', 0);
        return c;
    }
    fn sum(c: C) u32 {
        return @as(u32, c.n) * 1000 + @as(u32, c.a[0]) * 100 + @as(u32, c.a[1]) * 10 + c.a[2];
    }
};
const U = union(enum) { c: C, b: u8 };
const W = struct { c: C = .{}, o: ?C = .{ .n = 2 }, r: E!C = .{ .n = 3 }, u: U = .{ .c = .{} } };
const known: C = .{ .n = 6 };
fn swap(x: *u8, y: *u8) void {
    const t = x.*;
    x.* = y.*;
    y.* = t;
}
fn stores(t: bool, i: usize) E!u32 {
    var w: W = .{};
    (if (t) (try w.r) else w.c).n = 30;
    (switch (i) { 0 => w.c, else => (w.o orelse return error.Left) }).a[i] = 7;
    (pick: { if (!t) break :pick w.c; break :pick (w.r catch return error.Left); }).a[i] = 5;
    swap(&w.c.n, &(if (t) w.o.? else w.c).n);
    if ((if (t) w.o else w.o)) |*v| v.a[0] = 4;
    if ((if (t) w.r else w.r)) |*v| { v.a[2] = 8; } else |_| {}
    switch ((if (t) w.u else w.u)) { .c => |*v| v.n = 6, .b => {} }
    var sum = w.c.sum() + w.o.?.sum() * 3 + (try w.r).sum() * 7 + w.u.c.sum() * 11;
    while (w.o) |*v| {
        v.n += 1;
        sum += v.n;
        if (v.n > 4) w.o = null;
    }
    w.r = error.Gone;
    (w.r catch w.c).a[1] = 9;
    return sum + w.c.sum();
}
fn leaves() E!u32 {
    var w: W = .{};
    w.r = error.Gone;
    (w.r catch return error.Left).n = 4;
    return 0;
}
fn order() u32 {
    var bad: u32 = 0;
    var t: Trace = .{};
    var l = [2][2]C{ .{ .{}, .{} }, .{ .{}, .{} } };
    l[t.at('a', 1)][t.at('b', 0)].a[t.at('c', 2)] = @intCast(t.at('d', 9));
    if (!t.is("abcd") or l[1][0].a[2] != 9) bad |= 1;
    t = .{};
    l[t.at('a', 0)][t.at('b', 1)].part(&t).n += @intCast(t.at('c', 4));
    if (!t.is("abpc") or l[0][1].n != 5) bad |= 2;
    t = .{};
    swap(&l[t.at('a', 0)][t.at('b', 1)].n, &l[t.at('c', 1)][t.at('d', 0)].a[t.at('e', 2)]);
    if (!t.is("abcde") or l[0][1].n != 9 or l[1][0].a[2] != 5) bad |= 4;
    t = .{};
    const s = l[t.at('a', 1)][t.at('b', 0)..][t.at('c', 0)].a[t.at('d', 1)..];
    s[t.at('e', 1)] = 6;
    if (!t.is("abcde") or l[1][0].a[2] != 6) bad |= 8;
    if (&known != &(if (bad == 0) known else l[0][0])) bad |= 16;
    return bad;
}
var yes = true;
var one: usize = 1;
pub fn main() u8 {
    const c = comptime stores(true, 1) catch 0;
    const r = stores(yes, one) catch 1;
    if (c != r) return 100;
    if (c != 287208) return 103;
    if ((comptime leaves()) != error.Left or leaves() != error.Left) return 101;
    if (comptime order() != 0) return 102;
    return @intCast(order());
}
"#;
    run_zig_both(src, 0);
}

/// The pointer that a `|*x|` capture, `catch`, or `orelse` gives points into
/// the operand and has the attributes of its place: all of an optional's, and
/// of an error union's whether it is constant (`analyzeErrUnionPayloadPtr`). A
/// temporary is constant.
#[test]
fn a_pointer_capture_has_the_attributes_of_its_operand() {
    let src = r#"
const C = struct { n: u8 = 1 };
const E = error{Gone};
var o: ?C = .{};
var none: ?C = null;
var aligned: ?u32 align(16) = 5;
var failing: E!u32 align(16) = 5;
const k: C = .{ .n = 7 };
fn maybe() ?C { return .{ .n = 9 }; }
fn made() E!C { return .{ .n = 9 }; }
fn typed() E!u32 {
    var bad: u32 = 0;
    if (@TypeOf(if (aligned) |*x| x else unreachable) != *align(16) u32) bad |= 1;
    if (@TypeOf(if (failing) |*x| x else |_| unreachable) != *u32) bad |= 2;
    if (@TypeOf(if (maybe()) |*x| x else unreachable) != *const C) bad |= 4;
    if (@TypeOf(while (made()) |*x| { break x; } else |_| unreachable) != *const C) bad |= 8;
    if (@TypeOf(&(o orelse k)) != *const C) bad |= 16;
    if (@TypeOf(&(o orelse C{})) != *const C) bad |= 32;
    if (@TypeOf(&(aligned orelse unreachable)) != *align(16) u32) bad |= 64;
    if (@TypeOf(&(failing catch unreachable)) != *u32) bad |= 128;
    if (@TypeOf(&(try failing)) != *align(16) u32) bad |= 256;
    return bad;
}
fn bound() E!u32 {
    var bad: u32 = 0;
    const held = maybe();
    if (aligned) |*x| if (@TypeOf(x) != *align(16) u32) { bad |= 1; };
    if (failing) |*x| { if (@TypeOf(x) != *u32) bad |= 2; } else |_| {}
    if (maybe()) |*x| if (@TypeOf(x) != *const C) { bad |= 4; };
    while (made()) |*x| { if (@TypeOf(x) != *const C) bad |= 8; break; } else |_| {}
    if (held) |*x| if (@TypeOf(x) != *const C) { bad |= 16; };
    const a = &(o orelse k);
    const b = &(aligned orelse unreachable);
    const c = &(failing catch unreachable);
    const d = &(try failing);
    if (@TypeOf(a) != *const C or @TypeOf(b) != *align(16) u32) bad |= 32;
    if (@TypeOf(c) != *u32 or @TypeOf(d) != *align(16) u32) bad |= 64;
    return bad;
}
fn changes() u32 {
    var l: C = .{};
    _ = &l;
    (none orelse l).n = 4;
    const p = &(none orelse l);
    p.n += 1;
    var w: E!C = .{ .n = 3 };
    var sum: u32 = 0;
    var steps: u8 = 0;
    while (w) |*v| {
        sum += v.n;
        v.n -= 1;
        steps += 1;
        if (steps == 3) w = error.Gone;
    } else |_| {}
    (w catch l).n *= 2;
    return sum * 100 + l.n;
}
pub fn main() u8 {
    if ((typed() catch 1) != 0) return 1;
    if ((bound() catch 1) != 0) return 2;
    return if (changes() == 610) 0 else 3;
}
"#;
    run_zig_both(src, 0);
    for body in [
        "const h = maybe(); if (h) |*p| p.n = 1;",
        "if (maybe()) |*p| p.n = 1;",
        "while (made()) |*p| { p.n = 1; } else |_| {}",
        "(o orelse k).n = 1;",
    ] {
        let src = format!(
            "const C = struct {{ n: u8 = 1 }};\nvar o: ?C = .{{}};\nconst k: C = .{{}};\n\
             fn maybe() ?C {{ return .{{}}; }}\nfn made() error{{Gone}}!C {{ return .{{}}; }}\n\
             pub fn main() void {{ {body} }}\n"
        );
        let errs = compile_errors(&src);
        let is_const = |e: &ZigError| e.message == "cannot assign to constant";
        assert!(
            errs.iter().any(is_const),
            "{body}: {}",
            format_errors(&src, &errs)
        );
    }
}

/// `x.method()` takes the address of the constant or the element that `x`
/// names, as `&x` does, at run time and at comptime.
#[test]
fn a_method_takes_the_address_of_the_constant_it_is_called_on() {
    let src = r#"
const C = struct {
    n: u8 = 1,
    a: [2]u8 = .{ 4, 5 },
    fn ptr(c: *const C) *const C { return c; }
    fn elem(c: *const C) *const u8 { return &c.a[1]; }
};
const known: C = .{};
const list = [2]C{ .{ .n = 3 }, .{ .n = 3 } };
fn same() u8 {
    var bad: u8 = 0;
    if (known.ptr() != &known) bad |= 1;
    if (list[1].ptr() != &list[1]) bad |= 2;
    if (known.elem() != &known.a[1]) bad |= 4;
    const local: C = .{ .n = 9 };
    if (local.ptr() != &local) bad |= 8;
    return bad;
}
pub fn main() u8 {
    const at_comptime = comptime same();
    return at_comptime << 4 | same();
}
"#;
    run_zig_both(src, 0);
}

/// The operand of a `break` takes the result type of the loop it leaves, at
/// comptime, too.
#[test]
fn a_break_operand_has_the_result_type_of_its_loop() {
    let src = r#"
const E = enum { a, b };
const P = struct { x: u8, e: E };
fn f(n: u32) P {
    const x: u8 = while (true) { break @intCast(n); } else 0;
    const p: P = for (0..3) |i| { if (i == 2) break .{ .x = x, .e = .b }; } else .{ .x = 0, .e = .a };
    const e: E = outer: while (true) { while (true) { break :outer .b; } };
    const q: *const [2]u16 = while (true) { break &.{ 1, 2 }; };
    if (e != .b or q[1] != 2) return .{ .x = 99, .e = .a };
    return p;
}
pub fn main() u8 {
    const c = comptime f(3);
    const r = f(3);
    return @intFromBool(c.x != 3 or c.e != .b) | @as(u8, @intFromBool(r.x != 3 or r.e != .b)) << 1;
}
"#;
    run_zig_both(src, 0);
}

/// `validateErrorUnionPayloadType`: the payload of an error union is no error
/// set and no opaque type, and its set is an error set.
#[test]
fn an_error_union_has_a_set_and_a_payload_that_fit() {
    for (decl, message) in [
        ("const T = u8!u8;", "expected error set type, found `u8`"),
        (
            "const T = anyerror!anyerror;",
            "error union with payload of error set type `anyerror` not allowed",
        ),
        (
            "const T = error{A}!error{B};",
            "error union with payload of error set type `error{B}` not allowed",
        ),
        (
            "const T = anyerror!anyopaque;",
            "error union with payload of opaque type `anyopaque` not allowed",
        ),
        (
            "fn T() !anyerror { return error.A; }",
            "error union with payload of error set type `anyerror` not allowed",
        ),
    ] {
        let src = format!("{decl}\npub fn main() void {{ _ = &T; }}\n");
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message == message),
            "{}",
            format_errors(&src, &errs)
        );
    }
    run_zig_both(
        "const T = anyerror!anyerror!u8;\nvar t: T = 3;\npub fn main() !u8 { return try try t; }\n",
        3,
    );
}

/// `resolveUnionLayout`: a union of which no more than one field can be active
/// stores no tag, and its tag is that field's.
#[test]
fn a_union_with_one_possible_field_stores_no_tag() {
    let src = r#"
const std = @import("std");
const E = enum(u8) { a = 5 };
const One = union(E) { a: u32 };
const Wide = union(enum(u64)) { f: f64 };
const Big = union(enum(u200)) { f: u16 };
const Some = union(enum) { a: u32, b: noreturn, c: enum {} };
const Two = union(enum) { a: u32, b: void, c: noreturn };
const Bare = union { a: u16 };
const Unit = union(enum) { a: void };
const Opt = union(enum(u64)) { f0: ?u128 };
fn tagged(u: anytype) []const u8 { return switch (u) { inline else => |_, t| @tagName(t) }; }
var one: One = .{ .a = 7 };
var some: Some = .{ .a = 8 };
var wide: Wide = .{ .f = 1.5 };
var big: Big = .{ .f = 9 };
var bare: Bare = .{ .a = 10 };
var unit: Unit = .a;
var list: [3]One = .{ .{ .a = 1 }, .{ .a = 2 }, .{ .a = 3 } };
pub fn main() u8 {
    if (@sizeOf(One) != 4 or @sizeOf(Wide) != 8 or @sizeOf(Big) != 2 or @sizeOf(Some) != 4) return 1;
    if (@sizeOf(Two) != 8 or @sizeOf(Bare) != 2 or @sizeOf(Unit) != 0 or @sizeOf(Opt) != 32) return 2;
    if (@alignOf(Wide) != 8 or @alignOf(Big) != 2 or @sizeOf([3]One) != 12 or @sizeOf(?One) != 8) return 3;
    if (@backingInt(std.meta.activeTag(one)) != 5 or std.meta.activeTag(some) != .a) return 4;
    if (one != .a or some != .a or wide != .f or big != .f or unit != .a) return 5;
    switch (one) { .a => |*x| x.* += 1 }
    switch (some) { .a => |*x| x.* += 1, .b, .c => {} }
    if (one.a != 8 or some.a != 9 or wide.f != 1.5 or big.f != 9 or bare.a != 10) return 6;
    if (!std.mem.eql(u8, @tagName(one), "a") or !std.mem.eql(u8, @tagName(big), "f") or !std.mem.eql(u8, tagged(wide), "f")) return 7;
    var sum: u32 = 0;
    for (&list) |*x| { x.a *= 2; sum += x.a; }
    if (sum != 12) return 8;
    const o: ?One = one;
    if (o.?.a != 8) return 9;
    var buf: [40]u8 = undefined;
    const text = std.fmt.bufPrint(&buf, "{any} {any}", .{ one, wide }) catch return 10;
    if (text.len == 0) return 11;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// The base of an unwrapped part is taken in place, too, and a `|*x|` capture
/// of a `switch` in an `@TypeOf` operand has the attributes of its operand.
#[test]
fn a_part_of_an_unwrapped_operand_is_taken_in_place() {
    let src = r#"
const E = error{Gone};
const U = union(enum) { x: u8, y: u64 };
const C = struct { o: ?u32 = 4, r: E!u32 = 5, u: U = .{ .y = 6 } };
var v: C align(16) = .{};
var w: C = .{};
var rv: E!C = .{};
var i: usize = 1;
const k: C = .{};
fn run() E!u8 {
    const a = &((try rv).o orelse unreachable);
    const b = &((if (i == 1) v else w).r catch unreachable);
    const c = &((rv catch k).u);
    if (@TypeOf(a) != *u32 or @TypeOf(b) != *u32 or @TypeOf(c) != *const U) return 1;
    a.* += 1;
    b.* += 1;
    if ((rv catch k).o.? != 5 or (v.r catch 0) != 6 or (w.r catch 0) != 5) return 2;
    if (@TypeOf(switch (w.u) { .x => unreachable, .y => |*q| q }) != *u64) return 3;
    if (@TypeOf(switch ((rv catch v).u) { .x => unreachable, .y => |*q| q }) != *u64) return 4;
    if (@TypeOf(switch (k.u) { .x => unreachable, .y => |*q| q }) != *const u64) return 5;
    return 0;
}
pub fn main() u8 { return run() catch 9; }
"#;
    run_zig_both(src, 0);
}

/// An `@TypeOf` operand coerces the operands of an operator to the type of
/// both, as run-time code does.
#[test]
fn operands_in_a_typeof_operand_fit_their_common_type() {
    let program = |expr: &str| {
        format!(
            "var i: i32 = 5;\nvar u: u8 = 5;\ncomptime {{ _ = @TypeOf({expr}); }}\npub fn main() void {{}}\n"
        )
    };
    for (expr, message) in [
        ("i | @as(u64, 4)", "expected type `u64`, found `i32`"),
        ("u + 300", "type `u8` cannot represent integer value `300`"),
        (
            "i +% @as(u32, 0xffff_ffff)",
            "type `i32` cannot represent integer value `4294967295`",
        ),
    ] {
        let src = program(expr);
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message == message),
            "{}",
            format_errors(&src, &errs)
        );
    }
    for expr in [
        "u + 200",
        "u + @as(i32, -1)",
        "i < @as(u64, 4)",
        "u == 300",
        "i | @as(u32, 4)",
        "u << 7",
    ] {
        run_zig_both(&program(expr), 0);
    }
}

/// The safe modes check a C pointer for null where it coerces to `*T`, also when
/// `T` is used through pointers only and nothing else has resolved its layout.
#[test]
fn a_c_pointer_to_a_type_without_a_layout_coerces() {
    let src = r#"
const S = extern struct { n: u32 };
var c: [*c]S = null;
fn address(p: *S) usize {
    return @intFromPtr(p);
}
pub fn main() u8 {
    var n: usize = 0;
    if (c != null) n = address(c);
    return @truncate(n);
}
"#;
    run_zig_both(src, 0);
}

/// A `|*x|` capture and the address of an unwrapped payload point into the
/// constant that holds it, and have the alignment that it states, also when
/// its value is known.
#[test]
fn a_pointer_to_the_payload_of_a_known_constant_is_into_the_constant() {
    let src = r#"
const C = struct { n: u32 = 7, m: u8 = 1 };
const U = union(enum) { c: C, d: u64 };
const some: ?C align(16) = .{};
const ok: anyerror!C align(32) = .{};
const both: U align(8) = .{ .c = .{ .m = 2 } };
const plain: ?C = .{ .n = 8 };
fn same(a: anytype, b: anytype) bool {
    return @intFromPtr(a) == @intFromPtr(b);
}
fn aligned(p: *align(16) const C) u32 {
    return p.n;
}
fn captures() u8 {
    if (some) |*p| {
        if (@TypeOf(p) != *align(16) const C or !same(p, &some.?) or aligned(p) != 7) return 1;
    } else return 2;
    if (ok) |*p| {
        if (@TypeOf(p) != *align(32) const C or aligned(p) != 7) return 3;
    } else |_| return 4;
    if (plain) |*p| {
        if (@TypeOf(p) != *const C or !same(p, &plain.?) or p.n != 8) return 5;
    }
    switch (both) {
        .c => |*p| if (!same(p, &both.c) or p.m != 2) return 6,
        .d => return 7,
    }
    return 0;
}
fn unwrapped() u8 {
    const p = &(some orelse unreachable);
    if (@TypeOf(p) != *align(16) const C or !same(p, &some.?)) return 1;
    const q = &(ok catch unreachable);
    if (@TypeOf(q) != *align(32) const C or aligned(q) != 7) return 2;
    const r = &(plain orelse unreachable).m;
    if (!same(r, &plain.?.m) or r.* != 1) return 3;
    return 0;
}
fn locals() u8 {
    const l: ?C align(8) = .{ .n = 3 };
    if (l) |*p| {
        if (@TypeOf(p) != *align(8) const C or !same(p, &l.?) or p.n != 3) return 1;
    }
    const k: ?C = .{ .n = 4 };
    if (k) |*p| if (!same(p, &k.?)) return 2;
    return 0;
}
pub fn main() u8 {
    return captures() * 16 + unwrapped() * 4 + locals();
}
"#;
    run_zig_both(src, 0);
}

/// `@TypeOf` of the address of a part of a temporary has the alignment of the
/// part, as the address of the same part of a variable.
#[test]
fn a_part_of_a_temporary_is_typed_with_its_alignment() {
    let src = r#"
const S = extern struct { a: u8 = 1, b: u32 align(1) = 2 };
const H = struct { x: S = .{} };
fn make() H {
    return .{};
}
var h: H = .{};
pub fn main() u8 {
    if (@TypeOf(&make().x.b) != *align(1) const u32) return 1;
    if (@TypeOf(&h.x.b) != *align(1) u32) return 2;
    const p = &make().x.b;
    return if (p.* == 2) 0 else 3;
}
"#;
    run_zig_both(src, 0);
}

/// `@memcpy` and `@memset` at comptime store to memory that comptime has.
#[test]
fn a_comptime_copy_to_a_variable_of_the_run_time_is_an_error() {
    for stmt in ["@memcpy(&g, \"abc\");", "@memset(&g, 5);"] {
        let src =
            format!("var g: [3]u8 = .{{ 1, 2, 3 }}; comptime {{ {stmt} }} pub fn main() void {{}}");
        assert_eq!(
            compile_errors(&src)[0].message,
            "unable to evaluate comptime expression",
            "{stmt}"
        );
    }
}

/// Bytes of a comptime array can be undefined, one or several, and its
/// sentinel can be stored again.
#[test]
fn bytes_of_a_comptime_array_are_stored_one_by_one() {
    let src = r#"
fn sum(comptime s: []const u8) u32 {
    var r: u32 = 0;
    for (s) |c| r += c;
    return r;
}
pub fn main() u8 {
    const ok = comptime blk: {
        var b: [4]u8 = "abcd".*;
        b[1] = undefined;
        b[1] = 'x';
        var c: [2]u8 = undefined;
        c[0] = 'y';
        b[2..4].* = c;
        b[3] = 'z';
        if (!@import("std").mem.eql(u8, &b, "axyz")) @compileError(&b);
        b[0..2].* = undefined;
        const n: [2]u8 = .{ 'n', undefined };
        b[0..2].* = n;
        b[1] = 'o';
        var z: [3:0]u8 = undefined;
        z[0..3].* = "end".*;
        z[z.len] = 0;
        break :blk sum(&b) == 'n' + 'o' + 'y' + 'z' and sum(&z) == 'e' + 'n' + 'd';
    };
    comptime var l: [4]u8 = "abcd".*;
    comptime var p: [2]u8 = undefined;
    p[1] = 'q';
    l[0..2].* = p;
    l[0] = 'r';
    comptime var e: [2:7]u8 = .{ 1, 2 };
    e[2] = 7;
    e[1] = e[2];
    return if (ok and e[1] == 7 and l[0] == 'r' and l[1] == 'q' and l[2] == 'c') 0 else 1;
}
"#;
    run_zig_both(src, 0);
}

/// Whether a function with a comptime variable `x` compiles with `stmts`, or
/// its first error with the first note.
fn stored_in_run_time_code(stmts: &str) -> Result<(), (String, String)> {
    let src = format!(
        r#"
var rt = true;
fn g(x: u32) u32 {{
    return x + @intFromBool(rt);
}}
fn opt(b: bool) ?u32 {{
    return if (b) 1 else null;
}}
fn err(b: bool) error{{Bad}}!u32 {{
    return if (b) 1 else error.Bad;
}}
fn f(b: bool) !u32 {{
    comptime var x: u32 = 1;
    x += 1;
    _ = try err(b);
    {stmts}
    return x;
}}
pub fn main() !void {{
    _ = try f(rt);
}}
"#
    );
    let errs = match compile_source(&src) {
        Ok(_) => return Ok(()),
        Err(errs) => errs,
    };
    let note = errs[0].notes.first().map(|n| n.message.clone());
    Err((errs[0].message.clone(), note.unwrap_or_default()))
}

/// A store to a comptime variable is made where the code is analyzed. So it
/// may not depend on a condition or a loop of the run time that is not
/// around the declaration, too.
#[test]
fn a_store_to_a_comptime_variable_does_not_depend_on_the_run_time() {
    const CONDITION: (&str, &str) = (
        "store to comptime variable depends on runtime condition",
        "runtime condition here",
    );
    const LOOP: (&str, &str) = (
        "cannot store to comptime variable in non-inline loop",
        "non-inline loop here",
    );
    const JUMP: (&str, &str) = (
        "comptime control flow inside runtime block",
        "runtime control flow here",
    );
    for ((message, note), all) in [
        (
            CONDITION,
            &[
                "if (b) x = 2;",
                "if (b) {} else x = 2;",
                "if (err(b)) |_| {} else |_| x = 2;",
                "while (b) x = 2;",
                "while (b) : (x = 2) {}",
                "while (b) {} else x = 2;",
                "for (0..2) |_| x = 2;",
                "for (0..2) |_| {} else x = 2;",
                "switch (g(1)) { 1 => x = 2, else => {} }",
                "_ = opt(b) orelse blk: { x = 2; break :blk 3; };",
                "_ = err(b) catch blk: { x = 2; break :blk 3; };",
                "if (b and blk: { x = 2; break :blk true; }) return 3;",
                "if (b or blk: { x = 2; break :blk true; }) return 3;",
                "blk: { if (b) break :blk; x = 2; }",
                "if (b) comptime { x = 2; };",
                "if (b) { const p = &x; p.* = 2; }",
                "defer x = 2; if (b) return 3;",
                "errdefer x = 3; if (b) return err(b);",
                "errdefer {} defer x = 3; if (b) return err(b);",
                "inline for (0..3) |i| { while (b) { x += i; } }",
                "comptime var a = [2]u32{ 1, 2 }; if (b) @memset(&a, 5); _ = &a;",
                "comptime var a = [2]u32{ 1, 2 }; if (b) @memcpy(&a, &[2]u32{ 3, 4 }); _ = &a;",
                "if (b) @atomicStore(u32, &x, 5, .seq_cst);",
                "l: switch (g(1)) { 1 => { x = 3; continue :l 2; }, else => {} }",
            ][..],
        ),
        (LOOP, &["while (true) { x = 2; if (b) break; }"][..]),
        (
            JUMP,
            &[
                "inline for (0..3) |i| { if (b) continue; x += i; }",
                "inline while (x < 5) : (x += 1) { if (b) continue; }",
            ][..],
        ),
    ] {
        for stmts in all {
            let found = stored_in_run_time_code(stmts);
            let want = (String::from(message), String::from(note));
            assert_eq!(found, Err(want), "{stmts}");
        }
    }
    for stmts in [
        "_ = try err(b); x = 3;",
        "defer x = 3; _ = try err(b);",
        "errdefer x = 3; _ = try err(b);",
        "if (b) return 1; x = 3;",
    ] {
        assert_eq!(stored_in_run_time_code(stmts), Ok(()), "{stmts}");
    }
}

/// A comptime variable takes known values only.
#[test]
fn a_run_time_value_is_not_stored_to_a_comptime_variable() {
    for stmts in [
        "if (opt(b)) |v| x = 2 + 0 * v;",
        "x = g(2);",
        "x += g(2);",
        "x = if (b) 3 else 4;",
        "const p = &x; p.* = g(2);",
        "x, const c = .{ g(2), 3 }; _ = c;",
        "var r: u32 = 1; r += 1; x = r;",
        "x = blk: { if (b) break :blk 3; break :blk 4; };",
        "x = opt(b) orelse 3;",
    ] {
        let found = stored_in_run_time_code(stmts).map_err(|(message, _)| message);
        let want = String::from("cannot store runtime value in compile time variable");
        assert_eq!(found, Err(want), "{stmts}");
    }
    let found = stored_in_run_time_code("if (b) { x, const c = .{ 2, 3 }; _ = c; }");
    let (message, _) = found.expect_err("a store under a condition");
    assert_eq!(
        message,
        "store to comptime variable depends on runtime condition"
    );
}

/// A function stores to its comptime variables under the conditions that they
/// are declared under: by assignments, destructurings, and pointers, and
/// also a value that is known besides effects at run time.
#[test]
fn a_function_stores_to_its_comptime_variables() {
    let src = r#"
var seed: u32 = 7;
fn flip() bool {
    seed = seed *% 69069 +% 1;
    return seed >> 16 & 1 == 1;
}
inline fn bump(p: *u32) void {
    p.* += 5;
}
/// Stores under the same conditions as the declaration.
fn nested(b: bool) u32 {
    comptime var x: u32 = 1;
    x += 1;
    var r: u32 = 0;
    if (b) {
        comptime var y: u32 = x;
        y += 10;
        r += y;
        while (flip()) {
            comptime var z = y;
            z *= 2;
            r += z;
        }
    } else {
        comptime var y = x * 3;
        y += 1;
        r += y;
    }
    x += 1;
    return r * 100 + x;
}
/// A `break` out of an `inline` loop at run time does not end what the loop
/// does at comptime, and what follows a labeled block does not depend on it.
fn jumps(b: bool) u32 {
    comptime var x: u32 = 0;
    var r: u32 = 0;
    inline for (0..4) |i| {
        if (b and flip()) break;
        x += i;
        r += x;
    }
    x += 1;
    blk: {
        {
            if (b) break :blk;
            x += 1;
        }
        r += 1000;
    }
    x += 1;
    return r + x * 10000;
}
fn known(b: bool) u32 {
    comptime var x: u32 = 3;
    if (x % 2 == 1) x += 1 else x += 2;
    switch (x) {
        4 => x *= 2,
        else => unreachable,
    }
    const p = &x;
    p.* += 1;
    bump(&x);
    comptime {
        if (x == 14) x = 20;
    }
    return x + @intFromBool(b);
}
fn swaps(b: bool) u32 {
    comptime var x: u32 = 1;
    comptime var y: u32 = 2;
    x, y = .{ y, x };
    var r: u32 = 0;
    x, r = .{ x + 5, @intFromBool(b) };
    const k, y = .{ x, y + 40 };
    comptime var a = [2]u32{ 3, 4 };
    a[0], a[1] = .{ a[1], a[0] };
    return x * 1000 + y * 10 + r + k + a[0] + a[1];
}
fn effects(b: bool) u32 {
    var r: u32 = 0;
    comptime var x: u32 = 1;
    x = blk: {
        r += @intFromBool(b);
        break :blk 7;
    };
    x += blk: {
        r += 2;
        break :blk x;
    };
    return x * 10 + r;
}
/// The elements of known values, and of the one taken branch.
fn elements(b: bool) u32 {
    const t: struct { u32, u8 } = .{ 6, 7 };
    comptime var x: u32 = 0;
    comptime var y: u8 = 0;
    x, y = t;
    var r = x * 10 + y;
    x, y = [2]u8{ 8, 9 };
    r = r * 100 + x * 10 + y;
    x, _ = if (x == 8) .{ y, b } else .{ 1, 2 };
    return r * 10 + x;
}
pub fn main() u8 {
    if (nested(true) % 100 != 3 or nested(false) != 703) return 1;
    if (jumps(false) != 91010) return 2;
    if (jumps(true) / 10000 != 9) return 3;
    if (known(true) != 21 or known(false) != 20) return 4;
    if (swaps(true) != 7420 + 1 + 7 + 8) return 5;
    if (effects(true) != 143 or effects(false) != 142) return 6;
    if (elements(true) != 67899) return 7;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// The arguments of `@call` are the fields of a tuple, which have no result
/// type. Its callee is an expression, too, so it names no method and no decl
/// literal, and `.always_inline` takes a function that is known.
#[test]
fn the_operands_of_a_builtin_call_are_expressions_of_their_own() {
    let head = r#"
const S = struct {
    n: u8 = 1,
    call: *const fn (u8) u8 = &g,
    fn add(s: S, x: u8) u8 {
        return s.n + x;
    }
    fn make(x: u8) S {
        return .{ .n = x };
    }
};
fn g(x: u8) u8 {
    return x;
}
extern fn puts(s: [*:0]const u8) c_int;
const one: S = .{};
var moved: S = .{};
var w: u32 = 3;
"#;
    for (call, want) in [
        (
            "@call(.auto, g, .{@truncate(w)})",
            "@truncate must have a known result type",
        ),
        (
            "@call(.auto, S.add, .{ .{}, 1 })",
            "expected type `root.S`, found `@TypeOf(.{})`",
        ),
        (
            "@call(.auto, one.add, .{1})",
            "no field named `add` in struct `root.S`",
        ),
        ("@call(.auto, g, one)", "expected a tuple, found `root.S`"),
        (
            "@as(S, @call(.auto, .make, .{1}))",
            "type `@EnumLiteral()` not a function",
        ),
    ] {
        for stmt in [format!("_ = {call};"), format!("_ = comptime {call};")] {
            let errs = compile_errors(&format!("{head}pub fn main() void {{ {stmt} }}"));
            assert_eq!(errs[0].message, want, "{stmt}");
        }
    }
    for (call, want) in [
        (
            "@call(.always_inline, moved.call, .{1})",
            "modifier 'always_inline' requires a comptime-known function",
        ),
        (
            "@call(.always_inline, puts, .{\"a\"})",
            "inline call of extern function",
        ),
    ] {
        let errs = compile_errors(&format!("{head}pub fn main() void {{ _ = {call}; }}"));
        assert_eq!(errs[0].message, want, "{call}");
    }
    let src = format!(
        r#"{head}
pub fn main() u8 {{
    const a = @call(.auto, S.add, .{{ one, 4 }});
    const b = @call(.never_inline, S.add, .{{ S{{ .n = 2 }}, @as(u8, @truncate(w)) }});
    const c = comptime @call(.auto, S.add, .{{ @as(S, .{{ .n = 5 }}), 6 }});
    const d = @call(.auto, moved.call, .{{7}});
    const e = @call(.always_inline, one.call, .{{@as(u8, @truncate(w))}});
    const f = @call(.always_inline, &g, .{{moved.n}});
    return if (a == 5 and b == 5 and c == 11 and d == 7 and e == 3 and f == 1) 0 else 1;
}}
"#
    );
    run_zig_both(&src, 0);
}

/// `@memcpy` and `@memmove` take a destination that can be stored to, a length
/// from one of their operands, elements of one type, and equal lengths.
/// Known operands of `@memcpy` may not overlap.
#[test]
fn the_operands_of_a_copy_are_checked() {
    for (stmts, want) in [
        (
            "const c: [2]u8 = \"ab\".*; @memcpy(&c, \"cd\");",
            "cannot copy to constant pointer",
        ),
        (
            "var w: [2]u16 = undefined; @memcpy(&w, \"ab\");",
            "pointer element type `u8` cannot coerce into element type `u16`",
        ),
        (
            "var d: [4]u8 = undefined; @memmove(&d, \"abc\");",
            "non-matching copy lengths",
        ),
        (
            "var d: [4]u8 = undefined; const p: [*]u8 = &d; @memcpy(p, p + 2);",
            "unknown copy length",
        ),
        (
            "var x: u8 = 0; @memcpy(&x, \"a\");",
            "type `*u8` is not an indexable pointer",
        ),
    ] {
        for src in [
            format!("pub fn main() void {{ {stmts} }}"),
            format!("comptime {{ {stmts} }} pub fn main() void {{}}"),
        ] {
            assert_eq!(compile_errors(&src)[0].message, want, "{src}");
        }
    }
    for src in [
        "comptime { var d: [6]u8 = undefined; @memcpy(d[1..4], d[0..3]); } pub fn main() void {}",
        "var g: [6]u8 = undefined; pub fn main() void { @memcpy(g[1..4], g[0..3]); }",
    ] {
        let errs = compile_errors(src);
        assert_eq!(errs[0].message, "'@memcpy' arguments alias", "{src}");
    }
    let src = r#"
const T = struct { t: type, n: u8 };
fn types() [4]type {
    var a: [4]type = .{ u8, u16, u32, u64 };
    const b: [3]type = .{ u32, u64, u32 };
    @memcpy(a[0..3], b[0..3]);
    return a;
}
fn moved() [5]u8 {
    var a: [5]u8 = "abcde".*;
    @memmove(a[1..4], a[0..3]);
    @memcpy(a[0..0], "");
    return a;
}
const K = @TypeOf(blk: {
    var b: [4]u8 = undefined;
    @memcpy(b[0..2], "ab");
    break :blk b;
});
var g: [6]u8 = "abcdef".*;
pub fn main() u8 {
    const t = comptime types();
    if (t[0] != u32 or t[1] != u64 or t[2] != u32) return 1;
    const m = comptime moved();
    if (m[0] != 'a' or m[1] != 'a' or m[2] != 'b' or m[3] != 'c' or m[4] != 'e') return 2;
    if (K != [4]u8) return 3;
    @memcpy(g[0..3], g[3..6]);
    @memmove(g[1..4], g[0..3]);
    if (g[0] != 'd' or g[1] != 'd' or g[3] != 'f') return 4;
    var n: usize = 2;
    _ = &n;
    @memcpy(g[0..n], "xy");
    @memcpy(g[2..][0..n], g[4..][0..n]);
    const c: [*c]u8 = &g;
    @memcpy(c, "z");
    return if (g[0] == 'z' and g[1] == 'y' and g[2] == 'e') 0 else 5;
}
"#;
    run_zig_both(src, 0);
}

/// The address of a variable or of a part of it is comptime-known, so a test
/// of an optional or an error union that holds one selects its branch. That
/// of a `threadlocal` variable is not.
#[test]
fn the_address_of_a_variable_is_comptime_known() {
    let src = r#"
const T = struct {
    n: u32 = 4,
    a: [3]u16 = .{ 1, 2, 3 },
    in: struct { x: u8 = 7, y: u64 = 8 } = .{},
    fn get(t: *T) u32 {
        return t.n;
    }
};
var one: T = .{};
var list = [_]T{ .{}, .{ .n = 5 }, .{ .n = 6 } };
threadlocal var own: u32 = 9;
const found: ?*T = &one;
const part: ?*u64 = &one.in.y;
const elem: anyerror!*u16 = &list[1].a[2];
fn optional(x: u32) u32 {
    if (found) |t| return t.get() + x;
    @compileError("not reached");
}
fn not_null(x: u32) u32 {
    if (found != null) return x;
    @compileError("not reached");
}
fn direct(x: u32) u32 {
    if (@as(?*T, &list[2])) |t| return t.n + x;
    @compileError("not reached");
}
fn error_union(x: u32) u32 {
    if (elem) |p| return p.* + x else |_| @compileError("not reached");
}
fn unwrapped(x: u32) u64 {
    const p = part orelse @compileError("not reached");
    p.* += x;
    const q = elem catch @compileError("not reached");
    q.* += 1;
    return p.* + one.in.y + list[1].a[2];
}
fn local(x: u32) u32 {
    const p = &one.a[1];
    const o: ?*u16 = p;
    if (o) |r| r.* = @intCast(x) else @compileError("not reached");
    return one.a[1];
}
fn same() u32 {
    comptime {
        if (&one != found.? or &list[0] == &list[1] or &one.in.y != part.?) @compileError("wrong");
    }
    const p = &one;
    return if (comptime p == found.?) 1 else @compileError("not reached");
}
fn by_param(comptime p: *u32) u32 {
    p.* += 1;
    return p.*;
}
fn slice(x: usize) u16 {
    const s: []u16 = &list[1].a;
    const t = s[1..];
    t[0] = 40;
    if (t.len != 2) @compileError("not reached");
    return t[x] + list[1].a[1];
}
fn thread() u32 {
    const p: ?*u32 = &own;
    if (p) |q| return q.*;
    return 0;
}
pub fn main() u8 {
    var x: u32 = 1;
    _ = &x;
    if (optional(x) != 5 or not_null(x) != 1 or direct(x) != 7) return 1;
    if (error_union(x) != 4 or unwrapped(x) != 9 + 9 + 4) return 2;
    if (local(30) != 30 or same() != 1) return 3;
    if (by_param(&list[2].n) != 7 or list[2].n != 7) return 4;
    if (slice(x) != 4 + 40 or thread() != 9) return 5;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// `dest op= rhs` reads `dest` before `rhs` is evaluated, at run time and at
/// comptime, as AstGen's `assignOp` does.
#[test]
fn a_compound_assignment_reads_its_destination_first() {
    let src = r#"
const S = struct { a: u32 = 1, b: u32 = 2, l: [2]u32 = .{ 3, 4 } };
fn set(p: *u32, v: u32) u32 {
    p.* = v;
    return 2;
}
fn direct() u32 {
    var r: u32 = 1;
    r += b: {
        r = r * 3 + 5;
        break :b 2;
    };
    r *= set(&r, 50);
    r -|= set(&r, 0);
    r <<= @intCast(set(&r, 9));
    return r;
}
fn parts() u32 {
    var s: S = .{};
    const p = &s;
    p.a += set(&p.a, 10);
    s.l[1] ^= set(&s.l[1], 0);
    const q = &s.l;
    q[0] |= set(&q[0], 64);
    var o: ?u32 = 5;
    o.? += set(&o.?, 80);
    return s.a * 1000 + s.l[0] * 100 + s.l[1] + o.?;
}
fn known() u32 {
    comptime var x: S = .{};
    comptime var y: u32 = 1;
    y += comptime set(&y, 30);
    const p = &x;
    p.*.a += comptime set(&p.a, 20);
    const q = &x.l;
    q[1] += comptime set(&q[1], 70);
    const z = &y;
    z.* += comptime set(z, 40);
    p.* = .{ .a = p.b, .b = p.a, .l = .{ p.l[1], p.l[0] } };
    return comptime x.a * 100000 + x.b * 10000 + x.l[0] * 1000 + x.l[1] * 100 + y;
}
pub fn main() u8 {
    if (direct() != 16 or comptime direct() != 16) return 1;
    if (parts() != 3313 or comptime parts() != 3313) return 2;
    if (known() != 226605) return 3;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// Zig's `zirArithmetic` and `zirBitwise` coerce the operands to the type of
/// both before they compute, also when both are known.
#[test]
fn known_operands_fit_their_common_type() {
    let consts = "const b: u2 = 3;\nconst s: i8 = 5;\nconst f: f16 = 1;\n";
    for (expr, message) in [
        ("b & 4", "type `u2` cannot represent integer value `4`"),
        ("4 | b", "type `u2` cannot represent integer value `4`"),
        ("b + 4", "type `u2` cannot represent integer value `4`"),
        ("b +% 4", "type `u2` cannot represent integer value `4`"),
        ("b * 300", "type `u2` cannot represent integer value `300`"),
        ("-1 ^ b", "type `u2` cannot represent integer value `-1`"),
        ("s & 200", "type `i8` cannot represent integer value `200`"),
        (
            "@divTrunc(b, 4)",
            "type `u2` cannot represent integer value `4`",
        ),
        (
            "f + 65537",
            "type `f16` cannot represent integer value `65537`",
        ),
    ] {
        for src in [
            format!("{consts}comptime {{ _ = {expr}; }}\npub fn main() void {{}}\n"),
            format!("{consts}pub fn main() void {{ _ = {expr}; }}\n"),
        ] {
            let errs = compile_errors(&src);
            assert!(
                errs.iter().any(|e| e.message == message),
                "{src}{}",
                format_errors(&src, &errs)
            );
        }
    }
    let src = r#"
const b: u2 = 3;
const s: i8 = 5;
const w: u16 = 300;
fn check() u8 {
    if (@TypeOf(b | 1) != u2 or b + 0 != 3 or b == 4 or b > 4 or 4 < b) return 1;
    if (s + w != 305 or @as(u8, 200) + b != 203) return 2;
    if (@as(f32, 1.5) + 2 != 3.5 or 1 + 0.5 != 1.5) return 3;
    return 0;
}
pub fn main() u8 {
    return check() + comptime check();
}
"#;
    run_zig_both(src, 0);
}

/// Zig's `analyzeArithmetic`, `zirBitwise`, `zirCmpEq`, and `analyzeCmp`: the
/// operands that binary operators take, in code and in an `@TypeOf` operand.
#[test]
fn binary_operators_check_their_operands() {
    let program = |body: &str| {
        format!(
            "const E = enum {{ a, b }};\nconst U = union(E) {{ a: u8, b: u8 }};\n\
             var b: bool = true;\nvar f: f32 = 1;\nvar e: E = .a;\nvar o: ?u8 = 1;\n\
             var t: U = .{{ .a = 1 }};\nvar p: *const u8 = &0;\nvar m: [*]const u8 = \"ab\";\n\
             var c: [*c]const u8 = null;\nvar x: anyerror!u8 = 1;\n{body}\n"
        )
    };
    let forms = |expr: &str| {
        [
            program(&format!("pub fn main() void {{ _ = {expr}; }}")),
            program(&format!(
                "comptime {{ _ = @TypeOf({expr}); }}\npub fn main() void {{}}"
            )),
        ]
    };
    for (expr, message) in [
        (
            "b + b",
            "invalid operands to binary expression: `bool` and `bool`",
        ),
        (
            "f +% f",
            "invalid operands to binary expression: `f32` and `f32`",
        ),
        (
            "f & f",
            "invalid operands to binary bitwise expression: `f32` and `f32`",
        ),
        ("b < b", "operator < not allowed for type `bool`"),
        ("m >= m", "operator >= not allowed for type `[*]const u8`"),
        ("o < 1", "operator < not allowed for type `?u8`"),
        ("x == x", "operator == not allowed for type `anyerror!u8`"),
        (
            "p + 1",
            "incompatible types: `*const u8` and `comptime_int`",
        ),
        ("p +% p", "invalid pointer-pointer arithmetic operator"),
        ("m * 2", "invalid pointer-integer arithmetic operator"),
        (
            "p == m",
            "incompatible types: `*const u8` and `[*]const u8`",
        ),
        ("null == 1", "comparison of `comptime_int` with null"),
        (
            "56 == .b",
            "incompatible types: `comptime_int` and `@EnumLiteral()`",
        ),
    ] {
        for src in forms(expr) {
            let errs = compile_errors(&src);
            assert!(
                errs.iter().any(|e| e.message == message),
                "{expr}: {}",
                format_errors(&src, &errs)
            );
        }
    }
    for expr in [
        "b == !b",
        "b & true",
        "e == .b",
        "t == .a",
        ".a != t",
        "t == e",
        "o == 1",
        "o != null",
        "null == c",
        "null == null",
        "m + 1",
        "c - 1",
        "p == p",
        "c < c",
        "f < 2",
        "x == error.No",
        "error.No == x",
        "u8 == u16",
        ".a == .b",
        "{} == {}",
        "&main == &main",
    ] {
        for src in forms(expr) {
            if let Err(errs) = compile_source(&src) {
                panic!("{expr}: {}", format_errors(&src, &errs));
            }
        }
    }
}

/// Zig's `fieldVal`: a field of a tagged union type names its tag, also when it
/// has no payload, and the tag coerces to the union.
#[test]
fn a_field_of_a_union_type_is_its_tag() {
    let src = r#"
const S = union(enum) { one, two: u32, three: void };
const E = enum(u8) { a = 3, b };
const T = union(E) { a: void, b: u8 };
var s: S = S.one;
fn make() S {
    return S.three;
}
pub fn main() u8 {
    const Tag = @typeInfo(S).@"union".tag_type.?;
    if (@TypeOf(S.one) != Tag or @TypeOf(S.three) != Tag or @TypeOf(S.two) != Tag) return 1;
    if (@TypeOf(T.a) != E or @backingInt(T.a) != 3) return 2;
    if (s != S.one or make() != S.three or S.one != S.one) return 3;
    s = S.three;
    if (s != .three or make() == S.two) return 4;
    const t: T = T.a;
    const list = [_]S{ S.one, .{ .two = 7 }, S.three };
    if (t != E.a or list[0] != S.one or list[1].two != 7) return 5;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// A part without a size, such as a `void` field or an empty array, takes no
/// storage, but its value is evaluated in its turn.
#[test]
fn the_value_of_a_part_without_a_size_is_evaluated() {
    let src = r#"
const Only = enum { only };
const S = struct { v: void = {}, a: u8 = 0, z: [0]u8 = .{}, e: Only = .only, n: struct {} = .{} };
const None = struct { v: void, z: [0]u8 };
const U = union(enum) { v: void, z: [0]u8, a: u8 };
const T = struct { n: u32 = 0 };
fn effect(t: *T, comptime by: u32) void {
    t.n = t.n * 10 + by;
}
fn none(t: *T, comptime by: u32) [0]u8 {
    effect(t, by);
    return .{};
}
fn only(t: *T, comptime by: u32) Only {
    effect(t, by);
    return .only;
}
fn structs() u32 {
    var t: T = .{};
    var s = S{ .v = effect(&t, 1), .a = 1, .z = none(&t, 2), .e = only(&t, 3) };
    s = .{ .v = effect(&t, 4), .e = only(&t, 5) };
    const all: None = .{ .v = effect(&t, 6), .z = none(&t, 7) };
    _ = .{ &s, all };
    return t.n;
}
fn unions() u32 {
    var t: T = .{};
    var u = U{ .v = effect(&t, 1) };
    u = .{ .z = none(&t, 2) };
    u = @unionInit(U, "v", effect(&t, 3));
    return if (u == .v) t.n else 0;
}
fn lists() u32 {
    var t: T = .{};
    var a = [_]void{ effect(&t, 1), effect(&t, 2) };
    a = .{ effect(&t, 3), effect(&t, 4) };
    const x = .{ effect(&t, 5), @as(u32, 6), none(&t, 7) };
    const o: ?void = effect(&t, 8);
    _ = .{ &a, o };
    return t.n + x[1];
}
pub fn main() u8 {
    if (structs() != 1234567 or comptime structs() != 1234567) return 1;
    if (unions() != 123 or comptime unions() != 123) return 2;
    if (lists() != 1234584 or comptime lists() != 1234584) return 3;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// The language reference, "Result Locations": `x = .{ .a = p, .b = q }` is
/// `x.a = p; x.b = q;`, at run time and at comptime.
#[test]
fn an_initializer_is_stored_part_by_part() {
    let src = r#"
const std = @import("std");
const P = struct { a: u8 = 1, b: u8 = 2 };
const S = struct {
    a: u8 = 1,
    b: u8 = 2,
    p: P = .{ .a = 3, .b = 4 },
    l: [3]u8 = .{ 5, 6, 7 },
    t: struct { u8, u8 } = .{ 8, 9 },
    o: ?P = .{ .a = 10, .b = 11 },
    e: anyerror!P = .{ .a = 12, .b = 13 },
    v: @Vector(2, u8) = .{ 14, 15 },
};
const Form = enum { fields, field, elements, tuple, nested, defaults, pointer, range, effect, vector };
fn stored(form: Form) S {
    var s: S = .{};
    const p = &s.p;
    switch (form) {
        .fields => s = .{ .a = s.b, .b = s.a, .p = s.p },
        .field => s.p = .{ .a = s.p.b, .b = s.p.a },
        .elements => s.l = .{ s.l[1], s.l[2], s.l[0] },
        .tuple => s.t = .{ s.t[1], s.t[0] },
        .nested => s = .{ .a = 20, .p = .{ .a = s.a, .b = s.b }, .b = s.a },
        .defaults => s = .{ .b = s.a + s.b, .p = .{ .b = s.b } },
        .pointer => p.* = .{ .a = p.b, .b = p.a },
        .range => s.l[1..3].* = .{ s.l[2], s.l[1] },
        .effect => s = .{ .a = s.a + 1, .b = blk: {
            s.a += 5;
            break :blk s.a;
        } },
        .vector => s.v = .{ s.v[1], s.v[0] },
    }
    return s;
}
fn check(comptime form: Form, comptime want: anytype) !void {
    const known = comptime stored(form);
    for ([_]S{ stored(form), known }) |s| {
        inline for (@typeInfo(@TypeOf(want)).@"struct".field_names) |name| {
            if (!std.meta.eql(@field(s, name), @field(want, name))) return error.Wrong;
        }
    }
}
fn all() !void {
    try check(.fields, .{ .a = @as(u8, 2), .b = @as(u8, 2), .p = P{ .a = 3, .b = 4 } });
    try check(.field, .{ .p = P{ .a = 4, .b = 4 } });
    try check(.elements, .{ .l = [3]u8{ 6, 7, 6 } });
    try check(.tuple, .{ .t = @FieldType(S, "t"){ 9, 9 } });
    try check(.nested, .{ .a = @as(u8, 20), .b = @as(u8, 20), .p = P{ .a = 20, .b = 2 } });
    try check(.defaults, .{ .a = @as(u8, 1), .b = @as(u8, 3), .p = P{ .a = 1, .b = 3 } });
    try check(.pointer, .{ .p = P{ .a = 4, .b = 4 } });
    try check(.range, .{ .l = [3]u8{ 5, 7, 7 } });
    try check(.effect, .{ .a = @as(u8, 7), .b = @as(u8, 7) });
    try check(.vector, .{ .v = @Vector(2, u8){ 15, 15 } });
}
pub fn main() u8 {
    all() catch return 1;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// The parts of variables, of what pointers point to, of packed, extern, and
/// union types, and of optionals and error unions are stored in the same way.
#[test]
fn every_kind_of_destination_takes_its_parts() {
    let src = r#"
const std = @import("std");
const P = struct { a: u8 = 1, b: u8 = 2 };
const Packed = packed struct { a: u4 = 1, b: u4 = 2, c: u8 = 3 };
const Bits = packed struct { p: Packed = .{}, q: u16 = 7 };
const E = extern struct { a: u8 = 1, b: u32 = 2, l: [2]u8 = .{ 3, 4 } };
const Eu = extern union { p: extern struct { a: u8, b: u8 }, n: u16 };
const Deep = struct { o: ?anyerror!?P = null, z: [2:9]u8 = .{ 1, 2 }, zz: [2][2]P = .{ .{ .{}, .{ .a = 3 } }, .{ .{ .a = 4 }, .{ .a = 5 } } } };
const Un = union(enum) { p: P, l: [3]u8, o: ?P, v };
var g: P = .{};
var gd: Deep = .{};
threadlocal var tl: P = .{};
var yes = true;
fn global() P {
    g = .{};
    g = .{ .a = g.b, .b = g.a };
    return g;
}
fn global_typed() P {
    g = .{};
    g = P{ .a = g.b, .b = g.a };
    return g;
}
fn thread() P {
    tl = .{};
    tl = .{ .a = tl.b, .b = tl.a };
    return tl;
}
fn through() P {
    var p: P = .{};
    var q = &p;
    _ = &q;
    q.* = .{ .a = q.b, .b = p.a };
    q.* = P{ .a = p.b + 3, .b = q.a };
    return p;
}
fn moved() [2]P {
    var a = [2]P{ .{}, .{ .a = 5, .b = 6 } };
    var q = &a[0];
    q.* = .{ .a = blk: {
        q = &a[1];
        break :blk 9;
    }, .b = q.a };
    return a;
}
fn index() [3]P {
    var a = [3]P{ .{}, .{ .a = 5 }, .{ .a = 6 } };
    var i: usize = 0;
    a[i] = .{ .a = blk: {
        i += 1;
        break :blk 7;
    }, .b = a[i].a };
    return a;
}
fn bits(t: bool) Bits {
    var b: Bits = .{};
    b.p = .{ .a = b.p.b, .b = b.p.a, .c = if (t) b.p.a else 0 };
    b = .{ .q = b.p.c, .p = .{ .c = @truncate(b.q) } };
    return b;
}
fn bits_typed() Bits {
    var b: Bits = .{};
    b.p = Packed{ .a = b.p.b, .b = b.p.a, .c = b.p.a };
    return b;
}
fn external() E {
    var e: E = .{};
    e = .{ .b = e.a, .a = @truncate(e.b), .l = .{ e.l[1], e.l[0] } };
    return e;
}
fn external_union() Eu {
    var u: Eu = .{ .n = 0x0201 };
    u = .{ .p = .{ .a = u.p.b, .b = u.p.a } };
    return u;
}
fn deep() Deep {
    var d: Deep = .{};
    d.o = .{ .a = 5, .b = 6 };
    d.z = .{ d.z[1], d.z[0] };
    d.zz = .{ .{ d.zz[0][1], d.zz[0][0] }, .{ d.zz[0][0], .{ .a = d.zz[1][0].a } } };
    return d;
}
fn unions(t: bool) [4]u8 {
    var u: Un = .{ .p = .{} };
    u.p = .{ .a = u.p.b, .b = u.p.a };
    const x = u.p;
    u = .{ .l = .{ x.a, x.b, 7 } };
    u.l = .{ u.l[2], u.l[0], u.l[1] };
    const y = u.l;
    u = if (t) .{ .o = .{ .a = y[0], .b = y[2] } } else .v;
    const z = u.o.?;
    u = .v;
    return .{ x.a + x.b, y[1] + y[2], z.a, z.b + @as(u8, if (u == .v) 1 else 0) };
}
fn inlined(t: bool) P {
    var p: P = .{};
    p = inline for (.{ 1, 2, 3 }) |n| {
        if (n == 2 and t) break .{ .a = p.b, .b = p.a };
    } else .{};
    p.a, p.b = inline for (.{ 1, 2 }) |n| {
        if (n == 2 and t) break .{ p.b + 1, p.a };
    } else .{ 0, 0 };
    return p;
}
fn labeled(t: bool) P {
    var p: P = .{};
    p = sw: switch (p.a) {
        1 => continue :sw 2,
        2 => if (t) .{ .a = p.b, .b = p.a } else break :sw .{},
        else => .{ .a = 0 },
    };
    return p;
}
fn left(t: bool) P {
    var p: P = .{};
    const f = struct {
        fn f(q: *P, u: bool) !void {
            q.* = .{ .a = 8, .b = if (u) return error.Left else 9 };
        }
    }.f;
    f(&p, t) catch {};
    return p;
}
fn tuple() struct { u8, P } {
    var x: struct { u8, P } = .{ 3, .{} };
    x = .{ x[1].a, .{ .a = x[0], .b = x[1].a } };
    return x;
}
fn vector() @Vector(4, u8) {
    var v: @Vector(4, u8) = .{ 1, 2, 3, 4 };
    v = .{ v[3], v[2], v[1], v[0] };
    v = @as(@Vector(4, u8), .{ v[3], v[2], v[1], v[0] });
    return v;
}
fn all() !void {
    const eq = std.meta.eql;
    if (!eq(global(), P{ .a = 2, .b = 2 }) or !eq(global_typed(), P{ .a = 2, .b = 1 })) return error.Global;
    if (!eq(thread(), P{ .a = 2, .b = 2 })) return error.Thread;
    inline for (.{ through(), comptime through() }) |p| if (!eq(p, P{ .a = 5, .b = 2 })) return error.Through;
    inline for (.{ moved(), comptime moved() }) |a| if (!eq(a, [2]P{ .{ .a = 9, .b = 5 }, .{ .a = 5, .b = 6 } })) return error.Moved;
    inline for (.{ index(), comptime index() }) |a| if (!eq(a, [3]P{ .{ .a = 7, .b = 5 }, .{ .a = 5 }, .{ .a = 6 } })) return error.Index;
    inline for (.{ bits(yes), comptime bits(true) }) |b| {
        if (!eq(b, Bits{ .q = 2, .p = .{ .c = 2 } })) return error.Bits;
    }
    inline for (.{ bits_typed(), comptime bits_typed() }) |b| {
        if (!eq(b, Bits{ .p = .{ .a = 2, .b = 1, .c = 1 } })) return error.BitsTyped;
    }
    inline for (.{ external(), comptime external() }) |e| {
        if (e.a != 1 or e.b != 1 or e.l[0] != 4 or e.l[1] != 4) return error.Extern;
    }
    if (external_union().n != 0x0202) return error.ExternUnion;
    inline for (.{ deep(), comptime deep() }) |d| {
        if (!eq((try d.o.?).?, P{ .a = 5, .b = 6 }) or d.z[0] != 2 or d.z[1] != 2 or d.z[2] != 9) return error.Deep;
        if (!eq(d.zz, [2][2]P{ .{ .{ .a = 3 }, .{ .a = 3 } }, .{ .{ .a = 3 }, .{ .a = 3 } } })) return error.Nested;
    }
    inline for (.{ unions(yes), comptime unions(true) }) |u| if (!eq(u, [4]u8{ 4, 14, 7, 8 })) return error.Union;
    inline for (.{ inlined(yes), comptime inlined(true) }) |p| if (!eq(p, P{ .a = 3, .b = 3 })) return error.Inline;
    inline for (.{ labeled(yes), comptime labeled(true) }) |p| if (!eq(p, P{ .a = 2, .b = 2 })) return error.Labeled;
    inline for (.{ left(yes), comptime left(true) }) |p| if (!eq(p, P{ .a = 8, .b = 2 })) return error.Left;
    inline for (.{ tuple(), comptime tuple() }) |x| if (x[0] != 1 or !eq(x[1], P{ .a = 1, .b = 1 })) return error.Tuple;
    inline for (.{ vector(), comptime vector() }) |v| if (@reduce(.Or, v != @Vector(4, u8){ 4, 3, 3, 4 })) return error.Vector;
}
pub fn main() u8 {
    all() catch |e| {
        std.debug.print("{t}\n", .{e});
        return 1;
    };
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// `T{ ... }`, `@as(T, e)`, and a call give their operands no result location,
/// so their value is complete before it is stored.
#[test]
fn a_value_with_its_own_type_is_complete_before_it_is_stored() {
    let src = r#"
const std = @import("std");
const P = struct { a: u8 = 1, b: u8 = 2 };
const U = union(enum) { p: P, n: u8 };
const S = struct { p: P = .{}, l: [2]u8 = .{ 3, 4 }, o: ?P = .{ .a = 5, .b = 6 }, u: U = .{ .p = .{ .a = 7, .b = 8 } } };
fn swapped(p: *S) S {
    return .{ .p = .{ .a = p.p.b, .b = p.p.a } };
}
fn typed() S {
    var s: S = .{};
    s.p = P{ .a = s.p.b, .b = s.p.a };
    s.l = [_]u8{ s.l[1], s.l[0] };
    s.o = P{ .a = s.o.?.b, .b = s.o.?.a };
    s.u = U{ .p = P{ .a = s.u.p.b, .b = s.u.p.a } };
    return s;
}
fn cast() S {
    var s: S = .{};
    s.p = @as(P, .{ .a = s.p.b, .b = s.p.a });
    s.l = @as([2]u8, .{ s.l[1], s.l[0] });
    return s;
}
fn inside() S {
    var s: S = .{};
    s = .{ .p = P{ .a = s.p.b, .b = s.p.a }, .l = [_]u8{ s.l[1], s.l[0] } };
    return s;
}
fn called() S {
    var s: S = .{};
    s = swapped(&s);
    return s;
}
fn check(s: S) !void {
    if (s.p.a != 2 or s.p.b != 1) return error.Wrong;
}
fn all() !void {
    inline for (.{ typed, cast, inside, called }) |f| {
        try check(f());
        try check(comptime f());
    }
    inline for (.{ typed, cast, inside }) |f| {
        if (f().l[0] != 4 or f().l[1] != 3) return error.Wrong;
        if (comptime f().l[0] != 4 or f().l[1] != 3) return error.Wrong;
    }
    if (typed().o.?.a != 6 or typed().o.?.b != 5 or typed().u.p.a != 8 or typed().u.p.b != 7) return error.Wrong;
}
pub fn main() u8 {
    all() catch return 1;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// A branch that ends in `.{ ... }` stores it before the `defer`s that run when
/// it is left, and so do the other branches, by Zig's `AstRlAnnotate`.
#[test]
fn a_branch_stores_its_initializer() {
    let src = r#"
const P = struct { a: u8 = 1, b: u8 = 2 };
const Form = enum { @"if", either, @"switch", block, inner, @"while", @"for", @"else", @"orelse", @"catch", payload, @"defer", empty, value };
fn fails(yes: bool) error{No}!P {
    return if (yes) error.No else .{ .a = 7, .b = 8 };
}
fn stored(form: Form, yes: bool) P {
    var p: P = .{};
    switch (form) {
        .@"if" => p = if (yes) .{ .a = p.b, .b = p.a } else .{},
        .either => p = if (!yes) .{ .a = p.b, .b = p.a } else P{ .a = p.b, .b = p.a },
        .@"switch" => p = switch (p.a) {
            1 => .{ .a = p.b, .b = p.a },
            else => .{},
        },
        .block => p = blk: {
            if (yes) break :blk .{ .a = p.b, .b = p.a };
            break :blk .{};
        },
        .inner => p = if (yes) blk: {
            break :blk switch (yes) {
                true => .{ .a = p.b, .b = p.a },
                false => .{},
            };
        } else .{},
        .@"while" => p = while (yes) {
            break .{ .a = p.b, .b = p.a };
        } else .{},
        .@"for" => p = for ([_]u8{ 1, 2 }) |n| {
            if (n == 2) break .{ .a = p.b, .b = p.a };
        } else .{},
        .@"else" => p = for ([_]u8{ 1, 2 }) |n| {
            if (n == 3) break .{};
        } else .{ .a = p.b, .b = p.a },
        .@"orelse" => p = (if (yes) null else @as(?P, p)) orelse .{ .a = p.b, .b = p.a },
        .@"catch" => p = fails(yes) catch .{ .a = p.b, .b = p.a },
        .payload => p = fails(!yes) catch .{ .a = p.b, .b = p.a },
        .@"defer" => p = blk: {
            defer p.b = 9;
            break :blk .{ .a = p.b, .b = p.a };
        },
        .empty => p = blk: {
            defer p.a = 9;
            break :blk .{};
        },
        .value => p = blk: {
            defer p.a = 9;
            break :blk P{ .a = p.b, .b = p.a };
        },
    }
    return p;
}
var one: u8 = 1;
fn check(comptime form: Form, a: u8, b: u8) !void {
    const known = comptime stored(form, true);
    for ([_]P{ stored(form, one == 1), known }) |p| {
        if (p.a != a or p.b != b) return error.Wrong;
    }
}
fn all() !void {
    inline for (.{ .@"if", .@"switch", .block, .inner, .@"while", .@"for", .@"else", .@"orelse", .@"catch" }) |form| try check(form, 2, 2);
    try check(.either, 2, 1);
    try check(.payload, 7, 8);
    try check(.@"defer", 2, 9);
    try check(.empty, 9, 2);
    try check(.value, 2, 1);
}
pub fn main() u8 {
    all() catch return 1;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// AstGen's `assignDestructure`: the elements of a `.{ ... }` are stored in
/// turn, and those of another value when it is complete.
#[test]
fn a_destructuring_stores_the_elements_in_turn() {
    let src = r#"
const S = struct { a: u8 = 1, b: u8 = 2, c: u8 = 3 };
const Form = enum { fields, locals, mixed, branch, block, handled, value, array, typed, discard };
fn pair(s: *S) struct { u8, u8 } {
    return .{ s.b, s.a };
}
fn stored(form: Form, yes: bool) S {
    var s: S = .{};
    switch (form) {
        .fields => {
            s.a, s.b = .{ s.b, s.a };
        },
        .locals => {
            var a: u8 = 1;
            var b: u8 = 2;
            a, b = .{ b, a };
            s = .{ .a = a, .b = b };
        },
        .mixed => {
            s.a, const c, var d = .{ s.b, s.a, s.a + 1 };
            d += 1;
            s.b, s.c = .{ c, d };
        },
        .branch => {
            s.a, s.b = if (yes) .{ s.b, s.a } else .{ 0, 0 };
        },
        .block => {
            s.a, s.b = blk: {
                defer s.b += 10;
                if (yes) break :blk .{ s.b, s.a };
                break :blk pair(&s);
            };
        },
        .handled => {
            s.a, s.b = (if (yes) null else @as(?struct { u8, u8 }, pair(&s))) orelse .{ s.b, s.a };
        },
        .value => {
            s.a, s.b = pair(&s);
        },
        .array => {
            s.a, s.b = [2]u8{ s.b, s.a };
        },
        .typed => {
            const x: u16, s.b = .{ @intCast(@as(u32, 300)), @intCast(@as(u32, 5)) };
            s.a = @intCast(x - 290);
        },
        .discard => {
            s.a, _, s.b = .{ s.b, s.a, s.a };
        },
    }
    return s;
}
var one: u8 = 1;
fn check(comptime form: Form, want: S) !void {
    const known = comptime stored(form, true);
    for ([_]S{ stored(form, one == 1), known }) |s| {
        if (s.a != want.a or s.b != want.b or s.c != want.c) return error.Wrong;
    }
}
fn all() !void {
    inline for (.{ .fields, .locals, .branch, .handled, .discard }) |form| try check(form, .{ .a = 2, .b = 2 });
    inline for (.{ .value, .array }) |form| try check(form, .{ .a = 2, .b = 1 });
    try check(.block, .{ .a = 2, .b = 12 });
    try check(.mixed, .{ .a = 2, .b = 2, .c = 4 });
    try check(.typed, .{ .a = 10, .b = 5 });
}
pub fn main() u8 {
    all() catch return 1;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// A target of a destructuring is a place as in any other assignment.
#[test]
fn a_destructuring_stores_behind_an_unwrap() {
    let src = r#"
const C = struct { n: u8 = 1, a: [3]u8 = .{ 1, 2, 3 }, o: ?u8 = 5 };
const W = struct { r: anyerror!C = .{}, o: ?C = .{}, b: u8 = 9 };
fn f() !W {
    var w: W = .{};
    _ = &w;
    (w.r catch return error.Left).n, const q, w.b = .{ w.b, (w.r catch unreachable).n, (w.r catch unreachable).n };
    (w.o orelse unreachable).a[2], w.o.?.n = .{ q, w.b };
    (try w.r).a[0], _ = .{ 7, q };
    return w;
}
fn all(w: W) !void {
    const r = try w.r;
    if (r.n != 9 or r.a[0] != 7 or w.b != 9 or w.o.?.a[2] != 9 or w.o.?.n != 9) return error.Wrong;
}
pub fn main() u8 {
    all(f() catch return 1) catch return 2;
    all(comptime f() catch unreachable) catch return 3;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// The values of an initializer run in the order of the source, also those of
/// parts without a size.
#[test]
fn initializers_run_in_source_order() {
    let src = r#"
const S = struct { a: u8 = 0, b: u8 = 0, c: u8 = 50, v: void = {}, z: [0]u8 = .{} };
const U = union(enum) { v: void, a: u8 };
fn next(n: *u8) u8 {
    n.* += 1;
    return n.*;
}
fn effect(n: *u8) void {
    n.* += 10;
}
fn none(n: *u8) [0]u8 {
    n.* += 20;
    return .{};
}
fn typed() S {
    var n: u8 = 0;
    return S{ .b = next(&n), .a = next(&n) };
}
fn untyped() S {
    var n: u8 = 0;
    return .{ .c = next(&n), .b = next(&n), .a = next(&n) };
}
fn counted() S {
    comptime var n: u8 = 0;
    return .{ .b = comptime next(&n), .a = comptime next(&n) };
}
fn empty() S {
    var n: u8 = 0;
    var s = S{ .v = effect(&n), .a = next(&n), .z = none(&n) };
    s.b = n;
    const u: U = .{ .v = effect(&n) };
    const list = [_]void{ effect(&n), effect(&n) };
    s.c = n + @as(u8, list.len);
    return if (u == .v) s else .{};
}
fn check(comptime f: anytype, a: u8, b: u8, c: u8) !void {
    const known = comptime f();
    for ([_]S{ f(), known }) |s| {
        if (s.a != a or s.b != b or s.c != c) return error.Wrong;
    }
}
pub fn main() u8 {
    check(typed, 2, 1, 50) catch return 1;
    check(untyped, 3, 2, 1) catch return 2;
    check(counted, 2, 1, 50) catch return 3;
    check(empty, 11, 31, 63) catch return 4;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// Zig's `unionFieldPtr` sets the tag before the value of the field is evaluated.
#[test]
fn a_union_initializer_sets_the_tag_first() {
    let src = r#"
const U = union(enum) { p: struct { n: u8 }, n: u8 };
pub fn main() void {
    var u: U = .{ .p = .{ .n = 5 } };
    _ = &u;
    u = .{ .n = u.p.n };
}
"#;
    let aborted = if cfg!(windows) { 3 } else { 134 };
    assert_eq!(vm_status_in(src, BuildMode::Debug), aborted);
}

/// Zig's `zirStructInit`, `zirArrayInit`, and `validateArrayInitTy`: an
/// initializer has the parts of its type.
#[test]
fn an_initializer_has_the_parts_of_its_type() {
    let types =
        "const S = struct { x: u8, y: u8 };\nconst C = struct { comptime x: u8 = 3, y: u8 = 1 };\n";
    for (ty, init, message) in [
        ("[3]u8", "{ 1, 2 }", "expected 3 array elements; found 2"),
        ("[2]u8", "{ 1, 2, 3 }", "expected 2 array elements; found 3"),
        (
            "@Vector(3, u8)",
            "{ 1, 2 }",
            "expected 3 vector elements; found 2",
        ),
        (
            "struct { u8, u8 }",
            "{ 1, 2, 3 }",
            "index `2` out of bounds of tuple `struct { u8, u8 }`",
        ),
        (
            "struct { u8, u8 }",
            "{1}",
            "missing tuple field with index 1",
        ),
        (
            "S",
            "{ 1, 2 }",
            "type `root.S` does not support array initialization syntax",
        ),
        (
            "[2]u8",
            "{ .x = 1, .y = 2 }",
            "type `[2]u8` does not support struct initialization syntax",
        ),
        (
            "C",
            "{ .x = 4 }",
            "value stored in comptime field does not match the default value of the field",
        ),
    ] {
        for body in [
            format!("const a: {ty} = .{init}; _ = a;"),
            format!("const a = {ty}{init}; _ = a;"),
            format!("var a: {ty} = undefined; a = .{init};"),
        ] {
            for src in [
                format!("{types}pub fn main() void {{ {body} }}\n"),
                format!("{types}comptime {{ {body} }}\npub fn main() void {{}}\n"),
            ] {
                let errs = compile_errors(&src);
                assert!(
                    errs.iter().any(|e| e.message == message),
                    "{src}{}",
                    format_errors(&src, &errs)
                );
            }
        }
    }
}

/// The bits of a known operand are known, so a run-time operand of another
/// type gives the result type of the operation.
#[test]
fn a_bit_cast_of_a_known_operand_is_known() {
    let src = r#"
const P = packed struct(u32) { a: bool = false, b: bool = false, c: u30 = 0 };
const std = @import("std");
var i: i32 = 5;
pub fn main() u8 {
    const flags = i | @as(u32, @bitCast(P{ .b = true }));
    if (@TypeOf(flags) != i32 or flags != 7) return 1;
    const bytes = i + @as(u32, @bitCast([4]u8{ 1, 1, 0, 0 }));
    if (@TypeOf(bytes) != i32 or bytes != 262) return 2;
    const p: P = @bitCast(@as(u32, 6));
    if (!p.b or p.a or p.c != 1) return 3;
    const q: [2]u16 = @bitCast(P{ .a = true, .c = 1 << 14 });
    if (q[0] != 1 or q[1] != 1) return 4;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// `std.start` gives a program its entry, which calls `main`. A library may
/// have another declaration of that name.
#[test]
fn a_library_may_declare_a_main_that_is_no_function() {
    let src = "const main = struct {\n    pub fn f() u8 {\n        return 3;\n    }\n};\n\
               export fn entry() u8 {\n    return main.f();\n}\n";
    for (mode, ok) in [
        (OutputMode::StaticLib, true),
        (OutputMode::DynamicLib, true),
        (OutputMode::Exe, false),
    ] {
        let opts = CompileOptions::default().with_output_mode(mode);
        let result = compile_source_with_options(src, &opts);
        assert_eq!(result.is_ok(), ok, "{mode:?}");
    }
}

/// The grammar's `CurlySuffixExpr`: nothing follows the `}` of `T{...}`, and a
/// member of it needs parentheses. `.{...}` is a primary expression.
#[test]
fn an_initializer_with_a_type_takes_no_suffix() {
    for (expr, ok) in [
        ("S{ .n = 3 }.n", false),
        ("S{ .n = 3 }.get()", false),
        ("[2]u8{ 1, 3 }[1]", false),
        ("(S{ .n = 3 }).n", true),
        ("(S{ .n = 3 }).get()", true),
        ("([2]u8{ 1, 3 })[1]", true),
        (".{ 1, 3 }[1]", true),
        (".{ .n = 3 }.n", true),
    ] {
        let src = format!(
            "const S = struct {{ n: u8, fn get(s: S) u8 {{ return s.n; }} }};\n\
             pub fn main() u8 {{ return {expr}; }}\n"
        );
        if ok {
            run_zig_both(&src, 3);
        } else {
            assert!(!compile_errors(&src).is_empty(), "{expr} is accepted");
        }
    }
}

/// A lane of a run-time vector is read by its address, which needs a
/// comptime-known index. A comptime-known vector takes any index.
#[test]
fn a_lane_of_a_run_time_vector_has_a_known_index() {
    let program = |body: &str| {
        format!(
            "const k: @Vector(4, u8) = .{{ 1, 2, 3, 4 }};\nvar v: @Vector(4, u8) = k;\n\
             var i: usize = 2;\npub fn main() u8 {{ {body} }}\n"
        )
    };
    for body in [
        "return k[i];",
        "return v[2];",
        "const a: [4]u8 = v; return a[i];",
    ] {
        run_zig_both(&program(body), 3);
    }
    for body in [
        "return v[i];",
        "return (v + v)[i];",
        "const p = &v; return p[i];",
    ] {
        let src = program(body);
        let errs = compile_errors(&src);
        let is_index = |e: &ZigError| e.message == "vector index not comptime known";
        assert!(
            errs.iter().any(is_index),
            "{body}: {}",
            format_errors(&src, &errs)
        );
    }
}

/// A packed struct has the size and alignment of its integer, also past 128
/// bits. An `f80` or `f128` without a C type (`compilerRtFloatAbi`) has the
/// alignment of its 64-bit halves.
#[cfg(all(feature = "target-aarch64", feature = "target-x86_64"))]
#[test]
fn packed_structs_and_long_floats_have_the_alignment_of_their_integers() {
    let src = r#"
const builtin = @import("builtin");
const x86 = builtin.cpu.arch == .x86_64;
const f80_align = if (x86 and builtin.os.tag != .windows) 16 else 8;
const f128_align = if (x86 or builtin.os.tag == .linux or builtin.os.tag == .wasi) 16 else 8;
fn check(comptime T: type, size: usize, alignment: usize) void {
    if (@sizeOf(T) != size or @alignOf(T) != alignment) @compileError(@typeName(T));
}
comptime {
    check(f80, 16, f80_align);
    check(f128, 16, f128_align);
    check([3]f80, 48, f80_align);
    check(struct { a: u8, b: f128 }, if (f128_align == 16) 32 else 24, f128_align);
    check(packed struct { a: u64, b: u64, c: u16 }, 32, 16);
    check(packed struct { a: u128, b: u128, c: bool }, 48, 16);
    check([2]packed struct { a: u65, b: u64 }, 64, 16);
    check(?packed struct { a: u65, b: u64 }, 48, 16);
}
pub fn main() void {}
"#;
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_target(target);
        if let Err(errs) = compile_source_with_options(src, &opts) {
            panic!("{target:?}: {}", format_errors(src, &errs));
        }
    }
}

/// `@as(T, place)` is a value: a reference to it is one to a constant of its
/// own, which a store to the place does not change.
#[test]
fn a_reference_to_a_value_does_not_reach_its_source() {
    let src = r#"
const C = struct {
    n: u32,
    a: [2]u32 = .{ 1, 2 },
    fn get(c: *const C) u32 { return c.n; }
};
const U = union(enum) { a: u32, b: C };
const F = packed struct(u32) { x: u2 = 1, c: Kind = .two, z: u24 = 0 };
const Kind = enum(u6) {
    one = 1,
    two = 2,
    fn value(k: Kind) u32 { return @intFromEnum(k); }
};
fn late(p: *const u32, x: *u32) u32 {
    x.* = 50;
    return p.*;
}
fn pick(f: *const F, yes: bool) u32 {
    return (if (yes) @as(Kind, f.c) else Kind.one).value();
}
pub fn main() u8 {
    var x: u32 = 1;
    var c: C = .{ .n = 2 };
    var u: U = .{ .a = 3 };
    var o: ?u32 = 4;
    var bad: u8 = 0;
    const p = &@as(u32, x);
    const q = &@as(C, c);
    x = 10;
    c.n = 20;
    if (p.* != 1 or q.n != 2 or @TypeOf(p) != *const u32) bad |= 1;
    if (late(&@as(u32, x), &x) != 10) bad |= 2;
    switch (@as(U, u)) {
        .a => |*v| {
            u = .{ .a = 30 };
            if (v.* != 3) bad |= 4;
        },
        .b => {},
    }
    if (@as(?u32, o)) |*v| {
        o = 40;
        if (v.* != 4) bad |= 8;
    }
    const s = @as(C, c).a[0..];
    c.a[0] = 9;
    if (s[0] != 1) bad |= 16;
    const f = &@field(c, "n");
    f.* = 8;
    if (c.n != 8 or @as(C, c).get() != 8) bad |= 32;
    var yes = true;
    _ = &yes;
    if (pick(&.{}, yes) != 2 or pick(&.{}, !yes) != 1) bad |= 64;
    return bad;
}
"#;
    run_zig_both(src, 0);
    for src in [
        "const C = struct { n: u32, fn inc(c: *C) void { c.n += 1; } };
         pub fn main() void { var c: C = .{ .n = 2 }; @as(C, c).inc(); c.n = 1; }",
        "const U = union(enum) { a: u32 };
         pub fn main() void { var u: U = .{ .a = 3 }; switch (@as(U, u)) { .a => |*v| v.* = 4 } u = .{ .a = 1 }; }",
    ] {
        assert_eq!(compile_errors(src).len(), 1, "{src}");
    }
}

/// A pointer capture of a constant points into it, as `&(c catch ...)` does.
#[test]
fn a_pointer_capture_of_a_constant_points_into_it() {
    let src = r#"
fn same() bool {
    const e: anyerror!usize = 0;
    const o: ?usize = 0;
    const captured = if (e) |*v| v else |_| unreachable;
    return captured == &(e catch unreachable) and (if (o) |*v| v else unreachable) == &o.?;
}
pub fn main() u8 {
    return if (comptime same()) 0 else 1;
}
"#;
    run_zig_both(src, 0);
}

/// The operand of `@TypeOf` is analyzed as any other expression: its type is
/// that of all its branches, and of the `break`s that leave it.
#[test]
fn a_typeof_operand_has_the_type_of_all_its_branches() {
    let src = r#"
const U = union(enum) { a: u8, b: u16, c: struct { x: u32 }, v };
const E = error{ One, Two };
var n: u8 = 1;
var u: U = .{ .a = 1 };
var o: ?u8 = 1;
fn fails() E!u8 { return n; }
fn wide(a: anytype, b: u8) @TypeOf(switch (b) { 0 => a, else => @as(u32, 1) }) {
    return a + b;
}
pub fn main() u8 {
    var bad: u8 = 0;
    if (@TypeOf(switch (n) {
        0 => @as(u16, 1),
        1 => @as(u32, 3),
        else => 8,
    }) != u32) bad |= 1;
    if (@TypeOf(switch (u) {
        .a, .b => |x| x,
        .c => |x| x.x,
        else => 0,
    }) != u32) bad |= 1;
    if (@TypeOf(switch (u) {
        .a => |*x| x.*,
        inline .b, .v => |x, t| if (t == .b) x else 7,
        else => |x| @as(u64, @intFromBool(x == .c)),
    }) != u64) bad |= 1;
    if (@TypeOf(blk: {
        if (n == 3) break :blk @as(u16, 1);
        if (n == 4) break :blk null;
        break :blk @as(u8, 3);
    }) != ?u16) bad |= 2;
    if (@TypeOf(sw: switch (n) {
        0 => continue :sw 1,
        1 => break :sw @as(u16, 5),
        2...9 => @as(i32, 1),
        else => return 1,
    }) != i32) bad |= 2;
    if (@TypeOf(while (n < 5) : (n += 1) {
        if (n == 3) break @as(u24, 1);
    } else 7) != u24) bad |= 4;
    if (@TypeOf(while (o) |*x| : (o = null) {
        if (x.* == 3) break x;
    } else unreachable) != *u8) bad |= 4;
    if (@TypeOf(out: while (true) {
        for ("abc", 0..) |c, i| {
            if (c == 'b') break :out c;
            if (i == n) break :out i;
        }
    }) != usize) bad |= 4;
    if (@TypeOf(for (0..n) |i| {
        if (i == 3) break @as(u8, 1);
    } else @as(u16, 700)) != u16) bad |= 8;
    if (@TypeOf(blk: {
        var i: u8 = 0;
        i += n;
        _ = &i;
        break :blk if (i == 0) @as(u8, 1) else @as(u16, 2);
    }) != u16) bad |= 16;
    if (@TypeOf(fails() catch |x| switch (x) {
        error.One => @as(u16, 1),
        error.Two => 2,
    }) != u16) bad |= 32;
    if (@TypeOf(o orelse if (n == 1) @as(u32, 1) else return 2) != u32) bad |= 32;
    if (@TypeOf(wide(@as(u8, 1), 0)) != u32 or wide(@as(u8, 1), 2) != 3) bad |= 64;
    if (n != 1 or o.? != 1) bad |= 128;
    return bad;
}
"#;
    run_zig_both(src, 0);
}

/// `@Struct`, `@Enum` and `@Union` give the same type for the same arguments
/// at one place, which bears the name of the first declaration or call.
#[test]
fn a_reified_type_is_its_call_and_its_arguments() {
    let src = r#"
const std = @import("std");
fn Lanes(comptime T: type) type {
    const info = @typeInfo(T).@"struct";
    var types: [info.field_names.len]type = undefined;
    for (info.field_types, 0..) |t, i| types[i] = @Vector(4, t);
    return @Struct(.auto, null, info.field_names, &types, &@splat(.{}));
}
fn Two(comptime b: bool) type {
    if (b) return @Struct(.auto, null, &.{"a"}, &.{u8}, &.{.{}});
    return @Struct(.auto, null, &.{"a"}, &.{u8}, &.{.{}});
}
fn En(comptime n: usize) type {
    return @Enum(u8, .exhaustive, (&[_][]const u8{ "x", "y", "z" })[0..n], (&[_]u8{ 0, 1, 2 })[0..n]);
}
fn Un(comptime T: type) type {
    return @Union(.auto, null, &.{ "i", "f" }, &.{ T, f32 }, &.{ .{}, .{} });
}
const A = struct { x: f32, y: f32 };
const B = struct { x: f32, y: f32 };
const C = struct { x: f32, z: f32 };
const Top = @Struct(.auto, null, &.{"a"}, &.{u8}, &.{.{}});
const TopE = @Enum(u8, .nonexhaustive, &.{"q"}, &.{3});
const Holder = struct {
    r: @Struct(.auto, null, &.{"a"}, &.{u8}, &.{.{}}),
    s: struct { a: u8 },
};
fn named(comptime T: type, comptime name: []const u8) bool {
    return std.mem.eql(u8, @typeName(T), name);
}
fn anon(comptime field: []const u8) bool {
    return std.mem.startsWith(u8, @typeName(@FieldType(Holder, field)), "root.Holder__struct_");
}
pub fn main() u8 {
    const Loc = @Struct(.@"extern", null, &.{"a"}, &.{u8}, &.{.{}});
    const ids = Lanes(A) == Lanes(B) and Lanes(A) != Lanes(C) and Two(true) != Two(false) and
        En(2) == En(2) and En(2) != En(3) and Un(u8) == Un(u8) and Un(u8) != Un(i8);
    const names = named(Lanes(B), "root.Lanes(root.A)") and named(Two(true), "root.Two(true)") and
        named(En(2), "root.En(2)") and named(Un(u8), "root.Un(u8)") and
        named(Top, "root.Top") and named(TopE, "root.TopE") and named(Loc, "root.main.Loc") and
        anon("r") and anon("s");
    return @as(u8, @intFromBool(!ids)) + 2 * @as(u8, @intFromBool(!names));
}
"#;
    run_zig_both(src, 0);
}

/// Zig resolves the peers of a merge at once. An integer whose value is
/// known joins a type that holds the value; one that is not has to fit.
#[test]
fn a_known_integer_joins_what_its_value_coerces_to() {
    let src = r#"
fn Peer(a: anytype, b: anytype, c: anytype) type { return @TypeOf(a, b, c); }
fn pick(n: u8, f: f32, i: i8) f32 {
    return switch (n) {
        0 => @as(u32, 7),
        1 => f,
        else => i,
    };
}
pub fn main() u8 {
    var f: f32 = 12;
    var g: f64 = 2;
    var small: u8 = 3;
    var i: i8 = -3;
    _ = .{ &f, &g, &small, &i };
    var bad: u8 = 0;
    if (@TypeOf(@as(u32, 12), f) != f32) bad |= 1;
    if (@TypeOf(@as(u32, 12), small, f) != f32) bad |= 2;
    if (@TypeOf(@as(i16, -3), f, g, 1, 2.5) != f64) bad |= 4;
    if (@TypeOf(@as(u32, 5), i) != u32) bad |= 8;
    if (@TypeOf(small, @as(i8, 5)) != u8 or @TypeOf(i, @as(u8, 5)) != i8) bad |= 16;
    const x = if (f > 3) @as(u32, 4) else f;
    if (@TypeOf(x) != f32 or x != 4) bad |= 32;
    if (pick(0, f, i) + pick(1, f, i) + pick(2, f, i) != 16) bad |= 64;
    if (small + @as(i8, 4) != 7) bad |= 128;
    if (@TypeOf(@as(c_longdouble, 1), g, f) == c_longdouble) return 200;
    if (@TypeOf(&[2]u8{ 1, 2 }, &[3]u8{ 1, 2, 3 }, @as([*]const u8, &.{})) != [*]const u8) return 201;
    return bad;
}
"#;
    run_zig_both(src, 0);
}

/// The conflicts that Zig reports between the peers of a merge.
#[test]
fn peers_that_do_not_join_are_named() {
    let vars = "var u: u8 = 1; var w: u32 = 1; var i: i8 = 1; var f: f32 = 1; var c = true;
        _ = .{ &u, &w, &i, &f, &c };";
    for (merge, want) in [
        ("@TypeOf(w, f)", "incompatible types: `u32` and `f32`"),
        ("@TypeOf(f, u, w)", "incompatible types: `f32` and `u32`"),
        ("@TypeOf(u, i)", "incompatible types: `u8` and `i8`"),
        ("if (c) u else i", "incompatible types: `u8` and `i8`"),
        ("w + i", "incompatible types: `u32` and `i8`"),
        (
            "if (c) @as(u32, 16777217) else f",
            "type `f32` cannot represent integer value `16777217`",
        ),
        (
            "if (c) .{ w, 1 } else .{ f, 2 }",
            "struct field `0` has conflicting types",
        ),
        (
            "@TypeOf(&[2]u8{ 1, 2 }, @as([]const u16, &.{}))",
            "incompatible types: `*const [2]u8` and `[]const u16`",
        ),
        (
            "@TypeOf(@as([*]const u8, &.{}), @as([]const u8, &.{}))",
            "incompatible types: `[*]const u8` and `[]const u8`",
        ),
        (
            "@TypeOf(@as([]const u8, &.{}), @as([*]const u8, &.{}))",
            "incompatible types: `[]const u8` and `[*]const u8`",
        ),
    ] {
        let src = format!("pub fn main() void {{ {vars} const x = {merge}; _ = x; }}");
        let errs = compile_errors(&src);
        let first = errs.first().map_or("", |e| e.message.as_str());
        assert_eq!(first, want, "{merge}");
    }
}

/// At comptime `try` returns, and the `else` of a `while` captures, an error
/// of the operand's error set.
#[test]
fn a_comptime_error_has_the_error_set_of_its_operand() {
    let src = r#"
const E = error{ End, Failed };
fn next(n: *u8) E!u8 {
    if (n.* == 3) return error.End;
    n.* += 1;
    return n.*;
}
fn skip(n: *u8) E!void { while (true) _ = try next(n); }
fn forward(n: *u8) E!void { return skip(n); }
fn sum() u8 {
    var n: u8 = 0;
    var s: u8 = 0;
    while (next(&n)) |v| s += v else |err| switch (err) {
        error.End => s += 10,
        error.Failed => s += 100,
    }
    forward(&n) catch |err| switch (err) {
        error.End => s += 20,
        error.Failed => s += 100,
    };
    return s;
}
fn inferred(n: *u8) !u8 { return try next(n) + 5; }
fn caught() u8 {
    var n: u8 = 3;
    return inferred(&n) catch |err| switch (err) {
        error.End => 6,
        error.Failed => 100,
    };
}
pub fn main() u8 { return comptime sum() + caught(); }
"#;
    run_zig_both(src, 42);
}

/// An error that the function's error set does not hold is reported at the
/// operand of the `try` that returns it.
#[test]
fn a_comptime_try_checks_the_error_set_of_the_function() {
    let src = r#"
fn g() error{ A, B }!u8 { return error.B; }
fn f() error{A}!u8 { return try g(); }
pub fn main() u8 { return comptime f() catch 3; }
"#;
    let errs = compile_errors(src);
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "expected type `error{A}!u8`, found `error{A,B}`"
    );
    assert_eq!(errs[0].span.start as usize, src.find("g(); }").unwrap());
}

/// Zig evaluates a call with a comptime-only return type at comptime, its
/// arguments included.
#[test]
fn a_function_returning_a_type_needs_comptime_known_arguments() {
    let errs = compile_errors(
        r#"
fn Bytes(n: usize) type { return [n]u8; }
var len: usize = 4;
pub fn main() u8 {
    const T = Bytes(len);
    return @sizeOf(T);
}
"#,
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(errs[0].message, "unable to resolve comptime value");
    let notes: Vec<&str> = errs[0].notes.iter().map(|n| n.message.as_str()).collect();
    assert_eq!(
        notes,
        [
            "call to function with comptime-only return type 'type' is evaluated at comptime",
            "return type declared here",
            "types are not available at runtime"
        ]
    );
}

/// `catch` and `orelse` on a comptime-known operand analyze only the branch
/// it takes: the payload, or the handler with its own type, whose prongs
/// the other branch would not reach go unanalyzed.
#[test]
fn catch_and_orelse_on_comptime_operands_take_one_branch() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const ok: anyerror!u32 = 0;
    _ = ok catch |err| switch (err) {
        if (true) comptime unreachable => unreachable,
        else => unreachable,
    };
    const bad: anyerror!usize = error.A;
    const p = &(bad catch |e| switch (e) {
        else => 3,
    });
    if (@TypeOf(p) != *const comptime_int) return 1;
    const none: ?u8 = null;
    const x = none orelse 4;
    if (@TypeOf(x) != comptime_int) return 2;
    const y = comptime blk: {
        const v = bad catch 5;
        break :blk @TypeOf(v) == comptime_int and v == 5;
    };
    if (!y) return 3;
    return 42;
}
"#,
        42,
    );
}

/// Under `&`, `catch` and `orelse` take a variable operand by reference:
/// the pointer is into its payload while it holds one, else to the
/// handler's value. `&` of a value that is no place is `*const`.
#[test]
fn address_of_catch_and_orelse_points_into_the_operand() {
    run_zig_both(
        r#"
const S = struct { o: ?u32 = 4, e: anyerror!u32 = error.Bad };
fn f() u32 {
    return 1;
}
fn bump() !u32 {
    var a: anyerror!usize = 0;
    _ = &a;
    const ptr = &(a catch |e| switch (e) {
        else => return e,
    });
    if (@TypeOf(ptr) != *usize) return error.Type;
    ptr.* += 1;
    return @intCast(a catch 99);
}
pub fn main() u8 {
    var a: anyerror!u32 = 2;
    _ = &a;
    const p = &(a catch @as(u32, 9));
    if (@TypeOf(p) != *const u32) return 1;
    a = 6;
    if (p.* != 6) return 2;
    var s: S = .{};
    _ = &s;
    const q = &(s.o orelse unreachable);
    if (@TypeOf(q) != *u32) return 3;
    q.* += 1;
    if (s.o.? != 5) return 4;
    const r = &(s.e catch |err| if (err == error.Bad) @as(u32, 11) else @as(u32, 12));
    if (r.* != 11) return 5;
    if (@TypeOf(&f()) != *const u32) return 6;
    if ((bump() catch 0) != 1) return 7;
    if ((comptime bump() catch 0) != 1) return 8;
    comptime var buf: [3:0]u8 = @splat(0);
    const dest: [:0]u8 = &buf;
    if (dest.len != 3) return 9;
    return 42;
}
"#,
        42,
    );
}

/// At comptime `++` takes an undefined array or tuple as that many
/// undefined elements, and a concatenation that cannot be evaluated is an
/// error rather than a `void` value.
#[test]
fn comptime_concatenation_takes_undefined_operands() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const a = comptime blk: {
        var array = "hello".* ++ @as([5]u8, undefined);
        array[5..10].* = "world".*;
        break :blk array;
    };
    if (a[0] != 'h' or a[5] != 'w' or a[9] != 'd') return 1;
    const b = comptime blk: {
        const arr: [2]u64 = .{ 1, 2 };
        var seq = @as(struct { u32, u16 }, undefined) ++ arr;
        seq[0] = 3;
        seq[1] = 4;
        break :blk seq;
    };
    if (@TypeOf(b) != [4]u64 or b[0] != 3 or b[1] != 4 or b[3] != 2) return 2;
    const c = comptime @as([2]u8, undefined) ++ @as([4]u8, undefined);
    if (c.len != 6) return 3;
    return 42;
}
"#,
        42,
    );
    let Err(errs) = compile_source(
        r#"
pub fn main() u8 {
    const x = 1 ++ 2;
    return x;
}
"#,
    ) else {
        panic!("`1 ++ 2` compiled");
    };
    assert!(!errs.is_empty());
}

#[test]
fn a_returned_vtable_keeps_constant_function_addresses() {
    let src = r#"
const Ops = struct { apply: *const fn (u8) u8 };
fn first(x: u8) u8 { return x + 1; }
fn second(x: u8) u8 { return x + 2; }
noinline fn table(comptime f: fn (u8) u8) *const Ops {
    return &.{ .apply = f };
}
pub fn main() u8 {
    const a = table(first);
    const b = table(second);
    return a.apply(19) + b.apply(20);
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn addresses_through_a_namespace_keep_their_optional_storage_and_code_pointer() {
    let src = r#"
fn increase(x: u8) u8 { return x + 1; }
const Ops = struct {
    pub const f = increase;
    pub const pair = @as(?[2]u8, .{ 39, 41 });
};
fn ops() type { return Ops; }
noinline fn indirect() *const fn (u8) u8 { return &ops().f; }
pub fn main() u8 {
    const p = &ops().pair.?[1];
    if (p != &Ops.pair.?[1]) return 1;
    return indirect()(p.*);
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn an_inline_argument_points_into_the_same_known_payload() {
    let src = r#"
inline fn eq(a: anytype, b: anytype) bool {
    return compare(a, b);
}
noinline fn compare(a: *const u8, b: *const u8) bool { return a == b; }
pub fn main() u8 {
    const x: error{Bad}!u8 = 3;
    const p = &(x catch |err| switch (err) { else => 5 });
    if (!eq(p, &(x catch unreachable))) return 1;
    const y: ?u8 = 4;
    const q = &(y orelse 5);
    if (!eq(q, &(y orelse unreachable))) return 2;
    return 42;
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn a_function_body_and_an_inline_index_keep_their_types_as_arguments() {
    let src = r#"
fn check(f: anytype) u8 {
    switch (@typeInfo(@TypeOf(f))) {
        .@"fn" => return f(),
        else => @compileError("lost function body"),
    }
}
fn value() u8 { return 42; }
pub fn main() u8 {
    inline for (.{0, 1}) |i| {
        if ((&i).* != i) return 1;
    }
    return check(value);
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn a_comptime_return_uses_the_checked_argument_and_preserves_its_effects() {
    let src = r#"
inline fn add(comptime n: *u8) u8 {
    comptime n.* += 1;
    return 41;
}
fn identity(x: u8) comptime_int { return x; }
pub fn main() u8 {
    comptime var n: u8 = 0;
    var a: u8 = identity(add(&n));
    _ = &a;
    return a + n;
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn empty_array_storage_resolves_its_element_layout() {
    let src = r#"
pub fn main() u8 {
    const T = struct { missing: []void };
    const empty: []const T = &[_]T{};
    return @intCast(42 + empty.len);
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn a_known_slice_of_strings_concatenates_with_reflected_field_names() {
    let src = r#"
inline fn fieldList(nodes: anytype) u8 {
    const names = @typeInfo(@TypeOf(nodes)).@"struct".field_names;
    const all = @as([]const []const u8, &.{ "a", "b" }) ++ names;
    comptime if (all.len != 3 or all[0][0] != 'a' or all[2][0] != 'c') @compileError("wrong");
    return all.len + 39;
}
pub fn main() u8 { return fieldList(.{ .c = @as(u8, 42) }); }
"#;
    run_zig_both(src, 42);
}

#[test]
fn an_inline_switch_capture_reaches_the_type_returning_receiver() {
    let src = r#"
const Mode = enum {
    read, write, none,
    fn Backend(comptime tag: Mode) type {
        return switch (tag) {
            .read => Reader, .write => Writer, .none => comptime unreachable,
        };
    }
};
const Reader = struct {
    fn start() error{NoInput}!u8 { return 11; }
};
const Writer = struct {
    fn start() error{NoOutput}!u8 { return 21; }
};
fn start(which: Mode) !u8 {
    switch (which) {
        .none => unreachable,
        inline else => |mode| {
            const value = try mode.Backend().start();
            return value;
        },
    }
}
const Errors = @typeInfo(@typeInfo(@TypeOf(start)).@"fn".return_type.?).error_union.error_set;
fn reopen() error{NoOutput}!u8 { return 21; }
pub fn main() u8 {
    var mode: Mode = .write;
    _ = &mode;
    const other: (Errors || error{Other})!u8 = reopen();
    return (start(mode) catch 1) + (other catch 2);
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn calling_a_function_pointer_field_checks_its_receiver_once() {
    let src = r#"
const Op = struct { call: *const fn () u8 };
fn run() u8 { return 41; }
inline fn op(comptime p: *u8) Op {
    comptime p.* += 1;
    return .{ .call = &run };
}
pub fn main() u8 {
    comptime var count: u8 = 0;
    var x = op(&count).call();
    _ = &x;
    return x + count;
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn a_projected_zero_size_argument_determines_the_next_method_result_type() {
    let src = r#"
const Spec = union(enum) {
    imm: struct { bits: comptime_int },
    reg: u8,

    fn Storage(comptime spec: Spec) type {
        return switch (spec) {
            .imm => |i| @Int(.unsigned, i.bits),
            .reg => u16,
        };
    }
    fn parse(comptime spec: Spec, token: u8) ?Storage(spec) {
        return token;
    }
};
fn decode(comptime Result: type, value: anytype) Result {
    return .{ .imm = .{ .bits = value.bits } };
}
const instruction = .{ .symbols = .{ .m = .{ .bits = 8 } } };
fn use(n: u8) ?u8 {
    return decode(Spec, @field(instruction.symbols, "m")).parse(n);
}
pub fn main() u8 { return use(42).?; }
"#;
    run_zig_both(src, 42);
}

#[test]
fn checked_calls_retain_known_receivers_and_returned_functions() {
    let src = r#"
const Op = enum {
    keep, drop,
    inline fn allowed(self: Op) bool { return self == .keep; }
};
fn get() fn () type { return integer; }
fn integer() type { return u8; }

pub fn main() u8 {
    const tag: Op = .keep;
    if (!tag.allowed()) @compileError("known receiver");
    if (get()() != u8) @compileError("known function");
    const value: u8 = undefined;
    if (value >= 256) @compileError("outside range");
    return 42;
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn a_type_query_resolves_a_volatile_union_behind_a_pointer() {
    let src = r#"
const D = extern union { a: u32, b: i32 };
const C = extern struct { value: *volatile D };
pub fn main() u8 {
    var c: *C = undefined;
    if (@TypeOf(&c.value.a) == *volatile u32) return 42;
    return 0;
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn the_element_type_reaches_the_sentinel_of_a_known_slice() {
    let src = r#"
pub fn main() u8 {
    const end = 65535;
    const data: [3]u16 = .{ 19, 23, end };
    const front = data[0..2 :@intCast(end)];
    const sub = data[0..][1..2 :@intCast(end)];
    comptime if (front[2] != end or sub[1] != end) @compileError("bad sentinel");
    return @intCast(front[0] + sub[0]);
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn a_slice_pointer_still_reaches_its_backing_array_sentinel() {
    let src = r#"
fn read() u8 {
    const bytes: []const u8 = &[_:0]u8{ 1, 2, 3 };
    const words: []const u16 = &[_:42]u16{ 1, 2, 3 };
    const str: []const u8 = "zig";
    return @intCast(bytes.ptr[bytes.len] + words.ptr[words.len] + str.ptr[str.len]);
}
pub fn main() u8 {
    comptime if (read() != 42) @compileError("missing sentinel");
    return read();
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn checked_slices_keep_their_typed_extent_and_original_storage() {
    let src = r#"
fn pick(comptime fmt: []const u8) u8 {
    const part = fmt[2..4].*;
    comptime if (part[0] != 'o' or part[1] != 'k') @compileError("bad substring");
    const data: [3:0]u16 = .{ 1, 2, 42 };
    const slice: [:0]const u16 = &data;
    const array = slice.*;
    const array_ptr = &slice.*;
    const tail = slice[1..];
    comptime {
        if (array[2] != 42 or array_ptr[3] != 0) @compileError("wrong extent");
        if (&array_ptr[1] != &tail[0]) @compileError("copied");
    }
    return if (&array_ptr[1] == &tail[0]) @intCast(tail[1]) else 0;
}
pub fn main() u8 { return pick("<<ok>>"); }
"#;
    run_zig_both(src, 42);
}

#[test]
fn an_address_through_an_optional_uses_the_known_payload_slot() {
    let src = r#"
pub fn main() u8 {
    const opt: ?*u8 = @ptrFromInt(0x1000);
    const outer: [*c]const ?*u8 = &opt;
    const payload = &outer.*.?;
    comptime if (@intFromPtr(payload.*) != 0x1000) @compileError("bad pointer");
    return if (payload == &opt.?) 42 else 0;
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn checked_index_reads_fold_without_losing_addressable_elements() {
    let src = r#"
pub fn main() u8 {
    const scale: @Vector(2, f16) = .{ 1.5, 2.5 };
    if (scale[1] != 2.5) @compileError("known lane");
    const text = "hi";
    const copy = text[0..text.len + 1].*;
    if (copy[2] != 0) @compileError("known terminator");

    var items = [_]u8{ 0, 38 };
    const p = &items[1];
    p.* += 2;
    items[1] += 2;
    return items[1];
}
"#;
    run_zig_both(src, 42);
}

#[test]
fn comparing_literal_bindings_and_unwrapping_a_function_body_preserve_their_values() {
    let src = r#"
fn answer() !u8 { return 42; }
fn use(comptime fnopt: ?fn () anyerror!u8) u8 { return fnopt.?() catch 0; }
const Operation = union {
    run: fn () u8,
    fn call() u8 { return use(answer); }
};
pub fn main() u8 {
    const x = .keep;
    const y = .other;
    if (x == y) @compileError("different literals");
    var flag = undefined == 77;
    flag = true;
    const op: Operation = .{ .run = Operation.call };
    if (op.run != Operation.call) return 1;
    return if (flag) op.run() else 0;
}
"#;
    run_zig_both(src, 42);
}

/// A comptime pointer reads the sentinel of the array it reaches at that
/// array's length, whatever type the pointer was cast to.
#[test]
fn a_comptime_pointer_reads_the_sentinel_of_its_array() {
    run_zig_both(
        r#"
fn f() u8 {
    var zero_sized: [0:0xde]u8 = [_:0xde]u8{};
    var reinterpreted: *[1]u8 = @ptrCast(&zero_sized);
    _ = &reinterpreted;
    return reinterpreted[0];
}
pub fn main() u8 {
    return comptime f() - 180;
}
"#,
        42,
    );
}

/// At comptime `*T` coerced to `*[1]T` points at the value as the only
/// element of an array: reads and stores through it reach the value.
#[test]
fn a_comptime_pointer_to_one_value_coerces_to_a_pointer_to_one_element() {
    run_zig_both(
        r#"
fn f() u8 {
    var byte: u8 = 100;
    const slice = @as(*[1]u8, &byte)[0..];
    slice[0] += 1;
    const p: *[1]u8 = &byte;
    p[0] += 1;
    return byte + p.len;
}
pub fn main() u8 {
    return comptime f() - 61;
}
"#,
        42,
    );
}

/// Tuple types are equal when their field types and comptime field values
/// are, as Zig interns them.
#[test]
fn tuple_types_with_equal_fields_are_one_type() {
    run_zig_both(
        r#"
fn TypeOf(x: anytype) type {
    return @TypeOf(x);
}
pub fn main() u8 {
    if (TypeOf(&.{}) != @TypeOf(&.{})) return 1;
    if (@TypeOf(&.{}) != *const @TypeOf(.{})) return 2;
    if (@TypeOf(.{@as(u8, 1)}) != @TypeOf(.{@as(u8, 1)})) return 3;
    if (@TypeOf(.{@as(u8, 1)}) == @TypeOf(.{@as(u8, 3)})) return 7;
    var v: u8 = 1;
    _ = &v;
    if (@TypeOf(.{ v, 2 }) != @TypeOf(.{ v, 2 })) return 4;
    if (@TypeOf(.{ v, 2 }) == @TypeOf(.{ v, 3 })) return 5;
    if (@TypeOf(@addWithOverflow(v, v)) != @TypeOf(@addWithOverflow(v, 1))) return 6;
    return 42;
}
"#,
        42,
    );
}

/// `&.{ ... }` for a many-item pointer or a slice gives the initializer the
/// array type of the pointer's elements, which types each element.
#[test]
fn address_of_an_initializer_for_a_many_item_pointer_types_its_elements() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var my_u32: u32 = 123;
    var my_u64: u64 = 456;
    _ = .{ &my_u32, &my_u64 };
    const foo: [*]const u16 = &.{ @intCast(my_u32), @intCast(my_u64), @truncate(my_u32), @truncate(my_u64) };
    if (foo[0] != 123 or foo[1] != 456 or foo[2] != 123 or foo[3] != 456) return 1;
    const bar: [*:0]const u16 = &.{ @intCast(my_u32), @intCast(my_u64) };
    if (bar[1] != 456 or bar[2] != 0) return 2;
    return 42;
}
"#,
        42,
    );
}

/// The length of an array or of a pointer to one is a `usize`.
#[test]
fn an_array_length_is_a_usize() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var arr = [4]u8{ 0, 0, 0, 0 };
    const ptr = &arr;
    if (@TypeOf(arr.len) != usize) return 1;
    if (@TypeOf(ptr.len) != usize) return 2;
    return @intCast(arr.len + 38);
}
"#,
        42,
    );
}

/// A tuple coerced to an array takes each element from its field, a
/// `comptime` field's from the tuple type, which gives it no storage.
#[test]
fn a_tuple_coerces_to_an_array_with_its_comptime_fields() {
    run_zig_both(
        r#"
const U = union { a: u32, b: bool, c: []const u8 };
pub fn main() u8 {
    var x1: u8 = 42;
    _ = &x1;
    const t1 = .{ x1, 56, 54 };
    const arr1: [3]u8 = t1;
    if (arr1[0] != 42 or arr1[1] != 56 or arr1[2] != 54) return 1;
    var x2: U = .{ .a = 42 };
    _ = &x2;
    const t2 = .{ x2, U{ .b = true }, U{ .c = "hello" } };
    const arr2: [3]U = t2;
    if (arr2[0].a != 42 or !arr2[1].b or arr2[2].c.len != 5 or arr2[2].c[4] != 'o') return 2;
    const v: @Vector(3, u16) = t1;
    if (v[1] != 56) return 3;
    return 42;
}
"#,
        42,
    );
}

/// Indexing a single-item pointer to a tuple indexes the tuple.
#[test]
fn indexing_a_pointer_to_a_tuple_reads_a_field() {
    run_zig_both(
        r#"
const Tuple = struct { u64, *const u32 };
pub fn main() u8 {
    const foo: *const Tuple = &.{ @intCast(12345), @ptrFromInt(0x1000) };
    if (@TypeOf(foo[0]) != u64 or foo[0] != 12345) return 1;
    if (@intFromPtr(foo[1]) != 0x1000) return 2;
    var t: struct { u8, u16 } = .{ 1, 2 };
    const p = &t;
    p[1] += 40;
    return @intCast(t[1]);
}
"#,
        42,
    );
}

/// At comptime `a - b` of two pointers into one variable or one string is
/// their distance in elements; the fields of a packed struct share their
/// host's address.
#[test]
fn comptime_pointer_subtraction_counts_elements() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const r = comptime blk: {
        var x: extern struct { a: u32, b: u32 } = undefined;
        const a = &x.a;
        const b = &x.b;
        var y: packed struct { a: u1, b: u1 } = undefined;
        const pa = &y.a;
        const pb = &y.b;
        var z: [64][64]u8 = undefined;
        const za = &z[0][12];
        const zb = &z[15][3];
        const s: *const [3]u8 = "abc";
        const m: [*]const u8 = @ptrCast(s);
        break :blk (b - a) + (pb - pa) * 10 + (zb - za) / 100 + (&s[1] - &m[0]) * 20 + (a - a);
    };
    return r + 12;
}
"#,
        42,
    );
}

/// A slice of an `allowzero` pointer, and a pointer to a field through one,
/// are `allowzero`.
#[test]
fn allowzero_carries_to_slices_and_field_pointers() {
    run_zig_both(
        r#"
const S = struct { a: u8, b: u8 };
pub fn main() u8 {
    var ptr: [*]allowzero i32 = @ptrFromInt(0);
    var zero: usize = 0;
    _ = .{ &ptr, &zero };
    const slice = ptr[zero..10];
    if (@TypeOf(slice) != []allowzero i32) return 1;
    var sp: *allowzero S = @ptrFromInt(0x1000);
    _ = &sp;
    if (@TypeOf(&sp.b) != *allowzero u8) return 2;
    if (@intFromPtr(&slice[5]) != 20) return 3;
    return 42;
}
"#,
        42,
    );
}

/// A sentinel takes the element type: an enum literal is that enum's value.
#[test]
fn an_enum_literal_sentinel_is_the_enum_value() {
    run_zig_both(
        r#"
const Number = enum { one, two, sentinel };
fn f() bool {
    var ptr: [*:.sentinel]const Number = &[_:.sentinel]Number{ .one, .two, .two, .one };
    _ = &ptr;
    return ptr[4] == .sentinel;
}
pub fn main() u8 {
    if (!f()) return 1;
    if (!comptime f()) return 2;
    const a = [_:.two]Number{.one};
    if (a[1] != .two) return 3;
    return 42;
}
"#,
        42,
    );
}

/// A packed union has the bit size of its widest field.
#[test]
fn a_packed_union_has_the_bit_size_of_its_widest_field() {
    run_zig_both(
        r#"
const U = packed union {
    a: u63,
    b: packed struct(u63) { a: i32, b: u31 = 0 },
};
const S = packed struct { x: U, y: u1 };
pub fn main() u8 {
    if (@bitSizeOf(U) != 63) return 1;
    if (@bitSizeOf(S) != 64 or @bitSizeOf(packed union { a: u5, b: u3 }) != 5) return 2;
    const s: S = comptime @bitCast(@as(u64, 5 | 1 << 63));
    if (s.y != 1) return 3;
    return @intCast(s.x.b.a + 37);
}
"#,
        42,
    );
}

/// At comptime `++` of two tuples gives a tuple, whose
/// `.len` is its field count.
#[test]
fn tuple_concatenation_at_comptime_gives_a_tuple() {
    run_zig_both(
        r#"
fn f() u8 {
    var rt_var: u8 = 30;
    _ = &rt_var;
    const t1 = .{};
    const t2 = .{rt_var} ++ .{};
    if (t2.len != 1 or t2.@"0" != 30) return 1;
    if ((t1 ++ t1).len != 0) return 2;
    if ((.{ 0, 1, 2 } ++ .{ u8, 1, noreturn }).len != 6) return 3;
    const t3 = .{u8} ++ .{rt_var} ++ .{true};
    if (t3.len != 3 or !t3[2]) return 4;
    const t4 = .{ 1, 30 } ++ .{ 1, 30 } ++ .{ 1, 30 };
    if (t4.len != 6) return 5;
    return t4[5] + t4[4] + 11;
}
pub fn main() u8 {
    const a = comptime f();
    if (a != 42) return a;
    return f();
}
"#,
        42,
    );
}

#[test]
fn concatenating_runtime_tuples_and_arrays_keeps_their_elements() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var rt_var: u8 = 30;
    _ = &rt_var;
    const pair = .{ 1, rt_var };
    const t = pair ++ pair ++ pair;
    if (t.len != 6) return 1;
    var arr: [2:0]u8 = .{ 4, 1 };
    _ = &arr;
    const rep = arr ++ arr;
    if (@TypeOf(rep) != [4:0]u8 or rep[4] != 0 or rep[2] != 4) return 2;
    return t[5] + t[4] + rep[3] + 10;
}
"#,
        42,
    );
}

/// A declared tuple type is one type with every tuple of the same fields.
#[test]
fn a_declared_tuple_is_the_tuple_of_its_fields() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var v: u8 = 1;
    var w: u16 = 2;
    _ = .{ &v, &w };
    if (@TypeOf(.{ v, w }) != struct { u8, u16 }) return 1;
    if (struct { u8, u16 } != struct { u8, u16 }) return 2;
    const T = struct { u8, ?*const u8 };
    const t: T = .{ 40, &v };
    if (@TypeOf(t) != struct { u8, ?*const u8 }) return 3;
    return t[0] + t[1].?.* + 1;
}
"#,
        42,
    );
}

/// A pointer into a `comptime var` in a tuple literal is a field of its
/// own type, not a `comptime` field.
#[test]
fn a_pointer_into_a_comptime_var_is_not_a_comptime_field() {
    run_zig_both(
        r#"
pub fn main() u8 {
    comptime var a: u8 = 42;
    const tuple = .{&a};
    if (@TypeOf(tuple) != struct { *u8 }) return 1;
    const n = .{ 1, &a };
    if (@TypeOf(n) != struct { comptime comptime_int = 1, *u8 }) return 2;
    return tuple[0].*;
}
"#,
        42,
    );
}

/// An element of a tuple is a place: at comptime a store through `&t[i]`
/// or through a pointer to the tuple reaches it, and `&t[i]` of a `var` is
/// a mutable pointer.
#[test]
fn a_tuple_element_is_a_place_at_comptime() {
    run_zig_both(
        r#"
fn f() u8 {
    var t: struct { u8, u8 } = .{ 1, 2 };
    const p = &t[0];
    p.* = 30;
    const q = &t;
    q[1] = 12;
    if (@TypeOf(&t[0]) != *u8) return 1;
    return t[0] + t[1];
}
pub fn main() u8 {
    const a = comptime f();
    if (a != 42) return a;
    return f();
}
"#,
        42,
    );
}

/// A comptime variable keeps the alignment it declares: a pointer to its
/// fields carries it, as at run time.
#[test]
fn a_comptime_variable_keeps_its_declared_alignment() {
    run_zig_both(
        r#"
fn f() u8 {
    const T = struct { u8, u32 };
    var val: T align(2) = .{ 1, 2 };
    if (@TypeOf(&val[0]) != *u8) return 1;
    if (@TypeOf(&val[1]) != *align(2) u32) return 2;
    var a: [4]u16 align(8) = .{ 1, 2, 3, 4 };
    if (@TypeOf(&a[1]) != *align(2) u16) return 3;
    if (@TypeOf(&a[0]) != *align(8) u16) return 4;
    return val[0] + @as(u8, @intCast(val[1])) + @as(u8, @intCast(a[3])) + 35;
}
pub fn main() u8 {
    const a = comptime f();
    if (a != 42) return a;
    return f();
}
"#,
        42,
    );
}

/// At comptime the active field of a union is a place, and an inactive
/// field of a packed or extern union reads and writes the bits it shares
/// with the active one.
#[test]
fn an_inactive_field_of_a_packed_or_extern_union_shares_its_bits_at_comptime() {
    run_zig_both(
        r#"
const Flags = packed struct(u4) { a: bool = true, b: bool = false, c: bool = false, d: bool = false };
const P = packed union { flags: Flags, bits: u4 };
const E = extern union { x: u32, y: u8 };
fn f() u8 {
    var p: P = .{ .flags = .{} };
    p.flags.b = true;
    if (p.bits != 3) return 1;
    p.bits = 12;
    if (p.flags.a or p.flags.b or !p.flags.c or !p.flags.d) return 2;
    const e = E{ .x = 0x55AAAA55 };
    if (e.y != 0x55) return 3;
    var u: union { a: struct { v: u8 }, b: u16 } = .{ .a = .{ .v = 1 } };
    u.a.v = 40;
    return u.a.v + @as(u8, p.bits) - 10;
}
pub fn main() u8 {
    const a = comptime f();
    if (a != 42) return a;
    return f();
}
"#,
        42,
    );
}

/// The peer type of three or more operands does not depend on their
/// order: pointers to arrays of different lengths join a many-item pointer.
#[test]
fn peer_resolution_does_not_depend_on_the_order_of_the_peers() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const m: [*:0]const u8 = "baz";
    if (@TypeOf("", "a", m) != [*:0]const u8) return 1;
    if (@TypeOf(m, "foo", "bar") != [*:0]const u8) return 2;
    if (@TypeOf("fo", "bar") != [:0]const u8) return 3;
    var a: u8 = 40;
    var b: u16 = 2;
    _ = .{ &a, &b };
    const x = @max(a, b, @as(u8, 1));
    if (@TypeOf(x) != u16) return 4;
    return @intCast(x + 2);
}
"#,
        42,
    );
}

/// Different-length array pointers join a later many-item pointer at each
/// kind of merge, including when it arrives through a labeled break.
#[test]
fn pointer_peers_resolve_over_every_exit() {
    run_zig_both(
        r#"
var a2 = [2]u8{1, 2};
var a3 = [3]u8{3, 4, 5};
var a1 = [1]u8{6};
fn get(s: u8) u8 {
    const mp: [*]u8 = &a1;
    const sw = switch (s) { 0 => &a2, 1 => &a3, else => mp };
    const labeled = pick: switch (s) { 0 => &a2, 1 => &a3, else => break :pick mp };
    const blk = value: {
        if (s == 0) break :value &a2;
        if (s == 1) break :value &a3;
        break :value mp;
    };
    const w = while (s < 2) {
        if (s == 0) break &a2;
        break &a3;
    } else mp;
    const f = for (0..1) |_| {
        if (s == 0) break &a2;
        if (s == 1) break &a3;
    } else mp;
    const e = outer: while (s < 2) {
        if (s == 0) break &a2;
        break &a3;
    } else break :outer mp;
    if (@TypeOf(sw) != [*]u8 or @TypeOf(labeled) != [*]u8 or @TypeOf(blk) != [*]u8 or
        @TypeOf(w) != [*]u8 or @TypeOf(f) != [*]u8 or @TypeOf(e) != [*]u8) return 0;
    return sw[0] + labeled[0] + blk[0] + w[0] + f[0] + e[0];
}
pub fn main() u8 {
    return get(0) + get(1) + get(2);
}
"#,
        60,
    );
}

/// `@compileLog` fails the build at its first call, with what each call
/// analyzed printed, once per call: a speculative evaluation that is taken
/// back prints nothing.
#[test]
fn compile_log_fails_the_build_with_what_it_printed() {
    let errs = compile_errors(
        r#"
const E = enum { a, b };
fn g(comptime T: type) void {
    @compileLog(T);
}
pub fn main() void {
    var r: u8 = 3;
    _ = &r;
    @compileLog(@TypeOf(1), 2 + 3);
    const x = comptime blk: {
        @compileLog(E.b, "hi", .{ 1, true });
        break :blk 5;
    };
    @compileLog(x, r);
    g(u16);
}
"#,
    );
    assert_eq!(errs.len(), 1, "{errs:?}");
    let want = "found compile log statement\n\nCompile Log Output:\n\
                @as(type, comptime_int), @as(comptime_int, 5)\n\
                @as(root.E, .b), @as(*const [2:0]u8, \"hi\"), \
                @as(struct { comptime comptime_int, comptime bool }, .{ 1, true })\n\
                @as(comptime_int, 5), @as(u8, [runtime value])\n\
                @as(type, u16)";
    assert_eq!(errs[0].message, want);
}

/// `@intFromFloat` takes a float, a `comptime_float` or a vector of floats.
#[test]
fn int_from_float_takes_a_float_operand() {
    let errs = compile_errors(
        r#"
fn runtime() u8 {
    var b = true;
    _ = &b;
    return @intFromFloat(b);
}
fn known() u8 {
    return comptime @intFromFloat(true);
}
pub fn main() u8 {
    return runtime() + known();
}
"#,
    );
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert!(
        errs.iter()
            .all(|e| e.message == "expected float type, found `bool`"),
        "{errs:?}"
    );
}

#[test]
fn typed_declarations_can_point_to_their_own_storage() {
    run_zig_both(
        r#"
const Node = struct {
    next: *const @This(),
    value: u8,

    const first: @This() = .{ .next = &second, .value = 20 };
    const second: @This() = .{ .next = &first, .value = 22 };
};
const Ring = struct {
    next: *@This(),
    value: u8,

    var root: @This() = .{ .next = &root, .value = 0 };
};
const Fixed = struct { data: [2]u8, at: *const u8 };
const fixed: Fixed = .{ .data = .{ 3, 4 }, .at = &fixed.data[1] };
const Mutable = struct { data: [2]u8, at: *u8 };
var mutable: Mutable = .{ .data = .{ 3, 4 }, .at = &mutable.data[1] };
comptime {
    if (Node.first.next.next != &Node.first) @compileError("identity");
    if (Node.second.next.value != 20) @compileError("value");
}
pub fn main() u8 {
    if (Node.first.next != &Node.second) return 1;
    if (Ring.root.next != &Ring.root) return 2;
    if (fixed.at.* != 4) return 3;
    mutable.at.* = 5;
    if (mutable.data[1] != 5) return 4;
    Ring.root.next.next.value = Node.first.value;
    return Ring.root.value + Node.first.next.value;
}
"#,
        42,
    );
}

#[test]
fn a_typed_declaration_cannot_read_its_own_initial_value() {
    for (init, msg) in [
        ("bad", "cyclic dependency"),
        ("(&bad).*", "unable to resolve comptime value"),
    ] {
        let src = alloc::format!("const bad: u8 = {init};\npub fn main() u8 {{ return bad; }}");
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(msg)),
            "{}",
            format_errors(&src, &errs)
        );
    }
}

#[test]
fn a_strong_constant_export_binds_the_extern_reference() {
    run_zig_both(
        r#"
const Values = struct { const answer: u8 = 40; };
const before: u8 = 1;
const after: u8 = 2;
comptime {
    @export(&before, .{ .name = "choice", .linkage = .weak });
    @export(&Values.answer, .{ .name = "choice" });
    @export(&after, .{ .name = "choice", .linkage = .weak });
    @export(&@as(u8, 2), .{ .name = "extra" });
}
pub fn main() u8 {
    if (&before == &Values.answer or &after == &Values.answer) return 1;
    return @extern(*const u8, .{ .name = "choice" }).* + @extern(*const u8, .{ .name = "extra" }).*;
}
"#,
        42,
    );
}

#[test]
fn an_export_needs_an_extern_type_and_a_unique_strong_name() {
    for (src, msg) in [
        (
            "fn f() u8 { return 1; } export const bad = f;",
            "unable to export type `fn () u8`",
        ),
        (
            r#"
const a: u8 = 1;
const b: u8 = 2;
comptime {
    @export(&a, .{ .name = "duplicate" });
    @export(&b, .{ .name = "duplicate" });
}
"#,
            "exported symbol collision: duplicate",
        ),
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter().any(|e| e.message == msg),
            "{}",
            format_errors(src, &errs)
        );
    }
}

#[test]
fn checking_an_argument_does_not_export_its_symbol_twice() {
    run_zig_both(
        r#"
var a: u8 = 41;
fn accept(expected: anytype, actual: @TypeOf(expected)) void {
    _ = actual;
}
pub fn main() u8 {
    accept({}, @export(&a, .{ .name = "answer" }));
    return @extern(*const u8, .{ .name = "answer" }).*;
}
"#,
        41,
    );
    let errs = compile_errors(
        r#"
var a: u8 = 1;
comptime {
    for (0..2) |_| @export(&a, .{ .name = "twice" });
}
"#,
    );
    assert!(
        errs.iter()
            .any(|e| e.message == "exported symbol collision: twice")
    );
}

#[test]
fn an_exported_function_alias_can_be_passed_by_value() {
    run_zig_both(
        r#"
fn implementation() callconv(.c) u8 { return 42; }
export const alias = implementation;
fn call(f: fn () callconv(.c) u8) u8 { return f(); }
pub fn main() u8 {
    return call(@extern(*const fn () callconv(.c) u8, .{ .name = "alias" }).*);
}
"#,
        42,
    );
}

#[test]
fn a_bounded_slice_of_an_integer_address_preserves_its_qualifiers() {
    run_zig_both(
        r#"
const ptr = @as([*]volatile u16, @ptrFromInt(4096))[3..9];
pub fn main() u8 {
    if (@TypeOf(ptr) != *volatile [6]u16) return 1;
    if (@intFromPtr(ptr) != 4102) return 2;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn a_container_can_appear_in_its_tag_type_or_a_function_pointer_field() {
    run_zig_both(
        r#"
const E = enum(E.Tag) {
    const Tag = u16;
    only = 42,
};
const S = struct {
    const Callback = ?*const fn (@This()) void;
    cb: Callback,
};
pub fn main() u8 {
    const cb: S.Callback = null;
    const s = S{ .cb = cb };
    if (s.cb != null or @sizeOf(E) != 2) return 1;
    var value: extern struct { tag: E } = undefined;
    value.tag = .only;
    const bits: *const u16 = @ptrCast(&value);
    return @intCast(bits.*);
}
"#,
        42,
    );
}

#[test]
fn a_singleton_enum_comparison_preserves_the_operands_effects() {
    run_zig_both(
        r#"
const E = enum { only };
fn make(p: *u8) E { p.* += 1; return .only; }
pub fn main() u8 {
    var n: u8 = 40;
    if (make(&n) != make(&n)) @compileError("unreachable");
    return n;
}
"#,
        42,
    );
}

#[test]
fn a_store_to_a_part_of_a_comptime_field_checks_its_value() {
    let src = r#"
const Item = struct { n: u8 };
const Fixed = struct {
    comptime a: [2]u8 = .{1, 2},
    comptime i: usize = 0,
    comptime item: Item = .{ .n = 42 },
};
pub fn main() u8 {
    var v: Fixed = .{};
    v.a[0] = 1;
    v.item.n = 42;
    v.a[v.i] = 1;
    @field(v.item, "n") = 42;
    return v.item.n;
}
"#;
    run_zig_both(src, 42);
    for part in [
        "v.a[0] = 1",
        "v.item.n = 42",
        "v.a[v.i] = 1",
        r#"@field(v.item, "n") = 42"#,
    ] {
        let bad = src.replace(part, &part.replace('=', "= 1 +"));
        let errs = compile_errors(&bad);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("does not match the default value")),
            "{}",
            format_errors(&bad, &errs)
        );
    }
    for (bad_part, want) in [
        ("v.a[2]", "index 2 outside array of length 2"),
        (r#"@field(v.item, "bad")"#, "no field named `bad`"),
    ] {
        let bad = src.replace("v.a[0]", bad_part);
        let errs = compile_errors(&bad);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{}",
            format_errors(&bad, &errs)
        );
    }
}

#[test]
fn an_inline_error_union_call_can_compare_comptime_variable_addresses() {
    run_zig_both(
        r#"
fn check(comptime T: type, x: T, y: T) !void {
    if (x != y) return error.Different;
}
inline fn compare(x: anytype, y: anytype) !void {
    return check(@TypeOf(x,y), x, y);
}
fn testPtr() !void {
    const S = struct { pad: void = {}, x: u8 };
    var item = S{ .x = 42 };
    const ptr: *S = @fieldParentPtr("pad", &item.pad);
    try compare(&item, ptr);
}
pub fn main() u8 {
    comptime testPtr() catch @compileError("unexpected");
    testPtr() catch return 1;
    return 42;
}
"#,
        42,
    );
}

/// A function or variable `@export` names is reached through an `extern`
/// declaration of that name.
#[test]
fn an_exported_symbol_is_reached_through_its_extern_declaration() {
    run_zig_both(
        r#"
fn internalAdd(a: u32, b: u32) callconv(.c) u32 {
    return a + b;
}
var counter: u32 = 40;
comptime {
    @export(&internalAdd, .{ .name = "exported_add" });
    @export(&counter, .{ .name = "exported_counter", .linkage = .strong });
}
extern fn exported_add(a: u32, b: u32) u32;
extern var exported_counter: u32;
pub fn main() u8 {
    exported_counter += 1;
    return @intCast(exported_add(exported_counter, counter - 40));
}
"#,
        42,
    );
}

/// A second `@export` of an exported function or variable adds a symbol
/// for the same definition, strong or weak as its `linkage` says; the
/// first name stays.
#[test]
fn a_second_export_name_is_a_further_symbol_for_the_definition() {
    const SRC: &str = r#"
export fn answer() u8 {
    return 41;
}
export var counter: u32 = 40;
comptime {
    @export(&answer, .{ .name = "answer_too" });
    @export(&counter, .{ .name = "counter_a" });
    @export(&counter, .{ .name = "counter_b", .linkage = .weak });
}
extern fn answer_too() u8;
extern var counter_a: u32;
extern var counter_b: u32;
pub fn main() u8 {
    counter_a += 1;
    if (counter != 41) return 1;
    return answer_too() + @as(u8, @intCast(counter_b - 40));
}
"#;
    run_zig_both(SRC, 42);
    #[cfg(all(
        feature = "linker",
        feature = "target-aarch64",
        feature = "target-x86_64"
    ))]
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(SRC, &opts).expect("compile failed");
        let nopts = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            ..crate::NativeOptions::default()
        };
        let bytes = crate::emit_native_with_options(&prog, target, nopts).expect("emit failed");
        let object = crate::parse_native_object(&bytes).expect("object");
        let at = |n: &str| {
            let s = (object.symbols.iter()).find(|s| s.name == n);
            let s = s.unwrap_or_else(|| panic!("{target:?}: no `{n}`"));
            (s.section, s.value, s.binding)
        };
        let (answer, counter) = (at("answer"), at("counter"));
        assert_eq!(at("answer_too"), answer, "{target:?}");
        assert_eq!(at("counter_a"), counter, "{target:?}");
        let weak = at("counter_b");
        assert_eq!((weak.0, weak.1), (counter.0, counter.1), "{target:?}");
        assert_ne!(weak.2, counter.2, "{target:?}: `counter_b` is not weak");
    }
}

/// `@export` and `linksection` set a symbol's visibility and section, and
/// `.linkage = .weak` its binding, in the object of each target; a further
/// name of a definition is in its section.
#[test]
#[cfg(all(
    feature = "linker",
    feature = "target-aarch64",
    feature = "target-x86_64"
))]
fn export_options_set_the_visibility_and_section() {
    const SRC: &str = r#"
fn f() callconv(.c) c_int {
    return 1;
}
fn g() callconv(.c) c_int {
    return 2;
}
var d: c_int = 4;
var e: c_int = 5;
var hit: u8 = 0;
fn init() callconv(.c) void {
    hit = 42;
}
export const init_ptr: *const fn () callconv(.c) void linksection(".init_array") = &init;
export fn first() linksection(".text.first") void {}
export var ls: u32 linksection("__DATA,lsec") = 6;
export fn lf() linksection("__TEXT,lftext") callconv(.c) c_int {
    return 7;
}
comptime {
    @export(&f, .{ .name = "hid", .visibility = .hidden });
    @export(&g, .{ .name = "tsec", .section = "__TEXT,mytext", .visibility = .protected });
    @export(&d, .{ .name = "sec", .section = "__DATA,mysec" });
    @export(&d, .{ .name = "sec2" });
    @export(&e, .{ .name = "wk", .linkage = .weak, .visibility = .hidden });
}
"#;
    for target in [
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::MacOSAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(SRC, &opts).expect("compile failed");
        let nopts = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            ..crate::NativeOptions::default()
        };
        let bytes = crate::emit_native_with_options(&prog, target, nopts).expect("emit failed");
        let object = crate::parse_native_object(&bytes).expect("object");
        let at = |n: &str| {
            let s = (object.symbols.iter()).find(|s| s.name == n);
            let s = s.unwrap_or_else(|| panic!("{target:?}: no `{n}`"));
            let sec = s
                .input_section
                .map(|i| object.sections[i as usize].name.as_str());
            (sec.unwrap_or(""), s.binding, s.visibility)
        };
        let (global, weak) = (1, 2);
        let (default, hidden, protected) = (0, 2, 3);
        let text = at("hid").0;
        assert_eq!(at("hid"), (text, global, hidden), "{target:?}");
        assert_eq!(
            at("tsec"),
            ("__TEXT,mytext", global, protected),
            "{target:?}"
        );
        assert_eq!(at("sec").0, "__DATA,mysec", "{target:?}");
        assert_eq!(at("sec2").0, "__DATA,mysec", "{target:?}");
        assert_eq!(at("wk").1..=at("wk").2, weak..=hidden, "{target:?}");
        assert_eq!(at("ls"), ("__DATA,lsec", global, default), "{target:?}");
        assert_eq!(at("lf"), ("__TEXT,lftext", global, default), "{target:?}");
        assert_eq!(at("init_ptr").0, ".init_array", "{target:?}");
        assert_eq!(at("first").0, ".text.first", "{target:?}");
    }
}

/// On Mach-O a section name with a comma is a section specifier, which
/// must name a segment, a section, and a known type; ELF takes the name as
/// it is.
#[test]
fn a_mach_o_section_of_export_is_a_valid_specifier() {
    let src = "var d: u32 = 1;\ncomptime {\n    @export(&d, .{ .name = \"s\", .section = \"__DATA,x,bogus\" });\n}\n";
    let mac = CompileOptions::default().with_target(Target::MacOSAarch64);
    let errs = compile_source_with_options(src, &mac).expect_err("refused");
    let want = "mach-o section specifier uses an unknown section type";
    assert!(errs.iter().any(|e| e.message == want), "{errs:?}");
    let linux = CompileOptions::default().with_target(Target::LinuxX64);
    assert!(compile_source_with_options(src, &linux).is_ok());
}

/// `@wasmMemorySize` and `@wasmMemoryGrow` exist only on WebAssembly and
/// take a comptime-known memory index, and like `@frameAddress` they have
/// no comptime value, as Zig's Sema requires.
#[test]
fn wasm_memory_builtins_need_a_wasm_target_and_a_comptime_index() {
    let wasm = CompileOptions::default().with_target(Target::Wasm32Wasi);
    let linux = CompileOptions::default().with_target(Target::LinuxX64);
    let first = |src: &str, o: &CompileOptions| {
        let errs = compile_source_with_options(src, o).expect_err("refused");
        assert_eq!(errs.len(), 1, "{errs:?}");
        let note = errs[0].notes.first().map(|n| n.message.clone());
        (errs[0].message.clone(), note)
    };
    let not_wasm = |name: &str, arch: &str| {
        format!(
            "builtin @{name} is available when targeting WebAssembly; targeted CPU architecture \
             is {arch}"
        )
    };
    let grow = "pub fn main() u8 {\n    return if (@wasmMemoryGrow(0, 1) >= 0) 0 else 1;\n}\n";
    let size = "pub fn main() u8 {\n    return @intCast(@wasmMemorySize(0));\n}\n";
    for target in Target::ALL {
        let opts = CompileOptions::default().with_target(target);
        if target.is_wasm() {
            compile_source_with_options(grow, &opts).expect("grow");
            compile_source_with_options(size, &opts).expect("size");
        } else {
            let arch = if target.is_aarch64() {
                "aarch64"
            } else {
                "x86_64"
            };
            assert_eq!(first(grow, &opts).0, not_wasm("wasmMemoryGrow", arch));
            assert_eq!(first(size, &opts).0, not_wasm("wasmMemorySize", arch));
        }
    }
    let signed = "var d: i32 = 1;\npub fn main() void { _ = @wasmMemoryGrow(0, d); }\n";
    assert_eq!(first(signed, &wasm).0, "expected type `usize`, found `i32`");
    let index = "pub fn main() u8 {\n    var i: u32 = 0;\n    _ = &i;\n    return @intCast(@wasmMemorySize(i));\n}\n";
    for o in [&wasm, &linux] {
        let want = (
            "unable to resolve comptime value",
            "wasm memory index must be comptime-known",
        );
        let (msg, note) = first(index, o);
        assert_eq!((msg.as_str(), note.as_deref()), (want.0, Some(want.1)));
    }
    for (src, o) in [
        ("@wasmMemorySize(0)", &wasm),
        ("@wasmMemoryGrow(0, 1)", &wasm),
        ("@frameAddress()", &linux),
    ] {
        let src = format!(
            "pub fn main() u8 {{\n    const x = comptime {src};\n    return @intCast(x);\n}}\n"
        );
        assert_eq!(
            first(&src, o).0,
            "unable to evaluate comptime expression",
            "{src}"
        );
    }
}

/// `@extern` gives a pointer to the variable or function its options
/// name: one this program defines, the same object for each use of a
/// name, and an optional pointer for a weak symbol.
#[test]
fn extern_points_to_the_symbol_its_options_name() {
    run_zig_both(
        r#"
export var gg: u32 = 40;
fn f() callconv(.c) c_int {
    return 9;
}
comptime {
    @export(&f, .{ .name = "hid", .visibility = .hidden });
}
const p = @extern(*u32, .{ .name = "gg" });
pub fn main() u8 {
    const q = @extern(*u32, .{ .name = "gg", .visibility = .hidden });
    const c = comptime @extern(*const u32, .{ .name = "gg" });
    const g = @extern(*const fn () callconv(.c) c_int, .{ .name = "hid" });
    const w = @extern(*u32, .{ .name = "gg", .linkage = .weak });
    if (@TypeOf(w) != ?*u32) return 1;
    p.* += 1;
    if (q.* != 41 or c.* != 41 or (w orelse return 2).* != 41) return 3;
    if (p != @extern(*u32, .{ .name = "gg" })) return 4;
    return @intCast(gg + @as(u32, @intCast(g())) - 8);
}
"#,
        42,
    );
}

/// The address of a weak symbol defined elsewhere is null when no
/// definition is linked, so `if`, `orelse`, `.?`, and `== null` test it at
/// run time: in an optional, a C pointer, a pointer that allows zero, a
/// stored copy, and a comptime parameter.
#[test]
fn a_weak_extern_symbol_is_tested_for_null_at_run_time() {
    run_zig_both(
        r#"
const w = @extern(*u32, .{ .name = "absent_w", .linkage = .weak });
const wf = @extern(*const fn () callconv(.c) c_int, .{ .name = "absent_f", .linkage = .weak });
const c = @extern([*c]u32, .{ .name = "absent_c", .linkage = .weak });
const z = @extern(*allowzero u32, .{ .name = "absent_z", .linkage = .weak });
const held = .{ .p = w, .q = c };
const all = [_]?*u32{ w, w };
export var here: u32 = 3;
fn isSet(comptime p: ?*u32) bool {
    return if (p) |_| true else false;
}
pub fn main() u8 {
    const h = @extern(*u32, .{ .name = "here", .linkage = .weak });
    const hc = @extern([*c]u32, .{ .name = "here", .linkage = .weak });
    const hz = @extern(*allowzero u32, .{ .name = "here", .linkage = .weak });
    if (w) |p| return @intCast(p.*);
    if (wf != null) return 2;
    if ((w orelse &here) != &here) return 3;
    if (h == null or hc == null or held.p != null or held.q != null) return 4;
    if (c != null or !(c == null) or @intFromPtr(z) != 0 or @intFromPtr(hz) == 0) return 5;
    if ((c orelse hc) != hc or isSet(w)) return 6;
    inline for (all) |p| {
        if (p != null) return 8;
    }
    return @intCast(h.?.* + hc.* + 1);
}
"#,
        7,
    );
}

/// Comptime decides neither whether a weak external symbol's address is
/// null nor what a thread-local variable's address is.
#[test]
fn comptime_knows_no_weak_null_state_or_threadlocal_address() {
    for (decl, used) in [
        ("const known = w != null;", "_ = known;"),
        ("const p = w orelse unreachable;", "_ = p;"),
        ("comptime {\n    if (w) |_| {}\n}", ""),
        ("comptime {\n    if (w == null) {}\n}", ""),
        ("comptime {\n    @export(&tl, .{ .name = \"tl2\" });\n}", ""),
    ] {
        let src = format!(
            "const w = @extern(*u32, .{{ .name = \"absent_w\", .linkage = .weak }});\n\
             threadlocal var tl: u32 = 5;\n{decl}\npub fn main() void {{\n    {used}\n}}\n"
        );
        let errs = compile_errors(&src);
        assert_eq!(errs.len(), 1, "{decl}: {errs:?}");
        assert_eq!(
            errs[0].message, "unable to resolve comptime value",
            "{decl}"
        );
    }
    let src =
        "threadlocal var tl: u32 = 5;\ncomptime {\n    @export(&tl, .{ .name = \"tl2\" });\n}\n";
    let errs = compile_errors(src);
    let note = errs[0].notes.first().map(|n| n.message.as_str());
    assert_eq!(note, Some("export target must be comptime-known"));
}

/// `@extern` refuses what Zig's `zirBuiltinExtern` refuses: a type that
/// is no pointer or not extern compatible, and options no symbol can have.
#[test]
fn extern_refuses_a_type_or_options_no_symbol_can_have() {
    for (body, want) in [
        (
            "_ = @extern(u32, .{ .name = \"x\" });",
            "expected (optional) pointer",
        ),
        (
            "_ = @extern([]u32, .{ .name = \"x\" });",
            "expected (optional) pointer",
        ),
        (
            "_ = @extern(*fn () callconv(.c) void, .{ .name = \"x\" });",
            "extern symbol cannot have type `*fn () callconv(.c) void`",
        ),
        (
            "_ = @extern(*[]u8, .{ .name = \"x\" });",
            "extern symbol cannot have type `*[]u8`",
        ),
        (
            "_ = @extern(*const fn () void, .{ .name = \"x\" });",
            "extern symbol cannot have type `*const fn () void`",
        ),
        (
            "_ = @extern(*u32, .{ .name = \"\" });",
            "extern symbol name cannot be empty",
        ),
        (
            "_ = @extern(*u32, .{ .name = \"x\", .library_name = \"\" });",
            "library name cannot be empty",
        ),
        (
            "_ = @extern(*u32, .{ .name = \"x\", .linkage = .link_once });",
            "enum `std.builtin.GlobalLinkage` has no member named `link_once`",
        ),
        (
            "_ = @extern(*u32, .{ .name = \"x\", .relocation = .pcrel });",
            "cannot require a pc-relative relocation to a symbol with default visibility",
        ),
        (
            "_ = @extern(*u32, .{ .name = \"x\", .decoration = .{ .location = 0 } });",
            "`location` decoration requires `input` or `output` address space",
        ),
        (
            "var n: []const u8 = \"x\";\n    _ = &n;\n    _ = @extern(*u32, .{ .name = n });",
            "unable to resolve comptime value",
        ),
        (
            "_ = @extern(*u32, .{ .nam = \"x\" });",
            "no field named `nam` in struct `std.builtin.ExternOptions`",
        ),
        (
            "_ = @extern(*u32, \"x\");",
            "expected type `std.builtin.ExternOptions`",
        ),
    ] {
        let src = format!("pub fn main() void {{\n    {body}\n}}\n");
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
        assert_eq!(errs.len(), 1, "{body}: {errs:?}");
    }
    let ok = "pub fn main() void {\n    _ = @extern(*u32, .{ .name = \"x\", .relocation = .pcrel, .visibility = .hidden });\n}\n";
    assert!(compile_source(ok).is_ok());
}

/// An exported `main` is the program's entry point, as the C runtime calls
/// it.
#[test]
fn an_exported_main_is_the_entry_point() {
    run_zig_both(
        r#"
export fn main() c_int {
    return 42;
}
"#,
        42,
    );
}

/// A labeled switch on a runtime operand gives the values its `break`s
/// give, when every prong breaks or continues.
#[test]
fn a_runtime_labeled_switch_gives_its_break_values() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: u32 = 6;
    _ = &x;
    const b = s: switch (x) {
        0...4 => break :s false,
        6 => continue :s 7,
        7 => break :s true,
        else => break :s false,
    };
    const n = s: switch (x) {
        6 => continue :s 8,
        8 => break :s @as(u8, 40),
        else => break :s 1,
    };
    return if (b) n + 2 else 1;
}
"#,
        42,
    );
}

/// Each `break` of a runtime labeled switch is coerced to the peer type of
/// all of them, not of the ones before it: a tuple with a comptime field
/// joins a tuple of runtime fields.
#[test]
fn a_labeled_switch_coerces_each_break_to_the_peer_type() {
    run_zig_both(
        r#"
noinline fn split(k: u8, line: u32, names: []const u8) u32 {
    const t = blk: switch (k) {
        0 => break :blk .{ line, &.{} },
        else => break :blk .{ line + 1, names },
    };
    return t[0] + @as(u32, @intCast(t[1].len));
}
noinline fn widen(k: u8) u32 {
    const v = blk: switch (k) {
        0 => break :blk @as(u8, 200),
        else => break :blk @as(u32, 70000),
    };
    return v;
}
pub fn main() u8 {
    var junk: [64]u8 = @splat(0xff);
    _ = &junk;
    if (split(0, 5, "ab") != 5 or split(1, 5, "ab") != 8) return 1;
    if (widen(0) != 200 or widen(1) != 70000) return 2;
    return 42;
}
"#,
        42,
    );
}

/// A declaration whose initializer does not complete ends its block: what
/// follows is not analyzed, as after a `noreturn` expression statement.
#[test]
fn a_declaration_whose_initializer_returns_ends_the_block() {
    run_zig_both(
        r#"
const Options = struct {
    const hook: ?*const fn () u8 = null;
};
fn get() u8 {
    const f = Options.hook orelse return 40;
    return f();
}
fn unwrap(x: ?u8) u8 {
    const v = x orelse return 2;
    return v;
}
pub fn main() u8 {
    return get() + unwrap(null);
}
"#,
        42,
    );
}

/// A `return` whose operand cannot be an error by its form, such as an
/// initializer, runs no `errdefer`, which is then not analyzed; Zig's
/// `nodeMayEvalToError`.
#[test]
fn a_return_that_cannot_be_an_error_runs_no_errdefer() {
    run_zig_both(
        r#"
const R = struct { a: u8, b: ?u8 };
fn make(x: u8) error{Bad}!R {
    if (x == 0) return error.Bad;
    errdefer comptime unreachable;
    return .{ .a = x, .b = if (x == 1) 2 else null };
}
pub fn main() u8 {
    var one: u8 = 1;
    _ = &one;
    const r = make(one) catch return 1;
    return r.a + r.b.? + 39;
}
"#,
        42,
    );
}

/// `@truncate` of a `comptime_int` of any width is evaluated at comptime.
#[test]
fn truncate_of_a_wide_comptime_int_is_comptime() {
    run_zig_both(
        r#"
fn mix(comptime bits: u16, input: u64) u64 {
    const Uint = @Int(.unsigned, bits);
    const mult: Uint = @truncate(0xfac2e27ed2036860a062b5f264d80a512b00aa459b448bf1eca24d41c96f59e5b);
    return @as(Uint, @truncate(input)) *% mult;
}
pub fn main() u8 {
    var one: u64 = 1;
    _ = &one;
    if (mix(64, one) != 0x1eca24d41c96f59e5b & 0xffff_ffff_ffff_ffff) return 1;
    if (mix(8, one) != 0x5b) return 2;
    return 42;
}
"#,
        42,
    );
}

/// The amount of `<<` and `>>` has the result type `Log2Int` of the left
/// operand's type, elementwise for a vector, so `@splat` takes it.
#[test]
fn a_shift_amount_takes_the_log2_type_of_the_operand() {
    run_zig_both(
        r#"
fn rotl(x: @Vector(2, u8), r: u3) @Vector(2, u8) {
    return (x << @splat(r)) | (x >> @splat(1 +% ~r));
}
pub fn main() u8 {
    var v: @Vector(2, u8) = .{ 0x81, 0x03 };
    _ = &v;
    const w = rotl(v, 1);
    if (w[0] != 0x03 or w[1] != 0x06) return 1;
    var n: u32 = 1;
    _ = &n;
    if (n << @intCast(n + 3) != 16) return 2;
    return 42;
}
"#,
        42,
    );
}

/// With error return traces off, `@errorReturnTrace()` is a null
/// `?*std.builtin.StackTrace`.
#[test]
fn error_return_trace_is_null_without_tracing() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    const t: ?*std.builtin.StackTrace = @errorReturnTrace();
    return if (t == null) 42 else 1;
}
"#,
        42,
    );
}

/// A field's default value takes the field's type: a function becomes a
/// pointer to it, in a local, a global and the target of `&.{...}`.
#[test]
fn a_function_default_of_a_pointer_field_is_its_address() {
    run_zig_both(
        r#"
fn dflt() u8 {
    return 2;
}
fn drain() u8 {
    return 40;
}
const VTable = struct { drain: *const fn () u8, flush: *const fn () u8 = dflt };
const Writer = struct { vtable: *const VTable };
fn initInterface() Writer {
    return .{ .vtable = &.{ .drain = drain } };
}
const T = struct {
    w: Writer = initInterface(),
    const init: T = .{};
};
var inst: T = .init;
pub fn main() u8 {
    var local: VTable = .{ .drain = drain };
    _ = &local;
    if (local.flush() != 2) return 1;
    return inst.w.vtable.drain() + inst.w.vtable.flush();
}
"#,
        42,
    );
}

/// `@intFromPtr` is comptime-known only for an address given as an integer:
/// a function's or a variable's address is not folded.
#[test]
fn int_from_ptr_of_a_symbol_is_not_comptime() {
    run_zig_both(
        r#"
fn f() u8 {
    return 2;
}
const S = struct { p: *const fn () u8 };
var gv: S = .{ .p = f };
var gi: u32 = 5;
pub fn main() u8 {
    if (@intFromPtr(gv.p) == 0) return 1;
    if (@intFromPtr(&gi) == 0) return 2;
    if (@intFromPtr(&f) == 0) return 3;
    if (comptime @intFromPtr(@as(*u8, @ptrFromInt(0x1000))) != 0x1000) return 4;
    return 42;
}
"#,
        42,
    );
}

/// A labeled block's `break` operand takes the block's result type at
/// comptime too, so a decl literal in it resolves.
#[test]
fn a_comptime_break_operand_takes_the_block_result_type() {
    run_zig_both(
        r#"
const Counter = struct {
    n: u8,
    fn init(n: u8) Counter {
        return .{ .n = n };
    }
};
const State = struct {
    a: Counter,
    b: u8,
    const initial: State = blk: {
        const k = 2;
        break :blk .{ .a = .init(40), .b = k };
    };
};
var state: State = .initial;
pub fn main() u8 {
    return state.a.n + state.b;
}
"#,
        42,
    );
}

/// An enum literal names a declaration of a struct, or a tag or declaration
/// of an enum or union; one that names none is an error, not a zero.
#[test]
fn an_enum_literal_naming_no_member_is_an_error() {
    let errs = compile_errors(
        r#"
const S = struct {
    a: u32,
    const zero: S = .{ .a = 0 };
};
const E = enum { a, b };
const U = union(enum) { x: u8, y };
var g: S = .missing;
fn en() void {
    var e: E = .c;
    _ = &e;
}
fn un() void {
    var u: U = .z;
    _ = &u;
}
pub fn main() u8 {
    en();
    un();
    return @intCast(g.a);
}
"#,
    );
    let msgs: Vec<&str> = errs.iter().map(|e| e.message.as_str()).collect();
    for want in [
        "struct `root.S` has no member named `missing`",
        "enum `root.E` has no member named `c`",
        "union `root.U` has no member named `z`",
    ] {
        assert!(msgs.contains(&want), "{msgs:?}");
    }
}

/// A dependency cycle is reported at the declaration, in its own file, when
/// the use that closes it is in another.
#[test]
fn a_dependency_cycle_is_reported_at_the_declaration() {
    let root =
        "const b = @import(\"b\");\npub const Y: u8 = b.X;\npub fn main() u8 {\n    return Y;\n}\n";
    let mut graph = root_graph(root).expect("parse the root");
    let src = "pub const X: u8 = @import(\"root\").Y;\n";
    let b = add_module(&mut graph, "b", "b.zig", src, parse(src).expect("parse b"));
    add_dep(&mut graph, FileId(0), "b", b);
    let errs = compile_graph(graph, &CompileOptions::default()).expect_err("a cycle");
    let e = (errs.iter())
        .find(|e| e.message.contains("cyclic dependency"))
        .expect("the cycle is reported");
    assert_eq!(e.file.as_deref(), Some("<zig>"), "{}", e.message);
    assert!(
        root[e.span.start as usize..].starts_with("pub const Y"),
        "{:?}",
        e.span
    );
}

/// A container's variable is assigned through its type before anything
/// else lays the container out.
#[test]
fn a_container_variable_is_assigned_through_its_local_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const Small = packed struct(u16) {
        val: u8 = 0,
        lo: u4 = 0,
        hi: u4 = 0,
        var p: @This() = undefined;
    };
    Small.p = .{ .val = 0x12, .lo = 3, .hi = 4 };
    return Small.p.val + Small.p.lo + Small.p.hi + 17;
}
"#,
        42,
    );
}

/// A file's fields are resolved when its layout is needed, not when it is
/// imported, so a field may name a declaration that is still resolving in
/// the importing file.
#[test]
fn a_file_struct_field_may_name_its_importer_declaration() {
    let mut graph =
        root_graph("const m = @import(\"b\");\npub fn main() u8 {\n    return m.B.x;\n}\n")
            .expect("parse the root");
    let src = "pub const B = @import(\"c\");\n";
    let b = add_module(&mut graph, "b", "b.zig", src, parse(src).expect("parse b"));
    let src = "const B = @import(\"b\").B;\nf: ?*B,\npub const x: u8 = 42;\n";
    let c = add_module(&mut graph, "c", "c.zig", src, parse(src).expect("parse c"));
    for (from, name, to) in [(FileId(0), "b", b), (b, "c", c), (c, "b", b)] {
        add_dep(&mut graph, from, name, to);
    }
    let prog = compile_graph(graph, &CompileOptions::default()).unwrap_or_else(|e| {
        panic!(
            "compile failed: {:?}",
            e.iter().map(|e| &e.message).collect::<Vec<_>>()
        );
    });
    assert_eq!(vm(prog).run().expect("VM failed"), 42);
}

/// A container's tag type may name one of its own declarations, and the
/// union is laid out with that tag.
#[test]
fn a_union_tag_type_may_name_its_own_declaration() {
    run_zig_both(
        r#"
const U = union(@This().Tag) {
    a: u8,
    b: u16,
    pub const Tag = enum(u8) { a, b };
};
pub fn main() u8 {
    var u: U = .{ .b = 5 };
    _ = &u;
    return @as(u8, @intFromEnum(@as(U.Tag, u))) + @as(u8, @sizeOf(U)) * 10;
}
"#,
        41,
    );
}

/// The numeric casts take their destination from the result type without
/// its error union and optional, as Zig's `resolveDestType` does.
#[test]
fn a_cast_takes_the_payload_of_an_optional_result_type() {
    run_zig_both(
        r#"
const Index = packed struct(u32) { slot: u8, gen: u24 };
fn get(x: u32) ?Index {
    return if (x != 0) @bitCast(x) else null;
}
fn get2(x: u32) error{E}!?Index {
    return @bitCast(x);
}
fn small(x: u32) ?u8 {
    return @intCast(x);
}
pub fn main() u8 {
    const i = get(0x0000_0329).?;
    const j = (get2(0x0000_0100) catch unreachable).?;
    return i.slot + @as(u8, @intCast(i.gen)) + @as(u8, @intCast(j.gen)) - 4 + small(1).?;
}
"#,
        42,
    );
}

/// At comptime, a pointer to an array taken by slicing dereferences to that
/// array.
#[test]
fn a_comptime_sliced_array_pointer_dereferences_to_the_array() {
    run_zig_both(
        r#"
fn readInt(buffer: *const [8]u8) u64 {
    const v: u64 = @bitCast(buffer.*);
    return v + @sizeOf(@TypeOf(buffer.*)) - 8;
}
fn init(key: *const [16]u8) u64 {
    return readInt(key[0..8]) +% readInt(key[8..16]);
}
const h: u64 = init(&.{ 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0 });
pub fn main() u8 {
    return @intCast(h + 39);
}
"#,
        42,
    );
}

/// `comptime if (c) break;` in an inline loop leaves the loop when `c`.
#[test]
fn a_comptime_if_may_break_an_inline_loop() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var n: u8 = 0;
    inline for (0..4) |j| {
        const x = 8 / (1 << j);
        comptime if (x < 4) break;
        n += 1;
    }
    inline for (0..4) |j| {
        comptime if (j == 1) continue;
        n += 10;
    }
    inline for (0..3) |j| {
        comptime if (j != 1) {} else break;
        n += 1;
    }
    return n;
}
"#,
        33,
    );
}

/// With Zig's own `std`, `builtin.output_mode` and `builtin.link_mode` give
/// what the build makes, as Zig resolves them for a build linking libc.
#[test]
fn the_upstream_builtin_gives_the_output_and_link_modes() {
    let root = "const builtin = @import(\"builtin\");\npub fn main() u8 {\n    return @as(u8, @intFromEnum(builtin.output_mode)) * 10 + @intFromEnum(builtin.link_mode);\n}\n";
    let std = "pub const lang = struct {\n    pub const OutputMode = enum { Exe, Lib, Obj };\n    pub const LinkMode = enum { static, dynamic };\n};\n";
    for (mode, expected) in [
        (OutputMode::Exe, 1),
        (OutputMode::Obj, 20),
        (OutputMode::StaticLib, 10),
        (OutputMode::DynamicLib, 11),
    ] {
        let mut graph = root_graph(root).expect("parse the root");
        let ast = parse(std).expect("parse std");
        add_module(&mut graph, "std", "std.zig", std, ast);
        let opts = CompileOptions::default()
            .with_stdlib(false)
            .with_upstream_std(true)
            .with_output_mode(mode);
        let prog = compile_graph(graph, &opts).unwrap_or_else(|e| {
            panic!(
                "compile failed: {:?}",
                e.iter().map(|e| &e.message).collect::<Vec<_>>()
            );
        });
        assert_eq!(vm(prog).run().expect("VM failed"), expected, "{mode:?}");
    }
}

/// With Zig's own `std`, `@panic` and the safety checks of a root that
/// declares no `panic` call the functions of `std.builtin.panic`, which
/// `std` defines, as in Zig.
#[test]
fn the_upstream_std_panic_handles_a_root_without_one() {
    let fns = [
        ("call", "msg: []const u8, ra: ?usize"),
        (
            "sentinelMismatch",
            "expected: anytype, found: @TypeOf(expected)",
        ),
        ("unwrapError", "err: anyerror"),
        ("outOfBounds", "index: usize, len: usize"),
        ("startGreaterThanEnd", "start: usize, end: usize"),
        (
            "inactiveUnionField",
            "active: anytype, accessed: @TypeOf(active)",
        ),
        ("sliceCastLenRemainder", "src_len: usize"),
    ];
    let nullary = [
        "reachedUnreachable",
        "unwrapNull",
        "castToNull",
        "incorrectAlignment",
        "invalidErrorCode",
        "integerOutOfBounds",
        "integerOverflow",
        "shlOverflow",
        "shrOverflow",
        "divideByZero",
        "exactDivisionRemainder",
        "integerPartOutOfBounds",
        "corruptSwitch",
        "shiftRhsTooBig",
        "invalidEnumValue",
        "forLenMismatch",
        "copyLenMismatch",
        "memcpyAlias",
        "noreturnReturned",
    ];
    let mut handlers = String::new();
    let all = fns.iter().copied().chain(nullary.iter().map(|&n| (n, "")));
    for (i, (name, params)) in all.enumerate() {
        let discards: String = (params.split(", ").filter(|p| !p.is_empty()))
            .map(|p| p.split(':').next().unwrap())
            .filter(|n| !params.contains(&format!("@TypeOf({n})")))
            .map(|n| format!("_ = &{n}; "))
            .collect();
        handlers += &format!(
            "        pub fn {name}({params}) noreturn {{ {discards}exit({}); }}\n",
            10 + i
        );
    }
    let std = format!(
        "pub const builtin = lang;\npub const lang = struct {{\n    pub const panic = struct {{\n{handlers}    }};\n}};\nextern \"c\" fn exit(code: c_int) noreturn;\n"
    );
    let overflow = 10 + fns.len() + 6;
    for (body, expected) in [
        ("    @panic(\"abcd\");", 10),
        (
            "    var x: u8 = 200;\n    _ = &x;\n    return x * 2;",
            overflow as i64,
        ),
    ] {
        let root = format!("pub fn main() u8 {{\n{body}\n}}\n");
        let mut graph = root_graph(&root).expect("parse the root");
        let ast = parse(&std).expect("parse std");
        add_module(&mut graph, "std", "std.zig", &std, ast);
        let opts = CompileOptions::default()
            .with_stdlib(false)
            .with_upstream_std(true)
            .with_build_mode(BuildMode::Debug);
        let prog = compile_graph(graph, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(&root, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), expected, "{body}");
    }
}

/// With a test runner as `root`, as `zig test` arranges it, the runner's
/// `main` is the entry point and `builtin.test_functions` lists the main
/// module's tests under the names Zig gives them; a filter matches those
/// names and does not drop an unnamed test.
#[test]
fn a_test_runner_root_runs_the_main_module_tests() {
    let runner = r#"
const builtin = @import("builtin");
pub fn main() u8 {
    var rc: u8 = 0;
    for (builtin.test_functions) |t| {
        if (t.func()) |_| {} else |_| rc += 100;
        rc += @intCast(t.name.len);
    }
    return rc;
}
"#;
    let user = r#"
test "a" {}
test "bb" { return error.X; }
test {}
fn f() void {}
test f {}
"#;
    for (filter, expected) in [(None, 137), (Some("decltest"), 20)] {
        let mut graph = root_graph(runner).expect("parse the runner");
        let main = FileId(graph.files.len() as u32);
        graph.files.push(SourceFile {
            name: "root".into(),
            path: "t.zig".into(),
            sub_path: "t.zig".into(),
            ast: parse(user).expect("parse the tests"),
            line_map: LineMap::new(user),
        });
        graph.main_module = Some(main);
        let opts = CompileOptions::default()
            .with_test_mode(true)
            .with_test_filter(filter.map(String::from));
        let prog = compile_graph(graph, &opts).unwrap_or_else(|e| {
            panic!("test runner compile failed:\n{}", format_errors(user, &e));
        });
        assert_eq!(vm(prog.clone()).run().expect("VM failed"), expected);
        #[cfg(feature = "std")]
        assert_eq!(
            i64::from(jit_run(&prog, &[]).expect("JIT failed")),
            expected
        );
    }
}

#[test]
#[cfg(feature = "linker")]
fn a_packed_struct_wider_than_64_bits_keeps_each_field_in_its_bits() {
    run_zig_both(
        r#"
const W = packed struct { lo: u60, mid: u9, hi: u59 };
const X = packed struct { a: u3, big: u100, s: i20, f: f80 };
pub fn main() u8 {
    var w: W = .{ .lo = 1, .mid = 300, .hi = (1 << 58) + 5 };
    w.mid += 1;
    w.hi -= 1;
    var x: X = .{ .a = 5, .big = (1 << 99) | 12345, .s = -7, .f = 2.5 };
    x.big += 1;
    x.s -= 1;
    x.f *= 2;
    if (w.lo != 1 or w.mid != 301 or w.hi != (1 << 58) + 4) return 1;
    if (x.a != 5 or x.big != (1 << 99) | 12346 or x.s != -8 or x.f != 5) return 2;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn a_packed_pointer_relocation_requires_a_byte_boundary() {
    for src in [
        r#"
var byte: u8 = 7;
const P = packed struct { tag: u1, p: *u8 };
var g: P = .{ .tag = 1, .p = &byte };
pub fn main() u8 { return g.p.*; }
"#,
        r#"
const P = packed struct { tag: u3, p: ?*const u8 };
const Inner = packed struct { value: P };
var g: Inner = .{ .value = .{ .tag = 7, .p = &@as(u8, 7) } };
pub fn main() u8 { return g.value.p.?.*; }
"#,
    ] {
        let errs = compile_errors(src);
        let msg = "a pointer relocation in a packed value must start on a byte boundary";
        assert!(
            errs.iter().any(|e| e.message == msg),
            "{}",
            format_errors(src, &errs)
        );
    }
}

#[test]
fn a_comptime_bitcast_cannot_read_a_packed_symbolic_address() {
    for tag in ["u1", "u8"] {
        let src = alloc::format!(
            r#"
var byte: u8 = 7;
const P = packed struct {{ tag: {tag}, p: *u8 }};
const val = P{{ .tag = 1, .p = &byte }};
var g: @Int(.unsigned, @bitSizeOf(P)) = @bitCast(val);
pub fn main() u8 {{ return @truncate(g); }}
"#
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter()
                .any(|e| e.message == "unable to resolve comptime value"),
            "{}",
            format_errors(&src, &errs)
        );
    }
}

#[test]
fn a_packed_pointer_uses_its_offset_in_the_enclosing_global() {
    run_zig_both(
        r#"
var byte: u8 = 42;
const Inner = packed struct { tag: u7, p: *u8 };
const Outer = packed struct { flag: u1, value: Inner };
var other: u8 = 1;
var pair: [2]Outer = .{
    .{ .flag = 0, .value = .{ .tag = 6, .p = &other } },
    .{ .flag = 1, .value = .{ .tag = 7, .p = &byte } },
};
const P = packed struct { tag: u3, p: ?*u8 };
var n: P = .{ .tag = 7, .p = @ptrFromInt(1234) };
pub fn main() u8 {
    if (pair[0].value.p != &other or pair[1].value.p != &byte) return 1;
    if (pair[1].flag != 1 or pair[1].value.tag != 7) return 2;
    if (@intFromPtr(n.p.?) != 1234 or n.tag != 7) return 3;
    return pair[1].value.p.*;
}
"#,
        42,
    );
}

#[test]
fn a_pointer_to_a_packed_field_is_a_bit_pointer_into_its_host() {
    run_zig_both(
        r#"
const In = packed struct { x: u2, y: u3 };
const U = packed union { a: u4, b: i4 };
const S = packed struct { pad: u3, in: In, u: U, t: u4 };
const P = packed struct { pad: u3, p: ?*u8 };
fn bump(p: *align(2:3:2) In) void {
    p.y += 1;
    p.*.x = 2;
}
fn set(p: anytype, v: u4) void {
    p.* = v;
}
pub fn main() u8 {
    var s: S = .{ .pad = 5, .in = .{ .x = 1, .y = 5 }, .u = .{ .a = 9 }, .t = 11 };
    const py = &s.in.y;
    py.* += 1;
    s.u.b = -3;
    bump(&s.in);
    set(&s.t, 12);
    if (@TypeOf(py) != *align(2:5:2) u3 or @TypeOf(&s.u) != *align(2:8:2) U) return 1;
    if (s.pad != 5 or s.in.x != 2 or s.in.y != 7 or s.u.a != 13 or s.t != 12) return 2;
    if (@intFromPtr(&s.t) != @intFromPtr(&s)) return 3;
    const ps: *S = @fieldParentPtr("t", &s.t);
    if (ps != &s) return 4;
    const c: S = s;
    if (@TypeOf(&c.t) != *align(2:12:2) const u4) return 5;
    var byte: u8 = 7;
    var p: P = .{ .pad = 6, .p = null };
    p.p = &byte;
    p.p.?.* += 1;
    if (byte != 8 or p.pad != 6) return 6;
    return 0;
}
"#,
        0,
    );
    let errs = compile_errors(
        r#"
const S = packed struct { a: u3, b: u5, c: u8 };
fn plain(p: *u5) void {
    p.* = 1;
}
fn other(p: *align(2:4:2) u5) void {
    p.* = 1;
}
fn to_plain() void {
    var s: S = .{ .a = 1, .b = 2, .c = 3 };
    plain(&s.b);
}
fn to_other() void {
    var s: S = .{ .a = 1, .b = 2, .c = 3 };
    other(&s.b);
}
pub fn main() void {
    to_plain();
    to_other();
}
"#,
    );
    let got: Vec<(&str, Vec<&str>)> = (errs.iter())
        .map(|e| {
            (
                e.message.as_str(),
                e.notes.iter().map(|n| n.message.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "expected type `*u5`, found `*align(2:3:2) u5`",
                vec![
                    "pointer host size '2' cannot cast into pointer host size '0'",
                    "pointer bit offset '3' cannot cast into pointer bit offset '0'",
                    "called from here",
                ]
            ),
            (
                "expected type `*align(2:4:2) u5`, found `*align(2:3:2) u5`",
                vec![
                    "pointer bit offset '3' cannot cast into pointer bit offset '4'",
                    "called from here",
                ]
            ),
        ]
    );
}

#[test]
fn a_constant_has_one_address_at_comptime_and_at_run_time() {
    run_zig_both(
        r#"
const t = [_]u8{ 0, 0, 7 };
const S = struct { a: u32, b: u64 };
const s: S = .{ .a = 1, .b = 2 };
fn first() *const u8 {
    return &t[0];
}
pub fn main() u8 {
    var i: usize = 1;
    _ = &i;
    if (comptime (&t[0] == &t[1])) return 1;
    if (&t[i] != &t[1] or @intFromPtr(&t[i]) - @intFromPtr(&t[0]) != 1) return 2;
    if (first() != &t[0] or &s.b != &s.b) return 3;
    const nc: i32 = 1234;
    const y1: [*c]const i32 = &nc;
    if (comptime (y1 == null or y1.?.* != 1234)) return 4;
    const params = [_]S{ .{ .a = 5, .b = 6 }, .{ .a = 7, .b = 8 } };
    const a = &params[1];
    if (comptime (a.b != 8 or a != &params[1])) return 5;
    if (a != &params[i] or a.a != 7) return 6;
    const c: S = .{ .a = 3, .b = 4 };
    const pb = &c.b;
    if (pb != &c.b or pb.* != 4) return 7;
    if (hits(&params, &params[i]) != 1) return 8;
    inline for (&params, 0..) |*q, j| {
        if (q != &params[j]) return 9;
    }
    return 0;
}
fn hits(comptime ps: []const S, p: *const S) u8 {
    var n: u8 = 0;
    inline for (ps) |*q| {
        if (q == p) n += 1;
    }
    return n;
}
"#,
        0,
    );
}

#[test]
fn a_hexadecimal_float_literal_is_rounded_once_from_all_its_digits() {
    run_zig_both(
        r#"
fn bits(x: f64) u64 {
    return @bitCast(x);
}
pub fn main() u8 {
    if (0x1p4 != 16.0 or 0x10p-2 != 4.0 or 0x1_0p0 != 16.0) return 1;
    if (0x1P+3 != 8.0 or 0x1.8p1 != 3.0) return 2;
    if (@as(f64, 0x1p-60) != 1.0 / 1152921504606846976.0) return 3;
    if (bits(0x1.00000000000008p0) != 0x3ff0000000000000) return 4;
    if (bits(0x1.0000000000000801p0) != 0x3ff0000000000001) return 5;
    if (bits(0x1.8p-1074) != 2) return 6;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn half_mul_add_keeps_the_bit_above_a_midpoint() {
    run_zig_both(
        r#"
fn f(x: f16, y: f16, z: f16) u16 { return @bitCast(@mulAdd(f16, x, y, z)); }
pub fn main() u8 {
    const exact = comptime f(1.015625, 1.03125, 0x1p-24);
    if (exact != 0x3c31) return 1;
    var small: f16 = 0x1p-24;
    _ = &small;
    if (f(1.015625, 1.03125, small) != exact) return 2;
    if (f(1.015625, 1.03125, -small) != 0x3c30) return 3;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn mul_add_folds_known_operands_and_preserves_runtime_arguments() {
    run_zig_both(
        r#"
const V = @Vector(2, f32);
fn scalar(x: f32) f32 { return @mulAdd(f32, x, 2, -0.5); }
fn vector(x: V) V { return @mulAdd(V, x, .{ 2, 3 }, .{ -0.5, 4 }); }
pub fn main() u8 {
    const a = comptime scalar(1.5);
    const v = comptime vector(.{ 1.5, -2 });
    if (a != 2.5 or v[0] != 2.5 or v[1] != -2) return 1;
    if (@mulAdd(f32, 1.5, 2, -0.5) != a) return 2;
    const known = @mulAdd(V, .{ 1.5, -2 }, .{ 2, 3 }, .{ -0.5, 4 });
    if (known[0] != v[0] or known[1] != v[1]) return 3;
    var x: V = .{ 1.5, -2 };
    _ = &x;
    if (scalar(x[0]) != a) return 4;
    const runtime = vector(x);
    if (runtime[0] != v[0] or runtime[1] != v[1]) return 5;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn comptime_float_operations_round_to_their_type() {
    run_zig_both(
        r#"
fn cross(a: [3]f32, b: [3]f32) [3]f32 {
    return .{ a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0] };
}
fn bits(x: f32) u32 {
    return @bitCast(x);
}
pub fn main() u8 {
    const b = [3]f32{ 2.5, 3.45, 1.0 };
    const r = comptime cross(.{ 1.5, 2.6, 3.7 }, b);
    var a = [3]f32{ 1.5, 2.6, 3.7 };
    _ = &a;
    const rr = cross(a, b);
    if (bits(r[0]) != 0xc122a3d8 or bits(r[2]) != 0xbfa99998) return 1;
    if (r[0] != rr[0] or r[2] != rr[2]) return 2;
    const y: f32 = 2.6;
    if (comptime (@as(f64, y) == 2.6)) return 3;
    const h = comptime @as(f16, @bitCast(@as(u16, 0x4006))) * @as(f16, @bitCast(@as(u16, 0x4316))) -
        @as(f16, @bitCast(@as(u16, 0x43f7)));
    if (@as(u16, @bitCast(h)) != 0x424b) return 4;
    const m = comptime @mulAdd(f32, 1.000244140625, 1.000244140625, 0x1p-60);
    if (bits(m) != 0x3f801001) return 5;
    var one: f32 = 1.000244140625;
    _ = &one;
    if (@mulAdd(f32, one, one, 0x1p-60) != m) return 6;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn a_return_in_a_comptime_block_returns_from_the_function_at_run_time() {
    run_zig_both(
        r#"
var g: u8 = 0;
fn six(k: u8) u8 {
    _ = k;
    defer g += 1;
    comptime {
        return 6;
    }
}
fn fail(k: u8) error{X}!u8 {
    _ = k;
    errdefer g += 10;
    comptime {
        return error.X;
    }
}
inline fn xs(comptime n: usize) *const [n:0]u8 {
    comptime {
        var buf: [n:0]u8 = undefined;
        @memset(&buf, 'x');
        buf[n] = 0;
        const final = buf;
        return &final;
    }
}
pub fn main() u8 {
    var k: u8 = 0;
    _ = &k;
    if (six(k) != 6 or g != 1) return 1;
    if (fail(k)) |_| return 2 else |_| {}
    if (g != 11) return 3;
    const a = xs(3);
    var i: usize = 1;
    _ = &i;
    if (a[i] != 'x' or a.len != 3) return 4;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn an_asm_expression_bound_to_a_constant_is_its_run_time_value() {
    let src = r#"
pub fn main() u8 {
    var a: u64 = 19;
    _ = &a;
    const s = asm ("add %[b], %[a]"
        : [ret] "=r" (-> u64),
        : [a] "0" (a),
          [b] "r" (@as(u64, 23)),
    );
    const t = .{s};
    return @intCast(t[0]);
}
"#;
    let options = CompileOptions {
        target: Target::LinuxX64,
        ..CompileOptions::default()
    };
    let prog = compile_source_with_options(src, &options).expect("asm compile");
    assert_eq!(vm(prog).run().expect("asm run"), 42);
}

#[test]
fn a_call_to_a_run_time_function_is_a_run_time_call() {
    run_zig_both(
        r#"
const std = @import("std");
var g: u8 = 0;
fn two() u8 {
    g += 10;
    return 2;
}
fn f(p: u32) u32 {
    return p;
}
const U = union(enum) { t: type, n: u32 };
fn size(u: U) usize {
    return switch (u) {
        .t => |t| @sizeOf(t),
        .n => |n| n,
    };
}
fn sizeOpt(o: ?U) usize {
    const u = o orelse return 100;
    return size(u);
}
const NoHook = struct { x: u8 };
fn build(comptime T: type) T {
    if (std.meta.hasFn(T, "make")) return T.make();
    return .{ .x = 3 };
}
pub fn main() u8 {
    const v = blk: {
        _ = two();
        break :blk 5;
    };
    const t = .{f(2)};
    if (@typeInfo(@TypeOf(t)).@"struct".field_attrs[0].@"comptime") return 1;
    const a: u64 = 255;
    var b: u8 = a;
    _ = &b;
    if (g != 10 or v != 5 or t[0] + b != 257) return 2;
    if (sizeOpt(.{ .t = u32 }) != 4 or sizeOpt(.{ .t = u64 }) != 8 or sizeOpt(null) != 100) return 3;
    if (@as(u16, @bitCast(std.math.inf(f16))) != 0x7c00) return 4;
    if (build(NoHook).x != 3) return 5;
    return 0;
}
"#,
        0,
    );
    let errs = compile_errors(
        r#"
fn f(p: u32) u32 {
    if (p == 1) {
        const y: u8 = 300;
        _ = y;
    }
    return p;
}
pub fn main() u8 {
    const t = .{f(2)};
    return @intCast(t[0]);
}
"#,
    );
    let want = "type `u8` cannot represent integer value `300`";
    assert!(errs.iter().any(|e| e.message.contains(want)), "{errs:?}");
}

#[test]
fn a_switch_handles_each_value_of_its_operand_once() {
    run_zig_both(
        r#"
const E = enum(u8) { a, b, _ };
const U = union(enum) { x: u8, y: void };
fn tag(e: E) u8 {
    return switch (e) {
        .a => 1,
        @as(E, @enumFromInt(7)) => 7,
        _ => 9,
        .b => 2,
    };
}
fn byte(x: u8) u8 {
    return switch (x) {
        0...99 => 1,
        100, 101 => 2,
        102...255 => 3,
    };
}
fn err(e: error{ A, B }) u8 {
    return switch (e) {
        error.A => 1,
        error.B => 2,
        else => unreachable,
    };
}
pub fn main() u8 {
    var e: E = @enumFromInt(7);
    var u: U = .{ .x = 4 };
    var b = true;
    _ = .{ &e, &u, &b };
    const k: u8 = switch (u) {
        .x => |v| v,
        .y => 0,
    };
    const t: u8 = switch (b) {
        true => 1,
        false => 0,
    };
    const name: u8 = switch (@TypeOf(e)) {
        E => 1,
        else => 0,
    };
    return tag(e) + tag(@enumFromInt(5)) + byte(101) + err(error.B) + k + t + name;
}
"#,
        7 + 9 + 2 + 2 + 4 + 1 + 1,
    );
    for (body, want) in [
        (
            "const E = enum { a, b }; var e: E = .a; _ = &e; return switch (e) { .a => 1 };",
            "unhandled enumeration value: 'b'",
        ),
        (
            "var x: u8 = 0; _ = &x; return switch (x) { 0 => 1 };",
            "switch must handle all possibilities",
        ),
        (
            "var x = true; _ = &x; return switch (x) { true => 1 };",
            "switch must handle all possibilities",
        ),
        (
            "const E = enum { a }; var e: E = .a; _ = &e; return switch (e) { .a => 1, else => 2 };",
            "unreachable else prong; all cases already handled",
        ),
        (
            "var x: u8 = 0; _ = &x; return switch (x) { 0...255 => 1, else => 2 };",
            "unreachable else prong; all cases already handled",
        ),
        (
            "const E = enum(u8) { a, _ }; var e: E = .a; _ = &e; return switch (e) { .a => 1, _ => 2, else => 3 };",
            "unreachable else prong; all explicit cases already handled",
        ),
        (
            "const E = enum(u8) { a, _ }; var e: E = .a; _ = &e; return switch (e) { .a => 1 };",
            "switch on non-exhaustive enum must include 'else' or '_' prong or both",
        ),
        (
            "var x: u8 = 0; _ = &x; return switch (x) { 1, 2 => 1, 2 => 2, else => 3 };",
            "duplicate switch value",
        ),
        (
            "var e: error{ A, B } = error.A; _ = &e; return switch (e) { error.A => 1 };",
            "unhandled error value: 'error.B'",
        ),
        (
            "var e: error{A} = error.A; _ = &e; return switch (e) { error.A => 1, else => 2 };",
            "unreachable else prong; all cases already handled",
        ),
        (
            "const T = u8; return switch (T) { u8 => 1 };",
            "else prong required when switching on type 'type'",
        ),
        (
            "const U = union { a: u8 }; var u: U = .{ .a = 1 }; _ = &u; return switch (u) { .a => 1 };",
            "switch on union with no attached enum",
        ),
        (
            "var f: f32 = 1; _ = &f; return switch (f) { else => 1 };",
            "invalid switch operand type 'f32'",
        ),
    ] {
        let src = format!("pub fn main() u8 {{ {body} }}");
        let errs = compile_errors(&src);
        let found = errs
            .iter()
            .any(|e| e.message.contains(want) || e.notes.iter().any(|n| n.message.contains(want)));
        assert!(found, "{src}: {errs:?}");
    }
}

/// A union whose tag type is a non-exhaustive enum holds only the tags of
/// its fields: a switch on it is covered by its fields, an `else` after all
/// of them is unreachable, and `_` names no value.
#[test]
fn a_union_over_a_non_exhaustive_tag_is_covered_by_its_fields() {
    run_zig_both(
        r#"
const Kind = enum(u8) { a = 1, b = 7, _ };
const U = union(Kind) { a: u8, b: u16 };
fn get(u: U) u16 {
    return switch (u) {
        .a => |v| v,
        .b => |v| v + 1,
    };
}
fn ptr(u: *U) void {
    switch (u.*) {
        .a => |*v| v.* += 1,
        .b => {},
    }
}
pub fn main() u8 {
    var u: U = .{ .a = 40 };
    ptr(&u);
    const w: U = .{ .b = 0 };
    return @intCast(get(u) + get(w));
}
"#,
        42,
    );
    let decls =
        "const Kind = enum(u8) { a = 1, b = 7, _ };\nconst U = union(Kind) { a: u8, b: u16 };";
    for (prong, want) in [
        (
            "else => 3,",
            "unreachable else prong; all cases already handled",
        ),
        (
            "_ => 3,",
            "'_' prong only allowed when switching on non-exhaustive enums",
        ),
    ] {
        let src = format!(
            "{decls}\nfn get(u: U) u8 {{ return switch (u) {{ .a => 1, .b => 2, {prong} }}; }}\npub fn main() u8 {{ return get(.{{ .a = 0 }}); }}"
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{prong}: {errs:?}"
        );
    }
}

/// AstGen tells the underscore of a non-exhaustive enum, a `_` prong, and
/// an inferred array length by the token's spelling: `@"_"` is an
/// identifier in each place.
#[test]
fn a_quoted_underscore_is_an_identifier() {
    run_zig_both(
        r#"
const Fixes = enum(u8) { @"_", _0, a_ };
const Open = enum(u8) { a, _ };
pub fn main() u8 {
    var f: Fixes = ._;
    _ = &f;
    const n: u8 = switch (f) {
        ._ => 40,
        ._0 => 1,
        .a_ => 2,
    };
    const info = @typeInfo(Fixes).@"enum";
    if (info.field_names.len != 3 or info.mode != .exhaustive) return 1;
    if (@typeInfo(Open).@"enum".mode != .nonexhaustive) return 2;
    if (!@hasField(Fixes, "_")) return 3;
    return n + @intFromEnum(Fixes.a_);
}
"#,
        42,
    );
    run_zig_both(
        r#"
const Fixes = enum(u8) { none, @"_", other };
const @"_": usize = 3;
fn pick(f: Fixes) u8 {
    return switch (f) {
        .none => 1,
        .@"_" => 20,
        .other => 3,
    };
}
fn pickInt(n: usize) u8 {
    return switch (n) {
        @"_" => 18,
        else => 0,
    };
}
pub fn main() u8 {
    const arr: [@"_"]u8 = .{ 1, 2, 1 };
    const info = @typeInfo(Fixes).@"enum";
    if (info.mode != .exhaustive or info.field_names.len != 3) return 1;
    return pick(.@"_") + pickInt(3) + arr[0] + arr[1] + arr[2];
}
"#,
        42,
    );
}

/// A pointer to a tuple joins its peers as a pointer to an array of the
/// fields' shared type, the empty tuple's as one of any element type:
/// `&.{}` and a slice resolve to the slice, a pointer to a tuple of two
/// `u8` and a `*const [3]u8` to `[]const u8`.
#[test]
fn a_pointer_to_a_tuple_joins_its_peers_as_an_array_pointer() {
    run_zig_both(
        r#"
fn pick(c: bool, s: []const u8) usize {
    const x = if (c) &.{} else s;
    return x.len;
}
fn pickLast(c: bool, s: []const u8) usize {
    const x = if (c) s else &.{};
    return x.len;
}
fn name(c: bool, s: []const u8) []const u8 {
    const x = if (c) &.{} else s;
    return @typeName(@TypeOf(x));
}
fn tupleLen(c: bool) usize {
    const a: [3]u8 = .{ 1, 2, 3 };
    const x = if (c) &.{ @as(u8, 4), @as(u8, 5) } else &a;
    return x.len;
}
fn split(k: u8, line: u32, names: []const u8) u32 {
    const l, const n = blk: switch (k) {
        0 => break :blk .{ line, &.{} },
        else => break :blk .{ line + 1, names },
    };
    var sum: u32 = 0;
    for (n) |c| sum += c;
    return l + sum;
}
pub fn main() u8 {
    const s: []const u8 = "abc";
    if (pick(true, s) != 0 or pick(false, s) != 3) return 1;
    if (pickLast(true, s) != 3 or pickLast(false, s) != 0) return 2;
    if (name(false, s).len != "[]const u8".len) return 3;
    if (tupleLen(true) != 2 or tupleLen(false) != 3) return 4;
    if (split(0, 5, &.{ 1, 2 }) != 5 or split(1, 5, &.{ 1, 2 }) != 9) return 5;
    return 42;
}
"#,
        42,
    );
}

/// A value `_ =` discards resolves no peer type: the branches of an `if` or
/// `switch`, the handler of a `catch` or `orelse`, and the `break` operands
/// of a labeled block or switch may have types no rule joins.
#[test]
fn a_discarded_merge_resolves_no_peer_type() {
    run_zig_both(
        r#"
fn pick(c: bool) !bool {
    return if (c) error.X else true;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    _ = if (c) @as(u8, 1) else true;
    _ = pick(true) catch {};
    _ = switch (c) {
        true => @as(u8, 1),
        false => "x",
    };
    const v: ?u8 = null;
    _ = v orelse {};
    _ = blk: {
        if (c) break :blk @as(u8, 1);
        break :blk true;
    };
    _ = s: switch (c) {
        true => break :s @as(u8, 1),
        false => break :s true,
    };
    return 42;
}
"#,
        42,
    );
}

/// A float joins an integer of at most its significand's precision, or a
/// comptime-known one of any width, as Zig's `fixed_float` peer strategy.
#[test]
fn a_float_joins_an_integer_it_holds_exactly() {
    run_zig_both(
        r#"
const k: u32 = 2;
noinline fn div(a: f32, b: u16) f32 {
    return a / b;
}
noinline fn divInt(a: u16, b: f32) f32 {
    return a / b;
}
noinline fn divk(a: f32) f32 {
    return a / k;
}
noinline fn kdiv(a: f32) f32 {
    return k * 42 / a;
}
noinline fn pick(c: bool, a: f32, b: i25) f32 {
    return if (c) a else b;
}
noinline fn pickInt(c: bool, b: i25, a: f32) f32 {
    return if (c) b else a;
}
pub fn main() u8 {
    if (div(84, 2) != 42 or divInt(84, 2) != 42) return 1;
    if (pick(false, 1.5, -7) != -7 or pickInt(false, -7, 1.5) != 1.5) return 2;
    if (kdiv(2) != 42) return 3;
    return @intFromFloat(divk(84));
}
"#,
        42,
    );
    let src = "fn div(a: f32, b: u32) f32 { return a / b; }\npub fn main() u8 { return @intFromFloat(div(84, 2)); }";
    let errs = compile_errors(src);
    assert!(
        errs.iter()
            .any(|e| e.message.contains("incompatible types: `f32` and `u32`")),
        "{errs:?}"
    );
}

/// The `break` operands and branches of a destructured value are stored
/// element by element: a typed target takes each, and an untyped one
/// joins them, so an array and a tuple of its length meet, and comptime
/// elements of different values meet in a typed target.
#[test]
fn a_destructured_merge_joins_element_by_element() {
    run_zig_both(
        r#"
noinline fn typed(c: bool, s: []const u32) u32 {
    const a: u32, const b: u32, const d: u32 = lens: {
        if (c) break :lens .{ 0, 0, 0 };
        const l = s[0..][0..3].*;
        break :lens l;
    };
    return a + b + d;
}
noinline fn untyped(c: bool, s: []const u32) u32 {
    const a, const b = blk: {
        if (c) break :blk .{ @as(u8, 1), @as(u16, 2) };
        break :blk s[0..2].*;
    };
    return a + b;
}
noinline fn sw(k: u8, s: []const u32) u32 {
    const a: u32, const b: u32 = switch (k) {
        0 => .{ 1, 2 },
        else => s[0..2].*,
    };
    return a + b;
}
noinline fn sized(k: u1, s: []const u32) u32 {
    const size: u32, const ent: u32 = switch (k) {
        inline else => |kk| .{ s[kk], @sizeOf(if (kk == 0) u32 else u64) },
    };
    return size / ent;
}
pub fn main() u8 {
    const s = [_]u32{ 10, 11, 12 };
    if (typed(true, &s) != 0 or typed(false, &s) != 33) return 1;
    if (untyped(true, &s) != 3 or untyped(false, &s) != 21) return 2;
    if (sw(0, &s) != 3 or sw(1, &s) != 21) return 3;
    if (sized(0, &s) != 2 or sized(1, &s) != 1) return 4;
    return 42;
}
"#,
        42,
    );
}

/// A `break` is coerced to its block's type wherever it sits: in an
/// operand of an operator, an initializer, a call, an index, or a cast,
/// and in a loop's `else` breaking to the loop's label.
#[test]
fn a_break_in_any_operand_is_coerced_to_its_block_type() {
    run_zig_both(
        r#"
var c: bool = true;
var rt: u8 = 200;
const T = struct { u8, u16 };
fn id(x: anytype) @TypeOf(x) {
    return x;
}
fn val(t: anytype) u32 {
    return @as(u32, t[0]) * 10 + t[1] / 100;
}
fn loopElse() u32 {
    var n: u32 = 0;
    const t = outer: while (n < 2) : (n += 1) {
        if (!c) break :outer .{ rt, @as(u16, 9) };
    } else {
        break :outer .{ @as(u8, 4), @as(u16, 300) };
    };
    return val(t);
}
fn inBinary() u32 {
    const t = blk: {
        const x = @as(u8, 1) + (if (c) break :blk .{ @as(u8, 4), @as(u16, 300) } else @as(u8, 2));
        _ = x;
        break :blk .{ rt, @as(u16, 9) };
    };
    return val(t);
}
fn inInit() u32 {
    const t = blk: {
        const s = .{ rt, if (c) break :blk .{ @as(u8, 4), @as(u16, 300) } else rt };
        _ = s;
        break :blk .{ rt, @as(u16, 9) };
    };
    return val(t);
}
fn inCall() u32 {
    const t = blk: {
        _ = id(if (c) break :blk .{ @as(u8, 4), @as(u16, 300) } else rt);
        break :blk .{ rt, @as(u16, 9) };
    };
    return val(t);
}
fn inIndex() u32 {
    const t = blk: {
        var a: [2]u8 = .{ rt, rt };
        a[if (c) break :blk .{ @as(u8, 4), @as(u16, 300) } else 0] = 1;
        break :blk .{ rt, @as(u16, 9) };
    };
    return val(t);
}
fn inCast() u32 {
    const t = blk: {
        const v = @as(u16, if (c) break :blk .{ @as(u8, 4), @as(u16, 300) } else rt);
        _ = v;
        break :blk .{ rt, @as(u16, 9) };
    };
    return val(t);
}
pub fn main() u8 {
    const sum = loopElse() + inBinary() + inInit() + inCall() + inIndex() + inCast();
    return @intCast(sum - 215);
}
"#,
        43,
    );
}

/// A loop's label is in scope in its `else`: a `break` there to the label
/// uses it and leaves the loop.
#[test]
fn a_loop_label_used_only_in_its_else_is_used() {
    run_zig_both(
        r#"
var c: bool = true;
var rt: u8 = 4;
pub fn main() u8 {
    var n: u32 = 0;
    const t = outer: while (n < 2) : (n += 1) {
        if (!c) break rt;
    } else {
        break :outer rt + 39;
    };
    return t;
}
"#,
        43,
    );
}

/// A destructured loop joins its `else` with its `break` operands element
/// by element, as a labeled block joins its `break`s, and so does a `break`
/// to the loop's label from its `else`.
#[test]
fn a_destructured_loop_joins_its_else_and_breaks_by_element() {
    run_zig_both(
        r#"
var c: bool = true;
var rt: u8 = 200;
pub fn main() u8 {
    var n: u32 = 0;
    const a, const b = while (n < 9) : (n += 1) {
        if (n == 4 and c) break .{ rt, 2 };
    } else .{ 3, @as(u16, 400) };
    const x, const y = for (0..3) |i| {
        if (i == 2 and c) break .{ rt, @as(u16, 7) };
    } else .{ 1, 5 };
    n = 0;
    const u, const v = outer: while (n < 2) : (n += 1) {
        if (!c) break .{ rt, 9 };
    } else {
        if (c) break :outer .{ 4, @as(u16, 300) };
        break :outer .{ rt, 1 };
    };
    return @intCast(a / 100 + b + x / 100 + y + u + v / 100);
}
"#,
        20,
    );
}

/// The line and message of each error compiling `src`, in line order.
fn error_lines(src: &str) -> Vec<(u32, String)> {
    let map = LineMap::new(src);
    let mut errs: Vec<(u32, String)> = (compile_errors(src).iter())
        .map(|e| (map.line_col(e.span.start).line, e.message.clone()))
        .collect();
    errs.sort();
    errs
}

/// A value assigned to `_` is not an error set or error union, in a
/// function lowered or called at comptime, and in each branch the discard
/// reaches.
#[test]
fn a_discarded_value_must_not_be_an_error() {
    let src = r#"
const E = error{Bad};
var c: bool = true;
fn g(b: bool) E!u8 {
    if (b) return error.Bad;
    return 1;
}
fn discardErrorUnion() void {
    _ = g(c);
}
fn discardErrorSet() void {
    _ = E.Bad;
}
fn discardBranch() void {
    _ = if (c) g(c) else 0;
}
fn discardHandled() void {
    _ = g(c) catch 0;
    _ = if (c) 1 else g(c) catch 0;
}
fn comptimeDiscards(comptime b: bool) u8 {
    if (b) _ = g(false);
    return 2;
}
const y = comptimeDiscards(true);
fn useY() u8 {
    return y + comptimeDiscards(false);
}
pub fn main() u8 {
    discardErrorUnion();
    discardErrorSet();
    discardBranch();
    discardHandled();
    return useY();
}
"#;
    let (eu, es) = ("error union is discarded", "error set is discarded");
    let want = [(9, eu), (12, es), (15, eu), (22, eu)];
    let want: Vec<(u32, String)> = want.map(|(l, m)| (l, String::from(m))).to_vec();
    assert_eq!(error_lines(src), want);
}

/// A value that is not used is `void` or `noreturn`, in a function lowered
/// or called at comptime: a statement, a loop body or continue expression,
/// a loop statement and its `else`, and a `defer` body.
#[test]
fn an_unused_value_must_be_void() {
    let src = r#"
const E = error{Bad};
var c: bool = true;
var n: u8 = 0;
fn f() u8 {
    return 1;
}
fn g(b: bool) E!u8 {
    if (b) return error.Bad;
    return 1;
}
fn stmt() void {
    f();
}
fn stmtErrorUnion() void {
    g(c);
}
fn stmtErrorSet() void {
    E.Bad;
}
fn stmtIf() void {
    if (c) f() else f();
}
fn deferBody() void {
    defer f();
}
fn loopBody() void {
    while (n < 2) : (n += 1) f();
}
fn loopContinue() void {
    while (n < 2) : (f()) {
        n += 1;
    }
}
fn loopElse() void {
    while (n < 2) : (n += 1) {} else f();
}
fn forBody() void {
    for (0..2) |_| f();
}
fn forElse() void {
    for (0..2) |_| {} else f();
}
fn loopValue() void {
    for (0..2) |_| {
        if (c) break null;
    }
}
fn comptimeIgnores(comptime b: bool) u8 {
    if (b) f();
    return 2;
}
const x = comptimeIgnores(true);
fn useX() u8 {
    return x + comptimeIgnores(false);
}
pub fn main() u8 {
    stmt();
    stmtErrorUnion();
    stmtErrorSet();
    stmtIf();
    deferBody();
    loopBody();
    loopContinue();
    loopElse();
    forBody();
    forElse();
    loopValue();
    return useX();
}
"#;
    let value = "value of type `u8` ignored";
    let (eu, es) = (
        "error union of type `error{Bad}!u8` is ignored",
        "error set of type `error{Bad}` is ignored",
    );
    let lines = [13, 16, 19, 22, 25, 28, 31, 36, 39, 42, 45, 50];
    let mut msgs = [value; 12];
    (msgs[1], msgs[2], msgs[10]) = (eu, es, "value of type `?void` ignored");
    let want: Vec<(u32, String)> = lines.into_iter().zip(msgs.map(String::from)).collect();
    assert_eq!(error_lines(src), want);
}

/// Values a statement, a loop, or a discard leaves unused that are `void`,
/// or handled errors, compile at comptime and at run time.
#[test]
fn unused_void_values_and_handled_errors_compile() {
    run_zig_both(
        r#"
fn g(b: bool) !u8 {
    if (b) return error.Bad;
    return 1;
}
fn ok() u8 {
    _ = g(false) catch 0;
    const r = if (g(true)) |v| v else |_| 5;
    var i: u8 = 0;
    while (i < 2) : (i += 1) {
        _ = &i;
    }
    for (0..2) |_| {}
    return r + i;
}
const x = ok();
pub fn main() u8 {
    return x + ok();
}
"#,
        14,
    );
}

/// A C pointer joins a single-item, many-item, or optional pointer to a
/// child it coerces with in memory as a C pointer with the qualifiers of
/// both, as Zig's `c_ptr` peer strategy.
#[test]
fn a_c_pointer_joins_a_pointer_to_its_child_as_a_c_pointer() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: c_int = 7;
    var p: [*c]c_int = &x;
    const q: [*]c_int = @ptrCast(&x);
    const k: *const c_int = &x;
    var o: ?*c_int = &x;
    _ = .{ &p, &o };
    var r: u8 = 0;
    if (@TypeOf(q, p) != [*c]c_int) r |= 1;
    if (@TypeOf(&x, p) != [*c]c_int or @TypeOf(o, p) != [*c]c_int) r |= 2;
    if (@TypeOf(k, p) != [*c]const c_int) r |= 4;
    const c = r == 0;
    const s = if (c) q else p;
    if (s[0] != 7) r |= 8;
    return r + 42;
}
"#,
        42,
    );
}

#[test]
fn two_pointers_to_the_same_array_keep_the_length_as_peers() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var x: [3]u8 = .{1,2,3};
    const a: *[3]u8 = &x;
    const b: *align(1) [3]u8 = &x;
    const c: *const [3]u8 = &x;
    if (@TypeOf(a, b) != *align(1) [3]u8) return 1;
    if (@TypeOf(a, c) != *const [3]u8) return 2;
    if (@TypeOf(c, b) != *align(1) const [3]u8) return 3;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn array_vector_function_and_c_pointer_peers() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const Fn = fn () u32;
    const f: Fn = undefined;
    const g: *const Fn = undefined;
    if (@TypeOf(g, f) != *const Fn or @TypeOf(f, g) != *const Fn) return 1;
    var arr: [3]i32 = .{ 7, 8, 9 };
    var vec: @Vector(3, i32) = .{ 10, 11, 12 };
    var condition = true;
    _ = .{ &arr, &vec, &condition };
    const tuple = .{ 1, 2, 3 };
    if (@TypeOf(tuple, arr) != [3]i32 or @TypeOf(arr, tuple, vec) != @Vector(3, i32)) return 2;
    const a = if (condition) tuple else arr;
    const b = if (condition) tuple else vec;
    if (a[1] != 2 or b[2] != 3) return 3;
    var x: u8 = 7;
    const c = [1]*u8{&x};
    const d = [1]*const u8{&x};
    if (@TypeOf(c, d) != [1]*const u8 or @TypeOf(d, c) != [1]*const u8) return 4;
    var ptr: [*c]u8 = 1;
    var zero: i32 = 0;
    _ = .{ &ptr, &zero };
    if (@TypeOf(ptr, 0) != [*c]u8 or @TypeOf(zero, ptr) != [*c]u8) return 5;
    if (ptr == 0 or 0 >= ptr or ptr <= zero) return 6;
    return 0;
}
"#,
        0,
    );
}

/// Peers no rule of Zig's peer type resolution joins are incompatible:
/// the merge of an `if`, a labeled block's `break` operands, and
/// `@TypeOf` report both types, with a note at each peer.
#[test]
fn peers_no_rule_joins_are_incompatible_types() {
    let sig = "fn f(c: bool, s: []const u8, n: u32) usize {";
    for body in [
        "const x = if (c) s else n; return x.len;",
        "const x = blk: { if (c) break :blk s; break :blk n; }; return x.len;",
        "_ = c; return if (@TypeOf(s, n) == u8) 1 else 0;",
    ] {
        let src =
            format!("{sig} {body} }}\npub fn main() u8 {{ return @intCast(f(true, \"ab\", 3)); }}");
        let errs = compile_errors(&src);
        let want = "incompatible types: `[]const u8` and `u32`";
        let e = errs.iter().find(|e| e.message.contains(want));
        let notes = e.map(|e| {
            e.notes
                .iter()
                .map(|n| n.message.as_str())
                .collect::<Vec<_>>()
        });
        let here = ["type `[]const u8` here", "type `u32` here"];
        assert!(
            notes.is_some_and(|n| here.iter().all(|h| n.contains(h))),
            "{body}: {errs:?}"
        );
    }
}

/// An enum joins a union whose tag type it is as the union, and an enum
/// literal joins either; another enum, a union over another tag, an
/// untagged union, a second union, and a non-enum peer join none of them.
/// An enum value coerces to the union as the field it tags.
#[test]
fn an_enum_joins_the_union_it_tags() {
    let decls = "const E = enum { a, b };\nconst F = enum { a, b };\nconst U = union(E) { a: void, b: u8 };\nconst V = union(enum) { x: void, y: u32 };\nconst VT = @typeInfo(V).@\"union\".tag_type.?;\n";
    run_zig_both(
        &format!(
            r#"{decls}fn pick(c: bool, u: U) U {{
    return if (c) E.a else u;
}}
fn isA(u: U) bool {{
    return u == .a;
}}
pub fn main() u8 {{
    var u: U = .{{ .b = 3 }};
    var v: V = .{{ .y = 1 }};
    _ = .{{ &u, &v }};
    var ok: u8 = 0;
    if (@TypeOf(E.a, u) == U) ok += 1;
    if (@TypeOf(u, E.a) == U) ok += 1;
    if (@TypeOf(VT.x, v) == V) ok += 1;
    if (@TypeOf(v, VT.x, .x) == V) ok += 1;
    if (@TypeOf(.a, E.b) == E) ok += 1;
    if (@TypeOf(E.b, .a, u) == U) ok += 1;
    if (@TypeOf(u, .a, E.b) == U) ok += 1;
    if (pick(true, u) == .a) ok += 1;
    if (pick(false, u) == .b) ok += 1;
    const c: U = E.a;
    if (c == .a) ok += 1;
    if (comptime c == .a) ok += 1;
    if (isA(E.a)) ok += 1;
    return ok;
}}
"#
        ),
        12,
    );
    for (more, peers, want) in [
        (
            "const W = union(F) { a: void, b: u8 };",
            "E.a, w",
            ("E", "W"),
        ),
        ("const W = union { a: void, b: u8 };", "E.a, w", ("E", "W")),
        ("const W = union(E) { a: void, b: u8 };", "u, w", ("U", "W")),
        ("const W = F;", "E.a, F.a", ("E", "F")),
        ("const W = u8;", "E.a, w", ("E", "u8")),
    ] {
        let src = format!(
            "{decls}{more}\npub fn main() u8 {{\n    var u: U = .a;\n    var w: W = undefined;\n    _ = .{{ &u, &w }};\n    return if (@TypeOf({peers}) == void) 1 else 0;\n}}\n"
        );
        let errs = compile_errors(&src);
        let (a, b) = want;
        let hit = errs.iter().any(|e| {
            e.message.starts_with("incompatible types: `")
                && e.message.contains(&format!("{a}` and `"))
                && e.message.ends_with(&format!("{b}`"))
        });
        assert!(hit, "{peers} with {more}: {errs:?}");
    }
}

/// An enum value coerces to the union it tags, as Zig's `coerceEnumToUnion`:
/// a comptime-known value to the field it names when that field's type
/// has one value, and a run-time value when every field's type does.
#[test]
fn an_enum_coerces_to_the_union_it_tags() {
    run_zig_both(
        r#"
const E = enum { a, b };
const N = enum(u8) { a, b, _ };
const U = union(E) { a: void, b: u8 };
const V = union(E) { a: void, b: u0 };
const NU = union(N) { a: void, b: void };
const S = struct { u: U };
fn f(u: U) u8 {
    return switch (u) {
        .a => 1,
        .b => |v| v,
    };
}
fn pick(b: bool) U {
    const k = E.a;
    return if (b) k else .{ .b = 3 };
}
fn known() U {
    const k = E.a;
    return k;
}
pub fn main() u8 {
    const k = E.a;
    const x = .a;
    var e: E = .b;
    _ = &e;
    const c: U = k;
    const d: ?U = @as(E, @enumFromInt(0));
    const s = S{ .u = k };
    const arr = [_]U{ k, .{ .b = 2 } };
    const v: V = e;
    const n: NU = N.b;
    var t = true;
    _ = &t;
    var sum: u8 = f(c) + f(d.?) + f(s.u) + f(x) + f(arr[0]) + f(arr[1]);
    sum += f(pick(t)) + f(pick(!t)) + f(known()) + f(@as(E, @enumFromInt(0)));
    if (v == .b) sum += 10;
    if (n == .b) sum += 20;
    if (c == k and comptime c == .a) sum += 40;
    return sum;
}
"#,
        83,
    );
}

/// The enum-to-union coercions Zig's `coerceEnumToUnion` rejects, with its
/// messages and notes: a field that holds a value or none, a tag the union
/// lacks, an untagged union, another enum, and a run-time value of an enum
/// that is non-exhaustive or tags a field with a value.
#[test]
fn an_enum_coerces_to_a_union_only_where_its_field_has_one_value() {
    let decls = "const E = enum { a, b };\nconst F = enum { a, b };\nconst N = enum(u8) { a, b, _ };\nconst U = union(E) { a: void, b: u8 };\nconst W = union(E) { a: void, b: noreturn };\nconst B = union { a: void, b: u8 };\nconst NU = union(N) { a: void, b: void };\n";
    let field = ["field `b` declared here", "union declared here"];
    let untagged = [
        "cannot coerce enum to untagged union",
        "union declared here",
    ];
    let must = "coercion from enum `root.E` to union `root.U` must initialize `u8` field `b`";
    let runtime_u =
        "runtime coercion from enum `root.E` to union `root.U` which has non-void fields";
    let runtime_w =
        "runtime coercion from enum `root.E` to union `root.W` which has non-void fields";
    let cases: [(&str, &str, &str, &str, &[&str]); 16] = [
        ("U", "", "E.b", must, &field),
        ("U", "", ".b", must, &field),
        (
            "U",
            "const x = .b;",
            "x",
            "coercion from enum `@EnumLiteral()` to union `root.U` must initialize `u8` field `b`",
            &field,
        ),
        (
            "W",
            "",
            "E.b",
            "cannot initialize union field with uninstantiable type `noreturn`",
            &field,
        ),
        (
            "NU",
            "",
            "@as(N, @enumFromInt(5))",
            "union `root.NU` has no tag with value `@fromBackingInt(5)`",
            &["union declared here"],
        ),
        (
            "B",
            "",
            "E.a",
            "expected type `root.B`, found `root.E`",
            &untagged,
        ),
        (
            "B",
            "const x = .a;",
            "x",
            "expected type `root.B`, found `@EnumLiteral()`",
            &untagged,
        ),
        (
            "B",
            "",
            ".a",
            "union `root.B` has no member named `a`",
            &["union declared here"],
        ),
        (
            "U",
            "",
            "F.a",
            "expected type `root.E`, found `root.F`",
            &[],
        ),
        (
            "U",
            "const x = .z;",
            "x",
            "no field named `z` in enum `root.E`",
            &["enum declared here"],
        ),
        (
            "U",
            "",
            ".z",
            "union `root.U` has no member named `z`",
            &["union declared here"],
        ),
        (
            "U",
            "",
            "e",
            runtime_u,
            &["field `b` has type `u8`", "union declared here"],
        ),
        (
            "W",
            "",
            "e",
            runtime_w,
            &[
                "field `b` has uninstantiable type `noreturn`",
                "union declared here",
            ],
        ),
        (
            "NU",
            "",
            "n",
            "runtime coercion to union `root.NU` from non-exhaustive enum",
            &["enum declared here"],
        ),
        (
            "B",
            "",
            "e",
            "expected type `root.B`, found `root.E`",
            &untagged,
        ),
        ("U", "", "f", "expected type `root.E`, found `root.F`", &[]),
    ];
    for (ty, pre, init, msg, notes) in cases {
        let src = format!(
            "{decls}pub fn main() u8 {{\n    var e: E = .a;\n    var f: F = .a;\n    var n: N = .a;\n    _ = .{{ &e, &f, &n }};\n    {pre}\n    const c: {ty} = {init};\n    _ = c;\n    return 0;\n}}\n"
        );
        let errs = compile_errors(&src);
        let e = errs.iter().find(|e| e.message == msg);
        let e = e.unwrap_or_else(|| panic!("{ty} = {init}: {errs:?}"));
        let got: alloc::vec::Vec<&str> = e.notes.iter().map(|n| n.message.as_str()).collect();
        assert!(got.starts_with(notes), "{ty} = {init}: {got:?}");
    }
}

/// The payload of a `?noreturn` or `E!noreturn` is never present: the
/// then branch of an `if`, and the body and continue expression of a
/// `while`, that capture it are not analyzed.
#[test]
fn a_capture_of_a_noreturn_payload_leaves_its_branch_unanalyzed() {
    run_zig_both(
        r#"
const supported = false;
const Queue = if (supported) struct {
    items: [4]u32 = .{ 1, 2, 3, 4 },
    n: usize = 0,
    fn popFront(q: *@This()) ?u32 {
        if (q.n == q.items.len) return null;
        q.n += 1;
        return q.items[q.n - 1];
    }
} else struct {
    fn popFront(_: *@This()) ?noreturn {
        return null;
    }
};
const Failed = if (supported) struct {
    count: u32 = 0,
    fn put(f: *@This(), v: u32) void {
        f.count += v;
    }
} else struct {};
fn check(comptime ok: bool) if (ok) void else noreturn {
    if (ok) return;
    @panic("unsupported");
}
fn work(f: *Failed, v: u32) void {
    f.put(v);
}
fn rare(f: *Failed) void {
    check(supported);
    f.put(7);
}
fn next(n: *u8) error{Done}!noreturn {
    n.* += 1;
    return error.Done;
}
fn maybe() ?noreturn {
    return null;
}
pub fn main() u8 {
    var q: Queue = .{};
    var f: Failed = .{};
    var seen: u8 = 0;
    while (q.popFront()) |v| {
        work(&f, v);
        seen += 1;
    }
    if (seen == 100) rare(&f);
    if (maybe()) |v| work(&f, v);
    var calls: u8 = 0;
    while (next(&calls)) |v| : (work(&f, v)) {
        work(&f, v);
    } else |_| {}
    seen += calls;
    return 41 + seen;
}
"#,
        42,
    );
}

/// A for loop whose length is comptime-known to be zero has its body
/// unanalyzed: a pointer capture over a `[0]void` value is not checked.
#[test]
fn a_for_loop_of_zero_length_checks_no_capture() {
    run_zig_both(
        r#"
const S = struct {
    pub fn values(_: @This()) [0]void {
        return .{};
    }
};
fn three() [3]u8 {
    return .{ 10, 12, 20 };
}
pub fn main() u8 {
    const s: S = .{};
    for (s.values()) |*value| {
        value.deinit();
    }
    var sum: u8 = 42;
    _ = &sum;
    return sum + @as(u8, @intCast(three()[0] - 10));
}
"#,
        42,
    );
}

/// A for loop over a pointer to a tuple binds each field with its own
/// type, at comptime and in an inline for.
#[test]
fn a_for_loop_over_a_tuple_pointer_binds_each_field() {
    run_zig_both(
        r#"
fn lens(comptime list: anytype) [list.len]usize {
    var out: [list.len]usize = undefined;
    for (list, 0..) |kv, i| out[i] = kv.@"0".len;
    return out;
}
fn keys(comptime list: anytype, dst: [][]const u8) void {
    for (list, 0..) |kv, i| dst[i] = kv.@"0";
}
const pairs = &.{ .{ "Debug", 1 }, .{ "ReleaseSafe", 2 }, .{ "abc", 3 } };
const total = blk: {
    var ks: [pairs.len][]const u8 = undefined;
    keys(pairs, &ks);
    var n: usize = 0;
    for (ks) |k| n += k.len;
    break :blk n;
};
pub fn main() u8 {
    const a = comptime lens(pairs);
    var weights: usize = 0;
    inline for (pairs) |kv| weights += kv.@"1" * kv.@"0".len;
    // 5 + 11 + 3, then 1*5 + 2*11 + 3*3.
    return @intCast(a[0] + a[1] + a[2] + total + weights - 38 - 36 + 42);
}
"#,
        42,
    );
}

/// A destructuring whose value does not complete ends its block: what
/// follows is not analyzed, as after a declaration whose initializer
/// returns.
#[test]
fn a_destructuring_whose_value_returns_ends_the_block() {
    run_zig_both(
        r#"
const have = false;
const bindings = if (have) struct {
    const x: u8 = 1;
} else @compileError("unavailable");
fn emit(c: bool) error{Unavailable}!u8 {
    const a, const b = blk: {
        if (!have or !c) return error.Unavailable;
        const x = bindings.x;
        break :blk .{ x, x };
    };
    defer _ = a;
    const y: u8 = bindings.x;
    return y + b;
}
pub fn main() u8 {
    var c = true;
    _ = &c;
    return if (emit(c)) |_| 1 else |_| 42;
}
"#,
        42,
    );
}

/// An inline loop whose unrolled iteration returns does not complete: the
/// code after it is not analyzed, and a `@compileError` there is not
/// reported.
#[test]
fn an_inline_loop_that_returns_does_not_complete() {
    run_zig_both(
        r#"
const Inner = struct {
    pub const list = [_]type{ A, B };
    pub const A = struct { x: u8 };
    pub const B = struct { y: u8 };
};
fn id(comptime T: type) u32 {
    inline for (Inner.list, 0..) |t, i| {
        if (t == T) return i + 4;
    }
    @compileError("unknown " ++ @typeName(T));
}
fn find(comptime n: u32) u32 {
    comptime var i: u32 = 0;
    inline while (i < 8) : (i += 1) {
        if (i == n) return i + 30;
    }
    @compileError("not found");
}
pub fn main() u8 {
    var k: u32 = 5;
    _ = &k;
    return @intCast(id(Inner.B) + find(3) + k - 1);
}
"#,
        42,
    );
}

/// A comparison of a run-time integer with a constant that every value of
/// its type orders alike is comptime-known in a comptime scope as well.
#[test]
fn a_comparison_decided_by_the_operand_type_is_known_in_comptime_code() {
    run_zig_both(
        r#"
const P = struct { locality: u2, n: i8 };
fn check(p: P) u8 {
    comptime {
        if (!(p.locality >= 0)) unreachable;
        if (!(p.locality <= 3)) unreachable;
        if (p.locality > 3) unreachable;
        if (p.n > 127) unreachable;
        if (!(p.n >= -128)) unreachable;
        if (300 <= p.n) unreachable;
        if (p.locality == 4) unreachable;
        if (!(p.locality != 7)) unreachable;
    }
    return @as(u8, p.locality) + 39;
}
pub fn main() u8 {
    var p: P = .{ .locality = 3, .n = -1 };
    _ = &p;
    return check(p);
}
"#,
        42,
    );
}

/// `p[lo..]` of a many-item pointer at comptime is the pointer `lo`
/// elements on.
#[test]
fn a_comptime_many_pointer_sliced_from_an_index_is_offset() {
    run_zig_both(
        r#"
const Tok = struct {
    source: [*:0]const u8,
    fn next(t: *Tok) []const u8 {
        while (true) c: switch (t.source[0]) {
            0 => return t.source[0..0],
            ' ' => t.source = t.source[1..],
            '<' => continue :c 'A',
            else => {
                defer t.source = t.source[1..];
                return t.source[0..1];
            },
        };
    }
};
fn count(comptime s: [*:0]const u8) usize {
    comptime var t: Tok = .{ .source = s };
    comptime var n: usize = 0;
    inline while (true) {
        const tok = comptime t.next();
        if (tok.len == 0) return n;
        n += 1;
    }
}
fn second(s: [*]const u8) u8 {
    const p = s[1..];
    return p[0];
}
pub fn main() u8 {
    return @intCast(count("A <B C") + comptime second("a&"));
}
"#,
        42,
    );
}

/// `p += n` and `p -= n` on a many-item pointer at comptime move it by
/// `n` elements; `n` is a `usize`.
#[test]
fn a_comptime_pointer_moves_by_a_compound_assignment() {
    run_zig_both(
        r#"
fn third(s: [*:0]const u8) u8 {
    var p = s;
    p += 3;
    p -= 1;
    p += 1;
    return p[0];
}
fn fourth(s: []const u8) u8 {
    var p = s.ptr;
    p += 3;
    return p[0];
}
pub fn main() u8 {
    return comptime third("ab_*") + fourth("abc\x2a") - 42;
}
"#,
        42,
    );
}

/// An inline loop unrolls no iteration after one that reported an error:
/// Zig abandons the analysis at its first error.
#[test]
fn an_inline_loop_unrolls_nothing_after_an_error() {
    let errs = compile_errors(
        r#"
fn f(x: u8) u8 {
    comptime var i: u16 = 0;
    inline while (true) {
        @compileLog(i);
        if (i == 0) {
            const t: u8 = 300;
            _ = t;
        }
        if (i == 3) return x;
        i += 1;
    }
}
fn g(x: u8) u8 {
    inline for (10..13) |i| {
        @compileLog(i);
        if (i == 10) {
            const t: u8 = 300;
            _ = t;
        }
    }
    return x;
}
pub fn main() u8 {
    return f(42) + g(0);
}
"#,
    );
    let log = errs
        .iter()
        .find(|e| e.message.contains("Compile Log Output:"));
    let log = log.map(|e| e.message.as_str()).unwrap_or_default();
    assert!(
        log.ends_with("Compile Log Output:\n@as(u16, 0)\n@as(usize, 10)"),
        "{errs:?}"
    );
}

#[test]
fn switch_reads_the_known_field_of_an_inline_pointer_capture() {
    run_zig_both(
        r#"
const S = struct { kind: enum { a, b } };
pub fn main() u8 {
    var total: u8 = 0;
    const params = [_]S{ .{ .kind = .a }, .{ .kind = .a } };
    inline for (&params) |*param| {
        switch (param.kind) {
            .a => total += 21,
            .b => @compileError("dead arm"),
        }
    }
    return total;
}
"#,
        42,
    );
}

#[test]
fn switch_coverage_and_dispatch_share_the_evaluated_case_item() {
    run_zig_both(
        r#"
fn mark(comptime p: *u8) u8 {
    p.* += 1;
    return 7;
}
pub fn main() u8 {
    comptime var count: u8 = 0;
    var x: u8 = 7;
    _ = &x;
    const y = switch (x) {
        mark(&count) => @as(u8, 41),
        else => @as(u8, 0),
    };
    return y + count;
}
"#,
        42,
    );
}

#[test]
fn switch_cases_are_checked_once_for_known_and_runtime_operands() {
    for (ty, cases, msg) in [
        (
            "u8",
            "1 => 42, 1 => 43, else => 0",
            "duplicate switch value",
        ),
        (
            "u8",
            "0...4 => 42, 4...8 => 43, else => 0",
            "duplicate switch value",
        ),
        ("bool", "true => 42", "switch must handle all possibilities"),
        (
            "bool",
            "true => 42, false => 0, else => 1",
            "unreachable else prong",
        ),
    ] {
        let lit = if ty == "bool" { "true" } else { "1" };
        for (prefix, operand) in [
            ("", String::from("x")),
            ("", format!("@as({ty},{lit})")),
            ("comptime ", format!("@as({ty},{lit})")),
        ] {
            let src = format!(
                "export fn f(x:{ty}) u8 {{ return {prefix}switch ({operand}) {{ {cases} }}; }}"
            );
            let errs = compile_errors(&src);
            assert_eq!(
                errs.iter().filter(|e| e.message.contains(msg)).count(),
                1,
                "{src}: {errs:?}"
            );
        }
    }
}

#[test]
fn a_known_slice_bound_can_come_from_a_projected_field() {
    run_zig_both(
        r#"
const S = struct { name: []const u8 };
pub fn main() u8 {
    const item = comptime S{ .name = "*abc" };
    const text = item.name[0..item.name.len].*;
    return text[0];
}
"#,
        42,
    );
}

#[test]
fn a_method_with_a_comptime_receiver_reads_its_aggregate_fields_in_declaration_order() {
    run_zig_both(
        r#"
const S = struct {
    x: [2]u8,
    y: u8,
    z: u8 = 2,
    fn sum(comptime s: S) u8 { return s.x[0] + s.x[1] + s.y + s.z; }
};
pub fn main() u8 { return (S{ .y = 3, .x = .{ 16, 21 } }).sum(); }
"#,
        42,
    );
}

/// A call whose return type is comptime-only is evaluated at comptime when
/// its arguments are comptime-known, those of run-time parameters included,
/// also as the receiver of a method call.
#[test]
fn a_call_returning_a_comptime_only_type_is_a_comptime_call() {
    run_zig_both(
        r#"
const S = struct {
    min: comptime_int = 0,
    bits: u8,
    fn get(comptime s: S, x: u8) u8 {
        return x + s.bits + s.min;
    }
};
fn make(v: anytype) S {
    var r: S = undefined;
    r.bits = v.bits;
    r.min = 0;
    return r;
}
fn make2(b: u8) S {
    var r: S = undefined;
    r.bits = b;
    r.min = 1;
    return r;
}
pub fn main() u8 {
    var x: u8 = 1;
    _ = &x;
    return make(.{ .bits = 20 }).get(x) + make2(19).get(x);
}
"#,
        42,
    );
}

/// `.len` and `.ptr` through a pointer to a slice at comptime read the
/// slice, as a pointer capture over an array of slices does.
#[test]
fn a_comptime_pointer_to_a_slice_reads_its_length() {
    run_zig_both(
        r#"
const total = init: {
    var map: [3][]u8 = @splat(&.{});
    map[0].len += 2;
    map[2].len += 1;
    var storage: [3]u8 = undefined;
    var idx: usize = 0;
    for (&map) |*v| {
        v.ptr = storage[idx..].ptr;
        idx += v.len;
    }
    map[0][1] = 30;
    map[2][0] = 9;
    const p = &map[2];
    break :init idx + storage[1] + p.ptr[0];
};
pub fn main() u8 {
    return total;
}
"#,
        42,
    );
}

#[test]
fn the_address_of_a_part_of_a_comptime_value_is_within_the_value() {
    run_zig_both(
        r#"
const Header = extern struct { capacity: u32 };
const S = struct { a: u32, b: u32 };
const tail: [*]const u8 = &(extern struct {
    header: Header,
    bytes: [0]u8 align(4),
}{ .header = .{ .capacity = 30 }, .bytes = .{} }).bytes;
const pb: *const u32 = &(S{ .a = 5, .b = 9 }).b;
const pe: *const u32 = &([_]u32{ 7, 11, 13 })[1];
fn header(b: [*]const u8) *const Header {
    return @ptrCast(@alignCast(b - @sizeOf(Header)));
}
pub fn main() u8 {
    var t = tail;
    var p = pb;
    var e = pe;
    _ = &t;
    _ = &p;
    _ = &e;
    const s: *const S = @fieldParentPtr("b", p);
    const at: [*]const u32 = @ptrCast(e);
    return @intCast(header(t).capacity + s.a + p.* + (at - 1)[0] + (at + 1)[0] - 22);
}
"#,
        42,
    );
}

#[test]
fn the_address_of_a_part_of_a_comptime_value_in_a_function_is_static() {
    run_zig_both(
        r#"
const S = struct { a: u32, b: u32 };
fn field() *const u32 {
    return &(S{ .a = 5, .b = 9 }).b;
}
fn elem() *const u32 {
    return &([_]u32{ 7, 11, 13 })[1];
}
fn clobber(n: u32) u32 {
    var x: [32]u32 = undefined;
    for (&x, 0..) |*v, i| v.* = n + @as(u32, @intCast(i));
    return x[n % 32];
}
pub fn main() u8 {
    const p = field();
    const e = elem();
    _ = clobber(100);
    const s: *const S = @fieldParentPtr("b", p);
    const at: [*]const u32 = @ptrCast(e);
    return @intCast(s.a + p.* + (at - 1)[0] + e.* + (at + 1)[0] - 3);
}
"#,
        42,
    );
}

#[test]
fn a_constant_reached_through_a_computed_namespace_is_one_object() {
    run_zig_both(
        r#"
const A = struct {
    pub const arr = [_]u32{ 1, 2, 3 };
};
const B = struct {
    pub const arr = [_]u32{ 4, 5, 6, 30 };
};
const NS = struct {
    pub const a = A;
    pub const b = B;
};
const K = enum { a, b };
fn list(k: K) []const u32 {
    return switch (k) {
        inline else => |f| &@field(NS, @tagName(f)).arr,
    };
}
fn direct() []const u32 {
    return &B.arr;
}
pub fn main() u8 {
    var k: K = .b;
    _ = &k;
    const l = list(k);
    const d = direct();
    const same = @as(u32, if (l.ptr == &B.arr) 1 else 0) + @as(u32, if (d.ptr == &B.arr) 2 else 0);
    return @intCast(l[0] + l[3] + same * 8 - 16);
}
"#,
        42,
    );
}

#[test]
fn an_unwrapped_optional_of_a_comptime_only_type_is_comptime_known() {
    run_zig_both(
        r#"
const names = [_][]const u8{ "zir", "name", "fqn", "nav", "ns" };
fn eql(a: []const u8, b: []const u8) bool {
    if (a.len != b.len) return false;
    for (a, b) |x, y| if (x != y) return false;
    return true;
}
fn fieldIndex(comptime name: []const u8) ?comptime_int {
    inline for (names, 0..) |n, i| {
        if (comptime eql(n, name)) return i;
    }
    return null;
}
fn at(base: u32) u32 {
    return base + fieldIndex("ns").?;
}
pub fn main() u8 {
    var base: u32 = 30;
    _ = &base;
    const t1: u32 = fieldIndex("nav").?;
    const o = fieldIndex("fqn");
    const t2: u32 = base + o.?;
    const t3: u32 = base + fieldIndex("name").?;
    return @intCast(t1 + (t2 - 30) * 2 + (t3 - 30) * 3 + (at(base) - 30) * 7 + 4);
}
"#,
        42,
    );
}

/// `.?` of a comptime-known null whose payload type is comptime-only is the
/// failed check: the program panics with its message, after what the call that
/// gave the null does.
#[test]
fn an_unwrapped_comptime_known_null_of_a_comptime_only_type_panics() {
    let program = |body: &str| {
        format!(
            r#"
const std = @import("std");
pub const panic = std.debug.FullPanic(lengthOf);
var calls: u8 = 0;
fn lengthOf(msg: []const u8, ra: ?usize) noreturn {{
    _ = ra;
    std.process.exit(@intCast(msg.len + calls));
}}
fn idx() ?comptime_int {{
    return null;
}}
inline fn missing() ?comptime_int {{
    calls += 100;
    return null;
}}
pub fn main() u8 {{
    var b: u8 = 1;
    _ = &b;
    {body}
    return b;
}}
"#
        )
    };
    let message = "attempt to use null value".len() as i64;
    for (body, calls) in [
        ("b += idx().?;", 0),
        ("b += missing().?;", 100),
        ("const x: u8 = missing().?; b = x;", 100),
        ("const x = missing().?; b = x;", 100),
        ("_ = missing().?;", 100),
        ("b = (.{ missing().?, 3 })[1];", 100),
    ] {
        let status = vm_status_in(&program(body), BuildMode::Debug);
        assert_eq!(status, message + calls, "{body}");
    }
}

#[test]
fn the_type_of_a_builtin_with_run_time_operands_is_its_result_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var v: u8 = 1;
    var w: u16 = 2;
    var f: f32 = 1.5;
    var b: bool = true;
    var x: @Vector(4, u8) = @splat(1);
    _ = .{ &v, &w, &f, &b, &x };
    if (@TypeOf(@addWithOverflow(v, v)) == @TypeOf(@addWithOverflow(w, w))) return 1;
    if (@TypeOf(@subWithOverflow(w, w)) != struct { u16, u1 }) return 2;
    if (@TypeOf(@shlWithOverflow(v, 1)) != struct { u8, u1 }) return 3;
    if (@TypeOf(@popCount(w)) != u5) return 4;
    if (@TypeOf(@clz(v)) != u4) return 5;
    if (@TypeOf(@byteSwap(w)) != u16) return 6;
    if (@TypeOf(@clz(x)) != @Vector(4, u4)) return 7;
    if (@TypeOf(@reduce(.Add, x)) != u8) return 8;
    if (@TypeOf(@select(u8, @as(@Vector(4, bool), @splat(b)), x, x)) != @Vector(4, u8)) return 9;
    if (@TypeOf(@mulAdd(f32, f, f, f)) != f32) return 10;
    var y: @TypeOf(@ctz(v)) = 3;
    _ = &y;
    return @as(u8, y) + 39;
}
"#,
        42,
    );
}

/// As Zig's `resolveAnalyzedBlock`, the peer type is resolved over all the
/// `break`s of a block, loop or labeled switch, and each operand is coerced
/// to it once, not through the peer type of the `break`s before it.
#[test]
fn a_break_operand_is_coerced_once_to_the_peer_type_of_all_breaks() {
    run_zig_both(
        r#"
fn blockTuple(s: u32) u32 {
    const t = blk: {
        if (s == 1) break :blk .{ 0, 0 };
        if (s == 2) break :blk .{ 0, 2 };
        break :blk .{ s, s };
    };
    return t[1];
}
fn blockOptional(s: u32) u32 {
    const t = blk: {
        if (s == 1) break :blk null;
        if (s == 2) break :blk 2;
        break :blk s;
    };
    return t.?;
}
fn whileTuple(s: u32) u32 {
    const t = while (true) {
        if (s == 2) break .{ 0, 2 };
        break .{ s, s };
    };
    return t[1];
}
fn whileOptional(s: u32) u32 {
    const t = while (true) {
        if (s == 1) break null;
        if (s == 2) break 2;
        break s;
    };
    return t.?;
}
fn switchTuple(s: u32) u32 {
    const t = sw: switch (s) {
        1 => break :sw .{ 0, 0 },
        2 => break :sw .{ 0, 2 },
        else => break :sw .{ s, s },
    };
    return t[1];
}
fn switchExpr(s: u32) u32 {
    const t = switch (s) {
        1 => .{ 0, 0 },
        2 => .{ 0, 2 },
        else => .{ s, s },
    };
    return t[1];
}
fn ifChain(s: u32) u32 {
    const t = if (s == 1) .{ 0, 0 } else if (s == 2) .{ 0, 2 } else .{ s, s };
    return t[1];
}
fn forElse(s: u32) u32 {
    const t = for (0..1) |_| {
        if (s == 2) break .{ 0, 2 };
    } else .{ s, s };
    return t[1];
}
fn blockOneConstant(s: u32) u32 {
    const t = blk: {
        if (s == 2) break :blk .{ 0, 2 };
        break :blk .{ s, s };
    };
    return t[1];
}
pub fn main() u8 {
    var s: u32 = 2;
    var r: u32 = 5;
    _ = .{ &s, &r };
    if (blockTuple(s) != 2 or blockTuple(r) != 5) return 1;
    if (blockOptional(s) != 2 or blockOptional(r) != 5) return 2;
    if (whileTuple(s) != 2 or whileTuple(r) != 5) return 3;
    if (whileOptional(s) != 2 or whileOptional(r) != 5) return 4;
    if (switchTuple(s) != 2 or switchTuple(r) != 5) return 5;
    if (switchExpr(s) != 2 or switchExpr(r) != 5) return 6;
    if (ifChain(s) != 2 or ifChain(r) != 5) return 7;
    if (forElse(s) != 2 or forElse(r) != 5) return 8;
    if (blockOneConstant(s) != 2 or blockOneConstant(r) != 5) return 9;
    return 42;
}
"#,
        42,
    );
}

/// As Zig's AstGen, a `break` with no operand gives its target `{}`, as
/// does a loop with no `else` that completes: under a result type, `{}` is
/// coerced to it, here a `void` payload.
#[test]
fn a_break_with_no_operand_and_a_completed_loop_give_void() {
    run_zig_both(
        r#"
fn blockReturn(xs: []const u32) error{Bad}!void {
    return blk: {
        if (xs[1] == 99) return error.Bad;
        break :blk;
    };
}
fn forReturn(xs: []const u32) error{Bad}!void {
    return for (xs) |x| {
        if (x == 99) return error.Bad;
    };
}
fn whileReturn(xs: []const u32) error{Bad}!void {
    var i: usize = 0;
    return while (i < xs.len) : (i += 1) {
        if (xs[i] == 99) return error.Bad;
    };
}
fn inlineForReturn(n: u32) error{Bad}!void {
    return inline for (.{ 1, 2 }) |v| {
        if (v == n) return error.Bad;
    };
}
fn switchReturn(n: u32) error{Bad}!void {
    return sw: switch (n) {
        0 => break :sw,
        else => error.Bad,
    };
}
fn optionalVoid(n: u32) ?void {
    return blk: {
        if (n == 0) break :blk null;
        break :blk;
    };
}
fn endless(n: u32) u32 {
    const x = while (true) {
        if (n > 1) break n;
    };
    return x;
}
fn comptimeExit() usize {
    return inline for (.{ 1, 2, 3 }, 0..) |v, i| {
        if (v == 2) break i;
    };
}
pub fn main() u8 {
    const good = [_]u32{ 1, 2, 3 };
    const bad = [_]u32{ 1, 99 };
    blockReturn(&good) catch return 1;
    forReturn(&good) catch return 2;
    whileReturn(&good) catch return 3;
    inlineForReturn(3) catch return 4;
    switchReturn(0) catch return 5;
    if (blockReturn(&bad)) |_| return 6 else |_| {}
    if (forReturn(&bad)) |_| return 7 else |_| {}
    if (whileReturn(&bad)) |_| return 8 else |_| {}
    if (inlineForReturn(2)) |_| return 9 else |_| {}
    if (switchReturn(1)) |_| return 10 else |_| {}
    if (optionalVoid(1) == null or optionalVoid(0) != null) return 11;
    if (endless(5) != 5 or comptimeExit() != 1) return 12;
    return 42;
}
"#,
        42,
    );
}

/// `{}`, written or given by a `break` with no operand or a completed
/// `else`-less loop, is rejected by a result type it does not coerce to and
/// by a peer type it does not join.
#[test]
fn the_void_of_a_break_with_no_operand_is_coerced_and_joined() {
    for (body, want) in [
        (
            "const x = while (c) { break 5; };",
            "incompatible types: `comptime_int` and `void`",
        ),
        (
            "const x: u32 = while (c) { break 5; };",
            "expected type `u32`, found `void`",
        ),
        (
            "const x = blk: { if (c) break :blk 5; break :blk; };",
            "incompatible types: `comptime_int` and `void`",
        ),
        (
            "const x: ?u32 = blk: { if (c) break :blk 5; break :blk; };",
            "expected type `?u32`, found `void`",
        ),
        (
            "const x = while (c) { break; } else 7;",
            "incompatible types: `void` and `comptime_int`",
        ),
        (
            "const x: usize = inline for (.{ 1, 2 }, 0..) |v, i| { if (c and v == 2) break i; };",
            "expected type `usize`, found `void`",
        ),
        (
            "const x: u32 = while (c) { break; } else 7;",
            "expected type `u32`, found `void`",
        ),
        (
            "const x: ?u32 = for (0..3) |i| { if (c and i == 2) break @intCast(i); };",
            "expected type `?u32`, found `void`",
        ),
        (
            "const x: u32 = blk: { if (c) break :blk 5; break :blk {}; };",
            "expected type `u32`, found `void`",
        ),
        (
            "const x = blk: { if (c) break :blk 5; break :blk {}; };",
            "incompatible types: `comptime_int` and `void`",
        ),
        (
            "const x = blk: { if (c) break :blk 1.5; break :blk {}; };",
            "incompatible types: `comptime_float` and `void`",
        ),
        (
            "const x = while (c) { if (c) break 5; break {}; };",
            "incompatible types: `comptime_int` and `void`",
        ),
        ("const x: u32 = {};", "expected type `u32`, found `void`"),
    ] {
        let src =
            format!("pub fn main() u8 {{ var c = false; _ = &c; {body} _ = &x; return 42; }}");
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
    }
}

/// `fn pick(kind: u32) u32` with `body`, called with a run-time 2.
fn pick_program(body: &str) -> alloc::string::String {
    format!(
        "fn pick(kind: u32) u32 {{\n{body}\n}}\n\
         pub fn main() u8 {{ var k: u32 = 2; _ = &k; return @intCast(pick(k) + 40); }}"
    )
}

/// Asserts that compiling `src` reports an error containing `want`.
fn assert_rejects(src: &str, want: &str) {
    let errs = compile_errors(src);
    assert!(
        errs.iter().any(|e| e.message.contains(want)),
        "{src}\nwant `{want}`: {errs:?}"
    );
}

/// A `switch` prong, a `catch` or `orelse` payload and handler, a loop's
/// `else`, and a `break` operand are each checked against the result type
/// where they are analyzed, as an `if` branch is.
#[test]
fn every_branch_value_is_checked_against_the_result_type() {
    let pre = "var c: bool = true;\nvar rt_u: u32 = 5;\n\
               fn eu(x: bool) !u32 { return if (x) 1 else error.Bad; }\n";
    for (body, want) in [
        (
            "const b: void = switch (@intFromBool(c)) { 0 => {}, else => rt_u }; _ = b;",
            "expected type `void`, found `u32`",
        ),
        (
            "const d: void = eu(c) catch {}; _ = d;",
            "expected type `void`, found `u32`",
        ),
        (
            "const d: u8 = eu(c) catch rt_u; _ = d;",
            "expected type `u8`, found `u32`",
        ),
        (
            "var o: ?u8 = null; _ = &o; const e: u8 = o orelse rt_u; _ = e;",
            "expected type `u8`, found `u32`",
        ),
        (
            "const f: void = while (c) { break; } else rt_u; _ = f;",
            "expected type `void`, found `u32`",
        ),
        (
            "const f: void = for (0..2) |_| { if (c) break rt_u; }; _ = f;",
            "expected type `void`, found `u32`",
        ),
        (
            "const a: void = blk: { if (c) break :blk {}; break :blk rt_u; }; _ = a;",
            "expected type `void`, found `u32`",
        ),
    ] {
        assert_rejects(&format!("{pre}pub fn main() void {{ {body} }}"), want);
    }
}

/// An error literal coerces to its result type as any value does: an
/// optional or a non-error type is rejected where the literal is.
#[test]
fn an_error_literal_coerces_to_its_result_type_checked() {
    let pre = "var c: bool = true;\n\
               fn eu(x: bool) !u32 { return if (x) 1 else error.Bad; }\n";
    for (decl, want) in [
        (
            "fn f() ?u32 { return error.Bad; }",
            "expected type `?u32`, found `error{Bad}`",
        ),
        (
            "fn f() ?u32 { return eu(c) catch error.Bad; }",
            "expected type `?u32`, found `error{Bad}`",
        ),
        (
            "fn f() ?u32 { var n: u32 = 0; return while (n < 2) : (n += 1) { if (c) break error.Bad; } else {}; }",
            "expected type `?u32`, found `error{Bad}`",
        ),
        (
            "fn f() u32 { return if (c) 1 else error.Bad; }",
            "expected type `u32`, found `error{Bad}`",
        ),
    ] {
        let src = format!("{pre}{decl}\npub fn main() void {{ _ = f(); }}");
        assert_rejects(&src, want);
    }
}

/// As Zig's `coerce_ptr_elem_ty`, a value under `&` coerces to the child of
/// the pointer it gives, except to `anyopaque` and from `T` to `[1]T`: there
/// it keeps its type and the pointer coerces. A place keeps its type.
#[test]
fn the_operand_of_an_address_takes_the_pointer_child_type() {
    run_zig_both(
        r#"
const F = packed struct(u32) { inherit: bool = false, protect: bool = false, _: u30 = 0 };
const G = struct { a: u32, b: u32 };
fn get(p: *const anyopaque) u32 {
    return @as(*const u32, @ptrCast(@alignCast(p))).*;
}
fn geto(p: ?*const anyopaque) u32 {
    return get(p.?);
}
fn getg(p: *const anyopaque) u32 {
    const g: *const G = @ptrCast(@alignCast(p));
    return g.a + g.b;
}
fn ret() *const anyopaque {
    return &F{ .protect = true };
}
const S = struct { p: *const anyopaque };
pub fn main() u8 {
    var bad: u8 = 0;
    var t = true;
    _ = &t;
    if (get(&F{ .protect = true }) != 2) bad += 1;
    if (get(&F{ .protect = t }) != 2) bad += 1;
    if (get(&G{ .a = 3, .b = 4 }) != 3) bad += 1;
    if (getg(&G{ .a = 3, .b = @intFromBool(t) }) != 4) bad += 1;
    if (geto(&F{ .protect = true }) != 2) bad += 1;
    if (geto(&F{ .protect = t }) != 2) bad += 1;
    if (get(ret()) != 2) bad += 1;
    const s = S{ .p = &F{ .protect = true } };
    if (get(s.p) != 2) bad += 1;
    const s2 = S{ .p = &F{ .inherit = t } };
    if (get(s2.p) != 1) bad += 1;
    const arr = [_]*const anyopaque{ &F{ .protect = true }, &F{ .inherit = t } };
    if (get(arr[0]) != 2 or get(arr[1]) != 1) bad += 1;
    const p16: *const u16 = &@as(u8, 5);
    if (p16.* != 5) bad += 1;
    var b8: u8 = 6;
    _ = &b8;
    const q16: *const u16 = &@as(u8, b8);
    if (q16.* != 6) bad += 1;
    const one: *const [1]u32 = &@as(u32, 7);
    if (one[0] != 7) bad += 1;
    const pa: *const [2]u32 = &.{ 1, 2 };
    if (pa[1] != 2) bad += 1;
    const sl: []const u32 = &[_]u32{ 1, 2, 3 };
    if (sl.len != 3 or sl[2] != 3) bad += 1;
    const sl2: []const u32 = &.{ 4, 5 };
    if (sl2.len != 2 or sl2[1] != 5) bad += 1;
    const mp: [*]const u32 = &[2]u32{ 8, 9 };
    if (mp[1] != 9) bad += 1;
    const op: ?*const G = &G{ .a = 1, .b = 2 };
    if (op.?.b != 2) bad += 1;
    const cp: [*c]const u32 = &@as(u32, 11);
    if (cp[0] != 11) bad += 1;
    return bad;
}
"#,
        0,
    );
    run_zig_both(
        r#"
const F = packed struct(u32) { inherit: bool = false, protect: bool = false, _: u30 = 0 };
const G = struct { a: u32, b: u32 };
fn get(p: *const anyopaque) u32 {
    return @as(*const u32, @ptrCast(@alignCast(p))).*;
}
fn take16(p: *const u16) u16 {
    return p.*;
}
fn takeOpt(p: *const ?u32) u32 {
    return p.*.? + 1;
}
fn mk(x: u8) u8 {
    return x + 1;
}
const H = struct { p: *const u16 };
const A = struct { x: u8 = 3 };
fn firstA(p: *const [1]A) u8 {
    return p[0].x;
}
fn iota1() @Vector(1, u8) {
    return .{0};
}
pub fn main() u8 {
    var bad: u8 = 0;
    var b8: u8 = 6;
    _ = &b8;
    if (take16(&@as(u8, b8)) != 6) bad += 1;
    if (take16(&mk(b8)) != 7) bad += 1;
    if (takeOpt(&@as(u32, b8)) != 7) bad += 1;
    const h = H{ .p = &mk(b8) };
    if (h.p.* != 7) bad += 1;
    const arr = [_]*const u16{ &@as(u8, 3), &mk(b8) };
    if (arr[0].* != 3 or arr[1].* != 7) bad += 1;
    const op: ?*const u16 = &mk(b8);
    if (op.?.* != 7) bad += 1;
    var f = F{ .protect = true };
    _ = &f;
    if (get(&f) != 2) bad += 1;
    const g = G{ .a = 5, .b = 6 };
    if (get(&g) != 5) bad += 1;
    if (get(&@as(u32, b8)) != 6) bad += 1;
    const iv: *const [1]u8 = &iota1();
    if (iv[0] != 0) bad += 1;
    const rv: *const [1]u8 = &@as(@Vector(1, u8), @splat(b8));
    if (rv[0] != 6) bad += 1;
    const r2: *const [2]u8 = &@as(@Vector(2, u8), .{ b8, 1 });
    if (r2[0] != 6 or r2[1] != 1) bad += 1;
    const one: *const [1]u32 = &@as(u32, b8);
    if (one[0] != 6) bad += 1;
    if (firstA(&@splat(.{})) != 3) bad += 1;
    const s3: *const [3]u8 = &@splat(b8);
    if (s3[2] != 6) bad += 1;
    var a1 = A{ .x = 4 };
    const pa: *const [1]A = &a1;
    if (pa[0].x != 4) bad += 1;
    a1.x = 9;
    if (pa[0].x != 9) bad += 1;
    return bad;
}
"#,
        0,
    );
}

/// As Zig's `catch |err| switch (err)` and `else |err| switch (err)`, the
/// prongs of a switch on the error capture merge with the payload; a switch
/// on another operand, `orelse`, and a loop's `else` merge on their own.
#[test]
fn a_switch_on_an_error_capture_merges_with_the_payload() {
    run_zig_both(
        r#"
const E = error{ NotFound, OutOfMemory, PathTooLong };
var n: u8 = 0;
fn find() E!u32 {
    return switch (n) {
        0 => error.NotFound,
        1 => error.OutOfMemory,
        2 => error.PathTooLong,
        else => 7,
    };
}
fn viaCatch() error{OutOfMemory}!?u32 {
    return find() catch |err| switch (err) {
        error.NotFound, error.PathTooLong => null,
        error.OutOfMemory => |e| return e,
    };
}
fn viaLabeledCatch() ?u32 {
    const r = find() catch |err| sw: switch (err) {
        error.NotFound => break :sw null,
        else => null,
    };
    return r;
}
fn viaIf() error{OutOfMemory}!?u32 {
    const r = if (find()) |v| v else |err| switch (err) {
        error.NotFound => null,
        error.PathTooLong => null,
        error.OutOfMemory => |e| return e,
    };
    return r;
}
fn viaLabeledIf() ?u32 {
    const r = if (find()) |v| v else |err| sw: switch (err) {
        error.OutOfMemory => break :sw null,
        else => break :sw null,
    };
    return r;
}
var hits: u8 = 0;
fn bumpOnNotFound() void {
    _ = find() catch |err| switch (err) {
        error.NotFound => hits += 1,
        else => {},
    };
}
pub fn main() u8 {
    var bad: u8 = 0;
    n = 0;
    if ((viaCatch() catch return 9) != null or (viaIf() catch return 9) != null) bad += 1;
    if (viaLabeledCatch() != null or viaLabeledIf() != null) bad += 1;
    n = 1;
    if (viaCatch() != error.OutOfMemory or viaIf() != error.OutOfMemory) bad += 1;
    if (viaLabeledCatch() != null or viaLabeledIf() != null) bad += 1;
    n = 3;
    if ((viaCatch() catch return 9).? != 7 or (viaIf() catch return 9).? != 7) bad += 1;
    if (viaLabeledCatch().? != 7 or viaLabeledIf().? != 7) bad += 1;
    bumpOnNotFound();
    n = 0;
    bumpOnNotFound();
    if (hits != 1) bad += 1;
    return bad;
}
"#,
        0,
    );
    let pre = "const E = error{ A, B };\n\
               var n: u8 = 0;\n\
               fn find() E!u32 { return if (n == 0) error.A else if (n == 1) error.B else 7; }\n\
               fn opt() ?u32 { return if (n == 3) 7 else null; }\n";
    for body in [
        "find() catch |err| switch (n) { 0 => if (err == error.A) null else null, else => null }",
        "opt() orelse switch (n) { 0 => null, else => null }",
        "while (n < 9) : (n += 1) { if (n == 5) break n; } else switch (n) { 0 => null, else => null }",
    ] {
        let src = format!("{pre}pub fn main() u8 {{ const r = {body}; _ = r; return 0; }}");
        assert_rejects(
            &src,
            "value with comptime-only type `@TypeOf(null)` depends on runtime control flow",
        );
    }
}

/// As Zig's `resolveAnalyzedBlock`, values of a comptime-only type merged
/// by run-time control flow -- the `break`s of a block, loop, or labeled
/// switch, or the `return`s of an inline call -- are rejected.
#[test]
fn a_comptime_only_value_merged_by_run_time_control_flow_is_rejected() {
    let flow = "depends on runtime control flow";
    for (body, ty) in [
        (
            "const t = blk: { if (kind == 1) break :blk .{ 0, 0 }; break :blk .{ 0, 2 }; }; return t[1];",
            "struct {",
        ),
        (
            "const t = blk: { if (kind == 1) break :blk 1; break :blk 2; }; return t;",
            "comptime_int",
        ),
        (
            "const t = while (true) { if (kind == 1) break 1; break 2; }; return t;",
            "comptime_int",
        ),
        (
            "const t = sw: switch (kind) { 1 => break :sw 1, else => break :sw 2 }; return t;",
            "comptime_int",
        ),
        (
            "const t = sw: switch (kind) { 2 => break :sw 2, else => 2 }; return t;",
            "comptime_int",
        ),
        (
            "const t = blk: { if (kind == 1) break :blk null; break :blk null; }; _ = t; return 2;",
            "@TypeOf(null)",
        ),
    ] {
        let want = format!("value with comptime-only type `{ty}");
        let errs = compile_errors(&pick_program(body));
        assert!(
            errs.iter()
                .any(|e| e.message.contains(&want) && e.message.contains(flow)),
            "{body}: {errs:?}"
        );
    }
    assert_rejects(
        "inline fn f(c: bool) comptime_int { if (c) return 1; return 2; }\n\
         pub fn main() u8 { var c = true; _ = &c; return f(c) + 40; }",
        "value with comptime-only type `comptime_int` depends on runtime control flow",
    );
}

/// As Zig's tuple peer resolution, a field takes its value from comptime-
/// known peers only: a comptime number against a run-time value of that
/// field has no type.
#[test]
fn a_tuple_field_of_a_comptime_number_and_a_run_time_value_conflicts() {
    let want = "struct field `1` has conflicting types";
    assert_rejects(
        "pub fn main() u8 { var k: u32 = 2; var c: bool = true; _ = .{ &k, &c };\n\
         const t = if (c) .{ k, 2 } else .{ k, k }; return @intCast(t[0] + t[1] + 38); }",
        want,
    );
    assert_rejects(
        &pick_program(
            "const t = blk: { switch (kind) { 2 => break :blk .{ kind, 2 }, \
             else => break :blk .{ kind, kind } } }; return t[1];",
        ),
        want,
    );
    assert_rejects(
        "fn rl(x: usize) struct { u32, usize } { return .{ 1, x }; }\n\
         pub fn main() u8 { var c = true; var x: usize = 3; _ = .{ &c, &x };\n\
         const t = if (c) rl(x) else .{ 0, x }; return @intCast(t[0] + t[1] + 38); }",
        "struct field `0` has conflicting types",
    );
}

/// A destructuring resolves each element of the merged tuples as a value of
/// its own, as Zig stores each into its own result, so a comptime number
/// field joins a run-time one.
#[test]
fn a_destructured_merge_resolves_each_element() {
    run_zig_both(
        r#"
fn rl(c: bool, x: usize) struct { u32, usize } {
    return .{ @intFromBool(c), x };
}
fn ifCall(c: bool, x: usize) usize {
    const a, const b = if (c) rl(c, x) else .{ 0, x };
    return a + b;
}
fn ifLiterals(c: bool, k: u32) u32 {
    const a, const b = if (c) .{ k, 2 } else .{ k, k };
    return a + b;
}
fn block(c: bool, k: u32) u32 {
    const a, const b = blk: {
        if (c) break :blk .{ k, 2 };
        break :blk .{ k, k };
    };
    return a + b;
}
fn labeledSwitch(k: u32) u32 {
    const a, const b = sw: switch (k) {
        2 => break :sw .{ k, 2 },
        else => break :sw .{ k, k },
    };
    return a + b;
}
fn plainSwitch(k: u32) u32 {
    const a, const b = switch (k) {
        2 => .{ k, 2 },
        else => .{ k, k },
    };
    return a + b;
}
pub fn main() u8 {
    var c = true;
    var k: u32 = 3;
    var x: usize = 3;
    _ = .{ &c, &k, &x };
    if (ifCall(c, x) != 4 or ifCall(!c, x) != 3) return 1;
    if (ifLiterals(c, k) != 5 or ifLiterals(!c, k) != 6) return 2;
    if (block(c, k) != 5 or block(!c, k) != 6) return 3;
    if (labeledSwitch(2) != 4 or labeledSwitch(k) != 6) return 4;
    if (plainSwitch(2) != 4 or plainSwitch(k) != 6) return 5;
    return 42;
}
"#,
        42,
    );
}

/// As Zig's `coerceExtra`, an error union converts to another error union
/// only in memory, comptime-known or not.
#[test]
fn an_error_union_converts_to_another_only_in_memory() {
    assert_rejects(
        "pub fn main() u8 { var x: error{A}!u8 = 1; _ = &x; const y: error{A}!u32 = x;\n\
         return @intCast((y catch 0) + 41); }",
        "expected type `error{A}!u32`, found `error{A}!u8`",
    );
    let comptime = "expected type `error{A}!u32`, found `error{A}!comptime_int`";
    assert_rejects(
        "pub fn main() u8 { const x: error{A}!comptime_int = 1; const y: error{A}!u32 = x;\n\
         return @intCast((y catch 0) + 41); }",
        comptime,
    );
    assert_rejects(
        &pick_program(
            "const t = blk: { if (kind == 1) break :blk @as(error{A}!comptime_int, 1); \
             if (kind == 2) break :blk 2; break :blk kind; }; return t catch 0;",
        ),
        comptime,
    );
}

/// Merges that comptime control flow decides, a labeled switch whose one
/// result is a comptime number, and error set widening are accepted.
#[test]
fn comptime_merges_and_one_result_labeled_switches_are_accepted() {
    run_zig_both(
        r#"
fn pick(comptime c: bool) type {
    return blk: {
        if (c) break :blk u8;
        break :blk u16;
    };
}
fn pick2(comptime n: u32) type {
    return blk: {
        if (n == 0) break :blk u8;
        if (n == 1) break :blk u16;
        break :blk u32;
    };
}
const T3 = blk: {
    var i: u32 = 0;
    while (i < 3) : (i += 1) {
        if (i == 2) break :blk u8;
    }
    break :blk u16;
};
const T4 = for (.{ u8, u16, u32 }) |t| {
    if (@sizeOf(t) == 2) break t;
} else void;
fn T5(comptime n: u32) type {
    var i: u32 = 0;
    return while (i < 4) : (i += 1) {
        if (i == n) break u64;
    } else u8;
}
fn T7(comptime n: u32) type {
    return inline for (.{ u8, u16, u32 }, 0..) |t, i| {
        if (i == n) break t;
    } else void;
}
fn T6(comptime n: u32) type {
    return sw: switch (n) {
        0 => break :sw u8,
        1 => continue :sw 0,
        else => u32,
    };
}
fn switchBreak(kind: u32) u32 {
    const t = sw: switch (kind) {
        2 => break :sw 2,
        else => unreachable,
    };
    return t;
}
fn switchContinueBreak(kind: u32) u32 {
    const t = sw: switch (kind) {
        0 => continue :sw 2,
        2 => break :sw 2,
        else => unreachable,
    };
    return t;
}
fn switchContinueProng(kind: u32) u32 {
    const t = sw: switch (kind) {
        0 => continue :sw 2,
        else => 2,
    };
    return t;
}
fn widen(x: error{A}!u32) u32 {
    const y: anyerror!u32 = x;
    const z: error{ A, B }!u32 = x;
    return (y catch 0) + (z catch 0);
}
pub fn main() u8 {
    if (pick(true) != u8 or pick(false) != u16) return 1;
    if (pick2(1) != u16 or pick2(5) != u32) return 2;
    if (T3 != u8 or T4 != u16) return 3;
    if (T5(2) != u64 or T5(9) != u8) return 4;
    if (T6(1) != u8 or T6(7) != u32) return 5;
    if (T7(1) != u16 or T7(5) != void) return 6;
    var k: u32 = 2;
    _ = &k;
    if (switchBreak(k) + switchContinueBreak(k) + switchContinueProng(k) != 6) return 7;
    if (switchContinueBreak(0) != 2 or switchContinueProng(0) != 2) return 8;
    if (widen(k) != 4) return 9;
    return 42;
}
"#,
        42,
    );
}

#[test]
fn an_inferred_error_set_holds_the_errors_its_function_returns() {
    run_zig_both(
        r#"
const std = @import("std");
const S = struct {
    fn foo() !void {
        return @This().bar();
    }
    fn bar() !void {
        return error.Bad;
    }
    fn baz() !void {
        return quux();
    }
    fn quux() anyerror!void {}
    fn f1() !void {
        var a = true;
        _ = &a;
        if (a) return error.Foo;
        return error.Bar;
    }
    fn f2() !void {
        try @This().f1();
    }
    fn x(n: u8) !u8 {
        if (n == 0) return error.Zero;
        return try x(n - 1);
    }
    fn none() !u8 {
        return 7;
    }
    fn noErrdefer() !u8 {
        errdefer @compileError("no error path");
        return try none();
    }
    var left: u8 = 3;
    fn loop() !noreturn {
        while (true) {
            left -= 1;
            if (left == 0) return error.Done;
        }
    }
};
pub fn main() u8 {
    const FooError = @typeInfo(@typeInfo(@TypeOf(S.foo)).@"fn".return_type.?).error_union.error_set;
    const BarError = @typeInfo(@typeInfo(@TypeOf(S.bar)).@"fn".return_type.?).error_union.error_set;
    const BazError = @typeInfo(@typeInfo(@TypeOf(S.baz)).@"fn".return_type.?).error_union.error_set;
    if (BarError == error{Bad}) return 1;
    if (FooError == anyerror or BarError == anyerror or BazError == anyerror) return 2;
    if (FooError == BarError or FooError == BazError or BarError == BazError) return 3;
    const names = @typeInfo(BarError).error_set.error_names.?;
    if (names.len != 1 or !std.mem.eql(u8, names[0], "Bad")) return 4;
    if (@typeInfo(BazError).error_set.error_names != null) return 5;
    S.f2() catch |err| switch (err) {
        error.Foo => {},
        error.Bar => return 6,
    };
    const v = S.none() catch @compileError("no error to catch");
    if (S.none()) |w| {
        if (w != v) return 7;
    } else |_| @compileError("no error to branch on");
    if ((S.noErrdefer() catch 0) != 7) return 8;
    if (S.loop()) {
        @compileError("no payload to branch on");
    } else |err| if (err != error.Done) return 9;
    _ = S.x(3) catch |e| switch (e) {
        error.Zero => return 0,
    };
    return 10;
}
"#,
        0,
    );
    for (src, want) in [
        (
            "fn r() !void { const E = @typeInfo(@typeInfo(@TypeOf(r)).@\"fn\".return_type.?).error_union.error_set; _ = @typeInfo(E); }\npub fn main() void { r() catch {}; }",
            "unable to resolve inferred error set",
        ),
        (
            "pub fn main() u8 { var e: anyerror = error.A; _ = &e; return switch (e) { error.A => 1 }; }",
            "else prong required when switching on type 'anyerror'",
        ),
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn a_comptime_return_of_an_error_from_an_optional_payload_function_is_the_error() {
    run_zig_both(
        r#"
fn getE() anyerror!?i32 {
    return error.Failure;
}
fn f() !i32 {
    _ = try getE();
    return 1;
}
fn a() anyerror!?i32 {
    const b = error.A;
    return b;
}
fn b2(c: bool) anyerror!?i32 {
    return if (c) error.B else null;
}
fn isErr(v: anyerror!?i32) u8 {
    return if (v) |_| 0 else |_| 1;
}
pub fn main() u8 {
    const failed: u8 = comptime if (f()) |_| 0 else |_| 1;
    return comptime isErr(a()) + isErr(b2(true)) + isErr(b2(false)) + failed;
}
"#,
        3,
    );
}

#[test]
fn an_error_union_equals_an_error_it_holds() {
    run_zig_both(
        r#"
fn errorable(x: bool) anyerror!i32 {
    if (x) return 3;
    return error.Failure;
}
pub fn main() u8 {
    var t = false;
    _ = &t;
    var r: u8 = 0;
    if (error.Failure == errorable(t)) r += 1;
    if (errorable(t) == error.Failure) r += 2;
    if (errorable(!t) == error.Failure) r += 100;
    if (errorable(!t) != error.Failure) r += 32;
    if (comptime (error.Failure == errorable(false))) r += 4;
    if (comptime (errorable(false) == error.Failure)) r += 8;
    if (comptime (errorable(true) != error.Failure)) r += 16;
    return r;
}
"#,
        63,
    );
}

#[test]
fn an_optional_error_set_is_the_error_set_with_zero_for_null() {
    run_zig_both(
        r#"
const E = error{ A, B };
fn get(x: u8) ?anyerror {
    return switch (x) {
        0 => null,
        1 => error.A,
        else => error.B,
    };
}
const S = struct { a: u8, e: ?E, b: u8 };
pub fn main() u8 {
    if (@sizeOf(?anyerror) != @sizeOf(anyerror) or @sizeOf(?E) != 2) return 1;
    var x: u8 = 0;
    _ = &x;
    if (get(x) != null) return 2;
    if (get(x + 1).? != error.A) return 3;
    const e = get(x + 2) orelse return 4;
    if (e != error.B) return 5;
    var s: S = .{ .a = 1, .e = null, .b = 2 };
    _ = &s;
    if (s.e != null) return 6;
    s.e = error.B;
    if (s.e.? != error.B or s.a != 1 or s.b != 2) return 7;
    const c: ?E = comptime blk: {
        var o: ?E = null;
        o = error.A;
        break :blk o;
    };
    if (c.? != error.A) return 8;
    if (if (get(x)) |_| true else false) return 9;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn the_code_of_an_error_of_a_one_member_set_is_comptime_known() {
    run_zig_both(
        r#"
fn check(x: error{A}, comptime value: u16) u8 {
    if (@intFromError(x) != value) @compileError("the code is known");
    return 1;
}
fn none(x: error{}) u16 {
    return @intFromError(x);
}
pub fn main() u8 {
    var e: error{A} = error.A;
    _ = &e;
    const n: u8 = if (3 > 2) 2 else @compileError("constants compare at comptime");
    return check(e, @intFromError(error.A)) + n + @intFromBool(@TypeOf(none) == fn (error{}) u16);
}
"#,
        4,
    );
}

#[test]
fn an_error_cast_keeps_the_error_under_its_result_type() {
    run_zig_both(
        r#"
fn retErrUnion() anyerror!i32 {
    return 1234;
}
fn setToUnion(set: error{ A, B }) error{A}!i32 {
    return @errorCast(set);
}
fn own(b: bool) !void {
    if (b) return @errorCast(error.Bad);
}
pub fn main() u8 {
    const casted: error{Bad}!i32 = @errorCast(retErrUnion());
    const v = casted catch return 1;
    if (v != 1234) return 2;
    if (setToUnion(error.A)) |_| return 3 else |e| if (e != error.A) return 4;
    if (comptime setToUnion(error.A)) |_| return 5 else |e| if (e != error.A) return 6;
    own(false) catch return 7;
    if (own(true)) |_| return 8 else |e| if (e != error.Bad) return 9;
    const names = @typeInfo(@typeInfo(@TypeOf(own(false))).error_union.error_set).error_set.error_names.?;
    if (names.len != 1) return 10;
    return 0;
}
"#,
        0,
    );
    for (body, want) in [
        (
            "var u: anyerror!u8 = 1; _ = &u; const e: anyerror = @errorCast(u); _ = e;",
            "cannot cast an error union type to error set",
        ),
        (
            "var u: anyerror!u8 = 1; _ = &u; const e: anyerror!u16 = @errorCast(u); _ = e;",
            "payload types of error unions must match",
        ),
        (
            "var s: error{A} = error.A; _ = &s; const e: error{B} = @errorCast(s); _ = e;",
            "have no common errors",
        ),
        (
            "const e: error{A} = comptime @errorCast(@as(error{ A, B }, error.B)); _ = e;",
            "'error.B' not a member of error set",
        ),
    ] {
        let src = alloc::format!("pub fn main() void {{ {body} }}");
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn an_error_named_on_anyerror_has_the_set_of_that_error() {
    run_zig_both(
        r#"
pub fn main() u8 {
    const E1 = @TypeOf(error.Foo);
    if (@TypeOf(E1.Foo) != E1) return 1;
    const E2 = error{ A, B, C };
    if (@TypeOf(E2.A) != E2) return 2;
    if (@TypeOf(@field(anyerror, "NotFound")) != error{NotFound}) return 3;
    if (@TypeOf(anyerror.Other) != error{Other}) return 4;
    if (anyerror.Other != error.Other) return 5;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn index_of_sentinel_counts_the_elements_before_the_sentinel() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    const s: [*:0]const u8 = "abcd";
    const w = [_:7]u16{ 1, 2, 3 };
    return @intCast(std.mem.indexOfSentinel(u8, 0, s) * 10 + std.mem.indexOfSentinel(u16, 7, &w));
}
"#,
        43,
    );
}

#[test]
fn a_comptime_method_call_on_a_global_var_takes_the_global() {
    run_zig_both(
        r#"
const S = struct {
    n: u8,
    fn get(s: *S) Handle {
        return .{ .ptr = s };
    }
};
const Handle = struct {
    ptr: *S,
    fn bump(self: Handle) void {
        self.ptr.n += 1;
    }
};
var inst: S = undefined;
const h = inst.get();
pub fn main() u8 {
    inst = .{ .n = 5 };
    h.bump();
    return if (h.ptr == &inst) inst.n else 100 + inst.n;
}
"#,
        6,
    );
}

#[test]
fn equal_anonymous_constants_share_one_address() {
    run_zig_both(
        r#"
const Pair = struct { s: []const u8, n: u8 };
const opt: ?[:0]const u8 = "bar";
fn viaCapture() [:0]const u8 {
    if (opt) |val| return val;
    return "";
}
fn empty() []const u8 {
    return &[_]u8{};
}
pub fn main() u8 {
    var arr = [_][]const u8{ "a", "b" };
    _ = &arr;
    const exp: []const []const u8 = &.{ "a", "b" };
    const e: []const u8 = &[_]u8{};
    const lit: [:0]const u8 = "bar";
    var r: u8 = 0;
    if (arr[0].ptr == exp[0].ptr) r += 1;
    if (arr[1].ptr == exp[1].ptr) r += 2;
    if (e.ptr == empty().ptr) r += 4;
    const p: *const Pair = &.{ .s = "a", .n = 1 };
    const q: *const Pair = &.{ .s = "a", .n = 1 };
    if (p == q) r += 8;
    if (viaCapture().ptr == lit.ptr) r += 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn a_compound_assignment_evaluates_its_place_once() {
    run_zig_both(
        r#"
var calls: u8 = 0;
var cell: u8 = 10;
var arr = [_]u8{ 1, 2, 3 };
const P = struct { a: u8, b: u8 };
var ps = [_]P{ .{ .a = 1, .b = 2 }, .{ .a = 3, .b = 4 } };
fn get() ?*u8 {
    calls += 1;
    return &cell;
}
fn idx() usize {
    calls += 1;
    return 1;
}
fn ptr() *u8 {
    calls += 1;
    return &cell;
}
fn slice() []P {
    calls += 1;
    return &ps;
}
pub fn main() u8 {
    get().?.* += 1;
    ptr().* += 1;
    arr[idx()] += 5;
    slice()[idx()].b *= 3;
    return calls * 10 + cell - 12 + arr[1] - 7 + ps[1].b - 12;
}
"#,
        50,
    );
}

/// A comptime atomic operation accesses the pointer's place. A failed
/// compare-exchange returns the stored value without changing it.
#[test]
fn atomic_operations_at_comptime() {
    run_zig_both(
        r#"
const std = @import("std");
const order: std.builtin.AtomicOrder = .seq_cst;
fn check() u8 {
    var x: u32 = 5;
    if (@atomicRmw(u32, &x, .Add, 3, order) != 5) return 1;
    if (@atomicLoad(u32, &x, .acquire) != 8) return 2;
    if (@cmpxchgWeak(u32, &x, 0, 9, order, .monotonic).? != 8) return 3;
    if (@cmpxchgStrong(u32, &x, 8, 12, order, .monotonic) != null) return 4;
    if (x != 12) return 5;
    var a = [_]u8{ 0, 0 };
    @atomicStore(u8, &a[1], 255, .release);
    if (@atomicRmw(u8, &a[1], .Add, 2, order) != 255 or a[1] != 1) return 6;
    if (@atomicRmw(u8, &a[1], .Nand, 1, order) != 1 or a[1] != 254) return 7;
    var f: f32 = 0.5;
    if (@atomicRmw(f32, &f, .Add, 2.0, order) != 0.5 or f != 2.5) return 8;
    var p: *u8 = &a[0];
    if (@cmpxchgStrong(*u8, &p, &a[0], &a[1], order, order) != null or p != &a[1]) return 9;
    const y: u32 = 42;
    return @intCast(@atomicLoad(u32, &y, .monotonic));
}
pub fn main() u8 {
    comptime var x: u32 = 5;
    _ = @atomicRmw(u32, &x, .Add, 3, .seq_cst);
    if (@atomicLoad(u32, &x, .seq_cst) != 8) return 10;
    return comptime check();
}
"#,
        42,
    );
    let errs = compile_errors(
        "var g: u8 = 3; comptime { _ = @atomicLoad(u8, &g, .acquire); } pub fn main() void {}",
    );
    assert!(
        errs.iter()
            .any(|e| e.message.contains("unable to evaluate comptime")),
        "{errs:?}"
    );
    for (stmt, want) in [
        (
            "_ = @atomicLoad(u8, &x, .release);",
            "must not be release or acq_rel",
        ),
        (
            "@atomicStore(u8, &x, 3, .acquire);",
            "must not be acquire or acq_rel",
        ),
        (
            "_ = @atomicRmw(u8, &x, .Add, 3, .unordered);",
            "must not be unordered",
        ),
        (
            "_ = @cmpxchgStrong(u8, &x, 3, 4, .monotonic, .seq_cst);",
            "must be no stricter than success",
        ),
        (
            "_ = @cmpxchgWeak(u8, &x, 3, 4, .seq_cst, .release);",
            "must not be release or acq_rel",
        ),
    ] {
        let src = format!("pub fn main() void {{ comptime {{ var x: u8 = 1; {stmt} }} }}");
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
}

#[test]
fn pointer_vectors_convert_and_single_vector_pointers_index_their_lanes() {
    run_zig_both(
        r#"
fn check() u8 {
    const i: i16 = @intFromFloat(-12);
    if (i != -12 or @as(comptime_int, @intFromFloat(2)) != 2) return 1;
    var a: @Vector(3, *anyopaque) = .{ @ptrFromInt(16), @ptrFromInt(32), @ptrFromInt(48) };
    _ = &a;
    const b = @intFromPtr(a);
    if (@TypeOf(b) != @Vector(3, usize) or b[0] != 16 or b[2] != 48) return 2;
    var v: @Vector(2, u32) = .{ 12, 34 };
    const p = &v;
    p[1] = p[0] + 5;
    if (@TypeOf(p[0]) != u32 or v[1] != 17) return 3;
    return 42;
}
pub fn main() u8 { return if ((comptime check()) == 42 and check() == 42) 0 else 1; }
"#,
        0,
    );
}

#[test]
fn known_float_comparisons_preserve_the_other_operands_effects() {
    run_zig_both(
        r#"
const std = @import("std");
var count: usize = 0;
fn tick() u32 {
    count += 1;
    return 10;
}
fn check(x: i32, y: f32) u8 {
    const inf = std.math.inf(f64);
    const nan = std.math.nan(f32);
    if (!(nan != y) or nan >= y or y < nan) comptime unreachable;
    if (!(inf > x) or -inf >= x or x < -inf) comptime unreachable;
    if (x == 10.5 or !(x != -0.5)) comptime unreachable;
    if (x < 10.0 or x > 10.0 or x != 10.0) return 2;
    if (tick() > inf or tick() == nan) return 3;
    return if (count == 2) 42 else 4;
}
pub fn main() u8 { return if (check(10, 1) == 42) 0 else 1; }
"#,
        0,
    );
}

#[test]
fn the_single_shift_amount_of_a_zero_bit_integer_is_zero() {
    run_zig_both(
        r#"
fn check(x: u0, y: u0) u0 { return (x << y) | (x >> 0) | @shlExact(x, y) | @shrExact(x, 0); }
pub fn main() u8 { return check(0, 0) | (comptime check(0, 0)); }
"#,
        0,
    );
}

#[test]
fn abs_preserves_the_corresponding_unsigned_integer_type() {
    run_zig_both(
        r#"
fn testOne(comptime S: type, comptime U: type, x: S) bool {
    const y = @abs(x);
    return @TypeOf(y) == U and y == 1;
}
fn check() bool {
    return testOne(isize, usize, -1) and testOne(c_short, c_ushort, -1) and
        testOne(c_int, c_uint, -1) and testOne(c_long, c_ulong, -1) and
        testOne(c_longlong, c_ulonglong, -1);
}
pub fn main() u8 { return if ((comptime check()) and check()) 42 else 1; }
"#,
        42,
    );
}

#[test]
fn comptime_atomics_read_and_update_the_same_slot() {
    run_zig_both(
        r#"
const Pair = packed struct(u16) { lo: u8, hi: u8 };
fn check() u8 {
    var x: u8 = undefined;
    @atomicStore(u8, &x, 255, .release);
    if (@atomicLoad(u8, &x, .acquire) != 255) return 1;
    if (@atomicRmw(u8, &x, .Add, 3, .monotonic) != 255 or x != 2) return 2;
    if (@atomicRmw(u8, &x, .Nand, 2, .seq_cst) != 2 or x != 253) return 3;
    if (@cmpxchgWeak(u8, &x, 1, 8, .acq_rel, .acquire).? != 253 or x != 253) return 4;
    if (@cmpxchgStrong(u8, &x, 253, 5, .seq_cst, .seq_cst) != null or x != 5) return 5;
    var y: f32 = 1.5;
    if (@atomicRmw(f32, &y, .Sub, 2, .seq_cst) != 1.5 or y != -0.5) return 6;
    if (@atomicRmw(f32, &y, .Max, 2, .seq_cst) != -0.5 or y != 2) return 7;
    var p: Pair = .{.lo = 3, .hi = 7};
    const prev = @atomicRmw(Pair, &p, .Xchg, .{.lo = 9, .hi = 2}, .seq_cst);
    if (prev.hi != 7 or p.lo != 9) return 8;
    var z: u128 = (1 << 127) + 77;
    if (@atomicRmw(u128, &z, .Xor, 77, .seq_cst) != (1 << 127) + 77 or z != 1 << 127) return 9;
    return 42;
}
pub fn main() u8 { return comptime check(); }
"#,
        42,
    );
}

#[test]
fn a_wide_atomic_load_never_exchanges_read_only_storage() {
    run_zig_both(
        r#"
const value: u128 = (1 << 99) | 42;
pub fn main() u8 {
    const n = @atomicLoad(u128, &value, .seq_cst);
    return if (n == value) 42 else 0;
}
"#,
        42,
    );
    let errors = compile_errors(
        r#"
export fn read(p: *const u128) u8 {
    return @truncate(@atomicLoad(u128, p, .acquire));
}
pub fn main() u8 { return 0; }
"#,
    );
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("requires a writable pointer")),
        "{errors:?}"
    );
}

#[test]
fn atomic_128_bit_operations_keep_both_halves() {
    run_zig_both(
        r#"
const X: u128 = (@as(u128, 1) << 120) | 17;
fn check() u8 {
    var x: u128 = 4;
    @atomicStore(u128, &x, X, .release);
    if (@atomicLoad(u128, &x, .acquire) != X) return 1;
    if (@cmpxchgWeak(u128, &x, 17, 1, .seq_cst, .acquire).? != X or x != X) return 2;
    if (@cmpxchgStrong(u128, &x, X, 0, .monotonic, .monotonic) != null or x != 0) return 3;
    if (@atomicRmw(u128, &x, .Sub, 1, .seq_cst) != 0 or x != ~@as(u128, 0)) return 4;
    if (@atomicRmw(u128, &x, .Add, X, .seq_cst) != ~@as(u128, 0) or x != X - 1) return 5;
    if (@atomicRmw(u128, &x, .Nand, X, .seq_cst) != X - 1 or x != ~(X - 1)) return 6;
    if (@atomicRmw(u128, &x, .Min, X, .seq_cst) != ~(X - 1) or x != X) return 7;
    var s: i128 = -1;
    if (@atomicRmw(i128, &s, .Max, X, .seq_cst) != -1 or s != X) return 8;
    return 42;
}
pub fn main() u8 { if (comptime check() != 42) return 9; return check(); }
"#,
        42,
    );
}

#[test]
fn atomic_orders_are_checked_at_comptime() {
    for (operation, message) in [
        ("_ = @atomicLoad(u32, &x, .release);", "must not be release"),
        ("@atomicStore(u32, &x, 1, .acquire);", "must not be acquire"),
        (
            "_ = @atomicRmw(u32, &x, .Add, 1, .unordered);",
            "must not be unordered",
        ),
        (
            "_ = @cmpxchgWeak(u32, &x, 0, 1, .monotonic, .seq_cst);",
            "must be no stricter than success",
        ),
    ] {
        let errors = compile_errors(&format!("comptime {{ var x: u32 = 0; {operation} }}"));
        assert!(
            errors.iter().any(|e| e.message.contains(message)),
            "{operation}: {errors:?}"
        );
    }
}

#[test]
fn atomic_rmw_takes_every_operation_and_type() {
    run_zig_both(
        r#"
const Op = @import("std").builtin.AtomicRmwOp;
fn rmw(comptime T: type, p: *T, comptime op: Op, v: T) T {
    return @atomicRmw(T, p, op, v, .seq_cst);
}
var cell: u8 = 0;
var other: u8 = 0;
pub fn main() u8 {
    var r: u32 = 0;
    var x: usize = 5;
    if (rmw(usize, &x, .Min, 0) == 5 and x == 0) r |= 1;
    if (rmw(usize, &x, .Max, 10) == 0 and x == 10) r |= 2;
    var n: i8 = 0b0110;
    if (rmw(i8, &n, .Nand, 0b0011) == 0b0110 and n == ~@as(i8, 0b0010)) r |= 4;
    var p: ?*u8 = &cell;
    if (@cmpxchgStrong(?*u8, &p, &cell, &other, .seq_cst, .seq_cst) == null and p == &other) r |= 8;
    if (@cmpxchgStrong(?*u8, &p, &cell, null, .seq_cst, .seq_cst).? == &other) r |= 16;
    var h: f16 = 1.5;
    if (@atomicRmw(f16, &h, .Add, 2.0, .seq_cst) == 1.5 and h == 3.5) r |= 32;
    var g: f32 = 1.5;
    if (@atomicRmw(f32, &g, .Max, 2.0, .seq_cst) == 1.5 and @atomicLoad(f32, &g, .seq_cst) == 2.0) r |= 64;
    var d: f64 = 5.0;
    if (@atomicRmw(f64, &d, .Sub, 1.5, .seq_cst) == 5.0 and d == 3.5) r |= 128;
    var o: u3 = 7;
    if (@atomicRmw(u3, &o, .Add, 2, .seq_cst) == 7 and o == 1) r |= 256;
    var q: i16 = -300;
    if (@atomicRmw(i16, &q, .Min, -400, .seq_cst) == -300 and @atomicLoad(i16, &q, .seq_cst) == -400) r |= 512;
    var b: i8 = -1;
    if (@cmpxchgStrong(i8, &b, -1, 4, .seq_cst, .seq_cst) == null and b == 4) r |= 1024;
    return if (r == 2047) 42 else 1;
}
"#,
        42,
    );
}

#[test]
fn atomic_rmw_rejects_an_operation_its_type_does_not_take() {
    for (body, want) in [
        (
            "var e: enum { a, b } = .a; _ = @atomicRmw(@TypeOf(e), &e, .Add, .b, .seq_cst);",
            "@atomicRmw with enum only allowed with .Xchg",
        ),
        (
            "var t = false; _ = @atomicRmw(bool, &t, .Or, true, .seq_cst);",
            "@atomicRmw with bool only allowed with .Xchg",
        ),
        (
            "var f: f32 = 0; _ = @atomicRmw(f32, &f, .Nand, 1, .seq_cst);",
            "@atomicRmw with float only allowed with .Xchg, .Add, .Sub, .Max, and .Min",
        ),
        (
            "var x: u8 = 0; _ = @atomicRmw(u8, &x, .Swap, 1, .seq_cst);",
            "enum `std.builtin.AtomicRmwOp` has no member named `Swap`",
        ),
    ] {
        let errs = compile_errors(&format!("pub fn main() void {{ {body} }}"));
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{body}: {errs:?}"
        );
    }
}

#[test]
fn an_unlabeled_break_in_a_labeled_switch_leaves_the_loop() {
    run_zig_both(
        r#"
fn fails(i: u32) !void {
    if (i == 7) return error.Full;
}
pub fn main() u8 {
    var i: u32 = 0;
    var sum: u32 = 0;
    while (i < 20) : (i += 1) {
        const v: u32 = sw: switch (i % 3) {
            0 => {
                if (i == 3) continue;
                fails(i) catch break;
                break :sw i;
            },
            1 => {
                fails(i) catch break;
                continue :sw 2;
            },
            else => break :sw 100,
        };
        sum += v;
    }
    // i = 0, 1, 2, 4, 5, 6 add 0 + 100 + 100 + 100 + 100 + 6; i = 3 adds nothing; i = 7 stops.
    return @intCast(i * 10 + sum - 400);
}
"#,
        76,
    );
}

#[test]
fn a_loop_with_a_break_continues_past_a_noreturn_else() {
    run_zig_both(
        r#"
var hits: u32 = 0;
fn f(xs: []const u32) u32 {
    for (xs) |x| (if (x == 1) break) else unreachable;
    hits += 1;
    return 7;
}
fn w(xs: []const u32) u32 {
    var i: usize = 0;
    while (i < xs.len) : (i += 1) {
        if (xs[i] == 1) break;
    } else return 3;
    return 7;
}
fn outer(n: u32) u32 {
    var i: u32 = 0;
    o: while (i < 5) : (i += 1) {
        for (0..5) |j| {
            if (i * j == n) break :o;
        }
    } else return 3;
    return 7;
}
pub fn main() u8 {
    const xs = [_]u32{ 0, 1, 2 };
    const ys = [_]u32{ 0, 2 };
    var r: u32 = 0;
    if (f(&xs) == 7 and hits == 1) r |= 1;
    if (w(&xs) == 7 and w(&ys) == 3) r |= 2;
    if (outer(6) == 7 and outer(100) == 3) r |= 4;
    return @intCast(r);
}
"#,
        7,
    );
}

#[test]
fn packed_structs_compare_by_their_bits() {
    run_zig_both(
        r#"
const P = packed struct(u32) { n: bool, pad: u31 = 0 };
const W = packed struct(u128) { lo: u64, hi: u64 };
const T = packed struct { a: u20, b: u4 };
pub fn main() u8 {
    var r: u32 = 0;
    var x: P = .{ .n = false };
    var y: P = .{ .n = true };
    _ = .{ &x, &y };
    if (x != y and !(x == y) and x == x) r |= 1;
    var w1: W = .{ .lo = 1, .hi = 2 };
    var w2: W = .{ .lo = 1, .hi = 3 };
    _ = .{ &w1, &w2 };
    if (w1 != w2) r |= 2;
    w2.hi = 2;
    if (w1 == w2) r |= 4;
    var t1: T = .{ .a = 5, .b = 1 };
    var t2: T = .{ .a = 5, .b = 2 };
    _ = .{ &t1, &t2 };
    if (t1 != t2 and t1 == T{ .a = 5, .b = 1 }) r |= 8;
    var o1: ?P = x;
    var o2: ?P = y;
    _ = .{ &o1, &o2 };
    if (o1 != o2 and o1 == o1 and o1 != null) r |= 16;
    return @intCast(r);
}
"#,
        31,
    );
}

#[test]
fn equality_rejects_a_type_that_is_not_self_comparable() {
    for (decl, want) in [
        (
            "const S = struct { a: u32 }; var x: S = .{ .a = 1 };",
            "`root.main.S`",
        ),
        (
            "const S = struct { a: u32 }; var x: ?S = .{ .a = 1 };",
            "`?root.main.S`",
        ),
        ("var x: [2]u8 = .{ 1, 2 };", "`[2]u8`"),
        ("var b: [2]u8 = .{ 1, 2 }; var x: []u8 = &b;", "`[]u8`"),
    ] {
        let src = format!("pub fn main() void {{ {decl} _ = &x; _ = x == x; }}");
        let errs = compile_errors(&src);
        let op = "operator == not allowed for type `";
        let hit = |m: &str| m.starts_with(op) && m.ends_with(want);
        assert!(errs.iter().any(|e| hit(&e.message)), "{decl}: {errs:?}");
    }
}

#[test]
fn a_break_operand_is_evaluated_before_the_defers_it_runs() {
    run_zig_both(
        r#"
var open: bool = false;
var log: u32 = 0;
fn stat() !u32 {
    if (!open) return error.BadFd;
    return 5;
}
fn note(d: u32) void {
    log = log * 10 + d;
}
fn closes() !u32 {
    const v = blk: {
        open = true;
        defer open = false;
        break :blk try stat();
    };
    return v;
}
fn reads() u32 {
    var x: u32 = 4;
    const v = blk: {
        defer x += 1;
        break :blk x;
    };
    return v * 10 + x;
}
fn nested(n: u32) u32 {
    var hold: u32 = 0;
    const v = outer: {
        defer hold += 100;
        {
            hold = 7;
            defer hold = 0;
            if (n > 0) break :outer hold + n;
        }
        break :outer 0;
    };
    return v + hold;
}
pub fn main() u8 {
    var r: u32 = 0;
    if ((closes() catch 0) == 5) r |= 1;
    if (reads() == 45) r |= 2;
    blk: {
        defer note(2);
        break :blk note(1);
    }
    if (log == 12) r |= 4;
    if (nested(3) == 110) r |= 8;
    return @intCast(r);
}
"#,
        15,
    );
}

#[test]
fn an_error_union_is_the_payload_of_an_error_union_of_it() {
    run_zig_both(
        r#"
const E = error{ A, B, Canceled };
const Stream = struct { fd: i32 };
fn wrap(x: E!Stream) error{Canceled}!(E!Stream) {
    return x;
}
fn conn(ok: bool) E!Stream {
    if (ok) return .{ .fd = 7 };
    return error.B;
}
fn enqueue(ok: bool) error{Canceled}!(E!Stream) {
    const result = conn(ok) catch |err| switch (err) {
        error.Canceled => |e| return e,
        else => |e| e,
    };
    if (@TypeOf(result) != error{ A, B }!Stream) return error.Canceled;
    return result;
}
pub fn main() u8 {
    var r: u8 = 0;
    const b = wrap(error.B) catch return 101;
    if (b) |_| {} else |e| {
        if (e == error.B) r |= 1;
    }
    const a = wrap(.{ .fd = 7 }) catch return 102;
    if (a) |s| {
        if (s.fd == 7) r |= 2;
    } else |_| {}
    if (enqueue(true) catch return 103) |s| {
        if (s.fd == 7) r |= 4;
    } else |_| {}
    if (enqueue(false) catch return 104) |_| {} else |e| {
        if (e == error.B) r |= 8;
    }
    return r;
}
"#,
        15,
    );
}

#[test]
fn an_enum_literal_resolves_under_the_peer_type_of_its_branch() {
    run_zig_both(
        r#"
const TE = enum { none, chunked, other };
const U = union(enum) { a: u32, b, c };
noinline fn orelse_(o: ?TE) u8 {
    return @intFromEnum(o orelse .chunked);
}
noinline fn cmp(o: ?TE) bool {
    return .other == (o orelse .other);
}
noinline fn if_(c: bool, t: TE) u8 {
    return @intFromEnum(if (c) t else .other);
}
noinline fn switch_(n: u8, t: TE) u8 {
    const v = switch (n) {
        0 => t,
        1 => .chunked,
        else => .other,
    };
    return @intFromEnum(v);
}
noinline fn block(c: bool, t: TE) u8 {
    const v = blk: {
        if (c) break :blk .other;
        break :blk t;
    };
    return @intFromEnum(v);
}
fn fails(b: bool) error{X}!TE {
    if (b) return error.X;
    return .none;
}
noinline fn catch_(b: bool) u8 {
    return @intFromEnum(fails(b) catch .other);
}
noinline fn union_(c: bool, u: U) u8 {
    const v = if (c) u else .c;
    return @intFromEnum(@as(@typeInfo(U).@"union".tag_type.?, v));
}
noinline fn opt(c: bool, t: ?TE) ?TE {
    return if (c) t else .chunked;
}
pub fn main() u8 {
    var r: u16 = 0;
    if (orelse_(null) == 1 and orelse_(.other) == 2) r |= 1;
    if (cmp(null) and !cmp(.none)) r |= 2;
    if (if_(false, .none) == 2 and if_(true, .chunked) == 1) r |= 4;
    if (switch_(0, .none) == 0 and switch_(1, .none) == 1 and switch_(5, .none) == 2) r |= 8;
    if (block(true, .none) == 2 and block(false, .chunked) == 1) r |= 16;
    if (catch_(true) == 2 and catch_(false) == 0) r |= 32;
    if (union_(false, .{ .a = 1 }) == 2 and union_(true, .b) == 1) r |= 64;
    if (opt(false, null).? == .chunked and opt(true, null) == null) r |= 128;
    return @intCast(r & 0xff);
}
"#,
        255,
    );
    let src = "const TE = enum { a, b }; pub fn main() void { var o: ?TE = null; _ = &o; const x = o orelse .c; _ = x; }";
    let errs = compile_errors(src);
    assert!(
        errs.iter()
            .any(|e| e.message.contains("has no member named `c`")),
        "{errs:?}"
    );
}

#[test]
fn an_array_and_a_vector_coerce_element_by_element() {
    run_zig_both(
        r#"
noinline fn digits(text: *const [2]u8) u16 {
    const V = @Vector(2, u16);
    const bytes: V = text.*;
    const d = bytes -% @as(V, @splat('0'));
    if (@reduce(.Or, d > @as(V, @splat(9)))) return 1000;
    return @reduce(.Add, d *% V{ 10, 1 });
}
noinline fn to_array(v: @Vector(3, i8)) [3]i32 {
    return v;
}
noinline fn to_float(a: [2]f32) @Vector(2, f64) {
    return a;
}
noinline fn same(a: [4]u8) @Vector(4, u8) {
    return a;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (digits("42") == 42 and digits("Di") == 1000) r |= 1;
    const a = to_array(.{ -1, 2, -128 });
    if (a[0] == -1 and a[1] == 2 and a[2] == -128) r |= 2;
    const f = to_float(.{ 1.5, -0.25 });
    if (f[0] == 1.5 and f[1] == -0.25) r |= 4;
    if (@reduce(.Add, @as(@Vector(4, u32), same(.{ 1, 2, 3, 4 }))) == 10) r |= 8;
    return r;
}
"#,
        15,
    );
    let src = "pub fn main() void { var a: [3]u8 = .{ 1, 2, 3 }; _ = &a; const v: @Vector(2, u8) = a; _ = v; }";
    let errs = compile_errors(src);
    assert!(
        errs.iter().any(|e| e.message.contains("expected type")),
        "{errs:?}"
    );
}

#[test]
fn a_const_cast_has_the_operand_type_before_its_result_type() {
    run_zig_both(
        r#"
const R = struct { buf: []u8, n: usize };
noinline fn len(s: []u8) usize {
    return s.len;
}
noinline fn first(p: *const [4]u8) []u8 {
    return @constCast(p);
}
noinline fn opt(p: *const [3]u8) ?[*]u8 {
    return @constCast(p);
}
noinline fn opt_ptr(p: ?*const u8) ?*u8 {
    return @constCast(p);
}
noinline fn aligned(p: *const anyopaque) *u32 {
    return @constCast(@alignCast(@ptrCast(p)));
}
pub fn main() u8 {
    const bytes = "GET /hi\r\n" ++ "a: b\r\n";
    var r: u8 = 0;
    const direct: []u8 = @constCast(bytes);
    if (direct.len == 15) r |= 1;
    const st: R = .{ .buf = @constCast(bytes), .n = 0 };
    if (st.buf.len == 15 and st.buf[3] == ' ') r |= 2;
    if (len(@constCast(bytes)) == 15) r |= 4;
    var four: [4]u8 = .{ 1, 2, 3, 4 };
    if (first(&four).len == 4) r |= 8;
    if (opt(four[0..3])) |m| {
        if (m[2] == 3 and opt_ptr(null) == null and opt_ptr(&four[1]).?.* == 2) r |= 16;
    }
    var word: u32 = 0x01020304;
    if (aligned(&word).* == 0x01020304) r |= 32;
    const vol: []volatile u8 = @volatileCast(@as([]volatile u8, &four));
    if (vol.len == 4) r |= 64;
    return r;
}
"#,
        127,
    );
}

#[test]
fn a_comptime_string_has_one_address_through_every_lowering() {
    run_zig_both(
        r#"
const dstr: []const u8 = "test str";
const whole = "hello world";
fn fill(comptime T: type, r: *T) void {
    const info = @typeInfo(T).@"struct";
    inline for (info.field_names, info.field_types, info.field_attrs) |name, ty, attrs| {
        const dv = attrs.defaultValue(ty);
        if (dv) |default| @field(r, name) = default;
    }
}
noinline fn addr(p: [*]const u8) usize {
    return @intFromPtr(p);
}
pub fn main() u8 {
    const T = struct { str: []const u8 = dstr };
    var r: u8 = 0;
    const a = T{};
    var b: T = undefined;
    fill(T, &b);
    if (a.str.ptr == b.str.ptr and b.str.len == 8) r |= 1;
    const s2: []const u8 = whole;
    if (addr(s2.ptr) == addr(whole) and s2.ptr[s2.len] == 0) r |= 2;
    if (addr(dstr.ptr) == addr(a.str.ptr)) r |= 4;
    return r;
}
"#,
        7,
    );
}

#[test]
fn an_element_of_a_comptime_only_array_is_comptime_known() {
    run_zig_both(
        r#"
noinline fn f(v: u64) u64 {
    return v;
}
fn g(comptime T: type, v: T) u64 {
    return v;
}
pub fn main() u8 {
    const input = [_]comptime_int{ 1, 5, @as(usize, @truncate(0x1234)) };
    var r: u8 = 0;
    if (f(input[1]) == 5) r |= 1;
    if (g(u8, input[0]) == 1) r |= 2;
    const x: u64 = input[2];
    if (x == 0x1234) r |= 4;
    if (input[1] == 5) r |= 8;
    return r;
}
"#,
        15,
    );
    let src = "pub fn main() void { const a = [_]comptime_int{ 1, 2 }; var i: usize = 1; _ = &i; const v: u64 = a[i]; _ = v; }";
    let errs = compile_errors(src);
    assert!(
        errs.iter().any(|e| e
            .message
            .contains("must be comptime-known, but index value is runtime-known")),
        "{errs:?}"
    );
}

#[test]
fn a_container_constant_is_one_object_its_places_point_into() {
    run_zig_both(
        r#"
const M = struct { name: []const u8, x: u32 };
const cpu = struct {
    pub const a = M{ .name = "a", .x = 1 };
    pub const b = M{ .name = "b", .x = 2 };
};
const twin1 = M{ .name = "t", .x = 9 };
const twin2 = M{ .name = "t", .x = 9 };
const all = [_]*const M{ &cpu.a, &cpu.b };
const tbl = [_]u32{ 10, 20, 30 };
noinline fn addr(p: *const anyopaque) usize {
    return @intFromPtr(p);
}
noinline fn find(n: u32) *const M {
    for (all) |m| if (m.x == n) return m;
    unreachable;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (find(1) == &cpu.a and find(2) == &cpu.b) r |= 1;
    var i: usize = 1;
    _ = &i;
    if (addr(&tbl[i]) == addr(&tbl[1]) and addr(&tbl[1]) == addr(&tbl) + 4) r |= 2;
    if (addr(&cpu.a.x) == addr(&cpu.a) + @offsetOf(M, "x")) r |= 4;
    if (addr(&twin1) != addr(&twin2)) r |= 8;
    if (tbl[i] == 20 and (&tbl[i]).* == 20) r |= 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn a_comptime_element_pointer_points_into_its_sequence() {
    run_zig_both(
        r#"
const Sym = struct { addr: u64, strx: u32, ofile: u32 };
noinline fn find(s: []const Sym, a: u64) ?*const Sym {
    for (s) |*x| if (x.addr == a) return x;
    return null;
}
noinline fn inner(comptime T: type, e: T, a: T) bool {
    return e == a;
}
inline fn eq(e: anytype, a: anytype) bool {
    const T = @TypeOf(e, a);
    return inner(T, e, a);
}
pub fn main() u8 {
    var r: u8 = 0;
    const s: []const Sym = &.{
        .{ .addr = 100, .strx = undefined, .ofile = undefined },
        .{ .addr = 200, .strx = undefined, .ofile = undefined },
    };
    if (eq(&s[0], find(s, 100).?)) r |= 1;
    if (eq(&s[1], find(s, 200).?)) r |= 2;
    const t: []const Sym = &.{
        .{ .addr = 100, .strx = 1, .ofile = 2 },
        .{ .addr = 200, .strx = 3, .ofile = 4 },
    };
    if (eq(&t[0], find(t, 100).?)) r |= 4;
    return r;
}
"#,
        7,
    );
}

#[test]
fn a_comptime_subslice_points_into_its_string() {
    run_zig_both(
        r#"
const whole = "foo://example.com:8042/over";
const U = struct { scheme: []const u8, host: []const u8 };
noinline fn addr(p: [*]const u8) usize {
    return @intFromPtr(p);
}
noinline fn parse(s: []const u8) U {
    return .{ .scheme = s[0..3], .host = s[6..17] };
}
pub fn main() u8 {
    var r: u8 = 0;
    const sub: []const u8 = whole[6..];
    if (addr(sub.ptr) == addr(whole) + 6) r |= 1;
    const nested: []const u8 = whole[2..][4..9];
    if (addr(nested.ptr) == addr(whole) + 6 and nested.len == 5) r |= 2;
    const head = comptime whole[0..3].*;
    if (head[0] == 'f' and head[2] == 'o' and head.len == 3) r |= 4;
    const e = U{ .scheme = whole[0..3], .host = whole[6..17] };
    const p = parse(whole);
    if (e.scheme.ptr == p.scheme.ptr and e.host.ptr == p.host.ptr) r |= 8;
    const moved = (whole.ptr + 4)[0..2];
    if (addr(moved) == addr(whole) + 4 and moved[1] == '/') r |= 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn a_vector_shift_reads_each_amount_lane_at_its_own_width() {
    run_zig_both(
        r#"
const V8 = @Vector(4, u8);
const V16 = @Vector(8, u16);
const V64 = @Vector(2, u64);
const I32 = @Vector(4, i32);
noinline fn amt(a: u8) u8 {
    return a;
}
pub fn main() u8 {
    var r: u8 = 0;
    const a: u3 = @intCast(amt(3));
    const b: u4 = @intCast(amt(9));
    const c: u6 = @intCast(amt(40));
    const e: u5 = @intCast(amt(4));
    const x8: V8 = .{ 1, 2, 3, 0x81 };
    const s8 = x8 << @splat(a);
    if (s8[0] == 8 and s8[1] == 16 and s8[2] == 24 and s8[3] == 8) r |= 1;
    const x16: V16 = .{ 1, 2, 3, 4, 5, 6, 7, 0x8001 };
    const s16 = x16 >> @splat(b);
    const t16 = x16 << @splat(b);
    if (s16[7] == 0x40 and s16[0] == 0 and t16[7] == 0x200 and t16[3] == 4 << 9) r |= 2;
    var x64: V64 = .{ 1, 0xffff_0000_0000_0000 };
    x64 >>= @splat(c);
    if (x64[0] == 0 and x64[1] == 0xff_ff00) r |= 4;
    const xi: I32 = .{ -64, 64, -1, 7 };
    const si = xi >> @splat(e);
    if (si[0] == -4 and si[1] == 4 and si[2] == -1 and si[3] == 0) r |= 8;
    const per: @Vector(4, u3) = .{ 0, 1, 2, 7 };
    const sp = x8 << per;
    if (sp[0] == 1 and sp[1] == 4 and sp[2] == 12 and sp[3] == 0x80) r |= 16;
    const sx = @shlExact(@as(V8, .{ 1, 2, 3, 0x41 }), @as(@Vector(4, u3), @splat(1)));
    const sr = @shrExact(@as(V8, .{ 8, 16, 24, 32 }), @as(@Vector(4, u3), @splat(a)));
    if (sx[3] == 0x82 and sx[2] == 6 and sr[0] == 1 and sr[3] == 4) r |= 32;
    const ss = @as(V8, .{ 1, 0x40, 0x80, 3 }) <<| @as(V8, @splat(amt(2)));
    if (ss[0] == 4 and ss[1] == 0xff and ss[2] == 0xff and ss[3] == 12) r |= 64;
    return r;
}
"#,
        127,
    );
}

#[test]
fn an_index_of_a_zero_bit_element_evaluates_its_operands() {
    run_zig_both(
        r#"
var hits: u8 = 0;
noinline fn eff() usize {
    hits += 1;
    return 0;
}
noinline fn idx(b: bool) ?usize {
    hits += 1;
    return if (b) 1 else null;
}
const vs = [_]void{ {}, {} };
noinline fn get(vals: [*]const void, b: bool) ?void {
    return vals[idx(b) orelse return null];
}
noinline fn get0(vals: []const u0, b: bool) ?u0 {
    return vals[idx(b) orelse return null];
}
noinline fn wrapIdx() ?void {
    return vs[eff()];
}
pub fn main() u8 {
    var r: u8 = 0;
    if (get(&vs, false) == null) r |= 1;
    if (get(&vs, true) != null) r |= 2;
    const zs = [_]u0{ 0, 0 };
    if (get0(&zs, false) == null) r |= 4;
    hits = 0;
    _ = wrapIdx();
    const v = vs[eff()];
    _ = v;
    _ = vs[eff()];
    if (hits == 3) r |= 8;
    return r;
}
"#,
        15,
    );
}

#[test]
fn an_assignment_evaluates_its_place_before_its_value() {
    run_zig_both(
        r#"
var log: [4]u8 = .{ 0, 0, 0, 0 };
var n: usize = 0;
noinline fn mark(c: u8) usize {
    log[n] = c;
    n += 1;
    return 0;
}
noinline fn val(c: u8) u32 {
    log[n] = c;
    n += 1;
    return 7;
}
var a: u32 = 1;
var b: u32 = 2;
pub fn main() u8 {
    var r: u8 = 0;
    var arr = [_]u32{ 0, 0 };
    arr[mark('p')] = val('v');
    if (log[0] == 'p' and log[1] == 'v' and arr[0] == 7) r |= 1;
    var p: *u32 = &a;
    p.* = blk: {
        p = &b;
        break :blk 9;
    };
    if (a == 9 and b == 2) r |= 2;
    var units = [_]void{ {}, {} };
    n = 0;
    units[mark('u')] = {};
    if (n == 1 and log[0] == 'u') r |= 4;
    return r;
}
"#,
        7,
    );
}

#[test]
fn a_typeof_operand_evaluates_the_comptime_parts_of_a_call() {
    run_zig_both(
        r#"
var bumps: u8 = 0;
fn bump() u8 {
    bumps += 1;
    return bumps;
}
inline fn three(comptime n: usize) usize {
    return n + 2;
}
inline fn arr(comptime n: usize) *const [three(n):0]u8 {
    comptime {
        var buf: [three(n):0]u8 = undefined;
        for (&buf) |*b| b.* = 'a';
        buf[buf.len] = 0;
        const final = buf;
        return &final;
    }
}
fn sized(comptime n: usize) [three(n)]u16 {
    return @splat(7);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (@TypeOf(arr(1)) == *const [3:0]u8) r |= 1;
    if (@TypeOf(arr(4)) == *const [6:0]u8) r |= 2;
    if (@TypeOf(sized(4)) == [6]u16) r |= 4;
    if (@TypeOf(comptime three(5)) == usize and comptime three(5) == 7) r |= 8;
    const T = @TypeOf(bump());
    if (T == u8 and bumps == 0) r |= 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn an_optional_coerces_to_an_optional_of_it_as_the_payload() {
    run_zig_both(
        r#"
noinline fn get(b: bool) ?u8 {
    return if (b) 5 else null;
}
noinline fn wrap(x: ?u8) ??u8 {
    return x;
}
pub fn main() u8 {
    var r: u8 = 0;
    const ct: ??u8 = @as(?u8, null);
    if (ct != null and ct.? == null) r |= 1;
    const rt: ??u8 = get(false);
    if (rt != null and rt.? == null) r |= 2;
    const w = wrap(null);
    if (w != null and w.? == null) r |= 4;
    const lit: ??u8 = null;
    if (lit == null) r |= 8;
    const five: ??u8 = get(true);
    if (five.?.? == 5) r |= 16;
    const ce: anyerror!?u8 = @as(?u8, null);
    if (ce catch unreachable == null) r |= 32;
    return r;
}
"#,
        63,
    );
}

#[test]
fn a_while_condition_breaks_and_continues_the_enclosing_loop() {
    run_zig_both(
        r#"
var calls: u8 = 0;
noinline fn next(fail_at: u8) !?u8 {
    calls += 1;
    if (calls >= fail_at) return error.Boom;
    return calls;
}
pub fn main() u8 {
    var r: u8 = 0;
    var outer_iters: u8 = 0;
    var inner_vals: u8 = 0;
    for (0..3) |_| {
        outer_iters += 1;
        calls = 0;
        while (next(3) catch {
            continue;
        }) |v| {
            inner_vals += v;
        }
        r |= 128;
    }
    if (outer_iters == 3) r |= 1;
    if (inner_vals == 9) r |= 2;
    if (calls == 3) r |= 4;
    var outer2: u8 = 0;
    for (0..3) |_| {
        outer2 += 1;
        calls = 0;
        while (next(2) catch break) |_| {}
    }
    if (outer2 == 1) r |= 8;
    return r;
}
"#,
        15,
    );
}

#[test]
fn a_vector_takes_the_next_power_of_two_of_its_bytes() {
    run_zig_both(
        r#"
const V6 = @Vector(6, u8);
const V3h = @Vector(3, u16);
const V5 = @Vector(5, u8);
noinline fn r6() V6 {
    return .{ 1, 2, 3, 4, 5, 6 };
}
noinline fn r3h() V3h {
    return .{ 1, 2, 3 };
}
noinline fn r5() V5 {
    return .{ 1, 2, 3, 4, 5 };
}
noinline fn sh(a: @Vector(4, u8), b: @Vector(2, u8)) V6 {
    return @shuffle(u8, a, b, [6]i32{ 0, 1, -1, 2, 3, -2 });
}
pub fn main() u8 {
    var r: u8 = 0;
    if (@sizeOf(V6) == 8 and @alignOf(V6) == 8 and @sizeOf(@Vector(3, u8)) == 4) r |= 1;
    if (@sizeOf(@Vector(3, u32)) == 16 and @alignOf(@Vector(3, u32)) == 16) r |= 2;
    if (@sizeOf([2]V6) == 16) r |= 4;
    if (r6()[5] == 6 and r3h()[2] == 3 and r5()[4] == 5) r |= 8;
    const s = sh(.{ 0, 2, 1, 3 }, .{ 4, 5 });
    if (s[4] == 3 and s[5] == 5) r |= 16;
    return r;
}
"#,
        31,
    );
}

#[test]
fn an_inline_for_capture_of_a_comptime_tuple_field_is_comptime_known() {
    run_zig_both(
        r#"
var sum: u32 = 0;
fn take(v: anytype) void {
    sum += @intCast(v);
}
fn walk(val: anytype) void {
    inline for (val) |item| {
        take(item);
    }
}
fn walkIdx(val: anytype) void {
    inline for (0..val.len) |i| {
        take(val[i]);
    }
}
fn walkField(val: anytype) void {
    take(val[0]);
    take(@field(val, "1"));
}
pub fn main() u8 {
    var r: u8 = 0;
    sum = 0;
    walk(.{ 1, 2 });
    if (sum == 3) r |= 1;
    sum = 0;
    walkIdx(.{ 1, 2 });
    if (sum == 3) r |= 2;
    sum = 0;
    walkField(.{ 1, 2 });
    if (sum == 3) r |= 4;
    var x: u8 = 5;
    _ = &x;
    sum = 0;
    walk(.{ x, 2 });
    if (sum == 7) r |= 8;
    return r;
}
"#,
        15,
    );
}

#[test]
fn a_block_yielding_null_or_a_literal_keeps_its_statements() {
    run_zig_both(
        r#"
const E = enum { a, b };
var s: u8 = 0;
noinline fn n() ?u8 {
    return 3;
}
noinline fn nn() ??u8 {
    return @as(?u8, null);
}
noinline fn t() bool {
    return false;
}
noinline fn fail() !?u8 {
    if (!t()) return error.Boom;
    return 1;
}
noinline fn k() u8 {
    return 2;
}
noinline fn e() E {
    return .a;
}
pub fn main() u8 {
    var r: u8 = 0;
    s = 0;
    const a = if (t()) n() else blk: {
        s += 1;
        break :blk null;
    };
    if (a == null and s == 1) r |= 1;
    s = 0;
    const b = nn() orelse blk: {
        s += 1;
        break :blk null;
    };
    if (b == null and s == 0) r |= 2;
    s = 0;
    const c = switch (k()) {
        1 => n(),
        else => blk: {
            s += 1;
            break :blk null;
        },
    };
    if (c == null and s == 1) r |= 4;
    s = 0;
    const d = if (t()) e() else blk: {
        s += 1;
        break :blk .b;
    };
    if (d == .b and s == 1) r |= 8;
    s = 0;
    const f = if (t()) k() else blk: {
        s += 1;
        break :blk undefined;
    };
    _ = f;
    if (s == 1) r |= 16;
    s = 0;
    var err: anyerror = error.Other;
    const g = fail() catch |x| blk: {
        err = x;
        s += 1;
        break :blk null;
    };
    if (g == null and s == 1 and err == error.Boom) r |= 32;
    return r;
}
"#,
        63,
    );
}

#[test]
fn float_from_int_of_a_known_integer_converts_its_exact_value() {
    run_zig_both(
        r#"
noinline fn big(x: f64) bool {
    return x >= 1.8446744073709551e19 and x <= 1.8446744073709553e19;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (big(@floatFromInt(0x7fff_ffff_ffff_ffff * 2 + 1))) r |= 1;
    if (big(@floatFromInt(1 << 64))) r |= 2;
    if (big(@floatFromInt(@as(u64, 0xffff_ffff_ffff_ffff)))) r |= 4;
    var u: u64 = 0xffff_ffff_ffff_ffff;
    _ = &u;
    if (big(@floatFromInt(u))) r |= 8;
    const w: f64 = @floatFromInt(@as(u128, 1 << 127));
    if (w == 1.7014118346046923e38) r |= 16;
    const n: f32 = @floatFromInt(-(1 << 70));
    if (n == @as(f32, -1.1805916e21)) r |= 32;
    const h: f64 = @floatFromInt(1 << 200);
    if (h == 1.6069380442589903e60) r |= 64;
    return r;
}
"#,
        127,
    );
}

#[test]
fn a_comptime_float_compared_with_a_float_takes_its_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var r: u8 = 0;
    const a: f32 = 16777216.0;
    if (a == 16777217.0) r |= 1;
    var b: f32 = 16777216.0;
    _ = &b;
    if (b == 16777217.0) r |= 2;
    const c: f32 = 0.1;
    if (c == 0.1) r |= 4;
    var d: f32 = 0.1;
    _ = &d;
    if (d == 0.1) r |= 8;
    const e: f32 = -(1 << 70);
    if (e == -1.1805916e21 and !(e < -1.1805916e21)) r |= 16;
    const f: f64 = 0.1;
    const g: f32 = 0.1;
    if (f != g) r |= 32;
    if (c >= 0.1 and c <= 0.1) r |= 64;
    return r;
}
"#,
        127,
    );
}

/// `comptime_float` is binary128: a literal and each operation on it round
/// to binary128, and the result rounds once more to the type it coerces to.
#[test]
fn comptime_float_arithmetic_rounds_to_binary128() {
    run_zig_both(
        r#"
fn bits(x: f64) u64 {
    return @bitCast(x);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (bits(0.1 + 0.2) == 0x3fd3333333333333) r |= 1;
    const a: f64 = 0.1;
    const b: f64 = 0.2;
    if (bits(a + b) == 0x3fd3333333333334) r |= 2;
    if (bits((1.0 + 1e-17) - 1.0) == 0x3c670ef54646d496) r |= 4;
    if (bits(1e300 * 1e10 / 1e10) == 0x7e37e43c8800759c) r |= 8;
    if (18446744073709551617.0 > 18446744073709551616) r |= 16;
    if ((1e20 + 1.0) % 3.0 == 2.0 and @rem(@as(f128, 1e20 + 1.0), 3.0) == 2.0) r |= 32;
    if (@mod(-1e20 - 1.0, 3.0) == 1.0) r |= 64;
    return r;
}
"#,
        127,
    );
}

/// A float literal rounds once to its type, from all its digits.
#[test]
fn a_float_literal_rounds_once_to_its_type() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var r: u8 = 0;
    const y: f32 = 7.038531e-26;
    if (@as(u32, @bitCast(y)) == 0x15ae43fd) r |= 1;
    const h: f16 = 1.00048828125000000001;
    if (@as(u16, @bitCast(h)) == 0x3c01) r |= 2;
    const q: f128 = 0x1.5555555555555555555555555555p-2;
    if (@as(u128, @bitCast(q)) == 0x3ffd5555555555555555555555555555) r |= 4;
    return r;
}
"#,
        7,
    );
}

/// A comptime-known `f80` or `f128` holds its exact value, and its
/// conversions from and to integers are exact or round once.
#[test]
fn f80_and_f128_constants_hold_their_exact_values() {
    run_zig_both(
        r#"
fn bits128(x: f128) u128 {
    return @bitCast(x);
}
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime bits128(1.0 / 3.0) == 0x3ffd5555555555555555555555555555) r |= 1;
    if (@as(u80, @bitCast(@as(f80, 1.0 / 3.0))) == 0x3ffdaaaaaaaaaaaaaaab) r |= 2;
    const one: f80 = 1.0;
    if (@as(u80, @bitCast(one + 0x1p-63)) == 0x3fff8000000000000001) r |= 4;
    const w: f128 = @floatFromInt((1 << 64) + 1);
    if (comptime bits128(w) == 0x403f0000000000000001000000000000) r |= 8;
    const t: f128 = @floatFromInt((1 << 113) + 1);
    const u: f128 = @floatFromInt((1 << 113) + 3);
    if (comptime bits128(t) == 0x40700000000000000000000000000000 and
        bits128(u) == 0x40700000000000000000000000000002) r |= 16;
    const v: u128 = @intFromFloat(@as(f128, 18446744073709551617.0));
    if (v == (1 << 64) + 1) r |= 32;
    const f: f32 = @floatFromInt((1 << 60) + (1 << 36) + 1);
    if (@as(u32, @bitCast(f)) == 0x5d800001) r |= 64;
    return r;
}
"#,
        127,
    );
}

/// A binding's index is its position across the program's libraries: on
/// Windows `sin`, `cos` and `tan` bind into the C runtime and `log2` and
/// `exp2` into the math library, in alternation.
#[test]
fn calls_into_alternating_libraries_reach_their_functions() {
    let src = r#"
pub fn main() u8 {
    var a: f64 = 2.25;
    _ = &a;
    const s = @sin(a);
    const l = @log2(a);
    const c = @cos(a);
    const e = @exp2(a);
    const t = @tan(a);
    var r: u8 = 0;
    if (s > 0.778 and s < 0.7785) r |= 1;
    if (l > 1.169 and l < 1.17) r |= 2;
    if (c > -0.6283 and c < -0.628) r |= 4;
    if (e > 4.75 and e < 4.76) r |= 8;
    if (t > -1.239 and t < -1.238) r |= 16;
    return r;
}
"#;
    for target in [
        Target::MacOSAarch64,
        Target::LinuxX64,
        Target::LinuxAarch64,
        Target::WindowsX64,
        Target::WindowsAarch64,
    ] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile failed");
        assert_eq!(vm(prog).run().expect("VM failed"), 31, "{target:?}");
    }
}

#[test]
fn integers_of_different_types_compare_their_values() {
    run_zig_both(
        r#"
pub fn main() u8 {
    var r: u8 = 0;
    var a: u128 = 1 << 127;
    var b: i8 = -1;
    var c: i128 = -1;
    var d: u64 = 0xffff_ffff_ffff_ffff;
    var e: u16 = 300;
    var f: u8 = 44;
    _ = .{ &a, &b, &c, &d, &e, &f };
    if (b < a and a > b and a != b) r |= 1;
    if (c < a and !(a <= c)) r |= 2;
    if (c < d and d > c) r |= 4;
    if (e > f and f < e and @as(u16, f) != e) r |= 8;
    var g: i16 = -300;
    _ = &g;
    if (g < f and !(g >= e)) r |= 16;
    var h: u32 = 0xffff_ffff;
    var k: i32 = -1;
    _ = .{ &h, &k };
    if (h != k and k < h) r |= 32;
    return r;
}
"#,
        63,
    );
}

#[test]
fn the_address_of_a_known_constant_outlives_its_frame() {
    run_zig_both(
        r#"
fn make(comptime n: u8) []const u8 {
    const result = comptime blk: {
        var a: [3]u8 = undefined;
        a[0] = n;
        a[1] = n + 1;
        a[2] = n + 2;
        break :blk a;
    };
    return &result;
}
fn one() *const u32 {
    const x: u32 = 1234567;
    return &x;
}
fn pair() *const [2]u16 {
    const v: [2]u16 = comptime .{ 7, 8 };
    return &v;
}
noinline fn clobber(x: u64) u64 {
    var buf: [64]u64 = undefined;
    for (&buf, 0..) |*b, i| b.* = x +% i;
    var s: u64 = 0;
    for (buf) |b| s +%= b;
    return s;
}
pub fn main() u8 {
    const a = make(10);
    const p = one();
    const b = pair();
    _ = clobber(0xdeadbeef);
    var r: u8 = 0;
    if (a[0] == 10 and a[1] == 11 and a[2] == 12) r |= 1;
    if (p.* == 1234567) r |= 2;
    if (b[0] == 7 and b[1] == 8) r |= 4;
    if (make(10).ptr == a.ptr) r |= 8;
    return r;
}
"#,
        15,
    );
}

#[test]
fn a_declaration_first_reached_in_a_typeof_operand_has_its_value() {
    run_zig_both(
        r#"
const Class = enum(u2) { universal, application, context_specific, private };
const Tag = struct {
    number: u16,
    class: Class,
    explicit: bool = true,
    fn implicit(number: u16, class: Class) Tag {
        return .{ .number = number, .class = class, .explicit = false };
    }
};
const A = struct {
    pub const tags = .{ .a = Tag.implicit(3, .context_specific) };
};
const B = struct {
    pub const tag = Tag.implicit(5, .application);
};
fn get(comptime C: type, comptime name: []const u8) ?Tag {
    if (@hasField(@TypeOf(C.tags), name)) return @field(C.tags, name);
    return null;
}
pub fn main() u8 {
    var r: u8 = 0;
    const t = get(A, "a").?;
    if (t.number == 3 and t.class == .context_specific and !t.explicit) r |= 1;
    const T = @TypeOf(B.tag);
    if (T == Tag and B.tag.number == 5 and B.tag.class == .application) r |= 2;
    if (get(A, "b") == null) r |= 4;
    return r;
}
"#,
        7,
    );
}

#[test]
fn switch_items_take_every_value_of_wide_integers() {
    run_zig_both(
        r#"
fn classify(k: u128) u8 {
    return switch (k) {
        0...(1 << 127) - 1 => 1,
        (1 << 127)...0xffff_ffff_ffff_ffff_ffff_ffff_ffff_ffff => 2,
    };
}
fn wide(k: u256) u8 {
    return switch (k) {
        0 => 1,
        1 << 200 => 2,
        (1 << 200) + 1...(1 << 255) => 3,
        else => 4,
    };
}
fn signed(k: i200) u8 {
    return switch (k) {
        -(1 << 199)...-(1 << 150) => 1,
        -(1 << 150) + 1...-1 => 2,
        0 => 3,
        1...(1 << 199) - 1 => 4,
    };
}
const E = enum(u128) { lo = 1, hi = 1 << 127, _ };
fn tag(e: E) u8 {
    return switch (e) {
        .lo => 1,
        .hi => 2,
        _ => 3,
    };
}
fn inl(k: u128) u8 {
    return switch (k) {
        inline (1 << 127)...(1 << 127) + 1 => |v| @intCast(v - (1 << 127) + 1),
        else => 0,
    };
}
pub fn main() u8 {
    var r: u8 = 0;
    var a: u128 = 1 << 127;
    var b: u256 = 1 << 200;
    var c: u256 = 0;
    var d: i200 = -(1 << 160);
    var e: E = .hi;
    var f: E = @enumFromInt((1 << 127) + 5);
    _ = .{ &a, &b, &c, &d, &e, &f };
    if (classify(a) == 2 and classify(a - 1) == 1) r |= 1;
    if (wide(b) == 2 and wide(c) == 1 and wide(b + 1) == 3 and wide(b - 1) == 4) r |= 2;
    if (signed(d) == 1 and signed(-1) == 2 and signed(0) == 3 and signed(d + (1 << 170)) == 4) r |= 4;
    if (tag(e) == 2 and tag(f) == 3 and tag(.lo) == 1) r |= 8;
    if (inl(a) == 1 and inl(a + 1) == 2 and inl(a + 2) == 0) r |= 16;
    if (comptime classify(1 << 127) == 2 and comptime wide(1 << 200) == 2) r |= 32;
    return r;
}
"#,
        63,
    );
}

/// An `extern "c"` variable the C library defines is bound as the C
/// library's data under the VM, as the link binds it.
#[test]
fn an_extern_c_variable_of_the_c_library_is_bound() {
    let crate::badc_codegen::target::StdStream::Data(name) = Target::host().std_stream(1) else {
        return;
    };
    let src = alloc::format!(
        "extern \"c\" var {name}: *anyopaque;\n\
         extern \"c\" fn fflush(f: ?*anyopaque) c_int;\n\
         pub fn main() u8 {{\n    return if (fflush({name}) == 0) 5 else 6;\n}}\n"
    );
    run_zig_both(&src, 5);
}

/// The test runner flushes `stdout` after each test, not every stream of
/// the process: the JIT runs a program in a process that holds the lock of
/// a stream the program does not own.
#[test]
#[cfg(all(unix, feature = "std"))]
fn the_test_runner_flushes_only_stdout() {
    use core::ffi::c_void;
    unsafe extern "C" {
        fn tmpfile() -> *mut c_void;
        fn flockfile(f: *mut c_void);
        fn funlockfile(f: *mut c_void);
        fn fclose(f: *mut c_void) -> i32;
    }
    let opts = CompileOptions::default().with_test_mode(true);
    let prog = compile_source_with_options("test \"a\" {}\ntest \"b\" {}\n", &opts)
        .unwrap_or_else(|errs| panic!("Zig compile failed: {errs:?}"));
    assert_eq!(vm(prog.clone()).run().expect("VM failed"), 0);
    let held = unsafe { tmpfile() };
    assert!(!held.is_null(), "tmpfile");
    unsafe { flockfile(held) };
    let (done, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(jit_run(&prog, &[]).map_err(|e| format!("{e}")));
    });
    let status = ended.recv_timeout(std::time::Duration::from_secs(20));
    unsafe {
        funlockfile(held);
        fclose(held);
    }
    let status = status.expect("a test's end waited on a stream it does not own");
    assert_eq!(status, Ok(0));
}

/// An initializer of a struct that leaves out a field with no default value
/// is an error, at run time and at comptime, for a declared and a reified
/// struct: the first missing field, the others in notes.
#[test]
fn a_struct_initializer_missing_a_field_without_a_default_is_an_error() {
    let decls = "const S = struct { red: ?u8, green: ?u8, blue: u8 = 0 };\n\
        const T = @Struct(.auto, null, &.{ \"red\", \"green\" }, &.{ ?u8, ?u8 }, \
        &@splat(.{ .default_value_ptr = null }));\n";
    for (body, msg, notes) in [
        (
            "const s: S = .{ .green = 1 }; _ = s;",
            "missing struct field: red",
            0,
        ),
        (
            "const t: T = .{ .green = 1 }; _ = t;",
            "missing struct field: red",
            0,
        ),
        (
            "const c = comptime S{ .blue = 2 }; _ = c;",
            "missing struct field: red",
            1,
        ),
        (
            "const u: struct { u8, u8 } = .{1}; _ = u;",
            "missing tuple field with index 1",
            0,
        ),
    ] {
        let src = alloc::format!("{decls}pub fn main() void {{\n    {body}\n}}\n");
        let errs = compile_errors(&src);
        assert_eq!(errs[0].message, msg, "{body}");
        assert_eq!(errs[0].notes.len(), notes, "{body}");
    }
    run_zig_both(
        &alloc::format!(
            "{decls}pub fn main() u8 {{\n    const s: S = .{{ .red = 1, .green = null }};\n    \
             return s.red.? + s.blue;\n}}\n"
        ),
        1,
    );
}

/// A place reached through a pointer takes the pointer's qualifiers, in a
/// function evaluated at comptime as at run time.
#[test]
fn a_place_through_a_pointer_takes_its_qualifiers_at_comptime() {
    run_zig_both(
        r#"
const P = struct { a: u8, b: u32 };
fn probe() u8 {
    var buf: [8]u8 = undefined;
    var s: P = .{ .a = 1, .b = 2 };
    var t: struct { u8, u16 } = .{ 1, 2 };
    const p: [*]const u8 = &buf;
    const q: *const [8]u8 = &buf;
    const r: *const P = &s;
    const u: *const struct { u8, u16 } = &t;
    const sl: []const u8 = &buf;
    var n: u8 = 0;
    if (@TypeOf(&p[1]) == *const u8) n += 1;
    if (@TypeOf(&q[1]) == *const u8) n += 2;
    if (@TypeOf(&r.b) == *const u32) n += 4;
    if (@TypeOf(&u[1]) == *const u16) n += 8;
    if (@TypeOf(&sl[1]) == *const u8) n += 16;
    if (@TypeOf(&q.*) == *const [8]u8) n += 32;
    if (@TypeOf(&buf[1]) == *u8) n += 64;
    return n;
}
pub fn main() u8 {
    return (comptime probe()) & probe();
}
"#,
        127,
    );
}

/// At comptime a store through a const pointer, or to a constant, is an
/// error, and a `|*x|` capture through a const pointer is a `*const`
/// pointer into the operand.
#[test]
fn a_comptime_store_through_a_const_pointer_is_an_error() {
    for (body, msg) in [
        (
            "var b: [2]u8 = .{ 0, 0 }; const p: [*]const u8 = &b; p[0] = 1; return b[0];",
            "cannot assign to constant",
        ),
        (
            "const x: u8 = 0; x = 1; return x;",
            "cannot assign to constant",
        ),
    ] {
        let src = alloc::format!(
            "fn f() u8 {{\n    {body}\n}}\npub fn main() u8 {{\n    return comptime f();\n}}\n"
        );
        assert_eq!(compile_errors(&src)[0].message, msg, "{body}");
    }
    run_zig_both(
        r#"
fn f() u8 {
    var o: ?u8 = 5;
    const p: *const ?u8 = &o;
    var n: u8 = 0;
    if (p.*) |*x| {
        if (@TypeOf(x) == *const u8 and x == &o.?) n += 1;
    }
    if (o) |*x| {
        x.* += 1;
        if (@TypeOf(x) == *u8) n += 2;
    }
    return n + o.?;
}
pub fn main() u8 {
    return comptime f();
}
"#,
        9,
    );
}

/// A function of a C calling convention takes and returns only the types
/// Zig's `validateExtern` admits; the C convention is named as the target
/// names it.
#[test]
fn a_c_calling_convention_takes_only_extern_types() {
    for (src, msg, notes) in [
        (
            "const S = struct { a: u8 };\nexport fn f(x: S) u8 { return x.a; }",
            "parameter of type `root.S` not allowed",
            1,
        ),
        (
            "export fn f(x: []const u8) usize { return x.len; }",
            "parameter of type `[]const u8` not allowed",
            1,
        ),
        (
            "export fn f(x: u24) u24 { return x; }",
            "parameter of type `u24` not allowed",
            1,
        ),
        (
            "export fn f(x: u8) u256 { return x; }",
            "return type `u256` not allowed",
            1,
        ),
        (
            "const E = enum { a };\nextern fn f(x: E) void;\ncomptime { _ = &f; }",
            "parameter of type `root.E` not allowed",
            2,
        ),
        (
            "export fn f() !u8 { return 1; }",
            "return type `!u8` not allowed",
            0,
        ),
        (
            "export fn f(comptime x: u8) u8 { return x; }",
            "comptime parameters not allowed",
            0,
        ),
        (
            "const F = fn (anyerror!u8) callconv(.c) void;\ncomptime { _ = F; }",
            "parameter of type `anyerror!u8` not allowed",
            0,
        ),
    ] {
        let cc = match Target::host() {
            Target::MacOSAarch64 => "aarch64_aapcs_darwin",
            Target::ElfAarch64(_) => "aarch64_aapcs",
            Target::PeAarch64(_) => "aarch64_aapcs_win",
            Target::ElfX64(_) => "x86_64_sysv",
            Target::PeX64(_) => "x86_64_win",
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => "wasm_mvp",
        };
        let src = alloc::format!("{src}\npub fn main() void {{}}\n");
        let errs = compile_errors(&src);
        assert!(
            errs[0].message.starts_with(msg),
            "{src}: {}",
            errs[0].message
        );
        assert_eq!(errs[0].notes.len(), notes, "{src}");
        assert!(
            errs[0]
                .message
                .ends_with(&alloc::format!("calling convention `{cc}`")),
            "{}",
            errs[0].message
        );
    }
    run_zig_both(
        "export fn f(a: c_int, b: ?*const fn () callconv(.c) void, c: packed struct(u8) { x: u4, y: u4 }, \
         d: enum(u8) { q }, e: extern struct { z: u8 }, g: f128, h: [*c]u8, i: ?[*]u8, j: bool) c_int {\n    \
         _ = .{ b, c, d, e, g, h, i, j };\n    return a;\n}\nexport fn v() void {}\n\
         pub fn main() u8 {\n    return @intCast(f(7, null, .{ .x = 1, .y = 2 }, .q, .{ .z = 3 }, 1.0, null, null, true));\n}\n",
        7,
    );
}

/// The bundled std's `meta.eql` compares slices by pointer and length and
/// error unions by payload or error, `expectEqualDeep` compares what they
/// hold, and `parseUnsigned` takes no sign, as Zig's std does.
#[test]
fn the_bundled_std_compares_and_parses_as_zig_does() {
    run_zig_both(
        r#"
const std = @import("std");
const E = error{ A, B };
pub fn main() u8 {
    const s: []const u8 = "ab";
    var buf = [_]u8{ 'a', 'b' };
    const t: []const u8 = &buf;
    var n: u8 = 0;
    if (std.meta.eql(s, s) and !std.meta.eql(s, t)) n |= 1;
    const x: E!u8 = error.A;
    if (std.meta.eql(x, @as(E!u8, error.A)) and !std.meta.eql(x, @as(E!u8, error.B))) n |= 2;
    if (std.testing.expectEqualDeep(s, t)) |_| n |= 4 else |_| {}
    if (std.fmt.parseUnsigned(u8, "-10", 10)) |_| {} else |e| {
        if (e == error.InvalidCharacter) n |= 8;
    }
    if (std.fmt.parseInt(u8, "-0", 10) catch 1 == 0) n |= 16;
    if (std.fmt.parseInt(i200, "-803469022129495137770981046170581301261101496891396417650688", 10) catch 0 == -(1 << 199)) n |= 32;
    if (std.fmt.parseInt(u8, "_1", 10)) |_| {} else |_| n |= 64;
    return n;
}
"#,
        127,
    );
}

/// An array `@splat` wider than 64 bytes fills its elements through one
/// `memset` or a loop, so its code does not grow with the array.
#[test]
fn a_wide_array_splat_fills_without_a_store_per_element() {
    let src = r#"
const Pair = struct { a: u8, b: u16 };
pub fn main() u8 {
    var v: u8 = 7;
    _ = &v;
    var bytes: [5000]u8 = @splat(v);
    var words: [3000]u32 = @splat(0x01020304);
    var pairs: [40]Pair = @splat(.{ .a = 1, .b = 2 });
    var small: [3]u16 = @splat(9);
    _ = .{ &bytes, &words, &pairs, &small };
    var sum: u32 = 0;
    for (bytes) |b| sum += b;
    for (words) |w| sum +%= w & 0xff;
    for (pairs) |p| sum += p.a + p.b;
    for (small) |x| sum += x;
    return @intCast(sum - 5000 * 7 - 3000 * 4 - 40 * 3 - 27 + 42);
}
"#;
    run_zig_both(src, 42);
    let prog = compile_source(src).expect("compile failed");
    let funcs =
        crate::badc_codegen::ssa::shadow::produce_ssa_funcs(&prog, prog.target, false, true)
            .expect("ssa");
    let insts: usize = funcs.iter().map(|f| f.insts.len()).sum();
    assert!(insts < 2000, "{insts} instructions");
}

/// `std.fmt.parseFloat` reads `inf`, `infinity` and `nan` in any case after
/// a sign, `_` only between digits, no white space, and hex floats, and
/// rounds once to the nearest `T`, as Zig's std does.
#[test]
#[cfg(feature = "linker")]
fn the_bundled_std_parses_floats_as_zig_does() {
    run_zig_both(
        r#"
const std = @import("std");

const invalid = std.math.maxInt(u128);
const Case = struct { s: []const u8, bits: u128 };

fn check(comptime T: type, cases: []const Case, first: u8) u8 {
    const U = @Int(.unsigned, @typeInfo(T).float.bits);
    for (cases, 0..) |case, i| {
        const got: u128 = if (std.fmt.parseFloat(T, case.s)) |v| @as(U, @bitCast(v)) else |_| invalid;
        if (got != case.bits) return first + @as(u8, @intCast(i));
    }
    return 0;
}

pub fn main() u8 {
    const f64_cases = [_]Case{
        .{ .s = "inf", .bits = 0x7ff0000000000000 },
        .{ .s = "-INF", .bits = 0xfff0000000000000 },
        .{ .s = "+Infinity", .bits = 0x7ff0000000000000 },
        .{ .s = "iNfInItY", .bits = 0x7ff0000000000000 },
        .{ .s = "nan", .bits = 0x7ff8000000000000 },
        .{ .s = "-NaN", .bits = 0x7ff8000000000000 },
        .{ .s = "+nAn", .bits = 0x7ff8000000000000 },
        .{ .s = "infx", .bits = invalid },
        .{ .s = "infinit", .bits = invalid },
        .{ .s = "nan(1)", .bits = invalid },
        .{ .s = "1_000.000_5", .bits = 0x408f40010624dd2f },
        .{ .s = "0x1_0p1_0", .bits = 0x40d0000000000000 },
        .{ .s = "_1", .bits = invalid },
        .{ .s = "1_", .bits = invalid },
        .{ .s = "1__0", .bits = invalid },
        .{ .s = "1_.5", .bits = invalid },
        .{ .s = "1._5", .bits = invalid },
        .{ .s = "1e_5", .bits = invalid },
        .{ .s = "1_e5", .bits = invalid },
        .{ .s = "0x_1p0", .bits = invalid },
        .{ .s = " 1", .bits = invalid },
        .{ .s = "\t1", .bits = invalid },
        .{ .s = "1 ", .bits = invalid },
        .{ .s = "0x1.8p1", .bits = 0x4008000000000000 },
        .{ .s = "-0X1P-1074", .bits = 0x8000000000000001 },
        .{ .s = "0x1.fffffffffffffp+1023", .bits = 0x7fefffffffffffff },
        .{ .s = "4.9e-324", .bits = 0x1 },
        .{ .s = "2.4703282292062327e-324", .bits = 0x0 },
        .{ .s = "2.4703282292062328e-324", .bits = 0x1 },
        .{ .s = "2.2250738585072011e-308", .bits = 0xfffffffffffff },
        .{ .s = "1.8e308", .bits = 0x7ff0000000000000 },
        .{ .s = "-1e400", .bits = 0xfff0000000000000 },
        .{ .s = "9007199254740993.000000000000000000001", .bits = 0x4340000000000001 },
        .{ .s = "1.", .bits = 0x3ff0000000000000 },
        .{ .s = ".5", .bits = 0x3fe0000000000000 },
        .{ .s = ".", .bits = invalid },
        .{ .s = "e5", .bits = invalid },
        .{ .s = "0x", .bits = invalid },
        .{ .s = "", .bits = invalid },
    };
    const f32_cases = [_]Case{
        .{ .s = "1.00000017881393432617187499", .bits = 0x3f800001 },
        .{ .s = "1e-45", .bits = 0x1 },
        .{ .s = "1.1754942e-38", .bits = 0x7fffff },
        .{ .s = "3.4028235677973366e38", .bits = 0x7f7fffff },
        .{ .s = "3.5e38", .bits = 0x7f800000 },
        .{ .s = "-0x1p-149", .bits = 0x80000001 },
        .{ .s = "nan", .bits = 0x7fc00000 },
    };
    const f16_cases = [_]Case{
        .{ .s = "65504", .bits = 0x7bff },
        .{ .s = "65519", .bits = 0x7bff },
        .{ .s = "65520", .bits = 0x7c00 },
        .{ .s = "6e-8", .bits = 0x1 },
        .{ .s = "0.1", .bits = 0x2e66 },
        .{ .s = "-inf", .bits = 0xfc00 },
        .{ .s = "1_0.5", .bits = 0x4940 },
        .{ .s = "0x1.ffcp15", .bits = 0x7bff },
    };
    const f80_cases = [_]Case{
        .{ .s = "0.0_000000000000000000000000000000", .bits = 0x0 },
        .{ .s = "-1e400", .bits = 0xc52fda763fc8cb9ff9e6 },
        .{ .s = "0x1p-16445", .bits = 0x1 },
        .{ .s = "-0.1", .bits = 0xbffbcccccccccccccccd },
        .{ .s = "1e-7", .bits = 0x3fe7d6bf94d5e57a42bc },
        .{ .s = "-8782.280230408667", .bits = 0xc00c89391ef4b8624726 },
        .{ .s = "1e27", .bits = 0x4058cecb8f27f4200f3a },
        .{ .s = "-1e28", .bits = 0xc05c813f3978f8940984 },
    };
    const f128_cases = [_]Case{
        .{ .s = "0x1.8p1", .bits = 0x40008000000000000000000000000000 },
        .{ .s = "0.1", .bits = 0x3ffb999999999999999999999999999a },
        .{ .s = "-0.1", .bits = 0xbffb999999999999999999999999999a },
        .{ .s = "-1e400", .bits = 0xc52fb4ec7f91973ff3cb1ccf26fbc178 },
        .{ .s = "-InFiNiTy", .bits = 0xffff0000000000000000000000000000 },
        .{ .s = "0.000_000_1", .bits = 0x3fe7ad7f29abcaf485787a6520ec08d2 },
        .{ .s = "8782_28_02_30_408667", .bits = 0x4033f336ff57391db000000000000000 },
    };
    var r = check(f64, &f64_cases, 1);
    if (r != 0) return r;
    r = check(f32, &f32_cases, 40);
    if (r != 0) return r;
    r = check(f16, &f16_cases, 47);
    if (r != 0) return r;
    r = check(f80, &f80_cases, 55);
    if (r != 0) return r;
    r = check(f128, &f128_cases, 63);
    if (r != 0) return r;
    return 0;
}
"#,
        0,
    );
}

/// An asm output has a type Zig's `zirAsm` admits, an operand a constraint
/// and a type its register class holds by the C operand rules, and a
/// `comptime_int` or `comptime_float` input is a `usize` or an `f64`.
#[test]
fn asm_operands_take_the_types_their_classes_hold() {
    for (body, msg, notes) in [
        (
            "var a: u128 = 1;\n    _ = &a;\n    asm volatile (\"\" : : [a] \"r\" (a));",
            "inline asm: 16-byte operand for constraint `r`",
            0,
        ),
        (
            "var a: u64 = 1;\n    var b: u128 = 2;\n    _ = &b;\n    \
             asm volatile (\"\" : [a] \"=r\" (a) : [b] \"0\" (b));",
            "inline asm: 16-byte operand for constraint `0`",
            0,
        ),
        (
            "var a: @Vector(4, u32) = @splat(1);\n    _ = &a;\n    \
             asm volatile (\"\" : : [a] \"{nosuch}\" (a));",
            "inline asm: unsupported constraint `{nosuch}`",
            0,
        ),
        (
            "var s: []u8 = undefined;\n    asm volatile (\"\" : [s] \"=r\" (s));",
            "invalid inline assembly output type `[]u8`",
            1,
        ),
        (
            "const E = enum { a };\n    _ = asm (\"\" : [e] \"=r\" (-> E));",
            "invalid inline assembly output type `root.main.E`",
            2,
        ),
        (
            "const S = struct { a: u8 };\n    _ = asm (\"\" : [s] \"=r\" (-> S));",
            "invalid inline assembly output type `root.main.S`",
            1,
        ),
        (
            "_ = asm (\"\" : [a] \"=r\" (-> [2]u8));",
            "invalid inline assembly output type `[2]u8`",
            1,
        ),
        (
            "_ = asm (\"\" : [o] \"=r\" (-> ?u32));",
            "invalid inline assembly output type `?u32`",
            0,
        ),
        (
            "const c: u64 = 1;\n    asm volatile (\"\" : [c] \"=r\" (c));",
            "asm cannot output to const `c`",
            0,
        ),
    ] {
        let src = alloc::format!(
            "fn g() callconv(.c) void {{}}\npub fn main() void {{\n    {body}\n}}\n"
        );
        let errs = compile_errors(&src);
        assert!(
            errs[0].message.starts_with(msg),
            "{src}: {}",
            errs[0].message
        );
        assert_eq!(errs[0].notes.len(), notes, "{src}");
    }
    let src = r#"
pub fn main() u8 {
    const a = asm ("mov %[i], %[o]" : [o] "=r" (-> u64) : [i] "r" (0x1234));
    const b = asm ("mov %[i], %[o]" : [o] "=r" (-> u64) : [i] "r" (1.5));
    const p = asm ("mov %[i], %[o]" : [o] "=r" (-> ?*const u8) : [i] "r" (@as(usize, 0)));
    const f: u64 = @bitCast(@as(f64, 1.5));
    return @intCast((a >> 8) + @intFromBool(b == f) + @intFromBool(p == null));
}
"#;
    let prog = compile_source_with_options(
        src,
        &CompileOptions {
            target: Target::LinuxX64,
            ..CompileOptions::default()
        },
    )
    .expect("asm operand compile");
    assert_eq!(vm(prog).run().expect("asm operand run"), 20);
}

/// A vector of elements whose bit size is not their byte size packs its
/// lanes by bit size, as Zig's `Type.abiSize` and `writeToPackedMemory`
/// lay it out: lane `i` at bit `i * @bitSizeOf(T)`, in comptime and
/// run-time `@bitCast`s, lane stores, lane pointers, and coercions to and from
/// arrays, which take a run-time index.
#[test]
fn a_vector_of_sub_byte_elements_packs_its_lanes() {
    run_zig_both(
        r#"

const V = @Vector(8, bool);
const c: V = .{ true, false, true, false, false, false, false, true };
const cbits: u8 = @bitCast(c);
const back: V = @bitCast(@as(u8, 0x85));
const Q = @Vector(4, u4);
const q: Q = .{ 1, 2, 3, 15 };
const qbits: u16 = @bitCast(q);
pub fn main() u8 {
    var n: u32 = 0;
    var buf: [16]u8 = "ab\r\ncd\r\nefgh\r\n12".*;
    _ = &buf;
    const scan: @Vector(16, u8) = buf;
    const cr: u16 = @bitCast(scan == @as(@Vector(16, u8), @splat('\r')));
    if (cr != 0x1044) return 1;
    var v: V = c;
    _ = &v;
    var x: u8 = 0x85;
    _ = &x;
    const rb: V = @bitCast(x);
    if (@sizeOf(V) == 1 and @sizeOf(Q) == 2 and @sizeOf(@Vector(2, u24)) == 8 and @sizeOf(@Vector(3, u1)) == 1) n |= 1;
    if (cbits == 0x85 and @as(u8, @bitCast(v)) == 0x85) n |= 2;
    if (back[2] and back[7] and !back[1] and rb[2] and rb[7] and !rb[1]) n |= 4;
    if (qbits == 0xf321) n |= 8;
    var i: usize = 7;
    _ = &i;
    v[7] = false;
    v[1] = true;
    const lanes: [8]bool = v;
    if (@as(u8, @bitCast(v)) == 0x07 and v[1] and !v[7] and lanes[i - 6] and !lanes[i]) n |= 16;
    var w: Q = q;
    var j: usize = 3;
    _ = &j;
    w[3] -= 5;
    w[0] += 1;
    const nibbles: [4]u4 = w;
    if (@as(u16, @bitCast(w)) == 0xa322 and w[3] == 10 and nibbles[j] == 10) n |= 32;
    const p = &w[2];
    p.* = 9;
    if (@as(u16, @bitCast(w)) == 0xa922) n |= 64;
    const arr: [4]u4 = w;
    const v2: Q = arr;
    if (arr[2] == 9 and @reduce(.Add, @as(@Vector(4, u8), v2)) == 2 + 2 + 9 + 10) n |= 128;
    const s: @Vector(3, i3) = .{ -4, 3, -1 };
    var s2 = s;
    _ = &s2;
    if (s2[0] == -4 and s2[2] == -1 and @as(u9, @bitCast(s2)) == 0b111_011_100) n |= 256;
    const d: @Vector(2, u24) = .{ 0xabcdef, 0x123456 };
    var d2 = d;
    _ = &d2;
    if (@as(u48, @bitCast(d2)) == 0x123456abcdef and d2[1] == 0x123456) n |= 512;
    const sel = @select(u8, @as(V, @bitCast(@as(u8, 0x0f))), @as(@Vector(8, u8), @splat(1)), @as(@Vector(8, u8), @splat(2)));
    if (@reduce(.Add, sel) == 12 and @reduce(.Or, v) and !@reduce(.And, v)) n |= 1024;
    var big: @Vector(5, u24) = .{ 1, 2, 0xabcdef, 4, 0x123456 };
    _ = &big;
    var bi: usize = 2;
    _ = &bi;
    var many: @Vector(128, bool) = @splat(false);
    many[100] = true;
    many[63] = true;
    const wide: [5]u24 = big;
    const flags: [128]bool = many;
    if (wide[bi] == 0xabcdef and wide[bi + 2] == 0x123456 and flags[bi * 50] and flags[bi + 61] and !flags[bi + 62]) n |= 4096;
    var u: @Vector(8, bool) = @splat(false);
    const up = &u;
    up[3] = true;
    up[5] = !up[3];
    inline for (0..2) |k| up[k * 6] = true;
    const kc: usize = 7;
    u[kc] = u[0];
    var pair: [2]@Vector(8, bool) = .{ @splat(false), @splat(true) };
    const mp: [*]@Vector(8, bool) = &pair;
    mp[0] = u;
    mp[i - 6][3] = false;
    if (@as(u8, @bitCast(pair[0])) == 0xc9 and @as(u8, @bitCast(pair[1])) == 0xf7 and up.*[3] and mp[1][4]) n |= 8192;
    const ov = @addWithOverflow(@as(@Vector(4, u8), .{ 255, 1, 200, 0 }), @as(@Vector(4, u8), .{ 1, 1, 100, 0 }));
    if (@as(u4, @bitCast(ov[1])) == 0b0101) n |= 2048;
    return if (n == 16383) 42 else @truncate(n);
}
"#,
        42,
    );
    for place in ["const p = &v[i];\n    _ = p;", "v[i] += 1;", "_ = (&v)[i];"] {
        let src = format!(
            "pub fn main() void {{\n    var v: @Vector(4, u32) = @splat(0);\n    var i: usize = 1;\n    _ = &i;\n    {place}\n    _ = &v;\n}}\n"
        );
        let errs = compile_errors(&src);
        assert_eq!(
            errs[0].message, "vector index not comptime known",
            "{place}"
        );
    }
}

/// `builtin.cpu` is the target's baseline model, or Zig's model of the CPU
/// `-march=` / `-mcpu=` names with what the extension options change from
/// that CPU's own, or with no such model the options' extensions over the
/// baseline; the x86 extensions reach code generation as for C.
#[test]
fn builtin_cpu_is_the_cpu_the_options_select() {
    use crate::zig::cpu::CpuChoice;
    use crate::{Aarch64Features, X86Features};
    let choice = |model: Option<&str>, names: alloc::vec::Vec<(&'static str, bool)>| CpuChoice {
        model: model.map(String::from),
        features: names,
    };
    let znver3 = X86Features::for_cpu("znver3").unwrap();
    let mut no_sha = znver3;
    no_sha.disable("sha");
    let mut v1 = Aarch64Features::for_cpu("neoverse-v1").unwrap();
    v1.apply("nosve").unwrap();
    let v82 = Aarch64Features::for_arch("armv8.2-a").unwrap();
    let a72 = Aarch64Features::for_cpu("cortex-a72").unwrap();
    let cases = [
        (
            Target::LinuxX64,
            CpuChoice::default(),
            X86Features::NONE,
            "sse2 mmx",
            "avx2 sha",
        ),
        (
            Target::LinuxX64,
            choice(Some("znver3"), znver3.names().collect()),
            znver3,
            "avx2 sha",
            "avx512f",
        ),
        (
            Target::LinuxX64,
            choice(Some("znver3"), no_sha.names().collect()),
            no_sha,
            "avx2",
            "sha",
        ),
        (
            Target::MacOSAarch64,
            CpuChoice::default(),
            X86Features::NONE,
            "aes sha3 v8_4a",
            "v8_5a sve",
        ),
        (
            Target::LinuxAarch64,
            CpuChoice::default(),
            X86Features::NONE,
            "neon",
            "aes lse",
        ),
        (
            Target::LinuxAarch64,
            choice(Some("cortex-a72"), a72.names().collect()),
            X86Features::NONE,
            "aes",
            "lse",
        ),
        (
            Target::LinuxAarch64,
            choice(Some("neoverse-v1"), v1.names().collect()),
            X86Features::NONE,
            "sha3",
            "sve",
        ),
        (
            Target::LinuxAarch64,
            choice(None, v82.names().collect()),
            X86Features::NONE,
            "v8_2a lse",
            "aes",
        ),
    ];
    for (target, cpu, x86, on, off) in cases {
        let ns = if target.is_aarch64() {
            "aarch64"
        } else {
            "x86"
        };
        let mut src = String::from(
            "const std = @import(\"std\");\nconst builtin = @import(\"builtin\");\ncomptime {\n",
        );
        for (want, list) in [(true, on), (false, off)] {
            for f in list.split(' ') {
                src += &alloc::format!(
                    "    if (std.Target.{ns}.featureSetHas(builtin.cpu.features, .{f}) != {want}) @compileError(\"{f}\");\n"
                );
            }
        }
        src += "}\nexport fn f() void {}\n";
        let mut opts = CompileOptions::default().with_target(target);
        opts.cpu = cpu.clone();
        opts.x86_features = x86;
        let prog = compile_source_with_options(&src, &opts)
            .unwrap_or_else(|e| panic!("{target:?} {:?}: {}", cpu.model, format_errors(&src, &e)));
        assert!(prog.x86_features == x86);
    }
    // Every extension the options name is a feature of Zig's but `tme`,
    // which LLVM, and so Zig, no longer has.
    for (name, _) in X86Features::NONE.names() {
        assert!(
            crate::zig::cpu::zig_feature(false, name).is_some(),
            "{name}"
        );
    }
    for (name, _) in Aarch64Features::NONE.names() {
        assert!(
            crate::zig::cpu::zig_feature(true, name).is_some() || name == "tme",
            "{name}"
        );
    }
}

/// An operand bound to one SIMD register by LLVM's `{xmm0}` / `{v3}` takes
/// it, though another SIMD operand would take it first, and the template
/// reads it by name.
#[test]
#[cfg(feature = "inline-asm")]
#[cfg(feature = "std")]
fn an_asm_operand_bound_to_a_simd_register_takes_it() {
    let src = r#"
const builtin = @import("builtin");
const V = @Vector(4, u32);
fn pick(a: V, w: V) V {
    return switch (builtin.cpu.arch) {
        .x86_64 => asm ("movdqa %%xmm0, %[out]\n\tpaddd %[a], %[out]"
            : [out] "=&x" (-> V),
            : [a] "x" (a),
              [_] "{xmm0}" (w),
        ),
        else => asm ("mov %[out].16b, v3.16b\n\tadd %[out].4s, %[out].4s, %[a].4s"
            : [out] "=&w" (-> V),
            : [a] "w" (a),
              [_] "{v3}" (w),
        ),
    };
}
pub fn main() u8 {
    var a: V = .{ 1, 2, 3, 4 };
    var w: V = .{ 10, 20, 30, 40 };
    _ = .{ &a, &w };
    const r = pick(a, w);
    return @intCast(r[0] + r[3]);
}
"#;
    assert_eq!(run_zig_jit(src), 55);
    assert_eq!(run_zig_opt(src), 55);
}

/// An `X` operand holding a function's address prints as its symbol, which
/// the template calls: `%[f:P]` on x86-64, `%[f]` on AArch64.
#[test]
#[cfg(feature = "inline-asm")]
#[cfg(feature = "std")]
fn an_x_operand_holding_a_function_address_is_its_symbol() {
    let src = r#"
const builtin = @import("builtin");
var hit: u8 = 0;
fn landing() callconv(.c) void {
    hit += 42;
}
pub fn main() u8 {
    switch (builtin.cpu.arch) {
        .x86_64 => asm volatile ("call %[f:P]"
            :
            : [f] "X" (&landing),
            : .{ .rax = true, .rcx = true, .rdx = true, .rsi = true, .rdi = true, .r8 = true,
                 .r9 = true, .r10 = true, .r11 = true, .memory = true }),
        else => asm volatile ("bl %[f]"
            :
            : [f] "X" (&landing),
            : .{ .x0 = true, .x1 = true, .x2 = true, .x3 = true, .x4 = true, .x5 = true,
                 .x6 = true, .x7 = true, .x8 = true, .x9 = true, .x10 = true, .x11 = true,
                 .x12 = true, .x13 = true, .x14 = true, .x15 = true, .x16 = true, .x17 = true,
                 .x30 = true, .memory = true }),
    }
    return hit;
}
"#;
    assert_eq!(run_zig_jit(src), 42);
    assert_eq!(run_zig_opt(src), 42);
}

/// The operands of a comparison take no result type and resolve as peers:
/// a pointer compares with an optional pointer as `?*T`, null unequal.
#[test]
fn a_pointer_compares_with_an_optional_pointer() {
    run_zig_both(
        r#"
const F = struct {
    x: u32,
    const finished: ?*F = @ptrFromInt(@alignOf(F));
};
pub fn main() u8 {
    var f: F = .{ .x = 1 };
    const p: *F = &f;
    var none: ?*F = null;
    _ = &none;
    var r: u8 = 0;
    if (p != F.finished) r += 10;
    if (F.finished != p) r += 10;
    if (p == none) r += 100;
    if (p == @as(?*F, p)) r += 20;
    if (@as(*F, @ptrFromInt(@alignOf(F))) == F.finished) r += 2;
    return r;
}
"#,
        42,
    );
}

/// A `callconv` operand has the result type `std.builtin.CallingConvention`,
/// so a decl literal call (`.withStackAlign`) resolves there, and the
/// target's own name for the C convention (`@typeInfo`, `CallingConvention.c`)
/// names the C convention.
#[test]
fn a_calling_convention_resolves_by_its_value() {
    run_zig_both(
        r#"
const CC = @import("std").builtin.CallingConvention;
fn f(x: u32) callconv(.withStackAlign(.c, 16)) u32 {
    return x + 2;
}
fn cf(x: u32) callconv(.c) u32 {
    return x + 1;
}
pub fn main() u8 {
    const cc = comptime CC.withStackAlign(.c, 32);
    const t: CC.Tag = cc;
    const c_tag: CC.Tag = CC.c;
    var r: u8 = @intCast(f(10));
    if (t == c_tag and comptime !CC.eql(cc, CC.c)) r += 4;
    const T = @Fn(&.{u32}, &.{.{}}, u32, .{ .@"callconv" = CC.c });
    const U = @Fn(&.{u32}, &.{.{}}, u32, @typeInfo(@TypeOf(cf)).@"fn".attrs);
    const p: *const T = &cf;
    const q: *const U = &cf;
    if (T == @TypeOf(cf) and U == T) r += 4;
    return r + @as(u8, @intCast(p(9) + q(11)));
}
"#,
        42,
    );
}

/// A declaration naming an `extern` function is a method of its container
/// and a decl literal of its result type, as a Zig function's is.
#[test]
fn an_extern_function_is_a_method_and_a_decl_literal() {
    run_zig_both(
        r#"
const Str = opaque {
    pub const len = len_f;
    pub const len2 = strlen;
};
pub const len_f = strlen;
extern "c" fn strlen(s: *const Str) usize;
const Mag = enum(c_int) {
    _,
    pub const of = abs;
};
extern "c" fn abs(x: c_int) Mag;
pub fn main() u8 {
    const s: [*:0]const u8 = "abcdefghijklmnop";
    const o: *const Str = @ptrCast(s);
    const m: Mag = .of(-10);
    return @intCast(o.len() + o.len2() + @as(usize, @intCast(@intFromEnum(m))));
}
"#,
        42,
    );
}

/// A Zig unit's DWARF names its language and each function by its
/// declaration, and a call's row is at its `(`, as Zig's AstGen places it.
#[cfg(feature = "debuginfo")]
#[test]
fn debug_info_is_zig_named_and_columned() {
    let src = "\
noinline fn inner(n: u32) u32 {
    return n + 1;
}
pub fn main() u8 {
    var k: u32 = 3;
    _ = &k;
    return @intCast(inner(k));
}
";
    let opts = CompileOptions {
        target: Target::LinuxX64,
        ..CompileOptions::default()
    };
    let prog = compile_source_with_options(src, &opts)
        .unwrap_or_else(|errs| panic!("{}", format_errors(src, &errs)));
    let info = crate::badc_backend::elf_debug_info(&prog, Target::LinuxX64);
    let unit = &info.units[0];
    assert_eq!(unit.language, 0x27, "DW_LANG_Zig");
    let names: alloc::vec::Vec<&str> = unit.functions.iter().map(|f| f.name.as_str()).collect();
    assert!(
        names.contains(&"inner") && names.contains(&"main"),
        "{names:?}"
    );
    let rows: alloc::vec::Vec<(u32, u32)> = (unit.lines.iter())
        .flat_map(|s| s.rows.iter().map(|r| (r.line, r.column)))
        .collect();
    assert!(rows.contains(&(7, 26)), "the `(` of `inner(k)`: {rows:?}");
}

/// Zig's `optional_shape`: a pointer-like optional and an optional of it
/// differ in memory, so a `null` of `?*T` coerced to `??*T` is wrapped, at
/// comptime as at run time.
#[test]
fn a_null_pointer_optional_coerced_to_an_optional_of_it_is_wrapped() {
    for x in ["?*u8", "?[*:0]u8", "?u8"] {
        let src = format!(
            "const X = {x};\nfn wrap(v: X) ?X {{\n    return v;\n}}\npub fn main() u8 {{\n    var r: u8 = 0;\n    const v: X = null;\n    const w: ?X = v;\n    if (w != null) r |= 1;\n    if (wrap(null) != null) r |= 2;\n    var rv: X = null;\n    _ = &rv;\n    const rw: ?X = rv;\n    if (rw != null) r |= 4;\n    if (comptime wrap(null) != null) r |= 8;\n    return r;\n}}\n"
        );
        run_zig_both(&src, 15);
    }
}

/// A sentinel is a comptime value of any type `==` compares: it stays in the
/// sequence's type, follows an array literal's elements, and is what
/// `@typeInfo`, `@Pointer`, comptime indexing and `@typeName` give.
#[test]
fn a_sentinel_of_any_comparable_type_is_kept_in_its_type() {
    let src = r#"const std = @import("std");
const E = enum(u8) { a, b, z };
fn len(p: [*:null]const ?[*:0]const u8) usize {
    var n: usize = 0;
    while (p[n] != null) n += 1;
    return n;
}
fn eql(comptime a: []const u8, comptime b: []const u8) bool {
    return comptime std.mem.eql(u8, a, b);
}
pub fn main() u8 {
    var r: u8 = 0;
    const f = [_:1.5]f32{ 1, 2 };
    var i: usize = 2;
    _ = &i;
    if (f[i] == 1.5) r |= 1;
    var w = [_]u256{ 5, 1 << 200 };
    var n: usize = 1;
    _ = &n;
    if (w[0..n :1 << 200].len == 1) r |= 2;
    var e = [_]E{ .a, .z };
    if (e[0..n :.z].len == 1) r |= 4;
    var s: [*:0]u8 = @constCast("ab");
    _ = &s;
    var env = [_:null]?[*:0]u8{ s, s };
    const p: [*:null]?[*:0]u8 = &env;
    if (len(p) == 2) r |= 8;
    if (std.meta.sentinel([:null]?[*:0]u8).? == null) r |= 16;
    const P = @Pointer(.many, .{ .@"const" = true }, f64, @as(f64, -0.0));
    if (@as(u64, @bitCast(@typeInfo(P).pointer.sentinel().?)) >> 63 == 1) r |= 32;
    const c = comptime blk: {
        const x = [_:2.5]f64{1.0};
        const y = x[0..1 :2.5];
        break :blk x[1] + y[1];
    };
    if (c == 5.0) r |= 64;
    if (eql(@typeName([2:1.5]f32), "[2:1.5]f32") and eql(@typeName([1:true]bool), "[1:true]bool") and
        eql(@typeName(P), "[*:-0]const f64") and eql(@typeName([*:null]?*u8), "[*:null]?*u8")) r |= 128;
    return r;
}
"#;
    run_zig_both(src, 255);
}

/// The safe modes check a slice's sentinel with the element type's `!=`:
/// a NaN differs from itself, `-0.0` equals `0.0`, and `null` is no payload.
#[test]
fn a_slice_sentinel_is_checked_with_the_element_types_inequality() {
    let aborted = if cfg!(windows) { 3 } else { 134 };
    let program = |decl: &str, slice: &str| {
        format!(
            "const nan: f32 = @bitCast(@as(u32, 0x7fc00000));\nconst x: u8 = 1;\npub fn main() u8 {{\n    var n: usize = 1;\n    _ = &n;\n    var a = {decl};\n    _ = &a;\n    _ = a[0..n {slice}];\n    return 0;\n}}\n"
        )
    };
    let cases = [
        ("[_]f32{ 1, nan }", ":nan", aborted),
        ("[_]f32{ 1, -0.0 }", ":0.0", 0),
        ("[_]u256{ 5, 7 }", ":1 << 200", aborted),
        ("[_]u256{ 5, 1 << 200 }", ":1 << 200", 0),
        ("[_]bool{ true, true }", ":false", aborted),
        ("[_]?*const u8{ &x, &x }", ":null", aborted),
        ("[_]?*const u8{ &x, null }", ":null", 0),
    ];
    for (decl, slice, safe) in cases {
        let src = program(decl, slice);
        for (mode, want) in [
            (BuildMode::Debug, safe),
            (BuildMode::ReleaseSafe, safe),
            (BuildMode::ReleaseFast, 0),
        ] {
            assert_eq!(vm_status_in(&src, mode), want, "{mode:?}: {decl} {slice}");
        }
    }
}

/// Zig's `checkSentinelType`: a sentinel's type is one `==` compares.
#[test]
fn a_sentinel_of_a_type_that_does_not_compare_is_an_error() {
    let src = "const S = struct { x: u8 };\npub fn main() void {\n    const a = [_:.{ .x = 1 }]S{.{ .x = 0 }};\n    _ = a;\n}\n";
    let errs = compile_errors(src);
    assert!(
        errs.iter()
            .any(|e| e.message == "non-scalar sentinel type `root.S`"),
        "{}",
        format_errors(src, &errs)
    );
}

/// A unary operator's operand has no result type, as AstGen evaluates it,
/// and the value coerces to the result type: a negated float literal
/// becomes an optional float at comptime.
#[test]
fn a_negated_float_literal_coerces_to_an_optional_result_type() {
    let src = "fn f(comptime x: ?f64) f64 {\n    return x.?;\n}\npub fn main() u8 {\n    const P = @Pointer(.many, .{}, f64, -0.0);\n    const s = @typeInfo(P).pointer.sentinel().?;\n    var r: u8 = 0;\n    if (f(-1.5) == -1.5) r |= 1;\n    if (@as(u64, @bitCast(s)) >> 63 == 1) r |= 2;\n    const o: ?f32 = comptime -2.5;\n    if (o.? == -2.5) r |= 4;\n    return r;\n}\n";
    run_zig_both(src, 7);
}

/// A naked function has no frame: the registers its assembly declares
/// clobbered are not saved, its parameters are not homed, a comptime-known
/// constant takes no slot, and the end of its body is unreachable.
#[test]
#[cfg(feature = "inline-asm")]
#[cfg(feature = "std")]
fn a_naked_function_has_no_frame() {
    let src = r#"
const builtin = @import("builtin");
const S = extern struct { a: u64, b: u64, c: u64 };
fn inc(x: u32, s: S) callconv(.naked) u32 {
    const k: u32 = 1;
    _ = x;
    _ = s;
    switch (builtin.cpu.arch) {
        .x86_64 => if (builtin.os.tag == .windows) asm volatile ("movl %%ecx, %%eax\n\taddl %[k], %%eax\n\tretq"
            :
            : [k] "i" (k),
            : .{ .rbx = true, .r12 = true }) else asm volatile ("movl %%edi, %%eax\n\taddl %[k], %%eax\n\tretq"
            :
            : [k] "i" (k),
            : .{ .rbx = true, .r12 = true }),
        else => asm volatile ("add w0, w0, %[k]\n\tret"
            :
            : [k] "i" (k),
            : .{ .x19 = true, .x20 = true }),
    }
}
pub fn main() u8 {
    const f: *const fn (u32, S) callconv(.c) u32 = @ptrCast(&inc);
    return @intCast(f(41, .{ .a = 1, .b = 2, .c = 3 }));
}
"#;
    assert_eq!(run_zig_jit(src), 42);
    assert_eq!(run_zig_opt(src), 42);
}

/// In a naked function Zig rejects a runtime local, a runtime call,
/// `@panic` and `return`, and it rejects a call of a naked function.
#[test]
fn a_naked_function_body_is_checked_as_zig_checks_it() {
    for (body, call, msg) in [
        (
            "var x: u32 = 1;\n    _ = &x;",
            "_ = &bad;",
            "local variable in naked function",
        ),
        (
            "helper();",
            "_ = &bad;",
            "runtime call not allowed in naked function",
        ),
        (
            "@panic(\"no\");",
            "_ = &bad;",
            "runtime @panic not allowed in naked function",
        ),
        ("return;", "_ = &bad;", "cannot return from naked function"),
        (
            "",
            "bad();",
            "unable to call function with calling convention `naked`",
        ),
    ] {
        let src = format!(
            "fn helper() void {{}}\nfn bad() callconv(.naked) void {{\n    {body}\n}}\npub fn main() void {{\n    helper();\n    {call}\n}}\n"
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message == msg),
            "{}",
            format_errors(&src, &errs)
        );
    }
}

/// The default values of a struct's runtime fields are evaluated once its
/// layout is final, as Zig's `struct_defaults` unit follows `type_layout`.
#[test]
fn a_field_default_reads_its_struct_s_final_layout() {
    let src = r#"
const Rec = struct {
    x: u32 = @sizeOf(Rec),
    y: u64 = @alignOf(Rec),
};
pub fn main() u8 {
    const r: Rec = .{};
    return @intCast(r.x * 10 + r.y);
}
"#;
    run_zig_both(src, 168);
}

/// A layout query on a container whose fields are being resolved is a
/// dependency loop, worded by the reason the layout was needed, as Zig's
/// `ensureLayoutResolved`.
#[test]
fn a_layout_needed_while_its_fields_resolve_is_a_dependency_loop() {
    for (decls, msg) in [
        (
            "const A = struct { a: A };",
            "type `root.A` depends on itself for field declared here",
        ),
        (
            "const A = union { a: A, b: u8 };",
            "type `root.A` depends on itself for field declared here",
        ),
        (
            "const A = struct { x: [@sizeOf(A)]u8 };",
            "type `root.A` depends on itself for size query here",
        ),
        (
            "const A = struct { x: [@alignOf(A)]u8 };",
            "type `root.A` depends on itself for alignment query here",
        ),
        (
            "const A = struct { x: [@typeInfo(A).@\"struct\".field_attrs.len]u8 };",
            "type `root.A` depends on itself for type information query here",
        ),
        (
            "fn w(comptime T: type, v: ?T) usize {\n    _ = v;\n    return 4;\n}\nconst A = struct { x: [w(A, null)]u8, t: type };",
            "type `root.A` depends on itself for coercion performed here",
        ),
        (
            "const A = struct { x: [blk: { const v = A{ .x = undefined }; _ = v; break :blk 1; }]u8 };",
            "type `root.A` depends on itself for initialization performed here",
        ),
        (
            "const A = struct { x: [blk: { const v: A = .{ .x = undefined }; _ = v; break :blk 1; }]u8 };",
            "type `root.A` depends on itself for constant declared here",
        ),
        (
            "const A = struct { x: [blk: { var v: A = undefined; _ = &v; break :blk 1; }]u8 };",
            "type `root.A` depends on itself for variable declared here",
        ),
        (
            "const A = struct { comptime x: u32 = @sizeOf(A), y: u32 };",
            "type `root.A` depends on itself for size query here",
        ),
        (
            "const A = struct { x: u32 = 0, n: u32 = (A{}).x };",
            "default field values of `root.A` depend on themselves for initialization here",
        ),
    ] {
        let src = format!(
            "{decls}\nexport fn f() u32 {{\n    var r: A = undefined;\n    _ = &r;\n    return 0;\n}}\n"
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message == msg),
            "{}",
            format_errors(&src, &errs)
        );
    }
}

/// A loop through other containers names each dependency on the way.
#[test]
fn a_layout_loop_through_other_containers_names_each_step() {
    let src = "const A = struct { b: B };\nconst B = struct { c: [2]C };\nconst C = struct { a: ?A };\nexport fn f() u32 {\n    var r: A = undefined;\n    _ = &r;\n    return 0;\n}\n";
    let errs = compile_errors(src);
    let e = errs
        .iter()
        .find(|e| e.message == "dependency loop with length 3");
    let notes: Vec<&str> = e
        .map(|e| e.notes.iter().map(|n| n.message.as_str()).collect())
        .unwrap_or_default();
    assert_eq!(
        notes,
        [
            "type `root.A` depends on type `root.B` for field declared here",
            "type `root.B` depends on type `root.C` for field declared here",
            "type `root.C` depends on type `root.A` for field declared here",
            "eliminate any one of these dependencies to break the loop",
        ],
        "{}",
        format_errors(src, &errs)
    );
}

/// A check Sema would emit as a call of the panic handler is rejected in a
/// naked function, as Zig's `analyzeCall` rejects it; an operation's own
/// check (`add_safe`) traps, and `@setRuntimeSafety(false)` drops the check.
#[test]
fn a_safety_check_in_a_naked_function_is_rejected() {
    let msg = "runtime safety check not allowed in naked function";
    let hint = "use @setRuntimeSafety to disable runtime safety";
    let end = "the end of a naked function is implicitly unreachable";
    for (body, notes) in [
        ("g[i] = 0;", &[hint][..]),
        ("asm volatile (\"\");\n    unreachable;", &[hint, end][..]),
    ] {
        let src = format!(
            "var g: [4]u32 = .{{ 1, 2, 3, 4 }};\nvar i: usize = 2;\nexport fn f() callconv(.naked) void {{\n    {body}\n}}\n"
        );
        let errs = compile_errors(&src);
        let e = errs.iter().find(|e| e.message == msg);
        let got: Vec<&str> = e
            .map(|e| e.notes.iter().map(|n| n.message.as_str()).collect())
            .unwrap_or_default();
        assert_eq!(got, notes, "{}", format_errors(&src, &errs));
    }
    for body in [
        "@setRuntimeSafety(false);\n    g[i] = 0;",
        "g[0] = g[1] + 1;",
    ] {
        let src = format!(
            "var g: [4]u32 = .{{ 1, 2, 3, 4 }};\nvar i: usize = 2;\nexport fn f() callconv(.naked) void {{\n    {body}\n    asm volatile (\"ret\");\n}}\n"
        );
        if let Err(errs) = compile_source(&src) {
            panic!("{}", format_errors(&src, &errs));
        }
    }
}

/// A runtime constant and an inline call's parameters in a naked function
/// are values, which need no frame.
#[test]
#[cfg(feature = "inline-asm")]
#[cfg(feature = "std")]
fn a_naked_function_holds_runtime_constants_in_registers() {
    let src = r#"
const builtin = @import("builtin");
var g: u64 = 40;
fn bump(a: u64) callconv(.@"inline") u64 {
    return a + 1;
}
fn get() callconv(.naked) u64 {
    const x = bump(g);
    const y: u64 = if (x > 40) x + 1 else 0;
    switch (builtin.cpu.arch) {
        .x86_64 => asm volatile ("movq %[y], %%rax\n\tretq"
            :
            : [y] "r" (y),
        ),
        else => asm volatile ("mov x0, %[y]\n\tret"
            :
            : [y] "r" (y),
        ),
    }
}
pub fn main() u8 {
    const f: *const fn () callconv(.c) u64 = @ptrCast(&get);
    return @intCast(f());
}
"#;
    assert_eq!(run_zig_jit(src), 42);
    assert_eq!(run_zig_opt(src), 42);
}

/// `@sin`, `@cos`, `@tan`, `@exp`, `@exp2`, `@log`, `@log2` and `@log10` of an
/// `f80` or `f128` operand, a vector's lanes included, give compiler-rt's
/// results for its format at run time and at comptime, as Zig 0.17.1's
/// builtins do; the table holds Zig's. A comptime call does not count
/// against the branch quota.
#[test]
#[cfg(feature = "linker")]
fn a_transcendental_builtin_computes_in_its_operand_s_format() {
    let src = r#"
fn apply(comptime op: u8, v: anytype) @TypeOf(v) {
    return switch (op) {
        0 => @sin(v),
        1 => @cos(v),
        2 => @tan(v),
        3 => @exp(v),
        4 => @exp2(v),
        5 => @log(v),
        6 => @log2(v),
        else => @log10(v),
    };
}

fn mismatches(comptime T: type, table: anytype) u32 {
    const U = @Int(.unsigned, @bitSizeOf(T));
    var bad: u32 = 0;
    inline for (0..8) |op| {
        for (table[op]) |c| {
            var v: T = @bitCast(@as(U, c[0]));
            _ = &v;
            bad += @intFromBool(@as(U, @bitCast(apply(op, v))) != c[1]);
            const lanes = apply(op, @Vector(2, T){ v, -v });
            bad += @intFromBool(@as(U, @bitCast(lanes[0])) != c[1]);
        }
    }
    return bad;
}

pub fn main() u8 {
    const at_comptime = comptime blk: {
        @setEvalBranchQuota(100_000);
        break :blk mismatches(f128, q) + mismatches(f80, x);
    };
    const e: u128 = @bitCast(@as(f128, @exp(1.0)));
    const s: u128 = @bitCast(@sin(@as(f128, 1e30)));
    const known = @intFromBool(e != 0x40005bf0a8b1457695355fb8ac404e7a) +
        @intFromBool(s != 0xbffb711e6ba878b87f21c4f31adddfb8);
    return @intCast(42 + mismatches(f128, q) + mismatches(f80, x) + at_comptime + known);
}

const q = [8][4][2]u128{
    .{
        .{ 0x3ffe0000000000000000000000000000, 0x3ffdeaee8744b05efe8764bc364fd838 },
        .{ 0x40008000000000000000000000000000, 0x3ffc210386db6d55b4f1c817423418a8 },
        .{ 0x406293e5939a08ce9dbd480000000000, 0xbffb711e6ba878b87f21c4f31adddfb8 },
        .{ 0x3fddb7cdfd9d7bdbab7d6ae6881cb511, 0x3fddb7cdfd9d7bdbab7d5d61001d6d3a },
    },
    .{
        .{ 0x3ffe0000000000000000000000000000, 0x3ffec1528065b7d4f9db7bbb3b45f5f6 },
        .{ 0x40008000000000000000000000000000, 0xbffefae04be85e5d260fbff05fbed4e1 },
        .{ 0x406293e5939a08ce9dbd480000000000, 0xbffefdeab18a1325231190b7370a7add },
        .{ 0x3fddb7cdfd9d7bdbab7d6ae6881cb511, 0x3ffeffffffffffffffffd0c6bde6db7c },
    },
    .{
        .{ 0x3ffe0000000000000000000000000000, 0x3ffe17b4f5bf3474a431796480788244 },
        .{ 0x40008000000000000000000000000000, 0xbffc23ef71254b86f0ccb0b27dff8543 },
        .{ 0x406293e5939a08ce9dbd480000000000, 0x3ffb72a07881bb41a1edd57cbd9c6d18 },
        .{ 0x3ffe594317acc4ef88b97785729b280f, 0x3ffe9943711dc2ce921ea67d74e771bb },
    },
    .{
        .{ 0x3ffe0000000000000000000000000000, 0x3fffa61298e1e069bc972dfefab6df34 },
        .{ 0x40008000000000000000000000000000, 0x4003415e5bf6fb105f2d4bdfc53744c4 },
        .{ 0x3fddb7cdfd9d7bdbab7d6ae6881cb511, 0x3fff000000006df37f6776938bebf05d },
        .{ 0x4008f440000000000000000000000000, 0x45a255a731996583ae8e10de8c7a7703 },
    },
    .{
        .{ 0x3ffe0000000000000000000000000000, 0x3fff6a09e667f3bcc908b2fb1366ea95 },
        .{ 0x40008000000000000000000000000000, 0x40020000000000000000000000000000 },
        .{ 0x3fddb7cdfd9d7bdbab7d6ae6881cb511, 0x3fff000000004c365bd0908848ce7456 },
        .{ 0x4008f440000000000000000000000000, 0x43e76a09e667f3bcc908b2fb1366ea95 },
    },
    .{
        .{ 0x3ffe0000000000000000000000000000, 0xbffe62e42fefa39ef35793c7673007e6 },
        .{ 0x40008000000000000000000000000000, 0x3fff193ea7aad030a976a4198d55053b },
        .{ 0x3ffee666666666666666666666666666, 0xbffaa431d5bcc19378ec7d853af7a581 },
        .{ 0x4008f440000000000000000000000000, 0x4001ba20da39bd28c22697c27584e9db },
    },
    .{
        .{ 0x3ffe0000000000000000000000000000, 0xbfff0000000000000000000000000000 },
        .{ 0x40008000000000000000000000000000, 0x3fff95c01a39fbd6879fa00b120a068c },
        .{ 0x3ffee666666666666666666666666666, 0xbffb2f1b3bd2f9e17b1d2fcaaae2ce15 },
        .{ 0x4008f440000000000000000000000000, 0x40023eed9cd76ae85197c1c9f812dbf6 },
    },
    .{
        .{ 0x3ffe0000000000000000000000000000, 0xbffd34413509f79fef311f12b35816f9 },
        .{ 0x40008000000000000000000000000000, 0x3ffde8927964fd5fd08c30343a821a24 },
        .{ 0x3ffee666666666666666666666666666, 0xbff96cf9f8b075bd265d244ff2faf5db },
        .{ 0x4008f440000000000000000000000000, 0x400080071d1b9ba345c1714e3d62c1d2 },
    },
};
const x = [8][4][2]u80{
    .{
        .{ 0x3ffe8000000000000000, 0x3ffdf57743a2582f7f44 },
        .{ 0x4000c000000000000000, 0x3ffc9081c36db6aada79 },
        .{ 0x4062c9f2c9cd04674edf, 0x3ffdf3644284b6eceaae },
        .{ 0x3fdddbe6fecebdedd5bf, 0x3fdddbe6fecebdedd5bf },
    },
    .{
        .{ 0x3ffe8000000000000000, 0x3ffee0a94032dbea7cee },
        .{ 0x4000c000000000000000, 0xbffefd7025f42f2e9308 },
        .{ 0x4062c9f2c9cd04674edf, 0x3ffee139806596ed9f92 },
        .{ 0x3fdddbe6fecebdedd5bf, 0x3fff8000000000000000 },
    },
    .{
        .{ 0x3ffe8000000000000000, 0x3ffe8bda7adf9a3a5219 },
        .{ 0x4000c000000000000000, 0xbffc91f7b892a5c37866 },
        .{ 0x4062c9f2c9cd04674edf, 0x3ffe8a5320487e1a8157 },
        .{ 0x3ffeaca18bd66277c45d, 0x3ffecca1b88ee1674910 },
    },
    .{
        .{ 0x3ffe8000000000000000, 0x3fffd3094c70f034de4c },
        .{ 0x4000c000000000000000, 0x4003a0af2dfb7d882f97 },
        .{ 0x3fdddbe6fecebdedd5bf, 0x3fff8000000036f9bfb4 },
        .{ 0x4008fa20000000000000, 0x45a2aad398ccb2c1d747 },
    },
    .{
        .{ 0x3ffe8000000000000000, 0x3fffb504f333f9de6484 },
        .{ 0x4000c000000000000000, 0x40028000000000000000 },
        .{ 0x3fdddbe6fecebdedd5bf, 0x3fff80000000261b2de8 },
        .{ 0x4008fa20000000000000, 0x43e7b504f333f9de6484 },
    },
    .{
        .{ 0x3ffe8000000000000000, 0xbffeb17217f7d1cf79ac },
        .{ 0x4000c000000000000000, 0x3fff8c9f53d5681854bb },
        .{ 0x3ffef333333333333333, 0xbffad218eade60c9bc7a },
        .{ 0x4008fa20000000000000, 0x4001dd106d1cde946113 },
    },
    .{
        .{ 0x3ffe8000000000000000, 0xbfff8000000000000000 },
        .{ 0x4000c000000000000000, 0x3fffcae00d1cfdeb43d0 },
        .{ 0x3ffef333333333333333, 0xbffb978d9de97cf0bd91 },
        .{ 0x4008fa20000000000000, 0x40029f76ce6bb57428cc },
    },
    .{
        .{ 0x3ffe8000000000000000, 0xbffd9a209a84fbcff799 },
        .{ 0x4000c000000000000000, 0x3ffdf4493cb27eafe846 },
        .{ 0x3ffef333333333333333, 0xbff9b67cfc583ade9331 },
        .{ 0x4008fa20000000000000, 0x4000c0038e8dcdd1a2e1 },
    },
};
"#;
    run_zig_both(src, 42);
}

/// A calling convention's options are part of the function type, as Zig's
/// `std.meta.eql` on two conventions compares them: they print, reflect
/// and keep two types apart.
#[test]
fn a_calling_conventions_options_are_part_of_the_function_type() {
    let src = r#"
const std = @import("std");
const CC = std.builtin.CallingConvention;
fn f(x: u32) callconv(.withStackAlign(.c, 16)) u32 {
    return x;
}
pub fn main() u8 {
    var r: u8 = 0;
    if (@TypeOf(f) != fn (u32) callconv(.c) u32) r |= 1;
    if (@TypeOf(f) == fn (u32) callconv(CC.withStackAlign(.c, 16)) u32) r |= 2;
    const want = "fn (u32) callconv(.{ ." ++ @tagName(CC.c) ++ " = .{ .incoming_stack_alignment = 16 } }) u32";
    if (std.mem.eql(u8, @typeName(@TypeOf(f)), want)) r |= 4;
    const cc = @typeInfo(@TypeOf(f)).@"fn".attrs.@"callconv";
    if (@field(cc, @tagName(CC.c)).incoming_stack_alignment.? == 16) r |= 8;
    if (f(16) == 16) r |= 16;
    return r;
}
"#;
    run_zig_both(src, 31);
}

/// A convention Zig rejects is an error, not the default one: an
/// alignment not a power of two, a value not known at comptime, a
/// convention of another architecture, one no backend lowers, one
/// `CallingConvention` lacks, and an initializer of two.
#[test]
fn a_calling_convention_the_target_lacks_is_an_error() {
    let (other, archs) = if cfg!(target_arch = "x86_64") {
        ("aarch64_aapcs", "`aarch64`, `aarch64_be`")
    } else {
        ("x86_64_sysv", "`x86_64`")
    };
    let cases = [
        (
            String::from(".withStackAlign(.c, 3)"),
            String::from("calling convention incoming stack alignment '3' is not a power of two"),
        ),
        (
            String::from("rt"),
            String::from("unable to resolve comptime value"),
        ),
        (
            format!(".{{ .{other} = .{{}} }}"),
            format!("calling convention `{other}` only available on architectures {archs}"),
        ),
        (
            String::from(".async"),
            String::from("calling convention `async` not supported by compiler backend `other`"),
        ),
        (
            String::from(".{ .nosuch = .{} }"),
            String::from("no field named `nosuch` in union `std.builtin.CallingConvention`"),
        ),
        (
            String::from(".{ .auto = {}, .naked = {} }"),
            String::from("union initialization expects exactly one field"),
        ),
    ];
    for (cc, msg) in cases {
        let src = format!(
            "const CC = @import(\"std\").builtin.CallingConvention;\nvar rt: CC = .c;\nfn h() callconv({cc}) void {{}}\npub fn main() void {{\n    h();\n}}\n"
        );
        let errs = compile_errors(&src);
        assert!(
            errs.iter().any(|e| e.message == msg),
            "{}",
            format_errors(&src, &errs)
        );
    }
}

/// A switch on a packed struct compares the bits of its backing integer:
/// each prong's value as the operand's, the bits past the struct's size
/// not compared, and a struct wider than 64 bits by its limbs.
#[test]
fn a_switch_on_a_packed_struct_compares_its_backing_integer() {
    run_zig_both(
        r#"
const P = packed struct(u3) { r: bool = false, w: bool = false, x: bool = false };
const W = packed struct(u72) { lo: u64 = 0, hi: u8 = 0 };
noinline fn f(p: P) u8 {
    return switch (p) { .{} => 1, .{ .r = true } => 2, .{ .w = true } => 3, else => 4 };
}
noinline fn g(w: W) u8 {
    return switch (w) { .{ .hi = 1 } => 1, .{ .lo = 1 } => 2, else => 3 };
}
noinline fn h(p: *const P) u8 {
    return f(p.*);
}
pub fn main() u8 {
    const want = [8]u8{ 1, 2, 3, 4, 4, 4, 4, 4 };
    var i: u3 = 0;
    while (true) : (i += 1) {
        if (f(@bitCast(i)) != want[i]) return 10 + @as(u8, i);
        if (i == 7) break;
    }
    if (g(.{ .hi = 1 }) != 1 or g(.{ .lo = 1 }) != 2 or g(.{ .lo = 1, .hi = 1 }) != 3) return 20;
    var byte: u8 = 0xf9;
    _ = &byte;
    if (h(@ptrCast(&byte)) != 2) return 21;
    return 0;
}
"#,
        0,
    );
}

/// `CallingConvention.winapi` is the Windows convention of the target's
/// architecture, a declaration of the type as Zig's `std.lang` has it.
#[test]
fn the_winapi_calling_convention_is_the_architectures_windows_one() {
    for (target, tag) in [
        (Target::WindowsX64, "x86_64_win"),
        (Target::LinuxX64, "x86_64_win"),
        (Target::WindowsAarch64, "aarch64_aapcs_win"),
    ] {
        let src = format!(
            r#"
const CC = @import("std").builtin.CallingConvention;
fn h(x: u8) callconv(.winapi) u8 {{
    return x + 1;
}}
comptime {{
    if (!CC.eql(CC.winapi, .{{ .{tag} = .{{}} }})) @compileError("winapi");
}}
pub fn main() u8 {{
    return h(41);
}}
"#
        );
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let prog = compile_source_with_options(&src, &opts)
            .unwrap_or_else(|errs| panic!("{target:?}: {}", format_errors(&src, &errs)));
        assert_eq!(vm(prog).run().expect("VM failed"), 42, "{target:?}");
    }
}

/// `c_char` is signed where `char` of the target's C is: a byte of 0xff widens
/// to -1 there, and to 255 on ARM64 Linux.
#[test]
fn c_char_is_as_signed_as_char_of_the_target() {
    for target in Target::ALL {
        let signed = target.plain_char_signed();
        let src = format!(
            r#"
comptime {{
    if ((@typeInfo(c_char).int.signedness == .signed) != {signed}) @compileError("signedness");
}}
var byte: u8 = 0xff;
pub fn main() u8 {{
    const p: *const c_char = @ptrCast(&byte);
    const wide: c_int = p.*;
    return if (wide == {}) 42 else 1;
}}
"#,
            if signed { -1 } else { 255 }
        );
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(&src, &opts)
            .unwrap_or_else(|errs| panic!("{target:?}: {}", format_errors(&src, &errs)));
        if !target.is_wasm() {
            assert_eq!(Vm::new(prog).run().expect("VM failed"), 42, "{target:?}");
        }
    }
}

/// A primitive type has the name that it is written with, in types that are made
/// of it as well.
#[test]
fn a_primitive_type_has_its_name() {
    run_zig_both(
        r#"
const eql = @import("std").mem.eql;
pub fn main() u8 {
    inline for (.{
        "c_char",    "c_short",    "c_ushort",    "c_int",        "c_uint", "c_long", "c_ulong",
        "c_longlong", "c_ulonglong", "c_longdouble", "usize", "isize", "f16", "f80", "f128", "bool",
        "void", "noreturn", "anyopaque", "anyerror", "type", "comptime_int", "comptime_float",
    }, .{
        c_char,     c_short,     c_ushort,     c_int, c_uint, c_long, c_ulong,
        c_longlong, c_ulonglong, c_longdouble, usize, isize,  f16,    f80, f128, bool,
        void, noreturn, anyopaque, anyerror, type, comptime_int, comptime_float,
    }) |name, T| {
        if (!eql(u8, @typeName(T), name)) return 1;
        if (T == noreturn) continue;
        if (!eql(u8, @typeName(*const T), "*const " ++ name)) return 2;
    }
    return 42;
}
"#,
        42,
    );
}

/// Equal comptime values of one type give one type and one instance of a
/// function, in whatever way each was made.
#[test]
fn equal_comptime_values_are_one_argument() {
    let src = r#"
const std = @import("std");
const E = enum(u8) { a = 97, b };
const P = packed struct { a: u3, b: u5 };
const R = packed union { x: u8, y: P };
const S = struct { n: u8 = 1, b: [2]u8 = "ab".*, o: ?*const u8 = null };
const U = union(enum) { x: u8, y: [2]u8 };
const ab: [2]u8 = "ab".*;
const list = [2]u8{ 97, 98 };
fn Of(comptime x: anytype) type {
    return struct {
        const held = x;
    };
}
fn Text(comptime s: []const u8) type {
    return struct {
        const held = s;
    };
}
fn at(comptime x: anytype) *const @TypeOf(x) {
    return &x;
}
fn stored(comptime T: type) [2]T {
    var t: [2]T = undefined;
    for (&t, 97..) |*e, i| e.* = i;
    return t;
}
fn storedUnion() U {
    var u: U = .{ .y = undefined };
    u.y[0] = 97;
    u.y[1] = 98;
    return u;
}
fn storedSlice() []const u16 {
    const done = stored(u16);
    return &done;
}
fn count(comptime x: anytype) u8 {
    const H = struct {
        const held = x;
        var n: u8 = 0;
    };
    H.n += 1;
    return H.n;
}
const same = .{
    .{ ab, list },
    .{ ab, stored(u8) },
    .{ ab, @as([2]u8, @bitCast(@as(@Vector(2, u8), .{ 97, 98 }))) },
    .{ ab, @as([2]u8, "xab"[1..].*) },
    .{ @as([2]u16, .{ 97, 98 }), stored(u16) },
    .{ @as([2:0]u8, "ab".*), [2:0]u8{ 97, 98 } },
    .{ [2][2]u8{ ab, ab }, [2][2]u8{ list, .{ 'a', 'b' } } },
    .{ @as(?[2]u8, ab), @as(?[2]u8, list) },
    .{ @as(anyerror![2]u8, ab), @as(anyerror![2]u8, list) },
    .{ S{}, S{ .b = list } },
    .{ U{ .y = ab }, storedUnion() },
    .{ "ab", &[2:0]u8{ 97, 98 } },
    .{ &@as(u32, 5), at(@as(u32, 5)) },
    .{ &S{}, at(S{ .b = list }) },
    .{ @as([]const u16, &.{ 97, 98 }), storedSlice() },
    .{ R{ .x = 17 }, R{ .y = .{ .a = 1, .b = 2 } } },
    .{ @as(P, @bitCast(@as(u8, 17))), P{ .a = 1, .b = 2 } },
    .{ @as([*c]const u8, null), @as([*c]const u8, @ptrFromInt(0)) },
    .{ @as(?*const u8, null), @as(?*const u8, @ptrFromInt(0)) },
    .{ @as([2]u8, undefined), [2]u8{ undefined, undefined } },
    .{ @as([0]u32, .{}), @as([0]u32, undefined) },
    .{ @as([2]E, .{ .a, .b }), @as([2]E, @bitCast(ab)) },
    .{ .{ .n = ab }.n, .{ .n = list }.n },
};
const apart = .{
    .{ ab, "ba".* },
    .{ &ab, &list },
    .{ @as([2]u16, .{ 97, 98 }), ab },
    .{ @as(?u8, null), @as(?u8, 0) },
    .{ @as(??u8, null), @as(??u8, @as(?u8, null)) },
    .{ @as([2]u8, .{ 1, undefined }), @as([2]u8, .{ 1, 0 }) },
    .{ U{ .x = 1 }, U{ .y = .{ 1, 0 } } },
    .{ "ab", &[3]u8{ 97, 98, 0 } },
};
pub fn main() u8 {
    inline for (same, 1..) |pair, i| {
        if (Of(pair[0]) != Of(pair[1])) return i;
        _ = count(pair[0]);
        if (count(pair[1]) < 2) return i + 100;
    }
    inline for (apart, 1..) |pair, i| if (Of(pair[0]) == Of(pair[1])) return i + 200;
    if (Text("ab") != Text(std.fmt.comptimePrint("{c}{c}", .{ 97, 98 }))) return 50;
    if (Text("ab") != Text(&[2:0]u8{ 97, 98 })) return 51;
    // The array behind the slice has no sentinel.
    if (Text("ab") == Text(&.{ 97, 98 })) return 52;
    if (Text(&.{ 97, 98 }) != Text(at(ab))) return 53;
    // The type of a literal has the values of its fields.
    if (Of(.{ 1, @as(S, undefined) }) != Of(.{ 1, S{ .n = undefined, .b = undefined, .o = undefined } })) return 54;
    if (Of(.{ 1, at(@as(u32, 5)) }) != Of(.{ 1, &@as(u32, 5) })) return 55;
    return 0;
}
"#;
    run_zig_both(src, 0);
}

/// An error union has the alignment of its payload also when that has no size.
#[test]
fn an_error_union_is_aligned_for_an_empty_payload() {
    run_zig_both(
        r#"
const Empty = struct { f: [0]u64 };
fn get(fail: bool) error{Gone}!Empty {
    return if (fail) error.Gone else .{ .f = .{} };
}
pub fn main() u8 {
    const T = error{Gone}!Empty;
    if (@sizeOf(T) != 8 or @alignOf(T) != 8 or @alignOf(?T) != 8) return 1;
    if (@sizeOf(error{Gone}!void) != 2 or @alignOf(error{Gone}!u0) != 2) return 2;
    var row = [_]T{ get(false), get(true), get(false) };
    _ = &row;
    if (@intFromPtr(&row[1]) - @intFromPtr(&row[0]) != 8) return 3;
    var good: u8 = 0;
    for (&row) |*r| {
        if (r.*) |*e| {
            if (@intFromPtr(e) % 8 == 0) good += 1;
        } else |err| if (err == error.Gone) {
            good += 40;
        }
    }
    return good;
}
"#,
        42,
    );
}

/// `callconv(.c)` on UEFI is the convention of `export` and `extern`
/// functions, which takes the registers that it takes on Windows.
#[test]
#[cfg(all(
    feature = "linker",
    feature = "optimizer",
    feature = "target-aarch64",
    feature = "target-x86_64"
))]
fn the_c_calling_convention_of_uefi_takes_the_registers_of_windows() {
    const CALLS: &str = r#"
export fn plain(a: usize, b: usize) usize {
    return a - b;
}
export fn marked(a: usize, b: usize) callconv(.c) usize {
    return a - b;
}
export fn through(p: *const fn (usize, usize) callconv(.c) usize, a: usize) usize {
    return p(a, 7) + 1;
}
comptime {
    if (@TypeOf(plain) != @TypeOf(marked)) @compileError("two conventions");
}
"#;
    // The list of variable arguments has another type on ARM64 than on Windows.
    const RUN: &str = r#"
fn sum(n: c_int, ...) callconv(.c) c_int {
    var ap = @cVaStart();
    defer @cVaEnd(&ap);
    var s: c_int = 0;
    var i: c_int = 0;
    while (i < n) : (i += 1) s += @cVaArg(&ap, c_int);
    return s;
}
pub fn main() u8 {
    const s = sum(3, @as(c_int, 1), @as(c_int, 2), @as(c_int, 3));
    return @intCast(through(&marked, 40) + through(&plain, 9) + @as(usize, @intCast(s)));
}
"#;
    let compile = |src: &str, target: Target| {
        // Without the safety checks, whose messages each system writes in its own way.
        let opts = CompileOptions {
            build_mode: BuildMode::ReleaseFast,
            ..CompileOptions::default().with_target(target)
        };
        compile_source_with_options(src, &opts)
            .unwrap_or_else(|errs| panic!("{target:?}: {}", format_errors(src, &errs)))
    };
    let code = |target: Target| {
        let prog = compile(&format!("{CALLS}pub fn main() void {{}}\n"), target);
        let nopts = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            optimize: true,
            ..crate::NativeOptions::default()
        };
        let bytes = crate::emit_native_with_options(&prog, target, nopts).expect("emit");
        crate::parse_native_object(&bytes).expect("object").text
    };
    for (uefi, windows, tag) in [
        (Target::UefiX64, Target::WindowsX64, "x86_64_win"),
        (Target::UefiAarch64, Target::WindowsAarch64, "aarch64_aapcs"),
    ] {
        assert_eq!(code(uefi), code(windows), "{uefi:?}");
        let tag = format!(
            "const CC = @import(\"std\").builtin.CallingConvention;\n\
             comptime {{ if (!CC.eql(CC.c, .{{ .{tag} = .{{}} }})) @compileError(\"tag\"); }}\n"
        );
        let prog = compile(&format!("{CALLS}{RUN}{tag}"), uefi);
        assert_eq!(Vm::new(prog).run().expect("VM failed"), 43, "{uefi:?}");
    }
}

/// An initializer names fields of its type, at comptime and at runtime:
/// an unknown name, a union initializer of other than one field, and a
/// positional one of a union are errors, as Zig's `zirStructInit` reports
/// them, and a name given twice is one, as AstGen reports it.
#[test]
fn an_initializer_names_fields_of_its_type() {
    let cases = [
        (
            "S",
            ".{ .a = 1, .nosuch = 2 }",
            "no field named `nosuch` in struct `root.S`",
            "struct declared here",
        ),
        (
            "U",
            ".{ .nosuch = 1 }",
            "no field named `nosuch` in union `root.U`",
            "union declared here",
        ),
        (
            "U",
            ".{ .a = 1, .b = {} }",
            "union initialization expects exactly one field",
            "",
        ),
        (
            "U",
            ".{}",
            "union initializer must initialize one field",
            "",
        ),
        (
            "U",
            ".{ 1 }",
            "type `root.U` does not support array initialization syntax",
            "",
        ),
        (
            "S",
            ".{ .a = 1, .a = 2 }",
            "duplicate struct field name",
            "duplicate name here",
        ),
    ];
    for (ty, init, msg, note) in cases {
        let decl = alloc::format!("const v: {ty} = {init};\n    _ = v;");
        for body in [
            alloc::format!("comptime {{\n    {decl}\n}}\n"),
            alloc::format!("export fn f() void {{\n    {decl}\n}}\n"),
        ] {
            let src = alloc::format!(
                "const S = struct {{ a: u32 }};\nconst U = union(enum) {{ a: u32, b: void }};\n{body}"
            );
            let errs = compile_errors(&src);
            let found = errs.iter().any(|e| {
                e.message == msg && (note.is_empty() || e.notes.iter().any(|n| n.message == note))
            });
            assert!(found, "{}", format_errors(&src, &errs));
        }
    }
}

/// On x86-64 the convention that is not the target's C one is the other
/// x86-64 ABI: a call, a call through a pointer, and a call from assembly
/// with that convention's registers reach the function's parameters.
#[cfg(target_arch = "x86_64")]
#[test]
#[cfg(feature = "std")]
fn the_other_x86_64_calling_convention_takes_its_own_registers() {
    let src = r#"
const builtin = @import("builtin");
const CC = @import("std").builtin.CallingConvention;
const win = builtin.os.tag == .windows;
const Other: CC = if (win) .{ .x86_64_sysv = .{} } else .{ .x86_64_win = .{} };
const S = extern struct { a: u64, b: u64, c: u64 };
fn f(a: u32, b: u32, s: S, d: u8, e: u32) callconv(Other) u32 {
    return a + b + @as(u32, @intCast(s.a + s.b + s.c)) + d + e;
}
fn g(a: u32, b: u32) callconv(Other) u32 {
    return a - b;
}
pub fn main() u8 {
    var x: u32 = 1;
    _ = &x;
    const s: S = .{ .a = 1, .b = 2, .c = 3 };
    const p: *const fn (u32, u32, S, u8, u32) callconv(Other) u32 = &f;
    const r1 = f(x, 2, s, 4, 5);
    const r2 = p(x, 2, s, 4, 5);
    const r3 = if (win) asm volatile ("movl $50, %%edi\n\tmovl $8, %%esi\n\tcall %[g:P]"
        : [ret] "={eax}" (-> u32),
        : [g] "X" (&g),
        : .{ .rcx = true, .rdx = true, .rsi = true, .rdi = true, .r8 = true, .r9 = true,
             .r10 = true, .r11 = true, .xmm0 = true, .xmm1 = true, .xmm2 = true,
             .xmm3 = true, .xmm4 = true, .xmm5 = true, .xmm6 = true, .xmm7 = true,
             .xmm8 = true, .xmm9 = true, .xmm10 = true, .xmm11 = true, .xmm12 = true,
             .xmm13 = true, .xmm14 = true, .xmm15 = true, .memory = true }) else asm volatile ("movl $50, %%ecx\n\tmovl $8, %%edx\n\tsubq $32, %%rsp\n\tcall %[g:P]\n\taddq $32, %%rsp"
        : [ret] "={eax}" (-> u32),
        : [g] "X" (&g),
        : .{ .rcx = true, .rdx = true, .r8 = true, .r9 = true, .r10 = true, .r11 = true,
             .xmm0 = true, .xmm1 = true, .xmm2 = true, .xmm3 = true, .xmm4 = true,
             .xmm5 = true, .memory = true });
    return @intCast(r1 + r2 + r3);
}
"#;
    assert_eq!(run_zig_jit(src), 78);
    assert_eq!(run_zig_opt(src), 78);
}

/// A type's comptime operands are resolved as Zig resolves them: a value
/// not known at comptime is an error noted with the operand's reason, any
/// other value coerces to the operand's type, and an alignment is a
/// nonzero power of two.
#[test]
fn a_types_comptime_operands_are_known_and_coerce() {
    let unknown = "unable to resolve comptime value";
    let cases = [
        (
            "const c: [z]u8 = undefined;",
            unknown,
            "types must be comptime-known",
        ),
        (
            "const c: [z:0]u8 = undefined;",
            unknown,
            "array length must be comptime-known",
        ),
        (
            "var c: u32 align(z) = 0;",
            unknown,
            "alignment must be comptime-known",
        ),
        (
            "const c: *align(z) u32 = undefined;",
            unknown,
            "alignment must be comptime-known",
        ),
        (
            "const c: [true]u8 = undefined;",
            "expected type `usize`, found `bool`",
            "",
        ),
        (
            "const c: [-1]u8 = undefined;",
            "type `usize` cannot represent integer value `-1`",
            "",
        ),
        (
            "const c: [2.5]u8 = undefined;",
            "fractional component prevents float value `2.5` from coercion to type `usize`",
            "",
        ),
        (
            "var c: u32 align(3) = 0;",
            "alignment value '3' is not a power of two",
            "",
        ),
        (
            "const c: *align(0) u32 = undefined;",
            "alignment must be >= 1",
            "",
        ),
        (
            "const c: *align(1:z:4) u32 = undefined;",
            unknown,
            "types must be comptime-known",
        ),
    ];
    for (decl, msg, note) in cases {
        let src = format!(
            "pub fn main() void {{\n    var rt: u32 = 7;\n    _ = &rt;\n    const z: u32 = rt;\n    {decl}\n    _ = &c;\n}}\n"
        );
        let errs = compile_errors(&src);
        let hit = |e: &&ZigError| {
            e.message == msg && (note.is_empty() || e.notes.iter().any(|n| n.message == note))
        };
        assert!(
            errs.iter().any(|e| hit(&e)),
            "{}",
            format_errors(&src, &errs)
        );
    }
}

/// At comptime a `switch` on a runtime-known operand is an error, as an `if`
/// on a runtime-known condition is: it takes no prong.
#[test]
fn a_comptime_switch_on_a_runtime_operand_is_an_error() {
    let src = r#"
const E = enum { a, b, c };
pub fn main() u8 {
    var e: E = .a;
    _ = &e;
    const r = comptime switch (e) {
        .a => 1,
        else => 2,
    };
    return r;
}
"#;
    let errs = compile_errors(src);
    let msg = "unable to resolve comptime value";
    assert!(
        errs.iter().any(|e| e.message == msg),
        "{}",
        format_errors(src, &errs)
    );
}

#[test]
fn folded_builtins_keep_the_effects_of_inline_arguments() {
    run_zig_both(
        r#"
var hits: u8 = 0;
inline fn num(comptime value: u8) u8 {
    hits += 1;
    return value;
}
inline fn flag() bool {
    hits += 1;
    return true;
}
inline fn vector() @Vector(2, u8) {
    hits += 1;
    return comptime @as(@Vector(2, u8), .{ 3, 7 });
}
inline fn real(comptime value: f32) f32 {
    hits += 1;
    return value;
}
inline fn amount() comptime_int {
    hits += 1;
    return 2;
}
pub fn main() u8 {
    if (@popCount(num(3)) != 2) @compileError("popcount");
    if (@intFromBool(flag()) != 1) @compileError("bool");
    if (@reduce(.Add, vector()) != 10) @compileError("reduce");
    if (@divExact(num(30), num(5)) != 6) @compileError("divide");
    if (@shlExact(num(3), amount()) != 12) @compileError("shift");
    if (@mulAdd(f32, real(3), real(2), real(1)) != 7) @compileError("muladd");
    if (@shlExact(3, amount()) != 12) @compileError("shift count");
    if (@as(u16, @intCast(num(3))) != 3) @compileError("cast");
    return 30 + hits;
}
"#,
        42,
    );
}

#[test]
fn folded_builtins_keep_effects_when_recovering_an_integer_address() {
    run_zig_both(
        r#"
var hits: u8 = 0;
inline fn address() usize {
    hits += 1;
    return 4096;
}
pub fn main() u8 {
    if (@intFromPtr(@as(*u8, @ptrFromInt(address()))) != 4096) @compileError("address");
    if (@intFromPtr(@as(?*u8, null)) != 0) @compileError("optional");
    return 41 + hits;
}
"#,
        42,
    );
}

#[test]
fn folded_builtins_keep_a_call_returning_a_singleton_error_set() {
    run_zig_both(
        r#"
var hits: u8 = 0;
fn next() error{Oops} {
    hits += 1;
    return error.Oops;
}
pub fn main() u8 {
    _ = @intFromError(next());
    return 41 + hits;
}
"#,
        42,
    );
}

#[test]
fn folded_builtins_report_invalid_operations_before_execution() {
    let src = r#"
var hits: u8 = 0;
inline fn one() u8 {
    hits += 1;
    return 1;
}
pub fn main() u8 {
    return @divExact(one(), @as(u8, 2));
}
"#;
    let errs = compile_errors(src);
    assert!(
        errs.iter()
            .any(|e| e.message == "exact division produced remainder"),
        "{}",
        format_errors(src, &errs)
    );
    for src in [
        "pub fn main() void { _ = @intFromError(1); }",
        "comptime { _ = @intFromError(1); }",
    ] {
        let errs = compile_errors(src);
        assert!(
            errs.iter().any(|e| e.message.contains("anyerror")),
            "{}",
            format_errors(src, &errs)
        );
    }
}

#[test]
fn an_inline_call_as_a_known_binary_operand_keeps_its_effects() {
    run_zig_both(
        r#"
const E = enum(u128) { hi = 1 << 127, _ };
var hits: u8 = 0;
inline fn bits() comptime_int {
    hits += 1;
    return 127;
}
pub fn main() u8 {
    var tag: E = @enumFromInt((1 << bits()) + 5);
    _ = &tag;
    if (@intFromEnum(tag) != (1 << 127) + 5) return 0;
    return 41 + hits;
}
"#,
        42,
    );
}

#[test]
fn an_inline_call_with_a_known_payload_takes_only_its_live_branch() {
    run_zig_both(
        r#"
inline fn tick(p: *u8) bool {
    p.* += 1;
    return true;
}
inline fn maybe(p: *u8) ?u8 {
    p.* += 1;
    return 9;
}
inline fn success(p: *u8) error{E}!u8 {
    p.* += 1;
    return 10;
}
pub fn main() u8 {
    var x: u8 = 0;
    const a = if (tick(&x)) @as(u8, 20) else @compileError("dead");
    const b = maybe(&x) orelse @compileError("dead");
    const c = success(&x) catch @compileError("dead");
    return a + b + c + x;
}
"#,
        42,
    );
}

#[test]
fn checked_conditions_fold_discriminants_and_keep_inline_effects() {
    run_zig_both(
        r#"
const E = enum { a, b };
inline fn success(p: *u8) error{E}!u8 {
    p.* += 1;
    return 39;
}
inline fn failure(p: *u8) error{E}!u8 {
    p.* += 1;
    return error.E;
}
fn run() error{E}!u8 {
    if (E.a != E.a or E.a == .b) @compileError("enum");
    if (@as(?u8, null) != null or @as(?u8, 3) == null) @compileError("optional");
    if (@as(?u8, 3).? != 3 or @as(?u8, 3) != 3) @compileError("payload");
    if (@as(error{E}!u8, error.E) != error.E) @compileError("error");
    if (@as(error{E}!u8, 3) == error.E) @compileError("success");
    var x: u8 = 0;
    const a = try success(&x);
    const b = failure(&x) catch |e| if (e == error.E) @as(u8, 1) else @compileError("bad error");
    return a + b + x;
}
pub fn main() u8 { return run() catch 0; }
"#,
        42,
    );
}

#[test]
fn an_inline_call_preserves_early_return_from_a_pointer_cast() {
    run_zig_both(
        r#"
fn sentinel(comptime T: type) u8 {
    const p = @typeInfo(T).pointer;
    if (p.sentinel()) |v| return @intCast(comptime v);
    return 35;
}
pub fn main() u8 {
    return sentinel([]const u8) + sentinel([:7]const i16);
}
"#,
        42,
    );
}

/// An inline call's result is comptime-known when its body returns a value
/// known at comptime, whatever its arguments: a length and a condition take
/// it, while a result that reads an argument or a run-time variable, or
/// switches on an argument, stays run-time, and a call whose body has an
/// effect keeps it.
#[test]
fn an_inline_calls_result_is_known_when_its_body_returns_a_known_value() {
    let src = r#"
var hits: u32 = 0;
inline fn first(v: u32) u32 {
    _ = v;
    return 3;
}
inline fn next(v: u32) u32 {
    return v + 1;
}
inline fn count(v: u32) u32 {
    _ = v;
    return hits;
}
inline fn flag(v: u32) bool {
    _ = v;
    return true;
}
fn record(v: u32) void {
    hits += v;
}
inline fn noted(v: u32) u32 {
    record(v);
    return 2;
}
pub fn main() u8 {
    var rt: u32 = 7;
    _ = &rt;
    const a = first(rt);
    const arr: [a]u8 = undefined;
    const f = flag(rt);
    const arr2: [if (f) 2 else 0]u8 = undefined;
    const n = noted(rt);
    return @intCast(arr.len + arr2.len + next(rt) + count(rt) + n);
}
"#;
    run_zig_both(src, 22);
    // A switch on the run-time argument leaves the result run-time.
    let src = r#"
const E = enum { a, b, c };
inline fn isA(e: E) bool {
    return switch (e) {
        .a => true,
        else => false,
    };
}
inline fn pos(x: i32) bool {
    return if (x > 0) true else false;
}
pub fn main() u8 {
    var e: E = .a;
    var x: i32 = 5;
    _ = .{ &e, &x };
    return @as(u8, @intFromBool(isA(e))) * 10 + @intFromBool(pos(x));
}
"#;
    run_zig_both(src, 11);
}

/// An inline call's body is analyzed in the caller, as Zig's Sema does: a
/// run-time effect before a known `return` leaves the result known, a
/// `return` runs the body's `defer`s and `errdefer`s there, an inferred
/// error set takes the body's errors, and two `return`s reached at run
/// time make the result run-time. A run-time recursion is an error.
#[test]
fn an_inline_calls_body_is_analyzed_in_the_caller() {
    let src = r#"
var log: [8]u8 = undefined;
var n: usize = 0;
fn note(c: u8) void {
    log[n] = c;
    n += 1;
}
inline fn bump(p: *u32) u32 {
    defer note('d');
    p.* += 1;
    return 3;
}
inline fn mayFail(x: u32) !u32 {
    errdefer note('e');
    if (x > 5) return error.Big;
    return x;
}
inline fn twoWays(c: bool) u32 {
    if (c) return 10;
    return 20;
}
fn caller(rt: u32) !u32 {
    defer note('c');
    const v = try mayFail(rt);
    return v;
}
pub fn main() u8 {
    var rt: u32 = 7;
    const y = bump(&rt);
    comptime {
        if (y != 3) unreachable;
    }
    const len = bump(&rt);
    const arr: [len]u8 = .{ 1, 2, 3 };
    const e = caller(rt) catch 50;
    var c = rt > 8;
    _ = &c;
    const w = twoWays(c);
    note('x');
    if (!@import("std").mem.eql(u8, log[0..n], "ddecx")) return 1;
    return @intCast(rt + y + arr.len + e + w);
}
"#;
    run_zig_both(src, 75);
    let runtime = "inline fn twoWays(c: bool) u32 {\n    if (c) return 10;\n    return 20;\n}\npub fn main() u8 {\n    var c = true;\n    _ = &c;\n    const w = twoWays(c);\n    comptime {\n        if (w != 10) unreachable;\n    }\n    return 0;\n}\n";
    let recursive = "inline fn down(n: u32) u32 {\n    if (n == 0) return 0;\n    return down(n - 1) + 1;\n}\npub fn main() u8 {\n    var k: u32 = 3;\n    _ = &k;\n    return @intCast(down(k));\n}\n";
    for (src, msg) in [
        (runtime, "unable to resolve comptime value"),
        (recursive, "inline call is recursive"),
    ] {
        let errs = compile_errors(src);
        assert_eq!(errs[0].message, msg, "{}", format_errors(src, &errs));
    }
}

/// An inline call runs in the caller's frame at every optimization level, so
/// `@returnAddress()` in the inline body is the caller's.
#[test]
fn return_address_in_an_inline_body_is_the_callers() {
    let src = r#"
inline fn ret() usize {
    return @returnAddress();
}
noinline fn f() u8 {
    return @intFromBool(ret() != @returnAddress());
}
pub fn main() u8 {
    return f();
}
"#;
    run_zig_both(src, 0);
}

/// An error in a parameter's type is reported once, by the function's type,
/// and the instance takes no stand-in type that would draw further errors.
#[test]
fn a_parameter_types_error_is_reported_once() {
    for head in ["export fn", "fn"] {
        let src = format!(
            "{head} call(p: *const [@as(u8, 300)]u8) u32 {{\n    return p[0];\n}}\n\
             pub fn main() void {{\n    const a: [44]u8 = @splat(1);\n    _ = call(&a);\n}}\n"
        );
        let errs = compile_errors(&src);
        let msg = "type `u8` cannot represent integer value `300`";
        assert!(
            errs.len() == 1 && errs[0].message == msg,
            "{}",
            format_errors(&src, &errs)
        );
    }
}

/// A read of a field a struct or union lacks is reported at the field's name,
/// at comptime as at run time and through `@field`, with a note at the
/// type's declaration.
#[test]
fn a_missing_field_is_reported_at_its_name() {
    let cases = [
        (
            "const S = struct { a: u32 };\nconst t = blk: {\n    const s: S = .{ .a = 1 };\n    break :blk s.b;\n};\npub fn main() void {\n    _ = t;\n}\n",
            "s.b",
            "b",
            "struct",
        ),
        (
            "const S = struct { a: u32 };\npub fn main() void {\n    var s: S = .{ .a = 1 };\n    _ = &s;\n    _ = s.b;\n}\n",
            "s.b",
            "b",
            "struct",
        ),
        (
            "const U = union { a: u32, c: f32 };\nconst t = blk: {\n    const u: U = .{ .a = 1 };\n    break :blk u.b;\n};\npub fn main() void {\n    _ = t;\n}\n",
            "u.b",
            "b",
            "union",
        ),
        (
            "const S = struct { a: u32 };\nconst t = blk: {\n    const s: S = .{ .a = 1 };\n    break :blk @field(s, \"z\");\n};\npub fn main() void {\n    _ = t;\n}\n",
            "\"z\"",
            "z",
            "struct",
        ),
    ];
    for (src, access, name, kind) in cases {
        let errs = compile_errors(src);
        let at = src.find(access).unwrap() + access.len()
            - name.len()
            - (access == "\"z\"") as usize * 2;
        let decl = src.find(&format!("{kind} {{")).unwrap();
        let ok = errs.len() == 1
            && errs[0]
                .message
                .starts_with(&format!("no field named `{name}` in {kind} `"))
            && errs[0].span.start as usize == at
            && errs[0].notes.iter().any(|n| {
                n.message == format!("{kind} declared here") && n.span.start as usize == decl
            });
        assert!(ok, "{}", format_errors(src, &errs));
    }
}

/// A comptime-known float coerces to an integer type when integral, into a
/// run-time variable and into a struct's or a union's field as into a
/// constant.
#[test]
fn an_integral_float_coerces_to_an_integer_at_run_time() {
    let src = r#"
const U = union(enum) { a: f32, b: u32 };
const S = struct { b: u32 };
fn tag(comptime T: type, v: T) u32 {
    return switch (@typeInfo(T)) {
        .@"union" => switch (v) {
            .a => 100,
            .b => |x| x,
        },
        else => v.b,
    };
}
pub fn main() u8 {
    var x: u32 = 4.0;
    _ = &x;
    var z: i16 = -6.0;
    _ = &z;
    const f: f32 = 1.0;
    var w: u8 = f;
    _ = &w;
    const u = tag(U, .{ .b = 2.0 });
    const s = tag(S, .{ .b = 3.0 });
    return @intCast(u * 100 + s * 10 + x + @as(u32, @intCast(z + 6)) + w - 1);
}
"#;
    run_zig_both(src, 234);
}

/// A pointer to a tuple coerces to a slice through its value: the tuple is
/// loaded, coerced to an array and referenced, a constant one when every
/// field is `comptime`, as Zig's `coerceTupleToSlicePtrs`.
#[test]
fn a_pointer_to_a_tuple_coerces_to_a_slice_of_its_elements() {
    let src = r#"
fn sum(s: []const u8) u32 {
    var n: u32 = 0;
    for (s) |c| n += c;
    return n;
}
fn pass(e: anytype) u32 {
    return sum(e);
}
fn keep(e: anytype) []const u8 {
    return e;
}
pub fn main() u8 {
    var rt: u8 = 20;
    _ = &rt;
    const a = pass(&.{ 1, 2, 3, 10 });
    const b = pass(&.{ 1, rt, 3 });
    const k = keep(&.{ 5, 6 });
    return @intCast(a + b + sum(k));
}
"#;
    run_zig_both(src, 51);
    let src = "fn m(e: anytype) []u8 {\n    return e;\n}\npub fn main() void {\n    _ = m(&.{ 1, 2 });\n}\n";
    let errs = compile_errors(src);
    let ok = errs.len() == 1
        && errs[0].message == "cannot cast pointer to tuple to `[]u8`"
        && errs[0]
            .notes
            .iter()
            .any(|n| n.message == "pointers to tuples can only coerce to constant pointers");
    assert!(ok, "{}", format_errors(src, &errs));
}

/// `@fieldParentPtr` at comptime takes a field pointer to its parent, the
/// result type passing through the casts around it, as a writer's `drain`
/// recovers its implementation.
#[test]
fn a_field_parent_pointer_is_evaluated_at_comptime() {
    let src = r#"
const Writer = struct {
    end: usize = 0,
    drain: *const fn (*Writer, usize) void,
};
const Counting = struct {
    count: usize = 0,
    writer: Writer = .{ .drain = drain },
    fn drain(w: *Writer, n: usize) void {
        const c: *Counting = @alignCast(@fieldParentPtr("writer", w));
        c.count += n;
    }
};
fn count(comptime parts: []const usize) usize {
    var c: Counting = .{};
    for (parts) |n| c.writer.drain(&c.writer, n);
    return c.count;
}
pub fn main() u8 {
    const n = comptime count(&.{ 3, 4, 5 });
    return n;
}
"#;
    run_zig_both(src, 12);
    let src = "const P = struct { a: u32, b: u32 };\nconst v = blk: {\n    var p: P = .{ .a = 1, .b = 2 };\n    const q: *P = @fieldParentPtr(\"b\", &p.a);\n    break :blk q.a;\n};\npub fn main() void {\n    _ = v;\n}\n";
    let errs = compile_errors(src);
    let msg = "field `b` has index `1` but pointer value is index `0` of struct `root.P`";
    assert!(
        errs.iter().any(|e| e.message == msg),
        "{}",
        format_errors(src, &errs)
    );
}

/// A callee that does not return leaves its call unreached, as Zig's
/// analysis of the callee ends the block; a callee that is not a function
/// is reported at the callee.
#[test]
fn a_call_whose_callee_does_not_return_is_unreached() {
    let src = "fn get(x: ?u32) u32 {\n    return x orelse unreachable();\n}\npub fn main() u8 {\n    return @intCast(get(5));\n}\n";
    run_zig_both(src, 5);
    let src = "pub fn main() void {\n    const a: u32 = 1;\n    _ = a();\n}\n";
    let errs = compile_errors(src);
    let ok = errs.len() == 1
        && errs[0].message == "type `u32` not a function"
        && errs[0].span.start as usize == src.find("a()").unwrap();
    assert!(ok, "{}", format_errors(src, &errs));
}

/// A run-time integer coerces to a float whose significand holds its
/// precision, as Zig's `coerceExtra`; a wider one does not.
#[test]
fn an_integer_coerces_to_a_float_that_holds_its_precision() {
    let src = r#"
pub fn main() u8 {
    var a: u8 = 200;
    var b: i25 = -1000;
    var c: u53 = 1 << 52;
    _ = .{ &a, &b, &c };
    const x: f32 = a;
    const y: f32 = b;
    const z: f64 = c;
    const ok = y == -1000.0 and z == 4503599627370496.0;
    return @intFromFloat(x / 2 + @as(f32, if (ok) 1 else 0));
}
"#;
    run_zig_both(src, 101);
    let src = "pub fn main() void {\n    var a: u25 = 1;\n    _ = &a;\n    const x: f32 = a;\n    _ = x;\n}\n";
    let errs = compile_errors(src);
    let ok = errs.len() == 1 && errs[0].message == "expected type `f32`, found `u25`";
    assert!(ok, "{}", format_errors(src, &errs));
}

/// A vector coerces element by element, as Zig's `coerceArrayLike`: a
/// run-time integer converts to a float, a comptime-known float with no
/// fractional part to an integer, and a run-time float to no integer, the
/// report naming the elements' types.
#[test]
fn a_vector_coerces_element_by_element() {
    let src = r#"
pub fn main() u8 {
    var b: @Vector(4, u8) = .{ 1, 2, 3, 40 };
    _ = &b;
    const bf: @Vector(4, f32) = b;
    const c: @Vector(2, f32) = .{ 3.0, 4.0 };
    const ci: @Vector(2, i32) = c;
    return @intCast(@as(i32, @intFromFloat(bf[3] + bf[0])) + ci[0] + ci[1]);
}
"#;
    run_zig_both(src, 48);
    let cases = [
        (
            "var v: @Vector(2, f32) = .{ 1, 2 };\n    _ = &v;\n    const w: @Vector(2, i32) = v;",
            "expected type `i32`, found `f32`",
        ),
        (
            "var v: [2]f32 = .{ 1, 2 };\n    _ = &v;\n    const w: @Vector(2, i32) = v;",
            "expected type `i32`, found `f32`",
        ),
        (
            "const v: @Vector(2, f32) = .{ 1.5, 2 };\n    const w: @Vector(2, i32) = v;",
            "fractional component prevents float value `1.5` from coercion to type `i32`",
        ),
    ];
    for (body, msg) in cases {
        let src = format!("pub fn main() void {{\n    {body}\n    _ = w;\n}}\n");
        let errs = compile_errors(&src);
        let ok = errs.len() == 1 && errs[0].message == msg;
        assert!(ok, "{}", format_errors(&src, &errs));
    }
}

/// `@trunc`, `@floor`, `@ceil` and `@round` with a result type of integer
/// vectors convert each rounded element, as Zig's `zirRoundCast`.
#[test]
fn rounding_to_an_integer_vector_converts_each_element() {
    let src = r#"
pub fn main() u8 {
    var v: @Vector(4, f32) = .{ 1.5, 2.9, 200.2, -3.1 };
    _ = &v;
    var w: @Vector(4, i32) = undefined;
    w = @trunc(v);
    const fl: @Vector(4, i32) = @floor(v);
    const ce: @Vector(4, i64) = @ceil(v);
    const rd: @Vector(4, i16) = @round(v);
    const s = w[0] + w[1] + w[2] + w[3] + fl[3] + rd[1] + @as(i32, @intCast(ce[0]));
    return @intCast(s);
}
"#;
    run_zig_both(src, 201);
}

/// An aggregate initializer is built in the variable it initializes, as
/// Zig's result locations: `undefined`, struct, array and `@splat` values
/// take no temporary, so the frame holds the variables alone.
#[test]
fn an_aggregate_initializer_is_built_in_its_variable() {
    let src = r#"
const S = struct { buf: [80 * 1024]u8, n: u32 };
pub fn main() u8 {
    var s: S = .{ .buf = undefined, .n = 7 };
    s.buf[5] = 3;
    var arr: [64 * 1024]u8 = @splat(2);
    arr[9] = 1;
    var t: [2][32 * 1024]u8 = .{ @splat(1), undefined };
    t[1][0] = 4;
    var u: [16 * 1024]u8 = @splat(5);
    u = undefined;
    u[0] = 0;
    return @intCast(s.buf[5] + s.n + arr[9] + arr[10] + t[0][3] + t[1][0] + u[0]);
}
"#;
    // The VM's 256 KiB stack holds the 224 KiB of variables, not a copy.
    run_zig_both(src, 18);
}

/// A bare primitive name names the primitive, which no declaration
/// shadows, as AstGen's `identifier`; a declaration spelled `@"..."` is
/// named only that way, and an undeclared one is an error.
#[test]
fn a_bare_primitive_name_is_never_a_declaration() {
    let src = r#"
const S = struct {
    data: u8,
    pub const @"null" = S{ .data = 9 };
    pub const @"true" = S{ .data = 4 };
    pub const @"u8" = u16;
    fn get(self: S) ?u8 {
        if (self.data == 9) return null;
        return self.data;
    }
    fn flag() bool {
        return true;
    }
    fn width() u8 {
        return @bitSizeOf(u8) + @bitSizeOf(@"u8");
    }
};
pub fn main() u8 {
    const a = S.@"null".get();
    const b = (S{ .data = 3 }).get();
    const c: u8 = if (S.flag()) 1 else 0;
    return (a orelse 100) + b.? + c + S.@"true".data + S.width();
}
"#;
    run_zig_both(src, 132);
    let src = "pub fn main() void {\n    _ = @\"u8\";\n}\n";
    let errs = compile_errors(src);
    let ok = errs.len() == 1 && errs[0].message == "undeclared identifier `u8`";
    assert!(ok, "{}", format_errors(src, &errs));
}

/// `@sizeOf`, `@bitSizeOf`, `@alignOf` and `@bitCast` resolve the layout of
/// a container they reach through an array, before anything else uses it.
#[test]
fn a_size_query_resolves_a_container_under_an_array() {
    let src = r#"
const Row = packed struct { a: u4, c: u5 };
const Tab = packed struct { a: u4, c: u5 };
const n = @sizeOf([3]Row) + @bitSizeOf([3]Row) + @alignOf([3]Row);
const rows: []const Tab = &@as([2]Tab, @bitCast([_]u9{ 0, 0x1a5 }));
pub fn main() u8 {
    var i: usize = 1;
    _ = &i;
    const rb: u9 = @bitCast(rows[i]);
    return @intCast(n + (rb >> 1) - 200);
}
"#;
    run_zig_both(src, 45);
}

/// A packed union's bits pack and unpack with the value holding it at
/// comptime: its active field's bits from bit 0, and bits decode as a
/// field holding them all, as a table of packed rows is built from
/// integers.
#[test]
fn a_packed_union_in_a_packed_value_keeps_its_bits_at_comptime() {
    let src = r#"
const Shift = packed struct { data: u3 };
const U = packed union { open: Shift, none: Shift, wide: u3 };
const P = packed struct { tag: u2, u: U };
const Row = packed struct { a: u2, b: u2, c: P };
const rows: []const Row = &@as([3]Row, @bitCast([_]u9{ 0, 0b101_10_01_11, 0x1ff }));
pub fn main() u8 {
    const p: P = @bitCast(@as(u5, 0b10110));
    const pb: u5 = @bitCast(p);
    var i: usize = 1;
    _ = &i;
    const r = rows[i];
    const rb: u9 = @bitCast(r);
    const ok = pb == 22 and rb == 0b101_10_01_11 and r.c.tag == 2 and r.c.u.open.data == 5;
    return if (ok) @as(u8, r.c.u.none.data) + p.u.wide else 0;
}
"#;
    run_zig_both(src, 10);
}

/// A comptime-known right operand that decides `and` or `or` makes the
/// result comptime-known, so the branch it rules out is not analyzed.
#[test]
fn a_comptime_right_operand_decides_and_or() {
    let src = r#"
var calls: u8 = 0;
fn rt() bool {
    calls += 1;
    return false;
}
pub fn main() u8 {
    const a: []const u8 = &.{ 1, 2 };
    const b: []const u8 = &.{ 3, 4, 5 };
    const p = if (rt() or a.len < b.len) 4 else @compileError("or");
    const q = if (rt() and a.len == b.len) blk: {
        for (a, b) |_, _| {}
        break :blk 0;
    } else 1;
    return p + q + calls * 10;
}
"#;
    run_zig_both(src, 25);
}

/// A container laid out while a container it holds by value is still
/// resolving its fields, here through a function type's parameter, is laid
/// out again once that container's fields are known.
#[test]
fn a_layout_made_during_a_field_cycle_is_redone() {
    let src = r#"
const Stamp = struct { ns: i96 };
const Tick = struct { deadline: Stamp, widget: Widget };
const Command = union(enum) { tick: Tick, redraw };
const Ctx = struct { cmds: []Command };
const Widget = struct {
    userdata: *anyopaque,
    handler: ?*const fn (*anyopaque, *Ctx) void = null,
};
var hits: u8 = 0;
fn one(_: *anyopaque, ctx: *Ctx) void {
    hits += @intCast(ctx.cmds.len);
}
fn pop(cmds: []Command) ?Tick {
    return switch (cmds[cmds.len - 1]) {
        .tick => |t| t,
        .redraw => null,
    };
}
pub fn main() u8 {
    var x: u8 = 0;
    const w: Widget = .{ .userdata = &x, .handler = one };
    var cmds = [_]Command{ .redraw, .{ .tick = .{ .deadline = .{ .ns = 5 }, .widget = w } } };
    var ctx: Ctx = .{ .cmds = &cmds };
    const t = pop(&cmds) orelse return 100;
    t.widget.handler.?(t.widget.userdata, &ctx);
    return @as(u8, @sizeOf(Tick)) + @sizeOf(?Tick) + @sizeOf(Command) + hits;
}
"#;
    run_zig_both(src, 130);
}

/// A function whose calling convention evaluates to `.@"inline"`, written
/// or computed, is inline as an `inline fn` is: its comptime-known result
/// is comptime-known whatever its arguments are.
#[test]
fn an_inline_calling_convention_makes_an_inline_function() {
    let src = r#"
const computed = switch (@sizeOf(usize)) {
    8 => .@"inline",
    else => .@"inline",
};
fn lit(v: u32) callconv(.@"inline") u32 {
    _ = v;
    return 6;
}
fn comp(v: u32) callconv(computed) u32 {
    _ = v;
    return 5;
}
fn twice(v: u32) callconv(.@"inline") u32 {
    return v * 2;
}
pub fn main() u8 {
    var rt: u32 = 7;
    _ = &rt;
    const a = lit(rt);
    const b = comp(rt);
    const c = twice(4);
    comptime {
        if (a != 6 or b != 5) unreachable;
    }
    const arr: [c]u8 = undefined;
    return @intCast(a + b + arr.len + twice(rt));
}
"#;
    run_zig_both(src, 33);
}

/// A typed `undefined` coerced to an optional or an error union of its
/// type is its payload: the optional is non-null and the error union holds
/// no error, at run time and at comptime.
#[test]
fn an_undefined_payload_wraps_as_a_payload() {
    let src = r#"
fn fill(p: *u32) void {
    p.* = 143;
}
fn set(target: *?u32) void {
    target.* = @as(u32, undefined);
    fill(&target.*.?);
}
fn eu(t: *anyerror!u32) void {
    t.* = @as(u32, undefined);
}
pub fn main() u8 {
    var v: ?u32 = null;
    set(&v);
    var w: ?u32 = @as(u32, undefined);
    w.? = 7;
    var e: anyerror!u32 = error.X;
    eu(&e);
    const ok_e: u8 = if (e) |_| 1 else |_| 0;
    const c = comptime blk: {
        var o: ?u32 = @as(u32, undefined);
        o.? = 3;
        break :blk o.?;
    };
    const n: ?u32 = comptime @as(u32, undefined);
    const ok_n: u8 = @intFromBool(n != null);
    return @intCast((v orelse 0) - 100 + (w orelse 0) + ok_e * 10 + c * 20 + ok_n * 50);
}
"#;
    run_zig_both(src, 170);
}

/// An auto-layout struct is laid out by descending field alignment, equal
/// ones in declaration order; a tuple, an extern struct and a packed one
/// keep declaration order.
#[test]
fn an_auto_layout_struct_orders_fields_by_alignment() {
    let src = r#"
const Ns = enum(u16) { a, b };
const Syn = enum(u8) { x, y };
const Parsed = struct {
    name: Ns,
    syntax: Syn,
    args_index: u32,
    args_len: u32,
    tok: u32,
    used: bool = false,
};
const Mixed = struct { a: u8, b: u64, c: u16, d: u32 align(8), e: u8 };
const Tup = struct { u8, u64, u8 };
const Ext = extern struct { a: u8, b: u64, c: u8 };
fn pass(p: Mixed) u64 {
    return p.b + p.a + p.c + p.d + p.e;
}
pub fn main() u8 {
    const m: Mixed = .{ .a = 1, .b = 2, .c = 3, .d = 4, .e = 5 };
    var p: Parsed = .{ .name = .b, .syntax = .y, .args_index = 7, .args_len = 8, .tok = 9 };
    _ = &p;
    const ok = @sizeOf(Parsed) == 16 and @offsetOf(Parsed, "args_index") == 0 and @offsetOf(Parsed, "name") == 12 and
        @offsetOf(Parsed, "syntax") == 14 and @offsetOf(Parsed, "used") == 15 and
        @sizeOf(Mixed) == 16 and @offsetOf(Mixed, "b") == 0 and @offsetOf(Mixed, "d") == 8 and @offsetOf(Mixed, "c") == 12 and
        @sizeOf(Tup) == 24 and @offsetOf(Tup, "1") == 8 and @sizeOf(Ext) == 24 and @offsetOf(Ext, "b") == 8;
    return @as(u8, @intFromBool(ok)) * 100 + @as(u8, @intCast(pass(m) + p.tok + @intFromEnum(p.name)));
}
"#;
    run_zig_both(src, 125);
}

/// A block whose sole `break` carries a comptime-known type is that type,
/// although run-time code that may leave the function precedes the `break`.
#[test]
fn a_blocks_sole_type_break_is_its_comptime_value() {
    let src = r#"
fn width(comptime T: type, n: usize) !usize {
    const W = if (@typeInfo(T) == .optional) blk: {
        if (n == 0) return error.Empty;
        break :blk @typeInfo(T).optional.child;
    } else T;
    return @sizeOf(W) * n;
}
fn count(n: usize) usize {
    const k = blk: {
        if (n > 100) unreachable;
        break :blk 3;
    };
    const arr: [k]u8 = .{ 1, 2, 3 };
    return arr.len + n;
}
pub fn main() u8 {
    var n: usize = 2;
    _ = &n;
    const a = width(?u32, n) catch 50;
    const b = width(u16, n) catch 60;
    const c = width(?u64, 0) catch 7;
    return @intCast(a + b + c + count(n));
}
"#;
    run_zig_both(src, 24);
}

/// A method call passes the receiver's address to an `anytype` first
/// parameter, as Zig's `fieldCallBind`.
#[test]
fn a_method_call_passes_an_anytype_receiver_by_address() {
    run_zig_both(
        r#"
const S = struct {
    x: u32 = 7,
    fn kind(self: anytype) u32 {
        const T = @TypeOf(self);
        if (@typeInfo(T) != .pointer) return 100;
        return if (@typeInfo(T).pointer.attrs.@"const") 1 else 2;
    }
    fn bump(self: anytype) void {
        self.x += 1;
    }
};

pub fn main() u8 {
    var v: S = .{};
    const c: S = .{};
    v.bump();
    // A method call passes the receiver's address to an `anytype` first
    // parameter: `*S` for a variable, `*const S` for a constant.
    return @intCast(v.kind() * 10 + c.kind() + v.x);
}
"#,
        29,
    );
}

/// A cast builtin evaluated at comptime takes the payload of an error
/// union or optional result type as its destination.
#[test]
fn a_comptime_cast_builtin_takes_the_payload_of_its_result_type() {
    run_zig_both(
        r#"
const E = error{Bad};
const Color = enum(u8) { red = 1, green = 2 };
const Bits = packed struct(u16) { lo: u8, hi: u8 };

fn bitCast(b: Bits) E!u16 {
    return @bitCast(b);
}
fn intCast(x: u32) E!?u8 {
    return @intCast(x);
}
fn truncate(x: u32) ?u8 {
    return @truncate(x);
}
fn floatCast(x: f64) E!f32 {
    return @floatCast(x);
}
fn intFromFloat(x: f32) ?i32 {
    return @intFromFloat(x);
}
fn floatFromInt(x: i32) E!f64 {
    return @floatFromInt(x);
}
fn enumFromInt(x: u8) E!Color {
    return @enumFromInt(x);
}
fn splat(x: u8) ?@Vector(2, u8) {
    return @splat(x);
}
fn ptrCast(p: *const u32) E!*const u8 {
    return @ptrCast(p);
}
fn ptrFromInt(x: usize) E!*const u8 {
    return @ptrFromInt(x);
}

fn total() u32 {
    var sum: u32 = 0;
    sum += (bitCast(.{ .lo = 2, .hi = 0 }) catch 0);
    sum += ((intCast(3) catch null) orelse 0);
    sum += truncate(0x104) orelse 0;
    sum += @intFromFloat(floatCast(5.0) catch 0);
    sum += @intCast(intFromFloat(6.0) orelse 0);
    sum += @intFromFloat(floatFromInt(7) catch 0);
    sum += @intFromEnum(enumFromInt(2) catch .red);
    sum += (splat(4) orelse @as(@Vector(2, u8), @splat(0)))[1];
    sum += 4;
    _ = ptrFromInt;
    // 2 + 3 + 4 + 5 + 6 + 7 + 2 + 4 + 4 = 37
    return sum;
}

pub fn main() u8 {
    // Each cast builtin's destination drops the error union or optional of
    // its result type in comptime evaluation as at run time.
    const at_comptime = comptime total();
    return @intCast(at_comptime);
}
"#,
        37,
    );
}

/// An `inline else` is analyzed once per integer, `bool` or error the
/// other prongs leave, each capture comptime-known.
#[test]
fn an_inline_else_expands_integers_bools_and_error_sets() {
    run_zig_both(
        r#"
const E = error{ Alpha, Beta };

fn small(x: i3) u8 {
    return switch (x) {
        -4, 3 => 50,
        // Each remaining value is its own comptime-known prong.
        inline else => |c| comptime @as(u8, @intCast(@as(i8, c) + 4)),
    };
}

fn flag(b: bool) u8 {
    return switch (b) {
        inline else => |c| comptime if (c) 3 else 4,
    };
}

fn nameLen(e: E) u8 {
    return switch (e) {
        inline else => |c| comptime @errorName(c).len,
    };
}

pub fn main() u8 {
    var i: i3 = -1;
    var b = true;
    var e: E = error.Beta;
    _ = .{ &i, &b, &e };
    // small(-1) = 3, small(3) = 50, flag(true) = 3, nameLen(Beta) = 4
    return small(i) + small(3) + flag(b) + nameLen(e);
}
"#,
        60,
    );
}

/// `@errorName` of a value that is not comptime-known has no comptime name.
#[test]
fn a_comptime_error_name_of_a_runtime_value_is_rejected() {
    let src = r#"
const E = error{ Alpha, Beta };
pub fn main() u8 {
    var e: E = error.Beta;
    _ = &e;
    // `e` is run-time: its name is not comptime-known.
    return comptime @errorName(e).len;
}
"#;
    let errs = compile_errors(src);
    assert!(
        errs.iter()
            .any(|e| e.message == "unable to evaluate comptime expression"),
        "{errs:?}"
    );
}

/// A packed container's backing integer is resolved with its layout, so it
/// can name a declaration of the container.
#[test]
fn a_packed_backing_integer_names_a_declaration_of_its_container() {
    run_zig_both(
        r#"
const Mods = packed struct(Mods.Backing) {
    pub const Backing = u16;

    shift: bool = false,
    ctrl: bool = true,
    _padding: u14 = 0,
};

pub fn main() u8 {
    const m: Mods = .{};
    const bits: Mods.Backing = @bitCast(m);
    // 2 bytes, 16 bits, and `ctrl` is bit 1.
    return @sizeOf(Mods) + @bitSizeOf(Mods.Backing) + @as(u8, @intCast(bits));
}
"#,
        20,
    );
    run_zig_both(
        r#"
fn Pair(comptime T: type) type {
    return packed struct(T) {
        lo: @Int(.unsigned, @bitSizeOf(T) / 2),
        hi: @Int(.unsigned, @bitSizeOf(T) / 2),
    };
}

const U = packed union(U.Backing) {
    pub const Backing = u8;
    byte: u8,
    flags: packed struct(u8) { a: bool, b: bool, _pad: u6 = 0 },
};

pub fn main() u8 {
    const p: Pair(u16) = .{ .lo = 3, .hi = 1 };
    const u: U = .{ .byte = 2 };
    // @sizeOf(Pair(u16)) = 2, the u16 is 0x0103, @sizeOf(U) = 1, and `b` is set.
    const flag: u8 = @intFromBool(u.flags.b);
    return @sizeOf(Pair(u16)) + @as(u8, @truncate(@as(u16, @bitCast(p)) >> 8)) + @sizeOf(U) + flag;
}
"#,
        5,
    );
}

/// A struct literal's initializers run in source order.
#[test]
fn struct_literal_initializers_run_in_source_order() {
    run_zig_both(
        r#"
var trace: u32 = 0;
fn mark(v: u8) u8 {
    trace = trace * 10 + v;
    return v;
}
const S = struct { a: u8, b: u8, c: u8 = 0 };

pub fn main() u8 {
    var s: S = undefined;
    // Field initializers run in source order: b, then a.
    s = .{ .b = mark(2), .a = mark(1) };
    return @intCast(trace + s.a + s.b);
}
"#,
        24,
    );
}

/// An assigned aggregate literal is built in its destination: an optional
/// is non-null first, and an initializer reads the fields already written.
#[test]
fn an_assigned_literal_is_built_in_its_destination() {
    run_zig_both(
        r#"
const W = struct { n: u8 = 0 };

const Cap = struct {
    writer: *W,
    backing: W,
    max: usize,
};

fn fixed(new: *?Cap, n: u8) void {
    new.* = .{
        .backing = .{ .n = n },
        .writer = &new.*.?.backing,
        .max = 4,
    };
}

pub fn main() u8 {
    var c: ?Cap = null;
    fixed(&c, 7);
    // The writer points at the capture's own backing.
    const same: u8 = @intFromBool(c.?.writer == &c.?.backing);
    return c.?.writer.n + same * 10;
}
"#,
        17,
    );
    run_zig_both(
        r#"
const P = struct { a: u8, b: u8 };

pub fn main() u8 {
    var p: P = .{ .a = 1, .b = 2 };
    // In place: `a` takes 2, then `b` reads the new `a`.
    p = .{ .a = p.b, .b = p.a };
    var q: [2]u8 = .{ 1, 2 };
    q = .{ q[1], q[0] };
    return p.a * 10 + p.b + q[0] * 100 + q[1];
}
"#,
        224,
    );
}

/// `inline for` over a tuple holding run-time values binds them at run
/// time.
#[test]
fn inline_for_over_a_tuple_of_runtime_values_binds_them_at_run_time() {
    run_zig_both(
        r#"
const S = struct { v: u32 };
pub fn main() u8 {
    var a: u32 = 1;
    var b: u32 = 2;
    inline for (.{ &a, &b }) |t| t.* += 10;
    var s1: S = .{ .v = 3 };
    var s2: S = .{ .v = 4 };
    inline for (.{ &s1, &s2 }) |t| t.v += 100;
    return @intCast(a + b + s1.v + s2.v);
}
"#,
        230,
    );
}

/// A comptime pointer cast to an optional pointer gives an optional: null
/// for address zero, the pointer as its payload otherwise, also in a field
/// of a global.
#[test]
fn a_comptime_pointer_cast_to_an_optional_pointer_wraps_it() {
    run_zig_both(
        r#"
const Inner = struct { v: u32 };
const inner: Inner = .{ .v = 41 };
const W = struct { ctx: ?*anyopaque };
const w: W = .{ .ctx = @ptrCast(@constCast(&inner)) };
const z: ?*anyopaque = @ptrFromInt(0);
const nz: ?*u8 = @ptrFromInt(0x1000);
pub fn main() u8 {
    var r: u8 = 0;
    if (comptime w.ctx != null) r |= 1;
    if (comptime z == null) r |= 2;
    if (comptime nz != null) r |= 4;
    const p: *const Inner = comptime @ptrCast(@alignCast(w.ctx.?));
    if (p.v == 41) r |= 8;
    if (w.ctx != null) r |= 16;
    if (z == null) r |= 32;
    if (@intFromPtr(nz) == 0x1000) r |= 64;
    return r;
}
"#,
        127,
    );
    run_zig_both(
        r#"
const Inner = struct { v: u32 };
const inner: Inner = .{ .v = 41 };
const W = struct { ctx: ?*anyopaque };
pub const w: W = .{ .ctx = @ptrCast(@constCast(&inner)) };
pub fn main() u8 { const p: *const Inner = @ptrCast(@alignCast(w.ctx.?)); return @intCast(p.v + 1); }
"#,
        42,
    );
    let errs = compile_errors(
        r#"
const n: ?*u8 = null;
const p: *u8 = @ptrCast(n);
pub fn main() u8 { return p.*; }
"#,
    );
    assert!(
        errs.iter()
            .any(|e| e.message == "null pointer casted to type `*u8`"),
        "{errs:?}"
    );
}

/// `@shuffle` coerces an array operand to a vector of its length.
#[test]
fn shuffle_coerces_an_array_operand_to_a_vector() {
    run_zig_both(
        r#"
fn sh(vec: [4]u8) [8]u8 {
    const m: @Vector(8, i32) = .{ 0, 1, 2, 3, 0, 1, 2, 3 };
    return @shuffle(u8, vec, undefined, m);
}
fn sh16(vec: [4]u16) [8]u16 {
    const m: @Vector(8, i32) = .{ 0, 1, 2, 3, 0, 1, 2, 3 };
    return @shuffle(u16, vec, undefined, m);
}
fn shv(vec: @Vector(4, u8)) [8]u8 {
    const m: @Vector(8, i32) = .{ 0, 1, 2, 3, 0, 1, 2, 3 };
    return @shuffle(u8, vec, undefined, m);
}
fn sh4(vec: [4]u8) [4]u8 {
    const m: @Vector(4, i32) = .{ 3, 2, 1, 0 };
    return @shuffle(u8, vec, undefined, m);
}
pub fn main() u8 {
    var r: u8 = 0;
    const a = sh(.{ 1, 2, 3, 4 });
    if (a[1] == 2 and a[2] == 3 and a[7] == 4) r |= 1;
    const b = sh16(.{ 1, 2, 3, 4 });
    if (b[1] == 2 and b[2] == 3 and b[7] == 4) r |= 2;
    const c = shv(.{ 1, 2, 3, 4 });
    if (c[1] == 2 and c[2] == 3 and c[7] == 4) r |= 4;
    const e = sh4(.{ 1, 2, 3, 4 });
    if (e[0] == 4 and e[1] == 3 and e[3] == 1) r |= 8;
    return r;
}
"#,
        15,
    );
}

/// A comptime builtin of a run-time operand has no comptime value, so an
/// inline call whose body returns one stays a call.
#[test]
fn a_builtin_of_a_runtime_operand_is_not_folded() {
    run_zig_both(
        r#"
const Handle = enum(u16) {
    root = 0,
    _,
    inline fn idx(self: Handle) usize {
        return @backingInt(self);
    }
    inline fn int(self: Handle) u16 {
        return @intFromEnum(self);
    }
};
const Split = struct { ratio: u16, left: Handle, right: Handle };
const Node = union(enum) { leaf: u8, split: Split };
fn build(nodes: []Node, at: Handle) void {
    nodes[at.idx()] = .{ .split = .{ .ratio = 5, .left = @enumFromInt(2), .right = @enumFromInt(1) } };
}
pub fn main() u8 {
    var nodes: [3]Node = .{ .{ .leaf = 'A' }, .{ .leaf = 'B' }, undefined };
    build(&nodes, .root);
    const s = nodes[0].split;
    var h: Handle = @enumFromInt(3);
    _ = &h;
    var r: u8 = 0;
    if (s.left.idx() == 2) r |= 1;
    if (s.right.idx() == 1) r |= 2;
    if (h.int() == 3) r |= 4;
    if (@TypeOf(@backingInt(h)) == u16) r |= 8;
    return r;
}
"#,
        15,
    );
}

/// The address of a `threadlocal` variable is run-time known, so a literal
/// that holds it or a slice of it is built at run time.
#[test]
fn a_threadlocal_address_in_a_literal_is_the_threads() {
    let src = r#"
threadlocal var tl: [16]u8 = undefined;
const Stack = struct { sp: *[16]u8, size: usize };
const View = struct { s: []u8 };
fn take(s: *const Stack) *[16]u8 {
    return s.sp;
}
fn view(v: *const View) [*]u8 {
    return v.s.ptr;
}
pub fn main() u8 {
    const direct: *[16]u8 = &tl;
    var r: u8 = 0;
    if (take(&.{ .sp = &tl, .size = 16 }) == direct) r |= 1;
    if (view(&.{ .s = tl[0..4] }) == @as([*]u8, direct)) r |= 2;
    tl[3] = 7;
    if (view(&.{ .s = tl[2..] })[1] == 7) r |= 4;
    return r;
}
"#;
    assert_eq!(run_zig_vm(src), 7);
}

/// A container-level declaration's initializer is resolved at comptime, so
/// one holding a `threadlocal`'s address is rejected.
#[test]
fn a_container_initializer_holding_a_threadlocal_address_is_rejected() {
    for decl in [
        "var q: *u8 = &tl;",
        "const q = &tl;",
        "const q: S = .{ .p = &tl };",
    ] {
        let src = format!(
            "threadlocal var tl: u8 = 1;\nconst S = struct {{ p: *u8 }};\n{decl}\n\
             pub fn main() u8 {{\n    _ = &q;\n    return 0;\n}}\n"
        );
        let errs = compile_errors(&src);
        let note = "initializer of container-level variable must be comptime-known";
        assert!(
            errs.iter()
                .any(|e| e.message == "unable to resolve comptime value"
                    && e.notes.iter().any(|n| n.message == note)),
            "{decl}: {errs:?}"
        );
    }
}

/// A body that has failed instantiates no generic function, as Zig abandons
/// it at its first error: the recursion through `&v` ends.
#[test]
fn a_failed_body_instantiates_no_generic_function() {
    for first in [
        "_ = v.bogus;",
        "switch (@typeInfo(@TypeOf(v)).bogus) {\n        else => {},\n    }",
    ] {
        let src = format!(
            "fn write(v: anytype) void {{\n    {first}\n    write(&v);\n}}\n\
             pub fn main() void {{\n    write(@as(u8, 1));\n}}\n"
        );
        let errs = compile_errors(&src);
        assert_eq!(errs.len(), 1, "{first}: {errs:?}");
    }
}

/// A pointer is a run-time value whatever its pointee, as Zig's
/// `Type.classify`: a `var` holds a pointer to a `type`, and a comptime-known
/// load through one is a `type`. `&3` points to a `comptime_int`.
#[test]
fn a_pointer_to_a_comptime_only_type_is_a_runtime_value() {
    run_zig_both(
        r#"
const Node = struct { kind: type, next: ?*const Node };
const leaf: Node = .{ .kind = u16, .next = null };
const root: Node = .{ .kind = u8, .next = &leaf };
pub fn main() u8 {
    var p: *const type = &u8;
    _ = &p;
    var q: ?*const Node = &root;
    _ = &q;
    const r = &3;
    if (@TypeOf(r) != *const comptime_int) return 1;
    const n = @sizeOf(@TypeOf(p)) + @sizeOf(?*const type) + @sizeOf(root.next.?.kind);
    return n + @as(u8, @intFromBool(q != null));
}
"#,
        8 + 8 + 2 + 1,
    );
}

/// A container's fields are resolved where its layout is needed, as Zig's
/// `ensureLayoutResolved`: not by naming it, by one of its declarations, by
/// a pointer to it held in a variable, a parameter or a field, or by a
/// comparison of pointer types.
#[test]
fn a_container_is_resolved_only_where_its_layout_is_needed() {
    run_zig_both(
        r#"
const Bad = struct { x: @compileError("field resolved"), y: u8, const k = 4; };
const Holder = struct { p: ?*const Bad, n: u8 };
fn isNull(p: ?*const Bad) bool {
    return p == null;
}
pub fn main() u8 {
    _ = Bad;
    var h: Holder = .{ .p = null, .n = 7 };
    _ = &h;
    var q: ?*const Bad = h.p;
    _ = &q;
    const T = *const Bad;
    const same = @intFromBool(T == *const Bad);
    return Bad.k + h.n + same + @intFromBool(isNull(q));
}
"#,
        4 + 7 + 1 + 1,
    );
}

/// `@Tuple`, `@Struct` and `@Union` types are laid out where their layout
/// is needed, as a declared container is: naming one leaves the
/// containers its fields hold unresolved.
#[test]
fn a_reified_type_is_resolved_only_where_its_layout_is_needed() {
    run_zig_both(
        r#"
const Bad = struct { x: @compileError("field resolved"), y: u8 };
const T = @Tuple(&.{ Bad, u8 });
const S = @Struct(.auto, null, &.{ "a", "b" }, &.{ Bad, u8 }, &@splat(.{}));
const U = @Union(.auto, null, &.{ "a", "b" }, &.{ Bad, u8 }, &.{ .{}, .{} });
pub fn main() u8 {
    _ = T;
    _ = S;
    _ = U;
    return 3;
}
"#,
        3,
    );
}

/// A reified type is laid out where a value of it, a field of it, its size
/// or an offset in it is used, at run time and at comptime.
#[test]
fn reified_types_are_laid_out_where_they_are_used() {
    run_zig_both(
        r#"
const P = @Struct(.auto, null, &.{ "a", "b" }, &.{ u32, u8 }, &@splat(.{}));
const U = @Union(.auto, null, &.{ "a", "b" }, &.{ u32, u8 }, &.{ .{}, .{} });
const T = @Tuple(&.{ u64, u8, u32 });
const W = @Struct(.auto, null, &.{ "t", "p" }, &.{ T, *const P }, &@splat(.{}));
fn get(p: *const P) u32 {
    return p.a;
}
const folded = blk: {
    const x: T = .{ 10, 20, 30 };
    break :blk x[1] + @typeInfo(P).@"struct".field_names.len;
};
pub fn main() u8 {
    var p: P = .{ .a = 7, .b = 2 };
    _ = &p;
    var t: T = .{ 1, 2, 3 };
    _ = &t;
    const u: U = .{ .b = 4 };
    const w: W = .{ .t = t, .p = &p };
    const sum = get(&p) + p.b + t[2] + w.t[0] + w.p.b + u.b + folded;
    return @intCast(sum + @sizeOf(T) + @sizeOf(W) + @offsetOf(P, "b"));
}
"#,
        85,
    );
}

/// A tuple is laid out once the containers it holds are resolved: the
/// tuple a destructuring declaration's types form, of containers named but
/// not yet resolved, has their sizes and its fields' offsets.
#[test]
fn a_tuple_of_unresolved_containers_is_laid_out_with_their_layouts() {
    run_zig_both(
        r#"
const A = struct { x: u64, y: u64, z: u64 };
const B = struct { w: u32 };
pub fn main() u8 {
    var n: u64 = 3;
    _ = &n;
    const a: A, const b: B = blk: {
        break :blk .{ A{ .x = n, .y = n + 1, .z = n + 2 }, B{ .w = 7 } };
    };
    return @intCast(a.z + b.w);
}
"#,
        12,
    );
}

/// `@ptrFromInt` resolves the pointee's layout for its alignment, whether
/// the address is comptime-known or not, and the resolution's error is
/// reported whatever analysis asked for it.
#[test]
fn ptr_from_int_resolves_the_pointee_for_its_alignment() {
    for addr in ["0x1000", "a"] {
        let src = alloc::format!(
            "const Bad = struct {{ x: @compileError(\"field resolved\"), y: u8 }};\n\
             pub fn main() u8 {{\n    var a: usize = 0x1000;\n    _ = &a;\n    \
             const p: *const Bad = @ptrFromInt({addr});\n    \
             return @intCast(@intFromPtr(p) >> 12);\n}}\n"
        );
        let errs = compile_errors(&src);
        assert_eq!(errs.len(), 1, "{}", format_errors(&src, &errs));
        assert_eq!(errs[0].message, "field resolved");
    }
}

/// The address of a container-level constant that states an alignment
/// points to an object of that alignment and has it in its type, as Zig
/// types `&` of a declaration, even for its natural alignment.
#[test]
fn the_address_of_an_aligned_constant_has_its_alignment() {
    let src = r#"
fn gen() [4]u8 {
    return .{ 1, 2, 3, 4 };
}
const t align(64) = gen();
const n: u32 align(4) = 7;
fn look(p: *align(64) const [4]u8) u8 {
    return p[1];
}
pub fn main() u8 {
    comptime {
        if (@TypeOf(&t) != *align(64) const [4]u8) @compileError("aligned");
        if (@TypeOf(&n) != *align(4) const u32) @compileError("natural");
    }
    if (@intFromPtr(&t) % 64 != 0) return 100;
    return look(&t);
}
"#;
    run_zig_both(src, 2);
}

/// A field of an extern union other than the active one reads the bytes
/// the two share, at comptime too, as Zig's `unionFieldVal` reinterprets
/// them: a pointer reads the address they hold, an optional one null for 0.
#[test]
fn an_inactive_extern_union_field_reads_as_an_address() {
    let src = r#"
const T = extern struct { s: isize, n: isize };
const U = extern union { timeout: ?*const T, val2: usize };
comptime {
    const u = U{ .val2 = 0xaabbcc };
    if (@intFromPtr(u.timeout) != 0xaabbcc) @compileError("address");
    const z = U{ .val2 = 0 };
    if (z.timeout != null) @compileError("null");
}
const P = extern union { p: *const u8, n: usize };
pub fn main() u8 {
    const v = comptime P{ .n = 16 };
    return @intCast(@intFromPtr(v.p));
}
"#;
    run_zig_both(src, 16);
}

/// A `@bitCast` to or from a pointer or an optional, or an array or vector
/// of them, is an error naming the builtin for the cast, as Zig's
/// `zirBitcast` reports it; an optional result type gives its child.
#[test]
fn a_bitcast_of_a_pointer_is_an_error() {
    let cases = [
        (
            "const a: *u8 = @bitCast(x);",
            "cannot @bitCast to `*u8`",
            "use @ptrFromInt to cast from `usize`",
        ),
        (
            "const a: usize = @bitCast(p);",
            "cannot @bitCast from `*u8`",
            "use @intFromPtr to cast to `usize`",
        ),
        (
            "const a: *u16 = @bitCast(p);",
            "cannot @bitCast to `*u16`",
            "use @ptrCast to cast from `*u8`",
        ),
        (
            "const a: usize = @bitCast(q);",
            "cannot @bitCast from `?*u8`",
            "use @intFromPtr to cast to `usize`",
        ),
        (
            "const a: [2]*u8 = @bitCast([2]usize{ 1, 2 });",
            "cannot @bitCast to `[2]*u8`",
            "",
        ),
        (
            "const a = comptime @as(*u8, @bitCast(@as(usize, 8)));",
            "cannot @bitCast to `*u8`",
            "",
        ),
    ];
    for (stmt, msg, note) in cases {
        let src = alloc::format!(
            "export fn g(x: usize, p: *u8, q: ?*u8) void {{\n    _ = .{{ x, p, q }};\n    {stmt}\n    _ = a;\n}}\n"
        );
        let errs = compile_errors(&src);
        let found = errs.iter().any(|e| {
            e.message == msg && (note.is_empty() || e.notes.iter().any(|n| n.message == note))
        });
        assert!(found, "{}", format_errors(&src, &errs));
    }
    let src = "pub fn main() u8 {\n    const v: ?u32 = comptime @bitCast(@as(i32, -1));\n    var w: i32 = -2;\n    _ = &w;\n    const r: ?u32 = @bitCast(w);\n    return @intCast(v.? - r.?);\n}\n";
    run_zig_both(src, 1);
}

/// Pointer arithmetic, slicing and a pointer capture resolve the elements'
/// layout, as Zig's `analyzeArithmetic`, `analyzeSlice` and `elemPtr` do,
/// for a container no other operation resolves.
#[test]
fn operations_addressing_elements_resolve_their_layout() {
    let decls = "const S = struct { a: u32, b: u64 };\n\
                 var gm: [*]S = undefined;\nvar gs: []S = undefined;\n\
                 var gc: [*c]S = undefined;\nvar gn: usize = 1;\n";
    let bodies = [
        "return @intFromPtr(gm + gn);",
        "return @intFromPtr(gm - gn);",
        "return @intFromPtr(gc + 2);",
        "var q = gm;\n    q += 2;\n    return @intFromPtr(q);",
        "var q = gm;\n    q -= 1;\n    return @intFromPtr(q);",
        "return @intFromPtr(gm[gn..]);",
        "return gm[1..gn].len;",
        "return gs[gn..].len;",
        "return @intFromPtr(gc[gn..]);",
        "var n: usize = 0;\n    for (gs) |*e| n += @intFromPtr(e);\n    return n;",
    ];
    for body in bodies {
        let src = alloc::format!("{decls}export fn f() usize {{\n    {body}\n}}\n");
        for target in [Target::LinuxX64, Target::MacOSAarch64] {
            let opts = CompileOptions::default()
                .with_target(target)
                .with_output_mode(OutputMode::Obj);
            if let Err(errs) = compile_source_with_options(&src, &opts) {
                panic!("{target:?}:\n{}", format_errors(&src, &errs));
            }
        }
    }
}

/// A container's fields are resolved as an analysis unit of their own, as
/// Zig resolves a container's type: an error in a field type stands
/// whichever analysis asked for the resolution.
#[test]
fn an_error_in_a_field_type_stands_whatever_resolved_it() {
    let src = "const Bad = struct { x: @compileError(\"field resolved\"), y: u8 };\n\
               fn f(comptime X: type) u8 {\n    return @intFromBool(@sizeOf(X) > 100);\n}\n\
               pub fn main() u8 {\n    return f(Bad);\n}\n";
    let errs = compile_errors(src);
    assert_eq!(errs.len(), 1, "{}", format_errors(src, &errs));
    assert_eq!(errs[0].message, "field resolved");
}

/// A run-time load of a comptime-only type is an error at the load, noted at
/// the pointer, as Zig's `analyzeLoad`: of a `type` and of a function body.
#[test]
fn a_runtime_load_of_a_comptime_only_type_is_an_error() {
    let cases = [
        (
            "var p: *const type = &u8;\n    _ = &p;\n    _ = p.*;",
            "type",
            "*const type",
        ),
        (
            "var p: *const fn () u8 = &one;\n    _ = &p;\n    _ = p.*();",
            "fn () u8",
            "*const fn () u8",
        ),
    ];
    for (body, pointee, ptr) in cases {
        let src = alloc::format!(
            "fn one() u8 {{\n    return 1;\n}}\npub fn main() void {{\n    {body}\n}}\n"
        );
        let errs = compile_errors(&src);
        assert_eq!(errs.len(), 1, "{}", format_errors(&src, &errs));
        assert_eq!(
            errs[0].message,
            alloc::format!("cannot load comptime-only type `{pointee}`")
        );
        let notes: Vec<_> = errs[0].notes.iter().map(|n| n.message.as_str()).collect();
        assert_eq!(
            notes,
            [alloc::format!("pointer of type `{ptr}` is runtime-known").as_str()]
        );
    }
}

/// An `else if` chain longer than the parser's nesting depth takes the arm
/// whose condition holds, as a statement and as an expression. The run is
/// on a thread with the driver's 64 MiB stack.
#[test]
fn an_else_if_chain_longer_than_the_parser_depth_takes_its_arm() {
    let arms = 300;
    let stmt: String = (0..arms)
        .map(|i| format!("if (x == {i}) {{\n        r = {i};\n    }} else "))
        .collect();
    let expr: String = (0..arms)
        .map(|i| format!("if (x == {i}) {i} else "))
        .collect();
    let src = format!(
        "fn stmt(x: u32) u32 {{\n    var r: u32 = 0;\n    {stmt}{{\n        r = 1000;\n    }}\n    \
         return r;\n}}\nfn expr(x: u32) u32 {{\n    return {expr}1000;\n}}\n\
         pub fn main() u8 {{\n    return @intCast(stmt(299) - expr(257) + stmt(0) + expr(1000) - 1000);\n}}\n"
    );
    let run = move || run_zig_both(&src, 42);
    let thread = std::thread::Builder::new().stack_size(64 << 20).spawn(run);
    thread.expect("spawn").join().expect("the chain runs");
}

#[test]
fn a_random_interface_advances_its_generator() {
    // `random()` gives a pointer to the generator, whose sequence goes on
    // through each copy of it. The values are those of xoshiro256++.
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    var prng = std.Random.DefaultPrng.init(0);
    const random = prng.random();
    if (random.int(u64) != 0x53175d61490b23df) return 1;
    const again = prng.random();
    if (again.int(u64) != 0x61da6f3dc380d507) return 2;
    if (random.int(u64) != 0x5c0fdf91ec9a7bfc) return 3;
    var parts: [12]u8 = undefined;
    random.bytes(&parts);
    if (std.mem.readInt(u64, parts[0..8], .little) != 0x02eebf8c3bbe5e1a) return 4;
    const f = random.float(f64);
    const g = random.float(f32);
    if (f < 0 or f >= 1 or g < 0 or g >= 1) return 5;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn signed_integer_io_and_random_values_preserve_their_bits() {
    run_zig_both(
        r#"
const std = @import("std");
pub fn main() u8 {
    var bytes: [2]u8 = .{ 255, 254 };
    if (std.mem.readInt(i16, &bytes, .big) != -2) return 1;
    std.mem.writeInt(i16, &bytes, -129, .little);
    if (bytes[0] != 127 or bytes[1] != 255) return 2;
    var one = std.Random.DefaultPrng.init(17);
    var other = std.Random.DefaultPrng.init(17);
    const a = one.random();
    const b = other.random();
    if (a.int(i8) != @as(i8, @bitCast(b.int(u8)))) return 3;
    if (a.int(i128) != @as(i128, @bitCast(b.int(u128)))) return 4;
    return 0;
}
"#,
        0,
    );
}

#[test]
fn an_access_states_the_alignment_of_its_place() {
    // Fields with a lower alignment than their types, and pointers and slices whose types have
    // one: read, written, copied, captured, and cleared.
    run_zig_both(
        r#"
const Bad = error{ Gone, Other };
const Small = struct { a: u32 = 1, b: u64 = 2, c: u16 = 3 };
const Big = extern struct { x: u128 = 4, y: [3]u64 = .{ 5, 6, 7 } };
const Un = union(enum) { n: u64, s: Small, z };
const P = packed struct { a: u5 = 1, b: u27 = 2, c: u64 = 3 };
const V = @Vector(4, f32);
const Odd = struct {
    lead: u8 = 9,
    int: u32 align(1) = 10,
    wide: u128 align(1) = 11,
    big: i200 align(1) = -12,
    f: f64 align(1) = 13.5,
    ext: f80 align(1) = 2.25,
    quad: f128 align(1) = 3.25,
    er: Bad align(1) = error.Other,
    o: ?u64 align(1) = 14,
    r: Bad!u32 align(1) = 15,
    s: Small align(1) = .{},
    x: Big align(1) = .{},
    u: Un align(1) = .{ .s = .{} },
    p: P align(1) = .{},
    a: [3]u32 align(1) = .{ 16, 17, 18 },
    v: V align(1) = .{ 1, 2, 3, 4 },
    l: []const u8 align(1) = "abc",
};
fn sum(o: *const Odd) f64 {
    var t: f64 = @floatFromInt(o.lead + o.int + o.wide);
    t += @floatFromInt(@as(i64, @intCast(o.big)));
    t += o.f + @as(f64, @floatCast(o.ext)) + @as(f64, @floatCast(o.quad));
    if (o.er == error.Other) t += 2;
    if (o.o) |x| t += @floatFromInt(x);
    t += @floatFromInt((o.r catch 0) + o.s.a + o.s.b + o.s.c + o.x.x + o.x.y[1]);
    switch (o.u) {
        .n => |x| t += @floatFromInt(x),
        .s => |x| t += @floatFromInt(x.b),
        .z => {},
    }
    t += @floatFromInt(o.p.a + @as(u64, o.p.b) + o.p.c);
    for (o.a) |x| t += @floatFromInt(x);
    return t + @reduce(.Add, o.v) + @as(f64, @floatFromInt(o.l.len + o.l[1]));
}
fn change(o: *Odd, i: usize) void {
    o.int += 1;
    o.wide *= 2;
    o.big -= 5;
    o.f *= 2;
    o.ext += 1;
    o.quad -= 1;
    o.er = error.Gone;
    if (o.o) |*x| x.* += 1;
    o.r = 21;
    o.s = .{ .b = 22 };
    o.s.c += 1;
    o.x.y[i] = 23;
    o.u.s.b += 3;
    o.p.b += 1;
    o.a[i] += 5;
    for (&o.a) |*x| x.* += 1;
    o.v[2] = 8;
    o.v += @splat(1);
    o.l = o.l[1..];
}
fn copies(o: *Odd, i: usize) f64 {
    const all = o.*;
    const x, const a, const v = .{ o.x, o.a, o.v };
    o.s = .{ .a = a[i] };
    o.x = .{ .x = x.x + 1, .y = .{ x.y[2], x.y[1], x.y[0] } };
    o.a = .{ a[2], a[1], a[0] };
    o.u = .z;
    o.r = error.Gone;
    o.o = null;
    o.v = v * v;
    return sum(&all) + sum(o);
}
fn pointers(bytes: *[256]u8, i: usize) u64 {
    const p64: *align(1) u64 = @ptrCast(bytes[1..]);
    const many: [*]align(1) u32 = @ptrCast(bytes[29..]);
    const list: []align(1) u64 = @as([*]align(1) u64, @ptrCast(bytes[61..]))[0..4];
    const big: *align(1) Big = @ptrCast(bytes[131..]);
    p64.* = 2;
    for (0..4) |k| many[k] = @intCast(k + 4);
    for (list, 0..) |*x, k| x.* = k + 10;
    list[i] += 100;
    big.* = .{};
    big.y[i] = p64.*;
    const local = big.*;
    @memset(many[0..2], 9);
    var t: u64 = @intCast(local.x);
    for (local.y) |x| t = t * 31 + x;
    for (list) |x| t = t * 31 + x;
    for (many[0..4]) |x| t = t * 31 + x;
    return t;
}
pub fn main() u8 {
    var o: Odd = .{};
    var i: usize = 1;
    _ = &i;
    const first = sum(&o);
    change(&o, i);
    const second = sum(&o);
    const third = copies(&o, i);
    var bytes: [256]u8 align(16) = @splat(0);
    const fourth = pointers(&bytes, i);
    if (first != 254) return 1;
    if (second != 338.5) return 2;
    if (third != 738) return 3;
    if (fourth != 105791272496989005) return 4;
    return 0;
}
"#,
        0,
    );
}

/// Without `strict_align` the code of an access does not depend on its alignment.
#[test]
#[cfg(all(feature = "native-emit", feature = "optimizer"))]
fn an_unaligned_access_has_the_code_of_an_aligned_one() {
    let object = |target: Target, align: &str| {
        let src = format!(
            "export fn get(p: [*]{align}const u32, i: usize) u32 {{ return p[i]; }}\n\
             export fn set(p: [*]{align}u64, i: usize, v: u64) void {{ p[i] = v; }}\n\
             export fn part(p: *{align}const [4]f64) f64 {{ return p[3]; }}\n"
        );
        let opts = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let prog = compile_source_with_options(&src, &opts)
            .unwrap_or_else(|errs| panic!("{}", format_errors(&src, &errs)));
        let opts = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            optimize: true,
            ..crate::NativeOptions::default()
        };
        crate::emit_native_with_options(&prog, target, opts).expect("emit")
    };
    for target in [Target::LinuxAarch64, Target::LinuxX64] {
        assert_eq!(
            object(target, "align(1) "),
            object(target, ""),
            "{target:?}"
        );
    }
}
