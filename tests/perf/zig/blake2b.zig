const iv = [8]u64{
    0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
    0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
};

const sigma = [12][16]u8{
    .{ 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15 },
    .{ 14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3 },
    .{ 11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4 },
    .{ 7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8 },
    .{ 9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13 },
    .{ 2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9 },
    .{ 12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11 },
    .{ 13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10 },
    .{ 6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5 },
    .{ 10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0 },
    .{ 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15 },
    .{ 14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3 },
};

const State = [16]u64;
var buf: [65536]u8 = undefined;

inline fn rotate(x: u64, comptime n: comptime_int) u64 {
    return (x >> n) | (x << (64 - n));
}

inline fn mix(v: *State, comptime a: usize, comptime b: usize, comptime c: usize, comptime d: usize, x: u64, y: u64) void {
    v[a] +%= v[b] +% x;
    v[d] = rotate(v[d] ^ v[a], 32);
    v[c] +%= v[d];
    v[b] = rotate(v[b] ^ v[c], 24);
    v[a] +%= v[b] +% y;
    v[d] = rotate(v[d] ^ v[a], 16);
    v[c] +%= v[d];
    v[b] = rotate(v[b] ^ v[c], 63);
}

fn compress(h: *[8]u64, block: *const [128]u8, t: u64, last: bool) void {
    var m: State = undefined;
    const bytes: *[128]u8 = @ptrCast(&m);
    @memcpy(bytes, block);
    var v: State = undefined;
    for (0..8) |i| {
        v[i] = h[i];
        v[i + 8] = iv[i];
    }
    v[12] ^= t;
    if (last) v[14] = ~v[14];
    for (&sigma) |*s| {
        mix(&v, 0, 4, 8, 12, m[s[0]], m[s[1]]);
        mix(&v, 1, 5, 9, 13, m[s[2]], m[s[3]]);
        mix(&v, 2, 6, 10, 14, m[s[4]], m[s[5]]);
        mix(&v, 3, 7, 11, 15, m[s[6]], m[s[7]]);
        mix(&v, 0, 5, 10, 15, m[s[8]], m[s[9]]);
        mix(&v, 1, 6, 11, 12, m[s[10]], m[s[11]]);
        mix(&v, 2, 7, 8, 13, m[s[12]], m[s[13]]);
        mix(&v, 3, 4, 9, 14, m[s[14]], m[s[15]]);
    }
    for (0..8) |i| h[i] ^= v[i] ^ v[i + 8];
}

fn blake2b() [64]u8 {
    var h = iv;
    h[0] ^= 0x01010000 ^ 64;
    var i: usize = 0;
    while (i < buf.len) : (i += 128) {
        compress(&h, buf[i..][0..128], i + 128, i + 128 == buf.len);
    }
    return @bitCast(h);
}

export fn bench(reps: c_int) f64 {
    for (0..buf.len) |i| buf[i] = @truncate(i * 131 + (i >> 9));
    var got: [64]u8 = undefined;
    const n: usize = @intCast(reps);
    for (0..n) |r| {
        got = blake2b();
        buf[r] +%= got[0] | 1;
    }
    return @floatFromInt(got[0]);
}
