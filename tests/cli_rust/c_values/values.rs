//! Structs, unions, and enums by value in calls of the C functions in values.c. Floating-point
//! fields of a union, or of the variants of an enum, count as those of a struct do.

use std::ffi::{c_int, c_longlong};
#[repr(C)]
#[derive(Clone, Copy)]
pub union U1 {
    d: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union U2 {
    d: f64,
    e: [f64; 2],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union U3 {
    d: f64,
    l: c_longlong,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union U4 {
    f: f32,
    d: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union F1 {
    f: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct S5 {
    a: F1,
    b: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct V4 {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union U6 {
    f: [f32; 4],
    v: V4,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LD {
    a: c_longlong,
    b: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union U7 {
    s: LD,
    d: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct S8 {
    x: f64,
    y: U3,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct P2 {
    x: f32,
    y: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub enum E9 {
    Z,
    D(f64),
    L(c_longlong),
    P { x: f32, y: f32 },
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub enum E11 {
    A(f64),
    B(f64),
}
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct S12 {
    a: f32,
    b: f32,
}
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct S13 {
    c: i8,
    d: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct S14 {
    x: f32,
    y: c_int,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union U15 {
    s: i16,
    d: i8,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct S15 {
    c: [i8; 3],
    u: U15,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union U16 {
    f: [f32; 2],
    d: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct S16 {
    u: [U16; 2],
}
unsafe extern "C" {
    fn t11(k: c_int, s: E11, z: f64) -> f64;
    fn t12(s: S12, z: f32) -> f64;
    fn t13(k: c_int, s: S13, z: f64) -> f64;
    fn t14(s: S14, z: f64) -> f64;
    fn t15(k: c_int, s: S15) -> c_int;
    fn t16(s: S16, z: f64) -> f64;
    fn r11(t: c_int, d: f64) -> E11;
    fn r12(d: f32) -> S12;
    fn r13(c: i8, d: f64) -> S13;
    fn r14(x: f32, y: c_int) -> S14;
    fn t1(u: U1) -> f64;
    fn t2(u: U2) -> f64;
    fn t3(u: U3) -> f64;
    fn t4(u: U4) -> f64;
    fn t5(u: S5) -> f64;
    fn t6(u: U6) -> f64;
    fn t7(u: U7) -> f64;
    fn t8(u: S8) -> f64;
    fn t9(k: c_int, u: E9, z: f64) -> f64;
    fn t10(u: F1, k: f64) -> f64;
    fn r1(d: f64) -> U1;
    fn r2(d: f64) -> U2;
    fn r3(d: f64) -> U3;
    fn r4(d: f64) -> U4;
    fn r5(d: f32) -> S5;
    fn r6(d: f32) -> U6;
    fn r7(d: f64) -> U7;
    fn r8(d: f64) -> S8;
    fn r10(d: f32) -> F1;
}
fn main() {
    unsafe {
        println!("1 {} {}", t1(U1 { d: 1.5 }), r1(2.5).d);
        println!("2 {} {:?}", t2(U2 { e: [1.0, 2.0] }), r2(3.0).e);
        println!("3 {} {}", t3(U3 { d: 1.25 }), r3(4.5).d);
        println!("4 {} {}", t4(U4 { d: 1.75 }), r4(5.5).d);
        let s = r5(2.0);
        println!(
            "5 {} {} {}",
            t5(S5 {
                a: F1 { f: 1.0 },
                b: 2.0
            }),
            s.a.f,
            s.b
        );
        println!(
            "6 {} {:?}",
            t6(U6 {
                f: [1.0, 2.0, 3.0, 4.0]
            }),
            r6(1.0).f
        );
        let s = r7(3.0).s;
        println!(
            "7 {} {} {}",
            t7(U7 {
                s: LD { a: 1, b: 2.0 }
            }),
            s.a,
            s.b
        );
        let s = r8(3.0);
        println!(
            "8 {} {} {}",
            t8(S8 {
                x: 1.0,
                y: U3 { d: 2.0 }
            }),
            s.x,
            s.y.d
        );
        println!(
            "9 {} {} {} {}",
            t9(1, E9::D(2.5), 0.5),
            t9(1, E9::L(7), 0.5),
            t9(1, E9::P { x: 1.0, y: 2.0 }, 0.5),
            t9(1, E9::Z, 0.0) < 100.0
        );
        println!(
            "11 {} {} {:?}",
            t11(1, E11::A(2.5), 0.25),
            t11(1, E11::B(3.5), 0.25),
            r11(1, 7.5)
        );
        let s = r12(3.0);
        println!("12 {} {} {}", t12(S12 { a: 1.0, b: 2.0 }, 0.5), { s.a }, {
            s.b
        });
        let s = r13(5, 6.5);
        println!("13 {} {} {}", t13(1, S13 { c: 2, d: 3.5 }, 0.5), s.c, {
            s.d
        });
        println!("14 {} {:?}", t14(S14 { x: 1.5, y: 2 }, 0.25), r14(2.5, -3));
        println!(
            "15 {}",
            t15(
                1,
                S15 {
                    c: [1, 2, 3],
                    u: U15 { s: 7 }
                }
            )
        );
        println!(
            "16 {}",
            t16(
                S16 {
                    u: [U16 { d: 1.5 }, U16 { d: 2.5 }]
                },
                0.25
            )
        );
        println!("10 {} {}", t10(F1 { f: 1.5 }, 1.0), r10(7.5).f);
    }
}
