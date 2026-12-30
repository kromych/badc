pub const math = struct {
    pub const pi = 3.14159265358979323846264338327950288;
    pub const e = 2.71828182845904523536028747135266250;
    pub const tau = 6.28318530717958647692528676655900577;
    pub const phi = 1.61803398874989484820458683436563811;
    pub const sqrt2 = 1.41421356237309504880168872420969808;
    pub const sqrt1_2 = 0.707106781186547524400844362104849039;
    pub const ln2 = 0.693147180559945309417232121458176568;
    pub const ln10 = 2.30258509299404568401799145468436421;
    pub const log2e = 1.44269504088896340735992468100189214;
    pub const log10e = 0.434294481903251827651128918916605082;

    pub const Order = enum {
        lt,
        eq,
        gt,

        pub fn invert(self: Order) Order {
            return switch (self) {
                .lt => .gt,
                .eq => .eq,
                .gt => .lt,
            };
        }
    };

    pub fn order(a: anytype, b: anytype) Order {
        if (a < b) return .lt;
        if (a > b) return .gt;
        return .eq;
    }

    pub inline fn inf(comptime T: type) T {
        if (T == f16) return @bitCast(@as(u16, 0x7c00));
        if (T == f32) return @bitCast(@as(u32, 0x7f800000));
        const v: f64 = @bitCast(@as(u64, 0x7ff0000000000000));
        return v;
    }

    pub inline fn nan(comptime T: type) T {
        if (T == f16) return @bitCast(@as(u16, 0x7e00));
        if (T == f32) return @bitCast(@as(u32, 0x7fc00000));
        const v: f64 = @bitCast(@as(u64, 0x7ff8000000000000));
        return v;
    }

    pub inline fn snan(comptime T: type) T {
        if (T == f16) return @bitCast(@as(u16, 0x7d00));
        if (T == f32) return @bitCast(@as(u32, 0x7fa00000));
        const v: f64 = @bitCast(@as(u64, 0x7ff4000000000000));
        return v;
    }

    pub fn isNan(x: anytype) bool {
        return x != x;
    }

    pub inline fn isInf(x: anytype) bool {
        const T = @TypeOf(x);
        return x == inf(T) or x == -inf(T);
    }

    pub inline fn isPositiveInf(x: anytype) bool {
        return x == inf(@TypeOf(x));
    }

    pub inline fn isNegativeInf(x: anytype) bool {
        return x == -inf(@TypeOf(x));
    }

    pub fn isFinite(x: anytype) bool {
        return !isNan(x) and !isInf(x);
    }

    pub inline fn floatEps(comptime T: type) T {
        return ofBits(T, -floatFractionalBits(T), 0);
    }

    pub inline fn floatMin(comptime T: type) T {
        return ofBits(T, floatExponentMin(T), 0);
    }

    pub inline fn floatTrueMin(comptime T: type) T {
        return @bitCast(@as(@Int(.unsigned, @bitSizeOf(T)), 1));
    }

    pub inline fn floatMax(comptime T: type) T {
        return ofBits(T, floatExponentMax(T), (1 << floatFractionalBits(T)) - 1);
    }

    /// The normal float with these bits after its leading one.
    fn ofBits(comptime T: type, comptime exponent: comptime_int, comptime fraction: comptime_int) T {
        const biased = exponent + floatExponentMax(T);
        // The integer bit of an `f80` is a part of its mantissa.
        const integer_bit = if (T == f80) 1 << 63 else 0;
        const bits: @Int(.unsigned, @bitSizeOf(T)) = (biased << floatMantissaBits(T)) | integer_bit | fraction;
        return @bitCast(bits);
    }

    pub inline fn floatExponentBits(comptime T: type) comptime_int {
        return switch (@typeInfo(T).float.bits) {
            16 => 5,
            32 => 8,
            64 => 11,
            80 => 15,
            128 => 15,
            else => @compileError("unknown floating point type " ++ @typeName(T)),
        };
    }

    pub inline fn floatMantissaBits(comptime T: type) comptime_int {
        return switch (@typeInfo(T).float.bits) {
            16 => 10,
            32 => 23,
            64 => 52,
            80 => 64,
            128 => 112,
            else => @compileError("unknown floating point type " ++ @typeName(T)),
        };
    }

    /// `MANT_DIG - 1`: `f80` stores its integer bit.
    pub inline fn floatFractionalBits(comptime T: type) comptime_int {
        return switch (@typeInfo(T).float.bits) {
            16 => 10,
            32 => 23,
            64 => 52,
            80 => 63,
            128 => 112,
            else => @compileError("unknown floating point type " ++ @typeName(T)),
        };
    }

    pub inline fn floatExponentMin(comptime T: type) comptime_int {
        return -floatExponentMax(T) + 1;
    }

    pub inline fn floatExponentMax(comptime T: type) comptime_int {
        return (1 << (floatExponentBits(T) - 1)) - 1;
    }

    /// `a` shifted left by `shift_amt`, or right by its magnitude when it
    /// is negative; a shift by the width or more leaves 0 or the sign.
    pub fn shl(comptime T: type, a: T, shift_amt: anytype) T {
        const abs_shift_amt = @abs(shift_amt);
        if (abs_shift_amt >= @typeInfo(T).int.bits) {
            if (@typeInfo(T).int.signedness == .unsigned or shift_amt >= 0) return 0;
            return a >> (@typeInfo(T).int.bits - 1);
        }
        const casted: Log2Int(T) = @intCast(abs_shift_amt);
        return if (shift_amt >= 0) a << casted else a >> casted;
    }

    /// `a` shifted right by `shift_amt`, or left by its magnitude when it
    /// is negative, as `shl`.
    pub fn shr(comptime T: type, a: T, shift_amt: anytype) T {
        const abs_shift_amt = @abs(shift_amt);
        if (abs_shift_amt >= @typeInfo(T).int.bits) {
            if (@typeInfo(T).int.signedness == .unsigned or shift_amt < 0) return 0;
            return a >> (@typeInfo(T).int.bits - 1);
        }
        const casted: Log2Int(T) = @intCast(abs_shift_amt);
        return if (shift_amt < 0) a << casted else a >> casted;
    }

    /// `x` as a `T`, or null when `T` cannot hold it.
    pub fn cast(comptime T: type, x: anytype) ?T {
        const is_comptime = @TypeOf(x) == comptime_int;
        if ((is_comptime or maxInt(@TypeOf(x)) > maxInt(T)) and x > maxInt(T)) return null;
        if ((is_comptime or minInt(@TypeOf(x)) < minInt(T)) and x < minInt(T)) return null;
        return @as(T, @intCast(x));
    }

    pub fn maxInt(comptime T: type) comptime_int {
        const info = @typeInfo(T).int;
        if (info.bits == 0) return 0;
        if (info.signedness == .signed) {
            return (1 << (info.bits - 1)) - 1;
        }
        return (1 << info.bits) - 1;
    }

    pub fn minInt(comptime T: type) comptime_int {
        const info = @typeInfo(T).int;
        if (info.bits == 0 or info.signedness == .unsigned) return 0;
        return -(1 << (info.bits - 1));
    }

    /// The smallest integer type that holds all of `from` to `to`.
    pub fn IntFittingRange(comptime from: comptime_int, comptime to: comptime_int) type {
        debug.assert(from <= to);
        const most = if (from < 0) @max(-from - 1, to) else to;
        comptime var bits: u16 = 0;
        while (most >> bits != 0) bits += 1;
        return @Int(if (from < 0) .signed else .unsigned, if (from < 0) bits + 1 else bits);
    }

    pub fn sqrt(x: anytype) @TypeOf(x) {
        return @sqrt(x);
    }

    pub inline fn sin(x: anytype) @TypeOf(x) {
        return @sin(x);
    }

    pub inline fn cos(x: anytype) @TypeOf(x) {
        return @cos(x);
    }

    pub inline fn tan(x: anytype) @TypeOf(x) {
        return @tan(x);
    }

    pub fn asin(x: anytype) @TypeOf(x) {
        const T = @TypeOf(x);
        if (T == f32) return c.asinf(x);
        return c.asin(x);
    }

    pub fn acos(x: anytype) @TypeOf(x) {
        const T = @TypeOf(x);
        if (T == f32) return c.acosf(x);
        return c.acos(x);
    }

    pub fn atan(x: anytype) @TypeOf(x) {
        const T = @TypeOf(x);
        if (T == f32) return c.atanf(x);
        return c.atan(x);
    }

    pub fn atan2(y: anytype, x: anytype) @TypeOf(y) {
        const T = @TypeOf(y);
        if (T == f32) return c.atan2f(y, x);
        return c.atan2(y, x);
    }

    pub fn pow(comptime T: type, x: T, y: T) T {
        if (T == f32) return c.powf(x, y);
        if (T == f64) return c.pow(x, y);
        return @intFromFloat(c.pow(@floatFromInt(x), @floatFromInt(y)));
    }

    pub fn add(comptime T: type, a: T, b: T) error{Overflow}!T {
        const res = @addWithOverflow(a, b);
        if (res[1] != 0) return error.Overflow;
        return res[0];
    }

    pub fn sub(comptime T: type, a: T, b: T) error{Overflow}!T {
        const res = @subWithOverflow(a, b);
        if (res[1] != 0) return error.Overflow;
        return res[0];
    }

    pub fn mul(comptime T: type, a: T, b: T) error{Overflow}!T {
        const res = @mulWithOverflow(a, b);
        if (res[1] != 0) return error.Overflow;
        return res[0];
    }

    pub fn powi(comptime T: type, x: T, y: T) error{ Overflow, Underflow }!T {
        if (y < 0) return error.Underflow;
        var base = x;
        var exp_v = y;
        var acc: T = 1;
        while (exp_v > 0) {
            if (@rem(exp_v, 2) != 0) {
                acc = try mul(T, acc, base);
            }
            exp_v = @divTrunc(exp_v, 2);
            if (exp_v > 0) {
                base = try mul(T, base, base);
            }
        }
        return acc;
    }

    pub fn divExact(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow, Remainder }!T {
        if (den == 0) return error.DivisionByZero;
        if (@rem(num, den) != 0) return error.Remainder;
        return @divExact(num, den);
    }

    pub fn divFloor(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow }!T {
        if (den == 0) return error.DivisionByZero;
        return @divFloor(num, den);
    }

    pub fn divTrunc(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow }!T {
        if (den == 0) return error.DivisionByZero;
        return @divTrunc(num, den);
    }

    pub fn divCeil(comptime T: type, num: T, den: T) error{ DivisionByZero, Overflow }!T {
        if (den == 0) return error.DivisionByZero;
        const q = @divTrunc(num, den);
        const r = @rem(num, den);
        if (r != 0 and ((num > 0) == (den > 0))) return q + 1;
        return q;
    }

    pub inline fn exp(x: anytype) @TypeOf(x) {
        return @exp(x);
    }

    pub inline fn exp2(x: anytype) @TypeOf(x) {
        return @exp2(x);
    }

    pub fn log(comptime T: type, base: T, x: T) T {
        return @log(x) / @log(base);
    }

    pub fn log2(x: anytype) @TypeOf(x) {
        return @log2(x);
    }

    pub fn log10(x: anytype) @TypeOf(x) {
        return @log10(x);
    }

    pub inline fn floor(x: anytype) @TypeOf(x) {
        return @floor(x);
    }

    pub inline fn ceil(x: anytype) @TypeOf(x) {
        return @ceil(x);
    }

    pub inline fn trunc(x: anytype) @TypeOf(x) {
        return @trunc(x);
    }

    pub inline fn round(x: anytype) @TypeOf(x) {
        return @round(x);
    }

    pub fn copysign(magnitude: anytype, sgn: anytype) @TypeOf(magnitude) {
        const T = @TypeOf(magnitude);
        if (T == f32) return c.copysignf(magnitude, sgn);
        return c.copysign(magnitude, sgn);
    }

    pub fn signbit(x: anytype) bool {
        return switch (@typeInfo(@TypeOf(x))) {
            .int, .comptime_int => x,
            .float => |float| @as(@Int(.signed, float.bits), @bitCast(x)),
            .comptime_float => @as(i128, @bitCast(@as(f128, x))),
            else => @compileError("std.math.signbit does not support " ++ @typeName(@TypeOf(x))),
        } < 0;
    }

    pub fn degreesToRadians(deg: anytype) @TypeOf(deg) {
        return deg * (pi / 180.0);
    }

    pub fn radiansToDegrees(rad: anytype) @TypeOf(rad) {
        return rad * (180.0 / pi);
    }

    pub fn clamp(val: anytype, lower: anytype, upper: anytype) @TypeOf(val) {
        return @max(lower, @min(val, upper));
    }

    pub fn isPowerOfTwo(int: anytype) bool {
        return int > 0 and (int & (int - 1)) == 0;
    }

    pub fn Log2Int(comptime T: type) type {
        comptime var n: u16 = 0;
        while ((1 << n) < @typeInfo(T).int.bits) n += 1;
        return @Int(.unsigned, n);
    }

    pub fn log2_int(comptime T: type, x: T) Log2Int(T) {
        const info = @typeInfo(T).int;
        return @intCast(@as(usize, info.bits - 1) - @as(usize, @clz(x)));
    }

    pub inline fn sign(i: anytype) @TypeOf(i) {
        if (i > 0) return 1;
        if (i < 0) return -1;
        return 0;
    }

    pub fn Modf(comptime T: type) type {
        return struct {
            fpart: T,
            ipart: T,
        };
    }

    pub fn modf(x: anytype) Modf(@TypeOf(x)) {
        const ip = @trunc(x);
        return .{ .ipart = ip, .fpart = x - ip };
    }

    pub fn lerp(a: anytype, b: anytype, t: anytype) @TypeOf(a) {
        return a + (b - a) * t;
    }

    pub fn approxEqAbs(comptime T: type, x: T, y: T, tolerance: T) bool {
        if (x == y) return true;
        return @abs(x - y) <= tolerance;
    }

    pub fn approxEqRel(comptime T: type, x: T, y: T, tolerance: T) bool {
        if (x == y) return true;
        return @abs(x - y) <= @max(@abs(x), @abs(y)) * tolerance;
    }

    pub fn eql(a: anytype, b: anytype) bool {
        if (isNan(a) and isNan(b)) return true;
        return a == b;
    }

    pub fn lossyCast(comptime T: type, value: anytype) T {
        const src_info = @typeInfo(@TypeOf(value));
        const dst_info = @typeInfo(T);
        if (dst_info == .float) {
            if (src_info == .int or src_info == .comptime_int) return @floatFromInt(value);
            return @floatCast(value);
        }
        if (src_info == .float or src_info == .comptime_float) return @intFromFloat(value);
        return @intCast(value);
    }

    pub fn mod(comptime T: type, numerator: T, denominator: T) error{ DivisionByZero, NegativeDenominator }!T {
        if (denominator == 0) return error.DivisionByZero;
        if (denominator < 0) return error.NegativeDenominator;
        return @mod(numerator, denominator);
    }

    pub fn rotl(comptime T: type, x: T, r: anytype) T {
        const bits = @typeInfo(T).int.bits;
        const shift: Log2Int(T) = @intCast(@mod(r, bits));
        if (shift == 0) return x;
        const inv: Log2Int(T) = @intCast(bits - @as(usize, shift));
        return (x << shift) | (x >> inv);
    }

    pub fn rotr(comptime T: type, x: T, r: anytype) T {
        const bits = @typeInfo(T).int.bits;
        const shift: Log2Int(T) = @intCast(@mod(r, bits));
        if (shift == 0) return x;
        const inv: Log2Int(T) = @intCast(bits - @as(usize, shift));
        return (x >> shift) | (x << inv);
    }
};
