/// Random values from the generator at `ptr`, which `fillFn` advances.
pub const Random = struct {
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
};

pub const crypto = struct {
    pub const hash = struct {
        pub const Sha1 = struct {
            pub const digest_length = 20;
            pub const block_length = 64;

            h: [5]u32,
            buf: [64]u8,
            buf_len: usize,
            total_len: u64,

            pub fn init(_: anytype) Sha1 {
                return .{
                    .h = .{ 0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0 },
                    .buf = @splat(0),
                    .buf_len = 0,
                    .total_len = 0,
                };
            }

            pub fn hash(b: []const u8, out: *[digest_length]u8, options: anytype) void {
                var st = Sha1.init(options);
                st.update(b);
                st.final(out);
            }

            pub fn update(self: *Sha1, b: []const u8) void {
                var i: usize = 0;
                self.total_len += b.len;
                while (i < b.len) : (i += 1) {
                    self.buf[self.buf_len] = b[i];
                    self.buf_len += 1;
                    if (self.buf_len == 64) {
                        self.processBlock();
                        self.buf_len = 0;
                    }
                }
            }

            pub fn final(self: *Sha1, out: *[digest_length]u8) void {
                const bit_len = self.total_len * 8;
                self.buf[self.buf_len] = 0x80;
                self.buf_len += 1;
                if (self.buf_len > 56) {
                    while (self.buf_len < 64) : (self.buf_len += 1) self.buf[self.buf_len] = 0;
                    self.processBlock();
                    self.buf_len = 0;
                }
                while (self.buf_len < 56) : (self.buf_len += 1) self.buf[self.buf_len] = 0;
                var bi: usize = 0;
                while (bi < 8) : (bi += 1) {
                    const sh: u6 = @intCast((7 - bi) * 8);
                    self.buf[56 + bi] = @truncate(bit_len >> sh);
                }
                self.processBlock();
                var wi: usize = 0;
                while (wi < 5) : (wi += 1) {
                    out[wi * 4 + 0] = @truncate(self.h[wi] >> 24);
                    out[wi * 4 + 1] = @truncate(self.h[wi] >> 16);
                    out[wi * 4 + 2] = @truncate(self.h[wi] >> 8);
                    out[wi * 4 + 3] = @truncate(self.h[wi]);
                }
            }

            pub fn finalResult(self: *Sha1) [digest_length]u8 {
                var out: [digest_length]u8 = undefined;
                self.final(&out);
                return out;
            }

            fn processBlock(self: *Sha1) void {
                var w: [80]u32 = undefined;
                var i: usize = 0;
                while (i < 16) : (i += 1) {
                    w[i] = (@as(u32, self.buf[i * 4]) << 24) |
                        (@as(u32, self.buf[i * 4 + 1]) << 16) |
                        (@as(u32, self.buf[i * 4 + 2]) << 8) |
                        @as(u32, self.buf[i * 4 + 3]);
                }
                while (i < 80) : (i += 1) {
                    w[i] = math.rotl(u32, w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);
                }
                var a = self.h[0];
                var b = self.h[1];
                var cc = self.h[2];
                var d = self.h[3];
                var e = self.h[4];
                i = 0;
                while (i < 80) : (i += 1) {
                    var f: u32 = 0;
                    var k: u32 = 0;
                    if (i < 20) {
                        f = (b & cc) | ((~b) & d);
                        k = 0x5A827999;
                    } else if (i < 40) {
                        f = b ^ cc ^ d;
                        k = 0x6ED9EBA1;
                    } else if (i < 60) {
                        f = (b & cc) | (b & d) | (cc & d);
                        k = 0x8F1BBCDC;
                    } else {
                        f = b ^ cc ^ d;
                        k = 0xCA62C1D6;
                    }
                    const tmp = math.rotl(u32, a, 5) +% f +% e +% k +% w[i];
                    e = d;
                    d = cc;
                    cc = math.rotl(u32, b, 30);
                    b = a;
                    a = tmp;
                }
                self.h[0] +%= a;
                self.h[1] +%= b;
                self.h[2] +%= cc;
                self.h[3] +%= d;
                self.h[4] +%= e;
            }
        };
    };
};
