const builtin = @import("builtin");
const std = @import("std");
const c = std.c;
const log = std.log;
const mem = std.mem;
const heap = std.heap;
const Io = std.Io;

pub const Args = @import("process/Args.zig");
pub const Environ = @import("process/Environ.zig");
pub const Preopens = @import("process/Preopens.zig");

/// The parameter of `main`, which can also be an `Init.Minimal` alone.
pub const Init = struct {
    minimal: Minimal,
    /// For what lives as long as the program. Threads can share it.
    arena: *heap.ArenaAllocator,
    /// For allocations that the program frees. In a debug build it reports those that it has
    /// not. Threads can share it.
    gpa: mem.Allocator,
    io: Io,
    /// The environment variables, for one thread at a time.
    environ_map: *Environ.Map,
    preopens: Preopens,

    pub const Minimal = struct {
        environ: Environ,
        args: Args,
    };
};

pub fn exit(status: u8) noreturn {
    c.exit(status);
}

pub fn abort() noreturn {
    c.abort();
}

/// Logs an error and exits with status 1.
pub fn fatal(comptime format: []const u8, format_arguments: anytype) noreturn {
    log.err(format, format_arguments);
    exit(1);
}

/// Exits with status 0, but returns in a debug build, so that the caller cleans up.
pub fn cleanExit(_: Io) void {
    if (builtin.mode != .debug) exit(0);
}
