//! Functions of `f64`, one of the C library, and the monotonic clock.

use std::time::Instant;

unsafe extern "C" {
    // The standard library does not have the error function yet.
    safe fn erf(x: f64) -> f64;
}

fn main() {
    let start = Instant::now();
    let sum: f64 = (1..=200)
        .map(|i| f64::from(i) * 0.01)
        .map(|x| x.sin() * x.cos() + (-x).exp() + x.sqrt())
        .sum();
    let elapsed = start.elapsed();
    println!("sum = {sum:.9} (erf(1.0) = {:.9})", erf(1.0));
    println!("elapsed: {:.2} ms", elapsed.as_secs_f64() * 1000.0);
}
