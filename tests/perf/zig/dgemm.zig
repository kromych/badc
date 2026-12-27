const size = 360;
const Matrix = [size * size]f64;
var a: Matrix = undefined;
var b: Matrix = undefined;
var c: Matrix = undefined;

fn dgemm(x: *const Matrix, y: *const Matrix, z: *Matrix) void {
    for (0..size) |j| {
        for (0..size) |i| z[i + j * size] = 0.0;
        for (0..size) |k| {
            const scale = y[k + j * size];
            for (0..size) |i| {
                z[i + j * size] += scale * x[i + k * size];
            }
        }
    }
}

export fn bench(reps: c_int) f64 {
    for (0..size) |j| {
        for (0..size) |i| {
            const x: f64 = @floatFromInt((17 * i + 37 * j + 3 * i * j) % 251);
            const y: f64 = @floatFromInt((47 * i + 13 * j + 5 * i * j) % 257);
            a[i + j * size] = (x - 125.0) / 128.0;
            b[i + j * size] = (y - 128.0) / 128.0;
        }
    }
    var total: f64 = 0;
    var r: i32 = 1;
    while (r <= reps) : (r += 1) {
        for (0..size) |i| b[i + i * size] += 1.0 / 128.0;
        dgemm(&a, &b, &c);
        var sum: f64 = 0;
        for (0..size) |j| {
            for (0..size) |i| {
                const weight: f64 = @floatFromInt((i % 7 + 1) * (j % 11 + 1));
                sum += c[i + j * size] * weight;
            }
        }
        if (sum * 16384.0 != -233852579.0 - 281295.0 * @as(f64, @floatFromInt(r))) return -1;
        total += sum;
    }
    return total;
}
