//! The degree-15 Taylor polynomial of exp by Horner's rule and by Estrin's scheme.

use std::ffi::c_int;

const POINTS: usize = 4096;

fn horner(c: &[f64; 16], x: f64) -> f64 {
    let [rest @ .., last] = c;
    rest.iter().rev().fold(*last, |sum, term| term + x * sum)
}

fn estrin(c: &[f64; 16], x: f64) -> f64 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x8 = x4 * x4;
    let pair = |i: usize| c[i] + c[i + 1] * x;
    let quad = |i: usize| pair(i) + pair(i + 2) * x2;
    let oct = |i: usize| quad(i) + quad(i + 4) * x4;
    oct(0) + oct(8) * x8
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(reps: c_int) -> f64 {
    let mut coefficients = [1.0; 16];
    for k in 1..coefficients.len() {
        coefficients[k] = coefficients[k - 1] / k as f64;
    }
    let points: Vec<f64> = (0..POINTS)
        .map(|i| (i as f64 + 0.5) / POINTS as f64 - 0.5)
        .collect();
    let mut horner_sum = 0.0;
    for _ in 0..reps {
        for &x in &points {
            horner_sum += horner(&coefficients, x);
        }
    }
    let mut estrin_sum = 0.0;
    for _ in 0..reps {
        for &x in &points {
            estrin_sum += estrin(&coefficients, x);
        }
    }
    horner_sum + estrin_sum
}
