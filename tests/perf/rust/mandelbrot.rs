//! Mandelbrot set, a bit per pixel, hashed.

use std::ffi::c_int;

fn is_bounded(cr: f64, ci: f64) -> bool {
    let (mut zr, mut zi, mut zr2, mut zi2) = (0.0, 0.0, 0.0, 0.0);
    for _ in 0..50 {
        let zri = zr * zi;
        zi = zri + zri + ci;
        zr = zr2 - zi2 + cr;
        zr2 = zr * zr;
        zi2 = zi * zi;
        if zr2 + zi2 > 4.0 {
            return false;
        }
    }
    true
}

/// The rows from the bottom up, eight pixels a byte from its highest bit down.
fn render(n: usize) -> Vec<u8> {
    let size = n as f64;
    let row_bytes = n.div_ceil(8);
    let mut bitmap = vec![0; n * row_bytes];
    for (y, row) in bitmap.chunks_exact_mut(row_bytes).enumerate() {
        let ci = 2.0 * y as f64 / size - 1.0;
        let mut bits = 0;
        for x in 0..n {
            let cr = 2.0 * x as f64 / size - 1.5;
            bits = bits << 1 | u8::from(is_bounded(cr, ci));
            if x % 8 == 7 {
                row[x / 8] = bits;
                bits = 0;
            }
        }
        if n % 8 != 0 {
            row[n / 8] = bits << (8 - n % 8);
        }
    }
    bitmap
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(size: c_int) -> f64 {
    let bitmap = render(size as usize);
    let hash = bitmap.iter().fold(2166136261, |hash: u32, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16777619)
    });
    let pixels: u32 = bitmap.iter().map(|byte| byte.count_ones()).sum();
    if pixels == 1588053 {
        f64::from(hash)
    } else {
        -1.0
    }
}
