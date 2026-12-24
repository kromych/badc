pub const Io = struct {
    seed: u64 = 0x9e3779b97f4a7c15,

    pub const StdWriter = struct {
        fd: c_int,

        pub fn print(self: StdWriter, comptime format_str: []const u8, args: anytype) !void {
            var buf: [4096]u8 = undefined;
            const s = fmt.bufPrint(&buf, format_str, args) catch format_str;
            writeFd(self.fd, s);
        }

        pub fn writeAll(self: StdWriter, bytes: []const u8) !void {
            if (bytes.len > 0) {
                writeFd(self.fd, bytes);
            }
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
        pub const init_single_threaded: Threaded = .{};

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

    pub const Writer = struct {
        buffer: []u8,
        end: usize = 0,
        vtable: ?*const VTable = null,
        allocator: ?mem.Allocator = null,

        pub const Error = error{WriteFailed};

        pub const VTable = struct {
            drain: *const fn (w: *Writer, data: []const []const u8, splat: usize) Error!usize,
        };

        pub fn fixed(buffer: []u8) Writer {
            return .{ .buffer = buffer, .end = 0, .vtable = null, .allocator = null };
        }

        pub fn buffered(self: Writer) []u8 {
            return self.buffer[0..self.end];
        }

        pub fn consume(self: *Writer, n: usize) usize {
            if (n >= self.end) {
                self.end = 0;
            } else {
                const rem = self.end - n;
                @memmove(self.buffer[0..rem], self.buffer[n..self.end]);
                self.end = rem;
            }
            return n;
        }

        fn ensureCapacity(self: *Writer, need: usize) Error!void {
            if (self.end + need <= self.buffer.len) return;
            const alloc = self.allocator orelse return error.WriteFailed;
            var new_cap: usize = if (self.buffer.len == 0) 64 else self.buffer.len * 2;
            while (new_cap < self.end + need) new_cap *= 2;
            const fresh = alloc.alloc(u8, new_cap) catch return error.WriteFailed;
            if (self.end > 0) @memcpy(fresh[0..self.end], self.buffer[0..self.end]);
            if (self.buffer.len > 0) alloc.free(self.buffer);
            self.buffer = fresh;
        }

        pub fn writeAll(self: *Writer, bytes: []const u8) Error!void {
            if (self.vtable) |vt| {
                var rem = bytes;
                while (rem.len > 0) {
                    const data = [1][]const u8{rem};
                    const n = try vt.drain(self, &data, 1);
                    if (n == 0) return error.WriteFailed;
                    rem = rem[if (n <= rem.len) n else rem.len ..];
                }
                return;
            }
            try self.ensureCapacity(bytes.len);
            if (bytes.len > 0) @memcpy(self.buffer[self.end .. self.end + bytes.len], bytes);
            self.end += bytes.len;
        }

        /// Copies from `file_reader` until `limit` bytes or the end of the file.
        pub fn sendFileAll(self: *Writer, file_reader: *File.Reader, limit: Limit) (Error || File.Reader.Error)!usize {
            var chunk: [4096]u8 = undefined;
            var remaining: usize = @intFromEnum(limit);
            var total: usize = 0;
            while (remaining > 0) {
                const n = try file_reader.readSome(chunk[0..@min(chunk.len, remaining)]);
                if (n == 0) break;
                try self.writeAll(chunk[0..n]);
                total += n;
                remaining -= n;
            }
            return total;
        }

        pub fn write(self: *Writer, bytes: []const u8) Error!usize {
            if (self.vtable) |vt| {
                if (bytes.len == 0) return 0;
                const data = [1][]const u8{bytes};
                return try vt.drain(self, &data, 1);
            }
            try self.writeAll(bytes);
            return bytes.len;
        }

        pub fn writeByte(self: *Writer, byte: u8) Error!void {
            if (self.vtable != null) {
                const b = [1]u8{byte};
                try self.writeAll(&b);
                return;
            }
            try self.ensureCapacity(1);
            self.buffer[self.end] = byte;
            self.end += 1;
        }

        pub fn splatByteAll(self: *Writer, byte: u8, n: usize) Error!void {
            if (self.vtable != null) {
                var i: usize = 0;
                while (i < n) : (i += 1) try self.writeByte(byte);
                return;
            }
            try self.ensureCapacity(n);
            if (n > 0) @memset(self.buffer[self.end .. self.end + n], byte);
            self.end += n;
        }

        pub fn print(self: *Writer, comptime format_str: []const u8, args: anytype) Error!void {
            var tmp: [4096]u8 = undefined;
            const s = fmt.bufPrint(&tmp, format_str, args) catch return error.WriteFailed;
            try self.writeAll(s);
        }

        pub fn flush(self: *Writer) Error!void {
            if (self.vtable) |vt| {
                while (self.end > 0) {
                    const empty_slice = [1][]const u8{""};
                    _ = try vt.drain(self, &empty_slice, 1);
                }
            }
        }

        pub const Discarding = struct {
            writer: Writer,
            count: u64 = 0,

            fn drain(w: *Writer, data: []const []const u8, splat: usize) Error!usize {
                const self: *Discarding = @alignCast(@fieldParentPtr("writer", w));
                var total: usize = 0;
                for (data) |chunk| total += chunk.len;
                if (data.len > 0 and splat > 1) total += data[data.len - 1].len * (splat - 1);
                self.count += total;
                return total;
            }

            pub fn init(buffer: []u8) Discarding {
                return .{
                    .writer = .{
                        .buffer = buffer,
                        .end = 0,
                        .vtable = &.{ .drain = drain },
                    },
                    .count = 0,
                };
            }
        };

        pub const Allocating = struct {
            writer: Writer,

            pub fn init(allocator: mem.Allocator) Allocating {
                return .{
                    .writer = .{
                        .buffer = &.{},
                        .end = 0,
                        .allocator = allocator,
                    },
                };
            }

            pub fn deinit(self: *Allocating) void {
                if (self.writer.allocator) |alloc| {
                    if (self.writer.buffer.len > 0) alloc.free(self.writer.buffer);
                }
                self.writer.buffer = &.{};
                self.writer.end = 0;
            }

            pub fn written(self: Allocating) []u8 {
                return self.writer.buffer[0..self.writer.end];
            }

            pub fn toOwnedSlice(self: *Allocating) mem.Allocator.Error![]u8 {
                const alloc = self.writer.allocator orelse return error.OutOfMemory;
                const out = try alloc.dupe(u8, self.written());
                self.deinit();
                return out;
            }

            pub fn clearRetainingCapacity(self: *Allocating) void {
                self.writer.end = 0;
            }
        };
    };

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
                var tmp: [4096]u8 = undefined;
                const s = fmt.bufPrint(&tmp, format_str, args) catch return error.NoSpaceLeft;
                try self.writeAll(s);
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

    pub const File = struct {
        handle: *anyopaque,

        pub const OpenFlags = fs.File.OpenFlags;
        pub const Stat = fs.File.Stat;

        pub fn stat(self: File, _: Io) !Stat {
            return (fs.File{ .handle = self.handle }).stat();
        }

        pub fn close(self: File, _: Io) void {
            _ = c.fclose(self.handle);
        }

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
                return c.fread(@ptrCast(dest.ptr), 1, dest.len, self.file.handle);
            }
        };
    };

    pub const Dir = struct {
        pub fn cwd() Dir {
            return .{};
        }

        pub fn openFile(_: Dir, _: Io, sub_path: []const u8, flags: File.OpenFlags) !File {
            const f = try fs.cwd().openFile(sub_path, flags);
            return .{ .handle = f.handle };
        }
    };
};

pub const io = Io;

pub const fs = struct {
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
};
