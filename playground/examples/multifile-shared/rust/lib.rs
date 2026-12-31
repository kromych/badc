//! A shared library of two modules. `extern "C"` gives a function the calling
//! convention of C, and `no_mangle` its name, by which the library exports it.

mod hash;

/// # Safety
/// `data` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn checksum_tagged(tag: u32, data: *const u8, len: usize) -> u32 {
    tag.wrapping_mul(2_654_435_761) ^ unsafe { hash::fnv1a_32(data, len) }
}
