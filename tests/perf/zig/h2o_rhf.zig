const jacobi = @import("common/jacobi.zig");

extern fn erf(x: f64) f64;
extern fn pow(x: f64, y: f64) f64;

const pi: f64 = 3.1415926535897932384626433832795;
const ang_to_bohr: f64 = 1.8897261254578281;
const ha_to_ev: f64 = 27.211386245988;
const nao = 13;
const nocc = 5;
const nvirt = nao - nocc;
const ncis = nocc * nvirt;
const Position = [3]f64;
const Powers = [3]usize;
const Matrix = [nao * nao]f64;
const Tensor = [nao][nao][nao][nao]f64;

var eri_ao: Tensor = undefined;
var eri_mo: Tensor = undefined;
var tmp1: Tensor = undefined;
var tmp2: Tensor = undefined;
var cis_mat: [ncis * ncis]f64 = undefined;
var cis_vec: [ncis * ncis]f64 = undefined;
var cis_eval: [ncis]f64 = undefined;
var dr: f64 = 0;

fn real(x: anytype) f64 {
    return @floatFromInt(x);
}

fn norm2(delta: Position) f64 {
    return delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
}

// The Gaussian normalization uses (2 * l - 1)!! for each axis.
fn oddFactorial(l: usize) f64 {
    var result: f64 = 1.0;
    var k = l;
    while (k > 1) : (k -= 1) result *= real(2 * k - 1);
    return result;
}

fn normalization(a: f64, powers: Powers) f64 {
    const p = pow(2.0 * a / pi, 0.75);
    const num = pow(4.0 * a, 0.5 * real(powers[0] + powers[1] + powers[2]));
    const den = @sqrt(oddFactorial(powers[0]) * oddFactorial(powers[1]) * oddFactorial(powers[2]));
    return p * num / den;
}

const Cgto = struct {
    center: Position,
    powers: Powers,
    count: usize,
    alpha: [6]f64,
    coef: [6]f64,

    fn init(g: *Cgto, center: Position, powers: Powers, alpha: []const f64, coef: []const f64) void {
        g.center = center;
        g.powers = powers;
        g.count = alpha.len;
        for (0..alpha.len) |i| {
            g.alpha[i] = alpha[i];
            g.coef[i] = coef[i] * normalization(alpha[i], powers);
        }
    }
};

fn build631g(positions: *const [3]Position, basis: *[nao]Cgto) void {
    const o1s_a = [_]f64{ 5484.671660, 825.2349460, 188.0469580, 52.96450000, 16.89757040, 5.799635340 };
    const o1s_c = [_]f64{ 0.001831074430, 0.01395017220, 0.06844507810, 0.2327143360, 0.4701928980, 0.3585208530 };
    const o2sp_a = [_]f64{ 15.53961625, 3.599933586, 1.013761750 };
    const o2s_c = [_]f64{ -0.1107775495, -0.1480262627, 1.130767015 };
    const o2p_c = [_]f64{ 0.07087426823, 0.3397528391, 0.7271585773 };
    const o3sp_a = [_]f64{0.2700058226};
    const unit_c = [_]f64{1.0};
    const h1s_a = [_]f64{ 18.73113696, 2.825394365, 0.6401216923 };
    const h1s_c = [_]f64{ 0.03349460434, 0.2347269535, 0.8137573261 };
    const h2s_a = [_]f64{0.1612777588};

    const s = Powers{ 0, 0, 0 };
    const oxygen = positions[0];
    basis[0].init(oxygen, s, &o1s_a, &o1s_c);
    basis[1].init(oxygen, s, &o2sp_a, &o2s_c);
    basis[5].init(oxygen, s, &o3sp_a, &unit_c);
    for (0..3) |axis| {
        var p = s;
        p[axis] = 1;
        basis[2 + axis].init(oxygen, p, &o2sp_a, &o2p_c);
        basis[6 + axis].init(oxygen, p, &o3sp_a, &unit_c);
    }
    for (0..2) |i| {
        basis[9 + 2 * i].init(positions[i + 1], s, &h1s_a, &h1s_c);
        basis[10 + 2 * i].init(positions[i + 1], s, &h2s_a, &unit_c);
    }
}

