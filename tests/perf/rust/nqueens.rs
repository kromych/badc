//! Solutions of the n queens problem, counted by backtracking over bitmasks.

use std::ffi::c_int;

fn place(columns: u32, left: u32, right: u32, full: u32) -> i64 {
    if columns == full {
        return 1;
    }
    let mut count = 0;
    let mut free = full & !(columns | left | right);
    while free != 0 {
        let bit = free & free.wrapping_neg();
        free ^= bit;
        count += place(columns | bit, (left | bit) << 1, (right | bit) >> 1, full);
    }
    count
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(n: c_int) -> f64 {
    let total: i64 = (1..=n).map(|width| place(0, 0, 0, (1 << width) - 1)).sum();
    total as f64
}
