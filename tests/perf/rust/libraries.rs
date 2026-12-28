//! Six drivers over the C libraries behind `frontends/vendor.c`.

use std::ffi::c_int;

unsafe extern "C" {
    safe fn perf_sha(buf: &[u8; 128]) -> c_int;
    safe fn perf_deflate(src: &[u8; 16384], dec: &mut [u8; 16384]) -> c_int;
    safe fn perf_noise(x: f32, y: f32, z: f32) -> f32;
    safe fn perf_open() -> c_int;
    safe fn perf_insert(k: c_int, v: c_int) -> c_int;
    safe fn perf_total() -> c_int;
    safe fn perf_batch() -> c_int;
    safe fn perf_count(table: c_int) -> c_int;
    safe fn perf_close();
    safe fn perf_eval() -> c_int;
}

/// A negative status is an error.
fn check(status: c_int) -> Option<c_int> {
    (status >= 0).then_some(status)
}

fn crypto() -> Option<c_int> {
    let mut buf: [u8; 128] = std::array::from_fn(|i| (i * 31 + 7) as u8);
    let mut sum = 0;
    for i in 0..200_000 {
        let byte = check(perf_sha(&buf))?;
        buf[i % 128] ^= byte as u8;
        sum += byte;
    }
    Some(sum)
}

fn compress() -> Option<c_int> {
    let mut src: [u8; 16384] = std::array::from_fn(|i| ((i * 73) ^ (i >> 3)) as u8);
    let mut dec = [0; 16384];
    let mut sum = 0;
    for i in 0..3000 {
        let len = check(perf_deflate(&src, &mut dec))?;
        sum += len + c_int::from(dec[i]);
        src[i] ^= len as u8;
    }
    Some(sum)
}

fn perlin() -> Option<c_int> {
    let mut sum = 0;
    for frame in 0..300 {
        for y in 0..96 {
            for x in 0..96 {
                let noise = perf_noise(x as f32 * 0.10, y as f32 * 0.10, frame as f32 * 0.05);
                sum += (noise * 256.0) as c_int;
            }
        }
    }
    Some(sum)
}

fn rows() -> Option<c_int> {
    if perf_open() != 0 {
        return None;
    }
    for i in 0..30_000_u32 {
        let value = i.wrapping_mul(2654435761) >> 16;
        if perf_insert(i as c_int, value as c_int) != 0 {
            return None;
        }
    }
    check(perf_total())
}

fn batch() -> Option<c_int> {
    if perf_batch() != 0 {
        return None;
    }
    let counts = [1, 2, 3].map(|table| perf_count(table));
    perf_close();
    (counts == [85715, 10000, 50000]).then(|| counts.iter().sum())
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(kind: c_int) -> f64 {
    let result = match kind {
        1 => crypto(),
        2 => compress(),
        3 => perlin(),
        4 => rows(),
        5 => batch(),
        6 => check(perf_eval()),
        _ => None,
    };
    result.map_or(-1.0, f64::from)
}
