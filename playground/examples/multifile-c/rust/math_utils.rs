use std::sync::atomic::{AtomicU32, Ordering};

static CALLS: AtomicU32 = AtomicU32::new(0);

/// How often the functions of this module were called.
pub fn calls() -> u32 {
    CALLS.load(Ordering::Relaxed)
}

pub fn gcd(a: i64, b: i64) -> u64 {
    CALLS.fetch_add(1, Ordering::Relaxed);
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `base` to the power of `exponent`, by repeated squaring.
pub fn pow(mut base: i64, mut exponent: u32) -> i64 {
    CALLS.fetch_add(1, Ordering::Relaxed);
    let mut result = 1;
    while exponent > 0 {
        if exponent % 2 == 1 {
            result *= base;
        }
        exponent /= 2;
        if exponent > 0 {
            base *= base;
        }
    }
    result
}
