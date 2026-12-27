var buf: [65536]u8 = undefined;
var table: [256]u32 = undefined;

fn crc32(crc: u32) u32 {
    var c = ~crc;
    for (buf) |byte| c = table[(c ^ byte) & 0xff] ^ (c >> 8);
    return ~c;
}

export fn bench(reps: c_int) f64 {
    for (0..table.len) |i| {
        var c: u32 = @intCast(i);
        for (0..8) |_| {
            c = if (c & 1 != 0) 0xedb88320 ^ (c >> 1) else c >> 1;
        }
        table[i] = c;
    }
    for (0..buf.len) |i| buf[i] = @truncate(i * 131 + (i >> 9));
    var crc: u32 = 0;
    const n: usize = @intCast(reps);
    for (0..n) |r| {
        crc = crc32(crc);
        buf[r & (buf.len - 1)] ^= @truncate(crc);
    }
    return @floatFromInt(crc);
}
