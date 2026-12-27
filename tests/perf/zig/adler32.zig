var buf: [65536]u8 = undefined;

fn adler32(sum: u32) u32 {
    var a = sum & 0xffff;
    var b = sum >> 16;
    var start: usize = 0;
    while (start < buf.len) {
        const end = @min(start + 5536, buf.len);
        for (buf[start..end]) |byte| {
            a += byte;
            b += a;
        }
        a %= 65521;
        b %= 65521;
        start = end;
    }
    return a | (b << 16);
}

export fn bench(reps: c_int) f64 {
    for (0..buf.len) |i| buf[i] = @truncate(i * 131 + (i >> 9));
    var sum: u32 = 1;
    const n: usize = @intCast(reps);
    for (0..n) |r| {
        sum = adler32(sum);
        buf[r & (buf.len - 1)] ^= @truncate(sum);
    }
    return @floatFromInt(sum);
}
