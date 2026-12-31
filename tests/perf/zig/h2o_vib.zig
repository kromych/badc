const jacobi = @import("common/jacobi.zig");

const n = 10;
const size = n * n * n;
const steps = 90;
const w1: f64 = 3832.17;
const w2: f64 = 1648.47;
const w3: f64 = 3942.53;
const Matrix = [n * n]f64;
const Grid = [size]f64;

var t1: Matrix = undefined;
var t2: Matrix = undefined;
var t3: Matrix = undefined;
var points1: [n]f64 = undefined;
var points2: [n]f64 = undefined;
var points3: [n]f64 = undefined;
var potential: Grid = undefined;
var basis: [steps]Grid = undefined;
var tridiag: [steps * steps]f64 = undefined;
var vectors: [steps * steps]f64 = undefined;
var levels: [steps]f64 = undefined;
var shift: f64 = 0;

fn buildDvr(omega: f64, points: *[n]f64, kinetic: *Matrix) void {
    var q: Matrix = @splat(0);
    var u: Matrix = undefined;
    for (0..n - 1) |m| {
        const v = @sqrt(0.5 * @as(f64, @floatFromInt(m + 1)));
        q[m * n + m + 1] = v;
        q[(m + 1) * n + m] = v;
    }
    jacobi.solve(&q, points, &u, 1e-24, 1e-15);

    // Transform the kinetic energy matrix to the Gauss-Hermite grid.
    var t: Matrix = @splat(0);
    var tmp: Matrix = undefined;
    for (0..n) |m| {
        t[m * n + m] = 0.5 * omega * (@as(f64, @floatFromInt(m)) + 0.5);
        if (m + 2 < n) {
            const off = -0.25 * omega * @sqrt(@as(f64, @floatFromInt((m + 1) * (m + 2))));
            t[m * n + m + 2] = off;
            t[(m + 2) * n + m] = off;
        }
    }
    for (0..n) |i| {
        for (0..n) |j| {
            var s: f64 = 0;
            for (0..n) |k| s += t[i * n + k] * u[k * n + j];
            tmp[i * n + j] = s;
        }
    }
    for (0..n) |i| {
        for (0..n) |j| {
            var s: f64 = 0;
            for (0..n) |k| s += u[k * n + i] * tmp[k * n + j];
            kinetic[i * n + j] = s;
        }
    }
}

fn buildPotential(delta: f64) void {
    for (points1, 0..) |x, i| {
        const x2 = x * x;
        const x3 = x2 * x;
        const x4 = x2 * x2;
        for (points2, 0..) |y, j| {
            const y2 = y * y;
            const y3 = y2 * y;
            const y4 = y2 * y2;
            for (points3, 0..) |z, k| {
                const z2 = z * z;
                const z4 = z2 * z2;
                const harmonic = 0.5 * ((w1 + delta) * x2 + w2 * y2 + w3 * z2);
                const cubic = (-309.5 / 6.0) * x3 + 0.5 * 36.0 * x2 * y + 0.5 * 155.0 * x * y2 +
                    (-62.0 / 6.0) * y3 + 0.5 * -922.0 * x * z2 + 0.5 * 142.0 * y * z2;
                const quartic = (35.0 / 24.0) * x4 + (12.0 / 24.0) * y4 + (38.0 / 24.0) * z4 +
                    0.25 * -22.0 * x2 * y2 + 0.25 * 95.0 * x2 * z2 + 0.25 * -24.0 * y2 * z2;
                const r2 = x2 + y2 + z2;
                const wall = 0.08 * r2 * r2;
                potential[(i * n + j) * n + k] = harmonic + cubic + quartic + wall;
            }
        }
    }
}

fn applyHamiltonian(input: *const Grid, out: *Grid) void {
    for (0..size) |i| out[i] = potential[i] * input[i];
    for (0..n) |i| {
        for (0..n) |ip| {
            const t = t1[i * n + ip];
            const src = input[ip * n * n ..];
            const dst = out[i * n * n ..];
            for (0..n * n) |jk| dst[jk] += t * src[jk];
        }
    }
    for (0..n) |i| {
        for (0..n) |j| {
            const dst = out[(i * n + j) * n ..];
            for (0..n) |jp| {
                const t = t2[j * n + jp];
                const src = input[(i * n + jp) * n ..];
                for (0..n) |k| dst[k] += t * src[k];
            }
        }
    }
    for (0..n * n) |ij| {
        const src = input[ij * n ..];
        const dst = out[ij * n ..];
        for (0..n) |k| {
            var s: f64 = 0;
            const row = t3[k * n ..];
            for (0..n) |kp| s += row[kp] * src[kp];
            dst[k] += s;
        }
    }
}

fn solveLanczos() void {
    var norm2: f64 = 0;
    for (0..size) |i| {
        const x: f64 = @floatFromInt(i + 1);
        const v = @sin(0.37 * x) + 0.5 * @cos(0.71 * x);
        basis[0][i] = v;
        norm2 += v * v;
    }
    const inv_norm = 1.0 / @sqrt(norm2);
    for (0..size) |i| basis[0][i] *= inv_norm;
    var alpha: [steps]f64 = undefined;
    var beta: [steps]f64 = undefined;
    var w: Grid = undefined;
    for (0..steps) |m| {
        applyHamiltonian(&basis[m], &w);
        var a: f64 = 0;
        for (0..size) |i| a += basis[m][i] * w[i];
        alpha[m] = a;

        // Two passes of Gram-Schmidt reorthogonalization.
        for (0..2) |_| {
            for (0..m + 1) |j| {
                var dot: f64 = 0;
                const q = &basis[j];
                for (0..size) |i| dot += q[i] * w[i];
                for (0..size) |i| w[i] -= dot * q[i];
            }
        }
        var b2: f64 = 0;
        for (0..size) |i| b2 += w[i] * w[i];
        const b = @sqrt(b2);
        beta[m] = b;
        if (m + 1 < steps) {
            const inv_b: f64 = if (b > 1e-14) 1.0 / b else 0.0;
            for (0..size) |i| basis[m + 1][i] = w[i] * inv_b;
        }
    }
    @memset(&tridiag, 0);
    for (0..steps) |m| {
        tridiag[m * steps + m] = alpha[m];
        if (m + 1 < steps) {
            tridiag[m * steps + m + 1] = beta[m];
            tridiag[(m + 1) * steps + m] = beta[m];
        }
    }
    jacobi.solve(&tridiag, &levels, &vectors, 1e-24, 1e-15);
}

export fn bench(reps: c_int) f64 {
    const delta: *volatile f64 = &shift;
    buildDvr(w1 + delta.*, &points1, &t1);
    buildDvr(w2, &points2, &t2);
    buildDvr(w3, &points3, &t3);
    buildPotential(delta.*);
    var checksum: f64 = 0;
    var r: i32 = 0;
    while (r < reps) : (r += 1) {
        solveLanczos();
        checksum += levels[0] + levels[1] + levels[3] + levels[4];
    }
    const zpe = levels[0];
    const nu2 = levels[1] - zpe;
    const overtone = levels[2] - zpe;
    const nu1 = levels[3] - zpe;
    const nu3 = levels[4] - zpe;
    if (zpe < 4400.0 or zpe > 4900.0 or nu2 < 1450.0 or nu2 > 1750.0 or
        overtone <= nu2 or nu1 <= overtone or nu3 <= nu1 or nu1 < 3400.0 or
        nu1 > 3950.0 or nu3 < 3500.0 or nu3 > 4050.0 or checksum <= 0.0) return -1;
    return zpe + nu2 + overtone + nu1 + nu3;
}
