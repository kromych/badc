fn place(cols: u32, left: u32, right: u32, full: u32) i64 {
    if (cols == full) return 1;
    var count: i64 = 0;
    var free = full & ~(cols | left | right);
    while (free != 0) {
        const bit = free & (0 -% free);
        free ^= bit;
        count += place(cols | bit, (left | bit) << 1, (right | bit) >> 1, full);
    }
    return count;
}

export fn bench(n: c_int) f64 {
    var total: i64 = 0;
    var width: u5 = 1;
    while (width <= n) : (width += 1) {
        const full = (@as(u32, 1) << width) - 1;
        total += place(0, 0, 0, full);
    }
    return @floatFromInt(total);
}
