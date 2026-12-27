//! rustc-hash 2.1.3's `FxHasher` (see `fx.LICENSE`), unseeded and computed in
//! 64 bits on every host, so a table's iteration order follows from its
//! operations alone. A word is added to the state, which is then multiplied by
//! an odd constant; a byte string is first reduced to a word. `finish` rotates
//! the high product bits into the low bits a table indexes by.

use core::hash::{BuildHasher, Hasher};

/// Builds an [`FxHasher`] from the zero state.
#[derive(Clone, Copy, Debug, Default)]
pub struct FxBuildHasher;

impl BuildHasher for FxBuildHasher {
    type Hasher = FxHasher;

    #[inline]
    fn build_hasher(&self) -> FxHasher {
        FxHasher::default()
    }
}

#[derive(Clone, Debug, Default)]
pub struct FxHasher {
    hash: u64,
}

/// A multiplier of Steele and Vigna's for 64-bit congruential generators.
const K: u64 = 0xf135_7aea_2e62_a9c5;

impl FxHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.hash = self.hash.wrapping_add(word).wrapping_mul(K);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        self.add(hash_bytes(bytes));
    }

    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }

    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.add(i as u64);
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }

    #[inline]
    fn write_u128(&mut self, i: u128) {
        self.add(i as u64);
        self.add((i >> 64) as u64);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.hash.rotate_left(26)
    }
}

const SEED1: u64 = 0x243f_6a88_85a3_08d3;
const SEED2: u64 = 0x1319_8a2e_0370_7344;
const PREVENT_TRIVIAL_ZERO_COLLAPSE: u64 = 0xa409_3822_299f_31d0;

/// The two halves of the 128-bit product, folded by xor.
#[inline]
fn multiply_mix(x: u64, y: u64) -> u64 {
    let full = (x as u128).wrapping_mul(y as u128);
    (full as u64) ^ ((full >> 64) as u64)
}

fn word(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
}

/// Reduces a byte string to one word: up to 16 bytes by loading its ends,
/// longer ones by mixing 16-byte chunks into a two-word state.
#[inline]
fn hash_bytes(bytes: &[u8]) -> u64 {
    let len = bytes.len();
    let mut s0 = SEED1;
    let mut s1 = SEED2;
    if len <= 16 {
        if len >= 8 {
            s0 ^= word(bytes, 0);
            s1 ^= word(bytes, len - 8);
        } else if len >= 4 {
            s0 ^= u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as u64;
            s1 ^= u32::from_le_bytes(bytes[len - 4..].try_into().unwrap()) as u64;
        } else if len > 0 {
            s0 ^= bytes[0] as u64;
            s1 ^= ((bytes[len - 1] as u64) << 8) | bytes[len / 2] as u64;
        }
    } else {
        let mut bulk = &bytes[..len - 1];
        while let Some((chunk, rest)) = bulk.split_first_chunk::<16>() {
            let t = multiply_mix(
                s0 ^ word(chunk, 0),
                PREVENT_TRIVIAL_ZERO_COLLAPSE ^ word(chunk, 8),
            );
            s0 = s1;
            s1 = t;
            bulk = rest;
        }
        s0 ^= word(bytes, len - 16);
        s1 ^= word(bytes, len - 8);
    }
    multiply_mix(s0, s1) ^ len as u64
}

#[cfg(test)]
mod tests {
    use super::FxBuildHasher;
    use core::hash::{BuildHasher, Hash, Hasher};

    struct Bytes(&'static [u8]);

    impl Hash for Bytes {
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write(self.0);
        }
    }

    /// rustc-hash 2.1.3's own test values for a 64-bit host.
    #[test]
    fn fx_hash_matches_rustc_hash() {
        let h = |v| FxBuildHasher.hash_one(v);
        assert_eq!(h(0_u64), 0);
        assert_eq!(FxBuildHasher.hash_one(100_u8), 16751747135202103309);
        assert_eq!(FxBuildHasher.hash_one(u16::MAX), 16279819243059860173);
        assert_eq!(FxBuildHasher.hash_one(u32::MAX), 7729994835221066939);
        assert_eq!(h(u64::MAX), 6288842954450348564);
        assert_eq!(FxBuildHasher.hash_one(u128::MAX), 11702830760530184999);
        assert_eq!(FxBuildHasher.hash_one(i64::MIN), 33554432);
        let b = |v| FxBuildHasher.hash_one(Bytes(v));
        assert_eq!(b(&[]), 17606491139363777937);
        assert_eq!(b(&[0]), 5448590020104574886);
        assert_eq!(b(&[0, 0, 0, 0, 0, 0]), 16766921560080789783);
        assert_eq!(b(&[2]), 5229781508510959783);
        assert_eq!(b(b"uwu"), 7168164714682931527);
        let long = b"These are some bytes for testing rustc_hash.";
        assert_eq!(b(long), 2349210501944688211);
    }
}