fn boys(mmax: usize, t: f64, f: *[5]f64) void {
    if (t < 1e-7) {
        for (0..mmax + 1) |m| {
            f[m] = 1.0 / real(2 * m + 1) - t / real(2 * m + 3) + 0.5 * t * t / real(2 * m + 5);
        }
        return;
    }
    const exp_mt = @exp(-t);
    if (t > 25.0) {
        const inv = 0.5 / t;
        f[0] = 0.5 * @sqrt(pi / t) * erf(@sqrt(t));
        for (0..mmax) |m| f[m + 1] = (real(2 * m + 1) * f[m] - exp_mt) * inv;
        return;
    }
    const top = mmax + 12;
    var term = 1.0 / real(2 * top + 1);
    var sum = term;
    for (1..40) |k| {
        term *= (2.0 * t) / real(2 * top + 2 * k + 1);
        sum += term;
        if (term < 1e-16 * sum) break;
    }
    var fm = exp_mt * sum;
    var m = top;
    while (m > 0) : (m -= 1) {
        if (m <= mmax) f[m] = fm;
        fm = (2.0 * t * fm + exp_mt) / real(2 * m - 1);
    }
    f[0] = fm;
}

// 1D McMurchie-Davidson Hermite expansion.
fn hermiteE(i: usize, j: usize, t: i32, x: f64, a: f64, b: f64) f64 {
    if (t < 0 or t > i + j) return 0.0;
    const p = a + b;
    const q = a * b / p;
    if (i == 0 and j == 0) return @exp(-q * x * x);
    if (j == 0) {
        return (1.0 / (2.0 * p)) * hermiteE(i - 1, 0, t - 1, x, a, b) -
            (q * x / a) * hermiteE(i - 1, 0, t, x, a, b) +
            real(t + 1) * hermiteE(i - 1, 0, t + 1, x, a, b);
    }
    return (1.0 / (2.0 * p)) * hermiteE(i, j - 1, t - 1, x, a, b) +
        (q * x / b) * hermiteE(i, j - 1, t, x, a, b) +
        real(t + 1) * hermiteE(i, j - 1, t + 1, x, a, b);
}

fn hermiteR(t: usize, u: usize, v: usize, n: usize, p: f64, delta: *const Position, f: *const [5]f64) f64 {
    if (t == 0 and u == 0 and v == 0) {
        var scale: f64 = 1.0;
        for (0..n) |_| scale *= -2.0 * p;
        return scale * f[n];
    }
    if (t > 0) {
        var r = delta[0] * hermiteR(t - 1, u, v, n + 1, p, delta, f);
        if (t > 1) r += real(t - 1) * hermiteR(t - 2, u, v, n + 1, p, delta, f);
        return r;
    }
    if (u > 0) {
        var r = delta[1] * hermiteR(0, u - 1, v, n + 1, p, delta, f);
        if (u > 1) r += real(u - 1) * hermiteR(0, u - 2, v, n + 1, p, delta, f);
        return r;
    }
    var r = delta[2] * hermiteR(0, 0, v - 1, n + 1, p, delta, f);
    if (v > 1) r += real(v - 1) * hermiteR(0, 0, v - 2, n + 1, p, delta, f);
    return r;
}

fn overlap(ga: *const Cgto, gb: *const Cgto, a: f64, b: f64, lb: Powers) f64 {
    var result = pow(pi / (a + b), 1.5);
    inline for (0..3) |i| {
        result *= hermiteE(ga.powers[i], lb[i], 0, ga.center[i] - gb.center[i], a, b);
    }
    return result;
}

fn kinetic(ga: *const Cgto, gb: *const Cgto, a: f64, b: f64) f64 {
    const l = gb.powers;
    const t0 = b * real(2 * (l[0] + l[1] + l[2]) + 3) * overlap(ga, gb, a, b, l);
    var plus: f64 = 0;
    var minus: f64 = 0;
    inline for (0..3) |i| {
        var raised = l;
        raised[i] += 2;
        plus += overlap(ga, gb, a, b, raised);
        if (l[i] >= 2) {
            var lowered = l;
            lowered[i] -= 2;
            minus += real(l[i] * (l[i] - 1)) * overlap(ga, gb, a, b, lowered);
        }
    }
    return t0 - 2.0 * b * b * plus - 0.5 * minus;
}

const Expansion = struct {
    max: Powers,
    e: [3][3]f64,

    fn init(self: *Expansion, ga: *const Cgto, gb: *const Cgto, a: f64, b: f64) void {
        inline for (0..3) |i| {
            const l = ga.powers[i];
            const m = gb.powers[i];
            self.max[i] = l + m;
            for (0..l + m + 1) |k| {
                self.e[i][k] = hermiteE(l, m, @intCast(k), ga.center[i] - gb.center[i], a, b);
            }
        }
    }

    fn order(self: *const Expansion) usize {
        return self.max[0] + self.max[1] + self.max[2];
    }
};

