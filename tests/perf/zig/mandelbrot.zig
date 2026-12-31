var bitmap: [2000 * 250]u8 = undefined;

fn bounded(cr: f64, ci: f64) u8 {
    var zr: f64 = 0;
    var zi: f64 = 0;
    var zr2: f64 = 0;
    var zi2: f64 = 0;
    for (0..50) |_| {
        const zri = zr * zi;
        zi = zri + zri + ci;
        zr = zr2 - zi2 + cr;
        zr2 = zr * zr;
        zi2 = zi * zi;
        if (zr2 + zi2 > 4.0) return 0;
    }
    return 1;
}

export fn bench(size: c_int) f64 {
    const n: usize = @intCast(size);
    const width: f64 = @floatFromInt(n);
    const row_bytes = (n + 7) / 8;
    for (0..n) |y| {
        const ci = 2.0 * @as(f64, @floatFromInt(y)) / width - 1.0;
        var bits: u8 = 0;
        for (0..n) |x| {
            const cr = 2.0 * @as(f64, @floatFromInt(x)) / width - 1.5;
            bits = (bits << 1) | bounded(cr, ci);
            if (x & 7 == 7) {
                bitmap[y * row_bytes + (x >> 3)] = bits;
                bits = 0;
            }
        }
        if (n & 7 != 0) bitmap[y * row_bytes + (n >> 3)] = bits << @intCast(8 - (n & 7));
    }
    var hash: u32 = 2166136261;
    var pixels: usize = 0;
    for (bitmap[0 .. n * row_bytes]) |byte| {
        hash = (hash ^ byte) *% 16777619;
        var b = byte;
        while (b != 0) : (b &= b - 1) pixels += 1;
    }
    if (pixels != 1588053) return -1;
    return @floatFromInt(hash);
}
