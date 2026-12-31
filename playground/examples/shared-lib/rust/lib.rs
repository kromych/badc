//! A shared library with two functions for C. `extern "C"` gives a function the
//! calling convention of C, and `no_mangle` its name, by which it is exported.

#[unsafe(no_mangle)]
pub extern "C" fn add_i64(a: i64, b: i64) -> i64 {
    a.wrapping_add(b)
}

/// # Safety
/// `data` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fnv1a_32(data: *const u8, len: usize) -> u32 {
    let data = unsafe { std::slice::from_raw_parts(data, len) };
    data.iter().fold(2_166_136_261, |hash, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}
