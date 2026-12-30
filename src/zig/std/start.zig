//! How a program begins: the C runtime calls `main`, which calls that of the root file.
const builtin = @import("builtin");
const std = @import("std");
const log = std.log;
const process = std.process;
const os = std.os;
const mem = std.mem;
const heap = std.heap;
const Io = std.Io;

const root = @import("root");
const native_os = builtin.os.tag;

const bad_main_ret = "expected return type of main to be 'void', '!void', 'noreturn', 'u8', or '!u8'";

const use_safe_allocator = !builtin.cpu.arch.isWasm() and switch (builtin.mode) {
    .debug, .safe => true,
    .fast, .small => false,
};
var safe_allocator: heap.SafeAllocator = .init(heap.page_allocator, .{});

fn entry(argc: c_int, argv: [*][*:0]u8, envp: [*:null]?[*:0]u8) callconv(.c) c_int {
    const params = @typeInfo(@TypeOf(root.main)).@"fn".param_types;
    if (params.len == 0) return wrapMain(root.main());

    // The C runtime of Windows gives texts in the code page of the user.
    const args: process.Args = .{ .vector = switch (native_os) {
        .windows => mem.span(os.windows.kernel32.GetCommandLineW()),
        .freestanding, .other => {},
        else => argv[0..@intCast(argc)],
    } };
    const environ: process.Environ = .{ .block = switch (process.Environ.Block) {
        process.Environ.PosixBlock => .{ .slice = mem.span(envp) },
        else => .{ .use_global = native_os == .windows },
    } };
    const minimal: process.Init.Minimal = .{ .args = args, .environ = environ };
    if (params[0].? == process.Init.Minimal) return wrapMain(root.main(minimal));

    const gpa = if (use_safe_allocator) safe_allocator.allocator() else heap.c_allocator;
    // Leaks are reported, and do not change the exit status.
    defer if (use_safe_allocator) {
        _ = safe_allocator.deinit();
    };
    var arena: heap.ArenaAllocator = .init(heap.page_allocator);
    defer arena.deinit();
    var threaded: Io.Threaded = .init(gpa, .{ .environ = environ });
    defer threaded.deinit();
    var environ_map = environ.createMap(gpa) catch |err|
        process.fatal("failed to parse environment variables: {t}", .{err});
    defer environ_map.deinit();
    const preopens: process.Preopens = if (native_os != .wasi) .empty else
        process.Preopens.init(arena.allocator()) catch |err|
            process.fatal("failed to init preopens: {t}", .{err});

    return wrapMain(root.main(.{
        .minimal = minimal,
        .arena = &arena,
        .gpa = gpa,
        .io = threaded.io(),
        .environ_map = &environ_map,
        .preopens = preopens,
    }));
}

/// The exit status for what the root's `main` returned.
inline fn wrapMain(result: anytype) u8 {
    switch (@TypeOf(result)) {
        void => return 0,
        noreturn => unreachable,
        u8 => return result,
        else => |T| if (@typeInfo(T) != .error_union) @compileError(bad_main_ret),
    }
    const status = result catch |err| {
        log.err("{t}", .{err});
        return 1;
    };
    return switch (@TypeOf(status)) {
        noreturn => unreachable,
        void => 0,
        u8 => status,
        else => @compileError(bad_main_ret),
    };
}
