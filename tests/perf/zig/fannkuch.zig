export fn bench(size: c_int) f64 {
    const n: usize = @intCast(size);
    var perm: [16]u32 = undefined;
    var order: [16]u32 = undefined;
    var count: [16]u32 = undefined;
    for (0..n) |i| order[i] = @intCast(i);
    var checksum: i32 = 0;
    var most: i32 = 0;
    var r = n;
    var index: usize = 0;
    while (true) : (index += 1) {
        while (r != 1) : (r -= 1) count[r - 1] = @intCast(r);
        for (0..n) |i| perm[i] = order[i];
        var flips: i32 = 0;
        while (perm[0] != 0) : (flips += 1) {
            var lo: usize = 0;
            var hi = perm[0];
            while (lo < hi) {
                const t = perm[lo];
                perm[lo] = perm[hi];
                perm[hi] = t;
                lo += 1;
                hi -= 1;
            }
        }
        most = @max(most, flips);
        checksum += if (index % 2 == 0) flips else -flips;
        while (true) : (r += 1) {
            if (r == n) {
                if (most != 38) return -1;
                return @floatFromInt(checksum);
            }
            const first = order[0];
            for (0..r) |i| order[i] = order[i + 1];
            order[r] = first;
            count[r] -= 1;
            if (count[r] > 0) break;
        }
    }
}
