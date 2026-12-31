//! A stream of the C library, or without one a file descriptor.
const File = @This();

const builtin = @import("builtin");
const std = @import("std");
const c = std.c;
const fs = std.fs;
const Io = std.Io;
const os = std.os;

handle: ?*anyopaque = null,
fd: c_int = -1,

pub const OpenFlags = fs.File.OpenFlags;
pub const Stat = fs.File.Stat;

pub fn stdin() File {
    return .{ .fd = 0 };
}

pub fn stdout() File {
    return .{ .fd = 1 };
}

pub fn stderr() File {
    return .{ .fd = 2 };
}

pub fn stat(self: File, _: Io) !Stat {
    return (fs.File{ .handle = self.handle.? }).stat();
}

pub fn close(self: File, _: Io) void {
    _ = c.fclose(self.handle.?);
}

/// Writes `bytes` to the file descriptor `fd` as they are, in as many parts
/// as the system takes them. The C runtime of Windows writes descriptors 0 to
/// 2 in text mode, turning each `\n` into `\r\n`; Zig writes through the
/// file's handle with `WriteFile`, as this does.
pub fn writeFd(fd: c_int, bytes: []const u8) Io.Writer.Error!void {
    if (builtin.os.tag == .freestanding) return;
    var rest = bytes;
    while (rest.len > 0) {
        if (builtin.os.tag == .windows) {
            var written: u32 = 0;
            const h = c._get_osfhandle(fd);
            const len: u32 = @intCast(@min(rest.len, 1 << 30));
            if (os.windows.kernel32.WriteFile(h, rest.ptr, len, &written, null) == 0) return error.WriteFailed;
            rest = rest[written..];
        } else {
            const n = c.write(fd, @ptrCast(rest.ptr), rest.len);
            if (n <= 0) return error.WriteFailed;
            rest = rest[@intCast(n)..];
        }
    }
}

fn writeBytes(self: File, bytes: []const u8) Io.Writer.Error!void {
    const stream = self.handle orelse return writeFd(self.fd, bytes);
    if (c.fwrite(@ptrCast(bytes.ptr), 1, bytes.len, stream) != bytes.len) return error.WriteFailed;
}

pub fn writeStreamingAll(self: File, _: Io, bytes: []const u8) Io.Writer.Error!void {
    return self.writeBytes(bytes);
}

pub fn writer(self: File, _: Io, buffer: []u8) File.Writer {
    return .{
        .file = self,
        .interface = .{ .vtable = &.{ .drain = File.Writer.drain }, .buffer = buffer },
    };
}

pub const writerStreaming = File.writer;

pub const Writer = struct {
    file: File,
    interface: Io.Writer,

    pub const init = File.writer;
    pub const initStreaming = File.writer;

    fn drain(w: *Io.Writer, data: []const []const u8, splat: usize) Io.Writer.Error!usize {
        const self: *File.Writer = @alignCast(@fieldParentPtr("interface", w));
        try self.file.writeBytes(w.buffered());
        w.end = 0;
        for (data[0 .. data.len - 1]) |bytes| try self.file.writeBytes(bytes);
        const pattern = data[data.len - 1];
        if (pattern.len == 1 and splat > 1 and w.buffer.len > 0) {
            const n = @min(splat, w.buffer.len);
            @memset(w.buffer[0..n], pattern[0]);
            w.end = n;
            return Io.Writer.countSplat(data, n);
        }
        for (0..splat) |_| try self.file.writeBytes(pattern);
        return Io.Writer.countSplat(data, splat);
    }
};

pub fn reader(self: File, _: Io, buffer: []u8) Reader {
    return .{ .file = self, .buffer = buffer };
}

pub const Reader = struct {
    file: File,
    buffer: []u8,

    pub const Error = error{ReadFailed};

    /// Reads up to `dest.len` bytes; 0 at the end of the file.
    pub fn readSome(self: *Reader, dest: []u8) Error!usize {
        if (dest.len == 0) return 0;
        return c.fread(@ptrCast(dest.ptr), 1, dest.len, self.file.handle.?);
    }
};
