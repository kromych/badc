const builtin = @import("builtin");
const std = @import("std");
const c = std.c;
const fmt = std.fmt;
const Io = std.Io;
const lang = std.lang;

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
    lang.panic.call(msg, ret_addr);
}

pub fn defaultPanic(msg: []const u8, first_trace_addr: ?usize) noreturn {
    _ = first_trace_addr;
    if (builtin.os.tag == .freestanding) {
        @trap();
    }
    for ([_][]const u8{ "panic: ", msg, "\n" }) |part| Io.File.writeFd(2, part) catch break;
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
        Io.File.writeFd(2, msg) catch {};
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
pub fn printAfter(prefix: []const u8, comptime format_str: []const u8, args: anytype) void {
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
