const std = @import("std");
const debug = std.debug;
const mem = std.mem;
const math = std.math;
const ascii = std.ascii;
const Io = std.Io;

pub const ParseIntError = error{ Overflow, InvalidCharacter };
pub const ParseFloatError = error{InvalidCharacter};
pub const BufPrintError = error{NoSpaceLeft};
pub const Case = enum { lower, upper };

pub fn charToDigit(ch: u8, base: u8) error{InvalidCharacter}!u8 {
    const v: u8 = if (ch >= '0' and ch <= '9')
        ch - '0'
    else if (ch >= 'a' and ch <= 'z')
        ch - 'a' + 10
    else if (ch >= 'A' and ch <= 'Z')
        ch - 'A' + 10
    else
        return error.InvalidCharacter;
    if (v >= base) return error.InvalidCharacter;
    return v;
}

pub fn parseInt(comptime T: type, buf: []const u8, base: u8) ParseIntError!T {
    if (buf.len == 0) return error.InvalidCharacter;
    if (buf[0] == '+') return parseIntWithSign(T, buf[1..], base, .pos);
    if (buf[0] == '-') return parseIntWithSign(T, buf[1..], base, .neg);
    return parseIntWithSign(T, buf, base, .pos);
}

fn parseIntWithSign(comptime Result: type, buf: []const u8, base: u8, comptime sign: enum { pos, neg }) ParseIntError!Result {
    if (buf.len == 0) return error.InvalidCharacter;
    var buf_base = base;
    var buf_start = buf;
    if (base == 0) {
        buf_base = 10;
        if (buf.len > 2 and buf[0] == '0') {
            switch (ascii.toLower(buf[1])) {
                'b' => {
                    buf_base = 2;
                    buf_start = buf[2..];
                },
                'o' => {
                    buf_base = 8;
                    buf_start = buf[2..];
                },
                'x' => {
                    buf_base = 16;
                    buf_start = buf[2..];
                },
                else => {},
            }
        }
    }
    const add = switch (sign) {
        .pos => math.add,
        .neg => math.sub,
    };
    const info = @typeInfo(Result);
    const Accumulate = @Int(info.int.signedness, @max(8, info.int.bits));
    var accumulate: Accumulate = 0;
    if (buf_start[0] == '_' or buf_start[buf_start.len - 1] == '_') return error.InvalidCharacter;
    for (buf_start) |ch| {
        if (ch == '_') continue;
        const digit = try charToDigit(ch, buf_base);
        if (accumulate != 0) {
            accumulate = try math.mul(Accumulate, accumulate, math.cast(Accumulate, buf_base) orelse return error.Overflow);
        } else if (sign == .neg) {
            accumulate = math.cast(Accumulate, -@as(i8, @intCast(digit))) orelse return error.Overflow;
            continue;
        }
        accumulate = try add(Accumulate, accumulate, math.cast(Accumulate, digit) orelse return error.Overflow);
    }
    return if (Result == Accumulate)
        accumulate
    else
        math.cast(Result, accumulate) orelse return error.Overflow;
}

pub fn parseUnsigned(comptime T: type, buf: []const u8, base: u8) ParseIntError!T {
    return parseIntWithSign(T, buf, base, .pos);
}

pub fn parseFloat(comptime T: type, s: []const u8) ParseFloatError!T {
    if (@typeInfo(T) != .float) {
        @compileError("Cannot parse a float into a non-floating point type.");
    }
    if (s.len == 0) return error.InvalidCharacter;
    const pf = parse_float;
    var i: usize = 0;
    const negative = s[i] == '-';
    if (s[i] == '-' or s[i] == '+') i += 1;
    if (s.len == i) return error.InvalidCharacter;
    const n = pf.parse.parseNumber(T, s[i..], negative) orelse {
        return pf.parse.parseInfOrNan(T, s[i..], negative) orelse error.InvalidCharacter;
    };
    if (n.hex) return pf.convert_hex.convertHex(T, n);
    if (pf.convert_fast.convertFast(T, n)) |f| return f;
    if (T == f16 or T == f32 or T == f64) {
        // With truncated digits, `mantissa + 1` must round the same.
        if (pf.convert_eisel_lemire.convertEiselLemire(T, n.exponent, n.mantissa)) |bf| {
            if (!n.many_digits) return bf.toFloat(T, n.negative);
            if (pf.convert_eisel_lemire.convertEiselLemire(T, n.exponent, n.mantissa + 1)) |bf2| {
                if (bf.eql(bf2)) return bf.toFloat(T, n.negative);
            }
        }
    }
    return pf.convert_slow.convertSlow(T, s[i..]).toFloat(T, negative);
}

