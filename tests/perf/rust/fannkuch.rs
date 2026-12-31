//! The most prefix reversals that bring 0 to the front, over all permutations.

use std::array;
use std::ffi::c_int;

/// Returns the checksum of the flip counts and the largest of them.
fn fannkuch(n: usize) -> (i32, i32) {
    let mut order: [u32; 16] = array::from_fn(|i| i as u32);
    let mut perm = [0; 16];
    let mut count = [0; 16];
    let (mut checksum, mut most) = (0, 0);
    let mut sign = 1;
    let mut r = n;
    loop {
        while r != 1 {
            count[r - 1] = r;
            r -= 1;
        }
        perm[..n].copy_from_slice(&order[..n]);
        let mut flips = 0;
        while perm[0] != 0 {
            let last = perm[0] as usize;
            perm[..=last].reverse();
            flips += 1;
        }
        most = most.max(flips);
        checksum += sign * flips;
        sign = -sign;
        loop {
            if r == n {
                return (checksum, most);
            }
            order[..=r].rotate_left(1);
            count[r] -= 1;
            if count[r] > 0 {
                break;
            }
            r += 1;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(size: c_int) -> f64 {
    match fannkuch(size as usize) {
        (checksum, 38) => f64::from(checksum),
        _ => -1.0,
    }
}
