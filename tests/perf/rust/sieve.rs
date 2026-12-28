//! Sieve of Eratosthenes with a byte per number.

use std::ffi::c_int;

#[unsafe(no_mangle)]
pub extern "C" fn bench(n: c_int) -> f64 {
    let limit = n as usize;
    let mut composite = vec![false; limit];
    let mut i = 2;
    while i * i < limit {
        if !composite[i] {
            for multiple in (i * i..limit).step_by(i) {
                composite[multiple] = true;
            }
        }
        i += 1;
    }
    composite.iter().skip(2).filter(|&&c| !c).count() as f64
}
