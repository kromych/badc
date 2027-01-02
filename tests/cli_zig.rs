//! CLI integration tests for the Zig frontend (`--features "full zig"`).

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

mod common;
use common::TempDir;

fn badc() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_badc"));
    cmd.env_remove("BADC_MAX_GPR").env_remove("BADC_MAX_FPR");
    cmd
}

fn exe_path(dir: &std::path::Path, stem: &str) -> PathBuf {
    if cfg!(windows) {
        dir.join(format!("{stem}.exe"))
    } else {
        dir.join(stem)
    }
}

/// The output of `cmd`; `None` once it has run `secs` seconds, when the
/// process is killed.
fn output_within(cmd: &mut Command, secs: u64) -> Option<Output> {
    let mut child = (cmd.stdout(Stdio::null()).stderr(Stdio::piped()))
        .spawn()
        .expect("start badc");
    let deadline = Instant::now() + Duration::from_secs(secs);
    while child.try_wait().expect("wait for badc").is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(child.wait_with_output().expect("read badc's messages"))
}

/// A jump out of a deferred expression runs the deferred expressions, that
/// one among them, so its analysis has to end by itself.
#[test]
fn zig_ends_for_a_jump_out_of_a_deferred_expression() {
    let dir = TempDir::new("badc-cli-zig-defer-jump");
    let src = dir.join("jump.zig");
    let out_of = |what| format!("{what} defer expression");
    for (stmt, what) in [
        ("defer return;", "cannot return from"),
        ("errdefer return;", "cannot return from"),
        ("defer { if (b) return; }", "cannot return from"),
        ("defer h(b) catch return;", "cannot return from"),
        ("defer { defer return; }", "cannot return from"),
        ("defer h(b) catch {}; defer return;", "cannot return from"),
        ("defer try h(b);", "'try' not allowed inside"),
        ("errdefer try h(b);", "'try' not allowed inside"),
        ("while (b) { defer break; }", "cannot break out of"),
        ("l: { defer break :l; }", "cannot break out of"),
        ("while (b) { defer continue; }", "cannot continue out of"),
    ] {
        let program = format!(
            "fn h(b: bool) error{{X}}!void {{\n    if (b) return error.X;\n}}\n\
             fn g(b: bool) error{{X}}!void {{\n    {stmt}\n    return h(b);\n}}\n\
             export fn f(b: bool) void {{\n    g(b) catch {{}};\n}}\n\
             comptime {{\n    g(false) catch {{}};\n}}\n"
        );
        std::fs::write(&src, program).unwrap();
        let out = output_within(badc().arg("-fsyntax-only").arg(&src), 20)
            .unwrap_or_else(|| panic!("{stmt}: the analysis does not end"));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{stmt}");
        assert!(err.contains(&out_of(what)), "{stmt}: {err}");
    }
}

/// A call has as many arguments as the function has parameters, and at least so
/// many when the function is variadic. Those of a method are counted without
/// the receiver. The error is at the callee, for a field access at its `.`.
#[test]
fn zig_calls_have_the_number_of_arguments_that_the_function_takes() {
    let dir = TempDir::new("badc-cli-zig-argument-count");
    let src = dir.join("call.zig");
    let head = r#"fn plain(x: u32) u32 { return x; }
inline fn inlined(x: u32) u32 { return x; }
fn generic(comptime T: type, x: T, y: anytype) T { return x + y; }
fn none() u32 { return 1; }
extern fn puts(s: [*:0]const u8) c_int;
extern fn printf(s: [*:0]const u8, ...) c_int;
const S = struct {
    fn method(s: S, x: u8) u8 { _ = s; return x; }
    fn reads(s: *const S) u8 { _ = s; return 1; }
    fn make(x: u8) S { _ = x; return .{}; }
};
const one: S = .{};
const known: *const fn (u32) u32 = &plain;
var held: *const fn (u32) u32 = &plain;
"#;
    // Each call with the column of the callee in it, and the place of the
    // function's declaration, when the call has a known function.
    let calls = [
        (
            "plain(1, 2)",
            1,
            "expected 1 argument(s), found 2",
            Some("1:1"),
        ),
        ("plain()", 1, "expected 1 argument(s), found 0", Some("1:1")),
        ("none(1)", 1, "expected 0 argument(s), found 1", Some("4:1")),
        (
            "inlined(1, 2)",
            1,
            "expected 1 argument(s), found 2",
            Some("2:8"),
        ),
        (
            "inlined()",
            1,
            "expected 1 argument(s), found 0",
            Some("2:8"),
        ),
        (
            "generic(u32, 1)",
            1,
            "expected 3 argument(s), found 2",
            Some("3:1"),
        ),
        (
            "generic(u32, 1, 2, 3)",
            1,
            "expected 3 argument(s), found 4",
            Some("3:1"),
        ),
        ("puts()", 1, "expected 1 argument(s), found 0", Some("5:8")),
        (
            "puts(\"a\", 1)",
            1,
            "expected 1 argument(s), found 2",
            Some("5:8"),
        ),
        (
            "printf()",
            1,
            "expected at least 1 argument(s), found 0",
            Some("6:8"),
        ),
        (
            "one.method()",
            4,
            "member function expected 1 argument(s), found 0",
            Some("8:5"),
        ),
        (
            "one.method(1, 2)",
            4,
            "member function expected 1 argument(s), found 2",
            Some("8:5"),
        ),
        (
            "one.reads(1)",
            4,
            "member function expected 0 argument(s), found 1",
            Some("9:5"),
        ),
        (
            "S.method(.{})",
            2,
            "expected 2 argument(s), found 1",
            Some("8:5"),
        ),
        (
            "known(1, 2)",
            1,
            "expected 1 argument(s), found 2",
            Some("1:1"),
        ),
        ("held()", 1, "expected 1 argument(s), found 0", None),
        (
            "@call(.auto, plain, .{ 1, 2 })",
            14,
            "expected 1 argument(s), found 2",
            Some("1:1"),
        ),
        (
            "@call(.auto, plain, .{})",
            14,
            "expected 1 argument(s), found 0",
            Some("1:1"),
        ),
        (
            "@call(.auto, S.method, .{ one, 1, 2 })",
            15,
            "expected 2 argument(s), found 3",
            Some("8:5"),
        ),
    ];
    let check = |stmt: &str, line: &str, want: Option<(usize, &str, Option<&str>)>| {
        std::fs::write(&src, format!("{head}{line}\n")).unwrap();
        let out = (badc().arg("-fsyntax-only").arg(&src).output()).expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), want.is_none(), "{stmt}: {err}");
        if let Some((column, message, declared)) = want {
            let first = err.lines().next().unwrap_or_default();
            let at = format!("call.zig:15:{column}: error: {message}");
            assert!(first.contains(&at), "{stmt}: {err}");
            let note = declared.map(|at| format!("call.zig:{at}: note: function declared here"));
            assert_eq!(
                err.contains("function declared here"),
                note.is_some(),
                "{stmt}: {err}"
            );
            assert!(note.is_none_or(|n| err.contains(&n)), "{stmt}: {err}");
        }
    };
    for (call, column, message, declared) in calls {
        // `puts` and `printf` have no value at comptime, and `held` is a variable.
        let run_time_only = (["puts", "printf", "held"].iter()).any(|f| call.starts_with(f));
        let forms = [("_ = ", ""), ("_ = comptime ", ""), ("_ = @TypeOf(", ")")];
        for (before, after) in &forms[..if run_time_only { 1 } else { 3 }] {
            let line = format!("pub fn main() void {{ {before}{call}{after}; }}");
            let at = line.find(call).unwrap() + column;
            check(call, &line, Some((at, message, declared)));
        }
    }
    check(
        "a decl literal",
        "pub fn main() void { const x: S = .make(1, 2); _ = x; }",
        Some((36, "expected 1 argument(s), found 2", Some("10:5"))),
    );
    for taken in [
        "plain(1)",
        "generic(u8, 1, @as(u8, 2))",
        "printf(\"a\")",
        "printf(\"%d %d\", @as(c_int, 1), @as(c_int, 2))",
        "one.method(1)",
        "S.method(one, 1)",
        "@call(.auto, plain, .{1})",
        "plain(return)",
    ] {
        check(
            taken,
            &format!("pub fn main() void {{ _ = {taken}; }}"),
            None,
        );
    }
}

