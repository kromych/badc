//! UTF-16, and the forms WTF-16 and WTF-8 that also have surrogates without a partner: names and
//! texts of Windows can have some.
const std = @import("std");
const mem = std.mem;
const Allocator = mem.Allocator;
const assert = std.debug.assert;
const unicode = std.unicode;

pub fn isSurrogateCodepoint(c: u21) bool {
    return c >= 0xd800 and c <= 0xdfff;
}

pub fn utf16IsHighSurrogate(c: u16) bool {
    return c & ~@as(u16, 0x03ff) == 0xd800;
}

pub fn utf16IsLowSurrogate(c: u16) bool {
    return c & ~@as(u16, 0x03ff) == 0xdc00;
}

pub fn utf16CodepointSequenceLength(c: u21) !u2 {
    if (c <= 0xffff) return 1;
    if (c <= 0x10ffff) return 2;
    return error.CodepointTooLarge;
}

pub fn utf16CodeUnitSequenceLength(first_code_unit: u16) !u2 {
    if (utf16IsHighSurrogate(first_code_unit)) return 2;
    if (utf16IsLowSurrogate(first_code_unit)) return error.Utf16InvalidStartCodeUnit;
    return 1;
}

pub fn utf16DecodeSurrogatePair(surrogate_pair: []const u16) !u21 {
    assert(surrogate_pair.len >= 2);
    assert(utf16IsHighSurrogate(surrogate_pair[0]));
    const high_half: u21 = surrogate_pair[0];
    const low_half = surrogate_pair[1];
    if (!utf16IsLowSurrogate(low_half)) return error.ExpectedSecondSurrogateHalf;
    return 0x10000 + ((high_half & 0x03ff) << 10) | (low_half & 0x03ff);
}

/// The code points of UTF-16. A surrogate without a partner is an error.
pub const Utf16LeIterator = struct {
    units: []const u16,
    i: usize,

    pub fn init(s: []const u16) Utf16LeIterator {
        return .{ .units = s, .i = 0 };
    }

    pub const NextCodepointError = error{ DanglingSurrogateHalf, ExpectedSecondSurrogateHalf, UnexpectedSecondSurrogateHalf };

    pub fn nextCodepoint(it: *Utf16LeIterator) NextCodepointError!?u21 {
        if (it.i == it.units.len) return null;
        const first = mem.littleToNative(u16, it.units[it.i]);
        it.i += 1;
        if (utf16IsLowSurrogate(first)) return error.UnexpectedSecondSurrogateHalf;
        if (!utf16IsHighSurrogate(first)) return first;
        if (it.i == it.units.len) return error.DanglingSurrogateHalf;
        const codepoint = try utf16DecodeSurrogatePair(&.{ first, mem.littleToNative(u16, it.units[it.i]) });
        it.i += 1;
        return codepoint;
    }
};

/// The code points of WTF-16. A surrogate without a partner is one of them.
pub const Wtf16LeIterator = struct {
    units: Utf16LeIterator,

    pub fn init(s: []const u16) Wtf16LeIterator {
        return .{ .units = .init(s) };
    }

    pub fn nextCodepoint(it: *Wtf16LeIterator) ?u21 {
        const start = it.units.i;
        return it.units.nextCodepoint() catch {
            it.units.i = start + 1;
            return mem.littleToNative(u16, it.units.units[start]);
        };
    }
};

pub fn utf16CountCodepoints(utf16le: []const u16) !usize {
    var len: usize = 0;
    var it: Utf16LeIterator = .init(utf16le);
    while (try it.nextCodepoint()) |_| len += 1;
    return len;
}

pub fn wtf8Encode(c: u21, out: []u8) error{CodepointTooLarge}!u3 {
    if (!isSurrogateCodepoint(c)) return unicode.utf8Encode(c, out) catch |err| switch (err) {
        error.Utf8CannotEncodeSurrogateHalf => unreachable,
        error.CodepointTooLarge => |e| e,
    };
    out[0..3].* = .{ @intCast(0xe0 | c >> 12), @intCast(0x80 | (c >> 6 & 0x3f)), @intCast(0x80 | (c & 0x3f)) };
    return 3;
}

const Wtf8DecodeError = error{ Utf8ExpectedContinuation, Utf8OverlongEncoding, Utf8CodepointTooLarge };

/// The code point of `bytes`, whose length is that of its sequence.
pub fn wtf8Decode(bytes: []const u8) Wtf8DecodeError!u21 {
    return unicode.utf8Decode(bytes) catch |err| switch (err) {
        error.Utf8EncodesSurrogateHalf => @as(u21, bytes[0] & 0x0f) << 12 | @as(u21, bytes[1] & 0x3f) << 6 | (bytes[2] & 0x3f),
        else => |e| e,
    };
}

