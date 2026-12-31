// Cyclic Jacobi diagonalization of a real symmetric matrix.
pub fn solve(a: []f64, values: []f64, vectors: []f64, tolerance: f64, skip: f64) void {
    const n = values.len;
    for (0..n) |i| {
        for (0..n) |j| vectors[i * n + j] = if (i == j) 1.0 else 0.0;
    }
    for (0..60) |_| {
        var off: f64 = 0;
        for (0..n) |p| {
            for (p + 1..n) |q| {
                const apq = a[p * n + q];
                off += apq * apq;
            }
        }
        if (off < tolerance) break;
        for (0..n) |p| {
            for (p + 1..n) |q| {
                const apq = a[p * n + q];
                if (@abs(apq) < skip) continue;
                const app = a[p * n + p];
                const aqq = a[q * n + q];
                const tau = (aqq - app) / (2.0 * apq);
                const root = @sqrt(1.0 + tau * tau);
                const t = if (tau >= 0.0) 1.0 / (tau + root) else -1.0 / (-tau + root);
                const c = 1.0 / @sqrt(1.0 + t * t);
                const s = t * c;
                a[p * n + p] = app - t * apq;
                a[q * n + q] = aqq + t * apq;
                a[p * n + q] = 0.0;
                a[q * n + p] = 0.0;
                for (0..n) |r| {
                    if (r != p and r != q) {
                        const arp = a[r * n + p];
                        const arq = a[r * n + q];
                        a[r * n + p] = c * arp - s * arq;
                        a[p * n + r] = a[r * n + p];
                        a[r * n + q] = s * arp + c * arq;
                        a[q * n + r] = a[r * n + q];
                    }
                    const vrp = vectors[r * n + p];
                    const vrq = vectors[r * n + q];
                    vectors[r * n + p] = c * vrp - s * vrq;
                    vectors[r * n + q] = s * vrp + c * vrq;
                }
            }
        }
    }
    for (0..n) |i| values[i] = a[i * n + i];
    for (0..n) |i| {
        var best = i;
        for (i + 1..n) |j| {
            if (values[j] < values[best]) best = j;
        }
        if (best == i) continue;
        const tmp = values[i];
        values[i] = values[best];
        values[best] = tmp;
        for (0..n) |r| {
            const v = vectors[r * n + i];
            vectors[r * n + i] = vectors[r * n + best];
            vectors[r * n + best] = v;
        }
    }
}
