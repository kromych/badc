//! A loadable bundle for macOS (.bundle, Mach-O MH_BUNDLE for dlopen): the
//! functions with `no_mangle` are those that it exports.

#[unsafe(no_mangle)]
pub extern "C" fn bundle_api_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn bundle_transform(x: i64, scale: i64) -> i64 {
    x.wrapping_mul(scale).wrapping_add(1)
}
