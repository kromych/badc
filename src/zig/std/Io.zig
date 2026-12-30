const Io = @This();

const builtin = @import("builtin");
const std = @import("std");
const mem = std.mem;
const process = std.process;
const math = std.math;
const fmt = std.fmt;
const time = std.time;

seed: u64 = 0x9e3779b97f4a7c15,

pub const StdWriter = struct {
    fd: c_int,

    pub fn print(self: StdWriter, comptime format_str: []const u8, args: anytype) !void {
        var buf: [4096]u8 = undefined;
        var out = (File{ .fd = self.fd }).writer(.{}, &buf);
        try out.interface.print(format_str, args);
        try out.interface.flush();
    }

    pub fn writeAll(self: StdWriter, bytes: []const u8) !void {
        try File.writeFd(self.fd, bytes);
    }
};

pub const StdFile = struct {
    fd: c_int,

    pub fn writer(self: StdFile) StdWriter {
        return .{ .fd = self.fd };
    }
};

pub fn getStdOut() StdFile {
    return .{ .fd = 1 };
}

pub fn getStdErr() StdFile {
    return .{ .fd = 2 };
}

pub const Clock = enum {
    real,
    awake,
    boot,
    cpu_process,
    cpu_thread,
};

pub const Timestamp = struct {
    nanoseconds: i96,

    pub fn now(_: Io, _: Clock) Timestamp {
        return .{ .nanoseconds = @as(i96, time.milliTimestamp()) * 1_000_000 };
    }

    pub fn toMilliseconds(self: Timestamp) i64 {
        return @intCast(@divTrunc(self.nanoseconds, 1_000_000));
    }

    pub fn toSeconds(self: Timestamp) i64 {
        return @intCast(@divTrunc(self.nanoseconds, 1_000_000_000));
    }
};

pub const Threaded = struct {
    pub const InitOptions = struct {
        environ: process.Environ = .empty,
    };

    /// `gpa` is for what runs concurrently. A write to a closed pipe becomes an error, where the
    /// signal of it would end the program.
    pub fn init(gpa: mem.Allocator, options: InitOptions) Threaded {
        _ = .{ gpa, options };
        switch (builtin.os.tag) {
            .linux, .macos => _ = std.c.signal(std.c.SIGPIPE, &ignoreSignal),
            else => {},
        }
        return .{};
    }

    fn ignoreSignal(_: c_int) callconv(.c) void {}

    pub const init_single_threaded: Threaded = .{};
    var global_instance: Threaded = .init_single_threaded;
    pub const global_single_threaded: *Threaded = &global_instance;

    pub fn io(self: *Threaded) Io {
        _ = self;
        return .{ .seed = @as(u64, @bitCast(time.milliTimestamp())) ^ 0x9e3779b97f4a7c15 };
    }

    pub fn deinit(self: *Threaded) void {
        _ = self;
    }
};

var global_rng_state: u64 = 0x243f6a8885a308d3;

pub fn random(self: Io, buf: []u8) void {
    var x = global_rng_state ^ self.seed;
    if (x == 0) x = 0x9e3779b97f4a7c15;
    var i: usize = 0;
    while (i < buf.len) : (i += 1) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        buf[i] = @truncate(x);
    }
    global_rng_state = x;
}

pub const Writer = @import("Io/Writer.zig");

pub const FixedBufferStream = struct {
    buffer: []u8,
    pos: usize = 0,

    pub const WriteError = error{NoSpaceLeft};

    pub const StreamWriter = struct {
        ctx: *FixedBufferStream,

        pub const Error = WriteError;

        pub fn writeAll(self: StreamWriter, bytes: []const u8) WriteError!void {
            if (self.ctx.pos + bytes.len > self.ctx.buffer.len) return error.NoSpaceLeft;
            if (bytes.len > 0) @memcpy(self.ctx.buffer[self.ctx.pos .. self.ctx.pos + bytes.len], bytes);
            self.ctx.pos += bytes.len;
        }

        pub fn write(self: StreamWriter, bytes: []const u8) WriteError!usize {
            try self.writeAll(bytes);
            return bytes.len;
        }

        pub fn writeByte(self: StreamWriter, byte: u8) WriteError!void {
            if (self.ctx.pos >= self.ctx.buffer.len) return error.NoSpaceLeft;
            self.ctx.buffer[self.ctx.pos] = byte;
            self.ctx.pos += 1;
        }

        pub fn writeByteNTimes(self: StreamWriter, byte: u8, n: usize) WriteError!void {
            if (self.ctx.pos + n > self.ctx.buffer.len) return error.NoSpaceLeft;
            if (n > 0) @memset(self.ctx.buffer[self.ctx.pos .. self.ctx.pos + n], byte);
            self.ctx.pos += n;
        }

        pub fn print(self: StreamWriter, comptime format_str: []const u8, args: anytype) WriteError!void {
            const s = try fmt.bufPrint(self.ctx.buffer[self.ctx.pos..], format_str, args);
            self.ctx.pos += s.len;
        }
    };

    pub fn writer(self: *FixedBufferStream) StreamWriter {
        return .{ .ctx = self };
    }

    pub fn getWritten(self: FixedBufferStream) []u8 {
        return self.buffer[0..self.pos];
    }

    pub fn reset(self: *FixedBufferStream) void {
        self.pos = 0;
    }
};

pub fn fixedBufferStream(buffer: []u8) FixedBufferStream {
    return .{ .buffer = buffer, .pos = 0 };
}

pub const Limit = enum(usize) {
    nothing = 0,
    unlimited = math.maxInt(usize),
    _,

    pub fn limited(n: usize) Limit {
        return @enumFromInt(n);
    }
};

pub const File = @import("Io/File.zig");

pub const Dir = @import("Io/Dir.zig");
