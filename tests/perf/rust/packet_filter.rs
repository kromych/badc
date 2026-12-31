//! Packet classification and checksum over a stream of words, called with two sets of flags.

use std::ffi::c_int;
use std::hint::black_box;

const FAST: u32 = 0x01;
const STRICT_ALIGN: u32 = 0x02;
const TRACE: u32 = 0x04;
const SLOW_CRC: u32 = 0x08;
const TAG_A: u32 = 0x10;
const TAG_B: u32 = 0x20;

struct FilterConfig {
    poly: u32,
    mix_rounds: u32,
    tag_mask: u32,
    lane_shift: u32,
    threshold: u32,
}

static DEFAULT_CONFIG: FilterConfig = FilterConfig {
    poly: 0xedb8_8320,
    mix_rounds: 16,
    tag_mask: 0x00ff_00ff,
    lane_shift: 5,
    threshold: 0x1000_0000,
};

impl FilterConfig {
    fn mix_key(&self) -> u32 {
        let mut acc = 0x811c_9dc5 ^ self.tag_mask;
        for round in 1..=self.mix_rounds {
            acc = crc_steps(acc ^ round.wrapping_mul(0x9e37_79b1), self.poly, 8);
        }
        acc
    }

    fn class_mask(&self) -> u32 {
        let mut mask = self.tag_mask;
        for _ in 0..4 {
            mask ^= mask.rotate_left(self.lane_shift);
            mask = mask.wrapping_add(0x1020_3040);
        }
        mask
    }
}

fn crc_steps(mut x: u32, poly: u32, bits: u32) -> u32 {
    for _ in 0..bits {
        x = (x >> 1) ^ (poly & (x & 1).wrapping_neg());
    }
    x
}

/// Returns the hash after the stream and the number of hits.
fn process_stream(
    words: &[u32],
    config: &FilterConfig,
    flags: u32,
    stride: usize,
    initial: u64,
) -> (u64, u64) {
    if stride == 0 || stride % 4 != 0 {
        return (0, 0);
    }
    let mix_key = config.mix_key();
    let class_mask = config.class_mask();
    let shift = config.lane_shift;
    let mut hash = initial;
    let mut hits = 0;
    for (i, window) in words.windows(4).enumerate().step_by(stride) {
        let (mut w0, w1, w2, w3) = (window[0], window[1], window[2], window[3]);
        if flags & TRACE != 0 {
            hash ^= (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
        if stride % 4 != 0 {
            w0 ^= w3;
        }
        let mut lane = if flags & SLOW_CRC != 0 || flags & FAST == 0 {
            crc_steps(w0 ^ w1, config.poly, 32) ^ crc_steps(w2 ^ w3, config.poly, 32)
        } else {
            let a = (w0 ^ mix_key).wrapping_add(w1 >> shift);
            let b = w2.wrapping_add(mix_key) ^ (w3 << shift);
            (a ^ b).wrapping_mul(0x27d4_eb2d)
        };
        if flags & TAG_A != 0 {
            lane ^= class_mask;
        } else {
            lane = lane.wrapping_add(class_mask);
        }
        if lane & class_mask > config.threshold {
            hits += 1;
        }
        hash = (hash ^ u64::from(lane)).wrapping_mul(0x100_0000_01b3);
    }
    (hash, hits)
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(reps: c_int) -> f64 {
    let mut state: u32 = black_box(0x1357_9bdf);
    let stream: Vec<u32> = (0..32768)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        })
        .collect();
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut hits = 0;
    for _ in 0..reps {
        let flags = FAST | STRICT_ALIGN;
        let (first, a) = process_stream(&stream, &DEFAULT_CONFIG, flags | TAG_A, 4, hash);
        let (second, b) = process_stream(&stream, &DEFAULT_CONFIG, flags | TAG_B, 8, first);
        hash = second;
        hits += a + b;
    }
    if hash == 0xeb87_c314_c51d_8025 && hits == 24_252_000 {
        ((hash & 0xffff_ffff) + hits) as f64
    } else {
        -1.0
    }
}