fn nuclear(ga: *const Cgto, gb: *const Cgto, a: f64, b: f64, center: Position) f64 {
    const p = a + b;
    var delta: Position = undefined;
    for (0..3) |i| delta[i] = (a * ga.center[i] + b * gb.center[i]) / p - center[i];
    var ab: Expansion = undefined;
    ab.init(ga, gb, a, b);
    var f: [5]f64 = undefined;
    boys(ab.order(), p * norm2(delta), &f);
    var value: f64 = 0;
    for (0..ab.max[0] + 1) |t| {
        for (0..ab.max[1] + 1) |u| {
            for (0..ab.max[2] + 1) |v| {
                value += ab.e[0][t] * ab.e[1][u] * ab.e[2][v] * hermiteR(t, u, v, 0, p, &delta, &f);
            }
        }
    }
    return (2.0 * pi / p) * value;
}

fn primitiveEri(ga: *const Cgto, gb: *const Cgto, gc: *const Cgto, gd: *const Cgto, a: f64, b: f64, c: f64, d: f64) f64 {
    const p = a + b;
    const q = c + d;
    const alpha = p * q / (p + q);
    var delta: Position = undefined;
    for (0..3) |i| {
        delta[i] = (a * ga.center[i] + b * gb.center[i]) / p - (c * gc.center[i] + d * gd.center[i]) / q;
    }
    var ab: Expansion = undefined;
    var cd: Expansion = undefined;
    ab.init(ga, gb, a, b);
    cd.init(gc, gd, c, d);
    var f: [5]f64 = undefined;
    boys(ab.order() + cd.order(), alpha * norm2(delta), &f);
    var value: f64 = 0;
    for (0..ab.max[0] + 1) |t| {
        for (0..ab.max[1] + 1) |u| {
            for (0..ab.max[2] + 1) |v| {
                const e1 = ab.e[0][t] * ab.e[1][u] * ab.e[2][v];
                if (e1 == 0.0) continue;
                for (0..cd.max[0] + 1) |tau| {
                    for (0..cd.max[1] + 1) |nu| {
                        for (0..cd.max[2] + 1) |phi| {
                            const e2 = cd.e[0][tau] * cd.e[1][nu] * cd.e[2][phi];
                            if (e2 == 0.0) continue;
                            const sign: f64 = if ((tau + nu + phi) & 1 != 0) -1.0 else 1.0;
                            value += sign * e1 * e2 * hermiteR(t + tau, u + nu, v + phi, 0, alpha, &delta, &f);
                        }
                    }
                }
            }
        }
    }
    return (2.0 * pow(pi, 2.5) / (p * q * @sqrt(p + q))) * value;
}

fn contractedEri(a: *const Cgto, b: *const Cgto, c: *const Cgto, d: *const Cgto) f64 {
    var sum: f64 = 0;
    for (0..a.count) |ia| {
        for (0..b.count) |ib| {
            const cab = a.coef[ia] * b.coef[ib];
            for (0..c.count) |ic| {
                const cabc = cab * c.coef[ic];
                for (0..d.count) |id| {
                    sum += cabc * d.coef[id] * primitiveEri(a, b, c, d, a.alpha[ia], b.alpha[ib], c.alpha[ic], d.alpha[id]);
                }
            }
        }
    }
    return sum;
}

const charges = [3]f64{ 8, 1, 1 };

fn oneElectron(basis: *const [nao]Cgto, positions: *const [3]Position, s: *Matrix, core: *Matrix) void {
    for (0..nao) |i| {
        const ga = &basis[i];
        for (i..nao) |j| {
            const gb = &basis[j];
            var sij: f64 = 0;
            var tij: f64 = 0;
            var vij: f64 = 0;
            for (0..ga.count) |ia| {
                for (0..gb.count) |ib| {
                    const cc = ga.coef[ia] * gb.coef[ib];
                    const a = ga.alpha[ia];
                    const b = gb.alpha[ib];
                    sij += cc * overlap(ga, gb, a, b, gb.powers);
                    tij += cc * kinetic(ga, gb, a, b);
                    for (0..3) |k| {
                        vij -= charges[k] * cc * nuclear(ga, gb, a, b, positions[k]);
                    }
                }
            }
            s[i * nao + j] = sij;
            s[j * nao + i] = sij;
            core[i * nao + j] = tij + vij;
            core[j * nao + i] = tij + vij;
        }
    }
}