/// An operand that does not complete is the last thing that an expression or
/// a statement does, after the effects of the operands before it.
#[test]
fn zig_ends_at_an_operand_that_does_not_complete() {
    let head = r#"const std = @import("std");
const S = struct { a: u32 = 1, b: u32 = 2,
    fn m(s: S, x: u32) u32 { return s.a + x; }
    fn p(s: *S, x: u32) u32 { s.a += x; return s.a; } };
const Pk = packed struct { a: u4, b: u4 };
const U = union(enum) { x: u32, y: u8 };
const E = enum(u8) { a, b };
var trace: u32 = 0;
fn note(n: u32) u32 { trace = trace * 10 + n; return n; }
fn plain(x: u32) u32 { return x; }
fn two(a: u32, b: u32) u32 { return a + b; }
fn big(a: S, b: [3]u32, c: u32) u32 { return a.a + b[1] + c; }
fn agg(a: u32, b: S) S { return .{ .a = a, .b = b.b }; }
inline fn inl(a: u32, b: u32) u32 { return a + b; }
fn gen(comptime T: type, a: T, b: anytype) T { return a + b; }
fn fails(a: u32) error{Bad}!u32 { return if (a > 100) error.Bad else a; }
fn opt(a: u32) ?u32 { return a; }
fn dead() noreturn { std.process.exit(7); }
extern fn abs(x: c_int) c_int;
extern fn printf(f: [*:0]const u8, ...) c_int;
var held: *const fn (u32, u32) u32 = &two;
var arr = [4]u32{ 1, 2, 3, 4 };
var sl: []u32 = &arr;
var st: S = .{};
var pk: Pk = .{ .a = 1, .b = 2 };
var un: U = .{ .x = 3 };
var ap: *u32 = &arr[1];
var v4: @Vector(4, u32) = .{ 1, 2, 3, 4 };
var at: u32 = 0;
var fl: f64 = 1;
fn reset() void {
    arr = .{ 1, 2, 3, 4 }; st = .{}; pk = .{ .a = 1, .b = 2 }; un = .{ .x = 3 };
    at = 0; sl = &arr; ap = &arr[1]; trace = 0;
}
fn show(i: u32, r: u32) void {
    std.debug.print("{d}: {d} {d} {d},{d},{d}\n", .{ i, r, trace, arr[1], st.a, at });
}
"#;
    // What each form returns, the `note`s that run, and what it stores.
    let forms = [
        (
            "5 0 2,1,0",
            r#"plain(RET) | two(RET, note(1)) | big(st, arr[0..3].*, RET) | big(st, RET, note(2))
big(RET, arr[0..3].*, 1) | inl(RET, note(1)) | gen(u32, RET, note(1)) | abs(RET)
printf("%d", RET) | @call(.never_inline, two, .{ RET, note(1) }) | st.m(RET) | st.p(RET)
S.m(st, RET) | S.m(RET, 1) | plain(plain(plain(RET))) | -%RET | ~RET | !RET | -RET
RET and (note(1) == 1) | RET or (note(1) == 1) | _ = S{ .a = RET, .b = note(1) };
_ = Pk{ .a = 1, .b = RET }; | _ = U{ .x = RET }; | @as(U, .{ .x = RET })
_ = [2]u32{ RET, note(1) }; | arr[RET] | sl[RET] | arr[RET..note(2)] | sl[RET..] | sl[0..RET]
arr[0..2 :RET] | sl.ptr[RET] | v4[RET] | &arr[RET] | RET[0] | RET.a | RET.* | RET.?
if (RET) 1 else 2 | _ = switch (RET) { else => 1 }; | fails(RET) catch 1 | opt(RET) orelse 1
@as(?u32, null) orelse RET | two(@as(?u32, null) orelse RET, note(1)) | opt(RET).?
@as(u8, @intCast(RET)) | @as(u8, @truncate(RET)) | @as(f32, @floatFromInt(RET))
@max(RET, note(1)) | @addWithOverflow(RET, note(1)) | @divFloor(RET, note(1)) | @popCount(RET)
@clz(RET) | @ctz(RET) | @byteSwap(RET) | @bitReverse(RET) | @abs(RET) | @sqrt(RET) | @floor(RET)
@mulAdd(f64, fl, RET, fl) | @mulAdd(f64, fl, fl, RET) | @intFromBool(RET) | @intFromEnum(RET)
@tagName(RET) | @errorName(RET) | @intFromPtr(RET) | @as(*u32, @ptrFromInt(RET))
@as(*u32, @ptrCast(RET)) | @as(*u32, @alignCast(RET)) | @as(E, @fromBackingInt(RET))
@field(RET, "a") | @as(@Vector(2, u32), @splat(RET)) | @reduce(.Add, RET)
@select(u32, @as(@Vector(4, bool), @splat(true)), v4, RET) | @select(u32, RET, v4, v4)
@shuffle(u32, v4, RET, @Vector(2, i32){ 0, 1 })
@shuffle(u32, RET, v4, @Vector(2, i32){ 0, 1 }) | @memcpy(arr[0..2], RET)
@memcpy(RET, arr[0..2]) | @memset(arr[0..2], RET) | @memset(RET, 1) | @memmove(arr[0..2], RET)
@atomicLoad(u32, RET, .seq_cst) | @atomicStore(u32, &at, RET, .seq_cst)
@atomicRmw(u32, &at, .Add, RET, .seq_cst) | @atomicRmw(u32, RET, .Add, note(1), .seq_cst)
@cmpxchgStrong(u32, &at, RET, note(1), .seq_cst, .seq_cst)
@cmpxchgWeak(u32, RET, 0, 1, .seq_cst, .seq_cst) | @prefetch(RET, .{}) | @call(.auto, RET, .{1})
asm volatile ("" : [r] "=r" (-> u32) : [x] "r" (RET)) | std.debug.print("{d}", .{RET})
arr[RET] = 1; | sl[RET] = note(1); | st.a = RET; | st = RET; | pk.a = RET;
pk = .{ .a = 1, .b = RET }; | un = .{ .x = RET }; | ap.* = RET; | RET = 1; | st.a += RET;
pk.b +%= RET; | ap.* -= RET; | arr = RET; | sl = RET; | v4[1] = RET; | v4 = @splat(RET);
at = RET; | _ = RET; | _ = &RET; | var x: S = .{ .a = RET }; _ = &x;
const x: ?S = .{ .a = RET }; _ = x; | if (RET) {} | if (opt(RET)) |v| at = v;
if (fails(RET)) |v| { at = v; } else |_| {} | while (RET) {} | while (opt(RET)) |v| at = v;
while (at < 3) : (at += RET) {} | while (at < 3) : (at += 1) { _ = plain(RET); }
for (RET) |x| at = x; | for (arr[0..RET]) |x| at = x; | for (RET..3) |x| at = @intCast(x);
for (arr, RET) |x, y| at = x + y; | for (arr, 0..) |x, i| { _ = i; _ = two(x, RET); }
switch (RET) { else => {} } | errdefer _ = note(1); _ = plain(RET);
asm volatile ("" : : [x] "r" (RET)); | comptime var n = 0; n = RET;
@setRuntimeSafety(false); _ = arr[RET]; | _ = std.mem.eql(u8, "a", RET);
std.debug.assert(RET); | sl[0..2 :RET] | RET.m(1) | RET(1) | @call(.auto, two, RET)
_ = switch (un) { .x => |v| two(v, RET), .y => 1 }; | &plain(RET) | "abc"[RET]
for (&arr) |*x| { _ = two(x.*, RET); }
const x: u32, var y: u32 = .{ RET, note(1) }; _ = x; _ = &y;
var x: [2]u32 = undefined; x[0], x[RET] = .{ note(1), note(2) };
{ { _ = plain(RET); } } at = 3; | _ = plain(RET); at = 3; | try fails(RET);
nosuspend { _ = plain(RET); } | var f = &plain; _ = &f; _ = f(RET);"#,
        ),
        (
            "5 1 2,1,0",
            r#"two(note(1), RET) | agg(note(1), RET) | inl(note(1), RET) | gen(u32, note(1), RET)
printf("%d %d", note(1), RET) | held(note(1), RET) | @call(.auto, two, .{ note(1), RET })
two(two(note(1), RET), note(2)) | note(1) << RET | note(1) >> RET | (note(1) == 1) and RET
_ = S{ .a = note(1), .b = RET }; | @as(S, .{ .a = note(1), .b = RET })
_ = [2]u32{ note(1), RET }; | @as([2]u32, .{ note(1), RET }) | _ = .{ note(1), RET };
_ = .{ .a = note(1), .b = RET }; | _ = &[2]u32{ note(1), RET };
@as([]const u32, &.{ note(1), RET }) | @as(@Vector(2, u32), .{ note(1), RET })
arr[note(1)..RET] | sl[note(1)..RET] | if (note(1) == 1) RET else note(2)
if (note(1) == 1) RET else RET | two(if (note(1) == 1) RET else RET, note(2))
_ = switch (note(1)) { 1 => RET, else => note(2) };
two(switch (note(1)) { 1 => RET, else => RET }, note(2)) | @min(note(1), RET)
@addWithOverflow(note(1), RET) | @mulWithOverflow(note(1), RET) | @shlWithOverflow(note(1), RET)
@divTrunc(note(1), RET) | @mod(note(1), RET) | @rem(note(1), RET) | @divExact(note(1), RET)
@shlExact(note(1), RET) | @shrExact(note(1), RET)
@cmpxchgStrong(u32, &at, note(1), RET, .seq_cst, .seq_cst)
two(note(1), while (true) { return 5; }) | arr[note(1)] = RET; | sl[note(1)] = RET;
st = .{ .a = note(1), .b = RET }; | arr[note(1)] += RET; | arr = .{ 1, 2, note(1), RET };
const x: u32, const y: u32 = .{ note(1), RET }; _ = x; _ = y;
var x: u32 = 0; x, at = .{ note(1), RET }; | if (note(1) == 1) { return 5; } else { return 6; }
for (note(1)..RET) |x| at = @intCast(x); | switch (note(1)) { 1 => _ = plain(RET), else => {} }
sw: switch (note(1)) { 1 => continue :sw plain(RET), else => {} }
defer _ = note(1); _ = plain(RET); | S.m(.{ .a = note(1), .b = RET }, note(2))
two(note(1), S.m(.{ .a = RET }, note(2))) | inl(plain(note(1)), plain(RET))
inl(inl(note(1), RET), note(2)) | @call(.always_inline, two, .{ note(1), RET })
@call(.auto, held, .{ note(1), RET })
_ = switch (note(1)) { 0...5 => |v| two(v, RET), else => 1 };
(if (note(1) == 1) RET else st).a | (if (note(1) == 1) RET else st).m(note(2))
std.debug.print("{d} {d}", .{ note(1), RET }) | (&arr)[note(1)..][RET] | arr[note(1)..][0..RET]
inline for (.{ 1, 2 }) |x| { _ = two(note(x), RET); }
inline while (true) { _ = two(note(1), RET); } | st = agg(note(1), .{ .b = RET });
st = if (note(1) == 1) RET else .{}; | st = switch (note(1)) { 1 => RET, else => .{} };
arr = if (note(1) == 1) RET else .{ 1, 2, 3, 4 }; | sl[note(1)..][0] = RET;
sl[note(1)..RET][0] = 1; | (if (note(1) == 2) &at else RET).* = note(2);
if (note(1) == 1) { _ = plain(RET); } at = 1; | if (note(1) == 1 and RET) {}
while (note(1) == 1 and RET) {}
switch (note(1)) { 1 => { _ = plain(RET); at = 3; }, else => {} }
{ _ = two(note(1), RET); _ = note(2); } | { @setRuntimeSafety(false); _ = arr[note(1)..RET]; }"#,
        ),
        (
            "5 12 2,1,0",
            r#"@min(note(1), note(2), RET) | agg(note(1), .{ .a = note(2), .b = RET }).a
big(.{ .a = note(1) }, .{ note(2), RET, note(3) }, note(4))
two(note(1), if (note(2) == 2) RET else RET)
@as([2]S, .{ .{ .a = note(1) }, .{ .a = note(2), .b = RET } })
@as([2][2]u32, .{ .{ note(1), note(2) }, .{ RET, note(3) } })
var x: [2]u32 = undefined; x[0], x[note(1)] = .{ note(2), RET };
if (note(1) == 2) _ = plain(RET) else _ = two(note(2), RET);
_ = note(1); _ = two(note(2), RET); _ = note(3);"#,
        ),
        (
            "0 1 2,1,0",
            r#"(note(1) == 2) and RET | (note(1) == 1) or RET | b: { arr[note(1)] = break :b; }
inline for (0..2) |_| { _ = two(note(1), break); } | (opt(note(1)) orelse RET)
(fails(note(1)) catch RET)
lbl: for (0..3) |_| { for (0..3) |_| { _ = two(note(1), break :lbl); } }
b: { errdefer at = note(3); _ = two(note(1), break :b); }"#,
        ),
        (
            "5 101 2,1,0",
            r#"fails(note(101)) catch RET | two(fails(note(101)) catch RET, note(2))
(fails(note(101)) catch |e| two(@intFromError(e), RET))
(fails(note(101)) catch |e| switch (e) { error.Bad => RET })"#,
        ),
        (
            "0 12 2,1,2",
            r#"b: { _ = two(note(1), break :b); } at = note(2);
b: { st = .{ .a = note(1), .b = break :b }; } at = note(2);
(if (note(1) == 1) &at else RET).* = note(2);"#,
        ),
        (
            "0 13 2,1,3",
            r#"for (0..2) |_| { _ = two(note(1), break); } at = note(3);
at = b: { _ = two(note(1), break :b note(3)); };
b: { defer at = note(3); _ = two(note(1), break :b); }"#,
        ),
        (
            "0 12 2,1,0",
            r#"(if (note(1) == 2) RET else st).m(note(2))
while (true) { at = two(note(1), if (note(2) == 2) break else 3); }
sw: switch (note(1)) { 1 => _ = two(note(2), break :sw), else => {} }"#,
        ),
        (
            "0 12 2,2,0",
            r#"st = b: { _ = two(note(1), break :b .{ .a = note(2), .b = 3 }); };
st.a = b: { _ = two(note(1), break :b note(2)); };
st = if (note(1) == 2) RET else .{ .a = note(2) };"#,
        ),
        (
            "0 0 2,1,0",
            r#"b: { _ = plain(break :b); } | while (true) { _ = plain(break); }"#,
        ),
        (
            "0 11 2,1,0",
            r#"for (0..2) |_| { _ = two(note(1), continue); }
inline for (0..2) |_| { _ = two(note(1), continue); }"#,
        ),
        (
            "0 111 2,1,3",
            r#"lbl: while (at < 3) : (at += 1) { while (true) { _ = two(note(1), continue :lbl); } }
lbl: while (at < 3) : (at += 1) { while (true) { arr[note(1)] = continue :lbl; } }"#,
        ),
        (
            "0 12 2,1,9",
            r#"at = b: { if (note(1) == 1) { _ = two(note(2), break :b 9); } break :b 8; };
at = sw: switch (note(1)) { 1 => two(note(2), break :sw 9), else => 4 };"#,
        ),
        (
            "0 1 2,1,4",
            r#"if (note(1) == 2 and RET) {} else at = 4; | if (note(1) == 1 or RET) at = 4;"#,
        ),
        (
            "0 134 2,1,0",
            r#"two(if (note(1) == 2) RET else note(3), note(4))"#,
        ),
        ("2 12 2,1,0", r#"two(note(1), return note(2))"#),
        (
            "5 21 2,1,1",
            r#"{ defer at = note(1); _ = two(note(2), RET); }"#,
        ),
        (
            "0 0 2,1,2",
            r#"while (at < 2) { at += 1; _ = plain(continue); }"#,
        ),
        (
            "0 1 2,1,3",
            r#"at = b: { break :b two(note(1), break :b 3); };"#,
        ),
        (
            "5 1011 2,1,0",
            r#"(fails(note(101)) catch |e| switch (e) { error.Bad => two(note(1), RET) })"#,
        ),
        (
            "5 13 2,1,0",
            r#"while (true) { at = two(note(1), if (note(3) == 2) break else RET); }"#,
        ),
        (
            "0 111 2,1,0",
            r#"lbl: for (0..3) |_| { for (0..3) |_| { _ = two(note(1), continue :lbl); } }"#,
        ),
        (
            "5 143 2,1,3",
            r#"{ defer at = note(3); defer _ = note(4); _ = two(note(1), RET); }"#,
        ),
        (
            "99 13 2,1,3",
            r#"{ errdefer at = note(3); _ = two(note(1), return error.X); }"#,
        ),
        (
            "0 1323 2,1,0",
            r#"for (0..2) |i| { defer _ = note(3); if (i == 0) { _ = two(note(1), continue); } else { _ = plain(note(2)); } }"#,
        ),
        (
            "0 1 2,1,9",
            r#"at = b: { st = .{ .a = note(1), .b = break :b 9 }; };"#,
        ),
        ("0 0 2,1,9", r#"at = b: { arr[break :b 9] = 1; };"#),
        (
            "0 1 2,1,7",
            r#"at = if (note(1) == 1) b: { _ = plain(break :b 7); } else RET;"#,
        ),
        (
            "0 2 2,1,9",
            r#"at = two(b: { _ = plain(break :b 7); }, note(2));"#,
        ),
        (
            "0 0 6,1,0",
            r#"arr = b: { _ = plain(break :b .{ 5, 6, 7, 8 }); };"#,
        ),
        (
            "0 123 2,1,3",
            r#"sw: switch (note(1)) { 1 => { _ = two(note(2), continue :sw 3); }, 3 => at = note(3), else => {} }"#,
        ),
        (
            "0 124 2,1,4",
            r#"sw: switch (note(1)) { 1 => { _ = two(note(2), break :sw); }, else => {} } at = note(4);"#,
        ),
        (
            "0 12 2,1,7",
            r#"at = sw: switch (note(1)) { 1 => two(note(2), continue :sw 7), else => |v| v };"#,
        ),
        (
            "5 2 2,1,0",
            r#"var x: [2]u32 = undefined; x[0], x[1] = .{ note(2), RET };"#,
        ),
        (
            "5 123 3,1,0",
            r#"arr[note(1)], arr[note(2)] = .{ note(3), RET };"#,
        ),
        ("5 1 1,1,0", r#"ap.*, at = .{ note(1), RET };"#),
        (
            "0 1 2,1,1",
            r#"if (note(1) == 2) { _ = plain(RET); } at = 1;"#,
        ),
        ("5 0 2,1,2", r#"while (at < 2 or RET) at += 1;"#),
    ];
    // Those that end the program, or never end.
    let compiled = r#"two(note(1), unreachable) | two(note(1), dead()) | two(dead(), note(1)) | dead() + note(1)
plain(plain(note(1)) + dead()) | plain(@panic("x")) | if (dead()) 1 else 2 | arr[dead()]
_ = S{ .a = note(1), .b = dead() }; | two(note(1), while (true) {}) | defer at = plain(dead());"#;
    let split = |forms: &str| -> Vec<String> {
        (forms.lines().flat_map(|l| l.split(" | ")))
            .map(|form| form.replace("RET", "(return 5)"))
            .map(|form| match form.ends_with([';', '}']) {
                true => form,
                false => format!("_ = {form};"),
            })
            .collect()
    };
    let (mut program, mut calls, mut want) = (String::from(head), String::new(), Vec::new());
    for (result, form) in
        (forms.iter()).flat_map(|(r, f)| split(f).into_iter().map(move |f| (r, f)))
    {
        let i = want.len();
        program += &format!("fn t{i}() anyerror!u32 {{ {form} return 0; }}\n");
        calls += &format!("reset(); show({i}, t{i}() catch 99);\n");
        want.push((format!("{i}: {result}"), form));
    }
    for (i, form) in split(compiled).iter().enumerate() {
        program += &format!("fn c{i}() u32 {{ {form} return 0; }}\n");
        calls += &format!("_ = &c{i};\n");
    }
    program += &format!("pub fn main() void {{\n{calls}}}\n");
    let dir = TempDir::new("badc-cli-zig-ends");
    let src = dir.join("ends.zig");
    std::fs::write(&src, &program).unwrap();
    for level in ["-O0", "-O"] {
        let exe = exe_path(&dir, "ends");
        let mut build = badc();
        build
            .args([level, "--verify-ssa"])
            .arg(&src)
            .arg("-o")
            .arg(&exe);
        let out = build.output().expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{level}: {err}");
        let out = Command::new(&exe).output().expect("run the program");
        let got = String::from_utf8_lossy(&out.stderr);
        for (got, (want, form)) in got.lines().zip(&want) {
            assert_eq!(got, want, "{level}: {form}");
        }
        assert_eq!(got.lines().count(), want.len(), "{level}: {got}");
    }
}

/// What a program prints arrives whole on stdout and stderr, however long it
/// is, and a log message names its level and scope.
#[test]
fn zig_prints_long_texts_and_log_messages() {
    let src = r#"const std = @import("std");
pub fn main() !void {
    const io = std.Io.Threaded.global_single_threaded.io();
    const long: [100000]u8 = @splat('a');
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    try stdout.interface.print("[{s}]\n", .{&long});
    var buffer: [100]u8 = undefined;
    var buffered = std.Io.File.stdout().writer(io, &buffer);
    for (0..30) |i| try buffered.interface.print("{d:0>5}", .{i});
    try buffered.interface.flush();
    std.debug.print("[{s:*>100005}]\n", .{&long});
    std.log.info("{d} of {d}", .{ 1, 2 });
    std.log.scoped(.net).warn("{s}", .{"slow"});
    std.log.err("{t}", .{error.Bad});
    std.log.debug("not in a release", .{});
}
"#;
    let dir = TempDir::new("badc-cli-zig-print");
    let path = dir.join("print.zig");
    std::fs::write(&path, src).unwrap();
    let long = "a".repeat(100000);
    let numbers: String = (0..30).map(|i| format!("{i:05}")).collect();
    for (level, last) in [("-O0", "debug: not in a release\n"), ("-O", "")] {
        let exe = exe_path(&dir, "print");
        let mut build = badc();
        build.arg(level).arg(&path).arg("-o").arg(&exe);
        assert!(build.status().expect("run badc").success());
        let out = Command::new(&exe).output().expect("run the program");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            format!("[{long}]\n{numbers}"),
            "{level}"
        );
        let log = "info: 1 of 2\nwarning(net): slow\nerror: Bad\n";
        let want = format!("[*****{long}]\n{log}{last}");
        assert_eq!(String::from_utf8_lossy(&out.stderr), want, "{level}");
    }
}

/// What the program `src` does with the arguments `args` and the variables
/// `envs`: as an executable at both levels, run by the JIT, and interpreted
/// for this host, Linux, and Windows. `check` also gets the name of the way.
fn in_all_modes(src: &str, args: &[&str], envs: &[(&str, &str)], check: impl Fn(&str, &Output)) {
    let dir = TempDir::new("badc-cli-zig-modes");
    let path = dir.join("program.zig");
    std::fs::write(&path, src).unwrap();
    for level in ["-O0", "-O"] {
        let exe = exe_path(&dir, "program");
        let mut build = badc();
        build.args([level, "--verify-ssa"]);
        let out = build
            .arg(&path)
            .arg("-o")
            .arg(&exe)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{level}: {err}");
        let mut run = Command::new(&exe);
        let out = run.args(args).envs(envs.iter().copied()).output();
        check(level, &out.expect("run the program"));
    }
    for mode in [
        &["--jit"][..],
        &["--interp"],
        &["--interp", "--target=linux-x64"],
        &["--interp", "--target=windows-x64"],
    ] {
        let mut run = badc();
        run.args(mode)
            .arg(&path)
            .args(args)
            .envs(envs.iter().copied());
        check(&mode.join(" "), &run.output().expect("run badc"));
    }
}

/// The program that Zig's language reference begins with, whose `main` gets the
/// state that the start code makes.
#[test]
fn zig_main_prints_through_the_io_of_its_parameter() {
    let src = r#"const std = @import("std");

pub fn main(init: std.process.Init) !void {
    try std.Io.File.stdout().writeStreamingAll(init.io, "Hello, World!\n");
}
"#;
    in_all_modes(src, &[], &[], |mode, out| {
        assert_eq!(out.status.code(), Some(0), "{mode}: {out:?}");
        assert_eq!(out.stdout, b"Hello, World!\n", "{mode}");
        assert_eq!(out.stderr, b"", "{mode}");
    });
}

/// `std.process.Init` has the arguments and the environment as they were given,
/// two allocators, and the streams.
#[test]
fn zig_main_receives_the_state_of_the_process() {
    let args = [
        "a",
        "b c",
        "",
        "q\"uote\\",
        "\\\\\"",
        "tail\\ \\",
        "gr\u{fc}n \u{10437}",
    ];
    let envs = [
        ("GREETING", "hello there"),
        ("EMPTY", ""),
        ("UNICODE", "\u{fc}=\u{10437}"),
    ];
    let shown: String = (args.iter().zip(1..))
        .map(|(arg, i)| format!("{i}: '{arg}' {}\n", arg.len()))
        .collect();
    let total: usize = args.iter().map(|arg| arg.len()).sum();
    let want = format!(
        "Hello, World!\n{shown}true {total} false\n\
         GREETING [hello there]\nEMPTY []\nUNICODE [\u{fc}=\u{10437}]\nABSENT [(none)]\n\
         true false false\ngetAlloc [hello there]\nEnvironmentVariableMissing\n\
         1 changed true false\na=a c=c d=d 3\n4950 499500\n"
    );
    let src = include_str!("cli_zig/process_init.zig");
    in_all_modes(src, &args, &envs, |mode, out| {
        assert_eq!(String::from_utf8_lossy(&out.stderr), "", "{mode}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), want, "{mode}");
        assert_eq!(out.status.code(), Some(args.len() as i32 + 1), "{mode}");
    });
}

/// `Io.random` gives bytes of the system's generator, in any number and in no
/// two calls or runs the same.
#[test]
fn zig_random_bytes_are_those_of_the_system() {
    let src = include_str!("cli_zig/random_bytes.zig");
    let seen = std::cell::RefCell::new(std::collections::HashSet::new());
    for _ in 0..2 {
        in_all_modes(src, &[], &[], |mode, out| {
            assert_eq!(String::from_utf8_lossy(&out.stderr), "", "{mode}");
            assert_eq!(out.status.code(), Some(0), "{mode}");
            let text = String::from_utf8(out.stdout.clone()).unwrap();
            assert_eq!(text.lines().count(), 3, "{mode}: {text}");
            for line in text.lines() {
                let is_new = seen.borrow_mut().insert(line.to_string());
                assert!(is_new, "{mode}: {line} again");
            }
        });
    }
}

/// Each clock of `std.Io` is the one that its name says, with the parts of a second that the
/// system counts.
#[test]
fn zig_clocks_are_those_of_the_system() {
    let src = include_str!("cli_zig/clocks.zig");
    in_all_modes(src, &[], &[], |mode, out| {
        assert_eq!(String::from_utf8_lossy(&out.stderr), "", "{mode}");
        assert_eq!(out.status.code(), Some(0), "{mode}");
        let host = if mode.contains("target") {
            ""
        } else {
            std::env::consts::OS
        };
        common::check_zig_clocks(
            &format!("{host} {mode}"),
            &String::from_utf8_lossy(&out.stdout),
        );
    });
}

/// What `main` returns is the exit status, and an error is reported on the
/// standard error stream with status 1.
#[test]
fn zig_main_ends_the_program_with_what_it_returns() {
    for (main, status, text) in [
        ("() void {}", 0, ""),
        ("() u8 { return 3; }", 3, ""),
        ("() !u8 { return 4; }", 4, ""),
        ("() noreturn { std.process.exit(5); }", 5, ""),
        ("() !void { return error.Bad; }", 1, "error: Bad\n"),
        ("() !u8 { return error.Bad; }", 1, "error: Bad\n"),
        (
            "() error{Bad}!noreturn { return error.Bad; }",
            1,
            "error: Bad\n",
        ),
        ("(_: std.process.Init) void {}", 0, ""),
        ("(_: std.process.Init) u8 { return 6; }", 6, ""),
        (
            "(_: std.process.Init) !void { return error.Bad; }",
            1,
            "error: Bad\n",
        ),
        (
            "(init: std.process.Init.Minimal) u8 { return @intCast(init.args.vector.len % 1); }",
            0,
            "",
        ),
        (
            "(_: std.process.Init.Minimal) !u8 { return error.Bad; }",
            1,
            "error: Bad\n",
        ),
    ] {
        let src = format!("const std = @import(\"std\");\npub fn main{main}\n");
        in_all_modes(&src, &[], &[], |mode, out| {
            let err = String::from_utf8_lossy(&out.stderr);
            assert_eq!(err, text, "{main}: {mode}");
            assert_eq!(out.status.code(), Some(status), "{main}: {mode}");
            assert_eq!(out.stdout, b"", "{main}: {mode}");
        });
    }
}

/// A `main` that the start code cannot call is refused.
#[test]
fn zig_main_has_a_signature_that_the_start_code_can_call() {
    let dir = TempDir::new("badc-cli-zig-main");
    let path = dir.join("main.zig");
    let returns = "expected return type of main to be 'void', '!void', 'noreturn', 'u8', or '!u8'";
    for (main, message) in [
        ("() u32 { return 3; }", returns),
        ("() ?u8 { return 3; }", returns),
        ("() !u32 { return 3; }", returns),
        ("(_: u8) void {}", "error: "),
        (
            "(_: std.process.Init, _: u8) void {}",
            "expected 2 argument(s), found 1",
        ),
    ] {
        let src = format!("const std = @import(\"std\");\npub fn main{main}\n");
        std::fs::write(&path, src).unwrap();
        let out = badc().arg("-fsyntax-only").arg(&path).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(message),
            "{main}: {err}"
        );
    }
}

/// The calls that an error lists are those of the program.
#[test]
fn zig_errors_in_main_do_not_name_the_start_code() {
    let dir = TempDir::new("badc-cli-zig-notes");
    let path = dir.join("notes.zig");
    let src = "const std = @import(\"std\");\n\
               fn check(comptime n: u32) void {\n    if (n > 2) @compileError(\"too big\");\n}\n\
               pub fn main(_: std.process.Init) void {\n    check(3);\n}\n";
    std::fs::write(&path, src).unwrap();
    let out = badc().arg("-fsyntax-only").arg(&path).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("notes.zig:3:16: error: too big"), "{err}");
    assert_eq!(err.matches("called from here").count(), 1, "{err}");
    assert!(!err.contains("start.zig"), "{err}");
}

/// `init.gpa` names what the program has not freed in a debug build, which
/// does not change the exit status; the arena frees what it has given.
#[test]
fn zig_main_reports_the_memory_that_it_has_not_freed() {
    let src = r#"const std = @import("std");
pub fn main(init: std.process.Init) !u8 {
    _ = try init.arena.allocator().alloc(u32, 1000);
    const freed = try init.gpa.alloc(u16, 9);
    _ = try init.gpa.alloc(u32, 7);
    init.gpa.free(freed);
    return 2;
}
"#;
    in_all_modes(src, &[], &[], |mode, out| {
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{mode}: {err}");
        if mode == "-O" {
            return assert_eq!(err, "", "{mode}");
        }
        let lines: Vec<&str> = err.lines().collect();
        assert_eq!(lines.len(), 1, "{mode}: {err}");
        assert!(
            lines[0].starts_with("error(SafeAllocator): leaked [addr: "),
            "{err}"
        );
        assert!(lines[0].contains(", len: 28 (0x1c) align: 4]"), "{err}");
    });
}

/// The start code is written for each system.
#[test]
fn zig_main_with_a_parameter_compiles_for_every_target() {
    let dir = TempDir::new("badc-cli-zig-main-targets");
    let path = dir.join("init.zig");
    std::fs::write(&path, include_str!("cli_zig/process_init.zig")).unwrap();
    for target in [
        "linux-x64",
        "linux-aarch64",
        "macos-aarch64",
        "windows-x64",
        "windows-arm64",
        "wasm32-wasi",
        "wasm64-wasi",
    ] {
        for level in ["-O0", "-O"] {
            let mut build = badc();
            build.args([level, "--verify-ssa", &format!("--target={target}")]);
            let out = build
                .arg(&path)
                .arg("-o")
                .arg(dir.join("init"))
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{target} {level}: {err}");
        }
    }
}

/// `write` may take a part of the bytes: the rest follows. The program has a
/// `write` of its own that takes seven at a time.
#[cfg(unix)]
#[test]
fn zig_prints_on_after_a_short_write() {
    let src = r#"const std = @import("std");
const Part = extern struct { base: [*]const u8, len: usize };
extern fn writev(fd: c_int, parts: *const Part, n: c_int) isize;
export fn write(fd: c_int, bytes: [*]const u8, n: usize) isize {
    return writev(fd, &.{ .base = bytes, .len = @min(n, 7) }, 1);
}
pub fn main() void {
    std.debug.print("{s} and {d}\n", .{ "a text of more than seven bytes", 12345678 });
}
"#;
    let dir = TempDir::new("badc-cli-zig-short");
    let path = dir.join("short.zig");
    std::fs::write(&path, src).unwrap();
    let exe = exe_path(&dir, "short");
    assert!(
        badc()
            .arg(&path)
            .arg("-o")
            .arg(&exe)
            .status()
            .expect("run badc")
            .success()
    );
    let out = Command::new(&exe).output().expect("run the program");
    let want = "a text of more than seven bytes and 12345678\n";
    assert_eq!(String::from_utf8_lossy(&out.stderr), want);
}

#[test]
fn zig_native_exe_o0_and_opt() {
    let dir = TempDir::new("badc-cli-zig-native");
    let src = dir.join("prog.zig");
    std::fs::write(
        &src,
        r#"
const std = @import("std");

const CalcErr = error{Negative};

fn checkedDouble(x: i32) CalcErr!i32 {
    if (x < 0) return error.Negative;
    return x * 2;
}

pub fn main() u8 {
    const a = checkedDouble(20) catch 0;
    const b = checkedDouble(-5) catch 2;
    var buf: [32]u8 = undefined;
    const s = std.fmt.bufPrint(&buf, "sum={}", .{a + b}) catch "";
    return @intCast(a + b + @as(i32, @intCast(s.len)));
}
"#,
    )
    .unwrap();

    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("prog_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );

        let run = Command::new(&bin).output().unwrap();
        // a=40, b=2, s="sum=42" (len 6) => 48
        assert_eq!(
            run.status.code(),
            Some(48),
            "unexpected exit status ({tag}), stdout={}, stderr={}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

/// A Zig error prints as every diagnostic does: its column, its code and
/// name, the source line with the span marked, and each note likewise.
#[test]
fn zig_diagnostics_carry_column_code_and_notes() {
    let dir = TempDir::new("badc-cli-zig-record");
    let src = dir.join("n.zig");
    std::fs::write(
        &src,
        "fn f() u8 {\n    return nope;\n}\npub fn main() u8 {\n    return f();\n}\n",
    )
    .unwrap();
    let out = badc().arg("-fsyntax-only").arg(&src).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n");
    let at = |line: u32, col: u32| format!("{}:{line}:{col}: ", src.display());
    let want = [
        format!(
            "{}error: undeclared identifier `nope` [B2021] [invalid-declaration]",
            at(2, 12)
        ),
        "    return nope;".to_string(),
        "           ^~~~".to_string(),
    ];
    let got: Vec<&str> = stderr.lines().take(3).collect();
    assert_eq!(got, want, "{stderr}");
    assert_eq!(out.status.code(), Some(1), "{stderr}");
}

/// The driver bounds nested comptime calls by the stack it reserved, as it
/// bounds C expression depth: a recursion 1500 calls deep is evaluated, and
/// one with no base case ends in a diagnostic, not a stack overflow.
#[test]
fn zig_comptime_nesting_is_bounded_by_the_driver_stack() {
    let dir = TempDir::new("badc-cli-zig-depth");
    let deep = dir.join("deep.zig");
    std::fs::write(
        &deep,
        "fn F(comptime n: usize) usize {\n    return if (n == 0) 0 else 1 + F(n - 1);\n}\npub fn main() u8 {\n    @setEvalBranchQuota(100000);\n    return @intCast(comptime F(1500) - 1400);\n}\n",
    )
    .unwrap();
    let bin = exe_path(&dir, "deep");
    let out = badc().arg(&deep).arg("-o").arg(&bin).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(100));
    let endless = dir.join("endless.zig");
    std::fs::write(
        &endless,
        "fn Foo(comptime T: type) Foo(T) {\n    return struct { x: T };\n}\npub fn main() void {\n    const t = Foo(u32){ .x = 1 };\n    _ = t;\n}\n",
    )
    .unwrap();
    let out = badc()
        .arg(&endless)
        .arg("-o")
        .arg(exe_path(&dir, "endless"))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("comptime calls nest deeper than"),
        "{stderr}"
    );
}

#[test]
fn zig_interp_and_jit() {
    let dir = TempDir::new("badc-cli-zig-jit");
    let src = dir.join("calc.zig");
    std::fs::write(
        &src,
        r#"
fn fib(n: u32) u32 {
    if (n <= 1) return n;
    return fib(n - 1) + fib(n - 2);
}

pub fn main() u8 {
    return @intCast(fib(9));
}
"#,
    )
    .unwrap();

    let interp = badc().arg("--interp").arg(&src).output().unwrap();
    assert_eq!(
        interp.status.code(),
        Some(34),
        "interp failed: {}",
        String::from_utf8_lossy(&interp.stderr)
    );

    let jit = badc()
        .args(["--jit", "-O", "--verify-ssa"])
        .arg(&src)
        .output()
        .unwrap();
    assert_eq!(
        jit.status.code(),
        Some(34),
        "jit failed: {}",
        String::from_utf8_lossy(&jit.stderr)
    );
}

#[test]
fn zig_test_reports_failures_across_the_whole_suite() {
    let dir = TempDir::new("badc-cli-zig-test-errors");
    let src = dir.join("suite.zig");
    let cases: String = (0..40)
        .map(|i| format!("test \"case {i}\" {{ @compileError(\"case_{i}_failed\"); }}\n"))
        .collect();
    std::fs::write(&src, cases).unwrap();
    let out = badc()
        .arg("--zig-test")
        .arg(&src)
        .arg("-o")
        .arg(exe_path(&dir, "suite"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    for i in 0..40 {
        assert!(stderr.contains(&format!("case_{i}_failed")), "{stderr}");
    }
}

#[test]
fn zig_test_runner_and_filter() {
    let dir = TempDir::new("badc-cli-zig-test");
    let src = dir.join("suite.zig");
    std::fs::write(
        &src,
        r#"
const std = @import("std");

test "alpha math" {
    try std.testing.expectEqual(@as(u32, 42), 20 + 22);
}

test "beta strings" {
    try std.testing.expectEqualStrings("hello", "he" ++ "llo");
}

test "gamma failing" {
    try std.testing.expectEqual(@as(u32, 1), 2);
}

test "delta skipped" {
    if (std.testing.expectEqual(@as(u32, 1), 1)) |_| return error.SkipZigTest else |e| return e;
}
"#,
    )
    .unwrap();

    // Filter to passing tests only.
    let bin = exe_path(&dir, "suite_pass");
    let out = badc()
        .args([
            "--zig-test",
            "--zig-test-filter=alpha",
            "-O",
            "--verify-ssa",
        ])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "compile failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("[PASS] alpha math"), "stdout={stdout:?}");
    assert!(
        stdout.contains("zig tests: 1/1 passed"),
        "stdout={stdout:?}"
    );

    // Filter to failing test: runner must report failure and exit non-zero.
    let bin_fail = exe_path(&dir, "suite_fail");
    let out = badc()
        .args(["--zig-test", "--zig-test-filter=gamma"])
        .arg(&src)
        .arg("-o")
        .arg(&bin_fail)
        .output()
        .unwrap();
    assert!(out.status.success());
    let run = Command::new(&bin_fail).output().unwrap();
    assert_ne!(run.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("[FAIL] gamma failing"), "stdout={stdout:?}");
    assert!(
        stdout.contains("zig tests: 0/1 passed"),
        "stdout={stdout:?}"
    );

    // error.SkipZigTest is neither a pass nor a failure.
    let bin_skip = exe_path(&dir, "suite_skip");
    let out = badc()
        .args(["--zig-test", "--zig-test-filter=a"])
        .arg(&src)
        .arg("-o")
        .arg(&bin_skip)
        .output()
        .unwrap();
    assert!(out.status.success());
    let run = Command::new(&bin_skip).output().unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("[SKIP] delta skipped"), "stdout={stdout:?}");
    assert!(
        stdout.contains("zig tests: 2/3 passed, 1 skipped"),
        "stdout={stdout:?}"
    );
}

/// `--zig-test-runner` makes the runner the root module, and its `main`
/// runs the user's tests through `builtin.test_functions`, under the names
/// Zig gives them.
#[test]
fn zig_test_runner_flag_roots_the_build_at_the_runner() {
    let dir = TempDir::new("badc-cli-zig-test-runner");
    let src = dir.join("suite.zig");
    std::fs::write(&src, "test \"ok\" {}\ntest \"bad\" { return error.Bad; }\n").unwrap();
    let runner = dir.join("runner.zig");
    std::fs::write(
        &runner,
        r#"
const std = @import("std");
const builtin = @import("builtin");
pub fn main() u8 {
    var rc: u8 = 0;
    for (builtin.test_functions) |t| {
        std.debug.print("{s}\n", .{t.name});
        t.func() catch {
            rc += 10;
        };
        rc += 1;
    }
    return rc;
}
"#,
    )
    .unwrap();
    let bin = exe_path(&dir, "suite");
    let out = badc()
        .arg("--zig-test")
        .arg(format!("--zig-test-runner={}", runner.display()))
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "compile failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(12));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(stderr, "suite.test.ok\nsuite.test.bad\n");
}

/// Each module has its own imports, as Zig 0.17.1 gives each its own
/// dependency table: a module's dependency is not visible from another
/// module, comes before a file of the same name beside the importing file,
/// and a file reached from two modules is an error.
#[test]
fn zig_modules_have_their_own_imports() {
    let dir = TempDir::new("badc-cli-zig-modules");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    let files = [
        (
            "main.zig",
            "const types = @import(\"types.zig\");\nconst lib = @import(\"lib\");\n\
             pub fn main() u8 {\n    return types.local + lib.value();\n}\n",
        ),
        ("types.zig", "pub const local: u8 = 5;\n"),
        (
            "lib/root.zig",
            "const types = @import(\"types.zig\");\n\
             pub fn value() u8 {\n    return types.lib_value;\n}\n",
        ),
        ("lib/types.zig", "pub const lib_value: u8 = 99;\n"),
        ("lib/types_mod.zig", "pub const lib_value: u8 = 37;\n"),
        (
            "other.zig",
            "const types = @import(\"lib_types\");\npub fn main() u8 {\n    return types.lib_value;\n}\n",
        ),
        (
            "both.zig",
            "const m = @import(\"types\");\nconst t = @import(\"types.zig\");\n\
             pub fn main() u8 {\n    return t.local + m.local;\n}\n",
        ),
        (
            "both_later.zig",
            "const t = @import(\"types.zig\");\nconst m = @import(\"types\");\n\
             pub fn main() u8 {\n    return t.local + m.local;\n}\n",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let path = |name: &str| dir.join(name).display().to_string();
    let lib_flags = [
        format!("--zig-dep=lib={}", path("lib/root.zig")),
        format!("--zig-module=lib={}", path("lib/root.zig")),
        format!("--zig-dep=types.zig={}", path("lib/types_mod.zig")),
        format!("--zig-dep=lib_types={}", path("lib/types_mod.zig")),
    ];
    let bin = exe_path(&dir, "modules");
    let out = badc()
        .args(["--zig-no-stdlib"])
        .args(&lib_flags)
        .arg(path("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));

    let types_dep = [format!("--zig-dep=types={}", path("types.zig"))];
    for (root, flags, want) in [
        (
            "other.zig",
            &lib_flags[..],
            "no module named 'lib_types' available within module 'root'",
        ),
        (
            "both.zig",
            &types_dep[..],
            "file exists in modules 'types' and 'root'",
        ),
        (
            "both_later.zig",
            &types_dep[..],
            "file exists in modules 'root' and 'types'",
        ),
    ] {
        let out = badc()
            .args(["--zig-no-stdlib", "--interp"])
            .args(flags)
            .arg(path(root))
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && err.contains(want), "{root}: {err}");
    }
}

/// `@embedFile` of a dependency's name takes its root file, whatever the
/// file holds; a dependency no file imports is not read as Zig.
#[test]
fn embed_file_takes_the_root_file_of_a_dependency() {
    let dir = TempDir::new("badc-cli-zig-embed-dep");
    let path = |name: &str| dir.join(name).display().to_string();
    std::fs::write(dir.join("glyphs.ttf"), [0xffu8, 0, 7, 40]).unwrap();
    std::fs::write(dir.join("notes.txt"), "not zig {").unwrap();
    std::fs::write(
        dir.join("main.zig"),
        r#"
const glyphs = @embedFile("glyphs");
fn asset(comptime name: []const u8) []const u8 {
    return @embedFile("gly" ++ name);
}
pub fn main() u8 {
    if (glyphs[0] != 0xff or glyphs.len != 4 or glyphs[4] != 0) return 1;
    if (@embedFile("notes.txt").len != 9) return 2;
    return asset("phs")[3] + glyphs[2] - 5;
}
"#,
    )
    .unwrap();
    let out = badc()
        .args(["--zig-no-stdlib", "--interp"])
        .arg(format!("--zig-dep=glyphs={}", path("glyphs.ttf")))
        .arg(format!("--zig-dep=notes={}", path("notes.txt")))
        .arg(dir.join("main.zig"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(42), "{err}");
}

#[test]
fn zig_deps_modes_and_no_stdlib() {
    let dir = TempDir::new("badc-cli-zig-deps");
    let helper = dir.join("helper.zig");
    let dep = dir.join("ext_mod.zig");
    let main_src = dir.join("main.zig");

    std::fs::write(
        &helper,
        r#"
pub fn scale(x: u32) u32 {
    return x * 3;
}
"#,
    )
    .unwrap();

    std::fs::write(
        &dep,
        r#"
pub const OFFSET: u32 = 12;
"#,
    )
    .unwrap();

    std::fs::write(
        &main_src,
        r#"
const builtin = @import("builtin");
const helper = @import("helper.zig");
const ext = @import("ext");

pub fn main() u8 {
    const bonus: u32 = if (builtin.mode == .fast) 1 else 0;
    return @intCast(helper.scale(10) + ext.OFFSET + bonus);
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "deps_app");
    let dep_flag = format!("--zig-dep=ext={}", dep.display());
    let out = badc()
        .args([
            "--zig-no-stdlib",
            "--zig-mode=ReleaseFast",
            "-O",
            "--verify-ssa",
        ])
        .arg(&dep_flag)
        .arg(&main_src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "deps build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    // 10*3 + 12 + 1 = 43
    assert_eq!(run.status.code(), Some(43));

    // An explicit mode stands under -O; without one, -O builds ReleaseFast.
    for (mode, want) in [(Some("--zig-mode=debug"), 42), (None, 43)] {
        let out = badc()
            .args(["--zig-no-stdlib", "-O", "--interp"])
            .args(mode)
            .arg(&dep_flag)
            .arg(&main_src)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(want),
            "{mode:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// A Debug build writes Zig's panic message to standard error and
/// aborts; a ReleaseFast build wraps, and is not run where reaching the
/// check is undefined there.
#[test]
fn zig_safety_panic_goes_to_stderr() {
    let dir = TempDir::new("badc-cli-zig-panic");
    let programs = [
        (
            "overflow",
            "pub fn main() u8 {\n    var x: u8 = 255;\n    x += 1;\n    return x;\n}\n",
            "panic: integer overflow\n",
            true,
        ),
        (
            "bounds",
            "pub fn main() u8 {\n    var buf: [16]u8 = @splat(0);\n    var i: usize = 7;\n    _ = &i;\n    const s: []u8 = buf[0..5];\n    return s[i];\n}\n",
            "panic: index out of bounds: index 7, len 5\n",
            true,
        ),
        (
            "union",
            "const U = union(enum) { alpha: u8, beta: u16 };\nfn f(u: U) u8 {\n    return switch (u) {\n        .alpha => 0,\n        .beta => u.alpha,\n    };\n}\npub fn main() u8 {\n    return f(.{ .alpha = 0 }) + f(.{ .beta = 0 });\n}\n",
            "panic: access of union field 'alpha' while field 'beta' is active\n",
            true,
        ),
        (
            "sparse_union",
            "const E = enum(u64) { a = 0, b = 1 << 60 };\n\
             const U = union(E) { a: u32, b: u32 };\n\
             var u: U = .{ .a = 1 };\n\
             pub fn main() void { const p = &u; p.b += 1; }\n",
            "panic: access of union field 'b' while field 'a' is active\n",
            false,
        ),
        (
            "wide_union",
            "const E = enum(u257) { a = 0, b = 1, c = 1 << 256 };\n\
             const U = union(E) { a: u32, b: u32, c: u32 };\n\
             var u: U = .{ .c = 1 };\n\
             pub fn main() void { const p = &u; p.b += 1; }\n",
            "panic: access of union field 'b' while field 'c' is active\n",
            false,
        ),
        (
            "catch",
            "fn g(k: u8) error{Boom}!u8 {\n    return if (k == 1) error.Boom else k;\n}\npub fn main() u8 {\n    return g(1) catch unreachable;\n}\n",
            "panic: attempt to unwrap error: Boom\n",
            false,
        ),
        (
            "sentinel",
            "var buf: [4]i8 = .{ 3, -1, -5, 0 };\npub fn main() u8 {\n    var k: usize = 2;\n    _ = &k;\n    const s: [:-1]i8 = buf[0..k :-1];\n    return @intCast(s[0] - 3);\n}\n",
            "panic: sentinel mismatch: expected -1, found -5\n",
            true,
        ),
    ];
    for (name, text, message, fast) in programs {
        let src = dir.join(format!("{name}.zig"));
        std::fs::write(&src, text).unwrap();
        let modes = [("debug", true), ("release-fast", false)];
        for (mode, panics) in modes.into_iter().take(1 + usize::from(fast)) {
            let bin = exe_path(&dir, &format!("{name}_{mode}"));
            let out = badc()
                .arg(format!("--zig-mode={mode}"))
                .arg(&src)
                .arg("-o")
                .arg(&bin)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let run = Command::new(&bin).output().unwrap();
            let stderr = String::from_utf8_lossy(&run.stderr);
            assert_eq!(
                run.status.success(),
                !panics,
                "{name} {mode}: {:?} {stderr}",
                run.status
            );
            let want = if panics { message } else { "" };
            assert_eq!(stderr, want, "{name} {mode}");
        }
    }
}

/// A failed sentinel check prints every digit, even for non-word widths
/// and a signed minimum whose magnitude does not fit in the signed type.
#[test]
fn zig_wide_sentinel_mismatches_print_both_values() {
    let dir = TempDir::new("badc-cli-zig-wide-sentinel");
    let high = "115792089237316195423570985008687907853269984665640564039457584007913129639936";
    for (ty, expected, found) in [
        ("u100", "0", "18446744073709551616"),
        ("i128", "-5", "-170141183460469231731687303715884105728"),
        ("u128", "340282366920938463463374607431768211455", "0"),
        ("u257", high, "7"),
        ("u257", "1", high),
    ] {
        let src = dir.join("sentinel.zig");
        std::fs::write(
            &src,
            format!(
                "var buf = [_]{ty}{{ 1, {found} }};\n\
                 pub fn main() void {{\n\
                     var n: usize = 1; _ = &n;\n\
                     const s: [:{expected}]{ty} = buf[0..n :{expected}]; _ = s;\n\
                 }}\n"
            ),
        )
        .unwrap();
        let bin = exe_path(&dir, "sentinel");
        let out = badc()
            .args(["--zig-mode=debug", "-O", "--verify-ssa"])
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{ty}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert!(!run.status.success(), "{ty}");
        assert_eq!(
            String::from_utf8_lossy(&run.stderr),
            format!("panic: sentinel mismatch: expected {expected}, found {found}\n"),
            "{ty}"
        );
    }
}

/// A shift amount that does not fit `Log2Int` of the shifted type, in
/// a compound assignment or an operator, panics in a Debug build at -O0
/// and at -O.
#[test]
fn a_shift_amount_that_does_not_fit_its_type_panics() {
    let dir = TempDir::new("badc-cli-zig-shift");
    for (name, shift) in [
        ("compound", "x <<= @intCast(rt);"),
        ("binary", "x = x >> @intCast(rt);"),
    ] {
        let src = dir.join(format!("{name}.zig"));
        let text = format!(
            "var rt: u32 = 40;\npub fn main() u8 {{\n    var x: u32 = 1;\n    {shift}\n    return @truncate(x);\n}}\n"
        );
        std::fs::write(&src, text).unwrap();
        for opt in ["-O0", "-O"] {
            let bin = exe_path(&dir, &format!("{name}{opt}"));
            let out = badc()
                .args(["--zig-mode=debug", opt])
                .arg(&src)
                .arg("-o")
                .arg(&bin)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let run = Command::new(&bin).output().unwrap();
            let stderr = String::from_utf8_lossy(&run.stderr);
            assert!(!run.status.success(), "{name} {opt}: {:?}", run.status);
            assert_eq!(
                stderr, "panic: integer does not fit in destination type\n",
                "{name} {opt}"
            );
        }
    }
}

/// `@trap` executes the target's trap instruction, `ud2` or `brk`, which
/// ends the program with SIGILL or SIGTRAP, or with an exception status on
/// Windows, where `abort` exits with 3.
#[test]
fn zig_trap_executes_a_trap_instruction() {
    let dir = TempDir::new("badc-cli-zig-trap");
    let src = dir.join("trap.zig");
    let text = "fn get(k: u8) u8 {\n    return k;\n}\npub fn main() u8 {\n    if (get(1) == 1) @trap();\n    return 5;\n}\n";
    std::fs::write(&src, text).unwrap();
    let bin = exe_path(&dir, "trap");
    let out = badc().arg(&src).arg("-o").arg(&bin).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert!(
            matches!(run.status.signal(), Some(4 | 5)),
            "{:?}",
            run.status
        );
    }
    #[cfg(windows)]
    {
        let code = run.status.code().map(|c| c as u32);
        assert!(code.is_some_and(|c| c >= 0x8000_0000), "{:?}", run.status);
    }
}

/// Keep 24 results live across setjmp. The calls between setjmp and
/// longjmp must leave the spill slots holding the first 24 values intact.
#[cfg(unix)]
#[test]
fn zig_preserves_live_values_across_longjmp() {
    use std::fmt::Write;

    let dir = TempDir::new("badc-zig-longjmp");
    let zig = dir.join("spill.zig");
    let c = dir.join("driver.c");
    let mut source = String::from(
        "extern fn supply(i: c_int) c_int;\n\
         extern fn consume(i: c_int) void;\n\
         extern fn setjmp(env: *anyopaque) c_int;\n\
         extern fn longjmp(env: *anyopaque, n: c_int) noreturn;\n\
         export fn spill_check(env: *anyopaque) c_int {\n",
    );
    let values = |prefix: &str, start: i32, source: &mut String| {
        let mut names = Vec::new();
        for i in 0..24 {
            let name = format!("{prefix}{i}");
            writeln!(source, "const {name} = supply({});", start + i).unwrap();
            names.push(name);
        }
        names.join(" + ")
    };
    let before = values("v", 0, &mut source);
    source.push_str("if (setjmp(env) == 0) {\n");
    let after = values("t", 1000, &mut source);
    writeln!(
        source,
        "consume({after}); longjmp(env, 1); }} return {before}; }}"
    )
    .unwrap();
    std::fs::write(&zig, source).unwrap();
    std::fs::write(
        &c,
        r#"
#include <setjmp.h>
extern int spill_check(void *);
static volatile int consumed;
int supply(int n) { return 3*n + 7; }
void consume(int n) { consumed = n; }
int main(void) {
    jmp_buf env;
    int sum = spill_check(env);
    // Sum 3*n+7 over 0..23 and over 1000..1023.
    return sum != 996 || consumed != 72996;
}
"#,
    )
    .unwrap();
    for (tag, flags) in [("plain", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let exe = exe_path(&dir, tag);
        let build = badc()
            .args(flags)
            .arg(&zig)
            .arg(&c)
            .arg("-o")
            .arg(&exe)
            .output()
            .expect("build Zig and C");
        assert!(
            build.status.success(),
            "{tag}: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        assert_eq!(Command::new(exe).status().unwrap().code(), Some(0), "{tag}");
    }
}

#[test]
fn zig_mixed_with_c() {
    let dir = TempDir::new("badc-cli-zig-c-mix");
    let zig_src = dir.join("math.zig");
    let c_src = dir.join("driver.c");

    std::fs::write(
        &zig_src,
        r#"
extern fn c_bias() i32;

export fn zig_compute(a: i32, b: i32) i32 {
    return a * b + c_bias();
}
"#,
    )
    .unwrap();

    std::fs::write(
        &c_src,
        r#"
extern int zig_compute(int a, int b);

int c_bias(void) {
    return 7;
}

int main(void) {
    return zig_compute(5, 7);
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "mixed");
    let out = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&zig_src)
        .arg(&c_src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mixed C+Zig build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

/// A `c_longdouble` crosses calls to and from C as C's `long double`, alone
/// and as a member of a structure passed by value.
#[test]
fn zig_c_longdouble_crosses_calls_as_long_double() {
    let dir = TempDir::new("badc-cli-zig-long-double");
    let zig_src = dir.join("ld.zig");
    let c_src = dir.join("ld.c");
    std::fs::write(
        &zig_src,
        r#"
const LD = extern struct { v: c_longdouble, tag: c_int };
extern fn c_scale(x: c_longdouble, k: c_int) c_longdouble;
extern fn c_field(s: LD) c_longdouble;
export fn zig_add(a: c_longdouble, b: c_longdouble) c_longdouble {
    return a + b;
}
export fn zig_check() c_int {
    if (c_scale(1.5, 4) != 6) return 1;
    if (c_field(.{ .v = 0.5, .tag = 3 }) != 3.5) return 2;
    if (@sizeOf(LD) != @sizeOf(c_longdouble) * 2) return 3;
    return 0;
}
"#,
    )
    .unwrap();
    std::fs::write(
        &c_src,
        r#"
struct LD { long double v; int tag; };
long double zig_add(long double a, long double b);
int zig_check(void);
long double c_scale(long double x, int k) { return x * k; }
long double c_field(struct LD s) { return s.v + s.tag; }
int main(void) {
    if (zig_add(1.25L, 2.5L) != 3.75L) return 1;
    if (sizeof(struct LD) != 2 * sizeof(long double)) return 2;
    return zig_check() ? 3 : 42;
}
"#,
    )
    .unwrap();
    let bin = exe_path(&dir, "ld");
    let out = badc()
        .args(["-O", "--verify-ssa"])
        .arg(&zig_src)
        .arg(&c_src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "C + Zig build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

#[test]
fn zig_syntax_only_and_diagnostics() {
    let dir = TempDir::new("badc-cli-zig-diag");
    let ok_src = dir.join("ok.zig");
    let bad_src = dir.join("bad.zig");

    std::fs::write(&ok_src, "pub fn main() u8 { return 0; }\n").unwrap();
    std::fs::write(
        &bad_src,
        "pub fn main() u8 {\n    return missing_symbol;\n}\n",
    )
    .unwrap();

    let ok = badc().arg("-fsyntax-only").arg(&ok_src).output().unwrap();
    assert!(
        ok.status.success(),
        "-fsyntax-only failed on valid file: {}",
        String::from_utf8_lossy(&ok.stderr)
    );

    let bad = badc().arg("-fsyntax-only").arg(&bad_src).output().unwrap();
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("missing_symbol") && stderr.contains("bad.zig:2:"),
        "expected rich diagnostic with file/line, got:\n{stderr}"
    );
}

#[test]
fn zig_object_asm_dwarf_archive_shared_and_cross_targets() {
    let dir = TempDir::new("badc-cli-zig-artifacts");
    let src = dir.join("lib.zig");
    std::fs::write(
        &src,
        r#"
const Point = extern struct { x: i64, y: i64 };

export fn zig_dot(a: Point, b: Point) i64 {
    return a.x * b.x + a.y * b.y;
}
"#,
    )
    .unwrap();

    // Host -c with -g (DWARF) and -S assembly.
    let obj = dir.join("lib.o");
    let out = badc()
        .args(["-c", "-g", "-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&obj)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "-c -g failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::fs::metadata(&obj).unwrap().len() > 0);

    let asm = dir.join("lib.s");
    let out = badc()
        .args(["-S", "-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&asm)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "-S failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let asm_txt = std::fs::read_to_string(&asm).unwrap();
    assert!(asm_txt.contains("zig_dot"), "assembly missing zig_dot");

    // Static archive (--ar) and shared library (--shared).
    let ar = dir.join("libzig.a");
    let out = badc()
        .args(["--ar", "-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&ar)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "--ar failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::fs::metadata(&ar).unwrap().len() > 8);

    let shared = dir.join("libzig.dylib");
    let out = badc()
        .args(["--shared", "-O", "--verify-ssa"])
        .arg(&src)
        .arg("-o")
        .arg(&shared)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "--shared failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::fs::metadata(&shared).unwrap().len() > 0);

    // Cross-target -c and -S across all 5 supported targets.
    for target in [
        "macos-aarch64",
        "linux-aarch64",
        "linux-x64",
        "windows-x64",
        "windows-aarch64",
    ] {
        let tobj = dir.join(format!("lib_{target}.o"));
        let out = badc()
            .args(["-c", "-O", "--verify-ssa", "--target", target])
            .arg(&src)
            .arg("-o")
            .arg(&tobj)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "cross-target -c failed for {target}:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(std::fs::metadata(&tobj).unwrap().len() > 0);

        let tasm = dir.join(format!("lib_{target}.s"));
        let out = badc()
            .args(["-S", "-O", "--verify-ssa", "--target", target])
            .arg(&src)
            .arg("-o")
            .arg(&tasm)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "cross-target -S failed for {target}:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(std::fs::metadata(&tasm).unwrap().len() > 0);
    }
}

/// The jump that the last call becomes with `-O` has the line of the call. Of a call that is
/// replaced with the body of a function, that is the line in the caller.
#[test]
fn zig_tail_calls_have_their_own_lines() {
    let dir = TempDir::new("badc-cli-zig-tail");
    let source = dir.join("a.zig");
    let text = "extern fn puts(s: [*:0]const u8) c_int;
fn show(s: [*:0]const u8) void {
    _ = puts(s);
}
export fn f() void {
    show(\"x\");
    show(\"y\");
}
";
    std::fs::write(&source, text).unwrap();
    for target in ["linux-x64", "linux-aarch64", "windows-x64"] {
        let out = badc()
            .args(["-q", "-O", "-g", "-S", "-o", "-", "--target", target])
            .arg(&source)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let lines = text.lines().filter_map(|l| l.split_once("a.zig:"));
        let lines: Vec<_> = lines.map(|(_, line)| line).collect();
        assert_eq!(lines, ["6", "7"], "{target}: {text}");
    }
}

/// A build has one root source; `-c -o` does not merge C and Zig inputs;
/// `@embedFile` reads the file beside the module that embeds it, named by a
/// literal or by a comptime-known value, and a missing one is an error; a diagnostic in the bundled `std` shows its
/// line there.
/// `@import` of a ZON file is its expression coerced to the result type,
/// as Zig's `LowerZon`: a struct takes its fields and their defaults, and a
/// list with a slice result type is a slice; with no result type the value
/// keeps its literal types.
#[test]
fn zig_zon_import_is_its_value_coerced_to_the_result_type() {
    let dir = TempDir::new("badc-cli-zig-zon");
    std::fs::write(
        dir.join("data.zon"),
        r#".{
    .name = "badc",
    .kind = .beta,
    .count = 3,
    .ratio = 0.5,
    .tags = .{ "a", "bc" },
    .pairs = .{ .{ 1, "x" }, .{ 2, "yz" } },
    .none = null,
    .empty = .{},
}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("list.zon"),
        r#".{ 1, 2, 3 }
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("anon.zon"),
        r#".{ .a = 10, .b = .{ 1, 2 } }
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("main.zig"),
        r#"const Kind = enum { alpha, beta };
const Config = struct {
    name: []const u8,
    kind: Kind,
    count: u8,
    ratio: f32,
    tags: []const []const u8,
    pairs: []const struct { u8, []const u8 },
    none: ?u8,
    empty: []const u16,
    extra: u8 = 7,
};
const cfg: Config = @import("data.zon");
const list: []const u8 = @import("list.zon");
const anon = @import("anon.zon");
pub fn main() u8 {
    var n: usize = cfg.name.len + @intFromEnum(cfg.kind) + cfg.count;
    for (cfg.tags) |t| n += t.len;
    n += cfg.pairs[1][0] + cfg.pairs[1][1].len;
    if (cfg.none == null) n += 1;
    n += cfg.empty.len + cfg.extra;
    for (list) |v| n += v;
    n += anon.a + anon.b[1];
    n += @intFromFloat(cfg.ratio * 2);
    return @intCast(n);
}
"#,
    )
    .unwrap();
    let run = badc()
        .arg("--interp")
        .arg(dir.join("main.zig"))
        .output()
        .unwrap();
    assert_eq!(
        run.status.code(),
        Some(42),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn zig_std_reports_an_older_library_at_the_supplied_path() {
    let dir = TempDir::new("badc-zig-old-std");
    let root = dir.join("root.zig");
    let std_dir = dir.join("std");
    std::fs::create_dir(&std_dir).unwrap();
    let lib = std_dir.join("std.zig");
    std::fs::write(&lib, "pub const debug = struct {};\n").unwrap();
    std::fs::write(&root, "export fn demo() void {}\n").unwrap();
    let build = |path: &std::path::Path| {
        badc()
            .arg("--zig-std")
            .arg(path)
            .arg("-c")
            .arg(&root)
            .arg("-o")
            .arg(dir.join("demo.o"))
            .output()
            .unwrap()
    };
    for path in [&std_dir, &lib] {
        let out = build(path);
        let msg = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{msg}");
        assert!(
            msg.contains(&format!("--zig-std `{}`", path.display())),
            "{msg}"
        );
        assert!(
            msg.contains("lang.zig") && msg.contains("Zig 0.17.1"),
            "{msg}"
        );
        assert!(!msg.contains("<builtin>"), "{msg}");
    }
    std::fs::write(std_dir.join("lang.zig"), "").unwrap();
    let out = build(&std_dir);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The locals of a library that `--zig-std` gives are checked as those of a
/// program are.
#[test]
fn zig_std_checks_the_supplied_library() {
    let dir = TempDir::new("badc-zig-checked-std");
    let std_dir = dir.join("std");
    std::fs::create_dir(&std_dir).unwrap();
    std::fs::write(std_dir.join("lang.zig"), "").unwrap();
    std::fs::write(
        std_dir.join("std.zig"),
        "pub fn f() void {\n    const unused = 1;\n}\n",
    )
    .unwrap();
    let root = dir.join("root.zig");
    std::fs::write(&root, "export fn demo() void {}\n").unwrap();
    let out = badc()
        .arg("--zig-std")
        .arg(&std_dir)
        .arg("-fsyntax-only")
        .arg(&root)
        .output()
        .unwrap();
    let msg = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{msg}");
    assert!(
        msg.contains("std.zig:2:11: error: unused local constant"),
        "{msg}"
    );
}

#[test]
fn zig_driver_rules() {
    let dir = TempDir::new("badc-cli-zig-rules");
    let root = dir.join("root.zig");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(dir.join("data.txt"), "AB").unwrap();
    std::fs::write(sub.join("data.txt"), "XYZ").unwrap();
    std::fs::write(
        sub.join("mod.zig"),
        "pub const data = @embedFile(\"data.txt\");\nconst name = \"./da\" ++ \"ta.txt\";\n\
         pub const named = @embedFile(name);\n",
    )
    .unwrap();
    std::fs::write(
        &root,
        "const sub = @import(\"sub/mod.zig\");\nconst data = @embedFile(\"data.txt\");\n\
         pub fn main() u8 { return @intCast(data.len * 10 + sub.data.len + sub.named.len); }\n",
    )
    .unwrap();
    let run = badc().arg("--interp").arg(&root).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(26),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );

    let other = dir.join("other.zig");
    std::fs::write(&other, "pub fn f() void {}\n").unwrap();
    let two = badc()
        .arg(&root)
        .arg(&other)
        .arg("-o")
        .arg(exe_path(&dir, "two"))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&two.stderr);
    assert!(
        !two.status.success() && stderr.contains("follows the root source"),
        "{stderr}"
    );

    let c_src = dir.join("helper.c");
    std::fs::write(&c_src, "int helper(void) { return 1; }\n").unwrap();
    let mixed = badc()
        .arg("-c")
        .arg(&root)
        .arg(&c_src)
        .arg("-o")
        .arg(dir.join("mixed.o"))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&mixed.stderr);
    assert!(
        !mixed.status.success() && stderr.contains("cannot mix C and Zig inputs"),
        "{stderr}"
    );

    let missing = dir.join("missing.zig");
    std::fs::write(
        &missing,
        "const data = @embedFile(\"none.txt\");\npub fn main() u8 { return data.len; }\n",
    )
    .unwrap();
    let out = badc().arg("-fsyntax-only").arg(&missing).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && stderr.contains("cannot embed `none.txt`: no such file"),
        "{stderr}"
    );

    let in_std = dir.join("in_std.zig");
    std::fs::write(
        &in_std,
        "const std = @import(\"std\");\npub fn main() u8 { return std.math.maxInt(f32); }\n",
    )
    .unwrap();
    let out = badc().arg("-fsyntax-only").arg(&in_std).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("<std>/math.zig:") && stderr.contains("@typeInfo(T)"),
        "{stderr}"
    );
}

/// A file is named by its path inside its module, which `@src().file` gives.
#[test]
fn zig_files_are_named_by_their_module_relative_path() {
    let dir = TempDir::new("badc-cli-zig-names");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(
        sub.join("x.zig"),
        "pub const X = struct {};\npub fn file() []const u8 {\n    return @src().file;\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("root.zig"),
        "const std = @import(\"std\");\nconst sub = @import(\"sub/x.zig\");\n\
         pub fn main() u8 {\n    const eql = std.mem.eql;\n\
         if (!eql(u8, @typeName(sub.X), \"sub.x.X\")) return 1;\n\
         if (!eql(u8, @typeName(sub), \"sub.x\")) return 2;\n\
         if (!eql(u8, sub.file(), \"sub/x.zig\")) return 3;\n\
         if (!eql(u8, @src().file, \"root.zig\")) return 4;\n    return 0;\n}\n",
    )
    .unwrap();
    let run = badc()
        .current_dir(&dir)
        .arg("--interp")
        .arg("root.zig")
        .output()
        .unwrap();
    assert_eq!(
        run.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// An `f16` crosses a C call in a floating-point register, in both
/// directions, as AAPCS64 and System V pass and return `_Float16`, and past
/// the eight registers in a stack slot of the convention's width. On x86-64
/// the C side converts through libgcc's helpers, which badc's runtime offers.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn zig_f16_crosses_a_c_call_in_a_float_register() {
    let dir = TempDir::new("badc-cli-zig-f16-abi");
    let c_src = dir.join("half.c");
    std::fs::write(
        &c_src,
        "_Float16 zig_mix(_Float16 x, float y, _Float16 z);\n\
         _Float16 c_twice(_Float16 x) { return x * 2; }\n\
         _Float16 c_mix(float y, _Float16 x, _Float16 z) { return x * (_Float16)y + z; }\n\
         int c_calls_zig(void) { return (int)(zig_mix((_Float16)1.5, 2.0f, (_Float16)0.25) * 100); }\n\
         float c_ten(_Float16 a, _Float16 b, _Float16 c, _Float16 d, _Float16 e, _Float16 f,\n\
                     _Float16 g, _Float16 h, _Float16 i, _Float16 j) { return (float)i * 10 + (float)j; }\n\
         double c_wide(_Float16 x) { return x; }\n\
         _Float16 c_narrow(double x) { return (_Float16)x; }\n",
    )
    .unwrap();
    let obj = dir.join("half.o");
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let built = Command::new(&cc)
        .arg("-c")
        .arg(&c_src)
        .arg("-o")
        .arg(&obj)
        .output();
    if !built.is_ok_and(|o| o.status.success()) {
        common::skip("the host C compiler does not build `_Float16`");
        return;
    }
    let root = dir.join("main.zig");
    std::fs::write(
        &root,
        "extern fn c_twice(x: f16) f16;\n\
         extern fn c_mix(y: f32, x: f16, z: f16) f16;\n\
         extern fn c_calls_zig() c_int;\n\
         extern fn c_ten(a: f16, b: f16, c: f16, d: f16, e: f16, f: f16, g: f16, h: f16, i: f16, j: f16) f32;\n\
         extern fn c_wide(x: f16) f64;\n\
         extern fn c_narrow(x: f64) f16;\n\
         export fn zig_mix(x: f16, y: f32, z: f16) f16 {\n    return x * @as(f16, @floatCast(y)) + z;\n}\n\
         pub fn main() u8 {\n    var a: f16 = 1.5;\n    _ = &a;\n\
             if (c_twice(a) != 3.0) return 1;\n\
             if (c_mix(4.0, a, 0.5) != 6.5) return 2;\n\
             if (c_calls_zig() != 325) return 3;\n\
             if (c_ten(a, a, a, a, a, a, a, a, 3.0, 5.0) != 35.0) return 4;\n\
             if (c_wide(a) != 1.5) return 5;\n\
             if (c_narrow(65519.0) != 65504.0) return 6;\n    return 0;\n}\n",
    )
    .unwrap();
    let exe = exe_path(&dir, "half");
    let out = badc()
        .arg(&root)
        .arg(&obj)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe).output().unwrap();
    assert_eq!(run.status.code(), Some(0));
}

/// A SIMD asm operand holds the whole value of its type: a 16-byte vector
/// passes its address and an 8-byte vector its bits, and an immediate letter
/// takes a constant, as the C operand rules give them. An Apple-syntax
/// template takes the bare registers.
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[test]
fn zig_vector_asm_operands_carry_the_whole_vector() {
    let dir = TempDir::new("badc-cli-zig-vasm");
    let src = dir.join("vasm.zig");
    let body = if cfg!(target_arch = "aarch64") {
        r#"
const V = @Vector(4, u32);
const H = @Vector(2, u32);
fn add(p: V, q: V) V {
    return asm ("add %[o].4s, %[p].4s, %[q].4s"
        : [o] "=w" (-> V),
        : [p] "w" (p),
          [q] "w" (q),
    );
}
fn acc(p: V, q: V) V {
    return asm (
        \\add.4s %[o], %[o], %[q]
        : [o] "=&w" (-> V),
        : [_] "0" (p),
          [q] "w" (q),
    );
}
fn half(p: H, q: H) H {
    return asm ("add %[o].2s, %[p].2s, %[q].2s"
        : [o] "=w" (-> H),
        : [p] "w" (p),
          [q] "w" (q),
    );
}
fn three() V {
    return asm ("movi %[o].4s, %[k]"
        : [o] "=w" (-> V),
        : [k] "N" (3),
    );
}
"#
    } else {
        r#"
const V = @Vector(4, u32);
fn add(p: V, q: V) V {
    return asm ("paddd %[q], %[o]"
        : [o] "=x" (-> V),
        : [_] "0" (p),
          [q] "x" (q),
    );
}
fn acc(p: V, q: V) V {
    return add(p, q);
}
"#
    };
    let main = if cfg!(target_arch = "aarch64") {
        "    const h = half(.{ a[0], a[1] }, .{ b[0], b[1] });\n    return @intCast(r[0] + r[3] + s[1] + s[2] + h[0] + h[1] + three()[2] - 3);\n"
    } else {
        "    return @intCast(r[0] + r[3] + s[1] + s[2] + 14);\n"
    };
    std::fs::write(
        &src,
        format!(
            "{body}pub fn main() u8 {{\n    var a: V = .{{ 1, 2, 3, 4 }};\n    var b: V = .{{ 5, 6, 7, 8 }};\n    _ = &a;\n    _ = &b;\n    const r = add(a, b);\n    const s = acc(a, b);\n{main}}}\n"
        ),
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("vasm_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        // 6 + 12 + 8 + 10 + 6 + 8
        assert_eq!(run.status.code(), Some(50), "{tag}");
    }
}

/// An emit error reaches stderr with its severity written once.
#[test]
fn zig_emit_error_prints_its_severity_once() {
    let dir = TempDir::new("badc-cli-zig-emit-err");
    let src = dir.join("bad.zig");
    std::fs::write(
        &src,
        "pub fn main() u8 {\n    asm volatile (\"add x0, x1, foo\");\n    return 0;\n}\n",
    )
    .unwrap();
    let out = badc()
        .args(["--target", "linux-aarch64", "-c"])
        .arg(&src)
        .arg("-o")
        .arg(dir.join("bad.o"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(
        err.contains("badc: error: aarch64 inline asm: a label target"),
        "{err}"
    );
    assert!(!err.contains("error: error:"), "{err}");
}

/// The address of a `threadlocal` variable is the running thread's, also in
/// a literal built from it.
#[test]
fn zig_threadlocal_address_in_a_literal_is_the_threads() {
    let dir = TempDir::new("badc-cli-zig-tls");
    let src = dir.join("prog.zig");
    std::fs::write(
        &src,
        r#"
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
"#,
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("prog_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(7), "exit status ({tag})");
    }
}

/// A weak `@extern` symbol is null when no object defines it and the
/// definition when one does. Mach-O links no undefined weak symbol but one a
/// dynamic library defines, as ld64 does.
#[test]
fn zig_weak_extern_is_null_without_a_definition() {
    let dir = TempDir::new("badc-cli-zig-weak-extern");
    let (src, def) = (dir.join("prog.zig"), dir.join("def.c"));
    std::fs::write(
        &src,
        r#"
const w = @extern(*u32, .{ .name = "weak_w", .linkage = .weak });
const wf = @extern(*const fn () callconv(.c) c_int, .{ .name = "weak_f", .linkage = .weak });
pub fn main() u8 {
    if (w == null and wf == null) return 7;
    const p = w orelse return 1;
    const f = wf orelse return 2;
    return @intCast(p.* + @as(u32, @intCast(f())));
}
"#,
    )
    .unwrap();
    std::fs::write(
        &def,
        "unsigned weak_w = 30;\nint weak_f(void) { return 12; }\n",
    )
    .unwrap();
    let mut runs = vec![(vec![def.clone()], 42)];
    if !cfg!(target_os = "macos") {
        runs.push((vec![], 7));
    }
    for (objs, want) in runs {
        for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
            let bin = exe_path(&dir, &format!("prog_{tag}_{want}"));
            let out = (badc().args(&extra).arg(&src).args(&objs))
                .arg("-o")
                .arg(&bin)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "badc ({tag}): {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let run = Command::new(&bin).output().unwrap();
            assert_eq!(run.status.code(), Some(want), "exit status ({tag})");
        }
    }
}

/// `@extern` with `.is_thread_local` reaches the executing thread's copy of
/// the thread-local variable it names.
#[test]
fn zig_extern_reaches_a_threadlocal_variable() {
    let dir = TempDir::new("badc-cli-zig-extern-tls");
    let src = dir.join("prog.zig");
    std::fs::write(
        &src,
        r#"
export threadlocal var tl: u32 = 5;
pub fn main() u8 {
    const p = @extern(*u32, .{ .name = "tl", .is_thread_local = true });
    p.* += 2;
    return @intCast(tl + @intFromBool(@intFromPtr(p) == @intFromPtr(&tl)));
}
"#,
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("prog_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(8), "exit status ({tag})");
    }
}

/// A thread-local definition satisfies an export and a second unit's
/// reference even though a PE export directory cannot hold its address.
#[test]
fn zig_threadlocal_export_links_across_units() {
    let dir = TempDir::new("badc-cli-zig-tls-export");
    let (src, reader) = (dir.join("prog.zig"), dir.join("read.c"));
    std::fs::write(
        &src,
        "export threadlocal var tl: u32 = 5;\n\
         extern fn read_tls() c_uint;\n\
         pub fn main() u8 { return @intCast(read_tls()); }\n",
    )
    .unwrap();
    std::fs::write(
        &reader,
        "extern _Thread_local unsigned tl;\nunsigned read_tls(void) { return tl; }\n",
    )
    .unwrap();
    for target in ["windows-x64", "windows-arm64", "host"] {
        let mut cmd = badc();
        if target != "host" {
            cmd.args(["--target", target]);
        }
        let bin = exe_path(&dir, target);
        let out = cmd
            .arg(&src)
            .arg(&reader)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        if target == "host" {
            assert_eq!(Command::new(&bin).status().unwrap().code(), Some(5));
        } else {
            let image = std::fs::read(&bin).unwrap();
            let word = |at| u32::from_le_bytes(image[at..at + 4].try_into().unwrap());
            let directories = word(0x3c) as usize + 24 + 112;
            assert_eq!(word(directories), 0, "{target}: exported a TLS address");
            assert_ne!(word(directories + 9 * 8), 0, "{target}: no TLS directory");
        }
    }
}

/// An address in a global's initializer is relocated when the global is
/// thread-local and when the target is an extern variable or a function.
#[test]
fn zig_initializer_addresses_of_threadlocals_and_externs_are_relocated() {
    let dir = TempDir::new("badc-cli-zig-init-relocs");
    let (zig_src, c_src) = (dir.join("k.zig"), dir.join("k.c"));
    std::fs::write(
        &zig_src,
        r#"
extern var c_value: c_int;
var p: *c_int = &c_value;
fn one() c_int {
    return 1;
}
var g: c_int = 5;
threadlocal var tp: *c_int = &g;
threadlocal var tf: *const fn () c_int = &one;
threadlocal var ts: []const u8 = "abc";
export fn zig_check() c_int {
    var r: c_int = 0;
    if (p == &c_value and p.* == 7) r |= 1;
    if (tp.* == 5) r |= 2;
    if (tf() == 1) r |= 4;
    if (ts.len == 3 and ts[1] == 'b') r |= 8;
    return r;
}
"#,
    )
    .unwrap();
    std::fs::write(
        &c_src,
        "int c_value = 7;\nint zig_check(void);\nint main(void) { return zig_check(); }\n",
    )
    .unwrap();
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("k_{tag}"));
        let out = badc()
            .args(&extra)
            .arg(&zig_src)
            .arg(&c_src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(15), "exit status ({tag})");
    }
}

/// Zero-initialized and `undefined` thread-locals are zero-fill storage, not
/// bytes of the image's TLS template.
#[test]
fn zig_zero_filled_threadlocals_take_no_image_bytes() {
    let dir = TempDir::new("badc-cli-zig-tbss");
    let src = dir.join("tbss.zig");
    std::fs::write(
        &src,
        r#"
threadlocal var big: [1 << 20]u8 = undefined;
threadlocal var count: u32 = 0;
pub fn main() u8 {
    big[12345] = 5;
    count += 2;
    return big[12345] + @as(u8, @intCast(count));
}
"#,
    )
    .unwrap();
    let bin = exe_path(&dir, "tbss");
    let out = badc().arg(&src).arg("-o").arg(&bin).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(7));
    // A PE template holds the whole block: the Windows loader sizes a
    // thread's block from the template alone.
    if !cfg!(windows) {
        let size = std::fs::metadata(&bin).unwrap().len();
        assert!(
            size < 1 << 19,
            "image of {size} bytes holds the 1 MiB array"
        );
    }
}

/// `--zig-translate-c` prints a header's declarations and macros as the
/// Zig module `zig translate-c` writes, the C options applying.
#[test]
fn zig_translate_c_prints_a_header_as_zig() {
    let dir = TempDir::new("badc-cli-zig-translate-c");
    let header = dir.join("shapes.h");
    std::fs::write(
        &header,
        "#include \"base.h\"\n\
         enum shape_kind { SHAPE_CIRCLE, SHAPE_SQUARE };\n\
         struct shape { enum shape_kind kind; double size; };\n\
         double shape_area(const struct shape *s);\n\
         #define SHAPE_LIMIT 16\n\
         #define SHAPE_SCALE (SHAPE_LIMIT * 2)\n",
    )
    .unwrap();
    let inc = dir.join("inc");
    std::fs::create_dir_all(&inc).unwrap();
    std::fs::write(inc.join("base.h"), "typedef unsigned int shape_id;\n").unwrap();
    let out = badc()
        .arg("--zig-translate-c")
        .arg("-I")
        .arg(&inc)
        .arg(&header)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    for want in [
        "pub const __helpers = @import(\"std\").zig.c_translation.helpers;\n",
        "pub const shape_id = c_uint;\n",
        "pub const SHAPE_CIRCLE: c_int = 0;\npub const SHAPE_SQUARE: c_int = 1;\n\
         pub const enum_shape_kind = c_uint;\n",
        "pub const struct_shape = extern struct {\n    \
         kind: enum_shape_kind = @import(\"std\").mem.zeroes(enum_shape_kind),\n    \
         size: f64 = 0,\n    pub const shape_area = __root.shape_area;\n    \
         pub const area = __root.shape_area;\n};\n",
        "pub extern fn shape_area(s: [*c]const struct_shape) f64;\n",
        "pub const SHAPE_LIMIT = @as(c_int, 16);\n",
        "pub const SHAPE_SCALE = SHAPE_LIMIT * @as(c_int, 2);\n",
        "pub const shape_kind = enum_shape_kind;\npub const shape = struct_shape;\n",
    ] {
        assert!(text.contains(want), "missing:\n{want}\nin:\n{text}");
    }
}

/// A `.h` module root is the header's translation: its functions call into
/// the C objects linked beside, and its macros and records are usable. It
/// imports `c_builtins` and `helpers` when its module depends on both, else
/// the `std` namespaces (the stub `cast` tells them apart); diagnostics in
/// it name the translation's file, as Zig's build names its translate-c
/// output.
#[test]
fn zig_module_rooted_at_a_c_header_is_its_translation() {
    let dir = TempDir::new("badc-cli-zig-c-header-module");
    let files = [
        (
            "add.h",
            "int add(int a, int b);\nstruct pair { int a, b; };\n\
             int pair_sum(const struct pair *p);\n#define BASE 40\n#define TWO ((int)2)\n\
             #define BAD (1 +\n",
        ),
        (
            "add.c",
            "#include \"add.h\"\nint add(int a, int b) { return a + b; }\n\
             int pair_sum(const struct pair *p) { return p->a + p->b; }\n",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");\npub fn main() u8 {\n    \
             const p = c.struct_pair{ .a = 1, .b = 2 };\n    \
             return @intCast(c.add(c.BASE, c.TWO) + c.pair_sum(&p) - 3);\n}\n",
        ),
        (
            "bad.zig",
            "const c = @import(\"c\");\npub fn main() u8 {\n    return c.BAD;\n}\n",
        ),
        ("builtins.zig", "pub const unused = 0;\n"),
        (
            "helpers.zig",
            "pub fn cast(comptime T: type, x: anytype) T {\n    return x * 3;\n}\n",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let path = |name: &str| dir.join(name).display().to_string();
    let header = path("add.h");
    let built = [
        "--zig-no-stdlib".to_string(),
        format!("--zig-dep=c={header}"),
        format!("--zig-module=c={header}"),
        format!("--zig-dep=c_builtins={}", path("builtins.zig")),
        format!("--zig-dep=helpers={}", path("helpers.zig")),
    ];
    let std_form = [format!("--zig-dep=c={header}")];
    for (tag, flags, code) in [("std", &std_form[..], 42), ("build", &built, 46)] {
        let bin = exe_path(&dir, tag);
        let out = badc()
            .args(flags)
            .arg(path("main.zig"))
            .arg(path("add.c"))
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{tag}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            Command::new(&bin).output().unwrap().status.code(),
            Some(code),
            "{tag}"
        );
    }
    let out = badc()
        .args(["--interp", &format!("--zig-dep=c={header}")])
        .arg(path("bad.zig"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{err}");
    assert!(err.contains("unable to translate C expr"), "{err}");
    // The diagnostic names the translation's file, written for it.
    let dir = std::env::temp_dir().join("badc-translate");
    let named = err
        .lines()
        .find_map(|l| l.split_once(".zig:"))
        .map(|(p, _)| format!("{p}.zig"));
    let named = named.unwrap_or_else(|| panic!("{err}"));
    let named = std::path::Path::new(&named);
    assert!(named.starts_with(&dir), "{err}");
    assert_eq!(named.file_name(), Some("add.zig".as_ref()), "{err}");
    let text = std::fs::read_to_string(named).unwrap();
    assert!(text.contains("pub const BAD = @compileError("), "{text}");
}

/// C callers can use weak definitions from a translated header. A strong
/// definition in a separate unit replaces the function and the object.
#[test]
fn zig_header_dependencies_keep_weak_definitions_replaceable() {
    let dir = TempDir::new("badc-cli-zig-weak-header");
    let header = dir.join("w.h");
    let root = dir.join("root.zig");
    let caller = dir.join("caller.c");
    std::fs::write(
        &header,
        "__attribute__((weak)) int wfn(void) { return 3; }\n\
         __attribute__((weak)) int wdata = 5;\n\
         int sfn(void) { return 4; }\n\
         int from_c(void);\n",
    )
    .unwrap();
    std::fs::write(
        &root,
        "const c = @import(\"c\");\n\
         pub fn main() u8 { return @intCast(c.sfn() + c.from_c()); }\n",
    )
    .unwrap();
    std::fs::write(
        &caller,
        "extern int wfn(void); extern int wdata;\n\
         int from_c(void) { return wfn() + wdata; }\n",
    )
    .unwrap();
    let strong = dir.join("strong.c");
    std::fs::write(&strong, "int wfn(void) { return 20; } int wdata = 11;\n").unwrap();
    for (name, expected) in [("weak", 12), ("strong", 35)] {
        let exe = exe_path(&dir, name);
        let mut cmd = badc();
        cmd.arg(format!("--zig-dep=c={}", header.display()))
            .arg(&root)
            .arg(&caller);
        if name == "strong" {
            cmd.arg(&strong);
        }
        let out = cmd.arg("-o").arg(&exe).output().unwrap();
        assert!(
            out.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            Command::new(exe).status().unwrap().code(),
            Some(expected),
            "{name}"
        );
    }
}

/// A C function defined in a translated header is a Zig function: a
/// container-level constant calls it at comptime through a macro, and
/// its body calls the C functions linked beside.
#[test]
fn zig_calls_the_functions_a_translated_header_defines() {
    let dir = TempDir::new("badc-cli-zig-c-header-bodies");
    let files = [
        (
            "pack.h",
            "int add(int a, int b);
             static inline unsigned short pack(unsigned short v, _Bool hi) {
                 return (unsigned short)((v & 0x7FFF) | ((unsigned short)hi << 15));
}
             static inline int twice_sum(int a, int b) { int s = add(a, b); s += s; return s; }
             #define PACKED_HI pack(5, 1)
",
        ),
        (
            "add.c",
            "int add(int a, int b) { return a + b; }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
const packed_hi = c.PACKED_HI;
             pub fn main() u8 {
    if (packed_hi != 0x8005) return 1;
                 if (c.pack(7, false) != 7) return 2;
    return @intCast(c.twice_sum(20, 1));
}
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "bodies");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("pack.h").display()))
        .arg(dir.join("main.zig"))
        .arg(dir.join("add.c"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));
}

/// A translated compound literal whose type name is a typedef has that
/// type and its initializer's value (C17 6.5.2.5p4).
#[test]
fn zig_runs_translated_typedef_compound_literals() {
    let dir = TempDir::new("badc-cli-zig-c-literal-typedef");
    let files = [
        (
            "lit.h",
            "struct Q { int b; };
             typedef struct Q QT;
             typedef int I;
             static inline int lit(int x) {
                 QT q = (QT){ x };
                 I i = (I){ 2 } * x;
                 return q.b + i;
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.lit(14));
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "literal_typedef");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("lit.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));
}

/// A translated union initializer stores the member its list names, the
/// first one or the one a designator names (C17 6.7.9p17, p18).
#[test]
fn zig_runs_translated_union_initializers() {
    let dir = TempDir::new("badc-cli-zig-c-union-init");
    let files = [
        (
            "union.h",
            "union U { int i; float f; char c[4]; };
             union V { int i; int j; struct { short lo, hi; } h; };
             static inline int u(int x) {
                 union V b = { .h = { 1, 2 } };
                 union U arr[2] = { [1].f = 2.5f, [0] = { .c = { 3 } } };
                 union V e = { .h.hi = x };
                 union U s = { .c = \"ab\" };
                 return b.h.lo + b.h.hi + (int)arr[1].f + arr[0].c[0] + e.h.hi + e.h.lo
                     + s.c[1];
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 if (c.u(0) != 106) return 1;
                 return @intCast(c.u(5) - 69);
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "union_init");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("union.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));
}

/// Translated compound literals outside a function body are objects of
/// static storage duration, written through the pointers that hold their
/// addresses (C17 6.5.2.5p5).
#[test]
fn zig_runs_translated_file_scope_compound_literals() {
    let dir = TempDir::new("badc-cli-zig-c-file-literals");
    let files = [
        (
            "lit.h",
            "typedef struct P { int x, y; } P;
             int *ip = (int[]){ 1, 2, 3 };
             P *pp = &(P){ 4, 5 };
             const char *sp = (char[]){ \"abc\" };
             struct Q { int *p; P *pp; } q = { (int[]){ 7 }, &(P){ 8, 9 } };
             static inline int f(int k) {
                 ip[1] += k;
                 pp->y += k;
                 return ip[1] + pp->y + sp[2] - sp[0] + q.p[0] + q.pp->x;
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.f(1));
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "file_literals");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("lit.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(26));
}

/// Translated parenthesized constants convert as C converts them.
#[test]
fn zig_runs_translated_parenthesized_constants() {
    let dir = TempDir::new("badc-cli-zig-c-parenthesized");
    let files = [
        (
            "paren.h",
            "#define SH(n) (1u << (n))
             static int g1 = (3);
             static inline int f(int v) { return v + 1; }
             static inline int k(unsigned u) {
                 unsigned a = (3);
                 long b = (-1);
                 int y = (5);
                 y += (7);
                 if (u == SH(2)) return f((8)) + a + (int)b + y + g1;
                 return (0);
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.k(4) + c.k(5));
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "parenthesized");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("paren.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(26));
}

/// Translated subscripts whose values are constant index as C does.
#[test]
fn zig_runs_translated_constant_subscripts() {
    let dir = TempDir::new("badc-cli-zig-c-constant-subscripts");
    let files = [
        (
            "subs.h",
            "enum E { EA, EB = 5 };
             static int arr[8] = { 1, 2, 3, 4, 5, 6, 7, 8 };
             static inline int k(void) {
                 int *p = arr + 3;
                 return arr[EB - 1] + p[2 - 1] + p[1 - 2] + arr[(int)2u] + arr[1 ? 2 : 3]
                     + arr['b' - 'a'] + arr[7 / 2] + arr[~-4];
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.k());
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "constant_subscripts");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("subs.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(29));
}

/// Arithmetic on translated enumerated operands, typed as Aro types it,
/// computes the values C gives it.
#[test]
fn zig_runs_translated_enumerated_arithmetic() {
    let dir = TempDir::new("badc-cli-zig-c-enum-arith");
    let files = [
        (
            "enums.h",
            "enum E { EA, EB = 5 };
             enum S { SN = -1, SP = 3 };
             static inline int el(enum S s, enum E e) {
                 return (s < 5) + (s + 1) + (s >> 1) + (e >> 1) + (1 + e);
             }
             static inline int ek(int x, enum E e, enum S s) {
                 x += e;
                 e += x;
                 s += 1;
                 return e ? e : s;
             }
             static inline int k(void) { return el(SP, EB) + ek(2, EB, SN) * 2; }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.k());
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "enum_arith");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("enums.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(38));
}

/// A translated pointer to a qualified array typedef points to the qualified
/// typedef, and the casts that drop the qualifiers write through it.
#[test]
fn zig_runs_translated_qualified_array_typedef_pointers() {
    let dir = TempDir::new("badc-cli-zig-c-qualified-rows");
    let files = [
        (
            "rows.h",
            "typedef int row3[3];
             typedef const int crow3[3];
             static row3 grid[2] = { { 1, 2, 3 }, { 4, 5, 6 } };
             static inline int sum(const row3 *cr, int n) {
                 int s = 0;
                 for (int i = 0; i < n; i++)
                     s += cr[i][0] + cr[i][1] + cr[i][2];
                 return s;
             }
             static inline int k(void) {
                 const row3 *cr = grid;
                 crow3 *kr = cr;
                 int *m = (int *)cr;
                 m[1] += 10;
                 row3 *w = (row3 *)kr;
                 w[1][2] += 20;
                 const void *cv = cr;
                 const row3 *y = cv;
                 return sum(grid, 2) + (y == cr) + (kr == grid);
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.k());
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "qualified_rows");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("rows.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(53));
}

/// Translated compound literals in a function body are objects of their
/// block, assigned at each evaluation (C17 6.5.2.5p5).
#[test]
fn zig_runs_translated_block_scope_compound_literals() {
    let dir = TempDir::new("badc-cli-zig-c-block-literals");
    let files = [
        (
            "lit.h",
            "typedef struct P { int x, y; } P;
             struct Q { P *p; int n; };
             static inline int sum(const int *a, int n) {
                 int s = 0;
                 for (int i = 0; i < n; i++) s += a[i];
                 return s;
             }
             static inline int k(int n) {
                 int *ip = (int[]){ n, 2, 3 };
                 P *pp = &(P){ n, 5 };
                 ip[1] += pp->y;
                 int t = 0;
                 for (int i = 0; i < 3; i++)
                     t += sum((int[]){ i, i, i }, 3);
                 struct Q *q = &(struct Q){ .p = &(P){ 1, 2 }, .n = 3 };
                 q->p->y += *(int[]){ 4 };
                 char *s = (char[4]){ \"ab\" };
                 s[2] += 1;
                 return ip[1] + pp->x + t + q->p->y + q->n + s[2] + s[3];
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.k(4));
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "block_literals");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("lit.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(30));
}

/// A translated string initializes a member or an element it fills with its
/// terminator as the array of the member's type (C17 6.7.9p14).
#[test]
fn zig_runs_translated_string_members() {
    let dir = TempDir::new("badc-cli-zig-c-string-members");
    let files = [
        (
            "str.h",
            "struct C { char c[4]; char d[3]; };
             union U { int i; char s[4]; };
             static inline int m(int k) {
                 char r[2][4] = { \"xyz\", \"ab\" };
                 struct C c = { \"xyz\", \"pq\" };
                 union U u = { .s = \"abc\" };
                 return r[0][2] - r[0][0] + r[1][3] + c.c[3] + c.d[1] - c.d[0]
                     + u.s[k] - u.s[0] + u.s[3];
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.m(2));
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "string_members");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("str.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(5));
}

/// Translated members of anonymous structures and unions are read, written
/// and initialized through the anonymous member (C17 6.7.2.1p13).
#[test]
fn zig_runs_translated_anonymous_members() {
    let dir = TempDir::new("badc-cli-zig-c-anonymous-members");
    let files = [
        (
            "anon.h",
            "struct N { int a; union { struct { int b, c; }; long d; }; int e[2]; };
             union V { int i; int j; };
             static inline int n(int x) {
                 struct N s = { .c = x, .e[1] = 2 };
                 union V v = { .j = 5 };
                 s.b = s.c + v.i;
                 s.e[0] += s.b;
                 return s.a + s.b + s.c + s.e[0] + s.e[1];
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 return @intCast(c.n(7));
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "anonymous_members");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("anon.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(33));
}

/// A translated block-scope static object keeps its value across calls and
/// starts from its initializer, or from zero without one (C17 6.2.4p3,
/// 6.7.9p10).
#[test]
fn zig_runs_translated_block_scope_statics() {
    let dir = TempDir::new("badc-cli-zig-c-block-static");
    let files = [
        (
            "count.h",
            "static inline int next(void) {
                 static int n = 40;
                 static int calls;
                 calls++;
                 return n++ + calls;
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 if (c.next() != 41) return 1;
                 if (c.next() != 43) return 2;
                 return @intCast(c.next() - 3);
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "block_static");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("count.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));
}

/// Translated pointer comparisons and casts of a null pointer constant
/// compile and keep their values: an integer and a `void *` operand convert
/// to the other operand's type (C17 6.5.8, 6.5.9).
#[test]
fn zig_runs_translated_pointer_comparisons() {
    let dir = TempDir::new("badc-cli-zig-c-ptr-compare");
    let files = [
        (
            "cmp.h",
            "static inline int cmp(char *p, char *q, void *v) {
                 int r = 0;
                 if (p == (void *)0) r |= 1;
                 if (p != 0) r |= 2;
                 if (p < q) r |= 4;
                 if (v == p) r |= 8;
                 if ((unsigned long)(void *)0 == 0) r |= 16;
                 return r;
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 var buf: [2]u8 = .{ 0, 0 };
                 if (c.cmp(null, &buf[1], null) != 29) return 1;
                 if (c.cmp(&buf[0], &buf[1], &buf[0]) != 30) return 2;
                 if (c.cmp(&buf[1], &buf[0], &buf[0]) != 18) return 3;
                 return 42;
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "ptr_compare");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("cmp.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));
}

/// A `continue` in a translated `do` loop evaluates the loop's condition
/// (C17 6.8.6.2p2), also from a `switch` in the body, while a `continue`
/// in a nested loop continues that loop.
#[test]
fn zig_runs_a_translated_do_loop_that_continues() {
    let dir = TempDir::new("badc-cli-zig-c-do-continue");
    let files = [
        (
            "loop.h",
            "static inline int f(int n) {
                 int i = 0;
                 do { i++; if (i < 3) continue; } while (i < n);
                 return i;
             }
             static inline int g(int n) {
                 int i = 0, s = 0;
                 do {
                     i++;
                     switch (i) {
                     case 1: continue;
                     case 2: break;
                     default: s += 10;
                     }
                     for (int j = 0; j < 2; j++) { if (j) continue; s++; }
                 } while (i < n);
                 return s;
             }
",
        ),
        (
            "main.zig",
            "const c = @import(\"c\");
             pub fn main() u8 {
                 if (c.f(1) != 1) return 1;
                 if (c.f(5) != 5) return 2;
                 if (c.g(1) != 0) return 3;
                 if (c.g(3) != 12) return 4;
                 return 42;
             }
",
        ),
    ];
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let bin = exe_path(&dir, "do_continue");
    let out = badc()
        .arg(format!("--zig-dep=c={}", dir.join("loop.h").display()))
        .arg(dir.join("main.zig"))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));
}
