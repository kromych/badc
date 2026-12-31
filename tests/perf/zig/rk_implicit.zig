const State = [4]f64;
const gl4_b = State{
    1.73927422568726925e-01,
    3.26072577431273047e-01,
    3.26072577431273047e-01,
    1.73927422568726925e-01,
};
const gl4_a = [4]State{
    .{ 8.69637112843634624e-02, -2.66041800849987943e-02, 1.26274626894047250e-02, -3.55514968579568333e-03 },
    .{ 1.88118117499868065e-01, 1.63036288715636524e-01, -2.78804286024708949e-02, 6.73550059453815585e-03 },
    .{ 1.67191921974188779e-01, 3.53953006033743967e-01, 1.63036288715636524e-01, -1.41906949311411436e-02 },
    .{ 1.77482572254522603e-01, 3.13445114741868369e-01, 3.52676757516271866e-01, 8.69637112843634624e-02 },
};

fn kepler(s: *const State, ds: *State) void {
    const x = s[0];
    const y = s[1];
    const r2 = x * x + y * y;
    const inv_r3 = 1.0 / (r2 * @sqrt(r2));
    ds[0] = s[2];
    ds[1] = s[3];
    ds[2] = -x * inv_r3;
    ds[3] = -y * inv_r3;
}

fn rk4(s: *State, h: f64) void {
    var k1: State = undefined;
    var k2: State = undefined;
    var k3: State = undefined;
    var k4: State = undefined;
    var tmp: State = undefined;
    const half = 0.5 * h;
    kepler(s, &k1);
    for (0..4) |d| tmp[d] = s[d] + half * k1[d];
    kepler(&tmp, &k2);
    for (0..4) |d| tmp[d] = s[d] + half * k2[d];
    kepler(&tmp, &k3);
    for (0..4) |d| tmp[d] = s[d] + h * k3[d];
    kepler(&tmp, &k4);
    for (0..4) |d| {
        s[d] += (h / 6.0) * (k1[d] + 2.0 * k2[d] + 2.0 * k3[d] + k4[d]);
    }
}

fn rk8(s: *State, h: f64) void {
    var initial: State = undefined;
    kepler(s, &initial);
    var k: [4]State = @splat(initial);
    for (0..32) |_| {
        var max_diff: f64 = 0;
        for (0..4) |i| {
            var stage: State = undefined;
            const a = &gl4_a[i];
            for (0..4) |d| {
                stage[d] = s[d] + h * (a[0] * k[0][d] + a[1] * k[1][d] + a[2] * k[2][d] + a[3] * k[3][d]);
            }
            var next: State = undefined;
            kepler(&stage, &next);
            for (0..4) |d| {
                const diff = @abs(next[d] - k[i][d]);
                if (diff > max_diff) max_diff = diff;
                k[i][d] = next[d];
            }
        }
        if (max_diff < 1e-14) break;
    }
    for (0..4) |d| {
        s[d] += h * (gl4_b[0] * k[0][d] + gl4_b[1] * k[1][d] + gl4_b[2] * k[2][d] + gl4_b[3] * k[3][d]);
    }
}

fn energy(s: *const State) f64 {
    const r = @sqrt(s[0] * s[0] + s[1] * s[1]);
    return 0.5 * (s[2] * s[2] + s[3] * s[3]) - 1.0 / r;
}

extern fn hypot(x: f64, y: f64) f64;
var eps: f64 = 0.0;

export fn bench(orbits: c_int) f64 {
    const two_pi: f64 = 6.283185307179586476925286766559;
    const delta: *volatile f64 = &eps;
    var s4 = State{ 0.4 + delta.*, 0.0, 0.0, 2.0 };
    var s8 = State{ 0.4 + delta.*, 0.0, 0.0, 2.0 };
    const n: usize = @intCast(orbits);
    for (0..n * 2000) |_| rk4(&s4, two_pi / 2000);
    for (0..n * 200) |_| rk8(&s8, two_pi / 200);
    const err4 = hypot(s4[0] - 0.4, s4[1]);
    const err8 = hypot(s8[0] - 0.4, s8[1]);
    const l8 = s8[0] * s8[3] - s8[1] * s8[2];
    if (err4 > 1e-3 or @abs(energy(&s4) + 0.5) > 1e-6) return -1;
    if (err8 > 1e-8 or @abs(energy(&s8) + 0.5) > 1e-12 or @abs(l8 - 0.8) > 1e-12) return -1;
    return err4 + err8;
}
