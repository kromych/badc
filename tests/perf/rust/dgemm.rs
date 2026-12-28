//! Matrix product in the loop order of the reference BLAS, a column at a time.

use std::ffi::c_int;

const N: usize = 360;

/// Sets `z` to the product of the column-major `n` by `n` matrices `x` and `y`.
fn dgemm(n: usize, x: &[f64], y: &[f64], z: &mut [f64]) {
    for (out, scales) in z.chunks_exact_mut(n).zip(y.chunks_exact(n)) {
        out.fill(0.0);
        for (column, scale) in x.chunks_exact(n).zip(scales) {
            for (sum, value) in out.iter_mut().zip(column) {
                *sum += scale * value;
            }
        }
    }
}

fn matrix(element: impl Fn(usize, usize) -> f64) -> Vec<f64> {
    (0..N * N).map(|k| element(k % N, k / N)).collect()
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(reps: c_int) -> f64 {
    let a = matrix(|i, j| (((17 * i + 37 * j + 3 * i * j) % 251) as f64 - 125.0) / 128.0);
    let mut b = matrix(|i, j| (((47 * i + 13 * j + 5 * i * j) % 257) as f64 - 128.0) / 128.0);
    let mut c = vec![0.0; N * N];
    let mut total = 0.0;
    for r in 1..=reps {
        for diagonal in b.iter_mut().step_by(N + 1) {
            *diagonal += 1.0 / 128.0;
        }
        dgemm(N, &a, &b, &mut c);
        let mut sum = 0.0;
        for (j, column) in c.chunks_exact(N).enumerate() {
            for (i, value) in column.iter().enumerate() {
                sum += value * ((i % 7 + 1) * (j % 11 + 1)) as f64;
            }
        }
        if sum * 16384.0 != -233852579.0 - 281295.0 * f64::from(r) {
            return -1.0;
        }
        total += sum;
    }
    total
}
