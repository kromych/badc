//! Links Rust with cross-platform assembly (fast.S) into one native binary.
//! Switch Platform (Linux / macOS / Windows, x86-64 / AArch64) and build.

unsafe extern "C" {
    /// `base + 4 * index`, in fast.S.
    safe fn add_scaled(base: i64, index: i64) -> i64;
}

fn main() {
    for i in 0..5 {
        println!("add_scaled(100, {i}) = {}", add_scaled(100, i));
    }
}