pub fn wtf8ValidateSlice(input: []const u8) bool {
    var i: usize = 0;
    while (i < input.len) {
        const len = unicode.utf8ByteSequenceLength(input[i]) catch return false;
        if (i + len > input.len) return false;
        _ = wtf8Decode(input[i..][0..len]) catch return false;
        i += len;
    }
    return true;
}

pub const Wtf8View = struct {
    bytes: []const u8,

    pub fn init(s: []const u8) error{InvalidWtf8}!Wtf8View {
        if (!wtf8ValidateSlice(s)) return error.InvalidWtf8;
        return initUnchecked(s);
    }

    pub fn initUnchecked(s: []const u8) Wtf8View {
        return .{ .bytes = s };
    }

    pub inline fn initComptime(comptime s: []const u8) Wtf8View {
        return comptime init(s) catch @compileError("invalid wtf8");
    }

    pub fn iterator(s: Wtf8View) Wtf8Iterator {
        return .{ .bytes = s.bytes, .i = 0 };
    }
};

pub const Wtf8Iterator = struct {
    bytes: []const u8,
    i: usize,

    pub fn nextCodepointSlice(it: *Wtf8Iterator) ?[]const u8 {
        if (it.i >= it.bytes.len) return null;
        const len = unicode.utf8ByteSequenceLength(it.bytes[it.i]) catch unreachable;
        it.i += len;
        return it.bytes[it.i - len .. it.i];
    }

    pub fn nextCodepoint(it: *Wtf8Iterator) ?u21 {
        const slice = it.nextCodepointSlice() orelse return null;
        return wtf8Decode(slice) catch unreachable;
    }

    /// The next `n` code points, or those that are left.
    pub fn peek(it: *Wtf8Iterator, n: usize) []const u8 {
        const start = it.i;
        defer it.i = start;
        for (0..n) |_| _ = it.nextCodepointSlice() orelse break;
        return it.bytes[start..it.i];
    }

    pub fn peekCodepoint(it: *Wtf8Iterator) ?u21 {
        const start = it.i;
        defer it.i = start;
        return it.nextCodepoint();
    }
};

fn appendUtf16(out: []u16, at: usize, codepoint: u21) usize {
    if (codepoint < 0x10000) {
        out[at] = mem.nativeToLittle(u16, @intCast(codepoint));
        return at + 1;
    }
    out[at] = mem.nativeToLittle(u16, @intCast(0xd800 + (codepoint - 0x10000 >> 10)));
    out[at + 1] = mem.nativeToLittle(u16, @intCast(0xdc00 + (codepoint & 0x3ff)));
    return at + 2;
}

/// Returns the number of code units, for which `utf16le` has to have room.
pub fn utf8ToUtf16Le(utf16le: []u16, utf8: []const u8) error{InvalidUtf8}!usize {
    if (!unicode.utf8ValidateSlice(utf8)) return error.InvalidUtf8;
    return wtf8ToWtf16Le(utf16le, utf8) catch unreachable;
}

/// Returns the number of code units, for which `wtf16le` has to have room.
pub fn wtf8ToWtf16Le(wtf16le: []u16, wtf8: []const u8) error{InvalidWtf8}!usize {
    var it = (try Wtf8View.init(wtf8)).iterator();
    var len: usize = 0;
    while (it.nextCodepoint()) |codepoint| len = appendUtf16(wtf16le, len, codepoint);
    return len;
}

pub fn calcUtf16LeLen(utf8: []const u8) !usize {
    var i: usize = 0;
    var len: usize = 0;
    while (i < utf8.len) {
        const n = try unicode.utf8ByteSequenceLength(utf8[i]);
        len += if (try unicode.utf8Decode(utf8[i..][0..n]) < 0x10000) 1 else 2;
        i += n;
    }
    return len;
}

pub fn calcWtf16LeLen(wtf8: []const u8) !usize {
    var i: usize = 0;
    var len: usize = 0;
    while (i < wtf8.len) {
        const n = try unicode.utf8ByteSequenceLength(wtf8[i]);
        len += if (try wtf8Decode(wtf8[i..][0..n]) < 0x10000) 1 else 2;
        i += n;
    }
    return len;
}

pub fn calcWtf8Len(wtf16le: []const u16) usize {
    var it: Wtf16LeIterator = .init(wtf16le);
    var len: usize = 0;
    while (it.nextCodepoint()) |codepoint| len += unicode.utf8CodepointSequenceLength(codepoint) catch unreachable;
    return len;
}

pub fn utf8ToUtf16LeAlloc(allocator: Allocator, utf8: []const u8) error{ InvalidUtf8, OutOfMemory }![]u16 {
    if (!unicode.utf8ValidateSlice(utf8)) return error.InvalidUtf8;
    return wtf8ToWtf16LeAlloc(allocator, utf8) catch |err| switch (err) {
        error.InvalidWtf8 => unreachable,
        error.OutOfMemory => |e| e,
    };
}

