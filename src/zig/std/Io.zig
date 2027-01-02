const Io = @This();

const builtin = @import("builtin");
const std = @import("std");
const mem = std.mem;
const process = std.process;
const math = std.math;
const fmt = std.fmt;
const time = std.time;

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
    /// The time since the start of 1970 in UTC. Somebody can set it.
    real,
    /// Goes on from some point in the past, without the time that the system sleeps where the
    /// system tells it apart.
    awake,
    /// The same with that time.
    boot,
    /// The time that processors have worked for the process, in it and in the system.
    cpu_process,
    /// The same for the thread.
    cpu_thread,

    pub const ResolutionError = error{ ClockUnavailable, Unexpected };

    pub fn now(clock: Clock, _: Io) Timestamp {
        return .{ .nanoseconds = std.os.clockNow(clock) orelse return .zero };
    }

    /// The time from one value of the clock to the next.
    pub fn resolution(clock: Clock, _: Io) ResolutionError!Duration {
        return .{ .nanoseconds = std.os.clockResolution(clock) orelse return error.ClockUnavailable };
    }
};

pub const Timestamp = struct {
    nanoseconds: i96,

    pub const zero: Timestamp = .{ .nanoseconds = 0 };

    /// A clock that the system lacks gives zero.
    pub fn now(io: Io, clock: Clock) Timestamp {
        return clock.now(io);
    }

    pub fn untilNow(self: Timestamp, io: Io, clock: Clock) Duration {
        return self.durationTo(clock.now(io));
    }

    pub fn durationTo(from: Timestamp, to: Timestamp) Duration {
        return .{ .nanoseconds = to.nanoseconds - from.nanoseconds };
    }

    pub fn addDuration(from: Timestamp, duration: Duration) Timestamp {
        return .{ .nanoseconds = from.nanoseconds + duration.nanoseconds };
    }

    pub fn subDuration(from: Timestamp, duration: Duration) Timestamp {
        return .{ .nanoseconds = from.nanoseconds - duration.nanoseconds };
    }

    pub fn fromNanoseconds(n: i96) Timestamp {
        return .{ .nanoseconds = n };
    }

    pub fn toNanoseconds(self: Timestamp) i96 {
        return self.nanoseconds;
    }

    pub fn toMicroseconds(self: Timestamp) i64 {
        return @intCast(@divTrunc(self.nanoseconds, time.ns_per_us));
    }

    pub fn toMilliseconds(self: Timestamp) i64 {
        return @intCast(@divTrunc(self.nanoseconds, time.ns_per_ms));
    }

    pub fn toSeconds(self: Timestamp) i64 {
        return @intCast(@divTrunc(self.nanoseconds, time.ns_per_s));
    }
};

pub const Duration = struct {
    nanoseconds: i96,

    pub const zero: Duration = .{ .nanoseconds = 0 };
    pub const max: Duration = .{ .nanoseconds = math.maxInt(i96) };

    pub fn fromNanoseconds(n: i96) Duration {
        return .{ .nanoseconds = n };
    }

    pub fn fromMicroseconds(n: i64) Duration {
        return .{ .nanoseconds = @as(i96, n) * time.ns_per_us };
    }

    pub fn fromMilliseconds(n: i64) Duration {
        return .{ .nanoseconds = @as(i96, n) * time.ns_per_ms };
    }

    pub fn fromSeconds(n: i64) Duration {
        return .{ .nanoseconds = @as(i96, n) * time.ns_per_s };
    }

    pub fn toNanoseconds(self: Duration) i96 {
        return self.nanoseconds;
    }

    pub fn toMicroseconds(self: Duration) i64 {
        return @intCast(@divTrunc(self.nanoseconds, time.ns_per_us));
    }

    pub fn toMilliseconds(self: Duration) i64 {
        return @intCast(@divTrunc(self.nanoseconds, time.ns_per_ms));
    }

    pub fn toSeconds(self: Duration) i64 {
        return @intCast(@divTrunc(self.nanoseconds, time.ns_per_s));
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
        return .{};
    }

    pub fn deinit(self: *Threaded) void {
        _ = self;
    }
};

pub const RandomSecureError = error{EntropyUnavailable};

/// Fills `buffer` from the generator of the system, whose bytes nobody can predict.
pub fn randomSecure(_: Io, buffer: []u8) RandomSecureError!void {
    try std.os.getRandomBytes(buffer);
}

/// The same for a caller that cannot go on without the bytes.
pub fn random(io: Io, buffer: []u8) void {
    io.randomSecure(buffer) catch @panic("the system has no random bytes");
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
