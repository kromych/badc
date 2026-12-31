//! The two loops of the C version, which badc vectorizes at -O from Rust too:
//! compare the Asm output with C's, or with -fno-vectorize.

#[unsafe(no_mangle)]
pub fn sum_i32(numbers: &[i32]) -> i32 {
    numbers.iter().fold(0, |sum, n| sum.wrapping_add(*n))
}

#[unsafe(no_mangle)]
pub fn add_f32(out: &mut [f32], a: &[f32], b: &[f32]) {
    for (out, (a, b)) in out.iter_mut().zip(a.iter().zip(b)) {
        *out = a + b;
    }
}
