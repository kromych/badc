//! `asm!` adds the two operands with an instruction of the target. `cfg` chooses
//! it, and an addition in Rust for any other architecture.

#[cfg(target_arch = "x86_64")]
fn add_via_asm(a: u64, b: u64) -> u64 {
    let mut sum = a;
    unsafe { std::arch::asm!("add {sum}, {b}", sum = inout(reg) sum, b = in(reg) b) };
    sum
}

#[cfg(target_arch = "aarch64")]
fn add_via_asm(a: u64, b: u64) -> u64 {
    let sum;
    unsafe { std::arch::asm!("add {sum}, {a}, {b}", a = in(reg) a, b = in(reg) b, sum = out(reg) sum) };
    sum
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn add_via_asm(a: u64, b: u64) -> u64 {
    a + b
}

fn main() {
    println!("20 + 22 = {}", add_via_asm(20, 22));
}
