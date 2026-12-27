extern fn perf_sha(buf: [*]const u8) c_int;
extern fn perf_deflate(src: [*]const u8, dec: [*]u8) c_int;
extern fn perf_noise(x: f32, y: f32, z: f32) f32;
extern fn perf_open() c_int;
extern fn perf_insert(k: c_int, v: c_int) c_int;
extern fn perf_total() c_int;
extern fn perf_batch() c_int;
extern fn perf_count(table: c_int) c_int;
extern fn perf_close() void;
extern fn perf_eval() c_int;

fn crypto() f64 {
    var buf: [128]u8 = undefined;
    for (0..buf.len) |i| buf[i] = @truncate(i * 31 + 7);
    var sum: u64 = 0;
    for (0..200000) |it| {
        const first = perf_sha(&buf);
        if (first < 0) return -1;
        const byte: u8 = @intCast(first);
        buf[it & 127] ^= byte;
        sum += byte;
    }
    return @floatFromInt(sum);
}

var src: [16384]u8 = undefined;
var dec: [16384]u8 = undefined;

fn compress() f64 {
    for (0..src.len) |i| src[i] = @truncate((i * 73) ^ (i >> 3));
    var sum: u64 = 0;
    for (0..3000) |it| {
        const len = perf_deflate(&src, &dec);
        if (len < 0) return -1;
        const size: u32 = @intCast(len);
        sum += size + dec[it];
        src[it] ^= @truncate(size);
    }
    return @floatFromInt(sum);
}

fn stb() f64 {
    var checksum: i64 = 0;
    for (0..300) |frame| {
        const z = @as(f32, @floatFromInt(frame)) * 0.05;
        for (0..96) |y| {
            for (0..96) |x| {
                const sample = perf_noise(@as(f32, @floatFromInt(x)) * 0.10, @as(f32, @floatFromInt(y)) * 0.10, z);
                checksum += @intFromFloat(sample * 256.0);
            }
        }
    }
    return @floatFromInt(checksum);
}

fn sqlite() f64 {
    if (perf_open() != 0) return -1;
    var i: u32 = 0;
    while (i < 30000) : (i += 1) {
        const value = (i *% 2654435761) >> 16;
        if (perf_insert(@intCast(i), @intCast(value)) != 0) {
            perf_close();
            return -1;
        }
    }
    return @floatFromInt(perf_total());
}

fn sqliteBench() f64 {
    if (perf_batch() != 0) return -1;
    defer perf_close();
    const first = perf_count(1);
    const second = perf_count(2);
    const third = perf_count(3);
    if (first != 85715 or second != 10000 or third != 50000) return -1;
    return @floatFromInt(first + second + third);
}

fn quickjsBench() f64 {
    return @floatFromInt(perf_eval());
}

export fn bench(kind: c_int) f64 {
    return switch (kind) {
        1 => crypto(),
        2 => compress(),
        3 => stb(),
        4 => sqlite(),
        5 => sqliteBench(),
        6 => quickjsBench(),
        else => -1,
    };
}
