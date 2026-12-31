//! Random values from the generator at `ptr`, which `fillFn` advances.
const Random = @This();

const std = @import("std");
const mem = std.mem;
const Io = std.Io;

ptr: *anyopaque,
fillFn: *const fn (ptr: *anyopaque, buf: []u8) void,

pub const DefaultPrng = Xoshiro256;

pub const IoSource = struct {
    io: Io,

    pub fn interface(self: *const IoSource) Random {
        return .{ .ptr = @constCast(self), .fillFn = fill };
    }

    fn fill(ptr: *anyopaque, buf: []u8) void {
        const self: *const IoSource = @ptrCast(@alignCast(ptr));
        self.io.random(buf);
    }
};

pub const SplitMix64 = struct {
    s: u64,

    pub fn init(seed: u64) SplitMix64 {
        return .{ .s = seed };
    }

    pub fn next(self: *SplitMix64) u64 {
        self.s +%= 0x9e3779b97f4a7c15;
        var z = self.s;
        z = (z ^ (z >> 30)) *% 0xbf58476d1ce4e5b9;
        z = (z ^ (z >> 27)) *% 0x94d049bb133111eb;
        return z ^ (z >> 31);
    }
};

/// xoshiro256++, seeded by SplitMix64.
pub const Xoshiro256 = struct {
    s: [4]u64,

    pub fn init(init_s: u64) Xoshiro256 {
        var x: Xoshiro256 = undefined;
        x.seed(init_s);
        return x;
    }

    pub fn seed(self: *Xoshiro256, init_s: u64) void {
        var gen = SplitMix64.init(init_s);
        for (&self.s) |*word| word.* = gen.next();
    }

    pub fn random(self: *Xoshiro256) Random {
        return Random.init(self, fill);
    }

    pub fn next(self: *Xoshiro256) u64 {
        const s = &self.s;
        const sum = s[0] +% s[3];
        const r = ((sum << 23) | (sum >> 41)) +% s[0];
        const t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = (s[3] << 45) | (s[3] >> 19);
        return r;
    }

    /// Each eight bytes are a value of `next`, the lowest byte first.
    pub fn fill(self: *Xoshiro256, buf: []u8) void {
        var n: u64 = 0;
        for (buf, 0..) |*byte, i| {
            if (i % 8 == 0) n = self.next();
            byte.* = @truncate(n);
            n >>= 8;
        }
    }
};

pub fn init(pointer: anytype, comptime fillFn: fn (ptr: @TypeOf(pointer), buf: []u8) void) Random {
    const gen = struct {
        fn fill(ptr: *anyopaque, buf: []u8) void {
            fillFn(@ptrCast(@alignCast(ptr)), buf);
        }
    };
    return .{ .ptr = pointer, .fillFn = gen.fill };
}

pub fn bytes(r: Random, buf: []u8) void {
    r.fillFn(r.ptr, buf);
}

pub fn boolean(r: Random) bool {
    return r.int(u8) & 1 != 0;
}

pub fn int(r: Random, comptime T: type) T {
    const bits = @typeInfo(T).int.bits;
    const size = (bits + 7) / 8;
    var buf: [size]u8 = undefined;
    r.bytes(&buf);
    const whole = mem.readInt(@Int(.unsigned, size * 8), &buf, .little);
    return @bitCast(@as(@Int(.unsigned, bits), @truncate(whole)));
}

/// A value in [0, 1): random bits for the mantissa, and the number of
/// leading zeros in the others for the exponent.
pub fn float(r: Random, comptime T: type) T {
    const rand = r.int(u64);
    switch (T) {
        f32 => {
            var zeros: u32 = @clz(rand);
            if (zeros >= 41) {
                zeros = 41 + @as(u32, @clz(r.int(u64)));
                if (zeros == 41 + 64) zeros += @clz(r.int(u32) | 0x7FF);
            }
            const mantissa: u23 = @truncate(rand);
            return @bitCast((126 - zeros) << 23 | mantissa);
        },
        f64 => {
            var zeros: u64 = @clz(rand);
            if (zeros >= 12) {
                zeros = 12;
                while (zeros < 1022) {
                    const more: u64 = @clz(r.int(u64));
                    zeros += more;
                    if (more != 64) break;
                }
                zeros = @min(zeros, 1022);
            }
            const mantissa: u52 = @truncate(rand);
            return @bitCast((1022 - zeros) << 52 | mantissa);
        },
        else => @compileError("unknown floating point type"),
    }
}
