const std = @import("std");
const c = std.c;
const mem = std.mem;
const time = std.time;

pub const File = struct {
    handle: *anyopaque,

    pub const OpenFlags = struct {
        mode: enum { read_only, write_only, read_write } = .read_only,
    };

    pub const Stat = struct {
        size: u64,
        mtime: i128,
        atime: i128,
        ctime: i128,
    };

    pub fn stat(self: File) !Stat {
        const cur = c.ftell(self.handle);
        _ = c.fseek(self.handle, 0, 2);
        const end = c.ftell(self.handle);
        _ = c.fseek(self.handle, cur, 0);
        const now = time.nanoTimestamp();
        return .{
            .size = if (end > 0) @intCast(end) else 0,
            .mtime = now,
            .atime = now,
            .ctime = now,
        };
    }

    pub fn close(self: File) void {
        _ = c.fclose(self.handle);
    }

    pub fn readToEndAlloc(self: File, allocator: mem.Allocator, max_bytes: usize) ![]u8 {
        _ = c.fseek(self.handle, 0, 2);
        const len_l = c.ftell(self.handle);
        _ = c.fseek(self.handle, 0, 0);
        const len: usize = if (len_l > 0) @intCast(len_l) else 0;
        if (len > max_bytes) return error.FileTooBig;
        const buf = try allocator.alloc(u8, len);
        if (len > 0) {
            const got = c.fread(@ptrCast(buf.ptr), 1, len, self.handle);
            return buf[0..got];
        }
        return buf;
    }
};

pub const Dir = struct {
    pub fn openFile(_: Dir, sub_path: []const u8, flags: File.OpenFlags) !File {
        var path_buf: [1024]u8 = undefined;
        if (sub_path.len >= path_buf.len) return error.NameTooLong;
        if (sub_path.len > 0) @memcpy(path_buf[0..sub_path.len], sub_path);
        path_buf[sub_path.len] = 0;
        const mode: [*:0]const u8 = switch (flags.mode) {
            .read_only => "rb",
            .write_only => "wb",
            .read_write => "r+b",
        };
        const fp = c.fopen(@ptrCast(&path_buf[0]), mode) orelse return error.FileNotFound;
        return .{ .handle = fp };
    }
};

pub fn cwd() Dir {
    return .{};
}
