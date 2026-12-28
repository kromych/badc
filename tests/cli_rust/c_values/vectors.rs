//! Vectors by value in calls of the C functions in vectors.c, and in calls that C makes.
#![feature(simd_ffi)]

use std::ffi::{c_int, c_longlong};
use std::mem::transmute;

#[cfg(target_arch = "aarch64")]
use std::arch::aarch64::{
    float32x2_t as Wide, float32x4_t as F4, float64x2_t as D2, int64x2_t as L2,
};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::{__m128 as F4, __m128d as D2, __m128i as L2, __m256d as Wide};

#[repr(C)]
#[derive(Clone, Copy)]
struct S1 {
    v: F4,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct S2 {
    a: F4,
    b: F4,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct S3 {
    v: F4,
    n: c_int,
}
#[repr(C)]
#[derive(Clone, Copy)]
union U4 {
    v: F4,
    f: [f32; 4],
}
#[repr(transparent)]
#[derive(Clone, Copy)]
struct T(F4);

type Callback = extern "C" fn(c_int, F4, f64) -> F4;

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn v1(k: c_int, v: T, d: f64) -> T;
    fn v2(a: D2, x: f32, b: D2) -> D2;
    fn v3(a: L2, x: c_longlong, b: L2) -> L2;
    fn v4(s: S1, x: f32) -> S1;
    fn v5(s: S2, v: F4) -> S2;
    fn v6(s: S3, v: F4) -> S3;
    fn v7(x: f32, u: U4) -> U4;
    fn v8(a: F4, b: F4, c: F4, d: F4, e: F4, f: F4, g: F4, h: F4, i: F4, x: f32) -> f32;
    fn apply(f: Callback, v: F4) -> F4;
}

fn f4(v: [f32; 4]) -> F4 {
    unsafe { transmute(v) }
}
fn show(v: F4) -> [f32; 4] {
    unsafe { transmute(v) }
}

extern "C" fn callback(k: c_int, v: F4, d: f64) -> F4 {
    f4(show(v).map(|x| x * k as f32 + d as f32))
}

#[cfg_attr(target_arch = "x86_64", target_feature(enable = "avx"))]
#[inline(never)]
unsafe fn wide() {
    #[allow(improper_ctypes)]
    unsafe extern "C" {
        fn w1(k: c_int, v: Wide, d: f64) -> Wide;
    }
    #[cfg(target_arch = "x86_64")]
    type Lanes = [f64; 4];
    #[cfg(target_arch = "aarch64")]
    type Lanes = [f32; 2];
    unsafe {
        let v: Lanes = std::array::from_fn(|i| (i + 1) as _);
        let v: Lanes = transmute(w1(2, transmute(v), 0.5));
        println!("9 {:?}", &v[..2]);
    }
}

fn main() {
    let (a, b) = (f4([1.0, 2.0, 3.0, 4.0]), f4([10.0, 20.0, 30.0, 40.0]));
    unsafe {
        println!("1 {:?}", show(v1(2, T(a), 0.5).0));
        let two = v2(transmute([1.0, 2.0]), 3.0, transmute([0.25, 0.5]));
        println!("2 {:?}", transmute::<D2, [f64; 2]>(two));
        let two = v3(transmute([5i64, -6]), 1 << 40, transmute([7i64, 8]));
        println!("3 {:?}", transmute::<L2, [i64; 2]>(two));
        println!("4 {:?}", show(v4(S1 { v: a }, 0.5).v));
        let s = v5(S2 { a, b }, a);
        println!("5 {:?} {:?}", show(s.a), show(s.b));
        let s = v6(S3 { v: b, n: 6 }, a);
        println!("6 {:?} {}", show(s.v), s.n);
        println!("7 {:?}", v7(0.5, U4 { v: b }).f);
        println!("8 {}", v8(a, b, a, b, a, b, a, b, a, 0.5));
        wide();
        println!("10 {:?}", show(apply(callback, b)));
    }
}
