//! CRC-32 with a table of 256 words over a 64 KiB buffer.

use std::ffi::c_int;

static TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < table.len() {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            bit += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

fn crc32(crc: u32, data: &[u8]) -> u32 {
    !data.iter().fold(!crc, |c, &byte| {
        TABLE[usize::from(c as u8 ^ byte)] ^ (c >> 8)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(reps: c_int) -> f64 {
    let mut data: Vec<u8> = (0..65536).map(|i| (i * 131 + (i >> 9)) as u8).collect();
    let mut sum = 0;
    // Each sum feeds the next input.
    for r in 0..reps as usize {
        sum = crc32(sum, &data);
        let byte = r % data.len();
        data[byte] ^= sum as u8;
    }
    f64::from(sum)
}