fn twoElectron(basis: *const [nao]Cgto) void {
    for (0..nao) |i| {
        for (0..i + 1) |j| {
            const ij = i * (i + 1) / 2 + j;
            for (0..nao) |k| {
                for (0..k + 1) |l| {
                    const kl = k * (k + 1) / 2 + l;
                    if (ij < kl) continue;
                    const v = contractedEri(&basis[i], &basis[j], &basis[k], &basis[l]);
                    eri_ao[i][j][k][l] = v;
                    eri_ao[j][i][k][l] = v;
                    eri_ao[i][j][l][k] = v;
                    eri_ao[j][i][l][k] = v;
                    eri_ao[k][l][i][j] = v;
                    eri_ao[l][k][i][j] = v;
                    eri_ao[k][l][j][i] = v;
                    eri_ao[l][k][j][i] = v;
                }
            }
        }
    }
}

fn orthogonalize(s: *Matrix, x: *Matrix) void {
    var values: [nao]f64 = undefined;
    var vectors: Matrix = undefined;
    jacobi.solve(s, &values, &vectors, 1e-28, 1e-16);
    for (0..nao) |i| {
        for (0..nao) |j| {
            var sum: f64 = 0;
            for (0..nao) |k| {
                sum += vectors[i * nao + k] * (1.0 / @sqrt(values[k])) * vectors[j * nao + k];
            }
            x[i * nao + j] = sum;
        }
    }
}

fn multiply(a: *const Matrix, b: *const Matrix, result: *Matrix, comptime transpose_a: bool) void {
    for (0..nao) |i| {
        for (0..nao) |j| {
            var sum: f64 = 0;
            for (0..nao) |k| {
                const index = if (transpose_a) k * nao + i else i * nao + k;
                sum += a[index] * b[k * nao + j];
            }
            result[i * nao + j] = sum;
        }
    }
}

fn selfConsistentField(core: *const Matrix, x: *const Matrix, c: *Matrix, eps: *[nao]f64) f64 {
    var density: Matrix = @splat(0);
    var fock: Matrix = undefined;
    var fp: Matrix = undefined;
    var tmp: Matrix = undefined;
    var cp: Matrix = undefined;
    var energy: f64 = 0;
    var prev: f64 = 0;
    for (0..80) |iter| {
        for (0..nao) |i| {
            for (0..nao) |j| {
                var g: f64 = 0;
                for (0..nao) |k| {
                    for (0..nao) |l| {
                        g += density[k * nao + l] * (2.0 * eri_ao[i][j][k][l] - eri_ao[i][k][j][l]);
                    }
                }
                fock[i * nao + j] = core[i * nao + j] + g;
            }
        }
        energy = 0;
        for (0..nao * nao) |ij| energy += density[ij] * (core[ij] + fock[ij]);
        multiply(&fock, x, &tmp, false);
        multiply(x, &tmp, &fp, true);
        jacobi.solve(&fp, eps, &cp, 1e-28, 1e-16);
        multiply(x, &cp, c, false);

        var max_diff: f64 = 0;
        for (0..nao) |i| {
            for (0..nao) |j| {
                var d: f64 = 0;
                for (0..nocc) |m| d += c[i * nao + m] * c[j * nao + m];
                const diff = @abs(d - density[i * nao + j]);
                if (diff > max_diff) max_diff = diff;
                density[i * nao + j] = d;
            }
        }
        if (iter > 0 and @abs(energy - prev) < 1e-12 and max_diff < 1e-10) break;
        prev = energy;
    }
    return energy;
}