const parse_float = @import("fmt/parse_float.zig");

pub const float = @import("fmt/float.zig");

/// How many levels of an aggregate are printed.
pub const default_max_depth = 3;

pub const Alignment = enum { left, center, right };

pub const Options = struct {
    precision: ?usize = null,
    width: ?usize = null,
    alignment: Alignment = .right,
    fill: u8 = ' ',

    pub fn toNumber(o: Options, mode: Number.Mode, case: Case) Number {
        return .{
            .mode = mode,
            .case = case,
            .precision = o.precision,
            .width = o.width,
            .alignment = o.alignment,
            .fill = o.fill,
        };
    }
};

pub const Number = struct {
    mode: Mode = .decimal,
    case: Case = .lower,
    precision: ?usize = null,
    width: ?usize = null,
    alignment: Alignment = .right,
    fill: u8 = ' ',

    pub const Mode = enum {
        decimal,
        binary,
        octal,
        hex,
        scientific,

        pub fn base(mode: Mode) ?u8 {
            return switch (mode) {
                .decimal => 10,
                .binary => 2,
                .octal => 8,
                .hex => 16,
                .scientific => null,
            };
        }
    };
};

/// What stands between the braces of a format:
/// `{[argument][specifier]:[fill][alignment][width].[precision]}`.
pub const Placeholder = struct {
    specifier_arg: []const u8,
    fill: u8,
    alignment: Alignment,
    arg: Specifier,
    width: Specifier,
    precision: Specifier,

    pub fn parse(comptime bytes: []const u8) Placeholder {
        var parser: Parser = .{ .bytes = bytes, .i = 0 };
        const arg = parser.specifier() catch |err| @compileError(@errorName(err));
        const specifier_arg = parser.until(':');
        _ = parser.char();
        // A fill byte precedes an alignment; without one, a width that
        // starts with a zero is filled with zeros.
        var fill: ?u8 = switch (parser.peek(1) orelse 0) {
            '<', '^', '>' => parser.char(),
            else => null,
        };
        const alignment: ?Alignment = switch (parser.peek(0) orelse 0) {
            '<' => .left,
            '^' => .center,
            '>' => .right,
            else => null,
        };
        if (alignment != null) {
            _ = parser.char();
        } else if (fill == null and parser.peek(0) == '0') {
            fill = '0';
        }
        const width = parser.specifier() catch |err| @compileError(@errorName(err));
        if (parser.char()) |b| {
            if (b != '.') @compileError("expected . or }, found '" ++ &[1]u8{b} ++ "'");
        }
        const precision = parser.specifier() catch |err| @compileError(@errorName(err));
        if (parser.char()) |b| @compileError("extraneous trailing character '" ++ &[1]u8{b} ++ "'");
        return .{
            .specifier_arg = specifier_arg,
            .fill = fill orelse ' ',
            .alignment = alignment orelse .right,
            .arg = arg,
            .width = width,
            .precision = precision,
        };
    }
};

pub const Specifier = union(enum) {
    none,
    number: usize,
    named: []const u8,
};

pub const Parser = struct {
    bytes: []const u8,
    i: usize,

    pub fn number(self: *Parser) ?usize {
        var r: ?usize = null;
        while (self.peek(0)) |byte| : (self.i += 1) {
            if (byte < '0' or byte > '9') break;
            r = (r orelse 0) * 10 + (byte - '0');
        }
        return r;
    }

    pub fn until(self: *Parser, delimiter: u8) []const u8 {
        const start = self.i;
        while (self.i < self.bytes.len and self.bytes[self.i] != delimiter) self.i += 1;
        return self.bytes[start..self.i];
    }

    pub fn char(self: *Parser) ?u8 {
        const byte = self.peek(0) orelse return null;
        self.i += 1;
        return byte;
    }

    pub fn maybe(self: *Parser, byte: u8) bool {
        if (self.peek(0) != byte) return false;
        self.i += 1;
        return true;
    }

    pub fn specifier(self: *Parser) !Specifier {
        if (self.maybe('[')) {
            const arg_name = self.until(']');
            if (!self.maybe(']')) return error.@"Expected closing ]";
            return .{ .named = arg_name };
        }
        if (self.number()) |i| return .{ .number = i };
        return .none;
    }

    pub fn peek(self: *Parser, i: usize) ?u8 {
        const at = self.i + i;
        return if (at < self.bytes.len) self.bytes[at] else null;
    }
};

