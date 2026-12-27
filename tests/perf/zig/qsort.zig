extern fn malloc(size: usize) ?[*]i32;
extern fn free(ptr: [*]i32) void;

fn quicksort(a: []i32, lo: i32, hi: i32) void {
    if (lo >= hi) return;
    const pivot = a[@intCast(@divTrunc(lo + hi, 2))];
    var i = lo;
    var j = hi;
    while (i <= j) {
        while (a[@intCast(i)] < pivot) i += 1;
        while (a[@intCast(j)] > pivot) j -= 1;
        if (i <= j) {
            const t = a[@intCast(i)];
            a[@intCast(i)] = a[@intCast(j)];
            a[@intCast(j)] = t;
            i += 1;
            j -= 1;
        }
    }
    quicksort(a, lo, j);
    quicksort(a, i, hi);
}

export fn bench(n: c_int) f64 {
    const len: usize = @intCast(n);
    const ptr = malloc(len * @sizeOf(i32)) orelse return -1;
    defer free(ptr);
    const a = ptr[0..len];
    var seed: u32 = 12345;
    for (a) |*x| {
        seed = seed *% 1103515245 +% 12345;
        x.* = @intCast(seed & 0x7fffffff);
    }
    quicksort(a, 0, n - 1);
    for (1..a.len) |i| {
        if (a[i] < a[i - 1]) return -1;
    }
    return @as(f64, @floatFromInt(a[0])) + @as(f64, @floatFromInt(a[a.len - 1]));
}