pub fn utf8ToUtf16LeAllocZ(allocator: Allocator, utf8: []const u8) error{ InvalidUtf8, OutOfMemory }![:0]u16 {
    if (!unicode.utf8ValidateSlice(utf8)) return error.InvalidUtf8;
    return wtf8ToWtf16LeAllocZ(allocator, utf8) catch |err| switch (err) {
        error.InvalidWtf8 => unreachable,
        error.OutOfMemory => |e| e,
    };
}

pub fn wtf8ToWtf16LeAlloc(allocator: Allocator, wtf8: []const u8) error{ InvalidWtf8, OutOfMemory }![]u16 {
    const out = try allocator.alloc(u16, calcWtf16LeLen(wtf8) catch return error.InvalidWtf8);
    assert((wtf8ToWtf16Le(out, wtf8) catch unreachable) == out.len);
    return out;
}

pub fn wtf8ToWtf16LeAllocZ(allocator: Allocator, wtf8: []const u8) error{ InvalidWtf8, OutOfMemory }![:0]u16 {
    const out = try allocator.allocSentinel(u16, calcWtf16LeLen(wtf8) catch return error.InvalidWtf8, 0);
    assert((wtf8ToWtf16Le(out, wtf8) catch unreachable) == out.len);
    return out;
}

/// Returns the number of bytes, for which `wtf8` has to have room.
pub fn wtf16LeToWtf8(wtf8: []u8, wtf16le: []const u16) usize {
    var it: Wtf16LeIterator = .init(wtf16le);
    var len: usize = 0;
    while (it.nextCodepoint()) |codepoint| len += wtf8Encode(codepoint, wtf8[len..]) catch unreachable;
    return len;
}

pub fn wtf16LeToWtf8Alloc(allocator: Allocator, wtf16le: []const u16) Allocator.Error![]u8 {
    const out = try allocator.alloc(u8, calcWtf8Len(wtf16le));
    assert(wtf16LeToWtf8(out, wtf16le) == out.len);
    return out;
}

pub fn wtf16LeToWtf8AllocZ(allocator: Allocator, wtf16le: []const u16) Allocator.Error![:0]u8 {
    const out = try allocator.allocSentinel(u8, calcWtf8Len(wtf16le), 0);
    assert(wtf16LeToWtf8(out, wtf16le) == out.len);
    return out;
}

pub const Utf16LeToUtf8Error = Utf16LeIterator.NextCodepointError;
pub const Utf16LeToUtf8AllocError = Allocator.Error || Utf16LeToUtf8Error;

/// Returns the number of bytes, for which `utf8` has to have room.
pub fn utf16LeToUtf8(utf8: []u8, utf16le: []const u16) Utf16LeToUtf8Error!usize {
    var it: Utf16LeIterator = .init(utf16le);
    var len: usize = 0;
    while (try it.nextCodepoint()) |codepoint| len += unicode.utf8Encode(codepoint, utf8[len..]) catch unreachable;
    return len;
}

pub fn utf16LeToUtf8Alloc(allocator: Allocator, utf16le: []const u16) Utf16LeToUtf8AllocError![]u8 {
    _ = try utf16CountCodepoints(utf16le);
    return wtf16LeToWtf8Alloc(allocator, utf16le);
}

pub fn utf16LeToUtf8AllocZ(allocator: Allocator, utf16le: []const u16) Utf16LeToUtf8AllocError![:0]u8 {
    _ = try utf16CountCodepoints(utf16le);
    return wtf16LeToWtf8AllocZ(allocator, utf16le);
}

pub fn utf8ToUtf16LeStringLiteral(comptime utf8: []const u8) *const [calcUtf16LeLen(utf8) catch |err| @compileError(@errorName(err)):0]u16 {
    return wtf8ToWtf16LeStringLiteral(utf8);
}

pub fn wtf8ToWtf16LeStringLiteral(comptime wtf8: []const u8) *const [calcWtf16LeLen(wtf8) catch |err| @compileError(@errorName(err)):0]u16 {
    return comptime blk: {
        var wtf16le: [calcWtf16LeLen(wtf8) catch unreachable:0]u16 = @splat(0);
        assert((wtf8ToWtf16Le(&wtf16le, wtf8) catch unreachable) == wtf16le.len);
        const final = wtf16le;
        break :blk &final;
    };
}

fn formatUtf16Le(utf16le: []const u16, writer: *std.Io.Writer) std.Io.Writer.Error!void {
    var it: Utf16LeIterator = .init(utf16le);
    while (it.nextCodepoint() catch 0xfffd) |codepoint| try writer.printUnicodeCodepoint(codepoint);
}

/// Prints `utf16le` with `{f}`. What is no UTF-16 is U+FFFD.
pub fn fmtUtf16Le(utf16le: []const u16) std.fmt.Alt([]const u16, formatUtf16Le) {
    return .{ .data = utf16le };
}
