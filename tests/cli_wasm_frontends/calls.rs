//! Calls between Rust and C: aggregates by value, wide integers, callbacks, and variadic ones.
use std::ffi::{CStr, c_char, c_int, c_long};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Single {
    v: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pair {
    a: i32,
    b: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mixed {
    x: f32,
    y: c_long,
    z: [u8; 3],
}
type Visit = extern "C" fn(Pair, *mut c_long) -> Single;

unsafe extern "C" {
    safe fn c_roundtrip(s: Single, p: Pair, k: c_long) -> Pair;
    safe fn c_add128(a: i64, b: i64) -> i64;
    fn c_visit(f: Visit, state: *mut c_long) -> c_int;
    safe fn c_mixed(m: Mixed, by: f64) -> Mixed;
    fn snprintf(to: *mut c_char, size: usize, format: *const c_char, ...) -> c_int;
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_make_pair(s: Single, p: Pair) -> Pair {
    Pair { a: p.a + s.v, b: p.b * 3 }
}
#[unsafe(no_mangle)]
pub extern "C" fn rust_add128(a: i128, b: i128) -> i128 {
    a + b
}
#[unsafe(no_mangle)]
pub extern "C" fn rust_mixed(m: Mixed, flag: bool, by: u8) -> Mixed {
    let [a, b, c] = m.z;
    Mixed { x: m.x * 2.0, y: if flag { -m.y } else { 0 }, z: [c, b, a.wrapping_add(by)] }
}
extern "C" fn visit(p: Pair, state: *mut c_long) -> Single {
    unsafe { *state += c_long::from(p.a * p.b) };
    Single { v: p.a - p.b }
}

fn main() {
    let r = c_roundtrip(Single { v: 5 }, Pair { a: 7, b: 4 }, 3);
    print!("{},{} {} ", r.a, r.b, c_add128(20, i64::MAX - 20));
    let mut state = 100;
    let differences = unsafe { c_visit(visit, &mut state) };
    print!("{differences},{state} ");
    let m = c_mixed(Mixed { x: 1.5, y: 9, z: [1, 2, 255] }, 0.25);
    print!("{} {} {:?} ", m.x, m.y, m.z);
    let mut text = [0; 64];
    let format = c"%d %.2f %s %ld %lld".as_ptr();
    let (word, long) = (c"word".as_ptr(), -5 as c_long);
    let len = unsafe { snprintf(text.as_mut_ptr(), 64, format, 7, 2.5f64, word, long, 1i64 << 40) };
    let text = unsafe { CStr::from_ptr(text.as_ptr()) };
    println!("{len}:{} {}", text.to_str().unwrap(), size_of::<usize>() + size_of::<c_long>());
}
