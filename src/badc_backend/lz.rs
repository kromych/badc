//! LZ77 compression of the data the binary embeds. A stream is the
//! decompressed length, then tokens: a literal count, the literals, and,
//! unless the literals end the stream, a match length less [`MIN_MATCH`]
//! and the distance back to the match. Every number is LEB128; the last
//! token is a literal one.

use alloc::vec::Vec;

const MIN_MATCH: usize = 4;
const HASH_BITS: u32 = 16;
/// The candidates the encoder tries per position.
const CHAIN_DEPTH: usize = 64;

fn put(out: &mut Vec<u8>, mut v: usize) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get(src: &[u8], at: &mut usize) -> Option<usize> {
    let mut v = 0usize;
    for shift in (0..usize::BITS).step_by(7) {
        let b = *src.get(*at)?;
        *at += 1;
        v |= usize::from(b & 0x7f).checked_shl(shift)?;
        if b < 0x80 {
            return Some(v);
        }
    }
    None
}

/// The bytes `src` compresses, or `None` for a stream this module did not
/// write.
pub fn decompress(src: &[u8]) -> Option<Vec<u8>> {
    let mut at = 0;
    let len = get(src, &mut at)?;
    let mut out = Vec::with_capacity(len.min(src.len().saturating_mul(16)));
    loop {
        let lit = get(src, &mut at)?;
        let end = at.checked_add(lit)?;
        if lit > len - out.len() {
            return None;
        }
        out.extend_from_slice(src.get(at..end)?);
        at = end;
        if at == src.len() {
            break;
        }
        let n = get(src, &mut at)?.checked_add(MIN_MATCH)?;
        let distance = get(src, &mut at)?;
        let start = out.len().checked_sub(distance).filter(|_| distance > 0)?;
        if n > len - out.len() {
            return None;
        }
        if distance >= n {
            out.extend_from_within(start..start + n);
        } else {
            for k in start..start + n {
                out.push(out[k]);
            }
        }
    }
    (out.len() == len).then_some(out)
}

/// Compress `src`: a hash chain finds the longest earlier match at each
/// position, taken unless the next position starts a longer one.
pub fn compress(src: &[u8]) -> Vec<u8> {
    let hash = |i: usize| {
        let v = u32::from_le_bytes([src[i], src[i + 1], src[i + 2], src[i + 3]]);
        (v.wrapping_mul(0x9e37_79b1) >> (32 - HASH_BITS)) as usize
    };
    let mut head = alloc::vec![usize::MAX; 1 << HASH_BITS];
    let mut prev = alloc::vec![usize::MAX; src.len()];
    let insert = |i: usize, head: &mut [usize], prev: &mut [usize]| {
        if i + MIN_MATCH <= src.len() {
            let h = hash(i);
            prev[i] = head[h];
            head[h] = i;
        }
    };
    let longest = |i: usize, head: &[usize], prev: &[usize]| {
        let mut best = (0, 0);
        if i + MIN_MATCH > src.len() {
            return best;
        }
        let mut cand = head[hash(i)];
        for _ in 0..CHAIN_DEPTH {
            if cand == usize::MAX {
                break;
            }
            let n = (src[cand..].iter().zip(&src[i..]))
                .take_while(|(a, b)| a == b)
                .count();
            if n > best.0 {
                best = (n, i - cand);
            }
            cand = prev[cand];
        }
        best
    };
    let mut out = Vec::new();
    put(&mut out, src.len());
    let (mut i, mut lit) = (0, 0);
    while i < src.len() {
        let (n, distance) = longest(i, &head, &prev);
        insert(i, &mut head, &mut prev);
        if n < MIN_MATCH || longest(i + 1, &head, &prev).0 > n {
            i += 1;
            continue;
        }
        put(&mut out, i - lit);
        out.extend_from_slice(&src[lit..i]);
        put(&mut out, n - MIN_MATCH);
        put(&mut out, distance);
        for k in i + 1..i + n {
            insert(k, &mut head, &mut prev);
        }
        i += n;
        lit = i;
    }
    put(&mut out, src.len() - lit);
    out.extend_from_slice(&src[lit..]);
    out
}
