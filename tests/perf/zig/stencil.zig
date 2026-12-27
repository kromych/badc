const size = 640;
var u: [size][size]f64 = undefined;
var v: [size][size]f64 = undefined;

export fn bench(steps: c_int) f64 {
    for (0..size) |y| {
        for (0..size) |x| {
            const seed = (17 * x + 23 * y + x * y) % 251;
            u[y][x] = @as(f64, @floatFromInt(seed)) / 256.0;
        }
    }
    var step: i32 = 0;
    while (step < steps) : (step += 1) {
        for (1..size - 1) |y| {
            for (1..size - 1) |x| {
                v[y][x] = 0.5 * u[y][x] + 0.125 *
                    (u[y][x - 1] + u[y][x + 1] + u[y - 1][x] + u[y + 1][x]);
            }
        }
        for (1..size - 1) |y| {
            for (1..size - 1) |x| u[y][x] = v[y][x];
        }
    }
    var sum: f64 = 0;
    for (0..size) |y| {
        for (0..size) |x| {
            sum += u[y][x] * @as(f64, @floatFromInt(1 + (x + 3 * y) % 13));
        }
    }
    return sum;
}