pub const ArgSetType = u32;

pub const ArgState = struct {
    next_arg: usize = 0,
    used_args: ArgSetType = 0,
    args_len: usize,

    pub fn hasUnusedArgs(self: *ArgState) bool {
        return @popCount(self.used_args) != self.args_len;
    }

    pub fn nextArg(self: *ArgState, arg_index: ?usize) ?usize {
        const index = arg_index orelse self.next_arg;
        if (arg_index == null) self.next_arg += 1;
        if (index >= self.args_len) return null;
        self.used_args |= @as(ArgSetType, 1) << @as(u5, @intCast(index));
        return index;
    }
};

/// A part of a format string: `text`, then the argument `arg` printed as
/// `placeholder` says.
const Piece = struct {
    text: []const u8,
    placeholder: ?Placeholder = null,
    arg: usize = 0,
};

/// The parts of `format`, whose arguments have these names.
pub fn pieces(comptime format: []const u8, comptime names: []const [:0]const u8) []const Piece {
    @setEvalBranchQuota(@as(comptime_int, format.len) * 1000 + 1000);
    if (names.len > @typeInfo(ArgSetType).int.bits) {
        @compileError("32 arguments max are supported per format call");
    }
    var state: ArgState = .{ .args_len = names.len };
    var list: []const Piece = &.{};
    var text: []const u8 = "";
    var i: usize = 0;
    while (i < format.len) {
        const start = i;
        while (i < format.len and format[i] != '{' and format[i] != '}') i += 1;
        if (i + 1 < format.len and format[i + 1] == format[i]) {
            text = text ++ format[start .. i + 1];
            i += 2;
            continue;
        }
        text = text ++ format[start..i];
        if (i == format.len) break;
        if (format[i] == '}') @compileError("missing opening {");
        i += 1;
        const inside = i;
        while (i < format.len and format[i] != '}') i += 1;
        if (i == format.len) @compileError("missing closing }");
        const placeholder = Placeholder.parse(format[inside..i]);
        i += 1;
        for ([_]Specifier{ placeholder.width, placeholder.precision }) |option| switch (option) {
            .named => |name| _ = state.nextArg(argIndex(names, name)),
            else => {},
        };
        const at: ?usize = switch (placeholder.arg) {
            .none => null,
            .number => |n| n,
            .named => |name| argIndex(names, name),
        };
        const arg = state.nextArg(at) orelse @compileError("too few arguments");
        list = list ++ [1]Piece{.{ .text = text, .placeholder = placeholder, .arg = arg }};
        text = "";
    }
    if (state.hasUnusedArgs()) {
        const unused = state.args_len - @popCount(state.used_args);
        if (unused == 1) @compileError("unused argument in '" ++ format ++ "'");
        @compileError(comptimePrint("{d}", .{unused}) ++ " unused arguments in '" ++ format ++ "'");
    }
    return if (text.len == 0) list else list ++ [1]Piece{.{ .text = text }};
}

fn argIndex(comptime names: []const [:0]const u8, comptime name: []const u8) usize {
    for (names, 0..) |n, i| if (mem.eql(u8, n, name)) return i;
    @compileError("no argument with name '" ++ name ++ "'");
}

/// Writes the integer `value` to `buffer`, which has room for it.
/// Returns the end of the text.
pub fn printInt(buffer: []u8, value: anytype, base: u8, case: Case, options: Options) usize {
    var w: Io.Writer = .fixed(buffer);
    w.printInt(value, base, case, options) catch unreachable;
    return w.end;
}

/// The two decimal digits of `value`, which is less than 100.
pub fn digits2(value: u8) [2]u8 {
    return .{ '0' + value / 10, '0' + value % 10 };
}

pub fn digitToChar(digit: u8, case: Case) u8 {
    return switch (digit) {
        0...9 => digit + '0',
        10...35 => digit + ((if (case == .upper) @as(u8, 'A') else @as(u8, 'a')) - 10),
        else => unreachable,
    };
}

/// A type whose values `{f}` prints with `formatFn`.
pub fn Alt(
    comptime Data: type,
    comptime formatFn: fn (data: Data, writer: *Io.Writer) Io.Writer.Error!void,
) type {
    return struct {
        data: Data,
        pub inline fn format(self: @This(), writer: *Io.Writer) Io.Writer.Error!void {
            try formatFn(self.data, writer);
        }
    };
}

