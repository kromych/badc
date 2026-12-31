//! Search for the numbers that equal the sum of their digits, each raised to itself.

use std::ffi::c_int;

fn is_munchausen(number: u32, powers: &[u32; 10]) -> bool {
    let mut n = number;
    let mut total = 0;
    while n > 0 {
        total += powers[(n % 10) as usize];
        if total > number {
            return false;
        }
        n /= 10;
    }
    total == number
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(n: c_int) -> f64 {
    let mut powers = [0; 10];
    for (digit, power) in (1_u32..).zip(&mut powers[1..]) {
        *power = digit.pow(digit);
    }
    let (found, sum) = (0..n as u32)
        .filter(|&i| is_munchausen(i, &powers))
        .fold((0, 0), |(found, sum), i| (found + 1, sum + i));
    if found == 3 { f64::from(sum) } else { -1.0 }
}
