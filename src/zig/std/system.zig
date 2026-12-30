/// Writes `bytes` to the file descriptor `fd` as they are, in as many parts
/// as the system takes them. The C runtime of Windows writes descriptors 0 to
/// 2 in text mode, turning each `\n` into `\r\n`; Zig writes through the
/// file's handle with `WriteFile`, as this does.
fn writeFd(fd: c_int, bytes: []const u8) Io.Writer.Error!void {
    if (_builtin.os.tag == .freestanding) return;
    var rest = bytes;
    while (rest.len > 0) {
        if (_builtin.os.tag == .windows) {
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

pub const c = struct {
    pub extern "c" fn malloc(size: usize) ?*anyopaque;
    pub extern "c" fn calloc(nmemb: usize, size: usize) ?*anyopaque;
    pub extern "c" fn realloc(ptr: ?*anyopaque, size: usize) ?*anyopaque;
    pub extern "c" fn free(ptr: ?*anyopaque) void;
    pub extern "c" fn memcpy(dst: *anyopaque, src: *const anyopaque, n: usize) *anyopaque;
    pub extern "c" fn memmove(dst: *anyopaque, src: *const anyopaque, n: usize) *anyopaque;
    pub extern "c" fn memset(dst: *anyopaque, c_val: c_int, n: usize) *anyopaque;
    pub extern "c" fn memcmp(a: *const anyopaque, b: *const anyopaque, n: usize) c_int;
    pub extern "c" fn strlen(s: [*:0]const u8) usize;
    pub extern "c" fn exit(status: c_int) noreturn;
    pub extern "c" fn abort() noreturn;
    pub extern "c" fn putchar(ch: c_int) c_int;
    pub extern "c" fn puts(s: [*:0]const u8) c_int;
    pub extern "c" fn printf(fmt: [*:0]const u8, ...) c_int;
    pub extern "c" fn snprintf(buf: [*]u8, size: usize, fmt: [*:0]const u8, ...) c_int;
    pub extern "c" fn time(t: ?*i64) i64;
    pub extern "c" fn write(fd: c_int, buf: *const anyopaque, count: usize) isize;
    pub extern "c" fn _get_osfhandle(fd: c_int) isize;
    pub extern "c" fn read(fd: c_int, buf: *anyopaque, count: usize) isize;
    pub extern "c" fn fopen(path: [*:0]const u8, mode: [*:0]const u8) ?*anyopaque;
    pub extern "c" fn fclose(stream: *anyopaque) c_int;
    pub extern "c" fn fread(ptr: *anyopaque, size: usize, nmemb: usize, stream: *anyopaque) usize;
    pub extern "c" fn fwrite(ptr: *const anyopaque, size: usize, nmemb: usize, stream: *anyopaque) usize;
    pub extern "c" fn fseek(stream: *anyopaque, offset: c_long, whence: c_int) c_int;
    pub extern "c" fn ftell(stream: *anyopaque) c_long;
    pub extern "c" fn sin(x: f64) f64;
    pub extern "c" fn cos(x: f64) f64;
    pub extern "c" fn tan(x: f64) f64;
    pub extern "c" fn asin(x: f64) f64;
    pub extern "c" fn acos(x: f64) f64;
    pub extern "c" fn atan(x: f64) f64;
    pub extern "c" fn atan2(y: f64, x: f64) f64;
    pub extern "c" fn sinh(x: f64) f64;
    pub extern "c" fn cosh(x: f64) f64;
    pub extern "c" fn tanh(x: f64) f64;
    pub extern "c" fn exp(x: f64) f64;
    pub extern "c" fn exp2(x: f64) f64;
    pub extern "c" fn log(x: f64) f64;
    pub extern "c" fn log2(x: f64) f64;
    pub extern "c" fn log10(x: f64) f64;
    pub extern "c" fn pow(x: f64, y: f64) f64;
    pub extern "c" fn sqrt(x: f64) f64;
    pub extern "c" fn cbrt(x: f64) f64;
    pub extern "c" fn fabs(x: f64) f64;
    pub extern "c" fn floor(x: f64) f64;
    pub extern "c" fn ceil(x: f64) f64;
    pub extern "c" fn round(x: f64) f64;
    pub extern "c" fn trunc(x: f64) f64;
    pub extern "c" fn fmod(x: f64, y: f64) f64;
    pub extern "c" fn hypot(x: f64, y: f64) f64;
    pub extern "c" fn copysign(x: f64, y: f64) f64;
    pub extern "c" fn sinf(x: f32) f32;
    pub extern "c" fn cosf(x: f32) f32;
    pub extern "c" fn tanf(x: f32) f32;
    pub extern "c" fn asinf(x: f32) f32;
    pub extern "c" fn acosf(x: f32) f32;
    pub extern "c" fn atanf(x: f32) f32;
    pub extern "c" fn atan2f(y: f32, x: f32) f32;
    pub extern "c" fn expf(x: f32) f32;
    pub extern "c" fn exp2f(x: f32) f32;
    pub extern "c" fn logf(x: f32) f32;
    pub extern "c" fn log2f(x: f32) f32;
    pub extern "c" fn log10f(x: f32) f32;
    pub extern "c" fn powf(x: f32, y: f32) f32;
    pub extern "c" fn sqrtf(x: f32) f32;
    pub extern "c" fn fabsf(x: f32) f32;
    pub extern "c" fn floorf(x: f32) f32;
    pub extern "c" fn ceilf(x: f32) f32;
    pub extern "c" fn roundf(x: f32) f32;
    pub extern "c" fn truncf(x: f32) f32;
    pub extern "c" fn fmodf(x: f32, y: f32) f32;
    pub extern "c" fn copysignf(x: f32, y: f32) f32;
    pub extern "c" fn strtod(nptr: [*:0]const u8, endptr: ?*[*]const u8) f64;
};

pub const debug = struct {
    pub fn assert(ok: bool) void {
        if (!ok) @panic("assertion failure");
    }

    // Zig's `SafetyLock` as it is without runtime safety: it checks nothing.
    pub const SafetyLock = struct {
        state: State = .unknown,

        pub const State = enum { unknown };

        pub fn lock(l: *SafetyLock) void { _ = l; }
        pub fn unlock(l: *SafetyLock) void { _ = l; }
        pub fn lockShared(l: *SafetyLock) void { _ = l; }
        pub fn unlockShared(l: *SafetyLock) void { _ = l; }
        pub fn assertUnlocked(l: SafetyLock) void { _ = l; }
        pub fn assertLocked(l: SafetyLock) void { _ = l; }
        pub fn assertLockedShared(l: SafetyLock) void { _ = l; }
    };

    pub fn panic(comptime format_str: []const u8, args: anytype) noreturn {
        panicExtra(@returnAddress(), format_str, args);
    }

    pub fn panicExtra(ret_addr: ?usize, comptime format_str: []const u8, args: anytype) noreturn {
        const size = 0x1000;
        const trunc_msg = "(msg truncated)";
        var buf: [size + trunc_msg.len]u8 = undefined;
        const msg = fmt.bufPrint(buf[0..size], format_str, args) catch blk: {
            @memcpy(buf[size..], trunc_msg);
            break :blk &buf;
        };
        builtin.panic.call(msg, ret_addr);
    }

    pub fn defaultPanic(msg: []const u8, first_trace_addr: ?usize) noreturn {
        _ = first_trace_addr;
        if (_builtin.os.tag == .freestanding) {
            @trap();
        }
        for ([_][]const u8{ "panic: ", msg, "\n" }) |part| writeFd(2, part) catch break;
        c.abort();
    }

    pub fn FullPanic(comptime panicFn: fn ([]const u8, ?usize) noreturn) type {
        return struct {
            pub const call = panicFn;
            pub fn sentinelMismatch(expected: anytype, found: @TypeOf(expected)) noreturn {
                panicExtra(@returnAddress(), "sentinel mismatch: expected {any}, found {any}", .{ expected, found });
            }
            pub fn unwrapError(err: anyerror) noreturn {
                panicExtra(@returnAddress(), "attempt to unwrap error: {s}", .{@errorName(err)});
            }
            pub fn outOfBounds(index: usize, len: usize) noreturn {
                panicExtra(@returnAddress(), "index out of bounds: index {d}, len {d}", .{ index, len });
            }
            pub fn startGreaterThanEnd(start: usize, end: usize) noreturn {
                panicExtra(@returnAddress(), "start index {d} is larger than end index {d}", .{ start, end });
            }
            pub fn inactiveUnionField(active: anytype, accessed: @TypeOf(active)) noreturn {
                panicExtra(@returnAddress(), "access of union field '{s}' while field '{s}' is active", .{ @tagName(accessed), @tagName(active) });
            }
            pub fn sliceCastLenRemainder(src_len: usize) noreturn {
                panicExtra(@returnAddress(), "slice length '{d}' does not divide exactly into destination elements", .{src_len});
            }
            pub fn reachedUnreachable() noreturn {
                call("reached unreachable code", @returnAddress());
            }
            pub fn unwrapNull() noreturn {
                call("attempt to use null value", @returnAddress());
            }
            pub fn castToNull() noreturn {
                call("cast causes pointer to be null", @returnAddress());
            }
            pub fn incorrectAlignment() noreturn {
                call("incorrect alignment", @returnAddress());
            }
            pub fn invalidErrorCode() noreturn {
                call("invalid error code", @returnAddress());
            }
            pub fn integerOutOfBounds() noreturn {
                call("integer does not fit in destination type", @returnAddress());
            }
            pub fn integerOverflow() noreturn {
                call("integer overflow", @returnAddress());
            }
            pub fn shlOverflow() noreturn {
                call("left shift overflowed bits", @returnAddress());
            }
            pub fn shrOverflow() noreturn {
                call("right shift overflowed bits", @returnAddress());
            }
            pub fn divideByZero() noreturn {
                call("division by zero", @returnAddress());
            }
            pub fn exactDivisionRemainder() noreturn {
                call("exact division produced remainder", @returnAddress());
            }
            pub fn integerPartOutOfBounds() noreturn {
                call("integer part of floating point value out of bounds", @returnAddress());
            }
            pub fn corruptSwitch() noreturn {
                call("switch on corrupt value", @returnAddress());
            }
            pub fn shiftRhsTooBig() noreturn {
                call("shift amount is greater than the type size", @returnAddress());
            }
            pub fn invalidEnumValue() noreturn {
                call("invalid enum value", @returnAddress());
            }
            pub fn forLenMismatch() noreturn {
                call("for loop over objects with non-equal lengths", @returnAddress());
            }
            pub fn copyLenMismatch() noreturn {
                call("source and destination arguments have non-equal lengths", @returnAddress());
            }
            pub fn memcpyAlias() noreturn {
                call("@memcpy arguments alias", @returnAddress());
            }
            pub fn noreturnReturned() noreturn {
                call("'noreturn' function returned", @returnAddress());
            }
        };
    }

    pub const simple_panic = struct {
        pub fn call(msg: []const u8, ra: ?usize) noreturn {
            _ = ra;
            writeFd(2, msg) catch {};
            @trap();
        }
        pub fn sentinelMismatch(expected: anytype, found: @TypeOf(expected)) noreturn {
            _ = found;
            call("sentinel mismatch", null);
        }
        pub fn unwrapError(err: anyerror) noreturn {
            _ = &err;
            call("attempt to unwrap error", null);
        }
        pub fn outOfBounds(index: usize, len: usize) noreturn {
            _ = index;
            _ = len;
            call("index out of bounds", null);
        }
        pub fn startGreaterThanEnd(start: usize, end: usize) noreturn {
            _ = start;
            _ = end;
            call("start index is larger than end index", null);
        }
        pub fn inactiveUnionField(active: anytype, accessed: @TypeOf(active)) noreturn {
            _ = accessed;
            call("access of inactive union field", null);
        }
        pub fn sliceCastLenRemainder(src_len: usize) noreturn {
            _ = src_len;
            call("slice length does not divide exactly into destination elements", null);
        }
        pub fn reachedUnreachable() noreturn {
            call("reached unreachable code", null);
        }
        pub fn unwrapNull() noreturn {
            call("attempt to use null value", null);
        }
        pub fn castToNull() noreturn {
            call("cast causes pointer to be null", null);
        }
        pub fn incorrectAlignment() noreturn {
            call("incorrect alignment", null);
        }
        pub fn invalidErrorCode() noreturn {
            call("invalid error code", null);
        }
        pub fn integerOutOfBounds() noreturn {
            call("integer does not fit in destination type", null);
        }
        pub fn integerOverflow() noreturn {
            call("integer overflow", null);
        }
        pub fn shlOverflow() noreturn {
            call("left shift overflowed bits", null);
        }
        pub fn shrOverflow() noreturn {
            call("right shift overflowed bits", null);
        }
        pub fn divideByZero() noreturn {
            call("division by zero", null);
        }
        pub fn exactDivisionRemainder() noreturn {
            call("exact division produced remainder", null);
        }
        pub fn integerPartOutOfBounds() noreturn {
            call("integer part of floating point value out of bounds", null);
        }
        pub fn corruptSwitch() noreturn {
            call("switch on corrupt value", null);
        }
        pub fn shiftRhsTooBig() noreturn {
            call("shift amount is greater than the type size", null);
        }
        pub fn invalidEnumValue() noreturn {
            call("invalid enum value", null);
        }
        pub fn forLenMismatch() noreturn {
            call("for loop over objects with non-equal lengths", null);
        }
        pub fn copyLenMismatch() noreturn {
            call("source and destination have non-equal lengths", null);
        }
        pub fn memcpyAlias() noreturn {
            call("@memcpy arguments alias", null);
        }
        pub fn noreturnReturned() noreturn {
            call("'noreturn' function returned", null);
        }
    };

    pub const no_panic = struct {
        pub fn call(_: []const u8, _: ?usize) noreturn {
            @trap();
        }
        pub fn sentinelMismatch(_: anytype, _: anytype) noreturn {
            @trap();
        }
        pub fn unwrapError(_: anyerror) noreturn {
            @trap();
        }
        pub fn outOfBounds(_: usize, _: usize) noreturn {
            @trap();
        }
        pub fn startGreaterThanEnd(_: usize, _: usize) noreturn {
            @trap();
        }
        pub fn inactiveUnionField(_: anytype, _: anytype) noreturn {
            @trap();
        }
        pub fn sliceCastLenRemainder(_: usize) noreturn {
            @trap();
        }
        pub fn reachedUnreachable() noreturn {
            @trap();
        }
        pub fn unwrapNull() noreturn {
            @trap();
        }
        pub fn castToNull() noreturn {
            @trap();
        }
        pub fn incorrectAlignment() noreturn {
            @trap();
        }
        pub fn invalidErrorCode() noreturn {
            @trap();
        }
        pub fn integerOutOfBounds() noreturn {
            @trap();
        }
        pub fn integerOverflow() noreturn {
            @trap();
        }
        pub fn shlOverflow() noreturn {
            @trap();
        }
        pub fn shrOverflow() noreturn {
            @trap();
        }
        pub fn divideByZero() noreturn {
            @trap();
        }
        pub fn exactDivisionRemainder() noreturn {
            @trap();
        }
        pub fn integerPartOutOfBounds() noreturn {
            @trap();
        }
        pub fn corruptSwitch() noreturn {
            @trap();
        }
        pub fn shiftRhsTooBig() noreturn {
            @trap();
        }
        pub fn invalidEnumValue() noreturn {
            @trap();
        }
        pub fn forLenMismatch() noreturn {
            @trap();
        }
        pub fn copyLenMismatch() noreturn {
            @trap();
        }
        pub fn memcpyAlias() noreturn {
            @trap();
        }
        pub fn noreturnReturned() noreturn {
            @trap();
        }
    };

    pub fn print(comptime format_str: []const u8, args: anytype) void {
        printAfter("", format_str, args);
    }

    /// Writes `prefix` and the formatted `args` to stderr.
    fn printAfter(prefix: []const u8, comptime format_str: []const u8, args: anytype) void {
        var buf: [4096]u8 = undefined;
        var out = Io.File.stderr().writer(.{}, &buf);
        out.interface.writeAll(prefix) catch return;
        out.interface.print(format_str, args) catch return;
        out.interface.flush() catch {};
    }

    pub const Terminal = struct {
        writer: *Io.Writer,
    };

    pub const LockedStderr = struct {
        file_writer: Io.File.Writer,

        pub fn terminal(self: *LockedStderr) Terminal {
            return .{ .writer = &self.file_writer.interface };
        }
    };

    var global_locked_stderr: LockedStderr = .{ .file_writer = Io.File.stderr().writer(.{}, &.{}) };

    pub fn lockStderr(buf: []u8) *LockedStderr {
        global_locked_stderr.file_writer.interface.buffer = buf;
        return &global_locked_stderr;
    }

    pub fn unlockStderr() void {
        const w = &global_locked_stderr.file_writer.interface;
        w.flush() catch {};
        w.end = 0;
        w.buffer = &.{};
    }
};

pub const log = struct {
    pub const Level = enum {
        err,
        warn,
        info,
        debug,

        pub fn asText(comptime self: Level) []const u8 {
            return switch (self) {
                .err => "error",
                .warn => "warning",
                .info => "info",
                .debug => "debug",
            };
        }
    };

    pub const default_level: Level = if (_builtin.mode == .debug) .debug else .info;
    pub const default_log_scope = .default;
    pub const default = scoped(default_log_scope);
    pub const err = default.err;
    pub const warn = default.warn;
    pub const info = default.info;
    pub const debug = default.debug;

    pub fn logEnabled(comptime level: Level, comptime scope: @EnumLiteral()) bool {
        _ = scope;
        return @backingInt(level) <= @backingInt(default_level);
    }

    pub fn defaultLog(comptime level: Level, comptime scope: @EnumLiteral(), comptime format_str: []const u8, args: anytype) void {
        const scope_text = if (scope == .default) "" else "(" ++ @tagName(scope) ++ ")";
        stderr.printAfter(comptime level.asText() ++ scope_text ++ ": ", format_str ++ "\n", args);
    }

    /// The functions whose messages name `scope`.
    pub fn scoped(comptime scope: @EnumLiteral()) type {
        return struct {
            pub fn err(comptime format_str: []const u8, args: anytype) void {
                message(.err, format_str, args);
            }

            pub fn warn(comptime format_str: []const u8, args: anytype) void {
                message(.warn, format_str, args);
            }

            pub fn info(comptime format_str: []const u8, args: anytype) void {
                message(.info, format_str, args);
            }

            pub fn debug(comptime format_str: []const u8, args: anytype) void {
                message(.debug, format_str, args);
            }

            fn message(comptime level: Level, comptime format_str: []const u8, args: anytype) void {
                if (comptime logEnabled(level, scope)) defaultLog(level, scope, format_str, args);
            }
        };
    }
};

/// `debug` where `log.debug` hides that name.
const stderr = debug;

pub const process = struct {
    pub fn exit(status: u8) noreturn {
        c.exit(status);
    }

    pub fn abort() noreturn {
        c.abort();
    }
};

pub const os = struct {
    pub const windows = struct {
        pub const kernel32 = struct {
            pub extern "kernel32" fn WriteFile(file: isize, buf: [*]const u8, len: u32, written: ?*u32, overlapped: ?*anyopaque) c_int;
            pub fn SetConsoleOutputCP(cp: u32) c_int {
                _ = cp;
                return 1;
            }
        };
    };
};
