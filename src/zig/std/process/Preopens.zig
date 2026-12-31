//! The files and directories that the parent process has opened for this one: on WASI all that the
//! runtime gives access to, and elsewhere the standard streams.
const Preopens = @This();

const std = @import("std");
const native_os = @import("builtin").os.tag;
const Io = std.Io;
const Allocator = std.mem.Allocator;

map: Map,

pub const empty: Preopens = .{ .map = if (native_os == .wasi) .empty else {} };

/// The names on WASI, where the index of each is its descriptor.
pub const Map = if (native_os == .wasi) Names else void;

const Names = struct {
    list: std.ArrayList([]const u8),

    pub const empty: Names = .{ .list = .empty };

    pub fn keys(names: *const Names) [][]const u8 {
        return names.list.items;
    }

    pub fn count(names: *const Names) usize {
        return names.list.items.len;
    }

    pub fn getIndex(names: *const Names, name: []const u8) ?usize {
        for (names.keys(), 0..) |known, i| if (std.mem.eql(u8, known, name)) return i;
        return null;
    }

    pub fn contains(names: *const Names, name: []const u8) bool {
        return names.getIndex(name) != null;
    }
};

pub const Resource = union(enum) {
    file: Io.File,
    dir: Io.Dir,
};

pub fn get(p: *const Preopens, name: []const u8) ?Resource {
    if (native_os == .wasi) @compileError("the bundled library does not open directories");
    _ = p;
    if (std.mem.eql(u8, name, "stdin")) return .{ .file = .stdin() };
    if (std.mem.eql(u8, name, "stdout")) return .{ .file = .stdout() };
    if (std.mem.eql(u8, name, "stderr")) return .{ .file = .stderr() };
    return null;
}

pub const InitError = Allocator.Error || error{Unexpected};

/// Preview 1 of WASI, where an address has 32 bits also for a program with 64.
const wasi = struct {
    const SUCCESS = 0;
    const BADF = 8;
    const NOTSUP = 58;

    const prestat = extern struct { tag: u8, name_len: u32 };

    extern "wasi_snapshot_preview1" fn fd_prestat_get(fd: i32, buf: u32) u16;
    extern "wasi_snapshot_preview1" fn fd_prestat_dir_name(fd: i32, path: u32, path_len: u32) u16;
};

/// `arena` is for the names, which are never freed.
pub fn init(arena: Allocator) InitError!Preopens {
    if (native_os != .wasi) return empty;
    var names: Names = .empty;
    for ([_][]const u8{ "stdin", "stdout", "stderr" }) |stream| try names.list.append(arena, stream);
    while (true) {
        const fd: i32 = @intCast(names.count());
        var prestat: wasi.prestat = undefined;
        switch (wasi.fd_prestat_get(fd, @intCast(@intFromPtr(&prestat)))) {
            wasi.SUCCESS => {},
            wasi.BADF, wasi.NOTSUP => return .{ .map = names },
            else => return error.Unexpected,
        }
        const name = try arena.alloc(u8, prestat.name_len);
        const result = wasi.fd_prestat_dir_name(fd, @intCast(@intFromPtr(name.ptr)), prestat.name_len);
        if (result != wasi.SUCCESS) return error.Unexpected;
        try names.list.append(arena, name);
    }
}
