var cache: [10]u32 = undefined;

fn isMunchausen(number: u32) bool {
    var n = number;
    var total: u32 = 0;
    while (n > 0) : (n /= 10) {
        total += cache[n % 10];
        if (total > number) return false;
    }
    return total == number;
}

export fn bench(n: c_int) f64 {
    cache[0] = 0;
    for (1..10) |i| {
        var power: u32 = 1;
        for (0..i) |_| power *= @intCast(i);
        cache[i] = power;
    }
    var found: u32 = 0;
    var sum: u32 = 0;
    var i: u32 = 0;
    while (i < n) : (i += 1) {
        if (isMunchausen(i)) {
            found += 1;
            sum += i;
        }
    }
    if (found != 3) return -1;
    return @floatFromInt(sum);
}
