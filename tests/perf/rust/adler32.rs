//! Adler-32 (RFC 1950) over a 64 KiB buffer.

use std::ffi::c_int;

const BASE: u32 = 65521;

fn adler32(sum: u32, data: &[u8]) -> u32 {
    let (mut a, mut b) = (sum & 0xffff, sum >> 16);
    // Neither sum overflows in a block of this size.
    for block in data.chunks(5536) {
        for &byte in block {
            a += u32::from(byte);
            b += a;
        }
        a %= BASE;
        b %= BASE;
    }
    a | b << 16
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(reps: c_int) -> f64 {
    let mut data: Vec<u8> = (0..65536).map(|i| (i * 131 + (i >> 9)) as u8).collect();
    let mut sum = 1;
    // Each sum feeds the next input.
    for r in 0..reps as usize {
        sum = adler32(sum, &data);
        let byte = r % data.len();
        data[byte] ^= sum as u8;
    }
    f64::from(sum)
}