/// `context` for `{f}`, printed by its method `func_name`.
pub fn alt(
    context: anytype,
    comptime func_name: @EnumLiteral(),
) Alt(@TypeOf(context), @field(@TypeOf(context), @tagName(func_name))) {
    return .{ .data = context };
}

pub fn bufPrint(buf: []u8, comptime format: []const u8, args: anytype) BufPrintError![]u8 {
    var w: Io.Writer = .fixed(buf);
    w.print(format, args) catch return error.NoSpaceLeft;
    return w.buffered();
}

pub fn bufPrintSentinel(
    buf: []u8,
    comptime format: []const u8,
    args: anytype,
    comptime sentinel: u8,
) BufPrintError![:sentinel]u8 {
    var w: Io.Writer = .fixed(buf);
    w.print(format, args) catch return error.NoSpaceLeft;
    w.writeByte(sentinel) catch return error.NoSpaceLeft;
    return buf[0 .. w.end - 1 :sentinel];
}

pub fn bufPrintZ(buf: []u8, comptime format: []const u8, args: anytype) BufPrintError![:0]u8 {
    return bufPrintSentinel(buf, format, args, 0);
}

/// The length of the text that `format` gives.
pub fn count(comptime format: []const u8, args: anytype) usize {
    var buffer: [64]u8 = undefined;
    var discarding: Io.Writer.Discarding = .init(&buffer);
    discarding.writer.print(format, args) catch unreachable;
    return @intCast(discarding.fullCount());
}

pub inline fn comptimePrint(comptime format: []const u8, args: anytype) *const [count(format, args):0]u8 {
    comptime {
        var buf: [count(format, args):0]u8 = undefined;
        _ = bufPrint(&buf, format, args) catch unreachable;
        buf[buf.len] = 0;
        const final = buf;
        return &final;
    }
}

pub fn allocPrint(allocator: mem.Allocator, comptime format: []const u8, args: anytype) mem.Allocator.Error![]u8 {
    var out: Io.Writer.Allocating = .init(allocator);
    errdefer out.deinit();
    out.writer.print(format, args) catch return error.OutOfMemory;
    return out.toOwnedSlice();
}

pub fn allocPrintSentinel(
    allocator: mem.Allocator,
    comptime format: []const u8,
    args: anytype,
    comptime sentinel: u8,
) mem.Allocator.Error![:sentinel]u8 {
    var out: Io.Writer.Allocating = .init(allocator);
    errdefer out.deinit();
    out.writer.print(format, args) catch return error.OutOfMemory;
    return out.toOwnedSliceSentinel(sentinel);
}

pub const hex_charset = "0123456789abcdef";

/// The bytes of an unsigned integer as hexadecimal digits, the least
/// significant byte first.
pub fn hex(x: anytype) [@typeInfo(@TypeOf(x)).int.bits / 4]u8 {
    comptime debug.assert(@typeInfo(@TypeOf(x)).int.signedness == .unsigned);
    var result: [@typeInfo(@TypeOf(x)).int.bits / 4]u8 = undefined;
    for (0..result.len / 2) |i| {
        const byte: u8 = @truncate(x >> @intCast(8 * i));
        result[i * 2] = hex_charset[byte >> 4];
        result[i * 2 + 1] = hex_charset[byte & 15];
    }
    return result;
}

pub fn bytesToHex(input: anytype, case: Case) [input.len * 2]u8 {
    if (input.len == 0) return .{};
    comptime debug.assert(@TypeOf(input[0]) == u8);
    var result: [input.len * 2]u8 = undefined;
    for (input, 0..) |b, i| {
        result[i * 2] = digitToChar(b >> 4, case);
        result[i * 2 + 1] = digitToChar(b & 15, case);
    }
    return result;
}

pub fn hexToBytes(out: []u8, input: []const u8) error{ InvalidLength, InvalidCharacter, NoSpaceLeft }![]u8 {
    if (input.len % 2 != 0) return error.InvalidLength;
    const n = input.len / 2;
    if (out.len < n) return error.NoSpaceLeft;
    for (out[0..n], 0..) |*b, i| {
        const high = try charToDigit(input[i * 2], 16);
        b.* = (high << 4) | try charToDigit(input[i * 2 + 1], 16);
    }
    return out[0..n];
}
