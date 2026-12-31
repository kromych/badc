//! Five-point diffusion with fixed boundaries.

use std::ffi::c_int;

const SIZE: usize = 640;

type Grid = Vec<[f64; SIZE]>;

fn relax(u: &Grid, v: &mut Grid) {
    for y in 1..SIZE - 1 {
        let (above, row, below) = (&u[y - 1], &u[y], &u[y + 1]);
        let out = &mut v[y];
        for x in 1..SIZE - 1 {
            out[x] = 0.5 * row[x] + 0.125 * (row[x - 1] + row[x + 1] + above[x] + below[x]);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(steps: c_int) -> f64 {
    let mut u = vec![[0.0; SIZE]; SIZE];
    for (y, row) in u.iter_mut().enumerate() {
        for (x, value) in row.iter_mut().enumerate() {
            *value = ((17 * x + 23 * y + x * y) % 251) as f64 / 256.0;
        }
    }
    let mut v = vec![[0.0; SIZE]; SIZE];
    for _ in 0..steps {
        relax(&u, &mut v);
        for (to, from) in u.iter_mut().zip(&v).take(SIZE - 1).skip(1) {
            to[1..SIZE - 1].copy_from_slice(&from[1..SIZE - 1]);
        }
    }
    let mut checksum = 0.0;
    for (y, row) in u.iter().enumerate() {
        for (x, value) in row.iter().enumerate() {
            checksum += value * (1 + (x + 3 * y) % 13) as f64;
        }
    }
    checksum
}
