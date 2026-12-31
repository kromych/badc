/// The FNV-1a hash of some bytes.
///
/// # Safety
/// `data` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fnv1a_32(data: *const u8, len: usize) -> u32 {
    let data = unsafe { std::slice::from_raw_parts(data, len) };
    data.iter().fold(2_166_136_261, |hash, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}
