const Vector = [2000]f64;
var u: Vector = undefined;
var v: Vector = undefined;
var tmp: Vector = undefined;

fn element(i: usize, j: usize) f64 {
    const divisor: f64 = @floatFromInt((i + j) * (i + j + 1) / 2 + i + 1);
    return 1.0 / divisor;
}

fn multiplyAtA(x: *const Vector, y: *Vector, n: usize) void {
    for (0..n) |i| {
        var sum: f64 = 0.0;
        for (0..n) |j| sum += element(i, j) * x[j];
        tmp[i] = sum;
    }
    for (0..n) |i| {
        var sum: f64 = 0.0;
        for (0..n) |j| sum += element(j, i) * tmp[j];
        y[i] = sum;
    }
}

export fn bench(size: c_int) f64 {
    const n: usize = @intCast(size);
    for (0..n) |i| u[i] = 1.0;
    for (0..10) |_| {
        multiplyAtA(&u, &v, n);
        multiplyAtA(&v, &u, n);
    }
    var uv: f64 = 0.0;
    var vv: f64 = 0.0;
    for (0..n) |i| {
        uv += u[i] * v[i];
        vv += v[i] * v[i];
    }
    return @sqrt(uv / vv);
}
