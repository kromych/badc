//! The embedded-data codec round-trips any input and refuses a stream it
//! did not write.

use crate::badc_backend::lz::{compress, decompress};

fn samples() -> Vec<Vec<u8>> {
    let headers: Vec<u8> = (crate::c5::headers::embedded_headers().iter())
        .flat_map(|h| h.2.bytes())
        .collect();
    let mut noise = Vec::new();
    let mut x: u32 = 1;
    for _ in 0..5000 {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
        noise.push((x >> 16) as u8);
    }
    vec![
        Vec::new(),
        b"a".to_vec(),
        b"abcabcabcabcabcabcabcabcabc".to_vec(),
        vec![0; 100_000],
        noise,
        headers,
    ]
}

#[test]
fn every_input_round_trips() {
    for s in samples() {
        let packed = compress(&s);
        assert_eq!(
            decompress(&packed).as_deref(),
            Some(&s[..]),
            "{} bytes",
            s.len()
        );
    }
}

#[test]
fn a_damaged_stream_is_refused() {
    let text = b"int f(void) { return 1; } int g(void) { return 1; } int h(void);".repeat(8);
    let packed = compress(&text);
    for cut in 1..packed.len() {
        assert_eq!(decompress(&packed[..cut]), None, "cut at {cut}");
    }
    let mut long = packed.clone();
    long.push(0);
    assert_eq!(decompress(&long), None);
    // A match reaching before the start of the output.
    assert_eq!(decompress(&[8, 1, b'x', 3, 9]), None);
    // A match with distance zero.
    assert_eq!(decompress(&[8, 1, b'x', 3, 0]), None);
}
