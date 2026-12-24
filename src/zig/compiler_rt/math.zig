//! Zig 0.17.1 compiler-rt's `f32`, `f64`, `f80` and `f128` sin, cos, tan,
//! exp, exp2, log, log2, log10, remainder, rounding and fused multiply-add,
//! and its `f80` and `f128` arithmetic, square root and conversions
//! (`lib/compiler_rt`), with the `std.math` helpers they use;
//! `compiler_rt.LICENSE` holds their licenses. The transcendental builtins
//! call them at run time and evaluate them at comptime, as Zig does, an
//! `f16` through the `f32` routine; `crate::zig::rt_routines` names the
//! other operations that call them. The statements that only raise IEEE
//! flags are left out.

const math = struct {
    const pi = 3.14159265358979323846264338327950288419716939937510;
    const log2e = 1.442695040888963407359924681001892137;

    fn assert(ok: bool) void {
        if (!ok) unreachable;
    }

    fn raiseInvalid() void {}
    fn raiseUnderflow() void {}
    fn raiseOverflow() void {}
    fn raiseDivByZero() void {}

    fn Frexp(comptime T: type) type {
        return struct { significand: T, exponent: i32 };
    }

    fn floatExponentBits(comptime T: type) comptime_int {
        return switch (T) {
            f16 => 5,
            f32 => 8,
            f64 => 11,
            else => 15,
        };
    }

    fn floatMantissaBits(comptime T: type) comptime_int {
        return switch (T) {
            f16 => 10,
            f32 => 23,
            f64 => 52,
            f80 => 64,
            else => 112,
        };
    }

    fn floatFractionalBits(comptime T: type) comptime_int {
        return if (T == f80) 63 else floatMantissaBits(T);
    }

    fn floatExponentMax(comptime T: type) comptime_int {
        return (1 << (floatExponentBits(T) - 1)) - 1;
    }

    fn floatEps(comptime T: type) T {
        return reconstruct(T, floatExponentMax(T) - floatFractionalBits(T), mantissaOne(T));
    }

    fn Bits(comptime T: type) type {
        return @Int(.unsigned, @typeInfo(T).float.bits);
    }

    /// The float of `T` with biased exponent `e` and mantissa field `m`.
    fn reconstruct(comptime T: type, e: comptime_int, m: comptime_int) T {
        return @bitCast(@as(Bits(T), (e << floatMantissaBits(T)) | m));
    }

    fn mantissaOne(comptime T: type) comptime_int {
        return if (T == f80) 1 << floatFractionalBits(T) else 0;
    }

    fn inf(comptime T: type) T {
        return reconstruct(T, floatExponentMax(T) * 2 + 1, mantissaOne(T));
    }

    fn nan(comptime T: type) T {
        const quiet = 1 << (floatFractionalBits(T) - 1);
        return reconstruct(T, floatExponentMax(T) * 2 + 1, mantissaOne(T) | quiet);
    }

    fn isNan(x: anytype) bool {
        return x != x;
    }

    fn isFinite(x: anytype) bool {
        return @abs(x) <= floatMax(@TypeOf(x));
    }

    fn floatMax(comptime T: type) T {
        const frac = (1 << floatFractionalBits(T)) - 1;
        return reconstruct(T, floatExponentMax(T) * 2, mantissaOne(T) | frac);
    }

    fn isPositiveInf(x: anytype) bool {
        return x == inf(@TypeOf(x));
    }

    fn isSignalNan(x: anytype) bool {
        const quiet: Bits(@TypeOf(x)) = 1 << (floatFractionalBits(@TypeOf(x)) - 1);
        return isNan(x) and (@as(Bits(@TypeOf(x)), @bitCast(x)) & quiet == 0);
    }

    fn signbit(x: anytype) bool {
        const T = @TypeOf(x);
        return @as(Bits(T), @bitCast(x)) >> (@typeInfo(T).float.bits - 1) != 0;
    }

    fn signExponent(x: anytype) u16 {
        const T = @TypeOf(x);
        return @intCast(@as(Bits(T), @bitCast(x)) >> floatMantissaBits(T));
    }

    fn mantissaTop(x: anytype) u16 {
        const T = @TypeOf(x);
        return @intCast((@as(Bits(T), @bitCast(x)) >> (floatMantissaBits(T) - 16)) & 0xffff);
    }

    const scalbn = ldexp;

    fn ldexp(x: anytype, n: i32) @TypeOf(x) {
        const T = @TypeOf(x);
        const TBits = Bits(T);
        const Shift = @Int(.unsigned, switch (@typeInfo(T).float.bits) {
            16 => 4,
            32 => 5,
            64 => 6,
            else => 7,
        });

        const exponent_bits = floatExponentBits(T);
        const mantissa_bits = floatMantissaBits(T);
        const fractional_bits = floatFractionalBits(T);

        const max_biased_exponent = 2 * floatExponentMax(T);
        const mantissa_mask = @as(TBits, (1 << mantissa_bits) - 1);

        const repr = @as(TBits, @bitCast(x));
        const sign_bit = repr & (1 << (exponent_bits + mantissa_bits));

        if (isNan(x) or !isFinite(x))
            return x;

        var exponent: i32 = @as(i32, @intCast((repr << 1) >> (mantissa_bits + 1)));
        if (exponent == 0)
            exponent += (@as(i32, exponent_bits) + @intFromBool(T == f80)) - @clz(repr << 1);

        if (n >= 0) {
            if (n > max_biased_exponent - exponent) {
                return @as(T, @bitCast(@as(TBits, @bitCast(inf(T))) | sign_bit));
            } else if (exponent + n <= 0) {
                return @as(T, @bitCast((repr << @as(Shift, @intCast(n))) | sign_bit));
            } else if (exponent <= 0) {
                var result = @as(TBits, @intCast(n + exponent)) << mantissa_bits;
                result |= (repr << @as(Shift, @intCast(1 - exponent))) & mantissa_mask;
                return @as(T, @bitCast(result | sign_bit));
            }

            return @as(T, @bitCast(repr + (@as(TBits, @intCast(n)) << mantissa_bits)));
        } else {
            if (n <= -exponent) {
                if (n < -(mantissa_bits + exponent))
                    return @as(T, @bitCast(sign_bit));

                const shift = @as(Shift, @intCast(@min(-n, -(exponent + n) + 1)));
                const exact_tie: bool = @ctz(repr) == shift - 1;
                var result = repr & mantissa_mask;

                if (T != f80)
                    result |= @as(TBits, @intFromBool(exponent > 0)) << fractional_bits;
                result = @as(TBits, @intCast((result >> (shift - 1))));

                result = ((result + 1) >> 1) & ~@as(TBits, @intFromBool(exact_tie));
                return @as(T, @bitCast(result | sign_bit));
            }

            return @as(T, @bitCast(repr - (@as(TBits, @intCast(-n)) << mantissa_bits)));
        }
    }

    fn ilogb(x: anytype) i32 {
        const T = @TypeOf(x);
        const significandBits = floatMantissaBits(T);
        const exponentBits = floatExponentBits(T);
        const Z = Bits(T);

        const signBit = (@as(Z, 1) << (significandBits + exponentBits));
        const maxExponent = ((1 << exponentBits) - 1);
        const exponentBias = (maxExponent >> 1);

        const absMask = signBit - 1;

        const u = @as(Z, @bitCast(x)) & absMask;
        const e: i32 = @intCast(u >> significandBits);

        if (e == 0) {
            if (u == 0) {
                raiseInvalid();
                return -0x80000000;
            }

            const offset = 1 + exponentBits + @as(comptime_int, @intFromBool(T == f80)) - exponentBias;
            return offset - @as(i32, @intCast(@clz(u)));
        }

        if (e == maxExponent) {
            raiseInvalid();
            if (u > @as(Z, @bitCast(inf(T)))) {
                return -0x80000000;
            } else return 0x7fffffff;
        }

        return e - exponentBias;
    }

    const F80 = struct {
        fraction: u64,
        exp: u16,

        fn toFloat(self: F80) f80 {
            const int = (@as(u80, self.exp) << 64) | self.fraction;
            return @as(f80, @bitCast(int));
        }

        fn fromFloat(x: f80) F80 {
            const int = @as(u80, @bitCast(x));
            return .{ .fraction = @as(u64, @truncate(int)), .exp = @as(u16, @truncate(int >> 64)) };
        }
    };

    fn Log2Int(comptime T: type) type {
        const bits: u16 = @typeInfo(T).int.bits;
        return @Int(.unsigned, 16 - @clz(bits - 1));
    }

    fn ceilPowerOfTwoAssert(comptime T: type, value: T) T {
        var p: T = 1;
        while (p < value) p <<= 1;
        return p;
    }

    fn maxInt(comptime T: type) comptime_int {
        const info = @typeInfo(T).int;
        return (1 << (info.bits - @intFromBool(info.signedness == .signed))) - 1;
    }

    fn floatMin(comptime T: type) T {
        return reconstruct(T, 1, mantissaOne(T));
    }

    fn copysign(magnitude: anytype, sign: @TypeOf(magnitude)) @TypeOf(magnitude) {
        const T = @TypeOf(magnitude);
        const TBits = @Int(.unsigned, @typeInfo(T).float.bits);
        const sign_bit_mask = @as(TBits, 1) << (@bitSizeOf(T) - 1);
        const mag = @as(TBits, @bitCast(magnitude)) & ~sign_bit_mask;
        const sgn = @as(TBits, @bitCast(sign)) & sign_bit_mask;
        return @as(T, @bitCast(mag | sgn));
    }

    fn frexp(x: anytype) Frexp(@TypeOf(x)) {
        const T: type = @TypeOf(x);
        const bits: comptime_int = @typeInfo(T).float.bits;
        const Int: type = @Int(.unsigned, bits);
        const exp_bits: comptime_int = floatExponentBits(T);
        const mant_bits: comptime_int = floatMantissaBits(T);
        const frac_bits: comptime_int = floatFractionalBits(T);
        const exp_min: comptime_int = 1 - floatExponentMax(T);
        const ExpInt: type = @Int(.unsigned, exp_bits);
        const MantInt: type = @Int(.unsigned, mant_bits);
        const FracInt: type = @Int(.unsigned, frac_bits);
        const unreal_exponent: comptime_int = (1 << exp_bits) - 1;
        const bias: comptime_int = (1 << (exp_bits - 1)) - 2;
        const exp_mask: comptime_int = unreal_exponent << mant_bits;
        const zero_exponent: comptime_int = bias << mant_bits;
        const sign_mask: comptime_int = 1 << (bits - 1);
        const not_exp: comptime_int = ~@as(Int, exp_mask);
        const ones_place: comptime_int = mant_bits - frac_bits;
        const extra_denorm_shift: comptime_int = 1 - ones_place;

        var result: Frexp(T) = undefined;
        var v: Int = @bitCast(x);
        const m: MantInt = @truncate(v);
        const e: ExpInt = @truncate(v >> mant_bits);
        switch (e) {
            0 => {
                if (m != 0) {
                    const offset = @clz(m);
                    const shift = offset + extra_denorm_shift;
                    v &= sign_mask;
                    v |= zero_exponent;
                    v |= if (shift >= mant_bits) 0 else @as(MantInt, m) << @intCast(shift);
                    result.exponent = exp_min - @as(i32, offset) + ones_place;
                } else {
                    result.exponent = 0;
                }
            },
            unreal_exponent => {
                result.exponent = undefined;
                if (@as(FracInt, @truncate(v)) == 0) result.exponent = 0;
            },
            else => {
                v &= not_exp;
                v |= zero_exponent;
                result.exponent = @as(i32, e) - bias;
            },
        }
        result.significand = @bitCast(v);
        return result;
    }
};
