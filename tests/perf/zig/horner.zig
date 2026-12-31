var xs: [4096]f64 = undefined;
var coef: [16]f64 = undefined;

fn horner(c: *const [16]f64, x: f64) f64 {
    var p = c[15];
    inline for (0..15) |i| p = c[14 - i] + x * p;
    return p;
}

fn estrin(c: *const [16]f64, x: f64) f64 {
    const x2 = x * x;
    const x4 = x2 * x2;
    const x8 = x4 * x4;
    const p0 = c[0] + c[1] * x;
    const p1 = c[2] + c[3] * x;
    const p2 = c[4] + c[5] * x;
    const p3 = c[6] + c[7] * x;
    const p4 = c[8] + c[9] * x;
    const p5 = c[10] + c[11] * x;
    const p6 = c[12] + c[13] * x;
    const p7 = c[14] + c[15] * x;
    const q0 = p0 + p1 * x2;
    const q1 = p2 + p3 * x2;
    const q2 = p4 + p5 * x2;
    const q3 = p6 + p7 * x2;
    return (q0 + q1 * x4) + (q2 + q3 * x4) * x8;
}

export fn bench(reps: c_int) f64 {
    coef[0] = 1;
    for (1..coef.len) |i| coef[i] = coef[i - 1] / @as(f64, @floatFromInt(i));
    for (0..xs.len) |i| xs[i] = (@as(f64, @floatFromInt(i)) + 0.5) / xs.len - 0.5;
    var h: f64 = 0;
    var e: f64 = 0;
    const n: usize = @intCast(reps);
    for (0..n) |_| {
        for (xs) |x| h += horner(&coef, x);
    }
    for (0..n) |_| {
        for (xs) |x| e += estrin(&coef, x);
    }
    return h + e;
}