// Transform one tensor index at a time from atomic to molecular orbitals.
fn transform(c: *const Matrix) void {
    for (0..nao) |p| {
        for (0..nao) |j| {
            for (0..nao) |k| {
                for (0..nao) |l| {
                    var sum: f64 = 0;
                    for (0..nao) |i| sum += c[i * nao + p] * eri_ao[i][j][k][l];
                    tmp1[p][j][k][l] = sum;
                }
            }
        }
    }
    for (0..nao) |p| {
        for (0..nao) |q| {
            for (0..nao) |k| {
                for (0..nao) |l| {
                    var sum: f64 = 0;
                    for (0..nao) |j| sum += c[j * nao + q] * tmp1[p][j][k][l];
                    tmp2[p][q][k][l] = sum;
                }
            }
        }
    }
    for (0..nao) |p| {
        for (0..nao) |q| {
            for (0..nao) |r| {
                for (0..nao) |l| {
                    var sum: f64 = 0;
                    for (0..nao) |k| sum += c[k * nao + r] * tmp2[p][q][k][l];
                    tmp1[p][q][r][l] = sum;
                }
            }
        }
    }
    for (0..nao) |p| {
        for (0..nao) |q| {
            for (0..nao) |r| {
                for (0..nao) |s| {
                    var sum: f64 = 0;
                    for (0..nao) |l| sum += c[l * nao + s] * tmp1[p][q][r][l];
                    eri_mo[p][q][r][s] = sum;
                }
            }
        }
    }
}

fn correlation(eps: *const [nao]f64) f64 {
    var energy: f64 = 0;
    for (0..nocc) |i| {
        for (0..nocc) |j| {
            for (nocc..nao) |a| {
                for (nocc..nao) |b| {
                    const iajb = eri_mo[i][a][j][b];
                    const ibja = eri_mo[i][b][j][a];
                    energy += iajb * (2.0 * iajb - ibja) / (eps[i] + eps[j] - eps[a] - eps[b]);
                }
            }
        }
    }
    return energy;
}

fn singletCis(eps: *const [nao]f64) void {
    for (0..nocc) |i| {
        for (0..nvirt) |a| {
            const row = i * nvirt + a;
            for (0..nocc) |j| {
                for (0..nvirt) |b| {
                    const col = j * nvirt + b;
                    var value = 2.0 * eri_mo[i][a + nocc][j][b + nocc] - eri_mo[i][j][a + nocc][b + nocc];
                    if (i == j and a == b) value += eps[a + nocc] - eps[i];
                    cis_mat[row * ncis + col] = value;
                }
            }
        }
    }
    jacobi.solve(&cis_mat, &cis_eval, &cis_vec, 1e-28, 1e-16);
}

const Result = struct {
    rhf: f64,
    mp2: f64,
    cis1: f64,
    cis2: f64,
};

fn solve(r: f64, theta: f64) Result {
    const hy = r * @sin(0.5 * theta);
    const hz = r * @cos(0.5 * theta);
    const positions = [3]Position{ .{ 0, 0, 0 }, .{ 0, hy, hz }, .{ 0, -hy, hz } };
    var basis: [nao]Cgto = undefined;
    build631g(&positions, &basis);
    var repulsion: f64 = 0;
    for (0..3) |a| {
        for (a + 1..3) |b| {
            var delta: Position = undefined;
            for (0..3) |i| delta[i] = positions[a][i] - positions[b][i];
            repulsion += charges[a] * charges[b] / @sqrt(norm2(delta));
        }
    }
    var s: Matrix = undefined;
    var core: Matrix = undefined;
    oneElectron(&basis, &positions, &s, &core);
    twoElectron(&basis);
    var x: Matrix = undefined;
    orthogonalize(&s, &x);
    var c: Matrix = undefined;
    var eps: [nao]f64 = undefined;
    const electronic = selfConsistentField(&core, &x, &c, &eps);
    transform(&c);
    const mp2 = correlation(&eps);
    singletCis(&eps);
    return .{
        .rhf = electronic + repulsion,
        .mp2 = mp2,
        .cis1 = cis_eval[0] * ha_to_ev,
        .cis2 = cis_eval[1] * ha_to_ev,
    };
}

export fn bench(scans: c_int) f64 {
    const delta: *volatile f64 = &dr;
    const r_eq = (0.9572 + delta.*) * ang_to_bohr;
    const theta_eq = 104.52 * (pi / 180.0);
    var eq: Result = undefined;
    var scan_sum: f64 = 0;
    var s: i32 = 0;
    while (s < scans) : (s += 1) {
        const m = solve(r_eq + 0.02 * real(s), theta_eq);
        if (s == 0) eq = m;
        scan_sum += m.rhf + m.mp2;
    }
    if (scan_sum >= 0.0 or @abs(eq.rhf + 75.9839) > 0.005 or @abs(eq.mp2 + 0.134) > 0.015 or
        eq.cis1 < 7.0 or eq.cis1 > 11.5 or eq.cis2 <= eq.cis1) return -1;
    return eq.rhf + eq.mp2 + eq.cis1 + eq.cis2;
}
