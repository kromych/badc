pub const Random = struct {
    state: u64,

    pub const DefaultPrng = struct {
        s: u64,

        pub fn init(seed: u64) DefaultPrng {
            return .{ .s = if (seed == 0) 0x9e3779b97f4a7c15 else seed };
        }

        pub fn random(self: *DefaultPrng) Random {
            return .{ .state = self.s };
        }
    };

    pub const IoSource = struct {
        io: Io,

        pub fn interface(self: *const IoSource) Random {
            return .{ .state = self.io.seed ^ 0x517cc1b727220a95 };
        }
    };

    pub fn nextU64(self: *Random) u64 {
        var x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        return x;
    }

    pub fn int(self: *Random, comptime T: type) T {
        if (@typeInfo(T).int.bits == 128) {
            const lo: u128 = self.nextU64();
            const hi: u128 = self.nextU64();
            return @bitCast((hi << 64) | lo);
        }
        const U = @Int(.unsigned, @bitSizeOf(T));
        return @bitCast(@as(U, @truncate(self.nextU64())));
    }

    pub fn bytes(self: *Random, buf: []u8) void {
        var i: usize = 0;
        while (i < buf.len) : (i += 1) {
            buf[i] = @truncate(self.nextU64());
        }
    }

    pub fn float(self: *Random, comptime T: type) T {
        const u = self.nextU64() >> 11;
        const d: f64 = @as(f64, @floatFromInt(u)) * (1.0 / 9007199254740992.0);
        if (T == f32) return @floatCast(d);
        return d;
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
