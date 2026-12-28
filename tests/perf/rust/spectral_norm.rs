//! Spectral norm of the matrix 1 / ((i + j)(i + j + 1) / 2 + i + 1) by the power method.

use std::ffi::c_int;

fn element(i: u32, j: u32) -> f64 {
    1.0 / f64::from((i + j) * (i + j + 1) / 2 + i + 1)
}

fn multiply(x: &[f64], y: &mut [f64], element: impl Fn(u32, u32) -> f64) {
    for (i, out) in (0..).zip(y) {
        *out = (0..).zip(x).map(|(j, value)| element(i, j) * value).sum();
    }
}

/// Multiplies `x` by the matrix and then by its transpose.
fn multiply_at_a(x: &[f64], y: &mut [f64], tmp: &mut [f64]) {
    multiply(x, tmp, element);
    multiply(tmp, y, |i, j| element(j, i));
}

fn dot(x: &[f64], y: &[f64]) -> f64 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(size: c_int) -> f64 {
    let n = size as usize;
    let mut u = vec![1.0; n];
    let mut v = vec![0.0; n];
    let mut tmp = vec![0.0; n];
    for _ in 0..10 {
        multiply_at_a(&u, &mut v, &mut tmp);
        multiply_at_a(&v, &mut u, &mut tmp);
    }
    (dot(&u, &v) / dot(&v, &v)).sqrt()
}
