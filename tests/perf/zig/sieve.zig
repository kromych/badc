var composite: [30000000]u8 = @splat(0);

export fn bench(n: c_int) f64 {
    const limit: usize = @intCast(n);
    var i: usize = 2;
    while (i * i < limit) : (i += 1) {
        if (composite[i] == 0) {
            var j = i * i;
            while (j < limit) : (j += i) composite[j] = 1;
        }
    }
    var count: i64 = 0;
    for (2..limit) |k| {
        if (composite[k] == 0) count += 1;
    }
    return @floatFromInt(count);
}
