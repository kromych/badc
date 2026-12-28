//! Naive recursive Fibonacci.

use std::ffi::c_int;

fn fib(n: i32) -> i64 {
    if n < 2 {
        i64::from(n)
    } else {
        fib(n - 1) + fib(n - 2)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(n: c_int) -> f64 {
    fib(n) as f64
}
