//! A crate of two files: `mod math_utils;` is the file math_utils.rs.

mod math_utils;

use math_utils::{calls, gcd};

fn main() {
    println!("gcd(84, 30)   = {}", gcd(84, 30));
    println!("pow(2, 16)    = {}", math_utils::pow(2, 16));
    println!("calls so far  = {}", calls());
}
